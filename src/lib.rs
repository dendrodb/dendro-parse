//! dendro-parse：grammar 自有化的三家方言解析器（DESIGN-catalog-statement-ir.md §8 ADR）。
//!
//! 机制（2026-11-26 修订定案，goyacc / libpg_query 式一步直译）：
//! `.y/.yy` 规范语法与 `.l/.c` 词法规格**直接翻译为 Rust**，不走中间通用树态：
//!
//! ```text
//! 上游 parse.y（Lemon）/ gram.y+scan.l（Bison/flex）/ sql_yacc.yy（MySQL）
//!      │  regen 工具（本 crate src/bin/regen.rs，committed）
//!      │  语法转换（Lemon→Bison 语法、%token_class 展开、条件编译求值）
//!      ▼
//! LALR(1) 表（bison 3.8.2 生成，机械提取为 Rust 纯数据，committed）
//!      ▼
//! Rust LALR 运行时（栈机器，移植 bison/lemon 驱动语义 + %fallback/%wildcard）
//!      │  按规则号常量分派（match rule_id）
//!      ▼
//! Rust 动作（上游 C 语义动作逐条直译，构造方言 AST）
//!      ▼
//! 方言 AST（镜像上游节点模型：slt=sqlite3 Expr/Select 链、pg=parsenodes.h Node、
//!          my=PT_* 形态）——lowering 到 dendro-sql 核心 IR 在 dendro-sql 侧
//! ```
//!
//! - 本 crate **不依赖** dendro-sql / dendro-core / sqlparser（依赖箭头与 sqlparser 同向）；
//! - LALR 表是**纯数据**：由 committed regen 工具生成，语法改动只需重跑 regen（命令见
//!   docs/PROGRESS.md），Rust 动作按规则号常量分派，不受表重排影响；
//! - 词法器是上游词法器的语义移植（P0 tokenize.c → Rust；P1 scan.l → Rust；P2 sql_lex.cc）；
//! - **已否决**（同 §8 否决记录风格）：中间通用语法树态（剥 C 动作出产生式树、
//!   语义事后 lowering）——改为动作直译，AST 直接镜像上游节点模型，记录见
//!   docs/PROGRESS.md「机制修订」；
//! - 铁律：解析失败必须响亮（带位置的错误），绝不静默错译；上游动作未翻译的产生式
//!   → 显式 [`error::ParseError::Unsupported`]（带产生式名），不是 crash 也不是吞掉；
//! - 上游行为与本实现的差异逐条记入 docs/DEVIATIONS.md；
//! - 版本钉死：SQLite 3.50.4、PG 16、MySQL 8.0；升级 = 独立原子提交 + 语料全绿；
//! - 状态：P0（SQLite 全链路试点）→ P1（PG）→ P2（MySQL）串行，账本 docs/PROGRESS.md。
#![allow(clippy::too_many_lines)]

pub mod error;
pub mod limits;
pub mod span;
pub mod trivia;

pub mod dialect;
pub mod lowering;
pub mod meta;
/// SQLite 方言直连接口（无 wire/不走网关；见 `docs/SQLITE-DIRECT.md`）。
pub mod sqlite;
/// SLT(Duck) / DuckDB 直连接口（无 wire/不走网关）。
pub mod duckdb;
/// Reference IR -> SQL emitter (stage-1 e2e; not a wire gateway).
pub mod emit_ir;
/// Source encoding chunks + fallback syntax tree.
pub mod encoding;
/// Stage-1 e2e strategies (byte2byte/structural/result) and parse_ir facade.
pub mod restore;
/// Statement AST shared by PG/MySQL/SQLite/DuckDB; expressions lower to dendro-ir SSA.
pub mod statement;

/// 方言 AST schema 契约版本（ARCH PA1）。
///
/// 三方 AST（slt/pg/my）整体共用一个单调递增版本号；语义见
/// `docs/ADR-ast-schema-versioning.md`（版本矩阵 + 兼容窗口 + 变更流程）。
/// 消费方（dendro-gate lowering 等）以「git rev + 本常量」双钉：rev 保证字节级
/// 复现，常量保证 schema 语义可比对。变更本常量必须同步更新 ADR 版本矩阵，
/// `tests/ast_schema_conformance.rs` 强制两者一致。
pub const AST_SCHEMA_VERSION: u32 = 1;

pub use dialect::duckdb as duckdb_dialect;
pub use dialect::pg;
pub use dialect::slt;
pub use error::ParseError;
pub use span::Span;
pub use trivia::{Comment, CommentKind};
pub use dendro_ir::channel::Dialect as IrDialect;
pub use lowering::{
    parse_odata_batch_to_ssa, parse_odata_to_ssa, parse_oql_to_ssa, parse_to_ssa,
    ODataExpandedCollection, ParsedOdata, ParsedOdataBatch, ParsedOdataBatchPart,
    ParsedOdataCount, ParsedOdataKeyset, ParsedOql, ParsedSsa, ODATA_BATCH_MAX_PARTS,
};
pub mod materialization_projection;
pub use materialization_projection::{
    render_materialization_sql, RenderedMaterialization,
};
pub mod rls_projection;
pub use rls_projection::{render_rls_deployment_sql, RlsDeploymentSql};
/// Structured Binding write-plan lowering (multi-relation / upsert / merge).
pub mod write_plan;
pub use write_plan::{
    lower_binding_write_plan, ParsedWritePlan, ParsedWritePlanStep,
};
pub use restore::{parse_ir, E2eStrategy, ParsedIr};
