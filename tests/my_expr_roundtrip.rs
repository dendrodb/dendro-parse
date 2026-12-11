//! MySQL 算术/一元/普通函数片 golden：`+ - * / %` 的优先级与结合性、
//! 一元 `+ - ~ !`、普通函数调用 `f()` / `f(a)` / `f(a, b, …)` 的 AST 形状
//! 与字节位置、canonical unparse（含优先级括号）、`parse -> unparse -> parse`
//! 同构、手写 AST 的括号化渲染，以及负例 span / 显式拒绝（CASE/CAST/
//! COALESCE/窗口 OVER/FILTER/命名实参/模式限定函数/关键字函数）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 1411–1418、1436–1439、
//! 698–699、1429–1433、1597–1598、11380/11445 等）。

use dendro_parse::dialect::my::ast::{
    BinaryOperationExpr, ColumnName, ColumnNameExpr, Expr, FieldList, FuncCallExpr,
    FuncCallExprType, Op, ParseTree, SelectField, SelectStmt, Statement, UnaryOperationExpr, Value,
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

fn field_expr(tree: &ParseTree) -> &Expr {
    let s = only_select(tree);
    assert_eq!(s.fields.fields.len(), 1, "expected one field: {s:?}");
    s.fields.fields[0].expr.as_ref().expect("field expression")
}

fn binary(e: &Expr) -> &BinaryOperationExpr {
    match e {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
}

fn unary(e: &Expr) -> &UnaryOperationExpr {
    match e {
        Expr::UnaryOperationExpr(u) => u,
        other => panic!("expected UnaryOperationExpr, got {other:?}"),
    }
}

fn func(e: &Expr) -> &FuncCallExpr {
    match e {
        Expr::FuncCallExpr(f) => f,
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
}

fn parens(e: &Expr) -> usize {
    match e {
        Expr::ParenthesesExpr(p) => p.offset,
        other => panic!("expected ParenthesesExpr, got {other:?}"),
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

/// 非 canonical 输入：只保证规范化后是稳定不动点。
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
fn arithmetic_ast_and_offsets() {
    let t = parse_ok("SELECT a + 1");
    let b = binary(field_expr(&t));
    assert_eq!(b.op, Op::Plus);
    assert_eq!(b.offset, 7);
    assert_eq!(column(&b.l), ("a", 7));
    assert_eq!(value(&b.r), (&Value::Int(1), 11));

    // 所有二元算术算子（opcode 映射）。
    for (sql, expected) in [
        ("SELECT a + 1", Op::Plus),
        ("SELECT a - 1", Op::Minus),
        ("SELECT a * 1", Op::Mul),
        ("SELECT a / 1", Op::Div),
        ("SELECT a % 1", Op::Mod),
    ] {
        let t = parse_ok(sql);
        assert_eq!(binary(field_expr(&t)).op, expected, "{sql}");
    }
}

#[test]
fn arithmetic_precedence_and_associativity() {
    // `* / %` 高于 `+ -`；同级左结合。
    let t = parse_ok("SELECT 1 + 2 * 3");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::Plus);
    assert_eq!(value(&top.l), (&Value::Int(1), 7));
    let mul = binary(&top.r);
    assert_eq!(mul.op, Op::Mul);
    assert_eq!(mul.offset, 11);
    assert_eq!(value(&mul.l), (&Value::Int(2), 11));
    assert_eq!(value(&mul.r), (&Value::Int(3), 15));

    let t = parse_ok("SELECT 1 * 2 + 3");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::Plus);
    assert_eq!(top.offset, 7);
    let mul = binary(&top.l);
    assert_eq!(mul.op, Op::Mul);
    assert_eq!(value(&mul.l), (&Value::Int(1), 7));
    assert_eq!(value(&mul.r), (&Value::Int(2), 11));
    assert_eq!(value(&top.r), (&Value::Int(3), 15));

    // `a - b - c` → Minus(Minus(a, b), c)（左结合）。
    let t = parse_ok("SELECT a - b - c");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::Minus);
    let inner = binary(&top.l);
    assert_eq!(inner.op, Op::Minus);
    assert_eq!(column(&inner.l), ("a", 7));
    assert_eq!(column(&inner.r), ("b", 11));
    assert_eq!(column(&top.r), ("c", 15));

    // 同级 `* / %` 左结合：`a / b % c` → Mod(Div(a, b), c)。
    let t = parse_ok("SELECT a / b % c");
    let top = binary(field_expr(&t));
    assert_eq!(top.op, Op::Mod);
    assert_eq!(binary(&top.l).op, Op::Div);
    assert_eq!(column(&top.r), ("c", 15));

    // 算术高于比较。
    let t = parse_ok("SELECT a + 1 = 2");
    let eq = binary(field_expr(&t));
    assert_eq!(eq.op, Op::Eq);
    assert_eq!(binary(&eq.l).op, Op::Plus);
    assert_eq!(value(&eq.r), (&Value::Int(2), 15));

    // 显式括号是 AST 节点，不被优先级重排。
    let t = parse_ok("SELECT (1 + 2) * 3");
    let mul = binary(field_expr(&t));
    assert_eq!(mul.op, Op::Mul);
    assert_eq!(parens(&mul.l), 7);
    match mul.l.as_ref() {
        Expr::ParenthesesExpr(p) => assert_eq!(binary(&p.expr).op, Op::Plus),
        other => panic!("expected ParenthesesExpr, got {other:?}"),
    }
}

#[test]
fn unary_operators_ast_and_offsets() {
    let t = parse_ok("SELECT -a");
    let u = unary(field_expr(&t));
    assert_eq!(u.op, Op::Minus);
    assert_eq!(u.offset, 7);
    assert_eq!(column(&u.v), ("a", 8));

    let t = parse_ok("SELECT +1");
    let u = unary(field_expr(&t));
    assert_eq!(u.op, Op::Plus);
    assert_eq!(u.offset, 7);
    assert_eq!(value(&u.v), (&Value::Int(1), 8));

    let t = parse_ok("SELECT ~a");
    let u = unary(field_expr(&t));
    assert_eq!(u.op, Op::BitNeg);
    assert_eq!(column(&u.v), ("a", 8));

    let t = parse_ok("SELECT !a");
    let u = unary(field_expr(&t));
    assert_eq!(u.op, Op::Not2);
    assert_eq!(column(&u.v), ("a", 8));

    // `NOT` 复用 WHERE 片的 UnaryOperationExpr + Op::Not（可嵌套）。
    let t = parse_ok("SELECT NOT NOT a");
    let outer = unary(field_expr(&t));
    assert_eq!(outer.op, Op::Not);
    assert_eq!(unary(&outer.v).op, Op::Not);

    // 一元负号高于二元算术：`-a * b` → Mul(Unary(-, a), b)。
    let t = parse_ok("SELECT -a * b");
    let mul = binary(field_expr(&t));
    assert_eq!(mul.op, Op::Mul);
    assert_eq!(unary(&mul.l).op, Op::Minus);
    assert_eq!(column(&mul.r), ("b", 12));

    // 嵌套一元负号保留两层节点。
    let t = parse_ok("SELECT - -1");
    let outer = unary(field_expr(&t));
    let inner = unary(&outer.v);
    assert_eq!(outer.offset, 7);
    assert_eq!(inner.offset, 9);
    assert_eq!(value(&inner.v), (&Value::Int(1), 10));
}

#[test]
fn function_call_ast_and_offsets() {
    // 零实参。
    let t = parse_ok("SELECT f()");
    let f = func(field_expr(&t));
    assert_eq!(f.tp, FuncCallExprType::Generic);
    assert_eq!(f.schema, "");
    assert_eq!(f.fn_name, "f");
    assert!(f.args.is_empty());
    assert_eq!(f.offset, 7);

    // 单实参。
    let t = parse_ok("SELECT f(1)");
    let f = func(field_expr(&t));
    assert_eq!(f.args.len(), 1);
    assert_eq!(value(&f.args[0]), (&Value::Int(1), 9));

    // 多实参（列 / 整数 / 字符串）。
    let t = parse_ok("SELECT f(a, 1, 'x')");
    let f = func(field_expr(&t));
    assert_eq!(f.args.len(), 3);
    assert_eq!(column(&f.args[0]), ("a", 9));
    assert_eq!(value(&f.args[1]), (&Value::Int(1), 12));
    assert_eq!(value(&f.args[2]), (&Value::Str("x".into()), 15));

    // 嵌套调用 + 算术实参。
    let t = parse_ok("SELECT f(g(1), 2)");
    let f = func(field_expr(&t));
    assert_eq!(f.args.len(), 2);
    let g = func(&f.args[0]);
    assert_eq!(g.fn_name, "g");
    assert_eq!(g.offset, 9);
    assert_eq!(value(&g.args[0]), (&Value::Int(1), 11));
    assert_eq!(value(&f.args[1]), (&Value::Int(2), 15));

    let t = parse_ok("SELECT my_f(a + 1)");
    let f = func(field_expr(&t));
    assert_eq!(f.offset, 7);
    let plus = binary(&f.args[0]);
    assert_eq!(plus.op, Op::Plus);
    assert_eq!(column(&plus.l), ("a", 12));
    assert_eq!(value(&plus.r), (&Value::Int(1), 16));

    // 函数名保留词法原文拼写（不做大小写折叠）。
    let t = parse_ok("SELECT Now()");
    assert_eq!(func(field_expr(&t)).fn_name, "Now");

    // 聚合仍走 AggregateFuncExpr（不被普通函数路径吞掉）。
    let t = parse_ok("SELECT COUNT(*)");
    assert!(matches!(field_expr(&t), Expr::AggregateFuncExpr(_)));
}

#[test]
fn functions_and_arithmetic_in_where_and_dml() {
    // WHERE：函数调用作为比较左操作数。
    let t = parse_ok("SELECT a FROM t WHERE f(a) > 0");
    let w = only_select(&t).where_clause.as_ref().expect("WHERE");
    let gt = binary(w);
    assert_eq!(gt.op, Op::Gt);
    assert_eq!(gt.offset, 22);
    let f = func(&gt.l);
    assert_eq!(f.offset, 22);
    assert_eq!(column(&f.args[0]), ("a", 24));
    assert_eq!(value(&gt.r), (&Value::Int(0), 29));

    // UPDATE 赋值：`SET a = a + 1`。
    let t = parse_ok("UPDATE t SET a = a + 1");
    let u = match &t.stmts[0] {
        Statement::Update(u) => u,
        other => panic!("expected Update, got {other:?}"),
    };
    assert_eq!(u.list.len(), 1);
    assert_eq!(u.list[0].column.name, "a");
    assert_eq!(u.list[0].offset, 13);
    let plus = binary(&u.list[0].expr);
    assert_eq!(plus.op, Op::Plus);
    assert_eq!(plus.offset, 17);
    assert_eq!(column(&plus.l), ("a", 17));
    assert_eq!(value(&plus.r), (&Value::Int(1), 21));

    // UPDATE 赋值：函数调用。
    let t = parse_ok("UPDATE t SET a = f(b)");
    let u = match &t.stmts[0] {
        Statement::Update(u) => u,
        other => panic!("expected Update, got {other:?}"),
    };
    let f = func(&u.list[0].expr);
    assert_eq!(f.offset, 17);
    assert_eq!(column(&f.args[0]), ("b", 19));

    // INSERT VALUES 中的算术。
    let t = parse_ok("INSERT INTO t VALUES (1 + 2)");
    let ins = match &t.stmts[0] {
        Statement::Insert(i) => i,
        other => panic!("expected Insert, got {other:?}"),
    };
    let plus = binary(&ins.lists[0][0]);
    assert_eq!(plus.op, Op::Plus);
    assert_eq!(value(&plus.l), (&Value::Int(1), 22));
    assert_eq!(value(&plus.r), (&Value::Int(2), 26));

    // DELETE WHERE 中的算术与比较。
    let t = parse_ok("DELETE FROM t WHERE a - 1 = 0");
    let d = match &t.stmts[0] {
        Statement::Delete(d) => d,
        other => panic!("expected Delete, got {other:?}"),
    };
    let eq = binary(d.where_clause.as_ref().expect("WHERE"));
    assert_eq!(eq.op, Op::Eq);
    assert_eq!(eq.offset, 20);
    let minus = binary(&eq.l);
    assert_eq!(minus.op, Op::Minus);
    assert_eq!(column(&minus.l), ("a", 20));
    assert_eq!(value(&minus.r), (&Value::Int(1), 24));
    assert_eq!(value(&eq.r), (&Value::Int(0), 28));
}

#[test]
fn canonical_unparse_and_roundtrip() {
    for sql in [
        "SELECT a + 1",
        "SELECT 1 + 2 * 3",
        "SELECT 1 * 2 + 3",
        "SELECT a - b - c",
        "SELECT a / b % c",
        "SELECT a + 1 = 2",
        "SELECT (1 + 2) * 3",
        "SELECT a * (b + c)",
        "SELECT -a",
        "SELECT +1",
        "SELECT ~a",
        "SELECT !a",
        "SELECT NOT a",
        "SELECT - -1",
        "SELECT -a + b",
        "SELECT -(a + b)",
        "SELECT -a * b",
        "SELECT - -1 * 2",
        "SELECT NOT NOT a",
        "SELECT f()",
        "SELECT f(1)",
        "SELECT f(a, 1, 'x')",
        "SELECT f(g(1), 2)",
        "SELECT my_f(a + 1)",
        "SELECT f(a + 1) * 2",
        "SELECT f(a) = 1",
        "SELECT a FROM t WHERE f(a) > 0",
        "UPDATE t SET a = a + 1",
        "UPDATE t SET a = f(b)",
        "INSERT INTO t VALUES (1 + 2)",
        "DELETE FROM t WHERE a - 1 = 0",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn non_canonical_inputs_are_stable_fixed_points() {
    // 空白差异：unparse 插入规范空格，之后是不动点（位置随空白变化）。
    assert_eq!(assert_reparse_stable("SELECT a+1"), "SELECT a + 1");
    assert_eq!(assert_reparse_stable("SELECT 1+2*3"), "SELECT 1 + 2 * 3");
    assert_eq!(assert_reparse_stable("SELECT  f ( 1 , 2 )"), "SELECT f(1, 2)");
    assert_eq!(assert_reparse_stable("SELECT - - 1"), "SELECT - -1");
}

#[test]
fn negative_spans() {
    for (sql, start, end) in [
        ("SELECT 1 +", 9, 10),
        ("SELECT 1 /", 9, 10),
        ("SELECT +", 7, 8),
        ("SELECT * 2", 9, 10),
        ("SELECT f(1,", 10, 11),
        ("SELECT f(,", 9, 10),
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
}

#[test]
fn explicit_unsupported_function_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // CASE：词法化 WHEN/THEN/ELSE/END 后 1450 臂可达。
        (
            "SELECT CASE WHEN a = 1 THEN 1 ELSE 2 END",
            "CASE expression",
            7,
            11,
        ),
        ("SELECT CASE a WHEN 1 THEN 'x' END", "CASE expression", 7, 11),
        // CAST：词法器固定产出 builtinCast，目标类型走 identifier 拒绝臂。
        ("SELECT CAST(a AS SIGNED)", "CAST expression", 7, 11),
        ("SELECT CAST(a AS CHAR(10))", "CAST expression", 7, 11),
        // COALESCE：上游 FunctionNameConflict → FunctionCallKeyword 拒绝。
        ("SELECT COALESCE(a, b)", "function call (keyword)", 7, 21),
        ("SELECT LEFT(a, 1)", "function call (keyword)", 7, 17),
        // 普通函数窗口 OVER（非聚合路径）。
        ("SELECT foo(a) OVER w", "function call window (OVER)", 7, 13),
        (
            "SELECT foo(a) OVER (PARTITION BY a)",
            "function call window (OVER)",
            7,
            13,
        ),
        (
            "SELECT ROW_NUMBER() OVER w",
            "function call window (OVER)",
            7,
            19,
        ),
        // FILTER (WHERE …)：普通函数与聚合两条路径。
        (
            "SELECT foo(a) FILTER (WHERE a > 0)",
            "function call FILTER clause",
            7,
            13,
        ),
        (
            "SELECT COUNT(*) FILTER (WHERE a > 0)",
            "aggregate function FILTER clause",
            7,
            22,
        ),
        // 模式限定函数（isInTokenMap 判定未译）。
        ("SELECT db.f(1)", "schema-qualified function call", 7, 9),
        // 命名实参在词法层拒绝（TiDB 语法无 `=>` 产生式）。
        (
            "SELECT foo(a => 1)",
            "named function argument (=>)",
            13,
            15,
        ),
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

    // VARIADIC 在 TiDB/MySQL 语法里没有产生式：词法层在实参位置显式拒绝
    // （不让它退化成“标识符 + 语法错误”）。
    match parse("SELECT foo(VARIADIC a)") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "VARIADIC function argument");
            assert_eq!((span.start.offset, span.end.offset), (11, 19));
        }
        other => panic!("expected Unsupported for VARIADIC, got {other:?}"),
    }
}

#[test]
fn unparse_adds_synthetic_parens_for_hand_built_ast() {
    let a = || {
        Expr::ColumnNameExpr(ColumnNameExpr {
            name: ColumnName { schema: String::new(), table: String::new(), name: "a".into() },
            offset: 0,
        })
    };
    let b = || {
        Expr::ColumnNameExpr(ColumnNameExpr {
            name: ColumnName { schema: String::new(), table: String::new(), name: "b".into() },
            offset: 0,
        })
    };
    let c = || {
        Expr::ColumnNameExpr(ColumnNameExpr {
            name: ColumnName { schema: String::new(), table: String::new(), name: "c".into() },
            offset: 0,
        })
    };
    let bin = |op, l: Expr, r: Expr| {
        Expr::BinaryOperationExpr(BinaryOperationExpr {
            op,
            l: Box::new(l),
            r: Box::new(r),
            offset: 0,
        })
    };
    let tree = |expr: Expr| ParseTree {
        stmts: vec![Statement::Select(Box::new(SelectStmt {
            fields: FieldList {
                fields: vec![SelectField {
                    offset: 0,
                    wild_card: None,
                    expr: Some(expr),
                    as_name: String::new(),
                    text: String::new(),
                }],
            },
            ..Default::default()
        }))],
    };

    // 左子低优先级 → 括号；右子同优先级 → 括号（左结合结构）。
    assert_eq!(
        unparse(&tree(bin(Op::Mul, bin(Op::Plus, a(), b()), c()))),
        "SELECT (a + b) * c"
    );
    assert_eq!(
        unparse(&tree(bin(Op::Minus, a(), bin(Op::Minus, b(), c())))),
        "SELECT a - (b - c)"
    );
    assert_eq!(
        unparse(&tree(bin(Op::Minus, bin(Op::Minus, a(), b()), c()))),
        "SELECT a - b - c"
    );
    // 一元负号的操作数低优先级 → 括号。
    assert_eq!(
        unparse(&tree(Expr::UnaryOperationExpr(UnaryOperationExpr {
            op: Op::Minus,
            v: Box::new(bin(Op::Plus, a(), b())),
            offset: 0,
        }))),
        "SELECT -(a + b)"
    );
}
