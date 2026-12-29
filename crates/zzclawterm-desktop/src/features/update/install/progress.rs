use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::time::Duration;

use rust_i18n::t;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_BTNFACE, COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontW,
    CreatePen, CreateRoundRectRgn, CreateSolidBrush, DEFAULT_CHARSET, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetMonitorInfoW, GetStockObject, GetSysColor, GetSysColorBrush, HDC,
    HGDIOBJ, LineTo, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MoveToEx, NULL_PEN,
    OUT_DEFAULT_PRECIS, PS_SOLID, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetWindowLongPtrW, HTCLIENT, HWND_TOPMOST,
    IDC_ARROW, LoadCursorW, MA_NOACTIVATE, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_NCCREATE, WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use zzclawterm_updater::install::UpdateStage;

const WINDOW_WIDTH: i32 = 360;
const WINDOW_HEIGHT: i32 = 132;
const WINDOW_MARGIN: i32 = 16;
const CLOSE_SIZE: i32 = 22;

fn stage_label(stage: UpdateStage) -> String {
    match stage {
        UpdateStage::Waiting => t!("updater.waitingForExit").to_string(),
        UpdateStage::BackingUp => t!("updater.backingUpInstall").to_string(),
        UpdateStage::Installing => t!("updater.applyingInstall").to_string(),
        UpdateStage::Replacing => t!("updater.replacingFiles").to_string(),
        UpdateStage::Starting => t!("updater.startingUpdatedApp").to_string(),
    }
}

enum Event {
    Stage(UpdateStage),
    Finished(Result<(), String>),
}

struct PopupState {
    title: String,
    stage: UpdateStage,
    error: Option<String>,
    dismissed: bool,
}

impl PopupState {
    fn new() -> Self {
        Self {
            title: t!("updater.installing").to_string(),
            stage: UpdateStage::Waiting,
            error: None,
            dismissed: false,
        }
    }

    fn percent(&self) -> i32 {
        if self.error.is_some() {
            return 100;
        }
        match self.stage {
            UpdateStage::Waiting => 12,
            UpdateStage::BackingUp => 34,
            UpdateStage::Installing => 62,
            UpdateStage::Replacing => 84,
            UpdateStage::Starting => 96,
        }
    }

    fn close_bounds(width: i32) -> RECT {
        let right = width - 16;
        RECT {
            left: right - CLOSE_SIZE,
            top: 12,
            right,
            bottom: 12 + CLOSE_SIZE,
        }
    }

    fn close_hit(&self, width: i32, x: i32, y: i32) -> bool {
        let bounds = Self::close_bounds(width);
        x >= bounds.left && x < bounds.right && y >= bounds.top && y < bounds.bottom
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
}

unsafe fn draw_text(dc: HDC, text: &str, rect: RECT, size: i32, color: COLORREF) {
    let face = wide("Segoe UI");
    let font = unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            0,
            5,
            0,
            face.as_ptr(),
        )
    };
    if font.is_null() {
        return;
    }
    let previous = unsafe { SelectObject(dc, font as HGDIOBJ) };
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let mut bounds = rect;
        let mut value: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            dc,
            value.as_mut_ptr(),
            value.len().min(i32::MAX as usize) as i32,
            &mut bounds,
            windows_sys::Win32::Graphics::Gdi::DT_NOPREFIX
                | windows_sys::Win32::Graphics::Gdi::DT_WORDBREAK,
        );
        SelectObject(dc, previous);
        DeleteObject(font as HGDIOBJ);
    }
}

unsafe fn fill_rounded(dc: HDC, rect: RECT, radius: i32, color: COLORREF) {
    let brush = unsafe { CreateSolidBrush(color) };
    if brush.is_null() {
        return;
    }
    let old_brush = unsafe { SelectObject(dc, brush as HGDIOBJ) };
    let old_pen = unsafe { SelectObject(dc, GetStockObject(NULL_PEN) as HGDIOBJ) };
    unsafe {
        RoundRect(
            dc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        DeleteObject(brush as HGDIOBJ);
    }
}

unsafe fn draw_close(dc: HDC, rect: RECT, color: COLORREF) {
    let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
    if pen.is_null() {
        return;
    }
    let previous = unsafe { SelectObject(dc, pen as HGDIOBJ) };
    let inset = 6;
    unsafe {
        MoveToEx(dc, rect.left + inset, rect.top + inset, null_mut());
        LineTo(dc, rect.right - inset, rect.bottom - inset);
        MoveToEx(dc, rect.right - inset, rect.top + inset, null_mut());
        LineTo(dc, rect.left + inset, rect.bottom - inset);
        SelectObject(dc, previous);
        DeleteObject(pen as HGDIOBJ);
    }
}

fn display_error(error: &str) -> String {
    const MAX_ERROR_CHARS: usize = 120;
    let single_line = error.lines().next().unwrap_or_default().trim();
    let mut value = single_line
        .chars()
        .take(MAX_ERROR_CHARS)
        .collect::<String>();
    if single_line.chars().count() > MAX_ERROR_CHARS {
        value.push('…');
    }
    if value.is_empty() {
        t!("updater.updateFailed").to_string()
    } else {
        value
    }
}

unsafe fn paint(hwnd: HWND, state: &PopupState) {
    let mut paint = unsafe { std::mem::zeroed() };
    let dc = unsafe { BeginPaint(hwnd, &mut paint) };
    if dc.is_null() {
        return;
    }
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) };

    let text = unsafe { GetSysColor(COLOR_WINDOWTEXT) };
    let muted = unsafe { GetSysColor(windows_sys::Win32::Graphics::Gdi::COLOR_GRAYTEXT) };
    let rail = unsafe { GetSysColor(COLOR_BTNFACE) };
    let accent = if state.error.is_some() {
        rgb(196, 56, 56)
    } else {
        unsafe { GetSysColor(COLOR_HIGHLIGHT) }
    };

    unsafe {
        FillRect(dc, &client, GetSysColorBrush(COLOR_WINDOW));
        draw_text(
            dc,
            &state.title,
            RECT {
                left: 18,
                top: 16,
                right: client.right - 48,
                bottom: 42,
            },
            16,
            text,
        );
        let stage = stage_label(state.stage);
        let message = state.error.as_deref().unwrap_or(stage.as_str());
        draw_text(
            dc,
            message,
            RECT {
                left: 18,
                top: 48,
                right: client.right - 18,
                bottom: 82,
            },
            13,
            if state.error.is_some() { accent } else { muted },
        );
        let bar = RECT {
            left: 18,
            top: 94,
            right: client.right - 18,
            bottom: 101,
        };
        fill_rounded(dc, bar, 4, rail);
        let active = RECT {
            right: bar.left + ((bar.right - bar.left) * state.percent() / 100).max(4),
            ..bar
        };
        fill_rounded(dc, active, 4, accent);
        draw_close(dc, PopupState::close_bounds(client.right), muted);
        EndPaint(hwnd, &paint);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    unsafe {
        if message == WM_NCCREATE {
            let create =
                &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
        if !state.is_null() {
            match message {
                WM_PAINT => {
                    paint(hwnd, &*state);
                    return 0;
                }
                WM_ERASEBKGND => return 1,
                WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
                WM_NCHITTEST => return HTCLIENT as isize,
                WM_LBUTTONUP => {
                    let x = (lparam as u16) as i16 as i32;
                    let y = ((lparam >> 16) as u16) as i16 as i32;
                    let mut client = RECT::default();
                    GetClientRect(hwnd, &mut client);
                    if (*state).close_hit(client.right, x, y) {
                        (*state).dismissed = true;
                        ShowWindow(hwnd, SW_HIDE);
                    }
                    return 0;
                }
                WM_CLOSE => {
                    (*state).dismissed = true;
                    ShowWindow(hwnd, SW_HIDE);
                    return 0;
                }
                WM_KEYDOWN if wparam as u32 == 0x1b => {
                    (*state).dismissed = true;
                    ShowWindow(hwnd, SW_HIDE);
                    return 0;
                }
                WM_DISPLAYCHANGE => {
                    place_window(hwnd);
                    return 0;
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, message, wparam, lparam)
    }
}

unsafe fn register_window_class() -> Option<*mut c_void> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let instance = unsafe { GetModuleHandleW(null()) } as *mut c_void;
    let registered = REGISTERED.get_or_init(|| unsafe {
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: windows_sys::w!("ZzClawTermUpdateProgress"),
            ..Default::default()
        }) != 0
    });
    (*registered).then_some(instance)
}

unsafe fn create_window(state: &mut PopupState) -> Option<HWND> {
    let instance = unsafe { register_window_class()? };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            windows_sys::w!("ZzClawTermUpdateProgress"),
            windows_sys::w!("ZzClawTerm"),
            WS_POPUP,
            0,
            0,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            null_mut(),
            null_mut(),
            instance,
            (state as *mut PopupState).cast::<c_void>(),
        )
    };
    if hwnd.is_null() {
        return None;
    }
    let region = unsafe { CreateRoundRectRgn(0, 0, WINDOW_WIDTH + 1, WINDOW_HEIGHT + 1, 20, 20) };
    if !region.is_null() {
        unsafe { windows_sys::Win32::Graphics::Gdi::SetWindowRgn(hwnd, region, 1) };
    }
    Some(hwnd)
}

unsafe fn place_window(hwnd: HWND) {
    let mut cursor = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cursor) };
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (left, bottom) =
        if !monitor.is_null() && unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
            (info.rcWork.left, info.rcWork.bottom)
        } else {
            (0, unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(1)
            })
        };
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            left + WINDOW_MARGIN,
            bottom - WINDOW_HEIGHT - WINDOW_MARGIN,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

fn process_messages() {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub(super) fn run(
    language: &str,
    operation: impl FnOnce(&mut dyn FnMut(UpdateStage)) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let i18n_ready = crate::preload_i18n().is_ok();
    if i18n_ready {
        crate::i18n::apply_locale(language);
    }
    let (tx, rx) = mpsc::channel();
    let worker = crate::thread_owner::spawn_joinable("zzclawterm-update", move || {
        let mut report = |stage| {
            let _ = tx.send(Event::Stage(stage));
        };
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| operation(&mut report)))
                .unwrap_or_else(|_| Err("update helper panicked".to_string()));
        let _ = tx.send(Event::Finished(result.clone()));
        result
    })
    .map_err(|error| format!("failed to start update helper: {error}"))?;

    if !i18n_ready {
        return worker
            .join()
            .map_err(|_| "update helper panicked".to_string())?;
    }

    let mut state = Box::new(PopupState::new());
    let hwnd = unsafe { create_window(&mut state) };
    if let Some(hwnd) = hwnd {
        unsafe {
            place_window(hwnd);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }

    let mut result = None;
    loop {
        while let Ok(event) = rx.try_recv() {
            match event {
                Event::Stage(stage) => state.stage = stage,
                Event::Finished(value) => {
                    if let Err(error) = &value {
                        state.title = t!("updater.updateFailed").to_string();
                        state.error = Some(display_error(error));
                    }
                    result = Some(value);
                }
            }
            if let Some(hwnd) = hwnd {
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, null(), 0);
                }
            }
        }

        if hwnd.is_some() {
            process_messages();
        }
        if result.as_ref().is_some_and(Result::is_ok)
            || (result.is_some() && state.dismissed)
            || (hwnd.is_none() && result.is_some())
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }

    if let Some(hwnd) = hwnd {
        unsafe { DestroyWindow(hwnd) };
    }
    worker
        .join()
        .map_err(|_| "update helper panicked".to_string())?
}

#[cfg(test)]
mod tests {
    use super::{PopupState, UpdateStage, WINDOW_WIDTH, display_error};

    #[test]
    fn progress_percent_tracks_install_stages() {
        let mut state = PopupState::new();
        assert_eq!(state.percent(), 12);

        state.stage = UpdateStage::BackingUp;
        assert_eq!(state.percent(), 34);
        state.stage = UpdateStage::Installing;
        assert_eq!(state.percent(), 62);
        state.stage = UpdateStage::Replacing;
        assert_eq!(state.percent(), 84);
        state.stage = UpdateStage::Starting;
        assert_eq!(state.percent(), 96);
    }

    #[test]
    fn failed_progress_is_complete_and_error_is_bounded() {
        let mut state = PopupState::new();
        state.error = Some("failure".to_owned());
        assert_eq!(state.percent(), 100);

        let error = display_error(&"x".repeat(200));
        assert_eq!(error.chars().count(), 121);
        assert!(error.ends_with('…'));
    }

    #[test]
    fn close_button_hit_testing_uses_client_coordinates() {
        let state = PopupState::new();
        let bounds = PopupState::close_bounds(WINDOW_WIDTH);
        assert!(state.close_hit(WINDOW_WIDTH, bounds.left, bounds.top));
        assert!(state.close_hit(WINDOW_WIDTH, bounds.right - 1, bounds.bottom - 1));
        assert!(!state.close_hit(WINDOW_WIDTH, bounds.left - 1, bounds.top));
        assert!(!state.close_hit(WINDOW_WIDTH, bounds.right, bounds.bottom));
    }
}
