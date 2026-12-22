//! App-owned Markdown source contracts; renderer nodes stay behind this boundary.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

use gpui::{App, Bounds, Pixels, SharedString, Window};
use gpui_base::text::{MarkdownConstruct, MarkdownSourceSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZzClawMarkdownNodeType {
    Paragraph,
    Heading(u8),
    Bold,
    Italic,
    Strikethrough,
    InlineCode,
    CodeBlock,
    Blockquote,
    BulletItem,
    OrderedItem,
    TaskItem,
    Link,
    Image,
    Html,
    Table,
    TableRow,
    Rule,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZzClawMarkdownNode {
    pub node_type: ZzClawMarkdownNodeType,
    pub source_range: Range<usize>,
    pub content_range: Range<usize>,
    pub marker_ranges: Vec<Range<usize>>,
    pub parent: Option<usize>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ZzClawMarkdownHeading {
    pub level: u8,
    pub label: SharedString,
    pub slug: SharedString,
    pub source_range: Range<usize>,
}

#[derive(Clone)]
pub struct ZzClawMarkdownSyntax {
    pub token: u64,
    pub source: Arc<str>,
    pub nodes: Arc<[ZzClawMarkdownNode]>,
    pub headings: Arc<[ZzClawMarkdownHeading]>,
}

impl std::fmt::Debug for ZzClawMarkdownSyntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZzClawMarkdownSyntax")
            .field("token", &self.token)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZzClawMarkdownBlockBounds {
    pub source_range: Range<usize>,
    /// Window coordinates, including the current parent scroll offset.
    pub bounds: Bounds<Pixels>,
}

#[derive(Clone)]
pub struct ZzClawMarkdownLayout {
    pub token: u64,
    pub view_id: u64,
    pub source: Arc<str>,
    pub bounds: Bounds<Pixels>,
    pub blocks: Arc<[ZzClawMarkdownBlockBounds]>,
}

pub type ZzClawMarkdownLayoutHandler = Rc<dyn Fn(ZzClawMarkdownLayout, &mut Window, &mut App)>;
pub type ZzClawMarkdownFragmentHandler =
    Arc<dyn Fn(SharedString, &mut Window, &mut App) + Send + Sync>;

#[derive(Clone, Default)]
pub(crate) struct NavigationState {
    pub(crate) enabled: Rc<Cell<bool>>,
    cache: Rc<RefCell<Option<ZzClawMarkdownSyntax>>>,
}

impl NavigationState {
    pub(crate) fn syntax(&self, snapshot: &MarkdownSourceSnapshot) -> ZzClawMarkdownSyntax {
        if let Some(syntax) = self.cache.borrow().as_ref()
            && syntax.token == snapshot.token()
        {
            return syntax.clone();
        }
        let mut slugs = std::collections::HashSet::new();
        let headings = snapshot
            .headings()
            .iter()
            .map(|heading| {
                let base = heading_slug(heading.label());
                let mut slug = base.clone();
                let mut duplicate = 0;
                while !slugs.insert(slug.clone()) {
                    duplicate += 1;
                    slug = format!("{base}-{duplicate}");
                }
                ZzClawMarkdownHeading {
                    level: heading.level(),
                    label: heading.label().clone(),
                    slug: slug.into(),
                    source_range: heading.source_range(),
                }
            })
            .collect::<Vec<_>>();
        let nodes = snapshot
            .nodes()
            .iter()
            .map(|node| ZzClawMarkdownNode {
                node_type: match node.construct() {
                    MarkdownConstruct::Paragraph => ZzClawMarkdownNodeType::Paragraph,
                    MarkdownConstruct::Heading(level) => ZzClawMarkdownNodeType::Heading(level),
                    MarkdownConstruct::Bold => ZzClawMarkdownNodeType::Bold,
                    MarkdownConstruct::Italic => ZzClawMarkdownNodeType::Italic,
                    MarkdownConstruct::Strikethrough => ZzClawMarkdownNodeType::Strikethrough,
                    MarkdownConstruct::InlineCode => ZzClawMarkdownNodeType::InlineCode,
                    MarkdownConstruct::CodeBlock => ZzClawMarkdownNodeType::CodeBlock,
                    MarkdownConstruct::Blockquote => ZzClawMarkdownNodeType::Blockquote,
                    MarkdownConstruct::BulletItem => ZzClawMarkdownNodeType::BulletItem,
                    MarkdownConstruct::OrderedItem => ZzClawMarkdownNodeType::OrderedItem,
                    MarkdownConstruct::TaskItem => ZzClawMarkdownNodeType::TaskItem,
                    MarkdownConstruct::Link => ZzClawMarkdownNodeType::Link,
                    MarkdownConstruct::Image => ZzClawMarkdownNodeType::Image,
                    MarkdownConstruct::Html => ZzClawMarkdownNodeType::Html,
                    MarkdownConstruct::Table => ZzClawMarkdownNodeType::Table,
                    MarkdownConstruct::TableRow => ZzClawMarkdownNodeType::TableRow,
                    MarkdownConstruct::Rule => ZzClawMarkdownNodeType::Rule,
                    _ => ZzClawMarkdownNodeType::Other,
                },
                source_range: node.source_range(),
                content_range: node.content_range(),
                marker_ranges: node.marker_ranges().to_vec(),
                parent: node.parent(),
            })
            .collect::<Vec<_>>();
        let syntax = ZzClawMarkdownSyntax {
            token: snapshot.token(),
            source: Arc::from(snapshot.source()),
            nodes: nodes.into(),
            headings: headings.into(),
        };
        *self.cache.borrow_mut() = Some(syntax.clone());
        syntax
    }
}

/// Stable Unicode heading fragments; duplicate suffixes are assigned in document order.
pub fn heading_slug(label: &str) -> String {
    label
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|ch| {
            if ch.is_whitespace() {
                Some('-')
            } else if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                Some(ch)
            } else {
                None
            }
        })
        .collect()
}

impl ZzClawMarkdownSyntax {
    pub fn heading_for_fragment(&self, fragment: &str) -> Option<&ZzClawMarkdownHeading> {
        let fragment = fragment.strip_prefix('#').unwrap_or(fragment);
        let decoded = percent_encoding::percent_decode_str(fragment)
            .decode_utf8()
            .ok()?;
        self.headings
            .iter()
            .find(|heading| heading.slug.as_ref() == decoded.as_ref())
    }
}
