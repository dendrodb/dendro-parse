# dendro-parse

Dendro grammar-owned SQL parsers——基于上游规范语法（pg | mysql | sqlite 的 .y/.l）一步到位生成 Rust 解析器（goyacc/pg_query.rs 模式）。

架构与阶段账本见 docs/（HANDOFF/PROGRESS/DEVIATIONS）；ADR 见上游 [dendro](https://github.com/coreseekdev/dendro) docs/DESIGN-catalog-statement-ir.md §8。

维护（生成物 vs 手写物、上游升级 SOP、门禁）：见 `docs/MAINTENANCE.md`。

## Stage-1 全量 e2e 还原（byte2byte / structural / result）

`parse_ir(sql, dialect, E2eStrategy::{Byte2Byte,Structural,Result})` 为全部
parser-accepted 语句建立统一 IR：语义 lowering 不可用时使用结构化 fallback
语法树（`std.syntax_node`/`std.syntax_token`）；byte2byte 通过
`std.encoding_style` chunk 精确重构原字节（单步 `strip_encoding_style`
nanopass 可完全移除）。**全量语料 14,631 行 byte2byte 与 Phase-2 structural
对齐门禁：parser-accepted 行 `explicit_unsupported=0`、`silent_loss=0`**；
`structural_align(source, target)` 支持跨目标方言标准子集 `ir_A == ir_B`
对齐；Phase 3 结果等价/egg 因缺少数据库统计信息引入机制暂缓。目标方言 CLI
oracle 语义验证 DuckDB 16/16 + SQLite 5/5。详见 `docs/E2E-RESTORE.md`。

## Statement AST（IR 对齐，PG / MySQL / SQLite / DuckDB 兼容子集）

`statement::parse_statements(sql, Dialect::{Pg,Mysql,Sqlite,Duckdb})` 将各
grammar frontend 归一化为统一 Statement AST（`Script { dialect, module,
statements, params }`）：语句结构（DDL/DML/查询/事务/返回列）保留为 AST
字段，**所有 SQL 表达式与列类型都落到 `Script.module` 的 `dendro-ir` SSA**
（`std.literal`/`std.field`/`std.compare`/`std.arith`/`std.logic`/`std.cast`/
`std.case`/`std.function` 等标准通道 op；无自定义平行表达式 AST），并通过
`dendro_ir::verify`。DuckDB 入口优先走同一 SQLite 兼容前端，再由 DuckDB PEG parse tree 补充
DuckDB 扩展语义：`EXCLUDE/EXCEPT`/`REPLACE`/`RENAME`、`PIVOT`/`UNPIVOT`、
`QUALIFY`、`GROUP BY ALL`/`ORDER BY ALL`、FROM-first、`DISTINCT ON`、
`LIMIT … PERCENT`、`TRY_CAST`、`INTERVAL`/list/struct/map、窗口
（partition/order/frame/named window）、CTE（含递归）、子查询（标量/EXISTS/IN/
FROM 派生表）与集合运算（UNION/INTERSECT/EXCEPT，含 ALL/BY NAME）。
`NATURAL`/`SEMI`/`ANTI`/`ASOF`/`POSITIONAL` 连接类型、`INSERT … BY NAME`、
`ON CONFLICT`、`RETURNING`，以及 `UPDATE … FROM`、`DELETE … USING`、元组赋值。
DuckDB 专用 DDL/DML/utility 语句族（`ATTACH`、`COPY`、`MERGE`、
`CREATE MACRO/TYPE/SEQUENCE`、`ALTER`、`SHOW`/`DESCRIBE`/`EXPLAIN` 等）
映射为结构化 `Stmt::Command(CommandStatement)` 信封：有序
`Keyword`/`Identifier`/`Literal`/`Operator`/`Expression`/`Query` 部件保留语句
结构，所有表达式与内嵌查询落入 IR SSA，不做 raw SQL 字符串回放。
SQLite 直连与 DuckDB 共用该前端，CTE/子查询/集合运算/窗口具备同等覆盖。
无法结构化或语义未覆盖的构造显式 `Unsupported`（`0A000`），不静默降级。
契约见 `spec/wire-statement.allium`。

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

## 统一元数据内省（PG / MySQL / SQLite / DuckDB）

元数据契约在 `dendro_ir::meta`：`MetadataSnapshot` / `RelationMetadata` /
`ColumnMetadata` / `IndexMetadata` / `ConstraintMetadata` / `TriggerMetadata` /
`RelationStatistics`，覆盖表/视图/物化视图结构、列类型/可空/默认值/生成列/identity/
collation/注释、PK/UNIQUE/FK/CHECK/EXCLUDE/NOT NULL 约束、索引表达式/排序/NULLS/
opclass/collation/前缀/INCLUDE/partial predicate/表空间/有效性/DDL、触发器与表/列统计；
`MetadataProvider` 提供统一查询接口，`InMemoryMetadataCatalog` 为内存实现，并可通过
`RelationMetadata::to_table_def` 桥接现有紧凑 `MetaProvider`/改写器。

字段按 MLIR 风格分为**公共核心**与**方言扩展**：能跨方言对齐的语义（名称、类型、可空、
约束、索引 key/order/include/predicate、统计数值等）留在核心字段；无法统一或为方言专有的
属性落到实体上的类型化 `dialect`（`SchemaDialectAttrs` / `RelationDialectAttrs` /
`ColumnDialectAttrs` / `IndexDialectAttrs` / `ConstraintDialectAttrs` /
`TriggerDialectAttrs` / `RelationStatisticsDialectAttrs` / `ColumnStatisticsDialectAttrs`），
如 PG `reloptions`/`indisclustered`/`attidentity_code`/`histogram_bounds`、MySQL
`engine`/`row_format`/`column_key`/`histogram_json`、SQLite `without_rowid`/`strict`/
`hidden_code`/`pragma_id`/`sqlite_stat1`、DuckDB `internal`/`constraint_text` 等；
`options`/`extra` 仅保留为未知扩展的逃生门，不再承载已知属性。
方言属性通过 `DialectMetadataAttrs::{namespace, qualified_key}` 暴露 namespace 前缀
（`pg.*` / `mysql.*` / `sqlite.*` / `duckdb.*`），规范来源对齐见
`dendro-ir/spec/metadata.allium`（PG `pg_class`/`pg_attribute`/`pg_index`/
`pg_constraint`/`pg_statistic` 源码字段；MySQL `information_schema` TABLES/VIEWS/
COLUMNS/STATISTICS/TABLE_CONSTRAINTS/TRIGGERS/COLUMN_STATISTICS）与
`dendro-ir/spec/observability.allium`（PG `pg_stat_user_tables`/`pg_stat_user_indexes`/
EXPLAIN/ANALYZE 与 MySQL `performance_schema` I/O waits）。

`dendro_parse::meta::unified` 提供四种方言共用的内省入口：

- `IntrospectRequest { dialect, catalog, schema, relation }`；
- `introspection_queries(dialect, &req) -> Vec<MetadataQuery>`（可选 `statistics` 标记
  `optional`）：PG 走 `pg_catalog`（`pg_attribute`/`pg_constraint`/`pg_index` 按 key
  ordinality 展开表达式/opclass/collation/include/predicate）、MySQL 走
  `information_schema`（COLUMNS/TABLE_CONSTRAINTS/KEY_COLUMN_USAGE/STATISTICS/TRIGGERS/
  COLUMN_STATISTICS）、SQLite 走 `sqlite_schema` + `pragma_table_xinfo` /
  `pragma_foreign_key_list` / `pragma_index_list` / `pragma_index_xinfo`（按 relation
  动态展开，schema 参数支持 attached/temp；DDL 经 `dialect::slt::parse` 补齐 CHECK/
  generated/collation/PK/UNIQUE/strict/without_rowid）、DuckDB 走 `duckdb_schemas()` /
  `duckdb_tables()` / `duckdb_views()` / `duckdb_columns()` / `duckdb_constraints()` /
  `duckdb_indexes()`；
- `MetadataExecutor`（`FnMut(&MetadataQuery) -> Result<MetadataResultSet, MetaError>`
  自动实现）由调用方执行 SQL 并把行转为文本/NULL；`introspect(&mut executor, &req)`
  执行计划并解码为 `MetadataSnapshot`；`decode_snapshot(dialect, &results)` 支持离线解码。

```rust
let req = IntrospectRequest::new(Dialect::Pg)
    .with_schema("public")
    .with_relation("orders");
let mut exec = |q: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
    // run q.sql and map rows to MetadataResultSet
};
let snapshot = dendro_parse::meta::introspect(&mut exec, &req)?;
let catalog = InMemoryMetadataCatalog::from_snapshot(snapshot);
```

### 运行时观测 `ObservabilityProvider`（供改写/自适应优化）

元数据描述“应该是什么”，运行时观测描述“实际发生了什么”。`dendro_ir::observe`
定义 `ObservabilityProvider` 与 `InMemoryObservability`，并在 `dendro_parse::meta`
统一再导出：

- `ObservabilityCapabilities`：说明可观测范围（`execution_profiles`、`query_feedback`、
  `runtime_relation_stats`、`runtime_index_stats`、`explain_estimates`、
  `explain_analyze`、`server_settings`、`server_version`），`false` 表示不可观测而非为空；
- `RelationObservation` / `IndexObservation`：运行统计（活/死行、DML、顺序/索引扫描、
  索引扫描与 tuple 读写、last analyze、`StatsFreshness`、大小等）；
- `QueryObservation` + `ExecutionProfile` + `FeedbackObservation`：估计 vs 实际行数/代价/
  耗时、算子画像、计划 hash、SQL 归一化指纹、EWMA 基数偏差反馈；
- `settings()`：改写合法性/发射相关服务器与会话设置。

`RewriteContext { meta: &dyn MetaProvider, observability: Option<&dyn ObservabilityProvider>,
semantic: Option<&dyn SemanticProvider> }` 把物理 catalog、运行时观测与独立语义 provider
交给方言中立的解析入口：
`parse_to_ssa(sql, input_dialect, output_dialect, Some(&ctx))`。
`input_dialect` 选择语法/lowering 前端，`output_dialect` 选择后端数据库方言（语义绑定
scope 与 `ParsedSsa::emit_sql()` 的默认目标）；返回 `ParsedSsa` 携带 `module`/`root`/
双方言字段及 `emit_sql()` / `emit_exact_sql()`。原有 `parse_sqlite_to_ssa_with_meta`
保持兼容；不再公开任何 dialect 命名的 context 入口。语义改写（唯一键覆盖/LEFT JOIN
消除）只依赖 `meta`；代价/自适应改写（如外部提供 EXPLAIN/反馈/运行统计时）从同一上下文
读取 `ctx.observability`。

### 语义层（`SemanticProvider` + `dendro-semantic`）

- `dendro_aef::semantic` 定义编译后的语义 IR：`EntityDef`/`AggregateDef`/`ViewDef`/
  `ExtensionDef`/`BindingDef`/`PolicyDef`/`TypeDef`、`RecordVersioning`（`latest |
  pinned | inherit`）、`SemanticCatalogSnapshot`、`SemanticProvider`、表达式字段的
  `ResolvedSemanticColumn.expr/type_name` 与绑定解析结果；权威输入是文本声明（详见
  `dendro-ir/aef/docs/DESIGN-semantic-layer.md` 与 `dendro-ir/aef/spec/semantic.allium`）。
- 独立 crate `dendro-semantic`：从配置目录严格编译 YAML/JSON 声明并生成内容寻址
  快照；校验逻辑 Type 内置/引用/环、表达式 op schema/引用作用域/粗类型/派生与
  Binding 表达式环，拒绝 raw SQL；`resolve_index_hints` 对齐物理索引 provenance
  （逻辑 unique hint 不冒充物理强制约束，索引解析契约统一在 `dendro_aef::semantic`
  并支持 rich `MetaProvider` 与 compact `TableDef` 回退）；lowering 的
  `apply_index_selection` 以 `IndexHintProvenance` 驱动代价索引选择：提取 AND
  等值/范围谓词前缀，仅允许 `physical_enforced` 候选，经 `CostModel` 比较
  `index_scan_cost` 与全表 `scan_cost` 选最低成本索引并写入 `cost.index.*`
  provenance，MySQL 下推 `USE INDEX`、SQLite 下推 `INDEXED BY`，PG/DuckDB 仅保留
  IR 注解，逻辑/未验证/partial/表达式索引与 OR 谓词保守不下推；
  `check_snapshot_compatibility` /
  `build_migration_plan` 提供 breaking-change 诊断与显式 upcast/migration 计划；
  `execute_migration` 显式执行逐 breaking step 的 `MigrationAction`（upcast/backfill/
  recompute/retire/version baseline/extension 字段回收与策略/物理/类型确认，结构化
  `SemanticExpr` 解释执行、无 raw SQL），输出确定性迁移记录与
  `MigrationExecutionReceipt`（step 覆盖、计数、SHA-256 output digest）；
  `validate_migration_receipt` 与 `SqlMetaStore`/`SemanticStorageAdapter` 的
  `*_with_migration` 激活入口以 receipt 作为 breaking 快照激活的显式门禁（无 receipt
  继续 `semantic_compat`，伪造/不匹配 fail-closed）；`dendro_semantic::schema` 提供
  JSON Schema（draft 2020-12）生成与声明/快照结构校验：`declaration_json_schema`/
  `snapshot_json_schema`/`validate_declaration`/`validate_snapshot_document`，声明解析
  在 serde 前强制执行 schema 校验（`semantic_parse` fail-closed），并有 Raw 声明结构体
  字段集合与 schema `$defs` properties 的自动漂移测试；CLI 支持
  `schema --json-schema [--snapshot]`；
  `SqlMetaStore` 提供版本化 meta schema DDL/发布/激活/加载计划，激活 breaking
  快照以 `semantic_compat` 拒绝，通过 `SemanticSqlExecutor` 写入数据库（不修改
  业务表结构）；`InMemorySemanticProvider` 实现 `SemanticProvider` 并可按 `snapshot_id`
  保留历史快照，`PinnedSemanticProvider` 为 pinned 记录固定写时结构/绑定并强制使用
  当前 active 策略；`parse_to_ssa` 的 SQLite 输入支持单行 INSERT/UPDATE/DELETE
  lowering 到 `std.insert`/`std.update`/`std.delete`、语义字段/行 write policy 与
  predicate read policy 注入及 canonical SQL emit（含多输出方言，minimal 范围外显式
  fail-closed），read 投影应用 `mask` 字段脱敏且保持 WHERE 谓词未脱敏；
  `SemanticDmlExecutor` 提供 INSERT/UPDATE/DELETE 的字段/行 write 策略与 predicate
  read 策略最小执行闭环（binding/物理映射 provenance、原子失败与 skipped_rows 统计）；
  `apply_read_masks` 与 BO View draft/committed 读取执行 `redact`/`partial` 字段脱敏
  并返回 `FieldMaskApplication` provenance；`rls_lane_matrix`/`resolve_rls_lane` 定义
  并校验方言 RLS 车道矩阵（PG 唯一 native RLS，默认 semantic_filter），
  `NativeRlsAttestation` 经 `RewriteContext::with_native_rls_attestation` 显式提供；
  `resolve_policy_rls_lane` 要求 PG 输出、匹配 dialect、覆盖 policy id 与物理关系，
  其余方言 fail-closed；已 attest 的 PG `native_rls` read/write 行策略跳过语义
  `std.filter` 并在 `std.scan`/DML 节点写入 `pg.rls.*` provenance，`SemanticDmlExecutor`
  以 `with_native_rls_attestation` 执行同一门禁；View `select` 支持 `<collection>.*` /
  `<collection>.<field>` 展开为 `kind: collection` 的 LEFT JOIN 列（多列 join、
  `as` 前缀/别名、`exclude`、输出名冲突 fail-closed），多个 collection 生成确定性
  LEFT JOIN 链并可与多个 correlated `count(collection)` 组合成交叉集合查询；嵌套
  aggregate member collection 支持 root→member 多跳 `hops` 展开及多跳 JOIN 链
  correlated count；View 派生字段新增 collection aggregate 表达式
  `sum`/`avg`/`min`/`max`/`count_distinct`（可带 `distinct`、多跳 hop 支持），编译校验
  成员字段类型并 lower 为 `std.collection_aggregate` 发射 correlated 聚合子查询；
  `apply_many_to_many_dedup` 对仅投影根字段的 collection-join 查询注入
  `SELECT DISTINCT` 去重（保留 collection 投影的行展开语义）；
  `apply_large_result_aggregate_pushdown` 在分页或大行数（>=1000，统计 usable/
  non-stale）时把 count/aggregate 下推为 `LEFT JOIN (SELECT agg ... GROUP BY root
  join cols)` 派生表并记录 `cost.aggregate_pushdown.*` provenance；Binding `joins`
  支持 `parent` 多跳 join 链（拓扑排序懒展开、
  父 join alias 限定 ON 左侧列）；
  Binding 运行时 scope 解析支持 `SemanticScopeContext { dialect, deployment?, tenant? }`
  经 `RewriteContext::with_scope` 注入：按 dialect/deployment/tenant 约束完整匹配与
  specificity 选最高优先级，同优先级多候选/缺绑定 fail-closed，`ResolvedSemanticRelation.
  binding_scope` 与 `std.scan` `semantic.binding_scope.*` 记录 provenance，Entity/View/
  collection/索引 hint 解析共用 scoped provider；`parse_oql_to_ssa` 提供方言中立 OQL 解析/lowering 入口（语义对象/View、表达式、
  collection 字段、Policy/RLS/脱敏复用、fail-closed 诊断）；复合 struct 字段支持
  Binding `members` 递归多列/嵌套物理展开与嵌套 `member` 链（叶子物理列或 JSON 路径，
  缺失/未知成员 fail-closed）；`jsonPath`/`json_get` 使用 IR `parse_json_path`
  结构化路径（引号 key/转义/数组下标/`$` 前缀，按方言安全转义）；`build_policy_audit_matrix`
  与 `policy-audit` CLI 输出 policy × lane/mask/fail-closed 审计矩阵；`Package`/`ExtensionTable`/`Rule`/`Action` 提供业务对象/扩展包层
  （版本化包清单、逻辑扩展表及 Binding 物理映射、结构化 IR 规则（phase
  `pre_write|post_write|invariant` 与 `evaluate_write` 两阶段执行/不变式）与
  BO 状态机/审批流声明（`StateMachine`/`ApprovalFlow`：states/terminal/transitions/
  guard/actions/approval roles+threshold+rejectTo）与 `StateMachineRuntime`（初始化、
  转换状态/guard/终态校验、审批请求/角色授权/重复审批拒绝/阈值通过与 rejectTo
  拒绝转换、状态字段原子更新与审计事件），字典 BO/多语言标签/值约束声明
  （`Dictionary`/`DictionaryBO`：items/层级/排序/enabled/attributes/labels；
  Entity/字段 `labels`；字段 enum/range/currency/unit 约束与 Entity
  `crossFieldConstraints`）与 `DictionaryRuntime`/`ValueConstraintValidator`
  （码表查找与层级遍历/标签回退、字典值/枚举/范围/货币精度与币种联动/单位/跨字段
  运行时校验与违规报告），字段组级 Binding/extmap 映射（`fieldGroups` 共享物理列+
  相对 JSON path 或 joined extension-table 列，编译展开为等价 per-field 映射并保留
  `field_group_id`/`field_group_extension_id` provenance，冲突/缺失/模式混用 fail-closed，
  支持策略/脱敏/View 与表列写入计划），显式 View/字段/扩展表物化与导出投影
  （`SemanticMaterializationPlan` + `render_materialization_sql` + 显式事务
  `execute_materialization_sql` + JSON/CSV 原子文件导出/幂等重放/备份回滚
  `execute_file_export`/`rollback_file_export`，字段/行策略、脱敏与快照版本标记，
  以及诊断用 `materialize-plan`/`export-plan` CLI；异步导入/导出任务
  `FileAsyncJobStore`：`AsyncJobSpec` 内容寻址 job 状态机（queued/running/paused/
  completed/failed/cancelled/rolled_back）、JSON/NDJSON/CSV 源解析与字段映射/必填/
  类型/值约束/写策略校验、分片 sink 显式应用、checkpoint 原子持久化与源变更
  fail-closed、max_batches 暂停/断点续跑/失败 Pause|Rollback 策略/sink rollback/
  取消/锁冲突 fail-closed/崩溃 Running 恢复、幂等 replay 与 JSONL 审计；导出任务复用
  `execute_file_export`/`rollback_file_export` 并绑定 materialization plan id/hash、
  rows digest 与失败/取消/回滚语义），数据库 meta schema 版本升级与
  并发激活 CAS（`META_SCHEMA_VERSION = 2`、`MetaSchemaUpgradePlan`/显式事务升级
  executor/迁移前后快照与 active 数据兼容门禁、`ActivationCasExpectation` 条件更新
  CAS、幂等 replay 与有界 conflict 重试），OData v4 查询协议 lowering
  （`parse_odata_to_ssa` 支持 `$filter/$select/$expand/$orderby/$top/$skip/$count`
  到 `std.*` IR/SSA，复用策略/租户/脱敏/集合 join/索引 provenance 与代价优化，
  `$count=true` 生成独立 count 查询，不支持形态显式 fail-closed），全文搜索
  （`SearchIndex` 声明与 `search_indexes` 快照契约、PG/MySQL native 与 SQLite/DuckDB
  external lane 能力矩阵、`std.search` 原生 lowering、`RewriteContext::with_search_provider`
  + 仅返回 keys/scores 的 `SearchProvider` 契约与 `MemorySearchProvider` 参考实现、
  external lane 主键 `IN` 过滤仍走当前策略/脱敏/租户绑定、`$search` 与 OQL `SEARCH`），
  OpenAPI/声明式 UI 元数据投影（`ApiProjection`/`ApiResourceProjection`/
  `ApiFieldProjection`/`ApiValueSchema`/`UiMetadataProjection` IR 契约，从语义快照
  投影 Entity/View 字段、策略/mask、字段组、集合、字典、状态机、搜索索引与类型，
  `render_openapi_document`/`render_openapi_json`/`render_ui_metadata_json`
  确定性输出 3.1 文档与 UI schema（含 `$skiptoken` keyset 能力参数），`api-projection` CLI
  支持 `--openapi`/`--ui`/`--json`，content-addressed hash/校验与无物理名/raw SQL 泄漏，
  清空 bindings 仍等价），
  keyset/游标分页与查询安全治理（`dendro_aef::query_governance`：content-bound
  `KeysetCursorPayload`/不透明 `dck1` token、stable order/主键 tie-breaker 校验、
  OData `$skiptoken` keyset 谓词与 `ParsedOdata.keyset` 续页签发；`QueryLimits
  { timeout_ms, max_rows, max_bytes, max_page_size }`、`QueryCancelToken`、
  `QueryGovernor`/`QueryStreamPage`/`QueryStreamSink` 流式治理与
  `query_timeout`/`query_max_rows`/`query_max_bytes`/`query_max_page_size`/
  `query_cancelled` 稳定错误码；OQL/OData lowering 集成 limits/cancel 与默认 cap
  注入、超限 fail-closed、count 忽略 cursor），
  真实外挂搜索引擎适配与索引同步运维（`ElasticsearchSearchProvider` HTTP/JSON
  provider 实现 `SearchProvider`：opaque config/Debug 脱敏、multi_match+tenant/
  deployment filter DSL、hits 解析与 fail-closed、`ensure_index`/`delete_index`/
  `refresh`/`health`、NDJSON `bulk_sync`；`SearchSyncBatch` IR 契约/canonical hash、
  `FileSearchSyncStore` 原子检查点与 `SearchIndexSyncExecutor` dry-run/幂等重放/
  失败重试），
  OData 剩余扩展形态（`$apply` filter/groupby/aggregate 变换与聚合函数/别名校验、
  `$filter` 集合 lambda `any/all` → `std.collection_predicate` correlated
  EXISTS/NOT EXISTS 与敏感字段策略、嵌套 `$expand` parent→child hop 扁平别名与
  children metadata、query-only `$batch` multipart/application/http GET 子请求解析
  与全部 fail-closed 形态；新增 `spec/odata-extensions.allium` 与
  `tests/odata_extensions.rs`），
  reject/set_field/emit_event/invoke_handler 动作、可注入 `ActionHandlerProvider`
  结构化 invocation/outcome 与字段边界 fail-closed、`PackageRuntime` 求值与 meta
  发布），
  Extension 生命周期支持 `lifecycle: active|deprecated|tombstoned`（扩展级与字段级）、
  `replacedBy`/`reason` tombstone provenance 与 `fieldGroups` 逻辑字段组；tombstoned
  字段/扩展从活动快照解析面移除且不发布内嵌策略（历史 pinned 快照继续解释旧数据），
  deprecated 仍可解析并在 `ResolvedSemanticColumn.deprecated` 与 `std.scan`
  `semantic.field.{i}.deprecated`/`semantic.field_group.*` 属性中可见；兼容性报告/
  迁移计划区分 deprecated（compatible）与 tombstoned/字段组变更（breaking）；
  `DraftManager` 提供 BO View draft 生命周期（Open/Validated/
  Committed/Discarded）、单聚合实例事务边界（root + owned members、成员 join 校验、
  commit 原子替换与 revision、discard 无副作用）及 draft/committed 读写中的字段与行
  策略闭合；`FileDraftStore` 提供持久化 DraftStore 文件参考实现（`drafts.json`
  atomic temp+fsync+rename、`drafts.lock` 跨进程 PID 锁与 stale lock/temp 恢复、
  store 与 aggregate base revision CAS、终态 prune、snapshot 不匹配 fail-closed 或
  `DiscardIncompatibleDrafts` 显式放弃旧 draft 并保留 committed）；结构化 Binding 写计划扩展为多步 `steps`（`insert|update|delete|upsert|merge`，
  base/join relation、keys/conflict target/assignments allowlist，编译期规范化/
  fail-closed 校验）；`lower_binding_write_plan(request, output_dialect, context)`
  将 `BindingWriteRequest { target, binding_id?, key, values }` 按 step relation 过滤
  并 lower 为已验证的 per-step `std.insert/update/delete/upsert` IR modules
  （upsert/merge 均生成 `std.upsert` 并保留原 op provenance），经 `emit_sqls()` 按
  PG/SQLite/DuckDB `ON CONFLICT ... DO UPDATE` / MySQL `ON DUPLICATE KEY UPDATE`
  发射；字段 write 策略、write row policy、必需/literal default/标量类型与多表请求
  相关性均在 lowering 阶段 fail-closed，多表 row policy 条件字段不在目标 relation
  时拒绝生成；多步 plan 需调用方经 `SemanticTransaction` 显式事务执行/回滚；
  `SemanticSqlExecutor` 默认事务/savepoint 钩子 + `SemanticTransaction` RAII 显式
  提交/回滚（未提交 Drop 自动回滚、不支持 fail-closed）；`AggregateWriteRuntime`
  提供 Aggregate upsert/delete 原子提交、owned member join 边界校验、字段/行 write
  策略、必填/null 校验、乐观并发 revision CAS、幂等 key+digest 重放/冲突与事务一致
  outbox 事件，失败不产生任何部分写入；`FileRecordVersionStore` 作为
  `RecordVersionCarrier` 持久化 pinned 记录版本（atomic sidecar JSON、重开恢复、
  冲突/损坏 fail-closed）；SQLite lowering 的 DISTINCT/LEFT JOIN 消除受
  `ConstraintProvenance` 门禁约束（仅 `physical_enforced` 可触发，逻辑声明/继承/
  partial/invalid/表达式索引 fail-closed 保留）；Entity/View 运行时统计经
  `RewriteContext.observability` 解析为 `ResolvedSemanticStatistics` 并驱动最小
  代价感知 inner-join 左右输入交换（仅两侧统计 fresh/usable/同 epoch 且右表更小，
  wildcard/outer/stale/missing 保持原序并记录 `cost.*` provenance）；存储可来自任意
  位置（不要求是所连接数据库）。`SemanticStorageAdapter` 提供无 DB driver 的事务化
  文件存储（内容寻址不可变快照、写前 journal + 原子 rename 提交点与崩溃恢复、单写者
  锁、append-only 审计、scope 隔离 active/epoch 指针、读取时重算 hash 校验），与
  `dendro-semantic` / `dendro-cli` 共享 CLI（`check`/`show`/`plan`/`diff`/`migrate-plan`/
聚合删除支持 root/member `deletePolicy: cascade|restrict|soft_delete`（restrict
  存在成员行时拒绝、soft_delete 按策略写可写且通过字段/行策略的标记字段并保留记录、
  outbox 记录 `delete_mode`）；`CutoverOrchestrator` 提供 `SourceOnly → DualWrite →
  CutRead → Completed` / `RolledBack` 阶段机、source/target 一致性门禁（支持
  `cut_read_with_migration` 结合迁移结果校验）、target 失败时补偿 source 的原子
  双写、以及 `MemoryCutoverTarget`/`FileCutoverTarget` 目标参考实现；
  `FixedSnapshotSemanticProvider`/`TransactionSnapshotPin` 固定事务开始时的
  semantic snapshot/epoch（查询与历史 pinned 当前策略不随后续激活切换改变）；
  `CompositeSemanticProvider` 多层语义解析（等价接受/冲突 fail-closed/`pin_transaction`
  固定所有层）、`CompositeObservabilityProvider`（能力 OR/先层优先/去重/epoch 组合）、
  `StorageSemanticProvider`（跟随文件存储 active 指针并保留历史）与
  `RuntimeProviderComposition` 组合物理 metadata + 文件 overlay + 语义层 + 观测 provider
  的运行时 bundle 及 `begin_transaction().rewrite_context()`；端到端测试覆盖激活切换
  下固定快照与 tenant scope 绑定隔离；`FileMigrationBatchStore` 提供批量迁移执行（确定性 batch、原子
  `migration-checkpoint.json` + staged records、`migration-target.json` 仅完成时原子
  提交、`migration.lock` 跨进程锁、`resume` 断点续跑/身份冲突 fail-closed、显式
  `rollback`/失败 pause|rollback 策略、`migration-audit.jsonl` 持久化审计，最终
  receipt/digest 与一次性 `execute_migration` 一致）；
  `migrate-execute`/`policy-audit`/`schema` 与 `sync`/`active`/`load`/`activate`/`scopes`/
  `snapshots`/`audit`，无需 DB driver，不接入 `dendro-gateway`）；完整 YAML 格式规范见
  `dendro-semantic/docs/SEMANTIC-YAML-SPEC.md`。
- `RewriteContext` 通过 `with_semantic` / `with_observability_and_semantic` /
  `with_semantic_provider` 接入语义 provider。lowering 解析表名时**先物理后语义**：
  物理 `MetaProvider` 命中则保持物理路径；未命中时尝试实体/视图解析，`std.scan`
  改写为绑定物理 relation（带 `semantic.snapshot_id` / `semantic.object_id` /
  `semantic.binding_id` 等 IR 属性），`std.field` 按绑定映射物理列并记录
  `semantic.field_id`；派生字段、Binding `expr`/`column + jsonPath` 字段与复合 Type
  的 `member` 成员访问展开为标准 IR 表达式 op 并在使用前重排以保持 SSA dominance
  （覆盖算术/比较/逻辑/字符串函数/coalesce/cast/json_get/member/嵌套派生引用，
  `std.json_get` 按输出方言发射；嵌套 `member` 链沿 `ResolvedCompositeMember` 解析
  多列/嵌套 struct 叶子并合并复杂 JSON 路径），View `count/collection` 解析 aggregate
  member binding/join 并展开为 correlated `std.collection_count`（嵌套 parent member
  经 `ResolvedCollectionHop` 多跳路径生成多跳 JOIN 链 count）；View collection 字段
  展开生成带 `join_chain`（每跳 `parent` 指向前序 join）的 `collection:<name>` LEFT
  JOIN 计划（多列 parent/member join、嵌套 member 多跳、多 collection chained LEFT
  JOIN、`exclude` 与输出名冲突 fail-closed）；缺 member binding、非物理 join 字段、
  非成员 parent/环等不支持形态 fail-closed；Binding `joins` 扩展表关系计划按查询
  实际引用拓扑排序懒插入 `std.scan`/`std.join`（`parent` 多跳链自动补齐祖先 join、
  left/inner、多 on 条件、共享 join 去重、父 alias 限定 ON、joined column JSON
  path/派生表达式引用），emitter 生成标准 JOIN 链；`RewriteContext`
  可选 `access`（`SemanticAccessContext`）在 lowering 中执行字段权限（deny 优先、
  sensitive 需显式 allow、扩展 deny policy）并将行级 condition 以 `std.filter` 下推；
  read 投影按 `mask` 规则脱敏输出（`redact`/`partial`，发射 SUBSTR/LENGTH/CONCAT 或
  SQLite `||` 并带 `semantic.mask.*` provenance），WHERE/过滤谓词不脱敏；`native_rls`
  策略在 PG 输出且 `NativeRlsAttestation` 显式覆盖 policy/relation 时下推到数据库原生
  RLS（不生成语义 `std.filter`、记录 `pg.rls.*` provenance；混合语义策略仍生成过滤），
  缺少/不匹配 attestation 或非 PG 方言 fail-closed；`plan_rls_deployment` 显式生成
  结构化 PostgreSQL native RLS 部署计划（每个 relation 一条 permissive `TRUE`
  baseline + restrictive read/write policy 语句），`render_rls_deployment_sql` 复用
  语义条件 lowerer 渲染幂等 `ALTER TABLE ... ENABLE/FORCE ROW LEVEL SECURITY` /
  `DROP POLICY IF EXISTS` / `CREATE POLICY` DDL，`execute_rls_deployment` 经
  `SemanticSqlExecutor` 显式逐条执行；该投影绝不于 sync/activate 隐式触发，非 PG、
  view 目标或非法计划 fail-closed。上下文解析统一通过
  方言中立入口 `parse_to_ssa(sql, input_dialect, output_dialect, context)` 与
  `parse_oql_to_ssa(oql, output_dialect, context)` 调用（OQL 仅语义解析，复用同一
  postpass）；
  `parse_sqlite_to_ssa_with_context` 及 PG/MySQL/DuckDB 的 dialect context 入口均不
  作为公开 API（内部 lowering 实现不暴露方言命名）。语义元数据不进入
  `MetadataSnapshot.relations`，物理表名优先且同名实体不会隐式覆盖物理表。

### 全量覆盖扩展（`meta::coverage`）

`dendro_parse::meta::coverage::{pg,mysql,sqlite,duckdb}` 在核心内省之上按数据库补齐
更完整的 catalog 对象与运行时观测采集，统一导出：

- `supplemental_queries` / `decode_supplemental`：已接入 `introspection_queries` 与
  `decode_snapshot`；
  - PG：sequences、types/domains/enums/ranges、routines/parameters/aggregates、
    operators、casts、extensions、policies、partitions/inheritance、privileges/ACL、
    roles、tablespaces、extended statistics、collations、publications/subscriptions、
    FDWs/foreign servers/foreign tables、rules、event triggers、opclasses/opfamilies、
    TS 对象等；
  - MySQL：routines/parameters、partitions、column histogram extended stats、
    tablespaces/files、privileges/roles、events、collations/charsets、engines/keywords/
    plugins/SRS、KEY_COLUMN_USAGE extras 等；
  - SQLite：table_list/database_list/collation_list/function_list/module_list/pragma_list/
    compile_options、sqlite_stat1..4、函数→Routines、DDL 触发器 timing/events/UPDATE OF/
    WHEN、FK deferrable/match 等；
  - DuckDB：databases/schemas/tables/views/columns/constraints/indexes 扩展字段、
    sequences、types（enum/list/struct/map/union）、functions/macros、extensions、
    triggers、settings/keywords/optimizers/memory/temp files 等；
- `observability_queries` / `decode_observability` / `collect_observability`：返回并解码
  `InMemoryObservability`；
  - PG：pg_stat_user_tables/user_indexes、pg_settings、pg_stat_activity、pg_locks、
    pg_stat_database、可选 pg_stat_statements，按 PG17 基线/版本可选字段兼容；
  - MySQL：performance_schema table/index IO waits、events_statements_summary_by_digest、
    threads/processlist、data_locks/data_lock_waits、global/session status/variables、
    SHOW fallbacks；
  - SQLite：sqlite_version/source_id 与表值 pragma 设置（`sqlite.<name>`），不伪造
    不存在的运行时统计；
  - DuckDB：ServerInfo、settings（`duckdb.<name>`）、estimated_size relation 观测、
    数据库/内存/临时文件状态，不伪造 session/lock/query digest。
- 所有 dialect 属性/设置/状态键强制使用 `pg.*` / `mysql.*` / `sqlite.*` / `duckdb.*`
  命名空间前缀。

实时 oracle 测试：`tests/coverage_sqlite.rs` 使用 SQLite CLI、`tests/coverage_duckdb.rs`
使用 DuckDB CLI、`tests/coverage_pg.rs` 在设置 `DENDRO_PG_PSQL` 时运行真实 PG 查询；
MySQL 查询已对 MySQL 8.0 Docker oracle 验证，离线单元测试使用合成结果集。测试文件
见 `tests/coverage_{pg,mysql,sqlite,duckdb}.rs`。
