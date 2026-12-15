//! spec ↔ 实现 conformance 测试：`spec/mysql-alignment.allium`（allium v3 规格）。
//!
//! 两层核验：
//! 1. **名称级**（对齐 PG `tests/spec_pg_alignment.rs` 模式）：spec 声明的
//!    实体/规则/不变式在实现侧有对应载体（scripts/tests 关键机制标记）；
//! 2. **运行级**：把 spec 的不变式逐条在 committed 快照
//!    （`tests/corpus/my_oracle.json` / `my_regress_sample.json`）上做真实
//!    断言——`NoHardMisalignment`、`DualRejectMessageAligned`、
//!    `SyntaxRejectHasEvidence`、`RejectedParseAttemptHasSpan/HasMessage`、
//!    `SyntaxRejectMessageRecorded`、`PreparedStatementAligned`。
//!
//! 规格校验：`allium check spec/mysql-alignment.allium`（零诊断）。

use dendro_parse::dialect::my::parse;
use dendro_parse::ParseError;
use serde_json::Value;

const SPEC: &str = include_str!("../spec/mysql-alignment.allium");

fn snapshot(file: &str) -> Vec<Value> {
    let raw = match file {
        "oracle" => include_str!("corpus/my_oracle.json"),
        "regress" => include_str!("corpus/my_regress_sample.json"),
        other => panic!("unknown snapshot {other}"),
    };
    let v: Value = serde_json::from_str(raw).expect("snapshot JSON");
    v["statements"].as_array().expect("statements").to_vec()
}

fn our_message(e: &ParseError) -> String {
    match e {
        ParseError::Syntax { message, .. } => message.clone(),
        ParseError::Unsupported { production, .. } => production.clone(),
    }
}

#[test]
fn spec_declares_expected_entities_rules_invariants() {
    for needle in [
        "entity OracleRow",
        "entity ParseResultRow",
        "entity MessageAlignment",
        "rule OracleRowGetsStage",
        "rule ParseResultCarriesSpan",
        "rule DualRejectAlignsMessage",
        "invariant NoHardMisalignment",
        "invariant DualRejectMessageAligned",
        "invariant SyntaxRejectHasEvidence",
        "invariant RejectedParseAttemptHasSpan",
        "invariant SyntaxRejectMessageRecorded",
        "invariant RejectedParseAttemptHasMessage",
        "invariant PreparedStatementAligned",
        "value OracleStage",
        "value MessageOutcome",
    ] {
        assert!(SPEC.contains(needle), "spec 缺少声明: {needle}");
    }
}

#[test]
fn implementation_carries_spec_mechanisms() {
    let root = env!("CARGO_MANIFEST_DIR");
    let oracle_sh = std::fs::read_to_string(format!("{root}/scripts/mysql-oracle.sh"))
        .expect("mysql-oracle.sh");
    let regress_sh = std::fs::read_to_string(format!("{root}/scripts/mysql-regress-sample.sh"))
        .expect("mysql-regress-sample.sh");
    for (name, text) in [
        ("mysql-oracle.sh", &oracle_sh),
        ("mysql-regress-sample.sh", &regress_sh),
    ] {
        for needle in [
            "1064",
            "1065",
            "1149",
            "prepare-valid",
            "run_prepare",
            "PREPARE _dendro_p FROM",
        ] {
            assert!(text.contains(needle), "{name} 缺少 spec 机制标记: {needle}");
        }
    }
    let align = std::fs::read_to_string(format!("{root}/tests/my_oracle_align.rs"))
        .expect("my_oracle_align");
    let reg = std::fs::read_to_string(format!("{root}/tests/my_regress_align.rs"))
        .expect("my_regress_align");
    for (name, text) in [("my_oracle_align.rs", &align), ("my_regress_align.rs", &reg)] {
        for needle in ["syntax-error", "msg_mismatch", "msg_exact", "is_generic_1064"] {
            assert!(text.contains(needle), "{name} 缺少 spec 机制标记: {needle}");
        }
    }
}

#[test]
fn invariants_hold_over_snapshots() {
    let mut total_rows = 0usize;
    let mut raw_syntax = 0usize;
    let mut prepared = 0usize;
    let mut exact = 0usize;
    let mut generic = 0usize;
    let mut mismatch = 0usize;

    for file in ["oracle", "regress"] {
        for row in snapshot(file) {
            total_rows += 1;
            let sql = row["sql"].as_str().unwrap_or("");
            let verdict = row["verdict"].as_str().unwrap_or("");
            let message = row["message"].as_str().unwrap_or("");
            let code = row["code"].as_str().unwrap_or("");
            let sqlstate = row["sqlstate"].as_str().unwrap_or("");

            // 阶段值域 = spec OracleStage 四态（OracleRowGetsStage）。
            let stage = match verdict {
                "syntax-error" => "raw_syntax",
                "prepare-valid" => "prepared",
                "exec-error" => "exec",
                "ok" => "accepted",
                other => panic!("未知 verdict {other:?}: {sql}"),
            };

            if stage == "prepared" {
                prepared += 1;
                // PreparedStatementAligned：MySQL prepared 上下文接受的语句本仓必须接受。
                let ours = std::panic::catch_unwind(|| parse(sql));
                match ours {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => {
                        panic!("PreparedStatementAligned 破坏：本仓拒绝了 prepared-valid 语句: {sql}\n  {e}")
                    }
                    Err(_) => panic!("panic 视为拒绝但不应发生: {sql}"),
                }
                continue;
            }
            if stage != "raw_syntax" {
                continue;
            }
            raw_syntax += 1;

            // SyntaxRejectHasEvidence / SyntaxRejectMessageRecorded。
            assert!(!sqlstate.is_empty(), "raw_syntax 行缺 sqlstate 证据: {sql}");
            assert!(!code.is_empty(), "raw_syntax 行缺错误码证据: {sql}");
            assert!(!message.is_empty(), "raw_syntax 行缺 MySQL 消息: {sql}");

            // NoHardMisalignment + RejectedParseAttemptHasSpan/HasMessage。
            let ours = std::panic::catch_unwind(|| parse(sql));
            let err = match ours {
                Ok(Ok(_)) => panic!("NoHardMisalignment 破坏：本仓接受了 MySQL raw 拒绝语句: {sql}"),
                Ok(Err(e)) => e,
                Err(_) => panic!("panic 视为拒绝但不应发生: {sql}"),
            };
            let span = err.span();
            assert!(
                span.start.offset <= span.end.offset && span.end.offset <= sql.len(),
                "RejectedParseAttemptHasSpan 破坏: {sql} -> {err}"
            );
            assert!(
                !our_message(&err).is_empty(),
                "RejectedParseAttemptHasMessage 破坏: {sql}"
            );

            // DualRejectMessageAligned：MySQL 特定消息须被本仓 message 包含，
            // 1064 通用模板计 generic；否则 mismatch。
            let ml = message.to_lowercase();
            let om = our_message(&err).to_lowercase();
            if message.starts_with("You have an error in your SQL syntax") {
                generic += 1;
            } else if !ml.is_empty() && om.contains(&ml) {
                exact += 1;
            } else {
                mismatch += 1;
                panic!("DualRejectMessageAligned 破坏: {sql}\n  MySQL: {message}\n  ours: {om}");
            }
        }
    }

    assert!(total_rows >= 5000, "快照行数异常: {total_rows}");
    assert!(raw_syntax >= 50, "raw_syntax 样本异常: {raw_syntax}");
    assert_eq!(mismatch, 0);
    assert_eq!(exact + generic, raw_syntax);
    println!(
        "spec mysql-alignment conformance：rows={total_rows} raw_syntax={raw_syntax} prepared={prepared} exact={exact} generic={generic} mismatch=0"
    );
}
