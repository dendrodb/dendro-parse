//! SQLite 官方/Turso sqlite-sqltests 抽样对齐（对齐 PG/MySQL regress_align 机制；
//! dendro-parse 管 SQL 解析，SQLite 无 wire/不走网关）。
//!
//! 快照 `tests/corpus/sqlite_regress_sample.json` 由
//! `scripts/sqlite-regress-sample.sh` 生成（Turso `sqlite/conformance/sqlite-sqltests`
//! 9 个真实文件 setup/test 块 SQL → SQLite 3.50.4 CLI 分类；committed；
//! 运行期/CI 无需 sqlite3/Turso；`SQLDIR=…` 可离线重生成）。
//!
//! 分类与对齐规则同 `sqlite_oracle_align`：
//! - `syntax-error`：SQLite parser/lexer 拒绝；本仓接受 = 硬错位；
//! - 双拒绝通过 + 消息对齐（不匹配 = 失败）；
//! - 本仓拒绝且 SQLite 语法有效 = 缺口规模统计。

use dendro_parse::slt::parse;
use dendro_parse::ParseError;
use serde_json::Value;

struct Row {
    file: String,
    sql: String,
    verdict: String,
    message: String,
}

fn rows() -> Vec<Row> {
    let raw = include_str!("corpus/sqlite_regress_sample.json");
    let v: Value = serde_json::from_str(raw).expect(
        "sqlite_regress_sample.json 解析失败——先跑 scripts/sqlite-regress-sample.sh",
    );
    v["statements"]
        .as_array()
        .expect("statements 数组")
        .iter()
        .map(|r| Row {
            file: r["file"].as_str().unwrap_or("").to_string(),
            sql: r["sql"].as_str().unwrap_or("").to_string(),
            verdict: r["verdict"].as_str().unwrap_or("").to_string(),
            message: r["message"].as_str().unwrap_or("").to_string(),
        })
        .collect()
}

fn our_error_message(e: &ParseError) -> String {
    match e {
        ParseError::Syntax { message, .. } => message.clone(),
        ParseError::Unsupported { production, .. } => production.clone(),
    }
}

fn is_generic_syntax(message: &str) -> bool {
    message.trim().eq_ignore_ascii_case("syntax error")
}

#[test]
fn ours_never_accepts_what_sqlite_rejects_on_regress_corpus() {
    let rows = rows();
    assert!(!rows.is_empty(), "快照为空——先跑 scripts/sqlite-regress-sample.sh");

    let mut hard: Vec<(String, String, String)> = Vec::new();
    let mut both_reject = 0usize;
    let mut msg_generic = 0usize;
    let mut msg_exact = 0usize;
    let mut msg_mismatch: Vec<(String, String, String)> = Vec::new();
    let mut both_accept = 0usize;
    let mut gap = 0usize;
    let mut gap_by_file: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    let mut gap_samples: Vec<String> = Vec::new();

    for r in &rows {
        let ours = std::panic::catch_unwind(|| parse(&r.sql));
        let (ours_ok, ours_err) = match ours {
            Ok(Ok(_)) => (true, None),
            Ok(Err(e)) => (false, Some(e)),
            Err(_) => (false, None),
        };
        match r.verdict.as_str() {
            "syntax-error" => {
                if ours_ok {
                    hard.push((r.sql.clone(), r.file.clone(), r.message.clone()));
                } else {
                    both_reject += 1;
                    let om = ours_err
                        .as_ref()
                        .map(our_error_message)
                        .unwrap_or_default()
                        .to_lowercase();
                    if is_generic_syntax(&r.message) {
                        msg_generic += 1;
                    } else if !r.message.is_empty() && om.contains(&r.message.to_lowercase()) {
                        msg_exact += 1;
                    } else {
                        msg_mismatch.push((r.sql.clone(), r.message.clone(), om));
                    }
                }
            }
            "ok" | "exec-error" => {
                if ours_ok {
                    both_accept += 1;
                } else {
                    gap += 1;
                    *gap_by_file.entry(r.file.clone()).or_default() += 1;
                    if gap_samples.len() < 20 {
                        gap_samples.push(format!(
                            "  [{}] {} | {}",
                            r.file,
                            r.sql.chars().take(140).collect::<String>(),
                            ours_err
                                .as_ref()
                                .map(|e| format!("{e}"))
                                .unwrap_or_else(|| "panic".to_string())
                        ));
                    }
                }
            }
            other => panic!("未知 verdict {other:?}: {}", r.sql),
        }
    }

    assert!(
        hard.is_empty(),
        "SQLite regress 语料硬错位（本仓接受了 SQLite 3.50.4 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter()
            .map(|(s, f, m)| format!("  [{f}] {s}\n    -> SQLite: {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        msg_mismatch.is_empty(),
        "双拒绝错误消息未对齐 {} 条:\n{}",
        msg_mismatch.len(),
        msg_mismatch
            .iter()
            .map(|(s, sl, om)| format!("  {s}\n    SQLite: {sl}\n    ours: {om}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    println!(
        "sqlite regress 对齐统计：total={}，双接受={}，双拒绝(raw syntax)={} [消息对齐 exact={} generic={} mismatch=0]，本仓缺口(真实世界未支持)={}，硬错位=0",
        rows.len(),
        both_accept,
        both_reject,
        msg_exact,
        msg_generic,
        gap
    );
    if !gap_by_file.is_empty() {
        println!("缺口按文件：{gap_by_file:?}");
    }
    if !gap_samples.is_empty() {
        println!("缺口样本（前 20）：\n{}", gap_samples.join("\n"));
    }
}
