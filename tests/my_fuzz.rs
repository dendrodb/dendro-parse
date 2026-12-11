//! MySQL 解析/重建无 panic fuzz（std-only xorshift64，确定性种子）。
//!
//! 目标不是“必须解析成功”，而是 **任何输入都不得 panic**：
//! - 随机 token 串（覆盖关键字/运算符/字面量/反引号/多字节标识符）；
//! - 随机字节串经 `from_utf8_lossy`（覆盖非法 UTF-8 边界）；
//! - 对随机串做截断/删除/复制/插入 token 的变异。
//!
//! 每轮在 `catch_unwind` 里跑 `my::parse`；Ok 树再在 `catch_unwind` 里跑
//! `my::unparse`，并把重建文本再喂回 `parse`（同样不得 panic）。
//! 2000 轮、单测内联、无外部依赖，毫秒级。

use dendro_parse::dialect::my::{parse, unparse};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// 词法/语法 token 字母表：关键字、标点、字面量片段、反引号与多字节标识符。
const TOKENS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "AS",
    "DISTINCT",
    "ALL",
    "AND",
    "OR",
    "NOT",
    "IS",
    "NULL",
    "IN",
    "BETWEEN",
    "LIKE",
    "ESCAPE",
    "ORDER",
    "BY",
    "ASC",
    "DESC",
    "LIMIT",
    "OFFSET",
    "GROUP",
    "HAVING",
    "WITH",
    "ROLLUP",
    "JOIN",
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "OUTER",
    "ON",
    "NATURAL",
    "USING",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "CAST",
    "CONVERT",
    "SIGNED",
    "UNSIGNED",
    "CHAR",
    "DATE",
    "TIME",
    "TIMESTAMP",
    "DECIMAL",
    "INSERT",
    "INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE",
    "CREATE",
    "TABLE",
    "INDEX",
    "DROP",
    "ALTER",
    "ADD",
    "COLUMN",
    "PRIMARY",
    "KEY",
    "UNIQUE",
    "ENGINE",
    "INT",
    "VARCHAR",
    "TEXT",
    "COUNT",
    "SUM",
    "MIN",
    "MAX",
    "AVG",
    "TRUE",
    "FALSE",
    "a",
    "t1",
    "db",
    "col",
    "`a b`",
    "`select`",
    "é",
    "$x",
    "_y",
    "0",
    "1",
    "42",
    "1.5",
    "1e3",
    "'x'",
    "''",
    "'a\\'b'",
    "(",
    ")",
    ",",
    "*",
    "+",
    "-",
    "/",
    "%",
    "=",
    "<>",
    "<",
    "<=",
    ">",
    ">=",
    "<=>",
    "!",
    "~",
    ";",
    "\\",
    "\t",
    "\n",
];

/// xorshift64：极小、无依赖、可复现。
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

/// 对输入做 1–3 次结构变异（按 `char` 边界操作，保持 UTF-8 合法）。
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
    assert!(parsed.is_ok(), "my::parse panicked for input {sql:?}");
    if let Ok(Ok(tree)) = parsed {
        let rendered = catch_unwind(AssertUnwindSafe(|| unparse(&tree)));
        assert!(
            rendered.is_ok(),
            "my::unparse panicked for parsed input {sql:?}"
        );
        let text = rendered.unwrap();
        let reparsed = catch_unwind(AssertUnwindSafe(|| parse(&text)));
        assert!(
            reparsed.is_ok(),
            "my::parse panicked on rebuilt text {text:?} (from {sql:?})"
        );
    }
}

#[test]
fn my_parse_and_unparse_never_panic() {
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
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

/// 固定样本：截断在任意 char 边界的 supported 语句（穷举前缀），确保
/// “半截 SQL” 不会进入 panic 路径。
#[test]
fn my_supported_prefixes_never_panic() {
    let seeds = [
        "SELECT CASE WHEN a = 1 THEN CAST(b AS SIGNED) ELSE DATE '2020-01-01' END FROM t1 LEFT JOIN t2 ON t1.a = t2.a WHERE a BETWEEN 1 AND 2 ORDER BY a DESC LIMIT 1, 2",
        "INSERT INTO t (a, b) SELECT a, f(b) FROM s WHERE b LIKE 'x%' ESCAPE '!'",
        "CREATE TABLE t (a INT NOT NULL, b VARCHAR(10) DEFAULT 'x', PRIMARY KEY (a)) ENGINE = InnoDB",
        "SELECT 1 UNION ALL (SELECT 2 INTERSECT SELECT 3) ORDER BY 1 LIMIT 5",
    ];
    for sql in seeds {
        for (idx, _) in sql.char_indices().chain(std::iter::once((sql.len(), '\0'))) {
            check_no_panic(&sql[..idx]);
        }
    }
}

/// 语料中每条语句的截断前缀（半截 SQL）不得 panic；每 3 个 char 边界采样。
#[test]
fn my_corpus_prefixes_never_panic() {
    let corpus = include_str!("corpus/my_compat.txt");
    let mut checked = 0usize;
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        for (idx, _) in sql.char_indices().step_by(3) {
            check_no_panic(&sql[..idx]);
            checked += 1;
        }
    }
    eprintln!("my prefix fuzz: prefixes={checked}");
}
