# dendro-parse 维护手册（生成物 vs 手写物 + 升级 SOP）

> 目标：把“手写移植”限定在**语义动作**与**词法语义**，其余全部生成；任何上游漂移
> 由**测试门**显式暴露，不静默。

## 1. 生成物 / 手写物清单

| 部分 | 来源 | 生成/手写 | 位置 |
|---|---|---|---|
| SQLite LALR 表 | 上游 `lemon.c` + `parse.y`（cc 编 lemon → 跑表 → 提取 `yy_*`） | **生成**（committed） | `src/dialect/slt/{tables_gen,rules_gen,keywords_gen}.rs` |
| SQLite 词法 | `tokenize.c` 语义 | **手写移植** | `src/dialect/slt/lexer.rs` |
| SQLite 语义动作 | `parse.y` C 动作逐条直译 | **手写移植** | `src/dialect/slt/actions.rs` |
| LALR 栈机/错误恢复 | lemon/bison 驱动语义 | **手写移植**（一次性、稳定） | `src/dialect/slt/engine.rs` |
| PG LALR 表（词法码表/规则元数据） | `gram.y` → bison 3.8.2 提取 `yy_*`（旧管线，lexer/账本检索用） | **生成** | `src/dialect/pg/{tables_gen,rules_gen}.rs` |
| PG 解析器+语义动作 | `grammar/pg/adapted/gram_adapt.y` → **fork bison `-L rust` 直出**（动作直译随 `.y` 落入生成物） | **生成**（committed） | `src/dialect/pg/parser_gen.rs` |
| PG 词法 | `scan.l` 语义 | **手写移植** | `src/dialect/pg/lexer.rs` |
| MySQL 解析器 | `grammar/mysql-tidb/adapted/parser_adapt.y` → **fork bison `-L rust` 直出**（未译臂 = `TODO(adapt)` 桩） | **生成**（committed） | `src/dialect/my/parser_gen.rs` |
| MySQL 语义动作 | 上游 C 动作逐条直译（`.y` 桩 → glue 转发） | **手写移植** | `src/dialect/my/bison_glue.rs` |
| MySQL 词法 | TiDB `parser.y` 词法语义 | **手写移植** | `src/dialect/my/lexer.rs` |
| 方言 AST | 镜像上游节点模型 | 手写 | `src/dialect/{slt,pg,my}/ast.rs` |
| AST→IR lowering | — | 手写 | `src/lowering/` |
| 元数据 provider | — | 手写 | `src/meta/` |

**纪律**：`*_gen.rs` 只由工具生成，不手改。手写文件只在动作/词法语义处修改，
并在注释保留上游 C 动作原文（`RULE_C_ACTION` / `// C:` 可查）。

**再生成（一条命令，ARCH PA2）**：

```bash
scripts/regen.sh               # pg + my 就地再生成（fork bison -L rust）
scripts/regen.sh --check pg my # 字节级校验：重生成与 committed 逐字节比较，不落盘
scripts/regen.sh slt           # SQLite：regen bin（cc + 上游 lemon），git diff 自查
scripts/regen.sh --check slt   # SQLite 字节级校验：三张生成表与 committed 逐字节比较
```

fork 二进制指纹、偏差清单与 C/Rust 对拍门禁见 [BISON-FORK.md](BISON-FORK.md)
（`scripts/bison-fork-check.sh`）。

## 2. 上游升级 SOP（SQLite 示例）

```bash
# 1) 同步上游语法/词法（scripts/fetch-grammar.sh）
./scripts/fetch-grammar.sh sqlite          # 记录上游版本

# 2) 重新生成表（需要 cc + 上游 lemon.c；不需要 bison）
cargo run -p dendro-parse --bin regen -- sqlite

# 3) 门禁全跑（新增动作规则会在此失败并列出规则号）
cargo test -p dendro-parse

# 4) 若第 3 步报告 action 未覆盖：在 actions.rs 补动作（参考 rules_gen 的
#    RULE_C_ACTION 原文 + 规则号）；不得用默认臂静默吞掉。
cargo test -p dendro-parse --test action_coverage

# 5) 语料/重建 e2e 若出现**有意**行为变化，审阅后刷新快照：
UPDATE_GAPS=1 cargo test -p dendro-parse --test roundtrip
# （dendro-sql IR 语料：UPDATE_IR_GAPS=1 cargo test -p dendro-sql --test ir_roundtrip）

# 6) 表逐值校验：regen 内部已对规则数/规则文本/关键字做 1:1；CI 可另存
#    bison -v / lemon -s 报告做冲突数对照。
```

PG/MySQL：`scripts/regen.sh pg my`——fork bison `-L rust` 从 `grammar/*/adapted/*.y`
直出 `parser_gen.rs`（语法源为 TiDB `parser.y @ v8.5.0` 改写，非 `sql_yacc.yy`；
PG 锁定 `REL_16_16`）。两文件自带 `%expect 0`，冲突即失败；调用必须从仓库根以
相对路径进行（生成物内嵌路径注释需与 committed 形态一致，`--check` 会校验）。

## 3. 门禁（防维护漂移）

| 测试 | 作用 |
|---|---|
| `tests/action_coverage.rs` | **所有带上游 C 动作的规则必须在 actions.rs 被引用**；regen 新增动作立即失败 |
| `tests/roundtrip.rs::sqlite_compat_corpus_rebuilds` | turso SQLite 语料 SQL→AST→SQL→AST 同构 + 不动点；gap 快照冻结 |
| `tests/sqlite_lowering.rs` | lowering 子集/保守边界（DISTINCT/JOIN 消除、CASE/CAST/CTE/setop） |
| `tests/corpus_slt.rs` | slt 语料 vs sqlite3 oracle 分类基线 |
| `tests/error_spans.rs` / `gaps_golden.rs` | 错误位置/缺口清单 |
| `tests/pg_token_diff.rs` | PG 词法差分（资源较重；本机 8G 下 OOM，CI 跑） |
| `dendro-sql tests/ir_roundtrip.rs` | IR 单位 e2e（SQL→IR→SQL→IR），gap 快照 |

**快照刷新纪律**：gap 文件变化必须人工审阅 diff（新增=新缺口/回归，减少=覆盖提升），
禁止无审阅 `UPDATE_*_GAPS=1` 提交。

## 4. 已知未修（见 DEVIATIONS D-12/D-23/D-25 等）

- 解析器错误恢复路径仍有少量 **panic**（不完整 `CAST`、`WINDOW` 变体、`RECURSIVE` 等）；
  语料 gap 中记录，按优先级修（目标：一律 `ParseError` 带 span）。
- `pg_token_diff` 资源占用大（本机 SIGKILL），需 CI/内存上界。
- CTE `MATERIALIZED` 属性当前不进入 IR（同方言语义保留待方言 Op）。
- **深嵌套 × debug 构建 × 2 MiB 测试线程栈**（2026-12-13 实测）：MySQL 方言
  AST 析构递归在 debug 帧宽下 ~200 层括号嵌套即爆默认测试线程栈（PG/slt
  同量级更宽）；release 基准（`tests/parse_bench` 999 层）不受影响。入口预算
  `limits::MAX_NEST_DEPTH = 2000` 在 release 语义下仍合理；debug 单测如需
  深嵌套用更大栈的测试线程或降深度（`tests/parse_budget.rs` 用 50 层）。

## 5. 设计原则（不要回退）

1. **表来自上游工具本体**（SQLite=lemon、PG/MySQL=bison），保证状态合并/冲突裁决逐值同构；
2. **词法/动作手写移植**，逐条保留上游原文注释；未移植 → **显式 Unsupported**，不静默；
3. **SQL→IR→SQL 的 e2e 以 IR 为单位**（同方言不跨 std 转换；跨方言才 legalize）；
4. 生成物 committed，构建期不依赖 bison/lemon/cc。
