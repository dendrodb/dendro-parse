//! PG 解析器无 panic fuzz（确定性、std-only，无新依赖）。
//!
//! 三类输入（总计 2000+ 次，固定种子）：
//! 1. token 字母表随机拼接（合法 UTF-8）；
//! 2. 任意随机字节 → `String::from_utf8_lossy`；
//! 3. 种子语句的 token 级变异（截断/重复/删除/插入）。
//!
//! 断言：`parse` 对任何输入不得 panic（`catch_unwind`）；任何 `Ok` 树
//! `unparse` 也不得 panic。**不要求解析成功**——本测试只守“无 panic”边界，
//! 语法错误必须走 `ParseError`（带位置），不得崩溃。

use dendro_parse::pg::ast::ParseTree;
use dendro_parse::pg::{parse, unparse};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// xorshift64（确定性、零依赖）。
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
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
}

/// 覆盖词法/语法边界的 token 字母表（含关键字、运算符、引号、注释开头、
/// 非 ASCII 标识符、未闭合引号等）。
const TOKENS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "GROUP", "BY", "HAVING", "ORDER", "LIMIT", "OFFSET", "UNION",
    "INTERSECT", "EXCEPT", "ALL", "DISTINCT", "ON", "AS", "JOIN", "INNER", "LEFT", "RIGHT",
    "FULL", "OUTER", "CROSS", "NATURAL", "USING", "LATERAL", "AND", "OR", "NOT", "IN",
    "BETWEEN", "SYMMETRIC", "LIKE", "ILIKE", "ESCAPE", "IS", "NULL", "TRUE", "FALSE", "INSERT",
    "INTO", "VALUES", "UPDATE", "SET", "DELETE", "RETURNING", "CREATE", "TABLE", "INDEX",
    "UNIQUE", "DROP", "ALTER", "ADD", "COLUMN", "WITH", "RECURSIVE", "MATERIALIZED", "CASE",
    "WHEN", "THEN", "ELSE", "END", "CAST", "ARRAY", "ANY", "SOME", "FILTER", "OVER", "WINDOW",
    "(", ")", ",", ";", ".", "*", "=", "<>", "!=", "<", "<=", ">", ">=", "+", "-", "/", "%",
    "^", "::", "=>", "1", "0", "-1", "1.5", "'x'", "''", "B'1'", "X'ff'", "a", "t", "_x",
    "\"a b\"", "\"select\"", "é", "\u{1F600}", "\"", "'", "--x", "/*", "*/", "$1", "?",
];

const SEEDS: &[&str] = &[
    "SELECT 1",
    "SELECT a, b FROM t WHERE c = 1",
    "SELECT * FROM t JOIN u ON t.a = u.a",
    "SELECT DISTINCT ON (a) a, b FROM t ORDER BY a DESC NULLS LAST LIMIT 5 OFFSET 2",
    "SELECT a IN (1, 2) AND b BETWEEN 1 AND 3 OR NOT c IS NULL",
    "SELECT count(*), sum(x) FROM t GROUP BY k HAVING count(*) > 2",
    "SELECT 1 UNION ALL SELECT 2 INTERSECT SELECT 3 ORDER BY 1",
    "WITH x AS (SELECT 1) SELECT * FROM x",
    "SELECT EXISTS (SELECT 1) AND a NOT IN (SELECT b FROM u)",
    "INSERT INTO t (a, b) VALUES (1, 'x'), (2, 'y') RETURNING a",
    "UPDATE t SET a = a + 1 WHERE b IS NULL RETURNING *",
    "DELETE FROM t WHERE a IN (1, 2) RETURNING a",
    "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT UNIQUE)",
    "CREATE UNIQUE INDEX i ON t (a ASC, b DESC NULLS LAST)",
    "ALTER TABLE t ADD COLUMN a INTEGER, DROP COLUMN b",
    "DROP TABLE IF EXISTS a, s.b CASCADE",
    "VALUES (1, 2), (3, 4)",
];

/// `parse` 不得 panic；成功时 `unparse` 也不得 panic。
fn exercise(sql: &str) -> Option<ParseTree> {
    if std::env::var_os("PG_FUZZ_TRACE").is_some() {
        eprintln!("TRACE {sql:?}");
    }
    let parsed = catch_unwind(AssertUnwindSafe(|| parse(sql)));
    let tree = match parsed {
        Ok(Ok(tree)) => tree,
        Ok(Err(_)) => return None,
        Err(_) => panic!("parse panicked on input: {sql:?}"),
    };
    let rendered = catch_unwind(AssertUnwindSafe(|| unparse(&tree)));
    match rendered {
        Ok(_) => Some(tree),
        Err(_) => panic!("unparse panicked on parsed input: {sql:?}"),
    }
}

fn token_soup(rng: &mut Rng) -> String {
    let n = 1 + rng.below(40);
    let mut out = String::new();
    for i in 0..n {
        if i > 0 {
            // 多数空格分隔；少数直接拼接以触发词法边界。
            if rng.below(4) != 0 {
                out.push(' ');
            }
        }
        out.push_str(TOKENS[rng.below(TOKENS.len())]);
    }
    out
}

fn random_bytes(rng: &mut Rng) -> String {
    let n = rng.below(256);
    let mut buf = Vec::with_capacity(n);
    for _ in 0..n {
        buf.push((rng.next_u64() & 0xFF) as u8);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn mutate_seed(rng: &mut Rng) -> String {
    let seed = SEEDS[rng.below(SEEDS.len())];
    let mut toks: Vec<String> = seed.split_whitespace().map(str::to_string).collect();
    match rng.below(4) {
        // 截断
        0 => {
            let keep = rng.below(toks.len() + 1);
            toks.truncate(keep);
        }
        // 重复一个 token
        1 => {
            let i = rng.below(toks.len());
            let dup = toks[i].clone();
            toks.insert(i, dup);
        }
        // 删除一个 token
        2 => {
            let i = rng.below(toks.len());
            toks.remove(i);
        }
        // 插入随机 token
        _ => {
            let i = rng.below(toks.len() + 1);
            toks.insert(i, TOKENS[rng.below(TOKENS.len())].to_string());
        }
    }
    toks.join(" ")
}

#[test]
fn pg_fuzz_parse_and_unparse_never_panic() {
    let mut rng = Rng::new(0xC0FF_EE00_1234_5678);
    let mut parsed_ok = 0usize;

    // 1) token 字母表随机拼接（900 次）。
    for _ in 0..900 {
        if exercise(&token_soup(&mut rng)).is_some() {
            parsed_ok += 1;
        }
    }
    // 2) 任意字节（600 次；lossy UTF-8）。
    for _ in 0..600 {
        if exercise(&random_bytes(&mut rng)).is_some() {
            parsed_ok += 1;
        }
    }
    // 3) 种子语句 token 变异（600 次）。
    for _ in 0..600 {
        if exercise(&mutate_seed(&mut rng)).is_some() {
            parsed_ok += 1;
        }
    }
    // 种子语句本身必须是 Ok 且 unparse 不 panic（守住 fuzz 基线）。
    for seed in SEEDS {
        assert!(
            exercise(seed).is_some(),
            "seeded valid statement must parse: {seed:?}"
        );
        parsed_ok += 1;
    }

    eprintln!("pg fuzz: iterations=2100 parsed_ok={parsed_ok}");
    assert!(parsed_ok > 0, "fuzz oracle never produced a parseable tree");
}

/// 语料中每条语句的截断前缀（半截 SQL）不得 panic；每 3 个 char 边界采样。
#[test]
fn pg_corpus_prefixes_never_panic() {
    let corpus = include_str!("corpus/pg_compat.txt");
    let mut checked = 0usize;
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        for (idx, _) in sql.char_indices().step_by(3) {
            exercise(&sql[..idx]);
            checked += 1;
        }
    }
    eprintln!("pg prefix fuzz: prefixes={checked}");
}
