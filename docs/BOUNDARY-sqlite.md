# SQLite 边界：vtab/ORDERED SET 冻结决策 + 库边界（TODO PP4 / PP12，2026-12-13）

## 1. 产品决策（PP4 验收）

**决策：冻结（freeze）**——虚拟表（vtab）族与 ORDERED SET 聚合**不实现**，
边界在错误信息中显式保持：

- **vtab 族**（`CREATE VIRTUAL TABLE … USING …` 等 13 条规则）：解析识别到
  即返回 `ParseError::Unsupported`，携带产生式名（`create_vtab` /
  `vtabarg*` 族，见 `tests/error_spans.rs::unsupported_names_production`）。
  理由：dendro L1（SQL 前端/wire）不承载应用级虚拟表机制；上游 sqlite3 的
  vtab 是 C 扩展接口，与本仓 Rust 直译管线无对应物。
- **ORDERED SET / WITHIN GROUP 聚合**：上游 `parse.y` 的该族语法依赖
  `SQLITE_ENABLE_ORDERED_SETS` build flag（默认不开启）；本仓按**默认上游
  配置**对齐——不引入该 flag，语法保持显式拒绝/不识别。
- 冻结不是「静默丢弃」：两类输入均得到带位置的可识别错误，消费方可据此
  上抛。若未来产品需要 vtab/ORDERED SET，先在 TODO 重开条目并升级 ADR，
  不得在本边界内渐进放行。

## 2. 库边界（PP12 验收）

- **无独立 `sqlite/` 目录、无 C 库依赖**：SQLite 方言（`slt`）是本 crate 内的
  Rust 重写（`src/dialect/slt/`：上游 `lemon.c` 机械提取表 + `tokenize.c`/
  `parse.y` 动作词法直译），构建期不依赖 sqlite3 C 库，也不链接任何 C 产物
  （`cc` 仅 regen 期编译上游 lemon 用，产物不入库）。
- **dendro-gate wire 依赖边界**：gate 只依赖 `dendro-parse` 这个 Rust 库
  （workspace/git 双钉）；wire 协议路径上没有任何 sqlite 进程/库调用。
- **oracle 仅限测试域**：`tests/corpus_slt.rs` 用 **sqlite3 3.46.1 生成**的
  分类基线快照（`tests/corpus/slt_oracle.json`）做逐条对齐——运行期不调用
  sqlite3 进程，oracle 以 committed 快照形式入库（可复现、CI 无需装 sqlite）。
- 依赖方向（与 crate 根注释一致）：dendro-parse 不依赖 dendro-sql/dendro-core/
  sqlparser；下游（gate）单向上溯。

## 3. 对照

| 项 | 状态 |
|---|---|
| vtab 族边界 | 冻结：`Unsupported` + 产生式名（错误信息显式） |
| ORDERED SET/WITHIN GROUP | 冻结：不引入 `SQLITE_ENABLE_ORDERED_SETS` |
| `sqlite/` 独立目录 | 不设：slt 在 crate 内，无 C 依赖 |
| gate wire 依赖 | 仅 Rust 库 `dendro-parse`，无 C sqlite |
| oracle | committed 快照（sqlite3 3.46.1 分类基线），测试域专用 |
