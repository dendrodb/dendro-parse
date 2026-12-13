//! PP10b 第十四片 golden：高级 DDL —— `CHECK` / `FOREIGN KEY` /
//! `GENERATED … AS IDENTITY` / CTAS / `CREATE [OR REPLACE] VIEW` /
//! `CREATE INDEX` 选项（`USING`/`CONCURRENTLY`/`INCLUDE`/部分 `WHERE`/
//! 表达式键/`COLLATE`）/ `ALTER TABLE RENAME & ALTER COLUMN & ADD CONSTRAINT`
//! / `DROP … IF EXISTS`。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h` / `gram.y` 对齐）：
//! - `Constraint`：`CHECK`（`raw_expr` / `is_no_inherit`）、`FOREIGN KEY`
//!   （`pktable` / `fk_attrs` / `pk_attrs` / `fk_matchtype` /
//!   `fk_upd_action` / `fk_del_action` / `fk_del_set_cols`）、
//!   `GENERATED {ALWAYS|BY DEFAULT} AS IDENTITY`（`generated_when` =
//!   `'a'`/`'d'`，`options` 为空）；
//! - `IndexStmt`：`concurrent` / `access_method` / `index_including_params` /
//!   `where_clause`，`IndexElem.expr` / `collation`；
//! - `CreateTableAsStmt` / `IntoClause`：`if_not_exists` / `col_names` /
//!   `skip_data`；`ViewStmt`：`replace` / `aliases`；
//! - `RenameStmt`：`rename_type` / `relation_type` / `subname` / `new_name`；
//! - `AlterTableCmd`：`AlterColumnType`（`ColumnDef.type_name` + `raw_default`
//!   承载 `USING`）、`ColumnDefault`（`def` 空 = `DROP DEFAULT`）、
//!   `AddConstraint`；
//! - canonical unparse 与 `parse -> unparse -> parse` 的 AST（含字节位置）
//!   完全同构；显式未支持形态保留负例（不静默丢子句）。

use dendro_parse::pg::ast::{
    AlterTableStmt, AlterTableType, ConstrType, Constraint, CreateStmt, CreateTableAsStmt,
    DropBehavior, DropStmt, IndexStmt, IntoClause, Node, ObjectType, ParseTree, RenameStmt,
    SortByDir, ViewStmt, ATTRIBUTE_IDENTITY_ALWAYS, ATTRIBUTE_IDENTITY_BY_DEFAULT,
    FKCONSTR_ACTION_NOACTION, FKCONSTR_ACTION_RESTRICT, FKCONSTR_ACTION_SETNULL,
    FKCONSTR_MATCH_FULL, FKCONSTR_MATCH_SIMPLE,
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

fn ctas(tree: &ParseTree) -> &CreateTableAsStmt {
    match stmt(tree) {
        Node::CreateTableAsStmt(n) => n,
        other => panic!("expected CreateTableAsStmt, got {other:?}"),
    }
}

fn view(tree: &ParseTree) -> &ViewStmt {
    match stmt(tree) {
        Node::ViewStmt(n) => n,
        other => panic!("expected ViewStmt, got {other:?}"),
    }
}

fn rename(tree: &ParseTree) -> &RenameStmt {
    match stmt(tree) {
        Node::RenameStmt(n) => n,
        other => panic!("expected RenameStmt, got {other:?}"),
    }
}

fn alter(tree: &ParseTree) -> &AlterTableStmt {
    match stmt(tree) {
        Node::AlterTableStmt(n) => n,
        other => panic!("expected AlterTableStmt, got {other:?}"),
    }
}

fn drop_(tree: &ParseTree) -> &DropStmt {
    match stmt(tree) {
        Node::DropStmt(n) => n,
        other => panic!("expected DropStmt, got {other:?}"),
    }
}

fn as_constraint(node: &Node) -> &Constraint {
    match node {
        Node::Constraint(c) => c,
        other => panic!("expected Constraint, got {other:?}"),
    }
}

fn as_column(node: &Node) -> &dendro_parse::pg::ast::ColumnDef {
    match node {
        Node::ColumnDef(c) => c,
        other => panic!("expected ColumnDef, got {other:?}"),
    }
}

fn as_cmd(node: &Node) -> &dendro_parse::pg::ast::AlterTableCmd {
    match node {
        Node::AlterTableCmd(c) => c,
        other => panic!("expected AlterTableCmd, got {other:?}"),
    }
}

fn into_clause(n: &CreateTableAsStmt) -> &IntoClause {
    match n.into.as_ref() {
        Node::IntoClause(into) => into,
        other => panic!("expected IntoClause, got {other:?}"),
    }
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

// ------------------------------------------------------------ CHECK / FK

#[test]
fn column_and_table_check_constraints() {
    let tree = reparse_ok("CREATE TABLE t (a INTEGER CHECK (a > 0))");
    let c = create(&tree);
    let check = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(check.contype, ConstrType::Check);
    assert!(!check.is_no_inherit);
    assert!(matches!(check.raw_expr.as_ref(), Node::AExpr(_)));
    assert!(check.cooked_expr.is_empty());

    let tree = reparse_ok("CREATE TABLE t (a INTEGER, CHECK (a > 0))");
    let c = create(&tree);
    let check = as_constraint(&c.table_elts[1]);
    assert_eq!(check.contype, ConstrType::Check);
    assert!(check.keys.is_empty());

    let tree = reparse_ok("CREATE TABLE t (a INTEGER CONSTRAINT c CHECK (a > 0) NO INHERIT)");
    let c = create(&tree);
    let check = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(check.conname.as_deref(), Some("c"));
    assert!(check.is_no_inherit);
}

#[test]
fn column_references_ast() {
    let tree = reparse_ok("CREATE TABLE t (a INTEGER REFERENCES u (id))");
    let c = create(&tree);
    let fk = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(fk.contype, ConstrType::Foreign);
    assert_eq!(fk.pktable.as_ref().map(|r| r.relname.as_str()), Some("u"));
    assert!(fk.fk_attrs.is_empty());
    assert_eq!(fk.pk_attrs.len(), 1);
    assert!(matches!(&fk.pk_attrs[0], Node::String(s) if s == "id"));
    assert_eq!(fk.fk_matchtype, FKCONSTR_MATCH_SIMPLE);
    assert_eq!(fk.fk_upd_action, FKCONSTR_ACTION_NOACTION);
    assert_eq!(fk.fk_del_action, FKCONSTR_ACTION_NOACTION);
    assert_eq!(fk.location, 26);
}

#[test]
fn table_foreign_key_ast_with_actions() {
    let sql = "CREATE TABLE t (a INTEGER, b INTEGER, CONSTRAINT fk FOREIGN KEY (a, b) REFERENCES s.u (x, y) MATCH FULL ON UPDATE RESTRICT ON DELETE SET NULL (b))";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    let fk = as_constraint(&c.table_elts[2]);
    assert_eq!(fk.contype, ConstrType::Foreign);
    assert_eq!(fk.conname.as_deref(), Some("fk"));
    let fk_attrs: Vec<&str> = fk
        .fk_attrs
        .iter()
        .map(|n| match n {
            Node::String(s) => s.as_str(),
            other => panic!("expected String, got {other:?}"),
        })
        .collect();
    assert_eq!(fk_attrs, vec!["a", "b"]);
    assert_eq!(fk.pk_attrs.len(), 2);
    let pktable = fk.pktable.as_ref().expect("pktable");
    assert_eq!(pktable.schemaname.as_deref(), Some("s"));
    assert_eq!(pktable.relname, "u");
    assert_eq!(fk.fk_matchtype, FKCONSTR_MATCH_FULL);
    assert_eq!(fk.fk_upd_action, FKCONSTR_ACTION_RESTRICT);
    assert_eq!(fk.fk_del_action, FKCONSTR_ACTION_SETNULL);
    assert_eq!(fk.fk_del_set_cols.len(), 1);
    assert!(matches!(&fk.fk_del_set_cols[0], Node::String(s) if s == "b"));
    assert_eq!(fk.location, 38);
}

#[test]
fn generated_identity_ast() {
    let tree = reparse_ok("CREATE TABLE t (id INTEGER GENERATED ALWAYS AS IDENTITY)");
    let c = create(&tree);
    let id = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(id.contype, ConstrType::Identity);
    assert_eq!(id.generated_when, ATTRIBUTE_IDENTITY_ALWAYS);
    assert!(id.options.is_empty());
    assert_eq!(id.location, 27);

    let tree = reparse_ok("CREATE TABLE t (id INTEGER GENERATED BY DEFAULT AS IDENTITY)");
    let c = create(&tree);
    let id = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(id.contype, ConstrType::Identity);
    assert_eq!(id.generated_when, ATTRIBUTE_IDENTITY_BY_DEFAULT);
}

// --------------------------------------------------------------- CTAS / VIEW

#[test]
fn create_table_as_ast() {
    let tree = reparse_ok("CREATE TABLE IF NOT EXISTS t (a, b) AS SELECT 1, 2 WITH NO DATA");
    let n = ctas(&tree);
    assert!(n.if_not_exists);
    assert_eq!(n.objtype, ObjectType::Table);
    assert!(!n.is_select_into);
    assert!(matches!(n.query.as_ref(), Node::SelectStmt(_)));
    let into = into_clause(n);
    assert_eq!(into.rel.relname, "t");
    assert_eq!(into.rel.relpersistence, 'p');
    assert!(into.skip_data);
    assert!(into.access_method.is_none());
    assert!(into.options.is_empty());
    assert_eq!(into.col_names.len(), 2);
    assert!(matches!(&into.col_names[0], Node::String(s) if s == "a"));

    let tree = reparse_ok("CREATE TABLE t AS SELECT 1");
    let n = ctas(&tree);
    assert!(!n.if_not_exists);
    assert!(!into_clause(n).skip_data);
}

#[test]
fn create_view_ast() {
    let tree = reparse_ok("CREATE OR REPLACE VIEW s.v (a) AS SELECT 1");
    let n = view(&tree);
    assert!(n.replace);
    assert_eq!(n.view.schemaname.as_deref(), Some("s"));
    assert_eq!(n.view.relname, "v");
    assert_eq!(n.view.relpersistence, 'p');
    assert_eq!(n.aliases.len(), 1);
    assert!(matches!(&n.aliases[0], Node::String(s) if s == "a"));
    assert_eq!(n.with_check_option, 0);
    assert!(matches!(n.query.as_ref(), Node::SelectStmt(_)));

    let tree = reparse_ok("CREATE VIEW v AS SELECT 1");
    let n = view(&tree);
    assert!(!n.replace);
    assert!(n.aliases.is_empty());
}

// ------------------------------------------------------------ INDEX 选项

#[test]
fn create_index_options_ast() {
    let sql = "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS i ON t USING hash (a COLLATE c DESC, (lower(b))) INCLUDE (d) NULLS NOT DISTINCT WHERE a > 0";
    let tree = reparse_ok(sql);
    let n = index(&tree);
    assert!(n.unique);
    assert!(n.concurrent);
    assert!(n.if_not_exists);
    assert_eq!(n.idxname.as_deref(), Some("i"));
    assert_eq!(n.access_method.as_deref(), Some("hash"));
    assert_eq!(n.index_params.len(), 2);
    assert_eq!(n.index_params[0].name.as_deref(), Some("a"));
    assert_eq!(n.index_params[0].collation.len(), 1);
    assert_eq!(n.index_params[0].ordering, SortByDir::Desc);
    assert!(n.index_params[1].name.is_none());
    assert!(!n.index_params[1].expr.is_empty());
    assert_eq!(n.index_including_params.len(), 1);
    assert_eq!(n.index_including_params[0].name.as_deref(), Some("d"));
    assert!(n.nulls_not_distinct);
    assert!(matches!(n.where_clause.as_ref(), Node::AExpr(_)));

    let tree = reparse_ok("CREATE INDEX ON t (a)");
    let n = index(&tree);
    assert_eq!(n.access_method.as_deref(), Some("btree"));
    assert!(!n.concurrent);
    assert!(n.index_including_params.is_empty());
    assert!(n.where_clause.is_empty());
}

// --------------------------------------------------------- ALTER TABLE 扩展

#[test]
fn alter_table_rename_ast() {
    let tree = reparse_ok("ALTER TABLE s.t RENAME TO u");
    let n = rename(&tree);
    assert_eq!(n.rename_type, ObjectType::Table);
    assert_eq!(n.relation_type, ObjectType::Table);
    assert_eq!(n.subname, None);
    assert_eq!(n.newname, "u");
    assert_eq!(n.relation.schemaname.as_deref(), Some("s"));
    assert!(!n.missing_ok);

    let tree = reparse_ok("ALTER TABLE IF EXISTS t RENAME COLUMN a TO b");
    let n = rename(&tree);
    assert_eq!(n.rename_type, ObjectType::Column);
    assert_eq!(n.relation_type, ObjectType::Table);
    assert_eq!(n.subname.as_deref(), Some("a"));
    assert_eq!(n.newname, "b");
    assert!(n.missing_ok);

    let tree = reparse_ok("ALTER VIEW v RENAME TO w");
    let n = rename(&tree);
    assert_eq!(n.rename_type, ObjectType::View);
    assert_eq!(n.relation_type, ObjectType::View);
}

#[test]
fn alter_table_column_commands_ast() {
    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a TYPE BIGINT");
    let n = alter(&tree);
    let cmd = as_cmd(&n.cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::AlterColumnType);
    assert_eq!(cmd.name.as_deref(), Some("a"));
    let def = as_column(cmd.def.as_ref());
    assert!(def.type_name.is_some());
    assert!(def.raw_default.is_empty());

    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a TYPE INTEGER USING a + 1");
    let n = alter(&tree);
    let cmd = as_cmd(&n.cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::AlterColumnType);
    assert!(matches!(as_column(cmd.def.as_ref()).raw_default.as_ref(), Node::AExpr(_)));

    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a SET DEFAULT 1");
    let n = alter(&tree);
    let cmd = as_cmd(&n.cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::ColumnDefault);
    assert!(!cmd.def.is_empty());

    let tree = reparse_ok("ALTER TABLE t ALTER COLUMN a DROP DEFAULT");
    let n = alter(&tree);
    assert!(as_cmd(&n.cmds[0]).def.is_empty());
}

#[test]
fn alter_table_add_constraint_ast() {
    let tree = reparse_ok("ALTER TABLE t ADD CONSTRAINT c CHECK (a > 0)");
    let n = alter(&tree);
    let cmd = as_cmd(&n.cmds[0]);
    assert_eq!(cmd.subtype, AlterTableType::AddConstraint);
    let c = as_constraint(cmd.def.as_ref());
    assert_eq!(c.contype, ConstrType::Check);
    assert_eq!(c.conname.as_deref(), Some("c"));

    let tree = reparse_ok("ALTER TABLE t ADD CONSTRAINT u UNIQUE (a)");
    let n = alter(&tree);
    let c = as_constraint(as_cmd(&n.cmds[0]).def.as_ref());
    assert_eq!(c.contype, ConstrType::Unique);
    assert_eq!(c.keys.len(), 1);

    let tree = reparse_ok("ALTER TABLE t ADD CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id)");
    let n = alter(&tree);
    let c = as_constraint(as_cmd(&n.cmds[0]).def.as_ref());
    assert_eq!(c.contype, ConstrType::Foreign);
    assert_eq!(c.fk_attrs.len(), 1);
    assert_eq!(c.pktable.as_ref().map(|r| r.relname.as_str()), Some("u"));
}

#[test]
fn drop_if_exists_variants_ast() {
    let tree = reparse_ok("DROP INDEX IF EXISTS i");
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::Index);
    assert!(n.missing_ok);

    let tree = reparse_ok("DROP VIEW IF EXISTS v CASCADE");
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::View);
    assert!(n.missing_ok);
    assert_eq!(n.behavior, DropBehavior::Cascade);

    let tree = reparse_ok("DROP INDEX CONCURRENTLY IF EXISTS i");
    let n = drop_(&tree);
    assert!(n.concurrent);
    assert!(n.missing_ok);
}

// ------------------------------------------------------- canonical unparse

#[test]
fn advanced_ddl_unparse_canonical_text() {
    let cases = [
        (
            "CREATE TABLE t (a INTEGER CHECK (a > 0))",
            "CREATE TABLE t (a INTEGER CHECK (a > 0))",
        ),
        (
            "CREATE TABLE t (a INTEGER CONSTRAINT c CHECK (a > 0) NO INHERIT)",
            "CREATE TABLE t (a INTEGER CONSTRAINT c CHECK (a > 0) NO INHERIT)",
        ),
        (
            "CREATE TABLE t (a INTEGER, CHECK (a > 0))",
            "CREATE TABLE t (a INTEGER, CHECK (a > 0))",
        ),
        (
            "CREATE TABLE t (a INTEGER REFERENCES u (id))",
            "CREATE TABLE t (a INTEGER REFERENCES u (id))",
        ),
        (
            "CREATE TABLE t (a INTEGER REFERENCES u ON UPDATE CASCADE ON DELETE SET NULL (a))",
            "CREATE TABLE t (a INTEGER REFERENCES u ON UPDATE CASCADE ON DELETE SET NULL (a))",
        ),
        (
            "CREATE TABLE t (a INTEGER, b INTEGER, CONSTRAINT fk FOREIGN KEY (a, b) REFERENCES s.u (x, y) MATCH FULL ON UPDATE RESTRICT ON DELETE SET DEFAULT)",
            "CREATE TABLE t (a INTEGER, b INTEGER, CONSTRAINT fk FOREIGN KEY (a, b) REFERENCES s.u (x, y) MATCH FULL ON UPDATE RESTRICT ON DELETE SET DEFAULT)",
        ),
        (
            "CREATE TABLE t (id INTEGER GENERATED ALWAYS AS IDENTITY)",
            "CREATE TABLE t (id INTEGER GENERATED ALWAYS AS IDENTITY)",
        ),
        (
            "CREATE TABLE t (id INTEGER GENERATED BY DEFAULT AS IDENTITY)",
            "CREATE TABLE t (id INTEGER GENERATED BY DEFAULT AS IDENTITY)",
        ),
        (
            "CREATE TABLE IF NOT EXISTS t (a, b) AS SELECT 1, 2 WITH NO DATA",
            "CREATE TABLE IF NOT EXISTS t (a, b) AS SELECT 1, 2 WITH NO DATA",
        ),
        ("CREATE TABLE t AS SELECT 1", "CREATE TABLE t AS SELECT 1"),
        ("CREATE VIEW v AS SELECT 1", "CREATE VIEW v AS SELECT 1"),
        (
            "CREATE OR REPLACE VIEW s.v (a) AS SELECT 1",
            "CREATE OR REPLACE VIEW s.v (a) AS SELECT 1",
        ),
        (
            "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS i ON t USING hash (a COLLATE c DESC, (lower(b))) INCLUDE (d) NULLS NOT DISTINCT WHERE a > 0",
            "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS i ON t USING hash (a COLLATE c DESC, (lower(b))) INCLUDE (d) NULLS NOT DISTINCT WHERE a > 0",
        ),
        (
            "CREATE INDEX i ON t ((a + 1))",
            "CREATE INDEX i ON t ((a + 1))",
        ),
        (
            "CREATE INDEX i ON t ((a + 1) COLLATE c)",
            "CREATE INDEX i ON t ((a + 1) COLLATE c)",
        ),
        (
            "ALTER TABLE s.t RENAME TO u",
            "ALTER TABLE s.t RENAME TO u",
        ),
        (
            "ALTER TABLE IF EXISTS t RENAME COLUMN a TO b",
            "ALTER TABLE IF EXISTS t RENAME COLUMN a TO b",
        ),
        ("ALTER VIEW v RENAME TO w", "ALTER VIEW v RENAME TO w"),
        (
            "ALTER TABLE t ALTER COLUMN a TYPE BIGINT",
            "ALTER TABLE t ALTER COLUMN a TYPE BIGINT",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a TYPE INTEGER USING a + 1",
            "ALTER TABLE t ALTER COLUMN a TYPE INTEGER USING a + 1",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a SET DEFAULT 1",
            "ALTER TABLE t ALTER COLUMN a SET DEFAULT 1",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a DROP DEFAULT",
            "ALTER TABLE t ALTER COLUMN a DROP DEFAULT",
        ),
        (
            "ALTER TABLE t ADD CONSTRAINT c CHECK (a > 0)",
            "ALTER TABLE t ADD CONSTRAINT c CHECK (a > 0)",
        ),
        (
            "ALTER TABLE t ADD CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id)",
            "ALTER TABLE t ADD CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id)",
        ),
        ("DROP INDEX IF EXISTS i", "DROP INDEX IF EXISTS i"),
        ("DROP VIEW IF EXISTS v CASCADE", "DROP VIEW IF EXISTS v CASCADE"),
        (
            "DROP INDEX CONCURRENTLY IF EXISTS i",
            "DROP INDEX CONCURRENTLY IF EXISTS i",
        ),
    ];
    for (src, want) in cases {
        let tree = reparse_ok(src);
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

// ---------------------------------------- parse -> unparse -> parse 同构

#[test]
fn advanced_ddl_parse_unparse_parse_isomorphic() {
    let cases = [
        "CREATE TABLE t (a INTEGER CHECK (a > 0))",
        "CREATE TABLE t (a INTEGER CONSTRAINT c CHECK (a > 0) NO INHERIT)",
        "CREATE TABLE t (a INTEGER, CHECK (a > 0))",
        "CREATE TABLE t (a INTEGER REFERENCES u (id))",
        "CREATE TABLE t (a INTEGER REFERENCES u ON UPDATE CASCADE ON DELETE SET NULL (a))",
        "CREATE TABLE t (a INTEGER, b INTEGER, CONSTRAINT fk FOREIGN KEY (a, b) REFERENCES s.u (x, y) MATCH FULL ON UPDATE RESTRICT ON DELETE SET DEFAULT)",
        "CREATE TABLE t (id INTEGER GENERATED ALWAYS AS IDENTITY)",
        "CREATE TABLE t (id INTEGER GENERATED BY DEFAULT AS IDENTITY)",
        "CREATE TABLE IF NOT EXISTS t (a, b) AS SELECT 1, 2 WITH NO DATA",
        "CREATE TABLE t AS SELECT 1",
        "CREATE VIEW v AS SELECT 1",
        "CREATE OR REPLACE VIEW s.v (a) AS SELECT 1",
        "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS i ON t USING hash (a COLLATE c DESC, (lower(b))) INCLUDE (d) NULLS NOT DISTINCT WHERE a > 0",
        "CREATE INDEX i ON t ((a + 1))",
        "CREATE INDEX i ON t ((a + 1) COLLATE c)",
        "ALTER TABLE s.t RENAME TO u",
        "ALTER TABLE IF EXISTS t RENAME COLUMN a TO b",
        "ALTER VIEW v RENAME TO w",
        "ALTER TABLE t ALTER COLUMN a TYPE BIGINT",
        "ALTER TABLE t ALTER COLUMN a TYPE INTEGER USING a + 1",
        "ALTER TABLE t ALTER COLUMN a SET DEFAULT 1",
        "ALTER TABLE t ALTER COLUMN a DROP DEFAULT",
        "ALTER TABLE t ADD CONSTRAINT c CHECK (a > 0)",
        "ALTER TABLE t ADD CONSTRAINT u UNIQUE (a)",
        "ALTER TABLE t ADD CONSTRAINT f FOREIGN KEY (a) REFERENCES u (id)",
        "DROP INDEX IF EXISTS i",
        "DROP VIEW IF EXISTS v CASCADE",
        "DROP INDEX CONCURRENTLY IF EXISTS i",
        "CREATE VIEW v AS SELECT 1; DROP VIEW v",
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

// --------------------------------------------------------------- 负例 span

#[test]
fn malformed_advanced_ddl_spans() {
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER CHECK)");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER REFERENCES)");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("CREATE VIEW v AS");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("CREATE INDEX i ON t (a) WHERE");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("ALTER TABLE t RENAME TO");
    assert_eq!(msg, "syntax error");
}

// ------------------------------------------------------ 显式拒绝（不静默）

#[test]
fn advanced_ddl_unsupported_forms_are_explicit() {
    let cases = [
        (
            "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1))",
            "identity sequence options are not supported",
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
            "CREATE TABLE t (a INTEGER REFERENCES u MATCH PARTIAL)",
            "MATCH PARTIAL is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER REFERENCES u ON UPDATE SET NULL (a))",
            "a column list with SET NULL/SET DEFAULT is only supported for ON DELETE actions",
        ),
        (
            "CREATE INDEX i ON t ((a) text_pattern_ops (x = 1))",
            "index operator class options are not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER, CONSTRAINT x EXCLUDE (a WITH =))",
            "EXCLUDE constraint is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) PARTITION BY RANGE (a)",
            "PARTITION BY is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) INHERITS (u)",
            "INHERITS is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) ON COMMIT DROP",
            "ON COMMIT is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) TABLESPACE ts",
            "TABLESPACE is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) WITH (fillfactor = 70)",
            "WITH storage parameters are not supported",
        ),
        (
            "CREATE TEMP VIEW v AS SELECT 1",
            "CREATE TEMP/UNLOGGED VIEW is not supported",
        ),
        (
            "CREATE VIEW v AS SELECT 1 WITH CHECK OPTION",
            "WITH CHECK OPTION is not supported",
        ),
        (
            "CREATE VIEW IF NOT EXISTS v AS SELECT 1",
            "CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL",
        ),
        (
            "CREATE OR REPLACE VIEW IF NOT EXISTS v AS SELECT 1",
            "CREATE VIEW IF NOT EXISTS is not supported by PostgreSQL",
        ),
        (
            "CREATE TEMP TABLE t AS SELECT 1",
            "CREATE TEMP/UNLOGGED TABLE AS is not supported",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a SET STATISTICS 10",
            "ALTER TABLE subcommand is not supported",
        ),
        (
            "CREATE INDEX i ON t (a) WITH (fillfactor = 70)",
            "WITH storage parameters are not supported",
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
