//! spec ↔ 实现 conformance 测试：`spec/pg-alignment.allium`（allium v3 规格）。
//!
//! 两层核验：
//! 1. **名称级**（同 dendro-ir `tests/spec_alignment.rs` 模式）：spec 声明的
//!    实体/规则/不变式在实现侧有对应载体（scripts/tests 关键机制标记）；
//! 2. **运行级**：把 spec 的不变式逐条在 committed 快照
//!    （`tests/corpus/pg_oracle.json` / `pg_regress_sample.json`）上做真实
//!    断言——`NoHardMisalignment`、`DualRejectMessageAligned`、
//!    `SyntaxRejectHasEvidence`、`RejectedParseAttemptHasSpan/HasMessage`、
//!    `SyntaxRejectMessageRecorded`。
//!
//! 规格校验：`allium check spec/pg-alignment.allium`（零诊断）；
//! 义务派生：`allium plan spec/pg-alignment.allium`（18 条）。

use dendro_parse::pg::parse;
use dendro_parse::ParseError;
use serde_json::Value;

const SPEC: &str = include_str!("../spec/pg-alignment.allium");

fn snapshot(file: &str) -> Vec<Value> {
    let raw = match file {
        "oracle" => include_str!("corpus/pg_oracle.json"),
        "regress" => include_str!("corpus/pg_regress_sample.json"),
        other => panic!("unknown snapshot {other}"),
    };
    let v: Value = serde_json::from_str(raw).expect("snapshot JSON");
    v["statements"].as_array().expect("statements").to_vec()
}

fn pg_core(message: &str) -> String {
    let mut s = message.trim().to_string();
    for pat in [" at or near ", " at character ", " near "] {
        if let Some(i) = s.find(pat) {
            s.truncate(i);
        }
    }
    s.trim().trim_end_matches(&[':', ';', ' '][..]).to_string()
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
        "value OracleStage",
        "value MessageOutcome",
    ] {
        assert!(SPEC.contains(needle), "spec 缺少声明: {needle}");
    }
}

#[test]
fn implementation_carries_spec_mechanisms() {
    let root = env!("CARGO_MANIFEST_DIR");
    let oracle_sh = std::fs::read_to_string(format!("{root}/scripts/pg-oracle.sh")).expect("pg-oracle.sh");
    let regress_sh =
        std::fs::read_to_string(format!("{root}/scripts/regress-sample.sh")).expect("regress-sample.sh");
    for (name, text) in [("pg-oracle.sh", &oracle_sh), ("regress-sample.sh", &regress_sh)] {
        for needle in ["VERBOSITY=verbose", "analyze-error", "plpgsql_yyerror", "scan.l", "gram.y"] {
            assert!(text.contains(needle), "{name} 缺少 spec 机制标记: {needle}");
        }
    }
    let align = std::fs::read_to_string(format!("{root}/tests/pg_oracle_align.rs")).expect("align");
    let reg = std::fs::read_to_string(format!("{root}/tests/regress_align.rs")).expect("regress align");
    for (name, text) in [("pg_oracle_align.rs", &align), ("regress_align.rs", &reg)] {
        for needle in ["syntax-error", "msg_mismatch", "msg_exact", "pg_core"] {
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
            let sqlstate = row["sqlstate"].as_str().unwrap_or("");

            // 阶段值域 = spec OracleStage 四态（OracleRowGetsStage）。
            assert!(
                matches!(verdict, "syntax-error" | "analyze-error" | "exec-error" | "ok"),
                "未知 verdict {verdict:?}: {sql}"
            );
            if verdict != "syntax-error" {
                continue;
            }
            raw_syntax += 1;

            // SyntaxRejectHasEvidence / SyntaxRejectMessageRecorded。
            assert!(!sqlstate.is_empty(), "raw_syntax 行缺 sqlstate 证据: {sql}");
            let location = row["location"].as_str().unwrap_or("");
            assert!(!location.is_empty(), "raw_syntax 行缺 location 证据: {sql}");
            assert!(!message.is_empty(), "raw_syntax 行缺 PG 消息: {sql}");

            // NoHardMisalignment + RejectedParseAttemptHasSpan/HasMessage。
            let ours = std::panic::catch_unwind(|| parse(sql));
            let err = match ours {
                Ok(Ok(_)) => panic!("NoHardMisalignment 破坏：本仓接受了 PG raw 拒绝语句: {sql}"),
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

            // DualRejectMessageAligned：PG 核心消息须被本仓 message 包含，或为
            // 泛型 syntax error 前缀（outcome = generic）；否则 mismatch。
            let norm = pg_core(message);
            let nl = norm.to_lowercase();
            let om = our_message(&err).to_lowercase();
            if !nl.is_empty() && om.contains(&nl) {
                exact += 1;
            } else if norm.starts_with("syntax error") {
                generic += 1;
            } else {
                mismatch += 1;
                panic!("DualRejectMessageAligned 破坏: {sql}\n  PG: {message}\n  ours: {om}");
            }
        }
    }

    assert!(total_rows >= 4000, "快照行数异常: {total_rows}");
    assert!(raw_syntax >= 70, "raw_syntax 样本异常: {raw_syntax}");
    assert_eq!(mismatch, 0);
    println!(
        "spec pg-alignment conformance：rows={total_rows} raw_syntax={raw_syntax} exact={exact} generic={generic} mismatch=0"
    );
}
