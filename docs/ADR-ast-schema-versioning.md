# ADR：方言 AST schema 版本化与兼容策略（ARCH PA1）

- 状态：已采纳（2026-12-13）
- 影响范围：`src/dialect/{slt,pg,my}/ast.rs` 及全部消费方（dendro-gate lowering、
  语料工具、外部嵌入选用方）

## 背景

三方 AST 直接镜像上游节点模型（slt=sqlite3 `Expr/Select` 链、pg=`parsenodes.h`
`Node`、my=TiDB `PT_*` 形态），随上游直译切片持续演进。此前无版本声明，消费方
只能以 git rev 钉住（dendro-gate 钉 `fc5f852`）。2026-12-12 试验表明：dendro-ir
`788e813` 已切换为关系算子模型，AST→IR lowering 需要**整体迁移**而非改 rev
（记录于 dendro-gate TODO SQ7）。因此需要一个显式的 schema 契约：版本号 +
兼容窗口 + 变更流程，让「rev 钉住」升级为「rev + 版本双钉」。

## 决策

### 1. 版本载体

```rust
dendro_parse::AST_SCHEMA_VERSION: u32   // src/lib.rs，三方共用一个版本
```

- 单调递增；**语义 = 「三方 AST 公共契约」的版本**，不按方言细分
  （方言私有字段的变化属于该方言镜像上游的正常演进，见 §3 分类）。
- 消费方双钉：git rev（字节级复现）+ `AST_SCHEMA_VERSION`（schema 语义比对）。

### 2. 版本矩阵（与代码同步维护；测试强制一致）

| 版本 | 日期 | 变更摘要 | 兼容性 |
|---|---|---|---|
| 1 | 2026-12-13 | 契约基线：slt（sqlite3 镜像）/ pg（parsenodes 镜像，PP10b 十五片）/ my（TiDB 镜像，PP10c 十五片）形态；`Span`/`ParseError` 公共诊断层（`src/span.rs`/`src/error.rs`）纳入契约 | 基线 |

### 3. 变更分类与兼容窗口

| 变更 | 版本动作 | 兼容窗口 |
|---|---|---|
| **加** 新 AST 节点变体 / 新字段（带 `Default` 或新类型） | MINOR（版本 +1，矩阵记一行） | 消费方 match 需有兜底臂；快照语料可增量 |
| **改** 字段语义 / 节点形状（改名、类型变化、枚举值重排） | MAJOR 语义变更（版本 +1，矩阵记行 + 迁移说明） | **无窗口**：消费方随 rev 同步迁移（本仓不做 shims） |
| **删** 节点/字段 | 同上 MAJOR | 同上 |
| 方言私有字段随上游镜像演进（未改既有语义） | 不升版本，PROGRESS 切片记录即可 | 消费方无感知 |
| `Span`/`ParseError` 公共诊断层变更 | MAJOR（公共契约） | 同 MAJOR |

### 4. 变更流程

1. 提交前在本文 §2 矩阵追加一行（版本号、日期、变更摘要、兼容性）；
2. `src/lib.rs` 的 `AST_SCHEMA_VERSION` 同步 +1；
3. `tests/ast_schema_conformance.rs` 校验矩阵表最新版本号 == 常量（防止只改一头）；
4. 全量门禁 + 消费方（dendro-gate）升级评估记入其 TODO（MAJOR 时为硬前置）。

### 5. 与上层 ARCH 需求的关系

AST 的**下游形态**问题（AST→关系算子 Plan IR 的映射、lowering 整体迁移）不属
本仓可关闭的范围：由 dendro-gate TODO **SQ7（WS1 lowering）** 跟踪，dendro-ir
`spec/sql-frontend.allium` 为规格源。本 ADR 只承诺：任何进入消费方的 AST 形状
变化都会 bump 本版本并留矩阵行，消费方据此判断迁移成本。

## 后果

- 消费方升级判定从「读 PROGRESS 猜」变为「比对版本 + 查矩阵」；
- MINOR/MAJOR 的区分让 additive 演进（翻译切片常态）不再倒逼消费方跟进；
- 代价：每次 AST 形状变更多一处矩阵维护（有测试强制，忘不掉）。
