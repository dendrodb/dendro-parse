//! PP10b 第二十二片 golden：表达式级补充（PA8 承接首片）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `primnodes.h` / `parsenodes.h` 对齐）：
//! - Bit 字面量：`BIT [VARYING][(p)]` → `TypeName{pg_catalog.bit|varbit}`；
//!   `BitWithoutLength` 的裸 `BIT` 带缺省哨兵 `typmods = [makeIntConst(1, -1)]`、
//!   `ConstBit`（typed-literal / ConstTypename 语境）清空 typmods；
//!   `BIT '…'` / `BIT VARYING '…'` / `BIT(p) '…'` 走 `ConstTypename Sconst`
//!   白名单 → `TypeCast`；
//! - `ARRAY[…]` 数组字面量：`array_expr` ×3 → `A_ArrayExpr{elements,
//!   location=@1}`；嵌套数组元素是内层 `AArrayExpr`；`c_expr: ARRAY
//!   array_expr` 把最外层 location 改指 `ARRAY` 关键字；
//! - 下标/切片：`indirection_el` → `A_Indices{is_slice, lidx, uidx}`（下标
//!   形态 lidx 恒 NULL；切片任一侧可省 = `Node::Empty`）；`columnref` 走
//!   `makeColumnRef` 镜像（出现下标时前段字段留在 ColumnRef、尾段进
//!   `A_Indirection.indirection`；`*` 不在末尾报上游同文案
//!   `improper use of "*"`）；`(expr)[…]` 与 `(SELECT …)[…]` 包装
//!   `A_Indirection`；
//! - `qual_Op`：`a OPERATOR (schema.+) b` / 前缀 `OPERATOR (schema.+) b` →
//!   `A_Expr{Op, name=[schema, +]}`（`makeA_Expr` 名列表）；单段
//!   `OPERATOR (+)` 与裸运算符同 AST（canonical 取裸形态，location 不同，
//!   不作 canonical 输入）；
//! - JSON 构造器族：`JSON_OBJECT(kv-list|EMPTY [null] [unique] [RETURNING])`
//!   → `JsonObjectConstructor`；`JSON_ARRAY(values|select|EMPTY …)` →
//!   `JsonArrayConstructor` / `JsonArrayQueryConstructor`（absent 恒 true，
//!   上游 XXX）；`JSON_OBJECTAGG`/`JSON_ARRAYAGG` → `JsonObjectAgg`/
//!   `JsonArrayAgg` + `JsonAggConstructor{output, agg_order, agg_filter,
//!   over}`；`json_value_expr` → `JsonValueExpr{raw_expr, NULL,
//!   JsonFormat}`；`FORMAT JSON [ENCODING UTF8|UTF16|UTF32]` →
//!   `JsonFormat`（缺省哨兵 location -1）；未知编码上游同文案
//!   `unrecognized JSON encoding: <name>`；
//! - `IS [NOT] JSON [VALUE|SCALAR|ARRAY|OBJECT] [WITH|WITHOUT UNIQUE [KEYS]]`
//!   → `JsonIsPredicate{expr, format(缺省哨兵), item_type, unique_keys,
//!   location=@1(主语起点)}`；`IS NOT` 形态外包 `makeNotExpr(pred, @1)`
//!   （NOT 与谓词同位置哨兵，unparse 还原中缀）。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；canonical 化输入（`OPERATOR (+)` → `+`、对象 `NULL ON NULL` 省略
//! 等会移动字节位置）单独断言 canonical 文本。

use dendro_parse::pg::ast::{
    AExprKind, AArrayExpr, AIndices, AIndirection, JsonEncoding,
    JsonFormatType, JsonIsPredicate, JsonObjectConstructor, JsonValueType, Node, ParseTree,
    SelectStmt, SubLinkType, TypeName,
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

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

fn as_array_expr(node: &Node) -> &AArrayExpr {
    let Node::AArrayExpr(a) = node else {
        panic!("expected AArrayExpr, got {node:?}");
    };
    a
}

fn as_indirection(node: &Node) -> &AIndirection {
    let Node::AIndirection(i) = node else {
        panic!("expected AIndirection, got {node:?}");
    };
    i
}

fn as_indices(node: &Node) -> &AIndices {
    let Node::AIndices(ai) = node else {
        panic!("expected AIndices, got {node:?}");
    };
    ai
}

fn as_json_object(node: &Node) -> &JsonObjectConstructor {
    let Node::JsonObjectConstructor(n) = node else {
        panic!("expected JsonObjectConstructor, got {node:?}");
    };
    n
}

fn as_json_is(node: &Node) -> &JsonIsPredicate {
    let Node::JsonIsPredicate(n) = node else {
        panic!("expected JsonIsPredicate, got {node:?}");
    };
    n
}

fn as_type_cast(node: &Node) -> &dendro_parse::pg::ast::TypeCast {
    let Node::TypeCast(t) = node else {
        panic!("expected TypeCast, got {node:?}");
    };
    t
}

fn int_const(node: &Node) -> (i64, i32) {
    let Node::AConst(c) = node else {
        panic!("expected AConst, got {node:?}");
    };
    (c.ival, c.location)
}

// ------------------------------------------------------- Bit 字面量

#[test]
fn bit_typed_literals() {
    // `BIT '…'`：ConstBit → ConstTypename → TypeCast；裸 BIT 的缺省
    // bit(1) 在 ConstBit 里被清掉（typmods 为空），与 `Bit` 语境的
    // 哨兵 typmods 不同。
    let tree = assert_canonical_roundtrip("SELECT BIT '0101'");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert!(matches!(t.arg.as_ref(), Node::AConst(_)));
    assert_eq!(t.location, 11, "TypeCast 与字符串常量共用位置");
    let ty: &TypeName = &t.type_name;
    assert_eq!(
        ty.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("bit".into())
        ]
    );
    assert!(ty.typmods.is_empty(), "ConstBit 清空缺省 typmods");

    let tree = assert_canonical_roundtrip("SELECT BIT VARYING '01'");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert_eq!(
        t.type_name.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("varbit".into())
        ]
    );
    assert!(t.type_name.typmods.is_empty());
}

#[test]
fn bit_typed_literal_with_length() {
    // `BIT(3) '…'`：ConstBit → BitWithLength，typmods = expr_list。
    let tree = assert_canonical_roundtrip("SELECT BIT(3) '010101'");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert_eq!(t.type_name.typmods.len(), 1);
    let (v, loc) = int_const(&t.type_name.typmods[0]);
    assert_eq!(v, 3);
    assert_eq!(loc, 11, "typmod 常量锚在 3");
}

#[test]
fn bit_typename_forms() {
    // TypeName 矩阵：CAST / `::` / 列定义。
    let tree = assert_canonical_roundtrip("SELECT CAST(1 AS BIT)");
    let t = as_type_cast(target_expr(select(&tree), 0));
    // 非 ConstBit 语境（Bit 臂）保留 bit(1) 缺省哨兵。
    assert_eq!(t.type_name.typmods.len(), 1);
    assert_eq!(int_const(&t.type_name.typmods[0]), (1, -1));

    let tree = assert_canonical_roundtrip("SELECT CAST(1 AS BIT(3))");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert_eq!(int_const(&t.type_name.typmods[0]).0, 3);

    let tree = assert_canonical_roundtrip("SELECT 1::BIT");
    assert!(matches!(target_expr(select(&tree), 0), Node::TypeCast(_)));

    let tree = assert_canonical_roundtrip("SELECT CAST(1 AS BIT VARYING)");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert_eq!(
        t.type_name.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("varbit".into())
        ]
    );

    let tree = assert_canonical_roundtrip("SELECT BIT VARYING(2) '01'");
    let t = as_type_cast(target_expr(select(&tree), 0));
    assert_eq!(
        t.type_name.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("varbit".into())
        ]
    );
    assert_eq!(int_const(&t.type_name.typmods[0]).0, 2);
}

#[test]
fn bit_column_definitions() {
    let tree = assert_canonical_roundtrip("CREATE TABLE bt (a BIT, b BIT VARYING(3))");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt");
    };
    let Node::CreateStmt(create) = raw.stmt.as_ref() else {
        panic!("expected CreateStmt, got {:?}", raw.stmt);
    };
    let mut cols = Vec::new();
    for el in &create.table_elts {
        let Node::ColumnDef(c) = el else {
            panic!("expected ColumnDef, got {el:?}");
        };
        cols.push((c.colname.clone(), c.type_name.clone().unwrap()));
    }
    assert_eq!(
        cols[0].1.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("bit".into())
        ]
    );
    assert_eq!(int_const(&cols[0].1.typmods[0]), (1, -1));
    assert_eq!(
        cols[1].1.names,
        vec![
            Node::String("pg_catalog".into()),
            Node::String("varbit".into())
        ]
    );
    assert_eq!(int_const(&cols[1].1.typmods[0]).0, 3, "显式长度保留 typmods");
}

// ------------------------------------------------------- ARRAY[...]

#[test]
fn array_literal_shapes() {
    let tree = assert_canonical_roundtrip("SELECT ARRAY[1, 2, 3]");
    let a = as_array_expr(target_expr(select(&tree), 0));
    assert_eq!(a.elements.len(), 3);
    assert_eq!(a.location, 7, "ARRAY 词起点");

    let tree = assert_canonical_roundtrip("SELECT ARRAY[]");
    let a = as_array_expr(target_expr(select(&tree), 0));
    assert!(a.elements.is_empty(), "空数组 elements = NIL");

    let tree = assert_canonical_roundtrip("SELECT ARRAY[ARRAY[1, 2], ARRAY[3]]");
    let a = as_array_expr(target_expr(select(&tree), 0));
    assert_eq!(a.elements.len(), 2);
    for el in &a.elements {
        as_array_expr(el);
    }
    assert_eq!(a.location, 7);
    // 内层数组的 location 各自锚在内层 `[`。
    let inner = as_array_expr(&a.elements[0]);
    assert_eq!(inner.location, 13);
}

#[test]
fn array_expr_outer_location_is_array_keyword() {
    // `c_expr: ARRAY array_expr`：最外层 A_ArrayExpr 的 location 改指
    // ARRAY 关键字（上游 castNode + n->location = @1）。
    // 语法面：单独的 `ARRAY[...]` 与裸 `[...]` 同形——该臂在
    // `= ANY (ARRAY[...])` 等上下文生效；这里通过 ANY 数组形态断言
    // 整条链路。
    let tree = assert_canonical_roundtrip("SELECT a = ANY (ARRAY[1, 2])");
    let Node::AExpr(e) = target_expr(select(&tree), 0) else {
        panic!("expected AExpr");
    };
    assert_eq!(e.kind, AExprKind::OpAny);
    assert_eq!(e.name, vec![Node::String("=".into())]);
    let a = as_array_expr(&e.rexpr);
    assert_eq!(a.elements.len(), 2);
    assert_eq!(a.location, 16, "ARRAY 关键字（= ANY ( 之后）");

    let tree = assert_canonical_roundtrip("SELECT a = ALL (ARRAY[1, 2])");
    let Node::AExpr(e) = target_expr(select(&tree), 0) else {
        panic!("expected AExpr");
    };
    assert_eq!(e.kind, AExprKind::OpAll);
}

// ------------------------------------------------------- 下标 / 切片

#[test]
fn subscript_and_multilevel() {
    let tree = assert_canonical_roundtrip("SELECT a[1]");
    let i = as_indirection(target_expr(select(&tree), 0));
    assert!(matches!(i.arg.as_ref(), Node::ColumnRef(_)));
    assert_eq!(i.indirection.len(), 1);
    let ai = as_indices(&i.indirection[0]);
    assert!(!ai.is_slice);
    assert!(ai.lidx.is_empty(), "下标形态 lidx 恒 NULL");
    assert_eq!(int_const(&ai.uidx), (1, 9));

    let tree = assert_canonical_roundtrip("SELECT a[1][2]");
    let i = as_indirection(target_expr(select(&tree), 0));
    assert_eq!(i.indirection.len(), 2, "多级下标在同一 A_Indirection 链");
    assert_eq!(int_const(&as_indices(&i.indirection[1]).uidx), (2, 12));

    let tree = assert_canonical_roundtrip("SELECT a.b[1]");
    let i = as_indirection(target_expr(select(&tree), 0));
    let Node::ColumnRef(c) = i.arg.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.fields, vec![Node::String("a".into()), Node::String("b".into())]);
    assert_eq!(i.indirection.len(), 1);
}

#[test]
fn slice_forms() {
    let tree = assert_canonical_roundtrip("SELECT a[1:2]");
    let ai = as_indices(&as_indirection(target_expr(select(&tree), 0)).indirection[0]);
    assert!(ai.is_slice);
    assert_eq!(int_const(&ai.lidx), (1, 9));
    assert_eq!(int_const(&ai.uidx), (2, 11));

    let tree = assert_canonical_roundtrip("SELECT a[:2]");
    let ai = as_indices(&as_indirection(target_expr(select(&tree), 0)).indirection[0]);
    assert!(ai.is_slice);
    assert!(ai.lidx.is_empty());
    assert_eq!(int_const(&ai.uidx), (2, 10));

    let tree = assert_canonical_roundtrip("SELECT a[1:]");
    let ai = as_indices(&as_indirection(target_expr(select(&tree), 0)).indirection[0]);
    assert!(ai.is_slice);
    assert_eq!(int_const(&ai.lidx), (1, 9));
    assert!(ai.uidx.is_empty());

    let tree = assert_canonical_roundtrip("SELECT a[:]");
    let ai = as_indices(&as_indirection(target_expr(select(&tree), 0)).indirection[0]);
    assert!(ai.is_slice);
    assert!(ai.lidx.is_empty());
    assert!(ai.uidx.is_empty(), "双侧省略的切片");
}

#[test]
fn mixed_field_subscript_chain_and_star() {
    // makeColumnRef 的切分：前段字段留在 ColumnRef.fields，
    // 尾段（含下标）进 A_Indirection.indirection。
    let tree = assert_canonical_roundtrip("SELECT t.a[1].b");
    let i = as_indirection(target_expr(select(&tree), 0));
    let Node::ColumnRef(c) = i.arg.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.fields, vec![Node::String("t".into()), Node::String("a".into())]);
    assert!(as_indices(&i.indirection[0]).uidx.is_empty() == false);
    assert_eq!(i.indirection[1], Node::String("b".into()));

    let tree = assert_canonical_roundtrip("SELECT m[1].*");
    let i = as_indirection(target_expr(select(&tree), 0));
    assert_eq!(i.indirection[1], Node::AStar, "`*` 只出现在链尾");
}

#[test]
fn indirection_on_paren_expr_and_subquery() {
    // `(a + b)[1]`：括号表达式带下标（arg 是任意 a_expr，括号由
    // unparse 按 arg 形态补回）。
    let tree = assert_canonical_roundtrip("SELECT (a + b)[1]");
    let i = as_indirection(target_expr(select(&tree), 0));
    assert!(matches!(i.arg.as_ref(), Node::AExpr(_)));

    // `(SELECT 1)[1]`：专用产生式——arg 是 EXPR_SUBLINK。
    let tree = assert_canonical_roundtrip("SELECT (SELECT 1)[1]");
    let i = as_indirection(target_expr(select(&tree), 0));
    let Node::SubLink(s) = i.arg.as_ref() else {
        panic!("expected SubLink, got {:?}", i.arg);
    };
    assert_eq!(s.sub_link_type, SubLinkType::Expr);
    assert_eq!(s.location, 7, "SubLink 锚在 (");
    assert_eq!(i.indirection.len(), 1);
}

// ------------------------------------------------------- qual_Op

#[test]
fn qualified_operator_infix_and_prefix() {
    let tree = assert_canonical_roundtrip("SELECT a OPERATOR (myschema.+) b");
    let Node::AExpr(e) = target_expr(select(&tree), 0) else {
        panic!("expected AExpr");
    };
    assert_eq!(e.kind, AExprKind::Op);
    assert_eq!(
        e.name,
        vec![Node::String("myschema".into()), Node::String("+".into())]
    );
    assert_eq!(e.location, 9, "锚在 OPERATOR");

    let tree = assert_canonical_roundtrip("SELECT OPERATOR (myschema.+) b");
    let Node::AExpr(e) = target_expr(select(&tree), 0) else {
        panic!("expected AExpr");
    };
    assert!(e.lexpr.is_empty(), "前缀形态 lexpr = NULL");
    assert_eq!(e.location, 7);
    assert_eq!(
        e.name,
        vec![Node::String("myschema".into()), Node::String("+".into())]
    );
}

#[test]
fn qualified_operator_chain() {
    assert_canonical_roundtrip(
        "SELECT a OPERATOR (myschema.+) b OPERATOR (otherschema.*) c",
    );
    assert_canonical_roundtrip("SELECT 2 OPERATOR (pg_catalog.+) 3");
}

#[test]
fn single_part_operator_form_canonicalizes_to_bare() {
    // `OPERATOR (+)` 单段形态与裸运算符同 AST（仅 location 不同），
    // canonical 取裸形态——写法不同 AST 同形的输入单独断言 canonical 文本。
    let tree = reparse_ok("SELECT a OPERATOR (+) b");
    assert_eq!(unparse(&tree), "SELECT a + b");
}

// ------------------------------------------------------- JSON_OBJECT

#[test]
fn json_object_key_value_pairs() {
    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECT('k' : 1)");
    let n = as_json_object(target_expr(select(&tree), 0));
    assert_eq!(n.exprs.len(), 1);
    assert!(!n.absent_on_null);
    assert!(!n.unique);
    assert!(n.output.is_none());
    assert_eq!(n.location, 7);
    let Node::JsonKeyValue(kv) = &n.exprs[0] else {
        panic!("expected JsonKeyValue");
    };
    assert!(matches!(kv.key.as_ref(), Node::AConst(_)));
    let Node::JsonValueExpr(v) = kv.value.as_ref() else {
        panic!("expected JsonValueExpr");
    };
    let Node::JsonFormat(f) = v.format.as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Default);
    assert_eq!(f.location, -1, "缺省 FORMAT 哨兵位置");
    assert!(v.formatted_expr.is_empty());

    // 多对键值（`k : v` 形态 canonical；`k VALUE v` 同 AST 判别、
    // 仅字节位置不同 → canonical 还原为 ` : ` 书写）。
    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECT(a : b, c : d)");
    let n = as_json_object(target_expr(select(&tree), 0));
    assert_eq!(n.exprs.len(), 2);
    let tree2 = reparse_ok("SELECT JSON_OBJECT(a VALUE b)");
    assert_eq!(unparse(&tree2), "SELECT JSON_OBJECT(a : b)", "`k VALUE v` canonical 化为 ` : `");
}

#[test]
fn json_object_subclauses() {
    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECT('a' : 1 ABSENT ON NULL)");
    let n = as_json_object(target_expr(select(&tree), 0));
    assert!(n.absent_on_null);

    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECT('a' : 1 WITH UNIQUE)");
    let n = as_json_object(target_expr(select(&tree), 0));
    assert!(n.unique);

    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECT(RETURNING TEXT)");
    let n = as_json_object(target_expr(select(&tree), 0));
    assert!(n.exprs.is_empty(), "空对形态 exprs = NULL");
    let out = n.output.as_ref().expect("RETURNING 落位");
    let Node::JsonOutput(o) = out.as_ref() else {
        panic!("expected JsonOutput");
    };
    assert_eq!(o.type_name.names, vec![Node::String("text".into())]);

    let tree =
        assert_canonical_roundtrip("SELECT JSON_OBJECT(RETURNING TEXT FORMAT JSON ENCODING UTF8)");
    let n = as_json_object(target_expr(select(&tree), 0));
    let Node::JsonOutput(o) = n.output.as_ref().unwrap().as_ref() else {
        panic!("expected JsonOutput");
    };
    let Node::JsonReturning(ret) = o.returning.as_ref() else {
        panic!("expected JsonReturning");
    };
    let Node::JsonFormat(f) = ret.format.as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Json);
    assert_eq!(f.encoding, JsonEncoding::Utf8);
}

#[test]
fn json_array_forms() {
    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAY(1)");
    let Node::JsonArrayConstructor(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayConstructor");
    };
    assert_eq!(n.exprs.len(), 1);
    assert!(n.absent_on_null, "缺省 ABSENT（数组）");
    assert_eq!(n.location, 7);

    // `NULL ON NULL`（显式非缺省形态，canonical 保留）。
    assert_canonical_roundtrip("SELECT JSON_ARRAY(1 NULL ON NULL)");

    // 值级 FORMAT JSON。
    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAY(1, 'x' FORMAT JSON)");
    let Node::JsonArrayConstructor(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayConstructor");
    };
    let Node::JsonValueExpr(v) = &n.exprs[1] else {
        panic!("expected JsonValueExpr");
    };
    let Node::JsonFormat(f) = v.format.as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Json);
    assert!(f.location > 0, "FORMAT 关键字位置");

    assert_canonical_roundtrip("SELECT JSON_ARRAY()");

    // 子查询形态（absent_on_null 恒 true，上游 XXX 注记）。
    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAY(SELECT a FROM t)");
    let Node::JsonArrayQueryConstructor(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayQueryConstructor");
    };
    assert!(matches!(n.query.as_ref(), Node::SelectStmt(_)));
    assert!(n.absent_on_null);
    // json_format_clause_opt 空形态是 makeJsonFormat(DEFAULT, DEFAULT, -1)
    // 哨兵节点（非 NULL）。
    let Node::JsonFormat(f) = n.format.as_ref().unwrap().as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Default);
    assert_eq!(f.location, -1);

    let tree =
        assert_canonical_roundtrip("SELECT JSON_ARRAY(SELECT a FROM t FORMAT JSON RETURNING TEXT)");
    let Node::JsonArrayQueryConstructor(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayQueryConstructor");
    };
    let Node::JsonFormat(f) = n.format.as_ref().unwrap().as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Json);
    assert!(f.location > 0, "FORMAT 关键字位置");
    assert!(n.output.is_some());
}

// ------------------------------------------------------- JSON_OBJECTAGG / JSON_ARRAYAGG

#[test]
fn json_aggregate_forms() {
    let tree = assert_canonical_roundtrip("SELECT JSON_OBJECTAGG(k : v)");
    let Node::JsonObjectAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonObjectAgg");
    };
    assert!(!n.absent_on_null);
    assert!(!n.unique);
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        panic!("expected JsonAggConstructor");
    };
    assert_eq!(c.location, 7);
    assert!(c.agg_order.is_empty());
    assert!(c.agg_filter.is_empty());
    assert!(c.over.is_none());

    assert_canonical_roundtrip("SELECT JSON_OBJECTAGG(k : v WITH UNIQUE)");
    assert_canonical_roundtrip("SELECT JSON_OBJECTAGG(k : v ABSENT ON NULL)");
    assert_canonical_roundtrip("SELECT JSON_OBJECTAGG(k : v RETURNING TEXT)");

    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAYAGG(a)");
    let Node::JsonArrayAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayAgg");
    };
    assert!(n.absent_on_null);

    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAYAGG(v ORDER BY w)");
    let Node::JsonArrayAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayAgg");
    };
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        panic!("expected JsonAggConstructor");
    };
    assert_eq!(c.agg_order.len(), 1);

    let tree = assert_canonical_roundtrip(
        "SELECT JSON_ARRAYAGG(v ORDER BY w ASC, x DESC NULLS LAST RETURNING JSONB)",
    );
    let Node::JsonArrayAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayAgg");
    };
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        panic!("expected JsonAggConstructor");
    };
    assert_eq!(c.agg_order.len(), 2);
    assert!(c.output.is_some());

    // FILTER / OVER 装饰进 JsonAggConstructor。
    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAYAGG(a) FILTER (WHERE x > 0)");
    let Node::JsonArrayAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayAgg");
    };
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        panic!("expected JsonAggConstructor");
    };
    assert!(matches!(c.agg_filter.as_ref(), Node::AExpr(_)));

    let tree = assert_canonical_roundtrip("SELECT JSON_ARRAYAGG(a) OVER ()");
    let Node::JsonArrayAgg(n) = target_expr(select(&tree), 0) else {
        panic!("expected JsonArrayAgg");
    };
    let Node::JsonAggConstructor(c) = n.constructor.as_ref() else {
        panic!("expected JsonAggConstructor");
    };
    assert!(c.over.is_some(), "OVER 落位 JsonAggConstructor.over");

    // 无装饰形态也走 func_expr_windowless（CREATE INDEX 等语境不可用，
    // 但 part_elem 语境可达）。
    parse("CREATE TABLE pt (a INTEGER) PARTITION BY LIST ((JSON_ARRAYAGG(a)))")
        .expect("JSON aggregate in partition key expression should parse");
}

// ------------------------------------------------------- IS [NOT] JSON

#[test]
fn is_json_predicate_forms() {
    let tree = assert_canonical_roundtrip("SELECT a IS JSON");
    let n = as_json_is(target_expr(select(&tree), 0));
    assert_eq!(n.item_type, JsonValueType::Any);
    assert!(!n.unique_keys);
    assert_eq!(n.location, 7, "主语起点（上游 @1）");
    let Node::JsonFormat(f) = n.format.as_ref() else {
        panic!("expected JsonFormat");
    };
    assert_eq!(f.format_type, JsonFormatType::Default);
    assert_eq!(f.location, -1);

    assert_canonical_roundtrip("SELECT a IS NOT JSON");

    let tree = assert_canonical_roundtrip("SELECT a IS JSON SCALAR");
    assert_eq!(as_json_is(target_expr(select(&tree), 0)).item_type, JsonValueType::Scalar);

    let tree = assert_canonical_roundtrip("SELECT a IS JSON ARRAY");
    assert_eq!(as_json_is(target_expr(select(&tree), 0)).item_type, JsonValueType::Array);

    let tree = assert_canonical_roundtrip("SELECT a IS JSON OBJECT");
    assert_eq!(as_json_is(target_expr(select(&tree), 0)).item_type, JsonValueType::Object);

    assert_canonical_roundtrip("SELECT a IS JSON WITH UNIQUE");
    assert_canonical_roundtrip("SELECT x IS NOT JSON ARRAY WITH UNIQUE");

    // `IS JSON VALUE` 与 `IS JSON` 同判别值（JS_TYPE_ANY）。
    let tree = reparse_ok("SELECT a IS JSON VALUE");
    let n = as_json_is(target_expr(select(&tree), 0));
    assert_eq!(n.item_type, JsonValueType::Any);
    assert_eq!(unparse(&tree), "SELECT a IS JSON", "canonical 省略 VALUE");

    // WITHOUT UNIQUE 与缺省同判别值（unique_keys = false）。
    let tree = reparse_ok("SELECT a IS JSON WITHOUT UNIQUE KEYS");
    assert!(!as_json_is(target_expr(select(&tree), 0)).unique_keys);
    assert_eq!(unparse(&tree), "SELECT a IS JSON");
}

#[test]
fn is_json_in_where_context() {
    assert_canonical_roundtrip("SELECT * FROM t WHERE c IS NOT JSON ARRAY");
    assert_canonical_roundtrip("SELECT * FROM t WHERE a IS JSON AND b IS NOT JSON");
}

// ------------------------------------------------------- 语汇/负例 span

#[test]
fn malformed_spans() {
    // 未闭合数组字面量。
    let (msg, start, end) = syntax_error("SELECT ARRAY[1, 2");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 17));

    // 未闭合下标。
    let (msg, start, end) = syntax_error("SELECT a[1");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 10));

    // 数组字面量不能直接再带下标（上游同，需先加括号）。
    let (msg, _, _) = syntax_error("SELECT ARRAY[1][1]");
    assert_eq!(msg, "syntax error");

    // JSON_OBJECT 缺值 / RETURNING 缺类型名。
    let (msg, _, _) = syntax_error("SELECT JSON_OBJECT('a' : )");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("SELECT JSON_OBJECT('a' : 1 RETURNING)");
    assert_eq!(msg, "syntax error");

    // JSON_OBJECTAGG 只接受单个键值对。
    let (msg, _, _) = syntax_error("SELECT JSON_OBJECTAGG(a : b, c : d)");
    assert_eq!(msg, "syntax error");

    // 位串字面量词法错误（既有口径，不因 Bit 类型放行而变化）。
    let (msg, start, end) = syntax_error("SELECT B'1");
    assert_eq!(msg, "unterminated bit string literal");
    assert_eq!((start, end), (10, 10));

    // 未知 JSON 编码（上游 makeJsonEncoding 同文案）。
    let (msg, start, _) = syntax_error("SELECT JSON_OBJECT(RETURNING TEXT FORMAT JSON ENCODING UTF9)");
    assert_eq!(msg, "unrecognized JSON encoding: utf9");
    assert_eq!(start, 55, "锚在编码名");

    // 保留拒绝：INSERT/UPDATE 目标列的下标/字段装饰（check_indirection 门）。
    let (msg, start, end) = syntax_error("INSERT INTO t (a[1]) VALUES (1)");
    assert_eq!(msg, "column indirection in INSERT is not supported");
    assert_eq!((start, end), (15, 16));
    let (msg, _, _) = syntax_error("UPDATE t SET a[1] = 2");
    assert_eq!(msg, "column indirection in UPDATE SET is not supported");
}

#[test]
fn improper_star_use_matches_upstream() {
    // `*` 只能是链尾（上游 check_indirection 同文案同位置锚）。
    let (msg, start, end) = syntax_error("SELECT a.*.b");
    assert_eq!(msg, "improper use of \"*\"");
    assert_eq!((start, end), (7, 8), "锚在列引用起点");
}
