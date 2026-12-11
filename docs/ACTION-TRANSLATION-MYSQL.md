# MySQL 动作直译账本（P2 首片）

> 范围：`grammar/mysql-tidb/adapted/parser_adapt.y` → fork bison `-L rust` →
> `src/dialect/my/parser_gen.rs` 的 **Go 风格语义动作 → Rust 动作** 逐条手译。
> 上游锁定 TiDB `parser.y @ v8.5.0`（`grammar/upstreams.tsv`；BSD-style QL-LICENSE
> + Apache-2.0，非 MySQL GPL 派生）。首片完成/校验时间：**2026-12-12**；
> WHERE 表达式片：**2026-12-12**（同日第二片）。
> PG 侧同机制账本见 `docs/ACTION-TRANSLATION.md`。

## 1. 机制与编号

### 1.1 三份载体

| 载体 | 内容 | 编号 |
|---|---|---|
| `grammar/mysql-tidb/adapted/parser_adapt.y` | 唯一手写源：产生式 + `// C:` 原文（adapt 脚本把 Go 动作统一标成 `// C:`，正文仍是 TiDB Go 代码）+ 手译 Rust | 行号见生成注释 |
| `src/dialect/my/parser_gen.rs` | fork bison 直出：表 + 状态机 + `match yyrule` 动作臂 | **`yyn` = bison 内部规则号** = 用户规则号 + 1（规则 1 = `$accept`） |
| 无 `rules_gen.rs` | MySQL 侧尚未生成 `R_*` 常量 / `RULE_TEXT`；按 `yyn` + 产生式文本检索 | — |

例：生成臂 `1689 => { // SelectStmtBasic: "SELECT" … }` 对应用户规则
`1688`、adapted 语法第 `12496` 行（生成注释里的行号）。检索时先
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
- 同路径连续两次生成 **sha256 相同**（WHERE 片实测）：
  `501d3da50e0328a60a97eda7cc08b0328ea50a2bb4428bb0aeddfafdea9267d3`，
  生成物 **55,147 行**，`grep -c "TODO(adapt)"` = **1,776**。
  （首片 hash 为 `33b205d4…` / 55,000 行 / 1,797；差异来自本片 31 臂手译。）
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
`ResultSetNode` / `TableSource` / `TableName`。差异：`model.CIStr` 展平为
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

## 4. 已直译账本（79 臂 = 首片 48 + WHERE 片 31）

编号：`yyn / 用户号`；产生式文本取生成注释；`adapted 行`为当前语法行号。

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 562 / 561 | `EmptyStmt: %empty` | 6861 |
| 743 / 742 | `Field: '*'` | 8400 |
| 746 / 745 | `Field: Expression FieldAsNameOpt` | 8438 |
| 747 / 746 | `FieldAsNameOpt: %empty` | 8458 |
| 750 / 749 | `FieldAsName: "AS" Identifier` | 8471 |
| 752 / 751 | `FieldAsName: "AS" "string literal"` | 8481 |
| 753 / 752 | `FieldList: Field` | 8492 |
| 754 / 753 | `FieldList: FieldList ',' Field` | 8515 |
| 758 / 757 | `HavingClause: %empty` | 8575 |
| 760 / 759 | `AsOfClauseOpt: %empty` | 8596 |
| 1378 / 1377 | `Literal: "FALSE"` | 9805 |
| 1379 / 1378 | `Literal: "NULL"` | 9817 |
| 1380 / 1379 | `Literal: "TRUE"` | 9829 |
| 1381 / 1380 | `Literal: "floating-point literal"` | 9841 |
| 1382 / 1381 | `Literal: "decimal literal"` | 9860 |
| 1383 / 1382 | `Literal: "integer literal"` | 9879 |
| 1390 / 1389 | `StringLiteral: "string literal"` | 9991 |
| 1391 / 1390 | `StringLiteral: StringLiteral "string literal"` | 10004 |
| 1405 / 1404 | `OrderByOptional: %empty` | 10162 |
| 1423 / 1422 | `SimpleIdent: Identifier` | 10354 |
| 1424 / 1423 | `SimpleIdent: Identifier '.' Identifier` | 10368 |
| 1425 / 1424 | `SimpleIdent: Identifier '.' Identifier '.' Identifier` | 10384 |
| 1652 / 1651 | `TableName: Identifier` | 12180 |
| 1653 / 1652 | `TableName: Identifier '.' Identifier` | 12189 |
| 1689 / 1688 | `SelectStmtBasic: "SELECT" SelectStmtOpts SelectStmtFieldList HavingClause` | 12496 |
| 1691 / 1690 | `SelectStmtFromTable: SelectStmtBasic "FROM" TableRefsClause WhereClauseOptional SelectStmtGroup HavingClause WindowClauseOptional` | 12561 |
| 1692 / 1691 | `TableSampleOpt: %empty` | 12610 |
| 1704 / 1703 | `SelectStmt: SelectStmtBasic WhereClauseOptional SelectStmtGroup OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption` | 12726 |
| 1706 / 1705 | `SelectStmt: SelectStmtFromTable OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption` | 12798 |
| 1717 / 1716 | `WindowClauseOptional: %empty` | 12974 |
| 1776 / 1775 | `TableRefsClause: TableRefs` | 13440 |
| 1777 / 1776 | `TableRefs: EscapedTableRef` | 13459 |
| 1778 / 1777 | `TableRefs: TableRefs ',' EscapedTableRef` | 13485 |
| 1783 / 1782 | `TableFactor: TableName PartitionNameListOpt TableAsNameOpt AsOfClauseOpt IndexHintListOpt TableSampleOpt` | 13547 |
| 1786 / 1785 | `PartitionNameListOpt: %empty` | 13610 |
| 1788 / 1787 | `TableAsNameOpt: %empty` | 13631 |
| 1790 / 1789 | `TableAsName: Identifier` | 13643 |
| 1791 / 1790 | `TableAsName: "AS" Identifier` | 13654 |
| 1807 / 1806 | `IndexHintListOpt: %empty` | 13783 |
| 1840 / 1839 | `SelectStmtLimitOpt: %empty` | 13979 |
| 1851 / 1850 | `SelectStmtOpts: %empty` | 14093 |
| 1860 / 1859 | `SelectStmtFieldList: FieldList` | 14204 |
| 1861 / 1860 | `SelectStmtGroup: %empty` | 14222 |
| 1863 / 1862 | `SelectStmtIntoOption: %empty` | 14239 |
| 1869 / 1868 | `SelectLockOpt: %empty` | 14343 |
| 2283 / 2282 | `StatementList: Statement` | 17176 |
| 2284 / 2283 | `StatementList: StatementList ';' Statement` | 17198 |
| 2494 / 2493 | `WhereClauseOptional: %empty` | 18931 |

WHERE 片新增 31 臂（`adapted 行`取生成注释）：

| yyn / 用户号 | 产生式 | adapted 行 |
|---|---|---|
| 274 / 273 | `NotSym: not2`（`$$ = "NOT"`） | 4307 |
| 670 / 669 | `Expression: Expression logOr Expression` | 7811 |
| 672 / 671 | `Expression: Expression logAnd Expression` | 7837 |
| 673 / 672 | `Expression: "NOT" Expression` | 7853 |
| 692 / 691 | `ExpressionList: Expression` | 7987 |
| 693 / 692 | `ExpressionList: ExpressionList ',' Expression` | 7995 |
| 703 / 702 | `BoolPri: BoolPri IsOrNotOp "NULL"` | 8073 |
| 704 / 703 | `BoolPri: BoolPri CompareOp PredicateExpr` | 8096 |
| 708–715 | `CompareOp: ">=" / '>' / "<=" / '<' / "!=" / "<>" / "=" / "<=>"` | 8154–8204 |
| 716 / 715 | `BetweenOrNotOp: "BETWEEN"` | 8213 |
| 717 / 716 | `BetweenOrNotOp: NotSym "BETWEEN"` | 8220 |
| 718 / 717 | `IsOrNotOp: "IS"` | 8229 |
| 719 / 718 | `IsOrNotOp: "IS" NotSym` | 8236 |
| 720 / 719 | `InOrNotOp: "IN"` | 8245 |
| 721 / 720 | `InOrNotOp: NotSym "IN"` | 8252 |
| 722 / 721 | `LikeOrNotOp: "LIKE"` | 8261 |
| 723 / 722 | `LikeOrNotOp: NotSym "LIKE"` | 8268 |
| 731 / 730 | `PredicateExpr: BitExpr InOrNotOp '(' ExpressionList ')'` | 8332 |
| 733 / 732 | `PredicateExpr: BitExpr BetweenOrNotOp BitExpr "AND" PredicateExpr` | 8377 |
| 734 / 733 | `PredicateExpr: BitExpr LikeOrNotOp SimpleExpr LikeOrIlikeEscapeOpt` | 8409 |
| 741 / 740 | `LikeOrIlikeEscapeOpt: %empty`（`$$ = "\\"`） | 8510 |
| 742 / 741 | `LikeOrIlikeEscapeOpt: "ESCAPE" "string literal"` | 8518 |
| 1443 / 1442 | `SimpleExpr: '(' Expression ')'` | 10666 |
| 2493 / 2492 | `WhereClause: "WHERE" Expression` | 19066 |

外加两处既有臂的 WHERE 接线（非新增规则）：`SelectStmt`（1704）与
`SelectStmtFromTable`（1691）把 `WhereClauseOptional` 的 `Item::Expr`
写入 `SelectStmt.where_clause`；空臂仍为 `Item::Empty`。

### 4.1 已直译动作内的防御性拒绝（32 处）

这些臂同时构造 AST 并校验子项类型；命中即 `ParseError::Unsupported`：

| yyn | 防御消息 |
|---|---|
| 753 | `SELECT field` |
| 754 | `SELECT field list` / `SELECT field` |
| 1381–1383 | `float literal` / `decimal literal` / `integer literal` |
| 1391 | `string literal concatenation` |
| 1689 | `SELECT options` / `SELECT field list` |
| 1691 | `select statement` / `FROM clause` / `WHERE clause` |
| 1704 | `select statement` / `WHERE clause` |
| 1706 | `select statement` |
| 1776–1778 | `table reference` |
| 1783 | `table name` / `table alias` |
| 1860 | `SELECT field list` |
| 2283–2284 | `statement` |
| 693 | `expression list` |
| 703 | `IS NULL expression` |
| 704 | `comparison expression` |
| 731 | `IN predicate` / `IN predicate list` |
| 733 | `BETWEEN predicate` |
| 734 | `LIKE predicate`（另有 1 处非 Unsupported：`ESCAPE must be a single character` → `ParseError::Syntax`） |

统计口径（生成物实测）：`yyerror(` 共 **123** 次 = 纯拒绝 91 + 直译动作防御
32（其中 31 条带 `unsupported: ` 前缀，1 条为 ESCAPE 参数错误的 Syntax 消息）。

## 5. 显式拒绝臂（91 臂）

纯拒绝臂：动作只含 `yyerror(&@1, "unsupported: <产生式>")` + `YYERROR()`，
不构造任何 AST。`yyerror` 消息经接胶层转 `ParseError::Unsupported{production}`。

| LHS | 臂数 | yyn | 消息 |
|---|---|---|---|
| `Expression` | 6 | 669, 671, 674–677 | @var:= / XOR / MATCH…AGAINST / IS TRUE|FALSE|UNKNOWN |
| `BoolPri` | 2 | 705–706 | comparison subquery / comparison @var |
| `PredicateExpr` | 4 | 732, 735–737 | IN subquery / ILIKE / REGEXP / MEMBER OF |
| `BitExpr` | 15 | 1407–1421 | 算术/位运算/INTERVAL 表达式 |
| `SimpleExpr` | 28 | 1427–1456 | 函数/窗口/参数/变量/聚合/一元/子查询/行构造/CAST/CASE/CONVERT/COLLATE/JSON 提取等 |
| `Literal` | 5 | 1385–1389 | UNDERSCORE_CHARSET / hex / bit |
| `Field` | 2 | 744–745 | `t.*` / `db.t.*` |
| `SelectStmt` | 3 | 1705–1708 | `SELECT … FROM DUAL` / `TABLE` / `VALUES` |
| `SelectStmtFromDualTable` | 1 | 1690 | `SELECT … FROM DUAL` |
| `SelectStmtOpts` | 1 | 1852 | SELECT options（DISTINCT/ALL/priority/…） |
| `SelectStmtGroup` | 1 | 1862 | GROUP BY |
| `OrderByOptional` | 1 | 1406 | ORDER BY |
| `SelectStmtLimitOpt` | 1 | 1841 | LIMIT |
| `SelectLockOpt` | 8 | 1870–1877 | FOR UPDATE/SHARE / NOWAIT / WAIT / SKIP LOCKED / LOCK IN SHARE MODE |
| `SelectStmtIntoOption` | 1 | 1864 | INTO OUTFILE |
| `WindowClauseOptional` | 1 | 1718 | WINDOW |
| `HavingClause` | 1 | 759 | HAVING |
| `AsOfClauseOpt` | 1 | 761 | AS OF TIMESTAMP |
| `PartitionNameListOpt` | 1 | 1787 | PARTITION 选择 |
| `IndexHintListOpt` | 1 | 1808 | index hint |
| `TableSampleOpt` | 2 | 1693–1694 | TABLESAMPLE |
| `TableRef` | 1 | 1782 | JOIN in FROM |
| `TableFactor` | 2 | 1784–1785 | FROM 子查询 / 括号表引用 |
| `EscapedTableRef` | 1 | 1780 | ODBC 转义表引用 |
| `TableName` | 1 | 1654 | `*.*` 表名 |

> 注意：其中 `JOIN` / GROUP BY / ORDER BY / LIMIT / HAVING / WINDOW /
> TABLESAMPLE / PARTITION / index hint 等族**当前词法器不识别其首关键字**
> （见 §7），实际输入会先得到语法错误；这些拒绝臂是词法器扩展后的防线，
> 不是“当前可达”的判定。当前可达的拒绝路径见 §6.2。
>
> WHERE 片后**已可达**的拒绝臂（测试断言）：
> `IS TRUE/FALSE`（675/676）、`IN subquery`（732）、`row constructor`
> （SimpleExpr 1427 范围内的臂）、`subquery expression`、`SELECT options`
> （DISTINCT，1852）、`arithmetic/bit operation`（`*` 等，1407+）、
> DECIMAL/hex/bit 字面量等。`IS UNKNOWN`（677）与 XOR/MATCH、ILIKE/REGEXP/
> MEMBER OF、`!`/`~`/`-`/`+` 一元与算术族仍因词法缺 token 而先报语法错误。

## 6. 剩余桩与风险表

### 6.1 总量

生成动作臂 **1,965** = 已直译 **79** + 纯拒绝 **91** + 上游原本就无动作的
空/原生臂 **19** + 仍是 `TODO(adapt)` 的桩 **1,776**。

19 个原生臂（未改动，上游动作本身就是空/直通）：
`KeyOrIndexOpt`、`ColumnKeywordOpt`、`PrimaryOpt`、`DefaultKwdOpt`、
`AsOpt`(2)、`RestrictOrCascadeOpt`、`EqOpt`、`IntoOpt`、`OptionalBraces`(2)、
`OptWild`(2)、`OuterOpt`、`StatsPersistentVal`(2)、`OptTable`、`OptInteger`、
`optValue`。

### 6.2 静默默认桩风险表（必须逐条记住）

| 风险点 | 现状 | 处置 |
|---|---|---|
| 顶层 `Statement` 的 96 个非 SELECT 备选仍是桩 | 若其子动作不写 `.statement`，骨架默认得到 `Statement::Unsupported`（**默认哨兵**） | `StatementList` 动作检测 `Unsupported` → `unsupported: statement`，不静默跳过。当前最小词法器下多数非 SELECT 语句在更早处语法错误 |
| `EmptyStmt` 与“未译语句”同形 | `EmptyStmt` 显式写 `Statement::Empty`；未译桩是 `Unsupported` | `StatementList` 只跳过 `Empty`，拒绝 `Unsupported` |
| `<item>` 规则默认整 union 克隆 | 同标签默认传递安全；`<ident>` → `<item>` 会丢载荷 | `TableAsName: Identifier` 已显式搬运（§1.4） |
| 未译子句的非空备选只改 wrapper | 若 wrapper 是 `A: B`（`B` 是 action 桩），默认会把 `B` 的 `Default` 传上来 | 在 wrapper 备选上直接插入拒绝动作（如 `OrderByOptional: OrderBy`），**不依赖** `OrderBy` 自身动作 |
| `simple_select` 的选项/子句被忽略 | `SelectStmtOpts` 只有空臂直译；非空显式拒绝 | `SELECT DISTINCT/ALL/priority` 不会静默变成普通 SELECT（DISTINCT 已词法化，现可达该拒绝臂；`ALL` 仍是标识符，`SELECT ALL` 会被当字段名） |
| `SelectField::text` / projection offset | 上游依赖源文本切片 | 本片不填充；AST 位置用 `offset` 字段。`text` 恒空串，文档化偏差 |
| 字符串字面量拼接 | 上游同时维护 projection offset | 本片只拼接值；offset 取首字面量 |
| 整数溢出 | 上游 `intLit` 可为 uint64/超大整型 | 本片词法按 i64 解析，溢出报 Syntax（`integer literal out of range for i64`），不静默回绕 |
| 十六进制/位字面量 | 上游有 `hexLit`/`bitLit` token | 本片词法显式 Unsupported，不拆成 `0` + 标识符 |
| TiDB 专有语句 | ADMIN/SPLIT/PLACEMENT/FLASHBACK/CALIBRATE/TRACE/RECOMMEND/TIFLASH；以及 `CREATE/ALTER/DROP/SHOW PLACEMENT`、`CREATE/DROP BINDING`、`SET CONFIG`、`SHOW STATS/BINDINGS`、`PLAN REPLAYER`、`IMPORT INTO` | 词法器在**语句起始位置**拦截单关键字与双词前缀，报 `Unsupported{production:"TiDB-specific statement <WORDS>"}`；非语句起始同名单词仍是标识符 |
| WHERE 谓词的优先级 | 上游靠 bison 声明裁决 | 本片不改优先级声明：`pipes/or` < `andand/and` < `between` < 比较/`is`/`like`/`in` < `not`。实测 `NOT a = 1` = `NOT(a = 1)`（内层 `Expression: BoolPri` 无规则优先级 → `=` 移进），`NOT a AND b` = `(NOT a) AND b`（`%prec not` 归约）；测试断言（`tests/my_where_roundtrip.rs::boolean_precedence`） |
| 比较链 | MySQL 左结合 | `a = b = 1` → `Eq(Eq(a,b),1)`，不报错、不改写 |
| `LIKE … ESCAPE` | 上游要求单字节；空串回退 `\\` | 同左；超过 1 字节 → `ParseError::Syntax`（`ESCAPE must be a single character`）。AST 存 `escape: u8`，缺省反斜杠不输出 ESCAPE |
| `SimpleExpr: SubSelect` | 上游构造 `SubqueryExpr` | 本臂**显式拒绝**（`unsupported: subquery expression`）。若不改，`(` Expression `)` 直译后 `SELECT (SELECT 1)` 会落进骨架默认值得到 `Expr::Empty`（静默桩） |
| 新关键字的标识符代价 | MySQL 里 `ESCAPE` 等是非保留字 | 本片按关键字处理（与既有 `AS/DUAL` 同策略）：`SELECT escape` 语法错误，需反引号。`ORDER/BY/LIMIT/GROUP/HAVING/JOIN/ALL/XOR/ILIKE/REGEXP` 仍未词法化 |

### 6.3 明确未覆盖

- SELECT 子句除首片五形态与 WHERE 表达式外仍未译：DISTINCT/SELECT options
  （显式拒绝）、GROUP/HAVING/ORDER/LIMIT/JOIN/子查询/WINDOW/UNION，以及
  DML/DDL/utility；
- 表达式族只覆盖**比较 / AND / OR / NOT / 括号 / IS [NOT] NULL /
  [NOT] IN (list) / [NOT] BETWEEN / [NOT] LIKE [ESCAPE]**；算术/位运算、
  一元 `! ~ - +`、函数、CAST/CASE/JSON/变量/参数、`IS TRUE|FALSE`、
  `<=>` 以外的 MySQL 特有谓词（REGEXP/ILIKE/MEMBER OF）仍显式拒绝或先报
  语法错误；
- `_charset` 引导符、hex/bit、参数 `?`、用户变量、ODBC 转义；
- 1,776 个动作桩对应的产生式（含 `ColumnName` 本身：路径走 `SimpleIdent`，
  不经 `ColumnName`）。

## 7. 词法偏差（`src/dialect/my/lexer.rs`）

| 项 | TiDB/MySQL | 本片 | 影响 |
|---|---|---|---|
| 关键字集 | 数百个保留/非保留字 | `SELECT/FROM/WHERE/AS/TRUE/FALSE/NULL/DUAL` + WHERE 片 `AND/OR/NOT/DISTINCT/IS/LIKE/IN/BETWEEN/ESCAPE` | 其余（`ALL/JOIN/GROUP/ORDER/LIMIT/HAVING/XOR/ILIKE/REGEXP/…`）按标识符处理，相关子句常先得语法错误而非 Unsupported；`ESCAPE` 在 MySQL 是非保留字，本片按关键字处理（见 §6.2） |
| 标识符大小写 | 保留原样；比较规则依对象而定 | 保留原样（不做折叠）；关键字 ASCII 大小写不敏感 | 表名/列名 AST 保留输入拼写；`unparse` 只在关键字/特殊字符时加反引号 |
| 反引号标识符 | 支持 `` ` `` 加倍；可含任意字符 | 仅做 `` `` `` 加倍还原，不处理反斜杠转义 | 反斜杠在反引号内按普通字符保留 |
| 双引号 | 默认 sql_mode 下 = 字符串；ANSI_QUOTES 下 = 标识符 | 一律字符串 | 无 `ANSI_QUOTES` 模式 |
| 数字 | 十进制/hex/bit；uint64 范围 | 十进制 int(i64)/decLit/floatLit；hex/bit 显式 Unsupported；i64 溢出报错 | `0x1f`/`0b101` 不会静默拆词 |
| `.5` / `1.5` / `1e3` | 分别 decimal/float | 已覆盖：`.` 后必须数字才进小数；指数需至少一位数字 | `1.` 目前按整数 `1` + `.`（语法错误） |
| 比较/谓词运算符 | `= != <> < <= > >= <=>` | 最长匹配：`<=>`>`<=`/`<>`>`<`；`>=`>`>`；`!=`；单字符 `<` `>` 用 ASCII token 码，其余用具名 token（`eq/neq/neqSynonym/le/ge/nulleq`） | 单独 `!` 仍是词法错误（`unexpected character "!"`），`! expr` 未译 |
| 算术运算符 | `+ - * / % DIV MOD \| & ^ << >>` | 仅 `*` 已词法化（`Field: '*'` 需要）；`+ - / %` 等未加 | 算术表达式先得语法错误；`*` 会到达 `BitExpr` 的显式拒绝臂 |
| 字符串转义 | `\0 \' \" \b \n \r \t \Z \\ \% \_`；未知 `\x` 丢弃反斜杠 | 同左；同引号加倍 | `\%`/`\_` 保留反斜杠（LIKE 语义） |
| 注释 | `-- `（需空白）、`#`、`/* */`、`/*! */` 可执行 | 前三种按注释跳过；`/*! */` 也按普通注释 | 版本注释不执行 |
| 语句起始 TiDB 关键字 | TiDB 专有语句 | 语句起始（含 `;` 后）的单关键字与双词前缀（如 `CREATE PLACEMENT`）显式 Unsupported；其他位置为标识符 | 不误伤 `SELECT admin` / `CREATE TABLE binding` |
| i64 溢出 | 上游可能为 uint64/decimal | Syntax 错误 | 见 §6.2 |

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
| `ColumnNameExpr` | `[schema.][table.]name` | 关键字/特殊字符加反引号 |
| `BinaryOperationExpr` | `l OP r`（`AND OR = <> < <= > >= <=>`） | 只按 AST 重放，不隐式加括号；`!=` 规范为 `<>`；未产生的 op（`Xor`/`Not`）输出 `/* unsupported: binary op … */` |
| `UnaryOperationExpr` | `NOT v` | 仅 `Op::Not`；其他 op 输出占位注释 |
| `ParenthesesExpr` | `(e)` | 括号是 AST 节点，逐层输出 |
| `IsNullExpr` | `e IS [NOT] NULL` | |
| `PatternInExpr` | `e [NOT] IN (a, b)` | 空列表（不会由解析产生）渲染 `IN ()` |
| `BetweenExpr` | `e [NOT] BETWEEN a AND b` | |
| `PatternLikeOrIlikeExpr` | `e [NOT] LIKE p [ESCAPE 'c']` | 缺省 escape `\\` 省略 ESCAPE；非缺省按单字符输出；`is_like=false`（不可由解析产生）输出占位注释 |
| `SelectStmt.where_clause` | `… WHERE <expr>` | 位于 FROM 之后 |
| `SelectStmt.from` | `FROM …` | |
| `Join` | `t1, t2` | 左结合展平；`CrossJoin` |
| `TableSource` | `table [AS alias]` | |
| `TableName` | `[schema.]name` | |
| 子集外节点 | `/* unsupported: … */` | 不静默输出错误 SQL |

`parse -> unparse -> parse` 的 AST（含 `offset` 字节位置）同构要求输入为
canonical 形式（＝ unparse 输出）。带尾分号、双引号字符串、相邻字符串拼接
等非 canonical 输入只保证值/结构等价，`offset` 可能随空白/引号长度变化。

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

# 5) 账本核对
grep -c "TODO(adapt)" src/dialect/my/parser_gen.rs   # 1,776
sha256sum src/dialect/my/parser_gen.rs               # §2 的 hash
```

2026-12-12 实测（WHERE 片后）：`my_lexer` 11 例、`my_select_roundtrip` 8 例、
`my_where_roundtrip` 13 例；`dendro-parse` 全量 143 例（含既有 PG/SQLite）
全绿。

## 10. 下一片建议与阻塞

本片已完成原清单的第 1、2 项（关键字表扩展 + WHERE 比较/逻辑最小族）。
剩余建议按优先级：

1. **DISTINCT / SELECT options**：`DistinctOpt` + `SelectStmtOptsList`
   （`SELECT DISTINCT` 现为显式拒绝；`ALL` 仍未词法化）。
2. **ORDER BY / LIMIT**：`OrderByClause`/`LimitClause` 的 AST 与位置；
   需补 `ORDER/BY/LIMIT` 关键字与 `Limit` 结构。
3. **算术/一元表达式**：`BitExpr '+'/'-'/'*'/'/'` 与 `SimpleExpr` 的
   `-/+ / ! / ~`（Lexer 需补 `+ - / %` 与 `!` 单目；注意 `--` 注释）。
4. **JOIN**：`JoinTable`/`JoinType`/ON/USING 的 AST 与拒绝边界。
5. **`IS TRUE/FALSE`**：`IsTruthExpr`；`IS UNKNOWN` 需 `UNKNOWN` 关键字。
6. **类型化字面量 / 参数 / 变量**：`Literal` 其余臂与 `SimpleExpr` 的变量族。
7. 生成 MySQL 侧 `rules_gen.rs`（`R_*` + `RULE_TEXT`）以对齐 PG 的账本检索方式
   （当前只有 `yyn` + 生成注释）。
