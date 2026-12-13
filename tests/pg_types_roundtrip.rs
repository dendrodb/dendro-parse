//! PP10b 第十五片 golden：PG 类型矩阵 + 列 `COLLATE` + `GENERATED STORED` +
//! 剩余 ALTER 子命令。
//!
//! 覆盖：
//! - 类型名：`CHAR(n)`/`CHARACTER(n)`、`DECIMAL(p,s)`/`NUMERIC(p,s)`、`REAL`、
//!   `TIME[(p)] [WITH|WITHOUT TIME ZONE]`、`TIMESTAMP[(p)] [WITH TIME ZONE]`、
//!   `DOUBLE PRECISION`、`SMALLSERIAL/SERIAL/BIGSERIAL`、`BYTEA`、`JSON/JSONB`、
//!   `INET`、`MONEY`、`INTERVAL`、数组后缀 `[]`/`[n]`；
//! - 限定 / 用户定义类型：`pg_catalog.int4`、`mytype`、`myschema.mytype`；
//! - 列 `COLLATE name`、`GENERATED ALWAYS AS (expr) STORED`；
//! - `UNIQUE … DEFERRABLE [INITIALLY …]`、命名表约束 `DEFERRABLE`；
//! - `ALTER TABLE … ALTER COLUMN SET/DROP NOT NULL`、`RENAME CONSTRAINT`；
//! - 索引 opclass `text_pattern_ops`。
//!
//! 断言口径：canonical unparse 与输入逐字节一致；`parse -> unparse -> parse`
//! 的 AST（含字节位置）完全同构。未支持形态保留负例（显式拒绝，不静默丢）。

use dendro_parse::pg::ast::{
    AlterTableCmd, AlterTableStmt, AlterTableType, CollateClause, ColumnDef, ConstrType,
    Constraint, CreateStmt, IndexStmt, Node, ObjectType, ParseTree, RenameStmt, TypeName,
    ATTRIBUTE_IDENTITY_ALWAYS,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn single(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    &tree.stmts[0]
}

fn stmt(tree: &ParseTree) -> &Node {
    match single(tree) {
        Node::RawStmt(raw) => raw.stmt.as_ref(),
        other => panic!("expected RawStmt, got {other:?}"),
    }
}

fn create(tree: &ParseTree) -> &CreateStmt {
    match stmt(tree) {
        Node::CreateStmt(n) => n,
        other => panic!("expected CreateStmt, got {other:?}"),
    }
}

fn index(tree: &ParseTree) -> &IndexStmt {
    match stmt(tree) {
        Node::IndexStmt(n) => n,
        other => panic!("expected IndexStmt, got {other:?}"),
    }
}

fn alter(tree: &ParseTree) -> &AlterTableStmt {
    match stmt(tree) {
        Node::AlterTableStmt(n) => n,
        other => panic!("expected AlterTableStmt, got {other:?}"),
    }
}

fn rename(tree: &ParseTree) -> &RenameStmt {
    match stmt(tree) {
        Node::RenameStmt(n) => n,
        other => panic!("expected RenameStmt, got {other:?}"),
    }
}

fn as_column(node: &Node) -> &ColumnDef {
    match node {
        Node::ColumnDef(c) => c,
        other => panic!("expected ColumnDef, got {other:?}"),
    }
}

fn as_constraint(node: &Node) -> &Constraint {
    match node {
        Node::Constraint(c) => c,
        other => panic!("expected Constraint, got {other:?}"),
    }
}

fn as_cmd(node: &Node) -> &AlterTableCmd {
    match node {
        Node::AlterTableCmd(c) => c,
        other => panic!("expected AlterTableCmd, got {other:?}"),
    }
}

fn typeref(col: &ColumnDef) -> &TypeName {
    col.type_name.as_ref().expect("column type")
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

// ----------------------------------------------------------- 类型名 AST

#[test]
fn char_and_character_ast() {
    for src in ["CREATE TABLE t (a CHAR(3))", "CREATE TABLE t (a CHARACTER(3))"] {
        let tree = reparse_ok(src);
        let col = as_column(&create(&tree).table_elts[0]);
        assert_eq!(
            typeref(col).name_parts(),
            Some(vec!["pg_catalog", "bpchar"]),
            "{src}"
        );
        assert_eq!(
            dendro_parse::pg::ast::typmod_ints(&typeref(col).typmods),
            Some(vec![3]),
            "{src}"
        );
    }
    for src in [
        "CREATE TABLE t (a CHAR VARYING(3))",
        "CREATE TABLE t (a CHARACTER VARYING(3))",
    ] {
        let tree = reparse_ok(src);
        let col = as_column(&create(&tree).table_elts[0]);
        assert_eq!(
            typeref(col).name_parts(),
            Some(vec!["pg_catalog", "varchar"]),
            "{src}"
        );
    }

    // CHAR 无长度默认 char(1)（上游 CharacterWithoutLength 行为）。
    let tree = reparse_ok("CREATE TABLE t (a CHAR)");
    let col = as_column(&create(&tree).table_elts[0]);
    assert_eq!(
        typeref(col).name_parts(),
        Some(vec!["pg_catalog", "bpchar"])
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(col).typmods),
        Some(vec![1])
    );
}

#[test]
fn decimal_numeric_real_double_ast() {
    let tree = reparse_ok("CREATE TABLE t (a DECIMAL(10, 2))");
    let col = as_column(&create(&tree).table_elts[0]);
    assert_eq!(
        typeref(col).name_parts(),
        Some(vec!["pg_catalog", "numeric"])
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(col).typmods),
        Some(vec![10, 2])
    );

    let tree = reparse_ok("CREATE TABLE t (a NUMERIC(10, 2))");
    let col = as_column(&create(&tree).table_elts[0]);
    assert_eq!(
        typeref(col).name_parts(),
        Some(vec!["pg_catalog", "numeric"])
    );

    let tree = reparse_ok("CREATE TABLE t (a REAL, b DOUBLE PRECISION)");
    let tbl = create(&tree);
    assert_eq!(
        typeref(as_column(&tbl.table_elts[0])).name_parts(),
        Some(vec!["pg_catalog", "float4"])
    );
    assert_eq!(
        typeref(as_column(&tbl.table_elts[1])).name_parts(),
        Some(vec!["pg_catalog", "float8"])
    );
}

#[test]
fn time_timestamp_and_interval_ast() {
    let tree = reparse_ok(
        "CREATE TABLE t (a TIME, b TIME(3), c TIME WITH TIME ZONE, \
         d TIME(3) WITHOUT TIME ZONE, e TIMESTAMP, f TIMESTAMP(3) WITH TIME ZONE)",
    );
    let tbl = create(&tree);
    let names: Vec<Vec<&str>> = tbl
        .table_elts
        .iter()
        .map(|n| typeref(as_column(n)).name_parts().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            vec!["pg_catalog", "time"],
            vec!["pg_catalog", "time"],
            vec!["pg_catalog", "timetz"],
            vec!["pg_catalog", "time"],
            vec!["pg_catalog", "timestamp"],
            vec!["pg_catalog", "timestamptz"],
        ]
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(as_column(&tbl.table_elts[1])).typmods),
        Some(vec![3])
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(as_column(&tbl.table_elts[5])).typmods),
        Some(vec![3])
    );

    let tree = reparse_ok("CREATE TABLE t (a INTERVAL)");
    let col = as_column(&create(&tree).table_elts[0]);
    assert_eq!(
        typeref(col).name_parts(),
        Some(vec!["pg_catalog", "interval"])
    );
}

#[test]
fn serial_bytea_json_inet_money_ast() {
    let tree = reparse_ok(
        "CREATE TABLE t (a SMALLSERIAL, b SERIAL, c BIGSERIAL, d BYTEA, \
         e JSON, f JSONB, g INET, h MONEY)",
    );
    let tbl = create(&tree);
    let names: Vec<Vec<&str>> = tbl
        .table_elts
        .iter()
        .map(|n| typeref(as_column(n)).name_parts().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            vec!["smallserial"],
            vec!["serial"],
            vec!["bigserial"],
            vec!["bytea"],
            vec!["json"],
            vec!["jsonb"],
            vec!["inet"],
            vec!["money"],
        ]
    );
}

#[test]
fn array_suffix_ast() {
    let tree = reparse_ok("CREATE TABLE t (a INTEGER[], b INTEGER[3], c INTEGER[][4])");
    let tbl = create(&tree);
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(as_column(&tbl.table_elts[0])).array_bounds),
        Some(vec![-1])
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(as_column(&tbl.table_elts[1])).array_bounds),
        Some(vec![3])
    );
    assert_eq!(
        dendro_parse::pg::ast::typmod_ints(&typeref(as_column(&tbl.table_elts[2])).array_bounds),
        Some(vec![-1, 4])
    );
}

#[test]
fn qualified_and_user_defined_type_ast() {
    let tree = reparse_ok("CREATE TABLE t (a pg_catalog.int4, b mytype, c s.mytype)");
    let tbl = create(&tree);
    assert_eq!(
        typeref(as_column(&tbl.table_elts[0])).name_parts(),
        Some(vec!["pg_catalog", "int4"])
    );
    assert_eq!(
        typeref(as_column(&tbl.table_elts[1])).name_parts(),
        Some(vec!["mytype"])
    );
    assert_eq!(
        typeref(as_column(&tbl.table_elts[2])).name_parts(),
        Some(vec!["s", "mytype"])
    );
}

#[test]
fn column_collate_ast() {
    let tree = reparse_ok("CREATE TABLE t (a INTEGER COLLATE c)");
    let col = as_column(&create(&tree).table_elts[0]);
    assert!(col.constraints.is_empty());
    let Node::CollateClause(cc) = col.coll_clause.as_ref() else {
        panic!("expected CollateClause, got {:?}", col.coll_clause);
    };
    let cc: &CollateClause = cc;
    assert!(cc.arg.is_empty());
    assert_eq!(
        cc.collname,
        vec![Node::String("c".to_string())],
        "collname"
    );
    assert_eq!(cc.location, 26);
}

#[test]
fn generated_stored_ast() {
    let tree = reparse_ok("CREATE TABLE t (a INTEGER GENERATED ALWAYS AS (a + 1) STORED)");
    let col = as_column(&create(&tree).table_elts[0]);
    let c = as_constraint(&col.constraints[0]);
    assert_eq!(c.contype, ConstrType::Generated);
    assert_eq!(c.generated_when, ATTRIBUTE_IDENTITY_ALWAYS);
    assert!(!c.raw_expr.is_empty());
}

#[test]
fn deferrable_constraints_ast() {
    // 列级 DEFERRABLE：SplitColQualList 前是两个独立 Constraint 节点。
    let tree = reparse_ok("CREATE TABLE t (a INTEGER UNIQUE DEFERRABLE)");
    let col = as_column(&create(&tree).table_elts[0]);
    assert_eq!(col.constraints.len(), 2);
    assert_eq!(as_constraint(&col.constraints[0]).contype, ConstrType::Unique);
    assert_eq!(
        as_constraint(&col.constraints[1]).contype,
        ConstrType::AttrDeferrable
    );

    // 表级 UNIQUE DEFERRABLE INITIALLY DEFERRED。
    let tree = reparse_ok(
        "CREATE TABLE t (a INTEGER, CONSTRAINT u UNIQUE (a) DEFERRABLE INITIALLY DEFERRED)",
    );
    let c = as_constraint(&create(&tree).table_elts[1]);
    assert_eq!(c.contype, ConstrType::Unique);
    assert!(c.deferrable);
    assert!(c.initdeferred);

    // 表级 FOREIGN KEY DEFERRABLE。
    let tree = reparse_ok(
        "CREATE TABLE t (a INTEGER, CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id) DEFERRABLE)",
    );
    let c = as_constraint(&create(&tree).table_elts[1]);
    assert_eq!(c.contype, ConstrType::Foreign);
    assert!(c.deferrable);
    assert!(!c.initdeferred);
}

#[test]
fn alter_set_drop_not_null_ast() {
    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a SET NOT NULL");
    let n = alter(&tree);
    let cmd = as_cmd(&n.cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::SetNotNull);
    assert_eq!(cmd.name.as_deref(), Some("a"));

    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a DROP NOT NULL");
    let cmd = as_cmd(&alter(&tree).cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::DropNotNull);
    assert_eq!(cmd.name.as_deref(), Some("a"));
}

#[test]
fn rename_constraint_ast() {
    let tree = reparse_ok("ALTER TABLE t RENAME CONSTRAINT c TO d");
    let n = rename(&tree);
    assert_eq!(n.rename_type, ObjectType::TabConstraint);
    assert_eq!(n.relation_type, ObjectType::Unknown);
    assert_eq!(n.subname.as_deref(), Some("c"));
    assert_eq!(n.newname, "d");
    assert!(!n.missing_ok);

    let tree = reparse_ok("ALTER TABLE IF EXISTS t RENAME CONSTRAINT c TO d");
    let n = rename(&tree);
    assert!(n.missing_ok);
}

#[test]
fn index_opclass_ast() {
    let tree = reparse_ok("CREATE INDEX i3 ON t (a text_pattern_ops)");
    let n = index(&tree);
    let e = &n.index_params[0];
    assert_eq!(
        e.opclass,
        vec![Node::String("text_pattern_ops".to_string())]
    );
}

// ------------------------------------------------------ canonical unparse

#[test]
fn type_matrix_unparse_canonical_text() {
    let cases = [
        "CREATE TABLE t (a CHAR(1))",
        "CREATE TABLE t (a CHAR(3))",
        "CREATE TABLE t (a VARCHAR(10))",
        "CREATE TABLE t (a NUMERIC(10, 2))",
        "CREATE TABLE t (a REAL)",
        "CREATE TABLE t (a DOUBLE PRECISION)",
        "CREATE TABLE t (a TIME)",
        "CREATE TABLE t (a TIME(3))",
        "CREATE TABLE t (a TIME WITH TIME ZONE)",
        "CREATE TABLE t (a TIME(3) WITH TIME ZONE)",
        "CREATE TABLE t (a TIMESTAMP)",
        "CREATE TABLE t (a TIMESTAMP(3))",
        "CREATE TABLE t (a TIMESTAMP WITH TIME ZONE)",
        "CREATE TABLE t (a TIMESTAMP(3) WITH TIME ZONE)",
        "CREATE TABLE t (a SMALLSERIAL, b SERIAL, c BIGSERIAL)",
        "CREATE TABLE t (a BYTEA, b JSON, c JSONB)",
        "CREATE TABLE t (a INET, b MONEY)",
        "CREATE TABLE t (a INTERVAL)",
        "CREATE TABLE t (a INTEGER[])",
        "CREATE TABLE t (a INTEGER[3])",
        "CREATE TABLE t (a INTEGER[][4])",
        "CREATE TABLE t (a mytype)",
        "CREATE TABLE t (a myschema.mytype)",
        "CREATE TABLE t (a INTEGER COLLATE c)",
        "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS (a + 1) STORED)",
        "CREATE TABLE t (a INTEGER UNIQUE DEFERRABLE)",
        "CREATE TABLE t (a INTEGER UNIQUE NOT DEFERRABLE INITIALLY IMMEDIATE)",
        "CREATE TABLE t (a INTEGER, CONSTRAINT u UNIQUE (a) DEFERRABLE)",
        "CREATE TABLE t (a INTEGER, CONSTRAINT u UNIQUE (a) DEFERRABLE INITIALLY DEFERRED)",
        "CREATE TABLE t (a INTEGER, CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id) DEFERRABLE)",
        "ALTER TABLE t ALTER COLUMN a SET NOT NULL",
        "ALTER TABLE t ALTER COLUMN a DROP NOT NULL",
        "ALTER TABLE t RENAME CONSTRAINT c TO d",
        "ALTER TABLE IF EXISTS t RENAME CONSTRAINT c TO d",
        "CREATE INDEX i3 ON t (a text_pattern_ops)",
        "CREATE INDEX i ON t (a COLLATE c text_pattern_ops DESC)",
        "SELECT a::mytype",
        "SELECT CAST(a AS INTEGER[])",
        "SELECT TIME '10:00'",
        "SELECT INTERVAL '1 day'",
        "SELECT mytype 'x'",
        "SELECT TEXT(1) 'x'",
    ];
    for src in cases {
        let first = reparse_ok(src);
        let sql = unparse(&first);
        assert_eq!(sql, src, "canonical 输出应与输入逐字节一致: {src:?}");
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?} -> {sql:?}");
    }
}

#[test]
fn alias_types_unparse_to_builtin_canonical() {
    let cases = [
        ("CREATE TABLE t (a CHARACTER(3))", "CREATE TABLE t (a CHAR(3))"),
        ("CREATE TABLE t (a DECIMAL(10, 2))", "CREATE TABLE t (a NUMERIC(10, 2))"),
        ("CREATE TABLE t (a DEC(10))", "CREATE TABLE t (a NUMERIC(10))"),
        (
            "CREATE TABLE t (a TIME(3) WITHOUT TIME ZONE)",
            "CREATE TABLE t (a TIME(3))",
        ),
        (
            "CREATE TABLE t (a TIMESTAMP WITHOUT TIME ZONE)",
            "CREATE TABLE t (a TIMESTAMP)",
        ),
        (
            "CREATE TABLE t (a pg_catalog.int4)",
            "CREATE TABLE t (a INTEGER)",
        ),
        (
            "CREATE TABLE t (a pg_catalog.timestamptz)",
            "CREATE TABLE t (a TIMESTAMP WITH TIME ZONE)",
        ),
        (
            "CREATE TABLE t (a pg_catalog.float8)",
            "CREATE TABLE t (a DOUBLE PRECISION)",
        ),
        ("SELECT CAST(a AS int[])", "SELECT CAST(a AS INTEGER[])"),
        ("SELECT a::real", "SELECT a::REAL"),
    ];
    for (src, want) in cases {
        let sql = unparse(&reparse_ok(src));
        assert_eq!(sql, want, "canonical 输出: {src:?}");
        // 两种书写形态的字节位置不同，AST 不做全等比较；语义字段（类型名 /
        // typmods / 数组维度）必须一致（仅 CREATE TABLE 列类型形态）。
        let a = reparse_ok(src);
        let b = reparse_ok(want);
        if !matches!(stmt(&a), Node::CreateStmt(_)) {
            continue;
        }
        let ca = as_column(&create(&a).table_elts[0]);
        let cb = as_column(&create(&b).table_elts[0]);
        assert_eq!(typeref(ca).name_parts(), typeref(cb).name_parts(), "{src:?}");
        assert_eq!(
            dendro_parse::pg::ast::typmod_ints(&typeref(ca).typmods),
            dendro_parse::pg::ast::typmod_ints(&typeref(cb).typmods),
            "{src:?}"
        );
        assert_eq!(
            dendro_parse::pg::ast::typmod_ints(&typeref(ca).array_bounds),
            dendro_parse::pg::ast::typmod_ints(&typeref(cb).array_bounds),
            "{src:?}"
        );
    }
}

// ------------------------------------------------------------- 负例 span

#[test]
fn malformed_type_spans() {
    let (msg, _, _) = syntax_error("CREATE TABLE t (a CHAR())");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("CREATE TABLE t (a NUMERIC(1,))");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER[)");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("ALTER TABLE t ALTER COLUMN a SET NOT");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("ALTER TABLE t RENAME CONSTRAINT c");
    assert_eq!(msg, "syntax error");
}

// ------------------------------------------------------ 显式拒绝（不静默）

#[test]
fn unsupported_type_and_ddl_forms_are_explicit() {
    let cases = [
        ("CREATE TABLE t (a SETOF INTEGER)", "SETOF types are not supported"),
        ("CREATE TABLE t (a BIT(3))", "BIT types are not supported"),
        (
            "CREATE TABLE t (a NATIONAL CHARACTER(3))",
            "NATIONAL CHARACTER is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER GENERATED BY DEFAULT AS (a + 1) STORED)",
            "for a generated column, GENERATED ALWAYS must be specified",
        ),
        (
            "CREATE TABLE t (a INTEGER, UNIQUE (a) NOT VALID)",
            "NOT VALID constraint attributes are not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER, UNIQUE (a) NO INHERIT)",
            "NO INHERIT constraint attributes are not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER, CHECK (a > 0) DEFERRABLE)",
            "CHECK constraints cannot be DEFERRABLE",
        ),
        (
            "CREATE TABLE t (a INTEGER, UNIQUE (a) NOT DEFERRABLE INITIALLY DEFERRED)",
            "constraint declared INITIALLY DEFERRED must be DEFERRABLE",
        ),
        (
            "CREATE TABLE t (a INTEGER COLLATE c COLLATE d)",
            "multiple COLLATE clauses not allowed",
        ),
        (
            "CREATE INDEX i ON t ((a) text_pattern_ops (x = 1))",
            "index operator class options are not supported",
        ),
        (
            "SELECT INTERVAL '1' YEAR",
            "INTERVAL field qualifiers are not supported",
        ),
        (
            "SELECT INTERVAL(3) '1 day'",
            "INTERVAL precision is not supported",
        ),
        // 明确保持不支持的大形态。
        (
            "CREATE TABLE t (a INTEGER) PARTITION BY RANGE (a)",
            "PARTITION BY is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) INHERITS (u)",
            "INHERITS is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) TABLESPACE ts",
            "TABLESPACE is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) USING heap",
            "USING table access method is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) WITH (fillfactor = 70)",
            "WITH storage parameters are not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) ON COMMIT DROP",
            "ON COMMIT is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER, CONSTRAINT x EXCLUDE (a WITH =))",
            "EXCLUDE constraint is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER, UNIQUE USING INDEX i)",
            "USING INDEX is not supported",
        ),
        (
            "CREATE FOREIGN TABLE t (a INTEGER) SERVER s",
            "CREATE FOREIGN TABLE is not supported",
        ),
        (
            "ALTER INDEX i ATTACH PARTITION p",
            "only ALTER TABLE ADD/DROP COLUMN is supported",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a SET STATISTICS 10",
            "ALTER TABLE subcommand is not supported",
        ),
    ];
    for (src, want_msg) in cases {
        let err = parse(src).expect_err(&format!("{src:?} should be rejected"));
        match err {
            ParseError::Syntax { message, .. } => {
                assert_eq!(message, want_msg, "reject message for {src:?}");
            }
            other => panic!("expected Syntax for {src:?}, got {other:?}"),
        }
    }
}
