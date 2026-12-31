use super::DesktopController;
use crate::platform::global_shortcut::{self, GlobalShortcutError, Registration};
use crate::platform::privacy_lock::{self, WindowConcealment};
use crate::platform::window::show_window;
use gpui::{Context, Task};
use std::collections::HashMap;
use zzclawterm_core::{OpenWorkspaceRequest, WorkspaceId};

#[derive(Default)]
pub(super) struct QuakeMode {
    configured: String,
    active: Option<Registration>,
    error: Option<GlobalShortcutError>,
    loading: Option<Task<()>>,
    pub(super) hidden: HashMap<WorkspaceId, WindowConcealment>,
    #[cfg(target_os = "linux")]
    pub(super) withdrawal: Option<Task<()>>,
}

impl QuakeMode {
    /// Reveal in window order, with the most recent workspace taking focus.
    /// A failed reveal stays in the set so a later press can retry it.
    fn restore(
        &mut self,
        order: &[WorkspaceId],
        recent: Option<WorkspaceId>,
        mut reveal: impl FnMut(WorkspaceId, WindowConcealment) -> bool,
    ) -> Option<WorkspaceId> {
        let mut last = None;
        let mut restored_recent = None;
        for &id in order {
            let Some(state) = self.hidden.get(&id) else {
                continue;
            };
            if reveal(id, state.clone()) {
                self.hidden.remove(&id);
                last = Some(id);
                if Some(id) == recent {
                    restored_recent = Some(id);
                }
            }
        }
        restored_recent.or(last)
    }
}

// A manual minimize leaves no Quake record. Only summon if *every* live
// workspace is minimized, otherwise the shortcut still hides the visible ones.
fn minimized_target<T>(
    recent: Option<WorkspaceId>,
    order: &[WorkspaceId],
    live: &HashMap<WorkspaceId, T>,
    mut is_minimized: impl FnMut(WorkspaceId, &T) -> bool,
) -> Option<WorkspaceId> {
    if !live.iter().all(|(&id, entry)| is_minimized(id, entry)) {
        return None;
    }
    recent
        .into_iter()
        .chain(order.iter().copied())
        .find(|id| live.contains_key(id))
}

impl DesktopController {
    pub(super) fn start_quake_shortcut_runtime(&self, cx: &mut Context<Self>) {
        let (sender, mut events) = global_shortcut::event_channel();
        cx.on_release(move |_, _| drop(sender)).detach();
        cx.spawn(async move |this, cx| {
            while let Some(id) = events.recv().await {
                if this
                    .update(cx, |controller, cx| {
                        if controller
                            .quake
                            .active
                            .as_ref()
                            .is_some_and(|key| key.id() == id)
                        {
                            controller.toggle_quake_mode(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn quake_shortcut_status(&self) -> Result<Option<&str>, GlobalShortcutError> {
        if let Some(error) = self.quake.error {
            return Err(error);
        }
        Ok(self.quake.active.as_ref().map(|r| r.value.as_str()))
    }

    pub(crate) fn quake_shortcut_matches(&self, value: &str) -> bool {
        self.quake
            .active
            .as_ref()
            .is_some_and(|key| key.matches(value))
    }

    pub(super) fn sync_quake_shortcut(&mut self, cx: &mut Context<Self>) {
        let Some(state) = &self.process_state else {
            return;
        };
        let value = state.read(cx).snapshot().settings.quake_mode_hotkey.trim();
        if value == self.quake.configured {
            return;
        }
        self.quake.configured = value.to_owned();
        self.quake.loading = None;
        self.quake.error = None;
        if value.is_empty() {
            self.commit_quake_shortcut(None, cx);
            return;
        }
        if self.quake_shortcut_matches(value) {
            return;
        }
        let task = global_shortcut::reserve(value.to_owned(), cx);
        self.quake.loading = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |controller, cx| {
                if controller.process_quitting {
                    return;
                }
                match result {
                    Ok(key) => controller.commit_quake_shortcut(Some(key), cx),
                    Err(error) => {
                        controller.quake.error = Some(error);
                        if let Some(app) = controller
                            .most_recent_workspace_id
                            .into_iter()
                            .chain(controller.device_windows.window_order.iter().copied())
                            .filter(|id| !controller.closing_workspaces.contains(id))
                            .find_map(|id| {
                                controller
                                    .windows
                                    .get(&id)?
                                    .shell
                                    .upgrade()?
                                    .read(cx)
                                    .app
                                    .clone()
                            })
                        {
                            app.update(cx, |app, cx| app.report_quake_error(error, cx));
                        }
                    }
                }
                cx.refresh_windows();
            });
        }));
    }

    pub(crate) fn commit_quake_shortcut(
        &mut self,
        key: Option<Registration>,
        cx: &mut Context<Self>,
    ) {
        self.quake.loading = None;
        self.quake.configured = key
            .as_ref()
            .map(|key| key.value.clone())
            .unwrap_or_default();
        self.quake.active = key;
        self.quake.error = None;
        #[cfg(target_os = "linux")]
        {
            self.quake.withdrawal = None;
        }
        self.restore_if_quake_disabled(cx);
        cx.refresh_windows();
    }

    pub(super) fn restore_if_quake_disabled(&mut self, cx: &mut Context<Self>) {
        if self.quake.active.is_none() && !self.screen_locked && !self.quake.hidden.is_empty() {
            self.restore_quake_windows(cx);
        }
    }

    fn toggle_quake_mode(&mut self, cx: &mut Context<Self>) {
        if self.process_quitting || !self.closing_workspaces.is_empty() {
            return;
        }
        if self.screen_locked || self.privacy_lock.engaged() {
            if let Some(host) = self.privacy_lock.lock_window() {
                let _ = host.update(cx, |_, window, cx| {
                    show_window(window, cx);
                });
            }
            return;
        }
        if self.windows.is_empty() {
            if let Err(error) = self.open_workspace(OpenWorkspaceRequest::default(), cx) {
                tracing::warn!(%error, "could not open a workspace for Quake Mode");
            }
            return;
        }
        if !self.quake.hidden.is_empty() {
            self.restore_quake_windows(cx);
            return;
        }
        #[cfg(not(target_os = "linux"))]
        if let Some(id) = minimized_target(
            self.most_recent_workspace_id,
            &self.device_windows.window_order,
            &self.windows,
            |_, entry| {
                entry
                    .handle
                    .update(cx, |_, window, _| privacy_lock::is_minimized(window))
                    .unwrap_or(false)
            },
        ) {
            self.show_quake_workspace(id, cx);
            return;
        }
        #[cfg(target_os = "linux")]
        self.withdraw_quake_windows(cx);
        #[cfg(not(target_os = "linux"))]
        for (&id, entry) in &self.windows {
            if let Ok(hidden @ WindowConcealment::Hidden) = entry
                .handle
                .update(cx, |_, window, cx| privacy_lock::conceal(window, cx))
            {
                self.quake.hidden.insert(id, hidden);
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn withdraw_quake_windows(&mut self, cx: &mut Context<Self>) {
        use crate::platform::linux;
        // A second press before the server answers cancels the pending hide.
        if self.quake.withdrawal.take().is_some() {
            return;
        }
        let windows: HashMap<_, _> = self
            .windows
            .iter()
            .filter_map(|(&workspace, entry)| {
                let id = entry
                    .handle
                    .update(cx, |_, window, _| linux::x11_window_id(window))
                    .ok()??;
                Some((id, workspace))
            })
            .collect();
        if windows.is_empty() {
            return;
        }
        let ids = windows.keys().copied().collect();
        let task = cx
            .background_executor()
            .spawn(async move { linux::prepare_withdrawals(ids) });
        self.quake.withdrawal = Some(cx.spawn(async move |this, cx| {
            let saved = task.await.unwrap_or_default();
            let _ = this.update(cx, |controller, cx| {
                controller.quake.withdrawal = None;
                if controller.screen_locked
                    || controller.privacy_lock.engaged()
                    || controller.process_quitting
                    || controller.quake.active.is_none()
                {
                    return;
                }
                if saved.visible.is_empty() && controller.closing_workspaces.is_empty() {
                    let minimized: std::collections::HashSet<_> = saved
                        .minimized
                        .iter()
                        .filter_map(|id| windows.get(id).copied())
                        .collect();
                    if let Some(id) = minimized_target(
                        controller.most_recent_workspace_id,
                        &controller.device_windows.window_order,
                        &controller.windows,
                        |id, _| minimized.contains(&id),
                    ) {
                        controller.show_quake_workspace(id, cx);
                    }
                    return;
                }
                for (id, state) in saved.visible {
                    let workspace = windows[&id];
                    if controller.closing_workspaces.contains(&workspace) {
                        continue;
                    }
                    let Some(entry) = controller.windows.get(&workspace) else {
                        continue;
                    };
                    if let Ok(hidden @ WindowConcealment::Withdrawn(_)) = entry
                        .handle
                        .update(cx, |_, window, _| linux::withdraw(window, id, state))
                    {
                        controller.quake.hidden.insert(workspace, hidden);
                    }
                }
            });
        }));
    }

    fn restore_quake_windows(&mut self, cx: &mut Context<Self>) {
        let target = self.quake.restore(
            &self.device_windows.window_order,
            self.most_recent_workspace_id,
            |id, hidden| {
                self.windows.get(&id).is_some_and(|entry| {
                    entry
                        .handle
                        .update(cx, |_, window, cx| privacy_lock::reveal(window, hidden, cx))
                        .unwrap_or(false)
                })
            },
        );
        if let Some(id) = target {
            self.show_quake_workspace(id, cx);
        }
    }

    fn show_quake_workspace(&self, id: WorkspaceId, cx: &mut Context<Self>) {
        if let Some(entry) = self.windows.get(&id) {
            let _ = entry
                .handle
                .update(cx, |_, window, cx| show_window(window, cx));
        }
    }

    // The lock host may have been borrowed from the hidden set. Put it back
    // before the privacy shield permits workspace content to paint again.
    pub(super) fn hide_quake_lock_host(&mut self, cx: &mut Context<Self>) {
        let Some(host) = self.privacy_lock.lock_window() else {
            return;
        };
        if self
            .quake
            .hidden
            .keys()
            .any(|id| self.windows.get(id).is_some_and(|w| w.handle == host))
        {
            let _ = host.update(cx, |_, window, _cx| {
                #[cfg(target_os = "linux")]
                crate::platform::linux::unmap_window(window);
                #[cfg(not(target_os = "linux"))]
                privacy_lock::conceal(window, _cx);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{QuakeMode, minimized_target};
    use crate::platform::privacy_lock::WindowConcealment;
    use zzclawterm_core::WorkspaceId;

    #[test]
    fn only_an_entirely_minimized_group_summons_one_workspace() {
        let [first, recent, closed] = std::array::from_fn(|_| WorkspaceId::new());
        let order = [closed, first, recent];
        let mut live = std::collections::HashMap::from([(first, true), (recent, true)]);
        let target = |id, live: &std::collections::HashMap<_, bool>| {
            minimized_target(id, &order, live, |_, minimized| *minimized)
        };
        assert_eq!(target(Some(recent), &live), Some(recent));
        assert_eq!(target(Some(closed), &live), Some(first));
        assert_eq!(target(None, &live), Some(first));
        live.insert(first, false);
        assert_eq!(target(Some(recent), &live), None);
        live.clear();
        assert_eq!(target(Some(recent), &live), None);
    }

    #[test]
    fn quake_mode_retries_failed_reveals_without_refocusing_restored_windows() {
        let [first, second] = std::array::from_fn(|_| WorkspaceId::new());
        let mut quake = QuakeMode::default();
        for id in [first, second] {
            quake.hidden.insert(id, WindowConcealment::Unsupported);
        }
        let order = [first, second];
        assert_eq!(
            quake.restore(&order, Some(second), |id, _| id == first),
            Some(first)
        );
        assert_eq!(quake.hidden.len(), 1);
        assert_eq!(
            quake.restore(&order, Some(first), |id, _| {
                assert_eq!(id, second);
                true
            }),
            Some(second)
        );
        assert!(quake.hidden.is_empty());
    }

    #[test]
    fn quake_mode_restores_only_its_windows_and_focuses_the_most_recent() {
        let [first, minimized, last, closed] = std::array::from_fn(|_| WorkspaceId::new());
        let order = [first, minimized, last];
        for (recent, expected) in [(first, first), (minimized, last), (closed, last)] {
            let mut quake = QuakeMode::default();
            for id in [first, last] {
                quake.hidden.insert(id, WindowConcealment::Unsupported);
            }
            let mut shown = Vec::new();
            let target = quake.restore(&order, Some(recent), |id, _| {
                shown.push(id);
                true
            });
            assert_eq!(shown, [first, last]);
            assert_eq!(target, Some(expected));
            assert!(quake.hidden.is_empty());
        }
    }
}
