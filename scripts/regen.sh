#!/usr/bin/env bash
# 一条命令再生成（ARCH PA2 验收）：pg/my = fork bison -L rust 直出 parser_gen.rs；
# slt = cargo run --bin regen（内部编译上游 lemon）。
#
# 用法：
#   scripts/regen.sh [dialect...]            # 就地再生成（缺省 = pg my）
#   scripts/regen.sh --check [dialect...]    # 字节级校验：重生成并与 committed 比较，不落盘
#
# 再生成必须从仓库根以相对路径调用 bison（生成物内嵌 `// Source grammar:` 与
# `/* "<path>":LINE */` 注释按调用路径原样落盘；committed 形态 = 仓库根相对路径）。
# 校验时仅把 -o 输出路径注释归一化为 committed 路径后逐字节比较。
# 退出码：0 = 一致/成功；1 = 生成物漂移；2 = 用法错误。
# fork 二进制与来源见 docs/BISON-FORK.md；升级 SOP 见 docs/UPSTREAM-GRAMMAR.md。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BISON_BIN=${BISON_BIN:-/usr/local/bison-fork/bin/bison}
CHECK=0
DIALECTS=()
for a in "$@"; do
  case "$a" in
    --check) CHECK=1 ;;
    pg|my|slt) DIALECTS+=("$a") ;;
    *) echo "未知参数 $a（支持 --check pg my slt）" >&2; exit 2 ;;
  esac
done
[ ${#DIALECTS[@]} -eq 0 ] && DIALECTS=(pg my)

mkdir -p "$ROOT/target/regen-check"
TMP_REL="target/regen-check"

for d in "${DIALECTS[@]}"; do
  case "$d" in
    pg|my)
      case "$d" in
        pg) y="grammar/pg/adapted/gram_adapt.y" ;;
        my) y="grammar/mysql-tidb/adapted/parser_adapt.y" ;;
      esac
      gen_rel="$TMP_REL/$d/parser_gen.rs"
      mkdir -p "$ROOT/$TMP_REL/$d"
      gen="$ROOT/$gen_rel"
      # 仓库根 + 相对路径调用：与 committed 生成形态一致
      (cd "$ROOT" && "$BISON_BIN" -L rust -o "$gen_rel" "$y" >/dev/null)
      # 仅归一化 -o 输出路径注释（grammar 路径已是相对形态）
      sed -i "s|$gen_rel|src/dialect/$d/parser_gen.rs|g" "$gen"
      out="$ROOT/src/dialect/$d/parser_gen.rs"
      if [ "$CHECK" = 1 ]; then
        if cmp -s "$gen" "$out"; then
          echo "$d: 字节一致 ✓"
        else
          echo "$d: 生成物漂移 ✗（committed 与 regen 不一致；diff 前 20 行）" >&2
          { diff "$out" "$gen" | head -20; true; } >&2
          exit 1
        fi
      else
        cp "$gen" "$out"
        echo "$d: 已再生成 $out"
      fi
      ;;
    slt)
      if [ "$CHECK" = 1 ]; then
        (cd "$ROOT" && cargo run -q -p dendro-parse --bin regen -- sqlite --check)
        echo "slt: 字节一致 ✓"
      else
        (cd "$ROOT" && cargo run -q -p dendro-parse --bin regen -- sqlite)
        echo "slt: regen bin 已执行（git diff src/dialect/slt 自查）"
      fi
      ;;
  esac
done
