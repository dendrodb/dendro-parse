//! PP10b 第三十五片 golden：`$N` 参数引用（`ParamRef`）——`c_expr: PARAM
//! opt_indirection` 直译（PA8 regress 真缺口补漏）。
//!
//! 覆盖：
//! - `SELECT $1` / `SELECT $1 + 1` / `SELECT * FROM t WHERE a = $1`
//!   （a_expr 各位置的 ParamRef）；
//! - 带 indirection：`$1[1]` / `$1[1:2]` / `$1.x` / `$1.*`（`A_Indirection`
//!   包装；canonical 补括号 `($1)[1]`）；
//! - 复合语境：`COALESCE($1, false)`、EXISTS 子查询内 `$1`、PREPARE 语句
//!   （含 regress `prepare foo(bool) as … and $1` 完整形态）；
//! - 负例 span 与非法形态（`$` 无数字 → 语法错误）；
//! - PA9 帧恒定 64 KiB 栈探针（`PROBE_CASE=paramref`）。
//!
//! AST 镜像：`ParamRef{number: i32, location: @1}`（primnodes.h）；
//! canonical：`$N` 小写数字原样。

use dendro_parse::pg::ast::{Node, ParseTree};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn stmt(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    &raw.stmt
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err(&format!("expected parse error for {src:?}"));
    match err {
        ParseError::Syntax { message, span } => {
            (message, span.start.offset, span.end.offset)
        }
        other => panic!("expected Syntax for {src:?}, got {other:?}"),
    }
}

fn roundtrip(sql: &str) {
    let first = parse(sql).unwrap_or_else(|e| panic!("parse {sql:?}: {e}"));
    let out = unparse(&first);
    assert_eq!(out, sql, "canonical 输出应为不动点: {sql:?}");
    let second = parse(&out).unwrap_or_else(|e| panic!("reparse {out:?}: {e}"));
    assert_eq!(first, second, "roundtrip AST 不一致: {sql:?}");
}

#[test]
fn paramref_simple_forms() {
    roundtrip("SELECT $1");
    roundtrip("SELECT $1 + 1");
    roundtrip("SELECT $12");
    roundtrip("SELECT * FROM t WHERE a = $1");
    roundtrip("SELECT COALESCE($1, FALSE)");
    roundtrip("SELECT * FROM t WHERE EXISTS (SELECT 1 WHERE a = $1)");
    roundtrip("PREPARE foo (BOOL) AS SELECT 1 WHERE $1");
}

#[test]
fn paramref_ast_shape_and_location() {
    let tree = parse("SELECT $12").unwrap();
    let Node::SelectStmt(sel) = stmt(&tree) else { panic!("expected SelectStmt") };
    let Node::ResTarget(t) = &sel.target_list[0] else { panic!("expected ResTarget") };
    let Node::ParamRef(p) = t.val.as_ref() else {
        panic!("expected ParamRef, got {:?}", t.val);
    };
    assert_eq!(p.number, 12);
    assert_eq!(p.location, 7);
}

#[test]
fn paramref_with_indirection_canonical() {
    // 输入 `$1[1]` 非 canonical（unparse 对非 ColumnRef/SubLink arg 补括号）；
    // 两种拼写字节位置不同 → AST 不比全等，只断言 canonical 文本归一 +
    // canonical 形式自身的 roundtrip 同构。
    let first = parse("SELECT $1[1]").unwrap();
    let out = unparse(&first);
    assert_eq!(out, "SELECT ($1)[1]", "非 canonical 拼写应归一到补括号形态");
    // canonical 形式原样不动点。
    roundtrip("SELECT ($1)[1]");
    roundtrip("SELECT ($1)[1:2]");
    roundtrip("SELECT ($1).x");
    roundtrip("SELECT ($1).*");
}

#[test]
fn paramref_ast_indirection_shape() {
    let tree = parse("SELECT $1.x").unwrap();
    let Node::SelectStmt(sel) = stmt(&tree) else { panic!("expected SelectStmt") };
    let Node::ResTarget(t) = &sel.target_list[0] else { panic!("expected ResTarget") };
    let Node::AIndirection(ind) = t.val.as_ref() else {
        panic!("expected AIndirection, got {:?}", t.val);
    };
    let Node::ParamRef(p) = ind.arg.as_ref() else {
        panic!("expected ParamRef arg, got {:?}", ind.arg);
    };
    assert_eq!(p.number, 1);
    assert_eq!(p.location, 7);
    assert_eq!(ind.indirection.len(), 1);
}

#[test]
fn paramref_regress_prepare_statement() {
    // regress join 样本原句（切片 34 后唯一真语法缺口 #3）。
    let sql = "PREPARE foo (BOOL) AS SELECT count(*) FROM tenk1 AS a LEFT JOIN \
               tenk1 AS b ON a.unique2 = b.unique1 AND EXISTS (SELECT 1 FROM tenk1 AS c \
               WHERE c.thousand = b.unique2 AND $1)";
    let tree = parse(sql).unwrap_or_else(|e| panic!("parse regress prepare: {e}"));
    let out = unparse(&tree);
    let again = parse(&out).unwrap_or_else(|e| panic!("reparse: {e}"));
    assert_eq!(tree, again);
}

#[test]
fn paramref_malformed_spans() {
    let (_, start, end) = syntax_error("SELECT $");
    assert!(start <= end, "span 应合法");
    let (_, start, _) = syntax_error("SELECT $1 $");
    assert!(start >= 7, "第二个 $ 错误位置应在后部");
}

#[test]
#[ignore = "栈探针：T5 + PA9 帧恒定（PROBE_KB 由调用方以环境变量给，缺省 64）"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB").ok().and_then(|s| s.parse().ok()).unwrap_or(64);
    let sql = "SELECT $1, $2 + $3, * FROM t WHERE a = $4 AND EXISTS (SELECT 1 WHERE $5)";
    let h = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let t = parse(sql).expect("parse");
            let _ = unparse(&t);
        })
        .unwrap();
    h.join().expect("断言：64 KiB 线程栈解析 + unparse 通过（PA9 帧恒定）");
}
