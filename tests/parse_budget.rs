//! 解析预算 e2e（ARCH PA5 验收：深嵌套/超长输入 → 可识别错误，非 crash/OOM）。
//!
//! 已接线方言：slt（入口 `crate::limits::check`）。pg/my 入口接线见
//! `docs/ARCH`（PA5 现状）——在方言直译切片合并窗口后接线，测试形态相同。

use dendro_parse::dialect::slt;
use dendro_parse::limits::{BUDGET_ERROR_PREFIX, MAX_NEST_DEPTH};

#[test]
fn slt_deep_nesting_is_identifiable_error_not_crash() {
    let deep = format!("SELECT {}1{};", "(".repeat(MAX_NEST_DEPTH + 1), ")".repeat(MAX_NEST_DEPTH + 1));
    let err = slt::parse(&deep).expect_err("超深嵌套必须在入口被拒");
    let msg = err.to_string();
    assert!(
        msg.to_string().contains(BUDGET_ERROR_PREFIX),
        "错误应带预算前缀，得到: {msg}"
    );
    assert!(msg.contains("nesting depth"));
}

#[test]
fn slt_oversized_input_is_identifiable_error() {
    // 4 MiB + 1：不构造真实超长 SQL 语义，只验证入口长度防线。
    let big = " ".repeat(dendro_parse::limits::MAX_INPUT_LEN + 1);
    let err = slt::parse(&big).expect_err("超长输入必须在入口被拒");
    assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
}

#[test]
fn slt_normal_statements_unaffected() {
    slt::parse("SELECT * FROM t WHERE a IN (1, (2, 3));").expect("正常语句不受预算影响");
    // 接近上限但未超的嵌套（999 层）应正常解析或给出语法错误，而非预算错误。
    let n = 999;
    let sql = format!("SELECT {}1{};", "(".repeat(n), ")".repeat(n));
    if let Err(e) = slt::parse(&sql) {
        assert!(
            !e.to_string().contains(BUDGET_ERROR_PREFIX),
            "999 层嵌套不应触发预算: {e}"
        );
    }
}
