use gpui::Window;

pub(crate) fn show_window(window: &mut Window, cx: &mut gpui::App) {
    #[cfg(target_os = "linux")]
    crate::platform::linux::map_window(window);

    #[cfg(windows)]
    if super::windows::win32_hwnd(window).is_some() {
        let handle = window.window_handle();
        // Win32 dispatches messages into GPUI synchronously. A deferred callback
        // still runs inside App::flush_effects, so use a foreground task here.
        cx.spawn(async move |cx| {
            if let Some(hwnd) = reveal_target(handle, cx, super::windows::win32_hwnd) {
                unsafe { show_native_window(hwnd as _) };
            }
        })
        .detach();
        return;
    }
    cx.activate(true);
    window.activate_window();
}

// AsyncApp's window update fails if the window has closed, the application is
// quitting or the App is already borrowed. Return only the resolved target so
// the borrow has ended before any native message is sent.
#[cfg(any(windows, test))]
pub(crate) fn reveal_target<T>(
    handle: gpui::AnyWindowHandle,
    cx: &mut gpui::AsyncApp,
    resolve: impl FnOnce(&Window) -> Option<T>,
) -> Option<T> {
    handle
        .update(cx, |_, window, cx| {
            let controller = cx.try_global::<crate::app_shell::DesktopControllerGlobal>()?;
            if !controller.0.read(cx).permits_window_reveal(handle) {
                return None;
            }
            resolve(window)
        })
        .ok()
        .flatten()
}

#[cfg(windows)]
pub(crate) fn restore_maximized_child(window: &Window, cx: &mut gpui::App) -> bool {
    if !window.is_maximized() || super::windows::win32_hwnd(window).is_none() {
        return false;
    }
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_RESTORE, ShowWindow};
        let Some(hwnd) = reveal_target(handle, cx, |window| {
            window
                .is_maximized()
                .then(|| super::windows::win32_hwnd(window))
                .flatten()
        }) else {
            return;
        };
        unsafe { ShowWindow(hwnd as _, SW_RESTORE) };
        // Native restoration can finish before GPUI processes its resize event.
        let _ = handle.update(cx, |_, window, cx| window.bounds_changed(cx));
    })
    .detach();
    true
}

#[cfg(windows)]
unsafe fn show_native_window(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };

    // SW_RESTORE also unmaximizes; only minimized windows need restoring.
    unsafe {
        let command = if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(hwnd, command);
        // SW_SHOW leaves an already-visible window inactive. Another
        // HWND may still be active, and GPUI uses GetActiveWindow as the
        // owner of a new dialog. Select the real owner synchronously.
        SetForegroundWindow(hwnd);
        SetActiveWindow(hwnd);
        SetFocus(hwnd);
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn showing_native_window_preserves_size_and_activates_before_opening_dialogs() {
        use super::show_native_window;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, SetActiveWindow};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, IsIconic, IsWindowVisible, IsZoomed, SW_HIDE,
            SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, ShowWindow, WS_OVERLAPPEDWINDOW,
        };

        struct NativeWindow(windows_sys::Win32::Foundation::HWND);
        impl Drop for NativeWindow {
            fn drop(&mut self) {
                unsafe { DestroyWindow(self.0) };
            }
        }

        unsafe {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let create_window = || {
                NativeWindow(CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    WS_OVERLAPPEDWINDOW,
                    0,
                    0,
                    320,
                    240,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ))
            };
            let window = create_window();
            let other_window = create_window();
            assert!(!window.0.is_null(), "create native test window");
            assert!(!other_window.0.is_null(), "create other window");

            ShowWindow(window.0, SW_MAXIMIZE);
            assert_ne!(IsZoomed(window.0), 0);
            for state in [None, Some(SW_HIDE), Some(SW_MINIMIZE)] {
                if let Some(state) = state {
                    ShowWindow(window.0, state);
                }
                SetActiveWindow(other_window.0);
                assert_eq!(GetActiveWindow(), other_window.0);
                show_native_window(window.0);
                assert_eq!(
                    GetActiveWindow(),
                    window.0,
                    "dialog must resolve the main window as its owner immediately"
                );
                assert_ne!(IsWindowVisible(window.0), 0);
                assert_eq!(IsIconic(window.0), 0);
                assert_ne!(IsZoomed(window.0), 0, "preserve maximized state");
            }

            ShowWindow(window.0, SW_RESTORE);
            for state in [None, Some(SW_HIDE), Some(SW_MINIMIZE)] {
                if let Some(state) = state {
                    ShowWindow(window.0, state);
                }
                SetActiveWindow(other_window.0);
                assert_eq!(GetActiveWindow(), other_window.0);
                show_native_window(window.0);
                assert_eq!(
                    GetActiveWindow(),
                    window.0,
                    "dialog must resolve the main window as its owner immediately"
                );
                assert_ne!(IsWindowVisible(window.0), 0);
                assert_eq!(IsIconic(window.0), 0);
                assert_eq!(IsZoomed(window.0), 0, "preserve normal state");
            }
        }
    }
}
