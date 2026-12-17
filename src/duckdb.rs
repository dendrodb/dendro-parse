//! SLT(Duck) / DuckDB direct API (no wire; not a gateway dialect).
//!
//! Mirroring [`crate::sqlite`], this module is the in-process stable facade
//! for SQLite/SLT syntax plus the DuckDB superset:
//! - parse with the generated PEG parser tree API (`parse_tree` taking a
//!   [`DialectProfile`] enum: `DuckDb` or `Sqlite`), with structured comments;
//! - lower to unified `dendro-ir` SSA (`std.*` for SQLite-compatible SQL,
//!   `duckdb.*` dialect nodes for DuckDB syntax);
//! - emit canonical SQL from IR via [`crate::emit_ir`] (no raw SQL replay).
//!
//! ```no_run
//! use dendro_parse::duckdb::{emit_sql, parse_duckdb_to_ssa, DialectProfile};
//! let (module, root) = parse_duckdb_to_ssa("SELECT * EXCLUDE (a) FROM t")?;
//! dendro_ir::verify(&module).expect("valid SSA");
//! let sql = emit_sql(&module, root, DialectProfile::DuckDb).expect("emit");
//! let _ = sql;
//! # Ok::<(), String>(())
//! ```

pub use crate::dialect::duckdb::{
    is_keyword_word, parse_tree, parse_tree_with_trivia, scan_comments, DialectProfile, ParseTree,
};
pub use crate::lowering::duckdb::{
    parse_duckdb_to_ssa, parse_duckdb_to_ssa_with_context, parse_duckdb_tree_to_ssa,
};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::{Module, ValueId};

/// Emit canonical SQL from an IR module lowered by the SLT(Duck) bridge.
pub fn emit_sql(module: &Module, root: ValueId, profile: DialectProfile) -> Result<String, String> {
    let dialect = match profile {
        DialectProfile::DuckDb => IrDialect::Duckdb,
        DialectProfile::Sqlite => IrDialect::Sqlite,
    };
    crate::emit_ir::emit_sql(module, root, dialect)
}
