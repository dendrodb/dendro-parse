#!/usr/bin/env bash
# Direct-dialect (SQLite / SLT(Duck)) Stage-1 e2e corpus gate.
# These dialects have no wire protocol and are not routed through dendro-gate.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-reports/e2e}"
mkdir -p "$OUT"
cargo build --offline --quiet --example e2e_direct
run() {
  local dialect="$1" corpus="$2" name="$3"
  echo "== $dialect $name"
  ./target/debug/examples/e2e_direct "$dialect" "$corpus" "$OUT/${name}.json"
}
run sqlite tests/corpus/sqlite_oracle.json sqlite_oracle
run sqlite tests/corpus/sqlite_regress_sample.json sqlite_regress_sample
run duckdb tests/corpus/slt_oracle.json slt_oracle
run duckdb ../dendro-peg/tests/duckdb_feature_smoke.txt slt_duck_duckdb_smoke
run duckdb ../dendro-peg/tests/sqlite_superset_smoke.txt slt_duck_sqlite_superset_smoke
