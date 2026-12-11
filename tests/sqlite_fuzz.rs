//! SQLite 解析/重建无 panic fuzz（std-only xorshift64，确定性种子）。
//!
//! 与 my/pg fuzz 同构：随机 token 串、随机字节（lossy UTF-8）、结构变异；
//! `parse`、Ok 树的 `unparse_batch`、重建文本的再次 `parse` 都不得 panic。
//! 目标不是“必须解析成功”，而是任何输入都不能崩溃。

use dendro_parse::slt::parse;
use dendro_parse::slt::unparse::unparse_batch;
use std::panic::{catch_unwind, AssertUnwindSafe};

const TOKENS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "AS", "DISTINCT", "ALL", "AND", "OR", "NOT", "IS", "NULL", "IN",
    "BETWEEN", "LIKE", "ESCAPE", "GLOB", "REGEXP", "MATCH", "ORDER", "BY", "ASC", "DESC", "LIMIT",
    "OFFSET", "GROUP", "HAVING", "WINDOW", "OVER", "PARTITION", "FILTER", "WITH", "RECURSIVE",
    "UNION", "INTERSECT", "EXCEPT", "CASE", "WHEN", "THEN", "ELSE", "END", "CAST", "COLLATE",
    "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "CROSS", "NATURAL", "OUTER", "ON", "USING",
    "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE", "TABLE", "INDEX", "VIEW",
    "TRIGGER", "TEMP", "IF", "EXISTS", "DROP", "ALTER", "ADD", "COLUMN", "PRIMARY", "KEY",
    "UNIQUE", "FOREIGN", "REFERENCES", "CHECK", "DEFAULT", "GENERATED", "ALWAYS", "STRICT",
    "WITHOUT", "ROWID", "PRAGMA", "ATTACH", "DETACH", "VACUUM", "BEGIN", "COMMIT", "ROLLBACK",
    "TRANSACTION", "INTEGER", "INT", "TEXT", "REAL", "BLOB", "NUMERIC", "BOOLEAN", "VARCHAR",
    "COUNT", "SUM", "MIN", "MAX", "AVG", "TOTAL", "GROUP_CONCAT", "JSON", "JSON_EACH", "TRUE",
    "FALSE", "CURRENT_TIMESTAMP", "a", "t1", "db", "col", "\"a b\"", "[x]", "`q`", "é", "x1",
    "0", "1", "42", "1.5", "1e3", "'x'", "''", "x'00ff'", "?", ":p", "@q", "$r",
    "(", ")", ",", "*", "+", "-", "/", "%", "||", "=", "==", "<>", "!=", "<", "<=", ">", ">=",
    "&", "|", "<<", ">>", "~", ";", "\t", "\n",
];

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

fn token_sql(rng: &mut Rng) -> String {
    let n = 1 + rng.below(24);
    let mut out = String::new();
    for i in 0..n {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(rng.pick(TOKENS));
    }
    out
}

fn random_bytes_sql(rng: &mut Rng) -> String {
    let n = rng.below(128);
    let bytes: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn mutate(rng: &mut Rng, sql: &str) -> String {
    let mut chars: Vec<char> = sql.chars().collect();
    let rounds = 1 + rng.below(3);
    for _ in 0..rounds {
        match rng.below(4) {
            0 if !chars.is_empty() => {
                let cut = rng.below(chars.len() + 1);
                chars.truncate(cut);
            }
            1 if !chars.is_empty() => {
                let start = rng.below(chars.len());
                let end = start + 1 + rng.below(chars.len() - start);
                chars.drain(start..end);
            }
            2 => {
                let at = rng.below(chars.len() + 1);
                let tok: Vec<char> = rng.pick(TOKENS).chars().collect();
                for (i, c) in tok.iter().enumerate() {
                    chars.insert(at + i, *c);
                }
            }
            _ if !chars.is_empty() => {
                let at = rng.below(chars.len());
                let c = chars[at];
                chars.insert(at, c);
            }
            _ => {}
        }
    }
    chars.into_iter().collect()
}

fn check_no_panic(sql: &str) {
    let parsed = catch_unwind(AssertUnwindSafe(|| parse(sql)));
    assert!(parsed.is_ok(), "slt::parse panicked for input {sql:?}");
    if let Ok(Ok(tree)) = parsed {
        let rendered = catch_unwind(AssertUnwindSafe(|| unparse_batch(&tree)));
        assert!(
            rendered.is_ok(),
            "slt unparse panicked for parsed input {sql:?}"
        );
        let text = rendered.unwrap();
        let reparsed = catch_unwind(AssertUnwindSafe(|| parse(&text)));
        assert!(
            reparsed.is_ok(),
            "slt::parse panicked on rebuilt text {text:?} (from {sql:?})"
        );
    }
}

#[test]
fn sqlite_parse_and_unparse_never_panic() {
    let mut rng = Rng::new(0xD1B5_4A32_D192_ED03);
    for i in 0..2000 {
        let base = if i % 10 == 0 {
            random_bytes_sql(&mut rng)
        } else {
            token_sql(&mut rng)
        };
        let sql = if i % 2 == 0 {
            mutate(&mut rng, &base)
        } else {
            base
        };
        check_no_panic(&sql);
    }
}

/// 语料中每条语句的截断前缀（半截 SQL）不得 panic；每 3 个 char 边界采样。
#[test]
fn sqlite_corpus_prefixes_never_panic() {
    let corpus = include_str!("corpus/sqlite_compat.txt");
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        for (idx, _) in sql.char_indices().step_by(3) {
            check_no_panic(&sql[..idx]);
        }
    }
}

#[test]
fn sqlite_supported_prefixes_never_panic() {
    let seeds = [
        "WITH RECURSIVE w(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM w WHERE x < 5) SELECT * FROM w",
        "SELECT count(*) FILTER (WHERE a > 1) OVER (PARTITION BY b ORDER BY c) FROM t",
        "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT GENERATED ALWAYS AS (upper(a)) STORED) STRICT",
        "SELECT * FROM t WHERE b IN (SELECT b FROM s WHERE c LIKE 'x%') ORDER BY a DESC LIMIT 3 OFFSET 1",
        "INSERT INTO t (a, b) VALUES (1, 'x') ON CONFLICT (a) DO UPDATE SET b = excluded.b",
    ];
    for sql in seeds {
        for (idx, _) in sql.char_indices().chain(std::iter::once((sql.len(), '\0'))) {
            check_no_panic(&sql[..idx]);
        }
    }
}
