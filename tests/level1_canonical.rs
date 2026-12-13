//! Level 1：SQL→canonical 归一化一致性（TODO PP11 验收）。
//!
//! 断言：同一语句在任意空白/注释排版下，canonical unparse 输出**完全一致**
//! （归一化不变量）；且 canonical 输出自身是不动点（parse→unparse→unparse
//! 逐字节相同）。改写语句的结构等价属 L2 范畴，不在本测试。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;

fn pg_canonical(src: &str) -> String {
    let t = pg_parse(src).unwrap_or_else(|e| panic!("pg parse {src:?}: {e}"));
    dendro_parse::dialect::pg::unparse::unparse(&t)
}
fn my_canonical(src: &str) -> String {
    let t = my_parse(src).unwrap_or_else(|e| panic!("my parse {src:?}: {e}"));
    dendro_parse::dialect::my::unparse::unparse(&t)
}
fn slt_canonical(src: &str) -> String {
    let b = slt::parse(src).unwrap_or_else(|e| panic!("slt parse {src:?}: {e}"));
    dendro_parse::dialect::slt::unparse::unparse_batch(&b)
}

#[test]
fn pg_whitespace_and_comments_normalize_to_one_form() {
    let base = "SELECT a, b FROM t WHERE a = 1 AND b LIKE 'x%'";
    let variants = [
        base,
        "SELECT a,b FROM t WHERE a=1 AND b LIKE 'x%'",
        "SELECT  a ,  b  FROM  t  WHERE  a = 1  AND  b   LIKE   'x%'",
        "SELECT /* cols */ a, b FROM t -- table\n WHERE a = 1 /* cond */ AND b LIKE 'x%'",
        "SELECT\n\ta,\n\tb\nFROM t\nWHERE a = 1\n  AND b LIKE 'x%';",
    ];
    let canonical = pg_canonical(base);
    assert!(!canonical.is_empty());
    for v in &variants {
        let got = pg_canonical(v);
        assert_eq!(got, canonical, "排版变体归一化后不一致: {v:?}");
        // 不动点：canonical 再 unparse 逐字节相同
        assert_eq!(pg_canonical(&got), got, "canonical 不动点破坏: {v:?}");
    }
}

#[test]
fn pg_expression_spacing_normalizes() {
    // 运算符间距/括号冗余：归一化后完全一致（结构由 AST 决定，不由排版决定）。
    let a = pg_canonical("SELECT (a + b) * c FROM t");
    let b = pg_canonical("SELECT (((a)+(b)))*c FROM t");
    assert_eq!(a, b, "运算符间距/冗余括号应归一到同一形态");
    let c = pg_canonical("SELECT 1 WHERE true AND NOT false");
    let d = pg_canonical("SELECT 1 WHERE TRUE AND NOT FALSE");
    assert_eq!(c, d, "布尔字面量大小写应归一");
}

#[test]
fn my_whitespace_and_comments_normalize_to_one_form() {
    let base = "SELECT a, b FROM t WHERE a = 1 AND b LIKE 'x%'";
    let variants = [
        base,
        "SELECT a,b FROM t WHERE a=1 AND b LIKE 'x%'",
        "SELECT  a , b  FROM t  WHERE a = 1  AND  b LIKE 'x%'",
        "SELECT /* cols */ a, b FROM t -- table\n WHERE a = 1 AND b LIKE 'x%'",
        "SELECT\n\ta,\n\tb\nFROM t\nWHERE a = 1\n  AND b LIKE 'x%';",
    ];
    let canonical = my_canonical(base);
    for v in &variants {
        let got = my_canonical(v);
        assert_eq!(got, canonical, "排版变体归一化后不一致: {v:?}");
        assert_eq!(my_canonical(&got), got, "canonical 不动点破坏: {v:?}");
    }
}

#[test]
fn slt_whitespace_and_comments_normalize_to_one_form() {
    let base = "SELECT a, b FROM t WHERE a = 1 AND b LIKE 'x%';";
    let variants = [
        base,
        "SELECT a,b FROM t WHERE a=1 AND b LIKE 'x%';",
        "SELECT  a , b  FROM t  WHERE a = 1  AND  b LIKE 'x%';",
        "SELECT -- cols\n a, b FROM t WHERE a = 1 AND b LIKE 'x%';",
        "SELECT\n\ta,\n\tb\nFROM t\nWHERE a = 1\n  AND b LIKE 'x%'  ;",
    ];
    let canonical = slt_canonical(base);
    for v in &variants {
        let got = slt_canonical(v);
        assert_eq!(got, canonical, "排版变体归一化后不一致: {v:?}");
        assert_eq!(slt_canonical(&got), got, "canonical 不动点破坏: {v:?}");
    }
}
