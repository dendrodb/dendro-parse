#!/usr/bin/env bash
# Full-dataset Stage-1 e2e corpus gate (direct parse library; no wire/gateway).
# Usage: scripts/e2e_corpora.sh [strategy] [output-dir]
set -euo pipefail
cd "$(dirname "$0")/.."
STRATEGY="${1:-byte2byte}"
OUT="${2:-reports/e2e}"
mkdir -p "$OUT"
cargo build --offline --quiet --example e2e_corpora
run() {
  local dialect="$1" corpus="$2" name="$3"
  echo "== $dialect $name [$STRATEGY]"
  ./target/debug/examples/e2e_corpora "$dialect" "$STRATEGY" "$corpus" "$OUT/${name}.json"
}
run pg tests/corpus/pg_oracle.json pg_oracle
run pg tests/corpus/pg_regress_sample.json pg_regress_sample
run mysql tests/corpus/my_oracle.json my_oracle
run mysql tests/corpus/my_regress_sample.json my_regress_sample
run sqlite tests/corpus/sqlite_oracle.json sqlite_oracle
run sqlite tests/corpus/sqlite_regress_sample.json sqlite_regress_sample
run duckdb tests/corpus/slt_oracle.json slt_oracle
run duckdb ../dendro-peg/tests/duckdb_feature_smoke.txt slt_duck_duckdb_smoke
run duckdb ../dendro-peg/tests/sqlite_superset_smoke.txt slt_duck_sqlite_superset_smoke
