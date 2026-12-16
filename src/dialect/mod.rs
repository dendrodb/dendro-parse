//! 方言子模块（P0 slt 试点、P1 pg、P2 my、DuckDB/SLT(Duck) 桥接）。

#[allow(dead_code, non_upper_case_globals, non_camel_case_types)]
pub mod pg;
#[allow(dead_code, non_upper_case_globals, non_camel_case_types)]
pub mod slt;
pub mod duckdb;

// MySQL 方言（TiDB parser.y 对齐基线，P2）。
#[allow(dead_code, non_upper_case_globals, non_camel_case_types)]
pub mod my;
