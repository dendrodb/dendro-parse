# ADR: SQLite 解析器生成器——上游 C lemon 保持 vs Rust 复刻 lemon

- 状态：评估完成（2026-12-16）；**决定：保持上游 `lemon.c` 仅作 regen 期生成器，
  新增 `scripts/regen.sh --check slt` 字节校验；Rust 复刻 lemon 作为有条件的未来项。**
- 关联：`docs/UPSTREAM-GRAMMAR.md` §4.2、`docs/BOUNDARY-sqlite.md`、
  `docs/SQLITE-DIRECT.md`、`src/bin/regen.rs`、`src/dialect/slt/`。
- 参考：`readonly.refer/sqlite`（SQLite C 源）与 `readonly.refer/turso`
  （SQLite 的 Rust 复刻）；用户要求「解析器需要是生成，必要时可 rust 复刻
  lemon；SQLite 通过 parse 库直接支持，没有 wire 形式，不走网关」。

## 1. 现状（事实）

- SQLite 语法/词法锁定 `version-3.50.4`（`grammar/upstreams.tsv`）：
  `parse.y`、`tokenize.c`、`mkkeywordhash.c`、`lemon.c`、`lempar.c` 在仓内
  有哈希校验。解析器表（`tables_gen.rs` / `rules_gen.rs` / `keywords_gen.rs`）
  **由上游 lemon 本体生成**：`src/bin/regen.rs::regen_sqlite` 用 `cc` 在
  `/tmp` 编译 `lemon.c`（每次重编，避免升级后复用旧二进制），跑
  `lemon -q -s -T lempar.c parse.y` 产 `parse.c`，机械提取 `yy_*` 表；
  `lemon -s` 报告 583 状态 / 0 冲突。提取表与上游生成 C 代码逐值同构。
- 运行期/构建期无 C 依赖：`src/dialect/slt/{engine,lexer,actions}.rs` 是
  `lempar.c`/`tokenize.c`/`parse.y` 动作的 Rust 语义移植，库只含 Rust 代码
  与 committed 数据表；`dendro-parse` 不链接 libsqlite3、不依赖 C 产物。
- 生成器可复现性：新增 `scripts/regen.sh --check slt`（见 §3）对
  `tables_gen.rs`/`rules_gen.rs`/`keywords_gen.rs` 做**逐字节**校验，防生成物
  漂移。
- Turso（Rust 复刻）参考事实：其 `sqlite/parser` 是 SQLite 词法/语法动作的
  Rust 移植（AST/解析器实现独立，以防 `%fallback` 等特殊语义手工处理），
  并非可直接替换本仓 sltAST 的生成器；其 `lemon-rs` 相关工程仍在
  `build.rs` 里编译改过的 C `lemon.c`（不是纯 Rust 生成器）。

## 2. 选项比较

| 选项 | 做法 | 优点 | 代价/风险 | 判定 |
|---|---|---|---|---|
| A 上游 C lemon（现状） | `lemon.c` 仅在 regen 期由 `cc` 编译，生成 committed 表；运行时纯 Rust | 与 SQLite 官方表逐值同构；原文 public domain；零运行期/构建期 C 依赖；升级 `lemon.c`/`parse.y` 即复现 | regen 机器需要 C 编译器（CI/发布若要求完全无 C 工具链才有缺口） | **采用** |
| B Rust 复刻 lemon 生成器 | 用 Rust 重写 lemon 的语法预处理/LALR 构造/冲突裁决/表发射（~6k 行 C），产同一组表 | 纯 Rust 工具链可再生成；长期可维护性 | 需证明与上游逐字节同表（状态编号、default/shift-reduce 压缩、fallback/wildcard、MULTITERMINAL、规则优先级裁决等细节多）；移植期风险高；当前 regen 不是产品构建路径 | 条件性未来项 |
| C 采用 lemon-rs / Turso 解析器 | 换生成器或换手写/移植解析器 | 现成 Rust 实现 | 会替换已验证 `sltAST`+409 动作直译路径，需重做 AST 等价/语义（BETWEEN/AND、fallback、wildcard、vtab）；偏离「表由上游 lemon 生成」的对齐路线 | 否决（仅作行为参考） |

## 3. 本阶段落地

1. 保持选项 A：上游 `lemon.c` + `parse.y` 生成表；运行时 Rust 移植不变。
2. 补齐生成物门禁：`src/bin/regen.rs` 增加 `--check` 模式，生成内容不落盘、
   与 committed 文件逐字节比较并报告首个差异；`scripts/regen.sh --check slt`
   调用它（此前仅 pg/my 支持 `--check`）。`scripts/regen.sh slt` 仍就地
   再生成。
3. 文档记录（本 ADR + `docs/SQLITE-DIRECT.md` + `docs/UPSTREAM-GRAMMAR.md`
   更新）：表来源/许可证/生成命令/无 C 运行期依赖/升级与回滚流程。
4. 若未来出现「regen 环境禁止 C 编译器」或需要修改 lemon 自身的硬约束，再
   启动选项 B：以 `scripts/regen.sh --check slt` 的字节一致 + 全量 slt 对齐
   套件（oracle/regress/allium）作为验收门禁，逐表移植并在 CI 双跑比对；
   在此之前不引入第二套生成器，避免双源漂移。
