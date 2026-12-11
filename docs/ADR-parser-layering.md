# ADR: 解析分层、bison Rust 生成与 sqlite 库边界

- 状态：已接受（2026-12-11）
- 关联：dendro-parse、dendro-gate、dendro-ir `spec/sql-frontend.allium`
- 参考实现：`~/src.db/bison`（`dendrodb/bison` fork，分支 `feat/lalr1-rust`）、
  `~/src.db/readonly.refer/sqlite`、`~/src.db/readonly.refer/turso`、
  `~/src.db/ref-projects/sqlparser-rs`（仅 oracle）

## 1. 解析器实现方式（强制）

- 生产解析器必须由 **yacc/bison 语法重新生成**，不接受手写递归下降作为主实现。
- 使用 `dendrodb/bison` 的 `feat/lalr1-rust`：`-L rust` 输出 Rust skeleton，
  以 `yacc.c` 为蓝本 1:1 移植，九表/动作/错误恢复与 C 版逐值对拍。
- 每个方言增加一层薄适配：
  - `%define api.value.type {AstValue}` + `%code top` 手写 Rust 镜像类型；
  - lexer 实现 `YyLexer` trait；
  - 保持 `$1/$$/$@` 动作语法，避免改写上游语义。
- 验证：表一致性 + C/Rust 双跑 stdout 对拍 + 上游 golden 语料。
  PG `gram.y` 适配版已对拍 6223 状态。
- 当前状态（2026-12-12）：管线已落地——`gram_adapt.y` → `parser_gen.rs`（PG 51,935 行），
  lexer smoke 全绿；剩余工作是 C 动作按规则族直译（`core_YYSType` 补字段）。

## 2. 解析分层（Level 1 → 3）

| Level | 目标 | 判据 |
|---|---|---|
| **L1** | SQL → IR → SQL，还原 SQL 与输入 canonical 一致 | 归一化空白/注释后完全一致；未改写语句可回放原文 |
| **L2** | 语义保持的优化/重写 | 结果集与副作用等价；有 oracle 对拍 |
| **L3** | 功能等价（跨方言转写） | 目标方言可执行且结果等价；loss 显式 |

L1 的验收口径是 **canonical 一致**：比较前归一化空白/注释。未改写语句可选择直接回放
原文（体验更好），但验收不要求字节级一致。L2 之后允许语义保持的规范化/优化。

## 3. sqlite 库边界

- `sqlite/`（含 C SQLite 与 Rust 重写/Turso 系）作为**解析相关库**存在，
  可用于语法参考、AST/golden oracle 与嵌入式解析；
- 它**不属于 dendro-gate 的 wire protocol**，也不作为网关运行时依赖；
- 与 dendro-gate 的交互仅限“解析产物/测试 oracle”边界，避免把嵌入式引擎耦合进网关。

## 4. 后果

- dendro-parse 提供稳定 AST/span 接口；dendro-gate 负责 L1 回放与后续重写；
- bison fork 固定在 `dendrodb/bison`，升级上游时先合 master 再重放 Rust skeleton 补丁；
- 上游语法升级、Rust skeleton 变更都必须跑表一致性与双跑对拍。
