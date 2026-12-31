//! Snapshot a group of workspace windows over a separate X11 connection.
//! Only nonblocking map/unmap requests run on the borrowed UI connection.

use super::{unmap_window, with_x11_window_root, x11_window_id};
use crate::platform::privacy_lock::WindowConcealment;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use x11rb::connection::Connection;
use x11rb::errors::{ConnectionError, ReplyOrIdError};
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, MapState};
use x11rb::xcb_ffi::XCBConnection;

const MAX_SAVED_WM_STATES: u32 = 256;

/// The native X11 state to restore after a temporary withdrawal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct X11SavedState {
    net_wm_state_atom: u32,
    net_wm_state: Vec<u32>,
    net_wm_desktop_atom: u32,
    net_wm_desktop: Option<u32>,
}

enum WindowState {
    Visible(X11SavedState),
    Minimized,
    Unavailable,
}

#[derive(Default)]
pub(crate) struct X11Withdrawals {
    pub(crate) visible: Vec<(u32, X11SavedState)>,
    pub(crate) minimized: Vec<u32>,
}

struct X11Atoms {
    wm_state: u32,
    net_wm_state: u32,
    net_wm_state_hidden: u32,
    net_wm_state_focused: u32,
    net_wm_desktop: u32,
}

impl X11Atoms {
    fn intern(connection: &impl Connection) -> Result<Self, ReplyOrIdError> {
        Ok(Self {
            wm_state: connection.intern_atom(false, b"WM_STATE")?.reply()?.atom,
            net_wm_state: connection
                .intern_atom(false, b"_NET_WM_STATE")?
                .reply()?
                .atom,
            net_wm_state_hidden: connection
                .intern_atom(false, b"_NET_WM_STATE_HIDDEN")?
                .reply()?
                .atom,
            net_wm_state_focused: connection
                .intern_atom(false, b"_NET_WM_STATE_FOCUSED")?
                .reply()?
                .atom,
            net_wm_desktop: connection
                .intern_atom(false, b"_NET_WM_DESKTOP")?
                .reply()?
                .atom,
        })
    }
}

impl X11SavedState {
    /// A covered window still belongs to the visible group. Iconified and
    /// already withdrawn windows do not: never undo another owner's choice.
    fn capture(
        connection: &impl Connection,
        window: u32,
        atoms: &X11Atoms,
    ) -> Result<WindowState, ReplyOrIdError> {
        let state = connection
            .get_property(false, window, atoms.wm_state, atoms.wm_state, 0, 2)?
            .reply()?;
        // An iconic window is usually unmapped. Inspect ICCCM state first
        // so it remains distinguishable from a withdrawn window.
        match state.value32().and_then(|mut values| values.next()) {
            Some(3) => return Ok(WindowState::Minimized),
            Some(0) => return Ok(WindowState::Unavailable),
            _ => {}
        }
        let states = connection
            .get_property(
                false,
                window,
                atoms.net_wm_state,
                AtomEnum::ATOM,
                0,
                MAX_SAVED_WM_STATES,
            )?
            .reply()?;
        if states.bytes_after != 0 {
            // Don't withdraw if the complete native state cannot be preserved.
            return Ok(WindowState::Unavailable);
        }
        let mut net_wm_state = Vec::new();
        if let Some(values) = states.value32() {
            for atom in values {
                if atom == atoms.net_wm_state_hidden {
                    return Ok(WindowState::Minimized);
                }
                if atom != atoms.net_wm_state_focused {
                    net_wm_state.push(atom);
                }
            }
        }
        if connection.get_window_attributes(window)?.reply()?.map_state == MapState::UNMAPPED {
            return Ok(WindowState::Unavailable);
        }
        let desktop = connection
            .get_property(
                false,
                window,
                atoms.net_wm_desktop,
                AtomEnum::CARDINAL,
                0,
                1,
            )?
            .reply()?;
        Ok(WindowState::Visible(Self {
            net_wm_state_atom: atoms.net_wm_state,
            net_wm_state,
            net_wm_desktop_atom: atoms.net_wm_desktop,
            net_wm_desktop: desktop.value32().and_then(|mut values| values.next()),
        }))
    }
}

/// Query replies on a worker, never on the connection that owns GPUI's events.
pub(crate) fn prepare_withdrawals(ids: Vec<u32>) -> Option<X11Withdrawals> {
    let (connection, _) = x11rb::connect(None).ok()?;
    let atoms = X11Atoms::intern(&connection).ok()?;
    let mut plan = X11Withdrawals::default();
    for id in ids {
        match X11SavedState::capture(&connection, id, &atoms) {
            Ok(WindowState::Visible(saved)) => plan.visible.push((id, saved)),
            Ok(WindowState::Minimized) => plan.minimized.push(id),
            Ok(WindowState::Unavailable) | Err(_) => {}
        }
    }
    Some(plan)
}

pub(crate) fn withdraw(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    id: u32,
    saved: X11SavedState,
) -> WindowConcealment {
    if x11_window_id(window) == Some(id) && unmap_window(window) {
        WindowConcealment::Withdrawn(saved)
    } else {
        WindowConcealment::Unsupported
    }
}

pub(crate) fn reveal(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    saved: X11SavedState,
) -> bool {
    with_x11_window_root(window, |connection, window, root| {
        connection.map_window(window)?.ignore_error();
        restore_saved_state(connection, window, root, saved)?;
        connection.flush()
    })
}

fn send_client_message(
    connection: &XCBConnection,
    window: u32,
    root: u32,
    message_type: u32,
    data: [u32; 5],
) -> Result<(), ConnectionError> {
    connection
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, window, message_type, data),
        )?
        .ignore_error();
    Ok(())
}

fn restore_saved_state(
    connection: &XCBConnection,
    window: u32,
    root: u32,
    saved: X11SavedState,
) -> Result<(), ConnectionError> {
    // EWMH carries at most two state atoms per `_NET_WM_STATE` message.
    for pair in saved.net_wm_state.chunks(2) {
        let mut data = [0u32; 5];
        data[0] = 1; // _NET_WM_STATE_ADD
        data[1] = pair[0];
        if let Some(second) = pair.get(1) {
            data[2] = *second;
        }
        data[3] = 1; // source indication: client
        send_client_message(connection, window, root, saved.net_wm_state_atom, data)?;
    }
    if let Some(desktop) = saved.net_wm_desktop {
        send_client_message(
            connection,
            window,
            root,
            saved.net_wm_desktop_atom,
            [desktop, 2, 0, 0, 0],
        )?;
    }
    Ok(())
}
