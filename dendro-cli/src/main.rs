//! Unified driver-free `dendro-cli` entrypoint.
//!
//! Shares the semantic CLI implementation with `dendro-semantic`; the
//! `sync`/`active`/`load`/`scopes`/`snapshots`/`activate`/`audit` commands use
//! the transactional file storage adapter, never `dendro-gateway`.

fn main() {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_else(|| "dendro-cli".to_string());
    let rest: Vec<String> = args.collect();
    if let Err(error) = dendro_semantic::cli::run(&program, &rest) {
        eprintln!("{program}: {error}");
        std::process::exit(2);
    }
}
