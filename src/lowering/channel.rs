//! Unified IR emission channels (MLIR-style): separate dialect parsers, one
//! `dendro-ir` target.
//!
//! SQL-standard constructs are emitted through the **standard channel**
//! (`std.*` ops; portability `Standard` / `Portable`).  Database-specific
//! constructs stay in the **dialect channel** (`pg.*` / `mysql.*` / `sqlite.*`
//! ops; portability `Dialect(<name>)`) and are only rewritten later by
//! legalization.  A construct is never silently mapped across channels.
//!
//! The channel vocabulary (`Dialect` / `Channel`) and its registered-op
//! validation (`check_channel` / `channel_of_op`) are **defined in `dendro-ir`**
//! (`dendro_ir::channel`, pinned rev `0166601`), not in this crate; this module
//! re-exports them and provides the lowering-side emitter that enforces the
//! channel at operation creation.  The op must be registered in the pinned
//! `dendro-ir` `ops/*.td` registry and its namespace/portability must match
//! the channel.  Source spans from the dialect AST are attached to the emitted
//! operation for diagnostics.

use std::collections::BTreeMap;

use dendro_ir::{Attr, BlockId, Module, Span, Type, ValueId};

pub use dendro_ir::channel::{channel_of_op, check_channel, Channel, Dialect};

pub type Attrs = BTreeMap<String, Attr>;

/// Classic `!plan` structural bridge type (same convention as SQLite lowering).
pub fn plan_type() -> Type {
    Type::Other("plan".to_string())
}

/// Expression result type: predicates are `!bool`, other scalar expressions
/// keep the opaque `!expr` bridge type used by the existing lowering.
pub fn expr_type(predicate: bool) -> Type {
    if predicate {
        Type::Bool
    } else {
        Type::Other("expr".to_string())
    }
}

pub fn put_len(attrs: &mut Attrs, key: &str, len: usize) {
    attrs.insert(key.to_string(), Attr::Int(len as i64));
}

pub fn put_str(attrs: &mut Attrs, key: &str, value: impl AsRef<str>) {
    attrs.insert(key.to_string(), Attr::Str(value.as_ref().to_string()));
}

pub fn put_bool(attrs: &mut Attrs, key: &str, value: bool) {
    attrs.insert(key.to_string(), Attr::Bool(value));
}

pub fn put_strings(attrs: &mut Attrs, prefix: &str, values: &[String]) {
    put_len(attrs, &format!("{prefix}_len"), values.len());
    for (index, value) in values.iter().enumerate() {
        put_str(attrs, &format!("{prefix}.{index}"), value);
    }
}

pub fn short_str(s: &str) -> String {
    s.chars().take(40).collect()
}

/// Emitter bound to one module/block of the target function.  Shared by the
/// PostgreSQL and MySQL lowerings (and usable by future dialect lowerings).
pub struct IrLowerer {
    pub module: Module,
    pub block: BlockId,
    pub dialect: Dialect,
}

impl IrLowerer {
    pub fn new(dialect: Dialect, function_name: &str) -> Self {
        let mut module = Module::new();
        let (_func, block) = module.add_function(function_name, Vec::new(), plan_type());
        Self {
            module,
            block,
            dialect,
        }
    }

    fn add(
        &mut self,
        channel: Channel,
        name: &str,
        operands: Vec<ValueId>,
        result_types: Vec<Type>,
        attrs: Attrs,
        span: Option<Span>,
    ) -> Result<Vec<ValueId>, String> {
        check_channel(channel, name)?;
        let (op_id, results) = self
            .module
            .add_op(self.block, name, operands, result_types, attrs, Vec::new());
        if let Some(span) = span {
            self.module.ops[op_id.0 as usize].span = Some(span);
        }
        Ok(results)
    }

    pub fn standard_op(
        &mut self,
        name: &str,
        operands: Vec<ValueId>,
        result_types: Vec<Type>,
        attrs: Attrs,
        span: Option<Span>,
    ) -> Result<Vec<ValueId>, String> {
        self.add(Channel::Standard, name, operands, result_types, attrs, span)
    }

    pub fn standard_plan(
        &mut self,
        name: &str,
        operands: Vec<ValueId>,
        attrs: Attrs,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut results = self.standard_op(name, operands, vec![plan_type()], attrs, span)?;
        Ok(results.remove(0))
    }

    pub fn standard_expr(
        &mut self,
        name: &str,
        operands: Vec<ValueId>,
        attrs: Attrs,
        ty: Type,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut results = self.standard_op(name, operands, vec![ty], attrs, span)?;
        Ok(results.remove(0))
    }

    pub fn dialect_op(
        &mut self,
        name: &str,
        operands: Vec<ValueId>,
        result_types: Vec<Type>,
        attrs: Attrs,
        span: Option<Span>,
    ) -> Result<Vec<ValueId>, String> {
        let dialect = self.dialect;
        self.add(Channel::Dialect(dialect), name, operands, result_types, attrs, span)
    }

    pub fn dialect_plan(
        &mut self,
        name: &str,
        operands: Vec<ValueId>,
        attrs: Attrs,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut results = self.dialect_op(name, operands, vec![plan_type()], attrs, span)?;
        Ok(results.remove(0))
    }

    pub fn literal(
        &mut self,
        kind: &str,
        value: Option<&str>,
        ty: Type,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        if kind == "bool" {
            let truthy = !matches!(
                value.unwrap_or("true").trim().to_ascii_lowercase().as_str(),
                "false" | "0"
            );
            return self.bool_const(truthy, span);
        }
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", kind);
        put_str(&mut attrs, "value", value.unwrap_or(""));
        self.standard_expr("std.literal", Vec::new(), attrs, ty, span)
    }

    pub fn bool_const(&mut self, value: bool, span: Option<Span>) -> Result<ValueId, String> {
        let mut attrs = Attrs::new();
        put_bool(&mut attrs, "value", value);
        self.standard_expr("std.bool_literal", Vec::new(), attrs, Type::Bool, span)
    }

    pub fn column(
        &mut self,
        input: ValueId,
        parts: &[String],
        predicate: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut attrs = Attrs::new();
        put_len(&mut attrs, "part_len", parts.len());
        for (index, part) in parts.iter().enumerate() {
            put_str(&mut attrs, &format!("part.{index}.value"), part);
        }
        // New std.field binds the column to its input relation and identifies
        // the column via `col_id`/`name`.  The parse-layer lowering does not
        // carry a resolved schema yet, so `col_id` is the transitional 0 and
        // the part-name attributes remain the diagnostic source of truth.
        put_str(&mut attrs, "name", parts.last().cloned().unwrap_or_default());
        attrs.insert("col_id".to_string(), Attr::Int(0));
        self.standard_expr(
            "std.field",
            vec![input],
            attrs,
            expr_type(predicate),
            span,
        )
    }

    pub fn binary(
        &mut self,
        op: &str,
        left: ValueId,
        right: ValueId,
        predicate: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let name = binary_std_op(op);
        let mut attrs = Attrs::new();
        if name != "std.concat" {
            put_str(&mut attrs, "op", op);
        }
        let ty = if matches!(name, "std.compare" | "std.logic") {
            Type::Bool
        } else {
            expr_type(predicate || is_predicate_binary(op))
        };
        self.standard_expr(name, vec![left, right], attrs, ty, span)
    }

    pub fn unary(
        &mut self,
        op: &str,
        arg: ValueId,
        ty: Type,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let upper = op.trim().to_ascii_uppercase();
        if upper == "NOT" {
            return self.not(arg, span);
        }
        if upper == "+" || upper == "-" {
            let zero = self.literal("int", Some("0"), expr_type(false), span)?;
            let mut attrs = Attrs::new();
            put_str(&mut attrs, "op", op);
            return self.standard_expr("std.arith", vec![zero, arg], attrs, ty, span);
        }
        Err(format!("unsupported unary operator `{op}` for std IR"))
    }

    pub fn not(&mut self, arg: ValueId, span: Option<Span>) -> Result<ValueId, String> {
        self.standard_expr("std.not", vec![arg], Attrs::new(), Type::Bool, span)
    }

    /// Wrap `value` with a type-preserving `std.comment` node.
    pub fn comment(
        &mut self,
        value: ValueId,
        kind: &str,
        text: &str,
        placement: &str,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let ty = self.module.value_type(value).clone();
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", kind);
        put_str(&mut attrs, "text", text);
        put_str(&mut attrs, "placement", placement);
        self.standard_expr("std.comment", vec![value], attrs, ty, span)
    }

    pub fn is_null(
        &mut self,
        arg: ValueId,
        negated: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut attrs = Attrs::new();
        put_bool(&mut attrs, "negated", negated);
        self.standard_expr("std.is_null", vec![arg], attrs, Type::Bool, span)
    }

    pub fn in_list(
        &mut self,
        expr: ValueId,
        items: Vec<ValueId>,
        negated: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        if items.is_empty() {
            return Err("unsupported SQL: empty IN () list".to_string());
        }
        let mut operands = Vec::with_capacity(items.len() + 1);
        operands.push(expr);
        operands.extend(items);
        let mut attrs = Attrs::new();
        put_bool(&mut attrs, "negated", negated);
        self.standard_expr("std.in_list", operands, attrs, Type::Bool, span)
    }

    pub fn between(
        &mut self,
        expr: ValueId,
        low: ValueId,
        high: ValueId,
        negated: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut attrs = Attrs::new();
        put_bool(&mut attrs, "negated", negated);
        self.standard_expr(
            "std.between",
            vec![expr, low, high],
            attrs,
            Type::Bool,
            span,
        )
    }

    pub fn like(
        &mut self,
        expr: ValueId,
        pattern: ValueId,
        negated: bool,
        escape: Option<&str>,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        let mut attrs = Attrs::new();
        put_bool(&mut attrs, "negated", negated);
        put_bool(&mut attrs, "any", false);
        if let Some(escape) = escape {
            put_str(&mut attrs, "escape", escape);
        }
        self.standard_expr(
            "std.like",
            vec![expr, pattern],
            attrs,
            Type::Bool,
            span,
        )
    }

    pub fn function(
        &mut self,
        name: &str,
        args: Vec<ValueId>,
        distinct: bool,
        star: bool,
        predicate: bool,
        span: Option<Span>,
    ) -> Result<ValueId, String> {
        if star && distinct {
            return Err("unsupported SQL: DISTINCT with `*` aggregate argument".to_string());
        }
        let mut attrs = Attrs::new();
        put_len(&mut attrs, "name_len", 1);
        put_str(&mut attrs, "name.0.value", name);
        put_str(&mut attrs, "name", name);
        put_str(&mut attrs, "args_style", "list");
        if distinct {
            put_str(&mut attrs, "duplicate_treatment", "distinct");
        }
        if star {
            put_len(&mut attrs, "args_len", 1);
            put_str(&mut attrs, "args.0.kind", "wildcard");
            self.standard_expr("std.function", Vec::new(), attrs, expr_type(predicate), span)
        } else {
            put_len(&mut attrs, "args_len", args.len());
            for index in 0..args.len() {
                put_str(&mut attrs, &format!("args.{index}.kind"), "expr");
            }
            self.standard_expr("std.function", args, attrs, expr_type(predicate), span)
        }
    }

    /// Emit `std.return` and verify the module before handing it to callers.
    pub fn finish(mut self, root: ValueId) -> Result<(Module, ValueId), String> {
        let _ = self.standard_op("std.return", vec![root], Vec::new(), Attrs::new(), None)?;
        if let Err(errors) = dendro_ir::verify(&self.module) {
            let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
            return Err(format!(
                "internal error: lowered SSA module does not verify: {}",
                messages.join("; ")
            ));
        }
        Ok((self.module, root))
    }
}

fn is_predicate_binary(op: &str) -> bool {
    matches!(op, "=" | "<>" | "!=" | ">" | ">=" | "<" | "<=" | "AND" | "OR")
}

/// Map a legacy SQL binary operator to the typed std IR op family.
pub fn binary_std_op(op: &str) -> &'static str {
    match op.trim().to_ascii_uppercase().as_str() {
        "AND" | "OR" => "std.logic",
        "=" | "!=" | "<>" | ">" | ">=" | "<" | "<=" => "std.compare",
        "||" => "std.concat",
        _ => "std.arith",
    }
}
