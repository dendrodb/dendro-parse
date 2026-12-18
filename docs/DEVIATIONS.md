# dendro-parse DEVIATIONS——上游行为与本实现差异记录

> 纪律：任何"上游行为与我不同"的发现写进本文件。不许静默偏离。

## D-1 表源：SQLite 用上游 lemon 本体；PG/MySQL 用 bison 3.8.2 提取

- **SQLite 路径不走 bison**：`grammar/sqlite/` 带上游 `lemon.c`/`lempar.c`/`parse.y`，
  regen **编译 lemon 本体 → 跑 lemon → 机械提取 `yy_*` 表**，与上游逐值同构
  （583 状态 / 0 冲突）。原因是实测同一语法 **bison 与 lemon 的 LALR 状态合并与
  冲突裁决不同**——微型 IS NOT 歧义语法 bison 16 状态 3 冲突 vs lemon 10 状态 0 冲突；
  bison 的 reduce/reduce（取靠前规则）会把 `a BETWEEN b AND c AND d` 解析成
  `a BETWEEN (b AND c) AND d`，与 SQLite 语义相反；lemon 按规则优先级且无冲突。
- **PG（`gram.y`）与 MySQL P2（`sql_yacc.yy`）是标准 bison 上游**：走
  “bison 3.8.2 → 机械提取 `yy_*` 表 → 自有 Rust 运行时”，与点 3 调研一致
  （scratch 对 PG 复现 committed `tables_gen.rs` 逐值相等、0 冲突）。
- 记入 PROGRESS.md；以语料全绿为正确性验收。
- `%fallback` 与 `%wildcard` 是 lemon 特有指令（bison 报 `invalid directive`）：
  SQLite 路径由 lemon 运行时语义处理；bison 路径不使用。

## D-2 数字分隔符

- SQLite 3.50 起 `SQLITE_DIGIT_SEPARATOR` 为 `'_'`：`1_000` 是合法
  TK_QNUMBER 字面量。词法器移植已包含该语义。

## D-3 lemon 的"无动作单元规则"消除对动作层的影响

- lemon 对 `A ::= B`（单右部、无动作）做 direct-goto 消除：该规则**永不归约**，
  B 的栈条目直接充当 A（值语义 = lemon 默认 $1）。`cmdlist ::= ecmd`、
  `conslist ::= tcons`、`typetoken ::= typename` 等均属此类。
- 动作层适配：`cmdlist ::= cmdlist ecmd` 的 $1 可能是单条 Cmd 而非 Batch；
  `conslist_opt` 的 conslist 值可能是单个 TableConstraint（已归一为列表）。
- 与上游语义一致性：无动作规则的默认 $1 值语义与 lemon 相同，仅显式建树。

## D-4 jointype 挂载位与 ShiftJoinType

- lemon/sqlite3 把 joinop 的类型标志存到 joinop **左侧**的 SrcItem 上
  （`stl_prefix ::= seltablist joinop` 写 a[nSrc-1]）；sltAST 沿用同位。
- 上游 `from ::= FROM seltablist` 动作里的 sqlite3SrcListShiftJoinType 是
  代码生成层的修饰，不影响树形状，sltAST 未复刻（round-trip 的 JOIN 分隔符
  渲染按"前一项的 jointype"解释，与该约定一致）。

## D-5 IN 的常量折叠为保守近似

- 上游 `expr IN (…)` 动作对"单元素常量"折叠为 TK_EQ、空列表折叠为
  true/false 字面量；`sqlite3ExprIsConstant` 的判定依赖解析期标志集。
- sltAST 用保守结构树遍历近似（无列/变量/子查询/函数即视为常量）。
  极端形态（如含嵌套函数的"常量"）可能不折叠，形状与上游不同但语义等价、
  解析成败一致。已由语料全绿覆盖常规路径。

## D-6 GLOB/REGEXP 词法为 TK_LIKE_KW，靠 token 原文区分

- SQLite 的 mkkeywordhash 把 `glob`/`regexp` 都映射为 TK_LIKE_KW；
  上游 likeop 动作用 token **原文**做函数名（zToken="GLOB"/"REGEXP"/"LIKE"）。
- sltAST 沿用原文（大写规范化）作为 TK_LIKE_KW/GLOB/… 节点的 tok，
  EOp 由原文映射，lowering 侧可无损恢复。

## D-7 字符串/标识符的 zToken 保存去引号文本

- 上游 ExprAlloc 对引号 token 调 sqlite3Dequote 后存 u.zToken（去引号）；
  sltAST 的 SStr = { 去引号 text, 源区间 span }，与上游一致；
  blob/数字原文不经引号处理，原文保存。

## D-8 oracle 版本差（python sqlite3 3.46.1 vs 上游 3.50.4）

- 语料分类基线由 python 内置 sqlite3 3.46.1 生成（3.50 的新语法如 QNUMBER
  数字分隔符 `_` 在 oracle 侧会语法拒绝）。当前语料未踩到该差异面；
  若语料扩充踩到，在 tests/corpus_slt.rs 的豁免清单显式登记。

## D-9 字符串字面量节点保留 span、值去引号

- 上游 TK_STRING 的 zToken 含引号与否随版本/路径有差异；sltAST 统一
  text=去引号值 + span=原文区间，round-trip unparse 负责重建引号。

## D-10（空位，随发现追加）

## D-11 C2=B：SQLite lowering 已迁入 `dendro-parse`（与 dendro-sql 并存）

- `dendro-parse` 新增 `dendro-ir` 依赖 + `lowering::sqlite`（sltAST → dendro-ir SSA），
  源出 dendro-sql `sqlite_frontend`。**去 sqlparser 化**：投影名 / 聚合 `display` 由
  本地 `render_expr`（sltAST 直渲染）生成，替代原 `ssa_bridge::expr_from_ssa` 解码。
- `AggCall.arg`（sqlparser Expr 载体）删除；SSA 操作数仍携带参数。
- 与 dendro-sql 现存的 `sqlite_frontend` **暂时并存**；**未切换生产路径**（R6 零变化）。
  差分奇偶（G0）仍待 dendro-sql 侧用新 API 跑（需升级 pin / `[patch]`）。
- 新增测试 `tests/sqlite_lowering.rs`（8，自包含 verify/形状/Unsupported）。

## D-12 发现的既有问题（未修，记账）

- ~~**语料测试路径**~~ **已修（2026-11-30）**：语料已 vendor 到 `tests/slt/dendro`
  （34 文件），`tests/corpus_slt.rs` 优先读仓内路径、保留 monorepo `../../tests/slt`
  兼容回退。独立仓 clone 无需外部 symlink 即绿。
- ~~**解析器 panic**~~ **已修（2026-11-30）**：
  ① `take_window_defs` 缺 `Val::WindowDef` 分支 → 补为 `vec![*w]`（不再 panic）；
  ② 词法器 `get_token` 对空尾 slice 越界 → 空输入按 NUL/`LEX_ILLEGAL` 处理。
  回归测试 `sqlite_lowering::window_shapes_do_not_panic` 断言不 panic；命名窗口子句
  仍被 P3a 响亮拒绝。
- **解析器 panic（新增发现）**：`SELECT CAST(x AS) FROM t`（不完整 CAST）在
  `src/dialect/slt/engine.rs:166` `take_expr` panic（错误恢复路径动作取值类型错）。
  未修（需动作层 Result 化或引擎错误恢复修复）；已避开该测试样本。
- **`tests/pg_token_diff.rs` 在本环境 SIGKILL（signal 9）**：PG P1 token 差分 harness
  资源占用大（既有 `wip 未审计`），非本次改动引入；本环境 8G 内存下被 OOM kill。
  其余测试均绿。需在更宽资源/CI 下跑，或给 harness 加内存上界。

## D-13 C4：元数据 provider 落在 `dendro-parse::meta`（非 dendro-sql）

- 归属修正：SQLite 嵌入式走 `dendro-parse`（无 wire），若 provider 只在 `dendro-sql`
  则 SQLite 拿不到 schema/扩展。故 File/Composite/introspect 实体放 `dendro-parse`，
  `dendro-sql` 复用，避免两份实现漂移。
- 纯契约仍在 `dendro-ir::meta`；parse 侧：
  - `meta::file`：YAML/TOML → `InMemoryCatalog`（`FileDoc`；provenance `file:<label>`）。
    `load_path` 受 feature `meta-file`（默认开）控制；`load_str` 纯字符串解析。
  - `meta::composite`：introspect 事实为 base，文件只追加 ext/value_types/checks，
    结构列/索引不被文件覆盖。
  - `meta::introspect`：**无 IO** 的查询构造 + 行解码（SQLite PRAGMA / PG
    information_schema+pg_indexes / MySQL information_schema），连接由调用方执行。
- 方言类型解析：SQLite INTEGER→Int64 亲和；MySQL `unsigned` 剥后缀；未知类型进
  `SqlType::Other`（不猜）。
- 统一富元数据（后续补齐）：`dendro_ir::meta` 新增 `MetadataSnapshot` 及
  `RelationMetadata`/`ColumnMetadata`/`IndexMetadata`/`ConstraintMetadata`/
  `TriggerMetadata`/`RelationStatistics`，并按 `MetadataProvider` 暴露查询接口；
  `meta::unified` 为 PG/MySQL/SQLite/DuckDB 提供同一 `IntrospectRequest` →
  `MetadataQuery` 计划 → `MetadataExecutor` 执行 → `MetadataSnapshot` 解码链路
  （SQLite 动态按 relation 展开并解析 DDL，DuckDB 走 `duckdb_*()` 表函数；
  结果集统一为文本/NULL 行，避免绑定驱动值类型）。
- 公共/方言分层（MLIR 式）：可对齐语义归一化到核心字段；方言专有属性进入类型化
  `SchemaDialectAttrs`/`RelationDialectAttrs`/`ColumnDialectAttrs`/`IndexDialectAttrs`/
  `ConstraintDialectAttrs`/`TriggerDialectAttrs`/`RelationStatisticsDialectAttrs`/
  `ColumnStatisticsDialectAttrs`（`Pg*Attrs`/`Mysql*Attrs`/`Sqlite*Attrs`/`Duckdb*Attrs`
  + `Other{namespace,attrs}` 逃生门）；decoder 已把原 `options`/`extra` 字符串键全部
  迁移到类型化方言属性，`options`/`extra` 仅留作未知扩展。
- 运行时观测接口（改写/自适应优化）：`dendro_ir::observe` 新增
  `ObservabilityProvider`（`ObservabilityCapabilities`、`RelationObservation`、
  `IndexObservation`、`QueryObservation`、`ExecutionProfile`、`FeedbackObservation`、
  `settings`）与参考实现 `InMemoryObservability`，`feedback` 暴露 `FeedbackObservation`/迭代；
  `RewriteContext` 组合 `MetaProvider` + 可选 `ObservabilityProvider`（后续加 semantic），
  context lowering 现统一由方言中立 `parse_to_ssa` 暴露（详见 D-47）；`dendro_parse::meta`
  统一再导出。
  语义改写仍只用 `meta`，运行时观测留给代价/自适应改写，不改变既有输出。
- 源对齐与 namespace：参考 PG `src/include/catalog/{pg_class,pg_attribute,pg_index,
  pg_constraint,pg_statistic}.h` 与 MySQL `information_schema` 列定义补齐方言属性
  （PG `relforcerowsecurity`/`attstorage`/`attcompression`/`indimmediate` 等；
  MySQL `MAX_DATA_LENGTH`/`CHARACTER_OCTET_LENGTH`/`PACKED`/TRIGGERS 列等），
  并新增 `dendro-ir/spec/{metadata,observability}.allium`；所有方言专有特性使用
  `pg.*`/`mysql.*`/`sqlite.*`/`duckdb.*` namespace 前缀，Rust 侧由
  `DialectMetadataAttrs::namespace/qualified_key` 暴露。
- 全量覆盖扩展（D-46）：`meta::coverage::{pg,mysql,sqlite,duckdb}` 为四种方言补齐
  sequences/types/routines/partitions/privileges/tablespaces/extended stats/events/
  collations/FDW/publication/subscription/trigger/DDL 细节等 catalog 对象与 SQLite/
  DuckDB/PG/MySQL 运行时观测采集（`observability_queries/decode_observability/
  collect_observability`），接入 unified `introspection_queries`/`decode_snapshot`。
  `dendro_ir::meta` 扩展 `MetaValue`/`CatalogObjectMetadata`/生成对象结构；
  `dendro_ir::observe` 扩展 sessions/locks/server_status/query 指标及 capabilities。
  Allium `metadata.allium`/`observability.allium` 用 `starts_with("pg."/...)` 规则强制
  全部方言特性/设置使用 namespace 前缀。实时 oracle：SQLite CLI 3.50.4、DuckDB CLI
  2.0.1、PG17.8；MySQL 8.0.46 Docker 32 条生成 SQL 全通过。

## D-14 元数据驱动改写（第一规则：唯一键覆盖 → DISTINCT 消除）

- `lowering::sqlite::parse_sqlite_to_ssa_with_meta(sql, &dyn MetaProvider)`：
  **单表**来源且投影（纯列）覆盖**主键或某唯一索引**全部列时，删除 `std.distinct`。
- 保守边界（不消除）：多表/join、子查询/表值函数、表达式投影、未知表、
  仅非唯一索引覆盖。**无 meta 的 `parse_sqlite_to_ssa` 行为不变（R6）**。
- 仅用 `sources` 中含 `introspect:*` 的事实？——当前实现不额外过滤：provider 由调用方
  组合（`CompositeCatalog` 保证结构事实来自 introspect）；文件-only 表的唯一键声明
  也可用于消除（文件声明即事实）。若需更严可在 `distinct_redundant` 加 provenance 门。

## D-16 元数据驱动改写（第二规则：LEFT JOIN 消除）

- `parse_sqlite_to_ssa_with_meta` 新增：当 `a LEFT JOIN b ON …` 满足
  ① 右表普通表（无子查询/表值函数/库名/USING）；② ON 为若干 `left=right` 等值 AND；
  ③ 右表右列有 **PK/唯一索引** 覆盖（至多匹配一行）；④ 右表列（含非限定同名歧义）
  在投影/WHERE/GROUP/HAVING/ORDER/LIMIT/OFFSET **未被引用**（`*` 视为引用）时，
  删除该 LEFT JOIN（`lower_scan` 左表）。
- INNER/RIGHT/NATURAL/CROSS 不消除（inner 还会过滤左侧，缺 FK 保证不成立）。
- 测试 `join_elim` 5 条（消除 / 用列 / 非唯一 / inner+wildcard / 歧义）。

## D-21 谓词化简：恒真合取去除（1=1 / TRUE）

- SQLite lowering 在 WHERE 处安全化简：`TRUE`（含 sltAST 归一为 ID 的 true）、
  整数字面量自等（`1=1`）、以及 AND 中的恒真项；全恒真则**不生成 `std.filter`**。
- 假常量（`1=2`）保留；表达式投影等不触碰。测试 `predicate_simplify` 2 条。
- 注意：这是 lowering 形态变化（生成式 SQL 常见），G0 语料无此类样本，故无 golden 漂移。

## D-22 SQLite lowering 扩展：CASE 表达式

- `EOp::Case` → `std.case`（attrs `operand`/`when_count`/`has_else`，operand 顺序
  [base?, (when,then)…, else?]），与 dendro-sql `ssa_bridge::decode_case` 完全对齐。
- 支持 searched `CASE WHEN …` 与 simple `CASE x WHEN …`；ELSE 可缺省。
- 测试 `case_expr` 2 条；管道发射测试另在 dendro-sql。
- CAST 仍不支持（需要 sqlparser 类型名回写一致，留待后续）。

## D-23 SQL→IR→SQL Rebuild e2e（turso SQLite 兼容语料，2026-11-30）

- 新增 `tests/corpus/sqlite_compat.txt`：从 `tursodatabase/turso` 的
  `sqlite/conformance/sqlite-sqltests/*` 抽取 **2258** 条语句（16 个文件：select/join/
  groupby/orderby/subquery/agg/create_*/insert/update/delete/upsert/distinct/cte/union_all/window）。
- `roundtrip.rs::sqlite_compat_corpus_rebuilds`：SQL → sltAST → SQL rebuild → 再解析，
  要求 **AST 紧凑渲染同构 + rebuild 不动点**（语义/结构级“原样还原”；规范渲染不承诺
  文本逐字节相同）。
- 结果：**checked=1399**；不支持形状（解析/重建占位符/AST 漂移/非不动点）冻结在
  `tests/corpus/sqlite_compat.gaps`（858 条，`UPDATE_GAPS=1` 重生成）。gap 集变化即失败，
  防静默回退。
- 顺带修复：`UNIQUE (…)` 表约束 action 取错 RHS 下标（越界为 `)` 导致 panic）；
  rebuild 渲染补齐 `INSERT OR …`、`DEFAULT VALUES`、`RETURNING`、CTE
  `MATERIALIZED/NOT MATERIALIZED`、标识符引用/关键字引号。
- PG/MySQL 语料待各自 lowering/parser 就绪后接入（turso `postgres/conformance/pg-sqltests`）。

## D-24 SQLite lowering 扩展：CAST（上一条 D-22 的后续补齐）

- `EOp::Cast` → `std.cast`（`kind="cast"`、`data_type` 统一大写）；参数化类型
  `VARCHAR(10)`/`NUMERIC(12,2)` 保留 `(n[,m])`。
- 修 `typetoken` action：`signed` 结果可能是 Tok/Int（非 Expr）导致 `take_expr` panic；
  `CAST` 读取类型时不经 `take_type_name`（它会清空 n/m）。
- 测试：`cast_expr` 2 条（含上一条 panic 回归验证），管道 `cast_expression_is_emitted`。

## D-25 同方言直接还原：`slt::unparse` 提升为库能力（MLIR 语义）

- MLIR 对齐：**同方言输入输出** → 在方言 AST/IR 上直接重建成 SQL，不跨 std lower；
  **跨方言**才走 std lower/legalize（dendro-sql pipeline / `emit_target_sql`）。
- `dendro_parse::dialect::slt::unparse::unparse_batch(&Batch) -> String`：从测试提升为
  库 API（测试仍复用）；保证语义/结构还原（AST 同构 + 不动点），非逐字节。
- dendro-sql `pipeline`：`Mode::Gateway{target}` 且 target 方言 == source 方言时
  走 `direct=true` 直接还原（不 lower、不做元数据改写）；跨方言仍 lower+emit。
- 测试：roundtrip 2 条保持；pipeline 新增同方言直接还原（DISTINCT 保留、module=None）。

## D-29 SQLite lowering：复合 SELECT（UNION/EXCEPT/INTERSECT）→ std.setop

- `select.prior`/`op` 不再是 unsupported：左=prior，右=当前体；外层 ORDER BY/LIMIT
  在 setop 之后应用（提取 `apply_order_limit` 复用）。
- attrs：`op`（union/except/intersect）+ `all`（UNION ALL）；与 ssa_bridge decode 对齐。
- 测试：`compound` 2 条（UNION ALL / 外层 ORDER+LIMIT）。

## D-31 SQLite lowering：非递归 CTE → std.cte（+ 发射扁平化）

- `WITH a AS (...), b AS (...)`：晚声明先包为 `std.cte(plan, body)` 链，attrs `name`/`names`；
  与 `ssa_bridge` decode 对齐。递归 CTE 显式 unsupported（parser 对 RECURSIVE 仍 panic，记账）。
- 发射：`plan_to_sql` 将根 CTE 链扁平化为单个 `WITH a AS (...), b AS (...) body`（避免嵌套 WITH）。
- caps：`std.cte = native`（pg/mysql/sqlite），regen-caps。
- 测试：cte 2 条（简单/列别名+链）。

## D-32 PG JOIN 直译：`CROSS JOIN` 的 `JoinType` 判别与上游不同

- 上游 `gram.y` 的 `table_ref CROSS JOIN table_ref` 动作写 `n->jointype =
  JOIN_INNER`（`JoinType` 里没有 `JOIN_CROSS`），因此 `CROSS JOIN` 与无修饰
  `JOIN` 在 AST 上不可区分。
- 本仓 `src/dialect/pg/ast.rs` 的 `JoinType` 增加 `Cross` 判别值，
  `CROSS JOIN` 产出 `JoinType::Cross`（`quals = NULL`，无 `ON`）。
  目的是让 `pg::unparse` 能原样重建 `CROSS JOIN` 并区分“无 ON 的 INNER JOIN”
  这一不可解析形态；语义与 `JOIN_INNER` 等价。
- 影响面：与上游 AST 的逐字段对拍时，`CROSS JOIN` 节点的 `jointype` 需把
  `Cross` 归一为 `Inner`。`NATURAL`/`USING` 未实现（显式拒绝），不涉及。
- 测试：`tests/pg_join_roundtrip.rs::each_join_type` /
  `parse_unparse_parse_ast_isomorphic` 覆盖。

## D-33 PG 表达式直译的 canonical 化与受控限制（第六片）

- AST 形状与上游对齐：`BoolExpr` 的 AND/OR 按 `makeAndExpr`/`makeOrExpr`
  扁平化为 n 元 `args`（`location` 保持第一个运算符）；`NullTest`、`FuncCall`、
  `A_Expr` 的 IN/LIKE/BETWEEN 族字段名与语义一一对应；`Node::List` 对应上游
  `List *`（`A_Expr.rexpr` 的 IN/BETWEEN 列表）。
- `doNegate` 严格镜像上游：整数/浮点常量折叠为负值并把 `location` 改为 `-`
  的位置；字符串/位串/布尔常量落到一元 `A_Expr("-")`。
- canonical unparse 的**写法归一**（不改变 AST 字段）：
  - `ISNULL` / `NOTNULL` → `IS NULL` / `IS NOT NULL`（NullTest location 不变，
    因为两者都以关键字起点为 `location`）；
  - `count(ALL x)` → `count(x)`（上游 `ALL` 不入 AST）；
  - `INNER`/`OUTER` 噪音词、括号组、`- 1` 的空白 → 规范形态；这些输入的
    字节位置会变化，因此只有 canonical 输入参与 span 同构断言。
- `LIKE … ESCAPE …` 的识别条件：`rexpr` 为 `pg_catalog.like_escape(p, e)` 且
  `FuncCall.location == A_Expr.location`（两者都是 LIKE/NOT 位置）。用户手写
  同名函数调用时按普通 `FuncCall` 重建，避免改变其 location。
- 受控限制（显式拒绝，不静默）：`FILTER` / `OVER` / `WITHIN GROUP` /
  聚合 `DISTINCT` / `VARIADIC` / 命名实参 / SQL 特殊函数语法
  （CAST/COALESCE/NULLIF/EXTRACT/…）/ JSON 聚合 / `IN (subquery)`；
  `^`、`::`、COLLATE、SIMILAR、`IS TRUE` 族、`IS [NOT] DISTINCT FROM` 等
  仍未译。`FuncCall.over` 用 `Option<WindowDef>` 镜像上游 `WindowDef *`。
- 测试：`tests/pg_expr_roundtrip.rs`（AST/位置、优先级、canonical 文本、
  41 条 span 同构、负例 span、显式拒绝）。

## D-34 PG 集合运算与括号 SELECT 的 AST 镜像与 canonical 化（第七片）

- AST 形状与上游对齐：集合运算复用 `SelectStmt`，新增 `op`
  （`SetOperation::{None,Union,Intersect,Except}`，判别值对应上游
  `SETOP_NONE/UNION/INTERSECT/EXCEPT`）、`all`、`larg`/`rarg`
  （`Option<Box<SelectStmt>>` 对应上游 `SelectStmt *`，叶子为 `None`）。
  与上游一致，集合运算节点**没有 `location` 字段**，位置由叶子目标/表达式携带。
- 优先级/结合性完全继承上游文法：`%left UNION EXCEPT`（同级、左结合）与
  `%left INTERSECT`（更高）。本实现不手写优先级，仅按文法归约构造树。
- `all` 只记录是否 `ALL`：`UNION DISTINCT` 与默认量词都记 `false`。因此
  canonical unparse 对 `all=false` 不输出量词（`UNION DISTINCT` → `UNION`），
  这与上游 AST 无法区分二者一致；`UNION ALL`/`INTERSECT ALL`/`EXCEPT ALL`
  输出 `ALL`。
- 括号不产生 AST 节点（上游同）。canonical unparse 按优先级**重新**决定括号：
  `INTERSECT`(2) > `UNION/EXCEPT`(1) > 叶子(3)；右操作数同级/低优先级、
  左操作数低优先级、或任一侧自带 `ORDER BY`/`LIMIT`（只能来自括号 SELECT）
  时加括号。因此 `(SELECT 1) UNION SELECT 2`、`(… UNION …) ORDER BY …`
  的外层括号会被规范化去掉，而 `a UNION (b UNION c)`、
  `(a UNION b) INTERSECT c`、`a UNION (b ORDER BY …)` 的括号保留；
  非 canonical 输入的字节位置会变化，只有 canonical 输入参与 span 同构断言。
- `ORDER BY`/`LIMIT` 由 `insertSelectOptions` 写在整个集合运算节点（上游同），
  因此 `SELECT 1 UNION SELECT 2 ORDER BY 1` 的 ORDER BY 属于顶层 Union，
  重新加括号 `(SELECT 1 UNION SELECT 2) ORDER BY 1` 是等价的冗余写法。
- 受控限制（显式拒绝，不静默）：`TABLE` 语句（此前静默桩）、
  CTE/`WITH`、标量子查询、`EXISTS`/`ARRAY`、`IN (subquery)`、子查询
  `ANY`/`ALL`、FROM 子查询/函数表/`LATERAL`/`TABLESAMPLE`。
  `VALUES` 在第八片 DML 切片起已建模（见 D-35）。
- 备注：`SELECT 1 UNION SELECT` 是**合法**输入（`SELECT` 的空目标列表
  `opt_target_list` 为空，与上游文法一致），不作为负例。
- 测试：`tests/pg_setop_roundtrip.rs`（AST/位置、量词、优先级/结合性、
  括号操作数、ORDER/LIMIT 归属、canonical 文本、22 条 span 同构、负例 span、
  相邻形态显式拒绝）。

## D-35 PG DML 直译的 AST 镜像与受控限制（第八片）

- AST 形状与上游对齐：`InsertStmt`（`relation`/`cols`/`selectStmt`/
  `onConflictClause`/`returningList`/`withClause`/`override`）、
  `UpdateStmt`（`relation`/`targetList`/`whereClause`/`fromClause`/
  `returningList`/`withClause`）、`DeleteStmt`（`relation`/`usingClause`/
  `whereClause`/`returningList`/`withClause`）。未建模的子句以
  `Node::Empty` / 空 `Vec` / `OverridingKind::None` 显式保留，不做静默丢弃。
- `VALUES` 复用 `SelectStmt`：`valuesLists` 为行列表（元素 `Node::List`），
  与上游 `INSERT … VALUES` 走同一 `SelectStmt` 节点一致；因此
  `VALUES (1), (2)` 也是合法顶层语句（第七片曾整体拒绝）。
- `RangeVar.inh`：上游 `makeRangeVar` 置 `true`；`insert_target` 直接使用
  `qualified_name`（不像 FROM 走 `relation_expr`），本实现显式补 `inh = true`，
  避免 canonical unparse 把 `INSERT INTO t` 误渲染为 `INSERT INTO ONLY t`。
- `insert_column_item` / `set_target` 的 `opt_indirection`：上游只校验
  `A_Star`，允许下标；本片未建模下标语义，非空 indirection 一律显式拒绝
  （`column indirection in INSERT/UPDATE SET is not supported`），避免静默
  丢掉列定位。
- 受控限制（显式拒绝，不静默）：`WITH`/CTE、`ON CONFLICT`、`OVERRIDING`、
  `DEFAULT VALUES`、`UPDATE … FROM`、`DELETE … USING`、`WHERE CURRENT OF`、
  多列赋值（`(a, b) = …`，MultiAssignRef 未建模）；多表书写形态由 bison
  语法错误拒绝。
- canonical unparse 的写法归一：列/表别名统一 `AS`；`VALUES` 行间 `, `；
  `SET col = expr` 与表达式运算符按既有优先级规则补空格；`INSERT INTO t
  (a) VALUES (1)` 的列清单与源查询单空格分隔。非 canonical 输入的字节位置
  会变化，只有 canonical 输入参与 span 同构断言。
- 测试：`tests/pg_dml_roundtrip.rs`（AST/位置、多行 VALUES、INSERT … SELECT、
  UPDATE SET/WHERE/RETURNING、DELETE WHERE/RETURNING、canonical 文本、
  18 条 span 同构、负例 span、显式拒绝）。

## D-36 PG CTE/子查询片：RangeSubselect.location 扩展与受控限制（第九片）

- **受控扩展**：上游 `RangeSubselect`（`parsenodes.h`）只有 `lateral` /
  `subquery` / `alias` 三个字段，没有位置信息；本镜像增加 `location`（括号
  SELECT 的 `(` 起点），用于错误定位与 golden 断言。该字段不改变语义，也不
  参与 unparse；`parse -> unparse -> parse` 两侧一致，故不影响同构断言。
- `WithClause` / `CommonTableExpr` / `SubLink` 与上游同形（字段名 Rust 风格），
  `CTESearchClause` / `CTECycleClause` 未建模：`SEARCH` / `CYCLE` 非空形态
  显式拒绝，字段保留为 `Node::Empty`（对应上游 `NULL`）。
- 递归 CTE 体未实现：`WITH RECURSIVE` 仍可解析（`recursive = true`），但
  CTE 体内以表引用形式引用自身（`FROM x`，含嵌套子查询）会被
  `query_references_relation` 检出并显式拒绝（`recursive CTE is not
  supported`）。这是**语法期近似检测**（只看 `RangeVar`），不做语义级递归
  分析；非递归的 `WITH RECURSIVE` 接受。
- `NOT IN (subquery)`：上游 `makeNotExpr(SubLink, @2)` 让 `BoolExpr NOT` 与
  `SubLink` 共用位置。unparse 仅在两者位置相同且 `operName` 为空时还原中缀
  `x NOT IN (SELECT …)`；其余 `NOT (x IN …)` 形态按前缀 `NOT …` 渲染。两者
  再解析均得到同一 AST 位置，属 canonical 化而非语义偏差。
- 受控限制（显式拒绝，不静默）：`ARRAY (subquery)`、`ANY`/`SOME`/`ALL`
  子查询、`ANY/ALL (expr)`、`LATERAL`（子查询/函数表/XMLTABLE）、CTE
  `SEARCH`/`CYCLE`、递归 CTE 体、子查询 indirection、列别名表（沿用既有
  拒绝）。`SELECT INTO` / `ON CONFLICT` / `UPDATE … FROM` / `DELETE … USING`
  等仍按前片策略拒绝。
- 测试：`tests/pg_cte_subquery_roundtrip.rs`（17 例：AST/位置、多 CTE、
  列名列表、materialized、FROM 子查询、标量/EXISTS/IN 子查询、CTE 用于
  SELECT/DML、DML 作 CTE 体、canonical 文本、22 条 span 同构、负例 span、
  显式拒绝）。

## D-37 PG 基础 DDL 直译的 AST 镜像与受控限制（第十片）

- AST 形状与上游对齐：`CreateStmt`（`relation`/`tableElts`/`inhRelations`/
  `partspec`/`ofTypename`/`constraints`/`accessMethod`/`options`/`oncommit`/
  `tablespacename`/`if_not_exists`/`partbound`）、`ColumnDef`（`colname`/
  `typeName`/`compression`/`inhcount`/`is_local`/`is_not_null`/`is_from_type`/
  `storage`/`raw_default`/`cooked_default`/`collClause`/`constraints`/
  `fdwoptions`/`location`）、`Constraint`、`TypeName`、`IndexStmt` /
  `IndexElem`、`DropStmt`、`AlterTableStmt` / `AlterTableCmd`。未建模/被拒绝
  的子句以 `Node::Empty` / 空 `Vec` / `None` / 中性枚举显式保留，不做静默
  丢弃。
- `TypeName` 记录上游字段 `names` / `typmods` / `location` 等；系统类型用
  `["pg_catalog", "int4"]` 形态（`SystemTypeName`），普通类型用
  `["text"]`/`["bool"]`/`["date"]`/`["uuid"]`（`makeTypeName`）。canonical
  unparse 对 `INT`→`INTEGER` 等同义拼写归一，但保留 `BOOL`（普通类型）与
  `BOOLEAN`（系统类型）的差异以维持 AST 的 `names` 同构。
- PG 16 的 `SplitColQualList` 不再把 `DEFAULT` 搬到 `ColumnDef.raw_default`；
  本实现同样把 `DEFAULT` 保留为 `Constraint { contype: Default, raw_expr }`，
  `raw_default`/`cooked_default` 恒为 `Node::Empty`。这是与旧版 PG AST 的
  有意差异，按锁定版本 REL_16_16 实现。
- `ObjectType` 只建模 `Unknown`（默认）与 `Table`：`object_type_any_name`
  的其余 12 个对象类型保持动作桩，默认值 `Unknown` 被 `DropStmt` 动作显式
  拒绝（`only DROP TABLE is supported`），避免默认值恰好等于 `TABLE` 而
  静默接受 `DROP VIEW/INDEX/…`。
- 父规则校验（防止桩静默变空语句）：`stmt: CreateStmt` 要求
  `Node::CreateStmt`（拒绝 `OF type`/`PARTITION OF` 等非基础形态）；
  `stmt: AlterTableStmt` 要求 `Node::AlterTableStmt`（拒绝 `ALTER INDEX/
  SEQUENCE/VIEW/MATVIEW/FOREIGN TABLE` 与 partition/tablespace 变体）；
  `alter_table_cmds` 要求每个元素是 `Node::AlterTableCmd`（拒绝其余 52 条
  子命令）；`DropStmt` 校验 `ObjectType::Table`。这些桩不计入 177 条显式
  拒绝臂，但同样不会静默丢语义。
- 基础类型白名单（受控限制）：`INT`/`INTEGER`/`SMALLINT`/`BIGINT`/
  `BOOLEAN`/`BOOL`/`TEXT`/`VARCHAR[(n)]`/`NUMERIC[(p[,s])]`/`DATE`/
  `TIMESTAMP[(p)]`/`UUID`；`REAL`/`FLOAT`/`DOUBLE`/`DECIMAL`/`DEC`/`BIT`/
  `INTERVAL`/`TIME`/`CHAR`/`CHARACTER`/`NCHAR`、数组/`SETOF`、限定类型名与
  未知类型名显式拒绝。`VARCHAR` 无长度与 `TIMESTAMP(p)` 作为白名单的
  自然扩展接受；`WITH/WITHOUT TIME ZONE` 显式拒绝。
- `OptTemp` 只接受空形态（`'p'`）；`CREATE TEMP/TEMPORARY/UNLOGGED/
  GLOBAL/LOCAL TABLE` 由 `CreateStmt` 检查 `!= 'p'` 显式拒绝。
  `OptWith` 的 `WITHOUT OIDS` 是上游 no-op（`NIL`），接受并 canonical 化掉。
- canonical unparse：DDL 目标名不带 `ONLY`/别名；`CREATE INDEX` 的
  relation 仍走 `rangevar_sql`（`ONLY` 可保留）；`DROP TABLE … RESTRICT`
  与 `ALTER TABLE DROP COLUMN … RESTRICT` 省略默认值，`CASCADE` 保留；
  `ADD`/`DROP` 统一渲染 `COLUMN` 关键字。非 canonical 输入的字节位置会
  变化，只有 canonical 输入参与 span 同构断言。
- 测试：`tests/pg_ddl_roundtrip.rs`（15 例：AST/位置、类型/typmod、
  可空/默认值/PK/UNIQUE、复合/命名键、CREATE INDEX UNIQUE/ASC/DESC/
  NULLS、DROP IF EXISTS/CASCADE、ALTER ADD/DROP/多命令、canonical 文本、
  18 条 span 同构、负例 span、显式拒绝）。

## D-38 PG CASE/CAST/COLLATE/行构造器/类型化字面量的 AST 镜像（第十一片）

- `CaseExpr` / `CaseWhen` / `TypeCast` / `CollateClause` / `BooleanTest` /
  `RowExpr` 的字段按上游 `parsenodes.h` 镜像；`casetype` / `casecollid` /
  `row_typeid` 在原始解析树中恒 `InvalidOid`（0），`colnames` 恒空。
- `TypeCast` 的三种书写形态（`CAST(x AS t)` / `x::t` / `TYPE 'literal'`）
  在 AST 中只靠 `location` 相对参数位置区分。本实现的 canonical unparse
  **保留**输入形态（`location` 在参数前 → `CAST`，在参数后 → `::`，
  与字符串常量同位置 → 类型化字面量）；上游 ruleutils 会把三种形态统一
  打印为 `x::t`。这是**有意偏差**：保留形态才能让含字节位置的
  `parse -> unparse -> parse` AST 同构；语义与上游一致。
- 类型化字面量只支持 `Typename` 白名单的子集（`DATE`/`TIMESTAMP[(p)]`/
  `NUMERIC(p[,s])`/`VARCHAR`/`TEXT`/`BOOL`/`UUID`/`INTEGER` 等）；
  `BIT`/`INTERVAL`/`TIME` 与非白名单类型名显式拒绝（`ParseError`），
  不使用“默认值恰好等价”的静默桩。
- `RowExpr.row_format` 区分 `ROW(a, b)`（`COERCE_EXPLICIT_CALL`）与
  `(a, b)`（`COERCE_IMPLICIT_CAST`，上游注释“abuse”该字段）；canonical
  unparse 按该字段重建，不把两种形态互相归一。
- 测试：`tests/pg_case_cast_roundtrip.rs`（14 例：AST/位置、优先级、嵌套、
  canonical 文本、59 条 span 同构、负例 span、显式拒绝）。

## D-39 MySQL DDL 类型片：`binary` 标志、类型别名 canonical 化与 offset 口径（第十四片）

- `types.FieldType` 新增 `binary: bool` 镜像 `mysql.BinaryFlag`：DDL 的
  `BINARY`/`VARBINARY`/BLOB 族与 CAST 的 `CAST(x AS BINARY)` 都置位。
  上游用 charset/collation + BinaryFlag 双重区分，本片不建 charset 字段，
  canonical unparse 依 `binary` 区分 `CHAR/BINARY`、`TEXT/BLOB`、
  `TINYTEXT/TINYBLOB`、`MEDIUMTEXT/MEDIUMBLOB`、`LONGTEXT/LONGBLOB`
  （同一 `mysql.Type*`）。
- 类型别名与等价拼写按 MySQL 语义归一：`INTEGER→INT`、`BOOLEAN→BOOL`、
  `NUMERIC/FIXED→DECIMAL`、`REAL→DOUBLE`（本片不实现 `REAL_AS_FLOAT`
  sql_mode）、`TINYINT(1)→BOOL`（上游同为 `TypeTiny` + flen 1）。
  `FLOAT(p)` 在无小数位时按上游把 flen 归一为 `UnspecifiedLength`，
  `p>24` 改判 `TypeDouble`，canonical 输出 `FLOAT`/`DOUBLE`。
- `FieldOpt` 的 `ZEROFILL` 隐含 `unsigned`；`SIGNED` 只追加
  `IsUnsigned:false`（不撤销先前的 `UNSIGNED`），因此不改变 AST。
- **offset 口径**：别名/`AS` 省略等 canonical 化会改变字节长度，从而移动
  后续节点的 offset。与既有 DDL/DML 片一致：只有 canonical 输入才要求
  `parse → unparse → parse` 的 AST（含 offset）逐字段相等；非 canonical
  输入只要求 unparse 是稳定不动点。
- `CreateViewStmt` 不填充上游 `SourceText`（`selStmt.SetText`）——yyparse
  不持有源文本，与 `SelectField.Text` 的既有偏差同源。
- `CHECK` 的 `Enforced` 布尔独立于索引约束；表级命名 CHECK 在 canonical
  输出为 `CONSTRAINT name CHECK (…)`（索引约束仍输出索引名形态）。

## D-40 PG 查询面杂项片：`GLOBAL TEMP` 弃用告警丢弃与 List 镜像口径（第十九片）

- `SELECT … INTO GLOBAL TEMP t`：上游 `OptTempTableName` 动作
  `ereport(WARNING, "GLOBAL is deprecated …")` 后照常构造 `'t'`
  persistence 的 `RangeVar`——告警不进 AST。本镜像无 warning 通道，
  接受该形态且 AST 与 `TEMP` 相同（告警丢弃，不丢语义；错误路径不受
  影响）。
- `func_alias_clause` / `rowsfrom_item` 的 `<list>` 槽位：上游把二元素
  List 作为 List 的**元素值**传递（`List *` 可嵌套任意 Node），Rust 镜像
  以 `Vec<Node>` 承载该值——`rowsfrom_item` 产出
  `[funcexpr, Node::List(coldefs)]`，由 `rowsfrom_list` 包装为
  `Node::List` 成为 `RangeFunction.functions` 的元素；`func_alias_clause`
  的别名元素用 `Node::Alias`（`T_Alias` 本就是节点）或 `Node::Empty`
  （上游 NULL）承载。形状与上游 List 嵌套等价。
- `TABLE t` 的 unparse 以合成目标列 `location = -1` 哨兵区分
  `TABLE`/`SELECT *` 书写形态——AST 与上游逐字段一致（上游同置 -1），
  不属于偏差，登记于此仅为说明还原依据。

## D-41 PG utility/事务片：`TransactionCmd` 镜像与受控限制（第二十片）

- **`TransactionCmd` 专用节点**：上游 `TransactionStmt.options` /
  `VariableSetStmt.args`（VAR_SET_MULTI）放 `DefElem`
  （`makeDefElem("transaction_isolation"|"transaction_read_only"|
  "transaction_deferrable", …, @1)`）；本镜像以类型化节点
  `Node::TransactionCmd`（`defname` + `arg` + `location`）承载，字段与
  `makeDefElem` 产物一一对应，避免为三个固定 defname 引入字符串键值对的
  构造/比较/转义面。其余语句（VACUUM/ANALYZE/EXPLAIN 选项与序列选项）
  仍用通用 `Node::DefElem`（字段与上游 `DefElem` 一一对应）。
- **动作臂出栈（`dialect/pg/actions.rs`）**：fork 的 `$N` 展开是整 union 的
  `mem::take`（`rust.m4` `b4_rhs_data`），dev（-O0）下每次引用都在
  `yyparse` 帧留一个 `core_YYSType` sret 暂存槽且各臂互不复用。本片
  +212 动作臂若内联会把帧推到 ~1.98 MiB（libtest 2 MiB 线程栈溢出），
  故带构造的动作体挪到 `actions.rs` 的帧槽辅助函数：动作一行
  `$$ = crate::dialect::pg::actions::xxx(&mut yyframe, …)`，槽位抽取在
  辅助帧内做**字段级** take（复用 max 不叠加 sum）。帧回落到
  ~1.73 MiB（第十九片 ~1.63 MiB 同量级；`core_YYSType` 1,352 字节、
  `Node` 216 字节不变，未新增 union 成员）。`YYERROR` 的控制流留在
  动作侧：辅助返回 `Option`/`Result`，动作 `match` 后 `yyerror + YYERROR`。
- **关键字 token 的 `.str` 陈旧值**：词法 glue 对关键字 token 只写
  `.keyword`、不清 `.str`（上游 `yylval` 复用语义），`NonReservedWord`
  等按通道由 fork 的 `$$ = $1` 转换读取；动作内不得对可能为关键字
  token 的槽位直接读 `.str`（本片 `RoleSpec`/`SET ROLE` 曾因此读到
  陈旧值，已改回 `$$ = $1`）。
- `SET TIME ZONE INTERVAL '…'`（`ConstInterval Sconst opt_interval`）
  产出 `TypeCast`（A_Const 字符串 → interval）；秒精度形态
  （`ConstInterval '(' Iconst ')' Sconst`）需要 `INTERVAL_FULL_RANGE`
  掩码建模，显式拒绝（与 INTERVAL 类型化字面量同口径）。
- `CREATE SCHEMA` 的内嵌子语句形态（`schema_stmt` 族）本片未译：
  非 `IF NOT EXISTS` 形态显式拒绝（`CREATE SCHEMA schema elements are
  not supported`）；`IF NOT EXISTS` + 元素沿用上游同文案报错
  （`CREATE SCHEMA IF NOT EXISTS cannot include schema elements`）。
- `GLOBAL TEMP[ORARY]` 在 `CREATE SEQUENCE`/`CREATE SCHEMA` 路径同
  D-36/D-40：弃用 WARNING 丢弃，AST 与 `TEMP` 相同。

## D-42 PG 剩余 DDL 片：union 标签改指与 error 位置口径（第二十一片）

- **`%type` 标签改指既有 `<node>` 通道（不新增 union 成员）**：上游
  `part_elem`/`PartitionBoundSpec`/`hash_partbound_elem`/`reloption_elem`
  分别走 `<partelem>`/`<partboundspec>`/`<defelt>`/`<defelt>` 通道；
  本镜像不为它们新增 `CoreYySType` 成员（struct 并排布局会让每帧槽增大
  16 B），而是把这四个非终结符的 `%type` 标签改指既有 `<node>` 通道
  （四者恒产出节点、无 NULL 形态，`<node>` 语义等价）。`PartitionSpec`
  仍走既有的 `<partspec>`（`Option<Box<Node>>`）。union 维持 1,352 字节、
  `Node` 维持 216 字节；最小可用线程栈 1850 KiB → 1895 KiB（帧
  ~1.75 MiB 量级，libtest 2 MiB 下余量收窄但全量门禁绿）。
- **HASH 分区 bound 校验的 error 位置**：上游对 `FOR VALUES WITH
  (hash_partbound)` 的重复/未知/缺失键错误用具体 `DefElem` 的
  `opt->location`（`must be specified` 两例无 `parser_errposition`）；
  本镜像统一落在 `@3`（`FOR VALUES WITH` span），`Err(消息)` 由动作侧
  `yyerror + YYERROR`。文案逐字对齐上游。
- **`def_arg` 字符串三形态同 AST**：`Sconst`/`reserved_keyword`/`NONE`
  三形态上游都是 `makeString`（`Node::String`），AST 无法区分书写形态；
  canonical unparse 统一渲染为字符串字面量（`fast = on` →
  `fast = 'on'`），再解析经 `def_arg: Sconst` 臂得到同一节点。
- **列级 `STORAGE`/`SET STORAGE` 的标识符大小写**：上游 scan.l 对未加
  引号标识符 downcase，`STORAGE EXTERNAL` 解析为 `"external"`（
  `STORAGE DEFAULT` 上游 `pstrdup("default")`）；本镜像 lexer 同口径，
  canonical 忠实输出解析值（大写拼写 canonical 化为小写，与 corpus 既有
  `SELECT a COLLATE "C"` 行为一致——本镜像 lexer 对引号标识符同样
  downcase，属 P1 词法层既有口径）。
- **`stmt:` 门文案更新**：`AlterTableStmt` 门的
  `only ALTER TABLE ADD/DROP COLUMN is supported`（第十四片文案）已过时，
  更新为 `only ALTER TABLE/INDEX subcommands are supported`（本片起
  TABLE/INDEX 的已译子命令集放行；SEQUENCE/VIEW/MATVIEW/FOREIGN TABLE
  的 alter_table_cmds 形态与 `ALL IN TABLESPACE` 仍为桩经此门拒绝）。
  `CREATE TABLE form is not supported`（`OF type` 桩）不变。
- **`processCASbits` 文案修正**：第十五片镜像的
  `CHECK constraints cannot be DEFERRABLE` 修正为上游原文
  `CHECK constraints cannot be marked DEFERRABLE`（占位符同形：
  `{UNIQUE|PRIMARY KEY|EXCLUDE|FOREIGN KEY} constraints cannot be marked
  {NOT VALID|NO INHERIT|DEFERRABLE}`；第二十六片起约束触发器（CONSTRAINT
  TRIGGER）加入同形——上游对 TRIGGER 传 `valid = NULL` / `no_inherit =
  NULL` 时静默忽略 `NOT VALID` / `NO INHERIT`，本镜像沿用
  `process_cas_bits` 显式拒绝（`TRIGGER constraints cannot be marked
  {NOT VALID|NO INHERIT}`），不静默丢属性）。
- **`create_as_target`（CTAS 目标）补落位**：子规则
  （`table_access_method_clause`/`OnCommitOption`/`OptTableSpace`）转直译
  后，CTAS 目标的 `USING am`/`ON COMMIT …`/`TABLESPACE ts` 不再被拒绝臂
  拦截——`IntoClause` 的 `accessMethod`/`onCommit`/`tableSpaceName`
  字段落位（`tableSpaceName` 此前恒 `None`，本片补齐避免静默丢）；
  `CreateTableAsStmt` 的 unparse 对这些字段维持 unsupported 标记
  （CTAS 子句不在本片 canonical 面内）。

## D-43 PG 第二十三片（DML/utility 补充）：受控偏差与受控限制

- **`ViewStmt.recursive` 额外字段**：上游无递归视图标记——`CREATE
  RECURSIVE VIEW v (cols) AS query` 的语法糖由 `makeRecursiveViewSelect`
  改写为合成 `WITH RECURSIVE v (cols) AS query SELECT cols FROM v` 塞进
  `ViewStmt.query`（合成位置全 `-1`）。本镜像照抄该改写，另加
  `recursive: bool` 字段保留书写形态：canonical unparse 据此从合成 CTE
  抽回 `ctequery` 还原 `CREATE RECURSIVE VIEW` 书写文本（渲染合成文本
  时 `location = -1` 无法在 reparse 中复现，AST 位置同构会被破坏）。
  字段为 additive（带 `Default`），消费方 match 不受影响。
- **COPY 选项的 canonical 形态**：新旧两种书写语法在 AST 层统一为
  `DefElem` 列表（上游同构），书写形态不可区分，canonical unparse 统一
  按旧式语法渲染（`BINARY` 前缀/`CSV`/`DELIMITERS`/`NULL AS`/`HEADER`/
  `FREEZE`/`QUOTE AS`/`ESCAPE AS`/`FORCE QUOTE|NOT NULL|NULL`/`ENCODING`）。
  泛型裸写布尔选项（`WITH (HEADER)`，arg = NULL）与旧式 `HEADER`
  （arg = `makeBoolean(true)`）AST 不同但语义等价（上游
  transformCopyOptions 同把 NULL 当 true），canonical 化为旧式关键字——
  两种 AST 经 canonical 文本后收敛为旧式 AST。泛型显式字符串参数
  （`HEADER false`）、未知 defname、数值/嵌套列表参数等改写不出旧式语法
  的形态 unparse 输出 `/* unsupported: COPY option shape */`（不在
  canonical 面）。
- **RECURSIVE VIEW 的 CHECK OPTION 文案（第三十四片已撤销限制）**：
  上游对 recursive 视图的 `WITH CHECK OPTION` 有专属文案（`WITH CHECK
  OPTION not supported on recursive views`）。第三十四片起
  `opt_check_option` 直译，普通视图落 `ViewStmt.withCheckOption`；
  recursive 两臂在动作层按上游同文案、`@opt_check_option` span 拒绝。
  早期片“规则层统一文案、recursive 专属文案不可达”的口径已撤销。
- **MERGE 的 EXPLAIN/PREPARE 白名单未扩**：`ExplainStmt`/`PrepareStmt`
  的可解释/可预备白名单（Select/Insert/Update/Delete/DeclareCursor/
  Execute）本片未加入 `MergeStmt`（虽 MERGE 已转正）——`EXPLAIN MERGE
  …`/`PREPARE … AS MERGE …` 维持 `EXPLAIN|PREPARE of this statement form
  is not supported` 拒绝，PA8 后续片候选。
- **`CREATE TABLE … OF type` 的 `ofTypename.names`**：上游
  `makeTypeNameFromNameList` 产出 `makeTypeName(NameListToString(names))`
  ——`names` 是**单个点分字符串**（非名字列表）；本镜像逐字段照抄
  （`names = [String("s.typ")]`），消费方渲染按 `name_parts().join(".")`
  还原。

## D-45 PG 第三十二片（最终收尾）：XMLTABLE / ALTER 余项 / 内部 parser mode 口径

- **XMLTABLE 列选项语义错误的 span**：上游对 `only one DEFAULT value is
  allowed` / `only one PATH value per column is allowed` /
  `conflicting or redundant NULL / NOT NULL declarations for column "…"` /
  `unrecognized column option "…"` 用 `parser_errposition(defel->location)`
  ——`DefElem.location` 只存 token 起点的单个字节偏移。本镜像同样存该
  location，`yyerror` 的 span 以该偏移构造**零宽区间** `(loc, loc)`（与
  上游「单位置」语义对应）；保留选项名 `__pg__is_not_null` 的错误在
  `xmltable_column_option_el: IDENT b_expr` 规则层锚 `@1`（IDENT 全 token
  span）。消息逐字对齐上游。
- **XMLTABLE canonical 形态**：上游 `RangeTableFuncCol` 把列选项折叠为
  `colexpr` / `coldefexpr` / `is_not_null` 三个字段，顺序与显式 `NULL`
  载体丢失（显式 `NULL` 与缺省同为 `is_not_null=false`）。canonical unparse
  固定顺序 `colname type [PATH expr] [DEFAULT expr] [NOT NULL]`，显式 `NULL`
  省略；仅 canonical 文本参与 AST 同构断言。
- **`ALTER TABLE … ALL IN TABLESPACE` AST**：上游产出独立节点
  `AlterTableMoveAllStmt{orig_tablespacename, objtype, roles,
  new_tablespacename, nowait}`；本镜像按 PA8 AST 镜像口径新增同名节点
  （全字段，`Box` 承载），未复用 `AlterTableStmt`（后者字段
  `relation/cmds/objtype/missing_ok` 与 ALL IN TABLESPACE 无对应关系）。
  canonical `ALTER {TABLE|INDEX|MATERIALIZED VIEW} ALL IN TABLESPACE orig
  [OWNED BY roles] SET TABLESPACE new [NOWAIT]`。
- **`column_compression` / `ColumnDef.compression` 转正**：前片保留的
  `COLUMN COMPRESSION is not supported` 拒绝面在本片转直译（`COMPRESSION
  <mode>` 与 `COMPRESSION DEFAULT` → `"default"`），`columnDef` 落入
  `ColumnDef.compression`；canonical 与 `STORAGE DEFAULT` 同口径，将
  `default` 引号化为 `"default"`（词法层既有引号标识符 downcase 口径）。
- **内部 parser mode 显式拒绝**：`MODE_TYPE_NAME` / `MODE_PLPGSQL_EXPR` /
  `MODE_PLPGSQL_ASSIGN1..3` 及对应 `PLpgSQL_Expr` / `PLAssignStmt` /
  `plassign_target` 臂不在 SQL 文本词法流（`kwlist` 之外），本片转
  `yyerror + YYERROR` 精确拒绝（`type name parser mode is not supported` /
  `PL/pgSQL expression parser mode is not supported` / `PL/pgSQL assignment
  parser mode is not supported`），调用方 API 层面不支持 parser mode；
  `tests/pg_final32_pa8_roundtrip.rs` 用自定义 `YyLexer` 直接进入
  `parser_gen::yyparse` 断言消息/span。
- **`ALTER CONSTRAINT` 属性 canonical**：`Constraint` 仅存
  `deferrable/initdeferred` 两布尔（上游同）；canonical unparse 复用既有
  `append_deferrable` 口径（true 时渲染 `DEFERRABLE [INITIALLY DEFERRED]`，
  false 省略属性），重解析得到相同布尔字段。

## D-47 语义层契约与 `dendro-semantic` crate

- 跨仓契约：`dendro-ir::semantic`（`EntityDef`/`AggregateDef`/`ViewDef`/`ExtensionDef`/
  `BindingDef`/`PolicyDef`/`TypeDef`、`RecordVersioning = latest|pinned|inherit`、
  `SemanticCatalogSnapshot`、`SemanticProvider`、`ResolvedSemanticRelation`）；
  `Aggregate.root` 指向 Entity，不设独立 AggregateRoot 对象；owned 成员实体必须
  `inherit`。物理 `MetadataSnapshot`/`MetadataProvider` 不加入实体，不增加
  `RelationKind::Entity`。
- 新增 crate `dendro-semantic`（本仓 workspace 成员）：
  - `compile_directory` 严格解析 YAML/JSON 配置目录（`deny_unknown_fields`），拒绝
    raw SQL 字符串表达式（要求带 `op` 的结构化 IR 对象），并校验表达式 op schema、
    参数个数、字段引用作用域、粗粒度类型与派生/Binding 表达式环；链接/校验 Entity、
    Aggregate（单根/无环/owned 唯一/join/collection）、View、Extension（受控
    `extensible`、强追加、冲突硬错误、字段稳定 ID/owner、字段权限/索引 hint 规则、
    扩展内嵌 `policies` 需目标 `fieldPolicies` 且仅限本扩展字段/effect deny、
    View/Aggregate 扩展）、Binding（target/scope/字段覆盖/写计划）与 Policy，计算
    SHA-256 内容寻址 `snapshot_id`/`content_hash`。
  - 复合类型/字段组与复杂 JSON 路径：Type 内置类型清单/参数/引用/环校验；Bindings
    支持 `members` 递归映射 composite struct 成员到独立物理列/JSON 路径/join
    （完整覆盖、未知/缺失成员与 mix 语法 fail-closed），解析为
    `ResolvedSemanticColumn.members: ResolvedCompositeMember[]`；`member` 支持嵌套
    表达式与点分成员路径，lowering 沿复合成员树解析叶子物理列/合并 JSON 路径，
    中间 struct 成员、缺失成员、非 struct 字段 fail-closed；IR `parse_json_path`
    统一解析复杂 JSON key 路径（引号 key、JSON 转义/`\uXXXX`、数组下标/旧式数字段、
    `$` 前缀），emitter 按方言转义（PG 数组元素/MySQL·SQLite·DuckDB quoted member）。
  - Binding 通用关系计划：`joins` 定义可复用物理 join（relation/kind/on 多列等值
    条件），字段 `{ join, column, jsonPath? }` 经 IR `ResolvedColumnJoin` 进入 lowering；
    postpass 按实际引用懒插入 joined `std.scan` + `std.field`/`std.compare`/`std.logic`
    ON 条件 + `std.join`，共享 join 去重、alias 冲突规避、原 scan 使用替换为 join 结果
    保持 SSA dominance；emitter 发射标准 LEFT JOIN/JOIN；未使用 join 不发射；缺 join/
    重复 id/空 on/未知 kind/join+expr 等编译或解析 fail-closed。
  - 运行时策略：`SemanticAccessContext` 经 `RewriteContext::with_access_context` 注入；
    provider 将当前资源 Policy 附加到 `ResolvedSemanticRelation.policies`；lowering
    执行字段级权限（action/role 过滤、deny 优先、sensitive 默认拒绝并需 allow、
    扩展嵌入 deny policy、derived/嵌套引用与 wildcard 均 fail-closed）与行过滤
    condition 下推（allow→条件、deny→NOT(条件)、多条件 AND，合成为 `std.filter` 并
    替换 scan 使用保持 SSA dominance；支持 join/derived/JSON 字段条件）；read 投影
    `mask` 脱敏、DML/写入策略、原生 RLS attestation/PG 下推与显式 RLS 部署 DDL
    投影分别见 §10.7–§10.13 与后续条目。
  - 索引 provenance：`resolve_index_hints(snapshot, dialect, MetadataSnapshot)` 通过
    binding 映射 hint 字段到物理列，报告匹配物理索引的 origin/definition/sources/
    validity/readiness/predicate/columns，逻辑 `unique` hint 只有被 valid+ready 非
    partial 的物理唯一索引精确覆盖时才 `physical_unique_enforced=true`。
  - 快照兼容性：`check_snapshot_compatibility` 输出确定性 `CompatibilityReport`
    （compatible/breaking、code/object/message；字段/实体/聚合/视图/扩展/绑定/策略/
    类型/versioning 变更分类），`sync_snapshot` 激活不同快照前拒绝 breaking change
    （`semantic_compat`），候选快照仍可非激活发布；`build_migration_plan` 为 breaking
    变更生成确定性 upcast/backfill/rebind/policy 步骤（纯诊断、不执行、不生成 raw
    SQL），CLI `diff` / `migrate-plan` 提供门禁与计划诊断。
  - `SqlMetaStore` / `MetaPublishPlan`：版本化 meta schema（snapshot/active/entity/
    field/aggregate/member/view/extension/binding/policy/policy_field/type）DDL、纯发布
    计划与 `SemanticSqlExecutor` 执行接口；`sync_directory`/`sync_snapshot` 幂等同步 +
    激活指针 upsert（PG/SQLite/DuckDB `ON CONFLICT`、MySQL `ON DUPLICATE KEY UPDATE`）；
    `load_active_snapshot`/`load_snapshot` 从文档 JSON 恢复不可变快照。发布不修改任何
    业务表。
  - `InMemorySemanticProvider` 实现 `SemanticProvider`，存储位置独立于所连接数据库。
  - 事务化文件存储适配：`SemanticStorageAdapter`（无 DB driver，不依赖/不接入
    `dendro-gateway`）以内容寻址不可变快照文件 + 每 scope active/epoch 指针 +
    `txn/` 写前 journal + 原子 rename 提交点 + 单写者锁 + append-only
    `audit.jsonl` 实现 `sync_directory`/`sync_snapshot`/`activate_snapshot`/
    `load_active_snapshot`/`active_provider`/`list_scopes`/`list_snapshots`/
    `audit_log`；打开与每次操作先幂等回放已提交 journal（按 epoch/snapshot/txid
    去重），崩溃不丢已提交激活/不重复审计；快照读写重算 canonical hash 并校验
    `snap_<hash>`，篡改/损坏失败关闭；相同快照重同步幂等不推进 epoch，同 id 异 hash
    拒绝；同一声明目录在不同 scope 生成独立快照，active 隔离；激活前校验 scope 归属
    与 `semantic_compat`，breaking 拒绝且 active/epoch 不变；不执行任何业务表 DDL。
  - pinned 记录版本载体与 provider：IR 新增 `PinnedRecordVersion`（`object_id` 为
    `entity:`/`aggregate:`、`record_key`、`snapshot_id`、`content_hash`、可选
    `pinned_at`）与 `RecordVersionCarrier` 存储契约；`InMemorySemanticProvider` 保留
    按 `snapshot_id` 寻址的不可变历史快照，`SemanticStorageAdapter::active_provider`
    自动加载该 scope 的全部保留快照。`PinnedSemanticProvider` 校验 pin/snapshot/hash
    与 `versioning: pinned`，结构/绑定来自写时历史快照，policy 强制取当前 active
    快照（历史快照缺失、hash 不匹配、非 pinned 对象均 `semantic_pinned` fail-closed）。
  - SQL DML lowering/emit：`dendro_parse::parse_to_ssa` 的 SQLite 输入路径支持
    lower 单行 `INSERT`、单表 `UPDATE`、`DELETE` 到 `std.insert`/`std.update`/
    `std.delete`（`std.table` 承载物理 relation、`std.scan` 带语义属性与
    `semantic.dml_target`、`std.project` 承载 assignments/values SSA、`std.logic AND`
    合并 user predicate 与 write row policy condition）；语义目标字段经 Binding 映射到
    物理列并执行 write 字段策略（deny/sensitive allow/非 writable/expr-json-join 映射
    fail-closed），WHERE/assignment 引用的语义字段仍由 read 字段策略检查（敏感字段需
    allow），write row policy condition 注入 `std.update`/`std.delete` 的 WHERE 或
    `std.insert` 的过滤 input；`std.insert/update/delete` 带
    `semantic.object_id/snapshot_id/binding_id/object_kind/policy.row_filtered/
    policy.write_policy_checked` 属性。`emit_ir` 从 IR 发射 canonical SQL：INSERT
    无 row filter 时 `INSERT INTO ... VALUES (...)`，有 row filter 时
    `INSERT INTO ... SELECT cols FROM (SELECT expr AS col...) AS __dendro_insert WHERE
    <policy>`；UPDATE 输出 `UPDATE relation [AS alias] SET col = expr WHERE ...`；
    DELETE 输出 `DELETE FROM relation [AS alias] [WHERE ...]`；支持全部输出方言
    (pg/mysql/sqlite/duckdb)。minimal 范围外（多行 INSERT、INSERT SELECT、UPSERT/
    ON CONFLICT、RETURNING、WITH、VIEW DML、DML 注释/trivia、semantic insert 无列名、
    执行器/DB 端非标语法）显式 fail-closed。新增
    `tests/semantic_dml_lowering.rs`、`spec/dml-lowering.allium` 与
    `tests/spec_dml_lowering.rs`。
  - 写入/DML 策略最小闭环：`SemanticDmlExecutor`（`dendro-semantic/src/dml.rs`）
    对参考行集执行 INSERT/UPDATE/DELETE：字段写入先校验存在/非 derived/writable 与
    write 字段策略（deny 优先，sensitive 无 allow 拒绝），INSERT 校验必填/非空与
    write 行策略（WITH CHECK）；UPDATE 先对 assignment 字段写策略、predicate 引用字段
    执行 read 字段策略（敏感字段需显式 allow），匹配行按 write 行策略过滤（skipped），
    候选行违反 write 行策略时整条 UPDATE 原子失败不改存储；DELETE 同样执行 predicate
    read 字段策略与 write 行策略过滤；所有操作返回 `DmlExecutionResult` 与
    `DmlPolicyDecision`（kind/target/allowed/matched/affected/skipped/denied_fields/
    reasons），binding/physical relation 元数据随结果记录；未知/不可写字段、
    无效目标、缺必填字段显式 fail-closed；不执行 raw SQL/DML DDL。新增
    `dendro-semantic/tests/dml.rs`、`spec/dml-policy.allium` 与
    `tests/spec_dml_policy.rs`。
  - 业务对象 / 扩展包层：新增文本声明 kind `Package`/`ExtensionTable`/`Rule`/`Action`：
    `PackageDef` 管理版本/namespace/dependency（版本匹配、循环/缺失依赖 fail-closed）、
    对象引用所有权唯一（跨 package 重复引用冲突）、分组 extension/view/binding/policy/
    type/extensionTable/rule/action；`ExtensionTableDef` 为逻辑扩展表，物理映射仅经
    Binding `target: extension_table:<id>`，`resolve_extension_table` 返回字段级物理
    列与 provenance（无绑定保留逻辑 schema）；`SemanticRuleDef`（target entity/
    aggregate/view、when?、布尔 condition、severity、message、actions）与
    `SemanticActionDef`/`ActionEffect`（`reject`/`set_field`/`emit_event` 声明式闭合，
    无 raw SQL/副作用）经 expr catalog 作用域/布尔/可赋值校验，rule 引用 action 与
    目标 root 一致性编译期检查。运行时 `PackageRuntime` 提供 `evaluate`（按 package
    规则顺序求值、violation 触发声明式 action、`set_field` 更新工作记录、error/reject
    阻断）与 `execute_action`/`extension_table` 解析；meta store 新增 package/
    extension_table/rule/action 表及发布行；compat 对 package/版本/extension table/
    rule/action 增删改做 deterministic 分类。新增 `dendro-semantic/tests/package.rs`、
    `spec/package-layer.allium`、`tests/spec_package_layer.rs`。
  - 字段脱敏/掩码与原生 RLS 车道矩阵：`PolicyDef` 增加可选
    `mask: Option<FieldMaskDef>`（`redact`/`partial`，默认替换 `"***"`/`"*"`）与
    `lane: Option<RlsLane>`（`semantic_filter` 默认 | `native_rls`）；`compile_policy`
    校验 mask 仅用于 allow + 非空 fields + read/空 actions、redact 不接受前缀/后缀、
    partial 需 keep_prefix/keep_suffix > 0、replacement 1..=64 字符，native_rls 需
    行 condition。运行时 `dendro-semantic/src/masking.rs` 提供
    `mask_for_policies`/`apply_mask_value`/`apply_read_masks`（确定性 policy id 顺序、
    NULL 保持 NULL、短值退化为 replacement、返回 `FieldMaskApplication` provenance）；
    `DraftManager` 的 draft/committed BO View 读取应用 read mask 并返回
    `DraftViewRow.masks`。parser lowering 在非 wildcard/非 DML 的 `std.project` 上
    递归重写投影表达式应用 mask（`SUBSTR`/`LENGTH`/`CONCAT`，SQLite `||`），注入
    `semantic.mask_len`/`semantic.mask.i.{field_id,policy_id,kind}`，WHERE/过滤谓词
    与 `semantic.dml_projection` 保持未脱敏；IR `rls_lane_matrix`/`resolve_rls_lane`
    声明 PG 唯一 `native_row_security`、全方言 `semantic_filter` 默认，非 PG native
    请求 unsupported，PG native 无 attestation 失败关闭；parser 对适用 native_rls
    policy 显式报错拒绝合成 `std.filter`。新增 `tests/semantic_masking.rs`、
    `dendro-semantic/tests/masking.rs`、`spec/masking-rls.allium` 与
    `tests/spec_masking_rls.rs`。
  - 原生 RLS 显式 attestation 与强制下推执行闭环：IR 新增
    `NativeRlsAttestation { dialect, policies, relations, provenance }`（`policies`
    非空且逐项命名 policy；`relations` 空覆盖该方言下命名 policy 的全部物理关系，非空
    大小写不敏感精确匹配 `schema.table`/`table`）与
    `resolve_policy_rls_lane(dialect, policy, physical_relation, attestation)`：非 PG
    native 请求先 fail-closed unsupported；PG 必须提供 attestation，其 dialect 必须等于
    输出 dialect 且覆盖 policy id 与物理关系；`semantic_filter` policy 不受影响。
    `RewriteContext` 新增 `native_rls_attestation` 与 `with_native_rls_attestation`。
    parser lowering 将输出 dialect 传入语义 postpass：PG attest 的 `native_rls` read
    policy 不再合成语义 `std.filter`、不为其 condition 单独引入 join，并在 `std.scan`
    写入 `semantic.policy.native_rls=true`、`pg.rls.native/lane/policy_len`、
    `pg.rls.policy.{i}`/`.action`/`.relation`/`.enforced` 与
    `pg.rls.attestation.dialect/provenance.*`；混合 `semantic_filter` policy 仍保留
    `std.filter`；DML attest 的 native write policy 跳过语义写行过滤
    （`semantic.policy.row_filtered=false`）并复制 `pg.rls.*` 到 `std.insert`/
    `std.update`/`std.delete`。`SemanticDmlExecutor::with_native_rls_attestation`
    执行同一门禁（非 PG/缺失/不覆盖返回 `semantic_dml_rls` fail-closed），参考内存
    执行器通过后仍保留语义条件求值。新增 `tests/semantic_native_rls.rs`、
    `dendro-semantic/tests/native_rls.rs` 并扩展 `spec/masking-rls.allium` 与 IR
    `spec/semantic.allium`/`tests/semantic_contract.rs`。
  - View collection 展开/交叉集合查询与 OQL/policy audit：
    `ResolvedSemanticCollection` 增加 `parent_columns` 与
    `columns: ResolvedSemanticCollectionColumn[]`（纯物理成员字段、sensitive/writable/
    extension provenance）；`ResolvedColumnKind` 增加 `Collection`；View select
    `<collection>.*` / `<collection>.<field>` 在 aggregate 目标展开为带
    `ResolvedColumnJoin { join_id: "collection:<name>", relation, kind: left, on }`
    的列（`as` 在 wildcard 上作 `<alias>_<field>` 前缀、在单字段上作输出名；
    `exclude` 移除展开字段；输出名冲突编译/解析均 fail-closed）；多 collection
    生成确定性 LEFT JOIN 链，支持交叉集合查询与多 correlated `count`；
    `parse_oql_to_ssa` 新增方言中立 OQL 入口（`ParsedOql`），语义-only 目标
    （不回退物理 metadata）、标准 SSA 表达式/投影/过滤/排序/limit、复用字段映射/
    Policy/RLS/脱敏 postpass，函数/子查询等不支持构造与语法错误 fail-closed；
    `build_policy_audit_matrix`/`PolicyAuditMatrix`/`PolicyAuditEntry` 输出 policy ×
    semantic_filter/native_rls/mask/condition/field/fail_closed 审计矩阵，新增 CLI
    `policy-audit`（`--attest-policy`/`--attest-relation`，fail-closed 条目非零退出）。
    新增 `tests/view_collection_expansion.rs`、`tests/oql_lowering.rs`、
    `dendro-semantic/tests/policy_audit.rs`、`spec/view-collection.allium`、
    `spec/oql.allium`、`spec/policy-audit.allium` 及对应 spec tests。
  - 多跳 Binding join 链与嵌套 aggregate collection 关系展开：
    `BindingJoinDef`/`ResolvedColumnJoin` 增加可选 `parent`（null=base relation，
    否则引用同 Binding 前序 join）；compile 校验 unknown parent/self parent/parent
    cycle（`semantic_binding` fail-closed）；lowering 对 required join 递归补齐祖先并
    按确定性拓扑序（父先子、同层 join id 排序）插入 `std.join`，无 parent 的 ON 左列
    用 base scan prefix、有 parent 用父 join alias；`ResolvedSemanticCollection` 增加
    `hops: ResolvedCollectionHop[]`（root→member 每跳 collection/member_entity/
    binding/relation/member_columns/parent_fields/parent_columns），resolver 支持非
    root parent member 递归解析（缺失 member binding/父绑定/join 非纯物理列/成员父不存在/
    parent cycle fail-closed）；View 展开字段增加 `join_chain: ResolvedColumnJoin[]`
    （collection hop parent 链），lowering/发射生成多跳 LEFT JOIN；`std.collection_count`
    多跳携带 hop relation/alias/member/parent 列属性并由 emitter 发射
    `(SELECT COUNT(*) FROM hop0 JOIN hop1 ON ... WHERE root keys)`；新增
    `tests/multihop_join_aggregate.rs`、`spec/join-multihop.allium` 与
    `tests/spec_join_multihop.rs`。
  - 运行时 Binding scope 解析与多租户隔离：IR 新增 `SemanticScopeContext { dialect,
    deployment?, tenant? }` 与 `BindingScope::{matches_scope, specificity}`；
    `SemanticCatalogSnapshot::binding_for_entity_in_scope` 按完整 scope 匹配并取最高
    specificity，平局 `ambiguous semantic bindings`/缺绑定 fail-closed；新增
    `resolve_relation_in_scope`/`resolve_relation_in_scope_with_policy_snapshot`，
    `SemanticProvider::resolve_relation_in_scope` 及 `PinnedSemanticProvider` 覆盖；
    Entity/View/collection/member/索引 hint 解析全部贯穿 scope；`ResolvedSemanticRelation.
    binding_scope` 与 lowering `std.scan` `semantic.binding_scope.{dialect,deployment,
    tenant}` provenance；`RewriteContext.scope` + `with_scope` 注入并由
    `parse_to_ssa`/`parse_oql_to_ssa` 使用，scope.dialect 与 output_dialect 不一致
    fail-closed；新增 `tests/binding_scope_resolution.rs`、
    `spec/binding-scope.allium` 与 `tests/spec_binding_scope.rs`。
  - JSON Schema 与声明自动化对齐：新增 `dendro-semantic/src/schema.rs`：
    `declaration_json_schema()` 生成 draft 2020-12 声明 schema（envelope API version
    const、11 类文档 `oneOf`、严格 `additionalProperties:false`、serde rename/alias
    属性覆盖），`snapshot_json_schema()` 生成快照顶层结构 schema；内置无第三方依赖的
    JSON Schema 子集验证器（`$ref/type/enum/const/required/properties/
    additionalProperties/items/oneOf/anyOf/allOf/minLength/minimum/minItems`）与
    `validate_declaration`/`validate_snapshot_document`/`validate_json_schema`；
    `parse_record` 在 serde 前执行声明 schema 校验（失败为 `semantic_parse`），表达式/
    write-plan 语义域仍由语义表达式编译器保持 `semantic_expr` 诊断；`schema
    --json-schema [--snapshot]` CLI 输出声明/快照 schema；新增
    `dendro-semantic/tests/json_schema.rs`（全 kind 正例、结构错误反例、快照 schema、
    原始 `Raw*` struct 字段含 serde rename/alias 与 `$defs` properties 精确漂移检查）
    与 `spec/declaration-schema.allium`/`tests/spec_declaration_schema.rs`。
  - 扩展生命周期/tombstone 与字段组：IR `ExtensionDef` 增加
    `lifecycle: ExtensionLifecycle`、`field_lifecycle: Vec<ExtensionFieldLifecycle>`
    （field_id/lifecycle/replaced_by/reason）与 `field_groups:
    Vec<ExtensionFieldGroup>`；`ResolvedSemanticColumn.deprecated` 与
    `ResolvedSemanticRelation.field_groups: Vec<ResolvedFieldGroup>` 向 lowering/
    provider 暴露 provenance；`ExtensionDef::{is_tombstoned,field_lifecycle_state,
    is_field_deprecated,tombstone_for}` 门禁；编译器解析 `lifecycle`/`reason`/
    `replacedBy`/`fieldGroups`（仅 Extension 字段允许生命周期字段；非法值/active
    携带 reason|replacedBy/自替换/未知 replacedBy/重复组/跨组重复成员/未知或
    tombstoned 组字段均 `semantic_extension` fail-closed）；tombstoned 字段从活动
    `fields` 移除并保留 tombstone 记录，扩展级 tombstoned 清空 fields/expose/members/
    groups 并跳过内嵌 policies（历史快照继续解释）；deprecated 保留解析并设置
    deprecated provenance；兼容性新增 `extension_deprecated|reactivated|tombstoned|
    lifecycle_changed` 与 `extension_field_deprecated|reactivated|tombstoned`、
    `extension_field_group_added|removed|changed`（tombstone/组变更 breaking 进入
    migration plan）；lowering `std.scan` 新增 `semantic.field.{i}.deprecated` 与
    `semantic.field_group_len`/`semantic.field_group.{i}.*` 属性；新增
    `dendro-semantic/tests/extension_lifecycle.rs`、`tests/extension_lifecycle.rs`、
    `spec/extension-lifecycle.allium` 与 `tests/spec_extension_lifecycle.rs`。
  - 多对多 collection 聚合/去重与大结果集下推：IR 新增 `std.collection_aggregate`
    （keys 操作数 + function/field/distinct/hop 属性）与 `std.derived_aggregate`
    （plan 结果，GROUP BY 派生表）并注册 caps/`logical.allium` 不变量；语义表达式
    新增 `sum`/`avg`/`min`/`max`/`count_distinct`（必需 `input: collection` 与成员
    `field`，可选 `distinct`，编译校验成员字段类型/归属/collection 存在性）；lowering
    复用 collection relation helper 生成 `std.collection_aggregate`，emitter 发射
    correlated `SUM/AVG/MIN/MAX/COUNT(DISTINCT)`（sum/count_distinct 空集合 0 语义）
    并支持多跳 hop JOIN；新增 `apply_many_to_many_dedup`（仅根字段投影的 collection
    join 查询设置 `semantic.dedup` -> `SELECT DISTINCT`，保留 collection 投影展开）；
    新增 `apply_large_result_aggregate_pushdown`（单 root scan、无既有 join、分页或
    rows>=1000 统计时把 count/aggregate 重写为 `std.derived_aggregate` +
    `LEFT JOIN (SELECT ... GROUP BY ...)`，count/sum/count_distinct 外包
    COALESCE(...,0)，记录 `cost.aggregate_pushdown.*` provenance；不满足条件保留
    correlated 形式）；新增 `tests/collection_aggregates_pushdown.rs`、
    `spec/collection-aggregate.allium` 与 `tests/spec_collection_aggregate.rs`。
  - `IndexHintProvenance` 驱动的代价索引选择与下推：IR 新增
    `src/semantic_index.rs`（`PhysicalIndexProvenance` 增加 `provenance`/
    `allows_rewrite`，新增 `physical_unique_enforced` 等完整 `IndexHintProvenance`
    解析，支持 `MetadataSnapshot` 与 `MetaProvider`；rich `RelationMetadata` 优先、
    compact `TableDef.indexes` 回退）；`dendro-semantic` 改为兼容包装并导出
    provider 入口；`dendro-parse` 新增 `apply_index_selection`（PG/MySQL/SQLite/OQL
    调用点）：语义 scan 解析活跃快照 hints 后写入 `semantic.index_hints` JSON attr，
    从 `std.filter` 提取 AND 合取等值/范围/`IN`/`BETWEEN` 谓词列，仅考虑
    `allows_rewrite && valid && ready && !partial && expression_keys.is_empty()`
    的 matched physical indexes，按 `CostModel::index_scan_cost`（NDV/histogram
    选择率）与 `scan_cost` 比较选择最低成本索引（确定性 tie-break，不改善则不选），
    写入 `cost.index.selected/name/relation/method/unique/primary/provenance/key.*/
    prefix.*/candidates/selectivity/estimated_rows/estimated_cost/scan_cost/reason/
    pushdown/pushdown_style`；emitter 对 MySQL 输出 `USE INDEX (idx)`、SQLite 输出
    `INDEXED BY idx`，PG/DuckDB 保留 annotation；逻辑/未验证/partial/表达式索引与
    OR 谓词 fail-closed 不下推；新增 `tests/index_selection.rs`、
    `spec/index-selection.allium` 与 `tests/spec_index_selection.rs`。
  - 语义快照 breaking-change 显式 upcast/migration 执行器：
    `dendro-semantic/src/migration.rs` 提供 `MigrationAction`（`MigrationActionKind`
    对应既有 `MigrationStep.kind`）、`MigrationRecord`、`MigrationOutcome` 与
    `MigrationExecutionReceipt`；`execute_migration(previous, next, actions, records)`
    要求每个 breaking step 恰好被一个 object/code/kind 匹配的显式动作覆盖（缺失/
    重复/额外/未知/缺 expression/兼容快照携带动作均 `semantic_migration` fail-closed；
    `upcast_field|backfill_field|backfill_null_values|recompute_field|upcast_type`
    必须携带结构化 `SemanticExpr`），在参考记录上解释 `literal/field/算术/concat/
    比较/逻辑/upper/lower/abs/coalesce/cast` 表达式（不支持 op/类型失败/除零为
    `semantic_migration_expr`），支持 entity/extension 字段 upcast、null backfill、
    重算、retire/alias/target 迁移、`establish_version_baseline` 更新记录
    `snapshot_id`、extension retire 回收字段与 policy/binding/constraint/type/manual
    显式确认；输出按 `(entity, record_key)` 稳定排序并校验目标快照字段集/必填约束
    （`semantic_migration_validation`）；生成 SHA-256 `output_digest` 与 step 覆盖
    receipt；`validate_migration_receipt` 校验 snapshot id/hash/compatibility/step
    集合与 digest 形状。`SqlMetaStore` 新增 `sync_snapshot_with_migration`/
    `sync_directory_with_migration`，`SemanticStorageAdapter` 新增
    `sync_snapshot_with_migration`/`sync_directory_with_migration`/
    `activate_snapshot_with_migration`，仅在校验通过的 receipt 存在时允许覆盖
    breaking 门禁（无 receipt 仍 `semantic_compat`，伪造/不匹配 receipt
    `semantic_migration`，激活审计 action 为 `publish_activate_migrated`/
    `activate_migrated`）；CLI 新增 `migrate-execute <prev> <next> <actions.json>
    <records.json>`；新增 `dendro-semantic/tests/migration_executor.rs`、
    扩展 `dendro-semantic/tests/semantic.rs` 与 `dendro-semantic/tests/cli.rs`、
    `spec/semantic-migration.allium` 与 `tests/spec_semantic_migration.rs`。
  - 数据库原生 RLS 显式部署 DDL 投影：IR 新增 `RlsDeploymentPlan`/
    `RlsDeploymentTable`/`RlsDeploymentStatement`/`RlsDeploymentCommand`/
    `RlsDeploymentMode` 结构化契约及 `spec/semantic.allium` 规则；
    `dendro-semantic` 新增 `snapshot_id`、per relation permissive baseline、
    restrictive read/write policy 语句与显式 `SemanticSqlExecutor` 执行入口；
    `dendro-semantic/src/rls_deployment.rs` 提供
    `plan_rls_deployment(snapshot, dialect, RlsDeploymentOptions)` 与
    `execute_rls_deployment`：仅 PG、仅 `lane: native_rls` entity/aggregate root
    row policy，read→SELECT、write→INSERT/UPDATE/DELETE、空/双 action→ALL，
    roles 为空→PUBLIC，deny 条件包 `NOT`，默认 `force_row_security=true`，默认
    `semantic_filter` 与 mask 不进入 DDL；非 PG/view 目标/未知资源/无 condition
    均 `semantic_rls_deployment` fail-closed；编译/发布/激活/sync 不隐式执行 DDL。
    `dendro-parse` 新增 `render_rls_deployment_sql(plan, snapshot)`：校验 snapshot
    id/唯一 policy 名/63 字节 PG 标识符/USING-WITH CHECK 与 command 组合/source
    policy lane/表-语句一致性，经语义条件 lowerer 映射物理列/派生/JSON 路径后渲染
    幂等 `ALTER TABLE ... ENABLE/FORCE ROW LEVEL SECURITY`、`DROP POLICY IF EXISTS`、
    `CREATE POLICY ... AS ... FOR ... TO ... USING/WITH CHECK`；新增
    `tests/rls_deployment.rs`、`dendro-semantic/tests/rls_deployment.rs`、
    `spec/rls-deployment.allium` 与 `tests/spec_rls_deployment.rs`。
  - BO View draft / 聚合实例事务：`dendro-semantic/src/draft.rs` 提供
    `DraftManager` 与 `CommittedAggregateRecord`：`begin_aggregate_draft` 固定单
    聚合实例（aggregate/root key/snapshot/revision/member_entities）并拒绝同实例并发
    活跃 draft；生命周期 `Open → Validated → Committed` 或 `Open/Validated →
    Discarded`，非法状态/终态操作 fail-closed；`set_root_field`/
    `set_member_field`/`remove_member` 限定在 root+owned member 边界内，验证/提交重放
    write 字段/行策略、必填字段检查与成员 join 与 root 父键一致性，commit 原子替换
    root+members 并递增 revision，discard 不改 committed；`read_draft_bo_view`/
    `read_committed_bo_view` 以 read 字段策略（敏感需 allow、deny 优先）与 read 行策略
    （不可见返回空）读取 BO View，draft overlay 与 committed 隔离；新增
    `dendro-semantic/tests/draft.rs`、`spec/draft-transaction.allium` 与
    `tests/spec_draft_transaction.rs`。
  - Entity/View 统计与代价感知改写：`resolve_scan` 从 `RewriteContext.observability`
    读取 `ResolvedSemanticRelation::statistics`（`ResolvedSemanticStatistics` 含
    snapshot/object/kind/physical runtime/observability_epoch/estimated+live rows/
    freshness/stale/usable/source），写入 `std.scan` 的 `semantic.stats.*` 属性；缺失
    观测 `usable=false`、无 schema 绑定可匹配唯一 `schema.table` 观测；陈旧度使用
    `RewriteContext.stats_staleness_threshold`（默认 0.25，可 builder 配置）。
    `apply_cost_aware_rewrites` 仅对两侧均为直接 `std.scan` 的 `kind=inner` join 生效，
    在两侧可用/非 stale/同 epoch/行估计齐全且右表严格更小时交换左右输入，并记录
    `cost.rewritten/reason/before_*/after_*/nested_loop_*/stats_epoch` 属性；wildcard
    投影（`SELECT *` 列序可观察）、outer join、缺/陈旧/不可用/不同 epoch 统计及非更小
    右表均 fail-closed 保持原序；SQLite/PG/MySQL lowering 共享该 pass（DuckDB 兼容
    子集走 SQLite lowering）。新增 `tests/cost_aware_rewrite.rs` 与
    `spec/cost-rewrite.allium`/`tests/spec_cost_rewrite.rs`。
  - optimizer provenance 安全门禁：`dendro_ir::meta::ConstraintProvenance`
    （`physical_enforced` / `inherited` / `logical`）与 `RewriteProvenanceGate`；
    `resolve_index_hints` 的 `physical_unique_enforced` 同样经
    `RelationMetadata::index_provenance` 门禁，文件/逻辑来源即使索引记录声称
    unique+valid+ready 也不会被标记为物理强制；
    `RelationMetadata::{constraint_provenance,index_provenance}` 分类并要求 introspect
    来源、本地非继承、enforced+validated、valid+ready、非 partial、非表达式键列；
    `RelationMetadata::to_table_def` 写入 `primary_key_provenance`、`UniqueConstraint`/
    `IndexDef.provenance`，缺省/旧序列化为 `logical`；`TableDef::{rewrite_safe_unique_keys,
    has_rewrite_safe_unique_key}` 作为 SQLite lowering 的 DISTINCT 消除与 LEFT JOIN
    消除唯一门禁（逻辑声明/继承/partial/invalid/表达式索引一律保留原计划），并修正
    wildcard DISTINCT 需存在安全唯一键才可消除。
  - aggregate `inherit` 门禁：SQL 直接解析到 `versioning: inherit` 的 owned 成员实体
    或继承实体 target 的视图时，因缺少聚合上下文而 fail-closed（报错要求 aggregate
    context）；聚合 root/view 与集合计数路径不受影响。
  - 共享 CLI：`dendro-semantic` binary 与新增 `dendro-cli` workspace crate 共享
    `dendro_semantic::cli::run`，在既有 `check`/`show`/`plan`/`diff`/`migrate-plan`/
    `schema` 外增加 `sync`/`active`/`load`/`activate`/`scopes`/`snapshots`/`audit` 与
    `policy-audit`；`--store` 默认回退 `DENDRO_SEMANTIC_STORE`；`load` 输出 active
    快照文档。
- `dendro-parse` 集成：`RewriteContext` 增加可选 `semantic`（`with_semantic` /
  `with_observability_and_semantic` / `with_semantic_provider`）；公开入口为方言中立的
  `dendro_parse::parse_to_ssa(sql, input_dialect, output_dialect, context: Option<&RewriteContext>)`
  → `ParsedSsa { module, root, input_dialect, output_dialect, emit_sql(), emit_exact_sql() }`；
  `input_dialect` 选择解析/lowering 前端，`output_dialect` 选择后端数据库方言（语义绑定
  scope 与默认 emit 目标）。`parse_sqlite_to_ssa_with_context` 及 PG/MySQL/DuckDB 的
  contextual lowering 入口均为 crate 内部 `pub(crate)`（不新增 dialect 命名的公开 API）；
  SQLite/PG/MySQL lowering
  的 `FROM` 表名解析先查物理 `MetaProvider::table`，命中则物理优先；未命中时调用
  `SemanticProvider::resolve_relation` 解析实体/视图，将 `std.scan` 改写到绑定物理
  relation（带 schema 限定渲染）、设置 alias 保持限定列可解析，并附加
  `semantic.snapshot_id/object_id/object_kind/binding_id/versioning/field.*` IR 属性；
  后处理 pass 将 `std.field` 映射到绑定物理列并记录 `semantic.field_id` /
  `semantic.physical_column`；派生字段、Binding `expr` 与 `column + jsonPath`/
  `members` 复合字段展开为标准 IR 表达式 op（算术/比较/逻辑/字符串函数/coalesce/
  cast/json_get/member/嵌套派生引用），`member` 沿复合成员树解析多列/嵌套 struct
  叶子并合并前缀/复杂 JSON 路径；`std.json_get` 按目标方言对 `parse_json_path`
  路径安全转义发射（PG `#>>` 数组元素转义、SQLite/MySQL/DuckDB JSON extract）；
  生成 op 插入在消费者之前以保持 SSA dominance；缺失值来源、未知/缺失成员与非法
  JSON 路径显式失败关闭；View `count/collection` 通过 aggregate member
  binding 解析 member relation/join 物理列并展开为 `std.collection_count`；嵌套
  aggregate member 通过 `ResolvedCollectionHop` root→member 多跳路径解析，View 展开
  字段带 `join_chain` 多跳 LEFT JOIN，多跳 count emitter 发射 JOIN 链 correlated
  `(SELECT COUNT(*) FROM hop0 JOIN hop1 ... WHERE root keys)`；Binding `joins` 支持
  `parent` 多跳 join 链，lowering 拓扑排序补齐祖先 join 并以父 alias 限定 ON，emitter
  发射标准 JOIN 链；缺 member binding、非物理 join 字段、非成员 parent/环或 parent
  非法均显式 fail-closed；无 provider 时保持原行为。语义实体存在但缺当前 dialect 绑定时 `resolve_relation` 报错，不静默回退为
  未解析表名。
- 测试：`dendro-semantic/tests/semantic.rs`（目录编译/解析/扩展冲突/版本继承/
  publish plan/幂等 DB 同步/扩展 Aggregate+View/写计划校验/表达式 schema·作用域·
  类型·环校验）；`dendro-semantic/tests/storage.rs`（发布/激活/加载/审计/幂等重同步、
  breaking 门禁、兼容升级 epoch、历史快照、多 scope/tenant 隔离）、`tests/cli.rs`
  （CLI 同步/激活/scope/workflow）与 `dendro-cli/tests/cli.rs`；`tests/semantic_resolution.rs`
  （SQLite/PG/MySQL 语义回退、列映射、视图解析、物理表优先、派生/绑定表达式 lowering、
  布尔嵌套派生、无 provider 兼容）；`tests/provenance_rewrite_gate.rs`（物理强制 vs
  逻辑/继承 provenance 的 DISTINCT/JOIN 消除门禁）、`tests/semantic_pinned_provider.rs`
  （pinned 历史绑定 + 当前策略、hash/版本化门禁）、`tests/semantic_inherit_gate.rs`
  （直接解析 inherit 成员 fail-closed，aggregate root view 正常解析）；`tests/semantic_masking.rs`
  （投影脱敏/嵌套表达式/WHERE 不脱敏/多输出方言/非法 mask 与 lane 编译/原生 RLS
  fail-closed）、`dendro-semantic/tests/masking.rs`（值脱敏/运行时 provenance/draft
  与 committed BO View 脱敏隔离）、`tests/semantic_native_rls.rs`（PG attestation
  SELECT/DML 下推、语义过滤器混合、无/错/空 attestation 与非 PG 方言 fail-closed）、
  `dendro-semantic/tests/native_rls.rs`（执行器 attestation 门禁与语义防御性求值）、
  `tests/rls_deployment.rs`（RLS 部署 plan/render/执行契约、物理列映射、roles/
  PUBLIC、标识符转义与非 PG/不匹配/非法计划 fail-closed）、
  `dendro-semantic/tests/rls_deployment.rs`（planner 结构化语句/baseline/action
  展开、非 PG/view fail-closed、显式执行契约）、
  `dendro-semantic/tests/migration_executor.rs`（显式 upcast/backfill/version
  baseline/policy review 执行、确定性输出/affected 计数/receipt 校验、兼容快照与
  缺失/重复/未知/错误 kind/非法表达式/null 校验 fail-closed、storage 激活 receipt
  门禁与审计 action）、`dendro-semantic/tests/semantic.rs`（meta store
  `sync_snapshot_with_migration` 显式 receipt 激活与伪造 receipt 拒绝）、
  `tests/index_selection.rs`（PG 代价选择/provenance/scan attrs、SQLite `INDEXED BY`
  与 MySQL `USE INDEX` 下推、前缀/平局选择、逻辑/未验证/partial 索引与 OR 谓词
  fail-closed、compact TableDef fallback）、`tests/collection_aggregates_pushdown.rs`
  （collection sum/avg/min/max/count_distinct 与 distinct 表达式编译/lowering/发射、
  非法表达式 fail-closed、多对多根投影 DISTINCT 去重与 collection 投影保持、
  分页与 5000 行统计触发 grouped LEFT JOIN 下推并保留无统计 correlated 形态）、
  `dendro-semantic/tests/extension_lifecycle.rs`（字段/扩展 deprecation 与 tombstone
  过滤、fieldGroups 校验、兼容性/迁移诊断、扩展策略清理、非法生命周期/组 fail-closed）、
  `tests/extension_lifecycle.rs`（deprecated/field_group scan provenance 属性）、
  `dendro-semantic/tests/json_schema.rs`（声明/快照 JSON Schema 校验与 Raw 结构字段
  漂移自动对齐）、`tests/binding_scope_resolution.rs`（deployment/tenant Binding
  specificity/回退/平局歧义/缺绑定 fail-closed、lowering scope 与 provenance/dialect
  校验）；
  `tests/view_collection_expansion.rs`（collection 展开、多列 join、chained LEFT JOIN、
  count/交叉集合与冲突 fail-closed）、`tests/oql_lowering.rs`（OQL 语法/SSA lowering、
  collection/Policy 复用与错误诊断）、`tests/composite_json_paths.rs`（复合多列/嵌套
  成员、复杂 JSON key 路径方言发射与验证 fail-closed）、
  `dendro-semantic/tests/policy_audit.rs`（审计矩阵 API/CLI 门禁）、
  `tests/multihop_join_aggregate.rs`（多跳 Binding join 链拓扑/父 alias、嵌套
  aggregate collection 多跳展开与 count、parent 校验 fail-closed）；`tests/semantic_storage_e2e.rs`（声明目录 →
  storage active provider → `parse_to_ssa` 映射、无激活发布保持旧 active、兼容升级
  切换、历史快照、scope 隔离、重开恢复）。
  - M1 事务/写入/并发/版本载体最小闭环：IR 新增 `AggregateMutationKind`
    (`upsert|delete`)、`AggregateWriteRequest`、`AggregateWriteReceipt`、
    `OutboxEvent` 及 `spec/semantic.allium` 对应实体/规则；
    `SemanticSqlExecutor` 新增默认 fail-closed 事务/savepoint 钩子
    (`begin_transaction`/`commit_transaction`/`rollback_transaction`/
    `create_savepoint`/`rollback_to_savepoint`/`release_savepoint`，未实现返回
    `semantic_tx_unsupported`)；新增 `dendro-semantic/src/transaction.rs`：
    `SemanticTransaction` RAII 事务适配器（显式 commit/rollback、Drop 自动回滚、
    savepoint 名非空校验）与 `FileRecordVersionStore` 持久化
    `RecordVersionCarrier`（atomic temp+fsync+rename sidecar JSON、pin 幂等/冲突
    fail-closed、unpin、重开恢复、损坏/重复冲突 open fail-closed）；新增
    `dendro-semantic/src/aggregate_write.rs`：`AggregateWriteRuntime` 在单原子提交点
    前完成 aggregate 存在性、owned member 边界、root/member join 一致性、unknown/
    非可写字段、write 字段/行策略、必填/null 校验，支持乐观并发 revision CAS、
    幂等 key+请求 digest 重放/冲突、删除级联与 revision 推进、确定性 outbox 事件
    同事务提交，任一失败不改动 records/revisions/idempotency/outbox；新增
    `dendro-semantic/tests/aggregate_write.rs`、`spec/transaction-write.allium` 与
    `tests/spec_transaction_write.rs`；文档同步更新
    `dendro-semantic/docs/SEMANTIC-YAML-SPEC.md §10.15` 与 `README.md`。
  - 多表/upsert/merge Binding 写计划 lowering 与显式事务执行：IR 新增
    `BindingWriteOp`、`BindingWriteStep`、`BindingWritePlan`（自定义兼容旧单步
    `{op,relation,keys}` deserialization，序列化规范化为 `{steps:[...]}`）与
    `BindingWriteRequest { target, binding_id?, key, values }`，`BindingDef.write`
    升级为类型化 `BindingWritePlan`；`spec/semantic.allium` 同步实体/规则。
    `dendro-semantic/src/expr.rs`/`compile.rs` 解析并规范化多步计划（最多 32 步；
    每步 op insert/update/delete/upsert/merge、可选 base/join relation、keys、
    conflict_keys/conflict/conflictKeys、assignments allowlist；校验非空/不得重复/
    insert 无 keys/conflict、delete 无 assignments、update/delete/upsert/merge 需
    keys、upsert/merge conflict 默认 keys 且为 keys 子集、assignments 不含 key/
    conflict、字段必须是实体字段且映射为指向该 step 目标 relation 的直接物理列、
    写入字段 writable；`insert/upsert/merge` keys 必须 writable，`update/delete`
    keys 可只读）；声明 JSON Schema `WritePlan` 改为单步/多步 oneOf 结构。新增
    `dendro-parse/src/write_plan.rs`：`lower_binding_write_plan` 经运行时 scope/
    provider 解析 binding，校验 target Entity/显式 binding_id/scope dialect，按
    step relation 过滤共享请求字段并要求每个请求字段至少被一个 step 消费；生成
    per-step 合成语义扫描和已验证 IR module（`std.insert/std.update/std.delete/
    std.upsert`，upsert/merge 均 lower 到 `std.upsert` 并写
    `semantic.write.plan.op=upsert|merge`、`semantic.write.step_index` provenance）；
    校验字段 write 策略/敏感字段、write row policy、标量类型、必填字段与 literal
    default 自动填充（非 literal default/嵌套 JSON fail-closed）；update/delete 合成
    key predicate 与 row policy AND；对 join relation step 若 row policy 条件字段不在
    目标 relation 上则 fail-closed；`std.upsert` emitter 支持 PG/SQLite/DuckDB
    `ON CONFLICT (...) DO UPDATE SET ... EXCLUDED/excluded` 与 MySQL
    `ON DUPLICATE KEY UPDATE ... VALUES(...)`，带 row policy 时发射 filtered
    INSERT SELECT，缺必要属性 fail-closed。新增
    `dendro-semantic/tests/write_plan_compile.rs`、`tests/binding_write_plan.rs`
    （多表 lowering、四方言 emit、default/类型/必填/策略/相关性 fail-closed、join
    relation row policy fail-closed、`SemanticTransaction` 显式事务 commit 与步骤
    失败 rollback 无 committed 半写入）、`spec/write-plan-lowering.allium`、
    `tests/spec_write_plan_lowering.rs`，并更新 `SEMANTIC-YAML-SPEC.md §7/§10.16`、
    `README.md` 与 IR 设计文档。
  - 持久化 DraftStore（文件参考、跨进程锁、revision CAS、恢复/冲突/放弃）：
    IR 新增 `DraftStoreRecoveryPolicy`、`DraftStoreStatus`、
    `DraftStoreRecoveryReport` 及 `spec/semantic.allium` 规则；
    `dendro-semantic/src/draft.rs` 增加 `DraftManagerState` 导出/恢复
    （`export_state`/`restore_state`，校验 snapshot/重复 committed/draft id/未知
    聚合/active draft snapshot 并恢复 next_id）、`prune_terminal_drafts`，并在
    `commit_draft` 增加 base revision 与当前 committed revision 的 CAS 校验
    （`semantic_draft_revision_conflict`）。新增
    `dendro-semantic/src/draft_store.rs`：`FileDraftStore` 以目录内
    `drafts.json`（format_version=1，store_revision + DraftManagerState）和
    `drafts.lock` 持久化；每次 mutation 在 PID 跨进程锁（atomic create_new；
    `/proc/<pid>` stale 检测与恢复；RAII 释放）下重读磁盘状态、经
    `DraftManager` 执行、atomic temp+fsync+rename 提交并递增 store_revision；
    `open`/`open_with_policy`/`open_with_report`/`recover` 支持
    `FailOnSnapshotMismatch`（`semantic_draft_snapshot_mismatch`）与
    `DiscardIncompatibleDrafts`（显式标记旧 snapshot 非终态 draft 为 Discarded、
    重绑 header、保留 committed、返回恢复报告），启动清理残留
    `.drafts.json.tmp-*` 并报告 `removed_temp_files`/`stale_lock_recovered`/
    `incompatible_drafts_discarded`；损坏/未知格式/非法状态 fail-closed
    `semantic_draft_store`；`commit_draft_cas(draft_id, expected_store_revision,
    expected_base_revision, access)` 校验 store revision
    （`semantic_draft_store_conflict`）与 aggregate base/current revision
    （`semantic_draft_revision_conflict`）且冲突不改状态；`discard_draft` 持久化
    Discarded、`prune_terminal_drafts` 清理终态 draft 保留 committed、跨 handle
    同聚合活跃 draft 冲突 `semantic_draft_conflict`。新增
    `dendro-semantic/tests/draft_store.rs`、`spec/draft-store.allium` 与
    `tests/spec_draft_store.rs`，并更新 `SEMANTIC-YAML-SPEC.md §10.6`、`README.md`
    与 IR 设计文档。
  - 迁移批量执行/断点续跑/失败回滚编排：`dendro-semantic/src/migration.rs`
    抽出 `normalize_migration_records` 并公开 crate 内 `migration_digest` 供批处理复用；
    新增 `dendro-semantic/src/migration_batch.rs`：`FileMigrationBatchStore` 以
    `MigrationBatchOptions { batch_size, failure_policy: Pause|Rollback,
    max_batches? }` 对规范化排序输入分批执行 `execute_migration`，最终记录/步骤
    affected/transformed/output_digest 与一次性执行一致并通过
    `validate_migration_receipt`；持久化 `migration-checkpoint.json`（format v1，
    migration_id 绑定 previous/next snapshot id+hash + 规范化 actions digest + 输入
    digest + batch_size；staged_records/staged_digest、completed/processed 计数、
    status Running|Paused|Completed|Failed、failure/receipt 校验）原子
    temp+fsync+rename；`migration.lock` 跨进程 PID 锁（stale `/proc` 恢复 + RAII）；
    `migration-target.json` 仅全部批次完成并生成合法 receipt 后原子提交；`resume`
    严格校验 checkpoint 身份并断点续跑（不重做已完成批次），已完成 checkpoint
    `run`/`resume` 幂等重放 `batches_executed=0`；`max_batches` 达上限持久化 Paused；
    `failure_policy: Pause` 保留 completed 进度并持久化 Failed 可 resume/rollback，
    `failure_policy: Rollback` 删除 checkpoint 丢弃 staged 并保持 target 不变；显式
    `rollback()` 仅允许非 Completed checkpoint、返回 RolledBack progress、删除
    checkpoint、target 不变、无 checkpoint 返回 None；`migration-audit.jsonl` 追加
    started/batch_completed/paused/failed/rollback/completed/replayed 审计事件；
    checkpoint 损坏/未知版本/计数不一致/身份冲突/完成缺失 receipt 均
    `semantic_migration_checkpoint` fail-closed。新增
    `dendro-semantic/tests/migration_batch.rs`、`spec/migration-batch.allium` 与
    `tests/spec_migration_batch.rs`，文档 §10.17 同步。
  - 聚合删除策略 cascade/restrict/soft-delete 与双写/切读/回滚编排：IR 新增
    `AggregateDeletePolicy` 与 `AggregateDef`/`AggregateMemberDef` 的
    `delete_policy`/`soft_delete_field`/`soft_delete_value`，同步
    `spec/semantic.allium` 与设计文档；`RawAggregateBody`/`RawMember` 与声明 JSON
    Schema 支持 `deletePolicy`/`softDeleteField`/`softDeleteValue`（含 snake_case
    alias），`compile_member`/`compile_aggregate`/`validate_aggregates` 校验策略取值、
    soft_delete 必填可写非 derived 字段、非 soft_delete 不得携带 soft 字段、成员
    soft_delete 需 aggregate soft_delete（`semantic_aggregate`）。`AggregateWriteRuntime`
    删除路径实现 cascade/restrict/soft_delete：root restrict 在存在 member rows 时
    `semantic_write_delete_restricted`；成员按各自策略 cascade/restrict/soft_delete；
    root soft_delete 保留记录并写 root 标记字段、成员软删除保留并写成员标记字段；
    标记字段写入校验 writable/非 derived/字段 write 策略/候选行 write 策略
    （denied `semantic_write_denied`，配置缺失 `semantic_write_delete_policy`）；
    outbox `aggregate.deleted` payload 增 `delete_mode: physical|soft`；失败保持
    records/revisions/idempotency/outbox 不变。新增
    `dendro-semantic/tests/aggregate_delete_policy.rs`、
    `spec/aggregate-delete-policy.allium`、`tests/spec_aggregate_delete_policy.rs`。
    新增 `dendro-semantic/src/cutover.rs`：`CutoverStage`/
    `CutoverTransition`/`CutoverTarget` trait/`MemoryCutoverTarget`/
    `FileCutoverTarget`（JSON atomic temp+rename）与
    `CutoverOrchestrator<S,T>`：`SourceOnly→DualWrite→CutRead→Completed` 与
    `DualWrite|CutRead→RolledBack` 状态机，`cut_read` 一致性门禁
    （`semantic_cutover_inconsistent`）、`cut_read_with_migration` 经
    `execute_migration` 校验 source 迁移结果与 target 一致、DualWrite/CutRead
    双写/双删失败时按旧值补偿 source 并保留阶段（`semantic_cutover_target`/
    `semantic_cutover_rollback`）、RolledBack 保留 target 且流量回 source、
    Completed 仅 target、非法转换 `semantic_cutover_state`。新增
    `dendro-semantic/tests/cutover.rs`、`spec/cutover.allium` 与
    `tests/spec_cutover.rs`，并更新 `SEMANTIC-YAML-SPEC.md §4/§10.18`、`README.md`
    与 IR 设计文档。
  - 事务固定 snapshot 与组合 Provider 参考实现：IR 新增 `TransactionSnapshotPin
    { snapshot_id, content_hash, epoch }`（同步 `spec/semantic.allium`）；新增
    `dendro-semantic/src/provider_composition.rs`：
    `FixedSnapshotSemanticProvider`（`begin`/`begin_at` 固定 active snapshot+epoch，
    解析固定快照，历史 `resolve_relation_at_snapshot` 使用事务固定快照的当前策略，
    `snapshot(id)` 仍可读 base 历史）、`CompositeSemanticProvider` +
    `SemanticProviderLayer`（多层非空唯一名，解析所有层，相同结果接受/不同结果
    `composite semantic provider conflict` fail-closed，snapshot 冲突 fail-closed，
    active 取首个层、semantic_names 并集、epoch 混合，`pin_transaction()` 对每层
    固定并返回 `PinnedCompositeSemanticProvider` + `pins`）、
    `CompositeObservabilityProvider` + `ObservabilityProviderLayer`（capabilities
    server_version 首个 Some + 布尔 OR、settings/server_status 先层优先合并、
    relation/index/query/profile/feedback 先层命中、relations/indexes 去重聚合、
    sessions/locks/query_observations 聚合、epoch 混合）、`StorageSemanticProvider`
    （跟随 `SemanticStorageAdapter` active 指针、epoch 取 active record、可读历史
    快照）、`RuntimeProviderComposition`/`RuntimeProviderTransaction`（metadata +
    composite observability + composite semantic 层组合，
    `begin_transaction().rewrite_context()` 生成固定语义快照的 RewriteContext）及
    `begin_fixed_snapshot_provider`/`single_semantic_layer` 辅助；新增
    `dendro-semantic/tests/provider_composition.rs`、`tests/provider_composition.rs`
    （CompositeCatalog physical base + YAML overlay + `StorageSemanticProvider` 文件
    storage layer + extension semantic layer + 组合 observability 端到端 parse_to_ssa：
    事务 A 固定快照在激活切换 B 后仍解析旧绑定和旧观测 rows/epoch，新事务 B 在
    tenant t2 scope 解析新增 scoped 绑定 `orders_t2`，物理表名始终优先）、
    `spec/provider-composition.allium`、`tests/spec_provider_composition.rs`，更新
    `SEMANTIC-YAML-SPEC.md §10.19`、`README.md` 与 IR 设计文档。
  - BO 规则/不变式与可注入 Action Handler：IR 新增 `RulePhase { pre_write,
    post_write, invariant }`、`SemanticRuleDef.phase`、`ActionEffect::InvokeHandler
    { handler, input }`、`ActionHandlerInvocation`、`ActionHandlerEvent`、
    `ActionHandlerOutcome` 与 `ActionHandlerProvider` trait，同步
    `spec/semantic.allium` 与设计文档；声明 `RawRuleBody.phase` 与
    `RawActionBody.handler/input`（alias args/arguments）及 JSON Schema 属性，
    `compile_rule` 校验 phase 并默认 invariant，`compile_action` 校验
    invoke_handler 只携带 handler+非空名称/结构化 input 且不与其他 effect 字段混用，
    `expr.rs` 校验 handler input 表达式作用域/类型。`PackageRuntime` 增加注入式
    `with_action_handler`/`has_action_handler`：invoke_handler 求值结构化 input，
    构造 `ActionHandlerInvocation` 调用 provider，未注入 provider
    `semantic_action_handler_unavailable` fail-closed，provider 错误/未知/重复/
    derived/不可写字段 patch/空事件 `semantic_action_handler` fail-closed，合法 patch
    以 canonical field id 写回工作记录并返回 handler/fields/events/message/payload
    `ActionOutcome`；`evaluate_write` 返回
    `PackageWriteEvaluation { pre_write, post_write?, blocked }`，pre_write 运行
    PreWrite+Invariant 规则与动作，pre 阻塞跳过 post，post 在动作/handler patch 后
    运行 PostWrite+Invariant 规则；`RuleEvaluation.phase` 记录规则阶段；现有
    `evaluate` 兼容全 phase 求值。新增 `dendro-semantic/tests/bo_rules_handlers.rs`
    （pre/post/invariant 阶段执行、handler input/outcome/事件、无 provider/未知字段
    fail-closed、phase/handler 声明 compile 校验）、`spec/bo-rules-handlers.allium`
    与 `tests/spec_bo_rules_handlers.rs`，更新 `SEMANTIC-YAML-SPEC.md §9.5`、
    `README.md` 与 IR 设计文档。
  - BO 状态机/审批流：IR 新增 `StateDef`、`StateApprovalDef`、`StateTransitionDef`、
    `StateMachineDef` 与 `SemanticCatalogSnapshot.state_machines`，同步
    `spec/semantic.allium`/设计文档；声明新增 `StateMachine`（alias `ApprovalFlow`）
    文本 kind，`RawState/RawApproval/RawTransition/RawStateMachineBody` 严格字段与
    JSON Schema / 漂移映射；`compile_state_machine` 校验 target/field/initial/
    states 唯一/terminal/transition id 唯一/from-to 已声明/actions 引用与目标 root
    一致/guard 表达式/approval 非空 roles、approvalsRequired>=1、rejectTo 已声明，
    `validate_state_machines` 校验状态字段存在非 derived 且 terminal 无出向，
    `expr.rs` 校验 guard 布尔类型；兼容性新增 state_machine/state/transition 增删改
    分类（新增 compatible，删除/变更 breaking）并映射迁移步骤。新增
    `dendro-semantic/src/state_machine.rs`：`StateMachineRuntime` 提供
    `initialize_record`、`transition`（target/current state/terminal/from/guard 校验，
    直接转换更新状态字段与 `transition_completed` 审计，approval 转换创建 pending
    `ApprovalRequest` 并记录 `transition_requested`）、`approve`（pending/state
    一致/guard/角色授权/approver identity 去重，阈值未达保持记录并记录
    `approval_recorded`，达到阈值原子更新状态并置 approved）、`reject`（角色授权，
    标记 rejected + `rejectTo` 状态迁移或保持记录，记录 `transition_rejected` 含
    reason），`approval_request`/`pending_approvals`/`audit_log`；类型
    `ApprovalRequest`/`ApprovalRequestStatus`/`TransitionOutcome`/`TransitionStatus`/
    `StateMachineAuditEvent` 导出于 crate。新增 `dendro-semantic/tests/state_machine.rs`、
    `spec/state-machine.allium`、`tests/spec_state_machine.rs`，更新
    `SEMANTIC-YAML-SPEC.md §9.5`、`README.md` 与 IR 设计文档。
  - 字典 BO/多语言标签/值约束：IR 新增 `DictionaryDef`/`DictionaryItemDef`、
    `EntityDef.labels`/`constraints`、`SemanticFieldDef.labels`/`constraints`、
    `FieldConstraint`（enum/range/currency/unit）、`CrossFieldConstraint` 与
    `SemanticCatalogSnapshot.dictionaries`，提供 `resolve_localized_label` 确定性
    回退与 `dictionary()`/`localized_label()` 查询，同步 `spec/semantic.allium` 与
    设计文档；声明新增 `Dictionary`（alias `DictionaryBO`）文本 kind，
    `RawDictionaryBody`/`RawDictionaryItem`/`RawCrossFieldConstraint` 严格字段与
    JSON Schema/漂移映射，Entity/字段 schema 增加 labels/constraints；
    `compile.rs` 实现 locale/标签 (`semantic_label`)、字典 items/code 唯一/启用/
    排序/层级无环/标量 attributes (`semantic_dictionary`)、字段约束结构校验
    (`semantic_constraint`)、`dictionary:<id>` 类型解析 (`semantic_type`) 与
    companion field 跨字段引用校验；`expr.rs` 校验 cross-field 布尔表达式；
    `compat.rs` 将字典/字典项标签/启用/parent/attributes/增删改与字段/跨字段约束
    变化分类并映射迁移步骤。新增 `dendro-semantic/src/dictionary.rs`
    （`DictionaryRuntime`：大小写不敏感查找/enabled 校验/启用项排序/children/
    ancestors/多语言标签）与 `dendro-semantic/src/constraints.rs`
    （`ValueConstraintValidator`：字典值/枚举/范围/货币 precision+scale+companion
    currencies/单位/跨字段校验，`ConstraintReport`/`ConstraintViolation`，严格模式
    `semantic_constraint_validation`）。新增
    `dendro-semantic/tests/dictionary_constraints.rs`、`spec/dictionary-constraints.allium`
    与 `tests/spec_dictionary_constraints.rs`，更新 `SEMANTIC-YAML-SPEC.md §2.1/§2.4/
    §3/§9/§9.6/§10`、`README.md` 与 IR 设计文档。
  - 字段组级 Binding/extmap 语义：IR 新增 `BindingFieldGroupDef`/
    `BindingFieldGroupMemberDef`、`BindingDef.field_groups`、`ResolvedSemanticColumn.
    field_group_id/field_group_extension_id`、`ResolvedFieldGroup.binding_id/column/
    json_path/join` 与 `render_json_path`/`combine_json_paths`，同步
    `spec/semantic.allium` 与设计文档；声明 `RawBindingBody.fieldGroups`（alias
    `field_groups`）、`RawBindingFieldGroup`/`RawBindingFieldGroupMemberObject`/
    `RawBindingFieldGroupMemberSpec` 严格字段与 JSON Schema/漂移映射；compile 实现
    共享物理列+相对 JSON path 模式与 joined extension-table 列模式、组级/成员
    JSON path 规范化与组合、重复组/未知 Extension/组/成员/缺失成员/derived 成员/
    模式混用/未知 join 与 fields-vs-fieldGroups 冲突 fail-closed，并将成员展开为
    等价 `BindingDef.fields` 同时保留规范化 `field_groups` 元数据；`compat.rs` 新增
    `binding_field_group_added|changed|removed` 分类；lowering 在 `std.scan` 记录
    per-field group provenance 与 field group mapping attrs，并修复 JSON path 字段
    脱敏（mask 作用于提取后的字段值而非原始 JSON 文档）。新增
    `dendro-semantic/tests/field_group_binding.rs`、`tests/field_group_binding.rs`
    （扫描/View/策略/mask/索引/表列写入计划与 JSON 组写入 fail-closed）、
    `spec/field-group-binding.allium` 与 `tests/spec_field_group_binding.rs`，更新
    `SEMANTIC-YAML-SPEC.md §7/§10/§10.20`、`README.md` 与 IR 设计文档。
  - 显式 View/字段/扩展表物化与导出投影：IR 新增 `SemanticMaterializationPlan` 及
    `MaterializationTarget`（entity/view/extension_table/field）、`MaterializationColumn`
    （mask provenance）、`MaterializationQuery`、`MaterializationRowPolicy`、
    `MaterializationSnapshotMarker`、`MaterializationAudit`、`MaterializationFormat`
    (`table|json|csv`)、`MaterializationRefreshPolicy` (`manual|snapshot`) 与版本/
    marker 常量，同步 `spec/semantic.allium` 与 IR 设计文档；新增
    `dendro-semantic/src/materialization.rs`：`plan_materialization` 按目标/字段/
    roles 评估字段可见性、sensitive allow、deny、脱敏与 read 行策略（native_rls
    fail-closed）并生成 canonical SHA-256 plan hash/plan_id，`validate_materialization_plan`
    校验结构/hash；`execute_materialization_sql` 以 `SemanticTransaction` 显式
    begin/commit、失败 rollback 执行渲染语句；`execute_file_export` 支持 JSON/CSV
    导出、行策略过滤与 mask、snapshot 标记、artifact + `.meta.json` 原子写入、
    `.audit.jsonl` 记录、同 plan 重放幂等与不同计划备份，`rollback_file_export`
    恢复备份或删除首次导出；新增 `dendro-parse/src/materialization_projection.rs`：
    `render_materialization_sql` 对 Entity/View/Field 经 OQL -> IR -> SQL 渲染
    （策略/脱敏复用），对 ExtensionTable 结构化列投影，table 格式输出显式
    DROP/CREATE AS 语句并包裹 snapshot 标记列，export 仅输出查询；新增 CLI
    `materialize-plan`/`export-plan` 诊断命令。测试：
    `dendro-semantic/tests/materialization.rs`、`tests/materialization_projection.rs`、
    CLI 测试、`spec/materialization-projection.allium` 与
    `tests/spec_materialization_projection.rs`，更新 `SEMANTIC-YAML-SPEC.md
    §10.21/§11`、`README.md` 与 IR 设计文档。
  - Meta schema 升级执行器与并发激活 CAS：`META_SCHEMA_VERSION` 升至 2，新增
    `dendro_semantic_meta_schema` 版本注册表 DDL 与 `meta_schema_version_statement`；
    `ensure_schema` 仅在全新数据库（快照表缺失）写入当前版本行，legacy v1 不隐式
    升级；新增 `dendro-semantic/src/meta_schema.rs`：`check_meta_schema_compatibility`
    拒绝降级/未来/不支持路径，`plan_meta_schema_upgrade` 生成确定性 steps/statements
    与 canonical SHA-256 `plan_hash`，`validate_meta_schema_data` 校验全部快照文档/
    重算 hash/active 指针一致性，`SqlMetaStore::upgrade_meta_schema(_to_current)` 在
    `SemanticTransaction` 中执行 preflight/迁移/postflight 与幂等 replay，失败
    rollback；`meta_store` 新增 `ActivationCasExpectation { any, none, epoch }`、
    `ActivationRetryOptions`/`ActivationOutcome`、`activate_snapshot_cas`/
    `activate_snapshot_with_migration_cas`（条件 UPDATE 检查 affected rows、首次激活
    plain INSERT、冲突 `semantic_activation_conflict` 回滚、目标已激活 replay 幂等）、
    `activate_snapshot_idempotent` 有界冲突重试、`activate_snapshot(_with_migration)`
    封装；`sync_snapshot`/`sync_snapshot_with_migration` 在 executor 支持事务时经
    事务+CAS 原子发布激活（否则回退 legacy 路径）。`SemanticTransaction` 实现
    `SemanticSqlExecutor` 供事务内复用查询/执行。新增
    `dendro-semantic/tests/meta_schema.rs`、`spec/meta-schema-upgrade.allium` 与
    `tests/spec_meta_schema_upgrade.rs`，更新 `SEMANTIC-YAML-SPEC.md §10.22` 与
    `README.md`。
  - OData v4 查询协议 lowering：新增 `dendro-parse/src/lowering/odata.rs` 与公开入口
    `parse_odata_to_ssa(target, query, output_dialect, context)`：解析 URI query
    options（percent-decode、重复/未知 option fail-closed）与 `$filter` 表达式
    （比较/逻辑/括号/算术/in/null 比较/contains/startswith/endswith/tolower/toupper/
    trim/length/concat/substring），支持 `$select`、`$expand`（仅在目标 View 暴露的
    集合列上扁平展开为 `<collection>_<field>` 别名并复用集合 LEFT JOIN/策略）、
    `$orderby`、`$top`/`$skip`、`$count=true` 独立 `COUNT(*) AS count` 查询
    （忽略 select/expand/orderby/paging，集合 join 过滤 fail-closed）；共享 OQL
    lowering 管线复用 semantic scan/字段/行策略/脱敏/index provenance/cost rewrite；
    OQL 表达式 AST 新增内部 `Func` 变体并支持 OData 函数到 `std.like`/`std.function`/
    `std.concat` lowering（OQL parser 仍拒绝函数调用）；修复策略 filter 包装 scan 时
    未限定字段 index predicate 提取，使过滤仍可命中物理索引。新增
    `tests/odata_lowering.rs`、`spec/odata-lowering.allium` 与
    `tests/spec_odata_lowering.rs`，更新 `SEMANTIC-YAML-SPEC.md §10.23`、
    `README.md`。
  - 全文搜索（文本声明/能力/Provider/策略租户集成）：`dendro-ir` 新增
    `src/search.rs`（`SearchLane`、`SearchCapability`、`search_capability_matrix`、
    `resolve_search_lane`、`SearchIndexDef`、`SearchRequest`/`SearchHit`/
    `SearchResponse`、`SearchProvider` trait 与 `SearchProviderCapabilities`）、
    `SemanticCatalogSnapshot.search_indexes`/`search_index`/
    `search_indexes_for_target`、`RewriteContext.search_provider` +
    `with_search_provider`；`tools/tblgen/std.td` 注册 `std.search` 并重生成
    schema/caps（PG/MySQL native、SQLite/DuckDB unsupported），同时补回此前漂移的
    `std.collection_aggregate`/`std.derived_aggregate` 定义并刷新 fixture/out；
    `dendro-semantic` 新增 `SearchIndex`/`Search` 声明（Raw/Schema/compile 校验、
    规范字段、provenance、compatibility/migration 分类）与 `MemorySearchProvider`/
    `MemorySearchDocument` 参考实现；`dendro-parse` emit 支持 PG
    `to_tsvector @@ plainto_tsquery` 与 MySQL `MATCH ... AGAINST`（仅 direct fields、
    simple language，其它 fail-closed）；OQL 支持 `SEARCH(...)`，OData 支持 `$search`
    （单索引解析、字段策略/敏感校验、native 组合 `$filter`、external 注入 provider
    名称/scope/roles 请求并将 keys 转 typed 主键 `IN` 过滤，最终仍走当前策略/脱敏/
    租户绑定与 count）；新增 `dendro-semantic/tests/search.rs`、
    `tests/fulltext_search.rs`、`spec/fulltext-search.allium` 与
    `tests/spec_fulltext_search.rs`，更新 `SEMANTIC-YAML-SPEC.md §2.4/§10.23/§10.24`、
    `README.md` 与 IR 文档/Allium spec。
  - OpenAPI / 声明式 UI 元数据投影：`dendro-ir` 新增 `src/api_projection.rs`
    （`ApiProjection`/`ApiProjectionOptions`/资源/字段/策略/mask/集合/字典/状态机/
    搜索索引/Type/UI 元数据结构、`API_PROJECTION_VERSION`/`OPENAPI_VERSION`/
    `UI_METADATA_VERSION`）及 `spec/api-projection.allium`/`tests/api_projection.rs`；
    `dendro-semantic` 新增 `api_projection.rs`：`build_api_projection` 从快照显式投影
    Entity/View（select/exclude/derived/扩展字段/字段组/Aggregate collection 展平、
    本地化 labels、类型与约束/字典/enum/currency/unit、字段策略/deny/mask provenance
    与资源 policies/row condition）、字典/状态机/搜索索引/Type schema/UI 控件与
    sections/collections；`api_projection_hash`/`validate_api_projection` 校验
    content-addressed hash、重复 route/schema/operation/field、悬空 type_ref/UI
    sections 等；`render_openapi_document`/`render_openapi_json` 输出确定性 OpenAPI
    3.1（GET 查询操作、OData query parameters、200/400/403 responses、components
    schemas、x-dendro-* provenance 与无物理 relation/column/raw SQL），
    `render_ui_metadata_json` 输出声明式 UI metadata；CLI 新增 `api-projection`
    （`--openapi`/`--ui`/`--json`/`--locale`/`--route-prefix`）；新增
    `dendro-semantic/tests/api_projection.rs`、`tests/spec_api_projection.rs` 与 CLI
    回归测试，更新 `SEMANTIC-YAML-SPEC.md §10.25/§11`、`README.md` 与 IR 文档/Allium
    spec。
  - keyset / 游标分页与查询安全治理：`dendro-ir` 新增 `src/query_governance.rs`
    （`SortDirection`/`KeysetOrderKey`/`KeysetCursorValue`/`KeysetCursorPayload`/
    `KeysetCursorBinding`、`encode_keyset_cursor`/`decode_keyset_cursor` 的
    base64url + SHA-256 checksum token 与结构/绑定/类型校验、`query_filter_fingerprint`、
    `QueryLimits`/`QueryCancelToken`/`QueryGovernanceError`/`QueryLimitKind`、
    `QueryStreamPage`/`QueryStreamSink`/`QueryGovernor` 确定性流式治理与
    `QueryGovernanceContract`），`RewriteContext` 新增 `query_limits`/
    `cancel_token` + `with_query_limits`/`with_cancel_token`；`dendro-parse` 新增
    `src/lowering/governance.rs`，`ParsedOql`/`ParsedOdata` 携带 `limits`/
    `effective_limit`，OQL/OData 校验零值限制与协作取消并注入默认 `max_rows`/
    `max_page_size` cap、超限请求 fail-closed；OData 新增 `$skiptoken` keyset 分页
    （要求非空稳定 `$orderby`、直接 scalar 非空字段、无重复/collection/不支持类型、
    包含 root Entity 主键 tie-breaker；`ParsedOdataKeyset` 暴露 snapshot/content/
    scope/filter/search 绑定与 `encode_next_cursor`；续页校验 token checksum 与
    绑定/typing 后生成 lexicographic `std.compare` OR/AND 谓词并 AND 入 query filter，
    `$filter`/全文搜索/策略/脱敏/tenant binding 仍全部生效，count 忽略 cursor；与
    `$skip` 组合/token 篡改/错 filter/order/scope/type 等 fail-closed）；新增
    `tests/query_governance.rs`、`spec/query-governance.allium`、
    `tests/spec_query_governance.rs`，更新 `SEMANTIC-YAML-SPEC.md §10.23/§10.26`、
    `README.md`、IR `docs/DESIGN-query-governance.md` 与 Allium spec。
  - OData 剩余扩展形态（`$apply`/lambda/嵌套 expand/`$batch`）：`dendro-ir` 新增
    `std.collection_predicate`（parent-key operands + structured quantifier/operator/
    field/literal_kind/literal_value + member/hop join attrs，Bool result，PG/MySQL/
    SQLite/DuckDB 均 native）并重生成 schema/caps/fixtures/spec 与
    `tests/collection_predicate.rs`；`dendro-parse` emitter 渲染 correlated
    `EXISTS`/`NOT EXISTS ... IS NOT TRUE`（无 raw SQL）；
    `src/lowering/odata.rs` 新增 `$apply` parser/lowering（filter 链 + groupby/
    aggregate/standalone aggregate + SUM/AVG/MIN/MAX/COUNT/COUNT(DISTINCT)/COUNT(*)
    + `$top/$skip` + 策略/索引/代价后处理 + 组合/函数/字段 fail-closed）、
    `$filter` lambda parser + semantic collection hop/field 校验 + sensitive/deny
    policy 校验 + `std.collection_predicate` lowering（嵌套路径/多跳/单比较/null
    test）、嵌套 `$expand` parser（$select/$expand 递归、深度 4、parent→child hop
    校验、`<parent>_<child>_<field>` 扁平 alias、children metadata）与 fail-closed
    形态；新增 `src/lowering/odata_batch.rs` 与公开
    `parse_odata_batch_to_ssa(batch_body, content_type, output_dialect, context)`
    （`multipart/mixed` quoted boundary、`application/http` query-only GET parts、
    Content-ID 唯一、OData-Version 4.0/Accept 校验、相对 target、复用
    `parse_odata_to_ssa` 与 limits/cancel/policy，拒绝 changeset/写方法/body/
    绝对 URL/未知 header/缺失闭边界/epilogue/空 batch/重复 ID/超过 64 parts），
    `ParsedOdataBatch`/`ParsedOdataBatchPart` 导出；新增
    `tests/odata_extensions.rs`、`spec/odata-extensions.allium` 与
    `tests/spec_odata_extensions.rs`，更新 `spec/odata-lowering.allium`、
    `SEMANTIC-YAML-SPEC.md §10.23/§10.27`、`README.md`、IR `docs/DESIGN-ir-std.md`
    与 Allium spec。
  - 真实外挂搜索引擎适配与索引同步运维：`dendro-ir` `search.rs` 新增
    `SearchSyncDocument`/`SearchSyncBatch`（validate 唯一 key/batch_id、canonical
    SHA-256 `search_sync_batch_hash`）、`SearchSyncReceipt`/`SearchIndexEnsureReceipt`/
    `SearchIndexHealth` 与 Allium/测试；`dendro-semantic` 新增 `search_engine.rs`：
    `ElasticsearchSearchConfig`（http-only/https fail-closed、超时/响应阈值/保留字段
    名/auth_header Debug 脱敏）与 `ElasticsearchSearchProvider`（真实 TcpStream
    HTTP/1.1+JSON，chunked/Content-Length，搜索 DSL `multi_match` + tenant/deployment
    term filters + size/from/sort/_source，hits/score/key 解析与 fail-closed；显式
    `ensure_index`/`delete_index`/`refresh`/`health` 与 NDJSON `bulk_sync` 及
    item error 检查）；`FileSearchSyncStore` 原子 temp+fsync+rename 检查点、
    `SearchIndexSyncExecutor` dry_run/幂等 replay/冲突拒绝/失败不落盘/重开重放；
    新增 `dendro-semantic/tests/search_engine.rs`（本地 TCP mock HTTP server 覆盖
    请求形状与全部错误/冲突/replay 路径）、`spec/search-engine-sync.allium` 与
    `tests/spec_search_engine_sync.rs`，更新 `SEMANTIC-YAML-SPEC.md §10.24/§10.28`
    与 `README.md`。
  - 异步导入/导出任务：`dendro-ir` 新增 `import_export_job` 模块（job kind/status
    状态机 + 显式 transition 表、spec 版本/kind-specific 校验、canonical
    `async_job_spec_hash`、progress/receipt/audit 契约）与 `tests/import_export_job.rs`；
    `dendro-semantic` 新增 `import_export_job.rs`：`FileAsyncJobStore`（原子
    checkpoint/audit/lock、PID stale 恢复、checkpoint hash/digest/进度校验）、
    JSON envelope/NDJSON/RFC4180 CSV 源解析、显式字段映射与必填/类型/值约束（复用
    `ValueConstraintValidator`）/写字段与行策略校验、分片 `ImportBatchSink`（参考
    `MemoryImportSink`）与 max_batches 暂停/断点续跑、源文件变更 fail-closed/崩溃
    running 恢复/幂等 replay、Pause|Rollback 失败策略/显式 rollback/cancel/锁冲突；
    导出任务复用 `execute_file_export`/`rollback_file_export`，绑定 materialization
    plan id/hash 与 rows digest，支持 Pause/Rollback、resume、replay、rollback 与
    cancel；新增 `spec/import-export-jobs.allium`、
    `tests/spec_import_export_jobs.rs`、`dendro-semantic/tests/import_export_job.rs`，
    更新 `SEMANTIC-YAML-SPEC.md §10.29` 与 `README.md`。
- 配套：`dendro-semantic` 与 `dendro-cli` binary 共享 CLI（`check`/`show`/`plan`/
  `diff`/`migrate-plan`/`migrate-execute`/`policy-audit`/`schema` + 存储工作流命令，测试
  `dendro-semantic/tests/cli.rs`、`dendro-semantic/tests/policy_audit.rs`、
  `dendro-cli/tests/cli.rs`）与完整 YAML 格式规范
  `dendro-semantic/docs/SEMANTIC-YAML-SPEC.md`（含 §2.4 JSON Schema/自动对齐、
  §6 Extension 生命周期/tombstone/fieldGroups、§7 Binding 运行时 scope 解析、
  §10.2 索引 provenance/代价选择下推、
  §10.3 collection
  aggregate/多对多去重与大结果集下推、§10.5 文件存储事务协议、§10.10 字段脱敏/RLS
  车道矩阵、§10.11 OQL、§10.12 policy 审计矩阵、§10.13 RLS 显式部署 DDL 投影、
  §10.14 显式 upcast/migration 执行器与 §11 CLI）；
  ID/字段名上限收敛为 128 与 meta schema `VARCHAR(128)` 对齐。
