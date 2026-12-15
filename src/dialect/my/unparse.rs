//! MySQL AST → canonical SQL（P2 首片已直译子集的“解析与重建”）。
//!
//! 口径与 PG/SQLite 重建一致（见 `src/dialect/pg/unparse.rs`）：同方言 AST
//! 直接还原为 SQL，保证再解析后 **AST 同构**（含 `offset` 字节位置），不承诺
//! 与任意输入逐字节相同。
//! - 多语句以 `; ` 分隔，末句不带分号；
//! - 标识符：满足 `[A-Za-z_$][A-Za-z0-9_$]*` 且不是本词法器识别关键字
//!   （`SELECT/FROM/WHERE/AS/TRUE/FALSE/NULL/DUAL`）时裸写，否则反引号包裹
//!   （`` ` `` 加倍）。这样本片 canonical 输出再解析仍是同一 AST；
//! - 字符串：单引号 + 反斜杠转义（`\'` `\\` `\0` `\n` `\r` `\t` `\b` `\Z`）；
//! - 整数/小数/浮点按 AST 值渲染；`Value::Null` → `NULL`；布尔 → `TRUE/FALSE`；
//! - FROM 为 `TableRefsClause`/`Join`：逗号交叉连接按左结合展平为 `t1, t2`；
//!   带 `ON` 的 `[INNER|CROSS] JOIN` 规范化为 `JOIN … ON …`；`LEFT [OUTER]`/
//!   `RIGHT [OUTER] JOIN` 规范化为 `LEFT JOIN`/`RIGHT JOIN`（OUTER 与
//!   INNER/CROSS 拼写不进入 AST，故不可重建）；`USING (col, …)` 按 AST
//!   重建；`NATURAL [LEFT|RIGHT] JOIN` 保留 NATURAL；`STRAIGHT_JOIN` 保留
//!   拼写；`FULL [OUTER] JOIN`（adapt 扩展）规范化为 `FULL JOIN`；
//!   `TableSource` 渲染 `table [AS alias]`；
//! - WHERE 表达式（WHERE 片）：`AND`/`OR`/`NOT`、比较（`= <> < <= > >= <=>`）、
//!   `IS [NOT] NULL`、`[NOT] IN (list)`、`[NOT] BETWEEN a AND b`、
//!   `[NOT] LIKE p [ESCAPE c]`、括号表达式；结构由 AST 决定，解析产生的
//!   括号组带显式 `ParenthesesExpr`（原样输出），手写 AST 中违反优先级/
//!   结合性的子节点由渲染器补括号（见下方算术片）；`LIKE` 的缺省 escape
//!   反斜杠不输出 `ESCAPE`；
//! - SELECT 选项：`DISTINCT` / 显式 `ALL`（ORDER/LIMIT 片）；
//! - 聚合（GROUP/HAVING/聚合片）：`COUNT(*)` / `COUNT(e)` / `SUM`/`MIN`/`MAX`/
//!   `AVG(e)`（`GROUP_CONCAT` 与聚合内 DISTINCT/ORDER BY/OVER 不进入 AST）；
//! - `GROUP BY`：复用 `ByItem` 逐项 `expr [ASC|DESC]`，`WITH ROLLUP` 按 AST
//!   追加；`HAVING` 表达式直接复用 WHERE 的 `expr_sql`；
//! - `ORDER BY`：逐项 `expr [ASC|DESC]`；隐式升序不写 `ASC`（`null_order`
//!   为 `true`），显式 `ASC` 必须保留（`null_order = false`），以保证 AST
//!   同构；
//! - `LIMIT`：无 offset 写 `LIMIT count`；有 offset 规范化为
//!   `LIMIT offset, count`（`LIMIT n OFFSET m` 输入会改写为逗号形式，属
//!   canonical 化偏差，见 docs）；
//! - 子集外节点/字段渲染为 `/* unsupported: … */` 显式标记，绝不静默输出
//!   语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）；
//! - 集合运算片：`SetOprStmt` 先渲染 `SetOprSelectList`（逐项按
//!   `AfterSetOperator` 写 `UNION`/`UNION ALL`/`INTERSECT`/`EXCEPT`），再追加
//!   上提的 `ORDER BY`/`LIMIT`；嵌套分组（`(SELECT …)` / `(… UNION …)`）
//!   按上游 `SetOprSelectList.Restore` **恒加括号**；顶层 `is_in_braces` 同样
//!   重建括号。`SubqueryExpr` 恒输出 `( … )`。
//! - DML 片：`INSERT [IGNORE] INTO <table> [(cols)] VALUES (…), (…)` /
//!   `INSERT INTO <table> [(cols)] <query>`；`REPLACE INTO …`（`is_replace`）；
//!   `ON DUPLICATE KEY UPDATE col = expr, …` 追加在 VALUES/SELECT 之后；
//!   `UPDATE [IGNORE] <table> SET col = expr, … [WHERE …] [ORDER BY …]
//!   [LIMIT n]`；`DELETE FROM <table> [WHERE …] [ORDER BY …] [LIMIT n]`。
//!   `columns:None` 省略清单、`Some([])` 输出 `()`（复刻上游 nil vs 空切片）；
//!   `INTO` 恒输出；`setlist`（`INSERT … SET col = expr`，DML/查询杂项片起
//!   可由解析产生）输出 `SET` 形态；
//! - DDL 剩余 + 变量/参数片：`INSERT/UPDATE/REPLACE` 的优先级在语句关键字
//!   之后、`IGNORE` 之前输出；`PARTITION (…)`（`InsertStmt.partition_names`
//!   在表引用之后、`TableName.partition_names` 由 `table_name_sql` 渲染）；
//!   `DEFAULT`（无名 `DefaultExpr`）与 `?`（`ParamMarkerExpr`）恒输出该
//!   单词；`@var`/`@@[global.|session.]var`（名字反引号化，`@@local.` 归一
//!   `@@session.`）；`SET @a = 1, GLOBAL x = 'y'`（`:=` 归一 `=`、
//!   `ON`/`BINARY` 值按字符串字面量拼写）；`ALTER TABLE` 全族直译子集
//!   （多拼写归一见 docs §3.17：`RENAME AS/= → TO`、`RENAME KEY → INDEX`、
//!   `DROP KEY → INDEX`、`DROP CONSTRAINT → CHECK`、`MODIFY/CHANGE` 恒带
//!   `COLUMN`）；`CREATE TABLE … LIKE src`（括号形态归一）；
//!   `CREATE INDEX … USING BTREE|HASH ON …`（恒输出 `ON` 之前位置）；
//!   `DROP INDEX [IF EXISTS] i ON t`；视图 `ALGORITHM = MERGE|TEMPTABLE`/
//!   `SQL SECURITY INVOKER` 缺省不输出（`DEFINER` 不可由解析产生）；
//! - 算术/一元/普通函数片：二元 `+ - * / %` 与比较/逻辑共用**优先级感知**
//!   渲染（镜像语法 `%left`/`%right`/`%prec` 声明）：左子 `prec < parent`、
//!   右子 `prec <= parent` 时补括号，因此 `Mul(Plus(a,b),c)` 输出
//!   `(a + b) * c`、`Minus(a,Minus(b,c))` 输出 `a - (b - c)`；解析产生的
//!   括号组是显式 `ParenthesesExpr`，canonical 输出与输入逐字节相同。
//!   一元 `+ - ~ !` 输出 `+x`/`-x`/`~x`/`!x`（`-` 的操作数以 `-` 开头时
//!   输出 `- -x`，避免 `--` 注释）；`NOT` 按“紧随其后的完整 Expression”
//!   平铺输出（解析产生的 `NOT(a = 1)` 不会额外加括号）。普通函数调用输出
//!   `name(args…)`，函数名保留词法原文拼写（必要时反引号）。
//! - 算术补全片：`BinaryOperationExpr` 的位运算/移位/`DIV` 与新优先级层级
//!   （`OR` < `XOR` < `AND` < 比较 < `|` < `&` < 移位 < `+ -` <
//!   `* / % DIV` < `^` < 一元）；`DATE_ADD`/`DATE_SUB`（`expr ± INTERVAL
//!   n unit`）重建 `INTERVAL` 拼写（数量平铺渲染，不加括号）。
//! - CASE/CAST 片：`CaseExpr` 输出 `CASE [value] WHEN … THEN … [ELSE …] END`
//!   （简单/搜索 CASE 同节点）；`FuncCastExpr` 按 `FunctionType` 输出
//!   `CAST(expr AS type)` 或 `CONVERT(expr, type)`，目标类型由
//!   `cast_type_sql` 渲染（`SIGNED`/`UNSIGNED`/`CHAR[(n)]`/`VARCHAR[(n)]`/
//!   `TEXT[(n)]`/`DECIMAL[(p[, s])]`/`DATE`/`TIME[(fsp)]`/`DATETIME[(fsp)]`/
//!   `TIMESTAMP[(fsp)]`/`YEAR`/`JSON`/`DOUBLE`/`FLOAT`）；与默认值等价的
//!   显式精度（`DECIMAL(10, 0)`、`TIME(0)` 等）规范化为更短拼写
//!   （`REAL`/`FLOAT(30)`/`DOUBLE PRECISION` → `DOUBLE`）。类型化字面量
//!   （`FuncCallExpr` 的 `date`/`time`/`timestamp` + 单字符串实参）输出
//!   `DATE '…'` 形态。不可由解析产生的形态（`BINARY` 运算符、显式字符集、
//!   空 `WHEN` 列表）输出 `/* unsupported: … */`。
//! - 查询组合片：`WITH [RECURSIVE] name[(cols)] AS (query), …` 按
//!   `SelectStmt.with` / `SetOprStmt.with` / `UpdateStmt.with` /
//!   `DeleteStmt.with` 前置；`with_before_braces` 区分 `WITH … (SELECT …)`
//!   与 `(WITH … SELECT …)`。派生表渲染 `(query) AS alias`；标量子查询、
//!   `IN (subquery)`、`[NOT] EXISTS`、`op ANY|ALL (subquery)` 恒带括号
//!   （`SOME` 规范化为 `ANY`）。递归 CTE 只重建关键字，不做语义校验。
//! - 窗口/关键字函数片：`WindowFuncExpr` 输出
//!   `NAME(args…) [FROM LAST] [IGNORE NULLS] OVER spec [FILTER (WHERE …)]`
//!   （聚合窗口名大写、具名窗口函数名保留拼写、`COUNT(*)` 同构）；`OVER w`
//!   纯别名不加括号，`OVER ( … )` 依次 ref/PARTITION BY/ORDER BY/帧；
//!   `WINDOW` 定义在 HAVING 后、ORDER BY 前；帧单边界（`end == CURRENT ROW`）
//!   输出单边界，否则 `BETWEEN a AND b`；`IsTruthExpr` 输出
//!   `expr IS [NOT] TRUE|FALSE`；`COALESCE`/`LEFT`/`RIGHT` 关键字裸写，
//!   `MOD(a,b)` 折成 `a % b`，`IS UNKNOWN` 折成 `IS NULL`。

use super::ast::{
    AggregateFuncExpr, AlterTableSpec, AlterTableStmt, AlterTableType, Assignment, ByItem,
    CastFunctionType, ColumnDef, ColumnName, ColumnOption, ColumnOptionType,
    CommonTableExpression, CreateIndexStmt, CreateTableStmt, CreateViewStmt, DeleteStmt,
    DropIndexStmt, DropTableStmt, ExplainForStmt, ExplainStmt, Expr, FieldList, FieldType,
    FieldTypeTp, FulltextSearchModifier, FuncCallExpr, GroupByClause, IndexDef, IndexDefType,
    IndexPartSpecification, IndexKeyType, IndexType, InsertStmt, Join, JoinType, Limit,
    MatchAgainst, MatchType, Op, ParseTree, PartitionDefinition, PartitionDefinitionClause,
    PartitionOptions, PartitionType, ReferOption, ReferenceDef, ResultSetNode, RoleIdentity,
    SelectField, SelectStmt, SelectStmtKind, SetOprItem, SetOprStmt, SetStmt, ShowStmt,
    ShowStmtType, Statement, TableName, TableOption, TableOptionType, TableRefsClause,
    TableSource, UpdateStmt, UserIdentity, VariableAssignment, VariableExpr, ViewCheckOption,
    Value, ValueExpr, WithClause, typed_literal_name,
    AnalyzeOpt, AnalyzeOptType, AnalyzeTableStmt, AuthOption, BeginMode, BeginStmt,
    CheckTableStmt, CommitStmt, CompletionType, DeallocateStmt, DoStmt, ExecuteStmt, FlushStmt,
    FlushStmtType, GrantLevel, GrantLevelType, GrantProxyStmt, GrantRoleStmt, GrantStmt,
    LoadDataStmt, LockTablesStmt, LogType, ObjectTypeType, OnDuplicateKeyHandlingType,
    PrepareStmt, PrivElem, RollbackStmt,
};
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

// ---------------------------------------------------------------------------
// 片 40：utility / 管理 / 事务语句族 canonical unparse
// ---------------------------------------------------------------------------

fn prepare_stmt_sql(p: &PrepareStmt) -> String {
    let mut out = format!("PREPARE {} FROM ", ident(&p.name));
    if let Some(v) = &p.sql_var {
        out.push_str(&variable_expr_sql(v));
    } else {
        out.push_str(&quoted_string(&p.sql_text));
    }
    out
}

fn execute_stmt_sql(e: &ExecuteStmt) -> String {
    let mut out = format!("EXECUTE {}", ident(&e.name));
    if !e.using_vars.is_empty() {
        let vars: Vec<String> = e.using_vars.iter().map(expr_sql).collect();
        out.push_str(" USING ");
        out.push_str(&vars.join(", "));
    }
    out
}

fn deallocate_stmt_sql(d: &DeallocateStmt) -> String {
    format!("DEALLOCATE PREPARE {}", ident(&d.name))
}

fn analyze_opt_sql(o: &AnalyzeOpt) -> String {
    let name = match o.tp {
        AnalyzeOptType::NumBuckets => "BUCKETS",
        AnalyzeOptType::NumTopN => "TOPN",
        AnalyzeOptType::CMSketchDepth => "CMSKETCH DEPTH",
        AnalyzeOptType::CMSketchWidth => "CMSKETCH WIDTH",
        AnalyzeOptType::NumSamples => "SAMPLES",
        AnalyzeOptType::SampleRate => "SAMPLERATE",
    };
    format!("{} {}", expr_sql(&o.value), name)
}

fn analyze_table_stmt_sql(a: &AnalyzeTableStmt) -> String {
    let mut out = String::from("ANALYZE ");
    if a.no_write_to_binlog {
        out.push_str("NO_WRITE_TO_BINLOG ");
    }
    out.push_str("TABLE ");
    let tables: Vec<String> = a.table_names.iter().map(table_name_sql).collect();
    out.push_str(&tables.join(", "));
    match a.histogram_operation {
        crate::dialect::my::ast::HistogramOperation::Update => {
            out.push_str(" UPDATE HISTOGRAM ON ");
            let cols: Vec<String> = a.column_names.iter().map(|c| ident(c)).collect();
            out.push_str(&cols.join(", "));
            if !a.analyze_opts.is_empty() {
                let opts: Vec<String> = a.analyze_opts.iter().map(analyze_opt_sql).collect();
                out.push_str(" WITH ");
                out.push_str(&opts.join(", "));
            }
        }
        crate::dialect::my::ast::HistogramOperation::Drop => {
            out.push_str(" DROP HISTOGRAM ON ");
            let cols: Vec<String> = a.column_names.iter().map(|c| ident(c)).collect();
            out.push_str(&cols.join(", "));
        }
        crate::dialect::my::ast::HistogramOperation::None => {
            if !a.partition_names.is_empty() {
                out.push_str(" PARTITION (");
                let parts: Vec<String> = a.partition_names.iter().map(|p| ident(p)).collect();
                out.push_str(&parts.join(", "));
                out.push(')');
            }
            if a.index_flag {
                out.push_str(" INDEX");
                if !a.index_names.is_empty() {
                    out.push(' ');
                    let names: Vec<String> = a.index_names.iter().map(|n| ident(n)).collect();
                    out.push_str(&names.join(", "));
                }
            } else {
                match a.column_choice {
                    crate::dialect::my::ast::ColumnChoice::DefaultChoice => {}
                    crate::dialect::my::ast::ColumnChoice::AllColumns => {
                        out.push_str(" ALL COLUMNS");
                    }
                    crate::dialect::my::ast::ColumnChoice::PredicateColumns => {
                        out.push_str(" PREDICATE COLUMNS");
                    }
                    crate::dialect::my::ast::ColumnChoice::ColumnList => {
                        out.push_str(" COLUMNS ");
                        let cols: Vec<String> = a.column_names.iter().map(|c| ident(c)).collect();
                        out.push_str(&cols.join(", "));
                    }
                }
            }
            if !a.analyze_opts.is_empty() {
                let opts: Vec<String> = a.analyze_opts.iter().map(analyze_opt_sql).collect();
                out.push_str(" WITH ");
                out.push_str(&opts.join(", "));
            }
        }
    }
    out
}

fn flush_stmt_sql(f: &FlushStmt) -> String {
    let mut out = String::from("FLUSH ");
    if f.no_write_to_binlog {
        out.push_str("NO_WRITE_TO_BINLOG ");
    }
    match f.tp {
        FlushStmtType::FlushPrivileges => out.push_str("PRIVILEGES"),
        FlushStmtType::FlushStatus => out.push_str("STATUS"),
        FlushStmtType::FlushLogs => {
            if f.log_type != LogType::Default {
                out.push_str(f.log_type.sql());
                out.push(' ');
            }
            out.push_str("LOGS");
            if let Some(ch) = &f.channel {
                out.push_str(" FOR CHANNEL ");
                out.push_str(&quoted_string(ch));
            }
        }
        FlushStmtType::FlushTables => {
            out.push_str("TABLES");
            if !f.tables.is_empty() {
                out.push(' ');
                let tables: Vec<String> = f.tables.iter().map(table_name_sql).collect();
                out.push_str(&tables.join(", "));
            }
            if f.read_lock {
                out.push_str(" WITH READ LOCK");
            }
            if f.for_export {
                out.push_str(" FOR EXPORT");
            }
        }
        FlushStmtType::FlushTiDBPlugin => {
            out.push_str("TIDB PLUGINS ");
            let plugins: Vec<String> = f.plugins.iter().map(|p| ident(p)).collect();
            out.push_str(&plugins.join(", "));
        }
        FlushStmtType::FlushHosts => out.push_str("HOSTS"),
        FlushStmtType::FlushClientErrorsSummary => out.push_str("CLIENT_ERRORS_SUMMARY"),
        FlushStmtType::FlushOptimizerCosts => out.push_str("OPTIMIZER_COSTS"),
        FlushStmtType::FlushUserResources => out.push_str("USER_RESOURCES"),
    }
    out
}

fn do_stmt_sql(d: &DoStmt) -> String {
    let exprs: Vec<String> = d.exprs.iter().map(expr_sql).collect();
    format!("DO {}", exprs.join(", "))
}

fn load_data_stmt_sql(l: &LoadDataStmt) -> String {
    let mut out = String::from("LOAD DATA");
    if l.low_priority {
        out.push_str(" LOW_PRIORITY");
    }
    if l.file_loc_ref == crate::dialect::my::ast::FileLocRef::Client {
        out.push_str(" LOCAL");
    }
    out.push_str(" INFILE ");
    out.push_str(&quoted_string(&l.path));
    if let Some(fmt) = &l.format {
        out.push_str(" FORMAT ");
        out.push_str(&quoted_string(fmt));
    }
    match l.on_duplicate {
        OnDuplicateKeyHandlingType::Error => {}
        OnDuplicateKeyHandlingType::Ignore => out.push_str(" IGNORE"),
        OnDuplicateKeyHandlingType::Replace => out.push_str(" REPLACE"),
    }
    out.push_str(" INTO TABLE ");
    out.push_str(&table_name_sql(&l.table));
    if let Some(cs) = &l.charset {
        out.push_str(" CHARACTER SET ");
        out.push_str(&ident(cs));
    }
    if let Some(fields) = &l.fields_info {
        out.push_str(" FIELDS");
        if let Some(t) = &fields.terminated {
            out.push_str(" TERMINATED BY ");
            out.push_str(&quoted_string(t));
        }
        if let Some(e) = &fields.enclosed {
            if fields.opt_enclosed {
                out.push_str(" OPTIONALLY ENCLOSED BY ");
            } else {
                out.push_str(" ENCLOSED BY ");
            }
            out.push_str(&quoted_string(e));
        }
        if let Some(e) = &fields.escaped {
            out.push_str(" ESCAPED BY ");
            out.push_str(&quoted_string(e));
        }
        if let Some(d) = &fields.defined_null_by {
            out.push_str(" DEFINED NULL BY ");
            out.push_str(&quoted_string(d));
            if fields.null_value_opt_enclosed {
                out.push_str(" OPTIONALLY ENCLOSED");
            }
        }
    }
    if let Some(lines) = &l.lines_info {
        out.push_str(" LINES");
        if let Some(s) = &lines.starting {
            out.push_str(" STARTING BY ");
            out.push_str(&quoted_string(s));
        }
        if let Some(t) = &lines.terminated {
            out.push_str(" TERMINATED BY ");
            out.push_str(&quoted_string(t));
        }
    }
    if let Some(n) = l.ignore_lines {
        out.push_str(&format!(" IGNORE {n} LINES"));
    }
    if !l.columns_and_user_vars.is_empty() {
        out.push_str(" (");
        let cols: Vec<String> = l
            .columns_and_user_vars
            .iter()
            .map(|cuv| {
                if let Some(c) = &cuv.column_name {
                    column_name_sql(c)
                } else if let Some(v) = &cuv.user_var {
                    variable_expr_sql(v)
                } else {
                    String::new()
                }
            })
            .collect();
        out.push_str(&cols.join(", "));
        out.push(')');
    }
    if !l.column_assignments.is_empty() {
        out.push_str(" SET ");
        out.push_str(&assignments_sql(&l.column_assignments));
    }
    if !l.options.is_empty() {
        out.push_str(" WITH ");
        let opts: Vec<String> = l
            .options
            .iter()
            .map(|o| match &o.value {
                Some(v) => format!("{} = {}", o.name, expr_sql(v)),
                None => o.name.clone(),
            })
            .collect();
        out.push_str(&opts.join(", "));
    }
    out
}

fn auth_option_sql(a: &AuthOption) -> String {
    if a.by_hash_string {
        if a.auth_plugin == "mysql_native_password" && !a.auth_plugin.is_empty() {
            return format!(" IDENTIFIED BY PASSWORD {}", quoted_string(&a.hash_string));
        }
        return format!(
            " IDENTIFIED WITH {} AS {}",
            ident(&a.auth_plugin),
            quoted_string(&a.hash_string)
        );
    }
    if a.by_auth_string {
        if a.auth_plugin.is_empty() {
            return format!(" IDENTIFIED BY {}", quoted_string(&a.auth_string));
        }
        return format!(
            " IDENTIFIED WITH {} BY {}",
            ident(&a.auth_plugin),
            quoted_string(&a.auth_string)
        );
    }
    if !a.auth_plugin.is_empty() {
        return format!(" IDENTIFIED WITH {}", ident(&a.auth_plugin));
    }
    String::new()
}

fn user_spec_sql(u: &super::ast::UserSpec) -> String {
    let mut out = user_sql(&u.user);
    if let Some(a) = &u.auth_opt {
        out.push_str(&auth_option_sql(a));
    }
    out
}

fn priv_elem_sql(p: &PrivElem) -> String {
    let mut out = if !p.symbols.is_empty() {
        p.symbols.clone()
    } else {
        p.priv_.sql().to_string()
    };
    if !p.cols.is_empty() {
        let cols: Vec<String> = p.cols.iter().map(column_name_sql).collect();
        out.push_str(" (");
        out.push_str(&cols.join(", "));
        out.push(')');
    }
    out
}

fn grant_level_sql(l: &GrantLevel) -> String {
    match l.level {
        GrantLevelType::Global => "*.*".to_string(),
        GrantLevelType::DB => {
            if l.db_name.is_empty() {
                "*".to_string()
            } else {
                format!("{}.*", ident(&l.db_name))
            }
        }
        GrantLevelType::Table => {
            if l.db_name.is_empty() {
                ident(&l.table_name)
            } else {
                format!("{}.{}", ident(&l.db_name), ident(&l.table_name))
            }
        }
    }
}

fn grant_stmt_sql(g: &GrantStmt) -> String {
    let mut out = String::from("GRANT ");
    let privs: Vec<String> = g.privs.iter().map(priv_elem_sql).collect();
    out.push_str(&privs.join(", "));
    out.push_str(" ON ");
    match g.object_type {
        ObjectTypeType::None => {}
        ObjectTypeType::Table => out.push_str("TABLE "),
        ObjectTypeType::Function => out.push_str("FUNCTION "),
        ObjectTypeType::Procedure => out.push_str("PROCEDURE "),
    }
    out.push_str(&grant_level_sql(&g.level));
    out.push_str(" TO ");
    let users: Vec<String> = g.users.iter().map(user_spec_sql).collect();
    out.push_str(&users.join(", "));
    if !g.auth_token_or_tls_options.is_empty() {
        out.push_str(" REQUIRE");
        for (i, t) in g.auth_token_or_tls_options.iter().enumerate() {
            if i > 0 {
                out.push_str(" AND");
            }
            match t.tp {
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::TlsNone => {
                    out.push_str(" NONE");
                }
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::Ssl => out.push_str(" SSL"),
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::X509 => out.push_str(" X509"),
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::Issuer => {
                    out.push_str(" ISSUER ");
                    out.push_str(&quoted_string(&t.value));
                }
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::Subject => {
                    out.push_str(" SUBJECT ");
                    out.push_str(&quoted_string(&t.value));
                }
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::Cipher => {
                    out.push_str(" CIPHER ");
                    out.push_str(&quoted_string(&t.value));
                }
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::San => {
                    out.push_str(" SAN ");
                    out.push_str(&quoted_string(&t.value));
                }
                crate::dialect::my::ast::AuthTokenOrTLSOptionType::TokenIssuer => {
                    out.push_str(" TOKEN_ISSUER ");
                    out.push_str(&quoted_string(&t.value));
                }
            }
        }
    }
    if g.with_grant {
        out.push_str(" WITH GRANT OPTION");
    }
    out
}

fn grant_proxy_stmt_sql(g: &GrantProxyStmt) -> String {
    let mut out = format!("GRANT PROXY ON {} TO ", user_sql(&g.local_user));
    let users: Vec<String> = g.external_users.iter().map(user_sql).collect();
    out.push_str(&users.join(", "));
    if g.with_grant {
        out.push_str(" WITH GRANT OPTION");
    }
    out
}

fn grant_role_stmt_sql(g: &GrantRoleStmt) -> String {
    let roles: Vec<String> = g.roles.iter().map(role_sql).collect();
    let users: Vec<String> = g.users.iter().map(user_sql).collect();
    format!("GRANT {} TO {}", roles.join(", "), users.join(", "))
}

fn check_table_stmt_sql(c: &CheckTableStmt) -> String {
    let tables: Vec<String> = c.tables.iter().map(table_name_sql).collect();
    let mut out = format!("CHECK TABLES {}", tables.join(", "));
    for o in &c.options {
        out.push(' ');
        out.push_str(o.sql());
    }
    out
}

fn lock_tables_stmt_sql(l: &LockTablesStmt) -> String {
    let locks: Vec<String> = l
        .table_locks
        .iter()
        .map(|t| {
            let mut s = table_name_sql(&t.table);
            if !t.alias.is_empty() {
                s.push_str(" AS ");
                s.push_str(&ident(&t.alias));
            }
            s.push(' ');
            s.push_str(t.lock_type.sql());
            s
        })
        .collect();
    format!("LOCK TABLES {}", locks.join(", "))
}

fn begin_stmt_sql(b: &BeginStmt) -> String {
    let mut chars: Vec<String> = Vec::new();
    if b.read_only {
        chars.push("READ ONLY".to_string());
    }
    if b.read_write {
        chars.push("READ WRITE".to_string());
    }
    if b.with_consistent_snapshot {
        chars.push("WITH CONSISTENT SNAPSHOT".to_string());
    }
    if b.causal_consistency_only {
        chars.push("WITH CAUSAL CONSISTENCY ONLY".to_string());
    }
    if b.mode == BeginMode::Pessimistic {
        return "BEGIN PESSIMISTIC".to_string();
    }
    if b.mode == BeginMode::Optimistic {
        return "BEGIN OPTIMISTIC".to_string();
    }
    if chars.is_empty() && b.as_of.is_none() {
        return "BEGIN".to_string();
    }
    let mut out = String::from("START TRANSACTION");
    if !chars.is_empty() {
        out.push(' ');
        out.push_str(&chars.join(", "));
    }
    out
}

fn commit_stmt_sql(c: &CommitStmt) -> String {
    let mut out = String::from("COMMIT");
    match c.completion_type {
        CompletionType::Default => {}
        CompletionType::Chain => out.push_str(" AND CHAIN"),
        CompletionType::Release => out.push_str(" RELEASE"),
    }
    out
}

fn rollback_stmt_sql(r: &RollbackStmt) -> String {
    if !r.savepoint_name.is_empty() {
        return format!("ROLLBACK TO SAVEPOINT {}", ident(&r.savepoint_name));
    }
    let mut out = String::from("ROLLBACK");
    match r.completion_type {
        CompletionType::Default => {}
        CompletionType::Chain => out.push_str(" AND CHAIN"),
        CompletionType::Release => out.push_str(" RELEASE"),
    }
    out
}

fn stmt_sql(stmt: &Statement) -> String {
    match stmt {
        Statement::Select(sel) => select_sql(sel),
        Statement::SetOpr(s) => set_op_stmt_sql(s),
        Statement::Insert(ins) => insert_sql(ins),
        Statement::Update(u) => update_sql(u),
        Statement::Delete(d) => delete_sql(d),
        Statement::CreateTable(c) => create_table_sql(c),
        Statement::CreateIndex(c) => create_index_sql(c),
        Statement::DropTable(d) => drop_table_sql(d),
        Statement::AlterTable(a) => alter_table_sql(a),
        Statement::CreateView(v) => create_view_sql(v),
        Statement::DropIndex(d) => drop_index_sql(d),
        Statement::Set(s) => set_stmt_sql(s),
        Statement::Explain(e) => explain_stmt_sql(e),
        Statement::ExplainFor(e) => explain_for_sql(e),
        Statement::Show(s) => show_stmt_sql(s),
        Statement::Prepare(p) => prepare_stmt_sql(p),
        Statement::Execute(e) => execute_stmt_sql(e),
        Statement::Deallocate(d) => deallocate_stmt_sql(d),
        Statement::AnalyzeTable(a) => analyze_table_stmt_sql(a),
        Statement::Flush(f) => flush_stmt_sql(f),
        Statement::Use(u) => format!("USE {}", ident(&u.db_name)),
        Statement::Call(c) => format!("CALL {}", func_call_sql(&c.procedure)),
        Statement::Do(d) => do_stmt_sql(d),
        Statement::LoadData(l) => load_data_stmt_sql(l),
        Statement::Grant(g) => grant_stmt_sql(g),
        Statement::GrantProxy(g) => grant_proxy_stmt_sql(g),
        Statement::GrantRole(g) => grant_role_stmt_sql(g),
        Statement::TruncateTable(t) => format!("TRUNCATE TABLE {}", table_name_sql(&t.table)),
        Statement::CheckTable(c) => check_table_stmt_sql(c),
        Statement::LockTables(l) => lock_tables_stmt_sql(l),
        Statement::UnlockTables(_) => "UNLOCK TABLES".to_string(),
        Statement::Begin(b) => begin_stmt_sql(b),
        Statement::Commit(c) => commit_stmt_sql(c),
        Statement::Rollback(r) => rollback_stmt_sql(r),
        Statement::Savepoint(s) => format!("SAVEPOINT {}", ident(&s.name)),
        Statement::ReleaseSavepoint(s) => {
            format!("RELEASE SAVEPOINT {}", ident(&s.name))
        }
        Statement::CreateDatabase(d) => {
            let mut out = String::from("CREATE DATABASE ");
            if d.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&ident(&d.name));
            for opt in &d.options {
                out.push(' ');
                match opt.tp {
                    super::ast::DatabaseOptionType::Charset => {
                        out.push_str(&format!("DEFAULT CHARACTER SET = {}", opt.value));
                    }
                    super::ast::DatabaseOptionType::Collate => {
                        out.push_str(&format!("DEFAULT COLLATE = {}", opt.value));
                    }
                    super::ast::DatabaseOptionType::Encryption => {
                        out.push_str(&format!("ENCRYPTION = {}", quoted_string(&opt.value)));
                    }
                }
            }
            out
        }
        Statement::DropDatabase(d) => {
            let mut out = String::from("DROP DATABASE ");
            if d.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(&d.name));
            out
        }
        Statement::CreateUser(c) => {
            let mut out = String::from("CREATE USER ");
            if c.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            let users: Vec<String> = c.users.iter().map(user_spec_sql).collect();
            out.push_str(&users.join(", "));
            out
        }
        Statement::DropUser(d) => {
            let mut out = String::from("DROP USER ");
            if d.if_exists {
                out.push_str("IF EXISTS ");
            }
            let users: Vec<String> = d.users.iter().map(user_sql).collect();
            out.push_str(&users.join(", "));
            out
        }
        Statement::CreateProcedure(c) => {
            let mut out = String::from("CREATE PROCEDURE ");
            if c.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&table_name_sql(&c.name));
            out.push_str("() ");
            out.push_str(&stmt_sql(&c.body));
            out
        }
        Statement::DropProcedure(d) => {
            let mut out = String::from("DROP PROCEDURE ");
            if d.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&table_name_sql(&d.name));
            out
        }
        Statement::CreateFunction(c) => {
            let mut out = String::from("CREATE FUNCTION ");
            if c.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&table_name_sql(&c.name));
            out.push_str("() RETURNS ");
            out.push_str(&field_type_sql(&c.returns_type));
            out.push_str(" RETURN ");
            out.push_str(&expr_sql(&c.body));
            out
        }
        Statement::DropFunction(d) => {
            let mut out = String::from("DROP FUNCTION ");
            if d.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&table_name_sql(&d.name));
            out
        }
        Statement::CreateTrigger(t) => {
            format!(
                "CREATE TRIGGER {} {} {} ON {} FOR EACH ROW {}",
                table_name_sql(&t.name),
                t.time,
                t.event,
                table_name_sql(&t.table),
                stmt_sql(&t.body)
            )
        }
        Statement::Empty => String::new(),
        Statement::Unsupported => "/* unsupported: statement */".to_string(),
    }
}

/// 片 39：`EXPLAIN FORMAT=…` 值的 canonical 拼写。可安全裸写的标识符
/// （非本词法器关键字）直接输出，否则回退字符串字面量（`FORMAT='ROW'`）。
fn explain_format_sql(fmt: &str) -> String {
    let upper = fmt.to_ascii_uppercase();
    if is_simple_ident(fmt) && !KEYWORDS.contains(&upper.as_str()) {
        fmt.to_string()
    } else {
        quoted_string(fmt)
    }
}

/// 片 39：`ExplainStmt` → canonical SQL。
///
/// `DESCRIBE`/`DESC tbl [col]` 与 `EXPLAIN tbl [col]` 按上游动作包成
/// `ExplainStmt{Stmt: ShowStmt{ShowColumns}}`，canonical 输出 `EXPLAIN tbl
/// [col]`（符号统一为 EXPLAIN，AST 不记录原符号）。其余形态：
/// `EXPLAIN [ANALYZE] [FORMAT=<fmt>] <stmt>`（`FORMAT` 位于 `ANALYZE`
/// 之后，缺省 `"row"` 省略）。
fn explain_stmt_sql(e: &ExplainStmt) -> String {
    if let Statement::Show(s) = e.stmt.as_ref() {
        if s.tp == ShowStmtType::ShowColumns
            && s.db_name.is_empty()
            && !s.full
            && !s.extended
            && s.pattern.is_none()
            && s.where_clause.is_none()
            && s.table.is_some()
        {
            let mut out = String::from("EXPLAIN ");
            out.push_str(&table_name_sql(s.table.as_ref().unwrap()));
            if let Some(col) = &s.column {
                out.push(' ');
                out.push_str(&column_name_sql(col));
            }
            return out;
        }
    }
    let mut out = String::from("EXPLAIN ");
    if e.analyze {
        out.push_str("ANALYZE ");
    }
    if !e.format.is_empty() && e.format != "row" {
        out.push_str("FORMAT=");
        out.push_str(&explain_format_sql(&e.format));
        out.push(' ');
    }
    out.push_str(&stmt_sql(&e.stmt));
    out
}

/// 片 39：`ExplainForStmt` → `EXPLAIN [FORMAT=<fmt>] FOR CONNECTION id`。
fn explain_for_sql(e: &ExplainForStmt) -> String {
    let mut out = String::from("EXPLAIN ");
    if !e.format.is_empty() && e.format != "row" {
        out.push_str("FORMAT=");
        out.push_str(&explain_format_sql(&e.format));
        out.push(' ');
    }
    out.push_str("FOR CONNECTION ");
    out.push_str(&e.connection_id.to_string());
    out
}

/// 片 39：`UserIdentity` → `CURRENT_USER` / `user` / `'user'@'host'`。
fn user_sql(u: &UserIdentity) -> String {
    if u.current_user {
        return "CURRENT_USER".to_string();
    }
    let user = if is_simple_ident(&u.username)
        && !KEYWORDS.contains(&u.username.to_ascii_uppercase().as_str())
    {
        u.username.clone()
    } else {
        quoted_string(&u.username)
    };
    if u.hostname.is_empty() || u.hostname == "%" {
        user
    } else {
        format!("{}@{}", quoted_string(&u.username), quoted_string(&u.hostname))
    }
}

/// 片 39：`RoleIdentity` → `role` / `'role'@'host'`。
fn role_sql(r: &RoleIdentity) -> String {
    let role = if is_simple_ident(&r.username)
        && !KEYWORDS.contains(&r.username.to_ascii_uppercase().as_str())
    {
        r.username.clone()
    } else {
        quoted_string(&r.username)
    };
    if r.hostname.is_empty() || r.hostname == "%" {
        role
    } else {
        format!("{}@{}", quoted_string(&r.username), quoted_string(&r.hostname))
    }
}

/// 片 39：`ShowStmt` → canonical SQL（全部可达目标族 + `LIKE`/`WHERE`
/// 过滤、`FULL`/`EXTENDED`/`GLOBAL`/`IF NOT EXISTS` 等修饰）。
fn show_stmt_sql(s: &ShowStmt) -> String {
    let mut out = String::from("SHOW ");
    match s.tp {
        ShowStmtType::ShowEngines => out.push_str("ENGINES"),
        ShowStmtType::ShowDatabases => out.push_str("DATABASES"),
        ShowStmtType::ShowConfig => out.push_str("CONFIG"),
        ShowStmtType::ShowCharset => out.push_str("CHARSET"),
        ShowStmtType::ShowTables => {
            if s.full {
                out.push_str("FULL ");
            }
            out.push_str("TABLES");
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowOpenTables => {
            out.push_str("OPEN TABLES");
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowTableStatus => {
            out.push_str("TABLE STATUS");
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowIndex => {
            out.push_str("INDEX FROM ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW INDEX without table */"),
            }
        }
        ShowStmtType::ShowColumns => {
            if s.extended {
                out.push_str("EXTENDED ");
            }
            if s.full {
                out.push_str("FULL ");
            }
            out.push_str("COLUMNS FROM ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW COLUMNS without table */"),
            }
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowWarnings => {
            if s.count_warnings_or_errors {
                out.push_str("COUNT(*) ");
            }
            out.push_str("WARNINGS");
        }
        ShowStmtType::ShowErrors => {
            if s.count_warnings_or_errors {
                out.push_str("COUNT(*) ");
            }
            out.push_str("ERRORS");
        }
        ShowStmtType::ShowVariables => {
            if s.global_scope {
                out.push_str("GLOBAL ");
            }
            out.push_str("VARIABLES");
        }
        ShowStmtType::ShowStatus => {
            if s.global_scope {
                out.push_str("GLOBAL ");
            }
            out.push_str("STATUS");
        }
        ShowStmtType::ShowBindings => {
            if s.global_scope {
                out.push_str("GLOBAL ");
            }
            out.push_str("BINDINGS");
        }
        ShowStmtType::ShowCollation => out.push_str("COLLATION"),
        ShowStmtType::ShowTriggers => {
            out.push_str("TRIGGERS");
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowBindingCacheStatus => out.push_str("BINDING_CACHE STATUS"),
        ShowStmtType::ShowProcedureStatus => out.push_str("PROCEDURE STATUS"),
        ShowStmtType::ShowFunctionStatus => out.push_str("FUNCTION STATUS"),
        ShowStmtType::ShowEvents => {
            out.push_str("EVENTS");
            if !s.db_name.is_empty() {
                out.push_str(" FROM ");
                out.push_str(&ident(&s.db_name));
            }
        }
        ShowStmtType::ShowPlugins => out.push_str("PLUGINS"),
        ShowStmtType::ShowSessionStates => out.push_str("SESSION_STATES"),
        ShowStmtType::ShowStatsExtended => out.push_str("STATS_EXTENDED"),
        ShowStmtType::ShowStatsMeta => out.push_str("STATS_META"),
        ShowStmtType::ShowStatsHistograms => out.push_str("STATS_HISTOGRAMS"),
        ShowStmtType::ShowStatsTopN => out.push_str("STATS_TOPN"),
        ShowStmtType::ShowStatsBuckets => out.push_str("STATS_BUCKETS"),
        ShowStmtType::ShowStatsHealthy => out.push_str("STATS_HEALTHY"),
        ShowStmtType::ShowStatsLocked => out.push_str("STATS_LOCKED"),
        ShowStmtType::ShowHistogramsInFlight => out.push_str("HISTOGRAMS_IN_FLIGHT"),
        ShowStmtType::ShowColumnStatsUsage => out.push_str("COLUMN_STATS_USAGE"),
        ShowStmtType::ShowAnalyzeStatus => out.push_str("ANALYZE STATUS"),
        ShowStmtType::ShowBackups => out.push_str("BACKUPS"),
        ShowStmtType::ShowRestores => out.push_str("RESTORES"),
        ShowStmtType::ShowPlacement => out.push_str("PLACEMENT"),
        ShowStmtType::ShowPlacementLabels => out.push_str("PLACEMENT LABELS"),
        ShowStmtType::ShowPlacementForDatabase => {
            out.push_str("PLACEMENT FOR DATABASE ");
            out.push_str(&ident(&s.db_name));
        }
        ShowStmtType::ShowPlacementForTable => {
            out.push_str("PLACEMENT FOR TABLE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW PLACEMENT FOR TABLE */"),
            }
        }
        ShowStmtType::ShowPlacementForPartition => {
            out.push_str("PLACEMENT FOR TABLE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW PLACEMENT FOR PARTITION */"),
            }
            out.push_str(" PARTITION ");
            out.push_str(&ident(&s.partition));
        }
        ShowStmtType::ShowRegions => {
            out.push_str("TABLE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW TABLE REGIONS */"),
            }
            if !s.index_name.is_empty() {
                out.push_str(" INDEX ");
                out.push_str(&ident(&s.index_name));
            }
            out.push_str(" REGIONS");
        }
        ShowStmtType::ShowTableNextRowId => {
            out.push_str("TABLE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW TABLE NEXT_ROW_ID */"),
            }
            out.push_str(" NEXT_ROW_ID");
        }
        ShowStmtType::ShowImportJobs => {
            if let Some(id) = s.import_job_id {
                out.push_str(&format!("IMPORT JOB {id}"));
            } else {
                out.push_str("IMPORT JOBS");
            }
        }
        ShowStmtType::ShowCreateTable => {
            out.push_str("CREATE TABLE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW CREATE TABLE */"),
            }
        }
        ShowStmtType::ShowCreateView => {
            out.push_str("CREATE VIEW ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW CREATE VIEW */"),
            }
        }
        ShowStmtType::ShowCreateDatabase => {
            out.push_str("CREATE DATABASE ");
            if s.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&ident(&s.db_name));
        }
        ShowStmtType::ShowCreateSequence => {
            out.push_str("CREATE SEQUENCE ");
            match &s.table {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW CREATE SEQUENCE */"),
            }
        }
        ShowStmtType::ShowCreatePlacementPolicy => {
            out.push_str("CREATE PLACEMENT POLICY ");
            out.push_str(&ident(&s.db_name));
        }
        ShowStmtType::ShowCreateResourceGroup => {
            out.push_str("CREATE RESOURCE GROUP ");
            out.push_str(&ident(&s.resource_group_name));
        }
        ShowStmtType::ShowCreateUser => {
            out.push_str("CREATE USER ");
            match &s.user {
                Some(u) => out.push_str(&user_sql(u)),
                None => out.push_str("/* unsupported: SHOW CREATE USER */"),
            }
        }
        ShowStmtType::ShowCreateProcedure => {
            out.push_str("CREATE PROCEDURE ");
            match &s.procedure {
                Some(t) => out.push_str(&table_name_sql(t)),
                None => out.push_str("/* unsupported: SHOW CREATE PROCEDURE */"),
            }
        }
        ShowStmtType::ShowGrants => {
            out.push_str("GRANTS");
            if let Some(u) = &s.user {
                out.push_str(" FOR ");
                out.push_str(&user_sql(u));
                if !s.roles.is_empty() {
                    out.push_str(" USING ");
                    let roles: Vec<String> = s.roles.iter().map(role_sql).collect();
                    out.push_str(&roles.join(", "));
                }
            }
        }
        ShowStmtType::ShowMasterStatus => out.push_str("MASTER STATUS"),
        ShowStmtType::ShowBinlogStatus => out.push_str("BINARY LOG STATUS"),
        ShowStmtType::ShowReplicaStatus => out.push_str("REPLICA STATUS"),
        ShowStmtType::ShowProcessList => {
            if s.full {
                out.push_str("FULL ");
            }
            out.push_str("PROCESSLIST");
        }
        ShowStmtType::ShowProfiles => out.push_str("PROFILES"),
        ShowStmtType::ShowProfile => {
            out.push_str("PROFILE");
            if !s.show_profile_types.is_empty() {
                let types: Vec<&str> =
                    s.show_profile_types.iter().map(|t| t.sql()).collect();
                out.push(' ');
                out.push_str(&types.join(", "));
            }
            if let Some(arg) = s.show_profile_args {
                out.push_str(&format!(" FOR QUERY {arg}"));
            }
            if let Some(lim) = &s.show_profile_limit {
                out.push_str(" LIMIT ");
                out.push_str(&limit_sql(lim));
            }
        }
        ShowStmtType::ShowPrivileges => out.push_str("PRIVILEGES"),
        ShowStmtType::ShowBuiltins => out.push_str("BUILTINS"),
    }
    if let Some(pat) = &s.pattern {
        out.push_str(" LIKE ");
        out.push_str(&expr_sql(&pat.pattern));
        if pat.escape != b'\\' {
            out.push_str(" ESCAPE ");
            out.push_str(&quoted_string(&(pat.escape as char).to_string()));
        }
    } else if let Some(wh) = &s.where_clause {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(wh));
    }
    out
}

/// DDL 片：`CreateTableStmt` → `CREATE TABLE [IF NOT EXISTS] tbl (defs…)
/// [options…] [SELECT …]`。
///
/// 复刻上游 `CreateTableStmt.Restore` 的顺序：先列定义、再约束（TiDB AST
/// 把两者分开存储，交错输入会被规范化），随后表选项，最后 CTAS 查询
/// （与语法 `TableElementListOpt CreateTableOptionListOpt … CreateTableSelectOpt`
/// 的解析顺序一致，保证 canonical 可再解析）。
fn create_table_sql(c: &CreateTableStmt) -> String {
    let mut out = String::from("CREATE ");
    match c.temporary {
        super::ast::TemporaryKeyword::None => {}
        super::ast::TemporaryKeyword::Local => out.push_str("TEMPORARY "),
        super::ast::TemporaryKeyword::Global => out.push_str("GLOBAL TEMPORARY "),
    }
    out.push_str("TABLE ");
    if c.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&table_name_sql(&c.table));
    // DDL 剩余片：`CREATE TABLE … LIKE src`（`ReferTable` 镜像；括号形态
    // `LIKE (src)` 解析即归一为无括号，与上游同构）。与列定义/CTAS 互斥。
    if let Some(refer) = &c.refer_table {
        out.push_str(" LIKE ");
        out.push_str(&table_name_sql(refer));
        return out;
    }
    if !c.cols.is_empty() || !c.constraints.is_empty() {
        let mut defs: Vec<String> = Vec::new();
        for col in &c.cols {
            defs.push(column_def_sql(col));
        }
        for cst in &c.constraints {
            defs.push(index_def_sql(cst));
        }
        out.push_str(" (");
        out.push_str(&defs.join(", "));
        out.push(')');
    }
    for opt in &c.options {
        out.push(' ');
        out.push_str(&table_option_sql(opt));
    }
    // 第十九片：`PARTITION BY <method> [PARTITIONS n] [(defs…)]`（复刻上游
    // `PartitionOptions.Restore`：方法 → PARTITIONS n（仅当 n > 0 且无定义
    // 清单——与上游同条件）→ 定义清单）。
    if let Some(part) = &c.partition {
        out.push(' ');
        out.push_str(&partition_options_sql(part));
    }
    if let Some(sel) = &c.select {
        let needs_as = matches!(
            sel.as_ref(),
            ResultSetNode::SetOpr(set) if matches!(
                set.select_list.selects.first(),
                Some(SetOprItem::SelectList(_))
            )
        );
        if needs_as {
            out.push_str(" AS ");
        } else {
            out.push(' ');
        }
        out.push_str(&result_set_sql(sel));
    }
    out
}

/// 第十九片：`PartitionOptions` → `PARTITION BY …`（复刻上游
/// `PartitionOptions.Restore`：`PARTITIONS n` 仅在 `n > 0` 且无定义清单时
/// 输出——定义清单隐含分区数）。
fn partition_options_sql(p: &PartitionOptions) -> String {
    let mut out = String::from("PARTITION BY ");
    out.push_str(&partition_method_sql(&p.method));
    if p.method.num > 0 && p.definitions.is_empty() {
        out.push_str(&format!(" PARTITIONS {}", p.method.num));
    }
    if !p.definitions.is_empty() {
        out.push_str(" (");
        let defs: Vec<String> = p.definitions.iter().map(partition_definition_sql).collect();
        out.push_str(&defs.join(", "));
        out.push(')');
    }
    out
}

/// 第十九片：`PartitionMethod` → `HASH (expr)` / `KEY (cols)` /
/// `RANGE (expr)` / `RANGE COLUMNS (cols)` / `LIST …`（复刻上游
/// `PartitionMethod.Restore`：LINEAR 前缀、`ALGORITHM = n` 仅在 KEY 且
/// 显式写出时输出、列清单逗号无空格）。
fn partition_method_sql(m: &super::ast::PartitionMethod) -> String {
    let mut out = String::new();
    if m.linear {
        out.push_str("LINEAR ");
    }
    out.push_str(match m.tp {
        PartitionType::Hash => "HASH",
        PartitionType::Key => "KEY",
        PartitionType::Range => "RANGE",
        PartitionType::List => "LIST",
    });
    if let Some(ka) = m.key_algorithm {
        if m.tp == PartitionType::Key {
            out.push_str(&format!(" ALGORITHM = {ka}"));
        }
    }
    match (&m.expr, m.column_names.is_empty()) {
        (Some(e), _) => {
            out.push_str(" (");
            out.push_str(&expr_sql(e));
            out.push(')');
        }
        (None, false) => {
            if matches!(m.tp, PartitionType::Range | PartitionType::List) {
                out.push_str(" COLUMNS");
            }
            out.push_str(" (");
            let cols: Vec<String> = m.column_names.iter().map(column_name_sql).collect();
            out.push_str(&cols.join(","));
            out.push(')');
        }
        (None, true) => {
            out.push_str(" /* unsupported: partition method without argument */");
        }
    }
    out
}

/// `ast.ResultSetNode` → SQL（CTAS / CREATE VIEW 的查询载荷）。
fn result_set_sql(node: &ResultSetNode) -> String {
    match node {
        ResultSetNode::Select(s) => select_sql(s),
        ResultSetNode::SetOpr(s) => set_op_stmt_sql(s),
        _ => "/* unsupported: result set node */".to_string(),
    }
}

/// `ColumnDef` → `name TYPE [options…]`。
fn column_def_sql(c: &ColumnDef) -> String {
    let mut out = String::new();
    out.push_str(&column_name_sql(&c.name));
    out.push(' ');
    out.push_str(&field_type_sql(&c.tp));
    for opt in &c.options {
        out.push(' ');
        out.push_str(&column_option_sql(opt));
    }
    out
}

/// 整数显示宽度 `(n)`（`-1` = 未指定，省略）。
fn int_width_sql(t: &FieldType) -> String {
    if t.flen != -1 {
        format!("({})", t.flen)
    } else {
        String::new()
    }
}

/// 浮点精度 `(p[, s])`（`-1` = 未指定）。
fn float_opt_sql(t: &FieldType) -> String {
    if t.flen == -1 {
        return String::new();
    }
    if t.decimal != -1 {
        format!("({}, {})", t.flen, t.decimal)
    } else {
        format!("({})", t.flen)
    }
}

/// `types.FieldType` 子集 → canonical 类型拼写。
///
/// `-1` 表示 `types.UnspecifiedLength`。同一 `mysql.Type*` 的别名按 canonical
/// 归一：`INTEGER→INT`、`BOOLEAN→BOOL`、`NUMERIC/FIXED→DECIMAL`、
/// `REAL→DOUBLE`，`TINYINT(1)`（上游与 BOOL 同构，flen=1）→`BOOL`。
/// `mysql.BinaryFlag`（`FieldType.binary`）区分 `CHAR/BINARY`、`TEXT/BLOB`
/// 等共用类型码的族。
fn field_type_sql(t: &FieldType) -> String {
    let mut out = String::new();
    match t.tp {
        FieldTypeTp::Tiny => {
            if t.flen == 1 && t.decimal == -1 && !t.unsigned && !t.zerofill {
                out.push_str("BOOL");
            } else {
                out.push_str("TINYINT");
                out.push_str(&int_width_sql(t));
            }
        }
        FieldTypeTp::Short => {
            out.push_str("SMALLINT");
            out.push_str(&int_width_sql(t));
        }
        FieldTypeTp::Int24 => {
            out.push_str("MEDIUMINT");
            out.push_str(&int_width_sql(t));
        }
        FieldTypeTp::Long => {
            out.push_str("INT");
            out.push_str(&int_width_sql(t));
        }
        FieldTypeTp::Longlong => {
            out.push_str("BIGINT");
            out.push_str(&int_width_sql(t));
        }
        FieldTypeTp::Float => {
            out.push_str("FLOAT");
            out.push_str(&float_opt_sql(t));
        }
        FieldTypeTp::Double => {
            out.push_str("DOUBLE");
            out.push_str(&float_opt_sql(t));
        }
        FieldTypeTp::NewDecimal => {
            out.push_str("DECIMAL");
            if t.flen != -1 {
                if t.decimal != -1 {
                    out.push_str(&format!("({}, {})", t.flen, t.decimal));
                } else {
                    out.push_str(&format!("({})", t.flen));
                }
            }
        }
        FieldTypeTp::String => {
            out.push_str(if t.binary && t.charset.is_empty() { "BINARY" } else { "CHAR" });
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::VarString => {
            // DDL 不产生 VarString；CAST 由 `cast_type_sql` 渲染。
            out.push_str(if t.binary && t.charset.is_empty() { "BINARY" } else { "VARCHAR" });
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::Varchar => {
            out.push_str(if t.binary && t.charset.is_empty() { "VARBINARY" } else { "VARCHAR" });
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::Blob => {
            out.push_str(if t.binary && t.charset.is_empty() { "BLOB" } else { "TEXT" });
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::TinyBlob => out.push_str(if t.binary { "TINYBLOB" } else { "TINYTEXT" }),
        FieldTypeTp::MediumBlob => {
            if t.long_varchar && !t.binary {
                out.push_str("LONG VARCHAR");
            } else {
                out.push_str(if t.binary { "MEDIUMBLOB" } else { "MEDIUMTEXT" });
            }
        }
        FieldTypeTp::LongBlob => out.push_str(if t.binary { "LONGBLOB" } else { "LONGTEXT" }),
        FieldTypeTp::Date => out.push_str("DATE"),
        FieldTypeTp::Duration => {
            out.push_str("TIME");
            if t.decimal > 0 {
                out.push_str(&format!("({})", t.decimal));
            }
        }
        FieldTypeTp::Datetime => {
            out.push_str("DATETIME");
            if t.decimal > 0 {
                out.push_str(&format!("({})", t.decimal));
            }
        }
        FieldTypeTp::Timestamp => {
            out.push_str("TIMESTAMP");
            if t.decimal > 0 {
                out.push_str(&format!("({})", t.decimal));
            }
        }
        FieldTypeTp::Year => {
            out.push_str("YEAR");
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::Json => out.push_str("JSON"),
        FieldTypeTp::Enum | FieldTypeTp::Set => {
            out.push_str(if t.tp == FieldTypeTp::Enum { "ENUM" } else { "SET" });
            out.push('(');
            let elems: Vec<String> = t.elems.iter().map(|e| quoted_string(e)).collect();
            out.push_str(&elems.join(", "));
            out.push(')');
            if !t.charset.is_empty() {
                out.push_str(" CHARACTER SET ");
                out.push_str(&t.charset);
            }
            if t.binary {
                out.push_str(" BINARY");
            }
        }
        FieldTypeTp::Bit => {
            out.push_str("BIT");
            if t.flen != -1 && t.flen != 1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::Vector => {
            out.push_str("VECTOR");
            if t.flen != -1 {
                out.push_str(&format!("({})", t.flen));
            }
        }
        FieldTypeTp::Geometry => out.push_str("GEOMETRY"),
        FieldTypeTp::Point => out.push_str("POINT"),
        FieldTypeTp::LineString => out.push_str("LINESTRING"),
        FieldTypeTp::Polygon => out.push_str("POLYGON"),
        FieldTypeTp::MultiPoint => out.push_str("MULTIPOINT"),
        FieldTypeTp::MultiLineString => out.push_str("MULTILINESTRING"),
        FieldTypeTp::MultiPolygon => out.push_str("MULTIPOLYGON"),
        FieldTypeTp::GeometryCollection => out.push_str("GEOMETRYCOLLECTION"),
    }
    if !t.charset.is_empty() && !matches!(t.tp, FieldTypeTp::Enum | FieldTypeTp::Set) {
        out.push_str(" CHARACTER SET ");
        out.push_str(&t.charset);
    }
    if !t.collate.is_empty() {
        out.push_str(" COLLATE ");
        out.push_str(&t.collate);
    }
    if t.unsigned {
        out.push_str(" UNSIGNED");
    }
    if t.zerofill {
        out.push_str(" ZEROFILL");
    }
    out
}

/// `ColumnOption` → `NOT NULL` / `NULL` / `DEFAULT expr` / `PRIMARY KEY` /
/// `UNIQUE` / `AUTO_INCREMENT` / `[CONSTRAINT name] CHECK (expr) [NOT ENFORCED]`。
fn column_option_sql(o: &ColumnOption) -> String {
    match o.tp {
        ColumnOptionType::NotNull => "NOT NULL".to_string(),
        ColumnOptionType::Null => "NULL".to_string(),
        ColumnOptionType::DefaultValue => match &o.expr {
            Some(e) => format!("DEFAULT {}", expr_sql(e)),
            None => "/* unsupported: DEFAULT without expression */".to_string(),
        },
        ColumnOptionType::PrimaryKey => "PRIMARY KEY".to_string(),
        ColumnOptionType::UniqKey => "UNIQUE".to_string(),
        ColumnOptionType::AutoIncrement => "AUTO_INCREMENT".to_string(),
        ColumnOptionType::Check => {
            let mut out = String::new();
            if !o.constraint_name.is_empty() {
                out.push_str("CONSTRAINT ");
                out.push_str(&ident(&o.constraint_name));
                out.push(' ');
            }
            out.push_str("CHECK (");
            match &o.expr {
                Some(e) => out.push_str(&expr_sql(e)),
                None => out.push_str("/* unsupported: CHECK without expression */"),
            }
            out.push(')');
            if !o.enforced {
                out.push_str(" NOT ENFORCED");
            }
            out
        }
        // 第十九片：生成列 `GENERATED ALWAYS AS (expr) [STORED|VIRTUAL]`
        //（上游 Restore 恒写 GENERATED ALWAYS 前缀与 VIRTUAL/STORED 之一；
        // AST 无“未指定”态）。
        ColumnOptionType::Generated => {
            let mut out = String::from("GENERATED ALWAYS AS (");
            match &o.expr {
                Some(e) => out.push_str(&expr_sql(e)),
                None => out.push_str("/* unsupported: generated column without expression */"),
            }
            out.push(')');
            out.push_str(if o.stored { " STORED" } else { " VIRTUAL" });
            out
        }
        // 第十九片：列注释（上游 Restore 写 `COMMENT ` + 字符串字面量，无 `=`）。
        ColumnOptionType::Comment => match &o.expr {
            Some(e) => format!("COMMENT {}", expr_sql(e)),
            None => "/* unsupported: COMMENT without value */".to_string(),
        },
        // 第十九片：列级外键（`ColumnOption.Restore` 委托 `ReferenceDef`）。
        ColumnOptionType::Reference => match &o.refer {
            Some(r) => reference_def_sql(r),
            None => "/* unsupported: REFERENCES without definition */".to_string(),
        },
        ColumnOptionType::Collate => format!("COLLATE {}", o.str_value),
        ColumnOptionType::OnUpdate => match &o.expr {
            Some(e) => format!("ON UPDATE {}", expr_sql(e)),
            None => "/* unsupported: ON UPDATE without expression */".to_string(),
        },
        ColumnOptionType::Visible => "VISIBLE".to_string(),
        ColumnOptionType::Invisible => "INVISIBLE".to_string(),
    }
}

/// `IndexDef`（TiDB `ast.Constraint` 子集）→ 约束/索引定义。
///
/// canonical 把命名索引约束写成索引名形式（`PRIMARY KEY pk (…)` /
/// `UNIQUE KEY uk (…)` / `KEY name (…)`）；`CONSTRAINT name …` 输入在
/// 再解析后得到同一 `IndexDef`（`name` 相同），故 canonical 输出稳定。
/// `CHECK` 约束没有索引名形态，统一写成 `CONSTRAINT name CHECK (…)` /
/// `CHECK (…)`，与列级 CHECK 的拼写一致。
fn index_def_sql(c: &IndexDef) -> String {
    if c.tp == IndexDefType::Check {
        let mut out = String::new();
        if !c.name.is_empty() {
            out.push_str("CONSTRAINT ");
            out.push_str(&ident(&c.name));
            out.push(' ');
        }
        out.push_str("CHECK (");
        match &c.expr {
            Some(e) => out.push_str(&expr_sql(e)),
            None => out.push_str("/* unsupported: CHECK without expression */"),
        }
        out.push(')');
        if !c.enforced {
            out.push_str(" NOT ENFORCED");
        }
        return out;
    }
    let mut out = String::new();
    match c.tp {
        IndexDefType::PrimaryKey => out.push_str("PRIMARY KEY"),
        IndexDefType::Uniq => out.push_str("UNIQUE KEY"),
        IndexDefType::Index => {
            out.push_str("KEY");
            if c.if_not_exists {
                out.push_str(" IF NOT EXISTS");
            }
        }
        IndexDefType::Fulltext => {
            out.push_str("FULLTEXT");
            if !c.name.is_empty() {
                out.push_str(" KEY ");
                out.push_str(&ident(&c.name));
            }
        }
        // 第十九片：表级外键。canonical 取语法可再解析形态
        // `FOREIGN KEY [IF NOT EXISTS] [name] (keys) <refer>`（上游 Restore
        // 的 `CONSTRAINT name FOREIGN KEY` 拼写在语法上不可再解析——
        // 上游自身语法要求 IfNotExists 紧跟 FOREIGN KEY，见 docs）。
        IndexDefType::ForeignKey => {
            out.push_str("FOREIGN KEY");
            if c.if_not_exists {
                out.push_str(" IF NOT EXISTS");
            }
            if !c.name.is_empty() {
                out.push(' ');
                out.push_str(&ident(&c.name));
            }
            out.push_str(" (");
            let keys: Vec<String> = c.keys.iter().map(index_part_sql).collect();
            out.push_str(&keys.join(", "));
            out.push(')');
            match &c.refer {
                Some(r) => out.push_str(&format!(" {}", reference_def_sql(r))),
                None => out.push_str(" /* unsupported: FOREIGN KEY without REFERENCES */"),
            }
            return out;
        }
        // 上面已提前返回。
        IndexDefType::Check => {}
    }
    if !c.name.is_empty() && c.tp != IndexDefType::Fulltext {
        out.push(' ');
        out.push_str(&ident(&c.name));
    }
    out.push_str(" (");
    let keys: Vec<String> = c.keys.iter().map(index_part_sql).collect();
    out.push_str(&keys.join(", "));
    out.push(')');
    out
}

/// 第十九片：`ReferenceDef` → `REFERENCES tbl (cols) [MATCH …]
/// [ON DELETE <opt>] [ON UPDATE <opt>]`（复刻上游 `ReferenceDef.Restore`：
/// MATCH 子句在 `match_type != None` 时原样重建；ON DELETE/UPDATE 仅在
/// `refer_opt != NoOption` 时输出——显式 `RESTRICT`/`NO ACTION` 不归一省略）。
fn reference_def_sql(r: &ReferenceDef) -> String {
    let mut out = String::from("REFERENCES ");
    out.push_str(&table_name_sql(&r.table));
    if !r.index_part_specifications.is_empty() {
        out.push_str(" (");
        let parts: Vec<String> = r.index_part_specifications.iter().map(index_part_sql).collect();
        out.push_str(&parts.join(", "));
        out.push(')');
    }
    match r.match_type {
        MatchType::None => {}
        MatchType::Full => out.push_str(" MATCH FULL"),
        MatchType::Partial => out.push_str(" MATCH PARTIAL"),
        MatchType::Simple => out.push_str(" MATCH SIMPLE"),
    }
    if r.on_delete.refer_opt != ReferOption::NoOption {
        out.push_str(" ON DELETE ");
        out.push_str(refer_option_sql(r.on_delete.refer_opt));
    }
    if r.on_update.refer_opt != ReferOption::NoOption {
        out.push_str(" ON UPDATE ");
        out.push_str(refer_option_sql(r.on_update.refer_opt));
    }
    out
}

/// `model.ReferOptionType` → 关键字拼写（上游 `ReferOptionType.String()`）。
fn refer_option_sql(r: ReferOption) -> &'static str {
    match r {
        ReferOption::Restrict => "RESTRICT",
        ReferOption::Cascade => "CASCADE",
        ReferOption::SetNull => "SET NULL",
        ReferOption::NoAction => "NO ACTION",
        ReferOption::SetDefault => "SET DEFAULT",
        ReferOption::NoOption => "",
    }
}

/// `IndexPartSpecification` → `col[(len)] [DESC]` / `((expr)) [DESC]`
/// （第十九片：函数索引表达式键——`Expr != nil` 时输出括号表达式，
/// 与上游 `IndexPartSpecification.Restore` 同构；升序省略 `ASC`）。
fn index_part_sql(p: &IndexPartSpecification) -> String {
    let mut out = match &p.expr {
        Some(e) => format!("({})", expr_sql(e)),
        None => column_name_sql(&p.column),
    };
    if p.expr.is_none() && p.length != -1 {
        out.push_str(&format!("({})", p.length));
    }
    if p.desc {
        out.push_str(" DESC");
    }
    out
}

/// `CreateIndexStmt` → `CREATE [UNIQUE] INDEX [IF NOT EXISTS] name
/// [USING BTREE|HASH] ON tbl (parts…)`。
///
/// DDL 剩余片：`IndexOption.Tp`（`USING BTREE|HASH`）canonical 恒输出在
/// `ON` 之前的 `IndexTypeOpt` 位置（`IndexOption: IndexType` 的 parts 后
/// 形态解析即归一）；`USING RTREE`/`HYPO` 不可由解析产生（防御输出）。
fn create_index_sql(c: &CreateIndexStmt) -> String {
    let mut out = String::from("CREATE ");
    if c.key_type == IndexKeyType::Unique {
        out.push_str("UNIQUE ");
    }
    out.push_str("INDEX ");
    if c.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    out.push_str(&ident(&c.index_name));
    match c.index_type {
        IndexType::Invalid => {}
        IndexType::Btree => out.push_str(" USING BTREE"),
        IndexType::Hash => out.push_str(" USING HASH"),
    }
    out.push_str(" ON ");
    out.push_str(&table_name_sql(&c.table));
    out.push_str(" (");
    let parts: Vec<String> = c.index_part_specifications.iter().map(index_part_sql).collect();
    out.push_str(&parts.join(", "));
    out.push(')');
    out
}

/// `DropIndexStmt` → `DROP INDEX [IF EXISTS] name ON tbl`（DDL 剩余片）。
fn drop_index_sql(d: &DropIndexStmt) -> String {
    let mut out = String::from("DROP INDEX ");
    if d.if_exists {
        out.push_str("IF EXISTS ");
    }
    out.push_str(&ident(&d.index_name));
    out.push_str(" ON ");
    out.push_str(&table_name_sql(&d.table));
    out
}

/// `SetStmt` → `SET a = v, …`（DDL 剩余片；`VariableAssignmentList` 子集）。
///
/// canonical 拼写（与上游 `VariableAssignment` 节点同构再解析）：
/// - 用户变量：`@name = value`；
/// - 系统变量带 GLOBAL：`GLOBAL name = value`；
/// - 系统变量其余（SESSION/LOCAL/`@@`/裸名解析后同一节点）：`name = value`。
fn set_stmt_sql(s: &SetStmt) -> String {
    if s.variables.is_empty() {
        return "/* unsupported: empty SET */".to_string();
    }
    let mut out = String::from("SET ");
    let items: Vec<String> = s
        .variables
        .iter()
        .map(|v: &VariableAssignment| {
            // 第十九片：`SET NAMES …` / `SET CHARACTER SET …` 的特殊名分支
            // （上游 `VariableAssignment.Restore`：`ast.SetNames`/`ast.SetCharset`
            // 不走 `@`/系统变量拼写；NAMES 可带 ` COLLATE <extend_value>`，
            // charset 无 COLLATE 载荷）。canonical 用上游 `CHARSET` 短拼写。
            if v.name == "SetNAMES" {
                let mut piece = format!("NAMES {}", expr_sql(&v.value));
                if let Some(ext) = &v.extend_value {
                    piece.push_str(" COLLATE ");
                    piece.push_str(&expr_sql(ext));
                }
                return piece;
            }
            if v.name == "SetCharset" {
                return format!("CHARSET {}", expr_sql(&v.value));
            }
            let raw_name = if is_simple_ident(&v.name) {
                v.name.clone()
            } else {
                ident(&v.name)
            };
            let lhs = if v.is_system {
                if v.is_global {
                    format!("GLOBAL {raw_name}")
                } else {
                    raw_name
                }
            } else {
                format!("@{raw_name}")
            };
            format!("{lhs} = {}", expr_sql(&v.value))
        })
        .collect();
    out.push_str(&items.join(", "));
    out
}

/// `DropTableStmt` → `DROP [TABLE|VIEW] [IF EXISTS] t1, t2`.
fn drop_table_sql(d: &DropTableStmt) -> String {
    let mut out = String::from("DROP ");
    match d.temporary {
        super::ast::TemporaryKeyword::None => {}
        super::ast::TemporaryKeyword::Local => out.push_str("TEMPORARY "),
        super::ast::TemporaryKeyword::Global => out.push_str("GLOBAL TEMPORARY "),
    }
    out.push_str(if d.is_view { "VIEW " } else { "TABLE " });
    if d.if_exists {
        out.push_str("IF EXISTS ");
    }
    let tables: Vec<String> = d.tables.iter().map(table_name_sql).collect();
    out.push_str(&tables.join(", "));
    out
}

/// `AlterTableStmt` → `ALTER TABLE tbl spec[, spec…]`.
fn alter_table_sql(a: &AlterTableStmt) -> String {
    let mut out = String::from("ALTER TABLE ");
    out.push_str(&table_name_sql(&a.table));
    if a.specs.is_empty() {
        out.push_str(" /* unsupported: empty ALTER TABLE */");
        return out;
    }
    out.push(' ');
    let specs: Vec<String> = a.specs.iter().map(alter_table_spec_sql).collect();
    out.push_str(&specs.join(", "));
    out
}

/// `ColumnPosition` → ` FIRST` / ` AFTER col`（DDL 剩余片）。
fn column_position_sql(p: &super::ast::ColumnPosition) -> String {
    match p.tp {
        super::ast::ColumnPositionType::First => " FIRST".to_string(),
        super::ast::ColumnPositionType::After => {
            format!(" AFTER {}", ident(&p.relative_column))
        }
        super::ast::ColumnPositionType::None => String::new(),
    }
}

/// `AlterTableSpec` → DDL 片 + DDL 剩余片的直译子集
/// （`ADD|MODIFY|CHANGE|DROP|RENAME|ALTER COLUMN`）。
fn alter_table_spec_sql(s: &AlterTableSpec) -> String {
    match s.tp {
        AlterTableType::AddColumns => {
            if s.new_columns.len() != 1 {
                return "/* unsupported: ALTER TABLE ADD multiple columns */".to_string();
            }
            let mut out = String::from("ADD COLUMN ");
            if s.if_not_exists {
                out.push_str("IF NOT EXISTS ");
            }
            out.push_str(&column_def_sql(&s.new_columns[0]));
            if let Some(p) = &s.position {
                out.push_str(&column_position_sql(p));
            }
            out
        }
        AlterTableType::DropColumn => match &s.old_column_name {
            Some(name) => {
                let mut out = String::from("DROP COLUMN ");
                if s.if_exists {
                    out.push_str("IF EXISTS ");
                }
                out.push_str(&column_name_sql(name));
                out
            }
            None => "/* unsupported: ALTER TABLE DROP COLUMN without name */".to_string(),
        },
        AlterTableType::AddConstraint => match &s.constraint {
            Some(c) => format!("ADD {}", index_def_sql(c)),
            None => "/* unsupported: ALTER TABLE ADD constraint without definition */".to_string(),
        },
        // —— DDL 剩余片 ——
        AlterTableType::ModifyColumn => {
            if s.new_columns.len() != 1 {
                return "/* unsupported: ALTER TABLE MODIFY without column */".to_string();
            }
            let mut out = String::from("MODIFY COLUMN ");
            if s.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&column_def_sql(&s.new_columns[0]));
            if let Some(p) = &s.position {
                out.push_str(&column_position_sql(p));
            }
            out
        }
        AlterTableType::ChangeColumn => {
            if s.new_columns.len() != 1 || s.old_column_name.is_none() {
                return "/* unsupported: ALTER TABLE CHANGE without columns */".to_string();
            }
            let mut out = String::from("CHANGE COLUMN ");
            if s.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&column_name_sql(s.old_column_name.as_ref().unwrap()));
            out.push(' ');
            out.push_str(&column_def_sql(&s.new_columns[0]));
            if let Some(p) = &s.position {
                out.push_str(&column_position_sql(p));
            }
            out
        }
        AlterTableType::AlterColumn => {
            if s.new_columns.len() != 1 {
                return "/* unsupported: ALTER TABLE ALTER COLUMN without column */".to_string();
            }
            let col = &s.new_columns[0];
            let mut out = String::from("ALTER COLUMN ");
            out.push_str(&column_name_sql(&col.name));
            match col.options.first() {
                Some(o) if o.tp == ColumnOptionType::DefaultValue => match &o.expr {
                    Some(e) => {
                        out.push_str(" SET DEFAULT ");
                        out.push_str(&expr_sql(e));
                    }
                    None => return "/* unsupported: ALTER COLUMN DEFAULT without value */".to_string(),
                },
                // 空选项清单 = `DROP DEFAULT`（解析产生的唯一无值形态）。
                None => out.push_str(" DROP DEFAULT"),
                _ => return "/* unsupported: ALTER COLUMN option */".to_string(),
            }
            out
        }
        AlterTableType::RenameColumn => match (&s.old_column_name, &s.new_column_name) {
            (Some(old), Some(new)) => format!(
                "RENAME COLUMN {} TO {}",
                column_name_sql(old),
                column_name_sql(new)
            ),
            _ => "/* unsupported: ALTER TABLE RENAME COLUMN without names */".to_string(),
        },
        AlterTableType::RenameTable => match &s.new_table {
            Some(t) => format!("RENAME TO {}", table_name_sql(t)),
            None => "/* unsupported: ALTER TABLE RENAME without table */".to_string(),
        },
        AlterTableType::RenameIndex => match &s.new_column_name {
            Some(to) => format!(
                "RENAME INDEX {} TO {}",
                ident(&s.name),
                ident(&to.name)
            ),
            None => "/* unsupported: ALTER TABLE RENAME INDEX without target */".to_string(),
        },
        AlterTableType::DropIndex => {
            let mut out = String::from("DROP INDEX ");
            if s.if_exists {
                out.push_str("IF EXISTS ");
            }
            out.push_str(&ident(&s.name));
            out
        }
        AlterTableType::DropPrimaryKey => "DROP PRIMARY KEY".to_string(),
        AlterTableType::DropForeignKey => format!("DROP FOREIGN KEY {}", ident(&s.name)),
        AlterTableType::DropCheck => format!("DROP CHECK {}", ident(&s.name)),
        // —— 第十九片（分区管理族，canonical 复刻上游 `AlterTableSpec.Restore`）——
        AlterTableType::AddPartitions => {
            let mut out = String::from("ADD PARTITION");
            if s.if_not_exists {
                out.push_str(" IF NOT EXISTS");
            }
            if s.no_write_to_binlog {
                out.push_str(" NO_WRITE_TO_BINLOG");
            }
            if !s.part_definitions.is_empty() {
                out.push_str(" (");
                let defs: Vec<String> = s.part_definitions.iter().map(partition_definition_sql).collect();
                out.push_str(&defs.join(", "));
                out.push(')');
            } else if s.num != 0 {
                out.push_str(&format!(" PARTITIONS {}", s.num));
            }
            out
        }
        AlterTableType::CoalescePartitions => {
            let mut out = String::from("COALESCE PARTITION");
            if s.no_write_to_binlog {
                out.push_str(" NO_WRITE_TO_BINLOG");
            }
            out.push_str(&format!(" {}", s.num));
            out
        }
        AlterTableType::DropPartitions => {
            let mut out = String::from("DROP PARTITION ");
            if s.if_exists {
                out.push_str("IF EXISTS ");
            }
            let names: Vec<String> = s.partition_names.iter().map(|p| ident(p)).collect();
            out.push_str(&names.join(", "));
            out
        }
        AlterTableType::TruncatePartitions => {
            let mut out = String::from("TRUNCATE PARTITION ");
            if s.on_all_partitions {
                out.push_str("ALL");
                return out;
            }
            let names: Vec<String> = s.partition_names.iter().map(|p| ident(p)).collect();
            out.push_str(&names.join(", "));
            out
        }
        AlterTableType::RebuildPartitions => partition_maintenance_sql(s, "REBUILD"),
        AlterTableType::OptimizePartitions => partition_maintenance_sql(s, "OPTIMIZE"),
        AlterTableType::RepairPartitions => partition_maintenance_sql(s, "REPAIR"),
        AlterTableType::ExchangePartition => {
            let mut out = String::from("EXCHANGE PARTITION ");
            match (s.partition_names.first(), &s.new_table) {
                (Some(p), Some(t)) => {
                    out.push_str(&ident(p));
                    out.push_str(" WITH TABLE ");
                    out.push_str(&table_name_sql(t));
                    // 上游 Restore 仅在 !WithValidation 时输出 WITHOUT
                    // VALIDATION（缺省 true 不输出，与解析缺省臂同构）。
                    if !s.with_validation {
                        out.push_str(" WITHOUT VALIDATION");
                    }
                }
                _ => out.push_str("/* unsupported: EXCHANGE PARTITION without table */"),
            }
            out
        }
        AlterTableType::DisableKeys => "DISABLE KEYS".to_string(),
        AlterTableType::EnableKeys => "ENABLE KEYS".to_string(),
        // `ALTER TABLE tbl <表选项族>`（第十九片；CONVERT TO 形态按上游
        // `AlterTableSpec.Restore` 重建）。
        AlterTableType::Option => {
            let charset_convert = s.options.len() == 2
                && s.options[0].tp == TableOptionType::Charset
                && s.options[0].uint_value == 1;
            let charset_only = s.options.len() == 1 && s.options[0].tp == TableOptionType::Charset;
            if charset_convert {
                let name = if s.options[0].default {
                    "DEFAULT".to_string()
                } else {
                    s.options[0].str_value.clone()
                };
                let mut out = format!("CONVERT TO CHARACTER SET {name}");
                if s.options.len() == 2 {
                    out.push_str(&format!(" COLLATE {}", s.options[1].str_value));
                }
                out
            } else if charset_only && s.options[0].default {
                // 上游：`CHARACTER SET DEFAULT`（CONVERT TO 前缀已分支处理）。
                if s.options[0].uint_value == 1 {
                    "CONVERT TO CHARACTER SET DEFAULT".to_string()
                } else {
                    "CHARACTER SET DEFAULT".to_string()
                }
            } else {
                let opts: Vec<String> = s.options.iter().map(table_option_sql).collect();
                opts.join(" ")
            }
        }
    }
}

/// 第十九片：`REBUILD|OPTIMIZE|REPAIR PARTITION [NO_WRITE_TO_BINLOG]
/// [ALL|p0, …]`（三家同形，上游 Restore 仅关键字不同）。
fn partition_maintenance_sql(s: &AlterTableSpec, kw: &str) -> String {
    let mut out = format!("{kw} PARTITION ");
    if s.no_write_to_binlog {
        out.push_str("NO_WRITE_TO_BINLOG ");
    }
    if s.on_all_partitions {
        out.push_str("ALL");
        return out;
    }
    let names: Vec<String> = s.partition_names.iter().map(|p| ident(p)).collect();
    out.push_str(&names.join(", "));
    out
}

/// 第十九片：`PartitionDefinition` → `PARTITION name [VALUES …] [options…]`
/// （复刻上游 `PartitionDefinition.Restore`：LessThan 恒带括号、In 的单值
/// 元素裸写/多值元组加括号、选项逐个空格分隔）。
fn partition_definition_sql(d: &PartitionDefinition) -> String {
    let mut out = format!("PARTITION {}", ident(&d.name));
    match &d.clause {
        PartitionDefinitionClause::None => {}
        PartitionDefinitionClause::LessThan { exprs } => {
            out.push_str(" VALUES LESS THAN (");
            let vs: Vec<String> = exprs.iter().map(expr_sql).collect();
            out.push_str(&vs.join(", "));
            out.push(')');
        }
        PartitionDefinitionClause::In { values } => {
            if values.is_empty() {
                out.push_str(" DEFAULT");
                return out;
            }
            if values.len() == 1 && values[0].len() == 1
                && matches!(values[0][0], Expr::DefaultExpr(_))
            {
                out.push_str(" DEFAULT");
                return out;
            }
            out.push_str(" VALUES IN (");
            for (i, vs) in values.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if vs.len() == 1 {
                    out.push_str(&expr_sql(&vs[0]));
                } else {
                    out.push('(');
                    let items: Vec<String> = vs.iter().map(expr_sql).collect();
                    out.push_str(&items.join(", "));
                    out.push(')');
                }
            }
            out.push(')');
        }
    }
    for opt in &d.options {
        out.push(' ');
        out.push_str(&table_option_sql(opt));
    }
    out
}

/// `CreateViewStmt` → `CREATE [OR REPLACE] [ALGORITHM = <alg>]
/// [SQL SECURITY <DEFINER|INVOKER>] VIEW name [(cols)] AS <select>
/// [WITH CASCADED|LOCAL CHECK OPTION]`。
///
/// DDL 剩余片起 `ALGORITHM`/`SQL SECURITY` 可由解析产生，canonical 按语法
/// 顺序输出（缺省值不输出，再解析同构）；`DEFINER`（`auth.UserIdentity`）
/// 仍不可由解析产生——若手工构造输出显式 unsupported 标记。
fn create_view_sql(v: &CreateViewStmt) -> String {
    if v.definer.is_some() {
        return "/* unsupported: CREATE VIEW with DEFINER */".to_string();
    }
    let mut out = String::from("CREATE ");
    if v.or_replace {
        out.push_str("OR REPLACE ");
    }
    match v.algorithm {
        super::ast::ViewAlgorithm::Undefined => {}
        super::ast::ViewAlgorithm::Merge => out.push_str("ALGORITHM = MERGE "),
        super::ast::ViewAlgorithm::Temptable => out.push_str("ALGORITHM = TEMPTABLE "),
    }
    match v.security {
        super::ast::ViewSecurity::Definer => {}
        super::ast::ViewSecurity::Invoker => out.push_str("SQL SECURITY INVOKER "),
    }
    out.push_str("VIEW ");
    out.push_str(&table_name_sql(&v.view_name));
    if !v.cols.is_empty() {
        out.push_str(" (");
        let cols: Vec<String> = v.cols.iter().map(|c| ident(c)).collect();
        out.push_str(&cols.join(", "));
        out.push(')');
    }
    out.push_str(" AS ");
    out.push_str(&result_set_sql(&v.select));
    match v.check_option {
        Some(ViewCheckOption::Cascaded) => out.push_str(" WITH CASCADED CHECK OPTION"),
        Some(ViewCheckOption::Local) => out.push_str(" WITH LOCAL CHECK OPTION"),
        None => {}
    }
    out
}

/// `TableOption` → 表选项族（第十九片起 `ENGINE`/`AUTO_INCREMENT`/`COMMENT`/
/// `[DEFAULT] CHARACTER SET`/`[DEFAULT] COLLATE`/uint 族/`ROW_FORMAT`）。
///
/// 拼写复刻上游 `TableOption.Restore`：`ENGINE = x`、`AUTO_INCREMENT = n`、
/// `COMMENT = '…'`、`DEFAULT CHARACTER SET = x`（CONVERT TO 形态输出
/// `CONVERT TO CHARACTER SET x`）、`DEFAULT COLLATE = x`、
/// `MAX_ROWS = n` 等、`ROW_FORMAT = <fmt>`（uint 常量镜像）。
/// `BoolValue`（FORCE）不可由解析产生——手工构造输出 unsupported 标记。
fn table_option_sql(o: &TableOption) -> String {
    let uint_kw = |kw: &str| format!("{} = {}", kw, o.uint_value);
    match o.tp {
        TableOptionType::Engine => {
            let value = if is_simple_ident(&o.str_value)
                && !KEYWORDS.contains(&o.str_value.to_ascii_uppercase().as_str())
            {
                o.str_value.clone()
            } else {
                quoted_string(&o.str_value)
            };
            format!("ENGINE = {value}")
        }
        TableOptionType::AutoIncrement => {
            if o.bool_value {
                "/* unsupported: FORCE AUTO_INCREMENT */".to_string()
            } else {
                format!("AUTO_INCREMENT = {}", o.uint_value)
            }
        }
        TableOptionType::Comment => format!("COMMENT = {}", quoted_string(&o.str_value)),
        // `CONVERT TO` 形态（`UintValue: WithConvertTo(1)`）仅由
        // `ALTER TABLE … CONVERT TO CHARACTER SET` 产生，在 alter spec 层
        // 重建（见 `alter_table_spec_sql`）；此处兜底防御。
        TableOptionType::Charset => {
            let name = if o.default {
                "DEFAULT".to_string()
            } else {
                o.str_value.clone()
            };
            if o.uint_value == 1 {
                format!("CONVERT TO CHARACTER SET {name}")
            } else {
                format!("DEFAULT CHARACTER SET = {name}")
            }
        }
        TableOptionType::Collate => format!("DEFAULT COLLATE = {}", o.str_value),
        TableOptionType::MaxRows => uint_kw("MAX_ROWS"),
        TableOptionType::MinRows => uint_kw("MIN_ROWS"),
        TableOptionType::KeyBlockSize => uint_kw("KEY_BLOCK_SIZE"),
        TableOptionType::AvgRowLength => uint_kw("AVG_ROW_LENGTH"),
        TableOptionType::RowFormat => {
            let kw = match o.uint_value {
                0 => "DEFAULT",
                1 => "DYNAMIC",
                2 => "FIXED",
                3 => "COMPRESSED",
                4 => "REDUNDANT",
                5 => "COMPACT",
                _ => return "/* unsupported: ROW_FORMAT value */".to_string(),
            };
            format!("ROW_FORMAT = {kw}")
        }
        TableOptionType::Union => {
            let names: Vec<String> = o.table_names.iter().map(table_name_sql).collect();
            format!("UNION = ({})", names.join(", "))
        }
    }
}

/// `InsertStmt` → `[REPLACE|INSERT [IGNORE]] INTO tbl [(cols)]
/// VALUES (…), (…) [ON DUPLICATE KEY UPDATE …]` /
/// `… INTO tbl [(cols)] <select> [ON DUPLICATE KEY UPDATE …]` /
/// `… INTO tbl SET col = expr, … [ON DUPLICATE KEY UPDATE …]`。
///
/// `setlist`（`INSERT … SET`）自 DML/查询杂项片起可由解析产生：`Columns`
/// 是左值清单、`Lists[0]` 是对应表达式，canonical 输出 `SET` 形态。
fn insert_sql(ins: &InsertStmt) -> String {
    let mut out = String::from(if ins.is_replace { "REPLACE" } else { "INSERT" });
    // DDL 剩余片：`LOW_PRIORITY|HIGH_PRIORITY|DELAYED`（上游 Restore 在
    // INSERT/REPLACE 关键字之后、IGNORE 之前输出优先级）。
    if let Some(p) = priority_kw(ins.priority) {
        out.push(' ');
        out.push_str(p);
    }
    if ins.ignore_err {
        out.push_str(" IGNORE");
    }
    out.push_str(" INTO ");
    out.push_str(&table_refs_sql(&ins.table));
    // DDL 剩余片：`PARTITION (p0, …)`（`InsertStmt.PartitionNames` 镜像，
    // 语法位置在表名之后、VALUES/SELECT 之前）。
    if !ins.partition_names.is_empty() {
        out.push_str(" PARTITION (");
        let parts: Vec<String> = ins.partition_names.iter().map(|p| ident(p)).collect();
        out.push_str(&parts.join(", "));
        out.push(')');
    }
    if ins.setlist {
        let row = ins.lists.first();
        let cols = ins.columns.as_ref();
        match (row, cols) {
            (Some(row), Some(cols)) if row.len() == cols.len() => {
                out.push_str(" SET ");
                let parts: Vec<String> = cols
                    .iter()
                    .zip(row.iter())
                    .map(|(c, e)| format!("{} = {}", column_name_sql(c), expr_sql(e)))
                    .collect();
                out.push_str(&parts.join(", "));
            }
            _ => {
                // 解析不会产生列/值数量不一致的 SET 表单。
                return "/* unsupported: INSERT ... SET with mismatched columns */".to_string();
            }
        }
    } else {
        if let Some(cols) = &ins.columns {
            out.push_str(" (");
            for (i, c) in cols.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&column_name_sql(c));
            }
            out.push(')');
        }
        if let Some(sel) = &ins.select {
            out.push(' ');
            out.push_str(&rsn_sql(sel));
        } else {
            out.push_str(" VALUES ");
            for (i, row) in ins.lists.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push('(');
                for (j, e) in row.iter().enumerate() {
                    if j > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&expr_sql(e));
                }
                out.push(')');
            }
        }
    }
    if !ins.row_alias.is_empty() {
        out.push_str(" AS ");
        out.push_str(&ident(&ins.row_alias));
    }
    if !ins.on_duplicate.is_empty() {
        out.push_str(" ON DUPLICATE KEY UPDATE ");
        out.push_str(&assignments_sql(&ins.on_duplicate));
    }
    out
}

/// `UpdateStmt` → `[WITH … ]UPDATE [IGNORE] tbl SET a = 1, … [WHERE …]
/// [ORDER BY …] [LIMIT n]`。
fn update_sql(u: &UpdateStmt) -> String {
    let mut out = String::new();
    if let Some(w) = &u.with {
        out.push_str(&with_sql(w));
        out.push(' ');
    }
    out.push_str("UPDATE ");
    // DDL 剩余片：`LOW_PRIORITY|HIGH_PRIORITY|DELAYED`（语法顺序：
    // UPDATE <priority> <IGNORE> tbl）。
    if let Some(p) = priority_kw(u.priority) {
        out.push_str(p);
        out.push(' ');
    }
    if u.ignore_err {
        out.push_str("IGNORE ");
    }
    out.push_str(&table_refs_sql(&u.table_refs));
    out.push_str(" SET ");
    out.push_str(&assignments_sql(&u.list));
    if let Some(w) = &u.where_clause {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(w));
    }
    if let Some(ob) = &u.order {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &u.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    out
}

/// `DeleteStmt` → 单表 `[WITH … ]DELETE [LOW_PRIORITY|HIGH_PRIORITY|DELAYED]
/// [QUICK] [IGNORE] FROM tbl [WHERE …] [ORDER BY …] [LIMIT n]`；
/// 多表按 `BeforeFrom` 重建 `DELETE … t1, t2 FROM <table_refs> [WHERE …]`
/// 或 `DELETE … FROM t1, t2 USING <table_refs> [WHERE …]`。
fn delete_sql(d: &DeleteStmt) -> String {
    let mut out = String::new();
    if let Some(w) = &d.with {
        out.push_str(&with_sql(w));
        out.push(' ');
    }
    out.push_str("DELETE");
    if let Some(p) = priority_kw(d.priority) {
        out.push(' ');
        out.push_str(p);
    }
    if d.quick {
        out.push_str(" QUICK");
    }
    if d.ignore_err {
        out.push_str(" IGNORE");
    }
    if d.is_multi_table {
        let tables = d.tables.as_ref().map(delete_table_list_sql).unwrap_or_else(|| {
            "/* unsupported: multi-table DELETE without table list */".to_string()
        });
        if d.before_from {
            out.push(' ');
            out.push_str(&tables);
            out.push_str(" FROM ");
        } else {
            out.push_str(" FROM ");
            out.push_str(&tables);
            out.push_str(" USING ");
        }
        out.push_str(&table_refs_sql(&d.table_refs));
    } else {
        out.push_str(" FROM ");
        out.push_str(&table_refs_sql(&d.table_refs));
    }
    if let Some(w) = &d.where_clause {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(w));
    }
    if let Some(ob) = &d.order {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &d.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    out
}

/// `mysql.PriorityEnum` → 关键字；`NoPriority` 不输出。
fn priority_kw(p: super::ast::Priority) -> Option<&'static str> {
    match p {
        super::ast::Priority::NoPriority => None,
        super::ast::Priority::LowPriority => Some("LOW_PRIORITY"),
        super::ast::Priority::HighPriority => Some("HIGH_PRIORITY"),
        super::ast::Priority::DelayedPriority => Some("DELAYED"),
    }
}

/// `DeleteTableList` → `t1, t2`（多表删除左值清单）。
fn delete_table_list_sql(l: &super::ast::DeleteTableList) -> String {
    if l.tables.is_empty() {
        return "/* unsupported: empty DELETE table list */".to_string();
    }
    let names: Vec<String> = l.tables.iter().map(table_name_sql).collect();
    names.join(", ")
}

/// `[]ast.Assignment` → `col = expr, …`。
fn assignments_sql(list: &[Assignment]) -> String {
    if list.is_empty() {
        // 解析不会产生空赋值列表（`SET` 至少一项）。
        return "/* unsupported: empty assignment list */".to_string();
    }
    let parts: Vec<String> = list
        .iter()
        .map(|a| format!("{} = {}", column_name_sql(&a.column), expr_sql(&a.expr)))
        .collect();
    parts.join(", ")
}

/// `WithClause` → `WITH [RECURSIVE] cte, …`。
fn with_sql(w: &WithClause) -> String {
    if w.ctes.is_empty() {
        // 解析不会产生空 WITH（WithList 至少一个 CTE）。
        return "/* unsupported: empty WITH clause */".to_string();
    }
    let mut out = String::from("WITH ");
    if w.is_recursive {
        out.push_str("RECURSIVE ");
    }
    let ctes: Vec<String> = w.ctes.iter().map(cte_sql).collect();
    out.push_str(&ctes.join(", "));
    out
}

/// `CommonTableExpression` → `name [(cols)] AS (query)`。
fn cte_sql(c: &CommonTableExpression) -> String {
    let mut out = String::new();
    out.push_str(&ident(&c.name));
    if !c.col_name_list.is_empty() {
        out.push('(');
        for (i, col) in c.col_name_list.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&ident(col));
        }
        out.push(')');
    }
    out.push_str(" AS (");
    out.push_str(&rsn_sql(&c.query.query));
    out.push(')');
    out
}

fn lock_info_sql(l: &super::ast::SelectLockInfo) -> String {
    let mut out = String::new();
    match l.lock_type {
        super::ast::SelectLockType::ForUpdate => out.push_str(" FOR UPDATE"),
        super::ast::SelectLockType::ForShare => out.push_str(" FOR SHARE"),
        super::ast::SelectLockType::ForUpdateNoWait => out.push_str(" FOR UPDATE NOWAIT"),
        super::ast::SelectLockType::ForShareNoWait => out.push_str(" FOR SHARE NOWAIT"),
        super::ast::SelectLockType::ForUpdateWaitN => {
            out.push_str(&format!(" FOR UPDATE WAIT {}", l.wait_sec))
        }
        super::ast::SelectLockType::ForShareSkipLocked => out.push_str(" FOR SHARE SKIP LOCKED"),
        super::ast::SelectLockType::ForUpdateSkipLocked => out.push_str(" FOR UPDATE SKIP LOCKED"),
    }
    if !l.tables.is_empty() && l.lock_type != super::ast::SelectLockType::ForShare {
        out.push_str(" OF ");
        let tables: Vec<String> = l.tables.iter().map(table_name_sql).collect();
        out.push_str(&tables.join(", "));
    }
    out
}

fn select_into_sql(x: &super::ast::SelectIntoOption) -> String {
    match x.tp {
        super::ast::SelectIntoType::Outfile => {
            let mut out = String::from(" INTO OUTFILE ");
            out.push_str(&quoted_string(&x.file_name));
            if let Some(fields) = &x.fields_info {
                out.push_str(" FIELDS");
                if let Some(t) = &fields.terminated {
                    out.push_str(" TERMINATED BY ");
                    out.push_str(&quoted_string(t));
                }
                if let Some(e) = &fields.enclosed {
                    if fields.opt_enclosed {
                        out.push_str(" OPTIONALLY ENCLOSED BY ");
                    } else {
                        out.push_str(" ENCLOSED BY ");
                    }
                    out.push_str(&quoted_string(e));
                }
                if let Some(e) = &fields.escaped {
                    out.push_str(" ESCAPED BY ");
                    out.push_str(&quoted_string(e));
                }
                if let Some(d) = &fields.defined_null_by {
                    out.push_str(" DEFINED NULL BY ");
                    out.push_str(&quoted_string(d));
                    if fields.null_value_opt_enclosed {
                        out.push_str(" OPTIONALLY ENCLOSED");
                    }
                }
            }
            if let Some(lines) = &x.lines_info {
                out.push_str(" LINES");
                if let Some(s) = &lines.starting {
                    out.push_str(" STARTING BY ");
                    out.push_str(&quoted_string(s));
                }
                if let Some(t) = &lines.terminated {
                    out.push_str(" TERMINATED BY ");
                    out.push_str(&quoted_string(t));
                }
            }
            out
        }
        super::ast::SelectIntoType::Dumpfile => {
            format!(" INTO DUMPFILE {}", quoted_string(&x.file_name))
        }
        super::ast::SelectIntoType::Variables => {
            let vars: Vec<String> = x.vars.iter().map(expr_sql).collect();
            format!(" INTO {}", vars.join(", "))
        }
    }
}

fn select_sql(sel: &SelectStmt) -> String {
    if sel.kind == SelectStmtKind::Values {
        // 片 38：`VALUES ROW(…), … [ORDER BY …] [LIMIT …]` 独立语句。
        if sel.lists.is_empty() {
            return "/* unsupported: VALUES statement without rows */".to_string();
        }
        let rows: Vec<String> = sel
            .lists
            .iter()
            .map(|r| {
                let vals: Vec<String> = r.values.iter().map(expr_sql).collect();
                format!("ROW({})", vals.join(", "))
            })
            .collect();
        let mut out = format!("VALUES {}", rows.join(", "));
        if let Some(ob) = &sel.order_by {
            out.push_str(" ORDER BY ");
            out.push_str(&order_by_sql(ob));
        }
        if let Some(lim) = &sel.limit {
            out.push_str(" LIMIT ");
            out.push_str(&limit_sql(lim));
        }
        if let Some(lock) = &sel.lock_info {
            out.push_str(&lock_info_sql(lock));
        }
        if let Some(into) = &sel.select_into {
            out.push_str(&select_into_sql(into));
        }
        return with_wrap(sel, out);
    }
    if sel.kind == SelectStmtKind::Table {
        // `TABLE t [ORDER BY …] [LIMIT n]`：上游 `Kind=Table` + 通配字段 +
        // 单表 `From`；canonical 重建为 `TABLE` 形态（改写成 `SELECT * FROM`
        // 会改变 `Kind`，破坏 AST 同构）。
        let mut out = String::from("TABLE ");
        let table = match sel.from.as_ref() {
            Some(tr) => match (tr.table_refs.left.as_deref(), tr.table_refs.right.as_deref()) {
                (Some(ResultSetNode::TableSource(ts)), None)
                    if ts.as_name.is_empty() && tr.table_refs.on.is_none()
                        && tr.table_refs.r#using.is_empty()
                        && !tr.table_refs.natural_join
                        && !tr.table_refs.straight_join =>
                {
                    ts.table_name().map(table_name_sql)
                }
                _ => None,
            },
            None => None,
        };
        match table {
            Some(t) => out.push_str(&t),
            None => return "/* unsupported: TABLE statement without single table */".to_string(),
        }
        if let Some(ob) = &sel.order_by {
            out.push_str(" ORDER BY ");
            out.push_str(&order_by_sql(ob));
        }
        if let Some(lim) = &sel.limit {
            out.push_str(" LIMIT ");
            out.push_str(&limit_sql(lim));
        }
        if let Some(lock) = &sel.lock_info {
            out.push_str(&lock_info_sql(lock));
        }
        if let Some(into) = &sel.select_into {
            out.push_str(&select_into_sql(into));
        }
        return with_wrap(sel, out);
    }
    let mut out = String::from("SELECT");
    // 片 41：`SQL_SMALL_RESULT` / `SQL_BIG_RESULT` / `SQL_BUFFER_RESULT` /
    // `SQL_CALC_FOUND_ROWS` 选项。
    if sel.select_stmt_opts.sql_small_result {
        out.push_str(" SQL_SMALL_RESULT");
    }
    if sel.select_stmt_opts.sql_big_result {
        out.push_str(" SQL_BIG_RESULT");
    }
    if sel.select_stmt_opts.sql_buffer_result {
        out.push_str(" SQL_BUFFER_RESULT");
    }
    if sel.select_stmt_opts.calc_found_rows {
        out.push_str(" SQL_CALC_FOUND_ROWS");
    }
    // 片 39 小项：`SELECT STRAIGHT_JOIN` 选项。
    if sel.select_stmt_opts.straight_join {
        out.push_str(" STRAIGHT_JOIN");
    }
    // SELECT 选项：DISTINCT 优先于显式 ALL（上游 Restore 同序）。
    if sel.distinct {
        out.push_str(" DISTINCT");
    } else if sel.select_stmt_opts.explicit_all {
        out.push_str(" ALL");
    }
    if !sel.fields.fields.is_empty() {
        out.push(' ');
        out.push_str(&fields_sql(&sel.fields));
    }
    let into_mid = sel.select_into.is_some()
        && !sel.select_into_trailing
        && sel.from.is_some();
    if into_mid {
        out.push_str(&select_into_sql(sel.select_into.as_ref().unwrap()));
    }
    if let Some(from) = &sel.from {
        out.push_str(" FROM ");
        out.push_str(&table_refs_sql(from));
    }
    if let Some(w) = &sel.where_clause {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(w));
    }
    if let Some(g) = &sel.group_by {
        out.push_str(" GROUP BY ");
        out.push_str(&group_by_sql(g));
    }
    if let Some(h) = &sel.having {
        out.push_str(" HAVING ");
        out.push_str(&expr_sql(&h.expr));
    }
    if !sel.window_specs.is_empty() {
        out.push_str(" WINDOW ");
        let defs: Vec<String> = sel.window_specs.iter().map(window_definition_sql).collect();
        out.push_str(&defs.join(", "));
    }
    if let Some(ob) = &sel.order_by {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &sel.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    if let Some(lock) = &sel.lock_info {
        out.push_str(&lock_info_sql(lock));
    }
    if let Some(into) = &sel.select_into {
        if !into_mid {
            out.push_str(&select_into_sql(into));
        }
    }
    // WITH 的括号位置（上游 `With` / `WithBeforeBraces` / `IsInBraces`）：
    // - `WITH … (SELECT …)`：with_before_braces = true；
    // - `(WITH … SELECT …)`：is_in_braces = true 且 with_before_braces = false；
    // - 顶层 `WITH … SELECT …`：两者皆 false。
    with_wrap(sel, out)
}

/// 按 `SelectStmt.with` / `with_before_braces` / `is_in_braces` 包裹已渲染的
/// 查询主体（`SELECT …` 或 `TABLE …`）。
fn with_wrap(sel: &SelectStmt, out: String) -> String {
    match (&sel.with, sel.with_before_braces, sel.is_in_braces) {
        (Some(w), true, _) => format!("{} ({out})", with_sql(w)),
        (Some(w), false, true) => format!("({} {out})", with_sql(w)),
        (Some(w), false, false) => format!("{} {out}", with_sql(w)),
        (None, _, true) => format!("({out})"),
        (None, _, false) => out,
    }
}

/// `SetOprStmt` → `操作数列表 [ORDER BY …] [LIMIT …]`（顶层括号按 AST 重建）。
fn set_op_stmt_sql(s: &SetOprStmt) -> String {
    let mut out = set_op_select_list_sql(&s.select_list);
    if let Some(ob) = &s.order_by {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &s.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    match (&s.with, s.is_in_braces) {
        (Some(w), true) => format!("({} {out})", with_sql(w)),
        (Some(w), false) => format!("{} {out}", with_sql(w)),
        (None, true) => format!("({out})"),
        (None, false) => out,
    }
}

/// `SetOprSelectList` → 逐项拼接；`i != 0` 时按本项 `AfterSetOperator` 写算子。
///
/// 嵌套分组**恒加括号**（上游 `SetOprSelectList.Restore` 对
/// `*ast.SetOprSelectList` 元素固定输出 `(` … `)`），因此
/// `(SELECT 1) UNION (SELECT 2)` 与 `SELECT 1 UNION SELECT 2` 的 AST 不同构、
/// canonical 输出也不同（各自稳定）。分组自身的 `ORDER BY`/`LIMIT`（从被
/// 括号化的 `SetOprStmt` 解包而来）输出在括号内。
fn set_op_select_list_sql(l: &super::ast::SetOprSelectList) -> String {
    if l.selects.is_empty() {
        // 解析不会产生空分组（至少一个操作数）。
        return "/* unsupported: empty set operation */".to_string();
    }
    let mut out = String::new();
    for (i, item) in l.selects.iter().enumerate() {
        if i > 0 {
            match item.after_set_operator() {
                Some(tp) => {
                    out.push(' ');
                    out.push_str(tp.sql());
                    out.push(' ');
                }
                // 解析产生的非首项必然带算子；显式标记而非输出错误 SQL。
                None => out.push_str(" /* unsupported: missing set operator */ "),
            }
        }
        match item {
            SetOprItem::Select(sel) => out.push_str(&select_sql(sel)),
            SetOprItem::SelectList(inner) => {
                out.push('(');
                out.push_str(&set_op_select_list_sql(inner));
                out.push(')');
            }
        }
    }
    if let Some(ob) = &l.order_by {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &l.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    out
}

/// `GROUP BY` 子句：`item, …`；`WITH ROLLUP` 按 AST 重建。
///
/// `GroupByClause` 与 `OrderByClause` 同用 `ByItem`（含整数位置改写），
/// 因此逐项渲染与 ORDER BY 一致；`rollup` 为 `true` 时追加 `WITH ROLLUP`。
fn group_by_sql(g: &GroupByClause) -> String {
    if g.items.is_empty() {
        // 解析不会产生空列表（`GROUP BY` 至少一项）。
        return "/* unsupported: empty GROUP BY */".to_string();
    }
    let mut out = String::new();
    for (i, item) in g.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&by_item_sql(item));
    }
    if g.rollup {
        out.push_str(" WITH ROLLUP");
    }
    out
}

/// `OrderByClause` → `item [ASC|DESC], …`。
///
/// `null_order` 只有隐式方向（未写 ASC/DESC）才为 `true`，因此显式 `ASC`
/// 必须重建，否则再解析得到 `null_order = true`，AST 不再同构。
fn order_by_sql(ob: &super::ast::OrderByClause) -> String {
    if ob.items.is_empty() {
        // 解析不会产生空列表（`ORDER BY` 至少一项）。
        return "/* unsupported: empty ORDER BY */".to_string();
    }
    let mut out = String::new();
    for (i, item) in ob.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&by_item_sql(item));
    }
    out
}

fn by_item_sql(item: &ByItem) -> String {
    let mut out = expr_sql(&item.expr);
    if item.desc {
        out.push_str(" DESC");
    } else if !item.null_order {
        out.push_str(" ASC");
    }
    out
}

/// `Limit` → `count` 或 `offset, count`（canonical 用逗号形式）。
fn limit_sql(lim: &Limit) -> String {
    match (&lim.offset, &lim.count) {
        (Some(off), Some(count)) => format!("{}, {}", expr_sql(off), expr_sql(count)),
        (None, Some(count)) => expr_sql(count),
        (Some(off), None) => format!("/* unsupported: LIMIT offset without count: {} */", expr_sql(off)),
        (None, None) => "/* unsupported: empty LIMIT */".to_string(),
    }
}

fn fields_sql(fields: &FieldList) -> String {
    let mut out = String::new();
    for (i, f) in fields.fields.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&field_sql(f));
    }
    out
}

fn field_sql(f: &SelectField) -> String {
    let mut out = if let Some(w) = &f.wild_card {
        let mut s = String::new();
        if !w.schema.is_empty() {
            s.push_str(&ident(&w.schema));
            s.push('.');
        }
        if !w.table.is_empty() {
            s.push_str(&ident(&w.table));
            s.push('.');
        }
        s.push('*');
        s
    } else if let Some(e) = &f.expr {
        expr_sql(e)
    } else {
        "/* unsupported: SelectField */".to_string()
    };
    if !f.as_name.is_empty() {
        out.push_str(" AS ");
        out.push_str(&ident(&f.as_name));
    }
    out
}

fn table_refs_sql(tr: &TableRefsClause) -> String {
    join_sql(&tr.table_refs)
}

fn join_sql(j: &Join) -> String {
    let out = join_sql_inner(j);
    if j.explicit_parens {
        format!("({out})")
    } else {
        out
    }
}

fn join_sql_inner(j: &Join) -> String {
    let left = j.left.as_deref().map(rsn_sql).unwrap_or_default();
    let right = j.right.as_deref().map(rsn_sql).unwrap_or_default();
    if right.is_empty() {
        return left;
    }
    if left.is_empty() {
        return right;
    }
    let cond = join_condition_sql(j);
    // `NATURAL [LEFT|RIGHT] JOIN`：上游节点没有 ON/USING（语法也不允许），
    // 若手写 AST 同时给了条件则显式标记。
    if j.natural_join {
        if cond.is_some() {
            return format!(
                "/* unsupported: NATURAL JOIN with condition */ {left} NATURAL JOIN {right}"
            );
        }
        return format!("{left} NATURAL {}JOIN {right}", join_direction(j.tp));
    }
    // `STRAIGHT_JOIN [ON|USING]`：canonical 保留 STRAIGHT_JOIN 拼写。
    if j.straight_join {
        let mut out = format!("{left} STRAIGHT_JOIN {right}");
        if let Some(c) = cond {
            out.push_str(&c);
        }
        return out;
    }
    // 无条件的 CrossJoin（逗号连接 / `a JOIN b`）规范化为逗号形式。
    if j.tp == JoinType::CrossJoin && cond.is_none() {
        return format!("{left}, {right}");
    }
    let dir = match j.tp {
        JoinType::CrossJoin => "JOIN",
        JoinType::LeftJoin => "LEFT JOIN",
        JoinType::RightJoin => "RIGHT JOIN",
        JoinType::FullJoin => "FULL JOIN",
    };
    match cond {
        Some(c) => format!("{left} {dir} {right}{c}"),
        // 解析器不会产生无条件的 LEFT/RIGHT/FULL JOIN（语法要求 ON/USING）；
        // 显式标记而非输出不可再解析的 SQL。
        None => {
            let label = match j.tp {
                JoinType::CrossJoin => "JOIN",
                JoinType::LeftJoin => "LEFT JOIN",
                JoinType::RightJoin => "RIGHT JOIN",
                JoinType::FullJoin => "FULL JOIN",
            };
            format!("/* unsupported: {label} without ON/USING */ {left} {dir} {right}")
        }
    }
}

/// NATURAL JOIN 的方向前缀（`CrossJoin` = 无方向词）。
fn join_direction(tp: JoinType) -> &'static str {
    match tp {
        JoinType::CrossJoin => "",
        JoinType::LeftJoin => "LEFT ",
        JoinType::RightJoin => "RIGHT ",
        JoinType::FullJoin => "FULL ",
    }
}

/// `ON` / `USING` 子句（含前导空格）；两者皆无返回 `None`。
fn join_condition_sql(j: &Join) -> Option<String> {
    match (&j.on, !j.r#using.is_empty()) {
        (None, false) => None,
        (Some(on), false) => Some(format!(" ON {}", expr_sql(&on.expr))),
        (None, true) => {
            let cols: Vec<String> = j.r#using.iter().map(column_name_sql).collect();
            Some(format!(" USING ({})", cols.join(", ")))
        }
        (Some(_), true) => {
            // 解析不可产生（语法里 ON 与 USING 互斥）。
            Some(" /* unsupported: JOIN with both ON and USING */".to_string())
        }
    }
}

fn rsn_sql(node: &ResultSetNode) -> String {
    match node {
        ResultSetNode::TableName(t) => table_name_sql(t),
        ResultSetNode::TableSource(ts) => table_source_sql(ts),
        ResultSetNode::Join(j) => join_sql(j),
        ResultSetNode::Select(sel) => select_sql(sel),
        ResultSetNode::SetOpr(s) => set_op_stmt_sql(s),
    }
}

fn table_source_sql(ts: &TableSource) -> String {
    // `TableSource.Source`：基表渲染裸表名；派生表（SELECT/UNION）恒加括号。
    // 别名非空才输出 `AS`（聚合/JOIN 剩余片起无别名派生表可解析，canonical
    // 保持无别名形态，再解析同构——上游 `AsName` 亦为空 `model.CIStr`）。
    let mut out = String::new();
    if ts.lateral {
        out.push_str("LATERAL ");
    }
    match ts.source.as_ref() {
        ResultSetNode::TableName(t) => out.push_str(&table_name_sql(t)),
        ResultSetNode::Select(_) | ResultSetNode::SetOpr(_) => {
            out.push_str(&format!("({})", rsn_sql(ts.source.as_ref())))
        }
        other => out.push_str(&format!("/* unsupported: table source {other:?} */")),
    }
    if !ts.as_name.is_empty() {
        // 片 38：`LATERAL (SELECT …) d` 的 MySQL 规范写法省略 AS（canonical
        // 保持裸别名形态；非 LATERAL 派生/基表仍输出 AS）。
        if ts.lateral {
            out.push(' ');
            out.push_str(&ident(&ts.as_name));
        } else {
            out.push_str(" AS ");
            out.push_str(&ident(&ts.as_name));
        }
        if !ts.as_col_names.is_empty() {
            let cols: Vec<String> = ts.as_col_names.iter().map(|c| ident(c)).collect();
            out.push('(');
            out.push_str(&cols.join(", "));
            out.push(')');
        }
    }
    if let Some(t) = ts.table_name() {
        if !t.index_hints.is_empty() {
            out.push_str(&index_hints_sql(&t.index_hints));
        }
    }
    out
}

fn index_hints_sql(hints: &[super::ast::IndexHint]) -> String {
    let mut out = String::new();
    for h in hints {
        out.push(' ');
        let kw = match h.hint_type {
            super::ast::IndexHintType::Use => "USE",
            super::ast::IndexHintType::Ignore => "IGNORE",
            super::ast::IndexHintType::Force => "FORCE",
        };
        out.push_str(kw);
        out.push_str(" INDEX");
        match h.hint_scope {
            super::ast::IndexHintScope::Scan => {}
            super::ast::IndexHintScope::Join => out.push_str(" FOR JOIN"),
            super::ast::IndexHintScope::OrderBy => out.push_str(" FOR ORDER BY"),
            super::ast::IndexHintScope::GroupBy => out.push_str(" FOR GROUP BY"),
        }
        out.push_str(" (");
        let names: Vec<String> = h
            .index_names
            .iter()
            .map(|n| {
                if n.eq_ignore_ascii_case("PRIMARY") {
                    "PRIMARY".to_string()
                } else {
                    ident(n)
                }
            })
            .collect();
        out.push_str(&names.join(", "));
        out.push(')');
    }
    out
}

fn table_name_sql(t: &TableName) -> String {
    let mut out = String::new();
    if !t.schema.is_empty() {
        out.push_str(&ident(&t.schema));
        out.push('.');
    }
    out.push_str(&ident(&t.name));
    // DDL 剩余片：分区选择 `PARTITION (p0, …)`（`TableName.PartitionNames`
    // 镜像；`INSERT`/`REPLACE` 的分区在 `InsertStmt.partition_names` 上，
    // 由 `insert_sql` 另行渲染——解析不会给 INSERT 的内层 TableName 填值）。
    if !t.partition_names.is_empty() {
        out.push_str(" PARTITION (");
        let parts: Vec<String> = t.partition_names.iter().map(|p| ident(p)).collect();
        out.push_str(&parts.join(", "));
        out.push(')');
    }
    out
}

// —— 运算符优先级（镜像 grammar 的 `%left`/`%right`/`%prec` 声明）——
//
// 顺序（低 → 高）：`||/OR` < `AND` < `BETWEEN` < 比较 < `|` < `&` <
// `<< >>` < `+ -` < `* / % DIV MOD` < `^` < 一元 `~ +/-`/`neg` < `NOT`。
// 本片只产生/渲染其中一批算子，但保留完整层级，供手写 AST 也得到正确括号。
const PREC_OR: u8 = 1;
const PREC_AND: u8 = 2;
const PREC_CMP: u8 = 4;
/// 位或 `|`（`%left '|'`：低于比较、高于 `&`）。
const PREC_BIT_OR: u8 = 5;
/// 位与 `&`（`%left '&'`）。
const PREC_BIT_AND: u8 = 6;
/// 移位 `<<`/`>>`（`%left rsh lsh`）。
const PREC_SHIFT: u8 = 7;
const PREC_ADD: u8 = 8;
const PREC_MUL: u8 = 9;
/// 位异或 `^`（`%left '^'`：高于 `*`/`/`，低于一元）。
const PREC_BIT_XOR: u8 = 10;
const PREC_NEG: u8 = 11;
const PREC_NOT: u8 = 12;
/// 原子表达式（字面量/列/函数/聚合/子查询/括号）：任何位置都不需要括号。
const PREC_ATOM: u8 = 100;

fn expr_sql(e: &Expr) -> String {
    expr_sql_at(e, 0, false)
}

/// 渲染子表达式；`parent` 为父算子的优先级，`right` 表示是否为右操作数。
///
/// 左结合二元算子：左子 `prec < parent`、右子 `prec <= parent` 时加括号
/// （右子同优先级必须括号化才能保留 AST 结构，如 `a - (b - c)`）。
fn expr_sql_at(e: &Expr, parent: u8, right: bool) -> String {
    let sql = expr_node_sql(e);
    let prec = expr_prec(e);
    let need_parens = if parent == 0 {
        false
    } else if right {
        prec <= parent
    } else {
        prec < parent
    };
    if need_parens {
        format!("({sql})")
    } else {
        sql
    }
}

fn expr_prec(e: &Expr) -> u8 {
    match e {
        Expr::BinaryOperationExpr(b) => binary_prec(b.op),
        Expr::UnaryOperationExpr(u) => match u.op {
            Op::Not => PREC_NOT,
            _ => PREC_NEG,
        },
        Expr::VariableExpr(v) if v.value.is_some() => 0,
        Expr::IsNullExpr(_)
        | Expr::PatternInExpr(_)
        | Expr::BetweenExpr(_)
        | Expr::PatternLikeOrIlikeExpr(_)
        | Expr::MatchAgainst(_)
        | Expr::CompareSubqueryExpr(_)
        | Expr::IsTruthExpr(_) => PREC_CMP,
        Expr::ValueExpr(_)
        | Expr::ColumnNameExpr(_)
        | Expr::FuncCallExpr(_)
        | Expr::CaseExpr(_)
        | Expr::FuncCastExpr(_)
        | Expr::AggregateFuncExpr(_)
        | Expr::WindowFuncExpr(_)
        | Expr::SubqueryExpr(_)
        | Expr::ExistsSubqueryExpr(_)
        | Expr::PositionExpr(_)
        | Expr::ParenthesesExpr(_)
        | Expr::RowExpr(_)
        | Expr::TimeUnitExpr(_)
        | Expr::DefaultExpr(_)
        | Expr::MaxValue
        | Expr::ParamMarkerExpr(_)
        | Expr::VariableExpr(_)
        | Expr::SetCollationExpr(_)
        | Expr::UdfExpr(_)
        | Expr::ValuesExpr(_)
        | Expr::Empty => PREC_ATOM,
    }
}

/// 语法声明的二元优先级层级（`%left` 越后越高）：`pipes/or` < `xor` <
/// `andand/and` < 比较 < `'|'` < `'&'` < 移位 < `+ -` < `* / % div mod` <
/// `'^'`。逻辑 XOR（`Expression XOR Expression`）不可由解析产生（显式拒绝
/// 臂），层级仅供 `binary_prec` 全域覆盖。
fn binary_prec(op: Op) -> u8 {
    match op {
        Op::LogicOr => PREC_OR,
        Op::LogicXor => 2,
        Op::LogicAnd => PREC_AND,
        Op::Or => PREC_BIT_OR,
        Op::And => PREC_BIT_AND,
        Op::LeftShift | Op::RightShift => PREC_SHIFT,
        Op::Plus | Op::Minus => PREC_ADD,
        Op::Mul | Op::Div | Op::Mod | Op::IntDiv => PREC_MUL,
        Op::Xor => PREC_BIT_XOR,
        _ => PREC_CMP,
    }
}

/// 片 39：`MATCH (cols) AGAINST (expr [modifier])` 的 canonical 拼写
/// （默认自然语言模式省略 modifier；`WITH QUERY EXPANSION` 与
/// `IN NATURAL LANGUAGE MODE WITH QUERY EXPANSION` 同 AST）。
fn match_against_sql(m: &MatchAgainst) -> String {
    let cols: Vec<String> = m.column_names.iter().map(column_name_sql).collect();
    let mut against = expr_sql(&m.against);
    match m.modifier {
        FulltextSearchModifier::NaturalLanguageMode => {}
        FulltextSearchModifier::WithQueryExpansion => {
            against.push_str(" WITH QUERY EXPANSION");
        }
        FulltextSearchModifier::BooleanMode => {
            against.push_str(" IN BOOLEAN MODE");
        }
    }
    format!("MATCH ({}) AGAINST ({})", cols.join(", "), against)
}

fn expr_node_sql(e: &Expr) -> String {
    match e {
        Expr::ValueExpr(v) => value_sql(v),
        Expr::ColumnNameExpr(c) => column_name_sql(&c.name),
        Expr::BinaryOperationExpr(b) => match binary_op_sql(b.op) {
            Some(sym) => {
                let prec = binary_prec(b.op);
                format!(
                    "{} {sym} {}",
                    expr_sql_at(&b.l, prec, false),
                    expr_sql_at(&b.r, prec, true)
                )
            }
            None => format!("/* unsupported: binary op {:?} */", b.op),
        },
        Expr::UnaryOperationExpr(u) => unary_sql(u),
        Expr::ParenthesesExpr(p) => format!("({})", expr_sql(&p.expr)),
        Expr::RowExpr(r) => {
            if r.values.len() < 2 {
                // 解析只产生 ≥2 项的行构造器（单项是 ParenthesesExpr）。
                return "/* unsupported: row constructor with <2 values */".to_string();
            }
            let values: Vec<String> = r.values.iter().map(expr_sql).collect();
            format!("({})", values.join(", "))
        }
        Expr::IsNullExpr(n) => {
            format!("{} IS {}NULL", expr_sql(&n.expr), not_kw(n.not))
        }
        Expr::PatternInExpr(p) => {
            if let Some(sel) = &p.sel {
                return format!(
                    "{} {}IN ({})",
                    expr_sql(&p.expr),
                    not_kw(p.not),
                    rsn_sql(&sel.query)
                );
            }
            let list: Vec<String> = p.list.iter().map(expr_sql).collect();
            format!(
                "{} {}IN ({})",
                expr_sql(&p.expr),
                not_kw(p.not),
                list.join(", ")
            )
        }
        Expr::BetweenExpr(b) => format!(
            "{} {}BETWEEN {} AND {}",
            expr_sql(&b.expr),
            not_kw(b.not),
            expr_sql(&b.left),
            expr_sql(&b.right)
        ),
        Expr::PatternLikeOrIlikeExpr(l) => {
            // 本片只产生 LIKE；ILIKE 节点不可由解析得到，显式标记而非错译。
            if !l.is_like {
                return "/* unsupported: ILIKE expression */".to_string();
            }
            let mut out = format!(
                "{} {}LIKE {}",
                expr_sql(&l.expr),
                not_kw(l.not),
                expr_sql(&l.pattern)
            );
            // 片 41：非字面量 ESCAPE 表达式原样重建；否则缺省反斜杠不输出。
            if let Some(esc_expr) = &l.escape_expr {
                out.push_str(" ESCAPE ");
                out.push_str(&expr_sql(esc_expr));
            } else if l.escape != b'\\' {
                out.push_str(" ESCAPE ");
                out.push_str(&quoted_string(&(l.escape as char).to_string()));
            }
            out
        }
        Expr::MatchAgainst(m) => match_against_sql(m),
        Expr::AggregateFuncExpr(a) => aggregate_sql(a),
        Expr::WindowFuncExpr(w) => window_func_sql(w),
        Expr::IsTruthExpr(t) => is_truth_sql(t),
        Expr::FuncCallExpr(f) => func_call_sql(f),
        Expr::CaseExpr(c) => case_expr_sql(c),
        Expr::FuncCastExpr(c) => func_cast_sql(c),
        Expr::SubqueryExpr(s) => format!("({})", rsn_sql(&s.query)),
        Expr::ExistsSubqueryExpr(e) => {
            format!("{}EXISTS ({})", not_kw(e.not), rsn_sql(&e.sel.query))
        }
        Expr::CompareSubqueryExpr(c) => match binary_op_sql(c.op) {
            Some(sym) => {
                let quant = if c.all { "ALL" } else { "ANY" };
                let prec = binary_prec(c.op);
                format!(
                    "{} {sym} {quant} ({})",
                    expr_sql_at(&c.l, prec, false),
                    rsn_sql(&c.r.query)
                )
            }
            None => format!("/* unsupported: comparison subquery op {:?} */", c.op),
        },
        Expr::PositionExpr(p) => p.n.to_string(),
        // DDL 剩余片：`DEFAULT` 值标记（`VALUES (DEFAULT)` /
        // `SET col = DEFAULT`）；带列名形态不可由解析产生。
        Expr::DefaultExpr(d) => match &d.name {
            None => "DEFAULT".to_string(),
            Some(c) => format!("DEFAULT({})", column_name_sql(c)),
        },
        // DDL 剩余片：`?` 占位符（`ParamMarkerExpr`；canonical 无参数名，
        // 恒输出 `?`）。
        // 第十九片：分区定义 `VALUES LESS THAN (MAXVALUE)` 的 MAXVALUE 标记
        //（上游 `MaxValueExpr.Restore` → `MAXVALUE`）。
        Expr::MaxValue => "MAXVALUE".to_string(),
        Expr::ParamMarkerExpr(_) => "?".to_string(),
        // DDL 剩余片：`@var` 用户变量 / `@@[global.|session.]var` 系统变量。
        // canonical 用显式作用域拼写（`@@global.x` / `@@session.x` / `@@x`），
        // 再解析同构（`@@local.` 归一 `@@session.`）。
        Expr::VariableExpr(v) => variable_expr_sql(v),
        // 片 38：`expr COLLATE name`（左操作数是 SimpleExpr；低优先级
        // 表达式需要括号化才能保持 AST）。
        Expr::SetCollationExpr(sc) => format!(
            "{} COLLATE {}",
            expr_sql_at(&sc.expr, PREC_NOT, false),
            ident(&sc.collate)
        ),
        // 片 38：MySQL UDF 实参别名 `expr [AS] alias`。
        Expr::UdfExpr(u) => {
            let mut out = expr_sql(&u.expr);
            if u.explicit_as {
                out.push_str(" AS ");
            } else {
                out.push(' ');
            }
            out.push_str(&ident(&u.as_name));
            out
        }
        Expr::ValuesExpr(v) => {
            format!("VALUES({})", column_name_sql(&v.column.name))
        }
        // `TimeUnitExpr` 只作为 DATE_ADD/DATE_SUB 的第三实参出现（在
        // `func_call_sql` 里按 `INTERVAL …` 拼写拦截）；独立渲染不可再解析。
        Expr::TimeUnitExpr(_) => "/* unsupported: INTERVAL time unit */".to_string(),
        Expr::Empty => "/* unsupported: empty expression */".to_string(),
    }
}

/// `UnaryOperationExpr` → `OP v`。
///
/// - `NOT`：操作数按“紧随其后的完整 Expression”渲染（TiDB 语法里
///   `NOT a = 1` 解析为 `NOT(a = 1)`），加括号反而会引入 `ParenthesesExpr`
///   破坏 AST 同构，故不做括号化；
/// - `!`/`~`/`+`/`-`：`%prec neg` 优先级；操作数优先级更低时补括号
///   （解析产生的低优先级操作数一定已被 `ParenthesesExpr` 包裹）；
/// - `-` 的操作数以 `-` 开头时插入空格（避免生成 `--` 注释起始）。
fn unary_sql(u: &super::ast::UnaryOperationExpr) -> String {
    // 前缀一元算子：操作数只在 `prec < PREC_NEG` 时加括号（同优先级可连写，
    // 如 `- -1`）；用 `right=false` 复用左结合规则的 `<` 阈值。
    let operand = |e: &Expr| expr_sql_at(e, PREC_NEG, false);
    match u.op {
        Op::Not => format!("NOT {}", expr_sql(&u.v)),
        Op::Not2 => format!("!{}", operand(&u.v)),
        Op::BitNeg => format!("~{}", operand(&u.v)),
        Op::Plus => format!("+{}", operand(&u.v)),
        Op::Minus => {
            let inner = operand(&u.v);
            // 避免 `-` 紧跟 `-` 生成 `--`（MySQL 行注释起始）。
            if inner.starts_with('-') {
                format!("- {inner}")
            } else {
                format!("-{inner}")
            }
        }
        other => format!("/* unsupported: unary op {other:?} */"),
    }
}

/// `FuncCallExpr` → `[schema.]name(args…)`（canonical 保留函数名拼写）。
///
/// 类型化字面量（TiDB `FuncCallExpr{FnName: ast.DateLiteral/TimeLiteral/
/// TimestampLiteral}` + 单个字符串实参）重建为 `DATE '…'` 形态：这是它唯一
/// 可再解析的拼写（`DATE(…)` 走 FunctionCallKeyword 的其他臂并显式拒绝）。
fn func_call_sql(f: &FuncCallExpr) -> String {
    if f.schema.is_empty()
        && matches!(
            f.fn_name.to_ascii_uppercase().as_str(),
            "CURRENT_TIMESTAMP" | "LOCALTIME" | "LOCALTIMESTAMP" | "CURRENT_DATE"
        )
    {
        if f.args.is_empty() {
            return f.fn_name.to_ascii_uppercase();
        }
        let args: Vec<String> = f.args.iter().map(expr_sql).collect();
        return format!("{}({})", f.fn_name.to_ascii_uppercase(), args.join(", "));
    }
    if f.schema.is_empty() && f.fn_name.eq_ignore_ascii_case("INTERVAL") {
        let args: Vec<String> = f.args.iter().map(expr_sql).collect();
        return format!("INTERVAL({})", args.join(", "));
    }
    if f.schema.is_empty() && f.tp == super::ast::FuncCallExprType::Generic {
        // 片 40：`CONVERT(expr USING charset)`（上游以 FuncCallExpr 表示，
        // 第二实参为 charset 字符串 ValueExpr）。
        if f.fn_name.eq_ignore_ascii_case("CONVERT") && f.args.len() == 2 {
            if let Expr::ValueExpr(ValueExpr { value: Value::Str(cs), .. }) = &f.args[1] {
                return format!(
                    "CONVERT({} USING {})",
                    expr_sql(&f.args[0]),
                    ident(cs)
                );
            }
        }
        if let Some(kw) = typed_literal_name(&f.fn_name) {
            if let [Expr::ValueExpr(ValueExpr { value: Value::Str(s), .. })] = f.args.as_slice() {
                return format!("{kw} {}", quoted_string(s));
            }
        }
        // 算术补全片 + 片 38：`DATE_ADD`/`DATE_SUB`/`ADDDATE`/`SUBDATE`
        // 的第三实参是 TimeUnitExpr。`interval_op` 区分运算符拼写
        // (`d + INTERVAL n unit`) 与函数调用拼写 (`DATE_ADD(d, INTERVAL n unit)`)；
        // ADDDATE/SUBDATE 的 DAY 简写重建为两参形态（canonical）。
        let date_fn = f.fn_name.eq_ignore_ascii_case("DATE_ADD")
            || f.fn_name.eq_ignore_ascii_case("DATE_SUB")
            || f.fn_name.eq_ignore_ascii_case("ADDDATE")
            || f.fn_name.eq_ignore_ascii_case("SUBDATE");
        if date_fn {
            if let [date, amount, Expr::TimeUnitExpr(u)] = f.args.as_slice() {
                let upper = f.fn_name.to_ascii_uppercase();
                if f.interval_op && (upper == "DATE_ADD" || upper == "DATE_SUB") {
                    let op = if upper == "DATE_ADD" { "+" } else { "-" };
                    // 日期操作数与 `+`/`-` 同级；数量表达式按完整 Expression
                    // 平铺渲染（显式 ParenthesesExpr 自带括号）。
                    return format!(
                        "{} {} INTERVAL {} {}",
                        expr_sql_at(date, PREC_ADD, false),
                        op,
                        expr_sql(amount),
                        time_unit_sql(&u.unit)
                    );
                }
                if (upper == "ADDDATE" || upper == "SUBDATE") && u.unit == super::ast::TimeUnit::Day {
                    return format!(
                        "{}({}, {})",
                        upper,
                        expr_sql(date),
                        expr_sql(amount)
                    );
                }
                return format!(
                    "{}({}, INTERVAL {} {})",
                    upper,
                    expr_sql(date),
                    expr_sql(amount),
                    time_unit_sql(&u.unit)
                );
            }
        }
    }
    let mut out = String::new();
    if !f.schema.is_empty() {
        out.push_str(&ident(&f.schema));
        out.push('.');
    }
    // 关键字函数名（`COALESCE`/`LEFT`/`RIGHT`）必须裸写：反引号形式会被
    // 再解析成普通标识符（`Tp` 从 Keyword 变 Generic），破坏 AST 同构。
    if f.tp == super::ast::FuncCallExprType::Keyword {
        out.push_str(&f.fn_name);
    } else {
        out.push_str(&ident(&f.fn_name));
    }
    out.push('(');
    for (i, arg) in f.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(arg));
    }
    out.push(')');
    out
}

/// `TimeUnit` → canonical 拼写（`INTERVAL … DAY`；`SQL_TSI_*` 同义拼写
/// 折叠为基础单位，与上游动作一致）。
fn time_unit_sql(u: &super::ast::TimeUnit) -> &'static str {
    match u {
        super::ast::TimeUnit::Microsecond => "MICROSECOND",
        super::ast::TimeUnit::Second => "SECOND",
        super::ast::TimeUnit::Minute => "MINUTE",
        super::ast::TimeUnit::Hour => "HOUR",
        super::ast::TimeUnit::Day => "DAY",
        super::ast::TimeUnit::Week => "WEEK",
        super::ast::TimeUnit::Month => "MONTH",
        super::ast::TimeUnit::Quarter => "QUARTER",
        super::ast::TimeUnit::Year => "YEAR",
        super::ast::TimeUnit::SecondMicrosecond => "SECOND_MICROSECOND",
        super::ast::TimeUnit::MinuteMicrosecond => "MINUTE_MICROSECOND",
        super::ast::TimeUnit::MinuteSecond => "MINUTE_SECOND",
        super::ast::TimeUnit::HourMicrosecond => "HOUR_MICROSECOND",
        super::ast::TimeUnit::HourSecond => "HOUR_SECOND",
        super::ast::TimeUnit::HourMinute => "HOUR_MINUTE",
        super::ast::TimeUnit::DayMicrosecond => "DAY_MICROSECOND",
        super::ast::TimeUnit::DaySecond => "DAY_SECOND",
        super::ast::TimeUnit::DayMinute => "DAY_MINUTE",
        super::ast::TimeUnit::DayHour => "DAY_HOUR",
        super::ast::TimeUnit::YearMonth => "YEAR_MONTH",
    }
}

/// `CaseExpr` → `CASE [value] WHEN e THEN r … [ELSE e] END`。
///
/// 简单 CASE（`value` 非空）与搜索 CASE（`value` 为空）共用节点；`WHEN`/`THEN`
/// 都是完整 `Expression`，直接复用优先级感知渲染（与语法一致：子表达式无需
/// 额外括号）。`when_clauses` 为空（解析不可产生）显式标记。
fn case_expr_sql(c: &super::ast::CaseExpr) -> String {
    if c.when_clauses.is_empty() {
        return "/* unsupported: CASE without WHEN */".to_string();
    }
    let mut out = String::from("CASE");
    if let Some(v) = &c.value {
        out.push(' ');
        out.push_str(&expr_sql(v));
    }
    for w in &c.when_clauses {
        out.push_str(" WHEN ");
        out.push_str(&expr_sql(&w.expr));
        out.push_str(" THEN ");
        out.push_str(&expr_sql(&w.result));
    }
    if let Some(e) = &c.else_clause {
        out.push_str(" ELSE ");
        out.push_str(&expr_sql(e));
    }
    out.push_str(" END");
    out
}

/// `FuncCastExpr` → `CAST(expr AS type)` / `CONVERT(expr, type)`。
fn func_cast_sql(c: &super::ast::FuncCastExpr) -> String {
    if c.explicit_charset && c.tp.charset.is_empty() {
        return "/* unsupported: CAST with explicit charset */".to_string();
    }
    match c.function_type {
        CastFunctionType::CastFunction => {
            format!("CAST({} AS {})", expr_sql(&c.expr), cast_type_sql(&c.tp))
        }
        CastFunctionType::CastConvertFunction => {
            format!("CONVERT({}, {})", expr_sql(&c.expr), cast_type_sql(&c.tp))
        }
        CastFunctionType::CastBinaryOperator => {
            format!("BINARY {}", expr_sql_at(&c.expr, PREC_NEG, false))
        }
    }
}

/// CAST/CONVERT 目标类型 → canonical 拼写。
///
/// 与 DDL 的 [`field_type_sql`] 不同：CAST 的 `CHAR`/`SIGNED`/`TIME` 等
/// 拼写由 CAST 语法决定，不能借用 DDL 类型名。未指定长度/小数位的形态
/// （`-1`）不输出参数；默认值与 `GetDefaultFieldLengthAndDecimalForCast`
/// 相同的形态（`DECIMAL(10, 0)` / `TIME(0)` 等）也不输出参数——两种拼写
/// 产生同一 `FieldType`，canonical 取更短者，再解析仍同构。
fn cast_type_sql(t: &FieldType) -> String {
    match t.tp {
        FieldTypeTp::Longlong => {
            if t.unsigned {
                "UNSIGNED".to_string()
            } else {
                "SIGNED".to_string()
            }
        }
        FieldTypeTp::VarString => {
            // `CAST(x AS CHAR)` / `CAST(x AS BINARY)`（同 TypeVarString）。
            let mut s = if t.binary && t.charset.is_empty() {
                "BINARY".to_string()
            } else {
                "CHAR".to_string()
            };
            if !t.charset.is_empty() {
                s.push_str(" CHARACTER SET ");
                s.push_str(&t.charset);
            }
            if t.binary && !t.charset.is_empty() {
                s.push_str(" BINARY");
            }
            if !t.collate.is_empty() {
                s.push_str(" COLLATE ");
                s.push_str(&t.collate);
            }
            s
        }
        FieldTypeTp::String => {
            let base = if t.binary && t.charset.is_empty() { "BINARY" } else { "CHAR" };
            let mut s = if t.flen == -1 {
                base.to_string()
            } else {
                format!("{base}({})", t.flen)
            };
            if !t.charset.is_empty() {
                s.push_str(" CHARACTER SET ");
                s.push_str(&t.charset);
            }
            if t.binary && !t.charset.is_empty() {
                s.push_str(" BINARY");
            }
            if !t.collate.is_empty() {
                s.push_str(" COLLATE ");
                s.push_str(&t.collate);
            }
            s
        }
        FieldTypeTp::Varchar => {
            let base = if t.binary && t.charset.is_empty() { "VARBINARY" } else { "VARCHAR" };
            if t.flen == -1 {
                base.to_string()
            } else {
                format!("{base}({})", t.flen)
            }
        }
        FieldTypeTp::Blob => {
            let base = if t.binary && t.charset.is_empty() { "BLOB" } else { "TEXT" };
            if t.flen == -1 {
                base.to_string()
            } else {
                format!("{base}({})", t.flen)
            }
        }
        FieldTypeTp::NewDecimal => {
            if t.flen == -1 {
                "DECIMAL".to_string()
            } else if t.flen == 10 && (t.decimal == 0 || t.decimal == -1) {
                "DECIMAL".to_string()
            } else if t.decimal == -1 {
                format!("DECIMAL({})", t.flen)
            } else {
                format!("DECIMAL({}, {})", t.flen, t.decimal)
            }
        }
        FieldTypeTp::Date => "DATE".to_string(),
        FieldTypeTp::Duration => {
            if t.decimal > 0 {
                format!("TIME({})", t.decimal)
            } else {
                "TIME".to_string()
            }
        }
        FieldTypeTp::Datetime => {
            if t.decimal > 0 {
                format!("DATETIME({})", t.decimal)
            } else {
                "DATETIME".to_string()
            }
        }
        FieldTypeTp::Timestamp => {
            if t.decimal > 0 {
                format!("TIMESTAMP({})", t.decimal)
            } else {
                "TIMESTAMP".to_string()
            }
        }
        FieldTypeTp::Year => "YEAR".to_string(),
        FieldTypeTp::Json => "JSON".to_string(),
        FieldTypeTp::Double => {
            // `DOUBLE` 与 `DOUBLE PRECISION` 同值（adapt 增补臂），canonical
            // 统一 `DOUBLE`；flen/decimal 是臂内写死的默认值，不输出参数。
            "DOUBLE".to_string()
        }
        FieldTypeTp::Float => {
            // `FLOAT`/`FLOAT(p)`：输入精度只影响 TypeFloat/TypeDouble 改判，
            // 不进入 AST，canonical 恒 `FLOAT`。
            "FLOAT".to_string()
        }
        // 解析不可产生（CAST 不接受整数/BLOB 族目标；BIT 在 CastType 显式
        // 拒绝）。
        FieldTypeTp::Tiny
        | FieldTypeTp::Short
        | FieldTypeTp::Int24
        | FieldTypeTp::Long
        | FieldTypeTp::TinyBlob
        | FieldTypeTp::MediumBlob
        | FieldTypeTp::LongBlob
        | FieldTypeTp::Enum
        | FieldTypeTp::Set
        | FieldTypeTp::Bit
        | FieldTypeTp::Vector
        | FieldTypeTp::Geometry
        | FieldTypeTp::Point
        | FieldTypeTp::LineString
        | FieldTypeTp::Polygon
        | FieldTypeTp::MultiPoint
        | FieldTypeTp::MultiLineString
        | FieldTypeTp::MultiPolygon
        | FieldTypeTp::GeometryCollection => "/* unsupported: CAST target type */".to_string(),
    }
}

/// `AggregateFuncExpr` → `NAME(args)`（`DISTINCT` 前缀按 AST 重建）。
///
/// `COUNT(*)` 在上游 AST 里与 `COUNT(1)` 同构（合成 `ValueExpr(1)`）；
/// canonical 统一重建为 `COUNT(*)`（两者字节长度相同的实参位置也相同，
/// 因此再解析 AST 仍同构，见 docs）。
fn aggregate_sql(a: &AggregateFuncExpr) -> String {
    // 本片解析只产生小写函数名；canonical 统一大写关键字。
    let name = a.f.to_ascii_uppercase();
    let is_count = a.f.eq_ignore_ascii_case("count");
    let core = if is_count
        && !a.distinct
        && a.args.len() == 1
        && matches!(
            &a.args[0],
            Expr::ValueExpr(ValueExpr { value: Value::Int(1), .. })
        )
    {
        // 上游 `COUNT(*)` 与 `COUNT(1)` 同构（合成 ValueExpr(1)），canonical
        // 统一输出 `COUNT(*)`。
        "COUNT(*)".to_string()
    } else if a.f.eq_ignore_ascii_case("group_concat") {
        group_concat_sql(a)
    } else {
        let args: Vec<String> = a.args.iter().map(expr_sql).collect();
        let distinct = if a.distinct { "DISTINCT " } else { "" };
        format!("{name}({distinct}{})", args.join(", "))
    };
    filter_sql(&core, a.filter.as_deref())
}

/// `GROUP_CONCAT` 的内部重建：上游把 `SEPARATOR` 的值作为**最后一个实参**
/// 存进 `Args`，聚合内 `ORDER BY` 存进 `order`。canonical 输出
/// `GROUP_CONCAT([DISTINCT ]expr, … [ORDER BY …] [SEPARATOR 'x'])`；
/// 缺省分隔符 `','` 省略 `SEPARATOR`（再解析仍合成同一 `ValueExpr`，
/// 其 `offset` 恒 0）。
fn group_concat_sql(a: &AggregateFuncExpr) -> String {
    match group_concat_core_sql(&a.args, a.distinct, a.order.as_ref()) {
        Some(s) => s,
        None => "/* unsupported: GROUP_CONCAT without arguments */".to_string(),
    }
}

/// 聚合/窗口共用的 `GROUP_CONCAT(...)` 核心渲染（`args` 末位是分隔符；
/// 缺省 `','` 省略 `SEPARATOR`；`order` 是聚合内 ORDER BY）。
fn group_concat_core_sql(
    args_all: &[Expr],
    distinct: bool,
    order: Option<&super::ast::OrderByClause>,
) -> Option<String> {
    if args_all.is_empty() {
        return None;
    }
    let (sep, body) = args_all.split_last().expect("non-empty arguments");
    let mut out = String::from("GROUP_CONCAT(");
    if distinct {
        out.push_str("DISTINCT ");
    }
    let args: Vec<String> = body.iter().map(expr_sql).collect();
    out.push_str(&args.join(", "));
    if let Some(ob) = order {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    let is_default_sep = matches!(
        sep,
        Expr::ValueExpr(ValueExpr { value: Value::Str(s), .. }) if s == ","
    );
    if !is_default_sep {
        out.push_str(" SEPARATOR ");
        out.push_str(&expr_sql(sep));
    }
    out.push(')');
    Some(out)
}

/// `FILTER (WHERE …)` 后缀（adapt 扩展；`None` 不输出）。
fn filter_sql(core: &str, filter: Option<&Expr>) -> String {
    match filter {
        Some(cond) => format!("{core} FILTER (WHERE {})", expr_sql(cond)),
        None => core.to_string(),
    }
}

/// `WindowFuncExpr` → `NAME(args…) [OVER spec] [FILTER (WHERE …)]`。
///
/// 上游窗口函数必然带 `OVER`；普通函数 `f(…) OVER …` 是 adapt 扩展，同样
/// 由本节点承载。`DISTINCT`/`IGNORE NULLS`/`FROM LAST` 按 AST 重建。
fn window_func_sql(w: &super::ast::WindowFuncExpr) -> String {
    let mut core = String::new();
    if w.name.eq_ignore_ascii_case("group_concat") {
        // 片 38：窗口 `GROUP_CONCAT(...) OVER (...)`；聚合内 ORDER BY 在
        // `w.order`，分隔符仍为 `args` 末位（与聚合形态共享重建）。
        match group_concat_core_sql(&w.args, w.distinct, w.order.as_ref()) {
            Some(s) => core.push_str(&s),
            None => core.push_str("/* unsupported: GROUP_CONCAT without arguments */"),
        }
    } else {
        core.push_str(&window_func_name_sql(&w.name));
        // 窗口聚合的 `COUNT(*)` 与普通聚合同构（上游合成 ValueExpr(1)），
        // canonical 统一输出 `COUNT(*)`。
        let is_count_star = w.name.eq_ignore_ascii_case("count")
            && !w.distinct
            && w.args.len() == 1
            && matches!(
                &w.args[0],
                Expr::ValueExpr(ValueExpr { value: Value::Int(1), .. })
            );
        if is_count_star {
            core.push_str("(*)");
        } else {
            core.push('(');
            if w.distinct {
                core.push_str("DISTINCT ");
            }
            let args: Vec<String> = w.args.iter().map(expr_sql).collect();
            core.push_str(&args.join(", "));
            core.push(')');
        }
    }
    // 修饰顺序镜像语法：`OptFromFirstLast` 在 `OptNullTreatment` 之前。
    if w.from_last {
        core.push_str(" FROM LAST");
    }
    if w.ignore_null {
        core.push_str(" IGNORE NULLS");
    }
    // `OVER` 规范：纯别名 `OVER w`；否则 `OVER ( details )`。
    core.push(' ');
    core.push_str(&window_spec_sql(&w.spec));
    filter_sql(&core, w.filter.as_deref())
}

/// 窗口函数的 canonical 函数名：
/// - 聚合窗口（`count/sum/min/max/avg` 与聚合/JOIN 剩余片的
///   `bit_and/bit_or/bit_xor/stddev_pop/stddev_samp/var_pop/var_samp`）
///   统一大写（与 [`aggregate_sql`] 一致，再解析仍得到小写 `f`）；
/// - 具名窗口函数（`ROW_NUMBER` 等）保留输入拼写（词法 token 大小写不敏感，
///   裸写即可，不反引号化）；
/// - 其它（adapt 扩展的普通函数 `f(…) OVER …`）按标识符规则渲染。
fn window_func_name_sql(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    match upper.as_str() {
        "COUNT" | "SUM" | "MIN" | "MAX" | "AVG" | "BIT_AND" | "BIT_OR" | "BIT_XOR"
        | "STDDEV_POP" | "STDDEV_SAMP" | "VAR_POP" | "VAR_SAMP" => upper,
        "ROW_NUMBER" | "RANK" | "DENSE_RANK" | "CUME_DIST" | "PERCENT_RANK" | "NTILE"
        | "LEAD" | "LAG" | "FIRST_VALUE" | "LAST_VALUE" | "NTH_VALUE" => name.to_string(),
        _ => ident(name),
    }
}

/// `WindowSpec` → `OVER w` 或 `OVER ( [ref] [PARTITION BY …] [ORDER BY …] [frame] )`。
///
/// 纯别名（`OnlyAlias`）不加括号；`WINDOW w AS (…)` 的定义体用
/// [`window_spec_body_sql`] 渲染（不含 `OVER`）。
fn window_spec_sql(s: &super::ast::WindowSpec) -> String {
    if s.only_alias {
        return format!("OVER {}", ident(&s.name));
    }
    format!("OVER ({})", window_spec_body_sql(s))
}

/// 窗口定义体：`AS ( … )` 内的部分（`WINDOW w AS (…)` 与 `OVER (…)` 共用）。
fn window_spec_body_sql(s: &super::ast::WindowSpec) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !s.ref_name.is_empty() {
        parts.push(ident(&s.ref_name));
    }
    if let Some(p) = &s.partition_by {
        if p.items.is_empty() {
            parts.push("/* unsupported: empty PARTITION BY */".to_string());
        } else {
            let items: Vec<String> = p.items.iter().map(by_item_sql).collect();
            parts.push(format!("PARTITION BY {}", items.join(", ")));
        }
    }
    if let Some(o) = &s.order_by {
        let body = order_by_sql(o);
        parts.push(format!("ORDER BY {body}"));
    }
    if let Some(f) = &s.frame {
        parts.push(frame_clause_sql(f));
    }
    parts.join(" ")
}

/// `WINDOW` 定义项：`name AS ( body )`。
fn window_definition_sql(s: &super::ast::WindowSpec) -> String {
    format!("{} AS ({})", ident(&s.name), window_spec_body_sql(s))
}

/// `FrameClause` → `ROWS|RANGE|GROUPS <extent>`。
fn frame_clause_sql(f: &super::ast::FrameClause) -> String {
    format!("{} {}", f.type_.sql(), frame_extent_sql(&f.extent))
}

/// `FrameExtent` → `start` 或 `BETWEEN start AND end`。
///
/// 单边界形态（`WindowFrameExtent: WindowFrameStart`）在上游把 `End` 置为
/// `CurrentRow`；因此 `end == CURRENT ROW` 时按单边界输出（再解析得到同一
/// AST），否则输出 `BETWEEN … AND …`。
fn frame_extent_sql(e: &super::ast::FrameExtent) -> String {
    let end_is_implicit = e.end.type_ == super::ast::FrameBoundType::CurrentRow
        && !e.end.unbounded
        && e.end.expr.is_none();
    if end_is_implicit {
        frame_bound_sql(&e.start)
    } else {
        format!(
            "BETWEEN {} AND {}",
            frame_bound_sql(&e.start),
            frame_bound_sql(&e.end)
        )
    }
}

fn frame_bound_sql(b: &super::ast::FrameBound) -> String {
    use super::ast::FrameBoundType;
    match b.type_ {
        FrameBoundType::CurrentRow => "CURRENT ROW".to_string(),
        FrameBoundType::Preceding => {
            if b.unbounded {
                "UNBOUNDED PRECEDING".to_string()
            } else {
                match (&b.expr, &b.unit) {
                    // 聚合/JOIN 剩余片：`INTERVAL <amount> <UNIT> PRECEDING`
                    // 边界；数量与日期算术同形，平铺渲染不加括号。
                    (Some(e), Some(u)) => {
                        format!(
                            "INTERVAL {} {} PRECEDING",
                            expr_sql(e),
                            time_unit_sql(u)
                        )
                    }
                    (Some(e), None) => format!("{} PRECEDING", expr_sql(e)),
                    (None, _) => "/* unsupported: PRECEDING without expr */".to_string(),
                }
            }
        }
        FrameBoundType::Following => {
            if b.unbounded {
                "UNBOUNDED FOLLOWING".to_string()
            } else {
                match (&b.expr, &b.unit) {
                    (Some(e), Some(u)) => {
                        format!(
                            "INTERVAL {} {} FOLLOWING",
                            expr_sql(e),
                            time_unit_sql(u)
                        )
                    }
                    (Some(e), None) => format!("{} FOLLOWING", expr_sql(e)),
                    (None, _) => "/* unsupported: FOLLOWING without expr */".to_string(),
                }
            }
        }
    }
}

/// `IsTruthExpr` → `expr IS [NOT] TRUE|FALSE`。
fn is_truth_sql(t: &super::ast::IsTruthExpr) -> String {
    let truth = match t.true_ {
        1 => "TRUE",
        0 => "FALSE",
        other => return format!("/* unsupported: IS truth value {other} */"),
    };
    format!("{} IS {}{truth}", expr_sql(&t.expr), not_kw(t.not))
}

/// 谓词可选项的 `NOT ` 前缀（`true` → `"NOT "`）。
fn not_kw(not: bool) -> &'static str {
    if not {
        "NOT "
    } else {
        ""
    }
}

/// 二元运算 AST 的运算符拼写；本片未产生的算子返回 `None`（上层显式标记）。
fn binary_op_sql(op: Op) -> Option<&'static str> {
    match op {
        Op::LogicAnd => Some("AND"),
        Op::LogicOr => Some("OR"),
        Op::Eq => Some("="),
        Op::Ne => Some("<>"),
        Op::Lt => Some("<"),
        Op::Le => Some("<="),
        Op::Gt => Some(">"),
        Op::Ge => Some(">="),
        Op::NullEq => Some("<=>"),
        Op::Plus => Some("+"),
        Op::Minus => Some("-"),
        Op::Mul => Some("*"),
        Op::Div => Some("/"),
        Op::IntDiv => Some("DIV"),
        Op::Mod => Some("%"),
        Op::Or => Some("|"),
        Op::And => Some("&"),
        Op::Xor => Some("^"),
        Op::LeftShift => Some("<<"),
        Op::RightShift => Some(">>"),
        Op::Not | Op::LogicXor | Op::BitNeg | Op::Not2 => None,
    }
}

fn column_name_sql(c: &ColumnName) -> String {
    let mut out = String::new();
    if !c.schema.is_empty() {
        out.push_str(&ident(&c.schema));
        out.push('.');
    }
    if !c.table.is_empty() {
        out.push_str(&ident(&c.table));
        out.push('.');
    }
    out.push_str(&ident(&c.name));
    out
}

/// `VariableExpr` → `@name` / `@@name` / `@@global.name` / `@@session.name`
/// （DDL 剩余片）。名字按标识符规则反引号化（`@select` 等）；系统变量名
/// 已由解析 Lower。
fn variable_expr_sql(v: &VariableExpr) -> String {
    let raw = if is_simple_ident(&v.name) {
        v.name.clone()
    } else {
        ident(&v.name)
    };
    let base = if v.is_system {
        let prefix = if v.is_global {
            "@@global."
        } else if v.explicit_scope {
            "@@session."
        } else {
            "@@"
        };
        format!("{prefix}{raw}")
    } else {
        format!("@{raw}")
    };
    if let Some(value) = &v.value {
        format!("{base} := {}", expr_sql(value))
    } else {
        base
    }
}

fn value_sql(v: &ValueExpr) -> String {
    match &v.value {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.clone(),
        Value::Decimal(d) => d.clone(),
        Value::Str(s) => quoted_string(s),
        Value::Bool(true) => "TRUE".to_string(),
        Value::Bool(false) => "FALSE".to_string(),
        Value::Null => "NULL".to_string(),
        // `ast.BinaryLiteral`：canonical 统一 `0x<digits>`（大写数字串，
        // `X'…'` 输入也归一到此拼写）；空值只能用 `X''`（`0x` 不可解析）。
        Value::Hex(digits) => {
            if digits.is_empty() {
                "X''".to_string()
            } else {
                format!("0x{digits}")
            }
        }
        Value::BigInt(digits) => digits.clone(),
        Value::Introduced { charset, value } => {
            let inner = match value.as_ref() {
                Value::Str(s) => quoted_string(s),
                Value::Hex(digits) => {
                    if digits.is_empty() {
                        "X''".to_string()
                    } else {
                        format!("0x{digits}")
                    }
                }
                other => format!("/* unsupported: introduced value {other:?} */"),
            };
            if matches!(value.as_ref(), Value::Str(_)) {
                format!("_{charset}{inner}")
            } else {
                format!("_{charset} {inner}")
            }
        }
    }
}

/// 字符串字面量：单引号 + 反斜杠转义（canonical，再解析同值）。
fn quoted_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{1a}' => out.push_str("\\Z"),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

/// 本词法器识别的关键字（与 `lexer::keyword_sym` 保持一致；聚合名与
/// `GROUP_CONCAT` 为上下文关键字，也一并反引号化以保持 canonical 稳定）。
const KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "AS", "TRUE", "FALSE", "NULL", "DUAL", "AND", "OR", "NOT",
    "DISTINCT", "IS", "LIKE", "IN", "BETWEEN", "ESCAPE", "ALL", "ORDER", "BY", "ASC", "DESC",
    "LIMIT", "OFFSET", "JOIN", "INNER", "LEFT", "RIGHT", "CROSS", "OUTER", "ON", "NATURAL",
    "USING", "STRAIGHT_JOIN", "FULL", "LATERAL", "GROUP", "HAVING", "WITH", "ROLLUP", "OVER",
    "COUNT", "SUM", "MIN", "MAX", "AVG", "GROUP_CONCAT", "UNION", "INTERSECT", "EXCEPT", "TABLE",
    "VALUES", "ROW", "INSERT", "INTO", "UPDATE", "SET", "DELETE", "REPLACE", "DUPLICATE", "KEY",
    "IGNORE", "QUICK", "LOW_PRIORITY", "HIGH_PRIORITY", "DELAYED", "VALUE", "DEFAULT",
    "PARTITION", "CASE", "WHEN", "THEN", "ELSE", "END", "CAST", "COALESCE", "FILTER",
    // 聚合/JOIN 剩余片：位聚合与方差族聚合名（与 COUNT/SUM/MIN/MAX/AVG 同为
    // 上下文关键字——仅紧跟 `(` 时成为 `builtin*` token，也一并反引号化以
    // 保持 canonical 稳定）。
    "BIT_AND", "BIT_OR", "BIT_XOR", "STDDEV_POP", "STDDEV_SAMP", "VAR_POP", "VAR_SAMP",
    "CONVERT", "CHAR", "SIGNED", "UNSIGNED", "DATE", "DATETIME", "TIME", "TIMESTAMP", "ARRAY",
    "CREATE", "DROP", "ALTER", "ADD", "COLUMN", "INDEX", "VIEW", "PRIMARY", "UNIQUE",
    "ENGINE", "INT", "INTEGER", "BIGINT", "VARCHAR", "TEXT", "BOOL", "BOOLEAN", "DECIMAL",
    "CONSTRAINT", "FOREIGN", "REFERENCES", "CHECK", "GENERATED", "ALWAYS", "AUTO_INCREMENT",
    "COMMENT", "CHARACTER", "CHARSET", "COLLATE",
    // 窗口/关键字函数片：命名窗口、帧单位/边界、具名窗口函数与 NULL 修饰。
    "WINDOW", "ROWS", "RANGE", "GROUPS", "CURRENT", "UNBOUNDED", "PRECEDING", "FOLLOWING",
    "UNKNOWN", "ROW_NUMBER", "RANK", "DENSE_RANK", "CUME_DIST", "PERCENT_RANK", "NTILE", "LEAD",
    "LAG", "FIRST_VALUE", "LAST_VALUE", "NTH_VALUE", "RESPECT", "NULLS", "FIRST", "LAST", "MOD",
    // DML/查询杂项片：`GROUP_CONCAT(… SEPARATOR '…')` 的保留字。
    "SEPARATOR",
    // 算术补全片：`DIV`/`INTERVAL` 与复合时间单位是保留字（裸写作列名需
    // 反引号才能再解析）；简单时间单位（`DAY`/`SECOND` 等）与 `SQL_TSI_*`
    // 是非保留字，裸写仍可再解析，不在此列。
    "DIV", "INTERVAL", "SECOND_MICROSECOND", "MINUTE_MICROSECOND", "MINUTE_SECOND",
    "HOUR_MICROSECOND", "HOUR_SECOND", "HOUR_MINUTE", "DAY_MICROSECOND", "DAY_SECOND",
    "DAY_MINUTE", "DAY_HOUR", "YEAR_MONTH",
    // DDL 剩余片：视图修饰、SET 作用域与 ALTER 族关键字（`GLOBAL`/`LOCAL`/
    // `SESSION`/`MODIFY`/`TEMPORARY`/`ALGORITHM` 等在上游是 UnReservedKeyword，
    // 但本片词法化后裸写需反引号以保持 canonical 稳定）。
    "ALGORITHM", "MERGE", "TEMPTABLE", "UNDEFINED", "DEFINER", "INVOKER", "SECURITY", "SQL",
    "GLOBAL", "LOCAL", "SESSION", "MODIFY", "CHANGE", "RENAME", "TEMPORARY", "NAMES", "TO",
    // 第十九片（DDL 余项）：外键/分区/表选项族新词法化关键字（上游多为
    // UnReservedKeyword，词法化后裸写需反引号以保持 canonical 稳定）。
    "MATCH", "RESTRICT", "CASCADE", "PARTIAL", "SIMPLE", "NO", "ACTION", "MAXVALUE", "LESS",
    "THAN", "PARTITIONS", "SUBPARTITION", "LINEAR", "LIST", "TRUNCATE", "REBUILD", "OPTIMIZE",
    "REPAIR", "EXCHANGE", "VALIDATION", "WITHOUT", "NO_WRITE_TO_BINLOG", "MAX_ROWS", "MIN_ROWS",
    "KEY_BLOCK_SIZE", "AVG_ROW_LENGTH", "ROW_FORMAT", "DYNAMIC", "FIXED", "COMPRESSED",
    "REDUNDANT", "COMPACT", "FORCE", "VIRTUAL", "STORED", "COLUMNS",
    // 片 38：LONG/OPTION 是保留字（裸列名需反引号）；CASCADED 是
    // UnReservedKeyword，词法化后统一反引号化以保持 canonical 稳定。
    "LONG", "OPTION", "CASCADED",
    // 片 39：诊断/元语句族（EXPLAIN/DESCRIBE/SHOW）词法化的关键字。
    // 多为 UnReservedKeyword，但词法化后统一反引号化以保持 canonical 稳定。
    "SHOW", "EXPLAIN", "DESCRIBE", "ANALYZE", "FORMAT", "CONNECTION",
    "DATABASE", "DATABASES", "SCHEMA", "SCHEMAS", "CURRENT_USER", "FOR",
    "GRANTS", "PRIVILEGES", "COLLATION", "ENGINES", "TABLES", "OPEN", "STATUS",
    "INDEXES", "KEYS", "FIELDS", "WARNINGS", "ERRORS", "VARIABLES", "TRIGGERS",
    "PROCEDURE", "FUNCTION", "EVENTS", "PLUGINS", "PROFILES", "PROFILE", "CPU",
    "MEMORY", "BLOCK", "IO", "CONTEXT", "SWITCHES", "PAGE", "FAULTS", "IPC",
    "SWAPS", "SOURCE", "REPLICA", "LOG", "USER", "EXTENDED", "PROCESSLIST", "QUERY",
    "AGAINST", "LANGUAGE", "EXPANSION", "MODE",
    // 片 40：utility / 管理 / 事务语句族词法化关键字（统一反引号化以保持
    // canonical 稳定；非保留字裸写仍由语法 Identifier 接受）。
    "PREPARE", "EXECUTE", "DEALLOCATE", "FLUSH", "USE", "CALL", "DO", "LOAD",
    "GRANT", "LOCK", "UNLOCK", "START", "ROLLBACK", "BEGIN", "COMMIT", "SAVEPOINT",
    "RELEASE", "WORK", "CHAIN", "NO", "READ", "WRITE", "ONLY", "CONSISTENT",
    "SNAPSHOT", "CAUSAL", "CONSISTENCY", "PESSIMISTIC", "OPTIMISTIC",
    "TRANSACTION", "HOSTS", "LOGS", "RELAY", "EXPORT", "CHANNEL", "TIDB",
    "OPTIMIZER_COSTS", "USER_RESOURCES", "CLIENT_ERRORS_SUMMARY", "HISTOGRAM",
    "BUCKETS", "TOPN", "CMSKETCH", "DEPTH", "WIDTH", "SAMPLES", "SAMPLERATE",
    "PREDICATE", "INCREMENTAL", "USAGE", "RELOAD", "FILE", "SUPER", "PROCESS",
    "SHUTDOWN", "EVENT", "TRIGGER", "PROXY", "REPLICATION", "SLAVE", "CLIENT",
    "CONFIG", "ROUTINE", "ROLE", "IDENTIFIED", "PASSWORD", "REQUIRE", "NONE",
    "SSL", "X509", "ISSUER", "SUBJECT", "CIPHER", "SAN", "TOKEN_ISSUER",
    "MAX_QUERIES_PER_HOUR", "MAX_UPDATES_PER_HOUR", "MAX_CONNECTIONS_PER_HOUR",
    "MAX_USER_CONNECTIONS", "TABLESPACE", "DATA", "INFILE", "LINES", "TERMINATED",
    "ENCLOSED", "ESCAPED", "STARTING", "DEFINED", "OPTIONALLY", "FAST", "CHANGED",
    "UPGRADE", "MEDIUM",
    // 片 41：字符集 introducer / SELECT 选项 / 临时表·FULLTEXT·可见性 /
    // 锁子句 / 空间类型 / routine·trigger / 日期时间·隔离级别关键字。
    "SQL_CALC_FOUND_ROWS", "SQL_SMALL_RESULT", "SQL_BIG_RESULT", "SQL_BUFFER_RESULT",
    "OUTFILE", "FULLTEXT", "ENABLE", "DISABLE", "INVISIBLE", "VISIBLE", "SHARE",
    "NOWAIT", "SKIP", "LOCKED", "POINT", "GEOMETRY", "LINESTRING", "POLYGON",
    "MULTIPOINT", "MULTILINESTRING", "MULTIPOLYGON", "GEOMETRYCOLLECTION",
    "RETURN", "RETURNS", "BEFORE", "EACH", "DUMPFILE", "CURRENT_TIMESTAMP",
    "CURRENT_DATE", "CURRENT_TIME", "CURRENT_ROLE", "LOCALTIME", "LOCALTIMESTAMP",
    "ISOLATION", "LEVEL", "REPEATABLE", "SERIALIZABLE", "COMMITTED", "UNCOMMITTED",
    "WAIT",
];

/// 标识符：可安全裸写才裸写，否则反引号包裹。
fn ident(name: &str) -> String {
    if is_simple_ident(name) {
        let upper = name.to_ascii_uppercase();
        if !KEYWORDS.contains(&upper.as_str()) {
            return name.to_string();
        }
    }
    format!("`{}`", name.replace('`', "``"))
}

fn is_simple_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}
