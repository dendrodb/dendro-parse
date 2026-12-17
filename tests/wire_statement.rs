use dendro_parse::statement::{
    parse_statements, BinOp, Expr, SelectItem, Stmt, TableRef, ValueType, WireDialect,
};

#[test]
fn pg_normalizes_crud_and_parameters() {
    let script = parse_statements(
        "CREATE TABLE t (id INT PRIMARY KEY, name TEXT NOT NULL, n INT DEFAULT 7)",
        WireDialect::Pg,
    )
    .expect("create");
    match &script.statements[0] {
        Stmt::CreateTable(create) => {
            assert_eq!(create.name, "t");
            assert_eq!(create.columns.len(), 3);
            assert_eq!(create.columns[0].ty, ValueType::Int32);
            assert!(!create.columns[0].nullable);
            assert_eq!(create.columns[1].ty, ValueType::Text);
            assert!(!create.columns[1].nullable);
            assert_eq!(create.columns[2].default, Some(Expr::Int(7)));
            assert_eq!(create.primary_key, vec!["id".to_string()]);
        }
        other => panic!("expected create, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id, name) VALUES ($1, $2)",
        WireDialect::Pg,
    )
    .expect("insert");
    assert_eq!(script.params, 2);
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            assert_eq!(insert.table, "t");
            assert_eq!(insert.columns.as_deref(), Some(&["id".into(), "name".into()][..]));
            assert_eq!(insert.rows.len(), 1);
            assert_eq!(insert.rows[0][0], Expr::Param(0));
            assert_eq!(insert.rows[0][1], Expr::Param(1));
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT id, name AS n FROM t WHERE id = $1 ORDER BY id DESC LIMIT 5 OFFSET 2",
        WireDialect::Pg,
    )
    .expect("select");
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(!q.distinct);
            assert_eq!(q.items.len(), 2);
            assert!(matches!(&q.items[1], SelectItem::Expr { alias: Some(a), .. } if a == "n"));
            assert!(matches!(&q.from, Some(TableRef::Table { name, .. }) if name == "t"));
            assert_eq!(
                q.filter,
                Some(Expr::Binary {
                    op: BinOp::Eq,
                    left: Box::new(Expr::Column {
                        table: None,
                        name: "id".into()
                    }),
                    right: Box::new(Expr::Param(0)),
                })
            );
            assert_eq!(q.order_by.len(), 1);
            assert!(q.order_by[0].desc);
            assert_eq!(q.limit, Some(Expr::Int(5)));
            assert_eq!(q.offset, Some(Expr::Int(2)));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "UPDATE t SET n = n + 1 WHERE id = 1",
        WireDialect::Pg,
    )
    .expect("update");
    match &script.statements[0] {
        Stmt::Update(update) => {
            assert_eq!(update.table, "t");
            assert_eq!(update.assignments.len(), 1);
            assert_eq!(update.assignments[0].0, "n");
        }
        other => panic!("expected update, got {other:?}"),
    }

    let script = parse_statements("DELETE FROM t WHERE id = 1", WireDialect::Pg).expect("delete");
    assert!(matches!(&script.statements[0], Stmt::Delete(d) if d.table == "t"));

    for (sql, want) in [
        ("BEGIN", "Begin"),
        ("COMMIT", "Commit"),
        ("ROLLBACK", "Rollback"),
    ] {
        let script = parse_statements(sql, WireDialect::Pg).expect(sql);
        let got = match &script.statements[0] {
            Stmt::Begin => "Begin",
            Stmt::Commit => "Commit",
            Stmt::Rollback => "Rollback",
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(got, want);
    }
}

#[test]
fn pg_normalizes_joins_group_and_returning() {
    let script = parse_statements(
        "SELECT t.id, COUNT(*) AS c FROM t JOIN u ON t.id = u.id WHERE t.n BETWEEN 1 AND 5 GROUP BY t.id HAVING COUNT(*) > 0 ORDER BY t.id",
        WireDialect::Pg,
    )
    .expect("query");
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert!(matches!(q.from, Some(TableRef::Join { .. })));
            assert_eq!(q.group_by.len(), 1);
            assert!(q.having.is_some());
            assert!(q.filter.is_some());
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id) VALUES (1) RETURNING id",
        WireDialect::Pg,
    )
    .expect("returning");
    match &script.statements[0] {
        Stmt::Insert(insert) => assert_eq!(insert.returning.len(), 1),
        other => panic!("expected insert, got {other:?}"),
    }
}

#[test]
fn mysql_normalizes_crud_and_parameters() {
    let script = parse_statements(
        "CREATE TABLE `t` (`id` INT PRIMARY KEY, `name` VARCHAR(20) NOT NULL, `n` INT DEFAULT 7)",
        WireDialect::MySql,
    )
    .expect("create");
    match &script.statements[0] {
        Stmt::CreateTable(create) => {
            assert_eq!(create.name, "t");
            assert_eq!(create.columns.len(), 3);
            assert_eq!(create.columns[0].ty, ValueType::Int32);
            assert!(!create.columns[0].nullable);
            assert_eq!(create.columns[1].ty, ValueType::Text);
            assert!(!create.columns[1].nullable);
            assert_eq!(create.primary_key, vec!["id".to_string()]);
        }
        other => panic!("expected create, got {other:?}"),
    }

    let script = parse_statements(
        "INSERT INTO t (id, name) VALUES (?, ?)",
        WireDialect::MySql,
    )
    .expect("insert");
    assert_eq!(script.params, 2);
    match &script.statements[0] {
        Stmt::Insert(insert) => {
            assert_eq!(insert.rows[0][0], Expr::Param(0));
            assert_eq!(insert.rows[0][1], Expr::Param(1));
        }
        other => panic!("expected insert, got {other:?}"),
    }

    let script = parse_statements(
        "SELECT id, name AS n FROM t WHERE id = ? ORDER BY id DESC LIMIT 1, 5",
        WireDialect::MySql,
    )
    .expect("select");
    match &script.statements[0] {
        Stmt::Query(q) => {
            assert_eq!(q.items.len(), 2);
            assert_eq!(q.limit, Some(Expr::Int(5)));
            assert_eq!(q.offset, Some(Expr::Int(1)));
        }
        other => panic!("expected query, got {other:?}"),
    }

    let script = parse_statements("UPDATE t SET n = n + 1 WHERE id = 1", WireDialect::MySql)
        .expect("update");
    assert!(matches!(&script.statements[0], Stmt::Update(u) if u.table == "t"));
    let script = parse_statements("DELETE FROM t WHERE id = 1", WireDialect::MySql)
        .expect("delete");
    assert!(matches!(&script.statements[0], Stmt::Delete(d) if d.table == "t"));
    let script = parse_statements("TRUNCATE TABLE t", WireDialect::MySql).expect("truncate");
    assert!(matches!(&script.statements[0], Stmt::Truncate { .. }));
}

#[test]
fn unsupported_constructs_fail_closed() {
    for (sql, dialect) in [
        ("SELECT * FROM t UNION SELECT * FROM u", WireDialect::Pg),
        ("SELECT * FROM t UNION SELECT * FROM u", WireDialect::MySql),
        ("SELECT * FROM (SELECT 1) AS s", WireDialect::Pg),
        ("SELECT x FROM t, LATERAL (SELECT 1) s", WireDialect::Pg),
    ] {
        let err = parse_statements(sql, dialect).unwrap_err();
        assert!(
            matches!(err, dendro_parse::ParseError::Unsupported { .. }),
            "{sql}: {err}"
        );
    }
}
