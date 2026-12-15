# dendro-parse

Dendro grammar-owned SQL parsers——基于上游规范语法（pg | mysql | sqlite 的 .y/.l）一步到位生成 Rust 解析器（goyacc/pg_query.rs 模式）。

架构与阶段账本见 docs/（HANDOFF/PROGRESS/DEVIATIONS）；ADR 见上游 [dendro](https://github.com/coreseekdev/dendro) docs/DESIGN-catalog-statement-ir.md §8。

维护（生成物 vs 手写物、上游升级 SOP、门禁）：见 `docs/MAINTENANCE.md`。

## SQLite 直连（无 wire / 不走网关）

SQLite 方言由本库直接支持：`dendro_parse::sqlite::{parse, unparse,
parse_sqlite_to_ssa, parse_sqlite_to_ssa_with_meta}`（解析器表由上游
SQLite 3.50.4 `lemon` 生成 + Rust `lempar`/`tokenize.c` 语义移植，构建/运行期
无 C/sqlite3 依赖；不改 wire 协议、不依赖 gateway）。用法与边界见
`docs/SQLITE-DIRECT.md`，对齐快照/纳入 `spec/sqlite-alignment.allium`，
生成器评估见 `docs/ADR-sqlite-lemon-rust.md`。
