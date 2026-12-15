#!/usr/bin/env bash
# MySQL 单条/批量探针（校准用）：启动一次性 MySQL 容器，逐条分类打印。
# 用法：scripts/mysql-probe.sh "SQL1" "SQL2" ...   （或从 stdin 读每行）
# 分类口径与 scripts/mysql-oracle.sh 一致（1064/1065/1149 = syntax-error；
# `?` 语句回退 PREPARE … FROM 上下文；其他 ERROR = exec-error；成功 = ok）。
set -euo pipefail
IMAGE=${IMAGE:-mysql:latest}
CONTAINER="dendro-my-probe-$$"
cleanup() { docker rm -f "$CONTAINER" >/dev/null 2>&1 || true; }
trap cleanup EXIT
docker run -d --name "$CONTAINER" -e MYSQL_ROOT_PASSWORD=oracle -e MYSQL_DATABASE=test "$IMAGE" --skip-log-bin >/dev/null
for _ in $(seq 1 120); do
  docker exec -e MYSQL_PWD=oracle "$CONTAINER" mysql -uroot -N -B -e "SELECT 1" >/dev/null 2>&1 && break
  sleep 1
done
python3 - "$CONTAINER" "$@" <<'PYEOF'
import re, subprocess, sys
container = sys.argv[1]
sqls = sys.argv[2:] or [l.strip() for l in sys.stdin if l.strip()]
ERR_RE = re.compile(r'ERROR (\d+) \(([0-9A-Z]{5})\)(?: at line \d+)?: (.*)', re.S)
def run(args_sql):
    return subprocess.run(["docker","exec","-e","MYSQL_PWD=oracle",container,"mysql","--default-character-set=utf8mb4","-uroot","-N","-B","test","-e",args_sql], capture_output=True, timeout=60)
def classify(sql):
    p = run(f"BEGIN; {sql}; ROLLBACK;")
    err = p.stderr.decode("utf-8","replace")
    m = ERR_RE.search(err)
    if m:
        code, state, msg = m.group(1), m.group(2), m.group(3).strip().splitlines()[0][:160]
        if code in ("1064","1065","1149"):
            if "?" in sql:
                esc = sql.replace("\\","\\\\").replace("'","''")
                pp = run(f"PREPARE _p FROM '{esc}'; DEALLOCATE PREPARE _p;")
                perr = pp.stderr.decode("utf-8","replace")
                if pp.returncode == 0 and not perr.strip(): return "prepare-valid", "", "0"
                m2 = ERR_RE.search(perr)
                if m2 and m2.group(1) not in ("1064","1065","1149"):
                    return "exec-error", m2.group(3).strip().splitlines()[0][:160], m2.group(1)
            return "syntax-error", msg, code
        return "exec-error", msg, code
    if p.returncode != 0:
        return "exec-error", (err.strip().splitlines() or ["(no stderr)"])[0][:160], ""
    return "ok", "", ""
for sql in sqls:
    v, msg, code = classify(sql)
    print(f"{v}\t{code}\t{msg}\t{sql}")
PYEOF
