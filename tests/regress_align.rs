//! PG 官方 regress 语句抽样对齐（PP2+ 兼容性加压）。
//!
//! 快照 `tests/corpus/pg_regress_sample.json` 由 `scripts/regress-sample.sh`
//! 生成（PG 16.11 对 9 个真实回归文件逐条分类，committed；CI 无需 PG；
//! `SQLDIR=…` 可离线重生成）。
//!
//! 分类（2026-12-15 SQLSTATE 机制升级，与 `pg_oracle_align` 同口径）：
//! - `syntax-error`：PG **raw parser/lexer** 拒绝（SQLSTATE 42601 且 verbose
//!   `LOCATION` 为 `scan.l`/`gram.y`；排除 `plpgsql_yyerror`）；
//! - `analyze-error`：SQLSTATE 42601 但源于分析期/utility 校验（`parse_*.c`
//!   / `commands/*.c` 等）——raw 语法有效；
//! - `exec-error`：语法有效、执行层错误；`ok`：语法有效且执行成功。
//!
//! 对齐规则（错位 = 测试失败）：
//! - **本仓接受 ⇒ PG raw 语法接受**（接受 `syntax-error` 语句 = 硬错位）；
//! - **PG 拒绝且本仓也拒绝 = 通过**（双拒绝）+ 错误消息对齐核对
//!   （本仓 message 包含 PG 核心消息；`syntax error` 泛型前缀豁免）；
//! - 本仓拒绝且 PG raw 语法有效 = 缺口规模统计。

use dendro_parse::pg::parse;
use dendro_parse::ParseError;
use serde_json::Value;

fn rows() -> Vec<(String, String, String, String)> {
    let raw = include_str!("corpus/pg_regress_sample.json");
    let v: Value =
        serde_json::from_str(raw).expect("pg_regress_sample.json 解析失败——先跑 scripts/regress-sample.sh");
    v["statements"]
        .as_array()
        .expect("statements 数组")
        .iter()
        .map(|r| {
            (
                r["sql"].as_str().unwrap_or("").to_string(),
                r["file"].as_str().unwrap_or("").to_string(),
                r["verdict"].as_str().unwrap_or("").to_string(),
                r["message"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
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

fn our_error_message(e: &ParseError) -> String {
    match e {
        ParseError::Syntax { message, .. } => message.clone(),
        ParseError::Unsupported { production, .. } => production.clone(),
    }
}

#[test]
fn ours_never_accepts_what_pg16_rejects_on_regress_corpus() {
    let rows = rows();
    assert!(!rows.is_empty(), "快照为空——先跑 scripts/regress-sample.sh");

    let mut hard: Vec<(String, String, String)> = Vec::new();
    let mut both_reject = 0usize;
    let mut msg_exact = 0usize;
    let mut msg_generic = 0usize;
    let mut msg_mismatch: Vec<(String, String, String)> = Vec::new();
    let mut analyze_ours_ok = 0usize;
    let mut analyze_ours_err = 0usize;
    let mut ok_both = 0usize;
    let mut gap = 0usize;

    for (sql, file, verdict, message) in &rows {
        let ours = std::panic::catch_unwind(|| parse(sql));
        let (ours_ok, ours_err) = match ours {
            Ok(Ok(_)) => (true, None),
            Ok(Err(e)) => (false, Some(e)),
            Err(_) => (false, None),
        };
        match verdict.as_str() {
            "syntax-error" => {
                if ours_ok {
                    hard.push((sql.clone(), file.clone(), message.clone()));
                } else {
                    both_reject += 1;
                    let norm = pg_core(message);
                    let nl = norm.to_lowercase();
                    let om = ours_err.as_ref().map(our_error_message).unwrap_or_default().to_lowercase();
                    if !nl.is_empty() && om.contains(&nl) {
                        msg_exact += 1;
                    } else if norm.starts_with("syntax error") {
                        msg_generic += 1;
                    } else {
                        msg_mismatch.push((sql.clone(), message.clone(), om));
                    }
                }
            }
            "analyze-error" => {
                if ours_ok {
                    analyze_ours_ok += 1;
                } else {
                    analyze_ours_err += 1;
                }
            }
            "ok" | "exec-error" => {
                if ours_ok {
                    ok_both += 1;
                } else {
                    gap += 1;
                }
            }
            other => panic!("未知 verdict {other:?}: {sql}"),
        }
    }

    assert!(
        hard.is_empty(),
        "regress 语料硬错位（本仓接受了 PG 16 raw 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter()
            .map(|(s, f, m)| format!("  [{f}] {s}\n    -> PG: {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        msg_mismatch.is_empty(),
        "双拒绝错误消息未对齐 {} 条:\n{}",
        msg_mismatch.len(),
        msg_mismatch
            .iter()
            .map(|(s, pg, om)| format!("  {s}\n    PG: {pg}\n    ours: {om}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    println!(
        "regress 对齐统计：total={}，双接受={}，双拒绝(raw syntax)={} [消息对齐 exact={} generic={} mismatch=0]，PG 分析层拒绝面={}（本仓接受 {} / 拒绝 {}），本仓缺口(raw 语法有效但拒绝)={}，硬错位=0",
        rows.len(),
        ok_both,
        both_reject,
        msg_exact,
        msg_generic,
        analyze_ours_ok + analyze_ours_err,
        analyze_ours_ok,
        analyze_ours_err,
        gap
    );
}
