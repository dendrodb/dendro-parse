# SQL e2e 还原：Phase 1 byte2byte / Phase 2 structural alignment（Phase 3 暂缓）

本文件记录 dendro-parse 直连库的阶段一 e2e 还原契约、编码风格 IR、nanopass
移除步骤与全量语料结果。所有解析、lowering、IR→SQL 参考 emit 与语料门禁都在
`dendro-parse` 内；`dendro-gate` 仅处理有 wire 协议的 PG/MySQL。

## 1. 还原策略 enum（解析入口选择）

`parse_ir(sql, dialect, strategy)`（`dendro_parse::restore`）在解析时通过
`E2eStrategy` 选择匹配口径：

- **`Byte2Byte`**（当前阶段主口径）：lowering 在语义/结构 IR root 外附加
  `std.encoding_style`，以结构化 chunk 保存全部源字节；`emit_exact` 逐字节
  还原原文。语义 IR（`std.*`/方言 op）与 fallback 结构树仍然存在并校验。
- **`Structural`（Phase 2 当前阶段）**：不附加 encoding-style IR；从语义 IR
  （或 fallback 结构树）发射 canonical target SQL，重解析并重降要求
  `ir_A == ir_B`（忽略 span，且两侧都必须 style-free）。
- **`Result`（Phase 3，暂缓）**：结果等价（饱和改写/优化）scaffold；同样不附加
  style IR、canonical emit。egg 集成暂缓：当前缺少数据库统计信息的引入/版本
  机制（IR/catalog 有 `TableStats`/`stats_version` 类型，但还没有从目标数据库
  拉取并注入 parse/IR 重写流程的通道）；因此不引入 egg 依赖，Phase 3 保持
  style-free canonical 占位。

## 2. 编码风格 IR（`std.encoding_style`）与单步移除

定义在 `dendro-ir`：

- `std.encoding_style`：类型保持 wrapper，属性 `dialect`/`profile`/`strategy`/
  `chunk_count` + `chunk.<i>.kind` / `chunk.<i>.text`。chunk kinds：
  `space | line_comment | block_comment | hint_comment | word | number | string |
  quoted | operator | punct | other`；所有 chunk 文本顺序拼接即原始 SQL 字节。
  禁止 `raw_sql` 整串属性（verifier 拒绝）。
- `std.syntax_node` / `std.syntax_token`：语义 lowering 尚未覆盖的
  parser-accepted 语句的 fallback 结构化语法树（括号/花括号/方括号嵌套 +
  词素 token + comment token）；同样不含 raw SQL。
- `dendro_ir::encoding::strip_encoding_style(module, root)`：单步 nanopass，
  重定向消费者、删除 wrapper、`Module::compact_live` 压缩 arena 并 verify；
  删除后模块不再含任何 `std.encoding_style` op/value。
- 全量 verify：类型保持、chunk 枚举/文本、strategy 枚举、`raw_sql` 拒绝。

## 3. Phase 2：结构对齐（structural alignment）

Phase 2 的统一口径是：

```text
orig sql -> ir_A -> target sql -> ir_B   // ir_A == ir_B（忽略 span、style-free）
```

- API：`dendro_parse::restore::structural_align(sql, source, target)`；
  `StructuralAlignment { source, target, original_sql, target_sql, ir_a, ir_b }`，
  `is_aligned()` 要求 `module_without_spans(ir_a) == module_without_spans(ir_b)`
  且两侧均不含 `std.encoding_style`。
- `target == source`：全量 9 份语料（14,631 行）结构化复跑
  `explicit_unsupported=0`、`silent_loss=0`、`emitted=supported`；报告提交在
  `reports/e2e/structural/*.json`（`strategy=structural`），由
  `tests/e2e_reports.rs` 校验。
- 跨目标方言：`structural_align` 支持同结构标准子集在
  PG/MySQL/SQLite/DuckDB 任意 source/target 对之间对齐
  （`tests/structural_alignment.rs` 覆盖标准 SELECT 形状）；方言特有构造若
  无法在目标方言结构还原会显式返回 mismatch 错误，不静默。
- 反作弊/风格移除：structural 模式不附加 `std.encoding_style`；canonical
  target SQL 由 IR 语义/fallback 结构树 + 方言规则生成，不含 raw SQL 回放
  （`target_sql != original sql` 对非规范输入成立）。
- Phase 3（结果等价/egg）暂缓：缺少数据库统计信息引入机制；`egg` 尚未接入，
  `Result` 仅保留 style-free canonical scaffold。

## 4. 全量语料 e2e 结果（Phase 1 byte2byte，`reports/e2e/`）

`scripts/e2e_corpora.sh byte2byte` 逐行运行
`parse_ir → emit_exact → parse_ir`，要求：

1. `parsed.explicit_unsupported == 0`（parser-accepted 行全部支持）；
2. `emitted == original`（byte2byte 精确字节）；
3. 重解析重降后 IR（忽略 span）逐项相等；
4. parser 拒绝的欺诈/非法行显式归类 `parse_error`（无 silent loss）。

| 报告 | dialect | total | supported | emitted | explicit_unsupported | parse_error | silent_loss |
|---|---|---:|---:|---:|---:|---:|---:|
| pg_oracle | pg | 1785 | 1756 | 1756 | 0 | 29 | 0 |
| pg_regress_sample | pg | 2516 | 2461 | 2461 | 0 | 55 | 0 |
| my_oracle | mysql | 667 | 632 | 632 | 0 | 35 | 0 |
| my_regress_sample | mysql | 4557 | 4520 | 4520 | 0 | 37 | 0 |
| sqlite_oracle | sqlite | 2234 | 2230 | 2230 | 0 | 4 | 0 |
| sqlite_regress_sample | sqlite | 2397 | 2394 | 2394 | 0 | 3 | 0 |
| slt_oracle | duckdb | 274 | 227 | 227 | 0 | 47 | 0 |
| slt_duck_duckdb_smoke | duckdb | 156 | 156 | 156 | 0 | 0 | 0 |
| slt_duck_sqlite_superset_smoke | duckdb | 45 | 45 | 45 | 0 | 0 | 0 |

`tests/e2e_reports.rs` 在 cargo test 中强制上述不变量（含 strategy=byte2byte、
explicit_unsupported=0、total=supported+parse_error、emitted=supported）。
`Structural` 与 `Result` 策略在同一 9 份语料上复跑亦为
`explicit_unsupported=0`、`silent_loss=0`（parser-accepted 行全部 canonical
重解析 IR 等价）；`Result` 当前为 style-free canonical scaffold，后续接饱和
改写/优化后验证结果等价。

### 残留 parse_error（均显式、非静默丢失）

- PG/MySQL/SQLite 语料中的 oracle syntax-error 行 / 解析器冻结拒绝面；
- SLT(Duck) 47 条：约 11 条为 committed 快照源超长截断的 INSERT/CREATE，
  其余为 `BRANCH`/`DECLARE/CLOSE`/`GRANT/REVOKE`/`FOR SYSTEM_TIME`/
  `WITH MATERIALIZED` 等不在 vendored DuckDB v2.0.1/SQLite 语法内的
  dendro 扩展管理语法。

## 5. 目标方言 oracle 语义验证

`scripts/oracle_semantics.py` 用真实目标 CLI 对比原始 SQL 与 IR-emitted SQL
（setup + query 的 stdout/退出码）：

| 目标 | 语料 | 结果 |
|---|---|---:|
| DuckDB v2.0.1 | `tests/oracle/duckdb_semantics.json` | **16 / 16 passed** |
| SQLite 3.50.4 | `tests/oracle/sqlite_semantics.json` | **5 / 5 passed** |

报告：`reports/oracle/{duckdb,sqlite}_semantics.json`，由
`tests/oracle_reports.rs` 锁定零失败。

## 6. 复验命令

```sh
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test --offline --no-fail-fast'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 ./scripts/e2e_corpora.sh byte2byte reports/e2e'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 ./scripts/e2e_corpora.sh structural reports/e2e/structural'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 python3 -I scripts/oracle_semantics.py --dialect duckdb'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 python3 -I scripts/oracle_semantics.py --dialect sqlite'
allium check spec/parse-e2e.allium && allium analyse spec/parse-e2e.allium
```
