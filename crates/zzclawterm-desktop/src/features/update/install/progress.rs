use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::time::Duration;

use rust_i18n::t;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush, DEFAULT_CHARSET,
    DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW, GetStockObject, HDC, HGDIOBJ,
    LineTo, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MoveToEx, NULL_BRUSH,
    NULL_PEN, OUT_DEFAULT_PRECIS, PS_SOLID, RoundRect, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetWindowLongPtrW, HTCLIENT, HWND_TOPMOST,
    IDC_ARROW, LoadCursorW, MA_NOACTIVATE, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WM_CLOSE, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NCCREATE,
    WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use zzclawterm_updater::install::UpdateStage;
use zzclawterm_updater::progress::ProgressAppearance;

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
    appearance: ProgressAppearance,
    dpi: u32,
}

impl PopupState {
    fn new(appearance: ProgressAppearance) -> Self {
        Self {
            title: t!("updater.installing").to_string(),
            stage: UpdateStage::Waiting,
            error: None,
            dismissed: false,
            appearance: appearance.normalized(),
            dpi: 96,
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

    fn close_bounds(width: i32, dpi: u32) -> RECT {
        let right = width - scale(16, dpi);
        let side = scale(CLOSE_SIZE, dpi);
        let top = scale(12, dpi);
        RECT {
            left: right - side,
            top,
            right,
            bottom: top + side,
        }
    }

    fn close_hit(&self, width: i32, x: i32, y: i32) -> bool {
        let bounds = Self::close_bounds(width, self.dpi);
        x >= bounds.left && x < bounds.right && y >= bounds.top && y < bounds.bottom
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((i64::from(value) * i64::from(dpi.max(96)) + 48) / 96).clamp(0, i64::from(i32::MAX)) as i32
}

unsafe fn draw_text(
    dc: HDC,
    text: &str,
    rect: RECT,
    size: i32,
    color: COLORREF,
    family: &str,
    dpi: u32,
) {
    let face = wide(family);
    let font = unsafe {
        CreateFontW(
            -scale(size, dpi),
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
                | windows_sys::Win32::Graphics::Gdi::DT_WORDBREAK
                | windows_sys::Win32::Graphics::Gdi::DT_END_ELLIPSIS,
        );
        SelectObject(dc, previous);
        DeleteObject(font as HGDIOBJ);
    }
}

fn color(value: u32) -> COLORREF {
    ((value & 0x0000ff) << 16) | (value & 0x00ff00) | ((value & 0xff0000) >> 16)
}

unsafe fn fill_color(dc: HDC, rect: &RECT, value: u32) {
    let brush = unsafe { CreateSolidBrush(color(value)) };
    if brush.is_null() {
        return;
    }
    unsafe {
        FillRect(dc, rect, brush);
        DeleteObject(brush as HGDIOBJ);
    }
}

unsafe fn stroke_rounded(dc: HDC, rect: RECT, radius: i32, value: u32) {
    let pen = unsafe { CreatePen(PS_SOLID, 1, color(value)) };
    if pen.is_null() {
        return;
    }
    let old_pen = unsafe { SelectObject(dc, pen as HGDIOBJ) };
    let old_brush = unsafe { SelectObject(dc, GetStockObject(NULL_BRUSH) as HGDIOBJ) };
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
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen as HGDIOBJ);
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

unsafe fn draw_close(dc: HDC, rect: RECT, color: COLORREF, dpi: u32) {
    let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
    if pen.is_null() {
        return;
    }
    let previous = unsafe { SelectObject(dc, pen as HGDIOBJ) };
    let inset = scale(6, dpi);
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

    let appearance = &state.appearance;
    let text = color(appearance.text);
    let muted = color(appearance.text_secondary);
    let rail = color(appearance.fill_secondary);
    let accent = if state.error.is_some() {
        color(appearance.error)
    } else {
        color(appearance.primary)
    };

    unsafe {
        fill_color(dc, &client, appearance.background);
        stroke_rounded(
            dc,
            RECT {
                right: client.right - 1,
                bottom: client.bottom - 1,
                ..client
            },
            scale((appearance.border_radius as i32 * 2).max(8), state.dpi),
            appearance.border,
        );
        draw_text(
            dc,
            &state.title,
            RECT {
                left: scale(18, state.dpi),
                top: scale(16, state.dpi),
                right: client.right - scale(48, state.dpi),
                bottom: scale(42, state.dpi),
            },
            appearance.font_size.saturating_add(2) as i32,
            text,
            &appearance.font_family,
            state.dpi,
        );
        let stage = stage_label(state.stage);
        let message = state.error.as_deref().unwrap_or(stage.as_str());
        draw_text(
            dc,
            message,
            RECT {
                left: scale(18, state.dpi),
                top: scale(48, state.dpi),
                right: client.right - scale(18, state.dpi),
                bottom: scale(82, state.dpi),
            },
            appearance.font_size as i32,
            if state.error.is_some() { accent } else { muted },
            &appearance.font_family,
            state.dpi,
        );
        let bar = RECT {
            left: scale(18, state.dpi),
            top: scale(94, state.dpi),
            right: client.right - scale(18, state.dpi),
            bottom: scale(101, state.dpi),
        };
        fill_rounded(dc, bar, scale(4, state.dpi), rail);
        let active = RECT {
            right: bar.left + ((bar.right - bar.left) * state.percent() / 100).max(4),
            ..bar
        };
        fill_rounded(dc, active, scale(4, state.dpi), accent);
        draw_close(
            dc,
            PopupState::close_bounds(client.right, state.dpi),
            muted,
            state.dpi,
        );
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
                    place_window(hwnd, &mut *state);
                    return 0;
                }
                WM_DPICHANGED => {
                    place_window(hwnd, &mut *state);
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
    let radius = (state.appearance.border_radius as i32 * 2).max(8);
    let region =
        unsafe { CreateRoundRectRgn(0, 0, WINDOW_WIDTH + 1, WINDOW_HEIGHT + 1, radius, radius) };
    if !region.is_null() {
        unsafe { windows_sys::Win32::Graphics::Gdi::SetWindowRgn(hwnd, region, 1) };
    }
    Some(hwnd)
}

unsafe fn place_window(hwnd: HWND, state: &mut PopupState) {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    state.dpi = dpi;
    let width = scale(WINDOW_WIDTH, dpi);
    let height = scale(WINDOW_HEIGHT, dpi);
    let margin = scale(WINDOW_MARGIN, dpi);
    let mut cursor = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cursor) };
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (right, bottom) = if !monitor.is_null()
        && unsafe { GetMonitorInfoW(monitor, &mut info) } != 0
    {
        (info.rcWork.right, info.rcWork.bottom)
    } else {
        (
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CXSCREEN) },
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CYSCREEN) },
        )
    };
    let radius = scale((state.appearance.border_radius as i32 * 2).max(8), dpi);
    let region = unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius) };
    if !region.is_null() {
        unsafe { windows_sys::Win32::Graphics::Gdi::SetWindowRgn(hwnd, region, 1) };
    }
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            right - width - margin,
            bottom - height - margin,
            width,
            height,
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
    appearance: ProgressAppearance,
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

    let mut state = Box::new(PopupState::new(appearance));
    let hwnd = unsafe { create_window(&mut state) };
    if let Some(hwnd) = hwnd {
        unsafe {
            place_window(hwnd, &mut state);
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
    use super::{PopupState, ProgressAppearance, UpdateStage, WINDOW_WIDTH, display_error};

    #[test]
    fn progress_percent_tracks_install_stages() {
        let mut state = PopupState::new(ProgressAppearance::default());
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
        let mut state = PopupState::new(ProgressAppearance::default());
        state.error = Some("failure".to_owned());
        assert_eq!(state.percent(), 100);

        let error = display_error(&"x".repeat(200));
        assert_eq!(error.chars().count(), 121);
        assert!(error.ends_with('…'));
    }

    #[test]
    fn close_button_hit_testing_uses_client_coordinates() {
        let state = PopupState::new(ProgressAppearance::default());
        let bounds = PopupState::close_bounds(WINDOW_WIDTH, 96);
        assert!(state.close_hit(WINDOW_WIDTH, bounds.left, bounds.top));
        assert!(state.close_hit(WINDOW_WIDTH, bounds.right - 1, bounds.bottom - 1));
        assert!(!state.close_hit(WINDOW_WIDTH, bounds.left - 1, bounds.top));
        assert!(!state.close_hit(WINDOW_WIDTH, bounds.right, bounds.bottom));
    }
}
