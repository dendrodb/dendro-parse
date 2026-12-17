use dendro_parse::statement::{
    parse_statements, Dialect, Expr, Operation, Script, SelectItem, Stmt, TableRef, Type,
    ValueDef,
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
    }
}

#[test]
fn duckdb_native_syntax_is_explicitly_unsupported() {
    let err = parse_statements("SELECT * EXCLUDE (a) FROM t", Dialect::Duckdb).unwrap_err();
    assert!(
        matches!(err, dendro_parse::ParseError::Unsupported { .. }),
        "unexpected error: {err}"
    );
}

#[test]
fn unsupported_constructs_fail_closed() {
    for (sql, dialect) in [
        ("SELECT * FROM t UNION SELECT * FROM u", Dialect::Pg),
        ("SELECT * FROM t UNION SELECT * FROM u", Dialect::Mysql),
        ("SELECT * FROM t UNION SELECT * FROM u", Dialect::Sqlite),
        ("SELECT * FROM (SELECT 1) AS s", Dialect::Pg),
        ("SELECT * FROM t WHERE x IN (SELECT x FROM u)", Dialect::Sqlite),
    ] {
        let err = parse_statements(sql, dialect).unwrap_err();
        assert!(
            matches!(err, dendro_parse::ParseError::Unsupported { .. }),
            "{sql}: {err}"
        );
    }
}
