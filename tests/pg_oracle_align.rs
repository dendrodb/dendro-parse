//! PG oracle 对齐（TODO PP2 验收：CI 分类基线与 oracle 零错位）。
//!
//! oracle 快照 `tests/corpus/pg_oracle.json` 由 `scripts/pg-oracle.sh`
//! 生成（真实 PostgreSQL 16.11 逐条分类，committed；运行期不需要 PG）。
//!
//! 分类（快照 verdict；2026-12-15 SQLSTATE 机制升级）：
//! - `syntax-error`：**PG raw parser/lexer 拒绝**——SQLSTATE 42601 且 verbose
//!   `LOCATION` 落在 `scan.l`/`gram.y`（排除 `plpgsql_yyerror` 体编译误判）；
//! - `analyze-error`：SQLSTATE 42601 但 LOCATION 在分析期/utility 文件
//!   （`parse_*.c`/`commands/*.c` 等）——raw 语法有效、语义/分析层拒绝；
//! - `exec-error`：语法有效、执行层错误（含 plpgsql 体编译错误）；
//! - `ok`：语法有效且执行成功。
//!
//! 对齐规则（错位 = 测试失败）：
//! - **本仓接受 ⇒ PG raw 语法接受**：接受 `syntax-error` 语句 = 硬错位；
//! - **PG raw 拒绝且本仓也拒绝 = 通过**（双拒绝），并做**错误消息对齐**：
//!   本仓 message 应包含 PG 消息核心（剥去 ` at or near …`/` at character N`
//!   后缀；`syntax error` 泛型前缀豁免）——词法/特定消息必须逐字对齐；
//! - 其余本仓拒绝（PG raw 语法有效）计入缺口规模（含分析层拒绝面）。

use dendro_parse::pg::parse;
use dendro_parse::ParseError;
use serde_json::Value;

struct Row {
    sql: String,
    verdict: String,
    message: String,
}

fn oracle_rows() -> Vec<Row> {
    let raw = include_str!("corpus/pg_oracle.json");
    let v: Value = serde_json::from_str(raw).expect("pg_oracle.json 解析失败——先跑 scripts/pg-oracle.sh");
    v["statements"]
        .as_array()
        .expect("statements 数组")
        .iter()
        .map(|r| Row {
            sql: r["sql"].as_str().unwrap_or("").to_string(),
            verdict: r["verdict"].as_str().unwrap_or("").to_string(),
            message: r["message"].as_str().unwrap_or("").to_string(),
        })
        .collect()
}

pub fn pg_core(message: &str) -> String {
    let mut s = message.trim().to_string();
    for pat in [" at or near ", " at character ", " near "] {
        if let Some(i) = s.find(pat) {
            s.truncate(i);
        }
    }
    s.trim().trim_end_matches(&[':', ';', ' '][..]).to_string()
}

pub fn our_error_message(e: &ParseError) -> String {
    match e {
        ParseError::Syntax { message, .. } => message.clone(),
        ParseError::Unsupported { production, .. } => production.clone(),
    }
}

#[test]
fn ours_never_accepts_what_pg16_rejects() {
    let rows = oracle_rows();
    assert!(!rows.is_empty(), "oracle 快照为空——先跑 scripts/pg-oracle.sh");

    let mut hard: Vec<(String, String)> = Vec::new();
    let mut both_reject = 0usize;
    let mut msg_exact = 0usize;
    let mut msg_generic = 0usize;
    let mut msg_mismatch: Vec<(String, String, String)> = Vec::new();
    let mut analyze_ours_ok = 0usize;
    let mut analyze_ours_err = 0usize;
    let mut ok_ours = 0usize;
    let mut gap_syntax_ok = 0usize; // ours err & PG raw 语法有效（缺口）
    let mut gap_both = 0usize; // ours err & PG exec-error

    for r in &rows {
        let ours = std::panic::catch_unwind(|| parse(&r.sql));
        let (ours_ok, ours_err) = match ours {
            Ok(Ok(_)) => (true, None),
            Ok(Err(e)) => (false, Some(e)),
            Err(_) => (false, None), // panic 视为拒绝（pg_corpus 记入 gaps）
        };
        match r.verdict.as_str() {
            "syntax-error" => {
                if ours_ok {
                    hard.push((r.sql.clone(), r.message.clone()));
                } else {
                    both_reject += 1;
                    let norm = pg_core(&r.message);
                    let nl = norm.to_lowercase();
                    let om = ours_err.as_ref().map(our_error_message).unwrap_or_default().to_lowercase();
                    if !nl.is_empty() && om.contains(&nl) {
                        msg_exact += 1;
                    } else if norm.starts_with("syntax error") {
                        msg_generic += 1;
                    } else {
                        msg_mismatch.push((r.sql.clone(), r.message.clone(), om));
                    }
                }
            }
            "analyze-error" => {
                // raw 语法有效（PG 在分析期/utility 阶段拒绝）：本仓（raw parser）接受为正确。
                if ours_ok {
                    analyze_ours_ok += 1;
                } else {
                    analyze_ours_err += 1;
                }
            }
            "ok" | "exec-error" => {
                if ours_ok {
                    ok_ours += 1;
                } else if r.verdict == "ok" {
                    gap_syntax_ok += 1;
                } else {
                    gap_both += 1;
                }
            }
            other => panic!("未知 oracle verdict {other:?}: {}", r.sql),
        }
    }

    assert!(
        hard.is_empty(),
        "oracle 零错位破坏（本仓接受了 PG 16 raw 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter().map(|(s, w)| format!("  {s}\n    -> PG: {w}")).collect::<Vec<_>>().join("\n")
    );
    assert!(
        msg_mismatch.is_empty(),
        "双拒绝错误消息未对齐 {} 条（本仓 message 应包含 PG 核心消息）:\n{}",
        msg_mismatch.len(),
        msg_mismatch
            .iter()
            .map(|(s, pg, om)| format!("  {s}\n    PG: {pg}\n    ours: {om}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    println!(
        "oracle 对齐统计：total={}，PG 双接受={}，双拒绝(raw syntax)={} [消息对齐 exact={} generic={} mismatch=0]，PG 分析层拒绝面={}（本仓接受 {} / 拒绝 {}），本仓缺口(exec层拒绝且本仓拒绝={}, PG ok 且本仓拒绝={})",
        rows.len(),
        ok_ours,
        both_reject,
        msg_exact,
        msg_generic,
        analyze_ours_ok + analyze_ours_err,
        analyze_ours_ok,
        analyze_ours_err,
        gap_both,
        gap_syntax_ok
    );
}
