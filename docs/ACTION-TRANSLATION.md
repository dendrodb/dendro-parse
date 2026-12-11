# PG 动作直译账本（PP10b）

> 范围：`grammar/pg/adapted/gram_adapt.y` → fork bison `-L rust` →
> `src/dialect/pg/parser_gen.rs` 的 **C 动作 → Rust 动作** 逐条直译。
> 上游锁定 PG `REL_16_16`（见 `grammar/upstreams.tsv`）。
> 账本更新时间：2026-12-12。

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
  上游 union 成员名一致（`node` / `list` / `target` / `ival` / …）。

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
- 输出对同一输入**逐字节可复现**（本账本更新时连续两次生成的 sha256 相同）。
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

## 4. 首片：`SELECT <integer-literal>`

入口：`dendro_parse::pg::parse(&str) -> Result<pg::ast::ParseTree, ParseError>`
（`src/dialect/pg/bison_glue.rs`）。AST 定义：`src/dialect/pg/ast.rs`。
golden：`tests/pg_ast_select.rs`。

首片断言：`SELECT 1` → 1 条 `RawStmt`（`stmt_location=0`，无分号 `stmt_len=0`）→
`SelectStmt.target_list` 1 个 `ResTarget`（`location=7`）→ `AConst { ival: 1,
location: 7 }`；`SELECT 1;` 的 `stmt_len=8`；负例 `SELEC 1` 返回
`syntax error`，span = `[0,5)` / `1:1-1:6`。

## 5. 覆盖账本（2026-12-12 首片）

生成器统计：上游规则 3,285 条（含 `$accept`）；生成动作臂 **2,177** 个；
其中 **16 条已直译**，**2,161 条仍是 `TODO(adapt)` 桩**。
（另有 1,107 条规则上游无动作，走 bison 默认 `$$ = $1`，无需翻译。）

### 5.1 已翻译（16 条）

编号写法：`用户号 / yyn`（`R_*` 常量值 / 生成臂号）。

| 用户号/yyn | 常量 | 产生式 | 翻译要点 |
|---|---|---|---|
| 1 / 2 | `R_parse_toplevel_1` | `parse_toplevel: stmtmulti` | `out.stmts = $1` |
| 7 / 8 | `R_stmtmulti_1` | `stmtmulti: stmtmulti ';' toplevel_stmt` | `updateRawStmtEnd`（`stmt_len = @2 - stmt_location`）+ 非空语句追加（`@2+1` 起点） |
| 8 / 9 | `R_stmtmulti_2` | `stmtmulti: toplevel_stmt` | 空语句丢弃，否则 `list_make1(makeRawStmt($1,0))` |
| 135 / 136 | `R_stmt_125` | `stmt: %empty` | `$$ = Node::Empty`（上游 `NULL`） |
| 1668 / 1669 | `R_select_no_parens_1` | `select_no_parens: simple_select` | `$$ = $1` |
| 1676 / 1677 | `R_select_clause_1` | `select_clause: simple_select` | `$$ = $1` |
| 1678 / 1679 | `R_simple_select_1` | `simple_select: SELECT opt_all_clause opt_target_list into_clause from_clause where_clause group_clause having_clause window_clause` | 构造 `SelectStmt`，填 `target_list = $3` |
| 1958 / 1959 | `R_a_expr_1` | `a_expr: c_expr` | `$$ = $1` |
| 2048 / 2049 | `R_c_expr_2` | `c_expr: AexprConst` | `$$ = $1` |
| 2315 / 2316 | `R_opt_target_list_1` | `opt_target_list: target_list` | `$$ = $1` |
| 2316 / 2317 | `R_opt_target_list_2` | `opt_target_list: %empty` | `$$ = Vec::new()`（上游 `NIL`） |
| 2317 / 2318 | `R_target_list_1` | `target_list: target_el` | `list_make1` |
| 2318 / 2319 | `R_target_list_2` | `target_list: target_list ',' target_el` | `lappend` |
| 2321 / 2322 | `R_target_el_3` | `target_el: a_expr` | 构造 `ResTarget { name: None, val, location: @1 }` |
| 2334 / 2335 | `R_AexprConst_1` | `AexprConst: Iconst` | `makeIntConst($1, @1)` → `A_Const { ival, location }` |
| 2347 / 2348 | `R_Iconst_1` | `Iconst: ICONST` | `$$ = $1`（`%token <ival>`，接胶写入 `lval.ival`） |

### 5.2 归约路径上未翻译、但默认值恰好等价（**不计入已翻译**）

| 用户号/yyn | 产生式 | 上游动作 | 首片行为 |
|---|---|---|---|
| 9 / 10 | `toplevel_stmt: stmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 125 / 126 | `stmt: SelectStmt` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1664 / 1665 | `SelectStmt: select_no_parens` | 无动作 | bison 默认 `$$ = $1`（上游同） |
| 1721 / 1722 | `opt_all_clause: %empty` | 无动作 | 默认 `Default::default()`（未被读取） |
| 1703 / 1704 | `into_clause: %empty` | `$$ = NULL` | 未译桩 → `Default` = `Node::Empty`（未被读取） |
| 1788 / 1789 | `from_clause: %empty` | `$$ = NIL` | 未译桩 → `Vec::new()`（未被读取） |
| 1851 / 1852 | `where_clause: %empty` | `$$ = NULL` | 未译桩 → `Node::Empty`（未被读取） |
| 1758 / 1759 | `group_clause: %empty` | 构造 `GroupClause{NIL,false}` | 未译桩 → `Default`（`$7` 未被读取） |
| 1771 / 1772 | `having_clause: %empty` | `$$ = NULL` | 未译桩 → `Node::Empty`（未被读取） |
| 2157 / 2158 | `window_clause: %empty` | `$$ = NIL` | 未译桩 → `Vec::new()`（未被读取） |

> 这张表是**风险清单**：一旦后续动作开始读取这些字段（如 `simple_select` 填
> `from_clause`），必须先翻译对应空规则，否则会静默拿到默认值。

### 5.3 明确未覆盖

- 其余 2,161 个动作臂未翻译（DML/DDL/utility/表达式运算符族等）。
- 非整数常量（`FCONST`/`Sconst`/`BCONST`/`XCONST`/`TRUE/FALSE/NULL`）规则未译：
  `SELECT 'x'`、`SELECT 1.5` 目前**能通过语法**，但 `AexprConst` 值为
  `Node::Empty`——这是 v0 桩的已知语义缺口，**不得当作已支持**。
- `target_el` 的别名（`AS ColLabel` / `BareColLabel`）、`*`、`DISTINCT`、
  `FROM`/`WHERE`/`GROUP`/`HAVING`/`WINDOW`、集合运算均未译。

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
```
