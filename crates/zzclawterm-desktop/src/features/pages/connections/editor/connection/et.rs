use super::super::super::list::{
    ConnectionEditorRenderContext, connection_editor_select, editor_field,
};
use super::ConnectionEditorSectionContext;
use crate::features::ZzClawTermApp;
use crate::models::{ConnectionEditorField, ConnectionEditorSelect};
use gpui::{
    Context, div,
    prelude::{FluentBuilder, ParentElement, Styled},
    px, rgb,
};
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::editor_section_group;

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
            t!("et.serverPath"),
            ConnectionEditorField::EtServerPath,
            fields,
            cx,
        ))
        .child(
            div()
                .flex()
                .when(narrow, |this| this.flex_col())
                .gap_3()
                .child(div().min_w_0().flex_1().child(editor_field(
                    palette,
                    t!("et.tcpHost"),
                    ConnectionEditorField::EtTcpHost,
                    fields,
                    cx,
                )))
                .child(
                    div()
                        .when(!narrow, |this| this.w(px(150.)).flex_none())
                        .when(narrow, |this| this.w_full())
                        .child(editor_field(
                            palette,
                            t!("et.tcpPort"),
                            ConnectionEditorField::EtTcpPort,
                            fields,
                            cx,
                        )),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(palette.text_muted))
                .child(t!("et.routing")),
        );
    editor_section_group(palette, Some("ET".into()), None, None, body)
}

pub(super) fn terminal(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette, fields, ..
    } = section;
    let controls = div()
        .grid()
        .grid_cols(if section.narrow { 1 } else { 2 })
        .gap_3()
        .child(connection_editor_select(
            ConnectionEditorRenderContext {
                palette,
                fields,
                cx,
            },
            "et-encoding",
            t!("connection.encoding"),
            ConnectionEditorSelect::Encoding,
        ))
        .child(connection_editor_select(
            ConnectionEditorRenderContext {
                palette,
                fields,
                cx,
            },
            "et-backspace",
            t!("dialog.backspaceMode"),
            ConnectionEditorSelect::Backspace,
        ));
    let group = section.terminal_group(t!("et.terminal").into(), "et-dynamic-title", controls, cx);
    let mut panel = div().flex().flex_col().gap_4().child(group).child(
        super::recording::connection_editor_recording_section(section, cx),
    );
    if section.editor.defaults_mode {
        panel = panel.child(settings(section, cx));
    }
    panel
}
