# PG 动作直译账本（PP10b）

> 范围：`grammar/pg/adapted/gram_adapt.y` → fork bison `-L rust` →
> `src/dialect/pg/parser_gen.rs` 的 **C 动作 → Rust 动作** 逐条直译。
> 上游锁定 PG `REL_16_16`（见 `grammar/upstreams.tsv`）。
> 账本更新时间：2026-12-12（第三片：`SELECT *` + 基础 FROM/WHERE + 显式拒绝）。

## 1. 机制：C 动作如何映射到生成桩

### 1.1 三份文件的编号关系

| 载体 | 内容 | 编号 |
|---|---|---|
| `src/dialect/pg/rules_gen.rs` | `RULE_TEXT` / `RULE_C_ACTION` 数组；`R_*` 常量 | 数组下标 `i` = 用户规则号 `i+1`；`R_*` 常量值 = 用户规则号 |
| `src/dialect/pg/parser_gen.rs` | `match yyrule` 的动作臂 | **bison 内部规则号**（`yyn`）= 用户规则号 + 1（规则 1 是 `$accept`） |
| `grammar/pg/adapted/gram_adapt.y` | 动作正文（唯一手写源） | 规则顺序与上游 `gram.y` 一致；行号见生成注释 |

即：`RULE_C_ACTION[i]` 是 `parser_gen.rs` 中 `match yyrule` 的 `i + 2` 臂的上游 C 原文；
常量 `R_x`（值 `v`）对应同一个臂 `v + 1`。例：

- `RULE_C_ACTION[0]` / `R_parse_toplevel_1 = 1` → 生成臂 `2 => { // parse_toplevel: stmtmulti }`；
- `R_Iconst_1 = 2347` → 生成臂 `2348 => { // Iconst: ICONST }`。

**检索建议**：先 `grep 'R_<lhs>_' src/dialect/pg/rules_gen.rs` 拿常量值，再到
`parser_gen.rs` 搜 `=> { // <lhs>:` 定位动作臂，最后按注释里的 `gram_adapt.y:<行>`
回到语法文件改动作。

### 1.2 生成桩长什么样

未翻译的动作在 `gram_adapt.y` 里是：

```yacc
			| a_expr AS ColLabel
				{

// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
```

bison 原样复制动作文本（`$n`/`@n` 由 skeleton 宏展开），生成：

```rust
                2320 => { // target_el: a_expr AS ColLabel
                        {
// C: 					$$ = makeNode(ResTarget);
// C: 					$$->name = $3;
// C: 					$$->indirection = NIL;
// C: 					$$->val = (Node *) $1;
// C: 					$$->location = @1;
  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
                }
```

注意：**“桩”不是报错**。骨架在动作前执行默认 `yyval = yyframe[0].clone()`
（空规则取 `Default::default()`），所以未翻译动作 = bison 默认 `$$ = $1`。
对 `$$ = NULL` / `$$ = NIL` / `$$ = $1` 这类动作，默认值可能恰好等价；
对构造节点/改字段的动作则**静默丢语义**。见 §5 的“默认覆盖”说明。

### 1.3 `$n` / `$$` / `@n` 展开（fork skeleton 契约）

- `$n` → `(::std::mem::take(&mut yyframe[n-1])).<union-tag>`：**取值即搬走**，
  同一 `$n` 第二次引用会拿到 `Default`。重复使用必须先 `let v = $n;`。
- `$$` → `(yyval).<union-tag>`（赋值位置）。
- `@n` → `yyflocs[n-1]`（`YyLoc { first, last }`，字节半开区间；`@2.first` 即 C 的 `@2`）。
- `%union` 的 Rust 镜像 = `ast::CoreYySType`（`src/dialect/pg/ast.rs`），字段名必须与
  上游 union 成员名一致（`node` / `list` / `target` / `ival` / `str` / `keyword`）。
- `%type <str>` / `%token <str>` 与 `%type <keyword>` / `%token <keyword>` 是**两个**
  union 成员（上游同为 `char *`）：接胶把词法器 `PgToken.sval` 写入 `str`、
  `PgToken.keyword` 写入 `keyword`。关键字值的口径 = kwlist 规范小写拼写
  （对应上游 `GetScanKeyword(kwnum)`），不是输入原文大小写。
- 关键字类别规则（`unreserved_keyword: ABORT_P | …` 等）上游**没有动作**，
  bison 默认 `$$ = $1`；Rust 骨架默认 `yyval = yyframe[0].clone()`（整 union 克隆），
  因此 `keyword` 载荷会自动穿过这些规则，无需逐条翻译。

### 1.4 解析产物输出通道

上游 C 走 `pg_yyget_extra(yyscanner)->parsetree = $1`；本仓用
`%parse-param {, out: &mut ast::ParseTree }` 等价输出。前导逗号是 fork skeleton
`b4_remove_comma` 的已知缺陷规避（首个 parse-param 前缺逗号），已实测生成
`yyparse(lexer, yyerror, out: &mut ast::ParseTree)`。

## 2. 再生成命令（唯一入口）

在 **crate 根目录**执行（`-o` 的相对路径会写进生成物注释，必须固定）：

```bash
cd /home/nzinfo/src.db/dendro-db/dendro-parse
/usr/local/bison-fork/bin/bison -L rust \
  -o src/dialect/pg/parser_gen.rs \
  grammar/pg/adapted/gram_adapt.y
```

- bison：`/usr/local/bison-fork/bin/bison`（`dendrodb/bison` `feat/lalr1-rust`，
  版本串 `3.8.2.3-7434-dirty`）。
- 输出对同一输入**逐字节可复现**。第三片实测（同一 `-o` 路径连续两次生成
  sha256 相同）：
  `sha256 c211c3f160bc62b36a7ebf3592be06d2ef21566a41e3dc6268982e216b1a0ce4`，
  生成物 `55,802` 行，`grep -c "TODO(adapt)"` = `2,023`。
  （注意：`-o` 路径会写进生成物注释，可复现性比较必须使用同一路径。）
- **不要**对 `gram_adapt.y` 重跑 `scripts/adapt-for-rust-bison.py`：该脚本会把
  非空 Rust 动作重新注释化（脚本头注释已声明“翻译开始后仅手工维护 adapted 文件”）。
- 改动 `parser_gen.rs` 后跑 `cargo test -p dendro-parse` 全量门禁。

## 3. 单条规则翻译流程

1. 按 §1.1 找到规则号与动作臂；把 `rules_gen.rs` 的 `RULE_C_ACTION` 原文作为语义基准。
2. 在 `gram_adapt.y` 对应动作里**保留 `// C:` 原文行**，在其后写 Rust：
   - 多字段对象先 `let mut n = ast::X::default();` 再逐字段赋值（对应 `makeNode`）；
   - `List *` → `Vec<Node>`（`list_make1` → `vec![...]`，`lappend` → `push`）；
   - `NULL` → `Node::Empty`；`NIL` → `Vec::new()`；
   - 指针字段用 `Box<Node>`（对应 `Node *`），避免递归类型无限大小；
   - 位置 `@n` 用 `yyflocs` 的字节区间，转 `i32` 写入 `location`。
3. 若动作引用了新 union 标签，在 `ast::CoreYySType` 补同名字段。
4. 重生成（§2）→ 加/改 golden → 全量测试。
5. 在本文 §5 账本登记；每批一个原子提交。

## 4. 切片一：`SELECT <integer-literal>`

入口：`dendro_parse::pg::parse(&str) -> Result<pg::ast::ParseTree, ParseError>`
（`src/dialect/pg/bison_glue.rs`）。AST 定义：`src/dialect/pg/ast.rs`。
golden：`tests/pg_ast_select.rs`。

首片断言：`SELECT 1` → 1 条 `RawStmt`（`stmt_location=0`，无分号 `stmt_len=0`）→
`SelectStmt.target_list` 1 个 `ResTarget`（`location=7`）→ `AConst { ival: 1,
location: 7 }`；`SELECT 1;` 的 `stmt_len=8`；负例 `SELEC 1` 返回
`syntax error`，span = `[0,5)` / `1:1-1:6`。

## 4.1 切片二：非整数常量 + 列引用 + 别名 + unparse

golden：`tests/pg_consts_roundtrip.rs`（13 个用例）。

- 常量：`SELECT 'x'` / `SELECT 1.5` / `SELECT TRUE, FALSE, NULL` /
  `SELECT B'1010', X'1f'`。`AConst` 按上游 `A_Const` 建模：
  `ival`（整数）、`fval`（FCONST 原文）、`sval`（SCONST 已解转义）、
  `bool`（TRUE/FALSE）、`bsval`（位串原文，含 `b`/`x` 前缀）、`isnull`、
  `location`。不变量：值字段至多一个为 `Some`。
- 列引用：`SELECT col` / `SELECT schema.col` / `SELECT t.*` →
  `ColumnRef { fields: [Node::String|Node::AStar], location }`。
- 别名：`SELECT 1 AS one`（`ColLabel`）与 `SELECT 1 one`（`BareColLabel`）→
  `ResTarget.name = Some("one")`；关键字别名（如 `AS select`）取值 = kwlist
  规范小写拼写。
- 关键字名：`ColId` 支持 IDENT / unreserved / col_name 关键字，`ColLabel`
  另支持 type_func_name / reserved 关键字（上游同一分类）。
- 负例：`SELECT 'x`（EOF 零宽 span `[9,9)`）、`SELECT 1 AS`（span 指向
  最后一个 token `AS`，`[9,11)`）；`SELECT a[1]` 因下标族未译，由 `columnref`
  动作显式报错 `subscripting is not supported`（span 锚在 `a`，`[7,8)`），
  不产出丢了 `[1]` 的静默列引用。
- unparse：`src/dialect/pg/unparse.rs`，导出
  `dendro_parse::pg::unparse(&ParseTree) -> String`。覆盖上述常数/列引用/别名
  子集：整数/浮点/布尔/NULL 原值、字符串 `''` 转义、位串 `B'…'`/`X'…'`、
  多语句 `; ` 分隔且末句不带分号、别名统一 `AS`。关键字标识符按语法位置
  决定是否加引号（`ColId` 只接受 unreserved/col_name；`ColLabel` 接受全部），
  保证再解析 AST（含字节位置）同构。子集外节点渲染为
  `/* unsupported: <kind> */`，不静默输出错误 SQL。
- 尾分号口径：unparse 不追加尾分号。输入带尾分号时重建后仅 `stmt_len`
  不同（如 `SELECT 1;` 的 8 → 0）；`parse -> unparse -> parse` 的同构测试
  使用 canonical 无尾分号输入（多语句以 `; ` 分隔）。

## 4.2 切片三：`SELECT *` + 基础 FROM/WHERE

golden：`tests/pg_from_where_roundtrip.rs`（16 个用例）。

- `SELECT *`：`target_el: '*'`（用户规则 2322）按上游构造
  `ColumnRef { fields: [A_Star], location: @1 }`，再包成
  `ResTarget { name: None, val, location: @1 }`；`SELECT *, col` 走
  `target_list` 的 `lappend`，两个目标位置分别锚在 `*` / `col`。
- `FROM`：`from_clause`（`FROM from_list` / 空）、`from_list`（逗号列表）、
  `table_ref: relation_expr opt_alias_clause`、`relation_expr`、
  `extended_relation_expr`（`t *` / `ONLY t` / `ONLY (t)`）、`qualified_name`
  （`t` / `schema.t` / `db.schema.t`）、`alias_clause`（`AS ColId` / `ColId`）、
  `opt_alias_clause` 全部直译。`RangeVar` 字段与上游一致：
  `catalogname/schemaname/relname/inh/relpersistence='p'/alias/location`。
  `qualified_name: ColId indirection` 对应 `makeRangeVarFromQualifiedName`：
  1 段 → `schemaname`，2 段 → `catalogname`，超过 2 段报
  `improper qualified name (too many dotted names)`；indirection 非 String
  （下标 / `*`）按上游 `check_qualified_name` 报 `syntax error`。
- `WHERE`：`where_clause`（`WHERE a_expr` / 空）直译；`a_expr` 增加 6 条
  二元比较（`<` `>` `=` `<=` `>=` `<>`）→ `A_Expr { kind: Op,
  name: [String(op)], lexpr, rexpr, location: @2 }`（等价
  `makeSimpleA_Expr(AEXPR_OP, …)`）。`WHERE TRUE` 直接复用 `AexprConst`。
  `c_expr: '(' a_expr ')' opt_indirection` 直译（括号不产生 AST 节点；
  非空 indirection 显式拒绝），`opt_indirection` 两条规则同时直译。
- 显式拒绝（不再静默 `$$ = $1` 默认值）：
  - `table_ref` 其余 9 条：TABLESAMPLE / 函数表 / LATERAL / XMLTABLE /
    FROM 子查询 / JOIN（含括号形式），消息如 `JOIN in FROM is not supported`，
    span 锚在 FROM 项起点；
  - `alias_clause` 的列别名表 2 条（`AS x(a)` / `x(a)`）：
    `column alias list in FROM is not supported`；
  - `a_expr` 未翻译的 60 条运算符/谓词形式（AND/OR/NOT/LIKE/IS/BETWEEN/
    IN/算术等）：`a_expr form is not supported`；
  - `c_expr` 未翻译的 11 条（PARAM/case/func/subquery/ARRAY/row/GROUPING
    等）：`c_expr form is not supported`。
- 负例 span：`SELECT * FROM` → `[9,13)`（最后一个 token FROM）；
  `SELECT * FROM 1` → `[14,15)`；`SELECT * FROM t WHERE` → `[16,21)`
  （WHERE）；`SELECT * FROM t WHERE col =` → `[26,27)`（`=`）。
- unparse：`SELECT … FROM … WHERE …` 按 canonical 空白重建；`RangeVar`
  渲染 `[ONLY ][catalog.][schema.]relname [AS alias]`（`inh=false` 才输出
  `ONLY`），别名统一 `AS`；`A_Expr` 渲染 `l OP r`，嵌套 `A_Expr` 加括号
  （括号原料由 `c_expr` 直译回同一棵子树，无括号节点）。子集外节点仍是
  `/* unsupported: … */`。
- roundtrip 口径同前：测试使用 canonical 输入（unparse 输出与输入逐字节
  一致），因此 `parse -> unparse -> parse` 的 AST（含字节位置）同构。
  带括号的 WHERE 可解析但 unparse 会去掉括号，字节位置随之变化，不属于
  同构用例（与上游“括号不入 AST”一致）。

## 5. 覆盖账本（2026-12-12 第三片）

生成器统计：上游规则 3,285 条（含 `$accept`）；生成动作臂 **2,177** 个；
其中 **72 条已直译**（首片 16 + 第二片 28 + 第三片 28），**82 条为显式拒绝
臂**（未译语义，但 `yyerror` + `YYERROR`，不静默），**2,023 条仍是
`TODO(adapt)` 桩**（72 + 82 + 2,023 = 2,177）。
（另有 1,107 条规则上游无动作，走 bison 默认 `$$ = $1`，无需翻译；
关键字类别规则即属此类。）

### 5.1 已翻译（72 条）

编号写法：`用户号 / yyn`（`R_*` 常量值 / 生成臂号）。

| 用户号/yyn | 常量 | 产生式 | 翻译要点 |
|---|---|---|---|
| 1 / 2 | `R_parse_toplevel_1` | `parse_toplevel: stmtmulti` | `out.stmts = $1` |
| 7 / 8 | `R_stmtmulti_1` | `stmtmulti: stmtmulti ';' toplevel_stmt` | `updateRawStmtEnd`（`stmt_len = @2 - stmt_location`）+ 非空语句追加（`@2+1` 起点） |
| 8 / 9 | `R_stmtmulti_2` | `stmtmulti: toplevel_stmt` | 空语句丢弃，否则 `list_make1(makeRawStmt($1,0))` |
| 135 / 136 | `R_stmt_125` | `stmt: %empty` | `$$ = Node::Empty`（上游 `NULL`） |
| 1668 / 1669 | `R_select_no_parens_1` | `select_no_parens: simple_select` | `$$ = $1` |
| 1676 / 1677 | `R_select_clause_1` | `select_clause: simple_select` | `$$ = $1` |
| 1678 / 1679 | `R_simple_select_1` | `simple_select: SELECT opt_all_clause opt_target_list into_clause from_clause where_clause group_clause having_clause window_clause` | 构造 `SelectStmt`，填 `target_list = $3`、`from_clause = $5`、`where_clause = $6`；`$4/$7/$8/$9` 本片不读取（见 §5.2） |
| 1958 / 1959 | `R_a_expr_1` | `a_expr: c_expr` | `$$ = $1` |
| 2047 / 2048 | `R_c_expr_1` | `c_expr: columnref` | `$$ = $1` |
| 2048 / 2049 | `R_c_expr_2` | `c_expr: AexprConst` | `$$ = $1` |
| 2268 / 2269 | `R_columnref_1` | `columnref: ColId` | `makeColumnRef`（fields = [name]） |
| 2269 / 2270 | `R_columnref_2` | `columnref: ColId indirection` | `makeColumnRef`；String/A_Star 进 fields，`'*'` 之后截断；其余（未译下标族）→ `YYERROR` |
| 2270 / 2271 | `R_indirection_el_1` | `indirection_el: '.' attr_name` | `makeString($2)` → `Node::String` |
| 2271 / 2272 | `R_indirection_el_2` | `indirection_el: '.' '*'` | `makeNode(A_Star)` → `Node::AStar` |
| 2276 / 2277 | `R_indirection_1` | `indirection: indirection_el` | `list_make1` |
| 2277 / 2278 | `R_indirection_2` | `indirection: indirection indirection_el` | `lappend` |
| 2315 / 2316 | `R_opt_target_list_1` | `opt_target_list: target_list` | `$$ = $1` |
| 2316 / 2317 | `R_opt_target_list_2` | `opt_target_list: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 2317 / 2318 | `R_target_list_1` | `target_list: target_el` | `list_make1` |
| 2318 / 2319 | `R_target_list_2` | `target_list: target_list ',' target_el` | `lappend` |
| 2319 / 2320 | `R_target_el_1` | `target_el: a_expr AS ColLabel` | `ResTarget { name: Some($3), val: $1, location: @1 }` |
| 2320 / 2321 | `R_target_el_2` | `target_el: a_expr BareColLabel` | 同上（`name: Some($2)`） |
| 2321 / 2322 | `R_target_el_3` | `target_el: a_expr` | 构造 `ResTarget { name: None, val, location: @1 }` |
| 2330 / 2331 | `R_attr_name_1` | `attr_name: ColLabel` | `$$ = $1`（`str`） |
| 2334 / 2335 | `R_AexprConst_1` | `AexprConst: Iconst` | `makeIntConst($1, @1)` → `A_Const { ival, location }` |
| 2335 / 2336 | `R_AexprConst_2` | `AexprConst: FCONST` | `makeFloatConst` → `fval: Some(原文)` |
| 2336 / 2337 | `R_AexprConst_3` | `AexprConst: Sconst` | `makeStringConst` → `sval: Some(已解转义)` |
| 2337 / 2338 | `R_AexprConst_4` | `AexprConst: BCONST` | `makeBitStringConst` → `bsval: Some("b…")` |
| 2338 / 2339 | `R_AexprConst_5` | `AexprConst: XCONST` | `makeBitStringConst` → `bsval: Some("x…")` |
| 2344 / 2345 | `R_AexprConst_11` | `AexprConst: TRUE_P` | `makeBoolAConst(true)` → `bool: Some(true)` |
| 2345 / 2346 | `R_AexprConst_12` | `AexprConst: FALSE_P` | `makeBoolAConst(false)` → `bool: Some(false)` |
| 2346 / 2347 | `R_AexprConst_13` | `AexprConst: NULL_P` | `makeNullAConst` → `isnull: true` |
| 2347 / 2348 | `R_Iconst_1` | `Iconst: ICONST` | `$$ = $1`（`%token <ival>`，接胶写入 `lval.ival`） |
| 2348 / 2349 | `R_Sconst_1` | `Sconst: SCONST` | `$$ = $1`（`%token <str>`，接胶写入 `lval.str`） |
| 2365 / 2366 | `R_ColId_1` | `ColId: IDENT` | `$$ = $1`（`str`） |
| 2366 / 2367 | `R_ColId_2` | `ColId: unreserved_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2367 / 2368 | `R_ColId_3` | `ColId: col_name_keyword` | 同上 |
| 2375 / 2376 | `R_ColLabel_1` | `ColLabel: IDENT` | `$$ = $1`（`str`） |
| 2376 / 2377 | `R_ColLabel_2` | `ColLabel: unreserved_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2377 / 2378 | `R_ColLabel_3` | `ColLabel: col_name_keyword` | 同上 |
| 2378 / 2379 | `R_ColLabel_4` | `ColLabel: type_func_name_keyword` | 同上 |
| 2379 / 2380 | `R_ColLabel_5` | `ColLabel: reserved_keyword` | 同上 |
| 2380 / 2381 | `R_BareColLabel_1` | `BareColLabel: IDENT` | `$$ = $1`（`str`） |
| 2381 / 2382 | `R_BareColLabel_2` | `BareColLabel: bare_label_keyword` | `$$ = $1`（`keyword` → `str`） |
| 2322 / 2323 | `R_target_el_4` | `target_el: '*'` | `ColumnRef { fields: [A_Star], location: @1 }` → `ResTarget { name: None, val, location: @1 }` |
| 1787 / 1788 | `R_from_clause_1` | `from_clause: FROM from_list` | `$$ = $2` |
| 1788 / 1789 | `R_from_clause_2` | `from_clause: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 1789 / 1790 | `R_from_list_1` | `from_list: table_ref` | `list_make1` |
| 1790 / 1791 | `R_from_list_2` | `from_list: from_list ',' table_ref` | `lappend` |
| 1791 / 1792 | `R_table_ref_1` | `table_ref: relation_expr opt_alias_clause` | `$1->alias = $2` → `Node::RangeVar` |
| 1808 / 1809 | `R_alias_clause_2` | `alias_clause: AS ColId` | `Alias { aliasname: $2, colnames: [] }` |
| 1810 / 1811 | `R_alias_clause_4` | `alias_clause: ColId` | 同上（`$1`） |
| 1811 / 1812 | `R_opt_alias_clause_1` | `opt_alias_clause: alias_clause` | `$$ = $1`（`Some(Alias)`） |
| 1812 / 1813 | `R_opt_alias_clause_2` | `opt_alias_clause: %empty` | `$$ = None`（上游 `NULL`） |
| 1828 / 1829 | `R_relation_expr_1` | `relation_expr: qualified_name` | `RangeVar.inh = true`、`alias = None` |
| 1829 / 1830 | `R_relation_expr_2` | `relation_expr: extended_relation_expr` | `$$ = $1` |
| 1830 / 1831 | `R_extended_relation_expr_1` | `extended_relation_expr: qualified_name '*'` | `inh = true` |
| 1831 / 1832 | `R_extended_relation_expr_2` | `extended_relation_expr: ONLY qualified_name` | `inh = false` |
| 1832 / 1833 | `R_extended_relation_expr_3` | `extended_relation_expr: ONLY '(' qualified_name ')'` | `inh = false` |
| 2325 / 2326 | `R_qualified_name_1` | `qualified_name: ColId` | `makeRangeVar(NULL, $1, @1)`：`relname/$1`、`location/@1`、`relpersistence='p'` |
| 2326 / 2327 | `R_qualified_name_2` | `qualified_name: ColId indirection` | `makeRangeVarFromQualifiedName`：1 段→schema，2 段→catalog；非 String 或 >2 段显式报错 |
| 1850 / 1851 | `R_where_clause_1` | `where_clause: WHERE a_expr` | `$$ = $2` |
| 1851 / 1852 | `R_where_clause_2` | `where_clause: %empty` | `$$ = Node::Empty`（上游 `NULL`） |
| 1970 / 1971 | `R_a_expr_13` | `a_expr: a_expr '<' a_expr` | `A_Expr { kind: Op, name: ["<"], lexpr, rexpr, location: @2 }` |
| 1971 / 1972 | `R_a_expr_14` | `a_expr: a_expr '>' a_expr` | 同上（`">"`） |
| 1972 / 1973 | `R_a_expr_15` | `a_expr: a_expr '=' a_expr` | 同上（`"="`） |
| 1973 / 1974 | `R_a_expr_16` | `a_expr: a_expr LESS_EQUALS a_expr` | 同上（`"<="`） |
| 1974 / 1975 | `R_a_expr_17` | `a_expr: a_expr GREATER_EQUALS a_expr` | 同上（`">="`） |
| 1975 / 1976 | `R_a_expr_18` | `a_expr: a_expr NOT_EQUALS a_expr` | 同上（`"<>"`） |
| 2050 / 2051 | `R_c_expr_4` | `c_expr: '(' a_expr ')' opt_indirection` | 空 indirection → `$$ = $2`；非空显式拒绝 |
| 2278 / 2279 | `R_opt_indirection_1` | `opt_indirection: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 2279 / 2280 | `R_opt_indirection_2` | `opt_indirection: opt_indirection indirection_el` | `lappend` |

### 5.1.1 显式拒绝臂（82 条，不计入已翻译）

| 用户号 / 产生式族 | 条数 | 行为 |
|---|---|---|
| 1792–1800 `table_ref`（TABLESAMPLE / 函数表 / LATERAL / XMLTABLE / FROM 子查询 / JOIN） | 9 | `yyerror` + `YYERROR`，消息 `… in FROM is not supported`，span 锚在 FROM 项起点 |
| 1807、1809 `alias_clause` 列别名表 | 2 | `column alias list in FROM is not supported` |
| `a_expr` 其余 60 条运算符/谓词（AND/OR/NOT/算术/LIKE/IS/BETWEEN/IN/…） | 60 | `a_expr form is not supported`，span 锚在运算符（`@1`） |
| `c_expr` 其余 11 条（PARAM/case/func/subquery/ARRAY/row/GROUPING/…） | 11 | `c_expr form is not supported` |

### 5.2 归约路径上未翻译、但默认值恰好等价（**不计入已翻译**）

| 用户号/yyn | 产生式 | 上游动作 | 当前行为 |
|---|---|---|---|
| 9 / 10 | `toplevel_stmt: stmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 125 / 126 | `stmt: SelectStmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1664 / 1665 | `SelectStmt: select_no_parens` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1721 / 1722 | `opt_all_clause: %empty` | 无动作 | 默认 `Default::default()`（未被读取） |
| 1703 / 1704 | `into_clause: %empty` | `$$ = NULL` | 未译桩 → `Default` = `Node::Empty`（`$4` 未被读取） |
| 1758 / 1759 | `group_clause: %empty` | 构造 `GroupClause{NIL,false}` | 未译桩 → `Default`（`$7` 未被读取） |
| 1771 / 1772 | `having_clause: %empty` | `$$ = NULL` | 未译桩 → `Node::Empty`（`$8` 未被读取） |
| 2157 / 2158 | `window_clause: %empty` | `$$ = NIL` | 未译桩 → `Vec::new()`（`$9` 未被读取） |

> 这张表是**风险清单**：一旦后续动作开始读取这些字段（如翻译
> `GROUP BY` 时读 `$7`），必须先翻译对应空规则，否则会静默拿到默认值。
> 第三片已把 `from_clause` / `where_clause` 的空规则翻译并从本表移除。

#### 5.2.1 未译但已显式拒绝的路径

| 产生式 | 现状 |
|---|---|
| `indirection_el: '[' a_expr ']'` / `'[' opt_slice_bound ':' opt_slice_bound ']'` | 未译（桩 → `Node::Empty`）；`columnref: ColId indirection` 动作检测到非 String/A_Star 元素即以列引用起点 `yyerror("subscripting is not supported")` + `YYERROR()`，`SELECT a[1]` 显式报错（span 锚在 `a`），而不是静默丢下标 |
| `table_ref` 其余 9 条（TABLESAMPLE / 函数表 / LATERAL / XMLTABLE / FROM 子查询 / JOIN） | 动作显式 `yyerror` + `YYERROR`（见 §5.1.1），不再静默丢 FROM 项 |
| `alias_clause` 的列别名表 2 条 | 显式拒绝（`column alias list in FROM is not supported`） |
| `a_expr` 其余 60 条运算符/谓词 | 显式拒绝（`a_expr form is not supported`）；避免 `WHERE a AND b` 之类静默丢谓词 |
| `c_expr` 其余 11 条 | 显式拒绝（`c_expr form is not supported`）；避免函数/子查询/行构造静默变 `Node::Empty` |
| `c_expr: '(' a_expr ')' opt_indirection` 的非空 indirection | 括号本身直译；`(expr)[1]` / `(expr).f` 的 `A_Indirection` 未译 → 显式拒绝 |

#### 5.2.2 关键字载荷通道（非“桩”，无需逐条翻译）

`unreserved_keyword` / `col_name_keyword` / `type_func_name_keyword` /
`reserved_keyword` / `bare_label_keyword` 在上游没有动作（默认 `$$ = $1`）。
本实现的接胶把词法器的 `PgToken.keyword`（kwlist 规范小写拼写）写入
`CoreYySType.keyword`；骨架默认臂整 union 克隆，载荷自动穿过这些规则。
`ColId`/`ColLabel`/`BareColLabel` 的关键字分支再把 `.keyword` 搬到 `.str`。

### 5.3 明确未覆盖

- 其余 2,023 个动作臂未翻译（DML/DDL/utility/表达式运算符族等）。
- 类型化字面量仍为静默桩：`AexprConst: func_name Sconst` /
  `ConstTypename Sconst` / `ConstInterval …`（如 `DATE '2020-01-01'`、
  `INTERVAL '1 day'`）能把语法走通，但 `AexprConst` 值为 `Node::Empty`，
  **不得当作已支持**（下一批优先：要么翻译 `makeStringConstCast` 族，要么显式拒绝）。
- `DISTINCT`（`simple_select` 规则 1679 未译：未译桩默认值会让整条 SELECT
  静默变 `Node::Empty`，本片未拦截）、`GROUP BY`/`HAVING`/`WINDOW`（对应空规则
  仍为桩且 `$7/$8/$9` 未被读取）、集合运算（`UNION` 等）均未译。
- FROM 只支持裸表与别名；JOIN/子查询/函数表/TABLESAMPLE/列别名表均显式拒绝。
- WHERE 只支持单个二元比较或常量；AND/OR/NOT/LIKE/IS/BETWEEN/IN/算术等
  `a_expr` 形式、以及函数/子查询等 `c_expr` 形式均显式拒绝。
- `unparse` 只覆盖 §4.1/§4.2 子集；子集外节点输出 `/* unsupported: … */` 标记。
- 已知词法偏差（本片未改）：双引号标识符走 `downcase_truncate`，而上游只截断
  不折叠（`tests/pg_token_diff.rs` 现按折叠口径断言）。因此 `unparse` 重建的是
  AST 中已折叠的名字；修复词法器需同步更新该 golden。

### 5.4 unparse 覆盖矩阵（`pg::unparse`）

| AST 形态 | 重建 | 备注 |
|---|---|---|
| `RawStmt` / `SelectStmt.target_list` | `SELECT t1, t2` | 多语句 `; ` 分隔，末句无分号 |
| `AConst { ival }` | `123` | 负整数需运算符族（未译） |
| `AConst { fval }` | FCONST 原文 | 保留输入拼写 |
| `AConst { sval }` | `'…'` | 单引号加倍 |
| `AConst { bool }` | `TRUE` / `FALSE` | |
| `AConst { isnull }` | `NULL` | |
| `AConst { bsval }` | `B'…'` / `X'…'` | 按 `b`/`x` 前缀 |
| `ColumnRef { fields }` | `a.b` / `t.*` | 关键字按 `ColId` 白名单决定引号 |
| `ResTarget { val: ColumnRef[A_Star] }` | `*` | `target_el: '*'` |
| `ResTarget { name }` | `expr AS name` | 裸别名 canonical 化为 `AS` |
| `SelectStmt.from_clause` | `FROM t, s.u AS x` | 表项逗号分隔 |
| `RangeVar` | `[ONLY ][catalog.][schema.]relname [AS alias]` | `inh=false` 才输出 `ONLY`；别名用 `ColId` 引号口径 |
| `A_Expr { kind: Op }` | `l OP r` | 嵌套 `A_Expr` 加括号；运算符取自 `name` 的 String 列表 |
| `SelectStmt.where_clause` | `WHERE expr` | `Node::Empty` = 无 WHERE |

## 6. 新增规则的验证清单

```bash
# 1) 重生成（§2）
/usr/local/bison-fork/bin/bison -L rust -o src/dialect/pg/parser_gen.rs \
  grammar/pg/adapted/gram_adapt.y
# 2) 编译（HANDOFF：编译期可 16G；本机 1G 编译会在 rustc 阶段被 SIGABRT）
bash -c 'ulimit -v 16777216; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --no-run'
# 3) 运行（运行期 1G，纪律要求）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse'
# 4) 账本核对：生成物中仍带 TODO 的动作臂数
grep -c "TODO(adapt)" src/dialect/pg/parser_gen.rs
# 5) 第二片 golden（常量/列引用/别名 + parse->unparse->parse 同构）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_consts_roundtrip'
# 6) 第三片 golden（SELECT * / FROM / WHERE + 负例 span + 同构）
bash -c 'ulimit -v 1048576; CARGO_BUILD_JOBS=1 cargo test -p dendro-parse --test pg_from_where_roundtrip'
```
