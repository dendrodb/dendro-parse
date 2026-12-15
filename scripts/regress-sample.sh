#!/usr/bin/env bash
# PP2+ 兼容性加压：PG 16 官方 regress 语句抽样对齐。
# 从真实回归测试集切分语句 → 服务器分类 → committed 快照
# tests/corpus/pg_regress_sample.json → tests/regress_align.rs 判定零硬错位。
# 用法：scripts/regress-sample.sh [文件名...]（缺省 9 个常用文件；FILES/PGV/REF/OUT/SQLDIR 可覆盖）
#   OUT=...    输出 JSON 路径（缺省 tests/corpus/pg_regress_sample.json）
#   SQLDIR=... 离线验证：直接从本地目录取 regress sql（跳过 curl）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PGV=${PGV:-16.11}
PORT=${PORT:-54329}
REF=${REF:-REL_16_16}
FILES=${FILES:-"select insert update delete arrays join comments strings expressions"}
OUT=${OUT:-"$ROOT/tests/corpus/pg_regress_sample.json"}
SQLDIR=${SQLDIR:-}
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
  if [ -n "$SQLDIR" ]; then
    [ -f "$SQLDIR/$f.sql" ] || { echo "  $f: 本地文件缺失（跳过）"; continue; }
    cp "$SQLDIR/$f.sql" "$WORK/sql/$f.sql"
  else
    curl -sf -o "$WORK/sql/$f.sql" "$RAW/$f.sql" || { echo "  $f: 下载失败（跳过）"; continue; }
  fi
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
mkdir -p "$(dirname "$OUT")"
python3 - "$WORK/sql" "$OUT" "$WORK" "$PORT" "$BINDIR" "$PGV" "$REF" <<'PYEOF'
import json, re, subprocess, sys, glob
from concurrent.futures import ThreadPoolExecutor

sqldir, out_path, sock, port, bindir, pgv, ref = sys.argv[1:8]
psql = [f"{bindir}/psql"]

def split_statements(text):
    """按分号切分；跳过 psql 元命令行/纯注释；容忍 $$ 美元引用内的分号。

    块注释状态机（PG 语义：可嵌套）：遇 /* 进入/加深，遇 */ 退出/减浅，
    注释期间（含换行后）绝不切分；单引号/双引号内的 /* 不视为注释；
    块注释与美元引用状态跨行保持。
    """
    stmts, buf, in_dollar = [], [], False
    block_depth = 0
    for line in text.splitlines():
        t = line.strip()
        if block_depth == 0 and not in_dollar:
            if not t or t.startswith("\\") or t.startswith("--"):
                continue
        buf.append(line)
        # 行内扫描：只追踪块注释深度（忽略行注释与引号内容）。
        i, n = 0, len(line)
        while i < n:
            if block_depth > 0:
                if line.startswith("/*", i):
                    block_depth += 1
                    i += 2
                elif line.startswith("*/", i):
                    block_depth -= 1
                    i += 2
                else:
                    i += 1
                continue
            c = line[i]
            if c == "-" and i + 1 < n and line[i + 1] == "-":
                break
            if c == "/" and i + 1 < n and line[i + 1] == "*":
                block_depth += 1
                i += 2
                continue
            if c in ("'", '"'):
                q = c
                i += 1
                while i < n:
                    if line[i] == q:
                        if i + 1 < n and line[i + 1] == q:
                            i += 2
                            continue
                        i += 1
                        break
                    if line[i] == "\\":
                        i += 2
                        continue
                    i += 1
                continue
            i += 1
        if t.count("$$") % 2 == 1:
            in_dollar = not in_dollar
        if not in_dollar and block_depth == 0 and t.endswith(";"):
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
                "-v", "VERBOSITY=verbose",
                "-c", "BEGIN;", "-c", sql, "-c", "ROLLBACK;"],
        capture_output=True, text=True, timeout=30)
    err = proc.stderr
    m = re.search(r'^(?:psql:[^\n]*?\d+: )?ERROR:\s+([0-9A-Z]{5}):\s*(.*)$', err, re.M)
    sqlstate, msg = (m.group(1), m.group(2).strip()) if m else ("", "")
    lm = re.search(r'^LOCATION:\s+([^,]+),\s*([^:\s]+):', err, re.M)
    loc_file = lm.group(2) if lm else ""
    # raw parser/lexer 阶段错误：LOCATION 落在 scan.l / gram.y / parser.c
    # （不论 SQLSTATE——gram.y 动作里也用 0A000/42939 等码；plpgsql_yyerror
    # 体编译排除）。其余 42601 = 分析期/utility 语义校验 → analyze-error。
    if "plpgsql_yyerror" not in err and loc_file in ("scan.l", "gram.y", "parser.c"):
        return "syntax-error", msg[:200], sqlstate, loc_file
    if sqlstate == "42601":
        return "analyze-error", msg[:200], sqlstate, loc_file
    first = (err.strip().splitlines() or [""])[0]
    if msg or first.startswith("ERROR") or first.startswith("FATAL"):
        return "exec-error", (msg or first)[:200], sqlstate, loc_file
    if proc.returncode != 0:
        return "exec-error", first[:200], sqlstate, loc_file
    return "ok", "", sqlstate, loc_file

rows = []
for path in sorted(glob.glob(f"{sqldir}/*.sql")):
    name = path.split("/")[-1][:-4]
    text = open(path, encoding="utf-8", errors="replace").read()
    for s in split_statements(text):
        rows.append({"file": name, "sql": s})

with ThreadPoolExecutor(max_workers=8) as ex:
    verdicts = list(ex.map(classify, [r["sql"] for r in rows]))
for r, (v, m, st, loc) in zip(rows, verdicts):
    r["verdict"], r["message"], r["sqlstate"], r["location"] = v, m, st, loc

from collections import Counter
counts = Counter(r["verdict"] for r in rows)
per_file = Counter((r["file"], r["verdict"]) for r in rows)
doc = {
    "tool": f"PostgreSQL {pgv} server (mise install; regress REF {ref})",
    "criterion": "syntax validity: PG SQL parser/lexer rejection = SQLSTATE 42601 (PSQL VERBOSITY=verbose; excludes PL/pgSQL body compile errors via LOCATION plpgsql_yyerror); all other ERRORs are execution-level. syntax-error = raw parser/lexer rejection (LOCATION scan.l/gram.y); analyze-error = SQLSTATE 42601 raised at parse-analysis/utility stage (parse_*.c etc, raw syntax valid). Both-reject (ours Err + PG syntax-error) counts as PASS; message alignment checked in align tests",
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
