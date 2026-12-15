#!/usr/bin/env bash
# SQLite 兼容性加压（对齐 PG/MySQL regress-sample 机制）：
# 从 Turso（SQLite 的 Rust 复刻，tursodatabase/turso）sqlite-sqltests 抽取
# setup/test 块里的 SQL 语句 → 真实 SQLite 3.50.4 CLI 分类 → committed 快照
# tests/corpus/sqlite_regress_sample.json → tests/sqlite_regress_align.rs
# 判定零硬错位（dendro-parse 管 SQL 解析，无 wire/不走网关）。
#
# 用法：scripts/sqlite-regress-sample.sh [文件名...]（不带 .sqltest；缺省 9 文件）
# 环境：FILES（空格分隔）、TURSO_REF（缺省钉死 commit）、OUT、
#       SQLDIR（离线：从本地 sqlite-sqltests 根目录取 <name>.sqltest）、
#       SQLITE_BIN（缺省 ~/.cache/sqlite-tools-3500400/sqlite3，缺失时下载）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TURSO_REF=${TURSO_REF:-dfaca8d2570aacf935327057311bdd29a33f8789}
FILES=${FILES:-"insert update delete distinct create_table create_index cte views select/default"}
OUT=${OUT:-"$ROOT/tests/corpus/sqlite_regress_sample.json"}
SQLDIR=${SQLDIR:-}
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/sqlite-tools-3500400"
WORK=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/sqlite-regress-XXXX")
trap 'rm -rf "$WORK"' EXIT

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

echo "== 拉取 Turso sqlite-sqltests（$TURSO_REF）=="
mkdir -p "$WORK/tests"
RAW="https://raw.githubusercontent.com/tursodatabase/turso/$TURSO_REF/sqlite/conformance/sqlite-sqltests"
for f in $FILES; do
  dest="$WORK/tests/$f.sqltest"
  mkdir -p "$(dirname "$dest")"
  if [ -n "$SQLDIR" ]; then
    [ -f "$SQLDIR/$f.sqltest" ] || { echo "  $f: 本地文件缺失（跳过）"; continue; }
    cp "$SQLDIR/$f.sqltest" "$dest"
  else
    curl -sf -o "$dest" "$RAW/$f.sqltest" || { echo "  $f: 下载失败（跳过）"; continue; }
  fi
  echo "  $f: $(wc -l < "$dest") 行"
done

echo "== 切分 + 分类 =="
mkdir -p "$(dirname "$OUT")"
python3 -I - "$WORK/tests" "$OUT" "$SQLITE_BIN" "$VERSION" "$TURSO_REF" <<'PYEOF'
import json, os, re, subprocess, sys, glob
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

tests_dir, out_path, sqlite_bin, version, ref = sys.argv[1:6]

# Turso sqltest 抽取：只看 setup/test 块（`setup ... {` / `test ... {`），
# 忽略 expect/directive/CLI 点命令；块内按 SQL 语法切分（引号/注释感知）。
def split_sql(text):
    stmts = []
    buf = []
    quote = None
    in_line = False
    in_block = False
    i = 0
    n = len(text)
    word = []
    trigger_header = False
    trigger_body = False
    case_depth = 0

    def flush_word():
        nonlocal trigger_header, trigger_body, case_depth
        if not word:
            return
        up = ''.join(word).upper()
        word.clear()
        if up == 'TRIGGER' and trigger_body is False:
            head = ''.join(buf).strip()
            if re.match(r'(?is)^create\s+(?:(?:temp|temporary)\s+)?trigger$', head):
                trigger_header = True
        elif up == 'BEGIN' and trigger_header:
            trigger_header = False
            trigger_body = True
            case_depth = 0
        elif trigger_body:
            if up == 'CASE':
                case_depth += 1
            elif up == 'END':
                if case_depth > 0:
                    case_depth -= 1
                else:
                    trigger_body = False

    while i < n:
        c = text[i]
        if in_line:
            if c == '\n':
                in_line = False
                buf.append(c)
            i += 1
            continue
        if in_block:
            if text.startswith('*/', i):
                in_block = False
                i += 2
                buf.append(' ')
            else:
                i += 1
            continue
        if quote:
            buf.append(c)
            if c == '\\' and quote in ("'", '"') and i + 1 < n:
                buf.append(text[i + 1])
                i += 2
                continue
            if c == quote:
                if i + 1 < n and text[i + 1] == quote:
                    buf.append(text[i + 1])
                    i += 2
                    continue
                quote = None
            i += 1
            continue
        if c == '#' or (
            c == '-' and i + 1 < n and text[i + 1] == '-'
            and (i + 2 >= n or text[i + 2] in ' \t\n')
        ):
            flush_word()
            in_line = True
            i += 1
            continue
        if text.startswith('/*', i):
            flush_word()
            in_block = True
            i += 2
            continue
        if c in ("'", '"', '`', '['):
            flush_word()
            quote = ']' if c == '[' else c
            buf.append(c)
            i += 1
            continue
        if c.isalnum() or c == '_':
            word.append(c)
            buf.append(c)
            i += 1
            continue
        flush_word()
        if c == ';' and not trigger_header and not trigger_body:
            s = ''.join(buf).strip()
            if s:
                stmts.append(s)
            buf = []
            trigger_header = False
            trigger_body = False
            case_depth = 0
            i += 1
            continue
        buf.append(c)
        i += 1
    flush_word()
    s = ''.join(buf).strip()
    if s:
        stmts.append(s)
    return stmts

def extract(path):
    lines = open(path, encoding='utf-8', errors='replace').read().splitlines()
    blocks = []
    cur = None
    depth = 0
    quote = None
    for line in lines:
        if cur is None:
            if re.match(r'^\s*(setup|test)\b[^{]*\{\s*$', line):
                cur = []
                depth = 1
            continue
        out = []
        i = 0
        lq = quote
        while i < len(line):
            c = line[i]
            if lq:
                out.append(c)
                if c == '\\' and lq in ("'", '"') and i + 1 < len(line):
                    out.append(line[i + 1])
                    i += 2
                    continue
                if c == lq:
                    if i + 1 < len(line) and line[i + 1] == lq:
                        out.append(line[i + 1])
                        i += 2
                        continue
                    lq = None
                i += 1
                continue
            if c in ("'", '"', '`'):
                lq = c
                out.append(c)
                i += 1
                continue
            if c == '-' and i + 1 < len(line) and line[i + 1] == '-':
                break
            if c == '{':
                depth += 1
            elif c == '}':
                depth -= 1
            if depth > 0:
                out.append(c)
            i += 1
        quote = lq
        if depth > 0:
            cur.append(''.join(out))
        if depth <= 0:
            blocks.append('\n'.join(cur))
            cur = None
            depth = 0
    out = []
    for block in blocks:
        kept = []
        for ln in block.splitlines():
            st = ln.strip()
            if st.startswith('.') or st.startswith('@'):
                continue
            kept.append(ln)
        for s in split_sql('\n'.join(kept)):
            s = re.sub(r'\s+', ' ', s).strip()
            if s:
                out.append(s)
    return out

ERR_RE = re.compile(
    r'^(?:Parse error near line \d+|Runtime error near line \d+|Error):\s*(.*)$'
)
SYNTAX_PATTERNS = (
    'syntax error',
    'incomplete input',
    'unrecognized token',
    'unterminated',
    'unknown token',
    'parser stack overflow',
)

def classify(sql):
    inp = f"BEGIN;\n{sql};\nROLLBACK;\n".encode('utf-8')
    try:
        p = subprocess.run(
            [sqlite_bin, '-batch', ':memory:'],
            input=inp,
            capture_output=True,
            timeout=30,
        )
    except subprocess.TimeoutExpired:
        return 'exec-error', 'timeout'
    out = p.stdout.decode('utf-8', 'replace')
    err = p.stderr.decode('utf-8', 'replace')
    msg = ''
    for ln in err.splitlines():
        m = ERR_RE.match(ln)
        if m:
            msg = m.group(1).strip()
            break
    low = (msg or err).lower()
    if any(pat in low for pat in SYNTAX_PATTERNS):
        first = (msg or (err.strip().splitlines() or [''])[0])[:200]
        return 'syntax-error', first
    if p.returncode != 0 or err.strip():
        first = (msg or (err.strip().splitlines() or ['(no stderr)'])[0])[:200]
        return 'exec-error', first
    return 'ok', ''

pairs = []
for path in sorted(glob.glob(os.path.join(tests_dir, '**', '*.sqltest'), recursive=True)):
    rel = os.path.relpath(path, tests_dir)
    name = rel[:-len('.sqltest')]
    text = open(path, encoding='utf-8', errors='replace').read()
    for s in extract(path):
        pairs.append((name, s))

with ThreadPoolExecutor(max_workers=8) as ex:
    results = list(ex.map(lambda p: classify(p[1]), pairs))
rows = []
for (name, sql), (verdict, msg) in zip(pairs, results):
    rows.append({
        'file': name,
        'sql': sql,
        'verdict': verdict,
        'message': msg,
    })
counts = Counter(r['verdict'] for r in rows)
by_file = {}
for r in rows:
    by_file.setdefault(r['file'], Counter())[r['verdict']] += 1
doc = {
    'tool': f'SQLite {version} CLI (sqlite-tools-linux-x64-3500400); Turso sqlite-sqltests @ {ref}',
    'criterion': 'syntax-error = SQLite parser/lexer rejection (message contains syntax error / incomplete input / unrecognized token / unterminated / unknown token / parser stack overflow); all other ERRORs are execution-level; both-reject (ours Err + SQLite syntax-error) counts as PASS; message alignment checked in align tests',
    'statements': rows,
}
with open(out_path, 'w', encoding='utf-8') as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write('\n')
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
for name in sorted(by_file):
    print(f"  {name}: {dict(by_file[name])}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test sqlite_regress_align"
