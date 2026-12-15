//! 跨方言错误模型与位置一致性（ARCH PA3 验收）。
//!
//! 三方共享 `crate::span::Pos/Span` 与 `crate::error::ParseError`；本测试锁定：
//! 1) 同类 malformed 输入在 pg/my/slt 都得到 `ParseError::Syntax`，span 为
//!    字节偏移且 `Pos::from_offset` 的行列语义一致；
//! 2) 未译产生式的显式拒绝形态（slt `Unsupported` 带产生式名；pg/my 经
//!    yyerror 文案 + span）不静默；
//! 3) 行列推进规则（`\n` 换行、列按字节）跨方言一致。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;
use dendro_parse::ParseError;

/// span 的行列必须与 `Pos::from_offset` 推导一致（跨方言同一语义）。
fn assert_span_derivation(src: &str, err: &ParseError) {
    let span = err.span();
    let start = dendro_parse::span::Pos::from_offset(src, span.start.offset);
    assert_eq!(
        (start.line, start.col),
        (span.start.line, span.start.col),
        "span 行列与 from_offset 推导不一致: {err} in {src:?}"
    );
    assert!(
        span.end.offset >= span.start.offset,
        "span 区间非法（end < start）: {err} in {src:?}"
    );
}

#[test]
fn syntax_errors_share_error_model_across_dialects() {
    // 每方言语法错误的公共形状：Syntax { message, span }，span 字节准确。
    // 输入用不完整表达式（`SELECT 1 +` 缺右操作数；PG/MySQL 把 `FRO` 当别名，
    // 不能作为 malformed 样本）。

    // --- PG ---
    let bad_pg = "SELECT 1 +";
    let err = pg_parse(bad_pg).expect_err("pg malformed should fail");
    assert!(matches!(err, ParseError::Syntax { .. }), "pg 应为 Syntax: {err}");
    assert_span_derivation(bad_pg, &err);

    // --- MySQL ---
    let bad_my = "SELECT 1 +";
    let err = my_parse(bad_my).expect_err("my malformed should fail");
    assert!(matches!(err, ParseError::Syntax { .. }), "my 应为 Syntax: {err}");
    assert_span_derivation(bad_my, &err);

    // --- SQLite (slt) ---
    let bad_slt = "SELECT 1 +";
    let err = slt::parse(bad_slt).expect_err("slt malformed should fail");
    assert!(matches!(err, ParseError::Syntax { .. }), "slt 应为 Syntax: {err}");
    assert_span_derivation(bad_slt, &err);
}

#[test]
fn line_column_semantics_identical_across_dialects() {
    // 第二行出错：三方 span.start.line 都应为 2（\n 推进、列按字节）。
    let two_lines = ";\nSELECT ^";

    let e_pg = pg_parse(two_lines).expect_err("pg");
    let e_my = my_parse(two_lines).expect_err("my");
    let e_slt = slt::parse(two_lines).expect_err("slt");

    for (dialect, err) in [("pg", &e_pg), ("my", &e_my), ("slt", &e_slt)] {
        let span = err.span();
        assert_eq!(
            span.start.line, 2,
            "{dialect} 第二行错误行号应为 2: {err}"
        );
        assert_span_derivation(two_lines, err);
    }
}

#[test]
fn explicit_rejections_are_not_silent() {
    // slt：未译产生式 → Unsupported（带产生式名）。
    let vtab = "CREATE VIRTUAL TABLE t USING module(a, b)";
    match slt::parse(vtab) {
        Err(ParseError::Unsupported { production, span }) => {
            assert!(!production.is_empty(), "Unsupported 必须携带产生式名");
            assert!(span.start.offset < vtab.len());
        }
        Err(other) => panic!("slt vtab 应为 Unsupported，得到 {other:?}"),
        Ok(_) => panic!("slt vtab 不应静默解析成功"),
    }

    // pg/my：未翻译面显式拒绝且带定位（pg 走 yyerror 文案 = Syntax；
    // my 未译产生式经 glue 转 Unsupported——形态虽异，绝不静默）。
    // 样例用仍拒绝的 XMLTABLE（TABLESAMPLE 自第三十一片起直译）。
    let e_pg = pg_parse("SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)")
        .expect_err("pg XMLTABLE 显式拒绝");
    match &e_pg {
        ParseError::Syntax { message, span } => {
            assert!(!message.is_empty());
            assert!(span.start.offset <= span.end.offset);
        }
        other => panic!("pg 应为 Syntax 显式拒绝，得到 {other:?}"),
    }

    // DDL 剩余片起 `PARTITION (…)` 直译；改用仍显式拒绝的 `/*+ hint */`
    // （无 hint 词法通道，词法层 Unsupported）。
    let e_my = my_parse("SELECT /*+ USE_INDEX(t) */ 1").expect_err("my optimizer hint 显式拒绝");
    match &e_my {
        ParseError::Unsupported { production, span } => {
            assert!(!production.is_empty(), "my Unsupported 必须携带产生式名");
            assert!(span.start.offset <= span.end.offset);
        }
        ParseError::Syntax { message, span } => {
            assert!(!message.is_empty());
            assert!(span.start.offset <= span.end.offset);
        }
    }
}
