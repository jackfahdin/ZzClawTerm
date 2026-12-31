use rust_i18n::t;

use super::layout::editor_flag_row;
use gpui::{
    Context, div,
    prelude::{ParentElement, Styled},
};
use zzclawterm_connections_gpui::forms::{editor_row_list, editor_section_group};

use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};
use crate::models::ConnectionEditorSelect;

use super::super::super::list::{ConnectionEditorRenderContext, connection_editor_select};
use super::ConnectionEditorSectionContext;

pub(super) fn connection_editor_recording_section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    let ConnectionEditorSectionContext {
        palette,
        editor,
        fields,
        ..
    } = section;
    let mut rows = editor_row_list(palette).child(editor_flag_row(
        palette,
        "connection-recording-use-global",
        t!("dialog.recordingUseGlobal"),
        None,
        editor.recording.is_none(),
        ConnectionEditorToggle::RecordingUseGlobal,
        cx,
    ));
    if let Some(settings) = &editor.recording {
        rows = rows
            .child(editor_flag_row(
                palette,
                "connection-recording-auto-start",
                t!("dialog.recordingAutoStart"),
                None,
                settings.auto_start.unwrap_or(false),
                ConnectionEditorToggle::RecordingAutoStart,
                cx,
            ))
            .child(div().pt_2().child(connection_editor_select(
                ConnectionEditorRenderContext {
                    palette,
                    fields,
                    cx,
                },
                "connection-editor-recording-mode",
                t!("dialog.recordingMode"),
                ConnectionEditorSelect::RecordingMode,
            )));
    }
    editor_section_group(
        palette,
        Some(t!("dialog.connectionRecording").into()),
        None,
        None,
        rows,
    )
}
