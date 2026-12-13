#!/usr/bin/env bash
# PA6 bison fork 对拍门禁：来源指纹 + rust-calc C/Rust 双跑对拍 + 生成物字节可复现。
#
# 用法：scripts/bison-fork-check.sh
# 环境变量：BISON_BIN（缺省 /usr/local/bison-fork/bin/bison）
#           FORK_SRC（缺省 /home/nzinfo/src.db/bison）
# 依赖：gcc、rustc、python3（rust-calc 对拍）、diff/cmp。
# fork 版本矩阵与偏差记录：docs/BISON-FORK.md。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BISON_BIN=${BISON_BIN:-/usr/local/bison-fork/bin/bison}
FORK_SRC=${FORK_SRC:-/home/nzinfo/src.db/bison}

echo "== fork 指纹 =="
"$BISON_BIN" --version | head -1
echo "fork src: $(git -C "$FORK_SRC" describe --tags) @ $(git -C "$FORK_SRC" rev-parse HEAD)"
if git -C "$FORK_SRC" diff --quiet; then
  echo "fork src: clean"
else
  echo "fork src: dirty（未提交改动；升级前先按 docs/BISON-FORK.md 处置）"
fi

echo
echo "== rust-calc C/Rust 对拍（fork 二进制 + fork skeleton）=="
( cd "$FORK_SRC/examples/rust-calc" && BISON="$BISON_BIN" bash run.sh >/tmp/bison-fork-parity.log 2>&1 )
grep -E "OK|FAIL|不一致" /tmp/bison-fork-parity.log | tail -6

echo
echo "== 生成物字节可复现（pg/my regen --check）=="
"$ROOT/scripts/regen.sh" --check pg my

echo
echo "bison-fork-check: 全部通过"
