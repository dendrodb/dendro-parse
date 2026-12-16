//! Parser trivia sidecar: comments are captured without changing AST shapes.

use dendro_parse::{Comment, CommentKind};
use dendro_parse::dialect::{my, pg, slt};

fn texts(comments: &[Comment]) -> Vec<(&'static str, &str)> {
    comments
        .iter()
        .map(|c| (c.kind.as_str(), c.text.as_str()))
        .collect()
}

#[test]
fn pg_comments_are_captured_with_spans_and_raw_text() {
    let sql = "SELECT /* lead */ a -- tail\nFROM t /* end */";
    let (tree, comments) = pg::bison_glue::parse_with_trivia(sql).expect("parse");
    assert_eq!(tree.stmts.len(), 1);
    assert_eq!(
        texts(&comments),
        vec![
            ("block", "/* lead */"),
            ("line_dash", "-- tail"),
            ("block", "/* end */"),
        ]
    );
    for c in &comments {
        assert_eq!(&sql[c.span.start.offset..c.span.end.offset], c.text);
    }
    // Existing parse API still yields the same AST.
    let plain = pg::bison_glue::parse(sql).expect("parse");
    assert_eq!(tree, plain);
}

#[test]
fn pg_nested_block_comment_is_one_comment_and_strings_are_not_comments() {
    let sql = "SELECT /* outer /* inner */ still outer */ $$ -- no $$, '/* no */', -- yes\n1";
    let (_tree, comments) = pg::bison_glue::parse_with_trivia(sql).expect("parse");
    assert_eq!(
        texts(&comments),
        vec![
            ("block", "/* outer /* inner */ still outer */"),
            ("line_dash", "-- yes"),
        ]
    );
}

#[test]
fn mysql_comments_include_hash_and_block_forms() {
    let sql = "SELECT # hash\n a, /* block */ b -- dash\nFROM t";
    let (tree, comments) = my::bison_glue::parse_with_trivia(sql).expect("parse");
    assert_eq!(tree.stmts.len(), 1);
    assert_eq!(
        texts(&comments),
        vec![
            ("line_hash", "# hash"),
            ("block", "/* block */"),
            ("line_dash", "-- dash"),
        ]
    );
    let plain = my::bison_glue::parse(sql).expect("parse");
    assert_eq!(tree, plain);
}

#[test]
fn sqlite_comments_are_captured_and_strings_are_not() {
    let sql = "SELECT /* b */ a, '-- no', '/* no */' FROM t -- tail\n;";
    let (batch, comments) = slt::parse_with_trivia(sql).expect("parse");
    assert_eq!(batch.stmts.len(), 1);
    assert_eq!(
        texts(&comments),
        vec![("block", "/* b */"), ("line_dash", "-- tail")]
    );
    let plain = slt::parse(sql).expect("parse");
    assert_eq!(batch, plain);
}

#[test]
fn mysql_optimizer_hint_is_captured_as_structured_trivia() {
    let sql = "SELECT /*+ USE_INDEX(t) */ a FROM t";
    let (tree, comments) = my::bison_glue::parse_with_trivia(sql).expect("parse");
    assert_eq!(tree.stmts.len(), 1);
    assert_eq!(
        texts(&comments),
        vec![("hint_block", "/*+ USE_INDEX(t) */")]
    );
    assert_eq!(comments[0].kind, CommentKind::OptimizerHint);
    // Regular parse API succeeds and returns the same AST.
    let plain = my::bison_glue::parse(sql).expect("parse");
    assert_eq!(tree, plain);
}
