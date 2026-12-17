# ADR: 独立方言解析 → 统一 IR 发射（MLIR 风格标准/方言双通道）

- 状态：已接受（2026-12-15）
- 关联：dendro-parse、dendro-ir `docs/DESIGN-ir-v2-ssa.md`、`ops/*.td`、
  `docs/ADR-parser-layering.md`；dendro-gate `TODO SQ7`（消费侧）
- 驱动：用户明确要求——MySQL 方言与 PG 方言的解析必须分开，但统一 emit IR，
  类似 MLIR 的设计思路：SQL 标准的走标准通道，具体数据库系统特有的走方言通道。

## 1. 决策

1. **解析层按方言分开，不做语法/AST 合并。**
   - `src/dialect/pg`（PG 16 gram.y 适配 + 动作直译，AST 镜像 parsenodes）、
     `src/dialect/my`（TiDB parser.y 适配 + 动作直译，AST 镜像 `PT_*`/TiDB
     `ast` 节点）、`src/dialect/slt`（SQLite lemon 移植）各自拥有词法、
     语法、动作与方言 AST。
   - 跨方言的“解析统一”发生在 AST **之后**的 IR 发射层，不通过改写/翻译
     另一方言的 grammar 或 AST 来实现。

2. **统一目标 IR：`dendro-ir` SSA Module。**
   - 三个方言的 lowering 入口（`lowering::sqlite::parse_sqlite_to_ssa`、
     `lowering::pg::parse_pg_to_ssa`、`lowering::my::parse_my_to_ssa`）都返回
     同一 `(Module, ValueId)` 形状：单函数 `@query`，`!plan` 根，`std.return`
     终结，入口返回前跑 `dendro_ir::verify`。
   - 共享发射器 `lowering::channel::IrLowerer` 统一构造 Op/结果类型/属性/
     source span；方言 lowering 只负责各自 AST 遍历与方言分支判定。

3. **双通道按构件（Op 级）划分，不按整条语句划分。**
   - **标准通道（`Channel::Standard`）**：SQL 标准构件 → `std.*` Op
     （`portability = Standard | Portable`，定义在 dendro-ir `ops/*.td`）。
     相同语义的标准 SQL 在 pg/my/slt 必须发射**结构一致的 `std.*` 序列与属性**
     （忽略诊断用 source span）；`origin`/span 仅作为来源证据保留，不改变语义。
   - **方言通道（`Channel::Dialect(dialect)`）**：数据库特有构件 →
     `<dialect>.*` Op（`pg.*` / `mysql.*` / `sqlite.*`，
     `portability = Dialect(<dialect>)`）。方言 Op 在 IR 中**原样保留**到
     legalization 阶段，绝不在 lowering 时静默改写成 `std.*` 或另一方言 Op。
   - 判定表（与 `DESIGN-ir-v2-ssa.md` §5 一致）：`SELECT/FROM/WHERE/
     GROUP BY/HAVING/ORDER BY/LIMIT`、`INNER/LEFT JOIN`、`CASE`、`CAST`、
     `IN/BETWEEN/LIKE`、窗口函数等属标准通道；`DISTINCT ON`/`RETURNING`
     （PG）、`ON DUPLICATE KEY UPDATE`/索引/优化器 hint（MySQL）、
     `INDEXED BY`/`ON CONFLICT`（SQLite）属方言通道。

4. **发射期强制命名空间纪律（IR 级定义在 dendro-ir）。**
   - 通道词汇与校验定义在 **dendro-ir**（`src/channel.rs`，pin rev
     `0166601`（含 `feat/ir-channels` 合并））：`Dialect` / `Channel` / `channel_of_op` / `check_channel`；
     `check_channel` 校验目标 Op 在 `dendro-ir` 注册表（`ops/*.td` /
     `ops_gen.rs`）中存在，且命名空间/portability 与通道匹配：标准通道拒收
     `pg.*`/`mysql.*`/`sqlite.*` 及 `Dialect` 类 Op；方言通道拒收其他
     方言/`std.*` 及 portability 不匹配的 Op。
   - dendro-parse 只 **re-export** 这些定义并消费（`lowering::channel`），
     不自行定义 IR 词汇；以后需要的任何补充 IR Op/属性/类型定义一律先落
     dendro-ir（`ops/*.td` + regen + 能力表）再升 pin，不在 parse 里私自
     发明 Op 名/属性 schema。
   - 未注册 Op 直接报错（提示先在 dendro-ir 注册），避免字符串属性打补丁
     造成方言 Op 膨胀。
   - 发射失败/未支持形态显式返回错误（带 AST 源位置），绝不静默丢弃或
     错译；源位置写入 `Operation.span`。

5. **边界：parse 管 SQL 解析与 IR 发射，gate 管 wire 与下游。**
   - 本仓不引入 wire 协议/会话概念；dendro-gate 消费统一 IR，负责
     legalization/target emit（SQ7 WS1）；`dendro-ir` 保持不依赖 parse/gate。
   - 既有 SQLite lowering 继续满足标准通道约定（仅 `std.*`），不被本 ADR
     破坏；PG/MySQL lowering 随本 ADR 接入共享通道发射器。

## 2. 初始落地范围（2026-12-15）

- dendro-ir 新增 `src/channel.rs`（含于 rev `0166601` / 原 `ca5d3bc`）：`Dialect`/`Channel`/
  `channel_of_op`/`check_channel`（IR 级通道词汇 + 注册表/portability 校验，
  `tests/channel.rs` 4 用例）；dendro-parse 升级 pin 并 re-export。
- 新增 `lowering::channel`：消费 dendro-ir 通道定义，提供 `IrLowerer`
  （标准/方言 Op 发射、source span 附着、verify 收口）与共享属性/类型助手。
- 新增 `lowering::pg::parse_pg_to_ssa`：核心标准 `SELECT` 子集（字面量/列引用/
  算术/比较/AND-OR-NOT/IS [NOT] NULL/IN/BETWEEN/LIKE/标量函数、投影与别名/
  `*`、FROM 基表与 INNER/LEFT JOIN、WHERE、ORDER BY、LIMIT/OFFSET、DISTINCT）
  走标准通道；`SELECT DISTINCT ON (...)` 走方言通道 `pg.distinct_on`。
- 新增 `lowering::my::parse_my_to_ssa`：同一核心标准 `SELECT` 子集走标准
  通道；`INSERT ... ON DUPLICATE KEY UPDATE` 走方言通道
  `mysql.on_duplicate_key_update`（保留目标表/列、源行值与赋值表达式）。
- `tests/unified_ir_channels.rs` 验证：同标准 SQL 在 pg/my/slt 的 IR 结构
  逐项一致、方言构件落对应 `pg.*`/`mysql.*` Op 且不出现 `std.*` 替身、
  跨通道/未注册 Op 被发射器拒绝、未支持形态带位置报错。
- 范围外（显式 `Unsupported`，后续按需扩面）：GROUP BY/聚合/窗口/子查询/
  CTE/集合运算/DML（除 MySQL 上述形态）/DDL/CASE/CAST/类型化字面量等；
  每扩一族的流程是先在 `dendro-ir` 注册 Op，再在对应方言 lowering 走匹配通道。

## 3. 后果

- 解析语法与 AST 继续严格按方言演进（PG16/MySQL/TiDB 校准），互不污染；
  上游语法差异不会泄漏到统一 IR 的 `std.*` 层。
- IR 消费方（gate/legalizer/执行器）看到统一 `std.*` 标准面 + 显式方言 Op
  信封；方言特有语义不会被藏进 `std.*` 的属性或文本中。
- 新增方言特性有明确成本：标准构件进 `std`（需注册/验证），方言构件进
  对应 `<dialect>.*` Op；禁止绕过通道检查直接拼 Op 名。

## 3. lowering 迁移到 dendro-ir 关系算子模型（2026-12-16）

`dendro-ir` main 已切换为 tblgen-only 关系算子模型（移除了 `std.column` /
`std.binary` / `std.unary` / `std.const`，`std.cte` 改为 region 形态，布尔常量
为 `std.bool_literal`）。`dendro-parse` 将 pin 升到合并 `feat/ir-channels` 后的
`0166601`，并把全部 lowering 迁移到新 schema：

- 列引用改为 `std.field`，绑定当前 relation 输入（`input` 线程化贯穿
  SQLite/PG/MySQL lowering；`col_id` 暂为过渡 0，schema 解析留待 binder）。
- 二元运算按结果类型拆分为 `std.arith` / `std.compare` / `std.logic` /
  `std.concat`；`NOT` → `std.not`；一元 `+/-` 为保留精确语义使用
  `std.neg`/`std.pos`（已注册进 dendro-ir）；布尔常量 → `std.bool_literal`。
- `std.cte` 改 region 形态（CTE body 在独立 block 内 lowering 并以
  `std.return` 收口）；`std.setop` 属性用 `kind`；`std.cast` 同时写
  `target_type`（新 schema）与 `data_type`（执行 lowering 兼容别名）；
  `std.function` 写 `name`；`std.aggregate` 写 `aggs`（`func:arg`）并保留
  diagnostic 属性；`std.sort` 写 `asc`；字面量 kind 对齐
  `int/float/text/...`。
- `TableDef.constraints` 初始化补默认值（`src/meta/{file,introspect,composite}.rs`）。
- 验证：全量 `cargo test --offline --no-fail-fast` 95 个测试目标全绿
  （936 passed / 0 failed / 17 ignored），`tests/unified_ir_channels.rs`
  三方言标准 IR 逐项相等，`tests/sqlite_lowering.rs` 覆盖 `std.field`/
  `std.cte` region/`std.setop.kind`/`std.cast.target_type`。

## 4. Trivia / 提示编码与 Phase-1 e2e 重构（2026-12-17）

- 解析侧车：`dendro_parse::Comment` / `CommentKind`（`line_dash`/`line_hash`/
  `block`/`hint_block`）；`pg::bison_glue::parse_with_trivia`、
  `my::bison_glue::parse_with_trivia`、`slt::parse_with_trivia` 返回
  `(AST, Vec<Comment>)`，既有 `parse()` 不带 trivia 且 AST 形状不变。
- 结构化 IR：leading/trailing 注释与内部注释均由
  `lowering::trivia::attach_comments` 包装：
  * 标准通道：`std.comment { kind, text, placement }` 类型保持包装，verifier
    校验 kind/text/placement 与输入输出类型一致；
  * MySQL 方言通道：`/*+ ... */` 包装为 `mysql.optimizer_hint`，不与
    `std.comment` 混用；发射端按方言规则恢复提示文本。
  * 内部锚点规则：最小有效 start（自身及操作数 span 最小值）大于注释 start
    的 op，并列取最大 OpId（最外层）；无后续 op 则归 trailing root。该确定性
    规则保证 emit→reparse 后同一注释落在同一结构位置。
- 发射：`dendro-gate` 的 `emit_ir.rs` 仅从 IR 的 op/attr/dialect 规则生成 SQL；
  注释文本作为 trivia 载荷输出（行注释补换行），不存原始 SQL 字符串。
- 失败关闭：未登记/不支持构造返回带 span 的 `Unsupported`/0A000；
  语料分类 `silent_loss` 必须为 0，支持集经 SQL→IR₁→SQL′→IR₂ 忽略 span 相等。
- 验证：`tests/parse_trivia.rs`、`tests/ir_e2e_reconstruct.rs`（gate）、
  `tests/pipeline.rs`（same-dialect comments/hints）、gate 语料报告
  `reports/e2e/*.json`（9 份，全 0 silent loss）。

## 5. DuckDB 方言通道与 SLT(Duck) parse-tree bridge（2026-12-17）

- `dendro-ir` `@684b653` 注册 `ops/duckdb.td`（`duckdb.rule`/`token`/`trivia`/
  `qualify`/`pivot`/`unpivot`/`star`/`option`/`try_cast`/`interval`/
  `list_literal`/`struct_literal`/`map_literal`/`lambda`）并把 `duckdb` 加入
  `Dialect` / 能力表 `duckdb-2.0.1`（native）。
- `dendro-peg@27dbd1b` 生成解析器新增 `parse_sql_tree`/`parse_sql_tree_sqlite`，
  返回 normalized SQL + tokens + PEG nodes/root；不修改 vendor grammar 或
  accept/reject 行为。
- `dendro-parse`：`dialect::duckdb`（双 profile parse + trivia scanner）与
  `lowering::duckdb::parse_duckdb_to_ssa`：
  1. 先尝试 SQLite 语义 lowering（标准 SQL 保持 `std.*`）；
  2. DuckDB 语法走 parse tree → `duckdb.rule`（grammar rule）/`duckdb.token`
     （kind+text 词素）/`duckdb.option`（feature 标记）/`duckdb.trivia`
     （kind+text+before_token 锚点）的 dialect channel IR；
  3. 再回退 SQLite-superset profile parse tree（SQLite 专有语法）；
  4. 全部失败返回带 offset 的显式 parse error。
- 反作弊：IR 仅含 rule 名、token 词素与结构化节点/属性，不存 raw SQL 字符串；
  gate `emit_ir.rs` 通过遍历树节点与 token 顺序、按 trivia anchor 还原 SQL。
- 验证：parse `tests/duckdb_lowering.rs` + smoke 156/156；gate e2e 报告
  DuckDB smoke 156/156 / SQLite-superset smoke 45/45 / slt_oracle 227/274
  supported（47 parse_error 归类），全 0 silent_loss；真实 CLI oracle 语义
  对比 DuckDB 16/16 + SQLite 5/5。

## 6. 全量 e2e 还原、style IR 与 gate 边界（2026-12-17）

- **边界**：解析/lowering/IR→SQL 参考 emit/全量 e2e/oracle 全部在 dendro-parse；
  dendro-gate 仅处理有 wire 协议的 PG/MySQL，移除 DuckDB/SQLite 方言档案与
  gate 侧 emitter/e2e 资产。`parse_sql_tree(sql, DialectProfile)` 使用单个
  enum 参数（无每 profile 独立函数）。
- **编码风格 IR**：`std.encoding_style` 类型保持 wrapper 以结构化 chunk
  承载全部源字节（禁止 raw_sql 整串）；`std.syntax_node`/`std.syntax_token`
  作为语义 lowering 未覆盖语句的结构化 fallback；`strip_encoding_style`
  单步删除 style op/值（`Module::compact_live` + verify）。
- **策略**：`E2eStrategy::{Byte2Byte,Structural,Result}`（byte2byte 当前主口径；
  structural/result 不附加 style IR）；全量语料 byte2byte 0 silent loss /
  0 explicit_unsupported（parser-accepted），parse_error 显式归类。
- **Allium**：`dendro-ir/spec/e2e-restore.allium`、`dendro-parse/spec/parse-e2e.allium`
  已通过 check/analyse。

## 7. Phase 2 结构对齐与 Phase 3 egg 暂缓（2026-12-17）

- Phase 2：`structural_align(sql, source, target)` 实现
  `orig sql -> ir_A -> target sql -> ir_B` 且 `ir_A == ir_B`（忽略 span、
  style-free）；canonical target SQL 由 IR 结构/方言规则生成。全量 9 语料
  structural 报告零 silent_loss/零 explicit_unsupported；跨方言标准子集
  PG/MySQL/SQLite/DuckDB 任意对对齐测试通过。
- Phase 3（结果等价/饱和改写/egg）暂缓：缺少数据库统计信息引入与版本化
  机制（目前仅 catalog-side `TableStats`/`stats_version`/`AnalyzeJob`），
  不引入 egg 依赖；`E2eStrategy::Result` 保持 style-free canonical scaffold。
  规范见 `dendro-ir/spec/e2e-restore.allium`
  `Phase3EgraphReadiness`/`EgraphDeferredWithoutStatisticsImport`。
