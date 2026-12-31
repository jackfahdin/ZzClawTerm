//! Keep GPUI's roots alive for persistence callbacks after the windows leave the screen.
use super::DesktopController;
use crate::platform::privacy_lock::{self, WindowConcealment};
use gpui::{AnyWindowHandle, Context, Task};
use zzclawterm_core::WorkspaceId;

/// The controller admits only one workspace close or process quit at a time.
pub(super) struct ShutdownWindows {
    hidden: Vec<(AnyWindowHandle, WindowConcealment)>,
    // Cancelling a close must also cancel any pending native hide.
    _task: Task<()>,
}

impl DesktopController {
    pub(in crate::app_shell) fn hide_for_process_quit(&mut self, cx: &mut Context<Self>) {
        if self.shutdown_windows.is_some() {
            return;
        }
        // A pending hide belongs to the shortcut, not the shutdown path.
        #[cfg(target_os = "linux")]
        {
            self.quake.withdrawal = None;
        }
        let handles = self
            .windows
            .iter()
            .filter(|(id, entry)| {
                (!self.privacy_lock.engaged() && !self.quake.hidden.contains_key(id))
                    || self.privacy_lock.keeps_window(entry.handle)
            })
            .map(|(_, entry)| entry.handle)
            .collect();
        self.hide_shutdown_windows(handles, cx);
    }

    pub(super) fn hide_for_workspace_close(&mut self, id: WorkspaceId, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        {
            self.quake.withdrawal = None;
        }
        if let Some(entry) = self.windows.get(&id)
            && ((!self.privacy_lock.engaged() && !self.quake.hidden.contains_key(&id))
                || self.privacy_lock.keeps_window(entry.handle))
        {
            self.hide_shutdown_windows(vec![entry.handle], cx);
        }
    }

    fn hide_shutdown_windows(&mut self, handles: Vec<AnyWindowHandle>, cx: &mut Context<Self>) {
        // A native close callback may still own the window. Run after that
        // borrow ends without waiting for a frame on a hidden surface.
        let task = cx.spawn(async move |this, cx| {
            #[cfg(target_os = "linux")]
            let mut x11 = Vec::new();
            let _ = this.update(cx, |controller, cx| {
                #[cfg(target_os = "linux")]
                if controller.shutdown_windows.is_none() {
                    return;
                }
                #[cfg(not(target_os = "linux"))]
                let Some(windows) = &mut controller.shutdown_windows else {
                    return;
                };
                for handle in handles {
                    #[cfg(target_os = "linux")]
                    if let Ok(Some(id)) = handle.update(cx, |_, window, _| {
                        crate::platform::linux::x11_window_id(window)
                    }) {
                        x11.push((handle, id));
                    }
                    // Wayland has no reversible conceal operation on this GPUI.
                    #[cfg(not(target_os = "linux"))]
                    if let Ok(state @ WindowConcealment::Hidden) =
                        handle.update(cx, |_, window, cx| privacy_lock::conceal(window, cx))
                    {
                        windows.hidden.push((handle, state));
                    }
                }
            });
            #[cfg(target_os = "linux")]
            if !x11.is_empty() {
                use crate::platform::linux;
                let ids = x11.iter().map(|(_, id)| *id).collect();
                let saved = cx
                    .background_executor()
                    .spawn(async move { linux::prepare_withdrawals(ids) })
                    .await;
                let _ = this.update(cx, |controller, cx| {
                    let Some(windows) = &mut controller.shutdown_windows else {
                        return;
                    };
                    for (id, state) in saved.unwrap_or_default().visible {
                        let Some(&(handle, _)) = x11.iter().find(|(_, key)| *key == id) else {
                            continue;
                        };
                        if let Ok(hidden @ WindowConcealment::Withdrawn(_)) =
                            handle.update(cx, |_, window, _| linux::withdraw(window, id, state))
                        {
                            windows.hidden.push((handle, hidden));
                        }
                    }
                });
            }
        });
        self.shutdown_windows = Some(ShutdownWindows {
            hidden: Vec::new(),
            _task: task,
        });
    }

    pub(super) fn restore_shutdown_windows(&mut self, cx: &mut Context<Self>) {
        let Some(windows) = self.shutdown_windows.take() else {
            return;
        };
        for (handle, state) in windows.hidden.into_iter().rev() {
            let _ = handle.update(cx, |_, window, cx| privacy_lock::reveal(window, state, cx));
        }
    }
}
