# bison fork PA9：动作子函数化（帧缩小）——对接笔记（ARCH PA9）

> 本笔记由 PA9 工作分支 `feat/pg-pa9-skeleton` 携带，供合入 `docs/BISON-FORK.md`
> 版本矩阵与偏差账时摘抄。基线：本仓 `e1edd20`（片 30 后）；
> fork：`/home/nzinfo/src.db/bison` 分支 `feat/lalr1-rust`（基于 `783a4896` 的
> 未提交工作树改动，PA9 提交后以该提交哈希为准）。

## 1. 变更内容（fork 侧）

`data/skeletons/lalr1.rust` + `data/skeletons/rust.m4`：

- **动作子函数化**：每条含动作的规则发射一个模块级 `#[inline(never)] fn
  yyaction_N`，动作文本（scan-code 展开后）逐字节原样内嵌。同一份
  `b4_actions` muscle 经 `m4_pushdef` 换装 `b4_case` 跑两遍：一遍发射函数体
  （`b4_action_subfn_case`），一遍在 `yyparse` 的 `match yyrule` 臂发射调用
  +回写（`b4_action_call_case`）。
- 子函数签名（对照 yacc.c 动作可见面，全量转发）：
  - `yyframe: &mut [T]` / `yyflocs: &mut [YyLoc]`——RHS 值/位置帧
    （`$N = mem::take` 所有权语义不变；`mut` 绑定使动作内 `&mut yyframe`
    重借用（`actions::take_node(&mut yyframe, …)` 一类助手调用）保持合法）；
  - `yyloc_in: YyLoc`——YYLLOC_DEFAULT 默认合并后的 `@$` 初值（动作经
    局部 `yyloc` 读改后随返回值带回）；
  - `yyerrstatus: &Cell<i32>` / `yychar: &Cell<i32>`——`yyerrok` /
    `yyclearin` / `YYRECOVERING` 所需解析器状态；
  - `yyerror: &mut dyn FnMut(&YyLoc, &str)` 与全部 `%parse-param` 逐参转发。
  - 返回 `(yyval, yyloc, Ctl)`：`$$`、可能被动作改写的 `@$`、控制流。
- 控制流协议：`YYACCEPT/YYABORT/YYERROR/YYNOMEM` 由子函数内的同名闭包写入
  局部 `Ctl` Cell（枚举提升到模块级），经返回值带回 yyparse 在 match 后统一
  派发（与 v0 的「动作后派发」语义等价）。`YYBACKUP` 仍为响亮 panic（v0）。
- 谓词规则（`b4_predicate_case`）不子函数化：条件失败须直跳 ErrorLab，仍留在
  yyparse 内联臂（PG/MySQL/rust-calc 均无谓词规则，路径仅为兼容保留）。
- `%parse-param` 形参/实参表由 rust.m4 新宏 `b4_subfn_parse_param_decls/args`
  生成：复用上游 `b4_param_decls` 的 `(b4_parse_param)` 调用约定（[$@] 重引号
  → m4_map 逐「对」应用），逐元素剥前导逗号/空白（兼容适配语法首参前导逗号
  写法与 `mut` 前缀）；实参表另剥冒号后类型段。约束沿用上游：类型实参不得含
  顶层逗号（`HashMap<K, V>` 需 typedef 中转）。

## 2. 帧效果（ARCH PA9 验收指标）

`tests/pg_trigger_rule_pa8_roundtrip.rs::stack_frame_probe`（PROBE_CASE=select，
debug 构建，线程栈二分）：

| 形态 | SELECT 基线通过的最小线程栈 |
|---|---|
| PA8/片 30（动作内联，committed e1edd20） | 1224 KiB（1216 KiB 即溢出） |
| PA9（动作子函数化） | 64 KiB（32 KiB 溢出）——**19 倍缩小，验收线 256 KiB 的 1/4** |

其余探针（debug 构建，PA9 后）64 KiB 全绿：trigger/rule（20 参 EXECUTE FUNCTION、
12 段 DO UPDATE）、createdb/stats、fdw、opclass、alter_all、grant、func/array 组；
func/array 的 64/128 失败为探针 CASE 名不匹配（未知 CASE panic，非栈问题）。

yyparse 自身帧只剩 LALR 栈机状态（三栈 Vec 句柄 + `yylval: CoreYySType`
496 B + Cell 状态），与含动作规则数无关；动作局部量/中间值随子函数帧分散。

## 3. 生成物与本仓对接

- `scripts/regen.sh pg my`（BISON_BIN=/usr/local/bison-fork/bin/bison）已在本
  分支重跑；`--check` 会报漂移——见 §4。
- PG 2,255 个动作子函数 / MySQL 1,992 个；逐臂动作文本与 PA8 生成物逐字节
  一致（syncline 注释行归一化后比对；脚本内嵌比对通过）。
- rustc（edition 2021）编译零新增告警：生成文件 0 告警（仓内既有 7 条告警
  均在非生成文件）。

## 4. 预存在漂移（与 PA9 无关，提请处置）

**HEAD `e1edd20` 的 committed `parser_gen.rs` 相对 committed adapted 语法本就
漂移**（旧 bison + 旧 skeleton 复跑 `regen.sh --check` 同样失败）：MySQL 语法的
148 个动作含 `yyerror(&yyflocs[…], "unsupported: …")` 消息行（接受/拒绝行为
不变，仅错误消息从 generic 变为显式 unsupported 文案），committed parser_gen
缺失这些行；另有若干 `/* "…":LINE */` 行号漂移（约 ±2 行）。本分支的
parser_gen 按 committed 语法忠实重生成（含这些消息行）。若门禁要求先修复
漂移再落 PA9，可只取 fork 提交、把本分支 parser_gen 的 diff 中的「漂移行」
剔除后重放——但更推荐直接按新语法重生成（即本分支现状），并让 oracle/回归
门禁裁决。

## 5. 验证记录

- fork `examples/rust-calc/run.sh`：C/Rust 双跑对拍全绿（求值、verbose 期望集
  文案、error 恢复 + `yyerrok`、返回码），九表+translate 一致。
- 语法形态覆盖：无 %parse-param（rust-calc）、首参前导逗号+多参
  （PG/MySQL 形态微缩样例）均编译/对拍通过。
- 本仓全量门禁 `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test
  -p dendro-parse --no-fail-fast'`：75 suites + doc-tests 全绿（TEST_RC=0，
  零失败、零栈溢出）。
- 帧探针（PROBE_CASE=select|trigger|rule 二分）结果见 §2。

## 6. 安装/复跑要点（协作者视角）

```
# fork 侧（/home/nzinfo/src.db/bison，分支 feat/lalr1-rust）
make src/bison                       # po 目录已知不可用，仅装二进制+数据
sudo cp src/bison /usr/local/bison-fork/bin/bison
sudo cp -rL data/skeletons/. /usr/local/bison-fork/share/bison/skeletons/
sudo cp -rL data/m4sugar/.   /usr/local/bison-fork/share/bison/m4sugar/
# 本仓侧
BISON_BIN=/usr/local/bison-fork/bin/bison scripts/regen.sh pg my
scripts/bison-fork-check.sh          # rust-calc 对拍 + regen --check（注意 §4 漂移）
```
