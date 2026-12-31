//! Process-wide window ownership for the application privacy lock.

use gpui::{AnyWindowHandle, App};

use crate::platform::privacy_lock::{self, WindowConcealment};

struct ConcealedWindow {
    handle: AnyWindowHandle,
    concealment: WindowConcealment,
}

#[derive(Default)]
pub(crate) struct PrivacyShield {
    host: Option<AnyWindowHandle>,
    host_was_disabled: bool,
    concealed: Vec<ConcealedWindow>,
}

impl PrivacyShield {
    pub(crate) fn engaged(&self) -> bool {
        self.host.is_some()
    }

    /// The window that remains visible and renders the lock screen.
    pub(crate) fn lock_window(&self) -> Option<AnyWindowHandle> {
        self.host
    }

    pub(crate) fn keeps_window(&self, handle: AnyWindowHandle) -> bool {
        self.host == Some(handle)
    }

    pub(crate) fn engage(
        &mut self,
        preferred: Option<AnyWindowHandle>,
        already_hidden: &[AnyWindowHandle],
        cx: &mut App,
    ) {
        if self.engaged() {
            return;
        }
        // The platform stack includes native child/dialog windows that are not
        // guaranteed to appear in the registry order returned by `windows()`.
        // Keep both collections, preserving the native order where available.
        let mut windows = cx.window_stack().unwrap_or_default();
        for handle in cx.windows() {
            if !windows.contains(&handle) {
                windows.push(handle);
            }
        }
        let visible = windows
            .iter()
            .copied()
            // GPUI may not yet have delivered the native unmap event.
            // A different owner will reveal these windows after unlock.
            .filter(|handle| !already_hidden.contains(handle))
            .filter(|handle| {
                handle
                    .update(cx, |_, window, _| privacy_lock::is_on_screen(window))
                    .unwrap_or(false)
            })
            .collect::<Vec<_>>();
        let host = preferred
            .filter(|handle| visible.contains(handle))
            .or_else(|| visible.first().copied())
            .or_else(|| preferred.filter(|handle| windows.contains(handle)))
            .or_else(|| windows.first().copied());
        self.host = host;
        for handle in visible {
            if Some(handle) == host {
                continue;
            }
            self.conceal(handle, cx);
        }
        self.ensure_host_interactive(cx);
    }

    pub(crate) fn conceal_new_window(&mut self, handle: AnyWindowHandle, cx: &mut App) {
        if !self.engaged() || self.keeps_window(handle) {
            return;
        }
        if self.concealed.iter().any(|window| window.handle == handle) {
            return;
        }
        #[cfg(windows)]
        self.concealed.push(ConcealedWindow {
            handle,
            concealment: WindowConcealment::PendingInitialShow,
        });
        #[cfg(not(windows))]
        self.conceal(handle, cx);
        self.ensure_host_interactive(cx);
    }

    fn ensure_host_interactive(&mut self, cx: &mut App) {
        let Some(host) = self.host else {
            return;
        };
        self.host_was_disabled |= host
            .update(cx, |_, window, _| {
                privacy_lock::enable_window(window).is_some_and(|enabled| !enabled)
            })
            .unwrap_or(false);
    }

    fn conceal(&mut self, handle: AnyWindowHandle, cx: &mut App) {
        let Ok(concealment) = handle.update(cx, |_, window, _| privacy_lock::conceal(window))
        else {
            return;
        };
        if concealment == WindowConcealment::Unsupported {
            tracing::warn!("privacy lock could not conceal a window")
        } else {
            self.concealed.push(ConcealedWindow {
                handle,
                concealment,
            });
        }
    }

    pub(crate) fn release(&mut self, cx: &mut App) {
        let host = self.host.take();
        let host_was_disabled = std::mem::take(&mut self.host_was_disabled);
        for window in std::mem::take(&mut self.concealed).into_iter().rev() {
            let concealment = window.concealment;
            let restored = window
                .handle
                .update(cx, |_, window, _| privacy_lock::reveal(window, concealment))
                .unwrap_or(false);
            if !restored {
                tracing::debug!("a locked window was closed or could not be restored");
            }
        }
        if host_was_disabled && let Some(host) = host {
            let still_modal = host
                .update(cx, |_, window, _| {
                    privacy_lock::owned_popup_is_visible(window)
                })
                .unwrap_or(false);
            if still_modal {
                let _ = host.update(cx, |_, window, _| privacy_lock::disable_window(window));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PrivacyShield;
    use gpui::{AnyWindowHandle, AppContext as _, TestAppContext, Window};

    fn window(cx: &mut TestAppContext) -> AnyWindowHandle {
        cx.add_window(|_, _| Empty).into()
    }

    #[gpui::test]
    fn the_preferred_window_remains_the_lock_host(cx: &mut TestAppContext) {
        let first = window(cx);
        let second = window(cx);
        let shield = cx.new(|_| PrivacyShield::default());
        shield.update(cx, |shield, cx| shield.engage(Some(second), &[], cx));
        shield.read_with(cx, |shield, _| {
            assert!(shield.engaged());
            assert_eq!(shield.lock_window(), Some(second));
            assert!(shield.keeps_window(second));
            assert!(!shield.keeps_window(first));
        });
        let _ = first;
    }

    #[gpui::test]
    fn locking_twice_keeps_the_same_host(cx: &mut TestAppContext) {
        let host = window(cx);
        let shield = cx.new(|_| PrivacyShield::default());
        shield.update(cx, |shield, cx| shield.engage(Some(host), &[], cx));
        shield.update(cx, |shield, cx| shield.engage(Some(host), &[], cx));
        shield.read_with(cx, |shield, _| assert_eq!(shield.lock_window(), Some(host)));
    }

    #[cfg(windows)]
    #[gpui::test]
    fn an_unshown_workspace_waits_for_unlock_and_is_released_once(cx: &mut TestAppContext) {
        use crate::platform::privacy_lock::WindowConcealment;

        let host = window(cx);
        let mut shield = PrivacyShield::default();
        cx.update(|cx| shield.engage(Some(host), &[], cx));
        let workspace = window(cx);
        cx.update(|cx| {
            shield.conceal_new_window(workspace, cx);
            shield.conceal_new_window(workspace, cx);
            assert_eq!(shield.lock_window(), Some(host));
            assert_eq!(shield.concealed.len(), 1);
            assert_eq!(shield.concealed[0].handle, workspace);
            assert_eq!(
                shield.concealed[0].concealment,
                WindowConcealment::PendingInitialShow
            );
            shield.release(cx);
            assert!(shield.concealed.is_empty());
            assert!(!shield.engaged());
        });
    }

    struct Empty;
    impl gpui::Render for Empty {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div()
        }
    }
}
