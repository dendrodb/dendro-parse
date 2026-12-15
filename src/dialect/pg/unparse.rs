//! PG AST → canonical SQL（PP10b 已直译子集的“解析与重建”）。
//!
//! 口径与 slt 重建一致（见 `dialect/slt/unparse.rs`）：同方言 AST 直接还原为
//! SQL，保证再解析后 **AST 同构**，不承诺与输入文本逐字节相同。
//! - 多语句以 `; ` 分隔，末句不带分号（对应无分号的 `stmt_len = 0`；带尾分号
//!   的输入重建后仅 `stmt_len` 不同，见 `docs/ACTION-TRANSLATION.md`）；
//! - 整数/浮点/布尔/NULL 按原值渲染；字符串单引号转义（`''`）；位串保留
//!   `B'...'` / `X'...'` 前缀；标识符仅在语法位置不接受该关键字（或非常规
//!   字符）时加双引号，裸写关键字不改变再解析结果；
//! - `SELECT *` 由 `ColumnRef { fields: [A_Star] }` 还原为 `*`；
//! - FROM 项为 `RangeVar`：`[ONLY ][catalog.][schema.]relname [AS alias]`；
//!   连接树为 `JoinExpr`：`larg [NATURAL] <JOIN 关键字> rarg {ON quals |
//!   USING (cols) [AS alias]}`，`(…) AS alias` 形式保留括号，右子树是连接
//!   树时加括号（`JOIN` 左结合）；
//! - 表达式按优先级渲染（OR < AND < NOT < IS < 比较 < BETWEEN/IN/LIKE/SIMILAR
//!   < Op < `+ -` < `* / %` < `^` < AT TIME ZONE < COLLATE < UMINUS <
//!   TYPECAST），只在必要时补括号；覆盖 `A_Expr`（运算符/IN/LIKE/BETWEEN/
//!   SIMILAR TO/IS [NOT] DISTINCT FROM/NULLIF）、`BoolExpr`（含同位置
//!   `NOT IN`/`IS NOT DOCUMENT`/`IS NOT [form] NORMALIZED` 的中缀还原）、
//!   `NullTest`、`BooleanTest`、`CaseExpr`/`CaseWhen`、`TypeCast`（按
//!   `location` 保留 `CAST`/`::`/类型化字面量三种形态）、`CollateClause`、
//!   `RowExpr`、`FuncCall`（含 `ESCAPE`、聚合内 `ORDER BY`、`DISTINCT`/`ALL`、
//!   `WITHIN GROUP`、`FILTER`、`OVER` 窗口规格/命名窗口）、SQL 值函数
//!   （`CURRENT_TIMESTAMP` 族，第十八片）与 XML 表达式（`XMLCONCAT`/
//!   `XMLELEMENT`/`XMLFOREST`/`XMLPARSE`/`XMLPI`/`XMLROOT`/`IS DOCUMENT`/
//!   `XMLSERIALIZE`、`COLLATION FOR`/`NORMALIZE`/`IS NORMALIZED`/`XMLEXISTS`/
//!   `SYSTEM_USER`，第十八片）；
//! - 窗口：`OVER w` / `OVER (PARTITION BY … ORDER BY … ROWS/RANGE/GROUPS …)`、
//!   `WINDOW w AS (…)`，frame 按 `FRAMEOPTION_*` 位还原（含 `EXCLUDE`）；
//! - `DISTINCT` / `DISTINCT ON (…)`、`GROUP BY [DISTINCT] …`、`HAVING …`、
//!   `ORDER BY … [ASC|DESC] [NULLS FIRST|LAST]` 按原语义重建；
//! - `LIMIT`/`OFFSET` 统一渲染为 `LIMIT <expr>` / `OFFSET <expr>`（顺序固定
//!   LIMIT 在前）；`FETCH FIRST … ONLY` 的计数与 `LIMIT n` 同形，canonical 化
//!   为 `LIMIT n`；没有显式计数的 `FETCH FIRST ROW ONLY`（上游
//!   `makeIntConst(1, -1)`）保留 `FETCH` 形态以维持 `location = -1`；
//!   `WITH TIES` 只能渲染为 `FETCH FIRST … ROWS WITH TIES`；
//! - 别名统一渲染为 `AS <name>`（`BareColLabel` / 裸表别名的 AST 语义等价）；
//!   别名列名表渲染 ` (c1, c2)`（第十九片）。
//!
//! - 第十九片（查询面杂项收官）：`LATERAL` 子查询/函数表前缀还原、
//!   `RangeFunction`（`FROM f()` / `ROWS FROM (…)` [WITH ORDINALITY] +
//!   逐函数/整体列定义表）、`TABLE t` 哨兵还原（合成目标列
//!   `location = -1`）、锁定子句 `FOR … [OF …] [NOWAIT|SKIP LOCKED]`、
//!   `SELECT … INTO [TEMP|UNLOGGED] rel`、分组集 `()`/`ROLLUP`/`CUBE`/
//!   `GROUPING SETS` 与 `GROUPING()`、`ORDER BY … USING <op>`
//!   （`OPERATOR (schema.op)` 多段限定名还原）。
//!
//! - DML 扩展（第十三片）：`UPDATE … SET (a, b) = row`（按 `MultiAssignRef`
//!   折叠）、`UPDATE … FROM`、`DELETE … USING`、`INSERT … ON CONFLICT` /
//!   `DEFAULT VALUES` / `OVERRIDING`、`DROP {VIEW|INDEX} [CONCURRENTLY]`。
//!
//! 子集外的 AST 节点渲染为 `/* unsupported: <kind> */` 显式标记，绝不静默
//! 输出语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）。

use super::ast::{
    AConst, AExpr, AExprKind, AArrayExpr, AIndirection, AlterFunctionStmt, AlterOpFamilyStmt,
    AlterOperatorStmt, AlterCollationStmt, AlterEnumStmt, AlterEventTrigStmt, AlterTableStmt,
    AlterTableType, AlterTsConfigKind, AlterTSDictionaryStmt, AlterTSConfigurationStmt, AmType,
    AlterObjectDependsStmt, AlterObjectSchemaStmt, AlterOwnerStmt, CreateAmStmt, CreateEventTrigStmt, CreateTrigStmt,
    AlterDomainStmt, AlterTypeStmt, CommentStmt, CreateAssertionStmt, CreateDomainStmt,
    CreateExtensionStmt, CreateForeignTableStmt, CreatePLangStmt, DropRoleStmt, RangeTableSample,
    AlterTableMoveAllStmt, CreateConversionStmt, RangeTableFunc, RangeTableFuncCol,
    CreateEnumStmt, CreateOpClassStmt, CreateOpFamilyStmt, CompositeTypeStmt,
    CreateRangeStmt, OpClassItemKind, RuleStmt,
    AccessPriv, AlterDefaultPrivilegesStmt, AlterPolicyStmt, AlterRoleStmt, AlterRoleSetStmt,
    AlterDatabaseRefreshCollStmt, AlterDatabaseSetStmt, AlterDatabaseStmt, AlterStatsStmt,
    AlterSystemStmt, AlterTableSpaceOptionsStmt, ClusterStmt, CreateStatsStmt,
    AlterExtensionAction, AlterExtensionStmt, AlterExtensionContentsStmt, AlterFdwStmt,
    AlterForeignServerStmt, AlterPublicationAction, AlterPublicationStmt,
    AlterSubscriptionStmt, AlterSubscriptionType, AlterUserMappingStmt, CreateFdwStmt,
    CreateForeignServerStmt,
    CreateTableSpaceStmt, CreatedbStmt, CreatePublicationStmt, CreateSubscriptionStmt,
    CreateUserMappingStmt, DropdbStmt, DropOwnedStmt, DropSubscriptionStmt,
    DropTableSpaceStmt, DropUserMappingStmt, ImportForeignSchemaStmt, ImportForeignSchemaType,
    LoadStmt, PublicationObjSpec, PublicationObjSpecType, ReassignOwnedStmt,
    ReindexObjectType, ReindexStmt,
    CreatePolicyStmt, CreateRoleStmt, GrantStmt, GrantRoleStmt, GrantTargetType, PrivTarget,
    RoleStmtType, SecLabelStmt, NamedArgExpr,
    BoolExpr, BoolExprOp, BoolTestType,
    BooleanTest, CTECycleClause, CTEMaterialize, CTESearchClause, CallStmt, CaseExpr,
    CoercionContext, CoercionForm, CoalesceExpr,
    ClosePortalStmt, CollateClause, ColumnDef, ColumnRef, CommonTableExpr, ConstrType, Constraint,
    ConstraintsSetStmt, CopyStmt, CreateCastStmt, CreateFunctionStmt, CreateSchemaStmt,
    AlterSeqStmt, CreateSeqStmt, CreateStmt, CmdType,
    CreateTableAsStmt, CreateTransformStmt, CurrentOfExpr, DeallocateStmt,
    DeclareCursorStmt, DefElemAction, DefineStmt, DeleteStmt, DiscardMode, DiscardStmt, DoStmt,
    DropBehavior, DropStmt,
    ExecuteStmt, ExplainStmt, FetchDirection, FetchStmt, FuncCall, FunctionParameter,
    FunctionParameterMode, GroupingFunc, GroupingSet,
    GroupingSetKind, IndexElem, IndexStmt, InferClause, InsertStmt, IntoClause, JoinExpr, JoinType,
    JsonArrayAgg, JsonArrayConstructor, JsonArrayQueryConstructor, JsonEncoding, JsonFormatType,
    JsonIsPredicate, JsonObjectAgg,
    JsonObjectConstructor, JsonValueExpr, JsonValueType,
    LimitOption, ListenStmt, LockClauseStrength, LockStmt, LockWaitPolicy,
    MergeStmt, MergeWhenClause, MinMaxExpr,
    MinMaxOp, Node, NullTest, NullTestType, NotifyStmt, ObjectType, ObjectWithArgs, OnCommitAction,
    OnConflictAction,
    OnConflictClause, OverridingKind, ParseTree, PartitionBoundSpec, PartitionElem, PartitionSpec,
    PrepareStmt, RangeFunction, RangeSubselect,
    RangeVar, RefreshMatViewStmt, RenameStmt, ResTarget, ReturnStmt, RoleSpec, RoleSpecType, RowExpr,
    SQLValueFunction, SQLValueFunctionOp, SelectStmt, SetOperation, SortBy, SortByDir,
    SortByNulls, SubLink, SubLinkType, TableLikeClause, TransactionCmd, TransactionStmt,
    TransactionStmtKind, TruncateStmt,
    TypeCast, TypeName, UnlistenStmt, UpdateStmt, VariableSetKind, VariableSetStmt,
    VariableShowStmt, VacuumStmt, ViewStmt, WindowDef,
    XmlExpr, XmlExprOp, XmlOptionType, XmlSerialize, ACCESS_EXCLUSIVE_LOCK, ACCESS_SHARE_LOCK,
    ATTRIBUTE_IDENTITY_ALWAYS,
    ATTRIBUTE_IDENTITY_BY_DEFAULT, CREATE_TABLE_LIKE_ALL, CREATE_TABLE_LIKE_COMMENTS,
    CREATE_TABLE_LIKE_COMPRESSION, CREATE_TABLE_LIKE_CONSTRAINTS, CREATE_TABLE_LIKE_DEFAULTS,
    CREATE_TABLE_LIKE_GENERATED, CREATE_TABLE_LIKE_IDENTITY, CREATE_TABLE_LIKE_INDEXES,
    CREATE_TABLE_LIKE_STATISTICS, CREATE_TABLE_LIKE_STORAGE, CURSOR_OPT_ASENSITIVE,
    CURSOR_OPT_BINARY, CURSOR_OPT_HOLD,
    CURSOR_OPT_INSENSITIVE, CURSOR_OPT_NO_SCROLL, CURSOR_OPT_SCROLL, EXCLUSIVE_LOCK,
    FKCONSTR_ACTION_CASCADE, FKCONSTR_ACTION_NOACTION,
    FKCONSTR_ACTION_RESTRICT, FKCONSTR_ACTION_SETDEFAULT, FKCONSTR_ACTION_SETNULL,
    FKCONSTR_MATCH_FULL, FKCONSTR_MATCH_SIMPLE, FRAMEOPTION_BETWEEN, FRAMEOPTION_DEFAULTS,
    FRAMEOPTION_END_CURRENT_ROW, FRAMEOPTION_END_OFFSET_FOLLOWING,
    FRAMEOPTION_END_OFFSET_PRECEDING, FRAMEOPTION_END_UNBOUNDED_FOLLOWING,
    FRAMEOPTION_END_UNBOUNDED_PRECEDING, FRAMEOPTION_EXCLUDE_CURRENT_ROW,
    FRAMEOPTION_EXCLUDE_GROUP, FRAMEOPTION_EXCLUDE_TIES, FRAMEOPTION_GROUPS,
    FRAMEOPTION_NONDEFAULT, FRAMEOPTION_RANGE, FRAMEOPTION_ROWS, FRAMEOPTION_START_CURRENT_ROW,
    FRAMEOPTION_START_OFFSET_FOLLOWING, FRAMEOPTION_START_OFFSET_PRECEDING,
    FRAMEOPTION_START_UNBOUNDED_FOLLOWING, FRAMEOPTION_START_UNBOUNDED_PRECEDING,
    FETCH_ALL, PARTITION_STRATEGY_HASH, PARTITION_STRATEGY_LIST, PARTITION_STRATEGY_RANGE,
    NO_CHECK_OPTION, LOCAL_CHECK_OPTION, CASCADED_CHECK_OPTION,
    REPLICA_IDENTITY_DEFAULT, REPLICA_IDENTITY_FULL, REPLICA_IDENTITY_INDEX,
    REPLICA_IDENTITY_NOTHING, ROW_EXCLUSIVE_LOCK, ROW_SHARE_LOCK, SHARE_LOCK,
    SHARE_ROW_EXCLUSIVE_LOCK, SHARE_UPDATE_EXCLUSIVE_LOCK,
    TRIGGER_TYPE_AFTER, TRIGGER_TYPE_BEFORE, TRIGGER_TYPE_DELETE, TRIGGER_TYPE_INSERT,
    TRIGGER_TYPE_INSTEAD, TRIGGER_TYPE_TRUNCATE, TRIGGER_TYPE_UPDATE,
    TRIGGER_FIRES_ALWAYS, TRIGGER_FIRES_ON_ORIGIN, TRIGGER_FIRES_ON_REPLICA, TRIGGER_DISABLED,
    XML_STANDALONE_NO, XML_STANDALONE_NO_VALUE, XML_STANDALONE_OMITTED, XML_STANDALONE_YES,
};
use super::keywords_gen::KEYWORDS;

/// `ParseTree` → canonical SQL（多语句 `; ` 分隔，无尾分号）。
pub fn unparse(tree: &ParseTree) -> String {
    let mut out = String::new();
    for (i, stmt) in tree.stmts.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        out.push_str(&stmt_sql(stmt));
    }
    out
}

fn stmt_sql(node: &Node) -> String {
    match node {
        Node::RawStmt(raw) => stmt_sql(&raw.stmt),
        Node::SelectStmt(sel) => select_sql(sel),
        Node::InsertStmt(ins) => insert_sql(ins),
        Node::UpdateStmt(upd) => update_sql(upd),
        Node::DeleteStmt(del) => delete_sql(del),
        Node::CreateStmt(n) => create_table_sql(n),
        Node::IndexStmt(n) => index_sql(n),
        Node::DropStmt(n) => drop_sql(n),
        Node::AlterTableStmt(n) => alter_table_sql(n),
        Node::CreateTableAsStmt(n) => create_table_as_sql(n),
        Node::ViewStmt(n) => view_sql(n),
        Node::RenameStmt(n) => rename_sql(n),
        Node::AlterObjectSchemaStmt(n) => alter_object_schema_sql(n),
        Node::AlterOwnerStmt(n) => alter_owner_sql(n),
        Node::TransactionStmt(n) => transaction_sql(n),
        Node::VariableSetStmt(n) => variable_set_sql(n),
        Node::VariableShowStmt(n) => variable_show_sql(n),
        Node::PrepareStmt(n) => prepare_sql(n),
        Node::ExecuteStmt(n) => execute_sql(n),
        Node::DeallocateStmt(n) => deallocate_sql(n),
        Node::VacuumStmt(n) => vacuum_sql(n),
        Node::ListenStmt(n) => listen_sql(n),
        Node::NotifyStmt(n) => notify_sql(n),
        Node::UnlistenStmt(n) => unlisten_sql(n),
        Node::DiscardStmt(n) => discard_sql(n),
        Node::ClosePortalStmt(n) => close_portal_sql(n),
        Node::FetchStmt(n) => fetch_sql(n),
        Node::DeclareCursorStmt(n) => declare_cursor_sql(n),
        Node::ExplainStmt(n) => explain_sql(n),
        Node::LockStmt(n) => lock_sql(n),
        Node::CreateSeqStmt(n) => create_seq_sql(n),
        Node::AlterSeqStmt(n) => alter_seq_sql(n),
        Node::CreateSchemaStmt(n) => create_schema_sql(n),
        Node::MergeStmt(n) => merge_sql(n),
        Node::TruncateStmt(n) => truncate_sql(n),
        Node::CopyStmt(n) => copy_sql(n),
        Node::CallStmt(n) => call_sql(n),
        Node::DoStmt(n) => do_sql(n),
        Node::RefreshMatViewStmt(n) => refresh_matview_sql(n),
        Node::ConstraintsSetStmt(n) => constraints_set_sql(n),
        Node::CreateFunctionStmt(n) => create_function_sql(n),
        Node::ReturnStmt(n) => return_stmt_sql(n),
        Node::AlterFunctionStmt(n) => alter_function_sql(n),
        Node::DefineStmt(n) => define_stmt_sql(n),
        Node::AlterOperatorStmt(n) => alter_operator_sql(n),
        Node::CreateCastStmt(n) => create_cast_sql(n),
        Node::CreateTransformStmt(n) => create_transform_sql(n),
        Node::CompositeTypeStmt(n) => composite_type_sql(n),
        Node::CreateEnumStmt(n) => create_enum_sql(n),
        Node::CreateRangeStmt(n) => create_range_sql(n),
        Node::AlterEnumStmt(n) => alter_enum_sql(n),
        Node::CreateAmStmt(n) => create_am_sql(n),
        Node::CreateOpClassStmt(n) => create_opclass_sql(n),
        Node::CreateOpFamilyStmt(n) => create_opfamily_sql(n),
        Node::AlterOpFamilyStmt(n) => alter_opfamily_sql(n),
        Node::AlterTSDictionaryStmt(n) => alter_ts_dictionary_sql(n),
        Node::AlterTSConfigurationStmt(n) => alter_ts_configuration_sql(n),
        Node::AlterCollationStmt(n) => alter_collation_sql(n),
        Node::CreateTrigStmt(n) => create_trigger_sql(n),
        Node::RuleStmt(n) => rule_sql(n),
        Node::CreateEventTrigStmt(n) => create_event_trigger_sql(n),
        Node::AlterEventTrigStmt(n) => alter_event_trigger_sql(n),
        Node::AlterObjectDependsStmt(n) => alter_object_depends_sql(n),
        Node::CreateRoleStmt(n) => create_role_sql(n),
        Node::AlterRoleStmt(n) => alter_role_sql(n),
        Node::AlterRoleSetStmt(n) => alter_role_set_sql(n),
        Node::GrantStmt(n) => grant_sql(n),
        Node::GrantRoleStmt(n) => grant_role_sql(n),
        Node::AlterDefaultPrivilegesStmt(n) => alter_default_privileges_sql(n),
        Node::CreatePolicyStmt(n) => create_policy_sql(n),
        Node::AlterPolicyStmt(n) => alter_policy_sql(n),
        Node::SecLabelStmt(n) => sec_label_sql(n),
        Node::CreatedbStmt(n) => createdb_sql(n),
        Node::AlterDatabaseStmt(n) => alter_database_sql(n),
        Node::AlterDatabaseRefreshCollStmt(n) => alter_database_refresh_coll_sql(n),
        Node::AlterDatabaseSetStmt(n) => alter_database_set_sql(n),
        Node::DropdbStmt(n) => dropdb_sql(n),
        Node::CreateTableSpaceStmt(n) => create_tablespace_sql(n),
        Node::AlterTableSpaceOptionsStmt(n) => alter_tablespace_options_sql(n),
        Node::DropTableSpaceStmt(n) => drop_tablespace_sql(n),
        Node::CreateStatsStmt(n) => create_stats_sql(n),
        Node::AlterStatsStmt(n) => alter_stats_sql(n),
        Node::ClusterStmt(n) => cluster_sql(n),
        Node::ReindexStmt(n) => reindex_sql(n),
        Node::CheckPointStmt => "CHECKPOINT".to_string(),
        Node::LoadStmt(n) => load_sql(n),
        Node::AlterSystemStmt(n) => alter_system_sql(n),
        // ---- 第二十九片：FDW / SERVER / USER MAPPING / SUBSCRIPTION /
        // PUBLICATION / EXTENSION / OWNED 族 ----
        Node::CreateFdwStmt(n) => create_fdw_sql(n),
        Node::AlterFdwStmt(n) => alter_fdw_sql(n),
        Node::CreateForeignServerStmt(n) => create_server_sql(n),
        Node::AlterForeignServerStmt(n) => alter_server_sql(n),
        Node::CreateUserMappingStmt(n) => create_user_mapping_sql(n),
        Node::AlterUserMappingStmt(n) => alter_user_mapping_sql(n),
        Node::DropUserMappingStmt(n) => drop_user_mapping_sql(n),
        Node::ImportForeignSchemaStmt(n) => import_foreign_schema_sql(n),
        Node::CreatePublicationStmt(n) => create_publication_sql(n),
        Node::AlterPublicationStmt(n) => alter_publication_sql(n),
        Node::CreateSubscriptionStmt(n) => create_subscription_sql(n),
        Node::AlterSubscriptionStmt(n) => alter_subscription_sql(n),
        Node::DropSubscriptionStmt(n) => drop_subscription_sql(n),
        Node::AlterExtensionStmt(n) => alter_extension_sql(n),
        Node::AlterExtensionContentsStmt(n) => alter_extension_contents_sql(n),
        Node::DropOwnedStmt(n) => drop_owned_sql(n),
        Node::ReassignOwnedStmt(n) => reassign_owned_sql(n),
        // ---- 第三十一片：对象管理收尾 ----
        Node::CommentStmt(n) => comment_sql(n),
        Node::DropRoleStmt(n) => drop_role_sql(n),
        Node::CreateDomainStmt(n) => create_domain_sql(n),
        Node::AlterDomainStmt(n) => alter_domain_sql(n),
        Node::CreatePLangStmt(n) => create_plang_sql(n),
        Node::CreateExtensionStmt(n) => create_extension_sql(n),
        Node::CreateForeignTableStmt(n) => create_foreign_table_sql(n),
        Node::CreateAssertionStmt(n) => create_assertion_sql(n),
        Node::AlterTypeStmt(n) => alter_type_sql(n),
        // ---- 第三十二片：最终收尾 ----
        Node::CreateConversionStmt(n) => create_conversion_sql(n),
        Node::AlterTableMoveAllStmt(n) => alter_table_move_all_sql(n),
        other => unsupported(other),
    }
}

// ------------------------------------------------------ 第二十片：utility/事务

/// 事务控制语句：`BEGIN|START TRANSACTION [modes]` / `COMMIT|ROLLBACK
/// [AND [NO] CHAIN]` / `SAVEPOINT|RELEASE [SAVEPOINT] sp` /
/// `ROLLBACK [WORK] TO [SAVEPOINT] sp` / `PREPARE TRANSACTION 'gid'` /
/// `COMMIT|ROLLBACK PREPARED 'gid'`。
///
/// canonical 习惯：`WORK`/`TRANSACTION` 噪音词省略（AST 无痕迹）；
/// `ABORT`→`ROLLBACK`、`END`→`COMMIT`（上游同 kind）；`RELEASE SAVEPOINT`
/// 与 `RELEASE`、`ROLLBACK TO SAVEPOINT` 与 `ROLLBACK TO` AST 同形，取短形；
/// `AND NO CHAIN` 与缺省同形（`chain = false`），只渲染 `AND CHAIN`。
fn transaction_sql(n: &TransactionStmt) -> String {
    let modes = transaction_modes_sql(&n.options);
    match n.kind {
        TransactionStmtKind::Begin => {
            if modes.is_empty() {
                "BEGIN".to_string()
            } else {
                format!("BEGIN {modes}")
            }
        }
        TransactionStmtKind::Start => {
            if modes.is_empty() {
                "START TRANSACTION".to_string()
            } else {
                format!("START TRANSACTION {modes}")
            }
        }
        TransactionStmtKind::Commit => {
            let mut out = String::from("COMMIT");
            if n.chain {
                out.push_str(" AND CHAIN");
            }
            out
        }
        TransactionStmtKind::Rollback => {
            let mut out = String::from("ROLLBACK");
            if n.chain {
                out.push_str(" AND CHAIN");
            }
            out
        }
        TransactionStmtKind::Savepoint => {
            format!("SAVEPOINT {}", ident(&savepoint_name(n), IdentCtx::Column))
        }
        TransactionStmtKind::Release => {
            format!("RELEASE {}", ident(&savepoint_name(n), IdentCtx::Column))
        }
        TransactionStmtKind::RollbackTo => {
            format!(
                "ROLLBACK TO {}",
                ident(&savepoint_name(n), IdentCtx::Column)
            )
        }
        TransactionStmtKind::Prepare => {
            format!("PREPARE TRANSACTION {}", quoted_string(&gid(n)))
        }
        TransactionStmtKind::CommitPrepared => {
            format!("COMMIT PREPARED {}", quoted_string(&gid(n)))
        }
        TransactionStmtKind::RollbackPrepared => {
            format!("ROLLBACK PREPARED {}", quoted_string(&gid(n)))
        }
    }
}

fn savepoint_name(n: &TransactionStmt) -> String {
    match &n.savepoint_name {
        Some(s) => s.clone(),
        None => "/* unsupported: missing savepoint name */".to_string(),
    }
}

fn gid(n: &TransactionStmt) -> String {
    match &n.gid {
        Some(s) => s.clone(),
        None => "/* unsupported: missing gid */".to_string(),
    }
}

/// 事务模式项列表 → 空格连接（上游列表顺序保留）。
fn transaction_modes_sql(options: &[Node]) -> String {
    let mut parts = Vec::new();
    for opt in options {
        let Node::TransactionCmd(cmd) = opt else {
            return format!("/* unsupported: transaction option {} */", node_kind(opt));
        };
        parts.push(transaction_cmd_sql(cmd));
    }
    parts.join(" ")
}

/// `TransactionCmd`（上游 `makeDefElem` 镜像）→ 模式文本。
fn transaction_cmd_sql(cmd: &TransactionCmd) -> String {
    match cmd.defname.as_str() {
        "transaction_isolation" => {
            let Node::AConst(c) = cmd.arg.as_ref() else {
                return "/* unsupported: isolation level arg */".to_string();
            };
            match &c.sval {
                Some(level) => format!("ISOLATION LEVEL {level}"),
                None => "/* unsupported: isolation level arg */".to_string(),
            }
        }
        "transaction_read_only" => {
            let Node::AConst(c) = cmd.arg.as_ref() else {
                return "/* unsupported: read only arg */".to_string();
            };
            if c.ival != 0 {
                "READ ONLY".to_string()
            } else {
                "READ WRITE".to_string()
            }
        }
        "transaction_deferrable" => {
            let Node::AConst(c) = cmd.arg.as_ref() else {
                return "/* unsupported: deferrable arg */".to_string();
            };
            if c.ival != 0 {
                "DEFERRABLE".to_string()
            } else {
                "NOT DEFERRABLE".to_string()
            }
        }
        other => format!("/* unsupported: transaction mode {other} */"),
    }
}

/// `SET`/`RESET`：`SET [LOCAL] name TO v[, …]` / `SET name TO DEFAULT` /
/// `SET name FROM CURRENT` / `SET TRANSACTION …` /
/// `SET SESSION CHARACTERISTICS AS TRANSACTION …` /
/// `SET TRANSACTION SNAPSHOT 'id'` / `RESET name` / `RESET ALL`。
///
/// canonical 习惯：`SESSION`（会话级缺省）与裸 `SET` AST 同形，取裸形；
/// `TO` 与 `=` AST 同形，取 `TO`；特殊参数（`TIME ZONE`/`NAMES`/`ROLE`/
/// `SESSION AUTHORIZATION`/`SCHEMA`/`XML OPTION`）AST 内是普通参数名
/// （`timezone` 等），canonical 还原为普通参数形态。
fn variable_set_sql(n: &VariableSetStmt) -> String {
    match n.kind {
        VariableSetKind::ResetAll => "RESET ALL".to_string(),
        VariableSetKind::Reset => {
            format!("RESET {}", guc_name_sql(n))
        }
        VariableSetKind::SetCurrent => {
            format!("SET {} FROM CURRENT", guc_name_sql(n))
        }
        VariableSetKind::SetDefault => {
            // `SET TIME ZONE DEFAULT`/`LOCAL` 与 `SET timezone TO DEFAULT`
            // AST 同形，timezone 参数 canonical 取 TIME ZONE 特形。
            if n.name.as_deref() == Some("timezone") {
                return if n.is_local {
                    "SET LOCAL TIME ZONE DEFAULT".to_string()
                } else {
                    "SET TIME ZONE DEFAULT".to_string()
                };
            }
            let prefix = if n.is_local { "SET LOCAL " } else { "SET " };
            format!("{}{} TO DEFAULT", prefix, guc_name_sql(n))
        }
        VariableSetKind::SetValue => {
            // timezone 参数 canonical 取 `SET [LOCAL] TIME ZONE <值>` 特形：
            // `SET TIME ZONE <值>` 与 `SET timezone TO <值>` AST 同形，而
            // INTERVAL 形态（TypeCast 实参）只能经 TIME ZONE 臂再解析。
            let timezone_form = n.name.as_deref() == Some("timezone");
            let prefix = if n.is_local {
                if timezone_form {
                    "SET LOCAL TIME ZONE "
                } else {
                    "SET LOCAL "
                }
            } else if timezone_form {
                "SET TIME ZONE "
            } else {
                "SET "
            };
            let mut vals = Vec::new();
            for arg in &n.args {
                vals.push(expr_sql(arg));
            }
            if timezone_form {
                format!("{}{}", prefix, vals.join(", "))
            } else {
                format!("{}{} TO {}", prefix, guc_name_sql(n), vals.join(", "))
            }
        }
        VariableSetKind::SetMulti => match n.name.as_deref() {
            Some("TRANSACTION") => {
                format!("SET TRANSACTION {}", transaction_modes_sql(&n.args))
            }
            Some("SESSION CHARACTERISTICS") => format!(
                "SET SESSION CHARACTERISTICS AS TRANSACTION {}",
                transaction_modes_sql(&n.args)
            ),
            Some("TRANSACTION SNAPSHOT") => {
                let Node::AConst(c) = n.args.first().cloned().unwrap_or_default() else {
                    return "/* unsupported: snapshot id */".to_string();
                };
                match &c.sval {
                    Some(id) => format!("SET TRANSACTION SNAPSHOT {}", quoted_string(id)),
                    None => "/* unsupported: snapshot id */".to_string(),
                }
            }
            _ => "/* unsupported: SET MULTI form */".to_string(),
        },
    }
}

/// GUC 名（`var_name` 允许 `a.b` 点分形态）。
fn guc_name_sql(n: &VariableSetStmt) -> String {
    let Some(name) = &n.name else {
        return "/* unsupported: missing variable name */".to_string();
    };
    name.split('.')
        .map(|p| ident(p, IdentCtx::Column))
        .collect::<Vec<_>>()
        .join(".")
}

fn variable_show_sql(n: &VariableShowStmt) -> String {
    // `SHOW ALL`（专用产生式）与 `SHOW "all"`（var_name）AST 同形，
    // canonical 取关键字形态。
    if n.name == "all" {
        return "SHOW ALL".to_string();
    }
    let name = n.name.split('.')
        .map(|p| ident(p, IdentCtx::Column))
        .collect::<Vec<_>>()
        .join(".");
    format!("SHOW {name}")
}

fn prepare_sql(n: &PrepareStmt) -> String {
    let mut out = format!("PREPARE {}", ident(&n.name, IdentCtx::Column));
    if !n.argtypes.is_empty() {
        out.push_str(" (");
        for (i, t) in n.argtypes.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let Node::TypeName(tn) = t else {
                return format!("/* unsupported: PREPARE arg type {} */", node_kind(t));
            };
            out.push_str(&type_sql(tn));
        }
        out.push(')');
    }
    out.push_str(" AS ");
    out.push_str(&stmt_sql(&n.query));
    out
}

fn execute_sql(n: &ExecuteStmt) -> String {
    let mut out = format!("EXECUTE {}", ident(&n.name, IdentCtx::Column));
    if !n.params.is_empty() {
        out.push_str(" (");
        for (i, p) in n.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(p));
        }
        out.push(')');
    }
    out
}

fn deallocate_sql(n: &DeallocateStmt) -> String {
    match &n.name {
        Some(name) => format!("DEALLOCATE {}", ident(name, IdentCtx::Column)),
        None => "DEALLOCATE ALL".to_string(),
    }
}

/// `VACUUM`/`ANALYZE [(opts)] [rel [(cols)][, …]]`。legacy `FULL FREEZE …`
/// 与括号选项 AST 同形（都是 `DefElem` 列表），canonical 取括号形态。
fn vacuum_sql(n: &VacuumStmt) -> String {
    let kw = if n.is_vacuumcmd { "VACUUM" } else { "ANALYZE" };
    let mut out = String::from(kw);
    if !n.options.is_empty() {
        out.push_str(" (");
        for (i, o) in n.options.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&utility_option_sql(o));
        }
        out.push(')');
    }
    for (ri, rel) in n.rels.iter().enumerate() {
        let Node::VacuumRelation(vr) = rel else {
            return format!("/* unsupported: vacuum relation {} */", node_kind(rel));
        };
        if ri == 0 {
            out.push(' ');
        } else {
            out.push_str(", ");
        }
        out.push_str(&rel_name_sql(&vr.relation));
        if vr.relation.alias.is_some() {
            return "/* unsupported: vacuum relation alias */".to_string();
        }
        if !vr.va_cols.is_empty() {
            out.push_str(" (");
            for (i, c) in vr.va_cols.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let Node::String(col) = c else {
                    return format!("/* unsupported: vacuum column {} */", node_kind(c));
                };
                out.push_str(&ident(col, IdentCtx::Column));
            }
            out.push(')');
        }
    }
    out
}

/// `utility_option_elem` 的 `DefElem` → `name [arg]`。
fn utility_option_sql(node: &Node) -> String {
    let Node::DefElem(d) = node else {
        return format!("/* unsupported: utility option {} */", node_kind(node));
    };
    if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
        return "/* unsupported: utility option form */".to_string();
    }
    if d.arg.is_empty() {
        ident(&d.defname, IdentCtx::Column)
    } else {
        format!(
            "{} {}",
            ident(&d.defname, IdentCtx::Column),
            defelem_arg_sql(&d.arg)
        )
    }
}

/// `DefElem.arg`（典型为 `Node::String`/`Node::AConst`；`Node::String` 在
/// 选项实参位渲染为裸词（`opt_boolean_or_string` 接受 IDENT），如
/// `VACUUM (VERBOSE true)`——加引号也会再解析回同一 String 载荷，但裸词
/// 与 PG 惯用书写一致）。
fn defelem_arg_sql(arg: &Node) -> String {
    match arg {
        Node::String(s) => ident(s, IdentCtx::Column),
        other => expr_sql(other),
    }
}

fn listen_sql(n: &ListenStmt) -> String {
    format!("LISTEN {}", ident(&n.conditionname, IdentCtx::Column))
}

fn notify_sql(n: &NotifyStmt) -> String {
    let mut out = format!("NOTIFY {}", ident(&n.conditionname, IdentCtx::Column));
    if let Some(payload) = &n.payload {
        out.push_str(", ");
        out.push_str(&quoted_string(payload));
    }
    out
}

fn unlisten_sql(n: &UnlistenStmt) -> String {
    match &n.conditionname {
        Some(name) => format!("UNLISTEN {}", ident(name, IdentCtx::Column)),
        // `UNLISTEN '*'` 的 AST 是 conditionname = NULL（上游同）。
        None => "UNLISTEN *".to_string(),
    }
}

fn discard_sql(n: &DiscardStmt) -> String {
    let kw = match n.target {
        DiscardMode::All => "ALL",
        DiscardMode::Plans => "PLANS",
        DiscardMode::Sequences => "SEQUENCES",
        // `TEMP` 与 `TEMPORARY` AST 同形，canonical 取 `TEMP`。
        DiscardMode::Temp => "TEMP",
    };
    format!("DISCARD {kw}")
}

fn close_portal_sql(n: &ClosePortalStmt) -> String {
    match &n.portalname {
        Some(name) => format!("CLOSE {}", ident(name, IdentCtx::Column)),
        None => "CLOSE ALL".to_string(),
    }
}

/// `FETCH|MOVE [direction [n]] [FROM|IN] cursor`。
///
/// canonical 习惯：`FROM`/`IN` 噪音词省略；`FORWARD`/缺省方向与计数 1 的
/// 缺省形态取 `FETCH c`；`ALL` 取 `FETCH ALL c`；`FIRST`/`LAST` 保留关键字
/// （`ABSOLUTE 1`/`ABSOLUTE -1` AST 同形，取关键字形态）。
fn fetch_sql(n: &FetchStmt) -> String {
    let kw = if n.ismove { "MOVE" } else { "FETCH" };
    let body = if n.how_many == FETCH_ALL {
        match n.direction {
            FetchDirection::Forward => "ALL".to_string(),
            FetchDirection::Backward => "BACKWARD ALL".to_string(),
            _ => return "/* unsupported: FETCH ALL direction */".to_string(),
        }
    } else if n.how_many == 1 {
        match n.direction {
            FetchDirection::Forward => String::new(),
            FetchDirection::Backward => "BACKWARD".to_string(),
            FetchDirection::Absolute => "FIRST".to_string(),
            FetchDirection::Relative => "RELATIVE 1".to_string(),
        }
    } else if n.how_many == -1 && n.direction == FetchDirection::Absolute {
        // `FETCH LAST c` 与 `FETCH ABSOLUTE -1 c` AST 同形，canonical 取关键字。
        "LAST".to_string()
    } else {
        match n.direction {
            FetchDirection::Forward => n.how_many.to_string(),
            FetchDirection::Backward => format!("BACKWARD {}", n.how_many),
            FetchDirection::Absolute => format!("ABSOLUTE {}", n.how_many),
            FetchDirection::Relative => format!("RELATIVE {}", n.how_many),
        }
    };
    if body.is_empty() {
        format!("{kw} {}", ident(&n.portalname, IdentCtx::Column))
    } else {
        format!(
            "{kw} {} {}",
            body,
            ident(&n.portalname, IdentCtx::Column)
        )
    }
}

/// `DECLARE name [opts] CURSOR [WITH HOLD] FOR select`。
///
/// 上游 `DECLARE` 动作恒附加 `CURSOR_OPT_FAST_PLAN`（规划器提示），渲染时
/// 剥离；`WITHOUT HOLD` 与缺省同形，只渲染 `WITH HOLD`。
fn declare_cursor_sql(n: &DeclareCursorStmt) -> String {
    let opts = n.options & !(crate::dialect::pg::ast::CURSOR_OPT_FAST_PLAN as i32);
    let mut out = format!("DECLARE {}", ident(&n.portalname, IdentCtx::Column));
    if opts & (CURSOR_OPT_BINARY as i32) != 0 {
        out.push_str(" BINARY");
    }
    if opts & (CURSOR_OPT_NO_SCROLL as i32) != 0 {
        out.push_str(" NO SCROLL");
    }
    if opts & (CURSOR_OPT_SCROLL as i32) != 0 {
        out.push_str(" SCROLL");
    }
    if opts & (CURSOR_OPT_INSENSITIVE as i32) != 0 {
        out.push_str(" INSENSITIVE");
    }
    if opts & (CURSOR_OPT_ASENSITIVE as i32) != 0 {
        out.push_str(" ASENSITIVE");
    }
    out.push_str(" CURSOR");
    if opts & (CURSOR_OPT_HOLD as i32) != 0 {
        out.push_str(" WITH HOLD");
    }
    out.push_str(" FOR ");
    out.push_str(&stmt_sql(&n.query));
    out
}

fn explain_sql(n: &ExplainStmt) -> String {
    let mut out = String::from("EXPLAIN");
    if !n.options.is_empty() {
        out.push_str(" (");
        for (i, o) in n.options.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&utility_option_sql(o));
        }
        out.push(')');
    }
    out.push(' ');
    out.push_str(&stmt_sql(&n.query));
    out
}

/// `LOCK [TABLE] r[, …] [IN mode MODE] [NOWAIT]`。`TABLE` 缺省无 AST 痕迹，
/// canonical 省略；`IN ACCESS EXCLUSIVE MODE` 与缺省 AST 同形，取缺省
/// （省略 `IN … MODE`）。
fn lock_sql(n: &LockStmt) -> String {
    let mut out = String::from("LOCK");
    for (i, rel) in n.relations.iter().enumerate() {
        let Node::RangeVar(rv) = rel else {
            return format!("/* unsupported: lock relation {} */", node_kind(rel));
        };
        if rv.alias.is_some() {
            return "/* unsupported: LOCK relation alias */".to_string();
        }
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        out.push_str(&rel_name_sql(rv));
    }
    if n.mode != ACCESS_EXCLUSIVE_LOCK {
        let name = match n.mode {
            ACCESS_SHARE_LOCK => "ACCESS SHARE",
            ROW_SHARE_LOCK => "ROW SHARE",
            ROW_EXCLUSIVE_LOCK => "ROW EXCLUSIVE",
            SHARE_UPDATE_EXCLUSIVE_LOCK => "SHARE UPDATE EXCLUSIVE",
            SHARE_LOCK => "SHARE",
            SHARE_ROW_EXCLUSIVE_LOCK => "SHARE ROW EXCLUSIVE",
            EXCLUSIVE_LOCK => "EXCLUSIVE",
            _ => return "/* unsupported: LOCK mode */".to_string(),
        };
        out.push_str(" IN ");
        out.push_str(name);
        out.push_str(" MODE");
    }
    if n.nowait {
        out.push_str(" NOWAIT");
    }
    out
}

/// `CREATE [TEMP|UNLOGGED] SEQUENCE [IF NOT EXISTS] name [options]`。
fn create_seq_sql(n: &CreateSeqStmt) -> String {
    if n.owner_id != 0 || n.for_identity {
        return "/* unsupported: CREATE SEQUENCE extras */".to_string();
    }
    let mut out = String::from("CREATE ");
    match n.sequence.relpersistence {
        'p' => {}
        't' => out.push_str("TEMP "),
        'u' => out.push_str("UNLOGGED "),
        _ => return "/* unsupported: CREATE SEQUENCE persistence */".to_string(),
    }
    out.push_str("SEQUENCE ");
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&rel_name_sql(&n.sequence));
    for opt in &n.options {
        out.push(' ');
        out.push_str(&seq_option_sql(opt));
    }
    out
}

/// `ALTER SEQUENCE [IF EXISTS] name [options]`。
fn alter_seq_sql(n: &AlterSeqStmt) -> String {
    if n.for_identity {
        return "/* unsupported: ALTER SEQUENCE extras */".to_string();
    }
    let mut out = String::from("ALTER SEQUENCE ");
    if n.missing_ok {
        out.push_str("IF EXISTS ");
    }
    out.push_str(&rel_name_sql(&n.sequence));
    for opt in &n.options {
        out.push(' ');
        out.push_str(&seq_option_sql(opt));
    }
    out
}

/// `SeqOptElem` 的 `DefElem` → 序列选项关键词形态。
fn seq_option_sql(node: &Node) -> String {
    let Node::DefElem(d) = node else {
        return format!("/* unsupported: sequence option {} */", node_kind(node));
    };
    if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
        return "/* unsupported: sequence option form */".to_string();
    }
    match d.defname.as_str() {
        "as" => {
            let Node::TypeName(t) = d.arg.as_ref() else {
                return "/* unsupported: sequence AS type */".to_string();
            };
            format!("AS {}", type_sql(t))
        }
        "cache" => format!("CACHE {}", expr_sql(&d.arg)),
        "cycle" => {
            let Node::AConst(c) = d.arg.as_ref() else {
                return "/* unsupported: cycle arg */".to_string();
            };
            match c.bool {
                Some(true) => "CYCLE".to_string(),
                Some(false) => "NO CYCLE".to_string(),
                _ => "/* unsupported: cycle arg */".to_string(),
            }
        }
        "increment" => format!("INCREMENT {}", expr_sql(&d.arg)),
        "logged" => "LOGGED".to_string(),
        "unlogged" => "UNLOGGED".to_string(),
        // arg 为 `Node::Empty` 的 `maxvalue`/`minvalue` 是 `NO MAXVALUE`/
        // `NO MINVALUE`（上游 makeDefElem(name, NULL)）。
        "maxvalue" if d.arg.is_empty() => "NO MAXVALUE".to_string(),
        "minvalue" if d.arg.is_empty() => "NO MINVALUE".to_string(),
        "maxvalue" => format!("MAXVALUE {}", expr_sql(&d.arg)),
        "minvalue" => format!("MINVALUE {}", expr_sql(&d.arg)),
        "owned_by" => {
            let Node::List(parts) = d.arg.as_ref() else {
                return "/* unsupported: OWNED BY name */".to_string();
            };
            let mut out = String::from("OWNED BY ");
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    out.push('.');
                }
                let Node::String(s) = p else {
                    return "/* unsupported: OWNED BY name */".to_string();
                };
                out.push_str(&ident(s, IdentCtx::Column));
            }
            out
        }
        "sequence_name" => {
            let Node::List(parts) = d.arg.as_ref() else {
                return "/* unsupported: SEQUENCE NAME */".to_string();
            };
            let mut out = String::from("SEQUENCE NAME ");
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    out.push('.');
                }
                let Node::String(s) = p else {
                    return "/* unsupported: SEQUENCE NAME */".to_string();
                };
                out.push_str(&ident(s, IdentCtx::Column));
            }
            out
        }
        "start" => format!("START {}", expr_sql(&d.arg)),
        // arg 为 `Node::Empty` 的 `restart` 是裸 `RESTART`。
        "restart" if d.arg.is_empty() => "RESTART".to_string(),
        "restart" => format!("RESTART {}", expr_sql(&d.arg)),
        other => format!("/* unsupported: sequence option {other} */"),
    }
}

/// `alter_identity_column_option` 的 `DefElem` → `RESTART [WITH n]` /
/// `SET GENERATED ALWAYS|BY DEFAULT` / `SET <序列选项>`（第二十五片）。
///
/// `as` / `restart`（SET 形态）/ `owned_by` 三个 defname 在解析期被上游
/// 同文案错误拒绝，canonical 面不会出现。
fn identity_option_sql(node: &Node) -> String {
    let Node::DefElem(d) = node else {
        return format!("/* unsupported: identity option {} */", node_kind(node));
    };
    match d.defname.as_str() {
        "restart" => {
            if d.arg.is_empty() {
                "RESTART".to_string()
            } else {
                format!("RESTART WITH {}", expr_sql(&d.arg))
            }
        }
        "generated" => {
            let Node::AConst(c) = d.arg.as_ref() else {
                return "/* unsupported: GENERATED arg */".to_string();
            };
            match c.ival {
                x if x == ATTRIBUTE_IDENTITY_ALWAYS as i64 => {
                    "SET GENERATED ALWAYS".to_string()
                }
                x if x == ATTRIBUTE_IDENTITY_BY_DEFAULT as i64 => {
                    "SET GENERATED BY DEFAULT".to_string()
                }
                _ => "/* unsupported: GENERATED value */".to_string(),
            }
        }
        // SET <SeqOptElem>：复用序列选项渲染（`SET ` 前缀重挂 SET 关键字）。
        other => {
            let body = seq_option_sql(node);
            if body.contains("unsupported") {
                return format!("/* unsupported: identity option {other} */");
            }
            format!("SET {body}")
        }
    }
}

/// `CREATE SCHEMA [IF NOT EXISTS] [name] [AUTHORIZATION role]`。
fn create_schema_sql(n: &CreateSchemaStmt) -> String {
    let mut out = String::from("CREATE SCHEMA ");
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(name) = &n.schemaname {
        out.push_str(&ident(name, IdentCtx::Column));
        out.push(' ');
    }
    if let Node::RoleSpec(role) = n.authrole.as_ref() {
        out.push_str("AUTHORIZATION ");
        out.push_str(&role_spec_sql(role));
    }
    out.trim_end().to_string()
}

/// `RoleSpec` → `name` / `public` / `current_user` / `session_user` /
/// `current_role`。
fn role_spec_sql(r: &RoleSpec) -> String {
    match r.roletype {
        RoleSpecType::Cstring => ident(
            r.rolename.as_deref().unwrap_or("/* unsupported: role */"),
            IdentCtx::Column,
        ),
        RoleSpecType::Public => "public".to_string(),
        RoleSpecType::CurrentUser => "current_user".to_string(),
        RoleSpecType::SessionUser => "session_user".to_string(),
        RoleSpecType::CurrentRole => "current_role".to_string(),
    }
}

// ------------------------------------------------------ 第二十三片：DML/utility 补充

/// `[WITH …] MERGE INTO <target [AS alias]> USING <source> ON <cond>
/// <when…>`。WHEN 分支按语法顺序还原；`AND` 附加条件渲染在 `MATCHED`
/// 关键字之后；`DELETE` 分支无 `SET`。
fn merge_sql(n: &MergeStmt) -> String {
    let mut out = String::new();
    if !n.with_clause.is_empty() {
        out.push_str(&with_clause_sql(&n.with_clause));
        out.push(' ');
    }
    if n.relation.relpersistence != 'p' {
        return "/* unsupported: MERGE target persistence */".to_string();
    }
    out.push_str("MERGE INTO ");
    out.push_str(&rangevar_sql(&n.relation));
    out.push_str(" USING ");
    out.push_str(&merge_source_sql(&n.source));
    out.push_str(" ON ");
    out.push_str(&expr_sql(&n.join_condition));
    for w in &n.merge_when_list {
        let Node::MergeWhenClause(c) = w else {
            return format!("/* unsupported: MERGE WHEN {} */", node_kind(w));
        };
        out.push_str(" WHEN ");
        if !c.matched {
            out.push_str("NOT ");
        }
        out.push_str("MATCHED");
        if !c.condition.is_empty() {
            out.push_str(" AND ");
            out.push_str(&expr_sql(&c.condition));
        }
        out.push_str(" THEN ");
        out.push_str(&merge_action_sql(c));
    }
    out
}

/// `MERGE` 的 USING 源（`table_ref` 产物：`RangeVar` / 子查询 / 函数表等，
/// 与 FROM 项同渲染通道）。
fn merge_source_sql(node: &Node) -> String {
    match node {
        Node::RangeVar(_) | Node::RangeSubselect(_) | Node::RangeFunction(_) => {
            from_item_sql(node)
        }
        // `USING (SELECT …)` / `USING function(…)` 的括号形态在 AST 中是
        // 裸子查询/函数表（`table_ref` 不保留括号），按 FROM 项渲染即可；
        // 其余（`JoinExpr` 等）同样交给 from_item_sql。
        _ => from_item_sql(node),
    }
}

/// `WHEN … THEN <action>` 的动作分支。
fn merge_action_sql(c: &MergeWhenClause) -> String {
    match c.command_type {
        CmdType::Update => {
            if !c.values.is_empty() {
                return "/* unsupported: MERGE UPDATE payload */".to_string();
            }
            format!("UPDATE SET {}", update_assignments_sql(&c.target_list))
        }
        CmdType::Delete => {
            if !c.target_list.is_empty() || !c.values.is_empty() {
                return "/* unsupported: MERGE DELETE payload */".to_string();
            }
            "DELETE".to_string()
        }
        CmdType::Insert => {
            if !c.target_list.is_empty() && c.values.is_empty() {
                return "/* unsupported: MERGE INSERT columns without VALUES */".to_string();
            }
            // 列清单在 OVERRIDING 之前（merge_insert 产生式的语法顺序）。
            let mut out = String::from("INSERT");
            if !c.target_list.is_empty() {
                out.push_str(" (");
                for (i, col) in c.target_list.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let Node::ResTarget(rt) = col else {
                        return "/* unsupported: MERGE INSERT columns */".to_string();
                    };
                    if !rt.indirection.is_empty() || rt.name.is_none() {
                        return "/* unsupported: MERGE INSERT columns */".to_string();
                    }
                    out.push_str(&ident(
                        rt.name.as_deref().unwrap_or_default(),
                        IdentCtx::Column,
                    ));
                }
                out.push(')');
            }
            match c.r#override {
                OverridingKind::None => {}
                OverridingKind::User => out.push_str(" OVERRIDING USER VALUE"),
                OverridingKind::System => out.push_str(" OVERRIDING SYSTEM VALUE"),
            }
            if c.values.is_empty() {
                out.push_str(" DEFAULT VALUES");
            } else {
                out.push_str(" VALUES (");
                for (i, v) in c.values.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&expr_sql(v));
                }
                out.push(')');
            }
            out
        }
        CmdType::Nothing => {
            if !c.target_list.is_empty() || !c.values.is_empty() {
                return "/* unsupported: MERGE DO NOTHING payload */".to_string();
            }
            "DO NOTHING".to_string()
        }
        _ => "/* unsupported: MERGE action */".to_string(),
    }
}

/// `TRUNCATE [TABLE] rel[, …] [RESTART IDENTITY] [CASCADE]`。
///
/// canonical 习惯：`TABLE` 噪音词省略；`CONTINUE IDENTITY` 与缺省同形
/// （`restart_seqs = false`）不渲染；`RESTRICT` 缺省不渲染。
fn truncate_sql(n: &TruncateStmt) -> String {
    if n.relations.is_empty() {
        return "/* unsupported: TRUNCATE without relations */".to_string();
    }
    let mut out = String::from("TRUNCATE ");
    for (i, rel) in n.relations.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::RangeVar(rv) = rel else {
            return format!("/* unsupported: TRUNCATE relation {} */", node_kind(rel));
        };
        if rv.alias.is_some() {
            return "/* unsupported: TRUNCATE relation alias */".to_string();
        }
        out.push_str(&rel_name_sql(rv));
    }
    if n.restart_seqs {
        out.push_str(" RESTART IDENTITY");
    }
    if n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `COPY …` 的 canonical 还原：旧式选项语法（`BINARY` 前缀 / `CSV`/
/// `DELIMITERS`/`NULL AS`/`HEADER`/`FREEZE`/`QUOTE AS`/`ESCAPE AS`/
/// `FORCE QUOTE|NOT NULL|NULL`/`ENCODING`）。新旧两种书写语法在 AST 层
/// 统一为 `DefElem` 列表，无法区分书写形态，统一按旧式渲染；不能改写成
/// 旧式语法的选项（泛型名 / 数值参数 / 嵌套列表等）整句标记 unsupported。
///
/// **PA8 讨论项 1**：`STDIN`/`STDOUT`/`PROGRAM` 与文件名按原文忠实还原
/// （AST 镜像），wire 执行语义不在本仓范围。
fn copy_sql(n: &CopyStmt) -> String {
    // 选项先渲染（`BINARY` 前缀需要从列表抽出），再拼主体。
    let mut binary_prefix = String::new();
    let mut opts = String::new();
    for (i, o) in n.options.iter().enumerate() {
        let Node::DefElem(d) = o else {
            return format!("/* unsupported: COPY option {} */", node_kind(o));
        };
        let Some(piece) = copy_option_sql(d) else {
            return "/* unsupported: COPY option shape */".to_string();
        };
        if i == 0
            && d.defname == "format"
            && matches!(d.arg.as_ref(), Node::String(s) if s.eq_ignore_ascii_case("binary"))
        {
            // 上游 `opt_binary` 产物恒为 options 首项（先 lappend 再拼
            // copy_delimiter/copy_options）；渲染为语句前缀 BINARY。
            binary_prefix.push_str("BINARY ");
            continue;
        }
        if !opts.is_empty() {
            opts.push(' ');
        }
        opts.push_str(&piece);
    }
    let mut out = String::from("COPY ");
    out.push_str(&binary_prefix);
    if let Some(rel) = &n.relation {
        if !n.query.is_empty() {
            return "/* unsupported: COPY relation and query */".to_string();
        }
        out.push_str(&rangevar_sql(rel));
        if !n.attlist.is_empty() {
            let Some(cols) = column_name_list_sql(&n.attlist) else {
                return "/* unsupported: COPY column list */".to_string();
            };
            out.push_str(" (");
            out.push_str(&cols);
            out.push(')');
        }
    } else if n.query.is_empty() {
        return "/* unsupported: COPY without source */".to_string();
    } else {
        if !n.attlist.is_empty() {
            return "/* unsupported: COPY query with column list */".to_string();
        }
        out.push_str("(");
        out.push_str(&stmt_sql(&n.query));
        out.push_str(")");
    }
    out.push_str(if n.is_from { " FROM " } else { " TO " });
    if n.is_program {
        let Some(f) = &n.filename else {
            return "/* unsupported: COPY PROGRAM without command */".to_string();
        };
        out.push_str("PROGRAM ");
        out.push_str(&quoted_string(f));
    } else {
        match &n.filename {
            Some(f) => out.push_str(&quoted_string(f)),
            // FROM + 无文件名 = STDIN；TO + 无文件名 = STDOUT（上游同语义）。
            None => out.push_str(if n.is_from { "STDIN" } else { "STDOUT" }),
        }
    }
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    if !n.where_clause.is_empty() {
        if !n.is_from {
            return "/* unsupported: COPY TO with WHERE */".to_string();
        }
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&n.where_clause));
    }
    out
}

/// 单个 COPY 选项（旧式语法渲染）；改写不出的形态返回 `None`。
fn copy_option_sql(d: &super::ast::DefElem) -> Option<String> {
    match d.defname.as_str() {
        "format" => match d.arg.as_ref() {
            // 泛型语法经 `NonReservedWord_or_Sconst` 保留书写大小写
            // （`FORMAT CSV` → "CSV"）；按值小写判定，渲染大写关键字。
            Node::String(s)
                if s.eq_ignore_ascii_case("binary") || s.eq_ignore_ascii_case("csv") =>
            {
                Some(s.to_ascii_uppercase())
            }
            _ => None,
        },
        "freeze" | "header" => match d.arg.as_ref() {
            // 旧式 `FREEZE`/`HEADER` 的 arg 是 makeBoolean(true)（bool 载荷）。
            // 泛型裸写（`(HEADER)`，arg = NULL）与 true 语义等价（上游
            // transformCopyOptions 同口径），canonical 化为旧式关键字
            // （受控偏差：AST 无法区分两种书写，canonical 取旧式）；泛型
            // 显式字符串参数（`HEADER false` 等）无法用旧式语法忠实还原。
            Node::AConst(c) if c.bool == Some(true) => Some(d.defname.to_uppercase()),
            Node::Empty => Some(d.defname.to_uppercase()),
            _ => None,
        },
        "delimiter" => {
            let Node::String(s) = d.arg.as_ref() else {
                return None;
            };
            Some(format!("DELIMITERS {}", quoted_string(s)))
        }
        "null" | "quote" | "escape" | "encoding" => {
            let Node::String(s) = d.arg.as_ref() else {
                return None;
            };
            let kw = match d.defname.as_str() {
                "null" => "NULL AS",
                "quote" => "QUOTE AS",
                "escape" => "ESCAPE AS",
                _ => "ENCODING",
            };
            Some(format!("{} {}", kw, quoted_string(s)))
        }
        "force_quote" => match d.arg.as_ref() {
            Node::List(items) => {
                let cols = column_name_list_sql(items)?;
                Some(format!("FORCE QUOTE {}", cols))
            }
            Node::AStar => Some("FORCE QUOTE *".to_string()),
            _ => None,
        },
        "force_not_null" | "force_null" => {
            let Node::List(items) = d.arg.as_ref() else {
                return None;
            };
            let cols = column_name_list_sql(items)?;
            let kw = if d.defname == "force_not_null" {
                "FORCE NOT NULL "
            } else {
                "FORCE NULL "
            };
            Some(format!("{}{}", kw, cols))
        }
        _ => None,
    }
}

/// `CALL proc(args)`。
fn call_sql(n: &CallStmt) -> String {
    if n.func_call.is_empty() {
        return "/* unsupported: CALL without procedure */".to_string();
    }
    format!("CALL {}", expr_sql(&n.func_call))
}

/// `DO [LANGUAGE x] 'body'`（PA8 讨论项 2：体不解析，arg 为原文字符串）。
///
/// canonical 习惯：`LANGUAGE` 在体之前（两选项书写顺序 AST 无法区分）；
/// 体统一渲染为字符串字面量（`$$body$$` 与 `'body'` 的 AST 同形）。
fn do_sql(n: &DoStmt) -> String {
    let mut language: Option<String> = None;
    let mut body: Option<String> = None;
    for a in &n.args {
        let Node::DefElem(d) = a else {
            return format!("/* unsupported: DO arg {} */", node_kind(a));
        };
        match d.defname.as_str() {
            "language" => {
                let Node::String(s) = d.arg.as_ref() else {
                    return "/* unsupported: DO language */".to_string();
                };
                language = Some(ident(s, IdentCtx::Column));
            }
            "as" => {
                let Node::String(s) = d.arg.as_ref() else {
                    return "/* unsupported: DO body */".to_string();
                };
                body = Some(s.clone());
            }
            other => {
                return format!("/* unsupported: DO option {other} */");
            }
        }
    }
    let Some(body) = body else {
        return "/* unsupported: DO without body */".to_string();
    };
    let mut out = String::from("DO ");
    if let Some(lang) = language {
        out.push_str("LANGUAGE ");
        out.push_str(&lang);
        out.push(' ');
    }
    out.push_str(&quoted_string(&body));
    out
}

/// `REFRESH MATERIALIZED VIEW [CONCURRENTLY] name [WITH NO DATA]`。
fn refresh_matview_sql(n: &RefreshMatViewStmt) -> String {
    if n.relation.relpersistence != 'p' {
        return "/* unsupported: REFRESH target persistence */".to_string();
    }
    let mut out = String::from("REFRESH MATERIALIZED VIEW ");
    if n.concurrent {
        out.push_str("CONCURRENTLY ");
    }
    out.push_str(&rel_name_sql(&n.relation));
    if n.skip_data {
        out.push_str(" WITH NO DATA");
    }
    out
}

/// `SET CONSTRAINTS {ALL | a, b} {DEFERRED|IMMEDIATE}`（空列表 = `ALL`）。
fn constraints_set_sql(n: &ConstraintsSetStmt) -> String {
    let mut out = String::from("SET CONSTRAINTS ");
    if n.constraints.is_empty() {
        out.push_str("ALL");
    } else {
        for (i, c) in n.constraints.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let Node::RangeVar(rv) = c else {
                return format!("/* unsupported: constraint name {} */", node_kind(c));
            };
            if rv.alias.is_some() {
                return "/* unsupported: constraint name alias */".to_string();
            }
            out.push_str(&rel_name_sql(rv));
        }
    }
    out.push_str(if n.deferred { " DEFERRED" } else { " IMMEDIATE" });
    out
}

/// `LIKE tbl [INCLUDING|EXCLUDING <option>…]`（位掩码按上游
/// `CREATE_TABLE_LIKE_*` 位序全列出；`INCLUDING ALL` 的
/// `PG_INT32_MAX` 哨兵先判 `ALL`，再补出被 `EXCLUDING` 清掉的具名位）。
fn table_like_clause_sql(n: &TableLikeClause) -> String {
    if n.relation.alias.is_some() {
        return "/* unsupported: LIKE relation alias */".to_string();
    }
    let named = [
        (CREATE_TABLE_LIKE_COMMENTS, "COMMENTS"),
        (CREATE_TABLE_LIKE_COMPRESSION, "COMPRESSION"),
        (CREATE_TABLE_LIKE_CONSTRAINTS, "CONSTRAINTS"),
        (CREATE_TABLE_LIKE_DEFAULTS, "DEFAULTS"),
        (CREATE_TABLE_LIKE_GENERATED, "GENERATED"),
        (CREATE_TABLE_LIKE_IDENTITY, "IDENTITY"),
        (CREATE_TABLE_LIKE_INDEXES, "INDEXES"),
        (CREATE_TABLE_LIKE_STATISTICS, "STATISTICS"),
        (CREATE_TABLE_LIKE_STORAGE, "STORAGE"),
    ];
    let named_mask = named.iter().fold(0i64, |acc, (bit, _)| acc | bit);
    let unnamed = n.options & !named_mask;
    let mut parts: Vec<String> = Vec::new();
    if unnamed != 0 {
        // 位只能来自 `INCLUDING ALL`（置上 23 个匿名位）；EXCLUDING 只清
        // 具名位。形状不符（位形语法不可达）标记 unsupported。
        if unnamed != (CREATE_TABLE_LIKE_ALL & !named_mask) {
            return "/* unsupported: LIKE options shape */".to_string();
        }
        parts.push("INCLUDING ALL".to_string());
        for (bit, name) in named {
            if n.options & bit == 0 {
                parts.push(format!("EXCLUDING {name}"));
            }
        }
    } else {
        for (bit, name) in named {
            if n.options & bit != 0 {
                parts.push(format!("INCLUDING {name}"));
            }
        }
    }
    let mut out = String::from("LIKE ");
    out.push_str(&rel_name_sql(&n.relation));
    for p in parts {
        out.push(' ');
        out.push_str(&p);
    }
    out
}

// ---------------------------------------------- 第二十四片：函数/过程/聚合/CAST

/// `func_name` / `function_with_argtypes` 的限定名渲染：
/// - 单段 + `args_unspecified`：`type_func_name_keyword` | `ColId`（仅保留字需引号）；
/// - 单段 + 带括号：`type_function_name`（`IdentCtx::FuncName`）；
/// - 多段：`ColId indirection`（首段 `Column`，后续 `Label`）。
fn func_sig_name_sql(names: &[Node], args_unspecified: bool) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    if names.len() == 1 {
        let Node::String(s) = &names[0] else {
            return None;
        };
        if args_unspecified {
            let bare = is_simple_ident(s)
                && !matches!(keyword_category(s), Some("RESERVED_KEYWORD"));
            return Some(if bare {
                s.clone()
            } else {
                format!("\"{}\"", s.replace('"', "\"\""))
            });
        }
        return Some(ident(s, IdentCtx::FuncName));
    }
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push('.');
        }
        let ctx = if i == 0 {
            IdentCtx::Column
        } else {
            IdentCtx::Label
        };
        out.push_str(&ident(s, ctx));
    }
    Some(out)
}

/// `any_operator`（`[schema.]op`）：前段 `ColId`、末段原始运算符拼写。
fn any_operator_sql(names: &[Node]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push('.');
        }
        if i + 1 == names.len() {
            out.push_str(s);
        } else {
            out.push_str(&ident(s, IdentCtx::Column));
        }
    }
    Some(out)
}

/// `def_arg: qual_all_Op` 渲染：单段裸运算符，多段 `OPERATOR (schema.op)`。
fn qual_all_op_arg_sql(names: &[Node]) -> Option<String> {
    if names.len() == 1 {
        let Node::String(op) = &names[0] else {
            return None;
        };
        Some(op.clone())
    } else {
        Some(format!("OPERATOR ({})", any_operator_sql(names)?))
    }
}

/// `NonReservedWord_or_Sconst`：非保留简单标识符裸写，其余用单引号字符串。
fn nonreserved_or_sconst_sql(s: &str) -> String {
    if is_simple_ident(s) && !matches!(keyword_category(s), Some("RESERVED_KEYWORD")) {
        s.to_string()
    } else {
        quoted_string(s)
    }
}

/// `old_aggr_elem` 键名（仅接受 `IDENT`，任何关键字都加双引号）。
fn strict_ident(s: &str) -> String {
    if is_simple_ident(s) && keyword_category(s).is_none() {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('"', "\"\""))
    }
}

/// `FunctionParameter`（`func_arg` / `func_arg_with_default` / `table_func_column` /
/// `aggr_arg`）渲染。
fn func_param_sql(fp: &FunctionParameter) -> String {
    let mut out = String::new();
    match fp.mode {
        FunctionParameterMode::In => out.push_str("IN "),
        FunctionParameterMode::Out => out.push_str("OUT "),
        FunctionParameterMode::InOut => out.push_str("INOUT "),
        FunctionParameterMode::Variadic => out.push_str("VARIADIC "),
        FunctionParameterMode::Table | FunctionParameterMode::Default => {}
    }
    if let Some(name) = &fp.name {
        out.push_str(&ident(name, IdentCtx::FuncName));
        out.push(' ');
    }
    out.push_str(&type_sql(&fp.arg_type));
    if !fp.defexpr.is_empty() {
        out.push_str(" DEFAULT ");
        out.push_str(&expr_sql(&fp.defexpr));
    }
    out
}

/// `function_with_argtypes` 渲染。
fn func_with_argtypes_sql(owa: &ObjectWithArgs) -> Option<String> {
    let name = func_sig_name_sql(&owa.objname, owa.args_unspecified)?;
    if owa.args_unspecified {
        return Some(name);
    }
    let mut args = Vec::with_capacity(owa.objfuncargs.len());
    for a in &owa.objfuncargs {
        let Node::FunctionParameter(fp) = a else {
            return None;
        };
        args.push(func_param_sql(fp));
    }
    Some(format!("{name}({})", args.join(", ")))
}

/// `aggregate_with_argtypes` 渲染（空参为 `(*)`；ordered-set 形态与普通形态在
/// `ObjectWithArgs` 中无 `ndirectargs` 区分，canonical 取逗号列表）。
fn aggr_with_argtypes_sql(owa: &ObjectWithArgs) -> Option<String> {
    let name = func_sig_name_sql(&owa.objname, false)?;
    if owa.objfuncargs.is_empty() {
        return Some(format!("{name}(*)"));
    }
    let mut args = Vec::with_capacity(owa.objfuncargs.len());
    for a in &owa.objfuncargs {
        let Node::FunctionParameter(fp) = a else {
            return None;
        };
        args.push(func_param_sql(fp));
    }
    Some(format!("{name}({})", args.join(", ")))
}

/// `operator_with_argtypes` 渲染：`op(left, right)`（`Node::Empty` → `NONE`）。
fn oper_with_argtypes_sql(owa: &ObjectWithArgs) -> Option<String> {
    let name = any_operator_sql(&owa.objname)?;
    if owa.objargs.len() != 2 {
        return None;
    }
    let render_side = |n: &Node| -> Option<String> {
        match n {
            Node::Empty => Some("NONE".to_string()),
            Node::TypeName(tn) => Some(type_sql(tn)),
            _ => None,
        }
    };
    let left = render_side(&owa.objargs[0])?;
    let right = render_side(&owa.objargs[1])?;
    Some(format!("{name}({left}, {right})"))
}

/// `createfunc_opt_item` / `common_func_opt_item` 单项 `DefElem` 渲染。
fn func_option_sql(node: &Node) -> Option<String> {
    let Node::DefElem(d) = node else {
        return None;
    };
    match d.defname.as_str() {
        "as" => {
            let Node::List(items) = d.arg.as_ref() else {
                return None;
            };
            match items.as_slice() {
                [Node::String(s)] => Some(format!("AS {}", quoted_string(s))),
                [Node::String(s1), Node::String(s2)] => {
                    Some(format!("AS {}, {}", quoted_string(s1), quoted_string(s2)))
                }
                _ => None,
            }
        }
        "language" => {
            let Node::String(s) = d.arg.as_ref() else {
                return None;
            };
            Some(format!("LANGUAGE {}", nonreserved_or_sconst_sql(s)))
        }
        "transform" => {
            let Node::List(types) = d.arg.as_ref() else {
                return None;
            };
            if types.is_empty() {
                return None;
            }
            let mut parts = Vec::with_capacity(types.len());
            for t in types {
                let Node::TypeName(tn) = t else {
                    return None;
                };
                parts.push(format!("FOR TYPE {}", type_sql(tn)));
            }
            Some(format!("TRANSFORM {}", parts.join(", ")))
        }
        "window" => match d.arg.as_ref() {
            Node::AConst(c) if c.bool == Some(true) => Some("WINDOW".to_string()),
            _ => None,
        },
        "strict" => match d.arg.as_ref() {
            Node::AConst(c) if c.bool == Some(true) => Some("STRICT".to_string()),
            Node::AConst(c) if c.bool == Some(false) => Some("CALLED ON NULL INPUT".to_string()),
            _ => None,
        },
        "volatility" => match d.arg.as_ref() {
            Node::String(s) if s == "immutable" => Some("IMMUTABLE".to_string()),
            Node::String(s) if s == "stable" => Some("STABLE".to_string()),
            Node::String(s) if s == "volatile" => Some("VOLATILE".to_string()),
            _ => None,
        },
        "security" => match d.arg.as_ref() {
            Node::AConst(c) if c.bool == Some(true) => Some("SECURITY DEFINER".to_string()),
            Node::AConst(c) if c.bool == Some(false) => Some("SECURITY INVOKER".to_string()),
            _ => None,
        },
        "leakproof" => match d.arg.as_ref() {
            Node::AConst(c) if c.bool == Some(true) => Some("LEAKPROOF".to_string()),
            Node::AConst(c) if c.bool == Some(false) => Some("NOT LEAKPROOF".to_string()),
            _ => None,
        },
        "cost" => match d.arg.as_ref() {
            Node::AConst(c) => Some(format!("COST {}", aconst_sql(c))),
            _ => None,
        },
        "rows" => match d.arg.as_ref() {
            Node::AConst(c) => Some(format!("ROWS {}", aconst_sql(c))),
            _ => None,
        },
        "support" => {
            let Node::List(parts) = d.arg.as_ref() else {
                return None;
            };
            if parts.is_empty() {
                return None;
            }
            let mut out = String::from("SUPPORT ");
            for (i, p) in parts.iter().enumerate() {
                let Node::String(s) = p else {
                    return None;
                };
                if i > 0 {
                    out.push('.');
                }
                let ctx = if i == 0 {
                    IdentCtx::Column
                } else {
                    IdentCtx::Label
                };
                out.push_str(&ident(s, ctx));
            }
            Some(out)
        }
        "set" => match d.arg.as_ref() {
            Node::VariableSetStmt(vs) => Some(variable_set_sql(vs)),
            _ => None,
        },
        "parallel" => match d.arg.as_ref() {
            Node::String(s) => Some(format!("PARALLEL {}", ident(s, IdentCtx::Column))),
            _ => None,
        },
        _ => None,
    }
}

/// `CREATE [OR REPLACE] FUNCTION|PROCEDURE name(args) [RETURNS ...] [opts] [body]`。
fn create_function_sql(n: &CreateFunctionStmt) -> String {
    let Some(name) = func_sig_name_sql(&n.funcname, false) else {
        return "/* unsupported: CreateFunctionStmt name */".to_string();
    };
    let mut input_params = Vec::new();
    let mut table_params = Vec::new();
    for p in &n.parameters {
        let Node::FunctionParameter(fp) = p else {
            return "/* unsupported: CreateFunctionStmt parameter */".to_string();
        };
        if fp.mode == FunctionParameterMode::Table {
            table_params.push(func_param_sql(fp));
        } else {
            input_params.push(func_param_sql(fp));
        }
    }
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    out.push_str(if n.is_procedure {
        "PROCEDURE "
    } else {
        "FUNCTION "
    });
    out.push_str(&name);
    out.push('(');
    out.push_str(&input_params.join(", "));
    out.push(')');
    if !table_params.is_empty() {
        if n.is_procedure {
            return "/* unsupported: PROCEDURE with TABLE params */".to_string();
        }
        out.push_str(" RETURNS TABLE (");
        out.push_str(&table_params.join(", "));
        out.push(')');
    } else if let Some(rt) = &n.return_type {
        if n.is_procedure {
            return "/* unsupported: PROCEDURE with return_type */".to_string();
        }
        out.push_str(" RETURNS ");
        out.push_str(&type_sql(rt));
    }
    for opt in &n.options {
        let Some(rendered) = func_option_sql(opt) else {
            return "/* unsupported: CreateFunctionStmt option */".to_string();
        };
        out.push(' ');
        out.push_str(&rendered);
    }
    if !n.sql_body.is_empty() {
        match n.sql_body.as_ref() {
            Node::ReturnStmt(r) => {
                out.push(' ');
                out.push_str(&return_stmt_sql(r));
            }
            Node::List(outer) if outer.len() == 1 => {
                let Node::List(stmts) = &outer[0] else {
                    return "/* unsupported: CreateFunctionStmt sql_body */".to_string();
                };
                if stmts.is_empty() {
                    out.push_str(" BEGIN ATOMIC END");
                } else {
                    out.push_str(" BEGIN ATOMIC ");
                    for (i, s) in stmts.iter().enumerate() {
                        if i > 0 {
                            out.push(' ');
                        }
                        out.push_str(&stmt_sql(s));
                        out.push(';');
                    }
                    out.push_str(" END");
                }
            }
            _ => return "/* unsupported: CreateFunctionStmt sql_body */".to_string(),
        }
    }
    out
}

/// `RETURN expr`（SQL 标准函数体）。
fn return_stmt_sql(n: &ReturnStmt) -> String {
    format!("RETURN {}", expr_sql(&n.returnval))
}

/// `ALTER FUNCTION|PROCEDURE|ROUTINE name[(args)] opts`。
fn alter_function_sql(n: &AlterFunctionStmt) -> String {
    let kw = match n.objtype {
        ObjectType::Function => "FUNCTION",
        ObjectType::Procedure => "PROCEDURE",
        ObjectType::Routine => "ROUTINE",
        _ => return "/* unsupported: AlterFunctionStmt objtype */".to_string(),
    };
    let Some(sig) = func_with_argtypes_sql(&n.func) else {
        return "/* unsupported: AlterFunctionStmt signature */".to_string();
    };
    if n.actions.is_empty() {
        return "/* unsupported: AlterFunctionStmt empty actions */".to_string();
    }
    let mut out = format!("ALTER {kw} {sig}");
    for act in &n.actions {
        let Some(rendered) = func_option_sql(act) else {
            return "/* unsupported: AlterFunctionStmt action */".to_string();
        };
        out.push(' ');
        out.push_str(&rendered);
    }
    out
}

/// `def_arg` / `operator_def_arg` 单值渲染。
fn def_arg_sql(arg: &Node) -> Option<String> {
    match arg {
        Node::TypeName(tn) => Some(type_sql(tn)),
        Node::String(s) => Some(quoted_string(s)),
        Node::List(ops) => qual_all_op_arg_sql(ops),
        Node::AConst(c) => Some(aconst_sql(c)),
        _ => None,
    }
}

/// `def_list` 渲染（`ColLabel [= def_arg], ...`）。
fn def_elem_list_sql(items: &[Node]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let Node::DefElem(d) = item else {
            return None;
        };
        let key = ident(&d.defname, IdentCtx::Label);
        if d.arg.is_empty() {
            parts.push(key);
        } else {
            parts.push(format!("{key} = {}", def_arg_sql(&d.arg)?));
        }
    }
    Some(parts.join(", "))
}

/// `old_aggr_list` 渲染（`IDENT = def_arg, ...`）。
fn old_aggr_list_sql(items: &[Node]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let Node::DefElem(d) = item else {
            return None;
        };
        let key = strict_ident(&d.defname);
        parts.push(format!("{key} = {}", def_arg_sql(&d.arg)?));
    }
    Some(parts.join(", "))
}

/// `DefineStmt`（`CREATE [OR REPLACE] AGGREGATE` 新旧语法 + `CREATE OPERATOR`）。
fn define_stmt_sql(n: &DefineStmt) -> String {
    match n.kind {
        ObjectType::Aggregate => {
            let Some(name) = func_sig_name_sql(&n.defnames, false) else {
                return "/* unsupported: DefineStmt aggregate name */".to_string();
            };
            let mut out = String::from("CREATE ");
            if n.replace {
                out.push_str("OR REPLACE ");
            }
            out.push_str("AGGREGATE ");
            out.push_str(&name);
            if n.oldstyle {
                let Some(defs) = old_aggr_list_sql(&n.definition) else {
                    return "/* unsupported: DefineStmt old aggregate definition */".to_string();
                };
                out.push_str(" (");
                out.push_str(&defs);
                out.push(')');
                return out;
            }
            // 新式语法：args = [Node::List(params), AConst(ndirectargs)]。
            let [Node::List(params), Node::AConst(ndirect_c)] = n.args.as_slice() else {
                return "/* unsupported: DefineStmt aggregate args */".to_string();
            };
            let ndirect = ndirect_c.ival;
            let mut param_strs = Vec::with_capacity(params.len());
            for p in params {
                let Node::FunctionParameter(fp) = p else {
                    return "/* unsupported: DefineStmt aggregate param */".to_string();
                };
                param_strs.push(func_param_sql(fp));
            }
            out.push('(');
            if ndirect == -1 {
                if param_strs.is_empty() {
                    out.push('*');
                } else {
                    out.push_str(&param_strs.join(", "));
                }
            } else if ndirect == 0 {
                if param_strs.is_empty() {
                    return "/* unsupported: DefineStmt empty ordered aggregate */".to_string();
                }
                out.push_str("ORDER BY ");
                out.push_str(&param_strs.join(", "));
            } else if ndirect > 0 {
                let split = ndirect as usize;
                if split < param_strs.len() {
                    out.push_str(&param_strs[..split].join(", "));
                    out.push_str(" ORDER BY ");
                    out.push_str(&param_strs[split..].join(", "));
                } else if split == param_strs.len() {
                    // 上游 makeOrderedSetArgs 折叠了重复的末位 VARIADIC 参数。
                    let Some(Node::FunctionParameter(last)) = params.last() else {
                        return "/* unsupported: DefineStmt variadic aggregate */".to_string();
                    };
                    out.push_str(&param_strs.join(", "));
                    out.push_str(" ORDER BY VARIADIC ");
                    out.push_str(&type_sql(&last.arg_type));
                } else {
                    return "/* unsupported: DefineStmt aggregate ndirect */".to_string();
                }
            } else {
                return "/* unsupported: DefineStmt aggregate ndirect */".to_string();
            }
            out.push_str(") (");
            let Some(defs) = def_elem_list_sql(&n.definition) else {
                return "/* unsupported: DefineStmt aggregate definition */".to_string();
            };
            out.push_str(&defs);
            out.push(')');
            out
        }
        ObjectType::Operator => {
            if n.replace || n.oldstyle || !n.args.is_empty() {
                return "/* unsupported: DefineStmt operator flags */".to_string();
            }
            let Some(op) = any_operator_sql(&n.defnames) else {
                return "/* unsupported: DefineStmt operator name */".to_string();
            };
            let Some(defs) = def_elem_list_sql(&n.definition) else {
                return "/* unsupported: DefineStmt operator definition */".to_string();
            };
            format!("CREATE OPERATOR {op} ({defs})")
        }
        // 第二十五片：CREATE TYPE（壳 / 属性形态）与 TEXT SEARCH / COLLATION
        // 都产出 DefineStmt（上游 PG16 同构），canonical 统一 `(def_list)`
        // 括号形态；`CREATE COLLATION … FROM …` 的 `definition` 是单个
        // `from` DefElem，canonical 还原 FROM 书写形态（两种书写同 AST）。
        ObjectType::Type => {
            if n.replace || n.oldstyle || !n.args.is_empty() {
                return "/* unsupported: DefineStmt type flags */".to_string();
            }
            let Some(name) = name_list_sql(&n.defnames) else {
                return "/* unsupported: DefineStmt type name */".to_string();
            };
            if n.definition.is_empty() {
                format!("CREATE TYPE {name}")
            } else {
                let Some(defs) = def_elem_list_sql(&n.definition) else {
                    return "/* unsupported: DefineStmt type definition */".to_string();
                };
                format!("CREATE TYPE {name} ({defs})")
            }
        }
        ObjectType::Collation => {
            if n.replace || n.oldstyle || !n.args.is_empty() {
                return "/* unsupported: DefineStmt collation flags */".to_string();
            }
            let Some(name) = name_list_sql(&n.defnames) else {
                return "/* unsupported: DefineStmt collation name */".to_string();
            };
            let mut out = String::from("CREATE COLLATION ");
            if n.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            // FROM 书写形态：definition = [DefElem("from", List(names))]。
            if let [Node::DefElem(d)] = n.definition.as_slice() {
                if d.defname == "from" {
                    let Node::List(from) = d.arg.as_ref() else {
                        return "/* unsupported: DefineStmt collation from */".to_string();
                    };
                    let Some(from_name) = name_list_sql(from) else {
                        return "/* unsupported: DefineStmt collation from name */".to_string();
                    };
                    out.push_str(&name);
                    out.push_str(" FROM ");
                    out.push_str(&from_name);
                    return out;
                }
            }
            let Some(defs) = def_elem_list_sql(&n.definition) else {
                return "/* unsupported: DefineStmt collation definition */".to_string();
            };
            out.push_str(&name);
            out.push_str(" (");
            out.push_str(&defs);
            out.push(')');
            out
        }
        ObjectType::TsParser | ObjectType::TsDictionary | ObjectType::TsTemplate
        | ObjectType::TsConfiguration => {
            if n.replace || n.oldstyle || !n.args.is_empty() {
                return "/* unsupported: DefineStmt TS flags */".to_string();
            }
            let keyword = match n.kind {
                ObjectType::TsParser => "PARSER",
                ObjectType::TsDictionary => "DICTIONARY",
                ObjectType::TsTemplate => "TEMPLATE",
                ObjectType::TsConfiguration => "CONFIGURATION",
                _ => return "/* unsupported: DefineStmt TS kind */".to_string(),
            };
            let Some(name) = name_list_sql(&n.defnames) else {
                return "/* unsupported: DefineStmt TS name */".to_string();
            };
            let Some(defs) = def_elem_list_sql(&n.definition) else {
                return "/* unsupported: DefineStmt TS definition */".to_string();
            };
            format!("CREATE TEXT SEARCH {keyword} {name} ({defs})")
        }
        _ => "/* unsupported: DefineStmt kind */".to_string(),
    }
}

/// `any_name` / `name_list`：`Node::String` 分量按 `.` 连接。
fn name_list_sql(names: &[Node]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push('.');
        }
        out.push_str(&ident(s, IdentCtx::Column));
    }
    Some(out)
}

/// `ALTER OPERATOR op(left, right) SET (k = v|NONE, ...)`。
fn alter_operator_sql(n: &AlterOperatorStmt) -> String {
    let Some(sig) = oper_with_argtypes_sql(&n.opername) else {
        return "/* unsupported: AlterOperatorStmt signature */".to_string();
    };
    if n.options.is_empty() {
        return "/* unsupported: AlterOperatorStmt empty options */".to_string();
    }
    let mut parts = Vec::with_capacity(n.options.len());
    for item in &n.options {
        let Node::DefElem(d) = item else {
            return "/* unsupported: AlterOperatorStmt option */".to_string();
        };
        let key = ident(&d.defname, IdentCtx::Label);
        if d.arg.is_empty() {
            parts.push(format!("{key} = NONE"));
        } else {
            let Some(val) = def_arg_sql(&d.arg) else {
                return "/* unsupported: AlterOperatorStmt option arg */".to_string();
            };
            parts.push(format!("{key} = {val}"));
        }
    }
    format!("ALTER OPERATOR {sig} SET ({})", parts.join(", "))
}

/// `CREATE CAST (src AS tgt) {WITH FUNCTION f|WITHOUT FUNCTION|WITH INOUT}
/// [AS IMPLICIT|AS ASSIGNMENT]`。
fn create_cast_sql(n: &CreateCastStmt) -> String {
    if n.inout && n.func.is_some() {
        return "/* unsupported: CreateCastStmt func+inout */".to_string();
    }
    let mut out = format!(
        "CREATE CAST ({} AS {}) ",
        type_sql(&n.sourcetype),
        type_sql(&n.targettype)
    );
    if let Some(func) = &n.func {
        let Some(sig) = func_with_argtypes_sql(func) else {
            return "/* unsupported: CreateCastStmt func */".to_string();
        };
        out.push_str("WITH FUNCTION ");
        out.push_str(&sig);
    } else if n.inout {
        out.push_str("WITH INOUT");
    } else {
        out.push_str("WITHOUT FUNCTION");
    }
    match n.context {
        CoercionContext::Implicit => out.push_str(" AS IMPLICIT"),
        CoercionContext::Assignment => out.push_str(" AS ASSIGNMENT"),
        CoercionContext::Explicit => {}
        CoercionContext::Plpgsql => {
            return "/* unsupported: CreateCastStmt plpgsql context */".to_string();
        }
    }
    out
}

/// `CREATE [OR REPLACE] TRANSFORM FOR type LANGUAGE lang (FROM SQL ... [, TO SQL ...])`。
fn create_transform_sql(n: &CreateTransformStmt) -> String {
    if n.fromsql.is_none() && n.tosql.is_none() {
        return "/* unsupported: CreateTransformStmt empty elements */".to_string();
    }
    let mut elems = Vec::new();
    if let Some(f) = &n.fromsql {
        let Some(sig) = func_with_argtypes_sql(f) else {
            return "/* unsupported: CreateTransformStmt fromsql */".to_string();
        };
        elems.push(format!("FROM SQL WITH FUNCTION {sig}"));
    }
    if let Some(t) = &n.tosql {
        let Some(sig) = func_with_argtypes_sql(t) else {
            return "/* unsupported: CreateTransformStmt tosql */".to_string();
        };
        elems.push(format!("TO SQL WITH FUNCTION {sig}"));
    }
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    out.push_str("TRANSFORM FOR ");
    out.push_str(&type_sql(&n.type_name));
    out.push_str(" LANGUAGE ");
    out.push_str(&ident(&n.lang, IdentCtx::Column));
    out.push_str(" (");
    out.push_str(&elems.join(", "));
    out.push(')');
    out
}

// ------------------------------------------------- 第二十五片：类型 / 枚举 /
// OpClass / TEXT SEARCH / COLLATION / ACCESS METHOD

/// `CREATE TYPE name AS (coldef, …)`（`TableFuncElement` 形态的
/// `ColumnDef`：只有 colname/typeName 有值）。
fn composite_type_sql(n: &CompositeTypeStmt) -> String {
    let mut out = String::from("CREATE TYPE ");
    out.push_str(&rangevar_name_sql(&n.typevar));
    out.push_str(" AS (");
    let mut parts = Vec::with_capacity(n.coldeflist.len());
    for col in &n.coldeflist {
        let Node::ColumnDef(c) = col else {
            return "/* unsupported: CompositeTypeStmt column */".to_string();
        };
        parts.push(column_def_sql(c));
    }
    out.push_str(&parts.join(", "));
    out.push(')');
    out
}

/// `RangeVar` 的纯限定名（catalog.schema.rel，不渲染 ONLY/persistence）。
fn rangevar_name_sql(rv: &RangeVar) -> String {
    let mut out = String::new();
    if let Some(c) = &rv.catalogname {
        out.push_str(&ident(c, IdentCtx::Column));
        out.push('.');
    }
    if let Some(s) = &rv.schemaname {
        out.push_str(&ident(s, IdentCtx::Column));
        out.push('.');
    }
    out.push_str(&ident(&rv.relname, IdentCtx::Column));
    out
}

/// `CREATE TYPE name AS ENUM ('a', 'b')`。
fn create_enum_sql(n: &CreateEnumStmt) -> String {
    let Some(name) = name_list_sql(&n.type_name) else {
        return "/* unsupported: CreateEnumStmt name */".to_string();
    };
    let mut labels = Vec::with_capacity(n.vals.len());
    for v in &n.vals {
        let Node::String(s) = v else {
            return "/* unsupported: CreateEnumStmt label */".to_string();
        };
        labels.push(format!("'{}'", s.replace('\'', "''")));
    }
    format!("CREATE TYPE {name} AS ENUM ({})", labels.join(", "))
}

/// `CREATE TYPE name AS RANGE (param = …, …)`。
fn create_range_sql(n: &CreateRangeStmt) -> String {
    let Some(name) = name_list_sql(&n.type_name) else {
        return "/* unsupported: CreateRangeStmt name */".to_string();
    };
    let Some(defs) = def_elem_list_sql(&n.params) else {
        return "/* unsupported: CreateRangeStmt params */".to_string();
    };
    format!("CREATE TYPE {name} AS RANGE ({defs})")
}

/// `ALTER TYPE name ADD VALUE 'x' [BEFORE|AFTER 'y']` /
/// `ALTER TYPE name RENAME VALUE 'old' TO 'new'`。
fn alter_enum_sql(n: &AlterEnumStmt) -> String {
    let Some(name) = name_list_sql(&n.type_name) else {
        return "/* unsupported: AlterEnumStmt name */".to_string();
    };
    let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    if let Some(old) = &n.old_val {
        // RENAME VALUE：newValIsAfter 恒 false（上游同）。
        if n.new_val_is_after || n.new_val_neighbor.is_some() || n.skip_if_new_val_exists {
            return "/* unsupported: AlterEnumStmt rename flags */".to_string();
        }
        return format!("ALTER TYPE {name} RENAME VALUE {} TO {}", quote(old), quote(&n.new_val));
    }
    let mut out = format!("ALTER TYPE {name} ADD VALUE ");
    if n.skip_if_new_val_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&quote(&n.new_val));
    match &n.new_val_neighbor {
        Some(nb) => {
            out.push_str(if n.new_val_is_after { " AFTER " } else { " BEFORE " });
            out.push_str(&quote(nb));
        }
        None => {
            if !n.new_val_is_after {
                return "/* unsupported: AlterEnumStmt position */".to_string();
            }
        }
    }
    out
}

/// `CREATE ACCESS METHOD name TYPE {INDEX|TABLE} HANDLER handler_name`。
fn create_am_sql(n: &CreateAmStmt) -> String {
    let Some(handler) = name_list_sql(&n.handler_name) else {
        return "/* unsupported: CreateAmStmt handler */".to_string();
    };
    let amtype = match n.amtype {
        AmType::Index => "INDEX",
        AmType::Table => "TABLE",
    };
    format!(
        "CREATE ACCESS METHOD {} TYPE {amtype} HANDLER {handler}",
        ident(&n.amname, IdentCtx::Column)
    )
}

/// opclass/family 成员项：`OPERATOR n …` / `FUNCTION n …` / `STORAGE type`。
///
/// `name = None` 的形态只出现在 `opclass_drop`（DROP 列表只带号与类型表）。
fn opclass_item_sql(item: &Node) -> Option<String> {
    let Node::CreateOpClassItem(it) = item else {
        return None;
    };
    // `(type, …)` 类列表渲染（class_args / drop 形态）。
    let class_args_sql = |args: &[Node]| -> Option<String> {
        let mut out = Vec::with_capacity(args.len());
        for t in args {
            let Node::TypeName(tn) = t else {
                return None;
            };
            out.push(type_sql(tn));
        }
        Some(out.join(", "))
    };
    match it.itemtype {
        OpClassItemKind::Operator => {
            let mut out = match &it.name {
                Some(owa) => {
                    if owa.objargs.is_empty() {
                        // 裸形态（无参数括号）：`OPERATOR n <(schema.)op>`。
                        format!("OPERATOR {} {}", it.number, any_operator_sql(&owa.objname)?)
                    } else {
                        format!("OPERATOR {} {}", it.number, oper_with_argtypes_sql(owa)?)
                    }
                }
                None => format!(
                    "OPERATOR {} ({})",
                    it.number,
                    class_args_sql(&it.class_args)?
                ),
            };
            if let Some(fam) = name_list_sql(&it.order_family) {
                // `FOR ORDER BY any_name`；`FOR SEARCH` 与缺省同为空列表，
                // canonical 统一省略（上游两形态 AST 不可区分）。
                out.push_str(&format!(" FOR ORDER BY {fam}"));
            }
            Some(out)
        }
        OpClassItemKind::Function => match &it.name {
            Some(owa) => {
                let sig = func_with_argtypes_sql(owa)?;
                let mut out = format!("FUNCTION {} ", it.number);
                if !it.class_args.is_empty() {
                    out.push_str(&format!("({}) ", class_args_sql(&it.class_args)?));
                }
                out.push_str(&sig);
                Some(out)
            }
            None => Some(format!(
                "FUNCTION {} ({})",
                it.number,
                class_args_sql(&it.class_args)?
            )),
        },
        OpClassItemKind::StorageType => {
            let t = it.storedtype.as_ref()?;
            Some(format!("STORAGE {}", type_sql(t)))
        }
    }
}

/// `CREATE OPERATOR CLASS name [DEFAULT] FOR TYPE t USING am [FAMILY fam]
/// AS item, …`。
fn create_opclass_sql(n: &CreateOpClassStmt) -> String {
    let Some(name) = name_list_sql(&n.opclass_name) else {
        return "/* unsupported: CreateOpClassStmt name */".to_string();
    };
    let mut out = format!("CREATE OPERATOR CLASS {name} ");
    if n.is_default {
        out.push_str("DEFAULT ");
    }
    out.push_str("FOR TYPE ");
    out.push_str(&type_sql(&n.datatype));
    out.push_str(" USING ");
    out.push_str(&ident(&n.amname, IdentCtx::Column));
    if !n.opfamily_name.is_empty() {
        let Some(fam) = name_list_sql(&n.opfamily_name) else {
            return "/* unsupported: CreateOpClassStmt family */".to_string();
        };
        out.push_str(&format!(" FAMILY {fam}"));
    }
    out.push_str(" AS ");
    let mut items = Vec::with_capacity(n.items.len());
    for item in &n.items {
        match opclass_item_sql(item) {
            Some(s) => items.push(s),
            None => return "/* unsupported: CreateOpClassStmt item */".to_string(),
        }
    }
    out.push_str(&items.join(", "));
    out
}

/// `CREATE OPERATOR FAMILY name USING am`。
fn create_opfamily_sql(n: &CreateOpFamilyStmt) -> String {
    let Some(name) = name_list_sql(&n.opfamily_name) else {
        return "/* unsupported: CreateOpFamilyStmt name */".to_string();
    };
    format!(
        "CREATE OPERATOR FAMILY {name} USING {}",
        ident(&n.amname, IdentCtx::Column)
    )
}

/// `ALTER OPERATOR FAMILY name USING am ADD items|DROP items`。
fn alter_opfamily_sql(n: &AlterOpFamilyStmt) -> String {
    let Some(name) = name_list_sql(&n.opfamily_name) else {
        return "/* unsupported: AlterOpFamilyStmt name */".to_string();
    };
    let mut out = format!(
        "ALTER OPERATOR FAMILY {name} USING {} ",
        ident(&n.amname, IdentCtx::Column)
    );
    out.push_str(if n.is_drop { "DROP " } else { "ADD " });
    let mut items = Vec::with_capacity(n.items.len());
    for item in &n.items {
        match opclass_item_sql(item) {
            Some(s) => items.push(s),
            None => return "/* unsupported: AlterOpFamilyStmt item */".to_string(),
        }
    }
    if items.is_empty() {
        return "/* unsupported: AlterOpFamilyStmt empty items */".to_string();
    }
    out.push_str(&items.join(", "));
    out
}

/// `ALTER TEXT SEARCH DICTIONARY name (param = …, …)`。
fn alter_ts_dictionary_sql(n: &AlterTSDictionaryStmt) -> String {
    let Some(name) = name_list_sql(&n.dictname) else {
        return "/* unsupported: AlterTSDictionaryStmt name */".to_string();
    };
    let Some(defs) = def_elem_list_sql(&n.options) else {
        return "/* unsupported: AlterTSDictionaryStmt options */".to_string();
    };
    format!("ALTER TEXT SEARCH DICTIONARY {name} ({defs})")
}

/// `ALTER TEXT SEARCH CONFIGURATION name {ADD|ALTER|DROP} MAPPING …` 六形态。
fn alter_ts_configuration_sql(n: &AlterTSConfigurationStmt) -> String {
    let Some(name) = name_list_sql(&n.cfgname) else {
        return "/* unsupported: AlterTSConfigurationStmt name */".to_string();
    };
    let mut out = format!("ALTER TEXT SEARCH CONFIGURATION {name} ");
    match n.kind {
        AlterTsConfigKind::AddMapping => {
            if n.override_ || n.replace || n.missing_ok {
                return "/* unsupported: AlterTSConfiguration flags */".to_string();
            }
            out.push_str("ADD MAPPING");
        }
        AlterTsConfigKind::AlterMappingForToken => {
            if !n.override_ || n.replace || n.missing_ok {
                return "/* unsupported: AlterTSConfiguration flags */".to_string();
            }
            out.push_str("ALTER MAPPING");
        }
        AlterTsConfigKind::ReplaceDict => {
            if n.override_ || !n.replace || n.missing_ok {
                return "/* unsupported: AlterTSConfiguration flags */".to_string();
            }
            out.push_str("ALTER MAPPING");
        }
        AlterTsConfigKind::ReplaceDictForToken => {
            if n.override_ || !n.replace || n.missing_ok {
                return "/* unsupported: AlterTSConfiguration flags */".to_string();
            }
            out.push_str("ALTER MAPPING");
        }
        AlterTsConfigKind::DropMapping => {
            if n.override_ || n.replace {
                return "/* unsupported: AlterTSConfiguration flags */".to_string();
            }
            out.push_str("DROP MAPPING");
            if n.missing_ok {
                out.push_str(" IF EXISTS");
            }
        }
    }
    // tokentype（FOR token, …）：除 REPLACE dict（无 FOR）外的形态都有；
    // name_list 是逗号列表（不是点分名）。
    if n.kind != AlterTsConfigKind::ReplaceDict {
        let Some(tokens) = comma_name_list_sql(&n.tokentype) else {
            return "/* unsupported: AlterTSConfiguration tokentype */".to_string();
        };
        out.push_str(" FOR ");
        out.push_str(&tokens);
    }
    if n.replace {
        // REPLACE 形态：dicts = list_make2(old, new)（两个 any_name 列表）。
        let [Node::List(old), Node::List(new)] = n.dicts.as_slice() else {
            return "/* unsupported: AlterTSConfiguration replace dicts */".to_string();
        };
        let Some(old_name) = name_list_sql(old) else {
            return "/* unsupported: AlterTSConfiguration old dict */".to_string();
        };
        let Some(new_name) = name_list_sql(new) else {
            return "/* unsupported: AlterTSConfiguration new dict */".to_string();
        };
        out.push_str(&format!(" REPLACE {old_name} WITH {new_name}"));
        return out;
    }
    if n.kind == AlterTsConfigKind::DropMapping {
        // DROP MAPPING 无 WITH 子句。
        return out;
    }
    if n.dicts.is_empty() {
        return "/* unsupported: AlterTSConfiguration empty dicts */".to_string();
    }
    // WITH dicts：any_name_list 元素为 `Node::List`（any_name）。
    let Some(dicts) = any_name_list_sql(&n.dicts) else {
        return "/* unsupported: AlterTSConfiguration dicts */".to_string();
    };
    out.push_str(" WITH ");
    out.push_str(&dicts);
    out
}

/// `name_list`：`Node::String` 分量按 ", " 连接（token 类型表 / 字典列表）。
fn comma_name_list_sql(names: &[Node]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(names.len());
    for n in names {
        let Node::String(s) = n else {
            return None;
        };
        parts.push(ident(s, IdentCtx::Column));
    }
    Some(parts.join(", "))
}

/// `any_name_list`：元素为 `Node::List`（any_name 的 String 列表），按 ", " 连接。
fn any_name_list_sql(names: &[Node]) -> Option<String> {
    let mut parts = Vec::with_capacity(names.len());
    for n in names {
        let Node::List(inner) = n else {
            let one = name_list_sql(std::slice::from_ref(n))?;
            parts.push(one);
            continue;
        };
        parts.push(name_list_sql(inner)?);
    }
    Some(parts.join(", "))
}

/// `ALTER COLLATION name REFRESH VERSION`。
fn alter_collation_sql(n: &AlterCollationStmt) -> String {
    let Some(name) = name_list_sql(&n.collname) else {
        return "/* unsupported: AlterCollationStmt name */".to_string();
    };
    format!("ALTER COLLATION {name} REFRESH VERSION")
}

// ------------------------------------------------ 第二十六片：触发器/规则/事件触发器

/// 触发事件位 → 关键字（canonical 按语法产生式顺序 INSERT/DELETE/UPDATE/
/// TRUNCATE 渲染；多事件间的顺序信息上游 AST 即不保留——`TriggerEvents`
/// 的 `events1 | events2` 位或——按固定顺序还原可保证重解析同构）。
fn trigger_event_keyword(bit: i32) -> Option<&'static str> {
    match bit {
        TRIGGER_TYPE_INSERT => Some("INSERT"),
        TRIGGER_TYPE_DELETE => Some("DELETE"),
        TRIGGER_TYPE_UPDATE => Some("UPDATE"),
        TRIGGER_TYPE_TRUNCATE => Some("TRUNCATE"),
        _ => None,
    }
}

/// `CREATE [OR REPLACE] [CONSTRAINT] TRIGGER …`（canonical 按语法顺序还原；
/// `TRUNCATE` 等多事件顺序、`FOR EACH STATEMENT` / `NOT DEFERRABLE` /
/// `INITIALLY IMMEDIATE` / `NEW TABLE` 的 `AS` 省略形态与缺省同 AST →
/// canonical 取短形；`DEFERRABLE` 与 `DEFERRABLE INITIALLY IMMEDIATE`
/// 同 AST → 统一 `DEFERRABLE`）。
fn create_trigger_sql(n: &CreateTrigStmt) -> String {
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    if n.isconstraint {
        out.push_str("CONSTRAINT ");
    }
    out.push_str("TRIGGER ");
    out.push_str(&ident(&n.trigname, IdentCtx::Column));
    // timing。
    match n.timing {
        TRIGGER_TYPE_BEFORE => out.push_str(" BEFORE"),
        TRIGGER_TYPE_AFTER => out.push_str(" AFTER"),
        TRIGGER_TYPE_INSTEAD => out.push_str(" INSTEAD OF"),
        _ => return "/* unsupported: CreateTrigStmt timing */".to_string(),
    }
    // events（位集按固定顺序还原；`UPDATE OF cols` 的列清单只跟在 UPDATE 后）。
    let mut first = true;
    for bit in [
        TRIGGER_TYPE_INSERT,
        TRIGGER_TYPE_DELETE,
        TRIGGER_TYPE_UPDATE,
        TRIGGER_TYPE_TRUNCATE,
    ] {
        if n.events & bit != 0 {
            let Some(kw) = trigger_event_keyword(bit) else {
                return "/* unsupported: CreateTrigStmt event */".to_string();
            };
            if !first {
                out.push_str(" OR ");
            } else {
                out.push(' ');
                first = false;
            }
            out.push_str(kw);
            if bit == TRIGGER_TYPE_UPDATE && !n.columns.is_empty() {
                out.push_str(" OF ");
                out.push_str(&column_list_sql(&n.columns));
            }
        }
    }
    if first {
        return "/* unsupported: CreateTrigStmt without events */".to_string();
    }
    out.push_str(" ON ");
    out.push_str(&rel_name_sql(&n.relation));
    if n.isconstraint && !n.constrrel.is_empty() {
        let Node::RangeVar(constrrel) = n.constrrel.as_ref() else {
            return "/* unsupported: CreateTrigStmt constrrel */".to_string();
        };
        out.push_str(" FROM ");
        out.push_str(&rel_name_sql(constrrel));
    }
    // 约束触发器属性（processCASbits 只落 true 位；NOT DEFERRABLE /
    // INITIALLY IMMEDIATE 与缺省同 AST → canonical 省略）。
    if n.isconstraint {
        if n.deferrable {
            out.push_str(" DEFERRABLE");
            if n.initdeferred {
                out.push_str(" INITIALLY DEFERRED");
            }
        } else if n.initdeferred {
            out.push_str(" INITIALLY DEFERRED");
        }
    }
    // REFERENCING（上游 ROW/TABLE 关键字都必须显式拼写）。
    if !n.transition_rels.is_empty() {
        out.push_str(" REFERENCING");
        for t in &n.transition_rels {
            let Node::TriggerTransition(t) = t else {
                return "/* unsupported: CreateTrigStmt transition */".to_string();
            };
            out.push_str(if t.is_new { " NEW" } else { " OLD" });
            out.push_str(if t.is_table { " TABLE" } else { " ROW" });
            out.push_str(" AS ");
            out.push_str(&ident(&t.name, IdentCtx::Column));
        }
    }
    // FOR [EACH] ROW（STATEMENT 与缺省同 AST → canonical 省略）。
    if n.row {
        out.push_str(" FOR EACH ROW");
    }
    if !n.when_clause.is_empty() {
        out.push_str(" WHEN (");
        out.push_str(&expr_sql(&n.when_clause));
        out.push(')');
    }
    out.push_str(" EXECUTE FUNCTION ");
    let Some(func) = name_list_sql(&n.funcname) else {
        return "/* unsupported: CreateTrigStmt function */".to_string();
    };
    out.push_str(&func);
    out.push('(');
    for (i, arg) in n.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::String(arg) = arg else {
            return "/* unsupported: CreateTrigStmt argument */".to_string();
        };
        // TriggerFuncArg 的 Iconst（十进制串）/FCONST/Sconst/ColLabel 同为
        // `Node::String`：数字串取裸数字、其余按标识符/引号还原（含非标识符
        // 字符的串走双引号形式，重解析仍得同 AST）。
        if !arg.is_empty() && arg.bytes().all(|b| b.is_ascii_digit()) {
            out.push_str(arg);
        } else {
            out.push_str(&ident(arg, IdentCtx::Label));
        }
    }
    out.push(')');
    out
}

/// `CREATE [OR REPLACE] RULE name AS ON event TO tbl [WHERE expr]
/// DO [INSTEAD|ALSO] {NOTHING|stmt|(stmt; …)}`。
fn rule_sql(n: &RuleStmt) -> String {
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    out.push_str("RULE ");
    out.push_str(&ident(&n.rulename, IdentCtx::Column));
    out.push_str(" AS ON ");
    out.push_str(match n.event {
        CmdType::Select => "SELECT",
        CmdType::Update => "UPDATE",
        CmdType::Delete => "DELETE",
        CmdType::Insert => "INSERT",
        _ => return "/* unsupported: RuleStmt event */".to_string(),
    });
    out.push_str(" TO ");
    out.push_str(&rel_name_sql(&n.relation));
    if !n.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&n.where_clause));
    }
    out.push_str(" DO");
    if n.instead {
        out.push_str(" INSTEAD");
    }
    if n.actions.is_empty() {
        out.push_str(" NOTHING");
        return out;
    }
    if n.actions.len() == 1 && !n.actions[0].is_empty() {
        out.push(' ');
        out.push_str(&stmt_sql(&n.actions[0]));
        return out;
    }
    // 多语句（或含空语句）形态：canonical 统一括号包裹（空语句按上游丢弃，
    // 括号形态 `(stmt; ; stmt)` 与 `(stmt; stmt)` 同 AST）。
    out.push_str(" (");
    let mut first = true;
    for action in &n.actions {
        if action.is_empty() {
            continue;
        }
        if !first {
            out.push_str("; ");
        }
        first = false;
        out.push_str(&stmt_sql(action));
    }
    out.push(')');
    out
}

/// `CREATE EVENT TRIGGER name ON event [WHEN tag IN (…) [AND …]]
/// EXECUTE FUNCTION func()`。
fn create_event_trigger_sql(n: &CreateEventTrigStmt) -> String {
    let mut out = String::from("CREATE EVENT TRIGGER ");
    out.push_str(&ident(&n.trigname, IdentCtx::Column));
    out.push_str(" ON ");
    out.push_str(&ident(&n.eventname, IdentCtx::Column));
    if !n.whenclause.is_empty() {
        out.push_str(" WHEN ");
        let mut first = true;
        for item in &n.whenclause {
            let Node::DefElem(def) = item else {
                return "/* unsupported: CreateEventTrigStmt WHEN */".to_string();
            };
            if !first {
                out.push_str(" AND ");
            }
            first = false;
            out.push_str(&ident(&def.defname, IdentCtx::Column));
            out.push_str(" IN (");
            let Node::List(values) = def.arg.as_ref() else {
                return "/* unsupported: CreateEventTrigStmt WHEN values */".to_string();
            };
            for (i, v) in values.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let Node::String(v) = v else {
                    return "/* unsupported: CreateEventTrigStmt WHEN value */".to_string();
                };
                out.push_str(&quoted_string(v));
            }
            out.push(')');
        }
    }
    out.push_str(" EXECUTE FUNCTION ");
    let Some(func) = name_list_sql(&n.funcname) else {
        return "/* unsupported: CreateEventTrigStmt function */".to_string();
    };
    out.push_str(&func);
    out.push_str("()");
    out
}

/// `ALTER EVENT TRIGGER name {ENABLE [ALWAYS|REPLICA]|DISABLE}`。
fn alter_event_trigger_sql(n: &AlterEventTrigStmt) -> String {
    let mode = match n.tgenabled {
        TRIGGER_FIRES_ON_ORIGIN => "ENABLE",
        TRIGGER_FIRES_ON_REPLICA => "ENABLE REPLICA",
        TRIGGER_FIRES_ALWAYS => "ENABLE ALWAYS",
        TRIGGER_DISABLED => "DISABLE",
        _ => return "/* unsupported: AlterEventTrigStmt mode */".to_string(),
    };
    format!(
        "ALTER EVENT TRIGGER {} {mode}",
        ident(&n.trigname, IdentCtx::Column)
    )
}

/// `ALTER <thing> … [NO] DEPENDS ON EXTENSION ext`（第三十一片起覆盖
/// FUNCTION/PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX + 既有 TRIGGER 形态）。
fn alter_object_depends_sql(n: &AlterObjectDependsStmt) -> String {
    let mut out = match n.object_type {
        ObjectType::Trigger => {
            let Node::RangeVar(rel) = n.relation.as_ref() else {
                return "/* unsupported: AlterObjectDependsStmt relation */".to_string();
            };
            let Node::List(obj) = n.object.as_ref() else {
                return "/* unsupported: AlterObjectDependsStmt object */".to_string();
            };
            let [Node::String(trig)] = obj.as_slice() else {
                return "/* unsupported: AlterObjectDependsStmt object name */".to_string();
            };
            format!(
                "ALTER TRIGGER {} ON {}",
                ident(trig, IdentCtx::Column),
                rel_name_sql(rel)
            )
        }
        ObjectType::Function | ObjectType::Procedure | ObjectType::Routine => {
            let keyword = match n.object_type {
                ObjectType::Function => "FUNCTION",
                ObjectType::Procedure => "PROCEDURE",
                _ => "ROUTINE",
            };
            let Node::ObjectWithArgs(owa) = n.object.as_ref() else {
                return "/* unsupported: AlterObjectDependsStmt object */".to_string();
            };
            let Some(sig) = func_with_argtypes_sql(owa) else {
                return "/* unsupported: AlterObjectDependsStmt signature */".to_string();
            };
            format!("ALTER {keyword} {sig}")
        }
        ObjectType::MatView | ObjectType::Index => {
            let keyword = if n.object_type == ObjectType::MatView {
                "MATERIALIZED VIEW"
            } else {
                "INDEX"
            };
            let Node::RangeVar(rel) = n.relation.as_ref() else {
                return "/* unsupported: AlterObjectDependsStmt relation */".to_string();
            };
            format!("ALTER {keyword} {}", rel_name_sql(rel))
        }
        _ => return "/* unsupported: AlterObjectDependsStmt object type */".to_string(),
    };
    if n.remove {
        out.push_str(" NO");
    }
    out.push_str(" DEPENDS ON EXTENSION ");
    out.push_str(&ident(&n.extname, IdentCtx::Column));
    out
}

/// `UPDATE OF col[, …]` 的列名清单（全部为 `Node::String`）。
fn column_list_sql(cols: &[Node]) -> String {
    let mut out = String::new();
    for (i, c) in cols.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::String(c) = c else {
            out.push_str("/* unsupported: trigger column */");
            continue;
        };
        out.push_str(&ident(c, IdentCtx::Column));
    }
    out
}

/// `ResTarget` 目标列的 canonical 文本：`name` + `indirection` 链
/// （INSERT 列清单 / UPDATE SET 的 `ColId opt_indirection` 形态）。
fn target_column_sql(rt: &ResTarget) -> Option<String> {
    let name = rt.name.as_deref()?;
    let mut out = ident(name, IdentCtx::Column);
    for el in &rt.indirection {
        match el {
            Node::String(s) => {
                out.push('.');
                out.push_str(&ident(s.as_str(), IdentCtx::Column));
            }
            Node::AStar => out.push_str(".*"),
            Node::AIndices(ai) => {
                if ai.is_slice {
                    out.push('[');
                    if !ai.lidx.is_empty() {
                        out.push_str(&expr_sql(&ai.lidx));
                    }
                    out.push(':');
                    if !ai.uidx.is_empty() {
                        out.push_str(&expr_sql(&ai.uidx));
                    }
                    out.push(']');
                } else {
                    if ai.lidx.is_empty() && ai.uidx.is_empty() {
                        return None;
                    }
                    out.push('[');
                    out.push_str(&expr_sql(&ai.uidx));
                    out.push(']');
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// `[WITH …] INSERT INTO relation [(cols)] [OVERRIDING …] <VALUES|SELECT|DEFAULT VALUES>
/// [ON CONFLICT …] [RETURNING …]`。
///
/// `DEFAULT VALUES` 对应上游 `selectStmt = NULL`（`Node::Empty`）；
/// `ON CONFLICT` / `OVERRIDING` 自本片起建模。若手工构造出未知子句
/// （例如非空 cols + DEFAULT VALUES），整句标记 unsupported，绝不静默丢语义。
fn insert_sql(n: &InsertStmt) -> String {
    let default_values = n.select_stmt.is_empty();
    if !n.on_conflict_clause.is_empty()
        && !matches!(n.on_conflict_clause.as_ref(), Node::OnConflictClause(_))
    {
        return "/* unsupported: InsertStmt ON CONFLICT */".to_string();
    }
    if default_values && !n.cols.is_empty() {
        return "/* unsupported: DEFAULT VALUES with columns */".to_string();
    }
    let mut out = String::new();
    if !n.with_clause.is_empty() {
        out.push_str(&with_clause_sql(&n.with_clause));
        out.push(' ');
    }
    out.push_str("INSERT INTO ");
    out.push_str(&rangevar_sql(&n.relation));
    if !n.cols.is_empty() {
        out.push_str(" (");
        for (i, col) in n.cols.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match col {
                Node::ResTarget(rt) => {
                    let Some(text) = target_column_sql(rt) else {
                        return "/* unsupported: INSERT column list */".to_string();
                    };
                    out.push_str(&text);
                }
                _ => return "/* unsupported: INSERT column list */".to_string(),
            }
        }
        out.push(')');
    }
    match n.override_kind {
        OverridingKind::None => {}
        OverridingKind::User => out.push_str(" OVERRIDING USER VALUE"),
        OverridingKind::System => out.push_str(" OVERRIDING SYSTEM VALUE"),
    }
    out.push(' ');
    if default_values {
        out.push_str("DEFAULT VALUES");
    } else {
        match n.select_stmt.as_ref() {
            Node::SelectStmt(sel) => out.push_str(&select_sql(sel)),
            _ => return "/* unsupported: INSERT source */".to_string(),
        }
    }
    if !n.on_conflict_clause.is_empty() {
        match n.on_conflict_clause.as_ref() {
            Node::OnConflictClause(oc) => {
                out.push(' ');
                out.push_str(&on_conflict_sql(oc));
            }
            _ => return "/* unsupported: InsertStmt ON CONFLICT */".to_string(),
        }
    }
    if !n.returning_list.is_empty() {
        out.push_str(" RETURNING ");
        out.push_str(&target_list_sql(&n.returning_list));
    }
    out
}

/// `ON CONFLICT [target] DO NOTHING | DO UPDATE SET … [WHERE …]`。
fn on_conflict_sql(n: &OnConflictClause) -> String {
    let mut out = String::from("ON CONFLICT");
    if let Some(infer) = &n.infer {
        match infer_sql(infer) {
            Ok(s) => {
                out.push(' ');
                out.push_str(&s);
            }
            Err(m) => return m,
        }
    }
    match n.action {
        OnConflictAction::Nothing => {
            if !n.target_list.is_empty() || !n.where_clause.is_empty() {
                return "/* unsupported: DO NOTHING clauses */".to_string();
            }
            out.push_str(" DO NOTHING");
        }
        OnConflictAction::Update => {
            out.push_str(" DO UPDATE SET ");
            out.push_str(&update_assignments_sql(&n.target_list));
            if !n.where_clause.is_empty() {
                out.push_str(" WHERE ");
                out.push_str(&expr_sql(&n.where_clause));
            }
        }
    }
    out
}

/// `ON CONFLICT` 的冲突目标：`( index_params ) [WHERE …]` 或 `ON CONSTRAINT name`。
fn infer_sql(infer: &InferClause) -> Result<String, String> {
    if let Some(conname) = &infer.conname {
        if !infer.index_elems.is_empty() || !infer.where_clause.is_empty() {
            return Err("/* unsupported: InferClause */".to_string());
        }
        return Ok(format!(
            "ON CONSTRAINT {}",
            ident(conname, IdentCtx::Column)
        ));
    }
    if infer.index_elems.is_empty() {
        return Err("/* unsupported: InferClause without target */".to_string());
    }
    let mut out = String::from("(");
    for (i, elem) in infer.index_elems.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::IndexElem(e) = elem else {
            return Err("/* unsupported: InferClause elem */".to_string());
        };
        out.push_str(&index_elem_sql(e));
    }
    out.push(')');
    if !infer.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&infer.where_clause));
    }
    Ok(out)
}

/// `[WITH …] UPDATE relation SET <assignments> [FROM …] [WHERE …] [RETURNING …]`。
fn update_sql(n: &UpdateStmt) -> String {
    let mut out = String::new();
    if !n.with_clause.is_empty() {
        out.push_str(&with_clause_sql(&n.with_clause));
        out.push(' ');
    }
    out.push_str("UPDATE ");
    out.push_str(&rangevar_sql(&n.relation));
    out.push_str(" SET ");
    out.push_str(&update_assignments_sql(&n.target_list));
    if !n.from_clause.is_empty() {
        out.push_str(" FROM ");
        out.push_str(&from_list_sql(&n.from_clause));
    }
    if !n.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&n.where_clause));
    }
    if !n.returning_list.is_empty() {
        out.push_str(" RETURNING ");
        out.push_str(&target_list_sql(&n.returning_list));
    }
    out
}

/// UPDATE 的 `SET` 赋值列表（`UPDATE … SET` 与 `ON CONFLICT DO UPDATE SET` 共用）。
///
/// 单列赋值渲染 `col = expr`；行赋值把同一 `source`、`colno = 1..n` 的连续
/// `MultiAssignRef` 重新折叠为 `(a, b) = <source>`（对应上游 `set_clause`
/// 行形态）。形状不完整时输出 unsupported 标记，不猜语义。
fn update_assignments_sql(items: &[Node]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < items.len() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::ResTarget(rt) = &items[i] else {
            return "/* unsupported: UPDATE assignment */".to_string();
        };
        if rt.name.is_none() {
            return "/* unsupported: UPDATE assignment */".to_string();
        }
        if let Node::MultiAssignRef(r) = rt.val.as_ref() {
            if r.ncolumns <= 0 || r.colno != 1 {
                return "/* unsupported: UPDATE row assignment */".to_string();
            }
            let n = r.ncolumns as usize;
            if i + n > items.len() {
                return "/* unsupported: UPDATE row assignment */".to_string();
            }
            let mut names = Vec::with_capacity(n);
            for (j, item) in items[i..i + n].iter().enumerate() {
                let Node::ResTarget(t) = item else {
                    return "/* unsupported: UPDATE row assignment */".to_string();
                };
                let Node::MultiAssignRef(rj) = t.val.as_ref() else {
                    return "/* unsupported: UPDATE row assignment */".to_string();
                };
                if rj.ncolumns != r.ncolumns
                    || rj.colno != j as i32 + 1
                    || rj.source != r.source
                {
                    return "/* unsupported: UPDATE row assignment */".to_string();
                }
                let Some(name) = target_column_sql(t) else {
                    return "/* unsupported: UPDATE row assignment */".to_string();
                };
                names.push(name);
            }
            out.push('(');
            out.push_str(&names.join(", "));
            out.push_str(") = ");
            out.push_str(&expr_sql(&r.source));
            i += n;
        } else {
            if rt.val.is_empty() {
                return "/* unsupported: UPDATE assignment */".to_string();
            }
            let Some(name) = target_column_sql(rt) else {
                return "/* unsupported: UPDATE assignment */".to_string();
            };
            out.push_str(&name);
            out.push_str(" = ");
            out.push_str(&expr_sql(&rt.val));
            i += 1;
        }
    }
    out
}

/// `from_list` 渲染（SELECT/UPDATE FROM/DELETE USING 共用）。
fn from_list_sql(items: &[Node]) -> String {
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&from_item_sql(item));
    }
    out
}

/// `[WITH …] DELETE FROM relation [USING …] [WHERE …] [RETURNING …]`。
fn delete_sql(n: &DeleteStmt) -> String {
    let mut out = String::new();
    if !n.with_clause.is_empty() {
        out.push_str(&with_clause_sql(&n.with_clause));
        out.push(' ');
    }
    out.push_str("DELETE FROM ");
    out.push_str(&rangevar_sql(&n.relation));
    if !n.using_clause.is_empty() {
        out.push_str(" USING ");
        out.push_str(&from_list_sql(&n.using_clause));
    }
    if !n.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&n.where_clause));
    }
    if !n.returning_list.is_empty() {
        out.push_str(" RETURNING ");
        out.push_str(&target_list_sql(&n.returning_list));
    }
    out
}

/// `CREATE [TEMP|UNLOGGED] TABLE [IF NOT EXISTS] rel (col …, 表约束 …)`
/// `[INHERITS (…)] [PARTITION BY …] [USING am] [ON COMMIT …]
/// [TABLESPACE name]`；`PARTITION OF` 形态：
/// `CREATE TABLE child PARTITION OF parent [(col …)] <bound>`。
///
/// 第二十一片起全子句直译；第三十四片起表级 `WITH (reloptions)`（`OptWith`）
/// 渲染为 `WITH (k = v, …)`。`OF type` 由 `of_typename` 还原。
fn create_table_sql(n: &CreateStmt) -> String {
    if !n.constraints.is_empty() || n.relation.alias.is_some() {
        return "/* unsupported: CreateStmt clauses */".to_string();
    }
    let mut out = String::from("CREATE ");
    match n.relation.relpersistence {
        'p' => {}
        't' => out.push_str("TEMP "),
        'u' => out.push_str("UNLOGGED "),
        _ => return "/* unsupported: CREATE TABLE persistence */".to_string(),
    }
    out.push_str("TABLE ");
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&rel_name_sql(&n.relation));
    if let Some(of_type) = &n.of_typename {
        // `OF type` 形态（第二十三片）：`makeTypeNameFromNameList` 的产物
        // 是单个点分字符串（上游 `NameListToString`）。
        let Some(parts) = of_type.name_parts() else {
            return "/* unsupported: OF type name */".to_string();
        };
        out.push_str(" OF ");
        out.push_str(&parts.join("."));
    }
    if !n.partbound.is_empty() {
        // `PARTITION OF` 形态：inhRelations 恰为父表一项。
        let Node::PartitionBoundSpec(bound) = n.partbound.as_ref() else {
            return "/* unsupported: partbound kind */".to_string();
        };
        if n.inh_relations.len() != 1 {
            return "/* unsupported: PARTITION OF parent list */".to_string();
        }
        let Some(Node::RangeVar(parent)) = n.inh_relations.first() else {
            return "/* unsupported: PARTITION OF parent */".to_string();
        };
        if parent.alias.is_some() {
            return "/* unsupported: PARTITION OF parent alias */".to_string();
        }
        out.push_str(" PARTITION OF ");
        out.push_str(&rel_name_sql(parent));
        if !n.table_elts.is_empty() {
            out.push_str(" (");
            for (i, elt) in n.table_elts.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                match elt {
                    Node::ColumnDef(c) => out.push_str(&column_def_sql(c)),
                    Node::Constraint(c) => out.push_str(&table_constraint_sql(c)),
                    Node::TableLikeClause(c) => out.push_str(&table_like_clause_sql(c)),
                    other => {
                        return format!("/* unsupported: table element {} */", node_kind(other))
                    }
                }
            }
            out.push(')');
        }
        out.push(' ');
        out.push_str(&partition_bound_sql(bound));
    } else {
        // 普通形态（含 `INHERITS` / `PARTITION BY`）。
        if !n.table_elts.is_empty() {
            out.push_str(" (");
            for (i, elt) in n.table_elts.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                match elt {
                    Node::ColumnDef(c) => out.push_str(&column_def_sql(c)),
                    Node::Constraint(c) => out.push_str(&table_constraint_sql(c)),
                    Node::TableLikeClause(c) => out.push_str(&table_like_clause_sql(c)),
                    other => {
                        return format!("/* unsupported: table element {} */", node_kind(other))
                    }
                }
            }
            out.push(')');
        }
        if !n.inh_relations.is_empty() {
            out.push_str(" INHERITS (");
            for (i, rel) in n.inh_relations.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let Node::RangeVar(rv) = rel else {
                    return "/* unsupported: INHERITS parent */".to_string();
                };
                if rv.alias.is_some() {
                    return "/* unsupported: INHERITS parent alias */".to_string();
                }
                out.push_str(&rel_name_sql(rv));
            }
            out.push(')');
        }
        if !n.part_spec.is_empty() {
            let Node::PartitionSpec(spec) = n.part_spec.as_ref() else {
                return "/* unsupported: PARTITION BY kind */".to_string();
            };
            out.push(' ');
            out.push_str(&partition_spec_sql(spec));
        }
    }
    if let Some(am) = &n.access_method {
        out.push_str(" USING ");
        out.push_str(&ident(am, IdentCtx::Column));
    }
    if !n.options.is_empty() {
        out.push_str(" WITH (");
        out.push_str(&def_elem_assign_list_sql(&n.options));
        out.push(')');
    }
    match n.oncommit {
        OnCommitAction::Noop => {}
        OnCommitAction::Drop => out.push_str(" ON COMMIT DROP"),
        OnCommitAction::DeleteRows => out.push_str(" ON COMMIT DELETE ROWS"),
        OnCommitAction::PreserveRows => out.push_str(" ON COMMIT PRESERVE ROWS"),
    }
    if let Some(tsp) = &n.tablespacename {
        out.push_str(" TABLESPACE ");
        out.push_str(&ident(tsp, IdentCtx::Column));
    }
    out
}

/// `PARTITION BY {RANGE|LIST|HASH} (elem, …)`。
fn partition_spec_sql(spec: &PartitionSpec) -> String {
    let mut out = String::from("PARTITION BY ");
    out.push_str(match spec.strategy {
        PARTITION_STRATEGY_RANGE => "RANGE",
        PARTITION_STRATEGY_LIST => "LIST",
        PARTITION_STRATEGY_HASH => "HASH",
        _ => return "/* unsupported: partition strategy */".to_string(),
    });
    out.push_str(" (");
    for (i, elem) in spec.part_params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::PartitionElem(e) = elem else {
            return format!("/* unsupported: partition element {} */", node_kind(elem));
        };
        out.push_str(&partition_elem_sql(e));
    }
    out.push(')');
    out
}

/// `PARTITION BY` 的单个元素：`col|expr [COLLATE c] [opclass]`。
fn partition_elem_sql(e: &PartitionElem) -> String {
    if !e.opclassopts.is_empty() {
        return "/* unsupported: PartitionElem opclass options */".to_string();
    }
    let mut out = if !e.expr.is_empty() {
        format!("({})", expr_sql(&e.expr))
    } else if let Some(name) = &e.name {
        ident(name, IdentCtx::Column)
    } else {
        return "/* unsupported: PartitionElem without name/expr */".to_string();
    };
    if !e.collation.is_empty() {
        let Some(collation) = collation_name_sql(&e.collation) else {
            return "/* unsupported: PartitionElem COLLATE */".to_string();
        };
        out.push_str(" COLLATE ");
        out.push_str(&collation);
    }
    if !e.opclass.is_empty() {
        let Some(opclass) = collation_name_sql(&e.opclass) else {
            return "/* unsupported: PartitionElem opclass */".to_string();
        };
        out.push(' ');
        out.push_str(&opclass);
    }
    out
}

/// `FOR VALUES IN (…)` / `FOR VALUES FROM (…) TO (…)` /
/// `FOR VALUES WITH (modulus m, remainder r)` / `DEFAULT`。
fn partition_bound_sql(b: &PartitionBoundSpec) -> String {
    if b.is_default {
        return "DEFAULT".to_string();
    }
    let expr_list_sql = |items: &[Node]| -> Result<String, ()> {
        let mut out = String::from("(");
        for (i, e) in items.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            if e.is_empty() {
                return Err(());
            }
            out.push_str(&expr_sql(e));
        }
        out.push(')');
        Ok(out)
    };
    match b.strategy {
        PARTITION_STRATEGY_LIST => {
            let Ok(datums) = expr_list_sql(&b.listdatums) else {
                return "/* unsupported: LIST partition bound */".to_string();
            };
            format!("FOR VALUES IN {}", datums)
        }
        PARTITION_STRATEGY_RANGE => {
            let Ok(lower) = expr_list_sql(&b.lowerdatums) else {
                return "/* unsupported: RANGE partition lower bound */".to_string();
            };
            let Ok(upper) = expr_list_sql(&b.upperdatums) else {
                return "/* unsupported: RANGE partition upper bound */".to_string();
            };
            format!("FOR VALUES FROM {} TO {}", lower, upper)
        }
        PARTITION_STRATEGY_HASH => format!(
            "FOR VALUES WITH (modulus {}, remainder {})",
            b.modulus, b.remainder
        ),
        _ => "/* unsupported: partition bound strategy */".to_string(),
    }
}

/// 关系名（`[catalog.][schema.]relname`，不含 `ONLY`/别名；DDL 目标表）。
fn rel_name_sql(rv: &RangeVar) -> String {
    let mut out = String::new();
    if let Some(c) = &rv.catalogname {
        out.push_str(&ident(c, IdentCtx::Column));
        out.push('.');
    }
    if let Some(s) = &rv.schemaname {
        out.push_str(&ident(s, IdentCtx::Column));
        out.push('.');
    }
    out.push_str(&ident(&rv.relname, IdentCtx::Column));
    out
}

/// `ColumnDef.coll_clause` / ALTER COLUMN TYPE / ALTER ATTRIBUTE TYPE 的
/// `COLLATE` 后缀（空节点 → `Some("")`；非法形态 → `None`）。
fn collate_clause_suffix_sql(node: &Node) -> Option<String> {
    if node.is_empty() {
        return Some(String::new());
    }
    let Node::CollateClause(cc) = node else {
        return None;
    };
    if !cc.arg.is_empty() {
        return None;
    }
    let name = collation_name_sql(&cc.collname)?;
    Some(format!(" COLLATE {name}"))
}

/// 列定义：`col type [约束 …]`。
fn column_def_sql(c: &ColumnDef) -> String {
    if !c.raw_default.is_empty()
        || !c.cooked_default.is_empty()
        || !c.fdwoptions.is_empty()
    {
        return "/* unsupported: ColumnDef clauses */".to_string();
    }
    let mut out = ident(&c.colname, IdentCtx::Column);
    // 类型省略形态（`PARTITION OF|OF type` 的 columnOptions 列，第二十一片）。
    if let Some(type_name) = &c.type_name {
        out.push(' ');
        out.push_str(&type_sql(type_name));
    }
    if let Some(storage) = &c.storage_name {
        out.push_str(" STORAGE ");
        out.push_str(&ident(storage, IdentCtx::Column));
    }
    if let Some(compression) = &c.compression {
        out.push_str(" COMPRESSION ");
        out.push_str(&ident(compression, IdentCtx::Column));
    }
    match collate_clause_suffix_sql(&c.coll_clause) {
        Some(s) => out.push_str(&s),
        None => return "/* unsupported: ColumnDef COLLATE */".to_string(),
    }
    for con in &c.constraints {
        match con {
            Node::Constraint(con) => out.push_str(&column_constraint_sql(con)),
            other => return format!("/* unsupported: column constraint {} */", node_kind(other)),
        }
    }
    out
}

/// IDENTITY 约束 / `ADD GENERATED … AS IDENTITY` 的序列选项列表 →
/// ` (START 1 INCREMENT 2)`（`OptParenthesizedSeqOptList`；空列表 → `""`）。
fn identity_options_sql(options: &[Node]) -> String {
    if options.is_empty() {
        return String::new();
    }
    let mut out = String::from(" (");
    for (i, opt) in options.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&seq_option_sql(opt));
    }
    out.push(')');
    out
}

/// 列级约束（`[CONSTRAINT name] NOT NULL / NULL / DEFAULT / UNIQUE / PRIMARY
/// KEY / CHECK / REFERENCES / GENERATED … AS IDENTITY`）。
///
/// `CHECK` 支持第二十一片起的 `NOT VALID`（`skip_validation`）与
/// `NO INHERIT`（`is_no_inherit`）；列级 `REFERENCES` 支持 `NOT VALID`。
fn column_constraint_sql(c: &Constraint) -> String {
    let options_ok = matches!(
        c.contype,
        ConstrType::Unique | ConstrType::Primary | ConstrType::Identity
    );
    let indexspace_ok = matches!(c.contype, ConstrType::Unique | ConstrType::Primary);
    if !c.including.is_empty()
        || !c.exclusions.is_empty()
        || (!options_ok && !c.options.is_empty())
        || (!indexspace_ok && c.indexspace.is_some())
        || !c.where_clause.is_empty()
        || c.indexname.is_some()
        || c.access_method.is_some()
        || c.deferrable
        || c.initdeferred
        || !c.fk_attrs.is_empty()
    {
        return " /* unsupported: Constraint clauses */".to_string();
    }
    // NOT VALID / NO INHERIT 只在 CHECK（两者）/ FK（前者）上合法。
    let allow_not_valid = matches!(c.contype, ConstrType::Check | ConstrType::Foreign);
    let allow_no_inherit = matches!(c.contype, ConstrType::Check);
    if (!allow_not_valid && c.skip_validation) || (!allow_no_inherit && c.is_no_inherit) {
        return " /* unsupported: Constraint clauses */".to_string();
    }
    let mut out = String::new();
    if let Some(name) = &c.conname {
        out.push_str(" CONSTRAINT ");
        out.push_str(&ident(name, IdentCtx::Column));
    }
    match c.contype {
        ConstrType::NotNull => out.push_str(" NOT NULL"),
        ConstrType::Null => out.push_str(" NULL"),
        ConstrType::Default => {
            if c.raw_expr.is_empty() {
                return " /* unsupported: DEFAULT without expression */".to_string();
            }
            out.push_str(" DEFAULT ");
            out.push_str(&expr_sql(&c.raw_expr));
        }
        ConstrType::Unique if c.keys.is_empty() => {
            out.push_str(" UNIQUE");
            if c.nulls_not_distinct {
                out.push_str(" NULLS NOT DISTINCT");
            }
        }
        ConstrType::Primary if c.keys.is_empty() => out.push_str(" PRIMARY KEY"),
        ConstrType::Check => {
            if c.raw_expr.is_empty() {
                return " /* unsupported: CHECK without expression */".to_string();
            }
            out.push_str(" CHECK (");
            out.push_str(&expr_sql(&c.raw_expr));
            out.push(')');
            if c.skip_validation {
                out.push_str(" NOT VALID");
            }
            if c.is_no_inherit {
                out.push_str(" NO INHERIT");
            }
        }
        ConstrType::Foreign => {
            let Some(references) = references_sql(c) else {
                return " /* unsupported: REFERENCES clauses */".to_string();
            };
            out.push(' ');
            out.push_str(&references);
            if c.skip_validation {
                out.push_str(" NOT VALID");
            }
        }
        ConstrType::Identity => match c.generated_when {
            ATTRIBUTE_IDENTITY_ALWAYS => out.push_str(" GENERATED ALWAYS AS IDENTITY"),
            ATTRIBUTE_IDENTITY_BY_DEFAULT => out.push_str(" GENERATED BY DEFAULT AS IDENTITY"),
            _ => return " /* unsupported: identity generated_when */".to_string(),
        },
        ConstrType::Generated => {
            if c.raw_expr.is_empty() || c.generated_when != ATTRIBUTE_IDENTITY_ALWAYS {
                return " /* unsupported: generated column */".to_string();
            }
            out.push_str(" GENERATED ALWAYS AS (");
            out.push_str(&expr_sql(&c.raw_expr));
            out.push_str(") STORED");
        }
        ConstrType::AttrDeferrable => out.push_str(" DEFERRABLE"),
        ConstrType::AttrNotDeferrable => out.push_str(" NOT DEFERRABLE"),
        ConstrType::AttrDeferred => out.push_str(" INITIALLY DEFERRED"),
        ConstrType::AttrImmediate => out.push_str(" INITIALLY IMMEDIATE"),
        _ => return " /* unsupported: constraint kind */".to_string(),
    }
    if matches!(c.contype, ConstrType::Unique | ConstrType::Primary) && c.keys.is_empty() {
        if !c.options.is_empty() {
            out.push_str(" WITH (");
            out.push_str(&def_elem_assign_list_sql(&c.options));
            out.push(')');
        }
        if let Some(space) = &c.indexspace {
            out.push_str(" USING INDEX TABLESPACE ");
            out.push_str(&ident(space, IdentCtx::Column));
        }
    }
    if c.contype == ConstrType::Identity {
        out.push_str(&identity_options_sql(&c.options));
    }
    out
}

/// `REFERENCES rel [(cols)] [MATCH FULL|SIMPLE] [ON UPDATE action]
/// [ON DELETE action]`（canonical 省略 `MATCH SIMPLE` 与 `NO ACTION`；
/// `NOT VALID`（`skip_validation`）由调用方追加）。
fn references_sql(c: &Constraint) -> Option<String> {
    let pktable = c.pktable.as_ref()?;
    if !c.exclusions.is_empty()
        || !c.including.is_empty()
        || !c.options.is_empty()
        || !c.where_clause.is_empty()
        || c.indexname.is_some()
        || c.indexspace.is_some()
        || c.access_method.is_some()
        || c.is_no_inherit
        || c.nulls_not_distinct
    {
        return None;
    }
    if pktable.alias.is_some() {
        return None;
    }
    let mut out = String::from("REFERENCES ");
    out.push_str(&rel_name_sql(pktable));
    if !c.pk_attrs.is_empty() {
        out.push_str(" (");
        out.push_str(&column_name_list_sql(&c.pk_attrs)?);
        out.push(')');
    }
    match c.fk_matchtype {
        FKCONSTR_MATCH_SIMPLE => {}
        FKCONSTR_MATCH_FULL => out.push_str(" MATCH FULL"),
        _ => return None,
    }
    if c.fk_upd_action != FKCONSTR_ACTION_NOACTION {
        out.push_str(" ON UPDATE ");
        out.push_str(&key_action_sql(
            c.fk_upd_action,
            &Vec::new(),
            c.fk_upd_action == FKCONSTR_ACTION_SETNULL
                || c.fk_upd_action == FKCONSTR_ACTION_SETDEFAULT,
        )?);
    }
    if c.fk_del_action != FKCONSTR_ACTION_NOACTION {
        out.push_str(" ON DELETE ");
        out.push_str(&key_action_sql(
            c.fk_del_action,
            &c.fk_del_set_cols,
            c.fk_del_action == FKCONSTR_ACTION_SETNULL
                || c.fk_del_action == FKCONSTR_ACTION_SETDEFAULT,
        )?);
    }
    Some(out)
}

/// 单个 FK 动作；`with_cols` 允许 ` (col, …)` 后缀（仅 `SET NULL/DEFAULT`）。
fn key_action_sql(action: char, cols: &[Node], with_cols: bool) -> Option<String> {
    let base = match action {
        FKCONSTR_ACTION_RESTRICT => "RESTRICT",
        FKCONSTR_ACTION_CASCADE => "CASCADE",
        FKCONSTR_ACTION_SETNULL => "SET NULL",
        FKCONSTR_ACTION_SETDEFAULT => "SET DEFAULT",
        _ => return None,
    };
    let mut out = base.to_string();
    if !cols.is_empty() {
        if !with_cols {
            return None;
        }
        out.push_str(" (");
        out.push_str(&column_name_list_sql(cols)?);
        out.push(')');
    }
    Some(out)
}

/// `Node::String` 列表（列名/别名）的逗号渲染。
fn column_name_list_sql(items: &[Node]) -> Option<String> {
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        let Node::String(s) = item else {
            return None;
        };
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&ident(s, IdentCtx::Column));
    }
    Some(out)
}

/// 表级约束：`[CONSTRAINT name] PRIMARY KEY (a, b)` /
/// `UNIQUE [NULLS NOT DISTINCT] (…)` / `CHECK (expr)` /
/// `FOREIGN KEY (a, b) REFERENCES …`。
fn table_constraint_sql(c: &Constraint) -> String {
    let options_ok = matches!(
        c.contype,
        ConstrType::Primary | ConstrType::Unique | ConstrType::Exclusion
    );
    if !c.including.is_empty()
        || (!options_ok && !c.options.is_empty())
        || (c.initdeferred && !c.deferrable)
    {
        return "/* unsupported: table constraint clauses */".to_string();
    }
    let mut out = String::new();
    if let Some(name) = &c.conname {
        out.push_str("CONSTRAINT ");
        out.push_str(&ident(name, IdentCtx::Column));
        out.push(' ');
    }
    match c.contype {
        ConstrType::Primary | ConstrType::Unique => {
            if c.is_no_inherit || c.skip_validation {
                // UNIQUE / PRIMARY KEY 的 NOT VALID / NO INHERIT 在上游
                // processCASbits 即拒绝（not_valid/no_inherit 形参为 NULL）。
                return "/* unsupported: table constraint clauses */".to_string();
            }
            if let Some(indexname) = &c.indexname {
                // `UNIQUE|PRIMARY KEY USING INDEX name`（第二十一片）。
                if !c.keys.is_empty() {
                    return "/* unsupported: USING INDEX with keys */".to_string();
                }
                out.push_str(if c.contype == ConstrType::Unique {
                    "UNIQUE"
                } else {
                    "PRIMARY KEY"
                });
                out.push_str(" USING INDEX ");
                out.push_str(&ident(indexname, IdentCtx::Column));
            } else {
                match c.contype {
                    ConstrType::Primary => out.push_str("PRIMARY KEY"),
                    _ => {
                        out.push_str("UNIQUE");
                        if c.nulls_not_distinct {
                            out.push_str(" NULLS NOT DISTINCT");
                        }
                    }
                }
                if c.keys.is_empty() {
                    return "/* unsupported: table constraint without columns */".to_string();
                }
                out.push_str(" (");
                for (i, key) in c.keys.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    match key {
                        Node::String(s) => out.push_str(&ident(s, IdentCtx::Column)),
                        other => return format!("/* unsupported: key {} */", node_kind(other)),
                    }
                }
                out.push(')');
            }
            if !c.options.is_empty() {
                out.push_str(" WITH (");
                out.push_str(&def_elem_assign_list_sql(&c.options));
                out.push(')');
            }
            if let Some(space) = &c.indexspace {
                out.push_str(" USING INDEX TABLESPACE ");
                out.push_str(&ident(space, IdentCtx::Column));
            }
            append_deferrable(&mut out, c);
            out
        }
        ConstrType::Check => {
            if c.raw_expr.is_empty() {
                return "/* unsupported: CHECK without expression */".to_string();
            }
            out.push_str("CHECK (");
            out.push_str(&expr_sql(&c.raw_expr));
            out.push(')');
            if c.skip_validation {
                out.push_str(" NOT VALID");
            }
            if c.is_no_inherit {
                out.push_str(" NO INHERIT");
            }
            out
        }
        ConstrType::Foreign => {
            if c.is_no_inherit {
                return "/* unsupported: table constraint clauses */".to_string();
            }
            let Some(keys) = column_name_list_sql(&c.fk_attrs) else {
                return "/* unsupported: FOREIGN KEY columns */".to_string();
            };
            let Some(references) = references_sql(c) else {
                return "/* unsupported: REFERENCES clauses */".to_string();
            };
            out.push_str("FOREIGN KEY (");
            out.push_str(&keys);
            out.push_str(") ");
            out.push_str(&references);
            append_deferrable(&mut out, c);
            if c.skip_validation {
                out.push_str(" NOT VALID");
            }
            out
        }
        ConstrType::Exclusion => {
            if c.skip_validation || c.is_no_inherit || c.indexname.is_some() {
                return "/* unsupported: EXCLUDE clauses */".to_string();
            }
            out.push_str("EXCLUDE");
            // 缺省 access method（btree）省略，与 CREATE INDEX 同口径。
            if let Some(am) = &c.access_method {
                if am != "btree" {
                    out.push_str(" USING ");
                    out.push_str(&ident(am, IdentCtx::Column));
                }
            }
            if c.exclusions.is_empty() {
                return "/* unsupported: EXCLUDE without elements */".to_string();
            }
            out.push_str(" (");
            for (i, elem) in c.exclusions.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let Some(elem_sql) = exclusion_elem_sql(elem) else {
                    return "/* unsupported: EXCLUDE element */".to_string();
                };
                out.push_str(&elem_sql);
            }
            out.push(')');
            if !c.options.is_empty() {
                out.push_str(" WITH (");
                out.push_str(&def_elem_assign_list_sql(&c.options));
                out.push(')');
            }
            // 语法顺序：`… (elems) [WITH (…)] [USING INDEX TABLESPACE ts]
            // [WHERE (expr)]`。
            if let Some(space) = &c.indexspace {
                out.push_str(" USING INDEX TABLESPACE ");
                out.push_str(&ident(space, IdentCtx::Column));
            }
            if !c.where_clause.is_empty() {
                out.push_str(" WHERE (");
                out.push_str(&expr_sql(&c.where_clause));
                out.push(')');
            }
            append_deferrable(&mut out, c);
            out
        }
        _ => return "/* unsupported: table constraint kind */".to_string(),
    }
}

/// `EXCLUDE` 的单元素：`index_elem WITH op[, …]`（上游 raw tree 形态为
/// 二元素 List `[IndexElem, List(opnames)]`）。
fn exclusion_elem_sql(elem: &Node) -> Option<String> {
    let Node::List(parts) = elem else {
        return None;
    };
    let [ielem, ops] = parts.as_slice() else {
        return None;
    };
    let Node::IndexElem(e) = ielem else {
        return None;
    };
    let mut out = index_elem_sql(e);
    if out.starts_with("/* unsupported") {
        return None;
    }
    let Node::List(opnames) = ops else {
        return None;
    };
    if opnames.is_empty() {
        return None;
    }
    out.push_str(" WITH ");
    // `any_operator` 的元素是名称段列表（`pg.=` -> ["pg", "="]）；除末段
    // （运算符原文）外按限定名渲染。
    for (i, op) in opnames.iter().enumerate() {
        if i > 0 && i + 1 == opnames.len() {
            out.push('.');
        } else if i > 0 {
            // >2 段不发生（上游 any_operator 只有前缀段 + 运算符）。
            out.push('.');
        }
        let Node::String(s) = op else {
            return None;
        };
        if i + 1 == opnames.len() {
            out.push_str(s);
        } else {
            out.push_str(&ident(s, IdentCtx::Column));
        }
    }
    Some(out)
}

/// `UNIQUE` / `PRIMARY KEY` / `FOREIGN KEY` 的 `DEFERRABLE [INITIALLY DEFERRED]`
/// 后缀（列约束属性走独立的 `CONSTR_ATTR_*` 节点）。
fn append_deferrable(out: &mut String, c: &Constraint) {
    if c.deferrable {
        out.push_str(" DEFERRABLE");
        if c.initdeferred {
            out.push_str(" INITIALLY DEFERRED");
        }
    }
}

/// `TypeName` 的 canonical 拼写。
///
/// - 系统类型（`pg_catalog.*`）映射到 SQL 标准关键字形态（`INTEGER` /
///   `NUMERIC(p, s)` / `TIMESTAMP(p) WITH TIME ZONE` / `DOUBLE PRECISION` …）；
/// - 通用 / 用户定义 / 限定类型按 TypeName 文本原样重建（`mytype` /
///   `myschema.mytype` / `pg_catalog.bytea`）；
/// - 数组后缀 `[]` / `[n]` 逐维追加。
fn type_sql(t: &TypeName) -> String {
    if t.pct_type {
        if !t.typmods.is_empty() || !t.array_bounds.is_empty() {
            return "/* unsupported: pct_type modifiers */".to_string();
        }
        let Some(parts) = t.name_parts() else {
            return "/* unsupported: pct_type names */".to_string();
        };
        if parts.len() < 2 {
            return "/* unsupported: pct_type attrs */".to_string();
        }
        let mut out = String::new();
        if t.setof {
            out.push_str("SETOF ");
        }
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                out.push('.');
            }
            let ctx = if i == 0 {
                IdentCtx::FuncName
            } else {
                IdentCtx::Label
            };
            out.push_str(&ident(part, ctx));
        }
        out.push_str("%TYPE");
        return out;
    }
    let Some(parts) = t.name_parts() else {
        return "/* unsupported: qualified TypeName */".to_string();
    };
    if !t.typmods.is_empty() && crate::dialect::pg::ast::typmod_ints(&t.typmods).is_none() {
        return "/* unsupported: TypeName typmods */".to_string();
    }
    let mut mods = String::new();
    if !t.typmods.is_empty() {
        mods.push('(');
        for (i, m) in t.typmods.iter().enumerate() {
            if i > 0 {
                mods.push_str(", ");
            }
            mods.push_str(&expr_sql(m));
        }
        mods.push(')');
    }

    // 带修饰符的通用/限定名：`name(mods)`；系统类型见下表。
    let generic = |parts: &[&str]| {
        let mut out = String::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                out.push('.');
            }
            let ctx = if i == 0 {
                IdentCtx::FuncName
            } else {
                IdentCtx::Label
            };
            out.push_str(&ident(part, ctx));
        }
        out.push_str(&mods);
        Some(out)
    };

    let body = match parts.as_slice() {
        ["pg_catalog", "int4"] => plain("INTEGER", &mods, false),
        ["pg_catalog", "int2"] => plain("SMALLINT", &mods, false),
        ["pg_catalog", "int8"] => plain("BIGINT", &mods, false),
        ["pg_catalog", "bool"] => plain("BOOLEAN", &mods, false),
        // BIT 家族（第二十二片）：`BitWithoutLength` 的缺省 `bit(1)` 是
        // `makeIntConst(1, -1)` 哨兵，canonical 省略 `(1)` 才能再解析回
        // 同一 `location = -1`；显式长度（`BIT(3)`）保留。
        ["pg_catalog", "bit"] if is_bit_default_typmods(&t.typmods) => plain("BIT", "", true),
        ["pg_catalog", "bit"] => plain("BIT", &mods, true),
        ["pg_catalog", "varbit"] => plain("BIT VARYING", &mods, true),
        ["pg_catalog", "numeric"] => plain("NUMERIC", &mods, true),
        ["pg_catalog", "varchar"] => plain("VARCHAR", &mods, true),
        // bpchar 无 typmod 时 CHARACTER 规则会补 (1)；保留限定名以免改写 AST。
        ["pg_catalog", "bpchar"] if mods.is_empty() => generic(&parts),
        ["pg_catalog", "bpchar"] => plain("CHAR", &mods, true),
        ["pg_catalog", "timestamp"] => plain("TIMESTAMP", &mods, true),
        ["pg_catalog", "timestamptz"] => with_tz("TIMESTAMP", &mods),
        ["pg_catalog", "time"] => plain("TIME", &mods, true),
        ["pg_catalog", "timetz"] => with_tz("TIME", &mods),
        ["pg_catalog", "float4"] => plain("REAL", &mods, false),
        ["pg_catalog", "float8"] => plain("DOUBLE PRECISION", &mods, false),
        ["pg_catalog", "interval"] => plain("INTERVAL", &mods, false),
        ["text"] => plain("TEXT", &mods, true),
        ["bool"] => plain("BOOL", &mods, true),
        ["date"] => plain("DATE", &mods, true),
        ["uuid"] => plain("UUID", &mods, true),
        ["bytea"] => plain("BYTEA", &mods, true),
        ["json"] => plain("JSON", &mods, true),
        ["jsonb"] => plain("JSONB", &mods, true),
        ["inet"] => plain("INET", &mods, true),
        ["money"] => plain("MONEY", &mods, true),
        ["serial"] => plain("SERIAL", &mods, false),
        ["smallserial"] => plain("SMALLSERIAL", &mods, false),
        ["bigserial"] => plain("BIGSERIAL", &mods, false),
        ["int2"] => plain("INT2", &mods, false),
        ["int4"] => plain("INT4", &mods, false),
        ["int8"] => plain("INT8", &mods, false),
        ["float4"] => plain("FLOAT4", &mods, false),
        ["float8"] => plain("FLOAT8", &mods, false),
        ["timestamptz"] => plain("TIMESTAMPTZ", &mods, false),
        ["timetz"] => plain("TIMETZ", &mods, false),
        ["bpchar"] => plain("BPCHAR", &mods, false),
        _ => generic(&parts),
    };
    if let Some(rendered) = body {
        let mut out = if t.setof {
            format!("SETOF {rendered}")
        } else {
            rendered
        };
        let Some(bounds) = crate::dialect::pg::ast::typmod_ints(&t.array_bounds) else {
            return "/* unsupported: TypeName array bounds */".to_string();
        };
        if !t.array_bounds.is_empty() {
            for b in bounds {
                if b == -1 {
                    out.push_str("[]");
                } else {
                    out.push('[');
                    out.push_str(&b.to_string());
                    out.push(']');
                }
            }
        }
        out
    } else {
        "/* unsupported: TypeName */".to_string()
    }
}

/// `TYPE` + 可选 typmod；`allow_mods` 为 false 时带 typmod 视为 unsupported。
fn plain(base: &str, mods: &str, allow_mods: bool) -> Option<String> {
    if !mods.is_empty() && !allow_mods {
        return None;
    }
    Some(format!("{base}{mods}"))
}

/// `pg_catalog.bit` 的 typmods 是否为 `BitWithoutLength` 的缺省哨兵
/// `[makeIntConst(1, -1)]`（`BIT` 裸拼写 canonical 化的判据）。
fn is_bit_default_typmods(typmods: &[Node]) -> bool {
    matches!(typmods, [Node::AConst(c)] if c.ival == 1 && c.location == -1 && {
        c.fval.is_none() && c.sval.is_none() && c.bool.is_none() && c.bsval.is_none() && !c.isnull
    })
}

/// `TIMESTAMP`/`TIME` 的时区形态：typmod 在 `WITH TIME ZONE` 之前。
fn with_tz(base: &str, mods: &str) -> Option<String> {
    Some(format!("{base}{mods} WITH TIME ZONE"))
}

/// `CREATE [UNIQUE] INDEX [CONCURRENTLY] [IF NOT EXISTS] [name] ON rel
/// [USING method] (elem …) [INCLUDE (elem …)] [NULLS NOT DISTINCT]
/// [TABLESPACE ts] [WHERE …]`。
fn index_sql(n: &IndexStmt) -> String {
    if !n.exclude_op_names.is_empty()
        || n.idxcomment.is_some()
        || n.primary
        || n.isconstraint
        || n.deferrable
        || n.initdeferred
        || n.transformed
        || n.reset_default_tblspc
    {
        return "/* unsupported: IndexStmt clauses */".to_string();
    }
    if n.relation.alias.is_some() {
        return "/* unsupported: index relation alias */".to_string();
    }
    let mut out = String::from("CREATE ");
    if n.unique {
        out.push_str("UNIQUE ");
    }
    out.push_str("INDEX ");
    if n.concurrent {
        out.push_str("CONCURRENTLY ");
    }
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(name) = &n.idxname {
        out.push_str(&ident(name, IdentCtx::Column));
        out.push(' ');
    }
    out.push_str("ON ");
    out.push_str(&rangevar_sql(&n.relation));
    match n.access_method.as_deref() {
        None | Some("btree") => {}
        Some(method) => {
            out.push_str(" USING ");
            out.push_str(&ident(method, IdentCtx::Column));
        }
    }
    out.push_str(" (");
    for (i, p) in n.index_params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&index_elem_sql(p));
    }
    out.push(')');
    if !n.index_including_params.is_empty() {
        out.push_str(" INCLUDE (");
        for (i, p) in n.index_including_params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&index_elem_sql(p));
        }
        out.push(')');
    }
    if n.nulls_not_distinct {
        out.push_str(" NULLS NOT DISTINCT");
    }
    if !n.options.is_empty() {
        out.push_str(" WITH (");
        out.push_str(&def_elem_assign_list_sql(&n.options));
        out.push(')');
    }
    // `TABLESPACE name`（第二十一片放行；语法位置在 opt_reloptions 之后、
    // WHERE 之前）。
    if let Some(space) = &n.table_space {
        out.push_str(" TABLESPACE ");
        out.push_str(&ident(space, IdentCtx::Column));
    }
    if !n.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&n.where_clause));
    }
    out
}

/// 索引列：`col | (expr)` + `COLLATE c` + `[ASC|DESC] [NULLS FIRST|LAST]`
/// （操作符类/opclass 参数显式拒绝）。
fn index_elem_sql(e: &IndexElem) -> String {
    if e.indexcolname.is_some() {
        return "/* unsupported: IndexElem */".to_string();
    }
    let mut out = if !e.expr.is_empty() {
        format!("({})", expr_sql(&e.expr))
    } else if let Some(name) = &e.name {
        ident(name, IdentCtx::Column)
    } else {
        return "/* unsupported: IndexElem without name/expr */".to_string();
    };
    if !e.collation.is_empty() {
        let Some(collation) = collation_name_sql(&e.collation) else {
            return "/* unsupported: IndexElem COLLATE */".to_string();
        };
        out.push_str(" COLLATE ");
        out.push_str(&collation);
    }
    if !e.opclass.is_empty() {
        let Some(opclass) = collation_name_sql(&e.opclass) else {
            return "/* unsupported: IndexElem opclass */".to_string();
        };
        out.push(' ');
        out.push_str(&opclass);
    }
    // 操作符类参数（`opclass WITH (k = v, …)`，第二十一片）：紧随 opclass
    // 名的 `(k = v, …)` 形态（re-parse 经 `any_name reloptions` 臂同形）。
    if !e.opclassopts.is_empty() {
        let opts = def_elem_assign_list_sql(&e.opclassopts);
        out.push('(');
        out.push_str(&opts);
        out.push(')');
    }
    match e.ordering {
        SortByDir::Default => {}
        SortByDir::Asc => out.push_str(" ASC"),
        SortByDir::Desc => out.push_str(" DESC"),
        SortByDir::Using => out.push_str(" /* unsupported: index USING */"),
    }
    match e.nulls_ordering {
        SortByNulls::Default => {}
        SortByNulls::First => out.push_str(" NULLS FIRST"),
        SortByNulls::Last => out.push_str(" NULLS LAST"),
    }
    out
}

/// `DefElem` 列表 → `k = v, …`（reloptions / opclass 参数形态；
/// `k.v = w` 的命名空间段渲染为 `k.v = w`，arg 为 NULL 的布尔旗标渲染为裸 `k`）。
fn def_elem_assign_list_sql(items: &[Node]) -> String {
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match item {
            Node::DefElem(d) => {
                if let Some(ns) = &d.defnamespace {
                    out.push_str(&ident(ns, IdentCtx::Column));
                    out.push('.');
                }
                out.push_str(&ident(&d.defname, IdentCtx::Column));
                match d.arg.as_ref() {
                    Node::Empty => {}
                    // 字符串实参（def_arg 的 Sconst / reserved_keyword / NONE
                    // 三形态同为 Node::String）渲染为字符串字面量——再解析经
                    // def_arg Sconst 臂得同一节点。
                    Node::String(s) => {
                        out.push_str(" = ");
                        out.push_str(&quoted_string(s));
                    }
                    Node::TypeName(tn) => {
                        out.push_str(" = ");
                        out.push_str(&type_sql(tn));
                    }
                    Node::List(ops) => {
                        out.push_str(" = ");
                        match qual_all_op_arg_sql(ops) {
                            Some(s) => out.push_str(&s),
                            None => out.push_str("/* unsupported: option list */"),
                        }
                    }
                    other => {
                        out.push_str(" = ");
                        out.push_str(&expr_sql(other));
                    }
                }
            }
            other => {
                out.push_str(&format!("/* unsupported: option {} */", node_kind(other)));
            }
        }
    }
    out
}

/// `DROP {TABLE|VIEW|INDEX|SEQUENCE|SCHEMA|FUNCTION|PROCEDURE|ROUTINE|
/// AGGREGATE|OPERATOR|CAST|TRANSFORM|TYPE|DOMAIN} [CONCURRENTLY] [IF EXISTS] ... [CASCADE]`
/// （`RESTRICT` 是默认值，省略；`CONCURRENTLY` 仅 INDEX 合法）。
fn drop_sql(n: &DropStmt) -> String {
    if n.concurrent && n.remove_type != ObjectType::Index {
        return "/* unsupported: CONCURRENTLY for non-index DROP */".to_string();
    }
    if n.objects.is_empty() {
        return "/* unsupported: DropStmt without objects */".to_string();
    }
    // CAST / TRANSFORM 专用形态（objects = [[src, tgt]] / [[type, lang]]）。
    if n.remove_type == ObjectType::Cast {
        let [Node::List(pair)] = n.objects.as_slice() else {
            return "/* unsupported: DropStmt CAST objects */".to_string();
        };
        let [Node::TypeName(src), Node::TypeName(tgt)] = pair.as_slice() else {
            return "/* unsupported: DropStmt CAST pair */".to_string();
        };
        let mut out = String::from("DROP CAST ");
        if n.missing_ok {
            out.push_str("IF EXISTS ");
        }
        out.push('(');
        out.push_str(&type_sql(src));
        out.push_str(" AS ");
        out.push_str(&type_sql(tgt));
        out.push(')');
        if n.behavior == DropBehavior::Cascade {
            out.push_str(" CASCADE");
        }
        return out;
    }
    if n.remove_type == ObjectType::Transform {
        let [Node::List(pair)] = n.objects.as_slice() else {
            return "/* unsupported: DropStmt TRANSFORM objects */".to_string();
        };
        let [Node::TypeName(tn), Node::String(lang)] = pair.as_slice() else {
            return "/* unsupported: DropStmt TRANSFORM pair */".to_string();
        };
        let mut out = String::from("DROP TRANSFORM ");
        if n.missing_ok {
            out.push_str("IF EXISTS ");
        }
        out.push_str("FOR ");
        out.push_str(&type_sql(tn));
        out.push_str(" LANGUAGE ");
        out.push_str(&ident(lang, IdentCtx::Column));
        if n.behavior == DropBehavior::Cascade {
            out.push_str(" CASCADE");
        }
        return out;
    }
    // 第二十五片：DROP OPERATOR CLASS|FAMILY 的 objects = lcons(amname, name)
    // （amname 首位 + 限定名随后），canonical 还原 `… <name> USING <am>` 书写
    // 形态。
    if matches!(n.remove_type, ObjectType::OpClass | ObjectType::OpFamily) {
        let keyword = if n.remove_type == ObjectType::OpClass {
            "OPERATOR CLASS"
        } else {
            "OPERATOR FAMILY"
        };
        let mut out2 = format!("DROP {keyword} ");
        if n.missing_ok {
            out2.push_str("IF EXISTS ");
        }
        let mut rendered = Vec::with_capacity(n.objects.len());
        for obj in &n.objects {
            let Node::List(parts) = obj else {
                return "/* unsupported: DropStmt opclass object */".to_string();
            };
            let [Node::String(am), rest @ ..] = parts.as_slice() else {
                return "/* unsupported: DropStmt opclass object shape */".to_string();
            };
            let Some(name) = name_list_sql(rest) else {
                return "/* unsupported: DropStmt opclass name */".to_string();
            };
            rendered.push(format!("{name} USING {}", ident(am, IdentCtx::Column)));
        }
        out2.push_str(&rendered.join(", "));
        if n.behavior == DropBehavior::Cascade {
            out2.push_str(" CASCADE");
        }
        return out2;
    }
    // 第二十六片：DROP TRIGGER 的 objects = [lappend(any_name, makeString(name))]
    // （表名段在前、触发器名在最后一位），canonical 还原
    // `DROP TRIGGER <name> ON <tbl>` 书写形态。第二十七片：同形 DROP POLICY；
    // 第三十六片：同形 DROP RULE。
    if matches!(
        n.remove_type,
        ObjectType::Trigger | ObjectType::Policy | ObjectType::Rule
    ) {
        let keyword = match n.remove_type {
            ObjectType::Trigger => "TRIGGER",
            ObjectType::Policy => "POLICY",
            ObjectType::Rule => "RULE",
            _ => unreachable!(),
        };
        let mut out = format!("DROP {keyword} ");
        if n.missing_ok {
            out.push_str("IF EXISTS ");
        }
        let mut rendered = Vec::with_capacity(n.objects.len());
        for obj in &n.objects {
            let Node::List(parts) = obj else {
                return "/* unsupported: DropStmt trigger object */".to_string();
            };
            if parts.len() < 2 {
                return "/* unsupported: DropStmt trigger object shape */".to_string();
            }
            let Some(tbl) = name_list_sql(&parts[..parts.len() - 1]) else {
                return "/* unsupported: DropStmt trigger table */".to_string();
            };
            let Node::String(trig) = &parts[parts.len() - 1] else {
                return "/* unsupported: DropStmt trigger name */".to_string();
            };
            rendered.push(format!(
                "{} ON {}",
                ident(trig, IdentCtx::Column),
                tbl
            ));
        }
        out.push_str(&rendered.join(", "));
        if n.behavior == DropBehavior::Cascade {
            out.push_str(" CASCADE");
        }
        return out;
    }
    let keyword = match n.remove_type {
        ObjectType::Table => "TABLE",
        ObjectType::View => "VIEW",
        ObjectType::Index => "INDEX",
        // 第二十片：DROP SEQUENCE（any_name 形态）/ DROP SCHEMA（name_list
        // 形态，objects 元素是裸 `Node::String`，与上游一致）。
        ObjectType::Sequence => "SEQUENCE",
        ObjectType::Schema => "SCHEMA",
        // 第二十六片：DROP EVENT TRIGGER（drop_type_name → name_list 形态，
        // objects 元素为裸 `Node::String`，上游同）。
        ObjectType::EventTrigger => "EVENT TRIGGER",
        // 第二十五片：DROP ACCESS METHOD（name_list 形态）。
        ObjectType::AccessMethod => "ACCESS METHOD",
        // 第二十四片：函数/过程/例程/聚合/操作符（objects 元素为 ObjectWithArgs）。
        ObjectType::Function => "FUNCTION",
        ObjectType::Procedure => "PROCEDURE",
        ObjectType::Routine => "ROUTINE",
        ObjectType::Aggregate => "AGGREGATE",
        ObjectType::Operator => "OPERATOR",
        // 第二十八片：DROP STATISTICS（any_name 形态，元素为 `Node::List`）。
        ObjectType::StatisticExt => "STATISTICS",
        // 第三十四片：DROP TYPE / DROP DOMAIN（type_name_list 形态，元素为
        // `Node::TypeName`）。
        ObjectType::Type => "TYPE",
        ObjectType::Domain => "DOMAIN",
        // 第二十九片：DROP SERVER / FOREIGN DATA WRAPPER / PUBLICATION
        // （drop_type_name → name_list 形态，objects 元素为裸 `Node::String`）。
        ObjectType::ForeignServer => "SERVER",
        ObjectType::Fdw => "FOREIGN DATA WRAPPER",
        ObjectType::Publication => "PUBLICATION",
        _ => return "/* unsupported: DropStmt object type */".to_string(),
    };
    let mut out = format!("DROP {}", keyword);
    if n.concurrent {
        out.push_str(" CONCURRENTLY");
    }
    if n.missing_ok {
        out.push_str(" IF EXISTS");
    }
    out.push(' ');
    for (i, obj) in n.objects.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match n.remove_type {
            ObjectType::Function | ObjectType::Procedure | ObjectType::Routine => {
                let Node::ObjectWithArgs(owa) = obj else {
                    return "/* unsupported: DropStmt func object */".to_string();
                };
                let Some(sig) = func_with_argtypes_sql(owa) else {
                    return "/* unsupported: DropStmt func signature */".to_string();
                };
                out.push_str(&sig);
            }
            ObjectType::Aggregate => {
                let Node::ObjectWithArgs(owa) = obj else {
                    return "/* unsupported: DropStmt aggregate object */".to_string();
                };
                let Some(sig) = aggr_with_argtypes_sql(owa) else {
                    return "/* unsupported: DropStmt aggregate signature */".to_string();
                };
                out.push_str(&sig);
            }
            ObjectType::Operator => {
                let Node::ObjectWithArgs(owa) = obj else {
                    return "/* unsupported: DropStmt operator object */".to_string();
                };
                let Some(sig) = oper_with_argtypes_sql(owa) else {
                    return "/* unsupported: DropStmt operator signature */".to_string();
                };
                out.push_str(&sig);
            }
            ObjectType::Type | ObjectType::Domain => {
                let Node::TypeName(tn) = obj else {
                    return "/* unsupported: DropStmt type object */".to_string();
                };
                out.push_str(&type_sql(tn));
            }
            _ => {
                // any_name 形态（TABLE/VIEW/INDEX/SEQUENCE）的元素是 `Node::List`；
                // name_list 形态（SCHEMA）的元素是裸 `Node::String`（上游同）。
                let parts: Vec<&Node> = match obj {
                    Node::List(parts) => parts.iter().collect(),
                    Node::String(_) => vec![obj],
                    _ => return "/* unsupported: DropStmt object */".to_string(),
                };
                let mut first = true;
                for part in parts {
                    let Node::String(part) = part else {
                        return "/* unsupported: DropStmt name */".to_string();
                    };
                    if !first {
                        out.push('.');
                    }
                    first = false;
                    out.push_str(&ident(part, IdentCtx::Column));
                }
                if first {
                    return "/* unsupported: empty DROP name */".to_string();
                }
            }
        }
    }
    if n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `ALTER {TABLE|INDEX} [IF EXISTS] rel <cmd>[, …]`（第二十一片起支持
/// `ALTER INDEX` 的子命令与 ATTACH/DETACH PARTITION；其余对象类型的
/// `alter_table_cmds` 形态仍在语法层显式拒绝）。
fn alter_table_sql(n: &AlterTableStmt) -> String {
    let keyword = match n.objtype {
        ObjectType::Table => "TABLE",
        ObjectType::Index => "INDEX",
        // 第二十五片：ALTER TYPE … ADD|DROP|ALTER ATTRIBUTE（composite）。
        ObjectType::Type => "TYPE",
        // 第三十二片：ALTER SEQUENCE/VIEW/MATERIALIZED VIEW/FOREIGN TABLE
        // 的 alter_table_cmds 形态。
        ObjectType::Sequence => "SEQUENCE",
        ObjectType::View => "VIEW",
        ObjectType::MatView => "MATERIALIZED VIEW",
        ObjectType::ForeignTable => "FOREIGN TABLE",
        _ => return "/* unsupported: AlterTableStmt object type */".to_string(),
    };
    if n.relation.alias.is_some() {
        return "/* unsupported: ALTER TABLE alias */".to_string();
    }
    let mut out = format!("ALTER {} ", keyword);
    if n.missing_ok {
        out.push_str("IF EXISTS ");
    }
    out.push_str(&rel_name_sql(&n.relation));
    if n.cmds.is_empty() {
        return format!("{out} /* unsupported: no commands */");
    }
    for (i, cmd) in n.cmds.iter().enumerate() {
        if i == 0 {
            out.push(' ');
        } else {
            out.push_str(", ");
        }
        match cmd {
            Node::AlterTableCmd(cmd) => {
                if n.objtype == ObjectType::Type {
                    out.push_str(&alter_type_cmd_sql(cmd));
                } else {
                    out.push_str(&alter_cmd_sql(cmd));
                }
            }
            other => {
                return format!(
                    "{out} /* unsupported: ALTER command {} */",
                    node_kind(other)
                )
            }
        }
    }
    out
}

/// `ALTER TYPE` 的单个子命令（ATTRIBUTE 拼写；无 COLUMN 关键字）。
fn alter_type_cmd_sql(n: &crate::dialect::pg::ast::AlterTableCmd) -> String {
    if !n.newowner.is_empty() || n.recurse || n.num != 0 {
        return "/* unsupported: AlterTableCmd fields */".to_string();
    }
    match n.subtype {
        AlterTableType::AddColumn => {
            let Node::ColumnDef(def) = n.def.as_ref() else {
                return "/* unsupported: ADD ATTRIBUTE without definition */".to_string();
            };
            format!("ADD ATTRIBUTE {}", column_def_sql(def))
        }
        AlterTableType::DropColumn => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP ATTRIBUTE without name */".to_string();
            };
            let mut out = String::from("DROP ATTRIBUTE ");
            if n.missing_ok {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(name, IdentCtx::Column));
            if n.behavior == DropBehavior::Cascade {
                out.push_str(" CASCADE");
            }
            out
        }
        AlterTableType::AlterColumnType => {
            let Some(name) = &n.name else {
                return "/* unsupported: ALTER ATTRIBUTE without name */".to_string();
            };
            let Node::ColumnDef(def) = n.def.as_ref() else {
                return "/* unsupported: ALTER ATTRIBUTE without type */".to_string();
            };
            let Some(t) = &def.type_name else {
                return "/* unsupported: ALTER ATTRIBUTE without type */".to_string();
            };
            let mut out = format!("ALTER ATTRIBUTE {} TYPE {}", ident(name, IdentCtx::Column), type_sql(t));
            match collate_clause_suffix_sql(&def.coll_clause) {
                Some(s) => out.push_str(&s),
                None => return "/* unsupported: ALTER ATTRIBUTE TYPE COLLATE */".to_string(),
            }
            if n.behavior == DropBehavior::Cascade {
                out.push_str(" CASCADE");
            }
            out
        }
        _ => "/* unsupported: ALTER TYPE subcommand */".to_string(),
    }
}

/// 单个 `AlterTableCmd`（ADD/DROP COLUMN、ALTER COLUMN TYPE、
/// SET/DROP DEFAULT、ADD CONSTRAINT）。
fn alter_cmd_sql(n: &crate::dialect::pg::ast::AlterTableCmd) -> String {
    if n.recurse
        || (!n.newowner.is_empty() && n.subtype != AlterTableType::ChangeOwner)
        || (n.num != 0 && n.subtype != AlterTableType::SetStatistics)
    {
        return "/* unsupported: AlterTableCmd fields */".to_string();
    }
    // 第二十五片：`ALTER [COLUMN] col RESTART…|SET …|SET GENERATED …`
    // （`AT_SetIdentity`；def = DefElem 选项列表，多个选项以空格连接）。
    if n.subtype == AlterTableType::SetIdentity {
        let Some(name) = &n.name else {
            return "/* unsupported: SET IDENTITY without column */".to_string();
        };
        let Node::List(opts) = n.def.as_ref() else {
            return "/* unsupported: SET IDENTITY options */".to_string();
        };
        let mut out = format!("ALTER COLUMN {} ", ident(name, IdentCtx::Column));
        for (i, opt) in opts.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&identity_option_sql(opt));
        }
        return out;
    }
    match n.subtype {
        AlterTableType::AddColumn => {
            let Node::ColumnDef(def) = n.def.as_ref() else {
                return "/* unsupported: ADD COLUMN without definition */".to_string();
            };
            let mut out = String::from("ADD COLUMN ");
            if n.missing_ok {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&column_def_sql(def));
            out
        }
        AlterTableType::DropColumn => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP COLUMN without name */".to_string();
            };
            let mut out = String::from("DROP COLUMN ");
            if n.missing_ok {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(name, IdentCtx::Column));
            if n.behavior == DropBehavior::Cascade {
                out.push_str(" CASCADE");
            }
            out
        }
        AlterTableType::AlterColumnType => {
            let Some(name) = &n.name else {
                return "/* unsupported: ALTER COLUMN TYPE without name */".to_string();
            };
            let Node::ColumnDef(def) = n.def.as_ref() else {
                return "/* unsupported: ALTER COLUMN TYPE without definition */".to_string();
            };
            let Some(type_name) = &def.type_name else {
                return "/* unsupported: ALTER COLUMN TYPE without type */".to_string();
            };
            let mut out = format!(
                "ALTER COLUMN {} TYPE {}",
                ident(name, IdentCtx::Column),
                type_sql(type_name)
            );
            match collate_clause_suffix_sql(&def.coll_clause) {
                Some(s) => out.push_str(&s),
                None => return "/* unsupported: ALTER COLUMN TYPE COLLATE */".to_string(),
            }
            if !def.raw_default.is_empty() {
                out.push_str(" USING ");
                out.push_str(&expr_sql(&def.raw_default));
            }
            out
        }
        AlterTableType::ColumnDefault => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET DEFAULT without name */".to_string();
            };
            let mut out = format!("ALTER COLUMN {}", ident(name, IdentCtx::Column));
            if n.def.is_empty() {
                out.push_str(" DROP DEFAULT");
            } else {
                out.push_str(" SET DEFAULT ");
                out.push_str(&expr_sql(&n.def));
            }
            out
        }
        AlterTableType::AddConstraint => {
            let Node::Constraint(c) = n.def.as_ref() else {
                return "/* unsupported: ADD CONSTRAINT without constraint */".to_string();
            };
            let body = table_constraint_sql(c);
            format!("ADD {}", body)
        }
        AlterTableType::SetNotNull => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET NOT NULL without name */".to_string();
            };
            format!("ALTER COLUMN {} SET NOT NULL", ident(name, IdentCtx::Column))
        }
        AlterTableType::DropNotNull => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP NOT NULL without name */".to_string();
            };
            format!("ALTER COLUMN {} DROP NOT NULL", ident(name, IdentCtx::Column))
        }
        // ---- 第二十一片：其余已直译子命令 -------------------------------
        AlterTableType::DropExpression => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP EXPRESSION without name */".to_string();
            };
            let mut out = format!("ALTER COLUMN {} DROP EXPRESSION", ident(name, IdentCtx::Column));
            if n.missing_ok {
                out.push_str(" IF EXISTS");
            }
            out
        }
        AlterTableType::SetStorage => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET STORAGE without name */".to_string();
            };
            let Node::String(mode) = n.def.as_ref() else {
                return "/* unsupported: SET STORAGE without mode */".to_string();
            };
            format!(
                "ALTER COLUMN {} SET STORAGE {}",
                ident(name, IdentCtx::Column),
                ident(mode, IdentCtx::Column)
            )
        }
        AlterTableType::ValidateConstraint => {
            let Some(name) = &n.name else {
                return "/* unsupported: VALIDATE CONSTRAINT without name */".to_string();
            };
            format!("VALIDATE CONSTRAINT {}", ident(name, IdentCtx::Column))
        }
        AlterTableType::DropConstraint => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP CONSTRAINT without name */".to_string();
            };
            let mut out = String::from("DROP CONSTRAINT ");
            if n.missing_ok {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(name, IdentCtx::Column));
            if n.behavior == DropBehavior::Cascade {
                out.push_str(" CASCADE");
            }
            out
        }
        AlterTableType::AttachPartition => {
            let Node::PartitionCmd(cmd) = n.def.as_ref() else {
                return "/* unsupported: ATTACH PARTITION without command */".to_string();
            };
            let mut out = String::from("ATTACH PARTITION ");
            out.push_str(&rel_name_sql(&cmd.name));
            if !cmd.bound.is_empty() {
                let Node::PartitionBoundSpec(bound) = cmd.bound.as_ref() else {
                    return "/* unsupported: ATTACH PARTITION bound */".to_string();
                };
                out.push(' ');
                out.push_str(&partition_bound_sql(bound));
            }
            out
        }
        AlterTableType::DetachPartition => {
            let Node::PartitionCmd(cmd) = n.def.as_ref() else {
                return "/* unsupported: DETACH PARTITION without command */".to_string();
            };
            let mut out = String::from("DETACH PARTITION ");
            out.push_str(&rel_name_sql(&cmd.name));
            if cmd.concurrent {
                out.push_str(" CONCURRENTLY");
            }
            out
        }
        AlterTableType::DetachPartitionFinalize => {
            let Node::PartitionCmd(cmd) = n.def.as_ref() else {
                return "/* unsupported: DETACH PARTITION without command */".to_string();
            };
            format!("DETACH PARTITION {} FINALIZE", rel_name_sql(&cmd.name))
        }
        AlterTableType::ReplicaIdentity => {
            let Node::ReplicaIdentityStmt(ri) = n.def.as_ref() else {
                return "/* unsupported: REPLICA IDENTITY without payload */".to_string();
            };
            match ri.identity_type {
                REPLICA_IDENTITY_DEFAULT => "REPLICA IDENTITY DEFAULT".to_string(),
                REPLICA_IDENTITY_NOTHING => "REPLICA IDENTITY NOTHING".to_string(),
                REPLICA_IDENTITY_FULL => "REPLICA IDENTITY FULL".to_string(),
                REPLICA_IDENTITY_INDEX => {
                    let Some(name) = &ri.name else {
                        return "/* unsupported: REPLICA IDENTITY INDEX without name */"
                            .to_string();
                    };
                    format!("REPLICA IDENTITY USING INDEX {}", ident(name, IdentCtx::Column))
                }
                _ => "/* unsupported: replica identity type */".to_string(),
            }
        }
        AlterTableType::EnableTrig | AlterTableType::DisableTrig => {
            let Some(name) = &n.name else {
                return "/* unsupported: TRIGGER command without name */".to_string();
            };
            format!(
                "{} TRIGGER {}",
                if n.subtype == AlterTableType::EnableTrig {
                    "ENABLE"
                } else {
                    "DISABLE"
                },
                ident(name, IdentCtx::Column)
            )
        }
        AlterTableType::EnableAlwaysTrig | AlterTableType::EnableReplicaTrig => {
            let Some(name) = &n.name else {
                return "/* unsupported: TRIGGER command without name */".to_string();
            };
            format!(
                "ENABLE {} TRIGGER {}",
                if n.subtype == AlterTableType::EnableAlwaysTrig {
                    "ALWAYS"
                } else {
                    "REPLICA"
                },
                ident(name, IdentCtx::Column)
            )
        }
        AlterTableType::EnableTrigAll => "ENABLE TRIGGER ALL".to_string(),
        AlterTableType::EnableTrigUser => "ENABLE TRIGGER USER".to_string(),
        AlterTableType::DisableTrigAll => "DISABLE TRIGGER ALL".to_string(),
        AlterTableType::DisableTrigUser => "DISABLE TRIGGER USER".to_string(),
        AlterTableType::EnableRule | AlterTableType::DisableRule => {
            let Some(name) = &n.name else {
                return "/* unsupported: RULE command without name */".to_string();
            };
            format!(
                "{} RULE {}",
                if n.subtype == AlterTableType::EnableRule {
                    "ENABLE"
                } else {
                    "DISABLE"
                },
                ident(name, IdentCtx::Column)
            )
        }
        AlterTableType::EnableAlwaysRule | AlterTableType::EnableReplicaRule => {
            let Some(name) = &n.name else {
                return "/* unsupported: RULE command without name */".to_string();
            };
            format!(
                "ENABLE {} RULE {}",
                if n.subtype == AlterTableType::EnableAlwaysRule {
                    "ALWAYS"
                } else {
                    "REPLICA"
                },
                ident(name, IdentCtx::Column)
            )
        }
        AlterTableType::EnableRowSecurity => "ENABLE ROW LEVEL SECURITY".to_string(),
        AlterTableType::DisableRowSecurity => "DISABLE ROW LEVEL SECURITY".to_string(),
        AlterTableType::ForceRowSecurity => "FORCE ROW LEVEL SECURITY".to_string(),
        AlterTableType::NoForceRowSecurity => "NO FORCE ROW LEVEL SECURITY".to_string(),
        // ---- 第三十二片：剩余 25 个 alter_table_cmd 臂 -------------------
        AlterTableType::SetStatistics => {
            let def_sql = expr_sql(&n.def);
            if let Some(name) = &n.name {
                format!(
                    "ALTER COLUMN {} SET STATISTICS {}",
                    ident(name, IdentCtx::Column),
                    def_sql
                )
            } else if n.num != 0 {
                format!("ALTER COLUMN {} SET STATISTICS {}", n.num, def_sql)
            } else {
                "/* unsupported: SET STATISTICS without column */".to_string()
            }
        }
        AlterTableType::SetOptions => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET options without column */".to_string();
            };
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: SET options payload */".to_string();
            };
            format!(
                "ALTER COLUMN {} SET ({})",
                ident(name, IdentCtx::Column),
                def_elem_assign_list_sql(opts)
            )
        }
        AlterTableType::ResetOptions => {
            let Some(name) = &n.name else {
                return "/* unsupported: RESET options without column */".to_string();
            };
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: RESET options payload */".to_string();
            };
            format!(
                "ALTER COLUMN {} RESET ({})",
                ident(name, IdentCtx::Column),
                def_elem_assign_list_sql(opts)
            )
        }
        AlterTableType::SetCompression => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET COMPRESSION without column */".to_string();
            };
            let Node::String(mode) = n.def.as_ref() else {
                return "/* unsupported: SET COMPRESSION without mode */".to_string();
            };
            format!(
                "ALTER COLUMN {} SET COMPRESSION {}",
                ident(name, IdentCtx::Column),
                ident(mode, IdentCtx::Column)
            )
        }
        AlterTableType::AddIdentity => {
            let Some(name) = &n.name else {
                return "/* unsupported: ADD IDENTITY without column */".to_string();
            };
            let Node::Constraint(c) = n.def.as_ref() else {
                return "/* unsupported: ADD IDENTITY without constraint */".to_string();
            };
            if c.contype != ConstrType::Identity {
                return "/* unsupported: ADD IDENTITY constraint shape */".to_string();
            }
            let when = match c.generated_when {
                ATTRIBUTE_IDENTITY_ALWAYS => "ALWAYS",
                ATTRIBUTE_IDENTITY_BY_DEFAULT => "BY DEFAULT",
                _ => return "/* unsupported: ADD IDENTITY generated_when */".to_string(),
            };
            format!(
                "ALTER COLUMN {} ADD GENERATED {} AS IDENTITY{}",
                ident(name, IdentCtx::Column),
                when,
                identity_options_sql(&c.options)
            )
        }
        AlterTableType::DropIdentity => {
            let Some(name) = &n.name else {
                return "/* unsupported: DROP IDENTITY without column */".to_string();
            };
            let mut out = format!(
                "ALTER COLUMN {} DROP IDENTITY",
                ident(name, IdentCtx::Column)
            );
            if n.missing_ok {
                out.push_str(" IF EXISTS");
            }
            out
        }
        AlterTableType::AlterColumnGenericOptions => {
            let Some(name) = &n.name else {
                return "/* unsupported: column OPTIONS without column */".to_string();
            };
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: column OPTIONS payload */".to_string();
            };
            let Some(opts_sql) = generic_options_sql(opts) else {
                return "/* unsupported: column OPTIONS shape */".to_string();
            };
            if opts_sql.is_empty() {
                return "/* unsupported: column OPTIONS empty */".to_string();
            }
            format!("ALTER COLUMN {} {}", ident(name, IdentCtx::Column), opts_sql)
        }
        AlterTableType::AlterConstraint => {
            let Node::Constraint(c) = n.def.as_ref() else {
                return "/* unsupported: ALTER CONSTRAINT without constraint */".to_string();
            };
            if c.contype != ConstrType::Foreign {
                return "/* unsupported: ALTER CONSTRAINT contype */".to_string();
            }
            let Some(name) = &c.conname else {
                return "/* unsupported: ALTER CONSTRAINT without name */".to_string();
            };
            let mut out = format!("ALTER CONSTRAINT {}", ident(name, IdentCtx::Column));
            append_deferrable(&mut out, c);
            out
        }
        AlterTableType::DropOids => "SET WITHOUT OIDS".to_string(),
        AlterTableType::ClusterOn => {
            let Some(name) = &n.name else {
                return "/* unsupported: CLUSTER ON without name */".to_string();
            };
            format!("CLUSTER ON {}", ident(name, IdentCtx::Column))
        }
        AlterTableType::DropCluster => "SET WITHOUT CLUSTER".to_string(),
        AlterTableType::SetLogged => "SET LOGGED".to_string(),
        AlterTableType::SetUnLogged => "SET UNLOGGED".to_string(),
        AlterTableType::AddInherit => {
            let Node::RangeVar(rv) = n.def.as_ref() else {
                return "/* unsupported: INHERIT without parent */".to_string();
            };
            if rv.alias.is_some() {
                return "/* unsupported: INHERIT parent alias */".to_string();
            }
            format!("INHERIT {}", rel_name_sql(rv))
        }
        AlterTableType::DropInherit => {
            let Node::RangeVar(rv) = n.def.as_ref() else {
                return "/* unsupported: NO INHERIT without parent */".to_string();
            };
            if rv.alias.is_some() {
                return "/* unsupported: NO INHERIT parent alias */".to_string();
            }
            format!("NO INHERIT {}", rel_name_sql(rv))
        }
        AlterTableType::AddOf => {
            let Node::TypeName(tn) = n.def.as_ref() else {
                return "/* unsupported: OF without type */".to_string();
            };
            format!("OF {}", type_sql(tn))
        }
        AlterTableType::DropOf => "NOT OF".to_string(),
        AlterTableType::ChangeOwner => {
            let Node::RoleSpec(role) = n.newowner.as_ref() else {
                return "/* unsupported: OWNER TO without role */".to_string();
            };
            format!("OWNER TO {}", role_spec_sql(role))
        }
        AlterTableType::SetAccessMethod => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET ACCESS METHOD without name */".to_string();
            };
            format!("SET ACCESS METHOD {}", ident(name, IdentCtx::Column))
        }
        AlterTableType::SetTableSpace => {
            let Some(name) = &n.name else {
                return "/* unsupported: SET TABLESPACE without name */".to_string();
            };
            format!("SET TABLESPACE {}", ident(name, IdentCtx::Column))
        }
        AlterTableType::SetRelOptions => {
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: SET reloptions payload */".to_string();
            };
            if opts.is_empty() {
                return "/* unsupported: SET reloptions empty */".to_string();
            }
            format!("SET ({})", def_elem_assign_list_sql(opts))
        }
        AlterTableType::ResetRelOptions => {
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: RESET reloptions payload */".to_string();
            };
            if opts.is_empty() {
                return "/* unsupported: RESET reloptions empty */".to_string();
            }
            format!("RESET ({})", def_elem_assign_list_sql(opts))
        }
        AlterTableType::GenericOptions => {
            let Node::List(opts) = n.def.as_ref() else {
                return "/* unsupported: generic options payload */".to_string();
            };
            let Some(opts_sql) = generic_options_sql(opts) else {
                return "/* unsupported: generic options shape */".to_string();
            };
            if opts_sql.is_empty() {
                return "/* unsupported: generic options empty */".to_string();
            }
            opts_sql
        }
        // AT_SetIdentity 由 alter_cmd_sql 开头的专用分支处理（还原
        // ALTER COLUMN … 选项串）；走到这里说明分支漏配。
        AlterTableType::SetIdentity => "/* unsupported: SET IDENTITY path */".to_string(),
    }
}

/// `CREATE [OR REPLACE] VIEW [rel] [(col, …)] [`WITH (opts)`] AS <query>
/// [`WITH [LOCAL] CHECK OPTION`]`。
fn view_sql(n: &ViewStmt) -> String {
    let check_option = match n.with_check_option {
        NO_CHECK_OPTION => "",
        LOCAL_CHECK_OPTION => " WITH LOCAL CHECK OPTION",
        CASCADED_CHECK_OPTION => " WITH CHECK OPTION",
        _ => return "/* unsupported: ViewStmt check option */".to_string(),
    };
    if n.view.alias.is_some() {
        return "/* unsupported: VIEW target */".to_string();
    }
    if n.query.is_empty() {
        return "/* unsupported: VIEW without query */".to_string();
    }
    let persistence_prefix = match n.view.relpersistence {
        'p' => "",
        't' => "TEMP ",
        'u' => "UNLOGGED ",
        _ => return "/* unsupported: VIEW target */".to_string(),
    };
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    if n.recursive {
        // RECURSIVE 视图：query 是 `makeRecursiveViewSelect` 的合成
        // `WITH RECURSIVE … SELECT …`；canonical 还原成 `CREATE RECURSIVE
        // VIEW … AS <原查询>`（从合成 CTE 抽回 ctequery），形状不符即
        // unsupported（不渲染合成文本——reparse 的位置无法同构）。
        let Some(query) = recursive_view_body(&n.query) else {
            return "/* unsupported: RECURSIVE VIEW shape */".to_string();
        };
        out.push_str(persistence_prefix);
        out.push_str("RECURSIVE VIEW ");
        out.push_str(&rel_name_sql(&n.view));
        if !n.aliases.is_empty() {
            let Some(aliases) = column_name_list_sql(&n.aliases) else {
                return "/* unsupported: VIEW aliases */".to_string();
            };
            out.push_str(" (");
            out.push_str(&aliases);
            out.push(')');
        }
        if !n.options.is_empty() {
            out.push_str(" WITH (");
            out.push_str(&def_elem_assign_list_sql(&n.options));
            out.push(')');
        }
        out.push_str(" AS ");
        out.push_str(&stmt_sql(query));
        out.push_str(check_option);
        return out;
    }
    out.push_str(persistence_prefix);
    out.push_str("VIEW ");
    out.push_str(&rel_name_sql(&n.view));
    if !n.aliases.is_empty() {
        let Some(aliases) = column_name_list_sql(&n.aliases) else {
            return "/* unsupported: VIEW aliases */".to_string();
        };
        out.push_str(" (");
        out.push_str(&aliases);
        out.push(')');
    }
    if !n.options.is_empty() {
        out.push_str(" WITH (");
        out.push_str(&def_elem_assign_list_sql(&n.options));
        out.push(')');
    }
    out.push_str(" AS ");
    out.push_str(&stmt_sql(&n.query));
    out.push_str(check_option);
    out
}

/// 从 `makeRecursiveViewSelect` 合成形态抽回视图定义体
/// （`WITH RECURSIVE v AS body SELECT …` 的 `body`）；形状不符返回 `None`。
fn recursive_view_body(query: &Node) -> Option<&Node> {
    let Node::SelectStmt(s) = query else {
        return None;
    };
    let Node::WithClause(w) = s.with_clause.as_ref() else {
        return None;
    };
    if !w.recursive || w.ctes.len() != 1 {
        return None;
    }
    let Node::CommonTableExpr(cte) = &w.ctes[0] else {
        return None;
    };
    Some(&cte.ctequery)
}

/// `CREATE TABLE [IF NOT EXISTS] rel [(col, …)] AS <query> [WITH NO DATA]`
/// 与 `CREATE [UNLOGGED] MATERIALIZED VIEW [IF NOT EXISTS] rel [(col, …)]
/// [USING am] [TABLESPACE ts] AS <query> [WITH NO DATA]`（第二十三片；
/// 上游两者同为 `CreateTableAsStmt`，`objtype` 区分）。
fn create_table_as_sql(n: &CreateTableAsStmt) -> String {
    if n.is_select_into || (n.objtype != ObjectType::Table && n.objtype != ObjectType::MatView) {
        return "/* unsupported: CreateTableAsStmt shape */".to_string();
    }
    let is_matview = n.objtype == ObjectType::MatView;
    let Node::IntoClause(into) = n.into.as_ref() else {
        return "/* unsupported: CreateTableAsStmt without IntoClause */".to_string();
    };
    let IntoClause {
        rel,
        col_names,
        access_method,
        options,
        on_commit,
        table_space_name,
        view_query,
        skip_data,
    } = into.as_ref();
    if *on_commit != OnCommitAction::Noop || !view_query.is_empty() {
        return "/* unsupported: IntoClause clauses */".to_string();
    }
    // CTAS 支持 OptTemp 的 TEMP/UNLOGGED/永久；MatView 的 UNLOGGED
    // （OptNoLog）是既有语法面。
    if rel.alias.is_some() {
        return "/* unsupported: CREATE TABLE AS target */".to_string();
    }
    if n.query.is_empty() {
        return "/* unsupported: CREATE TABLE AS without query */".to_string();
    }
    let mut out = String::from("CREATE ");
    if is_matview {
        match rel.relpersistence {
            'p' => {}
            'u' => out.push_str("UNLOGGED "),
            _ => return "/* unsupported: MATERIALIZED VIEW persistence */".to_string(),
        }
        out.push_str("MATERIALIZED VIEW ");
    } else {
        match rel.relpersistence {
            'p' => {}
            't' => out.push_str("TEMP "),
            'u' => out.push_str("UNLOGGED "),
            _ => return "/* unsupported: CREATE TABLE AS target */".to_string(),
        }
        out.push_str("TABLE ");
    }
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&rel_name_sql(rel));
    if !col_names.is_empty() {
        let Some(cols) = column_name_list_sql(col_names) else {
            return "/* unsupported: CREATE TABLE AS columns */".to_string();
        };
        out.push_str(" (");
        out.push_str(&cols);
        out.push(')');
    }
    if is_matview {
        if let Some(am) = access_method {
            out.push_str(" USING ");
            out.push_str(&ident(am, IdentCtx::Column));
        }
        if !options.is_empty() {
            out.push_str(" WITH (");
            out.push_str(&def_elem_assign_list_sql(options));
            out.push(')');
        }
        if let Some(tsp) = table_space_name {
            out.push_str(" TABLESPACE ");
            out.push_str(&ident(tsp, IdentCtx::Column));
        }
    } else {
        if access_method.is_some() || table_space_name.is_some() {
            return "/* unsupported: IntoClause clauses */".to_string();
        }
        if !options.is_empty() {
            out.push_str(" WITH (");
            out.push_str(&def_elem_assign_list_sql(options));
            out.push(')');
        }
    }
    out.push_str(" AS ");
    out.push_str(&stmt_sql(&n.query));
    if *skip_data {
        out.push_str(" WITH NO DATA");
    }
    out
}

/// `ALTER … RENAME TO` 全对象族（片 21/26/27 既有关系/触发器/角色面 +
/// 第三十片 37 桩臂全译）。字段分工见 [`RenameStmt`]：关系形态走
/// `relation`（+`subname` 为列/约束旧名），宿主对象（TRIGGER/POLICY/RULE）
/// 走 `relation`+`subname`，非关系对象走 `object`（`Node::String` 单名 /
/// `Node::List` 限定名或 lcons / `Node::ObjectWithArgs` 签名），
/// DATABASE/SCHEMA/TABLESPACE/ROLE 走 `subname`（上游同）。
fn rename_sql(n: &RenameStmt) -> String {
    // ---- object 承载形态（签名 / any_name / 单名 / lcons）----
    if !matches!(n.object.as_ref(), Node::Empty) {
        // `ALTER DOMAIN any_name RENAME CONSTRAINT old TO new`：object =
        // 域名限定名列表，subname = 旧约束名。
        if n.rename_type == ObjectType::DomConstraint {
            let Node::List(names) = n.object.as_ref() else {
                return "/* unsupported: RENAME DOMAIN CONSTRAINT shape */".to_string();
            };
            let Some(dom) = name_list_sql(names) else {
                return "/* unsupported: RENAME DOMAIN CONSTRAINT name */".to_string();
            };
            let Some(old) = &n.subname else {
                return "/* unsupported: RENAME DOMAIN CONSTRAINT without name */".to_string();
            };
            let mut out = format!("ALTER DOMAIN {dom} RENAME CONSTRAINT ");
            out.push_str(&ident(old, IdentCtx::Column));
            out.push_str(" TO ");
            out.push_str(&ident(&n.newname, IdentCtx::Column));
            return out;
        }
        let keyword = match n.rename_type {
            // 签名形态（ObjectWithArgs）。
            ObjectType::Aggregate => "AGGREGATE",
            ObjectType::Function => "FUNCTION",
            ObjectType::Procedure => "PROCEDURE",
            ObjectType::Routine => "ROUTINE",
            ObjectType::Operator => "OPERATOR",
            // any_name 形态。
            ObjectType::Collation => "COLLATION",
            ObjectType::Conversion => "CONVERSION",
            ObjectType::Domain => "DOMAIN",
            ObjectType::StatisticExt => "STATISTICS",
            ObjectType::TsParser => "TEXT SEARCH PARSER",
            ObjectType::TsDictionary => "TEXT SEARCH DICTIONARY",
            ObjectType::TsTemplate => "TEXT SEARCH TEMPLATE",
            ObjectType::TsConfiguration => "TEXT SEARCH CONFIGURATION",
            ObjectType::Type => "TYPE",
            // 单名字符串形态（makeString）。
            ObjectType::Fdw => "FOREIGN DATA WRAPPER",
            ObjectType::Language => "LANGUAGE",
            ObjectType::Publication => "PUBLICATION",
            ObjectType::ForeignServer => "SERVER",
            ObjectType::Subscription => "SUBSCRIPTION",
            ObjectType::EventTrigger => "EVENT TRIGGER",
            // lcons 形态（access method 名前插）。
            ObjectType::OpClass => "OPERATOR CLASS",
            ObjectType::OpFamily => "OPERATOR FAMILY",
            _ => return "/* unsupported: RenameStmt object type */".to_string(),
        };
        let target = match n.object.as_ref() {
            Node::ObjectWithArgs(owa) => {
                let sig = match n.rename_type {
                    ObjectType::Aggregate => aggr_with_argtypes_sql(owa),
                    ObjectType::Operator => oper_with_argtypes_sql(owa),
                    _ => func_with_argtypes_sql(owa),
                };
                let Some(sig) = sig else {
                    return "/* unsupported: RenameStmt signature */".to_string();
                };
                sig
            }
            Node::List(parts) => {
                // lcons（[am, …name]）渲染 `<name> USING <am>`；普通 any_name
                // 渲染点分名。
                let [Node::String(am), rest @ ..] = parts.as_slice() else {
                    return "/* unsupported: RenameStmt object name */".to_string();
                };
                if matches!(
                    n.rename_type,
                    ObjectType::OpClass | ObjectType::OpFamily
                ) {
                    let Some(name) = name_list_sql(rest) else {
                        return "/* unsupported: RenameStmt object name */".to_string();
                    };
                    format!("{name} USING {}", ident(am, IdentCtx::Column))
                } else {
                    // any_name 首位不是 am——整列表都是名字段。
                    let Some(name) = name_list_sql(parts) else {
                        return "/* unsupported: RenameStmt object name */".to_string();
                    };
                    name
                }
            }
            Node::String(s) => ident(s, IdentCtx::Column),
            _ => return "/* unsupported: RenameStmt object shape */".to_string(),
        };
        return format!("ALTER {keyword} {target} RENAME TO {}", ident(&n.newname, IdentCtx::Column));
    }
    // ---- 宿主对象形态（relation + subname）：TRIGGER/POLICY/RULE ----
    // （第二十六片 TRIGGER 既有面；第三十片并入同形的 POLICY/RULE——书写
    // 顺序与 ALTER TABLE … RENAME 不同：先子对象名再 ON 表。）
    if matches!(
        n.rename_type,
        ObjectType::Trigger | ObjectType::Policy | ObjectType::Rule
    ) {
        if n.relation_type != ObjectType::Unknown {
            return "/* unsupported: RENAME host-object shape */".to_string();
        }
        let Some(old) = &n.subname else {
            return "/* unsupported: RENAME host-object without name */".to_string();
        };
        let keyword = match n.rename_type {
            ObjectType::Trigger => "TRIGGER",
            ObjectType::Policy => "POLICY",
            _ => "RULE",
        };
        let mut out = format!("ALTER {keyword} ");
        if n.missing_ok {
            out.push_str("IF EXISTS ");
        }
        out.push_str(&ident(old, IdentCtx::Column));
        out.push_str(" ON ");
        out.push_str(&rel_name_sql(&n.relation));
        out.push_str(" RENAME TO ");
        out.push_str(&ident(&n.newname, IdentCtx::Column));
        return out;
    }
    // ---- 裸名形态（subname 承载）：DATABASE/SCHEMA/TABLESPACE/ROLE ----
    if matches!(
        n.rename_type,
        ObjectType::Database | ObjectType::Schema | ObjectType::Tablespace | ObjectType::Role
    ) {
        if !n.relation.relname.is_empty() || n.relation_type != ObjectType::Unknown {
            return "/* unsupported: RENAME bare-name shape */".to_string();
        }
        let Some(old) = &n.subname else {
            return "/* unsupported: RENAME bare-name without name */".to_string();
        };
        // 片 27 canonical：ROLE|USER|GROUP 三形态同 AST → 取 `ALTER ROLE`。
        let keyword = match n.rename_type {
            ObjectType::Database => "DATABASE",
            ObjectType::Schema => "SCHEMA",
            ObjectType::Tablespace => "TABLESPACE",
            _ => "ROLE",
        };
        let mut out = format!("ALTER {keyword} ");
        out.push_str(&ident(old, IdentCtx::Column));
        out.push_str(" RENAME TO ");
        out.push_str(&ident(&n.newname, IdentCtx::Column));
        return out;
    }
    // ---- 第三十片：ALTER TYPE any_name RENAME ATTRIBUTE old TO new ----
    if n.rename_type == ObjectType::Attribute {
        if n.relation_type != ObjectType::Type {
            return "/* unsupported: RENAME ATTRIBUTE shape */".to_string();
        }
        let Some(old) = &n.subname else {
            return "/* unsupported: RENAME ATTRIBUTE without name */".to_string();
        };
        let mut out = String::from("ALTER TYPE ");
        out.push_str(&rel_name_sql(&n.relation));
        out.push_str(" RENAME ATTRIBUTE ");
        out.push_str(&ident(old, IdentCtx::Column));
        out.push_str(" TO ");
        out.push_str(&ident(&n.newname, IdentCtx::Column));
        if n.behavior == DropBehavior::Cascade {
            out.push_str(" CASCADE");
        }
        return out;
    }
    // ---- 关系形态（relation [+ subname]）----
    if n.relation.alias.is_some() || n.relation.relpersistence != 'p' {
        return "/* unsupported: RENAME target */".to_string();
    }
    let mut out = match n.rename_type {
        ObjectType::Table => {
            if n.subname.is_some() || n.relation_type != ObjectType::Table {
                return "/* unsupported: RENAME TABLE shape */".to_string();
            }
            String::from("ALTER TABLE ")
        }
        ObjectType::View => {
            if n.subname.is_some() || n.relation_type != ObjectType::View {
                return "/* unsupported: RENAME VIEW shape */".to_string();
            }
            String::from("ALTER VIEW ")
        }
        ObjectType::Column => match n.relation_type {
            ObjectType::Table => String::from("ALTER TABLE "),
            ObjectType::View => String::from("ALTER VIEW "),
            // 第三十片：MATVIEW / FOREIGN TABLE 的列重命名并入。
            ObjectType::MatView => String::from("ALTER MATERIALIZED VIEW "),
            ObjectType::ForeignTable => String::from("ALTER FOREIGN TABLE "),
            _ => return "/* unsupported: RENAME COLUMN target */".to_string(),
        },
        ObjectType::TabConstraint => {
            if n.relation_type != ObjectType::Unknown {
                return "/* unsupported: RENAME CONSTRAINT shape */".to_string();
            }
            String::from("ALTER TABLE ")
        }
        // 第二十一片：`ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW} RENAME TO`。
        ObjectType::Index => {
            if n.subname.is_some() || n.relation_type != ObjectType::Index {
                return "/* unsupported: RENAME INDEX shape */".to_string();
            }
            String::from("ALTER INDEX ")
        }
        ObjectType::Sequence => {
            if n.subname.is_some() || n.relation_type != ObjectType::Sequence {
                return "/* unsupported: RENAME SEQUENCE shape */".to_string();
            }
            String::from("ALTER SEQUENCE ")
        }
        ObjectType::MatView => {
            if n.subname.is_some() || n.relation_type != ObjectType::MatView {
                return "/* unsupported: RENAME MATERIALIZED VIEW shape */".to_string();
            }
            String::from("ALTER MATERIALIZED VIEW ")
        }
        // 第三十片：`ALTER FOREIGN TABLE [IF EXISTS] rel RENAME TO`。
        ObjectType::ForeignTable => {
            if n.subname.is_some() || n.relation_type != ObjectType::ForeignTable {
                return "/* unsupported: RENAME FOREIGN TABLE shape */".to_string();
            }
            String::from("ALTER FOREIGN TABLE ")
        }
        _ => return "/* unsupported: RenameStmt object type */".to_string(),
    };
    if n.missing_ok {
        out.push_str("IF EXISTS ");
    }
    out.push_str(&rel_name_sql(&n.relation));
    match n.rename_type {
        ObjectType::Column => {
            let Some(old) = &n.subname else {
                return "/* unsupported: RENAME COLUMN without name */".to_string();
            };
            out.push_str(" RENAME COLUMN ");
            out.push_str(&ident(old, IdentCtx::Column));
        }
        ObjectType::TabConstraint => {
            let Some(old) = &n.subname else {
                return "/* unsupported: RENAME CONSTRAINT without name */".to_string();
            };
            out.push_str(" RENAME CONSTRAINT ");
            out.push_str(&ident(old, IdentCtx::Column));
        }
        _ => out.push_str(" RENAME"),
    }
    out.push_str(" TO ");
    out.push_str(&ident(&n.newname, IdentCtx::Column));
    out
}

/// `ALTER … SET SCHEMA new` 全对象族（第三十片 27 臂全译）。字段分工同
/// [`rename_sql`]：关系形态走 `relation`，其余走 `object`。
fn alter_object_schema_sql(n: &AlterObjectSchemaStmt) -> String {
    let keyword = match n.object_type {
        // 关系形态（relation 承载，含 IF EXISTS）。
        ObjectType::Table => Some("TABLE"),
        ObjectType::Sequence => Some("SEQUENCE"),
        ObjectType::View => Some("VIEW"),
        ObjectType::MatView => Some("MATERIALIZED VIEW"),
        ObjectType::ForeignTable => Some("FOREIGN TABLE"),
        // 签名形态（ObjectWithArgs）。
        ObjectType::Aggregate => Some("AGGREGATE"),
        ObjectType::Function => Some("FUNCTION"),
        ObjectType::Operator => Some("OPERATOR"),
        ObjectType::Procedure => Some("PROCEDURE"),
        ObjectType::Routine => Some("ROUTINE"),
        // any_name 形态。
        ObjectType::Collation => Some("COLLATION"),
        ObjectType::Conversion => Some("CONVERSION"),
        ObjectType::Domain => Some("DOMAIN"),
        ObjectType::StatisticExt => Some("STATISTICS"),
        ObjectType::TsParser => Some("TEXT SEARCH PARSER"),
        ObjectType::TsDictionary => Some("TEXT SEARCH DICTIONARY"),
        ObjectType::TsTemplate => Some("TEXT SEARCH TEMPLATE"),
        ObjectType::TsConfiguration => Some("TEXT SEARCH CONFIGURATION"),
        ObjectType::Type => Some("TYPE"),
        // 单名字符串形态。
        ObjectType::Extension => Some("EXTENSION"),
        // lcons 形态。
        ObjectType::OpClass => Some("OPERATOR CLASS"),
        ObjectType::OpFamily => Some("OPERATOR FAMILY"),
        _ => None,
    }
    .unwrap_or_else(|| return "/* unsupported: AlterObjectSchemaStmt object type */".into());
    let relation_kind = matches!(
        n.object_type,
        ObjectType::Table
            | ObjectType::Sequence
            | ObjectType::View
            | ObjectType::MatView
            | ObjectType::ForeignTable
    );
    if relation_kind {
        if n.relation.alias.is_some() || !matches!(n.object.as_ref(), Node::Empty) {
            return "/* unsupported: AlterObjectSchemaStmt relation shape */".to_string();
        }
        let mut out = format!("ALTER {keyword} ");
        if n.missing_ok {
            out.push_str("IF EXISTS ");
        }
        out.push_str(&rel_name_sql(&n.relation));
        out.push_str(" SET SCHEMA ");
        out.push_str(&ident(&n.newschema, IdentCtx::Column));
        return out;
    }
    if n.missing_ok {
        return "/* unsupported: AlterObjectSchemaStmt missing_ok */".to_string();
    }
    let target = match n.object.as_ref() {
        Node::ObjectWithArgs(owa) => {
            let sig = match n.object_type {
                ObjectType::Aggregate => aggr_with_argtypes_sql(owa),
                ObjectType::Operator => oper_with_argtypes_sql(owa),
                _ => func_with_argtypes_sql(owa),
            };
            let Some(sig) = sig else {
                return "/* unsupported: AlterObjectSchemaStmt signature */".to_string();
            };
            sig
        }
        Node::List(parts) => {
            let [Node::String(am), rest @ ..] = parts.as_slice() else {
                return "/* unsupported: AlterObjectSchemaStmt object name */".to_string();
            };
            if matches!(n.object_type, ObjectType::OpClass | ObjectType::OpFamily) {
                let Some(name) = name_list_sql(rest) else {
                    return "/* unsupported: AlterObjectSchemaStmt object name */".to_string();
                };
                format!("{name} USING {}", ident(am, IdentCtx::Column))
            } else {
                let Some(name) = name_list_sql(parts) else {
                    return "/* unsupported: AlterObjectSchemaStmt object name */".to_string();
                };
                name
            }
        }
        Node::String(s) => ident(s, IdentCtx::Column),
        _ => return "/* unsupported: AlterObjectSchemaStmt object shape */".to_string(),
    };
    format!(
        "ALTER {keyword} {target} SET SCHEMA {}",
        ident(&n.newschema, IdentCtx::Column)
    )
}

/// `ALTER … OWNER TO role` 全对象族（第三十片 24 臂全译）。字段分工同
/// [`rename_sql`]；本族无 relation 形态（`ALTER TABLE … OWNER TO` 走
/// `AlterTableCmd`，不在本节点）。
fn alter_owner_sql(n: &AlterOwnerStmt) -> String {
    let keyword = match n.object_type {
        // 签名/大对象号形态（`<node>` 槽直取）。
        ObjectType::Aggregate => Some("AGGREGATE"),
        ObjectType::Function => Some("FUNCTION"),
        ObjectType::Operator => Some("OPERATOR"),
        ObjectType::Procedure => Some("PROCEDURE"),
        ObjectType::Routine => Some("ROUTINE"),
        ObjectType::LargeObject => Some("LARGE OBJECT"),
        // any_name 形态。
        ObjectType::Collation => Some("COLLATION"),
        ObjectType::Conversion => Some("CONVERSION"),
        ObjectType::Domain => Some("DOMAIN"),
        ObjectType::StatisticExt => Some("STATISTICS"),
        ObjectType::TsDictionary => Some("TEXT SEARCH DICTIONARY"),
        ObjectType::TsConfiguration => Some("TEXT SEARCH CONFIGURATION"),
        ObjectType::Type => Some("TYPE"),
        // 单名字符串形态。
        ObjectType::Database => Some("DATABASE"),
        ObjectType::Language => Some("LANGUAGE"),
        ObjectType::Publication => Some("PUBLICATION"),
        ObjectType::Schema => Some("SCHEMA"),
        ObjectType::ForeignServer => Some("SERVER"),
        ObjectType::Subscription => Some("SUBSCRIPTION"),
        ObjectType::Tablespace => Some("TABLESPACE"),
        ObjectType::EventTrigger => Some("EVENT TRIGGER"),
        ObjectType::Fdw => Some("FOREIGN DATA WRAPPER"),
        // lcons 形态。
        ObjectType::OpClass => Some("OPERATOR CLASS"),
        ObjectType::OpFamily => Some("OPERATOR FAMILY"),
        _ => None,
    }
    .unwrap_or_else(|| return "/* unsupported: AlterOwnerStmt object type */".into());
    let target = match n.object.as_ref() {
        Node::ObjectWithArgs(owa) => {
            let sig = match n.object_type {
                ObjectType::Aggregate => aggr_with_argtypes_sql(owa),
                ObjectType::Operator => oper_with_argtypes_sql(owa),
                _ => func_with_argtypes_sql(owa),
            };
            let Some(sig) = sig else {
                return "/* unsupported: AlterOwnerStmt signature */".to_string();
            };
            sig
        }
        Node::AConst(c) => {
            if n.object_type != ObjectType::LargeObject {
                return "/* unsupported: AlterOwnerStmt object shape */".to_string();
            }
            numeric_only_sql(c)
        }
        Node::List(parts) => {
            let [Node::String(am), rest @ ..] = parts.as_slice() else {
                return "/* unsupported: AlterOwnerStmt object name */".to_string();
            };
            if matches!(n.object_type, ObjectType::OpClass | ObjectType::OpFamily) {
                let Some(name) = name_list_sql(rest) else {
                    return "/* unsupported: AlterOwnerStmt object name */".to_string();
                };
                format!("{name} USING {}", ident(am, IdentCtx::Column))
            } else {
                let Some(name) = name_list_sql(parts) else {
                    return "/* unsupported: AlterOwnerStmt object name */".to_string();
                };
                name
            }
        }
        Node::String(s) => ident(s, IdentCtx::Column),
        _ => return "/* unsupported: AlterOwnerStmt object shape */".to_string(),
    };
    format!(
        "ALTER {keyword} {target} OWNER TO {}",
        role_spec_sql(&n.newowner)
    )
}

/// `target_list`：`ResTarget` 逗号列表（SELECT / RETURNING 共用）。
fn target_list_sql(items: &[Node]) -> String {
    let mut out = String::new();
    for (i, t) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&target_sql(t));
    }
    out
}

/// `WITH [RECURSIVE] cte, …`（`SelectStmt` / DML 共用）。
///
/// 单个 CTE：`name [(col, …)] AS [MATERIALIZED|NOT MATERIALIZED] (query)
/// [SEARCH …] [CYCLE …]`。CTE 体可为 SELECT / INSERT / UPDATE / DELETE
/// （`PreparableStmt`），走 [`stmt_sql`]；递归体（`WITH RECURSIVE` 下的
/// 集合运算 `SelectStmt`）与普通体同形，无需特殊处理。
fn with_clause_sql(node: &Node) -> String {
    let with = match node {
        Node::WithClause(w) => w.as_ref(),
        other => return unsupported(other),
    };
    let mut out = String::from(if with.recursive {
        "WITH RECURSIVE "
    } else {
        "WITH "
    });
    if with.ctes.is_empty() {
        return "/* unsupported: empty WITH */".to_string();
    }
    for (i, cte) in with.ctes.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&cte_sql(cte));
    }
    out
}

/// 单个 `CommonTableExpr`（见 [`with_clause_sql`]）。
fn cte_sql(node: &Node) -> String {
    let cte: &CommonTableExpr = match node {
        Node::CommonTableExpr(cte) => cte.as_ref(),
        other => return unsupported(other),
    };
    if cte.ctequery.is_empty() {
        return "/* unsupported: CTE without query */".to_string();
    }
    let mut out = ident(&cte.ctename, IdentCtx::Column);
    if !cte.aliascolnames.is_empty() {
        out.push_str(" (");
        for (i, col) in cte.aliascolnames.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match col {
                Node::String(s) => out.push_str(&ident(s, IdentCtx::Column)),
                _ => return "/* unsupported: CTE column list */".to_string(),
            }
        }
        out.push(')');
    }
    out.push_str(" AS ");
    match cte.ctematerialized {
        CTEMaterialize::Default => {}
        CTEMaterialize::Always => out.push_str("MATERIALIZED "),
        CTEMaterialize::Never => out.push_str("NOT MATERIALIZED "),
    }
    out.push('(');
    out.push_str(&stmt_sql(&cte.ctequery));
    out.push(')');
    if !cte.search_clause.is_empty() {
        match cte.search_clause.as_ref() {
            Node::CTESearchClause(s) => {
                out.push(' ');
                out.push_str(&cte_search_sql(s));
            }
            other => return unsupported(other),
        }
    }
    if !cte.cycle_clause.is_empty() {
        match cte.cycle_clause.as_ref() {
            Node::CTECycleClause(c) => {
                out.push(' ');
                out.push_str(&cte_cycle_sql(c));
            }
            other => return unsupported(other),
        }
    }
    out
}

/// `SEARCH [DEPTH|BREADTH] FIRST BY col, … SET seqcol`（第十七片）。
fn cte_search_sql(s: &CTESearchClause) -> String {
    let mut out = String::from("SEARCH ");
    out.push_str(if s.search_breadth_first {
        "BREADTH"
    } else {
        "DEPTH"
    });
    out.push_str(" FIRST BY ");
    for (i, col) in s.search_col_list.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match col {
            Node::String(name) => out.push_str(&ident(name, IdentCtx::Column)),
            _ => return "/* unsupported: CTE SEARCH column */".to_string(),
        }
    }
    out.push_str(" SET ");
    out.push_str(&ident(&s.search_seq_column, IdentCtx::Column));
    out
}

/// `CYCLE col, … SET mark [TO value DEFAULT default] USING path`（第十七片）。
///
/// 短形态（上游 `makeBoolAConst(true/false, -1)` 哨兵）还原为省略
/// `TO/DEFAULT` 的书写——长形态会引入真实 token 位置，改变 AST 的
/// `location`（与 `FETCH FIRST ROW ONLY` 的哨兵还原同口径）。
fn cte_cycle_sql(c: &CTECycleClause) -> String {
    let mut out = String::from("CYCLE ");
    for (i, col) in c.cycle_col_list.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match col {
            Node::String(name) => out.push_str(&ident(name, IdentCtx::Column)),
            _ => return "/* unsupported: CTE CYCLE column */".to_string(),
        }
    }
    out.push_str(" SET ");
    out.push_str(&ident(&c.cycle_mark_column, IdentCtx::Column));
    let shorthand = match (c.cycle_mark_value.as_ref(), c.cycle_mark_default.as_ref()) {
        (Node::AConst(v), Node::AConst(d)) => {
            v.bool == Some(true) && v.location == -1 && v.ival == 0 && v.sval.is_none() && !v.isnull
                && d.bool == Some(false) && d.location == -1 && d.ival == 0 && d.sval.is_none()
                && !d.isnull
        }
        _ => false,
    };
    if !shorthand {
        out.push_str(" TO ");
        out.push_str(&expr_sql(&c.cycle_mark_value));
        out.push_str(" DEFAULT ");
        out.push_str(&expr_sql(&c.cycle_mark_default));
    }
    out.push_str(" USING ");
    out.push_str(&ident(&c.cycle_path_column, IdentCtx::Column));
    out
}

fn select_sql(sel: &SelectStmt) -> String {
    let body = select_body_sql(sel);
    if sel.with_clause.is_empty() {
        body
    } else {
        format!("{} {}", with_clause_sql(&sel.with_clause), body)
    }
}

/// `SelectStmt` 主体（不含 `WITH` 前缀）。
fn select_body_sql(sel: &SelectStmt) -> String {
    if sel.op != SetOperation::None {
        return setop_sql(sel);
    }
    if !sel.values_lists.is_empty() {
        return values_sql(sel);
    }
    // `TABLE t`（上游合成目标列 `*` 的 location 恒为 -1，第十九片）；依据该
    // 哨兵还原 `TABLE` 书写形态——普通 `SELECT *` 的目标列携带真实位置。
    if is_table_statement(sel) {
        let mut out = format!("TABLE {}", from_item_sql(&sel.from_clause[0]));
        out.push_str(&select_tail_sql(sel));
        return out;
    }
    let mut out = String::from("SELECT");
    out.push_str(&distinct_sql(sel));
    if !sel.target_list.is_empty() {
        out.push(' ');
        for (i, t) in sel.target_list.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&target_sql(t));
        }
    }
    if !sel.into_clause.is_empty() {
        out.push(' ');
        out.push_str(&into_clause_sql(&sel.into_clause));
    }
    if !sel.from_clause.is_empty() {
        out.push_str(" FROM ");
        for (i, t) in sel.from_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&from_item_sql(t));
        }
    }
    if !sel.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&sel.where_clause));
    }
    if !sel.group_clause.is_empty() {
        out.push_str(" GROUP BY ");
        if sel.group_distinct {
            out.push_str("DISTINCT ");
        }
        for (i, e) in sel.group_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(e));
        }
    }
    if !sel.having_clause.is_empty() {
        out.push_str(" HAVING ");
        out.push_str(&expr_sql(&sel.having_clause));
    }
    if !sel.window_clause.is_empty() {
        out.push_str(" WINDOW ");
        for (i, w) in sel.window_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&window_definition_sql(w));
        }
    }
    out.push_str(&select_tail_sql(sel));
    out
}

/// 叶子 `SelectStmt` 与集合运算节点共享的尾部子句：`ORDER BY` + `LIMIT`/`OFFSET`，
/// 以及“未建模子句非空”的显式标记。`insertSelectOptions` 会把 ORDER BY/LIMIT
/// 挂到整个 `SelectStmt`（含集合运算节点）上，因此两侧复用同一渲染。
/// `VALUES (…), (…)`（`SelectStmt.values_lists`；`INSERT … VALUES` 复用）。
///
/// 每行是上游 `List *` 的镜像 `Node::List`；尾部 `ORDER BY`/`LIMIT` 与普通
/// SELECT 共用 [`select_tail_sql`]。正常解析路径上 `target_list`/`from_clause`
/// 等为空；若手工填入则显式标记，避免静默丢弃。
fn values_sql(sel: &SelectStmt) -> String {
    let mut out = String::from("VALUES ");
    for (i, row) in sel.values_lists.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::List(items) = row else {
            return "/* unsupported: VALUES row */".to_string();
        };
        out.push('(');
        for (j, item) in items.iter().enumerate() {
            if j > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(item));
        }
        out.push(')');
    }
    out.push_str(&select_tail_sql(sel));
    if !sel.target_list.is_empty()
        || !sel.from_clause.is_empty()
        || !sel.where_clause.is_empty()
        || !sel.distinct_clause.is_empty()
        || !sel.group_clause.is_empty()
        || !sel.having_clause.is_empty()
        || !sel.window_clause.is_empty()
    {
        out.push_str(" /* unsupported: VALUES with SELECT clauses */");
    }
    out
}

fn select_tail_sql(sel: &SelectStmt) -> String {
    let mut out = String::new();
    if !sel.sort_clause.is_empty() {
        out.push_str(" ORDER BY ");
        for (i, s) in sel.sort_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&sortby_sql(s));
        }
    }
    out.push_str(&limit_sql(sel));
    // 锁定子句（第十九片）：`FOR … [OF …] [NOWAIT|SKIP LOCKED]`，渲染在
    // ORDER BY/LIMIT 之后（上游 `select_clause … select_limit opt_for_locking_clause`
    // 允许该书写顺序，AST 不记录书写顺序）。
    for lock in &sel.locking_clause {
        out.push(' ');
        out.push_str(&locking_clause_sql(lock));
    }
    // 未直译/未建模的子句在 AST 里是默认值；若有人手工填入则显式标记，
    // 避免 unparse 静默丢掉子句。
    if sel.group_distinct && sel.group_clause.is_empty() {
        out.push_str(" /* unsupported: select clauses */");
    }
    out
}

/// `TABLE t` 判定：上游 `simple_select: TABLE relation_expr` 合成的目标列是
/// `ResTarget{val: ColumnRef{fields: [A_Star], location: -1}, location: -1}`
/// （见账本 §4.18），普通 `SELECT *` 携带真实位置，不会误判。
fn is_table_statement(sel: &SelectStmt) -> bool {
    if sel.from_clause.len() != 1 || sel.target_list.len() != 1 {
        return false;
    }
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        return false;
    };
    rt.name.is_none()
        && rt.indirection.is_empty()
        && rt.location == -1
        && matches!(
            rt.val.as_ref(),
            Node::ColumnRef(cr)
                if cr.fields.len() == 1
                    && matches!(&cr.fields[0], Node::AStar)
                    && cr.location == -1
        )
}

/// `IntoClause` → `INTO [TEMP|UNLOGGED|TABLE] <rel>`（SELECT INTO，第十九片）。
///
/// canonical 口径：`'p'`（PERMANENT）不带关键字（`INTO newtbl` 与
/// `INTO TABLE newtbl` 的 AST 同形）；`'t'`（TEMP）渲染 `TEMP`；
/// `'u'`（UNLOGGED）渲染 `UNLOGGED`；其余 persistence 值标记 unsupported。
/// `colNames` / `options` / `tableSpaceName` / `viewQuery` / `skipData` /
/// 非 Noop 的 `onCommit` 非默认时显式标记。
fn into_clause_sql(node: &Node) -> String {
    let Node::IntoClause(into) = node else {
        return format!("INTO {}", unsupported(node));
    };
    let mut out = String::from("INTO ");
    match into.rel.relpersistence {
        'p' => {}
        't' => out.push_str("TEMP "),
        'u' => out.push_str("UNLOGGED "),
        _ => return format!("INTO /* unsupported: relpersistence */ {}", rel_name_sql(&into.rel)),
    }
    out.push_str(&rel_name_sql(&into.rel));
    let extra = !into.col_names.is_empty()
        || !into.options.is_empty()
        || into.table_space_name.is_some()
        || !into.view_query.is_empty()
        || into.skip_data
        || into.on_commit != OnCommitAction::Noop
        || into.rel.alias.is_some();
    if extra {
        out.push_str(" /* unsupported: IntoClause extras */");
    }
    out
}

/// `LockingClause` → `FOR <strength> [OF r1, r2] [NOWAIT|SKIP LOCKED]`（第十九片）。
///
/// canonical 省略缺省 `LockWaitBlock`；`OF` 列表元素必须是 `RangeVar`。
fn locking_clause_sql(node: &Node) -> String {
    let Node::LockingClause(lock) = node else {
        return unsupported(node);
    };
    let mut out = match lock.strength {
        LockClauseStrength::ForUpdate => String::from("FOR UPDATE"),
        LockClauseStrength::ForNoKeyUpdate => String::from("FOR NO KEY UPDATE"),
        LockClauseStrength::ForShare => String::from("FOR SHARE"),
        LockClauseStrength::ForKeyShare => String::from("FOR KEY SHARE"),
        LockClauseStrength::None => {
            return "/* unsupported: LCS_NONE locking clause */".to_string();
        }
    };
    if !lock.locked_rels.is_empty() {
        out.push_str(" OF ");
        for (i, rel) in lock.locked_rels.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match rel {
                Node::RangeVar(rv) => out.push_str(&rangevar_sql(rv)),
                other => {
                    out.push_str(&unsupported(other));
                }
            }
        }
    }
    match lock.wait_policy {
        LockWaitPolicy::Block => {}
        LockWaitPolicy::Skip => out.push_str(" SKIP LOCKED"),
        LockWaitPolicy::Error => out.push_str(" NOWAIT"),
    }
    out
}

/// `RangeFunction` → SQL（第十九片）。
///
/// - `FROM f(args) [WITH ORDINALITY] [AS alias] [(coldefs)]`（非 ROWS FROM；
///   `LATERAL` 前缀按 `lateral` 还原）；
/// - `ROWS FROM (f1 [AS (c t, …)], f2 […]) [WITH ORDINALITY] [AS alias] [(coldefs)]`；
/// - 每个函数元素是上游 `(funcexpr, coldeflist)` 二元 List 的镜像
///   `Node::List`；整体列定义表渲染在别名之后（`(c type, …)`，元素为
///   `Node::ColumnDef`）。
fn rangefunction_sql(rf: &RangeFunction) -> String {
    let mut out = String::new();
    if rf.lateral {
        out.push_str("LATERAL ");
    }
    if rf.is_rowsfrom {
        out.push_str("ROWS FROM (");
        for (i, item) in rf.functions.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let Some(func_sql) = func_coldef_pair_sql(item) else {
                return "/* unsupported: ROWS FROM item */".to_string();
            };
            out.push_str(&func_sql);
        }
        out.push(')');
    } else {
        if rf.functions.len() != 1 {
            return "/* unsupported: RangeFunction functions */".to_string();
        }
        let Some(func_sql) = func_coldef_pair_sql(&rf.functions[0]) else {
            return "/* unsupported: RangeFunction function */".to_string();
        };
        out.push_str(&func_sql);
        // 非 ROWS FROM 形态的函数内 coldeflist 恒为 NIL（上游同）；非空说明
        // 是手工构造的异常形态。
        if let Some(Node::List(pair)) = &rf.functions.first() {
            if let Some(Node::List(coldefs)) = pair.get(1) {
                if !coldefs.is_empty() {
                    out.push_str(" /* unsupported: per-function coldeflist */");
                }
            }
        }
    }
    if rf.ordinality {
        out.push_str(" WITH ORDINALITY");
    }
    // 别名 / 整体列定义表：`AS name` / `AS name (defs)` / `AS (defs)`
    //（coldeflist 无别名时 `AS` 不可省——语法只接受 `AS '(' … ')'` 与
    // `AS|ColId … '(' … ')'` 书写形态）。
    if !rf.coldeflist.is_empty() || rf.alias.is_some() {
        out.push_str(" AS");
        if let Some(a) = &rf.alias {
            out.push(' ');
            out.push_str(&ident(&a.aliasname, IdentCtx::Column));
        }
    }
    if !rf.coldeflist.is_empty() {
        out.push_str(" (");
        for (i, c) in rf.coldeflist.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match c {
                Node::ColumnDef(cd) => out.push_str(&column_def_sql(cd)),
                other => {
                    out.push_str(&unsupported(other));
                }
            }
        }
        out.push(')');
    }
    out
}

/// `(funcexpr, coldeflist)` 对 → `expr [AS (c type, …)]`。
fn func_coldef_pair_sql(item: &Node) -> Option<String> {
    let Node::List(pair) = item else {
        return None;
    };
    let (Some(funcexpr), Some(Node::List(coldefs))) = (pair.first(), pair.get(1)) else {
        return None;
    };
    let mut out = expr_sql(funcexpr);
    if !coldefs.is_empty() {
        out.push_str(" AS (");
        for (i, c) in coldefs.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match c {
                Node::ColumnDef(cd) => out.push_str(&column_def_sql(cd)),
                other => {
                    out.push_str(&unsupported(other));
                }
            }
        }
        out.push(')');
    }
    Some(out)
}

/// `GroupingSet` → SQL（第十九片）：`()` / `ROLLUP(…)` / `CUBE(…)` /
/// `GROUPING SETS(…)`；`Simple` / `Multi` 是分析阶段产物，解析期不可达。
fn groupingset_sql(g: &GroupingSet) -> String {
    let content_sql = |items: &[Node]| -> String {
        let mut out = String::new();
        for (i, e) in items.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(e));
        }
        out
    };
    match g.kind {
        GroupingSetKind::Empty => "()".to_string(),
        GroupingSetKind::Rollup => format!("ROLLUP({})", content_sql(&g.content)),
        GroupingSetKind::Cube => format!("CUBE({})", content_sql(&g.content)),
        GroupingSetKind::Sets => format!("GROUPING SETS({})", content_sql(&g.content)),
        GroupingSetKind::Simple | GroupingSetKind::Multi => {
            "/* unsupported: GroupingSet kind */".to_string()
        }
    }
}

/// `GroupingFunc` → `GROUPING(a, b)`（第十九片）。
fn groupingfunc_sql(g: &GroupingFunc) -> String {
    let mut out = String::from("GROUPING(");
    for (i, e) in g.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(e));
    }
    out.push(')');
    if !g.refs.is_empty() || !g.coltypes.is_empty() {
        out.push_str(" /* unsupported: GroupingFunc analysis fields */");
    }
    out
}

/// 集合运算节点（`UNION` / `INTERSECT` / `EXCEPT`）。
///
/// 上游 `makeSetOp` 只记 `op` / `all` / `larg` / `rarg`，`DISTINCT` 与默认
/// 量词都表现为 `all = false`，canonical 只在 `all = true` 时输出 `ALL`。
/// 优先级：`INTERSECT` 高于 `UNION`/`EXCEPT`；`UNION`/`EXCEPT` 同级左结合。
/// ORDER BY / LIMIT 由 `select_no_parens` 的 `insertSelectOptions` 写在本节点，
/// 渲染在两侧操作数之后（作用于整个集合运算）。
fn setop_sql(sel: &SelectStmt) -> String {
    let (Some(larg), Some(rarg)) = (sel.larg.as_deref(), sel.rarg.as_deref()) else {
        return "/* unsupported: set operation without operands */".to_string();
    };
    let keyword = match sel.op {
        SetOperation::Union => "UNION",
        SetOperation::Intersect => "INTERSECT",
        SetOperation::Except => "EXCEPT",
        SetOperation::None => return "/* unsupported: set operation */".to_string(),
    };
    let prec = setop_prec(sel);
    let mut out = setop_operand_sql(larg, prec, false);
    out.push(' ');
    out.push_str(keyword);
    if sel.all {
        out.push_str(" ALL");
    }
    out.push(' ');
    out.push_str(&setop_operand_sql(rarg, prec, true));
    out.push_str(&select_tail_sql(sel));
    out
}

/// 集合运算结合级别：`INTERSECT`(2) > `UNION`/`EXCEPT`(1)；叶子 SELECT(3) 视为原子。
fn setop_prec(sel: &SelectStmt) -> u8 {
    match sel.op {
        SetOperation::None => 3,
        SetOperation::Union | SetOperation::Except => 1,
        SetOperation::Intersect => 2,
    }
}

/// 集合运算的一个操作数。仅在必要处补括号，保证再解析得到同一棵树：
/// - 左操作数：子优先级 < 父优先级时加括号（同优先级左结合，无需）；
/// - 右操作数：子优先级 <= 父优先级时加括号（左结合会把右侧同级收进左边）；
/// - 任一操作数若自带 ORDER BY/LIMIT（只能来自括号 SELECT），必须加括号，
///   否则这些子句会被外层 `select_no_parens` 抢走。
fn setop_operand_sql(child: &SelectStmt, parent_prec: u8, right: bool) -> String {
    let child_prec = setop_prec(child);
    let needs_parens = child_prec < parent_prec
        || (right && child_prec == parent_prec)
        || setop_operand_has_tail(child);
    let sql = select_sql(child);
    if needs_parens {
        format!("({sql})")
    } else {
        sql
    }
}

/// 操作数是否携带只能出现在括号 SELECT 内部的尾部子句
/// （`ORDER BY` / `LIMIT` / `OFFSET` / `WITH`；前四者来自
/// `insertSelectOptions`，`WITH` 只能经括号 SELECT 出现在操作数上）。
fn setop_operand_has_tail(sel: &SelectStmt) -> bool {
    !sel.sort_clause.is_empty()
        || !sel.limit_count.is_empty()
        || !sel.limit_offset.is_empty()
        || sel.limit_option != LimitOption::Default
        || !sel.locking_clause.is_empty()
        || !sel.with_clause.is_empty()
}

/// `DISTINCT` 子句：`[Node::Empty]` = 上游 `list_make1(NIL)`（所有目标列）；
/// 表达式列表 = `DISTINCT ON (…)`；空列表 = 无 DISTINCT。
fn distinct_sql(sel: &SelectStmt) -> String {
    if sel.distinct_clause.is_empty() {
        return String::new();
    }
    if sel.distinct_clause.len() == 1 && sel.distinct_clause[0].is_empty() {
        return " DISTINCT".to_string();
    }
    let mut out = String::from(" DISTINCT ON (");
    for (i, e) in sel.distinct_clause.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(e));
    }
    out.push(')');
    out
}

/// `ORDER BY` 列表项：`expr [ASC|DESC|USING op] [NULLS FIRST|LAST]`。
///
/// 上游 `sortby: a_expr opt_asc_desc opt_nulls_order` 的 `location` 恒为 -1，
/// 因此重建只依赖表达式与两个枚举。`USING op` 形态（第十九片）：`use_op` 是
/// 运算符名列表——单段还原为裸运算符，`OPERATOR (schema.op)` 的多段限定名
/// 还原为 `OPERATOR (a.b)`（两种书写形态对 `qual_all_Op` 的 AST 同形，
/// canonical 取裸运算符）。
fn sortby_sql(node: &Node) -> String {
    match node {
        Node::SortBy(sb) => sortby_item_sql(sb),
        other => unsupported(other),
    }
}

fn sortby_item_sql(sb: &SortBy) -> String {
    if sb.node.is_empty() {
        return "/* unsupported: SortBy node */".to_string();
    }
    let mut out = expr_sql(&sb.node);
    match sb.sortby_dir {
        SortByDir::Asc => out.push_str(" ASC"),
        SortByDir::Desc => out.push_str(" DESC"),
        SortByDir::Using => match sortby_using_op_sql(&sb.use_op) {
            Some(op) => {
                out.push_str(" USING ");
                out.push_str(&op);
            }
            None => return "/* unsupported: SortBy USING operator */".to_string(),
        },
        _ => {
            if !sb.use_op.is_empty() {
                return "/* unsupported: SortBy useOp without USING */".to_string();
            }
        }
    }
    match sb.sortby_nulls {
        SortByNulls::First => out.push_str(" NULLS FIRST"),
        SortByNulls::Last => out.push_str(" NULLS LAST"),
        _ => {}
    }
    out
}

/// `SortBy.useOp` 运算符名列表 → SQL：单段 = 裸运算符；多段（限定名）=
/// `OPERATOR (schema.op)`。末段是运算符拼写（非标识符，裸写），前段是
/// schema 名（`ColId` 引号口径）；空列表或含非 String 元素时 `None`。
fn sortby_using_op_sql(use_op: &[Node]) -> Option<String> {
    if use_op.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = Vec::with_capacity(use_op.len());
    for n in use_op {
        match n {
            Node::String(s) => parts.push(s.as_str()),
            _ => return None,
        }
    }
    if parts.len() == 1 {
        Some(parts[0].to_string())
    } else {
        let mut out = String::from("OPERATOR (");
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                out.push('.');
            }
            if i + 1 == parts.len() {
                out.push_str(p);
            } else {
                out.push_str(&ident(p, IdentCtx::Column));
            }
        }
        out.push(')');
        Some(out)
    }
}

/// `LIMIT` / `OFFSET`（含 `FETCH FIRST` 的上游两种计数形态）。
///
/// - 顺序固定：先 `LIMIT` 后 `OFFSET`（上游 AST 不记录书写顺序）；
/// - `LIMIT ALL` 与 `LIMIT NULL` 在上游都是 `isnull` 常量，统一渲染 `LIMIT NULL`；
/// - 没有显式计数的 `FETCH FIRST ROW ONLY` 上游是 `makeIntConst(1, -1)`，
///   保留 `FETCH` 形态才能再解析回同样的 `location = -1`；
/// - `WITH TIES` 只能渲染为 `FETCH FIRST … ROWS WITH TIES`。
fn limit_sql(sel: &SelectStmt) -> String {
    let count_empty = sel.limit_count.is_empty();
    let offset_empty = sel.limit_offset.is_empty();
    match sel.limit_option {
        LimitOption::Default => {
            if count_empty && offset_empty {
                String::new()
            } else {
                " /* unsupported: limit option */".to_string()
            }
        }
        LimitOption::Count => {
            let mut out = String::new();
            if !count_empty {
                if is_untracked_one(&sel.limit_count) {
                    out.push_str(" FETCH FIRST ROW ONLY");
                } else {
                    out.push_str(" LIMIT ");
                    out.push_str(&expr_sql(&sel.limit_count));
                }
            } else if offset_empty {
                out.push_str(" /* unsupported: empty limit */");
            }
            if !offset_empty {
                out.push_str(" OFFSET ");
                out.push_str(&expr_sql(&sel.limit_offset));
            }
            out
        }
        LimitOption::WithTies => {
            let mut out = String::new();
            if count_empty {
                out.push_str(" /* unsupported: FETCH WITH TIES without count */");
            } else if is_untracked_one(&sel.limit_count) {
                out.push_str(" FETCH FIRST ROW WITH TIES");
            } else {
                out.push_str(" FETCH FIRST ");
                out.push_str(&expr_sql(&sel.limit_count));
                out.push_str(" ROWS WITH TIES");
            }
            if !offset_empty {
                out.push_str(" OFFSET ");
                out.push_str(&expr_sql(&sel.limit_offset));
            }
            out
        }
    }
}

/// 上游 `FETCH FIRST ROW ONLY/WITH TIES`（无计数）的标记：`makeIntConst(1, -1)`。
/// 正常字面量 `1` 的 `location >= 0`，因此不会与 `LIMIT 1` 混淆。
fn is_untracked_one(node: &Node) -> bool {
    matches!(node, Node::AConst(c)
        if c.ival == 1
            && !c.isnull
            && c.fval.is_none()
            && c.sval.is_none()
            && c.bool.is_none()
            && c.bsval.is_none()
            && c.location == -1)
}

fn target_sql(node: &Node) -> String {
    match node {
        Node::ResTarget(rt) => {
            let mut out = expr_sql(&rt.val);
            if !rt.indirection.is_empty() {
                out.push_str(" /* unsupported: ResTarget.indirection */");
            }
            if let Some(name) = &rt.name {
                out.push_str(" AS ");
                out.push_str(&ident(name, IdentCtx::Label));
            }
            out
        }
        other => unsupported(other),
    }
}

fn expr_sql(node: &Node) -> String {
    expr_prec(node, PREC_LOWEST)
}

/// 表达式在 `a_expr` 优先级体系中的级别（数值越大结合越紧）。
///
/// 与上游 `gram.y` 的 `%left` / `%nonassoc` 声明同序：
/// `OR < AND < NOT < IS < 比较 < BETWEEN/IN/LIKE/SIMILAR < Op < +- < */% < ^ <
/// AT < COLLATE < UMINUS < TYPECAST`。
/// 括号不是 AST 节点，只在**必要**时补（保住结合性，也保住 canonical 输入的
/// 字节位置）。
mod prec {
    pub const LOWEST: u8 = 0;
    pub const OR: u8 = 1;
    pub const AND: u8 = 2;
    pub const NOT: u8 = 3;
    pub const IS: u8 = 4;
    pub const CMP: u8 = 5;
    pub const BETWEEN: u8 = 6;
    pub const OP: u8 = 7;
    pub const ADD: u8 = 8;
    pub const MUL: u8 = 9;
    pub const POW: u8 = 10;
    /// `AT`（`AT TIME ZONE`，`%left AT`：高于 `^`、低于 `COLLATE`）。
    pub const AT: u8 = 11;
    pub const COLLATE: u8 = 12;
    pub const UNARY: u8 = 13;
    pub const CAST: u8 = 14;
    pub const ATOM: u8 = 15;
}

use prec::{
    ADD as PREC_ADD, AND as PREC_AND, AT as PREC_AT, ATOM as PREC_ATOM, BETWEEN as PREC_BETWEEN,
    CAST as PREC_CAST, CMP as PREC_CMP, COLLATE as PREC_COLLATE, IS as PREC_IS,
    LOWEST as PREC_LOWEST, MUL as PREC_MUL, NOT as PREC_NOT, OP as PREC_OP, OR as PREC_OR,
    POW as PREC_POW, UNARY as PREC_UNARY,
};

/// 按父级优先级决定是否需要括号：`node` 的结合级别低于 `parent` 时补括号。
fn expr_prec(node: &Node, parent: u8) -> String {
    let sql = expr_bare(node);
    if node_prec(node) < parent {
        format!("({sql})")
    } else {
        sql
    }
}

fn node_prec(node: &Node) -> u8 {
    match node {
        Node::BoolExpr(b) => match b.boolop {
            BoolExprOp::Or => PREC_OR,
            BoolExprOp::And => PREC_AND,
            BoolExprOp::Not => PREC_NOT,
        },
        Node::NullTest(_) => PREC_IS,
        Node::BooleanTest(_) => PREC_IS,
        Node::CollateClause(_) => PREC_COLLATE,
        Node::TypeCast(_) => PREC_CAST,
        Node::AExpr(e) => aexpr_prec(e),
        // `AT TIME ZONE` 是中缀形态（`%left AT`）：timezone 的
        // COERCE_SQL_SYNTAX FuncCall 结合级别为 AT，嵌套时按左结合规则补括号。
        // 其余 SQL 语法函数（EXTRACT/SUBSTRING/TRIM/…）与前缀形式一样是原子。
        Node::FuncCall(f) if is_timezone_infix(f) => PREC_AT,
        // SQL 特殊函数（COALESCE / GREATEST/LEAST）是 c_expr 原子形态。
        Node::CoalesceExpr(_) | Node::MinMaxExpr(_) => PREC_ATOM,
        // `<expr> <op> ANY|ALL (subquery)`（第十七片）携带上游 `%prec Op`。
        Node::SubLink(n)
            if (n.sub_link_type == SubLinkType::Any || n.sub_link_type == SubLinkType::All)
                && !n.oper_name.is_empty() =>
        {
            PREC_OP
        }
        // `IN (subquery)` 与 `AEXPR_IN` 同级别；标量/EXISTS/ARRAY 子查询是原子。
        Node::SubLink(n)
            if n.sub_link_type == SubLinkType::Any
                && n.oper_name.is_empty()
                && !n.testexpr.is_empty() =>
        {
            PREC_BETWEEN
        }
        // `IS [NOT] JSON` 谓词（第二十二片）与 `IS NULL` 等同级（`%prec IS`）。
        Node::JsonIsPredicate(_) => PREC_IS,
        // 数组字面量 / 下标间接 / JSON 构造器族：c_expr 原子形态。
        Node::AArrayExpr(_)
        | Node::AIndirection(_)
        | Node::JsonObjectConstructor(_)
        | Node::JsonArrayConstructor(_)
        | Node::JsonArrayQueryConstructor(_)
        | Node::JsonObjectAgg(_)
        | Node::JsonArrayAgg(_) => PREC_ATOM,
        // 常量 / 列引用 / 函数调用 / 子查询表达式 / 列表：原子形态。
        _ => PREC_ATOM,
    }
}

fn expr_bare(node: &Node) -> String {
    match node {
        Node::AConst(c) => aconst_sql(c),
        Node::SetToDefault(_) => "DEFAULT".to_string(),
        Node::ParamRef(p) => format!("${}", p.number),
        Node::ColumnRef(c) => columnref_sql(c),
        Node::AExpr(e) => aexpr_sql(e),
        Node::BoolExpr(b) => boolexpr_sql(b),
        Node::NullTest(n) => nulltest_sql(n),
        Node::BooleanTest(b) => booleantest_sql(b),
        Node::TypeCast(t) => typecast_sql(t),
        Node::CollateClause(c) => collate_sql(c),
        Node::CaseExpr(c) => caseexpr_sql(c),
        Node::RowExpr(r) => rowexpr_sql(r),
        Node::CoalesceExpr(c) => coalesceexpr_sql(c),
        Node::MinMaxExpr(v) => minmaxexpr_sql(v),
        // SQL 值函数与 XML 表达式（第十八片）。
        Node::SQLValueFunction(s) => sqlvaluefunction_sql(s),
        Node::XmlExpr(x) => xml_expr_sql(x),
        Node::XmlSerialize(s) => xml_serialize_sql(s),
        Node::FuncCall(f) => funccall_sql(f),
        Node::NamedArgExpr(na) => named_arg_sql(na),
        Node::SubLink(n) => sublink_sql(n),
        // `WHERE CURRENT OF <cursor>`（第十七片）；上游无 location 字段，
        // 渲染为原语法位置。
        Node::CurrentOfExpr(n) => current_of_sql(n),
        // 分组集族（第十九片）：`GROUP BY` 项与 `GROUPING()` 函数。
        Node::GroupingSet(g) => groupingset_sql(g),
        Node::GroupingFunc(g) => groupingfunc_sql(g),
        // 第二十二片：数组字面量 / 下标间接 / JSON 构造器族 / IS JSON。
        Node::AArrayExpr(a) => array_expr_sql(a),
        Node::AIndirection(i) => a_indirection_sql(i),
        Node::JsonObjectConstructor(n) => json_object_constructor_sql(n),
        Node::JsonArrayConstructor(n) => json_array_constructor_sql(n),
        Node::JsonArrayQueryConstructor(n) => json_array_query_constructor_sql(n),
        Node::JsonObjectAgg(n) => json_object_agg_sql(n),
        Node::JsonArrayAgg(n) => json_array_agg_sql(n),
        Node::JsonIsPredicate(n) => json_is_predicate_sql(n, false),
        other => unsupported(other),
    }
}

/// `A_ArrayExpr`：`ARRAY[e, …]`，嵌套数组按元素递归（`ARRAY[ARRAY[…], …]`）。
fn array_expr_sql(a: &AArrayExpr) -> String {
    let mut out = String::from("ARRAY[");
    for (i, e) in a.elements.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(e));
    }
    out.push(']');
    out
}

/// `A_Indirection`：`<arg>[…]…`（下标 / 切片 / 字段 / `.*` 链）。
///
/// 语法上只有 `ColumnRef`（`columnref` 臂）与 `(SELECT …)`（专用的
/// `select_with_parens indirection` 臂）能直接携带 indirection 链——两者裸渲染；
/// 其余 arg 只能来自 `'(' a_expr ')' opt_indirection`（括号是下标化任意
/// `a_expr` 的唯一途径，AST 无括号节点），必须补回括号才能再解析：
/// `(a + b)[1]` / `(1)[1]` / `(f(x))[1]`。
fn a_indirection_sql(i: &AIndirection) -> String {
    if i.indirection.is_empty() {
        return "/* unsupported: A_Indirection without indirection */".to_string();
    }
    let mut out = match i.arg.as_ref() {
        Node::ColumnRef(_) | Node::SubLink(_) => expr_sql(&i.arg),
        _ => format!("({})", expr_sql(&i.arg)),
    };
    for el in &i.indirection {
        match el {
            Node::String(s) => {
                out.push('.');
                out.push_str(&ident(s, IdentCtx::Column));
            }
            Node::AStar => out.push_str(".*"),
            Node::AIndices(ai) => {
                if ai.is_slice {
                    // 切片：任一侧可省（Node::Empty = 上游 NULL）。
                    out.push('[');
                    if !ai.lidx.is_empty() {
                        out.push_str(&expr_sql(&ai.lidx));
                    }
                    out.push(':');
                    if !ai.uidx.is_empty() {
                        out.push_str(&expr_sql(&ai.uidx));
                    }
                    out.push(']');
                } else {
                    // 下标：lidx 恒 NULL，uidx 携带下标表达式。
                    if ai.lidx.is_empty() && ai.uidx.is_empty() {
                        return "/* unsupported: A_Indices without subscript */".to_string();
                    }
                    out.push('[');
                    out.push_str(&expr_sql(&ai.uidx));
                    out.push(']');
                }
            }
            _ => return "/* unsupported: A_Indirection element */".to_string(),
        }
    }
    out
}

/// `JsonOutput`：`RETURNING <type> [FORMAT JSON [ENCODING …]]`。
fn json_output_sql(node: &Node) -> Option<String> {
    let Node::JsonOutput(n) = node else {
        return None;
    };
    let ty = type_sql(&n.type_name);
    if ty.contains("/* unsupported") {
        return None;
    }
    let Node::JsonReturning(ret) = n.returning.as_ref() else {
        return None;
    };
    let Node::JsonFormat(f) = ret.format.as_ref() else {
        return None;
    };
    Some(format!(
        "RETURNING {ty}{}",
        json_format_suffix(f)
    ))
}

/// `JsonFormat` 尾段：``（缺省哨兵）/ ` FORMAT JSON` / ` FORMAT JSON ENCODING UTF8`。
fn json_format_suffix(f: &super::ast::JsonFormat) -> String {
    if f.format_type == JsonFormatType::Default {
        if f.encoding == JsonEncoding::Default && f.location == -1 {
            return String::new();
        }
        return " /* unsupported: JsonFormat default fields */".to_string();
    }
    let mut out = String::from(" FORMAT JSON");
    if f.encoding != JsonEncoding::Default {
        out.push_str(" ENCODING ");
        out.push_str(json_encoding_name(f.encoding));
    }
    out
}

/// `JsonEncoding` 的 canonical 拼写（再解析大小写不敏感）。
fn json_encoding_name(enc: JsonEncoding) -> &'static str {
    match enc {
        JsonEncoding::Utf8 => "UTF8",
        JsonEncoding::Utf16 => "UTF16",
        JsonEncoding::Utf32 => "UTF32",
        JsonEncoding::Default => "",
    }
}

/// `JsonValueExpr`（作为构造器实参 / 键值对的值出现）：
/// `<raw_expr>[ FORMAT JSON [ENCODING …]]`。
fn json_value_expr_sql(n: &JsonValueExpr) -> String {
    if !n.formatted_expr.is_empty() {
        return "/* unsupported: JsonValueExpr formatted_expr */".to_string();
    }
    let Node::JsonFormat(f) = n.format.as_ref() else {
        return "/* unsupported: JsonValueExpr format */".to_string();
    };
    format!("{}{}", expr_sql(&n.raw_expr), json_format_suffix(f))
}

/// JSON 构造器实参（`JsonValueExpr` 原样；其余节点按通用表达式渲染）。
fn json_arg_sql(node: &Node) -> String {
    match node {
        Node::JsonValueExpr(v) => json_value_expr_sql(v),
        other => expr_sql(other),
    }
}

/// JSON 构造器/聚合的公共尾段：FILTER / OVER（`JsonAggConstructor`）。
fn json_agg_decoration_sql(constructor: &Node, out: &mut String) -> bool {
    let Node::JsonAggConstructor(c) = constructor else {
        return false;
    };
    if !c.agg_filter.is_empty() {
        out.push_str(" FILTER (WHERE ");
        out.push_str(&expr_sql(&c.agg_filter));
        out.push(')');
    }
    if let Some(over) = &c.over {
        out.push_str(" OVER ");
        out.push_str(&window_over_sql(over));
    }
    true
}

/// `JSON_OBJECT(k : v [, …]) [ABSENT ON NULL] [WITH UNIQUE] [RETURNING …]`。
///
/// 子句书写顺序按语法产生式（null 处理 → UNIQUE → RETURNING）；
/// `ABSENT ON NULL` = true、`WITH UNIQUE` = true 时输出，缺省形态省略
/// （AST 只记录判别值，缺省与显式同形，canonical 取短形态）。
fn json_object_constructor_sql(n: &JsonObjectConstructor) -> String {
    let mut out = String::from("JSON_OBJECT(");
    for (i, kv) in n.exprs.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::JsonKeyValue(pair) = kv else {
            return "/* unsupported: JSON_OBJECT element */".to_string();
        };
        out.push_str(&expr_sql(&pair.key));
        out.push_str(" : ");
        out.push_str(&json_arg_sql(&pair.value));
    }
    // 子句全部在括号内（产生式：`JSON_OBJECT '(' kv-list null-clause
    // unique-clause output ')'`），顺序按产生式书写；空对形态无可省略
    // 项，clause 与 `(` 之间不留双空格。
    let clause_sep = if n.exprs.is_empty() { "" } else { " " };
    if n.absent_on_null {
        out.push_str(clause_sep);
        out.push_str("ABSENT ON NULL");
    }
    if n.unique {
        out.push_str(clause_sep);
        out.push_str("WITH UNIQUE");
    }
    match &n.output {
        Some(o) => match json_output_sql(o) {
            Some(s) => {
                out.push_str(clause_sep);
                out.push_str(&s);
            }
            None => return "/* unsupported: JSON_OBJECT RETURNING */".to_string(),
        },
        None => {}
    }
    out.push(')');
    out
}

/// `JSON_ARRAY(v, …) [NULL ON NULL] [RETURNING …]`（缺省 ABSENT 形态省略）。
fn json_array_constructor_sql(n: &JsonArrayConstructor) -> String {
    let mut out = String::from("JSON_ARRAY(");
    for (i, a) in n.exprs.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&json_arg_sql(a));
    }
    // NULL 处理与 RETURNING 在括号内（`ABSENT ON NULL` 缺省形态省略）。
    if !n.absent_on_null {
        out.push_str(" NULL ON NULL");
    }
    match &n.output {
        Some(o) => match json_output_sql(o) {
            Some(s) => {
                out.push(' ');
                out.push_str(&s);
            }
            None => return "/* unsupported: JSON_ARRAY RETURNING */".to_string(),
        },
        None => {}
    }
    out.push(')');
    out
}

/// `JSON_ARRAY(subquery [FORMAT JSON …]) [RETURNING …]`（absent 恒 true）。
fn json_array_query_constructor_sql(n: &JsonArrayQueryConstructor) -> String {
    let Some(subselect) = subselect_sql(&n.query) else {
        return "/* unsupported: JSON_ARRAY without SELECT */".to_string();
    };
    let mut out = String::from("JSON_ARRAY(");
    out.push_str(&subselect);
    if let Some(f) = &n.format {
        let Node::JsonFormat(fmt) = f.as_ref() else {
            return "/* unsupported: JSON_ARRAY format */".to_string();
        };
        if fmt.format_type == JsonFormatType::Default {
            if !(fmt.encoding == JsonEncoding::Default && fmt.location == -1) {
                return "/* unsupported: JSON_ARRAY default format */".to_string();
            }
        } else {
            // `FORMAT JSON` 哨兵在语法上不产出（json_format_clause_opt 的
            // 缺省形态位置恒 -1）；带显式 FORMAT 时按原语法还原。
            out.push_str(&json_format_suffix(fmt));
        }
    }
    // RETURNING 在括号内（产生式：`JSON_ARRAY '(' select format output ')'`）。
    match &n.output {
        Some(o) => match json_output_sql(o) {
            Some(s) => {
                out.push(' ');
                out.push_str(&s);
            }
            None => return "/* unsupported: JSON_ARRAY RETURNING */".to_string(),
        },
        None => {}
    }
    out.push(')');
    out
}

/// `JSON_OBJECTAGG(k : v) [ABSENT ON NULL] [WITH UNIQUE] [RETURNING …]
/// [FILTER (WHERE …)] [OVER …]`。
fn json_object_agg_sql(n: &JsonObjectAgg) -> String {
    let Node::JsonKeyValue(pair) = n.arg.as_ref() else {
        return "/* unsupported: JSON_OBJECTAGG argument */".to_string();
    };
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        return "/* unsupported: JSON_OBJECTAGG constructor */".to_string();
    };
    let mut out = String::from("JSON_OBJECTAGG(");
    out.push_str(&expr_sql(&pair.key));
    out.push_str(" : ");
    out.push_str(&json_arg_sql(&pair.value));
    // 子句全部在括号内（产生式：`JSON_OBJECTAGG '(' kv null-clause
    // unique-clause output ')'`）。
    if n.absent_on_null {
        out.push_str(" ABSENT ON NULL");
    }
    if n.unique {
        out.push_str(" WITH UNIQUE");
    }
    match &c.output {
        Some(o) => match json_output_sql(o) {
            Some(s) => {
                out.push(' ');
                out.push_str(&s);
            }
            None => return "/* unsupported: JSON_OBJECTAGG RETURNING */".to_string(),
        },
        None => {}
    }
    out.push(')');
    if !json_agg_decoration_sql(&n.constructor, &mut out) {
        return "/* unsupported: JSON_OBJECTAGG constructor */".to_string();
    }
    out
}

/// `JSON_ARRAYAGG(v) [ORDER BY …] [NULL ON NULL] [RETURNING …]
/// [FILTER (WHERE …)] [OVER …]`。
fn json_array_agg_sql(n: &JsonArrayAgg) -> String {
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        return "/* unsupported: JSON_ARRAYAGG constructor */".to_string();
    };
    let mut out = String::from("JSON_ARRAYAGG(");
    out.push_str(&json_arg_sql(&n.arg));
    // 子句全部在括号内（产生式：`JSON_ARRAYAGG '(' value order_by
    // null-clause output ')'`）。
    if !c.agg_order.is_empty() {
        out.push_str(" ORDER BY ");
        out.push_str(&sortby_list_sql(&c.agg_order));
    }
    if !n.absent_on_null {
        out.push_str(" NULL ON NULL");
    }
    match &c.output {
        Some(o) => match json_output_sql(o) {
            Some(s) => {
                out.push(' ');
                out.push_str(&s);
            }
            None => return "/* unsupported: JSON_ARRAYAGG RETURNING */".to_string(),
        },
        None => {}
    }
    out.push(')');
    if !json_agg_decoration_sql(&n.constructor, &mut out) {
        return "/* unsupported: JSON_ARRAYAGG constructor */".to_string();
    }
    out
}

/// `JsonIsPredicate`：`<expr> IS JSON [SCALAR|ARRAY|OBJECT] [WITH UNIQUE]`。
///
/// 位置约定：`location` 是主语表达式起点（上游 `@1`）；`NOT` 形态由
/// [`boolexpr_sql`] 按同位置哨兵识别后以 `neg = true` 调用。
fn json_is_predicate_sql(n: &JsonIsPredicate, neg: bool) -> String {
    let Node::JsonFormat(f) = n.format.as_ref() else {
        return "/* unsupported: IS JSON format */".to_string();
    };
    if !(f.format_type == JsonFormatType::Default
        && f.encoding == JsonEncoding::Default
        && f.location == -1)
    {
        return "/* unsupported: IS JSON format fields */".to_string();
    }
    let mut out = expr_prec(&n.expr, PREC_IS + 1);
    out.push_str(" IS ");
    if neg {
        out.push_str("NOT ");
    }
    out.push_str("JSON");
    match n.item_type {
        JsonValueType::Any => {}
        JsonValueType::Object => out.push_str(" OBJECT"),
        JsonValueType::Array => out.push_str(" ARRAY"),
        JsonValueType::Scalar => out.push_str(" SCALAR"),
    }
    if n.unique_keys {
        out.push_str(" WITH UNIQUE");
    }
    out
}

/// `CURRENT OF <cursor>`（`UpdateStmt`/`DeleteStmt` 的 `WHERE` 体）。
fn current_of_sql(n: &CurrentOfExpr) -> String {
    let Some(cursor) = &n.cursor_name else {
        return "/* unsupported: CURRENT OF without cursor */".to_string();
    };
    if n.cursor_param != 0 {
        return "/* unsupported: CURRENT OF param */".to_string();
    }
    format!("CURRENT OF {}", ident(cursor, IdentCtx::Column))
}

/// 子查询节点（`SubLink.subselect`）→ SQL；只接受 `SelectStmt`。
fn subselect_sql(node: &Node) -> Option<String> {
    match node {
        Node::SelectStmt(sel) => Some(select_sql(sel)),
        _ => None,
    }
}

/// `SubLink`：
/// - `Expr` → `(select)`（标量子查询）；
/// - `Exists` → `EXISTS (select)`；
/// - `Any`（`operName = NIL`）→ `<testexpr> IN (select)`；`NOT IN` 由外层
///   `BoolExpr NOT` 识别同位置（见 [`boolexpr_sql`]）；
/// - `Any`/`All`（`operName` 非空，第十七片）→
///   `<testexpr> <op> ANY|ALL (select)`；
/// - `Array`（第十七片）→ `ARRAY (select)`；
/// - `RowCompare` / `MultiExpr` / `Cte` 解析期不可达，手工构造时标记
///   unsupported，绝不静默丢语义。
fn sublink_sql(n: &SubLink) -> String {
    let Some(subselect) = subselect_sql(&n.subselect) else {
        return "/* unsupported: SubLink without SELECT */".to_string();
    };
    match n.sub_link_type {
        SubLinkType::Expr => {
            if !n.testexpr.is_empty() || !n.oper_name.is_empty() {
                return "/* unsupported: EXPR_SUBLINK fields */".to_string();
            }
            format!("({subselect})")
        }
        SubLinkType::Exists => {
            if !n.testexpr.is_empty() || !n.oper_name.is_empty() {
                return "/* unsupported: EXISTS_SUBLINK fields */".to_string();
            }
            format!("EXISTS ({subselect})")
        }
        SubLinkType::Any => {
            if n.oper_name.is_empty() {
                if n.testexpr.is_empty() {
                    return "/* unsupported: IN subquery without testexpr */".to_string();
                }
                format!(
                    "{} IN ({subselect})",
                    expr_prec(&n.testexpr, PREC_BETWEEN + 1)
                )
            } else {
                // `<expr> <op> ANY (subquery)`（`SOME` 归一为 `ANY`；
                // `%prec Op`，左操作数同级括号规则与 Op 相同）。
                let Some(op) = subquery_op_sql(&n.oper_name) else {
                    return "/* unsupported: ANY operator */".to_string();
                };
                if n.testexpr.is_empty() {
                    return "/* unsupported: ANY without testexpr */".to_string();
                }
                format!(
                    "{} {op} ANY ({subselect})",
                    expr_prec(&n.testexpr, PREC_OP)
                )
            }
        }
        SubLinkType::All => {
            let Some(op) = subquery_op_sql(&n.oper_name) else {
                return "/* unsupported: ALL operator */".to_string();
            };
            if n.testexpr.is_empty() {
                return "/* unsupported: ALL without testexpr */".to_string();
            }
            format!(
                "{} {op} ALL ({subselect})",
                expr_prec(&n.testexpr, PREC_OP)
            )
        }
        SubLinkType::Array => {
            if !n.testexpr.is_empty() || !n.oper_name.is_empty() {
                return "/* unsupported: ARRAY_SUBLINK fields */".to_string();
            }
            format!("ARRAY ({subselect})")
        }
        SubLinkType::RowCompare | SubLinkType::MultiExpr | SubLinkType::Cte => {
            "/* unsupported: SubLink type */".to_string()
        }
    }
}

/// `subquery_Op` / `A_Expr { OpAny|OpAll }` 的运算符名（`Node::String`
/// 列表）→ SQL 书写：LIKE 族内部名还原为关键字（`~~`→`LIKE` 等）；
/// 限定名（`schema.op` 多段）还原 `OPERATOR (schema.op)` 形态。
fn subquery_op_sql(name: &[Node]) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let mut qualified = String::new();
    for (i, n) in name.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            qualified.push('.');
        }
        qualified.push_str(s);
    }
    if name.len() > 1 {
        return Some(format!("OPERATOR ({qualified})"));
    }
    Some(match qualified.as_str() {
        "~~" => "LIKE".to_string(),
        "!~~" => "NOT LIKE".to_string(),
        "~~*" => "ILIKE".to_string(),
        "!~~*" => "NOT ILIKE".to_string(),
        op => op.to_string(),
    })
}

/// `A_Expr` 的结合级别（`kind` 决定谓词族，`Op` 由运算符名决定）。
fn aexpr_prec(e: &AExpr) -> u8 {
    match e.kind {
        AExprKind::Op => {
            if e.lexpr.is_empty() {
                match op_name(e).as_deref() {
                    Some("+") | Some("-") => PREC_UNARY,
                    _ => PREC_OP,
                }
            } else {
                op_prec(&op_name(e).unwrap_or_default())
            }
        }
        AExprKind::In
        | AExprKind::Like
        | AExprKind::ILike
        | AExprKind::Similar
        | AExprKind::Between
        | AExprKind::NotBetween
        | AExprKind::BetweenSym
        | AExprKind::NotBetweenSym => PREC_BETWEEN,
        // `IS [NOT] DISTINCT FROM` 沿用 `%nonassoc IS`（与 IS NULL 同级）。
        AExprKind::Distinct | AExprKind::NotDistinct => PREC_IS,
        // `<expr> <op> ANY|ALL (expr)` 数组形态（第十七片）携带上游 `%prec Op`。
        AExprKind::OpAny | AExprKind::OpAll => PREC_OP,
        // NULLIF / 其余 kind 是 c_expr 原子（或未翻译）。
        _ => PREC_ATOM,
    }
}

fn op_prec(op: &str) -> u8 {
    match op {
        "+" | "-" => PREC_ADD,
        "*" | "/" | "%" => PREC_MUL,
        "^" => PREC_POW,
        "<" | ">" | "=" | "<=" | ">=" | "<>" => PREC_CMP,
        _ => PREC_OP,
    }
}

/// 运算符名（`A_Expr.name` 全部为 `Node::String` 时以 `.` 连接）。
fn op_name(e: &AExpr) -> Option<String> {
    let mut op = String::new();
    for (i, n) in e.name.iter().enumerate() {
        match n {
            Node::String(s) => {
                if i > 0 {
                    op.push('.');
                }
                op.push_str(s);
            }
            _ => return None,
        }
    }
    if op.is_empty() {
        None
    } else {
        Some(op)
    }
}

/// `BoolExpr`：AND/OR 为 n 元扁平列表（上游 `makeAndExpr`/`makeOrExpr` 展开），
/// NOT 为一元。同 op 嵌套加括号以保住手工构造的树形（解析产物已扁平）。
fn boolexpr_sql(b: &BoolExpr) -> String {
    match b.boolop {
        BoolExprOp::Not => {
            let Some(arg) = b.args.first() else {
                return "/* unsupported: BoolExpr NOT without arg */".to_string();
            };
            if b.args.len() != 1 {
                return "/* unsupported: BoolExpr NOT arity */".to_string();
            }
            // `x NOT IN (subquery)`：上游生成 `makeNotExpr(SubLink, @2)`，NOT 与
            // SubLink 共用位置。识别该形态并还原为中缀 `NOT IN` 才能保持
            // `SubLink.location`（前缀 `NOT x IN …` 会把位置记在 IN 上）。
            if let Node::SubLink(n) = arg {
                if n.sub_link_type == SubLinkType::Any
                    && n.oper_name.is_empty()
                    && !n.testexpr.is_empty()
                    && n.location == b.location
                {
                    if let Some(subselect) = subselect_sql(&n.subselect) {
                        return format!(
                            "{} NOT IN ({subselect})",
                            expr_prec(&n.testexpr, PREC_BETWEEN + 1)
                        );
                    }
                }
            }
            // `x IS NOT DOCUMENT`（第十八片）：上游 makeNotExpr(XmlExpr{IsDocument,
            // @2}, @2) 共用同一位置（IS 关键字），识别同位置形态还原中缀书写。
            if let Node::XmlExpr(x) = arg {
                if x.op == XmlExprOp::IsDocument
                    && x.location == b.location
                    && x.args.len() == 1
                    && x.name.is_none()
                    && x.named_args.is_empty()
                {
                    return format!("{} IS NOT DOCUMENT", expr_prec(&x.args[0], PREC_IS + 1));
                }
            }
            // `x IS NOT [form] NORMALIZED`（第十八片）：上游 makeNotExpr(
            // FuncCall{is_normalized, SqlSyntax, @2}, @2) 共用同一位置。
            if let Node::FuncCall(f) = arg {
                if f.funcformat == CoercionForm::SqlSyntax
                    && f.location == b.location
                    && is_is_normalized_call(f)
                {
                    return is_normalized_sql(f, true);
                }
            }
            // `x IS NOT JSON …`（第二十二片）：上游 makeNotExpr(
            // JsonIsPredicate{@1}, @1) 共用主语起点位置。
            if let Node::JsonIsPredicate(p) = arg {
                if p.location == b.location {
                    return json_is_predicate_sql(p, true);
                }
            }
            format!("NOT {}", expr_prec(arg, PREC_NOT))
        }
        BoolExprOp::And | BoolExprOp::Or => {
            if b.args.is_empty() {
                return "/* unsupported: empty BoolExpr */".to_string();
            }
            let (kw, prec) = if b.boolop == BoolExprOp::And {
                ("AND", PREC_AND)
            } else {
                ("OR", PREC_OR)
            };
            let mut out = String::new();
            for (i, arg) in b.args.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                    out.push_str(kw);
                    out.push(' ');
                }
                // 同种布尔节点的嵌套需要括号才能保留树形（扁平化会改变 AST）。
                let nested_same = matches!(arg, Node::BoolExpr(inner) if inner.boolop == b.boolop);
                out.push_str(&expr_prec(arg, if nested_same { prec + 1 } else { prec }));
            }
            out
        }
    }
}

/// `NullTest`：`arg IS [NOT] NULL`。
fn nulltest_sql(n: &NullTest) -> String {
    if n.arg.is_empty() {
        return "/* unsupported: NullTest without arg */".to_string();
    }
    let neg = if n.nulltesttype == NullTestType::IsNotNull {
        " NOT"
    } else {
        ""
    };
    format!("{} IS{} NULL", expr_prec(&n.arg, PREC_IS + 1), neg)
}

/// `BooleanTest`：`arg IS [NOT] TRUE/FALSE/UNKNOWN`。
fn booleantest_sql(b: &BooleanTest) -> String {
    if b.arg.is_empty() {
        return "/* unsupported: BooleanTest without arg */".to_string();
    }
    let (neg, kw) = match b.booltesttype {
        BoolTestType::IsTrue => ("", "TRUE"),
        BoolTestType::IsNotTrue => (" NOT", "TRUE"),
        BoolTestType::IsFalse => ("", "FALSE"),
        BoolTestType::IsNotFalse => (" NOT", "FALSE"),
        BoolTestType::IsUnknown => ("", "UNKNOWN"),
        BoolTestType::IsNotUnknown => (" NOT", "UNKNOWN"),
    };
    format!("{} IS{} {}", expr_prec(&b.arg, PREC_IS + 1), neg, kw)
}

/// 类型转换节点的“起始字节偏移”近似值（用于区分 `CAST` / `::` / 类型化字面量，
/// 三者 `TypeCast.location` 相对参数位置的差异是本镜像唯一的形态信息）。
///
/// 部分节点（`A_Expr` / `BoolExpr` / `NullTest` …）的 `location` 是**运算符**
/// 位置而非表达式起点；对形态判定无影响：`CAST` 的关键字永远在所有参数 token
/// 之前，而 `::` 永远在参数之后。
fn node_location(node: &Node) -> Option<i32> {
    match node {
        Node::AConst(c) => Some(c.location),
        Node::ColumnRef(c) => Some(c.location),
        Node::AExpr(e) => Some(e.location),
        Node::BoolExpr(b) => Some(b.location),
        Node::NullTest(n) => Some(n.location),
        Node::BooleanTest(b) => Some(b.location),
        Node::FuncCall(f) => Some(f.location),
        Node::SubLink(s) => Some(s.location),
        Node::TypeCast(t) => Some(t.location),
        Node::CollateClause(c) => Some(c.location),
        Node::ParamRef(p) => Some(p.location),
        Node::CaseExpr(c) => Some(c.location),
        Node::CoalesceExpr(c) => Some(c.location),
        Node::MinMaxExpr(v) => Some(v.location),
        Node::RowExpr(r) => Some(r.location),
        // 第二十二片：带 location 的表达式节点（TypeCast 位置判定用）。
        Node::AArrayExpr(a) => Some(a.location),
        Node::JsonIsPredicate(p) => Some(p.location),
        Node::JsonObjectConstructor(n) => Some(n.location),
        Node::JsonArrayConstructor(n) => Some(n.location),
        Node::JsonArrayQueryConstructor(n) => Some(n.location),
        _ => None,
    }
}

/// `TypeCast` 的 canonical 重建，按 `location` 还原三种书写形态：
/// - 类型化字面量（`DATE '2020-01-01'`）：`arg` 是字符串常量且与节点同位置；
/// - `CAST(expr AS type)`：节点位置在参数之前（`CAST` 关键字）；
/// - `expr::type`：节点位置在参数之后（`::`）。
///
/// 三者位置互不相同，因此按形态重建才能让 `parse -> unparse -> parse` 的
/// AST（含字节位置）完全同构。
fn typecast_sql(t: &TypeCast) -> String {
    if t.arg.is_empty() {
        return "/* unsupported: TypeCast without arg */".to_string();
    }
    let ty = type_sql(&t.type_name);
    if ty.contains("/* unsupported") {
        return "/* unsupported: TypeCast type */".to_string();
    }
    if let Node::AConst(c) = t.arg.as_ref() {
        if c.sval.is_some() && c.location == t.location {
            return format!("{ty} {}", expr_sql(&t.arg));
        }
    }
    match node_location(&t.arg) {
        Some(start) if t.location < start => {
            format!("CAST({} AS {ty})", expr_sql(&t.arg))
        }
        _ => format!("{}::{ty}", expr_prec(&t.arg, PREC_CAST)),
    }
}

/// 排序规则名（`any_name`：首段 `ColId`，其余 `ColLabel` 口径）。
fn collation_name_sql(names: &[Node]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push('.');
        }
        let ctx = if i == 0 {
            IdentCtx::Column
        } else {
            IdentCtx::Label
        };
        out.push_str(&ident(s, ctx));
    }
    Some(out)
}

/// `CollateClause`：`arg COLLATE collname`。
fn collate_sql(c: &CollateClause) -> String {
    if c.arg.is_empty() {
        return "/* unsupported: CollateClause without arg */".to_string();
    }
    let Some(name) = collation_name_sql(&c.collname) else {
        return "/* unsupported: CollateClause name */".to_string();
    };
    format!("{} COLLATE {name}", expr_prec(&c.arg, PREC_COLLATE))
}

/// `CaseExpr`：`CASE [arg] WHEN … THEN … [ELSE …] END`。
fn caseexpr_sql(c: &CaseExpr) -> String {
    if c.casetype != 0 || c.casecollid != 0 {
        return "/* unsupported: CaseExpr type fields */".to_string();
    }
    let mut out = String::from("CASE");
    if !c.arg.is_empty() {
        out.push(' ');
        out.push_str(&expr_sql(&c.arg));
    }
    for arm in &c.args {
        let Node::CaseWhen(w) = arm else {
            return "/* unsupported: CaseExpr arm */".to_string();
        };
        if w.expr.is_empty() || w.result.is_empty() {
            return "/* unsupported: CaseWhen arm */".to_string();
        }
        out.push_str(" WHEN ");
        out.push_str(&expr_sql(&w.expr));
        out.push_str(" THEN ");
        out.push_str(&expr_sql(&w.result));
    }
    if !c.defresult.is_empty() {
        out.push_str(" ELSE ");
        out.push_str(&expr_sql(&c.defresult));
    }
    out.push_str(" END");
    out
}

/// `RowExpr`：显式 `ROW(a, b)`（`ExplicitCall`）或隐式 `(a, b)`（`ImplicitCast`）。
///
/// `row_format` 是区分两种书写形态的唯一 AST 信息，因此必须按它重建（否则 AST
/// 漂移）。`colnames` 解析期恒空，非空时标记 unsupported。
fn rowexpr_sql(r: &RowExpr) -> String {
    if r.row_typeid != 0 || !r.colnames.is_empty() {
        return "/* unsupported: RowExpr fields */".to_string();
    }
    let (open, close) = match r.row_format {
        CoercionForm::ExplicitCall => ("ROW(", ")"),
        CoercionForm::ImplicitCast => {
            // 隐式行语法要求至少两个元素（单元素行必须写 `ROW(x)`）。
            if r.args.len() < 2 {
                return "/* unsupported: implicit row arity */".to_string();
            }
            ("(", ")")
        }
        _ => return "/* unsupported: RowExpr format */".to_string(),
    };
    let mut out = String::from(open);
    for (i, arg) in r.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(arg));
    }
    out.push_str(close);
    out
}

/// `FuncCall`：`name(args [ORDER BY …] | DISTINCT … | *)`
/// `[WITHIN GROUP (ORDER BY …)] [FILTER (WHERE …)] [OVER …]`。
///
/// `VARIADIC` 实参标记渲染在最后一个实参前（`f(VARIADIC x)` /
/// `f(a, VARIADIC b)`；上游 AST 只存标志与实参列表，`VARIADIC` 恒在
/// 末位）。
fn funccall_sql(f: &FuncCall) -> String {
    // SQL 专用语法函数（`func_expr_common_subexpr` 第十六片子集）：
    // `pg_catalog.<name>` 的 COERCE_SQL_SYNTAX 形态必须按原语法重建，
    // 否则再解析会漂移成 ExplicitCall 的普通调用。形态不符时标记
    // unsupported，绝不输出会被重排实参的通用调用。
    if f.funcformat == CoercionForm::SqlSyntax {
        if let Some(sql) = sql_syntax_funccall_sql(f) {
            return sql;
        }
        return "/* unsupported: SQL syntax function */".to_string();
    }
    let Some(name) = func_name_sql(&f.funcname) else {
        return "/* unsupported: FuncCall name */".to_string();
    };
    let mut out = String::new();
    out.push_str(&name);
    out.push('(');
    if f.agg_star {
        if !f.args.is_empty() || f.agg_distinct {
            return "/* unsupported: FuncCall decoration */".to_string();
        }
        out.push('*');
    } else {
        if f.agg_distinct {
            out.push_str("DISTINCT ");
        }
        if f.func_variadic && f.args.is_empty() {
            return "/* unsupported: FuncCall VARIADIC without args */".to_string();
        }
        for (i, a) in f.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            if f.func_variadic && i + 1 == f.args.len() {
                out.push_str("VARIADIC ");
            }
            out.push_str(&expr_sql(a));
        }
        // WITHIN GROUP 与聚合内 ORDER BY 共用 `agg_order`；前者在括号外渲染。
        if !f.agg_within_group && !f.agg_order.is_empty() {
            out.push_str(" ORDER BY ");
            out.push_str(&sortby_list_sql(&f.agg_order));
        }
    }
    out.push(')');
    if f.agg_within_group {
        if f.agg_order.is_empty() {
            return "/* unsupported: WITHIN GROUP without ORDER BY */".to_string();
        }
        out.push_str(" WITHIN GROUP (ORDER BY ");
        out.push_str(&sortby_list_sql(&f.agg_order));
        out.push(')');
    }
    if !f.agg_filter.is_empty() {
        out.push_str(" FILTER (WHERE ");
        out.push_str(&expr_sql(&f.agg_filter));
        out.push(')');
    }
    if let Some(over) = &f.over {
        out.push_str(" OVER ");
        out.push_str(&window_over_sql(over));
    }
    out
}

/// `SortBy` 列表（`ORDER BY` / 聚合内 `ORDER BY` / `WITHIN GROUP` 共用）。
fn sortby_list_sql(items: &[Node]) -> String {
    let mut out = String::new();
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&sortby_sql(s));
    }
    out
}

/// `FuncCall.over` 的窗口部分：`w`（`OVER w`）或 `(…spec…)`。
///
/// `OVER w` 的 AST 形态（上游 `over_clause: OVER ColId`）是 `name = Some(w)` +
/// 其余全默认；`OVER (…)` 的形态是 `name = None` + `location = '('`。两者按
/// 字段判定，保持字节位置与再次解析同构。
fn window_over_sql(n: &WindowDef) -> String {
    let name_only = n.name.is_some()
        && n.refname.is_none()
        && n.partition_clause.is_empty()
        && n.order_clause.is_empty()
        && n.frame_options == FRAMEOPTION_DEFAULTS
        && n.start_offset.is_empty()
        && n.end_offset.is_empty();
    if name_only {
        return ident(n.name.as_deref().unwrap_or_default(), IdentCtx::Column);
    }
    if n.name.is_some() {
        // 只有 `WINDOW w AS (…)` 定义节点带 name，不应出现在 OVER 位置。
        return "/* unsupported: WindowDef name in OVER */".to_string();
    }
    format!("({})", window_spec_body_sql(n))
}

/// `WINDOW <name> AS (<spec>)` 列表元素。
fn window_definition_sql(node: &Node) -> String {
    let Node::WindowDef(n) = node else {
        return unsupported(node);
    };
    let Some(name) = n.name.as_deref() else {
        return "/* unsupported: WINDOW definition without name */".to_string();
    };
    format!(
        "{} AS ({})",
        ident(name, IdentCtx::Column),
        window_spec_body_sql(n)
    )
}

/// 窗口规格括号内的部分：[refname] [PARTITION BY …] [ORDER BY …] [frame]。
fn window_spec_body_sql(n: &WindowDef) -> String {
    let mut out = String::new();
    let mut need_space = false;
    if let Some(refname) = n.refname.as_deref() {
        out.push_str(&ident(refname, IdentCtx::Column));
        need_space = true;
    }
    if !n.partition_clause.is_empty() {
        if need_space {
            out.push(' ');
        }
        out.push_str("PARTITION BY ");
        for (i, e) in n.partition_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(e));
        }
        need_space = true;
    }
    if !n.order_clause.is_empty() {
        if need_space {
            out.push(' ');
        }
        out.push_str("ORDER BY ");
        out.push_str(&sortby_list_sql(&n.order_clause));
        need_space = true;
    }
    if n.frame_options != FRAMEOPTION_DEFAULTS {
        if need_space {
            out.push(' ');
        }
        out.push_str(&window_frame_sql(n));
    }
    out
}

/// frame 子句：`ROWS|RANGE|GROUPS <bound> | BETWEEN <start> AND <end>`
/// `[EXCLUDE …]`。无法识别的位组合显式标记 unsupported。
fn window_frame_sql(n: &WindowDef) -> String {
    let opts = n.frame_options;
    let mode = match opts & (FRAMEOPTION_RANGE | FRAMEOPTION_ROWS | FRAMEOPTION_GROUPS) {
        FRAMEOPTION_RANGE => "RANGE",
        FRAMEOPTION_ROWS => "ROWS",
        FRAMEOPTION_GROUPS => "GROUPS",
        _ => return "/* unsupported: frame mode */".to_string(),
    };
    if opts & FRAMEOPTION_NONDEFAULT == 0 {
        return "/* unsupported: frame options */".to_string();
    }
    let mut out = String::from(mode);
    let start = frame_bound_sql(opts, true, &n.start_offset);
    let end = frame_bound_sql(opts, false, &n.end_offset);
    if opts & FRAMEOPTION_BETWEEN != 0 {
        let (Some(start), Some(end)) = (start, end) else {
            return "/* unsupported: frame bounds */".to_string();
        };
        out.push_str(" BETWEEN ");
        out.push_str(&start);
        out.push_str(" AND ");
        out.push_str(&end);
    } else {
        let Some(start) = start else {
            return "/* unsupported: frame bounds */".to_string();
        };
        out.push(' ');
        out.push_str(&start);
    }
    let exclude = opts
        & (FRAMEOPTION_EXCLUDE_CURRENT_ROW | FRAMEOPTION_EXCLUDE_GROUP | FRAMEOPTION_EXCLUDE_TIES);
    if exclude != 0 {
        out.push_str(" EXCLUDE ");
        out.push_str(match exclude {
            FRAMEOPTION_EXCLUDE_CURRENT_ROW => "CURRENT ROW",
            FRAMEOPTION_EXCLUDE_GROUP => "GROUP",
            FRAMEOPTION_EXCLUDE_TIES => "TIES",
            _ => return "/* unsupported: frame exclusion */".to_string(),
        });
    }
    out
}

/// 单个 frame 边界。`start=true` 读 `START_*` 位与 `startOffset`，
/// 否则读 `END_*` 位与 `endOffset`。
fn frame_bound_sql(opts: i32, start: bool, offset: &Node) -> Option<String> {
    let (unbounded_prec, unbounded_foll, current_row, offset_prec, offset_foll) = if start {
        (
            FRAMEOPTION_START_UNBOUNDED_PRECEDING,
            FRAMEOPTION_START_UNBOUNDED_FOLLOWING,
            FRAMEOPTION_START_CURRENT_ROW,
            FRAMEOPTION_START_OFFSET_PRECEDING,
            FRAMEOPTION_START_OFFSET_FOLLOWING,
        )
    } else {
        (
            FRAMEOPTION_END_UNBOUNDED_PRECEDING,
            FRAMEOPTION_END_UNBOUNDED_FOLLOWING,
            FRAMEOPTION_END_CURRENT_ROW,
            FRAMEOPTION_END_OFFSET_PRECEDING,
            FRAMEOPTION_END_OFFSET_FOLLOWING,
        )
    };
    if opts & unbounded_prec != 0 {
        Some("UNBOUNDED PRECEDING".to_string())
    } else if opts & unbounded_foll != 0 {
        Some("UNBOUNDED FOLLOWING".to_string())
    } else if opts & current_row != 0 {
        Some("CURRENT ROW".to_string())
    } else if opts & offset_prec != 0 {
        if offset.is_empty() {
            None
        } else {
            Some(format!("{} PRECEDING", expr_sql(offset)))
        }
    } else if opts & offset_foll != 0 {
        if offset.is_empty() {
            None
        } else {
            Some(format!("{} FOLLOWING", expr_sql(offset)))
        }
    } else {
        None
    }
}

/// 限定函数名：`[schema.]name`；不接受非字符串分量。
fn func_name_sql(names: &[Node]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push('.');
        }
        out.push_str(&ident(s, IdentCtx::FuncName));
    }
    Some(out)
}

/// 是否上游 `like_escape(pattern, escape)` 系统函数（`LIKE … ESCAPE …` 的产物）。
///
/// 还要求 `FuncCall.location` 与 `A_Expr.location` 相同（都是 LIKE 关键字位置），
/// 以排除用户手写的 `a LIKE pg_catalog.like_escape(b, c)`：后者按普通函数调用
/// 重建才能保住 AST 位置。
fn is_like_escape(e: &AExpr, f: &FuncCall) -> bool {
    f.args.len() == 2
        && !f.agg_star
        && f.agg_order.is_empty()
        && f.funcname.len() == 2
        && f.location == e.location
        && matches!(&f.funcname[0], Node::String(s) if s == "pg_catalog")
        && matches!(&f.funcname[1], Node::String(s) if s == "like_escape")
}

/// `A_Expr` 渲染：普通运算符（含一元）、`[NOT] IN (…)`、`[NOT] LIKE/ILIKE
/// [ESCAPE]`、`[NOT] BETWEEN [SYMMETRIC] … AND …`。
fn aexpr_sql(e: &AExpr) -> String {
    match e.kind {
        AExprKind::Op => aexpr_op_sql(e),
        AExprKind::In => aexpr_in_sql(e),
        AExprKind::Like | AExprKind::ILike => aexpr_like_sql(e),
        AExprKind::Similar => aexpr_similar_sql(e),
        AExprKind::Distinct | AExprKind::NotDistinct => aexpr_distinct_sql(e),
        AExprKind::Nullif => aexpr_nullif_sql(e),
        AExprKind::OpAny | AExprKind::OpAll => aexpr_op_any_all_sql(e),
        AExprKind::Between
        | AExprKind::NotBetween
        | AExprKind::BetweenSym
        | AExprKind::NotBetweenSym => aexpr_between_sql(e),
        _ => "/* unsupported: A_Expr kind */".to_string(),
    }
}

/// `<expr> <op> ANY|ALL (expr)` 数组形态（`a_expr subquery_Op sub_type '('
/// a_expr ')'`，第十七片）。右操作数按语法恒带括号。
fn aexpr_op_any_all_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let Some(op) = subquery_op_sql(&e.name) else {
        return "/* unsupported: ANY/ALL operator */".to_string();
    };
    let kw = if e.kind == AExprKind::OpAny { "ANY" } else { "ALL" };
    format!(
        "{} {op} {kw} ({})",
        expr_prec(&e.lexpr, PREC_OP),
        expr_sql(&e.rexpr)
    )
}

fn aexpr_op_sql(e: &AExpr) -> String {
    // 运算符名：单段 = 裸拼写；多段（`qual_Op` 的 `OPERATOR (schema.op)`，
    // 第二十二片）= `OPERATOR (schema.op)` 限定书写，否则无法再解析。
    let Some(op) = aexpr_op_render(e) else {
        return "/* unsupported: A_Expr operator */".to_string();
    };
    let prec = aexpr_prec(e);
    if e.lexpr.is_empty() {
        if e.rexpr.is_empty() {
            return "/* unsupported: A_Expr operand */".to_string();
        }
        // `OPERATOR (schema.op)` 前缀形态与操作数之间必须留空格
        // （裸单字符运算符 `-x` 保持紧排）。
        let sep = if op.ends_with(')') { " " } else { "" };
        return format!("{op}{sep}{}", expr_prec(&e.rexpr, prec));
    }
    if e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    // 非结合运算符（比较）两侧同级都要括号；左结合运算符右侧同级要括号。
    let nonassoc = prec == PREC_CMP;
    let left_parent = if nonassoc { prec + 1 } else { prec };
    format!(
        "{} {op} {}",
        expr_prec(&e.lexpr, left_parent),
        expr_prec(&e.rexpr, prec + 1)
    )
}

/// `A_Expr.name` → 运算符书写：全部为 `Node::String` 时，单段裸写、
/// 多段还原 `OPERATOR (a.b)`（末段是运算符拼写裸写，前段按标识符口径）。
fn aexpr_op_render(e: &AExpr) -> Option<String> {
    let mut parts: Vec<&str> = Vec::with_capacity(e.name.len());
    for n in &e.name {
        match n {
            Node::String(s) => parts.push(s.as_str()),
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    if parts.len() == 1 {
        return Some(parts[0].to_string());
    }
    let mut out = String::from("OPERATOR (");
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        if i + 1 == parts.len() {
            out.push_str(p);
        } else {
            out.push_str(&ident(p, IdentCtx::Column));
        }
    }
    out.push(')');
    Some(out)
}

fn aexpr_list(e: &AExpr) -> Option<&[Node]> {
    match e.rexpr.as_ref() {
        Node::List(items) => Some(items),
        _ => None,
    }
}

fn aexpr_in_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let Some(items) = aexpr_list(e) else {
        return "/* unsupported: IN without list */".to_string();
    };
    let not = if op_name(e).as_deref() == Some("<>") {
        "NOT "
    } else {
        ""
    };
    let mut out = String::new();
    out.push_str(&expr_prec(&e.lexpr, PREC_BETWEEN + 1));
    out.push(' ');
    out.push_str(not);
    out.push_str("IN (");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(item));
    }
    out.push(')');
    out
}

fn aexpr_like_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let (kw, neg) = match (e.kind, op_name(e).as_deref()) {
        (AExprKind::Like, Some("!~~")) => ("LIKE", true),
        (AExprKind::ILike, Some("!~~*")) => ("ILIKE", true),
        (AExprKind::Like, Some("~~")) => ("LIKE", false),
        (AExprKind::ILike, Some("~~*")) => ("ILIKE", false),
        _ => return "/* unsupported: LIKE operator */".to_string(),
    };
    let mut out = String::new();
    out.push_str(&expr_prec(&e.lexpr, PREC_BETWEEN + 1));
    out.push(' ');
    if neg {
        out.push_str("NOT ");
    }
    out.push_str(kw);
    out.push(' ');
    // `LIKE … ESCAPE …` 的上游产物：rexpr = like_escape(pattern, escape)。
    if let Node::FuncCall(f) = e.rexpr.as_ref() {
        if is_like_escape(e, f) {
            out.push_str(&expr_prec(&f.args[0], PREC_BETWEEN + 1));
            out.push_str(" ESCAPE ");
            out.push_str(&expr_prec(&f.args[1], PREC_BETWEEN + 1));
            return out;
        }
    }
    out.push_str(&expr_prec(&e.rexpr, PREC_BETWEEN + 1));
    out
}

/// `A_Expr { Similar }`：`a [NOT] SIMILAR TO pattern [ESCAPE escape]`。
///
/// 上游把 pattern（带 `ESCAPE` 时连同 escape）包进
/// `pg_catalog.similar_to_escape(...)`；识别该形态（与 [`is_like_escape`]
/// 同口径，要求 `FuncCall.location == A_Expr.location`）还原 SQL 语法，
/// 用户手写的同名调用按普通表达式渲染。
fn aexpr_similar_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let neg = match op_name(e).as_deref() {
        Some("~") => false,
        Some("!~") => true,
        _ => return "/* unsupported: SIMILAR TO operator */".to_string(),
    };
    let (pattern, escape): (&Node, Option<&Node>) = match e.rexpr.as_ref() {
        Node::FuncCall(f) if is_similar_escape(e, f) => {
            if f.args.len() == 2 {
                (&f.args[0], Some(&f.args[1]))
            } else {
                (&f.args[0], None)
            }
        }
        other => (other, None),
    };
    let mut out = String::new();
    out.push_str(&expr_prec(&e.lexpr, PREC_BETWEEN + 1));
    out.push(' ');
    if neg {
        out.push_str("NOT ");
    }
    out.push_str("SIMILAR TO ");
    out.push_str(&expr_prec(pattern, PREC_BETWEEN + 1));
    if let Some(esc) = escape {
        out.push_str(" ESCAPE ");
        out.push_str(&expr_prec(esc, PREC_BETWEEN + 1));
    }
    out
}

/// 是否 `a AT TIME ZONE zone` 的中缀形态（`pg_catalog.timezone` 的
/// `COERCE_SQL_SYNTAX` 两元调用）。
fn is_timezone_infix(f: &FuncCall) -> bool {
    f.funcformat == CoercionForm::SqlSyntax
        && f.args.len() == 2
        && f.funcname.len() == 2
        && matches!(&f.funcname[0], Node::String(s) if s == "pg_catalog")
        && matches!(&f.funcname[1], Node::String(s) if s == "timezone")
}

/// 是否上游 `similar_to_escape(pattern[, escape])` 系统函数
///（`SIMILAR TO` 的产物）。与 [`is_like_escape`] 同口径。
fn is_similar_escape(e: &AExpr, f: &FuncCall) -> bool {
    let args_ok = f.args.len() == 1 || f.args.len() == 2;
    args_ok
        && !f.agg_star
        && f.agg_order.is_empty()
        && f.agg_filter.is_empty()
        && f.over.is_none()
        && !f.agg_within_group
        && !f.agg_distinct
        && f.funcformat == CoercionForm::ExplicitCall
        && f.funcname.len() == 2
        && f.location == e.location
        && matches!(&f.funcname[0], Node::String(s) if s == "pg_catalog")
        && matches!(&f.funcname[1], Node::String(s) if s == "similar_to_escape")
}

/// `A_Expr { Distinct | NotDistinct }`：`a IS [NOT] DISTINCT FROM b`。
fn aexpr_distinct_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    if op_name(e).as_deref() != Some("=") {
        return "/* unsupported: DISTINCT operator */".to_string();
    }
    let neg = if e.kind == AExprKind::NotDistinct {
        " NOT"
    } else {
        ""
    };
    format!(
        "{} IS{} DISTINCT FROM {}",
        expr_prec(&e.lexpr, PREC_IS + 1),
        neg,
        expr_prec(&e.rexpr, PREC_IS + 1)
    )
}

/// `A_Expr { Nullif }`：`NULLIF(a, b)`。
fn aexpr_nullif_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    if op_name(e).as_deref() != Some("=") {
        return "/* unsupported: NULLIF operator */".to_string();
    }
    format!("NULLIF({}, {})", expr_sql(&e.lexpr), expr_sql(&e.rexpr))
}

/// `CoalesceExpr`：`COALESCE(a, b, …)`（`expr_list` 至少一元，语法保证）。
fn coalesceexpr_sql(c: &CoalesceExpr) -> String {
    if c.args.is_empty() {
        return "/* unsupported: COALESCE without args */".to_string();
    }
    let mut out = String::from("COALESCE(");
    for (i, arg) in c.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(arg));
    }
    out.push(')');
    out
}

/// `MinMaxExpr`：`GREATEST(a, b, …)` / `LEAST(a, b, …)`。
fn minmaxexpr_sql(v: &MinMaxExpr) -> String {
    if v.args.is_empty() {
        return "/* unsupported: MINMAX without args */".to_string();
    }
    let kw = match v.op {
        MinMaxOp::Greatest => "GREATEST",
        MinMaxOp::Least => "LEAST",
    };
    let mut out = format!("{kw}(");
    for (i, arg) in v.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(arg));
    }
    out.push(')');
    out
}

/// `SQLValueFunction`（第十八片）：`CURRENT_DATE` / `CURRENT_TIME[(p)]` /
/// `CURRENT_TIMESTAMP[(p)]` / `LOCALTIME[(p)]` / `LOCALTIMESTAMP[(p)]` /
/// `CURRENT_ROLE` / `CURRENT_USER` / `USER` / `SESSION_USER` /
/// `CURRENT_CATALOG` / `CURRENT_SCHEMA`。`typmod >= 0` 还原 `(p)`（`_N`
/// 形态），`typmod = -1` 不带括号；其余 typmod（手工构造）显式标记。
fn sqlvaluefunction_sql(s: &SQLValueFunction) -> String {
    let kw = match s.op {
        SQLValueFunctionOp::CurrentDate => "CURRENT_DATE".to_string(),
        SQLValueFunctionOp::CurrentTime => "CURRENT_TIME".to_string(),
        SQLValueFunctionOp::CurrentTimeN => "CURRENT_TIME".to_string(),
        SQLValueFunctionOp::CurrentTimestamp => "CURRENT_TIMESTAMP".to_string(),
        SQLValueFunctionOp::CurrentTimestampN => "CURRENT_TIMESTAMP".to_string(),
        SQLValueFunctionOp::Localtime => "LOCALTIME".to_string(),
        SQLValueFunctionOp::LocaltimeN => "LOCALTIME".to_string(),
        SQLValueFunctionOp::Localtimestamp => "LOCALTIMESTAMP".to_string(),
        SQLValueFunctionOp::LocaltimestampN => "LOCALTIMESTAMP".to_string(),
        SQLValueFunctionOp::CurrentRole => "CURRENT_ROLE".to_string(),
        SQLValueFunctionOp::CurrentUser => "CURRENT_USER".to_string(),
        SQLValueFunctionOp::User => "USER".to_string(),
        SQLValueFunctionOp::SessionUser => "SESSION_USER".to_string(),
        SQLValueFunctionOp::CurrentCatalog => "CURRENT_CATALOG".to_string(),
        SQLValueFunctionOp::CurrentSchema => "CURRENT_SCHEMA".to_string(),
    };
    let n_form = matches!(
        s.op,
        SQLValueFunctionOp::CurrentTimeN
            | SQLValueFunctionOp::CurrentTimestampN
            | SQLValueFunctionOp::LocaltimeN
            | SQLValueFunctionOp::LocaltimestampN
    );
    if s.typmod < 0 {
        if s.typmod != -1 || n_form {
            // 语法路径上：无 typmod 形态恒 -1；`_N` 形态恒为非负 Iconst。
            return "/* unsupported: SQLValueFunction typmod */".to_string();
        }
        return kw;
    }
    if !n_form {
        return "/* unsupported: SQLValueFunction typmod */".to_string();
    }
    format!("{kw}({})", s.typmod)
}

/// `XmlExpr`（第十八片）：按 op 还原原语法形态。全部是 c_expr 原子。
fn xml_expr_sql(x: &XmlExpr) -> String {
    if !x.arg_names.is_empty() {
        return "/* unsupported: XmlExpr arg_names */".to_string();
    }
    match x.op {
        XmlExprOp::IsDocument => {
            if !x.name.is_none() || !x.named_args.is_empty() || x.args.len() != 1 {
                return "/* unsupported: IS DOCUMENT shape */".to_string();
            }
            format!("{} IS DOCUMENT", expr_prec(&x.args[0], PREC_IS + 1))
        }
        XmlExprOp::IsXmlConcat => {
            if x.name.is_some() || !x.named_args.is_empty() {
                return "/* unsupported: XMLCONCAT shape */".to_string();
            }
            format!("XMLCONCAT({})", expr_list_sql(&x.args))
        }
        XmlExprOp::IsXmlElement => {
            let Some(name) = &x.name else {
                return "/* unsupported: XMLELEMENT without NAME */".to_string();
            };
            let mut out = format!("XMLELEMENT(NAME {}", ident(name, IdentCtx::Label));
            if !x.named_args.is_empty() {
                let Some(attrs) = xml_attributes_sql(&x.named_args) else {
                    return "/* unsupported: XMLELEMENT attribute */".to_string();
                };
                out.push_str(", XMLATTRIBUTES(");
                out.push_str(&attrs);
                out.push(')');
            }
            if !x.args.is_empty() {
                out.push_str(", ");
                out.push_str(&expr_list_sql(&x.args));
            }
            out.push(')');
            out
        }
        XmlExprOp::IsXmlForest => {
            if x.name.is_some() || !x.args.is_empty() {
                return "/* unsupported: XMLFOREST shape */".to_string();
            }
            if x.named_args.is_empty() {
                return "/* unsupported: XMLFOREST without attributes */".to_string();
            }
            let Some(attrs) = xml_attributes_sql(&x.named_args) else {
                return "/* unsupported: XMLFOREST attribute */".to_string();
            };
            format!("XMLFOREST({attrs})")
        }
        XmlExprOp::IsXmlParse => {
            if x.name.is_some() || !x.named_args.is_empty() || x.args.len() != 2 {
                return "/* unsupported: XMLPARSE shape */".to_string();
            }
            let opt = match x.xmloption {
                XmlOptionType::Document => "DOCUMENT",
                XmlOptionType::Content => "CONTENT",
            };
            let Some(whitespace) = bool_const_sentinel(&x.args[1]) else {
                return "/* unsupported: XMLPARSE whitespace */".to_string();
            };
            let mut out = format!("XMLPARSE({opt} {}", expr_sql(&x.args[0]));
            if whitespace {
                out.push_str(" PRESERVE WHITESPACE");
            }
            out.push(')');
            out
        }
        XmlExprOp::IsXmlPi => {
            let Some(name) = &x.name else {
                return "/* unsupported: XMLPI without NAME */".to_string();
            };
            if !x.named_args.is_empty() || x.args.len() > 1 {
                return "/* unsupported: XMLPI shape */".to_string();
            }
            let mut out = format!("XMLPI(NAME {}", ident(name, IdentCtx::Label));
            if let Some(arg) = x.args.first() {
                out.push_str(", ");
                out.push_str(&expr_sql(arg));
            }
            out.push(')');
            out
        }
        XmlExprOp::IsXmlRoot => {
            if x.name.is_some() || !x.named_args.is_empty() || x.args.len() != 3 {
                return "/* unsupported: XMLROOT shape */".to_string();
            }
            // version：`VERSION NO VALUE` 是 isnull A_Const@-1 哨兵。
            let version = if is_novalue_sentinel(&x.args[1]) {
                "VERSION NO VALUE".to_string()
            } else {
                format!("VERSION {}", expr_sql(&x.args[1]))
            };
            // standalone：XML_STANDALONE_* ival@-1 哨兵；OMITTED（缺省）省略。
            let Some(standalone) = standalone_sentinel_code(&x.args[2]) else {
                return "/* unsupported: XMLROOT standalone */".to_string();
            };
            let mut out = format!("XMLROOT({}, {}", expr_sql(&x.args[0]), version);
            match standalone {
                XML_STANDALONE_YES => out.push_str(", STANDALONE YES"),
                XML_STANDALONE_NO => out.push_str(", STANDALONE NO"),
                XML_STANDALONE_NO_VALUE => out.push_str(", STANDALONE NO VALUE"),
                XML_STANDALONE_OMITTED => {}
                _ => return "/* unsupported: XMLROOT standalone */".to_string(),
            }
            out.push(')');
            out
        }
    }
}

/// `XmlSerialize`（第十八片）：`XMLSERIALIZE(DOCUMENT|CONTENT expr AS type
/// [INDENT])`。`indent = false` 是缺省（含 `NO INDENT`），canonical 省略。
fn xml_serialize_sql(s: &XmlSerialize) -> String {
    let opt = match s.xmloption {
        XmlOptionType::Document => "DOCUMENT",
        XmlOptionType::Content => "CONTENT",
    };
    let ty = type_sql(&s.type_name);
    if ty.contains("/* unsupported") {
        return "/* unsupported: XMLSERIALIZE type */".to_string();
    }
    let mut out = format!("XMLSERIALIZE({opt} {} AS {ty}", expr_sql(&s.expr));
    if s.indent {
        out.push_str(" INDENT");
    }
    out.push(')');
    out
}

/// `expr_list` 的逗号渲染（XMLCONCAT/XMLELEMENT 内容实参）。
fn expr_list_sql(items: &[Node]) -> String {
    let mut out = String::new();
    for (i, arg) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(arg));
    }
    out
}

/// `XmlExpr.named_args`（`xml_attribute_el` 的 `ResTarget` 列表）：
/// `expr AS name` / 裸 `expr`。非 ResTarget 元素返回 `None`。
fn xml_attributes_sql(items: &[Node]) -> Option<String> {
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let Node::ResTarget(rt) = item else {
            return None;
        };
        if !rt.indirection.is_empty() {
            return None;
        }
        out.push_str(&expr_sql(&rt.val));
        if let Some(name) = &rt.name {
            out.push_str(" AS ");
            out.push_str(&ident(name, IdentCtx::Label));
        }
    }
    Some(out)
}

/// 是否 `pg_catalog.is_normalized` 的 `COERCE_SQL_SYNTAX` 形态
/// （`IS [NOT] [form] NORMALIZED` 的产物）。
fn is_is_normalized_call(f: &FuncCall) -> bool {
    f.funcname.len() == 2
        && matches!(&f.funcname[0], Node::String(s) if s == "pg_catalog")
        && matches!(&f.funcname[1], Node::String(s) if s == "is_normalized")
}

/// `IS [NOT] [form] NORMALIZED` 的还原（不含外层 NOT 时 `neg = false`）。
/// 形式实参必须是规范拼写（`NFC`/`NFD`/`NFKC`/`NFKD`，上游 C 字面量），
/// 其余（手工构造）返回 unsupported 标记。
fn is_normalized_sql(f: &FuncCall, neg: bool) -> String {
    if f.args.is_empty() || f.args.len() > 2 {
        return "/* unsupported: IS NORMALIZED shape */".to_string();
    }
    let mut out = format!("{} IS", expr_prec(&f.args[0], PREC_IS + 1));
    if neg {
        out.push_str(" NOT");
    }
    if f.args.len() == 2 {
        let Some(form) = normal_form_sql(&f.args[1]) else {
            return "/* unsupported: IS NORMALIZED form */".to_string();
        };
        out.push(' ');
        out.push_str(&form);
    }
    out.push_str(" NORMALIZED");
    out
}

/// 规范化形式常量（`makeStringConst("NFC"…)`）：仅接受上游四拼写。
fn normal_form_sql(node: &Node) -> Option<String> {
    let Node::AConst(c) = node else {
        return None;
    };
    match c.sval.as_deref() {
        Some(form @ ("NFC" | "NFD" | "NFKC" | "NFKD")) => Some(form.to_string()),
        _ => None,
    }
}

/// `makeBoolAConst(bool, -1)` 哨兵（`XMLPARSE` 的 PRESERVE/STRIP WHITESPACE
/// 标志）。非哨兵形态返回 `None`。
fn bool_const_sentinel(node: &Node) -> Option<bool> {
    let Node::AConst(c) = node else {
        return None;
    };
    if c.location != -1
        || c.isnull
        || c.ival != 0
        || c.fval.is_some()
        || c.sval.is_some()
        || c.bsval.is_some()
    {
        return None;
    }
    c.bool
}

/// `VERSION NO VALUE` 的 isnull A_Const@-1 哨兵（`XMLROOT` version）。
fn is_novalue_sentinel(node: &Node) -> bool {
    matches!(node, Node::AConst(c) if c.isnull && c.location == -1)
}

/// `STANDALONE …` 的 `makeIntConst(XML_STANDALONE_*, -1)` 哨兵
/// （`XMLROOT` standalone）。返回上游 `XmlStandaloneType` 序号。
fn standalone_sentinel_code(node: &Node) -> Option<i64> {
    let Node::AConst(c) = node else {
        return None;
    };
    if c.location != -1
        || c.isnull
        || c.fval.is_some()
        || c.sval.is_some()
        || c.bool.is_some()
        || c.bsval.is_some()
    {
        return None;
    }
    if (XML_STANDALONE_YES..=XML_STANDALONE_OMITTED).contains(&c.ival) {
        Some(c.ival)
    } else {
        None
    }
}
/// `NamedArgExpr`：`name => value`（上游 ruleutils 形态；`:=`/`=>` 同 AST，
/// canonical 统一 `=>`）。
fn named_arg_sql(na: &NamedArgExpr) -> String {
    format!(
        "{} => {}",
        ident(&na.name, IdentCtx::FuncName),
        expr_sql(&na.arg)
    )
}


/// `COERCE_SQL_SYNTAX` 的 `FuncCall`：`func_expr_common_subexpr` 产出的
/// SQL 专用语法形态。返回 `None` 表示形态不符（无法无损重建）。
///
/// 上游实参排布（见 gram.y）：
/// - `timezone(zone, expr)` ← `expr AT TIME ZONE zone`；
/// - `extract(field_const, expr)` ← `EXTRACT(field FROM expr)`；
/// - `substring(a, b[, c])` ← `SUBSTRING(a FROM b [FOR c])`；
///   `substring(a, 1, int4-cast)` 是 `SUBSTRING(a FOR x)` 的哨兵形态；
/// - `btrim/ltrim/rtrim(x[, chars])` ← `TRIM([BOTH|LEADING|TRAILING]
///   [chars] FROM) x`（2 元时 `chars` 在末尾）；
/// - `position(haystack, needle)` ← `POSITION(needle IN haystack)`（反转）；
/// - `overlay(a, b, c[, d])` ← `OVERLAY(a PLACING b FROM c [FOR d])`。
fn sql_syntax_funccall_sql(f: &FuncCall) -> Option<String> {
    let name = match &f.funcname[..] {
        [Node::String(s), Node::String(name)] if s == "pg_catalog" => name.as_str(),
        _ => return None,
    };
    match (name, f.args.len()) {
        ("timezone", 2) => Some(format!(
            "{} AT TIME ZONE {}",
            expr_prec(&f.args[1], PREC_AT),
            expr_prec(&f.args[0], PREC_AT + 1)
        )),
        ("extract", 2) => {
            let field = extract_field_sql(&f.args[0])?;
            Some(format!(
                "EXTRACT({field} FROM {})",
                expr_sql(&f.args[1])
            ))
        }
        ("substring", 2) => Some(format!(
            "SUBSTRING({} FROM {})",
            expr_sql(&f.args[0]),
            expr_sql(&f.args[1])
        )),
        ("substring", 3) => {
            // `SUBSTRING(a FOR x)` 的上游哨兵形态：makeIntConst(1, -1) +
            // makeTypeCast(x, SystemTypeName("int4"), -1)。
            if is_substring_for_sentinel(&f.args[1], &f.args[2]) {
                Some(format!(
                    "SUBSTRING({} FOR {})",
                    expr_sql(&f.args[0]),
                    expr_sql(cast_arg(&f.args[2]))
                ))
            } else {
                Some(format!(
                    "SUBSTRING({} FROM {} FOR {})",
                    expr_sql(&f.args[0]),
                    expr_sql(&f.args[1]),
                    expr_sql(&f.args[2])
                ))
            }
        }
        ("btrim", 1) | ("ltrim", 1) | ("rtrim", 1) | ("btrim", 2) | ("ltrim", 2)
        | ("rtrim", 2) => {
            let spec = match name {
                "btrim" => "",
                "ltrim" => "LEADING ",
                _ => "TRAILING ",
            };
            let body = if f.args.len() == 2 {
                // `TRIM(chars FROM x)`：实参排布为 [x, chars]。
                format!(
                    "{spec}{} FROM {}",
                    expr_sql(&f.args[1]),
                    expr_sql(&f.args[0])
                )
            } else {
                format!("{spec}{}", expr_sql(&f.args[0]))
            };
            Some(format!("TRIM({body})"))
        }
        ("position", 2) => Some(format!(
            "POSITION({} IN {})",
            expr_sql(&f.args[1]),
            expr_sql(&f.args[0])
        )),
        ("overlay", 3) => Some(format!(
            "OVERLAY({} PLACING {} FROM {})",
            expr_sql(&f.args[0]),
            expr_sql(&f.args[1]),
            expr_sql(&f.args[2])
        )),
        ("overlay", 4) => Some(format!(
            "OVERLAY({} PLACING {} FROM {} FOR {})",
            expr_sql(&f.args[0]),
            expr_sql(&f.args[1]),
            expr_sql(&f.args[2]),
            expr_sql(&f.args[3])
        )),
        // 第十八片：`COLLATION FOR (x)`（上游函数名 pg_collation_for）。
        ("pg_collation_for", 1) => Some(format!("COLLATION FOR ({})", expr_sql(&f.args[0]))),
        // `NORMALIZE(x[, form])`。
        ("normalize", 1) => Some(format!("NORMALIZE({})", expr_sql(&f.args[0]))),
        ("normalize", 2) => {
            let Some(form) = normal_form_sql(&f.args[1]) else {
                return None;
            };
            Some(format!("NORMALIZE({}, {form})", expr_sql(&f.args[0])))
        }
        // `x IS [form] NORMALIZED`（`NOT` 形态在 boolexpr NOT 里按同位置识别）。
        ("is_normalized", 1) | ("is_normalized", 2) => Some(is_normalized_sql(f, false)),
        // `XMLEXISTS(x PASSING y)`（BY REF/VALUE 装饰仅语法，AST 无痕）。
        ("xmlexists", 2) => Some(format!(
            "XMLEXISTS({} PASSING {})",
            expr_sql(&f.args[0]),
            expr_sql(&f.args[1])
        )),
        // `SYSTEM_USER`（SQLValueFunction 族外的特例，PG 16 用 FuncCall 表达）。
        ("system_user", 0) => Some("SYSTEM_USER".to_string()),
        _ => None,
    }
}

/// 哨兵第二实参：`makeIntConst(1, -1)`（其余值字段必须全空）。
fn is_substring_for_sentinel(mid: &Node, last: &Node) -> bool {
    let Node::AConst(c) = mid else {
        return false;
    };
    if c.ival != 1
        || c.isnull
        || c.fval.is_some()
        || c.sval.is_some()
        || c.bool.is_some()
        || c.bsval.is_some()
        || c.location != -1
    {
        return false;
    }
    let Node::TypeCast(t) = last else {
        return false;
    };
    t.location == -1
        && t.type_name.typemod == -1
        && t.type_name.typmods.is_empty()
        && t.type_name.array_bounds.is_empty()
        && !t.type_name.setof
        && !t.type_name.pct_type
        && t.type_name.type_oid == 0
        && t.type_name.names
            == (vec![
                Node::String("pg_catalog".to_string()),
                Node::String("int4".to_string()),
            ])
}

/// 哨兵 TypeCast 的被转换表达式。
fn cast_arg(node: &Node) -> &Node {
    match node {
        Node::TypeCast(t) => t.arg.as_ref(),
        other => other,
    }
}

/// EXTRACT 的字段名：关键字/标识符形态裸写（lexer 会把裸标识符折叠为小写，
/// 已是小写标识符时再解析不变），其余渲染为字符串字面量（`Sconst` 路径
/// 原样保留内容）。
fn extract_field_sql(node: &Node) -> Option<String> {
    let Node::AConst(c) = node else {
        return None;
    };
    let s = c.sval.as_ref()?;
    let ident_like = !s.is_empty()
        && s.chars().next().is_some_and(|ch| ch == '_' || ch.is_ascii_lowercase())
        && s.chars()
            .all(|ch| ch == '_' || ch == '$' || ch.is_ascii_lowercase() || ch.is_ascii_digit());
    if ident_like {
        Some(s.clone())
    } else {
        Some(format!("'{}'", s.replace('\'', "''")))
    }
}

fn aexpr_between_sql(e: &AExpr) -> String {
    if e.lexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let Some(items) = aexpr_list(e) else {
        return "/* unsupported: BETWEEN without list */".to_string();
    };
    if items.len() != 2 {
        return "/* unsupported: BETWEEN arity */".to_string();
    }
    let kw = match e.kind {
        AExprKind::Between => "BETWEEN",
        AExprKind::NotBetween => "NOT BETWEEN",
        AExprKind::BetweenSym => "BETWEEN SYMMETRIC",
        AExprKind::NotBetweenSym => "NOT BETWEEN SYMMETRIC",
        _ => return "/* unsupported: A_Expr kind */".to_string(),
    };
    format!(
        "{} {kw} {} AND {}",
        expr_prec(&e.lexpr, PREC_BETWEEN + 1),
        expr_prec(&items[0], PREC_BETWEEN + 1),
        expr_prec(&items[1], PREC_BETWEEN + 1)
    )
}

/// FROM 项：裸表（`RangeVar`，可带别名）、FROM 子查询（`RangeSubselect`）
/// 或连接树（`JoinExpr`）。
fn from_item_sql(node: &Node) -> String {
    match node {
        Node::RangeVar(rv) => rangevar_sql(rv),
        Node::RangeSubselect(sub) => rangesubselect_sql(sub),
        Node::JoinExpr(j) => join_sql(j),
        Node::RangeFunction(rf) => rangefunction_sql(rf),
        Node::RangeTableSample(ts) => range_table_sample_sql(ts),
        Node::RangeTableFunc(rt) => range_table_func_sql(rt),
        other => unsupported(other),
    }
}

/// `RangeSubselect`：`[LATERAL] (subquery) [AS alias [(cols)]]`。
///
/// `LATERAL` 自第十九片起直译（`table_ref: LATERAL_P select_with_parens …`），
/// 按前缀还原；别名统一渲染为 `AS`，列别名表渲染为 `(c1, c2)`。
fn rangesubselect_sql(sub: &RangeSubselect) -> String {
    let Node::SelectStmt(sel) = sub.subquery.as_ref() else {
        return "/* unsupported: RangeSubselect without SELECT */".to_string();
    };
    let mut out = String::new();
    if sub.lateral {
        out.push_str("LATERAL ");
    }
    out.push('(');
    out.push_str(&select_sql(sel));
    out.push(')');
    if let Some(a) = &sub.alias {
        out.push_str(" AS ");
        out.push_str(&ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(&alias_colnames_sql(&a.colnames));
        }
    }
    out
}

/// 别名列名表 → ` (c1, c2)`（元素必须为 `Node::String`；异常元素在调用处
/// 由各自函数标记，这里遇到即 `None`）。
fn alias_colnames_sql(colnames: &[Node]) -> String {
    let mut out = String::from(" (");
    for (i, c) in colnames.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match c {
            Node::String(s) => out.push_str(&ident(s, IdentCtx::Column)),
            other => {
                out.push_str(&unsupported(other));
            }
        }
    }
    out.push(')');
    out
}

/// `JoinExpr` → SQL。
///
/// - 连接别名：`(<连接树>) AS x`（上游只允许括号形式挂别名）；
/// - `NATURAL` 与 `USING` 自本片起支持；`NATURAL` 不渲染 `quals`/`USING`，
///   `USING` 渲染列名与可选 `AS alias`。字段组合非法（例如同时 NATURAL +
///   USING、USING 无列名）时输出 unsupported 标记，绝不静默丢列匹配语义。
fn join_sql(j: &JoinExpr) -> String {
    if j.is_natural && (!j.using_clause.is_empty() || j.join_using_alias.is_some()) {
        return "/* unsupported: JoinExpr NATURAL/USING */".to_string();
    }
    let mut out = join_core_sql(j);
    if let Some(a) = &j.alias {
        out = format!("({}) AS {}", out, ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(&alias_colnames_sql(&a.colnames));
        }
    }
    out
}

/// 连接主体：`larg [NATURAL] <JOIN> rarg {ON quals | USING (cols) [AS alias]}`
/// （不含连接别名）。
///
/// 关键字口径（AST 不记录 `INNER`/`OUTER` 噪音词，canonical 化）：
/// `Inner` → `JOIN`，`Left`→`LEFT JOIN`，`Right` → `RIGHT JOIN`，
/// `Full` → `FULL JOIN`，`Cross` → `CROSS JOIN`（无 `ON`）。
fn join_core_sql(j: &JoinExpr) -> String {
    let mut out = join_operand_sql(&j.larg, false);
    out.push(' ');
    if j.is_natural {
        out.push_str("NATURAL ");
    }
    out.push_str(match j.jointype {
        JoinType::Inner => "JOIN",
        JoinType::Left => "LEFT JOIN",
        JoinType::Right => "RIGHT JOIN",
        JoinType::Full => "FULL JOIN",
        JoinType::Cross => "CROSS JOIN",
    });
    out.push(' ');
    out.push_str(&join_operand_sql(&j.rarg, true));
    if j.is_natural {
        if !j.quals.is_empty() {
            out.push_str(" /* unsupported: NATURAL JOIN quals */");
        }
    } else if !j.using_clause.is_empty() {
        out.push_str(" USING (");
        let mut ok = true;
        for (i, col) in j.using_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match col {
                Node::String(name) => out.push_str(&ident(name, IdentCtx::Column)),
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            return "/* unsupported: JOIN USING columns */".to_string();
        }
        out.push(')');
        if let Some(a) = &j.join_using_alias {
            out.push_str(" AS ");
            out.push_str(&ident(&a.aliasname, IdentCtx::Column));
            if !a.colnames.is_empty() {
                out.push_str(&alias_colnames_sql(&a.colnames));
            }
        }
    } else if j.join_using_alias.is_some() {
        out.push_str(" /* unsupported: join_using_alias without USING */");
    } else if j.jointype == JoinType::Cross {
        if !j.quals.is_empty() {
            out.push_str(" /* unsupported: CROSS JOIN quals */");
        }
    } else if j.quals.is_empty() {
        out.push_str(" /* unsupported: JOIN without ON */");
    } else {
        out.push_str(" ON ");
        out.push_str(&expr_sql(&j.quals));
    }
    out
}

/// 连接操作数。`JOIN` 左结合，因此：
/// - 右子树是连接树时**必须加括号**（否则会变成左深树）；
/// - 左子树是连接树时无需括号（再解析仍是同一棵左深树），但带连接别名的
///   子树由 [`join_sql`] 自行包成 `(…) AS alias`。
fn join_operand_sql(node: &Node, right: bool) -> String {
    match node {
        Node::JoinExpr(j) if j.alias.is_some() => join_sql(j),
        Node::JoinExpr(j) if right => format!("({})", join_core_sql(j)),
        Node::JoinExpr(j) => join_core_sql(j),
        other => from_item_sql(other),
    }
}

/// `RangeVar`：`[ONLY] [catalog.][schema.]relname [AS alias]`。
///
/// `inh = false` 只来自 `extended_relation_expr` 的 `ONLY` 形态；重建为
/// `ONLY` 前缀才能再解析出相同 AST。别名统一渲染为 `AS`（`alias_clause`
/// 的 `AS ColId` / `ColId` 语义等价）。
fn rangevar_sql(rv: &RangeVar) -> String {
    let mut out = String::new();
    if !rv.inh {
        out.push_str("ONLY ");
    }
    if let Some(c) = &rv.catalogname {
        out.push_str(&ident(c, IdentCtx::Column));
        out.push('.');
    }
    if let Some(s) = &rv.schemaname {
        out.push_str(&ident(s, IdentCtx::Column));
        out.push('.');
    }
    out.push_str(&ident(&rv.relname, IdentCtx::Column));
    if let Some(a) = &rv.alias {
        out.push_str(" AS ");
        out.push_str(&ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(&alias_colnames_sql(&a.colnames));
        }
    }
    out
}

/// `A_Const`：按 `isnull` / bool / sval / fval / bsval / ival 的优先级取唯一
/// 有效值（见 `ast::AConst` 的不变量）。
fn aconst_sql(c: &AConst) -> String {
    if c.isnull {
        return "NULL".to_string();
    }
    if let Some(b) = c.bool {
        return if b { "TRUE" } else { "FALSE" }.to_string();
    }
    if let Some(s) = &c.sval {
        return quoted_string(s);
    }
    if let Some(f) = &c.fval {
        // FCONST 原文（如 `1.5` / `1e3`）：原样回写即可再解析为同一字面量。
        return f.clone();
    }
    if let Some(b) = &c.bsval {
        return bit_string_sql(b);
    }
    c.ival.to_string()
}

/// 位串：`bsval` 保留词法前缀（`b0101` / `x1f`），重建为大写前缀形态。
fn bit_string_sql(v: &str) -> String {
    if let Some(rest) = v.strip_prefix('b').or_else(|| v.strip_prefix('B')) {
        format!("B'{rest}'")
    } else if let Some(rest) = v.strip_prefix('x').or_else(|| v.strip_prefix('X')) {
        format!("X'{rest}'")
    } else {
        format!("/* unsupported: bit string {v:?} */")
    }
}

fn columnref_sql(c: &ColumnRef) -> String {
    if c.fields.is_empty() {
        return "/* unsupported: empty ColumnRef */".to_string();
    }
    let mut out = String::new();
    for (i, f) in c.fields.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        match f {
            Node::String(s) => out.push_str(&ident(s, IdentCtx::Column)),
            Node::AStar => out.push('*'),
            other => out.push_str(&unsupported(other)),
        }
    }
    out
}

/// 字符串字面量：单引号加倍（standard_conforming_strings=true，反斜杠原样）。
fn quoted_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    out.push_str(&s.replace('\'', "''"));
    out.push('\'');
    out
}

/// 标识符出现的语法位置：决定哪些关键字可以裸写（不改变再解析结果）。
#[derive(Clone, Copy)]
enum IdentCtx {
    /// 列引用字段：`ColId` 只接受 IDENT / unreserved / col_name 关键字。
    Column,
    /// `AS` 后的别名：`ColLabel` 接受全部关键字。
    Label,
    /// 函数名分量：`type_function_name` 接受 IDENT / unreserved /
    /// type_func_name 关键字。
    FuncName,
}

/// 标识符：可安全不加引号的形态才裸写；其余加双引号。
///
/// 关键字按上下文区分：`ColId` 不接受 reserved/type_func_name 关键字，
/// `ColLabel` 接受全部。裸写时词法器给出的 `keyword` 值就是 kwlist 规范
/// 小写拼写，与 AST 中的名字一致，因此 roundtrip 不会改变 AST（含字节位置）。
fn ident(name: &str, ctx: IdentCtx) -> String {
    if is_simple_ident(name) {
        match keyword_category(name) {
            None => return name.to_string(),
            Some(category) => {
                let bare_ok = match ctx {
                    IdentCtx::Column => {
                        matches!(category, "UNRESERVED_KEYWORD" | "COL_NAME_KEYWORD")
                    }
                    IdentCtx::Label => true,
                    IdentCtx::FuncName => {
                        matches!(category, "UNRESERVED_KEYWORD" | "TYPE_FUNC_NAME_KEYWORD")
                    }
                };
                if bare_ok {
                    return name.to_string();
                }
            }
        }
    }
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn is_simple_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$')
}

fn keyword_category(s: &str) -> Option<&'static str> {
    KEYWORDS
        .iter()
        .find(|(word, _, _, _)| *word == s)
        .map(|(_, _, category, _)| *category)
}

// ------------------------------------------------------ 第二十七片：角色/权限/安全族

/// 角色列表（`role_list`/`grantee_list`，元素 `Node::RoleSpec`）。
fn role_list_sql(roles: &[Node]) -> String {
    let mut parts = Vec::with_capacity(roles.len());
    for r in roles {
        let Node::RoleSpec(spec) = r else {
            continue;
        };
        parts.push(role_spec_sql(spec));
    }
    parts.join(", ")
}

/// `CreateRoleStmt`/`AlterRoleStmt` 的单个选项 `DefElem` → canonical 片段。
/// `member_keyword`：`rolemembers` 的还原拼写（CREATE 族 = `ROLE`，
/// ALTER 族 = `USER`——同一 defname 按语句族取本族书写形式）。
fn role_option_sql(defname: &str, arg: &Node, member_keyword: &str) -> Option<String> {
    let flag = |arg: &Node| -> Option<bool> {
        let Node::AConst(c) = arg else {
            return None;
        };
        c.bool
    };
    match defname {
        "superuser" => Some(if flag(arg)? { "SUPERUSER" } else { "NOSUPERUSER" }.to_string()),
        "createrole" => Some(if flag(arg)? { "CREATEROLE" } else { "NOCREATEROLE" }.to_string()),
        "isreplication" => {
            Some(if flag(arg)? { "REPLICATION" } else { "NOREPLICATION" }.to_string())
        }
        "createdb" => Some(if flag(arg)? { "CREATEDB" } else { "NOCREATEDB" }.to_string()),
        "canlogin" => Some(if flag(arg)? { "LOGIN" } else { "NOLOGIN" }.to_string()),
        "bypassrls" => Some(if flag(arg)? { "BYPASSRLS" } else { "NOBYPASSRLS" }.to_string()),
        "inherit" => Some(if flag(arg)? { "INHERIT" } else { "NOINHERIT" }.to_string()),
        "password" => match arg {
            Node::AConst(c) => match &c.sval {
                Some(s) => Some(format!("PASSWORD {}", quoted_string(s))),
                _ => None,
            },
            Node::Empty => Some("PASSWORD NULL".to_string()),
            _ => None,
        },
        "connectionlimit" => {
            let Node::AConst(c) = arg else { return None };
            Some(format!("CONNECTION LIMIT {}", c.ival))
        }
        "validUntil" => {
            let Node::AConst(c) = arg else { return None };
            let s = c.sval.as_deref()?;
            Some(format!("VALID UNTIL {}", quoted_string(s)))
        }
        "rolemembers" => {
            let Node::List(roles) = arg else { return None };
            Some(format!("{} {}", member_keyword, role_list_sql(roles)))
        }
        "addroleto" => {
            let Node::List(roles) = arg else { return None };
            Some(format!("IN ROLE {}", role_list_sql(roles)))
        }
        "adminmembers" => {
            let Node::List(roles) = arg else { return None };
            Some(format!("ADMIN {}", role_list_sql(roles)))
        }
        "sysid" => {
            let Node::AConst(c) = arg else { return None };
            Some(format!("SYSID {}", c.ival))
        }
        _ => None,
    }
}

/// `CREATE ROLE|USER|GROUP <role> [options…]`。选项按书写顺序还原。
fn create_role_sql(n: &CreateRoleStmt) -> String {
    let keyword = match n.stmt_type {
        RoleStmtType::Role => "ROLE",
        RoleStmtType::User => "USER",
        RoleStmtType::Group => "GROUP",
    };
    let mut out = format!("CREATE {} {}", keyword, ident(&n.role, IdentCtx::Column));
    for opt in &n.options {
        let Node::DefElem(d) = opt else {
            return "/* unsupported: CreateRoleStmt option */".to_string();
        };
        let Some(piece) = role_option_sql(&d.defname, &d.arg, "ROLE") else {
            return "/* unsupported: CreateRoleStmt option name */".to_string();
        };
        out.push(' ');
        out.push_str(&piece);
    }
    out
}

/// `ALTER ROLE|USER <rolespec> [options…]`（上游无 stmt_type——`ALTER ROLE`
/// 与 `ALTER USER` 同 AST，canonical 取短形 `ALTER ROLE`；`rolemembers`
/// 按 ALTER 族书写形式还原为 `USER`）。
fn alter_role_sql(n: &AlterRoleStmt) -> String {
    // ALTER GROUP g1 {ADD|DROP} USER r1, r2 上游同产出 AlterRoleStmt
    // （action=+1/-1，唯一 option = rolemembers，location 锚在 role_list
    // 起点）。canonical 按 action/location 还原 ALTER GROUP 书写形态：
    // action=-1 必为 DROP；action=+1 且 DefElem.location 与首角色名
    // 同位（@6）判为 ADD（ALTER ROLE … USER 的 location 锚在 USER 关键字）。
    let group_member_roles = if n.action == -1 {
        Some("DROP")
    } else if n.action == 1 && n.options.len() == 1 {
        let Node::DefElem(d) = &n.options[0] else {
            return "/* unsupported: AlterRoleStmt option */".to_string();
        };
        if d.defname == "rolemembers" {
            let first_loc = match d.arg.as_ref() {
                Node::List(roles) => roles.first().and_then(|r| match r {
                    Node::RoleSpec(spec) => Some(spec.location),
                    _ => None,
                }),
                _ => None,
            };
            if first_loc == Some(d.location) {
                Some("ADD")
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    if let Some(verb) = group_member_roles {
        let Node::DefElem(d) = &n.options[0] else {
            return "/* unsupported: AlterRoleStmt option */".to_string();
        };
        let Node::List(roles) = d.arg.as_ref() else {
            return "/* unsupported: AlterRoleStmt rolemembers */".to_string();
        };
        let mut rendered = Vec::with_capacity(roles.len());
        for r in roles {
            let Node::RoleSpec(spec) = r else {
                return "/* unsupported: AlterRoleStmt rolemembers */".to_string();
            };
            rendered.push(role_spec_sql(spec));
        }
        return format!(
            "ALTER GROUP {} {verb} USER {}",
            role_spec_sql(&n.role),
            rendered.join(", ")
        );
    }
    if n.action != 1 {
        return "/* unsupported: AlterRoleStmt action */".to_string();
    }
    let mut out = format!("ALTER ROLE {}", role_spec_sql(&n.role));
    for opt in &n.options {
        let Node::DefElem(d) = opt else {
            return "/* unsupported: AlterRoleStmt option */".to_string();
        };
        let Some(piece) = role_option_sql(&d.defname, &d.arg, "USER") else {
            return "/* unsupported: AlterRoleStmt option name */".to_string();
        };
        out.push(' ');
        out.push_str(&piece);
    }
    out
}

/// `ALTER ROLE <rolespec>|ALL [IN DATABASE db] SET|RESET …`（setstmt 复用
/// 第二十片的 `VariableSetStmt` 渲染）。
fn alter_role_set_sql(n: &AlterRoleSetStmt) -> String {
    let mut out = String::from("ALTER ROLE ");
    match &n.role {
        Some(r) => out.push_str(&role_spec_sql(r)),
        None => out.push_str("ALL"),
    }
    if let Some(db) = &n.database {
        out.push_str(" IN DATABASE ");
        out.push_str(&ident(db, IdentCtx::Column));
    }
    let Node::VariableSetStmt(set) = n.setstmt.as_ref() else {
        return "/* unsupported: AlterRoleSetStmt setstmt */".to_string();
    };
    out.push(' ');
    out.push_str(&variable_set_sql(set));
    out
}

/// `AccessPriv` 列表 → canonical 权限清单（空列表 = `ALL`）。
fn privileges_sql(privs: &[Node]) -> String {
    if privs.is_empty() {
        return "ALL".to_string();
    }
    let mut parts = Vec::with_capacity(privs.len());
    for p in privs {
        let Node::AccessPriv(ap) = p else {
            continue;
        };
        match &ap.priv_name {
            None => {
                // `ALL (cols)` 形态。
                if ap.cols.is_empty() {
                    parts.push("ALL".to_string());
                } else {
                    parts.push(format!("ALL ({})", column_list_sql(&ap.cols)));
                }
            }
            Some(name) => {
                let keyword = privilege_keyword_sql(name);
                if ap.cols.is_empty() {
                    parts.push(keyword);
                } else {
                    parts.push(format!("{} ({})", keyword, column_list_sql(&ap.cols)));
                }
            }
        }
    }
    parts.join(", ")
}

/// `NumericOnly`（LARGE OBJECT 目标 / SECURITY LABEL 对象）：
/// SignedIconst → 十进制串、FCONST → 原文拼写（重解析同形）。
fn numeric_only_sql(c: &AConst) -> String {
    if let Some(f) = &c.fval {
        return f.clone();
    }
    c.ival.to_string()
}

/// 权限名的 canonical 拼写：语法关键字取关键字形态（大小写不敏感，重解析
/// 仍得小写规范拼写；均在 ColId 的 unreserved/col_name 关键字类别内）；
/// 其余按标识符/引号还原。
fn privilege_keyword_sql(name: &str) -> String {
    match name {
        "select" => "SELECT".to_string(),
        "references" => "REFERENCES".to_string(),
        "create" => "CREATE".to_string(),
        "update" => "UPDATE".to_string(),
        "delete" => "DELETE".to_string(),
        "insert" => "INSERT".to_string(),
        "usage" => "USAGE".to_string(),
        "trigger" => "TRIGGER".to_string(),
        "execute" => "EXECUTE".to_string(),
        "truncate" => "TRUNCATE".to_string(),
        "read" => "READ".to_string(),
        "write" => "WRITE".to_string(),
        "set" => "SET".to_string(),
        "maintain" => "MAINTAIN".to_string(),
        "temporary" => "TEMPORARY".to_string(),
        "temp" => "TEMP".to_string(),
        "connect" => "CONNECT".to_string(),
        "alter system" => "ALTER SYSTEM".to_string(),
        other => ident(other, IdentCtx::Column),
    }
}

/// `GrantStmt` 目标段：`objtype` 关键字 + 对象列表（或 `ALL … IN SCHEMA` /
/// 默认权限的复数关键字）。
fn grant_target_sql(n: &GrantStmt) -> String {
    match n.targtype {
        GrantTargetType::AllInSchema => {
            let keyword = match n.objtype {
                ObjectType::Table => "TABLES",
                ObjectType::Sequence => "SEQUENCES",
                ObjectType::Function => "FUNCTIONS",
                ObjectType::Procedure => "PROCEDURES",
                ObjectType::Routine => "ROUTINES",
                _ => return "/* unsupported: GrantStmt ALL IN SCHEMA object */".to_string(),
            };
            let mut schemas = Vec::with_capacity(n.objects.len());
            for o in &n.objects {
                let Node::String(s) = o else {
                    return "/* unsupported: GrantStmt schema name */".to_string();
                };
                schemas.push(ident(s, IdentCtx::Column));
            }
            format!("ALL {} IN SCHEMA {}", keyword, schemas.join(", "))
        }
        GrantTargetType::Defaults => {
            let keyword = match n.objtype {
                ObjectType::Table => "TABLES",
                // 上游 ROUTINES 与 FUNCTIONS 同映射 OBJECT_FUNCTION，AST
                // 不保留拼写——canonical 取 FUNCTIONS。
                ObjectType::Function => "FUNCTIONS",
                ObjectType::Sequence => "SEQUENCES",
                ObjectType::Type => "TYPES",
                ObjectType::Schema => "SCHEMAS",
                _ => return "/* unsupported: GrantStmt defaults object */".to_string(),
            };
            keyword.to_string()
        }
        GrantTargetType::Object => {
            let mut objs = Vec::with_capacity(n.objects.len());
            for o in &n.objects {
                match o {
                    Node::RangeVar(rv) => objs.push(rel_name_sql(rv)),
                    Node::ObjectWithArgs(owa) => {
                        let Some(sig) = func_with_argtypes_sql(owa) else {
                            return "/* unsupported: GrantStmt function */".to_string();
                        };
                        objs.push(sig);
                    }
                    Node::String(s) => {
                        // PARAMETER 目标的 `parameter_name` 允许 `a.b` 点分
                        // 拼接（上游 psprintf）；各段都是简单标识符时按点分
                        // 裸写还原（重解析经 `'.' ColId` 臂得同一拼接串）。
                        if s.contains('.') && s.split('.').all(is_simple_ident) {
                            objs.push(s.clone());
                        } else {
                            objs.push(ident(s, IdentCtx::Column));
                        }
                    }
                    Node::List(parts) => {
                        // any_name_list（DOMAIN/TYPE 目标）：点分限定名。
                        let Some(name) = name_list_sql(parts) else {
                            return "/* unsupported: GrantStmt name */".to_string();
                        };
                        objs.push(name);
                    }
                    Node::AConst(c) => objs.push(numeric_only_sql(c)),
                    _ => return "/* unsupported: GrantStmt object */".to_string(),
                }
            }
            // `qualified_name_list` 直排形态等价 `TABLE` 关键字形态（上游同
            // objtype），canonical 取裸形态。
            let keyword = match n.objtype {
                ObjectType::Table => "",
                ObjectType::Sequence => "SEQUENCE ",
                ObjectType::Fdw => "FOREIGN DATA WRAPPER ",
                ObjectType::ForeignServer => "FOREIGN SERVER ",
                ObjectType::Function => "FUNCTION ",
                ObjectType::Procedure => "PROCEDURE ",
                ObjectType::Routine => "ROUTINE ",
                ObjectType::Database => "DATABASE ",
                ObjectType::Domain => "DOMAIN ",
                ObjectType::Language => "LANGUAGE ",
                ObjectType::LargeObject => "LARGE OBJECT ",
                ObjectType::ParameterAcl => "PARAMETER ",
                ObjectType::Schema => "SCHEMA ",
                ObjectType::Tablespace => "TABLESPACE ",
                ObjectType::Type => "TYPE ",
                _ => return "/* unsupported: GrantStmt object type */".to_string(),
            };
            format!("{}{}", keyword, objs.join(", "))
        }
    }
}

/// `GRANT|REVOKE … ON … TO|FROM … [WITH GRANT OPTION] [GRANTED BY …]
/// [CASCADE]`（`ALTER DEFAULT PRIVILEGES` 的 `DefACLAction` 同节点复用）。
fn grant_sql(n: &GrantStmt) -> String {
    let mut out = if n.is_grant {
        String::from("GRANT ")
    } else if n.grant_option {
        String::from("REVOKE GRANT OPTION FOR ")
    } else {
        String::from("REVOKE ")
    };
    out.push_str(&privileges_sql(&n.privileges));
    out.push_str(" ON ");
    out.push_str(&grant_target_sql(n));
    if n.is_grant {
        out.push_str(" TO ");
    } else {
        out.push_str(" FROM ");
    }
    out.push_str(&role_list_sql(&n.grantees));
    if n.is_grant && n.grant_option {
        out.push_str(" WITH GRANT OPTION");
    }
    if let Node::RoleSpec(grantor) = n.grantor.as_ref() {
        out.push_str(" GRANTED BY ");
        out.push_str(&role_spec_sql(grantor));
    }
    if !n.is_grant && n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `GRANT|REVOKE role[, …] TO|FROM role[, …] [WITH opts] [GRANTED BY …]
/// [CASCADE]`。注意上游 `granted_roles` 承载的是 `privilege_list` 产物
/// （`AccessPriv`，角色名在 `priv_name`），镜像照录。
fn grant_role_sql(n: &GrantRoleStmt) -> String {
    let mut out = String::from(if n.is_grant { "GRANT " } else { "REVOKE " });
    if !n.is_grant && !n.opt.is_empty() {
        // 上游仅 `REVOKE <ColId> OPTION FOR …` 一种 opt 形态（值恒 false）。
        let Node::DefElem(d) = &n.opt[0] else {
            return "/* unsupported: GrantRoleStmt option */".to_string();
        };
        out.push_str(&ident(&d.defname, IdentCtx::Column));
        out.push_str(" OPTION FOR ");
    }
    let mut granted = Vec::with_capacity(n.granted_roles.len());
    for r in &n.granted_roles {
        let Node::AccessPriv(ap) = r else {
            return "/* unsupported: GrantRoleStmt granted role */".to_string();
        };
        let Some(name) = &ap.priv_name else {
            return "/* unsupported: GrantRoleStmt role name */".to_string();
        };
        granted.push(ident(name, IdentCtx::Column));
    }
    out.push_str(&granted.join(", "));
    if n.is_grant {
        out.push_str(" TO ");
    } else {
        out.push_str(" FROM ");
    }
    out.push_str(&role_list_sql(&n.grantee_roles));
    if n.is_grant && !n.opt.is_empty() {
        let mut opts = Vec::with_capacity(n.opt.len());
        for o in &n.opt {
            let Node::DefElem(d) = o else {
                return "/* unsupported: GrantRoleStmt option */".to_string();
            };
            let Node::AConst(c) = d.arg.as_ref() else {
                return "/* unsupported: GrantRoleStmt option value */".to_string();
            };
            // 值 true 的 canonical 书写为 `<name> OPTION`（`TRUE` 同 AST）；
            // false 为 `<name> FALSE`。
            if c.bool == Some(true) {
                opts.push(format!("{} OPTION", ident(&d.defname, IdentCtx::Label)));
            } else {
                opts.push(format!(
                    "{} FALSE",
                    ident(&d.defname, IdentCtx::Label)
                ));
            }
        }
        out.push_str(" WITH ");
        out.push_str(&opts.join(", "));
    }
    if let Node::RoleSpec(grantor) = n.grantor.as_ref() {
        out.push_str(" GRANTED BY ");
        out.push_str(&role_spec_sql(grantor));
    }
    if !n.is_grant && n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `ALTER DEFAULT PRIVILEGES [options] <DefACLAction>`（复用 `grant_sql`
/// 渲染动作段：targtype = Defaults 时目标段即 `TABLES` 等复数关键字）。
fn alter_default_privileges_sql(n: &AlterDefaultPrivilegesStmt) -> String {
    let mut out = String::from("ALTER DEFAULT PRIVILEGES");
    for opt in &n.options {
        let Node::DefElem(d) = opt else {
            return "/* unsupported: AlterDefaultPrivilegesStmt option */".to_string();
        };
        let Node::List(names) = d.arg.as_ref() else {
            return "/* unsupported: AlterDefaultPrivilegesStmt option value */".to_string();
        };
        match d.defname.as_str() {
            "schemas" => {
                let mut schemas = Vec::with_capacity(names.len());
                for o in names {
                    let Node::String(s) = o else {
                        return "/* unsupported: default privileges schema */".to_string();
                    };
                    schemas.push(ident(s, IdentCtx::Column));
                }
                out.push_str(" IN SCHEMA ");
                out.push_str(&schemas.join(", "));
            }
            "roles" => {
                out.push_str(" FOR ROLE ");
                out.push_str(&role_list_sql(names));
            }
            _ => return "/* unsupported: AlterDefaultPrivilegesStmt option name */".to_string(),
        }
    }
    let Node::GrantStmt(action) = n.action.as_ref() else {
        return "/* unsupported: AlterDefaultPrivilegesStmt action */".to_string();
    };
    out.push(' ');
    out.push_str(&grant_sql(action));
    out
}

/// `RowSecurityDefaultToRole` 缺省哨兵：`[RoleSpec{PUBLIC, -1}]`（与显式
/// `TO public` 的位置不同，AST 可区分——缺省形态省略 `TO` 子句）。
fn policy_roles_is_default(roles: &[Node]) -> bool {
    matches!(
        roles,
        [Node::RoleSpec(spec)]
            if spec.roletype == RoleSpecType::Public && spec.location == -1
    )
}

/// `CREATE [AS PERMISSIVE|RESTRICTIVE] POLICY name ON tbl [FOR cmd]
/// [TO roles] [USING (qual)] [WITH CHECK (with_check)]`（语法顺序：AS 子句
/// 在表之后；`AS PERMISSIVE` 与缺省同 AST → 省略；`FOR ALL` 与缺省同
/// AST → 省略）。
fn create_policy_sql(n: &CreatePolicyStmt) -> String {
    let mut out = String::from("CREATE POLICY ");
    out.push_str(&ident(&n.policy_name, IdentCtx::Column));
    out.push_str(" ON ");
    out.push_str(&rel_name_sql(&n.table));
    if !n.permissive {
        out.push_str(" AS RESTRICTIVE");
    }
    if n.cmd_name != "all" {
        let keyword = match n.cmd_name.as_str() {
            "select" => "SELECT",
            "insert" => "INSERT",
            "update" => "UPDATE",
            "delete" => "DELETE",
            _ => return "/* unsupported: CreatePolicyStmt command */".to_string(),
        };
        out.push_str(" FOR ");
        out.push_str(keyword);
    }
    if !policy_roles_is_default(&n.roles) {
        out.push_str(" TO ");
        out.push_str(&role_list_sql(&n.roles));
    }
    if !n.qual.is_empty() {
        out.push_str(" USING (");
        out.push_str(&expr_sql(&n.qual));
        out.push(')');
    }
    if !n.with_check.is_empty() {
        out.push_str(" WITH CHECK (");
        out.push_str(&expr_sql(&n.with_check));
        out.push(')');
    }
    out
}

/// `ALTER POLICY name ON tbl [TO roles] [USING (qual)] [WITH CHECK (…)]`。
fn alter_policy_sql(n: &AlterPolicyStmt) -> String {
    let mut out = String::from("ALTER POLICY ");
    out.push_str(&ident(&n.policy_name, IdentCtx::Column));
    out.push_str(" ON ");
    out.push_str(&rel_name_sql(&n.table));
    if !n.roles.is_empty() {
        out.push_str(" TO ");
        out.push_str(&role_list_sql(&n.roles));
    }
    if !n.qual.is_empty() {
        out.push_str(" USING (");
        out.push_str(&expr_sql(&n.qual));
        out.push(')');
    }
    if !n.with_check.is_empty() {
        out.push_str(" WITH CHECK (");
        out.push_str(&expr_sql(&n.with_check));
        out.push(')');
    }
    out
}

/// `SECURITY LABEL [FOR provider] ON <object form> IS 'label'`。
fn sec_label_sql(n: &SecLabelStmt) -> String {
    let mut out = String::from("SECURITY LABEL");
    if let Some(provider) = &n.provider {
        out.push_str(" FOR ");
        out.push_str(&ident(provider, IdentCtx::Label));
    }
    out.push_str(" ON ");
    match (&n.objtype, n.object.as_ref()) {
        // any_name 形态（object_type_any_name ×10 + COLUMN 特形）。
        (ObjectType::Table, obj)
        | (ObjectType::Sequence, obj)
        | (ObjectType::View, obj)
        | (ObjectType::MatView, obj)
        | (ObjectType::Index, obj)
        | (ObjectType::ForeignTable, obj)
        | (ObjectType::Collation, obj)
        | (ObjectType::Conversion, obj)
        | (ObjectType::StatisticExt, obj)
        | (ObjectType::TsParser, obj)
        | (ObjectType::TsDictionary, obj)
        | (ObjectType::TsTemplate, obj)
        | (ObjectType::TsConfiguration, obj)
        | (ObjectType::Column, obj) => {
            let keyword = match n.objtype {
                ObjectType::Table => "TABLE",
                ObjectType::Sequence => "SEQUENCE",
                ObjectType::View => "VIEW",
                ObjectType::MatView => "MATERIALIZED VIEW",
                ObjectType::Index => "INDEX",
                ObjectType::ForeignTable => "FOREIGN TABLE",
                ObjectType::Collation => "COLLATION",
                ObjectType::Conversion => "CONVERSION",
                ObjectType::StatisticExt => "STATISTICS",
                ObjectType::TsParser => "TEXT SEARCH PARSER",
                ObjectType::TsDictionary => "TEXT SEARCH DICTIONARY",
                ObjectType::TsTemplate => "TEXT SEARCH TEMPLATE",
                ObjectType::TsConfiguration => "TEXT SEARCH CONFIGURATION",
                ObjectType::Column => "COLUMN",
                _ => unreachable!(),
            };
            let Node::List(parts) = obj else {
                return "/* unsupported: SecLabelStmt object */".to_string();
            };
            let Some(name) = name_list_sql(parts) else {
                return "/* unsupported: SecLabelStmt object name */".to_string();
            };
            out.push_str(keyword);
            out.push(' ');
            out.push_str(&name);
        }
        // 裸名形态（object_type_name 族）。
        (ObjectType::AccessMethod, obj)
        | (ObjectType::EventTrigger, obj)
        | (ObjectType::Schema, obj)
        | (ObjectType::Database, obj)
        | (ObjectType::Role, obj)
        | (ObjectType::Tablespace, obj)
        | (ObjectType::Fdw, obj)
        | (ObjectType::ForeignServer, obj)
        | (ObjectType::Language, obj)
        | (ObjectType::Extension, obj)
        | (ObjectType::Publication, obj)
        | (ObjectType::Subscription, obj) => {
            let keyword = match n.objtype {
                ObjectType::AccessMethod => "ACCESS METHOD",
                ObjectType::EventTrigger => "EVENT TRIGGER",
                ObjectType::Schema => "SCHEMA",
                ObjectType::Database => "DATABASE",
                ObjectType::Role => "ROLE",
                ObjectType::Tablespace => "TABLESPACE",
                ObjectType::Fdw => "FOREIGN DATA WRAPPER",
                ObjectType::ForeignServer => "SERVER",
                ObjectType::Language => "LANGUAGE",
                ObjectType::Extension => "EXTENSION",
                ObjectType::Publication => "PUBLICATION",
                ObjectType::Subscription => "SUBSCRIPTION",
                _ => unreachable!(),
            };
            let Node::String(name) = obj else {
                return "/* unsupported: SecLabelStmt object */".to_string();
            };
            out.push_str(keyword);
            out.push(' ');
            out.push_str(&ident(name, IdentCtx::Column));
        }
        (ObjectType::Type, obj) | (ObjectType::Domain, obj) => {
            let Node::TypeName(tn) = obj else {
                return "/* unsupported: SecLabelStmt object */".to_string();
            };
            out.push_str(if n.objtype == ObjectType::Type {
                "TYPE "
            } else {
                "DOMAIN "
            });
            out.push_str(&type_sql(tn));
        }
        (ObjectType::Aggregate, obj)
        | (ObjectType::Function, obj)
        | (ObjectType::Procedure, obj)
        | (ObjectType::Routine, obj) => {
            let Node::ObjectWithArgs(owa) = obj else {
                return "/* unsupported: SecLabelStmt object */".to_string();
            };
            let keyword = match n.objtype {
                ObjectType::Aggregate => "AGGREGATE ",
                ObjectType::Function => "FUNCTION ",
                ObjectType::Procedure => "PROCEDURE ",
                ObjectType::Routine => "ROUTINE ",
                _ => unreachable!(),
            };
            let Some(sig) = (match n.objtype {
                ObjectType::Aggregate => aggr_with_argtypes_sql(owa),
                _ => func_with_argtypes_sql(owa),
            }) else {
                return "/* unsupported: SecLabelStmt signature */".to_string();
            };
            out.push_str(keyword);
            out.push_str(&sig);
        }
        (ObjectType::LargeObject, obj) => {
            let Node::AConst(c) = obj else {
                return "/* unsupported: SecLabelStmt object */".to_string();
            };
            out.push_str("LARGE OBJECT ");
            out.push_str(&numeric_only_sql(c));
        }
        _ => return "/* unsupported: SecLabelStmt object type */".to_string(),
    }
    out.push_str(" IS ");
    match &n.label {
        Some(label) => out.push_str(&quoted_string(label)),
        None => out.push_str("NULL"),
    }
    out
}

fn unsupported(node: &Node) -> String {
    format!("/* unsupported: {} */", node_kind(node))
}

// ------------------------------------------------------ 第二十八片：数据库/表空间/统计/维护

/// `createdb_opt_name` 的渲染：六个保留关键字名渲染关键字拼写
/// （`CONNECTION LIMIT` 拼回两词关键字；重解析经各自关键字臂得同一键名），
/// 其余按 `IDENT` 臂渲染（`ident` 对关键字拼写加引号 → 词法器回 IDENT 臂）。
fn createdb_opt_name_sql(defname: &str) -> String {
    match defname {
        "connection_limit" => "CONNECTION LIMIT".to_string(),
        "encoding" => "ENCODING".to_string(),
        "location" => "LOCATION".to_string(),
        "owner" => "OWNER".to_string(),
        "tablespace" => "TABLESPACE".to_string(),
        "template" => "TEMPLATE".to_string(),
        other => ident(other, IdentCtx::Column),
    }
}

/// `createdb_opt_item` 的渲染（`name [value]`——`opt_equal` 缺省无 AST
/// 痕迹，canonical 省略 `=`）：数值 `AConst` 走 `expr_sql`（重解析经
/// `NumericOnly` 臂），字符串值走裸词 `ident`（重解析经
/// `opt_boolean_or_string` → `NonReservedWord_or_Sconst`；关键字拼写真值
/// 被 `ident` 加引号 → `IDENT` 臂），`Node::Empty`（上游 NULL）渲染
/// `DEFAULT`。
fn createdb_opt_item_sql(item: &Node) -> Option<String> {
    let Node::DefElem(d) = item else {
        return None;
    };
    if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
        return None;
    }
    let mut out = createdb_opt_name_sql(&d.defname);
    match d.arg.as_ref() {
        Node::Empty => {
            out.push_str(" DEFAULT");
        }
        // 字符串值渲染为单引号字面量（重解析经 `Sconst` 臂；裸词/双引号
        // 形态经词法器 downcase 会丢大小写——encoding/locale 等实参
        // 大小写敏感，不可用）。
        Node::String(s) => {
            out.push(' ');
            out.push_str(&quoted_string(s));
        }
        arg @ (Node::AConst(_) | Node::List(_) | Node::SubLink(_)) => {
            out.push(' ');
            out.push_str(&expr_sql(arg));
        }
        _ => return None,
    }
    Some(out)
}

/// `CREATE DATABASE name [WITH] createdb_opt_list`——`WITH` 无 AST 痕迹，
/// canonical 取短形；选项按 `createdb_opt_items` 书写顺序还原。
fn createdb_sql(n: &CreatedbStmt) -> String {
    let mut out = format!("CREATE DATABASE {}", ident(&n.dbname, IdentCtx::Column));
    for item in &n.options {
        let Some(text) = createdb_opt_item_sql(item) else {
            return "/* unsupported: CreatedbStmt option */".to_string();
        };
        out.push(' ');
        out.push_str(&text);
    }
    out
}

/// `ALTER DATABASE name [WITH] createdb_opt_list` 与
/// `ALTER DATABASE name SET TABLESPACE name`（两者同 AST——canonical 取
/// `SET TABLESPACE` 专用形态；选项单 `tablespace` 项以外走通用选项渲染）。
fn alter_database_sql(n: &AlterDatabaseStmt) -> String {
    let mut out = format!("ALTER DATABASE {}", ident(&n.dbname, IdentCtx::Column));
    if let [item] = n.options.as_slice() {
        let Node::DefElem(d) = item else {
            return "/* unsupported: AlterDatabaseStmt option */".to_string();
        };
        if d.defname == "tablespace" {
            if let Node::String(ts) = d.arg.as_ref() {
                if d.defnamespace.is_none() && d.defaction == DefElemAction::Unspec {
                    out.push_str(" SET TABLESPACE ");
                    out.push_str(&ident(ts, IdentCtx::Column));
                    return out;
                }
            }
        }
    }
    for item in &n.options {
        let Some(text) = createdb_opt_item_sql(item) else {
            return "/* unsupported: AlterDatabaseStmt option */".to_string();
        };
        out.push(' ');
        out.push_str(&text);
    }
    out
}

/// `ALTER DATABASE name REFRESH COLLATION VERSION`。
fn alter_database_refresh_coll_sql(n: &AlterDatabaseRefreshCollStmt) -> String {
    format!(
        "ALTER DATABASE {} REFRESH COLLATION VERSION",
        ident(&n.dbname, IdentCtx::Column)
    )
}

/// `ALTER DATABASE name SET|RESET …`（setstmt 复用第二十片的
/// `VariableSetStmt` 渲染）。
fn alter_database_set_sql(n: &AlterDatabaseSetStmt) -> String {
    let Node::VariableSetStmt(_) = n.setstmt.as_ref() else {
        return "/* unsupported: AlterDatabaseSetStmt setstmt */".to_string();
    };
    format!(
        "ALTER DATABASE {} {}",
        ident(&n.dbname, IdentCtx::Column),
        stmt_sql(&n.setstmt)
    )
}

/// `DROP DATABASE [IF EXISTS] name [(options)]`——`WITH` 无 AST 痕迹，
/// canonical 省略；`force` 项渲染关键字 `FORCE`（arg = NULL 无痕迹）。
fn dropdb_sql(n: &DropdbStmt) -> String {
    let mut out = format!("DROP DATABASE");
    if n.missing_ok {
        out.push_str(" IF EXISTS");
    }
    out.push(' ');
    out.push_str(&ident(&n.dbname, IdentCtx::Column));
    if !n.options.is_empty() {
        out.push_str(" (");
        for (i, item) in n.options.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let Node::DefElem(d) = item else {
                return "/* unsupported: DropdbStmt option */".to_string();
            };
            if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
                return "/* unsupported: DropdbStmt option form */".to_string();
            }
            match (d.defname.as_str(), d.arg.is_empty()) {
                ("force", true) => out.push_str("FORCE"),
                _ => return "/* unsupported: DropdbStmt option name */".to_string(),
            }
        }
        out.push(')');
    }
    out
}

/// `CREATE TABLESPACE name [OWNER role] LOCATION 'path' [WITH (opts)]`。
/// LOCATION 是服务端路径（PA8 讨论项）：AST 镜像原样，canonical 按语法
/// 要求加引号（`Sconst`）；`opt_reloptions` 第三十六片直译。
fn create_tablespace_sql(n: &CreateTableSpaceStmt) -> String {
    let mut out = format!(
        "CREATE TABLESPACE {}",
        ident(&n.tablespacename, IdentCtx::Column)
    );
    if let Some(owner) = &n.owner {
        out.push_str(" OWNER ");
        out.push_str(&role_spec_sql(owner));
    }
    out.push_str(" LOCATION ");
    out.push_str(&quoted_string(&n.location));
    if !n.options.is_empty() {
        out.push_str(" WITH (");
        out.push_str(&def_elem_assign_list_sql(&n.options));
        out.push(')');
    }
    out
}

/// `ALTER TABLESPACE name SET|RESET (opts)`（reloptions 复用
/// `def_elem_assign_list_sql` 渲染——`k` / `k = v` 按 `reloption_elem` 各臂
/// 重解析得同节点）。
fn alter_tablespace_options_sql(n: &AlterTableSpaceOptionsStmt) -> String {
    format!(
        "ALTER TABLESPACE {} {} ({})",
        ident(&n.tablespacename, IdentCtx::Column),
        if n.is_reset { "RESET" } else { "SET" },
        def_elem_assign_list_sql(&n.options)
    )
}

/// `DROP TABLESPACE [IF EXISTS] name`（无 drop behavior——上游同）。
fn drop_tablespace_sql(n: &DropTableSpaceStmt) -> String {
    let mut out = String::from("DROP TABLESPACE");
    if n.missing_ok {
        out.push_str(" IF EXISTS");
    }
    out.push(' ');
    out.push_str(&ident(&n.tablespacename, IdentCtx::Column));
    out
}

/// `CREATE STATISTICS [IF NOT EXISTS] name [(types)] ON params FROM rels`。
/// `opt_name_list` 缺省（无类型名单）无括号痕迹；表达式参数恒带括号
/// （`'(' a_expr ')'` 臂），纯函数应用参数走 `func_expr_windowless` 裸形
/// （canonical 取裸形——与 pg_dump 一致）。
fn create_stats_sql(n: &CreateStatsStmt) -> String {
    let mut out = String::from("CREATE STATISTICS");
    if n.if_not_exists {
        out.push_str(" IF NOT EXISTS");
    }
    let Some(name) = name_list_sql(&n.defnames) else {
        return "/* unsupported: CreateStatsStmt name */".to_string();
    };
    out.push(' ');
    out.push_str(&name);
    if !n.stat_types.is_empty() {
        let Some(types) = bare_name_list_sql(&n.stat_types) else {
            return "/* unsupported: CreateStatsStmt types */".to_string();
        };
        out.push_str(&format!(" ({})", types));
    }
    out.push_str(" ON ");
    let mut params = Vec::with_capacity(n.exprs.len());
    for e in &n.exprs {
        let Node::StatsElem(se) = e else {
            return "/* unsupported: CreateStatsStmt param */".to_string();
        };
        if let Some(name) = &se.name {
            params.push(ident(name, IdentCtx::Column));
        } else if is_plain_func_application(se.expr.as_ref()) {
            params.push(expr_sql(se.expr.as_ref()));
        } else {
            params.push(format!("({})", expr_sql(se.expr.as_ref())));
        }
    }
    out.push_str(&params.join(", "));
    out.push_str(" FROM ");
    let mut rels = Vec::with_capacity(n.relations.len());
    for r in &n.relations {
        let Node::RangeVar(rv) = r else {
            return "/* unsupported: CreateStatsStmt relation */".to_string();
        };
        rels.push(rangevar_name_sql(rv));
    }
    out.push_str(&rels.join(", "));
    out
}

/// `name_list` 元素（`name: ColId`）。
fn bare_name_list_sql(names: &[Node]) -> Option<String> {
    let mut out = String::new();
    for (i, n) in names.iter().enumerate() {
        let Node::String(s) = n else {
            return None;
        };
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&ident(s, IdentCtx::Column));
    }
    Some(out)
}

/// 纯函数应用判定（`func_expr_windowless: func_application` 的形态）：
/// 无聚合装饰/窗口/VARIADIC 的普通 `FuncCall`。
fn is_plain_func_application(node: &Node) -> bool {
    let Node::FuncCall(f) = node else {
        return false;
    };
    f.agg_order.is_empty()
        && f.agg_filter.is_empty()
        && f.over.is_none()
        && !f.agg_within_group
        && !f.agg_star
        && !f.agg_distinct
}

/// `ALTER STATISTICS [IF EXISTS] name SET STATISTICS <n>`。
fn alter_stats_sql(n: &AlterStatsStmt) -> String {
    let Some(name) = name_list_sql(&n.defnames) else {
        return "/* unsupported: AlterStatsStmt name */".to_string();
    };
    format!(
        "ALTER STATISTICS {}{} SET STATISTICS {}",
        if n.missing_ok { "IF EXISTS " } else { "" },
        name,
        n.stxstattarget
    )
}

/// `CLUSTER [(opts)] [table [USING index]]`——`opt_verbose` 短形与
/// `CLUSTER (VERBOSE)` 括号形同 AST（arg = NULL 的 `verbose` `DefElem`），
/// canonical 统一取 `'(' opts ')'` 形态（与 VACUUM/EXPLAIN 渲染一致，
/// `utility_option_sql` 承载）；pre-8.3 兼容形态 `CLUSTER index ON table`
/// 与 `USING` 形态同节点，canonical 取 `table USING index` 现代书写。
fn cluster_sql(n: &ClusterStmt) -> String {
    let mut out = String::from("CLUSTER");
    if let Some(rel) = &n.relation {
        // 有关系的两臂（opt_verbose 短形 / '(' opts ')' 括号形同 AST）→
        // canonical 统一取 `'(' opts ')'` 形态（与 VACUUM/EXPLAIN 渲染一致，
        // `utility_option_sql` 承载）；pre-8.3 `CLUSTER index ON table` 与
        // `USING` 形态同节点，canonical 取 `table USING index` 现代书写。
        if !n.params.is_empty() {
            out.push_str(" (");
            for (i, o) in n.params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&utility_option_sql(o));
            }
            out.push(')');
        }
        out.push(' ');
        out.push_str(&rangevar_name_sql(rel));
        if let Some(idx) = &n.indexname {
            out.push_str(" USING ");
            out.push_str(&ident(idx, IdentCtx::Column));
        }
        out
    } else if n.indexname.is_none() {
        // 全库形态（arm 3 `CLUSTER opt_verbose`）：括号选项形态在该臂
        // 不存在（arm 2 要求 qualified_name），canonical 渲染 `VERBOSE`
        // 关键字短形（opt_verbose 臂重解析）。
        if !n.params.is_empty() {
            out.push_str(" VERBOSE");
        }
        out
    } else {
        "/* unsupported: ClusterStmt index without relation */".to_string()
    }
}

/// `REINDEX [(opts)] target [CONCURRENTLY]`——`opt_reindex_option_list`
/// 恒括号形态；`CONCURRENTLY` 是 params 里的 arg = NULL `concurrently`
/// `DefElem`，canonical 按语法位置还原为尾缀关键字（与 VACUUM/EXPLAIN
/// 的选项渲染区分——上游同为此节点形状）。
fn reindex_sql(n: &ReindexStmt) -> String {
    let mut out = String::from("REINDEX");
    let mut concurrently = false;
    let mut opts: Vec<String> = Vec::new();
    for o in &n.params {
        let Node::DefElem(d) = o else {
            return "/* unsupported: ReindexStmt option */".to_string();
        };
        if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
            return "/* unsupported: ReindexStmt option form */".to_string();
        }
        if d.defname == "concurrently" && d.arg.is_empty() {
            concurrently = true;
        } else {
            opts.push(utility_option_sql(o));
        }
    }
    if !opts.is_empty() {
        out.push_str(&format!(" ({})", opts.join(", ")));
    }
    let keyword = match n.kind {
        ReindexObjectType::Index => "INDEX",
        ReindexObjectType::Table => "TABLE",
        ReindexObjectType::Schema => "SCHEMA",
        ReindexObjectType::Database => "DATABASE",
        ReindexObjectType::System => "SYSTEM",
    };
    out.push(' ');
    out.push_str(keyword);
    // `CONCURRENTLY` 在语法里位于目标关键字之后、对象名之前
    // （`reindex_target_relation opt_concurrently qualified_name`）。
    if concurrently {
        out.push_str(" CONCURRENTLY");
    }
    match (&n.relation, &n.name) {
        (Some(rel), None) => {
            out.push(' ');
            out.push_str(&rangevar_name_sql(rel));
        }
        (None, name) => {
            if let Some(name) = name {
                out.push(' ');
                out.push_str(&ident(name, IdentCtx::Column));
            }
        }
        _ => return "/* unsupported: ReindexStmt target */".to_string(),
    }
    out
}

/// `LOAD 'file'`（`file_name` 恒 `Sconst`——canonical 加引号）。
fn load_sql(n: &LoadStmt) -> String {
    format!("LOAD {}", quoted_string(&n.filename))
}

/// `ALTER SYSTEM SET|RESET …`（setstmt 复用第二十片的
/// `VariableSetStmt` 渲染）。
fn alter_system_sql(n: &AlterSystemStmt) -> String {
    let Node::VariableSetStmt(_) = n.setstmt.as_ref() else {
        return "/* unsupported: AlterSystemStmt setstmt */".to_string();
    };
    format!("ALTER SYSTEM {}", stmt_sql(&n.setstmt))
}


// ------------------------------------------------------ 第三十一片：对象管理收尾

/// `COMMENT ON <obj> IS 'text'|NULL`——全对象形态还原（对象关键字 +
/// 对象名形状复用各既有渲染器）。返回值不含前缀 `COMMENT ON `。
fn comment_object_sql(n: &CommentStmt) -> Option<String> {
    let object: &Node = n.object.as_ref();
    match n.objtype {
        // any_name 形态（object_type_any_name + COLUMN 特形）。
        ObjectType::Table
        | ObjectType::Sequence
        | ObjectType::View
        | ObjectType::MatView
        | ObjectType::Index
        | ObjectType::ForeignTable
        | ObjectType::Collation
        | ObjectType::Conversion
        | ObjectType::StatisticExt
        | ObjectType::TsParser
        | ObjectType::TsDictionary
        | ObjectType::TsTemplate
        | ObjectType::TsConfiguration
        | ObjectType::Column => {
            let keyword = match n.objtype {
                ObjectType::Table => "TABLE",
                ObjectType::Sequence => "SEQUENCE",
                ObjectType::View => "VIEW",
                ObjectType::MatView => "MATERIALIZED VIEW",
                ObjectType::Index => "INDEX",
                ObjectType::ForeignTable => "FOREIGN TABLE",
                ObjectType::Collation => "COLLATION",
                ObjectType::Conversion => "CONVERSION",
                ObjectType::StatisticExt => "STATISTICS",
                ObjectType::TsParser => "TEXT SEARCH PARSER",
                ObjectType::TsDictionary => "TEXT SEARCH DICTIONARY",
                ObjectType::TsTemplate => "TEXT SEARCH TEMPLATE",
                ObjectType::TsConfiguration => "TEXT SEARCH CONFIGURATION",
                ObjectType::Column => "COLUMN",
                _ => unreachable!(),
            };
            let Node::List(parts) = object else {
                return None;
            };
            let name = name_list_sql(parts)?;
            Some(format!("{keyword} {name}"))
        }
        // 裸名形态（object_type_name 族）。
        ObjectType::AccessMethod
        | ObjectType::EventTrigger
        | ObjectType::Extension
        | ObjectType::Fdw
        | ObjectType::Language
        | ObjectType::Publication
        | ObjectType::Schema
        | ObjectType::ForeignServer
        | ObjectType::Database
        | ObjectType::Role
        | ObjectType::Subscription
        | ObjectType::Tablespace => {
            let keyword = match n.objtype {
                ObjectType::AccessMethod => "ACCESS METHOD",
                ObjectType::EventTrigger => "EVENT TRIGGER",
                ObjectType::Extension => "EXTENSION",
                ObjectType::Fdw => "FOREIGN DATA WRAPPER",
                ObjectType::Language => "LANGUAGE",
                ObjectType::Publication => "PUBLICATION",
                ObjectType::Schema => "SCHEMA",
                ObjectType::ForeignServer => "SERVER",
                ObjectType::Database => "DATABASE",
                ObjectType::Role => "ROLE",
                ObjectType::Subscription => "SUBSCRIPTION",
                ObjectType::Tablespace => "TABLESPACE",
                _ => unreachable!(),
            };
            let Node::String(name) = object else {
                return None;
            };
            Some(format!("{keyword} {}", ident(name, IdentCtx::Column)))
        }
        ObjectType::Type | ObjectType::Domain => {
            let Node::TypeName(tn) = object else {
                return None;
            };
            let keyword = if n.objtype == ObjectType::Type {
                "TYPE"
            } else {
                "DOMAIN"
            };
            Some(format!("{keyword} {}", type_sql(tn)))
        }
        ObjectType::Aggregate
        | ObjectType::Function
        | ObjectType::Operator
        | ObjectType::Procedure
        | ObjectType::Routine => {
            let Node::ObjectWithArgs(owa) = object else {
                return None;
            };
            let (keyword, sig) = match n.objtype {
                ObjectType::Aggregate => ("AGGREGATE", aggr_with_argtypes_sql(owa)?),
                ObjectType::Function => ("FUNCTION", func_with_argtypes_sql(owa)?),
                ObjectType::Operator => ("OPERATOR", oper_with_argtypes_sql(owa)?),
                ObjectType::Procedure => ("PROCEDURE", func_with_argtypes_sql(owa)?),
                ObjectType::Routine => ("ROUTINE", func_with_argtypes_sql(owa)?),
                _ => unreachable!(),
            };
            Some(format!("{keyword} {sig}"))
        }
        ObjectType::TabConstraint => {
            let Node::List(parts) = object else {
                return None;
            };
            let (last, rest) = parts.split_last()?;
            let Node::String(cname) = last else {
                return None;
            };
            let table = name_list_sql(rest)?;
            Some(format!(
                "CONSTRAINT {} ON {}",
                ident(cname, IdentCtx::Column),
                table
            ))
        }
        ObjectType::DomConstraint => {
            let Node::List(pair) = object else {
                return None;
            };
            let [Node::TypeName(tn), Node::String(cname)] = pair.as_slice() else {
                return None;
            };
            Some(format!(
                "CONSTRAINT {} ON DOMAIN {}",
                ident(cname, IdentCtx::Column),
                type_sql(tn)
            ))
        }
        ObjectType::Policy | ObjectType::Rule | ObjectType::Trigger => {
            let keyword = match n.objtype {
                ObjectType::Policy => "POLICY",
                ObjectType::Rule => "RULE",
                _ => "TRIGGER",
            };
            let Node::List(parts) = object else {
                return None;
            };
            let (last, rest) = parts.split_last()?;
            let Node::String(subname) = last else {
                return None;
            };
            let table = name_list_sql(rest)?;
            Some(format!(
                "{keyword} {} ON {}",
                ident(subname, IdentCtx::Column),
                table
            ))
        }
        ObjectType::Transform => {
            let Node::List(pair) = object else {
                return None;
            };
            let [Node::TypeName(tn), Node::String(lang)] = pair.as_slice() else {
                return None;
            };
            Some(format!(
                "TRANSFORM FOR {} LANGUAGE {}",
                type_sql(tn),
                ident(lang, IdentCtx::Column)
            ))
        }
        ObjectType::OpClass | ObjectType::OpFamily => {
            let keyword = if n.objtype == ObjectType::OpClass {
                "OPERATOR CLASS"
            } else {
                "OPERATOR FAMILY"
            };
            let Node::List(parts) = object else {
                return None;
            };
            let (am, rest) = parts.split_first()?;
            let Node::String(am) = am else {
                return None;
            };
            let name = name_list_sql(rest)?;
            Some(format!("{keyword} {name} USING {}", ident(am, IdentCtx::Column)))
        }
        ObjectType::LargeObject => {
            let Node::AConst(c) = object else {
                return None;
            };
            Some(format!("LARGE OBJECT {}", numeric_only_sql(c)))
        }
        ObjectType::Cast => {
            let Node::List(pair) = object else {
                return None;
            };
            let [Node::TypeName(src), Node::TypeName(tgt)] = pair.as_slice() else {
                return None;
            };
            Some(format!("CAST ({} AS {})", type_sql(src), type_sql(tgt)))
        }
        _ => None,
    }
}

fn comment_sql(n: &CommentStmt) -> String {
    let Some(obj) = comment_object_sql(n) else {
        return "/* unsupported: CommentStmt object */".to_string();
    };
    let mut out = format!("COMMENT ON {obj} IS ");
    match &n.comment {
        Some(text) => out.push_str(&quoted_string(text)),
        None => out.push_str("NULL"),
    }
    out
}

/// `DROP ROLE|USER|GROUP [IF EXISTS] role_list`（三关键字同 AST，canonical
/// 取 `DROP ROLE`）。
fn drop_role_sql(n: &DropRoleStmt) -> String {
    if n.roles.is_empty() {
        return "/* unsupported: DropRoleStmt without roles */".to_string();
    }
    let mut parts = Vec::with_capacity(n.roles.len());
    for r in &n.roles {
        let Node::RoleSpec(spec) = r else {
            return "/* unsupported: DropRoleStmt role */".to_string();
        };
        parts.push(role_spec_sql(spec));
    }
    let mut out = String::from("DROP ROLE ");
    if n.missing_ok {
        out.push_str("IF EXISTS ");
    }
    out.push_str(&parts.join(", "));
    out
}

/// `CREATE DOMAIN name [AS] type [COLLATE c] [constraints…]`（canonical
/// 保留 `AS`；`SplitColQualList` 拆出的 COLLATE 渲染在约束之前）。
fn create_domain_sql(n: &CreateDomainStmt) -> String {
    let Some(name) = name_list_sql(&n.domainname) else {
        return "/* unsupported: CreateDomainStmt name */".to_string();
    };
    let mut out = format!(
        "CREATE DOMAIN {} AS {}",
        name,
        type_sql(&n.type_name)
    );
    if !n.coll_clause.is_empty() {
        let Node::CollateClause(cc) = n.coll_clause.as_ref() else {
            return "/* unsupported: CreateDomainStmt COLLATE */".to_string();
        };
        if !cc.arg.is_empty() {
            return "/* unsupported: CreateDomainStmt COLLATE arg */".to_string();
        }
        let Some(coll) = collation_name_sql(&cc.collname) else {
            return "/* unsupported: CreateDomainStmt COLLATE name */".to_string();
        };
        out.push_str(" COLLATE ");
        out.push_str(&coll);
    }
    for con in &n.constraints {
        match con {
            Node::Constraint(c) => out.push_str(&column_constraint_sql(c)),
            other => {
                return format!(
                    "/* unsupported: CreateDomainStmt constraint {} */",
                    node_kind(other)
                )
            }
        }
    }
    out
}

/// `ALTER DOMAIN name {SET|DROP DEFAULT | SET|DROP NOT NULL |
/// ADD TableConstraint | DROP CONSTRAINT [IF EXISTS] name [CASCADE] |
/// VALIDATE CONSTRAINT name}`（七形态按 subtype 字符码还原）。
fn alter_domain_sql(n: &AlterDomainStmt) -> String {
    let Some(name) = name_list_sql(&n.type_name) else {
        return "/* unsupported: AlterDomainStmt name */".to_string();
    };
    let mut out = format!("ALTER DOMAIN {name} ");
    match n.subtype {
        'T' => {
            if n.def.is_empty() {
                out.push_str("DROP DEFAULT");
            } else {
                out.push_str("SET DEFAULT ");
                out.push_str(&expr_sql(&n.def));
            }
        }
        'N' => out.push_str("DROP NOT NULL"),
        'O' => out.push_str("SET NOT NULL"),
        'C' => {
            let Node::Constraint(c) = n.def.as_ref() else {
                return "/* unsupported: AlterDomainStmt ADD constraint */".to_string();
            };
            out.push_str("ADD ");
            out.push_str(&table_constraint_sql(c));
        }
        'X' => {
            let Some(cname) = &n.name else {
                return "/* unsupported: AlterDomainStmt DROP CONSTRAINT name */".to_string();
            };
            out.push_str("DROP CONSTRAINT ");
            if n.missing_ok {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(cname, IdentCtx::Column));
            if n.behavior == DropBehavior::Cascade {
                out.push_str(" CASCADE");
            }
        }
        'V' => {
            let Some(cname) = &n.name else {
                return "/* unsupported: AlterDomainStmt VALIDATE CONSTRAINT name */".to_string();
            };
            out.push_str("VALIDATE CONSTRAINT ");
            out.push_str(&ident(cname, IdentCtx::Column));
        }
        _ => return "/* unsupported: AlterDomainStmt subtype */".to_string(),
    }
    out
}

/// `CREATE [OR REPLACE] [TRUSTED] LANGUAGE name HANDLER h
/// [INLINE i] [VALIDATOR v]`（`PROCEDURAL` 无 AST 痕迹省略；无 validator
/// / `NO VALIDATOR` 同空列表省略）。
fn create_plang_sql(n: &CreatePLangStmt) -> String {
    let mut out = String::from("CREATE ");
    if n.replace {
        out.push_str("OR REPLACE ");
    }
    if n.pltrusted {
        out.push_str("TRUSTED ");
    }
    out.push_str("LANGUAGE ");
    out.push_str(&ident(&n.plname, IdentCtx::Column));
    let Some(handler) = name_list_sql(&n.plhandler) else {
        return "/* unsupported: CreatePLangStmt handler */".to_string();
    };
    out.push_str(" HANDLER ");
    out.push_str(&handler);
    if !n.plinline.is_empty() {
        let Some(inline) = name_list_sql(&n.plinline) else {
            return "/* unsupported: CreatePLangStmt inline */".to_string();
        };
        out.push_str(" INLINE ");
        out.push_str(&inline);
    }
    if !n.plvalidator.is_empty() {
        let Some(validator) = name_list_sql(&n.plvalidator) else {
            return "/* unsupported: CreatePLangStmt validator */".to_string();
        };
        out.push_str(" VALIDATOR ");
        out.push_str(&validator);
    }
    out
}

/// `CREATE EXTENSION [IF NOT EXISTS] name [SCHEMA s] [VERSION 'v']
/// [CASCADE]`（`WITH` 噪音省略；选项按列表顺序还原）。
fn create_extension_sql(n: &CreateExtensionStmt) -> String {
    let mut out = String::from("CREATE EXTENSION ");
    if n.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&ident(&n.extname, IdentCtx::Column));
    for o in &n.options {
        let Node::DefElem(d) = o else {
            return "/* unsupported: CreateExtensionStmt option */".to_string();
        };
        if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
            return "/* unsupported: CreateExtensionStmt option form */".to_string();
        }
        match d.defname.as_str() {
            "schema" => {
                let Node::String(v) = d.arg.as_ref() else {
                    return "/* unsupported: CreateExtensionStmt schema arg */".to_string();
                };
                out.push_str(" SCHEMA ");
                out.push_str(&ident(v, IdentCtx::Column));
            }
            "new_version" => {
                let Node::String(v) = d.arg.as_ref() else {
                    return "/* unsupported: CreateExtensionStmt version arg */".to_string();
                };
                out.push_str(" VERSION ");
                out.push_str(&quoted_string(v));
            }
            "cascade" => {
                let Node::AConst(c) = d.arg.as_ref() else {
                    return "/* unsupported: CreateExtensionStmt cascade arg */".to_string();
                };
                if c.bool != Some(true) {
                    return "/* unsupported: CreateExtensionStmt cascade arg */".to_string();
                }
                out.push_str(" CASCADE");
            }
            _ => return "/* unsupported: CreateExtensionStmt option name */".to_string(),
        }
    }
    out
}

/// 列/约束元素表（`CREATE FOREIGN TABLE` 的 `(…)` 内容）渲染；元素形状
/// 复用既有 `ColumnDef` / `Constraint` / `TableLikeClause` 渲染器。
fn foreign_table_elements_sql(elts: &[Node]) -> Option<String> {
    let mut out = String::new();
    for (i, elt) in elts.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match elt {
            Node::ColumnDef(c) => out.push_str(&column_def_sql(c)),
            Node::Constraint(c) => out.push_str(&table_constraint_sql(c)),
            Node::TableLikeClause(c) => out.push_str(&table_like_clause_sql(c)),
            _ => return None,
        }
    }
    Some(out)
}

/// `CREATE FOREIGN TABLE [IF NOT EXISTS] name (cols…) [INHERITS (…)]
/// SERVER s [OPTIONS (…)]` 与 `… PARTITION OF parent …` 形态。
fn create_foreign_table_sql(n: &CreateForeignTableStmt) -> String {
    let b = &n.base;
    if !b.constraints.is_empty()
        || !b.options.is_empty()
        || b.of_typename.is_some()
        || b.access_method.is_some()
        || b.tablespacename.is_some()
        || b.oncommit != OnCommitAction::Noop
        || b.relation.relpersistence != 'p'
        || b.relation.alias.is_some()
        || !b.part_spec.is_empty()
    {
        return "/* unsupported: CreateForeignTableStmt base clauses */".to_string();
    }
    let mut out = String::from("CREATE FOREIGN TABLE ");
    if b.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&rel_name_sql(&b.relation));
    if !b.partbound.is_empty() {
        let Node::PartitionBoundSpec(bound) = b.partbound.as_ref() else {
            return "/* unsupported: CreateForeignTableStmt partbound */".to_string();
        };
        if b.inh_relations.len() != 1 {
            return "/* unsupported: CreateForeignTableStmt partition parent list */".to_string();
        }
        let Some(Node::RangeVar(parent)) = b.inh_relations.first() else {
            return "/* unsupported: CreateForeignTableStmt partition parent */".to_string();
        };
        if parent.alias.is_some() {
            return "/* unsupported: CreateForeignTableStmt partition parent alias */".to_string();
        }
        out.push_str(" PARTITION OF ");
        out.push_str(&rel_name_sql(parent));
        if !b.table_elts.is_empty() {
            let Some(elts) = foreign_table_elements_sql(&b.table_elts) else {
                return "/* unsupported: CreateForeignTableStmt table element */".to_string();
            };
            out.push_str(" (");
            out.push_str(&elts);
            out.push(')');
        }
        out.push(' ');
        out.push_str(&partition_bound_sql(bound));
    } else {
        let Some(elts) = foreign_table_elements_sql(&b.table_elts) else {
            return "/* unsupported: CreateForeignTableStmt table element */".to_string();
        };
        out.push_str(" (");
        out.push_str(&elts);
        out.push(')');
        if !b.inh_relations.is_empty() {
            out.push_str(" INHERITS (");
            for (i, rel) in b.inh_relations.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let Node::RangeVar(rv) = rel else {
                    return "/* unsupported: CreateForeignTableStmt INHERITS parent */"
                        .to_string();
                };
                if rv.alias.is_some() {
                    return "/* unsupported: CreateForeignTableStmt INHERITS alias */".to_string();
                }
                out.push_str(&rel_name_sql(rv));
            }
            out.push(')');
        }
    }
    out.push_str(" SERVER ");
    out.push_str(&ident(&n.servername, IdentCtx::Column));
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: CreateForeignTableStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// 点分名字符串（`any_name` 的 canonical 形态）逐段引号化还原。
fn dotted_name_from_string_sql(name: &str) -> String {
    name.split('.')
        .map(|part| ident(part, IdentCtx::Column))
        .collect::<Vec<_>>()
        .join(".")
}

/// `CREATE ASSERTION name CHECK (expr) [DEFERRABLE [INITIALLY DEFERRED]]
/// [NOT VALID] [NO INHERIT]`（`constraint.contype = Assertion`）。
fn create_assertion_sql(n: &CreateAssertionStmt) -> String {
    let c = &n.constraint;
    if c.contype != ConstrType::Assertion
        || !c.keys.is_empty()
        || !c.including.is_empty()
        || !c.exclusions.is_empty()
        || !c.options.is_empty()
        || !c.where_clause.is_empty()
        || !c.cooked_expr.is_empty()
    {
        return "/* unsupported: CreateAssertionStmt constraint shape */".to_string();
    }
    let Some(name) = &c.conname else {
        return "/* unsupported: CreateAssertionStmt name */".to_string();
    };
    if c.raw_expr.is_empty() {
        return "/* unsupported: CreateAssertionStmt expr */".to_string();
    }
    let mut out = format!(
        "CREATE ASSERTION {} CHECK ({})",
        dotted_name_from_string_sql(name),
        expr_sql(&c.raw_expr)
    );
    append_deferrable(&mut out, c);
    if c.skip_validation {
        out.push_str(" NOT VALID");
    }
    if c.is_no_inherit {
        out.push_str(" NO INHERIT");
    }
    out
}

/// `operator_def_list`（`ColLabel = operator_def_arg|NONE, …`）渲染。
fn operator_def_list_sql(items: &[Node]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let Node::DefElem(d) = item else {
            return None;
        };
        let key = ident(&d.defname, IdentCtx::Label);
        if d.arg.is_empty() {
            parts.push(format!("{key} = NONE"));
        } else {
            parts.push(format!("{key} = {}", def_arg_sql(&d.arg)?));
        }
    }
    Some(parts.join(", "))
}

/// `ALTER TYPE name SET (operator_def_list)`。
fn alter_type_sql(n: &AlterTypeStmt) -> String {
    let Some(name) = name_list_sql(&n.type_name) else {
        return "/* unsupported: AlterTypeStmt name */".to_string();
    };
    let Some(opts) = operator_def_list_sql(&n.options) else {
        return "/* unsupported: AlterTypeStmt options */".to_string();
    };
    format!("ALTER TYPE {name} SET ({opts})")
}

/// `RangeTableSample`（`FROM` 项）：`<rel [AS alias]> TABLESAMPLE
/// method (args…) [REPEATABLE (expr)]`。
fn range_table_sample_sql(ts: &RangeTableSample) -> String {
    let Node::RangeVar(rel) = ts.relation.as_ref() else {
        return "/* unsupported: RangeTableSample relation */".to_string();
    };
    let Some(method) = name_list_sql(&ts.method) else {
        return "/* unsupported: RangeTableSample method */".to_string();
    };
    if ts.args.is_empty() {
        return "/* unsupported: RangeTableSample args */".to_string();
    }
    let mut args = Vec::with_capacity(ts.args.len());
    for a in &ts.args {
        if a.is_empty() {
            return "/* unsupported: RangeTableSample arg */".to_string();
        }
        args.push(expr_sql(a));
    }
    let mut out = format!(
        "{} TABLESAMPLE {} ({})",
        rangevar_sql(rel),
        method,
        args.join(", ")
    );
    if !ts.repeatable.is_empty() {
        out.push_str(" REPEATABLE (");
        out.push_str(&expr_sql(&ts.repeatable));
        out.push(')');
    }
    out
}

/// `CREATE [DEFAULT] CONVERSION name FOR 'from' TO 'to' FROM func`。
fn create_conversion_sql(n: &CreateConversionStmt) -> String {
    let Some(name) = name_list_sql(&n.conversion_name) else {
        return "/* unsupported: CreateConversionStmt name */".to_string();
    };
    let Some(func) = name_list_sql(&n.func_name) else {
        return "/* unsupported: CreateConversionStmt function */".to_string();
    };
    format!(
        "CREATE {}CONVERSION {} FOR {} TO {} FROM {}",
        if n.def { "DEFAULT " } else { "" },
        name,
        quoted_string(&n.for_encoding_name),
        quoted_string(&n.to_encoding_name),
        func
    )
}

/// `ALTER {TABLE|INDEX|MATERIALIZED VIEW} ALL IN TABLESPACE orig
/// [OWNED BY roles] SET TABLESPACE new [NOWAIT]`。
fn alter_table_move_all_sql(n: &AlterTableMoveAllStmt) -> String {
    let keyword = match n.objtype {
        ObjectType::Table => "TABLE",
        ObjectType::Index => "INDEX",
        ObjectType::MatView => "MATERIALIZED VIEW",
        _ => return "/* unsupported: AlterTableMoveAllStmt object type */".to_string(),
    };
    let mut parts = Vec::with_capacity(n.roles.len());
    for r in &n.roles {
        let Node::RoleSpec(spec) = r else {
            return "/* unsupported: AlterTableMoveAllStmt role */".to_string();
        };
        parts.push(role_spec_sql(spec));
    }
    let mut out = format!(
        "ALTER {} ALL IN TABLESPACE {}",
        keyword,
        ident(&n.orig_tablespacename, IdentCtx::Column)
    );
    if !parts.is_empty() {
        out.push_str(" OWNED BY ");
        out.push_str(&parts.join(", "));
    }
    out.push_str(" SET TABLESPACE ");
    out.push_str(&ident(&n.new_tablespacename, IdentCtx::Column));
    if n.nowait {
        out.push_str(" NOWAIT");
    }
    out
}

/// `XMLTABLE` 列选项 canonical 顺序：`PATH expr [DEFAULT expr] [NOT NULL]`。
fn range_table_func_col_sql(c: &RangeTableFuncCol) -> String {
    if c.is_for_ordinality {
        if c.type_name.is_some()
            || !c.colexpr.is_empty()
            || !c.coldefexpr.is_empty()
            || c.is_not_null
        {
            return "/* unsupported: XMLTABLE ordinality column shape */".to_string();
        }
        return format!(
            "{} FOR ORDINALITY",
            ident(&c.colname, IdentCtx::Column)
        );
    }
    let Some(t) = &c.type_name else {
        return "/* unsupported: XMLTABLE column without type */".to_string();
    };
    let mut out = format!(
        "{} {}",
        ident(&c.colname, IdentCtx::Column),
        type_sql(t)
    );
    if !c.colexpr.is_empty() {
        out.push_str(" PATH ");
        out.push_str(&expr_sql(&c.colexpr));
    }
    if !c.coldefexpr.is_empty() {
        out.push_str(" DEFAULT ");
        out.push_str(&expr_sql(&c.coldefexpr));
    }
    if c.is_not_null {
        out.push_str(" NOT NULL");
    }
    out
}

/// `[LATERAL] XMLTABLE([XMLNAMESPACES(…), ] rowexpr PASSING docexpr
/// COLUMNS col …) [AS alias]`。
fn range_table_func_sql(rt: &RangeTableFunc) -> String {
    if rt.columns.is_empty() {
        return "/* unsupported: XMLTABLE without columns */".to_string();
    }
    let mut out = String::new();
    if rt.lateral {
        out.push_str("LATERAL ");
    }
    out.push_str("XMLTABLE(");
    if !rt.namespaces.is_empty() {
        let mut parts = Vec::with_capacity(rt.namespaces.len());
        for ns in &rt.namespaces {
            let Node::ResTarget(t) = ns else {
                return "/* unsupported: XMLTABLE namespace */".to_string();
            };
            if !t.indirection.is_empty() {
                return "/* unsupported: XMLTABLE namespace indirection */".to_string();
            }
            let val = expr_sql(&t.val);
            match &t.name {
                Some(name) => parts.push(format!(
                    "{} AS {}",
                    val,
                    ident(name, IdentCtx::Label)
                )),
                None => parts.push(format!("DEFAULT {val}")),
            }
        }
        out.push_str("XMLNAMESPACES(");
        out.push_str(&parts.join(", "));
        out.push_str("), ");
    }
    if rt.rowexpr.is_empty() || rt.docexpr.is_empty() {
        return "/* unsupported: XMLTABLE without expressions */".to_string();
    }
    out.push_str(&expr_sql(&rt.rowexpr));
    out.push_str(" PASSING ");
    out.push_str(&expr_sql(&rt.docexpr));
    out.push_str(" COLUMNS ");
    let mut cols = Vec::with_capacity(rt.columns.len());
    for col in &rt.columns {
        let Node::RangeTableFuncCol(c) = col else {
            return "/* unsupported: XMLTABLE column */".to_string();
        };
        cols.push(range_table_func_col_sql(c));
    }
    out.push_str(&cols.join(", "));
    out.push(')');
    if let Some(a) = &rt.alias {
        out.push_str(" AS ");
        out.push_str(&ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(&alias_colnames_sql(&a.colnames));
        }
    }
    out
}

fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::Empty => "NULL",
        Node::RawStmt(_) => "RawStmt",
        Node::SelectStmt(_) => "SelectStmt",
        Node::ResTarget(_) => "ResTarget",
        Node::AConst(_) => "A_Const",
        Node::SetToDefault(_) => "SetToDefault",
        Node::ParamRef(_) => "ParamRef",
        Node::String(_) => "String",
        Node::AStar => "A_Star",
        Node::ColumnRef(_) => "ColumnRef",
        Node::RangeVar(_) => "RangeVar",
        Node::JoinExpr(_) => "JoinExpr",
        Node::AExpr(_) => "A_Expr",
        Node::BoolExpr(_) => "BoolExpr",
        Node::NullTest(_) => "NullTest",
        Node::BooleanTest(_) => "BooleanTest",
        Node::TypeCast(_) => "TypeCast",
        Node::CollateClause(_) => "CollateClause",
        Node::CaseExpr(_) => "CaseExpr",
        Node::CaseWhen(_) => "CaseWhen",
        Node::RowExpr(_) => "RowExpr",
        Node::CoalesceExpr(_) => "CoalesceExpr",
        Node::MinMaxExpr(_) => "MinMaxExpr",
        Node::SQLValueFunction(_) => "SQLValueFunction",
        Node::XmlExpr(_) => "XmlExpr",
        Node::XmlSerialize(_) => "XmlSerialize",
        Node::FuncCall(_) => "FuncCall",
        Node::NamedArgExpr(_) => "NamedArgExpr",
        Node::WindowDef(_) => "WindowDef",
        Node::List(_) => "List",
        Node::SortBy(_) => "SortBy",
        Node::InsertStmt(_) => "InsertStmt",
        Node::UpdateStmt(_) => "UpdateStmt",
        Node::DeleteStmt(_) => "DeleteStmt",
        Node::WithClause(_) => "WithClause",
        Node::CommonTableExpr(_) => "CommonTableExpr",
        Node::RangeSubselect(_) => "RangeSubselect",
        Node::SubLink(_) => "SubLink",
        Node::CurrentOfExpr(_) => "CurrentOfExpr",
        Node::CTESearchClause(_) => "CTESearchClause",
        Node::CTECycleClause(_) => "CTECycleClause",
        Node::CreateStmt(_) => "CreateStmt",
        Node::ColumnDef(_) => "ColumnDef",
        Node::Constraint(_) => "Constraint",
        Node::IndexStmt(_) => "IndexStmt",
        Node::DropStmt(_) => "DropStmt",
        Node::AlterTableStmt(_) => "AlterTableStmt",
        Node::AlterTableCmd(_) => "AlterTableCmd",
        Node::IndexElem(_) => "IndexElem",
        Node::OnConflictClause(_) => "OnConflictClause",
        Node::MultiAssignRef(_) => "MultiAssignRef",
        Node::ViewStmt(_) => "ViewStmt",
        Node::CreateTableAsStmt(_) => "CreateTableAsStmt",
        Node::IntoClause(_) => "IntoClause",
        Node::RenameStmt(_) => "RenameStmt",
        Node::AlterObjectSchemaStmt(_) => "AlterObjectSchemaStmt",
        Node::AlterOwnerStmt(_) => "AlterOwnerStmt",
        Node::Alias(_) => "Alias",
        Node::RangeFunction(_) => "RangeFunction",
        Node::LockingClause(_) => "LockingClause",
        Node::GroupingSet(_) => "GroupingSet",
        Node::GroupingFunc(_) => "GroupingFunc",
        Node::TransactionStmt(_) => "TransactionStmt",
        Node::TransactionCmd(_) => "TransactionCmd",
        Node::VariableSetStmt(_) => "VariableSetStmt",
        Node::VariableShowStmt(_) => "VariableShowStmt",
        Node::PrepareStmt(_) => "PrepareStmt",
        Node::ExecuteStmt(_) => "ExecuteStmt",
        Node::DeallocateStmt(_) => "DeallocateStmt",
        Node::VacuumStmt(_) => "VacuumStmt",
        Node::VacuumRelation(_) => "VacuumRelation",
        Node::ListenStmt(_) => "ListenStmt",
        Node::NotifyStmt(_) => "NotifyStmt",
        Node::UnlistenStmt(_) => "UnlistenStmt",
        Node::DiscardStmt(_) => "DiscardStmt",
        Node::ClosePortalStmt(_) => "ClosePortalStmt",
        Node::FetchStmt(_) => "FetchStmt",
        Node::DeclareCursorStmt(_) => "DeclareCursorStmt",
        Node::ExplainStmt(_) => "ExplainStmt",
        Node::LockStmt(_) => "LockStmt",
        Node::CreateSeqStmt(_) => "CreateSeqStmt",
        Node::AlterSeqStmt(_) => "AlterSeqStmt",
        Node::CreateSchemaStmt(_) => "CreateSchemaStmt",
        Node::DefElem(_) => "DefElem",
        Node::RoleSpec(_) => "RoleSpec",
        Node::TypeName(_) => "TypeName",
        Node::PartitionSpec(_) => "PartitionSpec",
        Node::PartitionElem(_) => "PartitionElem",
        Node::PartitionBoundSpec(_) => "PartitionBoundSpec",
        Node::PartitionCmd(_) => "PartitionCmd",
        Node::ReplicaIdentityStmt(_) => "ReplicaIdentityStmt",
        Node::AArrayExpr(_) => "AArrayExpr",
        Node::AIndices(_) => "AIndices",
        Node::AIndirection(_) => "AIndirection",
        Node::JsonFormat(_) => "JsonFormat",
        Node::JsonReturning(_) => "JsonReturning",
        Node::JsonOutput(_) => "JsonOutput",
        Node::JsonValueExpr(_) => "JsonValueExpr",
        Node::JsonKeyValue(_) => "JsonKeyValue",
        Node::JsonObjectConstructor(_) => "JsonObjectConstructor",
        Node::JsonArrayConstructor(_) => "JsonArrayConstructor",
        Node::JsonArrayQueryConstructor(_) => "JsonArrayQueryConstructor",
        Node::JsonAggConstructor(_) => "JsonAggConstructor",
        Node::JsonObjectAgg(_) => "JsonObjectAgg",
        Node::JsonArrayAgg(_) => "JsonArrayAgg",
        Node::JsonIsPredicate(_) => "JsonIsPredicate",
        Node::MergeStmt(_) => "MergeStmt",
        Node::MergeWhenClause(_) => "MergeWhenClause",
        Node::TruncateStmt(_) => "TruncateStmt",
        Node::CopyStmt(_) => "CopyStmt",
        Node::CallStmt(_) => "CallStmt",
        Node::DoStmt(_) => "DoStmt",
        Node::RefreshMatViewStmt(_) => "RefreshMatViewStmt",
        Node::TableLikeClause(_) => "TableLikeClause",
        Node::ConstraintsSetStmt(_) => "ConstraintsSetStmt",
        Node::FunctionParameter(_) => "FunctionParameter",
        Node::ObjectWithArgs(_) => "ObjectWithArgs",
        Node::CreateFunctionStmt(_) => "CreateFunctionStmt",
        Node::ReturnStmt(_) => "ReturnStmt",
        Node::AlterFunctionStmt(_) => "AlterFunctionStmt",
        Node::DefineStmt(_) => "DefineStmt",
        Node::AlterOperatorStmt(_) => "AlterOperatorStmt",
        Node::CreateCastStmt(_) => "CreateCastStmt",
        Node::CreateTransformStmt(_) => "CreateTransformStmt",
        Node::CompositeTypeStmt(_) => "CompositeTypeStmt",
        Node::CreateEnumStmt(_) => "CreateEnumStmt",
        Node::CreateRangeStmt(_) => "CreateRangeStmt",
        Node::AlterEnumStmt(_) => "AlterEnumStmt",
        Node::CreateAmStmt(_) => "CreateAmStmt",
        Node::CreateOpClassStmt(_) => "CreateOpClassStmt",
        Node::CreateOpClassItem(_) => "CreateOpClassItem",
        Node::CreateOpFamilyStmt(_) => "CreateOpFamilyStmt",
        Node::AlterOpFamilyStmt(_) => "AlterOpFamilyStmt",
        Node::AlterTSDictionaryStmt(_) => "AlterTSDictionaryStmt",
        Node::AlterTSConfigurationStmt(_) => "AlterTSConfigurationStmt",
        Node::AlterCollationStmt(_) => "AlterCollationStmt",
        Node::CreateTrigStmt(_) => "CreateTrigStmt",
        Node::TriggerTransition(_) => "TriggerTransition",
        Node::RuleStmt(_) => "RuleStmt",
        Node::CreateEventTrigStmt(_) => "CreateEventTrigStmt",
        Node::AlterEventTrigStmt(_) => "AlterEventTrigStmt",
        Node::AlterObjectDependsStmt(_) => "AlterObjectDependsStmt",
        Node::CreateRoleStmt(_) => "CreateRoleStmt",
        Node::AlterRoleStmt(_) => "AlterRoleStmt",
        Node::AlterRoleSetStmt(_) => "AlterRoleSetStmt",
        Node::GrantStmt(_) => "GrantStmt",
        Node::GrantRoleStmt(_) => "GrantRoleStmt",
        Node::AccessPriv(_) => "AccessPriv",
        Node::PrivTarget(_) => "PrivTarget",
        Node::AlterDefaultPrivilegesStmt(_) => "AlterDefaultPrivilegesStmt",
        Node::CreatePolicyStmt(_) => "CreatePolicyStmt",
        Node::AlterPolicyStmt(_) => "AlterPolicyStmt",
        Node::SecLabelStmt(_) => "SecLabelStmt",
        Node::CreatedbStmt(_) => "CreatedbStmt",
        Node::AlterDatabaseStmt(_) => "AlterDatabaseStmt",
        Node::AlterDatabaseRefreshCollStmt(_) => "AlterDatabaseRefreshCollStmt",
        Node::AlterDatabaseSetStmt(_) => "AlterDatabaseSetStmt",
        Node::DropdbStmt(_) => "DropdbStmt",
        Node::CreateTableSpaceStmt(_) => "CreateTableSpaceStmt",
        Node::AlterTableSpaceOptionsStmt(_) => "AlterTableSpaceOptionsStmt",
        Node::DropTableSpaceStmt(_) => "DropTableSpaceStmt",
        Node::CreateStatsStmt(_) => "CreateStatsStmt",
        Node::AlterStatsStmt(_) => "AlterStatsStmt",
        Node::StatsElem(_) => "StatsElem",
        Node::ClusterStmt(_) => "ClusterStmt",
        Node::ReindexStmt(_) => "ReindexStmt",
        Node::CheckPointStmt => "CheckPointStmt",
        Node::LoadStmt(_) => "LoadStmt",
        Node::AlterSystemStmt(_) => "AlterSystemStmt",
        Node::CreateFdwStmt(_) => "CreateFdwStmt",
        Node::AlterFdwStmt(_) => "AlterFdwStmt",
        Node::CreateForeignServerStmt(_) => "CreateForeignServerStmt",
        Node::AlterForeignServerStmt(_) => "AlterForeignServerStmt",
        Node::CreateUserMappingStmt(_) => "CreateUserMappingStmt",
        Node::AlterUserMappingStmt(_) => "AlterUserMappingStmt",
        Node::DropUserMappingStmt(_) => "DropUserMappingStmt",
        Node::ImportQual(_) => "ImportQual",
        Node::ImportForeignSchemaStmt(_) => "ImportForeignSchemaStmt",
        Node::CreatePublicationStmt(_) => "CreatePublicationStmt",
        Node::AlterPublicationStmt(_) => "AlterPublicationStmt",
        Node::PublicationObjSpec(_) => "PublicationObjSpec",
        Node::PublicationTable(_) => "PublicationTable",
        Node::CreateSubscriptionStmt(_) => "CreateSubscriptionStmt",
        Node::AlterSubscriptionStmt(_) => "AlterSubscriptionStmt",
        Node::DropSubscriptionStmt(_) => "DropSubscriptionStmt",
        Node::AlterExtensionStmt(_) => "AlterExtensionStmt",
        Node::AlterExtensionContentsStmt(_) => "AlterExtensionContentsStmt",
        Node::DropOwnedStmt(_) => "DropOwnedStmt",
        Node::ReassignOwnedStmt(_) => "ReassignOwnedStmt",
        Node::CommentStmt(_) => "CommentStmt",
        Node::DropRoleStmt(_) => "DropRoleStmt",
        Node::CreateDomainStmt(_) => "CreateDomainStmt",
        Node::AlterDomainStmt(_) => "AlterDomainStmt",
        Node::CreatePLangStmt(_) => "CreatePLangStmt",
        Node::CreateExtensionStmt(_) => "CreateExtensionStmt",
        Node::CreateForeignTableStmt(_) => "CreateForeignTableStmt",
        Node::CreateAssertionStmt(_) => "CreateAssertionStmt",
        Node::AlterTypeStmt(_) => "AlterTypeStmt",
        Node::RangeTableSample(_) => "RangeTableSample",
        Node::CreateConversionStmt(_) => "CreateConversionStmt",
        Node::RangeTableFunc(_) => "RangeTableFunc",
        Node::RangeTableFuncCol(_) => "RangeTableFuncCol",
        Node::AlterTableMoveAllStmt(_) => "AlterTableMoveAllStmt",
    }
}

// ------------------------------------------------------ 第二十九片：FDW/SERVER/USER MAPPING/SUBSCRIPTION/PUBLICATION/EXTENSION/OWNED

/// `OPTIONS (generic_option_list)`（`create_generic_options` /
/// `alter_generic_options` 产物；`alter_generic_option_elem` 的
/// SET/ADD/DROP 前缀按 defaction 还原；值恒 `Sconst` 字符串——canonical
/// 单引号字面量）。
fn generic_options_sql(options: &[Node]) -> Option<String> {
    if options.is_empty() {
        return Some(String::new());
    }
    let mut parts = Vec::with_capacity(options.len());
    for o in options {
        let Node::DefElem(d) = o else {
            return None;
        };
        if d.defnamespace.is_some() {
            return None;
        }
        let body = match d.defaction {
            DefElemAction::Unspec => {
                let Node::String(v) = d.arg.as_ref() else {
                    return None;
                };
                format!("{} {}", ident(&d.defname, IdentCtx::Column), quoted_string(v))
            }
            DefElemAction::Set | DefElemAction::Add => {
                let Node::String(v) = d.arg.as_ref() else {
                    return None;
                };
                format!(
                    "{} {} {}",
                    if d.defaction == DefElemAction::Set { "SET" } else { "ADD" },
                    ident(&d.defname, IdentCtx::Column),
                    quoted_string(v)
                )
            }
            DefElemAction::Drop => {
                if !d.arg.is_empty() {
                    return None;
                }
                format!("DROP {}", ident(&d.defname, IdentCtx::Column))
            }
        };
        parts.push(body);
    }
    Some(format!("OPTIONS ({})", parts.join(", ")))
}

/// `fdw_option` 列表（`HANDLER h[.attr…]` / `NO HANDLER` / `VALIDATOR v` /
/// `NO VALIDATOR`；arg = handler_name 的 `Node::List(String)` 或 NULL）。
fn fdw_func_options_sql(func_options: &[Node]) -> Option<String> {
    let mut parts = Vec::with_capacity(func_options.len());
    for o in func_options {
        let Node::DefElem(d) = o else {
            return None;
        };
        if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec {
            return None;
        }
        let keyword = match d.defname.as_str() {
            "handler" => "HANDLER",
            "validator" => "VALIDATOR",
            _ => return None,
        };
        let body = if d.arg.is_empty() {
            format!("NO {keyword}")
        } else {
            let Node::List(name) = d.arg.as_ref() else {
                return None;
            };
            let mut dotted = String::new();
            for (i, part) in name.iter().enumerate() {
                let Node::String(p) = part else {
                    return None;
                };
                if i > 0 {
                    dotted.push('.');
                }
                dotted.push_str(&ident(p, IdentCtx::Column));
            }
            format!("{keyword} {dotted}")
        };
        parts.push(body);
    }
    Some(parts.join(" "))
}

/// `CREATE FOREIGN DATA WRAPPER name [HANDLER|VALIDATOR …] [OPTIONS (…)]`。
fn create_fdw_sql(n: &CreateFdwStmt) -> String {
    let mut out = format!(
        "CREATE FOREIGN DATA WRAPPER {}",
        ident(&n.fdwname, IdentCtx::Column)
    );
    let Some(func) = fdw_func_options_sql(&n.func_options) else {
        return "/* unsupported: CreateFdwStmt fdw option */".to_string();
    };
    if !func.is_empty() {
        out.push(' ');
        out.push_str(&func);
    }
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: CreateFdwStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `ALTER FOREIGN DATA WRAPPER name [HANDLER|VALIDATOR …] [OPTIONS (…)]`
/// （`fdw_options` 独写形态无 OPTIONS——options = NIL，同空渲染）。
fn alter_fdw_sql(n: &AlterFdwStmt) -> String {
    let mut out = format!(
        "ALTER FOREIGN DATA WRAPPER {}",
        ident(&n.fdwname, IdentCtx::Column)
    );
    let Some(func) = fdw_func_options_sql(&n.func_options) else {
        return "/* unsupported: AlterFdwStmt fdw option */".to_string();
    };
    if !func.is_empty() {
        out.push(' ');
        out.push_str(&func);
    }
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: AlterFdwStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `CREATE SERVER [IF NOT EXISTS] name [TYPE 't'] [VERSION 'v']
/// FOREIGN DATA WRAPPER fdw [OPTIONS (…)]`。`VERSION NULL` 与缺省同 AST
/// （上游 NULL）→ canonical 省略。
fn create_server_sql(n: &CreateForeignServerStmt) -> String {
    let mut out = String::from("CREATE SERVER");
    if n.if_not_exists {
        out.push_str(" IF NOT EXISTS");
    }
    out.push(' ');
    out.push_str(&ident(&n.servername, IdentCtx::Column));
    if let Some(t) = &n.servertype {
        out.push_str(" TYPE ");
        out.push_str(&quoted_string(t));
    }
    if let Some(v) = &n.version {
        out.push_str(" VERSION ");
        out.push_str(&quoted_string(v));
    }
    out.push_str(" FOREIGN DATA WRAPPER ");
    out.push_str(&ident(&n.fdwname, IdentCtx::Column));
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: CreateForeignServerStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `ALTER SERVER name [VERSION 'v'|VERSION NULL] [OPTIONS (…)]`
/// （`has_version` 承载 VERSION 子句书写痕迹；`VERSION NULL` 渲染 NULL）。
fn alter_server_sql(n: &AlterForeignServerStmt) -> String {
    let mut out = format!("ALTER SERVER {}", ident(&n.servername, IdentCtx::Column));
    if n.has_version {
        out.push_str(" VERSION ");
        match &n.version {
            Some(v) => out.push_str(&quoted_string(v)),
            None => out.push_str("NULL"),
        }
    }
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: AlterForeignServerStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `CREATE USER MAPPING [IF NOT EXISTS] FOR auth_ident SERVER name
/// [OPTIONS (…)]`（`FOR USER` 臂与 `CURRENT_USER` 同 AST——canonical 取
/// `CURRENT_USER`）。
fn create_user_mapping_sql(n: &CreateUserMappingStmt) -> String {
    let mut out = String::from("CREATE USER MAPPING");
    if n.if_not_exists {
        out.push_str(" IF NOT EXISTS");
    }
    out.push_str(" FOR ");
    out.push_str(&role_spec_sql(&n.user));
    out.push_str(" SERVER ");
    out.push_str(&ident(&n.servername, IdentCtx::Column));
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: CreateUserMappingStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `ALTER USER MAPPING FOR auth_ident SERVER name OPTIONS (…)`。
fn alter_user_mapping_sql(n: &AlterUserMappingStmt) -> String {
    let mut out = format!(
        "ALTER USER MAPPING FOR {} SERVER {}",
        role_spec_sql(&n.user),
        ident(&n.servername, IdentCtx::Column)
    );
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: AlterUserMappingStmt option */".to_string();
    };
    if opts.is_empty() {
        return "/* unsupported: AlterUserMappingStmt without options */".to_string();
    }
    out.push(' ');
    out.push_str(&opts);
    out
}

/// `DROP USER MAPPING [IF EXISTS] FOR auth_ident SERVER name`。
fn drop_user_mapping_sql(n: &DropUserMappingStmt) -> String {
    let mut out = String::from("DROP USER MAPPING");
    if n.missing_ok {
        out.push_str(" IF EXISTS");
    }
    out.push_str(" FOR ");
    out.push_str(&role_spec_sql(&n.user));
    out.push_str(" SERVER ");
    out.push_str(&ident(&n.servername, IdentCtx::Column));
    out
}

/// 发布/导入共用的关系名渲染（`inh` 还原 `ONLY` 前缀；`tbl *` 显式继承
/// 形态与缺省同 AST——canonical 裸名）。
fn publication_relation_sql(rv: &RangeVar) -> String {
    let name = rangevar_name_sql(rv);
    if rv.inh {
        name
    } else {
        format!("ONLY {name}")
    }
}

/// `IMPORT FOREIGN SCHEMA remote [LIMIT TO (rels) | EXCEPT (rels)]
/// FROM SERVER server INTO local [OPTIONS (…)]`。
fn import_foreign_schema_sql(n: &ImportForeignSchemaStmt) -> String {
    let mut out = format!(
        "IMPORT FOREIGN SCHEMA {}",
        ident(&n.remote_schema, IdentCtx::Column)
    );
    match n.list_type {
        ImportForeignSchemaType::All => {}
        ImportForeignSchemaType::LimitTo | ImportForeignSchemaType::Except => {
            let mut rels = Vec::with_capacity(n.table_list.len());
            for t in &n.table_list {
                let Node::RangeVar(rv) = t else {
                    return "/* unsupported: ImportForeignSchemaStmt relation */".to_string();
                };
                rels.push(publication_relation_sql(rv));
            }
            let keyword = if n.list_type == ImportForeignSchemaType::LimitTo {
                "LIMIT TO"
            } else {
                "EXCEPT"
            };
            out.push_str(&format!(" {} ({})", keyword, rels.join(", ")));
        }
    }
    out.push_str(" FROM SERVER ");
    out.push_str(&ident(&n.server_name, IdentCtx::Column));
    out.push_str(" INTO ");
    out.push_str(&ident(&n.local_schema, IdentCtx::Column));
    let Some(opts) = generic_options_sql(&n.options) else {
        return "/* unsupported: ImportForeignSchemaStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `PublicationObjSpec` 单对象渲染。canonical 关键字规则（reparse 稳定）：
/// - TABLE：`location == 0`（`TABLE relation_expr` / extended 臂不设
///   location）→ 还原 `TABLE` 前缀；续接臂（location = 对象名位置）→ 裸形；
/// - TABLES IN SCHEMA：位置 0 或类型切换臂渲染 `TABLES IN SCHEMA`（两臂
///   location = 名字位置同形）；与前驱同类型的续接取裸形；
/// - CURRENT_SCHEMA：位置 0（列表首对象，`TABLES IN SCHEMA CURRENT_SCHEMA`
///   关键字臂）→ 全关键字形；续接取裸 `CURRENT_SCHEMA`（两形态同 AST）。
fn publication_obj_sql(obj: &PublicationObjSpec, first: bool, prev: PublicationObjSpecType) -> Option<String> {
    // CURRENT_SCHEMA 的关键字臂（arm 3，location = CURRENT_SCHEMA 位置）与
    // 续接臂（arm 7，location 同位）同 AST——关键字规则只按列表位置：
    // 首对象必须是关键字臂（续接首对象上游同文案拒绝），其余取裸形。
    let keyword = match obj.pubobjtype {
        PublicationObjSpecType::Table => obj.location == 0 || prev != PublicationObjSpecType::Table,
        PublicationObjSpecType::TablesInSchema => {
            first || prev != PublicationObjSpecType::TablesInSchema
        }
        PublicationObjSpecType::TablesInCurSchema => first,
        PublicationObjSpecType::Continuation => return None,
    };
    let body = match obj.pubobjtype {
        PublicationObjSpecType::Table => {
            let pt = obj.pubtable.as_ref()?;
            let mut out = publication_relation_sql(&pt.relation);
            if !pt.columns.is_empty() {
                let mut cols = Vec::with_capacity(pt.columns.len());
                for c in &pt.columns {
                    let Node::String(c) = c else {
                        return None;
                    };
                    cols.push(ident(c, IdentCtx::Column));
                }
                out.push_str(&format!(" ({})", cols.join(", ")));
            }
            if !pt.where_clause.is_empty() {
                out.push_str(&format!(" WHERE ({})", expr_sql(&pt.where_clause)));
            }
            out
        }
        PublicationObjSpecType::TablesInSchema => {
            ident(obj.name.as_deref()?, IdentCtx::Column)
        }
        PublicationObjSpecType::TablesInCurSchema => "CURRENT_SCHEMA".to_string(),
        PublicationObjSpecType::Continuation => return None,
    };
    Some(if keyword {
        match obj.pubobjtype {
            PublicationObjSpecType::Table => format!("TABLE {body}"),
            PublicationObjSpecType::TablesInSchema => {
                format!("TABLES IN SCHEMA {body}")
            }
            _ => format!("TABLES IN SCHEMA {body}"),
        }
    } else {
        body
    })
}

/// `pub_obj_list` 渲染（关键字规则见 [`publication_obj_sql`]；前驱类型
/// 由列表顺序推导）。
fn pub_obj_list_sql(objs: &[Node]) -> Option<String> {
    let mut parts = Vec::with_capacity(objs.len());
    let mut prev = PublicationObjSpecType::Continuation;
    for (i, o) in objs.iter().enumerate() {
        let Node::PublicationObjSpec(p) = o else {
            return None;
        };
        parts.push(publication_obj_sql(p, i == 0, prev)?);
        prev = p.pubobjtype;
    }
    Some(parts.join(", "))
}

/// `WITH (definition)` 选项尾缀（`opt_definition` 的 `DefElem` 列表；
/// 复用 reloptions 的 `k` / `k = v` 渲染——重解析得同节点）。
fn with_definition_sql(options: &[Node]) -> Option<String> {
    if options.is_empty() {
        return Some(String::new());
    }
    Some(format!("WITH ({})", def_elem_assign_list_sql(options)))
}

/// `CREATE PUBLICATION name [FOR ALL TABLES | FOR pub_obj_list]
/// [WITH (opts)]`。
fn create_publication_sql(n: &CreatePublicationStmt) -> String {
    let mut out = format!("CREATE PUBLICATION {}", ident(&n.pubname, IdentCtx::Column));
    if n.for_all_tables {
        out.push_str(" FOR ALL TABLES");
    } else if !n.pubobjects.is_empty() {
        let Some(objs) = pub_obj_list_sql(&n.pubobjects) else {
            return "/* unsupported: CreatePublicationStmt object */".to_string();
        };
        out.push_str(" FOR ");
        out.push_str(&objs);
    }
    let Some(opts) = with_definition_sql(&n.options) else {
        return "/* unsupported: CreatePublicationStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `ALTER PUBLICATION name SET (opts) | ADD|SET|DROP pub_obj_list`。
fn alter_publication_sql(n: &AlterPublicationStmt) -> String {
    let mut out = format!("ALTER PUBLICATION {}", ident(&n.pubname, IdentCtx::Column));
    match n.action {
        None => {
            if !n.pubobjects.is_empty() {
                return "/* unsupported: AlterPublicationStmt mixed form */".to_string();
            }
            let Some(opts) = with_definition_sql(&n.options) else {
                return "/* unsupported: AlterPublicationStmt option */".to_string();
            };
            if opts.is_empty() {
                return "/* unsupported: AlterPublicationStmt empty options */".to_string();
            }
            out.push_str(" SET ");
            // `SET definition` 不带 WITH 关键字（语法即 `SET (…)`）。
            let Node::DefElem(_) = n.options.first().unwrap() else {
                return "/* unsupported: AlterPublicationStmt option */".to_string();
            };
            out.push_str(&format!("({})", def_elem_assign_list_sql(&n.options)));
        }
        Some(action) => {
            if !n.options.is_empty() {
                return "/* unsupported: AlterPublicationStmt mixed form */".to_string();
            }
            let Some(objs) = pub_obj_list_sql(&n.pubobjects) else {
                return "/* unsupported: AlterPublicationStmt object */".to_string();
            };
            let keyword = match action {
                AlterPublicationAction::AddObjects => "ADD",
                AlterPublicationAction::DropObjects => "DROP",
                AlterPublicationAction::SetObjects => "SET",
            };
            out.push_str(&format!(" {keyword} {objs}"));
        }
    }
    out
}

/// `CREATE SUBSCRIPTION name CONNECTION 'conn' PUBLICATION pubs [WITH (opts)]`。
fn create_subscription_sql(n: &CreateSubscriptionStmt) -> String {
    let mut out = format!(
        "CREATE SUBSCRIPTION {} CONNECTION {}",
        ident(&n.subname, IdentCtx::Column),
        quoted_string(&n.conninfo)
    );
    let mut pubs = Vec::with_capacity(n.publication.len());
    for p in &n.publication {
        let Node::String(p) = p else {
            return "/* unsupported: CreateSubscriptionStmt publication */".to_string();
        };
        pubs.push(ident(p, IdentCtx::Column));
    }
    out.push_str(" PUBLICATION ");
    out.push_str(&pubs.join(", "));
    let Some(opts) = with_definition_sql(&n.options) else {
        return "/* unsupported: CreateSubscriptionStmt option */".to_string();
    };
    if !opts.is_empty() {
        out.push(' ');
        out.push_str(&opts);
    }
    out
}

/// `ALTER SUBSCRIPTION name` 九形态。
fn alter_subscription_sql(n: &AlterSubscriptionStmt) -> String {
    let mut out = format!("ALTER SUBSCRIPTION {}", ident(&n.subname, IdentCtx::Column));
    match n.kind {
        AlterSubscriptionType::Options => {
            let Some(opts) = with_definition_sql(&n.options) else {
                return "/* unsupported: AlterSubscriptionStmt option */".to_string();
            };
            if opts.is_empty() {
                return "/* unsupported: AlterSubscriptionStmt empty options */".to_string();
            }
            out.push_str(&format!(" SET ({})", def_elem_assign_list_sql(&n.options)));
        }
        AlterSubscriptionType::Connection => {
            let Some(conn) = &n.conninfo else {
                return "/* unsupported: AlterSubscriptionStmt conninfo */".to_string();
            };
            out.push_str(&format!(" CONNECTION {}", quoted_string(conn)));
        }
        AlterSubscriptionType::Refresh => {
            out.push_str(" REFRESH PUBLICATION");
            let Some(opts) = with_definition_sql(&n.options) else {
                return "/* unsupported: AlterSubscriptionStmt option */".to_string();
            };
            if !opts.is_empty() {
                out.push(' ');
                out.push_str(&opts);
            }
        }
        AlterSubscriptionType::AddPublication
        | AlterSubscriptionType::DropPublication
        | AlterSubscriptionType::SetPublication => {
            let keyword = match n.kind {
                AlterSubscriptionType::AddPublication => "ADD",
                AlterSubscriptionType::DropPublication => "DROP",
                _ => "SET",
            };
            let mut pubs = Vec::with_capacity(n.publication.len());
            for p in &n.publication {
                let Node::String(p) = p else {
                    return "/* unsupported: AlterSubscriptionStmt publication */".to_string();
                };
                pubs.push(ident(p, IdentCtx::Column));
            }
            out.push_str(&format!(" {keyword} PUBLICATION {}", pubs.join(", ")));
            let Some(opts) = with_definition_sql(&n.options) else {
                return "/* unsupported: AlterSubscriptionStmt option */".to_string();
            };
            if !opts.is_empty() {
                out.push(' ');
                out.push_str(&opts);
            }
        }
        AlterSubscriptionType::Enabled => {
            // ENABLE/DISABLE 同节点（上游同）：options = [enabled 布尔项]。
            if n.options.len() != 1 {
                return "/* unsupported: AlterSubscriptionStmt enabled options */".to_string();
            }
            let Node::DefElem(d) = &n.options[0] else {
                return "/* unsupported: AlterSubscriptionStmt enabled options */".to_string();
            };
            if d.defname != "enabled" {
                return "/* unsupported: AlterSubscriptionStmt enabled options */".to_string();
            }
            let Node::AConst(c) = d.arg.as_ref() else {
                return "/* unsupported: AlterSubscriptionStmt enabled options */".to_string();
            };
            let Some(enabled) = c.bool else {
                return "/* unsupported: AlterSubscriptionStmt enabled value */".to_string();
            };
            out.push_str(if enabled { " ENABLE" } else { " DISABLE" });
        }
        AlterSubscriptionType::Skip => {
            let Some(opts) = with_definition_sql(&n.options) else {
                return "/* unsupported: AlterSubscriptionStmt option */".to_string();
            };
            if opts.is_empty() {
                return "/* unsupported: AlterSubscriptionStmt empty options */".to_string();
            }
            out.push_str(&format!(" SKIP ({})", def_elem_assign_list_sql(&n.options)));
        }
    }
    out
}

/// `DROP SUBSCRIPTION [IF EXISTS] name [CASCADE|RESTRICT]`（RESTRICT 缺省
/// 省略）。
fn drop_subscription_sql(n: &DropSubscriptionStmt) -> String {
    let mut out = String::from("DROP SUBSCRIPTION");
    if n.missing_ok {
        out.push_str(" IF EXISTS");
    }
    out.push(' ');
    out.push_str(&ident(&n.subname, IdentCtx::Column));
    if n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `ALTER EXTENSION name UPDATE [TO 'v'] …`。
fn alter_extension_sql(n: &AlterExtensionStmt) -> String {
    let mut out = format!("ALTER EXTENSION {} UPDATE", ident(&n.extname, IdentCtx::Column));
    for o in &n.options {
        let Node::DefElem(d) = o else {
            return "/* unsupported: AlterExtensionStmt option */".to_string();
        };
        if d.defnamespace.is_some() || d.defaction != DefElemAction::Unspec || d.defname != "new_version" {
            return "/* unsupported: AlterExtensionStmt option name */".to_string();
        }
        let Node::String(v) = d.arg.as_ref() else {
            return "/* unsupported: AlterExtensionStmt option value */".to_string();
        };
        out.push_str(" TO ");
        out.push_str(&quoted_string(v));
    }
    out
}

/// `ALTER EXTENSION name ADD|DROP <object>`——object_type_name /
/// object_type_any_name / 函数族 / CAST / DOMAIN / TRANSFORM /
/// OPERATOR CLASS|FAMILY / TYPE 各对象关键字与形状还原。
fn alter_extension_contents_sql(n: &AlterExtensionContentsStmt) -> String {
    let action = match n.action {
        AlterExtensionAction::Add => "ADD",
        AlterExtensionAction::Drop => "DROP",
    };
    let object: Option<String> = match n.objtype {
        // 裸名形态（object_type_name name）。
        ObjectType::Database
        | ObjectType::Role
        | ObjectType::Subscription
        | ObjectType::Tablespace
        | ObjectType::AccessMethod
        | ObjectType::EventTrigger
        | ObjectType::Extension
        | ObjectType::Fdw
        | ObjectType::Language
        | ObjectType::Publication
        | ObjectType::Schema
        | ObjectType::ForeignServer => ident_of(&n.object),
        // any_name 形态（object_type_any_name any_name）。
        ObjectType::Table
        | ObjectType::Sequence
        | ObjectType::View
        | ObjectType::MatView
        | ObjectType::Index
        | ObjectType::ForeignTable
        | ObjectType::Collation
        | ObjectType::Conversion
        | ObjectType::StatisticExt => any_name_of(&n.object),
        ObjectType::TsParser | ObjectType::TsDictionary | ObjectType::TsTemplate
        | ObjectType::TsConfiguration => any_name_of(&n.object),
        // 函数族（ObjectWithArgs）。
        ObjectType::Aggregate => {
            let Node::ObjectWithArgs(owa) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt aggregate */".to_string();
            };
            aggr_with_argtypes_sql(owa)
        }
        ObjectType::Function | ObjectType::Procedure | ObjectType::Routine => {
            let Node::ObjectWithArgs(owa) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt function */".to_string();
            };
            func_with_argtypes_sql(owa)
        }
        ObjectType::Operator => {
            let Node::ObjectWithArgs(owa) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt operator */".to_string();
            };
            oper_with_argtypes_sql(owa)
        }
        // CAST (src AS tgt)。
        ObjectType::Cast => {
            let Node::List(pair) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt cast */".to_string();
            };
            let [Node::TypeName(src), Node::TypeName(tgt)] = pair.as_slice() else {
                return "/* unsupported: AlterExtensionContentsStmt cast pair */".to_string();
            };
            Some(format!("({} AS {})", type_sql(src), type_sql(tgt)))
        }
        // DOMAIN typename / TYPE typename。
        ObjectType::Domain => {
            let Node::TypeName(t) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt domain */".to_string();
            };
            Some(type_sql(t))
        }
        ObjectType::Type => {
            let Node::TypeName(t) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt type */".to_string();
            };
            Some(type_sql(t))
        }
        // TRANSFORM FOR type LANGUAGE lang。
        ObjectType::Transform => {
            let Node::List(pair) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt transform */".to_string();
            };
            let [Node::TypeName(t), Node::String(lang)] = pair.as_slice() else {
                return "/* unsupported: AlterExtensionContentsStmt transform pair */".to_string();
            };
            Some(format!(
                "TRANSFORM FOR {} LANGUAGE {}",
                type_sql(t),
                ident(lang, IdentCtx::Column)
            ))
        }
        // OPERATOR CLASS|FAMILY any_name USING am（object = lcons(am, any_name)）。
        ObjectType::OpClass | ObjectType::OpFamily => {
            let Node::List(parts) = n.object.as_ref() else {
                return "/* unsupported: AlterExtensionContentsStmt opclass */".to_string();
            };
            let [Node::String(am), rest @ ..] = parts.as_slice() else {
                return "/* unsupported: AlterExtensionContentsStmt opclass shape */".to_string();
            };
            let Some(name) = name_list_sql(rest) else {
                return "/* unsupported: AlterExtensionContentsStmt opclass name */".to_string();
            };
            Some(format!("{name} USING {}", ident(am, IdentCtx::Column)))
        }
        _ => None,
    };
    let keyword: &str = match n.objtype {
        ObjectType::Database => "DATABASE",
        ObjectType::Role => "ROLE",
        ObjectType::Subscription => "SUBSCRIPTION",
        ObjectType::Tablespace => "TABLESPACE",
        ObjectType::AccessMethod => "ACCESS METHOD",
        ObjectType::EventTrigger => "EVENT TRIGGER",
        ObjectType::Extension => "EXTENSION",
        ObjectType::Fdw => "FOREIGN DATA WRAPPER",
        ObjectType::Language => "LANGUAGE",
        ObjectType::Publication => "PUBLICATION",
        ObjectType::Schema => "SCHEMA",
        ObjectType::ForeignServer => "SERVER",
        ObjectType::Table => "TABLE",
        ObjectType::Sequence => "SEQUENCE",
        ObjectType::View => "VIEW",
        ObjectType::MatView => "MATERIALIZED VIEW",
        ObjectType::Index => "INDEX",
        ObjectType::ForeignTable => "FOREIGN TABLE",
        ObjectType::Collation => "COLLATION",
        ObjectType::Conversion => "CONVERSION",
        ObjectType::StatisticExt => "STATISTICS",
        ObjectType::TsParser => "TEXT SEARCH PARSER",
        ObjectType::TsDictionary => "TEXT SEARCH DICTIONARY",
        ObjectType::TsTemplate => "TEXT SEARCH TEMPLATE",
        ObjectType::TsConfiguration => "TEXT SEARCH CONFIGURATION",
        ObjectType::Aggregate => "AGGREGATE",
        ObjectType::Function => "FUNCTION",
        ObjectType::Procedure => "PROCEDURE",
        ObjectType::Routine => "ROUTINE",
        ObjectType::Operator => "OPERATOR",
        ObjectType::Cast => "CAST",
        ObjectType::Domain => "DOMAIN",
        ObjectType::Type => "TYPE",
        ObjectType::Transform => "",
        ObjectType::OpClass => "OPERATOR CLASS",
        ObjectType::OpFamily => "OPERATOR FAMILY",
        _ => return "/* unsupported: AlterExtensionContentsStmt object type */".to_string(),
    };
    let object = match object {
        Some(o) => o,
        None => return "/* unsupported: AlterExtensionContentsStmt object */".to_string(),
    };
    if keyword.is_empty() {
        format!(
            "ALTER EXTENSION {} {} {}",
            ident(&n.extname, IdentCtx::Column),
            action,
            object
        )
    } else {
        format!(
            "ALTER EXTENSION {} {} {} {}",
            ident(&n.extname, IdentCtx::Column),
            action,
            keyword,
            object
        )
    }
}

/// 裸名对象（`Node::String`）渲染。
fn ident_of(node: &Node) -> Option<String> {
    let Node::String(name) = node else {
        return None;
    };
    Some(ident(name, IdentCtx::Column))
}

/// any_name（`Node::List(String)`）渲染。
fn any_name_of(node: &Node) -> Option<String> {
    let Node::List(parts) = node else {
        return None;
    };
    name_list_sql(parts)
}

/// `DROP OWNED BY role_list [CASCADE]`（RESTRICT 缺省省略）。
fn drop_owned_sql(n: &DropOwnedStmt) -> String {
    let mut out = String::from("DROP OWNED BY ");
    let mut roles = Vec::with_capacity(n.roles.len());
    for r in &n.roles {
        let Node::RoleSpec(spec) = r else {
            return "/* unsupported: DropOwnedStmt role */".to_string();
        };
        roles.push(role_spec_sql(spec));
    }
    out.push_str(&roles.join(", "));
    if n.behavior == DropBehavior::Cascade {
        out.push_str(" CASCADE");
    }
    out
}

/// `REASSIGN OWNED BY role_list TO newrole`。
fn reassign_owned_sql(n: &ReassignOwnedStmt) -> String {
    let mut roles = Vec::with_capacity(n.roles.len());
    for r in &n.roles {
        let Node::RoleSpec(spec) = r else {
            return "/* unsupported: ReassignOwnedStmt role */".to_string();
        };
        roles.push(role_spec_sql(spec));
    }
    format!(
        "REASSIGN OWNED BY {} TO {}",
        roles.join(", "),
        role_spec_sql(&n.newrole)
    )
}
