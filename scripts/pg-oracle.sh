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
import json, re, subprocess, sys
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
                "-v", "VERBOSITY=verbose",
                "-c", "BEGIN;", "-c", sql, "-c", "ROLLBACK;"],
        capture_output=True, text=True, timeout=30)
    err = proc.stderr
    # verbose 错误行形如 `ERROR:  42601: <message>`（可能带 psql:... 前缀）。
    m = re.search(r'^(?:psql:[^\n]*?\d+: )?ERROR:\s+([0-9A-Z]{5}):\s*(.*)$', err, re.M)
    sqlstate, msg = (m.group(1), m.group(2).strip()) if m else ("", "")
    lm = re.search(r'^LOCATION:\s+([^,]+),\s*([^:\s]+):', err, re.M)
    loc_file = lm.group(2) if lm else ""
    # SQLSTATE 42601 = PG 语法层拒绝，但需二分来源：
    #   raw parser/lexer（scan.l/gram.y）→ `syntax-error`（raw 语法拒绝）；
    #   分析期/utility 语义校验（parse_*.c 等仍复用 42601）→ `analyze-error`；
    #   PL/pgSQL 体编译错误（plpgsql_yyerror）→ 执行期，归 `exec-error`。
    # raw parser/lexer 阶段错误：LOCATION 落在 scan.l / gram.y / parser.c
    # （不论 SQLSTATE——gram.y 动作里也用 0A000/42939 等码；plpgsql_yyerror
    # 体编译排除）。其余 42601 = 分析期/utility 语义校验 → analyze-error。
    if "plpgsql_yyerror" not in err and loc_file in ("scan.l", "gram.y", "parser.c"):
        return "syntax-error", msg[:200], sqlstate, loc_file
    if sqlstate == "42601":
        return "analyze-error", msg[:200], sqlstate, loc_file
    first = (err.strip().splitlines() or [""])[0]
    loc = loc_file
    if msg or first.startswith("ERROR") or first.startswith("FATAL"):
        return "exec-error", (msg or first)[:200], sqlstate, loc
    if proc.returncode != 0:
        return "exec-error", first[:200], sqlstate, loc
    return "ok", "", sqlstate, loc

with ThreadPoolExecutor(max_workers=8) as ex:
    rows = list(ex.map(classify, lines))
rows = [{"sql": s, "verdict": v, "message": m, "sqlstate": st, "location": loc} for s, (v, m, st, loc) in zip(lines, rows)]

from collections import Counter
counts = Counter(r["verdict"] for r in rows)
doc = {
    "tool": f"PostgreSQL {pgv} server (mise install; matches grammar lock REL_16_16 major version)",
    "criterion": "syntax validity: PG SQL parser/lexer rejection = SQLSTATE 42601 (PSQL VERBOSITY=verbose; excludes PL/pgSQL body compile errors via LOCATION plpgsql_yyerror); all other ERRORs are execution-level. syntax-error = raw parser/lexer rejection (LOCATION scan.l/gram.y); analyze-error = SQLSTATE 42601 raised at parse-analysis/utility stage (parse_*.c etc, raw syntax valid). Both-reject (ours Err + PG syntax-error) counts as PASS; message alignment checked in align tests",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test pg_oracle_align"
