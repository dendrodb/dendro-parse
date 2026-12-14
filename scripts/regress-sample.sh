#!/usr/bin/env bash
# PP2+ 兼容性加压：PG 16 官方 regress 语句抽样对齐。
# 从真实回归测试集切分语句 → 服务器分类 → committed 快照
# tests/corpus/pg_regress_sample.json → tests/regress_align.rs 判定零硬错位。
# 用法：scripts/regress-sample.sh [文件名...]（缺省 9 个常用文件；FILES/PGV/REF 可覆盖）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PGV=${PGV:-16.11}
PORT=${PORT:-54329}
REF=${REF:-REL_16_16}
FILES=${FILES:-"select insert update delete arrays join comments strings expressions"}
PGDIR=${PGDIR:-"$(mise where "postgres@$PGV")"}
BINDIR="$PGDIR/bin"
WORK=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/pg-regress-XXXX")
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

echo "== 拉取 regress sql（$REF）=="
RAW="https://raw.githubusercontent.com/postgres/postgres/$REF/src/test/regress/sql"
mkdir -p "$WORK/sql"
for f in $FILES; do
  curl -sf -o "$WORK/sql/$f.sql" "$RAW/$f.sql" || { echo "  $f: 下载失败（跳过）"; continue; }
  echo "  $f: $(wc -l < "$WORK/sql/$f.sql") 行"
done

echo "== initdb/start =="
"$BINDIR/initdb" -D "$WORK/data" -U postgres -A trust --no-locale --encoding=UTF8 >/dev/null
"$BINDIR/postgres" -D "$WORK/data" -p "$PORT" -k "$WORK" \
  -c fsync=off -c synchronous_commit=off -c full_page_writes=off &
PGPID=$!
for _ in $(seq 1 50); do
  "$BINDIR/pg_isready" -h "$WORK" -p "$PORT" >/dev/null 2>&1 && break; sleep 0.3
done
"$BINDIR/pg_isready" -h "$WORK" -p "$PORT" >/dev/null

echo "== 切分 + 分类 =="
python3 - "$WORK/sql" "$ROOT/tests/corpus/pg_regress_sample.json" "$WORK" "$PORT" "$BINDIR" "$PGV" "$REF" <<'PYEOF'
import json, re, subprocess, sys, glob
from concurrent.futures import ThreadPoolExecutor

sqldir, out_path, sock, port, bindir, pgv, ref = sys.argv[1:8]
psql = [f"{bindir}/psql"]

def split_statements(text):
    """按分号切分；跳过 psql 元命令行/纯注释；容忍 $$ 美元引用内的分号。"""
    stmts, buf, in_dollar = [], [], False
    for line in text.splitlines():
        t = line.strip()
        if not in_dollar:
            if not t or t.startswith("\\") or t.startswith("--"):
                continue
        buf.append(line)
        if t.count("$$") % 2 == 1:
            in_dollar = not in_dollar
        if not in_dollar and t.endswith(";"):
            s = "\n".join(buf).strip()
            s = re.sub(r"--[^\n]*", "", s)
            s = s.strip()
            if s and s != ";":
                stmts.append(s)
            buf = []
    if buf:
        s = "\n".join(buf).strip()
        if s and not s.startswith("\\"):
            stmts.append(s)
    return stmts

def classify(sql):
    proc = subprocess.run(
        psql + ["-X", "-q", "-A", "-t", "-h", sock, "-p", port,
                "-U", "postgres", "-d", "postgres", "-v", "ON_ERROR_STOP=0",
                "-c", "BEGIN;", "-c", sql, "-c", "ROLLBACK;"],
        capture_output=True, text=True, timeout=30)
    err = proc.stderr
    first = (err.strip().splitlines() or [""])[0]
    if "syntax error at character" in err:
        return "syntax-error", first[:200]
    if err.strip() and (first.startswith("ERROR") or first.startswith("FATAL")):
        return "exec-error", first[:200]
    if proc.returncode != 0:
        return "exec-error", first[:200]
    return "ok", ""

rows = []
for path in sorted(glob.glob(f"{sqldir}/*.sql")):
    name = path.split("/")[-1][:-4]
    text = open(path, encoding="utf-8", errors="replace").read()
    for s in split_statements(text):
        rows.append({"file": name, "sql": s})

with ThreadPoolExecutor(max_workers=8) as ex:
    verdicts = list(ex.map(classify, [r["sql"] for r in rows]))
for r, (v, m) in zip(rows, verdicts):
    r["verdict"], r["message"] = v, m

from collections import Counter
counts = Counter(r["verdict"] for r in rows)
per_file = Counter((r["file"], r["verdict"]) for r in rows)
doc = {
    "tool": f"PostgreSQL {pgv} server (mise install; regress REF {ref})",
    "criterion": "syntax validity: psql error contains 'syntax error' => syntax-error",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
for (fn, v), c in sorted(per_file.items()):
    print(f"  {fn:14s} {v:13s} x{c}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test regress_align"
