# 源文本保真策略（ARCH PA7）

- 状态：已采纳（2026-12-13）
- 范围：三方方言（slt/pg/my）AST 的位置保真与文本回放

## 1. 已有事实

- **span 字节级准确**：全 crate 统一 `src/span.rs`（`Pos`/`Span`，字节偏移 +
  行列按 `\n` 推进、列按字节——与上游一致）；`ParseError`（`Syntax`/`Unsupported`）
  全部携带 span。方言 AST 节点镜像上游位置字段（如 pg `location: i32`、
  my `offset`/`pos`、slt 节点 span）， golden 测试逐字节断言
  （`tests/error_spans.rs`、各 `*_roundtrip.rs` 的负例 span 断言）。
- **canonical unparse 是唯一文本输出形态**：`parse -> unparse -> parse` 要求
  `ParseTree`（含字节位置）完全同构，且 unparse 对自身输出**不动点**
  （`unparse(unparse(x)) == unparse(x)`，逐字节）。该门禁在
  `tests/pg_corpus.rs` / `tests/my_corpus.rs` / `tests/corpus_slt.rs` /
  各 roundtrip 套件全量执行。
- **字节级 roundtrip 已成体系**：语料行写作 canonical 形态，unparse 输出与
  输入逐字节相等（如 `pg_types_roundtrip::type_matrix_unparse_canonical_text`
  的 44 例逐字节断言）。

## 2. 策略决策

1. **AST 不保留输入空白/注释**（上游节点模型如此，镜像之）；源文本回放通过
   span 切片原始输入实现（消费方持原文 + span 即可重建任意片段），
   不在 AST 里存原文副本。
2. **L2（改写层）之前不做规范化打印之外的原样打印**：unparse 输出 canonical
   形态；「未改写语句回放原文」由上层（dendro-gate/dendro）用 span 切片完成，
   本仓不承担。此为 ARCH 方向「L2 前不做规范化打印」的落地口径。
3. 改写类工具（未来 L2）必须先 parse → 改 AST → unparse canonical，禁止
   字符串拼接改写；span 在改写后重新生成。

## 3. 验收对照（ARCH PA7：字节级 roundtrip 测试）

| 断言 | 测试 |
|---|---|
| 错误 span 字节准确（含行列推导一致） | `tests/error_spans.rs`、`tests/dialect_diag_consistency.rs` |
| canonical 不动点 + AST 同构（含位置） | `tests/pg_corpus.rs`、`tests/my_corpus.rs`、`tests/corpus_slt.rs` |
| unparse 输出与 canonical 输入逐字节相等 | 各 `tests/pg_*_roundtrip.rs` / `tests/my_*_roundtrip.rs` canonical 用例 |
| 跨方言 span 语义一致 | `tests/dialect_diag_consistency.rs::line_column_semantics_identical_across_dialects` |

原文（含空白/注释）回放属于消费方能力（span 切片），不设为本仓验收项——
如未来需要，应在 dendro-ir spec 层提出，而非在本仓 AST 加原文存储。
