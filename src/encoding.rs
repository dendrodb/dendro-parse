//! Dialect-aware source encoding chunks and fallback syntax-tree builder.
//!
//! `scan_style_chunks` partitions SQL bytes into exact lexical chunks
//! (`space`, comments, words, numbers, strings, quoted identifiers, operators,
//! punctuation, other) whose concatenation is byte-identical to the input.
//! These feed the `std.encoding_style` diagnostic IR (byte2byte e2e) and the
//! structured fallback syntax tree used when semantic lowering is not yet
//! available.  No single raw-SQL string is stored.

use dendro_ir::channel::Dialect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleChunk {
    pub kind: &'static str,
    pub text: String,
}

impl StyleChunk {
    pub fn new(kind: &'static str, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }
}

/// One node of the fallback structured syntax tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyntaxTree {
    Node {
        kind: &'static str,
        children: Vec<SyntaxTree>,
    },
    Token {
        kind: &'static str,
        text: String,
    },
}

fn is_space_byte(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

fn is_word_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

fn is_op_char(byte: u8) -> bool {
    matches!(
        byte,
        b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'=' | b'!' | b'~' | b'|' | b'&'
            | b'^' | b':' | b'?' | b'#' | b'@'
    )
}

fn scan_quote(bytes: &[u8], start: usize, quote: u8, backslash_escape: bool) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == quote {
            if i + 1 < bytes.len() && bytes[i + 1] == quote {
                i += 2;
                continue;
            }
            return i + 1;
        }
        if backslash_escape && byte == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        i += 1;
    }
    bytes.len()
}

/// Partition `sql` into exact lexical chunks.  Joining all `chunk.text` values
/// in order reproduces the original SQL byte-for-byte.
pub fn scan_style_chunks(sql: &str, dialect: Dialect) -> Vec<StyleChunk> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut chunks = Vec::new();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        if is_space_byte(b) {
            let start = i;
            while i < len && is_space_byte(bytes[i]) {
                i += 1;
            }
            chunks.push(StyleChunk::new("space", &sql[start..i]));
            continue;
        }
        // Line comments.
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            chunks.push(StyleChunk::new("line_comment", &sql[start..i]));
            continue;
        }
        if dialect == Dialect::Mysql && b == b'#' {
            let start = i;
            i += 1;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            chunks.push(StyleChunk::new("line_comment", &sql[start..i]));
            continue;
        }
        // Block comments (nested for PG/DuckDB; hint when `/*+`).
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            let nested = matches!(dialect, Dialect::Pg | Dialect::Duckdb);
            let hint = i + 2 < len && bytes[i + 2] == b'+';
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if nested && i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            chunks.push(StyleChunk::new(
                if hint { "hint_comment" } else { "block_comment" },
                &sql[start..i],
            ));
            continue;
        }
        // Prefixed quoted literal: E'...', X'...', B'...', N'...'.
        if i + 1 < len
            && bytes[i + 1] == b'\''
            && matches!(bytes[i], b'E' | b'e' | b'X' | b'x' | b'B' | b'b' | b'N' | b'n')
        {
            let start = i;
            let backslash = if matches!(bytes[i], b'E' | b'e') {
                matches!(dialect, Dialect::Pg | Dialect::Duckdb)
            } else {
                dialect == Dialect::Mysql
            };
            i = scan_quote(bytes, i + 1, b'\'', backslash);
            chunks.push(StyleChunk::new("string", &sql[start..i]));
            continue;
        }
        // Single-quoted string.
        if b == b'\'' {
            let start = i;
            i = scan_quote(bytes, i, b'\'', dialect == Dialect::Mysql);
            chunks.push(StyleChunk::new("string", &sql[start..i]));
            continue;
        }
        // Double-quoted identifier / string.
        if b == b'"' {
            let start = i;
            i = scan_quote(bytes, i, b'"', false);
            chunks.push(StyleChunk::new("quoted", &sql[start..i]));
            continue;
        }
        // Backtick quoted identifier (MySQL).
        if dialect == Dialect::Mysql && b == b'`' {
            let start = i;
            i = scan_quote(bytes, i, b'`', false);
            chunks.push(StyleChunk::new("quoted", &sql[start..i]));
            continue;
        }
        // SQLite bracket identifier.
        if dialect == Dialect::Sqlite && b == b'[' {
            let start = i;
            i += 1;
            while i < len && bytes[i] != b']' {
                i += 1;
            }
            if i < len {
                i += 1;
            }
            chunks.push(StyleChunk::new("quoted", &sql[start..i]));
            continue;
        }
        // Dollar-quoted strings (PG/DuckDB) and `$param` tokens.
        if b == b'$' {
            let start = i;
            let mut j = i + 1;
            while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            if j < len && bytes[j] == b'$' {
                let tag = &sql[start..=j];
                if let Some(rel) = sql[j + 1..].find(tag) {
                    i = j + 1 + rel + tag.len();
                } else {
                    i = len;
                }
                chunks.push(StyleChunk::new("string", &sql[start..i]));
                continue;
            }
            if j < len && bytes[j] != b'$' && j == i + 1 && !is_word_start(bytes[j]) {
                i += 1;
                chunks.push(StyleChunk::new("operator", "$"));
                continue;
            }
            i = j;
            chunks.push(StyleChunk::new("word", &sql[start..i]));
            continue;
        }
        // Numbers (including 0x/0b and decimal exponents).
        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            if b == b'0' && i + 1 < len && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B') {
                i += 2;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
            } else {
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
                if i < len && bytes[i] == b'.' {
                    i += 1;
                    while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                        i += 1;
                    }
                }
                if i < len && matches!(bytes[i], b'e' | b'E') {
                    let mut j = i + 1;
                    if j < len && matches!(bytes[j], b'+' | b'-') {
                        j += 1;
                    }
                    if j < len && bytes[j].is_ascii_digit() {
                        i = j;
                        while i < len && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
            }
            chunks.push(StyleChunk::new("number", &sql[start..i]));
            continue;
        }
        // Variables (@name / @@system.name) and words.
        if b == b'@' && i + 1 < len {
            let start = i;
            let mut j = i + 1;
            while j < len && bytes[j] == b'@' {
                j += 1;
            }
            if j > i + 1 || (j < len && is_word_char(bytes[j])) {
                while j < len && is_word_char(bytes[j]) {
                    j += 1;
                }
                i = j;
                chunks.push(StyleChunk::new("word", &sql[start..i]));
                continue;
            }
        }
        if is_word_start(b) {
            let start = i;
            while i < len && is_word_char(bytes[i]) {
                i += 1;
            }
            chunks.push(StyleChunk::new("word", &sql[start..i]));
            continue;
        }
        // `?` placeholders may carry digits (`?1`).
        if b == b'?' && i + 1 < len && bytes[i + 1].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            chunks.push(StyleChunk::new("operator", &sql[start..i]));
            continue;
        }
        if matches!(b, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b';' | b'.') {
            let start = i;
            i += 1;
            chunks.push(StyleChunk::new("punct", &sql[start..i]));
            continue;
        }
        if is_op_char(b) {
            let start = i;
            i += 1;
            while i < len && is_op_char(bytes[i]) {
                if bytes[i] == b'@'
                    || (bytes[i] == b'-' && i + 1 < len && bytes[i + 1] == b'-')
                    || (bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*')
                {
                    break;
                }
                i += 1;
            }
            chunks.push(StyleChunk::new("operator", &sql[start..i]));
            continue;
        }
        // Other UTF-8 scalar.
        let start = i;
        let ch = sql[i..].chars().next().unwrap_or('\0');
        i += ch.len_utf8().max(1);
        chunks.push(StyleChunk::new("other", &sql[start..i]));
    }
    if chunks.is_empty() {
        chunks.push(StyleChunk::new("other", ""));
    }
    chunks
}

/// Build a deterministic structural fallback tree from encoding chunks.
/// Whitespace is omitted; comments become `comment` tokens; balanced
/// parentheses/brackets/braces become nested nodes.
pub fn build_fallback_syntax_tree(chunks: &[StyleChunk]) -> SyntaxTree {
    #[derive(Clone)]
    struct Frame {
        kind: &'static str,
        expected_close: Option<&'static str>,
        children: Vec<SyntaxTree>,
    }
    let mut stack = vec![Frame {
        kind: "statement",
        expected_close: None,
        children: Vec::new(),
    }];
    for chunk in chunks {
        match chunk.kind {
            "space" => continue,
            "line_comment" | "block_comment" | "hint_comment" => {
                stack.last_mut().unwrap().children.push(SyntaxTree::Token {
                    kind: "comment",
                    text: chunk.text.clone(),
                });
            }
            "punct" => match chunk.text.as_str() {
                "(" => stack.push(Frame {
                    kind: "paren",
                    expected_close: Some(")"),
                    children: vec![SyntaxTree::Token {
                        kind: "punct",
                        text: "(".into(),
                    }],
                }),
                "[" => stack.push(Frame {
                    kind: "bracket",
                    expected_close: Some("]"),
                    children: vec![SyntaxTree::Token {
                        kind: "punct",
                        text: "[".into(),
                    }],
                }),
                "{" => stack.push(Frame {
                    kind: "brace",
                    expected_close: Some("}"),
                    children: vec![SyntaxTree::Token {
                        kind: "punct",
                        text: "{".into(),
                    }],
                }),
                close @ (")" | "]" | "}") => {
                    if stack.len() > 1
                        && stack.last().unwrap().expected_close == Some(close)
                    {
                        let mut frame = stack.pop().unwrap();
                        frame.children.push(SyntaxTree::Token {
                            kind: "punct",
                            text: close.into(),
                        });
                        stack.last_mut().unwrap().children.push(SyntaxTree::Node {
                            kind: frame.kind,
                            children: frame.children,
                        });
                    } else {
                        stack.last_mut().unwrap().children.push(SyntaxTree::Token {
                            kind: "punct",
                            text: chunk.text.clone(),
                        });
                    }
                }
                _ => stack.last_mut().unwrap().children.push(SyntaxTree::Token {
                    kind: "punct",
                    text: chunk.text.clone(),
                }),
            },
            kind => {
                stack.last_mut().unwrap().children.push(SyntaxTree::Token {
                    kind: match kind {
                        "word" | "number" | "string" | "quoted" | "operator" | "other" => kind,
                        _ => "other",
                    },
                    text: chunk.text.clone(),
                });
            }
        }
    }
    while stack.len() > 1 {
        let frame = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(SyntaxTree::Node {
            kind: frame.kind,
            children: frame.children,
        });
    }
    let root = stack.pop().unwrap();
    SyntaxTree::Node {
        kind: "statement",
        children: root.children,
    }
}
