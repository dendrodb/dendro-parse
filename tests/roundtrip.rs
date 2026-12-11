//! round-trip 不动点（P0 验收）：AST → 文本 → 再解析 → 同构。
//!
//! unparse 从 sltAST 的强类型形状重建 SQL 文本（token 间以空格分隔），再解析
//! 后比较紧凑渲染。覆盖 SELECT/DML/DDL/表达式族代表性形状；未支持面（vtab）
//! 不参与本测试（以 Unsupported 报错记账）。

use dendro_parse::slt::parse;
use dendro_parse::slt::unparse::unparse_batch as batch_to_sql;

#[test]
fn roundtrip_fixed_point() {
    // 代表性形状（覆盖 DDL/DML/SELECT/表达式族）；每条先解析，unparse，再解析，
    // 比较两次 AST 的紧凑渲染同构。
    let cases = [
        "SELECT 1",
        "SELECT a, b.c FROM t WHERE x > 1",
        "SELECT * FROM a JOIN b ON a.x = b.y LEFT JOIN c ON c.q = b.q",
        "SELECT count(*) FROM t GROUP BY k HAVING count(*) > 2 ORDER BY k DESC LIMIT 5 OFFSET 2",
        "SELECT DISTINCT x FROM t",
        "WITH w AS (SELECT 1 AS v) SELECT * FROM w",
        "WITH RECURSIVE w(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM w WHERE x < 5) SELECT * FROM w",
        "INSERT INTO t VALUES (1, 'a')",
        "INSERT INTO t (a, b) SELECT a, b FROM s",
        "INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING",
        "UPDATE t SET v = 2 WHERE id = 1",
        "DELETE FROM t WHERE id = 1",
        "SELECT x BETWEEN 1 AND 9",
        "SELECT x NOT BETWEEN 1 AND 9",
        "SELECT a LIKE b ESCAPE c",
        "SELECT a NOT GLOB b",
        "SELECT CASE WHEN a > 1 THEN 'x' ELSE 'y' END",
        "SELECT CAST(v AS INTEGER)",
        "SELECT v COLLATE NOCASE",
        "SELECT x IN (1, 2, 3)",
        "SELECT (a, b)",
        "SELECT -x, +y, ~z, NOT w",
        "SELECT x ISNULL, y NOTNULL",
        "SELECT a || b, c & d, e % f",
        "SELECT EXISTS (SELECT 1 FROM t)",
        "SELECT * FROM t WHERE a = 1 OR b = 2 AND c = 3",
        "SELECT sum(v) OVER (PARTITION BY k ORDER BY s ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM wt",
        "SELECT * FROM t INDEXED BY i",
        "SELECT 1 UNION ALL SELECT 2 INTERSECT SELECT 3",
        "SELECT x FROM t ORDER BY x ASC NULLS FIRST",
        "SELECT * FROM t LIMIT 3 OFFSET 1",
        // --- upsert / OR 冲突子句 / RETURNING ---
        "INSERT OR REPLACE INTO t (a, b) VALUES (1, 2) ON CONFLICT(a) DO UPDATE SET b = excluded.b WHERE b IS NULL RETURNING a, b",
        "INSERT INTO t (a, b) VALUES (1, 2) ON CONFLICT(a) DO UPDATE SET b = 3 ON CONFLICT DO UPDATE SET c = 4",
        "UPDATE OR IGNORE main.t AS x SET a = 1, b = 2 WHERE x.a > 0 RETURNING a, b",
        "DELETE FROM main.t WHERE a = 1 RETURNING a",
        // --- CTE in DML ---
        "WITH c AS (SELECT 1 AS v) INSERT INTO t SELECT v FROM c",
        "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c WHERE x < 5) UPDATE t SET a = x WHERE a IN (SELECT x FROM c)",
        "WITH c AS (SELECT 1 AS v) DELETE FROM t WHERE a IN (SELECT v FROM c) RETURNING a",
        // --- CREATE TABLE 约束族 ---
        "CREATE TABLE t (a INTEGER PRIMARY KEY AUTOINCREMENT, b TEXT NOT NULL DEFAULT 'x', c UNIQUE ON CONFLICT IGNORE, d CHECK (d > 0), e REFERENCES p(id) ON DELETE CASCADE ON UPDATE SET NULL, CONSTRAINT u UNIQUE (a, b)) WITHOUT ROWID, STRICT",
        "CREATE TABLE IF NOT EXISTS t (a INT DEFAULT (1 + 2), b INT COLLATE BINARY, PRIMARY KEY (a, b) ON CONFLICT REPLACE)",
        "CREATE TABLE t (a INTEGER, b INTEGER GENERATED ALWAYS AS (a * 2) STORED, c INTEGER AS (a + 1) VIRTUAL)",
        // --- CREATE INDEX / VIEW ---
        "CREATE UNIQUE INDEX IF NOT EXISTS main.i ON t (a COLLATE NOCASE DESC, b + 1) WHERE a > 0",
        "CREATE VIEW IF NOT EXISTS main.v (a, b) AS SELECT 1, 2",
        // --- 表达式优先级/括号 ---
        "SELECT (a + b) * c, (a << 1) << 2, NOT (a AND b), (a + b) IS NULL, a NOT BETWEEN 1 AND 2",
        "SELECT (1 + 1) * 2, (2 << 1) << (1 << 1), (1 + '1') * (1 + 1) - (5 / 5)",
        // --- 连接 / USING / NATURAL ---
        "SELECT * FROM a NATURAL JOIN b JOIN c USING (id)",
        // --- VALUES / 复合 / 表值函数 ---
        "SELECT * FROM (VALUES (1), (2)) UNION ALL SELECT 3",
        "INSERT INTO t SELECT * FROM s UNION ALL VALUES (1), (2)",
        "SELECT * FROM generate_series(1, 3)",
    ];
    for sql in cases {
        let b1 = parse(sql).unwrap_or_else(|e| panic!("解析失败 {sql}: {e}"));
        let sql2 = batch_to_sql(&b1);
        let b2 = parse(&sql2).unwrap_or_else(|e| panic!("再解析失败 {sql} => {sql2}: {e}"));
        let r1 = b1.render_compact();
        let r2 = b2.render_compact();
        assert_eq!(r1, r2, "round-trip 不同构\n原始: {sql}\n重建: {sql2}\n  a: {r1}\n  b: {r2}");
    }
}

/// SQLite 兼容语料 e2e（turso）：SQL → sltAST → SQL rebuild → 再解析。
///
/// 判定：
/// - 可解析且 rebuild 不含占位符 → 要求 AST 紧凑渲染同构 + rebuild 文本不动点；
/// - 解析/重建不支持的形状进入 **gap 快照**（`corpus/sqlite_compat.gaps`），
///   必须与快照**完全一致**（新漂移=测试失败；修复后需 `UPDATE_GAPS=1` 重生成）。
///
/// 说明：这是**语义/结构级**原样还原（AST 紧凑渲染 + 不动点）；规范渲染器不承诺
/// 文本逐字节等于输入（空白/引号风格归一化）。
#[test]
fn sqlite_compat_corpus_rebuilds() {
    let corpus = include_str!("corpus/sqlite_compat.txt");
    let mut checked = 0usize;
    let mut gaps: Vec<String> = Vec::new();
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        let parsed = std::panic::catch_unwind(|| parse(sql));
        let b1 = match parsed {
            Ok(Ok(b)) => b,
            Ok(Err(e)) => {
                gaps.push(format!("parse\t{sql}\t{e}"));
                continue;
            }
            Err(_) => {
                gaps.push(format!("panic\t{sql}"));
                continue;
            }
        };
        let sql2 = batch_to_sql(&b1);
        if sql2.contains("/*unparsed*/") || sql2.contains("/*?*/") {
            gaps.push(format!("rebuild-unsupported\t{sql}"));
            continue;
        }
        let re = std::panic::catch_unwind(|| parse(&sql2));
        let b2 = match re {
            Ok(Ok(b)) => b,
            Ok(Err(e)) => {
                gaps.push(format!("reparse\t{sql}\t{e}"));
                continue;
            }
            Err(_) => {
                gaps.push(format!("reparse-panic\t{sql}"));
                continue;
            }
        };
        if b1.render_compact() != b2.render_compact() {
            gaps.push(format!("ast-drift\t{sql}"));
            continue;
        }
        if batch_to_sql(&b2) != sql2 {
            gaps.push(format!("not-idempotent\t{sql}"));
            continue;
        }
        checked += 1;
    }
    gaps.sort();
    gaps.dedup();
    if std::env::var_os("UPDATE_GAPS").is_some() {
        std::fs::write("tests/corpus/sqlite_compat.gaps", gaps.join("\n") + "\n").unwrap();
    }
    let snapshot: Vec<String> = include_str!("corpus/sqlite_compat.gaps")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    eprintln!(
        "sqlite compat: checked={checked} gaps={} (snapshot={})",
        gaps.len(),
        snapshot.len()
    );
    assert!(checked >= 2250, "supported corpus regressed: checked={checked}");
    assert!(
        gaps.len() <= 10,
        "too many corpus gaps ({}), supported surface regressed",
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
