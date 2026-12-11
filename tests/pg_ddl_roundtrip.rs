//! PP10b 第十片 golden：PG 基础 DDL —— `CREATE TABLE` / `CREATE INDEX` /
//! `DROP TABLE` / `ALTER TABLE ADD|DROP COLUMN`。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h` / `gram.y` 对齐）：
//! - `CreateStmt`：`relation`（`inh = true`）/ `tableElts`（`ColumnDef` 与表级
//!   `Constraint`）/ `if_not_exists`；`ColumnDef` 携带 `typeName`（系统类型为
//!   `["pg_catalog", "int4"]` 形态）、`constraints`（PG 16 的
//!   `SplitColQualList` 保留全部 Constraint，DEFAULT 不搬到 `raw_default`）与
//!   `location`；
//! - `Constraint`：`NOT NULL` / `NULL` / `DEFAULT` / `PRIMARY KEY` / `UNIQUE`
//!   （含列级与表级、`NULLS NOT DISTINCT`）；`conname` / `location` 与上游
//!   一致（命名约束锚在 `CONSTRAINT` 关键字）；
//! - `IndexStmt`：`unique` / `if_not_exists` / `idxname` / `relation` /
//!   `access_method = "btree"` / `indexParams`（`IndexElem.name` + 排序 +
//!   nulls 顺序）；`CREATE INDEX` 的索引列没有位置字段（上游同）；
//! - `DropStmt`：`removeType = OBJECT_TABLE` / `missing_ok` / `objects`
//!   （每个限定名是 `Node::List`）/ `behavior`；
//! - `AlterTableStmt` / `AlterTableCmd`：`AT_AddColumn` / `AT_DropColumn`，
//!   `def` 为 `ColumnDef`，`missing_ok` / `behavior` 与上游一致；
//! - canonical unparse：类型名规范化（`INT` → `INTEGER`、`BOOL` → `BOOL`、
//!   `BOOLEAN` → `BOOLEAN` 等），约束与列之间单空格，`PRIMARY KEY`/`UNIQUE`
//!   表级约束在列清单之后；`DROP TABLE … CASCADE` 保留、`RESTRICT` 省略；
//!   `ALTER TABLE … ADD COLUMN` / `DROP COLUMN` 统一带 `COLUMN` 关键字；
//! - 显式拒绝（`yyerror` + `YYERROR`）：`FOREIGN KEY` / `CHECK` / `GENERATED`
//!   / `PARTITION` / `TABLESPACE` / `INHERITS` / `ON COMMIT` / `CREATE TABLE
//!   AS` / `CREATE FOREIGN TABLE` / `EXCLUDE` / `USING INDEX` / `DEFERRABLE`
//!   等约束属性 / `USING` 索引方法 / `CONCURRENTLY` / `INCLUDE` / 部分索引
//!   `WHERE` / 表达式索引 / 未知或高级类型语法。

use dendro_parse::pg::ast::{
    AlterTableStmt, AlterTableType, ColumnDef, ConstrType, Constraint, CreateStmt, DropBehavior,
    DropStmt, IndexStmt, Node, ObjectType, OnCommitAction, ParseTree, SortByDir, SortByNulls,
    TypeName,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn single(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    &tree.stmts[0]
}

fn raw(tree: &ParseTree) -> &dendro_parse::pg::ast::RawStmt {
    match single(tree) {
        Node::RawStmt(raw) => raw,
        other => panic!("expected RawStmt, got {other:?}"),
    }
}

fn create(tree: &ParseTree) -> &CreateStmt {
    match raw(tree).stmt.as_ref() {
        Node::CreateStmt(n) => n,
        other => panic!("expected CreateStmt, got {other:?}"),
    }
}

fn index(tree: &ParseTree) -> &IndexStmt {
    match raw(tree).stmt.as_ref() {
        Node::IndexStmt(n) => n,
        other => panic!("expected IndexStmt, got {other:?}"),
    }
}

fn drop_(tree: &ParseTree) -> &DropStmt {
    match raw(tree).stmt.as_ref() {
        Node::DropStmt(n) => n,
        other => panic!("expected DropStmt, got {other:?}"),
    }
}

fn alter(tree: &ParseTree) -> &AlterTableStmt {
    match raw(tree).stmt.as_ref() {
        Node::AlterTableStmt(n) => n,
        other => panic!("expected AlterTableStmt, got {other:?}"),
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

fn as_type(c: &ColumnDef) -> &TypeName {
    c.type_name.as_ref().expect("column should have a type")
}

fn type_parts(t: &TypeName) -> Vec<&str> {
    t.name_parts().expect("string type name parts")
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

// ------------------------------------------------ CREATE TABLE AST / 位置

#[test]
fn create_table_ast_and_locations() {
    let sql = "CREATE TABLE t (id INTEGER NOT NULL, name TEXT)";
    let tree = reparse_ok(sql);
    let raw = raw(&tree);
    assert_eq!((raw.stmt_location, raw.stmt_len), (0, 0));

    let c = create(&tree);
    assert_eq!(c.relation.catalogname, None);
    assert_eq!(c.relation.schemaname, None);
    assert_eq!(c.relation.relname, "t");
    assert!(c.relation.inh, "上游 makeRangeVar 置 inh = true");
    assert_eq!(c.relation.relpersistence, 'p');
    assert_eq!(c.relation.alias, None);
    assert_eq!(c.relation.location, 13);
    assert!(!c.if_not_exists);
    assert_eq!(c.oncommit, OnCommitAction::Noop);
    assert!(c.access_method.is_none());
    assert!(c.tablespacename.is_none());
    assert!(c.inh_relations.is_empty());
    assert!(c.part_spec.is_empty());
    assert!(c.partbound.is_empty());

    assert_eq!(c.table_elts.len(), 2);
    let id = as_column(&c.table_elts[0]);
    assert_eq!(id.colname, "id");
    assert_eq!(id.location, 16);
    assert_eq!(type_parts(as_type(id)), vec!["pg_catalog", "int4"]);
    assert_eq!(as_type(id).location, 19);
    assert!(id.is_local);
    assert!(!id.is_not_null, "PG 16 解析期 is_not_null = false");
    assert!(id.raw_default.is_empty());
    assert_eq!(id.constraints.len(), 1);
    let nn = as_constraint(&id.constraints[0]);
    assert_eq!(nn.contype, ConstrType::NotNull);
    assert_eq!(nn.location, 27);

    let name = as_column(&c.table_elts[1]);
    assert_eq!(name.colname, "name");
    assert_eq!(name.location, 37);
    assert_eq!(type_parts(as_type(name)), vec!["text"]);
    assert_eq!(as_type(name).location, 42);
    assert!(name.constraints.is_empty());
}

#[test]
fn create_table_if_not_exists_and_schema() {
    let sql = "CREATE TABLE IF NOT EXISTS s.t (a INTEGER)";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    assert!(c.if_not_exists);
    assert_eq!(c.relation.schemaname.as_deref(), Some("s"));
    assert_eq!(c.relation.relname, "t");
    assert_eq!(c.relation.location, 27);
    let a = as_column(&c.table_elts[0]);
    assert_eq!(a.colname, "a");
    assert_eq!(a.location, 32);
    assert_eq!(as_type(a).location, 34);
}

#[test]
fn create_table_basic_type_names() {
    let sql = "CREATE TABLE t (a INT, b INTEGER, c BIGINT, d SMALLINT, e BOOLEAN, f BOOL, g TEXT, h VARCHAR(10), i NUMERIC(10, 2), j DATE, k TIMESTAMP, l UUID)";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    assert_eq!(c.table_elts.len(), 12);
    let expect: [(&str, &[&str]); 12] = [
        ("a", &["pg_catalog", "int4"]),
        ("b", &["pg_catalog", "int4"]),
        ("c", &["pg_catalog", "int8"]),
        ("d", &["pg_catalog", "int2"]),
        ("e", &["pg_catalog", "bool"]),
        ("f", &["bool"]),
        ("g", &["text"]),
        ("h", &["pg_catalog", "varchar"]),
        ("i", &["pg_catalog", "numeric"]),
        ("j", &["date"]),
        ("k", &["pg_catalog", "timestamp"]),
        ("l", &["uuid"]),
    ];
    for (i, (name, parts)) in expect.iter().enumerate() {
        let col = as_column(&c.table_elts[i]);
        assert_eq!(&col.colname, name);
        assert_eq!(type_parts(as_type(col)), *parts, "type of {name}");
    }

    let h = as_column(&c.table_elts[7]);
    assert_eq!(h.constraints.len(), 0);
    assert_eq!(as_type(h).typmods.len(), 1);
    match &as_type(h).typmods[0] {
        Node::AConst(v) => assert_eq!(v.ival, 10),
        other => panic!("expected typmod A_Const, got {other:?}"),
    }

    let i = as_column(&c.table_elts[8]);
    assert_eq!(as_type(i).typmods.len(), 2);
    match (&as_type(i).typmods[0], &as_type(i).typmods[1]) {
        (Node::AConst(a), Node::AConst(b)) => {
            assert_eq!((a.ival, b.ival), (10, 2));
        }
        other => panic!("expected two typmod A_Consts, got {other:?}"),
    }

    let k = as_column(&c.table_elts[10]);
    assert_eq!(as_type(k).typmods.len(), 0);
}

#[test]
fn create_table_default_constraints() {
    let sql = "CREATE TABLE t (a INTEGER DEFAULT 0, b TEXT DEFAULT 'x')";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    let a = as_column(&c.table_elts[0]);
    assert_eq!(a.constraints.len(), 1);
    let d = as_constraint(&a.constraints[0]);
    assert_eq!(d.contype, ConstrType::Default);
    assert_eq!(d.location, 26);
    match d.raw_expr.as_ref() {
        Node::AConst(v) => assert_eq!((v.ival, v.location), (0, 34)),
        other => panic!("expected A_Const default, got {other:?}"),
    }
    // PG 16：DEFAULT 保留在 constraints 中，raw_default 仍为 NULL。
    assert!(a.raw_default.is_empty());

    let b = as_column(&c.table_elts[1]);
    let d = as_constraint(&b.constraints[0]);
    assert_eq!(d.contype, ConstrType::Default);
    assert_eq!(d.location, 44);
    match d.raw_expr.as_ref() {
        Node::AConst(v) => assert_eq!(v.sval.as_deref(), Some("x")),
        other => panic!("expected A_Const default, got {other:?}"),
    }
}

#[test]
fn create_table_column_constraints() {
    let sql = "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT UNIQUE, c INT NULL)";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    let a = as_constraint(&as_column(&c.table_elts[0]).constraints[0]);
    assert_eq!(a.contype, ConstrType::Primary);
    assert!(a.keys.is_empty());
    assert_eq!(a.location, 26);
    let b = as_constraint(&as_column(&c.table_elts[1]).constraints[0]);
    assert_eq!(b.contype, ConstrType::Unique);
    assert!(!b.nulls_not_distinct);
    let null = as_constraint(&as_column(&c.table_elts[2]).constraints[0]);
    assert_eq!(null.contype, ConstrType::Null);
}

#[test]
fn create_table_composite_keys_and_named_constraints() {
    let sql = "CREATE TABLE t (a INTEGER, b TEXT, PRIMARY KEY (a, b), UNIQUE (b), CONSTRAINT uq UNIQUE NULLS NOT DISTINCT (a))";
    let tree = reparse_ok(sql);
    let c = create(&tree);
    assert_eq!(c.table_elts.len(), 5);

    let pk = as_constraint(&c.table_elts[2]);
    assert_eq!(pk.contype, ConstrType::Primary);
    assert_eq!(pk.location, 35);
    let keys: Vec<&str> = pk
        .keys
        .iter()
        .map(|k| match k {
            Node::String(s) => s.as_str(),
            other => panic!("expected key String, got {other:?}"),
        })
        .collect();
    assert_eq!(keys, vec!["a", "b"]);

    let uq = as_constraint(&c.table_elts[3]);
    assert_eq!(uq.contype, ConstrType::Unique);
    assert_eq!(uq.location, 55);
    assert!(!uq.nulls_not_distinct);

    let named = as_constraint(&c.table_elts[4]);
    assert_eq!(named.contype, ConstrType::Unique);
    assert_eq!(named.conname.as_deref(), Some("uq"));
    assert_eq!(named.location, 67);
    assert!(named.nulls_not_distinct);
    assert_eq!(named.keys.len(), 1);
}

// ------------------------------------------------------- CREATE INDEX

#[test]
fn create_index_ast() {
    let sql = "CREATE UNIQUE INDEX IF NOT EXISTS idx ON s.t (a ASC, b DESC NULLS LAST)";
    let tree = reparse_ok(sql);
    let n = index(&tree);
    assert!(n.unique);
    assert!(!n.concurrent);
    assert!(n.if_not_exists);
    assert_eq!(n.idxname.as_deref(), Some("idx"));
    assert_eq!(n.access_method.as_deref(), Some("btree"));
    assert_eq!(n.relation.schemaname.as_deref(), Some("s"));
    assert_eq!(n.relation.relname, "t");
    assert!(n.relation.inh);
    assert_eq!(n.relation.location, 41);
    assert!(!n.nulls_not_distinct);
    assert!(n.options.is_empty());
    assert!(n.index_including_params.is_empty());
    assert!(n.table_space.is_none());
    assert!(n.where_clause.is_empty());

    assert_eq!(n.index_params.len(), 2);
    assert_eq!(n.index_params[0].name.as_deref(), Some("a"));
    assert_eq!(n.index_params[0].ordering, SortByDir::Asc);
    assert_eq!(n.index_params[0].nulls_ordering, SortByNulls::Default);
    assert_eq!(n.index_params[1].name.as_deref(), Some("b"));
    assert_eq!(n.index_params[1].ordering, SortByDir::Desc);
    assert_eq!(n.index_params[1].nulls_ordering, SortByNulls::Last);
}

#[test]
fn create_index_without_name_and_nulls_not_distinct() {
    let tree = reparse_ok("CREATE INDEX ON t (a)");
    let n = index(&tree);
    assert_eq!(n.idxname, None);
    assert!(!n.unique);
    assert_eq!(n.index_params.len(), 1);

    let tree = reparse_ok("CREATE UNIQUE INDEX i ON t (a) NULLS NOT DISTINCT");
    let n = index(&tree);
    assert!(n.nulls_not_distinct);
}

// ------------------------------------------------------------ DROP TABLE

#[test]
fn drop_table_ast() {
    let sql = "DROP TABLE IF EXISTS a, s.b CASCADE";
    let tree = reparse_ok(sql);
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::Table);
    assert!(n.missing_ok);
    assert!(!n.concurrent);
    assert_eq!(n.behavior, DropBehavior::Cascade);
    assert_eq!(n.objects.len(), 2);

    let first = match &n.objects[0] {
        Node::List(parts) => parts,
        other => panic!("expected List, got {other:?}"),
    };
    assert_eq!(first.len(), 1);
    assert!(matches!(&first[0], Node::String(s) if s == "a"));

    let second = match &n.objects[1] {
        Node::List(parts) => parts,
        other => panic!("expected List, got {other:?}"),
    };
    assert_eq!(second.len(), 2);
    assert!(matches!(&second[0], Node::String(s) if s == "s"));
    assert!(matches!(&second[1], Node::String(s) if s == "b"));
}

// ----------------------------------------------------------- ALTER TABLE

#[test]
fn alter_table_add_drop_column_ast() {
    let sql = "ALTER TABLE s.t ADD COLUMN a INTEGER NOT NULL";
    let tree = reparse_ok(sql);
    let n = alter(&tree);
    assert_eq!(n.objtype, ObjectType::Table);
    assert!(!n.missing_ok);
    assert_eq!(n.relation.schemaname.as_deref(), Some("s"));
    assert_eq!(n.relation.relname, "t");
    assert_eq!(n.relation.location, 12);
    assert_eq!(n.cmds.len(), 1);

    let Node::AlterTableCmd(cmd) = &n.cmds[0] else {
        panic!("expected AlterTableCmd, got {:?}", n.cmds[0]);
    };
    assert_eq!(cmd.subtype, AlterTableType::AddColumn);
    assert!(!cmd.missing_ok);
    let def = match cmd.def.as_ref() {
        Node::ColumnDef(c) => c,
        other => panic!("expected ColumnDef, got {other:?}"),
    };
    assert_eq!(def.colname, "a");
    assert_eq!(def.location, 27);
    assert_eq!(as_type(def).location, 29);
    assert_eq!(def.constraints.len(), 1);
    let nn = as_constraint(&def.constraints[0]);
    assert_eq!(nn.contype, ConstrType::NotNull);
    assert_eq!(nn.location, 37);

    let sql = "ALTER TABLE t DROP COLUMN IF EXISTS b CASCADE";
    let tree = reparse_ok(sql);
    let n = alter(&tree);
    let Node::AlterTableCmd(cmd) = &n.cmds[0] else {
        panic!("expected AlterTableCmd, got {:?}", n.cmds[0]);
    };
    assert_eq!(cmd.subtype, AlterTableType::DropColumn);
    assert!(cmd.missing_ok);
    assert_eq!(cmd.name.as_deref(), Some("b"));
    assert_eq!(cmd.behavior, DropBehavior::Cascade);
    assert!(cmd.def.is_empty());
}

#[test]
fn alter_table_multi_command_and_if_exists() {
    let tree = reparse_ok("ALTER TABLE IF EXISTS t ADD COLUMN a INTEGER, DROP COLUMN b");
    let n = alter(&tree);
    assert!(n.missing_ok);
    assert_eq!(n.cmds.len(), 2);
    assert!(matches!(&n.cmds[0], Node::AlterTableCmd(c) if c.subtype == AlterTableType::AddColumn));
    assert!(matches!(&n.cmds[1], Node::AlterTableCmd(c) if c.subtype == AlterTableType::DropColumn));
}

// ------------------------------------------------------- canonical unparse

#[test]
fn ddl_unparse_canonical_text() {
    let cases = [
        (
            "CREATE TABLE t (id INTEGER NOT NULL, name TEXT)",
            "CREATE TABLE t (id INTEGER NOT NULL, name TEXT)",
        ),
        (
            "CREATE TABLE IF NOT EXISTS s.t (a INTEGER)",
            "CREATE TABLE IF NOT EXISTS s.t (a INTEGER)",
        ),
        // 类型名规范化。
        (
            "CREATE TABLE t (a INT, b BOOLEAN, c BOOL, d TEXT, e VARCHAR(10), f NUMERIC(10, 2), g DATE, h TIMESTAMP, i UUID)",
            "CREATE TABLE t (a INTEGER, b BOOLEAN, c BOOL, d TEXT, e VARCHAR(10), f NUMERIC(10, 2), g DATE, h TIMESTAMP, i UUID)",
        ),
        (
            "CREATE TABLE t (a INTEGER DEFAULT 0, b TEXT DEFAULT 'x')",
            "CREATE TABLE t (a INTEGER DEFAULT 0, b TEXT DEFAULT 'x')",
        ),
        (
            "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT UNIQUE, c INT NULL)",
            "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT UNIQUE, c INTEGER NULL)",
        ),
        (
            "CREATE TABLE t (a INTEGER, b TEXT, PRIMARY KEY (a, b), UNIQUE (b), CONSTRAINT uq UNIQUE NULLS NOT DISTINCT (a))",
            "CREATE TABLE t (a INTEGER, b TEXT, PRIMARY KEY (a, b), UNIQUE (b), CONSTRAINT uq UNIQUE NULLS NOT DISTINCT (a))",
        ),
        (
            "CREATE UNIQUE INDEX IF NOT EXISTS idx ON s.t (a ASC, b DESC NULLS LAST)",
            "CREATE UNIQUE INDEX IF NOT EXISTS idx ON s.t (a ASC, b DESC NULLS LAST)",
        ),
        ("CREATE INDEX ON t (a)", "CREATE INDEX ON t (a)"),
        (
            "CREATE UNIQUE INDEX i ON t (a) NULLS NOT DISTINCT",
            "CREATE UNIQUE INDEX i ON t (a) NULLS NOT DISTINCT",
        ),
        ("DROP TABLE t", "DROP TABLE t"),
        ("DROP TABLE IF EXISTS a, s.b CASCADE", "DROP TABLE IF EXISTS a, s.b CASCADE"),
        // RESTRICT 是默认值，canonical 省略。
        ("DROP TABLE t RESTRICT", "DROP TABLE t"),
        (
            "ALTER TABLE s.t ADD COLUMN a INTEGER NOT NULL",
            "ALTER TABLE s.t ADD COLUMN a INTEGER NOT NULL",
        ),
        // 省略 COLUMN 的书写形态规范化为 ADD COLUMN。
        ("ALTER TABLE t ADD a TEXT", "ALTER TABLE t ADD COLUMN a TEXT"),
        (
            "ALTER TABLE t DROP COLUMN IF EXISTS b CASCADE",
            "ALTER TABLE t DROP COLUMN IF EXISTS b CASCADE",
        ),
        (
            "ALTER TABLE if EXISTS t ADD COLUMN a INTEGER, DROP COLUMN b",
            "ALTER TABLE IF EXISTS t ADD COLUMN a INTEGER, DROP COLUMN b",
        ),
    ];
    for (src, want) in cases {
        let tree = reparse_ok(src);
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

// -------------------------------------------- parse -> unparse -> parse 同构

#[test]
fn parse_unparse_parse_ast_isomorphic_with_spans() {
    let cases = [
        "CREATE TABLE t (a INTEGER)",
        "CREATE TABLE t (id INTEGER NOT NULL, name TEXT)",
        "CREATE TABLE IF NOT EXISTS s.t (a INTEGER)",
        "CREATE TABLE t (a INTEGER, b TEXT)",
        "CREATE TABLE t (a INTEGER DEFAULT 0, b TEXT DEFAULT 'x')",
        "CREATE TABLE t (a INTEGER PRIMARY KEY, b TEXT UNIQUE, c INTEGER NULL)",
        "CREATE TABLE t (a INTEGER, b TEXT, PRIMARY KEY (a, b), UNIQUE (b))",
        "CREATE TABLE t (a INTEGER, CONSTRAINT uq UNIQUE NULLS NOT DISTINCT (a))",
        "CREATE TABLE t (a VARCHAR(10), b NUMERIC(10, 2), c TIMESTAMP)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx ON s.t (a ASC, b DESC NULLS LAST)",
        "CREATE INDEX ON t (a)",
        "CREATE UNIQUE INDEX i ON t (a) NULLS NOT DISTINCT",
        "DROP TABLE t",
        "DROP TABLE IF EXISTS a, s.b CASCADE",
        "ALTER TABLE s.t ADD COLUMN a INTEGER NOT NULL",
        "ALTER TABLE t ADD COLUMN a TEXT, DROP COLUMN b",
        "ALTER TABLE IF EXISTS t DROP COLUMN IF EXISTS b CASCADE",
        "CREATE TABLE t (a INTEGER); DROP TABLE t",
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
fn malformed_ddl_spans() {
    let (msg, start, end) = syntax_error("CREATE TABLE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 12));

    let (msg, start, end) = syntax_error("CREATE TABLE t (");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (15, 16));

    let (msg, start, end) = syntax_error("CREATE TABLE t (a)");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (17, 18));

    let (msg, start, end) = syntax_error("DROP TABLE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (5, 10));

    let (msg, start, end) = syntax_error("ALTER TABLE t ADD COLUMN a");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (25, 26));
}

// ------------------------------------------------------ 显式拒绝（不静默）

#[test]
fn unsupported_ddl_forms_are_explicit() {
    let cases = [
        (
            "CREATE TABLE t (a INTEGER, FOREIGN KEY (a) REFERENCES u (a))",
            "FOREIGN KEY is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER CHECK (a > 0))",
            "CHECK constraint is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY)",
            "GENERATED column is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) PARTITION BY RANGE (a)",
            "PARTITION BY is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER) TABLESPACE ts",
            "TABLESPACE is not supported",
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
            "CREATE TABLE t AS SELECT 1",
            "CREATE TABLE AS is not supported",
        ),
        (
            "CREATE FOREIGN TABLE t (a INTEGER) SERVER s",
            "CREATE FOREIGN TABLE is not supported",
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
            "CREATE TABLE t (a INTEGER, PRIMARY KEY USING INDEX i)",
            "USING INDEX is not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER UNIQUE DEFERRABLE)",
            "constraint attributes are not supported",
        ),
        (
            "CREATE TABLE t (a INTEGER COLLATE c)",
            "COLLATE is not supported",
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
            "CREATE TEMP TABLE t (a INTEGER)",
            "CREATE TEMP/UNLOGGED TABLE is not supported",
        ),
        (
            "CREATE TABLE t (a REAL)",
            "floating-point types are not supported",
        ),
        (
            "CREATE TABLE t (a DECIMAL(10, 2))",
            "DECIMAL is not supported (use NUMERIC)",
        ),
        (
            "CREATE TABLE t (a INT[])",
            "array types are not supported",
        ),
        (
            "CREATE TABLE t (a TIMESTAMP WITH TIME ZONE)",
            "WITH TIME ZONE is not supported",
        ),
        (
            "CREATE TABLE t (a TIME)",
            "TIME types are not supported",
        ),
        (
            "CREATE TABLE t (a CHAR(3))",
            "CHAR is not supported (use VARCHAR)",
        ),
        (
            "CREATE TABLE t (a mytype)",
            "type name is not supported",
        ),
        (
            "CREATE TABLE t (a pg_catalog.int4)",
            "qualified type names are not supported",
        ),
        (
            "CREATE INDEX CONCURRENTLY i ON t (a)",
            "CONCURRENTLY is not supported",
        ),
        (
            "CREATE INDEX i ON t USING hash (a)",
            "USING index access method is not supported",
        ),
        (
            "CREATE INDEX i ON t (a) INCLUDE (b)",
            "INCLUDE is not supported",
        ),
        (
            "CREATE INDEX i ON t (a) WHERE a > 0",
            "partial index WHERE is not supported",
        ),
        (
            "CREATE INDEX i ON t ((a + 1))",
            "expression index is not supported",
        ),
        (
            "CREATE INDEX i ON t (a COLLATE c)",
            "COLLATE is not supported",
        ),
        ("DROP INDEX i", "only DROP TABLE is supported"),
        ("DROP VIEW v", "only DROP TABLE is supported"),
        (
            "ALTER TABLE t ADD CONSTRAINT c UNIQUE (a)",
            "ALTER TABLE subcommand is not supported",
        ),
        (
            "ALTER TABLE t ALTER COLUMN a SET NOT NULL",
            "ALTER TABLE subcommand is not supported",
        ),
        (
            "ALTER INDEX i ATTACH PARTITION p",
            "only ALTER TABLE ADD/DROP COLUMN is supported",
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
