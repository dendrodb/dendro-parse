#!/usr/bin/env bash
# PA4 升级演练：抓取候选 ref 到临时目录，与 committed 逐文件 diff 报告；不写库。
#
# 用法：scripts/upstream-dry-run.sh <dialect>=<NEWREF> [...]
# 例：  scripts/upstream-dry-run.sh pg=REL_16_17 my=mysql-8.4.0
#
# 真实升级步骤见 docs/UPSTREAM-GRAMMAR.md §3；
# 升级后回滚：git restore grammar/ grammar/upstreams.tsv
# （grammar/ 与锁定表 committed 后由 git 托管，回滚即恢复到升级前字节状态。）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

if [ $# -eq 0 ]; then
  echo "用法: $0 <dialect>=<NEWREF> [...]" >&2
  exit 2
fi

for arg in "$@"; do
  case "$arg" in
    *=*) d=${arg%%=*}; ref=${arg#*=} ;;
    *) echo "参数须为 dialect=REF 形式: $arg" >&2; exit 2 ;;
  esac
  dest="$TMP/$d"
  mkdir -p "$dest"
  echo "== 抓取 $d @ $ref（演练，不落盘）=="
  bash "$ROOT/scripts/fetch-grammar.sh" --ref "$d=$ref" --dest "$dest" "$d"
  echo
  echo "== $d -> $ref 版本差异报告 =="
  # fetch-grammar.sh --dest 会在目标目录下再建方言子目录（dest/<dialect>/…）
  if [ -d "$dest/$d" ]; then filedir="$dest/$d"; else filedir="$dest"; fi
  changed=0
  for f in "$filedir"/*; do
    name=$(basename "$f")
    committed="$ROOT/grammar/$d/$name"
    if [ ! -f "$committed" ]; then
      echo "  新增: $name（$(( $(wc -l < "$f") )) 行）"
      changed=1
      continue
    fi
    if cmp -s "$f" "$committed"; then
      echo "  一致: $name"
    else
      delta=$(diff "$committed" "$f" | grep -c '^[<>]' || true)
      adds=$(diff "$committed" "$f" | grep -c '^>' || true)
      dels=$(diff "$committed" "$f" | grep -c '^<' || true)
      echo "  变更: $name（+${adds} / -${dels} 行；共 ${delta} 处）"
      changed=1
    fi
  done
  [ "$changed" = 0 ] && echo "  （与当前锁定完全一致——无需升级）"
  echo
done

echo "演练完成（临时目录已清理，库内文件未改动）。"
echo "真实升级：改 grammar/upstreams.tsv 对应方言所有行的 ref → scripts/fetch-grammar.sh <dialect>"
echo "          → scripts/regen.sh <dialect> → cargo test 全量门禁。"
echo "回滚：git restore grammar/ grammar/upstreams.tsv"
