//! MySQL oracle 对齐（对齐 PG `pg_oracle_align` 机制；dendro-parse 管 SQL 解析，
//! wire 归 dendro-gate）。
//!
//! oracle 快照 `tests/corpus/my_oracle.json` 由 `scripts/mysql-oracle.sh`
//! 生成（真实 MySQL 26.10.0 docker 服务器逐条分类 `my_compat.txt`，
//! committed；运行期/CI 无需 MySQL）。
//!
//! 分类（快照 verdict）：
//! - `syntax-error`：MySQL 解析/词法层拒绝——错误码 1064 ER_PARSE_ERROR /
//!   1065 ER_EMPTY_QUERY / 1149 ER_SYNTAX_ERROR；
//! - `prepare-valid`：`?` 占位符语句文本协议报 1064、但 SQL 级
//!   `PREPARE … FROM`（prepared 上下文）接受——语法有效；
//! - `exec-error`：语法有效、执行/语义层错误（其他 ERROR 码如 1146/1054）；
//! - `ok`：语法有效且执行成功。
//!
//! 对齐规则（错位 = 测试失败）：
//! - **本仓接受 ⇒ MySQL 语法接受**：接受 `syntax-error` 语句 = 硬错位；
//! - **MySQL 拒绝且本仓也拒绝 = 通过**（双拒绝）+ 错误消息对齐核对：
//!   MySQL 1064 通用模板（`You have an error in your SQL syntax…`）计
//!   `generic` 豁免；其余特定消息须被本仓 message 包含（不匹配 = 失败）；
//! - 本仓拒绝且 MySQL 语法有效 = 缺口规模统计。

use dendro_parse::dialect::my::parse;
use dendro_parse::ParseError;
use serde_json::Value;

struct Row {
    sql: String,
    verdict: String,
    message: String,
}

fn oracle_rows() -> Vec<Row> {
    let raw = include_str!("corpus/my_oracle.json");
    let v: Value = serde_json::from_str(raw)
        .expect("my_oracle.json 解析失败——先跑 scripts/mysql-oracle.sh");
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
fn ours_never_accepts_what_mysql_rejects() {
    let rows = oracle_rows();
    assert!(!rows.is_empty(), "my_oracle 快照为空——先跑 scripts/mysql-oracle.sh");

    let mut hard: Vec<(String, String)> = Vec::new();
    let mut both_reject = 0usize;
    let mut msg_generic = 0usize;
    let mut msg_exact = 0usize;
    let mut msg_mismatch: Vec<(String, String, String)> = Vec::new();
    let mut prepare_valid_ok = 0usize;
    let mut prepare_valid_gap = 0usize;
    let mut both_accept = 0usize;
    let mut gap = 0usize;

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
                    hard.push((r.sql.clone(), r.message.clone()));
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
                }
            }
            other => panic!("未知 oracle verdict {other:?}: {}", r.sql),
        }
    }

    assert!(
        hard.is_empty(),
        "MySQL oracle 零错位破坏（本仓接受了 MySQL 26.10 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter()
            .map(|(s, _m)| format!("  {s}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        msg_mismatch.is_empty(),
        "双拒绝错误消息未对齐 {} 条:\n{}",
        msg_mismatch.len(),
        msg_mismatch
            .iter()
            .map(|(s, pg, om)| format!("  {s}\n    MySQL: {pg}\n    ours: {om}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    println!(
        "my oracle 对齐统计：total={}，双接受={}，双拒绝={} [generic={} exact={} mismatch=0]，prepare-valid={}（本仓接受 {} / 缺口 {}），本仓缺口={}，硬错位=0",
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
}
