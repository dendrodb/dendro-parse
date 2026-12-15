//! MySQL 片 38 golden：oracle 快照剩余 22 条缺口（gap=22）逐族转正。
//!
//! 覆盖全部 22 条原句 + 各族 AST 形状/字节位置/canonical unparse 往返、
//! 关键语法拒绝面与保留的显式拒绝。canonical 规则沿用既有约定：非 canonical
//! 输入（`FULL JOIN` 别名、`ADDDATE` 省略 INTERVAL 单位写法、`WITH CHECK
//! OPTION` 省略 CASCADED、`LONG`/`LONG VARBINARY` 归一 MEDIUMTEXT/MEDIUMBLOB
//! 等）只要求 unparse 后成为稳定不动点。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.20。

use dendro_parse::dialect::my::ast::{
    Expr, FieldTypeTp, JoinType, ParseTree, ResultSetNode, SelectStmt, SelectStmtKind,
    Statement, TimeUnit, Value, ViewCheckOption, WildCardField,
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

fn syntax_error(sql: &str) -> (usize, usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => (span.start.offset, span.end.offset),
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

/// canonical 输入：unparse 逐字节重建 + 再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
    assert_eq!(unparse(&b), text, "unparse is not idempotent for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点（返回 canonical 文本）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected unsupported marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(unparse(&b), text, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text), "canonical AST unstable for {sql:?}");
    text
}

// ---------------------------------------------------------------------------
// 全部 22 条原句
// ---------------------------------------------------------------------------

#[test]
fn all_22_oracle_gap_statements_parse_and_canonicalize() {
    // (原句, 本仓 canonical 文本)
    for (sql, canonical) in [
        (
            "SELECT * FROM t1 FULL JOIN t2 ON t1.a = t2.a",
            "SELECT * FROM t1 AS `FULL` JOIN t2 ON t1.a = t2.a",
        ),
        (
            "SELECT * FROM t1 FULL JOIN t2 USING (a, b)",
            "SELECT * FROM t1 AS `FULL` JOIN t2 USING (a, b)",
        ),
        ("SELECT db.f(1)", "SELECT db.f(1)"),
        ("SELECT foo(VARIADIC a)", "SELECT foo(VARIADIC a)"),
        ("SELECT t.* FROM t", "SELECT t.* FROM t"),
        ("VALUES ROW(1)", "VALUES ROW(1)"),
        ("SELECT * FROM (t1)", "SELECT * FROM (t1)"),
        (
            "SELECT * FROM LATERAL (SELECT 1) d",
            "SELECT * FROM LATERAL (SELECT 1) d",
        ),
        (
            "SELECT * FROM t1 JOIN LATERAL (SELECT 1) d ON TRUE",
            "SELECT * FROM t1 JOIN LATERAL (SELECT 1) d ON TRUE",
        ),
        ("SELECT a COLLATE utf8_bin", "SELECT a COLLATE utf8_bin"),
        (
            "CREATE TABLE t (a ENUM('a', 'b'))",
            "CREATE TABLE t (a ENUM('a', 'b'))",
        ),
        ("CREATE TABLE t (a SET('a', 'b'))", "CREATE TABLE t (a SET('a', 'b'))"),
        ("CREATE TABLE t (a JSON)", "CREATE TABLE t (a JSON)"),
        ("CREATE TABLE t (a BIT)", "CREATE TABLE t (a BIT)"),
        ("CREATE TABLE t (a YEAR)", "CREATE TABLE t (a YEAR)"),
        ("CREATE TABLE t (a VECTOR(3))", "CREATE TABLE t (a VECTOR(3))"),
        ("CREATE TABLE t (a LONG VARCHAR)", "CREATE TABLE t (a LONG VARCHAR)"),
        (
            "CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION",
            "CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION",
        ),
        (
            "SELECT DATE_ADD(a, INTERVAL 1 DAY)",
            "SELECT DATE_ADD(a, INTERVAL 1 DAY)",
        ),
        ("SELECT ADDDATE(a, 1)", "SELECT ADDDATE(a, 1)"),
        (
            "SELECT d + INTERVAL (1 + 2) HOUR",
            "SELECT d + INTERVAL (1 + 2) HOUR",
        ),
        (
            "SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t",
            "SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t",
        ),
    ] {
        let tree = parse_ok(sql);
        assert_eq!(unparse(&tree), canonical, "canonical for {sql:?}");
        assert_roundtrip(canonical);
    }
}

// ---------------------------------------------------------------------------
// 1. FULL JOIN -> FULL 裸表别名
// ---------------------------------------------------------------------------

#[test]
fn full_join_is_bare_full_alias() {
    for sql in [
        "SELECT * FROM t1 FULL JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 FULL JOIN t2 USING (a, b)",
    ] {
        let t = parse_ok(sql);
        let j = &only_select(&t).from.as_ref().unwrap().table_refs;
        assert_eq!(j.tp, JoinType::CrossJoin, "{sql}");
        match j.left.as_deref() {
            Some(ResultSetNode::TableSource(ts)) => {
                assert_eq!(ts.as_name, "FULL");
                assert_eq!(ts.table_name().unwrap().name, "t1");
            }
            other => panic!("expected left TableSource, got {other:?}"),
        }
        assert!(matches!(
            j.right.as_deref(),
            Some(ResultSetNode::TableSource(ts)) if ts.table_name().unwrap().name == "t2"
        ));
    }
    // 既有别名/表名语义不变；FULL OUTER 与条件后的 FULL JOIN 仍拒。
    assert_reparse_stable("SELECT * FROM t1 AS full JOIN t2 ON TRUE");
    assert_reparse_stable("SELECT * FROM full JOIN t2 ON TRUE");
    assert_reparse_stable("SELECT full");
    let _ = syntax_error("SELECT * FROM t1 FULL OUTER JOIN t2 ON t1.a = t2.a");
    let _ = syntax_error(
        "SELECT * FROM t1 JOIN t2 ON t1.a = t2.a FULL JOIN t3 ON t2.b = t3.b",
    );
}

// ---------------------------------------------------------------------------
// 2/3. 模式限定函数 + UDF 实参别名（VARIADIC a）
// ---------------------------------------------------------------------------

#[test]
fn schema_qualified_function_and_udf_arg_alias() {
    let t = parse_ok("SELECT db.f(1)");
    match field_expr(&t) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.schema, "db");
            assert_eq!(f.fn_name, "f");
            assert_eq!(f.tp, dendro_parse::dialect::my::ast::FuncCallExprType::Generic);
            assert_eq!(f.offset, 7);
            assert_eq!(f.args.len(), 1);
            assert!(matches!(
                &f.args[0],
                Expr::ValueExpr(v) if v.value == Value::Int(1) && v.offset == 12
            ));
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT db.f(1)");
    // MySQL 模式限定函数参数是 ExpressionList（不接受 UDF 别名）。
    let _ = syntax_error("SELECT db.f(a b)");

    let t = parse_ok("SELECT foo(VARIADIC a)");
    match field_expr(&t) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.schema, "");
            assert_eq!(f.fn_name, "foo");
            assert_eq!(f.offset, 7);
            assert_eq!(f.args.len(), 1);
            match &f.args[0] {
                Expr::UdfExpr(u) => {
                    assert_eq!(u.offset, 11);
                    assert_eq!(u.as_name, "a");
                    assert!(!u.explicit_as);
                    match u.expr.as_ref() {
                        Expr::ColumnNameExpr(c) => {
                            assert_eq!(c.name.name, "VARIADIC");
                            assert_eq!(c.offset, 11);
                        }
                        other => panic!("expected ColumnNameExpr, got {other:?}"),
                    }
                }
                other => panic!("expected UdfExpr, got {other:?}"),
            }
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT foo(VARIADIC a)");
    // 其余 UDF 实参别名形态（MySQL `udf_expr: expr select_alias`）。
    assert_roundtrip("SELECT foo(a b)");
    assert_roundtrip("SELECT foo(a AS b)");
    assert_roundtrip("SELECT foo(VARIADIC a, b)");
    // 聚合/关键字函数不走 UDF 实参别名。
    let _ = syntax_error("SELECT SUM(a b)");
    let _ = syntax_error("SELECT DATE_ADD(a b)");
}

// ---------------------------------------------------------------------------
// 4. 限定通配符
// ---------------------------------------------------------------------------

#[test]
fn qualified_wildcard_fields() {
    let t = parse_ok("SELECT t.* FROM t");
    let f = &only_select(&t).fields.fields[0];
    assert_eq!(f.offset, 7);
    assert_eq!(
        f.wild_card,
        Some(WildCardField { schema: String::new(), table: "t".to_string() })
    );
    assert_roundtrip("SELECT t.* FROM t");

    let t = parse_ok("SELECT db.t.* FROM db.t");
    let f = &only_select(&t).fields.fields[0];
    assert_eq!(f.offset, 7);
    assert_eq!(
        f.wild_card,
        Some(WildCardField { schema: "db".to_string(), table: "t".to_string() })
    );
    assert_roundtrip("SELECT db.t.* FROM db.t");
}

// ---------------------------------------------------------------------------
// 5. VALUES ROW(...) 独立语句
// ---------------------------------------------------------------------------

#[test]
fn values_row_statement() {
    let t = parse_ok("VALUES ROW(1)");
    let s = only_select(&t);
    assert_eq!(s.kind, SelectStmtKind::Values);
    assert_eq!(s.from, None);
    assert_eq!(s.lists.len(), 1);
    assert_eq!(s.lists[0].offset, 7);
    assert_eq!(s.lists[0].values.len(), 1);
    assert!(matches!(
        &s.lists[0].values[0],
        Expr::ValueExpr(v) if v.value == Value::Int(1) && v.offset == 11
    ));
    assert_roundtrip("VALUES ROW(1)");

    let t = parse_ok("VALUES ROW(1), ROW(2)");
    assert_eq!(only_select(&t).lists.len(), 2);
    assert_roundtrip("VALUES ROW(1), ROW(2)");
    assert_roundtrip("VALUES ROW(1) UNION VALUES ROW(2)");
    assert_roundtrip("SELECT 1 UNION VALUES ROW(1)");
    assert_roundtrip("VALUES ROW(1) ORDER BY 1 LIMIT 2");
    // MySQL 要求 VALUES 行使用 ROW(...) 显式行构造器。
    let _ = syntax_error("VALUES (1)");
}

// ---------------------------------------------------------------------------
// 6/7. 括号表引用 + LATERAL 派生表
// ---------------------------------------------------------------------------

#[test]
fn parenthesized_table_refs_and_lateral() {
    let t = parse_ok("SELECT * FROM (t1)");
    let j = &only_select(&t).from.as_ref().unwrap().table_refs;
    assert!(j.explicit_parens);
    assert!(j.right.is_none());
    match j.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.table_name().unwrap().name, "t1");
            assert_eq!(ts.offset, 15);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM (t1)");
    assert_roundtrip("SELECT * FROM (t1, t2)");
    assert_roundtrip("SELECT * FROM (t1 JOIN t2 ON TRUE)");
    assert_roundtrip("SELECT * FROM t1 JOIN (t2) ON TRUE");
    // 括号表引用无别名位（MySQL `(t1) AS a` 是 1064）。
    let _ = syntax_error("SELECT * FROM (t1) AS a");
    let _ = syntax_error("SELECT * FROM (t1) a");

    let t = parse_ok("SELECT * FROM LATERAL (SELECT 1) d");
    match only_select(&t).from.as_ref().unwrap().table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.offset, 14);
            assert!(ts.lateral);
            assert_eq!(ts.as_name, "d");
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM LATERAL (SELECT 1) d");
    assert_eq!(
        assert_reparse_stable("SELECT * FROM LATERAL (SELECT 1) AS d"),
        "SELECT * FROM LATERAL (SELECT 1) d"
    );
    assert_roundtrip("SELECT * FROM t1 JOIN LATERAL (SELECT 1) d ON TRUE");
    assert_roundtrip("SELECT * FROM t1, LATERAL (SELECT 1) d");
    // MySQL LATERAL 只能跟 table_subquery。
    let _ = syntax_error("SELECT * FROM LATERAL (t1) d");
}

// ---------------------------------------------------------------------------
// 8. 表达式 COLLATE
// ---------------------------------------------------------------------------

#[test]
fn expression_collate() {
    let t = parse_ok("SELECT a COLLATE utf8_bin");
    match field_expr(&t) {
        Expr::SetCollationExpr(sc) => {
            assert_eq!(sc.offset, 7);
            assert_eq!(sc.collate, "utf8_bin");
            match sc.expr.as_ref() {
                Expr::ColumnNameExpr(c) => {
                    assert_eq!(c.name.name, "a");
                    assert_eq!(c.offset, 7);
                }
                other => panic!("expected ColumnNameExpr, got {other:?}"),
            }
        }
        other => panic!("expected SetCollationExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT a COLLATE utf8_bin");
    assert_eq!(
        assert_reparse_stable("SELECT a COLLATE 'utf8_bin'"),
        "SELECT a COLLATE utf8_bin"
    );
    assert_roundtrip("SELECT a COLLATE binary");
    assert_roundtrip("SELECT a COLLATE utf8_bin COLLATE utf8_general_ci");
    assert_roundtrip("SELECT (a + b) COLLATE utf8_bin");
    // COLLATE 右侧必须是 collation 名（标识符/字符串），不能是数字。
    let _ = syntax_error("SELECT a COLLATE 1");
}

// ---------------------------------------------------------------------------
// 9. DDL 类型族
// ---------------------------------------------------------------------------

#[test]
fn ddl_type_matrix_enum_set_json_bit_year_vector_long() {
    let table = |sql: &str| -> dendro_parse::dialect::my::ast::FieldType {
        let t = parse_ok(sql);
        match &t.stmts[0] {
            Statement::CreateTable(c) => c.cols[0].tp.clone(),
            other => panic!("expected CreateTable, got {other:?}"),
        }
    };
    let en = table("CREATE TABLE t (a ENUM('a', 'b'))");
    assert_eq!(en.tp, FieldTypeTp::Enum);
    assert_eq!(en.flen, 1);
    assert_eq!(en.elems, vec!["a", "b"]);
    assert_eq!(en.offset, 18);
    assert_roundtrip("CREATE TABLE t (a ENUM('a', 'b'))");

    let st = table("CREATE TABLE t (a SET('a', 'b'))");
    assert_eq!(st.tp, FieldTypeTp::Set);
    assert_eq!(st.flen, 3);
    assert_eq!(st.elems, vec!["a", "b"]);
    assert_roundtrip("CREATE TABLE t (a SET('a', 'b'))");

    let js = table("CREATE TABLE t (a JSON)");
    assert_eq!(js.tp, FieldTypeTp::Json);
    assert_eq!(js.flen, -1);
    assert_eq!(js.decimal, 0);
    assert_roundtrip("CREATE TABLE t (a JSON)");

    let bi = table("CREATE TABLE t (a BIT)");
    assert_eq!(bi.tp, FieldTypeTp::Bit);
    assert_eq!(bi.flen, 1);
    assert_roundtrip("CREATE TABLE t (a BIT)");
    assert_roundtrip("CREATE TABLE t (a BIT(8))");
    assert_eq!(table("CREATE TABLE t (a BIT(8))").flen, 8);

    let yr = table("CREATE TABLE t (a YEAR)");
    assert_eq!(yr.tp, FieldTypeTp::Year);
    assert_eq!(yr.flen, -1);
    assert_roundtrip("CREATE TABLE t (a YEAR)");
    assert_roundtrip("CREATE TABLE t (a YEAR(4))");

    let vec = table("CREATE TABLE t (a VECTOR(3))");
    assert_eq!(vec.tp, FieldTypeTp::Vector);
    assert_eq!(vec.flen, 3);
    assert_eq!(vec.decimal, 0);
    assert_roundtrip("CREATE TABLE t (a VECTOR(3))");

    let lv = table("CREATE TABLE t (a LONG VARCHAR)");
    assert_eq!(lv.tp, FieldTypeTp::MediumBlob);
    assert!(!lv.binary);
    assert!(lv.long_varchar);
    assert_eq!(lv.offset, 18);
    assert_roundtrip("CREATE TABLE t (a LONG VARCHAR)");
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a LONG)"),
        "CREATE TABLE t (a MEDIUMTEXT)"
    );
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a LONG VARBINARY)"),
        "CREATE TABLE t (a MEDIUMBLOB)"
    );

    // ENUM() 语法拒绝；CAST VECTOR 保持显式拒绝（片 37 hard 校准）；
    // CAST JSON 既有行为保持。
    let _ = syntax_error("CREATE TABLE t (a ENUM())");
    match parse("SELECT CAST(a AS VECTOR(3))") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "CAST target type (VECTOR)");
            assert_eq!((span.start.offset, span.end.offset), (17, 23));
        }
        other => panic!("expected Unsupported CAST VECTOR, got {other:?}"),
    }
    assert_roundtrip("SELECT CAST(a AS JSON)");
}

// ---------------------------------------------------------------------------
// 10. CREATE VIEW CHECK OPTION
// ---------------------------------------------------------------------------

#[test]
fn create_view_check_option() {
    let view = |sql: &str| -> dendro_parse::dialect::my::ast::CreateViewStmt {
        let t = parse_ok(sql);
        match &t.stmts[0] {
            Statement::CreateView(v) => (**v).clone(),
            other => panic!("expected CreateView, got {other:?}"),
        }
    };
    let v = view("CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION");
    assert_eq!(v.check_option, Some(ViewCheckOption::Cascaded));
    assert_roundtrip("CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION");
    let v = view("CREATE VIEW v AS SELECT 1 WITH LOCAL CHECK OPTION");
    assert_eq!(v.check_option, Some(ViewCheckOption::Local));
    assert_roundtrip("CREATE VIEW v AS SELECT 1 WITH LOCAL CHECK OPTION");
    // `WITH CHECK OPTION`（省略 CASCADED）等价 CASCADED。
    let v = view("CREATE VIEW v AS SELECT 1 WITH CHECK OPTION");
    assert_eq!(v.check_option, Some(ViewCheckOption::Cascaded));
    assert_eq!(
        assert_reparse_stable("CREATE VIEW v AS SELECT 1 WITH CHECK OPTION"),
        "CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION"
    );
    // `CHECK OPTION` 必须带 WITH（MySQL 1064）。
    let _ = syntax_error("CREATE VIEW v AS SELECT 1 CHECK OPTION");
}

// ---------------------------------------------------------------------------
// 11. DATE_ADD / ADDDATE / INTERVAL 括号化数量
// ---------------------------------------------------------------------------

#[test]
fn date_arith_function_forms_and_parenthesized_interval() {
    let t = parse_ok("SELECT DATE_ADD(a, INTERVAL 1 DAY)");
    match field_expr(&t) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.fn_name, "DATE_ADD");
            assert!(!f.interval_op, "function-call spelling keeps interval_op=false");
            assert_eq!(f.offset, 7);
            assert_eq!(f.args.len(), 3);
            match &f.args[0] {
                Expr::ColumnNameExpr(c) => assert_eq!(c.name.name, "a"),
                other => panic!("expected column, got {other:?}"),
            }
            assert!(matches!(&f.args[1], Expr::ValueExpr(v) if v.value == Value::Int(1)));
            assert!(matches!(
                &f.args[2],
                Expr::TimeUnitExpr(u) if u.unit == TimeUnit::Day
            ));
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT DATE_ADD(a, INTERVAL 1 DAY)");
    assert_roundtrip("SELECT DATE_SUB(a, INTERVAL 1 DAY)");
    assert_roundtrip("SELECT ADDDATE(a, 1)");
    assert_roundtrip("SELECT ADDDATE(a, INTERVAL 1 HOUR)");
    assert_roundtrip("SELECT SUBDATE(a, 1)");

    // `d + INTERVAL (1 + 2) HOUR`：括号化数量进 ParenthesesExpr，不再被
    // 单参 `INTERVAL(…)` 关键字函数路径截走。
    let t = parse_ok("SELECT d + INTERVAL (1 + 2) HOUR");
    match field_expr(&t) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.fn_name, "DATE_ADD");
            assert!(f.interval_op);
            assert_eq!(f.offset, 7);
            match &f.args[1] {
                Expr::ParenthesesExpr(p) => {
                    assert_eq!(p.offset, 20);
                    assert!(matches!(p.expr.as_ref(), Expr::BinaryOperationExpr(_)));
                }
                other => panic!("expected ParenthesesExpr, got {other:?}"),
            }
            assert!(matches!(&f.args[2], Expr::TimeUnitExpr(u) if u.unit == TimeUnit::Hour));
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT d + INTERVAL (1 + 2) HOUR");

    // MySQL `DATE_ADD(a, 1)` 是 1064（两参简写仅 ADDDATE/SUBDATE 有）。
    let _ = syntax_error("SELECT DATE_ADD(a, 1)");
    assert_roundtrip("SELECT date_add FROM t");
}

// ---------------------------------------------------------------------------
// 12. GROUP_CONCAT ... OVER
// ---------------------------------------------------------------------------

#[test]
fn group_concat_over_window() {
    let t = parse_ok("SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t");
    match field_expr(&t) {
        Expr::WindowFuncExpr(w) => {
            assert_eq!(w.name, "group_concat");
            assert_eq!(w.offset, 7);
            assert!(!w.distinct);
            assert_eq!(w.args.len(), 2);
            assert!(matches!(
                &w.args[0],
                Expr::ColumnNameExpr(c) if c.name.name == "a"
            ));
            assert!(matches!(
                &w.args[1],
                Expr::ValueExpr(v) if v.value == Value::Str(",".to_string())
            ));
            let order = w.order.as_ref().expect("inner ORDER BY");
            assert_eq!(order.items.len(), 1);
            assert!(matches!(
                &order.items[0].expr,
                Expr::ColumnNameExpr(c) if c.name.name == "b"
            ));
            let spec_order = w.spec.order_by.as_ref().expect("OVER ORDER BY");
            assert!(matches!(
                &spec_order.items[0].expr,
                Expr::ColumnNameExpr(c) if c.name.name == "c"
            ));
        }
        other => panic!("expected WindowFuncExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t");
    assert_roundtrip("SELECT GROUP_CONCAT(a) OVER (ORDER BY b) FROM t");
    assert_roundtrip(
        "SELECT GROUP_CONCAT(DISTINCT a ORDER BY b SEPARATOR ';') OVER (ORDER BY c) FROM t",
    );
    // 其他聚合不接受聚合内 ORDER BY（MySQL 1064）。
    let _ = syntax_error("SELECT SUM(a ORDER BY b) OVER (ORDER BY c) FROM t");
}
