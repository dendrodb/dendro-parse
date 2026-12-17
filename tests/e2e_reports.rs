//! Committed full-dataset e2e reports must be fail-closed for phase 1
//! (byte2byte) and phase 2 (structural alignment): every parser-accepted row
//! is supported with zero silent loss and zero explicit unsupported.
//! Regenerate with:
//!   scripts/e2e_corpora.sh byte2byte reports/e2e
//!   scripts/e2e_corpora.sh structural reports/e2e/structural

use std::fs;
use std::path::Path;

fn check_reports(dir: &Path, expected_strategy: &str) -> Vec<String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).expect("read report");
        let report: serde_json::Value = serde_json::from_str(&text).expect("json");
        let n = |key: &str| {
            report
                .get(key)
                .and_then(|v| v.as_u64())
                .unwrap_or_else(|| panic!("{name}: missing numeric field `{key}`")) as usize
        };
        let total = n("total");
        let supported = n("supported");
        let emitted = n("emitted");
        let unsupported = n("explicit_unsupported");
        let parse_error = n("parse_error");
        let silent_loss = n("silent_loss");
        assert_eq!(silent_loss, 0, "{name}: silent_loss must be 0");
        assert_eq!(
            unsupported, 0,
            "{name}: {expected_strategy} full dataset must not have explicit_unsupported"
        );
        assert_eq!(
            total,
            supported + parse_error,
            "{name}: every parser-accepted row must be supported"
        );
        assert_eq!(emitted, supported, "{name}: every supported row emits SQL");
        assert_eq!(
            report.get("strategy").and_then(|v| v.as_str()),
            Some(expected_strategy),
            "{name}: strategy"
        );
        let dialect = report.get("dialect").and_then(|v| v.as_str()).unwrap_or("");
        let expected = if name.starts_with("pg_") {
            "pg"
        } else if name.starts_with("my_") {
            "mysql"
        } else if name.starts_with("sqlite_") {
            "sqlite"
        } else {
            "duckdb"
        };
        assert_eq!(dialect, expected, "{name}: dialect");
        names.push(name);
    }
    for required in [
        "pg_oracle",
        "pg_regress_sample",
        "my_oracle",
        "my_regress_sample",
        "sqlite_oracle",
        "sqlite_regress_sample",
        "slt_oracle",
        "slt_duck_duckdb_smoke",
        "slt_duck_sqlite_superset_smoke",
    ] {
        assert!(
            names.iter().any(|n| n == required),
            "missing {expected_strategy} report `{required}` (have: {names:?})"
        );
    }
    names
}

#[test]
fn full_dataset_byte2byte_reports_are_complete_and_silent_loss_free() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/e2e");
    check_reports(&dir, "byte2byte");
}

#[test]
fn full_dataset_structural_reports_are_complete_and_silent_loss_free() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/e2e/structural");
    check_reports(&dir, "structural");
}
