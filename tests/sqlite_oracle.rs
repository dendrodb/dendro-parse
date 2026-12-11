//! 差分审计：本解析器接受的语料语句必须是 SQLite 认可的语法。
//!
//! 只检查“误接受”（false accept）：把 `slt::parse` 成功的语句交给 Python
//! `sqlite3`，若报 syntax error/incomplete input/unrecognized token 即失败。
//! 无 python3+sqlite3 的环境跳过。

use std::io::Write;
use std::process::{Command, Stdio};

use dendro_parse::slt::parse;
use dendro_parse::slt::unparse::unparse_batch;

const PY: &str = r#"
import sqlite3, sys
db = sqlite3.connect(':memory:')
bad = []
total = 0
for line in open(sys.argv[1], encoding='utf-8'):
    sql = line.rstrip('\n')
    if not sql:
        continue
    total += 1
    try:
        db.execute(sql)
    except sqlite3.Error as e:
        low = str(e).lower()
        if 'syntax error' in low or 'incomplete input' in low or 'unrecognized token' in low:
            bad.append((sql, str(e)))
print(f"checked={total} syntax_bad={len(bad)}")
for sql, msg in bad[:10]:
    print("BAD:", sql[:120], "|", msg)
sys.exit(1 if bad else 0)
"#;

const PY_REJECT: &str = r#"
import sqlite3, sys
db = sqlite3.connect(':memory:')
accepted = []
total = 0
for line in open(sys.argv[1], encoding='utf-8'):
    sql = line.rstrip('\n')
    if not sql:
        continue
    total += 1
    try:
        db.execute(sql)
    except sqlite3.Error:
        continue
    accepted.append(sql)
print(f"checked={total} unexpectedly_accepted={len(accepted)}")
for sql in accepted[:10]:
    print("ACCEPTED:", sql[:120])
sys.exit(1 if accepted else 0)
"#;

fn have_python_sqlite() -> bool {
    Command::new("python3")
        .args(["-c", "import sqlite3"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[test]
fn accepted_corpus_is_sqlite_valid() {
    if !have_python_sqlite() {
        eprintln!("python3/sqlite3 not available; skipping oracle diff");
        return;
    }
    let corpus = include_str!("corpus/sqlite_compat.txt");
    let mut accepted = Vec::new();
    let mut rebuilt = Vec::new();
    let mut rejected = Vec::new();
    for line in corpus.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let sql = line.split("  # ").next().unwrap_or(line).trim();
        if let Ok(tree) = parse(sql) {
            accepted.push(sql);
            rebuilt.push(unparse_batch(&tree));
        } else {
            rejected.push(sql);
        }
    }

    let path = std::env::temp_dir().join(format!("slt-accepted-{}.txt", std::process::id()));
    {
        let mut f = std::fs::File::create(&path).expect("temp file");
        for sql in &accepted {
            writeln!(f, "{sql}").expect("write");
        }
    }
    let mut child = Command::new("python3")
        .args(["-c", PY, path.to_str().expect("utf8 path")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn python3");
    let out = child.wait_with_output().expect("python output");
    let _ = std::fs::remove_file(&path);
    assert!(
        out.status.success(),
        "SQLite rejected accepted statements:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!("{}", String::from_utf8_lossy(&out.stdout).trim());

    // 重建文本也必须被 SQLite 接受（验证 unparse 产物的语法有效性）。
    let path = std::env::temp_dir().join(format!("slt-rebuilt-{}.txt", std::process::id()));
    {
        let mut f = std::fs::File::create(&path).expect("temp file");
        for sql in &rebuilt {
            writeln!(f, "{sql}").expect("write");
        }
    }
    let out = Command::new("python3")
        .args(["-c", PY, path.to_str().expect("utf8 path")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("python3");
    let _ = std::fs::remove_file(&path);
    assert!(
        out.status.success(),
        "SQLite rejects rebuilt SQL:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!("rebuilt: {}", String::from_utf8_lossy(&out.stdout).trim());

    // 反向：本解析器拒绝的语句，SQLite 也必须是语法错误。
    let path = std::env::temp_dir().join(format!("slt-rejected-{}.txt", std::process::id()));
    {
        let mut f = std::fs::File::create(&path).expect("temp file");
        for sql in &rejected {
            writeln!(f, "{sql}").expect("write");
        }
    }
    let out = Command::new("python3")
        .args(["-c", PY_REJECT, path.to_str().expect("utf8 path")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("python3");
    let _ = std::fs::remove_file(&path);
    assert!(
        out.status.success(),
        "SQLite accepts statements we reject:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!("{}", String::from_utf8_lossy(&out.stdout).trim());
}
