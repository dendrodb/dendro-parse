//! MySQL P2 首片 golden：`SELECT` 五形态 + canonical unparse 同构 + 位置 +
//! 负例 span / 显式 Unsupported。
//!
//! 入口：`dendro_parse::dialect::my::parse`（接胶层
//! `src/dialect/my/bison_glue.rs`）；AST：`src/dialect/my/ast.rs`；
//! unparse：`src/dialect/my/unparse.rs`。规则账本见
//! `docs/ACTION-TRANSLATION-MYSQL.md`。

use dendro_parse::dialect::my::ast::{
    Expr, Join, ParseTree, ResultSetNode, SelectStmt, SelectStmtKind, Statement, TableName,
    TableSource, Value,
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
    assert_eq!(tree.stmts.len(), 1, "expected exactly one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn value_expr(e: &Expr) -> (&Value, usize) {
    match e {
        Expr::ValueExpr(v) => (&v.value, v.offset),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
}

fn column_expr(e: &Expr) -> (&str, &str, &str, usize) {
    match e {
        Expr::ColumnNameExpr(c) => {
            (&c.name.schema, &c.name.table, &c.name.name, c.offset)
        }
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

/// parse -> unparse -> parse 的 AST（含 offset）同构；canonical 输入要求
/// unparse 输出与输入逐字节一致。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

#[test]
fn slice_five_required_shapes() {
    // SELECT 1
    let t = parse_ok("SELECT 1");
    let s = only_select(&t);
    assert_eq!(s.kind, SelectStmtKind::Select);
    assert!(!s.distinct);
    assert!(s.select_stmt_opts.sql_cache, "empty options set SQLCache=true");
    assert_eq!(s.fields.fields.len(), 1);
    let f = &s.fields.fields[0];
    assert_eq!(f.offset, 7);
    assert!(f.wild_card.is_none());
    assert_eq!(f.as_name, "");
    let (v, off) = value_expr(f.expr.as_ref().expect("expr"));
    assert_eq!(v, &Value::Int(1));
    assert_eq!(off, 7);
    assert!(s.from.is_none());

    // SELECT 'x'
    let t = parse_ok("SELECT 'x'");
    let s = only_select(&t);
    let f = &s.fields.fields[0];
    let (v, off) = value_expr(f.expr.as_ref().expect("expr"));
    assert_eq!(v, &Value::Str("x".to_string()));
    assert_eq!(off, 7);

    // SELECT col
    let t = parse_ok("SELECT col");
    let s = only_select(&t);
    let f = &s.fields.fields[0];
    assert_eq!(f.offset, 7);
    let (schema, table, name, off) = column_expr(f.expr.as_ref().expect("expr"));
    assert_eq!((schema, table, name, off), ("", "", "col", 7));

    // SELECT col FROM t
    let t = parse_ok("SELECT col FROM t");
    let s = only_select(&t);
    let from = s.from.as_ref().expect("FROM");
    let j: &Join = &from.table_refs;
    assert!(j.right.is_none());
    assert!(j.on.is_none());
    assert_eq!(j.tp, dendro_parse::dialect::my::ast::JoinType::CrossJoin);
    match j.left.as_deref().expect("left") {
        ResultSetNode::TableSource(TableSource { source, as_name, offset }) => {
            assert_eq!(
                source.as_ref(),
                &ResultSetNode::TableName(TableName {
                    schema: String::new(),
                    name: "t".to_string()
                })
            );
            assert_eq!(as_name, "");
            assert_eq!(*offset, 16);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }

    // SELECT * FROM t
    let t = parse_ok("SELECT * FROM t");
    let s = only_select(&t);
    let f = &s.fields.fields[0];
    assert_eq!(f.offset, 7);
    let w = f.wild_card.as_ref().expect("wildcard");
    assert_eq!((w.schema.as_str(), w.table.as_str()), ("", ""));
    assert!(f.expr.is_none());
    assert!(s.from.is_some());
}

#[test]
fn canonical_roundtrips() {
    for sql in [
        "SELECT 1",
        "SELECT 'x'",
        "SELECT col",
        "SELECT col FROM t",
        "SELECT * FROM t",
        "SELECT 1, 2, 3",
        "SELECT TRUE, FALSE, NULL",
        "SELECT 1.5, 1e3",
        "SELECT t.col FROM db.t",
        "SELECT col AS c FROM t AS x",
        "SELECT 1 AS one",
        "SELECT `select` FROM `from`",
        "SELECT `a b` FROM `t t`",
        "SELECT a, b FROM t, u",
        "SELECT 1; SELECT 2",
        "SELECT 'a\\'b'",
        "SELECT 'a\\\\b'",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn noncanonical_inputs_keep_ast() {
    // 双引号字符串（MySQL 默认 sql_mode）canonical 化为单引号；值/位置不变。
    let a = parse_ok("SELECT \"x\"");
    assert_eq!(unparse(&a), "SELECT 'x'");
    assert_eq!(a, parse_ok("SELECT 'x'"));

    // 尾分号不进入 AST；重建后无尾分号。
    let a = parse_ok("SELECT 1;");
    assert_eq!(unparse(&a), "SELECT 1");
    assert_eq!(a, parse_ok("SELECT 1"));

    // 相邻字符串字面量拼接（StringLiteral 规则），canonical 化后同值。
    let a = parse_ok("SELECT 'a' 'b'");
    assert_eq!(unparse(&a), "SELECT 'ab'");
    assert_eq!(a, parse_ok("SELECT 'ab'"));

    // 尾分号 + 多语句：EmptyStmt 被 StatementList 跳过。
    let a = parse_ok("SELECT 1; SELECT 2;");
    assert_eq!(a.stmts.len(), 2);
    assert_eq!(unparse(&a), "SELECT 1; SELECT 2");

    // 裸别名（`FieldAsName: Identifier` / `TableAsName: Identifier`）：
    // canonical 化为 AS；这里专门覆盖 `<ident>` -> `<item>` 显式搬运。
    // 注意：加入 `AS` 会移动字节位置（TableSource.offset），故裸写输入不再
    // 与 canonical AST 逐字段相同；断言语义字段 + canonical 不动点。
    let a = parse_ok("SELECT 1 one FROM t x");
    let text = unparse(&a);
    assert_eq!(text, "SELECT 1 AS one FROM t AS x");
    assert_eq!(unparse(&parse_ok(&text)), text);
    let s = only_select(&a);
    assert_eq!(s.fields.fields[0].as_name, "one");
    let from = s.from.as_ref().expect("FROM");
    match from.table_refs.left.as_deref().expect("left") {
        ResultSetNode::TableSource(TableSource { source, as_name, .. }) => {
            match source.as_ref() {
                ResultSetNode::TableName(t) => assert_eq!(t.name, "t"),
                other => panic!("expected TableName, got {other:?}"),
            }
            assert_eq!(as_name, "x");
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
}

#[test]
fn ast_locations() {
    // 字段 position = 各字段起始 token 的字节偏移。
    let t = parse_ok("SELECT a, bb, ccc FROM t");
    let s = only_select(&t);
    let offs: Vec<usize> = s.fields.fields.iter().map(|f| f.offset).collect();
    assert_eq!(offs, vec![7, 10, 14]);

    // 多语句：第二条从 ';' 之后重新计数（canonical 空白）。
    let t = parse_ok("SELECT 1; SELECT 2");
    match (&t.stmts[0], &t.stmts[1]) {
        (Statement::Select(a), Statement::Select(b)) => {
            assert_eq!(a.fields.fields[0].offset, 7);
            assert_eq!(b.fields.fields[0].offset, 17);
        }
        other => panic!("expected two selects, got {other:?}"),
    }

    // 反引号标识符：offset 指向反引号起点，名字已去引号。
    let t = parse_ok("SELECT `a b` FROM `t t`");
    let s = only_select(&t);
    let (_, _, name, off) = column_expr(s.fields.fields[0].expr.as_ref().expect("expr"));
    assert_eq!((name, off), ("a b", 7));
}

#[test]
fn negative_syntax_spans() {
    for (sql, start, end) in [
        ("SELEC 1", 0, 5),
        ("SELECT", 0, 6),
        ("SELECT FROM t", 7, 11),
        ("SELECT 1 FROM", 9, 13),
        ("SELECT 'x", 7, 9),
        ("SELECT 1 @", 9, 10),
        // 比较运算符已进入词法/语法：缺失右操作数的 LOOKAHEAD 报在 `=` 上。
        ("SELECT a =", 9, 10),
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

    // 词法错误消息保留具体原因。
    match parse("SELECT 'x") {
        Err(ParseError::Syntax { message, .. }) => {
            assert!(message.contains("unterminated string literal"), "{message}");
        }
        other => panic!("expected unterminated string, got {other:?}"),
    }
    match parse("SELECT 1 @") {
        Err(ParseError::Syntax { message, .. }) => {
            assert!(message.contains("unexpected character"), "{message}");
        }
        other => panic!("expected unexpected character, got {other:?}"),
    }
}

#[test]
fn explicit_unsupported_paths() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // WHERE 表达式片已直译比较/AND-OR-NOT/括号；窗口/关键字函数片起
        // `IS [NOT] TRUE/FALSE/UNKNOWN` 也已直译（见 my_window_roundtrip）。
        // 下列仍是显式拒绝。
        ("SELECT (1, 2)", "row constructor", 7, 8),
        ("SELECT t.* FROM t", "qualified wildcard (t.*)", 7, 8),
        ("SELECT 1 FROM DUAL", "SELECT ... FROM DUAL", 0, 13),
        ("ADMIN SHOW PLACEMENT", "TiDB-specific statement ADMIN", 0, 5),
        ("SPLIT TABLE t", "TiDB-specific statement SPLIT", 0, 5),
        ("SELECT 0x1f", "hexadecimal/bit literal", 7, 11),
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
fn tidb_keywords_only_unsupported_at_statement_start() {
    // 语句起始：TiDB 专有语句首关键字 -> 显式 Unsupported。
    assert!(matches!(
        parse("FLASHBACK TABLE t TO t2"),
        Err(ParseError::Unsupported { ref production, .. })
            if production == "TiDB-specific statement FLASHBACK"
    ));
    // 非语句起始：同名单词是普通标识符。
    let t = parse_ok("SELECT admin, split, trace FROM t");
    let s = only_select(&t);
    let names: Vec<&str> = s
        .fields
        .fields
        .iter()
        .map(|f| column_expr(f.expr.as_ref().expect("expr")).2)
        .collect();
    assert_eq!(names, vec!["admin", "split", "trace"]);
    // 反引号形式在语句起始也是普通标识符（不是 TiDB 语句）。
    let t = parse_ok("SELECT 1 AS `admin`");
    let s = only_select(&t);
    assert_eq!(s.fields.fields[0].as_name, "admin");
}

#[test]
fn empty_and_semicolon_only_input_is_empty_tree() {
    // EmptyStmt（`/* EMPTY */`）被 StatementList 跳过：空输入 / 仅分号 /
    // 仅注释都得到 0 条语句的 ParseTree（上层可据此报 “Query was empty”）。
    for sql in ["", " ", ";", ";;", "-- x\n", "/* x */"] {
        let t = parse_ok(sql);
        assert!(t.stmts.is_empty(), "{sql:?} => {t:?}");
        assert_eq!(unparse(&t), "");
    }
}
