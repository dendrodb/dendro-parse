//! Source trivia captured by the grammar-owned lexers.
//!
//! `parse_with_trivia` returns the existing AST unchanged plus an ordered list
//! of comments with byte spans.  Comments are not folded into AST nodes so
//! existing AST shapes and equality stay stable; lowering consumes the sidecar
//! and encodes it in the IR as structured `std.comment` wrappers.

use crate::span::Span;

/// Lexical spelling of one SQL comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentKind {
    /// `-- ...` line comment.
    LineDash,
    /// `# ...` MySQL line comment.
    LineHash,
    /// `/* ... */` block comment (including MySQL `/*! ... */` executable
    /// comments until hint semantics are encoded separately).
    Block,
    /// MySQL optimizer hint comment `/*+ ... */`.
    OptimizerHint,
}

impl CommentKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            CommentKind::LineDash => "line_dash",
            CommentKind::LineHash => "line_hash",
            CommentKind::Block => "block",
            CommentKind::OptimizerHint => "hint_block",
        }
    }
}

/// One source comment with its original byte span and raw lexeme (delimiters
/// included, matching the source slice exactly).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub span: Span,
    pub kind: CommentKind,
    pub text: String,
}

impl Comment {
    pub fn new(span: Span, kind: CommentKind, text: impl Into<String>) -> Self {
        Self {
            span,
            kind,
            text: text.into(),
        }
    }
}
