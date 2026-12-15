#!/usr/bin/env bash
# SQLite oracle 分类快照生成（对齐 PG/MySQL oracle 机制）：
# 真实 SQLite 3.50.4 CLI 对 tests/corpus/sqlite_compat.txt 逐条分类，快照
# committed 到 tests/corpus/sqlite_oracle.json（运行期/CI 无需 sqlite3）。
#
# 用法：scripts/sqlite-oracle.sh
# 环境：SQLITE_BIN（缺省：缓存 ~/.cache/sqlite-tools-3500400/sqlite3；
#       缺失时自动从 sqlite.org 下载 sqlite-tools-linux-x64-3500400.zip）。
# 分类：
#   syntax-error = SQLite parser/lexer 拒绝（near ...: syntax error /
#                  incomplete input / unrecognized token / unterminated ...）；
#   exec-error   = 语法有效、执行/语义层错误（no such table 等）；
#   ok           = 成功。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/sqlite-tools-3500400"
SQLITE_BIN=${SQLITE_BIN:-}
if [ -z "$SQLITE_BIN" ]; then
  if [ -x "$CACHE/sqlite3" ]; then
    SQLITE_BIN="$CACHE/sqlite3"
  elif command -v sqlite3 >/dev/null 2>&1; then
    SQLITE_BIN="$(command -v sqlite3)"
  else
    echo "== 下载 SQLite 3.50.4 tools =="
    mkdir -p "$CACHE"
    curl -fL --retry 3 -o "$CACHE/tools.zip" \
      https://www.sqlite.org/2025/sqlite-tools-linux-x64-3500400.zip
    unzip -oq "$CACHE/tools.zip" sqlite3 -d "$CACHE"
    chmod +x "$CACHE/sqlite3"
    SQLITE_BIN="$CACHE/sqlite3"
  fi
fi
VERSION=$("$SQLITE_BIN" --version | awk '{print $1}')
echo "== sqlite version: $VERSION ($SQLITE_BIN) =="
case "$VERSION" in
  3.50.4*) ;;
  *) echo "warning: 期望 SQLite 3.50.4（grammar lock），实际 $VERSION" >&2 ;;
esac

echo "== 分类语料 =="
python3 -I - "$ROOT/tests/corpus/sqlite_compat.txt" "$ROOT/tests/corpus/sqlite_oracle.json" "$SQLITE_BIN" "$VERSION" <<'PYEOF'
import json, re, subprocess, sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

corpus_path, out_path, sqlite_bin, version = sys.argv[1:5]

lines = []
for line in open(corpus_path, encoding="utf-8"):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    sql = line.split("  # ")[0].strip()
    if sql:
        lines.append(sql)

ERR_RE = re.compile(
    r'^(?:Parse error near line \d+|Runtime error near line \d+|Error):\s*(.*)$'
)
SYNTAX_PATTERNS = (
    "syntax error",
    "incomplete input",
    "unrecognized token",
    "unterminated",
    "unknown token",
    "parser stack overflow",
)

def classify(sql):
    inp = f"BEGIN;\n{sql};\nROLLBACK;\n".encode("utf-8")
    try:
        p = subprocess.run(
            [sqlite_bin, "-batch", ":memory:"],
            input=inp,
            capture_output=True,
            timeout=30,
        )
    except subprocess.TimeoutExpired:
        return "exec-error", "timeout", ""
    out = p.stdout.decode("utf-8", "replace")
    err = p.stderr.decode("utf-8", "replace")
    # SQLite CLI prefixes both prepare and runtime errors with "Parse error near line N:".
    # Distinguish by the SQLite message text (the same criterion as tests/sqlite_oracle.rs).
    msg = ""
    for ln in err.splitlines():
        m = ERR_RE.match(ln)
        if m:
            msg = m.group(1).strip()
            break
    low = (msg or err).lower()
    if any(pat in low for pat in SYNTAX_PATTERNS):
        first = (msg or (err.strip().splitlines() or [""])[0])[:200]
        return "syntax-error", first, out
    if p.returncode != 0 or err.strip():
        first = (msg or (err.strip().splitlines() or ["(no stderr)"])[0])[:200]
        return "exec-error", first, out
    return "ok", "", out

with ThreadPoolExecutor(max_workers=8) as ex:
    results = list(ex.map(classify, lines))

rows = []
for sql, (verdict, msg, _out) in zip(lines, results):
    rows.append({"sql": sql, "verdict": verdict, "message": msg})

counts = Counter(r["verdict"] for r in rows)
doc = {
    "tool": f"SQLite {version} CLI (sqlite-tools-linux-x64-3500400; matches grammar lock version-3.50.4)",
    "criterion": "syntax-error = SQLite parser/lexer rejection (message contains syntax error / incomplete input / unrecognized token / unterminated / unknown token / parser stack overflow); all other ERRORs are execution-level; both-reject (ours Err + SQLite syntax-error) counts as PASS; message alignment checked in align tests",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test sqlite_oracle_align"
