//! Root-level comment placement for lowering.
//!
//! Comments outside the statement's core token range are encoded as
//! `std.comment` wrappers around the lowered root.  Comments inside the
//! statement need a structural anchor and are rejected explicitly until the
//! per-node anchor lowering lands (fail-closed).

use crate::trivia::Comment;

pub struct RootComments<'a> {
    pub leading: Vec<&'a Comment>,
    pub trailing: Vec<&'a Comment>,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Split comments into leading (before first non-trivia token) and trailing
/// (after last non-trivia token).  A comment inside the statement is rejected:
/// silently relocating it would lose the anchor information.
pub fn split_root_comments<'a>(
    sql: &str,
    comments: &'a [Comment],
) -> Result<RootComments<'a>, String> {
    let bytes = sql.as_bytes();
    let mut masked = vec![false; bytes.len()];
    for comment in comments {
        let start = comment.span.start.offset.min(bytes.len());
        let end = comment.span.end.offset.min(bytes.len());
        for byte in &mut masked[start..end] {
            *byte = true;
        }
    }
    let mut first = None;
    let mut last = None;
    for (offset, &byte) in bytes.iter().enumerate() {
        if masked[offset] || is_space(byte) || byte == b';' {
            continue;
        }
        first.get_or_insert(offset);
        last = Some(offset);
    }

    let mut leading = Vec::new();
    let mut trailing = Vec::new();
    for comment in comments {
        let start = comment.span.start.offset.min(bytes.len());
        let end = comment.span.end.offset.min(bytes.len());
        if first.is_some_and(|first| end <= first) {
            leading.push(comment);
        } else if last.is_some_and(|last| start >= last + 1) {
            trailing.push(comment);
        } else {
            return Err(format!(
                "unsupported SQL: comment inside statement (anchor lowering pending) at {}..{}",
                start, end
            ));
        }
    }
    Ok(RootComments { leading, trailing })
}
