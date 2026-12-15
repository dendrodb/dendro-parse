# MySQL 动作直译账本（P2 首片）

> 范围：`grammar/mysql-tidb/adapted/parser_adapt.y` → fork bison `-L rust` →
> `src/dialect/my/parser_gen.rs` 的 **Go 风格语义动作 → Rust 动作** 逐条手译。
> 上游锁定 TiDB `parser.y @ v8.5.0`（`grammar/upstreams.tsv`；BSD-style QL-LICENSE
> + Apache-2.0，非 MySQL GPL 派生）。首片完成/校验时间：**2026-12-12**；
> WHERE 表达式片：**2026-12-12**（同日第二片）；ORDER BY/LIMIT 片：
> **2026-12-12**（同日第三片）；JOIN 片：**2026-12-12**（同日第四片）；
> GROUP BY/HAVING/聚合片：**2026-12-12**（同日第五片）；
> 集合运算片：**2026-12-12**（同日第六片）；DML 片（INSERT/UPDATE/DELETE）：
> **2026-12-12**（同日第七片）；算术/一元/普通函数片：**2026-12-12**
> （同日第八片）；DDL 片（CREATE TABLE/INDEX、DROP、ALTER）：**2026-12-12**
> （同日第九片）；CASE/CAST 片（CASE/CAST/CONVERT/类型化字面量）：
> **2026-12-12**（同日第十片）；查询组合片（WITH/CTE、派生表、子查询表达式）：
> **2026-12-12**（同日第十一片）；JOIN/DML 扩展片（NATURAL/USING/FULL/
> STRAIGHT_JOIN、REPLACE/ON DUPLICATE/INSERT+UPDATE IGNORE、UPDATE/DELETE
> ORDER BY+LIMIT）：**2026-12-12**（同日第十二片）；窗口/关键字函数片
> （`OVER`/`WINDOW`/帧、聚合 `DISTINCT`/`ALL`、`FILTER`、`COALESCE`/`LEFT`/
> `RIGHT`/`MOD`、`IS [NOT] TRUE/FALSE/UNKNOWN`）：**2026-12-12**（同日第十三片）；
> DDL 类型片（列选项 `AUTO_INCREMENT`/`UNSIGNED`/`ZEROFILL`/显示宽度、
> 列/表 `CHECK`、`ALTER TABLE ADD PRIMARY KEY`、`CREATE VIEW`、CTAS、
> 类型矩阵、`CAST … BINARY`）：**2026-12-12**（同日第十四片）；
> DML/查询杂项片（多表 `UPDATE`/`DELETE`（含 `USING` 形态）、`DELETE`
> 的 `LOW_PRIORITY`/`QUICK`/`IGNORE`、`INSERT … SET`、`SELECT … FROM DUAL`、
> 十六进制字面量、行构造器、`TABLE t`、`GROUP_CONCAT` 的聚合内
> `ORDER BY`/`SEPARATOR`）：**2026-12-13**（第十五片）；
> 算术补全 + CAST 剩余目标片（位运算 `| & ^ << >>`、二元 `DIV`/`MOD`、
> `||`/`&&`、`INTERVAL` 日期算术与 `TimeUnit`、CAST 的
> `YEAR`/`JSON`/`DOUBLE [PRECISION]`/`FLOAT`/`REAL` 目标）：**2026-12-13**
> （第十六片）；聚合/窗口剩余 + JOIN 剩余片（位聚合 `BIT_AND`/`BIT_OR`/
> `BIT_XOR`、方差族 `STDDEV_POP`/`STDDEV_SAMP`/`VAR_POP`/`VAR_SAMP`、
> 窗口帧 `INTERVAL <expr> <unit>` 边界、无别名派生表；`LATERAL`/表函数/
> 普通函数 `FILTER` 保持精确拒绝并核对上游语法边界）：**2026-12-13**
> （第十七片）；DDL 剩余 + 变量/参数片（DML 剩余转正：INSERT/UPDATE/
> REPLACE 的 `LOW_PRIORITY/HIGH_PRIORITY/DELAYED`、DML 目标表与 SELECT 源
> 的 `PARTITION (…)`、`VALUES (DEFAULT)`；DDL 剩余：`ALTER TABLE` 的
> `MODIFY`/`CHANGE`/`DROP` 全族/`RENAME`/`ALTER COLUMN SET|DROP DEFAULT`、
> `CREATE TABLE … LIKE`、`CREATE INDEX … USING BTREE|HASH`、
> `DROP INDEX … ON`、视图修饰 `ALGORITHM`/`SQL SECURITY`（`DEFINER` 保持
> 拒绝）；变量/参数：`@var`、`@@[global.|session.|local.]var`、`?` 占位符
> 与 `SET @a = 1`/`SET @@x = 1` 语句子集）：**2026-12-13**（第十八片）。
> MySQL 26.10 对齐系列：oracle 校准 + hard 24 转拒 **2026-12-15**（第三十七片）；
> 剩余 oracle 22 缺口转正 **2026-12-15**（第三十八片）；regress 诊断/元语
> 句族转正 **2026-12-16**（第三十九片）；utility/管理/事务族转正
> **2026-12-16**（第四十片）；regress 剩余 200 条缺口逐族转正、regress
> 缺口 200 → 0 **2026-12-16**（第四十一片，见 §3.19–§3.23）。
> PG 侧同机制账本见 `docs/ACTION-TRANSLATION.md`。

## 1. 机制与编号

### 1.1 三份载体

| 载体 | 内容 | 编号 |
|---|---|---|
| `grammar/mysql-tidb/adapted/parser_adapt.y` | 唯一手写源：产生式 + `// C:` 原文（adapt 脚本把 Go 动作统一标成 `// C:`，正文仍是 TiDB Go 代码）+ 手译 Rust | 行号见生成注释 |
| `src/dialect/my/parser_gen.rs` | fork bison 直出：表 + 状态机 + `match yyrule` 动作臂 | **`yyn` = bison 内部规则号** = 用户规则号 + 1（规则 1 = `$accept`） |
| 无 `rules_gen.rs` | MySQL 侧尚未生成 `R_*` 常量 / `RULE_TEXT`；按 `yyn` + 产生式文本检索 | — |

例：生成臂 `1689 => { // SelectStmtBasic: "SELECT" … }` 对应用户规则
`1688`、adapted 语法第 `12692` 行（生成注释里的行号）。检索时先
`grep '=> { // <LHS>:' src/dialect/my/parser_gen.rs`，再按注释回到
`parser_adapt.y:<行>` 改动作。

### 1.2 `$n` / `$$` / `@n` 展开（fork skeleton 契约）

- `$n` → `(::std::mem::take(&mut yyframe[n-1])).<tag>`：**取值即搬走**，同一
  `$n` 只能引用一次；重复使用先 `let v = $n;`。
- `$$` → `(yyval).<lhs-tag>`；`@n` → `yyflocs[n-1]`（`YyLoc{first,last}` 字节半开区间）。
- `%union` 的 Rust 镜像 = `src/dialect/my/ast.rs::YySymType`，字段名与上游标签
  一致：`ident: String`、`expr: Expr`、`item: Item`、`statement: Statement`。
- `%locations` 已加入 adapted 语法（PG 同款），否则动作里的 `@n` 不可用。
- 输出通道：`%parse-param {, parse_tree: &mut ast::ParseTree }`（对应上游
  `parser.result`）。前导逗号是 fork skeleton `b4_remove_comma` 缺陷的规避。

### 1.3 命名陷阱：token 常量会“抢占”同名局部绑定（本片实测）

MySQL 语法的 token 名多为小写英文单词（`out`、`left`、`right`、`fields`、
`expr`、`values`…），生成物里有 `pub const r#out: i32 = …`。Rust 的
**标识符模式**在解析到同名常量时会变成**常量模式**，于是：

```rust
pub const r#out: i32 = 423;

pub fn yyparse(..., out: &mut ast::ParseTree) -> i32 { // E0308: out 被当成常量 i32
    let left = ...; // 同样被当成常量模式，不是新绑定
}
```

因此：

- `%parse-param` 用 `parse_tree`（不用 PG 的 `out`）；
- 动作内局部名避开 token 常量：`v_left` / `v_right` / `v_fields`；
- 新增动作若用到常见英文词，先对照生成物里的 `pub const r#<name>` 检查。

WHERE 片新增实测撞名（局部名一律 `v_` 前缀或语义化重命名）：
`not`（NOT token）、`list`、`left` / `right`（JOIN 方向字）、`escape`
（ESCAPE token）、`inner`（INNER JOIN）、`first` / `next`。
JOIN 片新增实测撞名：`join` / `cross` / `outer` / `natural` / `using` /
`full` / `on`（连接关键字 token）与 `tp`（TYPE token）；动作内统一用
`left_item` / `right_item` / `v_left` / `v_right` / `v_tp` / `v_expr`。
GROUP/HAVING/聚合片新增实测撞名：`group` / `having` / `with` / `rollup` /
`over`（关键字 token）与 `max` / `min` / `sum` / `avg`（非保留字 token）；
本片动作局部名一律 `v_group_*` / `v_having_*` / `v_rollup` / `v_max_*` 等。
集合运算片新增：`union` / `intersect` / `except`（保留字 token；生成物里是
`union_` / `intersect_` / `except_`）与 `tableKwd_` / `values_` / `row_`；
动作局部名沿用 `v_nodes_item` / `v_list1` / `v_tp` / `v_sub` / `v_sel` /
`v_set` / `v_inner`。`except` 是 Rust 关键字，生成物同时提供 `r#except`
与 `except_` 别名（词法器用别名）。
DML 片新增撞名：`insert` / `update` / `set` / `deleteKwd` / `into` / `key` /
`values` / `value` / `duplicate` / `defaultKwd` / `partition` / `ignore` /
`quick` / `lowPriority` / `highPriority` / `delayed` / `replace`（全是 token
常量）。动作局部名一律 `v_` 前缀且语义化：`v_ins` / `v_cols` / `v_lists` /
`v_row` / `v_assigns` / `v_refs` / `v_tn` / `v_where` / `v_order` / `v_limit` /
`v_priority` / `v_ignore` / `v_quick` / `v_hints` / `v_partitions` /
`v_index_hints` / `v_on_duplicate` / `v_sel` / `v_sub` / `v_stmt` /
`v_as_name`。另有两条**原本无动作**的备选（`PriorityOpt: Priority`、
`TableOptimizerHintsOpt: TableOptimizerHints`）本片补了拒绝动作，因此原生臂
从 19 降到 17（见 §6.1）。
算术/一元/普通函数片新增实测撞名：`caseKwd` / `when` / `then` / `elseKwd` /
`end` / `builtinCast` / `coalesce` / `filterKwd`（全是 token 常量）。
动作局部名一律语义化：`v_add_*` / `v_sub_*` / `v_mul_*` / `v_div_*` /
`v_mod_*` / `v_neg_v` / `v_uplus_v` / `v_not2_v` / `v_bitneg_v` /
`v_fc_name` / `v_fc_args`。`-` 与 `-- ` 注释、`/` 与 `/* */` 注释的分界
仍在 `skip_trivia`；`=>` 在词法器直接拒绝（见 §7）。
DDL 片新增实测撞名：`create` / `tableKwd` / `index` / `drop` / `alter` /
`add` / `column` / `view` / `primary` / `unique` / `engine` / `ifKwd` /
`exists` / `intType` / `integerType` / `bigIntType` / `varcharType` /
`textType` / `boolType` / `booleanType` / `decimalType` / `check` /
`foreign` / `references` / `generated` / `always` / `autoIncrement` /
`comment` / `character` / `charsetKwd` / `collate` / `btree` / `hash`
（全是 token 常量；生成物同时提供 `r#name` 与 `name_` 别名）。
DDL 动作局部名统一 `v_` 前缀且语义化：`v_tbl` / `v_ine` / `v_elem` /
`v_cols` / `v_constraints` / `v_tn` / `v_cn` / `v_tp` / `v_len` / `v_dec` /
`v_keys` / `v_parts` / `v_opts` / `v_tables` / `v_specs` / `v_single` /
`v_name` / `v_key` / `v_itype` / `v_iopt` / `v_lockalg` / `v_temp` /
`v_dup` / `v_select` / `v_oncommit` / `v_part` / `v_pos` / `v_te`。
查询组合片新增实测撞名：`with` / `recursive` / `any` / `some` / `all` /
`exists`（关键字 token 常量，生成物里分别为 `with_` / `recursive_` / `any_` /
`some_` / `all_` / `exists_`）。动作局部名统一 `v_with` / `v_sq` / `v_sub` /
`v_cte` / `v_ws` / `v_cols` / `v_all` / `v_query` 等；`as` 也避开。
JOIN/DML 扩展片新增实测撞名：`fullJoin`（新 token `FULL_JOIN`，生成物常量
`fullJoin_`；`full` 仍是既有非保留字 token）、`using`（`Join.Using` 在 Rust
侧写作裸标识符字段 `r#using`，局部名仍用 `v_using`）、以及
**`list`**（`pub const r#list: i32`；本片 `ast::Item::Assignments(list)` 的
绑定被当成常量模式，编译报 `expected Vec<Assignment>, found i32`——改为
`v_assigns` 后修复，印证 §1.3 的陷阱）。
窗口/关键字函数片新增实测撞名：`list` 再次命中（`ExprList(list)` /
`WindowSpecs(list)`：编译报 `expected Vec<Expr>, found i32`，改为
`v_cd_list`/`v_kwargs`/`v_wlist`）、以及 `window` / `rows` / `rangeKwd` /
`groups` / `current` / `unbounded` / `preceding` / `following` / `unknown` /
`rowNumber` / `rank` / `denseRank` / `cumeDist` / `percentRank` / `ntile` /
`lead` / `lag` / `firstValue` / `lastValue` / `nthValue` / `respect` / `nulls` /
`first` / `last` / `mod`（全是 token 常量）。动作局部名统一 `v_win_*` /
`v_wnd*` / `v_frame_*` / `v_wsd_*` / `v_<func>_*` 前缀。

### 1.4 `<ident>` → `<item>` 的默认传递陷阱

Rust 骨架的默认动作是**整 union 克隆**，但上游 goyacc 里
`TableAsName: Identifier`（`<ident>` → `<item>`）依赖 Go 的
`string` → `interface{}` 自动装箱。整 union 克隆只复制 `.ident`，
`.item` 仍是 `Default`，会静默丢表别名。本片为 `TableAsName: Identifier`
**插入显式动作**把 `.ident` 搬进 `Item::Str`；同类跨标签默认路径已逐条核对。

## 2. 再生成命令（唯一入口）

在 crate 根目录执行（`-o` 相对路径会写进生成物注释，必须固定）：

```bash
cd /home/nzinfo/src.db/dendro-db/dendro-parse
/usr/local/bison-fork/bin/bison -L rust \
  -o src/dialect/my/parser_gen.rs \
  grammar/mysql-tidb/adapted/parser_adapt.y
```

- bison：`/usr/local/bison-fork/bin/bison`（`dendrodb/bison` `feat/lalr1-rust`，
  `3.8.2.3-7434-dirty`）。
- 同路径连续两次生成 **sha256 相同**（片 39 实测）：
  `ba0dc54f594c4079a0b0d20f263975b726e1def10736bfc85c96eca109f33f9d`，
  生成物 **143,859 行**，`grep -c "TODO(adapt)"` = **944**（grammar 945），
  `grep -c "yyerror("` = **877**（带 `unsupported: ` 前缀 **802**）；
  PA9 起生成物为每臂 `fn yyaction_N` 子函数形态，`grep -c '^fn yyaction_'`
  = **2,003**（`=> Some(yyaction_` 分派 2,003；无 `=> { //` 行）。片 39
  变动：`TODO(adapt)` 1,071 → 944（−127：Show/Explain 族 106 桩 +
  `ExplainableStmt: SubSelect`、`Int64Num`、`Username`/`Rolename*`、
  `FulltextSearchModifierOpt`、`FunctionNameOptionalBraces`、`UpdateIndexesOpt`
  等同族/helper 21 桩）；新增 1 条产生式（`ExplainFormatType: Identifier`）
  与 1 个动作子函数（`ExplainFormatType: "ROW"` 拒绝臂）；grammar
  `yyerror(` 798 → **875**。历史基线：片 38 为 142,742 行 / sha256
  `12a10036…` / 1,071 / 800 / 2,002；片 37 为 141,991 行 / sha256
  `4b97c182…` / 1,083 / 784 / 1,997。
- 片 40 实测（2026-12-16）：`parser_gen.rs` **147,305 行**，sha256
  `2f99238ab0ffb13dfa3b7f2c5da301c376a282fe59048937328302c8d0ff5547`；
  `grep -c "TODO(adapt)"` = **712**（grammar 713）；`grep -c "yyerror("` =
  **1038**（带 `unsupported: ` 前缀 **924**）；`grep -c '^fn yyaction_'` =
  **2,031**（`=> Some(yyaction_` 分派 2,031）；`scripts/regen.sh --check my`
  **字节一致**；bison **0 冲突**（片 39 遗留 `ExplainFormatType` 7 个显式
  token 备选与 `Identifier` 的 84 个 reduce/reduce 冲突通过删重消除，语言
  与 AST 不变）。
- 片 41 实测（2026-12-16）：`parser_gen.rs` **146,558 行**，sha256
  `5edd11d229b642b850355dc6b5e3a802114156e29ce445f73f2b347636c918e4`；
  `grep -c "TODO(adapt)"` = **593**（grammar 662）；`grep -c "yyerror("` =
  **1101**（带 `unsupported: ` 前缀 **987**）；`grep -c '^fn yyaction_'` =
  **1,995**（`=> Some(yyaction_` 分派 1,995）；`scripts/regen.sh --check my`
  **字节一致**；bison **0 冲突**。新增 40 条产生式/动作函数，76 条旧动作
  函数消失（旧存储过程复合体子规则变为不可达 + 被 `SelectIntoClause`/
  `RowAliasOpt` 等新规则替换），故动作函数净 −36；行数随生成表/状态数变化
  为 −747。`TODO(adapt)` 712 → 593（−119：本片直译的原桩覆盖字符集 intro-
  ducer/CAST/列 charset、CREATE/DROP 对象、SELECT 选项/INTO/locks、DML
  VALUES/row alias、@var :=、SET TRANSACTION、DDL 扩展等族）。
- **不要**重跑 `scripts/adapt-for-rust-bison.py`：翻译开始后 adapted 文件
  仅手工维护（脚本会把非空 Rust 动作重新注释化）。
- 生成后跑全量门禁：`bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse'`。

## 3. 切片定义与 AST

入口：

```rust
dendro_parse::dialect::my::parse(&str) -> Result<ParseTree, ParseError>
dendro_parse::dialect::my::unparse(&ParseTree) -> String
```

（`src/dialect/my/bison_glue.rs` / `unparse.rs`；`lib.rs` 未新增根级
re-export，路径经 `dialect::my`。）

首片要求的五形态（golden：`tests/my_select_roundtrip.rs`）：

| 输入 | AST 形状 |
|---|---|
| `SELECT 1` | `SelectStmt.fields = [SelectField{offset:7, expr:ValueExpr{Int(1), offset:7}}]` |
| `SELECT 'x'` | `ValueExpr{Str("x"), offset:7}` |
| `SELECT col` | `ColumnNameExpr{ColumnName{name:"col"}, offset:7}` |
| `SELECT col FROM t` | `SelectStmt.from = TableRefsClause{Join{left:TableSource{TableName{name:"t"}, as_name:""}}}` |
| `SELECT * FROM t` | `SelectField{wild_card:Some(WildCardField{})}` + 同上 FROM |

AST 镜像 TiDB `pkg/parser/ast` 节点：`SelectStmt` / `SelectStmtOpts` /
`FieldList` / `SelectField` / `WildCardField` / `ColumnNameExpr` /
`ColumnName` / `ValueExpr` / `Value` / `TableRefsClause` / `Join` /
`ResultSetNode` / `TableSource` / `TableName`，DDL 片的 `CreateTableStmt` /
`ColumnDef` / `FieldType` / `ColumnOption` / `IndexDef`（`Constraint`）/
`IndexPartSpecification` / `CreateIndexStmt` / `DropTableStmt` /
`AlterTableStmt` / `AlterTableSpec` / `TableOption`。差异：`model.CIStr` 展平为
`String`；`ValueExpr.offset` / `ColumnNameExpr.offset` 为新增位置字段
（TiDB 节点无）；`SelectField.text` 保留但恒为空；`SelectField` 的
projection offset 语义未建模。

### 3.1 WHERE 表达式片（2026-12-12 第二片）

golden：`tests/my_where_roundtrip.rs`（13 例）。表达式位置 `offset` 统一取
**表达式起始字节**（`@1.first`；TiDB 节点无该字段）。

| 输入 | AST 形状 |
|---|---|
| `SELECT a = 1` | `BinaryOperationExpr{Eq, l:ColumnNameExpr(a,7), r:ValueExpr(1,11), offset:7}` |
| `SELECT a <> 'x'` / `a != 'x'` | `BinaryOperationExpr{Ne, …}`（两种拼写同值） |
| `SELECT a < 1` / `<=` / `>` / `>=` | `BinaryOperationExpr{Lt/Le/Gt/Ge, …}` |
| `SELECT a <=> b` | `BinaryOperationExpr{NullEq, …}` |
| `SELECT a AND b` / `a OR b` | `BinaryOperationExpr{LogicAnd/LogicOr, …}` |
| `SELECT NOT a` | `UnaryOperationExpr{Not, v:…, offset:7}` |
| `SELECT (a)` | `ParenthesesExpr{expr:…, offset:7}`（offset = 左括号） |
| `SELECT a IS NULL` / `IS NOT NULL` | `IsNullExpr{not:false/true, …}` |
| `SELECT a IN (1, 'x')` / `NOT IN` | `PatternInExpr{list:[…], not:false/true, …}` |
| `SELECT a BETWEEN 1 AND 3` / `NOT BETWEEN` | `BetweenExpr{left,right,not, …}` |
| `SELECT a LIKE 'x%'` / `NOT LIKE … ESCAPE '!'` | `PatternLikeOrIlikeExpr{escape:b'\\'/b'!', is_like:true, …}` |
| `SELECT col FROM t WHERE a = 1 AND b < 2` | `SelectStmt.where_clause = Some(BinaryOperationExpr{LogicAnd, …})` |

新增 TiDB 镜像节点：`BinaryOperationExpr` / `UnaryOperationExpr` /
`ParenthesesExpr` / `IsNullExpr` / `PatternInExpr` / `BetweenExpr` /
`PatternLikeOrIlikeExpr`，以及 `opcode.Op` 子集 `Op`
（`LogicAnd`/`LogicOr`/`LogicXor`/`Not`/`Eq`/`Ne`/`Lt`/`Le`/`Gt`/`Ge`/`NullEq`）。
`%union <item>` 新增载荷：`Item::Bool`（IsOrNotOp 等）、`Item::Op`
（CompareOp）、`Item::ExprList`（ExpressionList）。

优先级完全交给语法声明（`%left pipes or` < `%left andand and` <
`%left between` < `%left eq ge le neq neqSynonym '>' '<' is like in` <
`%right not not2`）：
- `a = 1 AND b = 2 OR c = 3` → `OR(AND(Eq,Eq),Eq)`；
- `NOT a = 1` → `NOT(Eq)`：内层 `Expression: BoolPri` 无规则优先级，遇 `=`
  默认移进比较；而 `NOT Expression` 的 `%prec not` 只在 `NOT a AND b` 这类
  边界裁决为归约（→ `AND(NOT(a), b)`）；
- 比较左结合：`a = b = 1` → `Eq(Eq(a,b),1)`；
- 括号是**显式节点**（`ParenthesesExpr`），unparse 只按 AST 重放，不做
  隐式加括号。

### 3.2 ORDER BY / LIMIT 片（2026-12-12 第三片）

golden：`tests/my_order_limit_roundtrip.rs`（7 例）。

| 输入 | AST 形状 |
|---|---|
| `SELECT DISTINCT 1` | `SelectStmtOpts{distinct:true, explicit_all:false, sql_cache:true}`；`SelectStmt.distinct=true` |
| `SELECT ALL 1` | `SelectStmtOpts{distinct:false, explicit_all:true}`；`SelectStmt.distinct=false` |
| `SELECT a FROM t ORDER BY a` | `OrderByClause{pos:16, items:[ByItem{expr:ColumnNameExpr(a,25), desc:false, null_order:true, pos:25}]}` |
| `ORDER BY a ASC` / `a DESC` | `desc=false/true`，`null_order=false`（显式方向） |
| `ORDER BY 1` | `ByItem.expr = PositionExpr{n:1, pos:25}`（上游整数字面量改写） |
| `SELECT 1 LIMIT 5` | `Limit{pos:9, count:ValueExpr(Int(5),15), offset:None}` |
| `LIMIT 2, 5` | `Limit{offset:ValueExpr(Int(2),15), count:ValueExpr(Int(5),18)}` |
| `LIMIT 5 OFFSET 2` | 同 `Limit{offset:Int(2), count:Int(5)}`（unparse 规范化为 `LIMIT 2, 5`） |
| `SELECT a FROM t WHERE a > 1 ORDER BY a DESC LIMIT 10` | `where_clause` + `order_by` + `limit` 三者同时接线 |

位置口径：`OrderByClause.pos` = `ORDER` 起点；`ByItem.pos` = 该排序表达式起点；
`Limit.pos` = `LIMIT` 起点；`Limit.count`/`Limit.offset` 内的 `ValueExpr.offset`
= 数字字面量起点。`NullOrder` 保持上游语义：**未写方向**为 `true`，显式
`ASC`/`DESC` 为 `false`；unparse 因此只在 `null_order=true && !desc` 时省略
方向，显式 `ASC` 必须重建。

新增 TiDB 镜像节点：`OrderByClause` / `ByItem` / `Limit` / `PositionExpr`，
`Item::OrderByClause` / `Item::ByItems` / `Item::ByItem` / `Item::Limit`。
`ByItem::new` 复刻上游“整数字面量 → `PositionExpr`”改写；`Value::Int` 之外
的字面量（字符串/小数/浮点）保持原节点。`PositionExpr.n` 用 i64（TiDB 为
`int`），与 `Value::Int` 一致。

### 3.3 JOIN 片（2026-12-12 第四片）

golden：`tests/my_join_roundtrip.rs`（10 例）。上游 `JoinTable` / `JoinType` /
`CrossOpt` 的语义：

| 输入 | AST 形状 |
|---|---|
| `t1, t2` | `Join{left:TableSource(t1), right:TableSource(t2), tp:CrossJoin, on:None}`（既有逗号臂） |
| `t1 JOIN t2` / `INNER JOIN` / `CROSS JOIN` | 同上 `CrossJoin` + `on:None` |
| `t1 JOIN t2 ON c` / `INNER JOIN … ON` / `CROSS JOIN … ON` | `Join{tp:CrossJoin, on:Some(OnCondition{c})}` |
| `t1 LEFT JOIN t2 ON c` / `LEFT OUTER JOIN` | `Join{tp:LeftJoin, on:Some(OnCondition{c})}` |
| `t1 RIGHT JOIN t2 ON c` / `RIGHT OUTER JOIN` | `Join{tp:RightJoin, on:Some(OnCondition{c})}` |
| `t1 JOIN t2 ON c1 JOIN t3 ON c2` | 左结合：`Join{left:Join(t1,t2,c1), right:t3, on:c2}` |
| `t1, t2 JOIN t3 ON c` | `Join{left:Join(t1, nil), right:Join(t2,t3,c), tp:CrossJoin}` |
| `t1 a JOIN t2 b ON …` | `TableSource{source:TableName, as_name:"a"}`；canonical 补 `AS` |
| `t1 JOIN t2 USING (a, b)` | `Join{tp:CrossJoin, on:None, using:[a,b], natural_join:false, straight_join:false}`（JOIN 扩展片） |
| `t1 LEFT|RIGHT [OUTER] JOIN t2 USING (a)` | `Join{tp:LeftJoin|RightJoin, on:None, using:[a]}` |
| `t1 NATURAL JOIN t2` / `NATURAL LEFT|RIGHT [OUTER] JOIN` | `Join{natural_join:true}`；方向进 `tp`，无 ON/USING |
| `t1 STRAIGHT_JOIN t2 [ON c|USING (a)]` | `Join{straight_join:true}`；条件按 ON/USING 二选一 |
| `t1 FULL [OUTER] JOIN t2 ON c` / `USING (a)` | `Join{tp:FullJoin, on|using}`（**adapt 扩展**；TiDB v8.5 无 FULL JOIN） |

位置口径：`Join.offset` = 左表引用起点（`@1.first`；嵌套 Join 同值）；
`OnCondition.offset` = `ON` 关键字起点（`@n.first`）；`TableSource.offset` =
表名起点（`@1.first`）。三者均为 TiDB 节点没有的新增位置字段。

新增 TiDB 镜像节点/字段：`JoinType` 扩为 `CrossJoin`/`LeftJoin`/`RightJoin`，
并在 JOIN 扩展片增 `FullJoin`（adapt 扩展）；`Join.on: Option<OnCondition>`、
`Join.using: Vec<ColumnName>`（字段名 `r#using`，镜像上游 `Using`）、
`Join.natural_join`/`Join.straight_join`、`Join.offset`；
`OnCondition{expr, offset}`；`TableSource.offset`；`%union <item>` 新增
`Item::JoinType`，并提供 `ResultSetNode::from_item` 把 `TableRef` 的
`*ast.TableSource`/`*ast.Join` 统一成 `ResultSetNode`（非法载荷 `yyerror`）。

**canonical 拼写**：`JOIN`/`INNER JOIN`/`CROSS JOIN` 同 AST，统一输出 `JOIN`；
`LEFT|RIGHT OUTER JOIN` 统一输出 `LEFT|RIGHT JOIN`；无 `ON`/`USING` 的
`JOIN`/`INNER JOIN`/`CROSS JOIN` 是交叉连接，统一输出逗号 `t1, t2`（与既有
`TableRefs` 逗号臂一致）；`USING (col, …)` 按 AST 重建；`NATURAL` 与
`STRAIGHT_JOIN` 保留拼写；`FULL OUTER JOIN` 统一输出 `FULL JOIN`。
`ON` 表达式直接复用 WHERE 片的 `Expression` 与优先级（`a = b AND c = d OR e`
→ `OR(AND,Eq)`；括号是显式 `ParenthesesExpr`）。

**显式拒绝**（不静默）：
- `LATERAL` 派生表、表函数 `FROM f(…)`：TiDB v8.5 语法没有这两种形态；在语法
  末尾追加 4 条拒绝规则（`lateral` token 为 JOIN 片新增，仅用于拒绝）。
- `FROM` 子查询 / 括号表引用沿用既有 `TableFactor` 拒绝臂。
- `FULL JOIN` 缺 `ON`/`USING`、`NATURAL JOIN … ON`、`USING ()` 空清单：
  由语法报 Syntax（不静默补条件）。
- 多表 `UPDATE`/`DELETE`（含 `DELETE … USING`）与 `DELETE IGNORE` 仍显式
  Unsupported（见 §3.6/§3.11；§3.14 起已直译）。

JOIN 扩展片的 `FULL` 词法判定（不受影响的 `AS full` / 表名 `full` /
反引号 `` `FULL` `` / 不带 JOIN 的裸别名 `FULL`）见 §3.11 与 §7。

### 3.4 GROUP BY / HAVING / 聚合片（2026-12-12 第五片）

golden：`tests/my_group_agg_roundtrip.rs`（7 例）。

| 输入 | AST 形状 |
|---|---|
| `SELECT COUNT(*) FROM t` | `AggregateFuncExpr{f:"count", args:[ValueExpr(Int(1), offset=`*` 起点)], distinct:false, offset:7}`（上游把 `*` 改写成合成 `ValueExpr(1)`） |
| `SELECT COUNT(a) FROM t` | `AggregateFuncExpr{count, [ColumnNameExpr(a,13)], offset:7}` |
| `SELECT SUM(a), MIN(b), MAX(c), AVG(d) FROM t` | 四个 `AggregateFuncExpr`，`f` = `sum`/`min`/`max`/`avg`（小写，同 TiDB `ast.AggFunc*` 常量）；函数名起点分别为 7/15/23/31 |
| `SELECT a FROM t GROUP BY a` | `GroupByClause{items:[ByItem{expr:ColumnNameExpr(a,25), desc:false, null_order:true, pos:25}], rollup:false, pos:16}` |
| `GROUP BY a, b` | 同一 `GroupByClause`，`items` 两项（复用 `ByList`/`ByItem`） |
| `GROUP BY 1` | `ByItem.expr = PositionExpr{n:1}`（`ByItem::new` 的整数改写，与 ORDER BY 同源） |
| `GROUP BY a DESC` | `ByItem{desc:true, null_order:false}`（上游 GROUP BY/ORDER BY 共用 `ByList`，方向语法同样可达） |
| `GROUP BY a WITH ROLLUP` | `GroupByClause.rollup = true` |
| `SELECT a FROM t HAVING a > 1` / `… GROUP BY a HAVING COUNT(*) > 1` | `HavingClause{expr: <Expression 节点>, offset: HAVING 起点}`；表达式直接复用 WHERE 片（比较 / AND / OR / 括号 / 聚合左操作数） |

位置口径：`GroupByClause.pos` / `HavingClause.offset` / `AggregateFuncExpr.offset`
= `GROUP` / `HAVING` / 函数名起始字节（`@1.first`；TiDB 节点无这些字段）。
`ByItem.pos` 沿用 ORDER BY 片口径（表达式起点）；`COUNT(*)` 的合成实参
`ValueExpr.offset` 取 `*` 起点。**canonical 形态**：`COUNT(*)` 与 `COUNT(1)`
在上游 AST 同构，本片 unparse 统一输出 `COUNT(*)`（两者实参占同一字节位置，
`parse -> unparse -> parse` 仍逐字段同构）；聚合名统一大写。

**显式拒绝**（`yyerror` + `YYERROR`，不静默当普通函数/聚合）：

- 聚合内 `DISTINCT`：`COUNT(DISTINCT …)`（独立备选 1572）与
  `SUM|MIN|MAX|AVG(DISTINCT …)`（`BuggyDefaultFalseDistinctOpt` 返回 true 后
  在动作里拒绝）；`COUNT(ALL …)`（1573）同样显式拒绝。
- 聚合内 `ORDER BY`：上游只有 `GROUP_CONCAT` 带 `OrderByOptional`；
  `GROUP_CONCAT(…)`（1576）整臂显式拒绝（消息含
  `ORDER BY inside aggregate`）。
- 窗口 `OVER`：`OptWindowingClause: WindowingClause`（1750）纯拒绝；
  `COUNT/SUM/… (…) OVER …` 与普通函数窗口同路径拒绝。
- 其余聚合族：`BIT_AND/OR/XOR`、`STDDEV_POP/SAMP`、`VAR_POP/SAMP`、
  `GROUP_CONCAT` 已于后续片直译（§3.12/§3.14/§3.16）；`JSON_ARRAYAGG/
  OBJECTAGG`、`APPROX_*` 仍为未译桩（本片词法器不产出其 token，不可达，
  见 §7）。

### 3.5 集合运算片（2026-12-12 第六片）

golden：`tests/my_setop_roundtrip.rs`（8 例）。AST 镜像 TiDB
`ast.SetOprStmt` / `ast.SetOprSelectList` / `ast.SetOprType` /
`ast.SubqueryExpr`（`SubSelect`），并给 `SelectStmt` 补
`after_set_operator`（`AfterSetOperator *ast.SetOprType`）与
`is_in_braces`（`IsInBraces bool`）。

| 输入 | AST 形状 |
|---|---|
| `SELECT 1 UNION SELECT 2` | `SetOprStmt{select_list:{selects:[Select(1), Select(2, after=Union)], offset:0}, offset:0}` |
| `SELECT 1 UNION ALL SELECT 2` | 第二项 `after_set_operator = Some(UnionAll)` |
| `UNION DISTINCT` / `INTERSECT DISTINCT` / `EXCEPT DISTINCT` | 与无 DISTINCT 同值（`Union`/`Intersect`/`Except`）；`DISTINCT` 不进入 AST |
| `SELECT 1 INTERSECT SELECT 2` / `EXCEPT` | `Intersect` / `Except`；`* ALL` 对应 `IntersectAll` / `ExceptAll` |
| `SELECT 1 UNION SELECT 2 UNION SELECT 3` | **平铺** 3 项，算子按出现顺序挂在第 2/3 项（TiDB `SetOprClauseList` 左递归，无 INTERSECT 高优先级） |
| `(SELECT 1) UNION (SELECT 2)` | 两项都是嵌套 `SetOprSelectList`（单操作数分组；`offset` = 左括号）；内部 `selects:[Select]` |
| `(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3` | 首项为嵌套分组（展平内层 `selects`），尾项 `Select` 带 `Intersect` |
| `SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1` | 尾操作数的 `ORDER BY`/`LIMIT` **上提**到 `SetOprStmt`，并在尾 `SelectStmt` 上清空 |
| `(SELECT 1)` | `Statement::Select(SelectStmt{is_in_braces:true})`（`SubSelect` 顶层路径） |
| `(SELECT 1 UNION SELECT 2)` | `Statement::SetOpr(SetOprStmt{is_in_braces:true})`；`offset` = 内层首 `SELECT` |
| `SELECT 1 UNION (SELECT 2 ORDER BY 1)` | 括号分组的 `SelectStmt` 保留自己的 `ORDER BY`（不上提） |

位置口径（均为 TiDB 节点没有的新增字段）：
- `SetOprStmt.offset` / 顶层 `SetOprSelectList.offset` = 首操作数起始
  （`@1.first`；首操作数为括号形式时含 `(`）；
- 括号分组的 `SetOprSelectList.offset` = 该操作数左括号（`@3.first` 等）；
- `SelectStmt.offset` 不存在（沿用首片）；操作数内字段位置仍取各自表达式
  / 子句起点；`SetOprStmt.order_by.pos` / `limit.pos` = 上提后的关键字起点。

**canonical 拼写**（复刻上游 `SetOprStmt.Restore` /
`SetOprSelectList.Restore`）：算子按 `UNION`/`UNION ALL`/`EXCEPT`/`EXCEPT
ALL`/`INTERSECT`/`INTERSECT ALL` 输出；嵌套分组（`SetOprItem::SelectList`）
**恒加括号**，因此 `(SELECT 1) UNION (SELECT 2)` 与
`SELECT 1 UNION SELECT 2` 的 AST 不同构、canonical 输出也各自稳定；
`UNION DISTINCT` 规范化为 `UNION`；上提的 `ORDER BY`/`LIMIT` 追加在末尾
（`LIMIT n OFFSET m` 仍规范化为 `LIMIT m, n`）。

`SubSelect`（`<expr>` → `Expr::SubqueryExpr`）本片直译 3 形态：
`'(' SelectStmt ')'`、`'(' SetOprStmt ')'`、`'(' SubSelect ')'`（折叠多余
括号，offset 取最外层左括号）。`SimpleExpr: SubSelect` 仍显式拒绝，故
`SubqueryExpr` 只经集合运算操作数路径进入 AST；`unparse` 恒输出 `( … )`。

**显式拒绝**（`yyerror` + `YYERROR`）：
- `WITH`/CTE：`SetOprStmt: WithClause …`（1882/1883）、
  `SelectStmtWithClause`（1709/1710）、`SubSelect: '(' SelectStmtWithClause
  ')'`（1867）全部改为纯拒绝（消息 `WITH clause (CTE)`）。若不改，
  `<statement>` 默认克隆会静默上传内层 `SelectStmt`（WITH 被丢弃）。
- `TABLE` 语句 / `VALUES` 表值构造：词法器新增保留字 token `tableKwd_` /
  `values_` / `row_`，使既有 `SelectStmt: "TABLE" …`（1707）与
  `SelectStmt: "VALUES" …`（1708）拒绝臂可达；集合运算里
  `UNION TABLE t` / `UNION VALUES ROW(…)` 同样命中（不静默当操作数）。

### 3.6 DML 片（2026-12-12 第七片）

golden：`tests/my_dml_roundtrip.rs`（11 例）。AST 镜像 TiDB
`ast.InsertStmt` / `ast.UpdateStmt` / `ast.DeleteStmt` / `ast.Assignment`，
`Statement` 增加 `Insert` / `Update` / `Delete` 三个变体（`Box` 包装），
`StatementList` 的接收判据由 `is_select()` 放宽为 `is_parsed()`（SELECT /
集合运算 / INSERT / UPDATE / DELETE）；`is_select()` 语义不变（测试仍可用）。

| 输入 | AST 形状 |
|---|---|
| `INSERT INTO t VALUES (1)` | `InsertStmt{offset:0, table:{Join{left:TableSource{t, offset:12}}}, columns:None, lists:[[ValueExpr{Int(1), offset:22}]], select:None, is_replace:false, ignore_err:false, on_duplicate:[], setlist:false}` |
| `INSERT INTO t (a, b) VALUES (1, 'x')` | `columns:Some([ColumnName{a}, ColumnName{b}])`；`lists:[[Int(1)@29, Str("x")@32]]` |
| `INSERT INTO t VALUES (1, 2), (3, 4)` | `lists` 两行：`[[Int(1)@22, Int(2)@25], [Int(3)@30, Int(4)@33]]` |
| `INSERT INTO t () VALUES ()` | `columns:Some([])`（显式空清单）；`lists:[[]]`（空行） |
| `INSERT INTO t SELECT a FROM t` | `columns:None`、`lists:[]`、`select:Some(Select(SelectStmt{fields:[a@21], …}))` |
| `INSERT INTO t (a) SELECT 1` | `columns:Some([a])` + 同上 `select` |
| `INSERT INTO t SELECT 1 UNION SELECT 2` | `select:Some(SetOpr(SetOprStmt{…}))` |
| `INSERT INTO t (SELECT 1)` / `(a) (SELECT 1)` | `select:Some(Select(SelectStmt{is_in_braces:true}))`（上游 `x.IsInBraces = true`） |
| `UPDATE t SET a = 1, b = 2 WHERE c = 3` | `UpdateStmt{offset:0, table_refs:{Join{TableSource{t,offset:7}}}, list:[Assignment{a, offset:13}, Assignment{b, offset:20}], where_clause:Some(BinaryOperationExpr{Eq, c@32, 3@36, offset:32}), order:None, limit:None, ignore_err:false}` |
| `UPDATE t AS x SET a = x.a` | `TableSource{as_name:"x"}`；`Assignment.expr = ColumnNameExpr{table:"x", name:"a"}` |
| `DELETE FROM t WHERE a = 1` | `DeleteStmt{offset:0, table_refs:{Join{TableSource{t,offset:12}}}, where_clause:Some(Eq{a@20,1@24}), order:None, limit:None, is_multi_table:false, quick:false}` |
| `DELETE FROM t` | `where_clause:None` |
| `DELETE FROM t AS x WHERE …` | `TableSource{as_name:"x"}` |

位置口径（TiDB 节点没有的新增字段）：
- `InsertStmt.offset` / `UpdateStmt.offset` / `DeleteStmt.offset` = `INSERT` /
  `UPDATE` / `DELETE` 关键字起点（`@1.first`）；
- `InsertStmt.table` 是上游同款 `TableRefsClause{Join{left:TableSource}}`
  包装，`TableSource.offset` / `Join.offset` = 表名起点（INSERT 取 `@6`、
  DELETE 取 `@7`；UPDATE 取 `@5` 的 `TableSource.offset`）；
- `Assignment.offset` = 赋值左值列名起点（`@1.first`）；
- `ColumnName` 本身不带位置（TiDB 节点无，且它与 `ColumnNameExpr` 共用，
  不新增字段）；INSERT 列清单的列位置因此不建模（值与顺序完整）；
- `columns` 用 `Option<Vec<ColumnName>>` 复刻上游 `nil` vs 空切片的区别：
  `INSERT INTO t VALUES …` → `None`，`INSERT INTO t () VALUES …` → `Some([])`。

**canonical 拼写**：`INSERT [IGNORE] INTO <table_refs> [(cols)] VALUES (…), (…)`；
`INSERT … SELECT …` 直接接查询（括号化子查询按 `is_in_braces` 重建括号，
`INSERT INTO t (SELECT 1)` 与 `INSERT INTO t SELECT 1` 是**不同 AST**，各自
canonical 稳定）；`ON DUPLICATE KEY UPDATE col = expr, …` 追加在 VALUES/SELECT
之后；`REPLACE INTO …`（`is_replace`）；`UPDATE [IGNORE] <table_refs> SET
col = expr, … [WHERE …] [ORDER BY …] [LIMIT n]`；`DELETE FROM <table_refs>
[WHERE …] [ORDER BY …] [LIMIT n]`。`INSERT` 的 `INTO` 恒输出（输入可省略，
规范化后稳定）；裸表别名规范化为 `AS`（与 SELECT 片一致）。

**显式拒绝**（`yyerror` + `YYERROR`，不静默）：

| 形态 | 产生式臂（yyn） | 消息 |
|---|---|---|
| `LOW_PRIORITY` / `HIGH_PRIORITY` / `DELAYED` | `Priority`（1647–1649）+ `PriorityOpt: Priority`（1651） | `statement priority` |
| `PARTITION (…)` | `PartitionNameListOpt` 非空臂 | `PARTITION selection` |
| table optimizer hint | `TableOptimizerHintsOpt` 非空（1857） | `table optimizer hint` |
| `DELETE QUICK` | `QuickOptional: "QUICK"`（1664） | `QUICK modifier` |
| `DELETE IGNORE` | `DeleteWithoutUsingStmt` 动作内校验（`IgnoreOptional` 已可返回 true，INSERT/UPDATE 支持） | `DELETE IGNORE` |
| 多表 UPDATE（`TableRef` 为 Join / `TableRefs` 备选） | 2490（Join 分支）/ 2491 | `multi-table UPDATE` |
| 多表 DELETE（`DELETE t1 FROM …` / `… USING …`） | 532 / 533 | `multi-table DELETE` / `multi-table DELETE (USING)` |
| `INSERT … SET col = …` | `InsertValues: "SET" …`（1361）+ `ColumnSetValueList`（1373/1374） | `INSERT ... SET` |
| `VALUES (DEFAULT)` / `SET a = DEFAULT` | `ExprOrDefault: "DEFAULT"`（1372） | `DEFAULT value` |
| `WITH …` + DML | `DeleteFromStmt` WITH（536/537）、`UpdateStmt` WITH（2489）、`InsertValues: SelectStmtWithClause`（1354/1359） | `WITH clause (CTE)` |

`INSERT INTO t SET a = 1` 的拒绝发生在 `ColumnSetValueList` 归约时，因此
span 是首个列名（不是 `SET`）——测试断言实测值。REPLACE / ON DUPLICATE /
INSERT+UPDATE IGNORE / UPDATE+DELETE ORDER BY+LIMIT 自 DML 扩展片起支持，
见 §3.11。

### 3.7 算术/一元/普通函数片（2026-12-12 第八片）

golden：`tests/my_expr_roundtrip.rs`（10 例）。表达式位置 `offset` 沿用
WHERE 片口径：`BinaryOperationExpr.offset` / `UnaryOperationExpr.offset` =
表达式起始（一元算子起点）；`FuncCallExpr.offset` = 函数名起点
（TiDB 节点无该字段）。

| 输入 | AST 形状 |
|---|---|
| `SELECT a + 1` | `BinaryOperationExpr{Plus, l:ColumnNameExpr(a,7), r:ValueExpr(1,11), offset:7}` |
| `SELECT a - 1` / `a * 1` / `a / 1` / `a % 1` | `Minus` / `Mul` / `Div` / `Mod`（opcode 同名） |
| `SELECT 1 + 2 * 3` | `Plus(1@7, Mul(2@11, 3@15)@11)@7`（`* / %` 高于 `+ -`） |
| `SELECT 1 * 2 + 3` | `Plus(Mul(1@7,2@11)@7, 3@15)@7` |
| `SELECT a - b - c` | `Minus(Minus(a,b)@7, c@15)@7`（左结合） |
| `SELECT a / b % c` | `Mod(Div(a,b)@7, c@15)@7`（同级左结合） |
| `SELECT a + 1 = 2` | `Eq(Plus(a,1)@7, 2@15)@7`（算术高于比较） |
| `SELECT -a` / `+1` / `~a` / `!a` | `UnaryOperationExpr{Minus/Plus/BitNeg/Not2, offset:7}` |
| `SELECT NOT a` | `UnaryOperationExpr{Not, offset:7}`（复用 WHERE 片） |
| `SELECT - -1` | 两层 `UnaryOperationExpr{Minus}`（offset 7 / 9，字面量 10） |
| `SELECT -a * b` | `Mul(Unary(-,a)@7, b@12)@7`（`neg` 高于二元算术） |
| `SELECT -(a + b)` | `Unary(-, ParenthesesExpr(Plus)@8)@7` |
| `SELECT f()` | `FuncCallExpr{tp:Generic, schema:"", fn_name:"f", args:[], offset:7}` |
| `SELECT f(1)` | `args=[ValueExpr(1,9)]` |
| `SELECT f(a, 1, 'x')` | `args=[a@9, 1@12, Str("x")@15]` |
| `SELECT f(g(1), 2)` | 嵌套 `FuncCallExpr`（g@9，1@11）+ `2@15` |
| `SELECT my_f(a + 1)` | 实参为 `Plus(a@12, 1@16)`；`FuncCallExpr@7` |
| `SELECT a FROM t WHERE f(a) > 0` | `Gt(FuncCallExpr(f,[a@24])@22, 0@29)@22` |
| `UPDATE t SET a = a + 1` | `Assignment{column:a@13, expr:Plus(a@17,1@21)@17}` |
| `UPDATE t SET a = f(b)` | `Assignment.expr = FuncCallExpr(f,[b@19])@17` |
| `INSERT INTO t VALUES (1 + 2)` | `lists[0] = [Plus(1@22,2@26)@22]` |
| `DELETE FROM t WHERE a - 1 = 0` | `Eq(Minus(a@20,1@24)@20, 0@28)@20` |

**优先级/结合性**完全交给语法声明（`%left '|'` < `%left '&'` <
`%left rsh lsh` < `%left '-' '+'` < `%left '*' '/' '%' div mod` < `%left '^'`
< `%left '~' neg` < `%right not not2`）；本片只产生 `+ - * / %` 与
`neg` 一元族，其余（`| & ^ << >>`、`DIV`/`MOD` 二元关键字、`||` 拼接、
`INTERVAL` 算术）仍是显式拒绝臂/语法错误（见 §5/§6.3）。
一元 `-`/`+`/`~`/`!` 的 `%prec neg` 高于二元算术：
`-a * b` → `Mul(Unary(-,a), b)`；`NOT` 复用 `Expression: "NOT" Expression`
（`%right not`），`NOT a = 1` 与 TiDB 一样解析为 `NOT(a = 1)`。

**普通函数调用**：
- 只有 `FunctionCallGeneric: identifier '(' ExpressionListOpt ')'` 直译
  （裸标识符/反引号标识符，`identifier` 是词法 token，不含关键字 token）；
- `ExpressionListOpt` 空臂显式构造 `Item::ExprList([])`（否则骨架默认
  `Item::Empty` 会被防御性拒绝）；
- `FuncCallExpr` 镜像 TiDB `Tp`/`Schema`/`FnName`/`Args`，本片只产生
  `Tp=FuncCallExprTypeGeneric`、`Schema=""`；`FnName` 保留词法原文拼写
  （`Now()` 仍是 `"Now"`，canonical 不折叠大小写）；
- 聚合名（`COUNT`/`SUM`/`MIN`/`MAX`/`AVG`）仍走 `SumExpr` →
  `AggregateFuncExpr`，不被普通函数路径吞并（词法器的 `builtin*`/
  `avg` 映射不变）；`COUNT(*)` 的 canonical 仍是 `COUNT(*)`。

**canonical unparse（优先级感知）**：二元 `+ - * / %` 与比较/逻辑共用
`expr_sql_at(parent, right)`：左子 `prec < parent`、右子 `prec <= parent`
时补括号（左结合），故 `Mul(Plus(a,b),c)` → `(a + b) * c`、
`Minus(a,Minus(b,c))` → `a - (b - c)`、`Minus(Minus(a,b),c)` → `a - b - c`；
解析产生的括号组是显式 `ParenthesesExpr`，因此 canonical 输入
`parse -> unparse -> parse` 逐字段（含 offset）同构。一元输出
`-x`/`+x`/`~x`/`!x`；`-` 的操作数以 `-` 开头时输出 `- -x`（避免 `--`
注释起始）；`NOT` 按紧随其后的完整 Expression 平铺输出，解析产生的
`NOT(a = 1)` 不会额外加括号。

**显式拒绝**（`yyerror` + `YYERROR`，不静默）：

| 形态 | 产生式臂（yyn） | 消息 |
|---|---|---|
| `COALESCE(…)`/`LEFT(…)`/`RIGHT(…)` | `SimpleExpr: FunctionCallKeyword`（1427；CASE/CAST 片改为 Empty 防御；窗口片起三名为白名单直译） | 其余关键字函数名仍 `function call (keyword)` |
| `f(…) OVER …`（普通函数） | 本片新增 `SimpleExpr: FunctionCallGeneric WindowingClause`（1430；窗口片起直译） | ~~`function call window (OVER)`~~ → `WindowFuncExpr` |
| `f(…) FILTER (WHERE …)` | 本片新增 `SimpleExpr: FunctionCallGeneric filterKwd …`（1431） | `function call FILTER clause`（仍拒绝） |
| `COUNT(*) FILTER (WHERE …)` | 本片新增 `SimpleExpr: SumExpr filterKwd …`（1432；窗口片起直译） | ~~`aggregate function FILTER clause`~~ → `filter` 字段 |
| `db.f(…)`（模式限定） | `FunctionCallGeneric: Identifier '.' Identifier …`（1599，并入拒绝） | `schema-qualified function call` |
| `f(a => 1)`（命名实参） | 词法器（`=>` 无产生式） | `named function argument (=>)` |
| `f(VARIADIC a)` | 词法器（实参位置的 `VARIADIC` 无产生式） | `VARIADIC function argument` |
| `IF(…)`/`DATE(…)` 等其余关键字函数 | `SimpleExpr: FunctionCallKeyword`（1427） | `function call (keyword)` |
| `ROW_NUMBER() OVER …` | 窗口片起由 `WindowFuncCall` 直译为 `WindowFuncExpr` | Syntax/`window function spec`（仅载荷异常时） |

`CASE`/`CAST`/`CONVERT` 与类型化字面量已由 CASE/CAST 片直译（§3.9），
本片摘要中的拒绝形态只剩关键字函数族；`FILTER` 只在上一 token 是 `)` 且
后面紧跟 `(` 时成为 `filterKwd`（裸 `filter` 仍是标识符）。`=>` 在词法层
直接 `Unsupported`（带 `=>` 精确 span）。

### 3.8 DDL 片（2026-12-12 第九片）

golden：`tests/my_ddl_roundtrip.rs`（12 例）。AST 镜像 TiDB
`ast.CreateTableStmt` / `ast.ColumnDef` / `types.FieldType` /
`ast.ColumnOption` / `ast.Constraint`（本片节点名 [`IndexDef`]，别名
`Constraint`）/ `ast.IndexPartSpecification` / `ast.CreateIndexStmt` /
`ast.DropTableStmt` / `ast.AlterTableStmt` / `ast.AlterTableSpec` /
`ast.TableOption`，`Statement` 增加 `CreateTable` / `CreateIndex` /
`DropTable` / `AlterTable` 四个变体（`Box` 包装）；`is_parsed()` 接收面
扩到 DDL（`StatementList` 不再拒绝）。

| 输入 | AST 形状 |
|---|---|
| `CREATE TABLE t (a INT)` | `CreateTableStmt{offset:0, table:t, if_not_exists:false, cols:[ColumnDef{name:a, offset:16, tp:FieldType{Long, flen:-1, decimal:-1, offset:18}, options:[]}], constraints:[], options:[]}` |
| `CREATE TABLE IF NOT EXISTS t (a INT)` | `if_not_exists:true` |
| `CREATE TABLE t (a INT NOT NULL, b VARCHAR(10) DEFAULT 'x', c BOOL DEFAULT TRUE, PRIMARY KEY (a, b))` | 列选项 `[NotNull@36]` / `[DefaultValue@60, ValueExpr(Str("x")@68)]` / `[DefaultValue@83, ValueExpr(Bool(true)@91)]`；`IndexDef{PrimaryKey, name:"", keys:[a@110, b@113], offset:97}` |
| `CREATE TABLE t (a INT PRIMARY KEY, b INT UNIQUE, c INT DEFAULT -1)` | 列级 `PrimaryKey@22` / `UniqKey@41`；`DEFAULT -1` → `UnaryOperationExpr{Minus, offset:63, v:ValueExpr(Int(1))}` |
| `CREATE TABLE t (a INT, b VARCHAR(10), PRIMARY KEY (a), UNIQUE KEY (b))` | 单列约束：`PrimaryKey@38`、`Uniq@55`；键列 offset = 列名起点（51 / 67） |
| `CREATE TABLE t (a INT, b INT, PRIMARY KEY pk (a, b), UNIQUE KEY uk (b))` | 命名约束：`IndexDef.name = "pk"/"uk"`（`CONSTRAINT pk …` 输入同值） |
| `CREATE TABLE t (a INT) ENGINE = InnoDB` | `TableOption{Engine, "InnoDB", offset:23}` |
| `CREATE TABLE t (a INT, b INTEGER, c BIGINT, d VARCHAR(5), e TEXT, f BOOL, g BOOLEAN, h DECIMAL, i DECIMAL(10), j DECIMAL(10, 2))` | `FieldType.tp = Long/Long/Varchar/Blob/Tiny/Tiny/NewDecimal…`；`flen`/`decimal` 用 `-1` = `types.UnspecifiedLength`；`BOOLEAN` → `Tiny, flen:1` |
| `CREATE [UNIQUE] INDEX [IF NOT EXISTS] name ON t (col[(len)] [DESC], …)` | `CreateIndexStmt{offset:0, if_not_exists, index_name, table, index_part_specifications:[IndexPartSpecification{column, length, desc, offset}], key_type:None/Unique}` |
| `DROP TABLE [IF EXISTS] t1, t2` | `DropTableStmt{offset:0, if_exists, tables:[…], is_view:false}` |
| `DROP VIEW [IF EXISTS] v` | 同上 `is_view:true` |
| `ALTER TABLE t ADD [COLUMN] [IF NOT EXISTS] a INT` | `AlterTableStmt{offset:0, table:t, specs:[AlterTableSpec{AddColumns, offset:14, new_columns:[ColumnDef@25]}]}` |
| `ALTER TABLE t DROP [COLUMN] [IF EXISTS] a` | `AlterTableSpec{DropColumn, offset:14, old_column_name:Some(a)}` |
| `ALTER TABLE t ADD COLUMN b INT, DROP COLUMN a` | 两个 `AlterTableSpec` 按输入顺序 |

位置口径（TiDB 节点没有的新增字段）：
- `CreateTableStmt.offset` / `CreateIndexStmt.offset` / `DropTableStmt.offset`
  / `AlterTableStmt.offset` = `CREATE` / `DROP` / `ALTER` 关键字起点
  （`@1.first`）；
- `ColumnDef.offset` = 列名起点；`FieldType.offset` = 类型关键字起点；
- `ColumnOption.offset` = 选项关键字起点（`NOT NULL` 取 `NOT`；`PRIMARY KEY`
  取 `PRIMARY`；`DEFAULT` 取 `DEFAULT`）；
- `IndexDef.offset` = 约束/索引定义起点（`PRIMARY` / `UNIQUE` / `KEY` /
  `CONSTRAINT` 的 `@1.first`）；`IndexPartSpecification.offset` = 列名起点；
- `AlterTableSpec.offset` = `ADD` / `DROP` 关键字起点；
- `TableOption.offset` = `ENGINE` 关键字起点；
- `TableName` / `ColumnName` 仍不带位置字段（与既有片一致）；`DROP TABLE`
  多表时各表明细位置不建模（`TableNameList` 载荷只有表名）。

**canonical 拼写**：
- `CREATE TABLE [IF NOT EXISTS] t (col TYPE [NOT NULL|NULL] [DEFAULT expr]
  [PRIMARY KEY] [UNIQUE], …, PRIMARY KEY [name] (cols), UNIQUE KEY [name]
  (cols), KEY [IF NOT EXISTS] [name] (cols)) [ENGINE = value]`；
  列定义先于约束（TiDB AST 把 `Cols`/`Constraints` 分开存储，交错输入会被
  规范化）；`INTEGER`→`INT`、`BOOLEAN`→`BOOL`、`INDEX` 约束→`KEY`；
  `CONSTRAINT name …` 规范化为索引名形式（`PRIMARY KEY name (…)`），
  再解析得到同一 `IndexDef`；
- `CREATE [UNIQUE] INDEX [IF NOT EXISTS] name ON t (col[(len)] [DESC], …)`；
  `ASC`/缺省同值（`desc:false` 省略方向）；
- `DROP TABLE|VIEW [IF EXISTS] t1, t2`；
- `ALTER TABLE t ADD COLUMN [IF NOT EXISTS] col TYPE [options],
  DROP COLUMN [IF EXISTS] col`（多 spec 逗号分隔）；
- `ENGINE = InnoDB`（简单标识符裸写，否则字符串）。

**显式拒绝**（`yyerror` + `YYERROR`，不静默）：
- 列级：`AUTO_INCREMENT`、`COMMENT '…'`、`CHECK (…)`、`REFERENCES …`、
  `GENERATED ALWAYS AS (…)`、`COLLATE …`、`SERIAL`、`ON UPDATE …`、
  `COLUMN_FORMAT` / `STORAGE` / `AUTO_RANDOM`、`UNIQUE GLOBAL/LOCAL`、
  聚簇 `PRIMARY KEY`；
- 表级约束：`FOREIGN KEY (…) REFERENCES …`、`CHECK (…)`、`FULLTEXT`、
  `VECTOR INDEX`；
- 表选项/类型：`DEFAULT CHARSET …` / `COLLATE …`、`AUTO_INCREMENT=n`、
  `COMMENT='…'`、`PARTITION BY KEY (…)`（`HASH`/`RANGE`/`LIST` 未词法化，
  先报语法错误）、`CREATE TABLE … SELECT`、`TEMPORARY`、
  `IGNORE/REPLACE`（CREATE TABLE SELECT 修饰）、`ON COMMIT …`、
  `UNSIGNED/SIGNED/ZEROFILL`、函数索引键 `((expr))`、索引
  `USING`/`TYPE`/`COMMENT`/`LOCK`/`ALGORITHM`；
- 语句级：`CREATE VIEW`、空 `ALTER TABLE t`、`ALTER TABLE ADD (cols)`、
  `ADD constraint`（PK/UNIQUE/FK/CHECK）、`DROP PRIMARY KEY`、
  `DROP INDEX/KEY`、`DROP FOREIGN KEY`、`MODIFY`/`CHANGE`、
  `ALTER TABLE … ENGINE=…`。
- `CREATE TABLE … LIKE …` 当前先得语法错误（`LIKE` 与 `TableElementListOpt`
  的 LALR 冲突路径未走到拒绝臂），已记入 §6.2 风险表。

### 3.9 CASE/CAST 片（2026-12-12 第十片）

golden：`tests/my_case_cast_roundtrip.rs`（14 例）。AST 镜像 TiDB
`ast.CaseExpr` / `ast.WhenClause` / `ast.FuncCastExpr` /
`ast.CastFunctionType`；`Expr` 新增 `CaseExpr` / `FuncCastExpr` 两个变体，
`Item` 新增 `WhenClause` / `WhenClauses`。

- **CONVERT 与 FuncConvertExpr**：TiDB 没有独立的 CONVERT 节点，
  `CONVERT(expr, type)` 构造 `FuncCastExpr{FunctionType: CastConvertFunction}`。
  本片 `pub type FuncConvertExpr = FuncCastExpr` 保留任务口径的命名入口；
  unparse 按 `FunctionType` 选择 `CAST(… AS …)` / `CONVERT(…, …)`。
- **类型化字面量**：语法里是 `FunctionCallKeyword: "DATE" stringLit` 等三条
  （`SimpleExpr` 经 `FunctionCallKeyword` 进入，原「整臂拒绝」改为
  `Expr::Empty` 防御 + 直通，避免其它关键字函数分支静默）。TiDB 构造
  `FuncCallExpr{FnName: ast.DateLiteral/TimeLiteral/TimestampLiteral,
  Args: [ValueExpr(string)]}`（`ast.DateLiteral = "date"` 等），没有独立的
  Value 变体；本片同形，`ast::typed_literal_name` 是「函数名 → 关键字」的
  唯一映射，unparse 对「该名 + 单个字符串实参」输出 `DATE '…'`。
- **CastType 接受面**（TiDB v8.5 的 `CastType` + 本片 3 条 adapt 增补臂）：

| 目标类型 | AST `FieldType` | canonical |
|---|---|---|
| `SIGNED [INTEGER]` | `Longlong`, `unsigned:false` | `SIGNED` |
| `UNSIGNED [INTEGER]` | `Longlong`, `unsigned:true` | `UNSIGNED` |
| `CHAR` | `VarString`，flen/decimal `-1` | `CHAR` |
| `CHAR(n)` | `String`，flen `n`，decimal `-1` | `CHAR(n)` |
| `VARCHAR[(n)]`（adapt 增补） | `Varchar` | `VARCHAR[(n)]` |
| `TEXT[(n)]`（adapt 增补） | `Blob` | `TEXT[(n)]` |
| `DECIMAL[(p[, s])]` | `NewDecimal` | `DECIMAL[(p[, s])]` |
| `DATE` | `Date` | `DATE` |
| `TIME[(fsp)]` | `Duration` | `TIME[(fsp)]` |
| `DATETIME[(fsp)]` | `Datetime` | `DATETIME[(fsp)]` |
| `TIMESTAMP[(fsp)]`（adapt 增补） | `Timestamp` | `TIMESTAMP[(fsp)]` |

CAST/CONVERT 动作按上游 `mysql.GetDefaultFieldLengthAndDecimalForCast`
（TiDB v8.5 `pkg/parser/mysql/util.go` 的 `defaultLengthAndDecimalForCast`）
补齐未指定长度/小数位：`String (0,-1)`、`Date (10,0)`、`Datetime (19,0)`、
`NewDecimal (10,0)`、`Duration (10,0)`、`Longlong (22,0)`、`Double (22,-1)`、
`Float (12,-1)`、`JSON (4194304,0)`，未列出的类型保持 `(-1,-1)`。
`DATETIME`/`TIME` 在 CastType 里以 19/10 为基准，`fsp > 0` 时
`flen += 1 + fsp`。本片 adapt 把 `Timestamp` 也放进默认表并取 `(19,0)`，
使 `TIMESTAMP` 与 `TIMESTAMP(0)` 同构（与 DATETIME 一致）；TiDB 的默认表
没有 `TypeTimestamp`，这是本片偏差。

位置口径（TiDB 节点没有位置字段的新增字段）：
- `CaseExpr.offset` = `CASE` 起点；`WhenClause.offset` = `WHEN` 起点；
- `FuncCastExpr.offset` = `CAST`/`CONVERT` 起点；`FieldType.offset` = 目标
  类型关键字起点（`SIGNED`/`CHAR`/`DATE`/… 的 `@1.first`）；
- 类型化字面量：`FuncCallExpr.offset` = `DATE`/`TIME`/`TIMESTAMP` 起点，
  `ValueExpr.offset` = 字符串字面量起点（`@2.first`）。

| 输入 | AST 形状 |
|---|---|
| `CASE WHEN a = 1 THEN 1 ELSE 2 END` | `CaseExpr{value:None, when_clauses:[WhenClause{offset:12, expr:Eq(a@17,1@21), result:1@28}], else_clause:Some(2@35), offset:7}` |
| `CASE a WHEN 1 THEN 'x' …` | `value:Some(ColumnNameExpr(a@12))`；`WhenClause.offset` = `WHEN` 起点 |
| `CASE WHEN … THEN CASE WHEN … END ELSE 4 END` | `result` 是嵌套 `CaseExpr`（`offset` 为内层 `CASE` 起点） |
| `CAST(a AS SIGNED)` | `FuncCastExpr{offset:7, expr:a@12, tp:FieldType{Longlong,22,0,offset:17}, FunctionType:CastFunction}` |
| `CAST(a AS CHAR(10))` | `tp:FieldType{String,10,-1}` |
| `CAST(a AS DECIMAL(10, 2))` | `tp:FieldType{NewDecimal,10,2}` |
| `CONVERT(a, SIGNED)` | 同 CAST，`FunctionType:CastConvertFunction`，`tp.offset` = `SIGNED` 起点 |
| `DATE '2020-01-01'` | `FuncCallExpr{tp:Generic, fn_name:"date", args:[ValueExpr(Str)], offset:7}`，`ValueExpr.offset` = 字面量起点 |

**canonical 拼写**（`unparse`）：CASE 逐项 `WHEN … THEN …`；CAST 目标类型由
`cast_type_sql` 渲染（与 DDL 的 `field_type_sql` 分开：CAST 的 `SIGNED`/
`CHAR`/`TIME` 拼写不能借用 DDL 类型名）；与默认值等价的显式精度
（`DECIMAL(10, 0)`、`TIME(0)`、`DATETIME(0)`、`TIMESTAMP(0)`）规范化为更短
拼写，再解析 AST 仍同构；`SIGNED INTEGER`/`UNSIGNED INT` 的 `INTEGER` 拼写
不进入 AST；类型化字面量输出 `DATE '…'`。词法器对
`DATE/TIME/TIMESTAMP/SIGNED/DATETIME/TEXT` 保留 `ident` 载荷（非保留字仍可
裸写作列名）；`CHAR`/`CONVERT`/`UNSIGNED`/`ARRAY` 是保留字（裸写作列名报
语法错误，反引号可用）。

**显式拒绝**（`yyerror` + `YYERROR`，不静默）：

| 形态 | 产生式臂（yyn） | 消息 |
|---|---|---|
| ~~`CAST(x AS BINARY/YEAR/JSON/DOUBLE/FLOAT/REAL/VECTOR)`~~ | ~~`CastType` 的 7 条 `"<TYPE>"` 臂（1639/1642/1648–1652）~~ | `BINARY` 已于第十四片直译，`YEAR/JSON/DOUBLE/FLOAT/REAL` 已于算术补全片直译（§3.15）；`VECTOR`（1653）仍拒绝 |
| 未词法化的目标类型（`NCHAR`/`TINYINT`/…） | `SimpleExpr: builtinCast … identifier …` 三臂（1452–1454） | `CAST target type`（span = 类型标识符） |
| `CAST(x AS CHAR CHARACTER SET …)` / `CHAR BINARY` | `CastType: Char …` 对 `OptBinary` 的校验（1640） | `CAST target type CHAR with charset/BINARY` |
| `CAST(… AS type ARRAY)` | `ArrayKwdOpt: "ARRAY"`（1464）；CAST 主臂另有防御（1455） | `CAST ... ARRAY` |
| `CONVERT(x, 未译类型)` | `CONVERT` 主臂的 `Item::FieldType` 校验（1457） | `CONVERT target type` |
| `CONVERT(x USING charset)` | `SimpleExpr: "CONVERT" '(' Expression "USING" …`（1458） | `CONVERT ... USING` |
| `DATE(` / `TIME(` / `TIMESTAMP(` 等关键字函数形态 | `SimpleExpr: FunctionCallKeyword`（1427）的 Empty 防御 | `function call (keyword)` |

`OptBinary` 的 `BINARY` / `Character Set` 两臂以 `Item::Bool(true)` 标记
「存在修饰」（不再静默丢 charset/BinaryFlag）；DDL 的 `StringType` 与 CAST
的 `CastType` 各自显式拒绝。

### 3.10 查询组合片（2026-12-12 第十一片）

golden：`tests/my_compose_roundtrip.rs`（15 例）。覆盖：

| 输入 | AST 形状 |
|---|---|
| `WITH x AS (SELECT 1) SELECT …` | `SelectStmt.with = Some(WithClause{ctes:[CommonTableExpression{name:"x", col_name_list:[], query:SubqueryExpr}], is_recursive:false, offset:0})` |
| `WITH c1(a, b) AS (…), c2 AS (…) SELECT …` | `WithClause.ctes` 依输入顺序；`col_name_list = ["a","b"]` |
| `WITH RECURSIVE x AS (…) SELECT …` | `is_recursive = true`，并传播到每个 `CommonTableExpression.is_recursive` |
| `FROM (SELECT …) AS d` | `TableSource{source: ResultSetNode::Select(…), as_name:"d"}`（`TableSource.source` 改为 `Box<ResultSetNode>`，基表为 `ResultSetNode::TableName`） |
| `SELECT (SELECT 1)` | `Expr::SubqueryExpr(SubqueryExpr{query:Select, offset:7})` |
| `a IN (SELECT …)` / `NOT IN` | `PatternInExpr{list:[], sel:Some(SubqueryExpr), not}` |
| `[NOT] EXISTS (SELECT …)` | `Expr::ExistsSubqueryExpr{sel, not}`（`NOT EXISTS` 翻转 `not`，不包 `UnaryOperationExpr`） |
| `a = ANY|SOME|ALL (SELECT …)` | `Expr::CompareSubqueryExpr{op, l, r:SubqueryExpr, all}`（`SOME` 与 `ANY` 同 AST） |
| `WITH … UPDATE/DELETE` | `UpdateStmt.with` / `DeleteStmt.with` |
| `INSERT INTO t WITH … SELECT …` | 查询操作数 `ResultSetNode::Select` 携带 `with` |

`WithClause` / `CommonTableExpression` / `ExistsSubqueryExpr` /
`CompareSubqueryExpr` 为新增 TiDB 镜像节点；`PatternInExpr` 新增 `sel` 字段。
`SubqueryExpr` 上游的 `MultiRows`/`Exists` 标志未建模（行为由外层 Expr 变体
决定，canonical 输出不受影响）。

**canonical 拼写**：`WITH [RECURSIVE] name[(cols)] AS (query), … <stmt>`；
派生表恒 `(query) AS alias`（输入省略 `AS` 会规范化）；`IN`/`EXISTS`/
`ANY|SOME|ALL` 子查询恒带括号；`SOME` 规范化为 `ANY`；`(WITH … SELECT …)`
与 `WITH … (SELECT …)` 按 `WithBeforeBraces`/`IsInBraces` 区分。

**递归 CTE 边界**：本片只做**语法结构性**支持——记录 `is_recursive` 并重建
`RECURSIVE` 关键字，不校验递归体自引用、不展开/求值；递归语义留给执行/绑定层
（与 PG 侧“递归体显式拒绝”不同，此处选择结构接受并明确标注）。

**显式拒绝**：

| 形态 | 臂（yyn） | 消息 |
|---|---|---|
| 派生表缺别名（`FROM (SELECT …)`） | `TableFactor: SubSelect TableAsNameOpt`（1793） | `derived table without alias` |
| `( TableRefs )` 括号表引用 | `TableFactor: '(' TableRefs ')'`（1794） | `parenthesized table reference in FROM`（保留；派生表不需要该形态） |
| 多表 `WITH … DELETE … USING` | `DeleteFromStmt: WithClause DeleteWithUsingStmt`（537） | `WITH clause (CTE)`（底层多表 DELETE 本身未译） |
| `LATERAL` 派生表 | `TableFactor: "LATERAL" …`（2941–2942） | `LATERAL derived table` |

### 3.11 JOIN/DML 扩展片（2026-12-12 第十二片）

golden：`tests/my_join_using_upsert.rs`（11 例）。覆盖 JOIN 扩展与 DML 修饰：

| 输入 | AST 形状 |
|---|---|
| `t1 NATURAL [LEFT|RIGHT] [OUTER] JOIN t2` | `Join{natural_join:true, tp:CrossJoin|LeftJoin|RightJoin, on:None, using:[]}` |
| `t1 JOIN t2 USING (a, b)` | `Join{tp:CrossJoin, on:None, using:[ColumnName{a}, ColumnName{b}]}` |
| `t1 LEFT|RIGHT [OUTER] JOIN t2 USING (a)` | 同上 + 方向 |
| `t1 STRAIGHT_JOIN t2 [ON c] [USING (a)]` | `Join{straight_join:true, tp:CrossJoin}`；条件二选一 |
| `t1 FULL [OUTER] JOIN t2 ON c|USING (a)` | `Join{tp:FullJoin, on|using}`（adapt 扩展） |
| `REPLACE [INTO] t [(cols)] VALUES …|SELECT …` | `InsertStmt{is_replace:true}`（TiDB 语法无 `DEFAULT VALUES` 产生式，报 Syntax） |
| `INSERT … ON DUPLICATE KEY UPDATE a = 1, b = b + 1` | `InsertStmt.on_duplicate = [Assignment{…}, …]` |
| `INSERT IGNORE …` / `UPDATE IGNORE …` | `InsertStmt.ignore_err` / `UpdateStmt.ignore_err = true` |
| `UPDATE t SET … [WHERE] [ORDER BY …] [LIMIT n]` | `UpdateStmt{order:Some(OrderByClause), limit:Some(Limit{count, offset:None})}` |
| `DELETE FROM t [WHERE] [ORDER BY …] [LIMIT n]` | `DeleteStmt{order, limit}` 同上 |

实现要点：

- **FULL 词法判定**：TiDB v8.5 没有 FULL JOIN 产生式；`FULL` 是非保留字，
  `t1 FULL JOIN …` 在 LALR 下会先归约成裸表别名（与 `t1 full` 一致）。
  本片在词法器识别“前一个 token 能结束表引用/`ON` 表达式（标识符、`)`、
  数字/字符串/`TRUE`/`FALSE`/`NULL`）且随后紧跟 `[OUTER] JOIN`”，产出专用
  token `fullJoin "FULL_JOIN"`；语法末尾追加 2 条 `JoinTable` 产生式（保持既有
  yyn 不变），构造 `JoinType::FullJoin`。其余位置的 `FULL` 仍是 `full`
  （`AS full`、表名 `full`、`,` 后表名、反引号 `` `FULL` `` 均不受影响）。
  `%left … full natural fullJoin` 让 FULL JOIN 与其它连接同级、左结合。
- **USING**：上游 `Join.Using []*ast.ColumnName` 直译；`ColumnNameList` 已有
  动作可直接复用。Rust 字段名用裸标识符 `r#using`（`using` 是关键字）。
- **NATURAL/STRAIGHT_JOIN**：上游 `NaturalJoin`/`StraightJoin` 布尔直译；
  canonical 保留 `NATURAL`/`STRAIGHT_JOIN` 拼写（`OUTER` 仍省略）。
- **REPLACE**：`ReplaceIntoStmt` 动作复用 `InsertValues` 载荷，置
  `is_replace = true` 并包装单表 `TableRefsClause`（与 INSERT 同形）。
- **ON DUPLICATE KEY UPDATE**：`OnDuplicateKeyUpdate` 空臂返回 `Item::Empty`，
  非空臂返回 `AssignmentList` 的 `Item::Assignments`；`InsertIntoStmt` 写入
  `InsertStmt.on_duplicate`。canonical 追加在 VALUES/SELECT 之后。
- **IGNORE**：`IgnoreOptional: "IGNORE"` 改为返回 `Bool(true)`；INSERT/UPDATE
  写入 `ignore_err`，canonical 输出 `INSERT IGNORE` / `UPDATE IGNORE`。
  `DELETE IGNORE` 仍在 `DeleteWithoutUsingStmt` 动作内显式拒绝
  （§3.14 起改直译 `DeleteStmt.ignore_err`）。
- **UPDATE/DELETE ORDER BY+LIMIT**：`UpdateStmt`/`DeleteStmt` 补
  `order: Option<OrderByClause>`、`limit: Option<Limit>`；`LimitClause`
  非空臂直译（`LIMIT n` 单计数，`LIMIT offset, count` 不在该产生式内，报
  Syntax）。`ORDER BY` 复用 `ByItem`（整数位置改写）。
- **多表 DML**：仍显式拒绝（`multi-table UPDATE` / `multi-table DELETE`
  /`multi-table DELETE (USING)`），AST 的 `DeleteStmt.is_multi_table` 恒
  `false`；不新增 `Tables`/`BeforeFrom` 字段（§3.14 起两形态直译，
  `Tables`/`BeforeFrom`/`priority`/`quick`/`ignore_err` 已入 AST）。

**显式拒绝/负例**：`FULL JOIN` 缺 `ON`/`USING`、`NATURAL JOIN … ON`、
`USING ()`、`UPDATE/DELETE LIMIT 1, 2`、`REPLACE … ON DUPLICATE`、
`REPLACE … DEFAULT VALUES`（TiDB 无该产生式）均报 Syntax；多表
UPDATE/DELETE 与 `DELETE IGNORE` 为 Unsupported（span 见测试）。

### 3.12 窗口/关键字函数片（2026-12-12 第十三片）

golden：`tests/my_window_roundtrip.rs`（7 个测试函数、约 60 条断言）。覆盖：

| 输入 | AST 形状 |
|---|---|
| `ROW_NUMBER() OVER ()` | `WindowFuncExpr{name:"ROW_NUMBER", args:[], spec:WindowSpec{}}`；`spec.offset` = `)` 起点 |
| `RANK() OVER (PARTITION BY a ORDER BY b)` | `spec.partition_by = Some(PartitionByClause{items:[ByItem(a)], offset:PARTITION})`；`spec.order_by = Some(OrderByClause{items:[b], pos:ORDER})` |
| `SUM(a) OVER (PARTITION BY b ORDER BY c) FROM t` | 聚合窗口：`WindowFuncExpr{name:"sum", args:[a], distinct:false, spec}` |
| `SUM(DISTINCT a) OVER (PARTITION BY b)` | `WindowFuncExpr{distinct:true}`（聚合窗口的 DISTINCT） |
| `COUNT(*) OVER (ORDER BY a ROWS 1 PRECEDING)` | `WindowFuncExpr{name:"count", args:[ValueExpr(Int(1), `*`起点)], spec.frame}`；canonical 输出 `COUNT(*)` |
| `ROWS/RANGE/GROUPS <extent>` | `FrameClause{type_:Rows/Ranges/Groups, extent}` |
| `ROWS BETWEEN 1 PRECEDING AND CURRENT ROW` | `FrameExtent{start:Preceding(expr=1), end:CurrentRow}`；canonical 规范化为单边界 `ROWS 1 PRECEDING`（上游单边界形态的 End 同为 `CurrentRow`） |
| `RANGE BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING` | `start = {Preceding, unbounded:true}`、`end = {Following, expr=1}`；canonical 保留 `BETWEEN … AND …` |
| `CURRENT ROW` / `UNBOUNDED PRECEDING` / `UNBOUNDED FOLLOWING` | `FrameBound{type_:CurrentRow}` / `{Preceding, unbounded:true}` / `{Following, unbounded:true}` |
| `SUM(a) OVER w FROM t WINDOW w AS (PARTITION BY b ORDER BY c)` | 函数上 `WindowSpec{name:"w", only_alias:true}`；`SelectStmt.window_specs = [WindowSpec{name:"w", partition_by, order_by}]`；canonical 在 `HAVING` 后、`ORDER BY` 前输出 `WINDOW …` |
| `SUM(a) OVER (w ORDER BY c) …` | `WindowSpec{ref_name:"w", only_alias:false, order_by}`；canonical `OVER (w ORDER BY c)` |
| `COUNT(DISTINCT a)` / `SUM(DISTINCT a)` | `AggregateFuncExpr{distinct:true}` |
| `COUNT(ALL a)` / `SUM(ALL a)` | 与无修饰同构（`distinct:false`）；canonical 省略 `ALL` |
| `COUNT(*) FILTER (WHERE a > 0)` | `AggregateFuncExpr.filter = Some(cond)`（adapt 扩展字段） |
| `SUM(a) OVER (PARTITION BY b) FILTER (WHERE a > 0)` | `WindowFuncExpr.filter = Some(cond)`；语法顺序 `OVER` 在 `FILTER` 前（TiDB 无 FILTER 产生式） |
| `COALESCE(a, b, 1)` / `LEFT(a, 1)` / `RIGHT(a, 1)` | `FuncCallExpr{tp:Keyword, fn_name:"COALESCE"/"LEFT"/"RIGHT", args}` |
| `IFNULL(a, b)` / `NULLIF(a, b)` | 普通函数路径：`FuncCallExpr{tp:Generic, fn_name:"IFNULL"/"NULLIF"}`（不是关键字 token） |
| `MOD(a, b)` | 上游折成 `BinaryOperationExpr{op:Mod}`；canonical 输出 `a % b`（位置随拼写变化） |
| `a IS [NOT] TRUE` / `IS [NOT] FALSE` | `IsTruthExpr{expr, not, true_:1/0}` |
| `a IS [NOT] UNKNOWN` | 上游折叠为 `IsNullExpr{expr, not}`；canonical 输出 `a IS [NOT] NULL` |
| `LAG(a, 1, 0) IGNORE NULLS OVER (ORDER BY b)` | `WindowFuncExpr{args:[a,1,0], ignore_null:true}`；`RESPECT NULLS` 与缺省同值（canonical 省略） |
| `NTH_VALUE(a, 2) FROM LAST OVER (…)` | `WindowFuncExpr{args:[a,2], from_last:true}`；修饰顺序 `FROM LAST` 在 `IGNORE NULLS` 之前（镜像语法） |

**AST 镜像**：新增 TiDB 节点 `WindowFuncExpr`（`Name`/`Args`/`Distinct`/
`IgnoreNull`/`FromLast`/`Spec`）、`WindowSpec`（`Name`/`Ref`/`OnlyAlias`/
`PartitionBy`/`OrderBy`/`Frame`）、`PartitionByClause`、`FrameClause`、
`FrameExtent`、`FrameBound`（`Type`/`UnBounded`/`Expr`/`Unit`）、
`FrameType`（`Rows`/`Ranges`/`Groups`）、`FrameBoundType`（`Preceding`/
`CurrentRow`/`Following`）、`IsTruthExpr`（`Expr`/`Not`/`True`）。差异：
`WindowSpec.Ref` 展平为 `ref_name`（`ref` 是 Rust 关键字）；`WindowSpec`/
`PartitionByClause`/`FrameClause`/`FrameBound` 新增 `offset`；
`AggregateFuncExpr`/`WindowFuncExpr` 新增 adapt 扩展字段 `filter`
（TiDB 节点没有 FILTER）；`FrameBound.unit` 为 `Option<String>`（`INTERVAL`
边界显式拒绝，恒 `None`）。`SelectStmt` 新增 `window_specs: Vec<WindowSpec>`。
`Item` 新增 `WindowSpec`/`WindowSpecs`/`PartitionByClause`/`FrameClause`/
`FrameType`/`FrameExtent`/`FrameBound`；`Expr` 新增 `WindowFuncExpr`/
`IsTruthExpr`；`ast::expr_from_num_literal` 把 `NumLiteral` 三种载荷转
`ValueExpr`（帧边界）。

**canonical 拼写**：窗口函数名——聚合窗口统一大写（`SUM`，再解析仍得小写
`f`），具名窗口函数保留输入拼写且裸写（`ROW_NUMBER` 等是保留 token），
adapt 扩展的普通函数 `f(…) OVER …` 按标识符渲染；`COUNT(*)` 与 `COUNT(1)`
同构，窗口/普通聚合都输出 `COUNT(*)`；`OVER w` 纯别名不加括号，
`OVER ( … )` 依次输出 `ref`/`PARTITION BY`/`ORDER BY`/帧；帧单边界在
`end == CURRENT ROW` 时输出单边界（与 `BETWEEN … AND CURRENT ROW` AST 同构），
否则输出 `BETWEEN a AND b`；`WINDOW` 定义在 `HAVING` 后、`ORDER BY` 前；
`DISTINCT` 前缀按 AST 重建；`FILTER (WHERE …)` 追加在 `OVER` 之后；
`IS UNKNOWN` 规范化为 `IS NULL`；`MOD(a,b)` 规范化为 `a % b`。

**显式拒绝/语法边界**（不静默接受）：

| 形态 | 结果 |
|---|---|
| 普通函数 `f(…) FILTER (WHERE …)` | `Unsupported{function call FILTER clause}`（聚合 FILTER 已直译） |
| 关键字函数名不在 `COALESCE/LEFT/RIGHT` 白名单（如 `IF(...)`、`DATE(...)`） | `FunctionCallKeyword` 动作返回 `Expr::Empty` → `Unsupported{function call (keyword)}` |
| `GROUP_CONCAT(... ORDER BY ...)` | `Unsupported{aggregate function GROUP_CONCAT (ORDER BY inside aggregate)}`（不变） |
| `SELECT ROW_NUMBER()`（缺 `OVER`） | Syntax（`WindowFuncCall` 必须有窗口） |
| `SUM(a) OVER` / `OVER (PARTITION BY)` / 帧缺 `AND`/终点 | Syntax |
| `SUM(a) FILTER (…) OVER w`（标准序） | Syntax：TiDB 语法没有 FILTER 产生式；本片只在 `SumExpr` 后接 FILTER（`OVER` 已在其内部） |
| `ROWS/…` 单边界写 `n FOLLOWING` | Syntax（上游 `WindowFrameStart` 只有 PRECEDING/CURRENT ROW；`n FOLLOWING` 需 `BETWEEN`） |
| `WINDOW`/`ROWS`/`RANGE`/`GROUPS`/`RANK`/`ROW_NUMBER`/`LEAD`/`LAG` 等保留字裸写列名 | Syntax（反引号可用）；`UNBOUNDED`/`PRECEDING`/`FOLLOWING`/`CURRENT`/`UNKNOWN`/`RESPECT`/`NULLS`/`FIRST`/`LAST` 非保留字仍可裸写列名 |
| 窗口帧 `?` 参数 / `INTERVAL … PRECEDING|FOLLOWING` | 保留 `Unsupported`（`?` 与 INTERVAL 边界未词法化，先报 Syntax） |

### 3.13 DDL 类型片（2026-12-12 第十四片）

golden：`tests/my_ddl_types_roundtrip.rs`（9 个测试函数）。语料新增
`tests/corpus/my_compat.txt` 的 DDL 类型段；`my_compat.gaps` 中
`AUTO_INCREMENT`/`CHECK`/CTAS/`CREATE VIEW`/`ALTER … ADD PRIMARY KEY`/
`TINYINT`/`CAST … BINARY` 七个 gap 转 checked（29 → 36 个 gap 全部是
本片新增的显式拒绝负例 + 既有未支持族；checked 417 → 450）。

| 输入 | AST 形状 |
|---|---|
| `CREATE TABLE t (a INT AUTO_INCREMENT)` | `ColumnOption{tp:AutoIncrement, offset:AUTO_INCREMENT}` |
| `… (a INT(11))` | `FieldType{flen:11}`（`NumericType: IntegerType OptFieldLen FieldOpts`） |
| `… (a INT UNSIGNED)` / `… ZEROFILL` | `FieldType.unsigned` / `zerofill`；`ZEROFILL` 同时置 `unsigned`（上游 `FieldOpt`） |
| `… (a INT CHECK (a > 0))` | 列选项 `ColumnOption{tp:Check, expr, enforced:true, constraint_name}` |
| `… CONSTRAINT ck CHECK (…)` | `constraint_name:"ck"` |
| `… CHECK (…) NOT ENFORCED` | `enforced:false`（`EnforcedOrNot` / `EnforcedOrNotOrNotNullOpt` 0/1/2 编码照搬） |
| `… CHECK (…) NOT NULL` | 展开为 `[Check(enforced=true), NotNull]` 两项列选项 |
| `… (a INT, CHECK (a > 0))` | `constraints[0] = IndexDef{tp:Check, expr, enforced}`（表级） |
| `… (a INT, CONSTRAINT ck CHECK (…))` | `IndexDef.name:"ck"`（`Constraint` 外层补名） |
| `ALTER TABLE t ADD PRIMARY KEY (a)` | `AlterTableSpec{tp:AddConstraint, constraint:IndexDef{PrimaryKey, keys:[a]}}` |
| `CREATE VIEW v AS SELECT 1` | `Statement::CreateView(CreateViewStmt{or_replace:false, view_name, cols:[], select:ResultSetNode::Select, algorithm:Undefined, definer:None, security:Definer, check_option:None})` |
| `CREATE OR REPLACE VIEW v (a, b) AS SELECT 1, 2` | `or_replace:true`、`cols:["a","b"]` |
| `CREATE VIEW v AS (SELECT 1)` | `SubSelect` 臂置 `SelectStmt.is_in_braces = true` |
| `CREATE VIEW v AS SELECT 1 UNION SELECT 2` | `select:ResultSetNode::SetOpr` |
| `CREATE TABLE t (a INT) SELECT 1` | `CreateTableStmt.select = Some(ResultSetNode::Select)`（CTAS） |
| `CREATE TABLE t [AS] SELECT 1` | 同上；`AS` 不进入 AST（canonical 省略） |
| `CREATE TABLE t (a INT) (SELECT 1)` | `is_in_braces = true` |
| `CREATE TABLE t (a INT) ENGINE = InnoDB SELECT 1` | 选项在前、SELECT 在后（语法顺序） |
| `a TINYINT` / `SMALLINT` / `MEDIUMINT` / `INT` / `INTEGER` / `BIGINT` | `FieldTypeTp::Tiny`/`Short`/`Int24`/`Long`/`Long`/`Longlong` |
| `a DECIMAL[(p[,s])]` / `NUMERIC` / `FIXED` | `NewDecimal`（`FloatOpt` 的 flen/decimal） |
| `a FLOAT[(p[,s])]` / `DOUBLE` / `REAL` / `FLOAT4`/`FLOAT8` | `Float`/`Double`；`FLOAT(p)` 无小数位时 flen 归一 `-1`，`p>24` 改判 `Double` |
| `a BOOL` / `BOOLEAN` | `Tiny` + `flen:1` |
| `a CHAR[(n)]` / `VARCHAR(n)` / `TEXT[(n)]` | `String`/`Varchar`/`Blob`（`binary:false`） |
| `a BINARY[(n)]` / `VARBINARY(n)` / `BLOB`/`TINYBLOB`/`MEDIUMBLOB`/`LONGBLOB` | 同类型码 + `binary:true`（`mysql.BinaryFlag`） |
| `TINYTEXT`/`MEDIUMTEXT`/`LONGTEXT` | `TinyBlob`/`MediumBlob`/`LongBlob`（`binary:false`） |
| `a DATE` / `DATETIME[(fsp)]` / `TIMESTAMP[(fsp)]` / `TIME[(fsp)]` | `Date`/`Datetime`/`Timestamp`/`Duration`；`flen` 按上游宽度公式（19/10 + `1+fsp`），`decimal=fsp` |
| `CAST(a AS BINARY[(n)])` | `FieldType{tp:VarString/String, binary:true}`（CAST 默认 flen 补齐照旧） |
| `CAST(a AS CHAR[(n)])` | 既有 `VarString`/`String`（`binary:false`） |

**AST 镜像**：`FieldType` 新增 `binary: bool`（`mysql.BinaryFlag`，DDL 与
CAST 共用）；`FieldTypeTp` 新增 `Short`/`Int24`/`Float`/`Double`/`TinyBlob`/
`MediumBlob`/`LongBlob`；`ColumnOption` 新增 `constraint_name`/`enforced`，
`ColumnOptionType` 新增 `AutoIncrement`/`Check`；`IndexDef`（TiDB
`ast.Constraint`）新增 `expr`/`enforced`，`IndexDefType` 新增 `Check`；
`AlterTableSpec` 新增 `constraint: Option<IndexDef>`，`AlterTableType` 新增
`AddConstraint`；新增 `Statement::CreateView` + `CreateViewStmt`、
`ViewAlgorithm`/`ViewSecurity`/`ViewCheckOption`、`TypeOpt`；`Item` 新增
`TypeOpts`/`ResultSetNode`/`ViewAlgorithm`/`ViewSecurity`/`ViewCheckOption`。
`CreateViewStmt.select` 为 `Box<ResultSetNode>`（与 CTAS 同型）；上游
`Select ast.StmtNode` 在 `CreateViewSelectOpt` 里转成 `Select`/`SetOpr`。

**canonical 拼写**：类型别名归一（`INTEGER→INT`、`BOOLEAN→BOOL`、
`NUMERIC/FIXED→DECIMAL`、`REAL→DOUBLE`、`TINYINT(1)→BOOL`、
`FLOAT(p)→FLOAT/DOUBLE`）；整数保留显示宽度 `INT(11)`；`UNSIGNED`
`ZEROFILL` 显式输出（`ZEROFILL` 输入补 `UNSIGNED`）；`binary` 决定
`CHAR/BINARY`、`TEXT/BLOB`、`TINYTEXT/TINYBLOB` 等拼写；`CHECK` 输出
`[CONSTRAINT name] CHECK (expr) [NOT ENFORCED]`；`ALTER … ADD` 约束输出
索引名形态（`ADD PRIMARY KEY pk (…)`）或 `ADD CONSTRAINT c CHECK (…)`；
CTAS 不输出 `AS`，选项在 SELECT 前；`CREATE VIEW` 输出
`CREATE [OR REPLACE] VIEW name [(cols)] AS <select>`，默认
`ALGORITHM/DEFINER/SQL SECURITY` 不输出。

**已知 canonical 化/偏差**（canonical 输入才要求 AST 逐字段同构；别名/`AS`
省略等输入只要求 unparse 不动点，因为字节长度变化会移动后续节点 offset）：
`TINYINT(1)` 与 `BOOL` 同构（上游同为 `TypeTiny` + flen 1）；`FLOAT(p>24)`
改判 `DOUBLE`；`INT SIGNED` 的 `SIGNED` 不改变 AST；`BINARY`/`BLOB` 族依
`binary` 区分（上游靠 charset/BinaryFlag，本片不建 charset 字段）；
`CreateViewStmt` 不填上游 `SourceText`（同 `SelectField.Text` 偏差）。

**显式拒绝/语法边界**（不静默接受）：

| 形态 | 结果 |
|---|---|
| `ENUM(...)` / `SET(...)` / `JSON` / `BIT` / `YEAR` / `VECTOR(n)` | `Unsupported{<TYPE> type}`（词法器词法化后命中显式拒绝臂） |
| `CHAR … BINARY` / `CHAR … CHARACTER SET …` 等修饰 | `Unsupported{charset/binary type option}`（`OptBinary` 非空） |
| `CAST(a AS FLOAT/DOUBLE/REAL/JSON/YEAR)` | ~~`Unsupported{CAST target type (TYPE)}`~~ → 直译（§3.15）；`CAST(a AS VECTOR(n))` → `Unsupported{CAST target type (VECTOR)}`；`CAST(a AS BIT)` 为 Syntax（CastType 无该备选） |
| `CREATE TABLE … PARTITION BY …` | 保持 `Unsupported{partition definition}`；分区不静默 |
| `CREATE TABLE … LIKE` / CTAS 的 `IGNORE/REPLACE` 修饰 | 拒绝（`LIKE` 当前先报 Syntax；`DuplicateOpt` 显式拒绝） |
| `CREATE ALGORITHM/DEFINER/SQL SECURITY … VIEW`、`WITH … CHECK OPTION` | 关键词语法化未纳入 → Syntax（不静默接受）；对应规则的非空臂保留显式拒绝防线 |
| `AUTO_RANDOM`/`FOREIGN KEY`/`GENERATED`/`COMMENT`/`COLLATE`/`ON UPDATE`/`SERIAL` | 既有显式拒绝（不变） |

### 3.14 DML/查询杂项片（2026-12-13 第十五片）

golden：`tests/my_dml_misc_roundtrip.rs`（11 个测试函数）。语料新增
`tests/corpus/my_compat.txt` 的 DML/查询杂项段；`my_compat.gaps` 中多表
`DELETE`（两形态）/`DELETE IGNORE`/`SELECT 0x1f`/`SELECT 1 FROM DUAL`/
`SELECT 1 UNION TABLE t`/`SELECT (1, 2)`/`GROUP_CONCAT(a ORDER BY b)`/
`TABLE t`/`UPDATE t1, t2 SET …` 十个 gap 转 checked（36 → 26 个 gap；
checked 450 → 479，distinct 486 → 505）。

| 输入 | AST 形状 |
|---|---|
| `DELETE t1, t2 FROM t1 JOIN t2 ON … [WHERE …]` | `DeleteStmt{tables: Some(DeleteTableList{tables:[t1,t2]}), is_multi_table: true, before_from: true, table_refs: <join>}` |
| `DELETE FROM t1 USING t1 JOIN t2 ON … [WHERE …]` | 同上但 `before_from: false`（`FROM` 在表清单之前） |
| `DELETE [LOW_PRIORITY\|HIGH_PRIORITY\|DELAYED] [QUICK] [IGNORE] FROM t …` | `DeleteStmt{priority, quick, ignore_err}`（单表形态同载三修饰） |
| `DELETE … t1, db.t2 FROM …`（`t.*` 拼写） | `TableName` 载荷同 `t`（`OptWild` 上游不记录；canonical 省略 `.*`） |
| `UPDATE t1, t2 SET … [WHERE …]` / `UPDATE t1 JOIN t2 … SET …` | `UpdateStmt{table_refs: <join>}`（多表无 ORDER BY/LIMIT，与上游同形；连接形态的 TableRef 路径并入单表动作） |
| `INSERT [IGNORE] INTO t SET a = 1, b = 2` | `InsertStmt{setlist: true, columns: Some([a,b]), lists: [[1,2]]}`（`Columns` 是左值清单、`Lists` 恒单行——上游同形） |
| `REPLACE INTO t SET a = 1` | `is_replace: true` + 同上（同一 `InsertValues` 产生式） |
| `SELECT … FROM DUAL [WHERE …] [GROUP BY] [ORDER BY] [LIMIT]` | DUAL 不进 AST（上游 `From` 保持 `nil`），canonical 省略 `FROM DUAL` |
| `SELECT 0x1f` / `X'1f'` / `0x1_f` | `Value::Hex("1F")`（词法器规范化为大写数字串、去 `_`；canonical 统一输出 `0x…`；`X''` 空值特例输出 `X''`） |
| `SELECT (1, 2)` / `ROW(1, 2)` | `Expr::RowExpr{values: [1, 2]}`（≥2 项；两种拼写上游同节点，canonical 统一括号形态） |
| `SELECT (a, b) IN ((1, 2), (3, 4)) FROM t` | `PatternInExpr{list: [RowExpr, RowExpr]}` |
| `TABLE t [ORDER BY …] [LIMIT n]` | `SelectStmt{kind: Table, fields: [wild_card], from: <单表>}`；可与 `WITH` 前置、集合运算组合（`TABLE t UNION SELECT 1` 等） |
| `GROUP_CONCAT([DISTINCT] a, b [ORDER BY …] [SEPARATOR s])` | `AggregateFuncExpr{f: "group_concat", distinct, order: Some(<聚合内 ORDER BY>), args: […, <分隔符>]}`——分隔符作为**最后一个实参**追加（上游同形），缺省合成 `ValueExpr(Str(","), offset: 0)`；canonical 对缺省分隔符省略 `SEPARATOR`（再解析仍合成同一 AST） |

**canonical 拼写**：`DELETE` 修饰词按 `priority → QUICK → IGNORE` 顺序
输出（与语法顺序一致）；多表两种形态分别重建为 `DELETE … t1, t2 FROM …`
与 `DELETE … FROM t1, t2 USING …`；`INSERT … SET` 逐对 `col = expr`；
十六进制统一 `0x<大写数字串>`；行构造器统一 `(a, b)`；`TABLE` 语句保留
`TABLE` 关键字重建（改写成 `SELECT *` 会改变 `Kind`，破坏 AST 同构）。

**显式拒绝/语法边界**（不静默接受）：

| 形态 | 结果 |
|---|---|
| `INSERT LOW_PRIORITY` / `UPDATE HIGH_PRIORITY` / `REPLACE DELAYED` | `Unsupported{INSERT/UPDATE/REPLACE priority}`——`Priority` 三臂已直译为 `Item::Priority`，但目前只有 `DELETE` 消费（不静默丢修饰） |
| `GROUP_CONCAT(… ORDER BY …) OVER (…)` | `Unsupported{GROUP_CONCAT ... OVER}`（上游窗口路径会丢聚合内 `ORDER BY`，不静默） |
| `0b101` 位字面量 | `Unsupported{bit literal}`（词法器保留防线） |
| `X'1'`（奇数位）/ `X'zz'` | Syntax（词法错误：偶数位十六进制数字要求） |
| `DELETE t1 FROM t1, t2 ORDER BY …` / `… USING … LIMIT …` | Syntax（多表 DELETE 无 ORDER BY/LIMIT 产生式，与上游一致） |
| `UPDATE t1, t2 SET … LIMIT …` | Syntax（多表 UPDATE 的逗号形态无 ORDER BY/LIMIT） |
| `SELECT ROW(1)` | Syntax（行构造器至少两项；`(1)` 仍是普通括号表达式） |
| `TABLE t1, t2` | Syntax（`TABLE` 只接受单表名） |
| table optimizer hint（`DELETE/UPDATE` 多表动作内） | `Unsupported{table optimizer hint}`（不静默丢 hint） |


### 3.15 算术补全 + CAST 剩余目标片（2026-12-13 第十六片）

golden：`tests/my_arith_cast_roundtrip.rs`（13 个测试函数）。语料新增
`tests/corpus/my_compat.txt` 的算术补全段；`my_compat.gaps` 中三个 CAST
gap（`DOUBLE`/`FLOAT`/`JSON`）转 checked（26 → 28 个 gap：−3 旧 gap +
5 个新负例 gap——`CAST … VECTOR`、`DATE_ADD(…)`、`ADDDATE(a, 1)`、
`INTERVAL (expr) UNIT`、裸写 `interval` 列名；checked 479 → 520，
distinct 505 → 548）。

**位运算 / 移位 / DIV / MOD**（`Op` 新增 `Or`/`And`/`Xor`/`LeftShift`/
`RightShift`/`IntDiv`；offset 取左操作数起点，与既有算术一致）：

| 输入 | AST 形状 |
|---|---|
| `a & b` / `a \| b` / `a ^ b` | `BinaryOperationExpr{And/Or/Xor}` |
| `a << 2` / `a >> 2` | `BinaryOperationExpr{LeftShift/RightShift}` |
| `a DIV b` | `BinaryOperationExpr{IntDiv}`；canonical 输出 `DIV` |
| `a MOD b` / `MOD(a, b)` / `a % b` | 同一 `BinaryOperationExpr{Mod}`；canonical 统一 `%` |
| `a \| b & c` | `Or(a, And(b, c))`（`\|` 低于 `&`） |
| `a \| 1 = 2` | `Eq(Or(a, 1), 2)`（位运算低于比较） |
| `1 & 2 + 3` | `And(1, Plus(2, 3))`（`+` 高于 `&`） |
| `a ^ b * c` | `Mul(Xor(a, b), c)`（`^` 高于 `*`） |
| `a & b AND c` | `LogicAnd(And(a, b), c)` |
| `a << 2 >> 1` | `RightShift(LeftShift(a, 2), 1)`（同级左结合） |

**`||` / `&&`**：默认 sql_mode（无 `PIPES_AS_CONCAT`）下 `||` 是逻辑或——
上游 scanner 把 `||` 改判为 `pipesAsOr`，本片词法器恒产出该 token（`pipes`
永不产出，`SimpleExpr pipes SimpleExpr` 的 CONCAT 拒绝臂保留为防线且当前
不可达）；`a || b` 与 `a OR b` 同 AST（既有 `Expression logOr Expression`
直译臂），canonical 输出 `OR`；`&&` 词法化为 `andand`，与 `AND` 同值，
canonical 输出 `AND`。

**INTERVAL 日期算术**（`TimeUnit` 28 臂直译为 `Item::TimeUnit`，`SQL_TSI_*`
折叠为基础单位；新增 `Expr::TimeUnitExpr(TimeUnitExpr{unit})` 作为第三实参）：

| 输入 | AST 形状 |
|---|---|
| `d + INTERVAL 1 DAY` | `FuncCallExpr{tp:Generic, fn_name:"DATE_ADD", args:[d, 1, TimeUnitExpr{Day}], offset:7}`（offset = 表达式起点） |
| `d - INTERVAL '2' MONTH` | 同上 `fn_name:"DATE_SUB"` |
| `INTERVAL 1 DAY + d`（反序拼写） | 与 `d + INTERVAL 1 DAY` 同构（日期排首位，上游同款）；canonical 统一正序拼写 |
| `d + INTERVAL 1 + 2 HOUR` | 数量是完整 `Expression`：`Plus(1, 2)` 整体进 AST |
| `d + INTERVAL 1 SQL_TSI_YEAR` | `TimeUnit::Year`；canonical 输出 `YEAR` |
| `d + INTERVAL 1 YEAR_MONTH` | `TimeUnit::YearMonth`（复合单位原拼写） |
| `d + INTERVAL 1 DAY + 3` | `Plus(DATE_ADD(d,1,Day), 3)` |

canonical unparse：`<date> ± INTERVAL <amount> <UNIT>`——日期操作数按
`PREC_ADD` 渲染，数量**平铺不加括号**（数量是语法里的完整 `Expression`，
补括号会被 `INTERVAL(…)` 关键字函数路径截走、不可再解析；显式
`ParenthesesExpr` 自带括号）。

**CAST 剩余目标**（`FieldTypeTp` 新增 `Year`/`Json`；`DOUBLE`/`FLOAT`/
`JSON` 默认值进入 `default_flen_decimal_for_cast`）：

| 目标类型 | AST `FieldType` | canonical |
|---|---|---|
| `YEAR` | `Year`, flen/decimal `-1`（上游默认表无 `TypeYear`） | `YEAR` |
| `JSON` | `Json`, (4194304, 0)（CAST 主臂补齐） | `JSON` |
| `DOUBLE` | `Double`, (22, -1)（臂内写死，上游同款） | `DOUBLE` |
| `DOUBLE PRECISION`（adapt 增补臂） | 同 `DOUBLE` | `DOUBLE` |
| `FLOAT` | `Float`, (12, -1) | `FLOAT` |
| `FLOAT(p<25)` | `Float`, (12, -1)（精度不进 AST） | `FLOAT` |
| `FLOAT(p>=25)` | `Double`, (22, -1)（上游类型改判） | `DOUBLE` |
| `REAL` | `Double`, (22, -1)（默认 sql_mode，`REAL_AS_FLOAT` 未建模） | `DOUBLE` |

`CONVERT(a, REAL)` 与 `CAST` 同路（`CastConvertFunction`），canonical
输出 `CONVERT(a, DOUBLE)`。

**显式拒绝**（`yyerror` + `YYERROR`，不静默）：

| 形态 | 臂（yyn） | 消息 |
|---|---|---|
| `CAST(x AS VECTOR(n))` | `CastType: "VECTOR" …`（1653） | `CAST target type (VECTOR)`（TiDB 专有 `TypeTiDBVectorFloat32` 形状不可表示，任务口径保留拒绝） |
| `CAST(a AS FLOAT(54))` | `CastType: "FLOAT" FloatOpt`（1651）动作内 | `Syntax{Too-big precision 54 specified for 'CAST'. Maximum is 53.}`（span = FloatOpt；镜像上游 `ErrTooBigPrecision`，p≥54） |
| `DATE_ADD(a, INTERVAL 1 DAY)` / `DATE_SUB(…)` | `SimpleExpr: FunctionCallNonKeyword`（1428 区段） | `function call (non-keyword)`（`builtinDateAdd`/`builtinDateSub` token；上游会补 TimeUnit 第三实参，不静默当普通函数） |
| `ADDDATE(a, 1)` / `SUBDATE(a, 1)` | 同上 | `function call (non-keyword)`（`addDate`/`subDate` NotKeywordToken） |
| `d + INTERVAL (1 + 2) HOUR`（括号化数量） | `SimpleExpr: FunctionCallKeyword`（1427） | `function call (keyword)`（`INTERVAL` 在 `FunctionNameConflict` 名单，`INTERVAL(…)` 关键字函数路径移进胜出；TiDB 同形） |
| `INTERVAL`/复合单位裸写作列名 | 词法（保留字） | Syntax（反引号可用；`DAY`/`SECOND` 等简单单位非保留字，仍可裸写） |

### 3.16 聚合/窗口剩余 + JOIN 剩余片（2026-12-13 第十七片）

golden：`tests/my_agg_join_rest_roundtrip.rs`（10 个测试函数）。语料新增
`tests/corpus/my_compat.txt` 的聚合/帧/派生表段；`my_compat.gaps` 中两个
无别名派生表 gap 转 checked（28 → 35 个 gap：−2 旧 gap + 9 个新负例 gap
——`FROM f(a)`、`LATERAL` 两形态、`BIT_AND(DISTINCT …)`、`STDDEV_POP(a, b)`
、单边界 `FOLLOWING`、`BETWEEN` 缺 `AND`、帧 `?`、`GROUP_CONCAT … OVER`；
checked 520 → 544，distinct 548 → 579）。

**聚合剩余**（`AggregateFuncExpr` / 窗口形态 `WindowFuncExpr`；名称用
TiDB canonical 小写——与 `ast.AggFunc*` 常量及既有 `SUM`/`COUNT` 臂同名
约定一致，canonical unparse 恒大写关键字；canonical 输出 upper-case，再
解析仍得小写 `f`）：

| 输入 | AST 形状 |
|---|---|
| `BIT_AND(a)` / `BIT_OR(a)` / `BIT_XOR(a)` | `AggregateFuncExpr{f:"bit_and"/"bit_or"/"bit_xor", distinct:false}`（位聚合无 `DISTINCT` 修饰备选，语法无该产生式） |
| `BIT_AND(ALL a)` | 与无修饰同构（`ALL` 不进 AST，goyacc 零值）；canonical 去掉 `ALL` |
| `BIT_AND(a) OVER (ORDER BY b)` | `WindowFuncExpr{name:"bit_and", distinct:false, spec}`（上游 `SumExpr` 的窗口分支同款，位聚合也不写 `Distinct`） |
| `STDDEV_POP([DISTINCT] a)` | `AggregateFuncExpr{f:"stddev_pop"}`（上游动作显式写 `ast.AggFuncStddevPop`） |
| `STDDEV_SAMP([DISTINCT] a)` | `f:"stddev_samp"`（上游 `$1`；本片按 `ast.AggFuncStddevSamp` 常量写值） |
| `VAR_POP([DISTINCT] a)` / `VAR_SAMP([DISTINCT] a)` | `f:"var_pop"`/`"var_samp"`（`var_pop` 上游显式 `ast.AggFuncVarPop`） |
| `STDDEV_POP(DISTINCT a) OVER w` | `WindowFuncExpr{distinct:true}` |

`STDDEV(a)` / `VARIANCE(a)` / `STD(a)` **不走聚合**：上游 parser.y 的
`SumExpr` 族只有 `builtinStddevPop/StddevSamp/VarPop/VarSamp` 四个臂
（grep 证明 `variance`/`stddev` token 除声明外零使用），普通拼写经
`FunctionNameConflict` 走关键字函数路径（上游 `Tp=Keyword`）。本片词法器
不词法化这三个词，`STDDEV(a)` 落进普通函数 `FunctionCallGeneric`
（`FuncCallExpr{tp:Generic, fn_name:"STDDEV"}`，保留原文拼写）——与本片
"未词法化关键字名走普通函数" 的既有边界一致，不私自扩成聚合。裸
`bit_and`/`stddev_pop` 等仍是标识符（上游 UnReservedKeyword 同名 token 经
`Identifier` 等价）；仅紧跟 `(` 时词法化为 `builtin*` token（与 `COUNT`
同款，不跳过空白）。

**窗口帧 `INTERVAL` 边界**（`WindowFrameStart` 1751 / `WindowFrameBound`
1758 两臂直译）：`ROWS|RANGE|GROUPS INTERVAL <expr> <unit> PRECEDING` 与
`… BETWEEN INTERVAL n <u1> PRECEDING AND INTERVAL m <u2> FOLLOWING`。
AST = `FrameBound{type_, expr, unit: Option<TimeUnit>}`（`unit` 自
`Option<String>` 改为 `TimeUnit` 枚举——`TimeUnit` 规则 = `TimestampUnit`
（简单单位 + `YEAR` + `SQL_TSI_*` 8 词）+ 11 复合单位，与日期算术同一
非终结符，`SQL_TSI_YEAR` → `Year` 折叠、canonical 输出 `YEAR`）。数量是
完整 `Expression`（`INTERVAL 1 + 2 HOUR` 整体进 AST），canonical 平铺
不加括号（与日期算术同口径）。**单边界帧不接受 `FOLLOWING`**：
`WindowFrameExtent` 只有 `WindowFrameStart`（PRECEDING/CURRENT ROW）与
`WindowFrameBetween` 两备选，`ROWS n FOLLOWING` 报 Syntax（上游同形，
`FOLLOWING` 需 `BETWEEN`）。

**JOIN 剩余**：

| 形态 | 结果 |
|---|---|
| 无别名派生表 `FROM (SELECT …)` | **由拒绝转直译**：上游 `TableAsNameOpt` 可选（缺别名时 `AsName` 为空 `model.CIStr`，语义/计划层才补名），AST `as_name=""`，canonical 保持无别名形态（再解析同构）。JOIN/逗号清单/集合运算派生表内同样成立 |
| `LATERAL (SELECT …) d` | 保持显式拒绝 `LATERAL derived table`（上游 parser.y **全文无 LATERAL**——含 hint 语法，grep 零命中；上游直接语法错误，拒绝消息是该边界的精确描述） |
| 表函数 `FROM f()` / `FROM f(a)` | 保持显式拒绝 `table function in FROM`（TiDB v8.5 无 `TableFunc`/`JSON_TABLE` 产生式） |
| 普通函数 `f(…) FILTER (WHERE …)` | 保持显式拒绝 `function call FILTER clause`（上游无 FILTER 产生式；聚合 FILTER 是 adapt 扩展） |
| `GROUP_CONCAT(… ORDER BY …) OVER (…)` | 保持显式拒绝 `GROUP_CONCAT ... OVER`（上游窗口路径丢聚合内 ORDER BY） |

canonical unparse：聚合名大写（`BIT_AND`/`STDDEV_POP`/`VAR_SAMP`…，窗口
渲染同表）；帧边界 `unit` 非空时输出 `INTERVAL <amount> <UNIT>
PRECEDING/FOLLOWING`；无别名派生表省略 `AS`；上下文关键字聚合名
（`BIT_AND/BIT_OR/BIT_XOR/STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP`）加入
unparse 的 `KEYWORDS` 反引号集合（标识符位置 canonical 反引号化，同
`COUNT` 约定）。

**显式拒绝/语法边界**（不静默接受）：

| 形态 | 结果 |
|---|---|
| `BIT_AND(DISTINCT a)` | Syntax（位聚合无 DISTINCT 备选；span = `DISTINCT`） |
| `BIT_AND(a, b)` / `STDDEV_POP(a, b)` | Syntax（单实参产生式；span = 超出的 `,`） |
| `ROWS 1 FOLLOWING`（单边界 FOLLOWING） | Syntax（span = `FOLLOWING`；`WindowFrameStart` 无 FOLLOWING 备选，上游同形） |
| `ROWS BETWEEN INTERVAL 1 DAY PRECEDING`（缺 `AND`） | Syntax（span = `)`） |
| `ROWS ? PRECEDING` / 帧内 `?` | Syntax（`?` 未词法化，`unexpected character "?"`；`WindowFrameStart/Bound` 的 paramMarker 拒绝臂留作防线） |
| `ROWS INTERVAL DAY PRECEDING`（数量缺失） | Syntax（`DAY` 被当列名 `Expression`，span = `PRECEDING`） |
| `JSON_ARRAYAGG`/`JSON_OBJECTAGG`/`APPROX_COUNT_DISTINCT`/`APPROX_PERCENTILE` | 仍为 `TODO(adapt)` 桩（本片范围外；未词法化，`JSON_ARRAYAGG(…)` 先落普通函数路径） |

### 3.18 DDL 余项转正片（2026-12-14 第十九片）

> 执行说明：本片由子 agent 实施，因平台用量上限中断于收尾阶段；动作与测试
> 完成且全量门禁绿，以下统计为 orchestrator 实测（`grep`/`sha256sum`/语料
> 计数），逐臂分类账未留档——以 §6.1 口径与测试为准。

**AST 扩展**（`src/dialect/my/ast.rs`）：
`PartitionOptions{method, num?, definitions, offset}`、
`PartitionMethod{tp: PartitionType(Range|List|Hash|Key), linear, expr?,
column_names, key_algorithm?, num?}`、`PartitionDefinition{name, clause:
PartitionDefinitionClause(HashKey|RangeCont|ListCont|Single), options,
offset}`、`ReferenceDef`/`MatchType(Full|Simple)`/`ReferOption`
（FK 的 `ON DELETE|UPDATE` 动作族）、`ColumnDef`/`ColumnOption` 的
生成列 `stored: bool` 与列级 `refer: Option<ReferenceDef>`；
`Constraint` 表级 FK 走 `refer` 同构。

**支持面**（20 个测试函数，`tests/my_ddl_rest_roundtrip.rs`）：
- 外键：表级 `CONSTRAINT … FOREIGN KEY (cols) REFERENCES tbl (cols)
  [MATCH FULL|SIMPLE] [ON DELETE|UPDATE NO ACTION|RESTRICT|CASCADE|
  SET NULL|SET DEFAULT]`、列级 `REFERENCES`、`ALTER TABLE ADD|DROP
  FOREIGN KEY`。
- 生成列：`col type [GENERATED ALWAYS] AS (expr) [VIRTUAL|STORED]`
  （`stored` 布尔镜像）。
- 表选项族：`AUTO_INCREMENT=n`、`COMMENT='…'`、`AVG_ROW_LENGTH`/
  `MAX_ROWS`/`MIN_ROWS`/`KEY_BLOCK_SIZE`、存储形态
  `COMPRESSED|DYNAMIC|FIXED|COMPACT`、`CHAR BINARY` 短形态；
  `ALTER TABLE tbl <表选项…>` 同路。列 `COMMENT '…'`。
- 函数索引：`CREATE INDEX i ON t ((expr))`（`IndexPartSpecification.expr`）。
- 分区：定义族 `PARTITION BY {HASH|KEY [ALGORITHM=n]|RANGE|LIST} (…)
  [PARTITIONS n]`（`RANGE/LIST` 含 `LESS THAN (…|MAXVALUE)` 值列）+
  管理族 `ADD|DROP|TRUNCATE|EXCHANGE PARTITION …`（`AlterTableSpec` 相应
  tp 镜像）；`REORGANIZE/REMOVE PARTITIONING/IMPORT|DISCARD TABLESPACE`
  等剩余形态显式拒绝。
- `SET NAMES 'cs' [COLLATE 'col'|DEFAULT]`、`SET CHARACTER SET x`
  （canonical 归一 `SET CHARSET 'x'`）、`SET NAMES DEFAULT`、混合
  `SET NAMES 'utf8mb4', @a = 1`；`CONVERT TO CHARACTER SET …`（ALTER）。
- `CREATE TABLE … (LIKE tbl)`、`DROP INDEX` 等十八片已交付项的负例迁移。

**实测统计**：生成物 **64,601 行**，sha256
`bc96e3ecb953d1d7b5436c57432bd4094267b1178270b0f1e0fbfae323391cb6`（两次
生成一致，`scripts/regen.sh --check my` 字节一致）；动作臂 **1,992**
（+3 新产生式）；`TODO(adapt)` **1,238 → 1,083**（155 桩转直译）；
`yyerror(` 682 → **574**。语料 639 → **667** 条（checked **636** + gaps
**31**，UPDATE_GAPS=1 重生成）。门禁：`ulimit -v 16777216;
CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-fail-fast` = 64 个
result 行全绿（orchestrator 实测）。

**保留拒绝**（测试 `kept_rejections_with_spans`/`kept_syntax_errors` 锁定
span）：`FORCE AUTO_INCREMENT`（TiDB 专有）、`AUTO_ID_CACHE`/
`SHARD_ROW_ID_BITS`/`TTL`（TiDB 专有表选项；TTL/CONNECTION 未词法化 →
Syntax，TableOption 拒绝臂为防线）、`ALTER TABLE … PARTITION BY`
（重分区）、`REORGANIZE/REMOVE PARTITIONING`、`IMPORT|DISCARD
TABLESPACE`、`CREATE DEFINER = … VIEW`、引号变量名、`@a := b`、
`DEFAULT(col)`（同十八片口径）。

### 3.17 DDL 剩余 + 变量/参数片（2026-12-13 第十八片）

golden：`tests/my_dml_ddl_rest_roundtrip.rs`（22 个测试函数）。语料新增
`tests/corpus/my_compat.txt` 的“DDL 剩余 + 变量/参数”段；gap 快照更新后
35 → 33 个 gap（`CREATE ALGORITHM = MERGE VIEW` 与帧 `?` 两条转 checked，
checked 544 → 606，distinct 579 → 639）。

**DML 剩余转正**（既有纯拒绝臂 → 直译）：

| 形态 | AST 形状 | canonical |
|---|---|---|
| `INSERT/REPLACE [LOW_PRIORITY\|HIGH_PRIORITY\|DELAYED] …` | `InsertStmt.priority`（上游 `Priority mysql.PriorityEnum` 同位写入） | 关键字紧随 `INSERT/REPLACE`、在 `IGNORE` 之前 |
| `UPDATE [priority] [IGNORE] …` | `UpdateStmt.priority` | `UPDATE <priority> <IGNORE> tbl` |
| `… tbl PARTITION (p0, p1)`（INSERT/REPLACE） | `InsertStmt.partition_names`（上游动作写 `InsertStmt.PartitionNames`） | 表名之后、VALUES/SELECT 之前 |
| `… FROM t PARTITION (p0)`（SELECT/DELETE/UPDATE） | `TableName.partition_names`（上游 `TableFactor`/`DELETE` 动作写 `tn.PartitionNames`） | 表名之后 `PARTITION (…)` |
| `VALUES (DEFAULT)` / `INSERT … SET col = DEFAULT` / `SET @@x = DEFAULT` | `Expr::DefaultExpr{name:None}`（上游 `ast.DefaultExpr{}`） | 恒 `DEFAULT` |

**DDL 剩余**：

| 形态 | AST 形状 |
|---|---|
| `ALTER TABLE … ADD/MODIFY/CHANGE … [FIRST\|AFTER col]` | `AlterTableSpec{tp: AddColumns/ModifyColumn/ChangeColumn, position: Option<ColumnPosition>}`（`ColumnPosition{tp, relative_column}` 新节点；第十六片前 ADD 的位置拒绝一并转正） |
| `DROP [COLUMN\|PRIMARY KEY\|INDEX\|KEY\|FOREIGN KEY\|CHECK\|CONSTRAINT] …` | `AlterTableSpec{tp: DropColumn/DropPrimaryKey/DropIndex/DropForeignKey/DropCheck, name}`；`KEY`/`CONSTRAINT` 拼写同一节点（canonical 归一 `DROP INDEX`/`DROP CHECK`） |
| `RENAME [COLUMN a TO b\|TO tbl\|= tbl\|AS tbl\|INDEX a TO b]` | `AlterTableSpec{tp: RenameColumn/RenameTable/RenameIndex, new_column_name/new_table/name}`；`RENAME [=\|AS]` 归一 `RENAME TO`、`RENAME KEY` 归一 `RENAME INDEX` |
| `ALTER [COLUMN] col SET DEFAULT <signed-literal\|(expr)>` / `DROP DEFAULT` | `AlterTableSpec{tp: AlterColumn, new_columns: [ColumnDef{name, options: [DefaultValue?]}]}`；上游把默认值包成单列 `ColumnDef`（无类型形态 `Tp` 为零值）。括号形态的显式括号按本片惯例承载为 `ParenthesesExpr`（canonical 重建 `SET DEFAULT (…)`） |
| `CREATE TABLE [IF NOT EXISTS] tbl [\|(] LIKE src[)]` | `CreateTableStmt{refer_table: Option<TableName>}`（上游 `ReferTable`）；括号形态 canonical 去括号 |
| `CREATE [UNIQUE] INDEX … USING BTREE\|HASH …` | `CreateIndexStmt.index_type`（`model.IndexType` 镜像：`IndexTypeOpt` 与 `IndexOption: IndexType` 两个入口在上游写同一 `IndexOption.Tp`；canonical 恒输出 `ON` 之前的 `USING`） |
| `DROP INDEX [IF EXISTS] name ON tbl` | `Statement::DropIndex(DropIndexStmt)`（新语句族；`LockAlg`/`HYPO` 变体仍拒绝） |
| `CREATE … [ALGORITHM = UNDEFINED\|MERGE\|TEMPTABLE] [SQL SECURITY DEFINER\|INVOKER] VIEW …` | `CreateViewStmt.algorithm/security`（字段早已可表达；缺省值 canonical 不输出）。`DEFINER`（`auth.UserIdentity`）判断成本后保持显式拒绝（`VIEW DEFINER`），canonical 对非 `None` 的手工构造输出 unsupported 标记 |

**变量/参数**：

| 形态 | AST 形状 | canonical |
|---|---|---|
| `@var` | `Expr::VariableExpr{is_system:false}`（名字保留词法原文，仅去 `@`——上游不做 Lower） | `@name`（名字按标识符反引号化） |
| `@@[global.\|session.\|local.]var` | `Expr::VariableExpr{is_system:true, is_global, explicit_scope}`（名字按上游动作 `strings.ToLower` 归一小写并剥前缀；`@@local.` 与 `@@session.` 同一节点） | `@@global.x` / `@@session.x` / 裸 `@@x`（按 `explicit_scope` 区分） |
| `?` | `Expr::ParamMarkerExpr{offset}`（上游 `ast.NewParamMarkerExpr(offset)`：`Offset` 既是节点字段也是记录的 token 偏移） | 恒 `?`（无参数名） |
| `SET @a = 1` / `SET @a := 2` | `Statement::Set(SetStmt{variables})`（`ast.SetStmt` 子集；`EqOrAssignmentEq` 两拼写同一节点，canonical 归一 `=`） | `SET @a = 1` |
| `SET [GLOBAL\|SESSION\|LOCAL] name = expr` / `SET @@… = expr` | `VariableAssignment{is_system:true, is_global}`（作用域不进 AST，上游同形） | `GLOBAL name = …`（is_global）或裸 `name = …` |
| `SET x = ON` / `SET x = BINARY` | `ValueExpr{Str("ON"/"BINARY")}`（上游 `NewValueExpr` 字符串） | `'ON'`/`'BINARY'` 字符串拼写 |

`?` 的其他直译臂（同一 `NewParamMarkerExpr` 模式）：窗口帧
`ROWS ? PRECEDING/FOLLOWING`（`FrameBound.expr`，第十七片的两个拒绝臂转
正）、`LIMIT ?` / `LIMIT ?, ?`（`Limit.count/offset`）、
`LEAD/LAG(a, ?[, default])`（`args[1]`）。

**词法器**（§7 同步）：`?`（`paramMarker`）、`@name`/`@@[a.b]`（
`singleAtIdentifier`/`doubleAtIdentifier`——`@@` 点链整词一个 token，语法
动作剥前缀）、`:=`（`assignmentEq`）、视图修饰 `ALGORITHM/MERGE/TEMPTABLE/
UNDEFINED/DEFINER/INVOKER/SECURITY/SQL`、`SET` 作用域 `GLOBAL/LOCAL/
SESSION`、ALTER 族 `MODIFY/CHANGE/RENAME`、`TEMPORARY`、`NAMES`（`SET
NAMES` 拒绝臂可达所需）、`TO`（保留字，RENAME 族）、`AFTER`
（`ColumnPosition`）。

**保持精确拒绝**（不静默）：

| 形态 | 结果 |
|---|---|
| `/*+ … */` optimizer hint | **本片起词法层显式 Unsupported**（此前按普通注释静默跳过——无 hint 词法通道/AST 节点，静默吞掉会丢语义；span 覆盖整个注释）。`/*! … */` 可执行注释仍按普通注释跳过（既有偏差） |
| `SET NAMES …` / `SET CHARACTER SET …` | `SET NAMES` / `SET CHARACTER SET / SET CHARSET`（上游 `ast.SetNames`/`SetCharset` 特殊名不进本片 AST；词法化 `NAMES` 后拒绝臂可达） |
| `SET PASSWORD` / `SET [GLOBAL\|SESSION\|] TRANSACTION` / `SET RESOURCE GROUP` | 各自精确拒绝（`SetStmt` 其余 8 臂由桩转拒绝） |
| `CREATE DEFINER = … VIEW` | `VIEW DEFINER`（引号 user@host 形态 `@'…'` 先被词法层引号变量名拒绝拦截） |
| 引号变量名 `@'a b'` / `` @`a` `` / `@@"a"` | 词法层 Unsupported（上游词法支持——`DEFINER = 'root'@'localhost'` 场景；本片不镜像 quoting 语义，span 覆盖完整名字） |
| `USING RTREE` / `HYPO` 索引类型 | Syntax（未词法化；`IndexTypeName` RTREE/HYPO 臂由桩转拒绝防线）/ `DROP HYPO INDEX` 同理 |
| `@a := b`（表达式内赋值）与比较赋值 | 仍显式拒绝（`VariableExpr.Value` 载荷形态不进本片 AST） |
| `DEFAULT(col)` | 仍显式拒绝（`DefaultExpr.name` 载荷形态不进本片 AST） |

**canonical 归一要点**：同一上游节点的多拼写按一种形态重建——
`RENAME AS/= → RENAME TO`、`RENAME KEY → RENAME INDEX`、`DROP KEY →
DROP INDEX`、`DROP CONSTRAINT → DROP CHECK`、`MODIFY/CHANGE 无 COLUMN →
带 COLUMN`、`LIKE (tbl) → LIKE tbl`、`IndexOption` 位置的 `USING` → `ON`
之前、`SET @@global.x → SET GLOBAL x`、`@@local.x → @@session.x`、
`SET @a := v → SET @a = v`、`MODIFY/CHANGE/ADD` 的 `ColumnKeywordOpt`
恒输出。`ALTER TABLE … RENAME COLUMN a TO b` 的列名走
`ColumnName`（与上游 `NewCIStr` 展平一致）。

### 3.19 MySQL 对齐校准片（2026-12-15 第三十七片）

**MySQL 26.10.0 oracle 对齐基建**（与 PG 对齐机制同构；本仓只管 SQL 解析）：

- `scripts/mysql-oracle.sh`：起一次性 `mysql:latest`（实测 MySQL 26.10.0
  Community Server）容器，把 `tests/corpus/my_compat.txt` 667 条逐条执行
  `BEGIN; sql; ROLLBACK;` 分类；`syntax-error` = 错误码 1064/1065/1149，
  `?` 语句先尝试文本协议（文本协议对 `?` 报 1064），回退 SQL 级
  `PREPARE … FROM` 复核——PREPARE 接受即 `prepare-valid`；其他 ERROR 码
  （1146/1054/1426 等）为 `exec-error`（语法有效）；成功为 `ok`。快照
  `tests/corpus/my_oracle.json` 已提交：667 条 = ok 154 · exec-error 475 ·
  syntax-error 35 · prepare-valid 3。
- `scripts/mysql-probe.sh "SQL1" …`：同口径临时容器探针（批量参数；用于本片
  逐族定界）。
- `tests/my_oracle_align.rs`：规则同 PG align——本仓接受 + MySQL syntax-error
  = **硬错位**失败；双拒绝通过，MySQL 通用 1064 模板计 `generic` 豁免，
  其余消息须被本仓 message 包含（不匹配失败）；MySQL 语法有效 + 本仓拒绝
  = 缺口统计。
- 终态统计：**total=667，双接受=607，双拒绝=35 [generic=35 exact=0
  mismatch=0]，prepare-valid=3（本仓接受 3 / 缺口 0），本仓缺口=22，
  硬错位=0**。缺口 22 = 片前既有 20 + 本片收紧 FULL JOIN 的 2 条
  （`t1 FULL JOIN t2 ON …` / `… USING`：MySQL 仅因 `FULL` 作裸表别名而
  syntax 接受，本仓按 MySQL 无 FULL JOIN 语法统一拒）。

**本片语法/AST/词法改动**（目标：把 24 条 hard 错位——本仓接受而 MySQL
26.10 报 1064——全部转拒；不改写既有接受面的 canonical）：

| 族 | MySQL 26.10 探针边界 | 本片实现（`parser_adapt.y` / `lexer.rs`） |
|---|---|---|
| CAST/CONVERT 目标（6 hard） | CAST/CONVERT 共用目标集：`BINARY[(n)]`、`CHAR[(n)] [BINARY\|CHARACTER SET …]`、`NCHAR[(n)]`（`NATIONAL CHAR[(ACTER)]` 同）、`DECIMAL[(p[,s])]`、`SIGNED/UNSIGNED [INTEGER]`、`DATE`、`TIME[(fsp)]`、`DATETIME[(fsp)]`、`DOUBLE [PRECISION]`、`FLOAT[(p)]`、`REAL`、`JSON`、`YEAR` 接受；**`VARCHAR[(n)]` / `TEXT[(n)]` / `TIMESTAMP[(fsp)]` 拒绝（1064）**，`FLOAT(p,s)` 拒绝（1064），`FLOAT(54)` 为 1426（语法有效，执行层）；`VECTOR(3)` 拒绝 | `CastType` 的 `VARCHAR`/`TEXT`/`TIMESTAMP` 三臂由原 adapt 直译改为显式 Syntax 拒绝（span = 目标关键字，CAST/CONVERT 同路）；`FLOAT` 改用 `OptFieldLen`（不再接 `FloatOpt` 的 `(p,s)` 臂）；新增 `NChar OptFieldLen` 目标臂（同 CHAR AST，canonical 归一 `CHAR[(n)]`），词法器新增 `NCHAR`/`NATIONAL` 到 `ncharType_`/`national_`（仍在 `UnReservedKeyword`，裸写列名仍可用）；`CHAR OptFieldLen OptBinary` 接受 `BINARY` 修饰（`binary` 标志，canonical 归一 `BINARY[(n)]`），`CHAR … CHARACTER SET` 仍显式 Unsupported（FieldType 无 charset 载荷，既有缺口）；`VECTOR` 保持 Unsupported |
| GROUP BY 方向（2 hard） | `GROUP BY a ASC/DESC` 1064；`GROUP BY a NULLS FIRST` 1064；`GROUP BY a WITH ROLLUP` 接受 | 新增 `GroupByList`/`GroupByItem`（复用 `ByItem::new` 位置改写），`GroupByItem: Expression Order` 显式 Syntax 拒绝（span = `ASC`/`DESC`）；`ByList` 仅留给 ORDER BY |
| FULL JOIN（1 hard） | MySQL 无 `FULL [OUTER] JOIN`（1064）；`t1 FULL JOIN t2 …` 仅因 `FULL` 是裸表别名而偶然可解析为普通 JOIN（真表 probe 报 `Unknown column 't1.a'`），`t1 JOIN t2 ON … FULL JOIN t3` 与 `FULL OUTER` 均 1064；`MATCH FULL`、`FULLTEXT`、`SELECT full`/`AS full` 仍可用 | `JoinTable` 的 fullJoin ON/USING 两臂保留 token 但改成显式 Syntax 拒绝（span = `FULL` token）；`FULL` 其它位置别名/表名路径不变；`MATCH FULL`/`FULLTEXT` 不受影响 |
| 集合运算非尾 ORDER BY/LIMIT（1 hard） | `SELECT 1 ORDER BY 1 UNION SELECT 2 [LIMIT 1]`、`SELECT 1 LIMIT 1 UNION …`、`SELECT 1 UNION SELECT 2 LIMIT 1 UNION SELECT 3` 均 1064；尾 `… UNION SELECT 2 ORDER BY 1 LIMIT 1`、括号 `(SELECT 1 ORDER BY 1) UNION SELECT 2`、`SELECT 1 UNION (SELECT 2 ORDER BY 1)` 接受 | `SetOprClause: SelectStmt` 动作检查 `order_by`/`limit` 非空即 Syntax 拒绝（span = 该操作数）；尾操作数仍经 `SetOprStmt*` 上提；SubSelect 括号路径不变 |
| IF [NOT] EXISTS（6 hard） | 拒绝（1064）：CREATE INDEX IF NOT EXISTS、ALTER TABLE ADD/DROP/MODIFY/CHANGE COLUMN IF [NOT] EXISTS、ALTER TABLE DROP INDEX/KEY IF EXISTS、DROP INDEX … IF EXISTS、索引定义 `INDEX/UNIQUE/KEY/FOREIGN KEY IF NOT EXISTS`、ADD/DROP PARTITION IF [NOT] EXISTS。接受（保持）：CREATE TABLE IF NOT EXISTS、CREATE TABLE IF NOT EXISTS … LIKE、DROP TABLE IF EXISTS、DROP VIEW IF EXISTS（以及 MySQL 角度接受的 CREATE/DROP DATABASE/USER/ROLE/PROCEDURE 等既有缺口不在本片扩面） | 12 处动作校验：`v_if_not_exists` / `v_if_exists` 为 true 即 yyerror Syntax（span = `IF [NOT] EXISTS` 完整短语），覆盖 ADD/DROP/MODIFY/CHANGE COLUMN、ALTER DROP INDEX、CREATE INDEX、KeyOrIndex/FOREIGN KEY 定义、ADD PARTITION×2、DROP PARTITION、DROP INDEX 语句；CREATE/DROP TABLE/VIEW 保持接受 |
| FILTER (WHERE …)（3 hard） | MySQL 无 FILTER（聚合/窗口/普通函数均 1064；`SELECT filter` 与别名仍接受） | `SimpleExpr: SumExpr filterKwd …` 由 adapt 直译改为 Syntax 拒绝（span = `FILTER` token）；普通函数 `FunctionCallGeneric filterKwd` 既有 Unsupported 拒绝保留 |
| DML 优先级组合（4 hard） | DELETE：LOW_PRIORITY/QUICK/IGNORE 任意组合（单表/多表）接受，HIGH_PRIORITY/DELAYED 1064；UPDATE：LOW_PRIORITY + IGNORE 接受，HIGH_PRIORITY/DELAYED 1064；REPLACE：LOW_PRIORITY/DELAYED 接受，HIGH_PRIORITY 1064，IGNORE 无语法；INSERT：LOW_PRIORITY/DELAYED/HIGH_PRIORITY（+IGNORE）均接受 | 动作校验：DELETE/UPDATE 的 HighPriority/DelayedPriority 拒绝（span = priority token），REPLACE 的 HighPriority 拒绝；INSERT 保持全接受；`Priority` token/词法不变 |
| 聚合 DISTINCT 白名单（1 hard） | `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP(DISTINCT …)` 及窗口形态 1064；`ALL`/无修饰接受；`BIT_AND/OR/XOR(DISTINCT)` 1064（既有语法拒绝）；`SUM/AVG/COUNT/MIN/MAX/GROUP_CONCAT(DISTINCT)` 接受；`STDDEV/VARIANCE(DISTINCT)` 也 1064（普通函数路径既有语法拒绝）；`STDDEV/VARIANCE(ALL)` MySQL 接受但本仓仍 Syntax（既有缺口） | 四个方差族 `SumExpr` 动作在 `distinct == true` 时 Syntax 拒绝（span = `DISTINCT`/`DISTINCT ALL` 选项），`ALL`/无修饰与窗口形态保持；`BuggyDefaultFalseDistinctOpt` 不变 |

**canonical/接受面提示**：`NCHAR[(n)]` → `CHAR[(n)]`；`CHAR[(n)] BINARY` →
`BINARY[(n)]`；其它接受面 canonical 不变（`DOUBLE PRECISION` → `DOUBLE`、
`REAL` → `DOUBLE`、`TIME(0)`/`DATETIME(0)` → 短拼写等既有规则保持）。

**测试/语料**：既有 golden 的接受断言改为 Syntax 拒绝断言（带精确 span）或
改写为仍接受的正例：`my_case_cast_roundtrip`（CAST/CONVERT 目标矩阵 +
NCHAR/CHAR BINARY/`FLOAT(10,2)`）、`my_group_agg_roundtrip`（GROUP BY
方向）、`my_join_using_upsert`/`my_join_roundtrip`（FULL JOIN 全形态拒绝，
`FULL` 别名/表名保持）、`my_setop_roundtrip`（非尾 ORDER/LIMIT 拒绝 +
括号形态保持）、`my_ddl_roundtrip`/`my_ddl_rest_roundtrip`/
`my_dml_ddl_rest_roundtrip`（IF EXISTS/IF NOT EXISTS 12 处 + CREATE/DROP
TABLE/VIEW 保持）、`my_agg_join_rest_roundtrip`/`my_window_roundtrip`
（聚合 FILTER 与方差族 DISTINCT）、`my_dml_misc_roundtrip`/
`my_dml_ddl_rest_roundtrip`（DELETE/UPDATE/REPLACE 优先级）、
`my_arith_cast_roundtrip`（FLOAT(p,s)）、`my_expr_roundtrip`（注释口径）。
`my_corpus`：667 distinct，checked 636 → **610**，gaps 31 → **57**
（= 24 hard 行 + 2 条 `t1 FULL JOIN t2` 既有正例；`UPDATE_GAPS=1` 快照）。

**统计**（实测）：`TODO(adapt)` 仍 **1,083**；`parser_gen.rs` **141,991
行**，sha256 **`4b97c182…`**（`scripts/regen.sh --check my` 字节一致）；
动作臂 1,992 → **1,997**（新 GroupByList/GroupByItem 4 臂 + NChar 1 臂）；
adapted grammar `yyerror(` 759 → **784**（+25；新增拒绝动作/纯拒绝臂）；
纯拒绝臂 §5 口径 144 → **151**（+7：CastType VARCHAR/TEXT/TIMESTAMP 3 +
GroupByItem 方向 1 + JoinTable fullJoin 2 + SimpleExpr 聚合 FILTER 1）；
其余为动作内防御性拒绝 23 处（IF 12 + 优先级 6 + DISTINCT 4 + setop 1）。


### 3.20 MySQL 剩余 oracle 缺口片（2026-12-15 第三十八片，gap=22 → 0）

片 38 把 `tests/my_oracle_align.rs` 中 22 条「MySQL 26.10 语法接受
（ok/exec-error/prepare-valid）但本仓拒绝」的缺口逐族转正；对齐终态
**total=667 · 双接受=629 · 双拒绝=35（generic=35 / exact=0 / mismatch=0）·
prepare-valid=3（本仓接受 3 / 缺口 0）· 本仓缺口=0 · 硬错位=0**。MySQL
行为边界全部经 `scripts/mysql-probe.sh`（mysql:latest = 26.10.0）逐族探针
确认，只读参考 MySQL 官方 `sql/sql_yacc.yy` 的行为，不复制 GPLv2 产生式；
语法保持 TiDB v8.5 派生。

| 族 | MySQL 26.10 探针边界 | 本片实现（parser_adapt.y / lexer / ast / unparse） |
|---|---|---|
| FULL JOIN（2） | 无 `FULL [OUTER] JOIN` 语法；`t1 FULL JOIN t2 [ON…|USING (…)]` 因 `FULL` 是裸表别名而接受（等价 `t1 AS full JOIN t2`；`t1 FULL JOIN t2` 无 ON 也接受）；`t1 FULL OUTER JOIN …` 与 `t1 JOIN t2 ON … FULL JOIN t3 …` 是 1064；`MATCH FULL`/`FULLTEXT`/`SELECT full`/`AS full` 仍可用 | 移除片 37 的 `fullJoin` 上下文 token/2 条 `JoinTable` 拒绝规则/词法特判；`FULL` 回到普通非保留字（`UnReservedKeyword`）经 `TableAsName` 别名路径解析，AST 是 `CrossJoin` + `TableSource.as_name="full"`（不是 `JoinType::FullJoin`）；`FULL OUTER` 与条件后 `FULL JOIN` 自然报 Syntax。canonical 按别名语义输出 `AS `FULL`` / `AS `full``（与既有别名规则一致） |
| 模式限定函数（1） | `SELECT db.f(1)` 接受（执行层 1305 函数不存在）；`db.f(a b)` 语法拒绝（`ExpressionList` 非 UDF 实参） | `FunctionCallGeneric: Identifier '.' Identifier '(' ExpressionListOpt ')'` 直译 `FuncCallExpr{schema:db, fn_name:f, args}`；`Tp` 用 `ast::is_keyword_function_name` 近似 TiDB `isInTokenMap`（`db.COALESCE` 等 Keyword，`db.f` Generic）；canonical `db.f(1)` |
| 函数实参别名 `foo(VARIADIC a)`（1） | 接受原因是 MySQL `udf_expr: expr select_alias`：`VARIADIC` 是表达式列名、`a` 是裸实参别名（错误 1584 是 stored function 参数数）；`foo(a b)`/`foo(a AS b)` 亦接受；聚合/关键字函数/`db.foo(a b)` 不接受 | 词法层删除 `VARIADIC` 实参位置拒绝；`FunctionCallGeneric` 改接 `UdfExprListOpt`（新非终结符 `UdfExpr`/`UdfExprList`/`UdfExprListOpt`，追加在文件末尾保持既有 yyn）；新 AST `Expr::UdfExpr(UdfExpr{expr, as_name, explicit_as, offset})`；canonical `expr alias` / `expr AS alias` 保形（`foo(VARIADIC a)` 逐字节重建）；聚合/关键字函数路径不变，`db.f(a b)` 仍 Syntax |
| 限定通配符（1） | `SELECT t.* FROM t`（及 `db.t.*`）接受 | `Field: Identifier '.' '*';` / `Identifier '.' Identifier '.' '*'` 直译 `WildCardField{schema,table}`；canonical 复用既有 `field_sql` |
| `VALUES ROW(…)` 语句（1） | `VALUES ROW(1)`、`VALUES ROW(1), ROW(2)`、作为 `UNION` 操作数及 `ORDER BY/LIMIT` 接受；`VALUES (1)` 是 1064 | `RowStmt`/`ValuesStmtList` 直译（新 `Item::Rows(Vec<RowExpr>)`），`SelectStmt` 增 `lists: Vec<RowExpr>`；`SelectStmt: "VALUES" …` 构造 `Kind=Values` + 通配 `Fields` + `lists` + `order_by/limit`；canonical `VALUES ROW(...) [, ROW(...)] [ORDER BY …] [LIMIT …]` |
| 括号表引用（1） | `SELECT * FROM (t1)` / `((t1))` / `(t1, t2)` / `(t1 JOIN t2 ON TRUE)` 接受；`(t1) AS a` / `(t1) a` 是 1064（MySQL 括号表引用无别名位） | `TableFactor: '(' TableRefs ')'` 直译并置 `Join.explicit_parens=true`（AST 上游同名字段）；`join_sql` 在外层包裹括号，canonical `(t1)`/`(t1, t2)`/`(t1 JOIN t2 ON TRUE)`；`((t1))` 归一单层括号；`(t1) AS a` 语法无别名位 → Syntax |
| LATERAL 派生表（2） | `FROM LATERAL (SELECT 1) d`、`JOIN LATERAL (SELECT 1) d ON TRUE`、`FROM t1, LATERAL (…) d` 语法接受（无别名执行层 1248）；`LATERAL (t1) d` 是 1064 | `TableFactor: "LATERAL" SubSelect TableAsNameOpt` 直译，`TableSource.lateral=true`（adapt 字段）；canonical 对 LATERAL 输出 `LATERAL (query) [bare_alias]`（省略 AS 以匹配 MySQL/corpus 拼写）；`LATERAL '(' TableRefs ')'` 保留 Syntax 拒绝 |
| `COLLATE` 表达式（1） | `SELECT a COLLATE utf8_bin` 接受；右侧为标识符或字符串（`'utf8_bin'` 归一 bare），数字/`NULL` 是 1064；可链式 | `SimpleExpr "COLLATE" CollationName` 直译 `Expr::SetCollationExpr{expr, collate, offset}`；unparse 按高优先级左操作数括号化（`(a + b) COLLATE …`），字符串右侧 canonical 去引号；`a + b COLLATE utf8_bin` AST 同构往返 |
| DDL 类型族（7） | 接受 `ENUM('a','b')`/`SET('a','b')`（空 `ENUM()` 1064）、`JSON`、`BIT[(n)]`（`BIT(0)` 执行层 3013）、`YEAR[(4)]`（`YEAR(2)` 执行层 1818）、`VECTOR[(n)]`、`LONG VARCHAR`/`LONG`/`LONG VARBINARY`；`CAST(a AS VECTOR(3))` 是 1064（本仓保持显式 Unsupported）、`CAST(a AS JSON)` 保持既有接受、`CAST(a AS BIT)` 仍拒 | `FieldType` 增 `elems: Vec<String>`、`long_varchar: bool`；`FieldTypeTp` 增 `Enum/Set/Bit/Vector`；`TextString/TextStringList` 直译；`BitValueType` 直译（未指定长度归一 flen=1）；ENUM flen=max 元素长、SET flen=sum+count−1，BINARY 选项置 binary、charset 载荷显式拒绝；JSON（decimal=0）；YEAR 保留 flen（-1/4，canonical 重建）；VECTOR flen 保留；`LONG VARCHAR` 映射 MediumBlob 且保留拼写，`LONG`→MEDIUMTEXT、`LONG VARBINARY`→MEDIUMBLOB；词法器新增 `LONG`（保留字）token；canonical 各型逐字节复原 |
| VIEW CHECK OPTION（1） | `CREATE VIEW v AS SELECT 1 WITH CASCADED|LOCAL|CHECK OPTION` 均语法接受（执行层 1368）；无 WITH 的 `CHECK OPTION` 1064 | 词法器补 `CASCADED`、`OPTION` token；`ViewCheckOption` 追加 `"WITH" "CHECK" "OPTION"` 臂（`CheckOptionCascaded`）；canonical `WITH CASCADED CHECK OPTION`/`WITH LOCAL CHECK OPTION`，省略 CASCADED 归一为 CASCADED |
| DATE_ADD / ADDDATE / INTERVAL 括号（3） | `DATE_ADD(a, INTERVAL 1 DAY)`、`DATE_SUB` 同形接受；`DATE_ADD(a, 1)`/`DATE_SUB(a, 1)` 1064；`ADDDATE(a, 1)`/`SUBDATE(a, 1)` 接受（默认 DAY 简写）且 `ADDDATE(a, INTERVAL 1 HOUR)` 接受；`d + INTERVAL (1 + 2) HOUR` 接受（括号化数量） | `FunctionCallNonKeyword` 的 MultiForms 2 参/带 INTERVAL 与 DateArith INTERVAL 3 臂直译（`FuncCallExpr` `interval_op=false`）；`FuncCallExpr` 增 `interval_op` 区分运算符拼写（`d + INTERVAL …` = true）与函数拼写；canonical `DATE_ADD(a, INTERVAL 1 DAY)` / `ADDDATE(a, 1)` / `ADDDATE(a, INTERVAL 1 HOUR)` / `d + INTERVAL (1 + 2) HOUR`；`SimpleExpr: FunctionCallNonKeyword` 由无条件拒绝改为 Empty 防御转发；`INTERVAL` 从 `FunctionNameConflict` 移除（单参 `INTERVAL(…)` 不再抢占，`INTERVAL (1+2) HOUR` 回到日期算术；多参 `INTERVAL(N,N1,…)` 函数仍 Syntax 拒绝，见 §10） |
| `GROUP_CONCAT … OVER`（1） | `SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t`、`GROUP_CONCAT(a) OVER (…)`、`DISTINCT`/`SEPARATOR` 形态语法接受（执行层 1235 尚不支持作为窗口函数）；`SUM(a ORDER BY b) OVER …` 1064 | `SumExpr` 的 GROUP_CONCAT `OptWindowingClause` 分支由拒绝转 `WindowFuncExpr`；`WindowFuncExpr` 增 `order: Option<OrderByClause>`（adapt 扩展，保存聚合内 ORDER BY）；unparse 抽出 `group_concat_core_sql` 供聚合/窗口共用（末位实参为 separator，缺省 `,` 省略，order 渲染在 SEPARATOR 前），canonical 逐字节重建 |

**测试/语料**：新增 `tests/my_oracle_gaps38_roundtrip.rs`（11 用例：22 条原句
全部 parse + canonical 稳定、各族正例 AST 形状/字节位置/往返、负例
`FULL OUTER`/条件后 FULL JOIN/`(t1) AS a`/`LATERAL (t1)`/`COLLATE 1`/
`DATE_ADD(a, 1)`/`VALUES (1)`/`ENUM()`/`CAST VECTOR`/`GROUP_CONCAT SUM
ORDER BY` 等拒绝面）；更新 12 个既有 MySQL golden 的旧拒绝断言为新正例或
保留拒绝面。`my_corpus` 667 distinct：checked 610 → **630**，gaps 57 → **37**
（22 条 oracle gap 全部转解析接受；其中 20 条 canonical 进 checked，2 条
`FULL JOIN` 原句按 MySQL 别名语义 canonical 为 `AS `FULL`` 进入
`not-canonical` gap，故 checked +20 / gaps −20；align 统计本仓缺口=0）。
`tests/corpus/my_oracle.json` 667 条快照未改（语句语义/verdict 保持）。

**统计**（实测）：`TODO(adapt)` 1,083 → **1,071**（−12）；`parser_gen.rs`
**142,742 行**，sha256 **`12a10036098633352e165df921a65726d5c7af076cd0f538c86cfee291202103`**
（`scripts/regen.sh --check my` 字节一致）；grammar `yyerror(` 784 → **798**；
`yyaction_*` 动作子函数 1,997 → **2,002**（新 4 条规则/7 动作臂，删 2 条
fullJoin 规则；生成物 `yyerror(` 800，`unsupported: ` 前缀 765）；纯拒绝动作
函数按生成物实测 182 → **165**（−17：19 臂转直译/删除 + TextString hex/bit
2 新防御臂）。全量门禁
`bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
--no-fail-fast'` **85 套件 + doc-tests（86 测试目标）全绿：885 通过 / 0 失败 /
17 ignored**；`my_oracle_align` 输出本仓缺口=0、硬错位=0、mismatch=0。

### 3.21 诊断/元语句族片（2026-12-16 第三十九片，regress gap 890 → 457）

片 39 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中语句首词为 `EXPLAIN`（234）、`DESCRIBE`（12）、`DESC`（6）、
`SHOW`（167）的 **419 条**诊断/描述类语句全部从本仓 Syntax 拒绝转为解析
接受；另顺手修复两处直接来自 EXPLAIN regress 行的 SELECT 小项
（`SELECT STRAIGHT_JOIN` 选项、`MATCH … AGAINST` 全文谓词），合计消除
**433** 条 regress 缺口（419 诊断 + 14 同族小项）。对齐终态：

- `my_regress_align`：total=4,557，双接受 3,631 → **4,064**，双拒绝 36
  （generic=36 / exact=0 / mismatch=0），prepare-valid=0，**本仓缺口
  890 → 457**（EXPLAIN/DESCRIBE/DESC/SHOW 四类均 **0**），**硬错位=0**；
- `my_oracle_align` 不变：total=667，双接受=629，双拒绝=35
  （generic=35 / exact=0 / mismatch=0），prepare-valid=3（接受 3 / 缺口 0），
  本仓缺口=0，硬错位=0；
- `my_corpus`：667 distinct，checked=630，gaps=37（快照未变）；
- `spec_mysql_alignment`：rows=5,224，raw_syntax=71，prepared=3，
  exact=0，generic=71，mismatch=0。

MySQL 26.10 行为边界全部经 `scripts/mysql-probe.sh`（mysql:latest =
26.10.0）逐族探针确认；只读参考 MySQL 官方 `sql/sql_yacc.yy` 的行为，不
复制 GPLv2 产生式；语法保持 TiDB v8.5 派生。

| 族 | MySQL 26.10 探针边界 | 本片实现（parser_adapt.y / lexer / ast / unparse） |
|---|---|---|
| EXPLAIN 格式/ANALYZE（含 FORMAT=tree） | `FORMAT=TREE`/`JSON`/`TRADITIONAL`、`FORMAT='tree'`/`"TREE"` 接受；`FORMAT=ROW` 为 1064（`near 'ROW SELECT 1'`）；`FORMAT='ROW'` 语法接受（运行期 1791 Unknown format）；`FORMAT=DOT/BRIEF/VERBOSE/TRUE_CARD_COST/TIDB_JSON/foo` 语法接受（运行期 1791）；`EXPLAIN ANALYZE SELECT/UPDATE/DELETE/INSERT` 接受；`ANALYZE FORMAT=TREE/JSON` 接受；`ANALYZE FORMAT=TRADITIONAL` 为 1235；`FORMAT=TREE ANALYZE` 是 1064 | `ExplainStmt` 11 臂全直译：`EXPLAIN`/`DESCRIBE`/`DESC` 均可作 `ExplainSym`；`FORMAT=stringLit`/`ExplainFormatType` 两路接受，`ExplainFormatType` 追加 `Identifier`（覆盖裸 `TREE`/未知格式名）并保留 `ROW` 规则且显式 `yyerror`（Syntax，对齐 1064）；`ANALYZE` 规则按上游顺序（ANALYZE 在 FORMAT 前）；`ExplainStmt.format` 统一大写（`'tree'`→`TREE`，`ROW` 保留字符串拼写）；canonical 缺省 `"row"` 省略 FORMAT，非 `"row"` 输出 `FORMAT=<ident 或 'quoted'>` |
| EXPLAIN FOR [FORMAT=…] CONNECTION | `EXPLAIN FOR CONNECTION id`、`FORMAT=JSON/TREE/foo FOR CONNECTION id` 接受（运行期 1094/1791）；`EXPLAIN FOR CONNECTION 1 FORMAT=JSON` 是 1064 | 3 个 `ExplainForStmt` 臂直译（`connection_id: u64`、`format`、`offset`）；`Statement::ExplainFor`；canonical `EXPLAIN [FORMAT=…] FOR CONNECTION id` |
| EXPLAIN 可解释语句 / `DESCRIBE\|DESC tbl [col]` | `EXPLAIN SELECT/UPDATE/DELETE/INSERT/REPLACE`（含 UNION、括号 SELECT）、`DESCRIBE/DESC SELECT 1` 接受；`EXPLAIN ALTER TABLE …`/`EXPLAIN ANALYZE ALTER TABLE` 为 1064；`EXPLAIN tbl [col]`/`DESCRIBE tbl [col]`/`DESC tbl [col]`（含 `db.tbl`）接受；`EXPLAIN FORMAT=TREE` 缺语句为 1064 | 11 臂全直译：`ExplainSym TableName [ColumnName]` 构造 `Explain(Show(ShowColumns))`（`format=""`）；`ExplainSym ExplainableStmt` 校验 `Statement::is_explainable_mysql()`（仅 Select/SetOpr/Insert/Update/Delete/Replace）否则 Syntax；`ExplainableStmt: SubSelect` 由 TODO 桩直译为 `SubqueryExpr`→Select/SetOpr 并置 `is_in_braces=true`；canonical 表形态统一 `EXPLAIN [tbl [col]]`，`DESCRIBE`/`DESC` 归一 `EXPLAIN`；`EXPLAIN FORMAT='ROW' SELECT 1` 保留 `FORMAT='ROW'` 以可再解析 |
| SHOW 目标族（TABLES/COLUMNS/FIELDS/INDEX/KEYS/CREATE/DATABASES/STATUS/VARIABLES/WARNINGS/ERRORS/ENGINES/PROCESSLIST/GRANTS/PROFILE/USER/PROCEDURE…） | `SHOW [FULL] TABLES [FROM\|IN db] [LIKE\|WHERE]`；`SHOW [EXTENDED][FULL] COLUMNS/FIELDS FROM tbl [FROM db]`；`SHOW INDEXES/KEYS FROM [db.]tbl`；`SHOW CREATE TABLE/VIEW/DATABASE [IF NOT EXISTS]`（`SCHEMA` 同义）；`SHOW DATABASES/SCHEMAS [LIKE\|WHERE]`；`SHOW [GLOBAL\|SESSION] STATUS/VARIABLES`；`SHOW [COUNT(*)] WARNINGS/ERRORS`；`SHOW [FULL] PROCESSLIST`；`SHOW GRANTS [FOR user [USING role,…]]`；`SHOW CREATE USER/PROCEDURE`；`SHOW PROFILE [type,…] [FOR QUERY n] [LIMIT …]`；`SHOW EVENTS/TRIGGERS/TABLE STATUS/OPEN TABLES/COLLATION/CHARSET/CHARACTER SET/PLUGINS/PROCEDURE STATUS/FUNCTION STATUS/PRIVILEGES`；`SHOW BINARY LOG STATUS`/`REPLICA STATUS` 接受 | 24 个 `ShowStmt` 臂 + 41 个 `ShowTargetFilterable` 臂 + `ShowLikeOrWhereOpt`/`GlobalScope`/`OptFull`/`ShowDatabaseNameOpt`/`ShowTableAliasOpt`/`ShowProfile*`/`UsingRoles` 全直译；新增 AST `ShowStmt`（字段镜像上游 `Tp/DBName/Table/Column/IndexName/Flag/Full/Extended/GlobalScope/CountWarningsOrErrors/Pattern/Where/User/Roles/IfNotExists/ShowProfileTypes/ShowProfileArgs/ShowProfileLimit/ImportJobID/Procedure/ResourceGroupName/Partition` + `offset`）、`ShowStmtType`、`ProfileType`、`UserIdentity`/`RoleIdentity` |`Statement::Show`；`SCHEMA/SCHEMAS` 词法映射到 `database/databases` token；`Username`/`Rolename*` 规则直译（`'u'@'h'`、`u@h`、`CURRENT_USER[()]`） |
| SHOW 过滤/拒绝面 | 过滤探针：`DATABASES/SCHEMAS`、`CHARSET/CHARACTER SET`、`COLLATION`、`TABLES`、`OPEN TABLES`、`TABLE STATUS`、`COLUMNS/FIELDS`、`TRIGGERS`、`EVENTS`、`PROCEDURE/FUNCTION STATUS`、`VARIABLES`、`STATUS` 接受 LIKE/WHERE；`INDEX` 接受 WHERE、拒绝 LIKE（1064）；`ENGINES`/`PLUGINS`/`WARNINGS`/`ERRORS` 拒绝 LIKE/WHERE（1064）；`MASTER STATUS`/`SLAVE STATUS`/`PLUGIN` 单数/`ANALYZE STATUS`/`CREATE SEQUENCE` 是 1064；`SHOW TABLES foo`/不完整语句 1064 | `ShowStmt` 动作按目标校验过滤矩阵（越界报 Syntax）；TiDB 专有 `ShowTargetFilterable` 臂（CONFIG/STATS_*/BACKUPS/RESTORES/PLACEMENT/IMPORT/BINDINGS/…）与 `ShowPlacementTarget` 3 臂显式拒绝（Syntax/Unsupported）；`MASTER`/`SLAVE`/`PLUGIN`/`ANALYZE STATUS`/`SHOW CREATE SEQUENCE` 等保持 Syntax；`SHOW PLACEMENT` 仍由词法双词前缀 Unsupported；不完整语句 span 精确 |
| 同族小项（EXPLAIN 样本内 SELECT 语法） | `SELECT STRAIGHT_JOIN` 选项、`MATCH (cols) AGAINST (expr [IN BOOLEAN MODE\|WITH QUERY EXPANSION\|IN NATURAL LANGUAGE MODE [WITH QUERY EXPANSION]])`、`SUBSTRING(x FROM a FOR b)` 等 MySQL 26.10 语法接受；`SELECT STRAIGHT_JOIN FROM t` 等按既有 SELECT 规则 | `SelectStmtOpts` 增 `straight_join` 字段（合并/`SELECT` canonical 前缀）；`SimpleExpr: MATCH … AGAINST` + `FulltextSearchModifierOpt` 5 臂直译（`Expr::MatchAgainst{column_names,against,modifier,offset}`）；`FunctionCallKeyword` 白名单扩到 `DATABASE/FORMAT/LOG/COLLATION/USER`、`FunctionNameOptionalBraces OptionalBraces` 直译（避免关键字词法化回归）；`UpdateIndexesOpt` 非空臂显式拒绝（`INDEXES` 词法化后可达，MySQL 1064） |

**AST / canonical 细节**：

- `Statement` 新增 `Explain(Box<ExplainStmt>)`、`ExplainFor(Box<ExplainForStmt>)`、
  `Show(Box<ShowStmt>)`，均纳入 `Statement::is_parsed()`；`ExplainStmt{stmt:
  Box<Statement>, format, analyze, offset}` 与 `ExplainForStmt{format,
  connection_id, offset}` 镜像上游字段；`ShowStmt.offset`/`Explain*.offset`
  为语句关键字起始字节偏移（TiDB 节点无），`ShowStmt.pattern` 的
  `PatternLikeOrIlikeExpr` 用 `expr: Expr::Empty` 镜像上游 `Pattern` 的
  `Expr == nil`（SHOW LIKE 过滤）；`ShowLikeOrWhereOpt` `LIKE` 的 `offset`
  取 `LIKE` 关键字起点，`WHERE` 表达式 offset 沿用表达式规则。
- `ShowStmt` 的 canonical：目标名统一大写；`FIELDS→COLUMNS`、`INDEXES/KEYS→
  INDEX`、`SCHEMAS→DATABASES`、`CHARACTER SET/CHAR SET→CHARSET`、`SESSION`
  作用域省略、`IN` 数据库来源归一 `FROM`、`CREATE SCHEMA→CREATE DATABASE`、
  `SHOW DATABASES`/`SHOW TABLES` 等语法与 `FULL/EXTENDED/COUNT(*)/IF NOT
  EXISTS` 修饰按字段重建；`SHOW GRANTS` 用户名/主机按需引用（`'u'@'h'`），
  `CURRENT_USER` 省略括号；`SHOW PROFILE` 类型按规范拼写（`BLOCK IO`/
  `CONTEXT SWITCHES`/`PAGE FAULTS`）并用 `FOR QUERY n`/`LIMIT` 重建。
- `MatchAgainst` canonical `MATCH (cols) AGAINST (expr [modifier])`（modifier
  位于 `AGAINST (…)` 内，与语法一致；`IN NATURAL LANGUAGE MODE WITH QUERY
  EXPANSION` 与 `WITH QUERY EXPANSION` 同 AST，canonical 后者）；
  `SELECT STRAIGHT_JOIN` 选项输出在 `SELECT` 后、`DISTINCT/ALL` 前。
- 显式拒绝：`ExplainStmt` 动作对 `AlterTableStmt`/非 MySQL 可解释语句报
  Syntax；`ShowStmt` 过滤矩阵越界报 Syntax；`UpdateIndexesOpt` 非空臂报
  Unsupported；`ExplainFormatType: ROW` 报 Syntax；TiDB 专有 Show 目标
  （`SHOW CREATE SEQUENCE/PLACEMENT POLICY/RESOURCE GROUP`、`TABLE … REGIONS/
  NEXT_ROW_ID`、`PLACEMENT FOR`、`BUILTINS`、`IMPORT JOB`、`STATS_*`、`CONFIG`、
  `BINDINGS`、`SESSION_STATES`、`BACKUPS`、`RESTORES`、`PLACEMENT[ LABELS]`）
  保持拒绝（词法未映射者先得 Syntax，已词法化者显式拒绝）。`SHOW MASTER
  STATUS`/`SLAVE STATUS`/`PLUGIN` 等 MySQL 26.10 已移除形态保持 Syntax。
- 词法副作用修复（保持既有接受面）：`DATABASE/FORMAT/LOG/COLLATION/USER/
  CURRENT_USER` 被词法化为关键字后，`SELECT DATABASE()` 等关键字函数名经
  `FunctionCallKeyword` 白名单/`FunctionNameOptionalBraces` 继续接受（canonical
  `DATABASE()`/`CURRENT_USER()`）；`DATABASE`/`SCHEMA`/`DATABASES` 为 MySQL
  保留字，裸列名仍拒绝（探针 1064）；其余新映射非保留字经 `Identifier`
  可裸写/反引号 canonical 稳定；`SELECT 1 FOR UPDATE` 仍显式拒绝（既有
  SelectLockOpt 臂），`WHERE` 过滤收窄见上。
- 未决/后续：`SHOW WARNINGS/ERRORS LIMIT n`（MySQL 接受，TiDB ShowStmt
  无此产生式）、`SHOW CREATE FUNCTION/TRIGGER/EVENT`、`SHOW BINARY LOGS/
  BINLOG EVENTS/RELAYLOG EVENTS/ENGINE … STATUS` 等 TiDB v8.5 ShowStmt
  规则族之外的 MySQL 形态未扩面（regress 样本无）；`EXPLAIN FOR SCHEMA …
  FOR QUERY`（MySQL 8.0.32+）与 `EXPLAIN FORMAT=TREE ANALYZE` 仍 Syntax
  拒绝；其余 SELECT/EXECUTE/PREPARE/ANALYZE/FLUSH 等语句族缺口保留。

### 3.22 utility / 管理 / 事务语句族片（2026-12-16 第四十片，regress gap 457 → 200）

片 40 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中 utility / 管理 / 事务语句族的 **223 条**真实 SQL 行全部转正
（`EXECUTE` 63 / `PREPARE` 19 / `DEALLOCATE` 12 / `ANALYZE` 61 / `FLUSH` 30 /
`USE` 7 / `CALL` 4 / `DO` 2 / `LOAD` 2 / `TRUNCATE` 2 / `GRANT` 10 / `CHECK` 1 /
`LOCK` 1 / `UNLOCK` 1 / `START` 4 / `ROLLBACK` 4）；同族 `DROP PREPARE` 23 条随
`DeallocateStmt` 的 `DeallocateSym`（`DROP`/`DEALLOCATE`）一并消除；`DO` 的
`CONVERT(expr USING charset)` 依赖小项转正又顺带消除 10 条其他语句族样本
（create 4 / insert 1 / select 2 / set 3）。对齐终态：

- `my_regress_align`：total=4,557，双接受 4,064 → **4,320**，双拒绝 37
  （generic=37 / exact=0 / mismatch=0），prepare-valid=0，**本仓缺口
  457 → 200**（utility 族全类 **0**；余量为 `SELECT`/`CREATE`/`DROP`/
  `INSERT`/`UPDATE`/`ALTER`/`SET` 等后续片族：`(select` 15、create 58、
  drop 30、insert 14、select 71、set 7、update 3、delete 1、alter 1），
  **硬错位=0**；
- `my_oracle_align` 不变：total=667 / 双接受=629 / 双拒绝=35（generic=35 /
  exact=0 / mismatch=0）/ prepare-valid=3（接受 3 / 缺口 0）/ 本仓缺口=0 /
  硬错位=0；
- `my_corpus`：667 distinct，checked=630，gaps=37（快照未变）；
- `spec_mysql_alignment`：**rows=5,224**，raw_syntax=72，prepared=3，
  exact=0，generic=72，mismatch=0（全绿）。

MySQL 26.10 行为边界全部用 `scripts/mysql-probe.sh`（mysql:latest = 26.10.0）
与持久容器探针逐族确认；只读参考官方 `sql/sql_yacc.yy` 行为，不复制 GPLv2
产生式；语法保持 TiDB v8.5 派生（新增少量 MySQL 26.10 精确扩展规则）。

| 族 | MySQL 26.10 探针边界 | 本片实现（parser_adapt.y / lexer / ast / unparse） |
|---|---|---|
| PREPARE / EXECUTE / DEALLOCATE | `PREPARE s FROM 'sql'` 与 `FROM @v` 语法接受（未初始化 `@v` 时执行期 1064 文案 `near 'NULL'`）；`FROM (expr)`/`FROM CONCAT(...)` 为 1064；`EXECUTE s` / `EXECUTE s USING @a,@b` 接受；`EXECUTE IMMEDIATE` 1064；`DEALLOCATE PREPARE s`/`DROP PREPARE s` 接受，`DEALLOCATE s` 1064 | 5 个规则族 9 臂全直译（`PreparedStmt`/`PrepareSQL`/`ExecuteStmt`/`UserVariableList`/`DeallocateStmt`）；AST `PrepareStmt{name,sql_text,sql_var,offset}`、`ExecuteStmt{name,using_vars,offset}`、`DeallocateStmt{name,offset}` 镜像上游；`EXECUTE IMMEDIATE`、`PREPARE FROM (…)` 自然 Syntax 拒绝；canonical `PREPARE name FROM '…'|@var`、`EXECUTE name [USING @a, …]`、`DEALLOCATE|DROP` 归一 `DEALLOCATE PREPARE name` |
| ANALYZE TABLE | `ANALYZE [NO_WRITE_TO_BINLOG|LOCAL] TABLE t1,t2` 接受；`UPDATE HISTOGRAM ON c,d [WITH n BUCKETS]`、`DROP HISTOGRAM ON c` 接受（多表亦语法接受，运行期提示仅单表）；仅 `WITH n BUCKETS` 单一选项合法，`TOPN`/`CMSKETCH`/`SAMPLES`/`SAMPLERATE`/多选项 1064；TiDB 的 `COLUMNS`/`ALL COLUMNS`/`PREDICATE COLUMNS`/`INDEX`/`PARTITION`/`INCREMENTAL`/裸 `WITH n BUCKETS` 均 1064 | 12 臂 `AnalyzeTableStmt` + `AllColumnsOrPredicateColumnsOpt`/`AnalyzeOptionListOpt`/`AnalyzeOptionList`/`AnalyzeOption` 25 臂全直译；AST `AnalyzeTableStmt`（`table_names/no_write_to_binlog/column_names/column_choice/index_names/index_flag/incremental/partition_names/histogram_operation/analyze_opts/offset` + `ColumnChoice`/`HistogramOperation`/`AnalyzeOpt`/`AnalyzeOptType`）；MySQL 拒绝面在动作内按探针显式 Syntax 拒绝（7 个 TiDB 臂 + 非默认列选择/选项校验）；`UPDATE/DROP HISTOGRAM` 表名换成 `TableNameList` 以匹配 26.10 多表语法；canonical 重建普通/histogram 两种形态 |
| FLUSH | 接受 `FLUSH [NO_WRITE_TO_BINLOG|LOCAL] TABLES [tbl,…] [WITH READ LOCK|FOR EXPORT]`（`FOR EXPORT` 必须带表且不可与 `WITH READ LOCK` 并用）、`PRIVILEGES`/`STATUS`/`LOGS`/`BINARY|ENGINE|ERROR|GENERAL|SLOW LOGS`、`RELAY LOGS [FOR CHANNEL 'ch']`（裸 channel 1064）、`OPTIMIZER_COSTS`、`USER_RESOURCES`；`HOSTS`/`CLIENT_ERRORS_SUMMARY`/`TIDB PLUGINS`/`PLUGINS`/`QUERY CACHE` 为 1064；`TABLES t READ LOCK` 1064 | `FlushStmt`/`PluginNameList`/`FlushOption`/`LogTypeOpt`/`TableNameListOpt`/`WithReadLockOpt` 全直译 + 新增 `ForExportOpt`/`ForChannelOpt`/`FlushOptimizerCosts`/`FlushUserResources`/`LogType::Relay`；AST `FlushStmt{tp,no_write_to_binlog,tables,read_lock,for_export,log_type,plugins,channel,offset}` + `FlushStmtType`/`LogType`；TiDB 专有 3 臂与非法组合（无表 EXPORT / READ LOCK+EXPORT / 非 RELAY CHANNEL）Syntax 拒绝；canonical `LOCAL→NO_WRITE_TO_BINLOG`、`RELAY LOGS FOR CHANNEL '…'` |
| USE / CALL / DO / TRUNCATE | `USE db`/`USE \`db\`` 接受，`USE a.b` 1064；`CALL p`/`p()`/`db.p(args)` 接受；`DO expr,…` 接受；`DO convert(@a using latin1)` 依赖 `CONVERT(expr USING charset)`；`TRUNCATE [TABLE] [db.]t` 接受 | `UseStmt`/`CallStmt`+`ProcedureCall` 4 臂/`DoStmt`/`TruncateTableStmt` 直译；AST `UseStmt`、`CallStmt{procedure:FuncCallExpr,offset}`、`DoStmt{exprs,offset}`、`TruncateTableStmt{table,offset}`；canonical `TRUNCATE` 恒带 `TABLE`、`CALL p` 归一 `CALL p()`；同族 `SimpleExpr: CONVERT(expr USING charset)` 直译（上游 `FuncCallExpr` 第二实参 charset `ValueExpr`，canonical 还原 `CONVERT(expr USING charset)`） |
| LOAD DATA | `LOAD [LOW_PRIORITY] [LOCAL] DATA INFILE 'f' [REPLACE|IGNORE] INTO TABLE t [CHARACTER SET cs] [FIELDS TERMINATED/ENCLOSED/OPTIONALLY ENCLOSED/ESCAPED/DEFINED NULL BY] [LINES STARTING/TERMINATED BY] [IGNORE n LINES] [(col,@var,…)] [SET col=expr,…]` 接受；多字节 ENCLOSED 为执行期 1083（语法接受）；`FORMAT 'csv'` 与尾部 `WITH option` 为 1064；`LOAD DATA CONCURRENT`/`LOAD XML` 语法接受但不在本片（显式分层，未实现） | `LoadDataStmt` 及 24 个依赖规则全直译；AST `LoadDataStmt`（`low_priority/file_loc_ref/path/format/on_duplicate/table/charset/fields_info/lines_info/ignore_lines/columns_and_user_vars/column_assignments/columns/options/offset`）+ `FieldsClause`/`FieldItem`/`LinesClause`/`LoadDataOpt`/`ColumnNameOrUserVar`/`FileLocRef`/`OnDuplicateKeyHandlingType`；共用 `DuplicateOpt` 扩为 `Item::OnDuplicate`（CREATE TABLE…SELECT 仍拒绝 IGNORE/REPLACE）；`LOCAL` 缺省 on_duplicate 归一 Ignore；`FORMAT`/尾部 `WITH` 显式 Syntax 拒绝；`OPTIONALLY ENCLOSED BY` 由词法器按前瞻合并为上游单 token（否则回落 `OPTIONALLY` 供 `DEFINED NULL BY … OPTIONALLY ENCLOSED`）；canonical 全字段重建 |
| GRANT / GRANT PROXY / GRANT ROLE | 接受权限/角色/代理三类：静态权限集（`ALL [PRIVILEGES]` 只能单独）、列权限 `SELECT (a,b)`、`ON [TABLE|FUNCTION|PROCEDURE] level`、用户 `u`/`u@h`/`'u'@'h'`/`CURRENT_USER[()]`、`WITH GRANT OPTION`、动态权限名（`BACKUP_ADMIN`/`SYSTEM_VARIABLES_ADMIN` 等 42 个白名单）；`CONFIG` 已移除（1064）、未知单标识符/多词权限 1064、`SELECT, ALL` 1064、`REQUIRE …`/`IDENTIFIED …`/`WITH MAX_QUERIES_PER_HOUR`/`WITH ADMIN OPTION` 均 1064；`GRANT r1 TO u@h` 角色与 `GRANT PROXY ON u@h TO v@h` 接受 | `GrantStmt`/`GrantProxyStmt`/`GrantRoleStmt` 及 `UserSpec*`/`UsernameList`/`AuthOption`/`Require*`/`WithGrantOptionOpt`/`ExtendedPriv`/`RoleOrPrivElem*`/`PrivElem`/`PrivType`(35 臂)/`ObjectType`/`PrivLevel` 全直译；AST `GrantStmt{privs,object_type,level,users,auth_token_or_tls_options,with_grant,offset}` + `PrivElem{priv_,cols,symbols}` + `RoleOrPriv`/`GrantLevel`/`UserSpec`/`AuthOption`/`AuthTokenOrTLSOption` 等；动态权限白名单 `ast::is_mysql_dynamic_privilege`；非法选项动作内 Syntax 拒绝（含 `CONFIG` 臂、`ALL` 并列、GRANT 内 auth/TLS、MAX_* WITH）；canonical 还原三类 GRANT 与列权限/角色/代理 |
| CHECK TABLE | `CHECK TABLE|TABLES tbl [, tbl] [QUICK|FAST|MEDIUM|EXTENDED|CHANGED|FOR UPGRADE …]` 接受（选项空格叠加；逗号分隔选项 1064；裸 `UPGRADE` 1064） | TiDB v8.5 无对应产生式：新增 `CheckTableStmt`/`CheckTableOptionList`/`CheckTableOption` 规则与 `Statement::CheckTable`；AST `CheckTableStmt{tables,options,offset}` + `CheckTableOption` 6 取值；canonical 归一 `CHECK TABLES …` |
| LOCK / UNLOCK | `LOCK TABLE|TABLES t [[AS] alias] READ [LOCAL]|WRITE [, …]` 接受；`WRITE LOCAL` 1064、`LOW_PRIORITY WRITE` 1064；`UNLOCK TABLE|TABLES` 接受，`UNLOCK TABLES t` 1064 | `LockTablesStmt`/`UnlockTablesStmt`/`TableLock`/`LockType`/`TableLockList` 直译 + `LockTableAliasOpt` 支持 MySQL 别名；AST `LockTablesStmt{table_locks,offset}`/`TableLock{table,alias,lock_type,offset}`/`TableLockType`；`WRITE LOCAL` 动作内 Syntax 拒绝；canonical `LOCK TABLES … AS alias READ|WRITE`、`UNLOCK TABLES` |
| BEGIN / START TRANSACTION / COMMIT / ROLLBACK / SAVEPOINT | `BEGIN [WORK]`、`START TRANSACTION [READ ONLY|READ WRITE|WITH CONSISTENT SNAPSHOT]`（逗号组合；READ ONLY 与 READ WRITE 互斥，重复同项接受；`ISOLATION LEVEL`/`WITH CAUSAL CONSISTENCY ONLY`/`READ ONLY AS OF`/`BEGIN PESSIMISTIC|OPTIMISTIC`/`BEGIN TRANSACTION` 1064）；`COMMIT|ROLLBACK [WORK] [AND [NO] CHAIN] [[NO] RELEASE]` 接受（`AND CHAIN RELEASE` 1064；`TO [SAVEPOINT] name` 接受）；`SAVEPOINT a`/`RELEASE SAVEPOINT a` 接受，`RELEASE a` 1064 | 事务规则族直译：`BeginTransactionStmt` 8 臂 + 新 `TransactionCharacteristicList`/`TransactionCharacteristic`/`WorkOpt`；`CommitStmt`/`RollbackStmt`/`CompletionTypeWithinTransaction` 7 臂/`SavepointStmt`/`ReleaseSavepointStmt`；AST `BeginStmt{mode,read_only,read_write,with_consistent_snapshot,causal_consistency_only,as_of,offset}`、`CommitStmt{completion_type,offset}`、`RollbackStmt{completion_type,savepoint_name,offset}`、`SavepointStmt`/`ReleaseSavepointStmt`；MySQL 拒绝形态 Syntax 拒绝（含 TiDB PESSIMISTIC/OPTIMISTIC/CAUSAL/ASOF 臂）；canonical 归一：无特征的 `START TRANSACTION`/`BEGIN WORK` → `BEGIN`，`READ WRITE` 保留，`ROLLBACK|COMMIT` completion 归一 `AND CHAIN`/`RELEASE`/省略 |
| DELIMITER 客户端命令 | `DELIMITER |` 是 mysql 客户端命令，`mysql -e`/客户端在发送前吞掉并返回 ok；服务端经 `PREPARE s FROM 'DELIMITER |'` 直接解析报 1064（`near 'DELIMITER |'`）。`scripts/mysql-regress-sample.sh` 的 `^delimiter` 正则原为大小写敏感，导致 `DELIMITER |;` 行泄漏成样本行 | **不把 DELIMITER 塞进 SQL parser**（仍 Syntax 拒绝）；修复切分器：`--delimiter`/`DELIMITER` 正则加 `(?i)`、clean 阶段兜底排除行首 `DELIMITER` 残留；committed 快照仅将该误判行 `DELIMITER |` 的 verdict 从 `ok` 改为服务端实测 `syntax-error`（1064/42000 通用消息），保持 4,557 行与 spec 5,224 行不变；脚本重生成时会自然排除该客户端命令行（并正确合并 having.test 的 `CREATE FUNCTION … END;` 块） |

**AST / canonical / 词法细节**：

- `Statement` 新增 21 个变体：`Prepare/Execute/Deallocate/AnalyzeTable/Flush/
  Use/Call/Do/LoadData/Grant/GrantProxy/GrantRole/TruncateTable/CheckTable/
  LockTables/UnlockTables/Begin/Commit/Rollback/Savepoint/ReleaseSavepoint`，
  全部纳入 `Statement::is_parsed()`；`src/lowering/my.rs` 穷尽 `statement_kind`
  补全并保持显式 `Unsupported` 兜底（不扩 lowering）。
- AST 镜像上游节点：`PrepareStmt`/`ExecuteStmt`/`DeallocateStmt`/
  `AnalyzeTableStmt`/`FlushStmt`/`UseStmt`/`CallStmt`/`DoStmt`/`LoadDataStmt`/
  `GrantStmt`/`GrantProxyStmt`/`GrantRoleStmt`/`TruncateTableStmt`/
  `LockTablesStmt`/`UnlockTablesStmt`/`BeginStmt`/`CommitStmt`/`RollbackStmt`/
  `SavepointStmt`/`ReleaseSavepointStmt` 及全部子节点/枚举；`CheckTableStmt`
  为 MySQL 26.10 精确扩展自建镜像；`LOCK TABLES` 别名与 `FLUSH FOR EXPORT/
  CHANNEL`、`BeginStmt.read_write` 为 MySQL 语法补字段；所有顶层语句带
  `offset`（关键字起点）。
- canonical unparse：所有新语句按字段重建；归一规则包括 `DROP PREPARE` →
  `DEALLOCATE PREPARE`、`LOCAL` → `NO_WRITE_TO_BINLOG`、`FLUSH TABLES` /
  `CHECK TABLES` / `TRUNCATE TABLE` 恒带复数/关键字、`CALL p` → `CALL p()`、
  `LOCK TABLE` → `LOCK TABLES`、`LOCK t a READ` → `t AS a READ`、事务特征
  逗号列表归一顺序、`START TRANSACTION` 无特征/`BEGIN WORK` → `BEGIN`；
  `CONVERT(expr USING charset)` 以 `FuncCallExpr` 重建；`GRANT` 用户/角色
  按需引号、动态权限名裸写；`LOAD DATA` 全字段（含 `DEFINED NULL BY`/
  `OPTIONALLY ENCLOSED` 顺序）重建；`KEYWORDS` 反引号集合同步 40 片新词法
  化关键字。
- 词法新增 token 映射：`PREPARE/EXECUTE/DEALLOCATE/FLUSH/USE/CALL/DO/LOAD/
  TRUNCATE/GRANT/LOCK/UNLOCK/START/ROLLBACK/BEGIN/COMMIT/SAVEPOINT/RELEASE/
  WORK/CHAIN/NO/READ/WRITE/ONLY/CONSISTENT/SNAPSHOT/CAUSAL/CONSISTENCY/
  PESSIMISTIC/OPTIMISTIC/TRANSACTION/PRIVILEGES/STATUS/HOSTS/LOGS/PLUGINS/
  RELAY/FOR/CHANNEL/TIDB/OPTIMIZER_COSTS/USER_RESOURCES/CLIENT_ERRORS_SUMMARY/
  HISTOGRAM/BUCKETS/TOPN/CMSKETCH/DEPTH/WIDTH/SAMPLES/SAMPLERATE/PREDICATE/
  INCREMENTAL/…/GRANT 权限族/REQUIRE 族/LOAD DATA 族/FAST/CHANGED/UPGRADE/
  EXPORT/PASSWORD/IDENTIFIED 等`；新增 token 声明 `WORK/RELAY/CHANNEL/
  OPTIMIZER_COSTS/USER_RESOURCES/FAST/CHANGED/UPGRADE/EXPORT`；非保留字加入
  `UnReservedKeyword`（保留字集按探针保持：`USE/ANALYZE/CALL/LOAD/GRANT/LOCK/
  UNLOCK/RELEASE/CHECK/BINARY/INFILE/LINES/…/OPTIMIZER_COSTS` 裸列名仍
  1064）；`SLAVE` 映射后 `ShowStmt` 的 `Replica: "SLAVE"` 臂显式 Syntax 拒绝
  以维持 26.10 `SHOW SLAVE STATUS` 1064；`OPTIONALLY ENCLOSED BY` 合并为上游
  `optionallyEnclosedBy` token；`CONVERT(... USING ...)` 仍是既有 `convert_`
  token 的表达式规则。
- 冲突清理：`ExplainFormatType` 删除 7 个与 `Identifier` 重叠且无动作的显式
  备选（`TRADITIONAL/JSON/DOT/BRIEF/VERBOSE/TRUE_CARD_COST/TIDB_JSON`），
  由 `Identifier` 覆盖（lex 载荷不变），bison reduce/reduce 冲突 84 → **0**。
- 未决/后续：`LOAD XML`、`LOAD DATA CONCURRENT`、`CHECKSUM TABLE`、
  `REPAIR TABLE`、`OPTIMIZE TABLE`、`REVOKE` 及 `SELECT`/`CREATE`/`DROP`/
  `INSERT` 等其余 200 条 regress 缺口保持后续片处理；`ANALYZE` 多表 histogram
  语法接受（运行期单表限制由上层执行）；`CREATE TABLE…SELECT IGNORE/
  REPLACE` 保持既有拒绝消息。

### 3.23 regress 剩余 200 条缺口逐族转正片（2026-12-16 第四十一片，regress gap 200 → 0）

片 41 把 `tests/corpus/my_regress_sample.json`（MySQL 26.10 mysql-test 9 文件
4,557 条）中剩余 **200 条**「MySQL 语法有效但本仓拒绝」的真实 SQL 按族全部
转正；初始缺口分布：`SELECT` 71、`CREATE` 58、`DROP` 30、`(SELECT` 14、
`INSERT` 14、`SET` 7、`UPDATE` 3、`((SELECT` 1、`ALTER` 1、`DELETE` 1。
本片后 **200 → 0**，硬错位保持 **0**、mismatch 保持 **0**。对齐终态：

- `my_regress_align`：total=4,557，双接受 4,320 → **4,520**，双拒绝 **37**
  （generic=37 / exact=0 / mismatch=0），prepare-valid=0，**本仓缺口
  200 → 0**，**硬错位=0**；
- `my_oracle_align` 不变：total=667 / 双接受=629 / 双拒绝=35（generic=35 /
  exact=0 / mismatch=0）/ prepare-valid=3（接受 3 / 缺口 0）/ 本仓缺口=0 /
  硬错位=0；
- `my_corpus`：667 distinct，checked=630，gaps=37（快照未变，无需
  `UPDATE_GAPS=1`）；
- `spec_mysql_alignment`：**rows=5,224**，raw_syntax=72，prepared=3，
  exact=0，generic=72，mismatch=0（全绿）。

MySQL 26.10 行为边界全部用 `scripts/mysql-probe.sh`（mysql:latest = 26.10.0）
与持久容器探针逐族确认；官方 `sql/sql_yacc.yy` 仅作行为只读参考、不复制
GPLv2 产生式；语法保持 TiDB v8.5 派生（本片新增 40 条精确扩展规则）。

| 族 | MySQL 26.10 探针边界 | 本片实现（parser_adapt.y / lexer / ast / unparse） |
|---|---|---|
| 字符集 introducer / 字面量 | `_latin1'…'`、`_LATIN1 '…'`（introducer 与字面量间允许空白）接受；`_koi8r x'…'`、`_binary x'…'`、`_utf8mb4 0x…` 接受；COLLATE 后缀接受；未知 `_foo` 与不带字面量的 `_latin1`/`_binary` 仍是普通标识符 | 词法 `underscoreCS_`：已知字符集名（`SHOW CHARACTER SET` 41 个，含 `latin1/koi8r/gb2312/binary/utf8mb4/ascii/ucs2/utf16/utf32/…`）+ 前瞻（跳过空白/注释）为字符串或 hex/bit 字面量才成立，否则回落标识符；charset 名 Lower 存入 `Value::Introduced{charset,value}`；`Literal: UNDERSCORE_CHARSET string/hex` 直译；canonical `_latin1'…'` / `_koi8r 0x…`（hex 统一大写 `0x`） |
| CAST / CONVERT / BINARY | `CAST(expr AS CHAR[(n)] [CHARACTER SET cs|CHARSET cs|BINARY])`、`CAST(... AS NCHAR[(n)])`、`CAST(... AS NATIONAL CHAR…)`、`CAST("A" AS BINARY)` 接受；`CAST(a AS FLOAT(54))` 语法接受（执行期 1426）；`CAST(-1 AS UNSIGNED)` 接受；`BINARY 'a'` 接受 | `CastType` 增加 `CHARACTER SET/CHARSET/BINARY`、`NCHAR`、`NATIONAL`；`CastType FLOAT` 不再拒 `p>=54`，AST 归一到 `Double`/`Float`（输入精度不入 AST）；`BINARY SimpleExpr` 产出 `FuncCastExpr{CastBinaryOperator}`（canonical `BINARY a`，优先级按一元）；`explicit_charset` 校验与 canonical `CHARACTER SET cs` 重建 |
| 列类型 charset / 列属性 | `binary(4)`/`char(4) character set koi8r`/`varchar(n) charset …`/`text CHARACTER SET`/`ENUM`·`SET` charset/`ASCII|UNICODE|BYTE` 接受；列 `COLLATE utf8mb4_0900_as_cs`、`ON UPDATE CURRENT_TIMESTAMP`、`DEFAULT "hello"` 接受 | `FieldType` 新增 `charset`/`collate`，`StringType`/`Char`/`NChar`/`Varchar`/`Text`/`ENUM`/`SET`/`LONG` 接 `OptBinary`/`OptCharsetWithOptBinary`；`binary` 在无 charset 时仍表示类型名，有 charset 时作为属性（unparse 防混用）；`ColumnOption` 新增 `Collate`/`OnUpdate`/`Visible`/`Invisible` 与 `str_value`；`NowSymOptionFraction` 直译 `CURRENT_TIMESTAMP/CURRENT_DATE/LOCALTIME/…`；双引号默认值归一单引号字符串 |
| 超 i64 整数字面量 | `9223372036854775808`、`14632475938453979136`、`18446744073709551615`、`999999999999999999999999999999`、`-9223372036854775808` 语法接受 | 词法 `LexLit::BigInt(String)`：十进制 `i64` 溢出保留原文不截断；`Value::BigInt(String)` 贯穿 AST/unparse；`bison_glue` 产出 `Item::BigInt`；负号仍为 `UnaryOperationExpr`（操作数保留绝对值原文）；lowering 对 BigInt 显式 Unsupported 兜底 |
| CREATE/DROP DATABASE·SCHEMA·USER | `CREATE DATABASE|SCHEMA [IF NOT EXISTS] db [DEFAULT CHARACTER SET [=] cs / DEFAULT COLLATE [=] c / DEFAULT ENCRYPTION [=] 'Y']` 接受；`DROP DATABASE|SCHEMA [IF EXISTS] db` 接受；`CREATE USER [IF NOT EXISTS] u[@h] … [REQUIRE …]`、`DROP USER [IF EXISTS] u` 接受 | 新增/直译 `CreateDatabaseStmt`/`DropDatabaseStmt`/`DatabaseOption`（charset/collate/encryption）与 `CreateUserStmt`/`DropUserStmt`；`SCHEMA` 语法别名归一 `DATABASE`；`UserSpecList`/`Require*`/`ConnectionOptions` 复用上游结构；canonical 数据库选项 `DEFAULT CHARACTER SET = cs`、用户名/主机按需单引号 |
| PROCEDURE / FUNCTION / TRIGGER | 单语句体：`CREATE PROCEDURE p() DELETE …`/`SELECT … UNION …` 接受；`CREATE FUNCTION f() RETURNS type RETURN expr` 接受；`CREATE TRIGGER tr BEFORE|AFTER INSERT|UPDATE|DELETE ON t FOR EACH ROW stmt` 接受；`BEGIN … END` 复合体在 regress 片段中为 1064 | `CreateProcedureStmt` 收窄为 `name() ProcedureStatementStmt`（单语句）；新增 `CreateFunctionStmt`/`DropFunctionStmt`/`CreateTriggerStmt` 及 `TriggerTime`/`TriggerEvent`；`DropProcedureStmt` 直译；旧 TiDB 复合过程子规则（`ProcedureBlockContent`/`ProcedureDecl`/…）变为不可达（生成物减少 76 个旧动作函数）；`RETURN/BEFORE/EACH` 按 26.10 保留字、`RETURNS` 仍可作标识符；canonical `CREATE FUNCTION … RETURNS INT RETURN …`、触发器恒带 `FOR EACH ROW` |
| SELECT 选项 / SELECT INTO / 括号集合运算 / HAVING / 锁子句 | `SQL_CALC_FOUND_ROWS`、`SQL_SMALL_RESULT`、`SQL_BIG_RESULT`、`SQL_BUFFER_RESULT` 接受；`SELECT … INTO OUTFILE 'x' [FIELDS…] [LINES…]`/`DUMPFILE 'x'`/`@v`/裸变量 中置与尾部接受（输出/变量目标按执行语义）；`SELECT a FROM t1 INTO @v` 尾部接受；非尾集合操作数带尾部 INTO 或 ORDER/LIMIT 为 1064；`HAVING` 可无 `GROUP BY`（WHERE 之后）接受；`FOR UPDATE/SHARE [OF tbl,…] [NOWAIT|WAIT n|SKIP LOCKED]`、`LOCK IN SHARE MODE` 在查询/子查询中接受 | `SelectStmtOpts` 增 4 bool（重复选项合并）；`SelectStmt` 增 `select_into`/`select_into_trailing`/`lock_info`；`SelectIntoOption`→`SelectIntoClause`（OUTFILE Fields/Lines、DUMPFILE、IntoVarList Identifier/`@var`）；删除 `SelectStmtBasic` 的 HAVING 并移到直接 `SelectStmt` 的 WHERE/GROUP 之后；mid-INTO 语法规则 `SelectStmtBasic SelectIntoClause FROM …`；`SetOprClause` 对非尾操作数 `select_into_trailing=false` 才能通过（拒绝 exact MySQL 1064 面：`SELECT … FROM t INTO … UNION …`）；锁子句完整 8 臂 + `OfTablesOpt`，`SelectLockInfo` 存 `FOR UPDATE/SHARE`/`LOCK IN SHARE MODE` 与 wait/no-wait/skip-locked；canonical mid-INTO 在 FROM 前、尾部在句末 |
| DML upsert / 行别名 / 表达式赋值 / DEFAULT / ESCAPE | `ON DUPLICATE KEY UPDATE … VALUES(col)`、`VALUES(x)` 表达式接受；`INSERT … VALUES() AS f2 ON DUPLICATE …` 行别名接受；`@var := expr` 在 SET/UPDATE/DELETE/INSERT/SELECT 表达式中接受；`DEFAULT(col)`、`LIKE … ESCAPE <expr>` 接受 | `Value::ValuesExpr` + `Expr::ValuesExpr`（`SimpleIdent`），`DefaultExpr` 增列名 `name`；新增 `RowAliasOpt`（空 / `AS Identifier`），`InsertStmt.row_alias`，两条 `InsertValues` 规则加 RowAliasOpt；`VariableExpr.value: Option<Box<Expr>>`，`Expression: @var := Expression` 直译；`PatternLikeOrIlikeExpr.escape_expr: Option<Box<Expr>>` 存任意 SimpleExpr；canonical `VALUES(col)`、`DEFAULT(col)`、`@a := 1`（带空格）、`VALUES (…) AS alias`、`LIKE … ESCAPE <expr>` |
| SET TRANSACTION / 隔离级别 | `SET [GLOBAL|SESSION] TRANSACTION ISOLATION LEVEL READ COMMITTED|READ UNCOMMITTED|REPEATABLE READ|SERIALIZABLE`、`SET [GLOBAL|SESSION] TRANSACTION READ ONLY|READ WRITE` 接受；`READ ONLY AS OF` 语法为 26.10 扩展，本仓保持显式 Syntax 拒绝 | 直译 `SetStmt` 三条 `TRANSACTION` 规则 + `TransactionChars/TransactionChar/IsolationLevel` 11 臂；AST 归一成 `SetStmt` 变量赋值：`tx_isolation` = `'READ-COMMITTED'|'REPEATABLE-READ'|'SERIALIZABLE'|'UNCOMMITTED'`、`tx_read_only` = `'0'|'1'`；普通 `SET TRANSACTION` 改名 `tx_isolation_one_shot`；`READ ONLY AS OF` 显式纯拒绝 Syntax（`SET TRANSACTION READ ONLY AS OF`） |
| 关键字函数 / DDL 扩展 | `HOUR/MINUTE/SECOND/DATE/IF/INTERVAL/ISNULL/REPLACE/REVERSE/…` 关键字函数接受；`INTERVAL(N,N1,…)` 标量函数接受；`ALTER TABLE … DISABLE|ENABLE KEYS`、`TEMPORARY TABLE`（CREATE/DROP/LIKE/CTAS）、`USE/IGNORE/FORCE INDEX/KEY [FOR JOIN|ORDER BY|GROUP BY]`、`FULLTEXT [KEY]`、8 个空间类型、`ENGINE=MERGE UNION=(t1,t2)`、`GENERATED … INVISIBLE`、括号 CTAS、派生表列别名 `der(y)`、`CREATE TABLE … AS SELECT` 接受 | `FunctionCallKeyword` 白名单扩至 HOUR/MINUTE/SECOND/DATE/IF/INTERVAL/ASCII/CHARSET/…；`INTERVAL(` 在词法按标识符放行避免与 INTERVAL 算术冲突；`AlterTableType::DisableKeys/EnableKeys`；`TemporaryKeyword` 字段贯通 Create/Drop Table；`TableName.index_hints` + `IndexHintType/Scope` 与 `IndexHintListOpt`；`IndexDefType::Fulltext`；`FieldTypeTp` 增 8 空间类型；`TableOptionType::Union` + `table_names`；`ColumnOptionType::Visible/Invisible`；新括号 CTAS 规则 `CreateTableStmt: CREATE OptTemporary TABLE IfNotExists TableName SubSelect SetOpr SubSelect OrderByOptional SelectStmtLimitOpt OnCommitOpt`；`TableAsName` 增 `Identifier '(' IdentList ')'`/`AS` 变体，`TableSource.as_col_names` |
| DDL/词法冲突与拒绝面 | `RETURN/BEFORE/EACH/FULLTEXT` 裸标识符为 1064；`RETURNS/GEOMETRY/POINT/ISOLATION/LEVEL/COMMITTED` 仍可裸写；`CAST(a AS FLOAT(10,2))`/`DROP TABLE` 为 Syntax；`CAST(a AS VECTOR(3))` 为既有 Unsupported；非尾集合操作数 ORDER/LIMIT/INTO 为 Syntax | 新增 token 映射及保留字边界按探针；`RETURN/BEFORE/EACH` 移出 `UnReservedKeyword`，`RETURNS/空间类型/isolation 族` 保留经 `UnReservedKeyword` 可作标识符；`CAST`/`DROP`/`SET` 等既有语法拒绝保持；补 `WAIT` 词法映射；`KEYWORDS` 反引号集合同步新增词 |

**AST / canonical / 词法细节**：

- `Statement` 新增 9 个变体：`CreateDatabase/DropDatabase/CreateUser/DropUser/CreateProcedure/DropProcedure/CreateFunction/DropFunction/CreateTrigger`，全部纳入 `Statement::is_parsed()`；`src/lowering/my.rs` 对新增 `Statement`/`Expr`（`ValuesExpr`）与 `Value::BigInt/Introduced` 补显式 `Unsupported` 兜底并保持 `unified_ir_channels` 绿（不扩 lowering）。
- AST 镜像/精确扩展：`SelectStmt` 增 `select_into: Option<SelectIntoOption>`、`select_into_trailing: bool`、`lock_info: Option<SelectLockInfo>`；`SelectStmtOpts` 增 `sql_small_result/sql_big_result/sql_buffer_result/calc_found_rows`；`SelectIntoType`（Outfile/Dumpfile/Variables）、`SelectLockType`（ForUpdate/ForShare/LockInShareMode）与 `SelectLockInfo`；`Value::{BigInt(String), Introduced{charset,value}}`；`Expr::ValuesExpr`、`DefaultExpr.name`、`VariableExpr.value`、`PatternLikeOrIlikeExpr.escape_expr`；`FieldType::{charset,collate}` 与 8 个空间 `FieldTypeTp`；`ColumnOption::{str_value, ...}` + Collate/OnUpdate/Visible/Invisible；`IndexDefType::Fulltext`；`AlterTableType::DisableKeys/EnableKeys`；`TemporaryKeyword`；`TableOptionType::Union`/`TableName.index_hints`；`InsertStmt.row_alias`；`TableSource.as_col_names`；新增 `DatabaseOption`/`CreateDatabaseStmt`/`DropDatabaseStmt`/`CreateUserStmt`/`DropUserStmt`/`CreateProcedureStmt`/`DropProcedureStmt`/`CreateFunctionStmt`/`DropFunctionStmt`/`CreateTriggerStmt` 与 `TriggerTime`/`TriggerEvent`；全部带 `offset` 的顶层语句记录关键字起点。
- canonical unparse 归一规则：`_charset'…'`（字符串无空格；hex 用空格 + `0x` 大写）、BigInt 原样数字；`BINARY expr` 按一元优先级；CAST/类型 charset 统一 `CHARACTER SET cs`（`CHARSET` 输入归一）、`NATIONAL CHAR` 归一 `CHAR`；`DEFAULT(col)`/`VALUES(col)`；变量赋值 `@a := 1`（变量名简单时裸写，不再反引号化）；`SET TRANSACTION` 归一为 `SET [GLOBAL] tx_isolation = '…'` / `SET tx_isolation_one_shot = '…'` / `SET tx_read_only = '0|1'`；`CREATE USER` 双引号/裸输入归一单引号且 username/host 均按需引用；`CREATE SCHEMA`→`CREATE DATABASE`、`DROP SCHEMA`→`DROP DATABASE`；`ALTER TABLE … DISABLE/ENABLE KEYS`；临时表关键字、`UNION = (t1, t2)`、`FULLTEXT KEY …`、空间类型、`GENERATED ALWAYS AS (…) VIRTUAL INVISIBLE`、`CREATE TABLE … AS (SELECT …) UNION (…)`、派生列别名 `der(y)`、索引提示 `IGNORE INDEX (PRIMARY)`（`primary` 归一 `PRIMARY` 且裸写）、`TEMPORARY TABLE` CTAS 归一无 `AS`（与上游 AST 字段一致，括号 CTAS 带 `AS` 以可重解析）；`SELECT INTO` 中置/尾部位置按 `select_into_trailing` 区分；`FOR UPDATE/SHARE` 重建 `OF`/`NOWAIT`/`WAIT n`/`SKIP LOCKED`；`INSERT … AS alias`；`LIKE … ESCAPE expr`；`NOW`/日期函数名与 `INTERVAL(…)` 标量函数按 `FuncCallExpr` 原始形态重建；`Statement` 新变体全部按字段输出并在 `KEYWORDS` 反引号集合补入片 41 新词。
- 冲突/规模：新增 40 条产生式（§4.41），bison **0 shift/reduce、0 reduce/reduce 冲突**；`scripts/regen.sh --check my` 字节一致；旧 `yyaction_*` 2,031 → 1,995（+40 新规则、−76 旧过程复合体/被替换规则）；`TODO(adapt)` 712 → **593**；纯拒绝动作函数 216 → **189**（§5）。
- 未决/后续：本片目标 `my_regress_align` 本仓缺口 **0**、硬错位 **0**、mismatch **0** 已达成；`my_oracle_align` 保持 667/629/35/3/gap 0/hard 0；剩余的 MySQL 功能扩面（存储过程复合体、完整 LOAD XML/CONCURRENT、其它未命中 oracle 的语法）不在本片范围；`SELECT INTO` 的 outfile/变量执行语义由 lowering/上层处理（本仓只语法+AST+canonical）。

## 4. 已直译账本（590 臂 = 上片 539 + DDL 剩余 + 变量/参数片 51）

编号：`yyn / 用户号`；产生式文本取生成注释；`adapted 行`为该行加入账本时的
语法行号快照（后续片插入动作会移动行号；以生成注释里的行号为准）。

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 562 / 561 | `EmptyStmt: %empty` | 6866 |
| 743 / 742 | `Field: '*'` | 8542 |
| 746 / 745 | `Field: Expression FieldAsNameOpt` | 8580 |
| 747 / 746 | `FieldAsNameOpt: %empty` | 8600 |
| 750 / 749 | `FieldAsName: "AS" Identifier` | 8613 |
| 752 / 751 | `FieldAsName: "AS" "string literal"` | 8623 |
| 753 / 752 | `FieldList: Field` | 8634 |
| 754 / 753 | `FieldList: FieldList ',' Field` | 8657 |
| 758 / 757 | `HavingClause: %empty` | 8717 |
| 760 / 759 | `AsOfClauseOpt: %empty` | 8738 |
| 1378 / 1377 | `Literal: "FALSE"` | 9947 |
| 1379 / 1378 | `Literal: "NULL"` | 9959 |
| 1380 / 1379 | `Literal: "TRUE"` | 9971 |
| 1381 / 1380 | `Literal: "floating-point literal"` | 9983 |
| 1382 / 1381 | `Literal: "decimal literal"` | 10002 |
| 1383 / 1382 | `Literal: "integer literal"` | 10021 |
| 1390 / 1389 | `StringLiteral: "string literal"` | 10133 |
| 1391 / 1390 | `StringLiteral: StringLiteral "string literal"` | 10146 |
| 1405 / 1404 | `OrderByOptional: %empty` | 10352 |
| 1423 / 1422 | `SimpleIdent: Identifier` | 10544 |
| 1424 / 1423 | `SimpleIdent: Identifier '.' Identifier` | 10558 |
| 1425 / 1424 | `SimpleIdent: Identifier '.' Identifier '.' Identifier` | 10574 |
| 1652 / 1651 | `TableName: Identifier` | 12376 |
| 1653 / 1652 | `TableName: Identifier '.' Identifier` | 12385 |
| 1689 / 1688 | `SelectStmtBasic: "SELECT" SelectStmtOpts SelectStmtFieldList HavingClause` | 12692 |
| 1691 / 1690 | `SelectStmtFromTable: SelectStmtBasic "FROM" TableRefsClause WhereClauseOptional SelectStmtGroup HavingClause WindowClauseOptional` | 12757 |
| 1692 / 1691 | `TableSampleOpt: %empty` | 12816 |
| 1704 / 1703 | `SelectStmt: SelectStmtBasic WhereClauseOptional SelectStmtGroup OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption` | 12932 |
| 1706 / 1705 | `SelectStmt: SelectStmtFromTable OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption` | 13024 |
| 1717 / 1716 | `WindowClauseOptional: %empty` | 13218 |
| 1776 / 1775 | `TableRefsClause: TableRefs` | 13684 |
| 1777 / 1776 | `TableRefs: EscapedTableRef` | 13703 |
| 1778 / 1777 | `TableRefs: TableRefs ',' EscapedTableRef` | 13731 |
| 1783 / 1782 | `TableFactor: TableName PartitionNameListOpt TableAsNameOpt AsOfClauseOpt IndexHintListOpt TableSampleOpt` | 13796 |
| 1786 / 1785 | `PartitionNameListOpt: %empty` | 13859 |
| 1788 / 1787 | `TableAsNameOpt: %empty` | 13880 |
| 1790 / 1789 | `TableAsName: Identifier` | 13892 |
| 1791 / 1790 | `TableAsName: "AS" Identifier` | 13903 |
| 1807 / 1806 | `IndexHintListOpt: %empty` | 14032 |
| 1840 / 1839 | `SelectStmtLimitOpt: %empty` | 14399 |
| 1851 / 1850 | `SelectStmtOpts: %empty` | 14539 |
| 1860 / 1859 | `SelectStmtFieldList: FieldList` | 14681 |
| 1861 / 1860 | `SelectStmtGroup: %empty` | 14699 |
| 1863 / 1862 | `SelectStmtIntoOption: %empty` | 14716 |
| 1869 / 1868 | `SelectLockOpt: %empty` | 14820 |
| 2283 / 2282 | `StatementList: Statement` | 17653 |
| 2284 / 2283 | `StatementList: StatementList ';' Statement` | 17675 |
| 2494 / 2493 | `WhereClauseOptional: %empty` | 19409 |

WHERE 片新增 31 臂（`adapted 行`取生成注释）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 274 / 273 | `NotSym: not2`（`$$ = "NOT"`） | 4310 |
| 670 / 669 | `Expression: Expression logOr Expression` | 7824 |
| 672 / 671 | `Expression: Expression logAnd Expression` | 7850 |
| 673 / 672 | `Expression: "NOT" Expression` | 7866 |
| 692 / 691 | `ExpressionList: Expression` | 8000 |
| 693 / 692 | `ExpressionList: ExpressionList ',' Expression` | 8008 |
| 703 / 702 | `BoolPri: BoolPri IsOrNotOp "NULL"` | 8087 |
| 704 / 703 | `BoolPri: BoolPri CompareOp PredicateExpr` | 8112 |
| 708–715 | `CompareOp: ">=" / '>' / "<=" / '<' / "!=" / "<>" / "=" / "<=>"` | 8154–8204 |
| 716 / 715 | `BetweenOrNotOp: "BETWEEN"` | 8229 |
| 717 / 716 | `BetweenOrNotOp: NotSym "BETWEEN"` | 8236 |
| 718 / 717 | `IsOrNotOp: "IS"` | 8245 |
| 719 / 718 | `IsOrNotOp: "IS" NotSym` | 8252 |
| 720 / 719 | `InOrNotOp: "IN"` | 8261 |
| 721 / 720 | `InOrNotOp: NotSym "IN"` | 8268 |
| 722 / 721 | `LikeOrNotOp: "LIKE"` | 8277 |
| 723 / 722 | `LikeOrNotOp: NotSym "LIKE"` | 8284 |
| 731 / 730 | `PredicateExpr: BitExpr InOrNotOp '(' ExpressionList ')'` | 8348 |
| 733 / 732 | `PredicateExpr: BitExpr BetweenOrNotOp BitExpr "AND" PredicateExpr` | 8393 |
| 734 / 733 | `PredicateExpr: BitExpr LikeOrNotOp SimpleExpr LikeOrIlikeEscapeOpt` | 8426 |
| 741 / 740 | `LikeOrIlikeEscapeOpt: %empty`（`$$ = "\\"`） | 8523 |
| 742 / 741 | `LikeOrIlikeEscapeOpt: "ESCAPE" "string literal"` | 8531 |
| 1443 / 1442 | `SimpleExpr: '(' Expression ')'` | 10727 |
| 2493 / 2492 | `WhereClause: "WHERE" Expression` | 19397 |

外加两处既有臂的 WHERE 接线（非新增规则）：`SelectStmt`（1704）与
`SelectStmtFromTable`（1691）把 `WhereClauseOptional` 的 `Item::Expr`
写入 `SelectStmt.where_clause`；空臂仍为 `Item::Empty`。

ORDER/LIMIT 片新增 18 臂（另 10 臂改为显式拒绝，见 §5；2 个既有 wrapper
拒绝臂 `OrderByOptional: OrderBy` / `SelectStmtLimitOpt: SelectStmtLimit`
改为直通上传，故计入已直译）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 659 / 658 | `LengthNum: NUM`（`getUint64FromNUM`） | 7713 |
| 1395 / 1394 | `OrderBy: "ORDER" "BY" ByList` | 10209 |
| 1396 / 1395 | `ByList: ByItem` | 10227 |
| 1397 / 1396 | `ByList: ByList ',' ByItem` | 10243 |
| 1398 / 1397 | `ByItem: Expression`（整数 → `PositionExpr`，`NullOrder:true`） | 10269 |
| 1399 / 1398 | `ByItem: Expression Order` | 10286 |
| 1400 / 1399 | `Order: "ASC"` | 10314 |
| 1401 / 1400 | `Order: "DESC"` | 10321 |
| 1406 / 1405 | `OrderByOptional: OrderBy`（直通上传） | 10361 |
| 1461 / 1460 | `DistinctOpt: "ALL"`（`$$ = false`） | 10982 |
| 1462 / 1461 | `DistinctOpt: DistinctKwd`（`$$ = true`） | 10989 |
| 1828 / 1827 | `LimitOption: LengthNum` | 14263 |
| 1836 / 1835 | `SelectStmtLimit: "LIMIT" LimitOption` | 14311 |
| 1837 / 1836 | `SelectStmtLimit: "LIMIT" LimitOption ',' LimitOption` | 14331 |
| 1838 / 1837 | `SelectStmtLimit: "LIMIT" LimitOption "OFFSET" LimitOption` | 14360 |
| 1841 / 1840 | `SelectStmtLimitOpt: SelectStmtLimit`（直通上传） | 14408 |
| 1843 / 1842 | `SelectStmtOpt: DistinctOpt`（`Distinct`/`ExplicitAll`） | 14429 |
| 1852 / 1851 | `SelectStmtOpts: SelectStmtOptsList` | 14550 |
| 1853 / 1852 | `SelectStmtOptsList: SelectStmtOptsList SelectStmtOpt`（合并 + ALL/DISTINCT 互斥） | 14559 |

外加既有臂接线：`SelectStmt`（1704）写入 `OrderBy`/`Limit`（`$4`/`$5`）；
`SelectStmtFromTable` 形态（1706）写入 `$2`/`$3`；`SelectStmtBasic`（1689）
沿用 `SelectStmtOpts.Distinct → SelectStmt.distinct`。

JOIN 片新增 6 臂（另 11 臂改为纯拒绝、4 条新增拒绝规则，见 §5）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 1782 / 1781 | `TableRef: JoinTable`（直通上传 `*ast.Join`/`*ast.TableSource`） | 13786 |
| 1818 / 1817 | `JoinTable: TableRef CrossOpt TableRef`（`CrossJoin`，无 ON/USING） | 16505 |
| 1819 / 1818 | `JoinTable: TableRef CrossOpt TableRef "ON" Expression` | 16539 |
| 1820 / 1819 | `JoinTable: TableRef CrossOpt TableRef "USING" '(' ColumnNameList ')'` | 16575 |
| 1821 / 1820 | `JoinTable: TableRef JoinType OuterOpt "JOIN" TableRef "ON" Expression` | 16619 |
| 1822 / 1821 | `JoinTable: TableRef JoinType OuterOpt "JOIN" TableRef "USING" '(' ColumnNameList ')'` | 16664 |
| 1823 / 1822 | `JoinTable: TableRef "NATURAL" "JOIN" TableRef` | 16717 |
| 1824 / 1823 | `JoinTable: TableRef "NATURAL" JoinType OuterOpt "JOIN" TableRef` | 16752 |
| 1825 / 1824 | `JoinTable: TableRef "STRAIGHT_JOIN" TableRef` | 16796 |
| 1826 / 1825 | `JoinTable: TableRef "STRAIGHT_JOIN" TableRef "ON" Expression` | 16831 |
| 1827 / 1826 | `JoinTable: TableRef "STRAIGHT_JOIN" TableRef "USING" '(' ColumnNameList ')'` | 16868 |
| 2941 / 2940 | `JoinTable: TableRef fullJoin OuterOpt "JOIN" TableRef "ON" Expression`（adapt 扩展） | 27360 |
| 2942 / 2941 | `JoinTable: TableRef fullJoin OuterOpt "JOIN" TableRef "USING" '(' ColumnNameList ')'`（adapt 扩展） | 27396 |
| 1828 / 1827 | `JoinType: "LEFT"`（`LeftJoin`） | 16915 |
| 1829 / 1828 | `JoinType: "RIGHT"`（`RightJoin`） | 16922 |

外加 JOIN 片字段接线（非新增规则）：`TableRefs`（1777/1778）与
`TableFactor`（1783）写入 `Join.offset` / `TableSource.offset`；
JOIN/DML 扩展片起 `USING`/`NATURAL`/`STRAIGHT_JOIN` 7 个旧拒绝备选全部
转直译，并新增 2 条 FULL JOIN 产生式；`FULL` 的词法判定在词法器
（见 §3.11 / §7），其余位置仍是 `full`。
`CrossOpt`（`JOIN` / `CROSS JOIN` / `INNER JOIN`）与 `OuterOpt`
上游无动作，保持默认直通；`Tp` 由 `JoinType` 决定，`CrossOpt` 分支恒为
`CrossJoin`。

GROUP/HAVING/聚合片新增 16 臂（另 4 臂改为纯拒绝，见 §5）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 755 / 754 | `WithRollupClause: %empty`（`$$ = false`） | 8693 |
| 756 / 755 | `WithRollupClause: "WITH" "ROLLUP"`（`$$ = true`） | 8700 |
| 757 / 756 | `GroupByClause: "GROUP" "BY" ByList WithRollupClause` | 8709 |
| 759 / 758 | `HavingClause: "HAVING" Expression` | 8748 |
| 1463 / 1462 | `DefaultFalseDistinctOpt: %empty`（`$$ = false`） | 11020 |
| 1467 / 1466 | `BuggyDefaultFalseDistinctOpt: DefaultFalseDistinctOpt`（直通） | 11039 |
| 1468 / 1467 | `BuggyDefaultFalseDistinctOpt: DistinctKwd "ALL"`（`$$ = true`） | 11047 |
| 1563 / 1562 | `SumExpr: "AVG" '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 11544 |
| 1574 / 1573 | `SumExpr: builtinCount '(' Expression ')' OptWindowingClause` | 11685 |
| 1575 / 1574 | `SumExpr: builtinCount '(' '*' ')' OptWindowingClause` | 11710 |
| 1577 / 1576 | `SumExpr: builtinMax '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 11758 |
| 1578 / 1577 | `SumExpr: builtinMin '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 11797 |
| 1579 / 1578 | `SumExpr: builtinSum '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 11836 |
| 1749 / 1748 | `OptWindowingClause: %empty`（`$$ = nil`） | 13691 |
| 1862 / 1861 | `SelectStmtGroup: GroupByClause`（直通上传） | 14929 |
| 1435 / 1434 | `SimpleExpr: SumExpr`（`<expr>` 直通；替换原纯拒绝臂） | 10675 |

外加既有臂接线（非新增规则）：
`SelectStmtBasic`（1689）把 `$4 HavingClause` 写入 `SelectStmt.having`；
`SelectStmtFromTable`（1691）把 `$5 GROUP BY` / `$6 HAVING` 写入
`group_by` / `having`；无 FROM 的 `SelectStmt`（1704）把 `$3` 写入
`group_by`。空臂仍为 `Item::Empty`。

集合运算片新增 19 臂（另 5 臂改为纯拒绝，见 §5）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 1465 / 1464 | `DefaultTrueDistinctOpt: %empty`（`$$ = true`） | 11029 |
| 1865 / 1864 | `SubSelect: '(' SelectStmt ')'` | 14978 |
| 1866 / 1865 | `SubSelect: '(' SetOprStmt ')'` | 15007 |
| 1868 / 1867 | `SubSelect: '(' SubSelect ')'`（折叠多余括号） | 15050 |
| 1884 / 1883 | `SetOprStmtWoutLimitOrderBy: SetOprClauseList SetOpr SelectStmt` | 15255 |
| 1885 / 1884 | `SetOprStmtWoutLimitOrderBy: SetOprClauseList SetOpr SubSelect` | 15322 |
| 1886 / 1885 | `SetOprStmtWithLimitOrderBy: SetOprClauseList SetOpr SubSelect OrderBy` | 15411 |
| 1887 / 1886 | `SetOprStmtWithLimitOrderBy: SetOprClauseList SetOpr SubSelect SelectStmtLimit` | 15504 |
| 1888 / 1887 | `SetOprStmtWithLimitOrderBy: SetOprClauseList SetOpr SubSelect OrderBy SelectStmtLimit` | 15597 |
| 1889 / 1888 | `SetOprStmtWithLimitOrderBy: SubSelect OrderBy` | 15700 |
| 1890 / 1889 | `SetOprStmtWithLimitOrderBy: SubSelect SelectStmtLimit` | 15758 |
| 1891 / 1890 | `SetOprStmtWithLimitOrderBy: SubSelect OrderBy SelectStmtLimit` | 15816 |
| 1893 / 1892 | `SetOprClauseList: SetOprClauseList SetOpr SetOprClause`（写 `AfterSetOperator` + 拼接） | 15887 |
| 1894 / 1893 | `SetOprClause: SelectStmt` | 15943 |
| 1895 / 1894 | `SetOprClause: SubSelect` | 15959 |
| 1896 / 1895 | `SetOpr: "UNION" SetOprOpt`（`Union`/`UnionAll`） | 15995 |
| 1897 / 1896 | `SetOpr: "EXCEPT" SetOprOpt`（`Except`/`ExceptAll`） | 16017 |
| 1898 / 1897 | `SetOpr: "INTERSECT" SetOprOpt`（`Intersect`/`IntersectAll`） | 16039 |
| 2237 / 2236 | `Statement: SubSelect`（解包 + `IsInBraces=true`） | 18360 |

`SetOprStmt: SetOprStmtWoutLimitOrderBy` / `WithLimitOrderBy`、
`SetOprClauseList: SetOprClause`、`SetOprOpt: DefaultTrueDistinctOpt`、
`Statement: SetOprStmt` 均为**上游无动作**的直通产生式，依赖骨架默认
`$$ = $1` 整 union 克隆（同标签 `<statement>`/`<item>`，安全）。
`SetOprClauseList` 的 `AfterSetOperator` 写入由
`SetOprItem::set_after_set_operator` 统一处理（`Select` 写
`SelectStmt.after_set_operator`，嵌套 `SelectList` 写分组字段）。

DML 片新增 32 臂（另 22 臂改为纯拒绝，见 §5；2 个既有 wrapper 备选
`DeleteFromStmt: DeleteWithoutUsingStmt` / `UpdateStmt: UpdateStmtNoWith`
是上游无动作的 `<statement>` 直通，依赖骨架默认整 union 克隆）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 235 / 234 | `Assignment: ColumnName EqOrAssignmentEq ExprOrDefault` | 4009 |
| 236 / 235 | `AssignmentList: Assignment` | 4032 |
| 237 / 236 | `AssignmentList: AssignmentList ',' Assignment` | 4048 |
| 250 / 249 | `ColumnName: Identifier` | 4190 |
| 251 / 250 | `ColumnName: Identifier '.' Identifier` | 4204 |
| 252 / 251 | `ColumnName: Identifier '.' Identifier '.' Identifier` | 4217 |
| 253 / 252 | `ColumnNameList: ColumnName` | 4233 |
| 254 / 253 | `ColumnNameList: ColumnNameList ',' ColumnName` | 4249 |
| 255 / 254 | `ColumnNameListOpt: %empty`（`Item::ColumnNames([])`） | 4275 |
| 531 / 530 | `DeleteWithoutUsingStmt: "DELETE" … "FROM" TableName … WhereClauseOptional OrderByOptional LimitClause` | 6668 |
| 767 / 766 | `IgnoreOptional: %empty`（`$$ = false`） | 9028 |
| 1348 / 1347 | `InsertIntoStmt: "INSERT" … TableName … InsertValues OnDuplicateKeyUpdate` | 9926 |
| 1351 / 1350 | `InsertValues: '(' ColumnNameListOpt ')' ValueSym ValuesList` | 10027 |
| 1352 / 1351 | `InsertValues: '(' ColumnNameListOpt ')' SetOprStmt` | 10058 |
| 1353 / 1352 | `InsertValues: '(' ColumnNameListOpt ')' SelectStmt` | 10086 |
| 1355 / 1354 | `InsertValues: '(' ColumnNameListOpt ')' SubSelect`（置 `IsInBraces`） | 10123 |
| 1356 / 1355 | `InsertValues: ValueSym ValuesList` | 10174 |
| 1357 / 1356 | `InsertValues: SetOprStmt` | 10192 |
| 1358 / 1357 | `InsertValues: SelectStmt` | 10210 |
| 1360 / 1359 | `InsertValues: SubSelect`（置 `IsInBraces`） | 10237 |
| 1364 / 1363 | `ValuesList: RowValue` | 10293 |
| 1365 / 1364 | `ValuesList: ValuesList ',' RowValue` | 10309 |
| 1366 / 1365 | `RowValue: '(' ValuesOpt ')'` | 10335 |
| 1367 / 1366 | `ValuesOpt: %empty`（`Item::ExprList([])`） | 10344 |
| 1369 / 1368 | `Values: Values ',' ExprOrDefault` | 10354 |
| 1370 / 1369 | `Values: ExprOrDefault` | 10372 |
| 1375 / 1374 | `OnDuplicateKeyUpdate: %empty`（`Item::Empty`） | 10425 |
| 1650 / 1649 | `PriorityOpt: %empty`（`Item::Empty` = `NoPriority`） | 13050 |
| 1663 / 1662 | `QuickOptional: %empty`（`$$ = false`） | 13159 |
| 1826 / 1825 | `LimitClause: %empty`（`Item::Empty`） | 14986 |
| 1856 / 1855 | `TableOptimizerHintsOpt: %empty`（`Item::Empty`） | 15396 |
| 2490 / 2489 | `UpdateStmtNoWith: "UPDATE" … TableRef "SET" AssignmentList WhereClauseOptional OrderByOptional LimitClause` | 20684 |

JOIN/DML 扩展片新增/转直译 13 臂（其中 JOIN 7 条见上方 JOIN 表；FULL 2 条为
新增产生式；DML 4 条为旧纯拒绝转直译）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 768 / 767 | `IgnoreOptional: "IGNORE"`（`$$ = true`） | 9933 |
| 1376 / 1375 | `OnDuplicateKeyUpdate: "ON" "DUPLICATE" "KEY" "UPDATE" AssignmentList`（`Item::Assignments`） | 11384 |
| 1377 / 1376 | `ReplaceIntoStmt: "REPLACE" … TableName … InsertValues`（`is_replace = true`） | 11407 |
| 1836 / 1835 | `LimitClause: "LIMIT" LimitOption`（`Limit{count, offset:None}`） | 16946 |

`UpdateStmtNoWith` / `DeleteWithoutUsingStmt` 的动作改为写入
`order`/`limit`/`ignore_err`（非新增臂）。

窗口/关键字函数片直译 53 个原 `TODO(adapt)` 桩 + 10 个原纯拒绝臂
（`yyn` = 用户号 + 1；adapted 行取生成注释）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 8940 / 8939 | `Expression: BoolPri IsOrNotOp trueKwd %prec is`（`IsTruthExpr{True:1}`） | 8940 |
| 8950 / 8949 | `Expression: BoolPri IsOrNotOp falseKwd %prec is`（`True:0`） | 8952 |
| 8960 / 8959 | `Expression: BoolPri IsOrNotOp "UNKNOWN" %prec is`（折叠 `IsNullExpr`） | 8978 |
| 13423 / 13422 | `builtinCount '(' DistinctKwd ExpressionList ')'`（`distinct:true`） | 13565 |
| 13424 / 13423 | `builtinCount '(' "ALL" Expression ')' OptWindowingClause` | 13585 |
| 13458 / 13457 | `builtinCount '(' '*' ')' OptWindowingClause`（窗口 `COUNT(*)`） | 13646 |
| 15763 / 15762 | `builtinMax '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 13463 |
| 15802 / 15801 | `builtinMin '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 13561 |
| 15841 / 15840 | `builtinSum '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 13659 |
| 13310 / 13309 | `"AVG" '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause` | 13309 |
| 12820 / 12819 | `FunctionCallKeyword: FunctionNameConflict '(' ExpressionListOpt ')'`（白名单 3 名） | 12831 |
| 12953 / 12952 | `FunctionCallKeyword: "MOD" '(' BitExpr ',' BitExpr ')'` | 12965 |
| 15898 / 15897 | `WindowClauseOptional: "WINDOW" WindowDefinitionList` | 15890 |
| 15903–15904 | `WindowDefinitionList: WindowDefinition` / `… ',' WindowDefinition` | 15903 |
| 15946 / 15945 | `WindowDefinition: WindowName "AS" WindowSpec` | 15950 |
| 15965 / 15964 | `WindowName: Identifier` | 15975 |
| 15975 / 15974 | `WindowSpec: '(' WindowSpecDetails ')'` | 15982 |
| 15989 / 15988 | `WindowSpecDetails: OptExistingWindowName OptPartitionClause OptWindowOrderByClause OptWindowFrameClause` | 16007 |
| 16068 / 16067 | `OptExistingWindowName: %empty` | 16068 |
| 16085 / 16084, 16095 / 16094 | `OptPartitionClause: %empty` / `"PARTITION" "BY" ByList` | 16085, 16096 |
| 16106 / 16105, 16116 / 16115 | `OptWindowOrderByClause: %empty` / `"ORDER" "BY" ByList` | 16107, 16117 |
| 16127 / 16126, 16137 / 16136 | `OptWindowFrameClause: %empty` / `WindowFrameUnits WindowFrameExtent` | 16129, 16141 |
| 16177, 16184, 16191 | `WindowFrameUnits: "ROWS" / "RANGE" / "GROUPS"` | 16179–16193 |
| 16200 / 16199 | `WindowFrameExtent: WindowFrameStart`（End=CurrentRow） | 16204 |
| 16215, 16225, 16245, 16248 | `WindowFrameStart: "UNBOUNDED" "PRECEDING" / NumLiteral "PRECEDING" / "CURRENT" "ROW"` | 16216–16256 |
| 16266 / 16265 | `WindowFrameBetween: "BETWEEN" WindowFrameBound "AND" WindowFrameBound` | 16267 |
| 16290, 16300, 16320 | `WindowFrameBound: "UNBOUNDED" "FOLLOWING" / NumLiteral "FOLLOWING"` | 16291–16331 |
| 16375 / 16374 | `OptWindowingClause: WindowingClause`（上传 `Item::WindowSpec`） | 16387 |
| 16396 / 16395 | `WindowingClause: "OVER" WindowNameOrSpec` | 16404 |
| 16410 / 16409 | `WindowNameOrSpec: WindowName`（`OnlyAlias:true`） | 16418 |
| 16420–16491 | `WindowFuncCall` 12 臂：`ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/NTILE/LEAD/LAG/FIRST_VALUE/LAST_VALUE/NTH_VALUE` | 16429–16600 |
| 16545, 16555 | `OptLeadLagInfo: %empty` / `',' NumLiteral OptLLDefault` | 16546–16563 |
| 16578 / 16577 | `OptLLDefault: %empty` / `',' Expression` | 16584–16592 |
| 16595–16610 | `OptNullTreatment: %empty / RESPECT NULLS / IGNORE NULLS` | 16601–16619 |
| 16623–16640 | `OptFromFirstLast: %empty / FROM FIRST / FROM LAST` | 16627–16645 |
| 12223 / 12222 | `SimpleExpr: FunctionCallGeneric WindowingClause`（adapt 扩展，普通函数窗口） | 12224 |
| 12241 / 12240 | `SimpleExpr: SumExpr filterKwd '(' "WHERE" Expression ')'`（`filter` 字段） | 12256 |
| 12260 / 12259 | `SimpleExpr: WindowFuncCall`（直通 + 防御） | 12275 |

外加既有臂接线：`SelectStmtFromTable`（1691）把 `$7 WindowClauseOptional`
写入 `SelectStmt.window_specs`；`SumExpr` 的 8 个聚合臂按
`OptWindowingClause` 是否存在分别构造 `AggregateFuncExpr` 或
`WindowFuncExpr`（`$3` 的 DISTINCT 布尔直接写入）。

算术/一元/普通函数片新增 13 臂（另 6 条新增拒绝规则 + 1 条转纯直通，见 §5）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 698 / 697 | `ExpressionListOpt: %empty`（`$$ = []ast.ExprNode{}`） | 8270 |
| 699 / 698 | `ExpressionListOpt: ExpressionList`（显式直通） | 8279 |
| 1411 / 1410 | `BitExpr: BitExpr '+' BitExpr`（`Plus`） | 10942 |
| 1412 / 1411 | `BitExpr: BitExpr '-' BitExpr`（`Minus`） | 10958 |
| 1416 / 1415 | `BitExpr: BitExpr '*' BitExpr`（`Mul`） | 11025 |
| 1417 / 1416 | `BitExpr: BitExpr '/' BitExpr`（`Div`） | 11041 |
| 1418 / 1417 | `BitExpr: BitExpr '%' BitExpr`（`Mod`） | 11057 |
| 1429 / 1428 | `SimpleExpr: FunctionCallGeneric`（`<expr>` 直通 + 防御） | 11171 |
| 1439 / 1438 | `SimpleExpr: '!' SimpleExpr`（`Not2`） | 11247 |
| 1440 / 1439 | `SimpleExpr: '~' SimpleExpr`（`BitNeg`） | 11262 |
| 1441 / 1440 | `SimpleExpr: '-' SimpleExpr`（`Minus`） | 11276 |
| 1442 / 1441 | `SimpleExpr: '+' SimpleExpr`（`Plus`） | 11291 |
| 1598 / 1597 | `FunctionCallGeneric: identifier '(' ExpressionListOpt ')'` | 12613 |

外加既有臂接线（非新增规则）：`SimpleExpr: Literal` / `SumExpr` / 括号等
路径保持不变；`FuncCallExpr` 由 `SimpleExpr` 直通进入字段/WHERE/HAVING/
DML 赋值。`Op` 新增 `Plus`/`Minus`/`Mul`/`Div`/`Mod`/`BitNeg`/`Not2`；
`Expr` 新增 `FuncCallExpr`；`Item` 复用 `ExprList`（零实参为空 Vec）。

`IntoOpt` 的两个备选（`%empty` / `"INTO"`）上游本就无动作，保持直通（语义只
影响 `INSERT` 是否写 `INTO`，canonical 恒输出 `INTO`）。

DDL 片新增 90 臂（另 62 臂改为纯拒绝，见 §5）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 3 | `AlterTableStmt: "ALTER" IgnoreOptional "TABLE" TableName AlterTableSpecListOpt AlterTableSpecSingleOpt` | 1671 |
| 88, 100 | `AlterTableSpec: "ADD" ColumnKeywordOpt IfNotExists ColumnDef ColumnPosition` / `"DROP" ColumnKeywordOpt IfExists ColumnName RestrictOrCascadeOpt` | 2511, 2737 |
| 170 | `ColumnPosition: %empty` | 3473 |
| 173 | `AlterTableSpecListOpt: %empty` | 3499 |
| 175–176 | `AlterTableSpecList: AlterTableSpec` / `AlterTableSpecList ',' AlterTableSpec` | 3509, 3524 |
| 179–181 | `ConstraintKeywordOpt: %empty` / `"CONSTRAINT"` / `"CONSTRAINT" Symbol` | 3566, 3573, 3580 |
| 248 | `ColumnDef: ColumnName Type ColumnOptionListOpt` | 4315 |
| 281–282, 284, 288–290 | `ColumnOption: NotSym "NULL"` / `"NULL"` / `PrimaryOpt "KEY" GlobalOrLocalOpt` / `"UNIQUE"` / `"UNIQUE" "KEY" GlobalOrLocalOpt` / `"DEFAULT" DefaultValueExpr` | 4648–4745 |
| 315–317 | `ColumnOptionList` 两条 + `ColumnOptionListOpt: %empty` | 4962–5010 |
| 319, 321–322 | `ConstraintElem: PRIMARY KEY …` / `KeyOrIndex …` / `UNIQUE …` | 5020, 5093, 5158 |
| 347–350 | `BuiltinFunction: '(' BuiltinFunction ')'` / `identifier '(' ')'` / `identifier '(' ExpressionList ')'` / `"REPLACE" '(' ExpressionList ')'` | 5412–5462 |
| 371–373 | `SignedLiteral: Literal` / `'+' NumLiteral` / `'-' NumLiteral` | 5594–5628 |
| 384 | `CreateIndexStmt: "CREATE" IndexKeyTypeOpt "INDEX" …` | 5753 |
| 387–388 | `IndexPartSpecificationList` 两条 | 5892, 5907 |
| 389 | `IndexPartSpecification: ColumnName OptFieldLen OptOrder` | 5933 |
| 391 | `IndexLockAndAlgorithmOpt: %empty` | 6101 |
| 396–397 | `IndexKeyTypeOpt: %empty` / `"UNIQUE"` | 6038, 6045 |
| 418 | `CreateTableStmt: "CREATE" OptTemporary "TABLE" …` | 6254 |
| 420 | `OnCommitOpt: %empty` | 6385 |
| 425 | `PartitionOpt: %empty` | 6416 |
| 477 | `PartDefOption: "ENGINE" EqOpt StringName` | 6909 |
| 494 | `DuplicateOpt: %empty` | 7056 |
| 499 | `CreateTableSelectOpt: %empty` | 7088 |
| 542 | `DropTableStmt: "DROP" OptTemporary TableOrTables …` | 7652 |
| 543 | `OptTemporary: %empty` | 7692 |
| 546–547 | `DropViewStmt: "DROP" "VIEW" [IF EXISTS] …` | 7719, 7740 |
| 763–766 | `IfExists: %empty` / `"IF" "EXISTS"`；`IfNotExists: %empty` / `"IF" NotSym "EXISTS"` | 9782–9804 |
| 769–770 | `IndexName: %empty` / `Identifier` | 9829, 9839 |
| 771 | `IndexOptionList: %empty` | 9851 |
| 781 | `IndexNameAndTypeOpt: IndexName` | 9986 |
| 784 | `IndexTypeOpt: %empty` | 10020 |
| 1402–1404 | `OptOrder: %empty` / `"ASC"` / `"DESC"` | 11654–11668 |
| 1661–1662 | `TableNameList: TableName` / `TableNameList ',' TableName` | 14029, 14045 |
| 2291, 2293 | `Constraint` / `ConstraintWithVectorIndex: ConstraintKeywordOpt ConstraintElem` | 19995, 20075 |
| 2299–2300 | `TableElementList` 两条 | 20128, 20149 |
| 2301–2302 | `TableElementListOpt: %empty` / `'(' TableElementList ')'` | 20181, 20193 |
| 2344 | `CreateTableOptionListOpt: %empty` | 20584 |
| 2346–2348 | `TableOptionList` 三条 | 20594–20633 |
| 2370–2372 | `NumericType: IntegerType OptFieldLen FieldOpts` / `BooleanType FieldOpts` / `FixedPointType FloatOpt FieldOpts` | 20785–20878 |
| 2379, 2385–2386 | `IntegerType: "INT"` / `"INTEGER"` / `"BIGINT"` | 21008–21057 |
| 2387–2388 | `BooleanType: "BOOL"` / `"BOOLEAN"` | 21066, 21073 |
| 2392 | `FixedPointType: "DECIMAL"` | 21087 |
| 2406, 2411 | `StringType: Varchar FieldLen OptBinary` / `TextType OptCharsetWithOptBinary` | 21217, 21302 |
| 2443 | `TextType: "TEXT" OptFieldLen` | 21522 |
| 2455–2456 | `FieldLen: '(' LengthNum ')'` / `OptFieldLen: %empty` | 21665, 21681 |
| 2461 | `FieldOpts: %empty` | 21713 |
| 2463–2464 | `FloatOpt: %empty` / `FieldLen` | 21730, 21737 |
| 2466 | `Precision: '(' LengthNum ',' LengthNum ')'` | 21756 |
| 2472 | `OptBinary: %empty` | 21825 |

`TableElement: ColumnDef` / `ConstraintWithVectorIndex`、`Type: NumericType` /
`StringType` / `DateAndTimeType`、`TableOption: PartDefOption`、
`TableOptionList` 直通、`OptCharsetWithOptBinary: OptBinary` 等为上游无动作
（或 `<item>` 同标签直通）臂，保持默认整 union 克隆。

CASE/CAST 片新增 27 臂（`adapted 行`取生成注释；`yyn` = 用户号 + 1）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 1463 / 1462 | `ArrayKwdOpt: %empty`（`Item::Bool(false)`） | 12463 |
| 1464 / 1463 | `ArrayKwdOpt: "ARRAY"`（拒绝，见 §3.9） | 12471 |
| 1632 / 1631 | `ExpressionOpt: %empty`（`Expr::Empty`；`Expression` 臂仍是同标签默认） | 13799 |
| 1634 / 1633 | `WhenClauseList: WhenClause` | 13811 |
| 1635 / 1634 | `WhenClauseList: WhenClauseList WhenClause` | 13826 |
| 1636 / 1635 | `WhenClause: "WHEN" Expression "THEN" Expression` | 13852 |
| 1637 / 1636 | `ElseOpt: %empty`（`Item::Empty`） | 13871 |
| 1638 / 1637 | `ElseOpt: "ELSE" Expression` | 13879 |
| 1640 / 1639 | `CastType: Char OptFieldLen OptBinary` | 13907 |
| 1641 / 1640 | `CastType: "DATE"` | 13962 |
| 1643 / 1642 | `CastType: "DATETIME" OptFieldLen` | 13995 |
| 1644 / 1643 | `CastType: "DECIMAL" FloatOpt` | 14034 |
| 1645 / 1644 | `CastType: "TIME" OptFieldLen` | 14066 |
| 1646 / 1645 | `CastType: "SIGNED" OptInteger` | 14105 |
| 1647 / 1646 | `CastType: "UNSIGNED" OptInteger` | 14125 |
| 1653 / 1652 | `CastType: "VARCHAR" OptFieldLen`（adapt 增补） | 14225 |
| 1654 / 1653 | `CastType: "TEXT" OptFieldLen`（adapt 增补） | 14250 |
| 1655 / 1654 | `CastType: "TIMESTAMP" OptFieldLen`（adapt 增补） | 14273 |
| 1427 / 1426 | `SimpleExpr: FunctionCallKeyword`（Empty 防御 + 直通） | 11949 |
| 1455 / 1454 | `SimpleExpr: builtinCast '(' Expression "AS" CastType ArrayKwdOpt ')'` | 12257 |
| 1456 / 1455 | `SimpleExpr: "CASE" ExpressionOpt WhenClauseList ElseOpt "END"` | 12316 |
| 1457 / 1456 | `SimpleExpr: "CONVERT" '(' Expression ',' CastType ')'` | 12361 |
| 1526 / 1525 | `FunctionCallKeyword: "DATE" stringLit` | 12658 |
| 1527 / 1526 | `FunctionCallKeyword: "TIME" stringLit` | 12679 |
| 1528 / 1527 | `FunctionCallKeyword: "TIMESTAMP" stringLit` | 12698 |
| 2476 / 2475 | `OptBinary: "BINARY" OptCharset`（`Item::Bool(true)` 标记） | 22190 |
| 2477 / 2476 | `OptBinary: CharsetKw CharsetName OptBinMod`（同上） | 22202 |

查询组合片新增直译/转直译臂（yyn）：
`IdentListWithParenOpt` 257–258、`IdentList` 259–260、`AnyOrAll` 728–730、
`Expression: "NOT" Expression` 673（EXISTS 特例）、`SelectStmtWithClause`
1718–1719、`WithClause` 1720–1721、`WithList` 1722–1723、
`CommonTableExpr` 1724、`TableFactor: SubSelect TableAsNameOpt` 1793、
`SubSelect: '(' SelectStmtWithClause ')'` 1876、`SimpleExpr: SubSelect` 1445、
`SimpleExpr: "EXISTS" SubSelect` 1449、`BoolPri … AnyOrAll SubSelect` 705、
`PredicateExpr … SubSelect` 732、`SetOprStmt: WithClause …` 1891–1892、
`UpdateStmt: WithClause UpdateStmtNoWith` 2498、`DeleteFromStmt: WithClause
DeleteWithoutUsingStmt` 536、`InsertValues: … SelectStmtWithClause` 1354 / 1359。
共 26 臂（12 个 `TODO(adapt)` 桩 + 14 条原纯拒绝臂）。

`CastType` 的其余臂中，`BINARY` 已于 DDL 类型片直译，`YEAR`/`JSON`/
`DOUBLE`/`FLOAT`/`REAL` 已于算术补全片直译（§3.15），只剩 `VECTOR`
（1653）与 `ArrayKwdOpt: "ARRAY"` 是纯拒绝臂（见 §5）。

DML/查询杂项片新增直译/转直译臂（yyn；19 臂自纯拒绝转直译 + 6 臂自
`TODO(adapt)` 桩转直译；既有 531 单表 `DELETE` 与 2499 单表 `UPDATE …
TableRef … ORDER BY/LIMIT` 两臂改为消费 modifiers / 接受 `Item::Join`，
不另计）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 532 / 531 | `DeleteWithoutUsingStmt: "DELETE" … TableAliasRefList "FROM" TableRefs WhereClauseOptional`（多表 before-from 形态） | 7897 |
| 533 / 532 | `DeleteWithUsingStmt: "DELETE" … "FROM" TableAliasRefList "USING" TableRefs WhereClauseOptional`（多表 USING 形态） | 8002 |
| 537 / 536 | `DeleteFromStmt: WithClause DeleteWithUsingStmt`（`WITH … DELETE … USING`） | 8135 |
| 1361 / 1360 | `InsertValues: "SET" ColumnSetValueList` | 11791 |
| 1373 / 1372 | `ColumnSetValueList: ColumnName EqOrAssignmentEq ExprOrDefault` | 11919 |
| 1374 / 1373 | `ColumnSetValueList: ColumnSetValueList ',' ColumnName EqOrAssignmentEq ExprOrDefault` | 11947 |
| 1386 / 1385 | `Literal: "hexadecimal literal"`（`Value::Hex`；`UNDERSCORE_CHARSET` 前缀臂 1388 仍拒绝） | 12224 |
| 1447 / 1446 | `SimpleExpr: '(' ExpressionList ',' Expression ')'`（行构造器） | 13054 |
| 1448 / 1447 | `SimpleExpr: "ROW" '(' ExpressionList ',' Expression ')'` | 13080 |
| 1582 / 1581 | `SumExpr: builtinGroupConcat '(' BuggyDefaultFalseDistinctOpt ExpressionList OrderByOptional OptGConcatSeparator ')' OptWindowingClause`（OVER 形态动作内显式拒绝） | 14331 |
| 1596 / 1595 | `OptGConcatSeparator: %empty`（合成缺省分隔符 `,`） | 14677 |
| 1597 / 1596 | `OptGConcatSeparator: "SEPARATOR" "string literal"` | 14687 |
| 1656–1658 / 1655–1657 | `Priority: "LOW_PRIORITY" / "HIGH_PRIORITY" / "DELAYED"`（`Item::Priority`；仅 `DELETE` 消费） | 15515–15532 |
| 1660 / 1659 | `PriorityOpt: Priority`（原样上传） | 15548 |
| 1666–1667 / 1665–1666 | `TableNameOptWild: Identifier OptWild` / `Identifier '.' Identifier OptWild` | 15642–15655 |
| 1668–1669 / 1667–1668 | `TableAliasRefList: TableNameOptWild` / `… ',' TableNameOptWild`（`Item::TableNames`） | 15669–15684 |
| 1673 / 1672 | `QuickOptional: "QUICK"`（`Item::Bool(true)`） | 15723 |
| 1699 / 1698 | `SelectStmtFromDualTable: SelectStmtBasic FromDual WhereClauseOptional`（DUAL 不进 AST） | 15996 |
| 1714 / 1713 | `SelectStmt: SelectStmtFromDualTable SelectStmtGroup OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption` | 16314 |
| 1716 / 1715 | `SelectStmt: "TABLE" TableName OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption`（`Kind=Table` + 通配字段 + 单表 `From`） | 16426 |
| 2500 / 2499 | `UpdateStmtNoWith: "UPDATE" … TableRefs "SET" AssignmentList WhereClauseOptional`（多表 UPDATE） | 25224 |

共 25 臂。

算术补全 + CAST 剩余目标片新增/转直译 44 臂（`yyn` = 用户号 + 1；43 臂自
纯拒绝/桩转直译 + 1 条 adapt 增补产生式 `CastType: "DOUBLE" "PRECISION"`
（新臂出生即直译，动作臂总数因此 +1）；adapted 行取生成注释）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 1407–1410 / 1406–1409 | `BitExpr: BitExpr '\|'/'&'/"<<"/">>" BitExpr`（`Op::Or/And/LeftShift/RightShift`） | 12542, 12559, 12575, 12591 |
| 1413 / 1412 | `BitExpr: BitExpr '+' "INTERVAL" Expression TimeUnit`（DATE_ADD 三实参） | 12639 |
| 1414 / 1413 | `BitExpr: BitExpr '-' "INTERVAL" Expression TimeUnit`（DATE_SUB） | 12678 |
| 1415 / 1414 | `BitExpr: "INTERVAL" Expression TimeUnit '+' BitExpr`（反序 → 同一 DATE_ADD） | 12715 |
| 1419 / 1418 | `BitExpr: BitExpr "DIV" BitExpr`（`Op::IntDiv`） | 12803 |
| 1420 / 1419 | `BitExpr: BitExpr "MOD" BitExpr`（与 `%` 同值 `Op::Mod`） | 12820 |
| 1421 / 1420 | `BitExpr: BitExpr '^' BitExpr`（`Op::Xor`，位异或） | 12837 |
| 1604–1614 / 1603–1613 | `TimeUnit: "SECOND_MICROSECOND"` 等 11 条复合单位 | 14890–14970 |
| 1615–1631 / 1614–1630 | `TimestampUnit: "MICROSECOND"` 等 17 条（`SQL_TSI_*` 折叠为基础单位） | 14980–15108 |
| 1642 / 1641 | `CastType: "YEAR"`（`TypeYear`，默认表无该类型 → (-1,-1)） | 15323 |
| 1648 / 1647 | `CastType: "JSON"`（默认 (4194304, 0) 由 CAST 主臂补齐） | 15500 |
| 1649 / 1648 | `CastType: "DOUBLE"`（臂内写死 (22, -1)） | 15522 |
| 1650 / 1649 | `CastType: "DOUBLE" "PRECISION"`（adapt 增补，同 `DOUBLE`） | 15546 |
| 1651 / 1650 | `CastType: "FLOAT" FloatOpt`（p ≥ 25 改判 Double；p ≥ 54 报 `Too-big precision`；输入精度不进 AST） | 15563 |
| 1652 / 1651 | `CastType: "REAL"`（默认 sql_mode → `TypeDouble` (22, -1)） | 15611 |

共 44 臂（`||` 经既有 `Expression logOr Expression` 直译臂走 `pipesAsOr`
token，无新臂；`SimpleExpr pipes SimpleExpr` 的 CONCAT 拒绝臂保留为防线，
当前不可达）。AST 新增：`Op::{Or, And, Xor, LeftShift, RightShift, IntDiv}`、
`TimeUnit`/`TimeUnitExpr`/`Expr::TimeUnitExpr`、`Item::TimeUnit`、
`FieldTypeTp::{Year, Json}`；`default_flen_decimal_for_cast` 补
`Double (22,-1)` / `Float (12,-1)` / `Json (4194304, 0)`（此前目标被拒、
不可达）。


DDL 剩余 + 变量/参数片新增 51 臂（`adapted 行`取生成注释；另有 7 个已直译
臂做字段接线/防御升级：1348 INSERT、1377 REPLACE、2500/2501 UPDATE、531
DELETE FROM、1793 TableFactor、384 CreateIndexStmt、88 ADD、510
CreateViewStmt）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 88 / 87 | `AlterTableSpec: "ADD" ColumnKeywordOpt IfNotExists ColumnDef ColumnPosition`（接线 `position`） | 2518 |
| 100 / 99 | `AlterTableSpec: "DROP" ColumnKeywordOpt IfExists ColumnName RestrictOrCascadeOpt`（既有直译，构造补新字段） | 2771 |
| 101 / 100 | `AlterTableSpec: "DROP" "PRIMARY" "KEY"`（拒绝→直译） | 2813 |
| 114 / 113 | `AlterTableSpec: "DROP" KeyOrIndex IfExists Identifier`（拒绝→直译） | 3007 |
| 115 / 114 | `AlterTableSpec: "DROP" "FOREIGN" "KEY" Symbol`（拒绝→直译） | 3043 |
| 119 / 118 | `AlterTableSpec: "MODIFY" ColumnKeywordOpt IfExists ColumnDef ColumnPosition`（拒绝→直译） | 3096 |
| 120 / 119 | `AlterTableSpec: "CHANGE" ColumnKeywordOpt IfExists ColumnName ColumnDef ColumnPosition`（拒绝→直译） | 3149 |
| 121 / 120 | `AlterTableSpec: "ALTER" ColumnKeywordOpt ColumnName "SET" "DEFAULT" SignedLiteral`（桩→直译） | 3212 |
| 122 / 121 | `AlterTableSpec: "ALTER" ColumnKeywordOpt ColumnName "SET" "DEFAULT" '(' Expression ')'`（桩→直译） | 3262 |
| 123 / 122 | `AlterTableSpec: "ALTER" ColumnKeywordOpt ColumnName "DROP" "DEFAULT"`（桩→直译） | 3316 |
| 124 / 123 | `AlterTableSpec: "RENAME" "COLUMN" Identifier "TO" Identifier`（桩→直译） | 3357 |
| 125 / 124 | `AlterTableSpec: "RENAME" "TO" TableName`（桩→直译） | 3393 |
| 126 / 125 | `AlterTableSpec: "RENAME" EqOpt TableName`（桩→直译） | 3425 |
| 127 / 126 | `AlterTableSpec: "RENAME" "AS" TableName`（桩→直译） | 3458 |
| 128 / 127 | `AlterTableSpec: "RENAME" KeyOrIndex Identifier "TO" Identifier`（桩→直译） | 3491 |
| 138 / 137 | `AlterTableSpec: "DROP" CheckConstraintKeyword Identifier`（桩→拒绝） | 3625 |
| 171 / 170 | `ColumnPosition: "FIRST"`（桩→直译） | 3886 |
| 172 / 171 | `ColumnPosition: "AFTER" ColumnName`（桩→直译） | 3898 |
| 177 / 176 | `PartitionNameList: Identifier`（桩→直译） | 3976 |
| 178 / 177 | `PartitionNameList: PartitionNameList ',' Identifier`（桩→直译） | 3986 |
| 384 / 383 | `CreateIndexStmt: … IndexTypeOpt …`（接线 `index_type`） | 6489 |
| 419 / 418 | `CreateTableStmt: … LikeTableWithOrWithoutParen …`（拒绝→直译 `ReferTable`） | 6929 |
| 508 / 507 | `LikeTableWithOrWithoutParen: "LIKE" TableName`（桩→直译） | 7877 |
| 509 / 508 | `LikeTableWithOrWithoutParen: '(' "LIKE" TableName ')'`（桩→直译） | 7894 |
| 514 / 513 | `ViewAlgorithm: "ALGORITHM" "=" "UNDEFINED"`（拒绝→直译） | 8059 |
| 515 / 514 | `ViewAlgorithm: "ALGORITHM" "=" "MERGE"`（拒绝→直译） | 8069 |
| 516 / 515 | `ViewAlgorithm: "ALGORITHM" "=" "TEMPTABLE"`（拒绝→直译） | 8078 |
| 520 / 519 | `ViewSQLSecurity: "SQL" "SECURITY" "DEFINER"`（拒绝→直译） | 8119 |
| 521 / 520 | `ViewSQLSecurity: "SQL" "SECURITY" "INVOKER"`（拒绝→直译） | 8128 |
| 531 / 530 | `DeleteWithoutUsingStmt: "DELETE" … "FROM" TableName PartitionNameListOpt …`（接线 `partition_names`） | 8103 |
| 540 / 539 | `DropIndexStmt: "DROP" "INDEX" IfExists Identifier "ON" TableName …`（桩→直译，新 `Statement::DropIndex`） | 8701 |
| 541 / 540 | `DropIndexStmt: "DROP" "HYPO" …`（桩→拒绝） | 8742 |
| 786 / 785 | `IndexType: "USING" IndexTypeName`（拒绝→直译） | 11713 |
| 788 / 787 | `IndexTypeName: "BTREE"`（桩→直译） | 11734 |
| 789 / 788 | `IndexTypeName: "HASH"`（桩→直译） | 11742 |
| 790 / 789 | `IndexTypeName: "RTREE"`（桩→拒绝） | 11751 |
| 791 / 790 | `IndexTypeName: "HYPO"`（桩→拒绝） | 11759 |
| 1348 / 1347 | `InsertIntoStmt: "INSERT" …`（接线 `priority`/`partition_names`） | 12326 |
| 1372 / 1371 | `ExprOrDefault: "DEFAULT"`（拒绝→直译 `DefaultExpr`） | 12752 |
| 1377 / 1376 | `ReplaceIntoStmt: "REPLACE" …`（接线 `priority`/`partition_names`） | 12796 |
| 1436 / 1435 | `SimpleExpr: "?"`（拒绝→直译 `ParamMarkerExpr`） | 15113 |
| 1437 / 1436 | `SimpleExpr: Variable`（拒绝→直译） | 15130 |
| 1750 / 1749 | `WindowFrameStart: "?" "PRECEDING"`（拒绝→直译） | 19004 |
| 1757 / 1756 | `WindowFrameBound: "?" "FOLLOWING"`（拒绝→直译） | 19118 |
| 1777 / 1776 | `OptLeadLagInfo: ',' "?" OptLLDefault`（拒绝→直译） | 20248 |
| 1793 / 1792 | `TableFactor: TableName PartitionNameListOpt …`（接线 `partition_names`） | 20632 |
| 1797 / 1796 | `PartitionNameListOpt: "PARTITION" '(' PartitionNameList ')'`（拒绝→直译） | 20768 |
| 1839 / 1838 | `LimitOption: "?"`（拒绝→直译） | 21312 |
| 1910 / 1909 | `SetStmt: "SET" VariableAssignmentList`（桩→直译，新 `Statement::Set`） | 21695 |
| 1911–1919 / 1910–1918 | `SetStmt` 其余 9 臂（PASSWORD/TRANSACTION/CONFIG/SESSION_STATES/RESOURCE GROUP）（桩→拒绝） | 21721–21803 |
| 1938 / 1937 | `SetExpr: "ON"`（桩→直译） | 21976 |
| 1939 / 1938 | `SetExpr: "BINARY"`（桩→直译） | 21985 |
| 1944 / 1943 | `VariableName: Identifier '.' Identifier`（桩→直译） | 22007 |
| 1948–1953 / 1947–1952 | `VariableAssignment`：VariableName / GLOBAL / SESSION / LOCAL / @@ / @ 六臂（桩→直译） | 22030–22151 |
| 1954–1958 / 1953–1957 | `VariableAssignment`：NAMES ×4 / CharsetKw 五臂（桩→拒绝） | 22157–22207 |
| 1965 / 1964 | `VariableAssignmentList: VariableAssignment`（桩→直译） | 22211 |
| 1966 / 1965 | `VariableAssignmentList: VariableAssignmentList ',' …`（桩→直译） | 22224 |
| 1969 / 1968 | `SystemVariable: doubleAtIdentifier`（桩→直译） | 22258 |
| 1970 / 1969 | `UserVariable: singleAtIdentifier`（桩→直译） | 22295 |
| 2500 / 2499 | `UpdateStmtNoWith: "UPDATE" … TableRef …`（接线 `priority`） | 28493 |
| 2501 / 2500 | `UpdateStmtNoWith: "UPDATE" … TableRefs …`（接线 `priority`） | 28580 |

### 4.1 已直译动作内的防御性拒绝（407 处 + 第十四/十五/十六片新增 40+29+5 处）

> 第十四片（DDL 类型片）与第十五片（DML/查询杂项片）的防御校验按片归入
> 各自的 §3.13/§3.14 表格，未逐条补进下表；全量口径见文末统计与 §6.1。

这些臂同时构造 AST 并校验子项类型；命中即 `ParseError::Unsupported`：

| yyn | 防御消息 |
|---|---|
| 753 | `SELECT field` |
| 754 | `SELECT field list` / `SELECT field` |
| 1381–1383 | `float literal` / `decimal literal` / `integer literal` |
| 1391 | `string literal concatenation` |
| 1689 | `SELECT options` / `SELECT field list` / `HAVING clause` |
| 1691 | `select statement` / `FROM clause` / `WHERE clause` / `GROUP BY clause` / `HAVING clause` |
| 1704 | `select statement` / `WHERE clause` / `GROUP BY clause` / `ORDER BY clause` / `LIMIT clause` |
| 1706 | `select statement` / `ORDER BY clause` / `LIMIT clause` |
| 1776–1778 | `table reference` |
| 1783 | `table name` / `table alias` |
| 1809–1812 | `join table reference` / `join type` |
| 1860 | `SELECT field list` |
| 2283–2284 | `statement` |
| 693 | `expression list` |
| 703 | `IS NULL expression` |
| 704 | `comparison expression` |
| 731 | `IN predicate` / `IN predicate list` |
| 733 | `BETWEEN predicate` |
| 734 | `LIKE predicate`（另有 1 处非 Unsupported：`ESCAPE must be a single character` → `ParseError::Syntax`） |
| 659 | `length number` |
| 1395 | `ORDER BY item list` |
| 1396–1397 | `ORDER BY item` / `ORDER BY item list` |
| 1399 | `ORDER BY direction` |
| 1828 | `LIMIT count` |
| 1836–1838 | `LIMIT count` / `LIMIT offset` |
| 1843 | `SELECT options` |
| 1853 | `SELECT options`（两处）（另有 1 处非 Unsupported：`ALL and DISTINCT can't be used together` → `ParseError::Syntax`） |
| 757 | `GROUP BY item list` / `GROUP BY rollup` |
| 1563/1577–1579 | `aggregate function distinct option` / `aggregate function window (OVER)` / `aggregate function DISTINCT`（AVG/MAX/MIN/SUM 各 3 处） |
| 1574–1575 | `aggregate function window (OVER)`（COUNT(expr) / COUNT(*)） |
| 1865–1866 | `select statement` / `set operation statement` |
| 1868 | `subquery expression` |
| 1884 | `set operation select list` / `set operator` / `select statement`（3 处） |
| 1885 | `set operation select list` / `set operator` / `subquery expression` / `set operation select clause`（4 处） |
| 1886–1888 | 同 1885 + `ORDER BY clause` / `LIMIT clause`（5/5/6 处） |
| 1889–1891 | `subquery expression` / `set operation select clause` / `ORDER BY clause` / `LIMIT clause`（3/3/4 处） |
| 1893 | `set operation select clause list` / `set operator` / `set operation select clause`（4 处） |
| 1894 | `select statement` |
| 1895 | `subquery expression` / `set operation select clause` |
| 1896–1898 | `set operation option`（各 1 处） |
| 673 | `EXISTS subquery`（`NOT EXISTS` 特例的载荷校验） |
| 705 | `comparison subquery` / `ANY/SOME/ALL` |
| 732 | `IN subquery` |
| 1445 | `subquery expression` |
| 1449 | `EXISTS subquery` |
| 1718–1724 | `WITH clause` / `WITH list` / `common table expression` / `CTE column list` / `CTE query` / `identifier list` |
| 1793 | `derived table` / `derived table alias` / `derived table without alias` |
| 1876 | `subquery statement` |
| 1891–1892 | `WITH clause` / `set operation statement` |
| 536 | `WITH clause` / `delete statement` |
| 2498 | `WITH clause` / `update statement` |
| 2237 | `subquery expression`（2 处） |
| 235 | `assignment column` |
| 236–237 | `assignment list` / `assignment`（3 处） |
| 253–254 | `column name list` / `column name`（3 处） |
| 1348 | `INSERT values` / `table optimizer hint` / `INSERT priority` / `INSERT IGNORE` / `PARTITION selection` / `INSERT ... ON DUPLICATE KEY UPDATE` / `table name`（7 处） |
| 1351–1353, 1356–1358 | `column name list` / `values list` / `set operation statement` / `select statement`（17 处） |
| 1354, 1359 | `column name list` / `WITH select statement`（各 1–2 处；查询操作数已是 `<statement>`） |
| 1355, 1360 | `column name list` / `subquery expression`（各 3 处） |
| 1364–1365 | `values row` / `values list`（3 处） |
| 1369 | `values` |
| 531 | `table optimizer hint` / `DELETE priority` / `QUICK modifier` / `IGNORE modifier` / `PARTITION selection` / `index hint` / `ORDER BY in DELETE` / `LIMIT clause in DELETE` / `table name` / `table alias` / `WHERE clause`（11 处） |
| 2490 | `table optimizer hint` / `UPDATE priority` / `IGNORE modifier` / `ORDER BY in UPDATE` / `LIMIT clause in UPDATE` / `multi-table UPDATE` / `table reference` / `assignment list` / `WHERE clause`（9 处） |
| 1427 | `function call (keyword)`（FunctionCallKeyword 子臂未译时防御） |
| 1429 | `function call`（子臂未译时防御） |
| 1455 | `CAST target type` / `CAST ... ARRAY` |
| 1456 | `CASE WHEN clause list` / `CASE ELSE clause` |
| 1457 | `CONVERT target type` |
| 1634–1635 | `CASE WHEN clause` / `CASE WHEN clause list` |
| 1640–1655 | `CAST target type length`（CHAR/DATETIME/TIME/VARCHAR/TEXT/TIMESTAMP）/ `CAST target type precision`（DECIMAL）/ `CAST target type CHAR with charset/BINARY` |
| 1598 | `function call arguments`（`ExpressionListOpt` 载荷异常） |
| 3 | `IF NOT EXISTS` / `empty ALTER TABLE` / `table name` |
| 83–92 | `ALTER TABLE table option` / `column definition` / `IF NOT EXISTS` / `column position (FIRST/AFTER)` |
| 100 | `IF EXISTS` / `column name` |
| 175–176 | `alter table specification` / `alter table specification list` |
| 179–181 | `constraint name` |
| 248 | `column name` / `column type` / `column options` |
| 315–317 | `column option` / `column option list` |
| 319–324 | `index name` / `index part list` / `index option` / `constraint` |
| 347–350 | `function call arguments` |
| 371–373 | `numeric literal` |
| 384 | `index key type` / `IF NOT EXISTS` / `index type` / `table name` / `index part list` / `index option` / `index algorithm/lock option` |
| 387–390 | `index part specification` / `index part list` / `column name` / `index part length` / `index part order` |
| 396–400 | `index key type` |
| 418 | `TEMPORARY table` / `IF NOT EXISTS` / `table name` / `table element list` / `table options` / `partition definition` / `CREATE TABLE ... SELECT modifier` / `CREATE TABLE ... SELECT` / `ON COMMIT clause` |
| 420–426 | `ON COMMIT clause` / `partition definition` |
| 477 | `table comment` |
| 494–496 | `CREATE TABLE ... SELECT modifier` |
| 499–503 | `CREATE TABLE ... SELECT` |
| 542–547 | `TEMPORARY table` / `IF EXISTS` / `table name list` / `table name` |
| 763–766 | `IF EXISTS` / `IF NOT EXISTS` |
| 769–772 | `index name` / `index option` |
| 781–787 | `index name` / `index type (USING)` / `index type (TYPE)` |
| 1402–1404 | `index part order` |
| 1661–1662 | `table name` / `table name list` |
| 2291–2294 | `constraint name` / `constraint` |
| 2299–2302 | `table element` / `table element list` |
| 2344–2348 | `table option` / `table option list` |
| 2370–2392 | `integer type` / `field length` / `type option (UNSIGNED/SIGNED/ZEROFILL)` / `boolean type` / `fixed-point type` / `float option` |
| 2406–2411 | `field length` / `charset/binary type option` / `text type` |
| 2443 | `field length` |
| 2455–2464 | `field length` / `decimal length` |
| 2466–2472 | `field length` / `decimal length` / `charset/binary type option` |
| 8940/8950/8960 | `IS [NOT] TRUE/FALSE/UNKNOWN` 的 `IsOrNotOp` 载荷 |
| 13310, 15763, 15802, 15841 | `aggregate function distinct option` / `aggregate function window (OVER)`（AVG/MAX/MIN/SUM） |
| 13423–13458 | `aggregate function arguments` / `aggregate function window (OVER)`（COUNT 4 臂） |
| 12820 | `function call arguments`（`FunctionNameConflict` 的 `ExpressionListOpt`） |
| 15898–15975 | `WINDOW clause` / `WINDOW definition (list)` / `WINDOW name/spec` |
| 15989–16137 | `WINDOW PARTITION BY (list)` / `WINDOW ORDER BY (list)` / `WINDOW frame (units/extent)` |
| 16200–16330 | `WINDOW frame bound`（数字边界载荷）/ `WINDOW frame units/extent` |
| 16375–16420 | `OVER clause` / `OVER spec` / `OVER window name` |
| 16420–16640 | `window function spec`（12 臂）/ `LEAD/LAG arguments` / `NULL treatment` / `FROM FIRST/LAST` / `LEAD/LAG offset/default` |
| 12223–12260 | `function call window (OVER)` / `aggregate function FILTER clause` / `window function` |
| 1691 | `WINDOW clause`（`SelectStmt.window_specs` 载荷） |

统计口径（生成物实测）：`yyerror(` 共 **648** 次 = 纯拒绝 **163** + 直译动作
防御 **482**（其中 1 条为 `ESCAPE must be a single character` → `Syntax`）
+ ALL/DISTINCT 冲突消息 1 + 骨架自身 `syntax error` 1 + `memory exhausted` 1。
带 `unsupported: ` 前缀 **644** 条。`=>` 命名实参、hex/bit 字面量与 FULL JOIN
的上下文 token 判定同样在词法器，不计入 `yyerror(`。
窗口/关键字函数片净增 46 条：10 条旧纯拒绝臂转直译（−10）、4 条窗口帧
`paramMarker`/`INTERVAL` 原桩臂转纯拒绝（+4），直译动作内新增 65 条
防御/载荷校验（含 `WindowFuncCall` 12 臂、`WindowSpecDetails` 4 处、
`WindowFuncCall` 参数/修饰 8 处）；纯拒绝 174 → 168，防御 342 → 407。
DDL 类型片：68 个 `TODO(adapt)` 桩转写（54 直译 + 14 转拒绝），防御 +40；
纯拒绝 168 → 182。
DML/查询杂项片：19 条原纯拒绝臂与 6 个原 `TODO(adapt)` 桩转直译，
直译动作内新增 29 条防御校验（modifiers/表清单/`GROUP_CONCAT` 载荷/
`TABLE`/DUAL 外层接线等）；纯拒绝 182 → 163，防御 407 → 482
（§4.1 表格未逐条补录第十四/十五片新增，见各片小节）。
算术补全 + CAST 剩余目标片：10 条 `BitExpr` 纯拒绝臂、5 条 `CastType`
纯拒绝臂与 28 个 `TimeUnit`/`TimestampUnit` 原桩转直译；直译动作内新增
5 处校验（`TimeUnit` 载荷 3 + FLOAT 精度载荷 1 + FLOAT 精度越界 1，
后者为 `Syntax` 非 Unsupported）；纯拒绝 163 → 148，
防御 482 → 487。
聚合/窗口剩余 + JOIN 剩余片：10 个 `SumExpr` 原桩（位聚合 6 + 方差族 4）
与 2 个窗口帧 `INTERVAL` 纯拒绝臂转直译；无别名派生表移除动作内拒绝
（`TableFactor: SubSelect TableAsNameOpt` 保持直译）。直译动作内新增 16 处
校验（位聚合 OVER 6 + 方差族 DISTINCT/OVER 8 + 帧的 TimeUnit 载荷 2），
移除 derived-table-alias 1 处；纯拒绝 148 → 146（帧 `INTERVAL` 2 臂转
直译；帧 `?` 2 臂保留纯拒绝），防御 487 → 502。

### 4.38 片 38 新增/改动规则（yyn 取生成物动作分派注释）

| yyn | 产生式 | 说明 |
|---|---|---|
| 744 / 745 | `Field: Identifier '.' '*'` / `Identifier '.' Identifier '.' '*'` | 限定通配符直译（原纯拒绝两臂） |
| 1432 | `SimpleExpr: FunctionCallNonKeyword` | 由纯拒绝改为 Empty 防御转发（日期函数族） |
| 1437 | `SimpleExpr: SimpleExpr "COLLATE" CollationName` | 表达式 COLLATE 直译 |
| 1537–1539 | `FunctionCallNonKeyword` 的 `DATE_ADD/DATE_SUB/ADDDATE/SUBDATE` 3 臂 | 日期函数形态直译（interval_op=false） |
| 1601–1602 | `FunctionCallGeneric: "identifier" '(' UdfExprListOpt ')'` / `Identifier '.' Identifier '(' ExpressionListOpt ')'` | 普通函数参数改 UDF 实参表；模式限定函数直译 |
| 1722 | `SelectStmt: "VALUES" …` | VALUES 语句直译 |
| 1799 | `TableFactor: '(' TableRefs ')'` | 括号表引用（explicit_parens） |
| 2946–2947 | `TableFactor: "LATERAL" SubSelect …` / `"LATERAL" '(' TableRefs ')' …` | LATERAL 派生表 / 非法形态 Syntax 拒绝 |
| 2950–2955 | 新 `UdfExpr` ×3、`UdfExprList` ×2、`UdfExprListOpt: %empty` | UDF 实参别名（追加于文件末尾） |
| 2957 | `ViewCheckOption: "WITH" "CHECK" "OPTION"` | VIEW CHECK OPTION 省略 CASCADED 形态 |

（注：行号为生成物 `// ...: <规则>` 注释附近可核；新规则追加在文件末尾以保持上片 yyn 稳定；fullJoin 两条旧规则已删除。）

### 4.39 片 39 新增/改动规则（yyn 取生成物动作分派注释 = `=> Some(yyaction_N)`）

| yyn | 产生式 / 规则族 | 臂数 | 说明 |
|---|---|---|---|
| 570–580 | `ExplainStmt` 11 臂 | 11 | 全直译：TableName/TableName+ColumnName→Explain(ShowColumns)、ExplainableStmt、FOR CONNECTION ×3、FORMAT=stringLit ×3、FORMAT=ExplainFormatType ×2、ANALYZE ×3 |
| 583 | `ExplainFormatType: "ROW"` | 1 | 显式 Syntax 拒绝（MySQL 26.10 FORMAT=ROW 1064）；另追加无动作 `ExplainFormatType: Identifier` 产生式（接受 TREE/未知格式名） |
| 675 | `Expression: "MATCH" '(' ColumnNameList ')' "AGAINST" '(' BitExpr FulltextSearchModifierOpt ')'` | 1 | 原纯拒绝臂转直译 `Expr::MatchAgainst` |
| 684–688 | `FulltextSearchModifierOpt` 5 臂 | 5 | `%empty`/NATURAL/BOOLEAN/WITH QUERY EXPANSION 直译 |
| 661 | `Int64Num: NUM` | 1 | 直译 `Item::Int`（SHOW PROFILE FOR QUERY 依赖） |
| 1865 | `SelectStmtOpt: "STRAIGHT_JOIN"` | 1 | 原纯拒绝臂转直译（`SelectStmtOpts.straight_join`） |
| 1868 | `SelectStmtOptsList: … SelectStmtOpt` | 1 | 合并 `straight_join` |
| 1523 | `FunctionCallKeyword: FunctionNameConflict '(' ExpressionListOpt ')'` | 1 | 白名单扩至 DATABASE/FORMAT/LOG/COLLATION/USER（词法化后保持函数接受） |
| 1525 | `FunctionCallKeyword: FunctionNameOptionalBraces OptionalBraces` | 1 | 直译 `CURRENT_USER`（含无括号/`()`） |
| 1976–1979, 1987–1994, 2087–2088 | `Username` 4 + `RolenameComposed`/`RolenameWithoutIdent`/`Rolename`/`RolenameList` 8 + `UsingRoles` 2 | 14 | SHOW CREATE USER/GRANTS/`USING` 载荷（`UserIdentity`/`RoleIdentity`） |
| 2045–2068 | `ShowStmt` 24 臂 | 24 | 目标族 + `CREATE TABLE/VIEW/DATABASE/USER/PROCEDURE`、GRANTS、BINARY LOG/REPLICA STATUS、PROCESSLIST、PROFILES/PROFILE、PRIVILEGES；TiDB 专有 10 臂显式拒绝 |
| 2069–2071 | `ShowPlacementTarget` 3 臂 | 3 | TiDB 专有：显式拒绝 |
| 2072, 2074–2084 | `ShowProfileTypesOpt` 1 + `ShowProfileTypes` 2 + `ShowProfileType` 9 | 12 | `SHOW PROFILE` 类型列表直译（`ProfileType`） |
| 2085–2086 | `ShowProfileArgsOpt` 2 臂 | 2 | `FOR QUERY n` / 空 |
| 2094–2134 | `ShowTargetFilterable` 41 臂 | 41 | 22 个 MySQL 目标直译 + 19 个 TiDB 专有/MySQL 拒绝目标显式拒绝（含 ANALYZE STATUS、MASTER STATUS 等） |
| 2135–2137 | `ShowLikeOrWhereOpt` 3 臂 | 3 | 空 / `LIKE SimpleExpr`（构建 `PatternLikeOrIlikeExpr{expr: Empty}`）/ `WHERE Expression` |
| 2138–2140 | `GlobalScope` 3 臂 | 3 | 空/SESSION→false，GLOBAL→true |
| 2145–2146 | `OptFull` 2 臂 | 2 | 空→false，FULL→true |
| 2147–2148 | `ShowDatabaseNameOpt` 2 臂 | 2 | 空串 / `FromOrIn DBName` |
| 2149 | `ShowTableAliasOpt: FromOrIn TableName` | 1 | 直译 `Item::TableName` |
| 2295 | `ExplainableStmt: SubSelect` | 1 | 直译：`SubqueryExpr`→Select/SetOpr 并置 `is_in_braces=true` |
| 433 | `UpdateIndexesOpt: "UPDATE" "INDEXES" '(' UpdateIndexesList ')'` | 1 | 原 TODO 桩转 Unsupported（INDEXES 词法化后可达；MySQL 1064 拒绝） |

无动作直通规则：`ExplainSym`、`ShowIndexKwd`、`FromOrIn`、`FieldsOrColumns`、
`CharsetKw`（`%type <ident>` 默认整 union 克隆保留原文；`EXPLAIN`/`DESCRIBE`/
`DESC` 与 `INDEX/INDEXES/KEYS` 等均为单 token alt）。新增/改动动作合计
覆盖 127 个原 `TODO(adapt)` 桩 + 1 个原纯拒绝臂（`STRAIGHT_JOIN`）+ 1 个
原纯拒绝臂（`MATCH … AGAINST`）+ `ExplainFormatType` ROW 新拒绝臂；纯拒绝
动作函数 165 → 198（见 §5）。

### 4.40 片 40 新增/改动规则（yyn 取生成物动作分派注释 = `=> Some(yyaction_N)`）

| yyn | 产生式 / 规则族 | 臂数 | 说明 |
|---|---|---|---|
| 212–221 | `AnalyzeTableStmt` 10 臂 | 10 | 直译 + histogram 多表；7 个 TiDB-only 臂 Syntax 拒绝 |
| 222–224, 225–226, 227–228, 229–234 | `AllColumnsOrPredicateColumnsOpt` 3 + `AnalyzeOptionListOpt` 2 + `AnalyzeOptionList` 2 + `AnalyzeOption` 6 | 13 | 列选择/选项载荷直译；MySQL 仅允 `NumBuckets` |
| 2375, 2376–2377, 2378–2383 | `CheckTableStmt` + `CheckTableOptionList` + `CheckTableOption` | 9 | MySQL 26.10 精确扩展（TiDB 无规则；自建镜像） |
| 238–245, 246–247, 248–250, 251–252 | `BeginTransactionStmt` 8 + `TransactionCharacteristicList` 2 + `TransactionCharacteristic` 3 + `WorkOpt` 2 | 15 | `BEGIN [WORK]`/`START TRANSACTION` 特征列表；TiDB 专有 4 臂 Syntax 拒绝 |
| 275–276 | `CommitStmt` 2 臂 | 2 | `[WORK]` + completion |
| 1697–1700, 1701–1707 | `RollbackStmt` 4 臂 + `CompletionTypeWithinTransaction` 7 臂 | 11 | `[WORK]`、savepoint、completion |
| 589, 590 | `SavepointStmt` / `ReleaseSavepointStmt` | 2 | 直译 |
| 2159, 2160–2161, 2162–2170, 2171–2177, 2181–2188 | `FlushStmt` + `PluginNameList` 2 + `FlushOption` 9 + `LogTypeOpt` 7 + `TableNameListOpt` 2 + `WithReadLockOpt` 2 + `ForExportOpt` 2 + `ForChannelOpt` 2 | 27 | 全族直译 + MySQL EXPORT/CHANNEL/OPTIMIZER_COSTS/USER_RESOURCES；HOSTS/TIDB/CLIENT_ERRORS 3 臂 Syntax 拒绝 |
| 2531 | `UseStmt` | 1 | 直译 |
| 1355, 1356–1359 | `CallStmt` + `ProcedureCall` 4 | 5 | 直译 |
| 536 | `DoStmt` | 1 | 直译 |
| 1687–1689, 1690–1693, 1694 | `PreparedStmt` + `PrepareSQL` 2 + `ExecuteStmt` 2 + `UserVariableList` 2 + `DeallocateStmt` | 8 | prepared statements 族直译 |
| 500–502 | `DuplicateOpt` 3 臂 | 3 | 空→Empty；IGNORE/REPLACE 改 `OnDuplicate`（LOAD DATA 直译；CREATE TABLE…SELECT 仍拒绝） |
| 2384 | `TruncateTableStmt` | 1 | 直译 |
| 2635–2698, 2543–2545, 1987–1988, 2591–2596, 2554–2567 | `GrantStmt`/`GrantProxyStmt`/`GrantRoleStmt` + `WithGrantOptionOpt` 6 + `ExtendedPriv` 2 + `RoleOrPrivElem` 5 + `RoleOrPrivElemList` 2 + `PrivElem` 2 + `PrivType` 35 + `ObjectType` 4 + `PrivLevel` 5 + `UserSpec`/`UserSpecList` + `UsernameList` 2 + `AuthOption` 6 + `RequireClauseOpt`/`RequireClause` 4/`RequireList` 3/`RequireListElement` 5 | 81 | 全族直译；动态权限白名单/ALL 并列/auth/TLS/MAX_* 拒绝；`PrivType CONFIG` 臂 Syntax 拒绝 |
| 2701–2743 | `LoadDataStmt` + 24 依赖规则族 | 43 | LOAD DATA 全字段直译；`FieldTerminator` hex 解码、bit 词法拒绝；`FORMAT`/尾部 WITH 动作语法拒绝 |
| 2750–2763 | `UnlockTablesStmt`/`LockTablesStmt` + `TableLock`/`LockTableAliasOpt`/`LockType`/`TableLockList` | 11 | 含 MySQL 别名；`WRITE LOCAL` Syntax 拒绝 |
| 267, 269–274 | `ColumnNameOrUserVarListOpt`/`ColumnNameOrUserVariableList`/`ColumnNameOrUserVariable`/`...WithBrackets` | 7 | LOAD DATA 列/用户变量清单直译 |
| 1822–1826 | `IndexNameList` 5 臂 | 5 | ANALYZE 依赖直译 |
| 2158 | `Replica: "SLAVE"` 拒绝臂 | 1 | 保持 `SHOW SLAVE STATUS` 1064（`SLAVE` 词法化为 GRANT 权限所需） |
| 片 40 改动 | `SimpleExpr: "CONVERT" '(' Expression "USING" CharsetName ')'` | 1 | 纯拒绝转直译（`FuncCallExpr`；canonical `CONVERT(expr USING charset)`） |
| 说明 | `ExplainFormatType` 删 7 个无动作重叠备选（保留 `ROW` 拒绝 + `Identifier`） | — | bison 84 reduce/reduce → 0，行为/AST 不变 |

动作合计：本片直接翻译/改写的原 `TODO(adapt)` 桩覆盖上述规则族（前缀统计
见 §6.1：TODO(adapt) 944 → 712）；新增非终结符/规则 9 条（`CheckTable*` 3、
`TransactionCharacteristic*` 2、`WorkOpt`、`ForExportOpt`、`ForChannelOpt`、
`LockTableAliasOpt`；连同各规则族新增备选使 `yyaction_*` 2,003 → 2,031）；
纯拒绝臂 198 → **217**（+22 新纯拒绝臂 −1 CONVERT USING −2 DuplicateOpt，
见 §5）。

### 4.41 片 41 新增/改动规则（yyn 取生成物动作分派注释 = `=> Some(yyaction_N)`）

本片新增 40 条产生式/动作函数；另有 192 条已有规则的动作用语随字段/行为改
写，76 条旧动作函数消失（TiDB 旧 `CREATE PROCEDURE` 复合体子树在单语句体
改造后不可达，及被 `SelectIntoClause`/`RowAliasOpt`/`LikeOrIlikeEscapeOpt`
等替换的旧规则）。`yyaction_*` 2,031 → **1,995**，bison 0 冲突。

**新增规则（40 条）**：

| yyn | 产生式 / 规则族 | 臂数 | 说明 |
|---|---|---|---|
| 299–300 | `ColumnOption: "INVISIBLE"\|"VISIBLE"` | 2 | 生成列可见性选项 |
| 428 | `CreateTableStmt: "CREATE" OptTemporary "TABLE" IfNotExists TableName SubSelect SetOpr SubSelect OrderByOptional SelectStmtLimitOpt OnCommitOpt` | 1 | 括号 CTAS（`CREATE TABLE t (SELECT …) UNION (SELECT …)`） |
| 745 | `LikeOrIlikeEscapeOpt: "ESCAPE" SimpleExpr` | 1 | LIKE ESCAPE 任意表达式（替换 `"ESCAPE" "string literal"`） |
| 1374–1376, 1381 | `RowAliasOpt` 2 + `InsertValues` 2 臂加 `RowAliasOpt` | 4 | `INSERT … VALUES() [AS] alias` |
| 1724, 1727, 1740 | `SelectStmtBasic`（去 HAVING）+ `SelectStmtFromTable`（中置 INTO）+ `SelectStmt` | 3 | 中置 INTO + HAVING 后置重构 |
| 1828–1829 | `TableAsName: Identifier/AS Identifier '(' IdentList ')'` | 2 | 派生表列别名 `der(y)` |
| 1902–1911 | `SelectStmtIntoOption` + `SelectIntoClauseOpt` 2 + `SelectIntoClause` 3 + `IntoVarList` 2 + `IntoVar` 2 | 10 | `SELECT … INTO OUTFILE/DUMPFILE/@var\|ident` |
| 2432–2439 | `GeometryType` 8 | 8 | `GEOMETRY/POINT/LINESTRING/POLYGON/MULTIPOINT/MULTILINESTRING/MULTIPOLYGON/GEOMETRYCOLLECTION` |
| 2893, 2895–2902 | `CreateProcedureStmt` + `CreateFunctionStmt` + `DropFunctionStmt` + `CreateTriggerStmt` + `TriggerTime` 2 + `TriggerEvent` 3 | 9 | 单语句 routine/trigger 规则族 |

**改动规则（代表性 yyn 分组，共 192 臂；括号为关键新字段/行为）**：

| yyn | 规则族 | 改动摘要 |
|---|---|---|
| 86–87, 117–118, 121–122 | `AlterTableSpec` | `CONVERT TO CHARSET`/`DISABLE\|ENABLE KEYS`/`SET DEFAULT` 直译或字段传递 |
| 287–305, 326–328, 359–365, 378–381 | `ColumnOption`/`ConstraintElem`/`NowSym*`/`SignedLiteral` | `str_value`、COLLATE/ON UPDATE/INVISIBLE/VISIBLE、FULLTEXT 索引、日期默认函数 |
| 409–428, 482–492, 545–558, 2330–2387, 2403–2546, 2535–2572 | Database/Table DDL + 类型矩阵 + CREATE USER | database options、临时表、`UNION=(…)`、charset/binary/collate/空间类型、USER 选项族 |
| 537–540, 669, 1360–1413, 1463–1488, 1650–1677, 1727–1744, 1805–1846, 1867–1941 | DELETE/INSERT/REPLACE/Literal/SimpleExpr/CastType/SelectStmt/TableFactor/IndexHint/SelectStmtOpt/SetOprClause | BigInt/introducer/BINARY/CAST charset/VALUES()/DEFAULT(col)/@var:=、SELECT 4 选项、INTO、index hints、集合运算 INTO 硬拒绝 |
| 1925–1974, 1981–2007 | `SetStmt`/`TransactionChars`/`TransactionChar`/`IsolationLevel`/`SystemVariable`/`UserVariable` | `SET [GLOBAL\|SESSION] TRANSACTION` 隔离级别/READ ONLY/WRITE 归一赋值 + 变量字段 |
| 2894, 2931 | `DropProcedureStmt` + `TableFactor LATERAL` | DROP PROCEDURE IF EXISTS；LATERAL 子查询随 rule 号迁移 |

动作合计：本片改写/直译原桩覆盖上述 40 新规则与 192 改动臂；纯拒绝动作
函数（生成物 `yyaction_N` 仅 `yyerror+YYERROR`，含默认赋值）216 → **189**
（按生成物一致口径校准；上片账本记 217 为旧计法 +1）：−28 条转直译
（`ON UPDATE`、`column collation`、`FULLTEXT index`、`TEMPORARY table`、
`expression assignment`、`introducer string/hex`、`BINARY expr`、
`DEFAULT(column)`、`VALUES(column)`、`index hint`、`SQL_SMALL/BIG/BUFFER/
CALC_FOUND_ROWS` 4、`INTO OUTFILE`、`SELECT ... FOR UPDATE/SHARE lock
clause` 8、`SET GLOBAL|SESSION|TRANSACTION` 3、`UNION table option`），
+1 条新纯拒绝（`SET TRANSACTION READ ONLY AS OF`）。

## 5. 显式拒绝臂（片 41 后 189 个纯拒绝动作函数）

纯拒绝臂：动作只含 `yyerror(&@1, "unsupported: <产生式>")` + `YYERROR()`，
不构造任何 AST。`yyerror` 消息经接胶层转 `ParseError::Unsupported{production}`。
DML/查询杂项片把 19 条原纯拒绝臂转直译（下表 `Priority`/`PriorityOpt`/
`QuickOptional`/`ColumnSetValueList`/`InsertValues` 的 SET 臂/`Delete*` 三臂/
`SelectStmtFromDualTable`/`SelectStmt` 的 DUAL+TABLE 两臂/`SumExpr` 的
GROUP_CONCAT 臂/`Literal` 的 hex 臂/`SimpleExpr` 的行构造两臂），表中相关
行已按新口径更新；全量口径见 §6.1。

**第三十七片（MySQL 26.10 对齐）更新**：纯拒绝臂 144 → **151**（+7），
新增/转纯拒绝均为 MySQL 1064 形态（消息不含 `unsupported:` 前缀，经接胶层
转 `ParseError::Syntax`，span 见 §3.19）：
`CastType` 的 `VARCHAR`/`TEXT`/`TIMESTAMP` 3 臂（原 adapt 直译转 Syntax，
连同既有 `VECTOR` 该表 `CastType` 共 4 臂）、`GroupByItem: Expression Order`
（GROUP BY ASC/DESC 方向，新规则 1 臂）、`JoinTable` 的 `fullJoin` ON/USING
2 臂（FULL [OUTER] JOIN 由 adapt 直译转 Syntax）、`SimpleExpr: SumExpr
filterKwd …`（聚合 FILTER 由 adapt 直译转 Syntax，`SimpleExpr` 纯拒绝臂
15 → 16）。另有 23 处动作内防御性拒绝（IF [NOT] EXISTS 12、DML 优先级 6、
方差族 DISTINCT 4、集合运算非尾 ORDER/LIMIT 1，均 Syntax 并带精确 span）。
接受面保持的 `CREATE TABLE/DROP TABLE/DROP VIEW IF [NOT] EXISTS` 与
`INSERT HIGH_PRIORITY/DELAYED`、`REPLACE DELAYED`、`UPDATE/DELETE
LOW_PRIORITY`、`SUM/AVG/COUNT/MIN/MAX/GROUP_CONCAT DISTINCT`、`STDDEV
(ALL)/方差族 ALL` 不在拒绝面。

**第三十八片（oracle gap=22 转正）更新**：按生成物纯拒绝动作函数实测
（动作体仅 `yyerror+YYERROR`）182 → **165**（−17）：19 臂转直译/删除
（`Field` 限定通配符 2、`SimpleExpr` COLLATE 1、`FunctionCallNonKeyword`
转发 1、`SelectStmt` VALUES 1、`TableFactor` 括号表引用 1 + LATERAL 1、
`FunctionCallGeneric` 模式限定函数 1、`JoinTable` fullJoin 2 删除、DDL 类型
BIT/ENUM/SET/JSON/LONG/LONG VARCHAR/VECTOR/YEAR/LONG VARBINARY
9）；新增 2 个纯拒绝防御臂（`TextString` 的 hex/bit 元素字面量，均
`unsupported:` 前缀；`LATERAL '(' TableRefs ')'` 保留 Syntax 纯拒绝）。
新增/改动动作的防御性拒绝与语法拒绝均带精确 span，不静默。

**第三十九片（诊断/元语句族）更新**：按生成物纯拒绝动作函数实测 165 →
**198**（+33）：新增 34 臂（`ExplainFormatType: "ROW"` 1；
`ShowStmt` TiDB 专有/MySQL 拒绝 10；`ShowTargetFilterable` 19；
`ShowPlacementTarget` 3；`UpdateIndexesOpt` 1），移除
`SelectStmtOpt: "STRAIGHT_JOIN"` 1（转直译）。新增拒绝臂中 MySQL 1064
形态用 Syntax 消息（`You have an error in your SQL syntax` / `syntax error`）：
`FORMAT=ROW`、`SHOW MASTER/SLAVE STATUS`、`SHOW ANALYZE STATUS`、
`SHOW CREATE SEQUENCE`、`SHOW PLUGINS`/`PLUGIN`、TiDB 专有 Show 目标、
过滤矩阵越界（ENGINES/PLUGINS/WARNINGS/ERRORS 拒 LIKE/WHERE；INDEX 拒
LIKE）等；`SHOW PLACEMENT` 仍由词法双词前缀 Unsupported；
`ShowPlacementTarget`/`UPDATE INDEXES` 为 Unsupported。表内 `SelectStmtOpt`
行改为：其余 7 臂拒绝（`1857–1864`；`STRAIGHT_JOIN` 1865 已直译）。

**第四十片（utility/管理/事务语句族）更新**：按同口径纯拒绝动作函数
198 → **217**（净 +19 = 新增 22 − 转直译 3）：新增 22 纯拒绝臂
（`AnalyzeTableStmt` 7 个 TiDB/MySQL 拒绝臂；`FlushOption` 3 个
HOSTS/TIDB PLUGINS/CLIENT_ERRORS_SUMMARY；`BeginTransactionStmt` 4 个
PESSIMISTIC/OPTIMISTIC/CAUSAL/ASOF；`Replica: "SLAVE"` 1；`LockType:
"WRITE LOCAL"` 1；`PrivType: "CONFIG"` 1；`WithGrantOptionOpt` 4 个
MAX_*；`FieldTerminator: bitLit` 1）；转直译 3 臂（`SimpleExpr` 的
`CONVERT ... USING` 1、`DuplicateOpt` 的 IGNORE/REPLACE 2）。原表
`SimpleExpr` 行的 `CONVERT USING` 自本片起不再属拒绝面（纯拒绝 16 → 15
口径），`DuplicateOpt` 两臂改为 `OnDuplicate` 载荷（`CREATE TABLE …
SELECT IGNORE/REPLACE` 由外层动作继续拒绝，消息保持 Unsupported）。

**第四十一片（regress 剩余 200 条逐族转正）更新**：按生成物纯拒绝动作
函数一致口径（`yyaction_N` 仅 `yyerror+YYERROR`，含带默认值的写法），
216 → **189**（−28 转直译 + 1 新增）：unsupported 纯拒绝 155 → **128**，
syntax 纯拒绝 **61** 保持。转直译的 28 臂：`ON UPDATE`、`column collation`、
`FULLTEXT index`、`TEMPORARY table`、`expression assignment (@var :=)`、
`introducer string/hex`、`BINARY expr`、`DEFAULT(column)`、`VALUES(column)`、
`index hint`、`SQL_SMALL_RESULT/SQL_BIG_RESULT/SQL_BUFFER_RESULT/
SQL_CALC_FOUND_ROWS` 4、`INTO OUTFILE`、`SELECT ... FOR UPDATE/SHARE`
锁定子句 8 臂、`SET GLOBAL/SESSION/TRANSACTION` 3、`UNION table option`；
新增 1 纯拒绝 `SET TRANSACTION READ ONLY AS OF`。下表为片 40 口径快照，
括号内已注明历史直译状态；片 41 另有上述转出/重排（yyn 在各片重编号，
精确 yyn 以生成物分派注释和 §4.41 为准）。

| LHS | 臂数 | yyn | 消息 |
|---|---|---|---|
| `Expression` | 3 | 669, 671, 674 | @var:= / XOR / MATCH…AGAINST（`IS TRUE|FALSE|UNKNOWN` 已直译） |
| `BoolPri` | 1 | 706 | comparison @var（`CompareOp AnyOrAll SubSelect` 已直译） |
| `PredicateExpr` | 3 | 735–737 | ILIKE / REGEXP / MEMBER OF（IN subquery 已直译） |
| `SimpleExpr` | 16 | 1428, 1433–1434, 1443–1444, 1446, 1450–1462（CASE/CAST/CONVERT/FunctionCallKeyword/子查询/EXISTS/普通函数窗口/聚合 FILTER/WindowFuncCall/行构造已转直译；片 37 起聚合 FILTER 重回 Syntax 纯拒绝；1452–1454 为未词法化 CAST 目标类型；1443 区段的 `\|\|` CONCAT 臂自算术补全片起不可达——词法器恒产出 `pipesAsOr`，臂保留为防线） | 非关键字函数/`\|\|`（防线）/CAST 目标类型/CONVERT USING/COLLATE/JSON/普通函数 FILTER 等（参数 `?` 1436 与变量 1437 自 DDL 剩余片直译）；聚合 FILTER 为 MySQL 1064 Syntax |
| `CastType` | 4 | 1653 + 片 37 VARCHAR/TEXT/TIMESTAMP | `CAST target type (VECTOR)`（TiDB 专有 + 片 37 MySQL 拒绝目标 `VARCHAR`/`TEXT`/`TIMESTAMP` 三臂改 Syntax；`YEAR/JSON/DOUBLE/FLOAT/REAL` 已直译；NCHAR 自片 37 直译；`BINARY` 第十四片已直译） |
| `GroupByItem` | 1 | 片 37 新规则 | `GROUP BY ... ASC/DESC`（MySQL 1064 Syntax；span = 方向 token） |
| `JoinTable` | 2 | 片 37（adapt 两臂） | `FULL [OUTER] JOIN … ON/USING`（MySQL 1064 Syntax；span = `FULL` token） |
| ~~`WindowFrameStart`/`WindowFrameBound`~~ | ~~2~~ | ~~1750, 1757~~ | ~~WINDOW frame parameter（`?`）~~ → 直译（DDL 剩余片：`?` 词法化，`FrameBound.expr` 装 `ParamMarkerExpr`） |
| `ArrayKwdOpt` | 1 | 1464 | `CAST ... ARRAY` |
| ~~`SumExpr`~~ | ~~1~~ | ~~1576~~ | ~~GROUP_CONCAT（ORDER BY inside aggregate）~~ → 直译（聚合内 ORDER BY/SEPARATOR 入 AST；OVER 形态转为动作内显式拒绝） |
| `Literal` | 4 | 1385, 1387–1389 | UNDERSCORE_CHARSET / bit（hex 1386 已直译） |
| `Field` | 2 | 744–745 | `t.*` / `db.t.*` |
| `SelectStmt` | 1 | 1717 | `VALUES`（`FROM DUAL`/`TABLE` 已直译） |
| `FunctionCallGeneric` | 1 | 1599 | `schema-qualified function call`（`Identifier '.' Identifier …`） |
| ~~`SelectStmtFromDualTable`~~ | ~~1~~ | ~~1690~~ | ~~`SELECT … FROM DUAL`~~ → 直译（DUAL 不进 AST，canonical 省略） |
| `SelectStmtOpt` | 7 | 1857, 1859–1864 | table hints / priority / SQL_*/SQL_CALC_FOUND_ROWS（DISTINCT/ALL 1858 与 STRAIGHT_JOIN 1865 已直译） |
| ~~`LimitOption`~~ | ~~1~~ | ~~1829~~ | ~~LIMIT parameter marker（`?`）~~ → 直译（`Limit.count/offset` 装 `ParamMarkerExpr`；`OptLeadLagInfo` 的 `?` 臂 1777 同片转直译） |
| `SelectStmtLimit` | 1 | 1839 | FETCH FIRST/NEXT … ONLY |
| `SelectLockOpt` | 8 | 1870–1877 | FOR UPDATE/SHARE / NOWAIT / WAIT / SKIP LOCKED / LOCK IN SHARE MODE |
| `SelectStmtIntoOption` | 1 | 1864 | INTO OUTFILE |
| `AsOfClauseOpt` | 1 | 761 | AS OF TIMESTAMP |
| ~~`PartitionNameListOpt`~~ | ~~1~~ | ~~1787~~ | ~~PARTITION 选择~~ → 直译（DDL 剩余片：`Item::Strings` 写入 `TableName/InsertStmt.partition_names`） |
| `IndexHintListOpt` | 1 | 1808 | index hint |
| `TableSampleOpt` | 2 | 1693–1694 | TABLESAMPLE |
| `TableFactor` | 5 | 1794, 2941–2944 | 括号表引用 / LATERAL 派生表 / 表函数（`SubSelect TableAsNameOpt` 已直译） |
| `EscapedTableRef` | 1 | 1780 | ODBC 转义表引用 |
| `TableName` | 1 | 1654 | `*.*` 表名 |
| ~~`Priority`~~ | ~~3~~ | ~~1647–1649~~ | ~~statement priority~~ → 直译（`Item::Priority`；仅 `DELETE` 消费，INSERT/UPDATE 的动作内校验保留） |
| ~~`PriorityOpt`~~ | ~~1~~ | ~~1651~~ | ~~statement priority~~ → 直译（原样上传） |
| ~~`QuickOptional`~~ | ~~1~~ | ~~1664~~ | ~~QUICK modifier~~ → 直译（`DeleteStmt.quick`） |
| `TableOptimizerHintsOpt` | 1 | 1857 | table optimizer hint |
| ~~`ExprOrDefault`~~ | ~~1~~ | ~~1372~~ | ~~DEFAULT value~~ → 直译（`Expr::DefaultExpr{name:None}`；`DEFAULT(col)` 走 SimpleExpr 1459 的独立拒绝臂） |
| ~~`ColumnSetValueList`~~ | ~~2~~ | ~~1373–1374~~ | ~~INSERT ... SET~~ → 直译（`Setlist` 形态） |
| ~~`InsertValues`~~ | ~~1~~ | ~~1361~~ | ~~INSERT ... SET~~ → 直译 |
| ~~`DeleteWithoutUsingStmt`~~ | ~~1~~ | ~~532~~ | ~~multi-table DELETE~~ → 直译（`before_from: true`；动作内 `DELETE IGNORE` 拒绝同步移除） |
| ~~`DeleteWithUsingStmt`~~ | ~~1~~ | ~~533~~ | ~~multi-table DELETE (USING)~~ → 直译（`before_from: false`） |
| ~~`DeleteFromStmt`~~ | ~~1~~ | ~~537~~ | ~~WITH clause (CTE)（仅多表 USING 形态）~~ → 直译 |
| ~~`UpdateStmtNoWith`~~ | ~~1~~ | ~~2500~~ | ~~multi-table UPDATE~~ → 直译（ORDER BY/LIMIT 自扩展片起直译） |
| `AlterTableSpec` | 5 | 83, 89, 91, 92, 138 | ALTER table option / ADD (columns) / ADD vector index / ADD PARTITION / DROP CHECK\|CONSTRAINT（DROP PRIMARY KEY / DROP INDEX / DROP FOREIGN KEY / MODIFY / CHANGE 已直译；ALTER COLUMN ×3 与 RENAME ×5 自桩直译/拒绝；138 为 DDL 剩余片新增拒绝臂） |
| `ColumnOption` | 14 | 283, 285–287, 291–300 | AUTO_INCREMENT / clustered PK / UNIQUE GLOBAL/LOCAL / SERIAL / ON UPDATE / COMMENT / CHECK / GENERATED / REFERENCES / COLLATE / COLUMN_FORMAT / STORAGE / AUTO_RANDOM |
| `ConstraintElem` | 3 | 320, 323–324 | FULLTEXT / FOREIGN KEY / CHECK |
| `ConstraintVectorIndex` | 1 | 2292 | VECTOR INDEX |
| `ConstraintWithVectorIndex` | 1 | 2294 | VECTOR INDEX |
| `IndexNameAndTypeOpt` | 2 | 782–783 | index type (USING/TYPE) |
| `IndexOptionList` | 1 | 772 | index option |
| `IndexType` | 1 | 787 | index type (TYPE)（`USING` 臂 786 已直译；`TYPE` 未词法化，臂为防线；`IndexTypeName` 的 RTREE/HYPO 两臂自桩转拒绝） |
| `IndexKeyTypeOpt` | 3 | 398–400 | SPATIAL / FULLTEXT / VECTOR |
| `IndexPartSpecification` | 1 | 390 | functional index part |
| `IndexLockAndAlgorithmOpt` | 4 | 392–395 | index algorithm/lock option |
| ~~`CreateTableStmt`~~ | ~~1~~ | ~~419~~ | ~~CREATE TABLE ... LIKE~~ → 直译（`CreateTableStmt.refer_table`；`LikeTableWithOrWithoutParen` 两臂 508/509 自桩直译） |
| `CreateTableSelectOpt` | 4 | 500–503 | CREATE TABLE ... SELECT |
| `DuplicateOpt` | 2 | 495–496 | CREATE TABLE ... SELECT modifier |
| `OnCommitOpt` | 2 | 421–422 | ON COMMIT clause |
| `PartitionOpt` | 1 | 426 | partition definition |
| `OptTemporary` | 2 | 544–545 | TEMPORARY / GLOBAL TEMPORARY table |
| `PartDefOption` | 1 | 476 | table comment |
| `TableOption` | 3 | 2304–2306 | table charset / collation / AUTO_INCREMENT |
| `NumericType` | 2 | 2373–2374 | floating-point / BIT type |
| `FieldOpts` | 1 | 2462 | UNSIGNED/SIGNED/ZEROFILL |
| `CreateViewStmt` | 1 | 510 | CREATE VIEW statement（`ViewAlgorithm`/`ViewSQLSecurity` 的非空臂 514–516/520–521 已直译；`ViewDefiner` 513 区段保持拒绝） |
| `IndexTypeName` | 2 | 790–791 | index type name (RTREE/HYPO)（DDL 剩余片自桩转拒绝；未词法化，臂为防线） |
| `DropIndexStmt` | 1 | 541 | DROP HYPO INDEX（DDL 剩余片自桩转拒绝；`HYPO` 未词法化，臂为防线） |
| `SetStmt` | 9 | 1911–1919 | SET PASSWORD / PASSWORD FOR / GLOBAL\|SESSION\|(空) TRANSACTION / CONFIG ×2 / SESSION_STATES / RESOURCE GROUP（DDL 剩余片自桩转拒绝；arm1 `SET <VariableAssignmentList>` 已直译） |
| `VariableAssignment` | 5 | 1954–1958 | SET NAMES ×3 形态 + NAMES DEFAULT + SET CHARACTER SET/CHARSET（上游 `ast.SetNames`/`ast.SetCharset` 特殊名不进本片 AST；DDL 剩余片自桩转拒绝） |
| `ExplainFormatType` | 1 | 583 | `FORMAT=ROW`（MySQL 26.10 1064 Syntax；`FORMAT='ROW'` 字符串形态仍接受） |
| `ShowStmt` | 10 | 2049–2051, 2053–2055, 2058, 2065–2067 | TiDB 专有 SHOW CREATE SEQUENCE/PLACEMENT POLICY/RESOURCE GROUP、TABLE … REGIONS/NEXT_ROW_ID、MASTER STATUS、BUILTINS、PLACEMENT FOR、IMPORT JOB（Syntax/Unsupported） |
| `ShowTargetFilterable` | 19 | 2096, 2111, 2114, 2119–2134 | CONFIG/BINDINGS/BINDING_CACHE STATUS/SESSION_STATES/STATS_*/HISTOGRAMS_IN_FLIGHT/COLUMN_STATS_USAGE/ANALYZE STATUS/BACKUPS/RESTORES/PLACEMENT[ LABELS]/IMPORT JOBS（MySQL 26.10 拒绝或 TiDB 专有） |
| `ShowPlacementTarget` | 3 | 2069–2071 | SHOW PLACEMENT FOR DATABASE/TABLE/PARTITION（TiDB 专有） |
| `UpdateIndexesOpt` | 1 | 433 | 分区 `UPDATE INDEXES (…)`（INDEXES 词法化后可达；MySQL 1064 拒绝） |

CASE/CAST 片新增 9 臂（`CastType` 7 + `ArrayKwdOpt` 1 + CAST 主臂 ARRAY 1），
并把 CASE/CAST/CONVERT/`SimpleExpr: FunctionCallKeyword` 四臂转直译。
DML 片新增 22 臂（上表 `Priority` 至 `UpdateStmtNoWith`）。
DDL 片新增 62 臂（`AlterTableSpec` 至 `CreateViewStmt`）；
`AlterTableStmt` 的空 spec 拒绝并入选为防御性拒绝（§4.1）。
算术/一元/普通函数片：133 臂 = 上片 136 − 9（`BitExpr` 的 `+ - * / %` 与
`SimpleExpr` 一元 `! ~ - +` 转直译）− 1（`SimpleExpr: FunctionCallGeneric`
转直译）+ 6（新增 `SimpleExpr` 的普通函数 OVER、普通函数 FILTER、聚合
FILTER 与 3 条 CAST `identifier` 目标臂）+ 1（`FunctionCallGeneric` 的
模式限定臂由桩转拒绝）。
算术补全 + CAST 剩余目标片：148 臂 = 163 − 15（`BitExpr` 的
`| & << >> DIV MOD ^` 与三条 `INTERVAL` 算术臂 10 + `CastType` 的
`YEAR/JSON/DOUBLE/FLOAT/REAL` 5 转直译；`CastType: "DOUBLE" "PRECISION"`
为新增加法的直译臂，不改拒绝计数）。
聚合/窗口剩余 + JOIN 剩余片：146 臂 = 148 − 2（窗口帧 `INTERVAL`
PRECEDING/FOLLOWING 2 臂转直译；帧 `?` 2 臂保留；无别名派生表为动作内
移除拒绝，不计入）。
DDL 剩余 + 变量/参数片：144 臂 = 146 − 20（转直译：`PARTITION (…)`、
`VALUES (DEFAULT)`、帧 `?` ×2、`LIMIT ?`、`LEAD/LAG ?`、`SimpleExpr` 的
`?`/`Variable`、ALTER 族 5、`USING` 索引类型、`CREATE TABLE … LIKE`、
视图 `ALGORITHM` ×3 + `SQL SECURITY` ×2）+ 18（`SetStmt` 其余 9 臂、
`VariableAssignment` NAMES/CHARSET 5 臂、`IndexTypeName` RTREE/HYPO 2、
`DropIndexStmt` HYPO、`AlterTableSpec` DROP CHECK——全部自桩转拒绝）。

> 注意：其中 WINDOW / TABLESAMPLE / index hint 等族**当前词法器不识别其首
> 关键字**（见 §7），实际输入会先得到语法错误；这些拒绝臂是词法器扩展后的
> 防线，不是“当前可达”的判定。`PARTITION` 已在 DML 片词法化
> （`INSERT/DELETE … PARTITION (…)` 可达）；`ORDER BY` / `LIMIT` /
> `GROUP BY` / `HAVING` 的非空臂已直译；`FETCH` / `?`（LIMIT 参数标记）因
> 词法未覆盖仍不可达（拒绝臂留作防线）。当前可达的拒绝路径见 §6.2。
>
> WHERE 片后**已可达**的拒绝臂（测试断言）：
> `IS TRUE/FALSE`（675/676）、`IN subquery`（732）、`row constructor`
> （SimpleExpr 1427 范围内的臂）、`subquery expression`、
> `arithmetic/bit operation`（剩余位运算/移位/`DIV`/`MOD`/`^`，1407+）、
> DECIMAL/hex/bit 字面量等。`IS UNKNOWN`（677）与 XOR/MATCH、ILIKE/REGEXP/
> MEMBER OF 仍因词法缺 token 而先报语法错误。
> 算术/一元/普通函数片后：`+ - * / %` 与一元 `+ - ~ !` 已直译；`BitExpr`
> 的 `| & << >> DIV MOD ^` 与 `INTERVAL` 算术臂自算术补全片起已直译；
> 仍可达的拒绝臂为 `||` CONCAT（1443 区段，防线——词法器恒产出
> `pipesAsOr`，当前不可达）、`BINARY`/`COLLATE`/JSON 提取等 `SimpleExpr`
> 臂。
> ORDER/LIMIT 片后新增可达：`ALL` 与 `DISTINCT` 共存 → `ParseError::Syntax`
> （`ALL and DISTINCT can't be used together`）；`SELECT ALL/ORDER/BY/ASC/
> DESC/LIMIT` 作裸列名 → 语法错误（保留字）。
> JOIN 片后新增可达（测试断言）：`LATERAL` 派生表与表函数
> （2943–2946）、括号表引用（1794）。JOIN/DML 扩展片起
> `NATURAL`/`USING`/`STRAIGHT_JOIN`/`FULL JOIN` 已直译
> （`FULL` 经 `fullJoin` 上下文 token，见 §3.11）；缺条件/空清单报 Syntax。
> GROUP/HAVING/聚合片后新增可达（测试断言）：`GROUP_CONCAT(…)`（1576）；
> 聚合 `DISTINCT`/`ALL` 与 `… OVER w` 自窗口/关键字函数片起已直译。
> `GROUP`/`HAVING`/`WITH`/`OVER` 作裸列名 → 语法错误（保留字）。
> 窗口/关键字函数片后新增可达（测试断言）：`IF(…)` 等未白名单关键字函数
> （1427 → `function call (keyword)`）、普通函数 `FILTER`（1431 →
> `function call FILTER clause`）；`WINDOW`/`ROWS`/`RANGE`/`GROUPS`/
> `ROW_NUMBER`/`RANK`/`DENSE_RANK`/`CUME_DIST`/`PERCENT_RANK`/`NTILE`/
> `LEAD`/`LAG`/`FIRST_VALUE`/`LAST_VALUE`/`NTH_VALUE` 作裸列名 → 语法错误
> （保留字，反引号可用）；`UNBOUNDED`/`PRECEDING`/`FOLLOWING`/`CURRENT`/
> `UNKNOWN`/`RESPECT`/`NULLS`/`FIRST`/`LAST` 是非保留字，裸写仍是标识符；
> 帧的 `?` 边界为纯拒绝臂（未词法化，先报 Syntax）；`INTERVAL` 边界自
> 第十七片起直译（`FrameBound.unit`）。
> 集合运算片后新增可达（测试断言）：`TABLE t`（1707）与
> `VALUES ROW(…)`（1708）因词法器新增 `TABLE`/`VALUES`/`ROW` 保留字而可达，
> 含 `SELECT 1 UNION TABLE t` / `SELECT 1 UNION VALUES ROW(1)` 形态；
> `UNION`/`INTERSECT`/`EXCEPT`/`TABLE`/`VALUES`/`ROW` 作裸列名 → 语法错误
> （保留字），反引号形式仍是标识符。（`WITH`/CTE 入口自查询组合片起已直译。）
> DML 片后新增可达（测试断言，消息见 §3.6）：`LOW_PRIORITY/HIGH_PRIORITY/
> DELAYED`、`PARTITION (…)`、`DELETE QUICK`、`DELETE IGNORE`、多表
> `UPDATE`/`DELETE`、`INSERT … SET`、`VALUES (DEFAULT)` / `SET a = DEFAULT`。
> DML 扩展片起 `REPLACE`、`ON DUPLICATE KEY UPDATE`、`INSERT/UPDATE IGNORE`、
> `UPDATE/DELETE ORDER BY`+`LIMIT` 已直译（`LIMIT 1, 2` 报 Syntax）。
> `INSERT`/`INTO`/`UPDATE`/`SET`/`DELETE`/`REPLACE`/`KEY`/
> `DEFAULT`/`PARTITION` 作裸列名 → 语法错误（保留字）；`DUPLICATE`/`QUICK`/
> `VALUE` 是非保留字，裸写仍是标识符（`IGNORE` 是保留字）。
> 算术/一元/普通函数片后新增可达（测试断言）：模式限定 `db.f(…)`（1599）、
> 命名实参 `=>`（词法器）、`VARIADIC` 实参（词法器）；`COALESCE`/`LEFT`/
> `RIGHT` 自窗口/关键字函数片起已直译，`IF`/`DATE(...)`/`TIME(...)` 等
> 其余关键字函数仍走 `function call (keyword)`。`COALESCE`/`FILTER` 作
> 裸列名 → 语法错误（保留字/上下文 token），反引号形式仍是标识符。
> CASE/CAST 片后 `CASE`/`CAST`/`CONVERT` 作裸列名仍是语法错误（保留字），
> 但表达式本身已直译。
> CASE/CAST 片后新增可达（测试断言，消息见 §3.9）：`CAST(a AS BINARY/JSON/
> DOUBLE/FLOAT/REAL/YEAR/NCHAR)` → `CAST target type`；`CAST(a AS CHAR
> CHARACTER SET utf8)` → `CAST target type CHAR with charset/BINARY`；
> `CAST(a AS CHAR ARRAY)` → `CAST ... ARRAY`；`CONVERT(a USING utf8)` →
> `CONVERT ... USING`；`DATE(...)`/`TIME(...)`/`TIMESTAMP(...)` 等关键字
> 函数仍走 `function call (keyword)`。`DATE`/`TIME`/`TIMESTAMP`/`SIGNED`/
> `DATETIME`/`TEXT` 是非保留字，裸写作列名仍可用；`CHAR`/`CONVERT`/
> `UNSIGNED`/`ARRAY` 是保留字，裸写作列名 → 语法错误。
> DML/查询杂项片后新增可达（测试断言，消息见 §3.14）：`INSERT/UPDATE/
> REPLACE` 的优先级 → `INSERT/UPDATE/REPLACE priority`（`Priority` 三臂已
> 直译但只有 `DELETE` 消费）；`GROUP_CONCAT(… ORDER BY …) OVER (…)` →
> `GROUP_CONCAT ... OVER`；`0b101` → `bit literal`；table optimizer hint
> （`DELETE`/`UPDATE` 多表动作内）→ `table optimizer hint`。
> 算术补全 + CAST 剩余目标片后新增可达（测试断言，消息见 §3.15）：
> `CAST(a AS VECTOR(n))` → `CAST target type (VECTOR)`；
> `DATE_ADD(a, INTERVAL …)`/`ADDDATE(a, …)`/`SUBDATE`/`DATE_SUB(…)` →
> `function call (non-keyword)`（`builtinDateAdd`/`builtinDateSub`/
> `addDate`/`subDate` 词法化）；`d + INTERVAL (expr) HOUR`（括号化数量）
> → `function call (keyword)`（`INTERVAL` 在 `FunctionNameConflict`
> 关键字函数路径，移进胜出，TiDB 同形）；`CAST(a AS FLOAT(54))` →
> `Syntax{Too-big precision … Maximum is 53}`（span = FloatOpt）；
> `INTERVAL`/`DAY_HOUR` 等保留字裸写作列名 → Syntax（反引号可用）。
> 自本片起**不再可达**（已转直译）：位运算 `| & << >>`、二元 `DIV`/
> `MOD`、`^`、`expr ± INTERVAL n unit`（含反序拼写）与 `CAST` 的
> `YEAR/JSON/DOUBLE/FLOAT/REAL` 目标。`SimpleExpr pipes SimpleExpr`
> （`||` CONCAT）因词法器恒产出 `pipesAsOr` 而不可达（防线保留）。
> 自本片起**不再可达**（已转直译）：多表 `UPDATE`/`DELETE`（两形态）、
> `DELETE IGNORE`/`QUICK`/`LOW_PRIORITY`、`INSERT … SET`、`SELECT … FROM
> DUAL`、hex 字面量、行构造器、`TABLE t`（含 `UNION TABLE t`）、
> `GROUP_CONCAT` 聚合内 `ORDER BY`/`SEPARATOR`。`SEPARATOR` 自本片词法化
> 为保留字（裸写列名 → 语法错误，反引号可用）。
> 聚合/窗口剩余 + JOIN 剩余片后新增可达（测试断言，消息见 §3.16）：
> `BIT_AND(DISTINCT a)` → Syntax（位聚合无 DISTINCT 备选）；
> `STDDEV_POP(a, b)` → Syntax（单实参产生式）；`FROM f(a)` →
> `table function in FROM`；`LATERAL (SELECT 1) d` 与
> `t1 JOIN LATERAL …` → `LATERAL derived table`；`GROUP_CONCAT(… ORDER BY …)
> OVER (…)` → `GROUP_CONCAT ... OVER`；单边界 `ROWS 1 FOLLOWING`、
> `BETWEEN` 缺 `AND`、`ROWS INTERVAL DAY PRECEDING`（数量缺失）→
> Syntax。（帧 `?` 同片还是 Syntax，第十八片起转直译。）
> 自本片起**不再可达**（已转直译/移除拒绝）：`BIT_AND/BIT_OR/BIT_XOR`、
> `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP` 聚合（含 `DISTINCT`/`ALL`
> 与 `OVER` 窗口）、窗口帧 `INTERVAL <expr> <unit>` 边界、无别名派生表
> `FROM (SELECT …)`（含 JOIN/逗号清单/集合运算内）。
> DDL 剩余 + 变量/参数片后新增可达（测试断言，消息见 §3.17）：
> `/*+ … */` → 词法层 `table optimizer hint (/*+ ... */)`（此前按注释
> 静默跳过——本片转为显式拒绝）；`SET NAMES …` / `SET CHARACTER SET …` →
> 精确拒绝（词法化 `NAMES` 后可达）；`CREATE DEFINER = CURRENT_USER VIEW`
> → `VIEW DEFINER`；`SET @'a b'` → 词法层 `quoted variable name`；
> `USING RTREE` → Syntax；`DROP INDEX i`（缺 ON）→ Syntax；
> `UPDATE t SET @a := 1` → Syntax（左值必须是 ColumnName）；裸 `@` →
> Syntax。自本片起**不再可达**（已转直译）：`INSERT/UPDATE/REPLACE` 的
> `LOW_PRIORITY/HIGH_PRIORITY/DELAYED`、DML 目标表与 SELECT 源的
> `PARTITION (…)`、`VALUES (DEFAULT)` / `SET col = DEFAULT`、ALTER TABLE
> 的 `MODIFY`/`CHANGE`/`DROP PRIMARY KEY`/`DROP INDEX`/`DROP FOREIGN KEY`/
> `RENAME`（全形态）/`ALTER COLUMN SET\|DROP DEFAULT`、`ADD … FIRST/AFTER`、
> `CREATE TABLE … LIKE`、`CREATE INDEX … USING BTREE\|HASH`、
> `DROP INDEX … ON`、`ALGORITHM`/`SQL SECURITY` 视图修饰、帧 `?`、
> `LIMIT ?`、`LEAD/LAG(a, ?)`、`@var`/`@@var` 表达式与 `SET @a = 1`/
> `SET @@x = 1` 语句。`ALGORITHM`/`SECURITY`/`SQL`/`GLOBAL`/`LOCAL`/
> `SESSION`/`MODIFY`/`TEMPORARY`/`NAMES`/`DEFINER`/`INVOKER`/`MERGE`/
> `TEMPTABLE`/`UNDEFINED` 等自本片词法化（多为非保留字，canonical unparse
> 的 `KEYWORDS` 反引号集合同步扩充；裸写作列名需反引号才能保持 canonical
> 稳定）。`?` 自本片词法化（`paramMarker`）。

## 6. 剩余桩与风险表

### 6.1 总量

`grep -cE '^\s+[0-9]+ => \{ //'`（生成动作臂行数）= **1,992**（第十九片
+3 新产生式）。其中已直译 **≥745** 臂（上片 590 + 第十九片 155 桩转直译；
`TODO(adapt)` = **1,083**，实测 `grep -c "TODO(adapt)"`）、纯拒绝臂与
空/原生臂的精确拆分随第十九片 agent 中断未留分类账（逐臂账本以
`docs/ACTION-TRANSLATION-MYSQL.md` §4 的行号快照与 §3.18 测试为准），
`yyerror(` 总数实测 **574**。历史口径：聚合/窗口剩余 + JOIN 剩余片把 10 个
`SumExpr` 原桩（位聚合 6 + 方差族 4）与 2 个窗口帧 `INTERVAL` 纯拒绝臂转
直译；上游原本就无动作的空/原生臂 **16**（`CreateViewSelectOpt` 的
`SetOprStmt`/`SelectStmt`/`SelectStmtWithClause` 三臂补了显式直通，仍属
原生形态）、仍是 `TODO(adapt)` 的桩 **1,287**（生成物口径；adapted 语法里
1,288 处，差额 1 为合并/不可达臂）；分项合计 1,988，与 grep 臂数的差额 1
为生成器骨架/合并臂口径。防御性拒绝由 487 处增至 **502** 处（本片动作内
新增 16 处校验——位聚合 OVER 6 + 方差族 DISTINCT/OVER 8 + 帧的 TimeUnit
载荷 2——移除 derived-table-alias 1 处）。

**片 38 实测（生成物口径）**：`parser_gen.rs` **142,742 行**，sha256
`12a10036098633352e165df921a65726d5c7af076cd0f538c86cfee291202103`；
`TODO(adapt)` **1,071**（1,083 → −12）；生成物 `yyerror(` **800**
（`unsupported: ` 前缀 765）；`yyaction_*` 动作子函数 **2,002**；grammar
`yyerror(` **798**。历史统计中的 `1,997`/`1,083`/`784` 为片 37 口径。

**片 39 实测（生成物口径）**：`parser_gen.rs` **143,859 行**，sha256
`ba0dc54f594c4079a0b0d20f263975b726e1def10736bfc85c96eca109f33f9d`；
`TODO(adapt)` **944**（1,071 → **−127**：Show/Explain 规则族 106 桩 +
`ExplainableStmt: SubSelect`、`Int64Num`、`Username`/`Rolename*`、
`FulltextSearchModifierOpt`、`FunctionNameOptionalBraces`、`UpdateIndexesOpt`
21 桩）；生成物 `yyerror(` **877**（`unsupported: ` 前缀 **802**）；
`yyaction_*` 动作子函数 **2,003**（`=> Some(yyaction_` 分派 2,003；新增
1 条产生式/1 个动作子函数）；grammar `yyerror(` **875**；纯拒绝动作函数
实测 165 → **198**（+33，见 §5）。历史统计中的 2,002/1,071/800/798 为
片 38 口径。

**片 40 实测（生成物口径）**：`parser_gen.rs` **147,305 行**，sha256
`2f99238ab0ffb13dfa3b7f2c5da301c376a282fe59048937328302c8d0ff5547`；
`TODO(adapt)` **712**（944 → **−232**）；生成物 `yyerror(` **1038**
（`unsupported: ` 前缀 **924**）；`yyaction_*` 动作子函数 **2,031**
（`=> Some(yyaction_` 分派 2,031）；grammar `yyerror(` **1036**；纯拒绝
动作函数 198 → **217**（+19，见 §5）；bison 冲突 84 → **0**（`ExplainFormatType`
重叠备选清理，见 §3.22）。新增/改动动作的防御性拒绝与语法拒绝均带精确 span；
历史统计中的 2,003/944/877/802/875/198 为片 39 口径。

**片 41 实测（生成物口径）**：`parser_gen.rs` **146,558 行**，sha256
`5edd11d229b642b850355dc6b5e3a802114156e29ce445f73f2b347636c918e4`；
`TODO(adapt)` **593**（712 → **−119**；grammar 662）；生成物 `yyerror(`
**1,101**（`unsupported: ` 前缀 **987**）；`yyaction_*` 动作子函数
**1,995**（`=> Some(yyaction_` 分派 1,995；新增 40 条规则、移除 76 条旧
过程复合体/被替换规则动作）；grammar `yyerror(` **1,099**；纯拒绝动作
函数（含默认赋值形式）**216 → 189**（unsupported 155 → 128 / syntax 61
不变，见 §5；上片账本记 217 为旧计法 +1）；bison **0 冲突**；
`scripts/regen.sh --check my` 字节一致。本片直译/新增动作的 `yyerror`
调用（1,038 → 1,101）带精确 span；历史 502 处防御性拒绝清单口径不变，
新增/改写的防御与语法拒绝以 §3.23/§5 及 `tests/my_gap41_roundtrip.rs`
为准。

16 个原生臂（未改动，上游动作本身就是空/直通）：
`KeyOrIndexOpt`、`ColumnKeywordOpt`、`PrimaryOpt`、`DefaultKwdOpt`、
`AsOpt`(2)、`RestrictOrCascadeOpt`、`EqOpt`、`IntoOpt`、`OptionalBraces`(2)、
`OptWild`(2)、`OuterOpt`、`StatsPersistentVal`(2)、`OptTable`、`OptInteger`、
`optValue`。

DML 片把原本无动作的 `PriorityOpt: Priority` 与
`TableOptimizerHintsOpt: TableOptimizerHints` 补成显式拒绝（19 → 17）；
算术片把 `ExpressionListOpt: ExpressionList` 补成显式直通（17 → 16）。

### 6.2 静默默认桩风险表（必须逐条记住）

| 风险点 | 现状 | 处置 |
|---|---|---|
| 顶层 `Statement` 的 96 个非 SELECT 备选仍是桩 | 若其子动作不写 `.statement`，骨架默认得到 `Statement::Unsupported`（**默认哨兵**） | `StatementList` 动作检测 `Unsupported` → `unsupported: statement`，不静默跳过。当前最小词法器下多数非 SELECT 语句在更早处语法错误 |
| `EmptyStmt` 与“未译语句”同形 | `EmptyStmt` 显式写 `Statement::Empty`；未译桩是 `Unsupported` | `StatementList` 只跳过 `Empty`，拒绝 `Unsupported` |
| `<item>` 规则默认整 union 克隆 | 同标签默认传递安全；`<ident>` → `<item>` 会丢载荷 | `TableAsName: Identifier` 已显式搬运（§1.4） |
| 未译子句的非空备选只改 wrapper | 若 wrapper 是 `A: B`（`B` 是 action 桩），默认会把 `B` 的 `Default` 传上来 | 在 wrapper 备选上直接插入拒绝动作（如 `WindowClauseOptional: WindowClause`），**不依赖**子产生式自身动作；已直译的 wrapper（`OrderByOptional`/`SelectStmtLimitOpt`/`SelectStmtGroup`/`OptWindowingClause`）改为显式上传 `Item` |
| `simple_select` 的选项/子句被忽略 | `SelectStmtOpts` 空臂/`SELECT DISTINCT`/`SELECT ALL` 已直译；其余选项（hints/priority/SQL_*）显式拒绝 | `DISTINCT`/`ALL` 不会静默变成普通 SELECT；`SELECT ALL` 的 `explicit_all` 进入 AST 并由 unparse 重建。`ALL`+`DISTINCT` 共存报 Syntax |
| ORDER BY 的 `NullOrder` | 上游：未写方向 → `NullOrder=true`，显式 ASC/DESC → `false` | AST 保留该布尔；unparse 只在 `null_order && !desc` 时省略方向，显式 `ASC` 必须重建，否则再解析 AST 不同构 |
| LIMIT 的 canonical 形态 | 上游三种拼写（`n` / `offset, n` / `n OFFSET m`）同一 `ast.Limit` | AST 同构；unparse 统一为 `LIMIT [offset,] count`。`n OFFSET m` 输入规范化后 `ValueExpr.offset` 数值位置会变，故只在 canonical 输入上要求逐字节同构 |
| ORDER BY 位置引用 | 上游把整数 `ValueExpr(int64)` 改写为 `ast.PositionExpr` | 已直译（`ByItem::new`）：`ORDER BY 1` → `PositionExpr{n:1}`，unparse 输出 `1`；非整数字面量保持 `ValueExpr` |
| JOIN 的 canonical 形态 | `JOIN`/`INNER JOIN`/`CROSS JOIN` 同 AST（`CrossJoin + On`）；`LEFT|RIGHT OUTER` 与 `LEFT|RIGHT` 同 AST；`NATURAL`/`STRAIGHT_JOIN`/`USING` 具独立字段 | unparse 统一为 `JOIN … ON|USING` / `LEFT|RIGHT JOIN …`；无 ON/USING 的 `JOIN`/`INNER`/`CROSS` 输出逗号（与既有 `TableRefs` 一致）；`NATURAL [LEFT|RIGHT] JOIN`、`STRAIGHT_JOIN`、`FULL JOIN` 保留拼写（OUTER 省略）。因此非 canonical 输入只保证 AST 结构/值等价，位置随拼写变化 |
| `FULL` 的别名歧义 | MySQL/TiDB 里 `FULL` 是非保留字，`t1 FULL JOIN …` 在 LALR 下会被归约成裸表别名（`t1 AS full` 再 JOIN） | 词法器在“前一个 token 能结束表引用/`ON` 表达式（identifier/`)`/字面量）+ 后面紧跟 `[OUTER] JOIN`”时产出专用 token `fullJoin`，语法构造 `JoinType::FullJoin`。`AS full`、表名 `full`、`,` 后 `full`、反引号 `` `FULL` ``、不带 JOIN 的裸别名 FULL 均保持非保留字语义 |
| `LATERAL` / 表函数 | TiDB v8.5 语法没有 `LATERAL` 派生表与表函数（第十七片复核：parser.y 全文含 hint 语法 grep LATERAL 零命中，无 `TableFunc`/`JSON_TABLE` 产生式）；`LATERAL` 在 MySQL 8 是保留字 | `lateral` token（仅用于拒绝）+ 4 条语法末尾拒绝规则保持精确拒绝（上游对二者直接语法错误，消息是该边界的忠实描述）；反引号 `` `lateral` `` 可作标识符 |
| `TableSource.offset` 的引入 | 上游 `TableSource` 无位置字段；本片按表名起点补 `offset` | 裸别名 canonical 化（补 `AS`）会移动后续字节位置，故 `t1 x` 与 `t1 AS x` 的 AST 不再逐字段相等；只对 canonical 输入要求 AST（含位置）同构 |
| `SelectField::text` / projection offset | 上游依赖源文本切片 | 本片不填充；AST 位置用 `offset` 字段。`text` 恒空串，文档化偏差 |
| 字符串字面量拼接 | 上游同时维护 projection offset | 本片只拼接值；offset 取首字面量 |
| 整数溢出 | 上游 `intLit` 可为 uint64/超大整型 | 本片词法按 i64 解析，溢出报 Syntax（`integer literal out of range for i64`），不静默回绕 |
| 十六进制/位字面量 | 上游有 `hexLit`/`bitLit` token | 本片词法显式 Unsupported，不拆成 `0` + 标识符 |
| TiDB 专有语句 | ADMIN/SPLIT/PLACEMENT/FLASHBACK/CALIBRATE/TRACE/RECOMMEND/TIFLASH；以及 `CREATE/ALTER/DROP/SHOW PLACEMENT`、`CREATE/DROP BINDING`、`SET CONFIG`、`SHOW STATS/BINDINGS`、`PLAN REPLAYER`、`IMPORT INTO` | 词法器在**语句起始位置**拦截单关键字与双词前缀，报 `Unsupported{production:"TiDB-specific statement <WORDS>"}`；非语句起始同名单词仍是标识符 |
| WHERE 谓词的优先级 | 上游靠 bison 声明裁决 | 本片不改优先级声明：`pipes/or` < `andand/and` < `between` < 比较/`is`/`like`/`in` < `not`。实测 `NOT a = 1` = `NOT(a = 1)`（内层 `Expression: BoolPri` 无规则优先级 → `=` 移进），`NOT a AND b` = `(NOT a) AND b`（`%prec not` 归约）；测试断言（`tests/my_where_roundtrip.rs::boolean_precedence`） |
| 比较链 | MySQL 左结合 | `a = b = 1` → `Eq(Eq(a,b),1)`，不报错、不改写 |
| `LIKE … ESCAPE` | 上游要求单字节；空串回退 `\\` | 同左；超过 1 字节 → `ParseError::Syntax`（`ESCAPE must be a single character`）。AST 存 `escape: u8`，缺省反斜杠不输出 ESCAPE |
| `SimpleExpr: SubSelect` | 上游构造 `SubqueryExpr` | 本臂**显式拒绝**（`unsupported: subquery expression`）。若不改，`(` Expression `)` 直译后 `SELECT (SELECT 1)` 会落进骨架默认值得到 `Expr::Empty`（静默桩） |
| 新关键字的标识符代价 | MySQL 里 `ESCAPE`/`OFFSET`/`FULL`/`ROLLUP`/`SUM`/`MIN`/`MAX`/`AVG` 是非保留字；`GROUP`/`HAVING`/`WITH`/`OVER`/`ALL`/`ORDER`/`BY`/`ASC`/`DESC`/`LIMIT`/`UNION`/`INTERSECT`/`EXCEPT`/`TABLE`/`VALUES`/`ROW` 是保留字 | 本片按关键字词法化；**非保留字**经语法 `Identifier: UnReservedKeyword` 仍可裸写为标识符，且关键字 token 携带 `ident` 原文（修复空串名字）；保留字裸写作列名 → 语法错误，需反引号。`XOR/ILIKE/REGEXP` 仍未词法化；`DIV`/`INTERVAL`/时间单位族/`DATE_ADD` 等自算术补全片起词法化（见 §7） |
| 聚合函数名的上下文 token | TiDB scanner 只在标识符**紧跟** `(` 时把 `COUNT`/`SUM`/`MIN`/`MAX`/`GROUP_CONCAT`（第十七片起含 `BIT_AND`/`BIT_OR`/`BIT_XOR`/`STDDEV_POP`/`STDDEV_SAMP`/`VAR_POP`/`VAR_SAMP`）映射到 `builtin*`；`AVG` 始终是非保留字 token `avg`；非 `(` 位置是普通标识符/UnReservedKeyword | 同左（`lexer::ident_or_keyword` 检查 `end` 处字节是否为 `(`，不跳过空白）；unparse 的 `KEYWORDS` 反引号集合覆盖全部上下文聚合名 | `COUNT(*)`/`BIT_AND(a)` 可解析；`COUNT (*)`/`BIT_AND (a)` 先得语法错误（与 TiDB 一致），不会被静默当成聚合；裸 `bit_and`/`stddev_pop` 列名 canonical 反引号化 |
| 聚合的 canonical 形态 | 上游 `COUNT(*)` 与 `COUNT(1)` 同构（合成 `ValueExpr(1)`，无法区分） | `unparse` 对 `f=count && args=[Int(1)] && !distinct` 统一输出 `COUNT(*)`；其余输出 `NAME(args)`（大写函数名，`DISTINCT` 前缀按 AST 重建；第十七片起覆盖 `BIT_AND/BIT_OR/BIT_XOR/STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP`） | 两种输入得到同一 AST；canonical 输入（`COUNT(*)`）再解析逐字段同构 |
| 聚合内 DISTINCT/ALL/ORDER BY/OVER | 上游支持 `COUNT(DISTINCT …)`、`SUM(DISTINCT …)`、`GROUP_CONCAT(… ORDER BY …)`、`… OVER …` | 窗口/关键字函数片起 `DISTINCT`/`ALL` 与 `OVER` 直译；`GROUP_CONCAT` 的 `ORDER BY` 仍显式拒绝（`GROUP_CONCAT (ORDER BY inside aggregate)`），`FILTER` 为 adapt 扩展（TiDB 无产生式，语法顺序 OVER→FILTER） | `COUNT(DISTINCT)`/窗口不再产生错误 AST；`GROUP_CONCAT` 不静默降级 |
| GROUP BY 复用 `ByItem` | 上游 `GroupByClause.Items` 与 `OrderByClause.Items` 同型，整数字面量改写为 `PositionExpr`，且 `ByList` 允许 `ASC`/`DESC` | 同左：`GROUP BY 1` → `PositionExpr{n:1}`；`GROUP BY a DESC` 可解析并进入 `ByItem.desc` | canonical unparse 与 ORDER BY 逐项一致；`WITH ROLLUP` 独立布尔 |
| HAVING 的位置与表达式 | 上游 `HavingClause` 只有 `Expr`；表达式走完整 `Expression` | AST 增加 `offset`（`HAVING` 起点）；表达式复用 WHERE 片全部优先级/括号节点 | HAVING 中聚合、比较、AND/OR 均按 WHERE 同构重建 |
| GROUP/HAVING 的接线 | 上游在 `SelectStmtBasic`/`SelectStmtFromTable`/非 FROM `SelectStmt` 三处写入 `GroupBy`/`Having` | 三处均已接线；`SelectStmtBasic` 的 `HavingClause` 在 FROM 形态下为空臂，`SelectStmtFromTable` 的非空 HAVING 覆盖之（与上游同序） | `SELECT 1 HAVING …`、`SELECT … FROM t … HAVING …`、`GROUP BY … HAVING …` 均进入 AST |
| 集合运算的结合性/优先级 | TiDB `SetOprClauseList` 是左递归平铺列表，`UNION`/`INTERSECT`/`EXCEPT` 无优先级差异（不同于 MySQL 8 的 INTERSECT 高优先级） | 同左：`a UNION b INTERSECT c` 平铺 `[a, b(Union), c(Intersect)]`；只有显式括号才产生嵌套分组。测试 `associativity_is_flat_and_left_to_right` |
| 集合运算的 canonical 形态 | 上游 `SetOprSelectList.Restore` 对嵌套分组**恒加括号**；`UNION DISTINCT` 与 `UNION` 同 AST | 同左：嵌套 `SetOprItem::SelectList` 输出 `( … )`，`DISTINCT` 省略；`(SELECT 1) UNION (SELECT 2)` 与 `SELECT 1 UNION SELECT 2` 不同构，各自 canonical 稳定 |
| 尾操作数 ORDER BY/LIMIT 上提 | 上游把尾 `SelectStmt` 的 `OrderBy`/`Limit` 移到 `SetOprStmt` 并清空 | 同左；非尾操作数与括号分组内的 `ORDER BY`/`LIMIT` 保留在其 `SelectStmt`/分组上 |
| `SubSelect` 进入 AST 的路径 | 上游 `SubSelect` 是 `*ast.SubqueryExpr` | 本片新增 `Expr::SubqueryExpr`；`SimpleExpr: SubSelect` 仍显式拒绝，故只经集合运算操作数可达；`unparse` 恒输出 `( … )` |
| 递归 CTE | 上游 `WithClause.IsRecursive` 传播到各 CTE；语义层再校验递归体 | 本片**仅结构性**支持：记录/重建 `RECURSIVE`，不校验自引用与终止条件；`tests/my_compose_roundtrip.rs` 只断言结构 |
| 派生表别名 | MySQL 语义要求派生表有别名（语义层报错）；上游 `TableAsNameOpt` 可选，空 `AsName` 进 AST | 第十七片起同构接受：`TableFactor: SubSelect TableAsNameOpt`（1794）空别名进 AST（`as_name=""`），canonical 输出无别名形态（再解析同构，不猜测语义层错误）；`( TableRefs )` 仍拒绝 |
| `SubqueryExpr` 标志 | 上游对 IN/比较子查询置 `MultiRows`，对 EXISTS 置 `Exists` | 不进入 AST；行为由 `PatternInExpr.sel` / `CompareSubqueryExpr` / `ExistsSubqueryExpr` 变体表达，canonical 不变 |
| WITH/CTE 的静默风险 | `SelectStmtWithClause` / `SetOprStmt` 的 WITH 备选若是桩，`<statement>` 默认克隆会丢弃 WITH 子句 | 查询组合片起全部直译（1718–1719、1891–1892、536、2498）；`<statement>` 解包时校验 Select/SetOpr/Update/Delete 载荷，异常载荷显式 `Unsupported`（不静默丢 WITH）。测试断言 CTE 链/递归/集合运算/DML 与 AST 位置 |
| `TABLE`/`VALUES`/`ROW` 保留字 | 上游是保留字；本片此前未词法化，`TABLE t` 先得语法错误 | 词法器新增三 token，使 1707/1708 拒绝臂可达（`Unsupported{TABLE statement}` / `{VALUES statement}`）；裸列名报语法错误，反引号可作标识符 |
| 关键字 token 的 `ident` 载荷 | TiDB scanner 对标识符与关键字都写 `lval.ident` | 本片同左。若遗漏，`SELECT escape/offset` 会经 `UnReservedKeyword` 得到**空串**列名（静默错误）；`tests/my_lexer.rs::*` 与 `my_order_limit_roundtrip.rs::keyword_identifiers_need_backticks` 断言 |
| `INSERT` 的列清单 nil vs 空切片 | 上游 `Columns []*ast.ColumnName` 用 nil 表示“无列清单”，空切片表示 `INSERT INTO t () …` | AST 用 `Option<Vec<ColumnName>>` 区分；canonical 分别输出无清单 / `()`。两者不同构，各自稳定 |
| `INSERT … SELECT` 与括号化查询 | 上游 `InsertValues` 的 `SelectStmt` 与 `SubSelect` 两个入口都把查询写进 `Select`，后者置 `IsInBraces` | 同左：`INSERT INTO t SELECT 1` 与 `INSERT INTO t (SELECT 1)` 是不同 AST（`is_in_braces`），canonical 各自稳定 |
| DML 的 `OFFSET`/位置语义 | 上游 DML 节点无位置字段（`dmlNode` 只有 `text`） | 本片补 `InsertStmt.offset`/`UpdateStmt.offset`/`DeleteStmt.offset` 与 `Assignment.offset`（字节偏移）；`ColumnName` 不新增字段（与 `ColumnNameExpr` 共用），INSERT 列清单的列位置不建模 |
| DML 的 `ORDER BY`/`LIMIT` | 上游 `DeleteStmt.Order/Limit`、`UpdateStmt.Order/Limit` 支持 | DML 扩展片起直译：AST 补 `order`/`limit`（`Limit{count, offset:None}`）；canonical 位于 WHERE 之后；`LIMIT offset, count` 不在 `LimitClause` 产生式内（报 Syntax） |
| `Priority` 的默认值 | 上游 `NoPriority` 是枚举零值 | 本片用 `Item::Empty` 表示“未写”；`LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED` 全部显式拒绝（`statement priority`），不进入 AST |
| `INSERT … SET` 与 `INSERT IGNORE` | 上游 `Setlist=true` / `IgnoreErr=true` | `INSERT/UPDATE IGNORE` 已直译（`ignore_err`）；`INSERT … SET` 与 `DELETE IGNORE` 仍显式拒绝；`InsertStmt.setlist` 字段存在但解析恒为 `false`（unparse 对手工构造的 `true` 输出 `/* unsupported: … */`，不输出错误 SQL） |
| `VALUES (DEFAULT)` | 上游构造 `ast.DefaultExpr` | AST 无 `DefaultExpr`；`ExprOrDefault: "DEFAULT"` 显式拒绝 `DEFAULT value`。`DEFAULT` 已词法化为保留字，避免被静默当成列引用 |
| 多表 DML | 上游 `DeleteStmt.IsMultiTable`/`Tables`、`UpdateStmt` 的 `TableRefs` | 多表 `UPDATE`/`DELETE` 全部显式拒绝；单表 `UPDATE` 的 `TableRef` 只接受 `*ast.TableSource`（Join 即拒绝） |
| `SET` 作为 TiDB 双词前缀 | `SET CONFIG` 是 TiDB 专有语句（词法器语句起始双词拒绝） | `SET` 现在是关键字 token；词法器的前缀保留判据从“identifier”放宽为“带 ident 载荷的非字符串 token”，`SET CONFIG` 的 `Unsupported` 行为不变（`my_lexer.rs` 断言） |
| 算术优先级/结合性 | 上游完全由 `%left '|'` … `%left '~' neg` / `%right not` 声明裁决（`^` 高于 `* /`，位运算低于比较） | 本片不改优先级声明；`+ - * / %`、一元 `+ - ~ !`、位运算 `| & ^ << >>` 与 `DIV`/`MOD` 全部直译，unparse 的优先级层级镜像语法声明（`OR` < `XOR` < `AND` < 比较 < `|` < `&` < 移位 < `+ -` < `* / % DIV MOD` < `^` < 一元）。测试断言 `1 + 2 * 3`、`a ^ b * c`、`1 & 2 + 3`、`a | b & c`、`a | 1 = 2`、`a << 2 >> 1`（`tests/my_arith_cast_roundtrip.rs`） |
| 一元 `-` 不折叠 | 上游 `'-' SimpleExpr` 构造 `UnaryOperationExpr{opcode.Minus}`，负数常量不并入字面量 | 同左：`SELECT -1` 是 `UnaryOperationExpr` 包 `ValueExpr(1)`；unparse 输出 `-1`，再解析同构 |
| 一元 `!` 与 `NOT` 区分 | 上游 `'!' SimpleExpr` → `opcode.Not2`；`"NOT" Expression` → `opcode.Not`（另有未词法化的 `not2` 备选） | 本片 `!` 返回 ASCII `'!'` 走 1439 臂（`Not2`），`NOT` 走 673 臂（`Not`）；unparse 分别输出 `!x` / `NOT x`，AST 可区分 |
| `||` 与 `&&` 的语义 | 上游 scanner：`||` 在无 `PIPES_AS_CONCAT`（默认）时产出 `pipesAsOr` → `logOr` → `opcode.LogicOr`；`&&` → `andand`（与 `AND` 同值）；`PIPES_AS_CONCAT` 模式才产出 `pipes` → CONCAT 函数 | 本片不建模 sql_mode，按默认模式恒产出 `pipesAsOr`/`andand`（`pipes` 永不产出，CONCAT 拒绝臂 1443 保留为防线）；`a || b` 与 `a OR b` 同 AST，canonical 输出 `OR`；`a && b` 输出 `AND`。测试断言（`tests/my_arith_cast_roundtrip.rs::pipes_is_logical_or_and_ampamp_is_logical_and`） |
| `INTERVAL` 数量的括号化 | 上游 `BitExpr '+' "INTERVAL" Expression TimeUnit` 的数量是完整 `Expression`（`1 + 2` 整体进 AST）；`INTERVAL` 同时在 `FunctionNameConflict` 关键字函数名单里，`INTERVAL (…)` 走关键字函数路径（移进胜出） | 同左：数量按 `Expression` 平铺进 AST、canonical **不加括号**平铺输出（补括号会被 `INTERVAL(…)` 关键字函数路径截走、不可再解析）；`d + INTERVAL (1 + 2) HOUR` 显式拒绝 `function call (keyword)`（TiDB 同形）。测试断言 |
| `DATE_ADD`/`ADDDATE` 函数形态 | 上游 `FunctionCallNonKeyword` 的 `FunctionNameDateArith(MultiForms)` 三臂构造 FuncCallExpr + TimeUnitExpr（scanner 把 `DATE_ADD(` 映射到 `builtinDateAdd`） | 本片不译这三臂（`SimpleExpr: FunctionCallNonKeyword` 显式拒绝 `function call (non-keyword)`）；词法器在 `DATE_ADD`/`DATE_SUB` 紧跟 `(` 时产出 `builtinDateAdd`/`builtinDateSub`（裸写仍是非保留字 `dateAdd`/`dateSub`），`ADDDATE`/`SUBDATE` 恒为 NotKeywordToken——不会静默当普通函数丢单位 |
| `REAL` 与 `REAL_AS_FLOAT` | 上游按 `REAL_AS_FLOAT` sql_mode 在 `TypeFloat`/`TypeDouble` 二选一 | 本片不建模 sql_mode，按默认（无该 mode）取 `TypeDouble` (22, -1)，与 DDL 类型片 `REAL`→`Double` 归一一致；canonical 输出 `DOUBLE` |
| `CAST(x AS FLOAT(p))` 的精度 | 上游只把精度用于类型改判（`p >= 25` → Double；`p >= 54` 报 `ErrTooBigPrecision`），flen/decimal 恒为默认值——输入精度被丢弃 | 同左：`FloatOpt` 不进 AST（canonical `CAST(a AS FLOAT(30))` → `CAST(a AS DOUBLE)`）；`p >= 54` 报 `Syntax{Too-big precision … specified for 'CAST'. Maximum is 53.}`（span = FloatOpt）；`FLOAT(10)` → `CAST(a AS FLOAT)` |
| `CAST(x AS DOUBLE PRECISION)` | TiDB v8.5 `CastType` 没有 `DOUBLE PRECISION` 备选（MySQL 官方语法有） | 本片按任务口径新增 adapt 增补臂（与 `"DOUBLE"` 臂同型 `TypeDouble (22,-1)`），canonical 统一 `DOUBLE`——相对上游的接受面扩展（同 `VARCHAR`/`TEXT`/`TIMESTAMP` 先例） |
| 时间单位关键字的标识符代价 | 复合单位（`DAY_HOUR`/`YEAR_MONTH` 等 11 词）是 MySQL 保留字；简单单位（`DAY`/`SECOND`/`SQL_TSI_*` 等 17 词）是非保留字 | 本片按关键字词法化；复合单位裸写作列名 → Syntax（反引号可用），简单单位经 `UnReservedKeyword` 仍可裸写（unparse 裸写）；unparse 的 `KEYWORDS` 反引号集合已同步新增 `DIV`/`INTERVAL`/复合单位 |
| 普通函数名的词法边界 | 上游 `FunctionCallGeneric` 用 `identifier` 终端（真标识符），关键字函数名走 `FunctionCallKeyword`；聚合名只在紧跟 `(` 时成为 `builtin*` | 同左：`f(...)` 直译；`COALESCE`/`LEFT`/`RIGHT` 经 `FunctionNameConflict` 白名单直译（`Tp=Keyword`），其余关键字名（`IF(...)`/`DATE(...)` 等）由 `FunctionCallKeyword` 的 Empty 防御拒绝；`COUNT(...)`/`SUM(...)` 仍走聚合 |
| 零实参函数 | 上游 `ExpressionListOpt: %empty` 返回空切片 | 显式构造 `Item::ExprList([])`；`f()` 与 `f(a)` AST 分别是空/单元素 `args` |
| 函数名 canonical 拼写 | 上游 `Restore` 用 `FnName` 原文 | unparse 保留词法拼写（`Now()` → `Now()`），必要时反引号；不做大小写折叠，保证 `parse -> unparse -> parse` 的 `fn_name` 相同 |
| 优先级感知 unparse | 上游 `Restore` 依赖语法树里已有的 `ParenthesesExpr` | 本片额外按 `%left`/`%prec` 层级给**手写 AST** 补括号（左子 `<`、右子 `<=`）；解析产生的 AST 中偏离优先级的子节点本就带 `ParenthesesExpr`，因此 canonical 输出不变。`NOT` 按紧随其后的完整 Expression 平铺（不加括号） |
| `- -1` 与 `--` 注释 | MySQL `-- `（后随空白）是行注释 | unparse 在一元 `-` 的操作数以 `-` 开头时输出 `- -1`（带空格），避免生成注释；词法器 `--1` 仍按两个 `-` 处理 |
| `CASE`/`CAST`/`CONVERT` 的可达性 | 上游分别走 CASE 表达式、`builtinCast` + `CastType`、`"CONVERT" '(' Expression ',' CastType ')'` | 三者已直译（§3.9）。`CastType` 的 `SIGNED/CHAR/DATE/DATETIME/DECIMAL/TIME/UNSIGNED`、adapt 增补的 `VARCHAR/TEXT/TIMESTAMP` 与算术补全片的 `YEAR/JSON/DOUBLE[/PRECISION]/FLOAT/REAL` 词法化为类型 token 直译；仍显式拒绝的只有 `VECTOR`（TiDB 专有 `TypeTiDBVectorFloat32` 形状不可表示）与未词法化的目标名（`NCHAR` 等经 `identifier` 兜底臂）。`COALESCE` 仍是关键字函数拒绝 |
| CAST 的默认长度/小数位 | 上游 `mysql.GetDefaultFieldLengthAndDecimalForCast` 补齐 `types.UnspecifiedLength` | 同左（表见 §3.9）：`SIGNED` → (22,0)、`DATE` → (10,0)、`TIME`/`DATETIME` 基准 10/19、`DECIMAL` → (10,0)；`DOUBLE`/`FLOAT`/`JSON` 的默认 (22,-1)/(12,-1)/(4194304,0) 自算术补全片起可达（`DOUBLE`/`REAL` 在臂内直接写死、`JSON` 经主臂补齐）；`CHAR`/`VARCHAR`/`TEXT`/`TIMESTAMP` 的未指定值按上游表（Timestamp 增补 `(19,0)`）；`YEAR` 不在上游默认表（返回 (-1,-1)），保持未指定 |
| CAST 目标类型的 canonical 拼写 | 上游 `FieldType.Restore` 用类型名 + 精度 | `cast_type_sql` 与 DDL 的 `field_type_sql` 分开：`SIGNED`/`UNSIGNED`/`CHAR`/`CHAR(n)`/`VARCHAR(n)`/`TEXT(n)`/`DECIMAL(p[, s])`/`DATE`/`TIME(fsp)`/`DATETIME(fsp)`/`TIMESTAMP(fsp)`/`YEAR`/`JSON`/`DOUBLE`/`FLOAT`；与默认值等价的显式精度规范化为短拼写（`DECIMAL(10, 0)` → `DECIMAL`），再解析 AST 同构；`REAL`/`FLOAT(30)`/`DOUBLE PRECISION` 规范化为 `DOUBLE`，`FLOAT(10)` 规范化为 `FLOAT`（输入精度不进 AST） |
| 类型化字面量的 AST 形态 | 上游 `"DATE" stringLit` → `FuncCallExpr{FnName: ast.DateLiteral("date"), Args:[ValueExpr]}` | 同形（本片不新增 Value 变体）；`ValueExpr.offset` = 字符串起点；unparse 只对「函数名 `date`/`time`/`timestamp` + 单个字符串实参」输出 `DATE '…'`，因此 `` `date`('x') `` 这类反引号普通函数会被 canonical 化为 `DATE 'x'`（语义同构，位置随拼写变化） |
| `DATE`/`TIME`/`TIMESTAMP` 的双重身份 | 非保留字（可作标识符）且是类型化字面量首 token | 词法器产出 `dateType/timeType/timestampType` token，靠语法 `%prec lowerThanStringLitToken` 在「后随字符串」时移进（类型化字面量）、否则经 `UnReservedKeyword` 归约为标识符；`SELECT date` 仍是列名。`CHAR`/`CONVERT`/`UNSIGNED`/`ARRAY` 是保留字，裸写作列名报语法错误 |
| `CAST(… ARRAY)` | TiDB 数组转换（`ArrayKwdOpt: "ARRAY"`） | `ARRAY` 词法化为 token（MySQL 8 保留字），`ArrayKwdOpt` 的 `"ARRAY"` 臂显式拒绝 `CAST ... ARRAY`；CAST 主臂按 `Bool(false)` 防御 |
| `CHAR BINARY` / `CHAR CHARACTER SET x` | 上游 `OptBinary` 携带 charset/BinaryFlag | `OptBinary` 的非空臂以 `Item::Bool(true)` 标记存在修饰，`CastType` 显式拒绝（`CAST target type CHAR with charset/BINARY`）；DDL 的 `StringType` 仍按 `Item::Empty` 校验拒绝（消息 `charset/binary type option`） |
| `VARCHAR`/`TEXT`/`TIMESTAMP` 作为 CAST 目标 | TiDB v8.5 `CastType` 不含这三种；MySQL 官方 CAST 也不含 | 本片按任务口径新增 3 条 adapt 增补臂（`TypeVarchar`/`TypeBlob`/`TypeTimestamp`），是相对上游的**接受面扩展**；其余未译类型仍显式拒绝 |
| `FILTER (WHERE …)` | TiDB/MySQL 语法无该产生式 | 词法器仅在 `)` 之后且紧跟 `(` 时产出 `filterKwd`；普通函数与聚合两条 `SimpleExpr` 拒绝臂（1431/1432）。裸 `filter` 列名仍是标识符 |
| 命名实参 `=>` / `VARIADIC` | SQL 标准命名实参/可变实参；TiDB/MySQL 无产生式 | 词法器把 `=>` 报 `Unsupported{named function argument (=>)}`（精确 span）；实参位置（`(`/`,` 之后）的 `VARIADIC` 报 `Unsupported{VARIADIC function argument}`，其他位置仍是标识符 |
| 模式限定函数 `db.f(...)` | 上游按 `isInTokenMap($3)` 决定 `Tp`（Keyword/Generic）并写 `Schema` | 本片未复刻 `isInTokenMap`，整臂显式拒绝 `schema-qualified function call`，不静默丢 `Schema`/`Tp` |
| 普通函数窗口 `f(...) OVER …` | 上游普通函数没有 OVER（窗口函数是具名 `WindowFuncCall`，聚合才有 `OptWindowingClause`） | 本片为普通函数补 `SimpleExpr: FunctionCallGeneric WindowingClause` 拒绝（1430），`ROW_NUMBER() OVER …` 也会落到该臂（`ROW_NUMBER` 未词法化为关键字） |
| DDL 的列/约束顺序 | TiDB `CreateTableStmt` 把 `Cols`/`Constraints` 分开存储，原始交错顺序不保留 | AST 与上游同形；canonical 先列后约束，交错输入只保证 AST 结构/值等价（位置在规范化后变化） |
| DDL 的命名约束 canonical | `CONSTRAINT pk PRIMARY KEY (…)`、`PRIMARY KEY pk (…)` 上游同一种 `Constraint.Name` | canonical 统一为索引名形式 `PRIMARY KEY pk (…)`；两种输入再解析得到同一 `IndexDef`（`name`/`tp`/`keys` 相同） |
| `BOOLEAN`/`INTEGER` 同义拼写 | `BOOL`/`BOOLEAN` 都是 `mysql.TypeTiny`，`INT`/`INTEGER` 都是 `mysql.TypeLong` | canonical 分别输出 `BOOL` / `INT`；输入拼写不进入 AST，`parse -> unparse -> parse` 按类型值同构 |
| `FieldType.Flen/Decimal` 的 `-1` | 上游 `types.UnspecifiedLength = -1` | AST 同值；`DECIMAL` 无精度输出 `DECIMAL`、`DECIMAL(10)`、`DECIMAL(10, 2)` 分别稳定 |
| DDL 的位置字段 | TiDB DDL 节点没有位置 | 新增 `CreateTableStmt.offset` / `ColumnDef.offset` / `FieldType.offset` / `ColumnOption.offset` / `IndexDef.offset` / `IndexPartSpecification.offset` / `CreateIndexStmt.offset` / `DropTableStmt.offset` / `AlterTableStmt.offset` / `AlterTableSpec.offset` / `TableOption.offset`；`TableName`/`ColumnName` 仍不带位置 |
| `CREATE TABLE … LIKE` | 上游 `LikeTableWithOrWithoutParen` 支持 | 词法器已识别 `LIKE`，但当前 LALR 路径在 `TableElementListOpt` 之后先报语法错误，未走到 `CreateTableStmt` 的拒绝臂；测试只断言 `is_err()`，已记入 §3.8/§6.3 |
| `PARTITION BY HASH/RANGE/LIST` | 上游 `PartitionMethod` 有这些关键字 | 词法器只词法化 `PARTITION`/`KEY`；`PARTITION BY KEY (…)` 可达并命中断言 `partition definition`，`HASH/RANGE/LIST` 当前先报语法错误（拒绝动作已就位，词法扩展后可达） |
| `ALTER TABLE` 的高级 spec | MODIFY/CHANGE 等关键字未词法化 | 已把 `MODIFY`/`CHANGE` 之外可达的 `ADD constraint`/`DROP PRIMARY KEY`/`DROP INDEX`/`DROP FOREIGN KEY`/`ADD (cols)` 显式拒绝；其余未词法化分支先报语法错误 |
| DDL 关键字的标识符代价 | MySQL 中 `INT/INTEGER/BIGINT/VARCHAR/TEXT/BOOLEAN/BOOL/DECIMAL/PRIMARY/UNIQUE/CHECK/FOREIGN/REFERENCES/GENERATED/ALWAYS/CONSTRAINT/CHARACTER/CHARSET/COLLATE/COMMENT/AUTO_INCREMENT` 多为保留字；`ENGINE/BTREE/HASH/ALWAYS/COMMENT/CHARSET` 非保留 | 本片按关键字词法化；非保留字经 `UnReservedKeyword` 仍可裸写为列名（`ENGINE`/`BTREE`/`HASH` 作裸列名也可用），保留字需反引号；unparse 的 `KEYWORDS` 已同步，canonical 会对同名标识符加反引号 |
| 窗口帧单边界的 canonical | 上游 `WindowFrameExtent: WindowFrameStart` 把 `End` 固定为 `CurrentRow`，与显式 `BETWEEN … AND CURRENT ROW` 同 AST | canonical 在 `end == CURRENT ROW` 时输出单边界（`ROWS 1 PRECEDING`）；非 canonical 的 `BETWEEN … AND CURRENT ROW` 只保证结构/值等价，`FrameBound.offset` 随拼写变化 |
| 窗口名/函数名 canonical | `Over` 纯别名（`OnlyAlias`）不加括号；`OVER (w)` 是 `Ref` 而非别名；具名窗口函数名保留拼写 | `OVER w` / `OVER (w)` / `OVER ( … )` 三者按 AST 区分；聚合窗口名统一大写、具名窗口函数名保留输入拼写（token 大小写不敏感，裸写可再解析）；adapt 扩展的 `f(…) OVER …` 按标识符规则渲染 |
| `FILTER` 的语法顺序 | SQL 标准 `agg(...) FILTER (WHERE …) OVER (...)`；TiDB v8.5 无 FILTER 产生式 | adapt 只在 `SumExpr`（已含可选 OVER）之后接受 `FILTER`，canonical 输出 `agg(...) [OVER …] FILTER (WHERE …)`；标准序 `FILTER … OVER` 报 Syntax（不静默重排） |
| `MOD(a,b)` 的规范化 | 上游把 `MOD(a,b)` 折成 `BinaryOperationExpr{Mod}`（与 `%` 同节点） | canonical 输出 `a % b`；`MOD(a,b)` 输入只保证结构/值等价（子表达式 `offset` 随拼写变化），`a % b` 是稳定 canonical |
| `IS UNKNOWN` 的规范化 | 上游把 `x IS [NOT] UNKNOWN` 折叠为 `IsNullExpr` | canonical 输出 `x IS [NOT] NULL`；`UNKNOWN` 非保留字可裸写列名，`TRUE/FALSE` 是保留 token |
| 关键字函数白名单 | `FunctionNameConflict` 含 ASCII/CHARSET/COLLATION/DATE/DAY/HOUR/IF/INTERVAL/LOG/FORMAT/LEFT/MICROSECOND/MINUTE/MONTH/POINT/QUARTER/REPEAT/REPLACE/REVERSE/RIGHT/ROW_COUNT/SECOND/TIME/TIMESTAMP/TRUNCATE/USER/WEEK/YEAR 等 | 本片只直译 `COALESCE`/`LEFT`/`RIGHT`（`Tp=Keyword`）；其余名返回 `Expr::Empty`，由外层 `function call (keyword)` 拒绝。`IFNULL`/`NULLIF` 不是关键字 token，走普通函数（`Tp=Generic`）。`INTERVAL` 在名单里意味着 `INTERVAL (…)` 会截走日期算术的括号化数量形态（见上文「`INTERVAL` 数量的括号化」行） |
| 窗口关键字的标识符代价 | `WINDOW/ROWS/RANGE/GROUPS/ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/NTILE/LEAD/LAG/FIRST_VALUE/LAST_VALUE/NTH_VALUE/MOD` 为 TiDB 保留 token；`UNBOUNDED/PRECEDING/FOLLOWING/CURRENT/UNKNOWN/RESPECT/NULLS/FIRST/LAST` 非保留 | 保留字裸写列名 → 语法错误（反引号可用）；非保留字经 `UnReservedKeyword` 仍可裸写列名；unparse `KEYWORDS` 已同步 |

### 6.3 明确未覆盖

- SELECT 子句除首片五形态、WHERE 表达式、算术/一元/普通函数、CASE/CAST/
  CONVERT/类型化字面量、DISTINCT/ALL、ORDER BY、LIMIT、GROUP BY、HAVING、
  `COUNT/SUM/MIN/MAX/AVG` 聚合（含 `DISTINCT`/`ALL`、`OVER` 窗口、adapt 扩展
  `FILTER (WHERE …)`）、`ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/
  NTILE/LEAD/LAG/FIRST_VALUE/LAST_VALUE/NTH_VALUE` 窗口函数、命名
  `WINDOW w AS (…)`、JOIN（`[INNER|CROSS] JOIN … ON`、
  `LEFT|RIGHT [OUTER] JOIN … ON`、链式/逗号连接）、集合运算
  （`UNION [ALL|DISTINCT]` / `INTERSECT` / `EXCEPT`、括号操作数、尾
  `ORDER BY`/`LIMIT` 上提）、查询组合（`WITH [RECURSIVE]`/CTE、派生表、
  标量/`IN`/`EXISTS`/`ANY|SOME|ALL` 子查询；递归 CTE 仅结构性）与
  DML/查询杂项片（`TABLE t [ORDER BY] [LIMIT]`（含集合运算操作数与
  `WITH` 前置）、`SELECT … FROM DUAL`（DUAL 不进 AST）、十六进制字面量、
  行构造器、`GROUP_CONCAT` 的聚合内 `ORDER BY`/`SEPARATOR`）外仍未译：
  `VALUES ROW(…)` 语句（显式拒绝）、`FETCH`、`LATERAL` 派生表；
- DDL 覆盖 `CREATE TABLE`（列类型矩阵/可空/默认值/PK/UNIQUE/复合键/
  `ENGINE`/`AUTO_INCREMENT`/`UNSIGNED`/`ZEROFILL`/显示宽度/列与表 `CHECK`/
  CTAS）、`CREATE [UNIQUE] INDEX`、`DROP TABLE|VIEW [IF EXISTS]`、
  `ALTER TABLE ADD|DROP [COLUMN]`/`ADD PRIMARY KEY|UNIQUE|KEY|CHECK`、
  `CREATE [OR REPLACE] VIEW … AS SELECT`；仍拒绝 `CREATE TABLE … LIKE`、
  `TEMPORARY`、分区、字符集/排序修饰（含 `CHAR BINARY`）、`COMMENT`、
  生成列、`FOREIGN KEY`、函数索引、索引 `USING/TYPE/LOCK/ALGORITHM`、
  `ALTER TABLE` 的 `MODIFY/CHANGE/DROP PRIMARY KEY/DROP INDEX`，
  以及 `ENUM/SET/JSON/BIT/YEAR/VECTOR` 异种类型与视图
  `ALGORITHM/DEFINER/SQL SECURITY/CHECK OPTION`（后四者先报语法错误）；
- DML 只覆盖 `INSERT [IGNORE] INTO … VALUES`（多行）/ `INSERT INTO … SELECT`
  + `ON DUPLICATE KEY UPDATE`、`INSERT [IGNORE] INTO … SET col = expr, …`
  （含 `REPLACE … SET`）、`REPLACE [INTO] …`、单表
  `UPDATE [IGNORE] … SET … [WHERE] [ORDER BY] [LIMIT]`、多表
  `UPDATE t1, t2 SET … [WHERE …]` / 连接形态（无 ORDER BY/LIMIT）、单表
  `DELETE [LOW_PRIORITY|HIGH_PRIORITY|DELAYED] [QUICK] [IGNORE] FROM …
  [WHERE] [ORDER BY] [LIMIT]`、多表 `DELETE t1, t2 FROM … [WHERE …]` /
  `DELETE FROM t1 USING … [WHERE …]`；
  `INSERT/UPDATE/REPLACE` 的 `LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED`
  （只有 `DELETE` 消费优先级）、`INSERT/DELETE … PARTITION`、
  `VALUES (DEFAULT)` 仍显式 Unsupported；`WITH … UPDATE/DELETE`（含
  `WITH … DELETE … USING`）与 `INSERT INTO t WITH … SELECT` 已直译；
  算术/一元/普通函数已直译，`UPDATE t SET a = a + 1`、`SET a = f(b)` 可用；
  `UPDATE t SET a = a | 1`、`d = d + INTERVAL 1 DAY` 自算术补全片起可用；
- 集合运算边界：`UNION TABLE t` 已直译（DML/查询杂项片）；
  `UNION VALUES ROW(…)` 显式 Unsupported；
  `WITH … UNION …` 已直译；`UNION` 操作数只能是 `SelectStmt` 或括号化的
  `SelectStmt`/`SetOprStmt`（含 `(WITH … SELECT …)`）；
- 聚合/窗口扩展：`DISTINCT`/`ALL` 聚合、`OVER` 窗口（含命名 `WINDOW` 与帧）、
  adapt 扩展 `FILTER` 与 `GROUP_CONCAT` 的聚合内 `ORDER BY`/`SEPARATOR`、
  位聚合 `BIT_AND/OR/XOR` 与方差族 `STDDEV_POP/STDDEV_SAMP/VAR_POP/
  VAR_SAMP`（第十七片）已直译；仍显式 Unsupported：`GROUP_CONCAT(…
  ORDER BY …) OVER (…)`（上游会丢聚合内 ORDER BY）、其余聚合族
  （`JSON_ARRAYAGG/OBJECTAGG`、`APPROX_*`，仍为 `TODO(adapt)` 桩）、
  窗口帧的 `?` 边界（未词法化，先报 Syntax；拒绝臂留作防线）与单边界
  `FOLLOWING`（Syntax，`WindowFrameStart` 无该备选，上游同形）、
  非白名单关键字函数（`IF(...)`/`DATE(...)` 等）；`STDDEV(a)`/`VARIANCE(a)`
  为普通函数路径（上游 SumExpr 族无此二臂，见 §3.16）；
- JOIN 边界：`NATURAL [LEFT|RIGHT] JOIN`、`USING (…)`、`STRAIGHT_JOIN`、
  `FULL [OUTER] JOIN` 已直译（FULL 为 adapt 扩展，见 §3.11）；
  派生表 `(SELECT …) [AS] alias`（含无别名形态，第十七片）已直译；
  `LATERAL` 派生表、表函数、括号表引用显式 Unsupported（上游语法边界，
  见 §3.16）；
- 表达式族覆盖**比较 / AND / OR / NOT / 括号 / 行构造器 `(a, b)` 与
  `ROW(a, b)`（≥2 项，canonical 统一括号形态）/ IS [NOT] NULL /
  IS [NOT] TRUE|FALSE（`IsTruthExpr`）/ IS [NOT] UNKNOWN（折叠 `IS NULL`）/
  [NOT] IN (list|[subquery])（列表元素可为行构造器） / [NOT] BETWEEN /
  [NOT] LIKE [ESCAPE] /
  标量子查询 / EXISTS / NOT EXISTS / `op ANY|SOME|ALL (subquery)` /
  聚合函数调用（含 `DISTINCT`/`ALL`/`OVER`/`FILTER` 与 `GROUP_CONCAT`
  的聚合内 `ORDER BY`/`SEPARATOR`）/
  具名窗口函数与普通函数 `f(…) OVER …` / 算术 `+ - * / %` /
  位运算 `| & ^ << >>` / 二元 `DIV`/`MOD` / `||`/`&&`（默认 sql_mode 的
  逻辑 OR/AND）/ `INTERVAL` 日期算术 `expr ± INTERVAL n unit`（含反序
  拼写；复合与 `SQL_TSI_*` 单位）/ 一元 `+ - ~ !` / 普通函数 `f(…)` /
  关键字函数 `COALESCE`/`LEFT`/`RIGHT`/`MOD` / 简单与搜索 `CASE` /
  `CAST`/`CONVERT`（§3.9 的目标类型 + 算术补全片的
  `YEAR`/`JSON`/`DOUBLE [PRECISION]`/`FLOAT[(p)]`/`REAL`）/ 类型化
  字面量 `DATE '…'`/`TIME '…'`/`TIMESTAMP '…'` / 十六进制字面量
  `0x…`/`X'…'`（规范化为大写数字串）**；
  JSON/变量/参数、非白名单关键字函数、
  `<=>` 以外的 MySQL 特有谓词（REGEXP/ILIKE/MEMBER OF）、普通函数上的
  `FILTER` 仍显式拒绝或先报语法错误；`DATE_ADD(…)`/`ADDDATE(…)` 函数形态
  （`function call (non-keyword)`）、`INTERVAL (expr) UNIT` 括号化数量
  （关键字函数路径）、BINARY 运算符、CAST 的 `VECTOR` 目标、`ARRAY`
  后缀、`CHAR … CHARACTER SET`、位字面量 `0b…`、`_charset'…'` 引导的
  十六进制（1388）显式拒绝；
- `_charset` 引导符、位字面量、参数 `?`、用户变量、ODBC 转义（`LIMIT ?` 的
  拒绝臂已就位但 `?` 未词法化）；hex 字面量自 DML/查询杂项片起已直译；
- 1,325 个动作桩对应的产生式（DDL 片后 `CreateTableStmt`/`CreateIndexStmt`/
  `DropTableStmt`/`AlterTableStmt` 主路径、类型/列选项/索引/表元素/表选项/
  `DROP`/`ALTER ADD|DROP` 已直译；CASE/CAST 片后 `CaseExpr`/`WhenClause`/
  `CastType`/`ArrayKwdOpt`/`OptBinary` 已直译；查询组合片后 `WithClause`/
  `WithList`/`CommonTableExpr`/`IdentList*`/`AnyOrAll` 已直译；窗口片后
  `WindowSpec*`/`OptPartitionClause`/`OptWindowOrderByClause`/
  `OptWindowFrameClause`/`WindowFrame*`/`WindowingClause`/
  `WindowFuncCall`/`OptLeadLagInfo`/`OptLLDefault`/`OptNullTreatment`/
  `OptFromFirstLast`/`FunctionNameConflict`/`MOD` 已直译；
  `BitExpr` 的 `+ - * / %`、`SimpleExpr` 一元族、`ExpressionListOpt`、
  `FunctionCallGeneric` 仍为直译；`ColumnNameExpr` 表达式路径仍走
  `SimpleIdent`）。

## 7. 词法偏差（`src/dialect/my/lexer.rs`）

| 项 | TiDB/MySQL | 本片 | 影响 |
|---|---|---|---|
| 关键字集 | 数百个保留/非保留字 | `SELECT/FROM/WHERE/AS/TRUE/FALSE/NULL/DUAL` + WHERE 片 `AND/OR/NOT/DISTINCT/IS/LIKE/IN/BETWEEN/ESCAPE` + ORDER/LIMIT 片 `ALL/ORDER/BY/ASC/DESC/LIMIT/OFFSET` + JOIN 片 `JOIN/INNER/LEFT/RIGHT/CROSS/OUTER/ON/NATURAL/USING/STRAIGHT_JOIN/FULL/LATERAL` + GROUP/HAVING/聚合片 `GROUP/HAVING/WITH/ROLLUP/OVER/AVG/SUM/MIN/MAX`（`COUNT`/`GROUP_CONCAT` 仅在紧跟 `(` 时成为 `builtinCount`/`builtinGroupConcat`；聚合/JOIN 剩余片起 `BIT_AND/BIT_OR/BIT_XOR/STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP` 同款仅在紧跟 `(` 时成为 `builtin*`，非 `(` 位置仍是标识符）+ 查询组合片 `RECURSIVE/ANY/SOME`（`ALL` 已在前；`EXISTS` 为 DDL 片既有）+ 集合运算片 `UNION/INTERSECT/EXCEPT/TABLE/VALUES/ROW` + DML 片 `INSERT/INTO/UPDATE/SET/DELETE/REPLACE/DUPLICATE/KEY/IGNORE/QUICK/LOW_PRIORITY/HIGH_PRIORITY/DELAYED/VALUE/DEFAULT/PARTITION` + 算术/一元/函数片 `CASE/WHEN/THEN/ELSE/END/COALESCE/CAST`（`CAST` 恒产出 `builtinCast`）+ CASE/CAST 片 `CONVERT/CHAR/SIGNED/UNSIGNED/DATE/DATETIME/TIME/TIMESTAMP/ARRAY` + 上下文 token `FILTER`（仅 `)` 后紧跟 `(`）与实参位置的 `VARIADIC`（仅用于显式拒绝）+ 窗口/关键字函数片 `WINDOW/ROWS/RANGE/GROUPS/UNBOUNDED/PRECEDING/FOLLOWING/CURRENT/UNKNOWN/ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/NTILE/LEAD/LAG/FIRST_VALUE/LAST_VALUE/NTH_VALUE/RESPECT/NULLS/FIRST/LAST/MOD` + DDL 片 `CREATE/TABLE/INDEX/DROP/ALTER/ADD/COLUMN/VIEW/IF/EXISTS/PRIMARY/UNIQUE/DEFAULT/ENGINE/INT/INTEGER/BIGINT/VARCHAR/TEXT/BOOLEAN/BOOL/DECIMAL/CONSTRAINT/FOREIGN/REFERENCES/CHECK/GENERATED/ALWAYS/AUTO_INCREMENT/COMMENT/CHARACTER/CHARSET/COLLATE/BTREE/HASH` + DDL 类型片 `TINYINT/SMALLINT/MEDIUMINT/MIDDLEINT/INT1..INT8/NUMERIC/FIXED/FLOAT/REAL/PRECISION/DOUBLE/FLOAT4/FLOAT8/BINARY/VARBINARY/TINYBLOB/BLOB/MEDIUMBLOB/LONGBLOB/TINYTEXT/MEDIUMTEXT/LONGTEXT/ZEROFILL/ENFORCED` 与显式拒绝用 `ENUM/JSON/BIT/YEAR/VECTOR` + DML/查询杂项片 `SEPARATOR` + 算术补全片 `DIV/INTERVAL`（保留字）、
  DDL 剩余 + 变量/参数片 `ALGORITHM/MERGE/TEMPTABLE/UNDEFINED/DEFINER/
  INVOKER/SECURITY/SQL/GLOBAL/LOCAL/SESSION/MODIFY/CHANGE/RENAME/TEMPORARY/
  NAMES/TO/AFTER`（多为非保留字——经 `Identifier: UnReservedKeyword` 仍可
  裸写作标识符；`TO`/`SQL` 是保留字）、
  时间单位族（简单单位 `MICROSECOND/SECOND/MINUTE/HOUR/DAY/WEEK/MONTH/
  QUARTER` 与 `SQL_TSI_*` 8 词为非保留字、复合单位 `SECOND_MICROSECOND/
  MINUTE_MICROSECOND/MINUTE_SECOND/HOUR_MICROSECOND/HOUR_SECOND/
  HOUR_MINUTE/DAY_MICROSECOND/DAY_SECOND/DAY_MINUTE/DAY_HOUR/YEAR_MONTH`
  11 词为保留字）、日期函数专有名 `DATE_ADD/DATE_SUB/ADDDATE/SUBDATE`
  （NotKeywordToken，`DATE_ADD`/`DATE_SUB` 紧跟 `(` 时为
  `builtinDateAdd`/`builtinDateSub`） | 其余（`XOR/ILIKE/REGEXP/IF/DATE/…`）按标识符处理，相关子句常先得语法错误而非 Unsupported；`DIV`/`INTERVAL`/复合时间单位现为保留字（裸写作列名 → Syntax，反引号可用）；简单时间单位是非保留字（经 `UnReservedKeyword` 仍可裸写作列名）；`ESCAPE`/`OFFSET`/`FULL`/`ROLLUP`/`AVG`/`SUM`/`MIN`/`MAX`/`END`/`COALESCE` 以及 DML 片 `DUPLICATE`/`QUICK`/`VALUE`/`IGNORE` 在 MySQL 是非保留字，经 `UnReservedKeyword` 仍可裸写作标识符（`FULL` 在“表引用/`ON` 表达式之后 + 紧跟 `[OUTER] JOIN`”时词法化为 `fullJoin`，见 §3.11）；`DEFAULT`/`CASE`/`WHEN`/`THEN`/`ELSE`/`CAST`/`CONVERT`/`CHAR`/`UNSIGNED`/`ARRAY` 是保留字；`SIGNED`/`DATE`/`DATETIME`/`TIME`/`TIMESTAMP`/`TEXT` 是非保留字，经 `UnReservedKeyword` 仍可裸写为标识符；DDL 片 `ENGINE/BTREE/HASH/ALWAYS/COMMENT/CHARSET/CHARACTER` 是非保留字，经 `UnReservedKeyword` 仍可裸写为标识符；窗口片 `WINDOW/ROWS/RANGE/GROUPS/ROW_NUMBER/RANK/DENSE_RANK/CUME_DIST/PERCENT_RANK/NTILE/LEAD/LAG/FIRST_VALUE/LAST_VALUE/NTH_VALUE/MOD` 是保留字（裸写列名报语法错误，反引号可用），`UNBOUNDED/PRECEDING/FOLLOWING/CURRENT/UNKNOWN/RESPECT/NULLS/FIRST/LAST` 是非保留字（仍可裸写列名）；`SEPARATOR` 是保留字（裸写列名报语法错误，反引号可用） |
| DDL 类型关键字 | `INT/INTEGER/BIGINT/VARCHAR/TEXT/BOOL/BOOLEAN/DECIMAL` + 本片 `TINYINT/SMALLINT/MEDIUMINT/MIDDLEINT/INT1..INT8/NUMERIC/FIXED/FLOAT/REAL/PRECISION/DOUBLE/FLOAT4/FLOAT8/BINARY/VARBINARY/{TINY,{MEDIUM,LONG}}BLOB/{TINY,{MEDIUM,LONG}}TEXT/ZEROFILL`（MySQL 保留字或同义别名） | 全部词法化为类型 token；`BOOLEAN`/`BOOL` 同为 `TypeTiny`，`INTEGER`/`INT` 同为 `TypeLong`，`NUMERIC`/`FIXED` 同为 `TypeNewDecimal`，`REAL`/`DOUBLE` 同为 `TypeDouble` | 裸写 `int` 等作列名会先报语法错误（MySQL 保留字语义）；`ENFORCED` 及非保留类型名经 `UnReservedKeyword` 可作列名 |
| 异种类型 token | `ENUM/SET/JSON/BIT/YEAR/VECTOR` | 词法化后命中 `StringType`/`DateAndTimeType`/`BitValueType`/`CastType` 的显式拒绝臂 | 不再把 `JSON`/`BIT` 当列名/普通类型静默吞掉；裸写仍可经 `UnReservedKeyword`（除 `SET` 为保留字） |
| DDL 高级子句关键字 | `FOREIGN/REFERENCES/CHECK/GENERATED/ALWAYS/CONSTRAINT/AUTO_INCREMENT/COMMENT/CHARACTER/CHARSET/COLLATE` | 词法化后命中对应 `ColumnOption`/`ConstraintElem`/`TableOption` 的显式拒绝臂 | 不再静默把 `CHECK`/`FOREIGN` 当列名或表别名；反引号形式仍是标识符 |
| `PARTITION` token | MySQL 保留字（上游 `partition`） | DML 片词法化（此前按标识符，`PARTITION (…)` 只能得到语法错误） | `INSERT/DELETE … PARTITION (…)` 命中 `PartitionNameListOpt` 的显式拒绝；裸 `partition` 列名需反引号 |
| `SET` 与 TiDB 双词前缀 | `SET CONFIG` 是 TiDB 专有语句 | `SET` 现在是关键字 token；语句起始“词”判据从 `identifier` 放宽为“带 ident 载荷的非字符串 token” | `SET CONFIG` 的双词 Unsupported 行为不变 |
| `LATERAL` token | TiDB v8.5 语法没有 LATERAL；MySQL 8 中为保留字 | 本片在 adapted 语法新增 `lateral` token（仅用于 2932–2935 拒绝规则） | `SELECT lateral` 不再能裸写为列名（MySQL 8 本就保留）；``` `lateral` ``` 可用 |
| `fullJoin` token | TiDB v8.5 语法没有 FULL JOIN；`FULL` 是非保留字 | 新增 `fullJoin "FULL_JOIN"` 上下文 token：仅在前一 token 能结束表引用/`ON` 表达式且后面紧跟 `[OUTER] JOIN` 时产出；其余位置仍走 `full`（`UnReservedKeyword`） | 反引号/`AS full`/表名 `full` 不受影响；`t1 FULL JOIN t2` 语义从“别名 full + JOIN”变为 FULL JOIN（adapt 扩展，已知偏差） |
| 标识符大小写 | 保留原样；比较规则依对象而定 | 保留原样（不做折叠）；关键字 ASCII 大小写不敏感 | 表名/列名 AST 保留输入拼写；`unparse` 只在关键字/特殊字符时加反引号 |
| 关键字 token 载荷 | scanner 对标识符/关键字都写 `lval.ident` | 同左：`sval` = 原文拼写（含关键字） | 非保留字可回填列名；关键字 token 不再有“空 ident”风险 |
| 反引号标识符 | 支持 `` ` `` 加倍；可含任意字符 | 仅做 `` `` `` 加倍还原，不处理反斜杠转义 | 反斜杠在反引号内按普通字符保留 |
| 双引号 | 默认 sql_mode 下 = 字符串；ANSI_QUOTES 下 = 标识符 | 一律字符串 | 无 `ANSI_QUOTES` 模式 |
| 数字 | 十进制/hex/bit；uint64 范围 | 十进制 int(i64)/decLit/floatLit；hex（`0x…`/`X'…'`，DML/查询杂项片起）规范化为大写数字串产出 `hexLit`；bit 显式 Unsupported；i64 溢出报错；`X'…'` 要求偶数位十六进制数字 | `0x1f`/`X'1f'` 进 `Literal: hexadecimal`（直译）；`0b101` 不会静默拆词；`X 'a'`（X 后有空格）仍是标识符 + 字符串 |
| `.5` / `1.5` / `1e3` | 分别 decimal/float | 已覆盖：`.` 后必须数字才进小数；指数需至少一位数字 | `1.` 目前按整数 `1` + `.`（语法错误） |
| 比较/谓词运算符 | `= != <> < <= > >= <=>` | 最长匹配：`<=>`>`<=`/`<>`>`<`；`>=`>`>`；`!=`>`!`；单字符 `<` `>` `!` 用 ASCII token 码，其余用具名 token（`eq/neq/neqSynonym/le/ge/nulleq`） | 单独 `!` 是一元取反 token（走 `SimpleExpr: '!' SimpleExpr` → `Op::Not2`） |
| 算术运算符 | `+ - * / % DIV MOD \| & ^ << >>` | `+ - * / %` 与一元 `! ~` 已词法化（ASCII token）；窗口片词法化 `MOD`（关键字函数 `MOD(a,b)` → `BinaryOperationExpr{Mod}`）；算术补全片词法化 `\| & ^`（ASCII token）与 `<<`/`>>`（具名 `lsh`/`rsh`，最长匹配在 `<=`/`>=`/`<=>` 之后判第二字节）、`\|\|`（恒产出 `pipesAsOr`——默认 sql_mode 的逻辑或，`pipes` 永不产出）与 `&&`（`andand`）及 `DIV`（保留字） | `+ - * / %`/`MOD(a,b)`/位运算/移位/`DIV` 全部直译；`\|\|`/`&&` 与 `OR`/`AND` 同 AST（canonical 输出 `OR`/`AND`） |
| `=>` / `VARIADIC` 实参记号 | SQL 标准命名实参/可变实参记号 | 词法器直接 `Unsupported`（`named function argument (=>)` / `VARIADIC function argument`） | TiDB/MySQL 无产生式；不会退化成 `=` + `>` 或“标识符 + 语法错误” |
| `CAST`/`CONVERT` / `FILTER` 上下文 token | `CAST`/`CONVERT` 是保留字；`FILTER` 无产生式 | `CAST` 恒产出 `builtinCast`、`CONVERT` 恒产出 `convert`；`FILTER` 仅在上一 token 是 `)` 且后面紧跟 `(` 时产出 `filterKwd` | CAST/CONVERT 表达式已直译（§3.9）；聚合 FILTER 自窗口片起直译（普通函数 FILTER 仍拒绝）；裸 `filter` 仍是标识符，裸 `cast`/`convert` 报语法错误（保留字） |
| 字符串转义 | `\0 \' \" \b \n \r \t \Z \\ \% \_`；未知 `\x` 丢弃反斜杠 | 同左；同引号加倍 | `\%`/`\_` 保留反斜杠（LIKE 语义） |
| 注释 | `-- `（需空白）、`#`、`/* */`、`/*! */` 可执行 | 前三种按注释跳过；`/*! */` 也按普通注释 | 版本注释不执行 |
| 语句起始 TiDB 关键字 | TiDB 专有语句 | 语句起始（含 `;` 后）的单关键字与双词前缀（如 `CREATE PLACEMENT`）显式 Unsupported；其他位置为标识符 | 不误伤 `SELECT admin` / `CREATE TABLE binding` |
| i64 溢出 | 上游可能为 uint64/decimal | Syntax 错误 | 见 §6.2 |

| `?` / `@var` / `@@var` / `:=` | `paramMarker` / `singleAtIdentifier`、`doubleAtIdentifier`（词法支持引号名） / `assignmentEq` | `?` 直出；`@`/`@@` 整词一个 token（`@@` 含 `.` 链，如 `@@session.sql_mode`），载荷为含 `@` 的原文（动作剥前缀并 Lower）；`:=` 直出（裸 `:` 语法错误） | `SELECT @a`/`@@x`/`?` 与 `SET @a = 1`/`SET @@x = 1` 可达；引号变量名 `@'…'`/`` @`…` `` 显式 Unsupported（上游词法支持——`DEFINER = 'root'@'localhost'` 场景；本片不镜像 quoting 语义） |
| `/*+ … */` | optimizer hint（`hintComment` token + hint 语法） | 显式 Unsupported（span = 整个注释） | 第十八片前按普通注释**静默跳过**（丢语义）；本片起拒绝。`/*! … */` 仍按普通注释跳过（既有偏差） |

**片 38 词法更新**：移除 `FULL JOIN` 上下文 token（`fullJoin` 不再产出/
声明；`FULL` 回归普通 `full` 非保留字，别名路径交给语法）；移除
`VARIADIC` 实参位置 Unsupported（按普通标识符放行，由 UDF 实参别名语法
处理）；新增 `CASCADED`、`OPTION`（保留字）、`LONG`（保留字）关键字映射；
`INTERVAL` 不再作为 `FunctionNameConflict`（单参 `INTERVAL(…)` 不再抢占
`INTERVAL (expr) unit` 日期算术；多参 `INTERVAL(N,N1,…)` 函数为已知语法
拒绝）。canonical `KEYWORDS` 反引号集合新增 `LONG`/`OPTION`/`CASCADED`；
`fullJoin` 词法判定说明作废（见 §3.20）。

**片 39 词法更新**：新增关键字映射——保留字
`SHOW/EXPLAIN/DESCRIBE/ANALYZE/DATABASE/DATABASES/SCHEMA/SCHEMAS/CURRENT_USER/
FOR/PROCEDURE`；UnReserved/NotKeywordToken `FORMAT/CONNECTION/GRANTS/PRIVILEGES/
COLLATION/ENGINES/TABLES/OPEN/STATUS/INDEXES/KEYS/FIELDS/WARNINGS/ERRORS/
VARIABLES/TRIGGERS/FUNCTION/EVENTS/PLUGINS/PROFILES/PROFILE/CPU/MEMORY/BLOCK/
IO/CONTEXT/SWITCHES/PAGE/FAULTS/IPC/SWAPS/SOURCE/REPLICA/LOG/USER/EXTENDED/
PROCESSLIST/QUERY/AGAINST/LANGUAGE/EXPANSION/MODE`。`SCHEMA/SCHEMAS` 按 TiDB
scanner 语义映射到 `database/databases` token；`@` 在后一字符为引号且前一
token 是字符串/标识符时作为独立 `'@'` 分隔符 token（`'u'@'h'`/`u@'h'`
的 Username/Rolename 形态），`SELECT @'a b'` 仍按引号变量名 Unsupported。
TiDB 专有 Show 目标（`STATS_*`/`PLACEMENT`/`BINDINGS`/`BINDING_CACHE`/
`BUILTINS`/`CONFIG`/`BACKUPS`/`RESTORES`/`SEQUENCE`/`MASTER`/`SLAVE`/`IMPORT`
等）不词法化，保持 MySQL 26.10 语法拒绝面。`DATABASE/FORMAT/LOG/COLLATION/
USER/CURRENT_USER` 关键字函数名经 `FunctionCallKeyword` 白名单/
`FunctionNameOptionalBraces` 保持 `DATABASE()`/`CURRENT_USER()` 等接受
（canonical 裸写）；`ROW` 在 `FORMAT=ROW` 由语法拒绝，字符串
`FORMAT='ROW'` 保留。canonical `KEYWORDS` 反引号集合同步扩充上述新映射词
（以及 `DATABASE/SCHEMA/...` 保留字）。

**片 40 词法更新**：新增 token 声明 `WORK/RELAY/CHANNEL/EXPORT/
OPTIMIZER_COSTS/USER_RESOURCES/FAST/CHANGED/UPGRADE`；`keyword_sym` 新增
utility/管理/事务与 GRANT/LOAD DATA/ANALYZE/FLUSH/CHECK 族关键字映射
（`PREPARE/EXECUTE/DEALLOCATE/FLUSH/USE/CALL/DO/LOAD/TRUNCATE/GRANT/LOCK/
UNLOCK/START/ROLLBACK/BEGIN/COMMIT/SAVEPOINT/RELEASE/WORK/CHAIN/NO/READ/
WRITE/ONLY/CONSISTENT/SNAPSHOT/CAUSAL/CONSISTENCY/PESSIMISTIC/OPTIMISTIC/
TRANSACTION/PRIVILEGES/STATUS/HOSTS/LOGS/PLUGINS/RELAY/FOR/CHANNEL/TIDB/
OPTIMIZER_COSTS/USER_RESOURCES/CLIENT_ERRORS_SUMMARY/HISTOGRAM/BUCKETS/TOPN/
CMSKETCH/DEPTH/WIDTH/SAMPLES/SAMPLERATE/PREDICATE/INCREMENTAL/INDEX/PARTITION/
USAGE/RELOAD/FILE/SUPER/PROCESS/SHUTDOWN/EVENT/TRIGGER/PROXY/REPLICATION/
SLAVE/CLIENT/CONFIG/ROUTINE/ROLE/IDENTIFIED/PASSWORD/REQUIRE/NONE/SSL/X509/
ISSUER/SUBJECT/CIPHER/SAN/TOKEN_ISSUER/MAX_*/TABLESPACE/DATA/INFILE/LINES/
TERMINATED/ENCLOSED/ESCAPED/STARTING/DEFINED/OPTIONALLY/DUPLICATE/QUICK/
FAST/MEDIUM/EXTENDED/CHANGED/UPGRADE/EXPORT` 等）。保留/非保留边界按 MySQL
26.10 探针：`USE/ANALYZE/CALL/LOAD/GRANT/LOCK/UNLOCK/RELEASE/CHECK/BINARY/
INFILE/LINES/TERMINATED/ENCLOSED/ESCAPED/STARTING/OPTIONALLY/READ/WRITE/
OPTIMIZER_COSTS/TRIGGER/USAGE/REFERENCES` 为保留字（裸标识符拒绝）；
`PREPARE/EXECUTE/DEALLOCATE/FLUSH/DO/TRUNCATE/START/ROLLBACK/BEGIN/COMMIT/
SAVEPOINT/WORK/RELAY/CHANNEL/EXPORT/FAST/CHANGED/UPGRADE/USER_RESOURCES` 等
非保留字经 `UnReservedKeyword`/`NotKeywordToken`/`TiDBKeyword` 仍可裸写为
标识符。`OPTIONALLY ENCLOSED BY` 以词法前瞻合并为单 token
`optionallyEnclosedBy`（不匹配时回落 `optionally` 供 `DEFINED NULL BY …
OPTIONALLY ENCLOSED`）；`SLAVE` 词法化为 token 供 GRANT 权限使用，但
`ShowStmt` 的 `Replica: "SLAVE"` 臂显式 Syntax 维持 `SHOW SLAVE STATUS`
1064。`unparse.rs` 的 `KEYWORDS` 反引号集合同步扩充（含新词法化关键字）。

**片 41 词法更新**：新增关键字映射与 token 声明——`SQL_CALC_FOUND_ROWS/
SQL_SMALL_RESULT/SQL_BIG_RESULT/SQL_BUFFER_RESULT/OUTFILE/FULLTEXT/ENABLE/
DISABLE/INVISIBLE/VISIBLE/SHARE/NOWAIT/SKIP/LOCKED/POINT/GEOMETRY/LINESTRING/
POLYGON/MULTIPOINT/MULTILINESTRING/MULTIPOLYGON/GEOMETRYCOLLECTION/RETURN/
RETURNS/BEFORE/EACH/DUMPFILE/CURRENT_TIMESTAMP/CURRENT_DATE/CURRENT_TIME/
CURRENT_ROLE/LOCALTIME/LOCALTIMESTAMP/ISOLATION/LEVEL/REPEATABLE/SERIALIZABLE/
COMMITTED/UNCOMMITTED/WAIT`。保留字边界按 26.10 探针：`RETURN/BEFORE/EACH/
FULLTEXT` 为 MySQL 保留字，已移出 `UnReservedKeyword`（裸标识符 → Syntax）；
`RETURNS/GEOMETRY/POINT/ISOLATION/LEVEL/REPEATABLE/SERIALIZABLE/COMMITTED/
UNCOMMITTED/SHARE/WAIT` 等仍经 `UnReservedKeyword` 可裸写作标识符；
`SQL_*`/`OUTFILE`/`DUMPFILE`/`ENABLE`/`DISABLE`/`INVISIBLE`/`VISIBLE`/
`NOWAIT`/`SKIP`/`LOCKED` 等新词法化后在 `unparse::KEYWORDS` 中统一反引号化
以保持 canonical 稳定。字符集 introducer：新增 `underscoreCS_` token，仅当
`_` 后为已知 MySQL 字符集名（41 个，按 `SHOW CHARACTER SET` 快照）且前瞻
（跳过空白/注释）为字符串/hex/bit 字面量时成立，否则保持标识符；`_latin1
'test'` 允许 introducer 后空白，charset 名 Lower 存入 AST。新增
`peek_starts_literal`（不消费/不污染 err）支持 introducer 前瞻；`LexLit::
BigInt(String)` 对超 i64 十进制字面量保留原文（不再 Syntax 溢出）；`INTERVAL(`
紧跟 `(` 时按普通 `identifier` 放行，使 `INTERVAL(N,N1,…)` 标量函数与
`INTERVAL expr unit` 日期算术互不抢占；`WAIT` 映射补齐 `FOR UPDATE WAIT n`。

## 8. unparse 覆盖矩阵（`my::unparse`）

| AST 形态 | 重建 | 备注 |
|---|---|---|
| `ParseTree.stmts` | `SELECT …; SELECT …` | `; ` 分隔，末句无分号；`Statement::Empty` 不产出（StatementList 已跳过） |
| `SelectStmt.fields` | `SELECT f1, f2` | 逗号 + 空格 |
| `SelectField.wild_card` | `*` / `t.*` / `s.t.*` | 首片只产生 `*`；`t.*` 输入被拒绝 |
| `SelectField.expr` | 表达式 | 见下方表达式各行 |
| `SelectField.as_name` | `expr AS name` | 裸别名 canonical 化为 `AS`；必要时反引号 |
| `Value::Int` | `123` | i64 |
| `Value::Float` / `Decimal` | 原文拼写 | 如 `1e3` / `1.5` |
| `Value::Str` | `'…'` | `\'` `\\` `\0` `\n` `\r` `\t` `\b` `\Z` 转义 |
| `Value::Bool` / `Null` | `TRUE`/`FALSE`/`NULL` | |
| `Value::Hex` | `0x<digits>`（大写数字串） | `X'…'` 输入也归一为 `0x…`；空值只能 `X''`（`0x` 不可解析） |
| `Expr::RowExpr` | `(a, b, …)` | ≥2 项；`ROW(…)` 输入统一括号形态（上游两种拼写同节点） |
| `CaseExpr` | `CASE [value] WHEN e THEN r … [ELSE e] END` | 简单/搜索 CASE 同节点；`WHEN`/`THEN` 表达式复用 WHERE 片渲染；空 `WHEN` 列表（解析不可产生）输出占位注释 |
| `FuncCastExpr` | `CAST(expr AS type)` / `CONVERT(expr, type)` | 按 `FunctionType` 选择；目标类型见 `cast_type_sql`（`SIGNED`/`UNSIGNED`/`CHAR[(n)]`/`VARCHAR[(n)]`/`TEXT[(n)]`/`DECIMAL[(p[, s])]`/`DATE`/`TIME[(fsp)]`/`DATETIME[(fsp)]`/`TIMESTAMP[(fsp)]`/`YEAR`/`JSON`/`DOUBLE`/`FLOAT`）；`REAL`/`FLOAT(p≥25)`/`DOUBLE PRECISION` 规范化为 `DOUBLE`、`FLOAT(p<25)` 规范化为 `FLOAT`（输入精度不进 AST）；`explicit_charset` 与 `CastBinaryOperator`（解析不可产生）输出占位注释 |
| 类型化字面量 `FuncCallExpr` | `DATE '…'` / `TIME '…'` / `TIMESTAMP '…'` | 仅当 `fn_name` 为 `date`/`time`/`timestamp` 且单个字符串实参；其余普通函数调用仍输出 `name(args…)` |
| `DATE_ADD`/`DATE_SUB`（`expr ± INTERVAL n unit`） | `d + INTERVAL 1 DAY` / `d - INTERVAL '2' MONTH` | 日期操作数与 `+`/`-` 同级（`expr_sql_at(PREC_ADD)`）；数量是完整 `Expression`，**平铺渲染不加括号**（补括号会被 `INTERVAL(…)` 关键字函数路径截走、不可再解析；显式 `ParenthesesExpr` 自带括号）；`SQL_TSI_*` 单位折叠为基础单位拼写（`YEAR`），复合单位输出 `YEAR_MONTH` 等原拼写 |
| `ColumnNameExpr` | `[schema.][table.]name` | 关键字/特殊字符加反引号 |
| `BinaryOperationExpr` | `l OP r`（`AND OR = <> < <= > >= <=> + - * / % DIV \| & ^ << >>`） | 优先级感知：镜像语法 `%left`/`%prec` 全层级（`OR` < `XOR` < `AND` < 比较 < `\|` < `&` < 移位 < `+ -` < `* / % DIV` < `^` < 一元），左子 `prec < parent`、右子 `prec <= parent` 时补括号（`(a + b) * c`、`a - (b - c)`、`a & (b \| c)`）；解析产生的括号组是显式 `ParenthesesExpr`，canonical 输入逐字节同构。`!=` 规范为 `<>`；`MOD`/`a MOD b` 规范为 `%`；未产生的 op（`LogicXor`/`Not`）输出 `/* unsupported: binary op … */` |
| `UnaryOperationExpr` | `NOT v` / `-v` / `+v` / `~v` / `!v` | `NOT` 复用 WHERE 片（操作数平铺，`NOT(a = 1)` 不再括号化）；`- + ~ !` 为 `%prec neg`，操作数优先级更低时补括号；`-` 的操作数以 `-` 开头时输出 `- -v`（避免 `--` 注释）。其他 op 输出占位注释 |
| `ParenthesesExpr` | `(e)` | 括号是 AST 节点，逐层输出 |
| `IsNullExpr` | `e IS [NOT] NULL` | |
| `PatternInExpr` | `e [NOT] IN (a, b)` / `e [NOT] IN (SELECT …)` | `sel` 非空走子查询（恒括号）；空列表（不会由解析产生）渲染 `IN ()` |
| `ExistsSubqueryExpr` | `[NOT] EXISTS (SELECT …)` | `not` 决定前缀；子查询恒括号 |
| `CompareSubqueryExpr` | `l op ANY|ALL (SELECT …)` | `all=false` 输出 `ANY`（`SOME` 输入规范化）；算子复用 `binary_op_sql` |
| `BetweenExpr` | `e [NOT] BETWEEN a AND b` | |
| `PatternLikeOrIlikeExpr` | `e [NOT] LIKE p [ESCAPE 'c']` | 缺省 escape `\\` 省略 ESCAPE；非缺省按单字符输出；`is_like=false`（不可由解析产生）输出占位注释 |
| `AggregateFuncExpr` | `COUNT(*)` / `COUNT(e)` / `SUM(e)` / `MIN(e)` / `MAX(e)` / `AVG(e)` / `BIT_AND(e)` / `BIT_OR(e)` / `BIT_XOR(e)` / `STDDEV_POP(e)` / `STDDEV_SAMP(e)` / `VAR_POP(e)` / `VAR_SAMP(e)` / `GROUP_CONCAT([DISTINCT] e, … [ORDER BY …] [SEPARATOR 's'])` | 函数名大写；`DISTINCT` 前缀按 AST 重建；`f=count && args=[Int(1)]` 统一输出 `COUNT(*)`（上游 `COUNT(*)`/`COUNT(1)` 同构）；`filter` 非空追加 `FILTER (WHERE …)`；GROUP_CONCAT 把末位实参当分隔符（缺省 `','` 省略 `SEPARATOR`，再解析仍合成同一 AST），聚合内 `order` 输出 `ORDER BY …` |
| `Expr::DefaultExpr` | `DEFAULT` | 无名形态（`VALUES (DEFAULT)` / `SET col = DEFAULT`）；带列名形态输出占位注释 |
| `Expr::ParamMarkerExpr` | `?` | canonical 无参数名；`offset` 即 token 偏移 |
| `Expr::VariableExpr` | `@name` / `@@x` / `@@global.x` / `@@session.x` | 系统变量按 `is_global`/`explicit_scope` 选拼写（`@@local.` 归一 `@@session.`）；名字按标识符反引号化；`SetStmt` 里系统变量输出 `GLOBAL name = …`（is_global）或裸 `name = …` |
| `Statement::Set` | `SET @a = 1, GLOBAL x = 'y'` | `ast.SetStmt` 子集；`:=` 归一 `=`；`ON`/`BINARY` 值按字符串字面量拼写 |
| `Statement::DropIndex` | `DROP INDEX [IF EXISTS] name ON tbl` | DDL 剩余片 |
| `CreateTableStmt.refer_table` | `CREATE TABLE t2 LIKE t1` | `(LIKE t1)` 括号形态归一无括号 |
| `CreateIndexStmt.index_type` | `CREATE INDEX i USING BTREE ON t (a)` | 恒输出 `ON` 之前的 `IndexTypeOpt` 位置；`RTREE`/`HYPO` 不可由解析产生 |
| `AlterTableSpec`（DDL 剩余片） | `MODIFY COLUMN … [FIRST\|AFTER col]` / `CHANGE COLUMN old new …` / `DROP INDEX\|PRIMARY KEY\|FOREIGN KEY\|CHECK name` / `RENAME TO\|COLUMN a TO b\|INDEX a TO b` / `ALTER COLUMN col SET DEFAULT v\|(expr)\|DROP DEFAULT` | `ADD/MODIFY/CHANGE` 的位置恒输出；`KEY`/`CONSTRAINT`/`AS`/`=`/无 `COLUMN` 拼写归一（见 §3.17） |
| `InsertStmt.priority` / `UpdateStmt.priority` | `INSERT LOW_PRIORITY …` / `UPDATE HIGH_PRIORITY …` | 紧随语句关键字、`IGNORE` 之前 |
| `InsertStmt.partition_names` / `TableName.partition_names` | `INSERT INTO t PARTITION (p0) VALUES …` / `SELECT * FROM t PARTITION (p0)` | 前者在表引用之后；后者由 `table_name_sql` 渲染（DDL 上下文恒空） |
| `WindowFuncExpr` | `NAME(args…) [FROM LAST] [IGNORE NULLS] OVER spec [FILTER (WHERE …)]` | 聚合窗口名大写（含第十七片聚合族）、具名窗口函数名保留拼写、adapt 扩展普通函数按标识符；`COUNT(*)` 同构；修饰顺序镜像语法；`OVER w` 纯别名不加括号 |
| `IsTruthExpr` | `expr IS [NOT] TRUE|FALSE` | `true_` 1/0；其他值（解析不可产生）输出占位注释；`IS UNKNOWN` 折叠为 `IS NULL` |
| `WindowSpec` | `OVER w` / `OVER ( [ref] [PARTITION BY …] [ORDER BY …] [frame] )` | `only_alias` 决定括号；`WINDOW w AS (…)` 复用同一 body |
| `FrameClause` / `FrameExtent` / `FrameBound` | `ROWS|RANGE|GROUPS start` / `BETWEEN start AND end` | 单边界 `end == CURRENT ROW` 输出单边界；`UNBOUNDED PRECEDING/FOLLOWING`、`n PRECEDING/FOLLOWING`、`CURRENT ROW`、`INTERVAL <amount> <UNIT> PRECEDING/FOLLOWING`（第十七片；数量平铺不加括号，`SQL_TSI_*` 折叠基础单位）按 AST 重建 |
| `FuncCallExpr` | `[schema.]name(args…)` | `Tp=Keyword`（`COALESCE`/`LEFT`/`RIGHT`）关键字裸写；其余保留词法原文拼写（必要时反引号）；零实参 `name()`、多实参逗号+空格；`schema` 为空省略 |
| `SelectStmt` 选项 | `SELECT` / `SELECT DISTINCT` / `SELECT ALL` | 依 `distinct` 与 `select_stmt_opts.explicit_all`；两者同时为真时 DISTINCT 优先 |
| `SelectStmt.group_by` | `… GROUP BY item [ASC|DESC], … [WITH ROLLUP]` | 复用 `ByItem` 渲染；`rollup=true` 追加 `WITH ROLLUP`；位于 WHERE 之后、HAVING 之前 |
| `SelectStmt.window_specs` | `… WINDOW w AS (…) [, …]` | 位于 HAVING 之后、ORDER BY 之前；定义体复用 `WindowSpec` body |
| `SelectStmt.having` | `… HAVING <expr>` | 表达式直接复用 WHERE 片 `expr_sql`；聚合在表达式内按上行重建 |
| `SelectStmt.order_by` | `… ORDER BY item [ASC|DESC], …` | 隐式升序（`null_order=true`）省略方向；显式 ASC 必须输出 |
| `SelectStmt.limit` | `… LIMIT count` / `… LIMIT offset, count` | 规范化为逗号形式；缺 count 的时间不会由解析产生，渲染占位注释 |
| `ByItem.expr` | 表达式或 `PositionExpr` → `n` | 位置引用输出整数（GROUP BY 与 ORDER BY 共用） |
| `SelectStmt.where_clause` | `… WHERE <expr>` | 位于 FROM 之后 |
| `SelectStmt.from` | `FROM …` | |
| `SelectStmt.is_in_braces` / `with_before_braces` / `with` | `(SELECT …)` / `WITH … SELECT …` / `WITH … (SELECT …)` / `(WITH … SELECT …)` | `with` 非空先输出 `WITH [RECURSIVE] …`；`with_before_braces` 决定 WITH 在括号外；`is_in_braces` 决定整体括号 |
| `WithClause` / `CommonTableExpression` | `WITH [RECURSIVE] name[(col, …)] AS (query), …` | CTE 按 AST 顺序；列清单空省略；CTE 查询恒括号（`SubqueryExpr`）；递归只重建关键字 |
| `SetOprStmt` | `[WITH … ] op1 UNION op2 … [ORDER BY …] [LIMIT …]` | 顶层 `is_in_braces` 时整体加括号；`ORDER BY`/`LIMIT` 为上提字段 |
| `SetOprSelectList` | 逐项 + 算子；嵌套分组恒 `( … )` | 非首项的算子取自该项 `AfterSetOperator`；算子拼写见 `SetOprType::sql`（`UNION ALL` 等）；分组自身 `ORDER BY`/`LIMIT` 输出在括号内 |
| `SetOprItem` | `SelectStmt` 或 `(SetOprSelectList)` | 嵌套分组固定括号（上游 `Restore` 同款） |
| `Expr::SubqueryExpr` | `( <query> )` | 标量子查询与 CTE 体；`query` 为 `SelectStmt`/`SetOprStmt`（可携带 WITH） |
| `Join` | `t1, t2` / `t1 JOIN t2 ON c` / `t1 JOIN t2 USING (a, b)` / `t1 LEFT JOIN t2 ON c` / `t1 RIGHT JOIN t2 USING (a)` / `t1 FULL JOIN t2 …` / `t1 NATURAL [LEFT|RIGHT] JOIN t2` / `t1 STRAIGHT_JOIN t2 …` | 左结合展平；`CrossJoin` 无 ON/USING → 逗号，有 ON/USING → `JOIN …`；`INNER`/`CROSS`/`OUTER` 拼写不进入 AST，不可重建；无条件的 LEFT/RIGHT/FULL 输出占位注释（解析不会产生）；NATURAL 不输出条件 |
| `OnCondition` | `ON <expr>` | 表达式直接复用 WHERE 片 `expr_sql`（括号节点显式输出） |
| `Join.using` | `USING (col, …)` | 字段名 `r#using`；`ON` 与 `USING` 同时存在（手写 AST）输出占位注释 |
| `JoinType` | `JOIN` / `LEFT JOIN` / `RIGHT JOIN` / `FULL JOIN` | 由 `CrossJoin`/`LeftJoin`/`RightJoin`/`FullJoin` 决定；`FULL JOIN` 为 adapt 扩展 |
| `TableSource` | `table [AS alias]` / `(query) [AS alias]` | 基表省略空 alias；派生表恒括号，别名非空才输出 `AS`（无别名派生表自第十七片起可解析，canonical 保持无别名形态）；`offset` 不参与渲染 |
| `TableName` | `[schema.]name` | |
| `Statement::Insert` | `[REPLACE|INSERT [IGNORE]] INTO tbl [(cols)] VALUES (…), (…) [ON DUPLICATE KEY UPDATE …]` / `… INTO tbl [(cols)] <query> [ON DUPLICATE …]` / `… INTO tbl SET col = expr, …` | 恒输出 `INTO`；`columns:None` 省略清单、`Some([])` 输出 `()`；`select` 为 `is_in_braces` 的查询时括号由 `select_sql` 重建；`setlist` 逐对 `col = expr` 重建 `SET` 形态（列/值数量不一致时输出占位注释——解析不会产生） |
| `InsertStmt.table` | `[schema.]tbl` | 单表 `TableRefsClause{Join{TableSource}}`，别名省略（语法不允许 INSERT 别名） |
| `Statement::Update` | `[WITH … ]UPDATE [IGNORE] tbl SET a = 1, … [WHERE …] [ORDER BY …] [LIMIT n]`（多表：`UPDATE t1, t2 SET …` / `UPDATE t1 JOIN t2 … SET …`） | 复用 `TableRefs`/`expr_sql` 渲染；`with` 非空前置；`ignore_err` 输出 `IGNORE`；ORDER/LIMIT 复用 `order_by_sql`/`limit_sql`（多表形态解析不产生） |
| `Assignment` | `col = expr` | `UPDATE`/`ON DUPLICATE` 共用 |
| `Statement::Delete` | `[WITH … ]DELETE [LOW_PRIORITY|HIGH_PRIORITY|DELAYED] [QUICK] [IGNORE] FROM tbl [WHERE …] [ORDER BY …] [LIMIT n]`；多表 `DELETE … t1, t2 FROM <refs> [WHERE …]` / `DELETE … FROM t1, t2 USING <refs> [WHERE …]` | 修饰词按 `priority → QUICK → IGNORE` 顺序；多表按 `before_from` 重建两形态（`tables` 缺失输出占位注释）；表别名按 `TableSource` 输出 `AS x`；`with` 非空前置；ORDER/LIMIT 复用 `order_by_sql`/`limit_sql`（仅单表） |
| `SelectStmt.kind == Table` | `TABLE t [ORDER BY …] [LIMIT n]`（可带 `WITH` 前置/外层括号） | 改写成 `SELECT *` 会改变 `Kind` 破坏同构，故保留 `TABLE` 重建；非单表 `From` 输出占位注释 |
| `Statement::CreateTable` | `CREATE TABLE [IF NOT EXISTS] t (col TYPE …, PRIMARY KEY …, …) [ENGINE = value]` | 列先于约束（`Cols`/`Constraints` 分开存储）；空列/约束时省略 `()`；`select` 非空（解析不可产生）输出占位注释 |
| `ColumnDef` | `col TYPE [NOT NULL|NULL] [DEFAULT expr] [PRIMARY KEY] [UNIQUE]` | 选项按 AST 顺序输出；`NOT NULL` 重建 `NOT` + `NULL` |
| `FieldType` | `INT[(n)]` / `BIGINT[(n)]` / `DECIMAL[(p[, s])]` / `VARCHAR(n)` / `TEXT[(n)]` / `BOOL` | `-1` = 未指定；`BOOLEAN`→`BOOL`、`INTEGER`→`INT`；`UNSIGNED`/`ZEROFILL` 仅手写 AST 可能出现，输出后不可再解析（词法未覆盖） |
| `IndexDef` | `PRIMARY KEY [name] (keys)` / `UNIQUE KEY [name] (keys)` / `KEY [IF NOT EXISTS] [name] (keys)` | `CONSTRAINT name …` 输入统一改写成索引名形式；键列 `col[(len)] [DESC]`，升序省略方向 |
| `Statement::CreateIndex` | `CREATE [UNIQUE] INDEX [IF NOT EXISTS] name ON t (parts)` | `key_type == Unique` 输出 `UNIQUE`；`IndexPartSpecification.length`/`desc` 按 AST 重建 |
| `Statement::DropTable` | `DROP TABLE|VIEW [IF EXISTS] t1, t2` | `is_view` 决定 `VIEW`；多表逗号分隔 |
| `Statement::AlterTable` | `ALTER TABLE t ADD COLUMN [IF NOT EXISTS] col TYPE …, DROP COLUMN [IF EXISTS] col` | `AlterTableType::AddColumns`/`DropColumn` 按 AST 重建；多 spec 逗号分隔 |
| `TableOption` | `ENGINE = InnoDB` | 简单标识符裸写，否则单引号字符串 |
| 子集外节点 | `/* unsupported: … */` | 不静默输出错误 SQL |

`parse -> unparse -> parse` 的 AST（含 `offset`/`pos` 字节位置）同构要求输入为
canonical 形式（＝ unparse 输出）。带尾分号、双引号字符串、相邻字符串拼接、
`LIMIT n OFFSET m`、`COUNT(1)`、小写关键字等非 canonical 输入只保证值/结构等价，
位置可能随空白/拼写长度变化。

**片 38 unparse 增量**：限定通配符 `t.*`/`db.t.*`（既有 `field_sql` 复用）；
`SetCollationExpr` 输出 `expr COLLATE name`（低优先级左操作数括号化）；
`UdfExpr` 输出 `expr alias` / `expr AS alias`（`foo(VARIADIC a)` 原样）；
`VALUES` SelectStmt 输出 `VALUES ROW(v,…) [, ROW(…)] [ORDER BY] [LIMIT]`；
`Join.explicit_parens` 在 `join_sql` 外层包 `(…)`；`TableSource.lateral`
输出 `LATERAL (query) [bare_alias]`；`DATE_ADD/DATE_SUB` 依
`FuncCallExpr.interval_op` 在 `expr ± INTERVAL …` 与
`DATE_ADD(expr, INTERVAL …)` 间选择，`ADDDATE/SUBDATE` DAY 简写输出两参；
`GROUP_CONCAT` 窗口复用 `group_concat_core_sql`（`WindowFuncExpr.order`）；
DDL 类型 `ENUM/SET/JSON/BIT/YEAR/INT/VECTOR/LONG VARCHAR` canonical 输出，
`LONG`/`LONG VARBINARY` 归一 `MEDIUMTEXT`/`MEDIUMBLOB`；VIEW
`WITH CHECK OPTION` 归一 `WITH CASCADED CHECK OPTION`。

**片 39 unparse 增量**：`ExplainStmt` 输出 `EXPLAIN [ANALYZE] [FORMAT=…]
<stmt>`（FORMAT 在 ANALYZE 后；缺省 `"row"` 省略；可安全裸写的格式名
直接输出，`ROW`/关键字/特殊字符回退单引号字符串）；`ExplainStmt` 内层
`ShowColumns` 输出 `EXPLAIN tbl [col]`（`DESCRIBE`/`DESC` 归一为
`EXPLAIN`）；`ExplainForStmt` 输出 `EXPLAIN [FORMAT=…] FOR CONNECTION id`；
`ShowStmt` 输出各目标 canonical（`FIELDS→COLUMNS`、`KEYS/INDEXES→INDEX`、
`SCHEMAS→DATABASES`、`CHARACTER SET→CHARSET`、`SESSION` 省略、`IN→FROM`、
`CREATE SCHEMA→CREATE DATABASE`、`SHOW GRANTS` 用户/角色按需引用、
`CURRENT_USER` 省略括号、`SHOW PROFILE` 类型/`FOR QUERY`/`LIMIT` 重建）
并追加 `LIKE`/`WHERE` 过滤；`MatchAgainst` 输出 `MATCH (cols) AGAINST
(expr [IN BOOLEAN MODE|WITH QUERY EXPANSION])`；`SelectStmtOpts.straight_join`
输出 `SELECT STRAIGHT_JOIN [DISTINCT|ALL] …`。

**片 40 unparse 增量**：`PREPARE name FROM '…'|@var`（`DROP PREPARE`
归一 `DEALLOCATE PREPARE`）；`EXECUTE name [USING @a, …]`；
`ANALYZE [NO_WRITE_TO_BINLOG] TABLE t1, t2 [UPDATE HISTOGRAM ON cols [WITH
opts] | DROP HISTOGRAM ON cols]`（TiDB 列选择/索引/分区/选项族也可按 AST
重建）；`FLUSH` 全目标（`LOCAL` 归一 `NO_WRITE_TO_BINLOG`、`TABLES t [WITH
READ LOCK|FOR EXPORT]`、`RELAY LOGS [FOR CHANNEL '…']`、`OPTIMIZER_COSTS`/
`USER_RESOURCES`）；`USE db`；`CALL [schema.]proc(args)`（无括号归一 `()`）；
`DO expr, …`；`LOAD DATA` 全字段重建（`LOCAL` 缺省前已由动作写 Ignore；
`FIELDS`/`LINES` 规范顺序、`SET`/`WITH` 选项、列/用户变量清单）；
`GRANT` 三类语句（权限列表/动态权限/列权限、对象类型/level、用户/角色
按需引用、`WITH GRANT OPTION`；`GRANT PROXY`/`GRANT ROLE`）；`CHECK TABLES
t[, t] [options]`；`LOCK TABLES t [AS alias] READ|WRITE`/`UNLOCK TABLES`；
`TRUNCATE TABLE t`；`BEGIN`/`START TRANSACTION`（特征列表归一顺序）、
`COMMIT`/`ROLLBACK`（completion 归一）、`SAVEPOINT`/`RELEASE SAVEPOINT`；
`CONVERT(expr USING charset)`（`FuncCallExpr` 形态重建）。

**片 41 unparse 增量**：`Value::BigInt` 原样十进制输出；`Value::Introduced`
输出 `_charset'…'` / `_charset 0x…`（hex 归一 `0x` 大写）；`Expr::ValuesExpr`
输出 `VALUES(col)`、`DefaultExpr{name:Some}` 输出 `DEFAULT(col)`；
`VariableExpr.value` 输出 `@a := expr`（变量名简单时裸写，系统变量原前缀），
`SetStmt` 变量赋值同理；`BINARY expr` 输出 `BINARY <unary>`；CAST/类型
`CHARACTER SET cs`、`COLLATE`、空间类型、`FieldTypeTp` charset/binary 组合；
列选项 `COLLATE`/`ON UPDATE CURRENT_TIMESTAMP`/`VISIBLE`/`INVISIBLE`；
`FULLTEXT` 索引定义；`ALTER TABLE … DISABLE|ENABLE KEYS`；`TableOption UNION
= (t1, t2)`；临时 `CREATE/DROP TABLE`；`INSERT … VALUES() AS alias`；SELECT
4 选项；`FOR UPDATE/SHARE [OF …] [NOWAIT|WAIT n|SKIP LOCKED]` 与
`LOCK IN SHARE MODE`；`SELECT INTO` 中置（FROM 前）/尾部（句末，按
`select_into_trailing`）；`USE/IGNORE/FORCE INDEX/KEY [FOR …] (…)`、`PRIMARY`
裸写；派生表列别名 `der(y)`；括号 CTAS 在 SetOpr 前补 `AS`；`LIKE … ESCAPE
<expr>`；`Statement` 新变体（`CreateDatabase/DropDatabase/CreateUser/
DropUser/CreateProcedure/DropProcedure/CreateFunction/DropFunction/
CreateTrigger`）与 `DatabaseOption`/routine/trigger 重建；`NOW`/日期函数
关键字与 `INTERVAL(…)` 标量函数按 `FuncCallExpr` 保留原形态；新词法化关键
字加入 `KEYWORDS`（反引号化）。

## 9. 验证清单

```bash
# 1) 重生成（§2）
/usr/local/bison-fork/bin/bison -L rust -o src/dialect/my/parser_gen.rs \
  grammar/mysql-tidb/adapted/parser_adapt.y

# 2) 编译（16G；不要 workspace 构建）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-run'

# 3) 全量门禁（运行期 16G 上限）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse'

# 4) golden（含 parse->unparse->parse 同构、位置、负例 span、显式 Unsupported）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_select_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_lexer'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_where_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_order_limit_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_join_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_group_agg_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_setop_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_dml_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_expr_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_ddl_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_case_cast_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_compose_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_join_using_upsert'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_window_roundtrip'
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_arith_cast_roundtrip'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_agg_join_rest_roundtrip'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_diag39_roundtrip'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_util40_roundtrip'
bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test my_gap41_roundtrip'

# 5) 账本核对（片 41 后）
grep -c "TODO(adapt)" src/dialect/my/parser_gen.rs   # 593（grammar 662）
grep -c "yyerror(" src/dialect/my/parser_gen.rs      # 1,101（unsupported: 前缀 987）
grep -c '^fn yyaction_' src/dialect/my/parser_gen.rs # 1,995
sha256sum src/dialect/my/parser_gen.rs               # 5edd11d229b642b850355dc6b5e3a802114156e29ce445f73f2b347636c918e4（§2）
```

2026-12-15 实测（片 38 后）：新增 `my_oracle_gaps38_roundtrip` 11 例；
`my_oracle_align` 1 例（total=667 / 双接受 629 / 双拒绝 35 / prepare-valid
3 / 本仓缺口 0 / 硬错位 0）；`my_corpus` 1 例（667 distinct，checked **630**，
gaps **37**）；全量 `cargo test -p dendro-parse --no-fail-fast` **85 套件 +
doc-tests（86 测试目标）全绿：885 通过 / 0 失败 / 17 ignored**。
生成物 **142,742 行**，sha256
`12a10036098633352e165df921a65726d5c7af076cd0f538c86cfee291202103`
（`scripts/regen.sh --check my` 字节一致；连续两次同 hash）。
语料：`tests/corpus/my_compat.txt` 667 distinct，checked **630**，gaps **37**
（`my_compat.gaps` 快照；22 条 oracle gap 全部解析接受，2 条 FULL JOIN
原句按别名 canonical 进入 `not-canonical` gap）。

2026-12-16 实测（片 39 后）：新增 `my_diag39_roundtrip` 8 例（含 419 条
regress 诊断行 canonical 往返稳定、AST 形状/offset、MySQL 拒绝面 span、
关键字函数白名单回归、同族小项）；`my_regress_align`：total=4557 / 双接受
4064 / 双拒绝 36（generic=36 exact=0 mismatch=0）/ 本仓缺口 **457** /
硬错位 0（诊断四类缺口 0）；`my_oracle_align`：total=667 / 双接受 629 /
双拒绝 35 / prepare-valid 3 / 本仓缺口 0 / 硬错位 0；`my_corpus` 667
distinct checked 630 / gaps 37；`spec_mysql_alignment` 5,224 行 全绿。
生成物 **143,859 行**，sha256
`ba0dc54f594c4079a0b0d20f263975b726e1def10736bfc85c96eca109f33f9d`
（`scripts/regen.sh --check my` 字节一致）；`TODO(adapt)` 1,071 → **944**，
生成物 `yyerror(` 800 → **877**（`unsupported: ` 前缀 765 → **802**），
`yyaction_*` 2,002 → **2,003**，纯拒绝动作函数 165 → **198**。
全量门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p
dendro-parse --no-fail-fast'` **89 个测试目标（88 个 Running + doc-tests）
全绿：897 通过 / 0 失败 / 17 ignored**。

2026-12-16 实测（片 40 后）：新增 `my_util40_roundtrip` **11 例**（utility
全族正例/拒绝面 span/AST 形状与 offset/canonical 往返、223 条 regress
utility 行稳定、CONVERT USING、关键字冲突回归、lowering 显式兜底）；
`my_regress_align`：total=4,557 / 双接受 **4,320** / 双拒绝 **37**
（generic=37 exact=0 mismatch=0）/ prepare-valid 0 / 本仓缺口 **200** /
硬错位 0（utility 族缺口 0；余量 200：`(select` 15、create 58、drop 30、
insert 14、select 71、set 7、update 3、delete 1、alter 1）；`my_oracle_align`：
total=667 / 双接受 629 / 双拒绝 35 / prepare-valid 3 / 本仓缺口 0 / 硬错位 0；
`my_corpus`：667 distinct，checked 630，gaps 37；`spec_mysql_alignment`：
**5,224 行**全绿（raw_syntax=72，prepared=3，exact=0，generic=72，mismatch=0）。
生成物 **147,305 行**，sha256
`2f99238ab0ffb13dfa3b7f2c5da301c376a282fe59048937328302c8d0ff5547`
（`scripts/regen.sh --check my` 字节一致；bison **0 冲突**）；`TODO(adapt)`
944 → **712**，生成物 `yyerror(` 877 → **1,038**（`unsupported: ` 前缀
802 → **924**），`yyaction_*` 2,003 → **2,031**，grammar `yyerror(` 875 →
**1,036**，纯拒绝动作函数 198 → **217**（+19，见 §5）。全量门禁
`bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse
--no-fail-fast'` **89 个测试目标（88 个 Running + doc-tests）全绿：
908 通过 / 0 失败 / 17 ignored**。语料 `tests/corpus/my_compat.txt` 667
distinct，checked 630，gaps 37（未改）；`tests/corpus/my_regress_sample.json`
仅修正 `DELIMITER |` 误判行 verdict（行数 4,557 不变；`my_oracle.json`
未改）。

2026-12-16 实测（片 41 后）：新增 `my_gap41_roundtrip` **18 例**（字符集
introducer / CAST·BINARY / 列 charset·collate·ON UPDATE·ENUM / 超 i64 /
CREATE·DROP DATABASE·USER / routine·trigger / SELECT 选项·INTO·括号集合运算·
HAVING·锁子句 / VALUES()·行别名 / @var := / SET TRANSACTION / 关键字函数·
DEFAULT() / DISABLE·ENABLE KEYS·临时表·索引提示 / FULLTEXT·几何·UNION·
INVISIBLE / 括号 CTAS·派生列别名 / ESCAPE 表达式 / 关键字冲突与拒绝面 span /
AST offset / canonical 往返）；更新旧拒绝断言（`my_arith_cast_roundtrip`、
`my_case_cast_roundtrip`、`my_ddl_roundtrip`、`my_ddl_rest_roundtrip`、
`my_expr_roundtrip`、`my_select_roundtrip`、`my_where_roundtrip`、
`my_window_roundtrip`）。`my_regress_align`：total=4,557 / 双接受 **4,520**
/ 双拒绝 **37**（generic=37 exact=0 mismatch=0）/ prepare-valid=0 / 本仓
缺口 **200 → 0** / 硬错位 **0**；`my_oracle_align`：total=667 / 双接受 629
/ 双拒绝 35（generic=35）/ prepare-valid 3（接受 3 / 缺口 0）/ 本仓缺口 0
/ 硬错位 0；`my_corpus`：667 distinct，checked 630，gaps 37（快照未改）；
`spec_mysql_alignment`：**5,224 行**全绿（raw_syntax=72，prepared=3，
exact=0，generic=72，mismatch=0）。生成物 **146,558 行**，sha256
`5edd11d229b642b850355dc6b5e3a802114156e29ce445f73f2b347636c918e4`
（`scripts/regen.sh --check my` 字节一致；bison **0 冲突**）；`TODO(adapt)`
712 → **593**（grammar 662），生成物 `yyerror(` 1,038 → **1,101**
（`unsupported: ` 前缀 924 → **987**），`yyaction_*` 2,031 → **1,995**，
grammar `yyerror(` 1,036 → **1,099**，纯拒绝动作函数 216 → **189**（按生成物
一致口径，见 §5）。全量门禁 `bash -c 'ulimit -v 8388608; CARGO_BUILD_JOBS=1
cargo test -p dendro-parse --no-fail-fast'` **95 个测试目标（94 Running +
doc-tests）全绿：936 通过 / 0 失败 / 17 ignored**。临时探针测试与 docker
容器已清理；未改 `tests/corpus/my_oracle.json` / `my_regress_sample.json` /
`.gaps`。

## 10. 下一片建议与阻塞

片 41 后 `my_regress_align` 本仓缺口 **0**、`my_oracle_align` 本仓缺口 **0**；
后续为功能扩面（未命中现有 oracle/regress 的语法与执行语义）而非缺口收口。

查询组合片已完成子查询表达式、WITH/CTE（含 DML）与派生表；DML 片已完成
原清单的“DML/utility”中的 DML 三分支（INSERT/UPDATE/DELETE）；
算术/一元/普通函数片已完成原第 3 项；DDL 片已完成基础
`CREATE TABLE`/`CREATE INDEX`/`DROP TABLE|VIEW`/`ALTER TABLE ADD|DROP`。
剩余建议按优先级：

1. **位运算/整除法/`||`/`INTERVAL` 算术**：已完成（§3.15；`| & ^ << >>`、
   `DIV`/`MOD` 二元关键字、`||`/`&&`（默认 sql_mode 语义）、
   `expr ± INTERVAL n unit`（含反序拼写与 28 个时间单位）全部直译；
   `DATE_ADD(…)`/`ADDDATE(…)` 函数形态与 `INTERVAL (expr) UNIT` 括号化
   数量显式拒绝）。
2. **CAST/CASE 与类型系统**：CAST/CONVERT/CASE/类型化字面量已完成
   （§3.9）；`COALESCE`/`LEFT`/`RIGHT` 与 `MOD` 已完成（§3.12）；CAST 的
   `YEAR/JSON/DOUBLE[/PRECISION]/FLOAT/REAL` 已完成（§3.15）；剩余
   `BINARY` 运算符、CAST 的 `VECTOR` 目标（TiDB 专有形状不可表示）与
   `ARRAY` 后缀、非白名单关键字函数（`IF(...)`/`DATE(...)` 等），
   需要对应 Value/类型支持后再直译（`VECTOR` 按任务口径保持显式拒绝）。
3. **聚合/窗口剩余**：`GROUP_CONCAT` 的聚合内 `ORDER BY`/`SEPARATOR` 已
   完成（§3.14；其 OVER 形态仍拒绝）；`BIT_AND/OR/XOR`/`STDDEV_POP/
   STDDEV_SAMP/VAR_POP/VAR_SAMP` 与窗口帧 `INTERVAL` 边界已完成（§3.16）；
   剩余（显式拒绝/桩）：`JSON_*AGG`/`APPROX_*`（原桩保留）、窗口帧 `?`
   （未词法化）、单边界 `FOLLOWING`（语法边界）与普通函数 `FILTER`
   （上游无产生式）；`DISTINCT`/`ALL`、`OVER`（含命名 `WINDOW`/帧）与
   聚合 `FILTER` 已完成（§3.12）。
4. **JOIN 剩余**：`NATURAL`/`USING`/`STRAIGHT_JOIN`/`FULL JOIN` 已完成
   （§3.11）；无别名派生表已完成（§3.16，上游 `TableAsNameOpt` 可选）；
   `LATERAL` 派生表 / 表函数保持显式拒绝（§3.16：TiDB v8.5 parser.y 无
   对应产生式——若未来要支持需先升级上游语法源，非本仓单方面扩展）。
5. **DML 剩余**：多表 `UPDATE`/`DELETE`（含 `DELETE … USING`）、
   `DELETE IGNORE`/`QUICK`/`LOW_PRIORITY`、`INSERT … SET` 已完成（§3.14）；
   `INSERT/UPDATE/REPLACE/DELETE` 优先级消费、DML 目标 `PARTITION (…)`、
   `VALUES (DEFAULT)`/`DEFAULT` 列值已完成（§3.17）；table optimizer
   hint 自第十八片起词法层显式 Unsupported（消除静默跳过偏差）；
   `REPLACE`/`ON DUPLICATE`/`INSERT+UPDATE IGNORE`/`UPDATE+DELETE
   ORDER BY+LIMIT` 已完成（§3.11）。
   **DDL 余项已完成（§3.18 第十九片）**：FK 全族（表/列级 MATCH +
   ON DELETE|UPDATE + ALTER ADD|DROP FOREIGN KEY）、生成列
   `[GENERATED ALWAYS] AS (expr) [VIRTUAL|STORED]`、表选项族
   （AUTO_INCREMENT/COMMENT/AVG|MAX|MIN_ROWS/KEY_BLOCK_SIZE/存储形态/
   `CHAR BINARY`）、函数索引 `((expr))`、分区定义族
   （HASH/KEY/LINEAR/RANGE/LIST + `LESS THAN`/`MAXVALUE`）与管理族
   （ADD/DROP/TRUNCATE/EXCHANGE PARTITION）、`SET NAMES/CHARSET` 族、
   `CONVERT TO CHARACTER SET`；TiDB 专有面保持显式拒绝
   （`FORCE AUTO_INCREMENT`/`AUTO_ID_CACHE`/`SHARD_ROW_ID_BITS`/`TTL`/
   重分区/`REORGANIZE`/`REMOVE PARTITIONING`/`IMPORT|DISCARD TABLESPACE`）。
6. **`IS TRUE/FALSE/UNKNOWN`**：已完成（`IsTruthExpr`；`IS UNKNOWN` 折叠
   `IsNullExpr`，§3.12）。
7. **类型化字面量 / 参数 / 变量**：`Literal` 其余臂与 `SimpleExpr` 的变量族；
   `LIMIT ?` 的拒绝臂已就位。
8. **FETCH FIRST/NEXT … ONLY**：如需支持，补 `FETCH/FIRST/NEXT/ROWS/ONLY`
   关键字并直译 1839 臂（`ROW` 已在集合运算片词法化）。
9. **DDL 扩展**：DDL 类型片（§3.13）已完成 `AUTO_INCREMENT`/`UNSIGNED`/
   `ZEROFILL`/显示宽度、列/表 `CHECK`、`ALTER TABLE ADD PRIMARY KEY`、
   `CREATE [OR REPLACE] VIEW`、CTAS、类型矩阵与 `CAST … BINARY`。仍待：
   `CREATE TABLE … LIKE`、`TEMPORARY`、分区
   （`PARTITION BY HASH/RANGE/LIST` 需补关键字与 `PartitionOptions` AST）、
   字符集/排序（含 `CHAR BINARY`）、`COMMENT`/生成列/`FOREIGN KEY`、
   函数索引、索引 `USING/TYPE/COMMENT/LOCK`、
   `ALTER TABLE MODIFY/CHANGE/RENAME/DROP PRIMARY KEY/DROP INDEX`、
   视图 `ALGORITHM/DEFINER/SQL SECURITY/CHECK OPTION`；需要
   `Constraint.Refer`/`ReferenceDef` 与 `IndexOption` AST、
   `ColumnOption` 的 `Comment`/`OnUpdate`/`Generated` 子集。
10. 生成 MySQL 侧 `rules_gen.rs`（`R_*` + `RULE_TEXT`）以对齐 PG 的账本检索方式
    （当前只有 `yyn` + 生成注释）。
