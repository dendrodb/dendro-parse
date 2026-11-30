//! PG 方言（P1）：scan.l 词法移植 + gram.y 动作直译 pgAST。

#[allow(non_upper_case_globals)]
pub mod keywords_gen;
pub mod lexer;
// 接胶层：lexer.rs（scan.l 移植）<-> parser_gen（YyLexer 协议）。
pub mod bison_glue;
// P1 换装：fork bison（coreseekdev/bison feat/lalr1-rust）-L rust 直出的
// 解析器（grammar/pg/adapted/gram_adapt.y -> scripts/adapt-for-rust-bison.py）。
// v0：表 + 状态机编译入库；动作=Unsupported 桩，按规则族手译渐进替换。
#[allow(dead_code)]
pub mod parser_gen;
#[allow(non_upper_case_globals)]
pub mod rules_gen;
#[allow(non_upper_case_globals)]
pub mod tables_gen;
