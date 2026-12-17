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

pub mod channel;
pub mod trivia;
pub mod duckdb;
pub mod my;
pub mod pg;
pub mod semantic;
pub mod sqlite;

pub use duckdb::{
    parse_duckdb_to_ssa, parse_duckdb_to_ssa_with_context, parse_duckdb_tree_to_ssa,
};
pub use my::{parse_my_to_ssa, parse_my_to_ssa_with_context};
pub use pg::{parse_pg_to_ssa, parse_pg_to_ssa_with_context};
pub use sqlite::{parse_sqlite_to_ssa, parse_sqlite_to_ssa_with_context};
