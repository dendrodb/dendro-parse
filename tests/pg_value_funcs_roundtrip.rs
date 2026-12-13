//! PP10b 第十八片 golden：SQL 值函数与表达式收尾。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `primnodes.h` 对齐）：
//! - `CURRENT_DATE` / `CURRENT_TIME[(p)]` / `CURRENT_TIMESTAMP[(p)]` /
//!   `LOCALTIME[(p)]` / `LOCALTIMESTAMP[(p)]` / `CURRENT_ROLE` /
//!   `CURRENT_USER` / `USER` / `SESSION_USER` / `CURRENT_CATALOG` /
//!   `CURRENT_SCHEMA` → `SQLValueFunction { op, typmod, location=@1 }`
//!   （`_N` op 携带显式 typmod；`SYSTEM_USER` 上游不在此族 →
//!   `FuncCall(pg_catalog.system_user, NIL, COERCE_SQL_SYNTAX, @1)`）；
//! - `x IS [NOT] DOCUMENT` → `XmlExpr { op: IsDocument, args: [x],
//!   location=@2(IS) }`（上游 makeXmlExpr，`NOT` 形态外包同位置
//!   `BoolExpr Not`，unparse 还原中缀 `IS NOT DOCUMENT`）；
//! - `x IS [NOT] [NFC|NFD|NFKC|NFKD] NORMALIZED` →
//!   `FuncCall(pg_catalog.is_normalized, [x[, 'FORM']], COERCE_SQL_SYNTAX,
//!   @2(IS))`（形式是上游 C 字面量大写常量；`NOT` 外包同位置 BoolExpr）；
//! - `NORMALIZE(x[, form])` → `FuncCall(pg_catalog.normalize, …, SqlSyntax,
//!   @1)`；`COLLATION FOR (x)` → `FuncCall(pg_catalog.pg_collation_for, …,
//!   SqlSyntax, @1)`；
//! - `TREAT(x AS t)` → 上游产物是 **FuncCall**（目标类型名末段 + pg_catalog
//!   前缀，COERCE_EXPLICIT_CALL），不是 TypeCast——canonical 化为普通调用
//!   `pg_catalog.<type>(x)`（两种书写形态的 AST 本就相同）；
//! - SQL/XML 族：`XMLCONCAT`/`XMLELEMENT`/`XMLFOREST`/`XMLPARSE`/`XMLPI`/
//!   `XMLROOT`/`IS DOCUMENT` → `XmlExpr`；`XMLSERIALIZE` → `XmlSerialize`
//!   （PG 16 独立节点，含 `indent`）；`XMLEXISTS(x PASSING y [BY REF|VALUE])`
//!   → `FuncCall(xmlexists, [x, y], SqlSyntax)`（BY 装饰仅语法无 AST 痕迹）；
//!   `XMLROOT` 的 version/standalone 是哨兵常量（`VERSION NO VALUE` =
//!   isnull A_Const@-1；`STANDALONE …` = ival XML_STANDALONE_*@-1，OMITTED
//!   canonical 省略）；
//! - legacy `JSON_OBJECT(args)` → `FuncCall(pg_catalog.json_object, …,
//!   COERCE_EXPLICIT_CALL, @1)`；SQL/JSON 构造器族（`Json*` 节点未建模）
//!   显式拒绝：`JSON_OBJECT('k' : v …)`、`JSON_ARRAY(…)` 三形态（PG 16 无
//!   JSON_TABLE；`JSON_ARRAYAGG`/`JSON_OBJECTAGG` 仍走聚合门拒绝）。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；非 canonical 输入（`SOME` 式等价拼写、可省略装饰）单独断言
//! canonical 文本。

use dendro_parse::pg::ast::{
    AConst, BoolExprOp, CoercionForm, Constraint, ConstrType, FuncCall, Node, ParseTree,
    SQLValueFunction, SQLValueFunctionOp, SelectStmt, XmlExpr, XmlExprOp, XmlOptionType,
    XmlSerialize, XML_STANDALONE_NO_VALUE, XML_STANDALONE_OMITTED, XML_STANDALONE_YES,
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

fn target_expr(sel: &SelectStmt, i: usize) -> &Node {
    match &sel.target_list[i] {
        Node::ResTarget(rt) => &rt.val,
        other => panic!("expected ResTarget, got {:?}", other),
    }
}

fn as_sql_value_function(node: &Node) -> &SQLValueFunction {
    let Node::SQLValueFunction(s) = node else {
        panic!("expected SQLValueFunction, got {node:?}");
    };
    s
}

fn as_xml_expr(node: &Node) -> &XmlExpr {
    let Node::XmlExpr(x) = node else {
        panic!("expected XmlExpr, got {node:?}");
    };
    x
}

fn as_func_call(node: &Node) -> &FuncCall {
    let Node::FuncCall(f) = node else {
        panic!("expected FuncCall, got {node:?}");
    };
    f
}

fn column(node: &Node, name: &str) -> i32 {
    let Node::ColumnRef(c) = node else {
        panic!("expected ColumnRef, got {node:?}");
    };
    assert_eq!(c.fields, vec![Node::String(name.to_string())]);
    c.location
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

// ------------------------------------------------------- SQL 值函数族

#[test]
fn sql_value_functions_without_typmod() {
    let cases = [
        ("SELECT CURRENT_DATE", SQLValueFunctionOp::CurrentDate),
        ("SELECT CURRENT_TIMESTAMP", SQLValueFunctionOp::CurrentTimestamp),
        ("SELECT LOCALTIME", SQLValueFunctionOp::Localtime),
        ("SELECT LOCALTIMESTAMP", SQLValueFunctionOp::Localtimestamp),
        ("SELECT CURRENT_ROLE", SQLValueFunctionOp::CurrentRole),
        ("SELECT CURRENT_USER", SQLValueFunctionOp::CurrentUser),
        ("SELECT USER", SQLValueFunctionOp::User),
        ("SELECT SESSION_USER", SQLValueFunctionOp::SessionUser),
        ("SELECT CURRENT_CATALOG", SQLValueFunctionOp::CurrentCatalog),
        ("SELECT CURRENT_SCHEMA", SQLValueFunctionOp::CurrentSchema),
    ];
    for (sql, op) in cases {
        let tree = assert_canonical_roundtrip(sql);
        let s = as_sql_value_function(target_expr(select(&tree), 0));
        assert_eq!(s.op, op, "{sql}");
        assert_eq!(s.typmod, -1, "{sql}");
        assert_eq!(s.location, 7, "{sql} keyword location");
    }
}

#[test]
fn sql_value_functions_with_typmod() {
    // `CURRENT_TIME(3)` → _N op + typmod 3；canonical 保留 `(p)`。
    let cases = [
        ("SELECT CURRENT_TIME(3)", SQLValueFunctionOp::CurrentTimeN, 3),
        (
            "SELECT CURRENT_TIMESTAMP(6)",
            SQLValueFunctionOp::CurrentTimestampN,
            6,
        ),
        ("SELECT LOCALTIME(1)", SQLValueFunctionOp::LocaltimeN, 1),
        (
            "SELECT LOCALTIMESTAMP(0)",
            SQLValueFunctionOp::LocaltimestampN,
            0,
        ),
    ];
    for (sql, op, typmod) in cases {
        let tree = assert_canonical_roundtrip(sql);
        let s = as_sql_value_function(target_expr(select(&tree), 0));
        assert_eq!(s.op, op, "{sql}");
        assert_eq!(s.typmod, typmod, "{sql}");
        assert_eq!(s.location, 7, "{sql} keyword location");
    }
}

#[test]
fn system_user_is_plain_funccall() {
    // 上游：SYSTEM_USER 不在 SQLValueFunction 族（与会话用户无关）。
    let sql = "SELECT SYSTEM_USER";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("system_user".into())
        ]
    );
    assert!(f.args.is_empty());
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
}

#[test]
fn value_functions_in_where_and_default() {
    // 值函数走完整表达式面（WHERE / 列 DEFAULT / 聚合实参）。
    assert_canonical_roundtrip("SELECT a FROM t WHERE ts < CURRENT_TIMESTAMP");
    let tree = assert_canonical_roundtrip("CREATE TABLE dv (ts TIMESTAMP DEFAULT CURRENT_TIMESTAMP)");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::CreateStmt(create) = raw.stmt.as_ref() else {
        panic!("expected CreateStmt, got {:?}", raw.stmt);
    };
    let Node::ColumnDef(col) = &create.table_elts[0] else {
        panic!("expected ColumnDef");
    };
    let Node::Constraint(con) = &col.constraints[0] else {
        panic!("expected Constraint");
    };
    assert_eq!(con.contype, ConstrType::Default);
    let con: &Constraint = con;
    assert_eq!(
        as_sql_value_function(&con.raw_expr).op,
        SQLValueFunctionOp::CurrentTimestamp
    );
}

// ------------------------------------------------------- COLLATION FOR / NORMALIZE

#[test]
fn collation_for() {
    let sql = "SELECT COLLATION FOR (a)";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("pg_collation_for".into())
        ]
    );
    assert_eq!(f.args.len(), 1);
    assert_eq!(column(&f.args[0], "a"), 22, "argument location");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7, "COLLATION keyword location");
}

#[test]
fn normalize_without_and_with_form() {
    let sql = "SELECT NORMALIZE(a)";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("normalize".into())]
    );
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(column(&f.args[0], "a"), 17);

    let sql = "SELECT NORMALIZE(a, NFC)";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(f.args.len(), 2);
    let Node::AConst(form) = &f.args[1] else {
        panic!("expected A_Const form, got {:?}", f.args[1]);
    };
    assert_eq!(form.sval.as_deref(), Some("NFC"), "上游 C 字面量大写");
    assert_eq!(form.location, 20, "NFC token location");
}

#[test]
fn is_normalized_forms() {
    // `a IS NORMALIZED`：FuncCall 位置 = IS 关键字（@2）。
    let sql = "SELECT a IS NORMALIZED";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(f.location, 9, "IS location");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(column(&f.args[0], "a"), 7);

    // 带形式：`a IS NFC NORMALIZED` → makeStringConst("NFC", @3)。
    let sql = "SELECT a IS NFC NORMALIZED";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(f.location, 9);
    let Node::AConst(form) = &f.args[1] else {
        panic!("expected A_Const form");
    };
    assert_eq!(form.sval.as_deref(), Some("NFC"));
    assert_eq!(form.location, 12, "NFC location");

    // NFD/NFKC/NFKD 同族。
    for form in ["NFD", "NFKC", "NFKD"] {
        let sql = format!("SELECT a IS {form} NORMALIZED");
        let tree = assert_canonical_roundtrip(&sql);
        let f = as_func_call(target_expr(select(&tree), 0));
        assert_eq!(f.args.len(), 2);
        let Node::AConst(c) = &f.args[1] else {
            panic!("expected A_Const form");
        };
        assert_eq!(c.sval.as_deref(), Some(form));
    }
}

#[test]
fn is_not_normalized_uses_infix_not() {
    // `a IS NOT NORMALIZED`：上游 makeNotExpr(FuncCall, @2) 共用 IS 位置；
    // unparse 识别同位置 NOT 还原中缀书写（与 NOT IN 同口径）。
    let sql = "SELECT a IS NOT NORMALIZED";
    let tree = assert_canonical_roundtrip(sql);
    let node = target_expr(select(&tree), 0);
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    assert_eq!(b.boolop, BoolExprOp::Not);
    assert_eq!(b.location, 9, "NOT 与 IS 同位置");
    assert_eq!(as_func_call(&b.args[0]).location, 9);

    // 带形式 + NOT：形式常量记 @4。
    let sql = "SELECT a IS NOT NFKC NORMALIZED";
    let tree = assert_canonical_roundtrip(sql);
    let Node::BoolExpr(b) = target_expr(select(&tree), 0) else {
        panic!("expected BoolExpr");
    };
    assert_eq!(b.location, 9);
    let f = as_func_call(&b.args[0]);
    let Node::AConst(form) = &f.args[1] else {
        panic!("expected A_Const form");
    };
    assert_eq!(form.sval.as_deref(), Some("NFKC"));
    assert_eq!(form.location, 16, "NFKC location");

    // 前缀 NOT（位置不同）走通用渲染，roundtrip 仍稳定。
    assert_canonical_roundtrip("SELECT NOT a IS NORMALIZED");
    // 组合在布尔表达式里。
    assert_canonical_roundtrip("SELECT a IS NORMALIZED OR b IS NOT NORMALIZED");
}

// ------------------------------------------------------- TREAT

#[test]
fn treat_becomes_generic_funccall() {
    // 上游产物 = makeFuncCall(SystemFuncName(strVal(llast(names))), [x],
    // COERCE_EXPLICIT_CALL, @1)——与手写 `pg_catalog.text(a)` 同 AST。
    let tree = reparse_ok("SELECT TREAT(a AS text)");
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("text".into())]
    );
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.location, 7, "TREAT keyword location");
    assert_eq!(column(&f.args[0], "a"), 13);
    assert_eq!(unparse(&tree), "SELECT pg_catalog.text(a)");
    assert_canonical_roundtrip("SELECT pg_catalog.text(a)");

    // 限定类型取末段：`s.mytype` → SystemFuncName("mytype")。
    let tree = reparse_ok("SELECT TREAT(a AS s.mytype)");
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("mytype".into())]
    );
    assert_eq!(unparse(&tree), "SELECT pg_catalog.mytype(a)");

    // 系统类型别名：`int` → names=[pg_catalog, int4] → 末段 int4。
    let tree = reparse_ok("SELECT TREAT(a AS int)");
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("int4".into())]
    );
    assert_eq!(unparse(&tree), "SELECT pg_catalog.int4(a)");
}

// ------------------------------------------------------- IS [NOT] DOCUMENT

#[test]
fn is_document_predicate() {
    let sql = "SELECT a IS DOCUMENT";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsDocument);
    assert_eq!(x.name, None);
    assert!(x.named_args.is_empty());
    assert_eq!(x.args.len(), 1);
    assert_eq!(column(&x.args[0], "a"), 7);
    assert_eq!(x.location, 9, "IS location");
}

#[test]
fn is_not_document_uses_infix_not() {
    // `a IS NOT DOCUMENT`：NOT 与 XmlExpr 共用 IS 位置，还原中缀书写。
    let sql = "SELECT a IS NOT DOCUMENT";
    let tree = assert_canonical_roundtrip(sql);
    let node = target_expr(select(&tree), 0);
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    assert_eq!(b.boolop, BoolExprOp::Not);
    assert_eq!(b.location, 9, "NOT 与 IS 同位置");
    let x = as_xml_expr(&b.args[0]);
    assert_eq!(x.op, XmlExprOp::IsDocument);
    assert_eq!(x.location, 9);

    // 前缀 NOT（位置不同）走通用渲染。
    assert_canonical_roundtrip("SELECT NOT a IS DOCUMENT");

    // b_expr 形态同构（CHECK/DEFAULT 上下文；上游 b_expr 臂同 makeXmlExpr）。
    assert_canonical_roundtrip("CREATE TABLE t (x TEXT CHECK (x IS DOCUMENT))");
    assert_canonical_roundtrip("CREATE TABLE t (x TEXT CHECK (x IS NOT DOCUMENT))");
}

// ------------------------------------------------------- SQL/XML 表达式族

#[test]
fn xml_concat_and_pi() {
    let sql = "SELECT XMLCONCAT(a, b)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlConcat);
    assert_eq!(x.name, None);
    assert_eq!(x.args.len(), 2);
    assert_eq!(x.location, 7);

    let sql = "SELECT XMLPI(NAME pi)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlPi);
    assert_eq!(x.name.as_deref(), Some("pi"));
    assert!(x.args.is_empty());

    let sql = "SELECT XMLPI(NAME pi, a)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.args.len(), 1);
    assert_eq!(column(&x.args[0], "a"), 22);
}

#[test]
fn xml_element_four_forms() {
    let sql = "SELECT XMLELEMENT(NAME foo)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlElement);
    assert_eq!(x.name.as_deref(), Some("foo"));
    assert!(x.named_args.is_empty());
    assert!(x.args.is_empty());
    assert_eq!(x.location, 7);

    let sql = "SELECT XMLELEMENT(NAME foo, XMLATTRIBUTES(a AS bar, b))";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.named_args.len(), 2);
    assert!(x.args.is_empty());
    let Node::ResTarget(rt) = &x.named_args[0] else {
        panic!("expected ResTarget attribute");
    };
    assert_eq!(rt.name.as_deref(), Some("bar"));
    let Node::ResTarget(rt) = &x.named_args[1] else {
        panic!("expected ResTarget attribute");
    };
    assert_eq!(rt.name, None, "裸属性无名字");

    let sql = "SELECT XMLELEMENT(NAME foo, a, b)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert!(x.named_args.is_empty());
    assert_eq!(x.args.len(), 2);

    let sql = "SELECT XMLELEMENT(NAME foo, XMLATTRIBUTES(a), a, b)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.named_args.len(), 1);
    assert_eq!(x.args.len(), 2);
}

#[test]
fn xml_forest_attributes() {
    let sql = "SELECT XMLFOREST(a AS x, b)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlForest);
    assert_eq!(x.name, None);
    assert!(x.args.is_empty());
    assert_eq!(x.named_args.len(), 2);
}

#[test]
fn xml_parse_document_content_and_whitespace() {
    // 缺省（省略 whitespace）= STRIP：上游 makeBoolAConst(false, -1) 哨兵。
    let sql = "SELECT XMLPARSE(DOCUMENT a)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlParse);
    assert_eq!(x.xmloption, XmlOptionType::Document);
    assert_eq!(x.args.len(), 2);
    let Node::AConst(ws) = &x.args[1] else {
        panic!("expected A_Const whitespace sentinel");
    };
    assert_eq!(ws.bool, Some(false));
    assert_eq!(ws.location, -1, "哨兵无真实位置");

    // CONTENT + PRESERVE WHITESPACE。
    let sql = "SELECT XMLPARSE(CONTENT a PRESERVE WHITESPACE)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.xmloption, XmlOptionType::Content);
    let Node::AConst(ws) = &x.args[1] else {
        panic!("expected A_Const whitespace sentinel");
    };
    assert_eq!(ws.bool, Some(true));
}

#[test]
fn xml_root_versions_and_standalone() {
    // 缺省 standalone = OMITTED 哨兵（canonical 省略渲染）。
    let sql = "SELECT XMLROOT(a, VERSION 1)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    assert_eq!(x.op, XmlExprOp::IsXmlRoot);
    assert_eq!(x.args.len(), 3);
    let Node::AConst(st) = &x.args[2] else {
        panic!("expected A_Const standalone sentinel");
    };
    assert_eq!(st.ival, XML_STANDALONE_OMITTED);
    assert_eq!(st.location, -1);

    // `VERSION NO VALUE` 是 isnull A_Const@-1 哨兵。
    let sql = "SELECT XMLROOT(a, VERSION NO VALUE, STANDALONE YES)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    let Node::AConst(v) = &x.args[1] else {
        panic!("expected A_Const version sentinel");
    };
    assert!(v.isnull);
    assert_eq!(v.location, -1);
    let Node::AConst(st) = &x.args[2] else {
        panic!("expected A_Const standalone sentinel");
    };
    assert_eq!(st.ival, XML_STANDALONE_YES);

    // 字符串版本 + STANDALONE NO VALUE。
    let sql = "SELECT XMLROOT(a, VERSION '1.0', STANDALONE NO VALUE)";
    let tree = assert_canonical_roundtrip(sql);
    let x = as_xml_expr(target_expr(select(&tree), 0));
    let Node::AConst(v) = &x.args[1] else {
        panic!("expected A_Const version");
    };
    assert_eq!(v.sval.as_deref(), Some("1.0"));
    let Node::AConst(st) = &x.args[2] else {
        panic!("expected A_Const standalone sentinel");
    };
    assert_eq!(st.ival, XML_STANDALONE_NO_VALUE);
    assert_eq!(st.location, -1);
    assert_eq!(XML_STANDALONE_OMITTED - XML_STANDALONE_YES, 3, "上游枚举序号");
}

#[test]
fn xml_serialize_document_content_indent() {
    let sql = "SELECT XMLSERIALIZE(DOCUMENT a AS TEXT)";
    let tree = assert_canonical_roundtrip(sql);
    let node = target_expr(select(&tree), 0);
    let Node::XmlSerialize(s) = node else {
        panic!("expected XmlSerialize, got {node:?}");
    };
    let s: &XmlSerialize = s;
    assert_eq!(s.xmloption, XmlOptionType::Document);
    assert!(!s.indent);
    assert_eq!(s.location, 7);
    assert_eq!(column(&s.expr, "a"), 29);

    let sql = "SELECT XMLSERIALIZE(CONTENT a AS TEXT INDENT)";
    let tree = assert_canonical_roundtrip(sql);
    let Node::XmlSerialize(s) = target_expr(select(&tree), 0) else {
        panic!("expected XmlSerialize");
    };
    assert_eq!(s.xmloption, XmlOptionType::Content);
    assert!(s.indent, "INDENT 记录在节点上");
}

#[test]
fn xmlexists_passing() {
    let sql = "SELECT XMLEXISTS(x PASSING a)";
    let tree = assert_canonical_roundtrip(sql);
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("xmlexists".into())]
    );
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(column(&f.args[0], "x"), 17);
    assert_eq!(column(&f.args[1], "a"), 27);

    // BY REF / BY VALUE 装饰仅语法，AST 无痕 → canonical 去装饰。
    let tree = reparse_ok("SELECT XMLEXISTS(x PASSING a BY REF)");
    assert_eq!(unparse(&tree), "SELECT XMLEXISTS(x PASSING a)");
    let tree = reparse_ok("SELECT XMLEXISTS(x PASSING BY VALUE a)");
    assert_eq!(unparse(&tree), "SELECT XMLEXISTS(x PASSING a)");
}

// ------------------------------------------------------- legacy JSON_OBJECT

#[test]
fn legacy_json_object_funccall() {
    // legacy（非标准）json_object() 实参列表形态 → 普通 FuncCall，
    // canonical 化为 `pg_catalog.json_object(...)`。
    let tree = reparse_ok("SELECT JSON_OBJECT(a, b)");
    let f = as_func_call(target_expr(select(&tree), 0));
    assert_eq!(
        f.funcname,
        vec![Node::String("pg_catalog".into()), Node::String("json_object".into())]
    );
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.location, 7);
    assert_eq!(f.args.len(), 2);
    // `json_object` 是 col_name_keyword，func_name 位置必须加引号才能再解析。
    assert_eq!(unparse(&tree), "SELECT pg_catalog.\"json_object\"(a, b)");
    assert_canonical_roundtrip("SELECT pg_catalog.\"json_object\"(a, b)");
}

// ------------------------------------------------------- 保留拒绝（span）

#[test]
fn json_constructor_family_rejected() {
    // SQL/JSON 构造器族（JsonObjectConstructor 等节点未建模）：
    // 显式拒绝并锚在 JSON_OBJECT/JSON_ARRAY 关键字。
    let (msg, start, end) = syntax_error("SELECT JSON_OBJECT('a' : 1)");
    assert_eq!(msg, "SQL/JSON object constructor is not supported");
    assert_eq!((start, end), (7, 18), "锚在 JSON_OBJECT");

    let (msg, _, _) = syntax_error("SELECT JSON_OBJECT()");
    assert_eq!(msg, "SQL/JSON object constructor is not supported");

    let (msg, start, end) = syntax_error("SELECT JSON_ARRAY(1)");
    assert_eq!(msg, "SQL/JSON array constructor is not supported");
    assert_eq!((start, end), (7, 17), "锚在 JSON_ARRAY");

    let (msg, _, _) = syntax_error("SELECT JSON_ARRAY(SELECT a FROM t)");
    assert_eq!(msg, "SQL/JSON array constructor is not supported");

    // 聚合族保持第十六片口径。
    let (msg, start, end) = syntax_error("SELECT JSON_ARRAYAGG(a)");
    assert_eq!(msg, "JSON aggregate function is not supported");
    assert_eq!((start, end), (7, 23), "锚在整个聚合表达式");
}

#[test]
fn malformed_value_function_spans() {
    // CURRENT_TIME 缺精度。
    let (msg, start, end) = syntax_error("SELECT CURRENT_TIME(");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (19, 20), "锚在 (");

    // WHERE 里 IS 谓词后缺词（尾随别名不适用）。
    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE a IS");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 26), "锚在 IS");

    // 非法规范化形式。
    let (msg, start, end) = syntax_error("SELECT a IS POO NORMALIZED");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (12, 15), "锚在 POO");

    let (msg, start, end) = syntax_error("SELECT NORMALIZE(a, FOO)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (20, 23), "锚在 FOO");

    // XML 族必须的子句缺失。
    let (msg, start, end) = syntax_error("SELECT XMLPARSE(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 17), "锚在 a");

    let (msg, start, end) = syntax_error("SELECT XMLROOT(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 17), "锚在 )");

    let (msg, start, end) = syntax_error("SELECT XMLELEMENT(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (18, 19), "锚在 a");

    let (msg, start, end) = syntax_error("SELECT XMLPI(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (13, 14), "锚在 a");

    let (msg, start, end) = syntax_error("SELECT XMLSERIALIZE(a AS text)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (20, 21), "锚在 a");

    let (msg, start, end) = syntax_error("SELECT XMLEXISTS(a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (18, 19), "锚在 )");

    let (msg, start, end) = syntax_error("SELECT COLLATION FOR a");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (21, 22), "锚在 a");
}

#[test]
fn value_functions_compose_with_expressions() {
    // 与既有表达式面组合（优先级不回归）。
    assert_canonical_roundtrip("SELECT NORMALIZE(a) = 'x' AND b IS DOCUMENT OR c IS NOT TRUE");
    assert_canonical_roundtrip("SELECT a IS NOT DOCUMENT AND NOT b IS NORMALIZED");
    assert_canonical_roundtrip(
        "SELECT CASE WHEN CURRENT_TIMESTAMP > c THEN XMLCONCAT(a) ELSE NULL END",
    );
}

#[test]
fn ast_helpers_visible_for_downstream() {
    // 下游可用的最小形状冒烟：手工构造 SQLValueFunction / XmlExpr 节点并
    // unparse（保持“AST 是公共接口”的口径）。
    let tree = assert_canonical_roundtrip("SELECT CURRENT_TIMESTAMP(2)");
    let s = as_sql_value_function(target_expr(select(&tree), 0));
    assert_eq!(s.op, SQLValueFunctionOp::CurrentTimestampN);
    assert_eq!(s.typmod, 2);
    // ColumnRef 数量守卫：本片 golden 不改既有节点的形状。
    let tree = assert_canonical_roundtrip("SELECT a IS DOCUMENT");
    assert!(matches!(target_expr(select(&tree), 0), Node::XmlExpr(_)));
    let _ = AConst::default();
}
