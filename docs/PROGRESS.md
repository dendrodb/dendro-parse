# dendro-parse 进度账本

> 保证中断可续：每阶段完成必须更新本文件并提交。
> 机制（2026-11-26 修订定案）：goyacc / libpg_query 式一步直译——上游 .y/.l 直接翻译为
> Rust（表数据 + 栈机器 + 动作分派 + 上游节点镜像 AST），不走中间通用语法树态。
> （已否决：剥 C 动作出通用产生式树、语义事后 lowering 的中间态方案。）

## 上游语法文件获取（只抓需要的文件）

版本锁定与文件清单在 `grammar/upstreams.tsv`；详细困难/升级流程见
[UPSTREAM-GRAMMAR.md](UPSTREAM-GRAMMAR.md)。

```bash
# 校验本地与锁定 tag（SQLite 3.50.4 / PG REL_16_16）
crates/dendro-parse/scripts/fetch-grammar.sh --check sqlite pg
# 抓取/更新（默认 core；AST 阶段用 --stage ast）
crates/dendro-parse/scripts/fetch-grammar.sh pg
crates/dendro-parse/scripts/fetch-grammar.sh --stage ast pg
```

## 再生成命令（regen）

```bash
# SQLite（需 cc；用 grammar/sqlite/lemon.c 编译上游 lemon 本体跑表）
cargo run -p dendro-parse --bin regen -- sqlite
# 中间产物在 /tmp/dendro-parse-regen/sqlite/；入库的只有最终 Rust 数据表。
```

## 阶段状态

| 阶段 | 状态 | 说明 |
|---|---|---|
| P0 SQLite 全链路 | ✅ 完成（2026-11-26） | parse.y@3.50.4 + tokenize.c 直译；验收全绿 |
| P1 PG | ✅ 第三十六片完成（2026-12-15；oracle 缺口 11 条逐族转正：VARIADIC/命名实参/COLLATE/IDENTITY 选项/SECURITY LABEL/DROP RULE/storage params/ALTER EXTENSION） | grammar/pg/ 三件套入库（现锁定 REL_16_16）；PA9 动作子函数化 fork bison 直出 `src/dialect/pg/parser_gen.rs`（147,453 行，sha256 `6f581821…`，**0 桩（`TODO(adapt)` = 0 达成）**，可达静默桩 0）。已直译 SELECT/表达式/JOIN/GROUP/ORDER/LIMIT/集合运算/DML/CTE/子查询 + 基础 DDL + CASE/CAST/`::`/COLLATE/行构造器/类型化字面量/IS TRUE/`^` + 窗口（`OVER` 规格/命名窗口/frame ROWS/RANGE/GROUPS/BETWEEN/EXCLUDE）/`FILTER`/聚合 `DISTINCT`/`WITHIN GROUP` + NATURAL/USING JOIN、UPDATE FROM/行赋值、DELETE USING、ON CONFLICT/DEFAULT VALUES/OVERRIDING、DROP INDEX/VIEW；第十四片补 CHECK/FOREIGN KEY/GENERATED IDENTITY/CTAS/CREATE VIEW/索引选项（CONCURRENTLY/USING/INCLUDE/WHERE/表达式键/COLLATE）/ALTER RENAME·ALTER COLUMN TYPE·SET/DROP DEFAULT·ADD CONSTRAINT；第十五片补 类型矩阵（CHAR/CHARACTER、DECIMAL/NUMERIC、REAL/DOUBLE PRECISION、TIME/TIMESTAMP [WITH TIME ZONE]、SERIAL 族、BYTEA/JSON/JSONB/INET/MONEY/INTERVAL、数组 `INT[]`、`pg_catalog` 限定与用户定义类型）/列 `COLLATE`/生成列 `GENERATED ALWAYS AS (expr) STORED`/`DEFERRABLE`/`ALTER COLUMN SET|DROP NOT NULL`/`RENAME CONSTRAINT`/索引 opclass；第十六片补 表达式谓词族与 SQL 特殊函数（`[NOT] SIMILAR TO [ESCAPE]`、`IS [NOT] DISTINCT FROM`（a_expr/b_expr）、`AT TIME ZONE`、`COALESCE`/`NULLIF`/`GREATEST`/`LEAST`/`EXTRACT`/`SUBSTRING`/`TRIM`/`POSITION`/`OVERLAY`）；第十七片补 递归 CTE 体（`WITH RECURSIVE` 集合运算同形直译，移除自引用拒绝）、CTE `SEARCH [DEPTH|BREADTH] FIRST`/`CYCLE`（`CTESearchClause`/`CTECycleClause`，短形态 `-1` 位置哨兵还原）、`<expr> <op> ANY|SOME|ALL (subquery)`（`SubLink` 携带 `operName`，LIKE 族映射 `~~` 等）、`= ANY|ALL (expr)` 数组形态（`A_Expr OpAny/OpAll`）、`ARRAY (subquery)`（PG 16 即 `ARRAY_SUBLINK` SubLink）、`WHERE CURRENT OF`（`CurrentOfExpr`）；第十八片补 SQL 值函数（`CURRENT_DATE`/`CURRENT_TIME[(p)]`/`CURRENT_TIMESTAMP[(p)]`/`LOCALTIME[(p)]`/`LOCALTIMESTAMP[(p)]`/`CURRENT_ROLE`/`CURRENT_USER`/`USER`/`SESSION_USER`/`CURRENT_CATALOG`/`CURRENT_SCHEMA` → `SQLValueFunction`，`SYSTEM_USER` 按上游走 `FuncCall(system_user)`）、`IS [NOT] DOCUMENT`（a_expr/b_expr → `XmlExpr{IsDocument}`）、`IS [NOT] [NFC|NFD|NFKC|NFKD] NORMALIZED`（→ `FuncCall(pg_catalog.is_normalized)`）、`NORMALIZE`、`COLLATION FOR`（→ `pg_collation_for`）、`TREAT`（上游产物即 FuncCall，canonical 化为 `pg_catalog.<type>(x)`）、SQL/XML 族（`XMLCONCAT`/`XMLELEMENT`/`XMLFOREST`/`XMLPARSE`/`XMLPI`/`XMLROOT` → `XmlExpr`、`XMLSERIALIZE` → `XmlSerialize`、`XMLEXISTS` → `FuncCall`，version/standalone 哨兵还原）、legacy `json_object()`（→ `FuncCall`）；第十九片补 查询面杂项大补全（SELECT 语法收官）：`LATERAL` 子查询（`RangeSubselect.lateral`）与函数表（`RangeFunction`：`FROM f()`/`ROWS FROM (…)` [WITH ORDINALITY] + 逐函数/整体列定义表）、别名列名表 `AS x(a, b)`（`Alias.colnames`）、`TABLE t` 语句（合成目标列 location=-1 哨兵，unparse 还原 `TABLE` 书写形态）、锁定子句全族（`LockingClause` + `LCS_*`/`LockWaitPolicy` + `OF` 表列表 + 多子句归并）、`SELECT … INTO [TEMP|UNLOGGED|TABLE]`（`IntoClause`；`GLOBAL TEMP` 弃用 WARNING 丢弃为受控偏差）、分组集族（`GROUPING SETS`/`ROLLUP`/`CUBE`/`()` → `GroupingSet` + `GROUPING()` 函数 → `GroupingFunc`）、`ORDER BY … USING <op>`（`SortBy.useOp`，含 `OPERATOR (schema.op)`）；`LIMIT #,#` 复核上游 REL_16_16 保持禁用（bjm 2002-02-18），维持同文案显式拒绝；第二十二片补 表达式级补充（PA8 承接首片）：Bit 字面量族（`BIT [(p)]`/`BIT VARYING [(p)]` → bit/varbit TypeName、typed-literal `BIT '…'` 白名单放行 + ConstBit 缺省哨兵口径）、`ARRAY[…]` 数组字面量（`A_ArrayExpr`，嵌套忠实；`= ANY|ALL (ARRAY[…])` 转正）、下标/切片间接（`A_Indices`/`A_Indirection` + `makeColumnRef`/`check_indirection` 镜像，`a[1]`/`a[e1:e2]`/多级/`(expr)[1]`/`(SELECT 1)[1]` 放行，`improper use of "*"` 上游同文案）、`qual_Op`（`OPERATOR (schema.op)` 中缀/前缀）、JSON 构造器族（`JSON_OBJECT`/`JSON_ARRAY`/`JSON_OBJECTAGG`/`JSON_ARRAYAGG` 全形 → `Json*` 节点 + FILTER/OVER）与 `IS [NOT] JSON [{VALUE|SCALAR|ARRAY|OBJECT}] [WITH|WITHOUT UNIQUE [KEYS]]`（`JsonIsPredicate`）；`TABLESAMPLE`/`XMLTABLE`（当时仍显式拒绝；后分别于第三十一片/第三十二片转正）；第二十片补 utility/事务族：事务语句全族（`BEGIN/START/COMMIT/ROLLBACK/ABORT/END/SAVEPOINT/RELEASE/ROLLBACK TO/PREPARE TRANSACTION/COMMIT|ROLLBACK PREPARED` + transaction modes → `TransactionStmt{kind, options: List<TransactionCmd>}`，`TransactionCmd` 为 `makeDefElem` 的类型化镜像，D-41）、`SET/RESET/SHOW`（`VariableSetStmt`/`VariableShowStmt`，含 `TIME ZONE`/`NAMES`/`ROLE`/`SESSION AUTHORIZATION`/`SCHEMA`/`XML OPTION`/`TRANSACTION [SNAPSHOT]`/`SESSION CHARACTERISTICS` 特形）、`PREPARE/EXECUTE/DEALLOCATE`（含 `CREATE TABLE AS EXECUTE`）、`VACUUM/ANALYZE`（`DefElem` 选项 + `VacuumRelation`）、`LISTEN/NOTIFY/UNLISTEN`、`DISCARD`、`CLOSE`、`FETCH/MOVE`、`DECLARE … CURSOR`（`CURSOR_OPT_*` 位，恒附加 FAST_PLAN）、`EXPLAIN`、`LOCK`（LOCKMODE 1..=8）、序列族（`CREATE/ALTER/DROP SEQUENCE` + `DefElem` 选项 + `OptTemp` ×7）、`CREATE/DROP SCHEMA`（`RoleSpec`；内嵌子语句显式拒绝）、`DROP SEQUENCE/SCHEMA` 转正（`DropStmt` + OBJECT_SEQUENCE/OBJECT_SCHEMA）；其余 utility/DDL（TRUNCATE/MERGE/COPY/COMMENT ON/GRANT/REVOKE/SECURITY LABEL/SET CONSTRAINTS/CHECKPOINT/EXTENSION/DATABASE/ROLE/TABLESPACE/FUNCTION/TRIGGER/TYPE 等）自本片起在 `stmt:` 层显式拒绝（+90 门臂），不再静默空语句。第二十一片补 剩余 DDL：分区族（`PARTITION BY {RANGE|LIST|HASH} (…)`/`PARTITION OF parent FOR VALUES …|DEFAULT`（`PartitionSpec`/`PartitionElem`/`PartitionBoundSpec` 节点族 mirror parsenodes）+ `ALTER TABLE|INDEX … ATTACH|DETACH PARTITION [CONCURRENTLY|FINALIZE]`（`PartitionCmd`））、`INHERITS`、`CREATE [GLOBAL|LOCAL] TEMPORARY|UNLOGGED TABLE`（`relpersistence 't'/'u'`）、`ON COMMIT {DROP|DELETE ROWS|PRESERVE ROWS}`、`TABLESPACE`（表/索引/约束 `USING INDEX TABLESPACE`）、`USING <access method>`（canonical 忠实输出）、表级约束属性按上游 `processCASbits` 逐形态镜像（DEFERRABLE 族放行、CHECK/FK 的 `NOT VALID`、CHECK 的 `NO INHERIT`，其余组合上游同文案 `{X} constraints cannot be marked …`）、`EXCLUDE [USING method] (elems WITH ops) [WHERE (…)]` 全形（`exclusions` = `[IndexElem, List(opnames)]`）、`UNIQUE|PRIMARY KEY USING INDEX`（`Constraint.indexname`）、索引 opclass 参数（`ops WITH (k = v, …)` → `IndexElem.opclassopts`）、ALTER TABLE 子命令 24 个新 subtype（`VALIDATE|DROP CONSTRAINT [IF EXISTS] [CASCADE]`、`SET STORAGE`、`DROP EXPRESSION [IF EXISTS]`、`REPLICA IDENTITY …`（`ReplicaIdentityStmt`）、`ENABLE|DISABLE TRIGGER|RULE|RLS` 全族）、`ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW} [IF EXISTS] … RENAME TO`、列级 `STORAGE`（`ColumnDef.storageName`）；`CREATE TABLE … OF type` 与表级 `WITH (reloptions)` 仍显式拒绝。动作臂出栈（`dialect/pg/actions.rs` 帧槽辅助）：+212 动作臂内联会把 `yyparse` 帧推到 ~1.98 MiB（2 MiB 测试线程栈溢出），挪到帧槽辅助后回落 ~1.73 MiB（未新增 union 成员，`core_YYSType` 1,352 字节/`Node` 216 字节不变；第二十一片同样未新增 union 成员——`part_elem`/`PartitionBoundSpec`/`hash_partbound_elem`/`reloption_elem` 的 `%type` 标签改指既有 `<node>` 通道，D-42；最小可用线程栈 1850 KiB → 1895 KiB）；第二十二片未新增 union 成员（JSON helper 的 `%type` 上游本就走 `<node>`/`<list>`/`<ival>`/`<boolean>` 通道），帧增至 ~2.0 MiB 量级（极深组合构造探针最小可用线程栈 ~2051 KiB、深嵌套 ARRAY 形态 2048 KiB 可用；全量门禁绿）。union 瘦身（istmt/onconflict/with/jqual 改堆承载）使 `yyparse` 栈帧 ~2.05 MiB → ~1.45 MiB（第十七/十八/十九片未新增 union 成员，维持该量级）。第二十三片补 DML/utility 补充（PA8）：MERGE 全族（PG15+ `MergeStmt`/`MergeWhenClause` mirror parsenodes——四动作 + `AND` 条件 + `DO NOTHING` + INSERT 五形态含 `OVERRIDING`/`(cols)`/`DEFAULT VALUES`，when 按语法顺序）、`TRUNCATE [TABLE] … [RESTART IDENTITY] [CASCADE]`（`TruncateStmt`）、COPY AST 镜像两臂 + `copy_*` 选项族 ×39（新旧语法统一 `DefElem` 列表；canonical 按旧式语法还原；**PA8 讨论项 1**：文件 IO/STDIN/PROGRAM 无条件镜像不执行，file/PROGRAM 字符串原文还原；上游同文案 `STDIN/STDOUT not allowed with PROGRAM`/`WHERE clause not allowed with COPY TO`）、`CALL proc(args)`（`CallStmt`）与 `DO [LANGUAGE x] $$body$$`（`DoStmt`；**PA8 讨论项 2**：体不解析）、物化视图（`CreateMatViewStmt` cram 形态 + `create_mv_target` 全字段 + `REFRESH MATERIALIZED VIEW [CONCURRENTLY] [WITH NO DATA]`）、`CREATE [OR REPLACE] RECURSIVE VIEW v (cols) AS query`（`makeRecursiveViewSelect` 改写镜像 + `ViewStmt.recursive` 受控偏差 D-43）、`CREATE TABLE … OF type [(typed elements)] …`（`ofTypename` + 复用 `TypedTableElement`）、`CREATE TABLE … (LIKE tbl INCLUDING|EXCLUDING …)`（位掩码 + canonical 全列出；`ALL` = `PG_INT32_MAX` 哨兵）、`SET CONSTRAINTS {ALL|…} DEFERRED|IMMEDIATE`（`ConstraintsSetStmt`）；`stmt:` 门 8 臂放行（TRUNCATE/MERGE/COPY/SET CONSTRAINTS/DO/CALL/CreateMatViewStmt/RefreshMatViewStmt）、OF 桩门与 `CREATE TABLE ... LIKE` 门退役；`EXPLAIN|PREPARE MERGE` 白名单未扩维持拒绝（PA8 后续候选）；未新增 union 成员（`<mergewhen>` + 5 个 `<defelt>` 标签改指 `<node>`，D-42 口径；`core_YYSType` 1,352 B/`Node` 216 B 不变），同基准深探针 +34~36 KiB（深 SELECT 1967 KiB、30 层 ARRAY 2072 KiB；本片新构深探针：12 WHEN MERGE 2112 KiB、12 选项 COPY 1970 KiB、200 列 RECURSIVE VIEW 1982 KiB），全量门禁绿。第二十四片补 函数/过程/聚合/操作符/CAST/TRANSFORM 族（PA8）：`CREATE [OR REPLACE] FUNCTION|PROCEDURE` ×4（含 `RETURNS TABLE` 镜像 `mergeTableFuncParameters`/`TableFuncTypeName`、`IN/OUT/INOUT/VARIADIC` + 默认值、`SETOF` + `func_type` `%TYPE` 审计可达桩清零 3→0、全量 `createfunc_opt_item` ×5/`common_func_opt_item` ×17/`FunctionSetResetClause` ×2/`func_as` ×2；SQL 标准体 `RETURN expr` + `BEGIN ATOMIC … END` 按上游真解析为 `ReturnStmt`/`[[stmts]]`，外部语言串体保留原文不解析，PA8 讨论项 2）、`ALTER/DROP FUNCTION|PROCEDURE|ROUTINE`（`AlterFunctionStmt`/`DropStmt`/`ObjectWithArgs`）、`CREATE/DROP AGGREGATE`（新旧语法统一 `DefineStmt` + `aggr_args` 含 `(*)`/ordered-set/`makeOrderedSetArgs` VARIADIC 折叠 + `old_aggr_definition`）、`CREATE/ALTER/DROP OPERATOR`（`DefineStmt` + `AlterOperatorStmt` + `oper_argtypes` 含一元 `NONE` 与 `missing argument` 校验）、`CREATE/DROP CAST` ×3（`CreateCastStmt`/`CoercionContext`）与 `CREATE/DROP TRANSFORM`（`CreateTransformStmt`/`transform_element_list`/`transform_type_list`）；`stmt:` 门 10 臂放行 + `DefineStmt` 门收窄（`CREATE TYPE/COLLATION/TEXT SEARCH` 维持精确拒绝）；未新增 union 成员（`<objwithargs>`/`<defelt>`/`<fun_param>` → `<node>`、`<fun_param_mode>` → `<ival>`，D-42 口径；`CoreYySType` 1,352 B/`Node` 216 B 不变），帧探针 SELECT 1995 KiB（+28 KiB / 146 桩转正）、30 层 ARRAY 2093 KiB、20 参 16 语句函数 1999 KiB，语料 1,130 条（1,109 checked + 21 gaps，+60），70 套件全绿。第二十五片补 类型/枚举/OpClass 族（PA8）：`CREATE TYPE` 五形态（`AS (attrs)` → `CompositeTypeStmt`、`AS ENUM` → `CreateEnumStmt`、`AS RANGE` → `CreateRangeStmt`、壳/属性两臂 → `DefineStmt{OBJECT_TYPE}`）、`ALTER TYPE` 全族（enum `ADD VALUE [IF NOT EXISTS] [BEFORE|AFTER]`/`RENAME VALUE` → `AlterEnumStmt` ×4；composite `ADD|DROP|ALTER ATTRIBUTE` → `AlterTableStmt{objtype = OBJECT_TYPE}` + `alter_type_cmd` ×4）、`CREATE COLLATION` ×4（`DefineStmt` collation 臂含 `FROM` 形态）+ `ALTER COLLATION … REFRESH VERSION`、TEXT SEARCH 全族（CREATE ×4 `DefineStmt` + `AlterTSDictionaryStmt` + `AlterTSConfigurationStmt` 六形态）、`CREATE/DROP ACCESS METHOD`（`CreateAmStmt` + `am_type` `<chr>`→`<ival>` + `drop_type_name`）、OpClass/OpFamily 全族（`CreateOpClassStmt` + `opclass_item` ×5 含 FOR SEARCH/NIL 同形与 RECHECK 告警丢弃、`CreateOpFamilyStmt`、`AlterOpFamilyStmt` + `opclass_drop` ×2、`DropOpClassStmt`/`DropOpFamilyStmt`）、身份列选项族（`alter_identity_column_option` ×4 + AT_SetIdentity；上游同文案拒绝非法序列选项）；`stmt:` 门 11 臂放行/改节点门 + `DefineStmt` 门改纯节点门（语法可达拒绝清零）；未新增 union 成员（`<chr>`/`<defelt>` 改指既有通道，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变），帧探针 SELECT 2028 KiB（+33 KiB / 79 桩转正；REPLACE `list_make2` 折叠下沉辅助帧）、30 层 ARRAY 与 20 项 opclass 2048 KiB 可用，语料 1,188 条（1,167 checked + 21 gaps，+58），71 套件全绿。第二十六片补 触发器/规则/事件触发器族（PA8）：`CREATE [OR REPLACE] [CONSTRAINT] TRIGGER` 全族（`CreateTrigStmt` ×2 mirror parsenodes REL_16_16 全字段 + `TriggerActionTime` ×3/`TriggerEvents`·`TriggerOneEvent` ×7（重复事件上游同文案拒绝）/`TriggerWhen`/`TriggerReferencing` 族 ×9/`TriggerForSpec` 族 ×4/`TriggerFuncArgs` 族 ×7/`OptConstrFromTable` + `processCASbits` 镜像）、`ALTER TRIGGER … RENAME TO`（`RenameStmt{OBJECT_TRIGGER}`）与 `… [NO] DEPENDS ON EXTENSION`（`AlterObjectDependsStmt` + `opt_no` ×2；上游无 `ALTER TRIGGER ENABLE|DISABLE` 独立语句——`enable_trigger` 仅归 `AlterEventTrigStmt`，语法面即拒绝）、`DROP [IF EXISTS] TRIGGER … ON …`（on_any_name 两门转条件放行，POLICY/RULE 精确拒绝）、`CREATE [OR REPLACE] RULE`（`RuleStmt` + `RuleActionList` 族 ×9 + `event` ×4 判别值映射既有 `CmdType`，动作复用既有 stmt 面）、`CREATE EVENT TRIGGER`（含 `WHEN tag IN (…) [AND …]`）、`ALTER EVENT TRIGGER ENABLE|DISABLE|ENABLE [ALWAYS|REPLICA]`（`enable_trigger` ×4，字符码经 `<ival>`——D-42）+ `DROP [IF EXISTS] EVENT TRIGGER`（`drop_type_name` 臂 + 两门扩容）；`stmt:` 门 6 臂改节点门 + `RenameStmt` 门文案扩 TRIGGER；未新增 union 成员（`<defelt>`/`<chr>` 改指既有通道，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变），帧探针 SELECT 2042 KiB（2028 → +14 KiB / 70 桩转正 + 门臂改写）、本片新构探针：20 实参触发器与 12 语句 RULE 各 2041 KiB，语料 1,227 条（1,206 checked + 21 gaps，+39），72 套件全绿（D-44 门禁口径）。账本 `docs/ACTION-TRANSLATION.md`。第二十七片补 角色/权限/安全族（PA8）：`CREATE ROLE|USER|GROUP` ×3（`CreateRoleStmt{stmt_type, role, options}` + `RoleId`（保留角色名上游同文案拒绝）+ `OptRoleList`/`AlterOptRoleList` ×4 + `CreateOptRoleElem`/`AlterOptRoleElem` ×15——options 镜像 `makeDefElem` 键名（"superuser"/"createrole"/"isreplication"/"createdb"/"canlogin"/"bypassrls"/"inherit"/"connectionlimit"/"validUntil"/"password"/"rolemembers"/"addroleto"/"adminmembers"/"sysid"）；`UNENCRYPTED PASSWORD`/未知角色选项上游同文案拒绝）、`ALTER ROLE|USER` ×2（选项形态 action=+1）+ `ALTER ROLE|USER RoleSpec|ALL [IN DATABASE db] SET|RESET …` ×4（`AlterRoleSetStmt` + `opt_in_database` ×2 + `SetResetClause` ×2 复用 `VariableSetStmt` 面）+ `ALTER ROLE|USER|GROUP … RENAME TO` ×3（`RenameStmt{OBJECT_ROLE}` 三形态同 AST——canonical 取 `ALTER ROLE`；上游无 `ALTER ROLE … OWNER TO` 形态）、`GRANT/REVOKE` 全族（`GrantStmt` + `RevokeStmt` ×2 + `privileges` ×5 + `privilege_list` ×2 + `privilege` ×5（含 `ALTER SYSTEM` 特名）+ `privilege_target` ×21（裸名=TABLE 短形/DOMAIN/TYPE/LANGUAGE/LARGE OBJECT（`NumericOnly_list`）/PARAMETER（点分拼接）`ALL … IN SCHEMA` ×5）+ `grantee_list`/`grantee` ×4 + `opt_grant_grant_option`/`opt_granted_by` ×4）、`GRANT/REVOKE role` ×4（`GrantRoleStmt`——上游 `granted_roles` 承载 `privilege_list` 产物（`AccessPriv`，角色名在 `priv_name`）镜像照录；`grant_role_opt_*` ×6——`OPTION|TRUE` 同 AST 取 `<name> OPTION`）、`ALTER DEFAULT PRIVILEGES`（`DefACLOptionList`/`DefACLOption` ×5 + `DefACLAction` ×3 → `GrantStmt{ACL_TARGET_DEFAULTS}` + `defacl_privilege_target` ×6——ROUTINES 与 FUNCTIONS 同映射 OBJECT_FUNCTION，canonical 取 FUNCTIONS）、`CREATE/ALTER POLICY`（`CreatePolicyStmt`/`AlterPolicyStmt` + `RowSecurity*`/`row_security_cmd` ×16——缺省 roles = `[RoleSpec{PUBLIC,-1}]` 哨兵；缺省 PERMISSIVE/`FOR ALL` 同 AST 取短形；`unrecognized row security option` 上游同文案）+ `DROP [IF EXISTS] POLICY … ON …`（on_any_name POLICY 臂 + 两门扩容）、`SECURITY LABEL` ×10（对象类型白名单 = 已有 ObjectType 形态；`opt_provider`/`security_label` 改 `<node>` 承载 NULL；冷对象（FOREIGN TABLE/CONVERSION/STATISTICS/EXTENSION/PUBLICATION/SUBSCRIPTION）动作臂精确拒绝——后三臂同步产出 ObjectType 枚举值（可达静默桩维持 0））；`stmt:` 门 13 臂改节点门 + `RenameStmt` 门文案扩 ROLE + on_any_name 两门扩 POLICY；未新增 union 成员（`<rolespec>`/`<accesspriv>`/`<privtarget>`/`<defelt>` ×3/`<ival>`（defacl）/`<str>`（provider/label）改指既有 `<node>`/`<objtype>` 通道，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 11 变体全 Box），帧槽辅助 31 个新函数，帧探针 SELECT 2100 KiB（2042 → +58 KiB / 163 桩转正 + 16 门臂改写）、本片新构探针：grant（20 表×5 权限×12 角色）与 policy（12 角色）各 2092 KiB，语料 1,335 条（1,300 checked + 35 gaps，+94），73 套件全绿（D-44 门禁口径）。账本 `docs/ACTION-TRANSLATION.md`。第二十八片补 数据库/表空间/统计/维护族（PA8）：`CREATE DATABASE name [WITH] createdb_opt_list`（`CreatedbStmt` + `createdb_opt_list`/`createdb_opt_items`/`createdb_opt_item` ×7——选项镜像 `makeDefElem` 键名（owner/template/encoding/location/tablespace/connection_limit（两词关键字照录 "connection_limit"）/IDENT 裸名）；`opt_boolean_or_string` 值 = 裸 `Node::String`（上游 makeString）、`NumericOnly` 值 = `AConst`、`DEFAULT` 值 = NULL）、`ALTER DATABASE` ×4（`[WITH] createdb_opt_list` 两臂 + `SET TABLESPACE`（options = [DefElem("tablespace", String)]，同 AST 取专用形态）+ `REFRESH COLLATION VERSION`（独立节点 `AlterDatabaseRefreshCollStmt`，上游同））、`ALTER DATABASE name SET|RESET …`（`AlterDatabaseSetStmt` 复用 `SetResetClause`）、`DROP DATABASE [IF EXISTS] name [(options)]` ×4（`DropdbStmt` + `drop_option` FORCE）、`CREATE TABLESPACE`（`OptTableSpaceOwner` + LOCATION 服务端路径镜像原样——PA8 讨论项；`WITH (reloptions)` 维持 opt_reloptions 门既有拒绝）、`ALTER TABLESPACE SET|RESET reloptions`（`AlterTableSpaceOptionsStmt`）、`DROP TABLESPACE` ×2、`CREATE STATISTICS [IF NOT EXISTS] name [(types)] ON params FROM rels` ×2（`CreateStatsStmt` + `stats_params`/`stats_param` ×3 → 新节点 `StatsElem{name, expr}`；纯函数应用参数 canonical 裸形/其余带括号）、`ALTER STATISTICS … SET STATISTICS <n>` ×2、`DROP [IF EXISTS] STATISTICS`（object_type_any_name STATISTICS 臂转正 `ObjectType::StatisticExt` + DropStmt 两门白名单扩 STATISTICS）、`CLUSTER` ×4（`ClusterStmt`；verbose 短形/括号形同 AST——有关系取括号形、全库取 VERBOSE 短形；pre-8.3 ON 形态与 USING 同节点取 USING 形）、`REINDEX` 全形态 ×3（`ReindexStmt` + `reindex_target_*` ×4 经 `<ival>` 判别值 + `opt_reindex_option_list` ×2 + SCHEMA 臂语法常量 kind + CONCURRENTLY = params 尾 DefElem）、`CHECKPOINT`（叶节点）、`LOAD 'file'`（`LoadStmt` + `file_name`）、`ALTER SYSTEM SET|RESET`（`AlterSystemStmt`——generic_set/generic_reset 第二十片产物转正）；`stmt:` 门 14 臂改节点门 + DropStmt 两门文案扩 STATISTICS；未新增 union 成员（`<defelt>` ×2/`<selem>`/`<rolespec>` 改指 `<node>`，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 17 变体全 Box），帧槽辅助 25 个新函数，帧探针 SELECT 2144 KiB（与基线同档）、本片新构探针 createdb/stats 2135–2144 KiB，语料 1,396 条（1,352 checked + 44 gaps，+61），73 套件全绿（D-44 门禁口径）。账本 `docs/ACTION-TRANSLATION.md`。第二十九片补 服务端管理面（AST 镜像 PA8）：FDW 族（`CREATE FOREIGN DATA WRAPPER` + `fdw_option` ×4 + `opt_fdw_options`/`fdw_options`、`ALTER FOREIGN DATA WRAPPER` 两形态 + generic option 选项族 ×12——`create_generic_options` OPTIONS 臂拒绝转直译、`alter_generic_option_elem` SET/ADD 落 `DefElem.defaction`、`DROP k` = `makeDefElemExtended`）、SERVER 族（`CREATE [IF NOT EXISTS] SERVER [TYPE 't'] [VERSION 'v'|VERSION NULL] FOREIGN DATA WRAPPER … [OPTIONS (…)]` ×2 + `ALTER SERVER` 三形态（`has_version` 痕迹，`VERSION NULL` 显式渲染）+ `DROP SERVER`）、USER MAPPING 族 ×5（`auth_ident` 片 27 既有）、`IMPORT FOREIGN SCHEMA`（`ImportQual` 私有容器镜像为 Node 变体 + `FDW_IMPORT_SCHEMA_*` 判别值经 `<ival>`）、SUBSCRIPTION 族（`CREATE SUBSCRIPTION`（`opt_definition` 复用承载 WITH (opts)）+ `ALTER SUBSCRIPTION` 九形态（ENABLE/DISABLE 同 `Enabled` 节点、options = `enabled` 布尔 DefElem，上游同）+ `DROP SUBSCRIPTION`）、PUBLICATION 族（`CREATE PUBLICATION` 三形态 + `PublicationObjSpec` ×7 + `preprocess_pubobj_list` 全语义镜像（续接改写/裸名转 `PublicationTable`/schema 精化 + 上游同文案校验 ×5）+ `ALTER PUBLICATION` 四形态（AP_* + SET definition action = None）+ `DROP PUBLICATION`）、ALTER EXTENSION 族（`UPDATE [TO 'v']` + `ADD|DROP` 十三对象形态（object 形状上游同形；冷对象 FOREIGN TABLE/CONVERSION 桩臂 helper 精确拒绝））、`DROP OWNED`/`REASSIGN OWNED`；`opt_definition` WITH 臂转直译——约束五臂（UNIQUE/PRIMARY KEY 列级+表级/EXCLUDE）以上游同文案原位守门；TEXT SEARCH 族（片 25）核验全覆盖零新增；`stmt:` 门 17 臂改节点门 + `drop_type_name` 两门扩 SERVER/FOREIGN DATA WRAPPER/PUBLICATION；未新增 union 成员（6 个 `%type` 标签改指 `<node>`/`<ival>`，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 20 变体全 Box），帧槽辅助约 40 个新函数，帧探针 SELECT 基线 2160 → 2200 KiB（+40 KiB）、fdw/pub 全展开探针 2200 KiB 同档，语料 1,396 条（1,352 checked + 44 gaps）→ 1,485 条（1,436 checked + 49 gaps，+84），74→75 套件全绿（D-44 门禁口径）。账本 `docs/ACTION-TRANSLATION.md`。第三十片补 ALTER 三大族全对象覆盖（PA8）：`ALTER … RENAME TO`（`RenameStmt` 37 桩臂全译——AGGREGATE/FUNCTION/PROCEDURE/ROUTINE/OPERATOR 签名形态、COLLATION/CONVERSION/DOMAIN/STATISTICS/TEXT SEARCH ×4/TYPE any_name 形态、FDW/LANGUAGE/PUBLICATION/SERVER/SUBSCRIPTION/EVENT TRIGGER 单名形态、OPCLASS/OPFAMILY lcons 形态、DATABASE/SCHEMA/TABLESPACE 裸名形态、POLICY ×2/RULE 宿主形态、FOREIGN TABLE 关系 ×2、VIEW/MATVIEW/FOREIGN TABLE 列 ×6、DOMAIN RENAME CONSTRAINT、TYPE RENAME ATTRIBUTE（behavior 字段）；补 `RenameStmt.object`/`behavior` 上游字段）、`ALTER … SET SCHEMA`（`AlterObjectSchemaStmt` 27 臂全译）、`ALTER … OWNER TO`（`AlterOwnerStmt` 24 臂全译，含 SERVER/FOREIGN DATA WRAPPER；`newowner: RoleSpec`）；`stmt:` 三门退役改直通；未新增 union 成员（19 个帧槽 helper 全走既有通道，D-42；`CoreYySType` 496 B/`Node` 216 B 不变，ObjectType +5 变体），帧探针 SELECT 基线 1216 → 1232 KiB（+16 KiB 一步进档）、新构探针 7 项全部同档 1232 KiB（默认 2 MiB 照常），语料 1,485 条 → 1,574 条（1,525 checked + 49 gaps，+89），全量门禁默认 2 MiB 栈绿。账本 `docs/ACTION-TRANSLATION.md`。第三十一片补对象管理收尾（PA8）：COMMENT ON 全对象族（CommentStmt ×18 + object_type_any_name FOREIGN TABLE/CONVERSION + object_type_name_on_any_name RULE + type_name_list ×2 + comment_text `<node>` NULL）、DROP ROLE/USER/GROUP（DropRoleStmt）、CREATE/ALTER DOMAIN（SplitColQualList + 七形态 AlterDomainStmt subtype）、CREATE LANGUAGE（参数缺失→CreateExtensionStmt）、CREATE EXTENSION（SCHEMA/VERSION/CASCADE + FROM 上游同文案拒绝）、CREATE FOREIGN TABLE 四形态（base.relkind='f'）、ALTER GROUP ADD|DROP USER（上游同形 AlterRoleStmt action±1）、CREATE ASSERTION（AST 镜像 Constraint Assertion）、ALTER TYPE SET + DEPENDS ON EXTENSION 全对象族、TABLESAMPLE（RangeTableSample）；72 桩转正（TODO 138→66），10 新节点族全 Box（CoreYySType 496 B/Node 216 B），29 public + 2 private 帧槽 helper，PA9 帧恒定栈探针 select/comment/domain/foreign/tablesample 全 64 KiB，语料 1,574→1,658（1,525→1,614 checked + 44 gaps），parser_gen.rs 147,438→147,492 行 sha `1182d0b6…`→`01f57279…`，`regen --check pg` 字节一致，77 套件全绿（820 通过/0 失败/12 ignored，无 RUST_MIN_STACK）。第三十二片补最终收尾（PA8，`TODO(adapt)` = 0）：XMLTABLE 全族（`RangeTableFunc`/`RangeTableFuncCol`/namespaces + `table_ref` 2 臂，17 桩转直译）、ALTER TABLE 剩余 25 个 `alter_table_cmd` 子命令（23 个新 subtype；`column_compression`/`columnDef.compression` 同步转直译）、`ALTER TABLE|INDEX|MATERIALIZED VIEW ALL IN TABLESPACE`（上游 `AlterTableMoveAllStmt` 全字段）与 `ALTER SEQUENCE|VIEW|MATERIALIZED VIEW|FOREIGN TABLE` 宿主形态（`AlterTableStmt` 14 臂）、`CREATE CONVERSION`（`CreateConversionStmt`）；内部 parser mode 9 臂（parse_toplevel 5 + PLpgSQL_Expr + PLAssignStmt + plassign_target 2）转显式精确拒绝；66 桩清零（57 直译 + 9 显式拒绝），4 个新节点族全 Box（Node 216 B/CoreYySType 496 B 不变），`TODO(adapt)` 66→0（`yyerror(` 322→331），parser_gen.rs 147,492→147,598 行 sha `01f57279…`→`bf17f162…`，`regen --check pg` 字节一致；语料 1,658→1,717 条（checked 1,614→1,675，gaps 44→42）；PA9 帧恒定 64 KiB（select/xmltable/alter_table/alter_all/conversion 栈探针 64 KiB 全过，无 RUST_MIN_STACK）；全量门禁 78 套件全绿（828 通过/0 失败/13 ignored）；账本 §4.32 + §5 + §6 #35。 第三十三片补 DML/词法收尾（regress 缺口驱动）：DEFAULT→SetToDefault（INSERT VALUES/UPDATE/行赋值/`SELECT DEFAULT`）；INSERT/UPDATE 目标列 indirection（`ResTarget.indirection` 复用 `A_Indices`，下标/切片/字段链/混合链与行赋值全通）；U& 字符串/标识符解码（`base_yylex` 归约 `USCONST→SCONST`/`UIDENT→IDENT`，`str_udeescape` 镜像默认 `\` 与 UESCAPE 字符、代理对、精确错误文案/span，canonical 输出解码后的普通字符串/标识符）；REL_16_16 确认 `CREATE OptTemp VIEW` 存在，TEMP/UNLOGGED CTAS（SELECT/EXECUTE）与 VIEW（普通/OR REPLACE/RECURSIVE）转正；块注释按 scan.l `xcdepth` 嵌套 + `scripts/regress-sample.sh` 块注释切分状态机（含 `OUT`/`SQLDIR` 离线验证入口，临时样本 2,317 条硬错位 0、comments 伪影消失）；`parser_gen.rs` 147,598→147,495 行 sha `bf17f162…`→`d7cb91d4…`（`TODO(adapt)` 维持 0，`yyerror(` 331→320），语料 1,717→1,759 条（checked 1,675→1,719，gaps 42→40），PA9 帧恒定 64 KiB（select/dml_lex 探针 64 KiB 过），全量门禁 79 套件全绿（842 通过/0 失败/14 ignored）；账本 §4.33 + §5 + §6 #36。第三十四片按 regress 缺口收口：DROP TYPE/DOMAIN（`type_name_list` → `DropStmt.objects` 的 `Node::TypeName`；`removeType = OBJECT_TYPE|OBJECT_DOMAIN`）、表级 `OptWith: WITH reloptions`（`CreateStmt.options` / CTAS `IntoClause.options`，复用片 21 `reloptions` 管线）、VIEW `WITH [LOCAL|CASCADED] CHECK OPTION`（`opt_check_option` → `ViewStmt.withCheckOption`：NO=0/LOCAL=1/CASCADED=2；recursive 视图按上游专属文案 `WITH CHECK OPTION not supported on recursive views` 拒绝）；`parser_gen.rs` 147,495→147,498 行 sha `d7cb91d4…`→`febecca0…`（`TODO(adapt)` 维持 0，`yyerror(` 320→314），语料 1,759→1,774 条（checked 1,719→1,736，gaps 40→38），临时 regress 副本缺口 65→56（硬错位 0；committed 快照未改），PA9 帧恒定 64 KiB（新增 drop_rest 探针 + select/dml_lex 复跑 64 KiB 过），全量门禁 80 套件全绿（849 通过/0 失败/15 ignored）；账本 §4.34 + §5 + §6 #37。第三十五~三十五.六片补 `$N` 参数引用 `ParamRef`、对齐机制升级（SQLSTATE/LOCATION 分类 + 双拒绝消息对齐 + allium 规格 conformance）。第三十六片补 oracle 缺口 11 条逐族转正：VARIADIC 实参 / 命名实参 `NamedArgExpr` / `opt_collate_clause`（函数表列定义与 ALTER COLUMN·ATTRIBUTE TYPE COLLATE）/ IDENTITY 序列选项 / `SECURITY LABEL` 可达对象 6 族 / `DROP RULE` / `opt_reloptions`（TABLESPACE·INDEX·VIEW·MatView WITH）与约束级 `WITH` 五臂 / `ALTER EXTENSION` FOREIGN TABLE·CONVERSION；`parser_gen.rs` 147,511→147,453 行 sha `7086634e…`→`6f581821…`（`TODO(adapt)` 维持 0，`yyerror(` 315→302），语料 1,785→1,818 条（checked 1,745→1,789，gaps 40→29；oracle 缺口 11→0、硬错位 0），PA9 帧恒定 64 KiB（`oracle_gaps` 探针 64 KiB 过），全量门禁 83 测试目标（82 套件 + doc-tests）全绿（867 通过 / 0 失败 / 17 ignored）；账本 §4.37 + §5 + §6 #38。 |
| P2 MySQL | 🚧 第四十一片完成（2026-12-16；regress 剩余 200 条缺口逐族转正，regress 缺口 200→0、oracle/硬错位仍 0） | 语法源 = TiDB parser.y @ v8.5.0（许可结论见上）；fork bison 直出 `src/dialect/my/parser_gen.rs`（146,558 行，sha256 `5edd11d2…`，593 桩，`yyerror(` 1,101，`yyaction_*` 动作子函数 1,995，bison 0 冲突；MySQL 26.10 oracle 基建（`scripts/mysql-oracle.sh`/`scripts/mysql-probe.sh` + `tests/my_oracle_align.rs` + `tests/corpus/my_oracle.json` 667 条快照）片 37 建立；片 38 把剩余 22 条 gap 逐族转正：对齐终态 total=667 / 双接受 629 / 双拒绝 35（generic 35 / exact 0 / mismatch 0）/ prepare-valid 3（接受 3 / 缺口 0）/ 本仓缺口 0 / 硬错位 0，语料 checked 630 / gaps 37。片 39 把 regress 诊断/元语句族 419 条（EXPLAIN 234 / DESCRIBE 12 / DESC 6 / SHOW 167）转正并顺手补 SELECT STRAIGHT_JOIN 选项与 MATCH…AGAINST（共消 433 条）：my_regress total=4557 / 双接受 4064 / 双拒绝 36（generic 36 / exact 0 / mismatch 0）/ 本仓缺口 457 / 硬错位 0；my_oracle 仍 667 / 629 / 35 / 3 / 缺口 0 / 硬错位 0；语料仍 checked 630 / gaps 37）；片 40 把 regress utility/管理/事务语句族（EXECUTE/PREPARE/DEALLOCATE/ANALYZE/FLUSH/USE/CALL/DO/LOAD/TRUNCATE/GRANT/CHECK/LOCK/UNLOCK/START/ROLLBACK 等 223 条）与 DROP PREPARE 23 条、CONVERT USING 10 条转正：my_regress total=4557 / 双接受 4320 / 双拒绝 37（generic 37 / exact 0 / mismatch 0）/ 本仓缺口 200 / 硬错位 0；my_oracle 仍 667 / 629 / 35 / 3 / 缺口 0 / 硬错位 0；语料仍 checked 630 / gaps 37；spec 5224 行（raw_syntax 72 / generic 72）全绿）；片 41 把 regress 剩余 200 条缺口逐族转正（字符集 introducer/CAST charset/列 charset·collate·ON UPDATE·INVISIBLE、CREATE/DROP DATABASE\|USER\|PROCEDURE\|FUNCTION\|TRIGGER、SELECT 选项/INTO/锁子句、VALUES()/行别名/@var:=、SET TRANSACTION、超 i64 字面量、TEMPORARY/索引提示/FULLTEXT/空间类型/UNION 选项/括号 CTAS/派生列别名等）：my_regress total=4557 / 双接受 4520 / 双拒绝 37（generic 37 / exact 0 / mismatch 0）/ 本仓缺口 0 / 硬错位 0；my_oracle 仍 667 / 629 / 35 / 3 / 缺口 0 / 硬错位 0；语料仍 checked 630 / gaps 37；spec 5224 行全绿）。词法 + AST + 动作直译 ≥745 臂（首片 48 + WHERE 31 + ORDER/LIMIT 18 + JOIN 6 + GROUP/HAVING/聚合 16 + 集合运算 19 + DML 32 + 算术/一元/普通函数 13 + DDL 89 + CASE/CAST 27 + 查询组合 26 + JOIN/DML 扩展 13 + 窗口/关键字函数 63 + DDL 类型 54 + DML/查询杂项 25 + 算术补全/CAST 44 + 聚合窗口/JOIN 剩余 12 + DML/DDL 剩余/变量 51 + DDL 余项 155+）；显式拒绝臂 + 防御性拒绝见账本 §5/§6.1（`yyerror(` 1,101）。覆盖：SELECT 五形态、WHERE 全表达式、算术（含位运算/DIV/MOD/`\|\|`/`&&`/INTERVAL 日期算术）、普通/关键字函数、CASE/CAST/CONVERT（含 YEAR/JSON/DOUBLE/FLOAT/REAL 目标）、DISTINCT/GROUP BY/HAVING/ORDER/LIMIT、聚合全族（位聚合/方差族/GROUP_CONCAT 排序）、窗口（帧含 INTERVAL 边界）、JOIN 全族、集合运算（含 TABLE 操作数）、查询组合（CTE/子查询/派生表无别名）、DML 全族（多表/SET/优先级/PARTITION/DEFAULT/IGNORE/REPLACE/ON DUPLICATE/ORDER BY/LIMIT）、DDL（CREATE TABLE 类型矩阵+表选项族+LIKE+分区定义族、生成列、FK 全族、CHECK、函数索引、AUTO_INCREMENT、视图族、CREATE INDEX USING/DROP INDEX、ALTER 全族含分区管理）、变量/参数（@var/@@var/?/SET 语句族含 SET NAMES/CHARSET）；片 38 再补模式限定函数/UDF 实参别名/限定通配符/`VALUES ROW(…)`/括号表引用/LATERAL/表达式 COLLATE/ENUM·SET·JSON·BIT·YEAR·VECTOR·LONG VARCHAR/VIEW CHECK OPTION/DATE_ADD·ADDDATE·括号 INTERVAL/GROUP_CONCAT OVER；片 39 再补 EXPLAIN/DESCRIBE|DESC/SHOW 全族（ShowStmt 24 目标/41 过滤臂、FORMAT=tree/ANALYZE/FOR CONNECTION、GRANTS/PROFILE/USER/ROLE、`SELECT STRAIGHT_JOIN`/`MATCH … AGAINST`）；TiDB 专有面（FORCE AUTO_INCREMENT/AUTO_ID_CACHE/SHARD_ROW_ID_BITS/TTL/hint 词法 Unsupported/RTREE|HYPO/重分区/DEFINER VIEW 等）显式拒绝。端到端 + canonical unparse + golden 全绿。账本 `docs/ACTION-TRANSLATION-MYSQL.md` |

- **P2 MySQL 语料/fuzz（2026-12-13）**：`tests/my_corpus.rs` 对
  `tests/corpus/my_compat.txt`（579 distinct canonical statements，覆盖
  SELECT/字面量/运算符/函数/CASE/CAST/聚合（含 GROUP_CONCAT 排序与
  BIT/STDDEV/VAR 聚合族）/JOIN（含 NATURAL/USING/FULL/STRAIGHT_JOIN 与
  无别名派生表）/GROUP/HAVING/ORDER/LIMIT/集合运算（含
  `TABLE` 操作数）/查询组合/DML（含 REPLACE/ON DUPLICATE/IGNORE/
  UPDATE-DELETE ORDER+LIMIT/多表 UPDATE/DELETE/`INSERT … SET`/DELETE 修饰）/
  窗口（OVER/WINDOW/帧含 `INTERVAL` 边界/具名窗口函数）/聚合 DISTINCT/FILTER/
  关键字函数/IS TRUE/DDL 类型片（列选项/CHECK/视图/CTAS/类型矩阵/
  CAST BINARY）/DUAL/十六进制/行构造器/`TABLE t`/多语句/位运算与
  `INTERVAL` 算术/CAST YEAR·JSON·DOUBLE·FLOAT）做
  parse→unparse→parse：**checked 544，gaps 35**
  （第十七片：2 个旧无别名派生表 gap 转 checked + 9 个新负例 gap——
  `FROM f(a)`、`LATERAL` 两形态、`BIT_AND(DISTINCT …)`、`STDDEV_POP(a, b)`
  、单边界 `FOLLOWING`、`BETWEEN` 缺 `AND`、帧 `?`、`GROUP_CONCAT … OVER`；
  35 个全部为显式未支持族——含既有 ENUM/SET/JSON/BIT/YEAR/VECTOR 列类型、
  `CHAR BINARY`、视图修饰、`CAST … BIT/VECTOR` 与表函数等负例；
  `tests/corpus/my_compat.gaps` 快照必须逐行一致，`UPDATE_GAPS=1` 重生成）；
  AST（含 offset 字节位置）与二次 unparse 均要求不动点。
  `tests/my_fuzz.rs` 用 std-only xorshift64（种子 `0x9E3779B97F4A7C15`）
  跑 2000 轮 token 串/随机字节（`from_utf8_lossy`）/截断·删除·复制·插入变异
  ＋ supported 语句全前缀，`catch_unwind` 断言 `parse`/`unparse` 无 panic。

## P0（SQLite 3.50.4）——已完成

| 步骤 | 状态 | 说明 |
|---|---|---|
| 上游语料入库 | ✅ | parse.y / tokenize.c / mkkeywordhash.c / lemon.c / lempar.c @ version-3.50.4 |
| regen：上游 lemon 本体产表 + 机械提取 | ✅ | 表与 parse.c 逐值同构（见 DEVIATIONS D-1 的 bison→lemon 转向记录） |
| 词法器移植（tokenize.c） | ✅ | 含 WINDOW/OVER/FILTER 上下文分析、QNUMBER（`_` 分隔符）、EOF 注入协议；12 项单测 |
| LALR 运行时（lempar.c 移植） | ✅ | 查表/SHIFTREDUCE/fallback/wildcard/错误位置逐行对齐；步数护栏 |
| sltAST + 动作直译 | ✅ | 409 规则：支持面直译；vtab 族显式 Unsupported；`{NEVER-REDUCE}`/单元规则消除语义对齐 |
| 验收测试 | ✅ | 见下「验收基线」 |

### 验收基线（2026-11-26，全绿）

- **slt 语料**：`tests/slt/dendro/*.slt` 全部 274 条 statement 与 python sqlite3(3.46.1)
  oracle 分类基线**零错位**——231 条 SQLite 语法全部解析成功，43 条 dendro 扩展语法
  （BRANCH/USE/CHECKPOINT/MERGE/GRANT/REVOKE/DECLARE/CLOSE/CREATE OR REPLACE VIEW/
  FOR SYSTEM_TIME）全部响亮拒绝（带位置）。
- **缺口形态 golden**（tests/gaps_golden.rs + tests/corpus/gaps/*.txt）：
  GLOB ✓、PRAGMA table_info(t) ✓、PRAGMA journal_mode=WAL ✓、INDEXED BY ✓、
  NOT INDEXED ✓、窗口 frame EXCLUDE ✓、upsert（target+where+do-update+where）✓、
  RETURNING ✓。**7 个 sqlparser 缺口中 SQLite 侧全部覆盖**；
  SHOW VARIABLES LIKE 与 SET @a:=1 属 MySQL 语法，随 P2 验收。
- **round-trip 不动点**：48 个代表性形状（SELECT/DML/表达式族/DDL 约束/索引/视图/CTE-DML）
  AST→文本→再解析紧凑渲染同构（tests/roundtrip.rs）。
- **错误位置**：SELEC 1（near "SELEC"）、跨行偏移、非法 token（!）、incomplete input、
  Unsupported 带产生式名（tests/error_spans.rs）。
- 测试合计 21 个用例 0 失败，编译零警告。

### 前缀 fuzz 回归（2026-12-12）

- `tests/sqlite_fuzz.rs`：随机 token/字节/变异 2000 轮 + supported 语句截断前缀 +
  **全部 corpus 语句的截断前缀**（每 3 个 char 边界）均不得 panic。
- 首轮暴露并修复 7 处动作直译缺陷（详见提交）：`WITH RECURSIVE` 栈槽错位、
  `COLLATE`/`FOREIGN KEY`/`ALTER TABLE`/`setlist` 向量 rhs 索引、
  `DEFAULT scantok` 取值类型、`WINDOW` 多定义与 `conslist` 的 None 归一。
- unparse 补齐 `OVER name` 与 `WINDOW ... AS (...)`，窗口语句回到往返同构。
- corpus e2e：checked 1300→**1408**，gaps 858→**849**，panic gap **0**；
  回归下限提高到 1400。

### unparse 覆盖补全（2026-12-12）

- 目标：把**已能解析**的形状补齐 canonical 重建，不做新解析特性。
- 表达式：按 SQLite 优先级加必要括号（OR<AND<NOT<比较<位<加减<乘除<CONCAT<PTR<
  COLLATE<一元<ISNULL/NOTNULL），修复 `(a+b)*c`、`(x<<1)<<(y<<1)`、`(1/0) IS NULL`、
  `NOT (a AND b)` 等 reparse/漂移；补 `f(*)`（num 星号）、RAISE、IN 表值函数。
- DML：INSERT 的 `OR REPLACE/IGNORE/...`、UPSERT SET 列表（原先误用 selcollist）、
  链式 `ON CONFLICT`、`RETURNING` 位置（upsert 之后）；UPDATE/DELETE 的 `OR`、
  `INDEXED BY`/`NOT INDEXED`、`FROM`、`RETURNING`；DML 目标表 `AS alias`。
  修复 `WITH [RECURSIVE] … INSERT/UPDATE/DELETE` 前置 CTE 在动作层被丢弃。
- DDL：CREATE TABLE 列/表约束（PK/UNIQUE/CHECK/FK/REFERENCES、命名约束、冲突子句、
  DEFAULT/COLLATE/生成列）、WITHOUT ROWID/STRICT、AS SELECT；CREATE INDEX
  （UNIQUE/IF NOT EXISTS/表达式/COLLATE/ASC/DESC/部分 WHERE）；CREATE VIEW；
  CREATE TRIGGER 及 trigger body；DROP/PRAGMA/事务/ATTACH/VACUUM/ANALYZE/REINDEX/
  ALTER/EXPLAIN。
- 顺手修复动作直译缺陷：`nm dbnm` 的 schema/表名映射反向（`split_dbnm`）、
  xfullname 的 `nm DOT nm`/`nm AS nm` rhs 槽位（含字面 token）误读、
  `WITH RECURSIVE` 的 recursive 标志在 `with` 非终结符上丢失。
- `render_compact` 真正抹去 span（此前 Insert/Update/Delete 的 table 名与
  CREATE TABLE 约束的 Expr 走 `Debug` 泄漏 span），与文档契约一致。
- corpus e2e：checked 1408→**2230**（另有 4 条 SQLite 也判非法的负例），gaps 849→**4**（全部为 `parse`：
  trigger 语料缺 `END`、非法/扩展语法），ast-drift/reparse/rebuild-unsupported **归零**；
  回归下限提高到 2225、gaps 上限 10；清理 24 条把 `--` 注释与 SQL 拼在
  一行导致“空解析空重建”的污染语料。
- 语料行按 `;` 切分会截断 CREATE TRIGGER 体；补全 24 条 `; END;` 后
  全部可解析（checked +24）。
- 差分审计 `tests/sqlite_oracle.rs`（双向，无 python3/sqlite3 时跳过）：
  接受的 2230 条 SQLite 均认可（误接受 0）；unparse 重建文本亦被 SQLite 接受
  （重建语法错误 0）；拒绝的 4 条 SQLite 也判语法错误（误拒绝 0）。
- 生成列（`GENERATED ALWAYS AS … STORED` / `AS … VIRTUAL`）此前被 `%fallback`
  并入类型名并丢弃表达式；现按 `GENERATED ALWAYS` 上下文禁用 fallback，并补齐
  `ccons ::= GENERATED ALWAYS AS generated` / `AS generated` 动作。

### 已支持面（P0）

SELECT 族（复合/CTE/joins/子查询/窗口含 EXCLUDE/FILTER/DISTINCT/VALUES/ORDER/LIMIT）；
表达式全集（算术/比较/逻辑/LIKE 家族/BETWEEN/IN/CASE/CAST/COLLATE/EXISTS/RAISE/
变量/blob/qnumber/CTIME/向量/函数含 DISTINCT+FILTER+OVER）；INSERT（含 upsert 全形/
RETURNING）；UPDATE/DELETE（含 orconf/INDEXED BY/FROM/RETURNING）；CREATE TABLE（列
约束族/生成列/表约束/WITHOUT ROWID/STRICT/AS SELECT）；CREATE INDEX/VIEW/TRIGGER；
DROP 族；PRAGMA；事务/SAVEPOINT；ATTACH/DETACH/VACUUM/ANALYZE/REINDEX；ALTER 族；
EXPLAIN。

### 未支持清单（P0，显式 Unsupported）

- 虚拟表族：`create_vtab ::= …`、`vtabarg*`、`anylist`（13 条规则）——
  `CREATE VIRTUAL TABLE … USING …` 返回 Unsupported（带产生式名）。
- 注意：SQLITE_ENABLE_ORDERED_SET_AGGREGATES（WITHIN GROUP）按默认 build 未编译进语法。

## 机制修订记录

- 2026-11-26 初版：剥 C 动作出通用产生式树、事后 lowering（已否决）。
- 2026-11-26 修订：goyacc 式直译（表数据 + 栈机器 + 动作分派 + 上游节点镜像 AST）。
- 2026-11-26 表源定案：SQLite 的 LALR 表**由上游 lemon 本体生成**（bison 的 LALR
  合并与 r/r 裁决与 lemon 不同，微型歧义语法 16 状态/3 冲突 vs 10 状态/0 冲突，
  且 BETWEEN/AND 家族会裁出与 SQLite 语义相反的树）；PG/MySQL 上游本就用 bison，
  走 bison 表提取。详见 DEVIATIONS D-1。

## P1 换装落地状态（2026-12-01）

- **fork bison 直出管线已通**：scripts/adapt-for-rust-bison.py（机械变换：
  prologue/epilogue 摘除另存、%union->api.value.type+%code top 壳、遗留声明
  剥离、动作 C -> 行注释桩）-> grammar/pg/adapted/gram_adapt.y ->
  coreseekdev/bison feat/lalr1-rust `-L rust` -> src/dialect/pg/parser_gen.rs
  （51,935 行，rustc -D warnings 零告警，已入库并模块注册）。
- 下一步：YyLexer 接胶（lexer.rs -> 解析器入口）+ 端到端 smoke
  （SELECT 1; accept / SELEC reject）；随后按规则族分批手译
  （每批：// C: 注释替换为 Rust 动作 + core_YYSType 补字段 + golden）。

### PP10b 首片（2026-12-12）

- `SELECT <integer-literal>` 端到端 AST：16 条规则直译（`parse_toplevel` /
  `stmtmulti` ×2 / `stmt: %empty` / `select_no_parens` / `select_clause` /
  `simple_select(R1)` / `a_expr: c_expr` / `c_expr: AexprConst` /
  `opt_target_list` ×2 / `target_list` ×2 / `target_el(R3)` /
  `AexprConst: Iconst` / `Iconst: ICONST`）。
- 机制与账本：`docs/ACTION-TRANSLATION.md`（编号映射、重生成命令、覆盖表、
  默认值风险表）；入口 `pg::parse()`，AST 在 `src/dialect/pg/ast.rs`。
- 测试：`tests/pg_ast_select.rs`（AST 形状/位置/分号 stmt_len + SELEC 负例）。

### PP10b 第二片（2026-12-12）

- 非整数常量（SCONST/FCONST/BCONST/XCONST/TRUE/FALSE/NULL）+ 列引用
  （`col`/`schema.col`/`t.*`）+ target 别名（`AS ColLabel`/`BareColLabel`）：
  新增 28 条直译（累计 44 条）。
- `pg::unparse()`（`src/dialect/pg/unparse.rs`）对已支持子集做 canonical 重建；
  `tests/pg_consts_roundtrip.rs` 验证 AST 字段/位置、canonical 文本与
  `parse -> unparse -> parse` 同构，并覆盖负例 span 与下标族显式拒绝。
- 剩余：2,133 个动作臂仍为桩；未译 = bison 默认 `$$ = $1`（会静默空值）。
  下一批：类型化字面量（当前静默桩）→ `SELECT *` → FROM/WHERE 族。
  账本与重生成结果见 `docs/ACTION-TRANSLATION.md` §2/§5。
- 资源注记：`parser_gen.rs` 单文件 ~55k 行，rustc 在 1G `ulimit -v` 下 SIGABRT；
  编译按 HANDOFF 用 16G，测试二进制仍按 1G 运行。

### PP10b 第四片（2026-12-12）

- `SELECT DISTINCT` / `DISTINCT ON (…)`、`ORDER BY`（ASC/DESC、NULLS
  FIRST/LAST、默认方向）、`LIMIT`/`OFFSET`（`LIMIT n`、`LIMIT ALL`、
  `OFFSET n`、`FETCH FIRST … ONLY`、`FETCH … WITH TIES`）、
  `GROUP BY`（含 `DISTINCT`/`ALL`）/`HAVING`：新增 61 条直译
  （累计 133 条），并新增 23 条显式拒绝（WITH / SELECT INTO / WINDOW /
  FOR UPDATE-SHARE / ORDER BY USING / grouping set 族 / LIMIT #,# /
  带符号 FETCH 值），累计拒绝 105 条，剩余桩 1,939 条。
- AST：`SelectStmt` 补 `distinct_clause` 语义（`[Empty]`=DISTINCT）、
  `sort_clause`（`SortBy`）、`limit_offset`/`limit_count`/`limit_option`、
  `group_clause`/`group_distinct`/`having_clause`；新增
  `SortByDir`/`SortByNulls`/`LimitOption`/`SetQuantifier`/`SelectLimit`/
  `GroupClause`；`insertSelectOptions` 逐条镜像为
  `SelectStmt::insert_select_options`。
- unparse：`SELECT [DISTINCT [ON]] … [GROUP BY] [HAVING] [ORDER BY]
  [LIMIT] [OFFSET]` canonical 重建；`LIMIT ALL`→`LIMIT NULL`、
  `FETCH FIRST n ROWS ONLY`→`LIMIT n`，无计数 FETCH 保留 `location=-1` 形态。
- 测试：`tests/pg_distinct_order_limit.rs`（19 例：AST/位置、方向与 NULLS、
  canonical 文本、`parse -> unparse -> parse` span 同构、负例 span、显式拒绝）。
  全量 `cargo test -p dendro-parse` 通过。
- 生成物：`parser_gen.rs` 55,984 行，sha256
  `d2827735b156802c3bc3ac7b243032fdf9942804732517bf0266862a398356c9`。
  账本见 `docs/ACTION-TRANSLATION.md` §4.3/§5。

### PP10b 第五片（2026-12-12）

- FROM 的 JOIN 族：`CROSS JOIN`、`[INNER] JOIN … ON`、
  `LEFT/RIGHT/FULL [OUTER] JOIN … ON`，含括号连接树
  （`'(' joined_table ')'` 与 `'(' joined_table ')' alias_clause`）与链式连接：
  新增 13 条直译（累计 146 条），新增 3 条显式拒绝（`NATURAL JOIN` ×2、
  `JOIN … USING (…)` ×1），累计拒绝 106 条，剩余桩 1,925 条。
- AST：新增 `JoinExpr`（`jointype/is_natural/larg/rarg/using_clause/
  join_using_alias/quals/alias/rtindex`）与 `JoinType`
  （`Inner/Left/Right/Full/Cross`）；`Node::JoinExpr`；`CoreYySType` 补
  `jexpr`/`jtype`。上游 `JoinExpr` 无 `location`，区间由子节点携带。
  `CROSS JOIN` 上游归 `JOIN_INNER`，本镜像保留 `Cross` 以区分书写形态
  （语义等价，偏差登记 `docs/DEVIATIONS.md` D-32）。
- unparse：`FROM` 连接树 canonical 重建（`INNER`/`OUTER` 省略、连接别名
  括号化、右子树连接树加括号、`CROSS JOIN` 无 `ON`）。
- 测试：`tests/pg_join_roundtrip.rs`（12 例：AST/位置、各 jointype、
  表别名与连接别名、括号/链式、ON 与 WHERE 同一 `a_expr`、canonical 文本、
  `parse -> unparse -> parse` span 同构、负例 span、NATURAL/USING/
  LATERAL/TABLESAMPLE/函数表/子查询显式拒绝）。
  `tests/pg_from_where_roundtrip.rs` 的 JOIN 拒绝断言改为 LATERAL。
  全量 `cargo test -p dendro-parse` 通过（16G 编译 / 1G 运行口径）。
- 生成物：`parser_gen.rs` 56,018 行，sha256
  `89765ca556d76527027a3a01e9f672539d3b4469a7e7e00a1fde2cf4d05ca494`。
  账本见 `docs/ACTION-TRANSLATION.md` §4.4/§5。

### PP10b 第六片（2026-12-12）

- 表达式族：布尔逻辑 `AND`/`OR`/`NOT`（含上游 `makeAndExpr`/`makeOrExpr`
  扁平化与 `NOT_LA` 前瞻）、`IS [NOT] NULL`（含 `ISNULL`/`NOTNULL`）、
  `[NOT] IN (expr_list)`、`[NOT] BETWEEN [SYMMETRIC] … AND …`、
  `[NOT] LIKE/ILIKE [ESCAPE]`（ESCAPE 按上游包 `like_escape` FuncCall）、
  算术/一元 `+ - * / %`（`doNegate` 常量折叠）、通用函数调用
  `f(...)` / `f(... ORDER BY ...)` / `count(*)` / 限定函数名。
  新增 62 条直译（累计 208 条）；新增 22 条显式拒绝（`FILTER` / `OVER` /
  `WITHIN GROUP` / 聚合 `DISTINCT` / `VARIADIC` / 命名实参 / SQL 特殊函数
  语法 / JSON 聚合 / IN 子查询），并保留 31 条 `a_expr` 与 10 条 `c_expr`
  未译族拒绝；累计拒绝 98 条，剩余桩 1,871 条。
- AST：新增 `BoolExpr`（`BoolExprOp::{And,Or,Not}`，n 元 args）、
  `NullTest`（`NullTestType`）、`FuncCall`（`funcname/args/agg_order/
  agg_filter/over/.../funcformat/location`）、`WindowDef`、
  `Node::List(Vec<Node>)`（上游 `List *`）；`AExprKind` 补齐 14 个上游判别值；
  `CoreYySType` 补 `windef: Option<WindowDef>`。`doNegate` 对整数/浮点常量
  折叠并把 `location` 改为 `-` 的位置（与上游一致）。
- unparse：引入优先级渲染（OR < AND < NOT < IS < 比较 < BETWEEN/IN/LIKE <
  Op < `+ -` < `* / %` < `^` < UMINUS），只在必要时补括号；覆盖
  `BoolExpr` / `NullTest` / `A_Expr` 的 IN/LIKE/BETWEEN 族 / `FuncCall`
  （含 `ESCAPE` 与聚合内 `ORDER BY`）。装饰子句非默认时输出
  `/* unsupported: … */`，不静默丢语义。
- 测试：`tests/pg_expr_roundtrip.rs`（16 例：AST/位置、优先级与扁平化、
  每个运算符/谓词、函数调用、canonical 文本、41 条 span 同构 roundtrip、
  负例 span、22 条显式拒绝）。`tests/pg_from_where_roundtrip.rs`、
  `tests/pg_join_roundtrip.rs`、`tests/pg_distinct_order_limit.rs` 里
  “AND/算术被拒绝”的旧断言改为正例 + 仍未译族（SIMILAR/`^`/IS DISTINCT）拒绝。
  全量 `cargo test -p dendro-parse` 通过（16G 编译 / 同口径运行）。
- 生成物：`parser_gen.rs` 56,211 行，sha256
  `885ffc2f3d6b0c4f3570b0a1de2945bec02e318a9248f54d8cbdae1cc9541e59`，
  `TODO(adapt)` 1,871。账本见 `docs/ACTION-TRANSLATION.md` §4.5/§5。

### PP10b 第七片（2026-12-12）

- 集合运算与括号 SELECT：
  - `select_with_parens` ×2（`'(' select_no_parens ')'` / `'(' select_with_parens ')'`
    → `$$ = $2`，括号不入 AST）与 `select_clause: select_with_parens` 直译；
  - `simple_select` 的 `UNION` / `INTERSECT` / `EXCEPT` ×3 直译上游 `makeSetOp`
    （`op`/`all`/`larg`/`rarg`；`all = set_quantifier == ALL`，`DISTINCT` 与默认
    同记 false）。优先级/结合性由上游 `%left UNION EXCEPT`（同级左结合）与
    `%left INTERSECT`（更高）决定。
  - `ORDER BY`/`LIMIT` 经 `insertSelectOptions` 作用于整个集合运算节点。
  新增 6 条直译（累计 214 条）；新增 4 条显式拒绝（`values_clause` ×2、
  `simple_select: values_clause` 防线、`simple_select: TABLE relation_expr`），
  累计拒绝 102 条，剩余桩 1,861 条。
- AST：`SelectStmt` 新增 `op: SetOperation` / `all: bool` /
  `larg/rarg: Option<Box<SelectStmt>>`；新增 `SetOperation`
  （`None/Union/Intersect/Except`）与 `make_set_op`（上游 `makeSetOp` 镜像）。
  集合运算节点无 `location`（上游同），位置由叶子携带。
- unparse：集合运算按 `INTERSECT(2) > UNION/EXCEPT(1) > 叶子(3)` 最小化括号；
  右操作数同级/低优先级、左操作数低优先级、或任一侧自带 ORDER/LIMIT 时加括号；
  `all=false` 不输出量词。ORDER BY/LIMIT 抽成 `select_tail_sql` 供叶子与集合
  运算共用。
- 显式拒绝（相邻形态）：`VALUES` / `TABLE` 语句（此前静默桩）改为
  `yyerror` + `YYERROR`；CTE/`WITH`、标量子查询、`EXISTS`/`ARRAY`、
  `IN (subquery)`、子查询 `ANY`/`ALL`、FROM 子查询继续显式拒绝。
- 测试：`tests/pg_setop_roundtrip.rs`（10 例：AST/位置、量词、优先级/结合性、
  括号操作数、ORDER/LIMIT 归属、canonical 文本、22 条 span 同构 roundtrip、
  负例 span、相邻形态拒绝）。全量 `cargo test -p dendro-parse` 通过。
- 生成物：`parser_gen.rs` 56,251 行，sha256
  `1b64df7d1b9351c95443feab95d9f26e4e548ed407091961dd32bc132fbc23e1`，
  `TODO(adapt)` 1,861。账本见 `docs/ACTION-TRANSLATION.md` §4.6/§5。

### PP10b 第八片（2026-12-12）：DML（INSERT/UPDATE/DELETE）

- `VALUES` / `valuesLists` 建模：`values_clause` ×2 直译（`SelectStmt
  { values_lists }`，多行 `lappend`），`simple_select: values_clause` 直译；
  第七片的 `VALUES is not supported` 拒绝臂移除。`VALUES (1), (2)` 既可作为
  顶层语句，也可作为 `INSERT … VALUES` 的源查询与集合运算操作数。
- `INSERT`：`InsertStmt` 装配 `relation` / `cols` / `selectStmt` /
  `onConflictClause` / `returningList` / `withClause`；`insert_target` ×2
  （含 `AS ColId`、`inh = true`）、`insert_rest` 的 `SelectStmt` 与
  `'(' insert_column_list ')' SelectStmt`、`insert_column_list` ×2、
  `insert_column_item`、`returning_clause` ×2。`INSERT … SELECT` 直接复用
  既有 SELECT 解析（`insert_rest: SelectStmt`）。
- `UPDATE`：`UpdateStmt` 装配 `relation` / `targetList` / `whereClause` /
  `fromClause` / `returningList` / `withClause`；`set_clause_list` ×2、
  `set_clause`、`set_target`、`set_target_list` ×2、
  `relation_expr_opt_alias` ×3、`where_or_current_clause` 的 `WHERE a_expr`
  与空形态。
- `DELETE`：`DeleteStmt` 装配 `relation` / `usingClause` / `whereClause` /
  `returningList` / `withClause`；`using_clause` 空形态与 `opt_with_clause` ×2。
- AST：新增 `InsertStmt` / `UpdateStmt` / `DeleteStmt` / `OverridingKind` 与
  `Node::{InsertStmt,UpdateStmt,DeleteStmt}`；`SelectStmt` 新增 `values_lists`；
  `CoreYySType` 补 `istmt` / `onconflict` / `with` 占位。
- 显式拒绝（新增 8 条拒绝臂）：`OVERRIDING` ×2、`DEFAULT VALUES`、
  `ON CONFLICT` ×2、`DELETE … USING`、多列 `UPDATE SET`、`WHERE CURRENT OF`；
  另在动作内拒绝 `UPDATE … FROM`、目标列下标，`WITH` 沿用既有拒绝臂。
  多表书写形态由 bison 语法错误响亮拒绝。
- unparse：新增 DML 与 `VALUES` canonical 重建（`INSERT INTO t [(cols)]
  VALUES/SELECT [RETURNING]`、`UPDATE … SET … [WHERE] [RETURNING]`、
  `DELETE FROM … [WHERE] [RETURNING]`）；未建模字段非空时整句标记
  `/* unsupported: … */`。
- 测试：`tests/pg_dml_roundtrip.rs`（12 例：AST/位置、多行 VALUES、
  `INSERT … SELECT`、UPDATE SET/WHERE/RETURNING、DELETE WHERE/RETURNING、
  canonical 文本、18 条 span 同构 roundtrip、负例 span、显式拒绝）。
  `tests/pg_setop_roundtrip.rs` 中 VALUES 拒绝断言改为正例（TABLE 仍拒绝）。
  全量 `cargo test -p dendro-parse` 通过。
- 生成物：`parser_gen.rs` 56,367 行，sha256
  `7d1f7ab0cb13f64a150fe78db8e14333a9245ffa5cb68030b9d60639cb9a7230`，
  `TODO(adapt)` 1,826。账本见 `docs/ACTION-TRANSLATION.md` §4.7/§5。
- 统计：直译 244 条、显式拒绝 107 条、桩 1,826 条（244 + 107 + 1,826 = 2,177）。

### PP10b 第九片（2026-12-12）：CTE（`WITH`）与子查询

- `WITH [RECURSIVE]` 与 CTE：
  - `with_clause` ×3（`WITH` / `WITH_LA` / `WITH RECURSIVE`）、`cte_list` ×2、
    `common_table_expr`、`opt_materialized` ×3、`opt_search_clause` /
    `opt_cycle_clause` 的空形态、`opt_name_list` ×2、`name_list` ×2、
    `name` 直译；`select_no_parens` 的 4 条 `with_clause select_clause …`
    走 `insert_select_options`（含“多 WITH”检查），三个 DML 入口的
    `opt_with_clause` 直接装配 `with_clause`。
  - CTE 体复用 `PreparableStmt`（SELECT / INSERT / UPDATE / DELETE）。
    `CTEMaterialize::{Default,Always,Never}`（0/1/2）；
    `CommonTableExpr { ctename, aliascolnames, ctematerialized, ctequery,
    search_clause, cycle_clause, location }`。
  - 递归 CTE 体未实现：`WITH RECURSIVE` 逐 CTE 检测表引用自引用
    （`query_references_relation`，含嵌套子查询），命中即拒绝（锚
    `RECURSIVE`，`recursive CTE is not supported`）；非递归体接受。
  - `SEARCH` / `CYCLE` 的非空产生式改为显式拒绝（`… clause in CTE is not
    supported`），空形态 `Node::Empty`。
- FROM 子查询：`table_ref: select_with_parens opt_alias_clause` →
  `RangeSubselect { lateral:false, subquery, alias, location }`（`location`
  为受控扩展，见 DEVIATIONS D-36）；`LATERAL` 仍显式拒绝。
- 子查询表达式：`SubLink`（`EXPR_SUBLINK` / `EXISTS_SUBLINK` /
  `ANY_SUBLINK`）与 `SubLinkType`；`IN (subquery)` 与 `NOT IN (subquery)`
  复用 `in_expr` 占位 + `a_expr` 补字段（`testexpr`、`operName = NIL`、
  `location = @2`）。`ARRAY (subquery)`、`ANY`/`SOME`/`ALL` 子查询、
  `ANY/ALL (expr)` 与子查询 indirection 显式拒绝。
- AST：`Node::{WithClause, CommonTableExpr, RangeSubselect, SubLink}`；
  `SelectStmt.with_clause` 新字段；DML `with_clause` 由占位改为真实装配。
- unparse：`WITH [RECURSIVE] cte [(cols)] AS [MATERIALIZED|NOT MATERIALIZED]
  (query), …`、`FROM (select) [AS alias]`、`(select)`、`EXISTS (select)`、
  `<expr> [NOT] IN (select)`；`NOT IN` 依据 `SubLink.location == NOT
  location` 还原中缀形态以保持位置同构；集合运算操作数自带 `WITH` 时强制
  括号。
- 显式拒绝：递归 CTE 体、`SEARCH`/`CYCLE`、`LATERAL`、
  `ARRAY (subquery)`、`ANY`/`SOME`/`ALL` 子查询（`yyerror` + `YYERROR`）。
- 测试：`tests/pg_cte_subquery_roundtrip.rs`（17 例：AST/位置、多 CTE、
  列名列表、materialized、FROM 子查询、标量/EXISTS/IN 子查询、CTE 用于
  SELECT/DML、DML 作 CTE 体、canonical 文本、22 条 span 同构 roundtrip、
  负例 span、显式拒绝）。既有 `pg_setop_roundtrip` / `pg_expr_roundtrip` /
  `pg_dml_roundtrip` / `pg_distinct_order_limit` / `pg_join_roundtrip` 中
  “WITH/子查询被拒绝”的断言改为正例。
- 生成物：`parser_gen.rs` 56,512 行，sha256
  `a4386f13927954f57e61bcb5be19abf5f0745e352abf3e2d63170136b04fcee2`，
  `TODO(adapt)` 1,809。账本见 `docs/ACTION-TRANSLATION.md` §4.8/§5。
- 统计：直译 268 条、显式拒绝 100 条、桩 1,809 条
  （268 + 100 + 1,809 = 2,177）。全量 `cargo test -p dendro-parse` 通过。

### PP10b 第十片（2026-12-12）：基础 DDL（CREATE TABLE/INDEX、DROP、ALTER）

- `CREATE TABLE [IF NOT EXISTS] [schema.]tbl (…)`：基础列定义
  `ColId Typename [NOT NULL|NULL] [DEFAULT b_expr] [PRIMARY KEY] [UNIQUE]`
  与表级 `PRIMARY KEY (cols)` / `UNIQUE (cols)`（含 `CONSTRAINT name` 与
  `NULLS [NOT] DISTINCT`）；`ColumnDef` / `Constraint` / `CreateStmt` 按上游
  字段建模，PG 16 的 `SplitColQualList` 语义（DEFAULT 留在 constraints）。
- 基础类型白名单：`INT`/`INTEGER`/`SMALLINT`/`BIGINT`/`BOOLEAN`/`BOOL`/
  `TEXT`/`VARCHAR[(n)]`/`NUMERIC[(p[,s])]`/`DATE`/`TIMESTAMP[(p)]`/`UUID`；
  `TypeName` 记录 names/typmods/location，typmod 只接受整数常量。
- `CREATE [UNIQUE] INDEX [IF NOT EXISTS] [name] ON tbl (col [ASC|DESC]
  [NULLS FIRST|LAST], …) [NULLS NOT DISTINCT]`：`IndexStmt` / `IndexElem`，
  空 access method = `"btree"`。
- `DROP TABLE [IF EXISTS] tbl[, …] [RESTRICT|CASCADE]`：`DropStmt` /
  `ObjectType::Table` / `DropBehavior`；`any_name_list` 的限定名列表。
- `ALTER TABLE [IF EXISTS] tbl ADD|DROP [COLUMN] …`：`AlterTableStmt` /
  `AlterTableCmd`（`AT_AddColumn` / `AT_DropColumn`），多子命令逗号分隔。
- 显式拒绝（`yyerror` + `YYERROR`）：`FOREIGN KEY`、`CHECK`、`GENERATED`、
  `PARTITION`、`TABLESPACE`、`INHERITS`、`ON COMMIT`、`CREATE TABLE AS`、
  `CREATE FOREIGN TABLE`、`LIKE`、`WITH (…)`、`OPTIONS`、`EXCLUDE`、
  `USING INDEX`/`USING method`、约束属性（`DEFERRABLE` 等）、`COLLATE`、
  `INCLUDE`、部分索引 `WHERE`、`CONCURRENTLY`、表达式/函数索引、高级/
  未知/限定/数组/`SETOF` 类型、`CREATE TEMP/UNLOGGED TABLE`。非 ADD/DROP
  的 `ALTER TABLE` 子命令与 `ALTER INDEX/VIEW/SEQUENCE/…` 由父规则校验
  统一拒绝。
- unparse：`CREATE TABLE`（类型 canonical 化、列/表约束）、
  `CREATE [UNIQUE] INDEX`、`DROP TABLE`（`RESTRICT` 省略）、
  `ALTER TABLE ADD/DROP COLUMN`；未建模字段非空时整句标记
  `/* unsupported: … */`。
- 测试：`tests/pg_ddl_roundtrip.rs`（15 例：AST/位置、类型/typmod、
  可空/默认值/PK/UNIQUE、复合/命名键、CREATE INDEX UNIQUE/ASC/DESC/
  NULLS、DROP IF EXISTS/CASCADE、ALTER ADD/DROP/多命令、canonical 文本、
  18 条 span 同构 roundtrip、负例 span、显式拒绝）。
- 生成物：`parser_gen.rs` 56,908 行，sha256
  `ddf00798b40efa024295efb7d85d1d2fcac7006285e18eb87ef2ea5a023761f7`，
  `TODO(adapt)` 1,621。账本见 `docs/ACTION-TRANSLATION.md` §4.9/§5。
- 统计：直译 379 条、显式拒绝 177 条、桩 1,621 条
  （379 + 177 + 1,621 = 2,177）；第十片新增直译 111 条、显式拒绝 76 条。
  全量 `cargo test -p dendro-parse` 通过（33 个测试二进制 0 失败）。

### PP10b 第十一片（2026-12-12）：CASE / CAST+:: / COLLATE / 行构造器 / 类型化字面量 / IS TRUE / ^

- `CASE [operand] WHEN … THEN … [ELSE …] END`：`CaseExpr` / `CaseWhen` 镜像
  上游字段（`casetype`/`casecollid` 恒 0），搜索与简单形态、任意嵌套、
  target/WHERE/HAVING/GROUP BY/ORDER BY/ON 均可。
- `CAST(expr AS type)` 与 `expr::type` 共用 `TypeCast`；类型名沿用第十片
  `Typename` 白名单，`REAL/DECIMAL/TIME/CHAR`/数组/限定名/未知类型仍显式拒绝。
- `COLLATE collation`：`CollateClause`（`any_name` 支持 `s.c`），优先级沿用
  `%left COLLATE`（高于算术/比较、低于 `::`）。
- 行构造器：显式 `ROW(a, b)` / `ROW()` 与隐式 `(a, b)` → `RowExpr`，
  `row_format`（`ExplicitCall` / `ImplicitCast`）区分两种书写形态；
  `(a, b) = (c, d)`、`(a, b) IS NULL`、`a IN (ROW(1,2))` 均可。
- 类型化字面量：`DATE '…'`、`TIMESTAMP[(p)] '…'`、`NUMERIC(p,s) '…'`、
  `VARCHAR '…'`、`TEXT/BOOL/UUID/INTEGER '…'` 等白名单子集 →
  `makeStringConstCast`（`TypeCast.location` 与字符串常量同位置）。
  显式拒绝：`BIT '…'`、`INTERVAL …`、`TIME '…'`、非白名单类型名
  （`mytype 'x'`）与带类型修饰符的通用形态（`text(1) 'x'`）——原静默桩清零。
- `a IS [NOT] TRUE|FALSE|UNKNOWN` ×6 → `BooleanTest` / `BoolTestType`。
- `^`：a_expr/b_expr 两侧 → `A_Expr{Op,"^"}`，左结合（`2 ^ 3 ^ 4` =
  `(2 ^ 3) ^ 4`），优先级高于 `* / %`、低于一元 `-`。
- `func_expr_common_subexpr` 的相关产生式只放行 `TypeCast`，其余 SQL 特殊
  函数语法（`COALESCE`/`EXTRACT`/`CURRENT_DATE` …）文案更新为
  `… (only generic function calls and CAST)`，仍响亮拒绝。
- unparse：优先级链补 `COLLATE`/`TYPECAST`；`TypeCast` 按 `location` 还原
  `CAST(…)` / `::` / 类型化字面量三种形态（三种输入均可做含字节位置的
  span 同构）；`CASE`/`BooleanTest`/`CollateClause`/`RowExpr` 全部可重建。
- 测试：`tests/pg_case_cast_roundtrip.rs`（14 例：AST/位置、简单/搜索 CASE、
  嵌套与上下文、CAST/`::`/类型化字面量形态、优先级（`::` vs `+`/`^`/一元 `-`、
  `COLLATE` vs 算术）、行构造器、六种 IS TRUE 族、`^` 结合性、canonical 文本、
  59 条 span 同构 roundtrip、负例 span、显式拒绝）。既有
  `pg_expr_roundtrip` / `pg_distinct_order_limit` 中 `^`/`IS TRUE`/`::`/CAST
  的拒绝断言改为正例（`SIMILAR`/`IS DISTINCT` 等仍拒绝）。
- 生成物：`parser_gen.rs` 56,997 行，sha256
  `4d59b8cb24b2ff47eef9f119a1e16fa4a06342534ac0de56618d10bb4a83a523`，
  `TODO(adapt)` 1,595。账本见 `docs/ACTION-TRANSLATION.md` §4.10/§5。
- 统计：直译 415 条、显式拒绝 167 条、桩 1,595 条
  （415 + 167 + 1,595 = 2,177）；第十一片新增直译 36 条（14 条由拒绝臂转正、
  22 条由桩转正），显式拒绝净减 14、新增 4。

### PP10b 第十二片：窗口 / FILTER / 聚合 DISTINCT / WITHIN GROUP（2026-12-12）

- 动作直译：`over_clause`（`OVER ()` / `OVER (PARTITION BY … [ORDER BY …]
  [frame])` / `OVER w`）、`window_specification`（`refname` 继承）、
  `window_clause` / `window_definition[_list]`（`WINDOW w AS (…)`）、
  `opt_existing_window_name` / `opt_partition_clause`、`opt_frame_clause`、
  `frame_extent` / `frame_bound`（`ROWS|RANGE|GROUPS`、`BETWEEN`,
  `UNBOUNDED|CURRENT ROW|n PRECEDING|n FOLLOWING`）、
  `opt_window_exclusion_clause`（`EXCLUDE CURRENT ROW|GROUP|TIES|NO OTHERS`）、
  `within_group_clause`、`filter_clause`、聚合 `DISTINCT`、`func_expr` 装配。
- AST：`WindowDef` + `FRAMEOPTION_*` 位掩码；`Node::WindowDef`；
  `FuncCall.over`/`agg_filter`/`agg_within_group`/`agg_distinct` 启用；
  `query_references_relation` 覆盖窗口/装饰子句。
- unparse：`OVER w` / `OVER (<spec>)`、`WINDOW name AS (<spec>)`、frame 位
  还原、`DISTINCT`/`WITHIN GROUP`/`FILTER`/`OVER` 顺序重建。
- 上游互斥/非法 frame 组合逐条 `yyerror` + `YYERROR`（文案同上游）；
  `VARIADIC`/命名实参仍显式拒绝。
- 测试：`tests/pg_window_roundtrip.rs`（17 例）；既有 `pg_expr_roundtrip` /
  `pg_distinct_order_limit` 的 FILTER/OVER/WITHIN GROUP/DISTINCT/WINDOW
  拒绝断言改为正例。
- 生成物：`parser_gen.rs` 57,207 行，sha256
  `9181192565617b9ad7b6d8911d64bcda6ca969ceda4e12ff18ee5930d7171737`，
  `TODO(adapt)` 1,571。账本见 `docs/ACTION-TRANSLATION.md` §4.11/§5。
- 统计：直译 445 条、显式拒绝 161 条、桩 1,571 条（445 + 161 + 1,571 =
  2,177）；第十二片新增直译 30 条（6 条由拒绝臂转正、24 条由桩转正）。

### PP10b 第十三片：DML + JOIN 扩展（2026-12-12）

- JOIN：`NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN`（`is_natural`）、
  `JOIN … USING (cols) [AS alias]`（`using_clause`/`join_using_alias`；
  `join_qual` 改为 `JoinQual::{On,Using}`）。
- UPDATE：`SET (a, b) = row`（`MultiAssignRef` + canonical 折叠）、
  `UPDATE … FROM …`；DELETE：`DELETE … USING …`。
- INSERT：`ON CONFLICT [target] DO NOTHING | DO UPDATE SET … [WHERE …]`
  （`OnConflictClause`/`InferClause`）、`DEFAULT VALUES`、
  `OVERRIDING {USER|SYSTEM} VALUE`。
- DROP：`DROP INDEX [CONCURRENTLY] [IF EXISTS]`、`DROP VIEW [IF EXISTS]`
  （`ObjectType::{View,Index}`）。
- 测试：`tests/pg_dml_join_ext_roundtrip.rs`（13 例，含 canonical 文本与
  `parse -> unparse -> parse` span 同构 + 负例）；`pg_ddl_roundtrip` 的
  `DROP INDEX/VIEW` 拒绝断言改为正例。
- 生成物：`parser_gen.rs` 57,291 行，sha256
  `52e0d02d93515d81d7391d9eaeaddcc288a294619c4099ca68ff0c68c138ff66`，
  `TODO(adapt)` 1,564。
- 统计：直译 464 / 显式拒绝 149 / 桩 1,564（464 + 149 + 1,564 = 2,177）；
  第十三片新增直译 19 条（12 条由拒绝臂转正、7 条由桩转正）。

### PP10b 第十四片（2026-12-12）：高级 DDL（CHECK/FK/IDENTITY/CTAS/VIEW/索引选项/ALTER）

- `CREATE TABLE` 约束补齐：`CHECK (expr)`（列级含 `NO INHERIT`、表级）、
  `FOREIGN KEY (cols) REFERENCES tbl [(cols)] [MATCH FULL] [ON UPDATE/DELETE
  NO ACTION|RESTRICT|CASCADE|SET NULL|SET DEFAULT [(cols)]]`（列级
  `REFERENCES` 同）、`GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY`；
  `Constraint` 增加 `pktable/fk_attrs/pk_attrs/fk_matchtype/fk_upd_action/
  fk_del_action/fk_del_set_cols`，`generated_when` 改为上游字符码。
- CTAS：`CREATE TABLE [IF NOT EXISTS] rel [(cols)] AS SELECT … [WITH NO
  DATA]`（`CreateTableAsStmt` / `IntoClause`）；`CREATE [OR REPLACE] VIEW
  rel [(cols)] AS SELECT …`（`ViewStmt`）。`CREATE VIEW IF NOT EXISTS`
  不在 PG 16 语法中，新增产生式显式拒绝并给出专门文案。
- `CREATE INDEX`：`CONCURRENTLY`、`IF NOT EXISTS`、`USING method`、
  `INCLUDE (…)`、部分 `WHERE`、表达式键（`((expr))` / 函数调用）、
  `COLLATE`；opclass 仍显式拒绝。canonical 省略 `btree`。
- `ALTER TABLE`：`RENAME TO` / `RENAME [COLUMN]`（`RenameStmt`）、
  `ALTER [COLUMN] c TYPE t [USING e]`、`SET/DROP DEFAULT`、`ADD
  TableConstraint`（CHECK/UNIQUE/PK/FK）。其余子命令仍显式拒绝。
- 栈帧：`core_YYSType` 的 `$n` 展开会 `mem::take` 整个 union；新增约 86
  个 `$n` 引用使 `yyparse` 栈帧从 1.82 MiB 涨到 2.08 MiB，超过默认 2 MiB
  测试线程栈。把 `<into>`/`<partspec>` 改为 `Option<Box<Node>>` 后回落到
  1.78 MiB（低于基线），默认栈即可运行全部测试。
- 测试：`tests/pg_ddl_advanced_roundtrip.rs`（15 例：CHECK/FK/IDENTITY、
  CTAS/VIEW、索引选项、RENAME/ALTER COLUMN/ADD CONSTRAINT、DROP IF
  EXISTS、canonical 文本、29 条 span 同构 roundtrip、负例 span、20 条
  显式拒绝）。`pg_ddl_roundtrip` 的 CHECK/FK/GENERATED/CTAS/索引选项
  拒绝断言改为正例。
- 生成物：`parser_gen.rs` 57,751 行，sha256
  `e7f77941ca1ca937bfa5dc506785501b33c57288844e656256b318682d1f5377`，
  `TODO(adapt)` 1,513；动作臂 2,185；本片新增/改写 55 臂
  （47 直译 + 8 显式拒绝）。

### PP10b 第十五片（2026-12-12）：类型矩阵、列 COLLATE、GENERATED STORED 与剩余 ALTER

- `TypeName` 类型矩阵补齐：`CHAR(n)`/`CHARACTER(n)`、
  `DECIMAL(p,s)`/`NUMERIC(p,s)`、`REAL`、`DOUBLE PRECISION`、
  `TIME [(p)] [WITH|WITHOUT TIME ZONE]`、`TIMESTAMP [(p)] [WITH|WITHOUT
  TIME ZONE]`、`SMALLSERIAL`/`SERIAL`/`BIGSERIAL`、`BYTEA`、`JSON`/
  `JSONB`、`INET`、`MONEY`、`INTERVAL`（简单形态）、数组后缀
  `INT[]`/`INT[3]`；限定名 `pg_catalog.int4` 与用户定义类型（`mytype`、
  `schema.type`）作为通用 `TypeName` 接受。别名 canonical 化为系统内建
  （`CHARACTER`→`CHAR`、`DECIMAL`/`DEC`→`NUMERIC`、`WITHOUT TIME ZONE`
  省略、`pg_catalog.int4`→`INTEGER`、`pg_catalog.timestamptz`→
  `TIMESTAMP WITH TIME ZONE`、`pg_catalog.float8`→`DOUBLE PRECISION`、
  `int[]`→`INTEGER[]`）；`BIT`/`SETOF` 等仍显式拒绝。
- 列 `COLLATE name`（`ColumnDef.coll_clause`）；`GENERATED ALWAYS AS
  (expr) STORED`（`GENERATED BY DEFAULT AS` 因 PG 语法约束显式拒绝）。
- 约束属性：`DEFERRABLE [INITIALLY DEFERRED|IMMEDIATE]`；
  `NOT VALID`/`NO INHERIT` 属性显式拒绝。
- `ALTER TABLE`：`ALTER [COLUMN] c SET|DROP NOT NULL`、
  `RENAME CONSTRAINT old TO new`（`RenameStmt`）。
- `CREATE INDEX` 键 opclass（`text_pattern_ops` 等 `IndexElem`）放开。
- 测试：`tests/pg_types_roundtrip.rs`（16 例：类型矩阵 AST、数组、
  限定/用户定义类型、COLLATE、GENERATED STORED、DEFERRABLE、
  SET/DROP NOT NULL、RENAME CONSTRAINT、opclass、canonical 文本、
  别名 unparse 到内建、malformed span、显式拒绝）。四个既有 golden 的
  拒绝断言改为正例（`pg_ddl_roundtrip` 的 COLLATE、`pg_expr_roundtrip`
  与 `pg_case_cast_roundtrip` 的 `::real`/`mytype`/数组/INTERVAL/TIME/
  类型化字面量、`pg_ddl_advanced_roundtrip` 的 GENERATED STORED）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **667 条**（**627 checked** +
  **40 gaps**，较第十四片 +33 语句/+54 checked/−21 gaps）。
- 生成物：`parser_gen.rs` 57,955 行，sha256
  `05935ebe84e4c525fe515643481199cef9adf86bee779b5a28ce4492930c1d57`，
  `TODO(adapt)` 1,481（净转正 32 桩）；动作臂 2,185（不变）。

### PP10b 第十六片（2026-12-13）：表达式补全（谓词族 + SQL 特殊函数）

- `a [NOT] SIMILAR TO b [ESCAPE c]`：`A_Expr { Similar, "~"/"!~" }`，
  pattern（含 escape）包 `pg_catalog.similar_to_escape(...)`（与 LIKE 的
  `like_escape` 同锚位语义）；canonical unparse 识别包装还原 SQL 语法。
- `a IS [NOT] DISTINCT FROM b`：`A_Expr { Distinct|NotDistinct, "=" }`
  （a_expr 与 b_expr 两侧——BETWEEN 边界/JOIN ON 同面可用）。
- `a AT TIME ZONE zone`：上游即 `FuncCall(pg_catalog.timezone,
  [zone, expr], COERCE_SQL_SYNTAX)`（实参 zone 在前）；unparse 以中缀
  `AT TIME ZONE` 还原并按 `%left AT` 优先级补最小括号（右侧同级嵌套
  必须加括号）。
- SQL 特殊函数直译子集：`COALESCE`（新 `CoalesceExpr`）、`NULLIF`
  （`A_Expr Nullif`）、`GREATEST`/`LEAST`（新 `MinMaxExpr`）、
  `EXTRACT(field FROM x)`、`SUBSTRING(x FROM a [FOR b])`（`FOR` 形态含
  上游 `int4` 强转哨兵）、`TRIM([LEADING|TRAILING] [chars] FROM x)`
  （→ `btrim`/`ltrim`/`rtrim`）、`POSITION(b IN a)`（实参反转）、
  `OVERLAY(x PLACING y FROM n [FOR m])`；通用调用形态
  `SUBSTRING(x, …)`/`OVERLAY(x, …)` 与 SQL 语法形态在 AST 中可区分
  （`COERCE_EXPLICIT_CALL` vs `COERCE_SQL_SYNTAX`）。
- 仍显式拒绝：`CURRENT_DATE` 等值函数（`SQLValueFunction` 未建模）、
  `COLLATION FOR`、`NORMALIZE`、`TREAT`、`XML*`/`JSON*` 族——`func_expr`
  门文案列明已放行子集。
- 测试：`tests/pg_expr_special_roundtrip.rs`（13 例：SIMILAR/DISTINCT/
  AT TIME ZONE/特殊函数 AST 与 location、canonical 文本（含 `BOTH`/
  引号标识符/`'junk'` 字段/括号嵌套 timezone 的 canonical 化）、39 条
  含 span 同构 roundtrip、malformed span、显式拒绝）。五个既有 golden
  同步（`pg_expr_roundtrip`/`pg_case_cast_roundtrip` 的 COALESCE 负例改
  CURRENT_DATE，`pg_distinct_order_limit`/`pg_from_where_roundtrip`/
  `pg_join_roundtrip` 的 SIMILAR/DISTINCT 拒绝断言转正例）。
- 栈帧：第十六片动作展开使 `yyparse` 栈帧逼近 2 MiB 测试线程阈值
  （全量测试栈溢出）；按第十四片手法把 `<istmt>`/`<onconflict>`/
  `<with>`/`<jqual>` 四个 union 成员改堆承载（union 2,184 → 1,352
  字节），栈帧 ~2.05 MiB → ~1.45 MiB，语义不变。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **702 条**（**659 checked** +
  **43 gaps**，较第十五片 +35 语句/+32 checked/+3 gaps；新增 32 条
  第十六片 canonical 正例、3 条原拒绝行转正、6 条新拒绝形态锁定文案）。
- 生成物：`parser_gen.rs` 58,140 行，sha256
  `206a49f62a360919b0688f2df9b3930382e343661caa610d8e0294ad751452ea`，
  `TODO(adapt)` 1,481 → 1,445（36 桩转正 + 9 显式拒绝臂转直译）；
  动作臂 2,185（不变）。

### PP10b 第十七片（2026-12-13）：递归 CTE 与 `ANY`/`ALL`

- **递归 CTE 体**：`WITH RECURSIVE name[(cols)] AS (initial-SELECT
  UNION [ALL] recursive-SELECT)` 直译——递归体就是集合运算形态的
  `SelectStmt`，与普通 CTE 共用 `WithClause { recursive: true }` +
  `CommonTableExpr { ctequery }`，无独立 AST 字段；`WITH RECURSIVE`
  臂移除第九片的 `query_references_relation` 自引用拒绝
  （`recursive CTE is not supported`），解析期不再检查自引用，
  递归语义（迭代/终止检测）留给分析阶段。DML 体/`MATERIALIZED`/
  多 CTE/`VALUES` 初始成员复用既有路径。
- **`SEARCH`/`CYCLE`**（原显式拒绝转直译，AST 路径干净）：
  `CTESearchClause { search_col_list, search_breadth_first,
  search_seq_column, location=@1 }` 与 `CTECycleClause`（长形态
  `TO v DEFAULT d`；短形态按上游填 `makeBoolAConst(true/false, -1)`
  哨兵，canonical unparse 检测哨兵还原短形态——长形态会引入真实
  token 位置破坏 span 同构，与 `FETCH FIRST ROW ONLY` 哨兵同口径）。
- **`ANY`/`ALL`**（原显式拒绝转直译）：
  `<expr> <op> ANY|SOME|ALL (subquery)` → `SubLink { Any|All,
  operName: [op], testexpr, location=@2 }`（`SOME` 归一为 `ANY`；
  `IN (…)` 保持 `operName=NIL` 特例，`NOT IN` 沿上游 `BoolExpr Not`
  包装）；`= ANY|ALL '(' a_expr ')'` 数组形态 →
  `A_Expr { OpAny|OpAll, name: 运算符名列表, location=@2 }`（新增
  `make_a_expr` 镜像 `makeA_Expr`）。`sub_type` ×3（上游枚举序号经
  `<ival>`，`SubLinkType::code/from_code`）、`subquery_Op` ×6
  （LIKE 族映射 `~~`/`!~~`/`~~*`/`!~~*`，`OPERATOR (schema.op)` 限定
  名）、`any_operator` ×2、`all_Op` ×2 与 `MathOp` ×12 一并直译；
  unparse 的 `subquery_op_sql` 把内部运算符名还原关键字书写
  （`~~`→`LIKE` 等）。
- **`ARRAY (subquery)`**（原显式拒绝转直译）：PG 16 的
  `c_expr: ARRAY select_with_parens` 产物就是
  `SubLink { ARRAY_SUBLINK }`（与 `EXISTS` 同构，不是独立节点族），
  直接直译；`ARRAY[...]` 数组字面量（`A_ArrayExpr` 族）不在本片范围，
  `= ANY (ARRAY[1,2])` 仍经 c_expr 门显式拒绝（锚 `ARRAY`）。
- **`WHERE CURRENT OF cursor`**（原显式拒绝转直译）：
  `CurrentOfExpr { cvarno: 0, cursor_name: Some, cursor_param: 0 }`
  写进 `UpdateStmt`/`DeleteStmt.where_clause`（上游无 location 字段，
  本镜像同样不加）；unparse 渲染 `CURRENT OF cursor`。
- 测试：`tests/pg_recursive_anyall_roundtrip.rs`（21 例：递归体
  集合运算形状与 location、SEARCH/CYCLE 长短形态哨兵断言、ANY/ALL
  SubLink 运算符与位置、`SOME`→`ANY` 归一、NOT 包装、OpAny/OpAll、
  ARRAY SubLink、CURRENT OF、malformed span 与保留拒绝）。三个既有
  golden 同步转正（`pg_cte_subquery_roundtrip` 的递归/SEARCH/CYCLE/
  ANY-ALL/ARRAY 拒绝臂、`pg_setop_roundtrip`、`pg_dml_roundtrip` 的
  CURRENT OF 拒绝臂改为最小转正断言）。
- 栈帧：本片未新增 `CoreYySType` 成员（`sub_type` 走 `<ival>`、
  `subquery_Op`/`any_operator` 走 `<list>`、`MathOp`/`cursor_name` 走
  `<str>`、新节点装在既有 `<node>` 槽），union 维持 1,352 字节，
  `yyparse` 栈帧维持 ~1.45 MiB 量级。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **721 条**（**683 checked** +
  **38 gaps**，较第十六片 +19 语句/+24 checked/−5 gaps；新增 17 条
  第十七片 canonical 正例、7 条原拒绝行移入支持区、2 条保留拒绝形态
  （`= ANY|ALL (ARRAY[...])`）锁定文案）。
- 生成物：`parser_gen.rs` 58,227 行，sha256
  `635301c63816fa45d7ede444ccaa9ac574a1ab5b2d8fef99dca81c3bdbbfac62`，
  `TODO(adapt)` 1,445 → 1,419（26 桩转正 + 8 显式拒绝臂转直译 +
  1 已直译臂移除自引用检查，共改写 35 个动作臂）；动作臂 2,185
  （不变）；`scripts/regen.sh --check pg` 字节一致。

### PP10b 第十八片（2026-12-13）：SQL 值函数与表达式收尾

- **SQLValueFunction 族**（原 `TODO` 桩转直译）：
  `CURRENT_DATE`、`CURRENT_TIME[(p)]`、`CURRENT_TIMESTAMP[(p)]`、
  `LOCALTIME[(p)]`、`LOCALTIMESTAMP[(p)]`、`CURRENT_ROLE`、
  `CURRENT_USER`、`USER`、`SESSION_USER`、`CURRENT_CATALOG`、
  `CURRENT_SCHEMA` → 新节点 `SQLValueFunction { op, typmod, location=@1 }`
  （`SQLValueFunctionOp` 判别值序与上游 15 值枚举一致；`_N` 变体携带
  显式 typmod，无 typmod 形态恒 -1）。`SYSTEM_USER` 上游不属此族
  （与会话状态无关）→ `FuncCall(pg_catalog.system_user, NIL, SqlSyntax,
  @1)`。unparse 按关键字书写还原（`CURRENT_TIME(3)` 保留 `(p)`）。
- **`IS [NOT] DOCUMENT`**（原 a_expr/b_expr 门显式拒绝转直译）：
  上游产物是 `XmlExpr { IsDocument, args:[x], location=@2(IS) }`
  （不是 `xml_is_document` FuncCall——那是执行期实现）；`NOT` 外包
  同位置 `BoolExpr Not`，unparse 按同位置识别还原中缀
  `x IS NOT DOCUMENT`（与 `NOT IN` 哨兵同口径）。a_expr 与 b_expr
  两条产生式同构直译（后者覆盖 `CHECK`/`DEFAULT` 上下文）。
- **`IS [NOT] [form] NORMALIZED`**（原显式拒绝转直译）：
  `FuncCall(pg_catalog.is_normalized, [x[, form-const]], SqlSyntax,
  @2)`；形式 = `makeStringConst("NFC"/"NFD"/"NFKC"/"NFKD", @n)`（上游
  C 字面量大写）；`NOT` 同位置包装，unparse 还原
  `x IS NOT [form] NORMALIZED`。
- **`NORMALIZE(x[, form])`** / **`COLLATION FOR (x)`**（原桩转直译）：
  `FuncCall(pg_catalog.normalize/pg_collation_for, …, SqlSyntax, @1)`。
- **`TREAT(x AS t)`**（原桩转直译）：上游产物**不是 TypeCast**——
  `FuncCall(SystemFuncName(llast(type names)), [x], ExplicitCall, @1)`
  （目标类型名末段 + `pg_catalog` 前缀，与手写 `pg_catalog.text(x)`
  同 AST）；canonical unparse 为通用调用拼写（限定类型取末段、系统
  别名取系统名末段：`int` → `pg_catalog.int4(x)`）。
- **SQL/XML 族**（判断性收尾，AST 干净者直译）：新节点
  `XmlExpr { op, name, named_args, arg_names, args, xmloption,
  location }`（PG 16 镜像）与 `XmlSerialize { xmloption, expr,
  typeName, indent, location }`。`XMLCONCAT`/`XMLELEMENT`（4 形态）/
  `XMLFOREST`/`XMLPARSE`/`XMLPI`/`XMLROOT` → `XmlExpr`；
  `XMLSERIALIZE` → `XmlSerialize`（PG 16 独立节点，含 `INDENT` 布尔）；
  `XMLEXISTS(x PASSING y [BY REF|VALUE])` → `FuncCall(xmlexists)`
  （BY 装饰仅语法无 AST 痕迹）。哨兵常量：`VERSION NO VALUE` =
  isnull `A_Const@-1`，`STANDALONE …` = `A_Const{ival:
  XML_STANDALONE_*}@-1`，canonical 检测哨兵还原（OMITTED 省略渲染）。
  `xml_attribute_el` → `ResTarget`（`named_args` 元素）。
- **JSON 收尾**（判断性）：legacy `JSON_OBJECT(args)` → 普通
  `FuncCall(pg_catalog.json_object)`（canonical 为带引号函数名——
  col_name_keyword 在 func_name 位置须加引号）；SQL/JSON 构造器族
  5 条由**静默桩转精确显式拒绝**（`SQL/JSON object|array constructor
  is not supported`，锚关键字——`Json*` 节点族未建模，桩默认
  `$$ = $1` 会静默丢语义）；PG 16 无 `JSON_TABLE` 语法，
  `JSON_ARRAYAGG`/`JSON_OBJECTAGG` 仍走聚合门拒绝。
- `func_expr` / `func_expr_windowless` 门放行清单扩三个新节点；
  `query_references_relation` 补新节点遍历。
- 测试：`tests/pg_value_funcs_roundtrip.rs`（23 例：值函数族 op/typmod/
  location、`SYSTEM_USER` FuncCall 形态、COLLATION FOR/NORMALIZE/
  IS NORMALIZED 四形态、TREAT 三种类型形态、IS [NOT] DOCUMENT
  a_expr+b_expr、XML 全族哨兵断言、legacy json_object、JSON 构造器/
  聚合保留拒绝 span、malformed span、布尔上下文组合）。四个既有
  golden 的第十六片拒绝臂同步转正（`pg_expr_special_roundtrip`/
  `pg_from_where_roundtrip`/`pg_join_roundtrip`/`pg_expr_roundtrip`/
  `pg_case_cast_roundtrip`，改用仍拒绝的 `IS JSON`/SQL/JSON 构造器）。
- 栈帧：本片未新增 `CoreYySType` 成员（`unicode_normal_form` 走
  `<str>`、`document_or_content` 走 `<ival>`、indent/whitespace 走
  `<boolean>`、`xml_attribute_el` 走 `<target>`、新节点装在既有
  `<node>` 槽且小于 `Node` 最大变体——`Node` 维持 216 字节），union
  维持 1,352 字节，`yyparse` 栈帧维持 ~1.45 MiB 量级。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **766 条**（**729 checked** +
  **37 gaps**；较第十七片 +45 语句/+46 checked/−1 gaps：新增 47 条
  第十八片 canonical 正例、6 条原拒绝行移入支持区、5 条新拒绝形态
  （SQL/JSON 构造器 ×4 + JSON 聚合）锁定文案）。
- 生成物：`parser_gen.rs` 58,594 行，sha256
  `28914b15ef44421d850e519349f82442638b0c223ecbb2f6a424fcc22c7399f2`，
  `TODO(adapt)` 1,419 → 1,354（60 桩转正 + 5 桩转精确拒绝 +
  8 显式拒绝臂转直译 + 2 门臂扩放行清单，共改写 75 个动作臂）；
  动作臂 2,185（不变）；`scripts/regen.sh --check pg` 字节一致。

### PP10b 第十九片（2026-12-14）：查询面杂项大补全（SELECT 语法收官）

- **LATERAL**（原显式拒绝转直译）：
  - `FROM LATERAL (subquery) alias` → `RangeSubselect { lateral: true }`
    （`location` 受控扩展锚 LATERAL 起点，DEVIATIONS D-36 同口径）；
  - `FROM LATERAL f()` / `LATERAL ROWS FROM (…)` →
    `RangeFunction.lateral = true`。
- **函数表（`RangeFunction`，新节点）**：`FROM f()` /
  `FROM f() AS t` / `FROM f() WITH ORDINALITY` /
  `ROWS FROM (f(), g())`（含逐函数列定义表 `f() AS (c type, …)`）→
  `RangeFunction { lateral, ordinality, is_rowsfrom, functions, alias,
  coldeflist }`；`functions` 元素 = 上游 `(funcexpr, coldeflist)` 二元
  List 的镜像 `Node::List`；`alias`/`coldeflist` 由 `table_ref` 从
  `func_alias_clause` 装配（上游同）。`func_alias_clause` ×5（原桩）→
  二元素 List 镜像 `[Node::Alias|Empty, Node::List(coldefs)]`（`Alias`
  自本片起也是 `Node` 变体）；`TableFuncElement` → `ColumnDef`。
- **列别名表**（原显式拒绝转直译）：`FROM t AS x(a, b)` /
  `FROM (select) AS x(a, b)` → `Alias.colnames`（`Vec<String>` 改
  `Vec<Node>` 对齐上游 List of String）。
- **`TABLE t` 语句**（原显式拒绝转直译）：按上游构造合成目标列
  `ColumnRef{[A_Star], location=-1}` + `ResTarget{location=-1}`；
  `TABLE t ORDER BY 1 LIMIT 2 FOR UPDATE` 经 `select_no_parens` 挂同一
  `SelectStmt`；unparse 以 `location = -1` 哨兵还原 `TABLE` 书写形态。
- **锁定子句全族**（原拒绝/桩转直译，新节点 `LockingClause`）：
  `FOR UPDATE|NO KEY UPDATE|SHARE|KEY SHARE [OF r1, r2]
  [NOWAIT|SKIP LOCKED]`（`LCS_*` 1..=4 / `LockWaitPolicy` 0..=2 走
  `<ival>` 通道）；多个 FOR 子句归并同一列表（上游
  `for_locking_items` 同语义）；`SelectStmt` 新字段 `lockingClause`，
  `insert_select_options` 补上游 `multiple FOR UPDATE clauses not
  allowed` 检查并按上游顺序重排（ORDER BY → OFFSET/LIMIT/limitOption →
  lockClause → withClause）；`FOR READ ONLY` 上游即 NIL（canonical 化掉）。
- **SELECT INTO**（原显式拒绝转直译）：`SELECT … INTO
  [TEMP|UNLOGGED|TABLE] newtbl FROM …` → `IntoClause`（复用 CTAS 节点；
  `OptTempTableName` ×9 直译，relpersistence `'p'/'t'/'u'`）。
  受控偏差：`GLOBAL TEMP` 上游弃用 WARNING 不进 AST，本镜像无 warning
  通道，接受且 AST 与 TEMP 相同（告警丢弃，不丢语义）。
- **分组集族**（原显式拒绝转直译，新节点 `GroupingSet`/`GroupingFunc`）：
  `GROUP BY ()` / `ROLLUP(…)` / `CUBE(…)` / `GROUPING SETS(…)`
  （content 元素可为表达式或内层分组集）+ `GROUPING(…)` 函数（解析期只填
  args/location，与上游一致；该规则优先于通用 func_application）。
- **`ORDER BY … USING <op>`**（原显式拒绝转直译）：
  `SortBy { sortby_dir: Using, useOp, location = @3 }`；
  `qual_all_Op` ×2 直译（`OPERATOR (schema.op)` 为限定名列表）；
  unparse 单段还原裸运算符、多段还原 `OPERATOR (schema.op)`（末段为
  运算符拼写裸写）。
- **`LIMIT #,#`**：复核上游 REL_16_16 `gram.y`——上游即
  `ereport(ERROR, "LIMIT #,# syntax is not supported")`（bjm 2002-02-18
  禁用），维持既有显式拒绝（文案/锚点与上游一致），不翻译为
  `(offset, count)`。
- 保留拒绝：`TABLESAMPLE`、`XMLTABLE`（含 `LATERAL XMLTABLE`）、
  `LIMIT #,#`、列定义表 `COLLATE`（`opt_collate_clause` 共享规则的
  ALTER 文案）、`ARRAY[...]` 数组字面量族。
- unparse：`RangeFunction`/锁定子句/`IntoClause`/`TABLE` 哨兵/
  `GroupingSet`/`GroupingFunc`/USING 形态/LATERAL 前缀/别名列名表
  专用重建（详见账本 §5.4）；`setop_operand_has_tail` 纳入锁定子句
  （操作数带 `FOR UPDATE` 时强制括号）。
- 测试：`tests/pg_query_misc_roundtrip.rs`（43 例：函数表全形态/
  LATERAL 三形态/列别名表/`TABLE` 哨兵与合成交互/锁定子句 strength ×
  waitPolicy 矩阵 + `OF` 列表 + 多子句归并/SELECT INTO persistence
  三态 + 非 canonical 拼写（`INTO TABLE`/`TEMPORARY`/`LOCAL|GLOBAL
  TEMP`）/分组集四形态 + `GROUPING`/USING 三书写形态 + 保留拒绝
  span + malformed span + 多语句混合）。六个既有 golden 的第十九片
  拒绝臂同步转正（`pg_from_where_roundtrip`/`pg_cte_subquery_roundtrip`/
  `pg_join_roundtrip`/`pg_distinct_order_limit`/`pg_setop_roundtrip`/
  `pg_expr_roundtrip`，改用仍拒绝的 `TABLESAMPLE`/`XMLTABLE`/LIMIT #,#）；
  `error_sqlstate`/`dialect_diag_consistency` 的显式拒绝样例换
  `TABLESAMPLE`。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **809 条**（**771 checked** +
  **38 gaps**；较第十八片 +43 语句/+42 checked/+1 gaps：新增 42 条
  第十九片 canonical 正例、4 条原拒绝行移入支持区、5 条保留拒绝形态
  锁定文案）。
- 生成物：`parser_gen.rs` 58,804 行，sha256
  `7908804f728faee0a75f57bc2ab2fbfddfb1b2fbfaf0e7677c3aa4925dc815f6`，
  `TODO(adapt)` 1,354 → 1,312（42 桩转正 + 19 显式拒绝臂转直译，
  共改写 61 个动作臂）；动作臂 2,185（不变）；`scripts/regen.sh
  --check pg` 字节一致。
- 栈帧：本片未新增 `CoreYySType` 成员（`func_alias_clause`/`rowsfrom_item`
  复用 `<list>`——元素用 `Node::Alias`/`Node::List` 承载上游二元素
  List；strength/waitPolicy 走 `<ival>`；`opt_ordinality` 走既有
  `<boolean>`；新节点 `RangeFunction`/`LockingClause`/`GroupingSet`/
  `GroupingFunc` 均为 `Box` 或小于 `Node` 最大变体——`Node` 新增的
  `Alias` 非盒变体 48 字节 < 216 字节，`Node` 维持 216 字节），union
  维持 1,352 字节，`yyparse` 栈帧维持 ~1.45 MiB 量级。

### PP10b 第二十片（2026-12-14）：utility/事务族

- **事务语句**（原桩转直译，新节点 `TransactionStmt`/`TransactionCmd`）：
  `TransactionStmt{kind, options, savepoint_name, gid, chain}`，
  `TransactionStmtKind` 判别值 = 上游枚举序；`ABORT`→`TRANS_STMT_ROLLBACK`、
  `END`→`TRANS_STMT_COMMIT`（上游同 kind）；transaction modes ×5 →
  `TransactionCmd`（`makeDefElem` 的类型化镜像：`transaction_isolation`/
  `transaction_read_only`/`transaction_deferrable`，DEVIATIONS D-41）。
  canonical：`WORK`/`TRANSACTION`/`AND NO CHAIN` 噪音省略、`ABORT`→
  `ROLLBACK`、`END`→`COMMIT`、modes 空格连接。
- **SET/RESET/SHOW**（原桩转直译，新节点 `VariableSetStmt`/
  `VariableShowStmt`）：`VariableSetKind` 六态；`VariableResetStmt` 上游
  产出同一节点；特形参数 AST 内是普通参数名（`timezone`/
  `client_encoding`/`search_path`/`role`/`session_authorization`/
  `xmloption`）；`SET TRANSACTION [SNAPSHOT]`/`SET SESSION
  CHARACTERISTICS AS TRANSACTION` → VAR_SET_MULTI；`SET CATALOG` 沿用
  上游同文案拒绝。
- **PREPARE/EXECUTE/DEALLOCATE**（原桩转直译）：`PrepareStmt`（`type_list`
  → `Node::TypeName`；PreparableStmt 的 MERGE 桩 → Empty 门拒绝）、
  `ExecuteStmt` + `CREATE [OptTemp] TABLE [IF NOT EXISTS] … AS EXECUTE`
  （上游 cram 进 `CreateTableAsStmt`；TEMP/UNLOGGED 沿用 CTAS 同口径）、
  `DeallocateStmt`。
- **VACUUM/ANALYZE**（原桩转直译，新节点 `VacuumStmt`/`VacuumRelation`/
  `DefElem`）：legacy `FULL/FREEZE/VERBOSE/ANALYZE` 旗标与括号选项 AST
  同形，canonical 取括号形态；`makeVacuumRelation` 镜像（oid 恒 0）。
- **小 utility**（原桩转直译）：`ListenStmt`/`NotifyStmt`/`UnlistenStmt`
  （`UNLISTEN '*'` → NULL）、`DiscardStmt`（`TEMPORARY` 同形 TEMP）、
  `ClosePortalStmt`（`CLOSE ALL` → NULL）、`FetchStmt`（`FETCH_ALL` =
  `i64::MAX`；canonical 省略 FROM/IN/FORWARD/缺省计数；`LAST` 与
  `ABSOLUTE -1` 同形取关键字）、`DeclareCursorStmt`（`CURSOR_OPT_*`
  位常量；上游恒附加 `CURSOR_OPT_FAST_PLAN` 0x0100，渲染剥离）、
  `ExplainStmt`（legacy `ANALYZE [VERBOSE]` 与括号选项同形）。
- **LOCK**（原桩转直译，新节点 `LockStmt`）：`lock_type` ×8 走 `<ival>`
  携带 `lockdefs.h` LOCKMODE 1..=8，缺省 AccessExclusiveLock；canonical
  省略 `TABLE` 噪音与缺省 `IN … MODE`。
- **序列族**（原桩转直译，新节点 `CreateSeqStmt`/`AlterSeqStmt`）：
  `SeqOptElem` ×16 → `DefElem`（`NO MAXVALUE`/`NO MINVALUE`/裸 `RESTART`
  为 arg=NULL）；`NumericOnly` ×4（FCONST 原文 + `doNegateFloat` 镜像）；
  `DROP SEQUENCE` 经 `DropStmt`（`ObjectType::Sequence`）。
- **CREATE/DROP SCHEMA**（原桩转直译，新节点 `CreateSchemaStmt`/
  `RoleSpec`）：`public` 特判 ROLESPEC_PUBLIC、`none` 沿用上游保留名
  报错；内嵌子语句形态显式拒绝（IF NOT EXISTS 沿用上游同文案）；
  `DROP SCHEMA` 经 `DropStmt`（`ObjectType::Schema`，objects 元素为裸
  `Node::String`，与上游 name_list 形态一致）。
- **utility 拒绝面（`stmt:` 门 ×90）**：全部未译 utility/DDL 语句在入口
  显式拒绝（此前桩返回 Empty 被 `stmtmulti` 静默丢弃）：`TRUNCATE`/
  `MERGE`/`CALL`/`CHECKPOINT`/`CLUSTER`/`COMMENT ON`/`SET CONSTRAINTS`/
  `COPY`/`DO`/`LOAD`/`REINDEX`/`SECURITY LABEL`/`GRANT`/`REVOKE`/
  `DATABASE`/`ROLE|USER|GROUP`/`TABLESPACE`/`EXTENSION`/`FUNCTION`/
  `TRIGGER`/`TYPE`/`DOMAIN`/`CAST`/`PUBLICATION`/`SUBSCRIPTION` 等。
  判定依据：`FunctionParameter`/`ObjectWithArgs`/ACL/文本搜索/订阅等
  节点族未建模，转正需先译函数签名族，超出本片范围（清单见账本 §4.19）。
- **动作臂出栈（`src/dialect/pg/actions.rs` 新模块，DEVIATIONS D-41）**：
  fork 的 `$N` 展开是整 union 的 `mem::take`（dev -O0 下每次引用留一个
  1,352 字节 sret 槽且各臂互不复用），+212 动作臂内联会把 `yyparse` 帧
  推到 ~1.98 MiB（libtest 2 MiB 线程栈溢出）。带构造的动作体挪到帧槽
  辅助函数（`&mut [CoreYySType]` + 槽位号，槽位抽取在辅助帧内做字段级
  take，全臂复用 max 不叠加 sum），帧回落 ~1.73 MiB（第十九片
  ~1.63 MiB 同量级；实测最小可用线程栈 ~1.85 MiB < 2 MiB）；
  `YYERROR` 控制流留动作侧（辅助返回 `Option`/`Result`）。
  附带修正：关键字 token 的 `.str` 是陈旧值（词法 glue 只写 `.keyword`），
  动作内对可能为关键字 token 的槽位不得直读 `.str`（`RoleSpec`/`SET ROLE`
  曾因此读到前一个 IDENT 的陈旧值，已改回 `$$ = $1` 由 fork 按通道转换）。
- 测试：`tests/pg_utility_txn_roundtrip.rs`（23 例：事务族 14 形态 +
  modes 镜像 + 噪音 canonical 化/SET-RESET-SHOW 全特形/PREPARE-EXECUTE-
  DEALLOCATE 含 CTAS-EXECUTE/VACUUM-ANALYZE/EXPLAIN 三形态/LISTEN 族/
  DISCARD/CLOSE/FETCH-MOVE 十形态/DECLARE 三形态/LOCK 三形态/序列族/
  SCHEMA 五形态/保留拒绝 span（含上游同文案 `SET CATALOG`）/
  多语句混合）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **912 条**（**874 checked** +
  **38 gaps**；较第十九片 +103 语句/+103 checked/gaps 不变）。
- 生成物：`parser_gen.rs` 59,731 行，sha256
  `9396c8ea345e91db9df81adf561b0597665cf9796bc5c62c63820cb1153aa733`，
  `TODO(adapt)` 1,312 → 1,072（240 桩转正），动作臂 2,185 → 2,275
  （+90 = `stmt:` 拒绝门臂）；`scripts/regen.sh --check pg` 字节一致。
- 栈帧：本片未新增 `CoreYySType` 成员（`TransactionCmd` 非盒 40 B、
  `RoleSpec` 非盒 32 B、`TypeName` 包装均 < `Node` 最大变体，`Node` 维持
  216 字节），union 维持 1,352 字节；`yyparse` 栈帧 ~1.73 MiB（动作臂
  出栈后，见上）。

### PP10b 第二十一片（2026-12-14）：剩余 DDL

- **分区族**（原桩/拒绝臂转直译，新节点 `PartitionSpec`/`PartitionElem`/
  `PartitionBoundSpec`/`PartitionCmd`，mirror parsenodes）：
  `PARTITION BY {RANGE|LIST|HASH} (col|expr [COLLATE c] [opclass], …)`
  （strategy 字符串经 `parsePartitionStrategy` 镜像，'h'/'l'/'r'；非法
  策略上游同文案 `unrecognized partitioning strategy "…"`）、
  `CREATE TABLE child PARTITION OF parent [(cols)] FOR VALUES IN (…)|FROM
  (…) TO (…)|WITH (modulus m, remainder r)|DEFAULT`（HASH bound 在动作内
  折叠两个 `DefElem`，重复/未知/缺失均上游同文案）、
  `ALTER TABLE [IF EXISTS] … ATTACH PARTITION … [FOR VALUES …]` /
  `DETACH PARTITION … [CONCURRENTLY|FINALIZE]`、
  `ALTER INDEX … ATTACH PARTITION …`（`AlterTableStmt.objtype =
  OBJECT_INDEX`）；`PARTITION OF` 列清单走 `TypedTableElement` 族
  （`columnOptions`：typeName 为 NULL 的 `ColumnDef`，上游同——列名
  不带类型）。
- **INHERITS / 临时表 / ON COMMIT / TABLESPACE / USING am**（原拒绝臂
  转直译）：`CREATE TABLE … INHERITS (parents)`（`inhRelations`）、
  `CREATE [GLOBAL|LOCAL] TEMPORARY|UNLOGGED TABLE`（摘除 `'p'` 门，
  `relpersistence 't'/'u'` 落位；GLOBAL TEMP 弃用 WARNING 丢弃口径不变）、
  `ON COMMIT {DROP|DELETE ROWS|PRESERVE ROWS}`、`TABLESPACE name`（表/
  索引 `IndexStmt.tableSpace`/约束 `USING INDEX TABLESPACE` →
  `indexspace`）、`USING heap`（`accessMethod`，canonical 忠实输出——
  上游默认 heap，显式拼写进 AST）。
- **约束属性**：上游 `processCASbits`（`parse_utilcmd.c`）逐形态镜像——
  `ConstraintAttributeSpec` 位透传（DEFERRABLE 冲突检查不变），CHECK 的
  `NOT VALID`/`NO INHERIT`、FK 的 `NOT VALID` 放行
  （`skip_validation`/`is_no_inherit`，`initially_valid =
  !skip_validation`），UNIQUE/PRIMARY KEY/EXCLUDE 的 `NOT VALID`/`NO
  INHERIT` 与 CHECK 的 `DEFERRABLE` 维持上游同文案显式拒绝（旧镜像文案
  `CHECK constraints cannot be DEFERRABLE` 修正为上游原文 `cannot be
  marked DEFERRABLE`）。
- **EXCLUDE / USING INDEX**（全形直译）：`EXCLUDE [USING method] (elem
  WITH op[, …]) [USING INDEX TABLESPACE ts] [WHERE (…)] [DEFERRABLE …]`
  （`exclusions` 元素 = 上游 `list_make2` 形态的
  `[Node::IndexElem, Node::List(opnames)]`，`OPERATOR (schema.op)` 装饰
  canonical 化为裸 `WITH op`、缺省 `USING btree` 省略）、
  `UNIQUE|PRIMARY KEY USING INDEX name`（`Constraint.indexname`）。
- **opclass 参数**：`CREATE INDEX … (col ops(k = v, …))` →
  `IndexElem.opclassopts`（`reloptions`/`reloption_elem`/`def_arg` 族 →
  `DefElem`/`makeDefElemExtended` 镜像；字符串实参 canonical 渲染为
  字面量——`def_arg` 的 Sconst/关键字/NONE 三形态同为 `Node::String`）。
  表级 `WITH (fillfactor = 70)` 存储参数保持显式拒绝。
- **ALTER TABLE 子命令 ×24 新 subtype**：`VALIDATE CONSTRAINT`、
  `DROP CONSTRAINT [IF EXISTS] [CASCADE]`、`ALTER COLUMN … SET STORAGE
  <mode>`（列级 `STORAGE` 同步放行 → `ColumnDef.storageName`）、
  `ALTER COLUMN … DROP EXPRESSION [IF EXISTS]`、`REPLICA IDENTITY
  {NOTHING|FULL|DEFAULT|USING INDEX name}`（新节点
  `ReplicaIdentityStmt`）、`ENABLE|DISABLE TRIGGER [ALWAYS|REPLICA|ALL|
  USER]` ×8、`ENABLE|DISABLE [ALWAYS|REPLICA] RULE` ×4、
  `ENABLE|DISABLE|FORCE|NO FORCE ROW LEVEL SECURITY` ×4；`RENAME`：
  `ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW} [IF EXISTS] … RENAME TO`
  （`ObjectType::MatView` 新增）。`SET STATISTICS`/`SET (…)`/`SET
  LOGGED|UNLOGGED`/`OWNER TO`/`INHERIT|NO INHERIT`/`OF|NOT OF`/
  `CLUSTER ON` 等其余子命令保持桩（cmds 门）；`ALTER SEQUENCE|VIEW|
  MATERIALIZED VIEW|FOREIGN TABLE` 的 alter_table_cmds 形态与
  `ALL IN TABLESPACE` 保持桩，stmt 门文案更新为 `only ALTER TABLE/INDEX
  subcommands are supported`。
- **帧槽辅助延续（D-41 模式）+ 标签改指**：带构造的动作臂一行调用
  `actions.rs` 辅助（本片新增约 30 个辅助：`create_table`/
  `create_table_partition_of`/`partition_spec`/`part_elem_*`/
  `partition_bound_*`/`process_cas_bits`/`constraint_*`/`exclusion_elem`/
  `column_options`/`index_elem_options_with_opts`/`reloption_elem*`/
  `def_arg_*`/`alter_table*`/`partition_cmd`/`replica_identity` 等）；
  **未新增 `CoreYySType` 成员**——`part_elem`/`PartitionBoundSpec`/
  `hash_partbound_elem`/`reloption_elem` 的 `%type` 标签改指既有
  `<node>` 通道（上游 `<partelem>`/`<partboundspec>`/`<defelt>` 不引入，
  DEVIATIONS D-42）；union 维持 1,352 字节、`Node` 维持 216 字节；
  最小可用线程栈 1850 KiB → **1895 KiB**（帧 ~1.75 MiB 量级，libtest
  2 MiB 下余量收窄但全量门禁绿）。
- 测试：`tests/pg_ddl_rest_roundtrip.rs`（23 例：分区四策略 +
  PARTITION OF 各 bound + 列清单、INHERITS、TEMP/UNLOGGED/GLOBAL
  canonical 化、ON COMMIT 三形态、TABLESPACE/USING（表 + 索引）、表级
  DEFERRABLE、NOT VALID/NO INHERIT、EXCLUDE 全形、USING INDEX、opclass
  参数、ALTER 子命令 16 形态、RENAME 三对象、列级 STORAGE、拒绝面 span
  （含 processCASbits 上游同文案与 HASH bound 校验）、多语句混合）。
  `pg_ddl_roundtrip`/`pg_types_roundtrip`/`pg_ddl_advanced_roundtrip` 的
  旧拒绝用例同步（转正移入正例、文案改为上游原文）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **960 条**（**931 checked** +
  **29 gaps**；较第二十片 +48 语句/+57 checked/−9 gaps——48 条本片
  canonical 正例全部直转，9 条旧 DDL 拒绝行转 checked）。
- 生成物：`parser_gen.rs` 59,731 → 59,741 行，sha256
  `8a29d3378753e693ab552e0a4df7cd488cf290080b9ae92fd9ffe5ffdb32b96b`；
  动作臂 2,275（不变）；`TODO(adapt)` 1,072 → **989**（83 桩转正 +
  24 已直译臂改写，逐族清单见账本 §5.1.1b）。

### PP10b 第二十二片（2026-12-14）：表达式级补充（PA8 承接首片）

新决策落地（ARCH-TODO PA8「anything PG supports, we support」承接首片）：
表达式级冻结面全部转正或维持精确拒绝，无静默丢语义路径。

- **Bit 字面量族**（5 桩转正 + 2 拒绝门移除）：`BIT opt_varying '('
  expr_list ')'` → `SystemTypeName("varbit"|"bit")` + typmods；裸 `BIT`
  缺省 `bit(1)`（`makeIntConst(1, -1)` 哨兵，unparse canonical 化裸
  `BIT`）、`BIT VARYING` 无 typmods；`ConstBit`（typed-literal 语境）
  清 typmods——`BIT '…'` / `BIT VARYING '…'` / `BIT(p) '…'` 经
  `ConstTypename Sconst` 白名单产出 `TypeCast`；`CREATE TABLE` 列类型
  /`CAST`/`::` 共用同一矩阵。`B'…'`/`X'…'` 本就直译（第二片）。
- **`ARRAY[…]` 数组字面量**（最常用冻结面转正）：`array_expr` ×3 +
  `array_expr_list` ×2 → `A_ArrayExpr{elements, location=@1}`（嵌套
  逐层忠实、`ARRAY[]` 空）；`c_expr: ARRAY array_expr` 外层 location
  改指 `ARRAY` 关键字；第十七片的 `= ANY|ALL (ARRAY[1, 2])` c_expr 门
  随之转正（`A_Expr OpAny/OpAll` rexpr = `Node::AArrayExpr`）。
  `ARRAY[1][1]` 上游同响应亮拒绝（下标化数组字面量必须先加括号）。
- **下标/切片间接**：`indirection_el` ×2/`opt_slice_bound` ×2 →
  `A_Indices{is_slice, lidx, uidx}`（下标形态 lidx 恒 NULL；切片任一侧
  可省）；`columnref` 重写为上游 `makeColumnRef` 完整镜像（出现下标时
  前段字段留在 `ColumnRef.fields`、尾段进 `A_Indirection`；`*` 不在
  末尾报上游同文案 `improper use of "*"`），**`subscripting is not
  supported` 门移除**；`(expr)[1]`（`c_expr: '(' a_expr ')'
  opt_indirection`）与 `SELECT (SELECT 1)[1]`（专用子查询臂）直译；
  `PARAM opt_indirection` 保持拒绝（`ParamRef` 未建模）。
- **`qual_Op`**：`OPERATOR (schema.op)` 中缀/前缀 → `makeA_Expr`
  名列表（`a_expr`/`b_expr` 四臂 + `qual_Op` 两臂转正）；canonical
  单段裸拼写、多段 `OPERATOR (schema.op)`；单段 `OPERATOR (+)` 与裸
  运算符同 AST（canonical 取裸形态）。
- **JSON 构造器族**（33 桩转正 + 5 拒绝臂转直译 + 2 白名单门扩容）：
  `JSON_OBJECT(kv…|EMPTY [NULL|ABSENT ON NULL] [WITH [UNIQUE] KEYS]
  [RETURNING t [FORMAT JSON [ENCODING UTF8|UTF16|UTF32]]])` →
  `JsonObjectConstructor`；`JSON_ARRAY(values|select|EMPTY …)` →
  `JsonArrayConstructor`/`JsonArrayQueryConstructor`（absent 恒 true，
  上游 XXX 注记）；`JSON_OBJECTAGG`/`JSON_ARRAYAGG`（含 ORDER BY/FILTER/
  OVER → `JsonAggConstructor`）；`json_value_expr` → `JsonValueExpr`
  （`formatted_expr` 解析期恒 NULL）；缺省 FORMAT 是
  `makeJsonFormat(DEFAULT, DEFAULT, -1)` 哨兵；未知编码上游同文案
  `unrecognized JSON encoding: <name>`。AST 新增 `Json*` 节点 12 个 +
  枚举 3 个（判别值序与上游 primnodes/parsenodes 一致）。
- **`IS [NOT] JSON` 谓词**：`makeJsonIsPredicate` 镜像 →
  `JsonIsPredicate{expr, format(恒缺省哨兵), item_type, unique_keys,
  location=@1(主语起点)}`；`IS NOT` 外包同位置 `BoolExpr Not`，unparse
  按哨兵还原中缀。`JSON VALUE` 与 `JSON` 同 `JS_TYPE_ANY`、
  `WITHOUT UNIQUE` 与缺省同 false——canonical 省略。
- **canonical unparse**：`ARRAY[e, …]`、下标链（arg 仅 ColumnRef/
  SubLink 裸渲染，其余按语法补括号）、`OPERATOR (schema.op)`、
  `BIT[(p)]`/`BIT VARYING[(p)]`（哨兵省略 `(1)`）、JSON 构造器全形
  （子句全在括号内、按产生式顺序）、`IS [NOT] JSON …`。
- **XMLTABLE 维持精确拒绝**（best-effort 评估后暂缓）：`RangeTableFunc`
  节点族 + `xmltable_column_el` ×3 + `xmltable_column_option_el` ×4
  （`<defelt>` 标签改指）+ `xml_namespace_*`（`<target>` 通道）+ unparse
  全链超出本片预算，作为 PA8 后续片首个候选；`XMLTABLE in FROM is not
  supported` 文案与 span 不变（语料 gap 锁定）。
- 动作臂出栈：延续 D-41 帧槽辅助（本片新增约 20 个 `actions.rs`
  辅助：`bit_*`/`array_expr`/`ind_el_*`/`make_column_ref`/
  `expr_with_indirection`/`sub_link_indirection`/`json_*` 族）；标量
  `$n` 先绑局部变量再传 `&mut yyframe`（fork 的 `$N` 展开是整 union
  take，混用会双重借用）；**未新增 `CoreYySType` 成员**（JSON helper
  的 `%type` 上游本就走 `<node>`/`<list>`/`<ival>`/`<boolean>` 通道），
  union 维持 1,352 字节、`Node` 维持 216 字节；帧增至 ~2.0 MiB 量级
  （极深组合构造探针最小可用线程栈 1895 KiB → ~2051 KiB；30 层嵌套
  ARRAY + 多级下标 2048 KiB 可用；全量门禁绿）。
- 测试：`tests/pg_expr_pa8_roundtrip.rs`（21 例）；10 个既有 golden 的
  旧拒绝用例同步转正（`subscripting is not supported`、`BIT types are
  not supported`、`SQL/JSON … constructor is not supported`、
  `JSON aggregate function is not supported`、`a_expr form is not
  supported`（IS JSON/qual_Op 面）、`custom operator is not supported`
  等文案退役，正例移入新片 golden）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,010 条**（**989 checked** +
  **21 gaps**；较第二十一片 +50 语句/+58 checked/−8 gaps——54 条本片
  canonical 正例，8 条旧拒绝行转 checked）。
- 生成物：`parser_gen.rs` 59,741 → 59,771 行，sha256
  `5763ed5d56c7537b01ceabeffe820d6878593b3c2502833f4624e34f8581e432`；
  动作臂 2,275（不变）；`TODO(adapt)` 989 → **939**（50 桩转正 +
  17 已直译/拒绝臂改写，逐族清单见账本 §4.21/§5.1）。

### PP10b 第二十三片（2026-12-14）：DML/utility 补充（PA8）

PA8 承接第二片：PG15+ DML 与剩余常用 utility 全面转正或维持精确拒绝，
AST 无条件镜像（PA8 讨论项登记），无静默丢语义路径。

- **MERGE**（PG15+ DML，常用度上升）：`MergeStmt`/`MergeWhenClause`
  mirror parsenodes REL_16_16（`MergeStmt{relation, source, join_condition,
  merge_when_list, with_clause}` + `MergeWhenClause{matched, command_type
  (CmdType 全枚举镜像), override, condition, target_list, values}`）；
  `merge_when_clause` ×5（UPDATE/DELETE/INSERT/DO NOTHING ×2）、
  `merge_insert` ×5（VALUES/`OVERRIDING`/`(cols)`/组合/`DEFAULT VALUES`）、
  `opt_merge_when_condition`（`AND` 附加条件）——WHEN 分支按语法顺序，
  canonical 还原 `MERGE INTO t [AS a] USING s ON … WHEN …`；`%type
  <mergewhen>` 改指既有 `<node>` 通道（D-42 口径）。
- **TRUNCATE**：`TruncateStmt{relations: List<RangeVar>, restart_seqs,
  behavior}`（`opt_restart_seqs` ×3；`TABLE` 噪音词与缺省
  `CONTINUE IDENTITY`/`RESTRICT` canonical 省略）。
- **COPY AST 镜像**（**PA8 讨论项 1**：文件 IO/STDIN/STDOUT/PROGRAM
  无条件 AST 镜像，wire 执行语义未支持；unparse 忠实还原 file/PROGRAM
  字符串原文）：`CopyStmt` 两臂 + `copy_*` 选项族 ×39（新旧两种书写
  语法统一为 `DefElem` 列表——上游同构）；上游同文案校验保留
  （`STDIN/STDOUT not allowed with PROGRAM`、`WHERE clause not allowed
  with COPY TO`）；canonical unparse 按旧式语法（`BINARY` 前缀/`CSV`/
  `DELIMITERS`/`NULL AS`/`HEADER`/`FREEZE`/`QUOTE AS`/`ESCAPE AS`/
  `FORCE QUOTE|NOT NULL|NULL`/`ENCODING`），泛型裸写布尔选项（NULL arg
  与 true 语义等价）收敛为旧式关键字（D-43）；改写不出旧式的形态
  unsupported 标记（不在 canonical 面）。
- **CALL / DO**：`CallStmt{func_call}` + `DoStmt{args: List<DefElem>}`
  （**PA8 讨论项 2**：体不解析，`DefElem("as"/"language", makeString)`；
  canonical：`LANGUAGE` 前置、体统一字符串字面量）。
- **物化视图**：`CreateMatViewStmt` ×2 + `create_mv_target`（上游 cram
  形态：`CreateTableAsStmt{objtype = OBJECT_MATVIEW}` + `IntoClause`
  携带 `relpersistence`（`OptNoLog` UNLOGGED='u'）/`skipData`
  （`opt_with_data` 取反），`USING`/`TABLESPACE`/列别名全字段落位）+
  `RefreshMatViewStmt{concurrent, relation, skipData}`。
- **`CREATE RECURSIVE VIEW`**（`ViewStmt` 桩 ×2 转正）：上游
  `makeRecursiveViewSelect` 改写镜像（合成 `WITH RECURSIVE v (cols) AS
  query SELECT cols FROM v`，合成位置全 -1）+ `ViewStmt.recursive` 布尔
  保留书写形态（受控偏差 D-43——canonical 从合成 CTE 抽回 `ctequery`
  还原书写文本）；`(columnList)` 必选（上游同语法）；CHECK OPTION 的
  recursive 专属文案在规则层不可达（受控限制，D-43）。
- **`CREATE TABLE … OF type`**（`CreateStmt` 桩 ×2 的 OF 形态转正）：
  `ofTypename` = `makeTypeNameFromNameList`（单个点分字符串）+
  `OptTypedTableElementList`——复用第二十一片 `TypedTableElement`
  （`columnOptions` 的 `WITH OPTIONS` 标记上游即丢弃，两形态同 AST）。
- **`LIKE tbl INCLUDING …`**（`TableLikeClause`/`TableLikeOptionList`
  ×3/`TableLikeOption` ×14 + `TableElement` 拒绝臂改直译）：位掩码镜像
  （PG16 `CREATE_TABLE_LIKE_*`：`GENERATED=1<<4`、`IDENTITY=1<<5`，
  `INCLUDING ALL` = `PG_INT32_MAX` 哨兵而非九位按位或）；canonical 全
  列出有效位（置位 `INCLUDING x`；`ALL` 先判哨兵再补 `EXCLUDING`）。
- **`SET CONSTRAINTS … DEFERRED|IMMEDIATE`**（`ConstraintsSetStmt` 族
  ×5）：`{constraints, deferred}`（`ALL` = 空列表 = 上游 NIL）。
- `stmt:` 门 8 臂放行（TRUNCATE/MERGE/COPY/SET CONSTRAINTS/DO/CALL/
  CreateMatViewStmt/RefreshMatViewStmt）+ 3 门改写（`CreateAsStmt`/
  `ViewStmt` 注释与防御文案、`CreateStmt` OF 桩门退役）；`EXPLAIN|PREPARE
  MERGE` 白名单未扩（维持拒绝，PA8 后续候选，D-43）。
- 动作臂出栈：延续 D-41 帧槽辅助（本片新增约 30 个 `actions.rs` 辅助：
  `merge_*`/`truncate_stmt`/`copy_stmt_*`/`copy_*_option`/
  `copy_generic_opt_elem`/`constraints_set`/`call_stmt`/`do_stmt`/
  `create_mv_target`/`create_matview`/`refresh_matview`/
  `recursive_view_stmt`/`create_table_of_type`/`table_like_clause`）；
  **未新增 `CoreYySType` 成员**（`<mergewhen>` + 5 个 `<defelt>` 标签
  改指既有 `<node>` 通道，D-42 口径），union 维持 1,352 字节、`Node`
  维持 216 字节；帧小幅增长（同基准探针：深 SELECT 1933 → 1967 KiB、
  30 层嵌套 ARRAY 2036 → 2072 KiB，+34~36 KiB；本片新构深探针——
  12 WHEN 的 MERGE 2112 KiB、12 选项 COPY 1970 KiB、200 列 RECURSIVE
  VIEW 1982 KiB；全量门禁绿）。
- 测试：`tests/pg_dml_utility_pa8_roundtrip.rs`（11 用例：MERGE 全形/
  TRUNCATE/COPY 两臂 + 选项全形 + 上游同文案错误/CALL/DO/物化视图/
  REFRESH/RECURSIVE VIEW/OF type/LIKE 位掩码/SET CONSTRAINTS/拒绝面
  span/多语句）；2 个既有 golden 的旧拒绝用例同步转正
  （`TRUNCATE|MERGE|COPY|SET CONSTRAINTS|REFRESH MATERIALIZED VIEW|DO is
  not supported`、`CREATE TABLE form is not supported`（OF 桩）、
  `CREATE TABLE ... LIKE is not supported` 文案退役，正例移入新片 golden）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,070 条**（**1,049 checked**
  + **21 gaps**；较第二十二片 +60 语句/+60 checked/±0 gaps——60 条本片
  canonical 正例，gaps 集不变）。
- 生成物：`parser_gen.rs` 59,771 → 59,757 行，sha256
  `8dca66f90986fd251d2f64e103afbe7a7418f0442d66db03346583071129da84`；
  生成 match 臂 2,384（8 条门臂改裸产生式触发 bison 默认归并，净 −3）；
  `TODO(adapt)` 939 → **841**（96 桩转正 + 门臂改写，逐族清单见账本
  §4.22/§5.1）。

### PP13 片 24（2026-12-14）：函数 / 过程 / 聚合 / 操作符 / CAST / TRANSFORM 族（PA8）

PA8 承接第三片：PG16 函数/过程/聚合/操作符/CAST/TRANSFORM 全族严格按上游
`parsenodes.h` 镜像直译，同时彻底清零全语法可达静默桩（`func_type` 3 → **0**）。

- **函数 / 过程（`CREATE [OR REPLACE] FUNCTION|PROCEDURE` ×4）**：
  - 普通 `RETURNS`、`RETURNS TABLE (…)`（镜像 `mergeTableFuncParameters`——遇
    OUT/INOUT 报同文案 `OUT and INOUT arguments aren't allowed in TABLE
    functions`——与 `TableFuncTypeName` 单列/多列推导，location 锚 `TABLE`）、
    无 `RETURNS`、`PROCEDURE`（`is_procedure = true`）；
  - `func_args_with_defaults(_list)` / `func_arg(_with_default)` / `arg_class`
    （`IN`/`OUT`/`INOUT`/`IN OUT`/`VARIADIC`）/ `table_func_column(_list)`；
  - `func_return` / `func_type` ×3（含 `t.col%TYPE` 与 `SETOF t.col%TYPE`，审计已知
    可达静默桩清零）+ `Typename` 的 3 条 `SETOF` 拒绝臂转直译；
  - 选项全族：`opt_createfunc_opt_list` / `createfunc_opt_list` /
    `createfunc_opt_item` ×5 / `common_func_opt_item` ×17 /
    `FunctionSetResetClause` ×2 / `func_as` ×2 / `transform_type_list` ×2；
  - **体处理决策（PA8 讨论项 2）**：`LANGUAGE plpgsql`/`c`/`sql` 字符串体（`AS '…'` /
    `AS $$…$$` / `AS 'obj', 'sym'`）保留原文字符串不解析；SQL 标准体
    （`opt_routine_body` / `routine_body_stmt_list` / `ReturnStmt`）**按上游真解析**
    （`ReturnStmt { returnval }` 与 `BEGIN ATOMIC … END` 的单元素外层列表
    `[[stmts]]`，无需降级原文切片，零新偏差）。
- **`ALTER/DROP FUNCTION|PROCEDURE|ROUTINE`**：`AlterFunctionStmt` ×3 +
  `alterfunc_opt_list` ×2 + `RemoveFuncStmt` ×6 + `function_with_argtypes(_list)` ×6
  （`ObjectWithArgs` 含 `extractArgTypes`、`check_func_name`、省略参数括号形态，
  `type_func_name_keyword` 读 `.keyword` 通道）。
- **聚合（`CREATE [OR REPLACE] AGGREGATE` + `DROP AGGREGATE`）**：PG16 统一走
  `DefineStmt`——新语法（`definition`/`def_list`/`def_elem` + `aggr_args` ×4 含
  `(*)` / ordered-set / `makeOrderedSetArgs` 忽略 location 比较并折叠重复 VARIADIC，
  `aggr_arg` 拒绝 OUT/INOUT 上游同文案）与旧语法（`old_aggr_definition`/
  `old_aggr_list`/`old_aggr_elem`）+ `RemoveAggrStmt` ×2 + `aggregate_with_argtypes(_list)`。
- **操作符 / CAST / TRANSFORM**：`CREATE OPERATOR`（`DefineStmt` 第 3 臂）+
  `ALTER OPERATOR … SET (…)`（`AlterOperatorStmt` + `operator_def_*`，`= NONE` →
  `Node::Empty`）+ `DROP OPERATOR`（`RemoveOperStmt` + `oper_argtypes` ×4 含一元
  `NONE` 与单参 `missing argument` 锚 `')'`）+ `CREATE/DROP CAST` ×3 + `cast_context`
  ×3（`CoercionContext`）+ `CREATE/DROP TRANSFORM`（`transform_element_list` ×4）。
- **`stmt:` 门**：10 臂放行 + `DefineStmt` 门收窄（其余 13 臂 `CREATE TYPE /
  COLLATION / TEXT SEARCH` 维持精确拒绝 `CREATE TYPE/COLLATION/TEXT SEARCH is not
  supported`）。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助（含透传辅助
  `take_node`/`take_list`/`take_typnam`）；未新增 `CoreYySType` 成员
  （`<objwithargs>`/`<defelt>`/`<fun_param>` → `<node>`、`<fun_param_mode>` →
  `<ival>`）；`CoreYySType` 1,352 B / `Node` 216 B 不变。最小线程栈探针：
  SELECT 1967 → **1995 KiB**（+28 KiB / 146 桩转正）、30 层 ARRAY 2072 →
  **2093 KiB**、20 参 16 语句 `BEGIN ATOMIC` 函数 **1999 KiB**；70 套件全绿。
- 测试：`tests/pg_func_aggr_cast_roundtrip.rs`（11 用例 + 1 栈探针，覆盖全族正例/
  canonical 归一/上游同文案负例 span/保留拒绝面/体积断言）；3 个既有 golden 的旧拒绝
  断言同步（`pg_ddl_roundtrip`/`pg_types_roundtrip` 的 `SETOF`、`pg_utility_txn_roundtrip`
  的 `CREATE/DROP FUNCTION` 与 `DefineStmt` 文案）；`regress_align` 缺口 287 → **230**
  （双接受 821，零硬错位）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,130 条**（**1,109 checked** +
  **21 gaps**；较第二十三片 +60 语句/+60 checked/±0 gaps）。
- 生成物：`parser_gen.rs` 59,757 → **59,707 行**，sha256
  `fc5a6af684d78834bc9079a94fcd9b0fd2e2fed82a521ec89f4e3d78c5065539`；
  规则动作臂 2,259（总 match 臂 2,384）；`TODO(adapt)` 841 → **695**（146 桩转正 +
  16 既有臂改写；可达静默桩 3 → **0**）；`scripts/regen.sh --check pg` 字节一致。

### PP13 片 25（2026-12-14）：类型 / 枚举 / 范围 / 壳类型 / COLLATION / TEXT SEARCH / ACCESS METHOD / OpClass 族（PA8）

PA8 承接第四片：PG16 类型族 DefineStmt ×16 中 CREATE TYPE 相关臂 +
COLLATION/TEXT SEARCH/ACCESS METHOD/OpClass 全族严格按上游 `parsenodes.h`
镜像直译；`DefineStmt` 面语法可达拒绝清零（`stmt:` 门改纯节点门）。

- **`CREATE TYPE` 五形态**：`AS (attrs)` → `CompositeTypeStmt`
  （`typevar` 经 `makeRangeVarFromAnyName` 镜像：1-3 段、>3 段上游同文案
  `improper qualified name (too many dotted names): …`、`inh = false`
  ——`makeNode` 零初始化与 `makeRangeVar` 不同，canonical 不渲染 ONLY；
  `coldeflist` 复用 `TableFuncElement` 形态 `ColumnDef`）、`AS ENUM (…)` →
  `CreateEnumStmt`（空列表合法）、`AS RANGE (…)` → `CreateRangeStmt`
  （复用 `def_elem` 族）、壳类型与属性两臂 → **`DefineStmt
  { kind = OBJECT_TYPE }`**（任务书核对结论：PG16 上游壳类型的语法产物
  就是 `DefineStmt`（definition = NIL），`CreateShellType` 是执行层分派
  而非语法节点）。
- **`ALTER TYPE` 全族**：`AlterEnumStmt` ×4（`ADD VALUE [IF NOT EXISTS]
  [BEFORE|AFTER]` / `RENAME VALUE`）+ `opt_if_not_exists` ×2；
  `AlterCompositeTypeStmt` → `AlterTableStmt { objtype = OBJECT_TYPE }` +
  `alter_type_cmds` ×2 + `alter_type_cmd` ×4（ADD / DROP [IF EXISTS] /
  ALTER ATTRIBUTE [SET DATA] TYPE——`SET DATA` 噪音词 canonical 丢弃，
  COLLATE 由既有 `opt_collate_clause` 拒绝臂拦截）；unparse 按 ATTRIBUTE
  拼写渲染（无 COLUMN 关键字）。
- **COLLATION**：`CREATE COLLATION` ×4（`DefineStmt` collation 臂，含
  `IF NOT EXISTS` 与 `FROM any_name` 形态——FROM 形态上游构造单个
  `from` DefElem；`(from = …)` 括号形态 def_arg 走 TypeName 载体、与 FROM
  形态不同 AST 不归一）+ `ALTER COLLATION … REFRESH VERSION`
  （`AlterCollationStmt` 既有桩转正）。
- **TEXT SEARCH 全族**：`CREATE TEXT SEARCH {PARSER|DICTIONARY|TEMPLATE|
  CONFIGURATION}` ×4（`DefineStmt`）+ `AlterTSDictionaryStmt` +
  `AlterTSConfigurationStmt` 六形态（ADD/ALTER/DROP MAPPING；
  REPLACE 形态 `dicts = list_make2(old, new)` 折叠下沉
  `alter_ts_configuration_replace` 辅助帧）。
- **ACCESS METHOD**：`CreateAmStmt`（`am_type` INDEX/TABLE 字符码经
  `<ival>`——`%type <chr>` 改指既有通道，D-42）+ `handler_name` ×2
  （`name` 只接受裸标识符，限定名上游即语法错误）+ `DROP ACCESS METHOD`
  （`drop_type_name` 臂 + `DropStmt` 两门放行，objects 为裸
  `Node::String`，上游同）。
- **OpClass/OpFamily 全族**：`CreateOpClassStmt` + `opclass_item` ×5
  （裸 OPERATOR 产 `ObjectWithArgs{objargs = NIL}`、带参 OPERATOR、
  FUNCTION ×2、STORAGE）+ `opt_default`/`opt_opfamily`/`opclass_purpose`
  （FOR SEARCH 与缺省同 NIL——AST 不可区分，canonical 统一省略）/
  `opt_recheck`（上游 NOTICE 后接受、值不进 AST——与 D-40 告警丢弃同
  口径）；`CreateOpFamilyStmt`、`AlterOpFamilyStmt` ×2 +
  `opclass_drop(_list)` ×4（`name = NULL` 只带号与类型表）、
  `DropOpClassStmt`/`DropOpFamilyStmt` ×4（`objects =
  lcons(makeString(amname), any_name)`，canonical 还原 `… USING <am>`
  书写形态）。
- **身份列选项族**：`alter_identity_column_option(_list)` ×6 +
  `alter_table_cmd` AT_SetIdentity 臂（`RESTART [WITH]`（opt_with 噪音词
  canonical 统一 WITH）/ `SET SeqOptElem`（上游拒绝 `as`/`restart`/
  `owned_by`，同文案 `sequence option "…" not supported here` 锚
  SeqOptElem）/ `SET GENERATED generated_when`）。
- **`stmt:` 门**：11 臂放行/改节点门（AlterCollationStmt/AlterEnumStmt/
  AlterCompositeTypeStmt/AlterTSConfigurationStmt/AlterTSDictionaryStmt/
  CreateAmStmt/CreateOpClassStmt/CreateOpFamilyStmt/AlterOpFamilyStmt
  裸产生式→节点门/DropOpClassStmt/DropOpFamilyStmt）+ `DropStmt` 的
  `drop_type_name` 两门扩 ACCESS METHOD（文案改 `only DROP SCHEMA/ACCESS
  METHOD is supported for name-list object types`）；`stmt: DefineStmt`
  门改**纯节点门**（放行 DefineStmt | CompositeTypeStmt | CreateEnumStmt |
  CreateRangeStmt；DefineStmt 全部 16 产生式臂已转直译）。`ALTER TYPE …
  SET (…)`（`AlterTypeStmt`）维持 `ALTER TYPE form is not supported`
  精确拒绝；`CREATE/ALTER DOMAIN` 维持精确拒绝（域族不在本片范围）。
- **帧槽与栈预算（D-41/D-42）**：全部新译臂走 `actions.rs` 帧槽辅助；
  未新增 `CoreYySType` 成员（`<chr>` → `<ival>`、`<defelt>` → `<node>`）；
  `CoreYySType` 1,352 B / `Node` 216 B 不变。最小线程栈探针：SELECT
  1995 → **2028 KiB**（+33 KiB / 79 桩转正 + 门臂改写）、30 层 ARRAY
  2048 KiB 可用、本片新构 20 项 opclass 探针 2048 KiB 可用；71 套件全绿
  （默认 2 MiB libtest 栈，余量 ~20 KiB）。
- 测试：`tests/pg_type_enum_pa8_roundtrip.rs`（10 用例 + 1 栈探针）；2 个
  既有 golden 的旧拒绝断言同步（`pg_func_aggr_cast_roundtrip` 的
  DefineStmt 变体负例改 DOMAIN、`pg_utility_txn_roundtrip` 移除
  `CREATE TYPE` 拒绝）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,188 条**（**1,167 checked** +
  **21 gaps**；较第二十四片 +58 语句/+58 checked/±0 gaps）。
- 生成物：`parser_gen.rs` 59,707 → **59,790 行**，sha256
  `3cbab9f5252e77fca1894349ee4f8857e11deb530b24aff6a9eb0749eada4767`；
  规则动作臂 2,258（总 match 臂 2,388）；`TODO(adapt)` 695 → **616**
  （79 桩转正 + 15 既有臂改写；可达静默桩维持 **0**）；
  `scripts/regen.sh --check pg` 字节一致。

### PP13 片 26（2026-12-14）：触发器 / 规则 / 事件触发器族（PA8）

PA8 承接第五片：`CreateTrigStmt` ×2 / `RuleStmt` / `CreateEventTrigStmt` /
`AlterEventTrigStmt` / `AlterObjectDependsStmt`（TRIGGER 臂）/ `RenameStmt`
（TRIGGER 臂）/ `DropStmt`（TRIGGER 与 EVENT TRIGGER 两路）严格按上游
`parsenodes.h` REL_16_16 全字段镜像直译；`stmt:` 门 6 臂改节点门。

- **`CREATE TRIGGER` 全族**：普通形态（`TriggerActionTime` ×3、
  `TriggerEvents`/`TriggerOneEvent` ×7——OR 臂位或合并 + 上游同文案
  `duplicate trigger events specified`、`TriggerWhen`、`TriggerReferencing`
  族 ×9（`TriggerTransition` 节点；ROW/TABLE 均须显式拼写，上游同）、
  `TriggerForSpec` 族 ×4（缺省 STATEMENT 与显式 `FOR [EACH] STATEMENT`
  同 AST）、`TriggerFuncArgs` 族 ×7（Iconst 十进制串/FCONST/Sconst/
  ColLabel 同 `Node::String`））；约束形态（恒 `AFTER` + `FOR EACH ROW` +
  `transitionRels = NIL`、`FROM opposite_rel`（`OptConstrFromTable` ×2，
  `<range>` 通道零值承载 NULL）、`processCASbits` 镜像——NOT VALID /
  NO INHERIT 上游传 NULL 静默忽略，本镜像沿用 `process_cas_bits` 显式
  拒绝口径（D-42 占位符同形，`TRIGGER constraints cannot be marked …`））；
  触发器名上游只接受裸 `name`（`s.t2` 即语法错误）。
- **`ALTER TRIGGER`**：`RENAME TO` → `RenameStmt{OBJECT_TRIGGER}`
  （canonical 先触发器名再 ON 表）+ `[NO] DEPENDS ON EXTENSION` →
  `AlterObjectDependsStmt{OBJECT_TRIGGER}`（唯一翻译形态，其余 5 臂仍桩
  经节点门拒绝）+ `opt_no` ×2 转直译；上游 REL_16_16 **无**
  `ALTER TRIGGER ENABLE|DISABLE` 独立语句（`enable_trigger` 仅被
  `AlterEventTrigStmt` 引用；表级启停在片 21 的 `ALTER TABLE …`），该形态
  维持语法错误拒绝（「按 gram.y 实际归属」核对结论）。
- **`DROP TRIGGER`**：`object_type_name_on_any_name` TRIGGER 臂 +
  `DropStmt` on_any_name 两门转条件放行（objects =
  `lappend(any_name, makeString(name))`，canonical 还原 `… name ON tbl`
  书写形态）；POLICY/RULE 精确拒绝。
- **`CREATE/DROP RULE`**：`RuleStmt` mirror 全字段 + `RuleActionList` ×3 /
  `RuleActionMulti` ×2（空语句按上游丢弃）/ `RuleActionStmtOrEmpty` ×2 /
  `opt_instead` ×3（`ALSO` 与缺省同 AST，canonical 取短形 `DO`）/
  `event` ×4（`CMD_*` 判别值经 `<ival>` 映射既有 `ast::CmdType`，与
  `MergeWhenClause.commandType` 共用）；动作复用既有 stmt 面
  （SELECT/INSERT/UPDATE/DELETE/NOTIFY）。
- **EVENT TRIGGER 全族**：`CreateEventTrigStmt` ×2（`whenclause` =
  `DefElem(ColId, List(Sconst))` 列表）+ `event_trigger_when_list` ×2 +
  `event_trigger_when_item` + `event_trigger_value_list` ×2；
  `AlterEventTrigStmt` + `enable_trigger` ×4（'O'/'R'/'D'/'A' 字符码经
  `<ival>`——`<chr>` 不加 union 成员，D-42）；`DROP [IF EXISTS] EVENT
  TRIGGER`（`drop_type_name` 臂 + 两门扩容，文案更新）；
  `EXECUTE FUNCTION|PROCEDURE` 与参数表恒 `()` 同 AST——canonical 统一
  FUNCTION。
- **canonical unparse**：触发器按语法顺序全还原；多事件固定顺序
  INSERT/DELETE/UPDATE/TRUNCATE（顺序信息上游 AST 即不保留）；
  `FOR EACH STATEMENT`/`NOT DEFERRABLE`/`INITIALLY IMMEDIATE`/`ALSO`/
  `NEW TABLE AS` 的 AS 省略形态与缺省同 AST → canonical 短形。
- **`stmt:` 门**：6 臂改节点门（AlterEventTrigStmt/CreateTrigStmt/
  CreateEventTrigStmt/RuleStmt/RenameStmt（文案扩 TRIGGER）/
  AlterObjectDependsStmt）；`CREATE ASSERTION`、`ALTER EVENT TRIGGER
  RENAME`、`DROP POLICY|RULE … ON …`、`ALTER FUNCTION|… DEPENDS ON`
  维持精确拒绝。
- **帧槽与栈预算（D-41/D-42）**：全部新译臂走 `actions.rs` 帧槽辅助
  （透传臂新增 `take_str`/`take_bool`/`take_range`；构造臂 14 个含
  `create_trigger`/`create_constraint_trigger`/`trigger_events_or`/
  `rule_stmt`/`create_event_trigger`/`alter_event_trigger`/
  `alter_trigger_depends`/`trigger_rename`/`drop_trigger`）；未新增
  `CoreYySType` 成员（`%type <defelt> event_trigger_when_item` → `<node>`、
  `%type <chr> enable_trigger` → `<ival>`）；`CoreYySType` 1,352 B /
  `Node` 216 B 不变（新增 6 变体全 Box）。最小线程栈探针：基线 SELECT
  2028 → **2042 KiB**（+14 KiB / 70 桩转正 + 门臂改写）、20 实参触发器
  2041 KiB、12 语句 RULE 2041 KiB；72 套件全绿（D-44 门禁口径
  `RUST_MIN_STACK=8388608`）。
- 测试：`tests/pg_trigger_rule_pa8_roundtrip.rs`（9 用例 + 1 栈探针）；
  2 个既有 golden 的旧拒绝断言同步（`pg_utility_txn_roundtrip` 移除
  `CREATE TRIGGER` 拒绝行、`pg_func_aggr_cast_roundtrip` 的 BEGIN ATOMIC
  负例改 COMMENT ON）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,227 条**（**1,206 checked** +
  **21 gaps**；较第二十五片 +39 语句/+39 checked/±0 gaps）。
- 生成物：`parser_gen.rs` 59,790 → **59,846 行**，sha256
  `d4923e1b4ee7df71d8475d1decebf39f7c21bdc4aa2b0bad7016daa7be6ae53d`；
  规则动作臂 2,258（净相抵）；`TODO(adapt)` 616 → **546**
  （70 桩转正 + 8 门臂改写；`yyerror(` 282 → 284；可达静默桩维持 **0**）；
  `scripts/regen.sh --check pg` 字节一致。

### PP10b 语料与无 panic fuzz（2026-12-12）

- `tests/pg_corpus.rs` + `tests/corpus/pg_compat.txt`：**634 条**语句
  （**573 checked** + **61 gaps**，全部 distinct）。checked 行要求
  `parse -> unparse -> parse` 后 `ParseTree`（含字节位置）完全相等，且
  unparse 文本不动点；语料写作 canonical unparse 形态（位置相等的前提）。
  覆盖字面量/运算符优先级/函数与聚合/JOIN/DISTINCT/GROUP/HAVING/ORDER
  NULLS/LIMIT/OFFSET/FETCH/集合运算/CTE/子查询/DML/基础 DDL/第十一片
  表达式/第十二片窗口与聚合装饰/第十三片 NATURAL/USING、UPDATE FROM 与
  行赋值、DELETE USING、ON CONFLICT/DEFAULT VALUES/OVERRIDING、
  DROP INDEX/VIEW、第十四片 CHECK/FK/IDENTITY/CTAS/VIEW/索引选项/
  RENAME/ALTER COLUMN/ADD CONSTRAINT。gap 快照
  `tests/corpus/pg_compat.gaps`（`kind\tSQL\tmessage`，`UPDATE_GAPS=1`
  重生成）锁定 61 条显式拒绝/词法错误（SIMILAR/IS DISTINCT/`::real`/
  未知类型/`INTERVAL`/`BIT`/`TIME`/非白名单类型化字面量/`COALESCE`/
  VARIADIC/命名实参/LATERAL/ANY/ALL/ARRAY/递归 CTE/SEARCH/CYCLE/
  CURRENT OF/identity 序列选项/MATCH PARTIAL/VIEW IF NOT EXISTS/
  CHECK OPTION/opclass/未闭合注释与串等）。
- `tests/pg_fuzz.rs`：std-only xorshift64，**2100 次**（token 字母表随机、
  任意字节 lossy、种子 token 变异 + 17 条有效种子基线）；`catch_unwind`
  断言 parse 与 Ok 树的 unparse 均不 panic（不要求 Ok）。
- **fuzz 暴露并修复 2 个真 bug**（`src/dialect/pg/`）：
  1. `lexer.rs` 未闭合 `/*` 注释在 EOF 时 `scan_comment_body` 只挂 err、
     不离开 `Xc` 状态 → `core_next` 死循环。改为 EOF 产出 `LEX_ILLEGAL`
     （err 已挂起）并回 `Initial`；
  2. `bison_glue.rs` 词法错误把 `ParseError` 的 Display（含 span）塞进诊断
     message，`into_error` 再包一层，产生 "syntax error at …: syntax error
     at …: …" 重复前缀。改为只存 message（span 单独存）。
- 生成物未改动（当时 `parser_gen.rs` sha256 为 `ddf00798…`；
  第十一片后为 `4d59b8cb…`，第十二片后为 `91811925…`，第十三片后为
  `52e0d02d…`，见上）。

## P1 入口（续作指引）
1. ✅ 已完成：grammar/pg/ 三件套入库（入库时 @ REL_16_STABLE，现锁定
   REL_16_16，逐文件哈希已核）；bison 3.8.2 直通验证
   （519 终端 / 3285 规则 / 6223 状态 / 0 冲突）。
2. regen 增加 `pg` 子流程：bison 直接跑 gram.y → 从 gram.tab.c 提取
   yytname/yydefact/yydefgoto/yypact/yypgoto/yytable/yycheck/yyr1/yyr2 +
   `#define YYNTOKENS/YYNRULES/YYNSTATES/YYERROR_ACTION/YYACCEPT_ACTION/
   YYUNDEFTOK/YYMAXUTOK` 等常量（提取器原型见 regen.rs 的 sqlite 流程，同一
   find_array_body 可复用；注意 PG 表用 yytype_int16/int，含 yytranslate 需跳过）；
3. 运行时：bison 语义查表后端（yypact/yydefact + yycheck 分发，约 150 行，与
   lemon 引擎并存为两个后端，sltt 的 fallback/wildcard 仅 SQLite 有）；
4. scan.l → Rust 词法器（最大风险点：token 流差分必须建——与 psql/libpg_query
   对齐；kwlist.h 关键字 + lex 测试语料）；
5. PG 回归语料：src/test/regress/sql/ 核心 10 文件（select/joins/union/subselect/
   aggregates/with/insert/update/delete/…）作为验收语料；窗口 frame EXCLUDE golden；
6. pgAST 从 parsenodes.h 机械生成（NodeTag → enum，字段平移），动作按 gram.y
   规则号直译（makeNode→结构体构造、List→Vec、pstrdup→String）。

## P1 词法器 WIP 审计结论（2026-11-30，崩溃遗留 WIP 审计完成）

HANDOFF「未提交 WIP」五文件审计完毕，pg_token_diff **10/10 全绿**，全套件 11 套件
零失败。结论：WIP 有价值，全部保留并修复；无 delete-to-pass。

### 来源闭环（重要更正）

- 入库 scan.l 与上游 REL_16_16 **逐字节一致**（1493 行，本次重新拉取比对）。
- **base_yylex 不在 scan.l**——PG16 已将其移至 `src/backend/parser/parser.c`
  （327 行，含 UIDENT/USCONST 的 UESCAPE 三 token 合并）。lexer.rs 头注释
  "base_yylex（parser.c）"正确；此前按 scan.l 找前瞻包装是错误预期。

### lexer.rs 修复的真 bug（5 个）

1. **PARAM 分支缺 pos 推进**（HANDOFF 2026-11-26 预判的一行止血）：token 返回后
   pos 滞留 → 同一 token 无限产出 → OOM。修复：`self.pos = end`。
2. **cur_name 未过 YYTRANSLATE**：外部码直接索引 YYTNAME（内部号表）——
   UIDENT 外部码 259 索引到无关条目 → 前瞻包装整体失效（FORMAT/NOT/NULLS/
   WITH/WITHOUT/UIDENT/USCONST 全部未触发）。修复：外部码→YYTRANSLATE→内部号。
3. **UESCAPE 合并臂吞 token**：`swallow_lookahead=true` 后仍无条件回吐
   lookahead，且 `la=None` 落入回吐路径 → 三 token 合一失败。修复：对照
   parser.c:255-296 改为直接 `return Some(cur)`（第三 token 校验 SCONST +
   单字符合法转义符，错误位置指向第三 token，与 C 一致）。
4. **core_next 的 Initial-EOF 短路**：scan_initial 刚进入串状态（pos 已推进）时
   以 EOF 返回 None，串状态的 EOF 报错（scan.l `<xb><<EOF>>` 等按开始条件的
   规则）永不执行 → `'a\'b'` 的 `b'` 静默吞掉。修复：仅 `st == Initial` 才以
   EOF 结束。
5. **scan_xqs 的 qpos 错位 + wrapper EOF 传播**：调用方进入 Xqs 时 pos 已越过
   引号，`b(qpos)=='\''` 恒假 → quotecontinue 死代码、非续接回退错一位；
   wrapper 的 `core_next()?` 把 EOF 当 None 传播 → UIDENT 在前瞻读取处搁浅
   丢失。修复：qpos=pos-1 / 非续接 pos=qpos+1（yyless(1) 语义）；EOF 合成
   YYEOF 哨兵 token，lookahead 回吐时哨兵转 None。

### pg_token_diff want 序列裁决（6 处为前任手误，lexer 无错）

| 用例 | 裁决 | 依据 |
|---|---|---|
| `a::int` | want INT_P（非 IDENT） | `int` 在 kwlist.h（INT_P），ScanKeywordLookup 命中 |
| `/* a /* b */ c */` | 4 token（非嵌套） | scan.l 块注释至首个 `*/`，无嵌套 |
| `=-` | `'='` `'-'` 两 token | scan.l:930-956 剥尾 +/- 后 yyless 回流重扫 |
| `U& x` | IDENT u + Op & + IDENT x | {xufailed} yyless(1)，"& x" 推回流 |
| `$x abc` | '$'=外部码 36，name_of 渲染为 yytname[2] | 该名公式下不可表达，改 sym 直断 |
| `'a\'b'` | SCONST "a\\" + b' 位串未终止错误 | std_conforming_strings=on（xq），`b'` 触发 {xbstart} |
| name_num 辅助 | TOKEN_CODES 外部码 | 原用 YYTNAME 位置（内部号），与 sym 语义不匹配 |

### 遗留

- lib 5 条 unused 警告系历史遗留（SqlType/MetaProvider/Batch/Module 等），
  属 P1 动作直译未开始的正常中间态，随 P1 推进消化。
- parser.c 其余部分（str_udeescape/truncate_identifier）属语法层，随 pgAST
  阶段移植；当前 lexer 按既定契约保留 UIDENT/USCONST 原文 + uescape 字段。

## P2 落地状态（2026-12-01）

- **TiDB 适配直出已通**：grammar/mysql-tidb/adapted/parser_adapt.y
  （%union(Go) -> api.value.type {yySymType}、Go 动作 -> 行注释桩）->
  fork bison `-L rust` -> src/dialect/my/parser_gen.rs（48k 行，
  rustc -D warnings 零告警，已入库，src/dialect/my 新模块）。
- 骨架联动修复（fork 仓 feat/lalr1-rust 已推送）：token 常量 raw identifier
  （goyacc 小写 token 撞 Rust 关键字）、局部变量统一 yy_ 前缀（TiDB 868 个
  小写 token 常量在模块作用域撞 let 的 const-pattern 解析）。
- 下一步：MySQL 词法器移植（TiDB lexer.go 语义，Apache-2.0 可详参）->
  YyLexer 接胶 + smoke；TiDB 专有 token（ADMIN/SPLIT/PLACEMENT/...）在
  接入时显式 Unsupported；动作族手译同 PG 纪律。

## P2 入口（2026-11-30 许可结论定稿，语法来源换装）

- **语法来源 = TiDB parser.y 唯一源**（2026-12-01 定稿：vitess 不再采用
  ——转译出身较弱 + 经 bison 生成有 3 个 goyacc 遗留 s/r 冲突需人工裁决；
  grammar/mysql-vitess 已移除）。已入库并过 `fetch-grammar.sh --check`
  （grammar/upstreams.tsv 有许可结论全注）：BSD-style QL-LICENSE +
  Apache-2.0 双许可，出身为 2013 ebnf2y 从 EBNF 独立生成（cznic/ql），
  **非 MySQL GPL 派生**；v8.5.0（7df82b418d06d0a5）。
  **方言对齐基线 = TiDB；TiDB 专有特性不支持**（ADMIN/SPLIT/PLACEMENT 等
  非 MySQL 语法，接入时按 token 维度显式 Unsupported，不做静默遗漏）。
- **MySQL 官方源码（mysql-8.0.46）= 只读行为参考**：sql_yacc.yy 为
  GPLv2-only（Oracle 头文件明示），翻译语法结构 = GPLv2 演绎作品，与
  Apache-2.0 不兼容；语义/错误消息/词法怪癖可对照，禁抄产生式结构。
  Manticore sphinxql.y = GPLv3 + SphinxQL 搜索子集 -> 排除。
- bison fork（coreseekdev/bison feat/lalr1-rust）的 Rust skeleton 为
  P2 动作手译的落地机制（生成文件不受 GPL 传染）。
- MySQL 侧缺口形态 golden：SHOW VARIABLES LIKE、SET @a:=1、CAST … CHARACTER SET；
- 语料：官方文档示例语句清单 + 逐构造覆盖率账本（本文件更新），不许假装完成。

> **2026-12-12 更新**：本节的“维持 (a)、不 fork bison”是 2026-11-29 的历史结论；
> 2026-12-01 已转为 fork bison 直出管线（`scripts/adapt-for-rust-bison.py` →
> `gram_adapt.y` → `dendrodb/bison#feat/lalr1-rust -L rust` → `parser_gen.rs`，
> PG 51,935 行、lexer smoke 全绿）。本节保留作决策考古，不再代表当前方案。

### P2 首片（2026-12-12）：MySQL `SELECT` 最小端到端切片

> 以下为首片时点快照（直译 48 / 拒绝 101 / 桩 1,797，hash `33b205d4…`）。
> 当前总量见紧随其后的“P2 第二片”与 `docs/ACTION-TRANSLATION-MYSQL.md`。

- **管线**：`grammar/mysql-tidb/adapted/parser_adapt.y` → fork bison
  `-L rust` → `src/dialect/my/parser_gen.rs`。再生成命令与复现 hash 见
  `docs/ACTION-TRANSLATION-MYSQL.md` §2（本片实测 sha256
  `33b205d4ab17b834aa2bdf340abc6ba8694edb3ab596dd30a9b02a822d3a071a`，
  55,000 行，`TODO(adapt)` 1,797）。adapted 语法新增 `%locations` 与
  `%parse-param {, parse_tree: &mut ast::ParseTree }`（前导逗号规避
  `b4_remove_comma`），`yySymType` 指向 `ast::YySymType`。
- **词法**：`src/dialect/my/lexer.rs`（TiDB `lexer.go` 最小移植）：
  裸/反引号标识符（保留大小写、反引号加倍）、i64 整数 / decLit / floatLit、
  单双引号字符串（反斜杠转义 + 同引号加倍 + 相邻字面量拼接）、
  `SELECT/FROM/WHERE/AS/TRUE/FALSE/NULL/DUAL`、`,` `.` `*` `;` `(` `)` `=`、
  `-- ` / `#` / `/* */` 注释。hex/bit 字面量与 i64 溢出词法报错；
  TiDB 专有语句首关键字（ADMIN/SPLIT/PLACEMENT/FLASHBACK/CALIBRATE/
  TRACE/RECOMMEND/TIFLASH）以及双词前缀（`CREATE/ALTER/DROP/SHOW PLACEMENT`、
  `CREATE/DROP BINDING`、`SET CONFIG`、`SHOW STATS/BINDINGS`、
  `PLAN REPLAYER`、`IMPORT INTO`）在语句起始位置显式 `Unsupported`，其他
  位置仍是标识符。
- **AST**：`src/dialect/my/ast.rs` 镜像 TiDB 节点：`SelectStmt` /
  `SelectStmtOpts` / `FieldList` / `SelectField` / `WildCardField` /
  `Expr::{ValueExpr,ColumnNameExpr}` / `ColumnName` / `Value` /
  `TableRefsClause` / `Join` / `ResultSetNode` / `TableSource` / `TableName`；
  `%union` 镜像字段 `ident/expr/item/statement`。位置用字节 `offset`。
- **动作**：已直译 **48 臂**、纯显式拒绝 **101 臂**、直译动作内防御性拒绝
  **23 处**、仍桩 **1,797 臂**（另有 19 个上游本就无动作的原生臂）。
  支持面：`SELECT 1` / `SELECT 'x'` / `SELECT col` / `SELECT col FROM t` /
  `SELECT * FROM t`，并顺带覆盖整数/小数/浮点/字符串/布尔/NULL 常量、
  `col`/`t.col`/`db.t.col`、`AS` 别名、`t`/`db.t` 表、逗号 FROM 列表、
  多语句与尾分号、`NULL`/`TRUE`/`FALSE`。`=>` 比较、函数、括号表达式、
  `t.*`、WHERE、JOIN、GROUP/ORDER/LIMIT/HAVING/WINDOW、FROM DUAL、
  TABLESAMPLE、PARTITION、index hint、`SELECT options`、`TABLE`/`VALUES`
  等走显式 `Unsupported`（部分因词法器未识别首关键字而先得语法错误，见
  账本 §5/§7）。
- **unparse**：`src/dialect/my/unparse.rs`，canonical 重建（多语句 `; `、
  末句无分号、标识符反引号策略、字符串反斜杠转义）；子集外节点输出
  `/* unsupported: … */`。
- **入口/测试**：`dendro_parse::dialect::my::parse` /
  `my::unparse`（`lib.rs` 未新增根级 re-export，经 `dialect::my` 访问）。
  `tests/my_select_roundtrip.rs`（8 例：五形态 AST/offset、17 条 canonical
  同构、非 canonical 等价、位置、负例 span、显式 Unsupported、TiDB 关键字、
  空输入/仅分号）
  与 `tests/my_lexer.rs`（9 例：关键字/标点流、大小写、反引号、数字、
  字符串转义、注释、EOF、词法错误、TiDB 关键字位置语义）全绿。
  全量 `cargo test -p dendro-parse` 128 例 0 失败（含既有 PG/SQLite）。
- **下一片**：词法器关键字扩展 → WHERE 比较/AND/OR → DISTINCT/SELECT
  options → JOIN → 类型化字面量/变量/参数；并生成 MySQL 侧 `rules_gen.rs`
  （`R_*`/`RULE_TEXT`）对齐 PG 账本检索。风险与偏差详表见
  `docs/ACTION-TRANSLATION-MYSQL.md` §6/§7。

### P2 第二片（2026-12-12）：WHERE 表达式（比较 / AND-OR-NOT / 括号 / 谓词）

- **再生成**：同一命令，实测 sha256
  `501d3da50e0328a60a97eda7cc08b0328ea50a2bb4428bb0aeddfafdea9267d3`，
  55,147 行，`TODO(adapt)` 1,776（连续两次同 hash）。
- **词法**（`src/dialect/my/lexer.rs`）：关键字表增加
  `AND/OR/NOT/DISTINCT/IS/LIKE/IN/BETWEEN/ESCAPE`；运算符最长匹配
  `=` `!=` `<>` `<=` `>=` `<=>` 与单字符 `<` `>`（ASCII token 码）。
  单独 `!` 仍是词法错误（`! expr` 未译）。
- **AST**（`src/dialect/my/ast.rs`）：新增 TiDB 镜像
  `BinaryOperationExpr`/`UnaryOperationExpr`/`ParenthesesExpr`/`IsNullExpr`/
  `PatternInExpr`/`BetweenExpr`/`PatternLikeOrIlikeExpr`，`opcode.Op` 子集
  `Op`，`Item::{Bool,Op,ExprList}`。表达式位置 `offset` = 表达式起始字节。
- **动作**（31 臂）：`Expression` 的 OR/AND/NOT、`BoolPri` 的 IS NULL 与
  比较、`CompareOp` ×8、`BetweenOrNotOp`/`IsOrNotOp`/`InOrNotOp`/
  `LikeOrNotOp` ×2、`PredicateExpr` 的 IN/BETWEEN/LIKE、`ExpressionList` ×2、
  `LikeOrIlikeEscapeOpt` ×2、`NotSym: not2`、`SimpleExpr: '(' Expression ')'`、
  `WhereClause`；`SelectStmt`/`SelectStmtFromTable` 接线 `where_clause`。
  优先级完全沿用语法声明（OR < AND < BETWEEN < 比较 < NOT）。
  `SimpleExpr: SubSelect` 由静默桩改为显式拒绝，避免括号直译后子查询静默
  得到 `Expr::Empty`。
- **unparse**：新节点全部 canonical 重建；括号只在 AST 有
  `ParenthesesExpr` 时输出；`!=` → `<>`；LIKE 缺省 escape 反斜杠省略 ESCAPE。
- **测试**：`tests/my_where_roundtrip.rs` 13 例（AST/offset、7 种比较、
  优先级、IS NULL/IN/BETWEEN/LIKE、括号、30 条 canonical 同构、非 canonical
  不动点、负例 span、显式拒绝、关键字反引号）；`tests/my_lexer.rs` 增至 11 例
  （新关键字流 + 运算符最长匹配与区间）。
- **统计**：动作臂 1,965 = 直译 79 + 纯拒绝 91 + 原生 19 + 桩 1,776；
  `yyerror(` 123 次（91 纯拒绝 + 32 直译内防御，其中 1 条是 ESCAPE 参数错误的
  Syntax 消息）。`SELECT DISTINCT 1` 现显式 `Unsupported: SELECT options`。

### P2 第三片（2026-12-12）：SELECT 选项 + ORDER BY / LIMIT

- **再生成**：同一命令，实测 sha256
  `98d73b085ef010077eabc5cedc524b3d7804d05fa91f6948de77ebd70e20242a`，
  55,373 行，`TODO(adapt)` 1,750（连续两次同 hash）。
- **词法**：关键字表增加 `ALL/ORDER/BY/ASC/DESC/LIMIT/OFFSET`；关键字 token
  现在携带 ident 原文（TiDB scanner 语义），修复 `SELECT escape/offset` 经
  `UnReservedKeyword` 得到空串列名的静默错误。保留字裸写作列名 → 语法错误；
  `ESCAPE`/`OFFSET`（非保留字）仍可裸写。
- **AST**：新增 `OrderByClause`/`ByItem`/`Limit`/`PositionExpr`；
  `SelectStmt` 增加 `order_by`/`limit`；`Item::{OrderByClause,ByItems,ByItem,
  Limit}`。`ByItem` 保留上游 `Desc`/`NullOrder`；`ByItem::new` 复刻整数 →
  `PositionExpr` 改写；位置字段在占用 `offset` 名处改用 `pos`。
- **动作**（18 臂 + 10 臂拒绝）：`DistinctOpt`、`SelectStmtOpt(DistinctOpt)`、
  `SelectStmtOptsList`（合并 + ALL/DISTINCT 互斥）、`LengthNum`/`LimitOption`、
  `SelectStmtLimit`（`n` / `offset, n` / `n OFFSET m`）、`ByList`/`ByItem`/
  `Order`；`SelectStmt`/`SelectStmtFromTable` 接线 `order_by`/`limit`。
  `FETCH FIRST/NEXT … ONLY`、`LIMIT ?`、hints/priority/SQL_* 选项显式拒绝。
- **unparse**：`SELECT DISTINCT/ALL`、`ORDER BY item [ASC|DESC]`（隐式升序省略
  方向、显式 ASC 保真）、`LIMIT [offset,] count`（`n OFFSET m` 规范化）。
- **测试**：`tests/my_order_limit_roundtrip.rs` 7 例（选项/ORDER/LIMIT 的
  AST 与 pos、canonical 同构、`n OFFSET m` 不动点、ALL+DISTINCT 冲突、保留字/
  非保留字列名、负例 span）；`my_lexer` 增至 12 例。全量 151 例 0 失败。
- **统计**：动作臂 1,965 = 直译 97 + 纯拒绝 99 + 原生 19 + 桩 1,750；
  `yyerror(` 152 次（99 纯拒绝 + 51 直译内防御 + ALL/DISTINCT 冲突 + 骨架 1，
  其中 148 条带 `unsupported: ` 前缀）。

### P2 第四片（2026-12-12）：JOIN

- **再生成**：同一命令，实测 sha256
  `ac3fee52fa049df74de100304e121908d5d8197400f3fbb283b2d99ab339e46f`，
  55,791 行，`TODO(adapt)` 1,738（连续两次同 hash）。
- **词法**：关键字表增加 `JOIN/INNER/LEFT/RIGHT/CROSS/OUTER/ON/NATURAL/
  USING/STRAIGHT_JOIN/FULL/LATERAL`。`FULL` 在 TiDB 是非保留字（仍可作标识符），
  词法化为 token；`FULL [OUTER] JOIN` 在表别名位置由词法器前瞻拒绝（span 覆盖
  短语，反引号形式与 `AS full`/表名 `full` 不受影响）。`LATERAL` 为 adapted 语法
  新增 token（TiDB v8.5 无此形态，仅用于显式拒绝；MySQL 8 本就保留）。
- **AST**：`Join` 增加 `on: Option<OnCondition>` / `offset`；`JoinType` 扩为
  `CrossJoin`/`LeftJoin`/`RightJoin`；新增 `OnCondition{expr, offset}`；
  `TableSource` 增加 `offset`（表名起点）；`Item::JoinType`；
  `ResultSetNode::from_item` 统一 `TableRef` 的 `TableSource`/`Join` 载荷。
  `Join.offset` = 左表引用起点，`OnCondition.offset` = `ON` 关键字起点。
- **动作**（6 臂 + 11 臂拒绝）：`TableRef: JoinTable` 直通；`JoinTable` 的
  `TableRef CrossOpt TableRef`（无 ON CrossJoin）、`… ON Expression`、
  `TableRef JoinType OuterOpt JOIN TableRef ON Expression`；`JoinType` 的
  `LEFT`/`RIGHT`。`USING`（2）、`NATURAL`（2）、`STRAIGHT_JOIN`（3）改纯拒绝；
  语法末尾新增 `LATERAL` 派生表 ×2 与表函数 ×2 拒绝规则（yyn 2932–2935）。
- **unparse**：`CrossJoin + On` → `JOIN … ON`；`Left/RightJoin` →
  `LEFT|RIGHT JOIN … ON`；无 ON 的 `JOIN`/`INNER`/`CROSS` → 逗号形式；
  `ON` 表达式复用 WHERE 片。`INNER`/`CROSS`/`OUTER` 拼写不进入 AST。
- **测试**：`tests/my_join_roundtrip.rs` 10 例（类型变体、AST/位置、别名、
  链式左结合、ON 优先级/复用、canonical 同构、非 canonical 不动点、负例 span、
  显式拒绝、关键字与 FULL 别名边界）。全量 180 例 0 失败。
- **统计**：动作臂 1,969 = 直译 103（含 58 处防御性拒绝）+ 纯拒绝 109 +
  原生 19 + 桩 1,738；`yyerror(` 169 次（其中 165 条带 `unsupported: ` 前缀；
  FULL JOIN 由词法器拒绝，不计入）。

### P2 第五片（2026-12-12）：GROUP BY / HAVING / 聚合

- **再生成**：同一命令，实测 sha256
  `120ec63a43ce57e3c4f61ea3bbd53360658c6bdd569173b0bf0bb571035e5cf6`，
  56,015 行，`TODO(adapt)` 1,722，`yyerror(` 190（连续两次同 hash）。
- **词法**：关键字表增加 `GROUP/HAVING/WITH/ROLLUP/OVER/AVG/SUM/MIN/MAX`；
  `COUNT/SUM/MIN/MAX/GROUP_CONCAT` 仅在紧跟 `(` 时映射到上游 `builtin*`
  token（`COUNT (*)` 与 TiDB 一样先得语法错误）；`OVER` 使窗口子句到达
  显式拒绝臂。`GROUP/HAVING/WITH/OVER` 是保留字；`ROLLUP/SUM/MIN/MAX/AVG`
  经 `UnReservedKeyword` 仍可裸写作列名。
- **AST**：新增 `GroupByClause{items, rollup, pos}`（复用 `ByItem`）、
  `HavingClause{expr, offset}`、`AggregateFuncExpr{f, args, distinct, offset}`；
  `SelectStmt` 增加 `group_by`，`having` 由 `Option<Expr>` 改为
  `Option<HavingClause>`；`Item::GroupByClause`/`Item::HavingClause`。
- **动作**（16 臂 + 4 臂纯拒绝）：`WithRollupClause`（false/true）、
  `GroupByClause`、`HavingClause`、`DefaultFalseDistinctOpt`、
  `BuggyDefaultFalseDistinctOpt`、`OptWindowingClause(空)`、`SumExpr` 的
  `AVG`/`COUNT(expr)`/`COUNT(*)`/`MAX`/`MIN`/`SUM`、`SimpleExpr: SumExpr`
  直通；`COUNT(DISTINCT …)`/`COUNT(ALL …)`/`GROUP_CONCAT(…)`/
  `OptWindowingClause: WindowingClause` 改纯拒绝。`SelectStmtBasic`/
  `SelectStmtFromTable`/无 FROM `SelectStmt` 三处接线 `group_by`/`having`。
- **unparse**：`GROUP BY item[, …] [WITH ROLLUP]`（复用 `ByItem`）、
  `HAVING <expr>`、聚合 `NAME(args)`（大写函数名）；`COUNT(*)`/`COUNT(1)`
  同构，统一输出 `COUNT(*)`。
- **测试**：`tests/my_group_agg_roundtrip.rs` 7 例（AST/offset、单/多键、
  ROLLUP、HAVING 表达式复用、聚合 in SELECT+HAVING、canonical/roundtrip、
  负例 span、DISTINCT/ALL/GROUP_CONCAT/OVER 显式拒绝）；`my_lexer` 增至 13 例。
  全量测试 0 失败。
- **统计**：动作臂 1,969 = 直译 119（含 79 处防御性拒绝）+ 纯拒绝 109 +
  原生 19 + 桩 1,722；`yyerror(` 190 次（其中 186 条带 `unsupported: ` 前缀；
  FULL JOIN 由词法器拒绝，不计入）。

### P2 第六片（2026-12-12）：集合运算（UNION/INTERSECT/EXCEPT）与括号 SELECT

- **再生成**：同一命令，实测 sha256
  `e4e97b35d240e868d9f1a3463746eb6e1192f08eb1b49854b26553f4c1cdec9e`，
  56,620 行，`TODO(adapt)` 1,698，`yyerror(` 243（连续两次同 hash）。
- **词法**：新增保留字 `UNION/INTERSECT/EXCEPT`（上游不在
  `UnReservedKeyword`/`NotKeywordToken`/`TiDBKeyword`）与 `TABLE/VALUES/ROW`
  （MySQL 保留字；`ROW` 使 `VALUES ROW(…)` 走完 `ValuesStmtList`）。
  裸写为列名 → 语法错误，反引号仍可作标识符。
- **AST**：TiDB 形状 `SetOprStmt{select_list, order_by, limit, is_in_braces,
  offset}`、`SetOprSelectList{selects, after_set_operator, limit, order_by,
  offset}`、`SetOprType`（`Union/UnionAll/Except/ExceptAll/Intersect/
  IntersectAll`）、`SetOprItem::{Select,SelectList}`、`SubqueryExpr`、
  `ResultSetNode::{Select,SetOpr}`、`Statement::SetOpr`；`SelectStmt` 增加
  `after_set_operator`/`is_in_braces`；`Item::{SetOprType,SetOprNodes}`。
- **动作**（19 臂 + 5 臂纯拒绝）：`DefaultTrueDistinctOpt(空=true)`、
  `SubSelect` 的 `(SelectStmt)`/`(SetOprStmt)`/`(SubSelect)` 三形态、
  `SetOprStmtWoutLimitOrderBy` ×2、`SetOprStmtWithLimitOrderBy` ×6、
  `SetOprClauseList`（写 `AfterSetOperator` + 拼接）、`SetOprClause` ×2、
  `SetOpr` ×3、`Statement: SubSelect`（解包 + `IsInBraces=true`）。
  `SetOprStmt: WithClause …` ×2、`SelectStmtWithClause` ×2、
  `SubSelect: '(' SelectStmtWithClause ')'` 改纯拒绝（`WITH clause (CTE)`、
  `TABLE statement`、`VALUES statement` 均响亮拒绝）。
- **语义**：TiDB 语法把三种算子放在同一左递归列表（无 MySQL 8 的
  INTERSECT 高优先级）；尾操作数 `ORDER BY`/`LIMIT` 上提到 `SetOprStmt` 并从
  尾 `SelectStmt` 清空；括号操作数产生嵌套 `SetOprSelectList`，canonical
  恒加括号（`(SELECT 1) UNION (SELECT 2)` 与 `SELECT 1 UNION SELECT 2`
  不同构）；`UNION DISTINCT` 规范化为 `UNION`；`SubqueryExpr` 恒输出 `( … )`。
- **测试**：`tests/my_setop_roundtrip.rs` 8 例（AST/offset、算子与
  ALL/DISTINCT、括号操作数与顶层 `(SELECT …)`、左结合平铺、ORDER BY/LIMIT
  上提、canonical/roundtrip、负例 span、WITH/CTE/TABLE/VALUES 显式拒绝）；
  `my_lexer` 增至 14 例。全量测试 0 失败。
- **统计**：动作臂 1,969 = 直译 138（含 126 处防御性拒绝，其中 1 条
  ESCAPE 为 Syntax）+ 纯拒绝 114 + 原生 19 + 桩 1,698；`yyerror(` 243 次
  （其中 239 条带 `unsupported: ` 前缀；FULL JOIN 由词法器拒绝，不计入）。

### P2 第七片（2026-12-12）：DML（INSERT/UPDATE/DELETE）

- **再生成**：同一命令，实测 sha256
  `5953e241c7fade1c3803e64e58bc7c974ff1962ef50270e4eb186f8af71c9425`，
  57,237 行，`TODO(adapt)` 1,646，`yyerror(` 317（连续两次同 hash）。
- **词法**：新增 `INSERT/INTO/UPDATE/SET/DELETE/REPLACE/DUPLICATE/KEY/
  IGNORE/QUICK/LOW_PRIORITY/HIGH_PRIORITY/DELAYED/VALUE/DEFAULT/PARTITION`
  （`DUPLICATE/QUICK/VALUE` 非保留字仍可裸作标识符；`DEFAULT`/`PARTITION`
  保留字）；`SET` 成为关键字后，TiDB 双词前缀判据改为“带 ident 载荷的
  非字符串 token”，`SET CONFIG` 的显式拒绝保持不变。
- **AST**：TiDB 形状 `InsertStmt{table, columns:Option<Vec<ColumnName>>,
  lists, select, is_replace, ignore_err, setlist, offset}`、
  `UpdateStmt{table_refs, list, where_clause, offset}`、
  `DeleteStmt{table_refs, where_clause, is_multi_table, quick, offset}`、
  `Assignment{column, expr, offset}`；`Statement::{Insert,Update,Delete}`；
  `StatementList` 接收判据放宽为 `Statement::is_parsed()`。
  `columns` 区分上游 `nil`（无清单）与空切片（`INSERT INTO t () …`）。
- **动作**（32 臂 + 22 臂纯拒绝）：`ColumnName` ×3、`ColumnNameList` ×2、
  `ColumnNameListOpt(空)`、`Assignment`、`AssignmentList` ×2、
  `InsertIntoStmt`、`InsertValues` ×8（列清单/无列清单、`VALUES` 多行、
  `SelectStmt`/`SetOprStmt`/`SubSelect`）、`ValuesList` ×2、`RowValue`、
  `ValuesOpt(空)`、`Values` ×2、`DeleteWithoutUsingStmt`（单表）、
  `UpdateStmtNoWith`（单表）、`PriorityOpt(空)`、`IgnoreOptional(空)`、
  `QuickOptional(空)`、`TableOptimizerHintsOpt(空)`、`LimitClause(空)`、
  `OnDuplicateKeyUpdate(空)`。显式拒绝：`REPLACE`、`ON DUPLICATE KEY
  UPDATE`、`INSERT/UPDATE IGNORE`、`LOW/HIGH_PRIORITY`/`DELAYED`、
  `PARTITION`、`DELETE QUICK`、多表 UPDATE/DELETE、UPDATE/DELETE 的
  `ORDER BY`/`LIMIT`、`INSERT … SET`、`VALUES (DEFAULT)`、`WITH` + DML。
- **unparse**：`INSERT INTO t [(cols)] VALUES (…), (…)` /
  `INSERT INTO t [(cols)] <query>`、`UPDATE t SET col = expr, … [WHERE …]`、
  `DELETE FROM t [WHERE …]`；`INTO` 恒输出，括号化 `INSERT … SELECT`
  按 `is_in_braces` 重建。
- **测试**：`tests/my_dml_roundtrip.rs` 11 例（AST/offset、多行 VALUES、
  INSERT SELECT、UPDATE/DELETE、canonical/roundtrip、负例 span、显式拒绝、
  DML 关键字词法）。全量测试 0 失败。
- **统计**：动作臂 1,969 = 直译 170（含 178 处防御性拒绝，其中 1 条
  ESCAPE 为 Syntax）+ 纯拒绝 136 + 原生 17 + 桩 1,646；`yyerror(` 317 次
  （其中 313 条带 `unsupported: ` 前缀）。

### MySQL P2 第八片：算术/一元/普通函数（2026-12-12）

- **词法**：补 `+ - / % ! ~`（ASCII token；`!=`/`-- ` 注释/`/* */` 注释
  保持最长匹配）；`CASE/WHEN/THEN/ELSE/END/COALESCE` 关键字化，`CAST` 恒产出
  `builtinCast`，`FILTER` 仅在 `)` 后紧跟 `(` 时产出 `filterKwd`；实参位置的 `=>` / `VARIADIC` 在
  词法层显式 `Unsupported`（`named function argument (=>)` / `VARIADIC function argument`）。
- **语法**：直译 `BitExpr '+'/'-'/'*'/'/'/'%'`（`Plus/Minus/Mul/Div/Mod`，
  优先级/结合性完全交给 `%left` 声明）、`SimpleExpr` 一元
  `'!'/'~'/'-'/'+'`（`Not2/BitNeg/Minus/Plus`，`%prec neg`）、
  `ExpressionListOpt`（空/非空）、`FunctionCallGeneric: identifier '(' … ')'`
  （普通函数 `f()`/`f(a)`/`f(a,b,…)`）。`SimpleExpr: FunctionCallGeneric`
  由纯拒绝改为 `<expr>` 直通 + 防御。
- **新显式拒绝**（yyerror+YYERROR）：`CASE …`（1456）、`CAST(x AS 类型)`
  三条 `identifier` 目标臂（1452–1454）、普通函数 `OVER`（1430）、普通函数
  `FILTER (WHERE …)`（1431）、聚合 `FILTER`（1432）、模式限定
  `db.f(…)`（1599）。`COALESCE(…)`/`LEFT(…)` 沿用 `FunctionCallKeyword`
  （1427）拒绝；`VARIADIC` 无产生式 → 语法错误。
- **AST**：`Expr::FuncCallExpr` + `FuncCallExpr{tp,schema,fn_name,args,offset}`
  + `FuncCallExprType`；`Op` 新增 `Plus/Minus/Mul/Div/Mod/BitNeg/Not2`。
- **unparse**：优先级感知渲染（镜像 `%left`/`%prec`；左子 `<`、右子 `<=`
  补括号），一元 `-x/+x/~x/!x`、`- -x` 空格防注释，`NOT` 平铺；函数名保留
  词法拼写并必要时反引号。
- **测试**：`tests/my_expr_roundtrip.rs` 10 例（AST/offset、优先级/结合性、
  一元、函数、WHERE/DML 接线、canonical/roundtrip、负例 span、显式拒绝、
  手写 AST 括号化）；更新 `my_lexer`（`!` 不再是词法错误 + 算术算子 + `=>`）
  与 `my_where/my_select` 的旧 Unsupported 断言。全量 0 失败。
- **统计**：`grep` 动作臂 1,979（+7）；`TODO(adapt)` 1,643（−3）；
  `yyerror(` 316（−1）；`unsupported: ` 前缀 312；已直译 183（+13）、
  纯拒绝 133（−3）、原生 16（−1）。生成物 57,383 行，sha256
  `e1c41538…`（两次同 hash）。

### MySQL P2 第九片：DDL（2026-12-12）

- **词法**：补 `CREATE/DROP/ALTER/ADD/COLUMN/INDEX/VIEW/PRIMARY/UNIQUE/
  ENGINE/IF/EXISTS/INT/INTEGER/BIGINT/VARCHAR/TEXT/BOOL/BOOLEAN/DECIMAL`
  与高级子句关键字 `CONSTRAINT/FOREIGN/REFERENCES/CHECK/GENERATED/ALWAYS/
  AUTO_INCREMENT/COMMENT/CHARACTER/CHARSET/COLLATE/BTREE/HASH`；关键字 token
  携带 ident 原文，非保留字（`ENGINE/BTREE/HASH` 等）经 `UnReservedKeyword`
  仍可作裸标识符。
- **语法/AST**：直译 `CreateTableStmt`（`ColumnDef`/`types.FieldType`/
  `ColumnOption`/`Constraint`（`IndexDef`）/`IndexPartSpecification`/
  `TableOption`/`ENGINE`）、`CreateIndexStmt`、`DropTableStmt`（含
  `DropViewStmt`）、`AlterTableStmt` 的 `ADD [COLUMN]` / `DROP [COLUMN]`；
  `Statement` 增加 `CreateTable/CreateIndex/DropTable/AlterTable`，
  `is_parsed()` 接收 DDL。所有 DDL 节点补字节 `offset`。
- **显式拒绝**（yyerror+YYERROR）：AUTO_INCREMENT、COMMENT、CHECK、
  FOREIGN KEY、REFERENCES、GENERATED、COLLATE、SERIAL、ON UPDATE、
  PARTITION BY、字符集/排序、表 AUTO_INCREMENT、CREATE TABLE
  SELECT/LIKE、TEMPORARY、ON COMMIT、UNSIGNED/ZEROFILL、函数索引键、
  索引 USING/TYPE/COMMENT/LOCK/ALGORITHM、CREATE VIEW、空 ALTER TABLE、
  ALTER ADD (cols)/constraint、DROP PRIMARY KEY/INDEX/FOREIGN KEY、
  MODIFY/CHANGE、ALTER TABLE 表选项。
- **unparse**：`CREATE TABLE`（列→约束→ENGINE；INTEGER→INT、
  BOOLEAN→BOOL、CONSTRAINT name→索引名形式）、`CREATE [UNIQUE] INDEX`、
  `DROP TABLE|VIEW [IF EXISTS]`、`ALTER TABLE ADD/DROP COLUMN`；
  canonical 再解析 AST 同构。
- **测试**：`tests/my_ddl_roundtrip.rs` 12 例（AST/offset、全部基础类型、
  可空/默认值/PK/UNIQUE、复合/命名键、CREATE INDEX UNIQUE/前缀长度/DESC、
  DROP IF EXISTS、ALTER ADD/DROP、ENGINE、负例 span、显式拒绝、关键字
  token）；更新 `my_lexer` 的 `CREATE` 关键字断言。全量 0 失败。
- **统计**：`grep` 动作臂 1,979（不变）；`TODO(adapt)` 1,491（−152）；
  `yyerror(` 472（+156）；`unsupported: ` 前缀 468；已直译 275（+92）、
  纯拒绝 194（+61）、原生 16。生成物 58,539 行，sha256
  `627cb793…`（两次同 hash）。

### MySQL P2 第十一片：查询组合（WITH/CTE、派生表、子查询表达式，2026-12-12）

- **词法**：新增 `RECURSIVE`（保留字）、`ANY`/`SOME`（非保留字 token）；
  `WITH`/`ALL`/`EXISTS` 已在既有关键字表。`ANY`/`SOME` 经
  `UnReservedKeyword` 仍可裸写作标识符。
- **语法/AST**：直译 `WithClause`/`WithList`/`CommonTableExpr`/
  `IdentList`/`IdentListWithParenOpt`/`AnyOrAll` 与
  `SelectStmtWithClause`、`SetOprStmt: WithClause …`、
  `UpdateStmt: WithClause …`、`DeleteFromStmt: WithClause …`、
  `InsertValues: SelectStmtWithClause`、`SubSelect: '(' SelectStmtWithClause ')'`、
  `TableFactor: SubSelect TableAsNameOpt`、`SimpleExpr: SubSelect / "EXISTS" SubSelect`、
  `PredicateExpr … SubSelect`、`BoolPri … AnyOrAll SubSelect`。
  新增 AST 节点 `WithClause`/`CommonTableExpression`/`ExistsSubqueryExpr`/
  `CompareSubqueryExpr`；`PatternInExpr` 增 `sel`；`SelectStmt`/
  `SetOprStmt`/`UpdateStmt`/`DeleteStmt` 增 `with`；`SelectStmt` 增
  `with_before_braces`；`TableSource.source` 改为 `Box<ResultSetNode>`
  （基表 `ResultSetNode::TableName`，派生表 `Select`/`SetOpr`）。
- **递归 CTE**：仅**语法结构性**支持——记录并重建 `RECURSIVE`，不校验
  自引用/终止条件；测试只断言结构。
- **显式拒绝**（yyerror+YYERROR）：派生表缺别名
  （`derived table without alias`）、`( TableRefs )` 括号表引用、
  `LATERAL` 派生表/表函数、`WITH … DELETE … USING`（多表 DELETE 未译）。
- **unparse**：`WITH [RECURSIVE] name[(cols)] AS (query), …` 前置到
  SELECT/UNION/UPDATE/DELETE；`with_before_braces` 区分
  `WITH … (SELECT …)` 与 `(WITH … SELECT …)`；派生表输出
  `(query) AS alias`；`IN/EXISTS/ANY|ALL (subquery)` 恒括号，`SOME` 规范化为
  `ANY`。
- **测试**：`tests/my_compose_roundtrip.rs` 15 例（CTE 单/列清单/链/递归/
  集合运算/括号/DML/INSERT SELECT、派生表/连接派生/括号表引用、
  标量/IN/NOT IN/EXISTS/NOT EXISTS/ANY/SOME/ALL/嵌套、缺别名负例）。
  更新旧负例（`WITH`/子查询/派生表转为正例）。
- **语料**：`tests/corpus/my_compat.txt` 390 distinct（+26），checked 347
  （+30），gaps 43（−4：移出 6 条已支持、新增 2 条缺别名显式拒绝）。
- **统计**：`TODO(adapt)` 1,452（−12）；`yyerror(` 513（+20）；
  `unsupported: ` 前缀 509；已直译 328（+26）、纯拒绝 185（−14）、
  防御 311（+20）；动作臂 1,982（不变）。生成物 59,319 行，sha256
  `6b7ed192…`（两次同 hash）。全量 `cargo test -p dendro-parse` 通过。

### MySQL P2 第十二片：JOIN/DML 扩展（NATURAL/USING/FULL/STRAIGHT_JOIN、REPLACE/ON DUPLICATE/IGNORE、UPDATE+DELETE ORDER+LIMIT，2026-12-12）

- **词法**：`NATURAL`/`USING`/`STRAIGHT_JOIN` 已是既有 token；`FULL` 仍是非
  保留字 `full`，新增上下文 token `fullJoin "FULL_JOIN"`——仅在前一 token
  能结束表引用/`ON` 表达式（identifier/`)`/数字/字符串/TRUE/FALSE/NULL）且
  紧跟 `[OUTER] JOIN` 时产出。`AS full`、表名 `full`、`,` 后 `full`、反引号
  `` `FULL` `` 不受影响。`IGNORE` 由“仅拒绝”转为可产生 `Bool(true)`。
- **语法/AST**：直译 `JoinTable` 的 `USING`（CrossOpt / LEFT|RIGHT）、
  `NATURAL [LEFT|RIGHT] [OUTER] JOIN`、`STRAIGHT_JOIN [ON|USING]`；语法末尾
  追加 2 条 `JoinTable` FULL JOIN 产生式（保持既有 yyn 不变）。
  `Join` 补 `using: Vec<ColumnName>`（`r#using`）、`natural_join`、
  `straight_join`；`JoinType` 增 `FullJoin`（adapt 扩展）。DML 侧直译
  `ReplaceIntoStmt`（`is_replace`）、`OnDuplicateKeyUpdate`
  （`InsertStmt.on_duplicate`）、`INSERT/UPDATE IGNORE`（`ignore_err`）、
  `LimitClause`（`UpdateStmt.limit`/`DeleteStmt.limit`）与
  `Update`/`Delete` 的 `ORDER BY`（`order`）。
- **canonical**：`NATURAL [LEFT|RIGHT] JOIN`、`… USING (col, …)`、
  `STRAIGHT_JOIN … [ON|USING]`、`FULL JOIN …`（OUTER 省略）；
  `REPLACE INTO …`、`INSERT IGNORE … ON DUPLICATE KEY UPDATE col = expr, …`、
  `UPDATE [IGNORE] … [ORDER BY …] [LIMIT n]`、`DELETE FROM … [ORDER BY …]
  [LIMIT n]`。
- **仍显式拒绝**：多表 UPDATE/DELETE（含 `DELETE … USING`）、
  `DELETE IGNORE`、`INSERT … SET`、priority/hint/PARTITION；FULL JOIN 缺
  条件、`NATURAL … ON`、`USING ()`、`LIMIT 1, 2`、`REPLACE … DEFAULT VALUES`
  报 Syntax。
- **测试**：`tests/my_join_using_upsert.rs` 11 例（各 JOIN 形态/方向/
  USING 多列/链式、REPLACE VALUES+SELECT、upsert 多赋值、IGNORE、UPDATE/
  DELETE ORDER+LIMIT、canonical 端到端、负例）。更新
  `my_join_roundtrip`/`my_dml_roundtrip` 的旧拒绝断言。
- **语料**：`tests/corpus/my_compat.txt` 416 distinct（+26），checked 377
  （+30），gaps 39（−4：移出 8 条已支持、新增 4 条多表 DML/DELETE IGNORE
  拒绝）。
- **统计**：`TODO(adapt)` 1,452（不变）；`yyerror(` 533（+20），
  `unsupported: ` 前缀 529；已直译 341（+13）、纯拒绝 174（−11）、
  防御 342（+31）；动作臂 1,984（+2，FULL JOIN 新产生式）。生成物 59,725
  行，sha256 `9ce6ba6b…`（两次同 hash）。全量 `cargo test -p dendro-parse`
  通过。

### MySQL P2 第十三片：窗口/关键字函数（OVER/WINDOW/帧、聚合 DISTINCT、FILTER、COALESCE/MOD、IS TRUE，2026-12-12）

- **语法/AST**：直译 `OptWindowingClause`/`WindowingClause`/`WindowSpec`
  （`OptExistingWindowName`/`OptPartitionClause`/`OptWindowOrderByClause`/
  `OptWindowFrameClause`）、`WindowClauseOptional`（命名 `WINDOW w AS (…)`）、
  `WindowFrameUnits`/`WindowFrameExtent`/`WindowFrameStart`/
  `WindowFrameBetween`/`WindowFrameBound`、`WindowFuncCall` 12 臂
  （`ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/NTILE/LEAD/LAG/
  FIRST_VALUE/LAST_VALUE/NTH_VALUE`）与 `OptLeadLagInfo`/`OptLLDefault`/
  `OptNullTreatment`/`OptFromFirstLast`。新增 AST `WindowFuncExpr`/
  `WindowSpec`/`PartitionByClause`/`FrameClause`/`FrameExtent`/`FrameBound`/
  `FrameType`/`FrameBoundType`/`IsTruthExpr`，`SelectStmt.window_specs`、
  `AggregateFuncExpr.filter`；聚合 8 臂按 `OVER` 是否存在分别构造
  `AggregateFuncExpr`/`WindowFuncExpr`，DISTINCT 布尔直译。`IS [NOT]
  TRUE/FALSE` 直译 `IsTruthExpr`，`IS [NOT] UNKNOWN` 折叠 `IsNullExpr`。
  `COALESCE`/`LEFT`/`RIGHT` 经 `FunctionNameConflict` 白名单直译
  （`Tp=Keyword`），`MOD(a,b)` 折成 `BinaryOperationExpr{Mod}`；聚合
  `FILTER (WHERE …)` 为 adapt 扩展（语法顺序 `OVER` → `FILTER`）。
- **canonical**：`OVER w` 纯别名不加括号、`OVER ( … )` 依次
  ref/PARTITION/ORDER/帧；帧单边界（`end == CURRENT ROW`）输出单边界，
  否则 `BETWEEN a AND b`；聚合窗口名大写、具名窗口函数名保留拼写；
  `COUNT(*)` 窗口/普通同构；`WINDOW` 定义在 HAVING 后、ORDER BY 前；
  `IS UNKNOWN` → `IS NULL`；`MOD(a,b)` → `a % b`。
- **仍显式拒绝/语法错误**：普通函数 `FILTER`；非白名单关键字函数
  （`IF(...)`/`DATE(...)`）；`GROUP_CONCAT` 聚合内 ORDER BY；缺 `OVER`、
  空 spec、帧缺 `AND`/终点、标准序 `FILTER … OVER`、单边界 `n FOLLOWING`；
  帧的 `?`/`INTERVAL` 边界（未词法化，先报 Syntax）；`WINDOW`/`ROWS`/
  `RANGE`/`GROUPS`/`RANK` 等保留字裸写列名报语法错误。
- **测试**：新增 `tests/my_window_roundtrip.rs` 7 例（canonical 40+ 形态、
  AST/偏移、DISTINCT/ALL/FILTER、关键字函数/MOD、IS truth、非 canonical
  不动点、负例）；更新 `my_group_agg_roundtrip`/`my_expr_roundtrip`/
  `my_case_cast_roundtrip`/`my_where_roundtrip`/`my_select_roundtrip` 的旧
  拒绝断言（DISTINCT/OVER/FILTER/COALESCE/LEFT/IS TRUE 已支持）。
- **语料**：`tests/corpus/my_compat.txt` 446 distinct（+30 net：新增 41、
  移出 10 条旧 gap、1 条去重），checked 417（+40），gaps 29（−10）。
- **统计**：`TODO(adapt)` 1,399（−53）；`yyerror(` 579（+46），
  `unsupported: ` 前缀 575；已直译 404（+63）、纯拒绝 168（−10+4）、
  防御 407（+65）；动作臂 1,985。生成物 60,555 行，sha256 `5db35028…`
  （两次同 hash）。全量 `cargo test -p dendro-parse` 通过。

### MySQL P2 第十四片：DDL 类型（列选项/CHECK/视图/CTAS/类型矩阵/CAST BINARY，2026-12-12）

- **语法/AST**：直译 `NumericType`（`IntegerType` 12 臂含 TINYINT/SMALLINT/
  MEDIUMINT/MIDDLEINT/INT1..INT8/INT/INTEGER/BIGINT）、`BooleanType`、
  `FixedPointType`（DECIMAL/NUMERIC/FIXED）、`FloatingPointType`（FLOAT/
  REAL/DOUBLE/DOUBLE PRECISION/FLOAT4/FLOAT8）、`StringType`（CHAR 长/短、
  VARCHAR、BINARY/VARBINARY、BLOB 族、TEXT 族）、`BlobType`、`TextType`、
  `DateAndTimeType`（DATE/DATETIME/TIMESTAMP/TIME）、`FieldOpt`/`FieldOpts`
  （UNSIGNED/SIGNED/ZEROFILL）。`ColumnOption: "AUTO_INCREMENT"` 与
  `ConstraintKeywordOpt "CHECK" ( Expression ) EnforcedOrNotOrNotNullOpt`
  直译（`EnforcedOrNot`/`EnforcedOrNotOpt`/`EnforcedOrNotOrNotNullOpt` 的
  0/1/2 编码）；`ConstraintElem: "CHECK" …` 表级约束；`AlterTableSpec:
  "ADD" Constraint`；`CreateTableSelectOpt` 4 臂与 `CreateTableStmt` 的
  `Select` 字段（CTAS）；`CreateViewStmt` 及 `OrReplace`/`ViewAlgorithm`/
  `ViewDefiner`/`ViewSQLSecurity`/`ViewFieldList`/`ColumnList`/
  `ViewCheckOption`/`CreateViewSelectOpt`；`CastType: "BINARY" OptFieldLen`。
  新增 AST：`FieldType.binary`、`FieldTypeTp::{Short,Int24,Float,Double,
  TinyBlob,MediumBlob,LongBlob}`、`ColumnOption.{constraint_name,enforced}`
  与 `ColumnOptionType::{AutoIncrement,Check}`、`IndexDef.{expr,enforced}`
  与 `IndexDefType::Check`、`AlterTableSpec.constraint` 与
  `AlterTableType::AddConstraint`、`Statement::CreateView` +
  `CreateViewStmt`、`ViewAlgorithm`/`ViewSecurity`/`ViewCheckOption`、
  `TypeOpt`、`Item::{TypeOpts,ResultSetNode,ViewAlgorithm,ViewSecurity,
  ViewCheckOption}`。
- **canonical**：别名归一（INTEGER→INT、BOOLEAN→BOOL、NUMERIC/FIXED→
  DECIMAL、REAL→DOUBLE、TINYINT(1)→BOOL、FLOAT(p)→FLOAT/DOUBLE）；整数保留
  显示宽度 `INT(11)`；`ZEROFILL` 补 `UNSIGNED`；`binary` 区分 CHAR/BINARY、
  TEXT/BLOB、TINYTEXT/TINYBLOB；CHECK 输出
  `[CONSTRAINT name] CHECK (expr) [NOT ENFORCED]`；CTAS 省略 `AS`、选项在
  SELECT 前；视图默认不输出 ALGORITHM/DEFINER/SQL SECURITY。
- **仍显式拒绝/语法错误**：ENUM/SET/JSON/BIT/YEAR/VECTOR、`CHAR BINARY`/
  `CHAR … CHARACTER SET`、`CAST … FLOAT/DOUBLE/REAL/JSON/YEAR`（具名）与
  `CAST … BIT`、`PARTITION BY`、`CREATE TABLE … LIKE`、CTAS 的
  IGNORE/REPLACE、视图 ALGORITHM/DEFINER/SQL SECURITY/CHECK OPTION
  （关键词语法化未纳入 → Syntax）。
- **测试**：新增 `tests/my_ddl_types_roundtrip.rs` 9 例（列选项/AUTO_INCREMENT/
  显示宽度、列/表 CHECK、ALTER ADD PK、视图、CTAS、类型矩阵、CAST BINARY、
  负例 span/production）；更新 `tests/my_ddl_roundtrip.rs` 与
  `tests/my_case_cast_roundtrip.rs` 的旧拒绝断言与 `FieldType` 字面量。
- **语料**：`tests/corpus/my_compat.txt` 486 distinct（+40），checked 450
  （+33），gaps 36（−7 旧 gap、+14 新增负例）。
- **统计**：`TODO(adapt)` 1,331（−68：54 转直译、14 转显式拒绝）；
  `yyerror(` 619（+40）；已直译 458（+54）、纯拒绝 182（+14）、
  防御 447（+40）；动作臂 1,988（+3：CreateViewSelectOpt 3 条显式直通）。
  生成物 61,247 行，sha256 `2fed2ee6…`（两次同 hash；LALR 表与上片逐值
  相同——本片未新增产生式，只改动作）。全量 `cargo test -p dendro-parse` 通过。

### MySQL P2 第十五片：DML/查询杂项（多表 DML/INSERT SET/DUAL/十六进制/行构造器/TABLE/GROUP_CONCAT，2026-12-13）

- **语法/AST**：多表 `DELETE` 两形态直译——`DeleteWithoutUsingStmt` 的
  `TableAliasRefList "FROM" TableRefs` 臂（`before_from: true`）与
  `DeleteWithUsingStmt`（`before_from: false`），连同 `DeleteFromStmt:
  WithClause DeleteWithUsingStmt`（`WITH … DELETE … USING`）；
  `DeleteStmt` 补上游字段 `tables: Option<DeleteTableList>`、
  `priority: Priority`（`mysql.PriorityEnum` 镜像，仅 `DELETE` 消费）、
  `quick`、`ignore_err`；多表 `UpdateStmtNoWith` 臂（`TableRefs` 路径）与
  单表 `TableRef` 臂并入 `Item::Join` 直译；`InsertValues: "SET"
  ColumnSetValueList` 两臂直译（`InsertStmt.setlist = true`，`Columns`
  左值清单 + `Lists` 单行，与上游同形）；`Literal: hexadecimal` 直译
  （`Value::Hex`，词法器规范化大写数字串；`UNDERSCORE_CHARSET` 前缀仍拒绝）；
  行构造器两臂（`'(' … ',' … ')'` / `ROW(…)`）直译为 `Expr::RowExpr`；
  `GROUP_CONCAT` 直译（聚合内 `ORDER BY` 入 `AggregateFuncExpr.order`，
  `SEPARATOR` 值作为末位实参、缺省合成 `','`；OVER 形态显式拒绝）；
  `Priority` 三臂 + `PriorityOpt`、`QuickOptional`、`TableNameOptWild`/
  `TableAliasRefList`（`Item::TableNames`）、`OptGConcatSeparator` 两臂、
  `SelectStmtFromDualTable` 与外层 `SelectStmt` DUAL 臂（DUAL 不进 AST）、
  `SelectStmt: "TABLE" …` 直译（`SelectStmtKind::Table` + 通配字段 + 单表
  `From`）。新增 AST：`DeleteTableList`、`Priority`、`RowExpr`、
  `Value::Hex`、`AggregateFuncExpr.order`、`Item::{BinaryLiteral,
  Priority, TableNames}`；词法器新增 `hexLit`（`0x…`/`X'…'`，偶数位校验）
  与 `SEPARATOR` 保留字。
- **canonical**：`DELETE` 修饰按 `priority → QUICK → IGNORE` 顺序；多表按
  `before_from` 重建 `DELETE … t1, t2 FROM …` / `DELETE … FROM t1, t2
  USING …`；`t.*` 左值省略 `.*`；`INSERT … SET` 逐对 `col = expr`；
  hex 统一 `0x<大写数字串>`（空值 `X''`）；`ROW(a,b)` 统一 `(a, b)`；
  `FROM DUAL` 省略；`GROUP_CONCAT` 缺省分隔符省略 `SEPARATOR`（合成
  `ValueExpr` 的 offset 恒 0，AST 仍同构）；`TABLE` 保留 `TABLE` 关键字
  重建（改写 `SELECT *` 会改变 `Kind`）。
- **仍显式拒绝/语法错误**：INSERT/UPDATE/REPLACE 优先级（只有 DELETE
  消费 `Priority`）、`GROUP_CONCAT(… ORDER BY …) OVER (…)`（上游丢聚合内
  ORDER BY）、`0b…` 位字面量、`_charset` 引导的 hex/bit、table optimizer
  hint、`VALUES (DEFAULT)`；`X'1'` 奇数位 → Syntax；多表 DELETE 无
  ORDER BY/LIMIT、多表 UPDATE 逗号形态无 ORDER BY/LIMIT、`ROW(1)` 单项、
  `TABLE t1, t2` → Syntax。
- **测试**：新增 `tests/my_dml_misc_roundtrip.rs` 11 例（多表 DELETE 两
  形态与修饰、多表 UPDATE、INSERT SET、DUAL、hex、行构造器、`TABLE t`
  与集合操作数、GROUP_CONCAT、负例 production/Syntax）；更新
  `tests/my_dml_roundtrip.rs`/`my_join_using_upsert.rs`/`my_setop_roundtrip.rs`/
  `my_select_roundtrip.rs`/`my_group_agg_roundtrip.rs`/`my_window_roundtrip.rs`/
  `my_where_roundtrip.rs`/`my_lexer.rs` 的旧拒绝断言（行构造器/DUAL/hex/
  TABLE/GROUP_CONCAT/多表 DML 已转直译）。
- **语料**：`tests/corpus/my_compat.txt` 505 distinct（+19），checked 479
  （+29），gaps 36 → 26（−10 旧 gap；无新增负例 gap——新拒绝形态在 golden
  负例覆盖）。
- **统计**：`TODO(adapt)` 1,325（−6：`OptGConcatSeparator` 2 +
  `TableNameOptWild` 2 + `TableAliasRefList` 2 转直译）；`yyerror(` 648
  （+29）；已直译 483（+25 = 19 条原纯拒绝臂 + 6 个原桩）、纯拒绝 163
  （−19）、防御 482（+29）；动作臂 1,988（不变——未新增产生式，只改动作）。
  生成物 61,835 行，sha256 `88dbc104…`（两次同 hash）。全量
  `cargo test -p dendro-parse` 通过。

### MySQL P2 第十六片：算术补全 + CAST 剩余目标（位运算/DIV/`||`/INTERVAL/CAST YEAR·JSON·DOUBLE·FLOAT·REAL，2026-12-13）

- **语法/AST**：`BitExpr` 的位运算/移位 4 臂（`| & << >>`）、`DIV`/`MOD`
  二元关键字 2 臂、`^` 1 臂与 `INTERVAL` 日期算术 3 臂
  （`expr +|- INTERVAL n unit` 与反序 `INTERVAL n unit + expr`，均折成
  `FuncCallExpr{DATE_ADD|DATE_SUB}` 三实参）自纯拒绝转直译；
  `TimeUnit`/`TimestampUnit` 28 个原桩臂直译为 `Item::TimeUnit`
  （`SQL_TSI_*` 折叠为基础单位）；`CastType` 的 `YEAR`/`JSON`/`DOUBLE`/
  `FLOAT`/`REAL` 5 臂自纯拒绝转直译，并按任务口径新增 adapt 增补臂
  `CastType: "DOUBLE" "PRECISION"`（与 `DOUBLE` 同型；动作臂总数 1,988 →
  1,989）。新增 AST：`Op::{Or, And, Xor, LeftShift, RightShift, IntDiv}`、
  `TimeUnit`/`TimeUnitExpr`/`Expr::TimeUnitExpr`、`Item::TimeUnit`、
  `FieldTypeTp::{Year, Json}`；`default_flen_decimal_for_cast` 补
  `Double (22,-1)`/`Float (12,-1)`/`Json (4194304, 0)`（`Year` 不在上游
  默认表，保持 (-1,-1)）。词法器新增 `| & ^`（ASCII）与 `<<`/`>>`
  （具名 `lsh`/`rsh`，最长匹配）、`||`（默认 sql_mode 恒产出
  `pipesAsOr`——逻辑或，`pipes` 永不产出）、`&&`（`andand`）、
  `DIV`/`INTERVAL`（保留字）、时间单位族（简单单位 + `SQL_TSI_*` 17 词
  非保留、复合单位 11 词保留）与日期函数专有名 `DATE_ADD`/`DATE_SUB`/
  `ADDDATE`/`SUBDATE`（`DATE_ADD(`/`DATE_SUB(` 紧跟 `(` 时为
  `builtinDateAdd`/`builtinDateSub`）；unparse 的 `KEYWORDS` 反引号集合
  同步新增 `DIV`/`INTERVAL`/复合单位。
- **canonical**：位运算/移位/`DIV` 按语法层级重建（unparse 新增 `|` < `&`
  < 移位 < `^` 与 `* / % DIV` 同级）；`a MOD b` 统一 `%`；`a || b`/`a && b`
  规范化为 `OR`/`AND`（与 `OR`/`AND` 同 AST）；`DATE_ADD`/`DATE_SUB` 重建
  `<date> ± INTERVAL <amount> <UNIT>`——数量是语法里的完整 `Expression`，
  平铺渲染不加括号（补括号会被 `INTERVAL(…)` 关键字函数路径截走、不可再
  解析）；`REAL`/`FLOAT(30)`/`DOUBLE PRECISION` → `DOUBLE`，
  `FLOAT(10)` → `FLOAT`（输入精度不进 AST，上游同款）；`SQL_TSI_YEAR` →
  `YEAR`。
- **仍显式拒绝/语法错误**：`CAST(x AS VECTOR(n))`（TiDB 专有
  `TypeTiDBVectorFloat32` 形状不可表示，任务口径保留拒绝）；
  `DATE_ADD(a, INTERVAL …)`/`ADDDATE(a, …)`/`SUBDATE`/`DATE_SUB(…)` 函数
  形态 → `function call (non-keyword)`（上游会补 TimeUnit 第三实参，
  不静默当普通函数）；`d + INTERVAL (expr) UNIT` 括号化数量 →
  `function call (keyword)`（`INTERVAL` 在 `FunctionNameConflict` 名单，
  移进胜出，TiDB 同形）；`CAST(a AS FLOAT(54))` →
  `Syntax{Too-big precision 54 specified for 'CAST'. Maximum is 53.}`
  （镜像上游 `ErrTooBigPrecision`，span = FloatOpt）；`INTERVAL` 与复合
  时间单位裸写作列名 → Syntax（反引号可用）。
- **测试**：新增 `tests/my_arith_cast_roundtrip.rs` 13 例（位运算/优先级
  链/语句位置、`DIV`/`MOD`、`||`/`&&`、`INTERVAL` 正反序与数量表达式、
  CAST 五目标 + 默认值表、负例 span、手写 AST 渲染）；更新
  `tests/my_case_cast_roundtrip.rs` 与 `tests/my_ddl_types_roundtrip.rs`
  的旧 CAST 拒绝断言（`VECTOR` 仍拒绝）。
- **语料**：`tests/corpus/my_compat.txt` 505 → 548 distinct（+43），
  checked 479 → 520（+41），gaps 26 → 28（−3 旧 CAST gap + 5 新负例
  gap）。
- **统计**：`TODO(adapt)` 1,325 → 1,297（−28：`TimeUnit`/
  `TimestampUnit` 28 桩转直译）；`yyerror(` 648 → 638（−15 拒绝臂 +5
  新防御校验，其中 1 处为 Syntax 消息）；已直译 483 → 527（+44 = 10
  BitExpr + 28 TimeUnit + 5 CastType + 1 新增 adapt 臂）、纯拒绝 163 →
  148（−15）、防御 482 → 487（+5）；动作臂 1,988 → 1,989（+1 新产生式）。
  生成物 61,835 → 62,156 行，sha256 `fcb7933e…`（两次同 hash）。全量
  `cargo test -p dendro-parse`（16G 门禁）通过。


### MySQL P2 第十七片：聚合/窗口剩余 + JOIN 剩余（位聚合/方差族/帧 INTERVAL 边界/无别名派生表，2026-12-13）

- **语法/AST**：`SumExpr` 的 10 个原桩直译——位聚合
  `BIT_AND/BIT_OR/BIT_XOR` 各 2 臂（普通 + `"ALL"`，位聚合没有 `DISTINCT`
  修饰备选）与方差族 `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP` 各 1 臂
  （`BuggyDefaultFalseDistinctOpt`，支持 `DISTINCT`；`STDDEV_POP`/`VAR_POP`
  上游动作显式写 `ast.AggFuncStddevPop`/`AggFuncVarPop`，本片按 TiDB
  `ast.AggFunc*` 常量写 canonical 小写名）；全部带 `OptWindowingClause`
  双分支（无 `OVER` → `AggregateFuncExpr`，有 → `WindowFuncExpr`）。
  窗口帧 `WindowFrameStart`（1751）/`WindowFrameBound`（1758）的
  `"INTERVAL" Expression TimeUnit PRECEDING/FOLLOWING` 2 纯拒绝臂转直译：
  `FrameBound.unit` 自 `Option<String>` 改为 `Option<TimeUnit>`（`TimeUnit`
  规则 = `TimestampUnit`（简单单位 + `YEAR` + `SQL_TSI_*`）+ 11 复合单位，
  与日期算术同一非终结符）。`TableFactor: SubSelect TableAsNameOpt`（1794）
  移除无别名拒绝——上游 `TableAsNameOpt` 可选（空 `AsName` 进 AST，
  语义层才补名），canonical 保持无别名形态。词法器新增 7 个上下文聚合
  token（`BIT_AND`/`BIT_OR`/`BIT_XOR`/`STDDEV_POP`/`STDDEV_SAMP`/`VAR_POP`/
  `VAR_SAMP` 仅在紧跟 `(` 时产出 `builtin*`，非 `(` 位置仍是标识符——上游
  TiDBKeyword/UnReservedKeyword 双 token 同款）；unparse `KEYWORDS` 反引号
  集合同步。
- **上游边界核对（保持精确拒绝）**：`LATERAL`——parser.y **全文**（含
  hint 语法）grep 零命中，上游对 `LATERAL (SELECT …) d` 直接语法错误，
  拒绝臂保留为该边界的精确描述；表函数——无 `TableFunc`/`JSON_TABLE`
  产生式，`FROM f()`/`FROM f(a)` 拒绝保留；普通函数
  `FILTER (WHERE …)`——上游无 FILTER 产生式（`FunctionCallGeneric FILTER`
  不存在；聚合 FILTER 是 adapt 扩展），拒绝保留；`STDDEV(a)`/`VARIANCE(a)`
  ——上游 `SumExpr` 族没有这两个臂（`variance`/`stddev` token 除声明外
  零使用），parse 级为普通函数调用，本片保持普通函数路径不私自扩成聚合。
- **canonical**：聚合名大写（`BIT_AND(a)`、`STDDEV_POP(DISTINCT a)`，窗口
  渲染同表，再解析仍得小写 `f`）；帧 `INTERVAL` 边界平铺输出
  `INTERVAL <amount> <UNIT> PRECEDING/FOLLOWING`（数量是完整 `Expression`
  不加括号，`SQL_TSI_YEAR` → `YEAR`）；无别名派生表省略 `AS`（再解析
  同构）；裸 `bit_and`/`stddev_pop` 列名 canonical 反引号化（上下文
  关键字，同 `COUNT` 约定）。
- **仍显式拒绝/语法错误**：`BIT_AND(DISTINCT …)`（位聚合无 DISTINCT
  备选，Syntax span = `DISTINCT`）；`STDDEV_POP(a, b)`（单实参产生式，
  span = `,`）；单边界 `ROWS n FOLLOWING`（`WindowFrameStart` 无
  FOLLOWING 备选——`WindowFrameExtent` 只有 `WindowFrameStart` 与
  `WindowFrameBetween`，上游同形，Syntax span = `FOLLOWING`）；`BETWEEN`
  缺 `AND`（Syntax）；帧 `?`（未词法化，`unexpected character "?"`）；
  `ROWS INTERVAL DAY PRECEDING`（数量缺失，`DAY` 被当列名 Expression，
  span = `PRECEDING`）；`JSON_*AGG`/`APPROX_*` 保持原桩（本片范围外）。
- **测试**：新增 `tests/my_agg_join_rest_roundtrip.rs` 10 个测试函数
  （聚合正例/AST 形状/裸标识符、帧 INTERVAL 正例与形状、无别名派生表
  四形态、LATERAL/表函数/FILTER/GROUP_CONCAT-OVER 拒绝 span、帧与
  实参语法边界 span）；更新 `tests/my_compose_roundtrip.rs` 的派生表
  拒绝断言为直译断言（`derived_table_requires_alias` →
  `derived_table_alias_opt_is_upstream_faithful`）。
- **语料**：`tests/corpus/my_compat.txt` 548 → 579 distinct（+31），
  checked 520 → 544（+24），gaps 28 → 35（−2 旧无别名派生表 gap +
  9 新负例 gap）。
- **统计**：`TODO(adapt)` 1,297 → 1,287（−10：位聚合 6 + 方差族 4）；
  `yyerror(` 638 → 651（+13：新增 16 处防御校验 − 移除 derived-table-alias
  1 处 − 帧 INTERVAL 2 处纯拒绝转防御）；已直译 527 → 539（+12）、纯拒绝
  148 → 146（−2）、防御 487 → 502（+15）；动作臂 1,989 不变（无新产生式）。
  生成物 62,156 → 62,519 行，sha256 `e63925aa…`（两次同 hash）。全量
  `cargo test -p dendro-parse`（16G 门禁）通过。

### MySQL P2 第十八片：DDL 剩余 + 变量/参数（2026-12-13）

- **DML 剩余转正**（20 个既有纯拒绝臂 → 直译）：`INSERT/REPLACE
  LOW_PRIORITY/HIGH_PRIORITY/DELAYED`（`InsertStmt.priority`）、
  `UPDATE <priority>`（`UpdateStmt.priority`）、DML 目标表
  `INSERT/REPLACE … tbl PARTITION (p0, …)`（`InsertStmt.partition_names`，
  上游动作同位）与 SELECT/DELETE/UPDATE 源 `… FROM t PARTITION (…)`
  （`TableName.partition_names`，上游 `TableFactor`/`DELETE` 动作写
  `tn.PartitionNames`）、`VALUES (DEFAULT)` / `INSERT … SET col = DEFAULT`
  （`Expr::DefaultExpr{name:None}`，上游 `ast.DefaultExpr{}`）。
- **DDL 剩余**：`ALTER TABLE` 可表达子集全家族——`ADD/MODIFY/CHANGE
  [COLUMN]`（含 `FIRST`/`AFTER col`，`ColumnPosition` 新节点；ADD 的位置
  拒绝一并转正）、`DROP [COLUMN|PRIMARY KEY|INDEX|KEY|FOREIGN KEY|
  CHECK|CONSTRAINT]`、`RENAME [COLUMN a TO b|TO|=|AS tbl|INDEX|KEY a TO b]`
  （`AlterTableSpec` 新字段 `new_column_name`/`name`/`new_table`/`position`，
  新枚举值 ModifyColumn/ChangeColumn/AlterColumn/RenameColumn/RenameTable/
  RenameIndex/DropIndex/DropPrimaryKey/DropForeignKey/DropCheck）、
  `ALTER [COLUMN] col SET DEFAULT <literal|(expr)>|DROP DEFAULT`（单列
  `ColumnDef` 承载，括号形态按惯例显式 `ParenthesesExpr`）、
  `CREATE TABLE [IF NOT EXISTS] tbl (LIKE src)`（`CreateTableStmt.refer_table`，
  括号形态归一无括号）、`CREATE [UNIQUE] INDEX … USING BTREE|HASH`
  （`CreateIndexStmt.index_type` = `model.IndexType` 镜像；`IndexTypeOpt`
  与 `IndexOption` 两入口上游同写字段，canonical 恒输出 `ON` 前位置）、
  `DROP INDEX [IF EXISTS] i ON tbl`（新语句族 `Statement::DropIndex`）、
  视图修饰 `ALGORITHM = UNDEFINED|MERGE|TEMPTABLE` / `SQL SECURITY
  DEFINER|INVOKER`（`CreateViewStmt` 字段早已可表达；`DEFINER` 判断成本后
  保持显式拒绝并文档化）。
- **变量/参数**：`@var`（`VariableExpr`，名字保留原文仅去 `@`——上游不做
  Lower）、`@@[global.|session.|local.]var`（名字 `strings.ToLower` + 前缀
  剥离，`@@local.` 与 `@@session.` 同一节点）、`?` 占位符
  （`ParamMarkerExpr`，上游 `NewParamMarkerExpr(offset)` 的 `Offset` 即
  token 偏移；帧 `? PRECEDING/FOLLOWING`（第十七片两拒绝臂转正）、
  `LIMIT ?`/`LIMIT ?, ?`、`LEAD/LAG(a, ?)` 同模式直译）、`SET @a = 1`/
  `SET @@x = 1`/`SET [GLOBAL|SESSION|LOCAL] name = expr` 语句子集（新语句
  族 `Statement::Set(SetStmt{variables})` + `VariableAssignment`，作用域
  不进 AST——canonical 归一 `GLOBAL name = …` / 裸 `name = …`；`SetExpr`
  的 `ON`/`BINARY` 直译为字符串 `ValueExpr`）。
- **词法器**：新增 `?`（`paramMarker`）、`@name`/`@@a.b`（`singleAt`/
  `doubleAtIdentifier` 整词 token，`@@` 含点链）、`:=`（`assignmentEq`；
  裸 `:` 语法错误）、`ALGORITHM/MERGE/TEMPTABLE/UNDEFINED/DEFINER/INVOKER/
  SECURITY/SQL/GLOBAL/LOCAL/SESSION/MODIFY/CHANGE/RENAME/TEMPORARY/NAMES/
  TO/AFTER`（多为非保留字，经 `UnReservedKeyword` 仍可裸写作标识符）；
  unparse `KEYWORDS` 反引号集合同步扩充。**`/*+ … */` optimizer hint 自本片
  起词法层显式 Unsupported**（此前按普通注释静默跳过——无 hint 词法通道/
  AST 节点，静默吞掉丢语义；`/*! … */` 仍按普通注释跳过的既有偏差不变）。
- **保持精确拒绝**：`SET NAMES/CHARACTER SET`（上游 `ast.SetNames`/
  `ast.SetCharset` 特殊名不进本片 AST；词法化 `NAMES` 后拒绝臂可达）、
  `SET PASSWORD/TRANSACTION/RESOURCE GROUP/CONFIG/SESSION_STATES`（9 臂自
  桩转拒绝）、`CREATE DEFINER = … VIEW`、引号变量名 `@'…'`（上游词法支持
  ——`DEFINER` user@host 场景；本片不镜像 quoting 语义）、
  `@a := b` 表达式赋值、`DEFAULT(col)`、`USING RTREE`/`HYPO` 索引类型、
  `DROP HYPO INDEX`、`ALTER TABLE ADD (cols)`/表选项/分区管理（不变）。
- **canonical 归一**（同一上游节点多拼写取一）：`RENAME AS/= → RENAME TO`、
  `RENAME KEY → RENAME INDEX`、`DROP KEY → DROP INDEX`、
  `DROP CONSTRAINT → DROP CHECK`、`MODIFY/CHANGE` 恒带 `COLUMN`、
  `(LIKE t) → LIKE t`、`IndexOption` 位置 `USING` → `ON` 前、
  `SET @@global.x → SET GLOBAL x`、`@@local.x → @@session.x`、
  `SET @a := v → SET @a = v`、`SET SESSION/LOCAL x → SET x`、
  `SET @@x = ON → SET x = 'ON'`。
- **测试**：新增 `tests/my_dml_ddl_rest_roundtrip.rs` 22 个测试函数
  （优先级/PARTITION/DEFAULT/ALTER 全族/CREATE LIKE/USING/DROP INDEX/
  视图修饰/变量/?/SET 语句的 canonical 与 AST 形状断言 + 拒绝与语法边界
  span 断言 + 多语句混合）；更新 `my_dml_roundtrip`/`my_dml_misc_roundtrip`/
  `my_ddl_roundtrip`/`my_ddl_types_roundtrip`/`my_agg_join_rest_roundtrip`
  的旧拒绝断言（转正形态移入正例或改仍拒绝形态）、
  `dialect_diag_consistency`/`error_sqlstate` 的 PARTITION 样例改用 hint
  样例。
- **语料**：`tests/corpus/my_compat.txt` 579 → 639 distinct（+60），
  checked 544 → 606（+62），gaps 35 → 33（`CREATE ALGORITHM = MERGE VIEW`
  与帧 `?` 两条转 checked）。
- **统计**：`TODO(adapt)` 1,287 → 1,238（−49：直译 31 + 转显式拒绝 18）；
  `yyerror(` 651 → 682（+31：新纯拒绝臂 18 + 新直译臂内载荷防御 + 原
  reject 消费位改防御 match）；已直译 539 → 590（+51）、纯拒绝 146 → 144
  （−20 转直译 + 18 桩转拒绝）；动作臂 1,989 不变（无新产生式）。
  生成物 62,519 → 63,357 行，sha256 `7304ecc8…`（`scripts/regen.sh
  --check my` 字节一致）。全量 `bash -c 'ulimit -v 16777216;
  CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-fail-fast'` 通过。

### MySQL P2 第三十七片（2026-12-15）：MySQL 26.10 oracle 对齐基建 + hard 24 转拒

- **oracle 对齐基建**（镜像 PG 35.5 机制；本仓只管 SQL 解析，wire 归
  dendro-gate）：真实 **MySQL 26.10.0** server（docker `mysql:latest`）作为
  oracle。`scripts/mysql-oracle.sh` 对 `tests/corpus/my_compat.txt` 667 条
  逐条 `BEGIN; sql; ROLLBACK;` 分类并生成 committed 快照
  `tests/corpus/my_oracle.json`（ok 154 · exec-error 475 · syntax-error 35
  · prepare-valid 3；syntax-error = 错误码 1064/1065/1149，`?` 语句回退
  SQL 级 `PREPARE … FROM` 复核，其余 ERROR 码为执行层）。
  `scripts/mysql-probe.sh "SQL…"` 为同口径批量探针（本片逐族定界）。
  `tests/my_oracle_align.rs`：本仓接受 + MySQL syntax-error = 硬错位失败；
  双拒绝通过（MySQL 通用 1064 计 generic 豁免，非通用消息须被本仓 message
  包含）；MySQL 语法有效 + 本仓拒绝 = 缺口统计。终态：
  **total=667 · 双接受=607 · 双拒绝=35（generic=35 / exact=0 / mismatch=0）·
  prepare-valid=3（接受 3 / 缺口 0）· 本仓缺口=22 · 硬错位=0**（缺口 22 =
  片前 20 + FULL JOIN 2 条裸表别名形态）。
- **hard 24 转拒**（全为 MySQL 1064；动作/语法拒绝均带精确 span，绝无静默）：
  - **CAST/CONVERT 目标**（6）：探针确认 MySQL 接受 `BINARY[(n)]`、
    `CHAR[(n)] [BINARY|CHARACTER SET]`、`NCHAR[(n)]`/`NATIONAL CHAR[(ACTER)]`、
    `DECIMAL[(p[,s])]`、`SIGNED/UNSIGNED [INTEGER]`、`DATE`、`TIME/DATETIME[(fsp)]`、
    `DOUBLE [PRECISION]`、`FLOAT[(p)]`（p≥54 为执行层 1426）、`REAL`、`JSON`、
    `YEAR`；拒绝 `VARCHAR`/`TEXT`/`TIMESTAMP` 及 `FLOAT(p,s)`（1064）。
    `CastType` 三目标改 Syntax 拒绝（CAST/CONVERT 同路）；`FLOAT` 只接
    单精度参数 `OptFieldLen`；新增 `NChar OptFieldLen` 直译（词法器补
    `NCHAR`/`NATIONAL` 非保留 token；裸写列名仍可），`CHAR BINARY` 接受
    BinaryFlag（canonical 归一 `BINARY[(n)]`；`CHAR CHARACTER SET` 仍
    Unsupported 既有缺口）；`VECTOR` 保持拒绝。
  - **GROUP BY 方向**（2）：`GROUP BY a ASC/DESC` 拒绝（新 `GroupByList`/
    `GroupByItem`，方向臂 Syntax span = ASC/DESC）；`WITH ROLLUP` 保持。
  - **FULL JOIN**（1）：MySQL 无 FULL [OUTER] JOIN（`t1 FULL JOIN` 仅因
    `FULL` 为裸表别名偶然可解析，真表探针证实 `Unknown column 't1.a'`）；
    `JoinTable` 的 fullJoin ON/USING 两臂改 Syntax 拒绝（span = FULL token）；
    `FULL` 别名/表名、`MATCH FULL`、`FULLTEXT` 不受影响。
  - **集合运算非尾 ORDER/LIMIT**（1）：`SetOprClause` 对 SelectStmt 的
    `order_by`/`limit` 非空报 Syntax；尾操作数上提、括号操作数
    `(SELECT 1 ORDER BY 1) UNION SELECT 2` 与 `UNION (SELECT 2 ORDER BY 1)`
    保持接受（与 MySQL 探针一致）。
  - **IF [NOT] EXISTS**（6）：12 处动作校验拒绝（ALTER ADD/DROP/MODIFY/
    CHANGE COLUMN、ALTER DROP INDEX/KEY、CREATE INDEX、索引/外键定义
    IF NOT EXISTS、ADD/DROP PARTITION、DROP INDEX 语句；span = 完整
    IF [NOT] EXISTS 短语）；CREATE TABLE IF NOT EXISTS、CREATE TABLE … LIKE
    IF NOT EXISTS、DROP TABLE IF EXISTS、DROP VIEW IF EXISTS 保持接受
    （MySQL 接受，探针复核）。
  - **FILTER (WHERE …)**（3）：MySQL 全形态 1064；`SumExpr` 聚合/窗口
    FILTER 由 adapt 直译改 Syntax 拒绝（span = FILTER token），普通函数
    FILTER 既有 Unsupported 拒绝保持；裸 `filter` 列名/别名仍接受。
  - **DML 优先级**（4）：探针矩阵——DELETE 接受 LOW_PRIORITY/QUICK/IGNORE
    （含组合/多表），拒 HIGH_PRIORITY/DELAYED；UPDATE 接受 LOW_PRIORITY
    +IGNORE，拒 HIGH_PRIORITY/DELAYED；REPLACE 接受 LOW_PRIORITY/DELAYED，
    拒 HIGH_PRIORITY/IGNORE；INSERT 接受 LOW_PRIORITY/DELAYED/
    HIGH_PRIORITY（+IGNORE）。动作校验拒 DELETE/UPDATE 的 High/Delayed
    与 REPLACE High；INSERT 保持全接受。
  - **聚合 DISTINCT**（1）：方差族 `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP`
    的 `DISTINCT`（含 `OVER` 窗口形态）在动作内 Syntax 拒绝（span =
    DISTINCT 选项）；`ALL`/无修饰保持接受；SUM/AVG/COUNT/MIN/MAX/
    GROUP_CONCAT DISTINCT 保持接受，BIT_* DISTINCT 既有语法拒绝，与 MySQL
    26.10 一致（STDDEV/VARIANCE ALL 的既有 Syntax 缺口未扩面）。
- **测试/语料**：更新 11 个既有 MySQL golden 的接受断言为 Syntax 拒绝
  （精确 span）或仍接受正例；`tests/my_oracle_align.rs` 新增 1 套；
  `my_corpus` 667 distinct，checked 636 → **610**，gaps 31 → **57**
  （`UPDATE_GAPS=1`；= 24 hard 行 + 2 条 `t1 FULL JOIN t2` 正例）。
- **统计**：`parser_gen.rs` 141,991 行，sha256 `4b97c182…`（`scripts/regen.sh
  --check my` 字节一致）；`TODO(adapt)` 1,083 不变；adapted grammar
  `yyerror(` 759 → 784；动作臂 1,992 → 1,997（新 GroupByList/GroupByItem
  4 臂 + NChar 1 臂）；纯拒绝臂 144 → 151；全量门禁
  `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` **83 套件全绿**。

### MySQL P2 第三十八片（2026-12-15）：剩余 oracle 缺口（gap=22）逐族转正

片 38 把 `tests/my_oracle_align.rs` 剩余 **22 条**「MySQL 26.10 语法接受
（ok/exec-error/prepare-valid）但本仓拒绝」的缺口全部转正为解析接受；
对齐终态 **total=667 · 双接受=629 · 双拒绝=35（generic=35 / exact=0 /
mismatch=0）· prepare-valid=3（本仓接受 3 / 缺口 0）· 本仓缺口=0 ·
硬错位=0**。MySQL 行为边界经 `scripts/mysql-probe.sh`（mysql:latest =
26.10.0）逐族探针确认；只读参考 MySQL 官方 `sql/sql_yacc.yy` 行为，不复制
GPLv2 产生式，语法保持 TiDB v8.5 派生。

- **FULL JOIN 别名语义（2）**：MySQL 26.10 无 FULL [OUTER] JOIN；`t1 FULL
  JOIN t2 [ON …|USING (…)]` 接受是 `FULL` 裸表别名（等价 `t1 AS full JOIN
  t2`），`FULL OUTER` 与 ON 条件后的 `FULL JOIN` 仍 1064。移除片 37 的
  `fullJoin` 上下文 token/2 条拒绝规则/词法特判，`FULL` 回到普通非保留字
  经 `TableAsName` 路径解析（AST `CrossJoin` + alias `FULL`，非
  `JoinType::FullJoin`）；canonical 按别名语义输出 ``AS `FULL` ``。
- **函数/表达式族（4）**：`SELECT db.f(1)` 模式限定函数（`FuncCallExpr.
  schema` + `is_keyword_function_name` 近似 `isInTokenMap`）；`SELECT
  foo(VARIADIC a)` 解析为 MySQL `udf_expr: expr select_alias`（`VARIADIC`
  是列表达式、`a` 是裸别名；新增 `Expr::UdfExpr` 与 `UdfExprListOpt`，
  仅普通函数生效，`db.f(a b)`/聚合仍拒）；`SELECT t.* FROM t` 限定通配符
  （`WildCardField`）；`SELECT a COLLATE utf8_bin`（`SetCollationExpr`，
  右侧字符串归一 bare）。
- **表/语句族（5）**：`VALUES ROW(1)` 独立语句（`SelectStmt.lists:
  Vec<RowExpr>`、`Kind=Values`、可作 `UNION` 操作数与 `ORDER BY/LIMIT`）；
  `SELECT * FROM (t1)` 括号表引用（`Join.explicit_parens`；`(t1) AS a`
  按 MySQL 1064 拒绝）；`LATERAL (SELECT 1) d` 与 `JOIN LATERAL … ON TRUE`
  （`TableSource.lateral`；canonical 输出 `LATERAL (query) d` 省略 AS；
  `LATERAL (t1)` 拒绝）；`GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c)`
  （`WindowFuncExpr.order` 保存聚合内 ORDER BY，共享 `group_concat_core_sql`）。
- **DDL/日期函数（11）**：`CREATE TABLE` 类型族 ENUM/SET/JSON/BIT/YEAR/
  VECTOR/LONG VARCHAR（`FieldType.elems`/`long_varchar`、`FieldTypeTp`
  新 Enum/Set/Bit/Vector；`LONG` 词法保留字；`LONG`/`LONG VARBINARY` 归一
  MEDIUMTEXT/MEDIUMBLOB；`CAST(a AS VECTOR(3))` 保持显式拒绝、
  `CAST(a AS JSON)` 保持既有）；`CREATE VIEW … WITH [CASCADED|LOCAL|CHECK
  OPTION`（词法器补 CASCADED/OPTION token，省略 CASCADED 归一 Cascaded）；
  `DATE_ADD(a, INTERVAL 1 DAY)`/`ADDDATE(a, 1)`/`d + INTERVAL (1 + 2) HOUR`
  （`FunctionCallNonKeyword` 日期函数 3 臂直译、`FuncCallExpr.interval_op`
  区分运算符/函数 canonical；`INTERVAL` 移出 `FunctionNameConflict`，单参
  `INTERVAL(…)` 不再抢占括号化数量；多参 `INTERVAL(N,…)` 函数仍 Syntax
  已知缺口）。
- **验收**：新增 `tests/my_oracle_gaps38_roundtrip.rs`（11 用例：22 条原句
  parse+canonical 稳定、各族 AST 形状/字节位置/往返、关键负例与保留拒绝）；
  更新 12 个既有 MySQL golden 旧拒绝断言；`my_corpus` 667 distinct，
  checked 610 → **630**，gaps 57 → **37**（22 条全部解析接受；20 条
  canonical 进 checked，2 条 FULL JOIN 原句按别名 canonical 进入
  `not-canonical` gap；`tests/corpus/my_oracle.json` 667 条未改）。
  `scripts/regen.sh --check my` 字节一致（含连续两次同 hash）；生成物
  **142,742 行**，sha256
  `12a10036098633352e165df921a65726d5c7af076cd0f538c86cfee291202103`；
  `TODO(adapt)` 1,083 → **1,071**，`yyerror(` 784 → **800**，`yyaction_*`
  动作子函数 1,997 → **2,002**（新 4 条规则/7 动作臂、删 2 条 fullJoin 规则）。
  全量门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p
  dendro-parse --no-fail-fast'` **85 套件 + doc-tests（86 测试目标）全绿：
  885 通过 / 0 失败 / 17 ignored**。账本 `docs/ACTION-TRANSLATION-MYSQL.md`
  §3.20 + §4.38 + §5/§6.1/§7/§8/§9 同步。

### MySQL P2 第三十九片（2026-12-16）：regress 诊断/元语句族（EXPLAIN / DESCRIBE|DESC / SHOW）转正

片 39 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中语句首词为 `EXPLAIN`（234）、`DESCRIBE`（12）、`DESC`（6）、
`SHOW`（167）的 **419 条**诊断/描述类语句全部从本仓拒绝转为解析接受；并
顺手修复两处直接来自 EXPLAIN regress 行的 SELECT 小项（`SELECT
STRAIGHT_JOIN` 选项、`MATCH … AGAINST` 全文谓词），合计消除 **433** 条
regress 缺口（419 诊断 + 14 同族小项）。对齐终态：

- `my_regress_align`：total=4,557 / 双接受 3,631 → **4,064** / 双拒绝 36
  （generic=36 exact=0 mismatch=0）/ prepare-valid=0 / 本仓缺口 **890 → 457**
  （EXPLAIN/DESCRIBE/DESC/SHOW 四类均 **0**）/ **硬错位=0**；
- `my_oracle_align` 不变：total=667 / 双接受=629 / 双拒绝=35 / prepare-valid=3
  / 本仓缺口=0 / 硬错位=0；`my_corpus`：667 distinct / checked=630 / gaps=37；
  `spec_mysql_alignment`：5,224 行全绿（raw_syntax=71 / prepared=3 /
  exact=0 / generic=71 / mismatch=0）。

- **EXPLAIN / DESCRIBE / DESC**：`ExplainStmt` 11 臂直译（`EXPLAIN|DESCRIBE|
  DESC` × TableName/TableName+ColumnName/ExplainableStmt/FOR CONNECTION/
  FORMAT=stringLit/FORMAT=ExplainFormatType/ANALYZE 组合）；`ExplainForStmt`
  独立变体；`DESCRIBE|DESC tbl [col]`/`EXPLAIN tbl [col]` 按上游包成
  `Explain(Show(ShowColumns))`，canonical 归一 `EXPLAIN`；`FORMAT=TREE`
  经新增 `ExplainFormatType: Identifier` 接受（裸标识符/任意格式名按 MySQL
  语法接受、运行期校验），`FORMAT=ROW` 显式 Syntax 拒绝（MySQL 1064），
  `FORMAT='ROW'` 字符串形态保留；`ExplainableStmt: SubSelect` 直译（括号
  SELECT/UNION 置 `is_in_braces`）；`EXPLAIN ALTER TABLE …` 由
  `Statement::is_explainable_mysql()` 拒绝（MySQL 1064）；`ANALYZE` 位于
  `FORMAT` 之前的语法顺序与上游一致。
- **SHOW 全族**：`ShowStmt` 24 臂 + `ShowTargetFilterable` 41 臂 +
  `ShowLikeOrWhereOpt`/`GlobalScope`/`OptFull`/`ShowDatabaseNameOpt`/
  `ShowTableAliasOpt`/`ShowProfile*`/`UsingRoles`/`Username`/`Rolename*` 全
  直译；新增 `Statement::Show`、`ShowStmt`（字段镜像上游 `Tp/DBName/Table/
  Column/IndexName/Flag/Full/Extended/GlobalScope/CountWarningsOrErrors/Pattern/
  Where/User/Roles/IfNotExists/ShowProfileTypes/ShowProfileArgs/ShowProfileLimit/
  ImportJobID/Procedure/ResourceGroupName/Partition` + `offset`）、
  `ShowStmtType`/`ProfileType`/`UserIdentity`/`RoleIdentity`。覆盖 TABLES/
  COLUMNS/FIELDS/INDEX/KEYS/CREATE TABLE|VIEW|DATABASE(AS SCHEMA)|
  USER|PROCEDURE/GRANTS(FOR user USING role)/DATABASES(AS SCHEMAS)/STATUS/
  VARIABLES/WARNINGS(COUNT(*))/ERRORS/PROCESSLIST/FULL/ENGINES/COLLATION/
  CHARSET(CHARACTER SET)/PLUGINS/PROCEDURE·FUNCTION STATUS/EVENTS/TRIGGERS/
  TABLE STATUS/OPEN TABLES/PROFILES/PROFILE/PRIVILEGES/BINARY LOG STATUS/
  REPLICA STATUS；`SCHEMA/SCHEMAS` 词法映射 `database/databases`；`'u'@'h'`
  经 `@` 分隔符 token 支持；`@` 在引号变量场景仍 Unsupported。
- **MySQL 26.10 拒绝面**：`SHOW MASTER/SLAVE STATUS`、`SHOW PLUGIN` 单数、
  `SHOW ANALYZE STATUS`、`SHOW CREATE SEQUENCE`、`SHOW ENGINE …` 等不在
  TiDB ShowStmt 规则族/已移除形态保持 Syntax；`SHOW PLACEMENT` 仍由词法
  双词前缀 Unsupported；TiDB 专有 Show 目标（CONFIG/STATS_*/HISTOGRAM*/
  BACKUPS/RESTORES/PLACEMENT[ LABELS]/IMPORT JOB/SESSION_STATES/BINDINGS）显式
  拒绝。过滤矩阵按探针收窄：ENGINES/PLUGINS/WARNINGS/ERRORS 拒绝 LIKE/
  WHERE，INDEX 只接受 WHERE（LIKE 1064），其余 SHOW 目标按 MySQL 支持
  LIKE/WHERE；不完整语句（`EXPLAIN`/`SHOW TABLES foo`/`SHOW COLUMNS FROM`
  等）精确 span 拒绝。
- **同族小项与词法副作用**：`SelectStmtOpts.straight_join` +
  `MATCH … AGAINST`（`Expr::MatchAgainst`、`FulltextSearchModifierOpt` 5 臂、
  `FulltextSearchModifier`）直译，canonical `MATCH (cols) AGAINST (expr
  [IN BOOLEAN MODE|WITH QUERY EXPANSION])`；`DATABASE/FORMAT/LOG/COLLATION/
  USER/CURRENT_USER` 词法化为关键字后，`FunctionCallKeyword` 白名单与
  `FunctionNameOptionalBraces` 保持 `DATABASE()`/`CURRENT_USER()` 等函数接受；
  `INDEXES` 词法化使分区 `UPDATE INDEXES (…)` 可达，`UpdateIndexesOpt` 非空
  臂转显式 Unsupported（MySQL 1064 拒绝）；`CREATE TABLE … CONNECTION = 'x'`
  改命中既有 TableOption 拒绝臂（Unsupported，测试同步）。
- **测试/语料**：新增 `tests/my_diag39_roundtrip.rs` 8 例（EXPLAIN/DESCRIBE/
  DESC/SHOW AST 形状与 offset、FORMAT/ANALYZE/FOR CONNECTION、SHOW 全族与
  canonical 归一、MySQL 拒绝面精确 span、关键字函数白名单回归、同族小项，
  以及全部 **419 条** regress 诊断行 parse→unparse→parse 稳定）；更新
  `tests/my_ddl_rest_roundtrip.rs` 两处旧拒绝断言（CONNECTION、UPDATE
  INDEXES）；`my_corpus` 667 distinct checked 630 / gaps 37 未变；无新语料
  增补；`tests/corpus/my_regress_sample.json`/`my_oracle.json` 未改。
- **统计/门禁**：`parser_gen.rs` **143,859 行**，sha256
  `ba0dc54f594c4079a0b0d20f263975b726e1def10736bfc85c96eca109f33f9d`
  （`scripts/regen.sh --check my` 字节一致）；`TODO(adapt)` 1,071 → **944**
  （−127）；生成物 `yyerror(` 800 → **877**（`unsupported: ` 前缀 765 →
  **802**）；`yyaction_*` 2,002 → **2,003**；grammar `yyerror(` 798 → **875**；
  纯拒绝动作函数 165 → **198**。全量门禁
  `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` **89 个测试目标（88 Running + doc-tests）全绿：897 通过 /
  0 失败 / 17 ignored**。账本 `docs/ACTION-TRANSLATION-MYSQL.md` §3.21 +
  §4.39 + §5/§6.1/§7/§8/§9 同步。

### MySQL P2 第四十片（2026-12-16）：regress utility / 管理 / 事务语句族转正

片 40 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中 utility / 管理 / 事务语句族的 **223 条** SQL 行全部转正：
`EXECUTE`（63）、`PREPARE`（19）、`DEALLOCATE`（12）、`ANALYZE`（61）、
`FLUSH`（30）、`USE`（7）、`CALL`（4）、`DO`（2）、`LOAD`（2）、`TRUNCATE`
（2）、`GRANT`（10）、`CHECK`（1）、`LOCK`（1）、`UNLOCK`（1）、`START`（4）、
`ROLLBACK`（4）；同族 `DROP PREPARE` 23 条随 `DeallocateStmt` 转正，`DO
convert(@a using latin1)` 依赖的 `CONVERT(expr USING charset)` 又顺带消除
10 条其他语句族缺口。对齐终态：

- `my_regress_align`：total=4,557 / 双接受 **4,320**（3,631 → 4,064 → 4,320）
  / 双拒绝 **37**（generic=37 / exact=0 / mismatch=0）/ prepare-valid=0 /
  **本仓缺口 457 → 200**（utility 族全类 0；余量 200 为 `(select` 15、create 58、
  drop 30、insert 14、select 71、set 7、update 3、delete 1、alter 1）/ **硬错位=0**；
- `my_oracle_align` 不变：total=667 / 双接受=629 / 双拒绝=35（generic=35 /
  exact=0 / mismatch=0）/ prepare-valid=3（接受 3 / 缺口 0）/ 本仓缺口=0 /
  硬错位=0；
- `my_corpus`：667 distinct / checked=630 / gaps=37（快照未改）；
- `spec_mysql_alignment`：**5,224 行**全绿（raw_syntax=72 / prepared=3 /
  exact=0 / generic=72 / mismatch=0）。

- **Prepared statements**：`PREPARE name FROM '…'|@var`、`EXECUTE name [USING
  @var,…]`、`DEALLOCATE|DROP PREPARE name` 直译（`PrepareStmt`/`ExecuteStmt`/
  `DeallocateStmt` 镜像上游）；`EXECUTE IMMEDIATE`、`PREPARE FROM (…)` 保持
  Syntax。
- **ANALYZE TABLE**：12 臂全直译 + `AnalyzeOption*`/`AllColumnsOrPredicate...`
  /`IndexNameList` 依赖；MySQL 仅接受普通 `ANALYZE [NO_WRITE_TO_BINLOG|LOCAL]
  TABLE`、`UPDATE HISTOGRAM ON cols [WITH n BUCKETS]`、`DROP HISTOGRAM ON cols`
  （多表 histogram 语法接受），TiDB 的 COLUMNS/ALL COLUMNS/PREDICATE COLUMNS/
  INDEX/PARTITION/INCREMENTAL/WITH 非 BUCKETS 选项按探针显式 Syntax 拒绝；
  AST `AnalyzeTableStmt` 字段齐备，canonical 重建普通/histogram 形态。
- **FLUSH**：`FlushStmt`/`FlushOption`/`LogTypeOpt` 等直译 + 新增 `FOR EXPORT`
  与 `RELAY LOGS FOR CHANNEL '…'`、`OPTIMIZER_COSTS`、`USER_RESOURCES`；
  MySQL 26.10 的 `HOSTS`/`CLIENT_ERRORS_SUMMARY`/`TIDB PLUGINS`/非法组合按
  探针 Syntax 拒绝；canonical `LOCAL→NO_WRITE_TO_BINLOG`。
- **USE/CALL/DO/TRUNCATE**：四个语句 + `ProcedureCall` 4 臂直译；`CONVERT(expr
  USING charset)` 表达式直译（`FuncCallExpr` 第二实参 charset 字符串，
  canonical 还原 USING 形态）；`TRUNCATE` canonical 恒带 `TABLE`。
- **LOAD DATA**：`LoadDataStmt` 与 24 个依赖规则全直译（FIELDS/LINES/SET/
  列与用户变量/IGNORE n LINES/CHARACTER SET/REPLACE|IGNORE/LOCAL 缺省
  IGNORE/OPTIONALLY ENCLOSED BY 词法合并）；MySQL 26.10 拒绝的 TiDB `FORMAT`
  与尾部 `WITH` 选项动作内 Syntax；`LOAD XML`/`LOAD DATA CONCURRENT` 未扩面
  （显式分层，后续片）。
- **GRANT**：`GrantStmt`/`GrantProxyStmt`/`GrantRoleStmt` 及 `UserSpec`/
  `UsernameList`/`AuthOption`/`Require*`/`WithGrantOptionOpt`/`RoleOrPrivElem*`/
  `PrivElem`/`PrivType`(35)/`ObjectType`/`PrivLevel` 全直译；按 26.10 探针
  拒绝 `CONFIG`、未知权限名、`ALL` 并列、GRANT 内 auth/TLS、`WITH MAX_*`、
  `WITH ADMIN OPTION`；新增动态权限白名单 `is_mysql_dynamic_privilege`（42 个
  `SHOW PRIVILEGES` 动态权限名）；角色/代理语法接受，canonical 用户/角色按需
  引用。
- **CHECK TABLE**：TiDB v8.5 无规则，按 MySQL 26.10 新增 `CheckTableStmt` 3
  规则 + AST（选项空格叠加；逗号选项/裸 UPGRADE 1064）。
- **LOCK/UNLOCK**：`LockTablesStmt`/`UnlockTablesStmt`/`TableLock`/`LockType`
  直译 + MySQL 别名；`WRITE LOCAL` Syntax 拒绝（`READ LOCAL` 接受）；
  canonical `LOCK TABLES t AS a READ`。
- **事务族**：`BeginTransactionStmt` 8 臂 + `TransactionCharacteristic*`/
  `WorkOpt`；`CommitStmt`/`RollbackStmt`/`CompletionTypeWithinTransaction`/
  `SavepointStmt`/`ReleaseSavepointStmt` 直译；`START TRANSACTION` 逗号特征
  列表（READ ONLY/READ WRITE 互斥校验，重复接受）、`BEGIN [WORK]`、
  `COMMIT|ROLLBACK [WORK] [completion]`、`TO [SAVEPOINT] name` 接受；TiDB
  PESSIMISTIC/OPTIMISTIC/CAUSAL/ASOF 与 `BEGIN TRANSACTION` Syntax 拒绝；
  canonical 归一 `START TRANSACTION` 无特征→`BEGIN` 等。
- **DELIMITER 客户端命令**：核实 `DELIMITER |` 是 mysql 客户端命令（服务端经
  `PREPARE s FROM 'DELIMITER |'` 报 1064）；不加入 SQL parser；修复
  `scripts/mysql-regress-sample.sh` 切分器（`--delimiter`/`DELIMITER` 正则加
  `(?i)`、clean 兜底排除行首 `DELIMITER`），并将快照中该误判行 verdict 改为
  服务端实测 syntax-error（1064/42000 通用消息），保持 4,557 行 / spec 5,224
  行不变；报告明确说明。
- **冲突清理/测试**：`ExplainFormatType` 删 7 个与 `Identifier` 重叠且无动作
  的显式备选（由 `Identifier` 覆盖，语言不变）使 bison 冲突 84 → **0**；新增
  `tests/my_util40_roundtrip.rs` 11 例（全族正例/AST/offset/canonical/拒绝面
  span/关键字冲突/223 条 utility regress 行往返/lowering 显式兜底）；更新
  `tests/my_case_cast_roundtrip.rs` 旧 CONVERT USING Unsupported 断言；`my_corpus`
  仍 667/630/37；未改 `my_oracle.json`，`my_regress_sample.json` 仅修正
  DELIMITER 行 verdict。
- **统计/门禁**：`parser_gen.rs` **147,305 行**，sha256
  `2f99238ab0ffb13dfa3b7f2c5da301c376a282fe59048937328302c8d0ff5547`
  （`scripts/regen.sh --check my` 字节一致；bison **0 冲突**）；`TODO(adapt)`
  944 → **712**（−232）；生成物 `yyerror(` 877 → **1,038**（`unsupported: `
  前缀 802 → **924**）；`yyaction_*` 2,003 → **2,031**；grammar `yyerror(`
  875 → **1,036**；纯拒绝动作函数 198 → **217**（+19，见账本 §5）。全量门禁
  `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` **89 个测试目标（88 Running + doc-tests）全绿：908 通过 /
  0 失败 / 17 ignored**。账本 `docs/ACTION-TRANSLATION-MYSQL.md` §3.22 +
  §4.40 + §5/§6.1/§7/§8/§9 同步。

### MySQL P2 第四十一片（2026-12-16）：regress 剩余 200 条缺口逐族转正（gap 200 → 0）

片 41 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中剩余 **200 条**「MySQL 语法有效但本仓拒绝」的真实 SQL 逐族全部
转正；初始缺口分布：`SELECT` 71、`CREATE` 58、`DROP` 30、`(SELECT` 14、
`INSERT` 14、`SET` 7、`UPDATE` 3、`((SELECT` 1、`ALTER` 1、`DELETE` 1。
对齐终态：

- `my_regress_align`：total=4,557 / 双接受 **4,520**（4,320 → 4,520）/
  双拒绝 **37**（generic=37 / exact=0 / mismatch=0）/ prepare-valid=0 /
  **本仓缺口 200 → 0** / **硬错位=0**；
- `my_oracle_align` 不变：total=667 / 双接受=629 / 双拒绝=35（generic=35 /
  exact=0 / mismatch=0）/ prepare-valid=3（接受 3 / 缺口 0）/ 本仓缺口=0 /
  硬错位=0；
- `my_corpus`：667 distinct / checked=630 / gaps=37（快照未改，无需
  `UPDATE_GAPS=1`）；
- `spec_mysql_alignment`：**5,224 行**全绿（raw_syntax=72 / prepared=3 /
  exact=0 / generic=72 / mismatch=0）。

- **字符集 introducer / 字面量**：词法新增 `underscoreCS_`（`latin1/koi8r/
  gb2312/binary/utf8mb4/…` 41 个 `SHOW CHARACTER SET` 字符集；仅已知字符集
  且前瞻为字符串/hex/bit 字面量时成立，允许 introducer 后空白，否则保持
  标识符）；`Value::Introduced{charset,value}` 存 charset Lower + 字面量，
  hex 统一 `0x` 大写；canonical `_charset'…'` / `_charset 0x…`。
- **CAST/CONVERT/BINARY 与列 charset/列属性**：`CastType` 支持 `CHAR[(n)]
  CHARACTER SET|CHARSET|BINARY`、`NCHAR[(n)]`、`NATIONAL CHAR`、`BINARY`；
  `CAST(FLOAT(54))` 语法接受（执行期 1426）归一到 `Double`；`BINARY expr`
  产 `FuncCastExpr{CastBinaryOperator}`；`FieldType` 增 `charset/collate`，
  `StringType/Char/NChar/Varchar/Text/ENUM/SET/LONG` 接 charset/binary；
  `ColumnOption` 增 `Collate/OnUpdate/Visible/Invisible` 与 `str_value`；
  `NowSymOptionFraction` 直译日期函数默认；`DEFAULT "hello"` 归一单引号。
- **超 i64 整数字面量**：`LexLit::BigInt(String)` / `Value::BigInt(String)`
  无截断保留十进制原文；`-9223372036854775808` 仍为 `UnaryOperationExpr` +
  BigInt 操作数；`SET @a = …` 等全语句贯通；lowering 显式 Unsupported 兜底。
- **CREATE/DROP DATABASE·SCHEMA·USER + routine/trigger**：`DatabaseOption`
  （charset/collate/encryption）直译，`SCHEMA` 归一 `DATABASE`；
  `CreateUserStmt`/`DropUserStmt` 直译（用户名/主机按需单引号）；
  `CREATE PROCEDURE/FUNCTION/TRIGGER`（单语句体 + `FOR EACH ROW`）与
  `DROP PROCEDURE/FUNCTION` 新增/直译；旧 TiDB 复合过程子规则不可达
  （生成物减少 76 个旧动作函数）；`RETURN/BEFORE/EACH/FULLTEXT` 按 26.10
  保留字，`RETURNS/空间类型/isolation` 等仍可裸写标识符。
- **SELECT 选项 / INTO / 括号集合运算 / HAVING / 锁子句**：
  `SQL_CALC_FOUND_ROWS/SQL_SMALL_RESULT/SQL_BIG_RESULT/SQL_BUFFER_RESULT`
  入 `SelectStmtOpts`；`SelectStmt` 增 `select_into`/`select_into_trailing`/
  `lock_info`；`SelectIntoClause` 支持 OUTFILE Fields/Lines、DUMPFILE、
  @var/裸变量，中置 INTO 在 FROM 前/尾部 INTO 在句末；`SetOprClause`
  拒绝非尾操作数尾部 INTO（补齐 hard 门禁，exact MySQL 1064 面）；HAVING
  无 GROUP BY 后置；锁子句 8 臂（FOR UPDATE/SHARE、OF、NOWAIT、WAIT n、
  SKIP LOCKED、LOCK IN SHARE MODE，含子查询）。
- **DML upsert / 行别名 / @var := / DEFAULT / ESCAPE**：`Expr::ValuesExpr`
  支持 `VALUES(col)`；`InsertStmt.row_alias` + `RowAliasOpt` 支持
  `VALUES() AS f2`；`VariableExpr.value` 支持 `@a := expr`（SET/UPDATE/
  DELETE/INSERT/SELECT，canonical `@a := 1`）；`DefaultExpr.name` 支持
  `DEFAULT(col)`；`PatternLikeOrIlikeExpr.escape_expr` 支持
  `LIKE … ESCAPE <expr>`。
- **SET TRANSACTION**：`SET [GLOBAL|SESSION|TRANSACTION] … ISOLATION LEVEL
  READ COMMITTED|READ UNCOMMITTED|REPEATABLE READ|SERIALIZABLE` 与
  READ ONLY/WRITE 直译为 `tx_isolation`/`tx_isolation_one_shot`/
  `tx_read_only` 变量赋值（字符串值与 `0`/`1` 归一）。
- **关键字函数 / DDL 扩展**：`HOUR/MINUTE/SECOND/DATE/IF/INTERVAL/ISNULL/
  REPLACE/REVERSE/…` 白名单扩展；`INTERVAL(` 词法放行标量函数；`ALTER TABLE
  DISABLE|ENABLE KEYS`、`TEMPORARY TABLE`（CREATE/DROP/LIKE/CTAS）、索引提示
  `USE/IGNORE/FORCE INDEX/KEY [FOR …]`、`FULLTEXT [KEY]`、8 个空间列类型、
  `ENGINE=MERGE UNION=(t1,t2)`、`GENERATED … INVISIBLE`、括号 CTAS、派生表
  列别名 `der(y)`、`CREATE TABLE … AS SELECT` 全部直译；`KEYWORDS` 反引号
  集合同步新词。
- **测试/门禁**：新增 `tests/my_gap41_roundtrip.rs` **18 例**（各族正例 +
  AST 形状/offset + canonical unparse 往返 + 关键字/introducer 冲突回归 +
  拒绝面 span）；更新 8 个既有 roundtrip 测试的旧拒绝断言（`my_arith_cast`/
  `my_case_cast`/`my_ddl`/`my_ddl_rest`/`my_expr`/`my_select`/`my_where`/
  `my_window`）；全量门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1
  cargo test -p dendro-parse --no-fail-fast'` **95 个测试目标（94 Running +
  doc-tests）全绿：936 通过 / 0 失败 / 17 ignored**。临时 probe 测试与
  docker 容器已删除/清理。
- **统计**：`parser_gen.rs` **146,558 行**，sha256
  `5edd11d229b642b850355dc6b5e3a802114156e29ce445f73f2b347636c918e4`
  （`scripts/regen.sh --check my` 字节一致；bison **0 冲突**）；`TODO(adapt)`
  712 → **593**（−119；grammar 662）；生成物 `yyerror(` 1,038 → **1,101**
  （`unsupported: ` 前缀 924 → **987**）；`yyaction_*` 2,031 → **1,995**
  （+40 新规则 −76 旧过程复合体/被替换规则）；grammar `yyerror(` 1,036 →
  **1,099**；纯拒绝动作函数 216 → **189**（按生成物一致口径，unsupported
  128 + syntax 61；上片 217 为旧计法 +1）。未改 `my_oracle.json` /
  `my_regress_sample.json` / `.gaps`；账本 `docs/ACTION-TRANSLATION-MYSQL.md`
  §3.23 + §4.41 + §5/§6.1/§7/§8/§9 同步。

## 研究：点 3「类似 goyacc，造一个 Rust target 的 bison」——调研结论（2026-11-29）

**推荐：维持 (a)，不写 `lalr1.rust` skeleton / 不 fork bison 输出 Rust。**
本调研只读代码 + 在独立 scratch（`/tmp/opencode/bison-rust-proto`，**未入库、未改任何 committed 产物**，尤其未动 `src/dialect/*_gen.rs`）跑实验，**不声称实现完整 bison Rust skeleton**。

### 1. 事实核验（本环境实测，非凭记忆）

- 本环境 `bison` **未预装**；`apt-get update && apt-get install -y bison` **成功**（Ubuntu noble 镜像 `mirrors.ivolces.com`）；`bison --version` = **`bison (GNU Bison) 3.8.2`**（与 `src/bin/regen.rs` 注释及 `DEVIATIONS.md` 一致）；`bison --print-datadir` = **`/usr/share/bison`**。
- skeleton 目录是 **`/usr/share/bison/skeletons`**，**不是 `<bison-dir>/data/skeletons`**（本环境无 `/usr/share/bison/data/skeletons`；Ubuntu 包把 skeletons 直接放 `skeletons/`）。
- **`/usr/share/bison/skeletons` 清单（20 文件，按 `ls` 实测）**：
  `bison.m4`, `c++-skel.m4`, `c++.m4`, `c-like.m4`, `c-skel.m4`, `d-skel.m4`, `d.m4`, `glr.c`, `glr.cc`, `glr2.cc`, `java-skel.m4`, `java.m4`, `lalr1.cc`, `lalr1.d`, `lalr1.java`, `location.cc`, `stack.hh`, `traceon.m4`, `variant.hh`, `yacc.c`。
- **没有 `lalr1.rust`**。内置 skeleton 仅 C（`yacc.c`+`c.m4`…）/ C++（`lalr1.cc`…）/ D（`lalr1.d`…）/ Java（`lalr1.java`…）/ GLR（`glr.c/glr.cc/glr2.cc`…）；`bison -S/--skeleton` 可指定**自定义** skeleton，但本环境无现成 Rust skeleton。
- bison 是外部工具依赖：**PG P1 依赖它**（`regen pg` 调 `bison`）；本仓 **SQLite 路径不需要 bison**（自带 `grammar/sqlite/lemon.c` 用 `cc` 编译后跑上游 lemon）；原环境缺 bison 不影响 SQLite P0。
- MySQL `sql_yacc.yy` **不在本仓**（`grammar/` 仅 `pg`+`sqlite`；P2 未接入；上游 bison 语法，**`%expect 63`**，见 P2 入口）。

### 2. 现状 (a)：bison → 提取 `yy_*` → 自有 Rust 运行时（**已验证路径，不要静默替换**）

- `src/bin/regen.rs`（2026-11-26 定案；机制记为「goyacc / libpg_query 式一步直译——表数据 + 栈机器 + 动作分派 + 上游节点镜像 AST，**不走中间通用语法树态**；已否决：剥 C 动作出通用产生式树、语义事后 lowering」）。本项目**只依赖 `thiserror`**；铁律「不依赖 dendro-sql/dendro-core/sqlparser/dendro-ir；解析失败必须响亮」。
- **PG P1**：`grammar/pg/gram.y` 是**标准 bison**（`%pure-parser` `%expect 0` `%name-prefix="base_yy"` `%union` `%type<tag>` `%left/%right/%nonassoc` `%prec`；锁 REL_16_16，喂给 bison 3.8.2 **519 终端 / 3285 规则 / 6223 状态 / 0 冲突**）。`regen_pg()`：`bison -o gram.tab.c gram.y`（**不带 `-d`**）→ 提取 `yytname/yydefact/yydefgoto/yypact/yypgoto/yytable/yycheck/yyr1/yyr2/yytranslate` + `YYNTOKENS/YYNRULES/YYNSTATES/YYNNTS/YYLAST/YYMAXUTOK/YYPACT_NINF/YYTABLE_NINF`（`YYUNDEFTOK`/`YYTERROR` 兜底 `2`/`1`）+ `extract_token_enum` + `scan_gram_rules` + `extract_pg_keywords`（kwlist.h）→ 交叉校验（规则数 `==YYNRULES-1`、**bison 规则号 1=$accept、用户规则 i↔规则 i+2**、LHS/RHS 长度 1:1、关键字 token 在 `yytname` 中）→ 写 `src/dialect/pg/tables_gen.rs` + `rules_gen.rs`（规则号 `R_*` + `RULE_TEXT` + **`RULE_C_ACTION` 原文，不自动翻译成 Rust**；动作按规则号手译 pgAST）+ `keywords_gen.rs`；**bison 报告任何 `conflict` 即失败**（`%expect 0`）。提取器 `extract_const/find_array_body/extract_int_array/extract_str_array/fmt_ints/fmt_strs` 与 SQLite 共用同一套。PG 运行时 `src/dialect/pg/engine.rs` **尚未接**（P1 奠基；计划 bison 风格 `yypact/yydefact+yycheck` 查表后端 ~150 行，与 lemon 引擎并存，fallback/wildcard 仅 SQLite）。
- **方言保真 + 绝不静默错译**：`src/error.rs` 铁律「解析失败必须响亮（带位置）；上游动作未翻译的产生式必须 `ParseError::Unsupported`（带产生式名）」；`ParseError::{Syntax,Unsupported}`；**G0 双基线零漂移**（`docs/HANDOFF.md`：dendro-sql 侧 lowering 接入 + G0 基线奇偶比对 + 全量门禁在交付后由主线做；P0 SQLite slt 274 条语料零错位 + dendro 扩展响亮拒绝 + round-trip 不动点为现基线）。

### 3. (a) vs (b) 对比（按任务列出的评估维度）

`(a)` = 现状；`(b)` = 写 `lalr1.rust` skeleton 或 fork bison 输出 Rust（类似 `goyacc`）。**注意 (b) 与「本项目不做自动语义翻译」的定案相冲突**：stock bison 的 `yacc.c` 只**复制** `$1..$n`/`@n` 动作到生成 C，不把 C 动作译成 Rust；`lalr1.cc/d/java` 同样只换语言外壳、不译动作。

| 维度 | (a) bison→提取 `yy_*`→自有运行时（现状） | (b) `lalr1.rust` skeleton / fork bison 输出 Rust |
|---|---|---|
| **状态合并** | 用 **bison 本体**算 LALR 合并，提取结果；`yypact/yypgoto/yydefact/yydefgoto/yytable/yycheck` 逐值同构（**已逐值比对 committed：完全相等**）。PG/MySQL 上游本就 bison → 与上游一致 | 依赖新 skeleton/fork 对状态合并的重实现；只要调用同一 bison 内核算表、仅换输出语言，合并同；**自己写 LALR 核心则重做并须证与 bison 逐值同构**。**SQLite Lemon 状态合并与 bison 不同**（regen 实测微型歧义 16/3 vs 10/0），但 SQLite **不走 bison**，与本维度无关 |
| **冲突裁决** | bison 默认：**移进优先；reduce/reduce 取靠前规则**；`%left/%right/%nonassoc/%precedence` 调优先级/结合；`%nonassoc` 冲突→**错误动作**；**`%expect N` 要求恰好 N 个冲突否则报错**（PG `%expect 0` + regen 再拒 `conflict`；**MySQL `%expect 63`**）。`%prec` 覆盖规则优先级。本项目**不静默吞冲突** | 需在 skeleton 层忠实暴露 bison 冲突表与 stderr，不能「悄悄修掉」；否则破坏 G0。fork bison 核心风险大 |
| **reduce/reduce** | bison 取靠前规则；PG 0 冲突；**显式记录** `DEVIATIONS`「不许静默偏离」。SQLite Lemon **不同**：lemon 按**规则优先级**裁决、无冲突，且 **BETWEEN/AND 家族** bison 会裁出与 SQLite 语义相反的树（`a BETWEEN b AND c AND d`→`a BETWEEN (b AND c) AND d`）——**正是不给 SQLite 换 bison 的理由** | 任何 Rust 输出必须保留 bison 的 r/r 取前规则；**不可**套用 Lemon 语义到 bison 语法；**不可**把 SQLite 切到 (b) |
| **`%fallback`** | **Lemon 特有**；bison 不支持（本环境 `invalid directive`）。SQLite 作**元数据表**带入自有运行时，按 lemon `yy_find_shift_action` 语义「查表失败→fallback token 重试」（`YY_FALLBACK`），**不改变语言/冲突**。PG/P2 bison 语法层无 `%fallback` | 无；(b) 若要覆盖 SQLite 必须自己实现 lemon 语义——但本任务明确**不碰 SQLite Lemon 路径** |
| **`%wildcard`** | **Lemon 特有**；bison 不支持（本环境 `invalid directive`）。SQLite `YYWILDCARD`「兜底移进」元数据 + 自有运行时；PG/P2 无 | 同上；不需要也不应改 SQLite |
| **`%precedence`** | bison 3.8.2 **支持**（声明区，无结合性的纯优先级；本环境实测 OK）。PG 只用 `%left/%right/%nonassoc` + `%prec` | 需 skeleton 不丢失该信息；不会自动改变提取表 |
| **`%nonassoc`** | 支持；冲突→错误动作；PG 大量使用；`YYUNDEFTOK`/`YYTERROR` 等兜底常量存在。SQLite Lemon 约定一致但状态合并不同 | 必须保留错误动作，不可降级为 shift/reduce 任选 |
| **`%merge`** | **仅 GLR**（`%glr-parser`）+ **规则级**（如 `%merge <fn>`，像 `%prec`；本环境：LALR 下 `unexpected %merge`，加 `%glr-parser` 规则级 OK，对应 `glr.c` `yymerger`）。**PG/P2 不用；本项目 LALR 自有运行时不实现** | (b) 若只做 LALR 无需；GLR 输出≠本项目 LALR 提取模型，范围膨胀 |
| **规则号** | bison 3.8.2：**规则 1=`$accept`（`yyr2[1]=2`），用户规则 1..YYNRULES ↔ `yyr1/yyr2` 索引 i+1**；regen 用户规则 i(0-based)↔**规则 i+2** 且 1:1 交叉校验；`R_*` 常量 + `RULE_TEXT`/`RULE_C_ACTION`。**规则号是动作直译与 G0 对齐的锚点** | 必须**原样保留 bison 规则号**；任何重编号都破坏 R_* 与手译动作及 G0 |
| **语义动作 `$1..$n` `@n`** | **不自动翻译**：提取 `C` 动作原文（`RULE_C_ACTION`）作参考；本项目**按规则号手译 Rust**（goyacc 式）。`$1..$n`→`$n` 取 RHS 第 n 个、`$$`→左部、`@n`/`@$`→**位置**（`YYLTYPE`；PG `@1/@2/@3/@$`，如 `updateRawStmtEnd(...,@2)`、`@$` 修正）、`$name`/`$[name]`、`%prec`、mid-rule `$@n`（**MySQL P2 明确点名 `$@n`**）。stock bison 只把动作复制进生成代码，**不译 Rust** | 一个 `lalr1.rust` skeleton 即使给出 Rust 语法外壳，**仍需把 C 动作译成 Rust**；若只搬 `$1..$n` 文本会**静默错译**，违反铁律。完整译动作是比 skeleton 大得多的独立工程 |
| **`error` 恢复** | bison 内置 `error` token + `YYTERROR=1` + 自有 `yacc.c` 恢复；**PG gram.y 不用 `error` token**（实测无非注释 `error` 规则）；**本项目自有运行时无错误恢复**——语法错误**立即响亮** `ParseError::Syntax`（带位置）；SQLite 同（`YYNOERRORRECOVERY`）。**不静默恢复** | 若 skeleton 走 `yacc.c` 语义则继承 `error` 恢复；但本项目 runtime 选择响亮失败，需在 skeleton 关闭/不实现恢复 |
| **`YYMAXDEPTH`** | bison `yacc.c`：`YYINITDEPTH=200`、**`YYMAXDEPTH=10000`**（默认 `b4_stack_depth_max=10000`），栈满 `yyoverflow`；**本项目自有运行时用 `Vec` 动态栈无固定 cap + 步数护栏**；SQLite Lemon `YYSTACKDEPTH`+`YYDYNSTACK`、`YYNOERRORRECOVERY`。PG/P2 表提取不依赖深度宏 | skeleton 需决定 `YYMAXDEPTH` 策略；本项目不需要 C 栈语义 |
| **`YYSTYPE` 位置** | `YYSTYPE`（默认 `int`；PG **`%union`→`core_YYSTYPE`+成员** + `%type<tag>`/`%token<tag>`/`<tag>`，221×`%type` + `%nterm` 等价可用）；**`YYLTYPE`**（`%locations`/`api.location.type`；PG `YYLTYPE`=int 位置，`@n`）；本项目**不生成 YYSTYPE**，自有 `StkEnt{stateno,val}`/`Val`，语义类型靠手译 + `%type` tag 作参考；**位置 Span 自带**（`crate::span::Span`，错误带位置；`ParseError::span()`） | skeleton 需重定 `YYSTYPE` 表示；不译动作则 `%union` tag 失去意义；**Span 与 YYLTYPE 映射需显式，不可丢** |
| **`%empty`** | bison 3.8.2 **支持**（`%empty`；本环境 OK）；PG 用 `/*EMPTY*/` + `%empty` 风格空备选也被 `scan_gram_rules` 识别为空 RHS；**不改变表** | 必须保留空产生式语义，规则号不变 |
| **与 SQLite Lemon 路径不同** | **本方案 (a) 已内置两种后端**：SQLite **Lemon**（`lemon.c`+`lempar.c`+`parse.y`；编 lemon→跑 lemon→提取 `yy_action/yy_lookahead/yy_*_ofst/yy_default/yyFallback/yyTokenName/yyRuleName/yyRuleInfo*`+`YY_*`；MULTITERMINAL；`%fallback/%wildcard`；`YYSTACKDEPTH/YYDYNSTACK`；`YYNOERRORRECOVERY`；**D-3 无动作单元规则消除** direct-goto；**不同状态合并 + r/r 裁决**）与 **bison**（PG/P2）。**明确记录为什么 SQLite 不用 bison**（见 `regen.rs` 头部 + PROGRESS 2026-11-26 + DEVIATIONS D-1） | (b) 若对 SQLite 也用 Rust bison 输出 = **把已验证 Lemon 路径换掉**，违反「不要动 SQLite Lemon 路径」+「不静默替换已验证路径」+ BETWEEN/AND + 状态合并差异 |
| **不丢方言信息 + 绝不静默错译** | grammar-owned；表 1:1 交叉校验 + `scan_gram_rules` 1:1 + 关键字↔token 校验；未翻译产生式 `ParseError::Unsupported(带产生式名+位置)`；语法失败 `ParseError::Syntax(带位置)`；**G0 双基线零漂移**；`%expect` + 拒 `conflict`；`DEVIATIONS` 不许静默偏离；不静默恢复 `error`；不自动译 C 动作 | (b) 若 skeleton 自动译动作/吞冲突/丢 `@n`/改规则号 → **静默错译风险**；必须逐项证明不丢，成本高 |

### 4. 可验证原型（scratch，**不声称实现完整 skeleton**；不改 committed 产物）

scratch `/tmp/opencode/bison-rust-proto`；**未写任何 `lalr1.rust` skeleton**；**未实现全量 skeleton**；**未动 `src/dialect/*_gen.rs`**；scratch 不入库。

```bash
# 1) 装 bison（本环境原缺）
apt-get update && apt-get install -y bison        # bison 3.8.2
# 2) 标准 bison 输入 -> .output + .tab.c（PG gram.y，实测 0 冲突；仅弃用警告）
cp grammar/pg/gram.y /tmp/opencode/bison-rust-proto/gram.y
cd /tmp/opencode/bison-rust-proto
bison -v -o gram.tab.c gram.y                     # 产出 gram.tab.c + gram.output(23MB)；不带 -d
# 3) 复用仓库现有提取逻辑（不写新 extractor）
#    scratch 复制 src/bin/regen.rs，改名原 main，追加 main 直接调
#    extract_str_array/extract_int_array/extract_const/extract_token_enum/
#    scan_gram_rules/extract_pg_keywords/fmt_strs/fmt_ints
#    rustc -O regen_proto.rs -o proto              # （CARGO_MANIFEST_DIR 仅为满足 env!）
./proto gram.tab.c gram.y kwlist.h tables_gen.rs  # scratch 输出，不写仓库
```

**实测结果（标准 bison 输入 → Rust 数据 可行）**：
- bison `exit=0`，**0 冲突**（仅 `%pure-parser→%define api.pure`、`%name-prefix→%define api.prefix` 弃用警告 + “fix-its…Rerun with --update”；不带 `-d` 时 `enum yytokentype` 在 `gram.tab.c`；`%name-prefix="base_yy"` **不改表名** `yy*`，只改 API 前缀；`YYPACT_NINF=(-5567)`、`YYTABLE_NINF=(-2885)`；**bison 3.8.2 不显式输出 `YYTERROR/YYUNDEFTOK`**，regen `unwrap_or(1/2)`）。
- 提取计数：`YYTNAME 1225 = NTOKENS 519 + NNTS 706`；`YYDEFACT 6223`；`YYDEFGOTO 706`；`YYPACT 6223`；`YYPGOTO 706`；`YYTABLE=YYCHECK 115489`；`YYLAST 115488`；`YYR1=YYR2 3286 = YYNRULES+1(3285)`；`YYTRANSLATE 757 = MAXUTOK(756)+1`；`YYNSTATES 6223`；`YYUNDEFTOK 2`；`YYTERROR 1`；`token_codes 503`（具名 token；单字符 token 不入 enum）；`keywords 471` `keyword_ok=true`；`scan_gram_rules 3284` `count_ok=true numbering_ok=true`；`yyr2[0]=0 yyr2[1]=2`。
- **不变量全真**：`YYTABLE.len==YYCHECK.len`、`YYPACT==YYNSTATES`、`YYDEFACT==YYNSTATES`、`YYDEFGOTO==YYNNTS`、`YYPGOTO==YYNNTS`、`YYR1==YYR2==YYNRULES+1`、`YYTRANSLATE==YYMAXUTOK+1`、`YYTNAME==YYNTOKENS+YYNNTS`。
- **与 committed `src/dialect/pg/tables_gen.rs` 逐值比对**：`YYTNAME` + 9 个整数数组（`YYTRANSLATE/YYDEFACT/YYDEFGOTO/YYPACT/YYPGOTO/YYTABLE/YYCHECK/YYR1/YYR2`）+ 8 常量 **完全相等**（`==`）。**scratch 本原型只证明可行，不是替代 `regen pg`**；committed 文件**未改动**。
- 差异说明：scratch 用 `fmt_ints` 输出 `&[i32]`；committed `YYR1:&[u16]/YYR2:&[u8]` 缩窄（值相等）。

**stock bison 3.8.2 特性经验探针**（最小 `.y`，scratch `/tmp/opencode/bison-features`；**不代表本项目已支持**）：
OK：baseline LALR；`%empty`；`%precedence`；`%nonassoc`；`%left/%right`；`%prec`；**`error` token**；`%destructor`；`%printer`；`%nterm`；`@n/@$`（`%locations`+`api.location.type`）；**`%merge` 仅 `%glr-parser`+规则级**；**`%expect N`（恰好 N 个冲突否则报错）**。
FAIL：**`%fallback` invalid directive**（lemon 特有）；**`%wildcard` invalid directive**（lemon 特有）；LALR 下 `unexpected %merge`。
（stock `yacc.c` 把 `$1..$n`/`@n`/`$$` 动作**复制**进生成 C，**不翻译成 Rust**。）

### 5. 对 dendro-parse 的影响（**C2=B lowering + PG P1 + MySQL P2**；SQLite Lemon 不受影响）

- **(a) 不改任何契约**：表 + 规则号 + 自有运行时 + 手译动作 + `ParseError::Syntax/Unsupported` + 方言保真 + **G0 双基线零漂移** 不变；继续用 bison 3.8.2（现已装）跑 `regen pg`，P2 复用同一提取器接 `sql_yacc.yy`。
- **C2=B lowering**：本仓**无 `C2=B` 字面量**（工作树 + `git grep` 全历史均未命中；仅 git pack 二进制随机匹配）。按任务给定背景，C2=B 是**下游 lowering** 模式：仓库证据 `docs/PROGRESS.md` 机制「**不走中间通用语法树态**、语义事后 lowering 已否决」+ `docs/HANDOFF.md`「交付后主线做 dendro-sql 侧 lowering 接入 + **G0 基线奇偶比对**」+ `DEVIATIONS`「不许静默偏离」+ `ParseError::Unsupported(带产生式名)`。**(a) 不改变喂给 lowering 的 grammar-owned AST（sltAST/pgAST）与错误契约**，故对 C2=B lowering **零影响**；(b) 若自动译动作/吞冲突会**破坏** C2=B 所依赖的 1:1 规则号 + 无静默错译。**`C2=B` 这个具体名词本身在本仓无法核实，以任务事实为准。**
- **PG P1**：(a) 即现状；`regen pg` 已工作（519/3285/6223/0）；本原型 scratch 复现逐值相等；**P1 运行时 `engine.rs` 尚未接**（与本调研正交）；P1 后续按规则号手译 pgAST + scan.l 词法 + pgAST 机械生成不受影响。
- **MySQL P2**：上游 `sql_yacc.yy` **本就 bison** → **同一条 (a)**；P2 要点与本调研一致：`%expect 63`（恰好 63 冲突；**不能**沿用 PG `%expect 0` + `regen`「拒 conflict」逻辑，需按 `%expect 63` 判定）、**mid-rule `$@n`**、手写词法 `sql_lex.cc`、**GPLv2 许可证边界**、`scripts/fetch-grammar.sh mysql`、`ParseError::Unsupported` + G0；**不切 (b)**。
- **SQLite Lemon 不受影响**：本任务不动 SQLite；**SQLite 不是 bison**、**不换表源**；(a)/(b) 讨论仅针对 bison 方言（PG/P2）。SQLite P0 已完成（583 状态/0 冲突；409 规则动作；slt 零漂移）；**状态合并 + r/r + BETWEEN/AND + `%fallback/%wildcard` + `YYNOERRORRECOVERY` + D-3 单元规则消除** 是 SQLite 用 Lemon 而非 bison 的既定理由，继续成立。

### 6. 为什么不选 (b)（写 `lalr1.rust` / fork bison 输出 Rust）

- **本环境无现成 `lalr1.rust`**；写/维护一个忠实 skeleton = 重实现 bison 的 `yacc.c` + `c.m4/bison.m4` m4 机制到 Rust，且 **bison 只保证表不丢，不保证 C 动作→Rust 不丢语义**；本项目的难点在**动作直译 + 方言保真 + G0**，不在「生成 Rust 语法外壳」。
- **(a) 已达成同一目标**：「标准 bison 输入 → Rust 纯数据」已被原型 + committed 产物**逐值证明**；自有运行时已对齐 bison/lemon 语义；(b) 边际收益小、风险大、与「已验证路径不静默替换」冲突。
- 若未来真要 (b)，**最小可行**也应是「skeleton 只吐表数据 + `pub fn yyparse` 调本项目运行时」而**不译 C 动作**——那就退化为 (a)。任何自动 C→Rust 译动作必须配 **`ParseError::Unsupported` 兜底 + 差分语料 + G0**，否则静默错译。

### 7. 阻塞 / 未验证项

- **本任务 `bison` 原缺失**，已 `apt-get install`（本环境 root + 镜像可达）；**regen 运行时环境需保证 `bison` 在 PATH**（P1/P2）；SQLite 只需 `cc`。
- **无 `lalr1.rust`**；**未实现完整 skeleton**；**未跑 `cargo test`**（本调研**未改任何代码**，按「不改代码则不跑」；仅在 scratch 用 `rustc` 编译原型，不占仓库构建；遵守 1G `ulimit -v 1048576` + `CARGO_BUILD_JOBS=1` + 单任务 + 独立 `CARGO_TARGET_DIR` + 不 workspace 构建 + 只 `cargo test -p dendro-parse` 纪律）。
- **scratch 产物不入库**；本提交只动 `docs/PROGRESS.md`。
- **MySQL `sql_yacc.yy` 未下载/未验证**（网络 git→GitHub TLS 间歇、无 push 凭据；P2 许可 GPLv2 边界待评估）；**PG `engine.rs` 运行时未接**（P1 现状，与本调研正交）；**`%merge/GLR` 未深验**（不在本项目 LALR 模型内）；**`@n`→`Span` 映射**为设计建议未实现；**`C2=B` 术语在本仓不可核实**；**`%fallback/%wildcard` 为 lemon 特有**（已与 bison `invalid directive` 实测区分）。
- **文档差异备注**：`DEVIATIONS.md` **D-1 标题/正文自相矛盾**（「LALR 表由 bison 生成」vs「本项目用 bison」vs `regen.rs`/PROGRESS/任务事实：**SQLite 表由上游 lemon 本体生成，bison 不用于 SQLite；PG/P2 才用 bison**）；本调研**不改 D-1**，以 `regen.rs` + `PROGRESS` + 任务事实为准，供后续修订。（`PROGRESS` P1 称 grammar「@REL_16_STABLE」而现锁 **REL_16_16**；`tables_gen.rs` 头部同。）

### PP13 片 27（2026-12-14）：角色 / 权限 / 安全族（PA8）

PA8 承接第六片：`CreateRoleStmt` ×3 / `AlterRoleStmt` / `AlterRoleSetStmt` /
`GrantStmt` / `GrantRoleStmt` / `AlterDefaultPrivilegesStmt` /
`CreatePolicyStmt` / `AlterPolicyStmt` / `SecLabelStmt` / `RenameStmt`
（ROLE 三臂）/ `DropStmt`（POLICY 路）严格按上游 `parsenodes.h` REL_16_16
全字段镜像直译；`stmt:` 门 13 臂改节点门。

- **`CREATE ROLE/USER/GROUP`**：`CreateRoleStmt{stmt_type, role,
  options}` 三形态；`RoleId`（保留角色名 `role name "public" is
  reserved` 等 5 文案上游同）；options = `OptRoleList` 的 `DefElem`
  列表（`makeDefElem` 键名照录——superuser 族布尔 12 路分发 + `NOINHERIT`
  特例、`CONNECTION LIMIT`、`VALID UNTIL`、`PASSWORD [NULL]`、
  `IN ROLE`/`IN GROUP`（同 `addroleto`）、`ADMIN`、`ROLE`/`USER`
  （同 `rolemembers`）、`SYSID`；`UNENCRYPTED PASSWORD`/未知选项上游同
  文案拒绝）。
- **`ALTER ROLE/USER`**：选项形态（`action = +1`）与
  `ALTER ROLE|USER RoleSpec|ALL [IN DATABASE db] SET|RESET …` ×4
  （`setstmt` 复用 `VariableSetStmt`；`ALTER ROLE ALL` → role = NULL）；
  `ALTER ROLE|USER|GROUP … RENAME TO` → `RenameStmt{OBJECT_ROLE}` 三形态
  同 AST（canonical 取 `ALTER ROLE`）；上游无 `ALTER ROLE … OWNER TO`。
- **`GRANT/REVOKE`**：`GrantStmt{is_grant, targtype, objtype, objects,
  privileges, grantees, grant_option, grantor, behavior}`；
  `privilege_target` ×21（裸 qualified_name_list = OBJECT_TABLE 短形、
  函数族 `ObjectWithArgs`、`LARGE OBJECT` 经 `NumericOnly_list`、
  `PARAMETER` 点分拼接、`ALL … IN SCHEMA` ×5）；`ALL [PRIVILEGES]` =
  privileges NIL（canonical `ALL`）；`GROUP` grantee 同 `RoleSpec`；
- **`GRANT/REVOKE role`**：`GrantRoleStmt` ×4——上游 `granted_roles`
  承载 `privilege_list` 产物（`AccessPriv`，角色名在 `priv_name`）镜像
  照录；`WITH admin/inherit/set OPTION|TRUE|FALSE` → `DefElem` 值布尔化
  （canonical `OPTION`/`FALSE`）；`REVOKE <ColId> OPTION FOR` 同节点。
- **`ALTER DEFAULT PRIVILEGES`**：`DefACLOptionList`（IN SCHEMA / FOR
  ROLE——FOR USER 同 AST）+ `DefACLAction` ×3 →
  `GrantStmt{ACL_TARGET_DEFAULTS, objects = NIL}`（ROUTINES 与 FUNCTIONS
  同映射 OBJECT_FUNCTION——canonical 取 FUNCTIONS）。
- **POLICY / RLS**：`CreatePolicyStmt`/`AlterPolicyStmt` +
  `RowSecurity*` 族 ×12 + `row_security_cmd` ×5；缺省 roles =
  `[RoleSpec{PUBLIC, -1}]` 哨兵（显式 `TO public` 位置不同，AST 可区分）；
  缺省 PERMISSIVE/`FOR ALL` 同 AST → canonical 省略；
  `unrecognized row security option "%s"` 上游同文案拒绝；
  `DROP [IF EXISTS] POLICY … ON …`（on_any_name POLICY 臂 + 两门扩容，
  RULE 维持精确拒绝）。
- **`SECURITY LABEL`** ×10：对象类型白名单 = 已有 ObjectType 承载的
  形态（any_name 族 10 + COLUMN + 裸名族 9 + TYPE/DOMAIN + 函数族 4 +
  LARGE OBJECT）；`opt_provider`/`security_label` 改 `<node>` 通道
  （`Node::Empty` 承载上游 NULL）；冷对象 FOREIGN TABLE/CONVERSION/
  STATISTICS/EXTENSION/PUBLICATION/SUBSCRIPTION 动作臂精确拒绝
  （`SECURITY LABEL is not supported for this object type`，span = 对象
  类型关键字）——后三臂同步产出 ObjectType 枚举值（DROP/COMMENT 各门
  行为不变，可达静默桩维持 0）。
- **门与保留拒绝**：`stmt:` 门 13 臂改节点门（ROLE/USER/GROUP 三族同
  产出 `CreateRoleStmt`、GRANT/REVOKE 两族同产出 `GrantStmt`/
  `GrantRoleStmt`）+ `RenameStmt` 门文案扩 ROLE + on_any_name 两门扩
  POLICY；`DROP ROLE/USER/GROUP`、`ALTER GROUP ADD/DROP USER`、
  `COMMENT ON` 维持精确拒绝。
- **帧槽与栈预算**：全部新译臂走 `actions.rs` 帧槽辅助（31 个新函数 +
  `drop_trigger` 泛化 `drop_on_any_name`）；未新增 union 成员
  （`<rolespec>`/`<accesspriv>`/`<privtarget>`/`<defelt>` ×3/`<ival>`
  （defacl）/`<str>`（provider/label）改指既有 `<node>`/`<objtype>`
  通道，D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 11 变体全
  Box）；帧探针 SELECT 2100 KiB（2042 → +58 KiB）、本片新构探针：grant
  （20 表×5 权限×12 角色）与 policy（12 角色）各 2092 KiB。
- 语料 1,335 条（1,300 checked + 35 gaps，+94）；golden
  `tests/pg_role_grant_pa8_roundtrip.rs`（10 用例 + 1 栈探针）；2 个既有
  golden 旧拒绝断言同步（`pg_utility_txn_roundtrip` 的 GRANT/REVOKE/
  SECURITY LABEL/CREATE ROLE 拒绝行改 DROP ROLE/ALTER GROUP 门拒绝、
  `pg_trigger_rule_pa8_roundtrip` 的 DROP POLICY 负例改 DROP RULE、
  RenameStmt 门文案更新）；parser_gen.rs 59,846 行 → 59,328 行，sha256
  `e514eb64…`，TODO(adapt) 546 → 383（163 桩转正 + 16 门臂改写），
  可达静默桩 0，regen --check pg 字节一致；73 套件全绿（D-44 门禁口径
  `RUST_MIN_STACK=8388608`）。
### PP13 片 28（2026-12-14）：数据库 / 表空间 / 统计 / 维护族（PA8）

PA8 承接第七片：`CreatedbStmt` / `AlterDatabaseStmt`（含独立节点
`AlterDatabaseRefreshCollStmt`）/ `AlterDatabaseSetStmt` / `DropdbStmt` /
`CreateTableSpaceStmt` / `AlterTableSpaceOptionsStmt` /
`DropTableSpaceStmt` / `CreateStatsStmt` / `AlterStatsStmt` /
`ClusterStmt` / `ReindexStmt` / `CheckPointStmt` / `LoadStmt` /
`AlterSystemStmt` / `StatsElem` 严格按上游 `parsenodes.h` REL_16_16
全字段镜像直译；`stmt:` 门 14 臂改节点门。

- **DATABASE 族**：`CreatedbStmt{dbname, options}`（`opt_with`/`opt_equal`
  无 AST 痕迹 → canonical 省略；`createdb_opt_item` ×3——字符串值 = 裸
  `Node::String`（上游 makeString）、数值值 = `AConst`、`DEFAULT` = NULL；
  `createdb_opt_name` ×7——`CONNECTION LIMIT` 照录 "connection_limit"、
  五个关键字臂照录 kwlist 小写拼写、`IDENT` 裸名）；`ALTER DATABASE`
  四形态（options 同 CREATE 面 / `SET TABLESPACE` 单 DefElem——同 AST
  取专用形态 / `REFRESH COLLATION VERSION` 独立节点）；`ALTER DATABASE
  name SetResetClause` 复用第二十片 `VariableSetStmt` 面；`DropdbStmt`
  ×4（`FORCE` = `DefElem("force", NULL)`，无选项 = options NIL）。
- **TABLESPACE 族**：`CreateTableSpaceStmt`（`OptTableSpaceOwner` →
  RoleSpec/NULL；LOCATION 服务端路径镜像原样——PA8 讨论项；
  `opt_reloptions` 维持既有 `WITH storage parameters are not supported`
  拒绝——与 CREATE TABLE 共享规则）；`AlterTableSpaceOptionsStmt` ×2
  （SET|RESET reloptions 复用第二十一片 `reloptions` 直译）；
  `DropTableSpaceStmt` ×2。
- **STATISTICS 族**：`CreateStatsStmt` ×2（`stat_types` 经既有
  `opt_name_list`；`stxcomment` 语法无来源恒 NULL）；`stats_param` ×3 →
  新节点 `StatsElem{name, expr}`（canonical：列名裸写、纯函数应用
  裸形（`func_expr_windowless` 形态判定）、其余表达式带括号）；
  `AlterStatsStmt` ×2；`DROP [IF EXISTS] STATISTICS` ——
  `object_type_any_name` STATISTICS 臂产出 `ObjectType::StatisticExt`
  （DropStmt 两门白名单扩 STATISTICS，文案同步；SecLabel 白名单不含
  该对象——精确拒绝行为不变）。
- **维护族**：`CLUSTER` ×4（`relation`/`indexname` 缺省 = NULL；
  `opt_verbose` 与 `'(' VERBOSE ')'` 同 AST——有关系 canonical 统一
  括号形（`utility_option_sql` 承载，与 VACUUM/EXPLAIN 一致）、全库
  形态（无括号选项臂）取 `VERBOSE` 关键字短形；pre-8.3 `ON` 形态与
  `USING` 同节点 → canonical 取 `table USING index`；
  `cluster_index_specification` 空形态 `<str>` 空串承载 NULL）；
  `REINDEX` ×3 全形态（`ReindexObjectType` 判别值经 `<ival>`——
  INDEX/TABLE/DATABASE/SYSTEM 四臂 + SCHEMA 臂语法常量（专用辅助
  `reindex_schema`）；`CONCURRENTLY` = params 尾 `DefElem
  ("concurrently", NULL)`，canonical 按语法位置（目标关键字后、对象名
  前）还原；`opt_single_name` 空串承载 NULL——`REINDEX SYSTEM` 只渲染
  关键字）；`CHECKPOINT`（`Node::CheckPointStmt` 单元变体）；
  `LOAD file_name`；`ALTER SYSTEM SET|RESET`（`generic_set`/
  `generic_reset` 第二十片 `VariableSetStmt` 产物经本节点转正；
  `=` 与 `TO` 同 AST → canonical 取 TO）。
- **门与保留拒绝**：`stmt:` 门 14 臂改节点门 + `DropStmt`
  `object_type_any_name` 两门文案扩 STATISTICS；`CREATE TABLESPACE …
  WITH (reloptions)`（opt_reloptions 门）、`COMMENT ON`、`DROP ROLE`
  等既有保留拒绝不变。
- **帧槽与栈预算**：全部新译臂走 `actions.rs` 帧槽辅助（25 个新函数，
  含 `reindex_schema`/`cluster_verbose_params` 等形态特化辅助）；未新增
  union 成员（`<defelt>` createdb_opt_item·drop_option / `<selem>`
  stats_param / `<rolespec>` OptTableSpaceOwner 改指既有 `<node>` 通道，
  D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 17 变体全 Box）；
  帧探针 SELECT 2144 KiB（与片 27 基线 2100 KiB 同档，16 KiB 步进粒度
  内不可分辨）、本片新构探针：createdb（18 选项全展开）与 stats
  （20 参数 × 10 关系）各 2135–2144 KiB。
- 语料 1,396 条（1,352 checked + 44 gaps，+61）；golden
  `tests/pg_database_maint_pa8_roundtrip.rs`（11 用例 + 1 栈探针）；
  parser_gen.rs 59,328 行 → 59,404 行，sha256 `57263453…`，
  TODO(adapt) 383 → 319（64 桩转正 + 14 门臂改节点门 + 2 门文案扩），
  可达静默桩 0，regen --check pg 字节一致；73 套件全绿（D-44 门禁口径
  `RUST_MIN_STACK=8388608`）。

### PP13 片 29（2026-12-14）：服务端管理面（FDW / SERVER / USER MAPPING /
### IMPORT FOREIGN SCHEMA / SUBSCRIPTION / PUBLICATION / ALTER EXTENSION /
### OWNED 族，AST 镜像 PA8）

PA8 承接第八片：`CreateFdwStmt` / `AlterFdwStmt` /
`CreateForeignServerStmt` / `AlterForeignServerStmt` /
`CreateUserMappingStmt` / `AlterUserMappingStmt` / `DropUserMappingStmt` /
`ImportForeignSchemaStmt` / `ImportQual`（gram.y 私有容器镜像）/
`CreateSubscriptionStmt` / `AlterSubscriptionStmt` / `DropSubscriptionStmt` /
`CreatePublicationStmt` / `AlterPublicationStmt` / `PublicationObjSpec` /
`PublicationTable` / `AlterExtensionStmt` / `AlterExtensionContentsStmt` /
`DropOwnedStmt` / `ReassignOwnedStmt` 严格按上游 `parsenodes.h`
REL_16_16 全字段镜像直译；`stmt:` 门 17 臂改节点门。

- **generic option 族**（FDW/SERVER/USER MAPPING/IMPORT 共用）：
  `generic_option_elem`/`generic_option_name`/`generic_option_arg`
  （值 = 裸 `Node::String`，上游 makeString）/`generic_option_list` ×2/
  `alter_generic_options`/`alter_generic_option_list` ×2/
  `alter_generic_option_elem` ×4（SET/ADD 落 `DefElem.defaction`、
  `DROP k` = `makeDefElemExtended(NULL, k, NULL, DEFELEM_DROP, @2)`）；
  `create_generic_options` OPTIONS 臂由既有拒绝转直译（唯一未转正
  使用方 `CreateForeignTableStmt` 仍整句门拒绝）。
- **FDW 族**：`CreateFdwStmt{fdwname, func_options, options}` +
  `fdw_option` ×4（HANDLER/VALIDATOR handler_name → `Node::List` 载荷、
  NO HANDLER/VALIDATOR → arg NULL）+ `AlterFdwStmt` ×2（fdw_options
  独写形态 options = NIL，与 opt_fdw_options 空形态同 AST）。
- **SERVER 族**：`CreateForeignServerStmt` ×2（`opt_type`/
  `foreign_server_version`/`opt_foreign_server_version` ×5——`<str>`
  空串占位承载 NULL；`VERSION NULL` 与缺省同 `None`）+
  `AlterForeignServerStmt` ×3（`has_version` 承载 VERSION 书写痕迹，
  `VERSION NULL` 显式渲染）+ `DROP SERVER`（drop_type_name 臂 + 两门
  扩容，objects = name_list 裸 String）。
- **USER MAPPING 族**：CREATE/ALTER/DROP ×5（`auth_ident` 片 27 直译
  复用；`FOR USER` 与 `CURRENT_USER` 同 AST 取 `current_user`；
  DROP 无 behavior——上游同）。
- **IMPORT FOREIGN SCHEMA**：`ImportForeignSchemaStmt` + `ImportQual`
  容器（`%type <importqual>` 改走 `<node>` 通道）+
  `import_qualification_type` ×2（`FDW_IMPORT_SCHEMA_ALL/LIMIT_TO/
  EXCEPT` 判别值 0/1/2 经 `<ival>`）。
- **SUBSCRIPTION 族**：`CreateSubscriptionStmt`（WITH (opts) 走
  `opt_definition` 复用通道）+ `AlterSubscriptionStmt` 九形态
  （`AlterSubscriptionType` 八判别值镜像上游枚举序；ENABLE/DISABLE
  同 `Enabled` 节点、options = `[DefElem("enabled", Boolean, @1)]`
  上游同）+ `DROP SUBSCRIPTION` ×2（`opt_drop_behavior` 既有通道）。
- **PUBLICATION 族**：`CreatePublicationStmt` ×3 + `PublicationObjSpec`
  ×7 + `pub_obj_list` ×2 + **`preprocess_pubobj_list` 全语义镜像**
  （续接对象按前驱类型改写、TABLE 裸名转 `PublicationTable`
  （makeRangeVar inh = true）、schema 形态按 name/pubtable 精化；错误
  文案照录上游 ×5）+ `AlterPublicationStmt` ×4（AP_* 三判别值、
  SET definition 形态 action = None）+ `DROP PUBLICATION` 门放行；
  canonical 对象关键字前缀按 location 痕迹 + 列表位置还原（TABLE
  关键字臂 location = 0；CURRENT_SCHEMA 非首对象取裸形）。
- **ALTER EXTENSION 族**：`UPDATE [alter_extension_opt_list]` +
  `alter_extension_opt_item`（`DefElem("new_version", String, @1)`，
  canonical 单引号经 Sconst 保形）+ `AlterExtensionContentsStmt` ×13
  （`add_drop` char +1/-1 经 `<ival>`；object 形状上游同形——裸名/
  any_name/函数族 ObjectWithArgs/CAST 对/DOMAIN/TYPE/TRANSFORM 对/
  OpClass 族 `lcons(amname, any_name)`；臂内全走 7 个槽位辅助（字段级
  take）；冷对象 FOREIGN TABLE/CONVERSION 桩臂 helper 精确拒绝）；
  `CREATE/DROP EXTENSION` 维持既有门拒绝（不在本片范围）。
- **OWNED 族**：`DROP OWNED BY role_list [CASCADE|RESTRICT]` /
  `REASSIGN OWNED BY role_list TO RoleSpec`（`role_list` 片 27 通道）。
- **`opt_definition` 复用**：WITH 臂转直译（PUBLICATION/SUBSCRIPTION
  的 `WITH (opts)`）；约束五臂（UNIQUE/PRIMARY KEY 列级 + 表级/EXCLUDE）
  以上游同文案 `WITH storage parameters are not supported` 原位守门
  （既有拒绝面不变，表级三臂 span = WITH 子句全宽）。
- **TEXT SEARCH 族核验（片 25）**：CREATE/ALTER/DROP 四对象 +
  `AlterTSConfigurationStmt` 六形态均已在语料 1239–1249 行全覆盖，
  本片零新增。
- **门与保留拒绝**：`stmt:` 门 17 臂改节点门 + `drop_type_name` 两门
  扩 SERVER/FOREIGN DATA WRAPPER/PUBLICATION（文案同步）；`CREATE
  EXTENSION`、`CREATE FOREIGN TABLE`、`DROP EXTENSION`、约束 WITH
  (storage parameters) 等既有保留拒绝不变。
- **帧槽与栈预算**：全部新译臂走 `actions.rs` 帧槽辅助（约 40 个新
  函数，extension contents 七槽位函数字段级 take 消除臂内
  `core_YYSType` 暂存槽）；未新增 union 成员（`<defelt>` ×4/
  `<importqual>`/`<publicationobjectspec>` 改指既有 `<node>` 通道，
  D-42；`CoreYySType` 1,352 B/`Node` 216 B 不变，新增 20 变体全 Box）；
  帧探针 SELECT 基线 2160 → 2200 KiB（+40 KiB）、本片新构探针 fdw
  （8 option 全展开）与 pub（20 对象全展开）2200 KiB 同档通过。
- 语料 1,396 条（1,352 checked + 44 gaps）→ 1,485 条（1,436 checked +
  49 gaps，+84）；golden `tests/pg_serverside_pa8_roundtrip.rs`
  （17 用例 + 1 栈探针）；parser_gen.rs 59,404 行 → 59,675 行，
  sha256 `94a587e8…`，TODO(adapt) 319 → 226（93 桩转正 +
  `create_generic_options`/`opt_definition` 两拒绝臂转直译 + 约束五臂
  原位守门 + 17 门臂改节点门 + 2 门文案扩），可达静默桩 0，
  regen --check pg 字节一致；75 套件全绿（D-44 门禁口径
  `RUST_MIN_STACK=8388608`）。

### PP13 片 29.5（2026-12-14）：CoreYySType 大字段堆化（帧缩小工程，
### ARCH PA8 讨论项 6 落地：`Option<Box<T>>` / `Box<T>`，无 RC、无库内 arena）

`CoreYySType`（`src/dialect/pg/ast.rs`，`%union` 的 Rust 镜像）是按成员并排的
struct，每个值成员都放大每个 union 槽位与 fork `$N` 整 struct take 的 sret
暂存槽（dev -O0 下每处 `$N` 引用都在 `yyparse` 帧留一个 1,352 B 槽且互不复
用）——实测 2,521 条 regress 抽样的临界深语句在 libtest 2 MiB 线程栈溢出
（D-44）。本片把 11 个大字段堆化（风格同既有 `istmt`/`onconflict`/`with`/
`jqual` Box 先例），通道名/`%type` 声明不变（变的是 Rust 类型），上游指针
语义不变（`NULL` = `Option::None` / 堆上零值哨兵）：

- **逐字段实测（前 → 后，其余字段不动）**：`jexpr` JoinExpr 152 → 8（Box）、
  `range` RangeVar 136 → 8、`ielem` IndexElem 136 → 8、`windef`
  Option<WindowDef> 120 → 8（Option<Box>）、`typnam` TypeName 88 → 8、
  `infer` Option<InferClause> 64 → 8、`keyactions` KeyActions 64 → 8、
  `target` ResTarget 64 → 8、`alias` Option<Alias> 48 → 8、`sortby` SortBy
  40 → 8、`groupclause` GroupClause 32 → 8；**struct 合计 1,352 → 496 B
  （−856 B，2.73 倍缩小）**，对齐 8 不变；`node` 216/`list` 24/`str`
  `keyword` 24×2/`keyaction` 32/`selectlimit` 24/枚举与标量小字段维持值类型
  （任务口径：只动 CoreYySType 字段，不改 Node 变体与 ast.rs 其他结构）。
- **Ripple（改动处数）**：`gram_adapt.y` 动作臂 194 行（构造臂改
  `Box::<T>::default()` / `Box::new(...)`、消费臂 DerefMut 直取或 `*$N` /
  `.map(|b| *b)` 解引用移动、值语境尾部 `*` 包装；系统类型名构造 18 处、
  AST 值字段赋值 24 处、`Option<Box<T>>` 消费 14 处）；`actions.rs` 辅助
  161 行（`range_at`/`typnam_at`/`take_range`/`take_typnam`/
  `index_elem_options_with_opts`/`bit_with_length`/`bit_without_length`
  返回 `Box`，65 个调用点同步）；`parser_gen.rs` 重生成镜像 388 行；
  体积断言 golden 6 文件 1352 → 496（测试名 `union_and_node_sizes_unchanged`
  → `union_and_node_sizes_29_5`）。union 成员零新增（226 桩不变）。
- **帧探针前后对比（最小可用线程栈，16 KiB 步进实测）**：SELECT 基线
  2,200 → **1,216 KiB**；fdw/pub 2,200 → 1,216；30 层 ARRAY 2,093 → 1,328；
  20 参函数 1,999 → 1,232；触发器/RULE 2,041 → 1,216；grant/policy
  2,092 → 1,216；createdb/stats 2,135–2,144 → 1,216；opclass 2,048 → 1,216。
  片 24–29 全部 18 个探针最低 1,216–1,328 KiB（帧 ~1.2 MiB 量级，libtest
  2 MiB 恢复约 0.8 MiB 余量）。
- **D-44 后记（本片验收点）**：`tests/regress_align.rs` **不带
  `RUST_MIN_STACK` 直接跑绿**（2521 条 regress 抽样：双接受 830 / 本仓缺口
  149 / 双拒绝 37 / 硬错位 0）——此前在默认 2 MiB 线程栈溢出的 regress 深
  语句可解析，"默认 2 MiB 可跑"在片 29.5 后恢复为事实；D-44 的 8 MiB 门禁
  对当前语法面不再必要（语法面继续扩张时按每片帧探针口径重新评估）。
- **验证链**：`cargo check` 清零；全量门禁
  `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p
  dendro-parse --no-fail-fast'` **不带 `RUST_MIN_STACK`** 全绿（75 套件，
  796 通过 / 0 失败 / 10 ignored 探针）；语料零新增（`%type` 通道声明与
  规则形状不变，无新语法面）；parser_gen.rs 59,675 行不变，
  sha256 `94a587e8…` → `5e2c6632…`（动作臂文本变化），TODO(adapt) 226
  不变，可达静默桩 0，regen --check pg 字节一致；账本 §4.29 + §5。


### PP13 片 30（2026-12-14）：ALTER RENAME / SET SCHEMA / OWNER 全对象族
### （PA8：RenameStmt ×37 / AlterObjectSchemaStmt ×27 / AlterOwnerStmt ×24 臂全译）

三条大 ALTER 族收口（PA8「PG 支持即支持」的改名/挪 Schema/过户三大面）。
AST 镜像上游 `parsenodes.h` REL_16_16 全字段；不重复片 21（TABLE/VIEW/
INDEX/SEQUENCE/MATVIEW 关系 RENAME 与列/约束）、片 26（TRIGGER RENAME/
DEPENDS）、片 27（ROLE RENAME）的既有已译面——逐臂复核零缺漏后只补桩臂。

- **AST 扩容（`ast.rs`）**：`ObjectType` +5 变体（`ForeignTable`/
  `Conversion`/`DomConstraint`/`Rule`/`Attribute`）；`RenameStmt` 补上游
  `object`（`Box<Node>`）与 `behavior`（ATTRIBUTE 的
  `opt_drop_behavior`）两字段；新增 `AlterObjectSchemaStmt{object_type,
  relation, object, newschema, missing_ok}` 与 `AlterOwnerStmt{object_type,
  relation, object, newowner: RoleSpec}` 两节点族（Box 承载）。
- **字段分工（上游同）**：关系对象走 `relation`；宿主对象（TRIGGER/
  POLICY/RULE 与列形态）走 `relation`+`subname`；非关系对象走 `object`
  （makeString 单名 / any_name 列表 / `lcons(makeString(am), any_name)` /
  `ObjectWithArgs` 签名 / `NumericOnly` 大对象号）；DATABASE/SCHEMA/
  TABLESPACE/ROLE 走 `subname`。`ALTER TYPE … RENAME ATTRIBUTE` 的
  `relation` 复用 `range_var_from_any_name`（>3 段名上游同文案精确拒绝）。
- **翻译规模**：88 条 `TODO(adapt)` 桩臂转正（RenameStmt 37 +
  AlterObjectSchemaStmt 27 + AlterOwnerStmt 24）；`stmt:` 三门退役
  （`RenameStmt`/`AlterObjectSchemaStmt`/`AlterOwnerStmt` 全臂产出本族
  节点，门改直通成员，净减 3 臂）。
- **动作辅助**：19 个帧槽 helper（`rename_relation`/`rename_column`/
  `rename_object_args`/`rename_object_any_name`/`rename_object_string`/
  `rename_object_lcons`/`rename_subname`/`rename_rel_subname`/
  `rename_dom_constraint`/`rename_attribute`/`alter_obj_schema_{relation,
  args,any_name,string,lcons}`/`alter_owner_{node,any_name,string,lcons}`），
  全部字段级 take（D-41/D-42）；未新增 union 成员（既有
  `<node>`/`<list>`/`<str>`/`<range>`/`<dbehavior>` 通道全覆盖）。
- **canonical unparse**：`rename_sql` 重构四分支全形态还原（lcons 渲染
  `<name> USING <am>`、ROLE|USER|GROUP 同 AST 取 `ALTER ROLE`、POLICY/
  RULE 同 TRIGGER 书写序并还原 IF EXISTS、ATTRIBUTE 渲染 CASCADE、列
  形态保留 COLUMN 关键字）；新增 `alter_object_schema_sql`/
  `alter_owner_sql`（LARGE OBJECT 经 `numeric_only_sql`、OWNER 经
  `role_spec_sql`）。
- **保留拒绝面**：`ALTER OPERATOR … RENAME TO`/`ALTER ROLE … OWNER TO`/
  `ALTER TRIGGER … OWNER TO`（上游无语法面）、`ALTER INDEX … SET SCHEMA`
  （上游无该臂）、RENAME/SET SCHEMA 尾随 CASCADE（该二臂无
  opt_drop_behavior）、`ALTER TABLE|SEQUENCE … OWNER TO`（走
  `alter_table_cmds` 的 `AlterTableCmd`，`ALTER TABLE subcommand is not
  supported` 门保留）、FUNCTION|PROCEDURE|ROUTINE 的 DEPENDS ON
  EXTENSION（片 26 门保留）、`ALTER TYPE … SET (…)`（AlterTypeStmt 门
  保留）、`DROP CONVERSION`（object_type_any_name 冷桩臂，DropStmt 门
  保留）。
- **栈探针（16 KiB 步进，默认 2 MiB 口径）**：SELECT 基线 1216 →
  **1232 KiB**（+16 KiB 一步进档，88 新臂 + 19 helper 共享帧增量）；
  本片新构探针 7 项（rename 签名/lcons、schema lcons、owner any_name、
  rename 宿主、rename attribute、schema 关系 IF EXISTS）**全部与基线
  同档 1232 KiB**——默认 2 MiB 线程栈照常可用，无 RUST_MIN_STACK 需求。
- **验证链**：`tests/pg_alter_all_pa8_roundtrip.rs`（9 测试：三族全清单
  roundtrip + IF EXISTS 组合 + 非 canonical canonical 化 + 负例带 span +
  体积断言 496/216 B + 栈探针口）；既有 trigger/role 两 golden 的
  RenameStmt 门负例换仍拒绝形态；语料 +89 条（1,485 → 1,574，checked
  1,436 → 1,525，gaps 快照 49 不变）；parser_gen.rs 59,675 → 59,650 行
  （三门退役），sha256 `5e2c6632…` → `a1b71eef…`，TODO(adapt) 226 →
  **138**（−88），可达静默桩 0，`regen.sh --check pg` 字节一致；
  全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test
  -p dendro-parse --no-fail-fast'`（无 RUST_MIN_STACK）全绿；账本
  §4.30 + §5 + §6 #33。

### PP13 片 31（2026-12-15）：对象管理收尾（COMMENT ON / ROLE / DOMAIN /
### LANGUAGE / EXTENSION / FOREIGN TABLE / ALTER GROUP / ASSERTION /
### ALTER TYPE SET / DEPENDS / TABLESAMPLE，PA8）

PA8 剩余对象管理层收口（10 个族、72 条 `TODO(adapt)` 桩臂 + 1 条
`table_ref` 拒绝臂转直译）。AST 镜像上游 `parsenodes.h` REL_16_16 全字段；
上游未实现的 `CREATE ASSERTION` 按 PA8 AST 镜像口径建模（同名约束节点）。

- **AST 扩容（`ast.rs`）**：新增 10 节点族（全 Box；`Node` 216 B /
  `CoreYySType` 496 B 不变）——`CommentStmt{objtype, object, comment:
  Option<String>}`、`DropRoleStmt{roles, missing_ok}`、`CreateDomainStmt{
  domainname, type_name, constraints, coll_clause}`、`AlterDomainStmt{
  subtype('T'/'N'/'O'/'C'/'X'/'V'), type_name, name, def, behavior,
  missing_ok}`、`CreatePLangStmt{replace, plname, plhandler, plinline,
  plvalidator, pltrusted}`、`CreateExtensionStmt{extname, if_not_exists,
  options}`、`CreateForeignTableStmt{base: CreateStmt, servername,
  options}`、`CreateAssertionStmt{constraint}`（`ConstrType::Assertion`）、
  `AlterTypeStmt{type_name, options}`、`RangeTableSample{relation, method,
  args, repeatable, location}`；`CreateStmt.relkind` 字段 + `RELKIND_RELATION`
  (`'r'`)/`RELKIND_FOREIGN_TABLE` (`'f'`) 常量（外部表 base.relkind 按任务
  口径置 `'f'`）。
- **COMMENT ON 全对象族**：CommentStmt 18 臂 + `object_type_any_name`
  FOREIGN TABLE/CONVERSION + `object_type_name_on_any_name` RULE +
  `type_name_list` + `comment_text`（`<node>`：Sconst→String、NULL→Empty，
  动作归一 `Option<String>`）；对象名形态沿用上游（any_name List / 裸名
  String / TypeName / ObjectWithArgs / CONSTRAINT 与表挂对象 `lappend` /
  TRANSFORM 二元 List / OPCLASS·OPFAMILY `lcons(am, any_name)` / LARGE
  OBJECT NumericOnly / CAST 二元 List）；canonical 全对象型还原。
- **DROP ROLE/USER/GROUP**：6 臂 → `DropRoleStmt`，三关键字同 AST，
  canonical 取 `DROP ROLE`。
- **DOMAIN**：`CreateDomainStmt`（`SplitColQualList` 镜像，重复 COLLATE
  上游同文案 `multiple COLLATE clauses not allowed`）+ `AlterDomainStmt`
  七形态（SET/DROP DEFAULT、SET/DROP NOT NULL、ADD CONSTRAINT、DROP
  CONSTRAINT [IF EXISTS] [CASCADE]、VALIDATE CONSTRAINT）；canonical 固定
  `AS` + COLLATE 先于约束。
- **CREATE LANGUAGE / EXTENSION**：参数缺失 LANGUAGE → `CreateExtensionStmt`
  （if_not_exists = opt_or_replace，上游同）；HANDLER 形态 →
  `CreatePLangStmt`（opt_trusted/inline/validator 四辅助规则）；
  `CreateExtensionStmt` 选项 `schema`/`new_version`（裸 `Node::String`）/
  `cascade`（布尔 AConst），`FROM` 以上游同文案 `CREATE EXTENSION ... FROM
  is no longer supported` 精确拒绝；`%type <defelt> create_extension_opt_item`
  → `<node>`（D-42）。
- **CREATE FOREIGN TABLE**：4 臂 → `CreateForeignTableStmt`（普通/IF NOT
  EXISTS 与 `PARTITION OF` 两形态；base 镜像 CreateStmt 全字段，FDW options
  在节点 options，表元素复用 CREATE TABLE 渲染）；stmt 门改节点门。
- **ALTER GROUP / ALTER ROLE**：`ALTER GROUP RoleSpec add_drop USER
  role_list` 上游产出 `AlterRoleStmt{role, action±1, options=[DefElem(
  "rolemembers", List, @6)]}`；canonical 按 action=-1 / `DefElem.location`
  与首 RoleSpec 同位（@6）还原 `ALTER GROUP … {ADD|DROP} USER`，否则
  `ALTER ROLE … USER`。
- **CREATE ASSERTION**：`CreateAssertionStmt{constraint{contype=Assertion,
  conname=any_name 点分连接, raw_expr, deferrable/initdeferred/
  skip_validation/is_no_inherit, location=@1}}`；canonical CHECK + 属性。
- **ALTER TYPE SET / DEPENDS**：`AlterTypeStmt` 复用 operator_def_list；
  `AlterObjectDependsStmt` 补 FUNCTION/PROCEDURE/ROUTINE（ObjectWithArgs）
  与 MATERIALIZED VIEW/INDEX（RangeVar）+ 既有 TRIGGER 全形态 canonical。
- **TABLESAMPLE**：`RangeTableSample` + `table_ref` 组装（relation 带
  alias）；`opt_repeatable_clause` 空 = Empty；canonical
  `FROM rel TABLESAMPLE method (args…) [REPEATABLE (expr)]`。
- **保留拒绝面**：10 个 stmt 门改节点门（fallback 文案）；DropStmt 白名单
  不含 FOREIGN TABLE/CONVERSION（`DROP CONVERSION/FOREIGN TABLE` 文案/span
  不变）；SECURITY LABEL 白名单不变；`ALTER EXTENSION ADD|DROP` 经
  `alter_extension_contents_build` 维持冷对象拒绝；`CREATE CONVERSION`、
  `DROP TYPE`/`DROP DOMAIN`、`ALTER TABLE` 子命令、`XMLTABLE`、domain
  多 COLLATE、`CREATE EXTENSION ... FROM` 维持精确拒绝。
- **动作辅助**：29 public + 2 private 帧槽 helper（comment_* 9、drop_role、
  alter_group、create_domain + alter_domain_* 4、create_plang(_ext)、
  create_extension_stmt/opt_str/opt_cascade、create_foreign_table(+partition_of)、
  create_assertion、alter_type_stmt、alter_object_depends_{args,rel}、
  tablesample_clause、range_table_sample + comment_text_value/build），
  全部字段级 take/Box 构造；未新增 union 成员。
- **栈探针（PA9 帧恒定 64 KiB）**：`tests/pg_objects_final_pa8_roundtrip.rs`
  的 `select`/`comment`（20 条）/`domain`（20 约束）/`foreign`（20 列 +
  OPTIONS）/`tablesample`（20 实参 + REPEATABLE）在 `PROBE_KB=64` 全部通过
  （与 PA9 基线同档；默认 2 MiB 栈照常，无 RUST_MIN_STACK）。
- **验证链**：`tests/pg_objects_final_pa8_roundtrip.rs`（15 用例 + 1 ignored
  栈探针：全家族正例 + canonical 化 + 负例 span + 保留拒绝面 + 体积断言
  496/216 B）；既有 13 个测试文件的旧拒绝例改用仍拒绝形态（XMLTABLE /
  CREATE CONVERSION / DROP CONVERSION 等）；语料 1,574 → 1,658 条（+84），
  checked 1,525 → **1,614**（+89），gaps 49 → **44**（−5：旧 COMMENT ON
  ROLE/DROP ROLE/ALTER GROUP/CREATE FOREIGN TABLE/TABLESAMPLE 拒绝面转正）；
  parser_gen.rs 147,438 → **147,492 行**，sha256 `1182d0b6…` → **`01f57279…`**，
  `TODO(adapt)` 138 → **66**（−72），`yyerror(` 321 → 322，`regen.sh --check
  pg` 字节一致；全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1
  cargo test -p dendro-parse --no-fail-fast'` 77 套件全绿（820 通过 / 0 失败 /
  12 ignored；无 RUST_MIN_STACK）；账本 §4.31 + §5 + §6 #34。

### PP13 片 32（2026-12-15）：最终收尾（XMLTABLE / ALTER TABLE 剩余子命令与
### ALL IN TABLESPACE / CREATE CONVERSION / 内部 parser mode，PA8）

PA8「无静默桩」契约的最终达成点：**66 条 `TODO(adapt)` 清零**（57 条直译
构造 AST + 9 条内部 parser mode 转显式精确拒绝），另将 `table_ref` XMLTABLE
2 条旧拒绝臂与 `column_compression` 2 条旧拒绝臂转直译；生成物
`grep -c "TODO(adapt)" src/dialect/pg/parser_gen.rs` = **0**。

- **AST 扩容（`ast.rs`）**：4 个新节点族全 Box（`Node` 216 B /
  `CoreYySType` 496 B 不变，未新增 union 成员）——`RangeTableFunc{lateral,
  docexpr, rowexpr, namespaces, alias, columns, location}`、
  `RangeTableFuncCol{colname, type_name, is_for_ordinality, colexpr,
  coldefexpr, is_not_null, location}`、`AlterTableMoveAllStmt{
  orig_tablespacename, objtype, roles, new_tablespacename, nowait}`、
  `CreateConversionStmt{conversion_name, for_encoding_name,
  to_encoding_name, func_name, def}`；`AlterTableType` +23 变体
  （SetStatistics / SetOptions / ResetOptions / SetCompression /
  AddIdentity / DropIdentity / AlterColumnGenericOptions / AlterConstraint /
  DropOids / ClusterOn / DropCluster / SetLogged / SetUnLogged / AddInherit /
  DropInherit / AddOf / DropOf / ChangeOwner / SetAccessMethod /
  SetTableSpace / SetRelOptions / ResetRelOptions / GenericOptions）；
  `AlterTableCmd.num` / `newowner`（`Node::RoleSpec`）既有字段启用。
- **XMLTABLE 全族（17 桩 + `table_ref` 2 臂）**：`xmltable` 两形态 /
  `xmltable_column_list` / `xmltable_column_el` ×3 / `xmltable_column_option_list` /
  `xmltable_column_option_el` ×4 / `xml_namespace_list` / `xml_namespace_el` ×2；
  列选项逐项校验（重复 PATH/DEFAULT、NULL/NOT NULL 冲突、未知选项、保留名
  `__pg__is_not_null`，上游同文案）；`ResTarget` namespaces；`table_ref:
  [LATERAL] xmltable opt_alias_clause` 装配 lateral/alias。canonical
  `XMLTABLE([XMLNAMESPACES(ns…), ]row PASSING doc COLUMNS col…)`，列选项
  固定顺序 `PATH [DEFAULT] [NOT NULL]`（显式 NULL 省略，上游 AST 同口径）。
- **ALTER TABLE 剩余 25 个 `alter_table_cmd`**：SET STATISTICS（列名/列号
  形态 + `1..=32767` 校验）、SET/RESET reloptions（列级/表级）、SET COMPRESSION
  （同步转 `column_compression`/`ColumnDef.compression`）、ADD GENERATED …
  AS IDENTITY（Constraint identity options + location @5）、DROP IDENTITY
  [IF EXISTS]、ALTER COLUMN OPTIONS、ALTER CONSTRAINT（FOREIGN KEY +
  processCASbits，NOT VALID/NO INHERIT 上游同文案拒绝）、SET WITHOUT OIDS、
  CLUSTER ON、SET WITHOUT CLUSTER、SET LOGGED/UNLOGGED、INHERIT/NO INHERIT、
  OF/NOT OF（makeTypeNameFromNameList + @2）、OWNER TO RoleSpec、
  SET ACCESS METHOD、SET TABLESPACE、SET/RESET (reloptions)、OPTIONS (…)。
- **ALTER TABLE 宿主与 ALL IN TABLESPACE（14 臂）**：ALTER SEQUENCE/VIEW/
  MATERIALIZED VIEW/FOREIGN TABLE [IF EXISTS] 8 臂 → `AlterTableStmt`；
  ALTER TABLE|INDEX|MATERIALIZED VIEW ALL IN TABLESPACE 6 臂 → 上游
  `AlterTableMoveAllStmt`（orig_tablespacename / objtype / roles /
  new_tablespacename / nowait）；`stmt: AlterTableStmt` 门改
  `AlterTableStmt | AlterTableMoveAllStmt` 纯节点兜底。
- **CREATE CONVERSION**：1 臂 → `CreateConversionStmt`（def = opt_default）；
  `stmt: CreateConversionStmt` 改纯节点门。
- **内部 parser mode（9 臂）转显式精确拒绝**：`MODE_TYPE_NAME` →
  `type name parser mode is not supported`；`MODE_PLPGSQL_EXPR` /
  `PLpgSQL_Expr` → `PL/pgSQL expression parser mode is not supported`；
  `MODE_PLPGSQL_ASSIGN1..3` / `PLAssignStmt` / `plassign_target` ×2 →
  `PL/pgSQL assignment parser mode is not supported`；SQL 词法流不可达
  （调用方 API 层 parser mode 入口），新测试用自定义 `YyLexer` 直接进
  `parser_gen::yyparse` 断言消息与 span。
- **动作辅助 / unparse**：26 个 public 帧槽 helper + 1 个私有（XMLTABLE 族
  12 + ALTER 族 13 + create_conversion + 私有 target_at），全部字段级 take/Box；unparse
  新增 `range_table_func_sql`/`range_table_func_col_sql`/
  `alter_table_move_all_sql`/`create_conversion_sql`，`alter_table_sql` 扩
  SEQUENCE/VIEW/MATERIALIZED VIEW/FOREIGN TABLE，`alter_cmd_sql` 补齐 23 个
  新 subtype，`column_def_sql` 支持 `COMPRESSION`。
- **保留拒绝面**：`DROP TYPE`/`DROP DOMAIN`/`DROP CONVERSION`/`DROP FOREIGN
  TABLE`、表级 `WITH (reloptions)`、`OptParenthesizedSeqOptList` 非空、
  domain 多 COLLATE、`CREATE EXTENSION ... FROM`、`LIMIT #,#`、`row
  OVERLAPS` 等维持原精确拒绝；XMLTABLE 列选项校验负例带 span。
- **栈探针（PA9 帧恒定 64 KiB）**：`tests/pg_final32_pa8_roundtrip.rs` 的
  `select` / `xmltable`（20 列 + namespaces）/ `alter_table`（20 条 STATISTICS）/
  `alter_all`（20 角色）/ `conversion` 在 `PROBE_KB=64` 全部通过；32 KiB 下
  select/xmltable 溢出（与 PA9 基线同档）；默认 2 MiB 栈照常，无 RUST_MIN_STACK。
- **验证链**：`tests/pg_final32_pa8_roundtrip.rs`（9 用例 + 1 ignored 栈探针：
  XMLTABLE 全形态/负例 span/内部 mode 精确拒绝/ALTER 25 子命令/宿主与
  ALL IN TABLESPACE/CREATE CONVERSION/canonical 化/保留拒绝/体积隐含）；
  既有 15 个测试文件的旧拒绝例改用仍拒绝形态；语料新增 59 条（含 2 条旧
  XMLTABLE gap 转 checked）→ 1,717 条 / checked **1,675** / gaps **42**；
  parser_gen.rs 147,492 → **147,598 行**，sha256 `01f57279…` → **`bf17f162…`**，
  `TODO(adapt)` 66 → **0**（`yyerror(` 322 → **331**），`regen.sh --check pg`
  字节一致；全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1
  cargo test -p dendro-parse --no-fail-fast'` 78 套件全绿（828 通过 / 0 失败 /
  13 ignored；无 RUST_MIN_STACK）；账本 §4.32 + §5 + §6 #35。

### PA8 达成注记（2026-12-15，片 32）

PA8 自片 21/22 起以「PG 支持即支持、无静默桩」为契约逐片清零动作桩；片 32
为最终收尾——`parser_gen.rs` 中 `TODO(adapt)` 从片 31 后的 66 降到 **0**，
且 adapted 语法内亦无 `TODO(adapt)` 残留。最终口径：

1. **动作面**：所有带上游 C 动作的产生式均要么直译构造 AST（字段/位置/
   错误文案对齐 REL_16_16），要么 `yyerror + YYERROR` 显式拒绝；无条件
   `Node::Empty`/默认归并的静默路径。内部 parser mode 9 臂（SQL 文本不可达）
   以精确消息显式拒绝。`scripts/pg-stub-reach.py`/人工核对可达静默桩 = 0。
2. **AST 面**：新增节点族全部 `Box` 承载（`Node` 216 B、`CoreYySType`
   496 B 恒定），未新增 union 成员；`%type <defelt>` 等标签按 D-42 改指
   既有 `<node>` 通道。
3. **帧/栈面**：PA9 子函数化后帧恒定 **64 KiB**（本轮 5 个探针 64 KiB 全过，
   32 KiB 在深路径溢出），默认 2 MiB 线程栈可用，无 `RUST_MIN_STACK`。
4. **语料面**：`tests/corpus/pg_compat.txt` 1,717 条 / checked **1,675** /
   gaps **42**（`UPDATE_GAPS=1` 生成；含 2 条旧 XMLTABLE gap 转 checked）。
5. **门禁**：`regen.sh --check pg` 字节一致；全量门禁 78 套件全绿
   （828 通过 / 0 失败 / 13 ignored 栈探针）。

### PP13 片 33（2026-12-15）：DML/词法收尾（DEFAULT / 目标列 indirection /
### U& 字面量与 UESCAPE / TEMP CTAS·VIEW / 切分器，PA8）

第三十三片按 PP2+ regress 缺口画像（`DEFAULT` 55 / DML 目标列 indirection 47 /
`U&` 29 / CTAS·VIEW TEMP 4 / 块注释切分伪影 4）收口 DML 与词法层；
`TODO(adapt)` 维持 **0**（无桩增量，改写 9 条旧拒绝/动作臂），生成物
`parser_gen.rs` 147,598 → **147,495 行**，sha256 `bf17f162…` → **`d7cb91d4…`**，
`yyerror(` 331 → **320**。

- **`DEFAULT` → `SetToDefault`**：核对 REL_16_16 gram.y 仅 `a_expr: DEFAULT`
  一处（`b_expr`/`AexprConst` 无 DEFAULT 臂）；新增 `ast::SetToDefault{location}`
  （`Node::SetToDefault(Box<...>)`，`Node` 216 B / `CoreYySType` 496 B 不变）+
  `actions::set_to_default`；INSERT `VALUES (DEFAULT,…)`、UPDATE `SET col =
  DEFAULT`、行赋值 `SET (…, DEFAULT)`、`SELECT DEFAULT` 全通；canonical
  `DEFAULT`。
- **DML 目标列 indirection**：`insert_column_item` / `set_target` 的
  `ColId opt_indirection` 直译 → `ResTarget.indirection`（`actions::
  res_target_column`；`check_indirection` 仍报 `improper use of "*"` 锚
  `@1`）；移除 INSERT/UPDATE indirection 拒绝门。支持 `a[1]`/`a[1:5]`/
  `a[:3]`/`b[:2][:2]`/`f3.if1`/`f4[1].if2[1]` 与行赋值目标；
  canonical `target_column_sql` 在 INSERT 列清单与 UPDATE 赋值（含行赋值）
  共用。
- **U& 词法与 UESCAPE**：`PgLexer::next_token`/`finish_unicode_token` 实现
  parser.c base_yylex 归约——前瞻 `UESCAPE Sconst` 三 token 合一，
  `check_uescapechar` 拒绝十六进制/`+`/引号/空白，`str_udeescape` 镜像
  （默认 `\` 或 UESCAPE 字符；`\\`/`\XXXX`/`\+XXXXXX`/代理对；
  `\0` 与 `>0x10FFFF` → `invalid Unicode escape value`；未配对代理 →
  `invalid Unicode surrogate pair`；非法转义 → `invalid Unicode escape`），
  归约 `USCONST→SCONST`、`UIDENT→IDENT`（保大小写 + 63 字节截断）。错误 span：
  UESCAPE 第三 token 用其 token span；解码错误零宽锚 `token_start+3+in_offset`
  （parser.c scanner_errposition 单点）；E'' 的 `\u`/`\U` 同步补 `\0`/越界
  校验与 xeu `xeunicodefail` 区分。canonical unparse 输出**解码后的普通字符串/
  标识符**（上游 AST 只保留解码值；不保留 U& 原书写），测试对照 raw 输入与
  解码 canonical。
- **TEMP/UNLOGGED CTAS·VIEW**：重核 REL_16_16：`CREATE OptTemp VIEW`（含
  OR REPLACE / RECURSIVE）确实存在（片 14 前提有误）→ 转正；
  `ViewStmt.view.relpersistence`、`CreateTableAsStmt.into.rel.relpersistence`
  取 `OptTemp` `'p'/'t'/'u'`；`actions::view_stmt`/`recursive_view_stmt`
  （新增 persistence slot）/`create_table_as`；`execute_ctas` 同步放行
  `CREATE TEMP TABLE … AS EXECUTE`；canonical 输出 `TEMP`/`UNLOGGED`
  （TEMPORARY/LOCAL TEMP/GLOBAL TEMP 归一 TEMP）；MatView 仍仅 UNLOGGED/永久。
- **块注释与切分器**：`lexer.rs` 补 `xc_depth` 使块注释按 scan.l 嵌套
  （`/* a /* b */ c */` 一个注释）；`scripts/regress-sample.sh` 的
  `split_statements` 改块注释状态机（跨行嵌套、引号内不误判、注释期间不切分），
  加 `OUT`/`SQLDIR` 离线验证入口（默认路径不变）。离线用本地 PG16 regress
  文件跑至 `/tmp/pg_regress_sample_temp.json`：2,317 条、comments 文件 10→5
  行（伪影消失、0 gap）、硬错位 0、严格口径缺口 62（arrays 4/insert 3/join 1/
  strings 24/update 30；其中 U& 13 + E'' 8 为词法拒绝且文案对齐 PG，29 条
  update 为 psql 元命令切分残留，其余为已知显式拒绝）；committed
  `tests/corpus/pg_regress_sample.json` 未改（orchestrator 重生成）。
- **栈 / 测试 / 语料**：`tests/pg_dml_lex_pa8_roundtrip.rs`（14 用例 + 1
  ignored 探针，25+ 正例与负例 span）；`select`/`dml_lex` 栈探针 64 KiB 过
  （默认 2 MiB 线程栈照常，无 RUST_MIN_STACK）。既有 7 个测试文件旧拒绝断言
  改转正形态；语料 1,717 → **1,759** 条（+42 全 checked），checked 1,675 →
  **1,719**，gaps 42 → **40**（`INSERT INTO t (a[1]) VALUES (1)` 与
  `CREATE TEMP VIEW v3 AS SELECT 1` 旧 gap 转 checked）；`regen.sh --check pg`
  字节一致；全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1
  cargo test -p dendro-parse --no-fail-fast'` 79 套件全绿（842 通过 / 0 失败 /
  14 ignored）。

### PP13 片 35（2026-12-15）：`$N` 参数引用 `ParamRef`（PA8 regress 真缺口补漏）

- 背景：片 34 后对 56 条 regress 缺口逐条严谨再分类，发现 1 条真语法缺口
  （此前归碎片误判）——`prepare foo(bool) as … and $1`；追根为
  `c_expr: PARAM opt_indirection` 臂仍是未译拒绝桩（`c_expr form is not
  supported`），`$N` 参数引用整个未支持（`SELECT $1` 任何语境均拒）。
- 直译：新增 `ParamRef{number, location}` + `Node::ParamRef(Box)`；
  `makeNode(ParamRef)` + `@1` + 可选 `opt_indirection` 经
  `expr_with_indirection`（`A_Indirection` 包装，`check_indirection`
  同路）；unparse `expr_bare` 渲染 `$N`（canonical `$N` 原样，带
  indirection 按既有规则补括号 `($1)[1]`）。
- 验证：`SELECT $1`/`$1 + 1`/`$12`/`WHERE a = $1`/`COALESCE($1, FALSE)`/
  EXISTS 内 `$1`/PREPARE 原句全通；`SELECT $` 语法错误带 span；golden
  `tests/pg_paramref_pa8_roundtrip.rs`（6 用例 + 栈探针，PA9 帧恒定
  64 KiB）。语料 1,774→1,785 条（1,747 checked）；**regress 缺口
  56→55（真语法缺口 1→0）**；全量门禁 81 套件全绿（8G 内存上限纪律）。

### PP13 片 35.5（2026-12-15）：对齐机制升级——SQLSTATE/LOCATION 分类 + 双拒绝通过 + 错误消息对齐

- **旧机制缺陷**：分类器按 psql 文本正则 `syntax error at character` 判
  syntax-error，漏掉词法错误与 gram.y 动作拒绝（无该后缀）→ 归
  exec-error → "PG 拒绝且本仓拒绝"的双拒绝被记成"缺口"。
- **新机制**（`scripts/pg-oracle.sh` / `scripts/regress-sample.sh`）：
  psql `-v VERBOSITY=verbose` 提取 `ERROR: <sqlstate>: <message>` +
  `LOCATION: <fn>, <file>:<line>`（快照加 `sqlstate`/`location` 字段）：
  `syntax-error` = LOCATION 文件 ∈ {scan.l, gram.y, parser.c} 且非
  `plpgsql_yyerror`（不论 SQLSTATE——gram.y 动作 0A000/42939 等码同归）；
  `analyze-error` = 其余 42601（分析期/utility 校验，raw 语法有效）；
  `exec-error` = 其他 ERROR（含 plpgsql 体编译/运行期）；`ok` = 成功。
- **对齐判定**（`tests/pg_oracle_align.rs` / `tests/regress_align.rs`）：
  ① 本仓接受 + PG syntax-error = 硬错位失败；② **PG 拒绝 + 本仓拒绝 =
  通过（双拒绝）** + **错误消息对齐**（PG 核心消息剥 ` at or near …`/
  ` at character N`/` near …` 后缀须被本仓 message 包含；`syntax error`
  泛型前缀计 generic 豁免；非泛型不匹配失败）；③ analyze-error 本仓接受
  为正常；④ 其余本仓拒绝计缺口。
- **机制暴露并修复**：`CREATE ASSERTION`（上游 gram.y 自身 0A000
  “CREATE ASSERTION is not yet implemented”——撤销片 31 AST 镜像翻译，恢复
  同文案拒绝；语料 2 行移入 gaps、golden 负例化）；`MATCH PARTIAL` 消息
  对齐上游 `MATCH PARTIAL not yet implemented`。
- **终态**：regress 2,516 条——双接受 2,455 · 双拒绝 55（消息对齐
  **exact 55** / generic 0 / mismatch 0）· 分析层 6（接受 6）· **本仓
  缺口 0** · 硬错位 0；oracle 1,785 条——双接受 1,730 · 双拒绝 29
  （exact 22 / generic 7 / mismatch 0）· 分析层 15（接受 15）· 本仓缺口
  11（均为既有显式拒绝面）· 硬错位 0。语料 1,785（checked 1,745 +
  gaps 40）；`parser_gen.rs` 147,511 行 sha `7086634e…`；全量门禁 81
  套件全绿（8G 内存上限纪律）。

### PP13 片 35.6（2026-12-15）：allium 规格——PG 对齐行为契约 + conformance 测试

- `spec/pg-alignment.allium`（allium v3）：把 PG 对齐机制形式化——
  3 实体（OracleRow/ParseResultRow/MessageAlignment）、2 value
  （OracleStage：raw_syntax|analyze|exec|accepted；MessageOutcome：
  exact|generic|mismatch）、3 规则、6 不变式（NoHardMisalignment /
  DualRejectMessageAligned / SyntaxRejectHasEvidence /
  RejectedParseAttemptHasSpan / SyntaxRejectMessageRecorded /
  RejectedParseAttemptHasMessage）。
- CLI 校验：`allium check spec/pg-alignment.allium` 零诊断；`allium
  analyse` 零 findings；`allium plan` 派生 18 条义务。
- `tests/spec_pg_alignment.rs` 两层 conformance：① 名称级（spec 声明 ↔
  scripts/tests 机制标记：VERBOSITY=verbose/analyze-error/plpgsql_yyerror/
  scan.l/gram.y/msg_exact 等）；② 运行级（不变式在 committed 快照实时
  断言：4,301 行 / raw_syntax 84 条 = oracle 29 + regress 55 → 消息对齐
  exact 77 / generic 7 / mismatch 0；span/消息/sqlstate/location 证据完备）。
- 再次核验结论：**PG raw 对齐 0 硬错位；PG 拒绝 + 本仓拒绝的双拒绝
  84/84 消息对齐（77 逐字 + 7 泛型 syntax error）；本仓缺口 0（regress）**。

### PP13 片 34（2026-12-15）：regress 缺口收口微片（DROP TYPE/DOMAIN /
### 表级 WITH reloptions / VIEW WITH CHECK OPTION，PA8）

第三十四片按 2026-12-15 regress 快照剩余真实语法缺口收口；`TODO(adapt)`
维持 **0**（无桩增量，8 条旧拒绝臂转直译），`parser_gen.rs` 147,495 →
**147,498 行**，sha256 `d7cb91d4…` → **`febecca0…`**，`yyerror(` 320 → **314**。

- **DROP TYPE / DROP DOMAIN**：四臂 `DropStmt: DROP TYPE_P|DOMAIN_P
  [IF EXISTS] type_name_list opt_drop_behavior` 直译（`objects` 元素为
  `Node::TypeName`，`removeType = OBJECT_TYPE|OBJECT_DOMAIN`）；新增
  `actions::drop_stmt` 帧槽 helper；canonical `DROP TYPE …` / `DROP DOMAIN …`
  （`RESTRICT` 省略、`IF EXISTS`/多对象/`CASCADE` 还原）。
- **表级 WITH (reloptions)**：表级实际产生式为 `OptWith: WITH reloptions`
  （`CreateStmt` 五臂与 CTAS `create_as_target` 共享；非 `opt_reloptions`）。
  WITH 臂改 `$$ = $2`，复用片 21 `reloptions`/`reloption_elem` 落
  `CreateStmt.options`/`IntoClause.options`；canonical 在 `USING` 后、
  `ON COMMIT`/`TABLESPACE` 前输出 `WITH (k = v, …)`。共享
  `opt_reloptions`（INDEX/MATVIEW/VIEW/CREATE TABLESPACE）与约束级
  `opt_definition` 维持原拒绝；`ALTER TABLE SET/RESET (…)` 复核已由片 32
  支持。
- **VIEW WITH CHECK OPTION**：`opt_check_option` 四臂直译（上游枚举顺序
  `NO=0/LOCAL=1/CASCADED=2`；旧占位 1/2 反向值修正），`ViewStmt` 增
  `opts_slot`/`check_slot`；canonical CASCADED 归一 `WITH CHECK OPTION`、
  LOCAL 保留；recursive 两臂由 `recursive_view_stmt` 返回 Err，动作侧按
  `@opt_check_option` span 报 `WITH CHECK OPTION not supported on recursive
  views`。regress `CREATE VIEW upview … WHERE (select c > c1 FROM mintab)
  WITH CHECK OPTION` 诊断：拒因仅是 check option 门，WHERE 子查询既有
  `SubLink` 路径已支持，转正后全句往返同构。
- **`prepare foo(bool)`（join/1）核查**：快照语句完整（180 字节，含结尾
  `));`），非切分碎片；`$1` 换成 `TRUE` 后 PREPARE 带参数类型 + 多行
  JOIN/EXISTS 可完整解析。残留拒因为 `$1` 的 `c_expr: PARAM opt_indirection`
  （`ParamRef` 未建模）显式拒绝，属后续片候选；join/1 缺口保留。
- **验收**：新增 `tests/pg_drop_rest_pa8_roundtrip.rs`（7 用例 + 1 ignored
  栈探针；DROP TYPE/DOMAIN 各形态、表级/CTAS/OF/PARTITION WITH、bare/
  cascaded/local CHECK OPTION、regress WHERE 子查询视图、负例 span 与
  保留拒绝面）；既有 7 个测试文件更新旧拒绝断言；语料 1,759 → **1,774**
  条，checked 1,719 → **1,736**，gaps 40 → **38**（2 条旧 gap 转 checked）；
  临时 regress 副本缺口 **65 → 56（−9）**、硬错位 0；`regen.sh --check pg`
  字节一致；全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1
  cargo test -p dendro-parse --no-fail-fast'` **80 套件全绿（849 通过 /
  0 失败 / 15 ignored）**；PA9 帧恒定 64 KiB（drop_rest + select/dml_lex
  探针 64 KiB 过，默认 2 MiB 线程栈照常，无 RUST_MIN_STACK）。

### PP13 片 36（2026-12-15）：oracle 缺口 11 条逐族转正（PA8）

第三十六片把 oracle 快照剩余 11 条「PG raw 语法有效但本仓拒绝」缺口按族
转正（PG raw 语法接受 ⇒ 本仓接受），`TODO(adapt)` 维持 **0**（无桩增量，
14 条旧拒绝臂转直译 + 1 条上游对齐拒绝），`parser_gen.rs` 147,511 →
**147,453 行**，sha256 `7086634e…` → **`6f581821…`**，`yyerror(` 315 → **302**。

- **函数调用扩展**：`func_application` VARIADIC 两臂直译
  （`FuncCall.func_variadic`，`list_make1($4)`/`lappend($3,$6)`，
  `agg_order = $5/$7`）；`func_arg_expr` 命名实参 `COLON_EQUALS`/
  `EQUALS_GREATER` 两臂 → `NamedArgExpr{arg, name, argnumber=-1,
  location=@1}` + `Node::NamedArgExpr(Box)`（helper `named_arg_expr`；
  `func_expr` 既有 VARIADIC×WITHIN GROUP 冲突检查生效；通用类型修饰符
  字面量补 `type modifier cannot have parameter name` 零宽锚
  `arg->location`）；`opt_collate_clause` 共享规则直译
  （`CollateClause{arg: NULL→Empty, collname, location}`，helper
  `collate_clause`），`TableFuncElement`（函数表列定义 / CREATE TYPE /
  ALTER TYPE ADD ATTRIBUTE）与 `ALTER TABLE … ALTER COLUMN TYPE … COLLATE`、
  `ALTER TYPE … ALTER ATTRIBUTE … TYPE … COLLATE` 全通并落
  `ColumnDef.coll_clause`（canonical 位于类型后、`USING`/`CASCADE` 前）。
  canonical：VARIADIC 渲染末位实参前；命名实参统一 `=>`（`:=` 同 AST）。
- **IDENTITY 序列选项**：`OptParenthesizedSeqOptList` 直译 `$$ = $2`；
  `GENERATED … AS IDENTITY (START/INCREMENT/MINVALUE/MAXVALUE/CACHE/
  CYCLE/…)` 落 `Constraint.options`（helper `identity_constraint`，复用
  片 20 `SeqOptElem`）；`ALTER TABLE … ADD GENERATED … AS IDENTITY (…)`
  同面；canonical 复用 `seq_option_sql`（`START WITH`/`INCREMENT BY`
  归一短形）。
- **SECURITY LABEL 可达对象补齐**：复核 REL_16_16 语法可达集，白名单补齐
  `EXTENSION` / `FOREIGN TABLE` / `SUBSCRIPTION`（3 条缺口）与同族
  `CONVERSION` / `STATISTICS` / `PUBLICATION`；canonical 按 any_name/裸名
  形态还原；未知对象保留防御拒绝。
- **DROP RULE**：`object_type_name_on_any_name` 两门（含 IF EXISTS）放行
  `ObjectType::Rule`（门文案改为 `only DROP TRIGGER/POLICY/RULE …`），复用
  `drop_on_any_name` 构造 `DropStmt{OBJECT_RULE}`；canonical
  `DROP RULE [IF EXISTS] r ON tbl [CASCADE]`。
- **storage parameters**：`opt_reloptions` 直译 `$$ = $2`，共享面
  CREATE TABLESPACE / CREATE INDEX / CREATE VIEW / CREATE MATERIALIZED VIEW
  全部接通（`IndexStmt.options` canonical 位于 `NULLS NOT DISTINCT` 后、
  `TABLESPACE`/`WHERE` 前）；约束级 `opt_definition` 五臂（列级 + 表级
  UNIQUE/PK、EXCLUDE）守门移除，`Constraint.options` 直译（列级 helper
  `column_constraint_unique_pk` 同时填 `indexspace`），canonical 在约束尾部
  `USING INDEX TABLESPACE` 前渲染 `WITH (…)`；`AddIdentity` 选项同步渲染。
- **ALTER EXTENSION**：`alter_extension_contents_build` 解除 FOREIGN TABLE /
  CONVERSION 精确拒绝（仅 `Unknown` 防御拒绝），canonical 补关键字与
  any_name 形态（ADD/DROP 皆通）。
- **保留拒绝 / 验收**：未知类型防御分支、`DROP CONVERSION`（另一门）等
  既有显式拒绝维持；新增 `tests/pg_oracle_gaps_pa8_roundtrip.rs`（9 用例 +
  1 ignored 栈探针：11 条原句、各族正负例 span、AST 形状与 canonical）；
  12 个既有 golden 测试旧拒绝断言改为正例/仍拒绝面；语料 1,785 → **1,818**
  条（checked 1,745 → **1,789**，gaps 40 → **29**，11 条旧 gap 转 checked）；
  oracle 缺口 **11 → 0**、硬错位 0（对齐测试：双接受 1,741 / 双拒绝 29
  exact 22 generic 7 / 分析层 15 / 缺口 0）；regress 维持缺口 0、硬错位 0；
  `scripts/regen.sh --check pg` 字节一致；PA9 帧恒定 64 KiB（`oracle_gaps`
  探针 `PROBE_KB=64` 通过，默认 2 MiB 栈照常、无 `RUST_MIN_STACK`）；全量
  门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p
  dendro-parse --no-fail-fast'` 83 个测试目标（82 套件 + doc-tests）全绿
  （867 通过 / 0 失败 / 17 ignored）；账本 §4.37 + §5 + §6 #38。

### PA10 / PP14（2026-12-15）：统一 IR 发射通道——独立方言解析 → 标准/方言双通道（MLIR 风格）

方言解析保持完全分开（`dialect::{pg,my,slt}` 各自 grammar/AST），统一发射到
`dendro-ir` SSA：**IR 级通道词汇定义在 dendro-ir**（`src/channel.rs` @
`ca5d3bc`：`Dialect`/`Channel`/`channel_of_op`/`check_channel` +
`tests/channel.rs` 4 用例；parse 升 pin 并 re-export，不自行定义 IR 词汇；
补充 IR 定义一律先落 dendro-ir 再升 pin）。parse 侧共享
`lowering::channel::IrLowerer` 消费该定义，发射期强制 Op 已注册且命名空间/
portability 匹配通道——标准通道仅 `std.*`，方言通道仅对应 `<dialect>.*` 且
`Dialect(<name>)`；源 AST 字节偏移写入 `Operation.span`，收口统一 verify。
新增 `lowering::pg::parse_pg_to_ssa`（核心标准 SELECT 子集 → `std.*`；
`SELECT DISTINCT ON` → `pg.distinct_on`）与
`lowering::my::parse_my_to_ssa`（同标准 SELECT 子集 → `std.*`；
`INSERT … ON DUPLICATE KEY UPDATE` → `mysql.on_duplicate_key_update`），
范围外构造显式 `Unsupported` 带位置。`tests/unified_ir_channels.rs` 5 用例：
7 条标准 SQL 在 pg/my/slt 忽略 span 后 Module 逐项相等且无方言 Op 泄漏；
PG/MySQL 方言构件各落对应方言通道；跨通道/未注册 Op 被发射器拒绝；未支持
形态带位置报错。设计记录 `docs/ADR-unified-ir-channels.md`。

### PP15 加压（2026-12-15）：MySQL mysql-test regress 抽样 + allium 对齐契约

`scripts/mysql-regress-sample.sh`（docker MySQL 26.10.0 oracle 对官方
mysql-test/t 9 文件 `insert update delete union join having limit distinct
cast` 切分分类；支持 --delimiter/delimiter、heredoc、--/# 注释、mtr 控制行、
SQLDIR 离线）生成 `tests/corpus/my_regress_sample.json` **4,557 条**
（ok 3,533 / exec-error 987 / syntax-error 37；片 40 修正 `DELIMITER |` 客户端命令误判行为服务端 syntax-error，切分器同步大小写不敏感排除）。`tests/my_regress_align.rs`
对齐门禁（片 41 后终态）：双接受 **4,520**，双拒绝 37（generic 37 / exact 0 /
mismatch 0），**本仓缺口 0**，**硬错位 0**。
`spec/mysql-alignment.allium`（allium v3：3 实体/2 value/3 规则/7 不变式）
+ `tests/spec_mysql_alignment.rs`：`allium check`/`analyse` 零诊断/零 findings；
5,224 行 committed 快照 invariants 全绿（raw_syntax=72 / prepared=3 /
exact=0 / generic=72 / mismatch=0）。顺带修复 oracle/probe 脚本客户端字符集
（`--default-character-set=utf8mb4`），此前非 ASCII 标识符被误判 1064。
主线合并后全量门禁 95 个测试结果全绿（936 通过 / 0 失败 / 17 ignored，8G 上限）。

### PP16 SQLite 直连支持与对齐工作流（2026-12-16）

SQLite 通过 parse 库直接支持（无 wire 形式、不走网关）；参考 SQLite 3.50.4
与 Rust 复刻 Turso（`dfaca8d2570aacf935327057311bdd29a33f8789`）：

- **oracle 对齐**：`scripts/sqlite-oracle.sh`（SQLite 3.50.4 CLI，
  `sqlite-tools-linux-x64-3500400`）对 `sqlite_compat.txt` 分类 →
  `tests/corpus/sqlite_oracle.json` **2,234 条**（ok 613 / exec-error 1,617 /
  syntax-error 4）；`tests/sqlite_oracle_align.rs`：双接受 2,230 / 双拒绝 4
  （exact 4 / generic 0 / mismatch 0）/ **本仓缺口 0 / 硬错位 0**。
- **Turso regress 抽样**：`scripts/sqlite-regress-sample.sh` 抽取 Turso
  `sqlite/conformance/sqlite-sqltests` 9 文件
  （`insert update delete distinct create_table create_index cte views
  select/default`）setup/test 块 SQL（引号/注释/trigger `BEGIN…END` 感知切分）
  → `tests/corpus/sqlite_regress_sample.json` **2,397 条**（ok 858 /
  exec-error 1,536 / syntax-error 3）；`tests/sqlite_regress_align.rs`：双接受
  2,394 / 双拒绝 3（exact 3 / mismatch 0）/ **本仓缺口 0 / 硬错位 0**。
- **行为契约**：`spec/sqlite-alignment.allium`（allium v3：3 实体/2 value/
  3 规则/5 不变式；`allium check`/`analyse` 零诊断）+ `tests/spec_sqlite_alignment.rs`
  （名称级+机制标记+4,631 行快照 invariants：raw_syntax=7 / exact=7 /
  generic=0 / mismatch=0 全绿）。
- **直连 API**：`src/sqlite.rs` 顶层门面（`parse`/`unparse`/`unparse_batch`/
  `parse_sqlite_to_ssa`/`parse_sqlite_to_ssa_with_meta`；无 wire/gateway 依赖）
  + `docs/SQLITE-DIRECT.md` + `tests/sqlite_direct_api.rs` 4 用例；README 说明。
  工作区扫描唯一跨 crate 消费方为 dendro-gate（网关路径，按「不走网关」不把
  SQLite 接入 wire；外部/新消费方直接依赖 `dendro_parse::sqlite`）。
- **生成器**：`docs/ADR-sqlite-lemon-rust.md` 评估——保持上游 C `lemon.c`
  仅作 regen 期生成器（表与上游逐值同构、运行期纯 Rust、无 C/sqlite3 依赖）；
  Rust 复刻 lemon（~6k 行 C）为 regen 环境禁 C 时的有条件未来项；否决直接换
  lemon-rs/Turso 解析器。`regen -- sqlite --check` + `scripts/regen.sh --check slt`
  字节级校验通过（187 终端 / 323 符号 / 583 状态 / 409 规则 / 0 冲突）。
- SQLite 全套测试（`corpus_slt` / `sqlite_oracle` / `sqlite_lowering` /
  `sqlite_fuzz` / `roundtrip` / 直连+对齐+spec）全绿；主线合并后全量门禁
  94 个测试结果全绿（918 通过 / 0 失败 / 17 ignored，8G 内存上限纪律）；
  账本 TODO PP16。

### PP17 Phase-1 SQL e2e 重构：trivia + 关系算子/emit 对拍（2026-12-17）

- **trivia 捕获**：`Comment { span, kind, text }`（`line_dash`/`line_hash`/
  `block`/`hint_block`）侧车；PG 嵌套 block 合一、MySQL `/*+ ... */` 为
  optimizer hint、SQLite 注释均记录；旧 `parse()` AST 保持逐项不变。
- **IR 编码**：内部注释按有效 start 锚定并包装为类型保持 `std.comment`；
  MySQL hint 走 `mysql.optimizer_hint` 方言节点；leading/trailing 根包装
  保序；IR 不保存整串原始 SQL。未支持构造返回带 span 的显式错误。
- **关系算子迁移**：lowering 全面使用 `std.field`/`std.arith`/`std.compare`/
  `std.logic`/`std.concat`/`std.not`/`std.neg`/`std.pos`/`std.bool_literal`、
  region `std.cte`、`std.setop.kind` 等；`dendro-ir` 补注册
  `std.comment`/`std.neg`/`std.pos`（55 ops）。
- **e2e 门禁（消费端 dendro-gate）**：9 份语料报告 `silent_loss=0`
  （PG oracle/regress 172+360 supported；MySQL 161+327；SQLite 436+453；
  SLT oracle 5；SLT DuckDB smoke 156 中 11 supported/49 explicit/96 parse
  boundary；SQLite superset smoke 45 中 3 supported/42 explicit）。
- **验证**：parse 全量套件、trivia 5 例、unified channels、sqlite_lowering
  零失败；dendro-gate 全量套件与 e2e 报告校验通过（8G 内存上限）。
- **遗留边界**：仅核心已登记子集可重构；其余构造均显式 Unsupported/
  parse_error（DDL、一般 DML、子查询/窗口等），不静默丢弃。

### PP18 SLT(Duck) DuckDB parse-tree bridge（2026-12-17）

- **依赖 pump**：pin dendro-ir `684b653`（duckdb.* ops）；新增
  `dendro-peg-rust-parser@27dbd1b`（parse tree API）。
- **入口**：`dialect::duckdb::{parse_tree, parse_tree_with_trivia, scan_comments,
  is_keyword_word}` 支持 DuckDB/SQLite profile；注释扫描含嵌套 block、`/*+`
  hint、字符串/引号标识符/dollar-quote 跳过。
- **lowering**：`lowering::duckdb::parse_duckdb_to_ssa` 优先 SQLite 语义 lowering
  （std.*），否则 DuckDB parse tree → `duckdb.rule`/`duckdb.token`/`duckdb.option`
  feature/`duckdb.trivia`（before_token anchor），SQLite profile tree fallback；
  全部模块 `dendro_ir::verify`。
- **测试**：`tests/duckdb_lowering.rs` 7 例全绿；DuckDB feature smoke 156/156
  lower+verify；parse 全量套件零失败。
- **e2e（gate 消费）**：DuckDB smoke 156/156、SQLite-superset smoke 45/45、
  slt_oracle 227/274 supported（47 parse_error 显式：截断快照或 dendro 扩展
  管理语法，不在 vendor DuckDB/SQLite grammar），全部 silent_loss=0；
  target oracle 语义对比 DuckDB 16/16 + SQLite 5/5。

### PP19 全量 e2e 还原与编码风格 IR（2026-12-17）

- **策略 enum**：`E2eStrategy::{Byte2Byte,Structural,Result}` 由 `parse_ir` 选择；
  byte2byte 附加 `std.encoding_style` 结构化 chunk，structural/result 不附加
  style IR 并使用 canonical emit。
- **fallback**：semantic lowering 不支持的 parser-accepted 语句落
  `std.syntax_node`/`std.syntax_token` 结构化语法树，全部 parser-accepted 行
  都进入统一 IR（byte2byte `explicit_unsupported=0`）。
- **nanopass**：`strip_encoding_style` 单步删除 style op/值并 compact arena，
  verify 保留语义/结构 root。
- **全量门禁**：9 份语料（PG/MySQL/SQLite/SLT(Duck)）共 14,631 行；byte2byte
  supported=total-parse_error，emitted=supported，explicit_unsupported=0，
  silent_loss=0；目标 CLI oracle DuckDB 16/16 + SQLite 5/5。
- **规范**：`spec/parse-e2e.allium` 与 dendro-ir `spec/e2e-restore.allium`
  `allium check/analyse` 零诊断/零 findings。
- **架构边界**：解析/lowering/emit/e2e/oracle 全部在 dendro-parse；
  dendro-gate 仅 wire PG/MySQL，已移除 DuckDB/SQLite 直连与相关测试/报告。

### PP20 Phase 2 结构对齐与 egg 暂缓（2026-12-17）

- `restore::structural_align(sql, source, target)` 固化
  `orig sql -> ir_A -> target sql -> ir_B // ir_A == ir_B`（忽略 span、
  style-free、target SQL 由 IR 生成非 raw replay）。
- structural 全量 9 份语料报告（14,631 行）提交在 `reports/e2e/structural/`：
  parser-accepted 行全部 supported，`explicit_unsupported=0`、
  `silent_loss=0`；`tests/e2e_reports.rs` 同时校验 byte2byte 与 structural。
- 跨目标方言标准子集（PG/MySQL/SQLite/DuckDB 任意对）在
  `tests/structural_alignment.rs` 中 `ir_A == ir_B` 全绿。
- Phase 3（结果等价/egg）暂缓：缺数据库统计信息引入/版本机制；未引入 egg，
  `Result` 为 style-free canonical scaffold，Allium 记录 Phase3EgraphReadiness。
