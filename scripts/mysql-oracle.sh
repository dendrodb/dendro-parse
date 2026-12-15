#!/usr/bin/env bash
# MySQL oracle 分类快照生成（对齐 PG 机制；dendro-parse 只管 SQL 解析，
# wire 在 dendro-gate）：
# 真实 MySQL 服务器（docker，缺省 image mysql:latest）对
# tests/corpus/my_compat.txt 逐条分类，快照 committed 到
# tests/corpus/my_oracle.json（运行期/CI 无需 MySQL）。
#
# 用法：scripts/mysql-oracle.sh
# 环境：IMAGE（缺省 mysql:latest）
# 分类：syntax-error = MySQL 解析/词法层拒绝（错误码 1064 ER_PARSE_ERROR /
#       1065 ER_EMPTY_QUERY / 1149 ER_SYNTAX_ERROR）；exec-error = 其他
#       ERROR（执行/语义层，语法有效）；ok = 成功。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE=${IMAGE:-mysql:latest}
CONTAINER="dendro-my-oracle-$$"
cleanup() { docker rm -f "$CONTAINER" >/dev/null 2>&1 || true; }
trap cleanup EXIT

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

echo "== 分类语料 =="
python3 - "$ROOT/tests/corpus/my_compat.txt" "$ROOT/tests/corpus/my_oracle.json" "$CONTAINER" "$VERSION" <<'PYEOF'
import json, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

corpus_path, out_path, container, version = sys.argv[1:5]
lines = []
for line in open(corpus_path, encoding="utf-8"):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    sql = line.split("  # ")[0].strip()
    if sql:
        lines.append(sql)

def run_mysql(sql):
    return subprocess.run(
        ["docker", "exec", "-e", "MYSQL_PWD=oracle", container,
         "mysql", "--default-character-set=utf8mb4", "-uroot", "-N", "-B", "test", "-e", f"BEGIN; {sql}; ROLLBACK;"],
        capture_output=True, timeout=60)

ERR_RE = re.compile(r'ERROR (\d+) \(([0-9A-Z]{5})\)(?: at line \d+)?: (.*)', re.S)

def run_prepare(sql):
    # `?` 占位符只在 prepared 语句上下文合法（文本协议 CLI 直接执行会报 1064）；
    # 回退到 SQL 级 PREPARE … FROM（服务器走 prepared 解析路径）再分类。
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
        # MySQL 解析/词法层拒绝（ER_PARSE_ERROR / ER_EMPTY_QUERY / ER_SYNTAX_ERROR）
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

with ThreadPoolExecutor(max_workers=8) as ex:
    results = list(ex.map(classify, lines))
rows = []
for sql, (verdict, msg, code, sqlstate) in zip(lines, results):
    rows.append({"sql": sql, "verdict": verdict, "message": msg,
                 "code": code, "sqlstate": sqlstate})

from collections import Counter
counts = Counter(r["verdict"] for r in rows)
doc = {
    "tool": f"MySQL {version} server (docker {sys.argv[0] and ''}image; Community Server)",
    "criterion": "syntax-error = MySQL parser/lexer rejection (error codes 1064/1065/1149); ? placeholder statements are re-classified via PREPARE ... FROM (prepared context) as prepare-valid when accepted; other ERROR codes are execution-level; both-reject (ours Err + MySQL syntax-error) counts as PASS; message alignment checked in align tests",
    "statements": rows,
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"快照 {out_path}: {len(rows)} 条 -> {dict(counts)}")
PYEOF
echo "完成。对齐判定：cargo test -p dendro-parse --test my_oracle_align"
