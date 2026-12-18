//! Dialect AST → `dendro-ir` SSA lowering (C2=B: 中立方言 IR).
//!
//! 本模块把 grammar-owned 方言 AST 直接降级到 `dendro-ir`（不经过 sqlparser，
//! 也不依赖 dendro-sql）。方言解析保持分开（`dialect::{pg,my,slt}`），发射统一：
//!
//! - **标准通道**：SQL 标准构件 → `std.*` Op（portability `Standard`/`Portable`）；
//! - **方言通道**：数据库特有构件 → `<dialect>.*` Op（`pg.*` / `mysql.*` /
//!   `sqlite.*`，portability `Dialect(<dialect>)`），留给 legalization 处理；
//! - 通道校验与注册表检查集中在 [`channel`]（MLIR 风格命名空间纪律），
//!   设计记录见 `docs/ADR-unified-ir-channels.md`。
//!
//! 纪律：方言专有信息不丢；不支持形态显式 `Unsupported`（带 source position），
//! **绝不静默错译**。

use dendro_ir::channel::Dialect;
use dendro_ir::observe::RewriteContext;
use dendro_ir::{Module, ValueId};

pub mod channel;
pub mod trivia;
pub mod duckdb;
pub mod my;
pub mod odata;
mod governance;
pub mod odata_batch;
pub mod oql;
pub mod pg;
pub mod semantic;
pub mod sqlite;

pub use duckdb::{parse_duckdb_to_ssa, parse_duckdb_tree_to_ssa};
pub use my::parse_my_to_ssa;
pub use pg::parse_pg_to_ssa;
pub use odata::{
    parse_odata_to_ssa, ODataExpandedCollection, ParsedOdata, ParsedOdataCount,
    ParsedOdataKeyset,
};
pub use odata_batch::{
    parse_odata_batch_to_ssa, ParsedOdataBatch, ParsedOdataBatchPart, ODATA_BATCH_MAX_PARTS,
};
pub use oql::{parse_oql_to_ssa, ParsedOql};
pub use sqlite::parse_sqlite_to_ssa;


/// Result of dialect-neutral SQL lowering.
///
/// `input_dialect` selects the grammar/lowering frontend; `output_dialect`
/// selects the backend database dialect used for semantic binding lookup and
/// `emit_sql` canonical output.
#[derive(Clone, Debug)]
pub struct ParsedSsa {
    pub module: Module,
    pub root: ValueId,
    pub input_dialect: Dialect,
    pub output_dialect: Dialect,
}

impl ParsedSsa {
    /// Emit canonical SQL for the configured output dialect.
    pub fn emit_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql(&self.module, self.root, self.output_dialect)
    }

    /// Byte-exact emit when encoding-style IR is present (falls back to
    /// canonical output otherwise).
    pub fn emit_exact_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql_exact(&self.module, self.root, self.output_dialect)
    }
}

/// Dialect-neutral SQL frontend entry.
///
/// Parameters are only the input SQL dialect and the backend/output database
/// dialect; optional [`RewriteContext`] carries physical metadata,
/// observability and an independent semantic provider.  Physical table
/// resolution always precedes semantic entity/view resolution.
pub fn parse_to_ssa(
    sql: &str,
    input_dialect: Dialect,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedSsa, String> {
    let (module, root) = match input_dialect {
        Dialect::Pg => pg::lower_pg(sql, context.copied(), output_dialect)?,
        Dialect::Mysql => my::lower_my(sql, context.copied(), output_dialect)?,
        Dialect::Sqlite => match context {
            Some(context) => sqlite::lower_sqlite_with_context(sql, context, output_dialect)?,
            None => sqlite::lower_sqlite(sql, None, output_dialect)?,
        },
        Dialect::Duckdb => duckdb::parse_duckdb_inner(sql, context, output_dialect)?,
    };
    Ok(ParsedSsa {
        module,
        root,
        input_dialect,
        output_dialect,
    })
}
