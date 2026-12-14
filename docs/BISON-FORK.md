# bison fork：版本矩阵、偏差记录与对拍门禁（ARCH PA6）

> `dendrodb/bison#feat/lalr1-rust` fork 的 Rust skeleton 是本仓 PG/MySQL 生产解析器的
> 唯一生成路径（PG `gram_adapt.y` / MySQL `parser_adapt.y` → `-L rust` 直出
> `src/dialect/{pg,my}/parser_gen.rs`）。本文记录版本事实、与上游 3.8.2 的偏差、
> 升级演练流程与对拍门禁；生成物再生成见 `scripts/regen.sh`。

## 1. 版本矩阵（2026-12-13 核对）

| 项 | 值 |
|---|---|
| 上游基线 | GNU Bison **3.8.2**（tag `v3.8.2`，commit `9beba191`） |
| fork 分支 | `dendrodb/bison#feat/lalr1-rust` |
| fork HEAD | `c51c1add`（= 基线之上 6 个提交；PA9 动作子函数化） |
| 本机安装 | `/usr/local/bison-fork/bin/bison`（`3.8.2.3-7434-dirty`；PA9 后已重装 = c51c1add 构建） |
| fork 源码 | `/home/nzinfo/src.db/bison`（升级/重装处；预存脏 `.gitmodules`/`src/parse-gram.{c,h}` 为 goyacc 兼容试验） |
| Rust skeleton | `data/skeletons/lalr1.rust`（fork 新增；**PA9 起动作子函数化**——每规则臂发射 `#[inline(never)] fn yyaction_N`，yyparse 帧恒定不随臂增长，详见 PA9 NOTES） |
| 消费方 | `grammar/pg/adapted/gram_adapt.y`、`grammar/mysql-tidb/adapted/parser_adapt.y` |

生成物指纹（committed 形态；`scripts/regen.sh --check pg my` 逐字节校验）：

| 方言 | 生成物 | 行数 | sha256 |
|---|---|---|---|
| PG | `src/dialect/pg/parser_gen.rs` | 57,955 | `05935ebe84e4c525fe515643481199cef9adf86bee779b5a28ce4492930c1d57` |
| MySQL | `src/dialect/my/parser_gen.rs` | 61,835 | `88dbc104a1ffeb78f5490fd46d6186d28cbe3147fc999f1287be3aadab1375d5` |

## 2. 与上游 3.8.2 的偏差（fork 提交，重放清单）

升级上游时按下列顺序重放（均已合入 fork HEAD）：

1. `8bc4d0fe` feat(rust): Rust skeleton M1——发射层（`rust.m4`/`rust-skel.m4`/`lalr1.rust`）
2. `1af43cfd` feat(rust): yyparse 完整移植 + C/Rust 双跑对拍 harness（M2+M3）
3. `7434da5f` feat(rust): `-L rust` 语言集成 + README-fork + PG 规模编译冒烟（M4）
4. `09c02a40` feat(goyacc): `%type` 重声明宽容化 + `%struct` 块吞除——goyacc 语法兼容
5. `783a4896` fix(rust): token 常量 raw identifier + 局部变量 `yy_` 前缀——goyacc 小写 token 语法兼容
6. `c51c1add` feat(rust): **动作子函数化**（PA9）——每规则臂发射 `fn yyaction_N`
   （`$N`=整 frame take 所有权语义不变；`%parse-param`/yyerror/解析器状态全量
   转发；YYACCEPT/ABORT/ERROR/NOMEM 经 Ctl 返回值统一派发；谓词规则不子函数
   化），`yyparse` 主帧恒定不随动作臂数增长（dendro-parse 实测 SELECT 基线
   1,224→64 KiB，19 倍）；`b4_parse_param_decl` 首参缺逗号缺陷修复；
   `%parse-param` 前导逗号规避写法不再支持（两 adapted 语法已去除，各 1 行）

行为偏差语义：仅新增 `-L rust` 语言与 Rust skeleton；C 输出路径不变（对拍同值）。
fork 源码当前有未提交改动（`.gitmodules`、`src/parse-gram.{c,h}`——goyacc 兼容试验），
属已知 dirty；重装/升级前先按 §4 处置。

## 3. 对拍门禁（每次 fork 升级 / 怀疑生成物漂移时）

```bash
scripts/bison-fork-check.sh        # 指纹 + rust-calc C/Rust 对拍 + regen --check pg my
```

门禁内容：

1. **指纹**：`bison --version`、fork `describe --tags` + HEAD sha + dirty 状态；
2. **rust-calc C/Rust 双跑对拍**：同一语法/词法器/语料下 stock yacc.c 参考 vs
   lalr1.rust 骨架——九表逐值一致、accept/reject/求值/verbose 错误文案/error 恢复流/
   返回码全对齐（`examples/rust-calc/run.sh`，`BISON=$BISON_BIN`）；
3. **生成物字节可复现**：`scripts/regen.sh --check pg my`（重生成与 committed 逐字节一致）。

## 4. 升级演练（上游出新版或重装 fork）

1. fork 源码处置：提交或 stash dirty 改动，保证从干净 HEAD 重放；
2. `git fetch && git rebase v3.8.2`（新基线）→ 按上表重放偏差提交（冲突按 skeleton 补丁语义解决）；
3. `./configure && make && make install`（或同步安装脚本）→ 记录新 `--version`；
4. 跑 `scripts/bison-fork-check.sh`（指纹更新到本文 §1）；
5. `scripts/regen.sh pg my` 若字节漂移：`git diff src/dialect/*/parser_gen.rs | head -200`
   审阅规模；动作臂/桩数核对（`grep -c "TODO(adapt)"`）后重跑全量门禁；
6. `bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-fail-fast'`
   全绿后提交生成物与本文矩阵更新。

## 5. 已知约束

- `gram_adapt.y`/`parser_adapt.y` 要求 `%expect 0`（冲突即失败）；fork 对 goyacc 风格
  语法的宽容化（偏差 4/5）不适用于这两个文件的冲突裁决；
- 生成物 committed，构建期不依赖 bison；本机 1G 内存编译会在 rustc 阶段被 SIGABRT
  （HANDOFF），测试统一走 `ulimit -v 16777216` 门禁；
- `yystack` 栈帧体积与 `core_YYSType` 联动（见 PROGRESS 十四片纪律），fork 升级后若
  发射形态变化需复核默认 2 MiB 测试线程栈。
