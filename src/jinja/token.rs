/// Byte offset span in the source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

/// The kind of Jinja delimiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JinjaTagKind {
    /// `{{ ... }}` — expression/variable interpolation.
    Expression,
    /// `{% ... %}` — statement (control flow, set, macro, etc.).
    Statement,
    /// `{# ... #}` — comment.
    Comment,
}

/// Whether the tag uses whitespace-stripping delimiters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WhitespaceControl {
    /// `{%-` or `{{-` or `{#-`
    pub strip_left: bool,
    /// `-%}` or `-}}` or `-#}`
    pub strip_right: bool,
}

/// A single Jinja tag extracted from the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JinjaTag {
    /// Kind of tag.
    pub kind: JinjaTagKind,
    /// The full original text including delimiters (e.g., `{{ foo | bar }}`).
    pub original: String,
    /// Just the inner content between delimiters (e.g., ` foo | bar `).
    pub content: String,
    /// Position in the original source.
    pub span: Span,
    /// Whitespace control markers.
    pub ws_control: WhitespaceControl,
}

/// Classification of Jinja block statements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JinjaBlockType {
    /// Opens a new block: `{% if %}`, `{% for %}`, `{% block %}`, `{% macro %}`, `{% call %}`.
    BlockStart,
    /// Closes a block: `{% endif %}`, `{% endfor %}`, etc.
    BlockEnd,
    /// Mid-block keyword: `{% else %}`, `{% elif %}`.
    BlockKeyword,
    /// Standalone statement: `{% set x = 1 %}`, `{% include ... %}`.
    Standalone,
}
