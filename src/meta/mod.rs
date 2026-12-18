//! 元数据供给实体（C4）：schema 来自 DB 元数据表（introspect），
//! 实体扩展来自 YAML / TOML 文件；二者经 `CompositeCatalog` 合并。
//!
//! 纯契约在 `dendro-ir::meta`；本模块提供**可复用 provider 实体**，
//! 供 SQLite 嵌入式（`dendro-parse` 直接使用）与 SQL 网关（`dendro-sql` 复用）
//! 共享，避免两处实现漂移。
//!
//! - [`file`]：YAML/TOML → `InMemoryCatalog`（`FileDoc` 为稳定配置格式）。
//! - [`composite`]：introspect 事实（base）+ 文件扩展（overlay）合并。
//! - [`introspect`]：**无 IO** 的查询构造 + 行解码 → `TableDef`（连接由调用方执行）。
//! - [`unified`]：PG / MySQL / SQLite / DuckDB 统一元数据内省（表结构、索引、
//!   约束、触发器、统计）→ `dendro_ir::meta::MetadataSnapshot`。
//! - 可观测数据契约 `dendro_ir::observe`（`ObservabilityProvider` / `RewriteContext`）
//!   供改写与自适应优化读取运行时观测；本模块做统一再导出。

pub mod composite;
pub mod coverage;
#[cfg(feature = "meta-file")]
pub mod file;
pub mod introspect;
pub mod unified;

pub use composite::CompositeCatalog;
#[cfg(feature = "meta-file")]
pub use file::{load_path, load_str, FileFormat};
pub use introspect::{
    sqlite_index_info_sql, sqlite_index_list_sql, sqlite_table_info_sql, table_from_introspection,
    IntrospectColumn, IntrospectDialect, IntrospectIndex,
};
pub use coverage::{
    collect_observability, decode_observability, decode_supplemental, observability_queries,
    supplemental_queries,
};
pub use unified::{
    decode_snapshot, introspection_queries, introspect, IntrospectRequest, MetadataExecutor,
    MetadataQuery, MetadataQueryKind, MetadataResultSet,
};
pub use dendro_ir::feedback::{FeedbackKey, FeedbackObservation, StatsFreshness};
pub use dendro_ir::observe::{
    ExecutionProfile,
    IndexObservation,
    InMemoryObservability,
    ObservabilityCapabilities,
    ObservabilityProvider,
    OperatorStats,
    QueryObservation,
    RelationObservation,
};
pub use dendro_aef::RewriteContext;
