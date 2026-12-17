//! Allium contract for dendro-parse restoration strategies must check/analyse
//! cleanly (zero errors, warnings or findings).

use std::process::Command;

fn allium(args: &[&str]) -> Option<String> {
    let output = Command::new("allium").args(args).output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn parse_e2e_spec_checks_and_analyses_clean() {
    let Some(check) = allium(&["check", "spec/parse-e2e.allium"]) else {
        eprintln!("skipping: allium not found");
        return;
    };
    assert!(!check.contains("\"severity\": \"error\""), "{check}");
    assert!(!check.contains("\"severity\": \"warning\""), "{check}");
    let analyse = allium(&["analyse", "spec/parse-e2e.allium"]).expect("allium analyse");
    assert!(analyse.contains("\"findings\": []"), "{analyse}");
}

#[test]
fn wire_statement_spec_checks_and_analyses_clean() {
    let Some(check) = allium(&["check", "spec/wire-statement.allium"]) else {
        eprintln!("skipping: allium not found");
        return;
    };
    assert!(!check.contains("\"severity\": \"error\""), "{check}");
    assert!(!check.contains("\"severity\": \"warning\""), "{check}");
    let analyse = allium(&["analyse", "spec/wire-statement.allium"]).expect("allium analyse");
    assert!(analyse.contains("\"findings\": []"), "{analyse}");
}
