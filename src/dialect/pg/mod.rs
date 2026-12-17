//! PG 方言（P1）：scan.l 词法移植 + gram.y 动作直译 pgAST。

pub mod ast;
// 第二十片动作辅助：动作臂内联构造挪出 `yyparse` 帧的栈外实现（见模块文档）。
pub mod actions;
#[allow(non_upper_case_globals)]
pub mod keywords_gen;
pub mod lexer;
// 接胶层：lexer.rs（scan.l 移植）<-> parser_gen（YyLexer 协议）。
pub mod bison_glue;
// P1 换装：fork bison（coreseekdev/bison feat/lalr1-rust）-L rust 直出的
// 解析器（grammar/pg/adapted/gram_adapt.y -> scripts/adapt-for-rust-bison.py）。
// 动作按规则族手译（PP10b）；未译规则是空动作（默认 $$ = $1），不是出错。
#[allow(dead_code)]
// bison -L rust 直出，禁止手改；生成码不追求 clippy 洁净。
#[allow(clippy::all)]
pub mod parser_gen;
#[allow(non_upper_case_globals)]
pub mod rules_gen;
#[allow(non_upper_case_globals)]
pub mod tables_gen;
// 已支持 AST 子集的 canonical SQL 重建（parse -> unparse -> parse 同构）。
pub mod unparse;

pub use ast::ParseTree;
pub use bison_glue::parse;
pub use unparse::unparse;
