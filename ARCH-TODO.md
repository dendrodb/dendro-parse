# ARCH-TODO — dendro-parse

- 基线：`main` @ `e8db1b4`（2026-12-11）
- 一般问题见 [TODO.md](TODO.md)

- [ ] **PA1 AST 契约与版本化**
  - 现状：AST 直接镜像上游节点，无版本字段；dendro-gate 以 git rev 钉住
    （`fc5f852`）。
  - 试验（2026-12-12）：升到 dendro-ir `788e813` 后，API 只差 `TableDef.constraints`
    字段；但新 IR 已切换为关系算子模型（Scan/Filter/Project/Join/Aggregate/Sort/
    Limit/SetOp/...），`std.column`/`std.binary`/`std.cte` 被删除，lowering 验证
    整体失败。结论：AST→IR 需先定义稳定的关系算子映射，再迁移 lowering。
  - 方向：定义 AST schema 版本、兼容窗口与变更流程；与 `spec/sql-frontend.allium` 对齐。
  - 验收：版本矩阵 + 破坏性变更 ADR + conformance 测试 + lowering 关系算子迁移。

- [ ] **PA2 生成物/手写物边界**
  - 现状：grammar 表/栈机器/动作直译与手写 lexer/glue 混合；升级成本高。
  - 方向：明确“可再生成”与“手写扩展”的目录/接口边界，regen 可复现。
  - 验收：一条命令 regen + 字节级校验；手写补丁清单。

- [ ] **PA3 方言分层与共享**
  - 现状：pg/mysql/sqlite 各自上游语法与 AST 镜像，共享层有限。
  - 方向：统一 token/position/unsupported 诊断接口；方言差异留在 AST/lowering。
  - 验收：跨方言错误模型与位置一致性测试。

- [ ] **PA4 上游升级架构**
  - 现状：grammar 版本锁定，升级流程依赖人工提取。
  - 方向：脚本化抓取/提取/校验；升级失败可回滚。
  - 验收：dry-run + 版本 diff 报告 + 回滚演练。

- [ ] **PA5 解析安全与资源治理**
  - 风险：深嵌套/超长输入导致栈溢出或内存膨胀。
  - 方向：深度/长度上限 + 预算化解析；错误可识别。
  - 验收：fuzz/边界测试与资源上限。

- [ ] **PA6 bison Rust skeleton 的长期维护**
  - 现状：`dendrodb/bison` fork 的 Rust skeleton 是本仓生产解析器的唯一生成路径。
  - 方向：固定 fork、记录与上游 3.8.2 的偏差；升级上游时按 skeleton 补丁重放。
  - 验收：fork 版本矩阵 + 升级演练 + 对拍门禁。

- [ ] **PA7 Level 1 源文本保真**
  - 现状：AST 目前不保证保留输入空白/注释。
  - 方向：source span + 原文回放策略；L2 前不做规范化打印。
  - 验收：字节级 roundtrip 测试。
