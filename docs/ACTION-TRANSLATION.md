# PG 动作直译账本（PP10b）

> 范围：`grammar/pg/adapted/gram_adapt.y` → fork bison `-L rust` →
> `src/dialect/pg/parser_gen.rs` 的 **C 动作 → Rust 动作** 逐条直译。
> 上游锁定 PG `REL_16_16`（见 `grammar/upstreams.tsv`）。
> **第三十六片（oracle 缺口 11 条逐族转正）账本更新时间：2026-12-15**：
> `func_application` VARIADIC 两臂 + `func_arg_expr` 命名实参两臂
> （`NamedArgExpr{arg, name, argnumber=-1, location}`）；
> `opt_collate_clause` 直译（`TableFuncElement` / `ALTER TABLE … ALTER
> COLUMN TYPE … COLLATE` / `ALTER TYPE … ALTER ATTRIBUTE … TYPE … COLLATE`）；
> `OptParenthesizedSeqOptList` 直译（`Constraint.options` 序列选项 +
> `ADD GENERATED … AS IDENTITY (…)`）；`SECURITY LABEL` 可达对象补齐 6 族；
> `DROP RULE … ON …`；`opt_reloptions`（TABLESPACE/INDEX/VIEW/MatView）与
> 约束级 `opt_definition`（UNIQUE/PK/EXCLUDE 五臂）直译；
> `ALTER EXTENSION` FOREIGN TABLE/CONVERSION。`parser_gen.rs` 147,511 →
> **147,453 行**，sha256 `7086634e…` → **`6f581821…`**，`TODO(adapt)` 维持
> **0**（`yyerror(` 315 → **302**，净 −13）；语料 1,785 → **1,818** 条
> （checked 1,745 → **1,789**，gaps 40 → **29**）；oracle 缺口 **11 → 0**、
> 硬错位 0；全量门禁 **83 测试目标全绿（82 套件 + doc-tests；867 通过 /
> 0 失败 / 17 ignored）**；PA9 帧恒定 64 KiB（`oracle_gaps` 探针
> `PROBE_KB=64` 通过）。详见 §4.37、§5、§6 #38、PROGRESS P1/PP13 片 36。
> **第三十四片（regress 缺口收口微片）账本更新时间：2026-12-15**：
> `DropStmt: DROP TYPE_P|DOMAIN_P [IF EXISTS] type_name_list [CASCADE|RESTRICT]`
> 四臂直译（`objects` 元素为 `Node::TypeName`，`removeType = OBJECT_TYPE |
> OBJECT_DOMAIN`）；表级 `OptWith: WITH reloptions` 直译（`CreateStmt.options`
> 与 CTAS `IntoClause.options`，复用片 21 `reloptions`/`reloption_elem`）；
> `opt_check_option` 直译（`ViewStmt.withCheckOption`：`NO=0/LOCAL=1/
> CASCADED=2`，`WITH CASCADED CHECK OPTION` canonical 归一 `WITH CHECK
> OPTION`；recursive 视图按上游专属文案 `WITH CHECK OPTION not supported on
> recursive views` 拒绝）。`parser_gen.rs` 147,495 → **147,498 行**，sha256
> `d7cb91d4…` → **`febecca0…`**，`TODO(adapt)` 维持 **0**（`yyerror(` 320 →
> **314**）；语料 1,759 → **1,774** 条（checked 1,719 → **1,736**，gaps 40 →
> **38**）；committed regress 快照 2,516 条/65 缺口临时实测 **56（−9）**、硬
> 错位 0（committed 未改，orchestrator 重生成）；全量门禁 **80 套件全绿
> （849 通过 / 0 失败 / 15 ignored）**；PA9 帧恒定 64 KiB（新增 `drop_rest`
> 探针 + select/dml_lex 复跑 `PROBE_KB=64` 全过）。详见 §4.34、§5、§6 #37、
> PROGRESS P1/PP13 片 34。
>
> **第三十三片（DML/词法收尾）账本更新时间：2026-12-15**：
> `a_expr: DEFAULT` → `SetToDefault{location}`（`Node::SetToDefault`）；
> `insert_column_item` / `set_target` 的 `opt_indirection` 直译
> （`ResTarget.indirection`，复用片 22 `A_Indices` 基础）；词法器/`base_yylex`
> 补齐 `U&'…'`/`U&"…"` 解码（`str_udeescape` 镜像、默认 `\` 与 UESCAPE
> 字符、代理对、精确错误文案/span，归约 `USCONST→SCONST`/`UIDENT→IDENT`）；
> `CREATE [TEMP|UNLOGGED] TABLE … AS SELECT|EXECUTE` 与 `CREATE [OR REPLACE]
> [TEMP|UNLOGGED] [RECURSIVE] VIEW` 的 `OptTemp` 转正（REL_16_16 确认
> `CREATE OptTemp VIEW` 存在）；块注释按 scan.l 嵌套 + `scripts/regress-sample.sh`
> 块注释切分状态机（含离线 `SQLDIR`/`OUT` 验证入口）。`parser_gen.rs`
> 147,598 → **147,495 行**，sha256 `bf17f162…` → **`d7cb91d4…`**，
> `TODO(adapt)` 维持 **0**（`yyerror(` 331 → **320**）；语料 1,717 → **1,759**
> 条（checked 1,675 → **1,719**，gaps 42 → **40**）；全量门禁 79 套件全绿
> （842 通过 / 0 失败 / 14 ignored）；PA9 帧恒定 64 KiB（select/dml_lex
> 栈探针 `PROBE_KB=64` 全过，默认 2 MiB 线程栈照常、无 `RUST_MIN_STACK`）。
> 详见 §4.33、§5、§6 #36、PROGRESS P1/PP13 片 33。
>
> **第三十二片（最终收尾）账本更新时间：2026-12-15 — `TODO(adapt)` = 0（桩 0 达成）**：
> XMLTABLE 全族（17 臂 + `table_ref` 2 臂）/ ALTER TABLE 剩余 25 个子命令 /
> `ALTER TABLE|INDEX|MATERIALIZED VIEW ALL IN TABLESPACE`（`AlterTableMoveAllStmt`）/
> `ALTER SEQUENCE|VIEW|MATERIALIZED VIEW|FOREIGN TABLE` 宿主形态 /
> `CREATE CONVERSION` 全部直译；内部 parser mode 9 臂（`MODE_TYPE_NAME` /
> `MODE_PLPGSQL_EXPR` / `MODE_PLPGSQL_ASSIGN1..3` / `PLpgSQL_Expr` /
> `PLAssignStmt` / `plassign_target` ×2）转显式精确拒绝。`parser_gen.rs`
> 147,492 → **147,598 行**，sha256 `01f57279…` → **`bf17f162…`**，
> `TODO(adapt)` 66 → **0**（`yyerror(` 322 → **331**）；语料 1,658 → **1,717**
> 条（checked 1,614 → **1,675**，gaps 44 → **42**）；全量门禁 78 套件全绿
> （828 通过 / 0 失败 / 13 ignored）；PA9 帧恒定 64 KiB（select/xmltable/
> alter_table/alter_all/conversion 栈探针在 `PROBE_KB=64` 全过，默认 2 MiB
> 线程栈照常、无 `RUST_MIN_STACK`）。详见 §4.32、§5、§6 #35、PROGRESS
> P1/PP13 片 32 与 PA8 达成注记。
>
> 上一片账本（2026-12-14，第二十九片：服务端管理面（AST 镜像，PA8）——
> FDW 族（`CREATE FOREIGN DATA WRAPPER name [opt_fdw_options]
> [OPTIONS (…)]`（`CreateFdwStmt` + `fdw_option` ×4 HANDLER/VALIDATOR +
> `fdw_options`/`opt_fdw_options`、`ALTER FOREIGN DATA WRAPPER`
> （`AlterFdwStmt` 两形态——`fdw_options` 独写形态 options = NIL）+
> generic option 选项族 ×12（`generic_option_list`/`alter_generic_options`/
> `alter_generic_option_elem` ×4（SET/ADD 前缀落 `DefElem.defaction`、
> `DROP k` = `makeDefElemExtended(NULL, k, NULL, DEFELEM_DROP, @2)`）——
> `create_generic_options` 的 OPTIONS 臂由既有拒绝转直译））、
> SERVER 族（`CREATE [IF NOT EXISTS] SERVER name [TYPE 't'] [VERSION 'v'|
> VERSION NULL] FOREIGN DATA WRAPPER fdw [OPTIONS (…)]`
> （`CreateForeignServerStmt` + `opt_type`/`foreign_server_version`/
> `opt_foreign_server_version`——`<str>` 空串占位承载 NULL）、
> `ALTER SERVER`（`AlterForeignServerStmt` 三形态，`has_version` 承载
> VERSION 书写痕迹）、`DROP SERVER`（`drop_type_name` SERVER 臂 +
> `DropStmt` 两门扩容））、USER MAPPING 族（`CREATE|ALTER|DROP USER
> MAPPING [IF [NOT] EXISTS] FOR auth_ident SERVER name [OPTIONS (…)]`
> ×5——`auth_ident` 已直译（RoleSpec 直传/USER → CurrentUser））、
> `IMPORT FOREIGN SCHEMA`（`ImportForeignSchemaStmt` + gram.y 私有容器
> `ImportQual` 镜像为 Node 变体 + `import_qualification(_type)`
> FDW_IMPORT_SCHEMA_* 判别值经 `<ival>` 通道）、
> SUBSCRIPTION 族（`CREATE SUBSCRIPTION`（`opt_definition` 复用通道承载
> WITH (opts)）+ `ALTER SUBSCRIPTION` 九形态（`AlterSubscriptionType`
> 八判别值——ENABLE/DISABLE 同 `Enabled` 节点、options = `enabled` 布尔
> `DefElem`，上游同）+ `DROP SUBSCRIPTION [IF EXISTS] [CASCADE]`）、
> PUBLICATION 族（`CREATE PUBLICATION` 三形态 + `PublicationObjSpec` ×7
> + `pub_obj_list`——`preprocess_pubobj_list` 全语义镜像（续接对象按前驱
> 类型改写、裸名转 `PublicationTable`（makeRangeVar inh = true）、schema
> 形态按 name/pubtable 精化 + 上游同文案校验×3）、`AlterPublicationStmt`
> ×4（AP_* 三形态 + SET definition 形态 action = None）+ `DROP PUBLICATION`
> 门放行）、ALTER EXTENSION 族（`ALTER EXTENSION name UPDATE
> [alter_extension_opt_list]`（`AlterExtensionStmt`）+ `ADD|DROP` 十三对象
> 形态（`AlterExtensionContentsStmt`——`add_drop` 的 char +1/-1 经 `<ival>`
> 通道；object 形状上游同形：裸名/any_name/函数族 `ObjectWithArgs`/CAST 对/
> DOMAIN/TRANSFORM 对/OpClass 族 `lcons(amname, any_name)`/TYPE；冷对象
> FOREIGN TABLE/CONVERSION 桩臂经 helper 精确拒绝））、
> `DROP OWNED BY role_list [CASCADE|RESTRICT]`（`DropOwnedStmt`）、
> `REASSIGN OWNED BY role_list TO RoleSpec`（`ReassignOwnedStmt`）；
> `opt_definition` WITH 臂转直译（PUBLICATION/SUBSCRIPTION 的 WITH (opts)
> 复用通道）——约束侧（UNIQUE/PRIMARY KEY/EXCLUDE 五臂）以上游同文案
> `WITH storage parameters are not supported` 原位守门；TEXT SEARCH 族
> （片 25）核验全覆盖（`AlterTSConfigurationStmt` 六形态 + CREATE/ALTER/
> DROP PARSER/DICTIONARY/TEMPLATE/CONFIGURATION 均在语料 1239–1249 行）；
> `stmt:` 门 17 臂改节点门 + `drop_type_name` DropStmt 两门扩
> SERVER/FOREIGN DATA WRAPPER/PUBLICATION；canonical unparse 按
> preprocess 后形状还原 `TABLE`/`TABLES IN SCHEMA`/`CURRENT_SCHEMA`
> 关键字前缀（location 痕迹 + 列表位置规则）、`FOR USER`→`current_user`、
> `CREATE SERVER` 的 VERSION NULL 归一省略而 `ALTER SERVER` 显式渲染；
> 语料 1,396 条 → 1,485 条（1,436 checked + 49 gaps，+84 checked）；
> golden `tests/pg_serverside_pa8_roundtrip.rs`（17 用例 + 1 栈探针）；
> parser_gen.rs 59,404 行 → 59,675 行，sha256 `94a587e8…`，TODO(adapt)
> 319 → 226（93 桩转正 + 26 既有臂原位改写），yyerror( 298 → 323，
> 可达静默桩 0，regen --check pg 字节一致；帧探针 SELECT 基线
> 2160 → 2200 KiB（+40 KiB；FDW/PUB 全展开探针同档 2200 KiB 通过）；
> 75 套件全绿（D-44 门禁口径 `RUST_MIN_STACK=8388608`）；文档 §4.28 +
> §5 + §6 #32 + PROGRESS P1/PP13 片29）。
> 上一片：第二十七片：角色/权限/安全族（PA8）——
> `CREATE ROLE|USER|GROUP`（`CreateRoleStmt{stmt_type, role, options}` ×3 +
> `RoleId`（保留角色名上游同文案拒绝）+ `OptRoleList`/`AlterOptRoleList` ×4 +
> `CreateOptRoleElem`/`AlterOptRoleElem` ×15（superuser 族 12 路分发 +
> `NOINHERIT` 特例 + password 族/CONNECTION LIMIT/VALID UNTIL/USER/ADMIN/
> ROLE/IN ROLE/IN GROUP/SYSID——options 镜像 `makeDefElem`
> "superuser"/"createrole"/"isreplication"/"createdb"/"canlogin"/"bypassrls"/
> "inherit"/"connectionlimit"/"validUntil"/"password"/"rolemembers"/
> "addroleto"/"adminmembers"/"sysid"）、`ALTER ROLE|USER` ×2 +
> `opt_in_database` ×2 + `AlterRoleSetStmt` ×4（`SetResetClause` ×2 复用
> 既有 `VariableSetStmt` 面）、`ALTER ROLE|USER|GROUP … RENAME TO` ×3
> （`RenameStmt{OBJECT_ROLE}`，三形态同 AST——canonical 取 `ALTER ROLE`）、
> `GRANT/REVOKE`（`GrantStmt` ×1 + `RevokeStmt` ×2 + `privileges` ×5 +
> `privilege_list` ×2 + `privilege` ×5 + `privilege_target` ×21 +
> `grantee_list`/`grantee` ×4 + `opt_grant_grant_option` ×2 +
> `opt_granted_by` ×2）、`GRANT/REVOKE role`（`GrantRoleStmt`/`RevokeRoleStmt`
> ×4 + `grant_role_opt_list`/`grant_role_opt`/`grant_role_opt_value` ×6 +
> `role_list` ×2——上游 `granted_roles` 承载 `privilege_list` 产物
> （元素 `AccessPriv`，角色名在 `priv_name`），镜像照录）、
> `ALTER DEFAULT PRIVILEGES`（`AlterDefaultPrivilegesStmt` +
> `DefACLOptionList`/`DefACLOption` ×5 + `DefACLAction` ×3 →
> `GrantStmt{ACL_TARGET_DEFAULTS, objects = NIL}` + `defacl_privilege_target`
> ×6——上游 ROUTINES 与 FUNCTIONS 同映射 OBJECT_FUNCTION）、
> `CREATE/ALTER POLICY`（`CreatePolicyStmt`/`AlterPolicyStmt` +
> `RowSecurityDefaultPermissive`/`DefaultForCmd`/`DefaultToRole`/
> `OptionalToRole`/`OptionalExpr`/`OptionalWithCheck`/`row_security_cmd`
> ×16——缺省 roles = `[RoleSpec{PUBLIC, -1}]` 哨兵）、
> `DROP [IF EXISTS] POLICY … ON …`（`object_type_name_on_any_name` POLICY 臂
> → `DropStmt{OBJECT_POLICY}`）、`SECURITY LABEL`（`SecLabelStmt` ×10 +
> `opt_provider`/`security_label` ×4——对象类型白名单 = 已有 ObjectType
> 承载的形态，FOREIGN TABLE/CONVERSION/STATISTICS 与 EXTENSION/PUBLICATION/
> SUBSCRIPTION 之外全部转正（后三者同步产出 ObjectType 枚举值、经白名单
> 精确拒绝））；`stmt:` 门 13 臂改节点门 + `RenameStmt` 门文案扩 ROLE +
> `DropStmt` on_any_name 两门扩 POLICY；未新增 union 成员（`<rolespec>`/
> `<accesspriv>`/`<privtarget>`/`<defelt>` ×3/`<ival>`（defacl）/
> `<str>`（opt_provider/security_label）改指既有 `<node>`/`<objtype>` 通道，
> D-42 口径；`CoreYySType` 1,352 B / `Node` 216 B 不变，新增 11 变体全
> Box）；帧槽辅助 22 个新函数（`role_id`/`role_list1`/`role_list_push`/
> `def_elem_bool`/`def_elem_str`/`def_elem_int`/`def_elem_list`/
> `def_elem_null`/`role_option_ident`/`create_role`/`alter_role`/
> `alter_role_set`/`role_rename`/`privilege`/`privilege_alter_system`/
> `privilege_all_cols`/`priv_target`/`grant_stmt`/`grantee_list1`/
> `grantee_list_push`/`grant_role_stmt`/`grant_role_opt`/
> `alter_default_privileges`/`create_policy`/`alter_policy`/
> `row_security_permissive`/`sec_label`/`drop_on_any_name`/
> `parameter_name_qual`/`str_node`/`objtype_at`）；canonical unparse 按语法
> 顺序全还原（缺省 PERMISSIVE/`FOR ALL`/缺省 `TO public` 哨兵省略、
> `ALL PRIVILEGES`→`ALL`、`GROUP` grantee/`TABLE` 目标关键字→短形、
> `IN GROUP`→`IN ROLE`、`FOR USER`→`FOR ROLE`、defacl `ROUTINES`→
> `FUNCTIONS`、`WITH <opt> TRUE`→`<opt> OPTION`）；语料 1,227 条 → 1,335 条
> （1,300 checked + 35 gaps，+94 checked）；golden
> `tests/pg_role_grant_pa8_roundtrip.rs`（10 用例 + 1 栈探针）；parser_gen.rs
> 59,846 行 → 59,328 行，sha256 `e514eb64…`，TODO(adapt) 546 → 383（163 桩
> 转正 + 16 门臂改写，yyerror( 284 → 298），可达静默桩 0，regen --check pg
> 字节一致；帧探针 SELECT 2100 KiB（2042 → +58 KiB）、grant/policy 探针各
> 2092 KiB；73 套件全绿（D-44 门禁口径 `RUST_MIN_STACK=8388608`）；文档
> §4.26 + §5 + §6 #30 + PROGRESS P1/PP13 片27 + DEVIATIONS D-42 注记）。
> 上一片：第二十六片：触发器/规则/事件触发器族（PA8）——
> `CREATE [OR REPLACE] [CONSTRAINT] TRIGGER` 全族（`CreateTrigStmt` ×2 mirror
> `parsenodes.h` REL_16_16 全字段 + `TriggerActionTime` ×3、`TriggerEvents`/
> `TriggerOneEvent` ×7（重复事件上游同文案拒绝）、`TriggerWhen`、
> `TriggerReferencing`/`TriggerTransitions`/`TriggerTransition`/
> `TransitionOldOrNew`/`TransitionRowOrTable`/`TransitionRelName` ×9、
> `TriggerForSpec`/`TriggerForType` ×4、`TriggerFuncArgs`/`TriggerFuncArg`
> ×7、`OptConstrFromTable` + `processCASbits` 镜像）、`ALTER TRIGGER …
> RENAME TO`（`RenameStmt{OBJECT_TRIGGER}`）与 `… [NO] DEPENDS ON EXTENSION`
> （`AlterObjectDependsStmt{OBJECT_TRIGGER}` + `opt_no` ×2）、
> `DROP [IF EXISTS] TRIGGER … ON …`（`DropStmt`，objects =
> `lappend(any_name, name)`）、`CREATE [OR REPLACE] RULE`（`RuleStmt` +
> `RuleActionList`/`RuleActionMulti`/`RuleActionStmt[OrEmpty]`/`opt_instead`
> ×9，`event` ×4 经 `<ival>` 按 CMD_* 判别值映射既有 `CmdType`）、
> `CREATE EVENT TRIGGER`（`CreateEventTrigStmt` + `event_trigger_when_list`/
> `event_trigger_when_item`/`event_trigger_value_list` ×5）、
> `ALTER EVENT TRIGGER ENABLE|DISABLE|ENABLE [ALWAYS|REPLICA]`
> （`AlterEventTrigStmt` + `enable_trigger` ×4——上游 `enable_trigger`
> 仅被 `AlterEventTrigStmt` 使用，`ALTER TRIGGER ENABLE|DISABLE` 独立语句
> 不存在于 REL_16_16，语法面即拒绝）+ `DROP [IF EXISTS] EVENT TRIGGER`
> （`drop_type_name` EVENT TRIGGER 臂 + `DropStmt` 两门扩容）；
> `stmt:` 门 6 臂改节点门 + `RenameStmt` 门文案扩 TRIGGER。
> 上一片：第二十五片：类型/枚举/OpClass 族（PA8）——
> `CREATE TYPE` 五形态（`AS (attrs)` → `CompositeTypeStmt`、`AS ENUM (…)` →
> `CreateEnumStmt`、`AS RANGE (…)` → `CreateRangeStmt`、壳类型与属性形态
> 都产出 `DefineStmt { kind = OBJECT_TYPE }`）、`ALTER TYPE` 全族（enum
> `ADD VALUE [IF NOT EXISTS] [BEFORE|AFTER]`/`RENAME VALUE` → `AlterEnumStmt`
> ×4 + `opt_if_not_exists`；composite `ADD|DROP|ALTER ATTRIBUTE` →
> `AlterCompositeTypeStmt` → `AlterTableStmt{objtype = OBJECT_TYPE}` +
> `alter_type_cmd` ×4）、`CREATE COLLATION` ×4（`DefineStmt` collation 臂，
> 含 `FROM` 形态）+ `ALTER COLLATION … REFRESH VERSION`（`AlterCollationStmt`
> 桩转正）、TEXT SEARCH 全族（`CREATE TEXT SEARCH
> {PARSER|DICTIONARY|TEMPLATE|CONFIGURATION}` 四 DefineStmt 臂 +
> `AlterTSDictionaryStmt` + `AlterTSConfigurationStmt` 六形态）、
> `CREATE ACCESS METHOD`（`CreateAmStmt` + `am_type` 字符码 `<chr>`→`<ival>`
> + `handler_name` ×2）+ `DROP ACCESS METHOD`（`drop_type_name`）、
> OpClass/OpFamily 全族（`CreateOpClassStmt` + `opclass_item` ×5 +
> `opt_default`/`opt_opfamily`/`opclass_purpose`/`opt_recheck`、
> `CreateOpFamilyStmt`、`AlterOpFamilyStmt` + `opclass_drop` ×2、
> `DropOpClassStmt`/`DropOpFamilyStmt` ×2 → `DropStmt`）、
> `ALTER TABLE … ALTER COLUMN` 身份列选项族（`alter_identity_column_option`
> ×4 + `AT_SetIdentity`；上游同文案 `sequence option "%s" not supported
> here`）；`stmt:` 门 13 臂放行/改节点门 + `DefineStmt` 门改纯节点门
> （DefineStmt 面语法可达拒绝清零）。上一片：第二十四片：函数/过程/聚合/
> 操作符/CAST/TRANSFORM 族——
> MERGE 全族（`MergeStmt`/`MergeWhenClause` mirror parsenodes REL_16_16，
> 四动作 + AND 条件 + DO NOTHING + INSERT 五形态）、TRUNCATE（`TruncateStmt`
> + `opt_restart_seqs`）、COPY AST 镜像两臂 + `copy_*` 选项族 ×39（新旧
> 语法统一 `DefElem` 列表；canonical 按旧式语法还原；PA8 讨论项 1：文件
> IO/STDIN/PROGRAM 只镜像不执行）、CALL/DO（`CallStmt`/`DoStmt`；PA8
> 讨论项 2：体不解析）、物化视图（`CreateMatViewStmt` cram 形态 +
> `create_mv_target` 全字段 + `RefreshMatViewStmt`）、`CREATE RECURSIVE
> VIEW`（`makeRecursiveViewSelect` 改写镜像 + `ViewStmt.recursive`
> 受控偏差 D-43）、`CREATE TABLE … OF type`（`ofTypename` +
> `OptTypedTableElementList` 复用）、`LIKE tbl INCLUDING …`（位掩码 +
> canonical 全列出）、`SET CONSTRAINTS … DEFERRED|IMMEDIATE`；
> `stmt:` 门 8 臂放行。上一上片：第二十二片：表达式级补充（PA8 承接首片）——
> Bit 字面量族（`BIT [VARYING] [(p)]` → `TypeName` bit/varbit、
> typed-literal `BIT '…'` 白名单放行 + ConstBit 缺省哨兵口径）、
> `ARRAY[…]` 数组字面量（`array_expr` ×3 → `A_ArrayExpr`，嵌套忠实 +
> `c_expr: ARRAY array_expr` 外层位置改指 ARRAY）、下标/切片间接
> （`indirection_el` ×2/`opt_slice_bound` ×2 → `A_Indices` +
> `columnref`/`c_expr` 的 `makeColumnRef`/`check_indirection` 镜像 →
> `A_Indirection`，`SELECT (SELECT 1)[1]` 放行，`subscripting is not
> supported` 门移除）、`qual_Op`（`OPERATOR (schema.op)` 中缀/前缀，
> `A_Expr` 名列表 + canonical `OPERATOR (…)`）、JSON 构造器族
> （`JSON_OBJECT` ×2 形态、`JSON_ARRAY` ×3 形态、`JSON_OBJECTAGG`/
> `JSON_ARRAYAGG` + FILTER/OVER、`json_value_expr`/`JsonFormat`/
> `JsonOutput`/RETURNING 全形、NULL/UNIQUE 子句）与
> `IS [NOT] JSON [{VALUE|SCALAR|ARRAY|OBJECT}] [WITH|WITHOUT UNIQUE
> [KEYS]]` 谓词（`JsonIsPredicate`）；XMLTABLE 维持精确拒绝
> （`XMLTABLE in FROM is not supported`，见 §4.21 末）。
> 上一片：第二十一片：剩余 DDL——分区族
> （`CREATE TABLE … PARTITION BY {RANGE|LIST|HASH} (…)`/`PARTITION OF …
> FOR VALUES …|DEFAULT` + `PartitionSpec`/`PartitionElem`/
> `PartitionBoundSpec`/`PartitionCmd` 节点族 + `ALTER TABLE|INDEX …
> ATTACH|DETACH PARTITION`）、`INHERITS`、`CREATE [GLOBAL|LOCAL]
> TEMPORARY|UNLOGGED TABLE`（`relpersistence 't'/'u'`）、
> `ON COMMIT {DROP|DELETE ROWS|PRESERVE ROWS}`、`TABLESPACE`（表/索引/
> 约束 `USING INDEX TABLESPACE`）、`USING <access method>`、表级约束属性
> （`DEFERRABLE [INITIALLY DEFERRED]`、CHECK/FK 的 `NOT VALID`、CHECK 的
> `NO INHERIT`——上游 `processCASbits` 逐形态镜像）、`EXCLUDE
> [USING method] (elems WITH ops) [WHERE (…)]` 全形、
> `UNIQUE|PRIMARY KEY USING INDEX [mame]`、索引 opclass 参数
> （`ops WITH (k = v, …)` → `IndexElem.opclassopts`）、其余 ALTER TABLE
> 子命令（`VALIDATE|DROP CONSTRAINT`、`SET STORAGE`、`DROP EXPRESSION`、
> `REPLICA IDENTITY …`、`ENABLE/DISABLE TRIGGER|RULE|RLS`）与
> `ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW} [IF EXISTS] … RENAME TO`；
> 列级 `STORAGE <mode>` 放行（`ColumnDef.storageName`）。
> 上一片：第二十片：utility/事务族—— 事务语句全族
> （`BEGIN/START/COMMIT/ROLLBACK/ABORT/END/SAVEPOINT/RELEASE/ROLLBACK TO/
> PREPARE TRANSACTION/COMMIT|ROLLBACK PREPARED` + transaction modes）、
> `SET/RESET/SHOW`（`VariableSetStmt`/`VariableShowStmt`，含 `TIME ZONE`/
> `NAMES`/`ROLE`/`SESSION AUTHORIZATION`/`SCHEMA`/`XML OPTION`/
> `TRANSACTION [SNAPSHOT]`/`SESSION CHARACTERISTICS` 特形）、
> `PREPARE/EXECUTE/DEALLOCATE`（含 `CREATE TABLE AS EXECUTE`）、
> `VACUUM/ANALYZE`（`DefElem` 选项 + `VacuumRelation`）、
> `LISTEN/NOTIFY/UNLISTEN`、`DISCARD`、`CLOSE`、`FETCH/MOVE`、
> `DECLARE … CURSOR`、`EXPLAIN`、`LOCK`、序列族
> （`CREATE/ALTER/DROP SEQUENCE` + `DefElem` 选项）、
> `CREATE/DROP SCHEMA`（无内嵌子语句形态）、`DROP SEQUENCE/SCHEMA` 转正、
> `OptTemp` 全族；其余 utility（TRUNCATE/MERGE/COPY/COMMENT ON/GRANT/
> REVOKE/SECURITY LABEL/SET CONSTRAINTS/CHECKPOINT/EXTENSION/DATABASE/
> ROLE/TABLESPACE/FUNCTION/TRIGGER/TYPE 等）在 `stmt:` 层显式拒绝，
> 不再静默空语句。第十九片（SELECT 语法收官）详见 §4.18。原第十九片摘要：`LATERAL` 子查询与函数表（`RangeFunction`：
> `FROM f()` / `ROWS FROM (…)` [WITH ORDINALITY] + 逐函数/整体列定义表）、
> 别名列名表（`AS x(a, b)`）、`TABLE t` 语句（合成目标列 location=-1
> 哨兵）、锁定子句全族（`LockingClause` + `LCS_*`/`LockWaitPolicy` +
> `OF` 表列表）、`SELECT … INTO [TEMP|UNLOGGED|TABLE]`（`IntoClause`，
> GLOBAL TEMP 弃用告警丢弃为受控偏差）、分组集族（`GroupingSet` +
> `GROUPING()` 函数）、`ORDER BY … USING <op>`（`SortBy.useOp`）；
> `LIMIT #,#` 复核后维持上游禁用语义的显式拒绝。上一片：第十八片：
> SQL 值函数与表达式收尾。上一片：第十七片：递归 CTE 与 `ANY`/`ALL` ——
> `WITH RECURSIVE` 递归体直译（集合运算同形，移除自引用拒绝）、
> CTE `SEARCH [DEPTH|BREADTH] FIRST BY … SET …` 与 `CYCLE … SET …
> [TO … DEFAULT …] USING …`（`CTESearchClause`/`CTECycleClause` 建模，
> 短形态 `-1` 位置哨兵还原）、`<expr> <op> ANY|SOME|ALL (subquery)`
> （`SubLink` 携带 `operName`）与 `= ANY|ALL (expr)` 数组形态
> （`A_Expr OpAny/OpAll`）、`ARRAY (subquery)`（PG 16 产物即
> `ARRAY_SUBLINK` SubLink）、`WHERE CURRENT OF cursor`
> （`CurrentOfExpr`）；`ARRAY[...]` 数组字面量族仍显式拒绝。
> 上一片：第十六片：表达式补全（谓词族 + SQL 特殊函数）
> —— `a [NOT] SIMILAR TO [ESCAPE c]`、`a IS [NOT] DISTINCT FROM`
> （a_expr/b_expr 两侧）、`a AT TIME ZONE zone` 与
> `func_expr_common_subexpr` 直译子集 `COALESCE`/`NULLIF`/`GREATEST`/
> `LEAST`/`EXTRACT`/`SUBSTRING`/`TRIM`/`POSITION`/`OVERLAY`（含
> `extract_arg`/`substr_list`/`trim_list`/`position_list`/`overlay_list`/
> `func_arg_list_opt` 助记规则族）；其余 SQL 特殊函数（CURRENT_DATE 等
> 值函数、COLLATION FOR、NORMALIZE、TREAT、XML/JSON 族）显式拒绝。
> 上一片：第十五片：类型矩阵、列 COLLATE、
> `GENERATED ALWAYS AS (expr) STORED`、`DEFERRABLE` 属性、
> `ALTER COLUMN SET|DROP NOT NULL`、`RENAME CONSTRAINT`、索引 opclass；
> `TypeName` 矩阵在 `CREATE TABLE`/`CAST`/`::`/类型化字面量共用。
> 上一片：第十四片：高级 DDL ——
> `CREATE TABLE` 的 `CHECK` / `FOREIGN KEY … REFERENCES` /
> `GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY`（序列选项显式拒绝）；
> `CREATE TABLE … AS SELECT`（CTAS）与 `CREATE [OR REPLACE] VIEW … AS SELECT`；
> `CREATE INDEX` 的 `CONCURRENTLY` / `IF NOT EXISTS` / `USING method` /
> `INCLUDE` / 部分 `WHERE` / 表达式键与 `COLLATE`（opclass 仍拒绝）；
> `ALTER TABLE RENAME TO` / `RENAME COLUMN` / `ALTER COLUMN TYPE [USING]` /
> `SET|DROP DEFAULT` / `ADD CONSTRAINT`（CHECK/UNIQUE/FK）；
> `DROP INDEX/VIEW … IF EXISTS` 复核。上一片：DML + JOIN 扩展 ——
> `NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN`、`JOIN … USING (cols) [AS alias]`；
> `UPDATE … SET (a,b) = row`（`MultiAssignRef`）与 `UPDATE … FROM`；
> `DELETE FROM … USING …`；`INSERT … ON CONFLICT [target] DO NOTHING |
> DO UPDATE SET … [WHERE …]`（`OnConflictClause`/`InferClause`）、
> `DEFAULT VALUES`、`OVERRIDING {USER|SYSTEM} VALUE`；
> `DROP INDEX [CONCURRENTLY] [IF EXISTS]`、`DROP VIEW [IF EXISTS]`。
> 上一片：窗口与聚合装饰 —— `OVER ()` /
> `OVER (PARTITION BY … [ORDER BY …] [frame])` / `OVER w` / 命名窗口
> `WINDOW w AS (…)` 与继承 `OVER (w …)`；frame `ROWS|RANGE|GROUPS`、
> `BETWEEN … AND …`、`UNBOUNDED|CURRENT ROW|n PRECEDING|n FOLLOWING`、
> `EXCLUDE CURRENT ROW|GROUP|TIES|NO OTHERS`；`FILTER (WHERE …)`；
> 聚合 `DISTINCT`/`ALL`；有序集 `WITHIN GROUP (ORDER BY …)`；窗口函数在
> 投影与 `ORDER BY`。`VARIADIC`/命名实参仍显式拒绝。上一片：表达式补全 ——
> `CASE`（简单/搜索）/
> `CAST` 与 `::`（同一 `TypeCast`）/`COLLATE`/行构造器（`ROW(…)` 与隐式
> `(a, b)`）/类型化字面量（`DATE '…'`、`TIMESTAMP[(p)] '…'`、`NUMERIC(p,s)
> '…'`、`VARCHAR '…'`、`TEXT '…'` 等白名单）/`IS [NOT] TRUE|FALSE|UNKNOWN`
> /`^`；`BIT`/`INTERVAL`/`TIME`/非白名单类型化字面量与带类型修饰符的
> 通用类型化字面量显式拒绝）。

## 1. 机制：C 动作如何映射到生成桩

### 1.1 三份文件的编号关系

| 载体 | 内容 | 编号 |
|---|---|---|
| `src/dialect/pg/rules_gen.rs` | `RULE_TEXT` / `RULE_C_ACTION` 数组；`R_*` 常量 | 数组下标 `i` = 用户规则号 `i+1`；`R_*` 常量值 = 用户规则号 |
| `src/dialect/pg/parser_gen.rs` | `match yyrule` 的动作臂 | **bison 内部规则号**（`yyn`）= 用户规则号 + 1（规则 1 是 `$accept`） |
| `grammar/pg/adapted/gram_adapt.y` | 动作正文（唯一手写源） | 规则顺序与上游 `gram.y` 一致；行号见生成注释 |

即：`RULE_C_ACTION[i]` 是 `parser_gen.rs` 中 `match yyrule` 的 `i + 2` 臂的上游 C 原文；
常量 `R_x`（值 `v`）对应同一个臂 `v + 1`。例：

- `RULE_C_ACTION[0]` / `R_parse_toplevel_1 = 1` → 生成臂 `2 => { // parse_toplevel: stmtmulti }`；
- `R_Iconst_1 = 2347` → 生成臂 `2348 => { // Iconst: ICONST }`。

**检索建议**：先 `grep 'R_<lhs>_' src/dialect/pg/rules_gen.rs` 拿常量值，再到
`parser_gen.rs` 搜 `=> { // <lhs>:` 定位动作臂，最后按注释里的 `gram_adapt.y:<行>`
回到语法文件改动作。

### 1.2 生成桩长什么样

未翻译的动作在 `gram_adapt.y` 里是：

```yacc
			| a_expr AS ColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
```

bison 原样复制动作文本（`$n`/`@n` 由 skeleton 宏展开），生成：

```rust
                2320 => { // target_el: a_expr AS ColLabel
                        {
// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;
  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
                }
```

注意：**“桩”不是报错**。骨架在动作前执行默认 `yyval = yyframe[0].clone()`
（空规则取 `Default::default()`），所以未翻译动作 = bison 默认 `$$ = $1`。
对 `$$ = NULL` / `$$ = NIL` / `$$ = $1` 这类动作，默认值可能恰好等价；
对构造节点/改字段的动作则**静默丢语义**。见 §5 的“默认覆盖”说明。

### 1.3 `$n` / `$$` / `@n` 展开（fork skeleton 契约）

- `$n` → `(::std::mem::take(&mut yyframe[n-1])).<union-tag>`：**取值即搬走**，
  同一 `$n` 第二次引用会拿到 `Default`。重复使用必须先 `let v = $n;`。
- `$$` → `(yyval).<union-tag>`（赋值位置）。
- `@n` → `yyflocs[n-1]`（`YyLoc { first, last }`，字节半开区间；`@2.first` 即 C 的 `@2`）。
- `%union` 的 Rust 镜像 = `ast::CoreYySType`（`src/dialect/pg/ast.rs`），字段名必须与
  上游 union 成员名一致（`node` / `list` / `target` / `ival` / `str` / `keyword`）。
- `%type <str>` / `%token <str>` 与 `%type <keyword>` / `%token <keyword>` 是**两个**
  union 成员（上游同为 `char *`）：接胶把词法器 `PgToken.sval` 写入 `str`、
  `PgToken.keyword` 写入 `keyword`。关键字值的口径 = kwlist 规范小写拼写
  （对应上游 `GetScanKeyword(kwnum)`），不是输入原文大小写。
- 关键字类别规则（`unreserved_keyword: ABORT_P | …` 等）上游**没有动作**，
  bison 默认 `$$ = $1`；Rust 骨架默认 `yyval = yyframe[0].clone()`（整 union 克隆），
  因此 `keyword` 载荷会自动穿过这些规则，无需逐条翻译。

### 1.4 解析产物输出通道

上游 C 走 `pg_yyget_extra(yyscanner)->parsetree = $1`；本仓用
`%parse-param {, out: &mut ast::ParseTree }` 等价输出。前导逗号是 fork skeleton
`b4_remove_comma` 的已知缺陷规避（首个 parse-param 前缺逗号），已实测生成
`yyparse(lexer, yyerror, out: &mut ast::ParseTree)`。

## 2. 再生成命令（唯一入口）

在 **crate 根目录**执行（`-o` 的相对路径会写进生成物注释，必须固定）：

```bash
cd /home/nzinfo/src.db/dendro-db/dendro-parse
/usr/local/bison-fork/bin/bison -L rust \
  -o src/dialect/pg/parser_gen.rs \
  grammar/pg/adapted/gram_adapt.y
```

- bison：`/usr/local/bison-fork/bin/bison`（`dendrodb/bison` `feat/lalr1-rust`，
  版本串 `3.8.2.3-7434-dirty`）。
- 输出对同一输入**逐字节可复现**。第二十二片实测（同一 `-o` 路径连续两次生成
  sha256 相同；`scripts/regen.sh --check pg` 字节一致）：
  `sha256 5763ed5d56c7537b01ceabeffe820d6878593b3c2502833f4624e34f8581e432`，
  生成物 `59,771` 行，`grep -c "TODO(adapt)"` = `939`。
  （片 29.5 基线：`5e2c6632…` / 59,675 行 / 226 桩；第二十九片基线：
  `94a587e8…` / 59,675 行 / 226 桩；第二十一片基线：`8a29d337…` / 59,741 行 / 989 桩；第二十片基线：
  `9396c8ea…` / 59,731 行 / 1,072 桩；第十九片基线：
  `7908804f…` / 58,804 行 / 1,312 桩；第十八片基线：`28914b15…` / 58,594 行 / 1,354 桩；第十七片基线：`635301c6…` / 58,227 行 / 1,419 桩；第十六片基线：`206a49f6…` / 58,140 行 / 1,445 桩；第十五片基线：`05935ebe…` / 57,955 行 / 1,481 桩；第十四片基线：`e7f77941…` / 57,751 行 / 1,513 桩；第十三片基线：`52e0d02d…` / 57,291 行 / 1,564 桩；第十二片基线：`91811925…` / 57,207 行 / 1,571 桩；第十一片基线：
  `4d59b8cb…` / 56,997 行 / 1,595 桩；第十片基线：
  `ddf00798…` / 56,908 行 / 1,621 桩；第九片基线：
  `a4386f13…` / 56,512 行 / 1,809 桩；第八片基线：
  `7d1f7ab0…` / 56,367 行 / 1,826 桩。注意：`-o` 路径会写进
  生成物注释，可复现性比较必须使用同一路径。）
- **不要**对 `gram_adapt.y` 重跑 `scripts/adapt-for-rust-bison.py`：该脚本会把
  非空 Rust 动作重新注释化（脚本头注释已声明“翻译开始后仅手工维护 adapted 文件”）。
- 改动 `parser_gen.rs` 后跑 `cargo test -p dendro-parse` 全量门禁。

## 3. 单条规则翻译流程

1. 按 §1.1 找到规则号与动作臂；把 `rules_gen.rs` 的 `RULE_C_ACTION` 原文作为语义基准。
2. 在 `gram_adapt.y` 对应动作里**保留 `// C:` 原文行**，在其后写 Rust：
   - 多字段对象先 `let mut n = ast::X::default();` 再逐字段赋值（对应 `makeNode`）；
   - `List *` → `Vec<Node>`（`list_make1` → `vec![...]`，`lappend` → `push`）；
   - `NULL` → `Node::Empty`；`NIL` → `Vec::new()`；
   - 指针字段用 `Box<Node>`（对应 `Node *`），避免递归类型无限大小；
   - 位置 `@n` 用 `yyflocs` 的字节区间，转 `i32` 写入 `location`。
3. 若动作引用了新 union 标签，在 `ast::CoreYySType` 补同名字段。
4. 重生成（§2）→ 加/改 golden → 全量测试。
5. 在本文 §5 账本登记；每批一个原子提交。

## 4. 切片一：`SELECT <integer-literal>`

入口：`dendro_parse::pg::parse(&str) -> Result<pg::ast::ParseTree, ParseError>`
（`src/dialect/pg/bison_glue.rs`）。AST 定义：`src/dialect/pg/ast.rs`。
golden：`tests/pg_ast_select.rs`。

首片断言：`SELECT 1` → 1 条 `RawStmt`（`stmt_location=0`，无分号 `stmt_len=0`）→
`SelectStmt.target_list` 1 个 `ResTarget`（`location=7`）→ `AConst { ival: 1,
location: 7 }`；`SELECT 1;` 的 `stmt_len=8`；负例 `SELEC 1` 返回
`syntax error`，span = `[0,5)` / `1:1-1:6`。

## 4.1 切片二：非整数常量 + 列引用 + 别名 + unparse

golden：`tests/pg_consts_roundtrip.rs`（13 个用例）。

- 常量：`SELECT 'x'` / `SELECT 1.5` / `SELECT TRUE, FALSE, NULL` /
  `SELECT B'1010', X'1f'`。`AConst` 按上游 `A_Const` 建模：
  `ival`（整数）、`fval`（FCONST 原文）、`sval`（SCONST 已解转义）、
  `bool`（TRUE/FALSE）、`bsval`（位串原文，含 `b`/`x` 前缀）、`isnull`、
  `location`。不变量：值字段至多一个为 `Some`。
- 列引用：`SELECT col` / `SELECT schema.col` / `SELECT t.*` →
  `ColumnRef { fields: [Node::String|Node::AStar], location }`。
- 别名：`SELECT 1 AS one`（`ColLabel`）与 `SELECT 1 one`（`BareColLabel`）→
  `ResTarget.name = Some("one")`；关键字别名（如 `AS select`）取值 = kwlist
  规范小写拼写。
- 关键字名：`ColId` 支持 IDENT / unreserved / col_name 关键字，`ColLabel`
  另支持 type_func_name / reserved 关键字（上游同一分类）。
- 负例：`SELECT 'x`（EOF 零宽 span `[9,9)`）、`SELECT 1 AS`（span 指向
  最后一个 token `AS`，`[9,11)`）；`SELECT a[1]` 因下标族未译，由 `columnref`
  动作显式报错 `subscripting is not supported`（span 锚在 `a`，`[7,8)`），
  不产出丢了 `[1]` 的静默列引用。
- unparse：`src/dialect/pg/unparse.rs`，导出
  `dendro_parse::pg::unparse(&ParseTree) -> String`。覆盖上述常数/列引用/别名
  子集：整数/浮点/布尔/NULL 原值、字符串 `''` 转义、位串 `B'…'`/`X'…'`、
  多语句 `; ` 分隔且末句不带分号、别名统一 `AS`。关键字标识符按语法位置
  决定是否加引号（`ColId` 只接受 unreserved/col_name；`ColLabel` 接受全部），
  保证再解析 AST（含字节位置）同构。子集外节点渲染为
  `/* unsupported: <kind> */`，不静默输出错误 SQL。
- 尾分号口径：unparse 不追加尾分号。输入带尾分号时重建后仅 `stmt_len`
  不同（如 `SELECT 1;` 的 8 → 0）；`parse -> unparse -> parse` 的同构测试
  使用 canonical 无尾分号输入（多语句以 `; ` 分隔）。

## 4.2 切片三：`SELECT *` + 基础 FROM/WHERE

golden：`tests/pg_from_where_roundtrip.rs`（16 个用例）。

- `SELECT *`：`target_el: '*'`（用户规则 2322）按上游构造
  `ColumnRef { fields: [A_Star], location: @1 }`，再包成
  `ResTarget { name: None, val, location: @1 }`；`SELECT *, col` 走
  `target_list` 的 `lappend`，两个目标位置分别锚在 `*` / `col`。
- `FROM`：`from_clause`（`FROM from_list` / 空）、`from_list`（逗号列表）、
  `table_ref: relation_expr opt_alias_clause`、`relation_expr`、
  `extended_relation_expr`（`t *` / `ONLY t` / `ONLY (t)`）、`qualified_name`
  （`t` / `schema.t` / `db.schema.t`）、`alias_clause`（`AS ColId` / `ColId`）、
  `opt_alias_clause` 全部直译。`RangeVar` 字段与上游一致：
  `catalogname/schemaname/relname/inh/relpersistence='p'/alias/location`。
  `qualified_name: ColId indirection` 对应 `makeRangeVarFromQualifiedName`：
  1 段 → `schemaname`，2 段 → `catalogname`，超过 2 段报
  `improper qualified name (too many dotted names)`；indirection 非 String
  （下标 / `*`）按上游 `check_qualified_name` 报 `syntax error`。
- `WHERE`：`where_clause`（`WHERE a_expr` / 空）直译；`a_expr` 增加 6 条
  二元比较（`<` `>` `=` `<=` `>=` `<>`）→ `A_Expr { kind: Op,
  name: [String(op)], lexpr, rexpr, location: @2 }`（等价
  `makeSimpleA_Expr(AEXPR_OP, …)`）。`WHERE TRUE` 直接复用 `AexprConst`。
  `c_expr: '(' a_expr ')' opt_indirection` 直译（括号不产生 AST 节点；
  非空 indirection 显式拒绝），`opt_indirection` 两条规则同时直译。
- 显式拒绝（不再静默 `$$ = $1` 默认值）：
  - `table_ref` 其余 9 条：TABLESAMPLE / 函数表 / LATERAL / XMLTABLE /
    FROM 子查询 / JOIN（含括号形式），消息如 `JOIN in FROM is not supported`，
    span 锚在 FROM 项起点；
  - `alias_clause` 的列别名表 2 条（`AS x(a)` / `x(a)`）：
    `column alias list in FROM is not supported`；
  - `a_expr` 未翻译的 60 条运算符/谓词形式（AND/OR/NOT/LIKE/IS/BETWEEN/
    IN/算术等）：`a_expr form is not supported`；
  - `c_expr` 未翻译的 11 条（PARAM/case/func/subquery/ARRAY/row/GROUPING
    等）：`c_expr form is not supported`。
- 负例 span：`SELECT * FROM` → `[9,13)`（最后一个 token FROM）；
  `SELECT * FROM 1` → `[14,15)`；`SELECT * FROM t WHERE` → `[16,21)`
  （WHERE）；`SELECT * FROM t WHERE col =` → `[26,27)`（`=`）。
- unparse：`SELECT … FROM … WHERE …` 按 canonical 空白重建；`RangeVar`
  渲染 `[ONLY ][catalog.][schema.]relname [AS alias]`（`inh=false` 才输出
  `ONLY`），别名统一 `AS`；`A_Expr` 渲染 `l OP r`，嵌套 `A_Expr` 加括号
  （括号原料由 `c_expr` 直译回同一棵子树，无括号节点）。子集外节点仍是
  `/* unsupported: … */`。
- roundtrip 口径同前：测试使用 canonical 输入（unparse 输出与输入逐字节
  一致），因此 `parse -> unparse -> parse` 的 AST（含字节位置）同构。
  带括号的 WHERE 可解析但 unparse 会去掉括号，字节位置随之变化，不属于
  同构用例（与上游“括号不入 AST”一致）。

## 4.3 切片四：`DISTINCT` / `ORDER BY` / `LIMIT` / `OFFSET` + `GROUP BY` / `HAVING`

golden：`tests/pg_distinct_order_limit.rs`（19 个用例）。

- `SELECT DISTINCT`：`distinct_clause: DISTINCT` 直译为
  `distinct_clause = [Node::Empty]`（对应上游 `list_make1(NIL)` 的
  “所有目标列”占位）；`DISTINCT ON (expr_list)` 直译为表达式列表
  （`expr_list` ×2 同批直译）。`simple_select` 的 DISTINCT 产生式（用户规则
  1679）按上游逐字段构造 `SelectStmt`。
- `ORDER BY`：`sort_clause` / `sortby_list` / `sortby: a_expr opt_asc_desc
  opt_nulls_order` 直译；`opt_asc_desc` / `opt_nulls_order` 以 `<ival>` 携带
  上游枚举序号（`ast::SortByDir::code/from_code`、
  `ast::SortByNulls::code/from_code`）。`SortBy.location` 按上游恒为 `-1`
  （“no operator”），`useOp = NIL`。`sortby: a_expr USING qual_all_Op …`
  依赖操作符名族（`qual_all_Op`/`all_Op` 未译），显式拒绝。
- `LIMIT`/`OFFSET`：PG 16 的 `SelectLimit` 私有结构在 Rust 镜像为
  `ast::SelectLimit { limit_offset, limit_count, limit_option }`；
  `select_limit` ×4（LIMIT+OFFSET 两种书写顺序 / 仅 LIMIT / 仅 OFFSET）、
  `opt_select_limit`（空形态 `None` = 上游 NULL）、`limit_clause` ×6、
  `offset_clause` ×2、`select_limit_value`（`a_expr` / `LIMIT ALL` →
  `makeNullAConst(@1)`）、`select_offset_value`、`select_fetch_first_value`
  （`c_expr` 形态）、`I_or_F_const`、`row_or_rows`、`first_or_next` 全部直译。
  - `FETCH FIRST n ROWS ONLY` → `limit_option=Count`、`limit_count` 为计数表达式；
  - `FETCH FIRST ROW ONLY`（无计数）→ `makeIntConst(1, -1)`（位置 -1）；
  - `FETCH … WITH TIES` → `limit_option=WithTies`（带 `ORDER BY` 才合法，
    校验在 `insertSelectOptions` 镜像里）；
  - `LIMIT #,#` 按上游同一文案 `LIMIT #,# syntax is not supported` 拒绝；
  - `'+'/'-' I_or_F_const`（一元取负/取正族未译）显式拒绝
    `signed FETCH/OFFSET value is not supported`。
- `insertSelectOptions`：`ast::SelectStmt::insert_select_options` 逐条镜像
  上游检查（多 ORDER BY / 多 OFFSET / 多 LIMIT / 多 limit option、`WITH TIES`
  必须带 ORDER BY）；`select_no_parens` 的三条非 WITH 产生式（用户规则
  1669–1671）直译，`select_clause` 若不是 `SelectStmt`（括号 SELECT 未译）
  显式拒绝 `parenthesized SELECT is not supported`。
- `GROUP BY` / `HAVING`：`group_clause` ×2（`ast::GroupClause{distinct,list}`）、
  `group_by_list` ×2、`group_by_item: a_expr`、`having_clause` ×2 直译；
  `set_quantifier` ×3 直译为 `ast::SetQuantifier`。`GROUP BY ()` / `CUBE` /
  `ROLLUP` / `GROUPING SETS`（GroupingSet 族）显式拒绝。
- 新显式拒绝族（防止静默丢子句，均 `yyerror` + `YYERROR`）：
  `WITH`（with_clause ×3 + select_no_parens 的 4 条 WITH 产生式）、
  `SELECT … INTO`、`WINDOW`、`FOR UPDATE/SHARE`（`FOR READ ONLY` 上游即 NIL，
  正常接受且不产生 AST 字段）、以及上文的 USING / grouping set / `LIMIT #,#`
  / 带符号 FETCH 值。
- canonical unparse（`src/dialect/pg/unparse.rs`）：
  `SELECT [DISTINCT [ON (…)]] targets [FROM] [WHERE] [GROUP BY [DISTINCT] …]
  [HAVING] [ORDER BY expr [ASC|DESC] [NULLS FIRST|LAST]] [LIMIT] [OFFSET]`。
  口径：
  - `LIMIT` 恒在 `OFFSET` 前（上游 AST 不记录书写顺序）；
  - `LIMIT ALL` 与 `LIMIT NULL` 同形，统一渲染 `LIMIT NULL`；
  - `FETCH FIRST n ROWS ONLY` 与 `LIMIT n` 同形，统一渲染 `LIMIT n`；
  - 无计数的 `FETCH FIRST ROW ONLY`（`location = -1`）保留 `FETCH` 形态，
    否则无法再解析回同一 `location`；
  - `WITH TIES` 只能渲染为 `FETCH FIRST … ROWS WITH TIES`；
  - `ORDER BY … USING` / 非建模字段仍渲染 `/* unsupported: … */`。
- roundtrip 口径：canonical 输入（unparse 输出与输入逐字节一致）的
  `parse -> unparse -> parse` AST（含字节位置）同构；`LIMIT ALL` /
  `FETCH FIRST n ROWS ONLY` / `GROUP BY ALL` / `OFFSET n ROWS` 等
  “写法不同、AST 同形”的输入单独断言 canonical 文本与再解析结果。

## 4.4 切片五：FROM 的 JOIN 族

golden：`tests/pg_join_roundtrip.rs`（12 个用例）。

- `table_ref` 的两条 JOIN 入口直译：
  - `table_ref: joined_table` → `Node::JoinExpr($1)`；
  - `table_ref: '(' joined_table ')' alias_clause` → `$2.alias = $4` 后包成
    `Node::JoinExpr`（连接别名只允许括号形式，与上游一致）。
- `joined_table`（`%type <jexpr>`，union 新成员 `jexpr`）：
  - `'(' joined_table ')'` → `$$ = $2`（括号不产生 AST 节点）；
  - `table_ref CROSS JOIN table_ref` → `JoinExpr { jointype: Cross,
    larg, rarg, quals = NULL }`；
  - `table_ref join_type JOIN table_ref join_qual` → `jointype = $2`；按
    `join_qual` 的枚举把 `USING` 写入 `using_clause`/`join_using_alias`，
    把 `ON` 写入 `quals`；
  - `table_ref JOIN table_ref join_qual` → `jointype = Inner`（同上装配）；
  - `table_ref NATURAL [join_type] JOIN table_ref` ×2：`is_natural = true`，
    `using_clause`/`quals` 留空（列匹配由分析阶段完成），`NATURAL` 锚点
    `@2` 不再拒绝。
- `join_type`（`%type <jtype>`，union 新成员 `jtype`）：`FULL opt_outer` /
  `LEFT opt_outer` / `RIGHT opt_outer` / `INNER_P` → `JoinType::{Full,Left,
  Right,Inner}`。`opt_outer` 是噪音词（上游无动作），`INNER`/`OUTER` 不进 AST。
- `join_qual`（`%type <jqual>`，union 新成员 `jqual`）：`ON a_expr` →
  `JoinQual::On($2)`；`USING '(' name_list ')' opt_alias_clause_for_join_using`
  → `JoinQual::Using { columns, alias }`。上游用二元 `List` + `IsA(List)`
  区分两种形态，本实现用显式枚举（语义等价）。
- `opt_alias_clause_for_join_using` ×2 直译为 `Some(Alias)` / `None`，作为
  `JoinQual::Using.alias` 传给 `JoinExpr.join_using_alias`。
- AST（`src/dialect/pg/ast.rs`）：
  - `JoinExpr { jointype, is_natural, larg, rarg, using_clause,
    join_using_alias, quals, alias, rtindex }`，字段名/语义对齐上游
    （`Box<Node>` 对应 `Node *`，`NULL`→`Node::Empty`，`NIL`→空 `Vec`）；
  - **上游 `JoinExpr` 没有 `location` 字段**，本镜像同样不加：连接表达式的
    区间由子节点携带（`larg`/`rarg` 的 `RangeVar.location`、`quals` 的
    `A_Expr.location`），语法错误按 token（`@n`）锚定；
  - `JoinType::{Inner, Left, Right, Full, Cross}`。上游 `CROSS JOIN` 归
    `JOIN_INNER`（`JOIN_CROSS` 不存在）；本镜像保留 `Cross` 判别值以便
    unparse 区分书写形态（`CROSS JOIN` 无 `ON`）。语义等价，偏差登记在
    `docs/DEVIATIONS.md`（D-32）与 §§5.3。
- unparse（`src/dialect/pg/unparse.rs`）：
  - `Inner` → `JOIN`，`Left/Right/Full` → `LEFT/RIGHT/FULL JOIN`，
    `Cross` → `CROSS JOIN`（canonical 省略 `INNER`/`OUTER`）；
  - `is_natural` → `<larg> NATURAL [LEFT|RIGHT|FULL] JOIN <rarg>`；非空
    `quals` 的 NATURAL 形态标记 unsupported（列匹配必须由分析阶段完成）；
  - `using_clause` 非空 → `<larg> <JOIN> <rarg> USING (col, …) [AS alias]`；
    `join_using_alias` 无 USING 或 USING 无列名时标记 unsupported；
  - `ON` 谓词走 `expr_sql`；`Cross` 不渲染 `ON`，其余 jointype 缺 `quals`
    时渲染 `/* unsupported: JOIN without ON */`；
  - 连接别名渲染 `(<连接树>) AS x`；
  - `JOIN` 左结合：右子树是连接树时**必须加括号**，左子树无需（再解析
    仍是同一棵左深树）；无别名的括号在 AST 中无痕迹，canonical 去掉；
  - `CROSS` 携带 `quals` 的异常形态渲染 `/* unsupported: … */`。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（15 条）；非 canonical 输入（`INNER JOIN`/`LEFT OUTER JOIN`/
  无别名括号/`ON (…)`）单独断言 canonical 文本。
- 负例 span：`SELECT * FROM t JOIN` → `[16,20)`（JOIN）；
  `SELECT * FROM t JOIN u ON` → `[23,25)`（ON）；
  `SELECT * FROM t LEFT JOIN u` → `[26,27)`（u，缺 `join_qual`）；
  `SELECT * FROM t CROSS JOIN` → `[22,26)`（JOIN）；未闭合括号
  `(t JOIN u ON TRUE` → `[27,31)`（TRUE）；`USING ()` / 缺括号为语法错误。
- 显式拒绝（`LATERAL`（子查询/函数表）、`TABLESAMPLE`、函数表在 JOIN
  任一侧仍是原有拒绝文案）；`NATURAL`/`USING` 自第十三片起直译。



## 4.5 切片六：表达式族（布尔/谓词/算术/函数调用）

golden：`tests/pg_expr_roundtrip.rs`（16 个用例）。

- 布尔逻辑（`a_expr` 直译，语法优先级沿用上游 `%left OR` / `%left AND` /
  `%right NOT`）：
  - `a AND b` → `make_and_expr`：若左操作数已是 `AND` 的 `BoolExpr` 则
    `args.push`（`a AND b AND c` 扁平为一个三元节点），否则新建
    `BoolExpr { boolop: And, args: [a, b], location: @2 }`；`OR` 同构。
    扁平节点的 `location` 保持**第一个** AND/OR 的位置（上游 `makeAndExpr`
    不更新 location）。
  - `NOT a_expr` / `NOT_LA a_expr` → `make_not_expr($2, @1)`，一元
    `BoolExpr { Not, args: [a], location: @1 }`。
- `IS [NOT] NULL` ×4（`IS NULL` / `ISNULL` / `IS NOT NULL` / `NOTNULL`）→
  `NullTest { arg, nulltesttype: IsNull|IsNotNull, argisrow: false,
  location: @2 }`（`@2` = IS/ISNULL/NOTNULL 关键字起点）。`ISNULL`/`NOTNULL`
  与 `IS [NOT] NULL` 的 NullTest location 相同，因此 canonical unparse 统一
  渲染为 `IS [NOT] NULL` 不改变 AST。
- `[NOT] IN (expr_list)` → `A_Expr { kind: In, name: ["="]|["<>"],
  lexpr, rexpr: Node::List(expr_list), location: @2 }`。`in_expr` 两条直译：
  `'(' expr_list ')'` → `Node::List`；`select_with_parens`（子查询 SubLink）
  显式拒绝 `subquery in IN is not supported`（锚 `@1`，即括号 SELECT 的区间）。
  **第九片更新**：该形态已直译（`in_expr` 产出占位 `SubLink`，由
  `a_expr IN_P` 补 `ANY_SUBLINK` 字段），见 §4.8。
- `[NOT] BETWEEN [SYMMETRIC] low AND high` ×4 → `A_Expr { kind:
  Between|NotBetween|BetweenSym|NotBetweenSym, name: ["BETWEEN"|…],
  rexpr: Node::List([low, high]), location: @2 }`（NOT 形式 `@2` = NOT）。
  下界走上游 `b_expr`：本片把 `b_expr` 的 `c_expr`、一元/二元算术与
  6 种比较直译；`b_expr` 的其余形态（TYPECAST / `^` / `qual_Op` /
  `IS [NOT] DISTINCT FROM` / `IS [NOT] DOCUMENT`）显式拒绝，避免
  `a BETWEEN 1 + 1 AND 3` 之类静默丢 `+1`。
- `[NOT] LIKE/ILIKE [ESCAPE]` ×8 → `A_Expr { kind: Like|ILike,
  name: ["~~"|"!~~"|"~~*"|"!~~*"], location: @2 }`。带 `ESCAPE` 时按上游
  包装：
  `rexpr = myFuncCall(SystemFuncName("like_escape"), list_make2(pattern, escape),
  COERCE_EXPLICIT_CALL, @2)`，即 `FuncCall { funcname: ["pg_catalog",
  "like_escape"], args: [pattern, escape], location: @2 }`。
- 算术/一元：
  - `+ - * / %` 二元 → `A_Expr { kind: Op, name: [op], lexpr, rexpr, location: @2 }`；
  - `'+' a_expr` → `A_Expr { Op, "+", lexpr: NULL, rexpr, location: @1 }`；
  - `'-' a_expr` → `do_negate`：整数常量 `ival = -ival`、浮点常量翻转
    `fval` 字符串（去掉前导 `+`，有 `-` 去 `-`，否则加 `-`），两者都把
    `location` 改为 `-` 的位置；NULL 常量保持；字符串/位串/布尔常量与非
    const 表达式构造一元 `A_Expr("−", NULL, operand)`。
  - `'^'` 与 `qual_Op`（自定义运算符）本片未翻译、显式拒绝
    （`a_expr form is not supported`；`b_expr` 侧对应 `^`/`qual_Op` 的
    文案是 `exponent operator …` / `custom operator …`）。**第十一片更新**：
    `^` 已在 a_expr/b_expr 两侧直译（§4.10）；`qual_Op` 仍显式拒绝。
- 通用函数调用（`c_expr: func_expr` 直译）：
  - `func_name '(' ')'`、`func_name '(' func_arg_list opt_sort_clause ')'`、
    `func_name '(' ALL func_arg_list opt_sort_clause ')'`（`ALL` 是噪音词，
    AST 不记录）、`func_name '(' '*' ')'`（`agg_star = true`）→
    `FuncCall { funcname, args, agg_order, agg_star, funcformat:
    ExplicitCall, location: @1 }`；
  - `func_arg_list` ×2 / `func_arg_expr: a_expr` 直译；命名实参
    （`a := …` / `a => …`，NamedArgExpr）显式拒绝；
  - `func_name`：`type_function_name`（IDENT / unreserved / type_func_name
    关键字）与 `ColId indirection` 直译；后者按上游 `check_func_name`
    校验所有分段为 String（下标 / `*` → `syntax error`，span 锚 indirection）；
  - `func_expr: func_application within_group_clause filter_clause over_clause`
    直译并核对三个装饰载荷；
  - 显式拒绝：`VARIADIC`（2 条）、聚合 `DISTINCT`（1 条）、
    `WITHIN GROUP`（非空规则）、`FILTER`（非空规则）、`OVER`（2 条非空规则）、
    `func_expr: func_expr_common_subexpr`（CAST/COALESCE/NULLIF/EXTRACT/
    CURRENT_DATE 等 SQL 特殊函数语法）、JSON 聚合函数（`func_expr` /
    `func_expr_windowless` 各 1 条）。
- AST（`src/dialect/pg/ast.rs`）：
  - `BoolExpr { boolop: BoolExprOp(And|Or|Not), args: Vec<Node>, location }`；
  - `NullTest { arg, nulltesttype: NullTestType, argisrow, location }`；
  - `FuncCall { funcname, args, agg_order, agg_filter, over: Option<WindowDef>,
    agg_within_group, agg_star, agg_distinct, func_variadic, funcformat,
    location }`（`over` 对应上游 `WindowDef *`，本片恒 `None`）；
  - `WindowDef`（上游字段镜像；`OVER`/`WINDOW` 显式拒绝，仅作 union 载荷）；
  - `Node::List(Vec<Node>)` 对应上游 `List *`（`A_Expr.rexpr` 的
    IN/BETWEEN 列表；与上游 `IsA(x, List)` 一致）；
  - `AExprKind` 补齐上游 14 个判别值（本片构造 `Op`/`In`/`Like`/`ILike`/
    `Between` 族）；`CoercionForm` 4 值；
  - `CoreYySType` 补 `windef: Option<WindowDef>`（`%type <windef>`）。
- unparse（`src/dialect/pg/unparse.rs`）：
  - 引入优先级渲染（OR < AND < NOT < IS < 比较 < BETWEEN/IN/LIKE < Op <
    `+ -` < `* / %` < `^` < UMINUS），只在**必要**处补括号；比较（非结合）
    两侧同级都加括号，左结合运算符右侧同级加括号，同种 `BoolExpr` 嵌套加
    括号以保住树形；括号不产生 AST 节点；
  - `BoolExpr`：AND/OR 以 ` AND `/` OR ` 连接扁平参数；NOT 一元；
  - `NullTest`：`arg IS [NOT] NULL`；
  - `A_Expr`：`Op`（含一元，`-x` 无空格）、`IN (a, b)` / `NOT IN`、
    `[NOT] LIKE/ILIKE`（`like_escape` 形态渲染为 `pat ESCAPE esc`）、
    BETWEEN 四形态；
  - `FuncCall`：`name(args)` / `name(*)` / `name(args ORDER BY …)`；
    装饰字段非默认（FILTER/OVER/WITHIN GROUP/DISTINCT/VARIADIC）或函数名
    含非 String 分量时输出 `/* unsupported: … */`，不静默丢语义；
  - `count(ALL x)` 与 `count(x)` 的 AST 相同（ALL 不记录），canonical 去掉
    `ALL`；`ISNULL`/`NOTNULL` canonical 为 `IS [NOT] NULL`（location 不变）。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（41 条）；非 canonical 输入（`- 1`、`ISNULL`、`count(ALL x)`、
  括号组、`ESCAPE` 外的空白差异等）单独断言 canonical 文本。
- 负例 span：WHERE 上下文里 `a AND` / `a IN` / `a IS` / `a BETWEEN 1 AND` /
  `a LIKE 'x' ESCAPE` 均锚在最后一个 token；`SELECT NOT` 锚 NOT；
  `SELECT f(` 锚 `(`。
- 显式拒绝（新增 22 条拒绝臂）：见 §5.1.1；其中 `FILTER`/`OVER`/`WITHIN
  GROUP`/聚合 `DISTINCT`/`VARIADIC` 的拒绝点在装饰子句/参数关键字上。

## 4.6 切片七：集合运算与括号 SELECT

golden：`tests/pg_setop_roundtrip.rs`（10 个用例）。

- 括号 SELECT（`select_with_parens`，用户规则 1666/1667）：
  - `'(' select_no_parens ')'` → `$$ = $2`；
  - `'(' select_with_parens ')'` → `$$ = $2`（多层括号继续向内剥离）。
  - 括号**不产生 AST 节点**（与上游一致）；`select_clause: select_with_parens`
    （用户规则 1677）→ `$$ = $1`。此前的静默桩与
    `parenthesized SELECT is not supported` 防线随之移除（防线仍在，改为内部
    错误文案 `select_clause is not a SELECT`）。
- 集合运算（`simple_select` 用户规则 1682/1683/1684）直译为上游 `makeSetOp`：
  - `select_clause UNION set_quantifier select_clause` → `makeSetOp(SETOP_UNION,
    $3 == ALL, $1, $4)`；
  - `INTERSECT` / `EXCEPT` 同构（`SETOP_INTERSECT` / `SETOP_EXCEPT`）。
  - 优先级/结合性完全由上游 `%left UNION EXCEPT`（同级、左结合）与
    `%left INTERSECT`（更高）决定，不额外手写：`a UNION b INTERSECT c` =
    `a UNION (b INTERSECT c)`；`a UNION b UNION c` = `(a UNION b) UNION c`；
    `a UNION b EXCEPT c` = `(a UNION b) EXCEPT c`。
  - `all = set_quantifier == ALL`：`UNION ALL` 记 `true`；`UNION DISTINCT`
    与默认量词都记 `false`（上游同样只存 `all`）。
  - `makeSetOp` 镜像 `ast::make_set_op`：要求两侧都是 `Node::SelectStmt`，
    否则 `yyerror` + `YYERROR`（锚在运算符 `@2`）。
- ORDER BY / LIMIT 作用于整个集合运算：`select_no_parens: select_clause …`
  的三条非 WITH 产生式（1670–1672）调用
  `SelectStmt::insert_select_options`，把 `sortClause`/`limitOffset`/
  `limitCount`/`limitOption` 写进**集合运算节点本身**（上游
  `insertSelectOptions((SelectStmt *) $1, …)` 同一语义）。因此
  `SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 3` 的 ORDER/LIMIT 在顶层
  Union 节点；`(… UNION …) ORDER BY …` 的括号在外层 ORDER 下冗余。
  右侧操作数自带的 ORDER/LIMIT 只能来自括号（`(SELECT … ORDER BY …)`）。
- AST（`src/dialect/pg/ast.rs`）：
  - `SelectStmt` 新增上游尾部四个字段：`op: SetOperation`、`all: bool`、
    `larg: Option<Box<SelectStmt>>`、`rarg: Option<Box<SelectStmt>>`
    （字段名与上游一致；上游 `SelectStmt *larg/rarg` 用 `Option<Box<_>>`，
    叶子为 `None`）。集合运算节点**没有 location 字段**（上游同），位置由
    叶子目标/表达式携带。
  - `SetOperation { None, Union, Intersect, Except }`（判别值 = 上游
    `SETOP_NONE/UNION/INTERSECT/EXCEPT`，`Default = None`）。
- unparse（`src/dialect/pg/unparse.rs`）：
  - `select_sql` 先判 `op != None` 走 `setop_sql`；`ORDER BY`/`LIMIT` 抽成
    `select_tail_sql`，叶子与集合运算节点共用（都渲染在尾部）。
  - 集合运算操作数按优先级最小化括号：`INTERSECT`(2) > `UNION/EXCEPT`(1) >
    叶子(3)。左操作数仅当子优先级更低时加括号；右操作数当子优先级 `<=` 父时
    加括号（左结合）；任一操作数自带 `ORDER BY`/`LIMIT`（只能来自括号 SELECT）
    时必须加括号，否则会被外层 `select_no_parens` 抢走。
  - `all = false` 不输出量词（`DISTINCT`/默认同形），`all = true` 输出 `ALL`；
    关键字 `UNION`/`INTERSECT`/`EXCEPT` 由 `op` 决定。
- 显式拒绝（本片新增 1 条；`values_clause` 在第八片 DML 切片改为直译）：
  - `simple_select: TABLE relation_expr` → `TABLE is not supported`。
- 第八片起 `values_clause` / `simple_select: values_clause` 已直译
  （`SelectStmt.values_lists`），`VALUES (…)` 可作为独立语句或集合运算操作数；
  详见 §4.7。第九片起 `WITH`/CTE、标量子查询、`EXISTS`、`IN (subquery)`、
  FROM 子查询也已直译（§4.8）；仍显式拒绝的 select 相邻形态：
  `ARRAY (subquery)`、子查询 `ANY`/`ALL`、`LATERAL`/函数表/`TABLESAMPLE`。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（22 条）；非 canonical 输入（`UNION DISTINCT`、冗余括号、
  `(… UNION …) ORDER BY …` 的外层括号）单独断言 canonical 文本。
- 负例 span：`SELECT 1 UNION` → `[9,14)`（UNION）；
  `SELECT 1 UNION ALL` → `[15,18)`（ALL）；
  `SELECT 1 UNION SELECT 2 UNION` → `[24,29)`（第二个 UNION）；
  未闭合 `SELECT 1 UNION (SELECT 2` → `[23,24)`（`2`）；
  空括号 `SELECT 1 UNION ()` → `[16,17)`（`)`）。
  注意：`SELECT 1 UNION SELECT` 是**合法**输入（`SELECT` 的空目标列表
  `opt_target_list` 为空，与上游语法一致），不作为负例。

## 4.7 切片八：DML（`INSERT` / `UPDATE` / `DELETE`）

golden：`tests/pg_dml_roundtrip.rs`（12 个用例）。

- `VALUES` / `valuesLists`（第七片曾显式拒绝，本片建模）：
  - `values_clause: VALUES '(' expr_list ')'` → 新建 `SelectStmt`，
    `values_lists = [Node::List(expr_list)]`（上游 `n->valuesLists =
    list_make1($3)`）；`values_clause: values_clause ',' '(' expr_list ')'`
    → 追加一行（`lappend`）。
  - `simple_select: values_clause` → `$$ = $1`。因此 `VALUES (1), (2)` 是
    合法顶层语句，也可作为集合运算操作数（`SELECT 1 UNION VALUES (2)`）。
  - canonical unparse：`VALUES (r1, …), (r2, …)`，尾部 `ORDER BY`/`LIMIT`
    与普通 SELECT 共用 `select_tail_sql`。
- `INSERT`：
  - `InsertStmt: opt_with_clause INSERT INTO insert_target insert_rest
    opt_on_conflict returning_clause` 直译上级字段装配：`relation`、`cols`、
    `select_stmt`、`on_conflict_clause`（`Node::OnConflictClause`）、
    `returning_list`、`with_clause`。
  - `insert_target`（`%type <range>`）：`qualified_name` / `qualified_name
    AS ColId`；上游 `makeRangeVar` 置 `inh = true`，本实现补同值，避免
    unparse 把目标表误渲染为 `ONLY t`。
  - `insert_rest`（`%type <istmt>`）：`SelectStmt`（`INSERT … VALUES` 或
    `INSERT … SELECT`，二者共用 `SelectStmt`）、
    `'(' insert_column_list ')' SelectStmt`、两种 `OVERRIDING override_kind
    VALUE_P SelectStmt`（`override_kind` 产出上游数值码，经
    `OverridingKind::from_code` 写入 `override_kind`）与 `DEFAULT VALUES`
    （`cols = NIL`、`select_stmt = Node::Empty` 对应上游 `NULL`）。
    `cols` 元素为 `ResTarget { name, indirection, val = NULL, location }`。
  - `opt_on_conflict` 两条非空形态直译：`DO UPDATE SET set_clause_list
    where_clause` → `OnConflictClause { action: Update, infer, target_list,
    where_clause, location = @1 }`；`DO NOTHING` → `action: Nothing`、
    `target_list = NIL`、`where = NULL`（`Node::Empty`）、`location = @1`。
  - `opt_conf_expr`（`%type <infer>`，union 成员 `infer`）：`'(' index_params
    ')' where_clause` → `InferClause { index_elems, where_clause, conname:
    None, location = @1 }`；`ON CONSTRAINT name` → `conname = Some`、
    `index_elems = NIL`、`where = NULL`；空 → `None`。
  - `returning_clause`：`RETURNING target_list` → `returning_list`；空 →
    `Vec::new()`（上游 `NIL`）。
  - `insert_column_list` ×2、`insert_column_item`、`opt_with_clause` ×2
    直译。`insert_column_item` 的 `opt_indirection` 非空（下标/`*`）显式
    拒绝（上游 `check_indirection` 至少拒绝 `A_Star`）。
- `UPDATE`：
  - `set_clause_list` / `set_clause` / `set_target` / `set_target_list`
    直译。`set_clause: set_target '=' a_expr` 把表达式写入
    `ResTarget.val`，返回单元素列表；`set_clause_list` 逗号拼接（上游
    `list_concat`）。
  - `set_clause: '(' set_target_list ')' '=' a_expr`（行赋值）为每个目标列
    构造 `MultiAssignRef { source = RHS 克隆, colno = 1..n, ncolumns }` 并写回
    `ResTarget.val`（上游共享 `source` 指针，Rust 镜像每项持一份克隆）。
  - `UpdateStmt` 装配 `relation` / `target_list` / `where_clause` /
    `from_clause`（`UPDATE … FROM from_list`）/ `returning_list` /
    `with_clause`。
- `DELETE`：
  - `DeleteStmt` 装配 `relation` / `using_clause`（`USING from_list`）/
    `where_clause` / `returning_list` / `with_clause`。
  - `using_clause: USING from_list` → `$$ = $2`；空 → `NIL`。
- `relation_expr_opt_alias` ×3（`relation_expr` / `relation_expr ColId` /
  `relation_expr AS ColId`）直译，为 UPDATE/DELETE 目标表挂别名。
- `where_or_current_clause`：`WHERE a_expr` → 表达式；空 → `Node::Empty`；
  `WHERE CURRENT OF cursor` 显式拒绝（`CurrentOfExpr` 未建模）。
- AST（`src/dialect/pg/ast.rs`）：
  - `Node::InsertStmt` / `Node::UpdateStmt` / `Node::DeleteStmt` /
    `Node::OnConflictClause` / `Node::MultiAssignRef`；
  - `InsertStmt { relation, cols, select_stmt, on_conflict_clause,
    returning_list, with_clause, override_kind }`（`on_conflict_clause`
    为 `Node::Empty` 或 `Node::OnConflictClause`；`override_kind` 三值）；
    `OnConflictClause { action, infer, target_list, where_clause, location }`、
    `InferClause { index_elems, where_clause, conname, location }`、
    `OnConflictAction::{Nothing, Update}`；
  - `UpdateStmt { relation, target_list, where_clause, from_clause,
    returning_list, with_clause }`；`MultiAssignRef { source, colno,
    ncolumns }`；
  - `DeleteStmt { relation, using_clause, where_clause, returning_list,
    with_clause }`；
  - `SelectStmt.values_lists`（`VALUES` 行列表，元素为 `Node::List`）；
  - `CoreYySType` 补 `istmt`（`InsertStmt`）、`onconflict`（`Node`）、
    `infer`（`Option<InferClause>`）、`with`（`Node` 占位）。
- 显式拒绝（仍不静默丢 DML 语义）：
  - `where_or_current_clause: WHERE CURRENT OF …` →
    `WHERE CURRENT OF is not supported`；
  - `insert_column_item` / `set_target` 的 indirection 在动作内防御性拒绝；
  - 多表书写形态（`UPDATE t1, t2 SET …`、`DELETE t1 FROM t1`）不是 PG
    语法，由 bison 语法错误响亮拒绝。
  - `ON CONFLICT` / `OVERRIDING` / `DEFAULT VALUES` / `UPDATE … FROM` /
    `DELETE … USING` / 多列赋值自第十三片起直译（§4.12）。
- unparse（`src/dialect/pg/unparse.rs`）：
  - `INSERT INTO <relation>[(cols)] [OVERRIDING USER|SYSTEM VALUE]
    VALUES …/SELECT …/DEFAULT VALUES [ON CONFLICT …] [RETURNING …]`
    （`<relation>` 复用 `rangevar_sql`，别名 `AS x`；`op`/集合运算源查询
    直接走 `select_sql`）；`ON CONFLICT` 目标渲染 `(cols) [WHERE …]` 或
    `ON CONSTRAINT name`，动作渲染 `DO NOTHING` / `DO UPDATE SET … [WHERE …]`；
  - `UPDATE <relation> SET col = expr, (a, b) = row, … [FROM …] [WHERE …]
    [RETURNING …]`（行赋值按 `MultiAssignRef` 的 `colno/ncolumns/source`
    重新折叠）；
  - `DELETE FROM <relation> [USING …] [WHERE …] [RETURNING …]`；
  - 未建模的异常字段组合非空时整句输出 `/* unsupported: … */`，不静默丢
    子句；`with_clause` 自第九片起以 `WITH …` 前缀重建（§4.8）。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（18 条，含多语句 `INSERT …; DELETE …`）；非 canonical 输入
  （`t(a)VALUES(1)`、`a=b+1` 等空白差异）单独断言 canonical 文本。
  第十三片的扩展形态（NATURAL/USING、行赋值、FROM/USING、ON CONFLICT、
  DROP INDEX/VIEW）见 §4.12 与 `tests/pg_dml_join_ext_roundtrip.rs`。
- 负例 span：`INSERT INTO` → `[7,11)`（INTO）；
  `INSERT INTO t VALUES` → `[14,20)`（VALUES）；
  `INSERT INTO t VALUES ()` → `[22,23)`（`)`）；
  `INSERT INTO t VALUES (1) RETURNING` → `[25,34)`（RETURNING）；
  `UPDATE t SET a =` → `[15,16)`（`=`）；
  `UPDATE t SET a = 1 WHERE` → `[19,24)`（WHERE）；
  `DELETE FROM` → `[7,11)`（FROM）；`DELETE FROM t WHERE` → `[14,19)`（WHERE）。
- 显式拒绝 span（仍保留）：`WHERE CURRENT OF` 锚 WHERE
  `[19,24)` / `[14,19)`；目标列下标锚列名 `[15,16)`。
  `ON CONFLICT`/`OVERRIDING`/`DEFAULT VALUES`/`UPDATE … FROM`/
  `DELETE … USING`/多列赋值自第十三片起直译，不再出现在拒绝清单。

## 4.8 切片九：CTE（`WITH`）与子查询

golden：`tests/pg_cte_subquery_roundtrip.rs`（17 个用例）。

- `WITH` 子句（`with_clause` / `cte_list` / `common_table_expr` /
  `opt_materialized` / `opt_name_list`）：
  - `with_clause: WITH cte_list` / `WITH_LA cte_list` →
    `WithClause { ctes, recursive: false, location: @1 }`；
    `WITH RECURSIVE cte_list` → `recursive: true`。`WITH_LA` 是词法器为
    `WITH TIME` / `WITH ORDINALITY` 合成的变体（CTE 可命名为 `TIME`），
    语义与 `WITH` 相同。
  - `cte_list`：`list_make1` / `lappend`（元素 `Node::CommonTableExpr`）。
  - `common_table_expr: name opt_name_list AS opt_materialized '('
    PreparableStmt ')' opt_search_clause opt_cycle_clause` → 直译
    `ctename` / `aliascolnames` / `ctematerialized` / `ctequery` /
    `search_clause` / `cycle_clause` / `location = @1`（CTE 名起点）。
    `PreparableStmt` 使 CTE 体可复用 SELECT / INSERT / UPDATE / DELETE。
  - `opt_materialized`：`CTEMaterialize::{Default,Always,Never}` ↔ 上游
    `CTEMaterializeDefault/Always/Never`（0/1/2）；`opt_name_list` 与
    `name_list` 产出 `Node::String` 列表（CTE 列名）。
  - `WITH` 挂载：`select_no_parens` 的 4 条 `with_clause select_clause …`
    产生式走 `SelectStmt::insert_select_options(..., with_clause)`（上游
    `insertSelectOptions` 的镜像，含“multiple WITH clauses not allowed”）；
    `opt_with_clause` 供三个 DML 入口直接写入 `with_clause`。
  - 递归 CTE 体未实现：`WITH RECURSIVE` 逐 CTE 以
    `query_references_relation(ctequery, ctename)` 检查表引用自引用
    （`FROM x`，含嵌套子查询），命中即 `yyerror` + `YYERROR`
    （`recursive CTE is not supported`，锚在 `RECURSIVE`）；非递归的
    `WITH RECURSIVE` 仍按语法接受。
  - `SEARCH DEPTH/BREADTH …` 与 `CYCLE …` 各 2 条非空产生式改为显式拒绝
    （`SEARCH`/`CYCLE clause in CTE is not supported`），空形态返回
    `Node::Empty`；`CTESearchClause`/`CTECycleClause` 未建模。
- FROM 子查询（`table_ref: select_with_parens opt_alias_clause`）：
  - `RangeSubselect { lateral: false, subquery, alias, location }`；
    `subquery` 是括号 SELECT 的 `Node::SelectStmt`；别名沿用
    `alias_clause`（列别名表仍显式拒绝）。`location` 是本镜像的受控扩展
    （上游无该字段，见 DEVIATIONS D-36）。
  - `LATERAL_P select_with_parens …` 继续显式拒绝（`LATERAL subquery in
    FROM is not supported`）；`LATERAL` 函数表/XMLTABLE 同理。
- 子查询表达式（`SubLink`）：
  - `c_expr: select_with_parens %prec UMINUS` → `EXPR_SUBLINK`，
    `testexpr = NULL`、`operName = NIL`、`location = @1`（`(`）；
  - `c_expr: EXISTS select_with_parens` → `EXISTS_SUBLINK`，
    `location = @1`（`EXISTS`）；
  - `in_expr: select_with_parens` → 先构造只填 `subselect` 的占位
    `SubLink`；`a_expr IN_P in_expr` 检测到 `SubLink` 后填
    `ANY_SUBLINK` / `subLinkId = 0` / `testexpr = 左值` / `operName = NIL`
    / `location = @2`（`IN`）；表达式列表仍走标量 `A_Expr(AEXPR_IN)`。
  - `a_expr NOT_LA IN_P in_expr` 的 SubLink 形态 → `NOT (SubLink ANY)`，
    `makeNotExpr(…, @2)` 与 `SubLink.location` 同为 `NOT` 位置。
  - 显式拒绝：`ARRAY (subquery)` → `ARRAY subquery is not supported`
    （锚 `ARRAY`）；`a_expr subquery_Op sub_type select_with_parens`（ANY/
    SOME/ALL 子查询）→ `ANY/ALL subquery is not supported`（锚 `sub_type`）；
    `a_expr subquery_Op sub_type '(' a_expr ')'` →
    `ANY/ALL with parenthesized expression is not supported`；
    `select_with_parens indirection` 仍走 `c_expr form is not supported`。
  - 子查询 `SubLink` 不能直接引用未建模的 `A_Indirection`，也不支持
    `= ANY (array)`（`AEXPR_OP_ANY/ALL` 未译）。
- AST（`src/dialect/pg/ast.rs`）：
  - `Node::{WithClause, CommonTableExpr, RangeSubselect, SubLink}`；
  - `WithClause { ctes, recursive, location }`；
  - `CommonTableExpr { ctename, aliascolnames, ctematerialized, ctequery,
    search_clause, cycle_clause, location }`；`CTEMaterialize`；
  - `RangeSubselect { lateral, subquery, alias, location }`；
  - `SubLink { sub_link_type, sub_link_id, testexpr, oper_name, subselect,
    location }` 与 `SubLinkType`（上游判别值顺序）；
  - `SelectStmt.with_clause`（新字段）；`InsertStmt/UpdateStmt/DeleteStmt`
    的 `with_clause` 由占位改为真实装配；
  - `query_references_relation()`：递归 CTE 体自引用检测（只匹配
    `RangeVar`，避免同名列引用误判）。
- unparse（`src/dialect/pg/unparse.rs`）：
  - `WITH [RECURSIVE] cte [(cols)] AS [MATERIALIZED|NOT MATERIALIZED]
    (query), …`，CTE 体走 `stmt_sql`（支持 DML 体）；
  - `FROM (select) [AS alias]`（`RangeSubselect`；`lateral` 手工构造时
    输出 `/* unsupported: LATERAL */` 标记）；
  - 标量 `(select)`、`EXISTS (select)`、`<expr> IN (select)`；`NOT IN`
    由外层 `BoolExpr NOT` 在位置相同（`SubLink.location == NOT location`）
    时还原为中缀 `NOT IN`，否则按前缀 `NOT …` 渲染（保持 AST 位置同构）；
  - `WITH` 前缀在 SELECT/VALUES/集合运算与 DML 语句上重建；集合运算操作数
    自带 `WITH` 时强制加括号（`setop_operand_has_tail`），避免子句被外层抢走。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（22 条）；`WITH time …`（WITH_LA）与非 canonical 空白差异
  单独断言。
- 负例 span：`WITH x AS ()` / `WITH x (a AS …` / `SELECT (SELECT 1` /
  `SELECT a IN (SELECT 1` / `SELECT * FROM (SELECT 1` 均为 `syntax error`。
- 显式拒绝 span：递归 CTE 锚 `RECURSIVE` `[5,14)`；`SEARCH` `[21,27)`；
  `CYCLE` `[21,26)`；`LATERAL` 子查询 `[14,21)` / `[21,28)`；
  `ANY`/`SOME`/`ALL` 锚 `[11,14)` / `[11,15)`；`ARRAY` 锚 `[7,12)`。

## 4.9 切片十：基础 DDL（`CREATE TABLE` / `CREATE INDEX` / `DROP TABLE` / `ALTER TABLE`）

golden：`tests/pg_ddl_roundtrip.rs`（15 个用例）。

- `CREATE TABLE [IF NOT EXISTS] [schema.]tbl (…)`（用户规则 445/446）：
  - `CreateStmt` 字段：`relation`（`inh = true`，`relpersistence = 'p'`）/
    `tableElts` / `if_not_exists`；`inhRelations` / `partspec` / `ofTypename` /
    `accessMethod` / `options` / `oncommit` / `tablespacename` / `partbound`
    保留默认值。
  - `tableElts` 元素：`Node::ColumnDef` 或表级 `Node::Constraint`；
    `TableElementList` ×2、`TableElement` 的列/表约束两条直译，
    `TableLikeClause`（`LIKE`）显式拒绝。
  - `columnDef`（472）：`ColumnDef { colname, typeName, constraints,
    location }`；`opt_column_storage` / `opt_column_compression` 的空形态
    返回空串、非空形态显式拒绝；`create_generic_options` 的 `OPTIONS (…)`
    显式拒绝。PG 16 的 `SplitColQualList` 把全部 `Constraint`（含 `DEFAULT`）
    保留在 `constraints` 中，因此 `raw_default` / `cooked_default` 恒为
    `Node::Empty`（与上游一致）。
  - 列约束 `ColConstraint` / `ColConstraintElem`：`NOT NULL` / `NULL` /
    `UNIQUE [NULLS [NOT] DISTINCT]` / `PRIMARY KEY` / `DEFAULT b_expr`；
    `CONSTRAINT name …` 把 `conname` 与 `location`（`CONSTRAINT` 起点）写入
    同一 `Constraint`。`CHECK` / `GENERATED` ×2 / `REFERENCES` /
    `ConstraintAttr`（`DEFERRABLE` 等）/ `COLLATE` 显式拒绝。
  - 表约束 `TableConstraint` / `ConstraintElem`：`PRIMARY KEY (cols)` /
    `UNIQUE [NULLS [NOT] DISTINCT] (cols)`（`keys` 为 `Node::String` 列表）；
    `CHECK` / `UNIQUE USING INDEX` / `PRIMARY KEY USING INDEX` / `EXCLUDE` /
    `FOREIGN KEY` 显式拒绝；`INCLUDE` / `WITH (…)` / `USING INDEX
    TABLESPACE` / 约束属性（`DEFERRABLE` 等）同样显式拒绝。
  - 尾随子句：`OptInherit`（`INHERITS`）、`PartitionSpec`（`PARTITION BY`）、
    `table_access_method_clause`（`USING method`）、`OptWith` 的
    `WITH (…)`、`OnCommitOption`（`ON COMMIT`）、`OptTableSpace`
    （`TABLESPACE`）全部显式拒绝；`OptWith` 的 `WITHOUT OIDS` 是上游
    no-op（`NIL`），接受并 canonical 化掉。`OptTemp` 的空形态直译为 `'p'`，
    `TEMP`/`TEMPORARY`/`UNLOGGED`/`GLOBAL`/`LOCAL` 由 `CreateStmt` 检查并
    显式拒绝。
  - `CREATE TABLE … OF type` / `PARTITION OF` 的 `CreateStmt` 非基础形态
    动作桩返回 `Node::Empty`，由 `stmt: CreateStmt` 校验显式拒绝；
    `CreateAsStmt`（`CREATE TABLE … AS`）与 `CreateForeignTableStmt` 在
    `stmt` 入口直接拒绝。
- 基础类型名（第十片白名单）：
  - `Numeric`：`INT`/`INTEGER` → `SystemTypeName("int4")`、
    `SMALLINT` → `int2`、`BIGINT` → `int8`、`BOOLEAN` → `bool`、
    `NUMERIC[(p[,s])]` → `numeric` + 整数 `typmods`；`REAL`/`FLOAT`/
    `DOUBLE PRECISION`/`DECIMAL`/`DEC` 显式拒绝。
  - `Character` / `CharacterWithLength` / `CharacterWithoutLength`：
    仅 `VARCHAR[(n)]`；`CHARACTER`/`CHAR`/`NATIONAL`/`NCHAR` 显式拒绝。
  - `ConstDatetime`：`TIMESTAMP[(p)]`；`TIME` ×2 与 `WITH/WITHOUT TIME
    ZONE` 显式拒绝。`DATE` / `TEXT` / `BOOL` / `UUID` 经 `GenericType`
    白名单（`simple_type_name`）接受；未知名与限定类型名
    （`pg_catalog.int4`）显式拒绝。
  - `Typename` / `opt_array_bounds`：数组维度（`int[]` / `int ARRAY`）与
    `SETOF` 显式拒绝；`opt_type_modifiers` 直译为表达式列表，由
    `Numeric` 校验全为整数常量。
- `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] [name] ON
  tbl (col [ASC|DESC] [NULLS FIRST|LAST], …)`（1073/1074）：
  - `IndexStmt` 装配 `unique` / `if_not_exists` / `idxname`（`opt_single_name`
    空串 → `None`）/ `relation` / `accessMethod`（空形态 `"btree"`）/
    `indexParams` / `nulls_not_distinct`。
  - `index_params` ×2、`index_elem` 的列形态、`index_elem_options`
    第一形态（`opt_collate` 空、`opt_qualified_name` 空、`opt_asc_desc` /
    `opt_nulls_order` 复用既有 `<ival>`）直译；表达式索引、函数索引、
    操作符类形态显式拒绝。
  - `CONCURRENTLY`、`USING method`、`INCLUDE`、`COLLATE`、`WITH (…)`、
    `TABLESPACE`、`NULLS` 处理、部分索引 `WHERE` 全部显式拒绝。
- `DROP {TABLE|VIEW|INDEX} [CONCURRENTLY] [IF EXISTS] name[, …]
  [RESTRICT|CASCADE]`（891/892、895/896）：
  - `object_type_any_name` 的 `TABLE`/`VIEW`/`INDEX` 分别直译为
    `ObjectType::{Table,View,Index}`；其余对象类型保持 `ObjectType::Unknown`
    由 `DropStmt` 动作显式拒绝（消息
    `only DROP TABLE/VIEW/INDEX is supported`）；`DROPStmt` 的其余 8 条
    产生式（`drop_type_name` / `TYPE` / `DOMAIN` / 等）同样显式拒绝。
  - `DROP INDEX CONCURRENTLY [IF EXISTS] any_name_list …` ×2 直译：
    `remove_type = Index`、`concurrent = true`。
  - `any_name_list` ×2、`any_name` ×2、`attrs` ×2 直译：`objects` 的元素是
    `Node::List`（限定名 `String` 列表），与上游“列表的列表”形状一致。
    `opt_drop_behavior` ×3 直译（`RESTRICT` 默认、`CASCADE`）。
- `ALTER TABLE [IF EXISTS] tbl ADD [COLUMN] col type /
  DROP [COLUMN] col`（274–295、301–304、320/321）：
  - `AlterTableStmt` 前两条（普通 / `IF EXISTS`）装配 `relation` / `cmds` /
    `objtype = OBJECT_TABLE` / `missing_ok`；其余 19 条（`ALTER INDEX` /
    `SEQUENCE` / `VIEW` / `MATERIALIZED VIEW` / `FOREIGN TABLE` /
    `PARTITION` / `TABLESPACE`）动作桩返回 `Node::Empty`，由
    `stmt: AlterTableStmt` 校验显式拒绝。
  - `alter_table_cmds` ×2 直译并校验每个元素必须是 `Node::AlterTableCmd`；
    `alter_table_cmd` 只直译 `ADD [COLUMN] [IF NOT EXISTS] columnDef` ×4 与
    `DROP [COLUMN] [IF EXISTS] ColId [behavior]` ×2；其余 52 条产生式保持
    桩，由 `alter_table_cmds` 的校验统一显式拒绝
    （`ALTER TABLE subcommand is not supported`）。
- AST（`src/dialect/pg/ast.rs`）：
  - `Node::{CreateStmt, ColumnDef, Constraint, IndexStmt, DropStmt,
    AlterTableStmt, AlterTableCmd, IndexElem}`；
  - `TypeName { names, type_oid, setof, pct_type, typmods, typemod,
    array_bounds, location }`；`ColumnDef` / `Constraint` / `IndexElem` /
    `IndexStmt` / `CreateStmt` / `DropStmt` / `AlterTableStmt` /
    `AlterTableCmd` 按上游字段（Rust 风格命名）；枚举
    `ConstrType` / `ObjectType` / `DropBehavior` / `OnCommitAction` /
    `AlterTableType`；
  - `CoreYySType` 补 `typnam` / `ielem` / `objtype` / `dbehavior` /
    `boolean` / `partspec` / `oncommit`；辅助函数
    `system_type_name` / `simple_type_name` / `make_int_const` /
    `typmod_ints` / `index_elems_from_nodes`。
- unparse（`src/dialect/pg/unparse.rs`）：
  - `CREATE TABLE [IF NOT EXISTS] rel (col type [约束], …)`；类型名
    canonical 化（`INT`→`INTEGER`、`INT2`/`SMALLINT` 等；`BOOL` 与
    `BOOLEAN` 保持两种拼写以维持 AST 的 `names` 差异）；`NUMERIC(p, s)`
    / `VARCHAR(n)` / `TIMESTAMP(p)` 保留 typmod；
  - 列约束按 AST 顺序渲染 `[CONSTRAINT name] NOT NULL / NULL /
    DEFAULT expr / UNIQUE [NULLS NOT DISTINCT] / PRIMARY KEY`；表级约束
    渲染 `[CONSTRAINT name] PRIMARY KEY (a, b)` / `UNIQUE [NULLS NOT
    DISTINCT] (…)`；
  - `CREATE [UNIQUE] INDEX [IF NOT EXISTS] [name] ON rel (col [ASC|DESC]
    [NULLS FIRST|LAST], …) [NULLS NOT DISTINCT]`；
  - `DROP {TABLE|VIEW|INDEX} [CONCURRENTLY] [IF EXISTS] name[, …]
    [CASCADE]`（`RESTRICT` 省略；`CONCURRENTLY` 仅 INDEX）；
  - `ALTER TABLE [IF EXISTS] rel ADD COLUMN … / DROP COLUMN …`（多命令
    逗号分隔，`RESTRICT` 省略）；
  - 未建模/解析期拒绝的字段非空时整句输出 `/* unsupported: … */`。
- roundtrip 口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节
  位置）同构（18 条，含多语句 `CREATE TABLE …; DROP TABLE …`）；非 canonical
  输入（`INT`、`ADD a TEXT`、`DROP … RESTRICT`、`if exists` 小写等）单独
  断言 canonical 文本。
- 负例 span：`CREATE TABLE` 锚 `TABLE` `[7,12)`；`CREATE TABLE t (` 锚 `(`
  `[15,16)`；`CREATE TABLE t (a)` 锚 `)` `[17,18)`；`DROP TABLE` 锚
  `[5,10)`；`ALTER TABLE t ADD COLUMN a` 锚列名 `[25,26)`。
- 显式拒绝 span/文案（部分）：`FOREIGN KEY` / `CHECK` / `GENERATED` /
  `PARTITION BY` / `TABLESPACE` / `INHERITS` / `ON COMMIT` 锚在对应关键字；
  `CREATE TABLE AS` / `CREATE FOREIGN TABLE` 在 `stmt` 入口锚 `CREATE`
  `[0,6)`；`EXCLUDE` 锚 `EXCLUDE`；`USING INDEX`（`ExistingIndex`）锚
  `USING`；约束属性锚 `DEFERRABLE`；`COLLATE` 锚 `COLLATE`；类型
  `REAL` / `DECIMAL` / `TIME` / `CHAR` / 未知名锚类型名；数组锚 `[`；
  `WITH TIME ZONE` 锚 `WITH`；索引 `CONCURRENTLY` / `USING` / `INCLUDE` /
  `WHERE` / 表达式索引 / `COLLATE` 分别锚各自关键字；
  `ALTER INDEX …` 锚整个 `ALTER` 语句；`ALTER TABLE` 的非 ADD/DROP 子命令
  锚子命令起点。`DROP INDEX` / `DROP VIEW` 自第十三片起支持（§4.12）。

## 4.10 切片十一：`CASE` / `CAST`+`::` / `COLLATE` / 行构造器 / 类型化字面量 / `IS TRUE` / `^`

golden：`tests/pg_case_cast_roundtrip.rs`（14 个用例）。

- `CASE`（`case_expr` / `when_clause_list` / `when_clause` / `case_default` /
  `case_arg`，用户规则 2260–2267）直译上游 `CaseExpr`/`CaseWhen`：
  - `CaseExpr { casetype: 0, casecollid: 0, arg, args, defresult, location: @1 }`；
    `CaseWhen { expr, result, location: @1 }`；
  - 搜索形态 `CASE WHEN …` 的 `case_arg` 为空 → `arg = Node::Empty`；简单形态
    `CASE x WHEN …` 的 `arg` 是操作数；
  - 无 `ELSE` 时 `defresult = Node::Empty`（上游 `NULL`），与 `ELSE NULL`
    （`A_Const` 空值）在 AST 中不同，canonical unparse 也区分；
  - `c_expr: case_expr` 由显式拒绝改为 `$$ = $1`，因此 `CASE` 可出现在
    target/WHERE/HAVING/GROUP BY/ORDER BY/ON/函数实参中，且是原子表达式。
- `CAST(expr AS type)` 与 `expr::type` 共用 `TypeCast { arg, type_name,
  location }`：
  - `a_expr TYPECAST Typename` / `b_expr TYPECAST Typename` → `location = @2`
    （`::`）；`CAST '(' a_expr AS Typename ')'` → `location = @1`（`CAST`）；
  - 类型名走第十片的 `Typename` 白名单（`INTEGER/SMALLINT/BIGINT/BOOLEAN/
    NUMERIC(p[,s])/VARCHAR[(n)]/TEXT/BOOL/DATE/TIMESTAMP[(p)]/UUID`）；
    `REAL/FLOAT/DECIMAL/DEC/TIME/CHAR`/数组/`SETOF`/限定名/未知名由类型族
    既有拒绝臂响亮报错；
  - `func_expr: func_expr_common_subexpr` 与 `func_expr_windowless` 的同一
    产生式原先一律拒绝；现在只放行 `Node::TypeCast`，其余 SQL 特殊函数语法
    （`COALESCE`/`NULLIF`/`EXTRACT`/`CURRENT_DATE` 等）仍显式拒绝，文案更新为
    `SQL function syntax is not supported (only generic function calls and CAST)`。
- `COLLATE`：`a_expr COLLATE any_name` → `CollateClause { arg, collname,
  location: @2 }`；`collname` 复用 `any_name`（`Node::String` 列表，支持
  `s.c`）。上游 `%left COLLATE` 的优先级（高于算术/比较、低于 `::`）由语法
  自动处理；unparse 按同一优先级最小化括号。
- 行构造器：
  - `row` / `explicit_row`（`ROW '(' expr_list ')'`、`ROW '(' ')'`）与
    `implicit_row`（`'(' expr_list ',' a_expr ')'`）直译为表达式列表
    （`ROW '(' ')'` → 空列表）；
  - `c_expr: explicit_row` → `RowExpr { args, row_typeid: 0,
    row_format: ExplicitCall, colnames: NIL, location: @1 }`；
    `c_expr: implicit_row` → 同结构但 `row_format = ImplicitCast`
    （上游用该字段区分 `ROW(a,b)` 与 `(a,b)`，是唯一形态信息）；
  - 因此 `(a, b) = (c, d)`、`(a, b) IS NULL`、`a IN (ROW(1,2))`、
    `ROW(1)` / `ROW()` 均可解析。
- `IS [NOT] TRUE/FALSE/UNKNOWN` ×6（用户规则 1999–2004）→
  `BooleanTest { arg, booltesttype, location: @2 }`；`BoolTestType` 六值与
  上游同序。`IS` 优先级沿用 `%nonassoc IS`（高于 NOT/AND，低于比较）。
- `^`：`a_expr '^' a_expr` 与 `b_expr '^' b_expr` →
  `A_Expr { Op, "^", lexpr, rexpr, location: @2 }`；结合性/优先级沿用
  `%left '^'`（高于 `* / %`，低于一元 `-`，左结合），`2 ^ 3 ^ 4` =
  `(2 ^ 3) ^ 4`，`-2 ^ 2` = `(-2) ^ 2`。
- 类型化字面量（`AexprConst`）：
  - `func_name Sconst`：`makeTypeNameFromNameList` + `makeStringConstCast`；
    仅接受 GenericType 白名单（`text`/`bool`/`date`/`uuid`，因此 `DATE
    '2020-01-01'`、`TEXT 'x'` 可用），其余名字显式拒绝
    `typed literal type is not supported`；AST 中 `TypeCast.location` 与
    字符串常量同位置（上游行为）；
  - `ConstTypename Sconst`：`ConstTypename` 的 `Numeric` / `ConstCharacter` /
    `ConstDatetime` 直译为 `$$ = $1`（`TIMESTAMP '…'`、`NUMERIC(10,2)
    '1.5'`、`VARCHAR 'x'`），`ConstBit` 显式拒绝
    `BIT types are not supported`；
  - `ConstCharacter` 的两条直译（VARCHAR 白名单由 `CharacterWithLength` /
    `CharacterWithoutLength` 校验）；
  - `func_name '(' func_arg_list opt_sort_clause ')' Sconst`（带类型修饰符的
    通用类型化字面量，如 `text(10) 'x'`）显式拒绝
    `type modifier in typed literal is not supported`；
  - `ConstInterval` 本就拒绝 `INTERVAL types are not supported`，其两条
    `AexprConst` 产生式也改为同一显式拒绝（原为静默桩；路径实际不可达，
    保持响亮）。
- AST（`src/dialect/pg/ast.rs`）：`Node::{CaseExpr, CaseWhen, TypeCast,
  CollateClause, BooleanTest, RowExpr}`；结构按上游字段镜像；
  `BoolTestType` 六值；辅助 `make_type_cast` / `make_string_const_cast` /
  `type_name_from_names`；`query_references_relation` 递归覆盖新节点
  （递归 CTE 自引用检测不漏）。
- unparse（`src/dialect/pg/unparse.rs`）：
  - 优先级链补 `COLLATE` / `TYPECAST`：`OR < AND < NOT < IS < 比较 <
    BETWEEN/IN/LIKE < Op < +- < */% < ^ < COLLATE < UMINUS < TYPECAST`；
  - `CASE [arg] WHEN … THEN … [ELSE …] END`；`CASE` 是原子形态；
  - `TypeCast` 按 `location` 相对参数位置还原三种书写形态（类型化字面量 /
    `CAST(… AS …)` / `expr::type`），从而三种输入都能通过含字节位置的
    span 同构；类型名 canonical 化（`INT`→`INTEGER` 等）；
  - `CollateClause` → `arg COLLATE name`（首段 `ColId`、后续 `ColLabel` 引号
    口径）；`BooleanTest` → `arg IS [NOT] TRUE/FALSE/UNKNOWN`；
  - `RowExpr` → 显式 `ROW(a, b)` / 隐式 `(a, b)`（按 `row_format`，否则
    AST 漂移）；`row_typeid`/`colnames` 非默认时标记 unsupported；
  - 子集外节点仍输出 `/* unsupported: … */`。
- roundtrip 口径：canonical 输入（含 `CAST`/`::`/类型化字面量三种形态与
  规范化类型拼写）的 `parse -> unparse -> parse` AST（含字节位置）同构
  （59 条）；非 canonical 输入（`INT '5'`、`a::int`、`(2 ^ 3) ^ 4`、
  `a COLLATE "C"` 等）单独断言 canonical 文本。
- 负例 span：`SELECT CAST(a)` 锚 `)` `[13,14)`；`SELECT a::` 锚 `::`
  `[8,10)`；`SELECT CASE END` 锚 `END` `[12,15)`；`SELECT ROW(` 锚 `(`
  `[10,11)`；`SELECT a ^` 锚 `^` `[9,10)`。
- 显式拒绝 span/文案：`a::real` → `floating-point types are not supported`
  `[10,14)`；`a::mytype` → `type name is not supported` `[10,16)`；
  `CAST(a AS int[])` → `array types are not supported` `[20,21)`；
  `INTERVAL '1 day'` `[7,15)`、`BIT '1'` `[7,14)`、`TIME '10:00'` `[7,11)`；
  `mytype 'x'` → `typed literal type is not supported` `[7,13)`；
  `text(1) 'x'` → `type modifier in typed literal is not supported` `[7,11)`；
  `COALESCE(a, b)` 沿用 SQL 特殊函数文案 `[7,21)`；`SIMILAR TO` /
  `IS DISTINCT FROM` 等仍走 `a_expr form is not supported`。
  注：`SELECT a COLLATE` 是合法输入（`collate` 为保留字但可作 `ColLabel`
  别名 → `a AS collate`），与上游一致，不作为负例。

## 4.11 切片十二：窗口 / `FILTER` / 聚合 `DISTINCT` / `WITHIN GROUP`

golden：`tests/pg_window_roundtrip.rs`（17 个用例）。

- 支持面：
  - `over_clause`：`OVER ()`、`OVER (PARTITION BY … [ORDER BY …] [frame])`、
    `OVER w`（命名引用）；`window_specification` 的 `refname` 支持继承
    `OVER (w ORDER BY …)`；
  - `WINDOW w AS (…)`（`SelectStmt.windowClause`，可多个定义）；
  - frame：`ROWS`/`RANGE`/`GROUPS`；单边界（`UNBOUNDED PRECEDING`、
    `n PRECEDING`、`CURRENT ROW`）与 `BETWEEN … AND …`
    （`UNBOUNDED PRECEDING/FOLLOWING`、`CURRENT ROW`、`n PRECEDING/FOLLOWING`）；
    `EXCLUDE CURRENT ROW`/`GROUP`/`TIES`/`NO OTHERS`；
  - `FILTER (WHERE expr)`；聚合 `DISTINCT`/`ALL`（`ALL` 与默认同形）；
    `WITHIN GROUP (ORDER BY …)`；窗口函数出现在投影与 `ORDER BY`。
- AST：`WindowDef`（字段名对齐 `parsenodes.h`）+ `FRAMEOPTION_*` 位掩码常量；
  `Node::WindowDef`（`WINDOW` 定义列表元素）；`FuncCall` 既有字段
  `agg_order`/`agg_filter`/`over`/`agg_within_group`/`agg_distinct` 全部启用。
- 上游互斥检查逐条直译：`WITHIN GROUP` 与聚合内 `ORDER BY` / `DISTINCT` /
  `VARIADIC` 互斥；frame 非法组合（起点 `UNBOUNDED FOLLOWING`、终点
  `UNBOUNDED PRECEDING`、`CURRENT ROW` 起点带前置行、`FOLLOWING` 起点带
  前置/当前行、单边界 `n FOLLOWING`）均 `yyerror` + `YYERROR`，文案与上游一致。
- unparse：`OVER w` / `OVER (<spec>)`；`WINDOW name AS (<spec>)`；frame 按
  位掩码还原（`BETWEEN` 位决定单/双边界；`EXCLUDE` 位还原；`NO OTHERS` 与
  缺省同为零位，canonical 省略）；`DISTINCT`/`ALL`/`WITHIN GROUP`/`FILTER`/
  `OVER` 按 PG 语法顺序重建；`OVER` 位置（`(` 或名字）与 frame 表达式位置
  保持，`parse -> unparse -> parse` AST 同构。
- 仍显式拒绝：`VARIADIC` 实参、命名实参（`f(a => 1)`）；函数表
  （`FROM f()`）等不在本片范围。
- 负例：`ROWS BETWEEN UNBOUNDED FOLLOWING AND CURRENT ROW`、单边界
  `ROWS UNBOUNDED FOLLOWING`、`ROWS 1 FOLLOWING`、`BETWEEN CURRENT ROW AND
  1 PRECEDING`、`BETWEEN 1 FOLLOWING AND CURRENT ROW`、终点
  `UNBOUNDED PRECEDING`、`DISTINCT … WITHIN GROUP`、聚合内 `ORDER BY` 与
  `WITHIN GROUP` 并存，均带上游文案。

## 4.12 切片十三：DML + JOIN 扩展

golden：`tests/pg_dml_join_ext_roundtrip.rs`（13 个用例）。

- `NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN`：`joined_table` 两条
  NATURAL 产生式从显式拒绝改为直译（`is_natural = true`，`using/quals`
  留空）。`INNER`/`OUTER` 仍是噪音词，canonical 输出省略
  （`NATURAL JOIN` / `NATURAL LEFT JOIN` / …）。
- `JOIN … USING (col, …) [AS alias]`：`join_qual` 的 `%type` 改为
  `<jqual>`，产出 `JoinQual::{On,Using}`；`joined_table` 按枚举装配
  `using_clause` / `join_using_alias` / `quals`。空列名列表与缺括号由
  bison 语法错误拒绝（`USING ()` / `USING`）。
- `UPDATE … SET (a, b) = <row>`：`set_clause` 行形态构造
  `MultiAssignRef { source, colno, ncolumns }`，每列一个 `ResTarget`；
  unparse 按 `colno/ncolumns/source` 把连续目标重新折叠为
  `(a, b) = <source>`。右侧缺失为语法错误。
- `UPDATE … FROM from_list`：`UpdateStmt.from_clause` 直译；unparse 在
  `SET` 之后、`WHERE` 之前输出 `FROM …`。
- `DELETE FROM … USING from_list`：`using_clause` 直译；unparse 在目标表
  之后、`WHERE` 之前输出 `USING …`。
- `INSERT … ON CONFLICT`：
  - `OnConflictClause { action, infer, target_list, where_clause, location }`、
    `InferClause { index_elems, where_clause, conname, location }`；
  - 目标 `(index_params) [WHERE …]` 与 `ON CONSTRAINT name` 均直译；
  - `DO NOTHING` / `DO UPDATE SET set_clause_list [WHERE …]`；
  - unparse 顺序：`ON CONFLICT <target> DO …`，推断谓词与动作谓词分别
    重建。缺 `DO`、缺 `SET`、`DO NOTHING WHERE …`、`ON CONFLICT ()` 均为
    语法错误。
- `INSERT … DEFAULT VALUES`：`select_stmt = Node::Empty`（上游 `NULL`）；
  unparse 输出 `DEFAULT VALUES`；带目标列的 `(cols) DEFAULT VALUES` 是
  语法错误（与上游产生式一致）。
- `INSERT … OVERRIDING {USER|SYSTEM} VALUE`：`override_kind` 规则产出
  上游数值码（1/2），`OverridingKind::from_code` 写入 `InsertStmt.override`；
  unparse 在列清单之后、源查询之前输出。
- `DROP INDEX [CONCURRENTLY] [IF EXISTS] name[, …] [CASCADE]`、
  `DROP VIEW [IF EXISTS] name[, …]`：`object_type_any_name` 的
  `VIEW`/`INDEX` 直译，`DROP INDEX CONCURRENTLY` 两条产生式置
  `concurrent = true`；其余对象类型仍显式拒绝。
- roundtrip 口径：canonical 输入（26 条）的 `parse -> unparse -> parse`
  AST（含字节位置）同构；非 canonical 输入（`NATURAL INNER JOIN`、
  `USING(a,b)`、`SET(a,b)=(1,2)` 空白差异）单独断言 canonical 文本。
- 负例：`USING ()`、`NATURAL CROSS JOIN`、缺 `DO`/缺 `SET` 的
  `ON CONFLICT`、`ON CONFLICT ()`、`(cols) DEFAULT VALUES`、
  `OVERRIDING USER VALUES`、`UPDATE t SET (a, b) =`、`DROP INDEX` 均
  语法错误（span 按 bison 末 token 锚定）。


## 4.13 切片十四：高级 DDL

golden：`tests/pg_ddl_advanced_roundtrip.rs`（15 个用例，正例 + 负例）。

- `CHECK (…)`：列级 `ColConstraintElem: CHECK '(' a_expr ')' opt_no_inherit`
  与表级 `ConstraintElem: CHECK '(' a_expr ')' ConstraintAttributeSpec` 直译，
  `Constraint { contype: Check, raw_expr, is_no_inherit }`；表级约束属性
  （`DEFERRABLE`/`NOT VALID`/`NO INHERIT`）仍由 `ConstraintAttributeSpec`
  显式拒绝。
- `FOREIGN KEY`：列级 `REFERENCES qualified_name opt_column_list key_match
  key_actions` 与表级 `FOREIGN KEY (cols) REFERENCES …` 直译。`Constraint`
  新增 `pktable`/`fk_attrs`/`pk_attrs`/`fk_matchtype`/`fk_upd_action`/
  `fk_del_action`/`fk_del_set_cols`；`key_action` 产出上游 `FKCONSTR_ACTION_*`
  字符码，`key_actions` 组合 update/delete。`MATCH PARTIAL`（上游本就报错）、
  `ON UPDATE SET NULL/DEFAULT (cols)`（上游仅允许 ON DELETE 带列）显式拒绝。
- `GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY`：`generated_when` 产出
  `ATTRIBUTE_IDENTITY_ALWAYS('a')` / `_BY_DEFAULT('d')`，`Constraint.options`
  为空；`OptParenthesizedSeqOptList` 的非空形态（`START`/`INCREMENT`/…）
  显式拒绝（未建模序列选项，绝不静默丢）。`GENERATED … AS (expr) STORED`
  仍显式拒绝。
- `CREATE TABLE … AS SELECT`（CTAS）：`CreateAsStmt` 两条产生式直译，
  `CreateTableAsStmt { query, into: IntoClause, if_not_exists }`；
  `create_as_target` 构造 `IntoClause`（列别名、`WITH NO DATA` 的
  `skip_data`）。`TEMP/UNLOGGED`、`USING`、`WITH (…)`、`ON COMMIT`、
  `TABLESPACE` 仍显式拒绝。
- `CREATE [OR REPLACE] VIEW … AS SELECT`：`ViewStmt { view, aliases, query,
  replace }` 直译；`WITH CHECK OPTION`（CASCADED/LOCAL）显式拒绝。
  `CREATE VIEW IF NOT EXISTS` 不在 PG 16 语法中：新增两条产生式专门给出
  `CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL`，避免通用
  syntax error。`CREATE RECURSIVE VIEW` 仍拒绝。
- `CREATE INDEX` 选项：`access_method_clause` 的 `USING name` 直译
  （`IndexStmt.access_method`），`CONCURRENTLY` 由 `opt_concurrently` 直译，
  `INCLUDE (index_including_params)`、部分 `WHERE where_clause`、表达式键
  （`func_expr_windowless` / `'(' a_expr ')'`）与 `COLLATE any_name` 直译。
  操作符类（`opt_qualified_name` / `any_name reloptions`）仍显式拒绝。
  canonical 顺序：`CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] name
  ON rel [USING method] (…) [INCLUDE (…)] [NULLS NOT DISTINCT] [WHERE …]`；
  `btree` 省略。表达式键必须自带括号（`((a + 1))`）。
- `ALTER TABLE`：`RENAME TO` / `RENAME [COLUMN]` 走 `RenameStmt`
  （`rename_type`/`relationType`/`subname`/`newname`/`missing_ok`）；
  `ALTER [COLUMN] c TYPE t [USING expr]` 构造 `AlterColumnType` +
  `ColumnDef { type_name, raw_default: using }`；`SET/DROP DEFAULT` 构造
  `ColumnDefault`（`def` 空 = DROP）；`ADD TableConstraint` 构造
  `AddConstraint`（CHECK/UNIQUE/PK/FK 可达）。`SET NOT NULL`、`RENAME
  CONSTRAINT` 等其余子命令仍由 `alter_table_cmds` / `stmt` 显式拒绝。
- 负例：`MATCH PARTIAL`、`ON UPDATE SET NULL (a)`、identity 序列选项、
  opclass、`EXCLUDE`、约束属性、PARTITION/INHERITS/ON COMMIT/TABLESPACE/
  WITH、TEMP VIEW、`WITH CHECK OPTION`、`CREATE VIEW IF NOT EXISTS`、
  `ALTER COLUMN SET NOT NULL`、`RENAME CONSTRAINT` 均带位置拒绝。
- 栈帧纪律：`core_YYSType` 体积直接决定 `yyparse` 的栈帧（每个 `$n`
  展开会 `mem::take` 整个 union）。本片把 `<into>` / `<partspec>` 改为
  `Option<Box<Node>>`，把生成器栈帧从基线 1.82 MiB 控到 1.78 MiB，
  保证默认 2 MiB 测试线程栈仍可解析（新增 `$n` 引用约 86 处）。

## 4.14 切片十五：类型矩阵 / 列 COLLATE / GENERATED STORED / DEFERRABLE / 剩余 ALTER

golden：`tests/pg_types_roundtrip.rs`（16 个用例，正例 + 负例 +
canonical 文本 + 别名 unparse 断言）。

- `TypeName` 矩阵：`SimpleTypename` 的内建名族全量直译——
  `CHAR[(n)]`/`CHARACTER[(n)]`、`DECIMAL(p,s)`/`NUMERIC(p,s)`/`DEC(p)`、
  `REAL`、`DOUBLE PRECISION`、`TIME [(p)] [WITH|WITHOUT TIME ZONE]`、
  `TIMESTAMP [(p)] [WITH|WITHOUT TIME ZONE]`、`SMALLSERIAL`/`SERIAL`/
  `BIGSERIAL`、`BYTEA`、`JSON`/`JSONB`、`INET`、`MONEY`、`INTERVAL`
  （无规格）；数组后缀 `opt_array_bounds` 直译到 `array_bounds`
  （`[]` = -1，`[n]` = n，支持 `[][4]` 复合）。限定名
  `qualified_name` 形态（`pg_catalog.int4`、`mytype`、`schema.type`）
  构造通用 `TypeName`。canonical 化在 unparse：`CHARACTER`→`CHAR`、
  `DECIMAL`/`DEC`→`NUMERIC`、`WITHOUT TIME ZONE` 省略、
  `pg_catalog.int4`→`INTEGER`、`pg_catalog.timestamptz`→
  `TIMESTAMP WITH TIME ZONE`、`pg_catalog.float8`→`DOUBLE PRECISION`、
  `int[]`→`INTEGER[]`。`SETOF`/`pct_type`（`%TYPE`）仍显式拒绝；
  `Typename` 在 `CAST`/`::`/类型化字面量共用同一矩阵（第十一片的
  白名单拒绝臂相应改为正例）。
- 构造器补 `typemod: -1`（`type_name_from_names` /
  `simple_type_name`），对齐上游 `-1` 语义；`TypeName` 文档注释更新。
- 列 `COLLATE`：`ColumnDef.coll_clause`（`CollateClause { collname,
  location }`）直译，unparse 输出 `COLLATE name`。
- `GENERATED ALWAYS AS (expr) STORED`：`Constraint.contype = Generated`
  转正；`GENERATED BY DEFAULT AS` 沿用上游错误文案
  `for a generated column, GENERATED ALWAYS must be specified` 显式拒绝。
- 约束属性：列级 `ConstraintAttributeSpec` 的
  `DEFERRABLE`/`NOT DEFERRABLE`/`INITIALLY DEFERRED`/`INITIALLY IMMEDIATE`
  （`ConstrType::Attr*` 四臂）转正；`NOT VALID`（CHECK/FK）与 `NO INHERIT`
  （CHECK）自第二十一片起按上游 `processCASbits` 逐形态转正（§4.20）；
  其余组合（UNIQUE/PRIMARY KEY/EXCLUDE 的 NOT VALID / NO INHERIT、CHECK
  的 DEFERRABLE）维持上游同文案显式拒绝（`{X} constraints cannot be
  marked …`）。
- `ALTER TABLE`：`ALTER [COLUMN] c SET NOT NULL` / `DROP NOT NULL`
  （`AlterTableCmd` → `Constraint { contype: NotNull }` 形态）与
  `RENAME CONSTRAINT old TO new`（`RenameStmt`，`rename_type`
  `OBJECT_TABCONSTRAINT`）直译，`IF EXISTS` 语义由 `missing_ok` 承载。
- 索引 opclass：`IndexElem` 的 `opt_qualified_name`（`text_pattern_ops`
  等）转正，unparse 在键名/COLLATE 后输出 opclass；opclass 参数
  `WITH (…)`（`opclassopts`）自第二十一片起转正（§4.20）；
  `indexcolname` 仍显式拒绝。
- 既有 golden 同步：`pg_ddl_roundtrip`（COLLATE）、
  `pg_expr_roundtrip`（`::real`）、`pg_case_cast_roundtrip`
  （REAL/mytype/数组/INTERVAL/TIME/类型化字面量七例转正例）、
  `pg_ddl_advanced_roundtrip`（GENERATED STORED 转正例 + 新增
  BY DEFAULT/NOT VALID/NO INHERIT 负例）。
- 生成物：`parser_gen.rs` 57,955 行，sha256
  `05935ebe84e4c525fe515643481199cef9adf86bee779b5a28ce4492930c1d57`；
  动作臂 2,185（不变），`TODO(adapt)` 1,513 → 1,481（净转正 32 桩）。

## 4.15 切片十六：表达式补全（谓词族 + SQL 特殊函数）

golden：`tests/pg_expr_special_roundtrip.rs`（13 个用例：AST 断言 +
canonical 文本 + 含 span 的 `parse -> unparse -> parse` 同构 + malformed
span + 显式拒绝）。

- `[NOT] SIMILAR TO [ESCAPE]`（a_expr ×4，用户规则 21274 起）转直译：
  `A_Expr { kind: Similar, name: "~"/"!~", rexpr: FuncCall(pg_catalog.
  similar_to_escape, [pattern[, escape]], ExplicitCall, @2), location: @2 }`
  （上游 `makeSimpleA_Expr(AEXPR_SIMILAR, "~", …)` + `makeFuncCall`
  镜像；ESCAPE 形态实参为二元）。与 LIKE 的 `like_escape` 不同，
  SIMILAR 复用 `similar_to_escape`（同 LIKE ESCAPE 的语义路径：包装
  调用锚在 `@2`，unparse 按 `FuncCall.location == A_Expr.location` 识别
  并还原 SQL 语法，用户手写同名调用不会被误还原）。
- `IS [NOT] DISTINCT FROM`（a_expr ×2 + b_expr ×2，用户规则 21532 起）：
  `A_Expr { kind: Distinct|NotDistinct, name: "=", lexpr, rexpr,
  location: @2 }`（`%nonassoc IS`，优先级与 `IS NULL` 同级，unparse 按
  `PREC_IS` 最小化括号）。b_expr 侧（BETWEEN 边界 / ON 谓词上下文）
  原显式拒绝臂同步转直译。
- `a_expr AT TIME ZONE zone`（用户规则 20948）：上游动作是
  `makeFuncCall(SystemFuncName("timezone"), list_make2($5, $1),
  COERCE_SQL_SYNTAX, @2)` —— 产 `FuncCall`（不是 TypeCast），注意
  **实参顺序是 [zone, expr]**（zone 在前）。unparse 以中缀
  `expr AT TIME ZONE zone` 还原：`%left AT` 在优先级链中介于 `^` 与
  `COLLATE` 之间（`prec::AT`），左操作数同级不加括号（左结合）、
  右操作数为同级 timezone 调用时必须加括号（`node_prec` 对
  `pg_catalog.timezone` SqlSyntax 调用返回 `PREC_AT`）。
- `func_expr_common_subexpr` 直译子集（原一律在 `func_expr` /
  `func_expr_windowless` 门被拒绝，第十六片起放行 `TypeCast |
  FuncCall | CoalesceExpr | MinMaxExpr | AExpr(Nullif)`，其余仍拒绝
  且文案列明放行清单）：
  - `COALESCE(expr_list)` → 新 AST 节点 `CoalesceExpr { args,
    location: @1 }`；
  - `NULLIF(a, b)` → `A_Expr { kind: Nullif, name: "=", lexpr, rexpr,
    location: @1 }`；
  - `GREATEST(…)` / `LEAST(…)` → 新 AST 节点 `MinMaxExpr { args,
    op: Greatest|Least, location: @1 }`；
  - `EXTRACT(field FROM expr)` → `FuncCall(pg_catalog.extract,
    [A_Const(sval=field, @1), expr], SqlSyntax, @1)`；`extract_list` +
    `extract_arg` ×8（IDENT / YEAR..SECOND 关键字 / Sconst，均
    `$$ = $1`）转直译，字段名是 `makeStringConst($1, @1)` 的字符串常量；
  - `SUBSTRING(s FROM a [FOR b])` / `FOR … FROM` / `SIMILAR … ESCAPE`
    五形态 → `FuncCall(pg_catalog.substring, args, SqlSyntax, @1)`；
    `FOR` 单形态按上游注入哨兵 `[s, makeIntConst(1, -1),
    makeTypeCast(b, SystemTypeName("int4"), -1)]`；`SUBSTRING(s, …)`
    通用调用形态 → 同名普通 `FuncCall`（无 pg_catalog、
    `ExplicitCall`）；`func_arg_list_opt` ×2 转直译；
  - `TRIM([[BOTH|LEADING|TRAILING] [chars] FROM] x)` ×4 →
    `FuncCall(pg_catalog.btrim/ltrim/rtrim, [x[, chars]], SqlSyntax,
    @1)`（`trim_list` ×3 转直译，`a_expr FROM expr_list` 产出
    `[x, chars]`——chars 追加在末尾）；
  - `POSITION(b IN a)` → `FuncCall(pg_catalog.position, [a, b],
    SqlSyntax, @1)`（实参反转，`position_list` 转直译）；
  - `OVERLAY(a PLACING b FROM c [FOR d])` →
    `FuncCall(pg_catalog.overlay, [a, b, c[, d]], SqlSyntax, @1)`
    （`overlay_list` ×2 转直译）；`OVERLAY(a, …)` 通用调用形态 →
    同名普通 `FuncCall`。
- 仍显式拒绝（文案更新，锚 `@1`）：`CURRENT_DATE`/`CURRENT_TIME`/
  `CURRENT_TIMESTAMP`/`LOCALTIME`/`LOCALTIMESTAMP`/`CURRENT_ROLE`/
  `CURRENT_USER`/`SESSION_USER`/`SYSTEM_USER`/`USER`/
  `CURRENT_CATALOG`/`CURRENT_SCHEMA`（`SQLValueFunction` 未建模）、
  `COLLATION FOR`、`NORMALIZE`、`TREAT`、`XMLCONCAT`/`XMLELEMENT`/
  `XMLEXISTS`/`XMLFOREST`/`XMLPARSE`/`XMLPI`/`XMLROOT`/
  `XMLSERIALIZE`、`JSON_OBJECT`/`JSON_ARRAY` 族，统一经 `func_expr`
  门报 `SQL function syntax is not supported (only generic function
  calls, CAST, COALESCE, NULLIF, GREATEST/LEAST, EXTRACT, SUBSTRING,
  TRIM, POSITION, OVERLAY)`。`IS DOCUMENT` / `IS … NORMALIZED` /
  子查询 `ANY`/`ALL` / `qual_Op` 等谓词族拒绝面不变。
- canonical unparse（`src/dialect/pg/unparse.rs`）：
  - 优先级链补 `AT`：`… < ^ < AT < COLLATE < UMINUS < TYPECAST`；
  - `A_Expr`：`Similar`（识别 `similar_to_escape` 包装还原
    `[NOT] SIMILAR TO p [ESCAPE e]`）、`Distinct|NotDistinct`
    （`IS [NOT] DISTINCT FROM`，两侧同级加括号）、`Nullif`
    （`NULLIF(a, b)`，c_expr 原子）；
  - `FuncCall.funcformat == SqlSyntax` 走专用重建
    （`sql_syntax_funccall_sql`）：`timezone` → 中缀
    `AT TIME ZONE`；`extract` → `EXTRACT(field FROM …)`（字段名
    小写标识符裸写、其余按字符串字面量——裸标识符会被 lexer 折叠
    小写，已是小写时再解析不变）；`substring` 二/三元 →
    `SUBSTRING(s FROM … [FOR …])`（三元命中哨兵形态时还原
    `SUBSTRING(s FOR x)`）；`btrim/ltrim/rtrim` →
    `TRIM(x)` / `TRIM(chars FROM x)`（`LEADING`/`TRAILING` 按函数名
    还原，`BOTH` 噪音词省略）；`position` →
    `POSITION(arg2 IN arg1)`；`overlay` →
    `OVERLAY(a PLACING b FROM c [FOR d])`。形态不符（实参数不匹配
    等）渲染 `/* unsupported: SQL syntax function */`，绝不输出会
    被重排实参的通用调用；`ExplicitCall` 的同名函数照常按
    `name(args)` 重建（`substring`/`overlay` 是保留字级 col_name
    关键字，generic 形态自动加引号为 `"substring"(…)`）；
  - `CoalesceExpr` → `COALESCE(a, b)`；`MinMaxExpr` →
    `GREATEST(…)`/`LEAST(…)`；两者为 c_expr 原子
    （`node_prec` = ATOM）。
- AST（`src/dialect/pg/ast.rs`）：`Node::{CoalesceExpr, MinMaxExpr}`
  （`CoalesceExpr { args, location }`、`MinMaxExpr { args, op,
  location }`、`MinMaxOp`）；`AExprKind::Distinct/NotDistinct/Nullif/
  Similar` 的文档注释从「未翻译」更新为第十六片语义；
  `query_references_relation` 补两个新节点（实参递归，与 `A_Expr`
  同口径——实参可能含标量子查询）。
- 栈帧纪律（复用第十四片手法）：`core_YYSType` 是**按成员并排的
  struct**（Rust 无 union-with-Vec），每个值成员都放大每个 union
  槽位；本片把 4 个 216 字节成员改为堆承载——
  `<istmt> InsertStmt` → `Box<Node>`（`Node::InsertStmt`）、
  `<onconflict> Node` → `Option<Box<Node>>`（`None` = 上游 NULL）、
  `<with> Node` → `Option<Box<Node>>`、
  `<jqual> JoinQual` → `Box<JoinQual>`——
  并把 `SelectStmt::insert_select_options` 的 `with_clause` 参数改为
  `Option<Box<Node>>`。union 体积 2,184 → 1,352 字节，`yyparse`
  栈帧实测从 ~2.05 MiB 回落到 ~1.45 MiB（1472 KiB 线程栈可解析、
  1408 KiB 溢出），恢复 2 MiB 测试线程栈下的安全余量
  （第十六片动作展开曾使栈帧逼近 2 MiB 阈值导致全量测试栈溢出）。
  语义不变：装配臂做 `None → Node::Empty` / `match *rest` 还原；
  `InsertStmt.on_conflict_clause` / `*.with_clause` 等 AST 字段仍为
  `Box<Node>`。
- 既有 golden 同步：`pg_expr_roundtrip`（COALESCE 负例改 CURRENT_DATE、
  SIMILAR/DISTINCT 拒绝断言删除）、`pg_case_cast_roundtrip`
  （同上，负例改 CURRENT_DATE）、`pg_distinct_order_limit`
  （`ORDER BY 1 IS DISTINCT FROM 2` 转正例）、
  `pg_from_where_roundtrip`（WHERE SIMILAR TO 转正例侧、负例改
  `IS DOCUMENT`）、`pg_join_roundtrip`（`ON a IS DISTINCT FROM b`
  转正例、负例改 `IS DOCUMENT`）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **702 条**（**659 checked**
  + **43 gaps**；较第十五片 +35 语句/+32 checked/+3 gaps——新增
  32 条第十六片 canonical 正例，原有 `SIMILAR TO`/`IS DISTINCT FROM`/
  `COALESCE` 三条从拒绝区移入支持区，另补 6 条仍拒绝的 SQL 特殊函数
  形态锁定文案）。
- 生成物：`parser_gen.rs` 58,140 行，sha256
  `206a49f62a360919b0688f2df9b3930382e343661caa610d8e0294ad751452ea`；
  动作臂 2,185（不变），`TODO(adapt)` 1,481 → 1,445（净转正 36 桩；
  另有 9 条显式拒绝臂改为直译，共改写 45 个动作臂）。

## 4.16 切片十七：递归 CTE 与 `ANY`/`ALL`

golden：`tests/pg_recursive_anyall_roundtrip.rs`（21 个用例：AST 断言 +
canonical 文本 + 含 span 的 `parse -> unparse -> parse` 同构 + malformed
span + 保留拒绝）。

- **递归 CTE 体**：`WITH RECURSIVE name[(cols)] AS (initial-SELECT
  UNION [ALL] recursive-SELECT)` 无需独立 AST——递归体就是集合运算形态的
  `SelectStmt`（`op`/`all`/`larg`/`rarg`），与普通 CTE 共用
  `WithClause { recursive: true }` + `CommonTableExpr { ctequery }`。
  `with_clause: WITH RECURSIVE cte_list` 移除第九片的
  `query_references_relation` 自引用检查（`recursive CTE is not
  supported`），解析期不再拒绝递归体；递归语义（迭代/终止检测）由分析
  阶段完成。`query_references_relation` 保留为 `pub` 辅助（下游引用
  检查可用），不再被解析器调用。DML 体、`MATERIALIZED`/`NOT MATERIALIZED`、
  多 CTE 混合、`VALUES (…)` 初始成员、列名列表均复用既有直译路径。
- **`SEARCH` / `CYCLE`**（原显式拒绝转直译，AST 路径干净）：
  - `opt_search_clause` ×2 → `CTESearchClause { search_col_list,
    search_breadth_first（DEPTH=false/BREADTH=true）, search_seq_column,
    location=@1 }`；
  - `opt_cycle_clause` 长形态 `CYCLE … SET … TO AexprConst DEFAULT
    AexprConst USING …` → `CTECycleClause`；短形态 `CYCLE … SET … USING …`
    的 `cycle_mark_value/default` 按上游填 `makeBoolAConst(true/false, -1)`
    哨兵，canonical unparse 检测 `bool + location=-1` 哨兵还原短形态
    （长形态会引入真实 token 位置，破坏 span 同构——与
    `FETCH FIRST ROW ONLY` 哨兵同口径）；二者写进
    `CommonTableExpr.search_clause/cycle_clause`（上游字段已建模，
    `Node::Empty` = 上游 NULL）。
- **`ANY`/`ALL` 子查询**（原显式拒绝转直译）：
  - `sub_type` ×3（`ANY`/`SOME`/`ALL`）→ 上游枚举序号经 `<ival>`
    （`SubLinkType::code/from_code`；`SOME` 与 `ANY` 同一判别值）；
  - `subquery_Op` ×6 → 运算符名列表：`all_Op`（`Op` 原文）、
    `OPERATOR (any_operator)`（限定名列表）、`LIKE`→`~~`、
    `NOT_LA LIKE`→`!~~`、`ILIKE`→`~~*`、`NOT_LA ILIKE`→`!~~*`；
  - `a_expr subquery_Op sub_type select_with_parens` →
    `SubLink { subLinkType: Any|All, operName: [op], testexpr: 左值,
    subselect, location=@2 }`（`@2` = 运算符起点；`IN (…)` 仍是
    `operName = NIL` 特例，由 `IN_P in_expr` 两条产生式处理不受影响；
    `NOT IN (subquery)` 沿上游 `makeNotExpr(SubLink, @2)` 的
    `BoolExpr Not` 包装）；
  - `a_expr subquery_Op sub_type '(' a_expr ')'`（数组形态 `= ANY
    (expr)` / `= ALL (expr)`）→ `A_Expr { kind: OpAny|OpAll, name:
    运算符名列表, lexpr, rexpr, location=@2 }`（新增
    `make_a_expr` 镜像 `makeA_Expr`——名字取整个列表而非单元素）；
  - `any_operator` ×2（`all_Op` / `ColId '.' any_operator` → `lcons`）
    直译，`OPERATOR (schema.op)` 形态可用；`all_Op` ×2（`Op` / `MathOp`）
    与 `MathOp` ×12（12 个内建运算符拼写还原）直译；
    `qual_Op`/`qual_all_Op`（自定义运算符前缀形态）保持桩，由
    `a_expr`/`sortby` 消费端显式拒绝，不受影响。
- **`ARRAY (subquery)`**（原显式拒绝转直译）：PG 16 的
  `c_expr: ARRAY select_with_parens` 产物就是
  `SubLink { subLinkType: ARRAY_SUBLINK, testexpr: NULL, operName: NIL,
  location=@1 }`——与 `EXISTS` 同构，**不是独立节点族**
  （`ArraySelect`/`ArrayExpr` 不适用；`a_expr: ARRAY array_expr` 的
  `A_ArrayExpr` 是数组字面量，未译，见下），无需新 AST 族，直译。
- **`WHERE CURRENT OF cursor`**（原显式拒绝转直译）：
  `where_or_current_clause: WHERE CURRENT_P OF cursor_name` →
  `CurrentOfExpr { cvarno: 0（分析阶段回填）, cursor_name: Some(name),
  cursor_param: 0 }`，写进 `UpdateStmt`/`DeleteStmt.where_clause`；
  上游无 `location` 字段（`makeNode` 只清零），本镜像同样不加；
  `cursor_name: name` 直译（`str` 载荷）。
- 仍显式拒绝：`ARRAY[...]` 数组字面量（`array_expr`/
  `array_expr_list` ×4 + `c_expr: ARRAY array_expr`——`A_ArrayExpr`
  族未建模，`= ANY (ARRAY[1,2])` 经 c_expr 门报
  `c_expr form is not supported`，锚 `ARRAY`）、`qual_Op` 自定义
  运算符、`LATERAL`、`UNIQUE select` 谓词等不变。
- canonical unparse（`src/dialect/pg/unparse.rs`）：
  - `SubLink`：`Any`（`operName` 非空）→ `<testexpr> <op> ANY (select)`、
    `All` → `<testexpr> <op> ALL (select)`；运算符名经 `subquery_op_sql`
    还原关键字书写（`~~`→`LIKE`、`!~~`→`NOT LIKE`、`~~*`→`ILIKE`、
    `!~~*`→`NOT ILIKE`），多段限定名还原 `OPERATOR (schema.op)`；
    左操作数按 `%prec Op` 决定括号（`expr_prec(…, PREC_OP)`）；
    `Array` → `ARRAY (select)`；
  - `A_Expr`：`OpAny|OpAll` → `<l> <op> ANY|ALL (r)`（右操作数按语法
    恒带括号），优先级 `PREC_OP`（`%prec Op`）；
  - `CTESearchClause` → `SEARCH DEPTH|BREADTH FIRST BY col, … SET seq`；
    `CTECycleClause` → `CYCLE col, … SET mark [TO v DEFAULT d] USING p`；
  - `CurrentOfExpr` → `CURRENT OF cursor`（`WHERE` 体渲染共用）；
  - `node_prec` 补 ANY/ALL SubLink 与 OpAny/OpAll 的 `PREC_OP`。
- AST（`src/dialect/pg/ast.rs`）：`Node::{CurrentOfExpr, CTESearchClause,
  CTECycleClause}`（新节点，均按上游字段镜像）；`SubLinkType` 补
  `code/from_code`（上游枚举序号，供 `<ival>` 通道）；`AExprKind::
  OpAny/OpAll` 文档转正；`SubLink`/`WithClause`/`CommonTableExpr` 文档
  更新（ANY/ALL/ARRAY/递归体不再「显式拒绝」）；`query_references_relation`
  补三个新节点与 `SubLink.oper_name` 遍历。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **721 条**（**683 checked** +
  **38 gaps**；较第十六片 +19 语句/+24 checked/−5 gaps——新增 17 条
  第十七片 canonical 正例，原有 7 条拒绝行（`ANY`/`ALL`/`ARRAY`
  子查询、递归体、`SEARCH`/`CYCLE`、`CURRENT OF`）移入支持区，另补
  2 条保留拒绝形态（`= ANY|ALL (ARRAY[...])` 数组字面量）锁定文案）。
- 生成物：`parser_gen.rs` 58,227 行，sha256
  `635301c63816fa45d7ede444ccaa9ac574a1ab5b2d8fef99dca81c3bdbbfac62`；
  动作臂 2,185（不变），`TODO(adapt)` 1,445 → 1,419（净转正 26 桩；
  另有 8 条显式拒绝臂改为直译 + 1 条已直译臂移除自引用检查，共改写
  35 个动作臂）。
- 栈帧纪律：本片**未新增** `CoreYySType` 成员（`sub_type` 走既有
  `<ival>`、`subquery_Op`/`any_operator` 走 `<list>`、`MathOp`/
  `cursor_name` 走 `<str>`、新节点均装在既有 `<node>` 槽），union 体积
  维持 1,352 字节；`yyparse` 栈帧维持第十六片后的 ~1.45 MiB 量级
  （2 MiB 测试线程栈下安全余量不变）。



## 4.17 切片十八：SQL 值函数与表达式收尾

golden：`tests/pg_value_funcs_roundtrip.rs`（23 个用例：AST 断言 +
canonical 文本 + 含 span 的 `parse -> unparse -> parse` 同构 + malformed
span + 保留拒绝）。

- **SQLValueFunction 族**（原 `TODO` 桩转直译）：
  `CURRENT_DATE`、`CURRENT_TIME[(p)]`、`CURRENT_TIMESTAMP[(p)]`、
  `LOCALTIME[(p)]`、`LOCALTIMESTAMP[(p)]`、`CURRENT_ROLE`、
  `CURRENT_USER`、`USER`（裸拼写）、`SESSION_USER`、`CURRENT_CATALOG`、
  `CURRENT_SCHEMA` → 上游 `SQLValueFunction { op, typmod, location=@1 }`
  （新 AST 节点；`SQLValueFunctionOp` 判别值序与上游 15 值枚举一致，
  `_N` 变体携带显式 typmod，无 typmod 形态恒 -1）。
  **`SYSTEM_USER` 不在此族**：上游注释明确它与会话状态无关，动作产出
  `FuncCall(pg_catalog.system_user, NIL, COERCE_SQL_SYNTAX, @1)`，按
  FuncCall 直译（unparse 走 `sql_syntax_funccall_sql` 还原关键字书写）。
- **`IS [NOT] DOCUMENT`**（原 a_expr/b_expr 门显式拒绝转直译）：上游动作是
  `makeXmlExpr(IS_DOCUMENT, NULL, NIL, list_make1(x), @2)`——产物是
  **XmlExpr**（`op: IsDocument`，位置 = `IS` 关键字），不是
  `xml_is_document` FuncCall（后者是执行期实现）。`a_expr` 与 `b_expr`
  两条产生式同构直译（后者覆盖 `CHECK`/`DEFAULT` 上下文）。`NOT` 形态外包
  `makeNotExpr(…, @2)`，NOT 与 XmlExpr 共用同一位置——unparse 的
  `boolexpr_sql` 按同位置识别还原中缀 `x IS NOT DOCUMENT`（与
  `NOT IN` 哨兵同口径）；前缀 `NOT x IS DOCUMENT`（位置不同）走通用
  `NOT …` 渲染，roundtrip 仍稳定。
- **`IS [NOT] [form] NORMALIZED`**（原 a_expr 门显式拒绝转直译）：
  `FuncCall(pg_catalog.is_normalized, [x] | [x, form], SqlSyntax,
  location=@2(IS))`；形式实参 = `makeStringConst("NFC"|"NFD"|"NFKC"|
  "NFKD", @3/@4/@5)`（上游 C 字面量为大写）。`unicode_normal_form` ×4
  直译（`<str>` 载荷，保留上游大写原文）。`NOT` 形态同位置 BoolExpr
  包装，unparse 还原 `x IS NOT [form] NORMALIZED`。
- **`NORMALIZE(x[, form])`** ×2（原桩转直译）：
  `FuncCall(pg_catalog.normalize, …, SqlSyntax, @1)`。
- **`COLLATION FOR (x)`**（原桩转直译）：
  `FuncCall(pg_catalog.pg_collation_for, [x], SqlSyntax, @1)`（上游
  函数名带 `pg_` 前缀）。
- **`TREAT(x AS t)`**（原桩转直译）：上游动作**不是 TypeCast**——
  `makeFuncCall(SystemFuncName(strVal(llast($5->names))), list_make1(x),
  COERCE_EXPLICIT_CALL, @1)`：取目标类型名末段 + `pg_catalog` 前缀的
  普通 FuncCall（与手写 `pg_catalog.text(x)` 同 AST）。canonical unparse
  为通用调用拼写；限定类型取末段（`s.mytype` → `pg_catalog.mytype`；
  系统别名 `int` → 末段 `int4`）。类型名末段非 String（语法不可达）
  时显式拒绝不静默。
- **SQL/XML 族**（判断性收尾，AST 形状干净者直译）：
  - 新节点 `XmlExpr { op, name, named_args, arg_names, args, xmloption,
    location }`（PG 16 镜像；`arg_names` 解析期恒空、`xmloption` 仅
    `XMLPARSE` 覆盖）与 `XmlSerialize { xmloption, expr, typeName,
    indent, location }`（PG 16 独立节点，含 `indent` 布尔）；
  - `XMLCONCAT(expr_list)`、`XMLELEMENT(NAME n [, XMLATTRIBUTES(…)]
    [, expr_list])`（4 形态）、`XMLFOREST(xml_attribute_list)`、
    `XMLPARSE(DOCUMENT|CONTENT x [PRESERVE|STRIP WHITESPACE])`、
    `XMLPI(NAME n [, x])`、`XMLROOT(x, VERSION v|NO VALUE [,
    STANDALONE YES|NO|NO VALUE])` → `XmlExpr` 各 op；
    `XMLSERIALIZE(DOCUMENT|CONTENT x AS SimpleTypename [INDENT])` →
    `XmlSerialize`；
  - `xml_attribute_el` ×2 → `ResTarget { name: Some|None, val,
    location=@1 }`（`XmlExpr.named_args` 元素；`<target>` 槽复用），
    `xml_attributes`/`xml_attribute_list` ×3 直译；
  - 哨兵常量（与 CYCLE/FETCH 哨兵同口径）：`VERSION NO VALUE` =
    `makeNullAConst(-1)`；`STANDALONE …` = `makeIntConst(
    XML_STANDALONE_YES/NO/NO_VALUE/OMITTED, -1)`（`utils/xml.h` 序号
    0..=3，`ast::XML_STANDALONE_*`）；unparse 检测哨兵还原
    `VERSION NO VALUE` / `STANDALONE …`（OMITTED 省略渲染，保持
    `location = -1` 同构）；
  - `XMLEXISTS(x PASSING y [BY REF|VALUE])` →
    `FuncCall(pg_catalog.xmlexists, [x, y], COERCE_SQL_SYNTAX, @1)`；
    `xmlexists_argument` ×4 直译（BY 装饰仅语法，上游动作即丢弃，
    canonical 去装饰）。
- **JSON 收尾**（判断性）：
  - legacy `JSON_OBJECT(func_arg_list)` ×1（原桩转直译）→
    `FuncCall(pg_catalog.json_object, args, COERCE_EXPLICIT_CALL, @1)`
    （canonical 为带引号函数名 `pg_catalog."json_object"(…)`——
    `json_object` 是 col_name_keyword，func_name 位置须加引号）；
  - SQL/JSON 构造器族 5 条由**静默桩转精确显式拒绝**（`Json*` 节点族
    未建模，桩的默认 `$$ = $1` 会静默丢语义）：`JSON_OBJECT(
    json_name_and_value_list …)` / `JSON_OBJECT(json_output_clause_opt)`
    → `SQL/JSON object constructor is not supported`；`JSON_ARRAY`
    三形态 → `SQL/JSON array constructor is not supported`（均锚在
    关键字 `@1`；PG 16 语法无 JSON_TABLE，`JSON_ARRAYAGG`/
    `JSON_OBJECTAGG` 仍走既有 json_aggregate_func 门拒绝）。
- **`func_expr` / `func_expr_windowless` 门 ×2**：放行清单扩
  `SQLValueFunction` / `XmlExpr` / `XmlSerialize`，文案补
  `SQL value functions, XML expressions`。
- 仍显式拒绝：`IS JSON`（a_expr 门）、`UNIQUE select` 谓词、
  `ARRAY[...]` 数组字面量族、SQL/JSON 构造器/聚合族、`XMLTABLE`
  （FROM）、`JSON_TABLE`（PG 16 无此语法 → 纯语法错误）。
- canonical unparse（`src/dialect/pg/unparse.rs`）：
  - `SQLValueFunction` → `CURRENT_DATE` / `CURRENT_TIME(3)` /
    `CURRENT_TIMESTAMP` / `LOCALTIMESTAMP` / `USER` / …（typmod ≥ 0
    还原 `(p)`；`_N`/非 `_N` 与 typmod 交叉的手工构造标记
    unsupported）；
  - `XmlExpr` → 各 op 原语法形态（`IS DOCUMENT`、`XMLCONCAT(…)`、
    `XMLELEMENT(NAME …)`、`XMLFOREST(…)`、`XMLPARSE(DOCUMENT|CONTENT …
    [PRESERVE WHITESPACE])`、`XMLPI(NAME …)`、`XMLROOT(…, VERSION …[,
    STANDALONE …])`）；`XmlSerialize` → `XMLSERIALIZE(… AS type
    [INDENT])`（`indent = false` 缺省省略）；
  - `sql_syntax_funccall_sql` 补 `pg_collation_for` / `normalize` /
    `is_normalized` / `xmlexists` / `system_user`；形式常量只接受上游
    四拼写（`NFC/NFD/NFKC/NFKD`）；
  - `boolexpr_sql` NOT 臂补同位置 `IS NOT DOCUMENT` /
    `IS NOT [form] NORMALIZED` 中缀还原；
  - `node_prec`：三个新节点均为 c_expr 原子（PREC_ATOM，IS 谓词族
    本身携带上游 `%prec IS` 语义，无需独立优先级）；
  - `query_references_relation` 补三个新节点的遍历（XmlExpr 的
    args/named_args 与 XmlSerialize.expr 可能含子查询）。
- AST（`src/dialect/pg/ast.rs`）：`Node::{SQLValueFunction, XmlExpr,
  XmlSerialize}`（新节点，均按上游字段镜像；`XmlOptionType` 补
  `from_code` 供 `<ival>` 通道；`XML_STANDALONE_*` 常量入册）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **766 条**（**729 checked** +
  **37 gaps**；较第十七片 +45 语句/+46 checked/−1 gaps——新增 47 条
  第十八片 canonical 正例（含 `DEFAULT CURRENT_TIMESTAMP`、
  `pg_catalog.text(a)` 与带引号 `pg_catalog."json_object"()`），原 6 条
  拒绝行（值函数 ×2、COLLATION FOR、NORMALIZE、TREAT、XMLCONCAT）移入
  支持区，另补 5 条新拒绝形态（SQL/JSON 构造器 ×4 + JSON 聚合）锁定
  文案）。
- 生成物：`parser_gen.rs` 58,594 行，sha256
  `28914b15ef44421d850e519349f82442638b0c223ecbb2f6a424fcc22c7399f2`；
  动作臂 2,185（不变），`TODO(adapt)` 1,419 → 1,354（净转正 65 桩；
  另有 8 条显式拒绝臂转直译（a_expr IS DOCUMENT ×2 / IS NORMALIZED ×4 /
  b_expr IS DOCUMENT ×2）+ 2 条门臂扩放行清单，共改写 75 个动作臂）。
- 栈帧纪律：本片**未新增** `CoreYySType` 成员（`unicode_normal_form` 走
  `<str>`、`document_or_content` 走 `<ival>`、`xml_indent_option`/
  `xml_whitespace_option` 走 `<boolean>`、`xml_attribute_el` 走既有
  `<target>`、其余走 `<node>`/`<list>`；新节点均小于 `Node` 现有最大
  变体，`Node` 维持 216 字节），union 体积维持 1,352 字节；`yyparse`
  栈帧维持 ~1.45 MiB 量级（2 MiB 测试线程栈下安全余量不变）。



## 4.18 切片十九：查询面杂项大补全（SELECT 语法收官）

golden：`tests/pg_query_misc_roundtrip.rs`（43 个用例：AST 断言 +
canonical 文本 + 含 span 的 `parse -> unparse -> parse` 同构 + malformed
span + 保留拒绝）。

- **函数表（`RangeFunction`，原拒绝/桩转直译）**：
  - `FROM f()`（`func_table: func_expr_windowless opt_ordinality`）→
    `RangeFunction { lateral: false, ordinality, is_rowsfrom: false,
    functions: [Node::List([funcexpr, Node::List(NIL)])] }`（`functions`
    元素 = 上游 `(funcexpr, coldeflist)` 二元 List 的镜像；
    `alias`/`coldeflist` 由 `table_ref` 装配，上游同）；
  - `ROWS FROM (f(), g())`（`func_table` 第二形态 + `rowsfrom_item`/
    `rowsfrom_list`/`opt_col_def_list`）→ `is_rowsfrom: true`，
    每个函数可带逐函数列定义表 `f() AS (c type, …)`；
  - `WITH ORDINALITY`（`opt_ordinality` ×2）→ `ordinality: true`；
  - `LATERAL f()` / `LATERAL ROWS FROM (…)`（`table_ref` 第二函数表
    形态）→ `lateral: true`；
  - `func_alias_clause` ×5（原桩）→ 上游二元素 List 的镜像
    `[Node::Alias|Node::Empty, Node::List(coldeflist)]`（`Alias` 自本片
    起也是 `Node` 变体，对应 `T_Alias`）；
  - `TableFuncElement: ColId Typename opt_collate_clause`（原桩）→
    `ColumnDef { colname, typeName, collClause, is_local: true, … }`
    （函数表 `AS (c type, …)` 的列；`COLLATE` 走 `opt_collate_clause`
    既有拒绝，见 §5.1.1）。
- **`LATERAL` 子查询**（原显式拒绝转直译）：
  `table_ref: LATERAL_P select_with_parens opt_alias_clause` →
  `RangeSubselect { lateral: true, subquery, alias }`（`location` 受控
  扩展锚在 LATERAL 起点，见 DEVIATIONS D-36）。
- **别名列名表**（原显式拒绝转直译）：`alias_clause` 的
  `AS ColId '(' name_list ')'` / `ColId '(' name_list ')'` ×2 →
  `Alias { aliasname, colnames }`（`colnames` 由 `Vec<String>` 改为
  `Vec<Node>` 对齐上游 List of String；FROM 表/子查询/函数表通用）。
- **`TABLE t` 语句**（原显式拒绝转直译）：`simple_select: TABLE
  relation_expr` 按上游构造合成目标列——`ColumnRef { fields: [A_Star],
  location: -1 }` + `ResTarget { name: NULL, location: -1 }` +
  `targetList = [rt]`、`fromClause = [$2]`；`ORDER BY`/`LIMIT`/锁定子句
  经 `select_no_parens` 挂同一 `SelectStmt`（`TABLE t ORDER BY 1 LIMIT 2
  FOR UPDATE` 可解析）。unparse 以 `location = -1` 哨兵还原 `TABLE`
  书写形态（普通 `SELECT *` 的目标列携带真实位置，不会误判）。
- **锁定子句全族**（原拒绝/桩转直译）：`FOR [UPDATE|NO KEY UPDATE|SHARE|
  KEY SHARE] [OF qualified_name_list] [NOWAIT|SKIP LOCKED]` →
  `LockingClause { lockedRels, strength, waitPolicy }`（新 AST 节点；
  `for_locking_strength` ×4 走 `<ival>` 携带上游 `LCS_*` 数值 1..=4，
  `opt_nowait_or_skip` ×3 携带 `LockWaitPolicy` 0..=2）；
  `for_locking_items` ×2 原显式拒绝臂转 list 直译（多个 FOR 子句归并
  同一列表，一个 `insertSelectOptions` 调用，与上游一致）；
  `locked_rels_list: OF qualified_name_list` ×2 + `qualified_name_list`
  ×2（原桩）→ `Node::RangeVar` 列表（按上游 `makeRangeVar` 置
  `inh = true`）；`SelectStmt` 新字段 `lockingClause`；
  `insert_select_options` 按上游补 `multiple FOR UPDATE clauses not
  allowed` 检查（语法上多个 FOR 子句已归并，检查为防御性、不可达，
  上游同）并按上游顺序重排检查（ORDER BY → OFFSET/LIMIT/limitOption →
  lockClause → withClause）。`FOR READ ONLY` 上游即 NIL（无 AST 痕迹，
  canonical 化掉）。
- **SELECT INTO**（原显式拒绝转直译）：`into_clause: INTO
  OptTempTableName` → `IntoClause { rel, colNames: NIL, options: NIL,
  onCommit: ONCOMMIT_NOOP, tableSpaceName: NULL, viewQuery: NULL,
  skipData: false }`（复用第十四片的 `IntoClause` 节点）；
  `OptTempTableName` ×9（原桩）直译：`qualified_name` / `TABLE
  qualified_name` → `'p'`、`[LOCAL|GLOBAL] TEMP[ORARY]` → `'t'`、
  `UNLOGGED` → `'u'`（消费侧补 `inh = true` 对齐上游 `makeRangeVar`）。
  **受控偏差**：`GLOBAL TEMP[ORARY]` 上游 `ereport(WARNING)`（GLOBAL
  弃用告警）不进 AST，本镜像无 warning 通道，接受该形态且 AST 与
  `TEMP` 相同（告警丢弃，不丢语义）。
- **分组集族**（原显式拒绝转直译）：`GROUP BY ()`（`empty_grouping_set`）、
  `ROLLUP(expr_list)`、`CUBE(expr_list)`、`GROUPING SETS(group_by_list)`
  → `GroupingSet { kind, content, location }`（新 AST 节点 +
  `make_grouping_set` 镜像 `makeGroupingSet`；`content` 元素可为表达式
  或内层 `GroupingSet`；解析期只产出 `Empty/Rollup/Cube/Sets`，
  `Simple/Multi` 是分析阶段产物）。
- **`GROUPING(…)` 函数**（原显式拒绝转直译）：`c_expr: GROUPING '('
  expr_list ')'` → `GroupingFunc { args, location }`（新 AST 节点；
  `refs`/`coltypes` 解析期恒空，上游由分析阶段填充）。注意该规则优先于
  通用 func_application（bison shift 优先），`GROUPING(a)` 不再产生
  `FuncCall`——与上游一致。
- **`ORDER BY … USING <op>`**（原显式拒绝转直译）：
  `sortby: a_expr USING qual_all_Op opt_nulls_order` →
  `SortBy { sortby_dir: SORTBY_USING, useOp, sortby_nulls,
  location = @3 }`（`SortBy.use_op` 既有字段启用）；`qual_all_Op` ×2
  （原桩）直译：`all_Op` → `[String(op)]`，`OPERATOR '(' any_operator
  ')'` → 限定名列表（`subquery_Op` 同款）。unparse：单段还原裸运算符、
  多段还原 `OPERATOR (schema.op)`（末段是运算符拼写非标识符，裸写）；
  `OPERATOR (op)` 单段与裸运算符 AST 同形，canonical 取裸运算符。
- **`LIMIT #,#`**：复核上游 REL_16_16 `gram.y`——`limit_clause: LIMIT
  select_limit_value ',' select_offset_value` 上游即
  `ereport(ERROR, "LIMIT #,# syntax is not supported")`（bjm 2002-02-18
  禁用），**维持既有显式拒绝**（文案/锚点 `@1` 与上游一致），不翻译为
  `(offset, count)`。
- canonical unparse（`src/dialect/pg/unparse.rs`）：
  - `RangeFunction` → `[LATERAL ]f(args) [WITH ORDINALITY] [AS alias]
    [(coldefs)]` / `ROWS FROM (f1 [AS (c t, …)], …) …`（coldeflist 元素
    复用 `column_def_sql`；无别名时整体 coldeflist 渲染 ` AS (…)`——
    语法只接受 `AS` 开头的该形态；非 ROWS FROM 形态的逐函数 coldeflist
    非空为手工构造异常，标记 unsupported）；
  - `RangeSubselect.lateral` → `LATERAL (select) AS x`（原 unsupported
    标记移除）；`Alias.colnames` → ` (c1, c2)`（`RangeVar`/连接别名/
    USING 别名/子查询别名通用）；
  - `TABLE` 哨兵 → `TABLE rel [ORDER BY … LIMIT … FOR UPDATE …]`；
  - 锁定子句 → `FOR <strength> [OF r1, r2] [NOWAIT|SKIP LOCKED]`（渲染
    在 ORDER BY/LIMIT 之后——AST 不记录书写顺序，上游
    `select_clause … select_limit opt_for_locking_clause` 允许该顺序）；
    集合运算操作数携带锁定子句时强制加括号（`setop_operand_has_tail`
    纳入 `locking_clause`）；
  - `IntoClause` → `INTO [TEMP|UNLOGGED] rel`（`'p'` 省略关键字——
    `INTO newtbl` 与 `INTO TABLE newtbl` AST 同形；渲染位置在目标列表
    与 `FROM` 之间）；`into_clause_sql` 对 `colNames`/`options`/
    `tableSpaceName`/`viewQuery`/`skipData`/非 Noop `onCommit` 等非默认
    字段标记 unsupported（`SELECT INTO` 路径恒为上游缺省值）；
  - `GroupingSet` → `()` / `ROLLUP(a, b)` / `CUBE(a, b)` /
    `GROUPING SETS(a, (a, b), ())`（content 走 `expr_sql`，隐式行/
    内层分组集同口径）；`GroupingFunc` → `GROUPING(a, b)`；
  - `SortBy` USING 形态 → `expr USING <op> [NULLS FIRST|LAST]`（原
    unsupported 标记移除）；
  - `node_kind` 补 5 个新变体；`query_references_relation` 补
    `RangeFunction`（functions 递归）/`LockingClause`/`GroupingSet`/
    `GroupingFunc`/`Alias` 的遍历。
- AST（`src/dialect/pg/ast.rs`）：`Node::{Alias, RangeFunction,
  LockingClause, GroupingSet, GroupingFunc}`（新变体/新节点，均按上游
  字段镜像）；`LockClauseStrength`/`LockWaitPolicy`/`GroupingSetKind`
  枚举（判别值 = 上游枚举序号，`code`/`from_code` 走 `<ival>` 通道）；
  `Alias.colnames` 改 `Vec<Node>`；`SelectStmt.locking_clause` 新字段；
  `insert_select_options` 锁定子句建模 + 检查顺序对齐上游。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **809 条**（**771 checked** +
  **38 gaps**；较第十八片 +43 语句/+42 checked/+1 gaps——新增 42 条
  第十九片 canonical 正例，原 4 条拒绝行（LATERAL 子查询、函数表、
  SELECT INTO、FOR UPDATE）移入支持区，另补 5 条保留拒绝形态
  （TABLESAMPLE、XMLTABLE ×2、LIMIT #,#、列定义表 COLLATE）锁定文案）。
- 生成物：`parser_gen.rs` 58,804 行，sha256
  `7908804f728faee0a75f57bc2ab2fbfddfb1b2fbfaf0e7677c3aa4925dc815f6`；
  动作臂 2,185（不变），`TODO(adapt)` 1,354 → 1,312（净转正 42 桩；
  另有 19 条显式拒绝臂转直译，共改写 61 个动作臂）。
- 栈帧纪律：本片**未新增** `CoreYySType` 成员（`func_alias_clause`/
  `rowsfrom_item` 复用 `<list>`——元素用 `Node::Alias`/`Node::List`
  承载上游二元素 List；锁定 strength/waitPolicy 走 `<ival>`；
  `opt_ordinality` 走既有 `<boolean>`；新节点 `RangeFunction`/
  `LockingClause`/`GroupingSet`/`GroupingFunc` 均为 `Box` 或小于 `Node`
  现有最大变体——`Node` 新增的 `Alias` 非盒变体 48 字节 < 216 字节，
  `Node` 维持 216 字节），union 体积维持 1,352 字节；`yyparse`
  栈帧维持 ~1.45 MiB 量级（2 MiB 测试线程栈下安全余量不变）。



## 4.19 切片二十：utility/事务族

golden：`tests/pg_utility_txn_roundtrip.rs`（23 个用例：AST 断言 +
canonical 文本 + 含 span 的 `parse -> unparse -> parse` 同构 + 非canonical
输入的 canonical 化断言 + malformed/保留拒绝 span + 多语句混合）。

- **事务语句**（`TransactionStmt`，原桩转直译）：
  - `BEGIN [WORK|TRANSACTION] [modes]`（`TransactionStmtLegacy`）→
    `TRANS_STMT_BEGIN`；`START TRANSACTION [modes]` → `TRANS_STMT_START`；
    `COMMIT [WORK|TRANSACTION] [AND [NO] CHAIN]` → `TRANS_STMT_COMMIT`
    （`END` 同 kind）；`ROLLBACK …`/`ABORT …` → `TRANS_STMT_ROLLBACK`；
    `SAVEPOINT sp` → `TRANS_STMT_SAVEPOINT`；`RELEASE [SAVEPOINT] sp` →
    `TRANS_STMT_RELEASE`；`ROLLBACK [WORK] TO [SAVEPOINT] sp` →
    `TRANS_STMT_ROLLBACK_TO`；`PREPARE TRANSACTION 'gid'` →
    `TRANS_STMT_PREPARE`；`COMMIT|ROLLBACK PREPARED 'gid'` →
    `TRANS_STMT_COMMIT_PREPARED`/`ROLLBACK_PREPARED`；
  - transaction modes（`transaction_mode_item` ×5：`ISOLATION LEVEL <iso>`/
    `READ [ONLY|WRITE]`/`[NOT] DEFERRABLE`）→ `TransactionCmd`
    （上游 `makeDefElem` 的类型化镜像，DEVIATIONS D-41；`iso_level` 走
    `<str>`，布尔走 `makeIntConst(1/0, @1)`）；
  - canonical unparse：`WORK`/`TRANSACTION`/`SAVEPOINT`（RELEASE/ROLLBACK TO
    后）/`AND NO CHAIN` 噪音词省略（AST 无痕迹）；`ABORT`→`ROLLBACK`、
    `END`→`COMMIT`（上游同 kind）；modes 空格连接、顺序保留。
- **SET/RESET/SHOW**（原桩转直译）：`VariableSetStmt`（VAR_SET_VALUE/
  DEFAULT/CURRENT/MULTI/RESET/RESET_ALL；上游 `VariableResetStmt` 产出同一
  节点）+ `VariableShowStmt`。特形参数 AST 内是普通参数名（与上游一致）：
  `TIME ZONE`→`timezone`、`NAMES`→`client_encoding`、`SCHEMA`→`search_path`、
  `ROLE`→`role`、`SESSION AUTHORIZATION`→`session_authorization`、
  `XML OPTION`→`xmloption`；`SET TRANSACTION …`/`SET SESSION CHARACTERISTICS
  AS TRANSACTION …`/`SET TRANSACTION SNAPSHOT 'id'` → VAR_SET_MULTI
  （args = TransactionCmd 列表 / [StringConst]）；`SET CATALOG` 沿用上游
  同文案拒绝（`current database cannot be changed`）。
- **PREPARE/EXECUTE/DEALLOCATE**（原桩转直译）：`PrepareStmt`
  （`PREPARE name [(types)] AS stmt`；`type_list` 转 `Node::TypeName`
  列表；PreparableStmt 的 MERGE 桩 → Empty 门拒绝）；`ExecuteStmt`
  （`EXECUTE name [(args)]` + `CREATE [OptTemp] TABLE [IF NOT EXISTS]
  target AS EXECUTE name [(args)] [WITH DATA]`（上游 cram 进
  `CreateTableAsStmt`，TEMP/UNLOGGED 沿用 CTAS 同口径拒绝））；
  `DeallocateStmt`（`DEALLOCATE [PREPARE] name|ALL`）。
- **VACUUM/ANALYZE**（原桩转直译）：`VacuumStmt{options: List<DefElem>,
  rels: List<VacuumRelation>, is_vacuumcmd}`；legacy `FULL/FREEZE/VERBOSE/
  ANALYZE` 旗标与括号选项 AST 同形（都是 DefElem 列表），canonical 取
  括号形态；`vacuum_relation: qualified_name opt_name_list` →
  `makeVacuumRelation` 镜像。
- **LISTEN/NOTIFY/UNLISTEN/DISCARD/CLOSE/FETCH/MOVE**（原桩转直译）：
  `ListenStmt`/`NotifyStmt{conditionname, payload}`/
  `UnlistenStmt{conditionname}`（`UNLISTEN '*'` 与上游同为 NULL）/
  `DiscardStmt{target}`（`TEMPORARY` 与 `TEMP` 同形）/
  `ClosePortalStmt{portalname}`（`CLOSE ALL` 为 NULL）/
  `FetchStmt{direction, howMany, portalname, ismove}`（`FETCH_ALL` =
  `LONG_MAX` 镜像 `i64::MAX`；canonical：FROM/IN/FORWARD/缺省计数 1 省略，
  `LAST` 与 `ABSOLUTE -1` 同形取关键字）。
- **DECLARE/EXPLAIN/LOCK**（原桩转直译）：`DeclareCursorStmt{portalname,
  options, query}`（上游恒附加 `CURSOR_OPT_FAST_PLAN` 0x0100，渲染剥离；
  `WITHOUT HOLD` 与缺省同形）；`ExplainStmt{query, options}`（legacy
  `ANALYZE [VERBOSE]` 与括号选项同形；ExplainableStmt 的 MERGE/物化视图/
  CTAS 桩 → Empty 门拒绝）；`LockStmt{relations, mode, nowait}`
  （`lock_type` ×8 走 `<ival>` 携带 `lockdefs.h` 的 LOCKMODE 1..=8，缺省
  `AccessExclusiveLock`；canonical 省略缺省 `IN … MODE` 与 `TABLE` 噪音词）。
- **序列族**（原桩转直译）：`CreateSeqStmt{sequence, options, ownerId=0,
  for_identity=false, if_not_exists}`/`AlterSeqStmt{sequence, options,
  for_identity=false, missing_ok}`；`SeqOptElem` ×16 → `DefElem`
  （`as`/`cache`/`cycle`/`increment`/`logged`/`maxvalue`/`minvalue`/
  `owned_by`/`sequence_name`/`start`/`restart`/`unlogged`；`NO MAXVALUE`/
  `NO MINVALUE`/裸 `RESTART` 为 arg=NULL）；`NumericOnly` ×4（FCONST 原文
  + `doNegateFloat` 镜像）；`DROP SEQUENCE` 经 `DropStmt`
  （OBJECT_SEQUENCE，`object_type_any_name` 放行清单扩 SEQUENCE）；
  `OptTemp` ×7 转直译（`'t'/'u'`；GLOBAL TEMP 弃用 WARNING 丢弃为受控
  偏差，D-41）。
- **CREATE/DROP SCHEMA**（原桩转直译）：`CreateSchemaStmt{schemaname,
  authrole, schemaElts, if_not_exists}`（`RoleSpec` ×5 + `auth_ident` ×2；
  `public` 特判 ROLESPEC_PUBLIC、`none` 沿用上游保留名报错）；内嵌子语句
  形态（`schema_stmt` 族）本片未译：非 IF NOT EXISTS 形态显式拒绝
  （`CREATE SCHEMA schema elements are not supported`），IF NOT EXISTS +
  元素沿用上游同文案（`CREATE SCHEMA IF NOT EXISTS cannot include schema
  elements`）；`DROP SCHEMA` 经 `DropStmt`（OBJECT_SCHEMA，
  `drop_type_name` SCHEMA 臂转直译，`drop_type_name` 其余对象保持拒绝）。
- **utility 拒绝面（`stmt:` 门 ×90）**：本片起，全部未译 utility/DDL
  语句在 `stmt:` 层显式 `yyerror + YYERROR`（此前是桩返回 Empty 被
  `stmtmulti` 静默丢弃）：`TRUNCATE`/`MERGE`/`CALL`/`CHECKPOINT`/`CLUSTER`/
  `COMMENT ON`/`SET CONSTRAINTS`/`COPY`/`DO`/`LOAD`/`REINDEX`/
  `SECURITY LABEL`/`GRANT`/`REVOKE`（含 ROLE 变体）/`CREATE|DROP|ALTER
  DATABASE`/`CREATE|DROP|ALTER ROLE|USER|GROUP`/`CREATE|DROP|ALTER
  TABLESPACE`/`CREATE EXTENSION`/`CREATE|ALTER FUNCTION`/
  `DROP FUNCTION|PROCEDURE`/`DROP AGGREGATE`/`DROP OPERATOR`/
  `CREATE|DROP TRIGGER`/`CREATE RULE`/`CREATE TYPE|OPERATOR|AGGREGATE|
  COLLATION`（DefineStmt）/`CREATE DOMAIN|CAST|CONVERSION|TRANSFORM|
  LANGUAGE|POLICY|PUBLICATION|SUBSCRIPTION|STATISTICS|MATERIALIZED VIEW|
  ACCESS METHOD|EVENT TRIGGER|SERVER|FDW|USER MAPPING`/
  `REFRESH MATERIALIZED VIEW`/`DROP OWNED`/`REASSIGN OWNED`/`ALTER …`
  全族等。判定依据：节点族（`FunctionParameter`/`ObjectWithArgs`/
  publication/publication 对象/文本搜索/订阅等）未建模，转正需先译
  函数签名族与 ACL 族，超出本片范围；文案统一 `X is not supported`
  （`CREATE ASSERTION` 沿用上游 `CREATE ASSERTION is not yet implemented`）。
- canonical unparse（`src/dialect/pg/unparse.rs`）：`TransactionStmt`/
  `TransactionCmd`/`VariableSetStmt`（`SET [LOCAL] name TO v[, …]`，
  timezone 参数还原 `SET [LOCAL] TIME ZONE …` 特形——`INTERVAL` TypeCast
  实参只能经 TIME ZONE 臂再解析）/`VariableShowStmt`（`SHOW ALL` 取关键字
  形态）/`PrepareStmt`/`ExecuteStmt`/`DeallocateStmt`/`VacuumStmt`/
  `ListenStmt`/`NotifyStmt`/`UnlistenStmt`（`*` 形态）/`DiscardStmt`/
  `ClosePortalStmt`/`FetchStmt`/`DeclareCursorStmt`/`ExplainStmt`/
  `LockStmt`/`CreateSeqStmt`/`AlterSeqStmt`（序列选项关键词还原：
  `NO MAXVALUE`/`NO CYCLE`/裸 `RESTART` 等由 arg=NULL 区分）/
  `CreateSchemaStmt`/`RoleSpec`；`drop_sql` 扩 SEQUENCE/SCHEMA（SCHEMA 的
  objects 元素是裸 `Node::String`，与上游 name_list 形态一致）；
  `node_kind` 补 24 个新变体；`query_references_relation` 补
  `PrepareStmt`/`DeclareCursorStmt`/`ExplainStmt`/`ExecuteStmt` 遍历。
- AST（`src/dialect/pg/ast.rs`）：`Node` 新增 24 个变体
  （`TransactionStmt`/`TransactionCmd`（非盒，40 B）/`VariableSetStmt`/
  `VariableShowStmt`/`PrepareStmt`/`ExecuteStmt`/`DeallocateStmt`/
  `VacuumStmt`/`VacuumRelation`/`ListenStmt`/`NotifyStmt`/`UnlistenStmt`/
  `DiscardStmt`/`ClosePortalStmt`/`FetchStmt`/`DeclareCursorStmt`/
  `ExplainStmt`/`LockStmt`/`CreateSeqStmt`/`AlterSeqStmt`/
  `CreateSchemaStmt`/`DefElem`/`RoleSpec`（非盒）/`TypeName`（非盒包装））；
  枚举 `TransactionStmtKind`/`VariableSetKind`/`DiscardMode`/
  `FetchDirection`/`DefElemAction`/`RoleSpecType`（判别值 = 上游枚举顺序）；
  常量 `FETCH_ALL`/`CURSOR_OPT_*`（0x01..0x20、FAST_PLAN 0x100）/
  `*_LOCK`（1..=8）；`ObjectType` 补 `Sequence`/`Schema`；
  辅助 `make_string_const`/`make_boolean`/`make_def_elem`/
  `make_vacuum_relation`/`transaction_cmd`。
- **动作臂出栈（`src/dialect/pg/actions.rs`，新模块）**：fork 的 `$N` 展开是
  整 union 的 `mem::take`（sret 暂存槽按臂独立、互不复用），+212 动作臂
  内联会把 `yyparse` 帧推到 ~1.98 MiB（libtest 2 MiB 线程栈溢出）。
  带构造的动作体挪到 `actions.rs` 的帧槽辅助函数（`&mut [CoreYySType]`
  + 槽位号）：动作一行调用，槽位抽取在辅助帧内做**字段级** take
  （`frame[i-1].node` 等，暂存槽只有字段本身大小），辅助帧全臂复用
  （取 max 不叠加 sum）。帧回落 ~1.73 MiB（第十九片 ~1.63 MiB 同量级；
  测试线程 2 MiB 栈下实测最小可用 ~1.85 MiB）；`YYERROR` 控制流留动作侧
  （辅助返回 `Option`/`Result`）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **912 条**（**874 checked** +
  **38 gaps**；较第十九片 +103 语句/+103 checked/gaps 不变——103 条第二十片
  canonical 正例全部直转，无新增拒绝行）。
- 生成物：`parser_gen.rs` 59,731 行，sha256
  `9396c8ea345e91db9df81adf561b0597665cf9796bc5c62c63820cb1153aa733`；
  动作臂 2,185 → **2,275**（+90 = `stmt:` 拒绝门臂），
  `TODO(adapt)` 1,312 → **1,072**（净转正 240 桩；另有 2 条已直译臂改写
  （`DropStmt` 放行清单扩 SEQUENCE））。
- 栈帧纪律：本片**未新增** `CoreYySType` 成员（事务模式项走 `<node>`
  （`Node::TransactionCmd` 非盒 40 B < 216 B）；`TransactionCmd` 的
  `defname` 借用上游 `makeDefElem` 的 defname 命名；union 维持 1,352
  字节、`Node` 维持 216 字节）；`yyparse` 帧经动作臂出栈维持在
  ~1.73 MiB（细节见 DEVIATIONS D-41）。

## 4.20 切片二十一：剩余 DDL

golden：`tests/pg_ddl_rest_roundtrip.rs`（23 个用例：分区四策略 +
`PARTITION OF` 各 bound 形态 + 带列清单、INHERITS、TEMP/UNLOGGED/GLOBAL
canonical 化、ON COMMIT 三形态、TABLESPACE/USING am（表 + 索引）、表级
DEFERRABLE、CHECK/FK `NOT VALID`、`NO INHERIT`、EXCLUDE 全形（含 WHERE 与
`OPERATOR()` 装饰 canonical 化）、UNIQUE|PRIMARY KEY USING INDEX、opclass
参数、ALTER TABLE 新子命令 16 形态、RENAME 三对象类型、列级 STORAGE +
拒绝面 span + 多语句混合）。

- **分区族**（原桩/拒绝臂转直译，新节点 `PartitionSpec`/`PartitionElem`/
  `PartitionBoundSpec`/`PartitionCmd`，mirror parsenodes）：
  - `PartitionSpec: PARTITION BY ColId '(' part_params ')'` →
    `{strategy, partParams, location}`；strategy 字符串经
    `parsePartitionStrategy` 镜像（list/range/hash 大小写不敏感，非法值
    上游同文案 `unrecognized partitioning strategy "…"`）；
  - `part_elem` ×3（列 / `func_expr_windowless` / `'(' a_expr ')'` +
    `opt_collate opt_qualified_name`）→ `PartitionElem{name|expr,
    collation, opclass}`；`part_params` ×2 列表；
  - `PartitionBoundSpec` ×4：LIST `FOR VALUES IN (expr_list)` →
    `listdatums`；RANGE `FOR VALUES FROM (…) TO (…)` → `lowerdatums`+
    `upperdatums`；DEFAULT → `is_default`；HASH `FOR VALUES WITH
    (hash_partbound)` 在动作内折叠 `modulus`/`remainder` 两个 `DefElem`
    （重复/未知/缺失均为上游同文案错误）；`modulus`/`remainder` 非 HASH
    形态置 -1（镜像上游哨兵）；
  - `CreateStmt` ×6：基础两臂改走帧槽辅助（`relpersistence`/
    `inhRelations`/`partspec`/`accessMethod`/`options`/`oncommit`/
    `tablespacename` 全字段落位），`PARTITION OF` 两臂转直译
    （`inhRelations = list_make1(parent)`、`partbound = bound`）；
    `OF type` 两臂保持桩（stmt 门 `CREATE TABLE form is not supported`）；
  - `partition_cmd` ×3 + `index_partition_cmd` ×1 →
    `AlterTableCmd{subtype: AT_AttachPartition|AT_DetachPartition|
    AT_DetachPartitionFinalize, def: PartitionCmd{name, bound, concurrent}}`；
    `ALTER TABLE relation_expr partition_cmd` ×2 + `ALTER INDEX …
    alter_table_cmds` ×2 + `ALTER INDEX … index_partition_cmd` 转直译
    （`AlterTableStmt.objtype = OBJECT_TABLE|OBJECT_INDEX`）；
  - `OptTypedTableElementList`/`TypedTableElementList`/`TypedTableElement`/
    `columnOptions` ×7 转直译（`PARTITION OF` 列清单：`columnOptions`
    产出 typeName 为 NULL 的 `ColumnDef` + `SplitColQualList` 镜像）；
  - canonical unparse：`PARTITION BY {RANGE|LIST|HASH} (elem, …)`（表达式
    元素渲染为 `(expr)`，canonical 化 func_expr 裸形态）、
    `PARTITION OF parent [(cols)] <bound>`、`FOR VALUES IN/FROM…TO/WITH
    (modulus m, remainder r)/DEFAULT`、`ATTACH|DETACH PARTITION …
    [CONCURRENTLY|FINALIZE]`。
- **INHERITS**：`OptInherit: INHERITS '(' qualified_name_list ')'` →
  `CreateStmt.inhRelations`（元素为 `inh = true` 的 `Node::RangeVar`）。
- **临时 / UNLOGGED / ON COMMIT**：`OptTemp` 全族已直译（第二十片），本片
  摘除 `CreateStmt` 两臂的 `'p'` 门，`relpersistence 't'/'u'` 落位
  （`GLOBAL TEMP` 弃用 WARNING 丢弃口径不变，D-36/D-40）；
  `OnCommitOption` ×3 → `ONCOMMIT_{DROP|DELETE_ROWS|PRESERVE_ROWS}`。
- **TABLESPACE / USING access method**：`OptTableSpace`/`OptConsTableSpace`/
  `table_access_method_clause`/`ExistingIndex` ×4 转直译；`CreateStmt`
  `accessMethod`/`tablespacename` 落位（canonical 忠实输出 `USING heap`
  ——上游默认 heap，显式拼写进 AST）；`CREATE INDEX … TABLESPACE` 经既有
  `IndexStmt.tableSpace` 字段放行（unparse 补 `TABLESPACE` 段）；
  `create_as_target`（CTAS 目标）补齐 `tableSpaceName` 落位（此前
  TABLESPACE 在子规则拒绝、无静默丢）。
- **约束属性（上游 `processCASbits` 逐形态镜像）**：
  `ConstraintAttributeSpec` 摘除 `NOT VALID`/`NO INHERIT` 的笼统拒绝
  （位透传，DEFERRABLE 冲突检查不变），各 `ConstraintElem` 臂按上游
  形参组合处理：
  - CHECK：deferrable 形参 NULL → `CHECK constraints cannot be marked
    DEFERRABLE`（旧镜像文案 `cannot be DEFERRABLE` 修正为上游原文）；
    `NOT VALID` → `skip_validation`（`initially_valid = !skip_validation`）、
    `NO INHERIT` → `is_no_inherit`；
  - UNIQUE / PRIMARY KEY（含 `ExistingIndex` 形态）：`NOT VALID`/`NO
    INHERIT` 形参 NULL → `{UNIQUE|PRIMARY KEY} constraints cannot be
    marked {NOT VALID|NO INHERIT}`；
  - FOREIGN KEY：`NOT VALID` → `skip_validation`，`NO INHERIT` 拒绝；
  - EXCLUDE：`NOT VALID`/`NO INHERIT` 拒绝，DEFERRABLE 族放行。
- **EXCLUDE 约束**（全形直译）：`ConstraintElem: EXCLUDE
  access_method_clause '(' ExclusionConstraintList ')' opt_c_include
  opt_definition OptConsTableSpace OptWhereClause ConstraintAttributeSpec`
  → `Constraint{contype: EXCLUSION, access_method, exclusions,
  indexspace, where_clause, deferrable…}`；`ExclusionConstraintElem` ×2 →
  上游 `list_make2(index_elem, any_operator)` 形态（单元素 `Node::List`，
  内容 `[IndexElem, List(opnames)]`）；`OptWhereClause` ×2；
  `opt_c_include`/`opt_definition`（WITH reloptions）保持显式拒绝；
  canonical：缺省 `USING btree` 省略、`OPERATOR (schema.op)` 装饰与裸
  `WITH op` 同形取裸形态。
- **`UNIQUE|PRIMARY KEY USING INDEX`**：`ExistingIndex` →
  `Constraint.indexname`（keys 为空）；`USING INDEX TABLESPACE` →
  `Constraint.indexspace`（表/列级 UNIQUE|PRIMARY KEY 均放行）。
- **opclass 参数**：`index_elem_options` 第二臂（`opt_collate any_name
  reloptions opt_asc_desc opt_nulls_order`）转直译 → `IndexElem.opclassopts`；
  `reloptions`/`reloption_list`/`reloption_elem` ×4/`def_arg` ×6 转直译
  （`makeDefElem`/`makeDefElemExtended` 镜像，点分名 → `defnamespace`）；
  canonical：`ops(k = v, …)`；`def_arg` 的 `Sconst`/`reserved_keyword`/
  `NONE` 三形态同为 `Node::String` → canonical 渲染为字符串字面量（再解析
  经 `def_arg Sconst` 臂同形）。表级 `WITH (reloptions)`/`opt_reloptions`
  （存储参数）保持显式拒绝。
- **其余 ALTER TABLE 子命令**（24 个新 `AlterTableType` 判别值，上游
  `AT_*` 命名）：`VALIDATE CONSTRAINT`、`DROP CONSTRAINT [IF EXISTS]
  [CASCADE]`、`ALTER COLUMN … SET STORAGE <mode>`（`column_storage` ×2
  放行 → `def = makeString`）、`ALTER COLUMN … DROP EXPRESSION [IF
  EXISTS]`、`REPLICA IDENTITY {NOTHING|FULL|DEFAULT|USING INDEX name}`
  （新节点 `ReplicaIdentityStmt{identity_type, name}`）、`ENABLE|DISABLE
  TRIGGER [ALWAYS|REPLICA|ALL|USER]` ×8、`ENABLE|DISABLE [ALWAYS|REPLICA]
  RULE` ×4、`ENABLE|DISABLE|FORCE|NO FORCE ROW LEVEL SECURITY` ×4。
  `SET STATISTICS`/`SET (reloptions)`/`SET LOGGED|UNLOGGED`/`OWNER TO`/
  `INHERIT|NO INHERIT <parent>`/`OF|NOT OF`/`CLUSTER ON` 等
  `alter_table_cmd` 其余臂保持桩（cmds 门 `ALTER TABLE subcommand is not
  supported`）；`ALTER SEQUENCE|VIEW|MATERIALIZED VIEW|FOREIGN TABLE
  alter_table_cmds` 与 `ALL IN TABLESPACE` 保持桩，stmt 门文案更新为
  `only ALTER TABLE/INDEX subcommands are supported`（旧文案
  `only ALTER TABLE ADD/DROP COLUMN is supported` 已过时）。
- **RENAME**：`ALTER {SEQUENCE|INDEX|MATERIALIZED VIEW} [IF EXISTS] …
  RENAME TO` ×6 转直译（`RenameStmt.renameType = OBJECT_SEQUENCE|INDEX|
  MATVIEW`，`relationType` 同值——本镜像既有口径）；`ObjectType` 补
  `MatView`。
- **列级 `STORAGE <mode>`**（次要放行，与 `SET STORAGE` 共用
  `column_storage`）：`ColumnDef` 新增 `storageName: Option<String>`
  （上游 `storage_name`，`STORAGE DEFAULT` 归一 `"default"`）；
  canonical 忠实输出（lexer 对未加引号标识符 downcase，与 corpus 既有
  `COLLATE "C"` 行同口径）。
- **动作臂出栈**：延续 D-41 帧槽辅助模式（本片带构造的臂全部一行调用
  `actions.rs` 辅助，槽位字段级 take）；**未新增** `CoreYySType` 成员——
  `part_elem`/`PartitionBoundSpec`/`hash_partbound_elem`/`reloption_elem`
  的 `%type` 标签改指既有 `<node>` 通道（上游 `<partelem>`/
  `<partboundspec>`/`<defelt>` 不引入，见 DEVIATIONS D-42）；union 维持
  1,352 字节、`Node` 维持 216 字节；`yyparse` 帧经最小线程栈探测维持
  ~1.75 MiB 量级（最小可用线程栈 1850 KiB → **1895 KiB**，libtest 2 MiB
  下余量收窄但全量门禁绿）。
- **AST**（`src/dialect/pg/ast.rs`）：`Node` 新增 5 个变体
  （`PartitionSpec`/`PartitionElem`/`PartitionBoundSpec`/`PartitionCmd`/
  `ReplicaIdentityStmt`，均 Box）；枚举 `AlterTableType` +24（上游
  `AT_*` 名）；`ObjectType` +`MatView`；常量 `PARTITION_STRATEGY_{HASH,
  LIST,RANGE}`（'h'/'l'/'r'）与 `REPLICA_IDENTITY_{DEFAULT,NOTHING,FULL,
  INDEX}`（'d'/'n'/'f'/'i'）；`ColumnDef.storageName`；
  `query_references_relation` 补 5 个新变体（DDL 载体，返回 false）。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **960 条**（**931 checked** +
  **29 gaps**；较第二十片 +48 语句/+57 checked/gaps −9——48 条本片
  canonical 正例全部直转，9 条旧 DDL 拒绝行转 checked：PARTITION BY、
  INHERITS、ON COMMIT、TABLESPACE、USING am、EXCLUDE、UNIQUE USING
  INDEX、TEMP TABLE、ALTER INDEX ATTACH PARTITION）。
- 生成物：`parser_gen.rs` 59,731 → **59,741 行**，sha256
  `8a29d3378753e693ab552e0a4df7cd488cf290080b9ae92fd9ffe5ffdb32b96b`；
  动作臂 2,275（不变，无新产生式）；`TODO(adapt)` 1,072 → **989**
  （净转正 83 桩；另有 24 条已直译臂改写——15 条拒绝臂转直译 + 9 条
  翻译臂重写，清单见 §5.1.1b；另有 1 条 `stmt:` 门文案更新与
  `create_as_target` 的 `tableSpaceName` 落位补全）。
- 拒绝面更新（`tests/pg_ddl_{roundtrip,types_roundtrip,ddl_advanced_roundtrip}.rs`
  同步）：`UNIQUE (a) NOT VALID` → `UNIQUE constraints cannot be marked
  NOT VALID`、`CHECK … DEFERRABLE` → `CHECK constraints cannot be marked
  DEFERRABLE`；opclass 参数 / `ALTER INDEX ATTACH PARTITION` 等转正用例
  移入正例。

## 4.21 切片二十二：表达式级补充（PA8 承接首片）

goldens：`tests/pg_expr_pa8_roundtrip.rs`（21 个用例：Bit 字面量/TypeName
矩阵、ARRAY 字面量（含嵌套与空数组）、ANY/ALL 数组形态、下标/切片/多级/
混合链/`.*`/括号表达式/子查询下标、qual_Op 中缀与前缀、JSON_OBJECT 键值对
与子句全形、JSON_ARRAY 三形态、JSON_OBJECTAGG/JSON_ARRAYAGG（ORDER BY/
FILTER/OVER）、IS [NOT] JSON 全形、malformed span、`improper use of "*"`
上游同文案）。

- **Bit 字面量**（6 桩转正 + 2 拒绝臂改直译）：
  - `BitWithLength: BIT opt_varying '(' expr_list ')'` →
    `SystemTypeName("varbit"|"bit")` + `typmods = expr_list`、
    `location = @1`；`BitWithoutLength: BIT opt_varying` → varbit 无
    typmods、bit 缺省 `bit(1)`（`typmods = [makeIntConst(1, -1)]` 哨兵，
    unparse 据此 canonical 化裸 `BIT`）；`Bit` ×2 / `ConstBit` ×2 为
    `$$ = $1`（ConstBit 的 BitWithoutLength 臂按上游清 `typmods = NIL`
    ——typed-literal / ConstTypename 语境下 BIT 缺省为未知长度）；
  - `SimpleTypename: Bit` 与 `ConstTypename: ConstBit` 的
    `BIT types are not supported` 拒绝门移除（后者即 typed-literal
    白名单：`BIT '…'` / `BIT VARYING '…'` / `BIT(p) '…'` →
    `TypeCast`）。`CREATE TABLE` 列类型、`CAST`/`::` 共用同一 TypeName
    矩阵。`B'…'`/`X'…'` 位串字面量本就直译（`A_Const.bsval`，第二片），
    本片不动。
  - canonical：`bit(1)` 缺省哨兵省略 `(1)`（`location = -1` 哨兵，
    `FETCH FIRST ROW ONLY` 同口径）；显式长度保留 `BIT(3)`；
    `BIT VARYING` / `BIT VARYING(2)` 按 varbit 名还原。
- **`ARRAY[…]` 数组字面量**（原 `c_expr form is not supported` 门移除）：
  - `array_expr` ×3 → `makeAArrayExpr` 镜像
    `A_ArrayExpr{elements, location=@1}`（`'[' ']'` 空数组 elements =
    NIL）；`array_expr_list` ×2 → `list_make1`/`lappend`；
  - `c_expr: ARRAY array_expr` → 上游 `castNode(A_ArrayExpr, $2)` +
    最外层 `location` 改指 `ARRAY` 关键字（内部防御：非 A_ArrayExpr
    产物 `internal: ARRAY literal shape`）；
  - 嵌套数组逐层 `AArrayExpr` 忠实（`ARRAY[ARRAY[1], ARRAY[2, 3]]`）；
    `ARRAY[1][1]` 与上游同响应亮语法错误（下标化数组字面量必须先加括号，
    `(ARRAY[1])[1]` 可解析且 canonical 忠实保留括号）；
  - 第十七片的 `= ANY|ALL (ARRAY[1, 2])` c_expr 门随之转正：
    `A_Expr{OpAny|OpAll}` 的 `rexpr` 为 `Node::AArrayExpr`。
- **下标/切片间接**（4 桩转正 + 2 拒绝臂改直译）：
  - `indirection_el: '[' a_expr ']'` →
    `A_Indices{is_slice: false, lidx: NULL, uidx: $2}`；
    `'[' opt_slice_bound ':' opt_slice_bound ']'` →
    `{is_slice: true, lidx: $2, uidx: $4}`（任一侧可省 = `Node::Empty`
    = 上游 NULL）；`opt_slice_bound` ×2（`$$ = $1` / `$$ = NULL`）；
  - `columnref: ColId indirection` 重写为上游 `makeColumnRef` 完整镜像：
    无下标时全部 indirection 并入 `ColumnRef.fields`（`lcons(colname, …)`）；
    出现 `A_Indices` 时按 `nfields` 切分——前段字段留在
    `ColumnRef.fields`、尾段（含首个下标）进
    `A_Indirection{arg: ColumnRef, indirection: tail}`；
    `A_Star` 不在末尾报上游同文案 `improper use of "*"`（锚列引用起点；
    `check_indirection` 镜像），**`subscripting is not supported` 门移除**；
  - `c_expr: '(' a_expr ')' opt_indirection` →
    `expr_with_indirection`（`check_indirection` + 非 indirection 为空时
    包装 `A_Indirection`；`(a + b)[1]` canonical 按 arg 形态补括号）；
  - `c_expr: select_with_parens indirection` →
    `SubLink{EXPR_SUBLINK, @1}` 外包 `A_Indirection`
    （`SELECT (SELECT 1)[1]` 直译）；
  - `c_expr: PARAM opt_indirection` 保持显式拒绝（`ParamRef` 未建模，
    `c_expr form is not supported`）。
- **`qual_Op`**（2 桩转正 + 4 拒绝臂改直译）：`Op` →
  `list_make1(makeString($1))`（与 `qual_all_Op`/`subquery_Op` 同形）；
  `OPERATOR '(' any_operator ')'` → `$$ = $3`（限定名列表）；
  `a_expr qual_Op a_expr` / `qual_Op a_expr` / `b_expr` 两侧 ×4 →
  `makeA_Expr(AEXPR_OP, $2, …)` 镜像（名取整个列表；前缀形态
  `lexpr = NULL`）。canonical：单段裸运算符拼写；多段
  `OPERATOR (schema.op)`（末段运算符裸写、前段标识符口径，与
  `ORDER BY … USING` 第十九片同口径）；前缀 `OPERATOR (…) x` 与
  操作数间保留空格。单段 `OPERATOR (+)` 与裸运算符同 AST（仅
  `location` 不同）→ canonical 取裸形态（非 canonical 输入，
  单独断言 canonical 文本）。
- **JSON 构造器族**（33 桩转正 + 5 拒绝臂改直译 + 2 白名单门扩容）：
  - `json_value_expr` → `makeJsonValueExpr($1, NULL, castNode(JsonFormat,
    $2))` 镜像 `JsonValueExpr{raw_expr, formatted_expr: NULL, format}`；
  - `json_format_clause_opt` ×2 → `makeJsonFormat(JS_FORMAT_JSON, enc,
    @1)` / 缺省哨兵 `makeJsonFormat(JS_FORMAT_DEFAULT, JS_ENC_DEFAULT,
    -1)`；`json_encoding_clause_opt` ×2 → `makeJsonEncoding(name)`
    镜像（utf8/utf16/utf32 大小写不敏感，未知名上游同文案
    `unrecognized JSON encoding: <name>` 锚编码名）；
  - `json_output_clause_opt` ×2 → `JsonOutput{typeName,
    returning: JsonReturning{format}}` / NULL（`Node::Empty`）；
  - `json_predicate_type_constraint` ×5 → `<ival>` 上游枚举序号
    （`JSON`/`JSON VALUE_P` → `JS_TYPE_ANY`、`JSON ARRAY`、
    `JSON OBJECT_P`、`JSON SCALAR`）；`json_key_uniqueness_constraint_opt`
    ×5 → `<boolean>`（WITH UNIQUE [KEYS] = true；EMPTY = false，
    `%prec KEYS` 沿上游）；
  - `json_name_and_value` ×2 → `makeJsonKeyValue`（value 恒为
    `JsonValueExpr`，防御分支 `internal: JSON key/value shape`）；
    `json_name_and_value_list` / `json_value_expr_list` 列表 ×4；
  - null 子句：对象 `json_object_constructor_null_clause_opt` ×3
    （EMPTY = false）、数组 `json_array_constructor_null_clause_opt` ×3
    （EMPTY = **true**——上游注释 "empty means false for objects, true
    for arrays"）；
  - `JSON_OBJECT` ×2（`func_expr_common_subexpr`）：kv-list 形态 →
    `JsonObjectConstructor{exprs, absent_on_null=$4, unique=$5,
    output=$6, location=@1}`；`JSON_OBJECT(RETURNING …)` 空对形态 →
    `exprs = NULL`；legacy `JSON_OBJECT(args)` 普通实参形态维持
    第十八片 FuncCall（`pg_catalog.json_object`）；
  - `JSON_ARRAY` ×3：元素列表 → `JsonArrayConstructor{exprs, $4, $5,
    @1}`；`JSON_ARRAY()` → `exprs = NIL` + absent = true；子查询形态 →
    `JsonArrayQueryConstructor{query, format=$4, output=$5, absent_on_null
    = true /* XXX */, location=@1}`（`select_no_parens` 可携带 WITH/
    集合运算）；
  - `json_aggregate_func` ×2 → `JsonObjectAgg{arg, absent_on_null=$4,
    unique=$5, constructor: JsonAggConstructor{output=$6,
    agg_order = NULL, location=@1}}` / `JsonArrayAgg{arg, absent_on_null
    =$5, constructor: {agg_order=$4, output=$6, location=@1}}`；
    `func_expr: json_aggregate_func filter_clause over_clause` 把
    FILTER/OVER 写进 `JsonAggConstructor`（over 复用 `<windef>` 通道；
    空 clause 恒 None）；`func_expr` / `func_expr_windowless` 的裸
    `json_aggregate_func` 臂 `$$ = $1`（`JSON aggregate function is not
    supported` 门移除；func_expr_windowless 即 `func_expr_windowless`
    语境如分区键表达式）；
  - **`func_expr_common_subexpr` 白名单门扩容**：`JsonObjectConstructor`
    /`JsonArrayConstructor`/`JsonArrayQueryConstructor` 三节点加入
    `func_expr` / `func_expr_windowless` 两个消费臂的直译白名单（上游
    `$$ = $1` 无条件放行，白名单是本镜像的受控面）。
- **`IS [NOT] JSON` 谓词**（2 拒绝臂改直译）：
  `makeJsonIsPredicate($1, makeJsonFormat(DEFAULT, DEFAULT, -1),
  item_type, unique_keys, @1)` 镜像 `JsonIsPredicate{expr, format(恒
  缺省哨兵), item_type, unique_keys, location=@1(主语起点)}`；`IS NOT`
  形态外包 `makeNotExpr(pred, @1)`——NOT 与谓词共用主语起点位置，
  unparse 按同位置哨兵还原中缀 `x IS NOT JSON …`（`IS NOT DOCUMENT`/
  `IS NOT NORMALIZED` 同口径）。带 `FORMAT JSON` 的变体上游因语法冲突
  注释掉（gram.y 同），不产出。`JsonValueType` 的 `JSON VALUE_P` 与
  `JSON` 同判别值（`JS_TYPE_ANY`）、`WITHOUT UNIQUE [KEYS]` 与缺省同
  false——canonical 省略。
- **canonical unparse**（`src/dialect/pg/unparse.rs`）：
  - `AArrayExpr` → `ARRAY[e, …]`（嵌套递归；空 `ARRAY[]`）；
  - `A_Indirection` → `<arg><chain>`：链元素 `.` 字段（`ColId` 口径）、
    `.*`、`[expr]`、`[l:u]`（省略侧空）；arg 仅 `ColumnRef`（columnref
    臂形态）与 `SubLink`（`(SELECT …)` 自带括号）裸渲染，其余
    （paren 臂的任意 `a_expr`）按语法补括号 `(a + b)[1]`；
  - `A_Expr{Op}` 多段名 → `OPERATOR (schema.op)`（`aexpr_op_render`，
    与 `sortby_using_op_sql` 同口径）；前缀形态 `OPERATOR (…) x` 空格；
  - Bit TypeName：`pg_catalog.bit` typmods `[IntConst(1, -1)]` 哨兵 →
    裸 `BIT`；其余 typmods → `BIT(p)`；`pg_catalog.varbit` →
    `BIT VARYING`（+`(p)`）；
  - `JsonObjectConstructor` → `JSON_OBJECT(k : v, …[ ABSENT ON NULL]
    [ WITH UNIQUE] [ RETURNING …])`（子句全部在括号内、顺序按产生式；
    空对形态无 kv 时子句紧随 `(`）；`JsonArrayConstructor` →
    `JSON_ARRAY(v, …[ NULL ON NULL] [ RETURNING …])`（数组缺省
    ABSENT → 省略，显式 `NULL ON NULL` 保留）；`JsonArrayQueryConstructor`
    → `JSON_ARRAY(select[ FORMAT JSON[ ENCODING …]] [ RETURNING …])`；
  - `JsonObjectAgg` → `JSON_OBJECTAGG(k : v[ ABSENT ON NULL]
    [ WITH UNIQUE][ RETURNING …])`；`JsonArrayAgg` →
    `JSON_ARRAYAGG(v[ ORDER BY …][ NULL ON NULL][ RETURNING …])`
    （ORDER BY 在括号内）；两者 FILTER/OVER 尾段与 `FuncCall` 同渲染；
  - `JsonValueExpr` → `<expr>[ FORMAT JSON[ ENCODING UTF8|UTF16|UTF32]]`
    （缺省哨兵省略）；`JsonOutput` → `RETURNING <type>[ FORMAT …]`；
  - `JsonIsPredicate` → `<expr> IS [NOT] JSON [SCALAR|ARRAY|OBJECT]
    [WITH UNIQUE]`（`Any` 省略项类型；`neg` 由 `boolexpr_sql` 的
    NOT 同位置哨兵识别后传入）。
- **AST**（`src/dialect/pg/ast.rs`）：`Node` 新增 15 个变体
  （`AArrayExpr`/`AIndices`/`AIndirection`/`JsonFormat`/`JsonReturning`/
  `JsonOutput`/`JsonValueExpr`/`JsonKeyValue`/`JsonObjectConstructor`/
  `JsonArrayConstructor`/`JsonArrayQueryConstructor`/`JsonAggConstructor`/
  `JsonObjectAgg`/`JsonArrayAgg`/`JsonIsPredicate`，均按上游字段镜像、
  全部 Box——`Node` 维持 216 字节）；枚举 `JsonFormatType`/
  `JsonEncoding`/`JsonValueType`（判别值序与上游一致，`code`/`from_code`
  供 `<ival>` 通道）；镜像辅助 `make_json_format`/`make_json_value_expr`/
  `make_json_key_value`/`make_json_is_predicate`/`make_json_encoding`
  （未知名返回上游同文案 `Err`）；`query_references_relation` 补 15 个
  新变体（`JsonArrayQueryConstructor` 递归 query——`JSON_ARRAY(subquery)`
  可引用 FROM 关系，其余返回 false）。
- **动作臂出栈**：延续 D-41 帧槽辅助模式，本片带构造的臂全部一行调用
  `actions.rs` 辅助（`bit_with_length`/`array_expr`/`ind_el_subscript`/
  `make_column_ref`/`expr_with_indirection`/`sub_link_indirection`/
  `json_*` 族，槽位字段级 take；`Err(msg)`/`Err(())` 返回，动作侧
  `yyerror + YYERROR`）；标量 `$n`（boolean/ival）先绑定局部变量再传
  `&mut yyframe`（fork 的 `$N` 展开是整 union take，直接混用会双重借用）。
  **未新增** `CoreYySType` 成员——JSON helper 非终结符的 `%type` 标签
  上游本就走 `<node>`/`<list>`/`<ival>`/`<boolean>` 通道（gram.y 648–660），
  `array_expr`/`indirection_el`/`opt_slice_bound` 走既有 `<node>` 通道；
  union 维持 1,352 字节、`Node` 维持 216 字节。
- 栈帧纪律：yyparse 帧从第十九/二十一片的 ~1.75 MiB 量级增至 **~2.0 MiB
  量级**（本镜像探针：极深组合构造——嵌套 JSON_ARRAY(子查询)+嵌套
  ARRAY+多级下标+IS JSON 同句——最小可用线程栈 1895 KiB → **~2051 KiB**；
  30 层嵌套 ARRAY + 多级下标形态 2048 KiB（libtest 线程栈）可用）。
  全量门禁（`ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test
  --no-fail-fast`）绿；语料/fuzz/golden 输入均远浅于探针输入。
- 语料：`tests/corpus/pg_compat.txt` 扩至 **1,010 条**（**989 checked** +
  **21 gaps**；较第二十一片 +50 语句/+58 checked/gaps −8——本片新增 54 条
  canonical 正例，8 条旧拒绝行转 checked：`BIT '1'`、`JSON_OBJECT('a' : 1)`
  /`JSON_OBJECT()`、`JSON_ARRAY(1)`/`JSON_ARRAY(SELECT …)`、
  `JSON_ARRAYAGG(a)`、`= ANY (ARRAY[1, 2])`/`= ALL (ARRAY[1, 2])`；
  保留 gap：`SELECT B'1`（词法）、XMLTABLE ×2（本片维持精确拒绝）、
  `INSERT INTO t (a[1])`（目标列 indirection 门）等）。
- 生成物：`parser_gen.rs` 59,741 → **59,771 行**，sha256
  `5763ed5d56c7537b01ceabeffe820d6878593b3c2502833f4624e34f8581e432`；
  动作臂 2,275（不变，无新产生式）；`TODO(adapt)` 989 → **939**
  （净转正 50 桩：Bit 6 + array 5 + indirection_el 2 + opt_slice_bound 2 +
  qual_Op 2 + JSON helper 33；`json_name_and_value` 的 KEY 形态仍在
  bison 注释块内——上游注释掉的产生式，语法不可达，不计入桩数）
  另有 **17 条已直译/拒绝臂改写**：Bit 门 ×2（SimpleTypename/ConstTypename）、
  `c_expr: ARRAY array_expr`、`columnref: ColId indirection`（makeColumnRef
  镜像）、`c_expr: '(' a_expr ')' opt_indirection`、
  `c_expr: select_with_parens indirection`、`a_expr`/`b_expr` 的
  qual_Op ×4、`func_expr_common_subexpr` 白名单门 ×2（`func_expr`/
  `func_expr_windowless` 消费臂）、JSON 构造器 ×5（`JSON_OBJECT` ×2/
  `JSON_ARRAY` ×3）、`json_aggregate_func` 消费臂 ×3（filter/over + 两处
  裸形态）、`IS JSON` ×2。
- **XMLTABLE 维持精确拒绝**（本片 best-effort 评估后暂缓）：
  `table_ref` 的 `xmltable` ×2 维持 `XMLTABLE in FROM is not supported` /
  `LATERAL XMLTABLE in FROM is not supported`（语料 gap ×2 锁定）。转正
  需要 `RangeTableFunc`/`RangeTableFuncCol` 节点族、
  `xmltable_column_el` ×3（含 foreach 选项折叠与上游同文案校验）、
  `xmltable_column_option_el` ×4（`%type <defelt>` 标签改指，D-42 口径）、
  `xml_namespace_list`/`xml_namespace_el` ×4（`<target>` 通道承载
  ResTarget 形态）与 unparse 全链——节点族规模超出本片预算，作为 PA8
  后续片首个候选（精确拒绝文案不变，无静默丢语义路径）。

## 4.22 切片二十三：DML/utility 补充（PA8）

goldens：`tests/pg_dml_utility_pa8_roundtrip.rs`（11 个用例：MERGE 全形
（UPDATE/DELETE/DO NOTHING/INSERT 四动作 + AND 条件 + 别名 + WITH + 子查询
源 + OVERRIDING + DEFAULT VALUES + 多分支顺序）、TRUNCATE 全形、COPY 两臂
+ 选项全形 + 上游同文案错误、CALL/DO、物化视图（含 UNLOGGED/WITH NO
DATA/USING/TABLESPACE）、REFRESH、RECURSIVE VIEW、OF type、LIKE 位掩码、
SET CONSTRAINTS、拒绝面 span、多语句混合）。

- **MERGE**（PG15+ DML；`MergeStmt` + `MergeWhenClause` mirror parsenodes
  REL_16_16）：`opt_with_clause MERGE INTO relation_expr_opt_alias USING
  table_ref ON a_expr merge_when_list` → `MergeStmt{relation(含别名),
  source(table_ref 产物), join_condition, merge_when_list, with_clause}`；
  `merge_when_clause` ×5 → `MergeWhenClause{matched, command_type
  (CmdType 镜像 nodes.h 全枚举), override, condition, target_list,
  values}`；`merge_insert` ×5（VALUES/`OVERRIDING`/`(cols)`/组合/
  `DEFAULT VALUES`）、`merge_update`（`targetList = set_clause_list`）、
  `merge_delete`（无 SET）、`opt_merge_when_condition`（`AND` 附加条件，
  空形态 `Node::Empty`）。`merge_when_list` 按语法顺序 append（unparse
  忠实还原）。`%type <mergewhen>` 标签改指既有 `<node>` 通道（恒产出
  `MergeWhenClause` 节点，D-42 同款口径，不新增 union 成员）。
  canonical：目标别名 `AS`；INSERT 列清单在 OVERRIDING 之前（产生式顺序）。
  注意：`EXPLAIN`/`PREPARE` 的白名单未含 `MergeStmt`（本片未扩，维持
  `EXPLAIN of this statement form is not supported` 拒绝，PA8 后续候选）。
- **TRUNCATE**：`TRUNCATE opt_table relation_expr_list opt_restart_seqs
  opt_drop_behavior` → `TruncateStmt{relations: List<RangeVar>, restart_seqs,
  behavior}`；`opt_restart_seqs` ×3（`RESTART IDENTITY` = true）、
  `opt_drop_behavior` 既有通道。canonical：`TABLE` 噪音词、缺省
  `CONTINUE IDENTITY`/`RESTRICT` 省略。
- **COPY AST 镜像**（**PA8 讨论项 1**：文件 IO/`STDIN`/`STDOUT`/`PROGRAM`
  无条件 AST 镜像；wire 执行语义未支持，unparse 忠实还原 file/PROGRAM
  字符串原文）：`CopyStmt` 两臂（表形态 `copy_stmt_table` / 子查询形态
  `copy_stmt_query`）→ `CopyStmt{relation, query, attlist, is_from,
  is_program, filename, options, whereClause}`；选项族 ×39 桩转正——
  旧式 `copy_opt_item` ×13 / `copy_opt_list` ×2 / `opt_binary` ×2 /
  `copy_delimiter` ×2 与新式 `copy_generic_opt_*` ×9 / `copy_options` ×2
  / `copy_from` ×2 / `opt_program` ×2 / `copy_file_name` ×3 统一为
  `DefElem` 列表（上游同构：`BINARY` → `format=binary`、`DELIMITERS` →
  `delimiter`，`location` 保留各关键字位置）。`%type <defelt>` 五个
  （`opt_binary`/`copy_delimiter`/`copy_opt_item`/`copy_generic_opt_elem`/
  `dostmt_opt_item`）改指既有 `<node>` 通道。上游同文案错误保留：
  `STDIN/STDOUT not allowed with PROGRAM`（`parser_errposition(@8/@5)`）、
  `WHERE clause not allowed with COPY TO`（`@11`）。
  canonical unparse：**旧式语法**（`BINARY` 前缀（options 首位的
  `format=binary` 抽出）、`CSV`、`DELIMITERS 'x'`、`NULL AS`、`HEADER`/
  `FREEZE`（bool 载荷或泛型裸写 NULL arg——NULL 与 true 语义等价，受控
  偏差）、`QUOTE AS`、`ESCAPE AS`、`FORCE QUOTE (cols|*)`、`FORCE NOT
  NULL`、`FORCE NULL`、`ENCODING 'x'`）；泛型语法 canonical 化为旧式
  （`WITH (FORMAT CSV, HEADER)` → `CSV HEADER`）；改写不出旧式的形态
  （泛型字符串参数 `HEADER false`、未知 defname、数值/嵌套列表参数等）
  整句 `/* unsupported: COPY option shape */` 标记（不在 canonical 面，
  语料与 golden 均不用）。
- **CALL / DO**：`CALL func_application` → `CallStmt{func_call}`（上游
  `castNode(FuncCall, $2)`）；`DO dostmt_opt_list` → `DoStmt{args:
  List<DefElem>}`——`dostmt_opt_item` ×2（`Sconst` → `DefElem("as",
  makeString)`、`LANGUAGE NonReservedWord_or_Sconst` → `DefElem("language",
  makeString)`）。**PA8 讨论项 2**：体不解析，arg 为原文字符串
  （上游 `DO` 无 LANGUAGE 时 body 即 Sconst DefElem 'body'）。canonical：
  `LANGUAGE` 在体之前、体统一字符串字面量（`$$body$$` 与 `'body'` AST
  同形）。
- **物化视图**：`CreateMatViewStmt` ×2 → 上游 cram 形态
  `CreateTableAsStmt{objtype = OBJECT_MATVIEW, is_select_into = false,
  if_not_exists}` + `IntoClause` 携带 `relpersistence`（`OptNoLog` ×2：
  UNLOGGED = 'u'）与 `skipData`（`opt_with_data` 取反）；
  `create_mv_target`（`qualified_name opt_column_list
  table_access_method_clause opt_reloptions OptTableSpace` → `IntoClause`
  全字段落位；`opt_reloptions` 的 WITH (…) 沿用规则层拒绝）。
  `RefreshMatViewStmt`（`opt_concurrently qualified_name opt_with_data`）→
  `RefreshMatViewStmt{concurrent, relation, skipData}`。canonical：
  `CREATE [UNLOGGED] MATERIALIZED VIEW [IF NOT EXISTS] rel [(cols)]
  [USING am] [TABLESPACE ts] AS query [WITH NO DATA]`（CTAS 分支对
  `accessMethod`/`tableSpaceName` 的 unsupported 标记仅限 objtype=TABLE，
  D-42 口径不变）。
- **`CREATE RECURSIVE VIEW`**（`ViewStmt` RECURSIVE 两臂 ×2 转正）：上游
  `makeRecursiveViewSelect`（gram.y）改写——`WITH RECURSIVE v (aliases)
  AS query SELECT alias, … FROM v` 塞进 `ViewStmt.query`（合成位置全
  `-1`）；本镜像照抄改写并新增 `ViewStmt.recursive` 布尔保留书写形态
  （**受控偏差 D-43**：上游 AST 无此字段，canonical unparse 需要它从
  合成 CTE 抽回 `ctequery` 还原 `CREATE RECURSIVE VIEW` 而不是渲染合成
  文本——渲染合成文本时 WITH/CTE/ResTarget 的 `location = -1` 无法在
  reparse 中复现）。上游 RECURSIVE 臂的 `(columnList)` 为必选；
  `WITH CHECK OPTION` 的 recursive 专属文案
  （`WITH CHECK OPTION not supported on recursive views`）在
  `opt_check_option` 规则层不可达（规则已拒绝一切 CHECK OPTION 形态，
  文案 `WITH CHECK OPTION is not supported`），受控限制。
- **`CREATE TABLE … OF type`**（`CreateStmt` 两臂 ×2 转正）：`ofTypename
  = makeTypeNameFromNameList($6)`——`names` 为 `NameListToString` 的
  单个点分字符串、`location = @names`；`OptTypedTableElementList` 复用
  第二十一片 `TypedTableElement`（`columnOptions` 的 `WITH OPTIONS`
  标记上游即丢弃——两形态同 AST，canonical 取裸写）。
- **`LIKE tbl INCLUDING …`**（`TableLikeClause` 族 ×14 转正 +
  `TableElement` 拒绝臂改直译 ×1）：`TableLikeClause{relation, options
  位掩码}`（上游位掩码镜像——`CREATE_TABLE_LIKE_*` 常量按 PG16
  `parsenodes.h`：`COMMENTS=1<<0 … GENERATED=1<<4、IDENTITY=1<<5、
  STORAGE=1<<8`，`INCLUDING ALL` = `PG_INT32_MAX` 哨兵而非九位按位或；
  canonical 全列出有效位——置位枚举 `INCLUDING x`；`ALL` 先判哨兵再补
  `EXCLUDING <被清具名位>`，位形语法不可达的组合 unsupported 标记）。
- **`SET CONSTRAINTS`**（`ConstraintsSetStmt` 族 ×5 转正）：
  `ConstraintsSetStmt{constraints, deferred}`——`constraints_set_list`
  ×2（`ALL` = 空列表 = 上游 NIL）、`constraints_set_mode` ×2。
- **`stmt:` 门**：TRUNCATE/MERGE/COPY/SET CONSTRAINTS/DO/CALL/
  CreateMatViewStmt/RefreshMatViewStmt 八臂改放行；`CreateAsStmt` 门
  （CTAS 与 MatView 同产 `CreateTableAsStmt`）与 `ViewStmt` 门注释/文案
  更新（RECURSIVE 转正，防御文案改 `CREATE VIEW form is not supported`）；
  `CreateStmt` 的 `CREATE TABLE form is not supported` 门（OF 桩）退役。

## 4.23 切片二十四：函数 / 过程 / 聚合 / 操作符 / CAST / TRANSFORM 族（PA8）

goldens：`tests/pg_func_aggr_cast_roundtrip.rs`（11 个用例 + 1 个 `#[ignore]` 栈探针：
`CREATE [OR REPLACE] FUNCTION|PROCEDURE` 全选项/参数模式/默认值/`RETURNS TABLE`/
`SETOF`/`%TYPE`/SQL 标准体（`RETURN expr` + `BEGIN ATOMIC … END`）/PL/pgSQL 串体、
`ALTER FUNCTION|PROCEDURE|ROUTINE`、`DROP FUNCTION|PROCEDURE|ROUTINE`、
`CREATE|DROP AGGREGATE`（新旧语法/ordered-set/重复 VARIADIC 折叠）、
`CREATE|ALTER|DROP OPERATOR`（含一元 `NONE` 与 `= NONE`）、
`CREATE|DROP CAST`、`CREATE|DROP TRANSFORM`、负例与上游同文案校验 span、
多语句混合、`CoreYySType`/`Node` 体积断言）。

- **`CREATE [OR REPLACE] FUNCTION / PROCEDURE`**（`CreateFunctionStmt` ×4 +
  `opt_or_replace` ×2 + 参数族 + 选项族 + SQL 标准体，严格镜像上游 `parsenodes.h`）：
  - 四形态：普通 `RETURNS func_return`、`RETURNS TABLE '(' table_func_column_list ')'`
    （镜像上游 `mergeTableFuncParameters`——遇 OUT/INOUT 报同文案
    `OUT and INOUT arguments aren't allowed in TABLE functions`——与
    `TableFuncTypeName`：单列推导 `SETOF` 该列类型、多列推导 `SETOF pg_catalog.record`，
    `location = @7` 锚在 `TABLE`）、无 `RETURNS` 函数、`PROCEDURE`（`is_procedure = true`）；
  - 参数族：`func_args_with_defaults(_list)` ×4、`func_args(_list)` ×4、
    `func_arg_with_default` ×3（`DEFAULT` 与 `=` 同 AST，canonical 取 `DEFAULT`）、
    `func_arg` ×5（SQL99 `mode name type` 与 Oracle `name mode type` 同 AST，
    canonical 取 `mode name type`）、`arg_class` ×5（`IN`/`OUT`/`INOUT`/`IN OUT`/
    `VARIADIC` → `FunctionParameterMode` 字符码经 `<ival>` 通道）、
    `table_func_column(_list)` ×3（`mode = FUNC_PARAM_TABLE`）；
  - **`func_return`/`func_type` + `Typename` `SETOF`**（审计可达静默桩清零：3 → **0**）：
    `Typename` 的 3 条 `SETOF` 拒绝臂（`SETOF SimpleTypename opt_array_bounds` /
    `ARRAY [n]` / `ARRAY`）转直译；`func_type` ×3（`Typename` / `t.col%TYPE` /
    `SETOF t.col%TYPE`）直译，补齐 `def_arg: func_type` 已知可达桩；
  - 选项族：`opt_createfunc_opt_list`/`createfunc_opt_list` ×3、`createfunc_opt_item` ×5
    （`AS func_as` / `LANGUAGE` / `TRANSFORM transform_type_list` / `WINDOW` /
    `common_func_opt_item`）、`common_func_opt_item` ×17（`CALLED ON NULL INPUT` /
    `RETURNS NULL ON NULL INPUT` / `STRICT` / `IMMUTABLE|STABLE|VOLATILE` /
    `[EXTERNAL] SECURITY DEFINER|INVOKER` / `[NOT] LEAKPROOF` / `COST` / `ROWS` /
    `SUPPORT` / `FunctionSetResetClause` / `PARALLEL`）、`FunctionSetResetClause` ×2
    （`SET set_rest_more` / `VariableResetStmt`）、`func_as` ×2（单串 / 双串）、
    `transform_type_list` ×2；
  - **体处理决策（PA8 讨论项 2）**：
    - 外部语言/字符串体（`AS '…'` / `AS $$…$$` / `AS 'obj', 'sym'`，如 `LANGUAGE plpgsql` /
      `sql` / `c`）保留原文字符串不解析（与上游一致，canonical 统一单引号串）；
    - SQL 标准体（`opt_routine_body` ×3 / `routine_body_stmt_list` ×2 / `ReturnStmt` ×1）
      **按上游真解析**（无需降级原文切片）：`RETURN a_expr` → `ReturnStmt { returnval }`；
      `BEGIN ATOMIC routine_body_stmt_list END` → 单元素外层列表
      `Node::List([Node::List(stmts)])`（与上游 `list_make1($3)` 同构，区分空复合体与无体
      `Node::Empty`；空语句按上游丢弃；内部 `stmt` 复用既有门控，遇未译语句响亮拒绝）。
- **`ALTER FUNCTION|PROCEDURE|ROUTINE`**（`AlterFunctionStmt` ×3 +
  `alterfunc_opt_list` ×2）：复用 `function_with_argtypes` 与 `common_func_opt_item`；
  尾部 `opt_restrict` 噪音词上游丢弃，canonical 省略。
- **`DROP FUNCTION|PROCEDURE|ROUTINE`**（`RemoveFuncStmt` ×6 → `DropStmt`，
  `ObjectType::{Function, Procedure, Routine}`）：`function_with_argtypes(_list)` ×6
  （`func_name func_args` 走 `extractArgTypes` 排除 OUT/TABLE、`type_func_name_keyword`
  走 `.keyword` 通道遵循 D-41、`ColId`、`ColId indirection` 走 `check_func_name` 校验）。
- **聚合族**（`CREATE [OR REPLACE] AGGREGATE` 新旧语法 + `DROP AGGREGATE`）：
  - PG16 统一走 `DefineStmt { kind: Aggregate, oldstyle, defnames, args, definition, replace }`；
  - 新语法：`definition`/`def_list`/`def_elem` ×5 + `aggr_args` ×4（`(*)` / 普通列表 /
    `ORDER BY …` / `direct ORDER BY ordered` 走 `makeOrderedSetArgs` 镜像：末位 VARIADIC
    校验忽略 `location` 比较 `TypeName` 并折叠重复项，错误文案与上游逐字一致）+
    `aggr_args_list` ×2 + `aggr_arg` ×1（OUT/INOUT 报上游同文案
    `aggregates cannot have output arguments`）；
  - 旧语法（pre-8.2）：`old_aggr_definition`/`old_aggr_list`/`old_aggr_elem` ×4
    （`IDENT '=' def_arg`）；
  - `DROP AGGREGATE`：`RemoveAggrStmt` ×2 + `aggregate_with_argtypes(_list)` ×3
    （`DropStmt { remove_type: Aggregate }`；ordered-set 在 `ObjectWithArgs` 中不含
    `ndirectargs`，canonical 归一为逗号列表）。
- **操作符 / CAST / TRANSFORM 族**：
  - `CREATE OPERATOR`：`DefineStmt` 第 3 臂（`kind = Operator`，复用 `any_operator` +
    `definition`）；
  - `ALTER OPERATOR … SET (…)`：`AlterOperatorStmt` ×1 + `operator_def_list` ×2 +
    `operator_def_elem` ×2（`= NONE` → `arg = Node::Empty`）+ `operator_def_arg` ×5；
  - `DROP OPERATOR`：`RemoveOperStmt` ×2 + `operator_with_argtypes(_list)` ×3 +
    `oper_argtypes` ×4（二元 / 左一元 `(NONE, t)` / 右一元 `(t, NONE)` / 单参报上游同文案
    `missing argument` 锚 `@3` `')'`）；
  - `CREATE/DROP CAST`：`CreateCastStmt` ×3（`WITH FUNCTION` / `WITHOUT FUNCTION` /
    `WITH INOUT`）+ `cast_context` ×3（`CoercionContext::{Implicit, Assignment, Explicit}`）+
    `DropCastStmt` ×1（`DropStmt { remove_type: Cast, objects: [[src, tgt]] }`）+
    `opt_if_exists` ×2；
  - `CREATE/DROP TRANSFORM`：`CreateTransformStmt` ×1 + `transform_element_list` ×4
    （`TO SQL, FROM SQL` 与 `FROM SQL, TO SQL` 同 AST，canonical 取 `FROM SQL` 在前）+
    `DropTransformStmt` ×1（`DropStmt { remove_type: Transform, objects: [[type, lang]] }`）。
- **`stmt:` 门与保留拒绝**：放行 10 条语句（`CreateFunctionStmt`/`AlterFunctionStmt`/
  `RemoveFuncStmt`/`RemoveAggrStmt`/`RemoveOperStmt`/`AlterOperatorStmt`/
  `CreateCastStmt`/`DropCastStmt`/`CreateTransformStmt`/`DropTransformStmt`）；
  `stmt: DefineStmt` 收窄为节点门（仅放行 `Node::DefineStmt(_)`，其余 13 臂
  `CREATE TYPE / COLLATION / TEXT SEARCH` 保持桩并显式拒绝
  `CREATE TYPE/COLLATION/TEXT SEARCH is not supported`）。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助（含透传臂
  `take_node`/`take_list`/`take_typnam`，零整 union `$N` sret 槽）；**未新增**
  `CoreYySType` 成员（`<objwithargs>`/`<defelt>`/`<fun_param>` 改指 `<node>`，
  `<fun_param_mode>` 改指 `<ival>`）；`CoreYySType` 维持 1,352 B、`Node` 维持 216 B。
  最小线程栈探针：基线 SELECT 1967 → **1995 KiB**（+28 KiB / 146 桩转正）、
  30 层 ARRAY 2072 → **2093 KiB**（+21 KiB）、20 参数 + 16 语句 `BEGIN ATOMIC` 函数
  **1999 KiB**；70 套件全绿（含 1 GiB 运行期与默认 2 MiB libtest 栈）。

## 4.24 切片二十五：类型 / 枚举 / OpClass 族（PA8）

goldens：`tests/pg_type_enum_pa8_roundtrip.rs`（10 个用例 + 1 个 `#[ignore]`
栈探针：`CREATE TYPE` 五形态、`ALTER TYPE` enum/attribute 全族、
`CREATE/ALTER COLLATION`、TEXT SEARCH 全族六形态、ACCESS METHOD、
OpClass/OpFamily、身份列选项族、负例与上游同文案校验 span、多语句混合、
`CoreYySType`/`Node` 体积断言）。

- **`CREATE TYPE` 五形态**（`DefineStmt` 类型臂 ×2 + 三个专用节点，严格镜像
  上游 REL_16_16）：
  - `CREATE TYPE any_name definition`（属性形态）与 `CREATE TYPE any_name`
    （壳类型，`definition = NIL`）→ **`DefineStmt { kind = OBJECT_TYPE }`**
    （任务书核对结论：PG16 上游壳类型**不**走 `CreateTypeStmt`/
    `CreateShellType`——那是执行层 `DefineType` 的分派，语法产物就是
    `DefineStmt`）；
  - `CREATE TYPE any_name AS '(' OptTableFuncElementList ')'` →
    `CompositeTypeStmt { typevar, coldeflist }`：`typevar` 经
    `makeRangeVarFromAnyName` 镜像（1-3 段；>3 段上游同文案
    `improper qualified name (too many dotted names): …`；上游 `makeNode`
    零初始化 `inh = false`——与 `makeRangeVar` 的 `true` 不同，canonical
    unparse 对本入口不渲染 `ONLY`），`coldeflist` 复用
    `TableFuncElement` 形态的 `ColumnDef`；
  - `CREATE TYPE any_name AS ENUM_P '(' opt_enum_val_list ')'` →
    `CreateEnumStmt { typeName, vals }`（`opt_enum_val_list` ×2 +
    `enum_val_list` ×2，空列表形态上游允许）；
  - `CREATE TYPE any_name AS RANGE definition` →
    `CreateRangeStmt { typeName, params }`（复用既有 `def_list`/`def_elem`
    族）。
- **`ALTER TYPE` 全族**：
  - `AlterEnumStmt` ×4（`ADD VALUE [opt_if_not_exists] Sconst [BEFORE|
    AFTER Sconst]` / `RENAME VALUE Sconst TO Sconst`）+
    `opt_if_not_exists` ×2（该规则仅被 enum 使用）；
  - `AlterCompositeTypeStmt`（`ALTER TYPE any_name alter_type_cmds`）→
    **`AlterTableStmt { relation = makeRangeVarFromAnyName(…), objtype =
    OBJECT_TYPE }`** + `alter_type_cmds` ×2 + `alter_type_cmd` ×4
    （`ADD ATTRIBUTE` → `AT_AddColumn`、`DROP ATTRIBUTE [IF EXISTS]` →
    `AT_DropColumn`、`ALTER ATTRIBUTE [SET DATA] TYPE` →
    `AT_AlterColumnType`（`ColumnDef` 只填 typeName/collClause/
    raw_default/location，上游同口径；`SET DATA` 是 AST 无字段的噪音词，
    canonical 丢弃；COLLATE 形态由既有 `opt_collate_clause` 拒绝臂拦截））；
    canonical unparse 的 `ALTER TYPE` 子命令按 ATTRIBUTE 拼写渲染（无
    COLUMN 关键字）。
- **`CREATE COLLATION` ×4**（`DefineStmt` collation 臂 → `DefineStmt
  { kind = OBJECT_COLLATION }`，含 `IF NOT EXISTS` 两形态与
  `CREATE COLLATION any_name FROM any_name` 两形态——FROM 形态上游构造
  `definition = list_make1(makeDefElem("from", any_name, @from))`；注意
  `(from = …)` 括号形态的 `def_arg` 走 `func_type`（TypeName 载体），与
  FROM 形态的 List 载体**不同 AST**，不互相归一）+
  **`ALTER COLLATION … REFRESH VERSION`**（`AlterCollationStmt` 既有桩
  转正）。
- **TEXT SEARCH 全族**：
  - `CREATE TEXT SEARCH {PARSER|DICTIONARY|TEMPLATE|CONFIGURATION}
    any_name definition` 四臂 → `DefineStmt { kind = OBJECT_TSPARSER|
    TSDICTIONARY|TSTEMPLATE|TSCONFIGURATION }`（全部复用既有
    `definition`/`def_list`/`def_elem`）；
  - `AlterTSDictionaryStmt`（`ALTER TEXT SEARCH DICTIONARY any_name
    definition`）；
  - `AlterTSConfigurationStmt` ×6：`ADD MAPPING FOR name_list any_with
    any_name_list` / `ALTER MAPPING FOR … WITH …`（override=true）/
    `ALTER MAPPING REPLACE any_name any_with any_name`（`dicts =
    list_make2(old, new)`，tokentype = NIL）/ `ALTER MAPPING FOR … REPLACE
    … WITH …` / `DROP MAPPING FOR name_list` / `DROP MAPPING IF EXISTS
    FOR …`（missing_ok=true）。`any_name_list` 元素是 `Node::List`
    （any_name 的 String 列表），`name_list` 元素是裸 `Node::String`
    （两者在上游同构，渲染分别按 ", " 与 `.` 语义区分——token 表逗号列表、
    字典列表逗号分隔的 any_name）。
- **ACCESS METHOD**：`CreateAmStmt`（`CREATE ACCESS METHOD name TYPE_P
  am_type HANDLER handler_name`）+ `am_type` ×2（`INDEX`/`TABLE` →
  `AMTYPE_INDEX='i'`/`AMTYPE_TABLE='t'`；`%type <chr>` 改指既有 `<ival>`
  通道——上游 `<chr>` union 成员不镜像，D-42 口径）+ `handler_name` ×2
  （`name` / `name attrs` → `lcons(makeString, attrs)`；`name` 只接受裸
  标识符，限定名上游即语法错误）+ `DROP ACCESS METHOD`（`drop_type_name`
  ACCESS METHOD 臂 → `ObjectType::AccessMethod`；`DropStmt` 的
  `drop_type_name` 两门放行，objects 元素为裸 `Node::String`，上游同）。
- **OpClass/OpFamily 全族**：
  - `CreateOpClassStmt`（`CREATE OPERATOR CLASS any_name opt_default FOR
    TYPE_P Typename USING name opt_opfamily AS opclass_item_list`）+
    `opclass_item_list` ×2 + `opclass_item` ×5（裸 `OPERATOR Iconst
    any_operator …` 产 `ObjectWithArgs { objargs = NIL }`；带参
    `OPERATOR Iconst operator_with_argtypes …`；`FUNCTION Iconst
    function_with_argtypes`；`FUNCTION Iconst '(' type_list ')'
    function_with_argtypes`（`class_args`）；`STORAGE Typename`）+
    `opt_default` ×2 + `opt_opfamily` ×2 + `opclass_purpose` ×3
    （`FOR SEARCH` 与缺省**同 AST**——上游都置 NIL，canonical 统一省略）+
    `opt_recheck` ×2（上游 NOTICE `RECHECK is no longer required` 后照常
    接受、值不进 AST；本镜像无 warning 通道，接受且丢弃——与 D-40 的
    `GLOBAL TEMP` 弃用告警丢弃同口径）；
  - `CreateOpFamilyStmt`；`AlterOpFamilyStmt` ×2（ADD/DROP）+
    `opclass_drop_list` ×2 + `opclass_drop` ×2（只带号与类型表，
    `name = NULL`）；
  - `DropOpClassStmt`/`DropOpFamilyStmt` ×2 各（`objects = lcons(
    makeString(amname), any_name)`，canonical 还原 `DROP OPERATOR
    CLASS|FAMILY <name> USING <am>` 书写形态）。
- **身份列选项族**（`alter_table_cmd: ALTER opt_column ColId
  alter_identity_column_option_list` → `AT_SetIdentity`，`def` 为
  `DefElem` 列表）：`alter_identity_column_option_list` ×2 +
  `alter_identity_column_option` ×4（裸 `RESTART` / `RESTART [WITH]
  NumericOnly`（`opt_with` 噪音词，canonical 统一 `WITH`）/ `SET
  SeqOptElem`（上游拒绝 `as`/`restart`/`owned_by` 三个 defname，文案
  `sequence option "%s" not supported here` 锚 SeqOptElem）/ `SET
  GENERATED generated_when`）。
- **`stmt:` 门与保留拒绝**：13 臂放行/改节点门（`AlterCollationStmt`/
  `AlterEnumStmt`/`AlterCompositeTypeStmt`/`AlterTSConfigurationStmt`/
  `AlterTSDictionaryStmt`/`CreateAmStmt`/`CreateOpClassStmt`/
  `CreateOpFamilyStmt`/`AlterOpFamilyStmt`（由裸产生式改节点门）/
  `DropOpClassStmt`/`DropOpFamilyStmt` + `DropStmt` 的 `drop_type_name`
  两门扩 ACCESS METHOD）；`stmt: DefineStmt` 门改**纯节点门**（放行
  `Node::DefineStmt | CompositeTypeStmt | CreateEnumStmt |
  CreateRangeStmt`——DefineStmt 全部 16 产生式臂已转直译，该门在语法可达
  面内不再拒绝任何形态）；`ALTER TYPE any_name SET (…)`（`AlterTypeStmt`）
  维持既有 `ALTER TYPE form is not supported` 精确拒绝；`CREATE DOMAIN`
  / `ALTER DOMAIN` 维持精确拒绝（域族未在本片范围）。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助
  （含透传臂 `take_list`、`list1_str`/`list_push_str`、`list1_node`/
  `list_push`）；**未新增** `CoreYySType` 成员（`%type <chr> am_type` 与
  `%type <defelt> alter_identity_column_option` 改指既有 `<ival>`/`<node>`
  通道）；`CoreYySType` 维持 1,352 B、`Node` 维持 216 B。最小线程栈探针：
  基线 SELECT **2028 KiB**（+33 KiB / 79 桩转正 + 门臂改写；REPLACE 两
  臂的 `list_make2` 折叠下沉到 `alter_ts_configuration_replace` 辅助帧，
  避免 `yyparse` 帧留 Vec 暂存槽）、30 层 ARRAY 2048 KiB 可用、
  20 项 opclass 2048 KiB 可用；71 套件全绿（默认 2 MiB libtest 栈，
  余量 ~20 KiB）。

## 4.25 切片二十六：触发器 / 规则 / 事件触发器族（PA8）

goldens：`tests/pg_trigger_rule_pa8_roundtrip.rs`（9 个用例 + 1 个
`#[ignore]` 栈探针：`CREATE [OR REPLACE] [CONSTRAINT] TRIGGER` 全形态、
`ALTER/DROP TRIGGER`、`CREATE RULE` 五形态、EVENT TRIGGER 全族、
负例与上游同文案校验 span、多语句混合、`CoreYySType`/`Node` 体积断言）。
语料 `tests/corpus/pg_compat.txt` 扩至 1,227 条（1,206 checked + 21 gaps）。

- **`CREATE TRIGGER` 全族**（`CreateTrigStmt` ×2，严格镜像上游
  REL_16_16 `parsenodes.h` 全字段——`replace`/`isconstraint`/`trigname`/
  `relation`/`funcname`/`args`/`row`/`timing`/`events`/`columns`/
  `whenClause`/`transitionRels`/`deferrable`/`initdeferred`/`constrrel`）：
  - 普通形态 `CREATE [OR REPLACE] TRIGGER name TriggerActionTime
    TriggerEvents ON qualified_name TriggerReferencing TriggerForSpec
    TriggerWhen EXECUTE FUNCTION_or_PROCEDURE func_name '(' TriggerFuncArgs
    ')'`——`events`/`columns` 经上游 `list_make2(makeInteger(bits), cols)`
    协议透传（`TriggerEvents` OR 臂镜像位或合并 + 上游同文案
    `duplicate trigger events specified`（`parser_yyerror` 无位置））；
    触发器名上游只接受裸 `name`（`s.t2` 即语法错误）；
  - 约束形态 `CREATE [OR REPLACE] CONSTRAINT TRIGGER … AFTER … [FROM
    qualified_name] ConstraintAttributeSpec FOR EACH ROW …`——`timing`
    恒 AFTER、`row` 恒 true、`transitionRels` 恒 NIL；`processCASbits`
    镜像（DEFERRABLE 族放行；NOT VALID / NO INHERIT 上游传 `valid=NULL`/
    `no_inherit=NULL` 静默忽略，本镜像沿用 `process_cas_bits` 显式拒绝
    口径——`TRIGGER constraints cannot be marked {NOT VALID|NO INHERIT}`，
    D-42 占位符同形）；`OptConstrFromTable` EMPTY 在 `<range>` 通道以
    零值（relname 空）承载上游 NULL；
  - `TriggerActionTime` ×3（`TRIGGER_TYPE_{BEFORE|AFTER|INSTEAD}` 位标志，
    `<ival>` 通道）、`TriggerOneEvent` ×5（INSERT/DELETE/UPDATE/
    `UPDATE OF columnList`/TRUNCATE）、`TriggerWhen` ×2、
    `TriggerReferencing` ×2 / `TriggerTransitions` ×2 /
    `TriggerTransition`（`TriggerTransition` 节点：`name`/`isNew`/`isTable`；
    上游 ROW/TABLE 关键字都必须显式拼写）、`TransitionOldOrNew` ×2 /
    `TransitionRowOrTable` ×2 / `TransitionRelName`、`TriggerForSpec` ×2
    （缺省 STATEMENT——AST 与显式 `FOR [EACH] STATEMENT` 同形）/
    `TriggerForType` ×2、`TriggerFuncArgs` ×3 / `TriggerFuncArg` ×4
    （Iconst 的 `psprintf("%d")` 十进制串 / FCONST / Sconst / ColLabel
    同为 `Node::String`）。
- **`ALTER TRIGGER`**：
  - `ALTER TRIGGER name ON qualified_name RENAME TO name` →
    `RenameStmt { renameType = OBJECT_TRIGGER, relation, subname, newname }`
    （`stmt: RenameStmt` 门文案扩 `TRIGGER`；canonical 书写顺序为先触发器名
    再 `ON` 表）；
  - `ALTER TRIGGER name ON qualified_name opt_no DEPENDS ON EXTENSION name`
    → `AlterObjectDependsStmt { objectType = OBJECT_TRIGGER, relation,
    object = list_make1(makeString(name)), extname, remove }`（本片唯一
    翻译的 `AlterObjectDependsStmt` 形态；FUNCTION/PROCEDURE/ROUTINE/
    MATERIALIZED VIEW/INDEX 仍为桩经节点门拒绝，文案
    `ALTER ... DEPENDS ON is not supported`）+ `opt_no` ×2 转直译；
  - 上游 REL_16_16 **没有** `ALTER TRIGGER … ENABLE|DISABLE` 独立语句
    （`enable_trigger` 产生式仅被 `AlterEventTrigStmt` 引用；表级启停走
    `ALTER TABLE … ENABLE/DISABLE TRIGGER`，第二十一片已译）——该形态
    维持语法错误拒绝（任务书「按 gram.y 实际归属」核对结论）。
- **`DROP TRIGGER`**：`DROP object_type_name_on_any_name name ON any_name
  [IF EXISTS]` 两臂转直译（`object_type_name_on_any_name: TRIGGER` 臂 +
  `DropStmt.objects = list_make1(lappend(any_name, makeString(name)))`，
  表名段在前、触发器名最后一位；canonical 还原 `DROP TRIGGER <name> ON
  <tbl>` 书写形态）；POLICY/RULE 两臂维持精确拒绝（文案
  `only DROP TRIGGER is supported for table-attached object types`）。
- **`CREATE/DROP RULE`**：`RuleStmt`（mirror 全字段 `replace`/`relation`/
  `rulename`/`event`/`instead`/`whereClause`/`actions`）+ `RuleActionList`
  ×3 / `RuleActionMulti` ×2（空语句按上游丢弃）/ `RuleActionStmtOrEmpty`
  ×2 / `opt_instead` ×3（`ALSO` 与缺省同 AST——canonical 取短形 `DO`；
  单语句与括号单语句同 AST——canonical 取裸形态）/ `event` ×4
  （`CMD_{SELECT|UPDATE|DELETE|INSERT}` 判别值经 `<ival>` 通道映射到
  既有 `ast::CmdType`——与 `MergeWhenClause.commandType` 共用枚举）；
  动作复用既有 stmt 面（SelectStmt/InsertStmt/UpdateStmt/DeleteStmt/
  NotifyStmt）；`stmt: RuleStmt` 门改节点门。
- **EVENT TRIGGER 全族**：
  - `CreateEventTrigStmt` ×2（无 WHEN / `WHEN event_trigger_when_list`）+
    `event_trigger_when_list` ×2 + `event_trigger_when_item`
    （`makeDefElem(ColId, Node::List(Sconst 列表), @1)`）+
    `event_trigger_value_list` ×2；参数表恒空 `()`（上游同），
    `EXECUTE FUNCTION|PROCEDURE` 同 AST——canonical 统一 FUNCTION；
  - `AlterEventTrigStmt` + `enable_trigger` ×4（`TRIGGER_FIRES_ON_ORIGIN`
    'O' / `TRIGGER_FIRES_ON_REPLICA` 'R' / `TRIGGER_FIRES_ALWAYS` 'A' /
    `TRIGGER_DISABLED` 'D' 字符码经 `<ival>` 通道——上游 `<chr>` union
    成员不镜像，D-42 口径）；`stmt: AlterEventTrigStmt` 门改节点门；
  - `DROP EVENT TRIGGER [IF EXISTS] name[, …] [CASCADE]`：
    `drop_type_name` EVENT TRIGGER 臂（`ObjectType::EventTrigger`）+
    `DropStmt` 的 `drop_type_name` 两门扩容（文案改
    `only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER is supported for
    name-list object types`；objects 元素为裸 `Node::String`，上游同）。
- **canonical unparse**（按语法顺序全还原）：`CREATE … TRIGGER` 的
  多事件按固定顺序 INSERT/DELETE/UPDATE/TRUNCATE 还原（顺序信息上游
  AST 即不保留——`events1 | events2` 位或）；`FOR EACH STATEMENT` /
  `NOT DEFERRABLE` / `INITIALLY IMMEDIATE` / `ALSO` 与缺省同 AST →
  canonical 省略（短形）；`DEFERRABLE INITIALLY IMMEDIATE` 与
  `DEFERRABLE` 同 AST → 统一 `DEFERRABLE`；触发函数实参数字串取裸数字、
  其余按标识符/引号形态还原。
- **`stmt:` 门与保留拒绝**：6 臂改节点门（`AlterEventTrigStmt`/
  `CreateTrigStmt`/`CreateEventTrigStmt`/`RuleStmt`/`RenameStmt`
  （文案扩 TRIGGER）/`AlterObjectDependsStmt`）+ `DropStmt` 三对门
  （`drop_type_name` 两门扩 EVENT TRIGGER + on_any_name 两门转直译）；
  `CREATE ASSERTION`、`ALTER EVENT TRIGGER RENAME`（`RenameStmt` 门）、
  `DROP POLICY|RULE … ON …`、`ALTER FUNCTION|… DEPENDS ON` 维持精确拒绝。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助
  （透传臂新增 `take_str`/`take_bool`/`take_range`；构造臂
  `create_trigger`/`create_constraint_trigger`/`trigger_one_event`/
  `trigger_events_or`/`trigger_transition`/`rule_stmt`/
  `rule_action_multi_push`/`rule_action_multi_first`/`create_event_trigger`/
  `event_trigger_when_item`/`alter_event_trigger`/`alter_trigger_depends`/
  `trigger_rename`/`drop_trigger`/`trigger_func_arg_int`）；**未新增**
  `CoreYySType` 成员（`%type <defelt> event_trigger_when_item` → `<node>`、
  `%type <chr> enable_trigger` → `<ival>`，D-42 口径）；`CoreYySType`
  维持 1,352 B、`Node` 维持 216 B（新增 6 个变体全 Box）。最小线程栈
  探针：基线 SELECT **2042 KiB**（2028 → +14 KiB / 70 桩转正 + 门臂改写）、
  本片新构探针：20 实参触发器 2041 KiB、12 语句 RULE 2041 KiB；
  71 套件全绿（D-44 门禁口径 `RUST_MIN_STACK=8388608`）。

## 4.26 切片二十七：角色 / 权限 / 安全族（PA8）

goldens：`tests/pg_role_grant_pa8_roundtrip.rs`（10 个用例 + 1 个
`#[ignore]` 栈探针：`CREATE ROLE/USER/GROUP` 全选项、`ALTER ROLE|USER`
选项与 SET 形态、RENAME、`GRANT/REVOKE` 对象/角色两族、
`ALTER DEFAULT PRIVILEGES`、POLICY 全形、SECURITY LABEL 白名单形态、
负例与上游同文案校验 span、多语句混合、`CoreYySType`/`Node` 体积断言）。
语料 `tests/corpus/pg_compat.txt` 扩至 1,335 条（1,300 checked + 35 gaps）。

- **`CREATE ROLE/USER/GROUP`**（`CreateRoleStmt` ×3，严格镜像上游
  REL_16_16 `parsenodes.h` 全字段——`stmt_type`（`ROLESTMT_ROLE/USER/
  GROUP`）/`role`/`options`）：`RoleId` 臂（`RoleSpec` → 角色名，保留值
  同上游文案拒绝：`role name "public" is reserved` /
  `role name "none" is reserved` / `%s cannot be used as a role name here`）；
  options = `OptRoleList` 的 `DefElem` 列表（`makeDefElem` 键名照录：
  `"superuser"`/`"createrole"`/`"isreplication"`/`"createdb"`/`"canlogin"`/
  `"bypassrls"`/`"inherit"`/`"connectionlimit"`/`"validUntil"`/`"password"`/
  `"rolemembers"`/`"addroleto"`/`"adminmembers"`/`"sysid"`；布尔/整数/
  字符串实参经 `makeBoolean`/`makeInteger`/`makeString`（location = -1，
  上游同））；`AlterOptRoleElem: IDENT` 的 13 路分发镜像（12 个布尔选项
  + `NOINHERIT` 特例 + `unrecognized role option "%s"` 上游同文案拒绝）；
  `UNENCRYPTED PASSWORD` 上游同文案拒绝（`UNENCRYPTED PASSWORD is no
  longer supported`）；`PASSWORD NULL` 的 `arg = NULL` 以 `Node::Empty`
  承载。
- **`ALTER ROLE/USER`**：选项形态（`AlterRoleStmt{role, action = +1,
  options}` ×2）+ `ALTER ROLE|USER RoleSpec|ALL opt_in_database
  SetResetClause` ×4（`AlterRoleSetStmt{role, database, setstmt}`；
  `ALTER ROLE ALL` 的 role = NULL → `None`；`SetResetClause` ×2 复用
  第二十片的 `VariableSetStmt` 通道——上游 `VariableResetStmt` 产出同一
  节点）；`opt_in_database` 以 `<str>` 空串承载 NULL（`name` 为 ColId，
  空串不可达）。
- **`ALTER ROLE|USER|GROUP … RENAME TO`**：`RenameStmt{OBJECT_ROLE}`
  三形态同 AST（`subname`/`newname`）——canonical 取 `ALTER ROLE` 短形；
  `stmt: RenameStmt` 门文案扩 `ROLE`（`ALTER EVENT TRIGGER RENAME` 仍经
  此门精确拒绝）。
- **`GRANT/REVOKE`**（`GrantStmt{is_grant, targtype, objtype, objects,
  privileges, grantees, grant_option, grantor, behavior}`，`RevokeStmt`
  ×2 与 `DefACLAction` 的 GRANT 产物同节点）：
  - `privileges` ×5：`privilege_list` / `ALL` / `ALL PRIVILEGES`（= NIL，
    canonical 渲染 `ALL`）/ `ALL (cols)` / `ALL PRIVILEGES (cols)`
    （`AccessPriv{priv_name = NULL, cols}`）；`privilege` ×5
    （SELECT/REFERENCES/CREATE 关键字臂经 `<keyword>` 通道取规范小写 +
    ColId 臂 + `ALTER SYSTEM` 特名 `"alter system"`）；
  - `privilege_target` ×21（`PrivTarget{targtype, objtype, objs}` 语法
    内部承载，`GrantStmt` 构造时展开）：`qualified_name_list`（裸形态 =
    OBJECT_TABLE，与 `TABLE` 关键字同 objtype——canonical 取裸形态）/
    SEQUENCE / FOREIGN DATA WRAPPER / FOREIGN SERVER / FUNCTION /
    PROCEDURE / ROUTINE（函数族 = `ObjectWithArgs`）/ DATABASE / DOMAIN /
    LANGUAGE / LARGE OBJECT（`NumericOnly_list` ×2 转译——整数与
    FCONST 同 `AConst`，FCONST 保留原文拼写）/ PARAMETER
    （`parameter_name_list`/`parameter_name` ×4——`a.b` 点分拼接
    `psprintf` 镜像）/ SCHEMA / TABLESPACE / TYPE（DOMAIN/TYPE 走
    `any_name_list`）+ `ALL {TABLES|SEQUENCES|FUNCTIONS|PROCEDURES|
    ROUTINES} IN SCHEMA` ×5（`targtype = ACL_TARGET_ALL_IN_SCHEMA`）；
  - `grantee_list`/`grantee` ×4（`GROUP RoleSpec` 同 `RoleSpec`——
    canonical 去掉 GROUP）；`opt_grant_grant_option` ×2；`opt_granted_by`
    ×2（`RoleSpec` / NULL → `Node::Empty`）；REVOKE 的
    `opt_drop_behavior`（CASCADE 渲染，RESTRICT 缺省省略）。
- **`GRANT/REVOKE role`**（`GrantRoleStmt` ×4）：上游 `granted_roles`
  承载的是 `privilege_list` 产物（元素 `AccessPriv`，角色名在
  `priv_name`），`grantee_roles` 才是 `RoleSpec` 列表——镜像照录；
  `grant_role_opt_list`/`grant_role_opt`/`grant_role_opt_value` ×6
  （`WITH admin OPTION, inherit TRUE, set FALSE` → `DefElem` 值布尔化，
  `OPTION|TRUE` 同 AST——canonical 取 `<name> OPTION`、false 取
  `<name> FALSE`）；`REVOKE <ColId> OPTION FOR` →
  `opt = [DefElem(colid, false)]`。
- **`ALTER DEFAULT PRIVILEGES`**：`DefACLOptionList`/`DefACLOption` ×5
  （`IN SCHEMA` / `FOR ROLE` / `FOR USER` 同 AST——canonical 取
  `FOR ROLE`）+ `DefACLAction` ×3 → `GrantStmt{targtype =
  ACL_TARGET_DEFAULTS, objects = NIL}`（`defacl_privilege_target` ×6 经
  `<objtype>` 通道；上游 ROUTINES 与 FUNCTIONS 同映射 OBJECT_FUNCTION——
  canonical 取 `ON FUNCTIONS`）。
- **POLICY / RLS**：`CreatePolicyStmt`/`AlterPolicyStmt` 全字段镜像
  （`policy_name`/`table`/`cmd_name`/`permissive`/`roles`/`qual`/
  `with_check`）+ `RowSecurityDefaultPermissive` ×2（`AS IDENT` 二选一 +
  `unrecognized row security option "%s"` 上游同文案拒绝——errhint
  不落，与保留拒绝口径一致）/`RowSecurityDefaultForCmd` ×2/
  `row_security_cmd` ×5（"all"/"select"/"insert"/"update"/"delete"）/
  `RowSecurityDefaultToRole` ×2（EMPTY → `list_make1(makeRoleSpec(
  ROLESPEC_PUBLIC, -1))` 哨兵——显式 `TO public` 位置不同，AST 可区分）/
  `RowSecurityOptionalToRole` ×2/`RowSecurityOptionalExpr` ×2/
  `RowSecurityOptionalWithCheck` ×2；`AS PERMISSIVE` 与缺省、`FOR ALL`
  与缺省同 AST → canonical 省略（短形）。
- **`DROP POLICY`**：`object_type_name_on_any_name` POLICY 臂转正
  （`ObjectType::Policy`）+ `DropStmt` on_any_name 两门由
  `obj_type != Trigger` 改 `matches!(Trigger | Policy)` 条件放行（文案
  扩 `only DROP TRIGGER/POLICY is supported for table-attached object
  types`；objects = `lappend(any_name, makeString(name))`——表名段在前、
  策略名最后一位，canonical 还原 `DROP POLICY <name> ON <tbl>`；
  RULE 臂维持精确拒绝）。
- **SECURITY LABEL**：`SecLabelStmt` ×10（`provider`/`objtype`/`object`/
  `label` 全字段镜像）：对象类型白名单 = 已有 ObjectType 承载的形态
  （TABLE/SEQUENCE/VIEW/MATERIALIZED VIEW/INDEX/COLLATION/TEXT SEARCH ×4
  （`object_type_any_name` 剩余 6 臂补译）/COLUMN/ACCESS METHOD/EVENT
  TRIGGER/SCHEMA/DATABASE/ROLE/TABLESPACE/LANGUAGE/FOREIGN DATA WRAPPER/
  SERVER（`drop_type_name` FDW/LANGUAGE/SERVER 三臂补译）/TYPE/DOMAIN/
  AGGREGATE/FUNCTION/PROCEDURE/ROUTINE/LARGE OBJECT）；FOREIGN TABLE/
  CONVERSION/STATISTICS（`object_type_any_name`）与 EXTENSION/PUBLICATION/
  SUBSCRIPTION（`object_type_name`）六臂同步产出 ObjectType 枚举值
  （AST 镜像无条件；DROP/COMMENT 各门行为不变）但不在 SecLabel 白名单，
  经 `sec_label` 辅助的 `Option<Node>` → 动作侧
  `SECURITY LABEL is not supported for this object type` 精确拒绝
  （span = 对象类型关键字）；`opt_provider`/`security_label` 改指
  `<node>` 通道（`Node::String` 承载、`Node::Empty` 承载上游 NULL——
  `<str>` 通道无法区分空串与 NULL；`IS NULL` → label = None）。
- **`stmt:` 门与保留拒绝**：13 臂改节点门（`CreateRoleStmt`/
  `CreateUserStmt`/`CreateGroupStmt`（同产出 `CreateRoleStmt`）/
  `AlterRoleStmt`/`AlterRoleSetStmt`/`GrantStmt`/`RevokeStmt`（同产出
  `GrantStmt`）/`GrantRoleStmt`/`RevokeRoleStmt`（同产出
  `GrantRoleStmt`）/`AlterDefaultPrivilegesStmt`/`CreatePolicyStmt`/
  `AlterPolicyStmt`/`SecLabelStmt`）+ `RenameStmt` 门文案扩 ROLE +
  `DropStmt` on_any_name 两门扩 POLICY；`DROP ROLE/USER/GROUP`
  （`DropRoleStmt`）、`ALTER GROUP`（`AlterGroupStmt` ADD/DROP USER——
  上游 `ALTER GROUP … RENAME TO` 已随 `RenameStmt` 转正）、
  `COMMENT ON`、`ALTER ROLE … OWNER TO`（上游语法不存在该形态）维持
  精确拒绝。
- **canonical unparse**（按语法顺序全还原）：选项按 `OptRoleList`
  书写顺序还原；`ALTER USER` 与 `ALTER ROLE` 同 AST → 取 `ALTER ROLE`；
  `rolemembers` 按语句族取本族拼写（CREATE 族 `ROLE`、ALTER 族 `USER`）；
  `IN GROUP` → `IN ROLE`；`ALL PRIVILEGES` → `ALL`；权限名取关键字形态
  （大小写不敏感，重解析仍得规范小写）；`GROUP` grantee 与 `TABLE` 目标
  关键字等冗余拼写取短形；缺省 PERMISSIVE/`FOR ALL`/缺省
  `[RoleSpec{PUBLIC, -1}]` 省略；defacl `ROUTINES` → `FUNCTIONS`；
  `PARAMETER` 目标的点分名按各段裸写还原（重解析经 `'.' ColId` 臂得
  同一拼接串）；`REVOKE` 的 RESTRICT 缺省省略。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助
  （31 个新函数：`role_id`/`role_list1`/`role_list_push`/
  `def_elem_bool`/`def_elem_str`/`def_elem_int`/`def_elem_list`/
  `def_elem_null`/`role_option_ident`/`create_role`/`alter_role`/
  `alter_role_set`/`role_rename`/`privilege`/`privilege_alter_system`/
  `privilege_all_cols`/`priv_target`/`grant_stmt`/`grantee_list1`/
  `grantee_list_push`/`grant_role_stmt`/`grant_role_opt`/
  `alter_default_privileges`/`create_policy`/`alter_policy`/
  `row_security_permissive`/`sec_label`/`drop_on_any_name`/
  `parameter_name_qual`/`str_node`/`objtype_at`，`drop_trigger` 泛化为
  `drop_on_any_name`）；**未新增** `CoreYySType` 成员（`%type <rolespec>
  grantee`/`<rolespec> opt_granted_by`/`<accesspriv> privilege`/
  `<privtarget> privilege_target`/`<defelt> CreateOptRoleElem
  AlterOptRoleElem grant_role_opt DefACLOption` → `<node>`、
  `%type <ival> defacl_privilege_target` → `<objtype>`、
  `%type <str> opt_provider security_label` → `<node>`，D-42 口径）；
  `CoreYySType` 维持 1,352 B、`Node` 维持 216 B（新增 11 变体全 Box）。
  最小线程栈探针：基线 SELECT **2100 KiB**（2042 → +58 KiB / 163 桩转正
  + 16 门臂改写）、本片新构探针：grant（20 表 × 5 权限 × 12 角色）
  2092 KiB、policy（12 角色 + USING/WITH CHECK）2092 KiB；73 套件全绿
  （D-44 门禁口径 `RUST_MIN_STACK=8388608`）。

## 4.27 切片二十八：数据库 / 表空间 / 统计 / 维护族（PA8）

goldens：`tests/pg_database_maint_pa8_roundtrip.rs`（11 个用例 + 1 个
`#[ignore]` 栈探针：`CREATE DATABASE` 全选项族、`ALTER DATABASE`
选项/SET|RESET/SET TABLESPACE/REFRESH COLLATION 形态、`DROP DATABASE`
FORCE 形态、TABLESPACE 三族、STATISTICS 三族、CLUSTER 四形态、
`REINDEX` 全目标形态、CHECKPOINT/LOAD/ALTER SYSTEM、负例 span 与
上游/既有门文案校验、多语句混合、`CoreYySType`/`Node` 体积断言）。
语料 `tests/corpus/pg_compat.txt` 扩至 1,396 条（1,352 checked + 44 gaps）。

- **`CREATE DATABASE`**（`CreatedbStmt{dbname, options}`）：`opt_with`/
  `opt_equal`（`=`）无 AST 痕迹 → canonical 省略；`createdb_opt_list`/
  `createdb_opt_items`（书写顺序 `DefElem` 列表）+ `createdb_opt_item`
  ×3（`NumericOnly` 值 = `Node::AConst` 直传 / `opt_boolean_or_string`
  值 = 裸 `Node::String`（上游 `makeString`，非 `makeStringConst`）/
  `DEFAULT` 值 = `Node::Empty`（上游 NULL））；`createdb_opt_name` ×7
  （`IDENT` 裸名 + `CONNECTION LIMIT` 两词关键字 → `pstrdup
  ("connection_limit")` 照录 + `ENCODING/LOCATION/OWNER/TABLESPACE/
  TEMPLATE` 关键字臂 → kwlist 规范小写拼写照录）。
- **`ALTER DATABASE`**（`AlterDatabaseStmt` ×3 + 独立节点
  `AlterDatabaseRefreshCollStmt`）：`[WITH] createdb_opt_list` 两臂与
  `SET TABLESPACE name` 臂（options = `list_make1(makeDefElem
  ("tablespace", makeString($6), @6))`——两者同 AST，canonical 取
  `SET TABLESPACE` 形态）；`REFRESH COLLATION VERSION` 臂产出独立节点
  （上游同，门放行两变体）。
- **`ALTER DATABASE name SetResetClause`**（`AlterDatabaseSetStmt{dbname,
  setstmt}`）：复用第二十片 `SetResetClause`/`generic_set` 的
  `VariableSetStmt` 通道。
- **`DROP DATABASE`**（`DropdbStmt` ×4）：`missing_ok` + `options`（
  `drop_option_list`/`drop_option`——`FORCE` = `makeDefElem("force",
  NULL, @1)`；无选项形态 options = NIL）。
- **`TABLESPACE` 三族**：`CreateTableSpaceStmt{tablespacename, owner,
  location, options}`（`OptTableSpaceOwner` → `RoleSpec`/NULL；LOCATION
  服务端路径 AST 镜像原样——PA8 讨论项；`opt_reloptions` 维持既有
  `WITH storage parameters are not supported` 拒绝——与 `CREATE TABLE`
  共享规则，故解析期 options 恒 NIL）；`AlterTableSpaceOptionsStmt`
  ×2（`SET|RESET reloptions`——`reloptions`/`reloption_elem` 第二十一
  片已直译，本片经 `AlterTblSpcStmt` 转正）；`DropTableSpaceStmt` ×2。
- **`STATISTICS` 三族**：`CreateStatsStmt{defnames, stat_types, exprs,
  relations, stxcomment = NULL, if_not_exists}` ×2（`opt_qualified_name`/
  `opt_name_list` 既有直译复用）；`stats_params`/`stats_param` ×3 →
  新节点 `StatsElem{name, expr}`（列名臂 / `func_expr_windowless` 臂 /
  `'(' a_expr ')'` 臂——canonical 列名裸写、纯函数应用裸形（
  `func_expr_windowless` 形态判定）、其余表达式带括号）；`AlterStatsStmt`
  ×2（`stxstattarget` 取 `SignedIconst`）；`DROP [IF EXISTS] STATISTICS`
  ——`object_type_any_name` STATISTICS 臂转正产出
  `ObjectType::StatisticExt`（`DropStmt` 两门白名单扩
  TABLE/VIEW/INDEX/SEQUENCE/STATISTICS，文案扩 `…/STATISTICS`；
  SECURITY LABEL 白名单不含本对象——`sec_label` 门精确拒绝不变）。
- **维护族**：`CLUSTER` ×4（`ClusterStmt{relation, indexname, params}`；
  `opt_verbose` 短形与 `'(' VERBOSE ')'` 括号形同 AST——有关系时
  canonical 统一括号形（`utility_option_sql` 承载，与 VACUUM/EXPLAIN
  一致）、全库形态（arm 3 `CLUSTER opt_verbose`，无括号选项形态）取
  `VERBOSE` 关键字短形；pre-8.3 `CLUSTER index ON table` 与 `USING`
  形态同节点 → canonical 取 `table USING index`；`cluster_index_
  specification` 空形态以 `<str>` 空串承载 NULL）；`REINDEX` ×3
  （`ReindexStmt{kind, relation, name, params}` + `reindex_target_
  relation`/`reindex_target_all` → `ReindexObjectType` 判别值经
  `<ival>` 通道（D-42）+ `reindex_target_relation`/`reindex_target_all`
  ×2/`opt_reindex_option_list` ×2；SCHEMA 臂 kind 为语法常量不经
  `<ival>` 槽（`reindex_schema` 辅助）；`CONCURRENTLY` =
  `lappend(params, makeDefElem("concurrently", NULL, @4))`——canonical
  按语法位置（目标关键字后、对象名前）还原尾缀关键字）；`CHECKPOINT`
  （`CheckPointStmt` 叶节点）；`LOAD file_name`（`LoadStmt{filename}`，
  canonical 单引号）；`ALTER SYSTEM SET|RESET`（`AlterSystemStmt{setstmt}`
  ——`generic_set`/`generic_reset` 第二十片已直译产出 `VariableSetStmt`，
  经本节点转正）。
- **`stmt:` 门**：14 臂改节点门（`AlterDatabaseStmt`（+REFRESH COLLATION
  变体）/`AlterDatabaseSetStmt`/`AlterSystemStmt`/`AlterTblSpcStmt`/
  `AlterStatsStmt`/`CheckPointStmt`/`ClusterStmt`/`CreateStatsStmt`/
  `CreateTableSpaceStmt`/`CreatedbStmt`/`DropTableSpaceStmt`/`DropdbStmt`/
  `LoadStmt`/`ReindexStmt`）；`DropStmt` `object_type_any_name` 两门
  文案扩 STATISTICS。既有保留拒绝不变（`COMMENT ON`/`DROP ROLE`/
  `ALTER GROUP`/`CREATE FOREIGN TABLE` 等）。
- **canonical unparse**（按语法顺序全还原）：`WITH`/`=` 噪音省略；
  createdb 选项名按关键字臂还原（`CONNECTION LIMIT` 拼回两词）+ 其余
  `IDENT` 形态（`ident` 加引号保护）；选项值：数值 `expr_sql`、字符串
  单引号字面量（裸词/双引号经词法器 downcase 丢大小写——encoding/locale
  大小写敏感）、`Node::Empty` → `DEFAULT`；`ALTER DATABASE … SET
  TABLESPACE` 专用形态还原；CLUSTER 全库形态 `VERBOSE` 短形；REINDEX
  `CONCURRENTLY` 按语法位置还原；`REINDEX SYSTEM`（name = NULL）只渲染
  关键字。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽辅助
  （15 个新函数：`createdb_opt_str`/`createdb_opt_numeric`/
  `createdb_opt_default`/`createdb`/`alter_database`/
  `alter_database_set_tablespace`/`alter_database_refresh_coll`/
  `alter_database_set`/`drop_db`/`drop_option_force`/`create_tablespace`/
  `alter_tablespace_options`/`drop_tablespace`/`create_stats`/
  `stats_param_name`/`stats_param_expr`/`alter_stats`/`cluster`/
  `cluster_verbose_params`/`reindex`/`reindex_schema`/`reindex_params`/
  `check_point`/`load`/`alter_system`）；**未新增** `CoreYySType` 成员
  （`%type <defelt> createdb_opt_item drop_option` / `%type <selem>
  stats_param` / `%type <rolespec> OptTableSpaceOwner` → `<node>`，
  D-42 口径）；`CoreYySType` 维持 1,352 B、`Node` 维持 216 B
  （新增 17 变体全 Box，`CheckPointStmt` 为叶节点单元变体）。
  最小线程栈探针（16 KiB 步进）：基线 SELECT **2144 KiB**、本片新构
  探针：createdb（18 选项全展开）与 stats（20 参数 × 10 关系）
  **2135–2144 KiB**（与基线同档，帧增长在步进粒度内不可分辨）；
  D-44 门禁口径 `RUST_MIN_STACK=8388608` 全套件绿。

## 4.28 切片二十九：服务端管理面（FDW / SERVER / USER MAPPING / SUBSCRIPTION / PUBLICATION / ALTER EXTENSION / OWNED 族，AST 镜像 PA8）

goldens：`tests/pg_serverside_pa8_roundtrip.rs`（17 个用例 + 1 个
`#[ignore]` 栈探针：FDW/SERVER/USER MAPPING/IMPORT FOREIGN SCHEMA/
PUBLICATION/SUBSCRIPTION/ALTER EXTENSION/OWNED 全族正例、canonical 化
断言、负例 span 与上游/既有门文案校验、多语句混合、`CoreYySType`/
`Node` 体积断言）。语料 `tests/corpus/pg_compat.txt` 扩至 1,485 条
（1,436 checked + 49 gaps）。

- **generic option 选项族**（FDW/SERVER/USER MAPPING/IMPORT 共用）：`
  generic_option_elem`（`makeDefElem(name, arg, @1)`）/
  `generic_option_name`（ColLabel 直传）/`generic_option_arg`（`Sconst`
  → 裸 `Node::String`——上游 `makeString`）/`generic_option_list` ×2/
  `alter_generic_options`/`alter_generic_option_list` ×2/
  `alter_generic_option_elem` ×4（直传 / `SET`→`DEFELEM_SET` /
  `ADD`→`DEFELEM_ADD` / `DROP name`→`makeDefElemExtended(NULL, name,
  NULL, DEFELEM_DROP, @2)`）；`create_generic_options` 的 OPTIONS 臂由
  既有 `OPTIONS is not supported` 拒绝转直译（其全部使用方本片转正——
  `CreateForeignTableStmt` 仍整句门拒绝，不受影响）。
- **FDW 族**：`CreateFdwStmt{fdwname, func_options, options}`
  （`fdw_option` ×4：`HANDLER|VALIDATOR handler_name` →
  `makeDefElem("handler"|"validator", Node::List(handler_name), @1)`、
  `NO HANDLER|VALIDATOR` → arg = NULL；`fdw_options` ×2/`opt_fdw_options`
  ×2）；`AlterFdwStmt` ×2（`opt_fdw_options + alter_generic_options` /
  `fdw_options` 独写形态 options = NIL——两形态 options 空列表同 AST，
  canonical 同渲染）。
- **SERVER 族**：`CreateForeignServerStmt{servername, servertype,
  version, fdwname, options, if_not_exists}` ×2；`opt_type`/
  `foreign_server_version`/`opt_foreign_server_version` ×5——`<str>` 空串
  占位承载上游 NULL（与 `cluster_index_specification` 同一口径），
  `TYPE 't'`/`VERSION 'v'` 直传、`VERSION NULL` 与缺省同 `None`；
  `AlterForeignServerStmt` ×3（VERSION+OPTIONS / VERSION / OPTIONS——
  `has_version` 布尔承载 VERSION 子句书写痕迹，`VERSION NULL` 显式
  渲染 `VERSION NULL`）；`DROP SERVER name[, …]`（`drop_type_name`
  SERVER 臂 + `DropStmt` 两门扩容，objects = name_list 裸 String）。
- **USER MAPPING 族**：`CreateUserMappingStmt{user, servername, options,
  if_not_exists}` ×2 / `AlterUserMappingStmt` / `DropUserMappingStmt`
  ×2（无 drop behavior——上游同，SQL 标准无此选项）；`auth_ident`
  片 27 已直译（`RoleSpec` 直传 / `USER` → `makeRoleSpec
  (ROLESPEC_CURRENT_USER, @1)`）——canonical `FOR USER` 与
  `CURRENT_USER` 同 AST，取 `current_user`。
- **IMPORT FOREIGN SCHEMA**：`ImportForeignSchemaStmt{server_name,
  remote_schema, local_schema, list_type, table_list, options}` +
  `import_qualification`（gram.y 私有容器 `ImportQual` 镜像为 Node
  变体——`%type <importqual>` 改走 `<node>` 通道，D-42 口径）+
  `import_qualification_type` ×2（`FDW_IMPORT_SCHEMA_*` 判别值 0/1/2
  经 `<ival>` 通道）。
- **SUBSCRIPTION 族**：`CreateSubscriptionStmt{subname, conninfo,
  publication, options}`（`opt_definition` 复用通道承载
  `WITH (opts)`）；`AlterSubscriptionStmt` ×9（`AlterSubscriptionType`
  八判别值镜像上游枚举序——`SET definition`→Options、
  `CONNECTION`、`REFRESH PUBLICATION [WITH]`→Refresh、
  `ADD|DROP|SET PUBLICATION name_list [WITH]` ×3、
  `ENABLE|DISABLE`→同 `Enabled` 节点（options =
  `[DefElem("enabled", makeBoolean(v), @1)]`，上游同）、
  `SKIP definition`）；`DropSubscriptionStmt` ×2（`opt_drop_behavior`
  既有通道）。
- **PUBLICATION 族**：`CreatePublicationStmt{pubname, options,
  pubobjects, for_all_tables}` ×3；`PublicationObjSpec` ×7（TABLE
  relation_expr + 列清单 + `OptWhereClause` / `TABLES IN SCHEMA ColId` /
  `TABLES IN SCHEMA CURRENT_SCHEMA` / ColId 续接（有列清单/条件或带
  indirection 时建 `PublicationTable`——`makeRangeVar` 与
  `makeRangeVarFromQualifiedName`（check_qualified_name + 长度分派）
  镜像）/ extended_relation_expr 续接 / CURRENT_SCHEMA 续接）+
  `pub_obj_list` ×2；**`preprocess_pubobj_list` 全语义镜像**（上游
  gram.y 静态函数：续接对象按前驱类型改写、TABLE 裸名转
  `PublicationTable`（inh = true）、schema 形态按 name/pubtable 有无
  精化；错误文案照录上游 errmsg——`invalid publication object list` /
  `invalid table name` / `WHERE clause not allowed for schema` /
  `column specification not allowed for schema` / `invalid schema
  name`）；`AlterPublicationStmt` ×4（`SET definition`→action = None
  （上游 0）/ `ADD|SET|DROP pub_obj_list`→AP_* 三判别值）+ `DROP
  PUBLICATION` 门放行。
- **ALTER EXTENSION 族**：`AlterExtensionStmt{extname, options}` +
  `alter_extension_opt_list` ×2 + `alter_extension_opt_item`（`TO
  NonReservedWord_or_Sconst` → `DefElem("new_version", String, @1)`——
  值为裸 `Node::String`，canonical 单引号还原经 Sconst 保形）；
  `AlterExtensionContentsStmt` ×13（`add_drop` ×2 的 char +1/-1 经
  `<ival>` 通道；object 形状上游同形：`object_type_name name` 裸名 /
  `object_type_any_name any_name` / AGGREGATE|FUNCTION|OPERATOR|
  PROCEDURE|ROUTINE（既有 `ObjectWithArgs` 通道）/ CAST（`list_make2`
  Typename 对）/ DOMAIN|TYPE（`TypeName`）/ TRANSFORM（[TypeName,
  String]）/ OPERATOR CLASS|FAMILY（`lcons(amname, any_name)`）——
  臂内全部走帧槽辅助（7 个槽位函数，字段级 take，不留 `core_YYSType`
  暂存槽）；冷对象 FOREIGN TABLE/CONVERSION 桩臂（objtype = Unknown）
  经 helper 精确拒绝 `ALTER EXTENSION ADD/DROP object type is not
  supported`）；`CREATE EXTENSION`/`DROP EXTENSION` 维持既有门拒绝
  （不在本片范围）。
- **OWNED 族**：`DropOwnedStmt{roles, behavior}`（`role_list` 片 27
  既有通道）/ `ReassignOwnedStmt{roles, newrole}`。
- **`opt_definition` 复用通道**：WITH 臂由 `WITH storage parameters
  are not supported` 拒绝转直译（`definition` 的 `DefElem` 列表直传
  ——PUBLICATION/SUBSCRIPTION 的 `WITH (opts)`）；约束侧五臂
  （列级 UNIQUE/PRIMARY KEY + 表级 UNIQUE/PRIMARY KEY/EXCLUDE）以上游
  同文案**原位守门**（臂内空列表检查 → yyerror+YYERROR，位置指向
  WITH 子句）——既有 `WITH storage parameters are not supported` 拒绝
  面不变（含 span 语义：表级三臂 span = WITH 子句全宽）。
- **`stmt:` 门**：17 臂改节点门（`CreateFdwStmt`/`AlterFdwStmt`/
  `CreateForeignServerStmt`/`AlterForeignServerStmt`/
  `CreateUserMappingStmt`/`AlterUserMappingStmt`/`DropUserMappingStmt`/
  `ImportForeignSchemaStmt`/`CreatePublicationStmt`/
  `AlterPublicationStmt`/`CreateSubscriptionStmt`/
  `AlterSubscriptionStmt`/`DropSubscriptionStmt`/`AlterExtensionStmt`/
  `AlterExtensionContentsStmt`/`DropOwnedStmt`/`ReassignOwnedStmt`）；
  `DropStmt` `drop_type_name` 两门扩
  SERVER/FOREIGN DATA WRAPPER/PUBLICATION（文案
  `only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA
  WRAPPER/PUBLICATION is supported for name-list object types`）。
- **TEXT SEARCH 族核验（片 25）**：`CREATE/ALTER/DROP TEXT SEARCH
  PARSER|DICTIONARY|TEMPLATE|CONFIGURATION` 与
  `AlterTSConfigurationStmt` 六形态（ADD/ALTER MAPPING、REPLACE 两
  形态、DROP MAPPING [IF EXISTS]）均已直译且语料 1239–1249 行全覆盖
  ——本片零新增。
- **canonical unparse**（按语法顺序全还原）：generic option 值渲染
  单引号字面量（`alter_generic_option_elem` 的 SET/ADD/DROP 前缀按
  defaction 还原）；`HANDLER h.a` 点分还原、`NO HANDLER` 裸关键字；
  `CREATE SERVER` 的 `VERSION NULL` 归一缺省省略（与缺省同 AST）而
  `ALTER SERVER` 显式渲染 `VERSION NULL`（`has_version` 痕迹）；
  `FOR USER`→`current_user`；publication 对象关键字前缀按
  `preprocess_pubobj_list` 后形状还原——`TABLE` 前缀依 location 痕迹
  （关键字臂 location = 0、续接臂 = 名字位置），`TABLES IN SCHEMA`
  依列表位置（两臂 location = 名字位置同 AST），`CURRENT_SCHEMA`
  非首对象取裸形（关键字/续接两臂同 AST）、首对象必须关键字形
  （续接首对象上游拒绝）；`ONLY` 前缀还原 inh = false、`tbl *` 显式
  继承与缺省同 AST 取裸名；`FOR ALL TABLES`/`WITH (k = v, …)` 按
  `definition` 渲染；`ALTER SUBSCRIPTION` 九形态按 kind 分派
  （ENABLE/DISABLE 读 options 的 `enabled` 布尔项还原）。
- **帧槽与栈预算（D-41 / D-42）**：全部新译臂走 `actions.rs` 帧槽
  辅助（约 40 个新函数：`generic_option_elem`/`generic_option_action`/
  `generic_option_drop`/`fdw_option`/`create_fdw`/`alter_fdw`/
  `create_server`/`alter_server`/`create_user_mapping`/
  `drop_user_mapping`/`alter_user_mapping`/`import_qual`/
  `import_foreign_schema`/`preprocess_pubobj_list`/`pub_obj_table`/
  `pub_obj_tables_in_schema`/`pub_obj_continuation`/
  `pub_obj_continuation_extended`/`pub_obj_current_schema`/
  `create_publication`/`alter_publication`/`create_subscription`/
  `alter_subscription`/`subscription_enabled`/`drop_subscription`/
  `alter_extension`/`alter_extension_opt_item`/
  `alter_extension_contents_{named,any_name,node,typnam,cast,transform,am_list}`/
  `drop_owned`/`reassign_owned`）；**未新增** `CoreYySType` 成员
  （`%type <defelt> fdw_option/generic_option_elem/
  alter_generic_option_elem/alter_extension_opt_item`、
  `%type <importqual> import_qualification`、
  `%type <publicationobjectspec> PublicationObjSpec` 全部改指既有
  `<node>` 通道，D-42 口径）；`CoreYySType` 维持 1,352 B、`Node` 维持
  216 B（新增 20 变体全 Box）。最小线程栈探针（16 KiB 步进）：
  基线 SELECT **2160 → 2200 KiB**（+40 KiB，与 27/28 片同档）、
  本片新构探针 fdw（8 option 全展开）与 pub（20 对象全展开）
  **2200 KiB 同档通过**；D-44 门禁口径 `RUST_MIN_STACK=8388608`
  全套件绿（75 套件）。

## 4.29 片 29.5：CoreYySType 大字段堆化（帧缩小工程，2026-12-14）

不改语法与通道（`%type` 声明、规则形状、union 成员集全部不变），只把
`ast::CoreYySType` 的 11 个大字段改为堆承载（ARCH PA8 讨论项 6：沿用既有
`istmt: Box<Node>`/`onconflict: Option<Box<Node>>`/`with: Option<Box<Node>>`/
`jqual: Box<JoinQual>` 风格；**无 RC、无库内 arena**，消费方全局分配器建议
见 ARCH）。动机：`core_YYSType` 是按成员并排的 struct，fork 的 `$N` 展开是
整 struct `mem::take`（rust.m4 `b4_rhs_data`），dev -O0 下每处引用都在
`yyparse` 帧留一个 1,352 B 的 sret 暂存槽且各臂互不复用——2,521 条
regress 抽样的临界深语句在 libtest 默认 2 MiB 线程栈溢出（D-44 起源）。

- **字段形态（前 → 后）**：`jexpr: JoinExpr` → `Box<JoinExpr>`（joined_table
  恒非空）、`range: RangeVar` → `Box<RangeVar>`（上游 `NULL` 哨兵 = 堆上零值
  relname 空，`OptConstrFromTable` EMPTY 臂语义不变）、`ielem: IndexElem` →
  `Box<IndexElem>`、`typnam: TypeName` → `Box<TypeName>`、`target: ResTarget`
  → `Box<ResTarget>`、`keyactions: KeyActions` → `Box<KeyActions>`、
  `groupclause: GroupClause` → `Box<GroupClause>`、`sortby: SortBy` →
  `Box<SortBy>`、`windef: Option<WindowDef>` → `Option<Box<WindowDef>>`、
  `infer: Option<InferClause>` → `Option<Box<InferClause>>`、
  `alias: Option<Alias>` → `Option<Box<Alias>>`。
- **逐字段实测（B）**：jexpr 152→8、range 136→8、ielem 136→8、windef
  120→8、typnam 88→8、infer 64→8、keyactions 64→8、target 64→8、alias
  48→8、sortby 40→8、groupclause 32→8；**struct 1,352 → 496（−856，
  2.73 倍）**，`align_of` 8 不变；`node` 216/`list` 24/`str`+`keyword`
  24×2/`keyaction` 32/`selectlimit` 24/`into`/`istmt`/`onconflict`/`jqual`/
  `with`/`partspec` 8×/枚举标量小字段维持原样（不改 Node 变体与 ast.rs
  其他结构）。
- **翻译口径（§3 补充）**：构造臂 `let mut n = ast::T::default()` →
  `Box::<ast::T>::default()`（尾部 `$$ = n` / `$$ = Some(n)` 语义不变），
  `ast::system_type_name`/`simple_type_name`/`type_name_from_names` 等返回
  值类型的 ast 构造在通道赋值处 `Box::new(...)` 包装；消费臂值类型注解改
  通道直取（`let mut rv = $1;` 经 DerefMut 字段写入）或解引用移动
  （`*$N` / `$N.map(|b| *b)` 落 AST 值字段）；`Node::RangeVar/ResTarget/
  Alias/JoinExpr/WindowDef/IndexElem/SortBy(...)` 值语境尾部 `*` 包装。
- **辅助函数同步**（`dialect/pg/actions.rs`）：`range_at`/`typnam_at`/
  `take_range`/`take_typnam`/`index_elem_options_with_opts`/
  `bit_with_length`/`bit_without_length` 返回 `Box`，65 个调用点同步；
  `json_agg_filter_over` 的 `windef.take()` `.map(|b| *b)` 落
  `JsonAggConstructor.over`（值字段）。
- **Ripple 规模**：`gram_adapt.y` 动作臂 194 行、`actions.rs` 161 行、
  `parser_gen.rs` 重生成镜像 388 行（59,675 行不变，sha256 `94a587e8…` →
  `5e2c6632…`，TODO(adapt) 226 不变，可达静默桩 0，regen --check pg 字节
  一致）；体积断言 golden 6 文件 `1352 → 496`（测试名
  `union_and_node_sizes_unchanged` → `union_and_node_sizes_29_5`）。
- **验收（本片核心）**：帧探针（16 KiB 步进，最小可用线程栈）SELECT 基线
  **2200 → 1216 KiB**、fdw/pub 2200 → 1216、30 层 ARRAY 2093 → 1328、
  20 参函数 1999 → 1232、触发器/RULE 2041 → 1216、grant/policy
  2092 → 1216、createdb/stats 2135–2144 → 1216、opclass 2048 → 1216
  （片 24–29 的 18 个探针全部 1216–1328 KiB）；**`tests/regress_align.rs`
  不带 `RUST_MIN_STACK` 直接跑绿**（2521 条：双接受 830 / 缺口 149 /
  双拒绝 37 / 硬错位 0）；全量门禁**不带 `RUST_MIN_STACK`** 全绿
  （75 套件，796 通过 / 0 失败 / 10 ignored 探针）。语料零新增
  （无新语法面）。

## 4.30 片 30：ALTER RENAME / SET SCHEMA / OWNER 全对象族（PA8，2026-12-14）

三条大 ALTER 族（`RenameStmt` ×37 桩臂 / `AlterObjectSchemaStmt` ×27 臂 /
`AlterOwnerStmt` ×24 臂）全部转直译，PA8「PG 支持即支持」口径下对象改名的
三大面收口。AST 镜像上游 `parsenodes.h` REL_16_16 全字段。

- **AST 扩容（`ast.rs`）**：`ObjectType` 新增 5 变体——
  `ForeignTable`/`Conversion`/`DomConstraint`/`Rule`/`Attribute`
  （`OBJECT_FOREIGN_TABLE`/`OBJECT_CONVERSION`/`OBJECT_DOMCONSTRAINT`/
  `OBJECT_RULE`/`OBJECT_ATTRIBUTE`）；`RenameStmt` 补齐上游 `object`
  （`Box<Node>`，关系形态为 `Node::Empty`）与 `behavior`
  （`opt_drop_behavior`，ATTRIBUTE 形态）两字段；新增两个节点族
  `AlterObjectSchemaStmt{object_type, relation, object, newschema,
  missing_ok}` 与 `AlterOwnerStmt{object_type, relation, object,
  newowner: RoleSpec}`（均 Box 承载，`Node` 216 B 不变）。
- **字段分工（上游同）**：关系对象（TABLE/VIEW/INDEX/SEQUENCE/MATVIEW/
  FOREIGN TABLE）走 `relation`（`<range>` 通道）；宿主对象（TRIGGER/
  POLICY/RULE 及各列形态）走 `relation` + `subname`；非关系对象走
  `object`——`makeString` 单名（FDW/LANGUAGE/PUBLICATION/SERVER/
  SUBSCRIPTION/EVENT TRIGGER）、any_name 列表（COLLATION/CONVERSION/
  DOMAIN/STATISTICS/TEXT SEARCH ×4/TYPE）、`lcons(makeString(am),
  any_name)`（OPCLASS/OPFAMILY）、`ObjectWithArgs` 签名（AGGREGATE/
  FUNCTION/PROCEDURE/ROUTINE/OPERATOR）、`NumericOnly`（LARGE OBJECT
  OWNER）；DATABASE/SCHEMA/TABLESPACE/ROLE 走 `subname`。
  `ALTER TYPE … RENAME ATTRIBUTE` 的 `relation` 经既有
  `range_var_from_any_name`（上游 `makeRangeVarFromAnyName`），
  >3 段名以上游同文案精确拒绝。
- **翻译规模**：88 条 `TODO(adapt)` 桩臂转正（RenameStmt 37 +
  AlterObjectSchemaStmt 27 + AlterOwnerStmt 24；片 21/26/27 的既有
  已译面 TABLE/VIEW/INDEX/SEQUENCE/MATVIEW/TRIGGER/ROLE 及列/约束臂
  逐一复核零缺漏）。`stmt:` 三门退役——`RenameStmt`/
  `AlterObjectSchemaStmt`/`AlterOwnerStmt` 全臂产出本族节点，门改直通
  成员（原位改写，净减 3 臂）。
- **动作辅助（`actions.rs` 第三十片段，19 个帧槽 helper，D-41/D-42
  口径）**：`rename_relation`/`rename_column`/`rename_object_args`/
  `rename_object_any_name`/`rename_object_string`/`rename_object_lcons`/
  `rename_subname`/`rename_rel_subname`/`rename_dom_constraint`/
  `rename_attribute`（`Result` 形态，>3 段名 yyerror+YYERROR）/
  `alter_obj_schema_relation`/`alter_obj_schema_args`/
  `alter_obj_schema_any_name`/`alter_obj_schema_string`/
  `alter_obj_schema_lcons`/`alter_owner_node`/`alter_owner_any_name`/
  `alter_owner_string`/`alter_owner_lcons`。**未新增** `CoreYySType`
  成员（三族载荷全走既有 `<node>`/`<list>`/`<str>`/`<range>`/
  `<dbehavior>` 通道，D-42 口径）；`CoreYySType` 维持 496 B。
- **canonical unparse**（`unparse.rs`）：`rename_sql` 重构为四分支
  （object 承载 / 宿主对象 / 裸名 subname / 关系形态），全形态按语法
  顺序还原——lcons 渲染 `<name> USING <am>`（复用 DropStmt 口径）、
  签名形态复用 `func_with_argtypes_sql`/`aggr_with_argtypes_sql`/
  `oper_with_argtypes_sql`、ROLE|USER|GROUP 三形态同 AST 取 `ALTER
  ROLE`（片 27 口径）、POLICY/RULE 同 TRIGGER 书写序（先子对象名再
  ON 表）并还原 IF EXISTS、ATTRIBUTE 渲染 `CASCADE`（RESTRICT 缺省
  省略）、列形态 canonical 保留 COLUMN 关键字；新增
  `alter_object_schema_sql` / `alter_owner_sql`（LARGE OBJECT 经
  `numeric_only_sql`、OWNER 经 `role_spec_sql`）。
- **保留拒绝面**（不在三族清单或上游无语法面）：`ALTER OPERATOR …
  RENAME TO`（上游无此语法）、`ALTER ROLE … OWNER TO`（同）、
  `ALTER TRIGGER … OWNER TO`（触发器无属主）、`ALTER INDEX … SET
  SCHEMA`（上游 AlterObjectSchemaStmt 无 INDEX 臂）、RENAME/SET SCHEMA
  臂尾随 CASCADE（上游该二臂无 `opt_drop_behavior`）、
  `ALTER TABLE|SEQUENCE … OWNER TO`（走 `alter_table_cmds` 的
  `AlterTableCmd`，他族，`ALTER TABLE subcommand is not supported` 门
  保留）、`ALTER FUNCTION|PROCEDURE|ROUTINE … DEPENDS ON EXTENSION`
  （片 26 门保留）、`ALTER TYPE … SET (…)`（AlterTypeStmt 门保留）、
  `DROP CONVERSION`（`object_type_any_name` 冷桩臂，DropStmt 门保留）。
- **帧槽与栈预算（D-41/D-42/片 29.5 后口径）**：88 新臂全部一行
  helper 调用；最小线程栈探针（16 KiB 步进）：基线 SELECT
  **1216 → 1232 KiB**（+16 KiB，一步进档；88 新臂 + 19 helper 的共享
  帧增量），本片新构探针 7 项（rename_args/lcons、schema_lcons、
  owner_any、rename_rel、rename_attr、schema_rel_if）**全部与基线同档
  1232 KiB**——默认 2 MiB 线程栈照常可用，无 RUST_MIN_STACK 需求。
- **验收**：`tests/pg_alter_all_pa8_roundtrip.rs`（rename 三承载形态 ×
  set schema 全清单 × owner 全清单 + IF EXISTS 组合 + 负例带 span +
  体积断言 496/216 B）；既有 `pg_trigger_rule_pa8_roundtrip`/
  `pg_role_grant_pa8_roundtrip` 的 RenameStmt 门负例改用仍拒绝形态
  （`ALTER TRIGGER … OWNER TO` / `ALTER TABLE … RENAME TO … CASCADE`）；
  语料 +89 条（1,485 → 1,574，checked 1,436 → 1,525，gaps 快照 49
  条不变）。

## 4.31 片 31：对象管理收尾（COMMENT ON / ROLE / DOMAIN / LANGUAGE / EXTENSION / FOREIGN TABLE / ALTER GROUP / ASSERTION / ALTER TYPE SET / DEPENDS / TABLESAMPLE，PA8，2026-12-15）

PA8「PG 支持即支持」剩余对象管理面收口：**72 条 `TODO(adapt)` 桩臂转直译**
（COMMENT ON 族 25：CommentStmt 18 + object_type_any_name FOREIGN TABLE/
CONVERSION 2 + object_type_name_on_any_name RULE 1 + type_name_list 2 +
comment_text 2；DropRoleStmt 6；DOMAIN 族 8：CreateDomainStmt 1 +
AlterDomainStmt 7；LANGUAGE 族 10：CreatePLangStmt 2 + opt_trusted 2 +
opt_inline_handler 2 + validator_clause 2 + opt_validator 2；EXTENSION 族 8：
CreateExtensionStmt 2 + create_extension_opt_list 2 + create_extension_opt_item
4；CreateForeignTableStmt 4；AlterGroupStmt 1；CreateAssertionStmt 1；
AlterTypeStmt 1 + AlterObjectDependsStmt 5；tablesample_clause 1 +
opt_repeatable_clause 2）+ `table_ref` TABLESAMPLE 显式拒绝臂转直译。

- **AST 扩容（`ast.rs`）**：新增 10 个节点族（全 Box，`Node` 216 B /
  `CoreYySType` 496 B 不变）——`CommentStmt{objtype, object,
  comment: Option<String>}`、`DropRoleStmt{roles, missing_ok}`、
  `CreateDomainStmt{domainname, type_name, constraints, coll_clause}`、
  `AlterDomainStmt{subtype: char('T'/'N'/'O'/'C'/'X'/'V'), type_name, name,
  def, behavior, missing_ok}`、`CreatePLangStmt{replace, plname, plhandler,
  plinline, plvalidator, pltrusted}`、`CreateExtensionStmt{extname,
  if_not_exists, options}`、`CreateForeignTableStmt{base: CreateStmt,
  servername, options}`、`CreateAssertionStmt{constraint: Constraint}`
  （`ConstrType::Assertion` 新变体）、`AlterTypeStmt{type_name, options}`、
  `RangeTableSample{relation, method, args, repeatable, location}`；
  `CreateStmt` 补 `relkind: char`（默认 `RELKIND_RELATION` `'r'`，外部表
  `RELKIND_FOREIGN_TABLE` `'f'`；任务口径字段）；`AlterRoleStmt.action`
  注释更新（-1 = ALTER GROUP DROP USER 已译）。
- **COMMENT ON 全对象族**（18 臂 + 3 共享臂）：对象类型沿用既有
  `ObjectType` 枚举（本片新转正 `object_type_any_name` FOREIGN TABLE /
  CONVERSION 与 `object_type_name_on_any_name` RULE 臂）；object 形状上游
  同形——any_name → List、裸名 → String、TYPE/DOMAIN → TypeName、函数族
  （AGGREGATE/FUNCTION/OPERATOR/PROCEDURE/ROUTINE）→ ObjectWithArgs、
  CONSTRAINT 与 POLICY/RULE/TRIGGER → `lappend`/二元 List、TRANSFORM →
  `[TypeName, lang]`、OPCLASS/OPFAMILY → `lcons(am, any_name)`、LARGE
  OBJECT → NumericOnly AConst、CAST → `[src, tgt]`；`comment_text` 改走
  `<node>` 通道（Sconst → `Node::String`、NULL → `Node::Empty`，动作归一
  `Option<String>`；`IS NULL` → `None`）；`type_name_list` → `Node::TypeName`
  列表（复用既有 `list1_typnam`/`list_push_typnam`）；stmt 门改节点门。
- **DROP ROLE/USER/GROUP**：6 臂 → `DropRoleStmt{roles: RoleSpec 列表,
  missing_ok}`；三关键字同 AST，canonical 取 `DROP ROLE`。
- **DOMAIN**：`CREATE DOMAIN any_name opt_as Typename ColQualList` →
  `CreateDomainStmt`，`SplitColQualList` 镜像拆 COLLATE（重复 COLLATE 上游
  同文案 `multiple COLLATE clauses not allowed`）与 constraints；
  `ALTER DOMAIN` 七形态 → `AlterDomainStmt` 字符 subtype（'T' default /
  'N' drop not null / 'O' set not null / 'C' add constraint / 'X' drop
  constraint [IF EXISTS] [CASCADE] / 'V' validate constraint）；两 stmt 门改
  节点门。
- **CREATE LANGUAGE**：参数缺失臂上游转义为 `CreateExtensionStmt`
  （`if_not_exists = opt_or_replace`、options NIL）；HANDLER 臂 →
  `CreatePLangStmt`；`opt_trusted`/`opt_inline_handler`/`validator_clause`/
  `opt_validator` 四辅助规则（空形态 → NIL/空列表，`NO VALIDATOR` 同
  NIL）；canonical 省略 `PROCEDURAL`/空 validator，参数缺失形态 canonical
  为 `CREATE EXTENSION [IF NOT EXISTS]`。
- **CREATE EXTENSION**：`CreateExtensionStmt{extname, if_not_exists,
  options}`；`create_extension_opt_list`/`opt_item`：`SCHEMA name`/
  `VERSION NonReservedWord_or_Sconst` → `makeDefElem`（arg 为裸
  `Node::String`，location `@1`）、`CASCADE` → `makeBoolean(true)`；
  `FROM …` 以上游同文案 `CREATE EXTENSION ... FROM is no longer supported`
  （锚 FROM）显式拒绝；`%type <defelt> create_extension_opt_item` 改
  `<node>`（D-42）；canonical 省略 `WITH`、VERSION 统一单引号。
- **CREATE FOREIGN TABLE**：4 臂（普通 ×2 + `PARTITION OF` ×2）→
  `CreateForeignTableStmt{base, servername, options}`：`base` 完整镜像上游
  CreateStmt 字段（`relation.relpersistence='p'`、`inh=true`、
  `tableElts`/`inhRelations`/`partbound`、`base.options=NIL`、
  `ofTypename/constraints=NULL`、`oncommit=Noop`、`if_not_exists`），并按
  任务口径置 **`base.relkind = RELKIND_FOREIGN_TABLE ('f')`**；FDW 选项在
  `options`；表元素复用既有 ColumnDef/Constraint/TableLikeClause 渲染；
  stmt 门改节点门。
- **ALTER GROUP**：`ALTER GROUP RoleSpec add_drop USER role_list` 上游即
  产出 `AlterRoleStmt{role, action=+1/-1, options=[DefElem("rolemembers",
  List(role_list), @6)]}`（无独立 AlterGroupStmt 节点）；canonical 因
  `DefElem.location ∈ role_list 起点`（ALTER GROUP 的 @6）与 `ALTER ROLE
  … USER`（@1 锚 USER）可区分而分别还原 `ALTER GROUP … {ADD|DROP} USER`
  与 `ALTER ROLE … USER`；stmt 门改节点门（接受 AlterRoleStmt）。
- **CREATE ASSERTION**：上游 gram.y 动作 ereport 未实现且无 parsenodes
  节点；按 PA8 AST 镜像口径直译 `CreateAssertionStmt{constraint}`——
  `Constraint{contype=Assertion, conname=any_name 点分连接, raw_expr,
  deferrable/initdeferred/skip_validation/is_no_inherit（process_cas_bits
  全允许）, location=@1}`；canonical `CREATE ASSERTION name CHECK (expr)
  [DEFERRABLE [INITIALLY DEFERRED]] [NOT VALID] [NO INHERIT]`；stmt 门改
  节点门。
- **ALTER TYPE SET / DEPENDS**：`AlterTypeStmt{type_name, options}` 复用
  `operator_def_list`；`AlterObjectDependsStmt` 补 5 臂——FUNCTION/
  PROCEDURE/ROUTINE（object = ObjectWithArgs，relation 留空）、
  MATERIALIZED VIEW/INDEX（relation = RangeVar，object 留空），TRIGGER
  既有臂不变；canonical 全形态还原 `[NO] DEPENDS ON EXTENSION`。
- **TABLESAMPLE**：`tablesample_clause` → `RangeTableSample{relation(空),
  method, args, repeatable, location=@2}`；`opt_repeatable_clause` 空 =
  `Node::Empty`；`table_ref: relation_expr opt_alias_clause
  tablesample_clause` 动作转直译（原显式拒绝臂移除）把带别名的 relation
  塞入 `RangeTableSample.relation`；canonical `FROM rel [AS alias]
  TABLESAMPLE method (args…) [REPEATABLE (expr)]`。
- **保留拒绝面**：10 个翻译族 `stmt:` 门改节点门（保留 fallback 精确文案）；
  `object_type_any_name` FOREIGN TABLE/CONVERSION 臂转正后仍不在 DropStmt
  白名单（`DROP CONVERSION/FOREIGN TABLE` 文案/span 不变）、不在 SECURITY
  LABEL 白名单、`ALTER EXTENSION ADD|DROP` 由 `alter_extension_contents_build`
  显式保持 `ALTER EXTENSION ADD/DROP object type is not supported` 拒绝；
  `DROP TYPE`/`DROP DOMAIN`/`CREATE CONVERSION`/`ALTER TABLE` 子命令/
  `XMLTABLE`/`CREATE EXTENSION ... FROM`/domain 多 COLLATE 等维持精确拒绝。
- **动作辅助（`actions.rs` 第三十一片段，29 个 public 帧槽 helper + 2 个
  私有 helper，D-41/D-42）**：`comment_any_name`/`comment_name`/
  `comment_typnam`/`comment_node`/`comment_rel_subname`/
  `comment_dom_constraint`/`comment_transform`/`comment_lcons`/
  `comment_cast`/`drop_role`/`alter_group`/`create_domain`/
  `alter_domain_default`/`alter_domain_flag`/
  `alter_domain_add_constraint`/`alter_domain_constraint`/
  `create_plang_ext`/`create_plang`/`create_extension_stmt`/
  `create_extension_opt_str`/`create_extension_opt_cascade`/
  `create_foreign_table`/`create_foreign_table_partition_of`/
  `create_assertion`/`alter_type_stmt`/`alter_object_depends_args`/
  `alter_object_depends_rel`/`tablesample_clause`/`range_table_sample`
  （+ `comment_text_value`/`comment_build`），全部字段级 take/Box 构造；
  **未新增** `CoreYySType` 成员（`%type <str> comment_text` → `<node>`、
  `%type <defelt> create_extension_opt_item` → `<node>`，D-42）。
- **canonical unparse**（`unparse.rs`）：新增 `comment_sql` 全对象形态、
  `drop_role_sql`、`create_domain_sql`、`alter_domain_sql`、`create_plang_sql`、
  `create_extension_sql`、`create_foreign_table_sql`、`create_assertion_sql`、
  `alter_type_sql`、`range_table_sample_sql`；扩展
  `alter_object_depends_sql`（全对象）、`alter_role_sql`（ALTER GROUP
  ADD/DROP USER）；`from_item_sql` 接 RangeTableSample。
- **帧槽与栈预算（PA9 帧恒定 64 KiB）**：全部新臂一行 helper/透传调用，
  `yyparse` 帧不随动作增长。`tests/pg_objects_final_pa8_roundtrip.rs` 栈探针
  （16 KiB 步进）新构 `comment`（20 条 COMMENT ON）/`domain`（20 约束）/
  `foreign`（20 列 + OPTIONS）/`tablesample`（20 实参 + REPEATABLE）与基线
  `select` 在 **64 KiB** 线程栈全部通过（与 PA9 基线同档；默认 2 MiB
  线程栈照常，无 RUST_MIN_STACK）；`CoreYySType` 496 B / `Node` 216 B 不变。
- **验收**：`tests/pg_objects_final_pa8_roundtrip.rs`（15 用例 + 1 ignored
  栈探针：全家族正例 + canonical 化 + 负例 span + 保留拒绝面 + 体积断言）；
  语料 +84 条（1,574 → 1,658；checked 1,525 → **1,614**，gaps 49 → **44**
  ——5 条旧拒绝面转正）；`parser_gen.rs` 147,438 → **147,492 行**，
  sha256 `1182d0b6…` → **`01f57279…`**，`TODO(adapt)` 138 → **66**（−72），
  `yyerror(` 321 → 322，`regen --check pg` 字节一致；全量门禁
  `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` 77 套件全绿（820 通过 / 0 失败 / 12 ignored；无
  RUST_MIN_STACK）。

## 4.32 片 32：最终收尾（XMLTABLE / ALTER TABLE 剩余子命令与 ALL IN TABLESPACE / CREATE CONVERSION / 内部 parser mode，PA8，2026-12-15）

PA8「无静默桩」契约的最终达成点：**66 条 `TODO(adapt)` 清零**（57 条直译
构造 AST + 9 条内部 parser mode 转显式精确拒绝），另将 2 条 `table_ref`
XMLTABLE 拒绝臂与 2 条 `column_compression` 拒绝臂转直译；
`grep -c "TODO(adapt)" src/dialect/pg/parser_gen.rs` = **0**（adapted 语法
内的注释 TODO 同步清理）。

- **AST 扩容（`ast.rs`）**：4 个新节点族全 Box（`Node` 216 B /
  `CoreYySType` 496 B 不变，未新增 union 成员）——`RangeTableFunc{lateral,
  docexpr, rowexpr, namespaces, alias, columns, location}`、
  `RangeTableFuncCol{colname, type_name, is_for_ordinality, colexpr,
  coldefexpr, is_not_null, location}`、`AlterTableMoveAllStmt{
  orig_tablespacename, objtype, roles, new_tablespacename, nowait}`、
  `CreateConversionStmt{conversion_name, for_encoding_name,
  to_encoding_name, func_name, def}`；`AlterTableType` 新增 23 变体
  （`SetStatistics`/`SetOptions`/`ResetOptions`/`SetCompression`/
  `AddIdentity`/`DropIdentity`/`AlterColumnGenericOptions`/
  `AlterConstraint`/`DropOids`/`ClusterOn`/`DropCluster`/`SetLogged`/
  `SetUnLogged`/`AddInherit`/`DropInherit`/`AddOf`/`DropOf`/
  `ChangeOwner`/`SetAccessMethod`/`SetTableSpace`/`SetRelOptions`/
  `ResetRelOptions`/`GenericOptions`）；`AlterTableCmd.num`（列号形态）与
  `newowner`（`Node::RoleSpec`）既有字段正式启用。`%type <defelt>
  xmltable_column_option_el` → `<node>`（D-42 口径）。
- **XMLTABLE 全族（17 臂 + `table_ref` 2 臂）**：`xmltable` 两形态
  （基础 / `XMLNAMESPACES(xml_namespace_list)`）→ `RangeTableFunc`
  （`rowexpr` = `c_expr`、`docexpr` = `xmlexists_argument` 的 PASSING
  实参、`columns` = 列表、`namespaces` = ResTarget 列表、`location` =
  `@1`）；`xmltable_column_el` 三形态（`ColId Typename` / 加
  `xmltable_column_option_list` / `ColId FOR ORDINALITY`）→
  `RangeTableFuncCol`；列选项列表逐项校验（`PATH` 重复 `only one PATH
  value per column is allowed`、`DEFAULT` 重复 `only one DEFAULT value is
  allowed`、`NOT NULL`/`NULL` 冲突 `conflicting or redundant NULL / NOT
  NULL declarations for column "…"`、未知选项 `unrecognized column option
  "…"`，位置均取 `DefElem.location`；`IDENT b_expr` 的保留名
  `__pg__is_not_null` 以 `option name "__pg__is_not_null" cannot be used
  in XMLTABLE` 拒绝）；`xml_namespace_el` 两形态（`b_expr AS ColLabel` /
  `DEFAULT b_expr`）→ `ResTarget`（`target` 通道，`xml_namespace_list`
  经 target→node 辅助装配）；`table_ref: [LATERAL] xmltable
  opt_alias_clause` 两拒绝臂转直译（`lateral` + `alias` 装配）。canonical
  unparse：`[LATERAL ]XMLTABLE([XMLNAMESPACES(ns…), ]row PASSING doc COLUMNS
  col…) [AS alias[(cols)]]`，列选项固定顺序 `PATH [DEFAULT] [NOT NULL]`；
  显式 `NULL` 与缺省同为 `is_not_null=false`（上游 AST 同口径，canonical
  省略）；命名空间 `b_expr AS label` / `DEFAULT b_expr`；`from_item_sql`
  接入，JOIN/逗号 FROM/别名/子查询位置均可重建。
- **ALTER TABLE 剩余 25 个 `alter_table_cmd` 子命令**：覆盖 23 个新
  subtype、25 臂——`SET STATISTICS`（列名形态 `name + def=makeInteger`；
  列号形态 `num + 1..=32767` 校验，越界以上游同文案
  `column number must be in range from 1 to 32767` 锚 `@3` 拒绝）、
  `SET|RESET (reloptions)`（列级 `SetOptions`/`ResetOptions` 与表级
  `SetRelOptions`/`ResetRelOptions`，复用 reloption `DefElem` 族）、
  `SET COMPRESSION`（`SetCompression`；同步把 `column_compression` 两臂
  由拒绝转直译并落 `ColumnDef.compression`，`SET COMPRESSION DEFAULT` /
  `COMPRESSION DEFAULT` canonical 为 `"default"`）、`ADD GENERATED …
  AS IDENTITY`（`AddIdentity`，`Constraint{contype=Identity,
  generated_when, options, location=@5}`；`OptParenthesizedSeqOptList`
  非空维持 `identity sequence options are not supported` 拒绝）、
  `DROP IDENTITY [IF EXISTS]`（`DropIdentity`，`missing_ok`）、
  `ALTER COLUMN … OPTIONS (…)`（`AlterColumnGenericOptions`）、
  `ALTER CONSTRAINT name ConstraintAttributeSpec`（`AlterConstraint`,
  `Constraint{contype=Foreign, conname}` + `processCASbits(..., "FOREIGN
  KEY")`，NOT VALID / NO INHERIT 以上游同文案拒绝）、`SET WITHOUT OIDS`
  （`DropOids`）、`CLUSTER ON name`（`ClusterOn`）、`SET WITHOUT CLUSTER`
  （`DropCluster`）、`SET LOGGED|UNLOGGED`（`SetLogged`/`SetUnLogged`）、
  `INHERIT|NO INHERIT parent`（`AddInherit`/`DropInherit`，`def=RangeVar`）、
  `OF any_name` / `NOT OF`（`AddOf` 的 `TypeName` 经
  `makeTypeNameFromNameList` 镜像 + `location=@2`；`DropOf`）、
  `OWNER TO RoleSpec`（`ChangeOwner`，`newowner=Node::RoleSpec`）、
  `SET ACCESS METHOD name`（`SetAccessMethod`）、`SET TABLESPACE name`
  （`SetTableSpace`）、`SET (reloptions)` / `RESET (reloptions)` /
  `OPTIONS (…)`（表级 `SetRelOptions`/`ResetRelOptions`/`GenericOptions`）。
  全部字段级帧槽辅助；`AlterTableCmd` 的 `newowner/num` 仅对应 subtype 使用。
- **ALTER TABLE 宿主与 ALL IN TABLESPACE（`AlterTableStmt` 14 臂）**：
  `ALTER SEQUENCE|VIEW|MATERIALIZED VIEW|FOREIGN TABLE [IF EXISTS]` 8 臂
  → `AlterTableStmt{objtype=Sequence|View|MatView|ForeignTable}`（复用既有
  `alter_table` helper）；`ALTER TABLE|INDEX|MATERIALIZED VIEW ALL IN
  TABLESPACE orig [OWNED BY role_list] SET TABLESPACE new [NOWAIT]` 6 臂
  → 上游 `AlterTableMoveAllStmt{orig_tablespacename, objtype, roles,
  new_tablespacename, nowait}`（镜像 parsenodes 全字段；canonical
  `ALTER <obj> ALL IN TABLESPACE … [OWNED BY …] SET TABLESPACE … [NOWAIT]`）。
  `stmt: AlterTableStmt` 门接受 `AlterTableStmt | AlterTableMoveAllStmt`
  （保留纯节点兜底）。
- **CREATE CONVERSION（1 臂）**：`CREATE [DEFAULT] CONVERSION any_name FOR
  Sconst TO Sconst FROM any_name` → `CreateConversionStmt`（`def` =
  `opt_default`；canonical 单引号字面量与 any_name 点分还原）；
  `stmt: CreateConversionStmt` 改纯节点门（fallback 文案保留）。
- **内部 parser mode（9 臂）转显式精确拒绝**：`parse_toplevel:
  MODE_TYPE_NAME` → `type name parser mode is not supported`；
  `MODE_PLPGSQL_EXPR` 与 `PLpgSQL_Expr` → `PL/pgSQL expression parser mode
  is not supported`；`MODE_PLPGSQL_ASSIGN1..3`、`PLAssignStmt`、
  `plassign_target` 两臂 → `PL/pgSQL assignment parser mode is not
  supported`；均 `yyerror + YYERROR`（锚 `@1`）。这些 MODE_* token 不在
  `kwlist`/SQL 词法流中（调用方 API 层面的 parser mode 入口），SQL 文本
  不可达；`tests/pg_final32_pa8_roundtrip.rs` 用自定义 `YyLexer` 直接进入
  `parser_gen::yyparse` 断言五个模式与精确消息/span。
- **动作辅助（`actions.rs` 第三十二片段，26 个 public 帧槽 helper + 1 个
  私有）**：XMLTABLE 族 `xmltable`/`range_table_func`/`xmltable_column_basic`/
  `xmltable_column_ordinality`/`xmltable_column_options`/
  `xmltable_column_option_ident`/`xmltable_option_expr`/
  `xmltable_option_bool`/`xml_namespace_named`/`xml_namespace_default`/
  `xml_namespace_list1`/`xml_namespace_list_push`（+私有 `target_at`）；
  ALTER 族 `alter_table_cmd_plain`/`alter_table_cmd_name`/
  `alter_table_cmd_set_statistics`/`alter_table_cmd_set_statistics_num`/
  `alter_table_cmd_list`/`alter_table_cmd_string`/
  `alter_table_cmd_add_identity`/`alter_table_cmd_drop_identity`/
  `alter_table_cmd_alter_constraint`/`alter_table_cmd_def_range`/
  `alter_table_cmd_add_of`/`alter_table_cmd_change_owner`/
  `alter_table_move_all`；`create_conversion`。全部字段级 take/Box 构造。
- **canonical unparse（`unparse.rs`）**：新增 `range_table_func_sql`/
  `range_table_func_col_sql`、`alter_table_move_all_sql`、
  `create_conversion_sql`；`alter_table_sql` 关键字扩 SEQUENCE/VIEW/
  MATERIALIZED VIEW/FOREIGN TABLE；`alter_cmd_sql` 补齐 23 新 subtype
  （含 reloptions / generic options / IDENTITY / CONSTRAINT 属性 / OWNER
  角色规格）；`column_def_sql` 支持 `COMPRESSION`。
- **帧槽与栈预算（PA9 帧恒定 64 KiB）**：全部新臂一行 helper/透传调用；
  `tests/pg_final32_pa8_roundtrip.rs` 栈探针（`PROBE_KB` 默认 64）的
  `select` 基线、20 列 + namespaces 的 `xmltable`、20 条 STATISTICS 子命令
  的 `alter_table`、20 角色 `alter_all`、`conversion` 在 **64 KiB** 线程
  栈全部通过（32 KiB 下 select/xmltable 溢出，与 PA9 基线同档）；默认
  2 MiB 线程栈照常，无 `RUST_MIN_STACK`；`CoreYySType` 496 B / `Node`
  216 B 不变。
- **验收**：`tests/pg_final32_pa8_roundtrip.rs`（9 用例 + 1 ignored 栈探针：
  XMLTABLE 全形态/负例 span/内部 mode 精确拒绝/ALTER 25 子命令/宿主与
  ALL IN TABLESPACE/CREATE CONVERSION/canonical 化/保留拒绝面/体积断言
  隐含）；既有 15 个测试文件的旧拒绝例改用仍拒绝形态（`DROP CONVERSION`/
  列号越界/COLLATE/`LIMIT #,#` 等）；语料 1,658 → **1,717 条**（+59），
  checked 1,614 → **1,675**（+61：含 2 条旧 XMLTABLE gap 转 checked），
  gaps 44 → **42**；`parser_gen.rs` 147,492 → **147,598 行**，sha256
  `01f57279…` → **`bf17f162…`**，`TODO(adapt)` 66 → **0**，`yyerror(`
  322 → **331**，`regen.sh --check pg` 字节一致；全量门禁
  `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` 78 套件全绿（828 通过 / 0 失败 / 13 ignored；无
  RUST_MIN_STACK）。

## 4.33 片 33：DML/词法收尾（DEFAULT / 目标列 indirection / U& / TEMP / 切分器，PA8，2026-12-15）

第三十三片按 PP2+ regress 缺口画像（`DEFAULT` 值 55 / DML 目标列 indirection
47 / `U&` 字面量 29 / CTAS·VIEW 的 TEMP 4 / 块注释切分伪影 4）收口
DML 与词法层；无 `TODO(adapt)` 桩增量（维持 **0**），改写 9 条旧拒绝/动作臂
并补齐词法解码与切分器。

- **`DEFAULT` → `SetToDefault`**：核对 REL_16_16 `gram.y`，`DEFAULT` 表达式仅
  有 `a_expr: DEFAULT` 一处（`b_expr` 无 DEFAULT 产生式、`AexprConst` 亦无）；
  动作直译 `SetToDefault *n = makeNode(SetToDefault); n->location = @1;` →
  `Node::SetToDefault(Box<SetToDefault>)`（`ast::SetToDefault{location:i32}`，
  Box 承载保持 `Node` 216 B / `CoreYySType` 496 B，未新增 union 成员）。
  `actions::set_to_default(@1.first)`；INSERT `VALUES (DEFAULT, …)`、UPDATE
  `SET a = DEFAULT`、行赋值 `SET (c,b,a) = ('bugle', b+11, DEFAULT)`、以及
  任意 `a_expr` 语境的 `SELECT DEFAULT` 全路打通；canonical unparse 输出
  `DEFAULT`。
- **DML 目标列 indirection**：上游 `insert_column_item: ColId opt_indirection`
  与 `set_target: ColId opt_indirection` 同形（`ResTarget{name=$1,
  indirection=check_indirection($2), val=NULL, location=@1}`）。新增
  `actions::res_target_column(frame, name_slot, indirection_slot, loc)`（校验
  `check_indirection`，`*` 非链尾仍报上游同文案 `improper use of "*"` 锚
  `@1`），移除 `column indirection in INSERT/UPDATE SET is not supported`
  两道门。支持列清单/UPDATE SET 的下标 `a[1]`、切片 `a[1:5]`/`a[:3]`/
  `b[:2][:2]`、字段链 `f3.if1`、混合链 `f4[1].if2[1]`、多级 `a[1:2][2]`；
  行赋值 `UPDATE … SET (a[1], b[2:3]) = (1, DEFAULT)` 每个 `MultiAssignRef`
  保留各自 `ResTarget.indirection`。canonical unparse 新增
  `target_column_sql`（`name` + indirection 链，A_Indices 切片/下标与字段
  `.f`/`.*` 还原），INSERT 列清单与 UPDATE 赋值列表共用；SELECT/RETURNING
  的 `ResTarget.indirection` 仍走既有 unsupported 标记（语法不可达）。
- **`U&'…'`/`U&"…"` 词法 + UESCAPE**：`lexer.rs` 的 `xus`/`xui` 状态继续保留
  原始转义文本；`PgLexer::next_token`/`finish_unicode_token` 实现 parser.c
  `base_yylex` 归约臂——前瞻 `UESCAPE Sconst`（三 token 合一，不回吐），
  `check_uescapechar`（拒绝十六进制数字、`+`、单/双引号、空白），
  `str_udeescape` 镜像（默认 `\` 或 UESCAPE 单字节；`\\`=字面反斜杠、
  `\XXXX`=4 hex、`\+XXXXXX`=6 hex、UTF-16 代理对合并；`\0` 与 `>0x10FFFF`
  → `invalid Unicode escape value`；非法/未配对代理 → `invalid Unicode escape`
  / `invalid Unicode surrogate pair`）；随后 `USCONST→SCONST`、`UIDENT→IDENT`
  （解码后标识符保大小写并截断 63 字节 UTF-8）。UESCAPE 第三 token 错误用
  第三 token span；解码错误在 `token_start + 3 + in_offset` 构造**零宽 span**
  （对应 parser.c `scanner_errposition(in - str + position + 3)`，D-45 单点
  口径）；`UESCAPE must be followed by a simple string literal` 同样精确。
  另修 E'' 的 scan.l 校验缺口：`\u`/`\U` 的 `\0`/`>0x10FFFF` 现在报
  `invalid Unicode escape value`，`xeu` 状态区分 `xeunicodefail`
  （`invalid Unicode escape`）与代理对错误（span 取匹配转义串/坏字符/EOF）。
- **U& canonical unparse 决策**：上游 raw AST 的 `A_Const.sval` / 标识符只保存
  **解码后的值**，不保留 `U&` 原书写（与 `pg_query` 检出结果一致）；因此
  canonical 输出解码后的普通字符串/标识符（`SELECT U&'d\0061t\+000061'` →
  `SELECT 'data'`；`SELECT U&"d\0061t\+000061"` → `SELECT data`；自定义
  `UESCAPE` 同样解码；`U&` 原文形态仅在语料/测试输入侧验证）。若要保留字面
  书写需加偏离 parsenodes 的额外字段，故不采用。
- **TEMP/UNLOGGED CTAS 与 VIEW**：重新核对 REL_16_16 `gram.y`：
  `ViewStmt: CREATE OptTemp VIEW …`（及 `OR REPLACE`、`RECURSIVE` 两族）
  确实存在——第十四片「上游无 TEMP VIEW」前提有误，本片转正。`OptTemp`
  （`'p'/'t'/'u'`）直落 `ViewStmt.view.relpersistence`（`create view_stmt` /
  `recursive_view_stmt` 帧槽 helper）；`CreateAsStmt: CREATE OptTemp TABLE
  … AS SelectStmt` 走新 `actions::create_table_as` 落
  `IntoClause.rel.relpersistence`；`CREATE OptTemp TABLE … AS EXECUTE` 的
  `execute_ctas` 同步放行并落同一字段。canonical unparse 在 CREATE 与
  TABLE/VIEW/RECURSIVE VIEW 之间输出 `TEMP`/`UNLOGGED`（`TEMPORARY`/
  `LOCAL TEMP`/`GLOBAL TEMP` 归一 `TEMP`）；`CREATE TEMP/UNLOGGED VIEW`、
  `CREATE TEMP|UNLOGGED TABLE … AS SELECT|EXECUTE`、TEMP RECURSIVE VIEW 全部
  往返同构。MatView 仍按 `OptNoLog` 只接受 `UNLOGGED`/永久；`CREATE VIEW IF
  NOT EXISTS`、`WITH CHECK OPTION` 维持原精确拒绝。
- **块注释嵌套 + 切分器修复**：`PgLexer::scan_comment_body` 补 `xc_depth`
  （scan.l `<xc>{xcstart}` +1、`{xcstop}` 深度 0 结束否则 −1；`/* a /* b */
  c */` 是一个注释），修此前实现与 scan.l 不一致的非嵌套行为并更新
  `tests/pg_token_diff.rs`。`scripts/regress-sample.sh` 的 `split_statements`
  改为块注释状态机（跨行保持嵌套深度、忽略引号内 `/*`、注释期间不切分），
  并新增 `OUT`（临时输出路径）与 `SQLDIR`（离线本地 regress sql，跳过 curl）
  覆盖入口，默认输出路径不变。离线以本地 PG16 regress 文件运行至
  `/tmp/pg_regress_sample_temp.json`（非 committed 快照）：2,317 条，comments
  文件由旧切分 10 行收敛为 5 行（块注释切分伪影消失、comments 0 gap）；
  严格判定缺口 62 条按文件为 arrays 4 / insert 3 / join 1 / strings 24 /
  update 30（其中 13 条 U& + 8 条 E'' 是词法拒绝且文案对齐 PG，因 psql 消息
  不含 `syntax error at character` 被样本口径计入 exec-error 缺口；29 条
  update 为 `:show_data;`/`:init_range_parted;` psql 元命令切分残留；其余为
  已知显式拒绝面如 DROP TYPE / WITH (fillfactor) / WITH CHECK OPTION），
  硬错位 0；valid U&/DEFAULT/indirection/TEMP 全部双接受。committed
  `tests/corpus/pg_regress_sample.json` 按约束未改（样本条数变化属预期，
  由 orchestrator 重生成）。
- **动作辅助 / 帧槽 / unparse**：`actions.rs` 新增 `set_to_default`、
  `res_target_column`、`create_table_as`、`view_stmt`，`recursive_view_stmt`
  增加 `persistence_slot`，`execute_ctas` 去掉 TEMP 拒绝；grammar 动作全部
  一行 helper/透传，`yyparse` 帧保持 PA9 恒定（`tests/pg_dml_lex_pa8_roundtrip.rs`
  的 `select`/`dml_lex` 栈探针在 64 KiB 通过；默认 2 MiB 线程栈照常，无
  `RUST_MIN_STACK`）。`unparse.rs`：`expr_bare` 加 `SetToDefault → DEFAULT`、
  `target_column_sql` 复用 indirection 渲染、`insert_sql`/`update_assignments_sql`
  放行目标 indirection、`view_sql`/`create_table_as_sql` 输出持久性前缀、
  `node_kind` 加 `SetToDefault`。AST 仅新增 `SetToDefault` 一个 Box 节点族，
  `Node` 216 B / `CoreYySType` 496 B 不变。
- **验收**：新增 `tests/pg_dml_lex_pa8_roundtrip.rs`（14 用例 + 1 ignored
  栈探针：DEFAULT VALUES/UPDATE/行赋值/SELECT；INSERT/UPDATE 目标下标·切片·
  字段链·混合链与行赋值；U& 默认/自定义 UESCAPE、`\\`/`\+XXXXXX`/代理对、
  UIDENT 解码与 63 字节截断；TEMP/UNLOGGED CTAS、CTAS-EXECUTE、VIEW/
  RECURSIVE VIEW；非法 U& 转义/代理对/非法 UESCAPE 字符/E'' 非法 Unicode
  错误与精确 span；畸形目标与 `improper use of "*"` span）；既有 7 个测试
  文件更新旧拒绝断言为转正形态（`pg_token_diff` U& 期望改解码后 SCONST/
  IDENT、注释嵌套期望更新；`pg_ddl_rest_roundtrip`/`pg_ddl_advanced_
  roundtrip`/`pg_dml_roundtrip`/`pg_expr_pa8_roundtrip`/`pg_dml_utility_
  pa8_roundtrip`/`pg_utility_txn_roundtrip`）；语料 +42 条（1,717 → 1,759），
  2 条旧 gap 转 checked，checked 1,675 → **1,719**，gaps 42 → **40**；
  `parser_gen.rs` 147,598 → **147,495 行**，sha256 `bf17f162…` →
  **`d7cb91d4…`**，`TODO(adapt)` 维持 **0**（`yyerror(` 331 → **320**），
  `scripts/regen.sh --check pg` 字节一致；全量门禁
  `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
  --no-fail-fast'` 79 套件全绿（842 通过 / 0 失败 / 14 ignored）。

## 4.34 片 34：regress 缺口收口（DROP TYPE/DOMAIN · 表级 WITH reloptions · VIEW CHECK OPTION，PA8，2026-12-15）

第三十四片按 2026-12-15 regress 快照缺口画像收口三个真实语法面；无
`TODO(adapt)` 桩增量（维持 **0**），8 条旧拒绝臂转直译。

- **`DROP TYPE` / `DROP DOMAIN`**：核对 REL_16_16 `gram.y`，四臂
  `DropStmt: DROP TYPE_P [IF_P EXISTS] type_name_list opt_drop_behavior`
  与 `DROP DOMAIN_P …` 的 `objects = $type_name_list`（元素是 `TypeName`，
  与 `any_name_list` 的 `List<String>` 形状不同），`removeType =
  OBJECT_TYPE | OBJECT_DOMAIN`。新增 `actions::drop_stmt(&mut frame,
  remove_type, objects_slot, behavior_slot, missing_ok, concurrent)` 帧槽
  helper 并替换四臂的旧 `yyerror + YYERROR`；`type_name_list` 既有
  `list1_typnam`/`list_push_typnam` 产物直接落 `DropStmt.objects`。canonical
  `DROP TYPE [IF EXISTS] name[, …] [CASCADE]` / `DROP DOMAIN …`（`RESTRICT`
  默认省略；`objects` 的 `Node::TypeName` 走 `type_sql`，支持 schema 限定、
  数组/typmod 等 `Typename` 既有形态）。
- **表级 `WITH (reloptions)`**：表级规则的实际产生式是
  `OptWith: WITH reloptions | WITHOUT OIDS | %empty`（不是共享的
  `opt_reloptions`）；`CreateStmt` 五臂与 `create_as_target`（CTAS）共享
  该规则。`OptWith` 的 WITH 臂改为 `$$ = $2`，复用片 21
  `reloptions`/`reloption_elem` 管线落 `CreateStmt.options` /
  `IntoClause.options`（`DefElem` 列表，`toast.*` 命名空间经
  `makeDefElemExtended` 同形）。canonical 在 `USING am` 之后、
  `ON COMMIT`/`TABLESPACE` 之前输出 `WITH (k = v, …)`；CTAS 目标同位置
  （`CREATE TABLE t WITH (…) AS SELECT …`）。**`opt_reloptions` 维持原
  拒绝**（INDEX/MATERIALIZED VIEW/VIEW/CREATE TABLESPACE 的 WITH 不在本片
  面内），约束级 `opt_definition` 的 WITH 仍由各约束动作按上游同文案
  拒绝；`ALTER TABLE … SET|RESET (…)` 已由第三十二片转正（复核无遗漏）。
- **`CREATE VIEW … WITH CHECK OPTION`**：`opt_check_option` 四臂直译
  `ViewCheckOption`（上游枚举顺序 `NO_CHECK_OPTION = 0`、
  `LOCAL_CHECK_OPTION = 1`、`CASCADED_CHECK_OPTION = 2`；旧规则占位的
  1/2 反向值一并修正）。`actions::view_stmt` 增 `opts_slot`/`check_slot`，
  `ViewStmt.options`/`withCheckOption` 落位；canonical 对 CASCADED（含
  裸 `WITH CHECK OPTION` 与 `WITH CASCADED CHECK OPTION`）输出
  `WITH CHECK OPTION`，对 LOCAL 输出 `WITH LOCAL CHECK OPTION`。
  recursive 视图两臂改由 `recursive_view_stmt` 返回 `Err`，动作侧用
  `@opt_check_option` span 报上游专属文案
  `WITH CHECK OPTION not supported on recursive views`。regress 的
  `CREATE VIEW upview AS SELECT * FROM range_parted WHERE (select c > c1
  FROM mintab) WITH CHECK OPTION` 诊断结论：拒因仅为 `opt_check_option`
  规则门，`WHERE (subquery)` 形态本就由既有 `SubLink` 路径支持——转正后
  全句往返同构。
- **`prepare foo(bool)`（join 1 条）诊断**：快照语句是**完整**的多行
  PREPARE（180 字节，含结尾 `));`），不是切分碎片；把参数引用 `$1` 替换为
  `TRUE` 后 `PREPARE foo(bool) AS SELECT … LEFT JOIN … EXISTS (…)` 可完整
  解析并 canonical 往返。残留拒因是 `$1` 的 `c_expr: PARAM opt_indirection`
  （`ParamRef` 未建模）显式拒绝，属既有 shift 面而非 PREPARE/样本切分
  问题；`join/1` 缺口保留待后续片处理。
- **验收**：新增 `tests/pg_drop_rest_pa8_roundtrip.rs`（7 用例 + 1 ignored
  栈探针，覆盖 DROP TYPE/DOMAIN 各形态、表级/CTAS/OF/PARTITION WITH、
  bare/cascaded/local CHECK OPTION、regress WHERE 子查询视图、负例 span
  与保留拒绝面）；既有 `pg_ddl_*`/`pg_types`/`pg_final32`/`pg_objects_final`/
  `pg_dml_utility` 旧拒绝断言改为转正形态。语料 +15 条（1,759 → 1,774），
  2 条旧 gap 转 checked，checked 1,719 → **1,736**，gaps 40 → **38**；
  临时 regress 副本实测缺口 65 → **56**（−9）、硬错位 0。`parser_gen.rs`
  147,495 → **147,498 行**，sha256 `d7cb91d4…` → **`febecca0…`**，
  `TODO(adapt)` 维持 **0**（`yyerror(` 320 → **314**：移除 8 条旧拒绝臂、
  新增 recursive 专属文案 2 条），`scripts/regen.sh --check pg` 字节一致；
  全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p
  dendro-parse --no-fail-fast'` **80 套件全绿（849 通过 / 0 失败 / 15
  ignored）**；PA9 帧恒定 64 KiB（`drop_rest` 探针 + select/dml_lex 复跑
  `PROBE_KB=64` 全过，默认 2 MiB 线程栈照常、无 `RUST_MIN_STACK`）。

## 4.35 片 35：`$N` 参数引用 `ParamRef`（PA8 regress 真缺口补漏，2026-12-15）

片 34 后对 56 条 regress 缺口做逐条严谨再分类，发现其中 1 条为**真语法
缺口**（此前归入"碎片"误判）：`prepare foo(bool) as … and $1`——追根为
`c_expr: PARAM opt_indirection` 臂仍是未译拒绝桩（`c_expr form is not
supported`），**`$N` 参数引用整个未支持**（任何语境 `SELECT $1` 均拒）。
本片直译该臂：

- AST：新增 `ParamRef{number: i32, location: @1}`（`primnodes.h` 镜像）+
  `Node::ParamRef(Box<ParamRef>)`；
- 动作：`makeNode(ParamRef); p->number = $1; p->location = @1;` + 可选
  `$2` indirection 经既有 `expr_with_indirection`（`check_indirection`
  同路）包装为 `A_Indirection`——`$1[1]`/`$1[1:2]`/`$1.x`/`$1.*` 全通；
- unparse：`expr_bare` 渲染 `$N`（`node_kind`/`node_location` 同步）；
  canonical：`$N` 原样，带 indirection 的 arg 因非 ColumnRef/SubLink
  按既有规则补括号（`SELECT $1[1]` → canonical `SELECT ($1)[1]`）；
- 验证：`SELECT $1`/`$1 + 1`/`WHERE a = $1`/`$12`/`COALESCE($1,false)`/
  EXISTS 子查询内 `$1`/`PREPARE foo (BOOL) AS … and $1`（regress #3 原句）
  全通；`SELECT $` 语法错误带 span。

生成物：`parser_gen.rs` 147,498 → 147,512 行，sha256 `febecca0…` →
`d5cd8884…`（`TODO(adapt)` 维持 0，`yyerror(` 314 不变——本臂无拒绝臂改写）；
`scripts/regen.sh --check pg` 字节一致。语料 1,774 → **1,785 条**
（checked 1,736 → **1,747**，gaps 38 不变）；**regress 缺口 56 → 55
（真语法缺口 1 → 0）**。新增 golden `tests/pg_paramref_pa8_roundtrip.rs`
（6 用例 + 1 栈探针）。PA9 帧恒定 64 KiB（`PROBE_CASE=paramref`）。
全量门禁 **81 套件全绿**（8G 内存上限纪律）。

## 4.36 对齐机制升级：SQLSTATE/LOCATION 分类 + 双拒绝通过 + 错误消息对齐（2026-12-15）

**旧机制缺陷**：分类器用 psql 错误文本正则 `syntax error at character` 判
syntax-error——漏掉词法错误与 gram.y 动作拒绝（消息无该后缀），它们被归入
exec-error；于是"PG 拒绝 + 本仓拒绝"的双拒绝被账面记成"缺口"。

**新机制**（`scripts/pg-oracle.sh` / `scripts/regress-sample.sh`）：
psql `-v VERBOSITY=verbose`，从 stderr 提取 `ERROR: <sqlstate>: <message>` 与
`LOCATION: <fn>, <file>:<line>`，快照新增 `sqlstate` / `location` 字段：
- `syntax-error` = raw parser/lexer 阶段拒绝：`LOCATION` 文件 ∈
  {`scan.l`, `gram.y`, `parser.c`} 且非 `plpgsql_yyerror`（**不论
  SQLSTATE**——gram.y 动作拒绝也用 0A000/42939 等码，如 `MATCH PARTIAL
  not yet implemented`、`CREATE ASSERTION is not yet implemented`、
  `role name "public" is reserved`）；
- `analyze-error` = 其余 SQLSTATE 42601（分析期/utility 语义校验，raw 语法
  有效，如 `WITH query is not recursive`、`views cannot be unlogged`、
  `DEFAULT is not allowed in this context`）；
- `exec-error` = 其他 ERROR（含 plpgsql 体编译错误 `plpgsql_yyerror`、
  运行期）；`ok` = 语法有效且执行成功。

**对齐判定**（`tests/pg_oracle_align.rs` / `tests/regress_align.rs`）：
1. 本仓接受 + PG `syntax-error` → 硬错位失败；
2. **PG `syntax-error` + 本仓拒绝 = 通过（双拒绝）**，并做**错误消息对齐**：
   PG 核心消息（剥 ` at or near …`/` at character N`/` near …` 后缀）须被本仓
   message 包含（大小写不敏感；`syntax error` 泛型前缀豁免计 `generic`）；
   非泛型消息不匹配 = 测试失败；
3. `analyze-error`：本仓接受为正常（raw 语法有效）；拒绝仅计统计；
4. 其余本仓拒绝计入缺口（raw 语法有效但未覆盖）。

**机制暴露并修复的两处上游对齐问题**：
- `CREATE ASSERTION`：片 31 曾按 PA8 翻成 AST 镜像，但上游 gram.y 自身
  ereport(0A000) `CREATE ASSERTION is not yet implemented`——恢复同文案拒绝
  （`CreateAssertionStmt` 子规则 + `stmt:` 臂；golden 负例化、语料 2 行
  移入 gaps）；`create_assertion` 辅助撤销使用。
- `MATCH PARTIAL` 拒绝消息对齐上游原文 `MATCH PARTIAL not yet implemented`
  （旧为 `MATCH PARTIAL is not supported`）。

**终态**：
- regress 2,516 条：双接受 2,455 · **双拒绝(raw syntax) 55 [消息对齐
  exact 55 / generic 0 / mismatch 0]** · 分析层拒绝面 6（本仓接受 6）·
  **本仓缺口 0** · 硬错位 0；
- oracle 1,785 条：双接受 1,730 · 双拒绝(raw syntax) 29 [exact 22 /
  generic 7 / mismatch 0] · 分析层拒绝面 15（本仓接受 15）· 本仓缺口 11
  （exec 层拒绝面 9 + PG ok 2——均为既有显式拒绝面：VARIADIC/命名实参/
  ALTER COLUMN TYPE COLLATE 无下标形态? 见 audit）· 硬错位 0；
- 语料 1,785 条（checked 1,745 + gaps 40；`CREATE ASSERTION` 2 行入 gaps）
  · `parser_gen.rs` 147,511 行 sha `7086634e…` · `TODO(adapt)` 维持 0。

## 4.37 片 36：oracle 缺口 11 条逐族转正（函数调用扩展 / IDENTITY 选项 / SECURITY LABEL / DROP RULE / storage params / ALTER EXTENSION，PA8，2026-12-15）

片 35.5 的 oracle 快照剩余 11 条「PG raw 语法有效但本仓拒绝」缺口，本片
按 PA8 规则（PG raw 语法接受 ⇒ 本仓接受）逐族转正，`TODO(adapt)` 维持 0：

- **函数调用扩展（3 条）**：
  - `func_application: func_name '(' VARIADIC func_arg_expr opt_sort_clause
    ')'` 与 `… ',' VARIADIC func_arg_expr …` 两臂直译：
    `FuncCall{func_variadic: true, args: list_make1($4) / lappend($3, $6),
    agg_order: $5/$7}`（helper `func_call_variadic_first/rest`）；
  - `func_arg_expr: param_name COLON_EQUALS a_expr | param_name
    EQUALS_GREATER a_expr` 两臂直译：新增 `NamedArgExpr{arg, name,
    argnumber: -1, location: @1}` + `Node::NamedArgExpr(Box<NamedArgExpr>)`
    （helper `named_arg_expr`）；`func_expr` 既有 VARIADIC 冲突检查
    （`cannot use VARIADIC with WITHIN GROUP`）自然生效；通用类型修饰符
    字面量 `func_name '(' func_arg_list opt_sort_clause ')' Sconst` 补上游
    同文案拒绝 `type modifier cannot have parameter name`
    （零宽锚 `arg->location`）/`type modifier cannot have ORDER BY`（`@4`）；
  - `opt_collate_clause: COLLATE any_name` 共享规则改直译
    `CollateClause{arg: NULL→Node::Empty, collname: $2, location: @1}`
    （helper `collate_clause`），解除对全部 3 个消费面的误拦：
    `TableFuncElement`（函数表列定义表 `AS (a type COLLATE c)`、`CREATE TYPE
    AS (…)`、`ALTER TYPE ADD ATTRIBUTE`）落 `ColumnDef.coll_clause`；
    `ALTER TABLE … ALTER COLUMN TYPE typename COLLATE c [USING …]` 与
    `ALTER TYPE … ALTER ATTRIBUTE … TYPE typename COLLATE c` 同落
    `ColumnDef.coll_clause`（上游语法位置：`TYPE` 后、`USING`/`CASCADE`
    前）。
  - canonical：VARIADIC 渲染在末位实参前（`f(VARIADIC x)` /
    `f(a, VARIADIC b)`）；命名实参统一 `name => value`（`:=` 与 `=>` 同
    AST，`FuncName` 引号口径）；`COLLATE c` 按既有排序规则渲染（引用形态
    `"C"` 经词法器 downcase 归 `c`）；`ALTER COLUMN TYPE`/`ALTER ATTRIBUTE`
    的 COLLATE 渲染在类型后、`USING`/`CASCADE` 前。
- **IDENTITY 序列选项（1 条）**：
  `OptParenthesizedSeqOptList: '(' SeqOptList ')'` 直译 `$$ = $2`（去拒绝）；
  `ColConstraintElem: GENERATED generated_when AS IDENTITY_P
  OptParenthesizedSeqOptList` 落 `Constraint.options`（helper
  `identity_constraint`，复用片 20 `SeqOptElem` 的 `DefElem` 列表）；
  `ALTER TABLE … ADD GENERATED … AS IDENTITY (…)` 既有 helper 同步生效。
  canonical：`GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY (START 1 INCREMENT
  2 NO MINVALUE MAXVALUE 100 CACHE 5 CYCLE)`（`START WITH`/`INCREMENT BY`
  归一短形）；`ALTER TABLE … ADD GENERATED … AS IDENTITY (…)` 同面。
- **SECURITY LABEL 可达对象补齐（3 条 + 同族审计）**：
  复核 REL_16_16 `SecLabelStmt` 语法可达集（`object_type_any_name` ×13 +
  `COLUMN` + `object_type_name` ×12 + `TYPE`/`DOMAIN`/函数族/`LARGE
  OBJECT`），补齐 `sec_label` 白名单遗漏的 6 个对象：
  `OBJECT_EXTENSION` / `OBJECT_FOREIGN_TABLE` / `OBJECT_SUBSCRIPTION`（3 条
  oracle 缺口）与同族可达的 `OBJECT_CONVERSION` / `OBJECT_STATISTIC_EXT` /
  `OBJECT_PUBLICATION`；`sec_label` 仅对语法不可达的未知对象保留防御拒绝。
  canonical 按对象形状还原：any_name 族（`FOREIGN TABLE`/`CONVERSION`/
  `STATISTICS`）与裸名族（`EXTENSION`/`PUBLICATION`/`SUBSCRIPTION`）。
- **DROP RULE（1 条）**：
  `DROP object_type_name_on_any_name … ON any_name` 两门（含 `IF EXISTS`）
  扩容 `ObjectType::Rule`（门文案更新为 `only DROP TRIGGER/POLICY/RULE is
  supported for table-attached object types`）；复用 `drop_on_any_name`
  构造 `DropStmt{remove_type: OBJECT_RULE, objects:
  [List(表名段…, 规则名)], behavior}`；canonical `DROP RULE [IF EXISTS]
  r ON tbl [CASCADE]`（`RESTRICT` 省略）。
- **storage parameters 两处 + 共享面审计（2 条）**：
  - `opt_reloptions: WITH reloptions` 直译 `$$ = $2`；共享消费面全部接通：
    `CREATE TABLESPACE … LOCATION 'p' WITH (…)`（`CreateTableSpaceStmt.options`）、
    `CREATE INDEX … WITH (…)`（`IndexStmt.options`，canonical 位于
    `NULLS NOT DISTINCT` 后、`TABLESPACE`/`WHERE` 前）、`CREATE VIEW …
    WITH (…)`（`ViewStmt.options`）、`CREATE MATERIALIZED VIEW … WITH (…)`
    （`IntoClause.options`）；
  - 约束级 `opt_definition` 五臂守门移除（列级 `UNIQUE`/`PRIMARY KEY` +
    表级 `UNIQUE`/`PRIMARY KEY`/`EXCLUDE`），`Constraint.options` 直落
    `DefElem` 列表（列级 helper `column_constraint_unique_pk` 同时按上游
    填 `indexspace`）；canonical 在约束尾部、`USING INDEX TABLESPACE`
    前渲染 `WITH (…)`；`EXCLUDE` 在排除元素表后、`USING INDEX TABLESPACE`/
    `WHERE` 前渲染；
  - 同步放开 `AlterTableCmd::AddIdentity` 的 `c.options` 渲染（原守门）。
- **ALTER EXTENSION 冷对象（1 条）**：
  `alter_extension_contents_build` 移除对 `OBJECT_FOREIGN_TABLE`/
  `OBJECT_CONVERSION` 的精确拒绝（仅 `Unknown` 防御拒绝保留）；
  `object_type_any_name` 两臂 `ADD|DROP FOREIGN TABLE|CONVERSION any_name`
  直译落 `AlterExtensionContentsStmt{object: Node::List(any_name)}`；
  canonical 补 `FOREIGN TABLE`/`CONVERSION` 关键字与 any_name 渲染；同族
  其余 13 形态已支持，无其他精确拒绝误拦 PG raw 接受面。
- **保留拒绝 / 不静默**：未知对象类型防御分支、`DROP CONVERSION`（属
  DropStmt 另一门，非本片目标）、`CREATE INDEX IF NOT EXISTS`? 等既有
  显式拒绝维持原样；`TODO(adapt)` = 0，无新增静默桩，无静默丢标志。
- **验证**：新增 `tests/pg_oracle_gaps_pa8_roundtrip.rs`（9 用例 + 1 ignored
  栈探针：11 条原句、各族正例/负例 span、AST 形状、canonical unparse、
  `PROBE_CASE=oracle_gaps PROBE_KB=64`）；12 个既有 golden 测试的旧拒绝
  断言改为正例或更新到仍拒绝面；语料新增 33 条 canonical 形态 →
  **1,818 条（checked 1,789 + gaps 29）**（11 条旧 gap 自动转 checked，
  oracle 缺口 11 → 0、硬错位 0）；`parser_gen.rs` 147,511 → **147,453
  行**，sha256 `7086634e…` → **`6f58182110fab90795546cbf02128e4a1de6baf0e1f448faa99ad3fc945ed6f9`**，
  `TODO(adapt)` 0，`yyerror(` 315 → 302；`scripts/regen.sh --check pg`
  字节一致；全量门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo
  test -p dendro-parse --no-fail-fast'` 83 个测试目标（82 套件 + doc-tests）
  全绿（867 通过 / 0 失败 / 17 ignored）；PA9 帧恒定 64 KiB。

## 5. 覆盖账本（2026-12-15 第三十六片）

生成器统计：上游规则 3,285 条（含 `$accept`）；`parser_gen.rs` **147,453 行**，
sha256 `6f58182110fab90795546cbf02128e4a1de6baf0e1f448faa99ad3fc945ed6f9`
（上一片 147,511 行 sha `7086634e…`；片 34 为 147,498 行 sha `febecca0…`；
PA9 后基线 147,438 行 sha `1182d0b6…`）；`yyerror(` **302**
（第三十六片移除 14 条旧拒绝臂：VARIADIC ×2、命名实参 ×2、
`opt_collate_clause` ×2、IDENTITY 序列选项 ×2、`opt_reloptions` ×1、
约束级 `WITH` 守门 ×5；新增 1 条 `type modifier cannot have parameter
name` 上游同文案拒绝；净 −13）；其中 **0 条 `TODO(adapt)` 桩**（第三十二片
66 → 0，维持 0）；可达静默桩维持 **0**（PA8「无静默桩」契约）。
第三十六片无 TODO 桩转正；14 条旧拒绝臂转直译 + DROP on_any_name 门文案
扩容 RULE；语料 1,785 → **1,818 条**（+33 全部 checked），checked 1,745 →
**1,789**，gaps 40 → **29**（11 条旧 gap 转 checked）；oracle 1,785 条：
双接受 1,730 → **1,741**、双拒绝 29（exact 22 / generic 7 / mismatch 0）、
分析层 15（接受 15）、**本仓缺口 11 → 0**、硬错位 0；regress 2,516 条维持
双接受 2,455 / 双拒绝 55（exact 55）/ 分析层 6（接受 6）/ 缺口 0 / 硬错位 0
（committed 快照未改，orchestrator 重生成）。
（上一片记录：第三十四片 DROP TYPE/DOMAIN + 表级 `OptWith` + VIEW CHECK
OPTION：parser_gen 147,495 → 147,498 行 sha `d7cb91d4…` → `febecca0…`，
`yyerror(` 320 → 314，语料 1,759 → 1,774 条 checked 1,719 → 1,736 gaps
40 → 38；第三十五片 `ParamRef`：147,498 → 147,511 行 sha `7086634e…`，
语料 1,785 条 checked 1,745 gaps 40。）
第三十一片改写 **72 条桩转正 + 1 条拒绝臂移除（`table_ref` TABLESAMPLE）+ 10 条
`stmt:` 门改节点门**（逐臂要点见 §4.31；分族对账——COMMENT ON 族 25：
CommentStmt 18/object_type_any_name ×2/object_type_name_on_any_name ×1/
type_name_list ×2/comment_text ×2；DropRoleStmt 6；DOMAIN 族 8：
CreateDomainStmt 1/AlterDomainStmt 7；LANGUAGE 族 10：CreatePLangStmt 2/
opt_trusted 2/opt_inline_handler 2/validator_clause 2/opt_validator 2；
EXTENSION 族 8：CreateExtensionStmt 2/create_extension_opt_list 2/
create_extension_opt_item 4；CreateForeignTableStmt 4；AlterGroupStmt 1；
CreateAssertionStmt 1；AlterTypeStmt 1 + AlterObjectDependsStmt 5；
tablesample_clause 1 + opt_repeatable_clause 2）。
本片清零 **66 条 `TODO(adapt)` 桩 + 4 条旧拒绝臂**（逐臂要点见 §4.32；
分族对账——XMLTABLE 17 臂：xmltable 2/xmltable_column_list 2/
xmltable_column_el 3/xmltable_column_option_list 2/
xmltable_column_option_el 4/xml_namespace_list 2/xml_namespace_el 2；
ALTER TABLE `alter_table_cmd` 25 臂（23 个新 subtype）；`AlterTableStmt` 14
臂（SEQUENCE/VIEW/MATERIALIZED VIEW/FOREIGN TABLE 8 + ALL IN TABLESPACE 6
→ `AlterTableMoveAllStmt`）；`CreateConversionStmt` 1 臂；内部 parser mode
9 臂（parse_toplevel 5 + PLpgSQL_Expr 1 + PLAssignStmt 1 + plassign_target
2）转显式拒绝；另 `table_ref` XMLTABLE 2 臂与 `column_compression` 2 臂
由拒绝转直译）。
（上一片记录：片 29.5 仅堆化改写，零新增；第二十九片 **93 条由
`TODO(adapt)` 桩转正**（DATABASE 族 15：`CreatedbStmt`/
`createdb_opt_list`/`createdb_opt_items`/`createdb_opt_item` ×3/
`createdb_opt_name` ×7；ALTER/DROP DATABASE 族 10：`AlterDatabaseStmt`
×4/`AlterDatabaseSetStmt`/`DropdbStmt` ×4；drop_option 族 3：
`drop_option_list` ×2/`drop_option`；TABLESPACE 族 7：
`CreateTableSpaceStmt`/`OptTableSpaceOwner` ×2/`DropTableSpaceStmt` ×2/
`AlterTblSpcStmt` ×2；STATISTICS 族 9：`CreateStatsStmt` ×2/
`stats_params` ×2/`stats_param` ×3/`AlterStatsStmt` ×2（+ 共享臂
`object_type_any_name` STATISTICS 转正）；维护族 19：`CLUSTER` ×4/
`cluster_index_specification` ×2/`ReindexStmt` ×3/`reindex_target_
relation` ×2/`reindex_target_all` ×2/`opt_reindex_option_list` ×2/
`CheckPointStmt`/`LoadStmt`/`file_name`/`AlterSystemStmt` ×2）；
（第二十九片 93 条桩转正分族对账：generic option 族 12：
`generic_option_list` ×2/`alter_generic_options`/
`alter_generic_option_list` ×2/`alter_generic_option_elem` ×4/
`generic_option_elem`/`generic_option_name`/`generic_option_arg`；
FDW 族 11：`CreateFdwStmt`/`fdw_option` ×4/`fdw_options` ×2/
`opt_fdw_options` ×2/`AlterFdwStmt` ×2；SERVER 族 11：
`CreateForeignServerStmt` ×2/`opt_type` ×2/`foreign_server_version` ×2/
`opt_foreign_server_version` ×2/`AlterForeignServerStmt` ×3；
USER MAPPING 族 5：`CreateUserMappingStmt` ×2/`AlterUserMappingStmt`/
`DropUserMappingStmt` ×2；IMPORT FOREIGN SCHEMA 族 5：
`ImportForeignSchemaStmt`/`import_qualification_type` ×2/
`import_qualification` ×2；SUBSCRIPTION 族 12：`CreateSubscriptionStmt`/
`AlterSubscriptionStmt` ×9/`DropSubscriptionStmt` ×2；PUBLICATION 族 16：
`CreatePublicationStmt` ×3/`PublicationObjSpec` ×7/`pub_obj_list` ×2/
`AlterPublicationStmt` ×4；ALTER EXTENSION 族 17：`AlterExtensionStmt`/
`alter_extension_opt_list` ×2/`alter_extension_opt_item`/
`AlterExtensionContentsStmt` ×13；OWNED 族 2：`DropOwnedStmt`/
`ReassignOwnedStmt`；共享 2：`add_drop` ×2）。
（上一片记录：第二十七片 163 条桩转正 + 16 条既有臂改写——CREATE ROLE
族 25：`CreateRoleStmt`/`CreateUserStmt`/`CreateGroupStmt`
×3/`RoleId`/`OptRoleList` ×2/`AlterOptRoleList` ×2/`AlterOptRoleElem`
×9/`CreateOptRoleElem` ×6/`role_list` ×2；ALTER ROLE 族 10：
`AlterRoleStmt` ×2/`opt_in_database` ×2/`AlterRoleSetStmt` ×4/
`SetResetClause` ×2；GRANT 族 59：`GrantStmt`/`RevokeStmt` ×2/
`privileges` ×5/`privilege_list` ×2/`privilege` ×5/`privilege_target`
×21/`grantee_list` ×2/`grantee` ×2/`opt_grant_grant_option` ×2/
`GrantRoleStmt`/`RevokeRoleStmt` ×2/`grant_role_opt_list` ×2/
`grant_role_opt`/`grant_role_opt_value` ×3/`opt_granted_by` ×2/
`NumericOnly_list` ×2/`parameter_name_list` ×2/`parameter_name` ×2；
DefACL 族 15：`AlterDefaultPrivilegesStmt`/`DefACLOptionList` ×2/
`DefACLOption` ×3/`DefACLAction` ×3/`defacl_privilege_target` ×6；
POLICY 族 19：`CreatePolicyStmt`/`AlterPolicyStmt`/
`RowSecurityDefaultPermissive` ×2/`RowSecurityDefaultForCmd` ×2/
`RowSecurityDefaultToRole` ×2/`RowSecurityOptionalToRole` ×2/
`RowSecurityOptionalExpr` ×2/`RowSecurityOptionalWithCheck` ×2/
`row_security_cmd` ×5；SECURITY LABEL 族 14：`SecLabelStmt` ×10/
`opt_provider` ×2/`security_label` ×2；共享对象臂 17：
`object_type_name` ×5（passthrough/DATABASE/ROLE/SUBSCRIPTION/
TABLESPACE）/`object_type_any_name` ×6（MATERIALIZED VIEW/COLLATION/
TEXT SEARCH ×4）/`object_type_name_on_any_name` POLICY/
`drop_type_name` ×5（EXTENSION/PUBLICATION/FOREIGN DATA WRAPPER/
LANGUAGE/SERVER）；`RenameStmt` ROLE 三臂）：**16 条既有臂改写**
（`stmt:` 门 13 臂改节点门（CreateRoleStmt/CreateUserStmt/CreateGroupStmt/
AlterRoleStmt/AlterRoleSetStmt/GrantStmt/RevokeStmt/GrantRoleStmt/
RevokeRoleStmt/AlterDefaultPrivilegesStmt/CreatePolicyStmt/AlterPolicyStmt/
SecLabelStmt）+ `RenameStmt` 门文案扩 ROLE + `DropStmt` on_any_name 两门
由 `!= Trigger` 改 `matches!(Trigger | Policy)` 条件放行（文案扩
TRIGGER/POLICY））。
逐臂要点见 §4.26。

第二十五片（对照基线）：`parser_gen.rs` 59,790 行，
sha256 `3cbab9f5252e77fca1894349ee4f8857e11deb530b24aff6a9eb0749eada4767`；
生成规则动作臂 2,258 个（总 match 臂 2,388）；其中 **616 条仍是
`TODO(adapt)` 桩**（第二十四片后 695，该片 **−79**）；可达静默桩 **0**。
该片改写 **79 条桩转正 + 15 条既有臂改写**（CREATE TYPE 族 5 / COLLATION
族 5 / TS 族 11 / enum 族 10 / ALTER TYPE 族 7 / 身份列选项族 7 / ACCESS
METHOD 族 5 / OpClass 族 17 / OpFamily 族 7 / DROP 族 4 / `drop_type_name`
ACCESS METHOD ×1 + `stmt:` 门 11 臂 + `DefineStmt` 门纯节点化 +
`DropStmt` 两门扩 ACCESS METHOD）。

第二十四片（对照基线）：`parser_gen.rs` 59,707 行，
sha256 `fc5a6af684d78834bc9079a94fcd9b0fd2e2fed82a521ec89f4e3d78c5065539`；
生成规则动作臂 2,259 个（总 match 臂 2,384）；其中 **695 条仍是
`TODO(adapt)` 桩**（第二十三片后 841，该片 **−146**）；
`scripts/pg-stub-reach.py` 可达静默桩 **3 → 0**（`func_type` 族清零）。
该片改写约 **162 个动作臂**：146 条桩转正（`CreateFunctionStmt` 族 59 +
`AlterFunctionStmt` 5 + `RemoveFuncStmt` 12 + 聚合族 26 + 操作符族 19 +
CAST 族 9 + TRANSFORM 族 6）+ 16 条既有臂改写（`Typename` `SETOF` 拒绝臂
×3 转直译、`def_arg` ×2 改帧槽辅助、`stmt:` 门 10 臂放行 +
`stmt: DefineStmt` 门收窄）。逐臂要点见 §4.23。

第二十三片（对照基线）：`parser_gen.rs` 59,757 行，
sha256 `8dca66f90986fd251d2f64e103afbe7a7418f0442d66db03346583071129da84`；
生成动作臂 2,384 个（二十三片：8 条 `stmt:` 门臂改裸产生式触发 bison 默认
归并、新增 ~110 条已译产生式动作，生成 match 臂净 −3）；
其中 **841 条仍是 `TODO(adapt)` 桩**（第二十二片后 939，本片 −98）。
本片改写 **约 120 个动作臂**：**96 条由 `TODO(adapt)` 桩转正**
（MERGE 族 18：`MergeStmt`/`merge_when_list` ×2/`merge_when_clause` ×5/
`opt_merge_when_condition` ×2/`merge_update`/`merge_delete`/`merge_insert`
×5/`merge_values_clause`；TRUNCATE 族 4：`TruncateStmt`/`opt_restart_seqs`
×3；COPY 族 39：`CopyStmt` ×2/`copy_from` ×2/`opt_program` ×2/
`copy_file_name` ×3/`copy_options` ×2/`copy_opt_list` ×2/`copy_opt_item`
×13/`opt_binary` ×2/`copy_delimiter` ×2/`copy_generic_opt_list` ×2/
`copy_generic_opt_elem`/`copy_generic_opt_arg` ×5/
`copy_generic_opt_arg_list` ×2/`copy_generic_opt_arg_list_item`；
ConstraintsSet 族 5：`ConstraintsSetStmt`/`constraints_set_list` ×2/
`constraints_set_mode` ×2；`CallStmt`；DO 族 5：`DoStmt`/
`dostmt_opt_list` ×2/`dostmt_opt_item` ×2；物化视图族 6：
`CreateMatViewStmt` ×2/`create_mv_target`/`OptNoLog` ×2/
`RefreshMatViewStmt`；`ViewStmt` RECURSIVE 两臂 2；`CreateStmt` OF 两臂 2；
LIKE 族 14：`TableLikeClause`/`TableLikeOptionList` ×3/`TableLikeOption`
×10）+ **约 24 条已直译/拒绝臂改写**（`stmt:` 门 8 臂放行
（TRUNCATE/MERGE/COPY/SET CONSTRAINTS/DO/CALL/CreateMatViewStmt/
RefreshMatViewStmt）+ `CreateAsStmt`/`ViewStmt` 门注释与文案更新 +
`TableElement` 的 `TableLikeClause` 拒绝臂转直译 + `CreateStmt`
OF 桩门（`CREATE TABLE form is not supported`）退役 + `copy_stmt_*`
两臂补上游 PROGRAM/WHERE 校验）。逐臂要点见 §4.22。

第二十一片（对照基线）：生成物 59,741 行，sha256
`8a29d3378753e693ab552e0a4df7cd488cf290080b9ae92fd9ffe5ffdb32b96b`；
989 桩（−83）；改写 108 臂：**83 条由 `TODO(adapt)` 桩转正**
（分区族 14：`CreateStmt` `PARTITION OF` ×2/`part_params` ×2/`part_elem`
×3/`PartitionBoundSpec` ×4/`hash_partbound_elem`/`hash_partbound` ×2；
ALTER 分区 9：`partition_cmd` ×3/`index_partition_cmd`/
`AlterTableStmt` 的 TABLE-partition ×2 与 INDEX 族 ×3；TypedTable 族 8：
`columnOptions` ×2/`TypedTableElement` ×2/`TypedTableElementList` ×2/
`OptTypedTableElementList` ×2；EXCLUDE 元素族 6：`ExclusionConstraintList`
×2/`ExclusionConstraintElem` ×2/`OptWhereClause` ×2；opclass 参数族 13：
`reloptions`/`reloption_list` ×2/`reloption_elem` ×4/`def_arg` ×6；
ALTER 子命令 27：`DROP EXPRESSION` ×2/`VALIDATE CONSTRAINT`/
`DROP CONSTRAINT` ×2/`SET STORAGE`/`REPLICA IDENTITY`/`replica_identity`
×4/TRIGGER ×8/RULE ×4/RLS ×4；`RenameStmt` SEQUENCE|MATVIEW|INDEX ×6）+
**24 条已直译臂改写**（15 条拒绝臂转直译：`OptInherit`/`PartitionSpec`/
`table_access_method_clause`/`OnCommitOption` ×3/`OptTableSpace`/
`OptConsTableSpace`/`column_storage` ×2/`ExistingIndex`/`UNIQUE USING
INDEX`/`PRIMARY KEY USING INDEX`/EXCLUDE/`index_elem_options` opts 臂；
9 条翻译臂重写：`CreateStmt` 基础两臂改走帧槽辅助并落位 persistence/
accessMethod/tablespacename、`columnDef`/`opt_column_storage` 放行列级
`STORAGE`、`ConstraintAttributeSpec` 摘除 NOT VALID/NO INHERIT 笼统拒绝、
CHECK/UNIQUE/PRIMARY KEY/FOREIGN KEY 四臂改走 `processCASbits` 镜像
辅助）；另有 1 条 `stmt:` 门文案更新（`AlterTableStmt`）。
（`TransactionStmt`/`TransactionStmtLegacy`/transaction modes/`VariableSetStmt`
族/`VariableShowStmt`/`PrepareStmt`/`ExecuteStmt`（含 CTAS-EXECUTE ×2）/
`DeallocateStmt`/`VacuumStmt`/`AnalyzeStmt`/utility options/`vacuum_relation`
族/`ListenStmt`/`NotifyStmt`/`UnlistenStmt`/`DiscardStmt`/`ClosePortalStmt`/
`FetchStmt`/`fetch_args` ×16/`DeclareCursorStmt`/`cursor_options`/`opt_hold`/
`LockStmt`/`lock_type` ×8/`relation_expr_list`/序列族（`CreateSeqStmt`/
`AlterSeqStmt`/`SeqOptElem` ×16/`NumericOnly` ×4/`OptSeqOptList`/
`SeqOptList`）/`OptTemp` ×7/`CreateSchemaStmt`/`OptSchemaEltList`/`RoleSpec`/
`auth_ident`/`zone_value`/`var_name`/`var_value`/`var_list`/`opt_encoding`/
`iso_level`/`SignedIconst`/`type_list` ×2/`drop_type_name` SCHEMA）+
**2 条已直译臂改写**（`DropStmt` 前两臂放行清单扩 SEQUENCE，文案改
`only DROP TABLE/VIEW/INDEX/SEQUENCE is supported`）。另有 **90 条新
拒绝门臂**（`stmt:` 层，见 §4.19）。历史累计直译 464、显式拒绝 149
（第十三片口径）见 §5.1 / §5.1.1；各片增量列于 §5.1.2。
（另有 1,107 条规则上游无动作，走 bison 默认 `$$ = $1`，无需翻译；
关键字类别规则即属此类。）

### 5.1.1b 第二十一片改写与转正口径

本片 83 条转正 + 9 条改写的逐臂清单与语义要点见 §4.20；产生式族对账：

| 产生式族 | 转正/改写 | 翻译要点 |
|---|---|---|
| 分区族（`CreateStmt` PARTITION OF ×2/`part_params` ×2/`part_elem` ×3/`PartitionBoundSpec` ×4/`hash_partbound` 族 ×3；改写：`OptInherit`/`PartitionSpec`） | 14 转正 + 2 改写 | `PartitionSpec`/`PartitionElem`/`PartitionBoundSpec` mirror parsenodes；HASH bound 折叠 DefElem（上游同文案校验）；strategy 经 `parsePartitionStrategy` 镜像 |
| ALTER 分区（`partition_cmd` ×3/`index_partition_cmd`/`AlterTableStmt` TABLE-partition ×2 + INDEX 族 ×3） | 9 转正 | `AlterTableCmd.def = PartitionCmd`；`ALTER INDEX` 产出 `objtype = OBJECT_INDEX` 的 `AlterTableStmt` |
| TypedTable 族（`columnOptions` ×2/`TypedTableElement` ×2/`TypedTableElementList` ×2/`OptTypedTableElementList` ×2） | 8 转正 | `PARTITION OF` 列清单（typeName NULL 的 `ColumnDef` + `SplitColQualList` 镜像） |
| EXCLUDE 元素族（`ExclusionConstraintList` ×2/`ExclusionConstraintElem` ×2/`OptWhereClause` ×2；改写：EXCLUDE 臂） | 6 转正 + 1 改写 | `Constraint.exclusions` = `[IndexElem, List(opnames)]` 二元素 List；`where_clause`/`access_method`/`indexspace` 落位 |
| USING INDEX / TABLESPACE（改写：`ExistingIndex`/`UNIQUE USING INDEX`/`PRIMARY KEY USING INDEX`/`table_access_method_clause`/`OnCommitOption` ×3/`OptTableSpace`/`OptConsTableSpace`） | 8 改写 | `Constraint.indexname`/`indexspace`；`CreateStmt.accessMethod`/`tablespacename`/`oncommit` 落位 |
| opclass 参数族（`reloptions`/`reloption_list` ×2/`reloption_elem` ×4/`def_arg` ×6；改写：`index_elem_options` opts 臂） | 13 转正 + 1 改写 | `makeDefElem`/`makeDefElemExtended` 镜像；`IndexElem.opclassopts`；字符串实参 canonical 为字面量 |
| 列级 STORAGE（改写：`column_storage` ×2/`columnDef`/`opt_column_storage`） | 4 改写 | `ColumnDef.storageName`（`STORAGE DEFAULT` 归一 `"default"`） |
| ALTER 子命令（`DROP EXPRESSION` ×2/`VALIDATE CONSTRAINT`/`DROP CONSTRAINT` ×2/`SET STORAGE`/`REPLICA IDENTITY`/`replica_identity` ×4/TRIGGER ×8/RULE ×4/RLS ×4） | 27 转正 | 24 个新 `AlterTableType`；`ReplicaIdentityStmt` 载荷节点 |
| RENAME（`RenameStmt` SEQUENCE/MATVIEW/INDEX ×6） | 6 转正 | `ObjectType::MatView` 新增；`relationType` 与 `renameType` 同值（既有口径） |
| 约束属性（改写：`ConstraintAttributeSpec`/CHECK/UNIQUE/PRIMARY KEY/FOREIGN KEY + `CreateStmt` ×2） | 7 改写 | `processCASbits` 逐形态镜像；CHECK DEFERRABLE 文案修正为上游原文 |
| **合计** | **转正 83 + 改写 24**（另有 `stmt:` 门文案改 1、`create_as_target` 补 `tableSpaceName` 落位） | |历史累计直译 464、显式拒绝 149
（第十三片口径）见 §5.1 / §5.1.1；各片增量列于 §5.1.2。
（另有 1,107 条规则上游无动作，走 bison 默认 `$$ = $1`，无需翻译；
关键字类别规则即属此类。）

### 5.1 已翻译（464 + 第十四片 47 条 + 第十六片 45 条 + 第十七片 35 条 + 第十八片 68 条 + 第十九片 61 条 + 第二十片 240 条 + 第二十一片 83 条 + 第二十二片 50 条 + 第二十三片 96 条 + 第二十四片 146 条 + 第二十五片 79 条 + 第二十六片 70 条 + 第二十七片 163 条 + 第二十八片 64 条 + 第二十九片 93 条 + 第三十片 88 条 + 第三十一片 72 条 + 第三十二片 57 条 + 第三十三片 0 条 TODO + 第三十四片 8 条旧拒绝转直译 + 第三十六片 14 条旧拒绝转直译）

第三十四片无 TODO 桩转正（维持 0）；8 条旧拒绝臂转直译：`DropStmt` `TYPE`/`DOMAIN` ×4、`OptWith` ×1、`opt_check_option` ×3（recursive 视图专属文案 2 处新增 yyerror；`yyerror(` 净 320 → 314；语料 +15 条、checked 1,719 → 1,736、gaps 40 → 38）。

第三十三片无 TODO 桩转正（维持 0）；9 条旧拒绝/动作臂转直译：`a_expr: DEFAULT`、`insert_column_item`/`set_target` 的 indirection、`CreateAsStmt` ×2、`ViewStmt` 普通/递归 ×4（逐臂与词法要点见 §4.33；`Node::SetToDefault` Box 承载，未新增 union 成员，`Node` 216 B / `CoreYySType` 496 B 不变；另 lexer 补 U& 解码与块注释嵌套，`scripts/regress-sample.sh` 修块注释切分器；语料 +42 条、checked 1,675 → 1,719、gaps 42 → 40）。

第三十二片 57 条 `TODO(adapt)` 桩转直译 + 9 条内部 parser mode 桩转显式精确拒绝（逐臂要点见 §4.32；`%type <defelt> xmltable_column_option_el` → `<node>`，D-42；未新增 union 成员——4 个新增节点族全 Box，`Node` 216 B / `CoreYySType` 496 B 不变；`AlterTableType` +23 变体；另 4 条旧拒绝臂（`table_ref` XMLTABLE ×2、`column_compression` ×2）转直译 + 5 处门/动作原位改写；合计 `TODO(adapt)` 66 → 0；语料 +59 条、checked 1,614 → 1,675、gaps 44 → 42）。

第三十一片转正 72 桩（逐臂要点见 §4.31；`%type <str> comment_text` →
`<node>`、`%type <defelt> create_extension_opt_item` → `<node>`，D-42；
未新增 union 成员——10 个新增节点族全 Box，`Node` 216 B / `CoreYySType`
496 B 不变；`table_ref` TABLESAMPLE 拒绝臂移除 + 10 条 `stmt:` 门改节点门；
语料 +84 条、checked 1,525 → 1,614、gaps 49 → 44）。

第三十片转正 88 桩（RenameStmt 37 + AlterObjectSchemaStmt 27 +
AlterOwnerStmt 24；逐臂要点见 §4.30；AST 补 `RenameStmt.object`/
`behavior` 两字段与 `AlterObjectSchemaStmt`/`AlterOwnerStmt` 两节点族、
`ObjectType` 5 变体——`Node` 216 B / `CoreYySType` 496 B 不变；
`stmt:` 三门退役改直通；语料 +89 条 checked 1,436 → 1,525）。

第二十九片转正 93 桩（逐臂要点见 §4.28；分族对账见上文；
`%type <defelt> fdw_option/generic_option_elem/alter_generic_option_elem/
alter_extension_opt_item`、`%type <importqual> import_qualification`、
`%type <publicationobjectspec> PublicationObjSpec` 全部改走既有 `<node>`
通道，D-42 口径）。

第二十八片转正 64 桩（逐臂要点见 §4.27；`%type <defelt> createdb_opt_item
drop_option` / `%type <selem> stats_param` / `%type <rolespec>
OptTableSpaceOwner` → `<node>`，未新增 union 成员——`CoreYySType`
1,352 B / `Node` 216 B 不变；可达静默桩维持 0）：

- `CREATE DATABASE` + `createdb_opt_list`/`createdb_opt_items` ×4 +
  `createdb_opt_item` ×3 + `createdb_opt_name` ×7；
- `ALTER DATABASE` ×4（含 `AlterDatabaseRefreshCollStmt` 独立节点）+
  `AlterDatabaseSetStmt` + `DropdbStmt` ×4 + `drop_option_list`/
  `drop_option` ×3；
- `CREATE TABLESPACE` + `OptTableSpaceOwner` ×2 + `DropTableSpaceStmt`
  ×2 + `AlterTblSpcStmt` ×2；
- `CREATE STATISTICS` ×2 + `stats_params` ×2 + `stats_param` ×3 +
  `AlterStatsStmt` ×2 + `object_type_any_name` STATISTICS 臂（DROP
  STATISTICS 经既有 DropStmt 面转正）；
- `CLUSTER` ×4 + `cluster_index_specification` ×2 + `REINDEX` ×3 +
  `reindex_target_relation`/`reindex_target_all` ×4 +
  `opt_reindex_option_list` ×2 + `CheckPointStmt` + `LoadStmt` +
  `file_name` + `AlterSystemStmt` ×2。

第二十七片转正 163 桩（逐臂要点见 §4.26；`%type <rolespec> grantee
opt_granted_by` / `<accesspriv> privilege` / `<privtarget> privilege_target`
/ `<defelt> CreateOptRoleElem AlterOptRoleElem grant_role_opt DefACLOption`
→ `<node>`、`%type <ival> defacl_privilege_target` → `<objtype>`、
`%type <str> opt_provider security_label` → `<node>`，未新增 union
成员——`CoreYySType` 1,352 B / `Node` 216 B 不变；可达静默桩维持 0）：

- `CREATE ROLE/USER/GROUP` ×3 + `RoleId` + `OptRoleList`/
  `AlterOptRoleList` ×4 + `CreateOptRoleElem`/`AlterOptRoleElem` ×15 +
  `role_list` ×2（options = `DefElem` 列表，键名照录 `makeDefElem`）；
- `ALTER ROLE|USER` ×2 + `opt_in_database` ×2 + `AlterRoleSetStmt` ×4 +
  `SetResetClause` ×2 + `RenameStmt` ROLE 三臂；
- `GRANT/REVOKE` ×3 + `privileges` ×5 + `privilege_list` ×2 +
  `privilege` ×5 + `privilege_target` ×21 + `grantee_list`/`grantee` ×4 +
  `opt_grant_grant_option` ×2 + `opt_granted_by` ×2 + `NumericOnly_list`
  ×2 + `parameter_name_list`/`parameter_name` ×4；
- `GRANT/REVOKE role` ×4 + `grant_role_opt_list`/`grant_role_opt`/
  `grant_role_opt_value` ×6；
- `ALTER DEFAULT PRIVILEGES` + `DefACLOptionList`/`DefACLOption` ×5 +
  `DefACLAction` ×3 + `defacl_privilege_target` ×6；
- POLICY 族 19（`CreatePolicyStmt`/`AlterPolicyStmt` + `RowSecurity*`
  ×12 + `row_security_cmd` ×5）+ `DROP POLICY`（on_any_name POLICY 臂）；
- SECURITY LABEL 族 14（`SecLabelStmt` ×10 + `opt_provider`/
  `security_label` ×4）+ 共享对象臂 17（`object_type_name` ×5/
  `object_type_any_name` ×6/`drop_type_name` ×5）。

第二十五片转正 79 桩（逐臂要点见 §4.24；`%type <chr> am_type` → `<ival>`、
`%type <defelt> alter_identity_column_option` → `<node>`，未新增 union
成员——`CoreYySType` 1,352 B / `Node` 216 B 不变；可达静默桩维持 0）：

- `CREATE TYPE`：属性/壳两臂 → `DefineStmt{OBJECT_TYPE}`、
  `CompositeTypeStmt`、`CreateEnumStmt`（`opt_enum_val_list`/
  `enum_val_list` ×4）、`CreateRangeStmt`；
- `ALTER TYPE`：`AlterEnumStmt` ×4 + `opt_if_not_exists` ×2、
  `AlterCompositeTypeStmt` → `AlterTableStmt{OBJECT_TYPE}` +
  `alter_type_cmd(s)` ×6；
- `CREATE COLLATION` ×4（含 `FROM` 形态）；`ALTER COLLATION … REFRESH
  VERSION`（`AlterCollationStmt`）；
- TEXT SEARCH：CREATE ×4（`DefineStmt`）、`AlterTSDictionaryStmt`、
  `AlterTSConfigurationStmt` ×6；
- ACCESS METHOD：`CreateAmStmt` + `am_type` ×2 + `handler_name` ×2 +
  `DROP ACCESS METHOD`（`drop_type_name`）；
- OpClass/OpFamily：`CreateOpClassStmt` + `opclass_item(_list)` ×7 +
  `opt_default`/`opt_opfamily`/`opclass_purpose`/`opt_recheck` ×9、
  `CreateOpFamilyStmt`、`AlterOpFamilyStmt` + `opclass_drop(_list)` ×4、
  `DropOpClassStmt`/`DropOpFamilyStmt` ×4；
- 身份列选项族：`alter_identity_column_option(_list)` ×6 +
  `alter_table_cmd` AT_SetIdentity 臂。

第二十四片转正 146 桩（逐臂要点见 §4.23；`<objwithargs>`/`<defelt>`/
`<fun_param>` 改指 `<node>`、`<fun_param_mode>` 改指 `<ival>`，未新增 union
成员——`core_YYSType` 1,352 B / `Node` 216 B 不变；可达静默桩 3 → 0）：

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `CreateFunctionStmt` ×4 / `opt_or_replace` ×2 / `func_args(_list)` ×4 / `func_args_with_defaults(_list)` ×4 / `func_arg` ×5 / `arg_class` ×5 / `func_return` / `func_type` ×3 / `func_arg_with_default` ×3 / `table_func_column(_list)` ×3 | 34 | `CreateFunctionStmt` + `FunctionParameter`；`mergeTableFuncParameters`/`TableFuncTypeName` 镜像；`func_type`（含 `%TYPE`）与 `Typename` `SETOF` 转正 |
| 函数选项与体（`opt_createfunc_opt_list`/`createfunc_opt_list` ×2/`createfunc_opt_item` ×5/`common_func_opt_item` ×17/`FunctionSetResetClause` ×2/`func_as` ×2/`ReturnStmt`/`opt_routine_body` ×3/`routine_body_stmt_list` ×2/`transform_type_list` ×2） | 37 | 全部 `DefElem` 镜像；SQL 标准体真解析为 `ReturnStmt` / `[[stmts]]`；外部语言串体保留原文（PA8 讨论项 2） |
| `AlterFunctionStmt` ×3 / `alterfunc_opt_list` ×2 / `RemoveFuncStmt` ×6 / `function_with_argtypes(_list)` ×6 | 17 | `AlterFunctionStmt` + `DropStmt` + `ObjectWithArgs`（`extractArgTypes` + `check_func_name` + `.keyword` 通道） |
| 聚合族（`DefineStmt` AGGREGATE ×2/`definition`/`def_list` ×2/`def_elem` ×2/`old_aggr_definition`/`old_aggr_list` ×2/`old_aggr_elem`/`aggr_arg`/`aggr_args` ×4/`aggr_args_list` ×2/`aggregate_with_argtypes(_list)` ×3/`RemoveAggrStmt` ×2） | 23 | 新旧语法统一 `DefineStmt`；`makeOrderedSetArgs` 忽略 location 比较并折叠重复 VARIADIC；`RemoveAggrStmt` → `DropStmt` |
| 操作符族（`DefineStmt` OPERATOR/`AlterOperatorStmt`/`operator_def_list` ×2/`operator_def_elem` ×2/`operator_def_arg` ×5/`oper_argtypes` ×4/`operator_with_argtypes(_list)` ×3/`RemoveOperStmt` ×2） | 20 | `DefineStmt{Operator}` + `AlterOperatorStmt`（`= NONE` → Empty）+ `DropStmt{Operator}`；单参 `missing argument` 锚 `@3` |
| CAST / TRANSFORM 族（`CreateCastStmt` ×3/`cast_context` ×3/`DropCastStmt`/`opt_if_exists` ×2/`CreateTransformStmt`/`transform_element_list` ×4/`DropTransformStmt`） | 15 | `CreateCastStmt` + `CoercionContext` + `CreateTransformStmt` + `DropStmt{Cast, Transform}` |
| （合计） | **146** | `Typename` `SETOF` ×3 + `stmt:` 门 10 臂放行 + `DefineStmt` 门收窄 + `def_arg` ×2 改帧槽辅助另计 |

第二十三片转正 96 桩（逐臂要点见 §4.22；`<mergewhen>` 与五个 `<defelt>`
标签按 D-42 口径改指既有 `<node>` 通道，未新增 union 成员——
`core_YYSType` 1,352 字节 / `Node` 216 字节不变）：

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| MERGE 族（`MergeStmt`/`merge_when_list` ×2/`merge_when_clause` ×5/`opt_merge_when_condition` ×2/`merge_update`/`merge_delete`/`merge_insert` ×5/`merge_values_clause`） | 18 | `MergeStmt{relation, source, join_condition, merge_when_list, with_clause}` + `MergeWhenClause{matched, command_type: CmdType, override, condition, target_list, values}` mirror parsenodes REL_16_16；`CmdType` 全枚举镜像 |
| COPY 族（`CopyStmt` ×2/`copy_from` ×2/`opt_program` ×2/`copy_file_name` ×3/`copy_options` ×2/`copy_opt_list` ×2/`copy_opt_item` ×13/`opt_binary` ×2/`copy_delimiter` ×2/`copy_generic_opt_*` ×9） | 39 | `CopyStmt{relation, query, attlist, is_from, is_program, filename, options, whereClause}`（PA8 讨论项 1：文件 IO/STDIN/PROGRAM 无条件 AST 镜像）；新旧选项语法统一 `DefElem` 列表；PROGRAM×STDIN、TO×WHERE 上游同文案校验 |
| LIKE 族（`TableLikeClause`/`TableLikeOptionList` ×3/`TableLikeOption` ×10） | 14 | 位掩码镜像（PG16 `CREATE_TABLE_LIKE_*`：GENERATED=1<<4、IDENTITY=1<<5，`ALL` = `PG_INT32_MAX`）；canonical 全列出有效位 |
| 物化视图族（`CreateMatViewStmt` ×2/`create_mv_target`/`OptNoLog` ×2/`RefreshMatViewStmt`） | 6 | 上游 cram 形态：`CreateTableAsStmt{objtype = OBJECT_MATVIEW}` + IntoClause 携带 relpersistence/skipData；`RefreshMatViewStmt{concurrent, relation, skipData}` |
| DO 族（`DoStmt`/`dostmt_opt_list` ×2/`dostmt_opt_item` ×2） | 5 | `DefElem("as"/"language", makeString)`；体不解析（PA8 讨论项 2） |
| ConstraintsSet 族（`ConstraintsSetStmt`/`constraints_set_list` ×2/`constraints_set_mode` ×2） | 5 | `ALL` = 空列表 = 上游 NIL；`deferred` 布尔 |
| `ViewStmt` RECURSIVE 两臂 | 2 | `makeRecursiveViewSelect` 改写镜像（合成 `WITH RECURSIVE v AS q SELECT cols FROM v`）+ `ViewStmt.recursive` 标记（D-43 受控偏差） |
| `CreateStmt` OF 两臂 | 2 | `ofTypename = makeTypeNameFromNameList`（单个点分字符串）；`OptTypedTableElementList` 复用第二十一片 |
| `CallStmt` | 1 | `CallStmt{func_call}`（`castNode(FuncCall)`） |
| `TruncateStmt` 族（`TruncateStmt`/`opt_restart_seqs` ×3） | 4 | `relations: List<RangeVar>` + `restart_seqs` + `behavior`（既有 `<dbehavior>` 通道） |
| （合计） | **96** | `stmt:` 门 8 臂放行 + 3 门改写另计，见 §4.22 |

第二十二片转正 50 桩（逐臂要点见 §4.21；%type 标签上游本就走既有
通道，无 D-42 式改指）：

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `Bit` ×2 / `ConstBit` ×2 / `BitWithLength` / `BitWithoutLength` | 6 | `SystemTypeName("bit"/"varbit")` + typmods；裸 `BIT` 缺省 `bit(1)`（`makeIntConst(1, -1)` 哨兵）、`ConstBit` 清 typmods（typed-literal 语境缺省未知长度） |
| `array_expr` ×3 / `array_expr_list` ×2 | 5 | `makeAArrayExpr` 镜像（嵌套数组元素为内层 `AArrayExpr`；`ARRAY[]` elements = NIL） |
| `indirection_el` ×2 / `opt_slice_bound` ×2 | 4 | `A_Indices{is_slice, lidx, uidx}`（下标形态 lidx 恒 NULL；切片任一侧可省 = `Node::Empty`） |
| `qual_Op` ×2 | 2 | `Op` → 名列表；`OPERATOR (any_operator)` → 限定名列表（与 `qual_all_Op`/`subquery_Op` 同形） |
| `json_value_expr` | 1 | `makeJsonValueExpr($1, NULL, castNode(JsonFormat, $2))` |
| `json_format_clause_opt` ×2 / `json_encoding_clause_opt` ×2 | 4 | `makeJsonFormat`（缺省哨兵 `DEFAULT/DEFAULT/-1`）；`makeJsonEncoding` 大小写不敏感，未知名上游同文案 |
| `json_output_clause_opt` ×2 | 2 | `JsonOutput{typeName, returning: JsonReturning{format}}` / `Node::Empty` |
| `json_predicate_type_constraint` ×5 / `json_key_uniqueness_constraint_opt` ×5 | 10 | `<ival>` 上游枚举序号（ANY/OBJECT/ARRAY/SCALAR）；`<boolean>`（WITH UNIQUE [KEYS] = true） |
| `json_name_and_value` ×2 / `json_name_and_value_list` ×2 / `json_value_expr_list` ×2 | 6 | `makeJsonKeyValue`；列表 `list_make1`/`lappend` |
| null 子句 ×6 | 6 | 对象 EMPTY = false、数组 EMPTY = true（上游注释口径） |
| `json_aggregate_func` ×2 / `json_array_aggregate_order_by_clause_opt` ×2 | 4 | `JsonObjectAgg`/`JsonArrayAgg` + `JsonAggConstructor{output, agg_order, location=@1}` |
| （合计） | **50** | 消费端（`func_expr`/`func_expr_windowless`/`c_expr`/`columnref`/`a_expr`/`b_expr`/`SimpleTypename`/`ConstTypename`）17 臂改写另计，见 §4.21 |

编号写法：`用户号 / yyn`（`R_*` 常量值 / 生成臂号）。

| 用户号/yyn | 常量 | 产生式 | 翻译要点 |
|---|---|---|---|
| 1 / 2 | `R_parse_toplevel_1` | `parse_toplevel: stmtmulti` | `out.stmts = $1` |
| 7 / 8 | `R_stmtmulti_1` | `stmtmulti: stmtmulti ';' toplevel_stmt` | `updateRawStmtEnd`（`stmt_len = @2 - stmt_location`）+ 非空语句追加（`@2+1` 起点） |
| 8 / 9 | `R_stmtmulti_2` | `stmtmulti: toplevel_stmt` | 空语句丢弃，否则 `list_make1(makeRawStmt($1,0))` |
| 135 / 136 | `R_stmt_125` | `stmt: %empty` | `$$ = Node::Empty`（上游 `NULL`） |
| 1668 / 1669 | `R_select_no_parens_1` | `select_no_parens: simple_select` | `$$ = $1` |
| 1676 / 1677 | `R_select_clause_1` | `select_clause: simple_select` | `$$ = $1` |
| 1678 / 1679 | `R_simple_select_1` | `simple_select: SELECT opt_all_clause opt_target_list into_clause from_clause where_clause group_clause having_clause window_clause` | 构造 `SelectStmt`，填 `target_list = $3`、`from_clause = $5`、`where_clause = $6`；`$4/$7/$8/$9` 本片不读取（见 §5.2） |
| 1958 / 1959 | `R_a_expr_1` | `a_expr: c_expr` | `$$ = $1` |
| 2047 / 2048 | `R_c_expr_1` | `c_expr: columnref` | `$$ = $1` |
| 2048 / 2049 | `R_c_expr_2` | `c_expr: AexprConst` | `$$ = $1` |
| 2268 / 2269 | `R_columnref_1` | `columnref: ColId` | `makeColumnRef`（fields = [name]） |
| 2269 / 2270 | `R_columnref_2` | `columnref: ColId indirection` | `makeColumnRef`；String/A_Star 进 fields，`'*'` 之后截断；其余（未译下标族）→ `YYERROR` |
| 2270 / 2271 | `R_indirection_el_1` | `indirection_el: '.' attr_name` | `makeString($2)` → `Node::String` |
| 2271 / 2272 | `R_indirection_el_2` | `indirection_el: '.' '*'` | `makeNode(A_Star)` → `Node::AStar` |
| 2276 / 2277 | `R_indirection_1` | `indirection: indirection_el` | `list_make1` |
| 2277 / 2278 | `R_indirection_2` | `indirection: indirection indirection_el` | `lappend` |
| 2315 / 2316 | `R_opt_target_list_1` | `opt_target_list: target_list` | `$$ = $1` |
| 2316 / 2317 | `R_opt_target_list_2` | `opt_target_list: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 2317 / 2318 | `R_target_list_1` | `target_list: target_el` | `list_make1` |
| 2318 / 2319 | `R_target_list_2` | `target_list: target_list ',' target_el` | `lappend` |
| 2319 / 2320 | `R_target_el_1` | `target_el: a_expr AS ColLabel` | `ResTarget { name: Some($3), val: $1, location: @1 }` |
| 2320 / 2321 | `R_target_el_2` | `target_el: a_expr BareColLabel` | 同上（`name: Some($2)`） |
| 2321 / 2322 | `R_target_el_3` | `target_el: a_expr` | 构造 `ResTarget { name: None, val, location: @1 }` |
| 2330 / 2331 | `R_attr_name_1` | `attr_name: ColLabel` | `$$ = $1`（`str`） |
| 2334 / 2335 | `R_AexprConst_1` | `AexprConst: Iconst` | `makeIntConst($1, @1)` → `A_Const { ival, location }` |
| 2335 / 2336 | `R_AexprConst_2` | `AexprConst: FCONST` | `makeFloatConst` → `fval: Some(原文)` |
| 2336 / 2337 | `R_AexprConst_3` | `AexprConst: Sconst` | `makeStringConst` → `sval: Some(已解转义)` |
| 2337 / 2338 | `R_AexprConst_4` | `AexprConst: BCONST` | `makeBitStringConst` → `bsval: Some("b…")` |
| 2338 / 2339 | `R_AexprConst_5` | `AexprConst: XCONST` | `makeBitStringConst` → `bsval: Some("x…")` |
| 2344 / 2345 | `R_AexprConst_11` | `AexprConst: TRUE_P` | `makeBoolAConst(true)` → `bool: Some(true)` |
| 2345 / 2346 | `R_AexprConst_12` | `AexprConst: FALSE_P` | `makeBoolAConst(false)` → `bool: Some(false)` |
| 2346 / 2347 | `R_AexprConst_13` | `AexprConst: NULL_P` | `makeNullAConst` → `isnull: true` |
| 2347 / 2348 | `R_Iconst_1` | `Iconst: ICONST` | `$$ = $1`（`%token <ival>`，接胶写入 `lval.ival`） |
| 2348 / 2349 | `R_Sconst_1` | `Sconst: SCONST` | `$$ = $1`（`%token <str>`，接胶写入 `lval.str`） |
| 2365 / 2366 | `R_ColId_1` | `ColId: IDENT` | `$$ = $1`（`str`） |
| 2366 / 2367 | `R_ColId_2` | `ColId: unreserved_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2367 / 2368 | `R_ColId_3` | `ColId: col_name_keyword` | 同上 |
| 2375 / 2376 | `R_ColLabel_1` | `ColLabel: IDENT` | `$$ = $1`（`str`） |
| 2376 / 2377 | `R_ColLabel_2` | `ColLabel: unreserved_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2377 / 2378 | `R_ColLabel_3` | `ColLabel: col_name_keyword` | 同上 |
| 2378 / 2379 | `R_ColLabel_4` | `ColLabel: type_func_name_keyword` | 同上 |
| 2379 / 2380 | `R_ColLabel_5` | `ColLabel: reserved_keyword` | 同上 |
| 2380 / 2381 | `R_BareColLabel_1` | `BareColLabel: IDENT` | `$$ = $1`（`str`） |
| 2381 / 2382 | `R_BareColLabel_2` | `BareColLabel: bare_label_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2322 / 2323 | `R_target_el_4` | `target_el: '*'` | `ColumnRef { fields: [A_Star], location: @1 }` → `ResTarget { name: None, val, location: @1 }` |
| 1787 / 1788 | `R_from_clause_1` | `from_clause: FROM from_list` | `$$ = $2` |
| 1788 / 1789 | `R_from_clause_2` | `from_clause: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 1789 / 1790 | `R_from_list_1` | `from_list: table_ref` | `list_make1` |
| 1790 / 1791 | `R_from_list_2` | `from_list: from_list ',' table_ref` | `lappend` |
| 1791 / 1792 | `R_table_ref_1` | `table_ref: relation_expr opt_alias_clause` | `$1->alias = $2` → `Node::RangeVar` |
| 1808 / 1809 | `R_alias_clause_2` | `alias_clause: AS ColId` | `Alias { aliasname: $2, colnames: [] }` |
| 1810 / 1811 | `R_alias_clause_4` | `alias_clause: ColId` | 同上（`$1`） |
| 1811 / 1812 | `R_opt_alias_clause_1` | `opt_alias_clause: alias_clause` | `$$ = $1`（`Some(Alias)`） |
| 1812 / 1813 | `R_opt_alias_clause_2` | `opt_alias_clause: %empty` | `$$ = None`（上游 `NULL`） |
| 1828 / 1829 | `R_relation_expr_1` | `relation_expr: qualified_name` | `RangeVar.inh = true`、`alias = None` |
| 1829 / 1830 | `R_relation_expr_2` | `relation_expr: extended_relation_expr` | `$$ = $1` |
| 1830 / 1831 | `R_extended_relation_expr_1` | `extended_relation_expr: qualified_name '*'` | `inh = true` |
| 1831 / 1832 | `R_extended_relation_expr_2` | `extended_relation_expr: ONLY qualified_name` | `inh = false` |
| 1832 / 1833 | `R_extended_relation_expr_3` | `extended_relation_expr: ONLY '(' qualified_name ')'` | `inh = false` |
| 2325 / 2326 | `R_qualified_name_1` | `qualified_name: ColId` | `makeRangeVar(NULL, $1, @1)`：`relname/$1`、`location/@1`、`relpersistence='p'` |
| 2326 / 2327 | `R_qualified_name_2` | `qualified_name: ColId indirection` | `makeRangeVarFromQualifiedName`：1 段→schema，2 段→catalog；非 String 或 >2 段显式报错 |
| 1850 / 1851 | `R_where_clause_1` | `where_clause: WHERE a_expr` | `$$ = $2` |
| 1851 / 1852 | `R_where_clause_2` | `where_clause: %empty` | `$$ = Node::Empty`（上游 `NULL`） |
| 1970 / 1971 | `R_a_expr_13` | `a_expr: a_expr '<' a_expr` | `A_Expr { kind: Op, name: ["<"], lexpr, rexpr, location: @2 }` |
| 1971 / 1972 | `R_a_expr_14` | `a_expr: a_expr '>' a_expr` | 同上（`">"`） |
| 1972 / 1973 | `R_a_expr_15` | `a_expr: a_expr '=' a_expr` | 同上（`"="`） |
| 1973 / 1974 | `R_a_expr_16` | `a_expr: a_expr LESS_EQUALS a_expr` | 同上（`"<="`） |
| 1974 / 1975 | `R_a_expr_17` | `a_expr: a_expr GREATER_EQUALS a_expr` | 同上（`">="`） |
| 1975 / 1976 | `R_a_expr_18` | `a_expr: a_expr NOT_EQUALS a_expr` | 同上（`"<>"`） |
| 2050 / 2051 | `R_c_expr_4` | `c_expr: '(' a_expr ')' opt_indirection` | 空 indirection → `$$ = $2`；非空显式拒绝 |
| 2278 / 2279 | `R_opt_indirection_1` | `opt_indirection: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 2279 / 2280 | `R_opt_indirection_2` | `opt_indirection: opt_indirection indirection_el` | `lappend` |
| 1669 / 1670 | `R_select_no_parens_2` | `select_no_parens: select_clause sort_clause` | `insertSelectOptions($1,$2,NIL,NULL)` |
| 1670 / 1671 | `R_select_no_parens_3` | `select_no_parens: select_clause opt_sort_clause for_locking_clause opt_select_limit` | 同上（`$2/$3/$4`） |
| 1671 / 1672 | `R_select_no_parens_4` | `select_no_parens: select_clause opt_sort_clause select_limit opt_for_locking_clause` | 同上（`$2/$4/$3`） |
| 1679 / 1680 | `R_simple_select_2` | `simple_select: SELECT distinct_clause … group_clause having_clause window_clause` | 构造 `SelectStmt`（distinct/group/having 全填） |
| 1703 / 1704 | `R_into_clause_2` | `into_clause: %empty` | `Node::Empty`（上游 `NULL`） |
| 1715 / 1716 | `R_set_quantifier_1` | `set_quantifier: ALL` | `SetQuantifier::All` |
| 1716 / 1717 | `R_set_quantifier_2` | `set_quantifier: DISTINCT` | `SetQuantifier::Distinct` |
| 1717 / 1718 | `R_set_quantifier_3` | `set_quantifier: %empty` | `SetQuantifier::Default` |
| 1718 / 1719 | `R_distinct_clause_1` | `distinct_clause: DISTINCT` | `vec![Node::Empty]`（`list_make1(NIL)`） |
| 1719 / 1720 | `R_distinct_clause_2` | `distinct_clause: DISTINCT ON '(' expr_list ')'` | `$$ = $4` |
| 1722 / 1723 | `R_opt_distinct_clause_1` | `opt_distinct_clause: distinct_clause` | `$$ = $1` |
| 1723 / 1724 | `R_opt_distinct_clause_2` | `opt_distinct_clause: opt_all_clause` | `Vec::new()`（上游 `NIL`） |
| 1724 / 1725 | `R_opt_sort_clause_1` | `opt_sort_clause: sort_clause` | `$$ = $1` |
| 1725 / 1726 | `R_opt_sort_clause_2` | `opt_sort_clause: %empty` | `Vec::new()` |
| 1726 / 1727 | `R_sort_clause_1` | `sort_clause: ORDER BY sortby_list` | `$$ = $3` |
| 1727 / 1728 | `R_sortby_list_1` | `sortby_list: sortby` | `vec![Node::SortBy(..)]` |
| 1728 / 1729 | `R_sortby_list_2` | `sortby_list: sortby_list ',' sortby` | `push` |
| 1730 / 1731 | `R_sortby_2` | `sortby: a_expr opt_asc_desc opt_nulls_order` | `SortBy { dir/nulls 由 ival 还原，use_op=[]，location=-1 }` |
| 1092 / 1093 | `R_opt_asc_desc_1` | `opt_asc_desc: ASC` | `SortByDir::Asc.code()` |
| 1093 / 1094 | `R_opt_asc_desc_2` | `opt_asc_desc: DESC` | `SortByDir::Desc.code()` |
| 1094 / 1095 | `R_opt_asc_desc_3` | `opt_asc_desc: %empty` | `SortByDir::Default.code()` |
| 1095 / 1096 | `R_opt_nulls_order_1` | `opt_nulls_order: NULLS FIRST` | `SortByNulls::First.code()` |
| 1096 / 1097 | `R_opt_nulls_order_2` | `opt_nulls_order: NULLS LAST` | `SortByNulls::Last.code()` |
| 1097 / 1098 | `R_opt_nulls_order_3` | `opt_nulls_order: %empty` | `SortByNulls::Default.code()` |
| 1731 / 1732 | `R_select_limit_1` | `select_limit: limit_clause offset_clause` | `$1` + `limit_offset=$2` |
| 1732 / 1733 | `R_select_limit_2` | `select_limit: offset_clause limit_clause` | `$2` + `limit_offset=$1` |
| 1733 / 1734 | `R_select_limit_3` | `select_limit: limit_clause` | `$$ = $1` |
| 1734 / 1735 | `R_select_limit_4` | `select_limit: offset_clause` | `SelectLimit { offset, count=NULL, option=Count }` |
| 1735 / 1736 | `R_opt_select_limit_1` | `opt_select_limit: select_limit` | `$$ = $1`（`Some`） |
| 1736 / 1737 | `R_opt_select_limit_2` | `opt_select_limit: %empty` | `None`（上游 `NULL`） |
| 1737 / 1738 | `R_limit_clause_1` | `limit_clause: LIMIT select_limit_value` | `SelectLimit { count, option=Count }` |
| 1739 / 1740 | `R_limit_clause_3` | `limit_clause: FETCH … select_fetch_first_value … ONLY` | 同上（`count=$3`） |
| 1740 / 1741 | `R_limit_clause_4` | `limit_clause: FETCH … select_fetch_first_value … WITH TIES` | `option=WithTies` |
| 1741 / 1742 | `R_limit_clause_5` | `limit_clause: FETCH … row_or_rows ONLY` | `count=makeIntConst(1,-1)`、`Count` |
| 1742 / 1743 | `R_limit_clause_6` | `limit_clause: FETCH … row_or_rows WITH TIES` | 同上 + `WithTies` |
| 1743 / 1744 | `R_offset_clause_1` | `offset_clause: OFFSET select_offset_value` | `$$ = $2` |
| 1744 / 1745 | `R_offset_clause_2` | `offset_clause: OFFSET select_fetch_first_value row_or_rows` | `$$ = $2` |
| 1745 / 1746 | `R_select_limit_value_1` | `select_limit_value: a_expr` | `$$ = $1` |
| 1746 / 1747 | `R_select_limit_value_2` | `select_limit_value: ALL` | `makeNullAConst(@1)`（`isnull` + 位置） |
| 1747 / 1748 | `R_select_offset_value_1` | `select_offset_value: a_expr` | `$$ = $1` |
| 1748 / 1749 | `R_select_fetch_first_value_1` | `select_fetch_first_value: c_expr` | `$$ = $1` |
| 1751 / 1752 | `R_I_or_F_const_1` | `I_or_F_const: Iconst` | `makeIntConst($1,@1)` |
| 1752 / 1753 | `R_I_or_F_const_2` | `I_or_F_const: FCONST` | `makeFloatConst($1,@1)` |
| 1753 / 1754 | `R_row_or_rows_1` | `row_or_rows: ROW` | `$$ = 0`（噪音词） |
| 1754 / 1755 | `R_row_or_rows_2` | `row_or_rows: ROWS` | `$$ = 0` |
| 1755 / 1756 | `R_first_or_next_1` | `first_or_next: FIRST_P` | `$$ = 0` |
| 1756 / 1757 | `R_first_or_next_2` | `first_or_next: NEXT` | `$$ = 0` |
| 1757 / 1758 | `R_group_clause_1` | `group_clause: GROUP_P BY set_quantifier group_by_list` | `GroupClause{distinct=$3==DISTINCT,list=$4}` |
| 1758 / 1759 | `R_group_clause_2` | `group_clause: %empty` | `GroupClause{false, []}` |
| 1759 / 1760 | `R_group_by_list_1` | `group_by_list: group_by_item` | `list_make1` |
| 1760 / 1761 | `R_group_by_list_2` | `group_by_list: group_by_list ',' group_by_item` | `lappend` |
| 1761 / 1762 | `R_group_by_item_1` | `group_by_item: a_expr` | `$$ = $1` |
| 1770 / 1771 | `R_having_clause_1` | `having_clause: HAVING a_expr` | `$$ = $2` |
| 1771 / 1772 | `R_having_clause_2` | `having_clause: %empty` | `Node::Empty`（上游 `NULL`） |
| 1772 / 1773 | `R_for_locking_clause_1` | `for_locking_clause: for_locking_items` | `$$ = $1`（元素族已显式拒绝） |
| 1773 / 1774 | `R_for_locking_clause_2` | `for_locking_clause: FOR READ ONLY` | `Vec::new()`（上游 `NIL`） |
| 1774 / 1775 | `R_opt_for_locking_clause_1` | `opt_for_locking_clause: for_locking_clause` | `$$ = $1` |
| 1775 / 1776 | `R_opt_for_locking_clause_2` | `opt_for_locking_clause: %empty` | `Vec::new()` |
| 2157 / 2158 | `R_window_clause_2` | `window_clause: %empty` | `Vec::new()`（非空形态显式拒绝） |
| 2218 / 2219 | `R_expr_list_1` | `expr_list: a_expr` | `list_make1` |
| 2219 / 2220 | `R_expr_list_2` | `expr_list: expr_list ',' a_expr` | `lappend` |
| 1799 / 1800 | `R_table_ref_9` | `table_ref: joined_table` | `Node::JoinExpr($1)` |
| 1800 / 1801 | `R_table_ref_10` | `table_ref: '(' joined_table ')' alias_clause` | `$2.alias = $4` → `Node::JoinExpr` |
| 1801 / 1802 | `R_joined_table_1` | `joined_table: '(' joined_table ')'` | `$$ = $2`（括号不入 AST） |
| 1802 / 1803 | `R_joined_table_2` | `joined_table: table_ref CROSS JOIN table_ref` | `JoinExpr { Cross, larg, rarg, quals=NULL }` |
| 1803 / 1804 | `R_joined_table_3` | `joined_table: table_ref join_type JOIN table_ref join_qual` | `jointype=$2`，`quals=$5`（USING 已被拒） |
| 1804 / 1805 | `R_joined_table_4` | `joined_table: table_ref JOIN table_ref join_qual` | `jointype=Inner`，`quals=$4` |
| 1813 / 1814 | `R_opt_alias_clause_for_join_using_1` | `opt_alias_clause_for_join_using: AS ColId` | `Some(Alias)`（仅 USING 路径，防御性直译） |
| 1814 / 1815 | `R_opt_alias_clause_for_join_using_2` | `opt_alias_clause_for_join_using: %empty` | `None`（上游 `NULL`） |
| 1820 / 1821 | `R_join_type_1` | `join_type: FULL opt_outer` | `JoinType::Full` |
| 1821 / 1822 | `R_join_type_2` | `join_type: LEFT opt_outer` | `JoinType::Left` |
| 1822 / 1823 | `R_join_type_3` | `join_type: RIGHT opt_outer` | `JoinType::Right` |
| 1823 / 1824 | `R_join_type_4` | `join_type: INNER_P` | `JoinType::Inner` |
| 1827 / 1828 | `R_join_qual_2` | `join_qual: ON a_expr` | `$$ = $2`（与 WHERE 共用 `a_expr`） |

#### 第六片新增直译（62 条）

编号写法同 §5.1（用户号 / yyn）。

| 用户号/yyn | 产生式 | 翻译要点 |
|---|---|---|
| 1962 / 1963 | `a_expr: '+' a_expr` | `makeSimpleA_Expr(Op,"+",NULL,$2,@1)` |
| 1963 / 1964 | `a_expr: '-' a_expr` | `doNegate($2,@1)`（整数/浮点折叠，location 改 `-`） |
| 1964–1968 / 1965–1969 | `a_expr: a_expr '+'/'-'/'*'/'/'/'%' a_expr` | `A_Expr { Op, name, lexpr, rexpr, location:@2 }` |
| 1978 / 1979 | `a_expr: a_expr AND a_expr` | `makeAndExpr`（同 op 左树扁平化，location 保持首个 AND） |
| 1979 / 1980 | `a_expr: a_expr OR a_expr` | `makeOrExpr` |
| 1980 / 1981 | `a_expr: NOT a_expr` | `makeNotExpr($2,@1)` |
| 1981 / 1982 | `a_expr: NOT_LA a_expr` | 同上 |
| 1982–1985 / 1983–1986 | `a_expr: [NOT_LA] LIKE a_expr [ESCAPE]` ×4 | `AEXPR_LIKE`（`~~`/`!~~`）；ESCAPE 包 `like_escape` FuncCall（location `@2`） |
| 1986–1989 / 1987–1990 | `a_expr: [NOT_LA] ILIKE a_expr [ESCAPE]` ×4 | `AEXPR_ILIKE`（`~~*`/`!~~*`） |
| 1994 / 1995 | `a_expr: a_expr IS NULL_P` | `NullTest { IsNull, arg, location:@2 }` |
| 1995 / 1996 | `a_expr: a_expr ISNULL` | 同上 |
| 1996 / 1997 | `a_expr: a_expr IS NOT NULL_P` | `NullTest { IsNotNull, … }` |
| 1997 / 1998 | `a_expr: a_expr NOTNULL` | 同上 |
| 2007–2010 / 2008–2011 | `a_expr: [NOT_LA] BETWEEN [SYMMETRIC] b_expr AND a_expr` ×4 | `A_Expr { Between 族, rexpr: List([low,high]), location:@2 }` |
| 2011 / 2012 | `a_expr: a_expr IN_P in_expr` | `A_Expr { In, "=", rexpr: in_expr, location:@2 }` |
| 2012 / 2013 | `a_expr: a_expr NOT_LA IN_P in_expr` | 同上（name `"<>"`） |
| 2025 / 2026 | `b_expr: c_expr` | `$$ = $1` |
| 2027 / 2028、2028 / 2029 | `b_expr: '+'/'-' b_expr` | 一元 `+` / `doNegate` |
| 2029–2033 / 2030–2034 | `b_expr: b_expr '+'/'-'/'*'/'/'/'%' b_expr` | `A_Expr { Op, … }` |
| 2035–2040 / 2036–2041 | `b_expr: b_expr 比较 b_expr` ×6 | `A_Expr { Op, "<"/">"/"="/"<="/">="/"<>" }` |
| 2052 / 2053 | `c_expr: func_expr` | `$$ = $1` |
| 2061 / 2062 | `func_application: func_name '(' ')'` | `FuncCall { args: NIL, ExplicitCall, @1 }` |
| 2062 / 2063 | `func_application: func_name '(' func_arg_list opt_sort_clause ')'` | `FuncCall` + `agg_order = $4` |
| 2065 / 2066 | `func_application: func_name '(' ALL func_arg_list opt_sort_clause ')'` | 同普通形态（`ALL` 不入 AST） |
| 2067 / 2068 | `func_application: func_name '(' '*' ')'` | `FuncCall { args: NIL, agg_star: true }` |
| 2068 / 2069 | `func_expr: func_application within_group_clause filter_clause over_clause` | `$$ = $1`；三装饰载荷为空断言（非空已在下述规则拒绝） |
| 2071 / 2072 | `func_expr_windowless: func_application` | `$$ = $1` |
| 2220 / 2221、2221 / 2222 | `func_arg_list` ×2 | `list_make1` / `lappend` |
| 2222 / 2223 | `func_arg_expr: a_expr` | `$$ = $1` |
| 2259 / 2260 | `in_expr: '(' expr_list ')'` | `$$ = Node::List($2)` |
| 2153 / 2154 | `within_group_clause: %empty` | `Vec::new()`（非空形态显式拒绝） |
| 2155 / 2156 | `filter_clause: %empty` | `Node::Empty`（非空形态自第十二片起直译） |
| 2163 / 2164 | `over_clause: %empty` | `None`（非空形态显式拒绝；`CoreYySType.windef`） |
| 2332 / 2333 | `func_name: type_function_name` | `list_make1(makeString($1))` |
| 2333 / 2334 | `func_name: ColId indirection` | `check_func_name`：非 String 分量 → `syntax error`（锚 indirection） |
| 2368–2370 / 2369–2371 | `type_function_name: IDENT / unreserved_keyword / type_func_name_keyword` | `$$ = $1`（keyword 载荷 → `str`） |

#### 第七片新增直译（6 条）

| 用户号/yyn | 产生式 | 翻译要点 |
|---|---|---|
| 1666 / 1667 | `select_with_parens: '(' select_no_parens ')'` | `$$ = $2`（括号不入 AST） |
| 1667 / 1668 | `select_with_parens: '(' select_with_parens ')'` | `$$ = $2`（多层括号剥离） |
| 1677 / 1678 | `select_clause: select_with_parens` | `$$ = $1` |
| 1682 / 1683 | `simple_select: select_clause UNION set_quantifier select_clause` | `make_set_op(Union, quant==All, $1, $4)` |
| 1683 / 1684 | `simple_select: select_clause INTERSECT set_quantifier select_clause` | `make_set_op(Intersect, …)` |
| 1684 / 1685 | `simple_select: select_clause EXCEPT set_quantifier select_clause` | `make_set_op(Except, …)` |

#### 第八片新增直译（30 条）

编号写法同 §5.1（用户号 / yyn）。其中 `values_clause` ×2 与
`simple_select: values_clause` 原为第七片的显式拒绝臂，本片改为直译；
其余 27 条由 `TODO(adapt)` 桩改为直译。

| 用户号/yyn | 产生式 | 翻译要点 |
|---|---|---|
| 1587 / 1588 | `InsertStmt: opt_with_clause INSERT INTO insert_target insert_rest opt_on_conflict returning_clause` | 装配 `InsertStmt`；with 自第九片起装配，on conflict 兜底检查 |
| 1588 / 1589 | `insert_target: qualified_name` | `RangeVar` + `inh = true` |
| 1589 / 1590 | `insert_target: qualified_name AS ColId` | `makeAlias($3, NIL)` |
| 1590 / 1591 | `insert_rest: SelectStmt` | `InsertStmt { cols = NIL, selectStmt = $1 }` |
| 1592 / 1593 | `insert_rest: '(' insert_column_list ')' SelectStmt` | `cols = $2`、`selectStmt = $4` |
| 1597 / 1598 | `insert_column_list: insert_column_item` | `list_make1` |
| 1598 / 1599 | `insert_column_list: insert_column_list ',' insert_column_item` | `lappend` |
| 1599 / 1600 | `insert_column_item: ColId opt_indirection` | `ResTarget { name, indirection, val = NULL, location = @1 }`；非空 indirection 拒绝 |
| 1603 / 1604 | `opt_on_conflict: %empty` | `Node::Empty`（上游 `NULL`） |
| 1606 / 1607 | `returning_clause: RETURNING target_list` | `$$ = $2` |
| 1607 / 1608 | `returning_clause: %empty` | `Vec::new()`（上游 `NIL`） |
| 1608 / 1609 | `DeleteStmt: opt_with_clause DELETE_P FROM relation_expr_opt_alias using_clause where_or_current_clause returning_clause` | 装配 `DeleteStmt`；with 自第九片起装配，using 兜底检查 |
| 1610 / 1611 | `using_clause: %empty` | `Vec::new()` |
| 1627 / 1628 | `UpdateStmt: opt_with_clause UPDATE relation_expr_opt_alias SET set_clause_list from_clause where_or_current_clause returning_clause` | 装配 `UpdateStmt`；with 自第九片起装配，from 兜底检查 |
| 1628 / 1629 | `set_clause_list: set_clause` | `$$ = $1` |
| 1629 / 1630 | `set_clause_list: set_clause_list ',' set_clause` | `list_concat` → `Vec::append` |
| 1630 / 1631 | `set_clause: set_target '=' a_expr` | `target.val = $3`；`list_make1` |
| 1632 / 1633 | `set_target: ColId opt_indirection` | `ResTarget { name, indirection, val = NULL, location = @1 }`；非空 indirection 拒绝 |
| 1633 / 1634 | `set_target_list: set_target` | `list_make1` |
| 1634 / 1635 | `set_target_list: set_target_list ',' set_target` | `lappend` |
| 1700 / 1701 | `opt_with_clause: with_clause` | `$$ = $1`（第九片起三个 DML 入口直接写入 `with_clause`） |
| 1701 / 1702 | `opt_with_clause: %empty` | `Node::Empty`（上游 `NULL`） |
| 1785 / 1786 | `values_clause: VALUES '(' expr_list ')'` | `SelectStmt { valuesLists = list_make1($3) }` |
| 1786 / 1787 | `values_clause: values_clause ',' '(' expr_list ')'` | `valuesLists` 追加一行 |
| 1680 / 1681 | `simple_select: values_clause` | `$$ = $1` |
| 1835 / 1836 | `relation_expr_opt_alias: relation_expr` | `$$ = $1` |
| 1836 / 1837 | `relation_expr_opt_alias: relation_expr ColId` | `$1.alias = Alias { $2, NIL }` |
| 1837 / 1838 | `relation_expr_opt_alias: relation_expr AS ColId` | 同上（`$3`） |
| 1852 / 1853 | `where_or_current_clause: WHERE a_expr` | `$$ = $2` |
| 1854 / 1855 | `where_or_current_clause: %empty` | `Node::Empty`（上游 `NULL`） |

#### 第九片新增直译（24 条）

编号写法同 §5.1（用户号 / yyn）。其中 11 条原为显式拒绝臂（`select_no_parens`
的 4 条 `WITH` 产生式、`with_clause` ×3、`table_ref` 的 FROM 子查询、
`c_expr` 的标量子查询与 `EXISTS`、`in_expr` 的子查询形态），其余 13 条由
`TODO(adapt)` 桩改为直译。

| 用户号/yyn | 产生式 | 翻译要点 |
|---|---|---|
| 1672–1675 / 1673–1676 | `select_no_parens: with_clause select_clause [sort_clause] [locking] [limit]` ×4 | `insert_select_options(..., with_clause)`；多 WITH 报错 |
| 1685 / 1686 | `with_clause: WITH cte_list` | `WithClause { recursive:false, location:@1 }` |
| 1686 / 1687 | `with_clause: WITH_LA cte_list` | 同上（`WITH TIME` 变体） |
| 1687 / 1688 | `with_clause: WITH RECURSIVE cte_list` | `recursive:true`；逐 CTE 检测自引用并拒绝 |
| 1688 / 1689 | `cte_list: common_table_expr` | `list_make1` |
| 1689 / 1690 | `cte_list: cte_list ',' common_table_expr` | `lappend` |
| 1690 / 1691 | `common_table_expr: name opt_name_list AS opt_materialized '(' PreparableStmt ')' opt_search_clause opt_cycle_clause` | 装配 `CommonTableExpr`；`location:@1` |
| 1691 / 1692 | `opt_materialized: MATERIALIZED` | `CTEMaterialize::Always` |
| 1692 / 1693 | `opt_materialized: NOT MATERIALIZED` | `CTEMaterialize::Never` |
| 1693 / 1694 | `opt_materialized: %empty` | `CTEMaterialize::Default` |
| 1696 / 1697 | `opt_search_clause: %empty` | `Node::Empty`（非空形态拒绝） |
| 1699 / 1700 | `opt_cycle_clause: %empty` | `Node::Empty`（非空形态拒绝） |
| 1549 / 1550 | `opt_name_list: '(' name_list ')'` | `$$ = $2` |
| 1550 / 1551 | `opt_name_list: %empty` | `Vec::new()` |
| 1797 / 1798 | `table_ref: select_with_parens opt_alias_clause` | `RangeSubselect { lateral:false, subquery, alias, location:@1 }` |
| 2047 / 2048 | `c_expr: select_with_parens %prec UMINUS` | `SubLink { Expr, testexpr:NULL, operName:NIL, location:@1 }` |
| 2055 / 2056 | `c_expr: EXISTS select_with_parens` | `SubLink { Exists, …, location:@1 }` |
| 2258 / 2259 | `in_expr: select_with_parens` | 占位 `SubLink`（只填 `subselect`） |
| 2327 / 2328 | `name_list: name` | `list_make1(makeString($1))` |
| 2328 / 2329 | `name_list: name_list ',' name` | `lappend(makeString($3))` |
| 2329 / 2330 | `name: ColId` | `$$ = $1`（`str` 载荷） |

#### 第十片新增直译（111 条）

编号写法同 §5.1（常量值 / yyn = 值 + 1）。其中 77 条显式拒绝臂见 §5.1.1；
本表只列直译臂（含空形态直译与校验动作）。

| 用户号/yyn | 产生式族 | 翻译要点 |
|---|---|---|
| 136–144 | `opt_single_name` / `opt_qualified_name` / `opt_concurrently` / `opt_drop_behavior` | 名字空串→`None`；opclass/`CONCURRENTLY` 显式拒绝；`RESTRICT`/`CASCADE` → `DropBehavior` |
| 274–275 | `AlterTableStmt: ALTER TABLE [IF EXISTS] relation_expr alter_table_cmds` | 装配 `objtype = Table` / `missing_ok` |
| 295–296 | `alter_table_cmds` ×2 | 列表拼接 + 校验元素为 `Node::AlterTableCmd` |
| 301–304 | `alter_table_cmd: ADD [COLUMN] [IF NOT EXISTS] columnDef` ×4 | `AlterTableType::AddColumn` + `def`/`missing_ok` |
| 320–321 | `alter_table_cmd: DROP [COLUMN] [IF EXISTS] ColId opt_drop_behavior` ×2 | `AlterTableType::DropColumn` + `name`/`behavior`/`missing_ok` |
| 372–373 | `opt_reloptions` | 空形态 `NIL`；`WITH (…)` 显式拒绝 |
| 445–446 | `CreateStmt` 基础两形态 | `relation`（`inh = true`）/ `tableElts` / `if_not_exists`；`OptTemp` 非 `'p'` 拒绝 |
| 458 | `OptTemp: %empty` | `RELPERSISTENCE_PERMANENT`（`'p'`） |
| 459–460、463–464、467、469 | `OptTableElementList` / `TableElementList` / `TableElement` 的列定义/表约束 | 列定义/表约束直译；`LIKE` 拒绝（468） |
| 472 | `columnDef` | `ColumnDef` + `SplitColQualList` 等价（DEFAULT 留在 constraints） |
| 477–478、481–482 | `opt_column_compression` / `opt_column_storage` 空形态 | 空串；`column_storage` 自第二十一片、`column_compression` 自第三十二片直译 |
| 483–486 | `ColQualList` ×2 / `ColConstraint` 前两条 | 列表拼接；命名约束写 `conname`/`location` |
| 489–492、494 | `ColConstraintElem` 的 NOT NULL/NULL/UNIQUE/PRIMARY KEY/DEFAULT | `ConstrType` + `nulls_not_distinct` / `raw_expr` |
| 498–500 | `opt_unique_null_treatment` ×3 | `NULLS [NOT] DISTINCT` → bool |
| 521–522、524、526 | `TableConstraint` ×2 / `ConstraintElem` UNIQUE/PRIMARY KEY | `keys` / `including` / `options` / `nulls_not_distinct` |
| 530–536、538 | `opt_no_inherit` / `opt_column_list` / `columnList` / `columnElem` / `opt_c_include` 空形态 | 布尔/列表/`Node::String`；`INCLUDE` 拒绝（537） |
| 562–564、572、574–575、579、581、583 | `OptInherit` / `OptPartitionSpec` / `table_access_method_clause` / `OptWith` / `OnCommitOption` / `OptTableSpace` / `OptConsTableSpace` 的空形态 | 中性值；非空分别显式拒绝（见 §5.1.1） |
| 695–696 | `create_generic_options` | 空 `NIL`；`OPTIONS (…)` 拒绝 |
| 799–800 | `ConstraintAttributeSpec` | 空 `0`；非空显式拒绝 |
| 891–892 | `DropStmt` 的 `object_type_any_name [IF EXISTS] any_name_list` ×2 | `DropStmt` 装配；非 TABLE/VIEW/INDEX 拒绝 |
| 903 | `object_type_any_name: TABLE` | `ObjectType::Table` |
| 932–937 | `any_name_list` ×2 / `any_name` ×2 / `attrs` ×2 | 限定名列表（`Node::List` + `Node::String`） |
| 1073–1076、1078–1081、1083 | `IndexStmt` ×2 / `opt_unique` ×2 / `access_method_clause` 空 / `index_params` ×2 / `index_elem_options` 第一形态 / `index_elem` 列形态 | `IndexStmt` / `IndexElem`；空 access method = `"btree"` |
| 1087、1091、1185 | `opt_include` / `opt_collate` / `opt_definition` 空形态 | `NIL`；非空显式拒绝（1086、1090、1184） |
| 1877、1885、1886–1887、1889–1890、1897、1899–1900、1901–1904、1910–1911、1920–1921、1924–1925、1928、1932–1935、1941 | 类型族：`Typename` 基础形态、`opt_array_bounds` 空、`SimpleTypename` 的 Generic/Numeric/Character/ConstDatetime、`GenericType` 首形态、`opt_type_modifiers` ×2、`Numeric` 的 INT/INTEGER/SMALLINT/BIGINT/NUMERIC/BOOLEAN、`Character` ×2、`CharacterWithLength`、`CharacterWithoutLength`、`character: VARCHAR`、`opt_varying` ×2、`ConstDatetime` 的 TIMESTAMP ×2、`opt_timezone` 空 | 基础类型白名单与 `TypeName`；数组/`SETOF`/高级类型显式拒绝 |

#### 第十一片新增直译（36 条）

编号写法同 §5.1（用户号 / yyn = 值 + 1）。其中 14 条原为显式拒绝臂
（`a_expr` 的 TYPECAST/COLLATE/`^`/IS TRUE 族 9 条、`c_expr` 的 case_expr 与
显式/隐式行 3 条、`b_expr` 的 TYPECAST/`^` 2 条），其余 22 条由
`TODO(adapt)` 桩改为直译。

| 用户号/yyn | 产生式族 | 翻译要点 |
|---|---|---|
| 1959、1960、1969 | `a_expr TYPECAST Typename` / `a_expr COLLATE any_name` / `a_expr '^' a_expr` | `makeTypeCast($1,$3,@2)` / `CollateClause` / `makeSimpleA_Expr(Op,"^")` |
| 1999–2004 | `a_expr IS [NOT] TRUE/FALSE/UNKNOWN` ×6 | `BooleanTest` + `BoolTestType`，`location = @2` |
| 2026、2034 | `b_expr TYPECAST Typename` / `b_expr '^' b_expr` | 同 a_expr（b_expr 侧原拒绝臂） |
| 2051、2058、2059 | `c_expr: case_expr` / `explicit_row` / `implicit_row` | `$$ = $1` / `RowExpr`（`ExplicitCall` / `ImplicitCast`） |
| 2091 | `func_expr_common_subexpr: CAST '(' a_expr AS Typename ')'` | `makeTypeCast($3,$5,@1)`；`func_expr`/`func_expr_windowless` 只放行 `TypeCast` |
| 2185–2190 | `row` ×3 / `explicit_row` ×2 / `implicit_row` ×1 | 表达式列表；`ROW()` → 空列表；`lappend` |
| 2260–2267 | `case_expr` / `when_clause_list` ×2 / `when_clause` / `case_default` ×2 / `case_arg` ×2 | `CaseExpr` / `CaseWhen`；空 `case_arg`/`case_default` → `Node::Empty` |
| 2339、2341 | `AexprConst: func_name Sconst` / `ConstTypename Sconst` | `makeStringConstCast`；`func_name` 走 GenericType 白名单 |
| 1893、1895、1896 | `ConstTypename` 的 Numeric/ConstCharacter/ConstDatetime | `$$ = $1`（`ConstBit` 改为显式拒绝） |
| 1922、1923 | `ConstCharacter` ×2 | `$$ = $1`（VARCHAR 白名单在 Character* 内校验） |

#### 第十二片新增直译（30 条）

编号写法同 §5.1（用户号 / yyn = 值 + 1）。其中 6 条原为显式拒绝臂
（`func_application` 的 `DISTINCT`、`within_group_clause`、`filter_clause`、
`over_clause` ×2、`window_clause`），其余 24 条由 `TODO(adapt)` 桩改为直译。

| 用户号/yyn | 产生式族 | 翻译要点 |
|---|---|---|
| 2066 | `func_application: func_name '(' DISTINCT func_arg_list opt_sort_clause ')'` | `makeFuncCall` + `agg_order` + `agg_distinct = true` |
| 2152 | `within_group_clause: WITHIN GROUP ( sort_clause )` | 返回 `sort_clause`；与聚合内 ORDER BY / DISTINCT / VARIADIC 的互斥检查在 `func_expr` |
| 2156 | `window_clause: WINDOW window_definition_list` | `SelectStmt.windowClause`（`Node::WindowDef` 列表） |
| 2157–2158 | `window_definition_list` ×2 | `list_make1` / `lappend` → `Vec<Node>` |
| 2159 | `window_definition: ColId AS window_specification` | `WindowDef.name = $1`（location 保持规格左括号） |
| 2160、2161、2162 | `over_clause` ×3 | `OVER (…)` 直传规格；`OVER ColId` 构造 `name` + `FRAMEOPTION_DEFAULTS`；空 → `None` |
| 2164 | `window_specification: '(' … ')'` | 装配 `refname`/`partitionClause`/`orderClause`/frame 三字段，`location = @1`（`(`） |
| 2165、2166 | `opt_existing_window_name` ×2 | `ColId` 名 / 空串哨兵（转 `Option<String>`） |
| 2167、2168 | `opt_partition_clause` ×2 | `expr_list` / 空 `Vec` |
| 2169–2172 | `opt_frame_clause` ×4 | `RANGE`/`ROWS`/`GROUPS` + extent + exclusion；空形态 `FRAMEOPTION_DEFAULTS` |
| 2173、2174 | `frame_extent` ×2 | 单边界补 `END_CURRENT_ROW`；`BETWEEN` 合并（`n2 << 1`）并按上游逐条拒绝非法组合 |
| 2175–2179 | `frame_bound` ×5 | `UNBOUNDED PRECEDING/FOLLOWING`、`CURRENT ROW`、`a_expr PRECEDING/FOLLOWING`（offset 进 `startOffset`） |
| 2180–2184 | `opt_window_exclusion_clause` ×5 | `FRAMEOPTION_EXCLUDE_*` 位；`NO OTHERS`/空 → `0` |
| 2070 | `func_expr: func_application within_group_clause filter_clause over_clause` | 互斥检查后写 `agg_order`/`agg_within_group`/`agg_filter`/`over` |

#### 第十三片新增直译（19 条）

编号写法同 §5.1。其中 12 条原为显式拒绝臂，7 条由 `TODO(adapt)` 桩改为直译。

| 用户号/yyn | 产生式族 | 翻译要点 |
|---|---|---|
| 1805、1806 | `joined_table` 的 NATURAL ×2 | `is_natural = true`，`using/quals` 留空 |
| 1826 | `join_qual: USING '(' name_list ')' …` | `JoinQual::Using { columns, alias }` |
| 1591、1593 | `insert_rest: [cols] OVERRIDING override_kind VALUE_P SelectStmt` ×2 | `OverrideKind::from_code($n)` 写入 `override_kind` |
| 1594 | `insert_rest: DEFAULT VALUES` | `select_stmt = Node::Empty`（上游 `NULL`） |
| 1600、1601 | `opt_on_conflict` ×2 | `Node::OnConflictClause`（`DO UPDATE` / `DO NOTHING`） |
| 1602–1604 | `opt_conf_expr` ×3 | `InferClause`（`(index_params) [WHERE]` / `ON CONSTRAINT` / 空） |
| 1596、1597 | `override_kind: USER` / `SYSTEM_P` | 上游数值码 1 / 2 |
| 1609 | `using_clause: USING from_list` | `DELETE … USING` 直译 |
| 1631 | `set_clause: '(' set_target_list ')' '=' a_expr` | 每列构造 `MultiAssignRef { source, colno, ncolumns }` |
| 905、907 | `object_type_any_name: VIEW` / `INDEX` | `ObjectType::{View,Index}` |
| 895、896 | `DROP INDEX CONCURRENTLY …` ×2 | `DropStmt { remove_type: Index, concurrent: true }` |

#### 5.1.2 第十四片新增直译（47 条）

编号写法同 §5.1；用户号按本片重生成后的 `gram_adapt.y` 规则序（新增 2 条
`ViewStmt` 产生式导致后续规则号顺延，故不逐条列用户号，按产生式族对账）。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `ColConstraintElem: CHECK …` / `ConstraintElem: CHECK …` | 2 | `Constraint { Check, raw_expr, is_no_inherit }` |
| `ColConstraintElem: REFERENCES …` / `ConstraintElem: FOREIGN KEY …` | 2 | FK 七字段 + `KeyActions` |
| `generated_when: ALWAYS / BY DEFAULT` | 2 | `'a'` / `'d'` 字符码 |
| `key_actions` ×5 / `key_update` / `key_delete` / `key_action` ×5 | 12 | `KeyActions` / `KeyAction`（NO ACTION/RESTRICT/CASCADE/SET NULL/SET DEFAULT） |
| `CreateAsStmt` ×2 / `create_as_target` / `opt_with_data` ×3 | 6 | `CreateTableAsStmt` + `IntoClause`；`WITH NO DATA` |
| `ViewStmt` 普通 / OR REPLACE | 2 | `ViewStmt { view, aliases, query, replace }` |
| `stmt: ViewStmt` / `stmt: RenameStmt` 转发 | 2 | 校验节点类型后透传 |
| `alter_table_cmd: ALTER COLUMN … SET/DROP DEFAULT` / `ALTER COLUMN … TYPE …` / `ADD TableConstraint` | 3 | `ColumnDefault` / `AlterColumnType` / `AddConstraint` |
| `alter_column_default` ×2 / `alter_using` ×2 / `opt_set_data` ×2 / `opt_collate_clause` 空臂 | 7 | `SET/DROP DEFAULT`、`USING`、`SET DATA` 噪音词 |
| `RenameStmt: ALTER TABLE RENAME TO` ×2 / `RENAME [COLUMN]` ×2 / `ALTER VIEW RENAME TO` ×2 | 6 | `RenameStmt` 六字段 |
| `index_elem` 表达式 ×2 / `index_including_params` ×2 / `opt_include` / `opt_collate` 非空 / `access_method_clause` / `IndexStmt` ×2 | 9 | 表达式键、`INCLUDE`、`COLLATE`、`USING method`、`WHERE` |

> 另：`OptPartitionSpec` / `into_clause` 的空臂改为 `Option<Box<Node>>`
> 以压小 `core_YYSType`（生成器栈帧 1.82 MiB → 1.78 MiB），语义不变。

#### 第十六片新增直译（45 条）

编号写法同 §5.1（用户号按产生式族对账，详见 §4.15）。其中 36 条由
`TODO(adapt)` 桩转正、9 条由显式拒绝臂转正。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `a_expr SIMILAR TO a_expr [ESCAPE a_expr]` / `NOT_LA SIMILAR …` ×4 | 4 | `AExprKind::Similar`（`"~"`/`"!~"`）+ `similar_to_escape` 包装（原显式拒绝臂） |
| `a_expr IS [NOT] DISTINCT FROM a_expr` / `b_expr …` ×4 | 4 | `AExprKind::{Distinct,NotDistinct}` + `name = "="`（原显式拒绝臂） |
| `a_expr AT TIME ZONE a_expr` | 1 | `FuncCall(pg_catalog.timezone, [zone, expr], SqlSyntax, @2)`（原显式拒绝臂） |
| `COALESCE` / `NULLIF` / `GREATEST` / `LEAST` | 4 | `CoalesceExpr` / `A_Expr(Nullif)` / `MinMaxExpr`（新 AST 节点 ×2） |
| `EXTRACT` / `SUBSTRING` ×2 / `TRIM` ×4 / `POSITION` / `OVERLAY` ×2 | 10 | `FuncCall` SqlSyntax 形态 + 同名 ExplicitCall 通用形态 |
| `extract_list` / `extract_arg` ×8 | 9 | 字段名 `makeStringConst($1, @1)`；关键字/IDENT/Sconst 均 `$$ = $1` |
| `substr_list` ×5 / `trim_list` ×3 / `position_list` / `overlay_list` ×2 | 11 | FOR 哨兵（`makeIntConst(1,-1)` + `int4` TypeCast）、chars 追加尾部、POSITION 反转 |
| `func_arg_list_opt` ×2 | 2 | `$$ = $1` / `Vec::new()` |
| `func_expr` / `func_expr_windowless` 门 | 2 | 放行 `TypeCast | FuncCall | CoalesceExpr | MinMaxExpr | AExpr(Nullif)`；拒绝文案列明放行清单 |

> 另（栈帧）：`<istmt>`/`<onconflict>`/`<with>`/`<jqual>` 四个 union
> 成员改为堆承载（`Box<Node>` / `Option<Box<Node>>` / `Box<JoinQual>`），
> union 2,184 → 1,352 字节，生成器栈帧 ~2.05 MiB → ~1.45 MiB；语义不变
> （见 §4.15）。

#### 第十七片新增直译（35 个动作臂）

编号写法同 §5.1（用户号按产生式族对账，详见 §4.16）。其中 26 条由
`TODO(adapt)` 桩转正、8 条由显式拒绝臂转正、1 条已直译臂（`WITH
RECURSIVE`）移除自引用拒绝检查。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `with_clause: WITH RECURSIVE cte_list` | 1 | 移除 `query_references_relation` 拒绝；递归体 = 集合运算 `SelectStmt`，AST 与普通 WITH 同构（已直译臂改写） |
| `opt_search_clause` 的 SEARCH DEPTH/BREADTH ×2 | 2 | `CTESearchClause { search_col_list, search_breadth_first, search_seq_column, location:@1 }`（原显式拒绝臂） |
| `opt_cycle_clause` 的 CYCLE ×2 | 2 | `CTECycleClause`；短形态 `makeBoolAConst(true/false, -1)` 哨兵（原显式拒绝臂） |
| `sub_type` ×3（ANY/SOME/ALL） | 3 | 上游枚举序号经 `<ival>`（`SubLinkType::code/from_code`）；SOME 同 ANY |
| `all_Op` ×2（`Op` / `MathOp`） | 2 | 运算符原文（`<str>`） |
| `MathOp` ×12 | 12 | 12 个内建运算符拼写还原（`+ - * / % ^ < > = <= >= <>`） |
| `subquery_Op` ×6 | 6 | 运算符名列表：`all_Op` / `OPERATOR (any_operator)` / LIKE 族映射 `~~`·`!~~`·`~~*`·`!~~*` |
| `any_operator` ×2 | 2 | 名列表；`ColId '.' any_operator` → `lcons`（限定运算符 `schema.op`） |
| `a_expr subquery_Op sub_type select_with_parens` | 1 | `SubLink { Any|All, operName: [op], testexpr, location:@2 }`（原显式拒绝臂；`IN` 特例 operName=NIL 不变） |
| `a_expr subquery_Op sub_type '(' a_expr ')'` | 1 | `A_Expr { OpAny|OpAll, name: 运算符名列表, location:@2 }`（`make_a_expr` 镜像 `makeA_Expr`；原显式拒绝臂） |
| `c_expr: ARRAY select_with_parens` | 1 | `SubLink { Array, testexpr: NULL, operName: NIL, location:@1 }`——PG 16 产物即 SubLink，无独立节点族（原显式拒绝臂） |
| `where_or_current_clause: WHERE CURRENT_P OF cursor_name` | 1 | `CurrentOfExpr { cvarno: 0, cursor_name: Some, cursor_param: 0 }`（原显式拒绝臂） |
| `cursor_name: name` | 1 | `$$ = $1`（`<str>` 载荷） |

> 栈帧：本片未新增 `CoreYySType` 成员（新载荷全部走既有 `<node>` /
> `<list>` / `<str>` / `<ival>` 槽），union 维持 1,352 字节，`yyparse`
> 栈帧维持 ~1.45 MiB 量级（见 §4.16）。

#### 第十八片新增直译（68 条直译动作臂 + 2 门臂 + 5 新拒绝）

编号写法同 §5.1（产生式族对账，详见 §4.17）。其中 60 条由 `TODO(adapt)`
桩转正、8 条由显式拒绝臂转正（a_expr/b_expr `IS [NOT] DOCUMENT` ×4、
`IS [NOT] … NORMALIZED` ×4）；另有 5 条静默桩转为精确显式拒绝
（SQL/JSON 构造器族，见 §5.1.1 补充）；`func_expr` /
`func_expr_windowless` 门 ×2 为已直译臂扩放行清单与文案。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `a_expr` / `b_expr IS [NOT] DOCUMENT_P` ×4 | 4 | `XmlExpr { IsDocument, args:[x], location:@2 }`；NOT 外包同位置 BoolExpr（原显式拒绝臂；b_expr 形态覆盖 CHECK/DEFAULT 上下文） |
| `a_expr IS [NOT] [unicode_normal_form] NORMALIZED` ×4 | 4 | `FuncCall(pg_catalog.is_normalized, [x[, form]], SqlSyntax, @2)`；形式 = `makeStringConst("NFC"…, @n)`；NOT 同位置包装（原显式拒绝臂） |
| `func_expr_common_subexpr`：SQL 值函数族 | 15 | `SQLValueFunction { op, typmod, location:@1 }`：CURRENT_DATE / CURRENT_TIME[(p)] / CURRENT_TIMESTAMP[(p)] / LOCALTIME[(p)] / LOCALTIMESTAMP[(p)] / CURRENT_ROLE / CURRENT_USER / SESSION_USER / USER / CURRENT_CATALOG / CURRENT_SCHEMA（原桩） |
| `func_expr_common_subexpr: SYSTEM_USER` | 1 | 上游不属值函数族：`FuncCall(pg_catalog.system_user, NIL, SqlSyntax, @1)`（原桩） |
| `func_expr_common_subexpr: COLLATION FOR '(' a_expr ')'` | 1 | `FuncCall(pg_catalog.pg_collation_for, [x], SqlSyntax, @1)`（原桩） |
| `func_expr_common_subexpr: NORMALIZE…` ×2 | 2 | `FuncCall(pg_catalog.normalize, …, SqlSyntax, @1)`（原桩） |
| `func_expr_common_subexpr: TREAT '(' a_expr AS Typename ')'` | 1 | 上游产物是 FuncCall（类型名末段 + pg_catalog，ExplicitCall，@1），**不是 TypeCast**；末段非 String 显式拒绝（原桩） |
| `func_expr_common_subexpr`：XMLCONCAT/XMLELEMENT ×4/XMLFOREST/XMLPARSE/XMLPI ×2/XMLROOT | 10 | `XmlExpr` 各 op（makeXmlExpr 等价构造；XMLELEMENT 4 形态含 XMLATTRIBUTES/expr_list 组合）（原桩） |
| `func_expr_common_subexpr: XMLSERIALIZE…` | 1 | `XmlSerialize { xmloption, expr, typeName, indent, location:@1 }`（PG 16 独立节点）（原桩） |
| `func_expr_common_subexpr: XMLEXISTS '(' c_expr xmlexists_argument ')'` | 1 | `FuncCall(pg_catalog.xmlexists, [doc, passing], SqlSyntax, @1)`（原桩） |
| `xmlexists_argument` ×4 | 4 | PASSING c_expr；BY REF/VALUE 装饰仅语法（上游动作即丢弃）（原桩） |
| `xml_root_version` ×2 | 2 | `VERSION a_expr` 原样；`VERSION NO VALUE` = `makeNullAConst(-1)` 哨兵（原桩） |
| `opt_xml_root_standalone` ×4 | 4 | `makeIntConst(XML_STANDALONE_YES/NO/NO_VALUE/OMITTED, -1)` 哨兵（原桩） |
| `xml_attributes` / `xml_attribute_list` ×2 / `xml_attribute_el` ×2 | 5 | `ResTarget { name: Some|None, val, location:@1 }`（`XmlExpr.named_args` 元素，`<target>` 槽）（原桩） |
| `document_or_content` ×2 | 2 | `XmlOptionType` 枚举序号（`<ival>` 通道，`from_code`）（原桩） |
| `xml_indent_option` ×3 / `xml_whitespace_option` ×3 | 6 | `<boolean>` 载荷（XMLPARSE 缺省 = STRIP）（原桩） |
| `unicode_normal_form` ×4 | 4 | 上游 C 字面量大写 `"NFC"/"NFD"/"NFKC"/"NFKD"`（`<str>` 载荷）（原桩） |
| `func_expr_common_subexpr: JSON_OBJECT '(' func_arg_list ')'` | 1 | legacy `FuncCall(pg_catalog.json_object, args, ExplicitCall, @1)`（原桩） |
| `func_expr` / `func_expr_windowless` 门 ×2 | 2 | 放行清单扩 `SQLValueFunction`/`XmlExpr`/`XmlSerialize`；文案补 `SQL value functions, XML expressions`（已直译臂改写） |

#### 第十九片新增直译（61 个动作臂）

编号写法同 §5.1（产生式族对账，详见 §4.18）。其中 42 条由 `TODO(adapt)`
桩转正、19 条由显式拒绝臂转直译（下表注明）。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `table_ref: [LATERAL_P] func_table func_alias_clause` ×2 | 2 | `RangeFunction` 装配 alias/coldeflist（原显式拒绝臂）；LATERAL 置 `lateral = true` |
| `table_ref: LATERAL_P select_with_parens opt_alias_clause` | 1 | `RangeSubselect { lateral: true }`，location 锚 LATERAL（原显式拒绝臂） |
| `alias_clause: [AS] ColId '(' name_list ')'` ×2 | 2 | `Alias { aliasname, colnames }`（原显式拒绝臂；`colnames` 改 `Vec<Node>`） |
| `func_alias_clause` ×5 | 5 | 上游二元素 List 镜像 `[Node::Alias|Empty, Node::List(coldefs)]`（原桩） |
| `func_table: func_expr_windowless opt_ordinality` / `ROWS FROM (…)` | 2 | `RangeFunction`；functions 元素 = `(funcexpr, coldeflist)` 对（原桩） |
| `rowsfrom_item` / `rowsfrom_list` ×2 / `opt_col_def_list` ×2 | 5 | `<list>` 槽位承载二元素 List，`rowsfrom_list` 包装为 `Node::List`（原桩） |
| `opt_ordinality` ×2 | 2 | `WITH ORDINALITY` → `<boolean>`（原桩） |
| `OptTableFuncElementList` ×2 / `TableFuncElementList` ×2 / `TableFuncElement` | 5 | `ColumnDef { colname, typeName, collClause, is_local: true }`（原桩） |
| `into_clause: INTO OptTempTableName` | 1 | `IntoClause`（复用 CTAS 节点；原显式拒绝臂） |
| `OptTempTableName` ×9 | 9 | `'p'/'t'/'u'` + `inh = true`（对齐上游 `makeRangeVar`）；GLOBAL TEMP 的弃用 WARNING 丢弃（受控偏差）（原桩） |
| `simple_select: TABLE relation_expr` | 1 | 合成目标列 `*`（location = -1 哨兵）（原显式拒绝臂） |
| `for_locking_items` ×2 | 2 | 列表直译（原显式拒绝臂；多个 FOR 子句归并同一列表） |
| `for_locking_item` / `for_locking_strength` ×4 / `locked_rels_list` ×2 / `opt_nowait_or_skip` ×3 | 10 | `LockingClause`；`LCS_*` 1..=4、`LockWaitPolicy` 0..=2 走 `<ival>` |
| `qualified_name_list` ×2 | 2 | `Node::RangeVar` 列表（`inh = true`）（原桩） |
| `group_by_item` 的 grouping set 分支 ×4 | 4 | `$$ = $1` 透传 `GroupingSet`（原显式拒绝臂） |
| `empty_grouping_set` / `rollup_clause` / `cube_clause` / `grouping_sets_clause` | 4 | `make_grouping_set`（原显式拒绝臂） |
| `c_expr: GROUPING '(' expr_list ')'` | 1 | `GroupingFunc { args, location }`（原显式拒绝臂） |
| `sortby: a_expr USING qual_all_Op opt_nulls_order` | 1 | `SortBy { Using, useOp, location = @3 }`（原显式拒绝臂） |
| `qual_all_Op` ×2 | 2 | 运算符名列表：`all_Op` → `[String]`；`OPERATOR (any_operator)` → 限定名列表（原桩） |



#### 第二十片新增直译（240 个动作臂 + 90 个新拒绝门臂）

编号写法同 §5.1（产生式族对账，详见 §4.19）。全部 240 条由 `TODO(adapt)`
桩转正；动作体集中在 `src/dialect/pg/actions.rs`（帧槽辅助，DEVIATIONS
D-41）。

| 产生式族 | 条数 | 翻译要点 |
|---|---|---|
| `TransactionStmt` ×12 | 12 | `TransactionStmt{kind, options, savepoint_name, gid, chain}`（ABORT→ROLLBACK、END→COMMIT 与上游同 kind） |
| `TransactionStmtLegacy` ×2 | 2 | `BEGIN [modes]`→BEGIN、`END [chain]`→COMMIT |
| `transaction_mode_item` ×5 | 5 | `TransactionCmd`（`makeDefElem` 镜像，D-41）；`iso_level` 走 `<str>` |
| `transaction_mode_list` ×3 / `transaction_mode_list_or_empty` | 4 | 逗号/空格两种分隔同归一列表 |
| `opt_transaction_chain` ×3 | 3 | `<boolean>`：AND CHAIN=true、其余 false |
| `VariableSetStmt` ×3 | 3 | `SET [SESSION|LOCAL] set_rest` → `is_local` |
| `set_rest` ×2 / `generic_set` ×4 / `set_rest_more` ×11 | 17 | VAR_SET_VALUE/DEFAULT/CURRENT/MULTI；`TIME ZONE`/`NAMES`/`SCHEMA`/`ROLE`/`SESSION AUTHORIZATION`/`XML OPTION`/`TRANSACTION SNAPSHOT` 特形；`CATALOG` 上游同文案拒绝 |
| `VariableResetStmt` / `reset_rest` ×4 / `generic_reset` ×2 | 7 | VAR_RESET/RESET_ALL（同一节点类型） |
| `VariableShowStmt` ×5 | 5 | `SHOW name/TIME ZONE/TRANSACTION ISOLATION LEVEL/SESSION AUTHORIZATION/ALL` |
| `opt_encoding` ×3 / `iso_level` ×4 / `var_name` ×2 / `var_value` ×2 / `var_list` ×2 / `opt_boolean_or_string` ×4 / `SignedIconst` ×3 / `zone_value` ×7 / `type_list` ×2 | 28 | 通用辅助规则；`zone_value` 的秒精度 INTERVAL 形态显式拒绝 |
| `FetchStmt` ×2 / `fetch_args` ×16 | 18 | `FetchStmt{direction, howMany, portalname, ismove}`；`FETCH_ALL` = `i64::MAX` |
| `ClosePortalStmt` ×2 / `DeclareCursorStmt` / `cursor_options` ×6 / `opt_hold` ×3 | 12 | `CURSOR_OPT_*` 位；上游恒附加 FAST_PLAN 0x0100 |
| `VacuumStmt` ×2 / `AnalyzeStmt` ×2 / `vacuum_relation` / `vacuum_relation_list` ×2 / `opt_vacuum_relation_list` ×2 | 9 | `DefElem` 选项 + `VacuumRelation`；legacy 旗标与括号形态同形 |
| `utility_option_list` ×2 / `utility_option_elem` / `utility_option_name` ×3 / `utility_option_arg` ×3 / `opt_analyze` ×2 / `opt_verbose` ×2 / `opt_full` ×2 / `opt_freeze` ×2 | 17 | `makeDefElem` 镜像；`opt_boolean_or_string` → `Node::String` |
| `ExplainStmt` ×4 | 4 | legacy `ANALYZE [VERBOSE]` 与括号选项；ExplainableStmt 桩 → Empty 门拒绝 |
| `prep_type_clause` ×2 / `PrepareStmt` / `execute_param_clause` ×2 / `ExecuteStmt` ×3 / `DeallocateStmt` ×4 | 12 | CTAS-EXECUTE ×2 按上游 cram 进 `CreateTableAsStmt`；MERGE 桩 → 门拒绝 |
| `LockStmt` / `opt_lock` ×2 / `lock_type` ×8 / `opt_nowait` ×2 / `relation_expr_list` ×2 | 15 | LOCKMODE 1..=8（`lockdefs.h`），缺省 AccessExclusiveLock |
| `NotifyStmt` / `notify_payload` ×2 / `ListenStmt` / `UnlistenStmt` ×2 / `DiscardStmt` ×5 | 11 | `UNLISTEN '*'` → conditionname NULL；`TEMPORARY`→TEMP 同形 |
| `CreateSeqStmt` ×2 / `AlterSeqStmt` ×2 / `OptSeqOptList` ×2 / `SeqOptList` ×2 / `SeqOptElem` ×16 / `NumericOnly` ×4 | 28 | `DefElem` 选项族；`doNegateFloat` 镜像；`as` → `Node::TypeName` |
| `CreateSchemaStmt` ×4 / `OptSchemaEltList` ×2 / `RoleSpec` ×4 / `auth_ident` ×2 | 12 | 内嵌子语句显式拒绝（IF NOT EXISTS 沿用上游文案）；`public` 特判/`none` 保留名报错 |
| `object_type_any_name` 的 SEQUENCE / `drop_type_name` 的 SCHEMA / `OptTemp` ×7 | 9 | DROP SEQUENCE / DROP SCHEMA 转正；`'t'/'u'`（GLOBAL WARNING 丢弃，D-41） |
| `stmt:` 拒绝门 ×90 | 90（新臂） | 未译 utility/DDL 在入口显式拒绝，不再静默空语句（清单见 §4.19） |

#### 第二十六片新增直译（70 条桩转正 + 8 条门臂改写）

| 产生式族 | 条数 | 要点 |
|---|---|---|
| `CreateTrigStmt` ×2 | 2 | mirror `parsenodes.h` REL_16_16 全字段；events/columns 经 `list_make2(makeInteger(bits), cols)` 协议展开；约束形态 `processCASbits` 镜像（NOT VALID / NO INHERIT 沿用 `process_cas_bits` 显式拒绝口径，DEVIATIONS D-42 占位符同形） |
| `TriggerActionTime` ×3 | 3 | `TRIGGER_TYPE_{BEFORE|AFTER|INSTEAD}` 位标志（`<ival>` 通道） |
| `TriggerEvents` ×2 / `TriggerOneEvent` ×5 | 7 | OR 臂位或合并 + 上游同文案 `duplicate trigger events specified`（`parser_yyerror` 无位置）；INSERT/DELETE/UPDATE[` OF columnList`]/TRUNCATE |
| `TriggerReferencing` ×2 / `TriggerTransitions` ×2 / `TriggerTransition` / `TransitionOldOrNew` ×2 / `TransitionRowOrTable` ×2 / `TransitionRelName` | 9 | `TriggerTransition` 节点（`name`/`isNew`/`isTable`；ROW/TABLE 均须显式拼写，上游同） |
| `TriggerForSpec` ×2 / `TriggerForType` ×2 | 4 | 缺省 STATEMENT——AST 与显式 `FOR [EACH] STATEMENT` 同形 |
| `TriggerWhen` ×2 | 2 | `WHEN (a_expr)` / EMPTY → `Node::Empty` |
| `TriggerFuncArgs` ×3 / `TriggerFuncArg` ×4 | 7 | Iconst `psprintf("%d")` 十进制串 / FCONST / Sconst / ColLabel 同为 `Node::String` |
| `OptConstrFromTable` ×2 | 2 | `<range>` 通道零值（relname 空）承载上游 NULL；`FROM qualified_name` → `constrrel` |
| `CreateEventTrigStmt` ×2 / `event_trigger_when_list` ×2 / `event_trigger_when_item` / `event_trigger_value_list` ×2 | 7 | `whenclause` 为 `DefElem(ColId, Node::List(Sconst 列表))` 列表；`FUNCTION_or_PROCEDURE` 同 AST |
| `AlterEventTrigStmt` / `enable_trigger` ×4 | 5 | `tgenabled` 字符码 'O'/'R'/'D'/'A'（`<chr>`→`<ival>`，D-42）；门改节点门 |
| `RuleStmt` / `RuleActionList` ×3 / `RuleActionMulti` ×2 / `RuleActionStmtOrEmpty` ×2 / `event` ×4 / `opt_instead` ×3 | 15 | `RuleStmt` mirror 全字段；`event` 判别值映射既有 `ast::CmdType`；空语句按上游丢弃；`ALSO` 与缺省同 AST |
| `ALTER TRIGGER … RENAME TO`（`RenameStmt` 臂） | 1 | `renameType = OBJECT_TRIGGER`；门文案扩 TRIGGER |
| `ALTER TRIGGER … [NO] DEPENDS ON EXTENSION`（`AlterObjectDependsStmt` 臂）+ `opt_no` ×2 | 3 | 本片唯一翻译的 `AlterObjectDependsStmt` 形态；其余 5 臂仍桩经节点门拒绝 |
| `drop_type_name` EVENT TRIGGER 臂 / `object_type_name_on_any_name` TRIGGER 臂 | 2 | `ObjectType::{EventTrigger|Trigger}`；DROP TRIGGER 的 objects = `lappend(any_name, makeString(name))` |

### 5.1.1 显式拒绝臂（现存 128 + 第二十片 `stmt:` 门 90（见 §4.19，不计入本表）= 149 + 第十四片 8 条 + 第十八片 5 条 − 第十九片转直译 19 条 − 第二十二片转直译 15 条 − 第二十三片转直译 1 条（`TableElement: TableLikeClause`）− 第二十三片门退役 1 条（`CreateStmt` OF 桩）− 第二十六片转直译 2 条（`drop_type_name` EVENT TRIGGER / `object_type_name_on_any_name` TRIGGER）− 第二十六片门放行 2 条（`drop_type_name` 两门扩 EVENT TRIGGER 文案更新）− 第二十七片转直译 1 条（`object_type_name_on_any_name` POLICY）− 第二十七片门放行 2 条（on_any_name 两门扩 TRIGGER/POLICY 文案更新）− 第二十八片门放行 3 条（`object_type_any_name` STATISTICS 臂转直译 + DropStmt 两门扩 STATISTICS 文案更新；14 条 `stmt:` 门同改节点门，原位改写不净减）− 第二十九片门放行 3 条（`drop_type_name` 两门扩 SERVER/FOREIGN DATA WRAPPER/PUBLICATION 文案更新；17 条 `stmt:` 门同改节点门，原位改写不净减）− 第三十片门退役 3 条（`RenameStmt`/`AlterObjectSchemaStmt`/`AlterOwnerStmt` 三门随全臂转译改直通成员，净减 3 臂）− 第三十一片转直译 1 条（`table_ref` TABLESAMPLE 臂转直译；10 条 `stmt:` 门同改节点门，原位改写不净减）− 第三十二片退役 4 条（`table_ref` XMLTABLE ×2、`column_compression` ×2 转直译；另 9 条内部 parser mode TODO 桩转显式拒绝、7 条 `stmt:`/门改节点门或退役，原位改写不净减）− 第三十四片转直译 8 条（`OptWith` ×1、`opt_check_option` ×3、`DropStmt` `TYPE`/`DOMAIN` ×4；recursive 视图专属文案 2 处 yyerror 新增不净减），不计入已翻译）

| 用户号 / 产生式族 | 条数 | 行为 |
|---|---|---|
| 1792、1793 `table_ref`（XMLTABLE ×2；第三十二片转直译；TABLESAMPLE 自第三十一片起直译） | 0 | XMLTABLE 两臂自第三十二片起直译为 `RangeTableFunc`（§4.32）；FROM 子查询自第九片起直译；函数表/LATERAL 子查询/LATERAL 函数表自第十九片起直译；TABLESAMPLE 自第三十一片起直译 |
| `a_expr` 其余 3 条运算符/谓词（`row OVERLAPS row` / UNIQUE select 谓词 / `DEFAULT` SetToDefault；SIMILAR ×4 / IS DISTINCT ×2 / AT TIME ZONE ×1 自第十六片起直译，子查询 ANY/ALL ×2 自第十七片起直译，IS DOCUMENT ×2 / IS NORMALIZED ×4 自第十八片起直译，IS JSON ×2 自第二十二片起直译） | 3 | `a_expr form is not supported` |
| `c_expr` 其余 1 条（PARAM opt_indirection——`ParamRef` 未建模；子查询 indirection / `ARRAY array_expr` 数组字面量自第二十二片起直译，`= ANY|ALL (ARRAY[…])` 随之转正；GROUPING 自第十九片起直译，`ARRAY select_with_parens` 自第十七片起直译） | 1 | `c_expr form is not supported`；case/显式行/隐式行 3 条自第十一片起直译 |
| 2026、2034、2043–2046 `b_expr`（qual_Op ×2 自第二十二片起直译，从本表移除；IS [NOT] DISTINCT 自第十六片起直译，IS [NOT] DOCUMENT ×2 自第十八片起直译） | 0 | （TYPECAST/`^` 自第十一片起直译） |
| 2063、2064 `func_application`（VARIADIC ×2） | 2 | `VARIADIC function arguments are not supported`（DISTINCT 自第十二片起直译） |
| 2223、2224 `func_arg_expr` 命名实参（`:=` / `=>`） | 2 | `named function arguments are not supported` |
| 2069 `func_expr`（JSON 聚合；自第二十二片起直译，从本表移除） | 0 | `json_aggregate_func` 直译为 `JsonObjectAgg`/`JsonArrayAgg`（common_subexpr 门自第十一片起逐步放行；SQL 值函数/XML 表达式自第十八片起放行，防御性文案补 `SQL value functions, XML expressions`） |
| 2073 `func_expr_windowless`（JSON 聚合；自第二十二片起直译，从本表移除） | 0 | 同上 |
| `func_expr_common_subexpr` 的 SQL/JSON 构造器 ×5（自第二十二片起直译，从本表移除） | 0 | `JSON_OBJECT` ×2 → `JsonObjectConstructor`、`JSON_ARRAY` ×3 → `JsonArrayConstructor`/`JsonArrayQueryConstructor`（`Json*` 节点族第二十二片建模；`func_expr`/`func_expr_windowless` 白名单门同步扩容） |
| 1694、1695 `opt_search_clause` 的 SEARCH DEPTH/BREADTH | 2 | `SEARCH clause in CTE is not supported`（锚 `@1`；自第十七片起直译） |
| 1697、1698 `opt_cycle_clause` 的 CYCLE ×2 | 2 | `CYCLE clause in CTE is not supported`（锚 `@1`；自第十七片起直译） |
| 1702 `into_clause: INTO OptTempTableName` | 1 | 自第十九片起直译（`IntoClause`），从拒绝清单移除 |
| 1729 `sortby: a_expr USING qual_all_Op …` | 1 | 自第十九片起直译（`SortBy.useOp`），从拒绝清单移除 |
| 1738 `limit_clause: LIMIT a ',' b` | 1 | `LIMIT #,# syntax is not supported`（上游同文案；第十九片复核上游 REL_16_16 保持禁用，维持拒绝） |
| 1749、1750 `select_fetch_first_value: '+'/'-' I_or_F_const` | 2 | `signed FETCH/OFFSET value is not supported` |
| 1853 `where_or_current_clause: WHERE CURRENT_P OF cursor_name` | 1 | `WHERE CURRENT OF is not supported`（锚 WHERE；自第十七片起直译） |
| 468 `TableElement: TableLikeClause` | 0 | 自第二十三片起直译（`TableLikeClause` 位掩码 + canonical 全列出），从本表移除 |
| 487、488 `ColConstraint: COLLATE any_name` / `ConstraintAttr` | 2 | `COLLATE is not supported` / `constraint attributes are not supported` |
| 495 `ColConstraintElem: GENERATED … AS '(' a_expr ')' STORED` | 1 | `GENERATED column is not supported`（锚 `GENERATED`；CHECK/REFERENCES/IDENTITY 自第十四片起直译） |
| 525、527、528 `ConstraintElem: UNIQUE ExistingIndex / PRIMARY KEY ExistingIndex / EXCLUDE` | 3 | `USING INDEX` / `EXCLUDE` 文案；`ExistingIndex` 先拒绝（CHECK/FOREIGN KEY 自第十四片起直译） |
| 537 `opt_c_include: INCLUDE (…)` | 1 | `INCLUDE is not supported` |
| 561 `OptInherit: INHERITS (…)` | 1 | `INHERITS is not supported` |
| 565 `PartitionSpec: PARTITION BY …` | 1 | `PARTITION BY is not supported` |
| 571 `table_access_method_clause: USING name` | 1 | `USING table access method is not supported` |
| 573 `OptWith: WITH reloptions` | 0 | 第三十四片转直译：`CreateStmt.options` / CTAS `IntoClause.options`（`WITH (…)` canonical；`WITHOUT OIDS` 仍归一 NIL） |
| 576–578 `OnCommitOption` 的 3 个非空形态 | 3 | `ON COMMIT is not supported` |
| 580 `OptTableSpace: TABLESPACE name` | 1 | `TABLESPACE is not supported` |
| 582 `OptConsTableSpace: USING INDEX TABLESPACE name` | 1 | `USING INDEX TABLESPACE is not supported` |
| 584 `ExistingIndex: USING INDEX name` | 1 | `USING INDEX is not supported` |
| 695 `create_generic_options: OPTIONS (…)` | 1 | `OPTIONS is not supported` |
| 800 `ConstraintAttributeSpec` 非空形态 | 1 | `constraint attributes are not supported`（锚属性） |
| 893–902 中其余 2 条 `DropStmt`（897–900 `TYPE`/`DOMAIN` ×4 第三十四片转直译；余 `drop_type_name` 两臂） | 2 | `only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA WRAPPER/PUBLICATION is supported for name-list object types`（`drop_type_name` 两臂，第二十片扩 SCHEMA、第二十五片扩 ACCESS METHOD、第二十六片扩 EVENT TRIGGER、第二十九片扩 SERVER/FOREIGN DATA WRAPPER/PUBLICATION）；`object_type_any_name` 两臂文案为 `only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported`（第二十片扩 SEQUENCE、第二十八片扩 STATISTICS） |
| 1082 `index_elem_options` 第二形态（opclass + reloptions） | 1 | `index operator class is not supported` |
| 372 `opt_reloptions: WITH reloptions` | 1 | `WITH storage parameters are not supported` |
| 1184 `opt_definition: WITH definition` | 1 | `WITH storage parameters are not supported` |
| 138 `opt_qualified_name: any_name` | 1 | `operator class is not supported` |
| 1878–1880、1881–1882 `Typename` 的 SETOF / ARRAY ×4 | 5 | `SETOF types…` / `array types…` |
| 1883–1884 `opt_array_bounds` 非空 ×2 | 2 | `array types are not supported` |
| 1888、1891–1892 `SimpleTypename` 的 BIT（自第二十二片起直译，从本表移除）/ INTERVAL ×2 | 2 | `INTERVAL types…`（Bit 族直译为 bit/varbit TypeName） |
| 1898 `GenericType` 的限定名形态 | 1 | `qualified type names are not supported` |
| 1905–1907、1908–1909 `Numeric` 的 REAL/FLOAT/DOUBLE/DECIMAL/DEC | 5 | `floating-point types…` / `DECIMAL…` / `DEC…` |
| 1926–1927、1929–1931 `character` 的非 VARCHAR ×5 | 5 | `CHARACTER/CHAR/NATIONAL/NCHAR is not supported (use VARCHAR)` |
| 1936–1937 `ConstDatetime` 的 TIME ×2 | 2 | `TIME types are not supported` |
| 1938 `ConstInterval: INTERVAL` | 1 | `INTERVAL types are not supported` |
| 2340 `AexprConst: func_name '(' func_arg_list … ')' Sconst` | 1 | `type modifier in typed literal is not supported`（第十一片新增） |
| 2342、2343 `AexprConst: ConstInterval Sconst opt_interval` / `ConstInterval '(' Iconst ')' Sconst` | 2 | `INTERVAL types are not supported`（第十一片新增；ConstInterval 已拒绝，路径不可达但保持响亮） |
| 1894 `ConstTypename: ConstBit`（自第二十二片起直译——typed-literal `BIT '…'` 白名单放行，从本表移除） | 0 | `TypeCast`（ConstBit 清 `bit(1)` 哨兵 typmods） |
| 1939–1940 `opt_timezone` 的 WITH/WITHOUT TIME ZONE | 2 | `WITH TIME ZONE…` / `WITHOUT TIME ZONE…` |
| 475–476 `column_compression` 非空形态 ×2（第三十二片转直译） | 0 | `ColumnDef.compression`（`COMPRESSION DEFAULT` 归一 `"default"`）；`column_storage` ×2 自第二十一片转直译 |
| `stmt: CreateForeignTableStmt` 入口 | 0 | 自第三十一片起直译（`CreateForeignTableStmt` 四形态，改节点门），从拒绝清单移除 |
| `key_match: MATCH PARTIAL` | 1 | `MATCH PARTIAL is not supported`（上游本就未实现） |
| `OptParenthesizedSeqOptList: '(' SeqOptList ')'` | 1 | `identity sequence options are not supported` |
| `opt_check_option` 的 3 个非空形态 | 0 | 第三十四片转直译：`ViewStmt.withCheckOption`（`NO=0/LOCAL=1/CASCADED=2`；canonical `WITH CHECK OPTION` / `WITH LOCAL CHECK OPTION`；recursive 视图专属文案见 §4.34） |
| `opt_collate_clause: COLLATE any_name` | 1 | `ALTER COLUMN TYPE COLLATE is not supported` |
| `ViewStmt: CREATE [OR REPLACE] … VIEW IF_P NOT EXISTS …` ×2 | 2 | `CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL` |

> 说明：第十片还有一批产生式**仍是桩**，由父规则校验统一拒绝（不计入
> 149 + 第十四片 8 条显式拒绝臂）：`CreateStmt` 的 `OF type` ×2（
> `PARTITION OF` ×2 自第二十一片起直译）、
> `object_type_any_name` 非 TABLE/VIEW/INDEX/SEQUENCE ×9（SEQUENCE 自第二十片起直译）、
> `AlterTableStmt` 其余 14 条与 `alter_table_cmd` 其余 25 条自第三十二片起
> 全部直译（§4.32）；父规则门保留为纯节点兜底；拒绝文案与 span 见 §4.9。

### 5.2 归约路径上未翻译、但默认值恰好等价（**不计入已翻译**）

| 用户号/yyn | 产生式 | 上游动作 | 当前行为 |
|---|---|---|---|
| 9 / 10 | `toplevel_stmt: stmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 125 / 126 | `stmt: SelectStmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1664 / 1665 | `SelectStmt: select_no_parens` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1720 / 1721 | `opt_all_clause: %empty` | 无动作 | 默认 `Default::default()`（上游动作也不读） |

> 这张表是**风险清单**：一旦后续动作开始读取这些字段（如翻译
> `GROUP BY` 时读 `$7`），必须先翻译对应空规则，否则会静默拿到默认值。
> 第三片已把 `from_clause` / `where_clause` 的空规则翻译并从本表移除；
> 第四片把 `into_clause` / `group_clause` / `having_clause` / `window_clause`
> 的空规则翻译并从本表移除（它们的非空形态均已显式拒绝）；
> 第七片把 `select_with_parens` / `select_clause: select_with_parens` 直译并
> 从本表移除（顶层 `(SELECT 1)` 现在产出真实 `SelectStmt`）。

#### 5.2.1 未译但已显式拒绝的路径

| 产生式 | 现状 |
|---|---|
| `indirection_el: '[' a_expr ']'` / `'[' opt_slice_bound ':' opt_slice_bound ']'` | 未译（桩 → `Node::Empty`）；`columnref: ColId indirection` 动作检测到非 String/A_Star 元素即以列引用起点 `yyerror("subscripting is not supported")` + `YYERROR()`，`SELECT a[1]` 显式报错（span 锚在 `a`），而不是静默丢下标 |
| `table_ref` 其余 0 条 | XMLTABLE ×2 自第三十二片起直译（`RangeTableFunc`，§4.32）；FROM 子查询自第九片起支持；函数表（`RangeFunction`）/ LATERAL 子查询 / LATERAL 函数表自第十九片起支持；TABLESAMPLE 自第三十一片起直译（`RangeTableSample`） |
| `alias_clause` 的列别名表 2 条 | 自第十九片起直译（`Alias.colnames`），不再拒绝 |
| `a_expr` 其余 22 条运算符/谓词 | 显式拒绝（`a_expr form is not supported`）；避免 `WHERE a AND b` 之类静默丢谓词（TYPECAST/COLLATE/`^`/IS TRUE 族自第十一片起直译，SIMILAR TO/IS DISTINCT/AT TIME ZONE 自第十六片起直译，子查询 ANY/ALL 两条自第十七片起直译） |
| `c_expr` 其余 4 条 | 显式拒绝（`c_expr form is not supported`）；避免函数/ARRAY 静默变 `Node::Empty`（case/行构造自第十一片起直译；`ARRAY (subquery)` 自第十七片起直译，`GROUPING` 自第十九片起直译，剩 `ARRAY[...]` 数组字面量 `A_ArrayExpr` 族未译，`= ANY (ARRAY[…])` 经此门报错） |
| `c_expr: '(' a_expr ')' opt_indirection` 的非空 indirection | 括号本身直译；`(expr)[1]` / `(expr).f` 的 `A_Indirection` 未译 → 显式拒绝 |
| `SELECT INTO` / `FOR UPDATE/SHARE` | 自第十九片起直译（`IntoClause` / `LockingClause`，§4.18），不再拒绝；`FOR READ ONLY` 上游即 NIL，正常接受；`WINDOW` 自第十二片起支持（§4.11）；`WITH` 自第九片起支持（§4.8） |
| `LIMIT #,#` / 带符号 FETCH 值 | 显式拒绝（见 §5.1.1），与上游文案/语义对齐（`LIMIT #,#` 第十九片复核上游 REL_16_16 保持禁用） |
| `CREATE TABLE` 的 `OF type`、`object_type_any_name` 非 TABLE/VIEW/INDEX/SEQUENCE、`AlterTableStmt` 其余宿主与 `ALL IN TABLESPACE`、`alter_table_cmd` 全部子命令 | 自第三十二片起全部直译（§4.32）：`AlterTableMoveAllStmt` / `AlterTableStmt`（全 7 对象宿主）/ `AlterTableCmd` 全部 23 个新 subtype；`alter_table_cmds` 门成为纯节点兜底 |
| DDL 高级子句（`INHERITS`/`PARTITION BY`/`USING`/`ON COMMIT`/`TABLESPACE`/`CHECK`/`FOREIGN KEY`/`GENERATED`/`EXCLUDE`/约束属性/`COLLATE`） | 动作显式 `yyerror` + `YYERROR`（见 §5.1.1 与 §4.9）；不使用“默认值恰好等价”的静默桩（`INHERITS`/`PARTITION BY`/`USING`/`ON COMMIT`/`TABLESPACE`/表级约束属性/EXCLUDE 自第二十一片起转正；表级 `WITH (reloptions)` 存储参数仍显式拒绝） |
| 高级类型语法（`REAL`/`FLOAT`/`DOUBLE`/`DECIMAL`/`DEC`/`INTERVAL`/`TIME`/`CHAR`/`CHARACTER`/`NCHAR`/数组/`SETOF`/限定类型名/未知类型） | 类型族动作显式拒绝；基础白名单：`INT`/`INTEGER`/`SMALLINT`/`BIGINT`/`BOOLEAN`/`BOOL`/`TEXT`/`VARCHAR[(n)]`/`NUMERIC[(p[,s])]`/`DATE`/`TIMESTAMP[(p)]`/`UUID`（第二十二片补 `BIT[(p)]`/`BIT VARYING[(p)]` → bit/varbit） |

#### 5.2.2 关键字载荷通道（非“桩”，无需逐条翻译）

`unreserved_keyword` / `col_name_keyword` / `type_func_name_keyword` /
`reserved_keyword` / `bare_label_keyword` 在上游没有动作（默认 `$$ = $1`）。
本实现的接胶把词法器的 `PgToken.keyword`（kwlist 规范小写拼写）写入
`CoreYySType.keyword`；骨架默认臂整 union 克隆，载荷自动穿过这些规则。
`ColId`/`ColLabel`/`BareColLabel` 的关键字分支再把 `.keyword` 搬到 `.str`。

### 5.3 明确未覆盖

- **0 个动作臂未翻译**（第三十二片 `TODO(adapt)` 清零；DML 已在
  第八片直译，CTE/子查询在第九片直译，基础 DDL 在第十片直译，
  CASE/CAST/COLLATE/行构造器/类型化字面量/IS TRUE/`^` 在第十一片直译，
  窗口/FILTER/聚合 DISTINCT/WITHIN GROUP 在第十二片直译，
  NATURAL/USING、UPDATE FROM/DELETE USING、ON CONFLICT、DROP INDEX/VIEW
  在第十三片直译；CHECK/FK/IDENTITY/CTAS/VIEW/索引选项/高级 ALTER
  在第十四片直译；SIMILAR TO/IS DISTINCT FROM/AT TIME ZONE 与 SQL 特殊
  函数子集在第十六片直译；递归 CTE 体/SEARCH/CYCLE/ANY-ALL/ARRAY 子查询/
  CURRENT OF 在第十七片直译；SQL 值函数/XML 族在第十八片直译；
  LATERAL/函数表/锁定子句/SELECT INTO/分组集族/TABLE 语句/ORDER BY USING
  在第十九片直译；事务族/SET-RESET-SHOW/PREPARE-EXECUTE-DEALLOCATE/
  VACUUM-ANALYZE/LISTEN 族/DISCARD/CLOSE/FETCH-MOVE/DECLARE/EXPLAIN/LOCK/
  序列族/CREATE-DROP SCHEMA/OptTemp 在第二十片直译；分区族/INHERITS/
  临时表/ON COMMIT/TABLESPACE/USING am/约束属性（processCASbits）/
  EXCLUDE/USING INDEX/opclass 参数/ALTER TABLE 分区与启停子命令/
  SEQUENCE|INDEX|MATVIEW RENAME 在第二十一片直译；Bit 字面量/ARRAY[…]/
  下标切片间接/qual_Op/JSON 构造器族/IS JSON 谓词在第二十二片直译）。
- 类型化字面量自第十一片起支持白名单子集（`DATE '…'`、`TIMESTAMP[(p)] '…'`、
  `NUMERIC(p[,s]) '…'`、`VARCHAR '…'`、`TEXT/BOOL/UUID '…'`、`INTEGER '…'`
  等、第二十二片起 `BIT '…'`/`BIT VARYING '…'`/`BIT(p) '…'`）；
  `INTERVAL …`、`TIME '…'`、非白名单类型名与带类型修饰符的
  通用类型化字面量（`text(10) 'x'`）显式拒绝，不再有静默桩。
- `SELECT INTO` / `FOR UPDATE/SHARE`（含 `OF` 表列表与
  `NOWAIT`/`SKIP LOCKED`） / `ORDER BY … USING <op>` / grouping set 族
  （`()`/`ROLLUP`/`CUBE`/`GROUPING SETS` + `GROUPING()` 函数）/
  `TABLE` 语句均自第十九片起直译（§4.18），不再拒绝。集合运算
  （`UNION`/`INTERSECT`/`EXCEPT`）与括号 SELECT 自第七片起已支持；
  `VALUES` / `valuesLists` 自第八片起已支持（`INSERT … VALUES` 复用）。
- DML 自第八片起支持：`INSERT [(cols)] VALUES/SELECT [RETURNING]`、
  `UPDATE SET … [WHERE] [RETURNING]`、`DELETE FROM … [WHERE] [RETURNING]`；
  `WITH` 自第九片起支持（挂 DML 节点）；第十三片补
  `INSERT … ON CONFLICT …`、`DEFAULT VALUES`、`OVERRIDING {USER|SYSTEM}
  VALUE`、`UPDATE … SET (a,b)=row`、`UPDATE … FROM`、`DELETE … USING`。
  `WHERE CURRENT OF` 自第十七片起支持；目标列下标仍显式拒绝。
- 括号 SELECT（`select_with_parens`）已直译：顶层 `(SELECT 1)`、
  `(SELECT … UNION …)` 等产出真实 `SelectStmt`（括号不入 AST）；子查询自
  第九片起支持标量/`EXISTS`/`IN (subquery)`/FROM 子查询（§4.8）；
  第十七片补 `<expr> <op> ANY|SOME|ALL (subquery)`、`= ANY|ALL (expr)`
  数组形态与 `ARRAY (subquery)`。`LATERAL (subquery) alias` 自第十九片起
  直译（`RangeSubselect.lateral`）；递归 CTE 体与
  CTE `SEARCH`/`CYCLE` 自第十七片起支持（§4.16）；
  `= ANY (ARRAY[...])` 数组字面量自第二十二片起直译（`A_ArrayExpr`）。
- FROM 支持裸表/别名（含列别名表 `AS x(a, b)`，第十九片）与 JOIN 连接树
  （`CROSS` / `[INNER]` / `LEFT` / `RIGHT` /
  `FULL [OUTER] JOIN … ON`，含括号连接树与连接别名），
  `NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN` 与 `JOIN … USING (…)`
  （第十三片），FROM 子查询 `(select) [AS alias]`（第九片），
  函数表 `FROM f()` / `ROWS FROM (…)` [WITH ORDINALITY] [AS t(c t, …)]
  （含 `LATERAL` 前缀，第十九片）；
  `XMLTABLE` 自第三十二片起直译（§4.32）；`TABLESAMPLE` 自第三十一片起直译（§4.31）。
  受控偏差：`CROSS JOIN` 在上游是 `JOIN_INNER`，本镜像产生
  `JoinType::Cross`（语义等价，见 `docs/DEVIATIONS.md` D-32）。
- WHERE/HAVING/ORDER BY/GROUP BY/ON/LIMIT 的表达式走同一 `a_expr` 子集（第六片
  已含布尔逻辑、IS NULL、IN、BETWEEN、LIKE/ILIKE、算术与通用函数调用；
  第十一片补 `CASE`、`CAST`/`::`、`COLLATE`、行构造器、`IS [NOT]
  TRUE/FALSE/UNKNOWN` 与 `^`）。
  第十六片补 `SIMILAR TO [ESCAPE]`、`IS [NOT] DISTINCT FROM`、
  `AT TIME ZONE` 与 SQL 特殊函数子集（`COALESCE`/`NULLIF`/`GREATEST`/
  `LEAST`/`EXTRACT`/`SUBSTRING`/`TRIM`/`POSITION`/`OVERLAY`）。
  第十七片补 `<expr> <op> ANY|SOME|ALL (subquery)` 与 `= ANY|ALL (expr)`
  数组形态（`OpAny`/`OpAll`，`%prec Op`）。
  第二十二片补 `qual_Op`（`OPERATOR (schema.op)` 中缀/前缀）、
  `ARRAY[...]` 数组字面量、下标/切片间接（`a[1]`/`a[e1:e2]`/
  多级/`(expr)[1]`/`(SELECT 1)[1]`）、Bit 类型与 `BIT '…'` 字面量、
  SQL/JSON 构造器/聚合（`JSON_OBJECT`/`JSON_ARRAY`/`JSON_OBJECTAGG`/
  `JSON_ARRAYAGG` 全形）与 `IS [NOT] JSON` 谓词。
  仍未译并显式拒绝：`row OVERLAPS row`、UNIQUE select 谓词、
  `DEFAULT`（SetToDefault）、`FILTER`/`OVER`/`WITHIN GROUP`/聚合
  `DISTINCT`/`VARIADIC`（装饰族对 FuncCall 已直译，仅 JSON 聚合外的
  防御面）、XMLTABLE 已自第三十二片转直译（§4.32）
  （`IS DOCUMENT`/`IS NORMALIZED`、`CURRENT_DATE` 等值函数、
  `COLLATION FOR`/`NORMALIZE`/`TREAT`、XML 族自第十八片起直译，§4.17）。
  `LIMIT`/`OFFSET` 的计数表达式同样走 `a_expr`，
  因此 `LIMIT 1 + 1` 现已可解析（带符号 FETCH 值仍经
  `select_fetch_first_value` 的 `'+'/'-'` 规则显式拒绝）。JOIN 的 `ON`
  谓词与 WHERE 同面（`a AND b`、`a = b AND c = d`、`IS NULL` 等均可用）。
- `LIMIT`/`FETCH` 与 `INNER`/`OUTER` 噪音词的 canonical 化（§4.3/§4.4）会改变
  字节位置，故只有 canonical 输入参与 `parse -> unparse -> parse` 的 span 同构断言。
- DDL 自第十片起支持基础子集，第十四片补齐高级形态：
  `CREATE TABLE [IF NOT EXISTS] [schema.]tbl (col type [NOT NULL|NULL]
  [DEFAULT expr] [PRIMARY KEY] [UNIQUE] [CHECK (expr)] [REFERENCES …]
  [GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY], …, PRIMARY KEY (cols),
  UNIQUE [NULLS NOT DISTINCT] (cols), CHECK (expr), FOREIGN KEY (cols)
  REFERENCES … [MATCH FULL] [ON UPDATE/DELETE action])`；
  `CREATE TABLE [IF NOT EXISTS] rel [(cols)] AS SELECT … [WITH NO DATA]`；
  `CREATE [OR REPLACE] VIEW rel [(cols)] AS SELECT …`；
  `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] [name] ON rel
  [USING method] (key [COLLATE c] [ASC|DESC] [NULLS …], …) [INCLUDE (…)]
  [NULLS NOT DISTINCT] [WHERE expr]`（key 可为 `((expr))`）；
  `DROP {TABLE|VIEW|INDEX} [CONCURRENTLY] [IF EXISTS] tbl[, …]
  [CASCADE|RESTRICT]`；`ALTER TABLE [IF EXISTS] tbl {ADD|DROP [COLUMN] …
  | RENAME TO name | RENAME [COLUMN] old TO new | ALTER [COLUMN] c TYPE t
  [USING expr] | ALTER [COLUMN] c SET/DROP DEFAULT [expr] |
  ADD TableConstraint}`；`ALTER VIEW … RENAME TO`。
  显式拒绝：`MATCH PARTIAL`、identity 序列选项、`GENERATED … STORED`、
  操作符类、约束属性（`DEFERRABLE` 等）、`EXCLUDE`、`USING INDEX`、
  `PARTITION`、`TABLESPACE`、`INHERITS`、`ON COMMIT`、`LIKE`、
  `WITH (…)` 存储参数、`WITH CHECK OPTION`、`CREATE VIEW IF NOT EXISTS`、
  高级或未知类型、数组/`SETOF`、`CREATE TEMP/UNLOGGED`。
  `CREATE CONVERSION` / ALTER TABLE 剩余子命令与 ALL IN TABLESPACE /
  XMLTABLE 自第三十二片起转直译（§4.32）；基础类型白名单与 typmod 校验见 §4.9。
- utility/事务族自第二十片起支持（§4.19）：`BEGIN/START/COMMIT/ROLLBACK/
  ABORT/END [AND [NO] CHAIN]`、`SAVEPOINT`/`RELEASE`/`ROLLBACK TO`、
  `PREPARE TRANSACTION`/`COMMIT|ROLLBACK PREPARED`（transaction modes →
  `TransactionCmd`，D-41）；`SET/RESET/SHOW`（含 `TIME ZONE`/`NAMES`/`ROLE`/
  `SESSION AUTHORIZATION`/`SCHEMA`/`XML OPTION`/`TRANSACTION [SNAPSHOT]`/
  `SESSION CHARACTERISTICS` 特形）；`PREPARE/EXECUTE/DEALLOCATE`
  （含 `CREATE TABLE AS EXECUTE`）；`VACUUM/ANALYZE`；`LISTEN/NOTIFY/
  UNLISTEN`；`DISCARD`；`CLOSE`；`FETCH/MOVE`；`DECLARE … CURSOR`；
  `EXPLAIN`；`LOCK`；序列族 `CREATE/ALTER/DROP SEQUENCE`；
  `CREATE/DROP SCHEMA`（无内嵌子语句形态）。其余 utility/DDL（`COMMENT ON`/
  `GRANT`/`REVOKE`/`SECURITY LABEL`/`CHECKPOINT`/`EXTENSION`/`DATABASE`/
  `ROLE`/`TABLESPACE`/`FUNCTION`/`TRIGGER`/`TYPE` 等）自第二十片起在
  `stmt:` 层显式拒绝（此前为静默空语句），文案清单见 §4.19；
  `TRUNCATE`/`MERGE`/`COPY`/`SET CONSTRAINTS`/`DO`/`CALL`/
  `CREATE|REFRESH MATERIALIZED VIEW`/`CREATE RECURSIVE VIEW`/
  `CREATE TABLE … OF type|LIKE …` 自第二十三片起转正（§4.22）；
  `SET CATALOG` 沿用上游同文案（`current database cannot be changed`）。
- 第三十一片起直译（§4.31）：`COMMENT ON` 全对象族、`DROP ROLE|USER|GROUP`、
  `CREATE/ALTER DOMAIN`、`CREATE LANGUAGE`、`CREATE EXTENSION`（`FROM` 维持
  上游同文案拒绝）、`CREATE FOREIGN TABLE` 四形态、`ALTER GROUP ADD|DROP
  USER`、`CREATE ASSERTION`（AST 镜像）、`ALTER TYPE … SET (…)`、`ALTER …
  DEPENDS ON EXTENSION` 全对象族与 `TABLESAMPLE`；第三十二片补 XMLTABLE 全族、
  ALTER TABLE 剩余 25 子命令、ALTER TABLE/INDEX/MATVIEW ALL IN TABLESPACE、
  ALTER SEQUENCE/VIEW/MATVIEW/FOREIGN TABLE 宿主与 `CREATE CONVERSION`
  （§4.32）；第三十四片补 `DROP TYPE`/`DROP DOMAIN`、表级
  `WITH (reloptions)` 与 `CREATE VIEW … WITH CHECK OPTION`（§4.34）；
  `DROP CONVERSION`/`DROP FOREIGN TABLE` 等仍维持显式拒绝。
- `unparse` 覆盖 §4.1–§4.13 子集；子集外节点输出 `/* unsupported: … */` 标记。
- **U& 字符串/标识符（第三十三片）**：`PgLexer::next_token` 实现 parser.c
  `base_yylex` 的 UIDENT/USCONST 归约——前瞻 `UESCAPE Sconst`（三 token 合一）
  并调用 `str_udeescape`（默认 `\` / UESCAPE 单字符；`\XXXX`、`\+XXXXXX`、
  `\\`、UTF-16 代理对），随后 `USCONST→SCONST`、`UIDENT→IDENT`（保大小写 +
  63 字节截断）；错误文案/span 镜像 upstream：`invalid Unicode escape`、
  `invalid Unicode escape value`（`\0`/`>0x10FFFF`）、`invalid Unicode
  surrogate pair`、`invalid Unicode escape character`、`UESCAPE must be
  followed by a simple string literal`（第三 token span）。canonical unparse
  对 U& 输入输出**解码后的普通字符串/标识符**（上游 AST 只保留解码值，不保存
  `U&` 原书写；见 §4.33）。块注释嵌套按 scan.l `xcdepth` 修复（`/* a /* b */
  c */` 是一个注释）。
- 已知词法偏差（既有，本片未改）：双引号标识符走 `downcase_truncate`，而上游
  只截断不折叠（`tests/pg_token_diff.rs` 现按折叠口径断言）。因此 `unparse`
  重建的是 AST 中已折叠的名字；修复词法器需同步更新该 golden。（U& UIDENT
  解码路径按上游保留大小写；其 canonical 文本若含需引号化的非简单标识符，
  reparse 仍落回该既有 downcase 口径。）

### 5.4 unparse 覆盖矩阵（`pg::unparse`）

| AST 形态 | 重建 | 备注 |
|---|---|---|
| `RawStmt` / `SelectStmt.target_list` | `SELECT t1, t2` | 多语句 `; ` 分隔，末句无分号 |
| `AConst { ival }` | `123` / `-123` | 负值是 `doNegate` 折叠产物（location = `-`） |
| `AConst { fval }` | FCONST 原文 | 保留输入拼写 |
| `AConst { sval }` | `'…'` | 单引号加倍 |
| `AConst { bool }` | `TRUE` / `FALSE` | |
| `AConst { isnull }` | `NULL` | `LIMIT ALL` 也走这里 |
| `AConst { bsval }` | `B'…'` / `X'…'` | 按 `b`/`x` 前缀 |
| `ColumnRef { fields }` | `a.b` / `t.*` | 关键字按 `ColId` 白名单决定引号 |
| `ResTarget { val: ColumnRef[A_Star] }` | `*` | `target_el: '*'` |
| `ResTarget { name }` | `expr AS name` | 裸别名 canonical 化为 `AS` |
| `SelectStmt.distinct_clause = [Empty]` | `SELECT DISTINCT …` | 上游 `list_make1(NIL)` |
| `SelectStmt.distinct_clause = [expr…]` | `SELECT DISTINCT ON (…) …` | 表达式列表 |
| `SelectStmt.from_clause` | `FROM t, s.u AS x` | 表项逗号分隔 |
| `RangeVar` | `[ONLY ][catalog.][schema.]relname [AS alias]` | `inh=false` 才输出 `ONLY`；别名用 `ColId` 引号口径 |
| `JoinExpr { Inner }` | `larg JOIN rarg ON quals` | `INNER`/`OUTER` 噪音词 canonical 去掉 |
| `JoinExpr { Left/Right/Full }` | `LEFT/RIGHT/FULL JOIN … ON …` | 同上 |
| `JoinExpr { Cross }` | `larg CROSS JOIN rarg` | 无 `ON`；带 `quals` 时标记 unsupported |
| `JoinExpr.is_natural` | `larg NATURAL [LEFT|RIGHT|FULL] JOIN rarg` | 列匹配由分析阶段完成；带 `quals` 时标记 unsupported |
| `JoinExpr.using_clause` | `larg <JOIN> rarg USING (a, b) [AS x]` | 列名为 `Node::String`；别名走 `AS` |
| `JoinExpr.alias` | `(连接树) AS x` | 连接别名必须括号形式 |
| `JoinExpr.rarg: JoinExpr` | `(右子树连接树)` | `JOIN` 左结合，右子树必须括号 |
| `A_Expr { kind: Op }` | `l OP r` / 一元 `-x` / `+x` | 优先级渲染：必要时加括号；运算符取自 `name` 的 String 列表 |
| `A_Expr { kind: OpAny/OpAll }` | `l <op> ANY|ALL (r)` | 第十七片；`%prec Op`；右操作数按语法恒带括号；LIKE 族内部名还原关键字、多段名还原 `OPERATOR (schema.op)` |
| `BoolExpr { And/Or }` | `a AND b AND c` | n 元扁平；同 op 嵌套加括号 |
| `BoolExpr { Not }` | `NOT a` | 操作数低于 NOT 优先级时加括号 |
| `NullTest` | `arg IS [NOT] NULL` | `ISNULL`/`NOTNULL` canonical 化为 `IS [NOT] NULL` |
| `BooleanTest` | `arg IS [NOT] TRUE/FALSE/UNKNOWN` | 六形态按 `booltesttype` |
| `CaseExpr` / `CaseWhen` | `CASE [arg] WHEN e THEN r … [ELSE d] END` | `defresult` 为空时不输出 `ELSE`（`ELSE NULL` 是 `A_Const`，会输出） |
| `TypeCast` | 类型化字面量 / `CAST(x AS t)` / `x::t` | 按 `location` 相对参数位置还原书写形态；类型名 canonical 化 |
| `CollateClause` | `arg COLLATE [schema.]name` | 首段 `ColId`、后续 `ColLabel` 引号口径 |
| `RowExpr` | `ROW(a, b)` / `(a, b)` | 按 `row_format`（`ExplicitCall` / `ImplicitCast`）；`ROW()` 空行 |
| `A_Expr { In }` | `a IN (1, 2)` / `a NOT IN (…)` | `rexpr: Node::List`；`name` = `=`/`<>` |
| `A_Expr { Like/ILike }` | `a [NOT] LIKE/ILIKE p [ESCAPE e]` | ESCAPE 形态识别 `pg_catalog.like_escape` |
| `A_Expr { Similar }` | `a [NOT] SIMILAR TO p [ESCAPE e]` | ESCAPE 形态识别 `pg_catalog.similar_to_escape`（要求与 `A_Expr.location` 同位） |
| `A_Expr { Distinct/NotDistinct }` | `a IS [NOT] DISTINCT FROM b` | `%nonassoc IS` 级；两侧同级加括号 |
| `A_Expr { Nullif }` | `NULLIF(a, b)` | c_expr 原子 |
| `CoalesceExpr` | `COALESCE(a, b, …)` | c_expr 原子 |
| `MinMaxExpr` | `GREATEST(…)` / `LEAST(…)` | 按 `op` 还原关键字 |
| `SQLValueFunction` | `CURRENT_DATE` / `CURRENT_TIME(3)` / `CURRENT_TIMESTAMP` / `LOCALTIMESTAMP` / `USER` / … | 第十八片；`typmod >= 0` 还原 `(p)`；`_N`/非 `_N` 与 typmod 交叉标记 unsupported |
| `XmlExpr { IsDocument }` | `x IS [NOT] DOCUMENT` | 第十八片；NOT 形态按同位置 BoolExpr 识别还原中缀 |
| `XmlExpr { IsXmlConcat/IsXmlElement/IsXmlForest/IsXmlParse/IsXmlPi/IsXmlRoot }` | `XMLCONCAT(…)` / `XMLELEMENT(NAME …)` / `XMLFOREST(…)` / `XMLPARSE(DOCUMENT\|CONTENT …)` / `XMLPI(NAME …)` / `XMLROOT(…, VERSION …[, STANDALONE …])` | 第十八片；哨兵还原 `VERSION NO VALUE` / `STANDALONE …`（OMITTED 省略）；属性 = `expr AS name` |
| `XmlSerialize` | `XMLSERIALIZE(DOCUMENT\|CONTENT x AS type [INDENT])` | 第十八片；`indent = false` 缺省省略 |
| `FuncCall { SqlSyntax }`（第十八片族） | `COLLATION FOR (x)` / `NORMALIZE(x[, form])` / `x IS [form] NORMALIZED` / `XMLEXISTS(x PASSING y)` / `SYSTEM_USER` | `sql_syntax_funccall_sql` 按名+实参数识别；形式常量仅接受 `NFC/NFD/NFKC/NFKD` |
| `FuncCall`（TREAT 产物） | `pg_catalog.<type-last-name>(x)` | 上游 TREAT 产物即普通 FuncCall，canonical 化为通用调用拼写 |
| `A_Expr { Between 族 }` | `a [NOT] BETWEEN [SYMMETRIC] lo AND hi` | `rexpr` 为二元 List |
| `FuncCall` | `f(a, b)` / `f(*)` / `f(a ORDER BY b)` | 装饰字段非默认时标记 unsupported；保留字函数名（`"substring"`）按 `FuncName` 引号口径 |
| `FuncCall { funcformat = SqlSyntax }` | `expr AT TIME ZONE zone` / `EXTRACT(field FROM x)` / `SUBSTRING(s FROM a [FOR b])` / `SUBSTRING(s FOR x)`（int4 哨兵形态）/ `TRIM(x)`·`TRIM(chars FROM x)`·`TRIM(LEADING/TRAILING …)` / `POSITION(needle IN haystack)` / `OVERLAY(a PLACING b FROM c [FOR d])` | 按 `pg_catalog.<name>` + 实参数识别（`timezone`/`extract`/`substring`/`btrim`/`ltrim`/`rtrim`/`position`/`overlay`）；`timezone` 结合级别为 `AT`（`%left AT`，右侧同级加括号）；字段名小写标识符裸写、其余字符串字面量；形态不符标记 unsupported |
| `Node::List`（独立出现） | `/* unsupported: List */` | 仅作为 IN/BETWEEN 的 `rexpr` 有意义 |
| `SelectStmt.where_clause` | `WHERE expr` | `Node::Empty` = 无 WHERE |
| `SelectStmt.group_clause` | `GROUP BY [DISTINCT] e, …` | `GROUP BY ALL` canonical 化去掉 `ALL`；分组集项（`GroupingSet`）自第十九片起按上表渲染 |
| `SelectStmt.having_clause` | `HAVING expr` | `Node::Empty` = 无 HAVING |
| `SortBy` | `expr [ASC|DESC|USING op] [NULLS FIRST|LAST]` | `location` 不参与重建；USING 形态第十九片：单段还原裸运算符，多段（限定名）还原 `OPERATOR (schema.op)`（末段裸写，前段 `ColId` 口径）；`OPERATOR (op)` 单段 canonical 为裸运算符 |
| `SelectStmt.limit_count` + `limit_option=Count` | `LIMIT expr` | `FETCH FIRST n ROWS ONLY` canonical 为 `LIMIT n` |
| `limit_option=Count` + `location=-1` 的 `AConst 1` | `FETCH FIRST ROW ONLY` | 保住上游 `makeIntConst(1,-1)` |
| `SelectStmt.limit_offset` | `OFFSET expr` | 恒在 `LIMIT` 之后；`OFFSET n ROWS` 省略 `ROWS` |
| `limit_option=WithTies` | `FETCH FIRST … ROWS WITH TIES` | 无计数时 `ROW WITH TIES` |
| `SelectStmt.op = Union/Intersect/Except` | `larg UNION/INTERSECT/EXCEPT [ALL] rarg` | `all=false` 不输出量词（`DISTINCT`/默认同形） |
| 集合运算操作数括号 | `(子查询)` | 右操作数同级/低优先级、左操作数低优先级、或任一侧带 ORDER/LIMIT 时加括号 |
| 集合运算节点的 `sort_clause`/`limit_*` | `… ORDER BY … LIMIT …`（在整体尾部） | 与叶子共用 `select_tail_sql` |
| `SelectStmt.with_clause` / DML `with_clause` | `WITH [RECURSIVE] cte, … <语句>` | 前缀重建；CTE 体走 `stmt_sql`（SELECT/DML） |
| `WithClause` / `CommonTableExpr` | `name [(cols)] AS [MATERIALIZED|NOT MATERIALIZED] (query) [SEARCH …] [CYCLE …]` | 第十七片起 SEARCH/CYCLE 走专用重建；空 ctes 标记 |
| `CTESearchClause` | `SEARCH DEPTH|BREADTH FIRST BY col, … SET seq` | 第十七片；列名裸写（无括号，`columnList` 语法） |
| `CTECycleClause` | `CYCLE col, … SET mark [TO v DEFAULT d] USING path` | 第十七片；`bool+location=-1` 哨兵还原短形态（长形态会改变字节位置） |
| `RangeSubselect` | `[LATERAL ](select) [AS alias [(cols)]]` | 第十九片起 `lateral=true` 按前缀还原；别名列名表渲染 ` (c1, c2)`（元素 `Node::String`） |
| `RangeFunction` | `[LATERAL ]f(args) [WITH ORDINALITY] [AS alias] [(coldefs)]` / `ROWS FROM (f1 [AS (c t, …)], …) [WITH ORDINALITY] [AS alias] [(coldefs)]` | 第十九片；`functions` 元素为 `(funcexpr, coldeflist)` 对，coldeflist 元素复用 `column_def_sql`；无别名时整体 coldeflist 渲染 ` AS (…)`（语法只接受 AS 开头形态）；非 ROWS FROM 的逐函数 coldeflist 非空标记 unsupported |
| `TABLE` 语句（合成目标列哨兵） | `TABLE rel [ORDER BY … LIMIT … FOR UPDATE …]` | 第十九片；目标列 `ResTarget/ColumnRef` 的 `location = -1` 哨兵识别，普通 `SELECT *` 不误判 |
| `SelectStmt.locking_clause` | `FOR UPDATE|NO KEY UPDATE|SHARE|KEY SHARE [OF r1, r2] [NOWAIT|SKIP LOCKED]` | 第十九片；渲染在 ORDER BY/LIMIT 之后（AST 不记录书写顺序）；缺省 `LockWaitBlock` 省略；集合运算操作数带锁定子句时强制加括号 |
| `SelectStmt.into_clause`（SELECT INTO） | `… INTO [TEMP|UNLOGGED] rel FROM …` | 第十九片；渲染在目标列表与 `FROM` 之间；`'p'` 省略关键字（`INTO newtbl` 与 `INTO TABLE newtbl` AST 同形）；`colNames`/`options`/`tableSpaceName`/`viewQuery`/`skipData`/非 Noop `onCommit` 非默认标记 unsupported |
| `GroupingSet` | `()` / `ROLLUP(a, b)` / `CUBE(a, b)` / `GROUPING SETS(a, (a, b), ())` | 第十九片；content 走 `expr_sql`（隐式行/内层分组集同口径）；`Simple`/`Multi` 为分析阶段产物，标记 unsupported |
| `GroupingFunc` | `GROUPING(a, b)` | 第十九片；`refs`/`coltypes` 解析期恒空，非空标记 unsupported |
| `SubLink { Expr }` | `(select)` | 要求 `testexpr`/`operName` 为空 |
| `SubLink { Exists }` | `EXISTS (select)` | 同上 |
| `SubLink { Array }` | `ARRAY (select)` | 第十七片；要求 `testexpr`/`operName` 为空 |
| `SubLink { Any }`（`operName=NIL`） | `<expr> IN (select)` | `IN` 特例（上游 "show it's IN not = ANY"） |
| `SubLink { Any/All }`（`operName` 非空） | `<expr> <op> ANY|ALL (select)` | 第十七片；`SOME` 归一为 `ANY`；LIKE 族内部名还原关键字书写、多段名还原 `OPERATOR (schema.op)`；左操作数按 `%prec Op` 加括号 |
| `BoolExpr { Not }(SubLink Any)` | `<expr> NOT IN (select)` | 仅当 `SubLink.location == NOT location`；否则前缀 `NOT …` |
| `CreateStmt` | `CREATE TABLE [IF NOT EXISTS] rel (col …, 约束 …, PRIMARY KEY (…), UNIQUE [NULLS NOT DISTINCT] (…), CHECK (…), FOREIGN KEY (…) REFERENCES …) [WITH (reloptions)]` | 基础类型白名单；`WITH (reloptions)` 第三十四片起渲染 `WITH (…)`（其余子句按各自转正片） |
| `ColumnDef` / `Constraint` | `col type [COLLATE c] [CONSTRAINT name] NOT NULL/NULL/DEFAULT expr/UNIQUE [NULLS NOT DISTINCT]/PRIMARY KEY/CHECK (…)/REFERENCES …/GENERATED … AS IDENTITY/GENERATED ALWAYS AS (expr) STORED/[NOT] DEFERRABLE [INITIALLY …]` | `DEFAULT`/`CHECK`/生成列表达式走 `expr_sql`；FK 动作 canonical 省略 `NO ACTION`/`MATCH SIMPLE`；`NOT VALID`/`NO INHERIT`/`GENERATED BY DEFAULT AS` 标记 unsupported |
| 表级 `Constraint` | `[CONSTRAINT name] PRIMARY KEY (a, b)` / `UNIQUE [NULLS NOT DISTINCT] (…)` / `CHECK (…)` / `FOREIGN KEY (…) REFERENCES …` | `keys`/`fk_attrs` 为 `Node::String`；空列清单标记 unsupported |
| `TypeName` | `INTEGER` / `SMALLINT` / `BIGINT` / `BOOLEAN` / `BOOL` / `TEXT` / `VARCHAR[(n)]` / `CHAR[(n)]` / `CHARACTER[(n)]` / `NUMERIC[(p[,s])]` / `DECIMAL` / `DEC` / `REAL` / `DOUBLE PRECISION` / `TIME[(p)] [WITH\|WITHOUT TIME ZONE]` / `TIMESTAMP[(p)] [WITH\|WITHOUT TIME ZONE]` / `SMALLSERIAL` / `SERIAL` / `BIGSERIAL` / `BYTEA` / `JSON` / `JSONB` / `INET` / `MONEY` / `INTERVAL` / `DATE` / `UUID` / 数组 `t[]`·`t[n]` / 限定名 `pg_catalog.int4` / 用户定义 `mytype`·`schema.type` | 别名/限定名 canonical 化为系统内建（`pg_catalog.int4`→`INTEGER`、`timestamptz`→`TIMESTAMP WITH TIME ZONE`…）；typmod 只接受整数常量；`SETOF`/`pct_type` 标记 unsupported |
| `IndexStmt` / `IndexElem` | `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] [name] ON rel [USING method] (key [COLLATE c] [opclass] [ASC|DESC] [NULLS FIRST|LAST], …) [INCLUDE (…)] [NULLS NOT DISTINCT] [WHERE expr]` | key 可为 `col` 或 `(expr)`；opclass 参数 `WITH (…)`/`indexcolname`/`TABLESPACE`/`WITH` 标记 unsupported；`btree` 省略 |
| `DropStmt` | `DROP {TABLE|VIEW|INDEX|SEQUENCE|SCHEMA|TYPE|DOMAIN|FUNCTION|PROCEDURE|ROUTINE|AGGREGATE|OPERATOR|CAST|TRANSFORM} [CONCURRENTLY] [IF EXISTS] name[, …] [CASCADE]` | `RESTRICT` 省略；`CONCURRENTLY` 仅 INDEX；`TYPE`/`DOMAIN` 的 objects 为 `TypeName`（第三十四片），其余按各自转正片；未转正对象类型标记 unsupported |
| `AlterTableStmt` / `AlterTableCmd` | `ALTER TABLE [IF EXISTS] rel ADD COLUMN … / DROP COLUMN … / ALTER COLUMN c TYPE t [USING e] / ALTER COLUMN c SET\|DROP DEFAULT / ALTER COLUMN c SET\|DROP NOT NULL / ADD [CONSTRAINT] …` | 多命令 `, ` 分隔；`RESTRICT` 省略；其他 subtype 标记 unsupported |
| `CreateTableAsStmt` / `IntoClause` | `CREATE TABLE [IF NOT EXISTS] rel [(cols)] [WITH (reloptions)] AS select [WITH NO DATA]` | `TEMP`/`WITH (reloptions)` 支持（第三十四片起 `OptWith`）；`USING`/`ON COMMIT`/`TABLESPACE` 非空仍标记 unsupported |
| `ViewStmt` | `CREATE [OR REPLACE] [TEMP|UNLOGGED] VIEW rel [(cols)] AS select [WITH [LOCAL] CHECK OPTION]` | 第三十四片起 `withCheckOption` 直译（CASCADED canonical 归一 `WITH CHECK OPTION`，LOCAL 保留）；`CREATE VIEW IF NOT EXISTS` 维持拒绝 |
| `RenameStmt` | `ALTER {TABLE\|VIEW} [IF EXISTS] rel RENAME [COLUMN] old TO new` / `ALTER TABLE [IF EXISTS] rel RENAME CONSTRAINT old TO new` | `OBJECT_COLUMN` + `relationType` 决定 `TABLE`/`VIEW` 前缀；`OBJECT_TABCONSTRAINT` 走 `RENAME CONSTRAINT` |
| `InsertStmt.on_conflict_clause` | `ON CONFLICT [(cols) [WHERE …]|ON CONSTRAINT name] DO NOTHING|DO UPDATE SET … [WHERE …]` | 目标 `Node::Empty` 表示无 target；异常组合标记 unsupported |
| `InsertStmt.select_stmt = Empty` | `DEFAULT VALUES` | 带 cols 的异常组合标记 unsupported |
| `InsertStmt.override_kind` | `OVERRIDING USER|SYSTEM VALUE` | 位于列清单与源查询之间 |
| `UpdateStmt.from_clause` | `UPDATE … SET … FROM … WHERE …` | FROM 在 SET 之后、WHERE 之前 |
| `UpdateStmt.target_list: MultiAssignRef` | `SET (a, b) = <source>` | 按 `colno/ncolumns/source` 折叠连续目标；形状不完整标记 unsupported |
| `DeleteStmt.using_clause` | `DELETE FROM … USING … WHERE …` | USING 在目标表之后、WHERE 之前 |
| `CurrentOfExpr`（`Update/Delete.where_clause`） | `WHERE CURRENT OF cursor` | 第十七片；上游无 location 字段，`cvarno` 恒 0 |
| `TransactionStmt` / `TransactionCmd` | `BEGIN|START TRANSACTION [modes]` / `COMMIT|ROLLBACK [AND CHAIN]` / `SAVEPOINT|RELEASE sp` / `ROLLBACK TO sp` / `PREPARE TRANSACTION 'gid'` / `COMMIT|ROLLBACK PREPARED 'gid'` | 第二十片；`WORK`/`TRANSACTION`/`AND NO CHAIN`/`ABORT`/`END` canonical 化省略/改写（AST 同形）；modes 空格连接 |
| `VariableSetStmt` | `SET [LOCAL] name TO v[, …]` / `SET name TO DEFAULT` / `SET name FROM CURRENT` / `SET TRANSACTION …` / `SET SESSION CHARACTERISTICS AS TRANSACTION …` / `SET TRANSACTION SNAPSHOT 'id'` / `RESET name` / `RESET ALL` | 第二十片；timezone 参数还原 `SET [LOCAL] TIME ZONE …` 特形（INTERVAL TypeCast 实参只能经 TIME ZONE 臂再解析）；`=`/SESSION/TO DEFAULT 噪音 canonical 化 |
| `VariableShowStmt` | `SHOW name` / `SHOW ALL` | 第二十片；`SHOW TIME ZONE` 等 AST 内是普通参数名 |
| `PrepareStmt` / `ExecuteStmt` / `DeallocateStmt` | `PREPARE p [(types)] AS stmt` / `EXECUTE p [(args)]` / `DEALLOCATE [PREPARE] p|ALL` | 第二十片；`DEALLOCATE PREPARE` 噪音省略；CTAS-EXECUTE 走 `CreateTableAsStmt` 渲染 |
| `VacuumStmt` | `VACUUM|ANALYZE [(opts)] [rel [(cols)][, …]]` | 第二十片；legacy 旗标与括号选项 AST 同形，canonical 取括号形态；选项名含关键字时加引号 |
| `ListenStmt` / `NotifyStmt` / `UnlistenStmt` | `LISTEN ch` / `NOTIFY ch[, 'payload']` / `UNLISTEN ch|*` | 第二十片；`UNLISTEN '*'` 与 NULL 同形取 `*` |
| `DiscardStmt` / `ClosePortalStmt` | `DISCARD ALL|PLANS|SEQUENCES|TEMP` / `CLOSE c|ALL` | 第二十片；`TEMPORARY`→`TEMP` |
| `FetchStmt` | `FETCH|MOVE [dir [n]] c` | 第二十片；FROM/IN/FORWARD/缺省计数省略；`FIRST`/`LAST` 与 `ABSOLUTE ±1` 同形取关键字 |
| `DeclareCursorStmt` | `DECLARE c [opts] CURSOR [WITH HOLD] FOR select` | 第二十片；`CURSOR_OPT_FAST_PLAN` 恒由解析器附加，渲染剥离；`WITHOUT HOLD` 省略 |
| `ExplainStmt` | `EXPLAIN [(opts)] stmt` | 第二十片；legacy `ANALYZE [VERBOSE]` 与括号形态同形，canonical 取括号 |
| `LockStmt` | `LOCK r[, …] [IN mode MODE] [NOWAIT]` | 第二十片；`TABLE` 噪音与缺省 `IN ACCESS EXCLUSIVE MODE` 省略 |
| `CreateSeqStmt` / `AlterSeqStmt` | `CREATE [TEMP|UNLOGGED] SEQUENCE [IF NOT EXISTS] name [opts]` / `ALTER SEQUENCE [IF EXISTS] name [opts]` | 第二十片；`NO MAXVALUE`/`NO CYCLE`/裸 `RESTART` 由 arg=NULL 区分还原 |
| `CreateSchemaStmt` / `RoleSpec` | `CREATE SCHEMA [IF NOT EXISTS] [name] [AUTHORIZATION role]` | 第二十片；role 还原 `name`/`public`/`current_user`/`session_user`/`current_role` |
| `AArrayExpr` | `ARRAY[e, …]`（嵌套递归）/`ARRAY[]` | 第二十二片；元素 c_expr 原子 |
| `AIndirection` / `AIndices` | `<arg>.f[expr][l:u].*` | 第二十二片；arg 仅 ColumnRef/SubLink 裸渲染（columnref/select 专用臂形态），其余按语法补括号 `(a + b)[1]`；切片省略侧留空 |
| Bit TypeName | `BIT[(p)]` / `BIT VARYING[(p)]` | 第二十二片；`bit(1)` 缺省哨兵 `IntConst(1, -1)` 省略 `(1)` |
| `JsonObjectConstructor` | `JSON_OBJECT(k : v, …[ ABSENT ON NULL] [ WITH UNIQUE] [ RETURNING t [FORMAT JSON [ENCODING e]]])` | 第二十二片；子句全在括号内、按产生式顺序；空对形态省略项紧随 `(` |
| `JsonArrayConstructor` | `JSON_ARRAY(v, …[ NULL ON NULL] [ RETURNING …])` / `JSON_ARRAY()` | 第二十二片；数组缺省 ABSENT 省略 |
| `JsonArrayQueryConstructor` | `JSON_ARRAY(select [FORMAT JSON…] [RETURNING …])` | 第二十二片；absent 恒 true 省略 |
| `JsonObjectAgg` / `JsonArrayAgg` | `JSON_OBJECTAGG(k : v[ ABSENT ON NULL] [ WITH UNIQUE][ RETURNING …])` / `JSON_ARRAYAGG(v[ ORDER BY …][ NULL ON NULL][ RETURNING …])` | 第二十二片；ORDER BY 在括号内；FILTER/OVER 尾段与 FuncCall 同渲染 |
| `JsonIsPredicate` | `<expr> IS [NOT] JSON [SCALAR\|ARRAY\|OBJECT] [WITH UNIQUE]` | 第二十二片；`Any` 项类型省略；NOT 由 boolexpr_sql 同位置哨兵还原中缀 |
| `AExpr{Op}` 多段运算符名 | `a OPERATOR (schema.op) b` / 前缀 `OPERATOR (schema.op) b` | 第二十二片；单段裸拼写；前缀与操作数间保留空格 |
| `CreateFunctionStmt` / `ReturnStmt` | `CREATE [OR REPLACE] FUNCTION\|PROCEDURE name(args) [RETURNS type\|TABLE (…)] [opts] [RETURN expr\|BEGIN ATOMIC … END]` | 第二十四片；`SETOF`/`%TYPE` 转正；`RETURNS TABLE` 按 `mode=Table` 拆分渲染；`BEGIN ATOMIC` 按单元素外层列表还原（空体 `BEGIN ATOMIC END`）；`RETURNS NULL ON NULL INPUT`→`STRICT`、`EXTERNAL SECURITY`→`SECURITY`、`IN OUT`→`INOUT`、`=`→`DEFAULT`、`$$…$$`→单引号串 |
| `AlterFunctionStmt` | `ALTER FUNCTION\|PROCEDURE\|ROUTINE sig opts` | 第二十四片；`RESTRICT` 噪音词省略；`args_unspecified` 省略括号 |
| `DefineStmt`（AGGREGATE / OPERATOR） | `CREATE [OR REPLACE] AGGREGATE name(args\|*\|ORDER BY …) (defs)` / `CREATE [OR REPLACE] AGGREGATE name (old_defs)` / `CREATE OPERATOR op (defs)` | 第二十四片；ordered-set 折叠重复 VARIADIC 按 `ndirect == params.len()` 还原；旧式键名仅裸写非关键字 IDENT |
| `DefineStmt`（TYPE / COLLATION / TS ×4） | `CREATE TYPE name [(defs)]`（壳 = 无 definition）/ `CREATE COLLATION [IF NOT EXISTS] name (defs)` / `… name FROM any_name`（from DefElem 还原 FROM 书写形态）/ `CREATE TEXT SEARCH {PARSER\|DICTIONARY\|TEMPLATE\|CONFIGURATION} name (defs)` | 第二十五片；`(from = x)` 括号形态是 TypeName 载体、与 FROM 形态不同 AST 不归一 |
| `CompositeTypeStmt` / `CreateEnumStmt` / `CreateRangeStmt` | `CREATE TYPE name AS (col type, …)` / `CREATE TYPE name AS ENUM ('a', …)` / `CREATE TYPE name AS RANGE (defs)` | 第二十五片；typevar 经 `makeRangeVarFromAnyName`（`inh = false` 不渲染 ONLY）；空枚举合法 |
| `AlterEnumStmt` | `ALTER TYPE name ADD VALUE [IF NOT EXISTS] 'v' [BEFORE\|AFTER 'n']` / `ALTER TYPE name RENAME VALUE 'o' TO 'n'` | 第二十五片；缺省 ADD VALUE 记 `newValIsAfter = true` 不渲染方位 |
| `AlterTableStmt { objtype = OBJECT_TYPE }` | `ALTER TYPE name ADD\|DROP\|ALTER ATTRIBUTE …` | 第二十五片；ATTRIBUTE 拼写（无 COLUMN 关键字）；`SET DATA` 噪音词丢弃 |
| `CreateAmStmt` | `CREATE ACCESS METHOD name TYPE {INDEX\|TABLE} HANDLER handler` | 第二十五片 |
| `CreateOpClassStmt` / `CreateOpFamilyStmt` / `AlterOpFamilyStmt` | `CREATE OPERATOR CLASS name [DEFAULT] FOR TYPE t USING am [FAMILY f] AS items` / `CREATE OPERATOR FAMILY … USING …` / `ALTER OPERATOR FAMILY … ADD\|DROP items` | 第二十五片；`FOR SEARCH` 与缺省同 NIL 统一省略；RECHECK 不进 AST 丢弃；裸 OPERATOR 还原 `<(schema.)op` |
| `AlterTSDictionaryStmt` / `AlterTSConfigurationStmt` | `ALTER TEXT SEARCH DICTIONARY name (defs)` / `ALTER TEXT SEARCH CONFIGURATION name {ADD\|ALTER\|DROP} MAPPING …` 六形态 | 第二十五片；REPLACE 的 `dicts = [List(old), List(new)]` 还原 `REPLACE old WITH new` |
| `AlterCollationStmt` | `ALTER COLLATION name REFRESH VERSION` | 第二十五片 |
| `DropStmt`（ACCESS METHOD / OPCLASS / OPFAMILY） | `DROP ACCESS METHOD name` / `DROP OPERATOR CLASS\|FAMILY name USING am` | 第二十五片；opclass objects = `lcons(amname, name)` 还原 `USING` 书写形态 |
| `AlterOperatorStmt` | `ALTER OPERATOR op(l, r) SET (k = v\|NONE, …)` | 第二十四片；`arg = Empty` 还原 `= NONE`；`NONE` 操作数还原一元签名 |
| `CreateCastStmt` / `CreateTransformStmt` | `CREATE CAST (s AS t) {WITH FUNCTION f\|WITHOUT FUNCTION\|WITH INOUT} [AS IMPLICIT\|ASSIGNMENT]` / `CREATE [OR REPLACE] TRANSFORM FOR t LANGUAGE l (FROM SQL …, TO SQL …)` | 第二十四片；`TO SQL, FROM SQL` canonical 归一为 `FROM SQL` 在前 |
| `DropStmt`（FUNCTION / PROCEDURE / ROUTINE / AGGREGATE / OPERATOR / CAST / TRANSFORM） | `DROP … [IF EXISTS] … [CASCADE]` | 第二十四片；`RESTRICT` 省略；`DROP AGGREGATE` 的 ordered-set 签名按上游 `ObjectWithArgs` 归一为逗号列表 |
| `CreateTrigStmt` | `CREATE [OR REPLACE] [CONSTRAINT] TRIGGER name {BEFORE\|AFTER\|INSTEAD OF} {INSERT\|DELETE\|UPDATE [OF cols]\|TRUNCATE}[ OR …] ON tbl [FROM rel] [DEFERRABLE [INITIALLY DEFERRED]] [REFERENCING {NEW\|OLD} {TABLE\|ROW} [AS] n …] [FOR EACH ROW] [WHEN (expr)] EXECUTE FUNCTION f(args)` | 第二十六片；多事件按固定顺序还原（位或无序）；`FOR EACH STATEMENT`/`NOT DEFERRABLE`/`INITIALLY IMMEDIATE`/`ALSO` 与缺省同 AST 省略；实参数字串裸写、其余 ident 引号口径 |
| `RenameStmt { OBJECT_TRIGGER }` | `ALTER TRIGGER name ON tbl RENAME TO new` | 第二十六片；书写顺序先触发器名再 ON 表 |
| `AlterObjectDependsStmt` | `ALTER {FUNCTION\|PROCEDURE\|ROUTINE} sig [NO] DEPENDS ON EXTENSION ext` / `ALTER {TRIGGER name ON tbl\|MATERIALIZED VIEW\|INDEX} rel [NO] DEPENDS ON EXTENSION ext` | 第二十六片 TRIGGER 形态；第三十一片补 FUNCTION/PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX |
| `DropStmt`（TRIGGER） | `DROP TRIGGER [IF EXISTS] name ON tbl [CASCADE]` | 第二十六片；objects = `[List(tbl…, name)]` 还原书写形态 |
| `RuleStmt` | `CREATE [OR REPLACE] RULE name AS ON {SELECT\|INSERT\|UPDATE\|DELETE} TO tbl [WHERE expr] DO [INSTEAD] {NOTHING\|stmt\|(stmt; …)}` | 第二十六片；`ALSO` 与缺省同 AST 省略（短形 `DO`）；单语句与括号单语句同 AST 取裸形态；空语句丢弃 |
| `CreateEventTrigStmt` | `CREATE EVENT TRIGGER name ON event [WHEN tag IN ('v', …) [AND …]] EXECUTE FUNCTION f()` | 第二十六片；`PROCEDURE` 同 AST 统一 FUNCTION；参数表恒 `()` |
| `AlterEventTrigStmt` | `ALTER EVENT TRIGGER name {ENABLE\|DISABLE\|ENABLE ALWAYS\|ENABLE REPLICA}` | 第二十六片；`tgenabled` 字符码还原 |
| `DropStmt`（EVENT TRIGGER） | `DROP EVENT TRIGGER [IF EXISTS] name[, …] [CASCADE]` | 第二十六片；objects 为裸 `Node::String`（上游同） |
| `CreateRoleStmt` | `CREATE ROLE\|USER\|GROUP <role> [options…]` | 第二十七片；选项按 `OptRoleList` 书写顺序；键名→关键字（`superuser`→SUPERUSER/NOSUPERUSER…、`rolemembers`→ROLE r[, …]（CREATE 族）、`addroleto`→IN ROLE、`adminmembers`→ADMIN、`validUntil`→VALID UNTIL '…'、`password`→PASSWORD '…'\|PASSWORD NULL、`connectionlimit`→CONNECTION LIMIT n、`sysid`→SYSID n） |
| `AlterRoleStmt` | `ALTER ROLE <rolespec> [options…]` / `ALTER GROUP <rolespec> {ADD\|DROP} USER r[, …]` | 第二十七片；`ALTER USER` 同 AST 取短形；`rolemembers` 取 ALTER 族拼写 USER；第三十一片起按 action=-1 / rolemembers DefElem.location∈role_list 起点还原 ALTER GROUP 形态 |
| `AlterRoleSetStmt` | `ALTER ROLE <rolespec>\|ALL [IN DATABASE db] SET\|RESET …` | 第二十七片；setstmt 复用 `VariableSetStmt` 渲染 |
| `RenameStmt`（ROLE） | `ALTER ROLE old RENAME TO new` | 第二十七片；ROLE/USER/GROUP 三形态同 AST 取短形 |
| `GrantStmt` | `GRANT\|REVOKE [GRANT OPTION FOR] <privs> ON <target> TO\|FROM <grantees> [WITH GRANT OPTION] [GRANTED BY r] [CASCADE]` | 第二十七片；privileges 空 = ALL、`ALL (cols)`、`priv (cols)`；目标：裸名=TABLE（短形）/SEQUENCE/FDW/SERVER/FUNC 族（ObjectWithArgs）/DATABASE/DOMAIN/LANGUAGE/LARGE OBJECT/PARAMETER（点分裸写）/SCHEMA/TABLESPACE/TYPE/`ALL … IN SCHEMA …`/默认权限复数形（ROUTINES→FUNCTIONS） |
| `GrantRoleStmt` | `GRANT\|REVOKE [name OPTION FOR] role[, …] TO\|FROM role[, …] [WITH opts] [GRANTED BY r] [CASCADE]` | 第二十七片；granted_roles 为 `AccessPriv`（上游 privilege_list 直传）；`WITH <opt> OPTION`（TRUE 同 AST）/`<opt> FALSE` |
| `AlterDefaultPrivilegesStmt` | `ALTER DEFAULT PRIVILEGES [IN SCHEMA s] [FOR ROLE r] GRANT\|REVOKE …` | 第二十七片；动作段复用 `GrantStmt` 渲染（targtype=Defaults→TABLES/FUNCTIONS/SEQUENCES/TYPES/SCHEMAS） |
| `CreatePolicyStmt` | `CREATE POLICY name ON tbl [AS RESTRICTIVE] [FOR cmd] [TO roles] [USING (…)] [WITH CHECK (…)]` | 第二十七片；缺省 PERMISSIVE/`FOR ALL`/缺省 `[PUBLIC,-1]` 哨兵省略；AS 子句在表后（语法顺序） |
| `AlterPolicyStmt` | `ALTER POLICY name ON tbl [TO roles] [USING (…)] [WITH CHECK (…)]` | 第二十七片 |
| `DropStmt`（POLICY） | `DROP POLICY [IF EXISTS] name ON tbl [CASCADE]` | 第二十七片；objects = 表名段 + 策略名 |
| `SecLabelStmt` | `SECURITY LABEL [FOR provider] ON <objform> IS 'label'\|NULL` | 第二十七片；objform 27 种白名单形态（any_name 族/裸名族/TYPE·DOMAIN/函数族/LARGE OBJECT）；冷对象动作臂精确拒绝 |
| `CommentStmt` | `COMMENT ON <objtype> <object> IS 'text'\|NULL` | 第三十一片；全对象族（any_name/裸名/TYPE·DOMAIN/对象签名/CONSTRAINT 表·域/POLICY·RULE·TRIGGER/TRANSFORM/OPCLASS·OPFAMILY/LARGE OBJECT/CAST）；`IS NULL` 省略文本 |
| `DropRoleStmt` | `DROP ROLE [IF EXISTS] r[, …]` | 第三十一片；USER/GROUP 同 AST 取 ROLE |
| `CreateDomainStmt` / `AlterDomainStmt` | `CREATE DOMAIN name AS type [COLLATE c] [constraints…]` / `ALTER DOMAIN name {SET\|DROP DEFAULT\|SET\|DROP NOT NULL\|ADD constraint\|DROP CONSTRAINT [IF EXISTS] name [CASCADE]\|VALIDATE CONSTRAINT name}` | 第三十一片；COLLATE 置约束前；RESTRICT 省略 |
| `CreatePLangStmt` / `CreateExtensionStmt` | `CREATE [OR REPLACE] [TRUSTED] LANGUAGE name HANDLER h [INLINE i] [VALIDATOR v]` / `CREATE EXTENSION [IF NOT EXISTS] name [SCHEMA s] [VERSION 'v'] [CASCADE]` | 第三十一片；参数缺失 LANGUAGE 产物为 CreateExtensionStmt；PROCEDURAL/空 validator/WITH 省略 |
| `CreateForeignTableStmt` | `CREATE FOREIGN TABLE [IF NOT EXISTS] rel (cols…) [INHERITS (…)] SERVER s [OPTIONS (…)]` / `… PARTITION OF parent [(cols)] <bound> SERVER s [OPTIONS (…)]` | 第三十一片；base.relkind = 'f'；空列清单保留 `()` |
| `CreateAssertionStmt` | `CREATE ASSERTION name CHECK (expr) [DEFERRABLE [INITIALLY DEFERRED]] [NOT VALID] [NO INHERIT]` | 第三十一片；`Constraint{contype=Assertion}` AST 镜像；上游动作未实现（PA8 口径） |
| `AlterTypeStmt` | `ALTER TYPE name SET (operator_def_list)` | 第三十一片；键 `ColLabel` 引号口径、`= NONE` 还原 arg=NULL |
| `RangeTableSample` | `FROM rel [AS alias] TABLESAMPLE method (args…) [REPEATABLE (expr)]` | 第三十一片；作为 FROM 项渲染（含 JOIN/子查询内） |
| `RangeTableFunc` / `RangeTableFuncCol` | `[LATERAL ]XMLTABLE([XMLNAMESPACES(ns…), ]row PASSING doc COLUMNS col…) [AS alias[(cols)]]` | 第三十二片；列选项 canonical 顺序 `PATH [DEFAULT] [NOT NULL]`；显式 `NULL` 省略；namespace `b_expr AS label` / `DEFAULT b_expr`；`from_item_sql` 接入 |
| `AlterTableMoveAllStmt` | `ALTER {TABLE\|INDEX\|MATERIALIZED VIEW} ALL IN TABLESPACE orig [OWNED BY roles] SET TABLESPACE new [NOWAIT]` | 第三十二片；镜像 parsenodes 全字段 |
| `CreateConversionStmt` | `CREATE [DEFAULT] CONVERSION name FOR 'from' TO 'to' FROM func` | 第三十二片；单引号字面量 + any_name 点分还原 |
| `AlterTableStmt` 新宿主 | `ALTER SEQUENCE\|VIEW\|MATERIALIZED VIEW\|FOREIGN TABLE [IF EXISTS] rel <cmd>[, …]` | 第三十二片；`alter_cmd_sql` 补齐 23 个新 subtype（SET STATISTICS / reloptions / COMPRESSION / IDENTITY / CONSTRAINT / INHERIT / OF / OWNER / ACCESS METHOD / TABLESPACE / OPTIONS 等） |
| `ColumnDef.compression` | 列定义追加 `COMPRESSION <mode>`（`DEFAULT` 归一 `"default"`） | 第三十二片；`column_compression` 转直译 |
| `NamedArgExpr` / VARIADIC `FuncCall` | `name => value`（`:=` 同 AST 归一 `=>`）/ `f(…, VARIADIC x)` | 第三十六片；VARIADIC 标记渲染在末位实参前 |
| `ColumnDef.coll_clause`（TableFuncElement / ALTER COLUMN TYPE / ALTER ATTRIBUTE TYPE） | `… COLLATE c` | 第三十六片；`opt_collate_clause` 直译，ALTER 位于类型后、`USING`/`CASCADE` 前 |
| `Constraint` IDENTITY 序列选项 / `ADD GENERATED … AS IDENTITY (…)` | `GENERATED … AS IDENTITY (START 1 INCREMENT 2 …)` | 第三十六片；复用 `seq_option_sql` |
| `CreateTableSpaceStmt` / `IndexStmt` / `ViewStmt` / `IntoClause.options` | `WITH (k = v, …)` | 第三十六片；`opt_reloptions` 直译，INDEX 位于 `NULLS NOT DISTINCT` 后、`TABLESPACE`/`WHERE` 前 |
| 约束级 `Constraint.options` | `UNIQUE (a) WITH (…) [USING INDEX TABLESPACE ts]` | 第三十六片；UNIQUE/PK/EXCLUDE 五臂 `opt_definition` 直译 |
| `SecLabelStmt` 冷对象 / `DropStmt` RULE / `AlterExtensionContentsStmt` FOREIGN TABLE·CONVERSION | `SECURITY LABEL …` / `DROP RULE … ON …` / `ALTER EXTENSION … ADD\|DROP FOREIGN TABLE\|CONVERSION …` | 第三十六片；6 个可达对象补齐 + 同族审计 |

## 6. 新增规则的验证清单

```bash
# 1) 重生成（§2）
/usr/local/bison-fork/bin/bison -L rust -o src/dialect/pg/parser_gen.rs \
  grammar/pg/adapted/gram_adapt.y
# 2) 编译（HANDOFF：编译期可 16G；本机 1G 编译会在 rustc 阶段被 SIGABRT）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-run'
# 3) 运行（运行期 1G，纪律要求）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse'
# 4) 账本核对：生成物中仍带 TODO 的动作臂数（第三十二片后 = 0，第三十六片维持 0；可达静默桩 = 0）
grep -c "TODO(adapt)" src/dialect/pg/parser_gen.rs
# 5) 第二片 golden（常量/列引用/别名 + parse->unparse->parse 同构）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_consts_roundtrip'
# 6) 第三片 golden（SELECT * / FROM / WHERE + 负例 span + 同构）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_from_where_roundtrip'
# 7) 第四片 golden（DISTINCT/ORDER BY/LIMIT/OFFSET + GROUP BY/HAVING + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_distinct_order_limit'
# 8) 第五片 golden（JOIN 族：各 jointype/括号/别名/链式 + 负例 span + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_join_roundtrip'
# 9) 第六片 golden（表达式族：布尔/IS NULL/IN/BETWEEN/LIKE/算术/函数调用）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_expr_roundtrip'
# 10) 第七片 golden（集合运算 UNION/INTERSECT/EXCEPT + 括号 SELECT + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_setop_roundtrip'
# 11) 第八片 golden（DML INSERT/UPDATE/DELETE + VALUES + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_dml_roundtrip'
# 12) 第九片 golden（CTE/WITH + FROM 子查询 + 标量/EXISTS/IN 子查询 + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_cte_subquery_roundtrip'
# 13) 第十片 golden（CREATE TABLE/INDEX、DROP TABLE、ALTER TABLE + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_ddl_roundtrip'
# 14) 第十一片 golden（CASE/CAST/::/COLLATE/行构造器/类型化字面量/IS TRUE/^）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_case_cast_roundtrip'
# 15) 第十二片 golden（窗口规格/命名窗口/FILTER/聚合 DISTINCT/WITHIN GROUP）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_window_roundtrip'
# 16) 第十三片 golden（NATURAL/USING、UPDATE FROM/行赋值、DELETE USING、ON CONFLICT、DROP INDEX/VIEW）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_dml_join_ext_roundtrip'
# 17) 第十四片 golden（CHECK/FK/IDENTITY/CTAS/VIEW/索引选项/高级 ALTER + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_ddl_advanced_roundtrip'
# 18) 第十五片 golden（类型矩阵/列 COLLATE/GENERATED STORED/DEFERRABLE/剩余 ALTER + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_types_roundtrip'
# 19) 第十六片 golden（SIMILAR TO/IS DISTINCT FROM/AT TIME ZONE/SQL 特殊函数子集 + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_expr_special_roundtrip'
# 20) 第十七片 golden（递归 CTE/SEARCH/CYCLE/ANY-ALL 子查询与数组形态/ARRAY 子查询/CURRENT OF + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_recursive_anyall_roundtrip'
# 21) 第十八片 golden（SQL 值函数/IS DOCUMENT/IS NORMALIZED/TREAT/NORMALIZE/COLLATION FOR/XML 族 + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_value_funcs_roundtrip'
# 22) 第十九片 golden（LATERAL/函数表/列别名表/TABLE 语句/锁定子句/SELECT INTO/分组集族/ORDER BY USING + 拒绝）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_query_misc_roundtrip'
# 23) 第二十片 golden（事务族/SET-RESET-SHOW/PREPARE-EXECUTE-DEALLOCATE/VACUUM-ANALYZE/LISTEN 族/DISCARD/CLOSE/FETCH-MOVE/DECLARE/EXPLAIN/LOCK/序列族/SCHEMA + 拒绝面）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_utility_txn_roundtrip'
# 24) 第二十一片 golden（分区族/INHERITS/临时表/ON COMMIT/TABLESPACE+USING/约束属性/EXCLUDE/USING INDEX/opclass 参数/ALTER 子命令/RENAME + 拒绝面 span）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_ddl_rest_roundtrip'
# 25) 第二十二片 golden（Bit 字面量/ARRAY 字面量/下标切片/qual_Op/JSON 构造器族/IS JSON + 负例 span）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_expr_pa8_roundtrip'
# 26) 第二十三片 golden（MERGE/TRUNCATE/COPY/CALL/DO/物化视图/RECURSIVE VIEW/OF type/LIKE/SET CONSTRAINTS + 负例 span）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_dml_utility_pa8_roundtrip'
# 27) 第二十四片 golden（CREATE/ALTER/DROP FUNCTION·PROCEDURE·ROUTINE 含 SQL 标准体与 SETOF/%TYPE、CREATE/DROP AGGREGATE 新旧语法、CREATE/ALTER/DROP OPERATOR、CREATE/DROP CAST·TRANSFORM + 负例 span）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_func_aggr_cast_roundtrip'
# 28) 第二十五片 golden（CREATE TYPE 五形态/ALTER TYPE enum+attribute 全族/CREATE·ALTER COLLATION/TEXT SEARCH 全族/ACCESS METHOD/OpClass·OpFamily/身份列选项族 + 负例 span + 体积断言）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_type_enum_pa8_roundtrip'
# 29) 第二十六片 golden（CREATE [OR REPLACE] [CONSTRAINT] TRIGGER 全族/ALTER·DROP TRIGGER/CREATE RULE 五形态/CREATE·ALTER·DROP EVENT TRIGGER + 负例 span + 体积断言）
bash -c 'ulimit -v 16777216; RUST_MIN_STACK=8388608 CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_trigger_rule_pa8_roundtrip'
# 30) 第二十七片 golden（CREATE ROLE·USER·GROUP 全选项/ALTER ROLE 选项与 SET/RENAME/GRANT·REVOKE 对象与角色两族/ALTER DEFAULT PRIVILEGES/POLICY·DROP POLICY/SECURITY LABEL 白名单 + 负例 span + 体积断言）
# 31) 第二十八片 golden（CREATE DATABASE 全选项族/ALTER DATABASE 四形态/DROP DATABASE FORCE/TABLESPACE 三族/STATISTICS 三族+DROP/CLUSTER 四形态/REINDEX 全目标/CHECKPOINT/LOAD/ALTER SYSTEM + 负例 span + 体积断言）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_database_maint_pa8_roundtrip'
bash -c 'ulimit -v 16777216; RUST_MIN_STACK=8388608 CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_role_grant_pa8_roundtrip'
# 32) 第二十九片 golden（FDW 族/SERVER 族/USER MAPPING 族/IMPORT FOREIGN SCHEMA/PUBLICATION 族（preprocess_pubobj_list 镜像）/SUBSCRIPTION 九形态/ALTER EXTENSION 十三对象族/DROP OWNED·REASSIGN OWNED + 约束 WITH 守门 + 负例 span + 体积断言）
bash -c 'ulimit -v 16777216; RUST_MIN_STACK=8388608 CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_serverside_pa8_roundtrip'
# 33) 第三十片 golden（ALTER RENAME / SET SCHEMA / OWNER 全对象族：RenameStmt 37 臂三承载形态 + AlterObjectSchemaStmt 27 臂 + AlterOwnerStmt 24 臂、IF EXISTS 组合、保留拒绝面带 span、体积断言；默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_alter_all_pa8_roundtrip'
# 34) 第三十一片 golden（COMMENT ON 全对象族/DROP ROLE·USER·GROUP/CREATE·ALTER DOMAIN/CREATE LANGUAGE/CREATE EXTENSION/CREATE FOREIGN TABLE/ALTER GROUP/CREATE ASSERTION/ALTER TYPE SET/DEPENDS ON EXTENSION/TABLESAMPLE + 负例 span + 保留拒绝面 + 体积断言；PA9 栈探针 64 KiB，默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_objects_final_pa8_roundtrip'
# 35) 第三十二片 golden（最终收尾：XMLTABLE 全族/ALTER TABLE 剩余 25 子命令/ALTER TABLE·INDEX·MATVIEW ALL IN TABLESPACE/ALTER SEQUENCE·VIEW·MATVIEW·FOREIGN TABLE 宿主/CREATE CONVERSION + 负例 span + 内部 parser mode 精确拒绝 + PA9 栈探针 64 KiB；默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_final32_pa8_roundtrip'
PROBE_CASE=xmltable PROBE_KB=64 bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_final32_pa8_roundtrip stack_frame_probe -- --ignored --exact'
# 36) 第三十三片 golden（DML/词法收尾：DEFAULT→SetToDefault / INSERT·UPDATE 目标列 indirection / U& 字符串与标识符 + UESCAPE 解码与精确错误 span / TEMP·UNLOGGED CTAS 与 VIEW / TEMP RECURSIVE VIEW；PA9 栈探针 select+dml_lex 64 KiB；默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_dml_lex_pa8_roundtrip'
PROBE_CASE=dml_lex PROBE_KB=64 bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_dml_lex_pa8_roundtrip stack_frame_probe -- --ignored --exact'
# 37) 第三十四片 golden（regress 缺口收口：DROP TYPE/DOMAIN / 表级 WITH (reloptions) / VIEW WITH CHECK OPTION + 负例 span + 保留拒绝面；PA9 栈探针 drop_rest 64 KiB；默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_drop_rest_pa8_roundtrip'
PROBE_CASE=drop_rest PROBE_KB=64 bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_drop_rest_pa8_roundtrip stack_frame_probe -- --ignored --exact'
# 38) 第三十六片 golden（oracle 缺口 11 条逐族转正：VARIADIC/命名实参/函数表与 ALTER COLUMN TYPE COLLATE/IDENTITY 序列选项/SECURITY LABEL 6 对象/DROP RULE/TABLESPACE·INDEX·VIEW·约束 WITH/ALTER EXTENSION FOREIGN TABLE·CONVERSION + 负例 span + 64 KiB 栈探针；默认 2 MiB 栈，无 RUST_MIN_STACK）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_oracle_gaps_pa8_roundtrip'
PROBE_CASE=oracle_gaps PROBE_KB=64 bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_oracle_gaps_pa8_roundtrip stack_frame_probe -- --ignored --exact'
```
