//! spec ↔ 实现 conformance 测试：`spec/sqlite-alignment.allium`（allium v3 规格）。
//!
//! 两层核验：
//! 1. **名称级**（对齐 PG/MySQL `spec_*_alignment` 模式）：spec 声明的
//!    实体/规则/不变式在实现侧有对应载体（scripts/tests 关键机制标记）；
//! 2. **运行级**：把 spec 的不变式逐条在 committed 快照
//!    （`tests/corpus/sqlite_oracle.json` / `sqlite_regress_sample.json`）上
//!    做真实断言——`NoHardMisalignment`、`DualRejectMessageAligned`、
//!    `SyntaxRejectMessageRecorded`、`RejectedParseAttemptHasSpan/HasMessage`。
//!
//! 规格校验：`allium check spec/sqlite-alignment.allium`（零诊断）。

use dendro_parse::slt::parse;
use dendro_parse::ParseError;
use serde_json::Value;

const SPEC: &str = include_str!("../spec/sqlite-alignment.allium");

fn snapshot(file: &str) -> Vec<Value> {
    let raw = match file {
        "oracle" => include_str!("corpus/sqlite_oracle.json"),
        "regress" => include_str!("corpus/sqlite_regress_sample.json"),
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
        "invariant SyntaxRejectMessageRecorded",
        "invariant RejectedParseAttemptHasSpan",
        "invariant RejectedParseAttemptHasMessage",
        "value OracleStage",
        "value MessageOutcome",
    ] {
        assert!(SPEC.contains(needle), "spec 缺少声明: {needle}");
    }
}

#[test]
fn implementation_carries_spec_mechanisms() {
    let root = env!("CARGO_MANIFEST_DIR");
    let oracle_sh = std::fs::read_to_string(format!("{root}/scripts/sqlite-oracle.sh"))
        .expect("sqlite-oracle.sh");
    let regress_sh = std::fs::read_to_string(format!("{root}/scripts/sqlite-regress-sample.sh"))
        .expect("sqlite-regress-sample.sh");
    for (name, text) in [
        ("sqlite-oracle.sh", &oracle_sh),
        ("sqlite-regress-sample.sh", &regress_sh),
    ] {
        for needle in [
            "syntax-error",
            "incomplete input",
            "unrecognized token",
            "sqlite-tools-linux-x64-3500400",
        ] {
            assert!(text.contains(needle), "{name} 缺少 spec 机制标记: {needle}");
        }
    }
    let align = std::fs::read_to_string(format!("{root}/tests/sqlite_oracle_align.rs"))
        .expect("sqlite_oracle_align");
    let reg = std::fs::read_to_string(format!("{root}/tests/sqlite_regress_align.rs"))
        .expect("sqlite_regress_align");
    for (name, text) in [
        ("sqlite_oracle_align.rs", &align),
        ("sqlite_regress_align.rs", &reg),
    ] {
        for needle in ["syntax-error", "msg_mismatch", "msg_exact", "is_generic_syntax"] {
            assert!(text.contains(needle), "{name} 缺少 spec 机制标记: {needle}");
        }
    }
}

#[test]
fn invariants_hold_over_snapshots() {
    let mut total_rows = 0usize;
    let mut raw_syntax = 0usize;
    let mut exact = 0usize;
    let mut generic = 0usize;
    let mut mismatch = 0usize;

    for file in ["oracle", "regress"] {
        for row in snapshot(file) {
            total_rows += 1;
            let sql = row["sql"].as_str().unwrap_or("");
            let verdict = row["verdict"].as_str().unwrap_or("");
            let message = row["message"].as_str().unwrap_or("");

            // 阶段值域 = spec OracleStage 三态（OracleRowGetsStage）。
            let stage = match verdict {
                "syntax-error" => "raw_syntax",
                "exec-error" => "exec",
                "ok" => "accepted",
                other => panic!("未知 verdict {other:?}: {sql}"),
            };
            if stage != "raw_syntax" {
                continue;
            }
            raw_syntax += 1;

            // SyntaxRejectMessageRecorded。
            assert!(!message.is_empty(), "raw_syntax 行缺 SQLite 消息: {sql}");

            // NoHardMisalignment + RejectedParseAttemptHasSpan/HasMessage。
            let ours = std::panic::catch_unwind(|| parse(sql));
            let err = match ours {
                Ok(Ok(_)) => panic!("NoHardMisalignment 破坏：本仓接受了 SQLite raw 拒绝语句: {sql}"),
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

            // DualRejectMessageAligned：SQLite 核心消息须被本仓 message 包含，
            // 或为泛型 syntax error（outcome = generic）；否则 mismatch。
            let ml = message.to_lowercase();
            let om = our_message(&err).to_lowercase();
            if message.trim().eq_ignore_ascii_case("syntax error") {
                generic += 1;
            } else if !ml.is_empty() && om.contains(&ml) {
                exact += 1;
            } else {
                mismatch += 1;
                panic!(
                    "DualRejectMessageAligned 破坏: {sql}\n  SQLite: {message}\n  ours: {om}"
                );
            }
        }
    }

    assert!(total_rows >= 4500, "快照行数异常: {total_rows}");
    assert!(raw_syntax >= 5, "raw_syntax 样本异常: {raw_syntax}");
    assert_eq!(mismatch, 0);
    assert_eq!(exact + generic, raw_syntax);
    println!(
        "spec sqlite-alignment conformance：rows={total_rows} raw_syntax={raw_syntax} exact={exact} generic={generic} mismatch=0"
    );
}
