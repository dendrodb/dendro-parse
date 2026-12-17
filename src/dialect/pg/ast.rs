//! PG AST（`parsenodes.h` 的 Rust 镜像）——PP10b 已直译的 `SELECT` 子集。
//!
//! 包含常量（整数/浮点/字符串/位串/布尔/NULL）、列引用、`SELECT *`、
//! 基础 FROM（`RangeVar`/`Alias`）、JOIN 树（`JoinExpr`/`JoinType`：
//! `CROSS` / `[INNER]` / `LEFT` / `RIGHT` / `FULL [OUTER]` + `ON`）、
//! 表达式族（`A_Expr` 的运算符/IN/LIKE/BETWEEN、`BoolExpr` 的
//! AND/OR/NOT、`NullTest` 的 IS [NOT] NULL、`BooleanTest` 的
//! IS [NOT] TRUE/FALSE/UNKNOWN、`CaseExpr`/`CaseWhen`、`TypeCast`
//! （CAST/`::`/类型化字面量）、`CollateClause`、`RowExpr`、`FuncCall`
//! 函数调用）、SQL 值函数（`SQLValueFunction`：`CURRENT_TIMESTAMP` 族）
//! 与 XML 表达式（`XmlExpr`/`XmlSerialize`：`IS DOCUMENT`、`XMLCONCAT`
//! 等，第十八片）、WindowDef（`OVER` / `WINDOW` / frame）、
//! `DISTINCT [ON]`、`GROUP BY`/`HAVING`、`ORDER BY`（`SortBy`）与
//! `LIMIT`/`OFFSET`（`limitCount`/`limitOffset`/`limitOption`）、
//! 集合运算（`SetOperation` / `larg` / `rarg`）、`VALUES`（`valuesLists`）与
//! DML（`InsertStmt` / `UpdateStmt` / `DeleteStmt`）所实际
//! 构造的节点与字段；字段名与上游一致（`stmt_location`/`stmt_len`/
//! `target_list`/`sort_clause` 等按 Rust 风格命名），未入本片的字段以默认值
//! （`Node::Empty` / `Vec::new()`）显式保留，不做静默丢弃。
//!
//! 位置语义与上游一致：`location` / `stmt_location` / `stmt_len` 均为**字节偏移**
//! （i32，和 PG 的 `int` 相同）；`YyLoc.first` 是 token 起点，`YyLoc.last` 是终点
//! （半开区间）。换算见 `bison_glue`。

/// `SelectStmt` 的 targetList 元素（PG `List *targetList` 的 `Node *`）。
/// 其余变体随规则族翻译逐步引入。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Node {
    /// 上游 `NULL` 语义（空语句、未填充字段）。
    #[default]
    Empty,
    /// 顶层语句包装（`makeRawStmt`）。
    RawStmt(RawStmt),
    /// `SelectStmt`（Box 对应上游 `Node *` 间接层）。
    SelectStmt(Box<SelectStmt>),
    /// 目标列（`ResTarget`）。
    ResTarget(ResTarget),
    /// 常量（`A_Const`）。
    AConst(AConst),
    /// `DEFAULT` 表达式（`SetToDefault`：`a_expr` 的 `DEFAULT` 臂）。
    SetToDefault(Box<SetToDefault>),
    /// 参数引用（`ParamRef`：`$1`/`$2`——`c_expr: PARAM opt_indirection`）。
    ParamRef(Box<ParamRef>),
    /// `makeString` 产物（列引用 `fields` 里的字段名等）。
    String(String),
    /// `A_Star`（`.*` / `*`）。
    AStar,
    /// 列引用（`ColumnRef`）。
    ColumnRef(ColumnRef),
    /// 范围表项（`RangeVar`，FROM 的基表；`table_ref: relation_expr …`）。
    RangeVar(RangeVar),
    /// 连接树（`JoinExpr`，`joined_table` 的产物）。
    JoinExpr(JoinExpr),
    /// 表达式树节点（`A_Expr`：二元/一元运算符、LIKE/BETWEEN/IN 谓词）。
    AExpr(AExpr),
    /// 布尔逻辑（`BoolExpr`：AND / OR / NOT）。
    BoolExpr(BoolExpr),
    /// 空值测试（`NullTest`：IS [NOT] NULL）。
    NullTest(NullTest),
    /// 布尔测试（`BooleanTest`：IS [NOT] TRUE/FALSE/UNKNOWN）。
    BooleanTest(Box<BooleanTest>),
    /// 类型转换（`TypeCast`：`CAST(x AS t)` / `x::t` / 类型化字面量）。
    TypeCast(Box<TypeCast>),
    /// 排序规则（`CollateClause`：`x COLLATE c`）。
    CollateClause(Box<CollateClause>),
    /// `CASE` 表达式（`CaseExpr`）。
    CaseExpr(Box<CaseExpr>),
    /// `CASE WHEN … THEN …` 分支（`CaseWhen`）。
    CaseWhen(Box<CaseWhen>),
    /// 行构造器（`RowExpr`：`ROW(a, b)` / `(a, b)`）。
    RowExpr(Box<RowExpr>),
    /// `COALESCE(a, b, …)`（`CoalesceExpr`，第十六片）。
    CoalesceExpr(Box<CoalesceExpr>),
    /// `GREATEST(…)` / `LEAST(…)`（`MinMaxExpr`，第十六片）。
    MinMaxExpr(Box<MinMaxExpr>),
    /// SQL 值函数（`SQLValueFunction`：`CURRENT_DATE`/`CURRENT_TIME(p)`/
    /// `CURRENT_TIMESTAMP(p)`/`LOCALTIME(p)`/`LOCALTIMESTAMP(p)`/
    /// `CURRENT_ROLE`/`CURRENT_USER`/`USER`/`SESSION_USER`/
    /// `CURRENT_CATALOG`/`CURRENT_SCHEMA`，第十八片；`SYSTEM_USER` 上游
    /// 走 `FuncCall(system_user)`，不经本节点）。
    SQLValueFunction(SQLValueFunction),
    /// SQL/XML 表达式（`XmlExpr`：`IS DOCUMENT`、`XMLCONCAT`/`XMLELEMENT`/
    /// `XMLFOREST`/`XMLPARSE`/`XMLPI`/`XMLROOT`，第十八片；
    /// `XMLSERIALIZE` 上游产出独立的 `XmlSerialize` 节点）。
    XmlExpr(Box<XmlExpr>),
    /// `XMLSERIALIZE(DOCUMENT|CONTENT expr AS type [INDENT])`
    /// （`XmlSerialize`，第十八片）。
    XmlSerialize(Box<XmlSerialize>),
    /// 函数/聚合调用（`FuncCall`）。
    FuncCall(FuncCall),
    /// 命名函数实参（`NamedArgExpr`：`a => 1` / `a := 1`，第三十六片）。
    NamedArgExpr(Box<NamedArgExpr>),
    /// 窗口定义（`WindowDef`：`WINDOW w AS (…)` 列表元素；`FuncCall.over`
    /// 直接持有 `Option<WindowDef>`，不经过本变体）。
    WindowDef(Box<WindowDef>),
    /// 上游 `List *`（作为 `Node *` 出现时，如 `A_Expr.rexpr` 的 IN/BETWEEN 列表）。
    List(Vec<Node>),
    /// 排序项（`SortBy`，`ORDER BY` 列表元素）。
    SortBy(SortBy),
    /// `INSERT` 语句（`InsertStmt`）。
    InsertStmt(Box<InsertStmt>),
    /// `UPDATE` 语句（`UpdateStmt`）。
    UpdateStmt(Box<UpdateStmt>),
    /// `DELETE` 语句（`DeleteStmt`）。
    DeleteStmt(Box<DeleteStmt>),
    /// `WITH` 子句（`WithClause`）。
    WithClause(Box<WithClause>),
    /// 单个 CTE（`CommonTableExpr`）。
    CommonTableExpr(Box<CommonTableExpr>),
    /// FROM 子查询（`RangeSubselect`）。
    RangeSubselect(Box<RangeSubselect>),
    /// 子查询表达式（`SubLink`：标量 / `EXISTS` / `IN (subquery)` /
    /// `<expr> <op> ANY|ALL (subquery)` / `ARRAY (subquery)`，第十七片）。
    SubLink(Box<SubLink>),
    /// `WHERE CURRENT OF cursor`（`CurrentOfExpr`，第十七片）。
    CurrentOfExpr(Box<CurrentOfExpr>),
    /// CTE `SEARCH [DEPTH|BREADTH] FIRST BY … SET …`（`CTESearchClause`，
    /// 第十七片）。
    CTESearchClause(Box<CTESearchClause>),
    /// CTE `CYCLE … SET … [TO … DEFAULT …] USING …`（`CTECycleClause`，
    /// 第十七片）。
    CTECycleClause(Box<CTECycleClause>),
    /// `CREATE TABLE`（`CreateStmt`）。
    CreateStmt(Box<CreateStmt>),
    /// 表元素（`ColumnDef` / `Constraint` 等，`tableElts` 元素）。
    ColumnDef(Box<ColumnDef>),
    /// 约束（`Constraint`：列约束 / 表约束）。
    Constraint(Box<Constraint>),
    /// `CREATE INDEX`（`IndexStmt`）。
    IndexStmt(Box<IndexStmt>),
    /// `DROP TABLE`（`DropStmt`）。
    DropStmt(Box<DropStmt>),
    /// `ALTER TABLE`（`AlterTableStmt`）。
    AlterTableStmt(Box<AlterTableStmt>),
    /// `ALTER TABLE` 子命令（`AlterTableCmd`）。
    AlterTableCmd(Box<AlterTableCmd>),
    /// 索引列（`IndexElem`，`index_params` 列表元素）。
    IndexElem(Box<IndexElem>),
    /// `ON CONFLICT` 子句（`OnConflictClause`）。
    OnConflictClause(Box<OnConflictClause>),
    /// `MultiAssignRef`（`UPDATE … SET (a, b) = row` 的单列映射项）。
    MultiAssignRef(Box<MultiAssignRef>),
    /// `CREATE [OR REPLACE] VIEW`（`ViewStmt`）。
    ViewStmt(Box<ViewStmt>),
    /// `CREATE TABLE AS`（`CreateTableAsStmt`）。
    CreateTableAsStmt(Box<CreateTableAsStmt>),
    /// `IntoClause`（`CREATE TABLE AS` / `SELECT INTO` 的目标描述）。
    IntoClause(Box<IntoClause>),
    /// `ALTER … RENAME`（`RenameStmt`）。
    RenameStmt(Box<RenameStmt>),
    /// `ALTER … SET SCHEMA`（`AlterObjectSchemaStmt`，第三十片）。
    AlterObjectSchemaStmt(Box<AlterObjectSchemaStmt>),
    /// `ALTER … OWNER TO`（`AlterOwnerStmt`，第三十片）。
    AlterOwnerStmt(Box<AlterOwnerStmt>),
    /// 别名节点（`T_Alias`；`func_alias_clause` 的二元素 List 以
    /// `[Node::Alias|Node::Empty, Node::List(coldeflist)]` 携带，第十九片）。
    Alias(Alias),
    /// 函数表（`RangeFunction`：`FROM f()` / `ROWS FROM (…)` [WITH ORDINALITY]，
    /// 第十九片）。
    RangeFunction(Box<RangeFunction>),
    /// 锁定子句（`LockingClause`：`FOR UPDATE [OF …] [NOWAIT|SKIP LOCKED]`，
    /// `SelectStmt.lockingClause` 元素，第十九片）。
    LockingClause(Box<LockingClause>),
    /// 分组集（`GroupingSet`：`GROUP BY ()` / `ROLLUP(…)` / `CUBE(…)` /
    /// `GROUPING SETS(…)`，第十九片）。
    GroupingSet(Box<GroupingSet>),
    /// `GROUPING(…)` 函数（`GroupingFunc`，第十九片）。
    GroupingFunc(Box<GroupingFunc>),
    /// 事务控制语句（`TransactionStmt`：`BEGIN`/`START TRANSACTION`/`COMMIT`/
    /// `ROLLBACK`/`SAVEPOINT`/`RELEASE`/`ROLLBACK TO`/`PREPARE TRANSACTION`/
    /// `COMMIT|ROLLBACK PREPARED`/`ABORT`/`END`，第二十片）。
    TransactionStmt(Box<TransactionStmt>),
    /// 事务模式项（`transaction_mode_item` 产出的 `makeDefElem` 的专用镜像，
    /// `TransactionStmt.options` / `VariableSetStmt.args`(VAR_SET_MULTI) 元素，
    /// 第二十片；受控偏差：上游放 `DefElem`，本镜像以类型化节点承载，
    /// 见 DEVIATIONS D-41）。
    TransactionCmd(TransactionCmd),
    /// `SET`/`RESET`（`VariableSetStmt`；上游 `VariableResetStmt` 产出同一
    /// 节点类型，第二十片）。
    VariableSetStmt(Box<VariableSetStmt>),
    /// `SHOW`（`VariableShowStmt`，第二十片）。
    VariableShowStmt(Box<VariableShowStmt>),
    /// `PREPARE name [(types)] AS stmt`（`PrepareStmt`，第二十片）。
    PrepareStmt(Box<PrepareStmt>),
    /// `EXECUTE name [(args)]`（`ExecuteStmt`，第二十片）。
    ExecuteStmt(Box<ExecuteStmt>),
    /// `DEALLOCATE [PREPARE] name|ALL`（`DeallocateStmt`，第二十片）。
    DeallocateStmt(Box<DeallocateStmt>),
    /// `VACUUM`/`ANALYZE`（`VacuumStmt`，第二十片）。
    VacuumStmt(Box<VacuumStmt>),
    /// `VACUUM`/`ANALYZE` 的单表项（`VacuumRelation`，第二十片）。
    VacuumRelation(Box<VacuumRelation>),
    /// `LISTEN`（`ListenStmt`，第二十片）。
    ListenStmt(Box<ListenStmt>),
    /// `NOTIFY`（`NotifyStmt`，第二十片）。
    NotifyStmt(Box<NotifyStmt>),
    /// `UNLISTEN`（`UnlistenStmt`，第二十片）。
    UnlistenStmt(Box<UnlistenStmt>),
    /// `DISCARD`（`DiscardStmt`，第二十片）。
    DiscardStmt(Box<DiscardStmt>),
    /// `CLOSE`（`ClosePortalStmt`，第二十片）。
    ClosePortalStmt(Box<ClosePortalStmt>),
    /// `FETCH`/`MOVE`（`FetchStmt`，第二十片）。
    FetchStmt(Box<FetchStmt>),
    /// `DECLARE … CURSOR … FOR select`（`DeclareCursorStmt`，第二十片）。
    DeclareCursorStmt(Box<DeclareCursorStmt>),
    /// `EXPLAIN [options] stmt`（`ExplainStmt`，第二十片）。
    ExplainStmt(Box<ExplainStmt>),
    /// `LOCK [TABLE] … IN … MODE [NOWAIT]`（`LockStmt`，第二十片）。
    LockStmt(Box<LockStmt>),
    /// `CREATE [TEMP] SEQUENCE …`（`CreateSeqStmt`，第二十片）。
    CreateSeqStmt(Box<CreateSeqStmt>),
    /// `ALTER SEQUENCE …`（`AlterSeqStmt`，第二十片）。
    AlterSeqStmt(Box<AlterSeqStmt>),
    /// `CREATE SCHEMA …`（`CreateSchemaStmt`，第二十片；内嵌子语句形态
    /// 显式拒绝）。
    CreateSchemaStmt(Box<CreateSchemaStmt>),
    /// 通用选项项（`DefElem`：`VACUUM`/`ANALYZE`/`EXPLAIN` 选项与序列选项，
    /// 第二十片）。
    DefElem(Box<DefElem>),
    /// 角色规格（`RoleSpec`：`CREATE SCHEMA … AUTHORIZATION …`，第二十片）。
    RoleSpec(RoleSpec),
    /// 类型名作为节点（`TypeName *` 直接作为 `Node *` 出现处：序列选项
    /// `AS <type>` 的 `DefElem.arg`，第二十片）。
    TypeName(Box<TypeName>),
    /// `PARTITION BY` 规格（`PartitionSpec`：`CREATE TABLE …
    /// PARTITION BY {RANGE|LIST|HASH} (…)`，第二十一片）。
    PartitionSpec(Box<PartitionSpec>),
    /// 分区键元素（`PartitionElem`：列 / 表达式 + COLLATE + opclass，
    /// `PartitionSpec.partParams` 元素，第二十一片）。
    PartitionElem(Box<PartitionElem>),
    /// 分区边界（`PartitionBoundSpec`：`FOR VALUES IN/FROM…TO/WITH (…)`/
    /// `DEFAULT`，`CreateStmt.partbound` 与 `PartitionCmd.bound`，
    /// 第二十一片）。
    PartitionBoundSpec(Box<PartitionBoundSpec>),
    /// `ATTACH/DETACH PARTITION` 子命令载荷（`PartitionCmd`，
    /// `AlterTableCmd.def`，第二十一片）。
    PartitionCmd(Box<PartitionCmd>),
    /// `REPLICA IDENTITY …` 载荷（`ReplicaIdentityStmt`，
    /// `AlterTableCmd.def`，第二十一片）。
    ReplicaIdentityStmt(Box<ReplicaIdentityStmt>),
    /// `ARRAY[…]` 数组字面量（`A_ArrayExpr`：`array_expr` /
    /// `c_expr: ARRAY array_expr`，第二十二片）。
    AArrayExpr(Box<AArrayExpr>),
    /// 数组下标/切片（`A_Indices`：`indirection_el` 的 `[expr]` /
    /// `[l:u]` 形态，第二十二片）。
    AIndices(Box<AIndices>),
    /// 下标/字段选择间接（`A_Indirection`：`(expr)[1].f` /
    /// `ColId` 带下标的列引用，第二十二片）。
    AIndirection(Box<AIndirection>),
    /// JSON `FORMAT` 子句（`JsonFormat`：`FORMAT JSON [ENCODING …]`，
    /// 第二十二片）。
    JsonFormat(Box<JsonFormat>),
    /// JSON `RETURNING` 的格式+目标类型（`JsonReturning`，仅作为
    /// `JsonOutput.returning` 出现，第二十二片）。
    JsonReturning(Box<JsonReturning>),
    /// JSON `RETURNING type [FORMAT …]` 子句（`JsonOutput`，第二十二片）。
    JsonOutput(Box<JsonOutput>),
    /// JSON 值表达式（`JsonValueExpr`：`a_expr [FORMAT JSON …]`，
    /// 第二十二片）。
    JsonValueExpr(Box<JsonValueExpr>),
    /// JSON 对象键值对（`JsonKeyValue`：`k : v` / `k VALUE v`，第二十二片）。
    JsonKeyValue(Box<JsonKeyValue>),
    /// `JSON_OBJECT(…)` 构造器（`JsonObjectConstructor`，第二十二片）。
    JsonObjectConstructor(Box<JsonObjectConstructor>),
    /// `JSON_ARRAY(v, …)` 构造器（`JsonArrayConstructor`，第二十二片）。
    JsonArrayConstructor(Box<JsonArrayConstructor>),
    /// `JSON_ARRAY(subquery)` 构造器（`JsonArrayQueryConstructor`，
    /// 第二十二片）。
    JsonArrayQueryConstructor(Box<JsonArrayQueryConstructor>),
    /// `JSON_OBJECTAGG`/`JSON_ARRAYAGG` 公共聚合装饰
    /// （`JsonAggConstructor`，仅作为构造器字段出现，第二十二片）。
    JsonAggConstructor(Box<JsonAggConstructor>),
    /// `JSON_OBJECTAGG(…)`（`JsonObjectAgg`，第二十二片）。
    JsonObjectAgg(Box<JsonObjectAgg>),
    /// `JSON_ARRAYAGG(…)`（`JsonArrayAgg`，第二十二片）。
    JsonArrayAgg(Box<JsonArrayAgg>),
    /// `expr IS [NOT] JSON …` 谓词（`JsonIsPredicate`，第二十二片）。
    JsonIsPredicate(Box<JsonIsPredicate>),
    /// `MERGE INTO … USING … ON … WHEN …`（`MergeStmt` + `MergeWhenClause`，
    /// 第二十三片）。
    MergeStmt(Box<MergeStmt>),
    /// `MERGE` 的 `WHEN [NOT] MATCHED [AND …] THEN …` 分支
    /// （`MergeWhenClause`，仅作为 `MergeStmt.mergeWhenClauses` 元素出现，
    /// 第二十三片）。
    MergeWhenClause(Box<MergeWhenClause>),
    /// `TRUNCATE [TABLE] …`（`TruncateStmt`，第二十三片）。
    TruncateStmt(Box<TruncateStmt>),
    /// `COPY … FROM|TO …`（`CopyStmt`，第二十三片；文件 IO/STDIN 只在 AST
    /// 层镜像，wire 执行语义未支持——PA8 讨论项 1）。
    CopyStmt(Box<CopyStmt>),
    /// `CALL proc(args)`（`CallStmt`，第二十三片）。
    CallStmt(Box<CallStmt>),
    /// `DO [LANGUAGE x] $$body$$`（`DoStmt`，第二十三片；体不解析——PA8
    /// 讨论项 2）。
    DoStmt(Box<DoStmt>),
    /// `REFRESH MATERIALIZED VIEW …`（`RefreshMatViewStmt`，第二十三片）。
    RefreshMatViewStmt(Box<RefreshMatViewStmt>),
    /// `CREATE TABLE … (LIKE tbl INCLUDING …)`（`TableLikeClause`，
    /// `CreateStmt.tableElts` 元素，第二十三片）。
    TableLikeClause(Box<TableLikeClause>),
    /// `SET CONSTRAINTS … {DEFERRED|IMMEDIATE}`（`ConstraintsSetStmt`，
    /// 第二十三片）。
    ConstraintsSetStmt(Box<ConstraintsSetStmt>),
    /// 函数/聚合形参（`FunctionParameter`：`func_arg` / `table_func_column` /
    /// `aggr_arg`，第二十四片）。
    FunctionParameter(Box<FunctionParameter>),
    /// 带参数签名的对象引用（`ObjectWithArgs`：`function_with_argtypes` /
    /// `aggregate_with_argtypes` / `operator_with_argtypes`，第二十四片）。
    ObjectWithArgs(Box<ObjectWithArgs>),
    /// `CREATE [OR REPLACE] FUNCTION|PROCEDURE …`（`CreateFunctionStmt`，
    /// 第二十四片）。
    CreateFunctionStmt(Box<CreateFunctionStmt>),
    /// SQL 标准函数体 `RETURN expr`（`ReturnStmt`，第二十四片）。
    ReturnStmt(Box<ReturnStmt>),
    /// `ALTER FUNCTION|PROCEDURE|ROUTINE …`（`AlterFunctionStmt`，第二十四片）。
    AlterFunctionStmt(Box<AlterFunctionStmt>),
    /// `CREATE [OR REPLACE] AGGREGATE`（新旧语法）与 `CREATE OPERATOR`
    /// （PG16 统一走 `DefineStmt`，第二十四片）。
    DefineStmt(Box<DefineStmt>),
    /// `ALTER OPERATOR … SET (…)`（`AlterOperatorStmt`，第二十四片）。
    AlterOperatorStmt(Box<AlterOperatorStmt>),
    /// `CREATE CAST (src AS tgt) …`（`CreateCastStmt`，第二十四片）。
    CreateCastStmt(Box<CreateCastStmt>),
    /// `CREATE [OR REPLACE] TRANSFORM FOR type LANGUAGE lang (…)`
    /// （`CreateTransformStmt`，第二十四片）。
    CreateTransformStmt(Box<CreateTransformStmt>),
    /// `CREATE TYPE name AS (attrs)`（`CompositeTypeStmt`，第二十五片）。
    CompositeTypeStmt(Box<CompositeTypeStmt>),
    /// `CREATE TYPE name AS ENUM (labels)`（`CreateEnumStmt`，第二十五片）。
    CreateEnumStmt(Box<CreateEnumStmt>),
    /// `CREATE TYPE name AS RANGE (params)`（`CreateRangeStmt`，第二十五片）。
    CreateRangeStmt(Box<CreateRangeStmt>),
    /// `ALTER TYPE … ADD VALUE|RENAME VALUE`（`AlterEnumStmt`，第二十五片）。
    AlterEnumStmt(Box<AlterEnumStmt>),
    /// `CREATE ACCESS METHOD name TYPE … HANDLER …`（`CreateAmStmt`，第二十五片）。
    CreateAmStmt(Box<CreateAmStmt>),
    /// `CREATE OPERATOR CLASS …`（`CreateOpClassStmt`，第二十五片）。
    CreateOpClassStmt(Box<CreateOpClassStmt>),
    /// opclass/family 成员项（`CreateOpClassItem`，仅作为 items 元素出现，
    /// 第二十五片）。
    CreateOpClassItem(Box<CreateOpClassItem>),
    /// `CREATE OPERATOR FAMILY …`（`CreateOpFamilyStmt`，第二十五片）。
    CreateOpFamilyStmt(Box<CreateOpFamilyStmt>),
    /// `ALTER OPERATOR FAMILY … ADD|DROP …`（`AlterOpFamilyStmt`，第二十五片）。
    AlterOpFamilyStmt(Box<AlterOpFamilyStmt>),
    /// `ALTER TEXT SEARCH DICTIONARY … (…)`（`AlterTSDictionaryStmt`，第二十五片）。
    AlterTSDictionaryStmt(Box<AlterTSDictionaryStmt>),
    /// `ALTER TEXT SEARCH CONFIGURATION … MAPPING …`（`AlterTSConfigurationStmt`，
    /// 第二十五片）。
    AlterTSConfigurationStmt(Box<AlterTSConfigurationStmt>),
    /// `ALTER COLLATION … REFRESH VERSION`（`AlterCollationStmt`，第二十五片）。
    AlterCollationStmt(Box<AlterCollationStmt>),
    /// `CREATE [OR REPLACE] [CONSTRAINT] TRIGGER …`（`CreateTrigStmt`，
    /// 第二十六片）。
    CreateTrigStmt(Box<CreateTrigStmt>),
    /// `REFERENCING` 的单个转换关系（`TriggerTransition`，仅作为
    /// `CreateTrigStmt.transitionRels` 元素出现，第二十六片）。
    TriggerTransition(Box<TriggerTransition>),
    /// `CREATE [OR REPLACE] RULE …`（`RuleStmt`，第二十六片）。
    RuleStmt(Box<RuleStmt>),
    /// `CREATE EVENT TRIGGER …`（`CreateEventTrigStmt`，第二十六片）。
    CreateEventTrigStmt(Box<CreateEventTrigStmt>),
    /// `ALTER EVENT TRIGGER … {ENABLE|DISABLE|ENABLE [ALWAYS|REPLICA]}`
    /// （`AlterEventTrigStmt`，第二十六片）。
    AlterEventTrigStmt(Box<AlterEventTrigStmt>),
    /// `ALTER TRIGGER … [NO] DEPENDS ON EXTENSION …`
    /// （`AlterObjectDependsStmt`；本片只译 TRIGGER 形态，第二十六片）。
    AlterObjectDependsStmt(Box<AlterObjectDependsStmt>),
    /// `CREATE ROLE|USER|GROUP …`（`CreateRoleStmt`，第二十七片）。
    CreateRoleStmt(Box<CreateRoleStmt>),
    /// `ALTER ROLE|USER …`（选项形态，`AlterRoleStmt`，第二十七片）。
    AlterRoleStmt(Box<AlterRoleStmt>),
    /// `ALTER ROLE|USER … [IN DATABASE db] SET|RESET …`
    /// （`AlterRoleSetStmt`，第二十七片）。
    AlterRoleSetStmt(Box<AlterRoleSetStmt>),
    /// `GRANT|REVOKE … ON … TO|FROM …`（`GrantStmt`，第二十七片；
    /// `ALTER DEFAULT PRIVILEGES` 的 `DefACLAction` 同产出本节点）。
    GrantStmt(Box<GrantStmt>),
    /// `GRANT|REVOKE role[, …] TO|FROM role[, …]`
    /// （`GrantRoleStmt`，第二十七片）。
    GrantRoleStmt(Box<GrantRoleStmt>),
    /// 单条权限（`AccessPriv`：`privilege` / `ALL '(' cols ')'`；
    /// `GRANT role TO role` 的角色名经 `privilege_list` 也落本节点，
    /// 上游同形，第二十七片）。
    AccessPriv(Box<AccessPriv>),
    /// `GRANT/REVOKE` 目标描述（`PrivTarget`：仅语法内部承载
    /// `targtype`/`objtype`/`objs` 三元组，第二十七片）。
    PrivTarget(Box<PrivTarget>),
    /// `ALTER DEFAULT PRIVILEGES …`（`AlterDefaultPrivilegesStmt`，
    /// 第二十七片）。
    AlterDefaultPrivilegesStmt(Box<AlterDefaultPrivilegesStmt>),
    /// `CREATE POLICY …`（`CreatePolicyStmt`，第二十七片）。
    CreatePolicyStmt(Box<CreatePolicyStmt>),
    /// `ALTER POLICY …`（`AlterPolicyStmt`，第二十七片）。
    AlterPolicyStmt(Box<AlterPolicyStmt>),
    /// `SECURITY LABEL …`（`SecLabelStmt`，第二十七片）。
    SecLabelStmt(Box<SecLabelStmt>),
    /// `CREATE DATABASE …`（`CreatedbStmt`，第二十八片）。
    CreatedbStmt(Box<CreatedbStmt>),
    /// `ALTER DATABASE name [WITH] createdb_opt_list` 与
    /// `ALTER DATABASE name SET TABLESPACE name`（`AlterDatabaseStmt`，
    /// 第二十八片；`REFRESH COLLATION VERSION` 形态产出独立节点
    /// `AlterDatabaseRefreshCollStmt`，上游同）。
    AlterDatabaseStmt(Box<AlterDatabaseStmt>),
    /// `ALTER DATABASE name REFRESH COLLATION VERSION`
    /// （`AlterDatabaseRefreshCollStmt`，第二十八片）。
    AlterDatabaseRefreshCollStmt(Box<AlterDatabaseRefreshCollStmt>),
    /// `ALTER DATABASE name SET|RESET …`（`AlterDatabaseSetStmt`，第二十八片）。
    AlterDatabaseSetStmt(Box<AlterDatabaseSetStmt>),
    /// `DROP DATABASE [IF EXISTS] name [(options)]`（`DropdbStmt`，第二十八片）。
    DropdbStmt(Box<DropdbStmt>),
    /// `CREATE TABLESPACE …`（`CreateTableSpaceStmt`，第二十八片）。
    CreateTableSpaceStmt(Box<CreateTableSpaceStmt>),
    /// `ALTER TABLESPACE name SET|RESET reloptions`
    /// （`AlterTableSpaceOptionsStmt`，第二十八片）。
    AlterTableSpaceOptionsStmt(Box<AlterTableSpaceOptionsStmt>),
    /// `DROP TABLESPACE [IF EXISTS] name`（`DropTableSpaceStmt`，第二十八片）。
    DropTableSpaceStmt(Box<DropTableSpaceStmt>),
    /// `CREATE STATISTICS …`（`CreateStatsStmt`，第二十八片）。
    CreateStatsStmt(Box<CreateStatsStmt>),
    /// `ALTER STATISTICS … SET STATISTICS n`（`AlterStatsStmt`，第二十八片）。
    AlterStatsStmt(Box<AlterStatsStmt>),
    /// 统计目标单元素（`StatsElem`：列名或表达式，仅作为
    /// `CreateStatsStmt.exprs` 元素出现，第二十八片）。
    StatsElem(Box<StatsElem>),
    /// `CLUSTER …`（`ClusterStmt`，第二十八片）。
    ClusterStmt(Box<ClusterStmt>),
    /// `REINDEX …`（`ReindexStmt`，第二十八片）。
    ReindexStmt(Box<ReindexStmt>),
    /// `CHECKPOINT`（`CheckPointStmt`，第二十八片；上游叶节点无字段）。
    CheckPointStmt,
    /// `LOAD 'file'`（`LoadStmt`，第二十八片）。
    LoadStmt(Box<LoadStmt>),
    /// `ALTER SYSTEM SET|RESET …`（`AlterSystemStmt`，第二十八片）。
    AlterSystemStmt(Box<AlterSystemStmt>),
    // ---- 第二十九片：FDW / SERVER / USER MAPPING / IMPORT FOREIGN SCHEMA ----
    /// `CREATE FOREIGN DATA WRAPPER …`（`CreateFdwStmt`，第二十九片）。
    CreateFdwStmt(Box<CreateFdwStmt>),
    /// `ALTER FOREIGN DATA WRAPPER …`（`AlterFdwStmt`，第二十九片）。
    AlterFdwStmt(Box<AlterFdwStmt>),
    /// `CREATE SERVER …`（`CreateForeignServerStmt`，第二十九片）。
    CreateForeignServerStmt(Box<CreateForeignServerStmt>),
    /// `ALTER SERVER …`（`AlterForeignServerStmt`，第二十九片）。
    AlterForeignServerStmt(Box<AlterForeignServerStmt>),
    /// `CREATE USER MAPPING …`（`CreateUserMappingStmt`，第二十九片）。
    CreateUserMappingStmt(Box<CreateUserMappingStmt>),
    /// `ALTER USER MAPPING …`（`AlterUserMappingStmt`，第二十九片）。
    AlterUserMappingStmt(Box<AlterUserMappingStmt>),
    /// `DROP USER MAPPING …`（`DropUserMappingStmt`，第二十九片）。
    DropUserMappingStmt(Box<DropUserMappingStmt>),
    /// 上游 gram.y 私有容器 `ImportQual`（`import_qualification` 产物，
    /// 仅作为 `ImportForeignSchemaStmt` 的中间载体，第二十九片）。
    ImportQual(Box<ImportQual>),
    /// `IMPORT FOREIGN SCHEMA …`（`ImportForeignSchemaStmt`，第二十九片）。
    ImportForeignSchemaStmt(Box<ImportForeignSchemaStmt>),
    // ---- 第二十九片：PUBLICATION / SUBSCRIPTION 族 ----
    /// `CREATE PUBLICATION …`（`CreatePublicationStmt`，第二十九片）。
    CreatePublicationStmt(Box<CreatePublicationStmt>),
    /// `ALTER PUBLICATION …`（`AlterPublicationStmt`，第二十九片）。
    AlterPublicationStmt(Box<AlterPublicationStmt>),
    /// `PublicationObjSpec`（`pub_obj_list` 元素，第二十九片）。
    PublicationObjSpec(Box<PublicationObjSpec>),
    /// `PublicationTable`（`PublicationObjSpec.pubtable` 载荷，第二十九片）。
    PublicationTable(Box<PublicationTable>),
    /// `CREATE SUBSCRIPTION …`（`CreateSubscriptionStmt`，第二十九片）。
    CreateSubscriptionStmt(Box<CreateSubscriptionStmt>),
    /// `ALTER SUBSCRIPTION …`（`AlterSubscriptionStmt`，第二十九片）。
    AlterSubscriptionStmt(Box<AlterSubscriptionStmt>),
    /// `DROP SUBSCRIPTION …`（`DropSubscriptionStmt`，第二十九片）。
    DropSubscriptionStmt(Box<DropSubscriptionStmt>),
    // ---- 第二十九片：ALTER EXTENSION 族 / DROP OWNED / REASSIGN OWNED ----
    /// `ALTER EXTENSION … UPDATE`（`AlterExtensionStmt`，第二十九片）。
    AlterExtensionStmt(Box<AlterExtensionStmt>),
    /// `ALTER EXTENSION … ADD|DROP …`（`AlterExtensionContentsStmt`，
    /// 第二十九片）。
    AlterExtensionContentsStmt(Box<AlterExtensionContentsStmt>),
    /// `DROP OWNED BY …`（`DropOwnedStmt`，第二十九片）。
    DropOwnedStmt(Box<DropOwnedStmt>),
    /// `REASSIGN OWNED BY … TO …`（`ReassignOwnedStmt`，第二十九片）。
    ReassignOwnedStmt(Box<ReassignOwnedStmt>),
    // ---- 第三十一片：对象管理收尾（COMMENT / ROLE / DOMAIN / LANGUAGE /
    // EXTENSION / FOREIGN TABLE / ASSERTION / ALTER TYPE SET / DEPENDS /
    // TABLESAMPLE）----
    /// `COMMENT ON …`（`CommentStmt`，第三十一片）。
    CommentStmt(Box<CommentStmt>),
    /// `DROP ROLE|USER|GROUP …`（`DropRoleStmt`，第三十一片）。
    DropRoleStmt(Box<DropRoleStmt>),
    /// `CREATE DOMAIN …`（`CreateDomainStmt`，第三十一片）。
    CreateDomainStmt(Box<CreateDomainStmt>),
    /// `ALTER DOMAIN …`（`AlterDomainStmt`，第三十一片）。
    AlterDomainStmt(Box<AlterDomainStmt>),
    /// `CREATE [OR REPLACE] [TRUSTED] LANGUAGE …`（`CreatePLangStmt`，第三十一片）。
    CreatePLangStmt(Box<CreatePLangStmt>),
    /// `CREATE EXTENSION …`（`CreateExtensionStmt`，第三十一片）。
    CreateExtensionStmt(Box<CreateExtensionStmt>),
    /// `CREATE FOREIGN TABLE …`（`CreateForeignTableStmt`，第三十一片）。
    CreateForeignTableStmt(Box<CreateForeignTableStmt>),
    /// `CREATE ASSERTION …`（`CreateAssertionStmt`，第三十一片）。
    CreateAssertionStmt(Box<CreateAssertionStmt>),
    /// `ALTER TYPE … SET (…)`（`AlterTypeStmt`，第三十一片）。
    AlterTypeStmt(Box<AlterTypeStmt>),
    /// `TABLESAMPLE`（`RangeTableSample`，FROM 项装饰，第三十一片）。
    RangeTableSample(Box<RangeTableSample>),
    // ---- 第三十二片：最终收尾（XMLTABLE / CREATE CONVERSION /
    // ALTER TABLE ALL IN TABLESPACE）----
    /// `CREATE [DEFAULT] CONVERSION …`（`CreateConversionStmt`，第三十二片）。
    CreateConversionStmt(Box<CreateConversionStmt>),
    /// `XMLTABLE(…)` FROM 项（`RangeTableFunc`，第三十二片）。
    RangeTableFunc(Box<RangeTableFunc>),
    /// `XMLTABLE` 列定义（`RangeTableFuncCol`，`RangeTableFunc.columns`
    /// 元素，第三十二片）。
    RangeTableFuncCol(Box<RangeTableFuncCol>),
    /// `ALTER TABLE|INDEX|MATERIALIZED VIEW ALL IN TABLESPACE …`
    /// （`AlterTableMoveAllStmt`，第三十二片）。
    AlterTableMoveAllStmt(Box<AlterTableMoveAllStmt>),
}

impl Node {
    /// 上游 `node == NULL` 的镜像判定。
    pub fn is_empty(&self) -> bool {
        matches!(self, Node::Empty)
    }
}

/// PG `RawStmt`：顶层语句 + 文本区间。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawStmt {
    pub stmt: Box<Node>,
    /// 语句起始字节偏移（`@2 + 1` / 0）。
    pub stmt_location: i32,
    /// 语句长度；无分号时为 0（上游同语义，`updateRawStmtEnd` 补齐）。
    pub stmt_len: i32,
}

impl RawStmt {
    pub fn new(stmt: Node, stmt_location: i32) -> Self {
        Self {
            stmt: Box::new(stmt),
            stmt_location,
            stmt_len: 0,
        }
    }
}

/// PG `SelectStmt`。由用户规则 1678（无 DISTINCT）与 1679（`DISTINCT [ON]`）
/// 构造叶子节点；集合运算（`UNION`/`INTERSECT`/`EXCEPT`）由 `makeSetOp`
/// 构造 `op` / `all` / `larg` / `rarg` 字段。本片已填 `distinctClause` /
/// `targetList` / `fromClause` / `whereClause` / `groupClause` / `groupDistinct` /
/// `havingClause`，以及 `select_no_parens` 阶段由 `insertSelectOptions` 插入的
/// `sortClause` / `limitOffset` / `limitCount` / `limitOption`。集合运算节点上
/// 这些“两侧通用”的字段（`sortClause`/`limit*`/`withClause`）同样有效
/// （ORDER BY/LIMIT/`WITH` 作用于整个集合运算）。`intoClause` 未支持（显式
/// 拒绝）；`withClause` 自第九片起建模（`Node::WithClause`，空形态
/// `Node::Empty`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectStmt {
    /// `distinctClause`：`[Node::Empty]` = 上游 `list_make1(NIL)`（`SELECT
    /// DISTINCT`，表示“所有目标列”）；非空表达式列表 = `DISTINCT ON (…)`；
    /// 空列表 = 没有 DISTINCT。
    pub distinct_clause: Vec<Node>,
    /// `targetList`。
    pub target_list: Vec<Node>,
    /// `valuesLists`：`VALUES` 的行列表，每个元素是 `Node::List`（一行表达式）。
    /// 非空时表示该 `SelectStmt` 是 `VALUES (…), (…)`（`target_list`/`from_clause`
    /// 为空）；`INSERT … VALUES` 经 `insert_rest: SelectStmt` 复用本字段。
    pub values_lists: Vec<Node>,
    /// `intoClause`（对应上游 `IntoClause *`）。
    pub into_clause: Box<Node>,
    /// `fromClause`。
    pub from_clause: Vec<Node>,
    /// `whereClause`（对应上游 `Node *`）。
    pub where_clause: Box<Node>,
    /// `groupClause`（PG 16 拆成 `groupClause` + `groupDistinct`）。
    pub group_clause: Vec<Node>,
    /// `groupDistinct`（`GROUP BY [ALL|DISTINCT]`；只有 DISTINCT 为 `true`）。
    pub group_distinct: bool,
    /// `havingClause`（对应上游 `Node *`）。
    pub having_clause: Box<Node>,
    /// `windowClause`（`WINDOW` 子句的 `WindowDef` 列表，元素为
    /// `Node::WindowDef`；无则空）。
    pub window_clause: Vec<Node>,
    /// `sortClause`（`ORDER BY` 的 `SortBy` 列表；`insertSelectOptions` 填入）。
    pub sort_clause: Vec<Node>,
    /// `limitOffset`（对应上游 `Node *`；无 OFFSET 为 `Node::Empty`）。
    pub limit_offset: Box<Node>,
    /// `limitCount`（对应上游 `Node *`；`LIMIT ALL` 是 `isnull` 常量，无 LIMIT
    /// 为 `Node::Empty`）。
    pub limit_count: Box<Node>,
    /// `limitOption`（上游 `LimitOption`）。
    pub limit_option: LimitOption,
    /// `lockingClause`（`FOR UPDATE [OF …] [NOWAIT|SKIP LOCKED]` 等；
    /// 元素为 `Node::LockingClause`，无则空。第十九片起建模，
    /// `insert_select_options` 按上游语义挂载）。
    pub locking_clause: Vec<Node>,
    /// `op`（`SetOperation`；叶子 SELECT 为 `None`，集合运算节点为
    /// `Union`/`Intersect`/`Except`）。
    pub op: SetOperation,
    /// `all`（集合运算是否带 `ALL`；`DISTINCT` 与默认都记为 `false`）。
    pub all: bool,
    /// `larg`（集合运算左操作数；对应上游 `SelectStmt *larg`，叶子为 `None`）。
    pub larg: Option<Box<SelectStmt>>,
    /// `rarg`（集合运算右操作数；对应上游 `SelectStmt *rarg`，叶子为 `None`）。
    pub rarg: Option<Box<SelectStmt>>,
    /// `withClause`（`WITH …`；无则 `Node::Empty`，对应上游 `WithClause *`）。
    /// 由 `select_no_parens` 的 `insertSelectOptions` 等价路径挂上，对叶子
    /// SELECT、`VALUES` 与集合运算节点同样有效。
    pub with_clause: Box<Node>,
}

impl SelectStmt {
    /// 上游 `insertSelectOptions()` 的本子集镜像：把 `ORDER BY` / `LIMIT` /
    /// `OFFSET` / 锁定子句插入已构造的 `SelectStmt`。
    ///
    /// 上游的检查逐条保留（多 ORDER BY / 多 OFFSET / 多 LIMIT / 多 limit option、
    /// `WITH TIES` 必须带 `ORDER BY`、多 `FOR UPDATE`、多 `WITH`），检查顺序与
    /// 上游一致（ORDER BY → OFFSET/LIMIT/limitOption → lockClause → withClause）。
    /// 返回的错误消息与上游 `errmsg` 文案一致。
    pub fn insert_select_options(
        &mut self,
        sort_clause: Vec<Node>,
        locking_clause: Vec<Node>,
        limit: Option<SelectLimit>,
        with_clause: Option<Box<Node>>,
    ) -> Result<(), &'static str> {
        if !sort_clause.is_empty() {
            if !self.sort_clause.is_empty() {
                return Err("multiple ORDER BY clauses not allowed");
            }
            self.sort_clause = sort_clause;
        }
        if let Some(limit) = limit {
            if !limit.limit_offset.is_empty() {
                if !self.limit_offset.is_empty() {
                    return Err("multiple OFFSET clauses not allowed");
                }
                self.limit_offset = limit.limit_offset;
            }
            if !limit.limit_count.is_empty() {
                if !self.limit_count.is_empty() {
                    return Err("multiple LIMIT clauses not allowed");
                }
                self.limit_count = limit.limit_count;
            }
            if limit.limit_option != LimitOption::Default {
                if self.limit_option != LimitOption::Default {
                    return Err("multiple limit options not allowed");
                }
                if self.sort_clause.is_empty() && limit.limit_option == LimitOption::WithTies {
                    return Err("WITH TIES cannot be specified without ORDER BY clause");
                }
                self.limit_option = limit.limit_option;
            }
        }
        if !locking_clause.is_empty() {
            if !self.locking_clause.is_empty() {
                return Err("multiple FOR UPDATE clauses not allowed");
            }
            self.locking_clause = locking_clause;
        }
        if let Some(with_clause) = with_clause {
            if !with_clause.is_empty() {
                if !self.with_clause.is_empty() {
                    return Err("multiple WITH clauses not allowed");
                }
                self.with_clause = with_clause;
            }
        }
        Ok(())
    }
}

/// PG `OverridingKind`（`INSERT … OVERRIDING {USER|SYSTEM} VALUE`）。
///
/// 判别值顺序与上游一致（0/1/2）；`override_kind` 规则产出数值码，由
/// [`OverridingKind::from_code`] 转回枚举。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverridingKind {
    /// `OVERRIDING_NOT_SET`。
    #[default]
    None,
    /// `OVERRIDING_USER_VALUE`。
    User,
    /// `OVERRIDING_SYSTEM_VALUE`。
    System,
}

impl OverridingKind {
    /// 上游枚举数值 → 判别值。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => OverridingKind::User,
            2 => OverridingKind::System,
            _ => OverridingKind::None,
        }
    }
}

/// PG `InsertStmt`（`parsenodes.h`）。
///
/// 字段名与上游一致（Rust 风格命名）。`onConflictClause` 用
/// `Node::OnConflictClause` 建模（无则 `Node::Empty`）；`withClause` 自第九片
/// 起建模（`Node::WithClause`，空形态 `Node::Empty`）。`selectStmt` 为
/// `INSERT … VALUES` 或 `INSERT … SELECT` 的源查询（`Node::SelectStmt`）；
/// `INSERT … DEFAULT VALUES` 的 `selectStmt = NULL` 用 `Node::Empty` 表示。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InsertStmt {
    /// `relation`（目标表，含可选 `AS alias`）。
    pub relation: RangeVar,
    /// `cols`（`INSERT INTO t (a, b)` 的目标列，元素为 `ResTarget`，`val` 为空）。
    pub cols: Vec<Node>,
    /// `selectStmt`（源查询：`VALUES` / `SELECT`；`DEFAULT VALUES` 为 `Node::Empty`）。
    pub select_stmt: Box<Node>,
    /// `onConflictClause`（`Node::OnConflictClause`；无则 `Node::Empty`）。
    pub on_conflict_clause: Box<Node>,
    /// `returningList`（`RETURNING` 的 `ResTarget` 列表；无则空）。
    pub returning_list: Vec<Node>,
    /// `withClause`（`WITH …`；无则 `Node::Empty`）。
    pub with_clause: Box<Node>,
    /// `override`（`OVERRIDING {USER|SYSTEM} VALUE`；无则 `None`）。
    pub override_kind: OverridingKind,
}

/// PG `UpdateStmt`（`parsenodes.h`）。
///
/// `targetList` 的元素是 `ResTarget { name, val }`（`SET col = expr`）；行赋值
/// `SET (a, b) = expr` 的 `val` 为 `Node::MultiAssignRef`（每列一项）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateStmt {
    /// `relation`（目标表，含可选别名）。
    pub relation: RangeVar,
    /// `targetList`（`SET` 赋值列表，元素为 `ResTarget`）。
    pub target_list: Vec<Node>,
    /// `whereClause`（`Node::Empty` = 无 WHERE）。
    pub where_clause: Box<Node>,
    /// `fromClause`（`UPDATE … FROM` 的 `from_list`；无则空）。
    pub from_clause: Vec<Node>,
    /// `returningList`（`RETURNING` 的 `ResTarget` 列表；无则空）。
    pub returning_list: Vec<Node>,
    /// `withClause`（`WITH …`；无则 `Node::Empty`）。
    pub with_clause: Box<Node>,
}

/// PG `DeleteStmt`（`parsenodes.h`）。
///
/// `usingClause` 对应 `DELETE … USING from_list`（无则空）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteStmt {
    /// `relation`（目标表，含可选别名）。
    pub relation: RangeVar,
    /// `usingClause`（`DELETE … USING` 的 `from_list`；无则空）。
    pub using_clause: Vec<Node>,
    /// `whereClause`（`Node::Empty` = 无 WHERE）。
    pub where_clause: Box<Node>,
    /// `returningList`（`RETURNING` 的 `ResTarget` 列表；无则空）。
    pub returning_list: Vec<Node>,
    /// `withClause`（`WITH …`；无则 `Node::Empty`）。
    pub with_clause: Box<Node>,
}

/// PG `ResTarget`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResTarget {
    /// 别名（`AS ColLabel` / `BareColLabel`；无别名为 `None`）。
    pub name: Option<String>,
    /// `indirection`（`NIL`）。
    pub indirection: Vec<Node>,
    /// 表达式（对应上游 `Node *`，NULL 用 `Node::Empty`）。
    pub val: Box<Node>,
    /// 表达式起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `MultiAssignRef`（`UPDATE … SET (a, b) = <source>` 的列映射）。
///
/// 上游 `set_clause: '(' set_target_list ')' '=' a_expr` 为每个目标列生成
/// 一个 `MultiAssignRef`，`source` 指向同一 RHS 表达式，`colno` 从 1 递增，
/// `ncolumns` 为列数。canonical unparse 依赖这三个字段把同一 `source` 的
/// 连续目标列重新折叠为 `(a, b) = <source>`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MultiAssignRef {
    /// `source`（RHS 行表达式；每个映射项各持一份克隆，对应上游共享指针）。
    pub source: Box<Node>,
    /// `colno`（1-based 列序号）。
    pub colno: i32,
    /// `ncolumns`（本次行赋值的列总数）。
    pub ncolumns: i32,
}

/// PG `OnConflictAction`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnConflictAction {
    /// `ONCONFLICT_NOTHING`（`DO NOTHING`）。
    #[default]
    Nothing,
    /// `ONCONFLICT_UPDATE`（`DO UPDATE SET …`）。
    Update,
}

/// PG `InferClause`（`ON CONFLICT` 的冲突目标）。
///
/// 两种书写形态：`( index_params ) [WHERE …]`（`index_elems` 非空、
/// `conname = None`）与 `ON CONSTRAINT name`（`index_elems` 空、
/// `conname = Some`）。空目标（直接 `DO …`）在上层用 `Option::None` 表示。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InferClause {
    /// `indexElems`（`Node::IndexElem` 列表）。
    pub index_elems: Vec<Node>,
    /// `whereClause`（`ON CONFLICT (…) WHERE …` 的推断谓词；无则 `Node::Empty`）。
    pub where_clause: Box<Node>,
    /// `conname`（`ON CONSTRAINT name`；无则 `None`）。
    pub conname: Option<String>,
    /// `location`（`(` 或 `ON` 的字节偏移）。
    pub location: i32,
}

/// PG `OnConflictClause`（`INSERT … ON CONFLICT …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnConflictClause {
    /// `action`。
    pub action: OnConflictAction,
    /// `infer`（冲突目标；无目标为 `None`，对应上游 `NULL`）。
    pub infer: Option<InferClause>,
    /// `targetList`（`DO UPDATE SET` 的 `ResTarget` 列表；`DO NOTHING` 为空）。
    pub target_list: Vec<Node>,
    /// `whereClause`（`DO UPDATE … WHERE …`；无则 `Node::Empty`）。
    pub where_clause: Box<Node>,
    /// `location`（`ON` 关键字字节偏移）。
    pub location: i32,
}

/// PG `A_Const`。上游（PG 16）是
/// `union ValUnion { Integer ival; Float fval; Boolean boolval; String sval;
/// BitString bsval; }` + `bool isnull` + `location`；Rust 镜像把 union 展平成
/// 各字段（`Option` 表示“未设置”），并记录不变量：**至多一个值字段为 `Some`**，
/// 全为 `None` 且 `!isnull` 时按整数 `ival` 解释。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AConst {
    /// `val.ival.ival`（整数常量的值；其余形态下为 0，不参与判定）。
    pub ival: i64,
    /// `val.fval.fval`：FCONST 原文（保留输入拼写，如 `1.5` / `1e3`）。
    pub fval: Option<String>,
    /// `val.sval.sval`：SCONST 已解转义后的内容。
    pub sval: Option<String>,
    /// `val.boolval.boolval`：TRUE / FALSE。
    pub bool: Option<bool>,
    /// `val.bsval.bsval`：位/十六进制串原文，保留前缀（`b0101` / `x1f`）。
    pub bsval: Option<String>,
    /// SQL NULL 常量（`makeNullAConst`）。
    pub isnull: bool,
    /// 字面量起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `SetToDefault`（`parsenodes.h`：`Node *` 表达式形态的 `DEFAULT`）。
///
/// 上游 `a_expr: DEFAULT` 产生 `SetToDefault{location}`；语法层接受任意
/// `a_expr` 语境（是否合法由 parse analysis 判定）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetToDefault {
    /// `DEFAULT` 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `ParamRef`（`primnodes.h`：`$n` 参数引用）。
///
/// 上游 `c_expr: PARAM opt_indirection` 产生 `ParamRef{number, location}`；
/// 带 indirection 时由 `A_Indirection` 包装（`$1[1]` / `$1.x`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParamRef {
    /// 参数序号（`$1` → 1）。
    pub number: i32,
    /// `$` 起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `ColumnRef`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnRef {
    /// `fields`：`Node::String`（字段名）或 `Node::AStar`（`*`）。
    pub fields: Vec<Node>,
    /// 列引用起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `Alias`（`FROM t AS x` 的表别名）。
///
/// 上游 `colnames` 是 `List *`（列别名表，元素为 String）；第十九片起
/// `alias_clause` 的列别名表形态（`AS x(a, b)` / `x(a, b)`）与函数表的
/// `func_alias_clause` 已直译，`colnames` 元素为 `Node::String`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alias {
    /// `aliasname`。
    pub aliasname: String,
    /// `colnames`（`AS x(a, b)` 的列别名表；无则空）。
    pub colnames: Vec<Node>,
}

/// PG `RangeVar`（FROM 中的基表引用）。
///
/// `inh` 对应上游 `inh`：`relation_expr: qualified_name` 置 `true`（隐式继承），
/// `extended_relation_expr` 的 `ONLY …` 置 `false`；`relpersistence` 取上游
/// `RELPERSISTENCE_PERMANENT`（`'p'`）。
#[derive(Clone, Debug, PartialEq)]
pub struct RangeVar {
    /// `catalogname`（`db.schema.tbl` 的第一段；无则 `None`）。
    pub catalogname: Option<String>,
    /// `schemaname`（`schema.tbl`；无则 `None`）。
    pub schemaname: Option<String>,
    /// `relname`。
    pub relname: String,
    /// `inh`（继承查询；只有 `ONLY` 为 `false`）。
    pub inh: bool,
    /// `relpersistence`：`'p'` = RELPERSISTENCE_PERMANENT。
    pub relpersistence: char,
    /// `alias`（`Alias *`；无别名为 `None`）。
    pub alias: Option<Alias>,
    /// 关系名起始字节偏移（`@1`）。
    pub location: i32,
}

impl Default for RangeVar {
    fn default() -> Self {
        Self {
            catalogname: None,
            schemaname: None,
            relname: String::new(),
            inh: false,
            relpersistence: 'p',
            alias: None,
            location: 0,
        }
    }
}

/// PG `JoinType`（`parsenodes.h`）。
///
/// 上游 `CROSS JOIN` 与无修饰 `JOIN` 都归约为 `JOIN_INNER`；本镜像额外保留
/// [`JoinType::Cross`] 以记录 `CROSS JOIN` 的书写形态（unparse 需要区分，
/// 且 `CROSS JOIN` 不带 `ON`）。语义上 `Cross` 与 `Inner` 等价，账本
/// §4.4 已登记这一处相对上游 AST 的**受控偏差**。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinType {
    /// `JOIN_INNER`（`[INNER] JOIN … ON`）。
    #[default]
    Inner,
    /// `JOIN_LEFT`。
    Left,
    /// `JOIN_RIGHT`。
    Right,
    /// `JOIN_FULL`。
    Full,
    /// `CROSS JOIN`（上游归 `JOIN_INNER`；见类型注释）。
    Cross,
}

/// `join_qual` 的产物：`ON` 谓词（`a_expr`）或 `USING (cols) [AS alias]`。
///
/// 上游把 USING 编码成二元 `List`（列名子列表 + `Alias*/NULL`），用 `IsA(List)`
/// 与 ON 表达式区分；Rust 镜像用本枚举显式区分两种形态，语义等价。
#[derive(Clone, Debug, PartialEq)]
pub enum JoinQual {
    /// `ON a_expr`。
    On(Node),
    /// `USING (col, …) [AS alias]`。
    Using {
        /// `USING` 列名（`Node::String` 列表）。
        columns: Vec<Node>,
        /// `AS alias`（上游 `join_using_alias`；无则 `None`）。
        alias: Option<Alias>,
    },
}

impl Default for JoinQual {
    fn default() -> Self {
        JoinQual::On(Node::Empty)
    }
}

/// PG `JoinExpr`（`parsenodes.h`）。
///
/// 上游字段：`jointype` / `isNatural` / `larg` / `rarg` / `usingClause` /
/// `join_using_alias` / `quals` / `alias` / `rtindex`。Rust 镜像按 Rust 风格
/// 命名（`is_natural` / `using_clause` 等），子节点用 `Box<Node>`（对应
/// `Node *`），`NULL` 用 `Node::Empty`，`NIL` 用空 `Vec`。
///
/// **位置**：上游 `JoinExpr` 本身没有 `location` 字段（`makeNode` 只清零），
/// 因此本镜像也不加；连接表达式的区间由子节点携带——
/// `larg`/`rarg` 各自记录起点（`RangeVar.location` 或内层 `A_Expr.location`），
/// `quals` 记录 `ON` 谓词的运算符偏移。`joined_table` 的语法错误按 token
/// 锚定（`@n`），不依赖该结构。
///
/// `NATURAL` 连接置 `is_natural = true`，`using_clause`/`quals` 均为空
/// （列匹配由分析阶段完成）；`USING (…)` 连接填 `using_clause`（列名）与
/// 可选的 `join_using_alias`，`quals` 为空。`rtindex` 由后续分析阶段填充，
/// 解析期恒为 0。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JoinExpr {
    /// `jointype`。
    pub jointype: JoinType,
    /// `isNatural`（`NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN`）。
    pub is_natural: bool,
    /// `larg`（左子树，对应上游 `Node *`）。
    pub larg: Box<Node>,
    /// `rarg`（右子树）。
    pub rarg: Box<Node>,
    /// `usingClause`（`USING (…)` 的列名列表；`NATURAL`/`ON` 形态为空）。
    pub using_clause: Vec<Node>,
    /// `join_using_alias`（`JOIN … USING (…) AS x`；无则 `None`）。
    pub join_using_alias: Option<Alias>,
    /// `quals`（`ON` 谓词；无 ON 为 `Node::Empty`，对应上游 `NULL`）。
    pub quals: Box<Node>,
    /// `alias`（`(a JOIN b ON …) AS x` 的连接别名；无则 `None`）。
    pub alias: Option<Alias>,
    /// `rtindex`（解析期恒为 0，由分析阶段回填）。
    pub rtindex: i32,
}

/// PG `A_Expr_Kind`（判别值与上游枚举顺序一致；本片构造
/// `Op` / `In` / `Like` / `ILike` / `Between` 族，以及第十六片的
/// `Distinct` / `NotDistinct` / `Nullif` / `Similar`，其余变体保留以对齐形状）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AExprKind {
    /// `AEXPR_OP`（`+`/`-`/`=`/`<` 等普通运算符，含一元）。
    #[default]
    Op,
    /// `AEXPR_OP_ANY`（`<expr> <op> ANY (expr)` 数组形态；第十七片，
    /// `name` 为运算符名列表）。
    OpAny,
    /// `AEXPR_OP_ALL`（`<expr> <op> ALL (expr)` 数组形态；第十七片）。
    OpAll,
    /// `AEXPR_DISTINCT`（`IS DISTINCT FROM`；`name` = `"="`，第十六片）。
    Distinct,
    /// `AEXPR_NOT_DISTINCT`（`IS NOT DISTINCT FROM`；`name` = `"="`，第十六片）。
    NotDistinct,
    /// `AEXPR_NULLIF`（`NULLIF(a, b)`；`name` = `"="`，第十六片）。
    Nullif,
    /// `AEXPR_IN`（`[NOT] IN`；`name` 为 `"="` 或 `"<>"`）。
    In,
    /// `AEXPR_LIKE`（`[NOT] LIKE`；`name` 为 `"~~"` / `"!~~"`）。
    Like,
    /// `AEXPR_ILIKE`（`[NOT] ILIKE`；`name` 为 `"~~*"` / `"!~~*"`）。
    ILike,
    /// `AEXPR_SIMILAR`（`[NOT] SIMILAR TO`；`name` = `"~"` / `"!~"`，
    /// `rexpr` 包 `pg_catalog.similar_to_escape`，第十六片）。
    Similar,
    /// `AEXPR_BETWEEN`（`name = "BETWEEN"`）。
    Between,
    /// `AEXPR_NOT_BETWEEN`（`name = "NOT BETWEEN"`）。
    NotBetween,
    /// `AEXPR_BETWEEN_SYM`（`name = "BETWEEN SYMMETRIC"`）。
    BetweenSym,
    /// `AEXPR_NOT_BETWEEN_SYM`（`name = "NOT BETWEEN SYMMETRIC"`）。
    NotBetweenSym,
}

/// PG `A_Expr`（表达式树；本片由 `makeSimpleA_Expr` 等价构造）。
///
/// 字段名与上游一致：`kind`、`name`（运算符名 `List *`，这里为
/// `Node::String` 列表）、`lexpr`、`rexpr`、`location`（运算符起点）。
/// `IN` / `BETWEEN` 的 `rexpr` 是 `Node::List`（上游 `List *`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AExpr {
    /// 表达式种类。
    pub kind: AExprKind,
    /// 运算符名（`list_make1(makeString(op))`）。
    pub name: Vec<Node>,
    /// 左操作数（对应 `Node *`，NULL 用 `Node::Empty`；一元运算符为 NULL）。
    pub lexpr: Box<Node>,
    /// 右操作数。
    pub rexpr: Box<Node>,
    /// 运算符起始字节偏移（`@2`）。
    pub location: i32,
}

/// `makeSimpleA_Expr` 的镜像：构造 `A_Expr { kind, name: [name], lexpr,
/// rexpr, location }`。
pub fn make_simple_a_expr(
    kind: AExprKind,
    name: &str,
    lexpr: Node,
    rexpr: Node,
    location: i32,
) -> Node {
    Node::AExpr(AExpr {
        kind,
        name: vec![Node::String(name.to_string())],
        lexpr: Box::new(lexpr),
        rexpr: Box::new(rexpr),
        location,
    })
}

/// `makeA_Expr` 的镜像：运算符名取整个列表（`makeA_Expr(AEXPR_OP_ANY, $2,
/// …)` 等，`subquery_Op` 产物可能是多段 `schema.op`）。
pub fn make_a_expr(kind: AExprKind, name: Vec<Node>, lexpr: Node, rexpr: Node, location: i32) -> Node {
    Node::AExpr(AExpr {
        kind,
        name,
        lexpr: Box::new(lexpr),
        rexpr: Box::new(rexpr),
        location,
    })
}

/// PG `BoolExprType`（判别值顺序与上游 `AND_EXPR`/`OR_EXPR`/`NOT_EXPR` 一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoolExprOp {
    /// `AND_EXPR`。
    #[default]
    And,
    /// `OR_EXPR`。
    Or,
    /// `NOT_EXPR`。
    Not,
}

/// PG `BoolExpr`。`AND`/`OR` 按上游 `makeAndExpr`/`makeOrExpr` 扁平化为
/// n 元 `args`（`a AND b AND c` → 一个节点三个参数），`location` 是**第一个**
/// AND/OR 的位置（后续追加不更新）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoolExpr {
    /// `boolop`。
    pub boolop: BoolExprOp,
    /// `args`。
    pub args: Vec<Node>,
    /// 运算符起始字节偏移（`@2`）。
    pub location: i32,
}

/// `makeAndExpr` 的镜像：左操作数已是 `AND` 的 `BoolExpr` 时原地追加，
/// 否则新建二元节点（`location` 取本次 AND 的位置）。
pub fn make_and_expr(lexpr: Node, rexpr: Node, location: i32) -> Node {
    match lexpr {
        Node::BoolExpr(mut b) if b.boolop == BoolExprOp::And => {
            b.args.push(rexpr);
            Node::BoolExpr(b)
        }
        other => Node::BoolExpr(BoolExpr {
            boolop: BoolExprOp::And,
            args: vec![other, rexpr],
            location,
        }),
    }
}

/// `makeOrExpr` 的镜像（语义同 [`make_and_expr`]）。
pub fn make_or_expr(lexpr: Node, rexpr: Node, location: i32) -> Node {
    match lexpr {
        Node::BoolExpr(mut b) if b.boolop == BoolExprOp::Or => {
            b.args.push(rexpr);
            Node::BoolExpr(b)
        }
        other => Node::BoolExpr(BoolExpr {
            boolop: BoolExprOp::Or,
            args: vec![other, rexpr],
            location,
        }),
    }
}

/// `makeNotExpr` 的镜像。
pub fn make_not_expr(expr: Node, location: i32) -> Node {
    Node::BoolExpr(BoolExpr {
        boolop: BoolExprOp::Not,
        args: vec![expr],
        location,
    })
}

/// PG `doNegateFloat` 的镜像：去掉前导 `+`；有 `-` 则去掉，否则加 `-`。
fn negate_numeric_string(s: &str) -> String {
    let s = s.strip_prefix('+').unwrap_or(s);
    match s.strip_prefix('-') {
        Some(rest) => rest.to_string(),
        None => format!("-{s}"),
    }
}

/// `doNegate` 的镜像：整数/浮点常量折叠为负值（`location` 改为 `-` 的位置，
/// 与上游“report the constant's location as that of the '-' sign”一致）；
/// 其余（字符串/位串/布尔/NULL 常量、非 const 表达式）构造一元 `A_Expr`。
pub fn do_negate(n: Node, location: i32) -> Node {
    match n {
        Node::AConst(mut c) => {
            c.location = location;
            if c.isnull {
                return Node::AConst(c);
            }
            if let Some(f) = c.fval.clone() {
                c.fval = Some(negate_numeric_string(&f));
                return Node::AConst(c);
            }
            if c.sval.is_none() && c.bool.is_none() && c.bsval.is_none() {
                c.ival = c.ival.wrapping_neg();
                return Node::AConst(c);
            }
            make_simple_a_expr(AExprKind::Op, "-", Node::Empty, Node::AConst(c), location)
        }
        other => make_simple_a_expr(AExprKind::Op, "-", Node::Empty, other, location),
    }
}

/// PG `NullTestType`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NullTestType {
    /// `IS_NULL`。
    #[default]
    IsNull,
    /// `IS_NOT_NULL`。
    IsNotNull,
}

/// PG `NullTest`。`argisrow` 在原始解析树中恒为 `false`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NullTest {
    /// `arg`（对应上游 `Expr *`）。
    pub arg: Box<Node>,
    /// `nulltesttype`。
    pub nulltesttype: NullTestType,
    /// `argisrow`。
    pub argisrow: bool,
    /// `IS`/`ISNULL`/`NOTNULL` 的字节偏移（`@2`）。
    pub location: i32,
}

/// PG `BoolTestType`（判别值顺序与上游 `IS_TRUE` … `IS_NOT_UNKNOWN` 一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoolTestType {
    /// `IS_TRUE`。
    #[default]
    IsTrue,
    /// `IS_NOT_TRUE`。
    IsNotTrue,
    /// `IS_FALSE`。
    IsFalse,
    /// `IS_NOT_FALSE`。
    IsNotFalse,
    /// `IS_UNKNOWN`。
    IsUnknown,
    /// `IS_NOT_UNKNOWN`。
    IsNotUnknown,
}

/// PG `BooleanTest`（`a IS [NOT] TRUE/FALSE/UNKNOWN`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BooleanTest {
    /// `arg`（对应上游 `Expr *`）。
    pub arg: Box<Node>,
    /// `booltesttype`。
    pub booltesttype: BoolTestType,
    /// `IS` 的字节偏移（`@2`）。
    pub location: i32,
}

/// PG `TypeCast`（`CAST(x AS t)` / `x::t` / `TYPE 'literal'`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypeCast {
    /// `arg`（对应上游 `Node *`）。
    pub arg: Box<Node>,
    /// `typeName`。
    pub type_name: TypeName,
    /// `CAST` 关键字 / `::` / 字面量字符串的字节偏移。
    pub location: i32,
}

/// `makeTypeCast` 的镜像。
pub fn make_type_cast(arg: Node, type_name: TypeName, location: i32) -> Node {
    Node::TypeCast(Box::new(TypeCast {
        arg: Box::new(arg),
        type_name,
        location,
    }))
}

/// `makeStringConstCast` 的镜像：`TypeCast { arg: A_Const(sval), typeName }`，
/// 且常量与转换节点共用同一位置（上游行为，见 `AexprConst` 的类型化字面量）。
pub fn make_string_const_cast(sval: String, location: i32, type_name: TypeName) -> Node {
    let c = AConst {
        sval: Some(sval),
        location,
        ..Default::default()
    };
    make_type_cast(Node::AConst(c), type_name, location)
}

/// `makeTypeNameFromNameList` 的镜像：`names` 原样搬入，`typemod = -1`。
pub fn type_name_from_names(names: Vec<Node>, location: i32) -> TypeName {
    TypeName {
        names,
        typemod: -1,
        location,
        ..TypeName::default()
    }
}

/// PG `CollateClause`（`arg COLLATE collname`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollateClause {
    /// `arg`（对应上游 `Node *`）。
    pub arg: Box<Node>,
    /// `collname`（`List *`，元素为 `Node::String`）。
    pub collname: Vec<Node>,
    /// `COLLATE` 的字节偏移（`@2`）。
    pub location: i32,
}

/// PG `CaseExpr`（`CASE [arg] WHEN … THEN … [ELSE …] END`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseExpr {
    /// `casetype`（解析期恒 `InvalidOid` = 0）。
    pub casetype: u32,
    /// `casecollid`（解析期恒 `InvalidOid` = 0）。
    pub casecollid: u32,
    /// `arg`（简单 `CASE x WHEN …` 的参数；搜索形态为 `Node::Empty`）。
    pub arg: Box<Node>,
    /// `args`（`CaseWhen` 列表）。
    pub args: Vec<Node>,
    /// `defresult`（`ELSE` 结果；缺省为 `Node::Empty`）。
    pub defresult: Box<Node>,
    /// `CASE` 的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CaseWhen`（`WHEN expr THEN result`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseWhen {
    /// `expr`（条件表达式）。
    pub expr: Box<Node>,
    /// `result`（命中时的结果）。
    pub result: Box<Node>,
    /// `WHEN` 的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CoalesceExpr`（`COALESCE(a, b, …)`，`func_expr_common_subexpr`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoalesceExpr {
    /// `args`（`expr_list`）。
    pub args: Vec<Node>,
    /// `COALESCE` 的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `MinMaxOp`（判别值顺序与上游 `IS_GREATEST`/`IS_LEAST` 一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinMaxOp {
    /// `IS_GREATEST`（`GREATEST(…)`）。
    #[default]
    Greatest,
    /// `IS_LEAST`（`LEAST(…)`）。
    Least,
}

/// PG `MinMaxExpr`（`GREATEST(a, b, …)` / `LEAST(a, b, …)`，
/// `func_expr_common_subexpr`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MinMaxExpr {
    /// `args`（`expr_list`）。
    pub args: Vec<Node>,
    /// `op`（GREATEST / LEAST）。
    pub op: MinMaxOp,
    /// 关键字的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `SQLValueFunctionOp`（`primnodes.h`；判别值顺序与上游枚举一致，
/// 第十八片建模）。带 `_N` 的变体表示书写了显式 typmod（`CURRENT_TIME(3)`），
/// 与不带 typmod 的变体一一对应；`typmod` 字段只在 `_N` 形态非负。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SQLValueFunctionOp {
    /// `SVFOP_CURRENT_DATE`。
    #[default]
    CurrentDate,
    /// `SVFOP_CURRENT_TIME`。
    CurrentTime,
    /// `SVFOP_CURRENT_TIME_N`。
    CurrentTimeN,
    /// `SVFOP_CURRENT_TIMESTAMP`。
    CurrentTimestamp,
    /// `SVFOP_CURRENT_TIMESTAMP_N`。
    CurrentTimestampN,
    /// `SVFOP_LOCALTIME`。
    Localtime,
    /// `SVFOP_LOCALTIME_N`。
    LocaltimeN,
    /// `SVFOP_LOCALTIMESTAMP`。
    Localtimestamp,
    /// `SVFOP_LOCALTIMESTAMP_N`。
    LocaltimestampN,
    /// `SVFOP_CURRENT_ROLE`。
    CurrentRole,
    /// `SVFOP_CURRENT_USER`。
    CurrentUser,
    /// `SVFOP_USER`（裸 `USER`）。
    User,
    /// `SVFOP_SESSION_USER`。
    SessionUser,
    /// `SVFOP_CURRENT_CATALOG`。
    CurrentCatalog,
    /// `SVFOP_CURRENT_SCHEMA`。
    CurrentSchema,
}

/// PG `SQLValueFunction`（`primnodes.h`；第十八片建模）。
///
/// 覆盖 `func_expr_common_subexpr` 里 `makeSQLValueFunction(SVFOP_*,
/// typmod, @1)` 的 11 个无实参值函数族；`SYSTEM_USER` 上游不在此族
/// （产出 `FuncCall(pg_catalog.system_user, NIL, COERCE_SQL_SYNTAX, @1)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SQLValueFunction {
    /// `op`（哪个值函数）。
    pub op: SQLValueFunctionOp,
    /// `typmod`（`CURRENT_TIME(3)` 等显式精度；未写为 -1）。
    pub typmod: i32,
    /// 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `XmlExprOp`（`primnodes.h` PG 16；判别值顺序与上游枚举一致，
/// 第十八片建模）。本镜像覆盖钉定版本（PG 16，2023）语法动作产出的
/// 7 个 op；`XMLSERIALIZE` 在该版本产出独立的 [`XmlSerialize`] 节点，
/// 不占用 `IS_XMLSERIALIZE` 形态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XmlExprOp {
    /// `IS_XMLCONCAT`（`XMLCONCAT(args)`）。
    #[default]
    IsXmlConcat,
    /// `IS_XMLELEMENT`（`XMLELEMENT(name, attrs, args)`）。
    IsXmlElement,
    /// `IS_XMLFOREST`（`XMLFOREST(attrs)`）。
    IsXmlForest,
    /// `IS_XMLPARSE`（`XMLPARSE(doc, is_doc, preserve_ws)`）。
    IsXmlParse,
    /// `IS_XMLPI`（`XMLPI(name [, args])`）。
    IsXmlPi,
    /// `IS_XMLROOT`（`XMLROOT(xml, version, standalone)`）。
    IsXmlRoot,
    /// `IS_DOCUMENT`（`xmlval IS DOCUMENT`）。
    IsDocument,
}

/// PG `XmlOptionType`（`primnodes.h`；判别值顺序与上游一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XmlOptionType {
    /// `XMLOPTION_DOCUMENT`（`DOCUMENT`）。
    #[default]
    Document,
    /// `XMLOPTION_CONTENT`（`CONTENT`）。
    Content,
}

impl XmlOptionType {
    /// `document_or_content` 的 `<ival>` 载荷 → 判别值（其余值只可能来自
    /// 未译动作，归为 `Document`）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => XmlOptionType::Content,
            _ => XmlOptionType::Document,
        }
    }
}

/// PG `XmlExpr`（`primnodes.h` PG 16；第十八片建模）。
///
/// 上游 `makeXmlExpr(op, name, named_args, args, loc)` 后，`arg_names`
/// 由分析阶段拆出（解析期恒 `NIL`）、`xmloption` 由调用方补（`XMLPARSE`/
/// `XMLSERIALIZE`；其余形态保持枚举第 0 值 `Document`）。`named_args`
/// 的元素是 [`ResTarget`]（`xml_attribute_el` 的产物，`name = None` 表示
/// 裸表达式属性）。`XMLROOT` 的 `version`/`standalone` 是哨兵常量：
/// `VERSION NO VALUE` = `A_Const{isnull, location:-1}`；`STANDALONE …`
/// = `A_Const{ival: XML_STANDALONE_*, location:-1}`（见
/// [`XML_STANDALONE_YES`] 族）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct XmlExpr {
    /// `op`。
    pub op: XmlExprOp,
    /// `name`（`XMLELEMENT`/`XMLPI` 的 `NAME <label>`；其余形态 `None`）。
    pub name: Option<String>,
    /// `named_args`（`XMLATTRIBUTES` 列表，元素 `Node::ResTarget`）。
    pub named_args: Vec<Node>,
    /// `arg_names`（分析阶段拆出，解析期恒空）。
    pub arg_names: Vec<Node>,
    /// `args`（位置实参列表）。
    pub args: Vec<Node>,
    /// `xmloption`（`XMLPARSE` 的 `DOCUMENT`/`CONTENT`）。
    pub xmloption: XmlOptionType,
    /// 关键字起始字节偏移（`@1`/`@2`：`IS DOCUMENT` 取 `IS`）。
    pub location: i32,
}

/// PG `XmlSerialize`（`parsenodes.h` PG 16；第十八片建模）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct XmlSerialize {
    /// `xmloption`（`DOCUMENT`/`CONTENT`）。
    pub xmloption: XmlOptionType,
    /// `expr`。
    pub expr: Box<Node>,
    /// `typeName`。
    pub type_name: TypeName,
    /// `indent`（`INDENT` / `NO INDENT`，缺省 `false`）。
    pub indent: bool,
    /// `XMLSERIALIZE` 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// `utils/xml.h` 的 `XmlStandaloneType` 序号（PG 16；`XMLROOT` 的
/// `STANDALONE …` 哨兵常量经 `makeIntConst(…, -1)` 进 `XmlExpr.args[2]`，
/// `OMITTED`（缺省形态）在 canonical unparse 里省略渲染）。
pub const XML_STANDALONE_YES: i64 = 0;
/// `XML_STANDALONE_NO`。
pub const XML_STANDALONE_NO: i64 = 1;
/// `XML_STANDALONE_NO_VALUE`。
pub const XML_STANDALONE_NO_VALUE: i64 = 2;
/// `XML_STANDALONE_OMITTED`。
pub const XML_STANDALONE_OMITTED: i64 = 3;

/// PG `RowExpr`（`ROW(a, b)` / 隐式 `(a, b)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowExpr {
    /// `args`（行字段表达式列表）。
    pub args: Vec<Node>,
    /// `row_typeid`（解析期恒 `InvalidOid` = 0）。
    pub row_typeid: u32,
    /// `row_format`（显式 `ROW(…)` 为 `ExplicitCall`，隐式 `(…)` 为 `ImplicitCast`）。
    pub row_format: CoercionForm,
    /// `colnames`（解析期恒为空）。
    pub colnames: Vec<Node>,
    /// `ROW` / `(` 的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CoercionForm`（判别值顺序与上游一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoercionForm {
    /// `COERCE_EXPLICIT_CALL`。
    #[default]
    ExplicitCall,
    /// `COERCE_EXPLICIT_CAST`。
    ExplicitCast,
    /// `COERCE_IMPLICIT_CAST`。
    ImplicitCast,
    /// `COERCE_SQL_SYNTAX`。
    SqlSyntax,
}

/// PG `WindowDef`（`OVER` / `WINDOW` 的窗口定义）。
///
/// 字段与上游 `parsenodes.h` 一致；`name` 只出现在 `WINDOW w AS (…)` 的
/// 定义节点上（`OVER w` 的引用也写 `name`、`refname = None`，与上游
/// `over_clause: OVER ColId` 相同），`refname` 是 `OVER (w …)` 的继承名。
/// `frame_options` 是 `FRAMEOPTION_*` 位掩码（见模块常量），默认值
/// [`FRAMEOPTION_DEFAULTS`] 表示没有显式 frame 子句。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowDef {
    /// `name`。
    pub name: Option<String>,
    /// `refname`。
    pub refname: Option<String>,
    /// `partitionClause`。
    pub partition_clause: Vec<Node>,
    /// `orderClause`。
    pub order_clause: Vec<Node>,
    /// `frameOptions`。
    pub frame_options: i32,
    /// `startOffset`。
    pub start_offset: Box<Node>,
    /// `endOffset`。
    pub end_offset: Box<Node>,
    /// `location`。
    pub location: i32,
}

// `parsenodes.h` 的 FRAMEOPTION_* 位掩码（PG 16）。
/// `FRAMEOPTION_NONDEFAULT`。
pub const FRAMEOPTION_NONDEFAULT: i32 = 0x00001;
/// `FRAMEOPTION_RANGE`。
pub const FRAMEOPTION_RANGE: i32 = 0x00002;
/// `FRAMEOPTION_ROWS`。
pub const FRAMEOPTION_ROWS: i32 = 0x00004;
/// `FRAMEOPTION_GROUPS`。
pub const FRAMEOPTION_GROUPS: i32 = 0x00008;
/// `FRAMEOPTION_BETWEEN`。
pub const FRAMEOPTION_BETWEEN: i32 = 0x00010;
/// `FRAMEOPTION_START_UNBOUNDED_PRECEDING`。
pub const FRAMEOPTION_START_UNBOUNDED_PRECEDING: i32 = 0x00020;
/// `FRAMEOPTION_END_UNBOUNDED_PRECEDING`。
pub const FRAMEOPTION_END_UNBOUNDED_PRECEDING: i32 = 0x00040;
/// `FRAMEOPTION_START_UNBOUNDED_FOLLOWING`。
pub const FRAMEOPTION_START_UNBOUNDED_FOLLOWING: i32 = 0x00080;
/// `FRAMEOPTION_END_UNBOUNDED_FOLLOWING`。
pub const FRAMEOPTION_END_UNBOUNDED_FOLLOWING: i32 = 0x00100;
/// `FRAMEOPTION_START_CURRENT_ROW`。
pub const FRAMEOPTION_START_CURRENT_ROW: i32 = 0x00200;
/// `FRAMEOPTION_END_CURRENT_ROW`。
pub const FRAMEOPTION_END_CURRENT_ROW: i32 = 0x00400;
/// `FRAMEOPTION_START_OFFSET_PRECEDING`。
pub const FRAMEOPTION_START_OFFSET_PRECEDING: i32 = 0x00800;
/// `FRAMEOPTION_END_OFFSET_PRECEDING`。
pub const FRAMEOPTION_END_OFFSET_PRECEDING: i32 = 0x01000;
/// `FRAMEOPTION_START_OFFSET_FOLLOWING`。
pub const FRAMEOPTION_START_OFFSET_FOLLOWING: i32 = 0x02000;
/// `FRAMEOPTION_END_OFFSET_FOLLOWING`。
pub const FRAMEOPTION_END_OFFSET_FOLLOWING: i32 = 0x04000;
/// `FRAMEOPTION_EXCLUDE_CURRENT_ROW`。
pub const FRAMEOPTION_EXCLUDE_CURRENT_ROW: i32 = 0x08000;
/// `FRAMEOPTION_EXCLUDE_GROUP`。
pub const FRAMEOPTION_EXCLUDE_GROUP: i32 = 0x10000;
/// `FRAMEOPTION_EXCLUDE_TIES`。
pub const FRAMEOPTION_EXCLUDE_TIES: i32 = 0x20000;
/// `FRAMEOPTION_DEFAULTS`（`RANGE UNBOUNDED PRECEDING`，即无显式 frame）。
pub const FRAMEOPTION_DEFAULTS: i32 =
    FRAMEOPTION_RANGE | FRAMEOPTION_START_UNBOUNDED_PRECEDING | FRAMEOPTION_END_CURRENT_ROW;

/// PG `NamedArgExpr`（`parsenodes.h` REL_16_16 全字段镜像，第三十六片）。
///
/// 上游 `func_arg_expr: param_name COLON_EQUALS a_expr | param_name
/// EQUALS_GREATER a_expr` 两种书写同形：`argnumber = -1`（分析阶段回填），
/// `location = @1`（参数名起始字节偏移）。canonical unparse 取
/// `name => value`（与上游 ruleutils 一致）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedArgExpr {
    /// `arg`。
    pub arg: Box<Node>,
    /// `name`。
    pub name: String,
    /// `argnumber`（`-1`，直到分析阶段确定）。
    pub argnumber: i32,
    /// `location`（参数名起始字节偏移）。
    pub location: i32,
}

/// PG `FuncCall`（原始解析树的函数/聚合调用）。
///
/// 支持 `func_name '(' [args] ')'`、聚合 `ORDER BY`、`COUNT(*)`、
/// `DISTINCT`/`ALL`、`VARIADIC` 实参、`WITHIN GROUP (ORDER BY …)`、
/// `FILTER (WHERE …)` 与 `OVER …`（见 [`WindowDef`]）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FuncCall {
    /// `funcname`（限定名，元素为 `Node::String`）。
    pub funcname: Vec<Node>,
    /// `args`。
    pub args: Vec<Node>,
    /// `agg_order`（`f(x ORDER BY y)`）。
    pub agg_order: Vec<Node>,
    /// `agg_filter`（`FILTER (WHERE …)`；无则 `Node::Empty`）。
    pub agg_filter: Box<Node>,
    /// `over`（`OVER …`；无则 `None`）。
    pub over: Option<WindowDef>,
    /// `agg_within_group`（`WITHIN GROUP (ORDER BY …)`）。
    pub agg_within_group: bool,
    /// `agg_star`（`f(*)`）。
    pub agg_star: bool,
    /// `agg_distinct`（`f(DISTINCT …)`）。
    pub agg_distinct: bool,
    /// `func_variadic`（`VARIADIC` 实参标记；最后一个实参带 VARIADIC）。
    pub func_variadic: bool,
    /// `funcformat`。
    pub funcformat: CoercionForm,
    /// 函数名起始字节偏移（`@1`）。
    pub location: i32,
}

/// `makeFuncCall` 的镜像。
pub fn make_func_call(
    funcname: Vec<Node>,
    args: Vec<Node>,
    funcformat: CoercionForm,
    location: i32,
) -> FuncCall {
    FuncCall {
        funcname,
        args,
        agg_order: Vec::new(),
        agg_filter: Box::new(Node::Empty),
        over: None,
        agg_within_group: false,
        agg_star: false,
        agg_distinct: false,
        func_variadic: false,
        funcformat,
        location,
    }
}

/// 上游 `SystemFuncName(name)`：`[String("pg_catalog"), String(name)]`。
pub fn system_func_name(name: &str) -> Vec<Node> {
    vec![
        Node::String("pg_catalog".to_string()),
        Node::String(name.to_string()),
    ]
}

/// PG `SortByDir`（`parsenodes.h`）。判别值用上游枚举序号（`code`/`from_code`），
/// 供 `%type <ival> opt_asc_desc` 动作在 bison union 中传递。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortByDir {
    /// `SORTBY_DEFAULT`（未写 ASC/DESC）。
    #[default]
    Default,
    /// `SORTBY_ASC`。
    Asc,
    /// `SORTBY_DESC`。
    Desc,
    /// `SORTBY_USING`（本片显式拒绝：`ORDER BY expr USING op`）。
    Using,
}

impl SortByDir {
    /// 上游枚举序号（0..=3）。
    pub fn code(self) -> i64 {
        match self {
            SortByDir::Default => 0,
            SortByDir::Asc => 1,
            SortByDir::Desc => 2,
            SortByDir::Using => 3,
        }
    }

    /// 由 `opt_asc_desc` 的 `<ival>` 载荷还原。其余值只可能来自未译动作，
    /// 归为 `Default`（`opt_asc_desc` 已直译，正常路径只会给 0..=2）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => SortByDir::Asc,
            2 => SortByDir::Desc,
            3 => SortByDir::Using,
            _ => SortByDir::Default,
        }
    }
}

/// PG `SortByNulls`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortByNulls {
    /// `SORTBY_NULLS_DEFAULT`。
    #[default]
    Default,
    /// `SORTBY_NULLS_FIRST`。
    First,
    /// `SORTBY_NULLS_LAST`。
    Last,
}

impl SortByNulls {
    /// 上游枚举序号（0..=2）。
    pub fn code(self) -> i64 {
        match self {
            SortByNulls::Default => 0,
            SortByNulls::First => 1,
            SortByNulls::Last => 2,
        }
    }

    /// 由 `opt_nulls_order` 的 `<ival>` 载荷还原。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => SortByNulls::First,
            2 => SortByNulls::Last,
            _ => SortByNulls::Default,
        }
    }
}

/// PG `SortBy`（`ORDER BY` 列表项）。字段名与上游一致。
///
/// `location` 只有在 `SORTBY_USING`（`use_op` 非空）时才是运算符位置；本片
/// `a_expr opt_asc_desc opt_nulls_order` 这一形态上游恒写 `-1`（“no operator”）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SortBy {
    /// 排序表达式（对应上游 `Node *`）。
    pub node: Box<Node>,
    /// 排序方向（默认/ASC/DESC/USING）。
    pub sortby_dir: SortByDir,
    /// NULL 位置（默认/FIRST/LAST）。
    pub sortby_nulls: SortByNulls,
    /// `useOp`（`USING` 的运算符名；本片恒为空，USING 形态显式拒绝）。
    pub use_op: Vec<Node>,
    /// 运算符起始字节偏移（无运算符为 -1）。
    pub location: i32,
}

/// PG `LimitOption`（PG 16 含 `LIMIT_OPTION_DEFAULT`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LimitOption {
    /// `LIMIT_OPTION_DEFAULT`（没有 limit 子句）。
    #[default]
    Default,
    /// `LIMIT_OPTION_COUNT`（`LIMIT n` / `FETCH FIRST n ROWS ONLY`）。
    Count,
    /// `LIMIT_OPTION_WITH_TIES`（`FETCH FIRST n ROWS WITH TIES`）。
    WithTies,
}

/// PG grammar 私有结构 `SelectLimit`（`limit_clause` / `offset_clause` 的产物，
/// 由 `insertSelectOptions` 搬进 `SelectStmt`）。括号里的 `Node *` 用
/// `Node::Empty` 表示上游 `NULL`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectLimit {
    /// `limitOffset`。
    pub limit_offset: Box<Node>,
    /// `limitCount`。
    pub limit_count: Box<Node>,
    /// `limitOption`。
    pub limit_option: LimitOption,
}

/// PG `SetOperation`（`parsenodes.h`；判别值与上游枚举序号一致）。
///
/// `None` 表示叶子 `SelectStmt`（上游 `SETOP_NONE = 0`）；`Union` / `Intersect` /
/// `Except` 表示集合运算节点（`SELECT … UNION …` 等），此时
/// [`SelectStmt::larg`] / [`SelectStmt::rarg`] 指向左右子查询。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SetOperation {
    /// `SETOP_NONE`（普通叶子 SELECT）。
    #[default]
    None,
    /// `SETOP_UNION`。
    Union,
    /// `SETOP_INTERSECT`。
    Intersect,
    /// `SETOP_EXCEPT`。
    Except,
}

/// `makeSetOp()` 的镜像：把左右 `select_clause`（`Node`）搬进新 `SelectStmt`
/// 的 `larg` / `rarg`。
///
/// 上游把 `Node *` 直接强转 `SelectStmt *`；本实现要求两侧都必须是
/// `Node::SelectStmt`，否则返回错误（调用方转成 `yyerror`）。`VALUES` / `TABLE`
/// 等 `simple_select` 形态在各自动作里显式拒绝，因此解析路径上两侧恒为
/// `SelectStmt`。
pub fn make_set_op(
    op: SetOperation,
    all: bool,
    larg: Node,
    rarg: Node,
) -> Result<Node, &'static str> {
    fn into_select(node: Node) -> Result<Box<SelectStmt>, &'static str> {
        match node {
            Node::SelectStmt(sel) => Ok(sel),
            _ => Err("set operation operand is not a SELECT"),
        }
    }
    let left = into_select(larg)?;
    let right = into_select(rarg)?;
    let n = SelectStmt {
        op,
        all,
        larg: Some(left),
        rarg: Some(right),
        ..Default::default()
    };
    Ok(Node::SelectStmt(Box::new(n)))
}

/// PG `SetQuantifier`（`set_quantifier`：`ALL` / `DISTINCT` / 空）。
/// `GROUP BY` 只关心是否 `DISTINCT`；集合运算族只关心是否 `ALL`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SetQuantifier {
    /// `SET_QUANTIFIER_DEFAULT`。
    #[default]
    Default,
    /// `SET_QUANTIFIER_ALL`。
    All,
    /// `SET_QUANTIFIER_DISTINCT`。
    Distinct,
}

/// PG grammar 私有结构 `GroupClause`（`group_clause` 的产物）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupClause {
    /// `distinct`：`GROUP BY DISTINCT` 时为 `true`。
    pub distinct: bool,
    /// `list`：`group_by_item` 列表（本片只支持 `a_expr` 形态）。
    pub list: Vec<Node>,
}

/// PG `CTEMaterialize`（`parsenodes.h`；判别值与上游枚举序号一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CTEMaterialize {
    /// `CTEMaterializeDefault`（未写 `MATERIALIZED`）。
    #[default]
    Default,
    /// `CTEMaterializeAlways`（`AS MATERIALIZED (…)`）。
    Always,
    /// `CTEMaterializeNever`（`AS NOT MATERIALIZED (…)`）。
    Never,
}

impl CTEMaterialize {
    /// 判别值 → 上游枚举序号（`opt_materialized` 走 `%type <ival>`）。
    pub fn code(self) -> i64 {
        match self {
            CTEMaterialize::Default => 0,
            CTEMaterialize::Always => 1,
            CTEMaterialize::Never => 2,
        }
    }

    /// 上游枚举序号 → 判别值。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => CTEMaterialize::Always,
            2 => CTEMaterialize::Never,
            _ => CTEMaterialize::Default,
        }
    }
}

/// PG `WithClause`（`parsenodes.h`）。
///
/// `ctes` 的元素是 `Node::CommonTableExpr`；`location` 是 `WITH` 关键字的
/// 字节偏移（上游 `@1`）。`WITH RECURSIVE` 记 `recursive = true`；递归的
/// CTE 体（`initial-SELECT UNION [ALL] recursive-SELECT`）自第十七片起
/// 与普通 `SelectStmt` 集合运算同形，不再显式拒绝。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WithClause {
    /// `ctes`（`CommonTableExpr` 列表）。
    pub ctes: Vec<Node>,
    /// `recursive`（`WITH RECURSIVE`）。
    pub recursive: bool,
    /// `WITH` 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CTESearchClause`（`parsenodes.h`；第十七片建模）。
///
/// `SEARCH [DEPTH|BREADTH] FIRST BY col, … SET seqcol`。`search_col_list`
/// 是列名列表（`Node::String`）；`location` 是 `SEARCH` 关键字起点（上游
/// `@1`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CTESearchClause {
    /// `search_col_list`（搜索列名列表，元素 `Node::String`）。
    pub search_col_list: Vec<Node>,
    /// `search_breadth_first`（`BREADTH` = true / `DEPTH` = false）。
    pub search_breadth_first: bool,
    /// `search_seq_column`（`SET <seqcol>` 的排序序列列名）。
    pub search_seq_column: String,
    /// `SEARCH` 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CTECycleClause`（`parsenodes.h`；第十七片建模）。
///
/// 长形态 `CYCLE col, … SET mark TO value DEFAULT default USING path`；
/// 短形态 `CYCLE col, … SET mark USING path` 的 `cycle_mark_value` /
/// `cycle_mark_default` 由上游填 `makeBoolAConst(true/false, -1)` 哨兵
/// （`location = -1`），unparse 据此还原短形态。`location` 是 `CYCLE`
/// 关键字起点（上游 `@1`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CTECycleClause {
    /// `cycle_col_list`（环检测列名列表，元素 `Node::String`）。
    pub cycle_col_list: Vec<Node>,
    /// `cycle_mark_column`（`SET <mark>` 的标记列名）。
    pub cycle_mark_column: String,
    /// `cycle_mark_value`（`TO <value>`；短形态为 `A_Const{bool: true,
    /// location: -1}` 哨兵）。
    pub cycle_mark_value: Box<Node>,
    /// `cycle_mark_default`（`DEFAULT <default>`；短形态为
    /// `A_Const{bool: false, location: -1}` 哨兵）。
    pub cycle_mark_default: Box<Node>,
    /// `cycle_path_column`（`USING <path>` 的路径列名）。
    pub cycle_path_column: String,
    /// `CYCLE` 关键字起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `CommonTableExpr`（`parsenodes.h`）。
///
/// `aliascolnames` 是列名列表（元素为 `Node::String`，对应上游 `List *` 的
/// `String` 值）；`ctequery` 是 `PreparableStmt`（SELECT / INSERT / UPDATE /
/// DELETE）。`WITH RECURSIVE` 下的递归体只是集合运算形态的 `SelectStmt`
/// （`larg UNION [ALL] rarg`），不需要独立字段。`search_clause` /
/// `cycle_clause` 自第十七片起建模（`Node::CTESearchClause` /
/// `Node::CTECycleClause`，无则 `Node::Empty` 对应上游 `NULL`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommonTableExpr {
    /// `ctename`（CTE 名，不带限定）。
    pub ctename: String,
    /// `aliascolnames`（`name (a, b)` 的列名列表；无则空）。
    pub aliascolnames: Vec<Node>,
    /// `ctematerialized`。
    pub ctematerialized: CTEMaterialize,
    /// `ctequery`（CTE 体：`PreparableStmt`）。
    pub ctequery: Box<Node>,
    /// `search_clause`（`SEARCH …`；无则 `Node::Empty`）。
    pub search_clause: Box<Node>,
    /// `cycle_clause`（`CYCLE …`；无则 `Node::Empty`）。
    pub cycle_clause: Box<Node>,
    /// CTE 名起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `SubLinkType`（`primnodes.h`；判别值与上游枚举序号一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubLinkType {
    /// `EXISTS_SUBLINK`。
    #[default]
    Exists,
    /// `ALL_SUBLINK`（`<expr> <op> ALL (subquery)`，第十七片）。
    All,
    /// `ANY_SUBLINK`（`IN (subquery)`，`operName = NIL`；或
    /// `<expr> <op> ANY|SOME (subquery)`，`operName` 非空）。
    Any,
    /// `ROWCOMPARE_SUBLINK`（未支持）。
    RowCompare,
    /// `EXPR_SUBLINK`（标量子查询）。
    Expr,
    /// `MULTIEXPR_SUBLINK`（未支持）。
    MultiExpr,
    /// `ARRAY_SUBLINK`（`ARRAY (subquery)`，第十七片）。
    Array,
    /// `CTE_SUBLINK`（`WITH RECURSIVE` 的 `cterefcount` 产物，解析期不可达）。
    Cte,
}

impl SubLinkType {
    /// 判别值 → 上游枚举序号（`sub_type` 走 `%type <ival>`）。
    pub fn code(self) -> i64 {
        match self {
            SubLinkType::Exists => 1,
            SubLinkType::All => 2,
            SubLinkType::Any => 3,
            SubLinkType::RowCompare => 4,
            SubLinkType::Expr => 5,
            SubLinkType::MultiExpr => 6,
            SubLinkType::Array => 7,
            SubLinkType::Cte => 8,
        }
    }

    /// 上游枚举序号 → 判别值。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => SubLinkType::Exists,
            2 => SubLinkType::All,
            3 => SubLinkType::Any,
            4 => SubLinkType::RowCompare,
            5 => SubLinkType::Expr,
            6 => SubLinkType::MultiExpr,
            7 => SubLinkType::Array,
            _ => SubLinkType::Cte,
        }
    }
}

/// PG `SubLink`（`primnodes.h`）。
///
/// 覆盖本仓直译的六种形态：
/// - 标量子查询（`EXPR_SUBLINK`，`testexpr` 为 `Node::Empty`）；
/// - `EXISTS (select)`；
/// - `IN (select)`（`ANY_SUBLINK`，`testexpr` 为左侧表达式、`oper_name`
///   为空表示 `IN` 而不是 `= ANY`）；
/// - `<expr> <op> ANY|SOME (select)` / `<expr> <op> ALL (select)`
///   （第十七片：`oper_name` 携带 `A_Expr` 风格运算符名，`SOME` 归一为
///   `ANY`）；
/// - `NOT IN (select)` / `NOT (expr = ANY …)`：上游在 SubLink 之上包
///   `makeNotExpr(…, @2)`（`BoolExpr::Not`）；
/// - `ARRAY (select)`（`ARRAY_SUBLINK`，第十七片）。
///
/// `location` 语义：`EXPR`/`EXISTS`/`ARRAY` 取 `(` / `EXISTS` / `ARRAY`
/// 起点；`IN` / ANY/ALL 取运算符（或 `IN`）起点；`NOT IN (subquery)` 的
/// `SubLink.location` = `NOT` 起点（上游 `makeNotExpr(…, @2)` 用同一位置）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubLink {
    /// `subLinkType`。
    pub sub_link_type: SubLinkType,
    /// `subLinkId`（解析期恒为 0）。
    pub sub_link_id: i32,
    /// `testexpr`（`IN`/ANY/ALL 的左侧表达式；标量/EXISTS/ARRAY 为
    /// `Node::Empty`）。
    pub testexpr: Box<Node>,
    /// `operName`（`IN` 形态为 `NIL`——"show it's IN not = ANY"；
    /// ANY/ALL 形态为运算符名列表）。
    pub oper_name: Vec<Node>,
    /// `subselect`（子查询的 `SelectStmt`）。
    pub subselect: Box<Node>,
    /// 子查询表达式起始字节偏移。
    pub location: i32,
}

/// PG `CurrentOfExpr`（`parsenodes.h`；第十七片建模）。
///
/// `UPDATE`/`DELETE` 的 `WHERE CURRENT OF <cursor>`。上游 `cvarno` 由
/// 分析阶段回填（解析期恒 0）；`cursor_name` 为 `cursor_name` 规则的
/// 产物；`cursor_param` 仅在 PL/pgSQL 上下文出现（解析期恒 0）。
/// **上游没有 `location` 字段**（`makeNode` 只清零），本镜像同样不加；
/// 语法错误按 token（`@n`）锚定。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurrentOfExpr {
    /// `cvarno`（分析阶段回填，解析期恒 0）。
    pub cvarno: i32,
    /// `cursorName`（`WHERE CURRENT OF <name>` 的游标名）。
    pub cursor_name: Option<String>,
    /// `cursorParam`（解析期恒 0）。
    pub cursor_param: i32,
}

/// PG `RangeSubselect`（`parsenodes.h`）。
///
/// `subquery` 是 `select_with_parens` 的产物（`Node::SelectStmt`）；
/// `alias` 是可选表别名。**受控扩展**：上游 `RangeSubselect` 没有 `location`
/// 字段，本镜像记录 `(` 的起始字节偏移以便错误定位与测试（见
/// `docs/DEVIATIONS.md` D-36），不影响语义/重建。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeSubselect {
    /// `lateral`（第十九片起 `LATERAL (subquery)` 已直译，正常路径可 `true`）。
    pub lateral: bool,
    /// `subquery`（子查询）。
    pub subquery: Box<Node>,
    /// `alias`（用户书写的别名；无则 `None`）。
    pub alias: Option<Alias>,
    /// `(` 的起始字节偏移（受控扩展；上游无此字段）。
    pub location: i32,
}

/// PG `RangeFunction`（`FROM f()` / `LATERAL f()` / `ROWS FROM (…)`，
/// `parsenodes.h`）。
///
/// `functions` 元素是上游 `(funcexpr, coldeflist)` 二元 `List` 的镜像
/// `Node::List([funcexpr, Node::List(coldeflist)])`（coldeflist 为
/// `Node::ColumnDef` 列表；NIL = 空 `Node::List`）。`alias` /
/// `coldeflist`（整个函数表级的列定义表）由 `table_ref` 动作从
/// `func_alias_clause` 装配。上游无 `location` 字段，本镜像同样不加。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeFunction {
    /// `lateral`（`LATERAL f()` / `LATERAL ROWS FROM (…)`）。
    pub lateral: bool,
    /// `ordinality`（`WITH ORDINALITY`）。
    pub ordinality: bool,
    /// `is_rowsfrom`（`ROWS FROM (…)` 书写形态）。
    pub is_rowsfrom: bool,
    /// `functions`（`(funcexpr, coldeflist)` 对列表；非 `ROWS FROM` 恰好一个）。
    pub functions: Vec<Node>,
    /// `alias`（表别名；无则 `None`）。
    pub alias: Option<Alias>,
    /// `coldeflist`（整个函数表的列定义表；无则空）。
    pub coldeflist: Vec<Node>,
}

/// PG `LockClauseStrength`（`FOR [UPDATE|NO KEY UPDATE|SHARE|KEY SHARE]`；
/// 判别值与上游枚举序号一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LockClauseStrength {
    /// `LCS_NONE`（上游哨兵；语法不可达）。
    #[default]
    None,
    /// `LCS_FORKEYSHARE`（`FOR KEY SHARE`）。
    ForKeyShare,
    /// `LCS_FORSHARE`（`FOR SHARE`）。
    ForShare,
    /// `LCS_FORNOKEYUPDATE`（`FOR NO KEY UPDATE`）。
    ForNoKeyUpdate,
    /// `LCS_FORUPDATE`（`FOR UPDATE`）。
    ForUpdate,
}

impl LockClauseStrength {
    /// 上游枚举数值（`for_locking_strength` 的 `<ival>` 载荷）。
    pub fn code(self) -> i64 {
        match self {
            LockClauseStrength::None => 0,
            LockClauseStrength::ForKeyShare => 1,
            LockClauseStrength::ForShare => 2,
            LockClauseStrength::ForNoKeyUpdate => 3,
            LockClauseStrength::ForUpdate => 4,
        }
    }

    /// 由 `for_locking_strength` 的 `<ival>` 载荷还原（上游枚举数值）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => LockClauseStrength::ForKeyShare,
            2 => LockClauseStrength::ForShare,
            3 => LockClauseStrength::ForNoKeyUpdate,
            4 => LockClauseStrength::ForUpdate,
            _ => LockClauseStrength::None,
        }
    }
}

/// PG `LockWaitPolicy`（`[NOWAIT|SKIP LOCKED]`；判别值与上游枚举序号一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LockWaitPolicy {
    /// `LockWaitBlock`（缺省：等待锁）。
    #[default]
    Block,
    /// `LockWaitSkip`（`SKIP LOCKED`）。
    Skip,
    /// `LockWaitError`（`NOWAIT`）。
    Error,
}

impl LockWaitPolicy {
    /// 上游枚举数值（`opt_nowait_or_skip` 的 `<ival>` 载荷）。
    pub fn code(self) -> i64 {
        match self {
            LockWaitPolicy::Block => 0,
            LockWaitPolicy::Skip => 1,
            LockWaitPolicy::Error => 2,
        }
    }

    /// 由 `opt_nowait_or_skip` 的 `<ival>` 载荷还原（上游枚举数值）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => LockWaitPolicy::Skip,
            2 => LockWaitPolicy::Error,
            _ => LockWaitPolicy::Block,
        }
    }
}

/// PG `LockingClause`（`SelectStmt.lockingClause` 元素，`parsenodes.h`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LockingClause {
    /// `lockedRels`（`OF` 的表引用列表，元素为 `Node::RangeVar`；空 = 全表）。
    pub locked_rels: Vec<Node>,
    /// `strength`。
    pub strength: LockClauseStrength,
    /// `waitPolicy`。
    pub wait_policy: LockWaitPolicy,
}

/// PG `GroupingSetKind`（`parsenodes.h`；判别值与上游枚举序号一致）。
///
/// 解析期只产出 `Empty` / `Rollup` / `Cube` / `Sets`（`Simple`/`Multi` 是
/// 分析阶段的产物）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupingSetKind {
    /// `GROUPING_SET_EMPTY`（`GROUP BY ()`）。
    #[default]
    Empty,
    /// `GROUPING_SET_SIMPLE`（分析阶段产物；解析期不可达）。
    Simple,
    /// `GROUPING_SET_ROLLUP`（`ROLLUP(…)`）。
    Rollup,
    /// `GROUPING_SET_CUBE`（`CUBE(…)`）。
    Cube,
    /// `GROUPING_SET_SETS`（`GROUPING SETS(…)`）。
    Sets,
    /// `GROUPING_SET_MULTI`（分析阶段产物；解析期不可达）。
    Multi,
}

/// PG `GroupingSet`（`group_by_item` 的 grouping set 族产物）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupingSet {
    /// `kind`。
    pub kind: GroupingSetKind,
    /// `content`（表达式或内层 `GroupingSet` 列表；`Empty` 为空）。
    pub content: Vec<Node>,
    /// 分组集起始字节偏移（`makeGroupingSet` 的 `location`）。
    pub location: i32,
}

/// `makeGroupingSet()` 的镜像：构造 `Node::GroupingSet`。
pub fn make_grouping_set(kind: GroupingSetKind, content: Vec<Node>, location: i32) -> Node {
    Node::GroupingSet(Box::new(GroupingSet {
        kind,
        content,
        location,
    }))
}

/// PG `GroupingFunc`（`GROUPING(…)` 函数，`parsenodes.h`）。
///
/// 解析期只填 `args` / `location`；`refs` / `coltypes` 由分析阶段填充
/// （上游同），解析期恒空。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupingFunc {
    /// `args`（实参表达式列表）。
    pub args: Vec<Node>,
    /// `refs`（分析阶段填充；解析期恒空）。
    pub refs: Vec<Node>,
    /// `coltypes`（分析阶段填充；解析期恒空）。
    pub coltypes: Vec<Node>,
    /// `GROUPING` 关键字起始字节偏移。
    pub location: i32,
}

/// PG `TypeName`（`parsenodes.h`）。`names` 是限定类型名（元素为
/// `Node::String`；系统类型为 `["pg_catalog", "int4"]` 形态）。
///
/// 构造 [`system_type_name`] / [`simple_type_name`] 两种形态；第二十四片起
/// 支持 `setof`（`SETOF …`）与 `pct_type`（`table.col%TYPE`），`array_bounds`
/// 支持 `[]` / `[n]` 后缀。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypeName {
    /// `names`（`List *`，元素为 `String`）。
    pub names: Vec<Node>,
    /// `typeOid`（解析期恒为 `InvalidOid` = 0）。
    pub type_oid: u32,
    /// `setof`（`SETOF` 修饰）。
    pub setof: bool,
    /// `pct_type`（`%TYPE` 形态）。
    pub pct_type: bool,
    /// `typmods`（类型修饰符；`NUMERIC(p,s)` / `VARCHAR(n)` / `TIMESTAMP(p)`）。
    pub typmods: Vec<Node>,
    /// `typemod`（解析期恒为 -1）。
    pub typemod: i32,
    /// `arrayBounds`（数组维度；`[]` = `-1`，`[n]` = `n`）。
    pub array_bounds: Vec<Node>,
    /// 类型名起始字节偏移（`@1`）。
    pub location: i32,
}

impl TypeName {
    /// 名前限定段（`String` 载荷）的借用视图；非 `String` 元素返回 `None`。
    pub fn name_parts(&self) -> Option<Vec<&str>> {
        self.names
            .iter()
            .map(|n| match n {
                Node::String(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// 上游 `SystemTypeName(name)`：`names = [String("pg_catalog"), String(name)]`。
pub fn system_type_name(name: &str, location: i32) -> TypeName {
    TypeName {
        names: vec![
            Node::String("pg_catalog".to_string()),
            Node::String(name.to_string()),
        ],
        type_oid: 0,
        setof: false,
        pct_type: false,
        typmods: Vec::new(),
        typemod: -1,
        array_bounds: Vec::new(),
        location,
    }
}

/// 上游 `makeTypeName(name)` 的镜像（非系统类型，`names = [String(name)]`）。
pub fn simple_type_name(name: &str, location: i32) -> TypeName {
    TypeName {
        names: vec![Node::String(name.to_string())],
        typemod: -1,
        location,
        ..TypeName::default()
    }
}

/// 上游 `makeIntConst(value, location)`。
pub fn make_int_const(value: i64, location: i32) -> Node {
    Node::AConst(AConst {
        ival: value,
        location,
        ..AConst::default()
    })
}

/// 校验 `typmods` 全为整数常量（`NUMERIC(p,s)` / `VARCHAR(n)` 等基础形态）；
/// 返回整数值列表，任一元素非整数常量时返回 `None`。
pub fn typmod_ints(typmods: &[Node]) -> Option<Vec<i64>> {
    typmods
        .iter()
        .map(|n| match n {
            Node::AConst(c)
                if !c.isnull
                    && c.fval.is_none()
                    && c.sval.is_none()
                    && c.bool.is_none()
                    && c.bsval.is_none() =>
            {
                Some(c.ival)
            }
            _ => None,
        })
        .collect()
}

/// PG `ConstrType`（`parsenodes.h`；判别值与上游枚举顺序一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConstrType {
    /// `CONSTR_NULL`。
    #[default]
    Null,
    /// `CONSTR_NOTNULL`。
    NotNull,
    /// `CONSTR_DEFAULT`。
    Default,
    /// `CONSTR_IDENTITY`（`GENERATED … AS IDENTITY`；序列选项显式拒绝）。
    Identity,
    /// `CONSTR_GENERATED`（`GENERATED ALWAYS AS (expr) STORED`）。
    Generated,
    /// `CONSTR_CHECK`（显式拒绝）。
    Check,
    /// `CONSTR_ASSERTION`（`CREATE ASSERTION`，第三十一片；上游客器侧
    /// 未建模的断言约束名，本仓按任务口径补入 `Constraint.contype`）。
    Assertion,
    /// `CONSTR_PRIMARY`。
    Primary,
    /// `CONSTR_UNIQUE`。
    Unique,
    /// `CONSTR_EXCLUSION`（显式拒绝）。
    Exclusion,
    /// `CONSTR_FOREIGN`（显式拒绝）。
    Foreign,
    /// `CONSTR_ATTR_DEFERRABLE`（列约束属性 `DEFERRABLE`）。
    AttrDeferrable,
    /// `CONSTR_ATTR_NOT_DEFERRABLE`（列约束属性 `NOT DEFERRABLE`）。
    AttrNotDeferrable,
    /// `CONSTR_ATTR_DEFERRED`（列约束属性 `INITIALLY DEFERRED`）。
    AttrDeferred,
    /// `CONSTR_ATTR_IMMEDIATE`（列约束属性 `INITIALLY IMMEDIATE`）。
    AttrImmediate,
}

/// `RELKIND_RELATION`（`pg_class.relkind`，普通表；第三十一片
/// `CreateStmt.relkind` 默认值与 `CreateForeignTableStmt.base.relkind`
/// 语义字段）。
pub const RELKIND_RELATION: char = 'r';
/// `RELKIND_FOREIGN_TABLE`（`pg_class.relkind`，外部表；第三十一片
/// `CREATE FOREIGN TABLE` 的 `base.relkind` 取值）。
pub const RELKIND_FOREIGN_TABLE: char = 'f';

/// `FKCONSTR_MATCH_*`（`parsenodes.h`；`Constraint.fk_matchtype` 的取值）。
pub const FKCONSTR_MATCH_SIMPLE: char = 's';
/// `FKCONSTR_MATCH_FULL`。
pub const FKCONSTR_MATCH_FULL: char = 'f';
/// `FKCONSTR_MATCH_PARTIAL`（上游在本版本不支持，显式拒绝）。
pub const FKCONSTR_MATCH_PARTIAL: char = 'p';

/// `FKCONSTR_ACTION_NOACTION`。
pub const FKCONSTR_ACTION_NOACTION: char = 'a';
/// `FKCONSTR_ACTION_RESTRICT`。
pub const FKCONSTR_ACTION_RESTRICT: char = 'r';
/// `FKCONSTR_ACTION_CASCADE`。
pub const FKCONSTR_ACTION_CASCADE: char = 'c';
/// `FKCONSTR_ACTION_SETNULL`。
pub const FKCONSTR_ACTION_SETNULL: char = 'n';
/// `FKCONSTR_ACTION_SETDEFAULT`。
pub const FKCONSTR_ACTION_SETDEFAULT: char = 'd';

/// `ATTRIBUTE_IDENTITY_ALWAYS`（`GENERATED ALWAYS AS IDENTITY`）。
pub const ATTRIBUTE_IDENTITY_ALWAYS: char = 'a';
/// `ATTRIBUTE_IDENTITY_BY_DEFAULT`（`GENERATED BY DEFAULT AS IDENTITY`）。
pub const ATTRIBUTE_IDENTITY_BY_DEFAULT: char = 'd';

/// `CAS_NOT_DEFERRABLE`（`ConstraintAttributeSpec` 位；`parsenodes.h`）。
pub const CAS_NOT_DEFERRABLE: i64 = 0x01;
/// `CAS_DEFERRABLE`。
pub const CAS_DEFERRABLE: i64 = 0x02;
/// `CAS_INITIALLY_IMMEDIATE`。
pub const CAS_INITIALLY_IMMEDIATE: i64 = 0x04;
/// `CAS_INITIALLY_DEFERRED`。
pub const CAS_INITIALLY_DEFERRED: i64 = 0x08;
/// `CAS_NOT_VALID`。
pub const CAS_NOT_VALID: i64 = 0x10;
/// `CAS_NO_INHERIT`。
pub const CAS_NO_INHERIT: i64 = 0x20;

// ---- 触发器位标志（`trigger.h` REL_16，第二十六片）------------------------

/// `TRIGGER_TYPE_ROW`（`CreateTrigStmt.row` / `TriggerForType`）。
pub const TRIGGER_TYPE_ROW: i32 = 1 << 0;
/// `TRIGGER_TYPE_STATEMENT`。
pub const TRIGGER_TYPE_STATEMENT: i32 = 1 << 1;
/// `TRIGGER_TYPE_BEFORE`（`TriggerActionTime`）。
pub const TRIGGER_TYPE_BEFORE: i32 = 1 << 2;
/// `TRIGGER_TYPE_AFTER`。
pub const TRIGGER_TYPE_AFTER: i32 = 1 << 3;
/// `TRIGGER_TYPE_INSTEAD`（`INSTEAD OF`）。
pub const TRIGGER_TYPE_INSTEAD: i32 = 1 << 4;
/// `TRIGGER_TYPE_INSERT`（`TriggerOneEvent`）。
pub const TRIGGER_TYPE_INSERT: i32 = 1 << 5;
/// `TRIGGER_TYPE_DELETE`。
pub const TRIGGER_TYPE_DELETE: i32 = 1 << 6;
/// `TRIGGER_TYPE_UPDATE`。
pub const TRIGGER_TYPE_UPDATE: i32 = 1 << 7;
/// `TRIGGER_TYPE_TRUNCATE`。
pub const TRIGGER_TYPE_TRUNCATE: i32 = 1 << 8;

// 触发器使能字符码（`pg_trigger.h` REL_16；上游 `<chr>` 载体，经 `<ival>`
// 通道透传，D-42 口径）。
/// `TRIGGER_FIRES_ON_ORIGIN`（`ENABLE`）。
pub const TRIGGER_FIRES_ON_ORIGIN: i64 = b'O' as i64;
/// `TRIGGER_FIRES_ON_REPLICA`（`ENABLE REPLICA`）。
pub const TRIGGER_FIRES_ON_REPLICA: i64 = b'R' as i64;
/// `TRIGGER_DISABLED`（`DISABLE`）。
pub const TRIGGER_DISABLED: i64 = b'D' as i64;
/// `TRIGGER_FIRES_ALWAYS`（`ENABLE ALWAYS`）。
pub const TRIGGER_FIRES_ALWAYS: i64 = b'A' as i64;

/// PG `KeyAction`（`ON DELETE/UPDATE` 动作 + `SET NULL/DEFAULT` 的列清单）。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyAction {
    /// `action`（`FKCONSTR_ACTION_*`）。
    pub action: char,
    /// `cols`（`SET NULL (cols)` / `SET DEFAULT (cols)`；其余为空）。
    pub cols: Vec<Node>,
}

impl Default for KeyAction {
    fn default() -> Self {
        Self {
            action: FKCONSTR_ACTION_NOACTION,
            cols: Vec::new(),
        }
    }
}

/// PG `KeyActions`（`updateAction` + `deleteAction`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyActions {
    /// `updateAction`。
    pub update_action: KeyAction,
    /// `deleteAction`。
    pub delete_action: KeyAction,
}

/// PG `Constraint`（列约束与表约束共用）。
///
/// 本片构造 `NOT NULL` / `NULL` / `DEFAULT` / `PRIMARY KEY` / `UNIQUE`
/// （含 `NULLS [NOT] DISTINCT`）/ `CHECK` / `FOREIGN KEY` /
/// `GENERATED … AS IDENTITY`；`EXCLUDE` / `GENERATED … STORED` / 约束属性
/// （`DEFERRABLE` 等）/ `USING INDEX` 在语法动作里显式拒绝。未建模的
/// `cooked_expr` 等字段保留默认值以对齐上游形状。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Constraint {
    /// `contype`。
    pub contype: ConstrType,
    /// `conname`（`CONSTRAINT name …`；无则 `None`）。
    pub conname: Option<String>,
    /// `deferrable`。
    pub deferrable: bool,
    /// `initdeferred`。
    pub initdeferred: bool,
    /// 约束关键字起始字节偏移（`@1`）。
    pub location: i32,
    /// `is_no_inherit`。
    pub is_no_inherit: bool,
    /// `raw_expr`（`DEFAULT` 的表达式；其余形态为 `Node::Empty`）。
    pub raw_expr: Box<Node>,
    /// `cooked_expr`。
    pub cooked_expr: Box<Node>,
    /// `generated_when`（`ATTRIBUTE_IDENTITY_ALWAYS` / `_BY_DEFAULT`；
    /// 非 IDENTITY 约束为 `'\0'`）。
    pub generated_when: char,
    /// `nulls_not_distinct`（`UNIQUE NULLS NOT DISTINCT`）。
    pub nulls_not_distinct: bool,
    /// `keys`（表级约束的列名列表，元素为 `Node::String`）。
    pub keys: Vec<Node>,
    /// `including`（`INCLUDE (…)`；显式拒绝，恒为空）。
    pub including: Vec<Node>,
    /// `exclusions`（`EXCLUDE`；显式拒绝，恒为空）。
    pub exclusions: Vec<Node>,
    /// `options`（`ADD GENERATED … AS IDENTITY` / 约束级 `WITH (…)` /
    /// IDENTITY 序列选项的 `DefElem` 列表；其余为空）。
    pub options: Vec<Node>,
    /// `where_clause`（部分索引谓词；`CREATE INDEX` 显式拒绝）。
    pub where_clause: Box<Node>,
    /// `indexname`（`UNIQUE USING INDEX name`；显式拒绝，恒 `None`）。
    pub indexname: Option<String>,
    /// `indexspace`（`USING INDEX TABLESPACE`；显式拒绝，恒 `None`）。
    pub indexspace: Option<String>,
    /// `pktable`（`FOREIGN KEY … REFERENCES` 的目标表）。
    pub pktable: Option<RangeVar>,
    /// `fk_attrs`（表级 `FOREIGN KEY (cols)` 的列名；元素为 `Node::String`）。
    pub fk_attrs: Vec<Node>,
    /// `pk_attrs`（`REFERENCES tbl (cols)` 的被引用列；元素为 `Node::String`）。
    pub pk_attrs: Vec<Node>,
    /// `fk_matchtype`（`FKCONSTR_MATCH_*`）。
    pub fk_matchtype: char,
    /// `fk_upd_action`（`FKCONSTR_ACTION_*`）。
    pub fk_upd_action: char,
    /// `fk_del_action`（`FKCONSTR_ACTION_*`）。
    pub fk_del_action: char,
    /// `fk_del_set_cols`（`ON DELETE SET NULL/DEFAULT (cols)` 的列名）。
    pub fk_del_set_cols: Vec<Node>,
    /// `access_method`（`EXCLUDE USING`；显式拒绝，恒 `None`）。
    pub access_method: Option<String>,
    /// `skip_validation`。
    pub skip_validation: bool,
    /// `initially_valid`。
    pub initially_valid: bool,
}

/// PG `ColumnDef`（`CREATE TABLE` 的列定义，也是 `ALTER TABLE ADD COLUMN`
/// 的 `def` 载荷）。
///
/// 上游 `SplitColQualList`（PG 16）把 `Constraint` 节点全部保留在
/// `constraints` 里（`DEFAULT` 不再搬到 `raw_default`），因此 `raw_default`
/// 正常路径恒为 `Node::Empty`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnDef {
    /// `colname`。
    pub colname: String,
    /// `typeName`（`TypeName *`）。
    pub type_name: Option<TypeName>,
    /// `compression`（列级/`ALTER COLUMN … SET COMPRESSION`；`COMPRESSION
    /// DEFAULT` 归一 `"default"`，缺省 `None`）。
    pub compression: Option<String>,
    /// `storageName`（列定义 `STORAGE <mode>`；缺省 `None`。上游存原拼写，
    /// `STORAGE DEFAULT` 为 `"default"`，第二十一片）。
    pub storage_name: Option<String>,
    /// `inhcount`。
    pub inhcount: i32,
    /// `is_local`。
    pub is_local: bool,
    /// `is_not_null`（PG 16 由分析阶段填；解析期恒 `false`）。
    pub is_not_null: bool,
    /// `is_from_type`。
    pub is_from_type: bool,
    /// `storage`。
    pub storage: i8,
    /// `raw_default`。
    pub raw_default: Box<Node>,
    /// `cooked_default`。
    pub cooked_default: Box<Node>,
    /// `coll_clause`（`COLLATE`；`SplitColQualList` 拆出的 `CollateClause`）。
    pub coll_clause: Box<Node>,
    /// `constraints`（`ColConstraint` 列表，元素为 `Node::Constraint`）。
    pub constraints: Vec<Node>,
    /// `fdwoptions`（`OPTIONS (…)`；显式拒绝，恒为空）。
    pub fdwoptions: Vec<Node>,
    /// 列名起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `IndexElem`（`CREATE INDEX` 的索引列）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexElem {
    /// `name`（列名；表达式索引为 `None`）。
    pub name: Option<String>,
    /// `expr`（表达式索引；显式拒绝，恒 `Node::Empty`）。
    pub expr: Box<Node>,
    /// `indexcolname`。
    pub indexcolname: Option<String>,
    /// `collation`（`COLLATE`；显式拒绝，恒为空）。
    pub collation: Vec<Node>,
    /// `opclass`（操作符类；`text_pattern_ops` 等 any_name 形态）。
    pub opclass: Vec<Node>,
    /// `opclassopts`（操作符类参数；显式拒绝，恒为空）。
    pub opclassopts: Vec<Node>,
    /// `ordering`（`ASC` / `DESC` / 默认）。
    pub ordering: SortByDir,
    /// `nulls_ordering`（`NULLS FIRST` / `NULLS LAST` / 默认）。
    pub nulls_ordering: SortByNulls,
}

/// 把 `index_params` 的 `Node` 列表展开为 `IndexElem` 列表；出现非
/// `Node::IndexElem` 元素时返回 `None`（动作层转成显式拒绝）。
pub fn index_elems_from_nodes(nodes: Vec<Node>) -> Option<Vec<IndexElem>> {
    let mut out = Vec::with_capacity(nodes.len());
    for n in nodes {
        match n {
            Node::IndexElem(e) => out.push(*e),
            _ => return None,
        }
    }
    Some(out)
}

/// PG `OnCommitAction`（`ON COMMIT`；本片显式拒绝，恒 [`OnCommitAction::Noop`]）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnCommitAction {
    /// `ONCOMMIT_NOOP`。
    #[default]
    Noop,
    /// `ONCOMMIT_PRESERVE_ROWS`。
    PreserveRows,
    /// `ONCOMMIT_DELETE_ROWS`。
    DeleteRows,
    /// `ONCOMMIT_DROP`。
    Drop,
}

/// PG `PartitionSpec`（`CREATE TABLE … PARTITION BY <strategy> (part_params)`）。
///
/// 上游 `strategy` 是 `PartitionStrategy`（'h'/'l'/'r'，经
/// `parsePartitionStrategy` 从 `RANGE`/`LIST`/`HASH` 字符串映射）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionSpec {
    /// `strategy`（`PARTITION_STRATEGY_HASH`/`LIST`/`RANGE`）。
    pub strategy: char,
    /// `partParams`（`PartitionElem` 列表）。
    pub part_params: Vec<Node>,
    /// token 起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `PartitionElem`（分区键的单个元素）。
///
/// 上游 `opclass` 在 raw parse tree 是 any_name 列表（与 [`IndexElem::opclass`]
/// 同形）；`opclassopts`（opclass `WITH (…)` 参数）由 grammar 预留但
/// `part_elem` 不产出，保留对齐 parsenodes 形状。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionElem {
    /// `name`（列名形态；表达式形态为 `None`）。
    pub name: Option<String>,
    /// `expr`（表达式形态；列形态为 `Node::Empty`）。
    pub expr: Box<Node>,
    /// `collation`（`COLLATE any_name` 列表；缺省为空）。
    pub collation: Vec<Node>,
    /// `opclass`（opclass any_name 列表；缺省为空）。
    pub opclass: Vec<Node>,
    /// `opclassopts`（parsenodes 形状对齐；`part_elem` 恒为空）。
    pub opclassopts: Vec<Node>,
    /// token 起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `PartitionBoundSpec`（`PARTITION OF` 的 `FOR VALUES …` / `DEFAULT`）。
///
/// 上游 `strategy` 与 [`PartitionSpec::strategy`] 同字符集；HASH 形态由
/// grammar 动作折叠 `WITH (modulus m, remainder r)` 两个 `DefElem` 后填
/// `modulus`/`remainder`（缺一即上游同文案报错）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionBoundSpec {
    /// `strategy`（'h'/'l'/'r'；DEFAULT 形态为 `'\0'`）。
    pub strategy: char,
    /// token 起始字节偏移（`@3` / DEFAULT 为 `@1`）。
    pub location: i32,
    /// `modulus`（HASH；非 HASH 为 -1）。
    pub modulus: i32,
    /// `remainder`（HASH；非 HASH 为 -1）。
    pub remainder: i32,
    /// `is_default`（`DEFAULT` 分区）。
    pub is_default: bool,
    /// `listdatums`（LIST 的 `IN (expr, …)`；元素为 `Node::AConst` 等表达式）。
    pub listdatums: Vec<Node>,
    /// `lowerdatums`（RANGE 的 `FROM (expr, …)`）。
    pub lowerdatums: Vec<Node>,
    /// `upperdatums`（RANGE 的 `TO (expr, …)`）。
    pub upperdatums: Vec<Node>,
}

/// PG `PartitionCmd`（`ALTER TABLE … ATTACH/DETACH PARTITION` 载荷）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionCmd {
    /// `name`（分区子表/子索引名）。
    pub name: RangeVar,
    /// `bound`（ATTACH 的 `FOR VALUES …`；DETACH / `ALTER INDEX ATTACH` 为
    /// `Node::Empty`）。
    pub bound: Box<Node>,
    /// `concurrent`（`DETACH PARTITION … CONCURRENTLY`）。
    pub concurrent: bool,
}

/// PG `ReplicaIdentityStmt`（`ALTER TABLE … REPLICA IDENTITY …` 载荷）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplicaIdentityStmt {
    /// `identity_type`（`REPLICA_IDENTITY_*` 常量字符）。
    pub identity_type: char,
    /// `name`（`USING INDEX name`；其余形态为 `None`）。
    pub name: Option<String>,
}

/// PG `A_Indices`（`indirection_el`：`[expr]` 下标或 `[l:u]` 切片）。
///
/// 下标形态 `is_slice = false`、`lidx = NULL`、`uidx` 携带下标表达式；
/// 切片形态 `is_slice = true`、任一侧可省（`Node::Empty` = 上游 NULL）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AIndices {
    /// `is_slice`（是否切片，即 `:` 是否出现）。
    pub is_slice: bool,
    /// `lidx`（切片下界；下标形态恒 `Node::Empty`）。
    pub lidx: Box<Node>,
    /// `uidx`（下标表达式 / 切片上界；两者皆可省为 `Node::Empty`）。
    pub uidx: Box<Node>,
}

/// PG `A_Indirection`（`arg[1].f.*` 形态的下标/字段选择链）。
///
/// `indirection` 元素为 `Node::AIndices`（下标）、`Node::String`（字段名）、
/// `Node::AStar`（`.*`；按语法只能出现在末尾）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AIndirection {
    /// `arg`（被选择的表达式：`ColumnRef` / `SubLink` / 括号表达式等）。
    pub arg: Box<Node>,
    /// `indirection`（下标与字段名交替链）。
    pub indirection: Vec<Node>,
}

/// PG `A_ArrayExpr`（`ARRAY[…]` 数组字面量）。
///
/// 嵌套数组由 `array_expr_list` 递归产生：元素可以是内层
/// `Node::AArrayExpr`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AArrayExpr {
    /// `elements`（元素表达式；`ARRAY[]` 为空列表 = 上游 NIL）。
    pub elements: Vec<Node>,
    /// `ARRAY` 关键字（最外层 `[` 或 `ARRAY` 词）的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `JsonFormatType`（`primnodes.h`；判别值序与上游一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JsonFormatType {
    /// `JS_FORMAT_DEFAULT`（未书写 FORMAT）。
    #[default]
    Default,
    /// `JS_FORMAT_JSON`（`FORMAT JSON`）。
    Json,
    /// `JS_FORMAT_JSONB`（RETURNING jsonb 的隐式内格式；语法不可达）。
    Jsonb,
}

/// PG `JsonEncoding`（`primnodes.h`；判别值序与上游一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JsonEncoding {
    /// `JS_ENC_DEFAULT`（未书写 ENCODING）。
    #[default]
    Default,
    /// `JS_ENC_UTF8`。
    Utf8,
    /// `JS_ENC_UTF16`。
    Utf16,
    /// `JS_ENC_UTF32`。
    Utf32,
}

impl JsonEncoding {
    /// 上游枚举序号（`json_encoding_clause_opt` 的 `<ival>` 载荷）。
    pub fn code(self) -> i64 {
        match self {
            JsonEncoding::Default => 0,
            JsonEncoding::Utf8 => 1,
            JsonEncoding::Utf16 => 2,
            JsonEncoding::Utf32 => 3,
        }
    }

    /// 由 `<ival>` 载荷还原（其余值只可能来自未译动作，归为 `Default`）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => JsonEncoding::Utf8,
            2 => JsonEncoding::Utf16,
            3 => JsonEncoding::Utf32,
            _ => JsonEncoding::Default,
        }
    }
}

/// PG `JsonValueType`（`primnodes.h`；`IS JSON` 的项类型约束）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JsonValueType {
    /// `JS_TYPE_ANY`（`IS JSON [VALUE]`）。
    #[default]
    Any,
    /// `JS_TYPE_OBJECT`（`IS JSON OBJECT`）。
    Object,
    /// `JS_TYPE_ARRAY`（`IS JSON ARRAY`）。
    Array,
    /// `JS_TYPE_SCALAR`（`IS JSON SCALAR`）。
    Scalar,
}

impl JsonValueType {
    /// 上游枚举序号（`json_predicate_type_constraint` 的 `<ival>` 载荷）。
    pub fn code(self) -> i64 {
        match self {
            JsonValueType::Any => 0,
            JsonValueType::Object => 1,
            JsonValueType::Array => 2,
            JsonValueType::Scalar => 3,
        }
    }

    /// 由 `<ival>` 载荷还原（其余值只可能来自未译动作，归为 `Any`）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => JsonValueType::Object,
            2 => JsonValueType::Array,
            3 => JsonValueType::Scalar,
            _ => JsonValueType::Any,
        }
    }
}

/// PG `JsonFormat`（`FORMAT JSON [ENCODING name]` 子句）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonFormat {
    /// `format_type`。
    pub format_type: JsonFormatType,
    /// `encoding`。
    pub encoding: JsonEncoding,
    /// `FORMAT` 关键字的字节偏移（`@1`；未书写形态恒 -1）。
    pub location: i32,
}

/// PG `JsonReturning`（`RETURNING` 的格式与目标类型；解析期 `typid`/`typmod`
/// 未定，恒 0/-1）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonReturning {
    /// `format`（`JsonFormat *`，恒非 NULL）。
    pub format: Box<Node>,
    /// `typid`（解析期恒 `InvalidOid` = 0）。
    pub typid: u32,
    /// `typmod`（解析期恒 -1）。
    pub typmod: i32,
}

/// PG `JsonOutput`（`RETURNING type [FORMAT …]` 子句）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonOutput {
    /// `typeName`（RETURNING 的目标类型）。
    pub type_name: TypeName,
    /// `returning`（`JsonReturning *`，恒非 NULL）。
    pub returning: Box<Node>,
}

/// PG `JsonValueExpr`（`a_expr [FORMAT JSON …]`）。
///
/// `formatted_expr` 在原始解析树中恒为 NULL（`Node::Empty`，由分析阶段填充）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonValueExpr {
    /// `raw_expr`（用户书写表达式）。
    pub raw_expr: Box<Node>,
    /// `formatted_expr`（解析期恒 `Node::Empty`）。
    pub formatted_expr: Box<Node>,
    /// `format`（未书写时为 `makeJsonFormat(DEFAULT, DEFAULT, -1)` 哨兵）。
    pub format: Box<Node>,
}

/// PG `JsonKeyValue`（`JSON_OBJECT`/`JSON_OBJECTAGG` 的键值对）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonKeyValue {
    /// `key`（键表达式）。
    pub key: Box<Node>,
    /// `value`（`JsonValueExpr *`，恒非 NULL）。
    pub value: Box<Node>,
}

/// PG `JsonObjectConstructor`（`JSON_OBJECT(k : v, …)` 构造器）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonObjectConstructor {
    /// `exprs`（`JsonKeyValue` 列表；`JSON_OBJECT(RETURNING …)` 空形态为
    /// 空列表 = 上游 NULL）。
    pub exprs: Vec<Node>,
    /// `output`（`RETURNING …`；缺省 `None` = 上游 NULL）。
    pub output: Option<Box<Node>>,
    /// `absent_on_null`（`ABSENT ON NULL`；缺省 false）。
    pub absent_on_null: bool,
    /// `unique`（`WITH [UNIQUE] KEYS`；缺省 false）。
    pub unique: bool,
    /// `JSON_OBJECT` 词的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `JsonArrayConstructor`（`JSON_ARRAY(v, …)` 构造器）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonArrayConstructor {
    /// `exprs`（`JsonValueExpr` 列表；`JSON_ARRAY()` 空形态为空列表）。
    pub exprs: Vec<Node>,
    /// `output`（`RETURNING …`；缺省 `None`）。
    pub output: Option<Box<Node>>,
    /// `absent_on_null`（`ABSENT ON NULL`；缺省 true）。
    pub absent_on_null: bool,
    /// `JSON_ARRAY` 词的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `JsonArrayQueryConstructor`（`JSON_ARRAY(subquery)` 构造器）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonArrayQueryConstructor {
    /// `query`（子查询 `SelectStmt`）。
    pub query: Box<Node>,
    /// `output`（`RETURNING …`；缺省 `None`）。
    pub output: Option<Box<Node>>,
    /// `format`（子查询 `FORMAT JSON …`；缺省 `None` = 上游 NULL）。
    pub format: Option<Box<Node>>,
    /// `absent_on_null`（上游恒 true，语法未提供子句）。
    pub absent_on_null: bool,
    /// `JSON_ARRAY` 词的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `JsonAggConstructor`（`JSON_OBJECTAGG`/`JSON_ARRAYAGG` 公共聚合装饰）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonAggConstructor {
    /// `output`（`RETURNING …`；缺省 `None`）。
    pub output: Option<Box<Node>>,
    /// `agg_filter`（`FILTER (WHERE …)`；缺省 `Node::Empty`）。
    pub agg_filter: Box<Node>,
    /// `agg_order`（`ORDER BY …`；缺省空）。
    pub agg_order: Vec<Node>,
    /// `over`（`OVER …`；缺省 `None`）。
    pub over: Option<WindowDef>,
    /// 函数词的字节偏移（`@1`）。
    pub location: i32,
}

/// PG `JsonObjectAgg`（`JSON_OBJECTAGG(k : v …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonObjectAgg {
    /// `constructor`（公共聚合装饰，恒非 NULL）。
    pub constructor: Box<Node>,
    /// `arg`（单个 `JsonKeyValue`）。
    pub arg: Box<Node>,
    /// `absent_on_null`（`ABSENT ON NULL`；缺省 false）。
    pub absent_on_null: bool,
    /// `unique`（`WITH [UNIQUE] KEYS`；缺省 false）。
    pub unique: bool,
}

/// PG `JsonArrayAgg`（`JSON_ARRAYAGG(v …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonArrayAgg {
    /// `constructor`（公共聚合装饰，恒非 NULL）。
    pub constructor: Box<Node>,
    /// `arg`（单个 `JsonValueExpr`）。
    pub arg: Box<Node>,
    /// `absent_on_null`（`ABSENT ON NULL`；缺省 true）。
    pub absent_on_null: bool,
}

/// PG `JsonIsPredicate`（`expr IS [NOT] JSON [form] [WITH|WITHOUT UNIQUE
/// [KEYS]]` 谓词）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsonIsPredicate {
    /// `expr`（主语表达式）。
    pub expr: Box<Node>,
    /// `format`（恒为 `makeJsonFormat(DEFAULT, DEFAULT, -1)` 哨兵——带
    /// `FORMAT JSON` 的形态因语法冲突未在 gram.y 启用）。
    pub format: Box<Node>,
    /// `item_type`（`JSON [VALUE|OBJECT|ARRAY|SCALAR]`）。
    pub item_type: JsonValueType,
    /// `unique_keys`（`WITH [UNIQUE] KEYS` = true；其余 false）。
    pub unique_keys: bool,
    /// 主语表达式的字节偏移（`@1`）。
    pub location: i32,
}

/// 上游 `CmdType`（`nodes.h`；本仓用于 `MergeWhenClause.commandType` 与
/// 第二十六片起 `RuleStmt.event` 的载体——上游 `RuleStmt.event` 字段是
/// `char`，语法侧即 `CMD_*` 枚举值，经 `<ival>` 通道按上游判别值
/// （SELECT=1/UPDATE=2/INSERT=3/DELETE=4）映射到本枚举变体）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CmdType {
    /// `CMD_UNKNOWN`。
    #[default]
    Unknown,
    /// `CMD_SELECT`。
    Select,
    /// `CMD_UPDATE`。
    Update,
    /// `CMD_INSERT`。
    Insert,
    /// `CMD_DELETE`。
    Delete,
    /// `CMD_UTILITY`。
    Utility,
    /// `CMD_NOTHING`（`MERGE … WHEN … THEN DO NOTHING`）。
    Nothing,
    /// `CMD_MERGE`。
    Merge,
}

/// PG `MergeStmt`（PG15+ `MERGE`，REL_16_16 `parsenodes.h`，第二十三片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MergeStmt {
    /// `relation`（目标关系，`relation_expr_opt_alias`，含可选别名）。
    pub relation: RangeVar,
    /// `sourceRelation`（`USING` 的源，`table_ref` 产物：
    /// `RangeVar` / 子查询 / 函数表等 `Node`）。
    pub source: Box<Node>,
    /// `joinCondition`（`ON` 条件；对应上游 `Node *`）。
    pub join_condition: Box<Node>,
    /// `mergeWhenClauses`（`MergeWhenClause` 列表，语法顺序）。
    pub merge_when_list: Vec<Node>,
    /// `withClause`（`WITH …`；无则 `Node::Empty`）。
    pub with_clause: Box<Node>,
}

/// PG `MergeWhenClause`（`WHEN [NOT] MATCHED [AND …] THEN …` 分支，
/// REL_16_16 `parsenodes.h`；字段与上游一一对应）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MergeWhenClause {
    /// `matched`（`MATCHED` = true / `NOT MATCHED` = false）。
    pub matched: bool,
    /// `commandType`（`CMD_UPDATE`/`CMD_INSERT`/`CMD_DELETE`/`CMD_NOTHING`）。
    pub command_type: CmdType,
    /// `override`（`OVERRIDING {USER|SYSTEM} VALUE`；仅 INSERT 形态；
    /// Rust 保留字，按 raw identifier 承载上游字段名）。
    pub r#override: OverridingKind,
    /// `condition`（`AND cond` 的附加条件；未书写为 `Node::Empty`）。
    pub condition: Box<Node>,
    /// `targetList`（`UPDATE SET …` 的赋值列表；其余形态为空）。
    pub target_list: Vec<Node>,
    /// `values`（`INSERT [cols] VALUES (…)` 的值列表；其余形态为空）。
    pub values: Vec<Node>,
}

/// PG `TruncateStmt`（`TRUNCATE [TABLE] …`，第二十三片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TruncateStmt {
    /// `relations`（目标关系列表，元素为 `Node::RangeVar`）。
    pub relations: Vec<Node>,
    /// `restart_seqs`（`RESTART IDENTITY` / 缺省 `CONTINUE IDENTITY`）。
    pub restart_seqs: bool,
    /// `behavior`（`CASCADE|RESTRICT`；缺省 `Restrict`）。
    pub behavior: DropBehavior,
}

/// PG `CopyStmt`（`COPY … FROM|TO …`，第二十三片）。
///
/// **PA8 讨论项 1**：文件 IO / `STDIN`/`STDOUT` / `PROGRAM` 只做 AST 镜像与
/// canonical unparse，wire 执行语义（服务端读写文件/管道）未支持。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CopyStmt {
    /// `relation`（表形态的目标关系；`COPY (query) TO …` 形态为 `None`）。
    pub relation: Option<Box<RangeVar>>,
    /// `query`（`COPY (query) TO …` 的子查询；表形态为 `Node::Empty`）。
    pub query: Box<Node>,
    /// `attlist`（`COPY t (col, …)` 的列名列表，元素为 `Node::String`）。
    pub attlist: Vec<Node>,
    /// `is_from`（`FROM` = true / `TO` = false）。
    pub is_from: bool,
    /// `is_program`（`PROGRAM 'cmd'`）。
    pub is_program: bool,
    /// `filename`（文件路径；`STDIN`/`STDOUT` 为 `None`）。
    pub filename: Option<String>,
    /// `options`（新旧两种选项语法统一为 `DefElem` 列表：`opt_binary` /
    /// `copy_delimiter` 的产物在前，`copy_options` 的产物在后）。
    pub options: Vec<Node>,
    /// `whereClause`（`COPY … FROM … WHERE …`；无则 `Node::Empty`）。
    pub where_clause: Box<Node>,
}

/// PG `CallStmt`（`CALL proc(args)`，第二十三片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallStmt {
    /// `funccall`（`func_application` 产物）。
    pub func_call: Box<Node>,
}

/// PG `DoStmt`（`DO [LANGUAGE x] $$body$$`，第二十三片）。
///
/// **PA8 讨论项 2**：体不解析——`DefElem("as", …)` 的 arg 为原文
/// `A_Const`/字符串（上游 `makeString`），字段与上游 `DefElem` 一致。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoStmt {
    /// `args`（`dostmt_opt_list`：`DefElem` 列表——`"as"` = 体、
    /// `"language"` = 语言名）。
    pub args: Vec<Node>,
}

/// PG `RefreshMatViewStmt`（`REFRESH MATERIALIZED VIEW …`，第二十三片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RefreshMatViewStmt {
    /// `concurrent`（`CONCURRENTLY`）。
    pub concurrent: bool,
    /// `relation`（目标物化视图）。
    pub relation: RangeVar,
    /// `skipData`（`WITH NO DATA`；`WITH DATA`/缺省为 false）。
    pub skip_data: bool,
}

/// `CREATE_TABLE_LIKE_*` 位掩码（PG16 `parsenodes.h` 的
/// `TableLikeOption` 枚举；`TableLikeClause.options`）。
pub const CREATE_TABLE_LIKE_COMMENTS: i64 = 1 << 0;
/// `CREATE_TABLE_LIKE_COMPRESSION`。
pub const CREATE_TABLE_LIKE_COMPRESSION: i64 = 1 << 1;
/// `CREATE_TABLE_LIKE_CONSTRAINTS`。
pub const CREATE_TABLE_LIKE_CONSTRAINTS: i64 = 1 << 2;
/// `CREATE_TABLE_LIKE_DEFAULTS`。
pub const CREATE_TABLE_LIKE_DEFAULTS: i64 = 1 << 3;
/// `CREATE_TABLE_LIKE_GENERATED`。
pub const CREATE_TABLE_LIKE_GENERATED: i64 = 1 << 4;
/// `CREATE_TABLE_LIKE_IDENTITY`。
pub const CREATE_TABLE_LIKE_IDENTITY: i64 = 1 << 5;
/// `CREATE_TABLE_LIKE_INDEXES`。
pub const CREATE_TABLE_LIKE_INDEXES: i64 = 1 << 6;
/// `CREATE_TABLE_LIKE_STATISTICS`。
pub const CREATE_TABLE_LIKE_STATISTICS: i64 = 1 << 7;
/// `CREATE_TABLE_LIKE_STORAGE`。
pub const CREATE_TABLE_LIKE_STORAGE: i64 = 1 << 8;
/// `CREATE_TABLE_LIKE_ALL`（上游 `PG_INT32_MAX`——注意不是九位按位或）。
pub const CREATE_TABLE_LIKE_ALL: i64 = i32::MAX as i64;

/// PG `TableLikeClause`（`CREATE TABLE … (LIKE tbl [INCLUDING|EXCLUDING …])`，
/// 第二十三片）。上游 `options` 为位掩码，镜像保持位掩码（canonical unparse
/// 把有效位全列出）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableLikeClause {
    /// `relation`（被 LIKE 的表）。
    pub relation: RangeVar,
    /// `options`（`CREATE_TABLE_LIKE_*` 位掩码；`INCLUDING` 置位、
    /// `EXCLUDING` 清位）。
    pub options: i64,
}

/// PG `ConstraintsSetStmt`（`SET CONSTRAINTS … {DEFERRED|IMMEDIATE}`，
/// 第二十三片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstraintsSetStmt {
    /// `constraints`（约束名列表，元素为 `Node::RangeVar`；`ALL` 为空列表）。
    pub constraints: Vec<Node>,
    /// `deferred`（`DEFERRED` = true / `IMMEDIATE` = false）。
    pub deferred: bool,
}

/// PG `CreateStmt`（`CREATE TABLE`）。
///
/// 第二十一片起支持 `CREATE [GLOBAL|LOCAL] TEMPORARY|UNLOGGED TABLE
/// [IF NOT EXISTS] tbl (col …, 约束 …) [INHERITS (…)]
/// [PARTITION BY {RANGE|LIST|HASH} (…)] [USING am] [ON COMMIT …]
/// [TABLESPACE name]`、`… tbl PARTITION OF parent [FOR VALUES …|DEFAULT]`
/// 与第二十三片的 `… tbl OF type [(typed elements)] …`
/// （`WITH (reloptions)` 保持拒绝）。
#[derive(Clone, Debug, PartialEq)]
pub struct CreateStmt {
    /// `relation`（目标表；`inh = true`，无别名）。
    pub relation: RangeVar,
    /// `tableElts`（`ColumnDef` / 表级 `Constraint`）。
    pub table_elts: Vec<Node>,
    /// `inhRelations`（`INHERITS (…)` / `PARTITION OF parent` 的父表，元素为
    /// `Node::RangeVar`）。
    pub inh_relations: Vec<Node>,
    /// `partspec`（`PARTITION BY`；缺省 `Node::Empty`）。
    pub part_spec: Box<Node>,
    /// `ofTypename`（`CREATE TABLE … OF type`；`makeTypeNameFromNameList`
    /// 产物——`names` 为单个点分字符串，`location` 指向类型名；其余形态
    /// 恒 `None`）。
    pub of_typename: Option<TypeName>,
    /// `constraints`（`CREATE TABLE … (LIKE …)` 之外的额外约束；恒为空）。
    pub constraints: Vec<Node>,
    /// `accessMethod`（`USING method`；缺省 `None`）。
    pub access_method: Option<String>,
    /// `options`（`WITH (…)` 的 `DefElem` 列表；表级 `OptWith` 直译）。
    pub options: Vec<Node>,
    /// `oncommit`（`ON COMMIT {DROP|DELETE ROWS|PRESERVE ROWS}`；缺省
    /// `Noop`）。
    pub oncommit: OnCommitAction,
    /// `tablespacename`（`TABLESPACE name`；缺省 `None`）。
    pub tablespacename: Option<String>,
    /// `if_not_exists`。
    pub if_not_exists: bool,
    /// `partbound`（`PARTITION OF` 的 `FOR VALUES …`/`DEFAULT`；缺省
    /// `Node::Empty`）。
    pub partbound: Box<Node>,
    /// `relkind`（`pg_class.relkind` 镜像值：普通表 `'r'`、外部表 `'f'`；
    /// 第三十一片：`CreateForeignTableStmt.base.relkind = RELKIND_FOREIGN_TABLE`）。
    pub relkind: char,
}

impl Default for CreateStmt {
    fn default() -> Self {
        Self {
            relation: RangeVar::default(),
            table_elts: Vec::new(),
            inh_relations: Vec::new(),
            part_spec: Box::new(Node::Empty),
            of_typename: None,
            constraints: Vec::new(),
            access_method: None,
            options: Vec::new(),
            oncommit: OnCommitAction::Noop,
            tablespacename: None,
            if_not_exists: false,
            partbound: Box::new(Node::Empty),
            relkind: RELKIND_RELATION,
        }
    }
}

/// PG `IndexStmt`（`CREATE [UNIQUE] INDEX`）。
///
/// 支持 `[UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] [name] ON tbl
/// [USING method] (col [COLLATE c] [opclass [(opts)]] [ASC|DESC] [NULLS …], …)
/// [INCLUDE (…)] [NULLS NOT DISTINCT] [WITH (…)] [TABLESPACE ts] [WHERE …]`
/// （`WITH (…)` 的 `opt_reloptions` 自第三十六片起直译）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexStmt {
    /// `unique`。
    pub unique: bool,
    /// `concurrent`（`CONCURRENTLY`；显式拒绝，恒 `false`）。
    pub concurrent: bool,
    /// `idxname`（`opt_single_name`；未写时为 `None`）。
    pub idxname: Option<String>,
    /// `relation`（`relation_expr`）。
    pub relation: RangeVar,
    /// `accessMethod`（未写时上游为 `DEFAULT_INDEX_TYPE` = `"btree"`）。
    pub access_method: Option<String>,
    /// `indexParams`（`IndexElem` 列表）。
    pub index_params: Vec<IndexElem>,
    /// `indexIncludingParams`（`INCLUDE`；显式拒绝，恒为空）。
    pub index_including_params: Vec<IndexElem>,
    /// `nulls_not_distinct`（`UNIQUE NULLS NOT DISTINCT`）。
    pub nulls_not_distinct: bool,
    /// `options`（`WITH (…)` 的 `DefElem` 列表；`opt_reloptions` 第三十六
    /// 片直译）。
    pub options: Vec<Node>,
    /// `tableSpace`（`TABLESPACE`；显式拒绝，恒 `None`）。
    pub table_space: Option<String>,
    /// `whereClause`（部分索引谓词；显式拒绝，恒 `Node::Empty`）。
    pub where_clause: Box<Node>,
    /// `excludeOpNames`。
    pub exclude_op_names: Vec<Node>,
    /// `idxcomment`。
    pub idxcomment: Option<String>,
    /// `indexOid`。
    pub index_oid: u32,
    /// `oldNumber`。
    pub old_number: u32,
    /// `oldCreateSubid`。
    pub old_create_subid: u32,
    /// `oldFirstRelfilelocatorSubid`。
    pub old_first_relfilelocator_subid: u32,
    /// `primary`。
    pub primary: bool,
    /// `isconstraint`。
    pub isconstraint: bool,
    /// `deferrable`。
    pub deferrable: bool,
    /// `initdeferred`。
    pub initdeferred: bool,
    /// `transformed`。
    pub transformed: bool,
    /// `if_not_exists`。
    pub if_not_exists: bool,
    /// `reset_default_tblspc`。
    pub reset_default_tblspc: bool,
}

/// PG `ObjectType`（`nodes/parsenodes.h`）。
///
/// `DROP TABLE` / `DROP VIEW` / `DROP INDEX` / `DROP TYPE` / `DROP DOMAIN`
/// 等对象族共用；未转正的对象类型保持 [`ObjectType::Unknown`] 或被
/// `DropStmt` 动作显式拒绝。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectType {
    /// 未知 / 未支持对象类型（默认值，防止静默当作 TABLE）。
    #[default]
    Unknown,
    /// `OBJECT_TABLE`。
    Table,
    /// `OBJECT_VIEW`。
    View,
    /// `OBJECT_INDEX`。
    Index,
    /// `OBJECT_COLUMN`（`ALTER TABLE … RENAME COLUMN`）。
    Column,
    /// `OBJECT_TABCONSTRAINT`（`ALTER TABLE … RENAME CONSTRAINT`）。
    TabConstraint,
    /// `OBJECT_SEQUENCE`（`DROP SEQUENCE`，第二十片）。
    Sequence,
    /// `OBJECT_SCHEMA`（`DROP SCHEMA`，第二十片）。
    Schema,
    /// `OBJECT_MATVIEW`（`ALTER MATERIALIZED VIEW … RENAME`，第二十一片）。
    MatView,
    /// `OBJECT_FUNCTION`（`ALTER/DROP FUNCTION`，第二十四片）。
    Function,
    /// `OBJECT_PROCEDURE`（`ALTER/DROP PROCEDURE`，第二十四片）。
    Procedure,
    /// `OBJECT_ROUTINE`（`ALTER/DROP ROUTINE`，第二十四片）。
    Routine,
    /// `OBJECT_AGGREGATE`（`CREATE/DROP AGGREGATE`，第二十四片）。
    Aggregate,
    /// `OBJECT_OPERATOR`（`CREATE/DROP OPERATOR`，第二十四片）。
    Operator,
    /// `OBJECT_CAST`（`DROP CAST`，第二十四片）。
    Cast,
    /// `OBJECT_TRANSFORM`（`DROP TRANSFORM`，第二十四片）。
    Transform,
    /// `OBJECT_TYPE`（`CREATE TYPE` 壳/属性形态走 `DefineStmt`、
    /// `DROP TYPE`、`ALTER TYPE`（`AlterTableStmt.objtype`），第二十五片）。
    Type,
    /// `OBJECT_COLLATION`（`CREATE COLLATION` 走 `DefineStmt`，第二十五片）。
    Collation,
    /// `OBJECT_TSPARSER`（`CREATE TEXT SEARCH PARSER`，第二十五片）。
    TsParser,
    /// `OBJECT_TSDICTIONARY`（`CREATE/ALTER TEXT SEARCH DICTIONARY`，第二十五片）。
    TsDictionary,
    /// `OBJECT_TSTEMPLATE`（`CREATE TEXT SEARCH TEMPLATE`，第二十五片）。
    TsTemplate,
    /// `OBJECT_TSCONFIGURATION`（`CREATE/ALTER TEXT SEARCH CONFIGURATION`，第二十五片）。
    TsConfiguration,
    /// `OBJECT_ACCESS_METHOD`（`CREATE/DROP ACCESS METHOD`，第二十五片）。
    AccessMethod,
    /// `OBJECT_OPCLASS`（`DROP OPERATOR CLASS`，第二十五片）。
    OpClass,
    /// `OBJECT_OPFAMILY`（`DROP OPERATOR FAMILY`，第二十五片）。
    OpFamily,
    /// `OBJECT_TRIGGER`（`CREATE/DROP/ALTER TRIGGER`，第二十六片）。
    Trigger,
    /// `OBJECT_EVENT_TRIGGER`（`DROP EVENT TRIGGER`，第二十六片）。
    EventTrigger,
    /// `OBJECT_DATABASE`（`GRANT/REVOKE … ON DATABASE`、`SECURITY LABEL …
    /// ON DATABASE`，第二十七片）。
    Database,
    /// `OBJECT_DOMAIN`（`GRANT/REVOKE … ON DOMAIN`、`SECURITY LABEL …
    /// ON DOMAIN`，第二十七片）。
    Domain,
    /// `OBJECT_FDW`（`GRANT/REVOKE … ON FOREIGN DATA WRAPPER`、`SECURITY
    /// LABEL …`，第二十七片）。
    Fdw,
    /// `OBJECT_FOREIGN_SERVER`（`GRANT/REVOKE … ON FOREIGN SERVER`、
    /// `SECURITY LABEL … ON SERVER`，第二十七片）。
    ForeignServer,
    /// `OBJECT_LANGUAGE`（`GRANT/REVOKE … ON LANGUAGE`、`SECURITY LABEL …
    /// ON LANGUAGE`，第二十七片）。
    Language,
    /// `OBJECT_LARGEOBJECT`（`GRANT/REVOKE … ON LARGE OBJECT n`、
    /// `SECURITY LABEL …`，第二十七片）。
    LargeObject,
    /// `OBJECT_PARAMETER_ACL`（`GRANT/REVOKE … ON PARAMETER`，第二十七片）。
    ParameterAcl,
    /// `OBJECT_TABLESPACE`（`GRANT/REVOKE … ON TABLESPACE`、`SECURITY LABEL
    /// … ON TABLESPACE`，第二十七片）。
    Tablespace,
    /// `OBJECT_ROLE`（`ALTER ROLE|USER|GROUP … RENAME TO`（`RenameStmt`）与
    /// `SECURITY LABEL … ON ROLE`，第二十七片）。
    Role,
    /// `OBJECT_POLICY`（`DROP POLICY … ON …`，第二十七片）。
    Policy,
    /// `OBJECT_EXTENSION`（`object_type_name` 臂——SECURITY LABEL/COMMENT/
    /// ALTER EXTENSION 的对象关键字，第二十七片；SECURITY LABEL 第三十六片
    /// 直译）。
    Extension,
    /// `OBJECT_PUBLICATION`（`object_type_name` 臂，第二十七片；SECURITY
    /// LABEL 第三十六片直译）。
    Publication,
    /// `OBJECT_SUBSCRIPTION`（`object_type_name` 臂，第二十七片；SECURITY
    /// LABEL 第三十六片直译）。
    Subscription,
    /// `OBJECT_STATISTIC_EXT`（`DROP STATISTICS` / `object_type_any_name`
    /// STATISTICS 臂，第二十八片；SECURITY LABEL 第三十六片直译）。
    StatisticExt,
    /// `OBJECT_FOREIGN_TABLE`（`ALTER|DROP FOREIGN TABLE`，第三十片；
    /// SECURITY LABEL / ALTER EXTENSION 第三十六片直译）。
    ForeignTable,
    /// `OBJECT_CONVERSION`（`ALTER CONVERSION …`（RENAME/SET SCHEMA/OWNER，
    /// 第三十片）；SECURITY LABEL / ALTER EXTENSION 第三十六片直译；
    /// `DROP CONVERSION` 桩臂仍经门拒绝）。
    Conversion,
    /// `OBJECT_DOMCONSTRAINT`（`ALTER DOMAIN … RENAME CONSTRAINT`，第三十片）。
    DomConstraint,
    /// `OBJECT_RULE`（`ALTER RULE … ON tbl RENAME TO`，第三十片；`DROP RULE
    /// … ON tbl` 第三十六片转正）。
    Rule,
    /// `OBJECT_ATTRIBUTE`（`ALTER TYPE … RENAME ATTRIBUTE`，第三十片）。
    Attribute,
}

/// PG `DropBehavior`（`DROP … [RESTRICT|CASCADE]`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DropBehavior {
    /// `DROP_RESTRICT`（默认）。
    #[default]
    Restrict,
    /// `DROP_CASCADE`。
    Cascade,
}

/// PG `DropStmt`（`DROP {TABLE|VIEW|INDEX|TYPE|DOMAIN|…} [IF EXISTS] name[, …]`）。
///
/// `objects` 的元素通常是 `Node::List`（`any_name` 的限定名 `String` 列表）或
/// 裸 `Node::String`（`name_list`）；`DROP TYPE`/`DROP DOMAIN` 的元素是
/// `Node::TypeName`（上游 `type_name_list`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropStmt {
    /// `removeType`。
    pub remove_type: ObjectType,
    /// `objects`（每个元素为 `Node::List`）。
    pub objects: Vec<Node>,
    /// `behavior`。
    pub behavior: DropBehavior,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
    /// `concurrent`（`DROP INDEX CONCURRENTLY`）。
    pub concurrent: bool,
}

/// PG `AlterTableType`（`AlterTableCmd.subtype`；ADD/DROP COLUMN、ALTER
/// COLUMN TYPE/DEFAULT/NOT NULL/EXPRESSION/STORAGE/COMPRESSION/OPTIONS、
/// ADD/VALIDATE/DROP CONSTRAINT、ATTACH/DETACH PARTITION、REPLICA IDENTITY、
/// TRIGGER/RULE/RLS 启停（第二十一片）、SET IDENTITY（第二十五片）与
/// 第三十二片补齐的 23 个剩余子命令变体）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterTableType {
    /// `AT_AddColumn`。
    #[default]
    AddColumn,
    /// `AT_DropColumn`。
    DropColumn,
    /// `AT_AlterColumnType`。
    AlterColumnType,
    /// `AT_ColumnDefault`（`SET DEFAULT` / `DROP DEFAULT`）。
    ColumnDefault,
    /// `AT_AddConstraint`。
    AddConstraint,
    /// `AT_SetNotNull`（`ALTER COLUMN … SET NOT NULL`）。
    SetNotNull,
    /// `AT_DropNotNull`（`ALTER COLUMN … DROP NOT NULL`）。
    DropNotNull,
    /// `AT_DropExpression`（`ALTER COLUMN … DROP EXPRESSION [IF EXISTS]`）。
    DropExpression,
    /// `AT_SetStorage`（`ALTER COLUMN … SET STORAGE <mode>`）。
    SetStorage,
    /// `AT_ValidateConstraint`（`VALIDATE CONSTRAINT name`）。
    ValidateConstraint,
    /// `AT_DropConstraint`（`DROP CONSTRAINT [IF EXISTS] name [CASCADE]`）。
    DropConstraint,
    /// `AT_AttachPartition`（`ATTACH PARTITION name [FOR VALUES …]`）。
    AttachPartition,
    /// `AT_DetachPartition`（`DETACH PARTITION name [CONCURRENTLY]`）。
    DetachPartition,
    /// `AT_DetachPartitionFinalize`（`DETACH PARTITION name FINALIZE`）。
    DetachPartitionFinalize,
    /// `AT_ReplicaIdentity`（`REPLICA IDENTITY …`；def = `ReplicaIdentityStmt`）。
    ReplicaIdentity,
    /// `AT_EnableTrig`。
    EnableTrig,
    /// `AT_EnableAlwaysTrig`。
    EnableAlwaysTrig,
    /// `AT_EnableReplicaTrig`。
    EnableReplicaTrig,
    /// `AT_EnableTrigAll`。
    EnableTrigAll,
    /// `AT_EnableTrigUser`。
    EnableTrigUser,
    /// `AT_DisableTrig`。
    DisableTrig,
    /// `AT_DisableTrigAll`。
    DisableTrigAll,
    /// `AT_DisableTrigUser`。
    DisableTrigUser,
    /// `AT_EnableRule`。
    EnableRule,
    /// `AT_EnableAlwaysRule`。
    EnableAlwaysRule,
    /// `AT_EnableReplicaRule`。
    EnableReplicaRule,
    /// `AT_DisableRule`。
    DisableRule,
    /// `AT_EnableRowSecurity`。
    EnableRowSecurity,
    /// `AT_DisableRowSecurity`。
    DisableRowSecurity,
    /// `AT_ForceRowSecurity`。
    ForceRowSecurity,
    /// `AT_NoForceRowSecurity`。
    NoForceRowSecurity,
    /// `AT_SetIdentity`（`ALTER [COLUMN] col RESTART…/SET …/SET GENERATED…`，
    /// 第二十五片；`def` 为 `alter_identity_column_option` 的 `DefElem` 列表）。
    SetIdentity,
    // ---- 第三十二片：剩余 ALTER TABLE 子命令（25 臂）----
    /// `AT_SetStatistics`（`ALTER COLUMN col SET STATISTICS n`）。
    SetStatistics,
    /// `AT_SetOptions`（`ALTER COLUMN col SET (reloptions)`）。
    SetOptions,
    /// `AT_ResetOptions`（`ALTER COLUMN col RESET (reloptions)`）。
    ResetOptions,
    /// `AT_SetCompression`（`ALTER COLUMN col SET COMPRESSION mode`）。
    SetCompression,
    /// `AT_AddIdentity`（`ALTER COLUMN col ADD GENERATED … AS IDENTITY`）。
    AddIdentity,
    /// `AT_DropIdentity`（`ALTER COLUMN col DROP IDENTITY [IF EXISTS]`）。
    DropIdentity,
    /// `AT_AlterColumnGenericOptions`（`ALTER COLUMN col OPTIONS (…)`）。
    AlterColumnGenericOptions,
    /// `AT_AlterConstraint`（`ALTER CONSTRAINT name ConstraintAttributeSpec`）。
    AlterConstraint,
    /// `AT_DropOids`（`SET WITHOUT OIDS`）。
    DropOids,
    /// `AT_ClusterOn`（`CLUSTER ON name`）。
    ClusterOn,
    /// `AT_DropCluster`（`SET WITHOUT CLUSTER`）。
    DropCluster,
    /// `AT_SetLogged`（`SET LOGGED`）。
    SetLogged,
    /// `AT_SetUnLogged`（`SET UNLOGGED`）。
    SetUnLogged,
    /// `AT_AddInherit`（`INHERIT parent`）。
    AddInherit,
    /// `AT_DropInherit`（`NO INHERIT parent`）。
    DropInherit,
    /// `AT_AddOf`（`OF type`）。
    AddOf,
    /// `AT_DropOf`（`NOT OF`）。
    DropOf,
    /// `AT_ChangeOwner`（`OWNER TO RoleSpec`）。
    ChangeOwner,
    /// `AT_SetAccessMethod`（`SET ACCESS METHOD name`）。
    SetAccessMethod,
    /// `AT_SetTableSpace`（`SET TABLESPACE name`）。
    SetTableSpace,
    /// `AT_SetRelOptions`（`SET (reloptions)`）。
    SetRelOptions,
    /// `AT_ResetRelOptions`（`RESET (reloptions)`）。
    ResetRelOptions,
    /// `AT_GenericOptions`（`OPTIONS (…)`）。
    GenericOptions,
}

/// PG `AlterTableCmd`（`ALTER TABLE` 的单个子命令）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableCmd {
    /// `subtype`。
    pub subtype: AlterTableType,
    /// `name`（ADD/DROP COLUMN 的列名）。
    pub name: Option<String>,
    /// `num`（列号形态；`SET STATISTICS` 的列号形态，其余恒 0）。
    pub num: i16,
    /// `newowner`（`OWNER TO` 的 `Node::RoleSpec`；其余恒 `Node::Empty`）。
    pub newowner: Box<Node>,
    /// `def`（ADD COLUMN 的 `ColumnDef`；DROP COLUMN 为 `Node::Empty`）。
    pub def: Box<Node>,
    /// `behavior`（`RESTRICT` / `CASCADE`）。
    pub behavior: DropBehavior,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
    /// `recurse`。
    pub recurse: bool,
}

/// PG `AlterTableStmt`（`ALTER {TABLE|INDEX|SEQUENCE|VIEW|MATERIALIZED VIEW|
/// FOREIGN TABLE} [IF EXISTS] name subcommands`；第三十二片起全部对象宿主
/// 的 `alter_table_cmds` 形态直译）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableStmt {
    /// `relation`。
    pub relation: RangeVar,
    /// `cmds`（`AlterTableCmd` 列表）。
    pub cmds: Vec<Node>,
    /// `objtype`（`Table`/`Index`/`Sequence`/`View`/`MatView`/`ForeignTable`/
    /// `Type`）。
    pub objtype: ObjectType,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `IntoClause`（`CREATE TABLE AS` 的目标；`SELECT INTO` 未支持）。
///
/// 支持 `[schema.]tbl [(col, …)]`；`WITH (…)`（表级 `OptWith`）直译，
/// `USING` / `ON COMMIT` / `TABLESPACE` 的剩余形态在辅助规则/动作里显式拒绝。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IntoClause {
    /// `rel`（目标表）。
    pub rel: RangeVar,
    /// `colNames`（列别名；元素为 `Node::String`）。
    pub col_names: Vec<Node>,
    /// `accessMethod`（`USING`；显式拒绝，恒 `None`）。
    pub access_method: Option<String>,
    /// `options`（`WITH (…)`；CTAS 表级 `OptWith` 与 MatView 的
    /// `opt_reloptions` 均已直译）。
    pub options: Vec<Node>,
    /// `onCommit`（`ON COMMIT`；显式拒绝，恒 `Noop`）。
    pub on_commit: OnCommitAction,
    /// `tableSpaceName`（`TABLESPACE`；显式拒绝，恒 `None`）。
    pub table_space_name: Option<String>,
    /// `viewQuery`（视图定义；`CREATE TABLE AS` 恒为空）。
    pub view_query: Box<Node>,
    /// `skipData`（`WITH NO DATA`）。
    pub skip_data: bool,
}

/// PG `CreateTableAsStmt`（`CREATE TABLE … AS SELECT`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTableAsStmt {
    /// `query`（`SelectStmt`）。
    pub query: Box<Node>,
    /// `into`（`IntoClause`）。
    pub into: Box<Node>,
    /// `objtype`（`OBJECT_TABLE`）。
    pub objtype: ObjectType,
    /// `is_select_into`（`SELECT INTO` 形态；本片恒 `false`）。
    pub is_select_into: bool,
    /// `if_not_exists`。
    pub if_not_exists: bool,
}

/// `NO_CHECK_OPTION`（`ViewStmt.with_check_option` 缺省）。
pub const NO_CHECK_OPTION: i32 = 0;
/// `LOCAL_CHECK_OPTION`（`WITH LOCAL CHECK OPTION`）。
pub const LOCAL_CHECK_OPTION: i32 = 1;
/// `CASCADED_CHECK_OPTION`（`WITH [CASCADED] CHECK OPTION`）。
pub const CASCADED_CHECK_OPTION: i32 = 2;

/// PG `ViewStmt`（`CREATE [OR REPLACE] [TEMP|UNLOGGED] [RECURSIVE] VIEW`）。
///
/// `RECURSIVE VIEW`（第二十三片）上游无标记——`makeRecursiveViewSelect`
/// 把递归形态改写成 `WITH RECURSIVE v (cols) AS query SELECT cols FROM v`
/// 塞进 `query`。本镜像照抄该改写（`query` 持有合成 SELECT），另加
/// `recursive` 布尔保留书写形态（受控偏差：上游 AST 无此字段，canonical
/// unparse 需要它还原 `CREATE RECURSIVE VIEW` 而不是合成的 WITH 文本），
/// 见 DEVIATIONS D-43。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewStmt {
    /// `view`（目标视图；`relpersistence` 取 `OptTemp`：`'p'/'t'/'u'`）。
    pub view: RangeVar,
    /// `aliases`（列别名；元素为 `Node::String`）。
    pub aliases: Vec<Node>,
    /// `query`（`SelectStmt`；`RECURSIVE VIEW` 形态为 `makeRecursiveViewSelect`
    /// 的合成产物）。
    pub query: Box<Node>,
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `options`（`WITH (…)` 的 `DefElem` 列表；`opt_reloptions` 第三十六
    /// 片直译）。
    pub options: Vec<Node>,
    /// `withCheckOption`（`ViewCheckOption` 判别值：`NO_CHECK_OPTION = 0`、
    /// `LOCAL_CHECK_OPTION = 1`、`CASCADED_CHECK_OPTION = 2`）。
    pub with_check_option: i32,
    /// `recursive`（`CREATE [OR REPLACE] RECURSIVE VIEW`；受控偏差，上游
    /// AST 无此字段——见上）。
    pub recursive: bool,
}

/// PG `RenameStmt`（`ALTER … RENAME TO` 全对象族，第三十片补齐）。
///
/// 字段分工与上游一致：关系类对象（TABLE/VIEW/INDEX/SEQUENCE/MATVIEW/
/// FOREIGN TABLE 及列/约束/触发器/RULE/POLICY 的宿主表）走 `relation`；
/// 非关系对象的名字走 `object`（`Node::String` 单名 / `Node::List`
/// 限定名 / `Node::ObjectWithArgs` 签名）；DATABASE/SCHEMA/TABLESPACE/
/// ROLE 走 `subname`（上游同）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RenameStmt {
    /// `renameType`。
    pub rename_type: ObjectType,
    /// `relationType`（列/属性重命名时为目标对象类型）。
    pub relation_type: ObjectType,
    /// `relation`（目标关系；非关系形态为默认零值）。
    pub relation: RangeVar,
    /// `object`（非关系对象名；关系形态为 `Node::Empty`）。
    pub object: Box<Node>,
    /// `subname`（旧名：列/约束/触发器/RULE/POLICY 旧名与
    /// DATABASE/SCHEMA/TABLESPACE/ROLE 旧名）。
    pub subname: Option<String>,
    /// `newname`。
    pub newname: String,
    /// `behavior`（`ALTER TYPE … RENAME ATTRIBUTE … [CASCADE|RESTRICT]`）。
    pub behavior: DropBehavior,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `AlterObjectSchemaStmt`（`ALTER … SET SCHEMA` 全对象族，第三十片）。
///
/// 字段分工同 [`RenameStmt`]：关系类对象走 `relation`（TABLE/SEQUENCE/
/// VIEW/MATVIEW/FOREIGN TABLE），其余对象名走 `object`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterObjectSchemaStmt {
    /// `objectType`。
    pub object_type: ObjectType,
    /// `relation`（目标关系；非关系形态为默认零值）。
    pub relation: RangeVar,
    /// `object`（非关系对象名；关系形态为 `Node::Empty`）。
    pub object: Box<Node>,
    /// `newschema`。
    pub newschema: String,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `AlterOwnerStmt`（`ALTER … OWNER TO` 全对象族，第三十片）。
///
/// 字段分工同 [`RenameStmt`]；`newowner` 为 `RoleSpec`（`OWNER TO` 目标，
/// 常规角色名形态）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterOwnerStmt {
    /// `objectType`。
    pub object_type: ObjectType,
    /// `relation`（目标关系；非关系形态为默认零值）。
    pub relation: RangeVar,
    /// `object`（非关系对象名；关系形态为 `Node::Empty`）。
    pub object: Box<Node>,
    /// `newowner`。
    pub newowner: RoleSpec,
}

/// CTE 体是否以表引用形式引用关系 `name`（自引用检测辅助）。
///
/// 第九片至第十六片用于拒绝递归 CTE 体（`WITH RECURSIVE` 下的自引用
/// `FROM x`）；第十七片起递归体已建模，解析器不再调用本函数，保留为
/// `pub` 辅助供下游分析阶段（引用检查/内联判断）使用。
/// 上游 `FETCH_ALL`（`long howMany` 的哨兵值，`FETCH/MOVE ALL`）。
pub const FETCH_ALL: i64 = i64::MAX;

/// `CURSOR_OPT_BINARY`（`DeclareCursorStmt.options` 位，`nodes.h`）。
pub const CURSOR_OPT_BINARY: i64 = 0x0001;
/// `CURSOR_OPT_SCROLL`（`SCROLL` 显式给出）。
pub const CURSOR_OPT_SCROLL: i64 = 0x0002;
/// `CURSOR_OPT_NO_SCROLL`（`NO SCROLL` 显式给出）。
pub const CURSOR_OPT_NO_SCROLL: i64 = 0x0004;
/// `CURSOR_OPT_INSENSITIVE`。
pub const CURSOR_OPT_INSENSITIVE: i64 = 0x0008;
/// `CURSOR_OPT_ASENSITIVE`。
pub const CURSOR_OPT_ASENSITIVE: i64 = 0x0010;
/// `CURSOR_OPT_HOLD`（`WITH HOLD`）。
pub const CURSOR_OPT_HOLD: i64 = 0x0020;
/// `CURSOR_OPT_FAST_PLAN`（上游 `DECLARE` 动作恒置位的规划器提示）。
pub const CURSOR_OPT_FAST_PLAN: i64 = 0x0100;

/// 上游 `lockdefs.h` 的 `LOCKMODE` 数值（`LockStmt.mode`）：
/// `AccessShareLock` = 1 … `AccessExclusiveLock` = 8，`NoLock` = 0。
pub const ACCESS_SHARE_LOCK: i32 = 1;
/// `RowShareLock`。
pub const ROW_SHARE_LOCK: i32 = 2;
/// `RowExclusiveLock`。
pub const ROW_EXCLUSIVE_LOCK: i32 = 3;
/// `ShareUpdateExclusiveLock`。
pub const SHARE_UPDATE_EXCLUSIVE_LOCK: i32 = 4;
/// `ShareLock`。
pub const SHARE_LOCK: i32 = 5;
/// `ShareRowExclusiveLock`。
pub const SHARE_ROW_EXCLUSIVE_LOCK: i32 = 6;
/// `ExclusiveLock`。
pub const EXCLUSIVE_LOCK: i32 = 7;
/// `AccessExclusiveLock`（`LOCK TABLE` 缺省模式）。
pub const ACCESS_EXCLUSIVE_LOCK: i32 = 8;

/// `PARTITION_STRATEGY_HASH`（`PartitionSpec`/`PartitionBoundSpec.strategy`，
/// `parsenodes.h`）。
pub const PARTITION_STRATEGY_HASH: char = 'h';
/// `PARTITION_STRATEGY_LIST`。
pub const PARTITION_STRATEGY_LIST: char = 'l';
/// `PARTITION_STRATEGY_RANGE`。
pub const PARTITION_STRATEGY_RANGE: char = 'r';

/// `REPLICA_IDENTITY_DEFAULT`（`ReplicaIdentityStmt.identity_type`，
/// `pg_class.h` 同字符集）。
pub const REPLICA_IDENTITY_DEFAULT: char = 'd';
/// `REPLICA_IDENTITY_NOTHING`。
pub const REPLICA_IDENTITY_NOTHING: char = 'n';
/// `REPLICA_IDENTITY_FULL`。
pub const REPLICA_IDENTITY_FULL: char = 'f';
/// `REPLICA_IDENTITY_INDEX`。
pub const REPLICA_IDENTITY_INDEX: char = 'i';

/// PG `TransactionStmtKind`（判别值与上游枚举顺序一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransactionStmtKind {
    /// `TRANS_STMT_BEGIN`（`BEGIN [WORK|TRANSACTION]`）。
    #[default]
    Begin,
    /// `TRANS_STMT_START`（`START TRANSACTION`；与 BEGIN 语义相同）。
    Start,
    /// `TRANS_STMT_COMMIT`（`COMMIT`/`END`/`ABORT` 不走本值）。
    Commit,
    /// `TRANS_STMT_ROLLBACK`（`ROLLBACK`/`ABORT`）。
    Rollback,
    /// `TRANS_STMT_SAVEPOINT`。
    Savepoint,
    /// `TRANS_STMT_RELEASE`。
    Release,
    /// `TRANS_STMT_ROLLBACK_TO`。
    RollbackTo,
    /// `TRANS_STMT_PREPARE`。
    Prepare,
    /// `TRANS_STMT_COMMIT_PREPARED`。
    CommitPrepared,
    /// `TRANS_STMT_ROLLBACK_PREPARED`。
    RollbackPrepared,
}

/// PG `TransactionStmt`（`BEGIN`/`START`/`COMMIT`/`ROLLBACK`/`SAVEPOINT` 族，
/// 第二十片；字段与上游 `parsenodes.h` 一一对应）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransactionStmt {
    /// `kind`。
    pub kind: TransactionStmtKind,
    /// `options`（`BEGIN`/`START`/`SET TRANSACTION` 的事务模式项；
    /// 元素为 [`Node::TransactionCmd`]）。
    pub options: Vec<Node>,
    /// `savepoint_name`（`SAVEPOINT`/`RELEASE`/`ROLLBACK TO`）。
    pub savepoint_name: Option<String>,
    /// `gid`（两阶段提交相关命令的全局事务 ID）。
    pub gid: Option<String>,
    /// `chain`（`AND CHAIN`）。
    pub chain: bool,
}

/// `transaction_mode_item` 产出的 `makeDefElem` 的专用镜像（受控偏差：
/// 上游 `TransactionStmt.options` 是 `DefElem` 列表，本镜像以类型化节点
/// 承载固定三种种类的模式项，见 DEVIATIONS D-41；字段与
/// `makeDefElem(defname, arg, @1)` 一一对应）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransactionCmd {
    /// `defname`（上游固定三选一：`transaction_isolation` /
    /// `transaction_read_only` / `transaction_deferrable`）。
    pub defname: String,
    /// `arg`（`transaction_isolation` 是 [`make_string_const`] 的 A_Const
    /// 字符串；另两个是 `makeIntConst(true/false, @1)` 的整数常量）。
    pub arg: Box<Node>,
    /// `location`（`makeDefElem` 的位置参数，`@1`）。
    pub location: i32,
}

/// PG `VariableSetKind`（判别值与上游枚举顺序一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VariableSetKind {
    /// `VAR_SET_VALUE`（`SET var = value`）。
    #[default]
    SetValue,
    /// `VAR_SET_DEFAULT`（`SET var TO DEFAULT`）。
    SetDefault,
    /// `VAR_SET_CURRENT`（`SET var FROM CURRENT`）。
    SetCurrent,
    /// `VAR_SET_MULTI`（`SET TRANSACTION …` / `SET SESSION CHARACTERISTICS …`）。
    SetMulti,
    /// `VAR_RESET`（`RESET var`）。
    Reset,
    /// `VAR_RESET_ALL`（`RESET ALL`）。
    ResetAll,
}

/// PG `VariableSetStmt`（`SET`/`RESET` 通用节点；上游 `VariableResetStmt`
/// 产出同一节点类型，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableSetStmt {
    /// `kind`。
    pub kind: VariableSetKind,
    /// `is_local`（`SET LOCAL`）。
    pub is_local: bool,
    /// `name`（要设置的变量名；`RESET ALL` 为 `None`）。
    pub name: Option<String>,
    /// `args`（`SET` 的值表达式列表，元素为 `Node::AConst`；
    /// `VAR_SET_MULTI` 下为事务模式项列表，元素为
    /// [`Node::TransactionCmd`]）。
    pub args: Vec<Node>,
}

/// PG `VariableShowStmt`（`SHOW name|ALL`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableShowStmt {
    /// `name`（`SHOW ALL` 为 `"all"`）。
    pub name: String,
}

/// PG `PrepareStmt`（`PREPARE name [(types)] AS stmt`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrepareStmt {
    /// `name`。
    pub name: String,
    /// `argtypes`（参数类型，元素为 `Node::TypeName`）。
    pub argtypes: Vec<Node>,
    /// `query`（被预备的语句）。
    pub query: Box<Node>,
}

/// PG `ExecuteStmt`（`EXECUTE name [(args)]`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExecuteStmt {
    /// `name`。
    pub name: String,
    /// `params`（实参表达式列表）。
    pub params: Vec<Node>,
}

/// PG `DeallocateStmt`（`DEALLOCATE [PREPARE] name|ALL`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeallocateStmt {
    /// `name`（`DEALLOCATE ALL` 为 `None`）。
    pub name: Option<String>,
}

/// PG `VacuumStmt`（`VACUUM`/`ANALYZE`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VacuumStmt {
    /// `options`（`DefElem` 列表：legacy `FULL`/`FREEZE`/`VERBOSE`/
    /// `ANALYZE` 与括号选项形态同形）。
    pub options: Vec<Node>,
    /// `rels`（`VacuumRelation` 列表；空 = 处理全部关系）。
    pub rels: Vec<Node>,
    /// `is_vacuumcmd`（`VACUUM` 为 `true`，`ANALYZE` 为 `false`）。
    pub is_vacuumcmd: bool,
}

/// PG `VacuumRelation`（`VACUUM/ANALYZE` 的单表项，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VacuumRelation {
    /// `relation`（表名）。
    pub relation: RangeVar,
    /// `oid`（解析期恒 `InvalidOid` = 0）。
    pub oid: u32,
    /// `va_cols`（列名列表，元素为 `Node::String`；空 = 全部列）。
    pub va_cols: Vec<Node>,
}

/// PG `ListenStmt`（`LISTEN channel`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListenStmt {
    /// `conditionname`。
    pub conditionname: String,
}

/// PG `NotifyStmt`（`NOTIFY channel [, payload]`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotifyStmt {
    /// `conditionname`。
    pub conditionname: String,
    /// `payload`（`NOTIFY c, 'payload'`；无载荷为 `None`）。
    pub payload: Option<String>,
}

/// PG `UnlistenStmt`（`UNLISTEN channel | * | ALL`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnlistenStmt {
    /// `conditionname`（`UNLISTEN ALL` 为 `None`，`UNLISTEN *` 为 `Some("*")`，
    /// 与上游一致）。
    pub conditionname: Option<String>,
}

/// PG `DiscardMode`（判别值与上游枚举顺序一致：ALL/PLANS/SEQUENCES/TEMP）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscardMode {
    /// `DISCARD_ALL`。
    #[default]
    All,
    /// `DISCARD_PLANS`。
    Plans,
    /// `DISCARD_SEQUENCES`。
    Sequences,
    /// `DISCARD_TEMP`（`TEMP`/`TEMPORARY` 同形）。
    Temp,
}

/// PG `DiscardStmt`（`DISCARD {ALL|PLANS|SEQUENCES|TEMP}`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscardStmt {
    /// `target`。
    pub target: DiscardMode,
}

/// PG `ClosePortalStmt`（`CLOSE cursor|ALL`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClosePortalStmt {
    /// `portalname`（`CLOSE ALL` 为 `None`，与上游一致）。
    pub portalname: Option<String>,
}

/// PG `FetchDirection`（判别值与上游枚举顺序一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FetchDirection {
    /// `FETCH_FORWARD`。
    #[default]
    Forward,
    /// `FETCH_BACKWARD`。
    Backward,
    /// `FETCH_ABSOLUTE`。
    Absolute,
    /// `FETCH_RELATIVE`。
    Relative,
}

/// PG `FetchStmt`（`FETCH`/`MOVE`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FetchStmt {
    /// `direction`。
    pub direction: FetchDirection,
    /// `howMany`（行数或位置；`FETCH ALL` 为 [`FETCH_ALL`]）。
    pub how_many: i64,
    /// `portalname`。
    pub portalname: String,
    /// `ismove`（`MOVE` 为 `true`）。
    pub ismove: bool,
}

/// PG `DeclareCursorStmt`（`DECLARE name [options] CURSOR [WITH HOLD] FOR
/// select`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeclareCursorStmt {
    /// `portalname`。
    pub portalname: String,
    /// `options`（`CURSOR_OPT_*` 位；上游 `DECLARE` 动作恒附加
    /// [`CURSOR_OPT_FAST_PLAN`]）。
    pub options: i32,
    /// `query`（`SelectStmt`）。
    pub query: Box<Node>,
}

/// PG `ExplainStmt`（`EXPLAIN [options] stmt`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExplainStmt {
    /// `query`（被解释的语句）。
    pub query: Box<Node>,
    /// `options`（`DefElem` 列表：legacy `ANALYZE`/`VERBOSE` 与括号选项
    /// 形态同形）。
    pub options: Vec<Node>,
}

/// PG `LockStmt`（`LOCK [TABLE] … IN … MODE [NOWAIT]`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LockStmt {
    /// `relations`（`RangeVar` 列表）。
    pub relations: Vec<Node>,
    /// `mode`（`lockdefs.h` 的 `LOCKMODE` 数值 1..=8；缺省
    /// [`ACCESS_EXCLUSIVE_LOCK`]）。
    pub mode: i32,
    /// `nowait`。
    pub nowait: bool,
}

/// PG `CreateSeqStmt`（`CREATE [TEMP] SEQUENCE …`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateSeqStmt {
    /// `sequence`（序列名；`relpersistence` `'p'/'t'/'u'`）。
    pub sequence: RangeVar,
    /// `options`（`DefElem` 列表，见 `SeqOptElem` 族）。
    pub options: Vec<Node>,
    /// `ownerId`（解析期恒 `InvalidOid` = 0）。
    pub owner_id: u32,
    /// `for_identity`（`CREATE SEQUENCE` 语法恒 `false`；IDENTITY 列的
    /// 序列不经过本语句）。
    pub for_identity: bool,
    /// `if_not_exists`（`IF NOT EXISTS`）。
    pub if_not_exists: bool,
}

/// PG `AlterSeqStmt`（`ALTER SEQUENCE …`，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterSeqStmt {
    /// `sequence`。
    pub sequence: RangeVar,
    /// `options`（`DefElem` 列表）。
    pub options: Vec<Node>,
    /// `for_identity`（`ALTER SEQUENCE` 语法恒 `false`）。
    pub for_identity: bool,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `CreateSchemaStmt`（`CREATE SCHEMA [IF NOT EXISTS] name [AUTHORIZATION
/// role]`，第二十片；内嵌子语句形态显式拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateSchemaStmt {
    /// `schemaname`（`AUTHORIZATION` 单独给出名字时为 `None`）。
    pub schemaname: Option<String>,
    /// `authrole`（`RoleSpec`；无 `AUTHORIZATION` 为 `Node::Empty`）。
    pub authrole: Box<Node>,
    /// `schemaElts`（内嵌子语句；本镜像显式拒绝非空形态，恒为空）。
    pub schema_elts: Vec<Node>,
    /// `if_not_exists`。
    pub if_not_exists: bool,
}

/// PG `DefElemAction`（判别值与上游枚举顺序一致）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DefElemAction {
    /// `DEFELEM_UNSPEC`。
    #[default]
    Unspec,
    /// `DEFELEM_SET`。
    Set,
    /// `DEFELEM_ADD`。
    Add,
    /// `DEFELEM_DROP`。
    Drop,
}

/// PG `DefElem`（`VACUUM`/`ANALYZE`/`EXPLAIN` 选项与序列选项，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefElem {
    /// `defnamespace`（本镜像恒 `None`）。
    pub defnamespace: Option<String>,
    /// `defname`。
    pub defname: String,
    /// `arg`（典型为 `Node::AConst` / `Node::String` / `Node::TypeName`；
    /// 无值为 `Node::Empty`，与上游 `NULL` 一致）。
    pub arg: Box<Node>,
    /// `defaction`。
    pub defaction: DefElemAction,
    /// `location`（`makeDefElem` 的位置参数）。
    pub location: i32,
}

/// PG `RoleSpecType`（判别值与上游枚举顺序一致：CSTRING/CURRENT_ROLE/
/// CURRENT_USER/SESSION_USER/PUBLIC）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoleSpecType {
    /// `ROLESPEC_CSTRING`（角色名为字符串）。
    #[default]
    Cstring,
    /// `ROLESPEC_CURRENT_ROLE`（`CURRENT_ROLE`）。
    CurrentRole,
    /// `ROLESPEC_CURRENT_USER`（`CURRENT_USER`/`USER`）。
    CurrentUser,
    /// `ROLESPEC_SESSION_USER`（`SESSION_USER`）。
    SessionUser,
    /// `ROLESPEC_PUBLIC`（`public`）。
    Public,
}

/// PG `RoleSpec`（角色名或特殊值，第二十片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoleSpec {
    /// `roletype`。
    pub roletype: RoleSpecType,
    /// `rolename`（仅 [`RoleSpecType::Cstring`] 有效）。
    pub rolename: Option<String>,
    /// `location`（上游仅用于报错定位）。
    pub location: i32,
}

/// PG `FunctionParameterMode`（`parsenodes.h`，第二十四片）。
///
/// 判别值编码与上游字符常量一致（`'i'`/`'o'`/`'b'`/`'v'`/`'t'`/`'d'`），
/// 供 `arg_class` 经既有 `<ival>` 通道传递（不新增 union 成员，D-42 口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FunctionParameterMode {
    /// `FUNC_PARAM_IN = 'i'`。
    In,
    /// `FUNC_PARAM_OUT = 'o'`。
    Out,
    /// `FUNC_PARAM_INOUT = 'b'`（`INOUT` 与 `IN OUT` 同值）。
    InOut,
    /// `FUNC_PARAM_VARIADIC = 'v'`。
    Variadic,
    /// `FUNC_PARAM_TABLE = 't'`（`RETURNS TABLE (…)` 列）。
    Table,
    /// `FUNC_PARAM_DEFAULT = 'd'`（未显式写模式时的缺省值）。
    #[default]
    Default,
}

impl FunctionParameterMode {
    /// 上游字符码（供 `<ival>` 通道）。
    pub fn code(self) -> i64 {
        match self {
            FunctionParameterMode::In => b'i' as i64,
            FunctionParameterMode::Out => b'o' as i64,
            FunctionParameterMode::InOut => b'b' as i64,
            FunctionParameterMode::Variadic => b'v' as i64,
            FunctionParameterMode::Table => b't' as i64,
            FunctionParameterMode::Default => b'd' as i64,
        }
    }

    /// 字符码 → 枚举。
    pub fn from_code(code: i64) -> Self {
        match code as u8 {
            b'i' => FunctionParameterMode::In,
            b'o' => FunctionParameterMode::Out,
            b'b' => FunctionParameterMode::InOut,
            b'v' => FunctionParameterMode::Variadic,
            b't' => FunctionParameterMode::Table,
            _ => FunctionParameterMode::Default,
        }
    }
}

/// PG `FunctionParameter`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionParameter {
    /// `name`（可选参数名）。
    pub name: Option<String>,
    /// `argType`。
    pub arg_type: TypeName,
    /// `mode`（IN/OUT/INOUT/VARIADIC/TABLE/DEFAULT）。
    pub mode: FunctionParameterMode,
    /// `defexpr`（`DEFAULT expr` / `= expr`；无则为 `Node::Empty`）。
    pub defexpr: Box<Node>,
}

/// PG `ObjectWithArgs`（`parsenodes.h`，第二十四片）。
///
/// 统一承载 `function_with_argtypes`、`aggregate_with_argtypes` 与
/// `operator_with_argtypes`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectWithArgs {
    /// `objname`（限定名 `Node::String` 列表）。
    pub objname: Vec<Node>,
    /// `objargs`（类型名 `Node::TypeName` 列表；`oper_argtypes` 的 `NONE` 为
    /// `Node::Empty`；`function_with_argtypes` / `aggregate_with_argtypes` 由
    /// `extractArgTypes` 提取非 OUT/TABLE 参数类型）。
    pub objargs: Vec<Node>,
    /// `objfuncargs`（完整 `Node::FunctionParameter` 列表；operator 形态为空）。
    pub objfuncargs: Vec<Node>,
    /// `args_unspecified`（省略参数括号的 `DROP/ALTER FUNCTION name` 形态）。
    pub args_unspecified: bool,
}

/// PG `CreateFunctionStmt`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateFunctionStmt {
    /// `is_procedure`（`CREATE PROCEDURE` 为 `true`）。
    pub is_procedure: bool,
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `funcname`（限定名 `Node::String` 列表）。
    pub funcname: Vec<Node>,
    /// `parameters`（`Node::FunctionParameter` 列表；`RETURNS TABLE` 形态把
    /// TABLE 列追加在末尾，mode 为 `Table`）。
    pub parameters: Vec<Node>,
    /// `returnType`（过程或无 RETURNS 形态为 `None`；`RETURNS TABLE` 形态由
    /// `TableFuncTypeName` 推导且 `location` 锚在 `TABLE`）。
    pub return_type: Option<TypeName>,
    /// `options`（`Node::DefElem` 列表，按书写顺序）。
    pub options: Vec<Node>,
    /// `sql_body`（无 SQL 标准体为 `Node::Empty`；`RETURN expr` 为
    /// `Node::ReturnStmt`；`BEGIN ATOMIC … END` 为单元素外层列表
    /// `Node::List([Node::List(stmts)])`，严格镜像上游）。
    pub sql_body: Box<Node>,
}

/// PG `ReturnStmt`（`parsenodes.h`，SQL 标准函数体 `RETURN expr`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReturnStmt {
    /// `returnval`。
    pub returnval: Box<Node>,
}

/// PG `AlterFunctionStmt`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterFunctionStmt {
    /// `objtype`（`Function` / `Procedure` / `Routine`）。
    pub objtype: ObjectType,
    /// `func`（目标签名）。
    pub func: ObjectWithArgs,
    /// `actions`（`Node::DefElem` 列表，按书写顺序）。
    pub actions: Vec<Node>,
}

/// PG `DefineStmt`（`parsenodes.h`，第二十四片支持 `CREATE [OR REPLACE]
/// AGGREGATE` 新旧语法与 `CREATE OPERATOR`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefineStmt {
    /// `kind`（`Aggregate` / `Operator`）。
    pub kind: ObjectType,
    /// `oldstyle`（旧式 `CREATE AGGREGATE name (basetype = …)` 为 `true`）。
    pub oldstyle: bool,
    /// `defnames`（聚合名或运算符名 `Node::String` 列表）。
    pub defnames: Vec<Node>,
    /// `args`（新式 AGGREGATE 为二元列表 `[Node::List(params),
    /// AConst(ndirectargs)]`；旧式与 OPERATOR 为空）。
    pub args: Vec<Node>,
    /// `definition`（`Node::DefElem` 列表）。
    pub definition: Vec<Node>,
    /// `if_not_exists`（聚合/操作符形态恒 `false`）。
    pub if_not_exists: bool,
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
}

/// PG `AlterOperatorStmt`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterOperatorStmt {
    /// `opername`（`operator_with_argtypes`）。
    pub opername: ObjectWithArgs,
    /// `options`（`Node::DefElem` 列表，`= NONE` 时 `arg = Node::Empty`）。
    pub options: Vec<Node>,
}

/// PG `CoercionContext`（`primnodes.h`，`CREATE CAST` 上下文，第二十四片）。
///
/// 判别值序与上游一致（0..=3），经 `cast_context` `<ival>` 通道传递。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoercionContext {
    /// `COERCION_IMPLICIT = 0`（`AS IMPLICIT`）。
    Implicit,
    /// `COERCION_ASSIGNMENT = 1`（`AS ASSIGNMENT`）。
    Assignment,
    /// `COERCION_PLPGSQL = 2`（PL/pgSQL 内部态，gram.y 不产出）。
    Plpgsql,
    /// `COERCION_EXPLICIT = 3`（缺省显式转换）。
    #[default]
    Explicit,
}

impl CoercionContext {
    /// 上游枚举数值。
    pub fn code(self) -> i64 {
        match self {
            CoercionContext::Implicit => 0,
            CoercionContext::Assignment => 1,
            CoercionContext::Plpgsql => 2,
            CoercionContext::Explicit => 3,
        }
    }

    /// 数值 → 枚举。
    pub fn from_code(code: i64) -> Self {
        match code {
            0 => CoercionContext::Implicit,
            1 => CoercionContext::Assignment,
            2 => CoercionContext::Plpgsql,
            _ => CoercionContext::Explicit,
        }
    }
}

/// PG `CreateCastStmt`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateCastStmt {
    /// `sourcetype`。
    pub sourcetype: TypeName,
    /// `targettype`。
    pub targettype: TypeName,
    /// `func`（`WITH FUNCTION` 形态非空，`WITHOUT FUNCTION` / `WITH INOUT` 为 `None`）。
    pub func: Option<ObjectWithArgs>,
    /// `context`。
    pub context: CoercionContext,
    /// `inout`（`WITH INOUT` 形态为 `true`）。
    pub inout: bool,
}

/// PG `CreateTransformStmt`（`parsenodes.h`，第二十四片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTransformStmt {
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `type_name`。
    pub type_name: TypeName,
    /// `lang`。
    pub lang: String,
    /// `fromsql`（`FROM SQL WITH FUNCTION …`）。
    pub fromsql: Option<ObjectWithArgs>,
    /// `tosql`（`TO SQL WITH FUNCTION …`）。
    pub tosql: Option<ObjectWithArgs>,
}

/// PG `CompositeTypeStmt`（`parsenodes.h`，第二十五片：
/// `CREATE TYPE name AS (coldef, …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompositeTypeStmt {
    /// `typevar`（`makeRangeVarFromAnyName`；上游 `makeNode` 零初始化，
    /// `inh` 保持 `false`——与 `makeRangeVar` 的 `true` 不同）。
    pub typevar: RangeVar,
    /// `coldeflist`（`OptTableFuncElementList` → `Node::ColumnDef` 列表）。
    pub coldeflist: Vec<Node>,
}

/// PG `CreateEnumStmt`（`parsenodes.h`，第二十五片：
/// `CREATE TYPE name AS ENUM (label, …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateEnumStmt {
    /// `typeName`（`any_name` → `Node::String` 列表）。
    pub type_name: Vec<Node>,
    /// `vals`（`opt_enum_val_list` → `Node::String` 列表）。
    pub vals: Vec<Node>,
}

/// PG `CreateRangeStmt`（`parsenodes.h`，第二十五片：
/// `CREATE TYPE name AS RANGE (param = …, …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateRangeStmt {
    /// `typeName`（`any_name` → `Node::String` 列表）。
    pub type_name: Vec<Node>,
    /// `params`（`definition` → `Node::DefElem` 列表）。
    pub params: Vec<Node>,
}

/// PG `AlterEnumStmt`（`parsenodes.h`，第二十五片：
/// `ALTER TYPE … ADD VALUE [BEFORE|AFTER …] | RENAME VALUE … TO …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterEnumStmt {
    /// `typeName`（`any_name` → `Node::String` 列表）。
    pub type_name: Vec<Node>,
    /// `oldVal`（`RENAME VALUE old TO new` 形态非空）。
    pub old_val: Option<String>,
    /// `newVal`。
    pub new_val: String,
    /// `newValNeighbor`（`BEFORE|AFTER neighbor` 形态非空）。
    pub new_val_neighbor: Option<String>,
    /// `newValIsAfter`（缺省 `ADD VALUE` / `AFTER` 为 `true`，`BEFORE` 为 `false`）。
    pub new_val_is_after: bool,
    /// `skipIfNewValExists`（`IF NOT EXISTS`）。
    pub skip_if_new_val_exists: bool,
}

/// PG `AmType`（`CreateAmStmt.amtype`；字符码与上游 `AMTYPE_*` 一致，
/// 经既有 `<ival>` 通道传递（`%type <chr>` 改指 `<ival>`，D-42 口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AmType {
    /// `AMTYPE_INDEX = 'i'`（`TYPE INDEX`）。
    Index,
    /// `AMTYPE_TABLE = 't'`（`TYPE TABLE`）。
    #[default]
    Table,
}

impl AmType {
    /// 上游字符码（供 `<ival>` 通道）。
    pub fn code(self) -> i64 {
        match self {
            AmType::Index => b'i' as i64,
            AmType::Table => b't' as i64,
        }
    }

    /// 字符码 → 枚举。
    pub fn from_code(code: i64) -> Self {
        match code as u8 {
            b'i' => AmType::Index,
            _ => AmType::Table,
        }
    }
}

/// PG `CreateAmStmt`（`parsenodes.h`，第二十五片：
/// `CREATE ACCESS METHOD name TYPE {INDEX|TABLE} HANDLER handler_name`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateAmStmt {
    /// `amname`。
    pub amname: String,
    /// `handler_name`（`handler_name` → `Node::String` 列表）。
    pub handler_name: Vec<Node>,
    /// `amtype`（`AmType`）。
    pub amtype: AmType,
}

/// PG `OpClassItemKind`（`CreateOpClassItem.itemtype`；判别值与上游
/// `OPCLASS_ITEM_*` 一致（1..=3），经既有 `<node>` 通道承载整个节点）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpClassItemKind {
    /// `OPCLASS_ITEM_OPERATOR = 1`。
    #[default]
    Operator,
    /// `OPCLASS_ITEM_FUNCTION = 2`。
    Function,
    /// `OPCLASS_ITEM_STORAGETYPE = 3`。
    StorageType,
}

impl OpClassItemKind {
    /// 上游枚举数值。
    pub fn code(self) -> i64 {
        match self {
            OpClassItemKind::Operator => 1,
            OpClassItemKind::Function => 2,
            OpClassItemKind::StorageType => 3,
        }
    }
}

/// PG `CreateOpClassItem`（`parsenodes.h`，第二十五片：opclass/family 的
/// 单个 OPERATOR / FUNCTION / STORAGE 成员）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateOpClassItem {
    /// `itemtype`。
    pub itemtype: OpClassItemKind,
    /// `name`（OPERATOR / FUNCTION 的 `ObjectWithArgs`；STORAGE 为 `None`）。
    pub name: Option<ObjectWithArgs>,
    /// `number`（strategy 号）。
    pub number: i64,
    /// `order_family`（`FOR ORDER BY any_name` → `Node::String` 列表；
    /// `FOR SEARCH` 与缺省同为空——上游两形态都置 `NIL`，AST 不可区分）。
    pub order_family: Vec<Node>,
    /// `class_args`（`FUNCTION n (type, …)` / opclass_drop 形态的类型列表）。
    pub class_args: Vec<Node>,
    /// `storedtype`（`STORAGE Typename` 形态非空）。
    pub storedtype: Option<TypeName>,
}

/// PG `CreateOpClassStmt`（`parsenodes.h`，第二十五片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateOpClassStmt {
    /// `opclassname`（`any_name` → `Node::String` 列表）。
    pub opclass_name: Vec<Node>,
    /// `isDefault`（`DEFAULT`）。
    pub is_default: bool,
    /// `datatype`（`FOR TYPE Typename`）。
    pub datatype: TypeName,
    /// `amname`（`USING name`）。
    pub amname: String,
    /// `opfamilyname`（`FAMILY any_name`；无则空）。
    pub opfamily_name: Vec<Node>,
    /// `items`（`opclass_item_list` → `Node::CreateOpClassItem` 列表）。
    pub items: Vec<Node>,
}

/// PG `CreateOpFamilyStmt`（`parsenodes.h`，第二十五片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateOpFamilyStmt {
    /// `opfamilyname`。
    pub opfamily_name: Vec<Node>,
    /// `amname`。
    pub amname: String,
}

/// PG `AlterOpFamilyStmt`（`parsenodes.h`，第二十五片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterOpFamilyStmt {
    /// `opfamilyname`。
    pub opfamily_name: Vec<Node>,
    /// `amname`。
    pub amname: String,
    /// `isDrop`（`DROP` 为 `true`，`ADD` 为 `false`）。
    pub is_drop: bool,
    /// `items`（`opclass_item_list` / `opclass_drop_list`）。
    pub items: Vec<Node>,
}

/// PG `AlterTsConfigKind`（`AlterTSConfigurationStmt.kind`；判别值与上游
/// `ALTER_TSCONFIG_*` 一致（1..=5））。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterTsConfigKind {
    /// `ALTER_TSCONFIG_ADD_MAPPING = 1`（`ADD MAPPING FOR … WITH …`）。
    #[default]
    AddMapping,
    /// `ALTER_TSCONFIG_ALTER_MAPPING_FOR_TOKEN = 2`（`ALTER MAPPING FOR … WITH …`）。
    AlterMappingForToken,
    /// `ALTER_TSCONFIG_REPLACE_DICT = 3`（`ALTER MAPPING REPLACE old WITH new`）。
    ReplaceDict,
    /// `ALTER_TSCONFIG_REPLACE_DICT_FOR_TOKEN = 4`（`ALTER MAPPING FOR … REPLACE … WITH …`）。
    ReplaceDictForToken,
    /// `ALTER_TSCONFIG_DROP_MAPPING = 5`（`DROP MAPPING [IF EXISTS] FOR …`）。
    DropMapping,
}

impl AlterTsConfigKind {
    /// 上游枚举数值。
    pub fn code(self) -> i64 {
        match self {
            AlterTsConfigKind::AddMapping => 1,
            AlterTsConfigKind::AlterMappingForToken => 2,
            AlterTsConfigKind::ReplaceDict => 3,
            AlterTsConfigKind::ReplaceDictForToken => 4,
            AlterTsConfigKind::DropMapping => 5,
        }
    }
}

/// PG `AlterTSDictionaryStmt`（`parsenodes.h`，第二十五片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTSDictionaryStmt {
    /// `dictname`（`any_name` → `Node::String` 列表）。
    pub dictname: Vec<Node>,
    /// `options`（`definition` → `Node::DefElem` 列表）。
    pub options: Vec<Node>,
}

/// PG `AlterTSConfigurationStmt`（`parsenodes.h`，第二十五片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTSConfigurationStmt {
    /// `kind`。
    pub kind: AlterTsConfigKind,
    /// `cfgname`。
    pub cfgname: Vec<Node>,
    /// `tokentype`（`FOR name_list`；`REPLACE dict` 无 FOR 形态为空）。
    pub tokentype: Vec<Node>,
    /// `dicts`（`WITH dicts` / `REPLACE old WITH new` 的二元列表）。
    pub dicts: Vec<Node>,
    /// `override`（`ALTER MAPPING FOR` 形态为 `true`）。
    pub override_: bool,
    /// `replace`（`REPLACE … WITH …` 形态为 `true`）。
    pub replace: bool,
    /// `missing_ok`（`DROP MAPPING IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `AlterCollationStmt`（`parsenodes.h`，第二十五片：
/// `ALTER COLLATION name REFRESH VERSION`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterCollationStmt {
    /// `collname`（`any_name` → `Node::String` 列表）。
    pub collname: Vec<Node>,
}

/// PG `CreateTrigStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十六片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTrigStmt {
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `isconstraint`（`CONSTRAINT TRIGGER` 形态）。
    pub isconstraint: bool,
    /// `trigname`。
    pub trigname: String,
    /// `relation`（触发器所在关系）。
    pub relation: RangeVar,
    /// `funcname`（触发函数限定名，`Node::String` 列表）。
    pub funcname: Vec<Node>,
    /// `args`（触发函数实参，`makeString` 列表：Iconst 的十进制串 /
    /// FCONST / Sconst / ColLabel 同为 `Node::String`）。
    pub args: Vec<Node>,
    /// `row`（`FOR [EACH] ROW` = true / `FOR [EACH] STATEMENT` 或缺省 = false；
    /// 上游缺省 STATEMENT，AST 与显式 STATEMENT 同形）。
    pub row: bool,
    /// `timing`（`TRIGGER_TYPE_{BEFORE|AFTER|INSTEAD}` 位标志）。
    pub timing: i32,
    /// `events`（`TRIGGER_TYPE_{INSERT|DELETE|UPDATE|TRUNCATE}` 位或）。
    pub events: i32,
    /// `columns`（`UPDATE OF col[, …]` 的列名；其余事件为空）。
    pub columns: Vec<Node>,
    /// `whenClause`（`WHEN (expr)`；无则 `Node::Empty`）。
    pub when_clause: Box<Node>,
    /// `transitionRels`（`REFERENCING` 转换关系，`TriggerTransition` 列表；
    /// 约束触发器恒空）。
    pub transition_rels: Vec<Node>,
    /// `deferrable`（约束触发器 `[NOT] DEFERRABLE`）。
    pub deferrable: bool,
    /// `initdeferred`（约束触发器 `INITIALLY {IMMEDIATE|DEFERRED}`）。
    pub initdeferred: bool,
    /// `constrrel`（约束触发器 `FROM opposite_relation`；无则 `Node::Empty`）。
    pub constrrel: Box<Node>,
}

/// PG `TriggerTransition`（`parsenodes.h` REL_16_16，第二十六片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerTransition {
    /// `name`（`TransitionRelName`）。
    pub name: String,
    /// `isNew`（`NEW` / `OLD`）。
    pub is_new: bool,
    /// `isTable`（`TABLE` / `ROW`；上游两个关键字都必须显式拼写）。
    pub is_table: bool,
}

/// PG `RuleStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十六片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleStmt {
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `relation`（规则所属关系）。
    pub relation: RangeVar,
    /// `rulename`。
    pub rulename: String,
    /// `event`（`CMD_*`；`ON {SELECT|UPDATE|DELETE|INSERT}`）。
    pub event: CmdType,
    /// `instead`（`DO INSTEAD` = true；`DO ALSO` 与缺省 = false——上游同形，
    /// canonical 取短形 `DO`）。
    pub instead: bool,
    /// `whereClause`（`WHERE expr`；无则 `Node::Empty`）。
    pub where_clause: Box<Node>,
    /// `actions`（`DO NOTHING` → 空；单语句 → 单元素；`(a; b)` → 多元素；
    /// 空语句（`;` 之间）按上游丢弃）。
    pub actions: Vec<Node>,
}

/// PG `CreateEventTrigStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十六片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateEventTrigStmt {
    /// `trigname`。
    pub trigname: String,
    /// `eventname`（`ON <ColLabel>`）。
    pub eventname: String,
    /// `whenclause`（`WHEN tag IN (…) [AND …]` 的 `DefElem` 列表；
    /// `DefElem.arg` 为 `Node::List`（SCONST 字符串列表），无 WHEN 则空）。
    pub whenclause: Vec<Node>,
    /// `funcname`（`EXECUTE FUNCTION|PROCEDURE <func>`，限定名列表；
    /// 参数表恒为空 `()`，上游同）。
    pub funcname: Vec<Node>,
}

/// PG `AlterEventTrigStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十六片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterEventTrigStmt {
    /// `trigname`。
    pub trigname: String,
    /// `tgenabled`（`pg_trigger.h` 字符码：'O'/'R'/'D'/'A'，见
    /// [`TRIGGER_FIRES_ON_ORIGIN`] 等常量）。
    pub tgenabled: i64,
}

/// PG `AlterObjectDependsStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十六片；
/// 本片只译 `ALTER TRIGGER … [NO] DEPENDS ON EXTENSION …` 形态，FUNCTION/
/// PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX 仍为桩）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterObjectDependsStmt {
    /// `objectType`（仅 [`ObjectType::Trigger`] 被构造）。
    pub object_type: ObjectType,
    /// `relation`（`ON qualified_name`；无则 `Node::Empty`）。
    pub relation: Box<Node>,
    /// `object`（触发器名 `list_make1(makeString(name))`）。
    pub object: Box<Node>,
    /// `extname`（扩展名）。
    pub extname: String,
    /// `remove`（`NO DEPENDS ON` = true）。
    pub remove: bool,
}

/// PG `RoleStmtType`（`CreateRoleStmt.stmt_type`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoleStmtType {
    /// `ROLESTMT_ROLE`（`CREATE ROLE`）。
    #[default]
    Role,
    /// `ROLESTMT_USER`（`CREATE USER`）。
    User,
    /// `ROLESTMT_GROUP`（`CREATE GROUP`）。
    Group,
}

/// PG `GrantTargetType`（`GrantStmt.targtype` / `PrivTarget.targtype`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GrantTargetType {
    /// `ACL_TARGET_OBJECT`（具名对象列表）。
    #[default]
    Object,
    /// `ACL_TARGET_ALL_IN_SCHEMA`（`ALL … IN SCHEMA`）。
    AllInSchema,
    /// `ACL_TARGET_DEFAULTS`（`ALTER DEFAULT PRIVILEGES`）。
    Defaults,
}

/// PG `CreateRoleStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateRoleStmt {
    /// `stmt_type`（`ROLE`/`USER`/`GROUP`）。
    pub stmt_type: RoleStmtType,
    /// `role`（角色名；`RoleId` 展开后的裸名字）。
    pub role: String,
    /// `options`（`OptRoleList`，`DefElem` 列表，书写顺序保留）。
    pub options: Vec<Node>,
}

/// PG `AlterRoleStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterRoleStmt {
    /// `role`。
    pub role: RoleSpec,
    /// `action`（+1 = 选项形态；`ALTER GROUP ADD/DROP USER` 的 -1 未译）。
    pub action: i32,
    /// `options`（`AlterOptRoleList`，`DefElem` 列表，书写顺序保留）。
    pub options: Vec<Node>,
}

/// PG `AlterRoleSetStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterRoleSetStmt {
    /// `role`（`ALTER ROLE ALL …` 为 `None`，上游 NULL）。
    pub role: Option<Box<RoleSpec>>,
    /// `database`（`IN DATABASE db`；无则 `None`，上游 NULL）。
    pub database: Option<String>,
    /// `setstmt`（`SetResetClause` 产物，恒 `Node::VariableSetStmt`）。
    pub setstmt: Box<Node>,
}

/// PG `GrantStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片；
/// `ALTER DEFAULT PRIVILEGES` 的 `DefACLAction` 同产出本节点，此时
/// `targtype = ACL_TARGET_DEFAULTS`、`objects = NIL`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantStmt {
    /// `is_grant`（`GRANT` = true / `REVOKE` = false）。
    pub is_grant: bool,
    /// `targtype`。
    pub targtype: GrantTargetType,
    /// `objtype`。
    pub objtype: ObjectType,
    /// `objects`（`PrivTarget.objs`；`ACL_TARGET_DEFAULTS` 恒空）。
    pub objects: Vec<Node>,
    /// `privileges`（`AccessPriv` 列表；`ALL [PRIVILEGES]`（无列清单）恒空，
    /// 上游 NIL）。
    pub privileges: Vec<Node>,
    /// `grantees`（`RoleSpec` 列表）。
    pub grantees: Vec<Node>,
    /// `grant_option`（`WITH GRANT OPTION` / `REVOKE GRANT OPTION FOR`）。
    pub grant_option: bool,
    /// `grantor`（`GRANTED BY …`；无则 `Node::Empty`，上游 NULL）。
    pub grantor: Box<Node>,
    /// `behavior`（仅 REVOKE 带 `opt_drop_behavior`）。
    pub behavior: DropBehavior,
}

/// PG `GrantRoleStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片；
/// `REVOKE role FROM role` 上游同产出本节点）。注意上游 `granted_roles`
/// 接的是 `privilege_list` 产物（元素为 `AccessPriv`，角色名在 `priv_name`），
/// `grantee_roles` 才是 `RoleSpec` 列表——镜像照录。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantRoleStmt {
    /// `is_grant`（`GRANT` = true / `REVOKE` = false）。
    pub is_grant: bool,
    /// `granted_roles`（上游 `privilege_list` 直传：元素 `Node::AccessPriv`）。
    pub granted_roles: Vec<Node>,
    /// `grantee_roles`（`RoleSpec` 列表）。
    pub grantee_roles: Vec<Node>,
    /// `opt`（`WITH opt[, …]` / `REVOKE <opt> OPTION FOR` 的 `DefElem` 列表；
    /// 值为布尔 A_Const：`OPTION|TRUE` = true、`FALSE` = false）。
    pub opt: Vec<Node>,
    /// `grantor`（`GRANTED BY …`；无则 `Node::Empty`，上游 NULL）。
    pub grantor: Box<Node>,
    /// `behavior`（仅 REVOKE）。
    pub behavior: DropBehavior,
}

/// PG `AccessPriv`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessPriv {
    /// `priv_name`（`ALL '(' cols ')'` 形态为 `None`，上游 NULL；
    /// `ALTER SYSTEM` 权限为 `"alter system"`）。
    pub priv_name: Option<String>,
    /// `cols`（列清单 `Node::String` 列表；无则空）。
    pub cols: Vec<Node>,
}

/// PG `PrivTarget`（`gram.y` 语法内部产物，`palloc(PrivTarget)` 镜像，
/// 第二十七片；仅作 `privilege_target` → `GrantStmt` 的帧内三元组承载）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrivTarget {
    /// `targtype`。
    pub targtype: GrantTargetType,
    /// `objtype`。
    pub objtype: ObjectType,
    /// `objs`。
    pub objs: Vec<Node>,
}

/// PG `AlterDefaultPrivilegesStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterDefaultPrivilegesStmt {
    /// `options`（`DefACLOptionList`：`IN SCHEMA`/`FOR ROLE` 的 `DefElem`
    /// 列表，书写顺序保留）。
    pub options: Vec<Node>,
    /// `action`（`DefACLAction` 产物，恒 `Node::GrantStmt` 且
    /// `targtype = ACL_TARGET_DEFAULTS`）。
    pub action: Box<Node>,
}

/// PG `CreatePolicyStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreatePolicyStmt {
    /// `policy_name`。
    pub policy_name: String,
    /// `table`。
    pub table: RangeVar,
    /// `cmd_name`（`FOR {ALL|SELECT|INSERT|UPDATE|DELETE}`；缺省 `"all"`）。
    pub cmd_name: String,
    /// `permissive`（`AS PERMISSIVE` 与缺省 = true / `AS RESTRICTIVE` =
    /// false——同 AST 取短形）。
    pub permissive: bool,
    /// `roles`（`TO role_list`；缺省 `[RoleSpec{PUBLIC, -1}]`，上游同）。
    pub roles: Vec<Node>,
    /// `qual`（`USING (expr)`；无则 `Node::Empty`）。
    pub qual: Box<Node>,
    /// `with_check`（`WITH CHECK (expr)`；无则 `Node::Empty`）。
    pub with_check: Box<Node>,
}

/// PG `AlterPolicyStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterPolicyStmt {
    /// `policy_name`。
    pub policy_name: String,
    /// `table`。
    pub table: RangeVar,
    /// `roles`（`TO role_list`；无则空，上游 NULL）。
    pub roles: Vec<Node>,
    /// `qual`（`USING (expr)`；无则 `Node::Empty`）。
    pub qual: Box<Node>,
    /// `with_check`（`WITH CHECK (expr)`；无则 `Node::Empty`）。
    pub with_check: Box<Node>,
}

/// PG `SecLabelStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十七片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SecLabelStmt {
    /// `provider`（`FOR provider`；无则 `None`，上游 NULL）。
    pub provider: Option<String>,
    /// `objtype`。
    pub objtype: ObjectType,
    /// `object`（any_name → `Node::List(String)`、裸名 → `Node::String`、
    /// TYPE/DOMAIN → `Node::TypeName`、函数族 → `Node::ObjectWithArgs`、
    /// LARGE OBJECT → 数值 `Node::AConst`；上游同形）。
    pub object: Box<Node>,
    /// `label`（`IS 'label'`；`IS NULL` 为 `None`，上游 NULL）。
    pub label: Option<String>,
}

// ---- 第二十八片：数据库 / 表空间 / 统计 / 维护族 -----------------------------

/// PG `CreatedbStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreatedbStmt {
    /// `dbname`。
    pub dbname: String,
    /// `options`（`createdb_opt_list`，`DefElem` 列表，书写顺序保留）。
    pub options: Vec<Node>,
}

/// PG `AlterDatabaseStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
/// `ALTER DATABASE name SET TABLESPACE name` 形态的 `options` 为单元素
/// `[DefElem("tablespace", makeString(n), @6)]`（上游同）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterDatabaseStmt {
    /// `dbname`。
    pub dbname: String,
    /// `options`（`createdb_opt_list`，`DefElem` 列表，书写顺序保留）。
    pub options: Vec<Node>,
}

/// PG `AlterDatabaseRefreshCollStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十八片；`ALTER DATABASE name REFRESH COLLATION VERSION` 专用节点）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterDatabaseRefreshCollStmt {
    /// `dbname`。
    pub dbname: String,
}

/// PG `AlterDatabaseSetStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterDatabaseSetStmt {
    /// `dbname`。
    pub dbname: String,
    /// `setstmt`（`SetResetClause` 产物，恒 `Node::VariableSetStmt`）。
    pub setstmt: Box<Node>,
}

/// PG `DropdbStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropdbStmt {
    /// `dbname`。
    pub dbname: String,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
    /// `options`（`drop_option_list`，`DefElem` 列表；无选项为空列表 =
    /// 上游 NULL）。
    pub options: Vec<Node>,
}

/// PG `CreateTableSpaceStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十八片；LOCATION 为服务端路径——AST 镜像原样，PA8 讨论项）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTableSpaceStmt {
    /// `tablespacename`。
    pub tablespacename: String,
    /// `owner`（`OWNER RoleSpec`；缺省为 `None`，上游 NULL）。
    pub owner: Option<Box<RoleSpec>>,
    /// `location`。
    pub location: String,
    /// `options`（`opt_reloptions`，`DefElem` 列表；无 `WITH` 为空列表 =
    /// 上游 NIL，第三十六片直译）。
    pub options: Vec<Node>,
}

/// PG `AlterTableSpaceOptionsStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableSpaceOptionsStmt {
    /// `tablespacename`。
    pub tablespacename: String,
    /// `options`（`reloptions`，`DefElem` 列表）。
    pub options: Vec<Node>,
    /// `isReset`（`RESET` = true / `SET` = false）。
    pub is_reset: bool,
}

/// PG `DropTableSpaceStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropTableSpaceStmt {
    /// `tablespacename`。
    pub tablespacename: String,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `CreateStatsStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateStatsStmt {
    /// `defnames`（限定名，`String` 列表）。
    pub defnames: Vec<Node>,
    /// `stat_types`（`opt_name_list`，`String` 列表；无 `(` 名单为空列表 =
    /// 上游 NIL）。
    pub stat_types: Vec<Node>,
    /// `exprs`（`stats_params`，`StatsElem` 列表）。
    pub exprs: Vec<Node>,
    /// `relations`（`from_list`，`RangeVar` 列表）。
    pub relations: Vec<Node>,
    /// `stxcomment`（语法无 COMMENT 形态，解析期恒 `None`，上游 NULL）。
    pub stxcomment: Option<String>,
    /// `if_not_exists`。
    pub if_not_exists: bool,
}

/// PG `AlterStatsStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterStatsStmt {
    /// `defnames`（限定名，`String` 列表）。
    pub defnames: Vec<Node>,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
    /// `stxstattarget`（`SET STATISTICS <SignedIconst>`）。
    pub stxstattarget: i64,
}

/// PG `StatsElem`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片；
/// `stats_param` 产物，仅作为 `CreateStatsStmt.exprs` 元素出现）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsElem {
    /// `name`（`ColId` 臂；表达式臂为 `None`，上游 NULL）。
    pub name: Option<String>,
    /// `expr`（`func_expr_windowless` / `'(' a_expr ')'` 臂；名字臂为
    /// `Node::Empty`，上游 NULL）。
    pub expr: Box<Node>,
}

/// PG `ReindexObjectType`（`ReindexStmt.kind`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReindexObjectType {
    /// `REINDEX_OBJECT_INDEX`（`REINDEX INDEX …`）。
    #[default]
    Index,
    /// `REINDEX_OBJECT_TABLE`（`REINDEX TABLE …`）。
    Table,
    /// `REINDEX_OBJECT_SCHEMA`（`REINDEX SCHEMA …`）。
    Schema,
    /// `REINDEX_OBJECT_DATABASE`（`REINDEX DATABASE …`）。
    Database,
    /// `REINDEX_OBJECT_SYSTEM`（`REINDEX SYSTEM …`）。
    System,
}

impl ReindexObjectType {
    /// 上游 C 枚举判别值（供 `<ival>` 通道，D-42 口径）。
    pub fn code(self) -> i64 {
        match self {
            ReindexObjectType::Index => 0,
            ReindexObjectType::Table => 1,
            ReindexObjectType::Schema => 2,
            ReindexObjectType::Database => 3,
            ReindexObjectType::System => 4,
        }
    }

    /// 判别值 → 枚举（越界值回落 `Index`——语法只产五臂）。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => ReindexObjectType::Table,
            2 => ReindexObjectType::Schema,
            3 => ReindexObjectType::Database,
            4 => ReindexObjectType::System,
            _ => ReindexObjectType::Index,
        }
    }
}

/// PG `ClusterStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClusterStmt {
    /// `relation`（缺省全库形态 / `CLUSTER [opts]` 为 `None`，上游 NULL）。
    pub relation: Option<Box<RangeVar>>,
    /// `indexname`（`USING index` / pre-8.3 `CLUSTER index ON table`；
    /// 无为 `None`，上游 NULL）。
    pub indexname: Option<String>,
    /// `params`（`verbose` / `utility_option_list` 的 `DefElem` 列表）。
    pub params: Vec<Node>,
}

/// PG `ReindexStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReindexStmt {
    /// `kind`。
    pub kind: ReindexObjectType,
    /// `relation`（INDEX/TABLE 形态；无为 `None`，上游 NULL）。
    pub relation: Option<Box<RangeVar>>,
    /// `name`（SCHEMA 形态；DATABASE/SYSTEM 形态的 `opt_single_name`
    /// 空串占位还原 `None`，上游 NULL）。
    pub name: Option<String>,
    /// `params`（`opt_reindex_option_list` + `CONCURRENTLY` 的
    /// `DefElem` 列表）。
    pub params: Vec<Node>,
}

/// PG `LoadStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadStmt {
    /// `filename`（`file_name`）。
    pub filename: String,
}

/// PG `AlterSystemStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十八片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterSystemStmt {
    /// `setstmt`（`generic_set` / `generic_reset` 产物，
    /// 恒 `Node::VariableSetStmt`）。
    pub setstmt: Box<Node>,
}

// ---- 第二十九片：FDW / SERVER / USER MAPPING / IMPORT FOREIGN SCHEMA ----

/// PG `CreateFdwStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateFdwStmt {
    /// `fdwname`。
    pub fdwname: String,
    /// `func_options`（`fdw_options` / `opt_fdw_options` 的 `DefElem`
    /// 列表——`handler`/`validator` 两键；缺省为空列表 = 上游 NIL）。
    pub func_options: Vec<Node>,
    /// `options`（`OPTIONS (generic_option_list)`；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
}

/// PG `AlterFdwStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十九片）。
/// `ALTER FDW name fdw_options` 形态（无 `OPTIONS`）的 `options` 同为
/// 空列表（上游 NIL）——与 `opt_fdw_options` 空形态同 AST（上游同）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterFdwStmt {
    /// `fdwname`。
    pub fdwname: String,
    /// `func_options`（`handler`/`validator` 的 `DefElem` 列表）。
    pub func_options: Vec<Node>,
    /// `options`（`alter_generic_options`，`DefElem` 列表）。
    pub options: Vec<Node>,
}

/// PG `CreateForeignServerStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateForeignServerStmt {
    /// `servername`。
    pub servername: String,
    /// `servertype`（`TYPE 't'`；缺省为 `None`，上游 NULL——
    /// `<str>` 空串占位还原 `None`）。
    pub servertype: Option<String>,
    /// `version`（`VERSION 'v'`；`VERSION NULL` 与缺省同为 `None`，上游 NULL）。
    pub version: Option<String>,
    /// `fdwname`。
    pub fdwname: String,
    /// `options`（`OPTIONS (…)`；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
    /// `if_not_exists`（`IF NOT EXISTS`）。
    pub if_not_exists: bool,
}

/// PG `AlterForeignServerStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterForeignServerStmt {
    /// `servername`。
    pub servername: String,
    /// `version`（`VERSION 'v'`；`VERSION NULL` 为 `None`，上游 NULL）。
    pub version: Option<String>,
    /// `has_version`（是否书写 `VERSION` 子句——区分 `VERSION NULL`
    /// 与省略形态的语法痕迹，上游同名字段）。
    pub has_version: bool,
    /// `options`（`alter_generic_options`；无 `OPTIONS` 形态为空列表 =
    /// 上游 NIL）。
    pub options: Vec<Node>,
}

/// PG `CreateUserMappingStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateUserMappingStmt {
    /// `user`（`auth_ident`：`RoleSpec`）。
    pub user: Box<RoleSpec>,
    /// `servername`。
    pub servername: String,
    /// `options`（`OPTIONS (…)`；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
    /// `if_not_exists`（`IF NOT EXISTS`）。
    pub if_not_exists: bool,
}

/// PG `AlterUserMappingStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterUserMappingStmt {
    /// `user`（`auth_ident`：`RoleSpec`）。
    pub user: Box<RoleSpec>,
    /// `servername`。
    pub servername: String,
    /// `options`（`alter_generic_options`，`DefElem` 列表）。
    pub options: Vec<Node>,
}

/// PG `DropUserMappingStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片；无 drop behavior——上游同，SQL 标准无此选项）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropUserMappingStmt {
    /// `user`（`auth_ident`：`RoleSpec`）。
    pub user: Box<RoleSpec>,
    /// `servername`。
    pub servername: String,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `ImportForeignSchemaType`（判别值与上游枚举顺序一致：
/// `FDW_IMPORT_SCHEMA_ALL/LIMIT_TO/EXCEPT`；经既有 `<ival>` 通道传递，
/// D-42 口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportForeignSchemaType {
    /// `FDW_IMPORT_SCHEMA_ALL`（无限定形态）。
    #[default]
    All,
    /// `FDW_IMPORT_SCHEMA_LIMIT_TO`（只导入列出的表）。
    LimitTo,
    /// `FDW_IMPORT_SCHEMA_EXCEPT`（排除列出的表）。
    Except,
}

impl ImportForeignSchemaType {
    /// 上游判别值（供 `<ival>` 通道）。
    pub fn code(self) -> i64 {
        match self {
            ImportForeignSchemaType::All => 0,
            ImportForeignSchemaType::LimitTo => 1,
            ImportForeignSchemaType::Except => 2,
        }
    }

    /// 判别值 → 枚举。
    pub fn from_code(code: i64) -> Self {
        match code {
            1 => ImportForeignSchemaType::LimitTo,
            2 => ImportForeignSchemaType::Except,
            _ => ImportForeignSchemaType::All,
        }
    }
}

/// 上游 gram.y 私有容器 `ImportQual`（`type` + `table_names`；本仓镜像为
/// `Node` 变体承载——`import_qualification` 经既有 `<node>` 通道传递，
/// D-42 口径）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportQual {
    /// `type`。
    pub list_type: ImportForeignSchemaType,
    /// `table_names`（`relation_expr_list`，`RangeVar` 列表；ALL 形态为空）。
    pub table_names: Vec<Node>,
}

/// PG `ImportForeignSchemaStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportForeignSchemaStmt {
    /// `server_name`。
    pub server_name: String,
    /// `remote_schema`。
    pub remote_schema: String,
    /// `local_schema`。
    pub local_schema: String,
    /// `list_type`。
    pub list_type: ImportForeignSchemaType,
    /// `table_list`（`relation_expr_list`，`RangeVar` 列表；ALL 形态为空）。
    pub table_list: Vec<Node>,
    /// `options`（`OPTIONS (…)`；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
}

// ---- 第二十九片：PUBLICATION 族 ---------------------------------------------

/// PG `PublicationObjSpecType`（判别值与上游枚举顺序一致：
/// CONTINUATION/TABLE/TABLES_IN_SCHEMA/TABLES_IN_CUR_SCHEMA）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PublicationObjSpecType {
    /// `PUBLICATIONOBJ_CONTINUATION`（无关键字前缀的续接对象；
    /// `preprocess_pubobj_list` 镜像会按前驱类型改写）。
    #[default]
    Continuation,
    /// `PUBLICATIONOBJ_TABLE`。
    Table,
    /// `PUBLICATIONOBJ_TABLES_IN_SCHEMA`。
    TablesInSchema,
    /// `PUBLICATIONOBJ_TABLES_IN_CUR_SCHEMA`。
    TablesInCurSchema,
}

/// PG `PublicationTable`（`parsenodes.h` REL_16_16 全字段镜像，第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublicationTable {
    /// `relation`。
    pub relation: RangeVar,
    /// `columns`（`opt_column_list`，列名 `Node::String` 列表）。
    pub columns: Vec<Node>,
    /// `whereClause`（`OptWhereClause`；无为 `Node::Empty`，上游 NULL）。
    pub where_clause: Box<Node>,
}

/// PG `PublicationObjSpec`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片；仅作为 `pub_obj_list` 元素出现）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublicationObjSpec {
    /// `pubobjtype`。
    pub pubobjtype: PublicationObjSpecType,
    /// `name`（TABLES IN SCHEMA 形态的 schema 名；其余为 `None`，上游 NULL）。
    pub name: Option<String>,
    /// `pubtable`（TABLE 形态；schema 形态为 `None`，上游 NULL）。
    pub pubtable: Option<Box<PublicationTable>>,
    /// `location`（`TABLE relation_expr …` 与 `extended_relation_expr` 臂
    /// 不设置 → 0；续接臂 = 对象名位置——canonical unparse 依此还原
    /// `TABLE` 关键字前缀的有无）。
    pub location: i32,
}

/// PG `AlterPublicationAction`（判别值与上游枚举顺序一致；`SET definition`
/// 形态不设置 action（上游 0），镜像为 `None`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterPublicationAction {
    /// `AP_AddObjects`（`ADD pub_obj_list`）。
    #[default]
    AddObjects,
    /// `AP_DropObjects`（`DROP pub_obj_list`）。
    DropObjects,
    /// `AP_SetObjects`（`SET pub_obj_list`）。
    SetObjects,
}

/// PG `CreatePublicationStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreatePublicationStmt {
    /// `pubname`。
    pub pubname: String,
    /// `options`（`opt_definition` 的 `DefElem` 列表；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
    /// `pubobjects`（`pub_obj_list`，`PublicationObjSpec` 列表；已经过
    /// `preprocess_pubobj_list` 镜像改写）。
    pub pubobjects: Vec<Node>,
    /// `for_all_tables`（`FOR ALL TABLES`）。
    pub for_all_tables: bool,
}

/// PG `AlterPublicationStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterPublicationStmt {
    /// `pubname`。
    pub pubname: String,
    /// `action`（对象族三形态；`SET definition` 形态为 `None`——上游 0）。
    pub action: Option<AlterPublicationAction>,
    /// `options`（`SET definition` 形态的 `DefElem` 列表；对象族形态为空
    /// 列表 = 上游 NIL）。
    pub options: Vec<Node>,
    /// `pubobjects`（对象族三形态的 `PublicationObjSpec` 列表；已经过
    /// `preprocess_pubobj_list` 镜像改写；`SET definition` 形态为空列表）。
    pub pubobjects: Vec<Node>,
}

// ---- 第二十九片：SUBSCRIPTION 族 --------------------------------------------

/// PG `AlterSubscriptionType`（判别值与上游枚举顺序一致：
/// OPTIONS/CONNECTION/SKIP/ENABLED/SET_PUBLICATION/ADD_PUBLICATION/
/// DROP_PUBLICATION/REFRESH；`ENABLE`/`DISABLE` 两语法形态同为
/// `Enabled`，以 options 的 `enabled` 布尔 `DefElem` 区分——上游同）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterSubscriptionType {
    /// `ALTER_SUBSCRIPTION_OPTIONS`（`SET definition`）。
    #[default]
    Options,
    /// `ALTER_SUBSCRIPTION_CONNECTION`（`CONNECTION 's'`）。
    Connection,
    /// `ALTER_SUBSCRIPTION_SKIP`（`SKIP definition`）。
    Skip,
    /// `ALTER_SUBSCRIPTION_ENABLED`（`ENABLE`/`DISABLE`）。
    Enabled,
    /// `ALTER_SUBSCRIPTION_SET_PUBLICATION`。
    SetPublication,
    /// `ALTER_SUBSCRIPTION_ADD_PUBLICATION`。
    AddPublication,
    /// `ALTER_SUBSCRIPTION_DROP_PUBLICATION`。
    DropPublication,
    /// `ALTER_SUBSCRIPTION_REFRESH`。
    Refresh,
}

/// PG `CreateSubscriptionStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateSubscriptionStmt {
    /// `subname`。
    pub subname: String,
    /// `conninfo`（`CONNECTION Sconst`）。
    pub conninfo: String,
    /// `publication`（`name_list`，`Node::String` 列表）。
    pub publication: Vec<Node>,
    /// `options`（`opt_definition` 的 `DefElem` 列表；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
}

/// PG `AlterSubscriptionStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterSubscriptionStmt {
    /// `kind`。
    pub kind: AlterSubscriptionType,
    /// `subname`。
    pub subname: String,
    /// `conninfo`（`CONNECTION` 形态；其余为 `None`，上游 NULL）。
    pub conninfo: Option<String>,
    /// `publication`（ADD/DROP/SET PUBLICATION 形态的 `name_list`）。
    pub publication: Vec<Node>,
    /// `options`（SET/SKIP/REFRESH/PUBLICATION 族/ENABLED 形态的 `DefElem`
    /// 列表；CONNECTION 形态为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
}

/// PG `DropSubscriptionStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropSubscriptionStmt {
    /// `subname`。
    pub subname: String,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
    /// `behavior`。
    pub behavior: DropBehavior,
}

// ---- 第二十九片：ALTER EXTENSION 族 / DROP OWNED / REASSIGN OWNED ----

/// PG `AlterExtensionStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterExtensionStmt {
    /// `extname`。
    pub extname: String,
    /// `options`（`alter_extension_opt_list`，`DefElem` 列表；
    /// `TO 'v'` = `DefElem("new_version", String)`；缺省为空列表 = 上游 NIL）。
    pub options: Vec<Node>,
}

/// 上游 `AlterExtensionContentsStmt.action`（`char`：`+1 = add`，
/// `-1 = drop`；`add_drop` 经既有 `<ival>` 通道传递 +1/-1，D-42 口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterExtensionAction {
    /// `+1`（`ADD`）。
    #[default]
    Add,
    /// `-1`（`DROP`）。
    Drop,
}

/// PG `AlterExtensionContentsStmt`（`parsenodes.h` REL_16_16 全字段镜像，
/// 第二十九片；`object` 形状随 `objtype` 而定——裸名 `Node::String` /
/// any_name `Node::List` / 函数族 `Node::ObjectWithArgs` /
/// CAST+TRANSFORM `Node::List`（元素为 TypeName / [TypeName, String]）/
/// DOMAIN+TYPE `Node::TypeName` / OPERATOR CLASS|FAMILY
/// `Node::List`（首位 = access method 名）——上游同形）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterExtensionContentsStmt {
    /// `extname`。
    pub extname: String,
    /// `action`。
    pub action: AlterExtensionAction,
    /// `objtype`。
    pub objtype: ObjectType,
    /// `object`。
    pub object: Box<Node>,
}

/// PG `DropOwnedStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropOwnedStmt {
    /// `roles`（`role_list`，`RoleSpec` 节点列表）。
    pub roles: Vec<Node>,
    /// `behavior`。
    pub behavior: DropBehavior,
}

/// PG `ReassignOwnedStmt`（`parsenodes.h` REL_16_16 全字段镜像，第二十九片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReassignOwnedStmt {
    /// `roles`（`role_list`，`RoleSpec` 节点列表）。
    pub roles: Vec<Node>,
    /// `newrole`（`TO RoleSpec`）。
    pub newrole: Box<RoleSpec>,
}

// ---- 第三十一片：对象管理收尾（AST 镜像，PA8）--------------------------------

/// PG `CommentStmt`（`parsenodes.h` REL_16_16 全字段镜像，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommentStmt {
    /// `objtype`（`COMMENT ON` 的对象类型）。
    pub objtype: ObjectType,
    /// `object`（对象名承载：any_name → `Node::List(String)`；裸名 →
    /// `Node::String`；TYPE/DOMAIN → `Node::TypeName`；函数族 →
    /// `Node::ObjectWithArgs`；CAST/TRANSFORM → 二元 `Node::List`；
    /// OPCLASS/OPFAMILY → `lcons(am, any_name)`；LARGE OBJECT →
    /// `Node::AConst` 数值；表挂对象/约束 → 表名段 + 子对象名以
    /// `lappend` 形态收尾）。
    pub object: Box<Node>,
    /// `comment`（`IS 'text'`；`IS NULL` 为 `None`，上游 NULL）。
    pub comment: Option<String>,
}

/// PG `DropRoleStmt`（`DROP ROLE|USER|GROUP`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropRoleStmt {
    /// `roles`（`role_list`，`RoleSpec` 节点列表）。
    pub roles: Vec<Node>,
    /// `missing_ok`（`IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `CreateDomainStmt`（`CREATE DOMAIN`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateDomainStmt {
    /// `domainname`（`any_name`，`Node::String` 列表）。
    pub domainname: Vec<Node>,
    /// `typeName`（基类型）。
    pub type_name: TypeName,
    /// `constraints`（`SplitColQualList` 拆出的 `Constraint` 列表）。
    pub constraints: Vec<Node>,
    /// `collClause`（`SplitColQualList` 拆出的 `CollateClause`；无则
    /// `Node::Empty`）。
    pub coll_clause: Box<Node>,
}

/// PG `AlterDomainStmt`（`ALTER DOMAIN` 七形态，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterDomainStmt {
    /// `subtype`（字符码：`'T'`/`'N'`/`'O'`/`'C'`/`'X'`/`'V'`，与上游一致）。
    pub subtype: char,
    /// `typeName`（`any_name`，`Node::String` 列表）。
    pub type_name: Vec<Node>,
    /// `name`（`DROP|VALIDATE CONSTRAINT` 的约束名；其余形态 `None`）。
    pub name: Option<String>,
    /// `def`（`SET DEFAULT` 表达式 / `ADD CONSTRAINT` 的 `TableConstraint`；
    /// 其余形态 `Node::Empty`）。
    pub def: Box<Node>,
    /// `behavior`（`DROP CONSTRAINT` 的 `RESTRICT|CASCADE`）。
    pub behavior: DropBehavior,
    /// `missing_ok`（`DROP CONSTRAINT IF EXISTS`）。
    pub missing_ok: bool,
}

/// PG `CreatePLangStmt`（`CREATE LANGUAGE … HANDLER`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreatePLangStmt {
    /// `replace`（`OR REPLACE`）。
    pub replace: bool,
    /// `plname`。
    pub plname: String,
    /// `plhandler`（`handler_name`，`Node::String` 列表）。
    pub plhandler: Vec<Node>,
    /// `plinline`（`INLINE handler_name`；无则空列表，上游 NIL）。
    pub plinline: Vec<Node>,
    /// `plvalidator`（`VALIDATOR handler_name`；无/`NO VALIDATOR` 均空列表）。
    pub plvalidator: Vec<Node>,
    /// `pltrusted`（`TRUSTED`）。
    pub pltrusted: bool,
}

/// PG `CreateExtensionStmt`（`CREATE EXTENSION`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateExtensionStmt {
    /// `extname`。
    pub extname: String,
    /// `if_not_exists`（`IF NOT EXISTS`；`CREATE OR REPLACE LANGUAGE`
    /// 参数缺失形态同样置此位，上游同）。
    pub if_not_exists: bool,
    /// `options`（`create_extension_opt_list`，`DefElem` 列表：`schema` /
    /// `new_version` / `cascade`）。
    pub options: Vec<Node>,
}

/// PG `CreateForeignTableStmt`（`CREATE FOREIGN TABLE`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateForeignTableStmt {
    /// `base`（嵌入 `CreateStmt`；`base.relkind = RELKIND_FOREIGN_TABLE`）。
    pub base: CreateStmt,
    /// `servername`。
    pub servername: String,
    /// `options`（`create_generic_options`，`DefElem` 列表）。
    pub options: Vec<Node>,
}

/// PG `CreateAssertionStmt`（`CREATE ASSERTION`，第三十一片；上游 gram.y
/// 动作报错、无 parsenodes 节点——按 PA8 AST 镜像口径建模）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateAssertionStmt {
    /// `constraint`（`contype = Assertion`；断言名在 `conname`、表达式在
    /// `raw_expr`、属性位落 `deferrable/initdeferred/skip_validation/
    /// is_no_inherit`）。
    pub constraint: Constraint,
}

/// PG `AlterTypeStmt`（`ALTER TYPE name SET (…)`，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTypeStmt {
    /// `typeName`（`any_name`，`Node::String` 列表）。
    pub type_name: Vec<Node>,
    /// `options`（`operator_def_list`，`DefElem` 列表）。
    pub options: Vec<Node>,
}

/// PG `RangeTableSample`（`TABLESAMPLE` FROM 项，第三十一片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeTableSample {
    /// `relation`（采样关系；`Node::RangeVar`，可携带别名）。
    pub relation: Box<Node>,
    /// `method`（采样方法限定名，`Node::String` 列表）。
    pub method: Vec<Node>,
    /// `args`（采样实参列表）。
    pub args: Vec<Node>,
    /// `repeatable`（`REPEATABLE (expr)`；无则 `Node::Empty`）。
    pub repeatable: Box<Node>,
    /// `location`（`TABLESAMPLE` 后方法名起点 `@2`）。
    pub location: i32,
}

/// PG `CreateConversionStmt`（`CREATE [DEFAULT] CONVERSION`，第三十二片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateConversionStmt {
    /// `conversion_name`（`any_name`，`Node::String` 列表）。
    pub conversion_name: Vec<Node>,
    /// `for_encoding_name`（`FOR Sconst`）。
    pub for_encoding_name: String,
    /// `to_encoding_name`（`TO Sconst`）。
    pub to_encoding_name: String,
    /// `func_name`（`FROM any_name`，`Node::String` 列表）。
    pub func_name: Vec<Node>,
    /// `def`（`DEFAULT`）。
    pub def: bool,
}

/// PG `RangeTableFunc`（`XMLTABLE(…)` FROM 项，第三十二片；镜像
/// `parsenodes.h` REL_16_16 全字段）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeTableFunc {
    /// `lateral`（`LATERAL XMLTABLE(…)`）。
    pub lateral: bool,
    /// `docexpr`（`PASSING` 的文档表达式；`Node::Empty` 仅构造缺省）。
    pub docexpr: Box<Node>,
    /// `rowexpr`（行路径表达式，XMLTABLE 首参）。
    pub rowexpr: Box<Node>,
    /// `namespaces`（`XMLNAMESPACES(…)` 的 `ResTarget` 列表）。
    pub namespaces: Vec<Node>,
    /// `alias`（可选 FROM 别名）。
    pub alias: Option<Alias>,
    /// `columns`（`RangeTableFuncCol` 列表）。
    pub columns: Vec<Node>,
    /// `location`（`XMLTABLE` 关键字起点 `@1`）。
    pub location: i32,
}

/// PG `RangeTableFuncCol`（`XMLTABLE` 列定义，第三十二片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeTableFuncCol {
    /// `colname`。
    pub colname: String,
    /// `typeName`（`FOR ORDINALITY` 形态为 `None`）。
    pub type_name: Option<TypeName>,
    /// `for_ordinality`（`col FOR ORDINALITY`）。
    pub is_for_ordinality: bool,
    /// `colexpr`（`PATH expr`；无则 `Node::Empty`）。
    pub colexpr: Box<Node>,
    /// `coldefexpr`（`DEFAULT expr`；无则 `Node::Empty`）。
    pub coldefexpr: Box<Node>,
    /// `is_not_null`（`NOT NULL` 选项；缺省/显式 NULL 均 false）。
    pub is_not_null: bool,
    /// `location`（列名起点 `@1`）。
    pub location: i32,
}

/// PG `AlterTableMoveAllStmt`（`ALTER … ALL IN TABLESPACE`，第三十二片；
/// 镜像 `parsenodes.h` REL_16_16 全字段）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableMoveAllStmt {
    /// `orig_tablespacename`（源表空间名）。
    pub orig_tablespacename: String,
    /// `objtype`（`Table` / `Index` / `MatView`）。
    pub objtype: ObjectType,
    /// `roles`（`OWNED BY role_list` 的 `RoleSpec` 列表；无则空）。
    pub roles: Vec<Node>,
    /// `new_tablespacename`（目标表空间名）。
    pub new_tablespacename: String,
    /// `nowait`（`NOWAIT`）。
    pub nowait: bool,
}

/// 上游 `makeStringConst(str, location)`。
pub fn make_string_const(sval: &str, location: i32) -> Node {
    Node::AConst(AConst {
        sval: Some(sval.to_string()),
        location,
        ..Default::default()
    })
}

/// 上游 `makeBoolean(state)`：布尔 A_Const（`makeDefElem` 的布尔实参用）。
pub fn make_boolean(state: bool) -> Node {
    Node::AConst(AConst {
        bool: Some(state),
        ..Default::default()
    })
}

/// 上游 `makeDefElem(defname, arg, location)`。
pub fn make_def_elem(defname: &str, arg: Node, location: i32) -> Node {
    Node::DefElem(Box::new(DefElem {
        defnamespace: None,
        defname: defname.to_string(),
        arg: Box::new(arg),
        defaction: DefElemAction::Unspec,
        location,
    }))
}

/// 上游 `makeDefElemExtended(nameSpace, name, arg, defaction, location)`
/// （第二十九片：`alter_generic_option_elem` 的 `DROP generic_option_name`
/// 臂；本仓 `defnamespace` 恒 `None`，与上游传 NULL 一致）。
pub fn make_def_elem_extended(defname: &str, arg: Node, defaction: DefElemAction, location: i32) -> Node {
    Node::DefElem(Box::new(DefElem {
        defnamespace: None,
        defname: defname.to_string(),
        arg: Box::new(arg),
        defaction,
        location,
    }))
}

/// 事务模式项构造（`makeDefElem("transaction_isolation"|…, …, @1)` 的镜像，
/// 第二十片）。
pub fn transaction_cmd(defname: &str, arg: Node, location: i32) -> Node {
    Node::TransactionCmd(TransactionCmd {
        defname: defname.to_string(),
        arg: Box::new(arg),
        location,
    })
}

/// 上游 `makeJsonFormat(type, encoding, location)`（第二十二片）。
pub fn make_json_format(format_type: JsonFormatType, encoding: JsonEncoding, location: i32) -> Node {
    Node::JsonFormat(Box::new(JsonFormat {
        format_type,
        encoding,
        location,
    }))
}

/// 上游 `makeJsonValueExpr(raw_expr, NULL, format)`（第二十二片；
/// `formatted_expr` 由分析阶段填充，解析期恒 `Node::Empty`）。
pub fn make_json_value_expr(raw_expr: Node, format: Node) -> Node {
    Node::JsonValueExpr(Box::new(JsonValueExpr {
        raw_expr: Box::new(raw_expr),
        formatted_expr: Box::new(Node::Empty),
        format: Box::new(format),
    }))
}

/// 上游 `makeJsonKeyValue(key, value)`（第二十二片；`value` 恒为
/// `Node::JsonValueExpr`，非该形态时返回 `None` 供动作侧拒绝）。
pub fn make_json_key_value(key: Node, value: Node) -> Option<Node> {
    if !matches!(value, Node::JsonValueExpr(_)) {
        return None;
    }
    Some(Node::JsonKeyValue(Box::new(JsonKeyValue {
        key: Box::new(key),
        value: Box::new(value),
    })))
}

/// 上游 `makeJsonIsPredicate(expr, format, item_type, unique_keys, location)`
/// （第二十二片）。
pub fn make_json_is_predicate(
    expr: Node,
    format: Node,
    item_type: JsonValueType,
    unique_keys: bool,
    location: i32,
) -> Node {
    Node::JsonIsPredicate(Box::new(JsonIsPredicate {
        expr: Box::new(expr),
        format: Box::new(format),
        item_type,
        unique_keys,
        location,
    }))
}

/// 上游 `makeJsonEncoding(name)`：编码名（大小写不敏感）→ 枚举；
/// 未知名返回与上游同文案的错误（`unrecognized JSON encoding: %s`），
/// 动作侧 `yyerror + YYERROR`。
pub fn make_json_encoding(name: &str) -> Result<JsonEncoding, String> {
    if name.eq_ignore_ascii_case("utf8") {
        Ok(JsonEncoding::Utf8)
    } else if name.eq_ignore_ascii_case("utf16") {
        Ok(JsonEncoding::Utf16)
    } else if name.eq_ignore_ascii_case("utf32") {
        Ok(JsonEncoding::Utf32)
    } else {
        Err(format!("unrecognized JSON encoding: {name}"))
    }
}

/// 上游 `makeVacuumRelation(rel, InvalidOid, cols)`。
pub fn make_vacuum_relation(relation: RangeVar, va_cols: Vec<Node>) -> Node {
    Node::VacuumRelation(Box::new(VacuumRelation {
        relation,
        oid: 0,
        va_cols,
    }))
}

///
/// 递归 CTE 的自引用在语法上只能是表引用（`FROM x`），因此只匹配
/// [`Node::RangeVar`]，避免把同名列引用误判为递归。遍历覆盖本片所有已建模
/// 的语句/表达式节点（含嵌套子查询与 CTE）。
pub fn query_references_relation(node: &Node, name: &str) -> bool {
    match node {
        Node::RawStmt(raw) => query_references_relation(&raw.stmt, name),
        Node::SelectStmt(sel) => select_references(sel, name),
        Node::InsertStmt(ins) => {
            ins.relation.relname == name
                || query_references_relation(&ins.select_stmt, name)
                || ins.cols.iter().any(|n| query_references_relation(n, name))
                || query_references_relation(&ins.on_conflict_clause, name)
                || ins
                    .returning_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&ins.with_clause, name)
        }
        Node::UpdateStmt(upd) => {
            upd.relation.relname == name
                || upd
                    .target_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&upd.where_clause, name)
                || upd
                    .from_clause
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || upd
                    .returning_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&upd.with_clause, name)
        }
        Node::DeleteStmt(del) => {
            del.relation.relname == name
                || del
                    .using_clause
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&del.where_clause, name)
                || del
                    .returning_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&del.with_clause, name)
        }
        Node::WithClause(with) => with.ctes.iter().any(|n| query_references_relation(n, name)),
        Node::CommonTableExpr(cte) => {
            cte.aliascolnames
                .iter()
                .any(|n| query_references_relation(n, name))
                || query_references_relation(&cte.ctequery, name)
                || query_references_relation(&cte.search_clause, name)
                || query_references_relation(&cte.cycle_clause, name)
        }
        Node::RangeSubselect(sub) => query_references_relation(&sub.subquery, name),
        Node::ViewStmt(view) => query_references_relation(&view.query, name),
        Node::CreateTableAsStmt(ctas) => query_references_relation(&ctas.query, name),
        Node::IntoClause(into) => query_references_relation(&into.view_query, name),
        Node::RangeVar(rv) => {
            rv.catalogname.is_none() && rv.schemaname.is_none() && rv.relname == name
        }
        Node::JoinExpr(j) => {
            query_references_relation(&j.larg, name)
                || query_references_relation(&j.rarg, name)
                || query_references_relation(&j.quals, name)
                || j.using_clause
                    .iter()
                    .any(|n| query_references_relation(n, name))
        }
        Node::MultiAssignRef(r) => query_references_relation(&r.source, name),
        Node::OnConflictClause(oc) => {
            oc.infer.as_ref().is_some_and(|infer| {
                infer
                    .index_elems
                    .iter()
                    .any(|n| query_references_relation(n, name))
                    || query_references_relation(&infer.where_clause, name)
            }) || oc
                .target_list
                .iter()
                .any(|n| query_references_relation(n, name))
                || query_references_relation(&oc.where_clause, name)
        }
        Node::AExpr(e) => {
            e.name.iter().any(|n| query_references_relation(n, name))
                || query_references_relation(&e.lexpr, name)
                || query_references_relation(&e.rexpr, name)
        }
        Node::BoolExpr(b) => b.args.iter().any(|n| query_references_relation(n, name)),
        Node::NullTest(n) => query_references_relation(&n.arg, name),
        Node::BooleanTest(b) => query_references_relation(&b.arg, name),
        Node::TypeCast(t) => query_references_relation(&t.arg, name),
        Node::CollateClause(c) => {
            query_references_relation(&c.arg, name)
                || c.collname
                    .iter()
                    .any(|n| query_references_relation(n, name))
        }
        Node::CaseExpr(c) => {
            query_references_relation(&c.arg, name)
                || c.args.iter().any(|n| query_references_relation(n, name))
                || query_references_relation(&c.defresult, name)
        }
        Node::CaseWhen(w) => {
            query_references_relation(&w.expr, name) || query_references_relation(&w.result, name)
        }
        Node::RowExpr(r) => r.args.iter().any(|n| query_references_relation(n, name)),
        Node::FuncCall(f) => {
            f.funcname
                .iter()
                .any(|n| query_references_relation(n, name))
                || f.args.iter().any(|n| query_references_relation(n, name))
                || f.agg_order
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || query_references_relation(&f.agg_filter, name)
                || f.over
                    .as_ref()
                    .is_some_and(|w| window_def_references(w, name))
        }
        Node::NamedArgExpr(na) => query_references_relation(&na.arg, name),
        Node::WindowDef(w) => window_def_references(w, name),
        Node::ResTarget(rt) => query_references_relation(&rt.val, name),
        Node::SortBy(sb) => query_references_relation(&sb.node, name),
        Node::SubLink(sl) => {
            sl.oper_name
                .iter()
                .any(|n| query_references_relation(n, name))
                || query_references_relation(&sl.testexpr, name)
                || query_references_relation(&sl.subselect, name)
        }
        Node::List(items) => items.iter().any(|n| query_references_relation(n, name)),
        // SQL 特殊函数（第十六片）：实参可能含标量子查询，与 A_Expr 同口径递归。
        Node::CoalesceExpr(c) => c.args.iter().any(|n| query_references_relation(n, name)),
        Node::MinMaxExpr(v) => v.args.iter().any(|n| query_references_relation(n, name)),
        // 第十八片：SQL 值函数无子节点；XML 表达式的实参/命名属性可能含
        // 子查询，同口径递归（XmlSerialize.expr 同理）。
        Node::SQLValueFunction(_) => false,
        Node::XmlExpr(x) => {
            x.args.iter().any(|n| query_references_relation(n, name))
                || x.named_args
                    .iter()
                    .any(|n| query_references_relation(n, name))
        }
        Node::XmlSerialize(s) => query_references_relation(&s.expr, name),
        // 第十七片：CTE SEARCH/CYCLE 装饰（列名为 String，不匹配关系；
        // CYCLE 的 value/default 按上游 AexprConst 白名单，仍递归保安全）。
        Node::CTESearchClause(s) => s
            .search_col_list
            .iter()
            .any(|n| query_references_relation(n, name)),
        Node::CTECycleClause(c) => {
            c.cycle_col_list
                .iter()
                .any(|n| query_references_relation(n, name))
                || query_references_relation(&c.cycle_mark_value, name)
                || query_references_relation(&c.cycle_mark_default, name)
        }
        // WHERE CURRENT OF 只携带游标名（非关系引用）。
        Node::CurrentOfExpr(_) => false,
        // DDL 语句不是 `PreparableStmt`，不会出现在 CTE 体中；显式返回 false。
        Node::CreateStmt(_)
        | Node::ColumnDef(_)
        | Node::Constraint(_)
        | Node::IndexStmt(_)
        | Node::DropStmt(_)
        | Node::AlterTableStmt(_)
        | Node::AlterTableCmd(_)
        | Node::IndexElem(_)
        | Node::PartitionSpec(_)
        | Node::PartitionElem(_)
        | Node::PartitionBoundSpec(_)
        | Node::PartitionCmd(_)
        | Node::ReplicaIdentityStmt(_) => false,
        Node::ColumnRef(_) | Node::AConst(_) | Node::String(_) | Node::AStar | Node::Empty => false,
        // 第十九片：别名节点（func_alias_clause 瞬态载体）、函数表（列定义
        // 内无表引用子查询形态）、锁定子句与分组集族（列名/表达式，不含
        // 子查询形态的 FROM 项）均不携带 `FROM x` 形态的关系引用。
        Node::Alias(_) => false,
        Node::RangeFunction(rf) => rf.functions.iter().any(|n| query_references_relation(n, name)),
        Node::LockingClause(l) => l
            .locked_rels
            .iter()
            .any(|n| query_references_relation(n, name)),
        Node::GroupingSet(g) => g.content.iter().any(|n| query_references_relation(n, name)),
        Node::GroupingFunc(g) => g.args.iter().any(|n| query_references_relation(n, name)),
        // 第二十片：EXPLAIN/PREPARE/DECLARE 的内嵌查询递归；EXECUTE 的实参
        // 是表达式列表，同口径；其余 utility 语句不携带查询形态的 FROM。
        Node::PrepareStmt(p) => query_references_relation(&p.query, name),
        Node::DeclareCursorStmt(d) => query_references_relation(&d.query, name),
        Node::ExplainStmt(e) => query_references_relation(&e.query, name),
        Node::ExecuteStmt(x) => x.params.iter().any(|n| query_references_relation(n, name)),
        Node::TransactionStmt(_)
        | Node::TransactionCmd(_)
        | Node::VariableSetStmt(_)
        | Node::VariableShowStmt(_)
        | Node::DeallocateStmt(_)
        | Node::VacuumStmt(_)
        | Node::VacuumRelation(_)
        | Node::ListenStmt(_)
        | Node::NotifyStmt(_)
        | Node::UnlistenStmt(_)
        | Node::DiscardStmt(_)
        | Node::ClosePortalStmt(_)
        | Node::FetchStmt(_)
        | Node::LockStmt(_)
        | Node::CreateSeqStmt(_)
        | Node::AlterSeqStmt(_)
        | Node::CreateSchemaStmt(_)
        | Node::DefElem(_)
        | Node::RoleSpec(_)
        | Node::TypeName(_)
        // 第二十二片起：表达式载体（不引用 FROM 关系；仅
        // JsonArrayQueryConstructor 的子查询可引用）。
        | Node::SetToDefault(_)
        | Node::ParamRef(_)
        | Node::AArrayExpr(_)
        | Node::AIndices(_)
        | Node::AIndirection(_)
        | Node::JsonFormat(_)
        | Node::JsonReturning(_)
        | Node::JsonOutput(_)
        | Node::JsonValueExpr(_)
        | Node::JsonKeyValue(_)
        | Node::JsonObjectConstructor(_)
        | Node::JsonArrayConstructor(_)
        | Node::JsonAggConstructor(_)
        | Node::JsonObjectAgg(_)
        | Node::JsonArrayAgg(_)
        | Node::JsonIsPredicate(_) => false,
        Node::JsonArrayQueryConstructor(j) => query_references_relation(&j.query, name),
        // 第二十三片：utility/DML 补充——MERGE 的源是 `table_ref` 产物
        // （可含子查询），递归检查；其余语句不携带查询形态的 FROM。
        Node::MergeStmt(m) => {
            query_references_relation(&m.source, name)
                || query_references_relation(&m.join_condition, name)
                || m.merge_when_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
        }
        Node::MergeWhenClause(c) => {
            query_references_relation(&c.condition, name)
                || c.target_list
                    .iter()
                    .any(|n| query_references_relation(n, name))
                || c.values.iter().any(|n| query_references_relation(n, name))
        }
        Node::TruncateStmt(_)
        | Node::CopyStmt(_)
        | Node::CallStmt(_)
        | Node::DoStmt(_)
        | Node::RefreshMatViewStmt(_)
        | Node::TableLikeClause(_)
        | Node::ConstraintsSetStmt(_) => false,
        // 第二十四片：函数/过程/聚合/操作符/CAST/TRANSFORM 族——
        // ReturnStmt 递归 returnval，CreateFunctionStmt 递归 sql_body；其余
        // DDL 载体不携带 FROM 关系引用。
        Node::ReturnStmt(r) => query_references_relation(&r.returnval, name),
        Node::CreateFunctionStmt(f) => query_references_relation(&f.sql_body, name),
        Node::FunctionParameter(_)
        | Node::ObjectWithArgs(_)
        | Node::AlterFunctionStmt(_)
        | Node::DefineStmt(_)
        | Node::AlterOperatorStmt(_)
        | Node::CreateCastStmt(_)
        | Node::CreateTransformStmt(_)
        // 第二十五片：类型/枚举/OpClass/TEXT SEARCH/COLLATION/ACCESS METHOD
        // 族——DDL 载体，不携带 FROM 关系引用。
        | Node::CompositeTypeStmt(_)
        | Node::CreateEnumStmt(_)
        | Node::CreateRangeStmt(_)
        | Node::AlterEnumStmt(_)
        | Node::CreateAmStmt(_)
        | Node::CreateOpClassStmt(_)
        | Node::CreateOpClassItem(_)
        | Node::CreateOpFamilyStmt(_)
        | Node::AlterOpFamilyStmt(_)
        | Node::AlterTSDictionaryStmt(_)
        | Node::AlterTSConfigurationStmt(_)
        | Node::AlterCollationStmt(_)
        // 第二十六片：触发器/规则/事件触发器族——DDL 载体，FROM 关系引用
        // 由 `relation`/`constrrel` 字段按需经 RangeVar 判定（本函数只服务
        // 查询体的自引用检测，这些语句节点不参与）。
        | Node::CreateTrigStmt(_)
        | Node::TriggerTransition(_)
        | Node::RuleStmt(_)
        | Node::CreateEventTrigStmt(_)
        | Node::AlterEventTrigStmt(_)
        | Node::AlterObjectDependsStmt(_)
        // 第二十七片：角色/权限/安全族——DDL 载体；POLICY 的 USING /
        // WITH CHECK 表达式属行级安全条件（不引用 FROM 关系），角色/
        // 权限族的子节点为名字/选项列表，均不参与查询体自引用检测。
        | Node::CreateRoleStmt(_)
        | Node::AlterRoleStmt(_)
        | Node::AlterRoleSetStmt(_)
        | Node::GrantStmt(_)
        | Node::GrantRoleStmt(_)
        | Node::AccessPriv(_)
        | Node::PrivTarget(_)
        | Node::AlterDefaultPrivilegesStmt(_)
        | Node::CreatePolicyStmt(_)
        | Node::AlterPolicyStmt(_)
        | Node::SecLabelStmt(_)
        // 第二十八片：数据库/表空间/统计/维护族——DDL 载体；`CREATE
        // STATISTICS` 的表达式目标是统计对象（不引用 FROM 关系），其余
        // 子节点为名字/选项列表，均不参与查询体自引用检测。
        | Node::CreatedbStmt(_)
        | Node::AlterDatabaseStmt(_)
        | Node::AlterDatabaseRefreshCollStmt(_)
        | Node::AlterDatabaseSetStmt(_)
        | Node::DropdbStmt(_)
        | Node::CreateTableSpaceStmt(_)
        | Node::AlterTableSpaceOptionsStmt(_)
        | Node::DropTableSpaceStmt(_)
        | Node::CreateStatsStmt(_)
        | Node::AlterStatsStmt(_)
        | Node::StatsElem(_)
        | Node::ClusterStmt(_)
        | Node::ReindexStmt(_)
        | Node::CheckPointStmt
        | Node::LoadStmt(_)
        | Node::AlterSystemStmt(_)
        // 第二十九片：FDW/SERVER/USER MAPPING/SUBSCRIPTION/PUBLICATION/
        // EXTENSION/OWNED 族——DDL 载体；PUBLICATION 的 WHERE 条件属发布
        // 行过滤（不引用 FROM 关系），其余子节点为名字/选项列表，均不参与
        // 查询体自引用检测。
        | Node::CreateFdwStmt(_)
        | Node::AlterFdwStmt(_)
        | Node::CreateForeignServerStmt(_)
        | Node::AlterForeignServerStmt(_)
        | Node::CreateUserMappingStmt(_)
        | Node::AlterUserMappingStmt(_)
        | Node::DropUserMappingStmt(_)
        | Node::ImportQual(_)
        | Node::ImportForeignSchemaStmt(_)
        | Node::CreatePublicationStmt(_)
        | Node::AlterPublicationStmt(_)
        | Node::PublicationObjSpec(_)
        | Node::PublicationTable(_)
        | Node::CreateSubscriptionStmt(_)
        | Node::AlterSubscriptionStmt(_)
        | Node::DropSubscriptionStmt(_)
        | Node::AlterExtensionStmt(_)
        | Node::AlterExtensionContentsStmt(_)
        | Node::DropOwnedStmt(_)
        | Node::ReassignOwnedStmt(_)
        // 第三十片：ALTER RENAME / SET SCHEMA / OWNER 全对象族——DDL 载体，
        // 子节点为名字/签名/角色规格，不参与查询体自引用检测。
        | Node::RenameStmt(_)
        | Node::AlterObjectSchemaStmt(_)
        | Node::AlterOwnerStmt(_)
        // 第三十一片：对象管理收尾——除 RangeTableSample 外均为语句/DDL
        // 名字载体，不参与查询体自引用检测。
        | Node::CommentStmt(_)
        | Node::DropRoleStmt(_)
        | Node::CreateDomainStmt(_)
        | Node::AlterDomainStmt(_)
        | Node::CreatePLangStmt(_)
        | Node::CreateExtensionStmt(_)
        | Node::CreateForeignTableStmt(_)
        | Node::CreateAssertionStmt(_)
        | Node::AlterTypeStmt(_)
        | Node::CreateConversionStmt(_)
        | Node::AlterTableMoveAllStmt(_) => false,
        Node::RangeTableSample(ts) => query_references_relation(&ts.relation, name),
        Node::RangeTableFunc(rt) => {
            query_references_relation(&rt.rowexpr, name)
                || query_references_relation(&rt.docexpr, name)
                || rt.namespaces.iter().any(|n| query_references_relation(n, name))
                || rt.columns.iter().any(|n| query_references_relation(n, name))
        }
        Node::RangeTableFuncCol(c) => {
            query_references_relation(&c.colexpr, name)
                || query_references_relation(&c.coldefexpr, name)
        }
        // 以上拒绝面已覆盖全部 Node 变体（新增变体时编译器会在此报错提醒）。
    }
}

/// `WindowDef` 内的表达式是否引用关系 `name`（`WINDOW` 定义/`OVER` 规格）。
fn window_def_references(w: &WindowDef, name: &str) -> bool {
    w.partition_clause
        .iter()
        .any(|n| query_references_relation(n, name))
        || w.order_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || query_references_relation(&w.start_offset, name)
        || query_references_relation(&w.end_offset, name)
}

/// `SelectStmt` 内所有子节点是否引用关系 `name`（见
/// [`query_references_relation`]）。
fn select_references(sel: &SelectStmt, name: &str) -> bool {
    sel.target_list
        .iter()
        .any(|n| query_references_relation(n, name))
        || sel
            .distinct_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || sel
            .values_lists
            .iter()
            .any(|n| query_references_relation(n, name))
        || query_references_relation(&sel.into_clause, name)
        || sel
            .from_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || query_references_relation(&sel.where_clause, name)
        || sel
            .group_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || query_references_relation(&sel.having_clause, name)
        || sel
            .window_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || sel
            .sort_clause
            .iter()
            .any(|n| query_references_relation(n, name))
        || query_references_relation(&sel.limit_offset, name)
        || query_references_relation(&sel.limit_count, name)
        || sel
            .larg
            .as_deref()
            .is_some_and(|c| select_references(c, name))
        || sel
            .rarg
            .as_deref()
            .is_some_and(|c| select_references(c, name))
        || query_references_relation(&sel.with_clause, name)
}

/// `parse_toplevel` 的产物（对应 `pg_yyget_extra(yyscanner)->parsetree`）：
/// 语句列表，元素为 `Node::RawStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseTree {
    pub stmts: Vec<Node>,
}

/// `%union` 的 Rust 镜像：字段名 = 上游 union 成员名，供 fork bison 的
/// `$n`/`$$` 展开（`(yyframe[i]).node` 等）直接投影。
///
/// 只声明已翻译动作实际使用的标签；新规则族翻译时按需补字段（保持上游名）。
///
/// 片 29.5（帧缩小工程）：大字段堆化（`Box`/`Option<Box<_>>`，风格同既有
/// `istmt`/`onconflict`/`with`/`jqual` 先例）——`core_YYSType` 是按成员并排
/// 的 struct，每个值成员都放大每个 union 槽位与 fork `$N` 整 struct take 的
/// sret 暂存槽（dev -O0 下 1,352 B → ~496 B）。上游语义不变：指针成员的
/// `NULL` 用 `Option::None` / 零值哨兵表示。
#[allow(non_camel_case_types)]
#[derive(Clone, Debug, Default)]
pub struct CoreYySType {
    /// `%type <node>` / `%token <node>`
    pub node: Node,
    /// `%type <list>`（stmtmulti / target_list / opt_target_list / indirection）
    pub list: Vec<Node>,
    /// `%type <target>`（target_el；片 29.5 起堆承载压小栈帧）
    pub target: Box<ResTarget>,
    /// `%type <ival>` / `%token <ival>`（Iconst / ICONST / PARAM）
    pub ival: i64,
    /// `%type <str>` / `%token <str>`（IDENT/SCONST/FCONST/BCONST/XCONST/Op、
    /// Sconst/ColId/ColLabel/BareColLabel/attr_name…）
    pub str: String,
    /// `%type <keyword>` / `%token <keyword>`（关键词类别：unreserved_keyword 等；
    /// 值 = kwlist 规范小写拼写，与上游 `GetScanKeyword` 一致）
    pub keyword: String,
    /// `%type <range>`（qualified_name / relation_expr / extended_relation_expr；
    /// 上游 union 成员是 `RangeVar *`，`Node::RangeVar` 包装。片 29.5 起堆承载：
    /// 上游 `NULL` 哨兵 = 堆上零值（relname 空），通道语义不变）
    pub range: Box<RangeVar>,
    /// `%type <alias>`（alias_clause / opt_alias_clause；上游是 `Alias *`，
    /// `NULL` 用 `Option::None` 表示。片 29.5 起堆承载压小栈帧）
    pub alias: Option<Box<Alias>>,
    /// `%type <into>`（into_clause / create_as_target / create_mv_target；上游是
    /// `IntoClause *`。为压缩 `core_YYSType` 的栈帧，用 `Option<Box<Node>>`
    /// 承载：`None` = 空形态，非空为 `Node::IntoClause`）
    pub into: Option<Box<Node>>,
    /// `%type <sortby>`（sortby；上游是 `SortBy *`。片 29.5 起堆承载压小栈帧）
    pub sortby: Box<SortBy>,
    /// `%type <selectlimit>`（select_limit / limit_clause / opt_select_limit；
    /// 上游是 `SelectLimit *`，`NULL` 用 `Option::None` 表示）
    pub selectlimit: Option<SelectLimit>,
    /// `%type <groupclause>`（group_clause；上游是 `GroupClause *`。
    /// 片 29.5 起堆承载压小栈帧）
    pub groupclause: Box<GroupClause>,
    /// `%type <setquantifier>`（set_quantifier；上游 `SetQuantifier` 枚举）
    pub setquantifier: SetQuantifier,
    /// `%type <jexpr>`（joined_table；上游是 `JoinExpr *`，`Node::JoinExpr`
    /// 包装。片 29.5 起堆承载压小栈帧）
    pub jexpr: Box<JoinExpr>,
    /// `%type <jtype>`（join_type；上游 `JoinType` 枚举）
    pub jtype: JoinType,
    /// `%type <windef>`（over_clause / window_specification / window_definition；
    /// 上游是 `WindowDef *`，`NULL` 用 `Option::None` 表示。`OVER` 子句本片
    /// 显式拒绝，正常路径恒为 `None`。片 29.5 起堆承载压小栈帧）
    pub windef: Option<Box<WindowDef>>,
    /// `%type <istmt>`（insert_rest；上游是 `InsertStmt *`。`Box<Node>` 承载
    /// `Node::InsertStmt` 以压小栈帧——`core_YYSType` 是按成员并排的 struct，
    /// 每个值成员都放大每个 union 槽位）
    pub istmt: Box<Node>,
    /// `%type <onconflict>`（opt_on_conflict；上游是 `OnConflictClause *`，
    /// 空形态 `None`，非空 `Some(Box<Node::OnConflictClause>)`。压小栈帧）
    pub onconflict: Option<Box<Node>>,
    /// `%type <infer>`（opt_conf_expr；上游是 `InferClause *`，空形态 `None`。
    /// 片 29.5 起堆承载压小栈帧）
    pub infer: Option<Box<InferClause>>,
    /// `%type <jqual>`（join_qual；上游 `ON` 返回 `a_expr`、`USING` 返回
    /// 二元 `List`，这里用显式枚举区分。`Box` 压小栈帧）
    pub jqual: Box<JoinQual>,
    /// `%type <with>`（with_clause / opt_with_clause；上游是 `WithClause *`，
    /// 空形态 `None`，非空 `Some(Box<Node::WithClause>)`。压小栈帧）
    pub with: Option<Box<Node>>,
    /// `%type <typnam>`（Typename / SimpleTypename / ConstTypename；上游是
    /// `TypeName *`。片 29.5 起堆承载压小栈帧）
    pub typnam: Box<TypeName>,
    /// `%type <ielem>`（index_elem / index_elem_options；上游是 `IndexElem *`。
    /// 片 29.5 起堆承载压小栈帧）
    pub ielem: Box<IndexElem>,
    /// `%type <keyaction>`（key_action / key_update / key_delete；上游是
    /// `KeyAction *`，这里用值类型）
    pub keyaction: KeyAction,
    /// `%type <keyactions>`（key_actions；上游是 `KeyActions *`。
    /// 片 29.5 起堆承载压小栈帧）
    pub keyactions: Box<KeyActions>,
    /// `%type <objtype>`（object_type_any_name 等；上游 `ObjectType` 枚举）
    pub objtype: ObjectType,
    /// `%type <dbehavior>`（opt_drop_behavior；上游 `DropBehavior` 枚举）
    pub dbehavior: DropBehavior,
    /// `%type <boolean>`（opt_unique / opt_concurrently / opt_if_exists /
    /// opt_if_not_exists / opt_unique_null_treatment / opt_varying / opt_timezone）
    pub boolean: bool,
    /// `%type <partspec>`（PartitionSpec / OptPartitionSpec；上游是
    /// `PartitionSpec *`，本片显式拒绝。`Option<Box<Node>>` 压小栈帧：
    /// `None` = 空形态）
    pub partspec: Option<Box<Node>>,
    /// `%type <oncommit>`（OnCommitOption；上游 `OnCommitAction` 枚举）
    pub oncommit: OnCommitAction,
}
