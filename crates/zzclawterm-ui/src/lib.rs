//! Shared GPUI theme tokens and reusable presentation widgets for ZzClawTerm.

pub mod action_layout;

mod app_menu_bar;
mod button;
pub mod chat;
pub mod child_window;
mod command;
mod compact_menu;
pub mod dialog;
pub mod document_editor;
pub mod document_snapshot;
pub mod document_syntax;
pub mod file_navigation;
pub mod hex_editor;
mod hover_card;
pub mod icons;
mod input;
pub mod input_chrome;
mod input_focus;
pub mod markdown;
mod menu;
mod native_overlay;
pub mod notification;
mod number_input;
pub mod overlay;
pub mod plot;
mod popover;
pub mod presentation;
pub mod questionnaire;
pub mod resize_handle;
mod root;
mod selectable_text;
mod selection;
mod settings;
pub mod sizing;
pub mod tab_close;
mod tabs;
pub mod text;
mod theme;
mod theme_bridge;
mod tooltip;
pub mod typography;
mod widgets;
pub mod window_chrome;

pub use app_menu_bar::{ZzClawAppMenu, ZzClawAppMenuBar};
pub use button::{ZzClawButton, ZzClawButtonVariant, ZzClawIconButton};
pub use child_window::{ChildWindowSlot, activate_child_window};
pub use command::{
    ZzClawCommand, ZzClawCommandIndex, ZzClawCommandItem, ZzClawCommandState,
    command_row_highlight_index, command_row_selection_wash,
};
pub use compact_menu::ZzClawCompactMenuRow;
pub use dialog::{
    ZzClawConfirmDialog, ZzClawDialog, ZzClawDialogFooter, ZzClawDialogHandle,
    ZzClawDialogWindowExt,
};
pub use document_editor::{
    ZzClawDocumentEditor, ZzClawDocumentEditorEvent, ZzClawDocumentEditorState,
};
pub use gpui_kit::component::FocusTrapElement as ZzClawFocusTrap;
pub use gpui_kit::component::Icon as ZzClawIcon;
pub use gpui_kit::component::collapsible::Collapsible as ZzClawCollapsible;
pub use gpui_kit::component::color_picker::{
    ColorPicker as ZzClawColorPicker, ColorPickerEvent as ZzClawColorPickerEvent,
    ColorPickerState as ZzClawColorPickerState, ColorSelect,
};
pub use gpui_kit::component::input::{
    Copy as ZzClawCopy, Cut as ZzClawCut, Paste as ZzClawPaste, Redo as ZzClawRedo,
    SelectAll as ZzClawSelectAll, Undo as ZzClawUndo,
};
pub use gpui_kit::component::kbd::Kbd as ZzClawKbd;
pub use gpui_kit::component::list::{
    List as ZzClawList, ListDelegate as ZzClawListDelegate, ListState as ZzClawListState,
};
pub use gpui_kit::component::scroll::ScrollableElement as ZzClawScrollable;
pub use gpui_kit::component::scroll::ScrollbarAxis as ZzClawScrollbarAxis;
pub use gpui_kit::component::slider::{
    Slider as ZzClawSlider, SliderEvent as ZzClawSliderEvent, SliderState as ZzClawSliderState,
    SliderValue as ZzClawSliderValue,
};
pub mod table {
    pub use gpui_kit::component::table::{
        Column, ColumnSort, DataTable, TableDelegate, TableState,
    };
    pub use gpui_kit::component::{Sizable, Size};
}
pub use gpui_kit::component::tag::Tag as ZzClawTag;
pub use gpui_kit::component::{IndexPath as ZzClawIndexPath, Selectable as ZzClawSelectable};
pub use gpui_kit_assets::IconName;
pub use hover_card::ZzClawHoverCard;
pub use input::{
    ZzClawInput, ZzClawInputEvent, ZzClawInputKind, ZzClawInputLabels, ZzClawInputPositionChanged,
    ZzClawInputShell, ZzClawInputState, ZzClawSearchInput, ZzClawTextArea,
    set_zzclaw_input_label_provider,
};
pub use markdown::ZzClawMarkdown;
pub use menu::{
    ZzClawContextMenu, ZzClawDropdownMenu, ZzClawMenuAnchor, ZzClawMenuItem,
    zzclaw_popup_is_active, zzclaw_popup_menu_is_active, zzclaw_popup_obscures_native_surface,
};
pub use native_overlay::{
    enable_native_child_overlays, zzclaw_modal_overlay, zzclaw_passive_overlay,
    zzclaw_region_overlay,
};
pub use number_input::{
    ZzClawNumberInput, ZzClawNumberInputEvent, ZzClawNumberInputOptions, ZzClawNumberInputState,
    ZzClawNumberStep,
};
pub use popover::{ZzClawPopover, ZzClawPopoverAlign, ZzClawPopoverGroup, ZzClawPopoverPlacement};
pub use root::{
    ZzClawRoot, ZzClawWindowHandle, init_components, set_zzclaw_root_transparent, zzclaw_root,
};
pub use selectable_text::ZzClawSelectableText;
pub use selection::{
    ZzClawCheckbox, ZzClawRadioGroup, ZzClawSelect, ZzClawSelectEvent, ZzClawSelectGroup,
    ZzClawSelectOption, ZzClawSelectState, ZzClawSwitch,
};
pub use settings::{ZzClawSettingsLayout, ZzClawSettingsNavGroup, ZzClawSettingsNavItem};
pub use sizing::ZZCLAW_FORM_CONTROL_HEIGHT_PX;
pub use tabs::{ZzClawTabItem, ZzClawTabs, ZzClawTabsVariant};
pub use theme::{
    APPEARANCE_THEME_IDS, ThemePalette, appearance_theme_label, available_themes,
    palette_from_theme, resolve_theme_palette, theme_palette,
};
pub use theme_bridge::apply_component_theme;
pub use tooltip::ZzClawTooltip;
pub use widgets::{
    ZzClawHorizontalScrollbar, ZzClawScrollArea, ZzClawUniformListScrollbar, capability_line,
    empty_panel, empty_panel_with_icon, mode_button, section_header, small_button, status_pill,
    svg_icon_button,
};

#[cfg(test)]
mod tests {
    /// ZzClawTerm localises `gpui-kit`'s own widget strings by setting one
    /// process-wide locale, which only works because both crates read the same
    /// `rust_i18n` global and `gpui-kit` ships the locales ZzClawTerm offers.
    /// This pins the whole chain without mutating the global, which parallel tests
    /// would race.
    #[test]
    fn gpui_component_shares_the_rust_i18n_locale_and_ships_simplified_chinese() {
        assert_eq!(&*gpui_kit::component::locale(), &*rust_i18n::locale());

        let english = gpui_kit::component::_rust_i18n_try_translate("en", "Calendar.month.January");
        let chinese =
            gpui_kit::component::_rust_i18n_try_translate("zh-CN", "Calendar.month.January");
        assert_eq!(english.as_deref(), Some("January"));
        assert_eq!(chinese.as_deref(), Some("一月"));
    }
}
