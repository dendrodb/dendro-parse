//! MySQL WHERE 表达式片 golden：比较 / AND-OR-NOT / 括号 / IS NULL / IN /
//! BETWEEN / LIKE 的 AST 形状、字节位置、优先级、canonical roundtrip 与
//! 负例 span / 显式 Unsupported。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 703–704、708–723、731–734、
//! 741–742、669/672/673、692–693 等）。

use dendro_parse::dialect::my::ast::{
    BetweenExpr, BinaryOperationExpr, Expr, IsNullExpr, Op, ParenthesesExpr,
    PatternInExpr, PatternLikeOrIlikeExpr, ParseTree, SelectField, SelectStmt, Statement,
    UnaryOperationExpr, Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn first_field(tree: &ParseTree) -> &SelectField {
    let s = only_select(tree);
    assert_eq!(s.fields.fields.len(), 1, "expected one field: {s:?}");
    &s.fields.fields[0]
}

fn field_expr(tree: &ParseTree) -> &Expr {
    first_field(tree).expr.as_ref().expect("field expression")
}

fn binary(e: &Expr) -> &BinaryOperationExpr {
    match e {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
}

fn value(e: &Expr) -> (&Value, usize) {
    match e {
        Expr::ValueExpr(v) => (&v.value, v.offset),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
}

fn column(e: &Expr) -> (&str, usize) {
    match e {
        Expr::ColumnNameExpr(c) => (&c.name.name, c.offset),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：只保证规范化后是稳定不动点（offset 随空白/引号长度
/// 变化，首轮 AST 与规范化 AST 不逐值比较位置）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

#[test]
fn where_clause_ast_and_offsets() {
    let t = parse_ok("SELECT col FROM t WHERE a = 1 AND b < 2");
    let s = only_select(&t);
    // 列投影与 FROM 已有覆盖；这里聚焦 WHERE。
    assert_eq!(column(s.fields.fields[0].expr.as_ref().unwrap()), ("col", 7));
    let w = s.where_clause.as_ref().expect("WHERE");
    let top = binary(w);
    assert_eq!(top.op, Op::LogicAnd);
    assert_eq!(top.offset, 24);

    let l = binary(&top.l);
    assert_eq!(l.op, Op::Eq);
    assert_eq!(l.offset, 24);
    assert_eq!(column(&l.l), ("a", 24));
    assert_eq!(value(&l.r), (&Value::Int(1), 28));

    let r = binary(&top.r);
    assert_eq!(r.op, Op::Lt);
    assert_eq!(r.offset, 34);
    assert_eq!(column(&r.l), ("b", 34));
    assert_eq!(value(&r.r), (&Value::Int(2), 38));
}

#[test]
fn comparison_operator_mapping() {
    for (sql, expected) in [
        ("SELECT a = 1", Op::Eq),
        ("SELECT a <> 1", Op::Ne),
        ("SELECT a != 1", Op::Ne),
        ("SELECT a < 1", Op::Lt),
        ("SELECT a <= 1", Op::Le),
        ("SELECT a > 1", Op::Gt),
        ("SELECT a >= 1", Op::Ge),
        ("SELECT a <=> 1", Op::NullEq),
    ] {
        let t = parse_ok(sql);
        let b = binary(field_expr(&t));
        assert_eq!(b.op, expected, "wrong op for {sql:?}");
        assert_eq!(b.offset, 7, "wrong lhs offset for {sql:?}");
        assert_eq!(column(&b.l), ("a", 7));
        assert_eq!(value(&b.r).0, &Value::Int(1));
    }
}

#[test]
fn boolean_precedence() {
    // OR 是顶层，AND 更紧：a = 1 AND b = 2 OR c = 3
    let t = parse_ok("SELECT a = 1 AND b = 2 OR c = 3");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::LogicOr);
    assert_eq!(binary(&top.l).op, Op::LogicAnd);
    assert_eq!(binary(&top.r).op, Op::Eq);

    // `NOT a = 1` → NOT (a = 1)：内层 `Expression: BoolPri` 无规则优先级，
    // 遇 `=` 默认移进比较；`NOT Expression` 的 `%prec not` 只在 `NOT a AND b`
    // 这类边界上裁决为归约（→ (NOT a) AND b）。
    let t = parse_ok("SELECT NOT a = 1");
    match field_expr(&t) {
        Expr::UnaryOperationExpr(u) => {
            assert_eq!(u.op, Op::Not);
            assert_eq!(u.offset, 7);
            assert_eq!(binary(&u.v).op, Op::Eq);
        }
        other => panic!("expected NOT(comparison), got {other:?}"),
    }

    // NOT 比 AND 紧：NOT a AND b → (NOT a) AND b
    let t = parse_ok("SELECT NOT a AND b");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::LogicAnd);
    assert!(matches!(top.l.as_ref(), Expr::UnaryOperationExpr(_)));
    assert_eq!(column(&top.r), ("b", 17));

    // 括号改变结合：a = 1 AND (b = 2 OR c = 3)
    let t = parse_ok("SELECT a = 1 AND (b = 2 OR c = 3)");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::LogicAnd);
    match top.r.as_ref() {
        Expr::ParenthesesExpr(p) => {
            assert_eq!(p.offset, 17);
            assert_eq!(binary(&p.expr).op, Op::LogicOr);
        }
        other => panic!("expected parenthesized OR, got {other:?}"),
    }

    // 比较是左结合：a = b = 1 → (a = b) = 1
    let t = parse_ok("SELECT a = b = 1");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::Eq);
    assert_eq!(binary(&top.l).op, Op::Eq);
    assert_eq!(value(&top.r), (&Value::Int(1), 15));

    // AND/OR 都是左结合：a AND b OR c AND d
    let t = parse_ok("SELECT a AND b OR c AND d");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::LogicOr);
    assert_eq!(binary(&top.l).op, Op::LogicAnd);
    assert_eq!(binary(&top.r).op, Op::LogicAnd);
}

#[test]
fn is_null_shapes() {
    let t = parse_ok("SELECT a IS NULL");
    match field_expr(&t) {
        Expr::IsNullExpr(IsNullExpr { expr, not, offset }) => {
            assert!(!not);
            assert_eq!(*offset, 7);
            assert_eq!(column(expr), ("a", 7));
        }
        other => panic!("expected IsNullExpr, got {other:?}"),
    }

    let t = parse_ok("SELECT a IS NOT NULL");
    match field_expr(&t) {
        Expr::IsNullExpr(IsNullExpr { not, offset, .. }) => {
            assert!(not);
            assert_eq!(*offset, 7);
        }
        other => panic!("expected IsNullExpr, got {other:?}"),
    }
}

#[test]
fn in_predicate_shapes() {
    let t = parse_ok("SELECT a IN (1, 'x', b)");
    match field_expr(&t) {
        Expr::PatternInExpr(PatternInExpr { expr, not, list, offset }) => {
            assert!(!not);
            assert_eq!(*offset, 7);
            assert_eq!(column(expr), ("a", 7));
            assert_eq!(list.len(), 3);
            assert_eq!(value(&list[0]), (&Value::Int(1), 13));
            assert_eq!(value(&list[1]), (&Value::Str("x".to_string()), 16));
            assert_eq!(column(&list[2]), ("b", 21));
        }
        other => panic!("expected PatternInExpr, got {other:?}"),
    }

    let t = parse_ok("SELECT a NOT IN (1, 2)");
    match field_expr(&t) {
        Expr::PatternInExpr(PatternInExpr { not, list, .. }) => {
            assert!(not);
            assert_eq!(list.len(), 2);
        }
        other => panic!("expected PatternInExpr, got {other:?}"),
    }
}

#[test]
fn between_predicate_shapes() {
    let t = parse_ok("SELECT a BETWEEN 1 AND 3");
    match field_expr(&t) {
        Expr::BetweenExpr(BetweenExpr { expr, left, right, not, offset }) => {
            assert!(!not);
            assert_eq!(*offset, 7);
            assert_eq!(column(expr), ("a", 7));
            assert_eq!(value(left), (&Value::Int(1), 17));
            assert_eq!(value(right), (&Value::Int(3), 23));
        }
        other => panic!("expected BetweenExpr, got {other:?}"),
    }

    let t = parse_ok("SELECT a NOT BETWEEN 1 AND 3");
    match field_expr(&t) {
        Expr::BetweenExpr(BetweenExpr { left, right, not, .. }) => {
            assert!(not);
            assert_eq!(value(left), (&Value::Int(1), 21));
            assert_eq!(value(right), (&Value::Int(3), 27));
        }
        other => panic!("expected BetweenExpr, got {other:?}"),
    }
}

#[test]
fn like_predicate_shapes() {
    let t = parse_ok("SELECT a LIKE 'x%'");
    match field_expr(&t) {
        Expr::PatternLikeOrIlikeExpr(PatternLikeOrIlikeExpr {
            expr,
            pattern,
            not,
            escape,
            is_like,
            offset,
        }) => {
            assert!(!not);
            assert!(*is_like);
            assert_eq!(*escape, b'\\', "default escape is backslash");
            assert_eq!(*offset, 7);
            assert_eq!(column(expr), ("a", 7));
            assert_eq!(value(pattern), (&Value::Str("x%".to_string()), 14));
        }
        other => panic!("expected PatternLikeOrIlikeExpr, got {other:?}"),
    }

    let t = parse_ok("SELECT a NOT LIKE 'x%' ESCAPE '!'");
    match field_expr(&t) {
        Expr::PatternLikeOrIlikeExpr(PatternLikeOrIlikeExpr { not, escape, .. }) => {
            assert!(not);
            assert_eq!(*escape, b'!');
        }
        other => panic!("expected PatternLikeOrIlikeExpr, got {other:?}"),
    }
}

#[test]
fn parentheses_shape() {
    let t = parse_ok("SELECT (a = 1)");
    match field_expr(&t) {
        Expr::ParenthesesExpr(ParenthesesExpr { expr, offset }) => {
            assert_eq!(*offset, 7);
            let b = binary(expr);
            assert_eq!(b.op, Op::Eq);
            assert_eq!(column(&b.l), ("a", 8));
            assert_eq!(value(&b.r), (&Value::Int(1), 12));
        }
        other => panic!("expected ParenthesesExpr, got {other:?}"),
    }

    // 嵌套括号
    let t = parse_ok("SELECT ((a))");
    match field_expr(&t) {
        Expr::ParenthesesExpr(ParenthesesExpr { expr, offset }) => {
            assert_eq!(*offset, 7);
            match expr.as_ref() {
                Expr::ParenthesesExpr(inner) => assert_eq!(inner.offset, 8),
                other => panic!("expected nested parens, got {other:?}"),
            }
        }
        other => panic!("expected ParenthesesExpr, got {other:?}"),
    }
}

#[test]
fn canonical_roundtrips() {
    for sql in [
        "SELECT a = 1",
        "SELECT a <> 'x'",
        "SELECT a < 1, b <= 2, c > 3, d >= 4",
        "SELECT a <=> b",
        "SELECT a = 1 AND b = 2",
        "SELECT a = 1 OR b = 2",
        "SELECT a = 1 AND b = 2 OR c = 3",
        "SELECT a = 1 AND (b = 2 OR c = 3)",
        "SELECT NOT a = 1",
        "SELECT NOT a AND b",
        "SELECT NOT (a AND b)",
        "SELECT (a)",
        "SELECT ((a))",
        "SELECT a IS NULL",
        "SELECT a IS NOT NULL",
        "SELECT a IN (1)",
        "SELECT a IN (1, 'x', b)",
        "SELECT a NOT IN (1, 2)",
        "SELECT a BETWEEN 1 AND 3",
        "SELECT a NOT BETWEEN 1 AND 3",
        "SELECT a LIKE 'x%'",
        "SELECT a NOT LIKE 'x%'",
        "SELECT a LIKE 'x%' ESCAPE '!'",
        "SELECT col FROM t WHERE a = 1 AND b < 2",
        "SELECT col FROM t WHERE a IS NOT NULL OR b IN (1, 2)",
        "SELECT 1 WHERE 1 = 1",
        "SELECT a = 1; SELECT b = 2",
        "SELECT `and` FROM `where` WHERE `not` = 1",
        "SELECT a = 1 AS hit",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn noncanonical_inputs_keep_ast() {
    // `!=` canonical 化为 `<>`（同 opcode.NE）。
    let a = parse_ok("SELECT a != 1");
    assert_eq!(unparse(&a), "SELECT a <> 1");
    assert_eq!(a, parse_ok("SELECT a <> 1"));

    // 显式 ESCAPE 反斜杠 / 空串与缺省值等价：canonical 输出省略 ESCAPE。
    for sql in ["SELECT a LIKE 'x%' ESCAPE '\\\\'", "SELECT a LIKE 'x%' ESCAPE ''"] {
        let a = parse_ok(sql);
        assert_eq!(unparse(&a), "SELECT a LIKE 'x%'", "{sql:?}");
        assert_eq!(a, parse_ok("SELECT a LIKE 'x%'"));
    }

    // 括号内多余空格 / 大小写关键字规范化后同构。
    let text = assert_reparse_stable("select a=1 and not b in(1,2)");
    assert_eq!(text, "SELECT a = 1 AND NOT b IN (1, 2)");
}

#[test]
fn negative_syntax_spans() {
    for (sql, start, end) in [
        ("SELECT a =", 9, 10),
        ("SELECT a = 1 AND", 13, 16),
        ("SELECT a IS", 9, 11),
        ("SELECT a IN ()", 13, 14),
        ("SELECT a BETWEEN 1", 17, 18),
        ("SELECT a ! b", 9, 10),
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { span, .. }) => {
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
        }
    }

    // ESCAPE 超过一个字节：上游同样报参数错误（这里是 Syntax + 具体消息）。
    match parse("SELECT a LIKE 'x' ESCAPE 'ab'") {
        Err(ParseError::Syntax { message, span }) => {
            assert!(message.contains("ESCAPE"), "{message}");
            assert_eq!((span.start.offset, span.end.offset), (18, 29));
        }
        other => panic!("expected ESCAPE Syntax error, got {other:?}"),
    }
}

#[test]
fn explicit_unsupported_paths() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        ("SELECT a IS TRUE", "IS TRUE expression", 7, 8),
        ("SELECT a IS FALSE", "IS FALSE expression", 7, 8),
        ("SELECT (1, 2)", "row constructor", 7, 8),
        ("SELECT (SELECT 1)", "subquery expression", 7, 17),
        ("SELECT a = (SELECT 1)", "subquery expression", 11, 21),
        ("SELECT a IN (SELECT 1)", "IN subquery", 7, 8),
        ("SELECT DISTINCT 1", "SELECT options", 7, 15),
        ("SELECT a * 2", "arithmetic/bit operation (multiplication)", 7, 8),
        ("SELECT f()", "function call", 7, 10),
    ] {
        match parse(sql) {
            Err(ParseError::Unsupported { production: got, span }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn keyword_identifiers_use_backticks() {
    // 新关键字裸写不再可能是标识符（MySQL 保留字）；反引号形式保留原名。
    let t = parse_ok("SELECT `and`, `or`, `not`, `is`, `like`, `in`, `between`, `escape`, `distinct`");
    let s = only_select(&t);
    let names: Vec<&str> = s
        .fields
        .fields
        .iter()
        .map(|f| column(f.expr.as_ref().expect("expr")).0)
        .collect();
    assert_eq!(
        names,
        vec!["and", "or", "not", "is", "like", "in", "between", "escape", "distinct"]
    );
    // unparse 必须对这些名字重新加反引号（否则重解析变成关键字）。
    let text = unparse(&t);
    assert!(text.contains("`and`"), "{text}");
    assert_eq!(parse_ok(&text), t);

    // 裸写作别名/表名会命中关键字，必须反引号。
    let a = parse_ok("SELECT 1 AS `in` FROM `where`");
    assert_eq!(unparse(&a), "SELECT 1 AS `in` FROM `where`");
    assert_eq!(parse_ok(&unparse(&a)), a);
}
