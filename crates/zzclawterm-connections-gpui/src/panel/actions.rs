//! Typed interactions; the desktop validates targets and owns all effects.
use crate::panel::ConnectionPanel;
use gpui::{App, EntityId, FocusHandle, KeyDownEvent, WeakEntity, Window};
use std::{collections::HashSet, rc::Rc};
use zzclawterm_core::connection_tree::MoveRequest;
use zzclawterm_ui::ZzClawMenuItem;

pub type ConnectionPanelHandler = Rc<dyn Fn(ConnectionPanelAction, Option<&mut Window>, &mut App)>;
pub type ConnectionMenuProvider = Rc<dyn Fn(ConnectionMenuKind, &mut App) -> Vec<ZzClawMenuItem>>;
#[derive(Clone, Copy)]
pub enum ConnectionMenuKind {
    Context,
    More,
    HeaderOverflow { capacity: usize },
}
pub enum ConnectionPanelAction {
    ClearSelection,
    PrepareListMenu,
    PrepareGroupMenu(String),
    PrepareConnectionMenu(String),
    HoverGroup(String, bool),
    ToggleGroup(String),
    CancelRename(EntityId),
    GroupEditorKey(KeyDownEvent),
    Select {
        id: String,
        additive: bool,
        range: bool,
    },
    Connect(String),
    Edit(String),
    ToggleImportReport,
    DismissImportReport,
    SearchKey {
        event: KeyDownEvent,
        restore_focus: FocusHandle,
    },
    ClearSearch(FocusHandle),
    FocusSearch,
    CycleSort,
    TemporarySsh,
    NewGroup,
    NewConnection,
    ExpandGroup(String),
    RestoreExpandedGroups {
        opened: HashSet<String>,
        keep: HashSet<String>,
    },
    MoveTree {
        request: MoveRequest,
        panel: WeakEntity<ConnectionPanel>,
    },
}
