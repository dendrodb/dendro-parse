//! PP10b 第十一片 golden：`CASE` / `CAST`/`::` / `COLLATE` / 行构造器 /
//! 类型化字面量 / `IS [NOT] TRUE|FALSE|UNKNOWN` / `^`。
//!
//! 断言口径（与上游 PG 16 `gram.y`/`parsenodes.h` 对齐）：
//! - `CaseExpr`：`arg`（简单形态）/ `args`（`CaseWhen` 列表）/ `defresult` /
//!   `location = @1`（`CASE`）；`CaseWhen.location = @1`（`WHEN`）；
//! - `TypeCast`：`arg` / `typeName` / `location`。三种书写形态只靠 `location`
//!   相对参数位置区分：`CAST(...)` 在参数之前、`expr::type` 在之后、类型化
//!   字面量与字符串常量同位置；unparse 按形态重建以保住字节位置；
//! - `CollateClause`：`arg` / `collname`（`any_name` 字符串列表）/ `location`
//!   （`COLLATE` 关键字）；优先级高于算术、低于 `::`；
//! - `RowExpr`：显式 `ROW(…)` → `RowFormat::ExplicitCall`，隐式 `(a, b)` →
//!   `ImplicitCast`；`row_typeid = 0`、`colnames` 为空；`location = @1`；
//! - `BooleanTest`：六种 `IS [NOT] TRUE/FALSE/UNKNOWN`，`location = @2`（`IS`）；
//! - `^`：`A_Expr { Op, "^" }`，优先级在 `* / %` 之上、一元 `-` 之下，左结合。

use dendro_parse::pg::ast::{
    AExpr, AExprKind, BoolExprOp, BoolTestType, CaseExpr, CoercionForm, Node, NullTestType,
    ParseTree, ResTarget, SelectStmt, TypeCast,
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

fn case_expr(node: &Node) -> &CaseExpr {
    let Node::CaseExpr(c) = node else {
        panic!("expected CaseExpr, got {node:?}");
    };
    c
}

fn typecast(node: &Node) -> &TypeCast {
    let Node::TypeCast(t) = node else {
        panic!("expected TypeCast, got {node:?}");
    };
    t
}

fn column(node: &Node, name: &str) -> i32 {
    let Node::ColumnRef(c) = node else {
        panic!("expected ColumnRef, got {node:?}");
    };
    assert_eq!(c.fields, vec![Node::String(name.to_string())]);
    c.location
}

fn const_int(node: &Node) -> (i64, i32) {
    let Node::AConst(c) = node else {
        panic!("expected A_Const, got {node:?}");
    };
    (c.ival, c.location)
}

fn const_str(node: &Node) -> (&str, i32) {
    let Node::AConst(c) = node else {
        panic!("expected A_Const, got {node:?}");
    };
    (c.sval.as_deref().expect("string const"), c.location)
}

fn aexpr<'a>(node: &'a Node, name: &str, location: i32) -> &'a AExpr {
    let Node::AExpr(e) = node else {
        panic!("expected A_Expr, got {node:?}");
    };
    assert_eq!(e.kind, AExprKind::Op);
    assert_eq!(e.name, vec![Node::String(name.to_string())]);
    assert_eq!(e.location, location, "operator location");
    e
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected syntax error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

#[test]
fn searched_case_ast_and_locations() {
    let e = target_expr("SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END");
    let c = case_expr(&e);
    assert_eq!(c.casetype, 0);
    assert_eq!(c.casecollid, 0);
    assert!(c.arg.is_empty(), "searched CASE has no operand");
    assert_eq!(c.location, 7); // CASE
    assert_eq!(c.args.len(), 1);
    let Node::CaseWhen(w) = &c.args[0] else {
        panic!("expected CaseWhen, got {:?}", c.args[0]);
    };
    assert_eq!(w.location, 12); // WHEN
    let cmp = aexpr(&w.expr, ">", 19);
    assert_eq!(column(&cmp.lexpr, "a"), 17);
    assert_eq!(const_int(&cmp.rexpr), (1, 21));
    assert_eq!(const_str(&w.result), ("x", 28));
    assert_eq!(const_str(&c.defresult), ("y", 37));
}

#[test]
fn simple_case_with_multiple_when_arms() {
    let e = target_expr("SELECT CASE a WHEN 1 THEN 'one' WHEN 2 THEN 'two' ELSE 'many' END");
    let c = case_expr(&e);
    assert_eq!(c.location, 7);
    assert_eq!(column(&c.arg, "a"), 12);
    assert_eq!(c.args.len(), 2);
    let Node::CaseWhen(first) = &c.args[0] else {
        panic!("expected CaseWhen");
    };
    assert_eq!(first.location, 14);
    assert_eq!(const_int(&first.expr), (1, 19));
    assert_eq!(const_str(&first.result), ("one", 26));
    let Node::CaseWhen(second) = &c.args[1] else {
        panic!("expected CaseWhen");
    };
    assert_eq!(second.location, 32);
    assert_eq!(const_int(&second.expr), (2, 37));
    assert_eq!(const_str(&c.defresult), ("many", 55));

    // 无 ELSE：defresult 是 NULL（`Node::Empty`），与 ELSE NULL 不同。
    let e = target_expr("SELECT CASE WHEN a THEN b END");
    assert!(case_expr(&e).defresult.is_empty());
    let e = target_expr("SELECT CASE WHEN a THEN b ELSE NULL END");
    assert!(matches!(case_expr(&e).defresult.as_ref(), Node::AConst(c) if c.isnull));
}

#[test]
fn case_nesting_and_contexts() {
    // THEN/ELSE 里嵌套 CASE。
    let e = target_expr("SELECT CASE WHEN a THEN 1 ELSE CASE WHEN b THEN 2 ELSE 3 END END");
    let outer = case_expr(&e);
    assert_eq!(outer.args.len(), 1);
    let inner = case_expr(&outer.defresult);
    assert_eq!(inner.location, 31);
    assert_eq!(inner.args.len(), 1);
    let Node::CaseWhen(w) = &inner.args[0] else {
        panic!("expected CaseWhen");
    };
    assert_eq!(const_int(&w.result), (2, 48));
    assert_eq!(const_int(&inner.defresult), (3, 55));

    // WHERE / GROUP BY / HAVING / ORDER BY 上下文。
    let tree = parse(
        "SELECT count(*) FROM t WHERE CASE WHEN a THEN TRUE ELSE FALSE END \
         GROUP BY CASE a WHEN 1 THEN 2 ELSE 3 END \
         HAVING CASE WHEN b THEN 1 ELSE 0 END > 0 \
         ORDER BY CASE WHEN c THEN 1 ELSE 2 END",
    )
    .expect("CASE should work in WHERE/GROUP/HAVING/ORDER BY");
    let sel = select(&tree);
    assert_eq!(case_expr(sel.where_clause.as_ref()).args.len(), 1);
    assert_eq!(case_expr(&sel.group_clause[0]).args.len(), 1);
    let Node::AExpr(having) = sel.having_clause.as_ref() else {
        panic!("expected A_Expr in HAVING");
    };
    assert!(matches!(having.lexpr.as_ref(), Node::CaseExpr(_)));
    let Node::SortBy(sb) = &sel.sort_clause[0] else {
        panic!("expected SortBy");
    };
    assert!(matches!(sb.node.as_ref(), Node::CaseExpr(_)));

    // CASE 是原子表达式：与算术/比较正常结合。
    let e = target_expr("SELECT CASE WHEN a THEN 1 ELSE 2 END + 1");
    let add = aexpr(&e, "+", 37);
    assert!(matches!(add.lexpr.as_ref(), Node::CaseExpr(_)));
    assert_eq!(const_int(&add.rexpr), (1, 39));
}

#[test]
fn cast_forms_share_typecast_node() {
    // CAST(...)：location = @1（CAST 关键字，参数之前）。
    let e = target_expr("SELECT CAST(a AS INTEGER)");
    let t = typecast(&e);
    assert_eq!(t.location, 7);
    assert_eq!(column(&t.arg, "a"), 12);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "int4"]));
    assert_eq!(t.type_name.location, 17);

    // expr::type：location = @2（`::`，参数之后）。
    let e = target_expr("SELECT a::INTEGER");
    let t = typecast(&e);
    assert_eq!(t.location, 8);
    assert_eq!(column(&t.arg, "a"), 7);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "int4"]));
    assert_eq!(t.type_name.location, 10);

    // 同一个 TypeName 白名单：VARCHAR(n) / NUMERIC(p, s) / TIMESTAMP(p) / TEXT。
    let e = target_expr("SELECT CAST(a AS VARCHAR(10))");
    let t = typecast(&e);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "varchar"]));
    assert_eq!(t.type_name.typmods.len(), 1);
    assert_eq!(const_int(&t.type_name.typmods[0]), (10, 25));

    let e = target_expr("SELECT a::NUMERIC(10, 2)");
    let t = typecast(&e);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "numeric"]));
    assert_eq!(const_int(&t.type_name.typmods[0]), (10, 18));
    assert_eq!(const_int(&t.type_name.typmods[1]), (2, 22));

    let e = target_expr("SELECT CAST(a AS TIMESTAMP(3))");
    let t = typecast(&e);
    assert_eq!(
        t.type_name.name_parts(),
        Some(vec!["pg_catalog", "timestamp"])
    );
    assert_eq!(const_int(&t.type_name.typmods[0]), (3, 27));

    let e = target_expr("SELECT CAST(a AS TEXT)");
    assert_eq!(typecast(&e).type_name.name_parts(), Some(vec!["text"]));

    // 链式：内层 CAST（location 在参数前）+ 外层 `::`（location 在参数后）。
    let e = target_expr("SELECT CAST(a AS INTEGER)::TEXT");
    let outer = typecast(&e);
    assert_eq!(outer.location, 25);
    assert_eq!(outer.type_name.name_parts(), Some(vec!["text"]));
    assert_eq!(typecast(&outer.arg).location, 7);
}

#[test]
fn typecast_precedence_interactions() {
    // `::` 比二元算术紧。
    let e = target_expr("SELECT a + b::INTEGER");
    let add = aexpr(&e, "+", 9);
    assert_eq!(column(&add.lexpr, "a"), 7);
    assert_eq!(typecast(&add.rexpr).location, 12);

    // 括号把整个加法转到 `::` 左侧。
    let e = target_expr("SELECT (a + b)::INTEGER");
    let t = typecast(&e);
    assert_eq!(t.location, 14);
    aexpr(&t.arg, "+", 10);

    // `::` 比 `^` 紧；`^` 比一元 `-` 松（-1::INTEGER = -(1::INTEGER)）。
    let e = target_expr("SELECT a::INTEGER ^ b");
    let pow = aexpr(&e, "^", 18);
    assert_eq!(typecast(&pow.lexpr).location, 8);
    assert_eq!(column(&pow.rexpr, "b"), 20);

    let e = target_expr("SELECT -1::INTEGER");
    let neg = aexpr(&e, "-", 7);
    assert!(neg.lexpr.is_empty());
    let t = typecast(&neg.rexpr);
    assert_eq!(t.location, 9);
    assert_eq!(const_int(&t.arg), (1, 8));

    // b_expr 侧（BETWEEN 下界）同样支持 `::`。
    let e = target_expr("SELECT a BETWEEN 1::INTEGER AND 3");
    let Node::AExpr(between) = &e else {
        panic!("expected BETWEEN");
    };
    let Node::List(items) = between.rexpr.as_ref() else {
        panic!("expected BETWEEN list");
    };
    assert_eq!(typecast(&items[0]).location, 18);
}

#[test]
fn collate_ast_and_precedence() {
    let e = target_expr("SELECT a COLLATE c");
    let Node::CollateClause(c) = &e else {
        panic!("expected CollateClause, got {e:?}");
    };
    assert_eq!(c.location, 9); // COLLATE
    assert_eq!(column(&c.arg, "a"), 7);
    assert_eq!(c.collname, vec![Node::String("c".to_string())]);

    // 限定排序规则名（any_name：ColId attrs）。
    let e = target_expr("SELECT a COLLATE s.c = b");
    let cmp = aexpr(&e, "=", 21);
    let Node::CollateClause(c) = cmp.lexpr.as_ref() else {
        panic!("expected CollateClause");
    };
    assert_eq!(
        c.collname,
        vec![Node::String("s".into()), Node::String("c".into())]
    );

    // COLLATE 左结合；比算术紧。
    let e = target_expr("SELECT a COLLATE c COLLATE d");
    let Node::CollateClause(outer) = &e else {
        panic!("expected CollateClause");
    };
    assert_eq!(outer.location, 19);
    let Node::CollateClause(inner) = outer.arg.as_ref() else {
        panic!("expected nested CollateClause");
    };
    assert_eq!(inner.location, 9);

    let e = target_expr("SELECT a COLLATE c + b");
    let add = aexpr(&e, "+", 19);
    assert!(matches!(add.lexpr.as_ref(), Node::CollateClause(_)));

    // 双引号名经词法器 downcase（已知词法偏差）：AST 记为小写 `c`。
    assert_eq!(
        parse("SELECT a COLLATE \"C\"").unwrap(),
        parse("SELECT a COLLATE c").unwrap()
    );
}

#[test]
fn row_expressions_ast() {
    // 显式 ROW(…)：RowFormat = ExplicitCall。
    let e = target_expr("SELECT ROW(1, 2)");
    let Node::RowExpr(r) = &e else {
        panic!("expected RowExpr, got {e:?}");
    };
    assert_eq!(r.row_format, CoercionForm::ExplicitCall);
    assert_eq!(r.row_typeid, 0);
    assert!(r.colnames.is_empty());
    assert_eq!(r.location, 7);
    assert_eq!(const_int(&r.args[0]), (1, 11));
    assert_eq!(const_int(&r.args[1]), (2, 14));

    // ROW() 空行；单元素行必须显式 ROW。
    let e = target_expr("SELECT ROW()");
    let Node::RowExpr(r) = &e else {
        panic!("expected RowExpr");
    };
    assert!(r.args.is_empty());
    assert_eq!(r.row_format, CoercionForm::ExplicitCall);
    let e = target_expr("SELECT ROW(1)");
    let Node::RowExpr(r) = &e else {
        panic!("expected RowExpr, got {e:?}");
    };
    assert_eq!(r.args.len(), 1);

    // 隐式行 (a, b)：RowFormat = ImplicitCast，出现在比较/IS NULL 两侧。
    let e = target_expr("SELECT (a, b) = (c, d)");
    let cmp = aexpr(&e, "=", 14);
    let Node::RowExpr(lhs) = cmp.lexpr.as_ref() else {
        panic!("expected RowExpr lhs");
    };
    let Node::RowExpr(rhs) = cmp.rexpr.as_ref() else {
        panic!("expected RowExpr rhs");
    };
    assert_eq!(lhs.row_format, CoercionForm::ImplicitCast);
    assert_eq!(rhs.row_format, CoercionForm::ImplicitCast);
    assert_eq!(lhs.location, 7);
    assert_eq!(rhs.location, 16);

    let e = target_expr("SELECT (a, b) IS NULL");
    let Node::NullTest(n) = &e else {
        panic!("expected NullTest");
    };
    assert_eq!(n.nulltesttype, NullTestType::IsNull);
    assert_eq!(n.location, 14);
    assert!(matches!(n.arg.as_ref(), Node::RowExpr(r)
        if r.row_format == CoercionForm::ImplicitCast && r.args.len() == 2));

    // 行构造器可作 IN 列表元素。
    let e = target_expr("SELECT a IN (ROW(1, 2))");
    let Node::AExpr(in_expr) = &e else {
        panic!("expected IN");
    };
    assert!(matches!(in_expr.rexpr.as_ref(), Node::List(items) if items.len() == 1));
}

#[test]
fn typed_literals_ast_and_locations() {
    // DATE '…'：func_name Sconst 形态（date 不是关键字 → IDENT）。
    let e = target_expr("SELECT DATE '2020-01-01'");
    let t = typecast(&e);
    assert_eq!(t.location, 12); // 与字符串常量同位置
    assert_eq!(t.type_name.name_parts(), Some(vec!["date"]));
    assert_eq!(t.type_name.location, 7);
    assert_eq!(const_str(&t.arg), ("2020-01-01", 12));

    // TIMESTAMP '…'：ConstDatetime → pg_catalog.timestamp。
    let e = target_expr("SELECT TIMESTAMP '2020-01-01 00:00:00'");
    let t = typecast(&e);
    assert_eq!(t.location, 17);
    assert_eq!(
        t.type_name.name_parts(),
        Some(vec!["pg_catalog", "timestamp"])
    );
    assert_eq!(t.type_name.location, 7);
    assert_eq!(const_str(&t.arg), ("2020-01-01 00:00:00", 17));

    // TIMESTAMP(p) / NUMERIC(p, s) / VARCHAR 的类型化字面量保留 typmod。
    let e = target_expr("SELECT TIMESTAMP(3) '2020-01-01 00:00:00'");
    let t = typecast(&e);
    assert_eq!(t.location, 20);
    assert_eq!(const_int(&t.type_name.typmods[0]), (3, 17));

    let e = target_expr("SELECT NUMERIC(10, 2) '1.5'");
    let t = typecast(&e);
    assert_eq!(t.location, 22);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "numeric"]));
    assert_eq!(const_int(&t.type_name.typmods[0]), (10, 15));
    assert_eq!(const_str(&t.arg), ("1.5", 22));

    let e = target_expr("SELECT VARCHAR 'x'");
    let t = typecast(&e);
    assert_eq!(t.type_name.name_parts(), Some(vec!["pg_catalog", "varchar"]));
    assert_eq!(const_str(&t.arg), ("x", 15));

    // text/bool/uuid 走 GenericType 白名单（func_name Sconst）。
    let e = target_expr("SELECT text 'x'");
    let t = typecast(&e);
    assert_eq!(t.type_name.name_parts(), Some(vec!["text"]));
    assert_eq!(t.type_name.location, 7);

    // INT '5' 的 AST 与 INTEGER '5' 仅字面量位置不同（拼写长度改变偏移），
    // canonical 文本统一为 INTEGER '5'。
    assert_eq!(
        unparse(&parse("SELECT INT '5'").unwrap()),
        "SELECT INTEGER '5'"
    );
    assert!(parse("SELECT INTEGER '5'").is_ok());
}

#[test]
fn boolean_tests_ast_and_precedence() {
    let cases = [
        ("SELECT a IS TRUE", BoolTestType::IsTrue),
        ("SELECT a IS NOT TRUE", BoolTestType::IsNotTrue),
        ("SELECT a IS FALSE", BoolTestType::IsFalse),
        ("SELECT a IS NOT FALSE", BoolTestType::IsNotFalse),
        ("SELECT a IS UNKNOWN", BoolTestType::IsUnknown),
        ("SELECT a IS NOT UNKNOWN", BoolTestType::IsNotUnknown),
    ];
    for (src, want) in cases {
        let e = target_expr(src);
        let Node::BooleanTest(b) = &e else {
            panic!("expected BooleanTest for {src:?}, got {e:?}");
        };
        assert_eq!(b.booltesttype, want, "{src:?}");
        assert_eq!(b.location, 9, "{src:?}"); // IS
        assert_eq!(column(&b.arg, "a"), 7, "{src:?}");
    }

    // IS 比 NOT 紧：NOT a IS TRUE → NOT(BooleanTest)。
    let e = target_expr("SELECT NOT a IS TRUE AND b");
    let Node::BoolExpr(and) = &e else {
        panic!("expected BoolExpr");
    };
    assert_eq!(and.boolop, BoolExprOp::And);
    assert_eq!(and.location, 21);
    let Node::BoolExpr(not) = &and.args[0] else {
        panic!("expected BoolExpr NOT");
    };
    assert_eq!(not.boolop, BoolExprOp::Not);
    assert!(matches!(&not.args[0], Node::BooleanTest(b) if b.location == 13));

    // CAST(...) IS NOT FALSE 组合。
    let e = target_expr("SELECT CAST(a AS BOOLEAN) IS NOT FALSE");
    let Node::BooleanTest(b) = &e else {
        panic!("expected BooleanTest");
    };
    assert_eq!(b.booltesttype, BoolTestType::IsNotFalse);
    assert_eq!(b.location, 26);
    assert_eq!(typecast(&b.arg).location, 7);
}

#[test]
fn exponent_operator_precedence_and_associativity() {
    // 左结合：(2 ^ 3) ^ 4。
    let e = target_expr("SELECT 2 ^ 3 ^ 4");
    let outer = aexpr(&e, "^", 13);
    let inner = aexpr(&outer.lexpr, "^", 9);
    assert_eq!(const_int(&inner.lexpr), (2, 7));
    assert_eq!(const_int(&inner.rexpr), (3, 11));
    assert_eq!(const_int(&outer.rexpr), (4, 15));

    // ^ 比 * / % 紧、比一元 - 松。
    let e = target_expr("SELECT 2 * 3 ^ 4");
    let mul = aexpr(&e, "*", 9);
    aexpr(&mul.rexpr, "^", 13);

    let e = target_expr("SELECT 2 ^ 3 + 4");
    let add = aexpr(&e, "+", 13);
    aexpr(&add.lexpr, "^", 9);

    let e = target_expr("SELECT -2 ^ 2");
    let pow = aexpr(&e, "^", 10);
    assert_eq!(const_int(&pow.lexpr), (-2, 7)); // do_negate 折叠
    assert_eq!(const_int(&pow.rexpr), (2, 12));

    // b_expr 的 ^（BETWEEN 下界）。
    let e = target_expr("SELECT a BETWEEN 2 ^ 3 AND 10");
    let Node::AExpr(between) = &e else {
        panic!("expected BETWEEN");
    };
    let Node::List(items) = between.rexpr.as_ref() else {
        panic!("expected BETWEEN list");
    };
    aexpr(&items[0], "^", 19);
}

#[test]
fn canonical_unparse_text() {
    let cases = [
        (
            "SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END",
            "SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END",
        ),
        (
            "SELECT CASE a WHEN 1 THEN 'one' WHEN 2 THEN 'two' ELSE 'many' END",
            "SELECT CASE a WHEN 1 THEN 'one' WHEN 2 THEN 'two' ELSE 'many' END",
        ),
        (
            "SELECT CASE WHEN a THEN b END",
            "SELECT CASE WHEN a THEN b END",
        ),
        // CAST / :: 保留书写形态（location 不同），类型名 canonical 化。
        ("SELECT CAST(a AS INTEGER)", "SELECT CAST(a AS INTEGER)"),
        ("SELECT CAST(a AS int)", "SELECT CAST(a AS INTEGER)"),
        ("SELECT CAST(a AS INT)", "SELECT CAST(a AS INTEGER)"),
        ("SELECT a::INTEGER", "SELECT a::INTEGER"),
        ("SELECT a::int", "SELECT a::INTEGER"),
        ("SELECT a::int::TEXT", "SELECT a::INTEGER::TEXT"),
        ("SELECT CAST(a AS INTEGER)::TEXT", "SELECT CAST(a AS INTEGER)::TEXT"),
        ("SELECT (a + b)::INTEGER", "SELECT (a + b)::INTEGER"),
        ("SELECT -1::INTEGER", "SELECT -1::INTEGER"),
        // 类型化字面量保留前缀形态。
        ("SELECT DATE '2020-01-01'", "SELECT DATE '2020-01-01'"),
        ("SELECT INTEGER '5'", "SELECT INTEGER '5'"),
        ("SELECT INT '5'", "SELECT INTEGER '5'"),
        ("SELECT text 'x'", "SELECT TEXT 'x'"),
        ("SELECT VARCHAR 'x'", "SELECT VARCHAR 'x'"),
        (
            "SELECT NUMERIC(10,2) '1.5'",
            "SELECT NUMERIC(10, 2) '1.5'",
        ),
        // COLLATE：双引号名经词法器折叠为小写。
        ("SELECT a COLLATE c", "SELECT a COLLATE c"),
        ("SELECT a COLLATE \"C\"", "SELECT a COLLATE c"),
        ("SELECT a COLLATE s.c = b", "SELECT a COLLATE s.c = b"),
        // 行构造器：显式/隐式形态不同，空格 canonical 化。
        ("SELECT ROW(1,2)", "SELECT ROW(1, 2)"),
        ("SELECT ROW()", "SELECT ROW()"),
        ("SELECT (a,b)=(c,d)", "SELECT (a, b) = (c, d)"),
        ("SELECT (a, b) IS NULL", "SELECT (a, b) IS NULL"),
        // IS [NOT] TRUE/FALSE/UNKNOWN。
        ("SELECT a IS TRUE", "SELECT a IS TRUE"),
        ("SELECT a IS NOT UNKNOWN", "SELECT a IS NOT UNKNOWN"),
        // ^ 左结合：冗余括号被去掉。
        ("SELECT 2 ^ 3 ^ 4", "SELECT 2 ^ 3 ^ 4"),
        ("SELECT (2 ^ 3) ^ 4", "SELECT 2 ^ 3 ^ 4"),
        ("SELECT 2^3", "SELECT 2 ^ 3"),
        // 括号在 AST 中无节点，canonical 去掉。
        ("SELECT (a IS TRUE)", "SELECT a IS TRUE"),
        ("SELECT (CASE WHEN a THEN 1 END)", "SELECT CASE WHEN a THEN 1 END"),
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
        "SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END",
        "SELECT CASE WHEN a = 1 THEN 'one' WHEN a = 2 THEN 'two' ELSE 'many' END",
        "SELECT CASE a WHEN 1 THEN 'one' ELSE 'other' END",
        "SELECT CASE WHEN a THEN 1 ELSE CASE WHEN b THEN 2 ELSE 3 END END",
        "SELECT CASE WHEN a THEN b END",
        "SELECT CASE WHEN a THEN b ELSE NULL END",
        "SELECT CAST(a AS INTEGER)",
        "SELECT CAST(a AS VARCHAR(10))",
        "SELECT CAST(a AS TIMESTAMP(3))",
        "SELECT CAST('2020-01-01' AS DATE)",
        "SELECT CAST(1 + 2 AS NUMERIC(10, 2))",
        "SELECT CAST(a AS INTEGER)::TEXT",
        "SELECT a::INTEGER",
        "SELECT a::INTEGER::TEXT",
        "SELECT a::NUMERIC(10, 2)",
        "SELECT (a + b)::INTEGER",
        "SELECT a + b::INTEGER",
        "SELECT -1::INTEGER",
        "SELECT a::INTEGER ^ b",
        "SELECT CASE WHEN a THEN 1 END::INTEGER",
        "SELECT ROW(1, 2)::TEXT",
        "SELECT a BETWEEN 1::INTEGER AND 3",
        "SELECT a COLLATE c",
        "SELECT a COLLATE c = b",
        "SELECT a COLLATE c COLLATE d",
        "SELECT a COLLATE s.c = b",
        "SELECT a COLLATE c + b",
        "SELECT ROW(1, 2)",
        "SELECT ROW()",
        "SELECT ROW(1)",
        "SELECT ROW(a, b) = ROW(c, d)",
        "SELECT (a, b) = (c, d)",
        "SELECT (a, b) IS NULL",
        "SELECT a IN (ROW(1, 2))",
        "SELECT DATE '2020-01-01'",
        "SELECT TIMESTAMP '2020-01-01 00:00:00'",
        "SELECT TIMESTAMP(3) '2020-01-01 00:00:00'",
        "SELECT NUMERIC(10, 2) '1.5'",
        "SELECT VARCHAR 'x'",
        "SELECT TEXT 'x'",
        "SELECT INTEGER '5'",
        "SELECT a IS TRUE",
        "SELECT a IS NOT TRUE",
        "SELECT a IS FALSE",
        "SELECT a IS NOT FALSE",
        "SELECT a IS UNKNOWN",
        "SELECT a IS NOT UNKNOWN",
        "SELECT NOT a IS TRUE AND b",
        "SELECT CAST(a AS BOOLEAN) IS NOT FALSE",
        "SELECT 2 ^ 3 ^ 4",
        "SELECT 2 * 3 ^ 4",
        "SELECT 2 ^ 3 + 4",
        "SELECT -2 ^ 2",
        "SELECT a BETWEEN 2 ^ 3 AND 10",
        "SELECT * FROM t WHERE CASE WHEN a THEN b ELSE c END = 1",
        "SELECT count(*) FROM t GROUP BY CASE WHEN a THEN 1 ELSE 2 END HAVING CASE WHEN b THEN 1 ELSE 0 END > 0",
        "SELECT 1 ORDER BY CASE WHEN a THEN 1 ELSE 2 END",
        "SELECT a FROM t WHERE b::INTEGER = c AND (d, e) IS NOT NULL",
        "SELECT CASE WHEN a THEN 1 ELSE 2 END AS x, b COLLATE c, ROW(1, 2) FROM t",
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
fn malformed_case_cast_collate_row_spans() {
    let (msg, start, end) = syntax_error("SELECT CAST(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (13, 14));

    let (msg, start, end) = syntax_error("SELECT CAST(a AS)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 17));

    let (msg, start, end) = syntax_error("SELECT a::");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (8, 10));

    let (msg, start, end) = syntax_error("SELECT CASE END");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (12, 15));

    let (msg, start, end) = syntax_error("SELECT CASE WHEN a THEN END");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 27));

    let (msg, start, end) = syntax_error("SELECT CASE a END");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 17));

    let (msg, start, end) = syntax_error("SELECT a IS NOT");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (12, 15));

    let (msg, start, end) = syntax_error("SELECT ROW(");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (10, 11));

    let (msg, start, end) = syntax_error("SELECT a ^");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 10));

    // COLLATE 是保留字：`SELECT a COLLATE` 被解析成别名 `AS collate`（与上游同），
    // 缺右操作数时才是语法错误。
    assert!(parse("SELECT a COLLATE").is_ok());
}

#[test]
fn explicit_rejects_for_unsupported_types_and_forms() {
    // 不支持的类型名（CAST / :: 共用 Typename 白名单）。
    let (msg, start, end) = syntax_error("SELECT a::real");
    assert_eq!(msg, "floating-point types are not supported");
    assert_eq!((start, end), (10, 14));

    let (msg, start, end) = syntax_error("SELECT a::mytype");
    assert_eq!(msg, "type name is not supported");
    assert_eq!((start, end), (10, 16));

    let (msg, start, end) = syntax_error("SELECT CAST(a AS int[])");
    assert_eq!(msg, "array types are not supported");
    assert_eq!((start, end), (20, 21));

    // 类型化字面量：仅白名单类型；INTERVAL/BIT/TIME 与非白名单名显式拒绝。
    let (msg, start, end) = syntax_error("SELECT INTERVAL '1 day'");
    assert_eq!(msg, "INTERVAL types are not supported");
    assert_eq!((start, end), (7, 15));

    let (msg, start, end) = syntax_error("SELECT BIT '1'");
    assert_eq!(msg, "BIT types are not supported");
    assert_eq!((start, end), (7, 14));

    let (msg, start, end) = syntax_error("SELECT TIME '10:00'");
    assert_eq!(msg, "TIME types are not supported");
    assert_eq!((start, end), (7, 11));

    let (msg, start, end) = syntax_error("SELECT mytype 'x'");
    assert_eq!(msg, "typed literal type is not supported");
    assert_eq!((start, end), (7, 13));

    let (msg, start, end) = syntax_error("SELECT text(1) 'x'");
    assert_eq!(msg, "type modifier in typed literal is not supported");
    assert_eq!((start, end), (7, 11));

    // 其余 SQL 特殊函数语法仍拒绝（CAST 已放开）。
    let (msg, start, end) = syntax_error("SELECT COALESCE(a, b)");
    assert_eq!(
        msg,
        "SQL function syntax is not supported (only generic function calls and CAST)"
    );
    assert_eq!((start, end), (7, 21));

    // SIMILAR TO / IS DISTINCT FROM 等表达式族仍显式拒绝。
    let (msg, _, _) = syntax_error("SELECT a SIMILAR TO b");
    assert_eq!(msg, "a_expr form is not supported");
    let (msg, _, _) = syntax_error("SELECT a IS DISTINCT FROM b");
    assert_eq!(msg, "a_expr form is not supported");
}
