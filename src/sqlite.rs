//! SQLite 方言直连支持（无 wire 形式，不走网关）。
//!
//! SQLite 没有网络协议；其解析/重建/IR 发射通过本库直接调用完成：
//! - [`parse`]：SQL 文本 → [`ast::Batch`]（上游 SQLite 3.50.4 lemma 生成表 +
//!   Rust 移植引擎/词法器；零 wire/gateway 依赖）；
//! - [`unparse`]：AST → canonical SQL（不承诺逐字节相同；再解析 AST 同构 + 不动点）；
//! - [`parse_sqlite_to_ssa`] / [`parse_sqlite_to_ssa_with_meta`]：SQL 文本 →
//!   统一 `dendro-ir` SSA Module（标准通道 `std.*`；SQLite 专有特性保留在
//!   `sqlite.*` 方言通道，设计见 `docs/ADR-unified-ir-channels.md`）。
//!
//! 这是给进程内消费方（Rust 库嵌入、应用内直接调用）的稳定入口；网关/wire
//! 路径不属于本模块，也不应把本模块封装成 wire 协议。完整边界说明见
//! `docs/SQLITE-DIRECT.md`，对齐机制见 `spec/sqlite-alignment.allium`。
//!
//! ```no_run
//! let ast = dendro_parse::sqlite::parse("SELECT 1").expect("parse");
//! let sql = dendro_parse::sqlite::unparse(&ast);
//! let (module, root) = dendro_parse::sqlite::parse_sqlite_to_ssa("SELECT 1").expect("lower");
//! dendro_ir::verify(&module).expect("valid SSA");
//! let _ = (sql, root);
//! ```

pub use crate::dialect::slt::ast;
pub use crate::dialect::slt::parse;
pub use crate::dialect::slt::unparse::unparse_batch;

use crate::dialect::slt::ast::Batch;

/// SQLite AST → canonical SQL 文本（`unparse_batch` 的直连别名）。
pub fn unparse(batch: &Batch) -> String {
    unparse_batch(batch)
}

pub use crate::lowering::sqlite::{
    parse_sqlite_to_ssa, parse_sqlite_to_ssa_with_context, parse_sqlite_to_ssa_with_meta,
};
pub use dendro_ir::observe::RewriteContext;

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::{Module, ValueId};

/// Emit canonical SQLite SQL from an IR module lowered by the SQLite facade.
pub fn emit_sql(module: &Module, root: ValueId) -> Result<String, String> {
    crate::emit_ir::emit_sql(module, root, IrDialect::Sqlite)
}
