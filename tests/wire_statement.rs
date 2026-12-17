use dendro_parse::statement::{
    parse_statements, Dialect, Expr, Operation, Script, SelectItem, SetOpKind, Stmt, TableRef,
    Type, ValueDef,
};

fn op<'a>(script: &'a Script, expr: Expr) -> &'a Operation {
    match script.module.values[expr.0 as usize].def {
        ValueDef::Op { op, .. } => &script.module.ops[op.0 as usize],
        other => panic!("expected expression op, got {other:?}"),
    }
}

fn literal<'a>(script: &'a Script, expr: Expr) -> (&'a str, &'a str) {
    let op = op(script, expr);
    assert_eq!(op.name, "std.literal", "expected std.literal, got {op:?}");
    let kind = match op.attrs.get("kind") {
        Some(dendro_parse::statement::Attr::Str(v)) => v.as_str(),
        other => panic!("missing kind: {other:?}"),
    };
    let value = match op.attrs.get("value") {
        Some(dendro_parse::statement::Attr::Str(v)) => v.as_str(),
        other => panic!("missing value: {other:?}"),
    };
    (kind, value)
}

fn field_parts(script: &Script, expr: Expr) -> Vec<String> {
    let op = op(script, expr);
    assert_eq!(op.name, "std.field", "expected std.field, got {op:?}");
    let len = match op.attrs.get("part_len") {
        Some(dendro_parse::statement::Attr::Int(v)) => *v as usize,
        other => panic!("missing part_len: {other:?}"),
    };
    (0..len)
        .map(|i| match op.attrs.get(&format!("part.{i}.value")) {
            Some(dendro_parse::statement::Attr::Str(v)) => v.clone(),
            other => panic!("missing part.{i}: {other:?}"),
        })
        .collect()
}

fn assert_std_ir(script: &Script) {
    dendro_ir::verify(&script.module).expect("statement IR verifies");
    for op in &script.module.ops {
        assert!(
            op.name.starts_with("std."),
            "expression IR must use registered std ops, got {}",
            op.name
        );
    }
}

#[test]
fn pg_normalizes_crud_to_ir() {
    let script = parse_statements(
        "CREATE TABLE t (id INT PRIMARY KEY, name TEXT NOT NULL, n INT DEFAULT 7)",
        Dialect::Pg,
    )
    .expect("create");
    assert_std_ir(&script);
    assert_eq!(script.dialect, Dialect::Pg);
    match &script.statements[0] {
        Stmt::CreateTable(create) => {
            assert_eq!(create.name, "t");
            assert_eq!(create.columns.len(), 3);
            assert_eq!(create.columns[0].ty, Type::I32);
            assert!(!create.columns[0].nullable);
            assert_eq!(create.columns[1].ty, Type::Text);
            assert!(!create.columns[1].nullable);
            let (kind, value) = literal(&script, create.columns[2].default.unwrap());
            assert_eq!((kind, value), ("int", "7"));
            assert_eq!(create.primary_key, vec!["id".to_string()]);
        }
        other => panic!("expected create, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id, name) VALUES ($1, $2)",
        Dialect::Pg,
    )
    .expect("insert");
    assert_std_ir(&script);
    assert_eq!(script.params, 2);
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            assert_eq!(insert.table, "t");
            assert_eq!(insert.columns.as_deref(), Some(&["id".into(), "name".into()][..]));
            assert_eq!(literal(&script, insert.rows[0][0]), ("param", "0"));
            assert_eq!(literal(&script, insert.rows[0][1]), ("param", "1"));
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT id, name AS n FROM t WHERE id = $1 ORDER BY id DESC LIMIT 5 OFFSET 2",
        Dialect::Pg,
    )
    .expect("select");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(!q.distinct);
            assert_eq!(q.items.len(), 2);
            assert!(matches!(&q.items[1], SelectItem::Expr { alias: Some(a), .. } if a == "n"));
            assert!(matches!(&q.from, Some(TableRef::Table { name, .. }) if name == "t"));
            let filter = op(&script, q.filter.unwrap());
            assert_eq!(filter.name, "std.compare");
            assert_eq!(filter.operands.len(), 2);
            assert_eq!(field_parts(&script, filter.operands[0]), vec!["id".to_string()]);
            assert_eq!(literal(&script, filter.operands[1]), ("param", "0"));
            assert_eq!(q.order_by.len(), 1);
            assert!(q.order_by[0].desc);
            assert_eq!(literal(&script, q.limit.unwrap()), ("int", "5"));
            assert_eq!(literal(&script, q.offset.unwrap()), ("int", "2"));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("UPDATE t SET n = n + 1 WHERE id = 1", Dialect::Pg)
        .expect("update");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Update(update) => {
            assert_eq!(update.table, "t");
            assert_eq!(update.assignments.len(), 1);
            assert_eq!(update.assignments[0].0, "n");
            let rhs = op(&script, update.assignments[0].1);
            assert_eq!(rhs.name, "std.arith");
            assert_eq!(field_parts(&script, rhs.operands[0]), vec!["n".to_string()]);
            assert_eq!(literal(&script, rhs.operands[1]), ("int", "1"));
        }
        other => panic!("expected update, got {other:?}"),
    }

    let script = parse_statements("DELETE FROM t WHERE id = 1", Dialect::Pg).expect("delete");
    assert_std_ir(&script);
    assert!(matches!(&script.statements[0], Stmt::Delete(d) if d.table == "t"));

    for (sql, check) in [
        ("BEGIN", "begin"),
        ("COMMIT", "commit"),
        ("ROLLBACK", "rollback"),
    ] {
        let script = parse_statements(sql, Dialect::Pg).expect(sql);
        let got = match &script.statements[0] {
            Stmt::Begin => "begin",
            Stmt::Commit => "commit",
            Stmt::Rollback => "rollback",
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(got, check);
    }
}

#[test]
fn pg_normalizes_joins_group_and_returning_to_ir() {
    let script = parse_statements(
        "SELECT t.id, COUNT(*) AS c FROM t JOIN u ON t.id = u.id WHERE t.n BETWEEN 1 AND 5 GROUP BY t.id HAVING COUNT(*) > 0 ORDER BY t.id",
        Dialect::Pg,
    )
    .expect("query");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(matches!(q.from, Some(TableRef::Join { .. })));
            assert_eq!(q.group_by.len(), 1);
            assert!(q.having.is_some());
            assert!(q.filter.is_some());
            let names: Vec<&str> = script.module.ops.iter().map(|op| op.name.as_str()).collect();
            assert!(names.contains(&"std.function"));
            assert!(names.contains(&"std.between"));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id) VALUES (1) RETURNING id",
        Dialect::Pg,
    )
    .expect("returning");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Insert(insert) => assert_eq!(insert.returning.len(), 1),
        other => panic!("expected insert, got {other:?}"),
    }
}

#[test]
fn mysql_normalizes_crud_to_ir() {
    let script = parse_statements(
        "CREATE TABLE `t` (`id` INT PRIMARY KEY, `name` VARCHAR(20) NOT NULL, `n` INT DEFAULT 7)",
        Dialect::Mysql,
    )
    .expect("create");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::CreateTable(create) => {
            assert_eq!(create.name, "t");
            assert_eq!(create.columns.len(), 3);
            assert_eq!(create.columns[0].ty, Type::I32);
            assert!(!create.columns[0].nullable);
            assert_eq!(create.columns[1].ty, Type::Text);
            assert_eq!(literal(&script, create.columns[2].default.unwrap()), ("int", "7"));
            assert_eq!(create.primary_key, vec!["id".to_string()]);
        }
        other => panic!("expected create, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id, name) VALUES (?, ?)",
        Dialect::Mysql,
    )
    .expect("insert");
    assert_std_ir(&script);
    assert_eq!(script.params, 2);
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            assert_eq!(literal(&script, insert.rows[0][0]), ("param", "0"));
            assert_eq!(literal(&script, insert.rows[0][1]), ("param", "1"));
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT id, name AS n FROM t WHERE id = ? ORDER BY id DESC LIMIT 1, 5",
        Dialect::Mysql,
    )
    .expect("select");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert_eq!(q.items.len(), 2);
            assert_eq!(literal(&script, q.limit.unwrap()), ("int", "5"));
            assert_eq!(literal(&script, q.offset.unwrap()), ("int", "1"));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("UPDATE t SET n = n + 1 WHERE id = 1", Dialect::Mysql)
        .expect("update");
    assert_std_ir(&script);
    assert!(matches!(&script.statements[0], Stmt::Update(u) if u.table == "t"));
    let script = parse_statements("DELETE FROM t WHERE id = 1", Dialect::Mysql)
        .expect("delete");
    assert_std_ir(&script);
    assert!(matches!(&script.statements[0], Stmt::Delete(d) if d.table == "t"));
    let script = parse_statements("TRUNCATE TABLE t", Dialect::Mysql).expect("truncate");
    assert!(matches!(&script.statements[0], Stmt::Truncate { .. }));
}

#[test]
fn sqlite_and_duckdb_compatible_dialects_normalize_to_ir() {
    for dialect in [Dialect::Sqlite, Dialect::Duckdb] {
        let script = parse_statements(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL, n INTEGER DEFAULT 7)",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} create: {e}"));
        assert_std_ir(&script);
        assert_eq!(script.dialect, dialect);
        match &script.statements[0] {
            Stmt::CreateTable(create) => {
                assert_eq!(create.name, "t");
                assert_eq!(create.columns.len(), 3);
                assert_eq!(create.columns[0].ty, Type::I64);
                assert!(!create.columns[0].nullable);
                assert_eq!(create.columns[1].ty, Type::Text);
                assert_eq!(literal(&script, create.columns[2].default.unwrap()), ("int", "7"));
                assert_eq!(create.primary_key, vec!["id".to_string()]);
            }
            other => panic!("expected create, got {other:?}"),
        }

        let script = parse_statements(
            "INSERT INTO t (id, name) VALUES (?, ?) RETURNING id",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} insert: {e}"));
        assert_std_ir(&script);
        assert_eq!(script.params, 2);
        match &script.statements[0] {
            Stmt::Insert(insert) => {
                assert_eq!(literal(&script, insert.rows[0][0]), ("param", "0"));
                assert_eq!(literal(&script, insert.rows[0][1]), ("param", "1"));
                assert_eq!(insert.returning.len(), 1);
            }
            other => panic!("expected insert, got {other:?}"),
        }

        let script = parse_statements(
            "SELECT id, name AS n FROM t WHERE id = ? ORDER BY id DESC LIMIT 5",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} select: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Query(q) => {
                assert_eq!(q.items.len(), 2);
                assert_eq!(literal(&script, q.limit.unwrap()), ("int", "5"));
                assert!(q.order_by[0].desc);
            }
            other => panic!("expected query, got {other:?}"),
        }

        let script = parse_statements("UPDATE t SET n = n + 1 WHERE id = 1", dialect)
            .unwrap_or_else(|e| panic!("{dialect:?} update: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Update(update) => {
                assert_eq!(update.table, "t");
                assert_eq!(update.assignments.len(), 1);
                assert_eq!(op(&script, update.assignments[0].1).name, "std.arith");
            }
            other => panic!("expected update, got {other:?}"),
        }

        let script = parse_statements("DELETE FROM t WHERE id = 1", dialect)
            .unwrap_or_else(|e| panic!("{dialect:?} delete: {e}"));
        assert_std_ir(&script);
        assert!(matches!(&script.statements[0], Stmt::Delete(d) if d.table == "t"));
        let script = parse_statements("BEGIN", dialect).expect("begin");
        assert!(matches!(&script.statements[0], Stmt::Begin));
        let script = parse_statements("ROLLBACK", dialect).expect("rollback");
        assert!(
            matches!(&script.statements[0], Stmt::Rollback),
            "{dialect:?} ROLLBACK mapped to {:?}",
            script.statements
        );
        let script = parse_statements("COMMIT", dialect).expect("commit");
        assert!(matches!(&script.statements[0], Stmt::Commit));
    }
}

#[test]
fn sqlite_and_duckdb_cover_cte_subquery_setop_window() {
    for dialect in [Dialect::Sqlite, Dialect::Duckdb] {
        // CTE + recursive + set operation inside CTE.
        let script = parse_statements(
            "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 5) SELECT * FROM r",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} CTE: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Query(q) => {
                assert!(q.recursive);
                assert_eq!(q.with.len(), 1);
                assert_eq!(q.with[0].name, "r");
                assert_eq!(q.with[0].query.set_ops.len(), 1);
            }
            other => panic!("expected query, got {other:?}"),
        }

        // Subqueries: IN, scalar, EXISTS, and FROM subquery.
        let script = parse_statements(
            "SELECT a FROM t WHERE a IN (SELECT b FROM u) AND EXISTS (SELECT 1 FROM v)",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} subquery: {e}"));
        assert_std_ir(&script);
        assert!(script.subqueries.len() >= 2, "{dialect:?}: {:?}", script.subqueries);
        let names: Vec<&str> = script
            .module
            .ops
            .iter()
            .filter(|op| op.name == "std.function")
            .filter_map(|op| match op.attrs.get("name") {
                Some(dendro_parse::statement::Attr::Str(name)) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert!(names.iter().any(|n| *n == "__in_subquery"), "{names:?}");
        assert!(names.iter().any(|n| *n == "__exists_subquery"), "{names:?}");

        let script = parse_statements("SELECT (SELECT max(x) FROM u) AS m", dialect)
            .unwrap_or_else(|e| panic!("{dialect:?} scalar subquery: {e}"));
        assert_std_ir(&script);
        assert_eq!(script.subqueries.len(), 1);

        let script = parse_statements("SELECT * FROM (SELECT 1) AS sub", dialect)
            .unwrap_or_else(|e| panic!("{dialect:?} FROM subquery: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Query(q) => assert!(matches!(q.from, Some(TableRef::Subquery { .. }))),
            other => panic!("expected query, got {other:?}"),
        }

        // Set operations.
        let script = parse_statements(
            "SELECT 1 UNION ALL SELECT 2 EXCEPT SELECT 3",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} setop: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Query(q) => {
                assert_eq!(q.set_ops.len(), 2);
                assert_eq!(q.set_ops[0].kind, SetOpKind::Union);
                assert!(q.set_ops[0].all);
                assert_eq!(q.set_ops[1].kind, SetOpKind::Except);
            }
            other => panic!("expected query, got {other:?}"),
        }

        // Window functions: inline frame + named WINDOW clause.
        let script = parse_statements(
            "SELECT sum(x) OVER (PARTITION BY a ORDER BY b ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} window: {e}"));
        assert_std_ir(&script);
        let window_call = script
            .module
            .ops
            .iter()
            .find(|op| {
                op.name == "std.function"
                    && op.attrs.get("over_frame_mode")
                        == Some(&dendro_parse::statement::Attr::Str("rows".into()))
            })
            .unwrap_or_else(|| panic!("{dialect:?} missing window IR attrs"));
        assert_eq!(
            window_call.attrs.get("over_partition_len"),
            Some(&dendro_parse::statement::Attr::Int(1))
        );
        assert_eq!(
            window_call.attrs.get("over_order_len"),
            Some(&dendro_parse::statement::Attr::Int(1))
        );

        let script = parse_statements(
            "SELECT sum(x) OVER w FROM t WINDOW w AS (PARTITION BY a ORDER BY b)",
            dialect,
        )
        .unwrap_or_else(|e| panic!("{dialect:?} named window: {e}"));
        assert_std_ir(&script);
        match &script.statements[0] {
            Stmt::Query(q) => {
                assert_eq!(q.window_defs.len(), 1);
                assert_eq!(q.window_defs[0].name, "w");
                assert_eq!(q.window_defs[0].partition_by.len(), 1);
            }
            other => panic!("expected query, got {other:?}"),
        }
    }
}

#[test]
fn duckdb_extensions_map_to_statement_ast() {
    let script = parse_statements(
        "SELECT * EXCLUDE (a, b), * REPLACE (a + 1 AS a), * RENAME (a AS b) FROM t",
        Dialect::Duckdb,
    )
    .expect("star modifiers");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert_eq!(q.items.len(), 3);
            match &q.items[0] {
                SelectItem::Wildcard { exclude, .. } => assert_eq!(exclude, &["a", "b"]),
                other => panic!("expected wildcard, got {other:?}"),
            }
            match &q.items[1] {
                SelectItem::Wildcard { replace, .. } => {
                    assert_eq!(replace.len(), 1);
                    assert_eq!(replace[0].1, "a");
                    assert_eq!(op(&script, replace[0].0).name, "std.arith");
                }
                other => panic!("expected wildcard, got {other:?}"),
            }
            match &q.items[2] {
                SelectItem::Wildcard { rename, .. } => {
                    assert_eq!(rename, &[("a".to_string(), "b".to_string())])
                }
                other => panic!("expected wildcard, got {other:?}"),
            }
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT a, sum(b) FROM t GROUP BY a QUALIFY row_number() OVER (PARTITION BY a ORDER BY b) = 1",
        Dialect::Duckdb,
    )
    .expect("qualify");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(q.qualify.is_some());
            assert_eq!(q.group_by.len(), 1);
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT a FROM t PIVOT (sum(x) FOR y IN ('a', 'b'))",
        Dialect::Duckdb,
    )
    .expect("pivot");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => match &q.from {
            Some(TableRef::Pivot { clause, .. }) => {
                assert_eq!(clause.aggregates.len(), 1);
                assert_eq!(clause.for_columns.len(), 1);
                assert_eq!(clause.in_values.len(), 1);
                assert_eq!(clause.in_values[0].len(), 2);
            }
            other => panic!("expected pivot table ref, got {other:?}"),
        },
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT * FROM tbl UNPIVOT (v FOR k IN (a, b))",
        Dialect::Duckdb,
    )
    .expect("unpivot");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => assert!(matches!(q.from, Some(TableRef::Unpivot { .. }))),
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT a, sum(b) FROM t GROUP BY ALL ORDER BY ALL",
        Dialect::Duckdb,
    )
    .expect("group/order all");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(q.group_by_all);
            assert!(q.order_by_all);
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("FROM t SELECT a WHERE a > 1", Dialect::Duckdb)
        .expect("from-first");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(q.from.is_some());
            assert_eq!(q.items.len(), 1);
            assert!(q.filter.is_some());
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT DISTINCT ON (a) a, b FROM t ORDER BY a, b",
        Dialect::Duckdb,
    )
    .expect("distinct on");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(q.distinct);
            assert_eq!(q.distinct_on.len(), 1);
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("SELECT * FROM t LIMIT 10 PERCENT", Dialect::Duckdb)
        .expect("limit percent");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(q.limit_percent);
            assert_eq!(literal(&script, q.limit.unwrap()), ("int", "10"));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("SELECT TRY_CAST('x' AS INT)", Dialect::Duckdb)
        .expect("try_cast");
    assert_std_ir(&script);
    match &script.statements[0] {
        Stmt::Query(q) => {
            let expr = match &q.items[0] {
                SelectItem::Expr { expr, .. } => *expr,
                other => panic!("expected expr, got {other:?}"),
            };
            let cast = op(&script, expr);
            assert_eq!(cast.name, "std.cast");
            assert_eq!(
                cast.attrs.get("kind"),
                Some(&dendro_parse::statement::Attr::Str("try_cast".into()))
            );
        }
        other => panic!("expected query, got {other:?}"),
    }
}

#[test]
fn unsupported_constructs_fail_closed() {
    for (sql, dialect) in [
        ("SELECT * FROM t UNION SELECT * FROM u", Dialect::Pg),
        ("SELECT * FROM t UNION SELECT * FROM u", Dialect::Mysql),
        ("SELECT * FROM (SELECT 1) AS s", Dialect::Pg),
    ] {
        let err = parse_statements(sql, dialect).unwrap_err();
        assert!(
            matches!(err, dendro_parse::ParseError::Unsupported { .. }),
            "{sql}: {err}"
        );
    }
}

#[test]
fn duckdb_non_query_statement_families_are_structured() {
    let statements = [
        "ATTACH 'file.db' AS db (READ_ONLY)",
        "DETACH db",
        "COPY t TO 'out.csv' (FORMAT CSV, HEADER true, DELIMITER ',')",
        "COPY (SELECT * FROM t) TO 'out.parquet' (FORMAT PARQUET, COMPRESSION ZSTD)",
        "EXPORT DATABASE 'dir' (FORMAT PARQUET, COMPRESSION ZSTD)",
        "IMPORT DATABASE 'dir'",
        "LOAD httpfs",
        "INSTALL httpfs",
        "MERGE INTO t USING u ON t.id = u.id WHEN MATCHED THEN UPDATE SET a = u.a WHEN NOT MATCHED THEN INSERT VALUES (u.id, u.a)",
        "CREATE OR REPLACE TEMP TABLE IF NOT EXISTS t (a INTEGER PRIMARY KEY, b VARCHAR DEFAULT 'x', c INTEGER GENERATED ALWAYS AS (a + 1) STORED)",
        "CREATE TABLE t AS SELECT * FROM u",
        "CREATE TABLE t (a INT, b INT, PRIMARY KEY (a), UNIQUE (b), CHECK (a > 0), FOREIGN KEY (b) REFERENCES u(id))",
        "CREATE TABLE t (a STRUCT(x INT, y VARCHAR), b MAP(VARCHAR, INT), c INT[], d DECIMAL(10, 2), e TIMESTAMP WITH TIME ZONE)",
        "CREATE VIEW v AS SELECT * FROM t",
        "CREATE OR REPLACE VIEW v (a, b) AS SELECT 1, 2",
        "CREATE SEQUENCE s START 1 INCREMENT 1 MINVALUE 1 MAXVALUE 10 CYCLE",
        "CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy')",
        "CREATE TYPE mystruct AS STRUCT(a INT, b VARCHAR)",
        "CREATE MACRO add_one(x) AS x + 1",
        "CREATE MACRO add(a, b := 1) AS a + b",
        "CREATE MACRO tm(x) AS TABLE SELECT x",
        "CREATE INDEX idx ON t (a, b DESC)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx ON t (a)",
        "CREATE SCHEMA IF NOT EXISTS s",
        "CREATE SECRET s (TYPE S3, KEY_ID 'k', SECRET 's')",
        "CREATE TRIGGER tr BEFORE INSERT ON t FOR EACH ROW INSERT INTO u VALUES (1)",
        "ALTER TABLE t ADD COLUMN c INT DEFAULT 0",
        "ALTER TABLE t DROP COLUMN c",
        "ALTER TABLE t RENAME COLUMN a TO b",
        "ALTER TABLE t ALTER COLUMN a SET DEFAULT 1",
        "ALTER TABLE t ALTER COLUMN a TYPE BIGINT USING a::BIGINT",
        "ALTER VIEW v RENAME TO v2",
        "ALTER SEQUENCE s RENAME TO s2",
        "DROP TABLE IF EXISTS t CASCADE",
        "DROP VIEW v",
        "DROP SCHEMA s CASCADE",
        "DROP INDEX idx",
        "DROP SEQUENCE s",
        "DROP TYPE mood",
        "DROP TRIGGER tr ON t",
        "TRUNCATE t",
        "INSERT INTO t BY NAME SELECT * FROM u",
        "INSERT INTO t (a) VALUES (1) ON CONFLICT (a) DO UPDATE SET b = excluded.b WHERE t.a > 0 RETURNING a",
        "INSERT OR REPLACE INTO t VALUES (1, 2)",
        "UPDATE t SET (a, b) = (SELECT x, y FROM u) FROM u WHERE t.id = u.id",
        "DELETE FROM t USING u WHERE t.id = u.id RETURNING *",
        "SET threads = 4",
        "SET VARIABLE x = 42",
        "RESET threads",
        "PRAGMA table_info('t')",
        "PRAGMA version",
        "CALL pragma_version()",
        "DESCRIBE SELECT * FROM t",
        "SHOW TABLES",
        "SHOW ALL TABLES",
        "SHOW DATABASES",
        "SHOW t",
        "SUMMARIZE SELECT * FROM t",
        "EXPLAIN SELECT * FROM t",
        "EXPLAIN ANALYZE SELECT * FROM t",
        "EXPLAIN (FORMAT JSON) SELECT * FROM t",
        "PREPARE p AS SELECT * FROM t WHERE a = $1",
        "EXECUTE p(1)",
        "DEALLOCATE p",
        "START TRANSACTION READ ONLY",
        "USE memory",
        "USE db.schema",
        "CHECKPOINT",
        "VACUUM",
        "ANALYZE t",
        "COMMENT ON TABLE t IS 'hello'",
        "CREATE SECURE VIEW v2 AS SELECT * FROM t",
        "SET GLOBAL threads = 2",
        "SET SESSION threads TO 2",
        "SET LOCAL threads = 2",
        "SET TIME ZONE 'UTC'",
    ];
    for sql in statements {
        let script = parse_statements(sql, Dialect::Duckdb)
            .unwrap_or_else(|err| panic!("DuckDB statement should normalize `{sql}`: {err}"));
        assert_std_ir(&script);
        assert!(
            !script.statements.is_empty(),
            "statement produced no AST nodes: {sql}"
        );
    }

    // Spot-check structured fields for DuckDB DML extensions and Commands.
    let script = parse_statements(
        "INSERT INTO t BY NAME SELECT * FROM u",
        Dialect::Duckdb,
    )
    .expect("insert by name");
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            assert!(insert.by_name);
            assert!(insert.source.is_some());
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (a) VALUES (1) ON CONFLICT (a) DO UPDATE SET b = excluded.b WHERE t.a > 0 RETURNING a",
        Dialect::Duckdb,
    )
    .expect("on conflict");
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            let conflict = insert.on_conflict.as_ref().expect("conflict clause");
            assert_eq!(conflict.action, dendro_parse::statement::OnConflictAction::Update);
            assert_eq!(conflict.target, vec!["a".to_string()]);
            assert_eq!(conflict.assignments.len(), 1);
            assert!(conflict.where_expr.is_some());
            assert_eq!(insert.returning.len(), 1);
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "DELETE FROM t USING u WHERE t.id = u.id RETURNING *",
        Dialect::Duckdb,
    )
    .expect("delete using");
    match &script.statements[0] {
        Stmt::Delete(delete) => {
            assert_eq!(delete.using.len(), 1);
            assert!(delete.filter.is_some());
            assert_eq!(delete.returning.len(), 1);
        }
        other => panic!("expected delete, got {other:?}"),
    }

    for (sql, expected) in [
        ("ATTACH 'file.db' AS db", "ATTACH"),
        ("COPY t TO 'out.csv'", "COPY"),
        ("MERGE INTO t USING u ON t.id = u.id WHEN MATCHED THEN DELETE", "MERGE"),
        ("CREATE MACRO add_one(x) AS x + 1", "CREATE MACRO"),
        ("CREATE TYPE mood AS ENUM ('sad')", "CREATE TYPE"),
        ("CREATE SEQUENCE s", "CREATE SEQUENCE"),
        ("ALTER TABLE t ADD COLUMN c INT", "ALTER TABLE"),
        ("SHOW TABLES", "SHOW"),
        ("EXPLAIN SELECT 1", "EXPLAIN"),
    ] {
        let script = parse_statements(sql, Dialect::Duckdb).unwrap_or_else(|e| panic!("{sql}: {e}"));
        match &script.statements[0] {
            Stmt::Command(command) => assert_eq!(command.kind, expected, "{sql}"),
            other => panic!("expected command for {sql}, got {other:?}"),
        }
    }
}
