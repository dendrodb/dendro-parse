//! PP10b 第十九片 golden：查询面杂项大补全（SELECT 语法收官）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - 函数表（`RangeFunction`）：`FROM f()` / `FROM f() AS t(a)` /
//!   `FROM f() WITH ORDINALITY` / `ROWS FROM (f(), g())`（含逐函数
//!   `AS (c type, …)` 列定义表）与 `LATERAL` 前缀；`functions` 元素是
//!   上游 `(funcexpr, coldeflist)` 二元 List 的镜像 `Node::List`；
//! - `LATERAL (subquery) alias` → `RangeSubselect { lateral: true }`；
//! - 别名列名表：`AS x(a, b)` / `x(a, b)` → `Alias.colnames`
//!   （`Node::String` 列表，上游 List of String 同形）；
//! - `TABLE t` → 上游合成目标列：`ColumnRef{[A_Star], location=-1}` +
//!   `ResTarget{location=-1}`；`ORDER BY/LIMIT/FOR UPDATE` 经
//!   `select_no_parens` 挂在同一 `SelectStmt`（unparse 以 location=-1
//!   哨兵还原 `TABLE` 书写形态）；
//! - 锁定子句：`FOR UPDATE|NO KEY UPDATE|SHARE|KEY SHARE [OF r1, r2]
//!   [NOWAIT|SKIP LOCKED]` → `LockingClause`（`LCS_*` 1..4、
//!   `LockWait{Block,Skip,Error}` 0..2 与上游枚举数值一致）；
//!   `FOR READ ONLY` 上游即 NIL（无 AST 痕迹）；多 `FOR UPDATE` 报
//!   `multiple FOR UPDATE clauses not allowed`（上游同文案）；
//! - `SELECT … INTO [TEMP|UNLOGGED|TABLE] newtbl` →
//!   `SelectStmt.intoClause`（`IntoClause{rel, …}`，relpersistence
//!   `'p'/'t'/'u'`）；
//! - 分组集族：`GROUP BY ()` / `ROLLUP(…)` / `CUBE(…)` /
//!   `GROUPING SETS(…)` → `GroupingSet`（`makeGroupingSet`，content 元素
//!   可为表达式或内层 `GroupingSet`）+ `GROUPING(…)` → `GroupingFunc`
//!   （解析期只填 args/location）；
//! - `ORDER BY expr USING <op>` → `SortBy{sortby_dir: Using, useOp,
//!   location=@3}`；`OPERATOR (schema.op)` 是限定名列表（unparse 还原
//!   `OPERATOR (a.b)`，单段还原为裸运算符）；
//! - `LIMIT #,#` 上游已禁用（bjm 2002-02-18），保持同一文案/锚点的显式拒绝。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；非 canonical 输入（`INTO TABLE t`、`TEMPORARY`、裸列别名表等）
//! 单独断言 canonical 文本。

use dendro_parse::pg::ast::{
    Alias, GroupingFunc, GroupingSet, GroupingSetKind, LockClauseStrength, LockWaitPolicy,
    LockingClause, Node, ParseTree, RangeFunction, RangeSubselect, SelectStmt, SortBy, SortByDir,
    SortByNulls,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    match raw.stmt.as_ref() {
        Node::SelectStmt(sel) => sel,
        other => panic!("expected SelectStmt, got {:?}", other),
    }
}

fn as_range_function(node: &Node) -> &RangeFunction {
    let Node::RangeFunction(rf) = node else {
        panic!("expected RangeFunction, got {node:?}");
    };
    rf
}

fn as_range_subselect(node: &Node) -> &RangeSubselect {
    let Node::RangeSubselect(rs) = node else {
        panic!("expected RangeSubselect, got {node:?}");
    };
    rs
}

fn as_locking_clause(node: &Node) -> &LockingClause {
    let Node::LockingClause(l) = node else {
        panic!("expected LockingClause, got {node:?}");
    };
    l
}

fn as_grouping_set(node: &Node) -> &GroupingSet {
    let Node::GroupingSet(g) = node else {
        panic!("expected GroupingSet, got {node:?}");
    };
    g
}

fn as_grouping_func(node: &Node) -> &GroupingFunc {
    let Node::GroupingFunc(g) = node else {
        panic!("expected GroupingFunc, got {node:?}");
    };
    g
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

/// canonical 输入的完整口径：`parse -> unparse` 与输入逐字节一致，且
/// `parse -> unparse -> parse` 的 AST（含字节位置）同构、第二次 unparse
/// 不动点。
fn assert_canonical_roundtrip(sql: &str) -> ParseTree {
    let tree = reparse_ok(sql);
    let sql1 = unparse(&tree);
    assert_eq!(sql1, sql, "unparse should be canonical for {sql:?}");
    let tree2 = reparse_ok(&sql1);
    assert_eq!(tree2, tree, "parse->unparse->parse AST drift for {sql:?}");
    assert_eq!(unparse(&tree2), sql1, "unparse not idempotent for {sql:?}");
    tree
}

fn from_item(sel: &SelectStmt, i: usize) -> &Node {
    &sel.from_clause[i]
}

// ------------------------------------------------------- 函数表（RangeFunction）

#[test]
fn plain_function_table_roundtrip() {
    let tree = assert_canonical_roundtrip("SELECT * FROM f()");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(!rf.lateral);
    assert!(!rf.ordinality);
    assert!(!rf.is_rowsfrom);
    assert_eq!(rf.functions.len(), 1);
    assert!(rf.alias.is_none());
    assert!(rf.coldeflist.is_empty());
    // functions 元素 = (funcexpr, NIL) 对。
    let Node::List(pair) = &rf.functions[0] else {
        panic!("expected function pair List");
    };
    assert_eq!(pair.len(), 2);
    assert!(matches!(&pair[0], Node::FuncCall(_)));
    let Node::List(coldefs) = &pair[1] else {
        panic!("expected coldeflist List");
    };
    assert!(coldefs.is_empty());
}

#[test]
fn function_table_with_alias_and_coldeflist() {
    let tree = assert_canonical_roundtrip("SELECT * FROM f() AS t (a INTEGER, b TEXT)");
    let rf = as_range_function(from_item(select(&tree), 0));
    let Alias {
        aliasname,
        colnames,
    } = rf.alias.as_ref().expect("alias should be set");
    assert_eq!(aliasname, "t");
    assert!(colnames.is_empty());
    assert_eq!(rf.coldeflist.len(), 2);
    let Node::ColumnDef(cd0) = &rf.coldeflist[0] else {
        panic!("expected ColumnDef coldeflist[0]");
    };
    assert_eq!(cd0.colname, "a");
    assert_eq!(cd0.location, 24); // 列名起点
    assert!(cd0.is_local);
    let Node::ColumnDef(cd1) = &rf.coldeflist[1] else {
        panic!("expected ColumnDef coldeflist[1]");
    };
    assert_eq!(cd1.colname, "b");
}

#[test]
fn function_table_coldeflist_without_alias_name() {
    let tree = assert_canonical_roundtrip("SELECT * FROM f() AS (a INTEGER, b TEXT)");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.alias.is_none());
    assert_eq!(rf.coldeflist.len(), 2);
}

#[test]
fn function_table_with_ordinality_and_alias() {
    let tree = assert_canonical_roundtrip("SELECT * FROM f() WITH ORDINALITY AS t");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.ordinality);
    assert!(rf.alias.as_ref().expect("alias").aliasname == "t");
}

#[test]
fn rows_from_plain() {
    let tree = assert_canonical_roundtrip("SELECT * FROM ROWS FROM (f(), g())");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.is_rowsfrom);
    assert_eq!(rf.functions.len(), 2);
    assert!(rf.alias.is_none());
    assert!(rf.coldeflist.is_empty());
}

#[test]
fn rows_from_with_per_function_coldeflists() {
    let tree =
        assert_canonical_roundtrip("SELECT * FROM ROWS FROM (f() AS (a INTEGER), g() AS (x TEXT))");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.is_rowsfrom);
    assert_eq!(rf.functions.len(), 2);
    for item in &rf.functions {
        let Node::List(pair) = item else {
            panic!("expected function pair List");
        };
        let Node::List(coldefs) = &pair[1] else {
            panic!("expected per-function coldeflist");
        };
        assert_eq!(coldefs.len(), 1);
        assert!(matches!(&coldefs[0], Node::ColumnDef(_)));
    }
}

#[test]
fn rows_from_with_ordinality() {
    let tree = assert_canonical_roundtrip("SELECT * FROM ROWS FROM (f()) WITH ORDINALITY");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.is_rowsfrom);
    assert!(rf.ordinality);
}

// ------------------------------------------------------- LATERAL

#[test]
fn lateral_subquery_roundtrip() {
    let tree = assert_canonical_roundtrip("SELECT * FROM LATERAL (SELECT 1) AS x");
    let sub = as_range_subselect(from_item(select(&tree), 0));
    assert!(sub.lateral);
    assert_eq!(sub.location, 14); // LATERAL 起点
    let Alias { aliasname, .. } = sub.alias.as_ref().expect("alias");
    assert_eq!(aliasname, "x");
}

#[test]
fn lateral_function_table_roundtrip() {
    let tree = assert_canonical_roundtrip("SELECT * FROM LATERAL f() AS t");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.lateral);
    assert!(!rf.is_rowsfrom);
    assert!(rf.alias.as_ref().expect("alias").aliasname == "t");
}

#[test]
fn lateral_rows_from_roundtrip() {
    let tree = assert_canonical_roundtrip("SELECT * FROM LATERAL ROWS FROM (f()) AS t");
    let rf = as_range_function(from_item(select(&tree), 0));
    assert!(rf.lateral);
    assert!(rf.is_rowsfrom);
}

#[test]
fn lateral_as_join_operand() {
    let tree =
        assert_canonical_roundtrip("SELECT * FROM t JOIN LATERAL (SELECT 1) AS x ON TRUE");
    let Node::JoinExpr(j) = from_item(select(&tree), 0) else {
        panic!("expected JoinExpr");
    };
    let sub = as_range_subselect(&j.rarg);
    assert!(sub.lateral);
}

#[test]
fn plain_subquery_with_column_alias_list() {
    // FROM 子查询也接受列别名表（alias_clause 全族，第十九片）。
    let tree = assert_canonical_roundtrip("SELECT * FROM (SELECT 1) AS x (a, b)");
    let sub = as_range_subselect(from_item(select(&tree), 0));
    let Alias { aliasname, colnames } = sub.alias.as_ref().expect("alias");
    assert_eq!(aliasname, "x");
    assert_eq!(
        colnames,
        &vec![Node::String("a".to_string()), Node::String("b".to_string())]
    );
}

#[test]
fn relation_with_column_alias_list() {
    let tree = assert_canonical_roundtrip("SELECT * FROM t AS x (a, b)");
    let Node::RangeVar(rv) = from_item(select(&tree), 0) else {
        panic!("expected RangeVar");
    };
    let Alias { aliasname, colnames } = rv.alias.as_ref().expect("alias");
    assert_eq!(aliasname, "x");
    assert_eq!(colnames.len(), 2);
}

// ------------------------------------------------------- TABLE 语句

#[test]
fn table_statement_synthetic_target() {
    let tree = assert_canonical_roundtrip("TABLE t");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 1);
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert!(rt.name.is_none());
    assert_eq!(rt.location, -1);
    let Node::ColumnRef(cr) = rt.val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(cr.fields, vec![Node::AStar]);
    assert_eq!(cr.location, -1);
    let Node::RangeVar(rv) = from_item(sel, 0) else {
        panic!("expected RangeVar");
    };
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.location, 6);
}

#[test]
fn table_statement_with_qualified_relation_and_tail() {
    let tree = assert_canonical_roundtrip("TABLE public.t ORDER BY 1 LIMIT 2");
    let sel = select(&tree);
    let Node::RangeVar(rv) = from_item(sel, 0) else {
        panic!("expected RangeVar");
    };
    assert_eq!(rv.schemaname.as_deref(), Some("public"));
    assert_eq!(sel.sort_clause.len(), 1);
    assert!(!sel.limit_count.is_empty());
}

#[test]
fn table_statement_in_set_operation() {
    let tree = assert_canonical_roundtrip("SELECT 1 UNION TABLE t");
    let sel = select(&tree);
    assert_eq!(sel.op, dendro_parse::pg::ast::SetOperation::Union);
    let right = sel.rarg.as_deref().expect("rarg");
    assert!(right.from_clause.len() == 1);
}

// ------------------------------------------------------- 锁定子句

#[test]
fn locking_clause_family() {
    // 四种 strength × 三种 waitPolicy 的代表性组合。
    let cases = [
        ("SELECT 1 FROM t FOR UPDATE", LockClauseStrength::ForUpdate, LockWaitPolicy::Block),
        ("SELECT 1 FROM t FOR NO KEY UPDATE", LockClauseStrength::ForNoKeyUpdate, LockWaitPolicy::Block),
        ("SELECT 1 FROM t FOR SHARE", LockClauseStrength::ForShare, LockWaitPolicy::Block),
        ("SELECT 1 FROM t FOR KEY SHARE", LockClauseStrength::ForKeyShare, LockWaitPolicy::Block),
        ("SELECT 1 FROM t FOR UPDATE NOWAIT", LockClauseStrength::ForUpdate, LockWaitPolicy::Error),
        ("SELECT 1 FROM t FOR SHARE SKIP LOCKED", LockClauseStrength::ForShare, LockWaitPolicy::Skip),
    ];
    for (sql, strength, wait) in cases {
        let tree = assert_canonical_roundtrip(sql);
        let sel = select(&tree);
        assert_eq!(sel.locking_clause.len(), 1, "{sql}");
        let lock = as_locking_clause(&sel.locking_clause[0]);
        assert_eq!(lock.strength, strength, "{sql}");
        assert_eq!(lock.wait_policy, wait, "{sql}");
        assert!(lock.locked_rels.is_empty(), "{sql}");
    }
}

#[test]
fn locking_clause_of_list() {
    let tree = assert_canonical_roundtrip("SELECT 1 FROM t FOR UPDATE OF t, u NOWAIT");
    let sel = select(&tree);
    let lock = as_locking_clause(&sel.locking_clause[0]);
    assert_eq!(lock.strength, LockClauseStrength::ForUpdate);
    assert_eq!(lock.wait_policy, LockWaitPolicy::Error);
    assert_eq!(lock.locked_rels.len(), 2);
    let Node::RangeVar(rv) = &lock.locked_rels[0] else {
        panic!("expected RangeVar in lockedRels");
    };
    assert_eq!(rv.relname, "t");
}

#[test]
fn locking_clause_with_order_and_limit() {
    // 锁定子句在 ORDER BY/LIMIT 之后（select_no_parens 挂载，AST 不记录书写
    // 顺序；canonical 渲染顺序 = ORDER BY → LIMIT/OFFSET → FOR …）。
    let tree =
        assert_canonical_roundtrip("SELECT 1 FROM t ORDER BY 1 LIMIT 3 FOR UPDATE");
    let sel = select(&tree);
    assert_eq!(sel.sort_clause.len(), 1);
    assert_eq!(sel.locking_clause.len(), 1);
    assert!(!sel.limit_count.is_empty());
    // 另一种书写顺序（FOR UPDATE 在 LIMIT 前）解析出同一子句集合
    // （位置不同，单独断言 canonical 文本）。
    let tree2 = reparse_ok("SELECT 1 FROM t ORDER BY 1 FOR UPDATE LIMIT 3");
    assert_eq!(unparse(&tree2), "SELECT 1 FROM t ORDER BY 1 LIMIT 3 FOR UPDATE");
}

#[test]
fn locking_clause_on_setop() {
    let tree = assert_canonical_roundtrip("SELECT 1 UNION SELECT 2 FOR UPDATE");
    let sel = select(&tree);
    assert_eq!(sel.op, dendro_parse::pg::ast::SetOperation::Union);
    assert_eq!(sel.locking_clause.len(), 1);
}

#[test]
fn for_read_only_produces_no_ast() {
    // `FOR READ ONLY` 上游即 NIL：正常接受且不产生 AST 字段，canonical 化掉。
    let tree = reparse_ok("SELECT 1 FROM t FOR READ ONLY");
    let sel = select(&tree);
    assert!(sel.locking_clause.is_empty());
    assert_eq!(unparse(&tree), "SELECT 1 FROM t");
    let tree2 = reparse_ok("SELECT 1 FROM t");
    assert_eq!(tree2, tree);
}

#[test]
fn consecutive_locking_items_merge_into_one_list() {
    // `for_locking_items: for_locking_items for_locking_item`：多个 FOR 子句
    // 归并为同一 `for_locking_clause` 列表（一个 insertSelectOptions 调用），
    // `multiple FOR UPDATE clauses not allowed` 的防御检查因此不可达（上游同）。
    let tree = assert_canonical_roundtrip("SELECT 1 FROM t FOR UPDATE FOR SHARE");
    let sel = select(&tree);
    assert_eq!(sel.locking_clause.len(), 2);
    assert_eq!(as_locking_clause(&sel.locking_clause[0]).strength, LockClauseStrength::ForUpdate);
    assert_eq!(as_locking_clause(&sel.locking_clause[1]).strength, LockClauseStrength::ForShare);
}

// ------------------------------------------------------- SELECT INTO

#[test]
fn select_into_plain() {
    let tree = assert_canonical_roundtrip("SELECT 1 INTO t");
    let sel = select(&tree);
    let Node::IntoClause(into) = sel.into_clause.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relname, "t");
    assert_eq!(into.rel.relpersistence, 'p');
    assert_eq!(into.rel.location, 14);
    assert!(into.col_names.is_empty());
    assert!(into.skip_data == false);
}

#[test]
fn select_into_temp_and_unlogged() {
    let tree = assert_canonical_roundtrip("SELECT 1 INTO TEMP t");
    let sel = select(&tree);
    let Node::IntoClause(into) = sel.into_clause.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relpersistence, 't');

    let tree = assert_canonical_roundtrip("SELECT * INTO UNLOGGED t FROM u");
    let sel = select(&tree);
    let Node::IntoClause(into) = sel.into_clause.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relpersistence, 'u');
    assert_eq!(sel.from_clause.len(), 1);
}

#[test]
fn select_into_table_keyword_is_non_canonical() {
    // `INTO TABLE t` 与 `INTO t` 的 AST 同形（RELPERSISTENCE_PERMANENT），
    // canonical 化为 `INTO t`；位置随之改变，单独断言 canonical 文本。
    let tree = reparse_ok("SELECT * INTO TABLE t FROM u");
    let sql1 = unparse(&tree);
    assert_eq!(sql1, "SELECT * INTO t FROM u");
    let tree2 = reparse_ok(&sql1);
    assert_eq!(unparse(&tree2), sql1);
}

#[test]
fn select_into_temporary_spelling_is_non_canonical() {
    let tree = reparse_ok("SELECT 1 INTO TEMPORARY t");
    assert_eq!(unparse(&tree), "SELECT 1 INTO TEMP t");
}

#[test]
fn select_into_local_temp() {
    // LOCAL TEMP：上游无告警，直译为 't'。
    let tree = reparse_ok("SELECT 1 INTO LOCAL TEMP t");
    assert_eq!(unparse(&tree), "SELECT 1 INTO TEMP t");
}

#[test]
fn select_into_global_temp_dropped_warning() {
    // GLOBAL TEMP：上游 ereport(WARNING) 不进 AST；本镜像无 warning 通道，
    // 接受且 AST 与 TEMP 相同（受控偏差，见账本 §4.18）。
    let tree = reparse_ok("SELECT 1 INTO GLOBAL TEMP t");
    assert_eq!(unparse(&tree), "SELECT 1 INTO TEMP t");
}

#[test]
fn select_into_with_group_order() {
    let tree = assert_canonical_roundtrip(
        "SELECT a, count(*) INTO t FROM u GROUP BY a HAVING count(*) > 1 ORDER BY a LIMIT 2",
    );
    let sel = select(&tree);
    let Node::IntoClause(into) = sel.into_clause.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relname, "t");
    assert_eq!(sel.group_clause.len(), 1);
    assert_eq!(sel.sort_clause.len(), 1);
}

// ------------------------------------------------------- 分组集族

#[test]
fn group_by_empty_grouping_set() {
    let tree = assert_canonical_roundtrip("SELECT a FROM t GROUP BY ()");
    let sel = select(&tree);
    assert_eq!(sel.group_clause.len(), 1);
    let g = as_grouping_set(&sel.group_clause[0]);
    assert_eq!(g.kind, GroupingSetKind::Empty);
    assert!(g.content.is_empty());
    assert_eq!(g.location, 25); // `(` 起点
}

#[test]
fn group_by_rollup_and_cube() {
    let tree = assert_canonical_roundtrip("SELECT a FROM t GROUP BY ROLLUP(a, b)");
    let g = as_grouping_set(&select(&tree).group_clause[0]);
    assert_eq!(g.kind, GroupingSetKind::Rollup);
    assert_eq!(g.content.len(), 2);
    assert_eq!(g.location, 25); // ROLLUP 起点

    let tree = assert_canonical_roundtrip("SELECT a FROM t GROUP BY CUBE(a, b)");
    let g = as_grouping_set(&select(&tree).group_clause[0]);
    assert_eq!(g.kind, GroupingSetKind::Cube);
}

#[test]
fn group_by_grouping_sets_mixed() {
    let tree =
        assert_canonical_roundtrip("SELECT a FROM t GROUP BY GROUPING SETS(a, (a, b), ())");
    let g = as_grouping_set(&select(&tree).group_clause[0]);
    assert_eq!(g.kind, GroupingSetKind::Sets);
    assert_eq!(g.content.len(), 3);
    // 元素 2 是空分组集（内层 GroupingSet）。
    assert!(matches!(&g.content[2], Node::GroupingSet(_)));
    // 元素 1 是隐式行 (a, b)。
    assert!(matches!(&g.content[1], Node::RowExpr(_)));
}

#[test]
fn group_by_mixed_expr_and_rollup() {
    let tree = assert_canonical_roundtrip("SELECT a FROM t GROUP BY a, ROLLUP(b)");
    let sel = select(&tree);
    assert_eq!(sel.group_clause.len(), 2);
    assert!(matches!(&sel.group_clause[0], Node::ColumnRef(_)));
    assert!(matches!(&sel.group_clause[1], Node::GroupingSet(_)));
}

#[test]
fn grouping_func() {
    let tree = assert_canonical_roundtrip("SELECT GROUPING(a) FROM t GROUP BY a");
    let sel = select(&tree);
    // GROUPING(a) 经 ResTarget 包裹。
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert!(matches!(rt.val.as_ref(), Node::GroupingFunc(_)));
}

#[test]
fn grouping_func_ast_fields() {
    let tree = reparse_ok("SELECT GROUPING(a) FROM t GROUP BY a");
    let sel = select(&tree);
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget");
    };
    let g = as_grouping_func(&rt.val);
    assert_eq!(g.args.len(), 1);
    assert!(g.refs.is_empty()); // 分析阶段填充（上游同）
    assert!(g.coltypes.is_empty());
    assert_eq!(g.location, 7); // GROUPING 关键字起点
}

#[test]
fn group_by_distinct_still_works() {
    let tree = assert_canonical_roundtrip("SELECT a FROM t GROUP BY DISTINCT a");
    assert!(select(&tree).group_distinct);
}

// ------------------------------------------------------- ORDER BY USING

#[test]
fn order_by_using_operator() {
    let tree = assert_canonical_roundtrip("SELECT 1 ORDER BY 1 USING <");
    let sel = select(&tree);
    let Node::SortBy(sb) = &sel.sort_clause[0] else {
        panic!("expected SortBy");
    };
    assert_eq!(sb.sortby_dir, SortByDir::Using);
    assert_eq!(
        sb.use_op,
        vec![Node::String("<".to_string())]
    );
    assert_eq!(sb.location, 26); // `<` 起点
    assert_eq!(sb.sortby_nulls, SortByNulls::Default);
}

#[test]
fn order_by_using_mathop_and_nulls() {
    let tree = assert_canonical_roundtrip("SELECT a FROM t ORDER BY a USING >= NULLS LAST");
    let sel = select(&tree);
    let Node::SortBy(sb) = &sel.sort_clause[0] else {
        panic!("expected SortBy");
    };
    assert_eq!(sb.use_op, vec![Node::String(">=".to_string())]);
    assert_eq!(sb.sortby_nulls, SortByNulls::Last);
}

#[test]
fn order_by_using_qualified_operator() {
    let tree =
        assert_canonical_roundtrip("SELECT a FROM t ORDER BY a USING OPERATOR (public.>)");
    let sel = select(&tree);
    let Node::SortBy(sb) = &sel.sort_clause[0] else {
        panic!("expected SortBy");
    };
    assert_eq!(
        sb.use_op,
        vec![Node::String("public".to_string()), Node::String(">".to_string())]
    );
    assert_eq!(sb.location, 33); // OPERATOR 起点
}

#[test]
fn order_by_using_qualified_operator_canonicalization() {
    // 单段 OPERATOR (op) 与裸运算符 AST 同形，canonical 取裸运算符。
    let tree = reparse_ok("SELECT a FROM t ORDER BY a USING OPERATOR (>)");
    assert_eq!(unparse(&tree), "SELECT a FROM t ORDER BY a USING >");
}

// ------------------------------------------------------- 仍显式拒绝

#[test]
fn kept_rejects() {
    // LIMIT #,#：上游已禁用（bjm 2002-02-18），文案/锚点与上游一致。
    let (msg, start, _) = syntax_error("SELECT 1 LIMIT 1, 2");
    assert_eq!(msg, "LIMIT #,# syntax is not supported");
    assert_eq!(start, 9);

    // TABLESAMPLE / XMLTABLE / XMLTABLE + LATERAL：函数表之外仍拒绝。
    let (msg, start, _) = syntax_error("SELECT * FROM t TABLESAMPLE system (1)");
    assert_eq!(msg, "TABLESAMPLE in FROM is not supported");
    assert_eq!(start, 14);

    let (msg, start, _) = syntax_error("SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)");
    assert_eq!(msg, "XMLTABLE in FROM is not supported");
    assert_eq!(start, 14);

    let (msg, _, _) =
        syntax_error("SELECT * FROM LATERAL XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)");
    assert_eq!(msg, "LATERAL XMLTABLE in FROM is not supported");

    // 列定义表的 COLLATE 走 opt_collate_clause 的既有拒绝（文案面向
    // ALTER COLUMN TYPE，属共享规则的既有口径）。
    let (msg, _, _) = syntax_error("SELECT * FROM f() AS (a INTEGER COLLATE \"C\")");
    assert_eq!(msg, "ALTER COLUMN TYPE COLLATE is not supported");
}

#[test]
fn negative_spans() {
    // `LATERAL` 后缺子查询：锚在 LATERAL。
    let (msg, start, end) = syntax_error("SELECT * FROM LATERAL");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 21));

    // ROWS FROM 缺右括号：锚在最后 token（`f()` 的 `)`）。
    let (msg, start, end) = syntax_error("SELECT * FROM ROWS FROM (f()");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (27, 28));

    // 锁定子句缺表名：锚在 OF。
    let (msg, start, end) = syntax_error("SELECT 1 FROM t FOR UPDATE OF");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (27, 29));

    // GROUPING SETS 缺右括号：锚在最后 token（`a`）。
    let (msg, start, end) = syntax_error("SELECT a FROM t GROUP BY GROUPING SETS (a");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (40, 41));

    // SELECT INTO 缺目标表：锚在 INTO。
    let (msg, start, end) = syntax_error("SELECT 1 INTO");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 13));

    // USING 缺运算符：锚在 USING。
    let (msg, start, end) = syntax_error("SELECT 1 ORDER BY 1 USING");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (20, 25));
}

#[test]
fn multi_statement_mix() {
    let src = "SELECT * FROM f() AS t (a INTEGER); SELECT 1 INTO TEMP x FROM u FOR UPDATE";
    let tree = parse(src).expect("should parse");
    assert_eq!(tree.stmts.len(), 2);
    let sql1 = unparse(&tree);
    assert_eq!(
        sql1,
        "SELECT * FROM f() AS t (a INTEGER); SELECT 1 INTO TEMP x FROM u FOR UPDATE"
    );
    let tree2 = parse(&sql1).expect("reparse should succeed");
    assert_eq!(tree2, tree);
}
