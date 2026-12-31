use super::WindowConcealment;
use crate::platform::window::reveal_target;
use crate::platform::windows::win32_hwnd;
use gpui::{AnyWindowHandle, App, AsyncApp, Global, Window};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GetWindow, IsIconic, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Hide,
    Reveal,
    Enable,
    RestoreModalOwner,
}

impl Change {
    fn changes_visibility(self) -> bool {
        matches!(self, Self::Hide | Self::Reveal)
    }
}

#[derive(Default)]
struct Queue {
    changes: VecDeque<(AnyWindowHandle, Change)>,
    scheduled: bool,
}

impl Queue {
    fn push(&mut self, handle: AnyWindowHandle, change: Change) {
        // A rapid lock/unlock can replace a pending hide. Reinsert at the end
        // to preserve the order of the latest request relative to its owner.
        self.changes.retain(|&(target, previous)| {
            target != handle || previous.changes_visibility() != change.changes_visibility()
        });
        self.changes.push_back((handle, change));
    }
}

#[derive(Default)]
struct Pending(Rc<RefCell<Queue>>);
impl Global for Pending {}

fn pending(handle: AnyWindowHandle, visibility: bool, cx: &App) -> Option<Change> {
    cx.try_global::<Pending>()?
        .0
        .borrow()
        .changes
        .iter()
        .find_map(|&(target, change)| {
            (target == handle && change.changes_visibility() == visibility).then_some(change)
        })
}

fn schedule(handle: AnyWindowHandle, change: Change, cx: &mut App) {
    let queue = cx.default_global::<Pending>().0.clone();
    {
        let mut state = queue.borrow_mut();
        state.push(handle, change);
        if state.scheduled {
            return;
        }
        state.scheduled = true;
    }
    // ShowWindow and EnableWindow can dispatch messages back to the app.
    // Release both the queue and GPUI before entering either call.
    cx.spawn(async move |cx| {
        loop {
            let next = queue.borrow_mut().changes.pop_front();
            let Some((handle, change)) = next else {
                queue.borrow_mut().scheduled = false;
                break;
            };
            apply(handle, change, cx);
        }
    })
    .detach();
}

fn apply(handle: AnyWindowHandle, change: Change, cx: &mut AsyncApp) {
    let target = if change == Change::Reveal {
        reveal_target(handle, cx, win32_hwnd)
    } else {
        handle
            .update(cx, |_, window, _| win32_hwnd(window))
            .ok()
            .flatten()
    };
    let Some(hwnd) = target.map(|hwnd| hwnd as HWND) else {
        return;
    };
    unsafe {
        match change {
            Change::Hide => {
                ShowWindow(hwnd, SW_HIDE);
            }
            Change::Reveal => {
                // Leave maximized windows maximized and do not steal focus.
                ShowWindow(hwnd, SW_SHOWNA);
            }
            Change::Enable => {
                EnableWindow(hwnd, 1);
            }
            Change::RestoreModalOwner => {
                let popup = GetWindow(hwnd, GW_ENABLEDPOPUP);
                let modal = !popup.is_null() && popup != hwnd && IsWindowVisible(popup) != 0;
                EnableWindow(hwnd, i32::from(!modal));
            }
        }
    }
}

pub(super) fn is_on_screen(window: &Window, cx: &App) -> bool {
    if let Some(change) = pending(window.window_handle(), true, cx) {
        return change == Change::Reveal;
    }
    win32_hwnd(window)
        .is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd as _) != 0 && IsIconic(hwnd as _) == 0 })
}

pub(super) fn conceal(window: &Window, cx: &mut App) -> WindowConcealment {
    let Some(hwnd) = win32_hwnd(window) else {
        return WindowConcealment::Unsupported;
    };
    if unsafe { IsIconic(hwnd as _) } != 0 {
        return WindowConcealment::Minimized;
    }
    if !is_on_screen(window, cx) {
        return WindowConcealment::Unsupported;
    }
    schedule(window.window_handle(), Change::Hide, cx);
    WindowConcealment::Hidden
}

pub(super) fn reveal(window: &Window, cx: &mut App) -> bool {
    if win32_hwnd(window).is_none() {
        return false;
    }
    schedule(window.window_handle(), Change::Reveal, cx);
    true
}

pub(super) fn enable_window(window: &Window, cx: &mut App) -> Option<bool> {
    let hwnd = win32_hwnd(window)?;
    let handle = window.window_handle();
    let was_enabled = pending(handle, false, cx).map_or_else(
        || unsafe { IsWindowEnabled(hwnd as _) != 0 },
        |change| change == Change::Enable,
    );
    if !was_enabled {
        schedule(handle, Change::Enable, cx);
    }
    Some(was_enabled)
}

pub(super) fn restore_modal_owner(host: AnyWindowHandle, cx: &mut App) {
    schedule(host, Change::RestoreModalOwner, cx);
}

#[cfg(test)]
mod tests {
    use super::{Change, Pending, pending, schedule};
    use gpui::{AnyWindowHandle, TestAppContext};

    #[gpui::test]
    fn unlock_orders_children_before_their_modal_owner_and_relock_supersedes_it(
        cx: &mut TestAppContext,
    ) {
        let host: AnyWindowHandle = cx.add_window(|_, _| gpui::Empty).into();
        let child: AnyWindowHandle = cx.add_window(|_, _| gpui::Empty).into();
        cx.update(|cx| {
            schedule(child, Change::Hide, cx);
            schedule(host, Change::Enable, cx);
            schedule(child, Change::Reveal, cx);
            schedule(host, Change::RestoreModalOwner, cx);
            assert_eq!(
                cx.global::<Pending>().0.borrow().changes,
                [(child, Change::Reveal), (host, Change::RestoreModalOwner)]
            );
            schedule(child, Change::Hide, cx);
            schedule(host, Change::Enable, cx);
            assert_eq!(pending(child, true, cx), Some(Change::Hide));
            assert_eq!(pending(host, false, cx), Some(Change::Enable));
            assert_eq!(cx.global::<Pending>().0.borrow().changes.len(), 2);
        });
        cx.run_until_parked();
        cx.read(|cx| {
            let queue = cx.global::<Pending>().0.borrow();
            assert!(queue.changes.is_empty());
            assert!(!queue.scheduled);
        });
    }
}
