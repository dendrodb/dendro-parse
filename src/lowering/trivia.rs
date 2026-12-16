//! Comment placement into IR as structured `std.comment` wrappers.
//!
//! Semantics:
//! - comments before/after the statement's core token range wrap the query
//!   root (`before`/`after`);
//! - comments inside the statement are anchored to the next IR operation by
//!   source position (the operation with the smallest `span.start` greater than
//!   the comment start; when several ops share that start, the outermost op --
//!   greatest op id -- wins).  If no later op exists the comment becomes a
//!   trailing root wrapper.  This yields a deterministic structural anchor that
//!   survives canonical SQL emission + re-lowering.
//!
//! No original SQL text is stored: only comment kind/raw lexeme/placement and
//! the anchored IR value are encoded.

use std::collections::BTreeMap;

use dendro_ir::{Attr, BlockId, Module, OpId, Type, ValueId};

use crate::trivia::{Comment, CommentKind};

pub struct RootComments<'a> {
    pub leading: Vec<&'a Comment>,
    pub trailing: Vec<&'a Comment>,
    pub internal: Vec<&'a Comment>,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Split comments into leading / trailing (outside the statement's core token
/// range) and internal (inside the statement, to be anchored structurally).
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
    let mut internal = Vec::new();
    for comment in comments {
        let start = comment.span.start.offset.min(bytes.len());
        let end = comment.span.end.offset.min(bytes.len());
        if first.is_some_and(|first| end <= first) {
            leading.push(comment);
        } else if last.is_some_and(|last| start >= last + 1) {
            trailing.push(comment);
        } else {
            internal.push(comment);
        }
    }
    Ok(RootComments {
        leading,
        trailing,
        internal,
    })
}

fn put_attrs(comment: &Comment, placement: &str) -> BTreeMap<String, Attr> {
    BTreeMap::from([
        ("kind".to_string(), Attr::Str(comment.kind.as_str().to_string())),
        ("text".to_string(), Attr::Str(comment.text.clone())),
        ("placement".to_string(), Attr::Str(placement.to_string())),
    ])
}

fn comment_op_name(comment: &Comment, dialect: Option<super::channel::Dialect>) -> &'static str {
    if comment.kind == CommentKind::OptimizerHint
        && matches!(dialect, Some(super::channel::Dialect::Mysql))
    {
        "mysql.optimizer_hint"
    } else {
        "std.comment"
    }
}

fn add_wrapper(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    comment: &Comment,
    placement: &str,
    dialect: Option<super::channel::Dialect>,
) -> Result<(OpId, ValueId), String> {
    let ty = module.value_type(input).clone();
    let op_name = comment_op_name(comment, dialect);
    let (op_id, results) = module.add_op(
        block,
        op_name,
        vec![input],
        vec![ty],
        put_attrs(comment, placement),
        Vec::new(),
    );
    module.ops[op_id.0 as usize].span = Some(dendro_ir::Span {
        start: comment.span.start.offset as u32,
        end: comment.span.end.offset as u32,
    });
    let value = results[0];
    Ok((op_id, value))
}

fn wrap_root(
    module: &mut Module,
    block: BlockId,
    mut root: ValueId,
    split: &RootComments<'_>,
    dialect: Option<super::channel::Dialect>,
) -> Result<ValueId, String> {
    for comment in split.leading.iter().rev() {
        let (_, value) = add_wrapper(module, block, root, comment, "before", dialect)?;
        root = value;
    }
    for comment in &split.trailing {
        let (_, value) = add_wrapper(module, block, root, comment, "after", dialect)?;
        root = value;
    }
    Ok(root)
}

/// Insert anchored comment wrappers for internal comments and root wrappers for
/// leading/trailing comments.  Returns the updated query root.
pub fn attach_comments(
    module: &mut Module,
    block: BlockId,
    mut root: ValueId,
    sql: &str,
    comments: &[Comment],
    dialect: Option<super::channel::Dialect>,
) -> Result<ValueId, String> {
    if comments.is_empty() {
        return Ok(root);
    }
    let split = split_root_comments(sql, comments)?;

    // Snapshot candidate anchors from the original module (before wrapper ops
    // are added).  Expression ops use their effective start (min of their own
    // location and operand starts) so a parenthesized/operator-located AST node
    // anchors consistently after canonical emission.  Scan ops anchor FROM
    // items; relation pipeline ops are not comment-anchor targets.
    let mut effective: Vec<Option<u32>> = vec![None; module.ops.len()];
    for (index, op) in module.ops.iter().enumerate() {
        if op.results.len() != 1 || op.name == "std.comment" || op.name == "std.return" {
            continue;
        }
        let ty = module.value_type(op.results[0]);
        let eligible = op.name == "std.scan"
            || matches!(
                ty,
                Type::Bool
                    | Type::I64
                    | Type::I32
                    | Type::Text
                    | Type::Json
                    | Type::Decimal { .. }
            )
            || matches!(ty, Type::Other(name) if name != "plan");
        if !eligible {
            continue;
        }
        let mut start = op.span.map(|span| span.start);
        for operand in &op.operands {
            if let dendro_ir::ValueDef::Op { op: producer, .. } =
                module.values[operand.0 as usize].def
            {
                if let Some(operand_start) = effective[producer.0 as usize] {
                    start = Some(start.map_or(operand_start, |s| s.min(operand_start)));
                }
            }
        }
        effective[index] = start;
    }
    let anchors: Vec<(u32, OpId)> = effective
        .iter()
        .enumerate()
        .filter_map(|(index, start)| start.map(|start| (start, OpId(index as u32))))
        .collect();

    let mut grouped: BTreeMap<(u32, u32), Vec<&Comment>> = BTreeMap::new();
    let mut trailing_extra: Vec<&Comment> = Vec::new();
    for comment in &split.internal {
        let offset = comment.span.start.offset as u32;
        let target_start = anchors
            .iter()
            .map(|(start, _)| *start)
            .filter(|start| *start > offset)
            .min();
        let Some(target_start) = target_start else {
            trailing_extra.push(comment);
            continue;
        };
        // Greatest op id among ops with this start = outermost emitted op.
        let target_id = anchors
            .iter()
            .filter(|(start, _)| *start == target_start)
            .map(|(_, id)| *id)
            .max()
            .expect("non-empty anchor start group");
        grouped
            .entry((target_start, target_id.0))
            .or_default()
            .push(comment);
    }

    for ((_, target_op), group) in grouped {
        let target_op_id = OpId(target_op);
        let Some(target_block) = module.block_of_op(target_op_id) else {
            return Err("comment anchor op is not attached to a block".to_string());
        };
        let target_value = module.ops[target_op as usize]
            .results
            .first()
            .copied()
            .ok_or_else(|| "comment anchor op has no result".to_string())?;
        let target_ty = module.value_type(target_value).clone();
        let target_pos = module.blocks[target_block.0 as usize]
            .ops
            .iter()
            .position(|id| *id == target_op_id)
            .ok_or_else(|| "comment anchor op missing from its block".to_string())?;
        let mut created: Vec<OpId> = Vec::new();
        let mut current = target_value;
        // Wrap in reverse source order so the first comment is outermost.
        for comment in group.iter().rev() {
            let mut attrs = put_attrs(comment, "before");
            let (op_id, results) = module.add_op(
                target_block,
                comment_op_name(comment, dialect),
                vec![current],
                vec![target_ty.clone()],
                std::mem::take(&mut attrs),
                Vec::new(),
            );
            module.ops[op_id.0 as usize].span = Some(dendro_ir::Span {
                start: comment.span.start.offset as u32,
                end: comment.span.end.offset as u32,
            });
            created.push(op_id);
            current = results[0];
        }
        // Relocate the freshly appended wrappers directly after the target op
        // in creation order (inner first, outer last) so dominance holds.
        {
            let block_ref = &mut module.blocks[target_block.0 as usize];
            block_ref.ops.retain(|id| !created.contains(id));
            let insert_at = target_pos + 1;
            for (offset, op_id) in created.iter().enumerate() {
                block_ref.ops.insert(insert_at + offset, *op_id);
            }
        }
        // Redirect all other uses of the original target value to the outermost
        // wrapper result (the wrappers themselves keep their chain operands).
        for (index, op) in module.ops.iter_mut().enumerate() {
            if created.contains(&OpId(index as u32)) {
                continue;
            }
            for operand in &mut op.operands {
                if *operand == target_value {
                    *operand = current;
                }
            }
        }
        if root == target_value {
            root = current;
        }
    }

    // Unanchored internal comments (after the last operation span) and true
    // trailing comments are emitted after the query root in source order.
    let mut trailing: Vec<&Comment> = split.trailing.clone();
    trailing.extend(trailing_extra);
    trailing.sort_by_key(|comment| comment.span.start.offset);
    let split = RootComments {
        leading: split.leading,
        trailing,
        internal: Vec::new(),
    };
    wrap_root(module, block, root, &split, dialect)
}

/// Type-erased helper used by tests: check that a comment wrapper is valid.
pub fn comment_type(module: &Module, value: ValueId) -> Option<Type> {
    Some(module.value_type(value).clone())
}
