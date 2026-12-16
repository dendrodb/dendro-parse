# dendro-parse

Dendro grammar-owned SQL parsers——基于上游规范语法（pg | mysql | sqlite 的 .y/.l）一步到位生成 Rust 解析器（goyacc/pg_query.rs 模式）。

架构与阶段账本见 docs/（HANDOFF/PROGRESS/DEVIATIONS）；ADR 见上游 [dendro](https://github.com/coreseekdev/dendro) docs/DESIGN-catalog-statement-ir.md §8。

维护（生成物 vs 手写物、上游升级 SOP、门禁）：见 `docs/MAINTENANCE.md`。

## DuckDB / SLT(Duck) 桥接

`dialect::duckdb` + `lowering::duckdb` 通过 dendro-peg 生成 PEG parser 暴露的
`parse_sql_tree` API（不改 vendor grammar）把 DuckDB 语法降为 `dendro-ir`：
SQLite 兼容 SQL 仍走语义 `std.*`，DuckDB 专有语法走 `duckdb.*` 方言 IR
（`rule`/`token`/`option`/`trivia`，无 raw SQL 回放）；注释/`/*+` 提示由
trivia scanner 结构化保留。入口 `dendro_parse::lowering::duckdb::parse_duckdb_to_ssa`。
详见 `TODO.md` PP18 与 `docs/ADR-unified-ir-channels.md` §5。

## 统一 IR 与 Phase-1 e2e

三方解析保持分离（`dialect::{pg,my,slt}`），统一降到 `dendro-ir` SSA：
标准构件走 `std.*`，方言构件走 `<dialect>.*`（通道词汇定义在 dendro-ir）。
`parse_with_trivia` 捕获注释/`/*+ */` 提示并结构化编码为 `std.comment` /
`mysql.optimizer_hint`（不存原始 SQL 回放）；未覆盖构造带 span 显式
`Unsupported`。详见 `docs/ADR-unified-ir-channels.md` §4、`TODO.md` PP17。

## SQLite 直连（无 wire / 不走网关）

SQLite 方言由本库直接支持：`dendro_parse::sqlite::{parse, unparse,
parse_sqlite_to_ssa, parse_sqlite_to_ssa_with_meta}`（解析器表由上游
SQLite 3.50.4 `lemon` 生成 + Rust `lempar`/`tokenize.c` 语义移植，构建/运行期
无 C/sqlite3 依赖；不改 wire 协议、不依赖 gateway）。用法与边界见
`docs/SQLITE-DIRECT.md`，对齐快照/纳入 `spec/sqlite-alignment.allium`，
生成器评估见 `docs/ADR-sqlite-lemon-rust.md`。
