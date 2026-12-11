//! MySQL 集合运算片 golden：`SetOprStmt` / `SetOprSelectList` / `SetOprType`
//! 的 AST 形状与字节位置、`UNION`/`INTERSECT`/`EXCEPT` 的 `ALL`/`DISTINCT`
//! 变体、括号操作数、左结合平铺（TiDB 语法无 INTERSECT 高优先级）、
//! 尾操作数 `ORDER BY`/`LIMIT` 上提、canonical unparse、`parse -> unparse ->
//! parse` 同构，以及负例 span / 显式拒绝（WITH/CTE、TABLE、VALUES）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 1465、1709–1710、1865–1868、
//! 1882–1898、2237）。

use dendro_parse::dialect::my::ast::{
    Expr, ParseTree, SelectStmt, SetOprItem, SetOprSelectList, SetOprStmt, SetOprType, Statement,
    Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_setop(tree: &ParseTree) -> &SetOprStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::SetOpr(s) => s,
        other => panic!("expected SetOpr, got {other:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn select_item(item: &SetOprItem) -> &SelectStmt {
    match item {
        SetOprItem::Select(s) => s,
        other => panic!("expected Select item, got {other:?}"),
    }
}

fn list_item(item: &SetOprItem) -> &SetOprSelectList {
    match item {
        SetOprItem::SelectList(l) => l,
        other => panic!("expected SelectList item, got {other:?}"),
    }
}

fn int_value(e: Option<&Expr>) -> i64 {
    match e {
        Some(Expr::ValueExpr(v)) => match v.value {
            Value::Int(n) => n,
            ref other => panic!("expected Int value, got {other:?}"),
        },
        other => panic!("expected ValueExpr, got {other:?}"),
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
fn set_op_statement_shape_and_offsets() {
    // `SELECT 1 UNION SELECT 2`：平铺两项（*ast.SelectStmt），第二项携带算子。
    let t = parse_ok("SELECT 1 UNION SELECT 2");
    let s = only_setop(&t);
    assert!(!s.is_in_braces);
    assert_eq!(s.offset, 0, "SetOprStmt starts at first operand");
    assert_eq!(s.select_list.offset, 0);
    assert_eq!(s.select_list.after_set_operator, None);
    assert_eq!(s.order_by, None);
    assert_eq!(s.limit, None);
    assert_eq!(s.select_list.selects.len(), 2);

    let first = select_item(&s.select_list.selects[0]);
    assert_eq!(first.after_set_operator, None);
    assert_eq!(first.fields.fields[0].offset, 7);
    assert_eq!(int_value(first.fields.fields[0].expr.as_ref()), 1);

    let second = select_item(&s.select_list.selects[1]);
    assert_eq!(second.after_set_operator, Some(SetOprType::Union));
    assert_eq!(second.fields.fields[0].offset, 22);
    assert_eq!(int_value(second.fields.fields[0].expr.as_ref()), 2);
    // `is_select()` 覆盖 SetOpr（StatementList 据此接收）。
    assert!(t.stmts[0].is_select());
    assert_roundtrip("SELECT 1 UNION SELECT 2");

    // 带 FROM / WHERE 的操作数复用既有子句直译。
    let t = parse_ok("SELECT a FROM t WHERE a > 1 UNION SELECT b FROM u");
    let s = only_setop(&t);
    assert!(select_item(&s.select_list.selects[0]).from.is_some());
    assert!(select_item(&s.select_list.selects[0]).where_clause.is_some());
    assert!(select_item(&s.select_list.selects[1]).from.is_some());
    assert_roundtrip("SELECT a FROM t WHERE a > 1 UNION SELECT b FROM u");
}

#[test]
fn set_operator_and_all_distinct_variants() {
    // (SQL, 期望算子, 第二项表达式起点)
    for (sql, tp, second_off) in [
        ("SELECT 1 UNION SELECT 2", SetOprType::Union, 22usize),
        ("SELECT 1 UNION DISTINCT SELECT 2", SetOprType::Union, 31),
        ("SELECT 1 UNION ALL SELECT 2", SetOprType::UnionAll, 26),
        ("SELECT 1 INTERSECT SELECT 2", SetOprType::Intersect, 26),
        ("SELECT 1 INTERSECT ALL SELECT 2", SetOprType::IntersectAll, 30),
        ("SELECT 1 EXCEPT SELECT 2", SetOprType::Except, 23),
        ("SELECT 1 EXCEPT ALL SELECT 2", SetOprType::ExceptAll, 27),
    ] {
        let t = parse_ok(sql);
        let s = only_setop(&t);
        let second = select_item(&s.select_list.selects[1]);
        assert_eq!(second.after_set_operator, Some(tp), "operator for {sql:?}");
        assert_eq!(second.fields.fields[0].offset, second_off, "offset for {sql:?}");
    }

    // `UNION DISTINCT` 与 `UNION` 同 AST（`DISTINCT` 不进入 AST），canonical 省略。
    assert_eq!(
        assert_reparse_stable("select 1 union distinct select 2"),
        "SELECT 1 UNION SELECT 2"
    );
    // `ALL` 变体必须保留，canonical 重建。
    assert_roundtrip("SELECT 1 UNION ALL SELECT 2");
    assert_roundtrip("SELECT 1 INTERSECT ALL SELECT 2");
    assert_roundtrip("SELECT 1 EXCEPT ALL SELECT 2");
    // 不写 / DISTINCT 的规范拼写。
    assert_roundtrip("SELECT 1 INTERSECT SELECT 2");
    assert_roundtrip("SELECT 1 EXCEPT SELECT 2");
}

#[test]
fn parenthesized_operands() {
    // `(SELECT 1) UNION (SELECT 2)`：两个操作数都是嵌套 SetOprSelectList
    // （上游在单操作数分组上恒加括号）。
    let t = parse_ok("(SELECT 1) UNION (SELECT 2)");
    let s = only_setop(&t);
    assert_eq!(s.select_list.selects.len(), 2);

    let g0 = list_item(&s.select_list.selects[0]);
    assert_eq!(g0.offset, 0, "left paren offset");
    assert_eq!(g0.after_set_operator, None);
    assert_eq!(g0.selects.len(), 1);
    assert_eq!(select_item(&g0.selects[0]).fields.fields[0].offset, 8);

    let g1 = list_item(&s.select_list.selects[1]);
    assert_eq!(g1.offset, 17, "second left paren offset");
    assert_eq!(g1.after_set_operator, Some(SetOprType::Union));
    assert_eq!(select_item(&g1.selects[0]).fields.fields[0].offset, 25);
    assert_roundtrip("(SELECT 1) UNION (SELECT 2)");

    // 多余括号被折叠（`((SELECT 1))` → 一个括号）；canonical 只有一个括号。
    assert_eq!(
        assert_reparse_stable("((SELECT 1)) UNION SELECT 2"),
        "(SELECT 1) UNION SELECT 2"
    );

    // 括号内是集合运算：分组展平内层 selects，尾算子挂在分组上。
    let t = parse_ok("(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3");
    let s = only_setop(&t);
    let g0 = list_item(&s.select_list.selects[0]);
    assert_eq!(g0.offset, 0);
    assert_eq!(g0.selects.len(), 2, "inner UNION flattens into the group");
    assert_eq!(
        select_item(&g0.selects[1]).after_set_operator,
        Some(SetOprType::Union)
    );
    let outer = select_item(&s.select_list.selects[1]);
    assert_eq!(outer.after_set_operator, Some(SetOprType::Intersect));
    assert_eq!(outer.fields.fields[0].offset, 43);
    assert_roundtrip("(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3");

    // 顶层 `(SELECT …)`：SelectStmt 单独成句，IsInBraces 置位。
    let t = parse_ok("(SELECT 1)");
    let sel = only_select(&t);
    assert!(sel.is_in_braces);
    assert_eq!(sel.fields.fields[0].offset, 8);
    assert_roundtrip("(SELECT 1)");

    // 顶层 `(… UNION …)`：SetOprStmt 单独成句，IsInBraces 置位。
    let t = parse_ok("(SELECT 1 UNION SELECT 2)");
    let s = only_setop(&t);
    assert!(s.is_in_braces);
    assert_eq!(s.offset, 1, "inner SetOprStmt starts at first SELECT");
    assert_roundtrip("(SELECT 1 UNION SELECT 2)");

    // 混合：普通 + 括号操作数。
    assert_roundtrip("SELECT 1 UNION (SELECT 2 UNION SELECT 3)");
    assert_roundtrip("SELECT 1 UNION ALL (SELECT 2)");
    assert_roundtrip("(SELECT 1) UNION (SELECT 2) UNION (SELECT 3)");
}

#[test]
fn associativity_is_flat_and_left_to_right() {
    // TiDB 语法把 UNION/INTERSECT/EXCEPT 放在同一左递归列表里：没有
    // MySQL 8 的 INTERSECT 高优先级，而是按出现顺序左结合平铺。
    let t = parse_ok("SELECT 1 UNION ALL SELECT 2 INTERSECT SELECT 3");
    let s = only_setop(&t);
    assert_eq!(s.select_list.selects.len(), 3);
    let ops: Vec<Option<SetOprType>> = s
        .select_list
        .selects
        .iter()
        .map(|i| i.after_set_operator())
        .collect();
    assert_eq!(
        ops,
        vec![None, Some(SetOprType::UnionAll), Some(SetOprType::Intersect)]
    );
    let offs: Vec<usize> = s
        .select_list
        .selects
        .iter()
        .map(|i| select_item(i).fields.fields[0].offset)
        .collect();
    assert_eq!(offs, vec![7, 26, 45]);
    assert_roundtrip("SELECT 1 UNION ALL SELECT 2 INTERSECT SELECT 3");

    // 三连 UNION 平铺、末项算子链。
    let t = parse_ok("SELECT 1 UNION SELECT 2 UNION SELECT 3");
    let s = only_setop(&t);
    assert_eq!(s.select_list.selects.len(), 3);
    assert_eq!(
        s.select_list.selects[2].after_set_operator(),
        Some(SetOprType::Union)
    );
    assert_roundtrip("SELECT 1 UNION SELECT 2 UNION SELECT 3");

    // 括号显式改变分组（左操作数成为嵌套分组）。
    let t = parse_ok("(SELECT 1 UNION SELECT 2) UNION SELECT 3");
    let s = only_setop(&t);
    assert_eq!(s.select_list.selects.len(), 2);
    let g0 = list_item(&s.select_list.selects[0]);
    assert_eq!(g0.selects.len(), 2);
    assert_eq!(
        select_item(&s.select_list.selects[1]).after_set_operator,
        Some(SetOprType::Union)
    );
    assert_roundtrip("(SELECT 1 UNION SELECT 2) UNION SELECT 3");

    // 四种算子串联：每项的 AfterSetOperator 精确对应其前算子。
    assert_roundtrip("SELECT 1 UNION ALL SELECT 2 EXCEPT SELECT 3 INTERSECT SELECT 4");
}

#[test]
fn trailing_order_by_limit_are_hoisted() {
    // 尾操作数的 ORDER BY / LIMIT 上提到 SetOprStmt，并在 SelectStmt 上清空。
    let t = parse_ok("SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1");
    let s = only_setop(&t);
    let ob = s.order_by.as_ref().expect("hoisted ORDER BY");
    assert_eq!(ob.pos, 24, "ORDER keyword offset");
    assert_eq!(ob.items[0].pos, 33);
    let lim = s.limit.as_ref().expect("hoisted LIMIT");
    assert_eq!(lim.pos, 35, "LIMIT keyword offset");
    assert_eq!(int_value(lim.count.as_deref()), 1);
    let second = select_item(&s.select_list.selects[1]);
    assert!(second.order_by.is_none(), "operand ORDER BY cleared");
    assert!(second.limit.is_none(), "operand LIMIT cleared");
    assert_roundtrip("SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1");

    // `LIMIT offset, count` 规范化保留。
    let t = parse_ok("SELECT 1 UNION SELECT 2 LIMIT 1, 2");
    let lim = only_setop(&t).limit.as_ref().expect("LIMIT");
    assert_eq!(lim.pos, 24);
    assert_eq!(int_value(lim.offset.as_deref()), 1);
    assert_eq!(int_value(lim.count.as_deref()), 2);
    assert_roundtrip("SELECT 1 UNION SELECT 2 LIMIT 1, 2");

    // 非尾操作数的 ORDER BY/LIMIT 留在其 SelectStmt 内（上游语义）。
    let t = parse_ok("SELECT 1 ORDER BY 1 UNION SELECT 2");
    let s = only_setop(&t);
    assert!(s.order_by.is_none(), "no hoisting from non-tail operand");
    assert!(select_item(&s.select_list.selects[0]).order_by.is_some());
    assert!(select_item(&s.select_list.selects[1]).order_by.is_none());
    assert_roundtrip("SELECT 1 ORDER BY 1 UNION SELECT 2");

    // 括号操作数内部的 ORDER BY/LIMIT 不参与上提。
    let t = parse_ok("SELECT 1 UNION (SELECT 2 ORDER BY 1)");
    let s = only_setop(&t);
    assert!(s.order_by.is_none());
    let g1 = list_item(&s.select_list.selects[1]);
    assert!(select_item(&g1.selects[0]).order_by.is_some());
    assert_roundtrip("SELECT 1 UNION (SELECT 2 ORDER BY 1)");

    // 单操作数分组 + ORDER BY/LIMIT（`SubSelect OrderBy [SelectStmtLimit]`）。
    let t = parse_ok("(SELECT 1) ORDER BY 1");
    let s = only_setop(&t);
    assert_eq!(s.order_by.as_ref().expect("ORDER BY").pos, 11);
    assert_eq!(s.order_by.as_ref().unwrap().items[0].pos, 20);
    assert_roundtrip("(SELECT 1) ORDER BY 1");

    let t = parse_ok("(SELECT 1) LIMIT 1");
    let s = only_setop(&t);
    let lim = s.limit.as_ref().expect("LIMIT");
    assert_eq!(lim.pos, 11);
    assert_eq!(int_value(lim.count.as_deref()), 1);
    assert_roundtrip("(SELECT 1) LIMIT 1");
    assert_roundtrip("(SELECT 1) ORDER BY 1 LIMIT 1");
}

#[test]
fn canonical_unparse_and_roundtrip() {
    for sql in [
        "SELECT 1 UNION SELECT 2",
        "SELECT 1 UNION ALL SELECT 2",
        "SELECT 1 INTERSECT SELECT 2",
        "SELECT 1 EXCEPT SELECT 2",
        "SELECT 1 UNION ALL SELECT 2 EXCEPT SELECT 3 INTERSECT SELECT 4",
        "(SELECT 1) UNION (SELECT 2)",
        "(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3",
        "SELECT a FROM t UNION SELECT b FROM u",
        "SELECT a FROM t WHERE a > 1 UNION SELECT b FROM u WHERE b < 2",
        "SELECT COUNT(*) FROM t UNION SELECT SUM(a) FROM u",
        "SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1",
        "SELECT 1 UNION SELECT 2 LIMIT 1, 2",
        "(SELECT 1) ORDER BY 1",
        "(SELECT 1) LIMIT 1",
        "(SELECT 1)",
        "(SELECT 1 UNION SELECT 2)",
        "SELECT 1 UNION (SELECT 2 UNION SELECT 3)",
        "SELECT 1 ORDER BY 1 UNION SELECT 2 LIMIT 1",
        "SELECT 1 UNION SELECT 2; SELECT 3",
    ] {
        assert_roundtrip(sql);
    }

    // 大小写/空白规范化。
    assert_eq!(
        assert_reparse_stable("select 1 union all ( select 2 )"),
        "SELECT 1 UNION ALL (SELECT 2)"
    );
    assert_eq!(
        assert_reparse_stable("(select 1) intersect select 2"),
        "(SELECT 1) INTERSECT SELECT 2"
    );
}

#[test]
fn negative_syntax_spans() {
    // (SQL, span start, span end)
    for (sql, start, end) in [
        // UNION 后缺操作数（错误定位在 UNION 上）。
        ("SELECT 1 UNION", 9, 14),
        // 语句起始的 UNION。
        ("UNION SELECT 1", 0, 5),
        // `UNION ALL ALL`：第二个 ALL 处语法错误。
        ("SELECT 1 UNION ALL ALL SELECT 2", 19, 22),
        // 尾操作数不完整。
        ("SELECT 1 UNION SELECT", 15, 21),
        // 上提的 LIMIT / ORDER BY 不完整。
        ("SELECT 1 UNION SELECT 2 LIMIT", 24, 29),
        ("SELECT 1 UNION SELECT 2 ORDER BY", 30, 32),
        // 括号操作数为空。
        ("SELECT 1 UNION ()", 16, 17),
        // 括号左操作数后缺操作数。
        ("(SELECT 1) UNION", 11, 16),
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

    // `UNION` / `TABLE` / `VALUES` / `ROW` 是保留字：裸写作列名是语法错误。
    for sql in [
        "SELECT union FROM t",
        "SELECT intersect FROM t",
        "SELECT except FROM t",
        "SELECT table FROM t",
        "SELECT values FROM t",
        "SELECT row FROM t",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
    // 反引号形式仍是标识符，canonical 输出保持反引号且可再解析。
    assert_roundtrip("SELECT `union`, `intersect`, `except` FROM t");
    let t = parse_ok("SELECT `union` FROM t");
    match only_select(&t).fields.fields[0].expr.as_ref().expect("expr") {
        Expr::ColumnNameExpr(c) => assert_eq!(c.name.name, "union"),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

#[test]
fn explicit_rejects_for_union_adjacent_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // WITH/CTE（普通 SELECT、括号 SELECT、集合运算三种入口）。
        (
            "WITH x AS (SELECT 1) SELECT * FROM x",
            "WITH clause (CTE)",
            0,
            20,
        ),
        (
            "WITH x AS (SELECT 1) (SELECT * FROM x)",
            "WITH clause (CTE)",
            0,
            20,
        ),
        (
            "WITH x AS (SELECT 1) SELECT * FROM x UNION SELECT 2",
            "WITH clause (CTE)",
            0,
            20,
        ),
        (
            "SELECT 1 UNION (WITH x AS (SELECT 1) SELECT * FROM x)",
            "WITH clause (CTE)",
            16,
            36,
        ),
        // TABLE 语句（含作为集合运算操作数）。
        ("TABLE t", "TABLE statement", 0, 5),
        ("TABLE t UNION SELECT 1", "TABLE statement", 0, 5),
        ("SELECT 1 UNION TABLE t", "TABLE statement", 15, 20),
        // VALUES（表值构造）语句（含作为集合运算操作数）。
        ("VALUES ROW(1)", "VALUES statement", 0, 6),
        (
            "VALUES ROW(1) UNION VALUES ROW(2)",
            "VALUES statement",
            0,
            6,
        ),
        (
            "SELECT 1 UNION VALUES ROW(1)",
            "VALUES statement",
            15,
            21,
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
}
