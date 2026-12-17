//! Batch emitter for direct-dialect oracle checks (SQLite / SLT(Duck)).
//!
//! Usage: emit_oracle_sql <duckdb|sqlite> <queries.json> [out.json]
//! Reads a JSON array of SQL strings (or objects with `"sql"`) and emits a
//! JSON array of `{ "sql", "emitted", "error" }` via the direct parse API.

use dendro_parse::duckdb::{emit_sql as emit_duckdb, parse_duckdb_to_ssa, DialectProfile};
use dendro_parse::sqlite::{emit_sql as emit_sqlite, parse_sqlite_to_ssa};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: emit_oracle_sql <duckdb|sqlite> <queries.json> [out.json]");
        std::process::exit(2);
    }
    if !matches!(args[0].as_str(), "duckdb" | "sqlite") {
        eprintln!("unknown direct dialect `{}`", args[0]);
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&args[1]).expect("read queries");
    let data: serde_json::Value = serde_json::from_str(&text).expect("json");
    let objects = data.as_array().expect("array");
    let mut out = Vec::new();
    for item in objects {
        let sql = item
            .get("sql")
            .and_then(|v| v.as_str())
            .or_else(|| item.as_str())
            .expect("query string");
        let result: Result<String, String> = if args[0] == "duckdb" {
            parse_duckdb_to_ssa(sql)
                .and_then(|(module, root)| emit_duckdb(&module, root, DialectProfile::DuckDb))
        } else {
            parse_sqlite_to_ssa(sql).and_then(|(module, root)| emit_sqlite(&module, root))
        };
        let row = match result {
            Ok(emitted) => serde_json::json!({
                "sql": sql,
                "emitted": emitted,
                "error": serde_json::Value::Null,
            }),
            Err(error) => serde_json::json!({
                "sql": sql,
                "emitted": serde_json::Value::Null,
                "error": error,
            }),
        };
        out.push(row);
    }
    let rendered = serde_json::to_string_pretty(&serde_json::Value::Array(out)).unwrap();
    if let Some(path) = args.get(2) {
        std::fs::write(path, rendered).unwrap();
    } else {
        println!("{rendered}");
    }
}
