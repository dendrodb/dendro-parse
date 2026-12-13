//! MySQL DDL/类型片 golden：列选项（`AUTO_INCREMENT`/`UNSIGNED`/`ZEROFILL`/
//! 整数显示宽度）、列/表 `CHECK`、`ALTER TABLE … ADD PRIMARY KEY`、
//! `CREATE [OR REPLACE] VIEW`、CTAS（`CREATE TABLE … [AS] SELECT`）、
//! 类型名白名单矩阵（整数/字符串/二进制/浮点/时间族）与
//! `CAST(expr AS BINARY|[VAR]BINARY|CHAR[(n)])`。
//!
//! 两类断言：
//! - [`assert_roundtrip`]：**canonical 输入**——unparse 逐字节重建，且
//!   `parse → unparse → parse` 的 AST（含字节 offset）逐字段同构；
//! - [`assert_reparse_stable`]：**非 canonical 输入**（别名/等价拼写/属性
//!   归一，如 `INTEGER→INT`、`REAL→DOUBLE`、`TINYINT(1)→BOOL`、`AS` 省略）
//!   ——unparse 是稳定不动点，不要求首次 AST 与规范形相同（字节长度变化会
//!   移动后续节点 offset，见 docs 的 canonical 口径）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（§3.14 DDL 类型片）。

use dendro_parse::dialect::my::ast::{
    AlterTableSpec, AlterTableStmt, AlterTableType, ColumnDef, ColumnOptionType, CreateTableStmt,
    CreateViewStmt, Expr, FieldTypeTp, IndexDefType, ParseTree, ResultSetNode, Statement, Value,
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
        Statement::CreateTable(c) => c,
        other => panic!("expected CreateTable, got {other:?}"),
    }
}

fn only_create_view(tree: &ParseTree) -> &CreateViewStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::CreateView(v) => v,
        other => panic!("expected CreateView, got {other:?}"),
    }
}

fn only_alter(tree: &ParseTree) -> &AlterTableStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::AlterTable(a) => a,
        other => panic!("expected AlterTable, got {other:?}"),
    }
}

/// canonical 输入：unparse 逐字节重建 + 再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
    assert_eq!(unparse(&b), text, "unparse is not idempotent for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    assert_eq!(unparse(&b), text, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text), "canonical AST unstable for {sql:?}");
    text
}

fn opt(c: &ColumnDef, tp: ColumnOptionType) -> Option<&dendro_parse::dialect::my::ast::ColumnOption> {
    c.options.iter().find(|o| o.tp == tp)
}

fn expr_is_gt_zero(e: &Expr) -> bool {
    match e {
        Expr::BinaryOperationExpr(b) => {
            matches!(&*b.r, Expr::ValueExpr(v) if v.value == Value::Int(0))
        }
        _ => false,
    }
}

#[test]
fn column_options_auto_increment_and_numeric_modifiers() {
    // AUTO_INCREMENT
    let t = parse_ok("CREATE TABLE t (a INT AUTO_INCREMENT)");
    let c = only_create_table(&t);
    let a = &c.cols[0];
    let ai = opt(a, ColumnOptionType::AutoIncrement).expect("AUTO_INCREMENT option");
    assert_eq!(ai.offset, 22, "AUTO_INCREMENT offset");
    assert!(ai.expr.is_none());
    assert_roundtrip("CREATE TABLE t (a INT AUTO_INCREMENT)");

    // AUTO_INCREMENT 与 PRIMARY KEY 的输入顺序保留。
    assert_roundtrip("CREATE TABLE t (a INT AUTO_INCREMENT PRIMARY KEY)");

    // UNSIGNED
    let t = parse_ok("CREATE TABLE t (a INT UNSIGNED)");
    let c = only_create_table(&t);
    assert!(c.cols[0].tp.unsigned);
    assert!(!c.cols[0].tp.zerofill);
    assert_eq!(c.cols[0].tp.flen, -1);
    assert_roundtrip("CREATE TABLE t (a INT UNSIGNED)");

    // 整数显示宽度 + UN/SIGNED 组合。
    let t = parse_ok("CREATE TABLE t (a INT(11) UNSIGNED ZEROFILL)");
    let c = only_create_table(&t);
    assert_eq!(c.cols[0].tp.flen, 11, "display width");
    assert!(c.cols[0].tp.unsigned);
    assert!(c.cols[0].tp.zerofill);
    assert_roundtrip("CREATE TABLE t (a INT(11) UNSIGNED ZEROFILL)");
    assert_roundtrip("CREATE TABLE t (a INT(11))");

    // ZEROFILL 隐含 UNSIGNED（上游 FieldOpt 语义），canonical 显式补 UNSIGNED。
    let canonical = assert_reparse_stable("CREATE TABLE t (a INT ZEROFILL)");
    assert_eq!(canonical, "CREATE TABLE t (a INT UNSIGNED ZEROFILL)");
    let parsed = parse_ok(&canonical);
    assert!(only_create_table(&parsed).cols[0].tp.unsigned);
    // SIGNED 是默认符号，不改变 AST（canonical 省略）。
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a INT SIGNED)"),
        "CREATE TABLE t (a INT)"
    );
}

#[test]
fn check_constraints_column_and_table() {
    // 列级 CHECK
    let t = parse_ok("CREATE TABLE t (a INT CHECK (a > 0))");
    let c = only_create_table(&t);
    let chk = opt(&c.cols[0], ColumnOptionType::Check).expect("CHECK option");
    assert!(chk.enforced, "default ENFORCED");
    assert_eq!(chk.constraint_name, "");
    assert_eq!(chk.offset, 22, "CHECK offset");
    assert!(expr_is_gt_zero(chk.expr.as_ref().expect("check expr")));
    assert_roundtrip("CREATE TABLE t (a INT CHECK (a > 0))");

    // 命名列级 CHECK
    let t = parse_ok("CREATE TABLE t (a INT CONSTRAINT ck CHECK (a > 0))");
    let chk = opt(&only_create_table(&t).cols[0], ColumnOptionType::Check).expect("CHECK");
    assert_eq!(chk.constraint_name, "ck");
    assert_roundtrip("CREATE TABLE t (a INT CONSTRAINT ck CHECK (a > 0))");

    // NOT ENFORCED
    let t = parse_ok("CREATE TABLE t (a INT CHECK (a > 0) NOT ENFORCED)");
    let chk = opt(&only_create_table(&t).cols[0], ColumnOptionType::Check).expect("CHECK");
    assert!(!chk.enforced);
    assert_roundtrip("CREATE TABLE t (a INT CHECK (a > 0) NOT ENFORCED)");

    // `CHECK (…) NOT NULL` 展开为 CHECK + NOT NULL 两个选项。
    let t = parse_ok("CREATE TABLE t (a INT CHECK (a > 0) NOT NULL)");
    let c = only_create_table(&t);
    assert!(opt(&c.cols[0], ColumnOptionType::Check).is_some());
    assert!(opt(&c.cols[0], ColumnOptionType::NotNull).is_some());
    assert_roundtrip("CREATE TABLE t (a INT CHECK (a > 0) NOT NULL)");

    // 表级 CHECK（进入 constraints，`IndexDefType::Check`）。
    let t = parse_ok("CREATE TABLE t (a INT, CHECK (a > 0))");
    let c = only_create_table(&t);
    assert_eq!(c.constraints.len(), 1);
    let con = &c.constraints[0];
    assert_eq!(con.tp, IndexDefType::Check);
    assert_eq!(con.name, "");
    assert!(con.enforced);
    assert_eq!(con.offset, 23, "table CHECK offset");
    assert!(expr_is_gt_zero(con.expr.as_ref().expect("check expr")));
    assert_roundtrip("CREATE TABLE t (a INT, CHECK (a > 0))");

    let t = parse_ok("CREATE TABLE t (a INT, CONSTRAINT ck CHECK (a > 0))");
    let con = &only_create_table(&t).constraints[0];
    assert_eq!(con.tp, IndexDefType::Check);
    assert_eq!(con.name, "ck");
    assert_roundtrip("CREATE TABLE t (a INT, CONSTRAINT ck CHECK (a > 0))");

    assert_roundtrip("CREATE TABLE t (a INT, CHECK (a > 0) NOT ENFORCED)");
}

#[test]
fn alter_table_add_primary_key_and_constraints() {
    let t = parse_ok("ALTER TABLE t ADD PRIMARY KEY (a)");
    let a = only_alter(&t);
    assert_eq!(a.specs.len(), 1);
    let spec: &AlterTableSpec = &a.specs[0];
    assert_eq!(spec.tp, AlterTableType::AddConstraint);
    let con = spec.constraint.as_ref().expect("constraint");
    assert_eq!(con.tp, IndexDefType::PrimaryKey);
    assert_eq!(con.keys.len(), 1);
    assert_eq!(con.keys[0].column.name, "a");
    assert_eq!(spec.offset, 14, "ADD offset");
    assert_roundtrip("ALTER TABLE t ADD PRIMARY KEY (a)");

    assert_roundtrip("ALTER TABLE t ADD UNIQUE KEY uk (a)");

    // 命名 PK：`CONSTRAINT pk PRIMARY KEY (a)` 规范化成索引名形态；
    // offset 随名字位置移动，故只要求规范形不动点。
    assert_eq!(
        assert_reparse_stable("ALTER TABLE t ADD CONSTRAINT pk PRIMARY KEY (a)"),
        "ALTER TABLE t ADD PRIMARY KEY pk (a)"
    );

    assert_roundtrip("ALTER TABLE t ADD CONSTRAINT ck CHECK (a > 0)");
}

#[test]
fn create_view_forms() {
    // CREATE VIEW v AS SELECT 1
    let t = parse_ok("CREATE VIEW v AS SELECT 1");
    let v = only_create_view(&t);
    assert_eq!(v.offset, 0);
    assert!(!v.or_replace);
    assert_eq!(v.view_name.name, "v");
    assert!(v.cols.is_empty());
    assert!(v.check_option.is_none());
    match &*v.select {
        ResultSetNode::Select(sel) => {
            assert_eq!(sel.fields.fields.len(), 1);
            assert!(!sel.is_in_braces);
        }
        other => panic!("expected Select, got {other:?}"),
    }
    assert_roundtrip("CREATE VIEW v AS SELECT 1");

    // OR REPLACE
    let t = parse_ok("CREATE OR REPLACE VIEW v AS SELECT 1");
    assert!(only_create_view(&t).or_replace);
    assert_roundtrip("CREATE OR REPLACE VIEW v AS SELECT 1");

    // 列清单
    let t = parse_ok("CREATE VIEW v (a, b) AS SELECT 1, 2");
    let v = only_create_view(&t);
    assert_eq!(v.cols, vec!["a".to_string(), "b".to_string()]);
    assert_roundtrip("CREATE VIEW v (a, b) AS SELECT 1, 2");

    // 集合运算与 FROM/WHERE
    match &*only_create_view(&parse_ok("CREATE VIEW v AS SELECT 1 UNION SELECT 2")).select {
        ResultSetNode::SetOpr(_) => {}
        other => panic!("expected SetOpr, got {other:?}"),
    }
    assert_roundtrip("CREATE VIEW v AS SELECT 1 UNION SELECT 2");
    assert_roundtrip("CREATE VIEW v AS SELECT a FROM t WHERE a > 0");

    // 括号 SELECT：`SubSelect` 臂置 is_in_braces。
    let t = parse_ok("CREATE VIEW v AS (SELECT 1)");
    match &*only_create_view(&t).select {
        ResultSetNode::Select(sel) => assert!(sel.is_in_braces),
        other => panic!("expected Select, got {other:?}"),
    }
    assert_roundtrip("CREATE VIEW v AS (SELECT 1)");
}

#[test]
fn ctas_forms() {
    // 显式列定义 + 无 AS 的 CTAS。
    let t = parse_ok("CREATE TABLE t (a INT) SELECT 1");
    let c = only_create_table(&t);
    assert_eq!(c.cols.len(), 1);
    let sel_off = match c.select.as_deref() {
        Some(ResultSetNode::Select(sel)) => {
            assert!(!sel.is_in_braces);
            match &sel.fields.fields[0].expr {
                Some(Expr::ValueExpr(v)) => v.offset,
                other => panic!("unexpected field {other:?}"),
            }
        }
        other => panic!("expected CTAS select, got {other:?}"),
    };
    assert_eq!(sel_off, 30, "SELECT 1 value offset");
    assert_roundtrip("CREATE TABLE t (a INT) SELECT 1");

    // AS 省略（canonical 不写 AS）。
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a INT) AS SELECT 1"),
        "CREATE TABLE t (a INT) SELECT 1"
    );
    assert_roundtrip("CREATE TABLE t SELECT 1");

    // 括号 SELECT 保留括号与 is_in_braces。
    let t = parse_ok("CREATE TABLE t (a INT) (SELECT 1)");
    match only_create_table(&t).select.as_deref() {
        Some(ResultSetNode::Select(sel)) => assert!(sel.is_in_braces),
        other => panic!("expected Select, got {other:?}"),
    }
    assert_roundtrip("CREATE TABLE t (a INT) (SELECT 1)");

    // 选项在 SELECT 前（语法顺序）。
    assert_roundtrip("CREATE TABLE t (a INT) ENGINE = InnoDB SELECT 1");

    // 集合运算 CTAS
    match only_create_table(&parse_ok("CREATE TABLE t SELECT 1 UNION SELECT 2"))
        .select
        .as_deref()
    {
        Some(ResultSetNode::SetOpr(_)) => {}
        other => panic!("expected SetOpr, got {other:?}"),
    }
    assert_roundtrip("CREATE TABLE t SELECT 1 UNION SELECT 2");
}

#[test]
fn type_matrix_integers_strings_binary_floats_times() {
    // 整数族 + 显示宽度 + UNSIGNED
    let sql = "CREATE TABLE t (a TINYINT, b SMALLINT, c MEDIUMINT, d INT, e INTEGER, f BIGINT, g INT(11), h INT UNSIGNED, i BIGINT UNSIGNED)";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    let tps: Vec<FieldTypeTp> = c.cols.iter().map(|col| col.tp.tp).collect();
    assert_eq!(
        tps,
        vec![
            FieldTypeTp::Tiny,
            FieldTypeTp::Short,
            FieldTypeTp::Int24,
            FieldTypeTp::Long,
            FieldTypeTp::Long,
            FieldTypeTp::Longlong,
            FieldTypeTp::Long,
            FieldTypeTp::Long,
            FieldTypeTp::Longlong,
        ]
    );
    assert_eq!(c.cols[6].tp.flen, 11);
    assert!(c.cols[7].tp.unsigned);
    assert!(c.cols[8].tp.unsigned);
    // INTEGER 归一到 INT。
    assert_eq!(
        assert_reparse_stable(sql),
        "CREATE TABLE t (a TINYINT, b SMALLINT, c MEDIUMINT, d INT, e INT, f BIGINT, g INT(11), h INT UNSIGNED, i BIGINT UNSIGNED)"
    );

    // MySQL 同义别名
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a MIDDLEINT, b INT4, c INT8)"),
        "CREATE TABLE t (a MEDIUMINT, b INT, c BIGINT)"
    );

    // 定点/浮点族
    let sql = "CREATE TABLE t (a DECIMAL, b DECIMAL(10), c DECIMAL(10, 2), d NUMERIC(8, 3))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert!(c.cols.iter().all(|col| col.tp.tp == FieldTypeTp::NewDecimal));
    assert_eq!(c.cols[0].tp.flen, -1);
    assert_eq!(c.cols[0].tp.decimal, -1);
    assert_eq!(c.cols[2].tp.flen, 10);
    assert_eq!(c.cols[2].tp.decimal, 2);
    assert_eq!(c.cols[3].tp.flen, 8);
    assert_eq!(c.cols[3].tp.decimal, 3);
    // NUMERIC → DECIMAL
    assert_eq!(
        assert_reparse_stable(sql),
        "CREATE TABLE t (a DECIMAL, b DECIMAL(10), c DECIMAL(10, 2), d DECIMAL(8, 3))"
    );

    let t = parse_ok("CREATE TABLE t (a FLOAT, b FLOAT(10, 2), c DOUBLE, d DOUBLE(10))");
    let c = only_create_table(&t);
    let tps: Vec<FieldTypeTp> = c.cols.iter().map(|col| col.tp.tp).collect();
    assert_eq!(
        tps,
        vec![
            FieldTypeTp::Float,
            FieldTypeTp::Float,
            FieldTypeTp::Double,
            FieldTypeTp::Double
        ]
    );
    assert_eq!(c.cols[1].tp.flen, 10);
    assert_eq!(c.cols[1].tp.decimal, 2);
    // FLOAT(p) 无小数位：flen 归一为 UnspecifiedLength；p>24 改判 DOUBLE。
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a FLOAT(10), b FLOAT(30), c FLOAT(10, 2))"),
        "CREATE TABLE t (a FLOAT, b DOUBLE, c FLOAT(10, 2))"
    );
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a REAL, b DOUBLE PRECISION)"),
        "CREATE TABLE t (a DOUBLE, b DOUBLE)"
    );

    // 字符串/二进制族：canonical 用 `binary` 区分 CHAR/BINARY、TEXT/BLOB。
    let sql = "CREATE TABLE t (a CHAR, b CHAR(5), c VARCHAR(10), d TEXT, e TEXT(10), f TINYTEXT, g MEDIUMTEXT, h LONGTEXT, i BINARY, j BINARY(4), k VARBINARY(8), l BLOB, m TINYBLOB, n MEDIUMBLOB, o LONGBLOB)";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    let tps: Vec<FieldTypeTp> = c.cols.iter().map(|col| col.tp.tp).collect();
    assert_eq!(
        tps,
        vec![
            FieldTypeTp::String,
            FieldTypeTp::String,
            FieldTypeTp::Varchar,
            FieldTypeTp::Blob,
            FieldTypeTp::Blob,
            FieldTypeTp::TinyBlob,
            FieldTypeTp::MediumBlob,
            FieldTypeTp::LongBlob,
            FieldTypeTp::String,
            FieldTypeTp::String,
            FieldTypeTp::Varchar,
            FieldTypeTp::Blob,
            FieldTypeTp::TinyBlob,
            FieldTypeTp::MediumBlob,
            FieldTypeTp::LongBlob,
        ]
    );
    let bins: Vec<bool> = c.cols.iter().map(|col| col.tp.binary).collect();
    assert_eq!(
        bins,
        vec![
            false, false, false, false, false, false, false, false, true, true, true, true, true,
            true, true
        ]
    );
    assert_eq!(c.cols[1].tp.flen, 5);
    assert_eq!(c.cols[8].tp.flen, -1, "BINARY without length");
    assert_eq!(c.cols[9].tp.flen, 4);
    assert_roundtrip(sql);

    // 时间族（fsp 进 decimal，flen 按上游宽度公式）。
    let sql = "CREATE TABLE t (a DATE, b DATETIME, c DATETIME(3), d TIMESTAMP, e TIMESTAMP(6), f TIME, g TIME(2))";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    let tps: Vec<FieldTypeTp> = c.cols.iter().map(|col| col.tp.tp).collect();
    assert_eq!(
        tps,
        vec![
            FieldTypeTp::Date,
            FieldTypeTp::Datetime,
            FieldTypeTp::Datetime,
            FieldTypeTp::Timestamp,
            FieldTypeTp::Timestamp,
            FieldTypeTp::Duration,
            FieldTypeTp::Duration,
        ]
    );
    assert_eq!((c.cols[1].tp.flen, c.cols[1].tp.decimal), (19, -1));
    assert_eq!((c.cols[2].tp.flen, c.cols[2].tp.decimal), (23, 3));
    assert_eq!((c.cols[3].tp.flen, c.cols[3].tp.decimal), (19, -1));
    assert_eq!((c.cols[4].tp.flen, c.cols[4].tp.decimal), (26, 6));
    assert_eq!((c.cols[5].tp.flen, c.cols[5].tp.decimal), (10, -1));
    assert_eq!((c.cols[6].tp.flen, c.cols[6].tp.decimal), (13, 2));
    assert_roundtrip(sql);

    // BOOL/BOOLEAN 同构（TypeTiny + flen 1）；TINYINT 无宽度仍是 TINYINT。
    let t = parse_ok("CREATE TABLE t (a BOOL, b BOOLEAN, c TINYINT)");
    let c = only_create_table(&t);
    assert!(c.cols.iter().all(|col| col.tp.tp == FieldTypeTp::Tiny));
    assert_eq!(c.cols[0].tp.flen, 1);
    assert_eq!(c.cols[1].tp.flen, 1);
    assert_eq!(c.cols[2].tp.flen, -1);
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t (a BOOLEAN, b TINYINT(1), c TINYINT)"),
        "CREATE TABLE t (a BOOL, b BOOL, c TINYINT)"
    );
}

#[test]
fn cast_binary_and_char_targets() {
    for (sql, tp, flen) in [
        ("SELECT CAST(a AS BINARY)", FieldTypeTp::VarString, -1),
        ("SELECT CAST(a AS BINARY(10))", FieldTypeTp::String, 10),
        ("SELECT CAST(a AS CHAR)", FieldTypeTp::VarString, -1),
        ("SELECT CAST(a AS CHAR(5))", FieldTypeTp::String, 5),
    ] {
        let t = parse_ok(sql);
        let e = match &t.stmts[0] {
            Statement::Select(sel) => &sel.fields.fields[0],
            other => panic!("expected Select, got {other:?}"),
        };
        let c = match e.expr.as_ref().expect("expr") {
            Expr::FuncCastExpr(c) => c,
            other => panic!("expected FuncCastExpr for {sql}, got {other:?}"),
        };
        assert_eq!(c.tp.tp, tp, "type for {sql}");
        assert_eq!(c.tp.flen, flen, "flen for {sql}");
        assert_eq!(c.tp.binary, sql.contains("BINARY"), "binary flag for {sql}");
        assert_roundtrip(sql);
    }
}

#[test]
fn explicit_rejects_for_exotic_types_and_forms() {
    for (sql, production, start, end) in [
        ("CREATE TABLE t (a ENUM('a', 'b'))", "ENUM type", 18, 22),
        ("CREATE TABLE t (a SET('a', 'b'))", "SET type", 18, 21),
        ("CREATE TABLE t (a JSON)", "JSON type", 18, 22),
        ("CREATE TABLE t (a BIT)", "BIT type", 18, 21),
        ("CREATE TABLE t (a YEAR)", "YEAR type", 18, 22),
        ("CREATE TABLE t (a VECTOR(3))", "VECTOR type", 18, 24),
        (
            "CREATE TABLE t (a CHAR BINARY)",
            "charset/binary type option",
            23,
            30,
        ),
        (
            "CREATE TABLE t (a INT) PARTITION BY KEY (a)",
            "partition definition",
            23,
            32,
        ),
        // `CAST(a AS FLOAT/DOUBLE/JSON)` 自算术补全片起已直译（见
        // `tests/my_arith_cast_roundtrip.rs`）。
        (
            "SELECT CAST(a AS VECTOR(3))",
            "CAST target type (VECTOR)",
            17,
            23,
        ),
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

    // 视图修饰：DDL 剩余片起 `ALGORITHM`/`SQL SECURITY` 直译（正例见
    // `my_dml_ddl_rest_roundtrip.rs`）；`DEFINER` 与 CHECK OPTION 非
    // CASCADED 形态仍拒绝（DEFINER 是 Unsupported、其余是 Syntax）。
    for sql in [
        // `DEFINER = CURRENT_USER` 走到 ViewDefiner 的显式拒绝臂（引号
        // user@host 形态会被词法层 `@'...'` 拒绝拦截，见 docs §7）。
        "CREATE DEFINER = CURRENT_USER VIEW v AS SELECT 1",
        "CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION",
        "SELECT CAST(a AS BIT)",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }

    // 其它 DDL 扩展仍显式拒绝（`CREATE TABLE … LIKE`/`MODIFY` 转直译）。
    for sql in [
        "CREATE TABLE t (a INT) IGNORE SELECT 1",
        "CREATE UNIQUE INDEX u ON t ((a + 1))",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
}

#[test]
fn ddl_type_keyword_tokens() {
    use dendro_parse::dialect::my::lexer::MyLexer;
    use dendro_parse::dialect::my::parser_gen::{
        autoIncrement_, binaryType_, bitType_, blobType_, booleanType_, boolType_, check_,
        doubleType_, enforced_, enum_, fixed_, float4Type_, float8Type_, floatType_,
        int1Type_, int8Type_, jsonType_, longblobType_, longtextType_, mediumIntType_,
        mediumblobType_, mediumtextType_, middleIntType_, numericType_, or_, precisionType_,
        primary_, realType_, smallIntType_, tinyIntType_, tinyblobType_, tinytextType_,
        unsigned_, varbinaryType_, vectorType_, view_, yearType_, zerofill_,
    };

    let mut lx = MyLexer::new(
        "TINYINT SMALLINT MEDIUMINT MIDDLEINT INT1 INT8 NUMERIC FIXED FLOAT REAL PRECISION \
         DOUBLE FLOAT4 FLOAT8 BINARY VARBINARY TINYBLOB BLOB MEDIUMBLOB LONGBLOB TINYTEXT \
         MEDIUMTEXT LONGTEXT ZEROFILL ENFORCED ENUM JSON BIT YEAR VECTOR AUTO_INCREMENT CHECK \
         UNSIGNED PRIMARY VIEW OR BOOLEAN BOOL",
    );
    let mut syms = Vec::new();
    while let Some(t) = lx.next_token() {
        syms.push(t.sym);
    }
    assert_eq!(
        syms,
        vec![
            tinyIntType_,
            smallIntType_,
            mediumIntType_,
            middleIntType_,
            int1Type_,
            int8Type_,
            numericType_,
            fixed_,
            floatType_,
            realType_,
            precisionType_,
            doubleType_,
            float4Type_,
            float8Type_,
            binaryType_,
            varbinaryType_,
            tinyblobType_,
            blobType_,
            mediumblobType_,
            longblobType_,
            tinytextType_,
            mediumtextType_,
            longtextType_,
            zerofill_,
            enforced_,
            enum_,
            jsonType_,
            bitType_,
            yearType_,
            vectorType_,
            autoIncrement_,
            check_,
            unsigned_,
            primary_,
            view_,
            or_,
            booleanType_,
            boolType_,
        ]
    );

    // 非保留类型名/修饰经 `UnReservedKeyword` 仍是标识符；`TINYINT` 等
    // MySQL 保留字裸写为列名是语法错误（反引号可用）。
    // `date/time/timestamp/text` 是非保留字但属 canonical 关键字集（unparse
    // 反引号化）；其余非保留类型名裸写。
    assert_roundtrip("SELECT `date`, `time`, `timestamp`, `text`, enforced, json, year, bit FROM t");
    for sql in [
        "SELECT tinyint",
        "SELECT binary",
        "SELECT blob",
        "SELECT float",
    ] {
        assert!(
            matches!(parse(sql), Err(ParseError::Syntax { .. })),
            "expected syntax error for {sql:?}"
        );
    }
}
