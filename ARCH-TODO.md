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
