#!/usr/bin/env python3
"""MySQL rules_gen.rs 提取器（TODO PP3：R_*/RULE_TEXT/RULE_C_ACTION 对齐 PG 账本检索）。

从 src/dialect/my/parser_gen.rs 的动作臂注释机械提取：
  N => { // lhs: rhs symbols/* "grammar/...y":LINE  */
臂内开头的连续 `// C:` 块 = 上游 C 动作原文（未直译的 TODO(adapt) 桩同样携带原文）。

编号 = bison rust match arm 号（= bison 用户规则号）；只覆盖带动作的规则
（无动作的纯传递规则不在生成物中，与 PG rules_gen 全规则覆盖不同——账本检索
只需带动作规则）。

用法：python3 scripts/my-rules-gen.py
输出：src/dialect/my/rules_gen.rs
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src/dialect/my/parser_gen.rs"
OUT = ROOT / "src/dialect/my/rules_gen.rs"

ARM_RE = re.compile(r'^\s+(\d+) => \{ // (.+?)\/\* "([^"]+)":(\d+)\s+\*/\s*$')
C_PREFIX = "// C: "

def main():
    text = SRC.read_text(encoding="utf-8")
    lines = text.splitlines()
    entries = []  # (arm_no, lhs, rule_text, y_line, c_action)
    i = 0
    while i < len(lines):
        m = ARM_RE.match(lines[i])
        if not m:
            i += 1
            continue
        arm_no, rule_text, path, yline = int(m.group(1)), m.group(2).strip(), m.group(3), int(m.group(4))
        lhs = rule_text.split(":", 1)[0].strip()
        # 收集臂内开头的连续 `// C:` 块（允许其间纯空行）
        c_lines = []
        j = i + 1
        seen_c = False
        while j < len(lines):
            ln = lines[j]
            if ln.startswith(C_PREFIX):
                c_lines.append(ln[len(C_PREFIX):])
                seen_c = True
                j += 1
                continue
            if seen_c and ln.strip() == "" and j + 1 < len(lines) and lines[j + 1].startswith(C_PREFIX):
                c_lines.append("")
                j += 1
                continue
            break
        entries.append((arm_no, lhs, rule_text, yline, "\n".join(c_lines)))
        i = j

    if not entries:
        sys.exit("未提取到任何动作臂——parser_gen.rs 形态变化？")

    # 命名：R_<lhs sanitized>_<occurrence-within-lhs>
    occ = {}
    consts = []
    for arm_no, lhs, _, _, _ in entries:
        safe = re.sub(r"[^A-Za-z0-9]", "_", lhs)
        occ.setdefault(safe, 0)
        occ[safe] += 1
        consts.append((safe, occ[safe], arm_no, lhs))
    assert len(consts) == len(entries)

    def rust_str(s: str) -> str:
        return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'

    out = []
    out.append("//! 规则元数据（parser_gen.rs 动作臂机械提取，勿手改）：规则号常量、规则文本、上游 C 动作原文。")
    out.append("//! 生成：`python3 scripts/my-rules-gen.py`（编号 = bison rust match arm 号 = 用户规则号；")
    out.append("//! 只覆盖带动作的规则——无动作的纯传递规则不在生成物中）。账本检索用，与")
    out.append("//! `docs/ACTION-TRANSLATION-MYSQL.md` §4 的 `adapted 行号快照` 对照。")
    out.append("")
    out.append("#![allow(clippy::all)]")
    out.append("")
    for safe, k, arm_no, lhs in consts:
        out.append(f"pub const R_{safe}_{k}: i32 = {arm_no};")
    out.append("")
    out.append("pub static RULE_TEXT: &[&str] = &[")
    chunk = []
    for arm_no, lhs, rule_text, _, _ in entries:
        chunk.append(rust_str(rule_text))
    out.append(",".join(chunk))
    out.append("];")
    out.append("")
    out.append("pub static RULE_C_ACTION: &[&str] = &[")
    chunk = []
    for arm_no, lhs, _, _, c_action in entries:
        chunk.append(rust_str(c_action))
    out.append(",".join(chunk))
    out.append("];")
    out.append("")

    OUT.write_text("\n".join(out), encoding="utf-8")
    print(f"rules_gen.rs 已生成：{len(entries)} 个带动作规则（arm {entries[0][0]}..{entries[-1][0]}）→ {OUT}")

if __name__ == "__main__":
    main()
