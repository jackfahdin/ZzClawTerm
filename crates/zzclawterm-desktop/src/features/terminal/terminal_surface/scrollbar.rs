use super::{TerminalOverviewMarkerBucket, TerminalScrollbarMetrics};
use crate::features::ZzClawTermApp;
use crate::models::terminal::command_blocks::TerminalCommandBlockState;
use gpui::{
    AnyElement, Entity, IntoElement, MouseButton, SharedString, WeakEntity, div, prelude::*, px,
};
use zzclawterm_ui::ZzClawTooltip;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::features) struct TerminalScrollbarDragState {
    pub session_id: Option<String>,
    pub grab_offset_y: f32,
}

pub(in crate::features) fn terminal_scrollbar_track_bounds_tracker(
    entity: Entity<ZzClawTermApp>,
    session_id: Option<String>,
) -> impl IntoElement {
    let tracked_entity = entity.clone();
    let tracked_session_id = session_id.clone();
    gpui::canvas(
        move |bounds, window, cx| {
            let visible = window.content_mask().bounds.intersect(&bounds);
            if visible.size.width <= gpui::px(0.) || visible.size.height <= gpui::px(0.) {
                return;
            }
            if tracked_entity
                .read(cx)
                .terminal_scrollbar_track_bounds_for_session(tracked_session_id.as_deref())
                == Some(visible)
            {
                return;
            }
            let entity = entity.clone();
            let session_id = session_id.clone();
            cx.defer(move |cx| {
                entity.update(cx, |this, _cx| {
                    this.remember_terminal_scrollbar_track_bounds_for_session(
                        session_id.as_deref(),
                        visible,
                    );
                });
            });
        },
        |_bounds, _state, _window, _cx| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Both the retained surface and the fallback rail use the same painted
/// buckets. Only note buckets pay for a hit target and a tooltip.
pub(in crate::features::terminal) fn terminal_note_targets(
    app: WeakEntity<ZzClawTermApp>,
    session_id: &str,
    blocks: &TerminalCommandBlockState,
    buckets: &[TerminalOverviewMarkerBucket],
    metrics: TerminalScrollbarMetrics,
) -> Vec<AnyElement> {
    if blocks.note_anchors().next().is_none() {
        return Vec::new();
    }
    buckets
        .iter()
        .filter_map(|bucket| {
            let (id, top, height) = bucket.note_hit_region(metrics)?;
            let text = blocks.note(id)?.to_owned();
            let session_id = session_id.to_owned();
            let app = app.clone();
            let y = bucket.y_px;
            Some(
                div()
                    .id(SharedString::from(format!(
                        "terminal-note-marker-{session_id}-{id:?}-{}",
                        bucket.y_px
                    )))
                    .debug_selector(move || format!("terminal-note-marker-{y}"))
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .w_full()
                    .h(px(height))
                    .cursor_pointer()
                    .tooltip(move |window, cx| ZzClawTooltip::new(text.clone()).build(window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let session_id = session_id.clone();
                        let app = app.clone();
                        // Repainting a terminal reads its surface, which is still
                        // borrowed by GPUI while handling the pointer event.
                        cx.defer(move |cx| {
                            let _ =
                                app.update(cx, |app, cx| {
                                    if app.terminal.view.views.get(&session_id).is_some_and(
                                        |view| {
                                            !view.protocol_state.alternate_screen
                                                && view.command_blocks.note(id).is_some()
                                        },
                                    ) && app.settings.summary().terminal_show_command_blocks
                                    {
                                        app.activate_workspace_pane(session_id.clone(), cx);
                                        app.jump_to_terminal_note(&session_id, id, cx);
                                    }
                                });
                        });
                    })
                    .into_any_element(),
            )
        })
        .collect()
}
