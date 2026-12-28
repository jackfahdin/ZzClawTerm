use super::pane::{SmartSplitMode, WorkspacePaneNode, WorkspaceSplitDirection};

/// In-window multi-leaf tab groups (Tauri `TerminalWindowNode` / TabWindowsWorkspace).
/// Distinct from per-tab pane splits (`WorkspacePaneNode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalWindowNode {
    Leaf {
        id: String,
        tab_ids: Vec<String>,
        active_tab_id: Option<String>,
    },
    Split {
        id: String,
        direction: WorkspaceSplitDirection,
        ratio_percent: u8,
        first: Box<TerminalWindowNode>,
        second: Box<TerminalWindowNode>,
    },
}

mod docking;
mod groups;
mod mutation;
mod persistence;
mod tree;

/// Edge drop zones for tab docking (Tauri SplitEdgeDirection).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabDockEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl TabDockEdge {
    pub fn direction(self) -> WorkspaceSplitDirection {
        match self {
            Self::Left | Self::Right => WorkspaceSplitDirection::Vertical,
            Self::Top | Self::Bottom => WorkspaceSplitDirection::Horizontal,
        }
    }

    pub fn first_is_dropped(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabDockZone {
    Center,
    Edge(TabDockEdge),
}

impl TabDockZone {
    /// A tab arriving from elsewhere can be merged by dropping it in the central 20%.
    pub fn detect(local_x: f32, local_y: f32, width: f32, height: f32) -> Self {
        Self::from_position(local_x, local_y, width, height, 0.20)
    }

    /// Merging a tab with its own group is a no-op; only reserve space for jitter.
    pub fn detect_in_source_group(local_x: f32, local_y: f32, width: f32, height: f32) -> Self {
        Self::from_position(local_x, local_y, width, height, 0.01)
    }

    fn from_position(x: f32, y: f32, width: f32, height: f32, center: f32) -> Self {
        if width <= 1.0 || height <= 1.0 {
            return Self::Center;
        }
        let offset = |position: f32, extent: f32| {
            if position.is_finite() && extent.is_finite() {
                (position - extent * 0.5) / (extent * 0.5)
            } else {
                0.0
            }
        };
        let dx = offset(x, width);
        let dy = offset(y, height);
        if dx.abs().max(dy.abs()) <= center {
            return Self::Center;
        }
        // Relative distances keep the diagonals anchored at the corners of narrow panes.
        let edge = if dx.abs() >= dy.abs() {
            if dx < 0. {
                TabDockEdge::Left
            } else {
                TabDockEdge::Right
            }
        } else if dy < 0. {
            TabDockEdge::Top
        } else {
            TabDockEdge::Bottom
        };
        Self::Edge(edge)
    }
}
