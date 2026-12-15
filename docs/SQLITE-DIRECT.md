# SQLite 直连支持（parse 库，无 wire / 不走网关）

SQLite 没有像 PostgreSQL/MySQL 那样的网络 wire 协议；它由 `dendro-parse` 库
**进程内直接支持**：调用方把 SQL 文本交给本库的稳定 API，即可得到方言 AST、
canonical SQL 重建或统一 `dendro-ir` SSA。该路径不依赖 `dendro-gate`、不定义
任何 wire 消息、也不要求网络/服务端进程。

## 1. 稳定入口

```rust
use dendro_parse::sqlite;

let batch = sqlite::parse("SELECT 1")?;          // SQL 文本 -> sltAST (Batch)
let text  = sqlite::unparse(&batch);             // AST -> canonical SQL
let (module, root) = sqlite::parse_sqlite_to_ssa("SELECT 1")?; // -> dendro-ir SSA
let (module, root) = sqlite::parse_sqlite_to_ssa_with_meta(sql, &meta)?;
```

- `sqlite::parse`：`src/dialect/slt`（grammar 自有化解析器）。解析失败为
  `dendro_parse::ParseError::{Syntax,Unsupported}`，带字节 span/行列位置；
  未实现的产生式（当前冻结边界见 `docs/BOUNDARY-sqlite.md`：vtab 族与
  ORDERED SET）以 `Unsupported` 响亮拒绝，绝不静默错译。
- `sqlite::unparse`：sltAST → canonical SQL（再解析 AST 同构 + 不动点；
  不承诺与输入逐字节相同；未改写语句原文回放由上层用 span 切片）。
- `sqlite::parse_sqlite_to_ssa[_with_meta]`：sltAST → `dendro-ir` SSA Module；
  SQL 标准构件走 `std.*` 标准通道，SQLite 专有构件走 `sqlite.*` 方言通道
  （通道词汇定义在 dendro-ir，见 `docs/ADR-unified-ir-channels.md`）。
- 旧的 `dendro_parse::slt::{parse, unparse}` 与
  `dendro_parse::lowering::sqlite::*` 保持兼容；`sqlite` 是其直连门面。

## 2. 解析器来源与生成方式

- 语法/词法来源：SQLite 官方 `parse.y` / `tokenize.c` / `mkkeywordhash.c` /
  `lemon.c` / `lempar.c` @ **version-3.50.4**（锁定表
  `grammar/upstreams.tsv`；参考树 `readonly.refer/sqlite` 与 SQLite 的 Rust
  复刻 `readonly.refer/turso` 用于行为/语料校准）。
- **解析器表必须生成**：`scripts/regen.sh slt` 编译仓库内上游 `lemon.c` 本体
  对 `parse.y` 产表，机械提取为 `src/dialect/slt/{tables_gen,rules_gen,keywords_gen}.rs`
  （与上游 `lemon -s` 583 状态/0 冲突逐值同构）；`scripts/regen.sh --check slt`
  字节级校验生成物（生成器不在运行期/测试期使用；库本身无 C 依赖）。
- Rust 侧 `src/dialect/slt/{engine,lexer,actions}.rs` 是上游 `lempar.c`/
  `tokenize.c`/`parse.y` 动作的 Rust 语义移植；若未来移除 regen 期 C 工具链，
  可在保持逐值同构门禁下 Rust 复刻 lemon（评估见
  `docs/ADR-sqlite-lemon-rust.md`）。

## 3. 对齐验证（SQLite 3.50.4）

- oracle 快照：`tests/corpus/sqlite_oracle.json`（`scripts/sqlite-oracle.sh`，
  真实 SQLite 3.50.4 CLI 对 `sqlite_compat.txt` 分类；2,234 条 → 双接受
  2,230 / 双拒绝 4 exact 4 / 缺口 0 / 硬错位 0）。
- 真实世界抽样：`tests/corpus/sqlite_regress_sample.json`
  （`scripts/sqlite-regress-sample.sh`，Turso `sqlite/conformance/sqlite-sqltests`
  9 文件 setup/test 块 SQL；2,397 条 → 双接受 2,394 / 双拒绝 3 exact 3 /
  缺口 0 / 硬错位 0）。
- 行为契约：`spec/sqlite-alignment.allium` + `tests/spec_sqlite_alignment.rs`
  （allium v3，`check`/`analyse` 零诊断；快照 invariants 全绿）。

## 4. 消费方边界

- `dendro-parse` 不依赖 `dendro-gate`/`dendro-core`/`sqlparser`；SQLite 直连
  消费方（Rust 嵌入、应用/测试工具）直接依赖本库；依赖方向为
  `consumer (lib) -> dendro-parse -> dendro-ir`。
- 需要 SQLite 生态 C ABI 的嵌入场景归 `dendro-sqlite`/engine 侧处理；本库
  只负责 SQL 解析、AST、canonical 重建与统一 IR 发射。SQLite 路径没有 wire
  信封，不经过网关。
