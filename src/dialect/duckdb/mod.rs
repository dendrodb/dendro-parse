//! DuckDB/SLT(Duck) parse bridge: uses the generated DuckDB PEG parser from
//! `dendro-peg` (DuckDB or SQLite-superset profile) and exposes its parse tree
//! plus structure-preserving source comments.
//!
//! This module owns **no** SQL grammar of its own: syntax acceptance comes
//! from the vendored DuckDB v2.0.1 PEG grammar in `dendro-peg`; comments are
//! extracted as trivia with byte spans and anchored to tree tokens by
//! [`crate::lowering::duckdb`].

use crate::span::Span;
use crate::trivia::{Comment, CommentKind};

pub use dendro_peg_rust_parser::ParseTree;

/// Which generated parser profile to use for SLT(Duck).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuckDbProfile {
    /// DuckDB CLI-parity profile (`duckdb`).
    DuckDb,
    /// SQLite 3.50 superset profile (`sqlite`).
    Sqlite,
}

impl DuckDbProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            DuckDbProfile::DuckDb => "duckdb",
            DuckDbProfile::Sqlite => "sqlite",
        }
    }
}

/// Parse SQL with the selected generated profile and return the full parse
/// tree.  Errors are explicit with a byte offset (never a silently empty tree).
pub fn parse_tree(sql: &str, profile: DuckDbProfile) -> Result<ParseTree, String> {
    let result = match profile {
        DuckDbProfile::DuckDb => dendro_peg_rust_parser::parse_sql_tree(sql),
        DuckDbProfile::Sqlite => dendro_peg_rust_parser::parse_sql_tree_sqlite(sql),
    };
    result.map_err(|outcome| {
        let offset = outcome.offset.unwrap_or(0);
        format!(
            "DuckDB parse error at offset {offset} (profile {}): {}",
            profile.as_str(),
            outcome.message
        )
    })
}

/// Parse tree + ordered comments extracted from the original SQL text.
pub fn parse_tree_with_trivia(
    sql: &str,
    profile: DuckDbProfile,
) -> Result<(ParseTree, Vec<Comment>), String> {
    let tree = parse_tree(sql, profile)?;
    let comments = scan_comments(sql);
    Ok((tree, comments))
}

/// Extract comments from DuckDB SQL while skipping string literals, quoted
/// identifiers and dollar-quoted bodies.  Nested `/* ... */` comments are one
/// comment (matching DuckDB's tokenizer); `/*+ ... */` is classified as a hint
/// block.
pub fn scan_comments(sql: &str) -> Vec<Comment> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        match b {
            b'\'' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'\'' {
                        if i + 1 < len && bytes[i + 1] == b'\'' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'"' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'"' {
                        if i + 1 < len && bytes[i + 1] == b'"' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'`' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'`' {
                        if i + 1 < len && bytes[i + 1] == b'`' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'$' if i + 1 < len => {
                // Dollar-quoted string: $tag$ ... $tag$.  A lone `$` (or `$1`
                // parameter) is not a dollar quote.
                let mut j = i + 1;
                while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                if j < len && bytes[j] == b'$' {
                    let tag = &sql[i..=j];
                    if let Some(rel) = sql[j + 1..].find(tag) {
                        i = j + 1 + rel + tag.len();
                    } else {
                        i = len;
                    }
                } else {
                    i += 1;
                }
            }
            b'-' if i + 1 < len && bytes[i + 1] == b'-' => {
                let start = i;
                i += 2;
                while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                let end = i;
                out.push(Comment::new(
                    Span::from_offsets(sql, start, end),
                    CommentKind::LineDash,
                    sql[start..end].to_string(),
                ));
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                let start = i;
                let kind = if i + 2 < len && bytes[i + 2] == b'+' {
                    CommentKind::OptimizerHint
                } else {
                    CommentKind::Block
                };
                let mut depth = 1usize;
                i += 2;
                while i < len && depth > 0 {
                    if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                        depth += 1;
                        i += 2;
                    } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                let end = i.min(len);
                out.push(Comment::new(
                    Span::from_offsets(sql, start, end),
                    kind,
                    sql[start..end].to_string(),
                ));
            }
            _ => i += 1,
        }
    }
    out
}

/// True when `word` is a DuckDB grammar keyword (case-insensitive).  Used by
/// the IR->SQL emitter to quote keyword-named identifiers without duplicating
/// the keyword table outside dendro-peg.
pub fn is_keyword_word(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    dendro_peg_rust_parser::grammar_spec()
        .literals
        .iter()
        .any(|entry| entry.is_keyword() && entry.text.eq_ignore_ascii_case(&lower))
}
