//! PP10b 第六片 golden：`a_expr` / `c_expr` 表达式族——
//! 布尔逻辑（AND/OR/NOT）、`IS [NOT] NULL`、`[NOT] IN (expr_list)`、
//! `[NOT] BETWEEN [SYMMETRIC] … AND …`、`[NOT] LIKE/ILIKE [ESCAPE]`、
//! 算术/一元 `+ - * / %`、通用函数调用 `f(...)` 与 `count(*)`。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h`/`gram.y` 对齐）：
//! - `BoolExpr`：`boolop` + `args`；AND/OR 按 `makeAndExpr`/`makeOrExpr`
//!   扁平化为 n 元，`location` 是**第一个** AND/OR 的位置；NOT 一元；
//! - `NullTest`：`arg` + `nulltesttype` + `location = @2`（IS/ISNULL/NOTNULL）；
//! - `A_Expr`：LIKE/ILIKE（`~~`/`!~~`/`~~*`/`!~~*`）、BETWEEN 族（`rexpr`
//!   为二元 `Node::List`）、IN（`rexpr` 为表达式列表，`name` = `=`/`<>`），
//!   `location = @2`（NOT 形式下是 NOT 的位置）；
//! - `LIKE … ESCAPE …`：`rexpr` = `pg_catalog.like_escape(pattern, escape)`，
//!   其 `location` 与 `A_Expr.location` 相同（都是 LIKE/NOT 的位置）；
//! - `FuncCall`：`funcname` / `args` / `agg_order` / `agg_star` / `location=@1`；
//! - `doNegate`：整数/浮点常量折叠为负值，`location` 改为 `-` 的位置。

use dendro_parse::pg::ast::{
    AExpr, AExprKind, BoolExpr, BoolExprOp, CoercionForm, Node, NullTestType, ParseTree, ResTarget,
    SelectStmt,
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

fn target<'a>(sel: &'a SelectStmt, i: usize) -> &'a ResTarget {
    match &sel.target_list[i] {
        Node::ResTarget(rt) => rt,
        other => panic!("expected ResTarget, got {:?}", other),
    }
}

fn target_expr(src: &str) -> Node {
    let tree = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
    target(select(&tree), 0).val.as_ref().clone()
}

fn aexpr<'a>(node: &'a Node, kind: AExprKind, name: &str, location: i32) -> &'a AExpr {
    let Node::AExpr(e) = node else {
        panic!("expected A_Expr, got {node:?}");
    };
    assert_eq!(e.kind, kind);
    assert_eq!(e.name, vec![Node::String(name.to_string())]);
    assert_eq!(e.location, location, "operator location");
    e
}

fn boolexpr<'a>(node: &'a Node, op: BoolExprOp, location: i32) -> &'a BoolExpr {
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    assert_eq!(b.boolop, op);
    assert_eq!(b.location, location);
    b
}

fn const_int(node: &Node) -> (i64, i32) {
    let Node::AConst(c) = node else {
        panic!("expected A_Const, got {node:?}");
    };
    (c.ival, c.location)
}

fn column(node: &Node, name: &str) -> i32 {
    let Node::ColumnRef(c) = node else {
        panic!("expected ColumnRef, got {node:?}");
    };
    assert_eq!(c.fields, vec![Node::String(name.to_string())]);
    c.location
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected syntax error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

#[test]
fn boolean_precedence_and_flattening() {
    // AND 比 OR 紧：a AND b OR c。
    let e = target_expr("SELECT a AND b OR c");
    let or = boolexpr(&e, BoolExprOp::Or, 15);
    assert_eq!(or.args.len(), 2);
    let and = boolexpr(&or.args[0], BoolExprOp::And, 9);
    assert_eq!(and.args.len(), 2);
    assert_eq!(column(&and.args[0], "a"), 7);
    assert_eq!(column(&and.args[1], "b"), 13);
    assert_eq!(column(&or.args[1], "c"), 18);

    // a OR b AND c：AND 先结合。
    let e = target_expr("SELECT a OR b AND c");
    let or = boolexpr(&e, BoolExprOp::Or, 9);
    let and = boolexpr(&or.args[1], BoolExprOp::And, 14);
    assert_eq!(and.args.len(), 2);

    // 同种运算符扁平化为一个节点（location = 第一个 AND）。
    let e = target_expr("SELECT a AND b AND c");
    let and = boolexpr(&e, BoolExprOp::And, 9);
    assert_eq!(and.args.len(), 3);
    assert_eq!(column(&and.args[2], "c"), 19);

    // AND 左结合：a AND b OR c AND d → OR([AND(a,b), AND(c,d)])。
    let e = target_expr("SELECT a AND b OR c AND d");
    let or = boolexpr(&e, BoolExprOp::Or, 15);
    assert_eq!(or.args.len(), 2);
    assert_eq!(boolexpr(&or.args[0], BoolExprOp::And, 9).args.len(), 2);
    assert_eq!(boolexpr(&or.args[1], BoolExprOp::And, 20).args.len(), 2);
}

#[test]
fn not_precedence_and_location() {
    // NOT 比 AND 紧：NOT a AND b → AND([NOT a, b])。
    let e = target_expr("SELECT NOT a AND b");
    let and = boolexpr(&e, BoolExprOp::And, 13);
    let not = boolexpr(&and.args[0], BoolExprOp::Not, 7);
    assert_eq!(not.args.len(), 1);
    assert_eq!(column(&not.args[0], "a"), 11);
    assert_eq!(column(&and.args[1], "b"), 17);

    // 括号保住 NOT (a AND b)。
    let e = target_expr("SELECT NOT (a AND b)");
    let not = boolexpr(&e, BoolExprOp::Not, 7);
    let and = boolexpr(&not.args[0], BoolExprOp::And, 14);
    assert_eq!(and.args.len(), 2);

    // IS 比 NOT 紧：NOT a IS NULL → NOT(NullTest)。
    let e = target_expr("SELECT NOT a IS NULL");
    let not = boolexpr(&e, BoolExprOp::Not, 7);
    let Node::NullTest(n) = &not.args[0] else {
        panic!("expected NullTest, got {:?}", not.args[0]);
    };
    assert_eq!(n.nulltesttype, NullTestType::IsNull);
    assert_eq!(n.location, 13);
}

#[test]
fn null_tests_ast_and_locations() {
    let e = target_expr("SELECT a IS NULL");
    let Node::NullTest(n) = &e else {
        panic!("expected NullTest")
    };
    assert_eq!(n.nulltesttype, NullTestType::IsNull);
    assert!(!n.argisrow);
    assert_eq!(n.location, 9); // IS
    assert_eq!(column(&n.arg, "a"), 7);

    let e = target_expr("SELECT a IS NOT NULL");
    let Node::NullTest(n) = &e else {
        panic!("expected NullTest")
    };
    assert_eq!(n.nulltesttype, NullTestType::IsNotNull);
    assert_eq!(n.location, 9);

    // ISNULL / NOTNULL：同一 NullTest，关键字起点相同（canonical 重建为 IS [NOT] NULL）。
    let plain = parse("SELECT a IS NULL").unwrap();
    assert_eq!(parse("SELECT a ISNULL").unwrap(), plain);
    assert_eq!(
        unparse(&parse("SELECT a ISNULL").unwrap()),
        "SELECT a IS NULL"
    );
    let plain = parse("SELECT a IS NOT NULL").unwrap();
    assert_eq!(parse("SELECT a NOTNULL").unwrap(), plain);
    assert_eq!(
        unparse(&parse("SELECT a NOTNULL").unwrap()),
        "SELECT a IS NOT NULL"
    );
}

#[test]
fn in_list_ast_and_locations() {
    let e = target_expr("SELECT a IN (1, 2)");
    let e = aexpr(&e, AExprKind::In, "=", 9);
    assert_eq!(column(&e.lexpr, "a"), 7);
    let Node::List(items) = e.rexpr.as_ref() else {
        panic!("expected List, got {:?}", e.rexpr);
    };
    assert_eq!(items.len(), 2);
    assert_eq!(const_int(&items[0]), (1, 13));
    assert_eq!(const_int(&items[1]), (2, 16));

    // NOT IN：name = "<>"，location = NOT。
    let e = target_expr("SELECT a NOT IN (1)");
    let e = aexpr(&e, AExprKind::In, "<>", 9);
    assert_eq!(column(&e.lexpr, "a"), 7);
}

#[test]
fn between_ast_and_locations() {
    let e = target_expr("SELECT a BETWEEN 1 AND 2");
    let e = aexpr(&e, AExprKind::Between, "BETWEEN", 9);
    let Node::List(items) = e.rexpr.as_ref() else {
        panic!("expected List, got {:?}", e.rexpr);
    };
    assert_eq!(items.len(), 2);
    assert_eq!(const_int(&items[0]), (1, 17));
    assert_eq!(const_int(&items[1]), (2, 23));

    // NOT BETWEEN：location = NOT。
    let e = target_expr("SELECT a NOT BETWEEN 1 AND 2");
    let e = aexpr(&e, AExprKind::NotBetween, "NOT BETWEEN", 9);
    let Node::List(items) = e.rexpr.as_ref() else {
        panic!("expected List");
    };
    assert_eq!(const_int(&items[0]), (1, 21));

    // BETWEEN SYMMETRIC / NOT BETWEEN SYMMETRIC。
    let e = target_expr("SELECT a BETWEEN SYMMETRIC 1 AND 2");
    let e = aexpr(&e, AExprKind::BetweenSym, "BETWEEN SYMMETRIC", 9);
    let Node::List(items) = e.rexpr.as_ref() else {
        panic!("expected List");
    };
    assert_eq!(const_int(&items[0]), (1, 27));
    assert_eq!(const_int(&items[1]), (2, 33));

    let e = target_expr("SELECT a NOT BETWEEN SYMMETRIC 1 AND 2");
    aexpr(&e, AExprKind::NotBetweenSym, "NOT BETWEEN SYMMETRIC", 9);

    // 下界走 b_expr：算术在 b_expr 里同样直译。
    let e = target_expr("SELECT a BETWEEN 1 + 1 AND 5");
    let e = aexpr(&e, AExprKind::Between, "BETWEEN", 9);
    let Node::List(items) = e.rexpr.as_ref() else {
        panic!("expected List");
    };
    aexpr(&items[0], AExprKind::Op, "+", 19);
}

#[test]
fn like_and_ilike_ast() {
    let e = target_expr("SELECT a LIKE 'x%'");
    let e = aexpr(&e, AExprKind::Like, "~~", 9);
    let Node::AConst(c) = e.rexpr.as_ref() else {
        panic!("expected AConst pattern");
    };
    assert_eq!(c.sval.as_deref(), Some("x%"));
    assert_eq!(c.location, 14);

    let e = target_expr("SELECT a NOT LIKE 'x%'");
    aexpr(&e, AExprKind::Like, "!~~", 9);

    let e = target_expr("SELECT a ILIKE 'x%'");
    aexpr(&e, AExprKind::ILike, "~~*", 9);

    let e = target_expr("SELECT a NOT ILIKE 'x%'");
    aexpr(&e, AExprKind::ILike, "!~~*", 9);
}

#[test]
fn like_escape_wraps_pattern_in_like_escape_call() {
    let e = target_expr("SELECT a LIKE 'x%' ESCAPE '!'");
    let e = aexpr(&e, AExprKind::Like, "~~", 9);
    let Node::FuncCall(f) = e.rexpr.as_ref() else {
        panic!("expected like_escape FuncCall, got {:?}", e.rexpr);
    };
    assert_eq!(
        f.funcname,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("like_escape".into())
        ]
    );
    assert_eq!(f.args.len(), 2);
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.location, 9); // 与 A_Expr.location 相同（LIKE 关键字）
    assert_eq!(const_int(&f.args[0]).1, 14);
    assert_eq!(const_int(&f.args[1]).1, 26);

    // NOT LIKE … ESCAPE：location 仍是 NOT。
    let e = target_expr("SELECT a NOT LIKE 'x%' ESCAPE '!'");
    let e = aexpr(&e, AExprKind::Like, "!~~", 9);
    let Node::FuncCall(f) = e.rexpr.as_ref() else {
        panic!("expected like_escape FuncCall");
    };
    assert_eq!(f.location, 9);

    // ILIKE … ESCAPE 也复用 like_escape。
    let e = target_expr("SELECT a ILIKE 'x%' ESCAPE '!'");
    let e = aexpr(&e, AExprKind::ILike, "~~*", 9);
    assert!(matches!(e.rexpr.as_ref(), Node::FuncCall(_)));
}

#[test]
fn arithmetic_precedence_and_locations() {
    // * 比 + 紧。
    let e = target_expr("SELECT 1 + 2 * 3");
    let add = aexpr(&e, AExprKind::Op, "+", 9);
    assert_eq!(const_int(&add.lexpr), (1, 7));
    let mul = aexpr(&add.rexpr, AExprKind::Op, "*", 13);
    assert_eq!(const_int(&mul.lexpr), (2, 11));
    assert_eq!(const_int(&mul.rexpr), (3, 15));

    // 括号改变结合（括号不入 AST）。
    let e = target_expr("SELECT (1 + 2) * 3");
    let mul = aexpr(&e, AExprKind::Op, "*", 15);
    let add = aexpr(&mul.lexpr, AExprKind::Op, "+", 10);
    assert_eq!(const_int(&add.lexpr), (1, 8));
    assert_eq!(const_int(&mul.rexpr), (3, 17));

    // 左结合：1 - 2 - 3 → ((1 - 2) - 3)。
    let e = target_expr("SELECT 1 - 2 - 3");
    let outer = aexpr(&e, AExprKind::Op, "-", 13);
    let inner = aexpr(&outer.lexpr, AExprKind::Op, "-", 9);
    assert_eq!(const_int(&inner.lexpr), (1, 7));
    assert_eq!(const_int(&outer.rexpr), (3, 15));

    // / 与 % 同级左结合。
    let e = target_expr("SELECT 1 / 2 % 3");
    let outer = aexpr(&e, AExprKind::Op, "%", 13);
    aexpr(&outer.lexpr, AExprKind::Op, "/", 9);

    // 比较比 IS 紧：a = b IS NULL → (a = b) IS NULL。
    let e = target_expr("SELECT a = b IS NULL");
    let Node::NullTest(n) = &e else {
        panic!("expected NullTest")
    };
    assert_eq!(n.location, 13);
    let cmp = aexpr(&n.arg, AExprKind::Op, "=", 9);
    assert_eq!(column(&cmp.lexpr, "a"), 7);
}

#[test]
fn unary_plus_minus_and_do_negate() {
    // 整数常量折叠：-1 → AConst { ival: -1, location = '-' }。
    let e = target_expr("SELECT -1");
    assert_eq!(const_int(&e), (-1, 7));
    // 中间空白不改变 AST（canonical 为 -1）。
    assert_eq!(parse("SELECT - 1").unwrap(), parse("SELECT -1").unwrap());
    assert_eq!(unparse(&parse("SELECT - 1").unwrap()), "SELECT -1");

    // 浮点常量翻转 fval 字符串。
    let e = target_expr("SELECT -1.5");
    let Node::AConst(c) = &e else {
        panic!("expected AConst")
    };
    assert_eq!(c.fval.as_deref(), Some("-1.5"));
    assert_eq!(c.location, 7);

    // 一元 + 不折叠，构造 A_Expr("+", NULL, operand)。
    let e = target_expr("SELECT +1");
    let plus = aexpr(&e, AExprKind::Op, "+", 7);
    assert!(plus.lexpr.is_empty());
    assert_eq!(const_int(&plus.rexpr), (1, 8));

    // 非 const：一元 - 走 A_Expr，operand 是列引用。
    let e = target_expr("SELECT -a");
    let neg = aexpr(&e, AExprKind::Op, "-", 7);
    assert!(neg.lexpr.is_empty());
    assert_eq!(column(&neg.rexpr, "a"), 8);

    // 一元减的操作数是括号表达式：-(a + b)。
    let e = target_expr("SELECT -(a + b)");
    let neg = aexpr(&e, AExprKind::Op, "-", 7);
    let add = aexpr(&neg.rexpr, AExprKind::Op, "+", 11);
    assert_eq!(column(&add.lexpr, "a"), 9);
}

#[test]
fn function_calls_ast() {
    let e = target_expr("SELECT f()");
    let Node::FuncCall(f) = &e else {
        panic!("expected FuncCall")
    };
    assert_eq!(f.funcname, vec![Node::String("f".into())]);
    assert!(f.args.is_empty());
    assert!(!f.agg_star);
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.location, 7);

    let e = target_expr("SELECT f(1, a)");
    let Node::FuncCall(f) = &e else {
        panic!("expected FuncCall")
    };
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_int(&f.args[0]), (1, 9));
    assert_eq!(column(&f.args[1], "a"), 12);

    // 限定函数名。
    let e = target_expr("SELECT s.f(1)");
    let Node::FuncCall(f) = &e else {
        panic!("expected FuncCall")
    };
    assert_eq!(
        f.funcname,
        vec![Node::String("s".into()), Node::String("f".into())]
    );
    assert_eq!(f.location, 7);

    // COUNT(*)：agg_star = true，args = NIL。
    let e = target_expr("SELECT count(*)");
    let Node::FuncCall(f) = &e else {
        panic!("expected FuncCall")
    };
    assert_eq!(f.funcname, vec![Node::String("count".into())]);
    assert!(f.args.is_empty());
    assert!(f.agg_star);
    assert_eq!(f.location, 7);

    // 聚合内部 ORDER BY：agg_order 是 SortBy 列表。
    let e = target_expr("SELECT f(a ORDER BY b)");
    let Node::FuncCall(f) = &e else {
        panic!("expected FuncCall")
    };
    assert_eq!(f.args.len(), 1);
    assert_eq!(f.agg_order.len(), 1);
    match &f.agg_order[0] {
        Node::SortBy(sb) => {
            assert_eq!(column(&sb.node, "b"), 20);
            assert_eq!(sb.location, -1);
        }
        other => panic!("expected SortBy, got {other:?}"),
    }
}

#[test]
fn expressions_work_in_where_group_having_order_limit() {
    let tree = parse(
        "SELECT a + b * c FROM t WHERE a IN (1, 2) AND b BETWEEN 1 AND 3 \
         GROUP BY a HAVING count(*) > 1 ORDER BY a + 1 LIMIT 1 + 2",
    )
    .expect("expression contexts should parse");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 1);
    aexpr(target(sel, 0).val.as_ref(), AExprKind::Op, "+", 9);

    // WHERE: AND(IN, BETWEEN)
    let and = boolexpr(sel.where_clause.as_ref(), BoolExprOp::And, 42);
    aexpr(&and.args[0], AExprKind::In, "=", 32);
    aexpr(&and.args[1], AExprKind::Between, "BETWEEN", 48);

    // HAVING count(*) > 1
    let having = aexpr(sel.having_clause.as_ref(), AExprKind::Op, ">", 91);
    let Node::FuncCall(f) = having.lexpr.as_ref() else {
        panic!("expected FuncCall in HAVING");
    };
    assert!(f.agg_star);

    // ORDER BY a + 1 / LIMIT 1 + 2
    let Node::SortBy(sb) = &sel.sort_clause[0] else {
        panic!("expected SortBy");
    };
    aexpr(&sb.node, AExprKind::Op, "+", 106);
    aexpr(sel.limit_count.as_ref(), AExprKind::Op, "+", 118);
}

#[test]
fn target_alias_on_expression() {
    let tree = parse("SELECT a AND b AS c").unwrap();
    let rt = target(select(&tree), 0);
    assert_eq!(rt.name.as_deref(), Some("c"));
    assert_eq!(rt.location, 7);
    boolexpr(rt.val.as_ref(), BoolExprOp::And, 9);
}

#[test]
fn canonical_unparse_text() {
    let cases = [
        ("SELECT a AND b OR c", "SELECT a AND b OR c"),
        ("SELECT a OR b AND c", "SELECT a OR b AND c"),
        ("SELECT NOT a AND b", "SELECT NOT a AND b"),
        ("SELECT NOT (a AND b)", "SELECT NOT (a AND b)"),
        ("SELECT NOT a IS NULL", "SELECT NOT a IS NULL"),
        ("SELECT a IS NULL", "SELECT a IS NULL"),
        ("SELECT a IS NOT NULL", "SELECT a IS NOT NULL"),
        // ISNULL / NOTNULL canonical 为 IS [NOT] NULL（location 不变）。
        ("SELECT a ISNULL", "SELECT a IS NULL"),
        ("SELECT a NOTNULL", "SELECT a IS NOT NULL"),
        ("SELECT a IN (1, 2)", "SELECT a IN (1, 2)"),
        ("SELECT a NOT IN (1)", "SELECT a NOT IN (1)"),
        ("SELECT a BETWEEN 1 AND 2", "SELECT a BETWEEN 1 AND 2"),
        (
            "SELECT a NOT BETWEEN 1 AND 2",
            "SELECT a NOT BETWEEN 1 AND 2",
        ),
        (
            "SELECT a BETWEEN SYMMETRIC 1 AND 2",
            "SELECT a BETWEEN SYMMETRIC 1 AND 2",
        ),
        (
            "SELECT a NOT BETWEEN SYMMETRIC 1 AND 2",
            "SELECT a NOT BETWEEN SYMMETRIC 1 AND 2",
        ),
        ("SELECT a LIKE 'x%'", "SELECT a LIKE 'x%'"),
        ("SELECT a NOT LIKE 'x%'", "SELECT a NOT LIKE 'x%'"),
        ("SELECT a ILIKE 'x%'", "SELECT a ILIKE 'x%'"),
        ("SELECT a NOT ILIKE 'x%'", "SELECT a NOT ILIKE 'x%'"),
        (
            "SELECT a LIKE 'x%' ESCAPE '!'",
            "SELECT a LIKE 'x%' ESCAPE '!'",
        ),
        (
            "SELECT a NOT LIKE 'x%' ESCAPE '!'",
            "SELECT a NOT LIKE 'x%' ESCAPE '!'",
        ),
        ("SELECT 1 + 2 * 3", "SELECT 1 + 2 * 3"),
        ("SELECT (1 + 2) * 3", "SELECT (1 + 2) * 3"),
        ("SELECT 1 - 2 - 3", "SELECT 1 - 2 - 3"),
        ("SELECT -1", "SELECT -1"),
        ("SELECT - 1", "SELECT -1"),
        ("SELECT +1", "SELECT +1"),
        ("SELECT -a", "SELECT -a"),
        ("SELECT -(a + b)", "SELECT -(a + b)"),
        ("SELECT f()", "SELECT f()"),
        ("SELECT f(1, a)", "SELECT f(1, a)"),
        ("SELECT s.f(1)", "SELECT s.f(1)"),
        ("SELECT count(*)", "SELECT count(*)"),
        ("SELECT f(a ORDER BY b)", "SELECT f(a ORDER BY b)"),
        // ALL 是聚合调用的噪音词，AST 不记录，canonical 去掉。
        ("SELECT count(ALL x)", "SELECT count(x)"),
        // 括号在 AST 中无节点，canonical 去掉。
        ("SELECT (a AND b)", "SELECT a AND b"),
    ];
    for (src, want) in cases {
        let tree = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

#[test]
fn parse_unparse_parse_ast_isomorphic_with_spans() {
    // canonical 输入：unparse 输出与输入逐字节一致，因此 AST（含字节位置）
    // 必须完全同构。
    let cases = [
        "SELECT a AND b OR c",
        "SELECT a OR b AND c",
        "SELECT a AND b AND c",
        "SELECT a AND b OR c AND d",
        "SELECT NOT a AND b",
        "SELECT NOT (a AND b)",
        "SELECT NOT a IS NULL",
        "SELECT a IS NULL",
        "SELECT a IS NOT NULL",
        "SELECT a IN (1, 2)",
        "SELECT a NOT IN (1)",
        "SELECT a BETWEEN 1 AND 2",
        "SELECT a NOT BETWEEN 1 AND 2",
        "SELECT a BETWEEN SYMMETRIC 1 AND 2",
        "SELECT a NOT BETWEEN SYMMETRIC 1 AND 2",
        "SELECT a LIKE 'x%'",
        "SELECT a NOT LIKE 'x%'",
        "SELECT a ILIKE 'x%'",
        "SELECT a NOT ILIKE 'x%'",
        "SELECT a LIKE 'x%' ESCAPE '!'",
        "SELECT a NOT LIKE 'x%' ESCAPE '!'",
        "SELECT 1 + 2 * 3",
        "SELECT (1 + 2) * 3",
        "SELECT 1 - 2 - 3",
        "SELECT 1 / 2 % 3",
        "SELECT -1",
        "SELECT -1.5",
        "SELECT +1",
        "SELECT -a",
        "SELECT -(a + b)",
        "SELECT a = b IS NULL",
        "SELECT a AND b AS c",
        "SELECT f()",
        "SELECT f(1, a)",
        "SELECT s.f(1)",
        "SELECT count(*)",
        "SELECT f(a ORDER BY b)",
        "SELECT * FROM t WHERE a AND b OR NOT c IS NULL",
        "SELECT * FROM t WHERE a IN (1, 2) AND b BETWEEN 1 AND 3",
        "SELECT * FROM t WHERE a LIKE 'x%' ESCAPE '!'",
        "SELECT a + b * c FROM t GROUP BY a HAVING count(*) > 1 ORDER BY a + 1 LIMIT 1 + 2",
    ];
    for src in cases {
        let first = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        let sql = unparse(&first);
        assert_eq!(sql, src, "canonical form mismatch for {src:?}");
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?} -> {sql:?}");
    }
}

#[test]
fn malformed_expression_spans() {
    // WHERE 上下文避免 `AND` 被当作裸别名（BareColLabel）。
    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a AND");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 27));

    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a IN");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 26));

    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a IS");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 26));

    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a BETWEEN 1 AND");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (34, 37));

    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a LIKE 'x' ESCAPE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (33, 39));

    let (msg, start, end) = syntax_error("SELECT NOT");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 10));

    let (msg, start, end) = syntax_error("SELECT f(");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (8, 9));
}

#[test]
fn explicit_rejects_for_unsupported_expression_forms() {
    // FILTER / OVER / WITHIN GROUP / 聚合 DISTINCT / VARIADIC。
    let (msg, start, end) = syntax_error("SELECT f(x) FILTER (WHERE y)");
    assert_eq!(msg, "FILTER clause is not supported");
    assert_eq!((start, end), (12, 18));

    let (msg, start, end) = syntax_error("SELECT f(x) OVER (PARTITION BY y)");
    assert_eq!(msg, "OVER clause is not supported");
    assert_eq!((start, end), (12, 16));

    let (msg, start, end) = syntax_error("SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY x)");
    assert_eq!(msg, "WITHIN GROUP is not supported");
    assert_eq!((start, end), (28, 34));

    let (msg, start, end) = syntax_error("SELECT f(DISTINCT x)");
    assert_eq!(msg, "aggregate DISTINCT is not supported");
    assert_eq!((start, end), (9, 17));

    let (msg, start, end) = syntax_error("SELECT f(VARIADIC x)");
    assert_eq!(msg, "VARIADIC function arguments are not supported");
    assert_eq!((start, end), (9, 17));

    // SQL 特殊函数语法（COALESCE/EXTRACT 等）与 JSON 聚合；CAST 已直译
    // （见 tests/pg_case_cast_roundtrip.rs），因此负例改用 COALESCE。
    let (msg, start, _) = syntax_error("SELECT COALESCE(x, y)");
    assert_eq!(
        msg,
        "SQL function syntax is not supported (only generic function calls and CAST)"
    );
    assert_eq!(start, 7);

    // IN (subquery) 自第九片起支持（SubLink ANY）；细节见
    // tests/pg_cte_subquery_roundtrip.rs。
    parse("SELECT a IN (SELECT 1)").expect("IN subquery should parse");

    // 命名实参。
    let (msg, _, _) = syntax_error("SELECT f(a => 1)");
    assert_eq!(msg, "named function arguments are not supported");

    // 仍未翻译的 a_expr 运算符/谓词族继续显式拒绝。
    // （`^` / `IS TRUE` 族 / `::` / CASE / CAST 已自第十一片直译，见
    // tests/pg_case_cast_roundtrip.rs。）
    let (msg, _, _) = syntax_error("SELECT a SIMILAR TO b");
    assert_eq!(msg, "a_expr form is not supported");
    let (msg, _, _) = syntax_error("SELECT a IS DISTINCT FROM b");
    assert_eq!(msg, "a_expr form is not supported");
    let (msg, _, _) = syntax_error("SELECT a::real");
    assert_eq!(msg, "floating-point types are not supported");

    // FROM 里的函数表仍是拒绝面（不因函数调用直译而放开）。
    let (msg, start, _) = syntax_error("SELECT * FROM f()");
    assert_eq!(msg, "function in FROM is not supported");
    assert_eq!(start, 14);
}
