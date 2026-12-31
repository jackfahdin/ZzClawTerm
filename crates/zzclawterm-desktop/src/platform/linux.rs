use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use x11rb::connection::Connection;

mod withdrawal;
pub(crate) use withdrawal::{X11SavedState, prepare_withdrawals, reveal, withdraw};

/// Subscribe to systemd-logind's sleep signal on the system bus.
///
/// The blocking D-Bus client runs on a dedicated thread so GPUI never waits on
/// the bus. Unit tests use the empty stub below and never connect to D-Bus.
#[cfg(not(test))]
mod power {
    use crate::platform::SystemPowerEvent;
    use futures::StreamExt;
    use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
    use futures::future::{AbortHandle, Abortable};
    use std::thread::JoinHandle;
    use std::time::Duration;

    pub(crate) struct SystemPowerObserver {
        abort: AbortHandle,
        _thread: JoinHandle<()>,
    }

    impl Drop for SystemPowerObserver {
        fn drop(&mut self) {
            // Wakes setup, signal reception and retry waits alike; no blocking
            // D-Bus read survives its owner or delays the UI's teardown.
            self.abort.abort();
        }
    }

    pub(crate) fn observe_system_power()
    -> Option<(SystemPowerObserver, UnboundedReceiver<SystemPowerEvent>)> {
        let (sender, receiver) = unbounded();
        let (abort, registration) = AbortHandle::new_pair();
        let thread = crate::thread_owner::spawn_joinable("zzclaw-power-linux", move || {
            let _ = futures::executor::block_on(Abortable::new(listen(sender), registration));
        })
        .ok()?;
        Some((
            SystemPowerObserver {
                abort,
                _thread: thread,
            },
            receiver,
        ))
    }

    async fn listen(sender: UnboundedSender<SystemPowerEvent>) {
        loop {
            let _ = receive(&sender).await;
            if sender.is_closed() {
                return;
            }
            async_io::Timer::after(Duration::from_secs(30)).await;
        }
    }

    async fn receive(sender: &UnboundedSender<SystemPowerEvent>) -> zbus::Result<()> {
        let connection = zbus::Connection::system().await?;
        let proxy = zbus::Proxy::new(
            &connection,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )
        .await?;
        let mut signals = proxy.receive_signal("PrepareForSleep").await?;
        while let Some(message) = signals.next().await {
            let Ok(sleeping) = message.body().deserialize::<bool>() else {
                continue;
            };
            let event = if sleeping {
                SystemPowerEvent::Suspended
            } else {
                SystemPowerEvent::Resumed
            };
            if sender.unbounded_send(event).is_err() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(not(test))]
pub(crate) use power::{SystemPowerObserver, observe_system_power};

#[cfg(test)]
pub(crate) struct SystemPowerObserver;

#[cfg(test)]
pub(crate) fn observe_system_power() -> Option<(
    SystemPowerObserver,
    futures::channel::mpsc::UnboundedReceiver<super::SystemPowerEvent>,
)> {
    None
}

use x11rb::errors::ConnectionError;
use x11rb::protocol::xproto::{ConnectionExt, EventMask, UNMAP_NOTIFY_EVENT, UnmapNotifyEvent};
use x11rb::wrapper::ConnectionExt as _;
use x11rb::xcb_ffi::XCBConnection;

/// Resolve the server-wide atom off the UI thread. The borrowed GPUI
/// connection below must never block waiting for an InternAtom reply.
pub(super) fn window_icon_atom() -> Option<u32> {
    std::env::var_os("DISPLAY")?;
    let (connection, _) = x11rb::connect(None).ok()?;
    Some(
        connection
            .intern_atom(false, b"_NET_WM_ICON")
            .ok()?
            .reply()
            .ok()?
            .atom,
    )
}

pub(super) fn set_window_icon(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    atom: u32,
    pixels: &[u32],
) {
    with_x11_window(window, |connection, window| {
        connection
            .change_property32(
                x11rb::protocol::xproto::PropMode::REPLACE,
                window,
                atom,
                x11rb::protocol::xproto::AtomEnum::CARDINAL,
                pixels,
            )?
            .ignore_error();
        connection.flush()
    });
}

pub(crate) fn set_window_class(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    instance: &str,
    class: &str,
) {
    // Wayland keeps the lowercase desktop ID. X11's class matches the desktop
    // entry's StartupWMClass while its instance retains that same desktop ID.
    with_x11_window(window, |connection, window| {
        let value = format!("{instance}\0{class}\0");
        connection
            .change_property8(
                x11rb::protocol::xproto::PropMode::REPLACE,
                window,
                x11rb::protocol::xproto::AtomEnum::WM_CLASS,
                x11rb::protocol::xproto::AtomEnum::STRING,
                value.as_bytes(),
            )?
            .ignore_error();
        connection.flush()
    });
}

pub(crate) fn map_window(window: &(impl HasDisplayHandle + HasWindowHandle)) {
    // _NET_ACTIVE_WINDOW alone cannot restore a withdrawn window. Map it first,
    // on GPUI's connection, so its subsequent activation request stays ordered.
    with_x11_window(window, |connection, window| {
        connection.map_window(window)?.ignore_error();
        connection.flush()
    });
}

pub(crate) fn unmap_window(window: &(impl HasDisplayHandle + HasWindowHandle)) -> bool {
    with_x11_window_root(window, |connection, window, root| {
        connection.unmap_window(window)?.ignore_error();
        // ICCCM withdrawal also needs a synthetic UnmapNotify on the root.
        // Without it, some window managers treat this as a temporary unmap and
        // may restore the window underneath the lock before it is released.
        connection
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                UnmapNotifyEvent {
                    response_type: UNMAP_NOTIFY_EVENT,
                    sequence: 0,
                    event: root,
                    window,
                    from_configure: false,
                },
            )?
            .ignore_error();
        connection.flush()
    })
}

pub(crate) fn x11_window_id(window: &(impl HasDisplayHandle + HasWindowHandle)) -> Option<u32> {
    let display = window.display_handle().ok()?;
    let handle = window.window_handle().ok()?;
    let (RawDisplayHandle::Xcb(_), RawWindowHandle::Xcb(handle)) =
        (display.as_raw(), handle.as_raw())
    else {
        return None;
    };
    Some(handle.window.get())
}

fn with_x11_window(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    operation: impl FnOnce(&XCBConnection, u32) -> Result<(), ConnectionError>,
) {
    let _ = with_x11_window_root(window, |connection, window, _| {
        operation(connection, window)
    });
}

fn with_x11_window_root(
    window: &(impl HasDisplayHandle + HasWindowHandle),
    operation: impl FnOnce(&XCBConnection, u32, u32) -> Result<(), ConnectionError>,
) -> bool {
    let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else {
        return false;
    };
    let (RawDisplayHandle::Xcb(display), RawWindowHandle::Xcb(handle)) =
        (display.as_raw(), handle.as_raw())
    else {
        return false;
    };
    let Some(pointer) = display.connection else {
        return false;
    };
    // GPUI owns the connection. This non-owning wrapper lives only while the
    // borrowed handles do; it never reads events or waits for server replies.
    let Ok(connection) =
        (unsafe { XCBConnection::from_raw_xcb_connection(pointer.as_ptr(), false) })
    else {
        return false;
    };
    let Some(screen) = usize::try_from(display.screen)
        .ok()
        .and_then(|screen| connection.setup().roots.get(screen))
    else {
        return false;
    };
    operation(&connection, handle.window.get(), screen.root).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{map_window, set_window_class, set_window_icon, window_icon_atom};
    use raw_window_handle::{
        DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
        XcbDisplayHandle, XcbWindowHandle,
    };
    use std::num::NonZeroU32;
    use std::ptr::NonNull;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ConnectionExt, CreateWindowAux, MapState, WindowClass,
    };
    use x11rb::xcb_ffi::XCBConnection;

    struct NativeWindow<'a> {
        connection: &'a XCBConnection,
        screen: usize,
        id: u32,
    }

    impl HasDisplayHandle for NativeWindow<'_> {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            let handle = XcbDisplayHandle::new(
                NonNull::new(self.connection.get_raw_xcb_connection()),
                self.screen as i32,
            );
            // The connection is borrowed for the entire native window lifetime.
            Ok(unsafe { DisplayHandle::borrow_raw(handle.into()) })
        }
    }

    impl HasWindowHandle for NativeWindow<'_> {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let handle = XcbWindowHandle::new(NonZeroU32::new(self.id).unwrap());
            // This window is destroyed only after its borrowed handle expires.
            Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
        }
    }

    impl Drop for NativeWindow<'_> {
        fn drop(&mut self) {
            self.connection
                .destroy_window(self.id)
                .unwrap()
                .check()
                .unwrap();
        }
    }

    #[test]
    #[ignore = "requires an X11 display"]
    fn startup_class_and_runtime_icon_are_applied_to_the_same_window() {
        let (connection, screen_index) = XCBConnection::connect(None).unwrap();
        let screen = &connection.setup().roots[screen_index];
        let window = NativeWindow {
            connection: &connection,
            screen: screen_index,
            id: connection.generate_id().unwrap(),
        };
        connection
            .create_window(
                screen.root_depth,
                window.id,
                screen.root,
                0,
                0,
                32,
                32,
                0,
                WindowClass::INPUT_OUTPUT,
                screen.root_visual,
                // Map directly so this test does not depend on a window manager.
                &CreateWindowAux::new().override_redirect(1),
            )
            .unwrap()
            .check()
            .unwrap();
        let atom = window_icon_atom().unwrap();
        for color in [0xffff0000, 0xff0000ff] {
            let pixels = [1, 1, color];
            set_window_icon(&window, atom, &pixels);
            let property = connection
                .get_property(false, window.id, atom, AtomEnum::CARDINAL, 0, 3)
                .unwrap()
                .reply()
                .unwrap();
            assert_eq!(property.value32().unwrap().collect::<Vec<_>>(), pixels);
        }
        for (instance, class) in [
            ("zzclawterm", "ZzClawTerm"),
            ("zzclawterm-preview", "ZzClawTerm Preview"),
        ] {
            set_window_class(&window, instance, class);
            let property = connection
                .get_property(
                    false,
                    window.id,
                    AtomEnum::WM_CLASS,
                    AtomEnum::STRING,
                    0,
                    1024,
                )
                .unwrap()
                .reply()
                .unwrap();
            assert_eq!(property.value, format!("{instance}\0{class}\0").as_bytes());
        }
        map_window(&window);
        let attributes = connection
            .get_window_attributes(window.id)
            .unwrap()
            .reply()
            .unwrap();
        assert_ne!(attributes.map_state, MapState::UNMAPPED);
    }

    #[test]
    #[ignore = "requires a private X11 server without a window manager"]
    fn quake_mode_withdrawal_skips_iconic_windows_and_restores_desktop_and_maximize_state() {
        use super::{prepare_withdrawals, reveal, withdraw};
        use crate::platform::privacy_lock::WindowConcealment;
        use x11rb::protocol::Event;
        use x11rb::protocol::xproto::{ChangeWindowAttributesAux, EventMask, PropMode};
        use x11rb::wrapper::ConnectionExt as _;
        let (connection, screen_index) = XCBConnection::connect(None).unwrap();
        let screen = &connection.setup().roots[screen_index];
        let window = NativeWindow {
            connection: &connection,
            screen: screen_index,
            id: connection.generate_id().unwrap(),
        };
        connection
            .create_window(
                screen.root_depth,
                window.id,
                screen.root,
                0,
                0,
                32,
                32,
                0,
                WindowClass::INPUT_OUTPUT,
                screen.root_visual,
                // Map directly so this test does not depend on a window manager.
                &CreateWindowAux::new().override_redirect(1),
            )
            .unwrap()
            .check()
            .unwrap();

        let atom = |name: &[u8]| {
            connection
                .intern_atom(false, name)
                .unwrap()
                .reply()
                .unwrap()
                .atom
        };
        let wm = atom(b"WM_STATE");
        let states = atom(b"_NET_WM_STATE");
        let hidden = atom(b"_NET_WM_STATE_HIDDEN");
        let focused = atom(b"_NET_WM_STATE_FOCUSED");
        let maximized = atom(b"_NET_WM_STATE_MAXIMIZED_VERT");
        let desktop = atom(b"_NET_WM_DESKTOP");
        let set = |key, kind: u32, values: &[u32]| {
            connection
                .change_property32(PropMode::REPLACE, window.id, key, kind, values)
                .unwrap()
                .check()
                .unwrap();
        };
        let snapshot = || prepare_withdrawals(vec![window.id]).unwrap();

        assert!(snapshot().visible.is_empty());
        assert!(snapshot().minimized.is_empty());
        set(wm, wm, &[3, 0]);
        assert_eq!(snapshot().minimized, [window.id]);
        map_window(&window);
        assert!(snapshot().visible.is_empty());
        set(wm, wm, &[1, 0]);
        set(states, AtomEnum::ATOM.into(), &[hidden]);
        assert!(snapshot().visible.is_empty());
        assert_eq!(snapshot().minimized, [window.id]);
        set(states, AtomEnum::ATOM.into(), &[maximized, focused]);
        set(desktop, AtomEnum::CARDINAL.into(), &[2]);
        let (id, saved) = snapshot().visible.pop().expect("mapped window");
        assert_eq!(
            withdraw(&window, id + 1, saved.clone()),
            WindowConcealment::Unsupported
        );
        let WindowConcealment::Withdrawn(saved) = withdraw(&window, id, saved) else {
            panic!("withdraw failed");
        };
        let map_state = || {
            connection
                .get_window_attributes(window.id)
                .unwrap()
                .reply()
                .unwrap()
                .map_state
        };
        assert_eq!(map_state(), MapState::UNMAPPED);
        connection
            .change_window_attributes(
                screen.root,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
            )
            .unwrap()
            .check()
            .unwrap();
        assert!(reveal(&window, saved));
        assert_eq!(map_state(), MapState::VIEWABLE);
        let mut messages = Vec::new();
        while let Some(event) = connection.poll_for_event().unwrap() {
            if let Event::ClientMessage(event) = event
                && event.window == window.id
            {
                messages.push((event.type_, event.data.as_data32()));
            }
        }
        assert_eq!(
            messages,
            [
                (states, [1, maximized, 0, 1, 0]),
                (desktop, [2, 2, 0, 0, 0])
            ]
        );
    }
}
