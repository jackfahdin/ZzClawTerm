use super::super::super::list::{
    ConnectionEditorRenderContext, connection_editor_select, editor_field,
};
use super::ConnectionEditorSectionContext;
use crate::features::ZzClawTermApp;
use crate::models::{ConnectionEditorField, ConnectionEditorSelect};
use gpui::{
    Context, IntoElement, div,
    prelude::{ParentElement, Styled},
    rgb, rgba,
};
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::editor_section_group;
use zzclawterm_core::mosh::MoshPrediction;
use zzclawterm_ui::{ZzClawTabItem, ZzClawTabs};

pub(super) fn settings(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        fields,
        narrow,
        ..
    } = section;
    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(editor_field(
            palette,
            t!("mosh.serverPath"),
            ConnectionEditorField::MoshServerPath,
            fields,
            cx,
        ))
        .child(editor_field(
            palette,
            t!("mosh.udpHost"),
            ConnectionEditorField::MoshUdpHost,
            fields,
            cx,
        ))
        .child(
            div()
                .grid()
                .grid_cols(if narrow { 1 } else { 2 })
                .gap_3()
                .child(editor_field(
                    palette,
                    t!("mosh.portStart"),
                    ConnectionEditorField::MoshPortStart,
                    fields,
                    cx,
                ))
                .child(editor_field(
                    palette,
                    t!("mosh.portEnd"),
                    ConnectionEditorField::MoshPortEnd,
                    fields,
                    cx,
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(palette.text_muted))
                .child(t!("mosh.routing")),
        )
        .child(
            div()
                .pt_2()
                .border_t_1()
                .border_color(rgba(palette.divider_border_rgba()))
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(t!("mosh.prediction")),
                )
                .child(
                    ZzClawTabs::new("mosh-prediction")
                        .items([
                            ZzClawTabItem::new(t!("mosh.adaptive")),
                            ZzClawTabItem::new(t!("mosh.always")),
                            ZzClawTabItem::new(t!("mosh.never")),
                        ])
                        .selected_index(match section.editor.mosh.prediction {
                            MoshPrediction::Adaptive => 0,
                            MoshPrediction::Always => 1,
                            MoshPrediction::Never => 2,
                        })
                        .on_select(cx.listener(|app, index, _, cx| {
                            app.connection_state.set_mosh_prediction(match *index {
                                1 => MoshPrediction::Always,
                                2 => MoshPrediction::Never,
                                _ => MoshPrediction::Adaptive,
                            });
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
        );
    editor_section_group(palette, Some("Mosh".into()), None, None, body)
}

pub(super) fn terminal(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette, fields, ..
    } = section;
    let controls = div().child(connection_editor_select(
        ConnectionEditorRenderContext {
            palette,
            fields,
            cx,
        },
        "mosh-backspace",
        t!("dialog.backspaceMode"),
        ConnectionEditorSelect::Backspace,
    ));
    let group = section.terminal_group(
        t!("mosh.terminal").into(),
        "mosh-dynamic-title",
        controls,
        cx,
    );
    let mut panel = div().flex().flex_col().gap_4().child(group).child(
        super::recording::connection_editor_recording_section(section, cx),
    );
    if section.editor.defaults_mode {
        panel = panel.child(settings(section, cx));
    }
    panel
}
