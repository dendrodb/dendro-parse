#!/usr/bin/env bash
# PP2 PG oracle 分类快照生成：真实 PostgreSQL 16.11（mise 安装，与 grammar 锁定
# REL_16_16 同大版本）对本仓语料逐条分类，快照 committed 到
# tests/corpus/pg_oracle.json（运行期/CI 不需要 PG）。
#
# 用法：scripts/pg-oracle.sh
# 依赖：mise（postgres@16.11）、python3。
# 实现：直接使用 mise 安装目录的 pg 二进制（绕过 mise shim 启动开销），
#       python ThreadPool(8) 并行分类（每条独立会话 BEGIN/stmt/ROLLBACK）。
# 分类口径：语法有效性——psql 错误含 "syntax error" = 语法拒绝；
# 其他错误（未定义表/重复表/权限/特性缺失…）= 语法有效、执行层面拒绝。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PGV=${PGV:-16.11}
PORT=${PORT:-54329}
PGDIR=${PGDIR:-"$(mise where "postgres@$PGV")"}
BINDIR="$PGDIR/bin"
WORK=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/pg-oracle-XXXX")
PGPID=""
cleanup() {
  if [ -n "$PGPID" ] && kill -0 "$PGPID" 2>/dev/null; then
    kill -TERM "$PGPID" 2>/dev/null || true
    for _ in $(seq 1 20); do kill -0 "$PGPID" 2>/dev/null || break; sleep 0.3; done
    kill -9 "$PGPID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

echo "== initdb ($BINDIR) =="
"$BINDIR/initdb" -D "$WORK/data" -U postgres -A trust --no-locale --encoding=UTF8 >/dev/null
echo "== start postgres =="
"$BINDIR/postgres" -D "$WORK/data" -p "$PORT" -k "$WORK" \
  -c fsync=off -c synchronous_commit=off -c full_page_writes=off &
PGPID=$!
for _ in $(seq 1 50); do
  "$BINDIR/pg_isready" -h "$WORK" -p "$PORT" >/dev/null 2>&1 && break
  sleep 0.3
done
"$BINDIR/pg_isready" -h "$WORK" -p "$PORT" >/dev/null

echo "== 分类语料 =="
python3 - "$ROOT/tests/corpus/pg_compat.txt" "$ROOT/tests/corpus/pg_oracle.json" "$WORK" "$PORT" "$BINDIR" "$PGV" <<'PYEOF'
import json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

corpus_path, out_path, sock, port, bindir, pgv = sys.argv[1:7]
psql = [f"{bindir}/psql"]

lines = []
for line in open(corpus_path, encoding="utf-8"):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    sql = line.split("  # ")[0].strip()
    if sql:
        lines.append(sql)

def classify(sql):
    proc = subprocess.run(
        psql + ["-X", "-q", "-A", "-t", "-h", sock, "-p", port,
                "-U", "postgres", "-d", "postgres", "-v", "ON_ERROR_STOP=0",
                "-c", "BEGIN;", "-c", sql, "-c", "ROLLBACK;"],
        capture_output=True, text=True, timeout=30)
    err = proc.stderr
    if "syntax error at character" in err:
        first = (err.strip().splitlines() or [""])[0]
        return "syntax-error", first[:200]
    if err.strip():
        first = (err.strip().splitlines() or [""])[0]
        if first.startswith("ERROR") or first.startswith("FATAL"):
            return "exec-error", first[:200]
    if proc.returncode != 0:
        first = (err.strip().splitlines() or [""])[0]
        return "exec-error", first[:200]
    return "ok", ""

with ThreadPoolExecutor(max_workers=8) as ex:
    rows = list(ex.map(classify, lines))
rows = [{"sql": s, "verdict": v, "message": m} for s, (v, m) in zip(lines, rows)]

from collections import Counter
counts = Counter(r["verdict"] for r in rows)
doc = {
    "tool": f"PostgreSQL {pgv} server (mise install; matches grammar lock REL_16_16 major version)",
    "criterion": "syntax validity: psql error contains 'syntax error' => syntax-error; other SQLSTATE classes are execution-level",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test pg_oracle_align"
