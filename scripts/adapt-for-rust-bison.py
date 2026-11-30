#!/usr/bin/env python3
"""adapt-for-rust-bison.py —— 上游 .y -> fork bison（Rust skeleton）适配版。

机械变换（对齐 docs/PROGRESS.md 的换装纪律）：
  1. 删 %{ %} prologue（消费者语言代码；原文落 adapted/*.prologue 参考）
  2. 删 %union 块 -> %define api.value.type {<Value>} + %code top 壳
     （Rust 镜像类型由消费者随动作族翻译逐字段补全；v0 为空结构体）
  3. 删 %pure-parser / %name-prefix / %parse-param / %lex-param
     （骨架 v0：统一 pure 形态、lex-param 由 Lexer 实现自持、parse-param
     透传待 v1；残留即骨架响亮拒绝）
  4. 规则动作 { ... } -> { // 原文逐行注释 }（手译按规则族分批替换注释）
  5. 其余声明（%expect/%locations/%left/%token/%type 等）原样保留

用法：
  python3 adapt-for-rust-bison.py <in.y> <out.y> --value-type <T> [--dialect 名]
产出：<out.y> 与 <out.y>.prologue（原文参考）。

纪律：上游 pristine 文件永不修改；本脚本只产 adapted 变体；已翻译动作
以「非空 Rust 语句」形态驻留 adapted 文件，重跑脚本对已翻译文件是
破坏性的 -> 翻译开始后必须以 adapted 文件为源手工维护（脚本仅首次用）。
"""
import argparse
import sys


def block_span(s, start_pat, open_ch='{'):
    """返回 (start_idx, body_start, body_end_inclusive_close_idx)。"""
    i = s.index(start_pat)
    j = s.index(open_ch, i + len(start_pat))
    depth = 0
    n = len(s)
    k = j
    while k < n:
        if s[k] == '{':
            depth += 1
        elif s[k] == '}':
            depth -= 1
            if depth == 0:
                return i, j + 1, k
        k += 1
    raise SystemExit(f"块不配平：{start_pat!r}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("infile")
    ap.add_argument("outfile")
    ap.add_argument("--value-type", required=True,
                    help="api.value.type 的 Rust 镜像类型名")
    ap.add_argument("--dialect", default="")
    ap.add_argument("--epilogue-out", default="",
                    help="第二个 %% 之后的原文摘除目标文件")
    ap.add_argument("--strip-directives", nargs="*", default=[],
                    help="整行删除的声明（%%pure-parser / %%name-prefix=xx 等，"
                         "写前缀即可，按行首匹配）")
    args = ap.parse_args()

    s = open(args.infile).read()
    orig = s

    # ---- 1) prologue：%{ ... %} -> 摘除，原文另存 ----
    p0 = s.index("%{")
    p1 = s.index("%}", p0)
    prologue = s[p0:p1 + 2]
    s = s[:p0] + s[p1 + 2:]

    # ---- 2) %union -> api.value.type + %code top 壳 ----
    u0, ub, ue = block_span(s, "%union")
    value_block = (
        f"%define api.value.type {{{args.value_type}}}\n"
        f"%code top {{\n"
        f"// TODO(adapt)：{args.value_type} 为 %union 的 Rust 镜像，随动作族\n"
        f"// 翻译逐字段补全（v0 空壳：桩动作不访问字段，可先编译）。\n"
        f"#[allow(non_camel_case_types)]\n"
        f"#[derive(Clone, Default, Debug)]\n"
        f"pub struct {args.value_type};\n"
        f"}}\n"
    )
    s = s[:u0] + value_block + s[ue + 1:]

    # ---- 3) 整行删除的遗留声明 ----
    kept = []
    for line in s.split("\n"):
        stripped = line.strip()
        if any(stripped.startswith(d) for d in args.strip_directives):
            continue
        kept.append(line)
    s = "\n".join(kept)

    # ---- 5) epilogue（第二个 %% 之后的消费者语言原文）摘除另存 ----
    epilogue_note = ""
    if args.epilogue_out:
        second = s.index("\n%%\n", s.index("\n%%\n") + 1)
        epi = s[second + 1:]
        open(args.epilogue_out, "w").write(epi)
        s = s[:second + 1] + (
            "\n// TODO(adapt)：原 epilogue 为消费者语言代码（已摘除至 "
            f"{args.epilogue_out}），按需手译。\n"
        )
        epilogue_note = f"; epilogue 原文 -> {args.epilogue_out}"

    # ---- 4) 规则动作 { ... } -> { // 原文逐行 }（仅首个 %% 之后的正文）----
    first = s.index("\n%%\n")
    head, body = s[:first], s[first:]
    out = []
    i = 0
    n = len(body)
    while i < n:
        c = body[i]
        if c == '{':
            depth = 0
            j = i
            while j < n:
                if body[j] == '{':
                    depth += 1
                elif body[j] == '}':
                    depth -= 1
                    if depth == 0:
                        break
                j += 1
            inner = body[i + 1:j]
            if '$' in inner or '@' in inner:
                # 语义动作（含 $n/@$）-> 逐行原文注释；未译即桩。
                lines = inner.split("\n")
                stub = "{\n"
                for ln in lines:
                    ln = ln.rstrip()
                    stub += ("// C: " + ln + "\n") if ln.strip() else "\n"
                # TODO 用行注释：块注释的 */ 可能落在上游 C 注释内，提前终止之
                stub += "  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩\n}"
                out.append(stub)
                i = j + 1
                continue
        out.append(c)
        i += 1
    s = head + "".join(out)

    open(args.outfile, "w").write(s)
    open(args.outfile + ".prologue", "w").write(prologue)
    removed = len(orig) - len(s)
    print(f"[adapt] {args.infile} -> {args.outfile} "
          f"(体积 {len(orig)} -> {len(s)}, 差 {removed:+d}; "
          f"prologue 原文 -> {args.outfile}.prologue{epilogue_note})")


main()
