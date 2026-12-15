# PG regress 抽样缺口审计（55 条逐条分类）

> **2026-12-15 机制升级后终态**：分类器改用 SQLSTATE/LOCATION 精确二分
> （`scripts/regress-sample.sh`：syntax-error = raw parser/lexer 阶段拒绝，
> LOCATION ∈ {scan.l, gram.y, parser.c}、非 plpgsql_yyerror，不论
> SQLSTATE；其余 42601 归 analyze-error；其他 ERROR 归 exec-error）。
> 对齐测试新增**双拒绝通过 + 错误消息对齐**：PG 核心消息（剥
> ` at or near …`/` at character N`/` near …`）须被本仓 message 包含。
> **结果：下列 55 条全部为"PG raw 拒绝 + 本仓拒绝"双拒绝通过项——
> 消息对齐 exact 55/55、mismatch 0；本仓缺口 0；硬错位 0。**
> （旧口径把它们记作"缺口"仅因文本正则漏判词法/动作错误消息。）
> 原逐条分类表保留如下（历史口径参考）；片 35 修复了唯一一条真语法缺口
> （#3 `$1` ParamRef——不在下表 55 条中）。
>
> 生成：2026-12-15（片 35 后）。样本：`tests/corpus/pg_regress_sample.json`（PG 16.11 服务器分类，2,516 条；9 个 regress 文件）。
> 旧判定口径：`tests/regress_align.rs`——**本仓接受 ⇒ PG 语法必须接受**（硬错位门禁）；缺口 = 本仓拒绝且 PG 分类非 syntax-error（含 exec-error 与 ok）。

## 总览

| 类别 | 条数 | 性质 |
|---|---|---|
| A1 · psql 客户端变量语法 | 30 | 非 SQL（psql 变量）· 服务器同拒 |
| A2 · COPY FROM stdin 数据行残留 | 1 | 非 SQL（COPY 数据行）· 服务器同拒 |
| B1 · `U&'…'` 非法 Unicode 转义负例 | 13 | 双方拒绝的故意非法负例（词法错误文案一致） |
| B2 · `E'…'` 非法转义负例 | 8 | 双方拒绝的故意非法负例（词法错误文案一致） |
| B4 · 故意非法语法负例 | 3 | 双方拒绝的故意非法负例（语法拒绝） |
| **真语法缺口** | **0** | 片 35 修复 #3 后清零 |
| **合计** | **55** | |

分类说明：

- **A1/A2（31 条）** 是 psql/regress 脚本文本残留，本就不是 SQL 语句——服务器收到同样文本也报 `syntax error at or near ":"` / `"1"`。
- **B1/B2/B4（24 条）** 是 strings.sql 里**故意非法**的负例：PG 与我们都拒绝，且我们的错误文案与 span 对齐 PG（`invalid Unicode escape` / `invalid Unicode surrogate pair` / `invalid Unicode escape value` / `UESCAPE must be followed by a simple string literal` / `invalid Unicode escape character`）。它们落入"缺口"只因分类口径：PG 的这类消息不含 `at character N` 形式（`syntax error at character` 才判 syntax-error），于是被归入 exec-error 层。

## A1 · psql 客户端变量语法（非 SQL；服务器同样报 `syntax error at ":"`）（30 条）

| # | 文件 | SQL | PG 服务器消息 |
|---|---|---|---|
| 1 | arrays | `COPY array_op_test FROM :'filename';` | ERROR:  syntax error at or near ":" |
| 28 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 29 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 30 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 31 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 32 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 33 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 34 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 35 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 36 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 37 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 38 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 39 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 40 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 41 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 42 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 43 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 44 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 45 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 46 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 47 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 48 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 49 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 50 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 51 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 52 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 53 | update | `:init_range_parted;` | ERROR:  syntax error at or near ":" |
| 54 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 55 | update | `:show_data;` | ERROR:  syntax error at or near ":" |
| 56 | update | `:show_data;` | ERROR:  syntax error at or near ":" |

## A2 · COPY FROM stdin 数据行残留（非 SQL；服务器同样报语法错误）（1 条）

| # | 文件 | SQL | PG 服务器消息 |
|---|---|---|---|
| 2 | insert | `1	baz 2	qux select tableoid::regclass, * from donothingbrtrig_test;` | ERROR:  syntax error at or near "1" |

## B1 · `U&'…'` 非法 Unicode 转义负例（故意非法测试；双方词法拒绝、文案一致）（13 条）

| # | 文件 | SQL | PG 服务器消息 |
|---|---|---|---|
| 5 | strings | `SELECT U&'wrong: \061';` | ERROR:  invalid Unicode escape |
| 6 | strings | `SELECT U&'wrong: \+0061';` | ERROR:  invalid Unicode escape |
| 7 | strings | `SELECT U&'wrong: +0061' UESCAPE +;` | ERROR:  UESCAPE must be followed by a simple string literal at or near "+" |
| 8 | strings | `SELECT U&'wrong: +0061' UESCAPE '+';` | ERROR:  invalid Unicode escape character at or near "'+'" |
| 9 | strings | `SELECT U&'wrong: \db99';` | ERROR:  invalid Unicode surrogate pair |
| 10 | strings | `SELECT U&'wrong: \db99xy';` | ERROR:  invalid Unicode surrogate pair |
| 11 | strings | `SELECT U&'wrong: \db99\\';` | ERROR:  invalid Unicode surrogate pair |
| 12 | strings | `SELECT U&'wrong: \db99\0061';` | ERROR:  invalid Unicode surrogate pair |
| 13 | strings | `SELECT U&'wrong: \+00db99\+000061';` | ERROR:  invalid Unicode surrogate pair |
| 14 | strings | `SELECT U&'wrong: \+2FFFFF';` | ERROR:  invalid Unicode escape value |
| 23 | strings | `SELECT U&'wrong: \061';` | ERROR:  invalid Unicode escape |
| 24 | strings | `SELECT U&'wrong: \+0061';` | ERROR:  invalid Unicode escape |
| 25 | strings | `SELECT U&'wrong: +0061' UESCAPE '+';` | ERROR:  invalid Unicode escape character at or near "'+'" |

## B2 · `E'…'` 非法转义负例（故意非法测试；双方词法拒绝、文案一致）（8 条）

| # | 文件 | SQL | PG 服务器消息 |
|---|---|---|---|
| 15 | strings | `SELECT E'wrong: \u061';` | ERROR:  invalid Unicode escape |
| 16 | strings | `SELECT E'wrong: \U0061';` | ERROR:  invalid Unicode escape |
| 17 | strings | `SELECT E'wrong: \udb99';` | ERROR:  invalid Unicode surrogate pair at or near "'" |
| 18 | strings | `SELECT E'wrong: \udb99xy';` | ERROR:  invalid Unicode surrogate pair at or near "x" |
| 19 | strings | `SELECT E'wrong: \udb99\\';` | ERROR:  invalid Unicode surrogate pair at or near "\" |
| 20 | strings | `SELECT E'wrong: \udb99\u0061';` | ERROR:  invalid Unicode surrogate pair at or near "\u0061" |
| 21 | strings | `SELECT E'wrong: \U0000db99\U00000061';` | ERROR:  invalid Unicode surrogate pair at or near "\U00000061" |
| 22 | strings | `SELECT E'wrong: \U002FFFFF';` | ERROR:  invalid Unicode escape value at or near "\U002FFFFF" |

## B4 · 故意非法语法负例（字符串续行/反斜杠边界测试；双方语法拒绝）（3 条）

| # | 文件 | SQL | PG 服务器消息 |
|---|---|---|---|
| 4 | strings | `SELECT 'first line' ' - next line' /* this comment is not allowed here */ ' - third line' 	AS "Illegal comment…` | ERROR:  syntax error at or near "' - third line'" |
| 26 | strings | `select 'a\\bcd' as f1, 'a\\b\'cd' as f2, 'a\\b\'''cd' as f3, 'abcd\\'   as f4, 'ab\\\'cd' as f5, '\\\\' as f6;` | ERROR:  syntax error at or near "' as f2, '" |
| 27 | strings | `select 'a\\bcd' as f1, 'a\\b\'cd' as f2, 'a\\b\'''cd' as f3, 'abcd\\'   as f4, 'ab\\\'cd' as f5, '\\\\' as f6;` | ERROR:  syntax error at or near "' as f2, '" |
