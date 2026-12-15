//! 错误模型 golden（TODO PP6 验收）。
//!
//! 契约：`ParseError::sqlstate()` 与 dendro-ir `spec/wire.allium` v1 错误信封
//! 的 `C` 字段对齐（Syntax→42601，Unsupported→0A000）；协议态
//! （08P01/28000/28P01/26000/0A000/57014/22023）由网关层产生，不经本映射。
//! 逐条 message golden 由语料 gap 快照承载（`tests/corpus/*.gaps` 的 message
//! 列），此处断言三方代表性错误的 SQLSTATE + 位置有界性，防止映射回归。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;
use dendro_parse::ParseError;

fn assert_common_invariants(src: &str, err: &ParseError) {
    let span = err.span();
    assert!(
        span.start.offset <= span.end.offset && span.end.offset <= src.len(),
        "span 必须有界于输入: {err} in {src:?}"
    );
}

#[test]
fn syntax_maps_to_42601_across_dialects() {
    for (dialect, src, err) in [
        ("pg", "SELECT 1 +", pg_parse("SELECT 1 +").expect_err("pg")),
        ("my", "SELECT 1 +", my_parse("SELECT 1 +").expect_err("my")),
        ("slt", "SELECT 1 +", slt::parse("SELECT 1 +").expect_err("slt")),
    ] {
        assert_eq!(err.sqlstate(), "42601", "{dialect} 语法错误 SQLSTATE");
        assert!(
            matches!(err, ParseError::Syntax { .. }),
            "{dialect} 应为 Syntax 变体"
        );
        assert_common_invariants(src, &err);
    }
}

#[test]
fn unsupported_maps_to_0A000() {
    // slt：vtab 面显式 Unsupported。
    let e = slt::parse("CREATE VIRTUAL TABLE t USING module(a, b)").expect_err("slt vtab");
    assert_eq!(e.sqlstate(), "0A000");
    assert_common_invariants("CREATE VIRTUAL TABLE t USING module(a, b)", &e);

    // my：未译产生式经 glue 转 Unsupported（DDL 剩余片起 PARTITION 直译，
    // 改用仍显式拒绝的 optimizer hint——词法层 Unsupported）。
    let e = my_parse("SELECT /*+ USE_INDEX(t) */ 1").expect_err("my optimizer hint");
    assert_eq!(e.sqlstate(), "0A000");
    assert_common_invariants("SELECT /*+ USE_INDEX(t) */ 1", &e);
}

#[test]
fn pg_explicit_reject_keeps_42601_shape() {
    // pg 的显式拒绝面走 yyerror 文案（Syntax 变体）——wire 层同样是 42601；
    // 这是「引擎错误透传自身 SQLSTATE」原则下 PG 服务器等价行为
    // （PG 对未支持语法报 42601）。样例用仍拒绝的 XMLTABLE
    // （TABLESAMPLE 自第三十一片起直译）。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)";
    let e = pg_parse(src).expect_err("pg XMLTABLE");
    assert_eq!(e.sqlstate(), "42601");
    assert_common_invariants(src, &e);
}
