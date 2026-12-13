#!/usr/bin/env python3
"""PG 可达静默桩审计：TODO(adapt) 桩（无 yyerror 的 bison 默认臂）中，
哪些 lhs 在"从已直译入口臂出发、经直译臂与桩臂 RHS 传播"的可达集内？
显式拒绝臂（含 yyerror）响亮终止，不传播。"""
import re, sys
from collections import defaultdict

src = open('src/dialect/pg/parser_gen.rs', encoding='utf-8').read()
lines = src.splitlines()

ARM = re.compile(r'^\s+(\d+) => \{ // (.+?)/*\s*"([^"]+)":(\d+)\s*\*/\s*$')

arms = []  # (no, lhs, rhs_text, is_stub, is_reject)
i = 0
while i < len(lines):
    m = ARM.match(lines[i])
    if not m:
        i += 1; continue
    no, text, path, yl = int(m.group(1)), m.group(2).strip(), m.group(3), int(m.group(4))
    # 臂体：到下一个臂开始或深度 0 的 "}" 结束（简化：到下一个 ARM 匹配行）
    j = i + 1
    body = []
    while j < len(lines) and not ARM.match(lines[j]):
        body.append(lines[j]); j += 1
    body_s = "\n".join(body)
    is_stub = "TODO(adapt)" in body_s
    is_reject = "yyerror" in body_s
    lhs = text.split(":", 1)[0].strip()
    rhs = text.split(":", 1)[1].strip() if ":" in text else ""
    arms.append((no, lhs, rhs, is_stub, is_reject))
    i = j

print(f"总臂 {len(arms)}；TODO 桩 {sum(1 for a in arms if a[3])}；显式拒绝(含yyerror) {sum(1 for a in arms if a[4] and not a[3])}")

# RHS 符号：裸标识符 = 非终端；带引号 = 终端 token
def rhs_nts(rhs):
    out = []
    for tok in rhs.split():
        t = tok.strip()
        if not t or t.startswith('"') or t.startswith('/*'):
            continue
        t = re.sub(r"[^A-Za-z0-9_$].*$", "", t)  # 剥掉粘连的操作符/标点
        if re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", t) and t not in ("AS",):
            out.append(t)
    return out

# 传播：从直译入口臂的 RHS 出发；桩臂也传播（$$=$1 语义传递）；拒绝臂不传播
reachable = set()
work = []
for no, lhs, rhs, stub, rej in arms:
    if not stub and not rej:  # 直译臂
        work.append(rhs)
reachable_lhs = set()
seen_rhs = set()
while work:
    rhs = work.pop()
    if rhs in seen_rhs: continue
    seen_rhs.add(rhs)
    for nt in rhs_nts(rhs):
        reachable_lhs.add(nt)
        for no, l, r, stub, rej in arms:
            if l == nt and not rej:  # 直译或桩臂继续传播；拒绝臂终止
                work.append(r)

stub_reachable = sorted({(l, r) for no, l, r, stub, rej in arms if stub and l in reachable_lhs})
print(f"\n可达静默桩产生式：{len(stub_reachable)} 个（lhs 去重后 {len({x[0] for x in stub_reachable})} 个）")
for l, r in stub_reachable[:60]:
    print(f"  {l}: {r[:100]}")
if len(stub_reachable) > 60:
    print(f"  … 还有 {len(stub_reachable)-60} 条")
