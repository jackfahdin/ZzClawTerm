use super::super::super::list::{
    ConnectionEditorRenderContext, connection_editor_select, editor_field, editor_stepper_field,
    required,
};
use super::{ConnectionEditorSectionContext, layout::editor_flag_row};
use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};
use crate::models::{ConnectionEditorField, ConnectionEditorSection, ConnectionEditorSelect};
use gpui::{
    Context, div,
    prelude::{FluentBuilder, InteractiveElement, ParentElement, Styled},
    px,
};
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::{
    EditorCalloutTone, editor_callout, editor_row_list, editor_section_group,
};

pub(super) fn connection_editor_vnc_section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let content = match section.editor.section {
        ConnectionEditorSection::Basic => div()
            .flex()
            .flex_col()
            .gap_3()
            .child(vnc_basic(section, cx))
            .child(vnc_authentication(section, cx)),
        ConnectionEditorSection::Network => vnc_network(section, cx),
        ConnectionEditorSection::Display => vnc_display(section, cx),
        ConnectionEditorSection::Security => vnc_security(section, cx),
        ConnectionEditorSection::Session => vnc_session(section, cx),
        _ => div(),
    };
    div()
        .debug_selector(|| "connection-editor-vnc-section".to_string())
        .flex()
        .flex_col()
        .gap_4()
        .child(content)
}

fn vnc_basic(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        fields,
        narrow,
        ..
    } = section;
    div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .when(narrow, |this| this.flex_col())
            .gap_3()
            .child(div().min_w_0().flex_1().child(editor_field(
                palette,
                required(t!("dialog.host")),
                ConnectionEditorField::Host,
                fields,
                cx,
            )))
            .child(
                div()
                    .when(!narrow, |this| this.w(px(150.)).flex_none())
                    .when(narrow, |this| this.w_full())
                    .child(editor_stepper_field(
                        palette,
                        required(t!("dialog.port")),
                        ConnectionEditorField::Port,
                        fields,
                        cx,
                    )),
            ),
    )
}

fn vnc_authentication(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette, fields, ..
    } = section;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(super::authentication::password_authentication(section, cx))
        .child(editor_field(
            palette,
            t!("credentialManager.usernameOptionalLabel"),
            ConnectionEditorField::Username,
            fields,
            cx,
        ))
}

fn vnc_network(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    editor_section_group(
        section.palette,
        Some(t!("panel.network").into()),
        None,
        None,
        section.routing_fields(
            "connection-editor-vnc-proxy",
            "connection-editor-vnc-jump",
            cx,
        ),
    )
}

fn vnc_display(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette, fields, ..
    } = section;
    editor_section_group(
        palette,
        Some(t!("dialog.editorSections.display").into()),
        None,
        None,
        connection_editor_select(
            ConnectionEditorRenderContext {
                palette,
                fields,
                cx,
            },
            "connection-editor-vnc-scale-mode",
            t!("dialog.vncScaleMode"),
            ConnectionEditorSelect::VncScaleMode,
        ),
    )
}

fn vnc_security(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        editor,
        fields,
        ..
    } = section;
    editor_section_group(
        palette,
        Some(t!("dialog.editorSections.security").into()),
        None,
        None,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(connection_editor_select(
                ConnectionEditorRenderContext {
                    palette,
                    fields,
                    cx,
                },
                "connection-editor-vnc-security-mode",
                t!("dialog.vncSecurityMode"),
                ConnectionEditorSelect::VncSecurityMode,
            ))
            .when(editor.vnc_security.mode == "none", |this| {
                this.child(editor_callout(
                    palette,
                    EditorCalloutTone::Warning,
                    t!("dialog.vncUnencryptedWarning"),
                ))
            }),
    )
}

fn vnc_session(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        editor,
        fields,
        ..
    } = section;
    let toggles = editor_row_list(palette)
        .child(editor_flag_row(
            palette,
            "connection-vnc-clipboard",
            t!("dialog.vncClipboard"),
            Some(t!("dialog.vncClipboardDesc").into()),
            editor.vnc_clipboard.enabled,
            ConnectionEditorToggle::VncClipboard,
            cx,
        ))
        .child(editor_flag_row(
            palette,
            "connection-vnc-shared",
            t!("dialog.vncSharedSession"),
            None,
            editor.vnc_shared,
            ConnectionEditorToggle::VncShared,
            cx,
        ))
        .child(editor_flag_row(
            palette,
            "connection-vnc-view-only",
            t!("dialog.vncViewOnly"),
            None,
            editor.vnc_view_only,
            ConnectionEditorToggle::VncViewOnly,
            cx,
        ))
        .child(editor_flag_row(
            palette,
            "connection-vnc-reconnect",
            t!("dialog.vncReconnect"),
            None,
            editor.vnc_reconnect.enabled,
            ConnectionEditorToggle::VncReconnect,
            cx,
        ));

    let rows = toggles.child(div().pt_2().child(editor_stepper_field(
        palette,
        t!("dialog.vncReconnectAttempts"),
        ConnectionEditorField::VncReconnectAttempts,
        fields,
        cx,
    )));
    editor_section_group(
        palette,
        Some(t!("dialog.editorSections.session").into()),
        None,
        None,
        rows,
    )
}
