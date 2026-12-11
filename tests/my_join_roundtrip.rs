//! MySQL JOIN 片 golden：`[INNER|CROSS] JOIN … ON`、`LEFT|RIGHT [OUTER] JOIN … ON`、
//! 链式/逗号连接、表别名、ON 表达式复用、canonical unparse 与
//! `parse -> unparse -> parse` AST（含字节位置）同构，以及负例 span /
//! 显式 Unsupported。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 1777–1778、1782–1783、
//! 1809–1820、2932–2935 等）。

use dendro_parse::dialect::my::ast::{
    Expr, Join, JoinType, Op, ParseTree, ResultSetNode, SelectStmt, Statement, TableSource, Value,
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

/// FROM 的根 `Join`（`TableRefsClause.TableRefs`）。
fn from_join(tree: &ParseTree) -> &Join {
    &only_select(tree).from.as_ref().expect("FROM clause").table_refs
}

fn table_source(node: &ResultSetNode) -> (&str, &str, &str, usize) {
    match node {
        ResultSetNode::TableSource(TableSource { source, as_name, offset }) => {
            (source.schema.as_str(), source.name.as_str(), as_name.as_str(), *offset)
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
}

fn join_of(node: &ResultSetNode) -> &Join {
    match node {
        ResultSetNode::Join(j) => j,
        other => panic!("expected nested Join, got {other:?}"),
    }
}

fn on_expr(j: &Join) -> (&Expr, usize) {
    let on = j.on.as_ref().expect("ON condition");
    (&on.expr, on.offset)
}

fn binary(e: &Expr) -> (Op, &Expr, &Expr, usize) {
    match e {
        Expr::BinaryOperationExpr(b) => (b.op, &b.l, &b.r, b.offset),
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
}

fn column(e: &Expr) -> (&str, &str, &str, usize) {
    match e {
        Expr::ColumnNameExpr(c) => {
            (&c.name.schema, &c.name.table, &c.name.name, c.offset)
        }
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

/// 非 canonical 输入：规范化后必须是稳定不动点，并返回 canonical 文本。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn unsupported(sql: &str) -> (String, usize, usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production, span }) => {
            (production, span.start.offset, span.end.offset)
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

fn syntax_span(sql: &str) -> (usize, usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => (span.start.offset, span.end.offset),
        other => panic!("expected Syntax for {sql:?}, got {other:?}"),
    }
}

#[test]
fn join_type_variants_canonicalize() {
    // INNER/CROSS/JOIN 同 AST（Tp=CrossJoin + On）；canonical 拼写为 JOIN。
    let canonical = "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a";
    for sql in [
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 INNER JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 CROSS JOIN t2 ON t1.a = t2.a",
    ] {
        let t = parse_ok(sql);
        let j = from_join(&t);
        assert_eq!(j.tp, JoinType::CrossJoin, "{sql}");
        assert!(j.on.is_some(), "{sql}");
        assert_eq!(unparse(&t), canonical, "{sql}");
    }
    assert_roundtrip(canonical);

    // LEFT [OUTER] JOIN -> LeftJoin，canonical 省略 OUTER。
    let canonical = "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a";
    for sql in [
        "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 LEFT OUTER JOIN t2 ON t1.a = t2.a",
    ] {
        let t = parse_ok(sql);
        assert_eq!(from_join(&t).tp, JoinType::LeftJoin, "{sql}");
        assert_eq!(unparse(&t), canonical, "{sql}");
    }
    assert_roundtrip(canonical);

    // RIGHT [OUTER] JOIN -> RightJoin。
    let canonical = "SELECT * FROM t1 RIGHT JOIN t2 ON t1.a = t2.a";
    for sql in [
        "SELECT * FROM t1 RIGHT JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 RIGHT OUTER JOIN t2 ON t1.a = t2.a",
    ] {
        let t = parse_ok(sql);
        assert_eq!(from_join(&t).tp, JoinType::RightJoin, "{sql}");
        assert_eq!(unparse(&t), canonical, "{sql}");
    }
    assert_roundtrip(canonical);

    // 无 ON 的 JOIN/INNER JOIN/CROSS JOIN = 交叉连接，canonical 为逗号形式。
    for sql in [
        "SELECT * FROM t1 JOIN t2",
        "SELECT * FROM t1 INNER JOIN t2",
        "SELECT * FROM t1 CROSS JOIN t2",
    ] {
        let t = parse_ok(sql);
        let j = from_join(&t);
        assert_eq!(j.tp, JoinType::CrossJoin, "{sql}");
        assert!(j.on.is_none(), "{sql}");
        assert_eq!(unparse(&t), "SELECT * FROM t1, t2", "{sql}");
    }
    assert_roundtrip("SELECT * FROM t1, t2");
}

#[test]
fn ast_shape_and_locations() {
    let sql = "SELECT * FROM t1 AS a LEFT JOIN t2 AS b ON a.x = b.x";
    let t = parse_ok(sql);
    let j = from_join(&t);

    assert_eq!(j.tp, JoinType::LeftJoin);
    assert_eq!(j.offset, 14, "Join.offset = 左表引用起点 t1");
    assert_eq!(table_source(j.left.as_deref().expect("left")), ("", "t1", "a", 14));
    assert_eq!(table_source(j.right.as_deref().expect("right")), ("", "t2", "b", 32));

    let (e, on_off) = on_expr(j);
    assert_eq!(on_off, 40, "OnCondition.offset = ON 关键字起点");
    let (op, l, r, off) = binary(e);
    assert_eq!(op, Op::Eq);
    assert_eq!(off, 43, "ON 表达式起始 = a.x");
    assert_eq!(column(l), ("", "a", "x", 43));
    assert_eq!(column(r), ("", "b", "x", 49));

    assert_roundtrip(sql);
}

#[test]
fn chained_joins_are_left_associative() {
    let sql = "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a LEFT JOIN t3 ON t2.b = t3.b";
    let t = parse_ok(sql);
    let outer = from_join(&t);

    assert_eq!(outer.tp, JoinType::LeftJoin);
    assert_eq!(outer.offset, 14);
    assert_eq!(table_source(outer.right.as_deref().expect("right")), ("", "t3", "", 50));

    let inner = join_of(outer.left.as_deref().expect("left"));
    assert_eq!(inner.tp, JoinType::CrossJoin);
    assert_eq!(inner.offset, 14, "嵌套 Join 的 offset 同为最左表起点");
    assert_eq!(table_source(inner.left.as_deref().expect("inner left")), ("", "t1", "", 14));
    assert_eq!(table_source(inner.right.as_deref().expect("inner right")), ("", "t2", "", 22));

    let (inner_on, inner_on_off) = on_expr(inner);
    assert_eq!(inner_on_off, 25);
    let (op, l, r, off) = binary(inner_on);
    assert_eq!((op, off), (Op::Eq, 28));
    assert_eq!(column(l), ("", "t1", "a", 28));
    assert_eq!(column(r), ("", "t2", "a", 35));

    let (outer_on, outer_on_off) = on_expr(outer);
    assert_eq!(outer_on_off, 53);
    let (op, l, r, off) = binary(outer_on);
    assert_eq!((op, off), (Op::Eq, 56));
    assert_eq!(column(l), ("", "t2", "b", 56));
    assert_eq!(column(r), ("", "t3", "b", 63));

    assert_roundtrip(sql);

    // 三连 JOIN 仍然左结合且可无损重建。
    assert_roundtrip(
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a JOIN t3 ON t2.b = t3.b JOIN t4 ON t3.c = t4.c",
    );
}

#[test]
fn on_expression_precedence_and_reuse() {
    // AND 比 OR 紧：OR(AND(Eq,Eq),Eq)。
    let t = parse_ok(
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a AND t1.b = t2.b OR t1.c = t2.c",
    );
    let (e, _) = on_expr(from_join(&t));
    let (op, l, r, _) = binary(e);
    assert_eq!(op, Op::LogicOr);
    let (op, _, _, off) = binary(l);
    assert_eq!((op, off), (Op::LogicAnd, 28));
    let (op, _, _, off) = binary(r);
    assert_eq!((op, off), (Op::Eq, 59));
    assert_roundtrip("SELECT * FROM t1 JOIN t2 ON t1.a = t2.a AND t1.b = t2.b OR t1.c = t2.c");

    // 括号是显式节点，unparse 只按 AST 重放。
    let t = parse_ok(
        "SELECT * FROM t1 JOIN t2 ON (t1.a = 1 OR t1.b = 2) AND t1.c = 3",
    );
    let (e, _) = on_expr(from_join(&t));
    let (op, l, _, _) = binary(e);
    assert_eq!(op, Op::LogicAnd);
    match l {
        Expr::ParenthesesExpr(p) => {
            assert_eq!(p.offset, 28, "ParenthesesExpr.offset = 左括号");
            let (op, _, _, _) = binary(&p.expr);
            assert_eq!(op, Op::LogicOr);
        }
        other => panic!("expected ParenthesesExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM t1 JOIN t2 ON (t1.a = 1 OR t1.b = 2) AND t1.c = 3");

    // NOT 在 ON 里沿用 WHERE 片语义：NOT(a = 1)。
    let t = parse_ok("SELECT * FROM t1 JOIN t2 ON NOT t1.a = 1");
    let (e, _) = on_expr(from_join(&t));
    match e {
        Expr::UnaryOperationExpr(u) => {
            assert_eq!((u.op, u.offset), (Op::Not, 28));
            let (op, _, _, _) = binary(&u.v);
            assert_eq!(op, Op::Eq);
        }
        other => panic!("expected UnaryOperationExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM t1 JOIN t2 ON NOT t1.a = 1");

    // ON 复用已直译的谓词节点（IN / BETWEEN / LIKE）。
    let t = parse_ok(
        "SELECT * FROM t1 JOIN t2 ON t1.a IN (1, 2) AND t2.b BETWEEN 3 AND 4",
    );
    let (e, _) = on_expr(from_join(&t));
    let (op, l, r, _) = binary(e);
    assert_eq!(op, Op::LogicAnd);
    match l {
        Expr::PatternInExpr(p) => {
            assert_eq!(p.offset, 28);
            assert_eq!(p.list.len(), 2);
            assert_eq!(p.list[0], Expr::ValueExpr(dendro_parse::dialect::my::ast::ValueExpr {
                value: Value::Int(1),
                offset: 37,
            }));
        }
        other => panic!("expected PatternInExpr, got {other:?}"),
    }
    match r {
        Expr::BetweenExpr(b) => {
            assert_eq!(b.offset, 47);
            assert!(!b.not);
        }
        other => panic!("expected BetweenExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM t1 JOIN t2 ON t1.a IN (1, 2) AND t2.b BETWEEN 3 AND 4");
}

#[test]
fn aliases_on_joined_tables() {
    // schema 限定 + AS 别名；ON 里的列引用带 table 限定。
    let sql = "SELECT * FROM db.t1 AS a JOIN db.t2 AS b ON a.x = b.x";
    let t = parse_ok(sql);
    let j = from_join(&t);
    assert_eq!(table_source(j.left.as_deref().expect("left")), ("db", "t1", "a", 14));
    assert_eq!(table_source(j.right.as_deref().expect("right")), ("db", "t2", "b", 30));
    let (e, _) = on_expr(j);
    let (op, l, r, _) = binary(e);
    assert_eq!(op, Op::Eq);
    assert_eq!(column(l), ("", "a", "x", 44));
    assert_eq!(column(r), ("", "b", "x", 50));
    assert_roundtrip(sql);

    // 裸别名 canonical 化为 AS。
    assert_eq!(
        assert_reparse_stable("SELECT * FROM t1 a RIGHT JOIN t2 b ON a.x = b.x"),
        "SELECT * FROM t1 AS a RIGHT JOIN t2 AS b ON a.x = b.x"
    );
    assert_roundtrip("SELECT * FROM t1 AS a RIGHT JOIN t2 AS b ON a.x = b.x");
}

#[test]
fn canonical_unparse_roundtrips() {
    for sql in [
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 RIGHT JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 AS a JOIN t2 AS b ON a.x = b.x",
        "SELECT * FROM db.t1 JOIN db.t2 ON db.t1.a = db.t2.a",
        "SELECT * FROM t1, t2",
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a JOIN t3 ON t2.b = t3.b",
        "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a LEFT JOIN t3 ON t2.b = t3.b",
        "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a RIGHT JOIN t3 ON t2.b = t3.b",
        "SELECT * FROM t1, t2 JOIN t3 ON t2.b = t3.b",
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a, t3",
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a WHERE t1.b = 1 ORDER BY t1.a DESC LIMIT 10",
        "SELECT DISTINCT t1.a FROM t1 JOIN t2 ON t1.a = t2.a ORDER BY t1.a",
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a AND t1.b = 2",
        "SELECT * FROM t1 JOIN t2 ON t1.a IN (1, 2)",
        "SELECT * FROM t1 JOIN t2 ON NOT t1.a = 1",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn noncanonical_join_spellings_normalize() {
    for (sql, canonical) in [
        (
            "SELECT * FROM t1 INNER JOIN t2 ON t1.a = t2.a",
            "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        ),
        (
            "SELECT * FROM t1 CROSS JOIN t2 ON t1.a = t2.a",
            "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        ),
        (
            "SELECT * FROM t1 LEFT OUTER JOIN t2 ON t1.a = t2.a",
            "SELECT * FROM t1 LEFT JOIN t2 ON t1.a = t2.a",
        ),
        (
            "SELECT * FROM t1 RIGHT OUTER JOIN t2 ON t1.a = t2.a",
            "SELECT * FROM t1 RIGHT JOIN t2 ON t1.a = t2.a",
        ),
        ("SELECT * FROM t1 JOIN t2", "SELECT * FROM t1, t2"),
        (
            "select * from t1 join t2 on t1.a = t2.a",
            "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        ),
        (
            "SELECT  *  FROM t1  JOIN  t2 ON t1.a=t2.a",
            "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a",
        ),
    ] {
        assert_eq!(assert_reparse_stable(sql), canonical, "{sql}");
    }
}

#[test]
fn negative_syntax_spans() {
    for (sql, start, end) in [
        ("SELECT * FROM t1 JOIN t2 ON", 25, 27),
        ("SELECT * FROM t1 LEFT JOIN", 22, 26),
        ("SELECT * FROM t1 JOIN ON t1.a = t2.a", 22, 24),
        ("SELECT * FROM t1 CROSS JOIN t2 ON", 31, 33),
        ("SELECT * FROM t1 JOIN t2 ON t1.a =", 33, 34),
        ("SELECT * FROM t1 JOIN t2 ON t1.a = t2.a JOIN", 40, 44),
    ] {
        assert_eq!(syntax_span(sql), (start, end), "wrong span for {sql:?}");
    }
}

#[test]
fn explicit_unsupported_join_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // FULL 是非保留字：词法层在“表别名位置 + 紧跟 [OUTER] JOIN”时拒绝
        // （语法会先把它当裸别名）；span 覆盖 `FULL [OUTER] JOIN` 短语。
        ("SELECT * FROM t1 FULL JOIN t2 ON t1.a = t2.a", "FULL JOIN", 17, 26),
        (
            "SELECT * FROM t1 FULL OUTER JOIN t2 ON t1.a = t2.a",
            "FULL JOIN",
            17,
            32,
        ),
        (
            "SELECT * FROM t1 a FULL JOIN t2 ON TRUE",
            "FULL JOIN",
            19,
            28,
        ),
        ("SELECT * FROM t1 NATURAL JOIN t2", "NATURAL JOIN", 14, 24),
        (
            "SELECT * FROM t1 NATURAL LEFT OUTER JOIN t2",
            "NATURAL JOIN",
            14,
            24,
        ),
        ("SELECT * FROM t1 JOIN t2 USING (a)", "USING join condition", 14, 21),
        (
            "SELECT * FROM t1 LEFT JOIN t2 USING (a)",
            "USING join condition",
            14,
            21,
        ),
        (
            "SELECT * FROM t1 RIGHT JOIN t2 USING (a)",
            "USING join condition",
            14,
            22,
        ),
        ("SELECT * FROM t1 STRAIGHT_JOIN t2", "STRAIGHT_JOIN", 14, 30),
        (
            "SELECT * FROM t1 STRAIGHT_JOIN t2 ON t1.a = t2.a",
            "STRAIGHT_JOIN",
            14,
            30,
        ),
        (
            "SELECT * FROM t1 JOIN LATERAL (SELECT 1) x ON TRUE",
            "LATERAL derived table",
            22,
            29,
        ),
        (
            "SELECT * FROM t1, LATERAL (SELECT 1) x",
            "LATERAL derived table",
            18,
            25,
        ),
        ("SELECT * FROM (SELECT 1) x", "subquery in FROM", 14, 24),
        (
            "SELECT * FROM t1 JOIN (SELECT 1) x ON TRUE",
            "subquery in FROM",
            22,
            32,
        ),
        (
            "SELECT * FROM (t1)",
            "parenthesized table reference in FROM",
            14,
            15,
        ),
        (
            "SELECT * FROM t1 JOIN (t2) ON TRUE",
            "parenthesized table reference in FROM",
            22,
            23,
        ),
        ("SELECT * FROM f()", "table function in FROM", 14, 15),
        (
            "SELECT * FROM t1 JOIN f(1, 2) ON TRUE",
            "table function in FROM",
            22,
            23,
        ),
    ] {
        assert_eq!(
            unsupported(sql),
            (production.to_string(), start, end),
            "wrong Unsupported for {sql:?}"
        );
    }
}

#[test]
fn join_keywords_and_full_alias_boundaries() {
    // 保留字裸写列名/别名 -> 语法错误；反引号形式可用且 unparse 重新加引号。
    for sql in ["SELECT join", "SELECT left", "SELECT on", "SELECT natural", "SELECT using"] {
        assert!(matches!(parse(sql), Err(ParseError::Syntax { .. })), "{sql}");
    }
    let sql = "SELECT * FROM `join` AS `left` JOIN `on` AS `right` ON `left`.x = `right`.x";
    let t = parse_ok(sql);
    let j = from_join(&t);
    assert_eq!(table_source(j.left.as_deref().expect("left")), ("", "join", "left", 14));
    assert_eq!(table_source(j.right.as_deref().expect("right")), ("", "on", "right", 36));
    assert_eq!(unparse(&t), sql);
    assert_eq!(parse_ok(&unparse(&t)), t);

    // FULL 是非保留字：`AS full` / 表名 `full` 仍可用（unparse 加反引号）。
    let t = parse_ok("SELECT full");
    let s = only_select(&t);
    assert_eq!(column(s.fields.fields[0].expr.as_ref().expect("expr")).2, "full");

    let t = parse_ok("SELECT * FROM t1 AS full JOIN t2 ON TRUE");
    let j = from_join(&t);
    assert_eq!(table_source(j.left.as_deref().expect("left")).2, "full");
    // 裸写 `AS full` 不是 canonical（unparse 会加反引号），只要求规范化稳定。
    let canonical = "SELECT * FROM t1 AS `full` JOIN t2 ON TRUE";
    assert_eq!(unparse(&t), canonical);
    assert_eq!(assert_reparse_stable("SELECT * FROM t1 AS full JOIN t2 ON TRUE"), canonical);
    assert_roundtrip(canonical);

    let t = parse_ok("SELECT * FROM full JOIN t2 ON TRUE");
    assert_eq!(table_source(from_join(&t).left.as_deref().expect("left")).1, "full");

    // 裸别名 FULL（没有 AS、且后面不是 JOIN）仍是合法别名；反引号别名也不受
    // 词法层的 FULL JOIN 拒绝影响。
    let t = parse_ok("SELECT * FROM t1 full");
    assert_eq!(table_source(from_join(&t).left.as_deref().expect("left")).2, "full");
    assert_eq!(unparse(&t), "SELECT * FROM t1 AS `full`");

    let t = parse_ok("SELECT * FROM t1 `FULL` JOIN t2 ON TRUE");
    assert_eq!(table_source(from_join(&t).left.as_deref().expect("left")).2, "FULL");
    assert_eq!(
        unparse(&t),
        "SELECT * FROM t1 AS `FULL` JOIN t2 ON TRUE"
    );

    // 小写拼写同样命中 FULL JOIN 拒绝（关键字大小写不敏感）。
    assert_eq!(
        unsupported("SELECT * FROM t1 full join t2 on t1.a = t2.a"),
        ("FULL JOIN".to_string(), 17, 26)
    );
}
