#!/usr/bin/env bash
# MySQL 兼容性加压（对齐 PG scripts/regress-sample.sh 机制）：
# 从 MySQL 26.10 官方 mysql-test/t/*.test 切分 SQL 语句 → 真实 MySQL 服务器
# 分类 → committed 快照 tests/corpus/my_regress_sample.json →
# tests/my_regress_align.rs 判定零硬错位（MySQL 管 SQL 解析；wire 在 dendro-gate）。
#
# 用法：scripts/mysql-regress-sample.sh [文件名...]（缺省 9 个常用文件）
# 环境：FILES（空格分隔的 test 名，不带 .test）、REF（缺省 mysql-26.10.0）、
#       IMAGE（缺省 mysql:latest）、OUT（缺省 tests/corpus/my_regress_sample.json）、
#       SQLDIR（离线：从本地目录取 <name>.test，跳过 curl）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE=${IMAGE:-mysql:latest}
REF=${REF:-mysql-26.10.0}
FILES=${FILES:-"insert update delete union join having limit distinct cast"}
OUT=${OUT:-"$ROOT/tests/corpus/my_regress_sample.json"}
SQLDIR=${SQLDIR:-}
CONTAINER="dendro-my-regress-$$"
WORK=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/my-regress-XXXX")
cleanup() {
  docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

echo "== 拉取 mysql-test（$REF）=="
mkdir -p "$WORK/sql"
RAW="https://raw.githubusercontent.com/mysql/mysql-server/$REF/mysql-test/t"
for f in $FILES; do
  if [ -n "$SQLDIR" ]; then
    [ -f "$SQLDIR/$f.test" ] || { echo "  $f: 本地文件缺失（跳过）"; continue; }
    cp "$SQLDIR/$f.test" "$WORK/sql/$f.test"
  else
    curl -sf -o "$WORK/sql/$f.test" "$RAW/$f.test" || { echo "  $f: 下载失败（跳过）"; continue; }
  fi
  echo "  $f: $(wc -l < "$WORK/sql/$f.test") 行"
done

echo "== start mysql ($IMAGE) =="
docker run -d --name "$CONTAINER" \
  -e MYSQL_ROOT_PASSWORD=oracle -e MYSQL_DATABASE=test \
  "$IMAGE" --skip-log-bin >/dev/null
READY=0
for _ in $(seq 1 120); do
  if docker exec -e MYSQL_PWD=oracle "$CONTAINER" mysql -uroot -N -B -e "SELECT 1" >/dev/null 2>&1; then READY=1; break; fi
  sleep 1
done
[ "$READY" = 1 ] || { echo "mysql 未就绪" >&2; exit 1; }
VERSION=$(docker exec -e MYSQL_PWD=oracle "$CONTAINER" mysql -uroot -N -B -e "SELECT VERSION()")
echo "== mysql version: $VERSION =="

echo "== 切分 + 分类 =="
mkdir -p "$(dirname "$OUT")"
python3 -I - "$WORK/sql" "$OUT" "$CONTAINER" "$VERSION" "$REF" <<'PYEOF'
import json, re, subprocess, sys, glob, os
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sqldir, out_path, container, version, ref = sys.argv[1:6]

# mysql-test .test 语句切分器：处理 --delimiter / delimiter 命令、
# --write_file/--append_file/--perl heredoc（到 EOF 行）、mtr 控制行（if/while/
# { } / let/eval 等）、-- 命令与 # 注释、/* */ 块注释、单/双/反引号转义、
# 行内 -- 注释（MySQL 要求后接空白）。返回语句原文列表。
HARNESS = re.compile(
    r'^(?:let|eval|if|ifnot|while|for|inc|dec|die|exit|echo|real_sleep|sleep|'
    r'exec|system|perl|source|connection|connect|disconnect|query|write_file|'
    r'append_file|remove_file|remove_files|mkdir|rmdir|chmod|cat_file|'
    r'diff_files|copy_file|move_file|file_exists|send|send_eval|reap|error|'
    r'disable_\w+|enable_\w+|replace_\w+|sorted_\w+|skip_\w+|'
    r'vertical_results|horizontal_results|expr|assert)\b',
    re.I,
)

def split_mysql_test(text):
    stmts = []
    buf = []
    delim = ';'
    quote = None
    in_block = False
    skip_file = None

    def buf_empty():
        return not ''.join(buf).strip()

    for raw in text.splitlines():
        stripped = raw.lstrip()
        if skip_file is not None:
            if stripped == skip_file:
                skip_file = None
            continue
        if not in_block and quote is None and buf_empty():
            if not stripped or stripped.startswith('#') or stripped.startswith('--'):
                m = re.match(r'--\s*(write_file|append_file|perl)\b', stripped)
                if m:
                    skip_file = 'EOF'
                m = re.match(r'(?i)--\s*delimiter\s+(\S+)', stripped)
                if m:
                    rest = m.group(1)
                    delim = rest[:-len(delim)] if rest.endswith(delim) and len(rest) > len(delim) else rest
                continue
            if stripped.startswith('--'):
                continue
            m = re.match(r'(?i)^delimiter\s+(\S+)\s*$', stripped)
            if m:
                rest = m.group(1)
                if rest.endswith(delim) and len(rest) > len(delim):
                    rest = rest[:-len(delim)]
                delim = rest
                continue
            if stripped in ('{', '}', 'else {', '} else {') or re.match(
                r'^\}\s*(?:else\s*)?$', stripped
            ) or re.match(r'^(?:if|ifnot|while|for)\s*\(.*\)\s*\{?\s*$', stripped):
                continue
            if HARNESS.match(stripped) and not stripped.startswith('--'):
                continue
        j = 0
        line = raw
        out = []
        n = len(line)
        while j < n:
            if in_block:
                end = line.find('*/', j)
                if end == -1:
                    j = n
                    break
                in_block = False
                j = end + 2
                out.append(' ')
                continue
            c = line[j]
            if quote:
                out.append(c)
                if c == '\\' and quote in ("'", '"') and j + 1 < n:
                    out.append(line[j + 1])
                    j += 2
                    continue
                if c == quote:
                    if j + 1 < n and line[j + 1] == quote:
                        out.append(line[j + 1])
                        j += 2
                        continue
                    quote = None
                j += 1
                continue
            if c == '#' or (
                c == '-' and j + 1 < n and line[j + 1] == '-'
                and (j + 2 >= n or line[j + 2] in ' \t')
            ):
                break
            if c == '/' and j + 1 < n and line[j + 1] == '*':
                in_block = True
                j += 2
                continue
            if c in ("'", '"', '`'):
                quote = c
                out.append(c)
                j += 1
                continue
            if line.startswith(delim, j):
                buf.append(''.join(out))
                s = ''.join(buf).strip()
                if s and s != delim:
                    stmts.append(s)
                buf = []
                out = []
                j += len(delim)
                continue
            out.append(c)
            j += 1
        buf.append(''.join(out))
        if not buf_empty():
            buf.append('\n')
    s = ''.join(buf).strip()
    if s:
        stmts.append(s)
    cleaned = []
    for s in stmts:
        s = re.sub(r'[ \t]+\n', '\n', s).strip()
        s = re.sub(r'\n{2,}', '\n', s)
        if not s or s == ';':
            continue
        # 客户端命令（DELIMITER 等）不是服务器 SQL：切分器识别后丢弃；
        # 兜底再排除行首 DELIMITER 残留（大小写不敏感）。
        if re.match(r'(?is)^\s*(call\s+mtr\.|delimiter\b|--|#)', s):
            continue
        cleaned.append(s)
    return cleaned

def run_mysql(sql):
    return subprocess.run(
        ["docker", "exec", "-e", "MYSQL_PWD=oracle", container,
         "mysql", "--default-character-set=utf8mb4", "-uroot", "-N", "-B", "test", "-e", f"BEGIN; {sql}; ROLLBACK;"],
        capture_output=True, timeout=60)

ERR_RE = re.compile(r'ERROR (\d+) \(([0-9A-Z]{5})\)(?: at line \d+)?: (.*)', re.S)

def run_prepare(sql):
    esc = sql.replace("\\", "\\\\").replace("'", "''")
    return subprocess.run(
        ["docker", "exec", "-e", "MYSQL_PWD=oracle", container,
         "mysql", "--default-character-set=utf8mb4", "-uroot", "-N", "-B", "test", "-e",
         f"PREPARE _dendro_p FROM '{esc}'; DEALLOCATE PREPARE _dendro_p;"],
        capture_output=True, timeout=60)

def classify(sql):
    p = run_mysql(sql)
    err = p.stderr.decode("utf-8", "replace")
    m = ERR_RE.search(err)
    if m:
        code, sqlstate, msg = m.group(1), m.group(2), m.group(3).strip()
        msg = msg.splitlines()[0][:200] if msg else ""
        if code in ("1064", "1065", "1149"):
            if "?" in sql:
                pp = run_prepare(sql)
                perr = pp.stderr.decode("utf-8", "replace")
                if pp.returncode == 0 and not perr.strip():
                    return "prepare-valid", "", "0", ""
                m2 = ERR_RE.search(perr)
                if m2:
                    c2, s2 = m2.group(1), m2.group(2)
                    msg2 = m2.group(3).strip().splitlines()[0][:200] if m2.group(3).strip() else ""
                    if c2 in ("1064", "1065", "1149"):
                        return "syntax-error", msg2, c2, s2
                    return "exec-error", msg2, c2, s2
            return "syntax-error", msg, code, sqlstate
        return "exec-error", msg, code, sqlstate
    if p.returncode != 0:
        first = (err.strip().splitlines() or ["(no stderr)"])[0][:200]
        return "exec-error", first, "", ""
    return "ok", "", "", ""

pairs = []
for path in sorted(glob.glob(os.path.join(sqldir, "*.test"))):
    name = os.path.basename(path)[:-5]
    text = open(path, encoding="utf-8", errors="replace").read()
    for s in split_mysql_test(text):
        pairs.append((name, s))

with ThreadPoolExecutor(max_workers=8) as ex:
    results = list(ex.map(lambda p: classify(p[1]), pairs))
rows = []
for (name, sql), (verdict, msg, code, sqlstate) in zip(pairs, results):
    rows.append({
        "file": name,
        "sql": sql,
        "verdict": verdict,
        "message": msg,
        "code": code,
        "sqlstate": sqlstate,
    })
counts = Counter(r["verdict"] for r in rows)
by_file = {}
for r in rows:
    by_file.setdefault(r["file"], Counter())[r["verdict"]] += 1
doc = {
    "tool": f"MySQL {version} server (docker image; Community Server); mysql-test ref {ref}",
    "criterion": "syntax-error = MySQL parser/lexer rejection (error codes 1064/1065/1149); ? placeholder statements are re-classified via PREPARE ... FROM (prepared context) as prepare-valid when accepted; other ERROR codes are execution-level; both-reject (ours Err + MySQL syntax-error) counts as PASS; message alignment checked in align tests",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
for name in sorted(by_file):
    print(f"  {name}: {dict(by_file[name])}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test my_regress_align"
