pub(in crate::features) use zzclawterm_connections_gpui::editor_frame::{
    ConnectionEditorFrame, EditorChrome, EditorFrameHost, connection_editor_frame,
};

use super::super::super::list::{ConnectionEditorRenderContext, connection_editor_select};
use super::ConnectionEditorSectionContext;
use crate::features::{ZzClawTermApp, connections::ConnectionEditorToggle};
use crate::models::ConnectionEditorSelect;
use gpui::{
    Context, SharedString, div,
    prelude::{ParentElement, Styled},
};
use rust_i18n::t;
use zzclawterm_connections_gpui::forms::{
    editor_row_list, editor_section_group, editor_toggle_row,
};

impl ConnectionEditorSectionContext<'_> {
    pub(super) fn terminal_group(
        self,
        description: SharedString,
        title_switch_id: &'static str,
        controls: gpui::Div,
        cx: &mut Context<ZzClawTermApp>,
    ) -> gpui::Div {
        let palette = self.palette;
        let rows = editor_row_list(palette)
            .child(controls.pb_3())
            .child(editor_flag_row(
                palette,
                title_switch_id,
                t!("dialog.dynamicTabTitle"),
                Some(t!("dialog.dynamicTabTitleDesc").into()),
                self.editor.dynamic_tab_title,
                ConnectionEditorToggle::DynamicTabTitle,
                cx,
            ));
        editor_section_group(
            palette,
            Some(t!("dialog.encodingSettings").into()),
            Some(description),
            None,
            rows,
        )
    }

    pub(super) fn routing_fields(
        self,
        proxy_id: &'static str,
        jump_id: &'static str,
        cx: &mut Context<ZzClawTermApp>,
    ) -> gpui::Div {
        // The select registry tracks each protocol by its existing element ids.
        let mut fields = div()
            .grid()
            .grid_cols(if self.narrow { 1 } else { 2 })
            .gap_3();
        for (id, label, select) in [
            (
                proxy_id,
                t!("dialog.proxySelect"),
                ConnectionEditorSelect::Proxy,
            ),
            (
                jump_id,
                t!("dialog.proxyJump"),
                ConnectionEditorSelect::ProxyJump,
            ),
        ] {
            fields = fields.child(connection_editor_select(
                ConnectionEditorRenderContext {
                    palette: self.palette,
                    fields: self.fields,
                    cx,
                },
                id,
                label,
                select,
            ));
        }
        fields
    }
}

pub(super) fn editor_flag_row(
    palette: crate::theme::ThemePalette,
    id: &'static str,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    checked: bool,
    flag: ConnectionEditorToggle,
    cx: &mut Context<ZzClawTermApp>,
) -> gpui::Div {
    editor_toggle_row(
        palette,
        id,
        label,
        description,
        None,
        checked,
        true,
        cx.listener(move |app, _, _, cx| app.toggle_connection_editor_flag(flag, cx)),
    )
}
