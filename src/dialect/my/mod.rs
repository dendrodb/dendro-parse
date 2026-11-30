//! MySQL 方言（TiDB parser.y 对齐基线）。
//!
//! 语法源：grammar/mysql-tidb/adapted/parser_adapt.y
//! （上游 pristine = grammar/mysql-tidb/parser.y @ v8.5.0，
//!  经 scripts/adapt-for-rust-bison.py 机械适配；
//!  fork bison -L rust 直出本模块 parser_gen.rs）。
//!
//! 方言基线：MySQL 兼容 = TiDB 所实现子集；TiDB 专有特性（ADMIN/SPLIT/
//! PLACEMENT/FLASHBACK 等非 MySQL 语法）不支持——token 已在生成物中，
//! 动作=Unsupported 桩，接入时按规则族手译并显式判定支持面。
//!
//! v0 状态：表 + 状态机编译入库；动作全桩；词法器待移植（TiDB
//! lexer.go 语义，Apache-2.0 可详参）。

#[allow(dead_code)]
pub mod parser_gen;
