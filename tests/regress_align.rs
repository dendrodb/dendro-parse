//! PG 官方 regress 语句抽样对齐（PP2+ 兼容性加压）。
//!
//! 快照 `tests/corpus/pg_regress_sample.json` 由 `scripts/regress-sample.sh`
//! 生成（PG 16.11 对 9 个真实回归文件逐条分类，committed；CI 无需 PG）。
//! 判定口径与 `pg_oracle_align` 一致：
//! - **本仓接受 ⇒ PG 语法必须接受**（硬错位 = 0，逐条列出）；
//! - 本仓拒绝 = 缺口规模统计（真实世界语法面中未支持比例）。

use dendro_parse::pg::parse;
use serde_json::Value;

fn rows() -> Vec<(String, String, String)> {
    let raw = include_str!("corpus/pg_regress_sample.json");
    let v: Value = serde_json::from_str(raw).expect("pg_regress_sample.json 解析失败——先跑 scripts/regress-sample.sh");
    v["statements"]
        .as_array()
        .expect("statements 数组")
        .iter()
        .map(|r| {
            (
                r["sql"].as_str().unwrap_or("").to_string(),
                r["file"].as_str().unwrap_or("").to_string(),
                r["verdict"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

#[test]
fn ours_never_accepts_what_pg16_rejects_on_regress_corpus() {
    let rows = rows();
    assert!(!rows.is_empty(), "快照为空——先跑 scripts/regress-sample.sh");

    let mut hard: Vec<(String, String)> = Vec::new();
    let mut coverage_gap = 0usize;
    let mut both = 0usize;
    let mut ok_both = 0usize;

    for (sql, file, verdict) in &rows {
        let ours_ok = matches!(
            std::panic::catch_unwind(|| parse(sql)),
            Ok(Ok(_))
        );
        match verdict.as_str() {
            "syntax-error" => {
                if ours_ok {
                    hard.push((sql.clone(), file.clone()));
                } else {
                    both += 1;
                }
            }
            "ok" => {
                if ours_ok {
                    ok_both += 1;
                } else {
                    coverage_gap += 1;
                }
            }
            "exec-error" => {
                if ours_ok {
                    ok_both += 0; // 语法有效且本仓接受（执行层在语义层）
                } else {
                    coverage_gap += 1;
                }
            }
            other => panic!("未知 verdict {other:?}"),
        }
    }

    assert!(
        hard.is_empty(),
        "regress 语料硬错位（本仓接受了 PG 16 语法拒绝的语句）{} 条:\n{}",
        hard.len(),
        hard.iter().map(|(s, f)| format!("  [{f}] {s}")).collect::<Vec<_>>().join("\n")
    );

    println!(
        "regress 对齐统计：total={}，双接受={}，本仓缺口（真实世界未支持）={}，双拒绝={}",
        rows.len(),
        ok_both,
        coverage_gap,
        both
    );
}
