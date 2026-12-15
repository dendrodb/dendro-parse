//! MySQL AST（TiDB `pkg/parser/ast` 节点镜像）——P2 首片 + WHERE 表达式片 +
//! ORDER/LIMIT 片 + JOIN 片 + GROUP/HAVING/聚合片 + 集合运算片 + DML 片 +
//! 算术/一元/普通函数片 + DDL 片 + CASE/CAST 片 + 查询组合片（WITH/CTE、
//! 派生表、子查询表达式）+ JOIN/DML 扩展片（NATURAL/USING/FULL/
//! STRAIGHT_JOIN、REPLACE/ON DUPLICATE/INSERT+UPDATE IGNORE、UPDATE/DELETE
//! ORDER BY+LIMIT）+ 窗口/关键字函数片（`OVER`/命名 `WINDOW`/帧、
//! `WindowFuncExpr`/`WindowSpec`、聚合 `DISTINCT`/`ALL`、adapt 扩展
//! `FILTER`、`COALESCE`/`LEFT`/`RIGHT`/`MOD`、`IS [NOT] TRUE/FALSE`）+
//! DDL 剩余 + 变量/参数片（DML 优先级/`PARTITION (…)`/`VALUES (DEFAULT)`、
//! `ALTER TABLE` 全族可表达子集、`CREATE TABLE … LIKE`、`USING BTREE|HASH`、
//! `DROP INDEX … ON`、视图 `ALGORITHM`/`SQL SECURITY`、`@var`/`@@var`/
//! `?`/`SetStmt` 子集）。
//!
//! 口径与 `docs/ACTION-TRANSLATION-MYSQL.md` 一致：节点名/字段名尽量与 TiDB
//! 上游一致（`SelectStmt`/`SelectField`/`FieldList`/`ColumnName`/
//! `ColumnNameExpr`/`ValueExpr`/`TableRefsClause`/`Join`/`JoinType`/
//! `OnCondition`/`TableSource`/`TableName`，WHERE 片的
//! `BinaryOperationExpr`/`UnaryOperationExpr`/`ParenthesesExpr`/`IsNullExpr`/
//! `PatternInExpr`/`BetweenExpr`/`PatternLikeOrIlikeExpr`，ORDER/LIMIT 片的
//! `OrderByClause`/`ByItem`/`Limit`/`PositionExpr`，GROUP/HAVING/聚合片的
//! `GroupByClause`/`HavingClause`/`AggregateFuncExpr`，集合运算片的
//! `SetOprStmt`/`SetOprSelectList`/`SetOprType`/`SubqueryExpr`，DML 片的
//! `InsertStmt`/`UpdateStmt`/`DeleteStmt`/`Assignment`，算术/一元/函数片的
//! `FuncCallExpr`/`FuncCallExprType` 与 `opcode` 的算术/一元变体，DDL 片的
//! `CreateTableStmt`/`ColumnDef`/`FieldType`/`ColumnOption`/`IndexDef`/
//! `IndexPartSpecification`/`CreateIndexStmt`/`DropTableStmt`/`AlterTableStmt`/
//! `AlterTableSpec`/`TableOption`，CASE/CAST 片的 `CaseExpr`/`WhenClause`/
//! `FuncCastExpr`/`CastFunctionType`（CONVERT 同节点，别名 `FuncConvertExpr`；
//! 类型化字面量是 `FuncCallExpr{FnName: "date"|"time"|"timestamp"}`，见
//! [`typed_literal_name`]）），
//! `model.CIStr` 展平为 `String`（本片不做大小写折叠，见 docs 的“词法偏差”）。
//! 未入本片的字段以 `Option`/`Vec`/默认值显式保留，不静默丢弃。
//!
//! 位置：`offset` 为**字节偏移**（TiDB 的 `Offset int` 同义），取自 `@n.first`。
//! 例外：`Limit` 的 `Offset` 是上游语义字段（offset 表达式），故节点自身的
//! 字节位置改用 `pos`（`OrderByClause`/`ByItem` 同用 `pos`）。`Join` 在 TiDB
//! 没有 `Offset` 字段，故直接使用 `offset`；`OnCondition.offset` 取 `ON`
//! 关键字起点，`Join.offset` / `TableSource.offset` 取对应表引用起点。
//! `SelectField::text` 对应上游 `SelectField.Text`（源文本切片），本片不填充
//! （yyparse 不持有源文本），恒为空串，已记入 docs 偏差。

/// `%union` 的 Rust 镜像：字段名 = 上游 `%type`/`%token` 标签名，供 fork
/// bison 的 `$n`/`$$` 展开（`(yyframe[i]).item` 等）直接投影。
///
/// 标签与上游一一对应：
/// - `<ident>`：`identifier` / `stringLit` 等 token 与 `Identifier` /
///   `FieldAsName` 等非终结符（`String`）；
/// - `<item>`：TiDB 的 `interface{}`（本片用 [`Item`] 枚举收窄）；
/// - `<expr>`：`ast.ExprNode`（[`Expr`]）；
/// - `<statement>`：`ast.StmtNode`（[`Statement`]）。
#[allow(non_camel_case_types)]
#[derive(Clone, Debug, Default)]
pub struct YySymType {
    /// `%type <ident>` / `%token <ident>`
    pub ident: String,
    /// `%type <expr>`
    pub expr: Expr,
    /// `%type <item>` / `%token <item>`
    pub item: Item,
    /// `%type <statement>`
    pub statement: Statement,
}


impl YySymType {
    /// 第十九片：`Item` 载荷的就地收窄访问器——
    /// `yyframe[(n) - 1].take_bool()` 直接在骨架值栈（堆上 Vec）的槽位里
    /// `std::mem::replace` 出载荷，不在 `yyparse` 的栈帧里物化 896 字节的
    /// union 临时（`$n` 的展开 `(mem::take(&mut yyframe[n-1])).item` 会把
    /// 整个 union 放进临时槽——debug 构建下每个动作臂一个，直接顶爆 2 MiB
    /// 解析线程预算，见 docs §1.2/§2）。take 语义与 `$n` 一致：取走后
    /// 槽位回到 `Item::Empty`。载荷不符返回 `None`，由调用动作
    /// `yyerror` + `YYERROR` 显式拒绝（镜像 goyacc 的 `$n.(*ast.T)` 断言）。
    #[inline]
    pub fn take_bool(&mut self) -> Option<bool> {
        self.item.take_bool()
    }
    #[inline]
    pub fn take_int(&mut self) -> Option<i64> {
        self.item.take_int()
    }
    #[inline]
    pub fn take_string(&mut self) -> Option<String> {
        self.item.take_string()
    }
    #[inline]
    pub fn take_strings(&mut self) -> Option<Vec<String>> {
        self.item.take_strings()
    }
    #[inline]
    pub fn take_expr(&mut self) -> Option<Expr> {
        self.item.take_expr()
    }
    #[inline]
    pub fn take_expr_list(&mut self) -> Option<Vec<Expr>> {
        self.item.take_expr_list()
    }
    #[inline]
    pub fn take_rows(&mut self) -> Option<Vec<RowExpr>> {
        self.item.take_rows()
    }
    #[inline]
    pub fn take_table_name(&mut self) -> Option<TableName> {
        self.item.take_table_name()
    }
    #[inline]
    pub fn take_column_name(&mut self) -> Option<ColumnName> {
        self.item.take_column_name()
    }
    #[inline]
    pub fn take_column_names(&mut self) -> Option<Vec<ColumnName>> {
        self.item.take_column_names()
    }
    #[inline]
    pub fn take_column_def(&mut self) -> Option<ColumnDef> {
        self.item.take_column_def()
    }
    #[inline]
    pub fn take_column_options(&mut self) -> Option<Vec<ColumnOption>> {
        self.item.take_column_options()
    }
    #[inline]
    pub fn take_index_def(&mut self) -> Option<IndexDef> {
        self.item.take_index_def()
    }
    #[inline]
    pub fn take_index_parts(&mut self) -> Option<Vec<IndexPartSpecification>> {
        self.item.take_index_parts()
    }
    #[inline]
    pub fn take_table_options(&mut self) -> Option<Vec<TableOption>> {
        self.item.take_table_options()
    }
    #[inline]
    pub fn take_alter_spec(&mut self) -> Option<AlterTableSpec> {
        self.item.take_alter_spec()
    }
    #[inline]
    pub fn take_alter_specs(&mut self) -> Option<Vec<AlterTableSpec>> {
        self.item.take_alter_specs()
    }
    #[inline]
    pub fn take_variable_assignments(&mut self) -> Option<Vec<VariableAssignment>> {
        self.item.take_variable_assignments()
    }
    #[inline]
    pub fn take_match_type(&mut self) -> Option<MatchType> {
        self.item.take_match_type()
    }
    #[inline]
    pub fn take_refer_option(&mut self) -> Option<ReferOption> {
        self.item.take_refer_option()
    }
    #[inline]
    pub fn take_reference_def(&mut self) -> Option<ReferenceDef> {
        self.item.take_reference_def()
    }
    #[inline]
    pub fn take_partition_options(&mut self) -> Option<Box<PartitionOptions>> {
        self.item.take_partition_options()
    }
    #[inline]
    pub fn take_partition_method(&mut self) -> Option<Box<PartitionMethod>> {
        self.item.take_partition_method()
    }
    #[inline]
    pub fn take_partition_definition(&mut self) -> Option<PartitionDefinition> {
        self.item.take_partition_definition()
    }
    #[inline]
    pub fn take_partition_definitions(&mut self) -> Option<Vec<PartitionDefinition>> {
        self.item.take_partition_definitions()
    }
    #[inline]
    pub fn take_by_items(&mut self) -> Option<Vec<ByItem>> {
        self.item.take_by_items()
    }
    #[inline]
    pub fn take_assignments(&mut self) -> Option<Vec<Assignment>> {
        self.item.take_assignments()
    }
    #[inline]
    pub fn take_table_names(&mut self) -> Option<Vec<TableName>> {
        self.item.take_table_names()
    }
    #[inline]
    pub fn take_time_unit(&mut self) -> Option<TimeUnit> {
        self.item.take_time_unit()
    }
    #[inline]
    pub fn take_type_tp(&mut self) -> Option<FieldTypeTp> {
        self.item.take_type_tp()
    }
    #[inline]
    pub fn take_field_type(&mut self) -> Option<FieldType> {
        self.item.take_field_type()
    }
    #[inline]
    pub fn take_join(&mut self) -> Option<Join> {
        self.item.take_join()
    }
    #[inline]
    pub fn take_expr_lists(&mut self) -> Option<Vec<Vec<Expr>>> {
        self.item.take_expr_lists()
    }
    #[inline]
    pub fn take_index_key_type(&mut self) -> Option<IndexKeyType> {
        self.item.take_index_key_type()
    }
    #[inline]
    pub fn take_create_table_stmt(&mut self) -> Option<CreateTableStmt> {
        self.item.take_create_table_stmt()
    }
    #[inline]
    pub fn take_op(&mut self) -> Option<Op> {
        self.item.take_op()
    }
    #[inline]
    pub fn take_index_type(&mut self) -> Option<IndexType> {
        self.item.take_index_type()
    }
    #[inline]
    pub fn take_frame_bound(&mut self) -> Option<FrameBound> {
        self.item.take_frame_bound()
    }
    #[inline]
    pub fn take_when_clauses(&mut self) -> Option<Vec<WhenClause>> {
        self.item.take_when_clauses()
    }
    #[inline]
    pub fn take_table_elements(&mut self) -> Option<Vec<TableElement>> {
        self.item.take_table_elements()
    }
    #[inline]
    pub fn take_select_stmt_opts(&mut self) -> Option<SelectStmtOpts> {
        self.item.take_select_stmt_opts()
    }
    #[inline]
    pub fn take_window_spec(&mut self) -> Option<WindowSpec> {
        self.item.take_window_spec()
    }
    #[inline]
    pub fn take_common_table_expr(&mut self) -> Option<CommonTableExpression> {
        self.item.take_common_table_expr()
    }
    #[inline]
    pub fn take_on_delete_update(&mut self) -> Option<(OnDeleteOpt, OnUpdateOpt)> {
        self.item.take_on_delete_update()
    }
    #[inline]
    pub fn take_show_stmt(&mut self) -> Option<ShowStmt> {
        self.item.take_show_stmt()
    }
    #[inline]
    pub fn take_user_identity(&mut self) -> Option<UserIdentity> {
        self.item.take_user_identity()
    }
    #[inline]
    pub fn take_role_identity(&mut self) -> Option<RoleIdentity> {
        self.item.take_role_identity()
    }
    #[inline]
    pub fn take_role_identities(&mut self) -> Option<Vec<RoleIdentity>> {
        self.item.take_role_identities()
    }
    #[inline]
    pub fn take_role_identities_opt(&mut self) -> Option<Vec<RoleIdentity>> {
        self.item.take_role_identities_opt()
    }
    #[inline]
    pub fn take_profile_type(&mut self) -> Option<ProfileType> {
        self.item.take_profile_type()
    }
    #[inline]
    pub fn take_profile_types(&mut self) -> Option<Vec<ProfileType>> {
        self.item.take_profile_types()
    }
    #[inline]
    pub fn take_profile_types_opt(&mut self) -> Option<Vec<ProfileType>> {
        self.item.take_profile_types_opt()
    }
    #[inline]
    pub fn take_limit(&mut self) -> Option<Limit> {
        self.item.take_limit()
    }
    #[inline]
    pub fn take_opt_binary(&mut self) -> Option<OptBinary> {
        self.item.take_opt_binary()
    }
    #[inline]
    pub fn take_index_hint_type(&mut self) -> Option<IndexHintType> {
        self.item.take_index_hint_type()
    }
    #[inline]
    pub fn take_index_hint_scope(&mut self) -> Option<IndexHintScope> {
        self.item.take_index_hint_scope()
    }
    #[inline]
    pub fn take_index_hint(&mut self) -> Option<IndexHint> {
        self.item.take_index_hint()
    }
    #[inline]
    pub fn take_index_hints(&mut self) -> Option<Vec<IndexHint>> {
        self.item.take_index_hints()
    }
    #[inline]
    pub fn take_select_into_option(&mut self) -> Option<SelectIntoOption> {
        self.item.take_select_into_option()
    }
    #[inline]
    pub fn take_database_options(&mut self) -> Option<Vec<DatabaseOption>> {
        self.item.take_database_options()
    }
    #[inline]
    pub fn take_database_option(&mut self) -> Option<DatabaseOption> {
        self.item.take_database_option()
    }
    #[inline]
    pub fn take_table_alias(&mut self) -> Option<TableAlias> {
        self.item.take_table_alias()
    }
    #[inline]
    pub fn take_temporary_keyword(&mut self) -> Option<TemporaryKeyword> {
        self.item.take_temporary_keyword()
    }
    #[inline]
    pub fn take_select_lock_info(&mut self) -> Option<SelectLockInfo> {
        self.item.take_select_lock_info()
    }
    #[inline]
    pub fn take_user_specs(&mut self) -> Option<Vec<UserSpec>> {
        self.item.take_user_specs()
    }
    #[inline]
    pub fn take_user_identities(&mut self) -> Option<Vec<UserIdentity>> {
        self.item.take_user_identities()
    }
    #[inline]
    pub fn take_fulltext_search_modifier(&mut self) -> Option<FulltextSearchModifier> {
        self.item.take_fulltext_search_modifier()
    }
}

/// MySQL 关键字函数名（`FunctionNameConflict`/`FunctionNameOptionalBraces`/
/// `FunctionNameDatetimePrecision`/`FunctionNameDateArithMultiForms` 等）判定；
/// 供模式限定函数 `db.f(...)` 的 `FuncCallExprType` 选择（镜像 TiDB
/// `isInTokenMap` 的函数名子集）。大小写不敏感。
pub fn is_keyword_function_name(name: &str) -> bool {
    let u = name.to_ascii_uppercase();
    matches!(
        u.as_str(),
        "ASCII"
            | "CHARSET"
            | "COALESCE"
            | "COLLATION"
            | "DATE"
            | "DATABASE"
            | "DAY"
            | "HOUR"
            | "IF"
            | "INTERVAL"
            | "LOG"
            | "FORMAT"
            | "LEFT"
            | "MICROSECOND"
            | "MINUTE"
            | "MONTH"
            | "NOW"
            | "POINT"
            | "QUARTER"
            | "REPEAT"
            | "REPLACE"
            | "REVERSE"
            | "RIGHT"
            | "ROW_COUNT"
            | "SECOND"
            | "TIME"
            | "TIMESTAMP"
            | "TRUNCATE"
            | "USER"
            | "WEEK"
            | "YEAR"
            | "CURRENT_USER"
            | "CURRENT_DATE"
            | "CURRENT_ROLE"
            | "UTC_DATE"
            | "TIDB_CURRENT_TSO"
            | "CURRENT_TIME"
            | "CURRENT_TIMESTAMP"
            | "LOCALTIME"
            | "LOCALTIMESTAMP"
            | "UTC_TIME"
            | "UTC_TIMESTAMP"
            | "MOD"
            | "CHAR"
            | "INSERT"
            | "PASSWORD"
            | "DATE_ADD"
            | "DATE_SUB"
            | "ADDDATE"
            | "SUBDATE"
    )
}

/// 解析产物：对应 TiDB `parser.result []ast.StmtNode`（`%parse-param out`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseTree {
    pub stmts: Vec<Statement>,
}

/// 顶层语句（TiDB `ast.StmtNode` 的本片子集）。
///
/// 默认值 [`Statement::Unsupported`] 是**风险哨兵**：任何未翻译动作臂经骨架
/// 默认 `$$ = $1` 落到这里时，`StatementList` 会显式 `yyerror`（不会静默跳过）。
/// [`Statement::Empty`] 只由 `EmptyStmt`（`/* EMPTY */`）显式构造。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Statement {
    /// 未翻译语句族（骨架默认值的落点，由 `StatementList` 响亮拒绝）。
    #[default]
    Unsupported,
    /// 空语句（`EmptyStmt`，对应上游 `$$ = nil`）。
    Empty,
    /// `*ast.SelectStmt`
    Select(Box<SelectStmt>),
    /// `*ast.SetOprStmt`（`UNION`/`INTERSECT`/`EXCEPT` 集合运算语句）。
    SetOpr(Box<SetOprStmt>),
    /// `*ast.InsertStmt`（`INSERT INTO … VALUES …` / `INSERT INTO … SELECT …`）。
    Insert(Box<InsertStmt>),
    /// `*ast.UpdateStmt`（单表 `UPDATE … SET … [WHERE …]`）。
    Update(Box<UpdateStmt>),
    /// `*ast.DeleteStmt`（单表 `DELETE FROM … [WHERE …]`）。
    Delete(Box<DeleteStmt>),
    /// `*ast.CreateTableStmt`（DDL 片）。
    CreateTable(Box<CreateTableStmt>),
    /// `*ast.CreateIndexStmt`（DDL 片）。
    CreateIndex(Box<CreateIndexStmt>),
    /// `*ast.DropTableStmt`（`DROP TABLE` / `DROP VIEW`）。
    DropTable(Box<DropTableStmt>),
    /// `*ast.AlterTableStmt`（DDL 片）。
    AlterTable(Box<AlterTableStmt>),
    /// `*ast.CreateViewStmt`（DDL 类型片：`CREATE [OR REPLACE] VIEW … AS SELECT`）。
    CreateView(Box<CreateViewStmt>),
    /// `*ast.DropIndexStmt`（DDL 剩余片：`DROP INDEX [IF EXISTS] i ON tbl`）。
    DropIndex(Box<DropIndexStmt>),
    /// `*ast.SetStmt`（DDL 剩余片：`SET @a = 1` / `SET [GLOBAL|SESSION] x = 1`
    /// / `SET @@x = 1` 的 `VariableAssignmentList` 子集）。
    Set(Box<SetStmt>),
    /// `*ast.ExplainStmt`（片 39 诊断/元语句族：`EXPLAIN` / `DESCRIBE` /
    /// `DESC`）。
    Explain(Box<ExplainStmt>),
    /// `*ast.ExplainForStmt`（`EXPLAIN [FORMAT=…] FOR CONNECTION id`）。
    ExplainFor(Box<ExplainForStmt>),
    /// `*ast.ShowStmt`（片 39：`SHOW` 族）。
    Show(Box<ShowStmt>),
    /// 片 40：`PREPARE name FROM 'sql'|@var`。
    Prepare(Box<PrepareStmt>),
    /// 片 40：`EXECUTE name [USING @var, …]`。
    Execute(Box<ExecuteStmt>),
    /// 片 40：`DEALLOCATE|DROP PREPARE name`。
    Deallocate(Box<DeallocateStmt>),
    /// 片 40：`ANALYZE TABLE …`。
    AnalyzeTable(Box<AnalyzeTableStmt>),
    /// 片 40：`FLUSH …`。
    Flush(Box<FlushStmt>),
    /// 片 40：`USE db`。
    Use(Box<UseStmt>),
    /// 片 40：`CALL proc[(args)]`。
    Call(Box<CallStmt>),
    /// 片 40：`DO expr, …`。
    Do(Box<DoStmt>),
    /// 片 40：`LOAD DATA …`。
    LoadData(Box<LoadDataStmt>),
    /// 片 40：`GRANT priv ON level TO users`。
    Grant(Box<GrantStmt>),
    /// 片 40：`GRANT PROXY ON user TO users`。
    GrantProxy(Box<GrantProxyStmt>),
    /// 片 40：`GRANT role, … TO users`。
    GrantRole(Box<GrantRoleStmt>),
    /// 片 40：`TRUNCATE [TABLE] tbl`。
    TruncateTable(Box<TruncateTableStmt>),
    /// 片 40：MySQL `CHECK TABLES tbl … [options]`（TiDB 无对应节点，自建镜像）。
    CheckTable(Box<CheckTableStmt>),
    /// 片 40：`LOCK TABLES …`。
    LockTables(Box<LockTablesStmt>),
    /// 片 40：`UNLOCK TABLES`。
    UnlockTables(Box<UnlockTablesStmt>),
    /// 片 40：`BEGIN [WORK]` / `START TRANSACTION …`。
    Begin(Box<BeginStmt>),
    /// 片 40：`COMMIT [WORK] [completion]`。
    Commit(Box<CommitStmt>),
    /// 片 40：`ROLLBACK [WORK] [completion | TO [SAVEPOINT] name]`。
    Rollback(Box<RollbackStmt>),
    /// 片 40：`SAVEPOINT name`。
    Savepoint(Box<SavepointStmt>),
    /// 片 40：`RELEASE SAVEPOINT name`。
    ReleaseSavepoint(Box<ReleaseSavepointStmt>),
    /// 片 41：`CREATE DATABASE|SCHEMA [IF NOT EXISTS] name [options]`。
    CreateDatabase(Box<CreateDatabaseStmt>),
    /// 片 41：`DROP DATABASE|SCHEMA [IF EXISTS] name`。
    DropDatabase(Box<DropDatabaseStmt>),
    /// 片 41：`CREATE USER [IF NOT EXISTS] user_specs`。
    CreateUser(Box<CreateUserStmt>),
    /// 片 41：`DROP USER [IF EXISTS] users`。
    DropUser(Box<DropUserStmt>),
    /// 片 41：`CREATE PROCEDURE [IF NOT EXISTS] name() body`。
    CreateProcedure(Box<CreateProcedureStmt>),
    /// 片 41：`DROP PROCEDURE [IF EXISTS] name`。
    DropProcedure(Box<DropProcedureStmt>),
    /// 片 41：`CREATE FUNCTION [IF NOT EXISTS] name() RETURNS type RETURN expr`。
    CreateFunction(Box<CreateFunctionStmt>),
    /// 片 41：`DROP FUNCTION [IF EXISTS] name`。
    DropFunction(Box<DropFunctionStmt>),
    /// 片 41：`CREATE TRIGGER name time event ON table FOR EACH ROW body`。
    CreateTrigger(Box<CreateTriggerStmt>),
}

impl Statement {
    /// 本片把“可入 `parse_tree.stmts` 的查询语句”统称 select（`StatementList`
    /// 只跳过 `Empty`、拒绝 `Unsupported`）：`SelectStmt` 与 `SetOprStmt` 都算。
    /// DML 片起，DML 另由 [`Statement::is_parsed`] 纳入接收面。
    pub fn is_select(&self) -> bool {
        matches!(self, Statement::Select(_) | Statement::SetOpr(_))
    }

    /// `StatementList` 的接收判据：已直译并可入 `parse_tree.stmts` 的语句
    /// （SELECT / 集合运算 / INSERT / UPDATE / DELETE / DDL）。
    pub fn is_parsed(&self) -> bool {
        self.is_select()
            || matches!(
                self,
                Statement::Insert(_)
                    | Statement::Update(_)
                    | Statement::Delete(_)
                    | Statement::CreateTable(_)
                    | Statement::CreateIndex(_)
                    | Statement::DropTable(_)
                    | Statement::AlterTable(_)
                    | Statement::CreateView(_)
                    | Statement::DropIndex(_)
                    | Statement::Set(_)
                    | Statement::Explain(_)
                    | Statement::ExplainFor(_)
                    | Statement::Show(_)
                    | Statement::Prepare(_)
                    | Statement::Execute(_)
                    | Statement::Deallocate(_)
                    | Statement::AnalyzeTable(_)
                    | Statement::Flush(_)
                    | Statement::Use(_)
                    | Statement::Call(_)
                    | Statement::Do(_)
                    | Statement::LoadData(_)
                    | Statement::Grant(_)
                    | Statement::GrantProxy(_)
                    | Statement::GrantRole(_)
                    | Statement::TruncateTable(_)
                    | Statement::CheckTable(_)
                    | Statement::LockTables(_)
                    | Statement::UnlockTables(_)
                    | Statement::Begin(_)
                    | Statement::Commit(_)
                    | Statement::Rollback(_)
                    | Statement::Savepoint(_)
                    | Statement::ReleaseSavepoint(_)
                    | Statement::CreateDatabase(_)
                    | Statement::DropDatabase(_)
                    | Statement::CreateUser(_)
                    | Statement::DropUser(_)
                    | Statement::CreateProcedure(_)
                    | Statement::DropProcedure(_)
                    | Statement::CreateFunction(_)
                    | Statement::DropFunction(_)
                    | Statement::CreateTrigger(_)
            )
    }

    /// 片 39：MySQL 26.10 的 `EXPLAIN` 可解释语句面（SELECT / 集合运算 /
    /// INSERT / UPDATE / DELETE / REPLACE）。TiDB 语法还含 `AlterTableStmt`
    /// 等，但 MySQL 26.10 对 `EXPLAIN ALTER TABLE …` 报 1064（探针确认），
    /// 动作据此拒绝。
    pub fn is_explainable_mysql(&self) -> bool {
        matches!(
            self,
            Statement::Select(_)
                | Statement::SetOpr(_)
                | Statement::Insert(_)
                | Statement::Update(_)
                | Statement::Delete(_)
        )
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self, Statement::Unsupported)
    }
}

/// TiDB `ast.ExplainStmt`（片 39）。
///
/// 字段镜像上游：`Stmt ast.StmtNode`、`Format string`、`Analyze bool`。
/// `stmt` 用 `Box<Statement>` 避免枚举递归尺寸；`DESCRIBE`/`DESC tbl [col]`
/// 与 `EXPLAIN tbl [col]` 按上游动作包成 `Statement::Show(ShowColumns)`。
/// `offset` 为 `EXPLAIN`/`DESCRIBE`/`DESC` 关键字起始字节偏移（TiDB 节点
/// 无此字段）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExplainStmt {
    /// `Stmt ast.StmtNode`
    pub stmt: Box<Statement>,
    /// `Format string`（缺省 `"row"`，与上游动作一致）。
    pub format: String,
    /// `Analyze bool`（`EXPLAIN ANALYZE …`）。
    pub analyze: bool,
    /// 语句起始字节偏移（TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ExplainForStmt`（片 39：`EXPLAIN [FORMAT=…] FOR CONNECTION id`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExplainForStmt {
    /// `Format string`（缺省 `"row"`）。
    pub format: String,
    /// `ConnectionID uint64`
    pub connection_id: u64,
    /// 语句起始字节偏移（TiDB 节点无此字段）。
    pub offset: usize,
}

/// `ast.ShowStmtType`（片 39 `SHOW` 族目标枚举，名称镜像上游常量）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowStmtType {
    #[default]
    ShowEngines,
    ShowDatabases,
    ShowConfig,
    ShowCharset,
    ShowTables,
    ShowOpenTables,
    ShowTableStatus,
    ShowIndex,
    ShowColumns,
    ShowWarnings,
    ShowErrors,
    ShowVariables,
    ShowStatus,
    ShowBindings,
    ShowCollation,
    ShowTriggers,
    ShowBindingCacheStatus,
    ShowProcedureStatus,
    ShowFunctionStatus,
    ShowEvents,
    ShowPlugins,
    ShowSessionStates,
    ShowStatsExtended,
    ShowStatsMeta,
    ShowStatsHistograms,
    ShowStatsTopN,
    ShowStatsBuckets,
    ShowStatsHealthy,
    ShowStatsLocked,
    ShowHistogramsInFlight,
    ShowColumnStatsUsage,
    ShowAnalyzeStatus,
    ShowBackups,
    ShowRestores,
    ShowPlacement,
    ShowPlacementLabels,
    ShowPlacementForDatabase,
    ShowPlacementForTable,
    ShowPlacementForPartition,
    ShowRegions,
    ShowTableNextRowId,
    ShowImportJobs,
    ShowCreateTable,
    ShowCreateView,
    ShowCreateDatabase,
    ShowCreateSequence,
    ShowCreatePlacementPolicy,
    ShowCreateResourceGroup,
    ShowCreateUser,
    ShowCreateProcedure,
    ShowGrants,
    ShowMasterStatus,
    ShowBinlogStatus,
    ShowReplicaStatus,
    ShowProcessList,
    ShowProfiles,
    ShowProfile,
    ShowPrivileges,
    ShowBuiltins,
}

/// `ast.ProfileType*`（`SHOW PROFILE` 类型）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileType {
    Cpu,
    Memory,
    BlockIo,
    ContextSwitch,
    PageFaults,
    Ipc,
    Swaps,
    Source,
    All,
}

impl ProfileType {
    /// canonical SQL 拼写（`SHOW PROFILE` 类型列表）。
    pub fn sql(self) -> &'static str {
        match self {
            ProfileType::Cpu => "CPU",
            ProfileType::Memory => "MEMORY",
            ProfileType::BlockIo => "BLOCK IO",
            ProfileType::ContextSwitch => "CONTEXT SWITCHES",
            ProfileType::PageFaults => "PAGE FAULTS",
            ProfileType::Ipc => "IPC",
            ProfileType::Swaps => "SWAPS",
            ProfileType::Source => "SOURCE",
            ProfileType::All => "ALL",
        }
    }
}

/// `auth.UserIdentity`（片 39 `SHOW GRANTS` / `SHOW CREATE USER`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserIdentity {
    /// `Username string`
    pub username: String,
    /// `Hostname string`（缺省 `"%"`）
    pub hostname: String,
    /// `CurrentUser bool`
    pub current_user: bool,
}

/// `auth.RoleIdentity`（片 39 `SHOW GRANTS … USING role`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleIdentity {
    /// `Username string`
    pub username: String,
    /// `Hostname string`（缺省 `"%"`）
    pub hostname: String,
}

/// TiDB `ast.ShowStmt`（片 39；字段镜像上游，含所有 `ShowStmt` 动作引用的
/// `Tp/DBName/Table/Column/IndexName/Full/Extended/GlobalScope/
/// CountWarningsOrErrors/Pattern/Where/User/Roles/IfNotExists/
/// ShowProfileTypes/ShowProfileArgs/ShowProfileLimit/ImportJobID/Procedure/
/// ResourceGroupName/Partition` 与 `Flag`；`offset` 为语句起始字节偏移）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShowStmt {
    /// `Tp ShowStmtType`
    pub tp: ShowStmtType,
    /// `DBName string`
    pub db_name: String,
    /// `Table *ast.TableName`
    pub table: Option<TableName>,
    /// `Column *ast.ColumnName`
    pub column: Option<ColumnName>,
    /// `IndexName model.CIStr`
    pub index_name: String,
    /// `Flag bool`（上游字段，镜像保留）。
    pub flag: bool,
    /// `Full bool`
    pub full: bool,
    /// `Extended bool`
    pub extended: bool,
    /// `GlobalScope bool`
    pub global_scope: bool,
    /// `CountWarningsOrErrors bool`
    pub count_warnings_or_errors: bool,
    /// `Pattern *ast.PatternLikeOrIlikeExpr`
    pub pattern: Option<PatternLikeOrIlikeExpr>,
    /// `Where ast.ExprNode`
    pub where_clause: Option<Expr>,
    /// `User *auth.UserIdentity`
    pub user: Option<UserIdentity>,
    /// `Roles []*auth.RoleIdentity`
    pub roles: Vec<RoleIdentity>,
    /// `IfNotExists bool`
    pub if_not_exists: bool,
    /// `ShowProfileTypes []int`
    pub show_profile_types: Vec<ProfileType>,
    /// `ShowProfileArgs *int64`
    pub show_profile_args: Option<i64>,
    /// `ShowProfileLimit *ast.Limit`
    pub show_profile_limit: Option<Limit>,
    /// `ImportJobID *int64`
    pub import_job_id: Option<i64>,
    /// `Procedure *ast.TableName`
    pub procedure: Option<TableName>,
    /// `ResourceGroupName string`
    pub resource_group_name: String,
    /// `Partition model.CIStr`
    pub partition: String,
    /// 语句起始字节偏移（TiDB 节点无此字段）。
    pub offset: usize,
}

/// 片 39：`EXPLAIN FORMAT=…` 的 canonical 归一（大小写不敏感、统一大写；
/// 缺省 `"row"` 由动作直接写入，不经此函数）。
pub fn normalize_explain_format(raw: &str) -> String {
    raw.to_ascii_uppercase()
}

// ===========================================================================
// 片 40：utility / 管理 / 事务语句族 AST（镜像 TiDB ast.* 节点 + MySQL 26.10
// 扩展；`offset` 为语句关键字起始字节偏移，TiDB 节点无此字段）
// ===========================================================================

// ===========================================================================
// 片 41：数据库/例程/触发器/用户语句族 AST
// ===========================================================================

/// `ast.DatabaseOptionType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DatabaseOptionType {
    #[default]
    Charset,
    Collate,
    Encryption,
}

/// TiDB `ast.DatabaseOption`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatabaseOption {
    pub tp: DatabaseOptionType,
    pub value: String,
    pub offset: usize,
}

/// TiDB `ast.CreateDatabaseStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateDatabaseStmt {
    pub if_not_exists: bool,
    pub name: String,
    pub options: Vec<DatabaseOption>,
    pub offset: usize,
}

/// TiDB `ast.DropDatabaseStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropDatabaseStmt {
    pub if_exists: bool,
    pub name: String,
    pub offset: usize,
}

/// TiDB `ast.CreateUserStmt`（用户清单子集；角色创建不进入本片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateUserStmt {
    pub if_not_exists: bool,
    pub users: Vec<UserSpec>,
    pub offset: usize,
}

/// TiDB `ast.DropUserStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropUserStmt {
    pub if_exists: bool,
    pub users: Vec<UserIdentity>,
    pub offset: usize,
}

/// 片 41：`CREATE PROCEDURE`（简单单语句 routine body）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateProcedureStmt {
    pub if_not_exists: bool,
    pub name: TableName,
    pub body: Box<Statement>,
    pub offset: usize,
}

/// TiDB `ast.DropProcedureStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropProcedureStmt {
    pub if_exists: bool,
    pub name: TableName,
    pub offset: usize,
}

/// 片 41：`CREATE FUNCTION`（`RETURN expr` 单语句 routine body）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateFunctionStmt {
    pub if_not_exists: bool,
    pub name: TableName,
    pub returns_type: FieldType,
    pub body: Expr,
    pub offset: usize,
}

/// 片 41：`DROP FUNCTION`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropFunctionStmt {
    pub if_exists: bool,
    pub name: TableName,
    pub offset: usize,
}

/// 片 41：`CREATE TRIGGER`（单语句 trigger body）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTriggerStmt {
    pub name: TableName,
    pub time: String,
    pub event: String,
    pub table: TableName,
    pub body: Box<Statement>,
    pub offset: usize,
}

/// TiDB `ast.PrepareStmt`（`PREPARE name FROM 'sql'|@var`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrepareStmt {
    pub name: String,
    pub sql_text: String,
    pub sql_var: Option<VariableExpr>,
    pub offset: usize,
}

/// TiDB `ast.ExecuteStmt`（`EXECUTE name [USING @var, …]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExecuteStmt {
    pub name: String,
    pub using_vars: Vec<Expr>,
    pub offset: usize,
}

/// TiDB `ast.DeallocateStmt`（`DEALLOCATE|DROP PREPARE name`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeallocateStmt {
    pub name: String,
    pub offset: usize,
}

/// `model.ColumnChoice`（`ANALYZE TABLE` 列选择）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnChoice {
    #[default]
    DefaultChoice,
    AllColumns,
    PredicateColumns,
    ColumnList,
}

/// `ast.HistogramOperation`（`ANALYZE TABLE … HISTOGRAM`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistogramOperation {
    #[default]
    None,
    Update,
    Drop,
}

/// `ast.AnalyzeOptType` 子集。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalyzeOptType {
    NumBuckets,
    NumTopN,
    CMSketchDepth,
    CMSketchWidth,
    NumSamples,
    SampleRate,
}

/// TiDB `ast.AnalyzeOpt`（`WITH n BUCKETS | n TOPN | …`）。
#[derive(Clone, Debug, PartialEq)]
pub struct AnalyzeOpt {
    pub tp: AnalyzeOptType,
    pub value: Expr,
}

/// TiDB `ast.AnalyzeTableStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnalyzeTableStmt {
    pub table_names: Vec<TableName>,
    pub no_write_to_binlog: bool,
    pub column_names: Vec<String>,
    pub column_choice: ColumnChoice,
    pub index_names: Vec<String>,
    pub index_flag: bool,
    pub incremental: bool,
    pub partition_names: Vec<String>,
    pub histogram_operation: HistogramOperation,
    pub analyze_opts: Vec<AnalyzeOpt>,
    pub offset: usize,
}

/// `ast.FlushStmtType`（`FLUSH` 目标族；MySQL 26.10 接受项 + TiDB 保留项）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlushStmtType {
    #[default]
    FlushPrivileges,
    FlushStatus,
    FlushTiDBPlugin,
    FlushHosts,
    FlushLogs,
    FlushTables,
    FlushClientErrorsSummary,
    FlushOptimizerCosts,
    FlushUserResources,
}

/// `ast.LogType`（`FLUSH [type] LOGS`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogType {
    #[default]
    Default,
    Binary,
    Engine,
    Error,
    General,
    Slow,
    Relay,
}

impl LogType {
    pub fn sql(self) -> &'static str {
        match self {
            LogType::Default => "",
            LogType::Binary => "BINARY",
            LogType::Engine => "ENGINE",
            LogType::Error => "ERROR",
            LogType::General => "GENERAL",
            LogType::Slow => "SLOW",
            LogType::Relay => "RELAY",
        }
    }
}

/// TiDB `ast.FlushStmt`（含 MySQL 26.10 的 `FOR EXPORT` 与 `FOR CHANNEL` 扩展）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlushStmt {
    pub tp: FlushStmtType,
    pub no_write_to_binlog: bool,
    pub tables: Vec<TableName>,
    pub read_lock: bool,
    pub for_export: bool,
    pub log_type: LogType,
    pub plugins: Vec<String>,
    pub channel: Option<String>,
    pub offset: usize,
}

/// TiDB `ast.UseStmt`（`USE db`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UseStmt {
    pub db_name: String,
    pub offset: usize,
}

/// TiDB `ast.CallStmt`（`CALL proc[(args)]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallStmt {
    pub procedure: FuncCallExpr,
    pub offset: usize,
}

/// TiDB `ast.DoStmt`（`DO expr, …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoStmt {
    pub exprs: Vec<Expr>,
    pub offset: usize,
}

/// `ast.FileLocRef`（`LOAD DATA LOCAL` 标记）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileLocRef {
    #[default]
    ServerOrRemote,
    Client,
}

/// `ast.OnDuplicateKeyHandlingType`（`LOAD DATA … IGNORE|REPLACE`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnDuplicateKeyHandlingType {
    #[default]
    Error,
    Ignore,
    Replace,
}

/// `ast.FieldItem.Type`（`FIELDS` 项）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldItemType {
    Terminated,
    Enclosed,
    Escaped,
    DefinedNullBy,
}

/// TiDB `ast.FieldItem`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldItem {
    pub tp: FieldItemType,
    pub value: String,
    pub opt_enclosed: bool,
}

impl Default for FieldItemType {
    fn default() -> Self {
        FieldItemType::Terminated
    }
}

/// TiDB `ast.FieldsClause`（`LOAD DATA … FIELDS …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldsClause {
    pub terminated: Option<String>,
    pub enclosed: Option<String>,
    pub opt_enclosed: bool,
    pub escaped: Option<String>,
    pub defined_null_by: Option<String>,
    pub null_value_opt_enclosed: bool,
}

/// TiDB `ast.LinesClause`（`LOAD DATA … LINES …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinesClause {
    pub starting: Option<String>,
    pub terminated: Option<String>,
}

/// TiDB `ast.LoadDataOpt`（`LOAD DATA … WITH option[=value]`）。
#[derive(Clone, Debug, PartialEq)]
pub struct LoadDataOpt {
    pub name: String,
    pub value: Option<Expr>,
}

/// TiDB `ast.ColumnNameOrUserVar`（`LOAD DATA … (col, @var)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnNameOrUserVar {
    pub column_name: Option<ColumnName>,
    pub user_var: Option<VariableExpr>,
}

/// TiDB `ast.LoadDataStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadDataStmt {
    pub low_priority: bool,
    pub file_loc_ref: FileLocRef,
    pub path: String,
    pub format: Option<String>,
    pub on_duplicate: OnDuplicateKeyHandlingType,
    pub table: TableName,
    pub charset: Option<String>,
    pub fields_info: Option<FieldsClause>,
    pub lines_info: Option<LinesClause>,
    pub ignore_lines: Option<u64>,
    pub columns_and_user_vars: Vec<ColumnNameOrUserVar>,
    pub column_assignments: Vec<Assignment>,
    pub columns: Vec<ColumnName>,
    pub options: Vec<LoadDataOpt>,
    pub offset: usize,
}

/// `ast.ObjectTypeType`（`GRANT … ON [TABLE|FUNCTION|PROCEDURE]`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectTypeType {
    #[default]
    None,
    Table,
    Function,
    Procedure,
}

/// `ast.GrantLevelType`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GrantLevelType {
    #[default]
    DB,
    Table,
    Global,
}

/// TiDB `ast.GrantLevel`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrantLevel {
    pub level: GrantLevelType,
    pub db_name: String,
    pub table_name: String,
}

/// 片 40：MySQL 26.10 动态权限名（`SHOW PRIVILEGES` 快照；`GRANT <name> ON …`
/// 里非关键字权限只允许这些名字，未知单标识符 MySQL 报 1064）。
pub fn is_mysql_dynamic_privilege(name: &str) -> bool {
    matches!(
        name.to_ascii_uppercase().as_str(),
        "AUDIT_ABORT_EXEMPT"
            | "FIREWALL_EXEMPT"
            | "OPTIMIZE_LOCAL_TABLE"
            | "ALLOW_NONEXISTENT_DEFINER"
            | "SET_ANY_DEFINER"
            | "SENSITIVE_VARIABLES_OBSERVER"
            | "AUTHENTICATION_POLICY_ADMIN"
            | "GROUP_REPLICATION_STREAM"
            | "FLUSH_PRIVILEGES"
            | "FLUSH_TABLES"
            | "XA_RECOVER_ADMIN"
            | "CONNECTION_ADMIN"
            | "CLONE_ADMIN"
            | "ENCRYPTION_KEY_ADMIN"
            | "INNODB_REDO_LOG_ARCHIVE"
            | "MANAGE_DATA_MASKING_POLICY"
            | "SESSION_VARIABLES_ADMIN"
            | "APPLICATION_PASSWORD_ADMIN"
            | "CREATE_SPATIAL_REFERENCE_SYSTEM"
            | "REPLICATION_SLAVE_ADMIN"
            | "BACKUP_ADMIN"
            | "GROUP_REPLICATION_ADMIN"
            | "SYSTEM_VARIABLES_ADMIN"
            | "BINLOG_ADMIN"
            | "PERSIST_RO_VARIABLES_ADMIN"
            | "TRANSACTION_GTID_TAG"
            | "PASSWORDLESS_USER_ADMIN"
            | "ROLE_ADMIN"
            | "INNODB_REDO_LOG_ENABLE"
            | "RESOURCE_GROUP_USER"
            | "BINLOG_ENCRYPTION_ADMIN"
            | "SERVICE_CONNECTION_ADMIN"
            | "SHOW_ROUTINE"
            | "RESOURCE_GROUP_ADMIN"
            | "SYSTEM_USER"
            | "TABLE_ENCRYPTION_ADMIN"
            | "TELEMETRY_LOG_ADMIN"
            | "FLUSH_STATUS"
            | "REPLICATION_APPLIER"
            | "FLUSH_OPTIMIZER_COSTS"
            | "AUDIT_ADMIN"
            | "FLUSH_USER_RESOURCES"
    )
}

/// `mysql.PrivilegeType`（TiDB `PrivType` 规则族镜像）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrivilegeType {
    #[default]
    All,
    Alter,
    Create,
    CreateUser,
    CreateTablespace,
    Trigger,
    Delete,
    Drop,
    Process,
    Execute,
    Index,
    Insert,
    Select,
    Super,
    ShowDB,
    Update,
    Grant,
    References,
    ReplicationSlave,
    ReplicationClient,
    Usage,
    Reload,
    File,
    Config,
    CreateTmpTable,
    LockTables,
    CreateView,
    ShowView,
    CreateRole,
    DropRole,
    CreateRoutine,
    AlterRoutine,
    Event,
    Shutdown,
}

impl PrivilegeType {
    pub fn sql(self) -> &'static str {
        match self {
            PrivilegeType::All => "ALL PRIVILEGES",
            PrivilegeType::Alter => "ALTER",
            PrivilegeType::Create => "CREATE",
            PrivilegeType::CreateUser => "CREATE USER",
            PrivilegeType::CreateTablespace => "CREATE TABLESPACE",
            PrivilegeType::Trigger => "TRIGGER",
            PrivilegeType::Delete => "DELETE",
            PrivilegeType::Drop => "DROP",
            PrivilegeType::Process => "PROCESS",
            PrivilegeType::Execute => "EXECUTE",
            PrivilegeType::Index => "INDEX",
            PrivilegeType::Insert => "INSERT",
            PrivilegeType::Select => "SELECT",
            PrivilegeType::Super => "SUPER",
            PrivilegeType::ShowDB => "SHOW DATABASES",
            PrivilegeType::Update => "UPDATE",
            PrivilegeType::Grant => "GRANT OPTION",
            PrivilegeType::References => "REFERENCES",
            PrivilegeType::ReplicationSlave => "REPLICATION SLAVE",
            PrivilegeType::ReplicationClient => "REPLICATION CLIENT",
            PrivilegeType::Usage => "USAGE",
            PrivilegeType::Reload => "RELOAD",
            PrivilegeType::File => "FILE",
            PrivilegeType::Config => "CONFIG",
            PrivilegeType::CreateTmpTable => "CREATE TEMPORARY TABLES",
            PrivilegeType::LockTables => "LOCK TABLES",
            PrivilegeType::CreateView => "CREATE VIEW",
            PrivilegeType::ShowView => "SHOW VIEW",
            PrivilegeType::CreateRole => "CREATE ROLE",
            PrivilegeType::DropRole => "DROP ROLE",
            PrivilegeType::CreateRoutine => "CREATE ROUTINE",
            PrivilegeType::AlterRoutine => "ALTER ROUTINE",
            PrivilegeType::Event => "EVENT",
            PrivilegeType::Shutdown => "SHUTDOWN",
        }
    }
}

/// TiDB `ast.PrivElem`（动态权限名放 `symbols`，普通权限走 `priv_`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrivElem {
    pub priv_: PrivilegeType,
    pub cols: Vec<ColumnName>,
    pub symbols: String,
}

/// TiDB `ast.RoleOrPriv`（`GRANT`/`REVOKE` 目标元素）。
#[derive(Clone, Debug, PartialEq)]
pub enum RoleOrPriv {
    Priv(PrivElem),
    Role(RoleIdentity),
    Symbols(String),
}

/// `ast.AuthTokenOrTLSOptionType`（`REQUIRE` 项；MySQL 26.10 GRANT 拒绝）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AuthTokenOrTLSOptionType {
    #[default]
    TlsNone,
    Ssl,
    X509,
    Issuer,
    Subject,
    Cipher,
    San,
    TokenIssuer,
}

/// TiDB `ast.AuthTokenOrTLSOption`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthTokenOrTLSOption {
    pub tp: AuthTokenOrTLSOptionType,
    pub value: String,
    pub offset: usize,
}

/// TiDB `ast.AuthOption`（`IDENTIFIED BY|WITH …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthOption {
    pub auth_string: String,
    pub by_auth_string: bool,
    pub auth_plugin: String,
    pub hash_string: String,
    pub by_hash_string: bool,
    pub offset: usize,
}

/// TiDB `ast.UserSpec`（`user [auth_option]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserSpec {
    pub user: UserIdentity,
    pub auth_opt: Option<AuthOption>,
    pub is_role: bool,
}

/// TiDB `ast.GrantStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantStmt {
    pub privs: Vec<PrivElem>,
    pub object_type: ObjectTypeType,
    pub level: GrantLevel,
    pub users: Vec<UserSpec>,
    pub auth_token_or_tls_options: Vec<AuthTokenOrTLSOption>,
    pub with_grant: bool,
    pub offset: usize,
}

/// TiDB `ast.GrantProxyStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantProxyStmt {
    pub local_user: UserIdentity,
    pub external_users: Vec<UserIdentity>,
    pub with_grant: bool,
    pub offset: usize,
}

/// TiDB `ast.GrantRoleStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrantRoleStmt {
    pub roles: Vec<RoleIdentity>,
    pub users: Vec<UserIdentity>,
    pub offset: usize,
}

/// TiDB `ast.TruncateTableStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TruncateTableStmt {
    pub table: TableName,
    pub offset: usize,
}

/// MySQL 26.10 `CHECK TABLES` 单选项（TiDB v8.5 无对应产生式，自定义镜像）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckTableOption {
    Quick,
    Fast,
    Medium,
    Extended,
    Changed,
    ForUpgrade,
}

impl CheckTableOption {
    pub fn sql(self) -> &'static str {
        match self {
            CheckTableOption::Quick => "QUICK",
            CheckTableOption::Fast => "FAST",
            CheckTableOption::Medium => "MEDIUM",
            CheckTableOption::Extended => "EXTENDED",
            CheckTableOption::Changed => "CHANGED",
            CheckTableOption::ForUpgrade => "FOR UPGRADE",
        }
    }
}

/// MySQL 26.10 `CHECK TABLES`（`CHECK TABLES tbl [, tbl] [option …]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckTableStmt {
    pub tables: Vec<TableName>,
    pub options: Vec<CheckTableOption>,
    pub offset: usize,
}

/// `model.TableLockType`（MySQL 26.10 拒绝 `WRITE LOCAL`，AST 仍镜像上游取值）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableLockType {
    #[default]
    Read,
    ReadLocal,
    Write,
    WriteLocal,
}

impl TableLockType {
    pub fn sql(self) -> &'static str {
        match self {
            TableLockType::Read => "READ",
            TableLockType::ReadLocal => "READ LOCAL",
            TableLockType::Write => "WRITE",
            TableLockType::WriteLocal => "WRITE LOCAL",
        }
    }
}

/// TiDB `ast.TableLock`（`alias` 为 MySQL 26.10 `LOCK TABLES t [AS] a READ` 扩展）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableLock {
    pub table: TableName,
    pub alias: String,
    pub lock_type: TableLockType,
    pub offset: usize,
}

/// TiDB `ast.LockTablesStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LockTablesStmt {
    pub table_locks: Vec<TableLock>,
    pub offset: usize,
}

/// TiDB `ast.UnlockTablesStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnlockTablesStmt {
    pub offset: usize,
}

/// `ast.CompletionType`（事务完成选项）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompletionType {
    #[default]
    Default,
    Chain,
    Release,
}

/// TiDB `ast.Pessimistic`/`ast.Optimistic`（BEGIN 模式；MySQL 26.10 拒绝）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BeginMode {
    #[default]
    Default,
    Pessimistic,
    Optimistic,
}

/// TiDB `ast.AsOfClause`（`AS OF TIMESTAMP expr`；MySQL 26.10 拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AsOfClause {
    pub ts_expr: Expr,
    pub offset: usize,
}

/// MySQL `START TRANSACTION` 特征项（解析中间态 + 校验）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionMode {
    ReadOnly,
    ReadWrite,
    WithConsistentSnapshot,
    CausalConsistencyOnly,
}

/// TiDB `ast.BeginStmt`（`BEGIN` / `START TRANSACTION …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeginStmt {
    pub mode: BeginMode,
    pub read_only: bool,
    pub read_write: bool,
    pub with_consistent_snapshot: bool,
    pub causal_consistency_only: bool,
    pub as_of: Option<AsOfClause>,
    pub offset: usize,
}

/// TiDB `ast.CommitStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommitStmt {
    pub completion_type: CompletionType,
    pub offset: usize,
}

/// TiDB `ast.RollbackStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RollbackStmt {
    pub completion_type: CompletionType,
    pub savepoint_name: String,
    pub offset: usize,
}

/// TiDB `ast.SavepointStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavepointStmt {
    pub name: String,
    pub offset: usize,
}

/// TiDB `ast.ReleaseSavepointStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReleaseSavepointStmt {
    pub name: String,
    pub offset: usize,
}

/// TiDB `ast.WithClause`（`WITH [RECURSIVE] cte, …`）。
///
/// 本片只做**语法结构性**支持：`is_recursive` 按输入记录并参与 canonical
/// 输出，但不校验递归体是否自引用（递归语义留给后续执行/绑定层）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WithClause {
    /// `CTEs []*ast.CommonTableExpression`
    pub ctes: Vec<CommonTableExpression>,
    /// `IsRecursive bool`（`WITH RECURSIVE`）。
    pub is_recursive: bool,
    /// `WITH` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.CommonTableExpression`。
#[derive(Clone, Debug, PartialEq)]
pub struct CommonTableExpression {
    /// `Name model.CIStr`
    pub name: String,
    /// `ColNameList []model.CIStr`（`cte(a, b)` 的列清单；无括号为空）。
    pub col_name_list: Vec<String>,
    /// `Query *ast.SubqueryExpr`
    pub query: SubqueryExpr,
    /// `IsRecursive bool`（由 `WITH RECURSIVE` 传播；结构性字段）。
    pub is_recursive: bool,
    /// CTE 名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.SelectStmt`（本片字段子集）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectStmt {
    /// `SelectStmtOpts`（`SELECT` 后的选项；本片只有空选项）。
    pub select_stmt_opts: SelectStmtOpts,
    /// `Distinct`（由 `SelectStmtOpts.Distinct` 派生）。
    pub distinct: bool,
    /// `Fields *ast.FieldList`
    pub fields: FieldList,
    /// `From *ast.TableRefsClause`（无 FROM 为 `None`）。
    pub from: Option<TableRefsClause>,
    /// `Where ast.ExprNode`（无 WHERE 为 `None`；`WhereClause` 直译）。
    pub where_clause: Option<Expr>,
    /// `GroupBy *ast.GroupByClause`（无 GROUP BY 为 `None`）。
    pub group_by: Option<GroupByClause>,
    /// `Having *ast.HavingClause`（无 HAVING 为 `None`）。
    pub having: Option<HavingClause>,
    /// `WindowSpecs []ast.WindowSpec`（`WINDOW w AS (…)` 定义；无 WINDOW 为空）。
    pub window_specs: Vec<WindowSpec>,
    /// `OrderBy *ast.OrderByClause`（无 ORDER BY 为 `None`）。
    pub order_by: Option<OrderByClause>,
    /// `Limit *ast.Limit`（无 LIMIT 为 `None`）。
    pub limit: Option<Limit>,
    /// `Kind ast.SelectStmtKind`
    pub kind: SelectStmtKind,
    /// `AfterSetOperator *ast.SetOprType`（集合运算里紧邻其前的算子；首项为
    /// `None`）。由 `SetOprClauseList` 动作写入。
    pub after_set_operator: Option<SetOprType>,
    /// `IsInBraces bool`（单独成句的 `(SELECT …)`；集合运算操作数不置位，
    /// 与 TiDB `SubSelect` 一致）。
    pub is_in_braces: bool,
    /// `With *ast.WithClause`（`WITH … SELECT …`；无 WITH 为 `None`）。
    pub with: Option<WithClause>,
    /// `WithBeforeBraces bool`（`WITH … (SELECT …)` 形态：`WITH` 在括号外）。
    /// 递归 CTE 只保留语法结构，不做递归语义校验（见 docs）。
    pub with_before_braces: bool,
    /// `Lists []*ast.RowExpr`（`VALUES ROW(…), …` 语句的行集合；仅
    /// `Kind == Values` 非空，上游同名字段）。
    pub lists: Vec<RowExpr>,
    /// 片 41：`SelectIntoOpt *ast.SelectIntoOption`（`INTO OUTFILE|DUMPFILE|var_list`）。
    pub select_into: Option<SelectIntoOption>,
    /// 片 41：`select_into` 来自 FROM/尾部位置（而非 mid-INTO）；集合运算
    /// 非尾操作数带尾部 INTO 在 MySQL 26.10 是 1064，动作据此拒绝。
    pub select_into_trailing: bool,
    /// 片 41：`LockInfo *ast.SelectLockInfo`（`FOR UPDATE/SHARE` 等）。
    pub lock_info: Option<SelectLockInfo>,
}

/// TiDB `ast.SelectStmtOpts`（本片字段子集）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectStmtOpts {
    /// `SQLCache`（上游空规则置 `true`）。
    pub sql_cache: bool,
    /// `Distinct`。
    pub distinct: bool,
    /// `ExplicitAll`（`SELECT ALL`）。
    pub explicit_all: bool,
    /// `StraightJoin`（`SELECT STRAIGHT_JOIN`；片 39 小项补齐）。
    pub straight_join: bool,
    /// `SQLSmallResult`（`SELECT SQL_SMALL_RESULT`；片 41）。
    pub sql_small_result: bool,
    /// `SQLBigResult`（`SELECT SQL_BIG_RESULT`；片 41）。
    pub sql_big_result: bool,
    /// `SQLBufferResult`（`SELECT SQL_BUFFER_RESULT`；片 41）。
    pub sql_buffer_result: bool,
    /// `CalcFoundRows`（`SELECT SQL_CALC_FOUND_ROWS`；片 41）。
    pub calc_found_rows: bool,
}

impl Default for SelectStmtOpts {
    fn default() -> Self {
        // 对应上游 `SelectStmtOpts: %empty { opt.SQLCache = true; ... }`。
        SelectStmtOpts {
            sql_cache: true,
            distinct: false,
            explicit_all: false,
            straight_join: false,
            sql_small_result: false,
            sql_big_result: false,
            sql_buffer_result: false,
            calc_found_rows: false,
        }
    }
}

/// 片 41：`SELECT … INTO` 目标类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectIntoType {
    /// `ast.SelectIntoOutfile`
    #[default]
    Outfile,
    /// `SELECT ... INTO DUMPFILE`
    Dumpfile,
    /// `SELECT ... INTO @var, local_var`
    Variables,
}

/// 片 41：`SelectStmt.SelectIntoOpt`（`INTO OUTFILE|DUMPFILE|var_list`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectIntoOption {
    /// `Tp`：目标类型。
    pub tp: SelectIntoType,
    /// `FileName string`（OUTFILE/DUMPFILE 文件名）。
    pub file_name: String,
    /// `FieldsInfo *ast.FieldsClause`（OUTFILE 的 FIELDS 子句）。
    pub fields_info: Option<FieldsClause>,
    /// `LinesInfo *ast.LinesClause`（OUTFILE 的 LINES 子句）。
    pub lines_info: Option<LinesClause>,
    /// `Vars []ast.ExprNode`（变量列表：`@var` 或裸标识符）。
    pub vars: Vec<Expr>,
    /// `INTO` 关键字起始字节偏移。
    pub offset: usize,
}

/// 片 41：`ast.SelectLockType`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectLockType {
    #[default]
    ForUpdate,
    ForShare,
    ForUpdateNoWait,
    ForShareNoWait,
    ForUpdateWaitN,
    ForShareSkipLocked,
    ForUpdateSkipLocked,
}

/// 片 41：`ast.SelectLockInfo`（`SelectLockOpt` 载荷）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectLockInfo {
    pub lock_type: SelectLockType,
    pub tables: Vec<TableName>,
    pub wait_sec: u64,
    pub offset: usize,
}

/// TiDB `ast.SelectStmtKind`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectStmtKind {
    /// `ast.SelectStmtKindSelect`（0）
    #[default]
    Select,
    /// `ast.SelectStmtKindTable`（1）
    Table,
    /// `ast.SelectStmtKindValues`（2）
    Values,
}

/// TiDB `ast.SetOprType`（集合运算算子；`ALL` 变体对应上游 `UnionAll` 等）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOprType {
    /// `ast.Union`（`UNION` / `UNION DISTINCT`）
    Union,
    /// `ast.UnionAll`
    UnionAll,
    /// `ast.Except`（`EXCEPT` / `EXCEPT DISTINCT`）
    Except,
    /// `ast.ExceptAll`
    ExceptAll,
    /// `ast.Intersect`（`INTERSECT` / `INTERSECT DISTINCT`）
    Intersect,
    /// `ast.IntersectAll`
    IntersectAll,
}

impl SetOprType {
    /// 上游 `SetOprType.String()`（canonical SQL 拼写）。
    pub fn sql(self) -> &'static str {
        match self {
            SetOprType::Union => "UNION",
            SetOprType::UnionAll => "UNION ALL",
            SetOprType::Except => "EXCEPT",
            SetOprType::ExceptAll => "EXCEPT ALL",
            SetOprType::Intersect => "INTERSECT",
            SetOprType::IntersectAll => "INTERSECT ALL",
        }
    }
}

/// TiDB `ast.SetOprStmt`（`SELECT … UNION SELECT … [_ ORDER BY …] [_ LIMIT …]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetOprStmt {
    /// `SelectList *ast.SetOprSelectList`
    pub select_list: SetOprSelectList,
    /// `OrderBy *ast.OrderByClause`（尾操作数的 ORDER BY 被上提到这里）。
    pub order_by: Option<OrderByClause>,
    /// `Limit *ast.Limit`（尾操作数的 LIMIT 被上提到这里）。
    pub limit: Option<Limit>,
    /// `IsInBraces bool`（顶层 `( … UNION … )`；集合运算操作数不置位）。
    pub is_in_braces: bool,
    /// `With *ast.WithClause`（`WITH … SELECT … UNION …`；无 WITH 为 `None`）。
    pub with: Option<WithClause>,
    /// 首个操作数起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.SetOprSelectList`（集合运算的一个操作数分组）。
///
/// 顶层分组的 `selects` 元素通常是 [`SetOprItem::Select`]；带括号的操作数
/// （`(SELECT …)` / `(… UNION …)`）是嵌套的 [`SetOprItem::SelectList`]，
/// 与 TiDB `SetOprSelectList.Restore` 的括号规则一致。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetOprSelectList {
    /// `Selects []ast.Node`（`*ast.SelectStmt` 或 `*ast.SetOprSelectList`）。
    pub selects: Vec<SetOprItem>,
    /// `AfterSetOperator *ast.SetOprType`（本分组紧邻其前的算子）。
    pub after_set_operator: Option<SetOprType>,
    /// `Limit *ast.Limit`（仅从被括号化的 `SetOprStmt` 解包时携带）。
    pub limit: Option<Limit>,
    /// `OrderBy *ast.OrderByClause`（同上）。
    pub order_by: Option<OrderByClause>,
    /// 分组起始字节偏移（`(` 或首操作数起点；TiDB 节点无此字段）。
    pub offset: usize,
}

impl SetOprSelectList {
    /// `SubqueryExpr` → 分组：复刻上游 `SetOprClause` / `SetOprStmt*` 动作里
    /// `switch x := $n.(*ast.SubqueryExpr).Query.(type)` 的两分支。
    ///
    /// - `SelectStmt`：`Selects = [x]`（`limit`/`order_by` 留在 `SelectStmt`）；
    /// - `SetOprStmt`：解包 `x.SelectList.Selects` 并把 `x.Limit`/`x.OrderBy`
    ///   挂到本分组（上游注释：child setOprStmt's limit and order should also
    ///   make sense）。
    ///
    /// `TableSource`/`Join` 等非查询载荷不在本片用例内，返回 `None` 由动作
    /// 显式拒绝（不静默）。
    pub fn from_subquery(sub: SubqueryExpr) -> Option<SetOprSelectList> {
        match *sub.query {
            ResultSetNode::Select(s) => Some(SetOprSelectList {
                selects: vec![SetOprItem::Select(s)],
                after_set_operator: None,
                limit: None,
                order_by: None,
                offset: sub.offset,
            }),
            ResultSetNode::SetOpr(x) => {
                let SetOprStmt { select_list, order_by, limit, .. } = *x;
                Some(SetOprSelectList {
                    selects: select_list.selects,
                    after_set_operator: None,
                    limit,
                    order_by,
                    offset: sub.offset,
                })
            }
            _ => None,
        }
    }
}

/// TiDB `SetOprSelectList.Selects` 的元素（`*ast.SelectStmt` 或
/// `*ast.SetOprSelectList`）。
#[derive(Clone, Debug, PartialEq)]
pub enum SetOprItem {
    /// `*ast.SelectStmt`
    Select(Box<SelectStmt>),
    /// `*ast.SetOprSelectList`（带括号的操作数，canonical 输出括号）
    SelectList(Box<SetOprSelectList>),
}

impl SetOprItem {
    /// 元素紧邻其前的集合算子（`i != 0` 时用于重建 SQL；首项为 `None`）。
    pub fn after_set_operator(&self) -> Option<SetOprType> {
        match self {
            SetOprItem::Select(s) => s.after_set_operator,
            SetOprItem::SelectList(l) => l.after_set_operator,
        }
    }

    /// 写入算子（`SetOprClauseList` 动作只需改分组首元素）。
    pub fn set_after_set_operator(&mut self, tp: SetOprType) {
        match self {
            SetOprItem::Select(s) => s.after_set_operator = Some(tp),
            SetOprItem::SelectList(l) => l.after_set_operator = Some(tp),
        }
    }
}

/// TiDB `ast.InsertStmt`（DML 片；`INSERT INTO … VALUES …` /
/// `INSERT INTO … SELECT …` / `INSERT INTO … SET …` / `REPLACE INTO …`）。
///
/// 上游字段 `TableHints` 由解析器显式拒绝（`/*+ … */` hint 无词法通道）；
/// `IsReplace`/`IgnoreErr`/`OnDuplicate`/`Setlist`/`Priority`/`PartitionNames`
/// 已直译（`REPLACE [INTO]`、`INSERT IGNORE`、`ON DUPLICATE KEY UPDATE`、
/// `INSERT … SET`、`LOW_PRIORITY/HIGH_PRIORITY/DELAYED`、`PARTITION (…)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InsertStmt {
    /// `Table *ast.TableRefsClause`（单表；`Join{left:TableSource}` 包装，
    /// 与上游 `x.Table = &ast.TableRefsClause{TableRefs: &ast.Join{Left: ts}}`
    /// 同形）。
    pub table: TableRefsClause,
    /// `Columns []*ast.ColumnName`：`None` = 无列清单（上游 `nil`），
    /// `Some(vec![])` = 显式空清单 `INSERT INTO t () …`（上游空切片）。
    pub columns: Option<Vec<ColumnName>>,
    /// `Lists [][]ast.ExprNode`（多行 `VALUES (…), (…)`）。
    pub lists: Vec<Vec<Expr>>,
    /// `Select ast.ResultSetNode`（`INSERT INTO … SELECT …`；与 `Lists` 互斥）。
    pub select: Option<Box<ResultSetNode>>,
    /// `IsReplace bool`（`REPLACE [INTO] …`）。
    pub is_replace: bool,
    /// `IgnoreErr bool`（`INSERT IGNORE …`）。
    pub ignore_err: bool,
    /// `Priority mysql.PriorityEnum`（`INSERT/REPLACE
    /// LOW_PRIORITY|HIGH_PRIORITY|DELAYED`；缺省 [`Priority::NoPriority`]）。
    pub priority: Priority,
    /// `PartitionNames []model.CIStr`（`INSERT … tbl PARTITION (p0, …)`；
    /// 上游同名字段——注意与 [`TableName::partition_names`]（SELECT/DELETE/
    /// UPDATE 路径）分属两处，与上游存储位置一致）。
    pub partition_names: Vec<String>,
    /// `OnDuplicate []*ast.Assignment`（`ON DUPLICATE KEY UPDATE col = expr, …`；
    /// 无该子句为空）。
    pub on_duplicate: Vec<Assignment>,
    /// `Setlist bool`（`INSERT [INTO] t SET col = expr, …`；`Columns` 为左值
    /// 清单、`Lists[0]` 为对应表达式——与上游同形）。
    pub setlist: bool,
    /// `RowAlias string`（`INSERT ... VALUES (...) AS alias ON DUPLICATE ...`；
    /// 无别名空串；片 41）。
    pub row_alias: String,
    /// `INSERT` / `REPLACE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.UpdateStmt`（单表 `UPDATE t SET … [WHERE …] [ORDER BY …]
/// [LIMIT n]` 与多表 `UPDATE t1, t2 SET … [WHERE …]`）。
///
/// `TableHints` 仍由解析器显式拒绝；`IgnoreErr`/`Order`/`Limit`/`Priority`
/// 已直译；多表形态由 `TableRefs` 承载（无 ORDER BY/LIMIT）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateStmt {
    /// `TableRefs *ast.TableRefsClause`
    pub table_refs: TableRefsClause,
    /// `List []*ast.Assignment`
    pub list: Vec<Assignment>,
    /// `Where ast.ExprNode`（无 WHERE 为 `None`）。
    pub where_clause: Option<Expr>,
    /// `Order *ast.OrderByClause`（`UPDATE … ORDER BY …`；无 ORDER BY 为 `None`）。
    pub order: Option<OrderByClause>,
    /// `Limit *ast.Limit`（`UPDATE … LIMIT n`；无 LIMIT 为 `None`）。
    pub limit: Option<Limit>,
    /// `IgnoreErr bool`（`UPDATE IGNORE …`）。
    pub ignore_err: bool,
    /// `Priority mysql.PriorityEnum`（`UPDATE LOW_PRIORITY|HIGH_PRIORITY …`；
    /// 缺省 [`Priority::NoPriority`]。上游无 `DELAYED` 语义但语法允许，
    /// 与上游一致按 DelayedPriority 记录）。
    pub priority: Priority,
    /// `With *ast.WithClause`（`WITH … UPDATE …`；无 WITH 为 `None`）。
    pub with: Option<WithClause>,
    /// `UPDATE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.DeleteStmt`（单表 `DELETE FROM t [WHERE …] [ORDER BY …]
/// [LIMIT n]` 与多表 `DELETE t1, t2 FROM …` / `DELETE FROM t1 USING …`）。
///
/// `TableHints` 仍由解析器显式拒绝；`ForcePriority`/`Quick`/`IgnoreErr`/
/// `IsMultiTable`/`Tables`/`BeforeFrom` 已直译（`LOW_PRIORITY`/`QUICK`/
/// `IGNORE` 修饰与两种多表形态）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteStmt {
    /// `TableRefs *ast.TableRefsClause`
    pub table_refs: TableRefsClause,
    /// `Tables *ast.DeleteTableList`（多表删除的左值表清单；单表为 `None`）。
    pub tables: Option<DeleteTableList>,
    /// `Where ast.ExprNode`（无 WHERE 为 `None`）。
    pub where_clause: Option<Expr>,
    /// `Order *ast.OrderByClause`（`DELETE … ORDER BY …`；无 ORDER BY 为 `None`）。
    pub order: Option<OrderByClause>,
    /// `Limit *ast.Limit`（`DELETE … LIMIT n`；无 LIMIT 为 `None`）。
    pub limit: Option<Limit>,
    /// `With *ast.WithClause`（`WITH … DELETE …`；无 WITH 为 `None`）。
    pub with: Option<WithClause>,
    /// `ForcePriority mysql.PriorityEnum`（`DELETE LOW_PRIORITY …`；缺省
    /// [`Priority::NoPriority`]）。
    pub priority: Priority,
    /// `IsMultiTable bool`（多表删除）。
    pub is_multi_table: bool,
    /// `BeforeFrom bool`（`DELETE t1 FROM …` 为 `true`；`DELETE FROM t1 USING
    /// …` 为 `false`）。多表两种形态的 canonical 重建依赖此字段。
    pub before_from: bool,
    /// `Quick bool`（`DELETE QUICK`）。
    pub quick: bool,
    /// `IgnoreErr bool`（`DELETE IGNORE`）。
    pub ignore_err: bool,
    /// `DELETE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.DeleteTableList`（多表删除左值清单）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteTableList {
    /// `Tables []*ast.TableName`
    pub tables: Vec<TableName>,
}

/// `mysql.PriorityEnum` 的本片镜像（`DELETE`/`INSERT`/`REPLACE`/`UPDATE`
/// 的 `LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED`；DELETE 自 DML/查询杂项片、
/// INSERT/REPLACE/UPDATE 自 DDL 剩余 + 变量/参数片起消费，见
/// `docs/ACTION-TRANSLATION-MYSQL.md` §3.14/§3.17）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    /// `mysql.NoPriority`
    #[default]
    NoPriority,
    /// `mysql.LowPriority`
    LowPriority,
    /// `mysql.HighPriority`
    HighPriority,
    /// `mysql.DelayedPriority`
    DelayedPriority,
}

/// TiDB `ast.Assignment`（`UPDATE … SET col = expr` / `ON DUPLICATE KEY UPDATE`）。
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    /// `Column *ast.ColumnName`
    pub column: ColumnName,
    /// `Expr ast.ExprNode`
    pub expr: Expr,
    /// 列名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.CreateTableStmt`（DDL 类型片）。
///
/// 上游的 `TemporaryKeyword`/`OnDuplicate`/`OnCommitDelete` 由解析器显式
/// 拒绝（`TEMPORARY`、`CREATE TABLE … SELECT` 的 `IGNORE/REPLACE`、
/// `ON COMMIT`）。`Options` 承载表选项族（第十九片起含 `AUTO_INCREMENT`/
/// `COMMENT`/`CHARACTER SET`/`COLLATE`/uint 族/`ROW_FORMAT`）；`Partition`
/// 承载 `PARTITION BY …` 定义族（第十九片子集）。`Select` 为 CTAS
/// （`CREATE TABLE … [AS] SELECT`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateTableStmt {
    /// `TemporaryKeyword ast.TemporaryKeyword`（片 41）
    pub temporary: TemporaryKeyword,
    /// `Table *ast.TableName`
    pub table: TableName,
    /// `ReferTable *ast.TableName`（`CREATE TABLE … [AS] LIKE tbl` /
    /// `CREATE TABLE … LIKE (tbl)` 的源表；无 LIKE 为 `None`。与 `Select`
    /// （CTAS）互斥）。
    pub refer_table: Option<TableName>,
    /// `IfNotExists bool`
    pub if_not_exists: bool,
    /// `Cols []*ast.ColumnDef`
    pub cols: Vec<ColumnDef>,
    /// `Constraints []*ast.Constraint`（PK/UNIQUE/KEY/CHECK/FK，节点名
    /// [`IndexDef`]）
    pub constraints: Vec<IndexDef>,
    /// `Options []*ast.TableOption`（表选项族）
    pub options: Vec<TableOption>,
    /// `Partition *ast.PartitionOptions`（`PARTITION BY …`；无分区子句为
    /// `None`）
    pub partition: Option<Box<PartitionOptions>>,
    /// `Select ast.ResultSetNode`（`CREATE TABLE … SELECT`；CTAS 的查询，
    /// 普通建表为 `None`）
    pub select: Option<Box<ResultSetNode>>,
    /// `CREATE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `ast.TemporaryKeyword`（`CREATE/DROP TEMPORARY TABLE`；片 41）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TemporaryKeyword {
    #[default]
    None,
    Local,
    Global,
}

/// TiDB `ast.PartitionOptions`（`PARTITION BY <method> [PARTITIONS n]
/// [(definitions…)]`；`Sub`/`UpdateIndexes` 不可由本片解析产生——
/// `SUBPARTITION BY`/`UPDATE INDEXES` 显式拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionOptions {
    /// 嵌入的 `PartitionMethod`（本片镜像为命名字段）
    pub method: PartitionMethod,
    /// `Num uint64`（`PARTITIONS n`；缺省 0）
    pub num: u64,
    /// `Definitions []*ast.PartitionDefinition`
    pub definitions: Vec<PartitionDefinition>,
    /// `PARTITION` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.PartitionMethod` 子集（`HASH`/`KEY`/`RANGE`/`LIST`；
/// `SYSTEM_TIME` 为 TiDB 专有，显式拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionMethod {
    /// `Tp model.PartitionType`
    pub tp: PartitionType,
    /// `Linear bool`（`[LINEAR] KEY|HASH`）
    pub linear: bool,
    /// `Expr ast.ExprNode`（`HASH (expr)` / `RANGE (expr)` / `LIST (expr)`）
    pub expr: Option<Expr>,
    /// `ColumnNames []*ast.ColumnName`（`KEY (cols)` /
    /// `RANGE|LIST COLUMNS (cols)`）
    pub column_names: Vec<ColumnName>,
    /// `KeyAlgorithm.Type uint64`（`KEY ALGORITHM = 1|2`；未写为 `None`）
    pub key_algorithm: Option<u64>,
    /// `Num uint64`（`(SUB)PARTITIONS n` 经 `PartitionOpt` 动作写入；
    /// `PartitionOptions.num` 承载顶层值，本字段镜像上游方法内同名字段，
    /// 子分区路径不可达故恒 0）
    pub num: u64,
}

/// `model.PartitionType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartitionType {
    /// `model.PartitionTypeHash`
    #[default]
    Hash,
    /// `model.PartitionTypeKey`
    Key,
    /// `model.PartitionTypeRange`
    Range,
    /// `model.PartitionTypeList`
    List,
}

/// TiDB `ast.PartitionDefinition`（`PARTITION name [VALUES …] [options…]`；
/// `Sub` 子分区不可由本片解析产生——显式拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionDefinition {
    /// `Name model.CIStr`（展平为 String，保留输入拼写）
    pub name: String,
    /// `Clause ast.PartitionDefinitionClause`（`None`/`LessThan`/`In`；
    /// `History`/`Default` 拼写显式拒绝）
    pub clause: PartitionDefinitionClause,
    /// `Options []*ast.TableOption`（`COMMENT`/`ENGINE` 等）
    pub options: Vec<TableOption>,
    /// `PARTITION` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.PartitionDefinitionClause` 子集
/// （`None` / `LessThan` / `In`；`History` 及裸 `DEFAULT` 拼写显式拒绝）。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PartitionDefinitionClause {
    /// `*ast.PartitionDefinitionClauseNone`（无 VALUES 子句——`HASH`/`KEY`
    /// 定义形态）
    #[default]
    None,
    /// `*ast.PartitionDefinitionClauseLessThan{Exprs}`（`VALUES LESS THAN
    /// (expr, …)`；`VALUES LESS THAN MAXVALUE` 镜像为 `[Expr::MaxValue]`）
    LessThan { exprs: Vec<Expr> },
    /// `*ast.PartitionDefinitionClauseIn{Values [][]ExprNode}`
    /// （`VALUES IN (v, (a, b))`；`RowExpr` 按上游动作解包为值组）
    In { values: Vec<Vec<Expr>> },
}

/// TiDB `ast.ColumnDef`（`col_name type [options…]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnDef {
    /// `Name *ast.ColumnName`
    pub name: ColumnName,
    /// `Tp *types.FieldType`
    pub tp: FieldType,
    /// `Options []*ast.ColumnOption`
    pub options: Vec<ColumnOption>,
    /// 列名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `types.FieldType` 的本片子集（TiDB AST 通过 `types.FieldType` 引用）。
///
/// `flen` / `decimal` 用 `-1` 表示上游 `types.UnspecifiedLength`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldType {
    /// `Tp byte`（`mysql.Type*` 的子集）。
    pub tp: FieldTypeTp,
    /// `Flen int`（`-1` = 未指定）。
    pub flen: i64,
    /// `Decimal int`（`-1` = 未指定）。
    pub decimal: i64,
    /// `UNSIGNED` 标志（`FieldOpt` 的 `UNSIGNED`/`ZEROFILL`；CAST 目标
    /// `CAST(x AS UNSIGNED)` 由 `CastType` 置位）。
    pub unsigned: bool,
    /// `ZEROFILL` 标志（`FieldOpt` 的 `ZEROFILL`；隐含 `unsigned`）。
    pub zerofill: bool,
    /// `mysql.BinaryFlag`：`BINARY`/`VARBINARY`/`BLOB` 族与 CAST 目标
    /// `CAST(x AS BINARY)` 置位。用于把 `CHAR`/`BINARY`、`TEXT`/`BLOB`
    /// （同一 `mysql.Type*`）在 canonical 输出里区分开。
    pub binary: bool,
    /// `Elems []string`（`ENUM(...)`/`SET(...)` 的元素清单；其余类型为空）。
    pub elems: Vec<String>,
    /// 类型拼写保留：`LONG VARCHAR`（上游映射 `TypeMediumBlob`，但本仓
    /// canonical 保留原文拼写；`LONG`/`LONG VARBINARY` 等归一为
    /// `MEDIUMTEXT`/`MEDIUMBLOB`）。
    pub long_varchar: bool,
    /// 显式字符集（`CHARACTER SET x` / `CHARSET x`；无为空串）。
    pub charset: String,
    /// 显式排序规则（`COLLATE x`；无为空串）。
    pub collate: String,
    /// 类型关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `mysql.Type*` 子集（DDL 类型矩阵 + CAST 片 `CastType` 的基本类型）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldTypeTp {
    /// `mysql.TypeTiny`：`BOOL` / `BOOLEAN`（flen 1）与 `TINYINT`
    #[default]
    Tiny,
    /// `mysql.TypeShort`（`SMALLINT`）
    Short,
    /// `mysql.TypeInt24`（`MEDIUMINT`）
    Int24,
    /// `mysql.TypeLong`（`INT` / `INTEGER`）
    Long,
    /// `mysql.TypeLonglong`（`BIGINT`；CAST 的 `SIGNED` / `UNSIGNED`）
    Longlong,
    /// `mysql.TypeFloat`（`FLOAT`；`FLOAT(p<=24)` 归一）
    Float,
    /// `mysql.TypeDouble`（`DOUBLE` / `REAL` / `DOUBLE PRECISION`）
    Double,
    /// `mysql.TypeNewDecimal`（`DECIMAL` / `NUMERIC` / `FIXED`）
    NewDecimal,
    /// `mysql.TypeVarchar`（`VARCHAR` / `VARBINARY`）
    Varchar,
    /// `mysql.TypeBlob`（`TEXT` / `BLOB`）
    Blob,
    /// `mysql.TypeTinyBlob`（`TINYTEXT` / `TINYBLOB`）
    TinyBlob,
    /// `mysql.TypeMediumBlob`（`MEDIUMTEXT` / `MEDIUMBLOB`）
    MediumBlob,
    /// `mysql.TypeLongBlob`（`LONGTEXT` / `LONGBLOB`）
    LongBlob,
    /// `mysql.TypeString`（定长 `CHAR(n)` / `BINARY(n)`；CAST 的 `CHAR(n)`）
    String,
    /// `mysql.TypeVarString`（无长度 `CHAR` / `BINARY`；CAST 的 `CHAR`）
    VarString,
    /// `mysql.TypeDate`（CAST 的 `DATE`）
    Date,
    /// `mysql.TypeDuration`（CAST 的 `TIME` / DDL 的 `TIME`）
    Duration,
    /// `mysql.TypeDatetime`（CAST 的 `DATETIME` / DDL 的 `DATETIME`）
    Datetime,
    /// `mysql.TypeTimestamp`（CAST 的 `TIMESTAMP`，本片 adapt 增补臂）
    Timestamp,
    /// `mysql.TypeYear`（`YEAR`；CAST 与 DDL 共用）
    Year,
    /// `mysql.TypeJSON`（`JSON`；CAST 与 DDL 共用）
    Json,
    /// `mysql.TypeEnum`（DDL 的 `ENUM(...)`；`elems` 存元素）
    Enum,
    /// `mysql.TypeSet`（DDL 的 `SET(...)`；`elems` 存元素）
    Set,
    /// `mysql.TypeBit`（DDL 的 `BIT[(n)]`；默认 flen=1）
    Bit,
    /// `mysql.TypeTiDBVectorFloat32`（DDL 的 `VECTOR[(n)]`；MySQL 26.10
    /// 接受该列类型；CAST 目标仍显式拒绝）
    Vector,
    /// `mysql.TypeGeometry`（`GEOMETRY`）
    Geometry,
    /// `mysql.TypeGeometry` 的 `POINT`
    Point,
    /// `LINESTRING`
    LineString,
    /// `POLYGON`
    Polygon,
    /// `MULTIPOINT`
    MultiPoint,
    /// `MULTILINESTRING`
    MultiLineString,
    /// `MULTIPOLYGON`
    MultiPolygon,
    /// `GEOMETRYCOLLECTION`
    GeometryCollection,
}

impl FieldTypeTp {
    /// `mysql.GetDefaultFieldLengthAndDecimalForCast` 的本片镜像（TiDB v8.5
    /// `pkg/parser/mysql/util.go` 的 `defaultLengthAndDecimalForCast`）。
    ///
    /// 未列出的类型（`TypeVarString`/`TypeVarchar`/`TypeBlob`/`TypeYear`
    /// /`TypeTiny`/`TypeLong` 等）返回 `(-1, -1)`，即保持
    /// `types.UnspecifiedLength`。
    pub fn default_flen_decimal_for_cast(self) -> (i64, i64) {
        match self {
            FieldTypeTp::String => (0, -1),
            FieldTypeTp::Date => (10, 0),
            FieldTypeTp::Datetime => (19, 0),
            FieldTypeTp::NewDecimal => (10, 0),
            FieldTypeTp::Duration => (10, 0),
            FieldTypeTp::Longlong => (22, 0),
            FieldTypeTp::Double => (22, -1),
            FieldTypeTp::Float => (12, -1),
            FieldTypeTp::Json => (4194304, 0),
            // 本片 adapt 增补：`TypeTimestamp` 不在 TiDB 的 CAST 默认表里；
            // 取 (19, 0) 使 `TIMESTAMP` 与 `TIMESTAMP(0)` 同构（同 DATETIME）。
            FieldTypeTp::Timestamp => (19, 0),
            // `TypeYear` 不在上游默认表（`GetDefaultFieldLengthAndDecimalForCast`
            // 返回 (-1, -1)），保持未指定。
            _ => (-1, -1),
        }
    }
}

impl FieldType {
    /// 复刻 CAST/CONVERT 动作里的默认值补齐：`flen`/`decimal` 为
    /// `-1`（`types.UnspecifiedLength`）时替换为
    /// [`FieldTypeTp::default_flen_decimal_for_cast`] 的值。
    pub fn apply_cast_defaults(&mut self) {
        let (flen, decimal) = self.tp.default_flen_decimal_for_cast();
        if self.flen == -1 {
            self.flen = flen;
        }
        if self.decimal == -1 {
            self.decimal = decimal;
        }
    }
}

/// TiDB `ast.ColumnOption`（`AUTO_INCREMENT`/`NOT NULL`/`NULL`/`DEFAULT`/
/// `PRIMARY KEY`/`UNIQUE`/`CHECK`/生成列 `AS (expr)`/`COMMENT`/列级
/// `REFERENCES`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnOption {
    /// `Tp ast.ColumnOptionType`
    pub tp: ColumnOptionType,
    /// `StrValue string`（`COLLATE` 的排序规则名等字符串载荷）。
    pub str_value: String,
    /// `Expr ast.ExprNode`（`DEFAULT` 的默认值 / `CHECK` 的谓词 /
    /// 生成列的 `AS (expr)` / `COMMENT` 的字符串字面量）。
    pub expr: Option<Expr>,
    /// `ConstraintName string`（列级 `CONSTRAINT name CHECK (…)`）。
    pub constraint_name: String,
    /// `Enforced bool`（`CHECK … [NOT] ENFORCED`；非 CHECK 选项恒 `false`）。
    pub enforced: bool,
    /// `Stored bool`（生成列：`STORED` 为 `true`、`VIRTUAL`/缺省为 `false`；
    /// 非 `Generated` 选项恒 `false`）。
    pub stored: bool,
    /// `Refer *ast.ReferenceDef`（列级 `REFERENCES tbl (cols) …`；
    /// 非 `Reference` 选项恒 `None`）。
    pub refer: Option<ReferenceDef>,
    /// 选项起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `ast.ColumnOptionType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnOptionType {
    /// `ast.ColumnOptionNotNull`
    #[default]
    NotNull,
    /// `ast.ColumnOptionNull`
    Null,
    /// `ast.ColumnOptionDefaultValue`
    DefaultValue,
    /// `ast.ColumnOptionPrimaryKey`
    PrimaryKey,
    /// `ast.ColumnOptionUniqKey`
    UniqKey,
    /// `ast.ColumnOptionAutoIncrement`（`AUTO_INCREMENT`）。
    AutoIncrement,
    /// `ast.ColumnOptionCheck`（列级 `CHECK (expr)`）。
    Check,
    /// `ast.ColumnOptionGenerated`（生成列 `AS (expr)`）。
    Generated,
    /// `ast.ColumnOptionComment`（列注释 `COMMENT '…'`）。
    Comment,
    /// `ast.ColumnOptionReference`（列级外键 `REFERENCES tbl (cols) …`）。
    Reference,
    /// `ast.ColumnOptionCollate`（列级 `COLLATE name`；片 41）。
    Collate,
    /// `ast.ColumnOptionOnUpdate`（`ON UPDATE CURRENT_TIMESTAMP`；片 41）。
    OnUpdate,
    /// `ast.ColumnOptionVisible`（`VISIBLE`；片 41）。
    Visible,
    /// `ast.ColumnOptionInvisible`（`INVISIBLE`；片 41）。
    Invisible,
}

/// TiDB `ast.Constraint` 的索引/检查/外键约束子集（`PRIMARY KEY` /
/// `UNIQUE` / `KEY` / `CHECK` / `FOREIGN KEY … REFERENCES`）。
///
/// 命名说明：任务与账本用 `IndexDef` 指代本节点；字段与 TiDB
/// `ast.Constraint` 对齐（`Tp`/`Name`/`Keys`/`Expr`/`Enforced`/
/// `IfNotExists`/`IsEmptyIndex`/`Refer`）。
/// 类型别名 [`Constraint`] 保留 TiDB 命名入口。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexDef {
    /// `Tp ast.ConstraintType`（本片 `PrimaryKey`/`Uniq`/`Index`/`Check`/
    /// `ForeignKey`）
    pub tp: IndexDefType,
    /// `Name string`（`CONSTRAINT name …` 或 `KEY name (…)` 的索引名）
    pub name: String,
    /// `IfNotExists bool`
    pub if_not_exists: bool,
    /// `Keys []*ast.IndexPartSpecification`
    pub keys: Vec<IndexPartSpecification>,
    /// `Expr ast.ExprNode`（表级 `CHECK (expr)` 的谓词；索引约束为 `None`）。
    pub expr: Option<Expr>,
    /// `Enforced bool`（`CHECK … [NOT] ENFORCED`；索引约束恒 `false`）。
    pub enforced: bool,
    /// `IsEmptyIndex bool`（上游 `NullString.Empty` 的展平：空名视为空索引）
    pub is_empty_index: bool,
    /// `Refer *ast.ReferenceDef`（`FOREIGN KEY … REFERENCES tbl (cols)
    /// [MATCH …] [ON DELETE|UPDATE …]`；非外键约束恒 `None`）。
    pub refer: Option<ReferenceDef>,
    /// 约束/索引定义起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB 命名入口：`ast.Constraint`。
pub type Constraint = IndexDef;

/// `ast.ConstraintType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexDefType {
    /// `ast.ConstraintPrimaryKey`
    #[default]
    PrimaryKey,
    /// `ast.ConstraintUniq`
    Uniq,
    /// `ast.ConstraintIndex`
    Index,
    /// `ast.ConstraintCheck`（表级 `CHECK (expr)`）
    Check,
    /// `ast.ConstraintForeignKey`（表级外键）
    ForeignKey,
    /// `ast.ConstraintFulltext`（`FULLTEXT [KEY|INDEX] [name] (cols)`；片 41）
    Fulltext,
}

/// TiDB `ast.MatchType`（外键 `MATCH FULL|PARTIAL|SIMPLE` 子句）。
///
/// 上游动作把 `MATCH` 子句仅记入 AST（engine 端按警告忽略——"The MATCH
/// clause is parsed but ignored by all storage engines."）；canonical 按
/// `ReferenceDef.Restore` 原样重建。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchType {
    /// `ast.MatchNone`（未写 MATCH）
    #[default]
    None,
    /// `ast.MatchFull`
    Full,
    /// `ast.MatchPartial`
    Partial,
    /// `ast.MatchSimple`
    Simple,
}

/// `model.ReferOptionType`（外键 `ON DELETE|UPDATE` 的引用动作）。
///
/// 数值序与上游一致：`NoOption`（0，未写）→ `Restrict` → `Cascade` →
/// `SetNull` → `NoAction` → `SetDefault`。`RESTRICT`/`NO ACTION` 等显式
/// 拼写按写入值还原（canonical 不把 `RESTRICT` 归一成缺省省略——上游
/// Restore 仅在 `ReferOpt != ReferOptionNoOption` 时输出）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReferOption {
    /// `model.ReferOptionNoOption`（未写 `ON DELETE/UPDATE …`）
    #[default]
    NoOption,
    /// `model.ReferOptionRestrict`（`RESTRICT`）
    Restrict,
    /// `model.ReferOptionCascade`（`CASCADE`）
    Cascade,
    /// `model.ReferOptionSetNull`（`SET NULL`）
    SetNull,
    /// `model.ReferOptionNoAction`（`NO ACTION`）
    NoAction,
    /// `model.ReferOptionSetDefault`（`SET DEFAULT`；上游 engine 端按警告
    /// 忽略，AST 照记）
    SetDefault,
}

/// TiDB `ast.OnDeleteOpt`（外键 `ON DELETE <refer opt>`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnDeleteOpt {
    /// `ReferOpt model.ReferOptionType`
    pub refer_opt: ReferOption,
}

/// TiDB `ast.OnUpdateOpt`（外键 `ON UPDATE <refer opt>`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnUpdateOpt {
    /// `ReferOpt model.ReferOptionType`
    pub refer_opt: ReferOption,
}

/// TiDB `ast.ReferenceDef`（外键引用定义：表级
/// `FOREIGN KEY … REFERENCES` 与列级 `REFERENCES` 共用）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReferenceDef {
    /// `Table *ast.TableName`
    pub table: TableName,
    /// `IndexPartSpecifications []*ast.IndexPartSpecification`
    pub index_part_specifications: Vec<IndexPartSpecification>,
    /// `OnDelete *ast.OnDeleteOpt`（上游动作恒构造非 nil——`OnDeleteUpdateOpt`
    /// 缺省臂给空选项；`refer_opt == ReferOption::NoOption` 即“未写”）。
    pub on_delete: OnDeleteOpt,
    /// `OnUpdate *ast.OnUpdateOpt`（同上）
    pub on_update: OnUpdateOpt,
    /// `Match ast.MatchType`（Rust 关键字 `match`，字段名加 `_type` 后缀）
    pub match_type: MatchType,
}

/// TiDB `ast.IndexPartSpecification`（索引键列或表达式键）。
#[derive(Clone, Debug, PartialEq)]
pub struct IndexPartSpecification {
    /// `Column *ast.ColumnName`（表达式键为空）
    pub column: ColumnName,
    /// `Length int`（`-1` = `types.UnspecifiedLength`）
    pub length: i64,
    /// `Desc bool`
    pub desc: bool,
    /// `Expr ast.ExprNode`（函数索引 `((expr))` 的表达式；列键为 `None`，
    /// 与上游同字段——`Expr != nil` 即表达式键）。
    pub expr: Option<Expr>,
    /// 列名/表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

impl Default for IndexPartSpecification {
    fn default() -> Self {
        IndexPartSpecification {
            column: ColumnName::default(),
            length: -1,
            desc: false,
            expr: None,
            offset: 0,
        }
    }
}

/// TiDB `ast.CreateIndexStmt`（`CREATE [UNIQUE] INDEX name ON tbl (col, …)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateIndexStmt {
    /// `IfNotExists bool`
    pub if_not_exists: bool,
    /// `IndexName string`
    pub index_name: String,
    /// `Table *ast.TableName`
    pub table: TableName,
    /// `IndexPartSpecifications []*ast.IndexPartSpecification`
    pub index_part_specifications: Vec<IndexPartSpecification>,
    /// `KeyType ast.IndexKeyType`（本片 `None`/`Unique`）
    pub key_type: IndexKeyType,
    /// `IndexOption.Tp model.IndexType`（`USING BTREE|HASH`——语法里
    /// `IndexTypeOpt`（`ON` 之前）与 `IndexOption: IndexType`（parts 之后）
    /// 两个入口在上游动作里写同一个 `IndexOption.Tp` 字段；缺省
    /// [`IndexType::Invalid`]，canonical 恒输出 `ON` 之前的 `USING` 形态）。
    pub index_type: IndexType,
    /// `CREATE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `model.IndexType` 子集（`IndexOption.Tp`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexType {
    /// `model.IndexTypeInvalid`（未写 USING）
    #[default]
    Invalid,
    /// `model.IndexTypeBtree`（`USING BTREE`）
    Btree,
    /// `model.IndexTypeHash`（`USING HASH`）
    Hash,
}

/// `ast.IndexKeyType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexKeyType {
    /// `ast.IndexKeyTypeNone`
    #[default]
    None,
    /// `ast.IndexKeyTypeUnique`
    Unique,
}

/// TiDB `ast.DropTableStmt`（`DROP [TABLE|VIEW] [IF EXISTS] a[, b…]`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropTableStmt {
    /// `TemporaryKeyword ast.TemporaryKeyword`（片 41）
    pub temporary: TemporaryKeyword,
    /// `IfExists bool`
    pub if_exists: bool,
    /// `Tables []*ast.TableName`
    pub tables: Vec<TableName>,
    /// `IsView bool`（`DROP VIEW` 为 `true`）
    pub is_view: bool,
    /// `DROP` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.DropIndexStmt`（`DROP INDEX [IF EXISTS] name ON tbl`；DDL 剩余片）。
///
/// 上游的 `LockAlg`/`IsHypo` 字段由解析器显式拒绝（`ALGORITHM`/`LOCK`
/// 后缀与 `DROP HYPO INDEX`），不进入本节点。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropIndexStmt {
    /// `IfExists bool`
    pub if_exists: bool,
    /// `IndexName string`
    pub index_name: String,
    /// `Table *ast.TableName`
    pub table: TableName,
    /// `DROP` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.SetStmt`（`SET …` 的 `VariableAssignmentList` 子集；DDL 剩余片）。
///
/// 上游其余 `SET` 形态（`SET PASSWORD`/`SET TRANSACTION`/`SET NAMES`/
/// `SET CHARSET`/`SET CONFIG`…）由解析器显式拒绝。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetStmt {
    /// `Variables []*ast.VariableAssignment`
    pub variables: Vec<VariableAssignment>,
    /// `SET` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.VariableAssignment`（`SET` 的单个赋值项）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableAssignment {
    /// `Name string`（用户变量去掉 `@` 后的原文；系统变量小写并去掉
    /// `@@` 与可选 scope 前缀——与上游动作一致。`SET NAMES`/`SET CHARSET`
    /// 用上游特殊名常量 `"SetNAMES"` / `"SetCharset"`（`ast.SetNames`/
    /// `ast.SetCharset` 的字面量，非小写化路径），`IsSystem` 保持 `false`，
    /// 与上游动作同形）。
    pub name: String,
    /// `Value ast.ExprNode`
    pub value: Expr,
    /// `ExtendValue ast.ValueExpr`（`SET NAMES … COLLATE …` 的 collation
    /// 载荷；上游注释 "For SetCharsetStmt, Value is charset, ExtendValue is
    /// collation"。其余形态恒 `None`）。
    pub extend_value: Option<Expr>,
    /// `IsGlobal bool`（`SET GLOBAL …` / `@@global.`）
    pub is_global: bool,
    /// `IsSystem bool`（系统变量赋值为 `true`；`SET @a = …` 为 `false`）
    pub is_system: bool,
    /// 赋值名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.AlterTableStmt`（本片收 `AlterTableSpec` 的 DDL 剩余片子集：
/// `ADD [COLUMN]`（含 FIRST/AFTER）、`MODIFY [COLUMN]`、`CHANGE [COLUMN]`、
/// `DROP [COLUMN|PRIMARY KEY|INDEX|KEY|FOREIGN KEY|CHECK|CONSTRAINT]`、
/// `RENAME [TO|AS|=]`、`RENAME COLUMN`、`RENAME INDEX|KEY`、
/// `ALTER [COLUMN] … SET|DROP DEFAULT`、`ADD <constraint>`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableStmt {
    /// `Table *ast.TableName`
    pub table: TableName,
    /// `Specs []*ast.AlterTableSpec`
    pub specs: Vec<AlterTableSpec>,
    /// `ALTER` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ColumnPosition`（`ADD/MODIFY/CHANGE` 的列位置）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnPosition {
    /// `Tp ast.ColumnPositionType`
    pub tp: ColumnPositionType,
    /// `RelativeColumn model.CIStr`（`AFTER col` 的列名，仅名字部分）。
    pub relative_column: String,
    /// `FIRST` / `AFTER` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `ast.ColumnPositionType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnPositionType {
    /// `ast.ColumnPositionNone`
    #[default]
    None,
    /// `ast.ColumnPositionFirst`
    First,
    /// `ast.ColumnPositionAfter`
    After,
}

/// TiDB `ast.AlterTableSpec`（本片产生 `AddColumns`/`DropColumn`/
/// `AddConstraint` + DDL 剩余片的
/// `ModifyColumn`/`ChangeColumn`/`AlterColumn`/`RenameColumn`/`RenameTable`/
/// `RenameIndex`/`DropIndex`/`DropPrimaryKey`/`DropForeignKey`/`DropCheck`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlterTableSpec {
    /// `Tp ast.AlterTableType`
    pub tp: AlterTableType,
    /// `IfNotExists bool`（`ADD COLUMN/PARTITION IF NOT EXISTS …`）
    pub if_not_exists: bool,
    /// `IfExists bool`（`DROP/MODIFY/CHANGE … IF EXISTS …`）
    pub if_exists: bool,
    /// `NewColumns []*ast.ColumnDef`
    pub new_columns: Vec<ColumnDef>,
    /// `OldColumnName *ast.ColumnName`（`DROP COLUMN` / `CHANGE old new`）
    pub old_column_name: Option<ColumnName>,
    /// `NewColumnName *ast.ColumnName`（`RENAME COLUMN old TO new`）
    pub new_column_name: Option<ColumnName>,
    /// `Constraint *ast.Constraint`（`ADD PRIMARY KEY (…)` /
    /// `ADD CONSTRAINT c CHECK (…)`）。
    pub constraint: Option<IndexDef>,
    /// `Name string`（`DROP INDEX|KEY|FOREIGN KEY|CHECK|CONSTRAINT name` 与
    /// `RENAME INDEX a TO b` 的索引/约束名）。
    pub name: String,
    /// `NewTable *ast.TableName`（`RENAME [TO|AS|=] tbl` /
    /// `EXCHANGE PARTITION p WITH TABLE tbl`）
    pub new_table: Option<TableName>,
    /// `Position *ast.ColumnPosition`（`ADD/MODIFY/CHANGE … FIRST|AFTER col`）
    pub position: Option<ColumnPosition>,
    /// `PartitionNames []model.CIStr`（分区管理族：`DROP/TRUNCATE/REBUILD/
    /// OPTIMIZE/REPAIR PARTITION p0, p1` 与 `EXCHANGE PARTITION p`；
    /// `OnAllPartitions = true` 时为空）
    pub partition_names: Vec<String>,
    /// `PartDefinitions []*ast.PartitionDefinition`
    /// （`ADD PARTITION (PARTITION p …)`）
    pub part_definitions: Vec<PartitionDefinition>,
    /// `Num uint64`（`ADD PARTITION PARTITIONS n` / `COALESCE PARTITION n`）
    pub num: u64,
    /// `OnAllPartitions bool`（`TRUNCATE/REBUILD/OPTIMIZE/REPAIR PARTITION ALL`）
    pub on_all_partitions: bool,
    /// `NoWriteToBinlog bool`（`NO_WRITE_TO_BINLOG`/`LOCAL`；上游 engine 端
    /// 按警告忽略，AST 照记，canonical 原样重建）
    pub no_write_to_binlog: bool,
    /// `WithValidation bool`（`EXCHANGE PARTITION … [WITH|WITHOUT VALIDATION]`；
    /// 缺省 `true`，与上游 `WithValidationOpt` 空臂一致）
    pub with_validation: bool,
    /// `Options []*ast.TableOption`（`ALTER TABLE tbl <表选项>` /
    /// `CONVERT TO CHARACTER SET` 的表选项清单；其余 spec 恒空）
    pub options: Vec<TableOption>,
    /// `ADD` / `DROP` / `RENAME` / `ALTER` / `MODIFY` / `CHANGE` /
    /// `COALESCE` / `TRUNCATE` … 关键字起始字节偏移（`@1.first`；TiDB 节点
    /// 无此字段）。
    pub offset: usize,
}

/// `ast.AlterTableType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlterTableType {
    /// `ast.AlterTableAddColumns`
    #[default]
    AddColumns,
    /// `ast.AlterTableDropColumn`
    DropColumn,
    /// `ast.AlterTableAddConstraint`
    AddConstraint,
    /// `ast.AlterTableModifyColumn`（`MODIFY [COLUMN] [IF EXISTS] def [pos]`）
    ModifyColumn,
    /// `ast.AlterTableChangeColumn`（`CHANGE [COLUMN] [IF EXISTS] old def [pos]`）
    ChangeColumn,
    /// `ast.AlterTableAlterColumn`（`ALTER [COLUMN] col SET DEFAULT v` /
    /// `ALTER [COLUMN] col DROP DEFAULT`）
    AlterColumn,
    /// `ast.AlterTableRenameColumn`（`RENAME COLUMN old TO new`）
    RenameColumn,
    /// `ast.AlterTableRenameTable`（`RENAME [TO|AS|=] tbl`）
    RenameTable,
    /// `ast.AlterTableRenameIndex`（`RENAME INDEX|KEY a TO b`）
    RenameIndex,
    /// `ast.AlterTableDropIndex`（`DROP [INDEX|KEY] [IF EXISTS] name`）
    DropIndex,
    /// `ast.AlterTableDropPrimaryKey`（`DROP PRIMARY KEY`）
    DropPrimaryKey,
    /// `ast.AlterTableDropForeignKey`（`DROP FOREIGN KEY name`）
    DropForeignKey,
    /// `ast.AlterTableDropCheck`（`DROP [CHECK|CONSTRAINT] name`）
    DropCheck,
    /// `ast.AlterTableAddPartitions`（`ADD PARTITION [IF NOT EXISTS]
    /// [NO_WRITE_TO_BINLOG] [(defs…)]` / `… PARTITIONS n`）
    AddPartitions,
    /// `ast.AlterTableCoalescePartitions`（`COALESCE PARTITION [LOCAL] n`）
    CoalescePartitions,
    /// `ast.AlterTableDropPartition`（`DROP PARTITION [IF EXISTS] p0, …`）
    DropPartitions,
    /// `ast.AlterTableTruncatePartition`（`TRUNCATE PARTITION [ALL|p0, …]`）
    TruncatePartitions,
    /// `ast.AlterTableRebuildPartition`（`REBUILD PARTITION [LOCAL]
    /// [ALL|p0, …]`）
    RebuildPartitions,
    /// `ast.AlterTableOptimizePartition`（`OPTIMIZE PARTITION …` 同上形）
    OptimizePartitions,
    /// `ast.AlterTableRepairPartition`（`REPAIR PARTITION …` 同上形）
    RepairPartitions,
    /// `ast.AlterTableExchangePartition`（`EXCHANGE PARTITION p WITH TABLE tbl
    /// [WITH|WITHOUT VALIDATION]`）
    ExchangePartition,
    /// `ast.AlterTableOption`（`ALTER TABLE tbl <表选项族>` /
    /// `ALTER TABLE tbl CONVERT TO CHARACTER SET …`）
    Option,
    /// `ast.AlterTableDisableKeys`（`ALTER TABLE t DISABLE KEYS`；片 41）
    DisableKeys,
    /// `ast.AlterTableEnableKeys`（`ALTER TABLE t ENABLE KEYS`；片 41）
    EnableKeys,
}

/// TiDB `ast.CreateViewStmt`（DDL 类型片：
/// `CREATE [OR REPLACE] VIEW name [(cols)] AS <select>`）。
///
/// `Algorithm`/`Definer`/`Security`/`CheckOption` 的非默认形态由解析器显式
/// 拒绝；canonical 只重建默认形态（`ALGORITHM`/`DEFINER`/`SQL SECURITY` 不
/// 输出，`CheckOption` 在非 `None` 时输出 `WITH … CHECK OPTION`）。
#[derive(Clone, Debug, PartialEq)]
pub struct CreateViewStmt {
    /// `OrReplace bool`
    pub or_replace: bool,
    /// `ViewName *ast.TableName`
    pub view_name: TableName,
    /// `Cols []model.CIStr`（`(a, b)` 视图列清单；无括号为空）。
    pub cols: Vec<String>,
    /// `Select ast.StmtNode`（`SelectStmt` 或 `SetOprStmt`）。
    pub select: Box<ResultSetNode>,
    /// `Algorithm model.ViewAlgorithm`（非默认形态被拒绝，恒 `Undefined`）。
    pub algorithm: ViewAlgorithm,
    /// `Definer *auth.UserIdentity`（非 `CURRENT_USER` 被拒绝，恒 `None`）。
    pub definer: Option<String>,
    /// `Security model.ViewSecurity`（非默认形态被拒绝，恒 `Definer`）。
    pub security: ViewSecurity,
    /// `CheckOption model.ViewCheckOption`（`WITH … CHECK OPTION`；无则 `None`）。
    pub check_option: Option<ViewCheckOption>,
    /// `CREATE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `model.ViewAlgorithm` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewAlgorithm {
    /// `model.AlgorithmUndefined`
    #[default]
    Undefined,
    /// `model.AlgorithmMerge`
    Merge,
    /// `model.AlgorithmTemptable`
    Temptable,
}

/// `model.ViewSecurity` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewSecurity {
    /// `model.SecurityDefiner`
    #[default]
    Definer,
    /// `model.SecurityInvoker`
    Invoker,
}

/// `model.ViewCheckOption` 子集。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewCheckOption {
    /// `model.CheckOptionCascaded`
    Cascaded,
    /// `model.CheckOptionLocal`
    Local,
}

/// `ast.TypeOpt`（`UNSIGNED` / `SIGNED` / `ZEROFILL` 类型修饰）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypeOpt {
    /// `IsUnsigned bool`
    pub unsigned: bool,
    /// `IsZerofill bool`（上游同时置 `IsUnsigned`）
    pub zerofill: bool,
}

/// TiDB `ast.TableOption`（`ENGINE` / `AUTO_INCREMENT = n` / `COMMENT = '…'` /
/// `[DEFAULT] CHARACTER SET [ = ] name` / `[DEFAULT] COLLATE [ = ] name` /
/// `MAX_ROWS`/`MIN_ROWS`/`KEY_BLOCK_SIZE`/`AVG_ROW_LENGTH = n` /
/// `ROW_FORMAT = …`，以及分区定义里的 `ENGINE`/`COMMENT` 复用）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableOption {
    /// `Tp ast.TableOptionType`
    pub tp: TableOptionType,
    /// `TableNames []*ast.TableName`（`UNION = (t1, t2)`；片 41）
    pub table_names: Vec<TableName>,
    /// `StrValue string`（`ENGINE`/`COMMENT`/`CHARSET`/`COLLATE` 的值）
    pub str_value: String,
    /// `UintValue uint64`（`AUTO_INCREMENT`/`MAX_ROWS`/`MIN_ROWS`/
    /// `KEY_BLOCK_SIZE`/`AVG_ROW_LENGTH` 的值与 `ROW_FORMAT` 的上游常量
    /// （Default=0/Dynamic=1/Fixed=2/Compressed=3/Redundant=4/Compact=5）；
    /// `CHARSET` 上游写 `TableOptionCharsetWithoutConvertTo`(0)，
    /// `CONVERT TO` 形态写 `WithConvertTo`(1)）
    pub uint_value: u64,
    /// `BoolValue bool`（`FORCE AUTO_INCREMENT` 的 FORCE 标记；本片把
    /// `FORCE` 形态显式拒绝（TiDB 专有拼写，上游 Restore 用 TiDB 特殊注释
    /// 重建），解析不可产生 `true`）
    pub bool_value: bool,
    /// `Default bool`（`STATS_* = DEFAULT` 类的 DEFAULT 标记；本片解析不
    /// 产生 `true`，仅镜像字段）
    pub default: bool,
    /// 选项关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// `ast.TableOptionType` 子集。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableOptionType {
    /// `ast.TableOptionEngine`
    #[default]
    Engine,
    /// `ast.TableOptionAutoIncrement`（表级 `AUTO_INCREMENT = n`）
    AutoIncrement,
    /// `ast.TableOptionComment`（表/分区 `COMMENT = '…'`）
    Comment,
    /// `ast.TableOptionCharset`（`[DEFAULT] CHARACTER SET [ = ] name`）
    Charset,
    /// `ast.TableOptionCollate`（`[DEFAULT] COLLATE [ = ] name`）
    Collate,
    /// `ast.TableOptionMaxRows`（`MAX_ROWS = n`）
    MaxRows,
    /// `ast.TableOptionMinRows`（`MIN_ROWS = n`）
    MinRows,
    /// `ast.TableOptionKeyBlockSize`（`KEY_BLOCK_SIZE = n`）
    KeyBlockSize,
    /// `ast.TableOptionAvgRowLength`（`AVG_ROW_LENGTH = n`）
    AvgRowLength,
    /// `ast.TableOptionRowFormat`（`ROW_FORMAT = DEFAULT|DYNAMIC|FIXED|
    /// COMPRESSED|REDUNDANT|COMPACT`，值走 `uint_value` 的上游常量镜像）
    RowFormat,
    /// `ast.TableOptionUnion`（`UNION = (t1, t2)`；片 41，MERGE 表）
    Union,
}

/// `TableElement`（`ast.ColumnDef` 或索引约束）。
#[derive(Clone, Debug, PartialEq)]
pub enum TableElement {
    /// `*ast.ColumnDef`
    ColumnDef(ColumnDef),
    /// `*ast.Constraint`（本片 [`IndexDef`]）
    IndexDef(IndexDef),
}

/// TiDB `ast.OrderByClause`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderByClause {
    /// `Items []*ast.ByItem`
    pub items: Vec<ByItem>,
    /// `ORDER` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    ///
    /// 命名说明：TiDB 的 `Limit.Offset` 占用了 `offset` 名，故本文件的
    /// “节点自身字节位置”在本类节点统一叫 `pos`，语义仍同别处的 `offset`。
    pub pos: usize,
}

/// TiDB `ast.ByItem`。
#[derive(Clone, Debug, PartialEq)]
pub struct ByItem {
    /// `Expr ast.ExprNode`（上游会把整数字面量改写为 `*ast.PositionExpr`）。
    pub expr: Expr,
    /// `Desc bool`（缺省 `false` = 升序）。
    pub desc: bool,
    /// `NullOrder bool`（未写 `ASC`/`DESC` 时为 `true`；写了为 `false`）。
    pub null_order: bool,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub pos: usize,
}

impl ByItem {
    /// 复刻上游 `ByItem` 动作：`OrderBy` 里的整数字面量 `int64` 被改写为
    /// `PositionExpr`（`ORDER BY 1` 表示按第 1 列排序）。
    pub fn new(expr: Expr, desc: bool, null_order: bool, pos: usize) -> ByItem {
        let expr = match expr {
            Expr::ValueExpr(ValueExpr { value: Value::Int(n), offset }) => {
                Expr::PositionExpr(PositionExpr { n, pos: offset })
            }
            other => other,
        };
        ByItem { expr, desc, null_order, pos }
    }
}

/// TiDB `ast.GroupByClause`。
///
/// 复用 ORDER BY 片的 [`ByItem`]（上游 `GroupByClause.Items []*ast.ByItem`
/// 与 `OrderByClause.Items` 同型；`GROUP BY 1` 同样被改写成
/// [`PositionExpr`]）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupByClause {
    /// `Items []*ast.ByItem`
    pub items: Vec<ByItem>,
    /// `Rollup bool`（`GROUP BY … WITH ROLLUP`）。
    pub rollup: bool,
    /// `GROUP` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub pos: usize,
}

/// TiDB `ast.HavingClause`。
#[derive(Clone, Debug, PartialEq)]
pub struct HavingClause {
    /// `Expr ast.ExprNode`
    pub expr: Expr,
    /// `HAVING` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.Limit`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit {
    /// `Count ast.ExprNode`（本片恒为 `*ast.ValueExpr` 的非负整数）。
    pub count: Option<Box<Expr>>,
    /// `Offset ast.ExprNode`（`LIMIT offset, count` / `LIMIT count OFFSET offset`）。
    pub offset: Option<Box<Expr>>,
    /// `LIMIT` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub pos: usize,
}

/// TiDB `ast.PositionExpr`（`ORDER BY <整数>` 的位置引用）。
#[derive(Clone, Debug, PartialEq)]
pub struct PositionExpr {
    /// `N int`（本片存 i64，与 `Value::Int` 一致）。
    pub n: i64,
    /// 整数字面量起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub pos: usize,
}

/// TiDB `ast.DefaultExpr`（`DEFAULT` 值标记；DDL 剩余片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefaultExpr {
    /// `Name *ast.ColumnName`（`DEFAULT(col)` 的列名形态；本片只产生无名的
    /// 裸 `DEFAULT`（`VALUES (DEFAULT)` / `… SET col = DEFAULT` /
    /// `ALTER TABLE … SET DEFAULT` 里由上游规则改写），带列名的 `DEFAULT(col)`
    /// 仍显式拒绝）。
    pub name: Option<ColumnName>,
    /// `DEFAULT` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ParamMarkerExpr`（`?` 占位符；DDL 剩余片）。
///
/// 上游 `ast.NewParamMarkerExpr(offset)`：`Offset int` 既是节点字段也是
/// 记录的源偏移（执行层按位置替换参数值），本片同名镜像。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParamMarkerExpr {
    /// `Offset int`：`?` token 的起始字节偏移。
    pub offset: usize,
}

/// TiDB `ast.ValuesExpr`（`VALUES(col)`；片 41）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValuesExpr {
    /// `Column *ast.ColumnNameExpr`
    pub column: ColumnNameExpr,
    /// `VALUES` 关键字起始字节偏移。
    pub offset: usize,
}

/// TiDB `ast.VariableExpr`（`@var` / `@@[global.|session.|local.]var`；
/// DDL 剩余片）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableExpr {
    /// `Name string`（用户变量保留词法原文大小写，仅去掉 `@`；系统变量按
    /// 上游动作 `strings.ToLower` 归一为小写，并去掉 `@@` 与可选的
    /// `global.`/`session.`/`local.` 前缀）。
    pub name: String,
    /// `IsGlobal bool`（`@@global.x` 为 `true`）。
    pub is_global: bool,
    /// `IsSystem bool`（`@@…` 为 `true`；`@user` 为 `false`）。
    pub is_system: bool,
    /// `ExplicitScope bool`（`@@global.`/`@@session.`/`@@local.` 显式写了
    /// 作用域为 `true`；裸 `@@x` 为 `false`。canonical 输出依赖此字段区分
    /// `@@x` 与 `@@session.x`）。
    pub explicit_scope: bool,
    /// `Value ast.ExprNode`（`@var := expr` 赋值表达式的右值；普通引用为
    /// `None`；片 41）。
    pub value: Option<Box<Expr>>,
    /// `@` / `@@` token 起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.TimeUnitType` 子集（`INTERVAL` 算术的时间单位；本片新增）。
///
/// `SQL_TSI_SECOND` 等同义拼写折叠进基础单位（上游动作同款）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeUnit {
    /// `ast.TimeUnitMicrosecond`
    #[default]
    Microsecond,
    /// `ast.TimeUnitSecond`（含 `SQL_TSI_SECOND`）
    Second,
    /// `ast.TimeUnitMinute`（含 `SQL_TSI_MINUTE`）
    Minute,
    /// `ast.TimeUnitHour`（含 `SQL_TSI_HOUR`）
    Hour,
    /// `ast.TimeUnitDay`（含 `SQL_TSI_DAY`）
    Day,
    /// `ast.TimeUnitWeek`（含 `SQL_TSI_WEEK`）
    Week,
    /// `ast.TimeUnitMonth`（含 `SQL_TSI_MONTH`）
    Month,
    /// `ast.TimeUnitQuarter`（含 `SQL_TSI_QUARTER`）
    Quarter,
    /// `ast.TimeUnitYear`（含 `SQL_TSI_YEAR`）
    Year,
    /// `ast.TimeUnitSecondMicrosecond`（`SECOND_MICROSECOND`）
    SecondMicrosecond,
    /// `ast.TimeUnitMinuteMicrosecond`（`MINUTE_MICROSECOND`）
    MinuteMicrosecond,
    /// `ast.TimeUnitMinuteSecond`（`MINUTE_SECOND`）
    MinuteSecond,
    /// `ast.TimeUnitHourMicrosecond`（`HOUR_MICROSECOND`）
    HourMicrosecond,
    /// `ast.TimeUnitHourSecond`（`HOUR_SECOND`）
    HourSecond,
    /// `ast.TimeUnitHourMinute`（`HOUR_MINUTE`）
    HourMinute,
    /// `ast.TimeUnitDayMicrosecond`（`DAY_MICROSECOND`）
    DayMicrosecond,
    /// `ast.TimeUnitDaySecond`（`DAY_SECOND`）
    DaySecond,
    /// `ast.TimeUnitDayMinute`（`DAY_MINUTE`）
    DayMinute,
    /// `ast.TimeUnitDayHour`（`DAY_HOUR`）
    DayHour,
    /// `ast.TimeUnitYearMonth`（`YEAR_MONTH`）
    YearMonth,
}

/// TiDB `ast.TimeUnitExpr`（`INTERVAL n unit` 的单位载荷；本片新增）。
///
/// 只作为 `DATE_ADD`/`DATE_SUB`（`expr ± INTERVAL n unit`）的第三个实参
/// 出现；canonical unparse 因此重建 `INTERVAL …` 拼写。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimeUnitExpr {
    /// `Unit ast.TimeUnitType`
    pub unit: TimeUnit,
}

/// TiDB `ast.PartitionByClause`（窗口 `PARTITION BY …`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartitionByClause {
    /// `Items []*ast.ByItem`（复用 ORDER BY 片 `ByItem`，整数改写为
    /// [`PositionExpr`]）。
    pub items: Vec<ByItem>,
    /// `PARTITION` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.FrameType`（窗口帧单位）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameType {
    /// `ast.Rows`
    #[default]
    Rows,
    /// `ast.Ranges`
    Ranges,
    /// `ast.Groups`
    Groups,
}

impl FrameType {
    /// 上游 `FrameType.String()`（canonical SQL 拼写）。
    pub fn sql(self) -> &'static str {
        match self {
            FrameType::Rows => "ROWS",
            FrameType::Ranges => "RANGE",
            FrameType::Groups => "GROUPS",
        }
    }
}

/// TiDB `ast.FrameBoundType`（帧边界种类）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameBoundType {
    /// `ast.Preceding`（`n PRECEDING` 或 `UNBOUNDED PRECEDING`）
    Preceding,
    /// `ast.CurrentRow`
    #[default]
    CurrentRow,
    /// `ast.Following`（`n FOLLOWING` 或 `UNBOUNDED FOLLOWING`）
    Following,
}

/// TiDB `ast.FrameBound`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameBound {
    /// `Type ast.FrameBoundType`
    pub type_: FrameBoundType,
    /// `UnBounded bool`（`UNBOUNDED PRECEDING/FOLLOWING`）。
    pub unbounded: bool,
    /// `Expr ast.ExprNode`（`n PRECEDING/FOLLOWING` 的 `n`）。
    pub expr: Option<Box<Expr>>,
    /// `Unit ast.TimeUnitType`（`INTERVAL <expr> <unit> PRECEDING/FOLLOWING`
    /// 帧边界；聚合/JOIN 剩余片起直译为 `TimeUnit` 枚举，无 `INTERVAL` 边界
    /// 时为 `None`）。
    pub unit: Option<TimeUnit>,
    /// 边界起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

impl FrameBound {
    /// 上游 `ast.FrameBound{Type: ast.CurrentRow}`（单边界帧的隐含终点）。
    pub fn current_row(offset: usize) -> FrameBound {
        FrameBound {
            type_: FrameBoundType::CurrentRow,
            unbounded: false,
            expr: None,
            unit: None,
            offset,
        }
    }
}

/// TiDB `ast.FrameExtent`（帧起止）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameExtent {
    /// `Start ast.FrameBound`
    pub start: FrameBound,
    /// `End ast.FrameBound`
    pub end: FrameBound,
}

/// TiDB `ast.FrameClause`（`ROWS|RANGE|GROUPS <extent>`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameClause {
    /// `Type ast.FrameType`
    pub type_: FrameType,
    /// `Extent ast.FrameExtent`
    pub extent: FrameExtent,
    /// 帧单位关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.WindowSpec`（`OVER (…)` / `WINDOW name AS (…)`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowSpec {
    /// `Name model.CIStr`（`WINDOW name AS (…)` 的定义名）。
    pub name: String,
    /// `Ref model.CIStr`（`OVER (w …)` 引用的已有窗口名；字段名避让 Rust
    /// 关键字 `ref`）。
    pub ref_name: String,
    /// `OnlyAlias bool`（`OVER w` 的纯别名形态，重建时不加括号）。
    pub only_alias: bool,
    /// `PartitionBy *ast.PartitionByClause`
    pub partition_by: Option<PartitionByClause>,
    /// `OrderBy *ast.OrderByClause`
    pub order_by: Option<OrderByClause>,
    /// `Frame *ast.FrameClause`
    pub frame: Option<FrameClause>,
    /// 窗口名 / 左括号起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.FieldList`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldList {
    /// `Fields []*ast.SelectField`
    pub fields: Vec<SelectField>,
}

/// TiDB `ast.SelectField`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectField {
    /// `Offset int`：字段起始字节偏移（`@1.first`）。
    pub offset: usize,
    /// `WildCard *ast.WildCardField`（`*` / `t.*`）。
    pub wild_card: Option<WildCardField>,
    /// `Expr ast.ExprNode`（普通表达式字段）。
    pub expr: Option<Expr>,
    /// `AsName model.CIStr`（无别名为空串）。
    pub as_name: String,
    /// `Text string`：源文本切片。本片不填充（yyparse 不持有源文本）。
    pub text: String,
}

/// TiDB `ast.WildCardField`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WildCardField {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Table model.CIStr`
    pub table: String,
}

/// TiDB `ast.ExprNode` 的本片子集。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Expr {
    /// 未填充 / 未翻译表达式（骨架默认值；可被到达的未译族显式拒绝）。
    #[default]
    Empty,
    /// `*ast.ValueExpr`
    ValueExpr(ValueExpr),
    /// `*ast.ColumnNameExpr`
    ColumnNameExpr(ColumnNameExpr),
    /// `*ast.BinaryOperationExpr`（比较 / 逻辑 AND、OR）
    BinaryOperationExpr(BinaryOperationExpr),
    /// `*ast.UnaryOperationExpr`（`NOT expr`）
    UnaryOperationExpr(UnaryOperationExpr),
    /// `*ast.ParenthesesExpr`（`( expr )`）
    ParenthesesExpr(ParenthesesExpr),
    /// `*ast.RowExpr`（行构造器 `(a, b)` / `ROW(a, b)`；`IN` 列表元素同用）
    RowExpr(RowExpr),
    /// `*ast.IsNullExpr`（`expr IS [NOT] NULL`）
    IsNullExpr(IsNullExpr),
    /// `*ast.PatternInExpr`（`expr [NOT] IN (list)` / `expr [NOT] IN (SELECT …)`）
    PatternInExpr(PatternInExpr),
    /// `*ast.BetweenExpr`（`expr [NOT] BETWEEN a AND b`）
    BetweenExpr(BetweenExpr),
    /// `*ast.PatternLikeOrIlikeExpr`（`expr [NOT] LIKE pattern [ESCAPE c]`）
    PatternLikeOrIlikeExpr(PatternLikeOrIlikeExpr),
    /// `*ast.MatchAgainst`（片 39：`MATCH (cols) AGAINST (expr [modifier])`）
    MatchAgainst(MatchAgainst),
    /// `*ast.ExistsSubqueryExpr`（`[NOT] EXISTS (SELECT …)`）
    ExistsSubqueryExpr(ExistsSubqueryExpr),
    /// `*ast.CompareSubqueryExpr`（`expr op ANY|SOME|ALL (SELECT …)`）
    CompareSubqueryExpr(CompareSubqueryExpr),
    /// `*ast.AggregateFuncExpr`（`COUNT`/`SUM`/`MIN`/`MAX`/`AVG`）
    AggregateFuncExpr(AggregateFuncExpr),
    /// `*ast.WindowFuncExpr`（窗口函数：聚合窗口、具名窗口函数与普通函数
    /// `f(…) OVER …`；注意上游普通函数本身没有 OVER，后者是 adapt 扩展）
    WindowFuncExpr(WindowFuncExpr),
    /// `*ast.IsTruthExpr`（`expr IS [NOT] TRUE|FALSE`）
    IsTruthExpr(IsTruthExpr),
    /// `*ast.FuncCallExpr`（普通函数调用 `f(args…)`；算术/一元/普通函数片；
    /// CASE/CAST 片的类型化字面量 `DATE '…'` 也用它，见
    /// [`typed_literal_name`]）
    FuncCallExpr(FuncCallExpr),
    /// `*ast.CaseExpr`（`CASE [expr] WHEN … THEN … [ELSE …] END`）
    CaseExpr(CaseExpr),
    /// `*ast.FuncCastExpr`（`CAST(expr AS type)` / `CONVERT(expr, type)`；
    /// TiDB 用同一节点 + `FunctionType` 区分，故 [`FuncConvertExpr`] 是别名）
    FuncCastExpr(FuncCastExpr),
    /// `*ast.SubqueryExpr`（`( SELECT … )`；集合运算片由 `SubSelect` 产生）
    SubqueryExpr(SubqueryExpr),
    /// `*ast.PositionExpr`（`ORDER BY <整数>`；由 `ByItem` 动作改写而来）
    PositionExpr(PositionExpr),
    /// `*ast.TimeUnitExpr`（`INTERVAL n unit` 的单位；`DATE_ADD`/`DATE_SUB`
    /// 第三个实参，算术补全片新增）
    TimeUnitExpr(TimeUnitExpr),
    /// `*ast.DefaultExpr`（`VALUES (DEFAULT)` / `INSERT … SET col = DEFAULT`
    /// 的 DEFAULT 值标记；DDL 剩余片）
    DefaultExpr(DefaultExpr),
    /// `*ast.MaxValueExpr`（分区定义 `VALUES LESS THAN (MAXVALUE)` 的
    /// MAXVALUE 标记；第十九片）
    MaxValue,
    /// `*ast.ParamMarkerExpr`（`?` 占位符；DDL 剩余片；`Offset` 即上游
    /// `NewParamMarkerExpr` 记录的字节偏移）
    ParamMarkerExpr(ParamMarkerExpr),
    /// `*ast.VariableExpr`（`@var` 用户变量 / `@@[global.|session.]var`
    /// 系统变量；DDL 剩余片）
    VariableExpr(VariableExpr),
    /// `*ast.SetCollationExpr`（`expr COLLATE name`；片 38）
    SetCollationExpr(SetCollationExpr),
    /// MySQL UDF/普通函数实参别名 `expr [AS] alias`（`foo(VARIADIC a)` 中
    /// `VARIADIC` 是表达式、`a` 是别名——MySQL `udf_expr: expr select_alias`；
    /// 片 38 adapt 扩展节点）
    UdfExpr(UdfExpr),
    /// `*ast.ValuesExpr`（`VALUES(col)`；片 41）
    ValuesExpr(ValuesExpr),
}

/// TiDB `opcode.Op` 的本片子集（节点名沿用上游 `Op` 字段的取值名；
/// Rust 侧按 Rust 命名习惯写成 `Eq`/`Ne`/...，映射见各变体注释）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Op {
    /// `opcode.LogicAnd`
    #[default]
    LogicAnd,
    /// `opcode.LogicOr`
    LogicOr,
    /// `opcode.LogicXor`
    LogicXor,
    /// `opcode.Not`
    Not,
    /// `opcode.EQ`
    Eq,
    /// `opcode.NE`（`!=` 与 `<>` 同值）
    Ne,
    /// `opcode.LT`
    Lt,
    /// `opcode.LE`
    Le,
    /// `opcode.GT`
    Gt,
    /// `opcode.GE`
    Ge,
    /// `opcode.NullEQ`（`<=>`）
    NullEq,
    /// `opcode.Plus`（二元 `+` 与一元 `+`）
    Plus,
    /// `opcode.Minus`（二元 `-` 与一元 `-`）
    Minus,
    /// `opcode.Mul`（`*`）
    Mul,
    /// `opcode.Div`（`/`；普通除法）
    Div,
    /// `opcode.IntDiv`（`DIV`；整数除法，`*`/`/` 同优先级）
    IntDiv,
    /// `opcode.Mod`（`%`；上游 `MOD` 同值）
    Mod,
    /// `opcode.Or`（`|`；位或，优先级低于比较）
    Or,
    /// `opcode.And`（`&`；位与）
    And,
    /// `opcode.Xor`（`^`；位异或，高于 `*`）
    Xor,
    /// `opcode.LeftShift`（`<<`）
    LeftShift,
    /// `opcode.RightShift`（`>>`）
    RightShift,
    /// `opcode.BitNeg`（一元 `~`）
    BitNeg,
    /// `opcode.Not2`（一元 `!`；区别于 `NOT` 的 `Op::Not`）
    Not2,
}

/// TiDB `ast.BinaryOperationExpr`。
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryOperationExpr {
    /// `Op opcode.Op`
    pub op: Op,
    /// `L ast.ExprNode`
    pub l: Box<Expr>,
    /// `R ast.ExprNode`
    pub r: Box<Expr>,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.UnaryOperationExpr`。
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryOperationExpr {
    /// `Op opcode.Op`
    pub op: Op,
    /// `V ast.ExprNode`
    pub v: Box<Expr>,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ParenthesesExpr`。
#[derive(Clone, Debug, PartialEq)]
pub struct ParenthesesExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// 左括号字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.SetCollationExpr`（片 38：`expr COLLATE name`）。
#[derive(Clone, Debug, PartialEq)]
pub struct SetCollationExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Collate string`（保留词法原文拼写）
    pub collate: String,
    /// 表达式起始字节偏移（`@1.first`）
    pub offset: usize,
}

/// MySQL `udf_expr` 的实参别名节点（片 38；TiDB 无该节点）。
///
/// MySQL 语法 `function_call_generic: IDENT '(' opt_udf_expr_list ')'`，其中
/// `udf_expr: expr select_alias`（`select_alias` 可为 `AS ident` 或裸
/// `ident`/字符串）。`foo(VARIADIC a)` 中 `VARIADIC` 是列引用、`a` 是别名。
#[derive(Clone, Debug, PartialEq)]
pub struct UdfExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `AsName string`（无别名为空串）
    pub as_name: String,
    /// 是否写了显式 `AS`（canonical 保留 `AS`/裸写两种形式）
    pub explicit_as: bool,
    /// 表达式起始字节偏移（`@1.first`）
    pub offset: usize,
}

/// TiDB `ast.RowExpr`（行构造器）。
///
/// 上游两种拼写 `(a, b)` 与 `ROW(a, b)` 产生**同一节点**（不记录拼写），
/// canonical unparse 统一重建为 `(a, b)`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowExpr {
    /// `Values []ast.ExprNode`（至少两项）。
    pub values: Vec<Expr>,
    /// 行构造器起始字节偏移（`(` / `ROW` 起点；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.IsNullExpr`。
#[derive(Clone, Debug, PartialEq)]
pub struct IsNullExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Not bool`（`IS NOT NULL` 为 `true`）。
    pub not: bool,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.PatternInExpr`（值列表与子查询两种形态）。
#[derive(Clone, Debug, PartialEq)]
pub struct PatternInExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Not bool`（`NOT IN` 为 `true`）。
    pub not: bool,
    /// `List []ast.ExprNode`（值列表形态；子查询形态为空）。
    pub list: Vec<Expr>,
    /// `Sel *ast.SubqueryExpr`（`IN (SELECT …)`；值列表形态为 `None`）。
    pub sel: Option<SubqueryExpr>,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.BetweenExpr`。
#[derive(Clone, Debug, PartialEq)]
pub struct BetweenExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Left ast.ExprNode`
    pub left: Box<Expr>,
    /// `Right ast.ExprNode`
    pub right: Box<Expr>,
    /// `Not bool`（`NOT BETWEEN` 为 `true`）。
    pub not: bool,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.PatternLikeOrIlikeExpr`（本片只有 `LIKE`，`ILIKE` 未译）。
#[derive(Clone, Debug, PartialEq)]
pub struct PatternLikeOrIlikeExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Pattern ast.ExprNode`
    pub pattern: Box<Expr>,
    /// `Not bool`（`NOT LIKE` 为 `true`）。
    pub not: bool,
    /// `Escape byte`（缺省 `ESCAPE` 时为 `b'\\'`；非字面量表达式时保持缺省）。
    pub escape: u8,
    /// `ESCAPE <expr>` 非字符串字面量形态的表达式载荷（片 41；如
    /// `ESCAPE CONVERT(TRUE, DATETIME(100))`，canonical 原样重建）。
    pub escape_expr: Option<Box<Expr>>,
    /// `IsLike bool`（`LIKE` 为 `true`，`ILIKE` 为 `false`）。
    pub is_like: bool,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.FulltextSearchModifier`（片 39；上游以位标志表示，
/// `NaturalLanguageMode = 0`、`WithQueryExpansion`、`BooleanMode` 三个语义态）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FulltextSearchModifier {
    /// `ast.FulltextSearchModifierNaturalLanguageMode`（缺省）
    #[default]
    NaturalLanguageMode,
    /// `ast.FulltextSearchModifierWithQueryExpansion`（`WITH QUERY EXPANSION` /
    /// `IN NATURAL LANGUAGE MODE WITH QUERY EXPANSION`）
    WithQueryExpansion,
    /// `ast.FulltextSearchModifierBooleanMode`（`IN BOOLEAN MODE`）
    BooleanMode,
}

/// TiDB `ast.MatchAgainst`（片 39：`MATCH (cols) AGAINST (expr [modifier])`）。
#[derive(Clone, Debug, PartialEq)]
pub struct MatchAgainst {
    /// `ColumnNames []*ast.ColumnName`
    pub column_names: Vec<ColumnName>,
    /// `Against ast.ExprNode`
    pub against: Box<Expr>,
    /// `Modifier FulltextSearchModifier`
    pub modifier: FulltextSearchModifier,
    /// `MATCH` 关键字起始字节偏移（TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ExistsSubqueryExpr`（`[NOT] EXISTS (SELECT …)`）。
///
/// 上游 `Sel.MultiRows`/`Sel.Exists` 不进入本 AST；存在性由节点种类表达。
#[derive(Clone, Debug, PartialEq)]
pub struct ExistsSubqueryExpr {
    /// `Sel *ast.SubqueryExpr`
    pub sel: SubqueryExpr,
    /// `Not bool`（`NOT EXISTS` 为 `true`；上游由 `"NOT" Expression` 翻转）。
    pub not: bool,
    /// `EXISTS` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.CompareSubqueryExpr`（`expr op ANY|SOME|ALL (SELECT …)`）。
///
/// 上游 `R.MultiRows = true` 不进入本 AST。
#[derive(Clone, Debug, PartialEq)]
pub struct CompareSubqueryExpr {
    /// `Op opcode.Op`（比较算子）
    pub op: Op,
    /// `L ast.ExprNode`
    pub l: Box<Expr>,
    /// `R *ast.SubqueryExpr`
    pub r: SubqueryExpr,
    /// `All bool`（`ALL` 为 `true`，`ANY`/`SOME` 为 `false`）。
    pub all: bool,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.AggregateFuncExpr`（`COUNT`/`SUM`/`MIN`/`MAX`/`AVG` 的聚合形态）。
///
/// 带 `OVER` 的聚合在 TiDB 构造 `*ast.WindowFuncExpr`，因此本节点的
/// `distinct` 只用于非窗口聚合；`filter` 是 SQL 标准 `FILTER (WHERE …)` 的
/// adapt 扩展字段（TiDB 节点没有该字段）。
#[derive(Clone, Debug, PartialEq)]
pub struct AggregateFuncExpr {
    /// `F string`：小写函数名（TiDB `ast.AggFuncCount` 等常量同义：
    /// `"count"`/`"sum"`/`"min"`/`"max"`/`"avg"`）。
    pub f: String,
    /// `Args []ast.ExprNode`（`COUNT(*)` 的合成实参为 `ValueExpr(Int(1))`）。
    pub args: Vec<Expr>,
    /// `Distinct bool`（`COUNT(DISTINCT …)` 等；`ALL` 为显式 `false`）。
    pub distinct: bool,
    /// `Order *ast.OrderByClause`（聚合内 `ORDER BY`；仅 `GROUP_CONCAT`
    /// 可由解析产生，其余聚合为 `None`）。
    pub order: Option<OrderByClause>,
    /// `FILTER (WHERE …)` 的过滤条件（adapt 扩展；TiDB 无该字段）。
    pub filter: Option<Box<Expr>>,
    /// 函数名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.WindowFuncExpr`（窗口函数调用）。
///
/// 上游形态：聚合 + `OVER`、`ROW_NUMBER()/RANK()/…` 具名窗口函数，
/// 以及本 adapt 扩展的普通函数 `f(…) OVER …`。`filter` 同为 adapt 扩展
/// （SQL 标准 `FILTER (WHERE …)`，TiDB 无该字段）。
#[derive(Clone, Debug, PartialEq)]
pub struct WindowFuncExpr {
    /// `Name string`（保留词法原文拼写；聚合窗口为小写聚合名，
    /// 具名窗口函数为 `ROW_NUMBER` 等原文）。
    pub name: String,
    /// `Args []ast.ExprNode`
    pub args: Vec<Expr>,
    /// `Distinct bool`（聚合窗口的 `DISTINCT`）。
    pub distinct: bool,
    /// `IgnoreNull bool`（`IGNORE NULLS`；`RESPECT NULLS`/缺省为 `false`）。
    pub ignore_null: bool,
    /// `FromLast bool`（`FROM LAST`；仅 `NTH_VALUE`）。
    pub from_last: bool,
    /// `Spec ast.WindowSpec`
    pub spec: WindowSpec,
    /// `Order *ast.OrderByClause`（聚合内 `ORDER BY`；仅 `GROUP_CONCAT(…)
    /// OVER …` 可由解析产生，其余窗口为 `None`；adapt 扩展——上游窗口
    /// 分支会丢该字段）。
    pub order: Option<OrderByClause>,
    /// `FILTER (WHERE …)` 的过滤条件（adapt 扩展；TiDB 无该字段）。
    pub filter: Option<Box<Expr>>,
    /// 函数名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.IsTruthExpr`（`expr IS [NOT] TRUE|FALSE`）。
#[derive(Clone, Debug, PartialEq)]
pub struct IsTruthExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Not bool`（`IS NOT TRUE/FALSE`）。
    pub not: bool,
    /// `True int64`（`TRUE` 为 `1`，`FALSE` 为 `0`；上游同义）。
    pub true_: i64,
    /// 表达式起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.FuncCallExprType`（函数名类别；本片解析只产生 `Generic`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FuncCallExprType {
    /// `ast.FuncCallExprTypeGeneric`（普通标识符函数名）。
    #[default]
    Generic,
    /// `ast.FuncCallExprTypeKeyword`（关键字函数名，如 `LEFT`/`COALESCE`）。
    Keyword,
}

/// TiDB `ast.FuncCallExpr`（普通函数调用；算术/一元/普通函数片）。
///
/// 本片只产生非聚合、无 `DISTINCT`/`ORDER BY`/`OVER`/`FILTER` 的
/// `f()` / `f(a)` / `f(a, b, …)`；函数名为裸标识符或反引号标识符
/// （`Tp = Generic`，`Schema` 恒为空）。模式限定 `db.f(…)` 与关键字函数名
/// （`COALESCE`/`LEFT` 等）走显式拒绝臂。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FuncCallExpr {
    /// `Tp ast.FuncCallExprType`
    pub tp: FuncCallExprType,
    /// `Schema model.CIStr`（模式限定函数；无模式为空串）。
    pub schema: String,
    /// `FnName model.CIStr`（保留词法原文拼写）。
    pub fn_name: String,
    /// `Args []ast.ExprNode`
    pub args: Vec<Expr>,
    /// `DATE_ADD/DATE_SUB` 是否来自运算符拼写 `expr ± INTERVAL n unit`
    /// （`true` 时 canonical 输出运算符形态；函数调用形态 `false`，输出
    /// `DATE_ADD(a, INTERVAL 1 DAY)`；片 38 adapt 扩展）。
    pub interval_op: bool,
    /// 函数名起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.CaseExpr`（CASE 片；简单 CASE 与搜索 CASE 同节点）。
///
/// 上游字段：`Value ast.ExprNode`（简单 CASE 的被比较表达式；搜索 CASE 为
/// `nil`）、`WhenClauses []*ast.WhenClause`、`ElseClause ast.ExprNode`。
/// TiDB 节点没有位置字段，`offset` 取 `CASE` 关键字起点（`@1.first`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseExpr {
    /// `Value ast.ExprNode`（`None` = 搜索 CASE / 上游 `nil`）。
    pub value: Option<Box<Expr>>,
    /// `WhenClauses []*ast.WhenClause`（语法至少一项）。
    pub when_clauses: Vec<WhenClause>,
    /// `ElseClause ast.ExprNode`（无 `ELSE` 为 `None`）。
    pub else_clause: Option<Box<Expr>>,
    /// `CASE` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.WhenClause`（`WhenClause: "WHEN" Expression "THEN" Expression`）。
#[derive(Clone, Debug, PartialEq)]
pub struct WhenClause {
    /// `Expr ast.ExprNode`（`WHEN` 条件；简单 CASE 里是与 `Value` 比较的值）。
    pub expr: Box<Expr>,
    /// `Result ast.ExprNode`（`THEN` 结果）。
    pub result: Box<Expr>,
    /// `WHEN` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.CastFunctionType`（`FuncCastExpr.FunctionType`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CastFunctionType {
    /// `ast.CastFunction`（`CAST(expr AS type)`）
    #[default]
    CastFunction,
    /// `ast.CastConvertFunction`（`CONVERT(expr, type)`）
    CastConvertFunction,
    /// `ast.CastBinaryOperator`（`BINARY expr`；本片未词法化 `BINARY`，不可达）
    CastBinaryOperator,
}

/// TiDB `ast.FuncCastExpr`（CAST/CONVERT 共用的节点）。
///
/// 上游字段：`Expr ast.ExprNode`、`Tp *types.FieldType`、
/// `FunctionType ast.CastFunctionType`、`ExplicitCharSet bool`、`Array bool`。
/// 本片只产生非 ARRAY、无显式字符集的形态（`ARRAY` 与 `CHAR CHARACTER SET`
/// 显式拒绝），`explicit_charset` 恒 `false`。TiDB 没有独立的 CONVERT 节点，
/// 故 [`FuncConvertExpr`] 是 `FuncCastExpr` 的类型别名。
#[derive(Clone, Debug, PartialEq)]
pub struct FuncCastExpr {
    /// `Expr ast.ExprNode`
    pub expr: Box<Expr>,
    /// `Tp *types.FieldType`（CAST 默认长度/小数位已按上游
    /// `mysql.GetDefaultFieldLengthAndDecimalForCast` 补齐）
    pub tp: FieldType,
    /// `FunctionType ast.CastFunctionType`
    pub function_type: CastFunctionType,
    /// `ExplicitCharSet bool`（目标类型带显式字符集；本片恒 `false`）
    pub explicit_charset: bool,
    /// `CAST` / `CONVERT` 关键字起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB 命名入口：`CONVERT(expr, type)` 在 TiDB 里是
/// `FuncCastExpr{FunctionType: ast.CastConvertFunction}`，没有独立节点。
pub type FuncConvertExpr = FuncCastExpr;

/// 类型化字面量（`DATE '…'` / `TIME '…'` / `TIMESTAMP '…'`）在 TiDB AST 里的
/// 形态：`FuncCallExpr{FnName: "<name>", Args: [ValueExpr(string)]}`，函数名取
/// `ast.DateLiteral` / `ast.TimeLiteral` / `ast.TimestampLiteral` 常量。
///
/// 返回 `Some("<name>")` 表示该小写函数名是类型化字面量的标记；`None` 表示
/// 普通函数调用。unparse 只对“该名 + 单个字符串实参”输出字面量拼写。
pub fn typed_literal_name(fn_name: &str) -> Option<&'static str> {
    match fn_name {
        "date" => Some("DATE"),
        "time" => Some("TIME"),
        "timestamp" => Some("TIMESTAMP"),
        _ => None,
    }
}

/// TiDB `ast.ValueExpr`（`Value interface{}` 展平为 [`Value`]）。
#[derive(Clone, Debug, PartialEq)]
pub struct ValueExpr {
    /// `Value`：字面量值。
    pub value: Value,
    /// 字面量起始字节偏移（`@1.first`；TiDB 节点无此字段，本片用于位置断言）。
    pub offset: usize,
}

/// 字面量值（TiDB `ValueExpr.Value` 的 `interface{}` 子集）。
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `int64`（`intLit`；本片解析为 i64，溢出为词法错误）。
    Int(i64),
    /// `float64`（`floatLit`，保留原文拼写，如 `1e3`）。
    Float(String),
    /// `types.MyDecimal`（`decLit`，保留原文拼写，如 `1.5`）。
    Decimal(String),
    /// `string`（字符串字面量，已解转义）。
    Str(String),
    /// `bool`（`TRUE` / `FALSE`）。
    Bool(bool),
    /// `nil`（`NULL`）。
    Null,
    /// `ast.BinaryLiteral`（`types.BinaryLiteral`）：`0x…` / `X'…'` 十六进制
    /// 二进制串。值为**规范化后的十六进制数字串**（大写、无 `0x` 前缀、
    /// 去掉 `_` 分隔符），canonical unparse 统一重建为 `0x<digits>`。
    Hex(String),
    /// 超出 i64 的整数字面量（保留十进制原文；片 41，MySQL 接受任意长度
    /// 十进制整数，执行层按 UNSIGNED/DECIMAL 归类）。
    BigInt(String),
    /// 带字符集 introducer 的字面量（`_latin1'…'` / `_koi8r x'…'`；片 41）。
    Introduced { charset: String, value: Box<Value> },
}

/// TiDB `ast.ColumnNameExpr`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnNameExpr {
    /// `Name *ast.ColumnName`
    pub name: ColumnName,
    /// 列引用起始字节偏移（`@1.first`）。
    pub offset: usize,
}

/// TiDB `ast.ColumnName`（`model.CIStr` → `String`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnName {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Table model.CIStr`
    pub table: String,
    /// `Name model.CIStr`
    pub name: String,
}

/// TiDB `ast.TableRefsClause`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRefsClause {
    /// `TableRefs *ast.Join`
    pub table_refs: Box<Join>,
}

/// TiDB `ast.Join`（`JOIN` 片：逗号交叉连接 / `[INNER|CROSS] JOIN … ON|USING` /
/// `LEFT|RIGHT [OUTER] JOIN` / `NATURAL [LEFT|RIGHT] JOIN` / `STRAIGHT_JOIN` /
/// `FULL [OUTER] JOIN`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Join {
    /// `Left ast.ResultSetNode`
    pub left: Option<Box<ResultSetNode>>,
    /// `Right ast.ResultSetNode`
    pub right: Option<Box<ResultSetNode>>,
    /// `Tp JoinType`
    pub tp: JoinType,
    /// `On *ast.OnCondition`（无 `ON` 为 `None`）。
    pub on: Option<OnCondition>,
    /// `Using []*ast.ColumnName`（`JOIN … USING (col, …)`；无 USING 为空）。
    pub r#using: Vec<ColumnName>,
    /// `NaturalJoin bool`（`NATURAL [LEFT|RIGHT] JOIN`）。
    pub natural_join: bool,
    /// `StraightJoin bool`（`STRAIGHT_JOIN`）。
    pub straight_join: bool,
    /// `ExplicitParens bool`（`FROM (t1)` / `FROM (t1, t2)` /
    /// `FROM (t1 JOIN t2 ON …)` 的括号表引用；TiDB 上游同名字段）。
    pub explicit_parens: bool,
    /// 左表引用起始字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.JoinType`（零值 = `CrossJoin`；本片产生
/// `CrossJoin`/`LeftJoin`/`RightJoin`/`FullJoin`）。
///
/// `FullJoin` 是 **adapt 扩展**：TiDB v8.5 语法没有 `FULL JOIN`（`FULL` 是
/// 非保留字，`t1 FULL JOIN …` 会先被当成裸表别名）。本片在词法层识别
/// “表引用/`ON` 表达式之后 + 紧跟 `[OUTER] JOIN`”并产出专用 token（见
/// `docs/ACTION-TRANSLATION-MYSQL.md` §3.11/§7），因此 AST 需要第四种取值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinType {
    /// `ast.CrossJoin`（0）：逗号连接与 `[INNER|CROSS] JOIN`。
    #[default]
    CrossJoin,
    /// `ast.LeftJoin`（1）：`LEFT [OUTER] JOIN`。
    LeftJoin,
    /// `ast.RightJoin`（2）：`RIGHT [OUTER] JOIN`。
    RightJoin,
    /// `FULL [OUTER] JOIN`（adapt 扩展；TiDB 无此取值）。
    FullJoin,
}

/// TiDB `ast.OnCondition`。
#[derive(Clone, Debug, PartialEq)]
pub struct OnCondition {
    /// `Expr ast.ExprNode`
    pub expr: Expr,
    /// `ON` 关键字起始字节偏移（`@n.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.ResultSetNode` 的本片子集。
#[derive(Clone, Debug, PartialEq)]
pub enum ResultSetNode {
    /// `*ast.TableName`（`TableSource.Source` 的基表形态）。
    TableName(TableName),
    /// `*ast.TableSource`
    TableSource(TableSource),
    /// 嵌套 `*ast.Join`（`a, b, c` 与链式 JOIN 左结合）。
    Join(Box<Join>),
    /// `*ast.SelectStmt`（`SubqueryExpr.Query` / 派生表）。
    Select(Box<SelectStmt>),
    /// `*ast.SetOprStmt`（`SubqueryExpr.Query`；集合运算片）。
    SetOpr(Box<SetOprStmt>),
}

/// TiDB `ast.SubqueryExpr`（本片只由 `SubSelect` 产生）。
#[derive(Clone, Debug, PartialEq)]
pub struct SubqueryExpr {
    /// `Query ast.ResultSetNode`（`SelectStmt` 或 `SetOprStmt`）。
    pub query: Box<ResultSetNode>,
    /// 左括号字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

/// TiDB `ast.TableSource`。
#[derive(Clone, Debug, PartialEq)]
pub struct TableSource {
    /// `Source ast.ResultSetNode`：基表为 [`ResultSetNode::TableName`]，派生表
    /// 为 [`ResultSetNode::Select`]/[`ResultSetNode::SetOpr`]（上游为接口）。
    pub source: Box<ResultSetNode>,
    /// `AsName model.CIStr`（无别名为空串；派生表缺别名自聚合/JOIN 剩余片
    /// 起可解析，与上游同构——上游 `TableAsNameOpt` 为可选）。
    pub as_name: String,
    /// `AsColNames []model.CIStr`（派生表 `AS alias(c1, c2)` 列别名清单；
    /// 片 41）。
    pub as_col_names: Vec<String>,
    /// `Lateral bool`（`LATERAL (SELECT …)` 派生表；片 38 adapt 扩展）。
    pub lateral: bool,
    /// 表名/派生表起点字节偏移（`@1.first`；TiDB 节点无此字段）。
    pub offset: usize,
}

impl Default for TableSource {
    fn default() -> Self {
        TableSource {
            source: Box::new(ResultSetNode::TableName(TableName::default())),
            as_name: String::new(),
            as_col_names: Vec::new(),
            lateral: false,
            offset: 0,
        }
    }
}

impl TableSource {
    /// 基表名（派生表返回 `None`）。
    pub fn table_name(&self) -> Option<&TableName> {
        match self.source.as_ref() {
            ResultSetNode::TableName(t) => Some(t),
            _ => None,
        }
    }
}

/// `ast.IndexHintType`（`USE|IGNORE|FORCE KEY|INDEX`；片 41）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexHintType {
    #[default]
    Use,
    Ignore,
    Force,
}

/// `ast.IndexHintScope`（`FOR JOIN|ORDER BY|GROUP BY`；片 41）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexHintScope {
    #[default]
    Scan,
    Join,
    OrderBy,
    GroupBy,
}

/// `ast.IndexHint`（`USE INDEX (i1, i2)` 等；片 41）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexHint {
    pub index_names: Vec<String>,
    pub hint_type: IndexHintType,
    pub hint_scope: IndexHintScope,
    pub offset: usize,
}

/// TiDB `ast.TableName`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableName {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Name model.CIStr`
    pub name: String,
    /// `PartitionNames []model.CIStr`（`FROM t PARTITION (p0, …)` /
    /// `DELETE FROM t PARTITION (p0)` 的分区选择；无该子句为空。上游
    /// `TableFactor`/`DELETE` 动作写在 `TableName` 上；`INSERT`/`REPLACE`
    /// 例外——分区清单写在其自身的 [`InsertStmt::partition_names`]，与
    /// 上游存储位置一致）。
    pub partition_names: Vec<String>,
    /// `IndexHints []*ast.IndexHint`（`USE/IGNORE/FORCE INDEX (...)`；片 41）。
    pub index_hints: Vec<IndexHint>,
}

/// `<item>`（TiDB `interface{}`）的本片收窄。
///
/// 默认值 [`Item::Empty`] 对应上游 `nil`。骨架默认动作是整 union 克隆，
/// 因此 `<item>` 规则中跨标签的默认传递不会丢失本枚举载荷；但
/// `TableAsName: Identifier`（`<ident>` → `<item>`）必须显式搬运，已直译。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Item {
    /// 上游 `nil` / 空选项。
    #[default]
    Empty,
    /// `%token <item> intLit` 的载荷。
    Int(i64),
    /// `%token <item> floatLit` 的载荷（原文拼写）。
    Float(String),
    /// `%token <item> decLit` 的载荷（原文拼写）。
    Decimal(String),
    /// `%token <item> hexLit` 的载荷（`ast.BinaryLiteral`：规范化十六进制
    /// 数字串，大写、无前缀——见 [`Value::Hex`]）。
    BinaryLiteral(String),
    /// `model.CIStr` / 裸字符串（`TableAsNameOpt` / `FieldAsNameOpt` 等）。
    Str(String),
    /// `[]model.CIStr`（`IdentList` / `IdentListWithParenOpt`：CTE 列清单）。
    Strings(Vec<String>),
    /// `*ast.WithClause`（`WithClause` / `WithList`）。
    WithClause(WithClause),
    /// `*ast.CommonTableExpression`（`CommonTableExpr`）。
    CommonTableExpr(CommonTableExpression),
    /// `bool`（`IsOrNotOp` / `InOrNotOp` / `LikeOrNotOp` / `BetweenOrNotOp`：
    /// 无 `NOT` 为 `true`）。
    Bool(bool),
    /// `opcode.Op`（`CompareOp`）。
    Op(Op),
    /// `mysql.PriorityEnum`（`Priority` / `PriorityOpt`；缺省由 `Empty`
    /// 表示，删除语句写入 [`DeleteStmt::priority`]）。
    Priority(Priority),
    /// `[]ast.ExprNode`（`ExpressionList`）。
    ExprList(Vec<Expr>),
    /// `ast.ExprNode`（`WhereClause` 等 `<item>` 规则）。
    Expr(Expr),
    /// `[]ast.StmtNode`（`StatementList`；本片只用于占位，结果走 `parse_tree`）。
    StatementList(Vec<Statement>),
    /// `*ast.SelectStmt`
    SelectStmt(SelectStmt),
    /// `*ast.SelectStmtOpts`
    SelectStmtOpts(SelectStmtOpts),
    /// `*ast.FieldList`
    FieldList(FieldList),
    /// `*ast.SelectField`
    SelectField(SelectField),
    /// `*ast.TableName`
    TableName(TableName),
    /// `*ast.TableSource`
    TableSource(TableSource),
    /// `*ast.Join`
    Join(Join),
    /// `ast.JoinType`（`JoinType` 规则；`LEFT` / `RIGHT`）。
    JoinType(JoinType),
    /// `*ast.TableRefsClause`
    TableRefsClause(TableRefsClause),
    /// `*ast.OrderByClause`
    OrderByClause(OrderByClause),
    /// `[]*ast.ByItem`（`ByList`）。
    ByItems(Vec<ByItem>),
    /// `*ast.ByItem`
    ByItem(ByItem),
    /// `*ast.GroupByClause`
    GroupByClause(GroupByClause),
    /// `*ast.HavingClause`
    HavingClause(HavingClause),
    /// 窗口片：`ast.WindowSpec`（`WindowingClause` / `WindowSpecDetails` /
    /// `WindowNameOrSpec` / `WindowDefinition` / `OptWindowingClause`）。
    WindowSpec(WindowSpec),
    /// 窗口片：`[]ast.WindowSpec`（`WindowClauseOptional` / `WindowDefinitionList`）。
    WindowSpecs(Vec<WindowSpec>),
    /// 窗口片：`*ast.PartitionByClause`（`OptPartitionClause`）。
    PartitionByClause(PartitionByClause),
    /// 窗口片：`*ast.FrameClause`（`OptWindowFrameClause`）。
    FrameClause(FrameClause),
    /// 窗口片：`ast.FrameType`（`WindowFrameUnits`）。
    FrameType(FrameType),
    /// 窗口片：`ast.FrameExtent`（`WindowFrameExtent`）。
    FrameExtent(FrameExtent),
    /// 窗口片：`ast.FrameBound`（`WindowFrameStart` / `WindowFrameBound`）。
    FrameBound(FrameBound),
    /// `*ast.Limit`
    Limit(Limit),
    /// `ast.SetOprType`（`SetOpr` 规则）。
    SetOprType(SetOprType),
    /// `[]ast.Node`（`SetOprClause` / `SetOprClauseList`：元素为
    /// [`SetOprItem`]）。
    SetOprNodes(Vec<SetOprItem>),
    /// `*ast.ColumnName`（`ColumnName` 规则）。
    ColumnName(ColumnName),
    /// CASE 片：`*ast.WhenClause`（`WhenClause` 规则）。
    WhenClause(WhenClause),
    /// CASE 片：`[]*ast.WhenClause`（`WhenClauseList` 规则）。
    WhenClauses(Vec<WhenClause>),
    /// `[]*ast.ColumnName`（`ColumnNameList` / `ColumnNameListOpt`）。
    ColumnNames(Vec<ColumnName>),
    /// `*ast.Assignment`（`Assignment` 规则）。
    Assignment(Assignment),
    /// `[]*ast.Assignment`（`AssignmentList` / `OnDuplicateKeyUpdate`）。
    Assignments(Vec<Assignment>),
    /// DDL 剩余片：`[]*ast.VariableAssignment`（`VariableAssignmentList`，
    /// `SET` 语句）。
    VariableAssignments(Vec<VariableAssignment>),
    /// `[][]ast.ExprNode`（`ValuesList`）。
    ExprLists(Vec<Vec<Expr>>),
    /// `[]*ast.RowExpr`（`ValuesStmtList`：`VALUES ROW(…), …` 的行集合）。
    Rows(Vec<RowExpr>),
    /// `*ast.InsertStmt` 的部分构造（`InsertValues`；`Table` 由
    /// `InsertIntoStmt` 补齐）。
    InsertStmt(InsertStmt),
    /// DDL 片：`*ast.CreateTableStmt`（`TableElementListOpt`/`TableElementList`
    /// 的中间载荷也复用它，`Table` 由外层规则补齐）。
    CreateTableStmt(CreateTableStmt),
    /// DDL 片：`*ast.ColumnDef`。
    ColumnDef(ColumnDef),
    /// DDL 片：`*types.FieldType`（`Type`/`NumericType`/`StringType` 等）。
    FieldType(FieldType),
    /// DDL 片：`mysql.Type*`（`IntegerType`/`BooleanType`/`FixedPointType`）。
    TypeTp(FieldTypeTp),
    /// DDL 片：`*ast.FloatOpt`（`Flen`/`Decimal`，`-1` = 未指定）。
    FloatOpt { flen: i64, decimal: i64 },
    /// DDL 片：`[]*ast.ColumnOption`（`ColumnOptionList`）。
    ColumnOptions(Vec<ColumnOption>),
    /// DDL 片：`*ast.Constraint`（本片 [`IndexDef`]）。
    IndexDef(IndexDef),
    /// DDL 片：`[]*ast.IndexPartSpecification`。
    IndexPartSpecifications(Vec<IndexPartSpecification>),
    /// DDL 片：`TableElement`（`ColumnDef` 或索引约束）。
    TableElement(TableElement),
    /// DDL 片：`[]interface{}`（`TableElementList`）。
    TableElements(Vec<TableElement>),
    /// DDL 片：`[]*ast.TableName`（`TableNameList`）。
    TableNames(Vec<TableName>),
    /// DDL 片：`*ast.TableOption`。
    TableOption(TableOption),
    /// DDL 片：`[]*ast.TableOption`（`TableOptionList`）。
    TableOptions(Vec<TableOption>),
    /// DDL 片：`ast.IndexKeyType`。
    IndexKeyType(IndexKeyType),
    /// DDL 剩余片：`model.IndexType`（`IndexTypeOpt`/`IndexType`：`USING
    /// BTREE|HASH`）。
    IndexType(IndexType),
    /// DDL 剩余片：`*ast.ColumnPosition`（`FIRST` / `AFTER col`；空规则为
    /// `Empty`）。
    ColumnPosition(ColumnPosition),
    /// DDL 片：`*ast.AlterTableSpec`。
    AlterTableSpec(AlterTableSpec),
    /// DDL 片：`[]*ast.AlterTableSpec`。
    AlterTableSpecs(Vec<AlterTableSpec>),
    /// DDL 类型片：`[]*ast.TypeOpt`（`FieldOpts`）。
    TypeOpts(Vec<TypeOpt>),
    /// DDL 类型片：`ast.ResultSetNode`（`CreateTableSelectOpt` /
    /// `CreateViewSelectOpt` 的查询载荷）。
    ResultSetNode(Box<ResultSetNode>),
    /// DDL 类型片：`model.ViewAlgorithm`（`ViewAlgorithm`）。
    ViewAlgorithm(ViewAlgorithm),
    /// DDL 类型片：`model.ViewSecurity`（`ViewSQLSecurity`）。
    ViewSecurity(ViewSecurity),
    /// DDL 类型片：`model.ViewCheckOption`（`ViewCheckOption`）。
    ViewCheckOption(ViewCheckOption),
    /// 算术补全片：`ast.TimeUnitType`（`TimeUnit` 规则，`INTERVAL` 算术）。
    TimeUnit(TimeUnit),
    /// 第十九片：`ast.MatchType`（`Match`/`MatchOpt`：外键 MATCH 子句）。
    MatchType(MatchType),
    /// 第十九片：`model.ReferOptionType`（`ReferOpt`：外键引用动作）。
    ReferOption(ReferOption),
    /// 第十九片：`*ast.ReferenceDef`（`ReferDef`：外键引用定义）。
    ReferenceDef(ReferenceDef),
    /// 第十九片：`[2]interface{}{OnDelete, OnUpdate}`（`OnDeleteUpdateOpt`，
    /// 上游用二元 interface 数组在外键产生式间传递）。
    OnDeleteUpdate(OnDeleteOpt, OnUpdateOpt),
    /// 第十九片：`*ast.PartitionOptions`（`PartitionOpt`：`PARTITION BY …`）。
    PartitionOptions(Box<PartitionOptions>),
    /// 第十九片：`*ast.PartitionMethod`（`PartitionMethod` 及其
    /// `SubPartitionMethod` 子臂）。
    PartitionMethod(Box<PartitionMethod>),
    /// 第十九片：`*ast.PartitionDefinition`（`PARTITION name [VALUES …] …`）。
    PartitionDefinition(PartitionDefinition),
    /// 第十九片：`[]*ast.PartitionDefinition`（`PartitionDefinitionList`）。
    PartitionDefinitions(Vec<PartitionDefinition>),
    /// 第十九片：`ast.PartitionDefinitionClauseLessThan{Exprs}` 的中间载荷
    /// （`PartDefValuesOpt` 的 `VALUES LESS THAN` 臂）。
    PartitionLessThan(Vec<Expr>),
    /// 第十九片：`ast.PartitionDefinitionClauseIn{Values [][]ExprNode}` 的
    /// 中间载荷（`PartDefValuesOpt` 的 `VALUES IN` 臂；RowExpr 已解包）。
    PartitionIn(Vec<Vec<Expr>>),
    /// 片 39：`*ast.ShowStmt`（`ShowTargetFilterable` 与 `ShowStmt` 动作间）。
    ShowStmt(ShowStmt),
    /// 片 39：`*auth.UserIdentity`（`Username` 规则）。
    UserIdentity(UserIdentity),
    /// 片 39：`*auth.RoleIdentity`（`Rolename` / `RolenameComposed` 规则）。
    RoleIdentity(RoleIdentity),
    /// 片 39：`[]*auth.RoleIdentity`（`RolenameList` / `UsingRoles`）。
    RoleIdentities(Vec<RoleIdentity>),
    /// 片 39：`ast.ProfileType*`（`ShowProfileType` 规则）。
    ProfileType(ProfileType),
    /// 片 39：`[]int`（`ShowProfileTypes` / `ShowProfileTypesOpt`）。
    ProfileTypes(Vec<ProfileType>),
    /// 片 39：`ast.FulltextSearchModifier`（`FulltextSearchModifierOpt`）。
    FulltextSearchModifier(FulltextSearchModifier),
    /// 片 40：`model.ColumnChoice`（`AllColumnsOrPredicateColumnsOpt`）。
    AnalyzeColumnChoice(ColumnChoice),
    /// 片 40：`[]ast.AnalyzeOpt`（`AnalyzeOptionListOpt`/`AnalyzeOptionList`）。
    AnalyzeOpts(Vec<AnalyzeOpt>),
    /// 片 40：`ast.AnalyzeOpt`（`AnalyzeOption`）。
    AnalyzeOpt(AnalyzeOpt),
    /// 片 40：`*ast.FlushStmt`（`FlushOption` 中间载荷）。
    FlushStmt(Box<FlushStmt>),
    /// 片 40：`ast.LogType`（`LogTypeOpt`）。
    LogType(LogType),
    /// 片 40：`ast.OnDuplicateKeyHandlingType`（`DuplicateOpt`）。
    OnDuplicate(OnDuplicateKeyHandlingType),
    /// 片 40：`*ast.FieldsClause`（`Fields`）。
    FieldsClause(Box<FieldsClause>),
    /// 片 40：`[]*ast.FieldItem`（`FieldItemList`）。
    FieldItems(Vec<FieldItem>),
    /// 片 40：`*ast.FieldItem`（`FieldItem`）。
    FieldItem(FieldItem),
    /// 片 40：`*ast.LinesClause`（`Lines`）。
    LinesClause(Box<LinesClause>),
    /// 片 40：`[]*ast.LoadDataOpt`（`LoadDataOptionListOpt`/`LoadDataOptionList`）。
    LoadDataOpts(Vec<LoadDataOpt>),
    /// 片 40：`*ast.LoadDataOpt`（`LoadDataOption`）。
    LoadDataOpt(Box<LoadDataOpt>),
    /// 片 40：`[]*ast.ColumnNameOrUserVar`（`ColumnNameOrUserVarList*`）。
    ColumnNameOrUserVars(Vec<ColumnNameOrUserVar>),
    /// 片 40：`*ast.ColumnNameOrUserVar`（`ColumnNameOrUserVariable`）。
    ColumnNameOrUserVar(Box<ColumnNameOrUserVar>),
    /// 片 40：`*ast.AuthOption`（`AuthOption`）。
    AuthOption(Box<AuthOption>),
    /// 片 40：`[]*ast.AuthTokenOrTLSOption`（`RequireClause*`）。
    AuthTokenOrTLSOptions(Vec<AuthTokenOrTLSOption>),
    /// 片 40：`*ast.AuthTokenOrTLSOption`（`RequireListElement`）。
    AuthTokenOrTLSOption(AuthTokenOrTLSOption),
    /// 片 40：`*ast.RoleOrPriv`（`RoleOrPrivElem`）。
    RoleOrPriv(Box<RoleOrPriv>),
    /// 片 40：`[]*ast.RoleOrPriv`（`RoleOrPrivElemList`）。
    RoleOrPrivs(Vec<RoleOrPriv>),
    /// 片 40：`*ast.PrivElem`（`PrivElem`）。
    PrivElem(Box<PrivElem>),
    /// 片 40：`mysql.PrivilegeType`（`PrivType`）。
    PrivilegeType(PrivilegeType),
    /// 片 40：`ast.ObjectTypeType`（`ObjectType`）。
    ObjectType(ObjectTypeType),
    /// 片 40：`*ast.GrantLevel`（`PrivLevel`）。
    GrantLevel(Box<GrantLevel>),
    /// 片 40：`*ast.UserSpec`（`UserSpec`）。
    UserSpec(Box<UserSpec>),
    /// 片 40：`[]*ast.UserSpec`（`UserSpecList`）。
    UserSpecs(Vec<UserSpec>),
    /// 片 40：`[]*auth.UserIdentity`（`UsernameList`）。
    UserIdentities(Vec<UserIdentity>),
    /// 片 40：`[]ast.TableLock`（`TableLockList`）。
    TableLocks(Vec<TableLock>),
    /// 片 40：`ast.TableLock`（`TableLock`）。
    TableLock(TableLock),
    /// 片 40：`model.TableLockType`（`LockType`）。
    TableLockType(TableLockType),
    /// 片 40：`ast.CompletionType`（`CompletionTypeWithinTransaction`）。
    CompletionType(CompletionType),
    /// 片 40：`[]TransactionMode`（`TransactionCharacteristicList`）。
    TransactionModes(Vec<TransactionMode>),
    /// 片 40：`TransactionMode`（`TransactionCharacteristic`）。
    TransactionMode(TransactionMode),
    /// 片 40：`[]CheckTableOption`（`CheckTableOptionList`）。
    CheckTableOptions(Vec<CheckTableOption>),
    /// 片 40：`CheckTableOption`（`CheckTableOption`）。
    CheckTableOption(CheckTableOption),
    /// 片 41：超 i64 整数字面量（保留十进制原文）。
    BigInt(String),
    /// 片 41：`*ast.OptBinary`（`OptBinary` 规则：BINARY 标志 + 字符集）。
    OptBinary(OptBinary),
    /// 片 41：`ast.IndexHintType`。
    IndexHintType(IndexHintType),
    /// 片 41：`ast.IndexHintScope`。
    IndexHintScope(IndexHintScope),
    /// 片 41：`*ast.IndexHint`。
    IndexHint(IndexHint),
    /// 片 41：`[]*ast.IndexHint`。
    IndexHints(Vec<IndexHint>),
    /// 片 41：`*ast.SelectIntoOption`。
    SelectIntoOption(Box<SelectIntoOption>),
    /// 片 41：`[]*ast.DatabaseOption`。
    DatabaseOptions(Vec<DatabaseOption>),
    /// 片 41：`*ast.DatabaseOption`。
    DatabaseOption(DatabaseOption),
    /// 片 41：`*ast.SelectLockInfo`。
    SelectLockInfo(Box<SelectLockInfo>),
    /// 片 41：`ast.TemporaryKeyword`。
    TemporaryKeyword(TemporaryKeyword),
    /// 片 41：表别名 + 可选列别名清单（`TableAsName`）。
    TableAlias(TableAlias),
}

/// 片 41：`TableAsName` 载荷（别名 + 列别名清单）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableAlias {
    pub name: String,
    pub col_names: Vec<String>,
}

/// 片 41：`ast.OptBinary`（`OptBinary` 规则载荷）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptBinary {
    pub binary: bool,
    pub charset: String,
}

impl Item {
    /// 载荷收窄访问器（第十九片）：镜像 goyacc 动作的类型断言
    /// `$n.(*ast.T)`——把 832 字节的 `Item` 拆包收进独立小帧，避免这些
    /// 临时槽全部驻留在 `yyparse` 的栈帧里（debug 构建的帧大小直接决定
    /// 解析栈预算，见 `docs/ACTION-TRANSLATION-MYSQL.md` §2）。
    /// 载荷不符返回 `None`，由调用动作 `yyerror` + `YYERROR` 显式拒绝。
    /// 命名：`into_<载荷名>`；先例是同块的 [`Item::type_opt_flags`]。
    #[inline]
    pub fn into_bool(self) -> Option<bool> {
        match self {
            Item::Bool(b) => Some(b),
            _ => None,
        }
    }
    #[inline]
    pub fn into_int(self) -> Option<i64> {
        match self {
            Item::Int(n) => Some(n),
            _ => None,
        }
    }
    #[inline]
    pub fn into_string(self) -> Option<String> {
        match self {
            Item::Str(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn into_strings(self) -> Option<Vec<String>> {
        match self {
            Item::Strings(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn into_expr(self) -> Option<Expr> {
        match self {
            Item::Expr(e) => Some(e),
            _ => None,
        }
    }
    #[inline]
    pub fn into_expr_list(self) -> Option<Vec<Expr>> {
        match self {
            Item::ExprList(e) => Some(e),
            _ => None,
        }
    }
    #[inline]
    pub fn into_table_name(self) -> Option<TableName> {
        match self {
            Item::TableName(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_column_name(self) -> Option<ColumnName> {
        match self {
            Item::ColumnName(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn into_column_names(self) -> Option<Vec<ColumnName>> {
        match self {
            Item::ColumnNames(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn into_column_def(self) -> Option<ColumnDef> {
        match self {
            Item::ColumnDef(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn into_column_options(self) -> Option<Vec<ColumnOption>> {
        match self {
            Item::ColumnOptions(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn into_index_def(self) -> Option<IndexDef> {
        match self {
            Item::IndexDef(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn into_index_parts(self) -> Option<Vec<IndexPartSpecification>> {
        match self {
            Item::IndexPartSpecifications(k) => Some(k),
            _ => None,
        }
    }
    #[inline]
    pub fn into_table_options(self) -> Option<Vec<TableOption>> {
        match self {
            Item::TableOptions(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn into_alter_spec(self) -> Option<AlterTableSpec> {
        match self {
            Item::AlterTableSpec(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn into_alter_specs(self) -> Option<Vec<AlterTableSpec>> {
        match self {
            Item::AlterTableSpecs(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn into_variable_assignments(self) -> Option<Vec<VariableAssignment>> {
        match self {
            Item::VariableAssignments(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn into_match_type(self) -> Option<MatchType> {
        match self {
            Item::MatchType(m) => Some(m),
            _ => None,
        }
    }
    #[inline]
    pub fn into_refer_option(self) -> Option<ReferOption> {
        match self {
            Item::ReferOption(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn into_reference_def(self) -> Option<ReferenceDef> {
        match self {
            Item::ReferenceDef(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn into_on_delete_update(self) -> Option<(OnDeleteOpt, OnUpdateOpt)> {
        match self {
            Item::OnDeleteUpdate(d, u) => Some((d, u)),
            _ => None,
        }
    }
    #[inline]
    pub fn into_partition_options(self) -> Option<Box<PartitionOptions>> {
        match self {
            Item::PartitionOptions(p) => Some(p),
            _ => None,
        }
    }
    #[inline]
    pub fn into_partition_method(self) -> Option<Box<PartitionMethod>> {
        match self {
            Item::PartitionMethod(m) => Some(m),
            _ => None,
        }
    }
    #[inline]
    pub fn into_partition_definition(self) -> Option<PartitionDefinition> {
        match self {
            Item::PartitionDefinition(d) => Some(d),
            _ => None,
        }
    }
    #[inline]
    pub fn into_partition_definitions(self) -> Option<Vec<PartitionDefinition>> {
        match self {
            Item::PartitionDefinitions(d) => Some(d),
            _ => None,
        }
    }
    #[inline]
    pub fn into_by_items(self) -> Option<Vec<ByItem>> {
        match self {
            Item::ByItems(i) => Some(i),
            _ => None,
        }
    }
    #[inline]
    pub fn into_assignments(self) -> Option<Vec<Assignment>> {
        match self {
            Item::Assignments(a) => Some(a),
            _ => None,
        }
    }
    #[inline]
    pub fn take_bool(&mut self) -> Option<bool> {
        match std::mem::replace(self, Item::Empty) {
            Item::Bool(b) => Some(b),
            _ => None,
        }
    }
    #[inline]
    pub fn take_int(&mut self) -> Option<i64> {
        match std::mem::replace(self, Item::Empty) {
            Item::Int(n) => Some(n),
            _ => None,
        }
    }
    #[inline]
    pub fn take_string(&mut self) -> Option<String> {
        match std::mem::replace(self, Item::Empty) {
            Item::Str(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn take_strings(&mut self) -> Option<Vec<String>> {
        match std::mem::replace(self, Item::Empty) {
            Item::Strings(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn take_expr(&mut self) -> Option<Expr> {
        match std::mem::replace(self, Item::Empty) {
            Item::Expr(e) => Some(e),
            _ => None,
        }
    }
    #[inline]
    pub fn take_expr_list(&mut self) -> Option<Vec<Expr>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ExprList(e) => Some(e),
            _ => None,
        }
    }
    #[inline]
    pub fn take_rows(&mut self) -> Option<Vec<RowExpr>> {
        match std::mem::replace(self, Item::Empty) {
            Item::Rows(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn take_table_name(&mut self) -> Option<TableName> {
        match std::mem::replace(self, Item::Empty) {
            Item::TableName(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_column_name(&mut self) -> Option<ColumnName> {
        match std::mem::replace(self, Item::Empty) {
            Item::ColumnName(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_column_names(&mut self) -> Option<Vec<ColumnName>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ColumnNames(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_column_def(&mut self) -> Option<ColumnDef> {
        match std::mem::replace(self, Item::Empty) {
            Item::ColumnDef(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_column_options(&mut self) -> Option<Vec<ColumnOption>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ColumnOptions(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_def(&mut self) -> Option<IndexDef> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexDef(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_parts(&mut self) -> Option<Vec<IndexPartSpecification>> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexPartSpecifications(k) => Some(k),
            _ => None,
        }
    }
    #[inline]
    pub fn take_table_options(&mut self) -> Option<Vec<TableOption>> {
        match std::mem::replace(self, Item::Empty) {
            Item::TableOptions(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn take_alter_spec(&mut self) -> Option<AlterTableSpec> {
        match std::mem::replace(self, Item::Empty) {
            Item::AlterTableSpec(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn take_alter_specs(&mut self) -> Option<Vec<AlterTableSpec>> {
        match std::mem::replace(self, Item::Empty) {
            Item::AlterTableSpecs(s) => Some(s),
            _ => None,
        }
    }
    #[inline]
    pub fn take_variable_assignments(&mut self) -> Option<Vec<VariableAssignment>> {
        match std::mem::replace(self, Item::Empty) {
            Item::VariableAssignments(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_match_type(&mut self) -> Option<MatchType> {
        match std::mem::replace(self, Item::Empty) {
            Item::MatchType(m) => Some(m),
            _ => None,
        }
    }
    #[inline]
    pub fn take_refer_option(&mut self) -> Option<ReferOption> {
        match std::mem::replace(self, Item::Empty) {
            Item::ReferOption(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn take_reference_def(&mut self) -> Option<ReferenceDef> {
        match std::mem::replace(self, Item::Empty) {
            Item::ReferenceDef(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn take_partition_options(&mut self) -> Option<Box<PartitionOptions>> {
        match std::mem::replace(self, Item::Empty) {
            Item::PartitionOptions(p) => Some(p),
            _ => None,
        }
    }
    #[inline]
    pub fn take_partition_method(&mut self) -> Option<Box<PartitionMethod>> {
        match std::mem::replace(self, Item::Empty) {
            Item::PartitionMethod(m) => Some(m),
            _ => None,
        }
    }
    #[inline]
    pub fn take_partition_definition(&mut self) -> Option<PartitionDefinition> {
        match std::mem::replace(self, Item::Empty) {
            Item::PartitionDefinition(d) => Some(d),
            _ => None,
        }
    }
    #[inline]
    pub fn take_partition_definitions(&mut self) -> Option<Vec<PartitionDefinition>> {
        match std::mem::replace(self, Item::Empty) {
            Item::PartitionDefinitions(d) => Some(d),
            _ => None,
        }
    }
    #[inline]
    pub fn take_by_items(&mut self) -> Option<Vec<ByItem>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ByItems(i) => Some(i),
            _ => None,
        }
    }
    #[inline]
    pub fn take_assignments(&mut self) -> Option<Vec<Assignment>> {
        match std::mem::replace(self, Item::Empty) {
            Item::Assignments(a) => Some(a),
            _ => None,
        }
    }
    #[inline]
    pub fn take_table_names(&mut self) -> Option<Vec<TableName>> {
        match std::mem::replace(self, Item::Empty) {
            Item::TableNames(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_time_unit(&mut self) -> Option<TimeUnit> {
        match std::mem::replace(self, Item::Empty) {
            Item::TimeUnit(u) => Some(u),
            _ => None,
        }
    }
    #[inline]
    pub fn take_type_tp(&mut self) -> Option<FieldTypeTp> {
        match std::mem::replace(self, Item::Empty) {
            Item::TypeTp(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_field_type(&mut self) -> Option<FieldType> {
        match std::mem::replace(self, Item::Empty) {
            Item::FieldType(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_join(&mut self) -> Option<Join> {
        match std::mem::replace(self, Item::Empty) {
            Item::Join(j) => Some(j),
            _ => None,
        }
    }
    #[inline]
    pub fn take_expr_lists(&mut self) -> Option<Vec<Vec<Expr>>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ExprLists(l) => Some(l),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_key_type(&mut self) -> Option<IndexKeyType> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexKeyType(k) => Some(k),
            _ => None,
        }
    }
    #[inline]
    pub fn take_create_table_stmt(&mut self) -> Option<CreateTableStmt> {
        match std::mem::replace(self, Item::Empty) {
            Item::CreateTableStmt(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_op(&mut self) -> Option<Op> {
        match std::mem::replace(self, Item::Empty) {
            Item::Op(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_type(&mut self) -> Option<IndexType> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexType(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_frame_bound(&mut self) -> Option<FrameBound> {
        match std::mem::replace(self, Item::Empty) {
            Item::FrameBound(b) => Some(b),
            _ => None,
        }
    }
    #[inline]
    pub fn take_when_clauses(&mut self) -> Option<Vec<WhenClause>> {
        match std::mem::replace(self, Item::Empty) {
            Item::WhenClauses(w) => Some(w),
            _ => None,
        }
    }
    #[inline]
    pub fn take_table_elements(&mut self) -> Option<Vec<TableElement>> {
        match std::mem::replace(self, Item::Empty) {
            Item::TableElements(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn take_select_stmt_opts(&mut self) -> Option<SelectStmtOpts> {
        match std::mem::replace(self, Item::Empty) {
            Item::SelectStmtOpts(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn take_window_spec(&mut self) -> Option<WindowSpec> {
        match std::mem::replace(self, Item::Empty) {
            Item::WindowSpec(w) => Some(w),
            _ => None,
        }
    }
    #[inline]
    pub fn take_common_table_expr(&mut self) -> Option<CommonTableExpression> {
        match std::mem::replace(self, Item::Empty) {
            Item::CommonTableExpr(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn take_on_delete_update(&mut self) -> Option<(OnDeleteOpt, OnUpdateOpt)> {
        match std::mem::replace(self, Item::Empty) {
            Item::OnDeleteUpdate(d, u) => Some((d, u)),
            _ => None,
        }
    }
    #[inline]
    pub fn into_table_names(self) -> Option<Vec<TableName>> {
        match self {
            Item::TableNames(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_time_unit(self) -> Option<TimeUnit> {
        match self {
            Item::TimeUnit(u) => Some(u),
            _ => None,
        }
    }
    #[inline]
    pub fn into_type_tp(self) -> Option<FieldTypeTp> {
        match self {
            Item::TypeTp(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_field_type(self) -> Option<FieldType> {
        match self {
            Item::FieldType(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_join(self) -> Option<Join> {
        match self {
            Item::Join(j) => Some(j),
            _ => None,
        }
    }
    #[inline]
    pub fn into_expr_lists(self) -> Option<Vec<Vec<Expr>>> {
        match self {
            Item::ExprLists(l) => Some(l),
            _ => None,
        }
    }
    #[inline]
    pub fn into_rows(self) -> Option<Vec<RowExpr>> {
        match self {
            Item::Rows(r) => Some(r),
            _ => None,
        }
    }
    #[inline]
    pub fn into_index_key_type(self) -> Option<IndexKeyType> {
        match self {
            Item::IndexKeyType(k) => Some(k),
            _ => None,
        }
    }
    #[inline]
    pub fn into_create_table_stmt(self) -> Option<CreateTableStmt> {
        match self {
            Item::CreateTableStmt(c) => Some(c),
            _ => None,
        }
    }
    #[inline]
    pub fn into_op(self) -> Option<Op> {
        match self {
            Item::Op(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn into_index_type(self) -> Option<IndexType> {
        match self {
            Item::IndexType(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_frame_bound(self) -> Option<FrameBound> {
        match self {
            Item::FrameBound(b) => Some(b),
            _ => None,
        }
    }
    #[inline]
    pub fn into_when_clauses(self) -> Option<Vec<WhenClause>> {
        match self {
            Item::WhenClauses(w) => Some(w),
            _ => None,
        }
    }
    #[inline]
    pub fn into_table_elements(self) -> Option<Vec<TableElement>> {
        match self {
            Item::TableElements(t) => Some(t),
            _ => None,
        }
    }
    #[inline]
    pub fn into_select_stmt_opts(self) -> Option<SelectStmtOpts> {
        match self {
            Item::SelectStmtOpts(o) => Some(o),
            _ => None,
        }
    }
    #[inline]
    pub fn into_window_spec(self) -> Option<WindowSpec> {
        match self {
            Item::WindowSpec(w) => Some(w),
            _ => None,
        }
    }
    #[inline]
    pub fn into_common_table_expr(self) -> Option<CommonTableExpression> {
        match self {
            Item::CommonTableExpr(c) => Some(c),
            _ => None,
        }
    }

    /// 片 39：`*ast.ShowStmt`。
    #[inline]
    pub fn into_show_stmt(self) -> Option<ShowStmt> {
        match self {
            Item::ShowStmt(s) => Some(s),
            _ => None,
        }
    }
    /// 片 39：`*auth.UserIdentity`。
    #[inline]
    pub fn into_user_identity(self) -> Option<UserIdentity> {
        match self {
            Item::UserIdentity(u) => Some(u),
            _ => None,
        }
    }
    /// 片 39：`*auth.RoleIdentity`。
    #[inline]
    pub fn into_role_identity(self) -> Option<RoleIdentity> {
        match self {
            Item::RoleIdentity(r) => Some(r),
            _ => None,
        }
    }
    /// 片 39：`[]*auth.RoleIdentity`。
    #[inline]
    pub fn into_role_identities(self) -> Option<Vec<RoleIdentity>> {
        match self {
            Item::RoleIdentities(r) => Some(r),
            _ => None,
        }
    }
    /// 片 39：`ast.ProfileType*`。
    #[inline]
    pub fn into_profile_type(self) -> Option<ProfileType> {
        match self {
            Item::ProfileType(p) => Some(p),
            _ => None,
        }
    }
    /// 片 39：`[]int`（`ShowProfileTypes`）。
    #[inline]
    pub fn into_profile_types(self) -> Option<Vec<ProfileType>> {
        match self {
            Item::ProfileTypes(p) => Some(p),
            _ => None,
        }
    }
    /// 片 39：`*ast.ShowStmt`（取走）。
    #[inline]
    pub fn take_show_stmt(&mut self) -> Option<ShowStmt> {
        match std::mem::replace(self, Item::Empty) {
            Item::ShowStmt(s) => Some(s),
            _ => None,
        }
    }
    /// 片 39：`*auth.UserIdentity`（取走）。
    #[inline]
    pub fn take_user_identity(&mut self) -> Option<UserIdentity> {
        match std::mem::replace(self, Item::Empty) {
            Item::UserIdentity(u) => Some(u),
            _ => None,
        }
    }
    /// 片 39：`*auth.RoleIdentity`（取走）。
    #[inline]
    pub fn take_role_identity(&mut self) -> Option<RoleIdentity> {
        match std::mem::replace(self, Item::Empty) {
            Item::RoleIdentity(r) => Some(r),
            _ => None,
        }
    }
    /// 片 39：`[]*auth.RoleIdentity`（取走）。
    #[inline]
    pub fn take_role_identities(&mut self) -> Option<Vec<RoleIdentity>> {
        match std::mem::replace(self, Item::Empty) {
            Item::RoleIdentities(r) => Some(r),
            _ => None,
        }
    }
    /// 片 39：`UsingRoles`（`Empty` → 空列表；其它载荷拒绝）。
    #[inline]
    pub fn take_role_identities_opt(&mut self) -> Option<Vec<RoleIdentity>> {
        match std::mem::replace(self, Item::Empty) {
            Item::Empty => Some(Vec::new()),
            Item::RoleIdentities(r) => Some(r),
            _ => None,
        }
    }
    /// 片 39：`ast.ProfileType*`（取走）。
    #[inline]
    pub fn take_profile_type(&mut self) -> Option<ProfileType> {
        match std::mem::replace(self, Item::Empty) {
            Item::ProfileType(p) => Some(p),
            _ => None,
        }
    }
    /// 片 39：`[]int`（取走）。
    #[inline]
    pub fn take_profile_types(&mut self) -> Option<Vec<ProfileType>> {
        match std::mem::replace(self, Item::Empty) {
            Item::ProfileTypes(p) => Some(p),
            _ => None,
        }
    }
    /// 片 39：`ShowProfileTypesOpt`（`Empty` → 空列表；其它载荷拒绝）。
    #[inline]
    pub fn take_profile_types_opt(&mut self) -> Option<Vec<ProfileType>> {
        match std::mem::replace(self, Item::Empty) {
            Item::Empty => Some(Vec::new()),
            Item::ProfileTypes(p) => Some(p),
            _ => None,
        }
    }
    /// 片 39：`*ast.Limit`（空洞 → `None`）。
    #[inline]
    pub fn take_limit(&mut self) -> Option<Limit> {
        match std::mem::replace(self, Item::Empty) {
            Item::Limit(l) => Some(l),
            _ => None,
        }
    }
    /// 片 39：`ast.FulltextSearchModifier`（取走）。
    #[inline]
    pub fn take_opt_binary(&mut self) -> Option<OptBinary> {
        match std::mem::replace(self, Item::Empty) {
            Item::OptBinary(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_hint_type(&mut self) -> Option<IndexHintType> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexHintType(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_hint_scope(&mut self) -> Option<IndexHintScope> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexHintScope(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_hint(&mut self) -> Option<IndexHint> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexHint(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_index_hints(&mut self) -> Option<Vec<IndexHint>> {
        match std::mem::replace(self, Item::Empty) {
            Item::IndexHints(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_select_into_option(&mut self) -> Option<SelectIntoOption> {
        match std::mem::replace(self, Item::Empty) {
            Item::SelectIntoOption(v) => Some(*v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_database_options(&mut self) -> Option<Vec<DatabaseOption>> {
        match std::mem::replace(self, Item::Empty) {
            Item::DatabaseOptions(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_database_option(&mut self) -> Option<DatabaseOption> {
        match std::mem::replace(self, Item::Empty) {
            Item::DatabaseOption(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_table_alias(&mut self) -> Option<TableAlias> {
        match std::mem::replace(self, Item::Empty) {
            Item::TableAlias(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_temporary_keyword(&mut self) -> Option<TemporaryKeyword> {
        match std::mem::replace(self, Item::Empty) {
            Item::TemporaryKeyword(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_select_lock_info(&mut self) -> Option<SelectLockInfo> {
        match std::mem::replace(self, Item::Empty) {
            Item::SelectLockInfo(v) => Some(*v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_user_specs(&mut self) -> Option<Vec<UserSpec>> {
        match std::mem::replace(self, Item::Empty) {
            Item::UserSpecs(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_user_identities(&mut self) -> Option<Vec<UserIdentity>> {
        match std::mem::replace(self, Item::Empty) {
            Item::UserIdentities(v) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn take_fulltext_search_modifier(&mut self) -> Option<FulltextSearchModifier> {
        match std::mem::replace(self, Item::Empty) {
            Item::FulltextSearchModifier(m) => Some(m),
            _ => None,
        }
    }
    #[inline]
    pub fn into_fulltext_search_modifier(self) -> Option<FulltextSearchModifier> {
        match self {
            Item::FulltextSearchModifier(m) => Some(m),
            _ => None,
        }
    }

    /// `FieldOpts` 载荷 → `(unsigned, zerofill)`：`Empty` 表示无修饰
    /// （`false, false`），`TypeOpts` 归并各 `ast.TypeOpt`；其它载荷返回
    /// `None`，由动作显式 `yyerror`（不静默丢修饰）。
    pub fn type_opt_flags(&self) -> Option<(bool, bool)> {
        match self {
            Item::Empty => Some((false, false)),
            Item::TypeOpts(opts) => {
                let mut unsigned = false;
                let mut zerofill = false;
                for o in opts {
                    if o.unsigned {
                        unsigned = true;
                    }
                    if o.zerofill {
                        zerofill = true;
                    }
                }
                Some((unsigned, zerofill))
            }
            _ => None,
        }
    }

    /// `Statement::Select` / `Statement::SetOpr` → `Item::ResultSetNode`
    /// （`CreateTableSelectOpt` / `CreateViewSelectOpt` 的非括号臂）。
    /// 其它语句返回 `None`，由动作显式 `yyerror`。
    pub fn result_set_from_statement(st: Statement) -> Option<Item> {
        match st {
            Statement::Select(s) => {
                Some(Item::ResultSetNode(Box::new(ResultSetNode::Select(s))))
            }
            Statement::SetOpr(s) => {
                Some(Item::ResultSetNode(Box::new(ResultSetNode::SetOpr(s))))
            }
            _ => None,
        }
    }

    /// `SubSelect`（`Expr::SubqueryExpr`）→ `Item::ResultSetNode`，并按上游
    /// 置内层 `IsInBraces = true`（`CREATE TABLE … (SELECT …)` 形态）。
    pub fn result_set_from_subselect(e: Expr) -> Option<Item> {
        let sub = match e {
            Expr::SubqueryExpr(s) => s,
            _ => return None,
        };
        let mut query = sub.query;
        match query.as_mut() {
            ResultSetNode::Select(s) => s.is_in_braces = true,
            ResultSetNode::SetOpr(s) => s.is_in_braces = true,
            _ => return None,
        }
        Some(Item::ResultSetNode(query))
    }
}

impl ResultSetNode {    /// `<item>` → `ast.ResultSetNode`（JOIN 动作里 `TableRef` 的两种形态：
    /// `*ast.TableSource` 与 `*ast.Join`）。其他载荷返回 `None`，由动作
    /// 显式 `yyerror` 拒绝（不静默丢弃）。
    pub fn from_item(item: Item) -> Option<ResultSetNode> {
        match item {
            Item::Join(j) => Some(ResultSetNode::Join(Box::new(j))),
            Item::TableSource(ts) => Some(ResultSetNode::TableSource(ts)),
            _ => None,
        }
    }
}

/// `<item>` 数字字面量（`NumLiteral` 的三种 token 载荷）→ `ValueExpr`。
///
/// 窗口帧边界（`n PRECEDING` / `n FOLLOWING`）复用 `NumLiteral`；上游用
/// `ast.NewValueExpr($1, …)` 构造 `*ast.ValueExpr`，偏移取数字字面量起点。
/// 非数字载荷返回 `None`，由调用动作显式 `yyerror` 拒绝。
pub fn expr_from_num_literal(item: Item, offset: usize) -> Option<Expr> {
    let value = match item {
        Item::Int(i) => Value::Int(i),
        Item::BigInt(s) => Value::BigInt(s),
        Item::Float(s) => Value::Float(s),
        Item::Decimal(s) => Value::Decimal(s),
        _ => return None,
    };
    Some(Expr::ValueExpr(ValueExpr { value, offset }))
}
