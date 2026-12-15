//! MySQL 官方 mysql-test 语句抽样对齐（对齐 PG tests/regress_align.rs 机制；
//! dendro-parse 管 SQL 解析，wire 归 dendro-gate）。
//!
//! 快照 `tests/corpus/my_regress_sample.json` 由 `scripts/mysql-regress-sample.sh`
//! 生成（MySQL 26.10.0 docker 服务器对 mysql-test/t/*.test 切分语句逐条分类；
//! committed；运行期/CI 无需 MySQL；`SQLDIR=…` 可离线重生成）。
//!
//! 分类（与 `my_oracle_align` 同口径）：
//! - `syntax-error`：MySQL 解析/词法层拒绝（错误码 1064/1065/1149）；
//! - `prepare-valid`：`?` 占位符在 SQL 级 `PREPARE` 上下文被接受（语法有效）；
//! - `exec-error`：语法有效、执行/语义层错误（其他 ERROR 码）；
//! - `ok`：语法有效且执行成功。
//!
//! 对齐规则（错位 = 测试失败）：
//! - **本仓接受 ⇒ MySQL 语法接受**（接受 `syntax-error` 语句 = 硬错位）；
//! - **MySQL 拒绝且本仓也拒绝 = 通过**（双拒绝）+ 消息对齐核对：1064 通用模板
//!   （`You have an error in your SQL syntax…`）计 generic 豁免；其余须被本仓
//!   message 包含（不匹配 = 失败）；
//! - 本仓拒绝且 MySQL 语法有效 = 缺口规模统计。

use dendro_parse::dialect::my::parse;
use dendro_parse::ParseError;
use serde_json::Value;

struct Row {
    file: String,
    sql: String,
    verdict: String,
    message: String,
}

fn rows() -> Vec<Row> {
    let raw = include_str!("corpus/my_regress_sample.json");
    let v: Value = serde_json::from_str(raw).expect(
        "my_regress_sample.json 解析失败——先跑 scripts/mysql-regress-sample.sh",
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

fn is_generic_1064(message: &str) -> bool {
    message.starts_with("You have an error in your SQL syntax")
}

#[test]
fn ours_never_accepts_what_mysql_rejects_on_regress_corpus() {
    let rows = rows();
    assert!(!rows.is_empty(), "快照为空——先跑 scripts/mysql-regress-sample.sh");

    let mut hard: Vec<(String, String, String)> = Vec::new();
    let mut both_reject = 0usize;
    let mut msg_generic = 0usize;
    let mut msg_exact = 0usize;
    let mut msg_mismatch: Vec<(String, String, String)> = Vec::new();
    let mut prepare_valid_ok = 0usize;
    let mut prepare_valid_gap = 0usize;
    let mut both_accept = 0usize;
    let mut gap = 0usize;
    let mut gap_by_file: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();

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
                    if is_generic_1064(&r.message) {
                        msg_generic += 1;
                    } else if !r.message.is_empty() && om.contains(&r.message.to_lowercase()) {
                        msg_exact += 1;
                    } else {
                        msg_mismatch.push((r.sql.clone(), r.message.clone(), om));
                    }
                }
            }
            "prepare-valid" => {
                if ours_ok {
                    prepare_valid_ok += 1;
                } else {
                    prepare_valid_gap += 1;
                }
            }
            "ok" | "exec-error" => {
                if ours_ok {
                    both_accept += 1;
                } else {
                    gap += 1;
                    *gap_by_file.entry(r.file.clone()).or_default() += 1;
                }
            }
            other => panic!("未知 verdict {other:?}: {}", r.sql),
        }
    }

    assert!(
        hard.is_empty(),
        "regress 语料硬错位（本仓接受了 MySQL 26.10 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter()
            .map(|(s, f, m)| format!("  [{f}] {s}\n    -> MySQL: {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        msg_mismatch.is_empty(),
        "双拒绝错误消息未对齐 {} 条:\n{}",
        msg_mismatch.len(),
        msg_mismatch
            .iter()
            .map(|(s, my, om)| format!("  {s}\n    MySQL: {my}\n    ours: {om}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    println!(
        "my regress 对齐统计：total={}，双接受={}，双拒绝(raw syntax)={} [消息对齐 generic={} exact={} mismatch=0]，prepare-valid={}（本仓接受 {} / 缺口 {}），本仓缺口(真实世界未支持)={}，硬错位=0",
        rows.len(),
        both_accept,
        both_reject,
        msg_generic,
        msg_exact,
        prepare_valid_ok + prepare_valid_gap,
        prepare_valid_ok,
        prepare_valid_gap,
        gap
    );
    if !gap_by_file.is_empty() {
        println!("缺口按文件：{gap_by_file:?}");
    }
}
