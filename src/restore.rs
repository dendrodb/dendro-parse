//! Stage-1 e2e restoration strategies (phase 1 byte2byte, phase 2 structural
//! alignment, phase 3 result-equivalence scaffold) and full-dataset lowering.
//!
//! `E2eStrategy` selects the matching contract at parse time:
//! - `Byte2Byte` (phase 1): preserve every source byte via `std.encoding_style`
//!   chunks; emit reproduces the input exactly.
//! - `Structural` (phase 2): omit style IR; emit canonical target-dialect SQL
//!   from semantic or fallback syntax IR, then reparse/re-lower and require
//!   `ir_A == ir_B` (ignoring source spans, with zero encoding-style ops).
//! - `Result` (phase 3 scaffold): style-free canonical emit; saturation
//!   rewriting / optimization with DB statistics is deferred until a
//!   statistics-import mechanism exists (egg not integrated yet).
//!
//! All parser-accepted statements receive IR: semantic lowering when available,
//! otherwise a structured fallback `std.syntax_node`/`std.syntax_token` tree.
//! Parser-rejected inputs return an explicit parse error (never silent loss).

use std::collections::BTreeMap;

use dendro_ir::channel::Dialect;
use dendro_ir::{verify, Attr, BlockId, Module, Type, ValueDef, ValueId};

use crate::dialect::duckdb::DialectProfile;
use crate::encoding::{build_fallback_syntax_tree, scan_style_chunks, SyntaxTree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E2eStrategy {
    Byte2Byte,
    Structural,
    Result,
}

impl E2eStrategy {
    pub const fn as_str(self) -> &'static str {
        match self {
            E2eStrategy::Byte2Byte => "byte2byte",
            E2eStrategy::Structural => "structural",
            E2eStrategy::Result => "result",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "byte2byte" | "byte_exact" => Some(E2eStrategy::Byte2Byte),
            "structural" | "structure" => Some(E2eStrategy::Structural),
            "result" | "semantic" => Some(E2eStrategy::Result),
            _ => None,
        }
    }
}

pub fn dialect_label(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Pg => "pg",
        Dialect::Mysql => "mysql",
        Dialect::Sqlite => "sqlite",
        Dialect::Duckdb => "duckdb",
    }
}

pub fn dialect_profile(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Pg => "pg-16",
        Dialect::Mysql => "mysql-8.0",
        Dialect::Sqlite => "sqlite-3.50",
        Dialect::Duckdb => "duckdb-2.0.1",
    }
}

/// Parsed IR result with the strategy/dialect that produced it.
#[derive(Clone)]
pub struct ParsedIr {
    pub module: Module,
    pub root: ValueId,
    pub strategy: E2eStrategy,
    pub dialect: Dialect,
}

impl ParsedIr {
    /// Byte-exact emit (requires Byte2Byte style IR when present).
    pub fn emit_exact(&self) -> Result<String, String> {
        if self.strategy == E2eStrategy::Byte2Byte {
            crate::emit_ir::emit_sql_exact(&self.module, self.root, self.dialect)
        } else {
            self.emit_canonical()
        }
    }

    /// Canonical structural emit (strips encoding style if still present).
    pub fn emit_canonical(&self) -> Result<String, String> {
        let mut module = self.module.clone();
        let mut root = self.root;
        if dendro_ir::encoding::encoding_style_op(&module, root).is_some() {
            root = dendro_ir::strip_encoding_style(&mut module, root)?;
        }
        crate::emit_ir::emit_sql(&module, root, self.dialect)
    }

    /// Remove the encoding-style IR in one nanopass step (in place).
    pub fn strip_encoding_style(&mut self) -> Result<(), String> {
        let root = dendro_ir::strip_encoding_style(&mut self.module, self.root)?;
        self.root = root;
        Ok(())
    }

    /// Emit canonical SQL for an explicit target dialect (phase-2 structural
    /// alignment may translate standard IR to another dialect).  Encoding
    /// style is removed in one nanopass step before emission.
    pub fn emit_canonical_in(&self, target: Dialect) -> Result<String, String> {
        let mut module = self.module.clone();
        let mut root = self.root;
        if dendro_ir::encoding::encoding_style_op(&module, root).is_some() {
            root = dendro_ir::strip_encoding_style(&mut module, root)?;
        }
        crate::emit_ir::emit_sql(&module, root, target)
    }
}

/// Result of phase-2 structural alignment:
/// `orig sql -> ir_A -> target sql -> ir_B`, requiring `ir_A == ir_B` ignoring
/// source spans and requiring both modules to be encoding-style-free.
#[derive(Clone)]
pub struct StructuralAlignment {
    pub source: Dialect,
    pub target: Dialect,
    pub original_sql: String,
    pub target_sql: String,
    pub ir_a: Module,
    pub ir_b: Module,
}

fn module_without_spans(module: &Module) -> Module {
    let mut copy = module.clone();
    for op in &mut copy.ops {
        op.span = None;
    }
    copy
}

impl StructuralAlignment {
    /// Structural equality plus style-free invariant.
    pub fn is_aligned(&self) -> bool {
        let style_free = !module_has_encoding_style(&self.ir_a)
            && !module_has_encoding_style(&self.ir_b);
        style_free && module_without_spans(&self.ir_a) == module_without_spans(&self.ir_b)
    }
}

/// True if any live operation is an encoding-style wrapper.
pub fn module_has_encoding_style(module: &Module) -> bool {
    module
        .ops_in_order()
        .iter()
        .any(|op| module.ops[op.0 as usize].name == dendro_ir::encoding::ENCODING_STYLE_OP)
}

fn expr_type() -> Type {
    Type::Other("expr".to_string())
}

fn parse_accepts(sql: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Pg => crate::dialect::pg::parse(sql).is_ok(),
        Dialect::Mysql => crate::dialect::my::parse(sql).is_ok(),
        Dialect::Sqlite => crate::dialect::slt::parse(sql).is_ok(),
        Dialect::Duckdb => {
            crate::dialect::duckdb::parse_tree(sql, DialectProfile::DuckDb).is_ok()
                || crate::dialect::duckdb::parse_tree(sql, DialectProfile::Sqlite).is_ok()
        }
    }
}

fn parse_error_message(dialect: Dialect, message: &str) -> String {
    let label = match dialect {
        Dialect::Pg => "PG",
        Dialect::Mysql => "MySQL",
        Dialect::Sqlite => "SQLite",
        Dialect::Duckdb => "DuckDB",
    };
    if message.starts_with("PG parse error")
        || message.starts_with("MySQL parse error")
        || message.starts_with("SQLite parse error")
        || message.starts_with("DuckDB parse error")
    {
        message.to_string()
    } else {
        format!("{label} parse error: {message}")
    }
}

fn lower_semantic(sql: &str, dialect: Dialect) -> Result<(Module, ValueId), String> {
    match dialect {
        Dialect::Pg => crate::lowering::pg::parse_pg_to_ssa(sql),
        Dialect::Mysql => crate::lowering::my::parse_my_to_ssa(sql),
        Dialect::Sqlite => crate::lowering::sqlite::parse_sqlite_to_ssa(sql),
        Dialect::Duckdb => crate::lowering::duckdb::parse_duckdb_to_ssa(sql),
    }
}

fn emit_syntax_node(
    module: &mut Module,
    block: BlockId,
    tree: &SyntaxTree,
) -> Result<ValueId, String> {
    match tree {
        SyntaxTree::Token { kind, text } => {
            let attrs = BTreeMap::from([
                ("kind".to_string(), Attr::Str((*kind).to_string())),
                ("text".to_string(), Attr::Str(text.clone())),
            ]);
            let (_, result) = module.add_op(block, "std.syntax_token", Vec::new(), vec![expr_type()], attrs, Vec::new());
            Ok(result[0])
        }
        SyntaxTree::Node { kind, children } => {
            let mut child_values = Vec::with_capacity(children.len());
            for child in children {
                child_values.push(emit_syntax_node(module, block, child)?);
            }
            let attrs = BTreeMap::from([("kind".to_string(), Attr::Str((*kind).to_string()))]);
            let (_, result) = module.add_op(block, "std.syntax_node", child_values, vec![expr_type()], attrs, Vec::new());
            Ok(result[0])
        }
    }
}

fn build_fallback_module(sql: &str, dialect: Dialect) -> Result<(Module, ValueId), String> {
    let chunks = scan_style_chunks(sql, dialect);
    let tree = build_fallback_syntax_tree(&chunks);
    let mut module = Module::new();
    let (_func, block) = module.add_function("query", Vec::new(), expr_type());
    let root = emit_syntax_node(&mut module, block, &tree)?;
    module.add_op(
        block,
        "std.return",
        vec![root],
        Vec::new(),
        BTreeMap::new(),
        Vec::new(),
    );
    verify(&module).map_err(|errors| {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        format!("internal error: fallback module does not verify: {}", messages.join("; "))
    })?;
    Ok((module, root))
}

fn wrap_encoding_style(
    mut module: Module,
    root: ValueId,
    sql: &str,
    dialect: Dialect,
    strategy: E2eStrategy,
) -> Result<(Module, ValueId), String> {
    let chunks = scan_style_chunks(sql, dialect);
    let mut attrs = BTreeMap::new();
    attrs.insert("dialect".to_string(), Attr::Str(dialect_label(dialect).to_string()));
    attrs.insert("profile".to_string(), Attr::Str(dialect_profile(dialect).to_string()));
    attrs.insert("strategy".to_string(), Attr::Str(strategy.as_str().to_string()));
    attrs.insert("chunk_count".to_string(), Attr::Int(chunks.len() as i64));
    for (index, chunk) in chunks.iter().enumerate() {
        attrs.insert(format!("chunk.{index}.kind"), Attr::Str(chunk.kind.to_string()));
        attrs.insert(format!("chunk.{index}.text"), Attr::Str(chunk.text.clone()));
    }
    let ty = module.value_type(root).clone();
    let block = match module.values.get(root.0 as usize).map(|value| value.def) {
        Some(ValueDef::Op { op, .. }) => module
            .block_of_op(op)
            .or_else(|| module.functions.first().map(|_| module.entry_block(dendro_ir::FuncId(0))))
            .ok_or_else(|| "internal error: cannot locate root block".to_string())?,
        _ => module
            .entry_block(dendro_ir::FuncId(0)),
    };
    let (op_id, results) =
        module.add_op(block, "std.encoding_style", vec![root], vec![ty], attrs, Vec::new());
    let style_value = results[0];
    // Move the wrapper before the block terminator (add_op appended it last).
    let ops = &mut module.blocks[block.0 as usize].ops;
    if ops.last() == Some(&op_id) {
        ops.pop();
        let insert_at = ops.len().saturating_sub(1);
        ops.insert(insert_at.min(ops.len()), op_id);
    }
    for (index, op) in module.ops.iter_mut().enumerate() {
        if index == op_id.0 as usize {
            continue;
        }
        for operand in &mut op.operands {
            if *operand == root {
                *operand = style_value;
            }
        }
    }
    verify(&module).map_err(|errors| {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        format!("internal error: encoded module does not verify: {}", messages.join("; "))
    })?;
    Ok((module, style_value))
}

/// Phase-2 structural alignment entry point:
/// `orig sql -> ir_A -> target sql -> ir_B; require ir_A == ir_B` (ignoring
/// spans, style-free).  Same-dialect works for the full parser-accepted dataset;
/// cross-dialect works when the source IR portably lowers/emits to the target
/// dialect (e.g. the standard `std.*` SELECT subset).  Mismatch returns an
/// explicit error with original/target SQL and a deterministic summary.
pub fn structural_align(
    sql: &str,
    source: Dialect,
    target: Dialect,
) -> Result<StructuralAlignment, String> {
    let ir_a = parse_ir(sql, source, E2eStrategy::Structural)?;
    if module_has_encoding_style(&ir_a.module) {
        return Err("structural mode produced encoding-style IR (must be style-free)".to_string());
    }
    let target_sql = ir_a.emit_canonical_in(target).map_err(|error| {
        format!(
            "phase-2 emit failed for source {:?} target {:?}: {error}",
            source, target
        )
    })?;
    let ir_b = parse_ir(&target_sql, target, E2eStrategy::Structural).map_err(|error| {
        format!(
            "phase-2 target reparse failed for source {:?} target {:?}: {error}\noriginal: {sql}\ntarget: {target_sql}",
            source, target
        )
    })?;
    if module_has_encoding_style(&ir_b.module) {
        return Err(format!(
            "phase-2 target lowering produced encoding-style IR\noriginal: {sql}\ntarget: {target_sql}"
        ));
    }
    let alignment = StructuralAlignment {
        source,
        target,
        original_sql: sql.to_string(),
        target_sql,
        ir_a: ir_a.module,
        ir_b: ir_b.module,
    };
    if !alignment.is_aligned() {
        return Err(format!(
            "phase-2 structural mismatch (ir_A != ir_B) source {:?} target {:?}\noriginal: {sql}\ntarget: {}",
            source, target, alignment.target_sql
        ));
    }
    Ok(alignment)
}

/// Parse `sql`, lower to unified IR using `strategy`, and attach encoding-style
/// IR only for `Byte2Byte`.  Parser-rejected rows return an explicit parse
/// error; parser-accepted rows unsupported by semantic lowering fall back to a
/// structured syntax tree (never silent loss).
pub fn parse_ir(sql: &str, dialect: Dialect, strategy: E2eStrategy) -> Result<ParsedIr, String> {
    let (module, root) = match lower_semantic(sql, dialect) {
        Ok(result) => result,
        Err(error) => {
            if !parse_accepts(sql, dialect) {
                return Err(parse_error_message(dialect, &error));
            }
            build_fallback_module(sql, dialect)?
        }
    };
    let (module, root) = if strategy == E2eStrategy::Byte2Byte {
        wrap_encoding_style(module, root, sql, dialect, strategy)?
    } else {
        (module, root)
    };
    Ok(ParsedIr {
        module,
        root,
        strategy,
        dialect,
    })
}
