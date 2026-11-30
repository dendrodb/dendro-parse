//! P1 换装端到端 smoke：scan.l 移植词法器 -> fork bison 直出解析器。
//!
//! 验收面：accept/reject 与 verbose 错误文案（动作未译不影响——v0 桩不产
//! 语义值，语法级 accept/reject 是解析器行为的主验证面）。

use dendro_parse::dialect::pg::bison_glue::BisonGlue;

fn parse(src: &str) -> (i32, Vec<String>) {
    let mut g = BisonGlue::new(src);
    let rc = g.parse();
    (rc, g.messages())
}

#[test]
fn select_one_accepts() {
    let (rc, msgs) = parse("SELECT 1");
    assert_eq!(rc, 0, "msgs={:?}", msgs);
}

#[test]
fn select_semicolon_accepts() {
    let (rc, _) = parse("SELECT 1;");
    assert_eq!(rc, 0);
}

#[test]
fn stmtmulti_accepts() {
    let (rc, _) = parse("SELECT 1; SELECT 2");
    assert_eq!(rc, 0);
}

#[test]
fn misspelled_select_rejects_with_plain_message() {
    // PG gram.y 未设 parse.error（默认 simple），骨架产出朴素文案——
    // 真 PG 的精细文案在自身 ereport 层，parse 层即朴素文案，保真。
    let (rc, msgs) = parse("SELEC 1");
    assert_eq!(rc, 1);
    assert_eq!(msgs, vec!["syntax error".to_string()]);
}

#[test]
fn dangling_operator_rejects() {
    let (rc, msgs) = parse("SELECT 1 +");
    assert_eq!(rc, 1);
    assert!(msgs.iter().any(|m| m.contains("syntax error")), "{:?}", msgs);
}

#[test]
fn lex_error_rejects() {
    // 非法字符 !（非操作符）-> 词法错误 -> YYerror 直入恢复 -> 解析失败。
    // scan.l 对 `!` 后随非 `=` 的场景：`!` 属 op_chars，独立成 Op token；
    // 语法层面 Op 在表达式位置非法 -> 语法错误。
    let (rc, msgs) = parse("SELECT !");
    assert_eq!(rc, 1, "msgs={:?}", msgs);
    assert!(!msgs.is_empty());
}

#[test]
fn empty_target_list_accepted() {
    // simple_select 的 opt_target_list 可空（gram.y:12596）：SELECT FROM t
    // 为合法 parse——pristine 表的 C oracle 同判 rc=0，保真。
    let (rc, msgs) = parse("SELECT FROM t");
    assert_eq!(rc, 0);
    assert!(msgs.is_empty(), "{:?}", msgs);
}
