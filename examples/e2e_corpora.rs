//! Full-dataset Stage-1 e2e gate (direct dialects: PG/MySQL/SQLite/SLT(Duck)).
//!
//! Usage:
//!   cargo run --offline --example e2e_corpora -- <pg|mysql|sqlite|duckdb> \
//!       <byte2byte|structural|result> <corpus.json> [report.json]
//!
//! Each row is classified:
//! - `supported`: emit + reparse/re-lower produces equal IR ignoring spans; for
//!   `byte2byte` additionally emitted SQL equals the original bytes;
//! - `explicit_unsupported`: lowering/emission failed explicitly;
//! - `parse_error`: parser rejected the input;
//! - `silent_loss`: byte mismatch / reparse failure / IR mismatch (must be 0).

use dendro_ir::channel::Dialect;
use dendro_ir::Module;
use dendro_parse::restore::{parse_ir, E2eStrategy};

fn without_spans(module: &Module) -> Module {
    let mut copy = module.clone();
    for op in &mut copy.ops {
        op.span = None;
    }
    copy
}

struct Counts {
    total: usize,
    supported: usize,
    emitted: usize,
    explicit_unsupported: usize,
    parse_error: usize,
    silent_loss: usize,
    samples: Vec<(String, String)>,
}

impl Counts {
    fn new() -> Self {
        Self {
            total: 0,
            supported: 0,
            emitted: 0,
            explicit_unsupported: 0,
            parse_error: 0,
            silent_loss: 0,
            samples: Vec::new(),
        }
    }
    fn sample(&mut self, sql: &str, detail: &str) {
        if self.samples.len() < 50 {
            self.samples.push((sql.to_string(), detail.to_string()));
        }
    }
}

fn is_parse_error(message: &str) -> bool {
    message.starts_with("PG parse error")
        || message.starts_with("MySQL parse error")
        || message.starts_with("SQLite parse error")
        || message.starts_with("DuckDB parse error")
}

fn run_row(dialect: Dialect, strategy: E2eStrategy, sql: &str, counts: &mut Counts) {
    counts.total += 1;
    let parsed = match parse_ir(sql, dialect, strategy) {
        Ok(parsed) => parsed,
        Err(error) => {
            if is_parse_error(&error) {
                counts.parse_error += 1;
            } else {
                counts.explicit_unsupported += 1;
            }
            return;
        }
    };
    let emitted = match if strategy == E2eStrategy::Byte2Byte {
        parsed.emit_exact()
    } else {
        parsed.emit_canonical()
    } {
        Ok(sql) => sql,
        Err(error) => {
            counts.explicit_unsupported += 1;
            counts.sample(sql, &format!("emit failed: {error}"));
            return;
        }
    };
    counts.emitted += 1;
    if strategy == E2eStrategy::Byte2Byte && emitted != sql {
        counts.silent_loss += 1;
        counts.sample(sql, &format!("byte2byte mismatch; emitted: {emitted}"));
        return;
    }
    let reparsed = match parse_ir(&emitted, dialect, strategy) {
        Ok(parsed) => parsed,
        Err(error) => {
            counts.silent_loss += 1;
            counts.sample(sql, &format!("reparse failed: {error}; emitted: {emitted}"));
            return;
        }
    };
    if without_spans(&parsed.module) == without_spans(&reparsed.module) {
        counts.supported += 1;
    } else {
        counts.silent_loss += 1;
        counts.sample(sql, &format!("IR mismatch; emitted: {emitted}"));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: e2e_corpora <pg|mysql|sqlite|duckdb> <byte2byte|structural|result> <corpus> [report.json]");
        std::process::exit(2);
    }
    let dialect = match args[0].as_str() {
        "pg" => Dialect::Pg,
        "mysql" => Dialect::Mysql,
        "sqlite" => Dialect::Sqlite,
        "duckdb" => Dialect::Duckdb,
        other => {
            eprintln!("unknown dialect `{other}`");
            std::process::exit(2);
        }
    };
    let strategy = E2eStrategy::parse(&args[1]).unwrap_or_else(|| {
        eprintln!("unknown strategy `{}`", args[1]);
        std::process::exit(2);
    });
    let text = std::fs::read_to_string(&args[2])
        .unwrap_or_else(|e| panic!("read {}: {e}", args[2]));
    let sqls: Vec<String> = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(data) => {
            let rows: Vec<serde_json::Value> = if let Some(statements) = data.get("statements") {
                statements.as_array().cloned().unwrap_or_default()
            } else {
                let mut out = Vec::new();
                if let Some(object) = data.as_object() {
                    let mut keys: Vec<&String> = object
                        .keys()
                        .filter(|k| k.chars().all(|c| c.is_ascii_digit()))
                        .collect();
                    keys.sort_by_key(|k| k.parse::<usize>().unwrap_or(0));
                    for key in keys {
                        out.push(object[key].clone());
                    }
                }
                out
            };
            rows.into_iter()
                .filter_map(|row| row.get("sql").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        }
        Err(_) => text
            .lines()
            .map(str::trim)
            .filter(|line| {
                !line.is_empty() && !line.starts_with('#') && !line.starts_with("--")
            })
            .map(str::to_string)
            .collect(),
    };
    let mut counts = Counts::new();
    for sql in &sqls {
        run_row(dialect, strategy, sql, &mut counts);
    }
    println!(
        "{} {} total={} supported={} emitted={} explicit_unsupported={} parse_error={} silent_loss={}",
        args[0],
        args[1],
        counts.total,
        counts.supported,
        counts.emitted,
        counts.explicit_unsupported,
        counts.parse_error,
        counts.silent_loss
    );
    if let Some(path) = args.get(3) {
        let mut map = serde_json::Map::new();
        map.insert("dialect".into(), serde_json::Value::String(args[0].clone()));
        map.insert("strategy".into(), serde_json::Value::String(args[1].clone()));
        map.insert("corpus".into(), serde_json::Value::String(args[2].clone()));
        map.insert("total".into(), counts.total.into());
        map.insert("supported".into(), counts.supported.into());
        map.insert("emitted".into(), counts.emitted.into());
        map.insert(
            "explicit_unsupported".into(),
            counts.explicit_unsupported.into(),
        );
        map.insert("parse_error".into(), counts.parse_error.into());
        map.insert("silent_loss".into(), counts.silent_loss.into());
        let samples: Vec<serde_json::Value> = counts
            .samples
            .iter()
            .map(|(sql, detail)| serde_json::json!({"sql": sql, "detail": detail}))
            .collect();
        map.insert("samples".into(), serde_json::Value::Array(samples));
        std::fs::write(
            path,
            serde_json::to_string_pretty(&serde_json::Value::Object(map)).unwrap(),
        )
        .unwrap();
    }
    if counts.silent_loss > 0 {
        std::process::exit(1);
    }
}
