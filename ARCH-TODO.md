# ARCH-TODO — dendro-parse

- 基线：`main` @ `6634501`（2026-12-13）
- 一般问题见 [TODO.md](TODO.md)

- [x] **PA1 AST 契约与版本化**（2026-12-13）
  - 交付：`AST_SCHEMA_VERSION`（`src/lib.rs`，三方共用）+ 版本矩阵/兼容窗口/
    变更流程 ADR（`docs/ADR-ast-schema-versioning.md`，当前 v1 基线）；
    `tests/ast_schema_conformance.rs` 强制「代码版本 == ADR 矩阵」并锚定三方言
    根形状（pg RawStmt / my ParseTree / slt Batch）。
  - 消费方双钉：git rev（字节复现）+ 版本常量（schema 比对）；MINOR（additive）
    不倒逼消费方，MAJOR（形状/语义变更）随 rev 同步迁移。
  - 高层需求归属：AST→关系算子 Plan IR 的映射与 lowering 整体迁移在
    **dendro-gate TODO SQ7（WS1）** 跟踪（dendro-ir `788e813` 已切关系算子模型；
    dendro-ir `spec/sql-frontend.allium` 为规格源）——本仓承诺「AST 形状变更必
    bump 版本 + 矩阵行」，消费方据此评估迁移成本。
  - 验收：版本矩阵 ✓ / 破坏性变更 ADR ✓ / conformance 测试 ✓ / lowering 关系
  - 达成记录（2026-12-15）：片 22~34（13 片）+ 片 29.5 堆化 + PA9 骨架
    根治全部落地——`TODO(adapt)` 989→**0**（YYPARSE 全 2,255 动作函数要么
    直译构造 AST、要么显式拒绝）；语料 960→**1,774 条**（1,736 checked）；
    oracle 快照零硬错位（1,774 条）；regress 抽样 2,516 条：**真语法缺口
    0**（剩余 56 条 = psql 变量残留 29 + 双方拒绝的非法转义负例 ~24 +
    切分碎片 3）；可讨论清单 6 项已记录（COPY 文件 IO/PLpgSQL 体/
    ACL 语义/FDW 复制族/跨库边界/分配器与内存池）。PP13 同步 [x]。
    算子迁移 → 移交 dendro-gate SQ7（非本仓范围）。

- [x] **PA2 生成物/手写物边界**（2026-12-13）
  - 交付：一条命令再生成 `scripts/regen.sh`（pg/my = fork bison `-L rust`；
    slt = regen bin/lemon），`--check` 模式与 committed 生成物**逐字节校验**
    （pg/my 实测字节一致）；生成物/手写物清单刷新到当前管线
    （`docs/MAINTENANCE.md` §1：旧提取表 vs fork 直出 `parser_gen.rs` 分行记录）。
  - 验收：一条命令 regen ✓ + 字节级校验 ✓ + 手写补丁清单 ✓（MAINTENANCE §1 +
    `RULE_C_ACTION`/`// C:` 注释纪律）。

- [x] **PA3 方言分层与共享**（2026-12-13）
  - 事实：共享层早已统一——`src/span.rs`（`Pos`/`Span`，字节偏移+行列）与
    `src/error.rs`（`ParseError::Syntax/Unsupported`）为三方共用；方言差异留在
    各自 AST/lowering。
  - 交付：`tests/dialect_diag_consistency.rs`——同类 malformed 在 pg/my/slt 均
    得 `Syntax` 且 span 行列与 `Pos::from_offset` 推导一致；第二行错误三方行号
    一致；slt `Unsupported` 带产生式名、pg/my 显式拒绝面不静默。
  - 验收：跨方言错误模型与位置一致性测试 ✓。

- [x] **PA4 上游升级架构**（2026-12-13）
  - 交付：`scripts/upstream-dry-run.sh`——候选 ref 抓到临时目录逐文件 diff 报告
    （+N/-M 行，404 即报错），不写库；回滚 = `git restore grammar/ grammar/
    upstreams.tsv` + `regen.sh --check` + 全量门禁（`docs/UPSTREAM-GRAMMAR.md`
    §6）。fetch（单文件+校验+原子落盘）/锁定表（`grammar/upstreams.tsv`）已有。
  - 验收：dry-run ✓ + 版本 diff 报告 ✓ + 回滚演练（git 托管 + check 门禁）✓。

- [x] **PA5 解析安全与资源治理**（2026-12-13）
  - 交付：`src/limits.rs`——输入长度（4 MiB）/括号深度（2000）上限，
    三方言 `parse()` 入口统一接线；错误走 `ParseError::Syntax` + 稳定消息
    前缀 `parse budget exceeded`（不新增公共错误变体，规避 PA1 MAJOR）。
    `tests/parse_budget.rs`：三方深嵌套/超长输入可识别拒绝、正常语句与
    低于预算嵌套不受影响。资源门禁（`ulimit -v 16777216`）为既有纪律。
  - 已知边界（`docs/MAINTENANCE.md` §4）：my 方言 debug 构建 ~200 层嵌套
    撞 2 MiB 测试线程栈（AST 析构递归），release 基准 999 层正常——
    属测试栈帧边界而非解析器缺陷。
  - 验收：fuzz（pg/my/slt fuzz 套件持续绿）+ 边界测试（预算 3 例）+ 资源
    上限（长度/深度 + 门禁 ulimit）✓。

- [x] **PA6 bison Rust skeleton 的长期维护**（2026-12-13）
  - 交付：`docs/BISON-FORK.md`——版本矩阵（上游 3.8.2 `9beba191` → fork
    `783a4896` = v3.8.2-5）、5 个偏差提交（重放清单）、升级演练流程、生成物
    指纹；`scripts/bison-fork-check.sh` 门禁 = fork 指纹 + rust-calc C/Rust
    双跑对拍（实测全绿）+ regen 字节可复现。
  - 验收：fork 版本矩阵 ✓ + 升级演练（§4 流程）✓ + 对拍门禁 ✓。

- [x] **PA7 Level 1 源文本保真**（2026-12-13）
  - 策略：AST 不存原文副本（span 切片原文即可回放）；unparse 只出 canonical
    形态；「未改写语句回放原文」由上层用 span 完成，本仓不承担；L2 改写必须
    AST→unparse，禁止字符串拼接（`docs/SOURCE-FIDELITY.md`）。
  - 验收：字节级 roundtrip 测试 ✓（canonical 不动点 + AST 同构含位置：三方
    corpus 套件；错误/跨方言 span：error_spans + dialect_diag_consistency）。

- [x] **PA8 PG16 语法面全量兼容契约**（2026-12-14 新立，2026-12-15 达成）
  - 契约：`gram_adapt.y` 全产生式**无静默桩**——要么直译（构造上游镜像 AST），
    要么显式拒绝（`yyerror` + 产生式名/上游同文案）。当前静默桩 989 个
    （330 族，`scripts/pg-stub-reach.py` 审计可达静默错译路径 = 0，但按新
    口径全部转正或显式化）。
  - 工作流：TODO PP13 按族切片转正（表达式补充 → DML/utility 补充 →
    对象 DDL 族 → 服务端管理面），每片 golden + 语料 + oracle 对齐。
  - **可讨论清单**（PG 实现相关，AST 镜像无争议、语义层需产品决策）：
    1. `COPY FROM/TO file|PROGRAM`——服务端文件 IO 安全模型；STDIN/STDOUT
       属 wire 协议层（COPY 子协议）。AST 层镜像无争议，wire 支持另议。
    2. PL/pgSQL/外部语言函数体——`CREATE FUNCTION … AS <body>`：AST 保留
       原文（body 字符串），**不解析不执行**；执行语义属引擎层。
    3. GRANT/REVOKE/默认权限——ACL 语义进 IR 的深度（仅 AST 镜像 vs 语义
       模型）需与 dendro-gate/dendro-ir 对齐。
    4. FDW/SUBSCRIPTION/PUBLICATION 逻辑复制族——纯服务端管理对象，AST
       镜像；是否进 Plan IR 另议。
    5. `CREATE DATABASE/DROP DATABASE`——跨库事务边界（wire 会话模型）
       需产品决策；AST 镜像无争议。
    6. **AST 分配器与内存池**（2026-12-14，用户提出 arena 方向）：
       库内 per-parse arena（bumpalo 式）已评估**否决**——ParseTree 是
       'static 返回值被消费方持有，arena 生命周期会把 `ast.rs` 全部节点
       与 dendro-gate 消费方签名参数化，违背"AST 镜像上游节点"架构。
       **采纳的等价手段**：内存池落在**分配器层**——消费方二进制
       （dendro-gate/wire main）配置 `#[global_allocator]` =
       mimalloc/jemalloc（池化、低碎片、线程局部缓存），库侧零改动、
       全量 AST Box/Vec 分配受益；片 29.5 的大字段堆化沿用与既有 AST
       一致的 `Option<Box<T>>`（无 RC、与 Node 变体同分配风格）。
       PA9（skeleton 动作子函数化）仍是 `yyparse` 栈帧的根治项，两者正交。
  - 验收：`TODO(adapt)` = 0；regress 抽样（2,521 条）缺口收敛至"实现相关
    可讨论项"；oracle 对齐持续零硬错位。

- [x] **PA9 bison Rust skeleton 帧架构：动作子函数化**（2026-12-14 新立，2026-12-15 达成）
  - 问题（结构性）：fork skeleton 的动作语义是 `$N = mem::take(整个 core_YYSType union)` 且动作体**内联在 `yyparse` 中**——每臂的 sret 暂存槽不复用（dev -O0 尤甚），`yyparse` 帧尺寸随动作臂内联总量**线性增长**。实测轨迹：十四片 1.73 MiB → 十九片 ~1.45→2.0 MiB 量级（istmt/onconflict/with/jqual 堆化 + 帧槽辅助只是减缓），二十五片后真实 regress 深语句在 2 MiB libtest 线程栈溢出（D-44 门禁 RUST_MIN_STACK=8M 为缓解非根治）。逐片"帧槽辅助下沉"不可持续——每片都会再涨。
  - 根治方案（fork skeleton 升级）：skeleton 发射层改为**动作臂子函数化**——每个动作臂发射为独立 Rust 函数 `fn yyaction_N(frame: &core_YYSType) -> yyframe_slot`（字段级访问，不整 union take），`yyparse` 主帧只含栈机状态。效果：主帧恒定（不随臂增长），单臂帧 = 该臂实际所需字段。
  - 执行路径：fork（`/home/nzinfo/src.db/bison`，`data/skeletons/lalr1.rust`）按 §PA6 升级演练流程改 skeleton → `scripts/bison-fork-check.sh`（rust-calc 对拍 + regen 字节校验会因发射形态变化**预期内漂移**——先跑 rust-calc 证明语义等价，再全量 regen 审阅 diff）→ 全量门禁 → 生成物/指纹/矩阵更新。
  - 验收（达成，2026-12-15）：fork `c51c1add`（基线 783a4896 +1，仅
    `lalr1.rust` + `rust.m4`）；rust-calc 对拍全绿（求值/verbose 文案/
    error 恢复/返回码逐字节一致）；PG 逐臂动作文本 **2,255/2,255 字节
    一致**（MySQL regen 一并按新骨架更新）；帧探针 SELECT 基线
    **1,224 → 64 KiB（19 倍）**、全部探针 64 KiB——**帧恒定达成**；
    dendro-parse 全量门禁默认 2 MiB 栈全绿（RUST_MIN_STACK 依赖撤销，
    HANDOFF D-44 后记已更新）；语料/oracle（1,574 条零硬错位）/regress
    （2,521 条零硬错位）口径不变。fork 版本矩阵/偏差第 6 条已并入
    BISON-FORK.md；MySQL 148 臂预存在漂移（语法↔生成物，旧工具链复现）
    已由 PA9 regen 一并消除同步（对接笔记 BISON-FORK-PA9-NOTES.md §4）。
  - 关联：PA6（fork 维护流程）、PA5（资源治理——`src/limits.rs` 深度上限为输入面防线，栈预算由本条治理）、D-41/D-42/D-44。

- [x] **PA10 统一 IR 发射：独立方言解析 → 标准/方言双通道（MLIR 风格）**（2026-12-15 新立，2026-12-15 达成）
  - 需求（用户明确要求）：MySQL 方言与 PG 方言的解析必须分开；但统一 emit IR，
    类似 MLIR 的设计思路——SQL 标准走标准通道，数据库特有走方言通道。
  - 方案/交付：
    * 解析分治保持：`dialect::{pg,my,slt}` 各自 grammar/AST/phase，不合并、
      不跨方言改 AST。
    * 统一目标 `dendro-ir` SSA；**IR 级通道词汇定义在 dendro-ir**
      （`src/channel.rs` @ `0166601`（合并提交；原 `ca5d3bc`）：`Dialect`/`Channel`/`channel_of_op`/
      `check_channel`，附 `tests/channel.rs` 4 用例；parse 仅升 pin + re-export）：
      标准通道只接受已注册 `std.*`（非 Dialect portability），方言通道只接受
      对应 `<dialect>.*` 且 portability=`Dialect(dialect)` 的 Op；未注册 Op
      直接报错。parse 侧 `lowering::channel::IrLowerer` 消费该定义，写源 AST
      span 到 `Operation.span`，收口前 `dendro_ir::verify`。
      补充 IR 定义（Op/属性/类型/通道）一律落 dendro-ir 再升 pin，不在 parse
      私自发明。
    * `lowering::pg::parse_pg_to_ssa`：核心标准 SELECT 子集（字面量/列/算术/
      比较/AND-OR-NOT/IS NULL/IN/BETWEEN/LIKE/标量函数/投影别名/`*`/基表与
      INNER·LEFT JOIN/WHERE/ORDER BY/LIMIT·OFFSET/DISTINCT）→ `std.*`；
      `SELECT DISTINCT ON (…)` → `pg.distinct_on`（方言通道）。
    * `lowering::my::parse_my_to_ssa`：同核心标准 SELECT 子集 → `std.*`；
      `INSERT … ON DUPLICATE KEY UPDATE` → `mysql.on_duplicate_key_update`
      （方言通道，保留目标表/列/源行值/赋值表达式）。
    * 范围外构造显式 `Unsupported`（带源位置；绝不静默错译/降级）。
    * 设计记录 `docs/ADR-unified-ir-channels.md`；测试
      `tests/unified_ir_channels.rs`。
  - 验收（达成）：7 条标准 SQL（SELECT 1 / 投影+WHERE+ORDER+LIMIT / IN·BETWEEN·
    LIKE / DISTINCT / JOIN / 标量函数）在 pg/my/slt 发射忽略 span 后 **Module
    逐项相等**且全部 `std.*`；PG DISTINCT ON 落 `pg.distinct_on`（`keys_len` +
    输入/key 操作数、无 `std.distinct` 替身）；MySQL upsert 落
    `mysql.on_duplicate_key_update`（表/列/行值/赋值属性与操作数）；跨通道/
    未注册 Op 被发射器拒绝；未支持形态带位置报错；`cargo test --test
    unified_ir_channels` 5/5 绿（8G 上限门禁）。后续扩面按「先注册 Op，再走
    匹配通道」流程（PA8/PA10 纪律）。
  - 关联：PP14；dendro-ir `DESIGN-ir-v2-ssa.md`/`ops/*.td`；PP9（gate SQ7
    消费侧）；ADR-unified-ir-channels。

- [x] **PA11 SQL e2e 可重构性：trivia 结构化 + 全方言 lowering/emit 对拍**（2026-12-17 达成）
  - 需求：第一阶段验证 IR 编码了全部信息——注释、MySQL optimizer hint、
    词法变体与方言能力经 `std.*`/`<dialect>.*` 结构化承载；SQL→IR→SQL→IR
    （忽略 span）逐项相等；不能回放原始 SQL 字符串；不支持构造失败关闭。
  - 交付（parse 侧）：`src/trivia.rs` + `tests/parse_trivia.rs`；
    `dialect::{pg,my,slt}::parse_with_trivia`；`src/lowering/trivia.rs`
    （`std.comment`/`mysql.optimizer_hint` 锚定与根包装保序）；
    `src/lowering/{pg,my,sqlite}.rs` 关系算子迁移与注释垂降；
    `docs/ADR-unified-ir-channels.md` §3/§4 记录。
  - 交付（跨仓）：dendro-ir 注册 `std.comment`/`std.neg`/`std.pos`（55 ops；
    verifier 类型保持/属性校验；caps native）；dendro-gate `emit_ir.rs` 从 IR
    重建方言 SQL 并保留 trivia，`scripts/e2e_corpora.sh` 语料门禁 9 份报告
    `silent_loss=0`（`reports/e2e/*.json`）。
  - 明确遗留：上层 lowering 仅覆盖已登记核心子集，其他语法显式
    `Unsupported`/0A000（带 span）；AST/IR/wire 版本字段仍待 S6/PA? 治理。

- [x] **PA12 SLT(Duck) parse-tree bridge：DuckDB 语法 → 统一 IR**（2026-12-17 达成）
  - 结构：dendro-peg 生成解析器暴露 parse tree（不修改 vendor grammar）→
    dendro-parse `dialect::duckdb` + `lowering::duckdb` → dendro-ir `duckdb.*`
    dialect channel；SQLite 兼容 SQL 继续走语义 `std.*` lowering。
  - 信息完整性：注释/`/*+` 提示进 `duckdb.trivia` anchor；DuckDB 扩展语法用
    `duckdb.option` feature 标记 + 结构化 `duckdb.rule`/`duckdb.token` 树；
    不存 raw SQL；未接受语法显式 parse error。
  - 证据：`tests/duckdb_lowering.rs`；gate `slt_duck_duckdb_smoke` 156/156、
    `slt_duck_sqlite_superset_smoke` 45/45、`slt_oracle` 227/274；全 0 silent
    loss；DuckDB/SQLite 目标 oracle 16/16 + 5/5。

- [x] **PA13 全量 e2e 还原架构：编码风格 IR + nanopass strip + 三策略 enum**（2026-12-17）
  - 解析/lowering/参考 emit/全量语料门禁/oracle 全部位于 dendro-parse；gate
    仅保留 wire 方言（PG/MySQL），不再含 DuckDB/SQLite 直连逻辑。
  - 编码风格 IR 在 dendro-ir 定义（`std.encoding_style`/`std.syntax_node`/
    `std.syntax_token` + verifier + `strip_encoding_style` 单步 nanopass）；
    Allium 在 `dendro-ir/spec/e2e-restore.allium` 与
    `dendro-parse/spec/parse-e2e.allium` 规范化并通过 check/analyse。
  - 结果：14,631 行语料 byte2byte 0 explicit_unsupported / 0 silent_loss；
    structural/result 策略 API 与测试就绪；DuckDB/SQLite CLI oracle 全通过。

- [x] **PA14 Phase 2 结构对齐门禁**（2026-12-17）
  - `structural_align` 固化 `orig sql -> ir_A -> target sql -> ir_B // ir_A == ir_B`
    不变量（忽略 span、style-free）；全量 structural 报告提交并测试；
    跨方言标准子集对齐与 target SQL canonical 化测试通过。
  - Allium 规范化见 `dendro-ir/spec/e2e-restore.allium` 与
    `dendro-parse/spec/parse-e2e.allium`。

- [ ] **PA15 Phase 3 结果等价 / egg 集成（暂缓）**
  - 阻塞：缺少数据库统计信息引入与版本化机制（目标库 stats 采集/注入
    parse/IR 重写流程的通道未定义）；当前仅有 dendro-ir catalog-side
    `TableStats`/`stats_version`/`AnalyzeJob` 类型/模块，未接入 parse 重写。
  - 暂不引入 `egg` 依赖；`E2eStrategy::Result` 保持 style-free canonical
    scaffold。恢复条件：定义 DB stats import/version contract（Allium）并
    接入重写上下文后，再评估 egg/饱和改写。
