//! CLI entry for the semantic compiler, planner and transactional file store.
//!
//! Deliberately has no database driver dependency; storage workflows use the
//! driver-free `SemanticStorageAdapter`.

fn main() {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_else(|| "dendro-semantic".to_string());
    let rest: Vec<String> = args.collect();
    if let Err(error) = dendro_semantic::cli::run(&program, &rest) {
        eprintln!("{program}: {error}");
        std::process::exit(2);
    }
}
