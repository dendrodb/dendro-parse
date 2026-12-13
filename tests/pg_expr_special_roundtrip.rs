//! PP10b 第十六片 golden：表达式补全（谓词族 + SQL 特殊函数）——
//! `a [NOT] SIMILAR TO [ESCAPE]`、`IS [NOT] DISTINCT FROM`（a_expr/b_expr）、
//! `AT TIME ZONE`、`func_expr_common_subexpr` 直译子集
//! （`COALESCE`/`NULLIF`/`GREATEST`/`LEAST`/`EXTRACT`/`SUBSTRING`/`TRIM`/
//! `POSITION`/`OVERLAY`）。
//!
//! 断言口径（与上游 PG 16 `gram.y` 动作逐条对齐）：
//! - `AEXPR_SIMILAR`：`name` = `"~"`/`"!~"`；pattern（带 ESCAPE 时连同
//!   escape）包在 `pg_catalog.similar_to_escape(...)`（`COERCE_EXPLICIT_CALL`），
//!   其 `location` 与 `A_Expr.location` 相同（都是 SIMILAR/NOT 的位置 `@2`）；
//! - `AEXPR_DISTINCT`/`AEXPR_NOT_DISTINCT`：`name` = `"="`，`location = @2`
//!   （IS）；`b_expr` 侧同一节点（BETWEEN 边界等上下文）；
//! - `AT TIME ZONE`：`FuncCall { funcname: [pg_catalog, timezone],
//!   args: [zone, expr], funcformat: COERCE_SQL_SYNTAX, location = @2 }`
//!   （上游 `makeFuncCall(SystemFuncName("timezone"), list_make2($5, $1), …)`，
//!   注意实参顺序是 zone 在前）；
//! - `COALESCE` → `CoalesceExpr`；`GREATEST`/`LEAST` → `MinMaxExpr`
//!   （`op` = Greatest/Least）；`NULLIF` → `A_Expr { Nullif, "=" }`，
//!   三者 `location` 都是关键字 `@1`；
//! - SQL 语法函数（EXTRACT/SUBSTRING/TRIM/POSITION/OVERLAY）→
//!   `FuncCall { funcformat: COERCE_SQL_SYNTAX }`；`SUBSTRING(x, …)` /
//!   `OVERLAY(x, …)` 通用调用形态 → 同名普通 `FuncCall`
//!   （`COERCE_EXPLICIT_CALL`，funcname 不带 pg_catalog）；
//! - `SUBSTRING(x FOR y)` 的上游哨兵：`args = [x, A_Const{ival:1,
//!   location:-1}, TypeCast{int4, location:-1}]`；
//! - `POSITION(b IN a)` 实参反转为 `position(a, b)`；
//! - `TRIM([LEADING|TRAILING] chars FROM x)` 实参排布为 `[x, chars]`。

use dendro_parse::pg::ast::{
    AConst, AExpr, AExprKind, CoercionForm, CoalesceExpr, FuncCall, MinMaxExpr, MinMaxOp, Node,
    ParseTree, ResTarget, SelectStmt,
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

fn func_call(node: &Node) -> &FuncCall {
    let Node::FuncCall(f) = node else {
        panic!("expected FuncCall, got {node:?}");
    };
    f
}

fn expect_system_call<'a>(node: &'a Node, name: &str) -> &'a FuncCall {
    let f = func_call(node);
    assert_eq!(f.funcname, vec![
        Node::String("pg_catalog".to_string()),
        Node::String(name.to_string()),
    ]);
    f
}

fn const_str(node: &Node) -> (&str, i32) {
    let Node::AConst(c) = node else {
        panic!("expected A_Const, got {node:?}");
    };
    (c.sval.as_deref().expect("string constant"), c.location)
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

fn coalesce<'a>(node: &'a Node) -> &'a CoalesceExpr {
    let Node::CoalesceExpr(c) = node else {
        panic!("expected CoalesceExpr, got {node:?}");
    };
    c
}

fn minmax<'a>(node: &'a Node) -> &'a MinMaxExpr {
    let Node::MinMaxExpr(v) = node else {
        panic!("expected MinMaxExpr, got {node:?}");
    };
    v
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected syntax error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

#[test]
fn similar_to_ast_and_locations() {
    // SIMILAR TO：pattern 包 similar_to_escape，location = @2（SIMILAR）。
    let e = target_expr("SELECT a SIMILAR TO b");
    let e = aexpr(&e, AExprKind::Similar, "~", 9);
    assert_eq!(column(&e.lexpr, "a"), 7);
    let f = expect_system_call(&e.rexpr, "similar_to_escape");
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.location, 9);
    assert_eq!(f.args.len(), 1);
    assert_eq!(column(&f.args[0], "b"), 20);

    // NOT SIMILAR TO：name = "!~"，location = @2（NOT_LA）。
    let e = target_expr("SELECT a NOT SIMILAR TO b");
    let e = aexpr(&e, AExprKind::Similar, "!~", 9);
    let f = expect_system_call(&e.rexpr, "similar_to_escape");
    assert_eq!(f.location, 9);
    assert_eq!(column(&f.args[0], "b"), 24);

    // ESCAPE 形态：similar_to_escape(pattern, escape)。
    let e = target_expr("SELECT a SIMILAR TO 'x%' ESCAPE '!'");
    let e = aexpr(&e, AExprKind::Similar, "~", 9);
    let f = expect_system_call(&e.rexpr, "similar_to_escape");
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_str(&f.args[0]), ("x%", 20));
    assert_eq!(const_str(&f.args[1]), ("!", 32));

    let e = target_expr("SELECT a NOT SIMILAR TO 'x' ESCAPE '!'");
    let e = aexpr(&e, AExprKind::Similar, "!~", 9);
    let f = expect_system_call(&e.rexpr, "similar_to_escape");
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_str(&f.args[0]), ("x", 24));
    assert_eq!(const_str(&f.args[1]), ("!", 35));
}

#[test]
fn is_distinct_from_ast_and_locations() {
    let e = target_expr("SELECT a IS DISTINCT FROM b");
    let e = aexpr(&e, AExprKind::Distinct, "=", 9);
    assert_eq!(column(&e.lexpr, "a"), 7);
    assert_eq!(column(&e.rexpr, "b"), 26);

    let e = target_expr("SELECT a IS NOT DISTINCT FROM b");
    let e = aexpr(&e, AExprKind::NotDistinct, "=", 9);
    assert_eq!(column(&e.rexpr, "b"), 30);

    // b_expr 侧（BETWEEN 边界）同一节点。
    let tree = parse("SELECT x BETWEEN y IS NOT DISTINCT FROM z AND w")
        .expect("b_expr IS NOT DISTINCT FROM should parse");
    let sel = select(&tree);
    let Node::AExpr(between) = target(sel, 0).val.as_ref() else {
        panic!("expected BETWEEN");
    };
    assert_eq!(between.kind, AExprKind::Between);
    let Node::List(bounds) = between.rexpr.as_ref() else {
        panic!("expected BETWEEN bounds list");
    };
    let e = aexpr(&bounds[0], AExprKind::NotDistinct, "=", 19);
    assert_eq!(column(&e.lexpr, "y"), 17);
    assert_eq!(column(&e.rexpr, "z"), 40);

    // 优先级：比较比 IS 紧 → (a = b) IS NOT DISTINCT FROM c。
    let e = target_expr("SELECT a = b IS NOT DISTINCT FROM c");
    let d = aexpr(&e, AExprKind::NotDistinct, "=", 13);
    aexpr(&d.lexpr, AExprKind::Op, "=", 9);
}

#[test]
fn at_time_zone_ast_and_locations() {
    // 上游：makeFuncCall(SystemFuncName("timezone"), list_make2($5, $1), …)，
    // 实参顺序 [zone, expr]，COERCE_SQL_SYNTAX，location = @2（AT）。
    let e = target_expr("SELECT a AT TIME ZONE 'UTC'");
    let f = expect_system_call(&e, "timezone");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 9);
    assert_eq!(const_str(&f.args[0]), ("UTC", 22));
    assert_eq!(column(&f.args[1], "a"), 7);

    let e = target_expr("SELECT a AT TIME ZONE tz");
    let f = expect_system_call(&e, "timezone");
    assert_eq!(column(&f.args[0], "tz"), 22);

    // 左结合：a AT TIME ZONE tz AT TIME ZONE tz2 = (a AT TIME ZONE tz) …。
    let e = target_expr("SELECT a AT TIME ZONE tz AT TIME ZONE tz2");
    let outer = expect_system_call(&e, "timezone");
    assert_eq!(outer.location, 25);
    let inner = expect_system_call(&outer.args[1], "timezone");
    assert_eq!(inner.location, 9);
    assert_eq!(column(&inner.args[0], "tz"), 22);
    assert_eq!(column(&inner.args[1], "a"), 7);
    assert_eq!(column(&outer.args[0], "tz2"), 38);

    // 右侧嵌套需要括号（canonical unparse 会还原）。
    let e = target_expr("SELECT a AT TIME ZONE (b AT TIME ZONE c)");
    let outer = expect_system_call(&e, "timezone");
    assert_eq!(column(&outer.args[1], "a"), 7);
    let inner = expect_system_call(&outer.args[0], "timezone");
    assert_eq!(inner.location, 25);
    assert_eq!(column(&inner.args[0], "c"), 38);
    assert_eq!(column(&inner.args[1], "b"), 23);
}

#[test]
fn coalesce_nullif_greatest_least_ast() {
    let e = target_expr("SELECT COALESCE(a, b, 1)");
    let c = coalesce(&e);
    assert_eq!(c.location, 7);
    assert_eq!(c.args.len(), 3);
    assert_eq!(column(&c.args[0], "a"), 16);
    assert_eq!(column(&c.args[1], "b"), 19);
    assert_eq!(const_int(&c.args[2]), (1, 22));

    // NULLIF 是 A_Expr { Nullif, "=" }，location = @1（NULLIF 关键字）。
    let e = target_expr("SELECT NULLIF(a, b)");
    let e = aexpr(&e, AExprKind::Nullif, "=", 7);
    assert_eq!(column(&e.lexpr, "a"), 14);
    assert_eq!(column(&e.rexpr, "b"), 17);

    let e = target_expr("SELECT GREATEST(1, 2)");
    let v = minmax(&e);
    assert_eq!(v.op, MinMaxOp::Greatest);
    assert_eq!(v.location, 7);
    assert_eq!(v.args.len(), 2);

    let e = target_expr("SELECT LEAST(1, 2)");
    let v = minmax(&e);
    assert_eq!(v.op, MinMaxOp::Least);
    assert_eq!(v.location, 7);

    // COALESCE 是 c_expr 原子：可以出现在比较里。
    let e = target_expr("SELECT COALESCE(a) = 1");
    let cmp = aexpr(&e, AExprKind::Op, "=", 19);
    assert!(matches!(cmp.lexpr.as_ref(), Node::CoalesceExpr(_)));
}

#[test]
fn extract_ast() {
    let e = target_expr("SELECT EXTRACT(year FROM ts)");
    let f = expect_system_call(&e, "extract");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(f.args.len(), 2);
    // 字段名是 A_Const 字符串常量（makeStringConst($1, @1)）。
    assert_eq!(const_str(&f.args[0]), ("year", 15));
    assert_eq!(column(&f.args[1], "ts"), 25);

    // IDENT / 关键字 / Sconst 三条路径产同一形态。
    for src in [
        "SELECT EXTRACT(YEAR FROM ts)",
        "SELECT EXTRACT(year FROM ts)",
        "SELECT EXTRACT('year' FROM ts)",
    ] {
        let e = target_expr(src);
        let f = expect_system_call(&e, "extract");
        assert_eq!(const_str(&f.args[0]), ("year", 15), "for {src}");
    }

    // 非关键字字段走 Sconst 原样保留。
    let e = target_expr("SELECT EXTRACT(junk FROM ts)");
    let f = expect_system_call(&e, "extract");
    assert_eq!(const_str(&f.args[0]), ("junk", 15));
    assert_eq!(column(&f.args[1], "ts"), 25);
}

#[test]
fn substring_ast() {
    // FROM FOR：args = [s, from, for]。
    let e = target_expr("SELECT SUBSTRING(x FROM 1 FOR 2)");
    let f = expect_system_call(&e, "substring");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(column(&f.args[0], "x"), 17);
    assert_eq!(const_int(&f.args[1]), (1, 24));
    assert_eq!(const_int(&f.args[2]), (2, 30));

    // FOR FROM（非 SQL 书写顺序）：仍折叠为 [s, from, for]。
    let e = target_expr("SELECT SUBSTRING(x FOR 2 FROM 6)");
    let f = expect_system_call(&e, "substring");
    assert_eq!(column(&f.args[0], "x"), 17);
    assert_eq!(const_int(&f.args[1]), (6, 30));
    assert_eq!(const_int(&f.args[2]), (2, 23));

    // FROM 只有起点。
    let e = target_expr("SELECT SUBSTRING(x FROM 1)");
    let f = expect_system_call(&e, "substring");
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_int(&f.args[1]), (1, 24));

    // FOR 形态的上游哨兵：[x, makeIntConst(1, -1), makeTypeCast(x, int4, -1)]。
    let e = target_expr("SELECT SUBSTRING(x FOR 2)");
    let f = expect_system_call(&e, "substring");
    assert_eq!(column(&f.args[0], "x"), 17);
    assert_eq!(f.args.len(), 3);
    assert_eq!(const_int(&f.args[1]), (1, -1));
    let Node::TypeCast(t) = &f.args[2] else {
        panic!("expected int4 TypeCast sentinel");
    };
    assert_eq!(t.location, -1);
    assert_eq!(t.type_name.names, vec![
        Node::String("pg_catalog".to_string()),
        Node::String("int4".to_string()),
    ]);
    assert_eq!(const_int(&t.arg), (2, 23));

    // SIMILAR ESCAPE 形态折叠为 [s, pattern, escape]。
    let e = target_expr("SELECT SUBSTRING(x SIMILAR y ESCAPE z)");
    let f = expect_system_call(&e, "substring");
    assert_eq!(column(&f.args[0], "x"), 17);
    assert_eq!(column(&f.args[1], "y"), 27);
    assert_eq!(column(&f.args[2], "z"), 36);

    // 通用调用形态是普通 FuncCall（无 pg_catalog、ExplicitCall）。
    let e = target_expr("SELECT \"substring\"(x, 1, 2)");
    let f = func_call(&e);
    assert_eq!(f.funcname, vec![Node::String("substring".to_string())]);
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
    assert_eq!(f.args.len(), 3);
}

#[test]
fn trim_ast() {
    // TRIM(x)（无 BOTH 噪音词）→ btrim([x])。
    let e = target_expr("SELECT TRIM(x)");
    let f = expect_system_call(&e, "btrim");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(f.args.len(), 1);
    assert_eq!(column(&f.args[0], "x"), 12);

    // BOTH 是噪音词：TRIM(BOTH FROM x) 与 TRIM(x) 同形（span 不同）。
    let e = target_expr("SELECT TRIM(BOTH FROM x)");
    let f = expect_system_call(&e, "btrim");
    assert_eq!(f.args.len(), 1);
    assert_eq!(column(&f.args[0], "x"), 22);

    // chars FROM 形态：args = [x, chars]。
    let e = target_expr("SELECT TRIM('xy' FROM 'xxa')");
    let f = expect_system_call(&e, "btrim");
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_str(&f.args[0]), ("xxa", 22));
    assert_eq!(const_str(&f.args[1]), ("xy", 12));
}

#[test]
fn trim_forms_ast() {
    let e = target_expr("SELECT TRIM(LEADING 'x' FROM y)");
    let f = expect_system_call(&e, "ltrim");
    assert_eq!(column(&f.args[0], "y"), 29);
    assert_eq!(const_str(&f.args[1]), ("x", 20));

    let e = target_expr("SELECT TRIM(TRAILING ' ' FROM y)");
    let f = expect_system_call(&e, "rtrim");
    assert_eq!(column(&f.args[0], "y"), 30);
    assert_eq!(const_str(&f.args[1]), (" ", 21));

    // expr_list 形态（逗号实参）直通 btrim。
    let e = target_expr("SELECT TRIM('a', 'b')");
    let f = expect_system_call(&e, "btrim");
    assert_eq!(f.args.len(), 2);
    assert_eq!(const_str(&f.args[0]), ("a", 12));
    assert_eq!(const_str(&f.args[1]), ("b", 17));
}

#[test]
fn position_and_overlay_ast() {
    // POSITION(b IN a) 反转为 position(a, b)。
    let e = target_expr("SELECT POSITION('b' IN 'abc')");
    let f = expect_system_call(&e, "position");
    assert_eq!(f.funcformat, CoercionForm::SqlSyntax);
    assert_eq!(f.location, 7);
    assert_eq!(const_str(&f.args[0]), ("abc", 23));
    assert_eq!(const_str(&f.args[1]), ("b", 16));

    // OVERLAY(a PLACING b FROM c FOR d) → [a, b, c, d]。
    let e = target_expr("SELECT OVERLAY(x PLACING 'y' FROM 2 FOR 3)");
    let f = expect_system_call(&e, "overlay");
    assert_eq!(column(&f.args[0], "x"), 15);
    assert_eq!(const_str(&f.args[1]), ("y", 25));
    assert_eq!(const_int(&f.args[2]), (2, 34));
    assert_eq!(const_int(&f.args[3]), (3, 40));

    // 无 FOR：[a, b, c]。
    let e = target_expr("SELECT OVERLAY(x PLACING 'y' FROM 2)");
    let f = expect_system_call(&e, "overlay");
    assert_eq!(f.args.len(), 3);

    // 通用调用形态是普通 overlay() 调用。
    let e = target_expr("SELECT overlay(x, 'y', 2)");
    let f = func_call(&e);
    assert_eq!(f.funcname, vec![Node::String("overlay".to_string())]);
    assert_eq!(f.funcformat, CoercionForm::ExplicitCall);
}

#[test]
fn canonical_unparse_text() {
    let cases = [
        // SIMILAR TO（上游 pattern 包 similar_to_escape，识别后还原 SQL 语法）。
        ("SELECT a SIMILAR TO b", "SELECT a SIMILAR TO b"),
        ("SELECT a NOT SIMILAR TO b", "SELECT a NOT SIMILAR TO b"),
        ("SELECT a SIMILAR TO 'x%' ESCAPE '!'", "SELECT a SIMILAR TO 'x%' ESCAPE '!'"),
        ("SELECT a NOT SIMILAR TO 'x' ESCAPE '!'", "SELECT a NOT SIMILAR TO 'x' ESCAPE '!'"),
        // IS [NOT] DISTINCT FROM。
        ("SELECT a IS DISTINCT FROM b", "SELECT a IS DISTINCT FROM b"),
        ("SELECT a IS NOT DISTINCT FROM b", "SELECT a IS NOT DISTINCT FROM b"),
        ("SELECT a = b IS DISTINCT FROM c", "SELECT a = b IS DISTINCT FROM c"),
        // AT TIME ZONE：左结合不补括号；右侧嵌套必须补。
        ("SELECT a AT TIME ZONE 'UTC'", "SELECT a AT TIME ZONE 'UTC'"),
        (
            "SELECT (a AT TIME ZONE tz) AT TIME ZONE tz2",
            "SELECT a AT TIME ZONE tz AT TIME ZONE tz2",
        ),
        (
            "SELECT a AT TIME ZONE (b AT TIME ZONE c)",
            "SELECT a AT TIME ZONE (b AT TIME ZONE c)",
        ),
        // SQL 特殊函数。
        ("SELECT COALESCE(a, b, 1)", "SELECT COALESCE(a, b, 1)"),
        ("SELECT NULLIF(a, b)", "SELECT NULLIF(a, b)"),
        ("SELECT GREATEST(1, 2)", "SELECT GREATEST(1, 2)"),
        ("SELECT LEAST(1, 2)", "SELECT LEAST(1, 2)"),
        ("SELECT EXTRACT(year FROM ts)", "SELECT EXTRACT(year FROM ts)"),
        // 非关键字字段按 Sconst 原样保留 → canonical 为裸标识符（再解析同值）。
        ("SELECT EXTRACT('junk' FROM ts)", "SELECT EXTRACT(junk FROM ts)"),
        // 引号标识符会折叠小写（既有词法偏差）→ canonical 为裸关键字拼写。
        ("SELECT EXTRACT(\"YEAR\" FROM ts)", "SELECT EXTRACT(year FROM ts)"),
        ("SELECT SUBSTRING(x FROM 1 FOR 2)", "SELECT SUBSTRING(x FROM 1 FOR 2)"),
        ("SELECT SUBSTRING(x FROM 1)", "SELECT SUBSTRING(x FROM 1)"),
        // FOR 形态按哨兵形态还原（int4 强转不出现在 SQL 里）。
        ("SELECT SUBSTRING(x FOR 2)", "SELECT SUBSTRING(x FOR 2)"),
        ("SELECT substring(a FOR b)", "SELECT SUBSTRING(a FOR b)"),
        // SIMILAR ESCAPE 形态 canonical 为 FROM … FOR …（AST 同形）。
        ("SELECT SUBSTRING(x SIMILAR y ESCAPE z)", "SELECT SUBSTRING(x FROM y FOR z)"),
        // TRIM：BOTH 噪音词去掉；chars 形态还原 `chars FROM x`。
        ("SELECT TRIM(x)", "SELECT TRIM(x)"),
        ("SELECT TRIM(BOTH FROM x)", "SELECT TRIM(x)"),
        ("SELECT TRIM(BOTH 'xy' FROM 'xxa')", "SELECT TRIM('xy' FROM 'xxa')"),
        ("SELECT TRIM(LEADING FROM x)", "SELECT TRIM(LEADING x)"),
        ("SELECT TRIM(LEADING 'x' FROM y)", "SELECT TRIM(LEADING 'x' FROM y)"),
        ("SELECT TRIM(TRAILING ' ' FROM y)", "SELECT TRIM(TRAILING ' ' FROM y)"),
        ("SELECT POSITION('b' IN 'abc')", "SELECT POSITION('b' IN 'abc')"),
        ("SELECT position('x' IN 'abc')", "SELECT POSITION('x' IN 'abc')"),
        ("SELECT OVERLAY(x PLACING 'y' FROM 2 FOR 3)", "SELECT OVERLAY(x PLACING 'y' FROM 2 FOR 3)"),
        ("SELECT OVERLAY(x PLACING 'y' FROM 2)", "SELECT OVERLAY(x PLACING 'y' FROM 2)"),
        // 通用调用形态与 SQL 语法形态的 AST 不同，不能互相 canonical 化。
        ("SELECT \"substring\"(x, 1, 2)", "SELECT \"substring\"(x, 1, 2)"),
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
        "SELECT a SIMILAR TO b",
        "SELECT a NOT SIMILAR TO b",
        "SELECT a SIMILAR TO 'x%' ESCAPE '!'",
        "SELECT a NOT SIMILAR TO 'x' ESCAPE '!'",
        "SELECT a AND b SIMILAR TO c",
        "SELECT NOT a SIMILAR TO b",
        "SELECT a IS DISTINCT FROM b",
        "SELECT a IS NOT DISTINCT FROM b",
        "SELECT a = b IS NOT DISTINCT FROM c",
        "SELECT NOT a IS DISTINCT FROM b",
        "SELECT a AT TIME ZONE 'UTC'",
        "SELECT a AT TIME ZONE tz",
        "SELECT a AT TIME ZONE tz AT TIME ZONE tz2",
        "SELECT a AT TIME ZONE (b AT TIME ZONE c)",
        "SELECT -a AT TIME ZONE utc",
        "SELECT a AND b AT TIME ZONE utc",
        "SELECT COALESCE(a, b, 1)",
        "SELECT NULLIF(a, b)",
        "SELECT GREATEST(1, 2)",
        "SELECT LEAST(1, 2)",
        "SELECT COALESCE(a) = 1 AND NULLIF(b, c) IS NULL",
        "SELECT CAST(COALESCE(a, b) AS TEXT)",
        "SELECT COALESCE((SELECT a FROM t), 0)",
        "SELECT EXTRACT(year FROM ts)",
        "SELECT EXTRACT(minute FROM ts)",
        "SELECT EXTRACT(junk FROM ts)",
        "SELECT SUBSTRING(x FROM 1 FOR 2)",
        "SELECT SUBSTRING(x FROM 1)",
        "SELECT SUBSTRING(x FOR 2)",
        "SELECT SUBSTRING(a FROM 6 FOR 2)",
        "SELECT TRIM(x)",
        "SELECT TRIM('xy' FROM 'xxa')",
        "SELECT TRIM(LEADING 'x' FROM y)",
        "SELECT TRIM(TRAILING ' ' FROM y)",
        "SELECT POSITION('b' IN 'abc')",
        "SELECT OVERLAY(x PLACING 'y' FROM 2 FOR 3)",
        "SELECT OVERLAY(x PLACING 'y' FROM 2)",
        "SELECT * FROM t WHERE a SIMILAR TO b AND c IS DISTINCT FROM d ORDER BY COALESCE(a, 0) LIMIT 1",
        "SELECT a FROM t WHERE EXTRACT(year FROM ts) > 2020",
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
fn malformed_spans() {
    // 注意 `SELECT a SIMILAR` 是合法输入（SIMILAR 可作裸列别名）。
    parse("SELECT a SIMILAR").expect("bare label SIMILAR should parse");

    let (msg, start, end) = syntax_error("SELECT a SIMILAR TO");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (17, 19));

    let (msg, start, end) = syntax_error("SELECT a IS DISTINCT");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (12, 20));

    let (msg, start, end) = syntax_error("SELECT a IS DISTINCT FROM");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (21, 25));

    let (msg, start, end) = syntax_error("SELECT a AT TIME ZONE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (17, 21));

    let (msg, start, end) = syntax_error("SELECT COALESCE(a,");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (17, 18));

    let (msg, start, end) = syntax_error("SELECT EXTRACT(year FROM)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 25));

    let (msg, start, end) = syntax_error("SELECT SUBSTRING(x FROM)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (23, 24));

    let (msg, start, end) = syntax_error("SELECT TRIM(LEADING FROM)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 25));

    let (msg, start, end) = syntax_error("SELECT POSITION(b IN)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (20, 21));

    let (msg, start, end) = syntax_error("SELECT OVERLAY(x PLACING)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 25));

    let (msg, start, end) = syntax_error("SELECT NULLIF(a");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 15));
}

#[test]
fn explicit_rejects() {
    // 第十六片直译子集全部可解析（此处只验证入口；AST 细节见上方测试）。
    for src in [
        "SELECT COALESCE(a, b)",
        "SELECT NULLIF(a, b)",
        "SELECT GREATEST(a, b)",
        "SELECT LEAST(a, b)",
        "SELECT EXTRACT(year FROM ts)",
        "SELECT SUBSTRING(x FROM 1 FOR 2)",
        "SELECT SUBSTRING(x, 1, 2)",
        "SELECT TRIM(LEADING FROM x)",
        "SELECT POSITION(b IN a)",
        "SELECT OVERLAY(x PLACING y FROM 1)",
        "SELECT overlay(x, y, 1)",
        "SELECT a SIMILAR TO b",
        "SELECT a IS NOT DISTINCT FROM b",
        "SELECT a AT TIME ZONE 'UTC'",
    ] {
        parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
    }

    // 仍拒绝的 SQL 特殊函数语法：SQL 值函数（SQLValueFunction 未建模）、
    // COLLATION FOR / NORMALIZE / TREAT / XML 族，统一由 func_expr 门
    // 显式拒绝（文案列明已放行的子集）。
    let cases = [
        "SELECT CURRENT_DATE",
        "SELECT CURRENT_TIMESTAMP",
        "SELECT LOCALTIME",
        "SELECT CURRENT_USER",
        "SELECT COLLATION FOR (a)",
        "SELECT NORMALIZE(a)",
        "SELECT NORMALIZE(a, NFC)",
        "SELECT TREAT(a AS text)",
        "SELECT XMLCONCAT(a, b)",
    ];
    for src in cases {
        let (msg, start, _) = syntax_error(src);
        assert_eq!(
            msg,
            "SQL function syntax is not supported (only generic function calls, CAST, COALESCE, NULLIF, GREATEST/LEAST, EXTRACT, SUBSTRING, TRIM, POSITION, OVERLAY)",
            "message for {src:?}"
        );
        assert_eq!(start, 7, "span for {src:?}");
    }

    // 仍未翻译的谓词族继续显式拒绝（文案不变）。
    let (msg, _, _) = syntax_error("SELECT a IS DOCUMENT");
    assert_eq!(msg, "a_expr form is not supported");
    let (msg, _, _) = syntax_error("SELECT a IS NFC NORMALIZED");
    assert_eq!(msg, "a_expr form is not supported");
}
