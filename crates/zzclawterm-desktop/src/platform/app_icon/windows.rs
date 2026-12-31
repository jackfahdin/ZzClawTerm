mod shortcuts;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{HWND, PROPERTYKEY},
        Storage::EnhancedStorage::{
            PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand,
            PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource,
        },
        System::{Com::StructuredStorage::PROPVARIANT, Variant::VT_LPWSTR},
        UI::Shell::{
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            SHStrDupW,
        },
    },
    core::{HSTRING, Result},
};
use zzclawterm_core::app_identity::AppFlavor;

fn set_text(store: &IPropertyStore, key: &PROPERTYKEY, value: &str) -> Result<()> {
    // The shell requires VT_LPWSTR, whereas PROPVARIANT::from(&str) builds VT_BSTR.
    // SHStrDupW allocates with the COM allocator used by PROPVARIANT's destructor.
    let mut variant = PROPVARIANT::default();
    unsafe {
        let fields = &mut *variant.Anonymous.Anonymous;
        fields.Anonymous.pwszVal = SHStrDupW(&HSTRING::from(value))?;
        fields.vt = VT_LPWSTR;
        store.SetValue(key, &variant)
    }
}

fn set_taskbar_resource(hwnd: HWND, path: &Path) -> Result<()> {
    let flavor = AppFlavor::current();
    let executable = std::env::current_exe()?;
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd)? };
    // Explorer reads the relaunch metadata when the window ID is assigned.
    set_text(
        &store,
        &PKEY_AppUserModel_RelaunchCommand,
        &format!("\"{}\"", executable.display()),
    )?;
    set_text(
        &store,
        &PKEY_AppUserModel_RelaunchDisplayNameResource,
        flavor.display_name(),
    )?;
    set_text(
        &store,
        &PKEY_AppUserModel_RelaunchIconResource,
        &format!("{},0", path.display()),
    )?;
    set_text(
        &store,
        &PKEY_AppUserModel_ID,
        flavor.application_identifier(),
    )?;
    unsafe { store.Commit() }
}

use crate::platform::windows::win32_hwnd;
use gpui::{AnyWindowHandle, App, AsyncApp, Global, WindowId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, SendMessageW, WM_SETICON,
};

struct Icon(HICON);
impl Icon {
    fn new(png: &[u8], size: i32) -> Option<Self> {
        // Windows accepts a PNG as an RT_ICON resource. Without LR_SHARED
        // we own the returned HICON and may destroy it after replacement.
        let icon = unsafe {
            CreateIconFromResourceEx(
                png.as_ptr(),
                png.len().try_into().ok()?,
                1,
                0x30000,
                size,
                size,
                0,
            )
        };
        (!icon.is_null()).then(|| Self(icon))
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

#[derive(Default)]
struct WindowIcons {
    current: Option<Rc<[Icon; 2]>>,
    resource: Option<PathBuf>,
    refreshing: bool,
    apply_scheduled: bool,
    // WM_SETICON borrows both handles for the entire lifetime of the window.
    installed: HashMap<WindowId, Rc<[Icon; 2]>>,
}
impl Global for WindowIcons {}

pub(super) fn install(
    images: &[Vec<u8>; 2],
    resource: Option<&Path>,
    installed: bool,
    cx: &mut App,
) {
    let (Some(small), Some(big)) = (Icon::new(&images[0], 32), Icon::new(&images[1], 64)) else {
        tracing::warn!("could not create native window icons");
        return;
    };
    if !cx.has_global::<WindowIcons>() {
        cx.on_window_closed(|cx, id| {
            if cx.has_global::<WindowIcons>() {
                cx.global_mut::<WindowIcons>().installed.remove(&id);
            }
        })
        .detach();
    }
    let state = cx.default_global::<WindowIcons>();
    state.current = Some(Rc::new([small, big]));
    state.resource = resource.map(Path::to_owned);
    schedule_apply_pending(cx);
    if installed {
        refresh_shortcuts(cx);
    }
}

// Serialize shortcut writes. When another selection arrives during a save,
// apply only the newest pending resource after the worker exits.
fn refresh_shortcuts(cx: &mut App) {
    let state = cx.global_mut::<WindowIcons>();
    let Some(resource) = state.resource.clone() else {
        return;
    };
    if state.refreshing {
        return;
    }
    state.refreshing = true;
    cx.spawn(async move |cx| {
        let path = resource.clone();
        let success = cx
            .background_executor()
            .spawn(async move {
                crate::thread_owner::spawn_joinable("zzclawterm-shortcut-icons", move || {
                    shortcuts::refresh(&path).is_ok()
                })
                .is_ok_and(|thread| thread.join().unwrap_or(false))
            })
            .await;
        if !success {
            tracing::warn!("could not refresh taskbar shortcuts");
        }
        cx.update(|cx| {
            let state = cx.global_mut::<WindowIcons>();
            state.refreshing = false;
            if state.resource.as_ref() != Some(&resource) {
                refresh_shortcuts(cx);
            }
        });
    })
    .detach();
}

pub(super) fn schedule_apply_pending(cx: &mut App) {
    if !cx
        .try_global::<WindowIcons>()
        .is_some_and(|state| state.current.is_some() && !state.apply_scheduled)
    {
        return;
    }
    cx.global_mut::<WindowIcons>().apply_scheduled = true;
    // Window options are prepared before registration. Collect handles after
    // open_window_sync returns, then leave flush_effects before invoking COM
    // or WM_SETICON, both of which can dispatch messages back into GPUI.
    cx.defer(|cx| {
        cx.global_mut::<WindowIcons>().apply_scheduled = false;
        let handles = cx.windows();
        cx.spawn(async move |cx| {
            for handle in handles {
                apply_window_icon(handle, cx);
            }
        })
        .detach();
    });
}

fn apply_window_icon(handle: AnyWindowHandle, cx: &mut AsyncApp) {
    let id = handle.window_id();
    let Ok(Some((hwnd, icons, resource))) = handle.update(cx, |_, window, cx| {
        let state = cx.try_global::<WindowIcons>()?;
        let icons = state.current.as_ref()?;
        if state
            .installed
            .get(&id)
            .is_some_and(|prev| Rc::ptr_eq(prev, icons))
        {
            return None;
        }
        Some((win32_hwnd(window)?, icons.clone(), state.resource.clone()))
    }) else {
        return;
    };
    if let Some(path) = &resource
        && set_taskbar_resource(HWND(hwnd as _), path).is_err()
    {
        tracing::warn!("could not update taskbar icon resource");
    }
    // COM may have closed the window or a newer selection may have superseded
    // this one. Pin the new icons before sending either message, and keep the
    // previous pair alive until both native slots have been replaced.
    let Ok(Some(_previous)) = handle.update(cx, |_, window, cx| {
        let state = cx.global_mut::<WindowIcons>();
        if win32_hwnd(window)? != hwnd || !Rc::ptr_eq(state.current.as_ref()?, &icons) {
            return None;
        }
        Some(state.installed.insert(id, icons.clone()))
    }) else {
        return;
    };
    unsafe {
        SendMessageW(
            hwnd as _,
            WM_SETICON,
            ICON_SMALL as usize,
            icons[0].0 as isize,
        );
        SendMessageW(
            hwnd as _,
            WM_SETICON,
            ICON_BIG as usize,
            icons[1].0 as isize,
        );
    }
}
