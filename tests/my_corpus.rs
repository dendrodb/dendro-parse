//! MySQL 兼容语料 e2e：SQL → `my::parse` AST → canonical `my::unparse` →
//! 再解析，要求 **AST（含字节 offset）逐字段相等** 且二次 unparse 逐字节
//! 不动点。语料只收 canonical 拼写（`my_compat.txt`），因此重建文本必须与
//! 输入一致；未支持/拒绝族集中在文末进入 gap 快照（`my_compat.gaps`）。
//!
//! 快照纪律（与 `tests/roundtrip.rs::sqlite_compat_corpus_rebuilds` 一致）：
//! 新 gap / 已修复 gap 都会让测试失败；确认是有意变更后
//! `UPDATE_GAPS=1 cargo test -p dendro-parse --test my_corpus` 重生成。
//!
//! 语料行可带 `  # <来源>` 尾注（e2e 只取 `  # ` 之前的 SQL）。

use dendro_parse::dialect::my::{parse, unparse};
use std::collections::HashSet;

/// gap 消息落盘时压平制表/换行，保证“一行一个 gap”快照可逐行比较。
fn flat(s: &str) -> String {
    s.replace('\t', " ").replace('\n', " ").replace('\r', " ")
}

#[test]
fn my_compat_corpus_roundtrips() {
    let corpus = include_str!("corpus/my_compat.txt");

    // 先收集 SQL 行：断言规模与去重（语料按“DISTINCT statement”维护）。
    let mut sqls: Vec<&str> = Vec::new();
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        sqls.push(sql);
    }
    let distinct: HashSet<&str> = sqls.iter().copied().collect();
    assert_eq!(
        distinct.len(),
        sqls.len(),
        "corpus has duplicate statements ({} lines, {} distinct)",
        sqls.len(),
        distinct.len()
    );
    assert!(
        distinct.len() >= 250,
        "corpus too small: {} distinct statements",
        distinct.len()
    );

    let mut checked = 0usize;
    let mut gaps: Vec<String> = Vec::new();
    for sql in sqls {
        let parsed = std::panic::catch_unwind(|| parse(sql));
        let b1 = match parsed {
            Ok(Ok(b)) => b,
            Ok(Err(e)) => {
                gaps.push(format!("parse\t{sql}\t{}", flat(&e.to_string())));
                continue;
            }
            Err(_) => {
                gaps.push(format!("panic\t{sql}"));
                continue;
            }
        };
        let sql2 = unparse(&b1);
        if sql2.contains("/* unsupported") || sql2.contains("/*?*/") {
            gaps.push(format!("unparse-unsupported\t{sql}"));
            continue;
        }
        if sql2 != sql {
            // 语料只收 canonical 拼写；不一致说明语料或 unparse 漂移。
            gaps.push(format!("not-canonical\t{sql}\t{sql2}"));
            continue;
        }
        let re = std::panic::catch_unwind(|| parse(&sql2));
        let b2 = match re {
            Ok(Ok(b)) => b,
            Ok(Err(e)) => {
                gaps.push(format!("reparse\t{sql}\t{}", flat(&e.to_string())));
                continue;
            }
            Err(_) => {
                gaps.push(format!("reparse-panic\t{sql}"));
                continue;
            }
        };
        if b1 != b2 {
            gaps.push(format!("ast-drift\t{sql}"));
            continue;
        }
        let sql3 = unparse(&b2);
        if sql3 != sql2 {
            gaps.push(format!("not-idempotent\t{sql}\t{sql3}"));
            continue;
        }
        checked += 1;
    }
    gaps.sort();
    gaps.dedup();
    if std::env::var_os("UPDATE_GAPS").is_some() {
        std::fs::write("tests/corpus/my_compat.gaps", gaps.join("\n") + "\n").unwrap();
    }
    let snapshot: Vec<String> = include_str!("corpus/my_compat.gaps")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    eprintln!(
        "my compat: distinct={} checked={checked} gaps={} (snapshot={})",
        distinct.len(),
        gaps.len(),
        snapshot.len()
    );
    assert!(
        checked >= 250,
        "supported corpus regressed: checked={checked} (gaps={})",
        gaps.len()
    );
    assert_eq!(
        gaps.len(),
        snapshot.len(),
        "gap set changed; review and UPDATE_GAPS=1 if intentional"
    );
    for (g, s) in gaps.iter().zip(snapshot.iter()) {
        assert_eq!(g, s, "gap drift (review UPDATE_GAPS=1)");
    }
}
