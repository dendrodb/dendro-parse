//! 解析预算 e2e（ARCH PA5 验收：深嵌套/超长输入 → 可识别错误，非 crash/OOM）。
//!
//! 三方言 `parse()` 入口统一接 `crate::limits::check`；错误形态一致
//! （`ParseError::Syntax` + `parse budget exceeded` 消息前缀）。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;
use dendro_parse::limits::{BUDGET_ERROR_PREFIX, MAX_NEST_DEPTH};

#[test]
fn deep_nesting_is_identifiable_error_not_crash_in_all_dialects() {
    let deep = format!(
        "SELECT {}1{}",
        "(".repeat(MAX_NEST_DEPTH + 1),
        ")".repeat(MAX_NEST_DEPTH + 1)
    );
    let err = slt::parse(&format!("{deep};")).expect_err("slt 超深嵌套必须在入口被拒");
    assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
    let err = pg_parse(&deep).expect_err("pg 超深嵌套必须在入口被拒");
    assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
    assert!(err.to_string().contains("nesting depth"));
    let err = my_parse(&deep).expect_err("my 超深嵌套必须在入口被拒");
    assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
}

#[test]
fn oversized_input_is_identifiable_error_in_all_dialects() {
    // 4 MiB + 1：不构造真实超长 SQL 语义，只验证入口长度防线。
    let big = " ".repeat(dendro_parse::limits::MAX_INPUT_LEN + 1);
    for (dialect, err) in [
        ("slt", slt::parse(&big).expect_err("slt 超长输入")),
        ("pg", pg_parse(&big).expect_err("pg 超长输入")),
        ("my", my_parse(&big).expect_err("my 超长输入")),
    ] {
        assert!(
            err.to_string().contains(BUDGET_ERROR_PREFIX),
            "{dialect} 应报预算错误: {err}"
        );
        assert!(err.to_string().contains("input length"), "{dialect}: {err}");
    }
}

#[test]
fn normal_statements_unaffected() {
    slt::parse("SELECT * FROM t WHERE a IN (1, (2, 3));").expect("slt 正常语句");
    pg_parse("SELECT * FROM t WHERE a IN (1, (2, 3))").expect("pg 正常语句");
    my_parse("SELECT * FROM t WHERE a IN (1, (2, 3))").expect("my 正常语句");
    // 低于预算的嵌套（50 层）应正常解析或给出语法错误，而非预算错误。
    // （my 方言 debug 构建在 ~200 层即撞 2 MiB 测试线程栈的 AST 析构递归，
    // 见 docs/MAINTENANCE.md §4；release 基准 `parse_bench::bench_deep_nesting`
    // 以 999 层覆盖三方。）
    let n = 50;
    let sql = format!("SELECT {}1{}", "(".repeat(n), ")".repeat(n));
    for (dialect, r) in [
        ("slt", slt::parse(&format!("{sql};")).map(|_| ())),
        ("pg", pg_parse(&sql).map(|_| ())),
        ("my", my_parse(&sql).map(|_| ())),
    ] {
        if let Err(e) = r {
            assert!(
                !e.to_string().contains(BUDGET_ERROR_PREFIX),
                "{dialect} 50 层嵌套不应触发预算: {e}"
            );
        }
    }
}
