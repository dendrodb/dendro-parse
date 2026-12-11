//! PG 兼容语料 e2e（PP10b 已支持面）：SQL → pgAST → canonical SQL → 再解析。
//!
//! 判定（与 `tests/roundtrip.rs::sqlite_compat_corpus_rebuilds` 同口径）：
//! - 可解析行：`parse` → `unparse` → `parse`，要求第二棵 AST 与第一棵
//!   **完全同构**（`ParseTree: PartialEq`，含字节位置），且第二次 `unparse`
//!   与第一次逐字节相同（不动点）；
//! - 解析失败/重建失败/漂移行进入 **gap 快照**
//!   （`corpus/pg_compat.gaps`，格式 `kind\tSQL[\tmessage]`），必须与快照
//!   **完全一致**（新漂移 = 测试失败；有意变更后 `UPDATE_GAPS=1` 重生成）。
//!
//! 语料行写作 **canonical unparse 文本**：AST 相等包含 `location` 字节偏移，
//! 非 canonical 输入（多余空格/括号、可省略关键字等）会因位置不同而漂移。
//! 未支持语法（`SIMILAR TO`/`IS DISTINCT`/高级函数与类型/`LATERAL`/
//! 递归 CTE/高级 DDL 等）保留在语料中，预期落入 gaps；gaps 中的行不得
//! 计入“已支持”声明。

use dendro_parse::pg::{parse, unparse};
use std::collections::HashSet;

#[test]
fn pg_compat_corpus_rebuilds() {
    let corpus = include_str!("corpus/pg_compat.txt");
    let mut total = 0usize;
    let mut checked = 0usize;
    let mut gaps: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        total += 1;
        assert!(seen.insert(sql), "duplicate corpus statement: {sql}");

        let parsed = std::panic::catch_unwind(|| parse(sql));
        let first = match parsed {
            Ok(Ok(tree)) => tree,
            Ok(Err(e)) => {
                gaps.push(format!("parse\t{sql}\t{e}"));
                continue;
            }
            Err(_) => {
                gaps.push(format!("panic\t{sql}"));
                continue;
            }
        };

        let sql1 = unparse(&first);
        if sql1.contains("/* unsupported") {
            gaps.push(format!("unparse-unsupported\t{sql}"));
            continue;
        }

        let reparsed = std::panic::catch_unwind(|| parse(&sql1));
        let second = match reparsed {
            Ok(Ok(tree)) => tree,
            Ok(Err(e)) => {
                gaps.push(format!("reparse\t{sql}\t{e}"));
                continue;
            }
            Err(_) => {
                gaps.push(format!("reparse-panic\t{sql}"));
                continue;
            }
        };
        if second != first {
            gaps.push(format!("ast-drift\t{sql}"));
            continue;
        }
        if unparse(&second) != sql1 {
            gaps.push(format!("not-idempotent\t{sql}"));
            continue;
        }
        checked += 1;
    }
    gaps.sort();
    gaps.dedup();
    if std::env::var_os("UPDATE_GAPS").is_some() {
        std::fs::write("tests/corpus/pg_compat.gaps", gaps.join("\n") + "\n").unwrap();
    }
    let snapshot: Vec<String> = include_str!("corpus/pg_compat.gaps")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    eprintln!(
        "pg compat: statements={total} checked={checked} gaps={} (snapshot={})",
        gaps.len(),
        snapshot.len()
    );
    assert!(
        total >= 250,
        "corpus too small: statements={total} (want >=250)"
    );
    assert!(
        checked >= 300,
        "supported corpus regressed: checked={checked} (want >=300)"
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
