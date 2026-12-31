use super::layout::editor_flag_row;
use gpui::prelude::{InteractiveElement, ParentElement, Styled};
use gpui::{Context, Div, IntoElement, SharedString, div, px, rgb, rgba};
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::{editor_row_list, editor_section_group};
use zzclawterm_ui::ZzClawInputShell;

use super::super::super::list::editor_field;
use super::ConnectionEditorSectionContext;
use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};
use crate::models::{ConnectionEditorField, ConnectionEditorSection};

pub(super) fn section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> Div {
    let palette = section.palette;
    let fields = section.fields;
    let settings = &section.editor.spice.settings;
    let narrow = section.narrow;
    let field = |label: SharedString, key, cx: &Context<ZzClawTermApp>| {
        editor_field(palette, label, key, fields, cx).into_any_element()
    };
    let mut content = div()
        .debug_selector(|| "connection-editor-spice-section".to_owned())
        .flex()
        .flex_col()
        .gap_3();
    match section.editor.section {
        ConnectionEditorSection::Basic => {
            content = content
                .gap_3()
                .child(field(
                    t!("dialog.host").into(),
                    ConnectionEditorField::Host,
                    cx,
                ))
                .child(
                    div()
                        .grid()
                        .grid_cols(if narrow { 1 } else { 2 })
                        .gap_3()
                        .child(field(
                            t!("spice.tcpPort").into(),
                            ConnectionEditorField::SpiceTcpPort,
                            cx,
                        ))
                        .child(field(
                            t!("spice.tlsPort").into(),
                            ConnectionEditorField::SpiceTlsPort,
                            cx,
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(t!("spice.portsHint")),
                )
                .child(super::authentication::password_authentication(section, cx))
                .child(field(
                    t!("credentialManager.usernameOptionalLabel").into(),
                    ConnectionEditorField::Username,
                    cx,
                ));
        }
        ConnectionEditorSection::Network => {
            let body = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(field(
                    t!("spice.httpProxy").into(),
                    ConnectionEditorField::SpiceProxy,
                    cx,
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(t!("spice.proxyHint")),
                );
            let rows = editor_row_list(palette).child(body).child(
                div()
                    .pt_2()
                    .child(section.routing_fields("spice-proxy-profile", "spice-jump", cx)),
            );
            content = content.child(editor_section_group(
                palette,
                Some(t!("panel.network").into()),
                None,
                None,
                rows,
            ));
        }
        ConnectionEditorSection::Security => {
            let mut body = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(editor_flag_row(
                    palette,
                    "spice-tls",
                    t!("spice.requireTls"),
                    None,
                    settings.security.require_tls,
                    ConnectionEditorToggle::SpiceRequireTls,
                    cx,
                ))
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(rgba(palette.divider_border_rgba()))
                        .child(field(
                            t!("spice.certificateSubject").into(),
                            ConnectionEditorField::SpiceCertificateSubject,
                            cx,
                        )),
                );
            if let Some(input) = fields.get(&ConnectionEditorField::SpiceCaPem) {
                let app = cx.weak_entity();
                body = body.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(palette.text_muted))
                                .child(t!("spice.caPemLabel")),
                        )
                        .child(
                            ZzClawInputShell::new("connection-editor-spice-ca-pem", input)
                                .multi_line()
                                .height(px(168.))
                                .tab_navigation()
                                .on_secondary_enter(move |window, cx| {
                                    let _ = app.update(cx, |app, cx| {
                                        app.save_connection_editor(window, cx)
                                    });
                                }),
                        ),
                );
            }
            content = content
                .debug_selector(|| "connection-editor-spice-security".to_owned())
                .child(editor_section_group(
                    palette,
                    Some(t!("dialog.editorSections.security").into()),
                    None,
                    None,
                    body,
                ));
        }
        ConnectionEditorSection::Display => {
            let rows = editor_row_list(palette)
                .child(editor_flag_row(
                    palette,
                    "spice-resize",
                    t!("spice.dynamicResolution"),
                    None,
                    settings.dynamic_resolution,
                    ConnectionEditorToggle::SpiceDynamicResolution,
                    cx,
                ))
                .child(editor_flag_row(
                    palette,
                    "spice-fit",
                    t!("spice.fitWindow"),
                    None,
                    settings.fit_window,
                    ConnectionEditorToggle::SpiceFitWindow,
                    cx,
                ))
                .child(editor_flag_row(
                    palette,
                    "spice-view-only",
                    t!("spice.viewOnly"),
                    None,
                    settings.view_only,
                    ConnectionEditorToggle::SpiceViewOnly,
                    cx,
                ));
            content = content.child(editor_section_group(
                palette,
                Some(t!("dialog.editorSections.display").into()),
                None,
                None,
                rows,
            ));
        }
        ConnectionEditorSection::Session => {
            let mut rows = editor_row_list(palette);
            for (id, label, checked, flag) in [
                (
                    "spice-clipboard-send",
                    t!("spice.clipboardToGuest"),
                    settings.clipboard.can_send(),
                    ConnectionEditorToggle::SpiceClipboardToGuest,
                ),
                (
                    "spice-clipboard-receive",
                    t!("spice.clipboardFromGuest"),
                    settings.clipboard.can_receive(),
                    ConnectionEditorToggle::SpiceClipboardFromGuest,
                ),
                (
                    "spice-playback",
                    t!("spice.audioPlayback"),
                    settings.audio_playback,
                    ConnectionEditorToggle::SpiceAudio,
                ),
                (
                    "spice-files",
                    t!("spice.fileTransfer"),
                    settings.file_transfer,
                    ConnectionEditorToggle::SpiceFileTransfer,
                ),
            ] {
                rows = rows.child(editor_flag_row(palette, id, label, None, checked, flag, cx));
            }
            rows = rows.child(div().pt_2().child(field(
                t!("spice.reconnectAttempts").into(),
                ConnectionEditorField::SpiceReconnectAttempts,
                cx,
            )));
            content = content.child(editor_section_group(
                palette,
                Some(t!("dialog.editorSections.session").into()),
                Some(t!("spice.agentHint").into()),
                None,
                rows,
            ));
        }
        _ => {}
    }
    content
}
