//! MySQL 方言（TiDB parser.y 对齐基线）。
//!
//! 语法源：grammar/mysql-tidb/adapted/parser_adapt.y
//! （上游 pristine = grammar/mysql-tidb/parser.y @ v8.5.0，
//!  经 scripts/adapt-for-rust-bison.py 机械适配；
//!  fork bison -L rust 直出本模块 parser_gen.rs）。
//!
//! 方言基线：MySQL 兼容 = TiDB 所实现子集；TiDB 专有特性（ADMIN/SPLIT/
//! PLACEMENT/FLASHBACK 等非 MySQL 语法）不支持——词法器在语句起始位置对其
//! 首关键字显式报 [`crate::error::ParseError::Unsupported`]（见 `lexer.rs`），
//! 不静默当普通标识符。
//!
//! P2 状态（2026-12-12，十三篇）：词法（标识符/数字/字符串/关键字 +
//! WHERE 片比较运算符 + JOIN 片连接关键字 + GROUP/HAVING/聚合函数名 +
//! 集合运算 `UNION/INTERSECT/EXCEPT/TABLE/VALUES/ROW` + DML
//! `INSERT/INTO/UPDATE/SET/DELETE/REPLACE/DUPLICATE/KEY/IGNORE/DEFAULT/
//! PARTITION` + 算术/一元/普通函数片 `+ - * / % ! ~ CASE WHEN THEN ELSE END
//! CAST CONVERT CHAR SIGNED UNSIGNED DATE TIME DATETIME TIMESTAMP ARRAY
//! COALESCE FILTER` + DDL 片 `CREATE/TABLE/INDEX/DROP/ALTER/ADD/COLUMN/
//! VIEW/IF/EXISTS/PRIMARY/UNIQUE/ENGINE` 与类型/约束关键字等）+
//! `SELECT` 五形态（`SELECT 1` / `SELECT 'x'` / `SELECT col` /
//! `SELECT col FROM t` / `SELECT * FROM t`）+
//! WHERE 表达式（比较 / AND-OR-NOT / 括号 / IS NULL / IN / BETWEEN / LIKE）+
//! 算术与一元（`+ - * / %`、一元 `+ - ~ !`）+ 普通函数调用（`f()`/`f(a)`/
//! `f(a, b, …)`）+ 关键字函数（`COALESCE`/`LEFT`/`RIGHT`/`MOD`）+
//! 窗口（`OVER`/命名 `WINDOW`/帧/具名窗口函数；普通函数 FILTER 显式拒绝）+
//! 聚合 `DISTINCT`/`ALL` 与 adapt 扩展 `FILTER` + `IS [NOT] TRUE/FALSE/
//! UNKNOWN` + CASE/CAST
//! （简单/搜索 `CASE`、`CAST(expr AS type)`、`CONVERT(expr, type)`、
//! 类型化字面量 `DATE '…'`/`TIME '…'`/`TIMESTAMP '…'`；未译目标类型与
//! `ARRAY`/`CHAR … CHARACTER SET` 显式拒绝）+
//! `DISTINCT/ALL … GROUP BY … HAVING … ORDER BY … LIMIT … OFFSET …` +
//! 聚合函数（`COUNT(*)`/`COUNT(expr)`/`SUM`/`MIN`/`MAX`/`AVG`，含 `DISTINCT`/`OVER`/`FILTER`）+ JOIN
//! （`[INNER|CROSS] JOIN … ON` / `LEFT|RIGHT [OUTER] JOIN … ON` / 链式/逗号
//! 连接 / 表别名）+ 集合运算（`UNION [ALL|DISTINCT]` / `INTERSECT` /
//! `EXCEPT`、括号操作数与顶层 `(SELECT …)`）+ 查询组合（`WITH [RECURSIVE]`
//! /CTE（SELECT/UPDATE/DELETE 与 `INSERT … WITH … SELECT`；递归仅结构性）、
//! FROM 派生表、标量/`IN`/`[NOT] EXISTS`/`ANY|SOME|ALL` 子查询）+ DML
//! （`INSERT INTO … VALUES`（多行）/`INSERT … SELECT`、
//! 单表 `UPDATE … SET … [WHERE]`、单表 `DELETE FROM … [WHERE]`；
//! `REPLACE`/`ON DUPLICATE KEY UPDATE`/`IGNORE`/优先级/`PARTITION`/多表/
//! `ORDER BY`/`LIMIT` 显式拒绝）+ DDL（`CREATE TABLE` 类型矩阵
//! （TINYINT/SMALLINT/MEDIUMINT/INT/INTEGER/BIGINT（+UNSIGNED/ZEROFILL/
//! 显示宽度）/DECIMAL/NUMERIC/FLOAT/DOUBLE/REAL/CHAR/VARCHAR/TEXT/BLOB 族/
//! BINARY/VARBINARY/DATE/DATETIME/TIMESTAMP/TIME/BOOL）、可空/默认值/
//! PK/UNIQUE/复合键/`ENGINE`/`AUTO_INCREMENT`、列与表 `CHECK`（命名 +
//! `[NOT] ENFORCED`）、CTAS（`CREATE TABLE … [AS] SELECT`）、
//! `CREATE [UNIQUE] INDEX`、`DROP TABLE|VIEW`、`ALTER TABLE ADD|DROP
//! [COLUMN]` 与 `ADD PRIMARY KEY|UNIQUE|KEY|CHECK`、
//! `CREATE [OR REPLACE] VIEW … AS SELECT`；`LIKE` 变体、`TEMPORARY`、
//! 分区、字符集/`CHAR BINARY`、生成列、`FOREIGN KEY`、函数索引、视图
//! `ALGORITHM/DEFINER/SQL SECURITY/CHECK OPTION` 与高级 `ALTER` 显式拒绝；
//! ENUM/SET/JSON/BIT/YEAR/VECTOR 异种类型显式拒绝）的动作直译 +
//! canonical unparse；其余到达路径显式拒绝。
//! 账本：[`docs/ACTION-TRANSLATION-MYSQL.md`]。

pub mod ast;
// 接胶层：lexer.rs（TiDB lexer.go 最小移植）<-> parser_gen（YyLexer 协议）。
pub mod bison_glue;
#[allow(non_upper_case_globals)]
pub mod lexer;
// fork bison（coreseekdev/bison feat/lalr1-rust）-L rust 直出解析器。
// 动作按规则族手译（P2 首片/WHERE/ORDER-LIMIT/JOIN/GROUP-AGG/集合运算/DML/
// 查询组合片）；未译规则是空动作（默认 $$ = $1），但到达路径上的未译族已在
// 动作里显式拒绝（`yyerror` + `YYERROR`）。
// bison -L rust 直出，禁止手改；生成码不追求 clippy 洁净。
#[allow(clippy::all)]
#[allow(dead_code)]
pub mod parser_gen;
pub mod rules_gen;
// 已支持 AST 子集的 canonical SQL 重建（parse -> unparse -> parse 同构）。
pub mod unparse;

pub use ast::ParseTree;
pub use bison_glue::parse;
pub use unparse::unparse;
