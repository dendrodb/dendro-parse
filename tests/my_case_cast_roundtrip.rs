//! MySQL CASE/CAST/CONVERT/类型化字面量片 golden：TiDB 形状的
//! `CaseExpr` / `WhenClause` / `FuncCastExpr`（CONVERT 同节点 +
//! `CastFunctionType`）与类型化字面量（`DATE '…'` 等，TiDB 用
//! `FuncCallExpr{FnName: "date"}` 表示）的 AST、字节位置、CAST 默认长度/
//! 小数位、canonical unparse、`parse -> unparse -> parse` 同构、负例 span
//! 与显式拒绝。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（§3.9 CASE/CAST 片）。

use dendro_parse::dialect::my::ast::{
    CaseExpr, CastFunctionType, ColumnName, ColumnNameExpr, Expr, FieldList, FieldType,
    FieldTypeTp, FuncCallExpr, FuncCallExprType, FuncCastExpr, ParseTree, SelectField,
    SelectStmt, Statement, Value, WhenClause,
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

fn case(e: &Expr) -> &CaseExpr {
    match e {
        Expr::CaseExpr(c) => c,
        other => panic!("expected CaseExpr, got {other:?}"),
    }
}

fn cast(e: &Expr) -> &FuncCastExpr {
    match e {
        Expr::FuncCastExpr(c) => c,
        other => panic!("expected FuncCastExpr, got {other:?}"),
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

fn when(w: &WhenClause) -> (usize, &Expr, &Expr) {
    (w.offset, &w.expr, &w.result)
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
fn searched_case_ast_and_offsets() {
    let t = parse_ok("SELECT CASE WHEN a = 1 THEN 1 ELSE 2 END");
    let c = case(field_expr(&t));
    assert_eq!(c.offset, 7, "CASE offset");
    assert!(c.value.is_none(), "searched CASE has no compared value");
    assert_eq!(c.when_clauses.len(), 1);
    let (w_off, w_expr, w_result) = when(&c.when_clauses[0]);
    assert_eq!(w_off, 12, "WHEN offset");
    let cond = match w_expr {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected comparison, got {other:?}"),
    };
    assert_eq!(cond.offset, 17);
    assert_eq!(column(&cond.l), ("a", 17));
    assert_eq!(value(&cond.r), (&Value::Int(1), 21));
    assert_eq!(value(w_result), (&Value::Int(1), 28));
    assert_eq!(value(c.else_clause.as_deref().expect("ELSE")), (&Value::Int(2), 35));

    // 无 ELSE 的搜索 CASE。
    let t = parse_ok("SELECT CASE WHEN a THEN 1 END");
    let c = case(field_expr(&t));
    assert!(c.else_clause.is_none());
    assert_eq!(when(&c.when_clauses[0]).0, 12);
}

#[test]
fn simple_case_ast_and_offsets() {
    let t = parse_ok("SELECT CASE a WHEN 1 THEN 'x' WHEN 2 THEN 'y' ELSE 'z' END");
    let c = case(field_expr(&t));
    assert_eq!(c.offset, 7);
    assert_eq!(column(c.value.as_deref().expect("compared value")), ("a", 12));
    assert_eq!(c.when_clauses.len(), 2);
    let (w0, e0, r0) = when(&c.when_clauses[0]);
    let (w1, e1, r1) = when(&c.when_clauses[1]);
    assert_eq!(w0, 14);
    assert_eq!(value(e0), (&Value::Int(1), 19));
    assert_eq!(value(r0), (&Value::Str("x".into()), 26));
    assert_eq!(w1, 30);
    assert_eq!(value(e1), (&Value::Int(2), 35));
    assert_eq!(value(r1), (&Value::Str("y".into()), 42));
    assert_eq!(value(c.else_clause.as_deref().expect("ELSE")), (&Value::Str("z".into()), 51));
}

#[test]
fn nested_case_offsets() {
    let sql = "SELECT CASE WHEN a = 1 THEN CASE WHEN b = 2 THEN 3 END ELSE 4 END";
    let t = parse_ok(sql);
    let outer = case(field_expr(&t));
    assert_eq!(outer.offset, 7);
    let (w_off, _, w_result) = when(&outer.when_clauses[0]);
    assert_eq!(w_off, 12);
    let inner = case(w_result);
    assert_eq!(inner.offset, 28);
    assert!(inner.value.is_none());
    let (inner_when, _, inner_result) = when(&inner.when_clauses[0]);
    assert_eq!(inner_when, 33);
    assert_eq!(value(inner_result), (&Value::Int(3), 49));
    assert!(inner.else_clause.is_none());
    assert_eq!(value(outer.else_clause.as_deref().expect("ELSE")), (&Value::Int(4), 60));
}

#[test]
fn cast_types_and_defaults() {
    // (SQL, 目标类型, flen, decimal, unsigned)
    for (sql, tp, flen, decimal, unsigned) in [
        ("SELECT CAST(a AS SIGNED)", FieldTypeTp::Longlong, 22, 0, false),
        ("SELECT CAST(a AS SIGNED INTEGER)", FieldTypeTp::Longlong, 22, 0, false),
        ("SELECT CAST(a AS UNSIGNED)", FieldTypeTp::Longlong, 22, 0, true),
        ("SELECT CAST(a AS UNSIGNED INT)", FieldTypeTp::Longlong, 22, 0, true),
        ("SELECT CAST(a AS CHAR)", FieldTypeTp::VarString, -1, -1, false),
        ("SELECT CAST(a AS CHAR(10))", FieldTypeTp::String, 10, -1, false),
        // 片 37 MySQL 对齐：NCHAR[(n)] 在 MySQL 26.10 是合法 CAST 目标
        // （AST 同 CHAR，canonical 归一 CHAR[(n)]）。
        ("SELECT CAST(a AS NCHAR)", FieldTypeTp::VarString, -1, -1, false),
        ("SELECT CAST(a AS NCHAR(10))", FieldTypeTp::String, 10, -1, false),
        ("SELECT CAST(a AS DECIMAL)", FieldTypeTp::NewDecimal, 10, 0, false),
        ("SELECT CAST(a AS DECIMAL(10))", FieldTypeTp::NewDecimal, 10, 0, false),
        ("SELECT CAST(a AS DECIMAL(10, 2))", FieldTypeTp::NewDecimal, 10, 2, false),
        ("SELECT CAST(a AS DATE)", FieldTypeTp::Date, 10, 0, false),
        ("SELECT CAST(a AS TIME)", FieldTypeTp::Duration, 10, 0, false),
        ("SELECT CAST(a AS TIME(3))", FieldTypeTp::Duration, 14, 3, false),
        ("SELECT CAST(a AS DATETIME)", FieldTypeTp::Datetime, 19, 0, false),
        ("SELECT CAST(a AS DATETIME(3))", FieldTypeTp::Datetime, 23, 3, false),
    ] {
        let t = parse_ok(sql);
        let c = cast(field_expr(&t));
        assert_eq!(c.offset, 7, "CAST offset for {sql}");
        assert_eq!(c.function_type, CastFunctionType::CastFunction, "{sql}");
        assert!(!c.explicit_charset, "{sql}");
        assert_eq!(column(&c.expr), ("a", 12), "{sql}");
        assert_eq!(c.tp.tp, tp, "type for {sql}");
        assert_eq!(c.tp.flen, flen, "flen for {sql}");
        assert_eq!(c.tp.decimal, decimal, "decimal for {sql}");
        assert_eq!(c.tp.unsigned, unsigned, "unsigned for {sql}");
        assert!(!c.tp.binary, "binary flag for {sql}");
        assert_eq!(c.tp.offset, 17, "type keyword offset for {sql}");
    }

    // `CAST(x AS BINARY[(n)])`：TypeVarString/TypeString + BinaryFlag。
    for (sql, tp, flen) in [
        ("SELECT CAST(a AS BINARY)", FieldTypeTp::VarString, -1),
        ("SELECT CAST(a AS BINARY(10))", FieldTypeTp::String, 10),
    ] {
        let t = parse_ok(sql);
        let c = cast(field_expr(&t));
        assert_eq!(c.tp.tp, tp, "type for {sql}");
        assert_eq!(c.tp.flen, flen, "flen for {sql}");
        assert_eq!(c.tp.decimal, -1, "decimal for {sql}");
        assert!(c.tp.binary, "binary flag for {sql}");
        assert_eq!(c.tp.offset, 17, "type keyword offset for {sql}");
    }
}

#[test]
fn convert_uses_func_cast_expr() {
    let t = parse_ok("SELECT CONVERT(a, SIGNED)");
    let c = cast(field_expr(&t));
    assert_eq!(c.offset, 7);
    assert_eq!(c.function_type, CastFunctionType::CastConvertFunction);
    assert_eq!(column(&c.expr), ("a", 15));
    assert_eq!(c.tp.tp, FieldTypeTp::Longlong);
    assert_eq!(c.tp.flen, 22);
    assert_eq!(c.tp.offset, 18);

    // CAST 与 CONVERT 只在 FunctionType 上不同（类型节点各自带自己的
    // 关键字偏移，故只比较语义字段）。
    let t = parse_ok("SELECT CAST(a AS CHAR(10))");
    let casted = cast(field_expr(&t));
    let t = parse_ok("SELECT CONVERT(a, CHAR(10))");
    let converted = cast(field_expr(&t));
    assert_eq!(casted.tp.tp, converted.tp.tp);
    assert_eq!(casted.tp.flen, converted.tp.flen);
    assert_eq!(casted.tp.decimal, converted.tp.decimal);
    assert_eq!(casted.tp.unsigned, converted.tp.unsigned);
    assert_eq!(casted.tp.offset, 17);
    assert_eq!(converted.tp.offset, 18);
    assert_eq!(column(&casted.expr).0, column(&converted.expr).0);
    assert_ne!(casted.function_type, converted.function_type);
}

#[test]
fn typed_literals() {
    // (SQL, 关键字名, 字面量起点)
    for (sql, fn_name, lit_off) in [
        ("SELECT DATE '2020-01-01'", "date", 12),
        ("SELECT TIME '10:00:00'", "time", 12),
        ("SELECT TIMESTAMP '2020-01-01 10:00:00'", "timestamp", 17),
    ] {
        let t = parse_ok(sql);
        let e = field_expr(&t);
        let f: &FuncCallExpr = match e {
            Expr::FuncCallExpr(f) => f,
            other => panic!("expected FuncCallExpr for {sql}, got {other:?}"),
        };
        assert_eq!(f.tp, FuncCallExprType::Generic, "{sql}");
        assert_eq!(f.schema, "", "{sql}");
        assert_eq!(f.fn_name, fn_name, "{sql}");
        assert_eq!(f.offset, 7, "{sql}");
        assert_eq!(f.args.len(), 1, "{sql}");
        match &f.args[0] {
            Expr::ValueExpr(v) => {
                assert!(matches!(v.value, Value::Str(_)), "{sql}");
                assert_eq!(v.offset, lit_off, "{sql}");
            }
            other => panic!("expected ValueExpr argument for {sql}, got {other:?}"),
        }
    }
}

#[test]
fn case_and_cast_in_where_and_dml() {
    // WHERE：CASE 作比较左操作数。
    let t = parse_ok("SELECT a FROM t WHERE CASE WHEN a = 1 THEN 1 ELSE 0 END = 1");
    let w = only_select(&t).where_clause.as_ref().expect("WHERE");
    let eq = match w {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected comparison, got {other:?}"),
    };
    assert_eq!(eq.offset, 22);
    let c = case(&eq.l);
    assert_eq!(c.offset, 22);
    assert_eq!(value(&eq.r), (&Value::Int(1), 58));

    // WHERE：CAST 与类型化字面量。
    let t = parse_ok("SELECT a FROM t WHERE CAST(a AS SIGNED) > 0");
    let w = only_select(&t).where_clause.as_ref().expect("WHERE");
    let gt = match w {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected comparison, got {other:?}"),
    };
    assert_eq!(cast(&gt.l).offset, 22);
    assert_eq!(value(&gt.r), (&Value::Int(0), 42));

    let t = parse_ok("SELECT a FROM t WHERE d = DATE '2020-01-01'");
    let w = only_select(&t).where_clause.as_ref().expect("WHERE");
    let eq = match w {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected comparison, got {other:?}"),
    };
    let lit = match eq.r.as_ref() {
        Expr::FuncCallExpr(f) => f,
        other => panic!("expected typed literal, got {other:?}"),
    };
    assert_eq!(lit.fn_name, "date");
    assert_eq!(lit.offset, 26);

    // UPDATE 赋值：CASE。
    let t = parse_ok("UPDATE t SET a = CASE WHEN b = 1 THEN 2 ELSE 3 END");
    let u = match &t.stmts[0] {
        Statement::Update(u) => u,
        other => panic!("expected Update, got {other:?}"),
    };
    let c = case(&u.list[0].expr);
    assert_eq!(c.offset, 17);
    assert_eq!(c.when_clauses.len(), 1);

    // INSERT VALUES：CAST。
    let t = parse_ok("INSERT INTO t VALUES (CAST(1 AS SIGNED))");
    let ins = match &t.stmts[0] {
        Statement::Insert(i) => i,
        other => panic!("expected Insert, got {other:?}"),
    };
    let c = cast(&ins.lists[0][0]);
    assert_eq!(c.offset, 22);
    assert_eq!(value(&c.expr), (&Value::Int(1), 27));
    assert_eq!(c.tp.offset, 32);

    // DELETE WHERE：CAST 与比较。
    let t = parse_ok("DELETE FROM t WHERE CAST(a AS SIGNED) = 1");
    let d = match &t.stmts[0] {
        Statement::Delete(d) => d,
        other => panic!("expected Delete, got {other:?}"),
    };
    let eq = match d.where_clause.as_ref().expect("WHERE") {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected comparison, got {other:?}"),
    };
    assert_eq!(cast(&eq.l).offset, 20);
    assert_eq!(value(&eq.r), (&Value::Int(1), 40));
}

#[test]
fn canonical_unparse_and_roundtrip() {
    for sql in [
        "SELECT CASE WHEN a = 1 THEN 1 ELSE 2 END",
        "SELECT CASE WHEN a THEN 1 END",
        "SELECT CASE a WHEN 1 THEN 'x' WHEN 2 THEN 'y' ELSE 'z' END",
        "SELECT CASE WHEN a = 1 THEN CASE WHEN b = 2 THEN 3 END ELSE 4 END",
        "SELECT CASE WHEN CAST(a AS SIGNED) > 0 THEN 1 END",
        "SELECT CAST(a AS SIGNED)",
        "SELECT CAST(a AS UNSIGNED)",
        "SELECT CAST(a AS CHAR)",
        "SELECT CAST(a AS CHAR(10))",
        "SELECT CAST(a AS BINARY)",
        "SELECT CAST(a AS BINARY(10))",
        "SELECT CAST(a AS DECIMAL)",
        "SELECT CAST(a AS DECIMAL(10, 2))",
        "SELECT CAST(a AS DATE)",
        "SELECT CAST(a AS TIME)",
        "SELECT CAST(a AS TIME(3))",
        "SELECT CAST(a AS DATETIME)",
        "SELECT CAST(a AS DATETIME(3))",
        "SELECT CONVERT(a, SIGNED)",
        "SELECT CONVERT(a, CHAR(10))",
        "SELECT CONVERT(a, DECIMAL(10, 2))",
        "SELECT DATE '2020-01-01'",
        "SELECT TIME '10:00:00'",
        "SELECT TIMESTAMP '2020-01-01 10:00:00'",
        "SELECT CAST(a AS DECIMAL) + 1",
        "SELECT CAST(a AS DECIMAL(10, 2)) AS x",
        "SELECT -CAST(a AS SIGNED)",
        "SELECT CONVERT(a, UNSIGNED)",
        "SELECT CASE WHEN a THEN 1 ELSE NULL END",
        "SELECT CASE WHEN a THEN b END + 1",
        "SELECT CASE WHEN a = 1 THEN 1 ELSE 0 END = 1",
        "SELECT * FROM t WHERE CASE WHEN a THEN 1 ELSE 0 END",
        "SELECT a FROM t WHERE CASE WHEN a = 1 THEN 1 ELSE 0 END = 1",
        "SELECT a FROM t WHERE CAST(a AS SIGNED) > 0",
        "SELECT a FROM t WHERE d = DATE '2020-01-01'",
        "UPDATE t SET a = CASE WHEN b = 1 THEN 2 ELSE 3 END",
        "INSERT INTO t VALUES (CAST(1 AS SIGNED))",
        "DELETE FROM t WHERE CAST(a AS SIGNED) = 1",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn non_canonical_inputs_are_stable_fixed_points() {
    // 关键字大小写与空白规范化。
    assert_eq!(
        assert_reparse_stable("select case when a=1 then 1 else 2 end"),
        "SELECT CASE WHEN a = 1 THEN 1 ELSE 2 END"
    );
    assert_eq!(
        assert_reparse_stable("select convert(a,signed)"),
        "SELECT CONVERT(a, SIGNED)"
    );
    // `SIGNED INTEGER` / `UNSIGNED INT` 的 `INTEGER` 拼写不进 AST。
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS SIGNED INTEGER)"),
        "SELECT CAST(a AS SIGNED)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS UNSIGNED INT)"),
        "SELECT CAST(a AS UNSIGNED)"
    );
    // CAST 默认值补齐后，等价的显式精度规范化为更短拼写。
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS DECIMAL(10))"),
        "SELECT CAST(a AS DECIMAL)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS DECIMAL(10, 0))"),
        "SELECT CAST(a AS DECIMAL)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS TIME(0))"),
        "SELECT CAST(a AS TIME)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS DATETIME(0))"),
        "SELECT CAST(a AS DATETIME)"
    );
    // 片 37：NCHAR 与 CHAR BINARY 是 MySQL 26.10 合法目标，canonical 归一。
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS NCHAR)"),
        "SELECT CAST(a AS CHAR)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS NCHAR(10))"),
        "SELECT CAST(a AS CHAR(10))"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS CHAR BINARY)"),
        "SELECT CAST(a AS BINARY)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS CHAR(10) BINARY)"),
        "SELECT CAST(a AS BINARY(10))"
    );
    // 反引号转义的普通函数名 `date`/`time`/`timestamp` + 单字符串实参与
    // 类型化字面量同 AST，canonical 化为字面量拼写（位置随之规范化）。
    assert_eq!(
        assert_reparse_stable("SELECT `date`('2020-01-01')"),
        "SELECT DATE '2020-01-01'"
    );
    // 类型化字面量的关键字大小写规范化。
    assert_eq!(
        assert_reparse_stable("SELECT date '2020-01-01'"),
        "SELECT DATE '2020-01-01'"
    );
}

#[test]
fn keyword_like_type_names_remain_identifiers() {
    // `DATE/TIME/TIMESTAMP/SIGNED/DATETIME/TEXT` 在 TiDB 是
    // 非保留字：裸写仍是列名（关键字 token 携带 ident 原文）。
    let t = parse_ok("SELECT date, time, timestamp, signed, datetime, text FROM t");
    let s = only_select(&t);
    let names: Vec<&str> = s
        .fields
        .fields
        .iter()
        .map(|f| match f.expr.as_ref().expect("field") {
            Expr::ColumnNameExpr(c) => c.name.name.as_str(),
            other => panic!("expected column, got {other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        vec!["date", "time", "timestamp", "signed", "datetime", "text"]
    );

    // `CHAR`/`CONVERT`/`UNSIGNED` 是保留字：裸写作列名是语法错误，反引号可用。
    assert!(matches!(parse("SELECT char"), Err(ParseError::Syntax { .. })));
    assert!(matches!(parse("SELECT convert"), Err(ParseError::Syntax { .. })));
    assert!(matches!(parse("SELECT unsigned"), Err(ParseError::Syntax { .. })));
    assert!(matches!(parse("SELECT array"), Err(ParseError::Syntax { .. })));
    let t = parse_ok("SELECT `char`, `convert` FROM t");
    assert_eq!(only_select(&t).fields.fields.len(), 2);

    // 片 37：NCHAR / NATIONAL 词法化为 UnReservedKeyword token，裸写作
    // 列名仍是标识符（与 MySQL 一致）。
    let t = parse_ok("SELECT nchar, national FROM t");
    let names: Vec<&str> = only_select(&t)
        .fields
        .fields
        .iter()
        .map(|f| match f.expr.as_ref().expect("field") {
            Expr::ColumnNameExpr(c) => c.name.name.as_str(),
            other => panic!("expected column, got {other:?}"),
        })
        .collect();
    assert_eq!(names, vec!["nchar", "national"]);
}

#[test]
fn case_cast_keyword_tokens() {
    use dendro_parse::dialect::my::lexer::MyLexer;
    use dendro_parse::dialect::my::parser_gen::{
        array_, as_, builtinCast_, caseKwd_, charType_, convert_, dateType_, datetimeType_,
        elseKwd_, end_, signed_, then_, timeType_, timestampType_, unsigned_, when_,
    };

    let mut lx = MyLexer::new(
        "CASE WHEN THEN ELSE END CAST CONVERT CHAR SIGNED UNSIGNED DATE DATETIME TIME TIMESTAMP \
         ARRAY AS",
    );
    let mut toks = Vec::new();
    while let Some(t) = lx.next_token() {
        toks.push(t);
    }
    let syms: Vec<i32> = toks.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            caseKwd_, when_, then_, elseKwd_, end_, builtinCast_, convert_, charType_, signed_,
            unsigned_, dateType_, datetimeType_, timeType_, timestampType_, array_, as_,
        ]
    );
    // 关键字 token 仍携带原文（非保留字经 UnReservedKeyword 可作列名）。
    assert_eq!(toks[10].sval.as_deref(), Some("DATE"));
    assert_eq!(toks[11].sval.as_deref(), Some("DATETIME"));
    assert_eq!(toks[13].sval.as_deref(), Some("TIMESTAMP"));
}

#[test]
fn negative_spans() {
    for (sql, start, end) in [
        ("SELECT CASE WHEN a = 1 THEN 1", 28, 29),
        ("SELECT CASE WHEN a = 1 THEN 1 ELSE 2", 35, 36),
        ("SELECT CASE a END", 14, 17),
        ("SELECT CASE END", 12, 15),
        ("SELECT CASE WHEN 1 THEN 2 ELSE END", 31, 34),
        ("SELECT CAST(a AS)", 16, 17),
        ("SELECT CONVERT(a)", 16, 17),
        ("SELECT CAST(1 AS SIGNED", 17, 23),
        ("SELECT char", 7, 11),
        // 片 37 MySQL 对齐：VARCHAR/TEXT/TIMESTAMP 不是 MySQL 26.10 的
        // CAST/CONVERT 目标（1064），Syntax span = 目标类型关键字。
        ("SELECT CAST(a AS VARCHAR)", 17, 24),
        ("SELECT CAST(a AS VARCHAR(5))", 17, 24),
        ("SELECT CAST(a AS TEXT)", 17, 21),
        ("SELECT CAST(a AS TEXT(10))", 17, 21),
        ("SELECT CAST(a AS TIMESTAMP)", 17, 26),
        ("SELECT CAST(a AS TIMESTAMP(6))", 17, 26),
        ("SELECT CONVERT(a, VARCHAR)", 18, 25),
        ("SELECT CONVERT(a, TEXT)", 18, 22),
        ("SELECT CONVERT(a, TIMESTAMP)", 18, 27),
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
fn explicit_unsupported_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // `JSON/DOUBLE/FLOAT/REAL/YEAR` 目标类型自算术补全片起已直译（见
        // `tests/my_arith_cast_roundtrip.rs`）；`VECTOR` 仍显式拒绝（TiDB
        // 专有 `TypeTiDBVectorFloat32` 形状不可表示）；`NCHAR` 自片 37 起
        // 直译（MySQL 接受），`VARCHAR/TEXT/TIMESTAMP` 同片收紧为 Syntax。
        ("SELECT CAST(a AS VECTOR(3))", "CAST target type (VECTOR)", 17, 23),
        (
            "SELECT CAST(a AS CHAR CHARACTER SET utf8)",
            "CAST target type CHAR with charset/BINARY",
            22,
            41,
        ),
        // `ARRAY` 后缀（TiDB 数组转换）未译——ArrayKwdOpt 显式拒绝。
        ("SELECT CAST(a AS CHAR ARRAY)", "CAST ... ARRAY", 22, 27),
        // 片 40：`CONVERT(expr USING charset)` 已由 utility 片直译（正例见
        // `tests/my_util40_roundtrip.rs`），不再列为 Unsupported。
        // 其它关键字函数仍走显式拒绝（COALESCE/LEFT/RIGHT 已由窗口/关键字
        // 函数片直译；`IF` 仍拒绝）。
        ("SELECT IF(a, 1, 2)", "function call (keyword)", 7, 18),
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
fn unparse_marks_unreachable_cast_and_case_forms() {
    let col = || {
        Expr::ColumnNameExpr(ColumnNameExpr {
            name: ColumnName { schema: String::new(), table: String::new(), name: "a".into() },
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
    let cast = |function_type, explicit_charset| {
        Expr::FuncCastExpr(FuncCastExpr {
            expr: Box::new(col()),
            tp: FieldType {
                tp: FieldTypeTp::VarString,
                flen: -1,
                decimal: -1,
                unsigned: false,
                zerofill: false,
                binary: false,
                offset: 0,
                ..Default::default()
            },
            function_type,
            explicit_charset,
            offset: 0,
        })
    };

    // `BINARY expr` 运算符形态与显式字符集不可由解析产生：显式标记，不输出
    // 语义错误的 SQL。
    assert_eq!(
        unparse(&tree(cast(CastFunctionType::CastBinaryOperator, false))),
        "SELECT /* unsupported: BINARY operator */"
    );
    assert_eq!(
        unparse(&tree(cast(CastFunctionType::CastFunction, true))),
        "SELECT /* unsupported: CAST with explicit charset */"
    );
    // 空 WHEN 列表的 CASE（解析不可产生）同样显式标记。
    assert_eq!(
        unparse(&tree(Expr::CaseExpr(CaseExpr::default()))),
        "SELECT /* unsupported: CASE without WHEN */"
    );
}
