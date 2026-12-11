//! MySQL DDL 片 golden：`CREATE TABLE` / `CREATE [UNIQUE] INDEX` /
//! `DROP TABLE|VIEW` / `ALTER TABLE ADD|DROP [COLUMN]` 的 AST 形状、字节位置、
//! 类型/可空/默认值/PK/UNIQUE、复合键、canonical unparse、
//! `parse -> unparse -> parse` 同构，以及负例 span / 显式拒绝。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（DDL 片：CreateTableStmt 418、
//! IndexKeyTypeOpt/CreateIndexStmt 541–?、ColumnDef 248–249、ColumnOption
//! 393–441、ConstraintElem/TableElement 474–?、DropTableStmt/DropViewStmt
//! 542–?、AlterTableStmt 3、AlterTableSpec ADD/DROP 88/…）。

use dendro_parse::dialect::my::ast::{
    AlterTableSpec, AlterTableStmt, AlterTableType, ColumnDef, ColumnName, ColumnOption,
    ColumnOptionType, CreateIndexStmt, CreateTableStmt, DropTableStmt, Expr, FieldTypeTp,
    IndexDefType, IndexKeyType, ParseTree, Statement, TableName, Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_create_table(tree: &ParseTree) -> &CreateTableStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::CreateTable(s) => s,
        other => panic!("expected CreateTable, got {other:?}"),
    }
}

fn only_create_index(tree: &ParseTree) -> &CreateIndexStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::CreateIndex(s) => s,
        other => panic!("expected CreateIndex, got {other:?}"),
    }
}

fn only_drop_table(tree: &ParseTree) -> &DropTableStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::DropTable(s) => s,
        other => panic!("expected DropTable, got {other:?}"),
    }
}

fn only_alter_table(tree: &ParseTree) -> &AlterTableStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::AlterTable(s) => s,
        other => panic!("expected AlterTable, got {other:?}"),
    }
}

fn cn(name: &str) -> ColumnName {
    ColumnName { schema: String::new(), table: String::new(), name: name.to_string() }
}

fn tn(name: &str) -> TableName {
    TableName { schema: String::new(), name: name.to_string() }
}

fn col(c: &ColumnDef) -> &str {
    &c.name.name
}

fn opt(c: &ColumnDef, tp: ColumnOptionType) -> Option<&ColumnOption> {
    c.options.iter().find(|o| o.tp == tp)
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点，canonical AST 稳定。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

#[test]
fn create_table_basic_shapes_and_offsets() {
    // CREATE TABLE t (a INT)
    let t = parse_ok("CREATE TABLE t (a INT)");
    let c = only_create_table(&t);
    assert_eq!(c.offset, 0, "CREATE keyword offset");
    assert_eq!(c.table, tn("t"));
    assert!(!c.if_not_exists);
    assert!(c.options.is_empty());
    assert!(c.constraints.is_empty());
    assert!(c.select.is_none());
    assert_eq!(c.cols.len(), 1);
    let a = &c.cols[0];
    assert_eq!(a.name, cn("a"));
    assert_eq!(a.offset, 16, "column name offset");
    assert_eq!(a.tp.tp, FieldTypeTp::Long);
    assert_eq!(a.tp.flen, -1);
    assert_eq!(a.tp.decimal, -1);
    assert_eq!(a.tp.offset, 18, "type keyword offset");
    assert!(a.options.is_empty());
    assert_roundtrip("CREATE TABLE t (a INT)");

    // IF NOT EXISTS + 空定义（grammar 允许）：canonical 省略空括号。
    let t = parse_ok("CREATE TABLE t");
    let c = only_create_table(&t);
    assert!(c.cols.is_empty());
    assert_eq!(unparse(&t), "CREATE TABLE t");

    let t = parse_ok("CREATE TABLE IF NOT EXISTS t (a INT)");
    assert!(only_create_table(&t).if_not_exists);
    assert_roundtrip("CREATE TABLE IF NOT EXISTS t (a INT)");
}

#[test]
fn column_types_nullability_defaults_pk_unique() {
    // CREATE TABLE IF NOT EXISTS t (a INT NOT NULL, b VARCHAR(10) DEFAULT 'x',
    //                               c BOOLEAN DEFAULT TRUE, PRIMARY KEY (a, b))
    let sql = "CREATE TABLE IF NOT EXISTS t (a INT NOT NULL, b VARCHAR(10) DEFAULT 'x', c BOOLEAN DEFAULT TRUE, PRIMARY KEY (a, b))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert!(c.if_not_exists);
    assert_eq!(c.cols.len(), 3);

    let a = &c.cols[0];
    assert_eq!(col(a), "a");
    assert_eq!(a.offset, 30);
    assert_eq!(a.tp.tp, FieldTypeTp::Long);
    assert_eq!(a.tp.offset, 32);
    assert_eq!(a.options.len(), 1);
    assert_eq!(a.options[0].tp, ColumnOptionType::NotNull);
    assert_eq!(a.options[0].offset, 36);

    let b = &c.cols[1];
    assert_eq!(col(b), "b");
    assert_eq!(b.offset, 46);
    assert_eq!(b.tp.tp, FieldTypeTp::Varchar);
    assert_eq!(b.tp.flen, 10);
    assert_eq!(b.tp.offset, 48);
    let d = opt(b, ColumnOptionType::DefaultValue).expect("DEFAULT option");
    assert_eq!(d.offset, 60);
    match d.expr.as_ref().expect("default expr") {
        Expr::ValueExpr(v) => {
            assert_eq!(v.value, Value::Str("x".into()));
            assert_eq!(v.offset, 68);
        }
        other => panic!("expected ValueExpr, got {other:?}"),
    }

    let cb = &c.cols[2];
    assert_eq!(col(cb), "c");
    assert_eq!(cb.offset, 73);
    assert_eq!(cb.tp.tp, FieldTypeTp::Tiny);
    assert_eq!(cb.tp.flen, 1, "BOOLEAN has semantic flen 1");
    assert_eq!(cb.tp.offset, 75);
    let d = opt(cb, ColumnOptionType::DefaultValue).expect("DEFAULT option");
    assert_eq!(d.offset, 83);
    match d.expr.as_ref().expect("default expr") {
        Expr::ValueExpr(v) => {
            assert_eq!(v.value, Value::Bool(true));
            assert_eq!(v.offset, 91);
        }
        other => panic!("expected ValueExpr, got {other:?}"),
    }

    assert_eq!(c.constraints.len(), 1);
    let pk = &c.constraints[0];
    assert_eq!(pk.offset, 97);
    assert_eq!(pk.tp, IndexDefType::PrimaryKey);
    assert!(pk.name.is_empty());
    assert_eq!(pk.keys.len(), 2);
    assert_eq!(pk.keys[0].column, cn("a"));
    assert_eq!(pk.keys[0].offset, 110);
    assert_eq!(pk.keys[1].column, cn("b"));
    assert_eq!(pk.keys[1].offset, 113);

    // BOOLEAN canonical 化为 BOOL（同一 AST），故只要求稳定不动点。
    let canonical = assert_reparse_stable(sql);
    assert_eq!(
        canonical,
        "CREATE TABLE IF NOT EXISTS t (a INT NOT NULL, b VARCHAR(10) DEFAULT 'x', c BOOL DEFAULT TRUE, PRIMARY KEY (a, b))"
    );
    assert_roundtrip(&canonical);

    // 列级 PK/UNIQUE 与负数默认值。
    let t = parse_ok("CREATE TABLE t (a INT PRIMARY KEY, b INT UNIQUE, c INT DEFAULT -1)");
    let c = only_create_table(&t);
    assert_eq!(opt(&c.cols[0], ColumnOptionType::PrimaryKey).unwrap().offset, 22);
    assert_eq!(opt(&c.cols[1], ColumnOptionType::UniqKey).unwrap().offset, 41);
    let d = opt(&c.cols[2], ColumnOptionType::DefaultValue).unwrap();
    assert_eq!(d.offset, 55);
    match d.expr.as_ref().unwrap() {
        Expr::UnaryOperationExpr(u) => {
            assert_eq!(u.offset, 63);
            match u.v.as_ref() {
                Expr::ValueExpr(v) => assert_eq!(v.value, Value::Int(1)),
                other => panic!("expected ValueExpr, got {other:?}"),
            }
        }
        other => panic!("expected UnaryOperationExpr, got {other:?}"),
    }
    assert_roundtrip("CREATE TABLE t (a INT PRIMARY KEY, b INT UNIQUE, c INT DEFAULT -1)");
}

#[test]
fn composite_primary_and_unique_keys() {
    let sql = "CREATE TABLE t (a INT, b VARCHAR(10), PRIMARY KEY (a), UNIQUE KEY (b))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert_eq!(c.cols.len(), 2);
    assert_eq!(c.constraints.len(), 2);
    let pk = &c.constraints[0];
    assert_eq!(pk.tp, IndexDefType::PrimaryKey);
    assert_eq!(pk.offset, 38);
    assert_eq!(pk.keys.len(), 1);
    assert_eq!(pk.keys[0].column, cn("a"));
    assert_eq!(pk.keys[0].offset, 51);
    let uq = &c.constraints[1];
    assert_eq!(uq.tp, IndexDefType::Uniq);
    assert_eq!(uq.offset, 55);
    assert_eq!(uq.keys[0].column, cn("b"));
    assert_eq!(uq.keys[0].offset, 67);
    assert_roundtrip(sql);

    // 复合主键 + 命名约束（canonical 为索引名形式 `PRIMARY KEY pk (…)`）。
    let sql = "CREATE TABLE t (a INT, b INT, PRIMARY KEY pk (a, b), UNIQUE KEY uk (b))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert_eq!(c.constraints[0].tp, IndexDefType::PrimaryKey);
    assert_eq!(c.constraints[0].name, "pk");
    assert_eq!(c.constraints[0].keys.len(), 2);
    assert_eq!(c.constraints[1].tp, IndexDefType::Uniq);
    assert_eq!(c.constraints[1].name, "uk");
    assert_roundtrip(sql);

    // `CONSTRAINT name …` 输入得到同一 name/类型（canonical 改写为索引名形式）。
    let t = parse_ok("CREATE TABLE t (a INT, b INT, CONSTRAINT pk PRIMARY KEY (a, b), UNIQUE KEY uk (b))");
    let c = only_create_table(&t);
    assert_eq!(c.constraints[0].tp, IndexDefType::PrimaryKey);
    assert_eq!(c.constraints[0].name, "pk");
    assert_eq!(c.constraints[1].name, "uk");
    assert_eq!(
        unparse(&t),
        "CREATE TABLE t (a INT, b INT, PRIMARY KEY pk (a, b), UNIQUE KEY uk (b))"
    );
}

#[test]
fn create_index_forms() {
    let t = parse_ok("CREATE UNIQUE INDEX u ON t (a, b)");
    let i = only_create_index(&t);
    assert_eq!(i.offset, 0);
    assert!(!i.if_not_exists);
    assert_eq!(i.index_name, "u");
    assert_eq!(i.table, tn("t"));
    assert_eq!(i.key_type, IndexKeyType::Unique);
    assert_eq!(i.index_part_specifications.len(), 2);
    assert_eq!(i.index_part_specifications[0].column, cn("a"));
    assert_eq!(i.index_part_specifications[0].offset, 28);
    assert_eq!(i.index_part_specifications[1].column, cn("b"));
    assert_eq!(i.index_part_specifications[1].offset, 31);
    assert!(!i.index_part_specifications[0].desc);
    assert_eq!(i.index_part_specifications[0].length, -1);
    assert_roundtrip("CREATE UNIQUE INDEX u ON t (a, b)");

    let t = parse_ok("CREATE INDEX IF NOT EXISTS i ON t (a(10) DESC)");
    let i = only_create_index(&t);
    assert!(i.if_not_exists);
    assert_eq!(i.key_type, IndexKeyType::None);
    assert_eq!(i.index_part_specifications[0].column, cn("a"));
    assert_eq!(i.index_part_specifications[0].length, 10);
    assert!(i.index_part_specifications[0].desc);
    assert_roundtrip("CREATE INDEX IF NOT EXISTS i ON t (a(10) DESC)");
}

#[test]
fn drop_table_and_view_forms() {
    let t = parse_ok("DROP TABLE IF EXISTS t1, t2");
    let d = only_drop_table(&t);
    assert_eq!(d.offset, 0);
    assert!(d.if_exists);
    assert!(!d.is_view);
    assert_eq!(d.tables, vec![tn("t1"), tn("t2")]);
    assert_roundtrip("DROP TABLE IF EXISTS t1, t2");

    let t = parse_ok("DROP TABLE t");
    let d = only_drop_table(&t);
    assert!(!d.if_exists);
    assert_eq!(d.tables, vec![tn("t")]);
    assert_roundtrip("DROP TABLE t");

    let t = parse_ok("DROP VIEW IF EXISTS v1, v2");
    let d = only_drop_table(&t);
    assert!(d.is_view);
    assert!(d.if_exists);
    assert_eq!(d.tables, vec![tn("v1"), tn("v2")]);
    assert_roundtrip("DROP VIEW IF EXISTS v1, v2");
}

#[test]
fn alter_table_add_and_drop_column() {
    let t = parse_ok("ALTER TABLE t ADD COLUMN a INT");
    let a = only_alter_table(&t);
    assert_eq!(a.offset, 0);
    assert_eq!(a.table, tn("t"));
    assert_eq!(a.specs.len(), 1);
    let s: &AlterTableSpec = &a.specs[0];
    assert_eq!(s.tp, AlterTableType::AddColumns);
    assert_eq!(s.offset, 14);
    assert!(!s.if_not_exists);
    assert_eq!(s.new_columns.len(), 1);
    assert_eq!(s.new_columns[0].name, cn("a"));
    assert_eq!(s.new_columns[0].offset, 25);
    assert_eq!(s.new_columns[0].tp.tp, FieldTypeTp::Long);
    assert_eq!(s.new_columns[0].tp.offset, 27);
    assert_roundtrip("ALTER TABLE t ADD COLUMN a INT");

    let t = parse_ok("ALTER TABLE t ADD COLUMN IF NOT EXISTS a INT");
    let s = &only_alter_table(&t).specs[0];
    assert!(s.if_not_exists);
    assert_roundtrip("ALTER TABLE t ADD COLUMN IF NOT EXISTS a INT");

    let t = parse_ok("ALTER TABLE t DROP COLUMN a");
    let a = only_alter_table(&t);
    let s = &a.specs[0];
    assert_eq!(s.tp, AlterTableType::DropColumn);
    assert_eq!(s.offset, 14);
    assert!(!s.if_exists);
    assert_eq!(s.old_column_name, Some(cn("a")));
    assert!(s.new_columns.is_empty());
    assert_roundtrip("ALTER TABLE t DROP COLUMN a");

    let t = parse_ok("ALTER TABLE t DROP COLUMN IF EXISTS a");
    assert!(only_alter_table(&t).specs[0].if_exists);
    assert_roundtrip("ALTER TABLE t DROP COLUMN IF EXISTS a");

    // 多条 spec：ADD + DROP。
    assert_roundtrip("ALTER TABLE t ADD COLUMN b INT, DROP COLUMN a");
}

#[test]
fn table_options_engine() {
    let t = parse_ok("CREATE TABLE t (a INT) ENGINE = InnoDB");
    let c = only_create_table(&t);
    assert_eq!(c.options.len(), 1);
    assert_eq!(c.options[0].offset, 23);
    assert_eq!(c.options[0].str_value, "InnoDB");
    assert_roundtrip("CREATE TABLE t (a INT) ENGINE = InnoDB");

    // 引号引擎名与裸标识符同值：canonical 裸写。
    let canonical = assert_reparse_stable("CREATE TABLE t (a INT) ENGINE = 'InnoDB'");
    assert_eq!(canonical, "CREATE TABLE t (a INT) ENGINE = InnoDB");
}

#[test]
fn ddl_negative_spans() {
    // (SQL, span start, span end)：锁定实测值，防止回归成静默接受。
    for (sql, start, end) in [
        // 缺少列定义右括号。
        ("CREATE TABLE t (a INT", 18, 21),
        // 列缺少类型。
        ("CREATE TABLE t (a)", 17, 18),
        // CREATE INDEX 缺少列。
        ("CREATE INDEX i ON t ()", 21, 22),
        // DROP TABLE 缺少表名。
        ("DROP TABLE", 5, 10),
        // ALTER TABLE ADD COLUMN 缺少定义。
        ("ALTER TABLE t ADD COLUMN", 18, 24),
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { span, .. }) => {
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn explicit_rejects_for_unsupported_ddl() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        (
            "CREATE TABLE t (a INT AUTO_INCREMENT)",
            "AUTO_INCREMENT column option",
            22,
            36,
        ),
        ("CREATE TABLE t (a INT COMMENT 'x')", "column comment", 22, 29),
        ("CREATE TABLE t (a INT CHECK (a > 0))", "CHECK constraint", 22, 27),
        (
            "CREATE TABLE t (a INT, FOREIGN KEY (a) REFERENCES t(b))",
            "FOREIGN KEY constraint",
            23,
            30,
        ),
        (
            "CREATE TABLE t (a INT GENERATED ALWAYS AS (a + 1))",
            "generated column",
            22,
            38,
        ),
        ("CREATE TABLE t (a INT COLLATE utf8_bin)", "column collation", 22, 29),
        (
            "CREATE TABLE t (a INT) ENGINE = InnoDB DEFAULT CHARSET = utf8",
            "table charset option",
            39,
            46,
        ),
        (
            "CREATE TABLE t (a INT) ENGINE = InnoDB COMMENT = 'x'",
            "table comment",
            39,
            46,
        ),
        (
            "CREATE TABLE t (a INT) PARTITION BY KEY (a)",
            "partition definition",
            23,
            32,
        ),
        (
            "CREATE TABLE t (a INT) SELECT 1",
            "CREATE TABLE ... SELECT",
            23,
            31,
        ),
        ("CREATE VIEW v AS SELECT 1", "CREATE VIEW statement", 0, 6),
        (
            "ALTER TABLE t ADD PRIMARY KEY (a)",
            "ALTER TABLE ADD constraint",
            14,
            17,
        ),
        ("ALTER TABLE t DROP PRIMARY KEY", "ALTER TABLE DROP PRIMARY KEY", 14, 18),
        ("ALTER TABLE t ADD (a INT)", "ALTER TABLE ADD (columns)", 14, 17),
        ("ALTER TABLE t", "empty ALTER TABLE", 0, 5),
        (
            "CREATE INDEX i ON t (a) USING BTREE",
            "index type (USING)",
            24,
            29,
        ),
        ("CREATE INDEX i ON t (a) COMMENT 'x'", "index option", 24, 35),
    ] {
        match parse(sql) {
            Err(ParseError::Unsupported { production: got, span }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn all_basic_column_types() {
    // INTEGER/BOOLEAN 与 INT/BOOL 同值；DECIMAL 的 flen/decimal 保留。
    let sql = "CREATE TABLE t (a INT, b INTEGER, c BIGINT, d VARCHAR(5), e TEXT, f BOOL, g BOOLEAN, h DECIMAL, i DECIMAL(10), j DECIMAL(10, 2))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    let tps: Vec<FieldTypeTp> = c.cols.iter().map(|col| col.tp.tp).collect();
    assert_eq!(
        tps,
        vec![
            FieldTypeTp::Long,
            FieldTypeTp::Long,
            FieldTypeTp::Longlong,
            FieldTypeTp::Varchar,
            FieldTypeTp::Blob,
            FieldTypeTp::Tiny,
            FieldTypeTp::Tiny,
            FieldTypeTp::NewDecimal,
            FieldTypeTp::NewDecimal,
            FieldTypeTp::NewDecimal,
        ]
    );
    assert_eq!(c.cols[3].tp.flen, 5);
    assert_eq!(c.cols[7].tp.flen, -1);
    assert_eq!(c.cols[7].tp.decimal, -1);
    assert_eq!(c.cols[8].tp.flen, 10);
    assert_eq!(c.cols[8].tp.decimal, -1);
    assert_eq!(c.cols[9].tp.flen, 10);
    assert_eq!(c.cols[9].tp.decimal, 2);

    // canonical：INTEGER→INT、BOOLEAN→BOOL。
    assert_reparse_stable(sql);
    assert_roundtrip(
        "CREATE TABLE t (a INT, b INT, c BIGINT, d VARCHAR(5), e TEXT, f BOOL, g BOOL, h DECIMAL, i DECIMAL(10), j DECIMAL(10, 2))",
    );

    // TEXT 的显示长度与 DEFAULT 函数/NULL。
    assert_roundtrip("CREATE TABLE t (a TEXT(10), b INT DEFAULT NULL, c VARCHAR(3) DEFAULT now())");
}

#[test]
fn ddl_keyword_tokens() {
    use dendro_parse::dialect::my::lexer::MyLexer;
    use dendro_parse::dialect::my::parser_gen::{
        add_, alter_, bigIntType_, boolType_, booleanType_, btree_, character_, charsetKwd_,
        check_, collate_, column_, comment_, constraint_, create_, decimalType_, defaultKwd_,
        drop_, engine_, exists_, foreign_, generated_, hash_, ifKwd_, index_, intType_,
        integerType_, not_, null_, primary_, references_, tableKwd_, textType_, unique_,
        varcharType_, view_,
    };

    let mut lx = MyLexer::new(
        "CREATE TABLE INDEX DROP IF EXISTS NOT NULL PRIMARY UNIQUE DEFAULT ALTER ADD COLUMN \
         VIEW INT INTEGER BIGINT VARCHAR TEXT BOOLEAN BOOL DECIMAL ENGINE CONSTRAINT FOREIGN \
         REFERENCES CHECK GENERATED ALWAYS AUTO_INCREMENT COMMENT CHARACTER CHARSET COLLATE \
         BTREE HASH",
    );
    let mut syms = Vec::new();
    while let Some(t) = lx.next_token() {
        syms.push(t.sym);
    }
    assert_eq!(
        syms,
        vec![
            create_, tableKwd_, index_, drop_, ifKwd_, exists_, not_, null_, primary_, unique_,
            defaultKwd_, alter_, add_, column_, view_, intType_, integerType_, bigIntType_,
            varcharType_, textType_, booleanType_, boolType_, decimalType_, engine_, constraint_,
            foreign_, references_, check_, generated_, dendro_parse::dialect::my::parser_gen::always_,
            dendro_parse::dialect::my::parser_gen::autoIncrement_, comment_, character_,
            charsetKwd_, collate_, btree_, hash_,
        ]
    );
}

#[test]
fn other_unsupported_ddl_forms_are_errors() {
    for sql in [
        "CREATE TABLE t (a TINYINT)",
        "CREATE TABLE t (a DATE)",
        "CREATE TABLE t (a INT UNSIGNED)",
        "CREATE TABLE t (a INT, b INT, INDEX (a - b))",
        "CREATE TABLE t (a INT) LIKE s",
        "CREATE UNIQUE INDEX u ON t ((a + 1))",
        "ALTER TABLE t MODIFY a INT",
        "ALTER TABLE t CHANGE a b INT",
        "ALTER TABLE t ENGINE = InnoDB",
        "DROP INDEX i ON t",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
}
