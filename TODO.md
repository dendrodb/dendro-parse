# TODO — dendro-parse（SQL 解析实现）

- 基线：`main` @ `e8db1b4`（2026-12-11 review）
- 边界：本仓负责 SQL 文本 → 方言 AST；spec 见 `dendro-ir/spec/sql-frontend.allium`
- 架构问题见 [ARCH-TODO.md](ARCH-TODO.md)

## P0 — 解析闭环

- [ ] **PP1 PG P1：AST/动作直译完成**
  - 现状：`docs/PROGRESS.md` 显示 PG 奠基已提交（519 终端/3285 规则/6223 状态），
    YyLexer 接胶与端到端 smoke 已绿；AST 节点镜像与动作直译仍待补全。
  - 验收：PG 16 常用语句（SELECT/DML/DDL/CTE/窗口/事务）AST 与上游 `pg_query` 对齐；
    golden 语料 + 错误位置测试。

- [ ] **PP2 PG 验收语料与缺口清单**
  - 要求：建立 PG slt/golden 语料，逐语句标注 supported/unsupported；禁止静默降级。
  - 验收：CI 分类基线与 oracle 零错位。

- [ ] **PP3 MySQL P2**
  - 现状（2026-12-12 首片）：语法源已按许可结论换为 **TiDB `parser.y @ v8.5.0`**
    （`grammar/mysql-tidb/`；BSD-style QL-LICENSE + Apache-2.0），fork bison
    `-L rust` 直出 `src/dialect/my/parser_gen.rs`（55,000 行，sha256
    `33b205d4…`，`TODO(adapt)` 1,797）。已落地：
    - 词法器 `src/dialect/my/lexer.rs`（标识符/反引号/整数/小数/浮点/单双引号
      字符串转义/`SELECT FROM WHERE AS TRUE FALSE NULL DUAL`/注释/`=`/标点；
      TiDB 专有语句首关键字/双词前缀在语句起始位置显式 Unsupported）；
    - AST `src/dialect/my/ast.rs`（TiDB 节点镜像：`SelectStmt`/`SelectField`/
      `ColumnName`/`ValueExpr`/`TableRefsClause`/`Join`/`TableSource` 等）；
    - 动作直译 **48 臂** + 显式拒绝 **101 臂** + 防御性拒绝 23 处；首片五形态
      `SELECT 1` / `SELECT 'x'` / `SELECT col` / `SELECT col FROM t` /
      `SELECT * FROM t` 端到端可用；
    - `my::parse` + `my::unparse`，`tests/my_select_roundtrip.rs`（8 例）与
      `tests/my_lexer.rs`（9 例）全绿；账本
      [docs/ACTION-TRANSLATION-MYSQL.md](docs/ACTION-TRANSLATION-MYSQL.md)。
  - 原“`sql_yacc.yy @ mysql-8.0.46` + `%expect 63`”条目已过时：MySQL 官方
    语法为 GPLv2-only，仅作行为参考；语法/表/动作一律来自 TiDB 源。
  - 下一步：关键字表扩展（让 JOIN/GROUP/ORDER/LIMIT/… 的拒绝臂可达）→
    WHERE 比较 + AND/OR → DISTINCT/SELECT options → JOIN → 类型化字面量；
    并生成 MySQL 侧 `rules_gen.rs`（`R_*`/`RULE_TEXT`）对齐 PG 账本检索。
  - 验收：可解析语句覆盖率清单 + golden；未译产生式必须显式 Unsupported，
    禁止静默空值；TiDB 专有特性按 token/语句维度显式拒绝。

- [ ] **PP4 SQLite P0 边界收口**
  - 现状：虚拟表族 13 条规则显式 Unsupported；WITHIN GROUP 依赖 build flag。
  - 验收：明确产品是否需要 vtab/ORDERED SET；若需要则实现，否则在 README/错误信息中冻结。

## P1 — 契约与工程

- [ ] **PP5 稳定 AST 接口与版本**
  - 现状：AST 为上游节点镜像，未声明版本/兼容策略；dendro-gate 钉旧 rev。
  - 验收：AST schema 版本号 + 语义化变更规则 + 与 dendro-gate 的 conformance 测试。

- [ ] **PP6 错误模型**
  - 要求：语法错误带位置；unsupported 带产生式名；错误码映射到 SQLSTATE（与
    `dendro-ir/spec/wire.allium` 对齐）。
  - 验收：错误 golden + 与 dendro-gate 的协议错误映射测试。

- [ ] **PP7 上游 grammar 同步 SOP**
  - 现状：`docs/UPSTREAM-GRAMMAR.md` 已有锁定与抓取流程。
  - 验收：升级脚本可复现；升级后全量 golden/roundtrip 绿。

- [ ] **PP8 性能与内存纪律**
  - 要求：大 SQL/深嵌套不 OOM；解析时间有基准；遵守 HANDOFF 的 1G 内存约束。
  - 验收：深嵌套/大 IN 列表/长表达式基准与上限。

- [ ] **PP9 与 dendro-gate 的 lowering 契约**
  - 要求：dendro-gate WS1 直接从方言 AST lowering 到 Plan IR；本仓提供稳定遍历 API。
  - 验收：PG/SQLite 各一组 AST→Plan IR 端到端测试。

## 新方向（2026-12-11）

- [x] **PP10 bison Rust skeleton 接入**
  - 使用 `dendrodb/bison#feat/lalr1-rust` 生成 Rust parser；按 `docs/ADR-parser-layering.md`
    为 PG/MySQL 方言增加 `api.value.type`/`YyLexer` 适配。
  - 验证（2026-12-12）：`dendrodb/bison#feat/lalr1-rust`（783a4896）在 GNU Bison 3.8.2
    下 `examples/rust-calc/run.sh` 全绿：九表逐值一致、C/Rust stdout 双跑一致。
  - 完成（2026-12-01 管线 / 2026-12-12 复验）：`grammar/pg/adapted/gram_adapt.y`
    → `src/dialect/pg/parser_gen.rs`（51,935 行）；lexer smoke 全绿；fork 对拍通过。
  - 验收：表一致性 + C/Rust 双跑对拍 + 上游 golden；PG 6223 状态保持绿。

- [ ] **PP11 Level 1：SQL→IR→SQL canonical 一致**
  - 归一化空白/注释后语句完全一致；未改写语句可回放原文。
  - 验收：canonical roundtrip 测试；改写语句 AST/结构等价。

- [ ] **PP12 sqlite 库边界**
  - `sqlite/`（C + Rust 重写）作为 parse 相关库/oracle，不进入 dendro-gate wire 依赖。
  - 验收：目录/依赖边界 + oracle 测试说明。

- [ ] **PP10b PG 动作族直译**
  - 现状（2026-12-12 第三片）：已直译 **72** 条规则（首片 16 + 第二片 28 +
    第三片 28），另有 **82** 条未译动作改为显式拒绝（`yyerror` + `YYERROR`），
    账本见 [docs/ACTION-TRANSLATION.md](docs/ACTION-TRANSLATION.md)。
    `pg::parse()` 返回 `ParseTree`，覆盖 `SELECT` 的整数/浮点/字符串/位串/
    布尔/NULL 常量、列引用（`col`/`schema.col`/`t.*`）、target 别名
    （`AS ColLabel`/`BareColLabel`）、`SELECT *`、基础 FROM（裸表 /
    `schema.t` / `db.schema.t` / `AS` 与裸别名 / `ONLY` / 逗号列表）与
    `WHERE` 的布尔常量/6 种二元比较；位置均为字节偏移；基础 FROM/WHERE
    的 JOIN、子查询、函数表、列别名表与 AND/OR 等未译表达式族显式拒绝。
    `pg::unparse()`（`src/dialect/pg/unparse.rs`）对同一子集做 canonical 重建，
    `parse -> unparse -> parse` AST 同构测试在
    `tests/pg_consts_roundtrip.rs`（13 例）与
    `tests/pg_from_where_roundtrip.rs`（16 例，含负例 span）。
    其余 **2,023** 个动作臂仍是注释桩（未译 = bison 默认 `$$ = $1`，会静默丢语义）。
  - 要求：按规则族把 C 动作译成 Rust（`RULE_C_ACTION`/`RULE_TEXT` 对照），逐批
    golden 驱动；每批一个原子提交。下一批建议：类型化字面量
    （`ConstTypename Sconst`/`ConstInterval`，当前静默桩）→ `DISTINCT` 与
    `GROUP BY`/`HAVING`（先翻译对应空规则，消除账本 §5.2 的默认覆盖风险）→
    `AND`/`OR`/`NOT` 与 `IS NULL`。
  - 验收：PG 常用语句 AST 非空且与上游语义一致；未译产生式必须显式 Unsupported，
    禁止静默空值（当前 v0 桩行为待收敛；下标族、FROM 非裸表族、未译
    a_expr/c_expr 族已显式拒绝）。

- [ ] **PP10c MySQL 动作族直译（P2 首片已开）**
  - 现状（2026-12-12）：`parser_adapt.y` → `parser_gen.rs` 直出管线复用 PG
    机制；已直译 **48** 臂（SELECT 五形态 + 字面量/列引用/FROM 裸表），
    **101** 个纯显式拒绝臂 + 23 处直译动作内防御性拒绝，
    **1,797** 臂仍是 `TODO(adapt)` 桩。账本
    [docs/ACTION-TRANSLATION-MYSQL.md](docs/ACTION-TRANSLATION-MYSQL.md)。
  - 关键实现约束（已踩坑）：MySQL token 名多为英文单词（`out`/`left`/`right`/
    `fields`…），Rust 中同名局部绑定会退化成常量模式；`%parse-param` 用
    `parse_tree`，局部名避开 token 常量。`<ident>` → `<item>` 的默认传递会丢
    载荷（`TableAsName: Identifier` 已显式搬运）。
  - 下一批：词法器关键字扩展（DISTINCT/ALL/JOIN/GROUP/ORDER/LIMIT/HAVING/
    WINDOW/INTO/FOR/PARTITION/TABLESAMPLE）→ WHERE 比较/AND-OR → DISTINCT →
    JOIN → 类型化字面量/变量/参数 → 生成 MySQL `rules_gen.rs`。
  - 验收：同 PP10b（未译产生式显式 Unsupported，禁止静默空值；golden 驱动）。
