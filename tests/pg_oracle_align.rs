//! PG oracle 对齐（TODO PP2 验收：CI 分类基线与 oracle 零错位）。
//!
//! oracle 快照 `tests/corpus/pg_oracle.json` 由 `scripts/pg-oracle.sh`
//! 生成（真实 PostgreSQL 16.11 逐条分类，committed；运行期不需要 PG）。
//!
//! 对齐规则（错位 = 测试失败）：
//! - **本仓接受 ⇒ PG 语法接受**：接受了 PG 报 syntax error 的语句 =
//!   硬错位（canonical 形态越出了 PG 语法），逐条列出；
//! - 本仓拒绝 ⇒ 必须已在 `pg_compat.gaps` 声明（该性质由 `pg_corpus`
//!   的 gap 快照一致性保证，此处打印规模汇总：语法缺口 vs 执行层差异）。

use dendro_parse::pg::parse;
use serde_json::Value;

fn oracle_rows() -> Vec<(String, String)> {
    let raw = include_str!("corpus/pg_oracle.json");
    let v: Value = serde_json::from_str(raw).expect("pg_oracle.json 解析失败——先跑 scripts/pg-oracle.sh");
    v["statements"]
        .as_array()
        .expect("statements 数组")
        .iter()
        .map(|r| {
            (
                r["sql"].as_str().unwrap_or("").to_string(),
                r["verdict"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

#[test]
fn ours_never_accepts_what_pg16_rejects() {
    let rows = oracle_rows();
    assert!(!rows.is_empty(), "oracle 快照为空——先跑 scripts/pg-oracle.sh");

    let mut misaligned: Vec<(String, String)> = Vec::new();
    let mut ok_ours = 0usize;
    let mut syntax_gap = 0usize;
    let mut exec_gap = 0usize;
    let mut ours_reject_pg_reject = 0usize;

    for (sql, verdict) in &rows {
        let ours_ok = match std::panic::catch_unwind(|| parse(sql)) {
            Ok(Ok(_)) => true,
            Ok(Err(_)) => false,
            Err(_) => false, // panic 视为拒绝（pg_corpus 会把 panic 记入 gaps）
        };
        match verdict.as_str() {
            "syntax-error" => {
                if ours_ok {
                    misaligned.push((sql.clone(), "PG syntax-error but ours accepts".into()));
                } else {
                    ours_reject_pg_reject += 1;
                }
            }
            "ok" => {
                ok_ours += 1;
                if ours_ok {
                    ok_ours += 0; // 双接受，正常
                }
            }
            "exec-error" => {
                if ours_ok {
                    // 语法缺口（PG 语法接受、本仓未支持）——允许，计入缺口规模
                    syntax_gap += 1;
                } else {
                    // PG 执行错 + 本仓也拒绝（如语义越界语句）——统计口径归缺口
                    exec_gap += 1;
                }
            }
            other => panic!("未知 oracle verdict {other:?}: {sql}"),
        }
        let _ = &mut ok_ours;
    }

    // 硬错位必须为零
    assert!(
        misaligned.is_empty(),
        "oracle 零错位破坏（本仓接受了 PG 16 语法拒绝的语句）{} 条:\n{}",
        misaligned.len(),
        misaligned.iter().map(|(s, w)| format!("  {s}\n    -> {w}")).collect::<Vec<_>>().join("\n")
    );

    println!(
        "oracle 对齐统计：total={}，PG ok 语句中本仓缺口（syntax_gap={syntax_gap}, exec_gap={exec_gap}），双拒绝={ours_reject_pg_reject}",
        rows.len()
    );
}
