//! Reference IR → SQL emitter for the stage-1 SQL e2e reconstructibility gate.
//!
//! It renders IR produced by `lowering::{pg,my,sqlite,duckdb}` back to canonical
//! SQL for the same dialect.  Comments/trivia are rendered from structured IR
//! nodes; no original SQL text is stored or replayed.

use dendro_ir::{Attr, Module, Operation, Type, ValueDef, ValueId};

use dendro_ir::channel::Dialect;

fn op_of(module: &Module, value: ValueId) -> Result<&Operation, String> {
    let def = module
        .values
        .get(value.0 as usize)
        .ok_or_else(|| format!("value %{} out of range", value.0))?
        .def;
    match def {
        ValueDef::Op { op, .. } => module
            .ops
            .get(op.0 as usize)
            .ok_or_else(|| format!("op {} out of range", op.0)),
        ValueDef::BlockArg { .. } => Err(format!("value %{} is a block argument", value.0)),
    }
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn attr_bool(op: &Operation, key: &str) -> Option<bool> {
    match op.attrs.get(key) {
        Some(Attr::Bool(value)) => Some(*value),
        _ => None,
    }
}

fn attr_int(op: &Operation, key: &str) -> Option<i64> {
    match op.attrs.get(key) {
        Some(Attr::Int(value)) => Some(*value),
        _ => None,
    }
}

fn is_query_type(ty: &Type) -> bool {
    matches!(ty, Type::Rel(_) | Type::Table(_)) || matches!(ty, Type::Other(name) if name == "plan")
}

fn is_simple_ident(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_keyword_word(name: &str, dialect: Dialect) -> bool {
    let lower = name.to_ascii_lowercase();
    match dialect {
        Dialect::Pg => crate::dialect::pg::keywords_gen::KEYWORDS
            .iter()
            .any(|(word, _, _, _)| *word == lower),
        Dialect::Sqlite => crate::dialect::slt::keywords_gen::KEYWORDS
            .iter()
            .any(|(word, _)| *word == lower),
        Dialect::Mysql => crate::dialect::my::lexer::is_keyword_word(&lower),
        Dialect::Duckdb => crate::dialect::duckdb::is_keyword_word(&lower),
    }
}

fn ident(name: &str, dialect: Dialect) -> String {
    let needs_quote = !is_simple_ident(name)
        || is_keyword_word(name, dialect)
        || (matches!(dialect, Dialect::Pg | Dialect::Mysql) && name.chars().any(|c| c.is_ascii_uppercase()));
    if !needs_quote {
        return name.to_string();
    }
    match dialect {
        Dialect::Mysql => format!("`{}`", name.replace('`', "``")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

fn string_literal(value: &str, dialect: Dialect) -> String {
    match dialect {
        Dialect::Mysql => {
            let mut out = String::with_capacity(value.len() + 2);
            out.push('\'');
            for ch in value.chars() {
                match ch {
                    '\\' => out.push_str("\\\\"),
                    '\'' => out.push_str("''"),
                    other => out.push(other),
                }
            }
            out.push('\'');
            out
        }
        _ => format!("'{}'", value.replace('\'', "''")),
    }
}

fn render_json_path_segments(segments: &[dendro_aef::semantic::JsonPathSegment]) -> String {
    fn simple_key(key: &str) -> bool {
        let mut chars = key.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    }
    fn escape_key(key: &str) -> String {
        let mut out = String::new();
        for ch in key.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                other => out.push(other),
            }
        }
        out
    }
    let mut path = String::from("$");
    for segment in segments {
        match segment {
            dendro_aef::semantic::JsonPathSegment::Index { index } => {
                path.push('[');
                path.push_str(&index.to_string());
                path.push(']');
            }
            dendro_aef::semantic::JsonPathSegment::Key { key } if simple_key(key) => {
                path.push('.');
                path.push_str(key);
            }
            dendro_aef::semantic::JsonPathSegment::Key { key } => {
                path.push_str(".\"");
                path.push_str(&escape_key(key));
                path.push('"');
            }
        }
    }
    path
}

fn render_pg_json_path_array(segments: &[dendro_aef::semantic::JsonPathSegment]) -> String {
    fn simple_key(key: &str) -> bool {
        let mut chars = key.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    }
    let mut parts = Vec::with_capacity(segments.len());
    for segment in segments {
        match segment {
            dendro_aef::semantic::JsonPathSegment::Index { index } => {
                parts.push(index.to_string());
            }
            dendro_aef::semantic::JsonPathSegment::Key { key } if simple_key(key) => {
                parts.push(key.clone());
            }
            dendro_aef::semantic::JsonPathSegment::Key { key } => {
                let escaped = key.replace('\\', "\\\\").replace('"', "\\\"");
                parts.push(format!("\"{escaped}\""));
            }
        }
    }
    format!("{{{}}}", parts.join(","))
}

fn is_comment_op(name: &str) -> bool {
    matches!(name, "std.comment" | "mysql.optimizer_hint")
}

fn is_encoding_style_op(name: &str) -> bool {
    name == "std.encoding_style"
}

fn unwrap_encoding_style(module: &Module, mut value: ValueId) -> Result<ValueId, String> {
    while let Ok(op) = op_of(module, value) {
        if !is_encoding_style_op(&op.name) {
            break;
        }
        value = *op
            .operands
            .first()
            .ok_or_else(|| "std.encoding_style missing input operand".to_string())?;
    }
    Ok(value)
}

fn collect_syntax_tokens(
    module: &Module,
    value: ValueId,
    out: &mut Vec<(String, String)>,
) -> Result<(), String> {
    let op = op_of(module, value)?;
    match op.name.as_str() {
        "std.syntax_token" => {
            let kind = attr_str(op, "kind").unwrap_or("other").to_string();
            let text = attr_str(op, "text")
                .ok_or_else(|| "std.syntax_token missing text".to_string())?
                .to_string();
            out.push((kind, text));
            Ok(())
        }
        "std.syntax_node" => {
            for child in &op.operands {
                collect_syntax_tokens(module, *child, out)?;
            }
            Ok(())
        }
        "std.encoding_style" => collect_syntax_tokens(module, op.operands[0], out),
        other => Err(format!("emit: unsupported syntax tree op `{other}`")),
    }
}

fn syntax_needs_space(
    prev: &(String, String),
    curr: &(String, String),
    dialect: Dialect,
) -> bool {
    let previous = prev.1.as_str();
    let current = curr.1.as_str();
    if matches!(current, "(" | "[" | "{") {
        // Function calls attach `(` to the name (`COUNT(*)`); MySQL
        // `INTERVAL (...)` literal spacing is handled by the caller with
        // token lookahead (INTERVAL(a,b) function vs INTERVAL (expr) unit).
        let _ = (previous, dialect);
        return false;
    }
    if matches!(current, "," | ";" | ")" | "]" | "}" | ".") {
        return false;
    }
    if matches!(previous, "(" | "[" | "{" | ".") {
        return false;
    }
    true
}

/// Canonical structural rendering of the fallback syntax tree (`std.syntax_node`
/// / `std.syntax_token`).  Whitespace is normalized; comments are retained.
pub fn render_syntax_tree(
    module: &Module,
    root: ValueId,
    dialect: Dialect,
) -> Result<String, String> {
    let mut tokens = Vec::new();
    collect_syntax_tokens(module, root, &mut tokens)?;
    let mut out = String::new();
    let mut previous: Option<&(String, String)> = None;
    for (index, token) in tokens.iter().enumerate() {
        let (kind, text) = (&token.0, &token.1);
        let line_comment = kind == "comment" && (text.starts_with("--") || text.starts_with("#"));
        if let Some(prev) = previous {
            let prev_line_comment = prev.0 == "comment"
                && (prev.1.starts_with("--") || prev.1.starts_with("#"));
            let interval_paren = prev.1.eq_ignore_ascii_case("INTERVAL") && text == "(";
            if prev_line_comment {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            } else if interval_paren {
                // `INTERVAL(a, b)` is MySQL's function form (comma inside);
                // `INTERVAL (expr) HOUR` is the literal form and needs a space.
                let mut depth = 0usize;
                let mut has_comma = false;
                for look in &tokens[index + 1..] {
                    match look.1.as_str() {
                        "(" => depth += 1,
                        ")" if depth == 0 => break,
                        ")" => depth -= 1,
                        "," if depth == 0 => has_comma = true,
                        _ => {}
                    }
                }
                if !has_comma {
                    out.push(' ');
                }
            } else if syntax_needs_space(prev, token, dialect) {
                out.push(' ');
            }
        }
        out.push_str(text);
        if line_comment {
            out.push('\n');
        }
        previous = Some(token);
    }
    Ok(out)
}

fn apply_comment(inner: &str, comment: &Operation) -> Result<String, String> {
    let text = attr_str(comment, "text")
        .ok_or_else(|| "std.comment missing text".to_string())?;
    let kind = attr_str(comment, "kind").unwrap_or("block");
    let placement = attr_str(comment, "placement").unwrap_or("before");
    let line = matches!(kind, "line_dash" | "line_hash");
    match placement {
        "before" => {
            if line {
                Ok(format!("{text}\n{inner}"))
            } else {
                Ok(format!("{text} {inner}"))
            }
        }
        "after" => {
            if line {
                Ok(format!("{inner} {text}\n"))
            } else {
                Ok(format!("{inner} {text}"))
            }
        }
        other => Err(format!("std.comment invalid placement `{other}`")),
    }
}

/// Render a value as SQL (query or scalar expression).
pub fn render_value(module: &Module, value: ValueId, dialect: Dialect) -> Result<String, String> {
    let ty = module.value_type(value);
    if is_query_type(ty) {
        render_query(module, value, dialect)
    } else {
        render_expr(module, value, dialect)
    }
}

/// Render a scalar expression value as target-dialect SQL.
pub fn render_expression_sql(
    module: &Module,
    value: ValueId,
    dialect: Dialect,
) -> Result<String, String> {
    render_expr(module, value, dialect)
}


struct CollectionHopSpec {
    relation: String,
    alias: String,
    members: Vec<String>,
    parents: Vec<String>,
}

fn collection_hops_from_op(op: &Operation) -> Result<Vec<CollectionHopSpec>, String> {
    let hop_len = attr_int(op, "hop_len").unwrap_or(0).max(0) as usize;
    if hop_len > 1 {
        let mut hops = Vec::with_capacity(hop_len);
        for hop_index in 0..hop_len {
            let base = format!("hop.{hop_index}");
            let relation = attr_str(op, &format!("{base}.relation"))
                .ok_or_else(|| format!("{} missing hop {hop_index} relation", op.name))?
                .to_string();
            let alias = attr_str(op, &format!("{base}.alias"))
                .ok_or_else(|| format!("{} missing hop {hop_index} alias", op.name))?
                .to_string();
            let member_len = attr_int(op, &format!("{base}.member_len"))
                .unwrap_or(0)
                .max(0) as usize;
            if member_len == 0 {
                return Err(format!("{} hop {hop_index} has no member columns", op.name));
            }
            let mut members = Vec::with_capacity(member_len);
            for member_index in 0..member_len {
                let member = attr_str(op, &format!("{base}.member.{member_index}"))
                    .ok_or_else(|| {
                        format!(
                            "{} hop {hop_index} missing member column {member_index}",
                            op.name
                        )
                    })?;
                members.push(member.to_string());
            }
            let parent_len = attr_int(op, &format!("{base}.parent_len"))
                .unwrap_or(0)
                .max(0) as usize;
            let mut parents = Vec::with_capacity(parent_len);
            for parent_index in 0..parent_len {
                let parent = attr_str(op, &format!("{base}.parent.{parent_index}"))
                    .ok_or_else(|| {
                        format!(
                            "{} hop {hop_index} missing parent column {parent_index}",
                            op.name
                        )
                    })?;
                parents.push(parent.to_string());
            }
            if hop_index > 0 && (parents.len() != members.len() || parents.is_empty()) {
                return Err(format!(
                    "{} hop {hop_index} has mismatched parent/member join columns",
                    op.name
                ));
            }
            hops.push(CollectionHopSpec {
                relation,
                alias,
                members,
                parents,
            });
        }
        return Ok(hops);
    }
    let relation = attr_str(op, "relation")
        .ok_or_else(|| format!("{} missing relation", op.name))?
        .to_string();
    let alias = attr_str(op, "alias")
        .ok_or_else(|| format!("{} missing alias", op.name))?
        .to_string();
    let member_len = attr_int(op, "member_len").unwrap_or(0).max(0) as usize;
    let mut members = Vec::with_capacity(member_len);
    for index in 0..member_len {
        let member = attr_str(op, &format!("member.{index}"))
            .ok_or_else(|| format!("{} missing member column {index}", op.name))?;
        members.push(member.to_string());
    }
    if members.is_empty() {
        return Err(format!("{} has no member columns", op.name));
    }
    Ok(vec![CollectionHopSpec {
        relation,
        alias,
        members,
        parents: Vec::new(),
    }])
}

fn render_collection_hops_from(
    hops: &[CollectionHopSpec],
    dialect: Dialect,
) -> Result<String, String> {
    let Some(root) = hops.first() else {
        return Err("collection relation has no hops".to_string());
    };
    let mut from = format!(
        "{} AS {}",
        render_relation_name(&root.relation, dialect),
        ident(&root.alias, dialect)
    );
    for hop_index in 1..hops.len() {
        let hop = &hops[hop_index];
        let previous = &hops[hop_index - 1];
        let mut on_conditions = Vec::with_capacity(hop.members.len());
        for (parent_column, member_column) in hop.parents.iter().zip(&hop.members) {
            on_conditions.push(format!(
                "{}.{} = {}.{}",
                ident(&previous.alias, dialect),
                ident(parent_column, dialect),
                ident(&hop.alias, dialect),
                ident(member_column, dialect)
            ));
        }
        from.push_str(&format!(
            " JOIN {} AS {} ON {}",
            render_relation_name(&hop.relation, dialect),
            ident(&hop.alias, dialect),
            on_conditions.join(" AND ")
        ));
    }
    Ok(from)
}

fn render_collection_aggregate_call(
    function: &str,
    distinct: bool,
    final_alias: &str,
    field: Option<&str>,
    dialect: Dialect,
) -> Result<String, String> {
    match function {
        "count" => Ok("COUNT(*)".to_string()),
        "count_distinct" => {
            let field = field.ok_or_else(|| "count_distinct missing field".to_string())?;
            Ok(format!(
                "COUNT(DISTINCT {}.{})",
                ident(final_alias, dialect),
                ident(field, dialect)
            ))
        }
        "sum" | "avg" | "min" | "max" => {
            let field = field.ok_or_else(|| format!("{function} missing field"))?;
            let column = format!(
                "{}.{}",
                ident(final_alias, dialect),
                ident(field, dialect)
            );
            let distinct_kw = if distinct && matches!(function, "sum" | "avg") {
                "DISTINCT "
            } else {
                ""
            };
            match function {
                "sum" => Ok(format!("COALESCE(SUM({distinct_kw}{column}), 0)")),
                "avg" => Ok(format!("AVG({distinct_kw}{column})")),
                "min" => Ok(format!("MIN({column})")),
                "max" => Ok(format!("MAX({column})")),
                _ => unreachable!(),
            }
        }
        other => Err(format!(
            "unsupported collection aggregate function `{other}`"
        )),
    }
}

fn render_collection_correlated_subquery(
    module: &Module,
    op: &Operation,
    dialect: Dialect,
    value_expr: &str,
) -> Result<String, String> {
    let hops = collection_hops_from_op(op)?;
    let root = &hops[0];
    if root.members.len() != op.operands.len() {
        return Err(format!(
            "{} expects {} root parent keys, got {}",
            op.name,
            root.members.len(),
            op.operands.len()
        ));
    }
    let from = render_collection_hops_from(&hops, dialect)?;
    let mut conditions = Vec::with_capacity(root.members.len());
    for (index, member_column) in root.members.iter().enumerate() {
        let parent = render_expr(module, op.operands[index], dialect)?;
        conditions.push(format!(
            "{}.{} = {}",
            ident(&root.alias, dialect),
            ident(member_column, dialect),
            parent
        ));
    }
    Ok(format!(
        "(SELECT {value_expr} FROM {from} WHERE {})",
        conditions.join(" AND ")
    ))
}

fn render_collection_predicate(
    module: &Module,
    op: &Operation,
    dialect: Dialect,
) -> Result<String, String> {
    let quantifier = attr_str(op, "quantifier")
        .ok_or_else(|| "std.collection_predicate missing quantifier".to_string())?;
    if !matches!(quantifier, "any" | "all") {
        return Err(format!(
            "std.collection_predicate unsupported quantifier `{quantifier}`"
        ));
    }
    let operator = attr_str(op, "operator")
        .ok_or_else(|| "std.collection_predicate missing operator".to_string())?;
    if !matches!(operator, "=" | "<>" | "<" | "<=" | ">" | ">=") {
        return Err(format!(
            "std.collection_predicate unsupported operator `{operator}`"
        ));
    }
    let field = attr_str(op, "field")
        .ok_or_else(|| "std.collection_predicate missing member field".to_string())?;
    let literal_kind = attr_str(op, "literal_kind")
        .ok_or_else(|| "std.collection_predicate missing literal_kind".to_string())?;
    let literal_value = attr_str(op, "literal_value");
    let hops = collection_hops_from_op(op)?;
    let root = &hops[0];
    if root.members.len() != op.operands.len() {
        return Err(format!(
            "std.collection_predicate expects {} root parent keys, got {}",
            root.members.len(),
            op.operands.len()
        ));
    }
    let from = render_collection_hops_from(&hops, dialect)?;
    let final_alias = hops
        .last()
        .map(|hop| hop.alias.as_str())
        .ok_or_else(|| "std.collection_predicate has no hops".to_string())?;
    let member_expr = format!("{}.{}", ident(final_alias, dialect), ident(field, dialect));
    let predicate = match literal_kind {
        "null" => match operator {
            "=" => format!("({member_expr} IS NULL)"),
            "<>" => format!("({member_expr} IS NOT NULL)"),
            _ => {
                return Err(
                    "std.collection_predicate null literal supports only = or <>".to_string(),
                )
            }
        },
        "bool" => {
            let value = literal_value.ok_or_else(|| {
                "std.collection_predicate bool literal missing literal_value".to_string()
            })?;
            let literal = match value {
                "true" | "TRUE" | "True" => "TRUE",
                "false" | "FALSE" | "False" => "FALSE",
                _ => {
                    return Err(format!(
                        "std.collection_predicate invalid bool literal `{value}`"
                    ))
                }
            };
            format!("({member_expr} {operator} {literal})")
        }
        "text" | "string" => {
            let value = literal_value.ok_or_else(|| {
                "std.collection_predicate text literal missing literal_value".to_string()
            })?;
            format!(
                "({member_expr} {operator} {})",
                string_literal(value, dialect)
            )
        }
        "int" | "integer" => {
            let value = literal_value.ok_or_else(|| {
                "std.collection_predicate int literal missing literal_value".to_string()
            })?;
            let parsed = value.parse::<i64>().map_err(|_| {
                format!("std.collection_predicate invalid int literal `{value}`")
            })?;
            format!("({member_expr} {operator} {parsed})")
        }
        "float" | "number" | "decimal" => {
            let value = literal_value.ok_or_else(|| {
                "std.collection_predicate numeric literal missing literal_value".to_string()
            })?;
            dendro_aef::query_governance::validate_number_literal(value)
                .map_err(|error| format!("std.collection_predicate {error}"))?;
            format!("({member_expr} {operator} {value})")
        }
        other => {
            return Err(format!(
                "std.collection_predicate unsupported literal_kind `{other}`"
            ))
        }
    };
    let mut conditions = Vec::with_capacity(root.members.len());
    for (index, member_column) in root.members.iter().enumerate() {
        let parent = render_expr(module, op.operands[index], dialect)?;
        conditions.push(format!(
            "{}.{} = {parent}",
            ident(&root.alias, dialect),
            ident(member_column, dialect)
        ));
    }
    let join_filter = conditions.join(" AND ");
    if quantifier == "any" {
        Ok(format!(
            "(EXISTS (SELECT 1 FROM {from} WHERE {join_filter} AND {predicate}))"
        ))
    } else {
        Ok(format!(
            "(NOT EXISTS (SELECT 1 FROM {from} WHERE {join_filter} AND (({predicate}) IS NOT TRUE)))"
        ))
    }
}

fn render_expr(module: &Module, value: ValueId, dialect: Dialect) -> Result<String, String> {
    let op = op_of(module, value)?;
    match op.name.as_str() {
        name if is_comment_op(name) => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            apply_comment(&inner, op)
        }
        "std.field" => {
            let mut parts = Vec::new();
            let len = attr_int(op, "part_len").unwrap_or(0);
            for index in 0..len {
                if let Some(part) = attr_str(op, &format!("part.{index}.value")) {
                    parts.push(ident(part, dialect));
                }
            }
            if parts.is_empty() {
                let name = attr_str(op, "name")
                    .ok_or_else(|| "std.field missing name".to_string())?;
                parts.push(ident(name, dialect));
            }
            Ok(parts.join("."))
        }
        "std.literal" => {
            let kind = attr_str(op, "kind").unwrap_or("string");
            let value = attr_str(op, "value").unwrap_or("");
            match kind {
                "int" | "integer" | "float" | "number" | "decimal" => Ok(value.to_string()),
                "text" | "string" => Ok(string_literal(value, dialect)),
                "null" => Ok("NULL".to_string()),
                "bool" | "boolean" => Ok(if value.eq_ignore_ascii_case("true") {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                }),
                other => Err(format!("std.literal unsupported kind `{other}`")),
            }
        }
        "std.bool_literal" => Ok(if attr_bool(op, "value").unwrap_or(false) {
            "TRUE".to_string()
        } else {
            "FALSE".to_string()
        }),
        "std.arith" | "std.compare" | "std.logic" => {
            let lhs = render_expr(module, op.operands[0], dialect)?;
            let rhs = render_expr(module, op.operands[1], dialect)?;
            let operator = attr_str(op, "op").ok_or_else(|| format!("{} missing op", op.name))?;
            Ok(format!("({lhs} {operator} {rhs})"))
        }
        "std.concat" => {
            let lhs = render_expr(module, op.operands[0], dialect)?;
            let rhs = render_expr(module, op.operands[1], dialect)?;
            Ok(format!("({lhs} || {rhs})"))
        }
        "std.not" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            Ok(format!("NOT ({inner})"))
        }
        "std.neg" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            Ok(format!("(-{inner})"))
        }
        "std.pos" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            Ok(format!("(+{inner})"))
        }
        "std.is_null" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            let negated = attr_bool(op, "negated").unwrap_or(false);
            Ok(format!(
                "({inner} IS {}NULL)",
                if negated { "NOT " } else { "" }
            ))
        }
        "std.in_list" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            let negated = attr_bool(op, "negated").unwrap_or(false);
            let items: Result<Vec<_>, String> = op.operands[1..]
                .iter()
                .map(|value| render_expr(module, *value, dialect))
                .collect();
            Ok(format!(
                "({inner} {}IN ({}))",
                if negated { "NOT " } else { "" },
                items?.join(", ")
            ))
        }
        "std.between" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            let low = render_expr(module, op.operands[1], dialect)?;
            let high = render_expr(module, op.operands[2], dialect)?;
            let negated = attr_bool(op, "negated").unwrap_or(false);
            Ok(format!(
                "({inner} {}BETWEEN {low} AND {high})",
                if negated { "NOT " } else { "" }
            ))
        }
        "std.like" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            let pattern = render_expr(module, op.operands[1], dialect)?;
            let negated = attr_bool(op, "negated").unwrap_or(false);
            let mut out = format!(
                "({inner} {}LIKE {pattern}",
                if negated { "NOT " } else { "" }
            );
            if let Some(escape) = attr_str(op, "escape") {
                out.push_str(&format!(" ESCAPE {}", string_literal(escape, dialect)));
            }
            out.push(')');
            Ok(out)
        }
        "std.search" => {
            let query = attr_str(op, "query")
                .ok_or_else(|| "emit: std.search missing query".to_string())?;
            if query.trim().is_empty() {
                return Err("emit: std.search query must be non-empty".to_string());
            }
            if op.operands.is_empty() {
                return Err("emit: std.search requires at least one field operand".to_string());
            }
            let language = attr_str(op, "language").unwrap_or("simple");
            match dialect {
                Dialect::Pg => {
                    let fields: Result<Vec<_>, String> = op
                        .operands
                        .iter()
                        .map(|value| {
                            let rendered = render_expr(module, *value, dialect)?;
                            Ok(format!("COALESCE(CAST({rendered} AS text), '')"))
                        })
                        .collect();
                    let fields = fields?;
                    let document = fields.join(" || ' ' || ");
                    let language_literal = string_literal(language, dialect);
                    let query_literal = string_literal(query, dialect);
                    Ok(format!(
                        "(to_tsvector({language_literal}, {document}) @@ plainto_tsquery({language_literal}, {query_literal}))"
                    ))
                }
                Dialect::Mysql => {
                    if !language.eq_ignore_ascii_case("simple") {
                        return Err(format!(
                            "emit: MySQL native full-text search does not support language `{language}`"
                        ));
                    }
                    let mut rendered_fields = Vec::with_capacity(op.operands.len());
                    let mut qualifier: Option<Vec<String>> = None;
                    for value in &op.operands {
                        let field_op = op_of(module, *value)?;
                        if field_op.name != "std.field" {
                            return Err(
                                "emit: MySQL native full-text search requires direct field operands"
                                    .to_string(),
                            );
                        }
                        let mut parts = Vec::new();
                        let len = attr_int(field_op, "part_len").unwrap_or(0).max(0) as usize;
                        for index in 0..len {
                            if let Some(part) = attr_str(field_op, &format!("part.{index}.value")) {
                                parts.push(part.to_string());
                            }
                        }
                        if parts.is_empty() {
                            if let Some(name) = attr_str(field_op, "name") {
                                parts.push(name.to_string());
                            }
                        }
                        if parts.is_empty() {
                            return Err(
                                "emit: MySQL std.search field operand has no column name"
                                    .to_string(),
                            );
                        }
                        let prefix = parts[..parts.len().saturating_sub(1)].to_vec();
                        match &qualifier {
                            None => qualifier = Some(prefix),
                            Some(existing) if existing != &prefix => {
                                return Err(
                                    "emit: MySQL native full-text search operands must belong to the same relation alias"
                                        .to_string(),
                                );
                            }
                            Some(_) => {}
                        }
                        rendered_fields.push(render_expr(module, *value, dialect)?);
                    }
                    let query_literal = string_literal(query, dialect);
                    Ok(format!(
                        "(MATCH({}) AGAINST ({query_literal} IN NATURAL LANGUAGE MODE))",
                        rendered_fields.join(", ")
                    ))
                }
                Dialect::Sqlite | Dialect::Duckdb => Err(format!(
                    "emit: std.search native full-text lowering is unsupported for {}; use an external search provider",
                    dialect.name()
                )),
            }
        }
        "std.function" => {
            let name = attr_str(op, "name")
                .or_else(|| attr_str(op, "name.0.value"))
                .ok_or_else(|| "std.function missing name".to_string())?;
            let wildcard = attr_str(op, "args.0.kind") == Some("wildcard");
            if wildcard {
                return Ok(format!("{name}(*)"));
            }
            let distinct = if attr_str(op, "duplicate_treatment") == Some("distinct") {
                "DISTINCT "
            } else {
                ""
            };
            let args: Result<Vec<_>, String> = op
                .operands
                .iter()
                .map(|value| render_expr(module, *value, dialect))
                .collect();
            let args = args?;
            if dialect == Dialect::Sqlite && name.eq_ignore_ascii_case("CONCAT") {
                if args.is_empty() {
                    return Ok("''".to_string());
                }
                return Ok(format!("({})", args.join(" || ")));
            }
            if dialect == Dialect::Mysql
                && name.eq_ignore_ascii_case("CONVERT")
                && args.len() == 2
                && op
                    .operands
                    .get(1)
                    .and_then(|value| op_of(module, *value).ok())
                    .is_some_and(|second| {
                        second.name == "std.literal"
                            && attr_str(second, "kind").is_some_and(|k| k == "text" || k == "string")
                    })
            {
                // `CONVERT(expr USING charset)` parses as a two-argument
                // function whose second argument is the charset text.
                let charset = op
                    .operands
                    .get(1)
                    .and_then(|value| op_of(module, *value).ok())
                    .and_then(|second| attr_str(second, "value"))
                    .unwrap_or_default();
                return Ok(format!("CONVERT({} USING {})", args[0], ident(charset, dialect)));
            }
            Ok(format!("{name}({distinct}{})", args.join(", ")))
        }
        "std.case" => {
            let has_operand = attr_bool(op, "operand").unwrap_or(false);
            let when_count = attr_int(op, "when_count").unwrap_or(0) as usize;
            let has_else = attr_bool(op, "has_else").unwrap_or(false);
            let mut index = 0usize;
            let mut out = String::from("CASE");
            if has_operand {
                out.push(' ');
                out.push_str(&render_expr(module, op.operands[index], dialect)?);
                index += 1;
            }
            for _ in 0..when_count {
                let when = render_expr(module, op.operands[index], dialect)?;
                let then = render_expr(module, op.operands[index + 1], dialect)?;
                index += 2;
                out.push_str(&format!(" WHEN {when} THEN {then}"));
            }
            if has_else {
                out.push_str(&format!(
                    " ELSE {}",
                    render_expr(module, op.operands[index], dialect)?
                ));
            }
            out.push_str(" END");
            Ok(out)
        }
        "std.cast" => {
            let inner = render_expr(module, op.operands[0], dialect)?;
            let target = attr_str(op, "target_type")
                .or_else(|| attr_str(op, "data_type"))
                .ok_or_else(|| "std.cast missing target_type".to_string())?;
            Ok(format!("CAST({inner} AS {target})"))
        }
        "std.collection_count" => {
            render_collection_correlated_subquery(module, op, dialect, "COUNT(*)")
        }
        "std.collection_predicate" => render_collection_predicate(module, op, dialect),
        "std.collection_aggregate" => {
            let function = attr_str(op, "function")
                .ok_or_else(|| "std.collection_aggregate missing function".to_string())?;
            let hops = collection_hops_from_op(op)?;
            let final_alias = hops
                .last()
                .map(|hop| hop.alias.as_str())
                .ok_or_else(|| "std.collection_aggregate has no hops".to_string())?;
            let distinct = attr_bool(op, "distinct").unwrap_or(false);
            let value = render_collection_aggregate_call(
                function,
                distinct,
                final_alias,
                attr_str(op, "field"),
                dialect,
            )?;
            render_collection_correlated_subquery(module, op, dialect, &value)
        }
        "std.json_get" => {
            if op.operands.len() != 2 {
                return Err("std.json_get expects a document and a constant path".to_string());
            }
            let document = render_expr(module, op.operands[0], dialect)?;
            let path_op = op_of(module, op.operands[1])?;
            if path_op.name != "std.literal" {
                return Err("emit: std.json_get path must be a constant text literal".to_string());
            }
            let kind = attr_str(path_op, "kind").unwrap_or("");
            if !matches!(kind, "text" | "string") {
                return Err("emit: std.json_get path literal must be text".to_string());
            }
            let path = attr_str(path_op, "value")
                .ok_or_else(|| "emit: std.json_get path literal missing value".to_string())?;
            let segments = dendro_aef::semantic::parse_json_path(path)
                .map_err(|error| format!("emit: std.json_get {}", error.message))?;
            match dialect {
                Dialect::Pg => {
                    let path_array = render_pg_json_path_array(&segments);
                    Ok(format!(
                        "(CAST({document} AS jsonb) #>> {})",
                        string_literal(&path_array, dialect)
                    ))
                }
                Dialect::Mysql => {
                    let json_path = render_json_path_segments(&segments);
                    Ok(format!(
                        "JSON_UNQUOTE(JSON_EXTRACT({document}, {}))",
                        string_literal(&json_path, dialect)
                    ))
                }
                Dialect::Sqlite => {
                    let json_path = render_json_path_segments(&segments);
                    Ok(format!(
                        "json_extract({document}, {})",
                        string_literal(&json_path, dialect)
                    ))
                }
                Dialect::Duckdb => {
                    let json_path = render_json_path_segments(&segments);
                    Ok(format!(
                        "json_extract_string({document}, {})",
                        string_literal(&json_path, dialect)
                    ))
                }
            }
        }
        other => Err(format!("emit: unsupported expression op `{other}`")),
    }
}

struct Parts {
    items: Option<Vec<String>>,
    wildcard: bool,
    distinct: bool,
    distinct_on: Vec<String>,
    from: Option<String>,
    filters: Vec<(bool, ValueId)>,
    group_by: Vec<String>,
    has_aggregate: bool,
    order: Vec<(String, bool)>,
    limit: Option<i64>,
    offset: Option<i64>,
    setop: Option<(String, String, String, bool)>,
    upsert: Option<String>,
}

impl Parts {
    fn new() -> Self {
        Self {
            items: None,
            wildcard: false,
            distinct: false,
            distinct_on: Vec::new(),
            from: None,
            filters: Vec::new(),
            group_by: Vec::new(),
            has_aggregate: false,
            order: Vec::new(),
            limit: None,
            offset: None,
            setop: None,
            upsert: None,
        }
    }
}

fn render_query(module: &Module, root: ValueId, dialect: Dialect) -> Result<String, String> {
    render_query_impl(module, root, dialect, true)
}

fn render_query_impl(
    module: &Module,
    root: ValueId,
    dialect: Dialect,
    apply_ctes: bool,
) -> Result<String, String> {
    let op = op_of(module, root)?;
    if is_comment_op(&op.name) {
        let inner = render_query_impl(module, op.operands[0], dialect, apply_ctes)?;
        return apply_comment(&inner, op);
    }
    let mut parts = Parts::new();
    let mut current = root;
    loop {
        let op = op_of(module, current)?;
        if is_comment_op(&op.name) {
            let inner = op.operands.first().copied().ok_or_else(|| {
                "emit: comment wrapper in relation chain has no input".to_string()
            })?;
            let inner_op = op_of(module, inner)?;
            if matches!(
                inner_op.name.as_str(),
                "std.scan" | "std.join" | "std.values" | "std.cte"
            ) || is_comment_op(&inner_op.name)
            {
                parts.from = render_from(module, current, dialect)?;
                break;
            }
            return Err("emit: comment wrapper in relation-chain middle not supported".to_string());
        }
        match op.name.as_str() {
            "std.limit" => {
                if parts.limit.is_none() {
                    parts.limit = attr_int(op, "limit");
                    parts.offset = attr_int(op, "offset");
                    if parts.offset == Some(0) {
                        parts.offset = None;
                    }
                }
                current = op.operands[0];
            }
            "std.sort" => {
                for (index, key) in op.operands.iter().skip(1).enumerate() {
                    let asc = attr_bool(op, &format!("sort_keys.{index}.asc")).unwrap_or(true);
                    parts.order.push((render_expr(module, *key, dialect)?, asc));
                }
                current = op.operands[0];
            }
            "std.distinct" => {
                parts.distinct = true;
                current = op.operands[0];
            }
            "std.project" => {
                let wildcard = attr_bool(op, "wildcard").unwrap_or(false);
                if attr_bool(op, "semantic.dedup").unwrap_or(false) {
                    parts.distinct = true;
                }
                let mut items = Vec::new();
                for (index, expr) in op.operands.iter().skip(1).enumerate() {
                    let rendered = render_expr(module, *expr, dialect)?;
                    if let Some(name) = attr_str(op, &format!("names.{index}")) {
                        // Expression-derived names (e.g. `a AND b`) are computed
                        // by the lowering from the re-parsed AST; adding an
                        // explicit alias would change their case/spelling.
                        let norm = |text: &str| -> String {
                            text.chars()
                                .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
                                .collect()
                        };
                        let mut candidate = rendered.as_str();
                        if candidate.starts_with('(') && candidate.ends_with(')') {
                            candidate = &candidate[1..candidate.len() - 1];
                        }
                        let truncated_default = name.chars().count() == 40
                            && candidate.chars().take(40).collect::<String>() == name;
                        if norm(&rendered) == norm(name) || truncated_default {
                            items.push(rendered);
                        } else {
                            items.push(format!("{rendered} AS {}", ident(name, dialect)));
                        }
                    } else {
                        items.push(rendered);
                    }
                }
                parts.items = Some(items);
                parts.wildcard = wildcard;
                current = op.operands[0];
            }
            "std.filter" => {
                parts.filters.push((parts.has_aggregate, op.operands[1]));
                current = op.operands[0];
            }
            "std.aggregate" => {
                parts.has_aggregate = true;
                let keys_len = attr_int(op, "keys_len").unwrap_or(0).max(0) as usize;
                for key in op.operands.iter().skip(1).take(keys_len) {
                    parts.group_by.push(render_expr(module, *key, dialect)?);
                }
                current = op.operands[0];
            }
            "pg.distinct_on" => {
                for key in op.operands.iter().skip(1) {
                    parts.distinct_on.push(render_expr(module, *key, dialect)?);
                }
                current = op.operands[0];
            }
            "std.setop" => {
                let left = render_query_impl(module, op.operands[0], dialect, false)?;
                let right = render_query_impl(module, op.operands[1], dialect, false)?;
                let kind = attr_str(op, "kind").unwrap_or("union").to_string();
                let all = attr_bool(op, "all").unwrap_or(false);
                parts.setop = Some((left, right, kind, all));
                break;
            }
            "mysql.on_duplicate_key_update" => {
                parts.upsert = Some(render_mysql_upsert(module, op, dialect)?);
                break;
            }
            "std.scan" | "std.join" | "std.values" => {
                parts.from = render_from(module, current, dialect)?;
                break;
            }
            "std.cte" => {
                return Err("emit: std.cte must be emitted from its region/block".to_string());
            }
            other => return Err(format!("emit: unsupported relation op `{other}`")),
        }
    }
    let sql_body = render_parts(module, &parts, dialect)?;
    if !apply_ctes {
        return Ok(sql_body);
    }
    // Prefix CTE definitions from the enclosing block (with CTEs are emitted as
    // region-bearing std.cte ops before the outer query).  Set-operation
    // operands are rendered with apply_ctes=false so a top-level WITH is
    // emitted exactly once.
    let ctes = collect_ctes(module, root, dialect)?;
    if ctes.is_empty() {
        Ok(sql_body)
    } else {
        Ok(format!("WITH {} {}", ctes.join(", "), sql_body))
    }
}

fn render_parts(module: &Module, parts: &Parts, dialect: Dialect) -> Result<String, String> {
    if let Some(sql) = &parts.upsert {
        return Ok(sql.clone());
    }
    if let Some((left, right, kind, all)) = &parts.setop {
        let op_sql = match kind.as_str() {
            "union" => "UNION",
            "except" => "EXCEPT",
            "intersect" => "INTERSECT",
            other => return Err(format!("emit: unsupported setop kind `{other}`")),
        };
        let mut out = format!(
            "{left} {op_sql}{} {right}",
            if *all { " ALL" } else { "" }
        );
        if !parts.order.is_empty() {
            let keys: Vec<String> = parts
                .order
                .iter()
                .map(|(expr, asc)| format!("{expr}{}", if *asc { "" } else { " DESC" }))
                .collect();
            out.push_str(&format!(" ORDER BY {}", keys.join(", ")));
        }
        if let Some(limit) = parts.limit {
            out.push_str(&format!(" LIMIT {limit}"));
        }
        if let Some(offset) = parts.offset {
            out.push_str(&format!(" OFFSET {offset}"));
        }
        return Ok(out);
    }
    let items = parts.items.as_ref().ok_or_else(|| {
        "emit: relation chain has no project (unsupported query shape)".to_string()
    })?;
    let mut select_items = Vec::new();
    if parts.wildcard {
        select_items.push("*".to_string());
    }
    select_items.extend(items.iter().cloned());
    let mut out = String::from("SELECT ");
    if !parts.distinct_on.is_empty() {
        out.push_str(&format!(
            "DISTINCT ON ({}) ",
            parts.distinct_on.join(", ")
        ));
    } else if parts.distinct {
        out.push_str("DISTINCT ");
    }
    out.push_str(&select_items.join(", "));
    if let Some(from) = &parts.from {
        out.push_str(&format!(" FROM {from}"));
    }
    let wheres: Vec<String> = parts
        .filters
        .iter()
        .filter(|(below, _)| !parts.has_aggregate || *below)
        .map(|(_, value)| render_expr(module, *value, dialect))
        .collect::<Result<_, _>>()?;
    let havings: Vec<String> = if parts.has_aggregate {
        parts
            .filters
            .iter()
            .filter(|(below, _)| !*below)
            .map(|(_, value)| render_expr(module, *value, dialect))
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    if !wheres.is_empty() {
        out.push_str(&format!(" WHERE {}", wheres.join(" AND ")));
    }
    if !parts.group_by.is_empty() {
        out.push_str(&format!(" GROUP BY {}", parts.group_by.join(", ")));
    }
    if !havings.is_empty() {
        out.push_str(&format!(" HAVING {}", havings.join(" AND ")));
    }
    if !parts.order.is_empty() {
        let keys: Vec<String> = parts
            .order
            .iter()
            .map(|(expr, asc)| format!("{expr}{}", if *asc { "" } else { " DESC" }))
            .collect();
        out.push_str(&format!(" ORDER BY {}", keys.join(", ")));
    }
    if let Some(limit) = parts.limit {
        out.push_str(&format!(" LIMIT {limit}"));
    }
    if let Some(offset) = parts.offset {
        out.push_str(&format!(" OFFSET {offset}"));
    }
    Ok(out)
}

fn render_relation_name(name: &str, dialect: Dialect) -> String {
    if let Some((schema, table)) = name.split_once('.') {
        if !schema.is_empty() && !table.is_empty() && !table.contains('.') {
            return format!("{}.{}", ident(schema, dialect), ident(table, dialect));
        }
    }
    ident(name, dialect)
}

fn render_from(module: &Module, value: ValueId, dialect: Dialect) -> Result<Option<String>, String> {
    let op = op_of(module, value)?;
    match op.name.as_str() {
        "std.values" => Ok(None),
        "std.scan" => {
            let table = attr_str(op, "table")
                .ok_or_else(|| "std.scan missing table".to_string())?;
            let mut out = render_relation_name(table, dialect);
            if let Some(alias) = attr_str(op, "alias") {
                out.push_str(&format!(" AS {}", ident(alias, dialect)));
            }
            if attr_bool(op, "cost.index.pushdown").unwrap_or(false) {
                if let Some(index) = attr_str(op, "cost.index.name") {
                    match dialect {
                        Dialect::Sqlite => {
                            out.push_str(&format!(" INDEXED BY {}", ident(index, dialect)));
                        }
                        Dialect::Mysql => {
                            out.push_str(&format!(" USE INDEX ({})", ident(index, dialect)));
                        }
                        _ => {}
                    }
                }
            }
            Ok(Some(out))
        }
        "std.derived_aggregate" => {
            let derived_alias = attr_str(op, "derived_alias")
                .ok_or_else(|| "std.derived_aggregate missing derived_alias".to_string())?;
            let function = attr_str(op, "function")
                .ok_or_else(|| "std.derived_aggregate missing function".to_string())?;
            let hops = collection_hops_from_op(op)?;
            let root = &hops[0];
            let final_alias = hops
                .last()
                .map(|hop| hop.alias.as_str())
                .ok_or_else(|| "std.derived_aggregate has no hops".to_string())?;
            let distinct = attr_bool(op, "distinct").unwrap_or(false);
            let value = render_collection_aggregate_call(
                function,
                distinct,
                final_alias,
                attr_str(op, "field"),
                dialect,
            )?;
            let from = render_collection_hops_from(&hops, dialect)?;
            let mut select_items = vec![format!("{value} AS {}", ident("__value", dialect))];
            let mut group_items = Vec::with_capacity(root.members.len());
            for (index, column) in root.members.iter().enumerate() {
                let source = format!(
                    "{}.{}",
                    ident(&root.alias, dialect),
                    ident(column, dialect)
                );
                select_items.push(format!(
                    "{source} AS {}",
                    ident(&format!("__k{index}"), dialect)
                ));
                group_items.push(source);
            }
            Ok(Some(format!(
                "(SELECT {} FROM {} GROUP BY {}) AS {}",
                select_items.join(", "),
                from,
                group_items.join(", "),
                ident(derived_alias, dialect)
            )))
        }
        "std.join" => {
            let left = render_from(module, op.operands[0], dialect)?
                .ok_or_else(|| "emit: join left is not a table expression".to_string())?;
            let right = render_from(module, op.operands[1], dialect)?
                .ok_or_else(|| "emit: join right is not a table expression".to_string())?;
            let on = render_expr(module, op.operands[2], dialect)?;
            let kind = attr_str(op, "kind").unwrap_or("inner");
            let join_kw = match kind {
                "inner" => "JOIN",
                "left" => "LEFT JOIN",
                other => return Err(format!("emit: unsupported join kind `{other}`")),
            };
            Ok(Some(format!("{left} {join_kw} {right} ON {on}")))
        }
        name if is_comment_op(name) => {
            let inner = render_from(module, op.operands[0], dialect)?
                .ok_or_else(|| "emit: comment around non-table from".to_string())?;
            apply_comment(&inner, op).map(Some)
        }
        other => Err(format!("emit: unsupported from op `{other}`")),
    }
}

fn collect_ctes(module: &Module, root: ValueId, dialect: Dialect) -> Result<Vec<String>, String> {
    let root_op = op_of(module, root)?;
    // Locate the root op in a block.  Comment wrappers share the enclosing block.
    let op_id = (0..module.ops.len())
        .find(|index| std::ptr::eq(&module.ops[*index], root_op))
        .ok_or_else(|| "emit: cannot locate root op".to_string())?;
    let block = module
        .blocks
        .iter()
        .find(|block| block.ops.iter().any(|id| id.0 as usize == op_id))
        .ok_or_else(|| "emit: root op is not in a block".to_string())?;
    let mut out = Vec::new();
    for op_id in &block.ops {
        let op = &module.ops[op_id.0 as usize];
        if op.name != "std.cte" {
            continue;
        }
        let name = attr_str(op, "name").ok_or_else(|| "std.cte missing name".to_string())?;
        let region = op
            .regions
            .first()
            .ok_or_else(|| "std.cte missing body region".to_string())?;
        let body_block = module
            .regions
            .get(region.0 as usize)
            .and_then(|region| region.blocks.first())
            .ok_or_else(|| "std.cte body region has no block".to_string())?;
        let ret = module
            .blocks
            .get(body_block.0 as usize)
            .and_then(|block| block.terminator)
            .ok_or_else(|| "std.cte body block has no terminator".to_string())?;
        let ret_op = &module.ops[ret.0 as usize];
        if ret_op.name != "std.return" {
            return Err("std.cte body block terminator is not std.return".to_string());
        }
        let body = render_query(module, ret_op.operands[0], dialect)?;
        let names_len = attr_int(op, "names_len").unwrap_or(0).max(0) as usize;
        let mut cols = Vec::new();
        for index in 0..names_len {
            if let Some(col) = attr_str(op, &format!("names.{index}")) {
                cols.push(ident(col, dialect));
            }
        }
        let cols = if cols.is_empty() {
            String::new()
        } else {
            format!("({})", cols.join(", "))
        };
        out.push(format!("{}{} AS ({body})", ident(name, dialect), cols));
    }
    Ok(out)
}

fn render_mysql_upsert(
    module: &Module,
    op: &Operation,
    dialect: Dialect,
) -> Result<String, String> {
    let table = attr_str(op, "table").ok_or_else(|| "mysql upsert missing table".to_string())?;
    let columns_len = attr_int(op, "columns_len").unwrap_or(0).max(0) as usize;
    let columns: Vec<String> = (0..columns_len)
        .filter_map(|index| attr_str(op, &format!("columns.{index}")).map(|c| ident(c, dialect)))
        .collect();
    let values_rows = attr_int(op, "values_rows").unwrap_or(0).max(0) as usize;
    let values_len = attr_int(op, "values_len").unwrap_or(0).max(0) as usize;
    let assignments_len = attr_int(op, "assignments_len").unwrap_or(0).max(0) as usize;
    let mut operands = op.operands.iter().skip(1);
    let mut values = Vec::with_capacity(values_len);
    for _ in 0..values_len {
        let value = operands
            .next()
            .ok_or_else(|| "mysql upsert missing value operand".to_string())?;
        values.push(render_expr(module, *value, dialect)?);
    }
    let mut assignments = Vec::with_capacity(assignments_len);
    for index in 0..assignments_len {
        let value = operands
            .next()
            .ok_or_else(|| "mysql upsert missing assignment operand".to_string())?;
        let column = attr_str(op, &format!("assignment_columns.{index}"))
            .ok_or_else(|| "mysql upsert missing assignment column".to_string())?;
        assignments.push(format!(
            "{} = {}",
            ident(column, dialect),
            render_expr(module, *value, dialect)?
        ));
    }
    let mut out = format!("INSERT INTO {}", ident(table, dialect));
    if !columns.is_empty() {
        out.push_str(&format!(" ({})", columns.join(", ")));
    }
    out.push_str(" VALUES ");
    let rows_count = if values_rows == 0 { 1 } else { values_rows };
    // rows_count 恒非零（上方把 0 归一为 1）。
    let row_width = values.len() / rows_count;
    let mut rows = Vec::new();
    for row in 0..rows_count {
        let start = (row * row_width).min(values.len());
        let end = ((row + 1) * row_width).min(values.len());
        rows.push(format!("({})", values[start..end].join(", ")));
    }
    out.push_str(&rows.join(", "));
    out.push_str(" ON DUPLICATE KEY UPDATE ");
    out.push_str(&assignments.join(", "));
    Ok(out)
}

fn is_true_literal(module: &Module, value: ValueId) -> bool {
    if let Ok(op) = op_of(module, value) {
        return op.name == "std.bool_literal" && attr_bool(op, "value") == Some(true);
    }
    false
}

fn dml_table_name(module: &Module, value: ValueId) -> Result<String, String> {
    let op = op_of(module, value)?;
    if op.name != "std.table" {
        return Err(format!("emit DML: expected std.table token, got `{}`", op.name));
    }
    attr_str(op, "name")
        .map(str::to_string)
        .ok_or_else(|| "emit DML: std.table missing `name`".to_string())
}

fn dml_project_items(
    module: &Module,
    value: ValueId,
) -> Result<(Vec<ValueId>, Vec<String>), String> {
    let op = op_of(module, value)?;
    if op.name != "std.project" {
        return Err(format!(
            "emit DML: expected std.project assignment/value plan, got `{}`",
            op.name
        ));
    }
    let expressions = op.operands.iter().skip(1).copied().collect::<Vec<_>>();
    let names = (0..expressions.len())
        .map(|index| attr_str(op, &format!("names.{index}")).unwrap_or("").to_string())
        .collect::<Vec<_>>();
    Ok((expressions, names))
}

fn render_insert(module: &Module, op: &Operation, dialect: Dialect) -> Result<String, String> {
    let table = dml_table_name(module, op.operands[0])?;
    let relation = render_relation_name(&table, dialect);
    let (mut project_value, filter) = {
        let input = op_of(module, op.operands[1])?;
        if input.name == "std.filter" {
            (input.operands[0], Some(input.operands[1]))
        } else {
            (op.operands[1], None)
        }
    };
    // Unwrap comments around the input plan if present.
    loop {
        let inner = op_of(module, project_value)?;
        if is_comment_op(&inner.name) {
            project_value = inner.operands[0];
        } else {
            break;
        }
    }
    let (expressions, project_names) = dml_project_items(module, project_value)?;
    let columns_len = attr_int(op, "columns_len").unwrap_or(project_names.len() as i64);
    let columns = (0..columns_len.max(0) as usize)
        .map(|index| {
            attr_str(op, &format!("columns.{index}"))
                .map(str::to_string)
                .or_else(|| project_names.get(index).cloned())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    let rendered_values = expressions
        .iter()
        .map(|value| render_expr(module, *value, dialect))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(predicate) = filter {
        if rendered_values.len() != columns.len() || columns.iter().any(|c| c.is_empty()) {
            return Err(
                "emit DML: filtered INSERT requires explicit non-empty column names".to_string(),
            );
        }
        let select_items = rendered_values
            .iter()
            .zip(&columns)
            .map(|(expr, column)| format!("{expr} AS {}", ident(column, dialect)))
            .collect::<Vec<_>>()
            .join(", ");
        let column_list = columns
            .iter()
            .map(|column| ident(column, dialect))
            .collect::<Vec<_>>()
            .join(", ");
        let predicate_sql = render_expr(module, predicate, dialect)?;
        return Ok(format!(
            "INSERT INTO {relation} ({column_list}) SELECT {column_list} FROM (SELECT {select_items}) AS __dendro_insert WHERE {predicate_sql}"
        ));
    }
    if !columns.is_empty() {
        let column_list = columns
            .iter()
            .map(|column| ident(column, dialect))
            .collect::<Vec<_>>()
            .join(", ");
        Ok(format!(
            "INSERT INTO {relation} ({column_list}) VALUES ({})",
            rendered_values.join(", ")
        ))
    } else {
        Ok(format!(
            "INSERT INTO {relation} VALUES ({})",
            rendered_values.join(", ")
        ))
    }
}

fn render_where_clause(
    module: &Module,
    predicate: ValueId,
    dialect: Dialect,
) -> Result<String, String> {
    if is_true_literal(module, predicate) {
        return Ok(String::new());
    }
    let sql = render_expr(module, predicate, dialect)?;
    Ok(format!(" WHERE {sql}"))
}

fn render_update(module: &Module, op: &Operation, dialect: Dialect) -> Result<String, String> {
    let table = dml_table_name(module, op.operands[0])?;
    let relation = render_relation_name(&table, dialect);
    let (expressions, names) = dml_project_items(module, op.operands[1])?;
    if expressions.is_empty() || expressions.len() != names.len() {
        return Err("emit DML: UPDATE assignments are empty or unnamed".to_string());
    }
    let mut assignments = Vec::with_capacity(expressions.len());
    for (expr, name) in expressions.iter().zip(&names) {
        if name.is_empty() {
            return Err("emit DML: UPDATE assignment missing column name".to_string());
        }
        assignments.push(format!(
            "{} = {}",
            ident(name, dialect),
            render_expr(module, *expr, dialect)?
        ));
    }
    let alias = attr_str(op, "alias")
        .map(|alias| format!(" AS {}", ident(alias, dialect)))
        .unwrap_or_default();
    let where_clause = render_where_clause(module, op.operands[2], dialect)?;
    Ok(format!(
        "UPDATE {relation}{alias} SET {}{where_clause}",
        assignments.join(", ")
    ))
}

fn render_upsert(module: &Module, op: &Operation, dialect: Dialect) -> Result<String, String> {
    let relation = attr_str(op, "table")
        .ok_or_else(|| "emit DML: std.upsert missing `table` attribute".to_string())?;
    let (project_value, filter) = {
        let input = op_of(module, op.operands[0])?;
        if input.name == "std.filter" {
            (input.operands[0], Some(input.operands[1]))
        } else {
            (op.operands[0], None)
        }
    };
    let (expressions, project_names) = dml_project_items(module, project_value)?;
    let columns_len = attr_int(op, "columns_len")
        .unwrap_or(project_names.len() as i64)
        .max(0) as usize;
    let columns = (0..columns_len)
        .map(|index| {
            attr_str(op, &format!("columns.{index}"))
                .map(str::to_string)
                .or_else(|| project_names.get(index).cloned())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    if columns.is_empty()
        || columns.iter().any(|column| column.is_empty())
        || expressions.len() != columns.len()
    {
        return Err(
            "emit DML: std.upsert requires non-empty named insert columns matching values"
                .to_string(),
        );
    }
    let rendered_values = expressions
        .iter()
        .map(|value| render_expr(module, *value, dialect))
        .collect::<Result<Vec<_>, _>>()?;
    let column_list = columns
        .iter()
        .map(|column| ident(column, dialect))
        .collect::<Vec<_>>()
        .join(", ");
    let conflict_len = attr_int(op, "conflict_len").unwrap_or(0).max(0) as usize;
    let conflict_columns = (0..conflict_len)
        .map(|index| {
            attr_str(op, &format!("conflict.{index}"))
                .filter(|column| !column.is_empty())
                .map(str::to_string)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "emit DML: std.upsert conflict columns are missing".to_string())?;
    if conflict_columns.is_empty() {
        return Err("emit DML: std.upsert requires a non-empty conflict target".to_string());
    }
    let update_len = attr_int(op, "update_columns_len").unwrap_or(0).max(0) as usize;
    let update_columns = (0..update_len)
        .map(|index| {
            attr_str(op, &format!("update_columns.{index}"))
                .filter(|column| !column.is_empty())
                .map(str::to_string)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "emit DML: std.upsert update columns are missing".to_string())?;
    if update_columns.is_empty() {
        return Err(
            "emit DML: std.upsert requires at least one non-key update column".to_string(),
        );
    }
    let mut out = if let Some(predicate) = filter {
        let select_items = rendered_values
            .iter()
            .zip(&columns)
            .map(|(expr, column)| format!("{expr} AS {}", ident(column, dialect)))
            .collect::<Vec<_>>()
            .join(", ");
        let predicate_sql = render_expr(module, predicate, dialect)?;
        format!(
            "INSERT INTO {} ({column_list}) SELECT {column_list} FROM (SELECT {select_items}) AS __dendro_insert WHERE {predicate_sql}",
            render_relation_name(relation, dialect)
        )
    } else {
        format!(
            "INSERT INTO {} ({column_list}) VALUES ({})",
            render_relation_name(relation, dialect),
            rendered_values.join(", ")
        )
    };
    match dialect {
        Dialect::Mysql => {
            let assignments = update_columns
                .iter()
                .map(|column| {
                    format!(
                        "{} = VALUES({})",
                        ident(column, dialect),
                        ident(column, dialect)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(" ON DUPLICATE KEY UPDATE ");
            out.push_str(&assignments);
        }
        _ => {
            let conflict_list = conflict_columns
                .iter()
                .map(|column| ident(column, dialect))
                .collect::<Vec<_>>()
                .join(", ");
            let excluded = match dialect {
                Dialect::Sqlite => "excluded",
                _ => "EXCLUDED",
            };
            let assignments = update_columns
                .iter()
                .map(|column| {
                    format!(
                        "{} = {excluded}.{}",
                        ident(column, dialect),
                        ident(column, dialect)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(" ON CONFLICT ({conflict_list}) DO UPDATE SET {assignments}"));
        }
    }
    Ok(out)
}

fn render_delete(module: &Module, op: &Operation, dialect: Dialect) -> Result<String, String> {
    let table = dml_table_name(module, op.operands[0])?;
    let relation = render_relation_name(&table, dialect);
    let alias = attr_str(op, "alias")
        .map(|alias| format!(" AS {}", ident(alias, dialect)))
        .unwrap_or_default();
    let where_clause = render_where_clause(module, op.operands[1], dialect)?;
    Ok(format!("DELETE FROM {relation}{alias}{where_clause}"))
}

fn render_dml(module: &Module, root: ValueId, dialect: Dialect) -> Result<String, String> {
    let op = op_of(module, root)?;
    match op.name.as_str() {
        "std.insert" => render_insert(module, op, dialect),
        "std.update" => render_update(module, op, dialect),
        "std.delete" => render_delete(module, op, dialect),
        "std.upsert" => render_upsert(module, op, dialect),
        other => Err(format!("emit DML: unsupported op `{other}`")),
    }
}

/// Emit canonical SQL for a lowered IR module in `dialect`.
pub fn emit_sql(module: &Module, root: ValueId, dialect: Dialect) -> Result<String, String> {
    // Encoding-style wrappers are transparent for canonical emission; strip
    // them via the nanopass when callers need style-free modules.
    let root = unwrap_encoding_style(module, root)?;
    if let Ok(op) = op_of(module, root) {
        if op.name == "std.syntax_node" || op.name == "std.syntax_token" {
            return render_syntax_tree(module, root, dialect);
        }
        if matches!(
            op.name.as_str(),
            "std.insert" | "std.update" | "std.delete" | "std.upsert"
        ) {
            return render_dml(module, root, dialect);
        }
        // DuckDB syntax-tree IR uses dialect nodes (`duckdb.rule`/`duckdb.token`/
        // `duckdb.option`/`duckdb.trivia`) and is rendered by a dedicated tree
        // walker that preserves token order and trivia anchors.
        if op.name.starts_with("duckdb.") {
            return render_duckdb_tree(module, root, dialect);
        }
    }
    // Whole-module verify is the caller's contract; still reject unknown values
    // eagerly via the render walk.
    render_value(module, root, dialect)
}

/// Byte-exact emission from `std.encoding_style` chunks (byte2byte strategy).
/// Falls back to canonical emission when no style wrapper is present.
pub fn emit_sql_exact(
    module: &Module,
    root: ValueId,
    dialect: Dialect,
) -> Result<String, String> {
    let op = op_of(module, root)?;
    if !is_encoding_style_op(&op.name) {
        return emit_sql(module, root, dialect);
    }
    let style_dialect = attr_str(op, "dialect").unwrap_or("");
    if !style_dialect.is_empty() && style_dialect != dialect.name() {
        return Err(format!(
            "emit exact: encoding style dialect `{style_dialect}` does not match `{}`",
            dialect.name()
        ));
    }
    let count = attr_int(op, "chunk_count")
        .ok_or_else(|| "std.encoding_style missing chunk_count".to_string())?;
    if count < 0 {
        return Err("std.encoding_style negative chunk_count".to_string());
    }
    let mut out = String::new();
    for index in 0..count as usize {
        let text = attr_str(op, &format!("chunk.{index}.text"))
            .ok_or_else(|| format!("std.encoding_style missing chunk.{index}.text"))?;
        out.push_str(text);
    }
    Ok(out)
}

fn render_duckdb_tree(module: &Module, root: ValueId, dialect: Dialect) -> Result<String, String> {
    use std::collections::BTreeMap;
    let mut trivia: BTreeMap<i64, Vec<(String, String)>> = BTreeMap::new();
    for op in &module.ops {
        if op.name != "duckdb.trivia" {
            continue;
        }
        let before = attr_int(op, "before_token")
            .ok_or_else(|| "duckdb.trivia missing before_token".to_string())?;
        let kind = attr_str(op, "kind").unwrap_or("block").to_string();
        let text = attr_str(op, "text")
            .ok_or_else(|| "duckdb.trivia missing text".to_string())?
            .to_string();
        trivia.entry(before).or_default().push((kind, text));
    }
    let mut out = String::new();
    let mut token_index = 0i64;
    render_duckdb_node(
        module,
        root,
        dialect,
        &trivia,
        &mut token_index,
        &mut out,
    )?;
    emit_duckdb_trivia(&trivia, token_index, &mut out);
    let max_anchor = trivia.keys().next_back().copied().unwrap_or(0);
    for anchor in token_index + 1..=max_anchor {
        emit_duckdb_trivia(&trivia, anchor, &mut out);
    }
    Ok(out.trim().to_string())
}

fn emit_duckdb_trivia(
    trivia: &std::collections::BTreeMap<i64, Vec<(String, String)>>,
    anchor: i64,
    out: &mut String,
) {
    if let Some(entries) = trivia.get(&anchor) {
        for (kind, text) in entries {
            if !out.is_empty() && !out.ends_with(|c: char| c.is_whitespace()) {
                out.push(' ');
            }
            out.push_str(text);
            if matches!(kind.as_str(), "line_dash" | "line_hash") {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
    }
}

fn push_duckdb_token(out: &mut String, token: &str) {
    if !out.is_empty() && !out.ends_with(|c: char| c.is_whitespace()) {
        out.push(' ');
    }
    out.push_str(token);
}

fn render_duckdb_node(
    module: &Module,
    value: ValueId,
    dialect: Dialect,
    trivia: &std::collections::BTreeMap<i64, Vec<(String, String)>>,
    token_index: &mut i64,
    out: &mut String,
) -> Result<(), String> {
    let op = op_of(module, value)?;
    match op.name.as_str() {
        "duckdb.option" => {
            let input = *op
                .operands
                .first()
                .ok_or_else(|| "duckdb.option missing input".to_string())?;
            render_duckdb_node(module, input, dialect, trivia, token_index, out)
        }
        "duckdb.rule" => {
            for child in &op.operands {
                render_duckdb_node(module, *child, dialect, trivia, token_index, out)?;
            }
            Ok(())
        }
        "duckdb.token" => {
            let text = attr_str(op, "text")
                .ok_or_else(|| "duckdb.token missing text".to_string())?;
            emit_duckdb_trivia(trivia, *token_index, out);
            push_duckdb_token(out, text);
            *token_index += 1;
            Ok(())
        }
        "duckdb.qualify" => {
            render_duckdb_node(module, op.operands[0], dialect, trivia, token_index, out)?;
            push_duckdb_token(out, "QUALIFY");
            push_duckdb_token(out, &render_expr(module, op.operands[1], dialect)?);
            Ok(())
        }
        "duckdb.try_cast" => {
            let input = render_expr(module, op.operands[0], dialect)?;
            let target = attr_str(op, "target_type")
                .ok_or_else(|| "duckdb.try_cast missing target_type".to_string())?;
            push_duckdb_token(out, &format!("TRY_CAST({input} AS {target})"));
            Ok(())
        }
        "duckdb.interval" => {
            let value = attr_str(op, "value").unwrap_or("");
            let unit = attr_str(op, "unit").unwrap_or("");
            push_duckdb_token(out, format!("INTERVAL {value} {unit}").trim_end());
            Ok(())
        }
        "duckdb.list_literal" => {
            let items: Result<Vec<_>, String> = op
                .operands
                .iter()
                .map(|value| render_expr(module, *value, dialect))
                .collect();
            push_duckdb_token(out, &format!("[{}]", items?.join(", ")));
            Ok(())
        }
        "duckdb.struct_literal" => {
            let fields = attr_str(op, "fields").unwrap_or("");
            let names: Vec<&str> = fields.split(',').filter(|s| !s.is_empty()).collect();
            let values: Result<Vec<_>, String> = op
                .operands
                .iter()
                .map(|value| render_expr(module, *value, dialect))
                .collect();
            let values = values?;
            let parts: Vec<String> = names
                .iter()
                .zip(values.iter())
                .map(|(name, value)| format!("'{}': {value}", name.replace('\'', "''")))
                .collect();
            push_duckdb_token(out, &format!("{{{}}}", parts.join(", ")));
            Ok(())
        }
        "duckdb.map_literal" => {
            let values: Result<Vec<_>, String> = op
                .operands
                .iter()
                .map(|value| render_expr(module, *value, dialect))
                .collect();
            let values = values?;
            let mut pairs = Vec::new();
            for pair in values.chunks(2) {
                if pair.len() == 2 {
                    pairs.push(format!("{}: {}", pair[0], pair[1]));
                }
            }
            push_duckdb_token(out, &format!("MAP {{{}}}", pairs.join(", ")));
            Ok(())
        }
        "duckdb.lambda" => {
            let params = attr_str(op, "params").unwrap_or("");
            let body = render_expr(module, op.operands[0], dialect)?;
            push_duckdb_token(out, &format!("({params}) -> {body}"));
            Ok(())
        }
        other => Err(format!("emit: unsupported duckdb tree op `{other}`")),
    }
}


