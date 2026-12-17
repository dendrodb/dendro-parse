//! DuckDB/SLT(Duck) lowering: parse tree from the generated DuckDB PEG parser
//! (`dendro-peg`) → unified `dendro-ir` SSA.
//!
//! SQLite-compatible SQL first goes through the existing semantic SQLite
//! lowering so standard constructs keep using `std.*` IR.  DuckDB-specific
//! syntax uses the generated PEG parse tree:
//!
//! - every grammar rule becomes `duckdb.rule` (with the grammar rule name);
//! - every token lexeme becomes `duckdb.token` (kind + token text);
//! - recognized DuckDB syntax extensions add type-preserving `duckdb.option`
//!   nodes (`qualify`, `pivot`, `unpivot`, `star_exclude`, `group_by_all`,
//!   `from_first`, `lambda`, ...), so dialect bits are explicit in IR;
//! - comments/trivia become `duckdb.trivia` nodes anchored by token ordinal;
//! - no raw SQL string is stored; the gate emitter renders SQL from the SSA
//!   tree/token structure.

use std::collections::BTreeSet;

use dendro_ir::observe::RewriteContext;
use dendro_ir::{Attr, BlockId, Module, Type, ValueId, ValueDef};
use dendro_peg_rust_parser::{
    grammar_spec, GrammarSpec, NodeKind, ParseTree, TokenType,
};

use crate::dialect::duckdb::{parse_tree_with_trivia, scan_comments, DialectProfile};
use crate::span::Span;
use crate::trivia::Comment;

type Attrs = std::collections::BTreeMap<String, Attr>;

fn expr_type() -> Type {
    Type::Other("expr".to_string())
}

fn put_str(attrs: &mut Attrs, key: &str, value: impl AsRef<str>) {
    attrs.insert(key.to_string(), Attr::Str(value.as_ref().to_string()));
}

fn put_int(attrs: &mut Attrs, key: &str, value: i64) {
    attrs.insert(key.to_string(), Attr::Int(value));
}

/// Lower SLT(Duck) SQL to SSA.  Tries the semantic SQLite lowering first
/// (preserving `std.*` for standard SQL), then falls back to the DuckDB parse
/// tree bridge, then to the SQLite-superset parse tree bridge.
pub fn parse_duckdb_to_ssa(sql: &str) -> Result<(Module, ValueId), String> {
    parse_duckdb_inner(sql, None)
}

/// Lower SLT(Duck) SQL with a rewrite context.  SQLite-compatible statements
/// go through the semantic-capable SQLite lowering; DuckDB-only parse-tree
/// fallback paths retain their existing tree IR (no semantic table expansion).
pub fn parse_duckdb_to_ssa_with_context<'ctx>(
    sql: &str,
    context: &RewriteContext<'ctx>,
) -> Result<(Module, ValueId), String> {
    parse_duckdb_inner(sql, Some(context))
}

fn parse_duckdb_inner(
    sql: &str,
    context: Option<&RewriteContext<'_>>,
) -> Result<(Module, ValueId), String> {
    let sqlite_result = match context {
        Some(context) => super::sqlite::parse_sqlite_to_ssa_with_context(sql, context),
        None => super::sqlite::parse_sqlite_to_ssa(sql),
    };
    let sqlite_err = match sqlite_result {
        Ok(result) => return Ok(result),
        Err(err) => err,
    };
    let duck_err = match lower_tree(sql, DialectProfile::DuckDb) {
        Ok(result) => return Ok(result),
        Err(err) => err,
    };
    match lower_tree(sql, DialectProfile::Sqlite) {
        Ok(result) => Ok(result),
        Err(sqlite_tree_err) => {
            // Keep the explicit parse error class visible to the pipeline /
            // corpus classifier, while retaining lowerer diagnostics.
            if duck_err.starts_with("DuckDB parse error") {
                Err(format!(
                    "{duck_err} (SQLite lowering: {sqlite_err}; SQLite profile: {sqlite_tree_err})"
                ))
            } else if sqlite_err.starts_with("SQLite parse error") {
                Err(format!(
                    "DuckDB parse error: {duck_err} (SQLite parse: {sqlite_err})"
                ))
            } else {
                Err(format!(
                    "unsupported SLT(Duck) SQL: {sqlite_err}; DuckDB tree: {duck_err}; SQLite profile: {sqlite_tree_err}"
                ))
            }
        }
    }
}

/// Lower strictly through the generated PEG parse tree for a selected profile.
pub fn lower_tree(sql: &str, profile: DialectProfile) -> Result<(Module, ValueId), String> {
    let (tree, comments) = parse_tree_with_trivia(sql, profile)?;
    lower_tree_with_comments(sql, &tree, &comments, profile)
}

fn lower_tree_with_comments(
    sql: &str,
    tree: &ParseTree,
    comments: &[Comment],
    _profile: DialectProfile,
) -> Result<(Module, ValueId), String> {
    let spec = grammar_spec();
    let real_tokens = tree
        .tokens
        .iter()
        .position(|t| t.token_type == TokenType::EndOfInput)
        .unwrap_or(tree.tokens.len());
    let mut seen = vec![false; real_tokens];
    let mut features = BTreeSet::new();
    let mut syntax = build_syntax(tree, spec, tree.root, &mut seen, &mut features);
    let mut order = Vec::new();
    collect_token_order(&syntax, &mut order);
    let expected: Vec<usize> = (0..real_tokens).collect();
    if order != expected {
        // Some grammar leaves may cover tokens in a different leaf order; fall
        // back to a deterministic flat token tree for this statement rather
        // than dropping or duplicating tokens.
        syntax = vec![SNode::Rule {
            name: "Program".to_string(),
            children: (0..real_tokens).map(|idx| SNode::Token { idx }).collect(),
        }];
    }

    let mut module = Module::new();
    let (_func, block) = module.add_function("query", Vec::new(), expr_type());
    let root_values = emit_syntax(&mut module, block, sql, tree, &syntax)?;
    let mut root = if root_values.len() == 1 {
        root_values[0]
    } else {
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "rule", "Sequence");
        add_op(
            &mut module,
            block,
            "duckdb.rule",
            root_values,
            expr_type(),
            attrs,
            None,
        )
    };
    for feature in &features {
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", "feature");
        put_str(&mut attrs, "value", feature);
        root = add_op(
            &mut module,
            block,
            "duckdb.option",
            vec![root],
            expr_type(),
            attrs,
            None,
        );
    }
    emit_trivia(&mut module, block, sql, tree, real_tokens, comments)?;
    module.add_op(
        block,
        "std.return",
        vec![root],
        Vec::new(),
        Attrs::new(),
        Vec::new(),
    );
    if let Err(errors) = dendro_ir::verify(&module) {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        return Err(format!(
            "internal error: lowered DuckDB SSA module does not verify: {}",
            messages.join("; ")
        ));
    }
    Ok((module, root))
}

fn add_op(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
    ty: Type,
    attrs: Attrs,
    span: Option<Span>,
) -> ValueId {
    let (op_id, results) = module.add_op(block, name, operands, vec![ty], attrs, Vec::new());
    if let Some(span) = span {
        module.ops[op_id.0 as usize].span = Some(dendro_ir::Span {
            start: span.start.offset as u32,
            end: span.end.offset as u32,
        });
    }
    results[0]
}

fn add_token_op(
    module: &mut Module,
    block: BlockId,
    sql: &str,
    tree: &ParseTree,
    idx: usize,
) -> ValueId {
    let token = &tree.tokens[idx];
    let kind = match token.token_type {
        TokenType::Keyword => "keyword",
        TokenType::Identifier => "identifier",
        TokenType::NumberLiteral => "number",
        TokenType::StringLiteral => "string",
        TokenType::Operator | TokenType::Terminator => "operator",
        TokenType::Invalid | TokenType::Comment | TokenType::EndOfInput => "literal",
    };
    let mut attrs = Attrs::new();
    put_str(&mut attrs, "kind", kind);
    put_str(&mut attrs, "text", &token.text);
    let span = Span::from_offsets(sql, token.offset, token.offset + token.length);
    add_op(module, block, "duckdb.token", Vec::new(), expr_type(), attrs, Some(span))
}

#[derive(Debug, Clone)]
enum SNode {
    Rule { name: String, children: Vec<SNode> },
    Token { idx: usize },
}

fn build_syntax(
    tree: &ParseTree,
    spec: &GrammarSpec,
    id: usize,
    seen: &mut [bool],
    features: &mut BTreeSet<String>,
) -> Vec<SNode> {
    let node = &tree.nodes[id];
    match node.kind {
        NodeKind::Rule => {
            let mut children = Vec::new();
            for &child in &node.children {
                children.extend(build_syntax(tree, spec, child, seen, features));
            }
            if children.is_empty() {
                return Vec::new();
            }
            let name = spec
                .rule_names
                .get(node.rule_id as usize)
                .copied()
                .unwrap_or("UnknownRule")
                .to_string();
            if let Some(feature) = feature_of_rule(&name) {
                features.insert(feature.to_string());
            }
            vec![SNode::Rule { name, children }]
        }
        NodeKind::Sequence
        | NodeKind::Choice
        | NodeKind::Optional
        | NodeKind::Repeat
        | NodeKind::OptionalRepeat => {
            let mut out = Vec::new();
            for &child in &node.children {
                out.extend(build_syntax(tree, spec, child, seen, features));
            }
            out
        }
        NodeKind::Literal | NodeKind::Atom => {
            if node.begin_tok >= node.end_tok {
                return Vec::new();
            }
            let mut out = Vec::new();
            let end = node.end_tok.min(seen.len());
            for idx in node.begin_tok..end {
                if idx >= seen.len() || seen[idx] {
                    continue;
                }
                let token = &tree.tokens[idx];
                if token.token_type == TokenType::EndOfInput || token.text.is_empty() {
                    continue;
                }
                seen[idx] = true;
                out.push(SNode::Token { idx });
            }
            out
        }
    }
}

fn collect_token_order(nodes: &[SNode], out: &mut Vec<usize>) {
    for node in nodes {
        match node {
            SNode::Rule { children, .. } => collect_token_order(children, out),
            SNode::Token { idx } => out.push(*idx),
        }
    }
}

fn emit_syntax(
    module: &mut Module,
    block: BlockId,
    sql: &str,
    tree: &ParseTree,
    nodes: &[SNode],
) -> Result<Vec<ValueId>, String> {
    let mut values = Vec::new();
    for node in nodes {
        match node {
            SNode::Token { idx } => values.push(add_token_op(module, block, sql, tree, *idx)),
            SNode::Rule { name, children } => {
                let child_values = emit_syntax(module, block, sql, tree, children)?;
                if child_values.is_empty() {
                    continue;
                }
                let mut attrs = Attrs::new();
                put_str(&mut attrs, "rule", name);
                values.push(add_op(
                    module,
                    block,
                    "duckdb.rule",
                    child_values,
                    expr_type(),
                    attrs,
                    None,
                ));
            }
        }
    }
    Ok(values)
}

fn emit_trivia(
    module: &mut Module,
    block: BlockId,
    sql: &str,
    tree: &ParseTree,
    real_tokens: usize,
    comments: &[Comment],
) -> Result<(), String> {
    // Re-scan only if caller-provided comments are empty for a SQL text that
    // still contains comments (parse tree tokens exclude comments, so the
    // scanner is the single source of trivia facts).
    let scanned;
    let comments = if comments.is_empty() {
        scanned = scan_comments(sql);
        scanned.as_slice()
    } else {
        comments
    };
    for comment in comments {
        let anchor = (0..real_tokens)
            .find(|&idx| tree.tokens[idx].offset >= comment.span.end.offset)
            .unwrap_or(real_tokens);
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", comment.kind.as_str());
        put_str(&mut attrs, "text", &comment.text);
        put_int(&mut attrs, "before_token", anchor as i64);
        add_op(
            module,
            block,
            "duckdb.trivia",
            Vec::new(),
            expr_type(),
            attrs,
            Some(comment.span),
        );
    }
    Ok(())
}

fn feature_of_rule(rule: &str) -> Option<&'static str> {
    Some(match rule {
        "QualifyClause" => "qualify",
        "PivotStatement" | "TablePivotClause" | "PivotKeyword" => "pivot",
        "UnpivotStatement" | "TableUnpivotClause" => "unpivot",
        "ExcludeList" | "ExcludeOrExcept" => "star_exclude",
        "ReplaceList" | "ReplaceEntries" => "star_replace",
        "RenameList" | "RenameEntries" => "star_rename",
        "GroupByAll" => "group_by_all",
        "OrderByAll" => "order_by_all",
        "LimitLiteralPercent" => "limit_percent",
        "FetchClause" | "FetchClauseWithValue" | "FetchClauseWithoutValue" | "FetchOnlyClause" => "fetch",
        "FromSelectClause" => "from_first",
        "TryCastKeyword" => "try_cast",
        "IntervalLiteral" => "interval",
        "StructExpression" => "struct_literal",
        "MapExpression" => "map_literal",
        "ArrayBoundedListExpression" | "BoundedListExpression" => "list_literal",
        "ArrowChainBody" | "ArrowChainTail" | "ArrowFullBody" => "lambda",
        "PositionalJoinPrefix" => "positional_join",
        "Asof" | "NearestJoinClause" => "asof_join",
        "TableSample" | "SelectSampleClause" | "UsingSample" => "sample",
        "AtClause" => "at_clause",
        "TableFunction" | "TableFunctionLateralOpt" | "TableFunctionAliasColon" => "table_function",
        "ValuesClause" => "values",
        "NamedParameterAssignment" => "named_argument",
        "Parameter" | "NumberedParameter" | "AnonymousParameter" => "parameter",
        _ => return None,
    })
}

/// Convenience: lower strictly through the DuckDB profile parse tree.
pub fn parse_duckdb_tree_to_ssa(sql: &str, profile: DialectProfile) -> Result<(Module, ValueId), String> {
    lower_tree(sql, profile)
}

// Keep ValueDef referenced for future semantic op lowering helpers.
#[allow(dead_code)]
fn _value_is_op(module: &Module, value: ValueId) -> bool {
    matches!(module.values[value.0 as usize].def, ValueDef::Op { .. })
}
