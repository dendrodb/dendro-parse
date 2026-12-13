//! AST schema 契约 conformance（ARCH PA1）。
//!
//! 1) 版本号三方一致：`src/lib.rs` 的 `AST_SCHEMA_VERSION` 必须等于
//!    `docs/ADR-ast-schema-versioning.md` §2 矩阵的最新行——只改一头会在此失败。
//! 2) 三方言最小形状锚点：每个方言各解析一条代表性语句，断言 AST 根形态
//!    （防止「版本没动但根形状静默漂移」）。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;
use dendro_parse::AST_SCHEMA_VERSION;

/// 从 ADR §2 矩阵提取最新版本号（矩阵行形如 `| N | 日期 | 摘要 | 兼容性 |`）。
fn adr_latest_version() -> u32 {
    let doc = include_str!("../docs/ADR-ast-schema-versioning.md");
    let mut latest = 0u32;
    let mut in_matrix = false;
    for line in doc.lines() {
        if line.starts_with("| 版本 |") {
            in_matrix = true;
            continue;
        }
        if in_matrix {
            if let Some(rest) = line.strip_prefix("| ") {
                if let Some(num_end) = rest.find(' ') {
                    if let Ok(v) = rest[..num_end].parse::<u32>() {
                        latest = latest.max(v);
                        continue;
                    }
                }
            }
            if line.trim().is_empty() || (!line.starts_with('|') && !line.trim().is_empty()) {
                // 矩阵以第一个非表行结束
                if !line.starts_with('|') {
                    break;
                }
            }
        }
    }
    assert!(latest > 0, "ADR 版本矩阵解析失败：docs/ADR-ast-schema-versioning.md");
    latest
}

#[test]
fn version_matches_adr_matrix() {
    assert_eq!(
        AST_SCHEMA_VERSION,
        adr_latest_version(),
        "src/lib.rs 的 AST_SCHEMA_VERSION 与 ADR §2 版本矩阵不一致：变更必须同时更新两处（ARCH PA1 §4 流程）"
    );
}

#[test]
fn pg_statement_root_shape_anchor() {
    // 契约锚点：pg `SELECT 1` 的根为 RawStmt(SelectStmt)。
    let tree = pg_parse("SELECT 1").expect("pg select should parse");
    let root = &tree.stmts[0];
    assert!(
        matches!(root, dendro_parse::dialect::pg::ast::Node::RawStmt(_)),
        "pg 根形态漂移：期望 RawStmt"
    );
}

#[test]
fn my_statement_root_shape_anchor() {
    // 契约锚点：my `SELECT 1` 顶层 ParseTree 携带 ≥1 条 Statement。
    let tree = my_parse("SELECT 1").expect("my select should parse");
    assert!(
        !tree.stmts.is_empty(),
        "my 顶层 ParseTree 形态漂移：语句为空"
    );
}

#[test]
fn slt_statement_root_shape_anchor() {
    // 契约锚点：slt `SELECT 1;` 产出 Batch。
    let batch = slt::parse("SELECT 1;").expect("slt select should parse");
    assert!(
        !batch.stmts.is_empty(),
        "slt Batch 形态漂移：语句为空"
    );
}
