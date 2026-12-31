//! Platform primitives used by the process-wide privacy lock.
//!
//! The lock screen is still rendered by the existing workspace overlay. These
//! helpers take the other top-level windows off screen so a second workspace,
//! native child, or compositor surface cannot expose private content around
//! that overlay.

use gpui::Window;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WindowConcealment {
    Hidden,
    #[cfg(windows)]
    PendingInitialShow,
    #[cfg(target_os = "linux")]
    Withdrawn(crate::platform::linux::X11SavedState),
    Minimized,
    Unsupported,
}

pub(crate) fn is_on_screen(window: &Window, _cx: &gpui::App) -> bool {
    #[cfg(windows)]
    {
        windows::is_on_screen(window, _cx)
    }

    #[cfg(all(target_os = "macos", not(test)))]
    {
        macos::is_on_screen(window)
    }

    #[cfg(not(any(windows, all(target_os = "macos", not(test)))))]
    {
        window.is_visible()
    }
}

// A covered or not-yet-shown window is not necessarily minimized. X11 reads
// the equivalent state on its existing withdrawal worker.
#[cfg(not(target_os = "linux"))]
pub(crate) fn is_minimized(window: &Window) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
        super::windows::win32_hwnd(window).is_some_and(|hwnd| unsafe { IsIconic(hwnd as _) != 0 })
    }
    #[cfg(all(target_os = "macos", not(test)))]
    {
        macos::is_minimized(window)
    }
    #[cfg(not(any(windows, all(target_os = "macos", not(test)))))]
    {
        let _ = window;
        false
    }
}

pub(crate) fn conceal(window: &mut Window, _cx: &mut gpui::App) -> WindowConcealment {
    #[cfg(windows)]
    {
        windows::conceal(window, _cx)
    }

    #[cfg(all(target_os = "macos", not(test)))]
    {
        macos::conceal(window)
    }

    #[cfg(target_os = "linux")]
    {
        // GPUI's test backend doesn't implement native minimize/withdrawal.
        if cfg!(test) {
            return WindowConcealment::Unsupported;
        }
        if crate::platform::linux::x11_window_id(window).is_some() {
            if crate::platform::linux::unmap_window(window) {
                return WindowConcealment::Hidden;
            }
            return WindowConcealment::Unsupported;
        }
        // Wayland has no client-side withdrawal operation.
        if window.is_minimizable() {
            window.minimize_window();
            WindowConcealment::Minimized
        } else {
            WindowConcealment::Unsupported
        }
    }

    #[cfg(not(any(windows, all(target_os = "macos", not(test)), target_os = "linux")))]
    {
        let _ = window;
        WindowConcealment::Unsupported
    }
}

pub(crate) fn reveal(
    window: &mut Window,
    concealment: WindowConcealment,
    _cx: &mut gpui::App,
) -> bool {
    match concealment {
        #[cfg(windows)]
        WindowConcealment::PendingInitialShow => {
            // Created with show=false under the privacy lock. GPUI must draw
            // its first frame and apply the requested initial placement.
            window.activate_window();
            true
        }
        #[cfg(target_os = "linux")]
        WindowConcealment::Withdrawn(saved) => crate::platform::linux::reveal(window, saved),
        WindowConcealment::Hidden => {
            #[cfg(windows)]
            {
                windows::reveal(window, _cx)
            }

            #[cfg(all(target_os = "macos", not(test)))]
            {
                macos::reveal(window)
            }

            #[cfg(target_os = "linux")]
            {
                crate::platform::linux::map_window(window);
                true
            }

            #[cfg(not(any(windows, all(target_os = "macos", not(test)), target_os = "linux")))]
            {
                let _ = window;
                false
            }
        }
        // The user already had this window minimized. The privacy lock must
        // not undo that choice when it is released.
        WindowConcealment::Minimized | WindowConcealment::Unsupported => false,
    }
}

/// Re-enable a lock host after a native child window was concealed. Windows
/// disables an owner while a modal child is open; the child is no longer able
/// to receive input once hidden, so the lock host must be made interactive.
/// The return value records the state that existed before this call.
pub(crate) fn enable_window(window: &Window, _cx: &mut gpui::App) -> Option<bool> {
    #[cfg(windows)]
    {
        windows::enable_window(window, _cx)
    }

    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

/// Modal ownership must be checked after all child windows have been restored.
pub(crate) fn restore_modal_owner(_host: gpui::AnyWindowHandle, _cx: &mut gpui::App) {
    #[cfg(windows)]
    windows::restore_modal_owner(_host, _cx);
}

#[cfg(windows)]
mod windows;

#[cfg(all(target_os = "macos", not(test)))]
mod macos {
    use std::ptr::NonNull;

    use gpui::Window;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSView, NSWindow};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    fn ns_window(window: &Window) -> Option<objc2::rc::Retained<NSWindow>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        let view = NonNull::new(handle.ns_view.as_ptr().cast::<NSView>())?;
        unsafe { view.as_ref().window() }
    }

    pub(super) fn is_on_screen(window: &Window) -> bool {
        ns_window(window).is_some_and(|window| window.isVisible())
    }

    pub(super) fn is_minimized(window: &Window) -> bool {
        ns_window(window).is_some_and(|window| window.isMiniaturized())
    }

    pub(super) fn conceal(window: &mut Window) -> super::WindowConcealment {
        if MainThreadMarker::new().is_none() {
            return super::WindowConcealment::Unsupported;
        }
        let Some(ns_window) = ns_window(window) else {
            return super::WindowConcealment::Unsupported;
        };
        if ns_window.isMiniaturized() {
            return super::WindowConcealment::Minimized;
        }
        if !ns_window.isVisible() {
            return super::WindowConcealment::Unsupported;
        }
        unsafe { ns_window.orderOut(None) };
        if ns_window.isVisible() {
            return super::WindowConcealment::Unsupported;
        }
        end_stale_modal_sessions();
        super::WindowConcealment::Hidden
    }

    pub(super) fn reveal(window: &mut Window) -> bool {
        let Some(ns_window) = ns_window(window) else {
            return false;
        };
        unsafe { ns_window.orderFront(None) };
        ns_window.isVisible()
    }

    /// Ordering a dialog out does not end AppKit's modal session. That session
    /// can keep every other application window disabled while the lock screen
    /// is visible, so stop stale sessions that belong to concealed dialogs.
    fn end_stale_modal_sessions() {
        let Some(marker) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(marker);
        let mut stopped: Option<Retained<NSWindow>> = None;
        for _ in 0..8 {
            let Some(modal) = app.modalWindow() else {
                return;
            };
            if modal.isVisible() {
                return;
            }
            if stopped
                .as_ref()
                .is_some_and(|previous| std::ptr::eq(&**previous, &*modal))
            {
                return;
            }
            unsafe { app.stopModal() };
            stopped = Some(modal);
        }
    }
}
