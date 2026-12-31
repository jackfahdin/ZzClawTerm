use crate::models::ConnectionEditorSection;
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::{
    editor_row_list, editor_section_group, editor_toggle_row,
};

use gpui::{
    Context, div,
    prelude::{FluentBuilder, InteractiveElement, ParentElement, Styled},
    px, rgb,
};

use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};
use crate::models::{ConnectionEditorField, ConnectionEditorSelect};

use super::super::super::list::{
    ConnectionEditorRenderContext, connection_editor_select, editor_field,
};

use super::{ConnectionEditorSectionContext, recording::connection_editor_recording_section};

pub(super) fn connection_editor_local_section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let content = match section.editor.section {
        ConnectionEditorSection::Basic => local_startup(section, cx),
        ConnectionEditorSection::Terminal => local_terminal(section, cx),
        ConnectionEditorSection::PostLogin => super::post_login::section(section, cx),
        _ => div(),
    };
    div()
        .debug_selector(|| "connection-editor-local-section".to_string())
        .flex()
        .flex_col()
        .gap_4()
        .child(content)
}

fn local_startup(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        fields,
        narrow,
        ..
    } = section;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(t!("dialog.shellPath")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .when(!narrow, |this| this.w(px(144.)))
                                .when(narrow, |this| this.w_full())
                                .flex_none()
                                .child(connection_editor_select(
                                    ConnectionEditorRenderContext {
                                        palette,
                                        fields,
                                        cx,
                                    },
                                    "connection-editor-shell-preset",
                                    "",
                                    ConnectionEditorSelect::Shell,
                                )),
                        )
                        .child(div().min_w_0().flex_1().child(editor_field(
                            palette,
                            "",
                            ConnectionEditorField::ShellPath,
                            fields,
                            cx,
                        )))
                        .child(
                            zzclawterm_ui::ZzClawButton::new("connection-editor-shell-browse", "")
                                .form_control()
                                .icon("icons/conn/folder.svg")
                                .tooltip(t!("settings.browse"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prompt_connection_editor_shell_path(cx);
                                })),
                        ),
                ),
        )
        .child(editor_field(
            palette,
            t!("dialog.shellArgs"),
            ConnectionEditorField::ShellArgs,
            fields,
            cx,
        ))
        .child(
            div()
                .flex()
                .items_end()
                .gap_2()
                .child(div().min_w_0().flex_1().child(editor_field(
                    palette,
                    t!("dialog.workingDir"),
                    ConnectionEditorField::WorkingDir,
                    fields,
                    cx,
                )))
                .child(
                    zzclawterm_ui::ZzClawButton::new(
                        "connection-editor-cwd-browse",
                        t!("settings.browse"),
                    )
                    .form_control()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prompt_connection_editor_working_dir(cx);
                    })),
                ),
        )
}

fn local_terminal(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        editor,
        fields,
        ..
    } = section;
    let warning = (editor.dynamic_tab_title && !editor.shell_args.trim().is_empty())
        .then(|| t!("dialog.dynamicTabTitleCustomArgsHint").into());
    let rows = editor_row_list(palette)
        .child(div().pb_3().child(connection_editor_select(
            ConnectionEditorRenderContext {
                palette,
                fields,
                cx,
            },
            "connection-editor-local-encoding",
            t!("connection.encoding"),
            ConnectionEditorSelect::Encoding,
        )))
        .child(editor_toggle_row(
            palette,
            "connection-editor-local-dynamic-tab-title",
            t!("dialog.dynamicTabTitle"),
            Some(t!("dialog.dynamicTabTitleDesc").into()),
            warning,
            editor.dynamic_tab_title,
            true,
            cx.listener(|app, _, _, cx| {
                app.toggle_connection_editor_flag(ConnectionEditorToggle::DynamicTabTitle, cx);
            }),
        ));
    div().child(
        div()
            .id("connection-editor-local-terminal")
            .debug_selector(|| "connection-editor-local-advanced".to_owned())
            .flex()
            .flex_col()
            .gap_4()
            .child(editor_section_group(
                palette,
                Some(t!("dialog.encodingSettings").into()),
                None,
                None,
                rows,
            ))
            .child(connection_editor_recording_section(section, cx)),
    )
}
