//! PP10b 第十七片 golden：递归 CTE 与 `ANY`/`ALL`。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - 递归 CTE 体：`WITH RECURSIVE name[(cols)] AS (initial-SELECT
//!   UNION [ALL] recursive-SELECT)` 与普通 CTE 同 AST 形状——
//!   `WithClause { recursive: true }` + `CommonTableExpr { ctequery }`，
//!   递归体只是集合运算 `SelectStmt`（`op`/`all`/`larg`/`rarg`）；DML 体、
//!   `MATERIALIZED`、多 CTE 组合均复用既有路径；解析期不做自引用检查
//!   （第九片的 `recursive CTE is not supported` 拒绝移除）；
//! - `SEARCH [DEPTH|BREADTH] FIRST BY columnList SET ColId` →
//!   `CTESearchClause { search_col_list, search_breadth_first,
//!   search_seq_column, location=@1 }`；
//! - `CYCLE columnList SET ColId [TO AexprConst DEFAULT AexprConst] USING
//!   ColId` → `CTECycleClause`；短形态的 `cycle_mark_value/default` 是
//!   `A_Const{bool, location=-1}` 哨兵，canonical unparse 还原短形态
//!   （长形态会改变字节位置，与 `FETCH FIRST ROW ONLY` 哨兵同口径）；
//! - `<expr> <op> ANY|SOME|ALL (subquery)` → `SubLink { Any|All,
//!   operName: [op], testexpr, location=@2 }`（`SOME` 归一为 `ANY`；
//!   `IN (…)` 仍是 `operName = NIL` 特例）；`NOT IN (subquery)` 沿上游
//!   `BoolExpr Not` 包装（位置与 SubLink 相同，unparse 还原中缀）；
//! - `<expr> <op> ANY|ALL '(' a_expr ')'` → `A_Expr { kind: OpAny|OpAll,
//!   name: [op], location=@2 }`（数组形态；右操作数按语法恒带括号）；
//!   内层 `ARRAY[...]` 数组字面量（`array_expr` 族）未译，仍显式拒绝；
//! - `ARRAY (subquery)` → `SubLink { Array, location=@1 }`（PG 16 产物
//!   就是 `ARRAY_SUBLINK` SubLink，不是独立节点族）；
//! - `WHERE CURRENT OF cursor` → `UpdateStmt`/`DeleteStmt.where_clause` =
//!   `CurrentOfExpr { cursor_name: Some(name), cursor_param: 0 }`（上游无
//!   location 字段；`cvarno` 由分析阶段回填，解析期恒 0）；
//! - `subquery_Op` 的 LIKE 族映射：`~~`/`!~~`/`~~*`/`!~~*` ↔
//!   `LIKE`/`NOT LIKE`/`ILIKE`/`NOT ILIKE`（canonical 还原关键字书写）；
//!   `OPERATOR (schema.op)` 形态按限定名列表还原。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；非 canonical 输入（`SOME`、`WITH RECURSIVE` 省略）单独断言
//! canonical 文本。

use dendro_parse::pg::ast::{
    AExpr, AExprKind, AConst, BoolExprOp, ColumnRef, CTECycleClause, CTEMaterialize,
    CTESearchClause, CommonTableExpr, CurrentOfExpr, DeleteStmt, Node, ParseTree, ResTarget,
    SelectStmt, SetOperation, SubLink, SubLinkType, UpdateStmt, WithClause,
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

fn as_with(node: &Node) -> &WithClause {
    match node {
        Node::WithClause(w) => w.as_ref(),
        other => panic!("expected WithClause, got {other:?}"),
    }
}

fn as_cte(node: &Node) -> &CommonTableExpr {
    match node {
        Node::CommonTableExpr(cte) => cte.as_ref(),
        other => panic!("expected CommonTableExpr, got {other:?}"),
    }
}

fn target<'a>(sel: &'a SelectStmt, i: usize) -> &'a ResTarget {
    match &sel.target_list[i] {
        Node::ResTarget(rt) => rt,
        other => panic!("expected ResTarget, got {:?}", other),
    }
}

fn target_expr(sel: &SelectStmt, i: usize) -> &Node {
    &target(sel, i).val
}

/// ResTarget 包装的表达式（CTE 体/子查询 target_list 元素）。
fn res_target_val(node: &Node) -> &Node {
    match node {
        Node::ResTarget(rt) => &rt.val,
        other => panic!("expected ResTarget, got {other:?}"),
    }
}

fn as_sublink(node: &Node, kind: SubLinkType, location: i32) -> &SubLink {
    let Node::SubLink(n) = node else {
        panic!("expected SubLink, got {node:?}");
    };
    assert_eq!(n.sub_link_type, kind);
    assert_eq!(n.location, location, "SubLink location");
    assert_eq!(n.sub_link_id, 0, "subLinkId");
    n
}

fn as_aexpr(node: &Node, kind: AExprKind, location: i32) -> &AExpr {
    let Node::AExpr(e) = node else {
        panic!("expected A_Expr, got {node:?}");
    };
    assert_eq!(e.kind, kind);
    assert_eq!(e.location, location, "operator location");
    e
}

fn as_const(node: &Node) -> (&AConst, i32) {
    let Node::AConst(c) = node else {
        panic!("expected A_Const, got {node:?}");
    };
    (c, c.location)
}

fn column(node: &Node, name: &str) -> i32 {
    let Node::ColumnRef(c) = node else {
        panic!("expected ColumnRef, got {node:?}");
    };
    assert_eq!(c.fields, vec![Node::String(name.to_string())]);
    c.location
}

/// 集合运算叶子/递归体：`(op, all, larg, rarg)` 摘要。
fn setop_parts(sel: &SelectStmt) -> (SetOperation, bool, &SelectStmt, &SelectStmt) {
    assert_ne!(sel.op, SetOperation::None, "expected set operation");
    (
        sel.op,
        sel.all,
        sel.larg.as_deref().expect("larg"),
        sel.rarg.as_deref().expect("rarg"),
    )
}

fn current_of(node: &Node) -> &CurrentOfExpr {
    let Node::CurrentOfExpr(n) = node else {
        panic!("expected CurrentOfExpr, got {node:?}");
    };
    n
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

// ------------------------------------------------------- 递归 CTE 体

#[test]
fn recursive_cte_union_all_shape_and_locations() {
    let sql = "WITH RECURSIVE t AS (SELECT 1 UNION ALL SELECT n + 1 FROM t WHERE n < 10) SELECT * FROM t";
    let tree = assert_canonical_roundtrip(sql);
    let sel = select(&tree);
    let with = as_with(&sel.with_clause);
    assert!(with.recursive);
    assert_eq!(with.location, 0, "WITH location");

    assert_eq!(with.ctes.len(), 1);
    let cte = as_cte(&with.ctes[0]);
    assert_eq!(cte.ctename, "t");
    assert_eq!(cte.location, 15, "ctename location");
    assert!(cte.aliascolnames.is_empty());
    assert_eq!(cte.ctematerialized, CTEMaterialize::Default);
    assert!(cte.search_clause.is_empty());
    assert!(cte.cycle_clause.is_empty());

    // 递归体 = 集合运算 SelectStmt（initial UNION ALL recursive）。
    let body = cte.ctequery.as_ref();
    let Node::SelectStmt(body_sel) = body else {
        panic!("expected SelectStmt body, got {body:?}");
    };
    let (op, all, larg, rarg) = setop_parts(body_sel);
    assert_eq!(op, SetOperation::Union);
    assert!(all, "UNION ALL");
    // 初始成员 SELECT 1。
    let (_, init_loc) = as_const(res_target_val(&larg.target_list[0]));
    assert_eq!(init_loc, 28, "1 location in initial member");
    // 递归成员 SELECT n + 1 FROM t WHERE n < 10：自引用是普通 RangeVar。
    let rexpr = res_target_val(&rarg.target_list[0]);
    let Node::AExpr(e) = rexpr else {
        panic!("expected A_Expr, got {rexpr:?}");
    };
    assert_eq!(e.kind, AExprKind::Op);
    assert_eq!(column(&e.lexpr, "n"), 47);
    let (_, one_loc) = as_const(&e.rexpr);
    assert_eq!(one_loc, 51, "1 location in recursive member");
    // WHERE n < 10：A_Expr location = `<` 起点。
    let Node::AExpr(w) = rarg.where_clause.as_ref() else {
        panic!("expected A_Expr where clause, got {:?}", rarg.where_clause);
    };
    assert_eq!(w.location, 68, "n < 10 operator location");

    // 主查询引用 CTE 名。
    assert_eq!(sel.from_clause.len(), 1);
}

#[test]
fn recursive_cte_column_list_and_union_distinct() {
    let sql = "WITH RECURSIVE t (n) AS (SELECT 1 UNION SELECT n FROM t) SELECT * FROM t";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    assert_eq!(
        cte.aliascolnames,
        vec![Node::String("n".into())],
        "column list"
    );
    let Node::SelectStmt(body) = cte.ctequery.as_ref() else {
        panic!("expected set-op body");
    };
    let (op, all, _, _) = setop_parts(body);
    assert_eq!(op, SetOperation::Union);
    assert!(!all, "plain UNION records all = false");
}

#[test]
fn recursive_cte_self_reference_and_mixed_ctes() {
    // 直接自引用（第九片曾显式拒绝）。
    let sql = "WITH RECURSIVE x AS (SELECT 1 FROM x) SELECT * FROM x";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    assert!(matches!(cte.ctequery.as_ref(), Node::SelectStmt(_)));

    // 多 CTE：递归与普通混合。
    let sql = "WITH RECURSIVE a AS (SELECT 1), b AS (SELECT 2 FROM a) SELECT * FROM b";
    let tree = assert_canonical_roundtrip(sql);
    let with = as_with(&select(&tree).with_clause);
    assert_eq!(with.ctes.len(), 2);
    assert_eq!(as_cte(&with.ctes[0]).ctename, "a");
    assert_eq!(as_cte(&with.ctes[1]).ctename, "b");

    // 嵌套子查询里的自引用同样接受。
    parse("WITH RECURSIVE x AS (SELECT * FROM (SELECT * FROM x) s) SELECT * FROM x")
        .expect("nested self-reference should parse");

    // 带限定名的表引用（`s.x` 是真实表）。
    parse("WITH RECURSIVE x AS (SELECT * FROM s.x) SELECT * FROM x")
        .expect("qualified relation should parse");
}

#[test]
fn recursive_cte_dml_body_and_values_member() {
    // RECURSIVE + DML 体（PreparableStmt 复用）。
    let sql = "WITH RECURSIVE t AS MATERIALIZED (SELECT 1) INSERT INTO u SELECT * FROM t";
    let tree = assert_canonical_roundtrip(sql);
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::InsertStmt(ins) = raw.stmt.as_ref() else {
        panic!("expected InsertStmt, got {:?}", raw.stmt);
    };
    let with = as_with(&ins.with_clause);
    assert!(with.recursive);
    let cte = as_cte(&with.ctes[0]);
    assert_eq!(cte.ctematerialized, CTEMaterialize::Always);

    // VALUES 作初始成员。
    let sql =
        "WITH RECURSIVE r AS (VALUES (1) UNION ALL SELECT n + 1 FROM r WHERE n < 5) SELECT sum(n) FROM r";
    assert_canonical_roundtrip(sql);
}

// ------------------------------------------------------- SEARCH / CYCLE

#[test]
fn search_clause_depth_and_breadth() {
    let sql = "WITH x AS (SELECT 1) SEARCH DEPTH FIRST BY a SET b SELECT * FROM x";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    let Node::CTESearchClause(s) = cte.search_clause.as_ref() else {
        panic!("expected CTESearchClause, got {:?}", cte.search_clause);
    };
    assert!(!s.search_breadth_first, "DEPTH");
    assert_eq!(s.search_col_list, vec![Node::String("a".into())]);
    assert_eq!(s.search_seq_column, "b");
    assert_eq!(s.location, 21, "SEARCH location");

    // BREADTH + 多列。
    let sql = "WITH x AS (SELECT 1) SEARCH BREADTH FIRST BY a, b SET c SELECT * FROM x";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    let Node::CTESearchClause(s) = cte.search_clause.as_ref() else {
        panic!("expected CTESearchClause");
    };
    assert!(s.search_breadth_first);
    assert_eq!(
        s.search_col_list,
        vec![Node::String("a".into()), Node::String("b".into())]
    );
    assert_eq!(s.search_seq_column, "c");
}

#[test]
fn cycle_clause_shorthand_and_long_form() {
    // 短形态（上游 makeBoolAConst(true/false, -1) 哨兵）。
    let sql = "WITH x AS (SELECT 1) CYCLE a SET b USING c SELECT * FROM x";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    let Node::CTECycleClause(cy) = cte.cycle_clause.as_ref() else {
        panic!("expected CTECycleClause, got {:?}", cte.cycle_clause);
    };
    assert_eq!(cy.cycle_col_list, vec![Node::String("a".into())]);
    assert_eq!(cy.cycle_mark_column, "b");
    assert_eq!(cy.cycle_path_column, "c");
    assert_eq!(cy.location, 21, "CYCLE location");
    // 哨兵常量：location = -1（canonical 还原为短形态的依据）。
    let Node::AConst(v) = cy.cycle_mark_value.as_ref() else {
        panic!("expected A_Const mark value");
    };
    assert_eq!(v.bool, Some(true));
    assert_eq!(v.location, -1);
    let Node::AConst(d) = cy.cycle_mark_default.as_ref() else {
        panic!("expected A_Const mark default");
    };
    assert_eq!(d.bool, Some(false));
    assert_eq!(d.location, -1);

    // 长形态：TO … DEFAULT …（带真实 token 位置）。
    let sql = "WITH x AS (SELECT 1) CYCLE a SET b TO TRUE DEFAULT FALSE USING c SELECT * FROM x";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    let Node::CTECycleClause(cy) = cte.cycle_clause.as_ref() else {
        panic!("expected CTECycleClause");
    };
    let (_, v_loc) = as_const(&cy.cycle_mark_value);
    let (_, d_loc) = as_const(&cy.cycle_mark_default);
    assert_eq!(v_loc, 38, "TRUE location");
    assert_eq!(d_loc, 51, "FALSE location");
}

#[test]
fn recursive_cte_with_search_and_cycle_together() {
    let sql = "WITH RECURSIVE t (a, b) AS (SELECT 1, 2 UNION ALL SELECT a + 1, b FROM t WHERE a < 3) SEARCH BREADTH FIRST BY a SET s CYCLE a SET cm TO 1 DEFAULT 0 USING p SELECT * FROM t";
    let tree = assert_canonical_roundtrip(sql);
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    assert_eq!(cte.aliascolnames.len(), 2);
    let Node::CTESearchClause(s) = cte.search_clause.as_ref() else {
        panic!("expected CTESearchClause");
    };
    assert!(s.search_breadth_first);
    let Node::CTECycleClause(cy) = cte.cycle_clause.as_ref() else {
        panic!("expected CTECycleClause");
    };
    let (_, v_loc) = as_const(&cy.cycle_mark_value);
    assert_eq!(v_loc, 136, "1 location in CYCLE TO");
}

// ------------------------------------------------------- ANY / ALL 子查询

#[test]
fn any_all_sublink_shape_and_locations() {
    // `a = ANY (SELECT 1)`：SubLink{Any, operName=["="], location=@2(=)}。
    let sql = "SELECT a = ANY (SELECT 1)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert_eq!(sl.oper_name, vec![Node::String("=".into())]);
    assert_eq!(column(&sl.testexpr, "a"), 7);
    let Node::SelectStmt(sub) = sl.subselect.as_ref() else {
        panic!("expected SelectStmt subselect");
    };
    let (_, sub_loc) = as_const(res_target_val(&sub.target_list[0]));
    assert_eq!(sub_loc, 23, "1 location in subselect");

    // `a = ALL (SELECT b FROM t)`：SubLink{All}。
    let sql = "SELECT a = ALL (SELECT b FROM t)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::All, 9);
    assert_eq!(sl.oper_name, vec![Node::String("=".into())]);
    assert_eq!(column(&sl.testexpr, "a"), 7);
}

#[test]
fn some_normalizes_to_any_with_same_shape() {
    // `SOME` 与 `ANY` 是同一 SubLink 判别值、同 operName、同 location
    // （location = 运算符位置，与关键字无关）；子查询内部的字节位置随
    // `SOME` 的长度平移，因此 canonical 文本 = `= ANY` 形式。
    let some = reparse_ok("SELECT a = SOME (SELECT 1)");
    let sl = as_sublink(target_expr(select(&some), 0), SubLinkType::Any, 9);
    assert_eq!(sl.oper_name, vec![Node::String("=".into())]);
    assert_eq!(unparse(&some), "SELECT a = ANY (SELECT 1)");
    // canonical roundtrip 用 `= ANY` 形式。
    assert_canonical_roundtrip("SELECT a = ANY (SELECT 1)");
}

#[test]
fn subquery_op_like_family() {
    // `LIKE ANY` → operName = ~~（unparse 还原关键字书写）。
    let sql = "SELECT a LIKE ANY (SELECT b FROM t)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert_eq!(sl.oper_name, vec![Node::String("~~".into())]);

    // `NOT LIKE ALL` → !~~ + All。
    let sql = "SELECT a NOT LIKE ALL (SELECT b FROM t)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::All, 9);
    assert_eq!(sl.oper_name, vec![Node::String("!~~".into())]);

    // `ILIKE ANY` / `NOT ILIKE ALL`。
    let tree = reparse_ok("SELECT a ILIKE ANY (SELECT b FROM t)");
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert_eq!(sl.oper_name, vec![Node::String("~~*".into())]);
    let tree = reparse_ok("SELECT a NOT ILIKE ALL (SELECT b FROM t)");
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::All, 9);
    assert_eq!(sl.oper_name, vec![Node::String("!~~*".into())]);
}

#[test]
fn subquery_op_qualified_operator() {
    let sql = "SELECT a OPERATOR (public.+) ANY (SELECT 1)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert_eq!(
        sl.oper_name,
        vec![Node::String("public".into()), Node::String("+".into())]
    );
}

#[test]
fn not_wraps_any_sublink_like_upstream() {
    // `NOT a = ANY (SELECT 1)`：上游在 SubLink 上包 makeNotExpr（NOT 前缀）。
    let sql = "SELECT NOT a = ANY (SELECT 1)";
    let tree = assert_canonical_roundtrip(sql);
    let node = target_expr(select(&tree), 0);
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    assert_eq!(b.boolop, BoolExprOp::Not);
    assert_eq!(b.location, 7, "NOT location");
    assert_eq!(b.args.len(), 1);
    let sl = as_sublink(&b.args[0], SubLinkType::Any, 13);
    assert_eq!(sl.oper_name, vec![Node::String("=".into())]);

    // `NOT IN (subquery)` 特例保持第九片行为（operName = NIL + 同位置 NOT）。
    let sql = "SELECT a NOT IN (SELECT 1)";
    let tree = assert_canonical_roundtrip(sql);
    let node = target_expr(select(&tree), 0);
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    let sl = as_sublink(&b.args[0], SubLinkType::Any, 9);
    assert!(sl.oper_name.is_empty(), "IN keeps operName = NIL");

    // `IN (…)`（operName = NIL 特例）不受影响。
    let tree = reparse_ok("SELECT a IN (SELECT 1)");
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert!(sl.oper_name.is_empty());
}

// ------------------------------------------------------- ANY / ALL 数组形态

#[test]
fn any_all_array_form_is_a_expr() {
    // `a = ANY (1)`：A_Expr{OpAny, name=["="], location=@2}。
    let sql = "SELECT a = ANY (1)";
    let tree = assert_canonical_roundtrip(sql);
    let e = as_aexpr(target_expr(select(&tree), 0), AExprKind::OpAny, 9);
    assert_eq!(e.name, vec![Node::String("=".into())]);
    assert_eq!(column(&e.lexpr, "a"), 7);
    let (_, loc) = as_const(&e.rexpr);
    assert_eq!(loc, 16, "1 location");

    // `a = ALL (1 + 1)`：OpAll，右操作数是表达式。
    let sql = "SELECT a = ALL (1 + 1)";
    let tree = assert_canonical_roundtrip(sql);
    let e = as_aexpr(target_expr(select(&tree), 0), AExprKind::OpAll, 9);
    assert_eq!(e.name, vec![Node::String("=".into())]);
    let Node::AExpr(inner) = e.rexpr.as_ref() else {
        panic!("expected inner A_Expr, got {:?}", e.rexpr);
    };
    assert_eq!(inner.kind, AExprKind::Op);
}

#[test]
fn any_all_precedence_in_boolean_context() {
    // ANY/ALL 是 `%prec Op`：与 OR 组合不需要括号，canonical 原样。
    let sql = "SELECT a = ANY (SELECT 1) OR b = ALL (SELECT 2)";
    assert_canonical_roundtrip(sql);
}

// ------------------------------------------------------- ARRAY (subquery)

#[test]
fn array_subquery_is_array_sublink() {
    // PG 16 的 `ARRAY select_with_parens` 产物 = SubLink{ARRAY_SUBLINK}。
    let sql = "SELECT ARRAY (SELECT 1)";
    let tree = assert_canonical_roundtrip(sql);
    let sl = as_sublink(target_expr(select(&tree), 0), SubLinkType::Array, 7);
    assert!(sl.testexpr.is_empty(), "ARRAY has no testexpr");
    assert!(sl.oper_name.is_empty(), "ARRAY has no operName");
    let Node::SelectStmt(sub) = sl.subselect.as_ref() else {
        panic!("expected SelectStmt subselect");
    };
    let (_, sub_loc) = as_const(res_target_val(&sub.target_list[0]));
    assert_eq!(sub_loc, 21, "1 location in subselect");

    // 子查询主体走完整 select 面（FROM/WHERE）。
    let sql = "SELECT ARRAY (SELECT b FROM t)";
    assert_canonical_roundtrip(sql);
}

// ------------------------------------------------------- WHERE CURRENT OF

#[test]
fn update_where_current_of() {
    let sql = "UPDATE t SET a = 1 WHERE CURRENT OF c";
    let tree = assert_canonical_roundtrip(sql);
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::UpdateStmt(upd) = raw.stmt.as_ref() else {
        panic!("expected UpdateStmt, got {:?}", raw.stmt);
    };
    let co = current_of(&upd.where_clause);
    assert_eq!(co.cursor_name.as_deref(), Some("c"));
    assert_eq!(co.cursor_param, 0, "cursor_param");
    assert_eq!(co.cvarno, 0, "cvarno filled by analysis");
}

#[test]
fn delete_where_current_of() {
    let sql = "DELETE FROM t WHERE CURRENT OF c";
    let tree = assert_canonical_roundtrip(sql);
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::DeleteStmt(del) = raw.stmt.as_ref() else {
        panic!("expected DeleteStmt, got {:?}", raw.stmt);
    };
    let co = current_of(&del.where_clause);
    assert_eq!(co.cursor_name.as_deref(), Some("c"));
}

#[test]
fn current_of_with_regular_where_expressions() {
    // CURRENT OF 只能是整个 where_clause；普通表达式 WHERE 仍走 a_expr。
    let tree = reparse_ok("UPDATE t SET a = 1 WHERE a > 0");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::UpdateStmt(upd) = raw.stmt.as_ref() else {
        panic!("expected UpdateStmt");
    };
    assert!(matches!(upd.where_clause.as_ref(), Node::AExpr(_)));
}

// ------------------------------------------------------- 负例 span

#[test]
fn array_literal_in_any_is_still_rejected() {
    // `array_expr`（ARRAY[...] 数组字面量族）未译：c_expr 入口显式拒绝，
    // 锚在 ARRAY（不是本片子的 subquery 路径）。
    let (msg, start, end) = syntax_error("SELECT a = ANY (ARRAY[1, 2])");
    assert_eq!(msg, "c_expr form is not supported");
    assert_eq!((start, end), (16, 21), "锚在 ARRAY");

    let (msg, start, end) = syntax_error("SELECT a = ALL (ARRAY[1, 2])");
    assert_eq!(msg, "c_expr form is not supported");
    assert_eq!((start, end), (16, 21));
}

#[test]
fn malformed_recursive_and_search_cycle_spans() {
    // 递归体未闭合：锚在最后一个 token。
    let (msg, start, end) = syntax_error("WITH RECURSIVE t AS (SELECT 1 UNION ALL");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (36, 39), "锚在 ALL");

    // SEARCH 子句缺 SET 部分：锚在 SET 后的下一 token。
    let (msg, start, end) = syntax_error("WITH x AS (SELECT 1) SEARCH DEPTH FIRST BY a SELECT * FROM x");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (45, 51), "锚在 SELECT");

    // CYCLE 长形态缺 DEFAULT：锚在 USING。
    let (msg, start, end) = syntax_error("WITH x AS (SELECT 1) CYCLE a SET b TO TRUE USING c SELECT * FROM x");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (43, 48), "锚在 USING");

    // WHERE CURRENT OF 缺游标名。
    let (msg, start, end) = syntax_error("UPDATE t SET a = 1 WHERE CURRENT OF");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (33, 35), "锚在 OF");

    // ANY/ALL 缺子查询。
    let (msg, start, end) = syntax_error("SELECT a = ANY");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (11, 14), "锚在 ANY");

    // ARRAY (subquery) 未闭合。
    let (msg, start, end) = syntax_error("SELECT ARRAY (SELECT 1");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (21, 22), "锚在 1");
}

#[test]
fn some_requires_operator_context() {
    // `SOME` 不是独立表达式（必须跟在运算符后）。
    let (msg, start, end) = syntax_error("SELECT SOME (SELECT 1)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 11), "锚在 SOME");
}
