//! OData remaining extension forms: `$apply` transformations, collection
//! lambdas (`any`/`all`), nested `$expand`, and query-only `$batch` lowering.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticAccessContext;
use dendro_parse::{parse_odata_batch_to_ssa, parse_odata_to_ssa, ParsedOdata};
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_odata_ext_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: "string(32)", nullable: false, writable: false }
  - { id: state, type: "string(16)", nullable: false, writable: false }
  - { id: amount, type: "decimal(18,2)", nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: sku, type: "string(16)", nullable: true, writable: false }
  - { id: qty, type: integer, nullable: false, writable: false }
  - { id: secret_note, type: "string(64)", nullable: true, writable: false, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_note
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: line_id, type: integer, nullable: false, writable: false }
  - { id: body, type: "string(64)", nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
members:
  - entity: entity:sales.order_line
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: lines
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
  - entity: entity:sales.order_note
    role: detail
    parent: entity:sales.order_line
    ownership: owned
    collection: notes
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.order_note#line_id]
      parent_fields: [entity:sales.order_line#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: aggregate:sales.order
select:
  - "*"
  - field: "lines.*"
    as: line
  - field: "notes.*"
    as: note
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
  - id: note_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: notes }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_number
  state: state
  amount: amount
  tenant_id: tenant_id
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.line
target: entity:sales.order_line
relation: order_lines
fields:
  id: line_id
  order_id: order_id
  sku: sku
  qty: qty
  secret_note: secret_note
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.note
target: entity:sales.order_note
relation: order_notes
fields:
  id: note_id
  line_id: line_id
  body: body
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#;

fn fixture() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
    fs::write(dir.join("model.yaml"), MODEL).expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn parse_odata(
    target: &str,
    query: &str,
    dialect: IrDialect,
    provider: &InMemorySemanticProvider,
) -> Result<ParsedOdata, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_odata_to_ssa(target, query, dialect, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    if let Some(count) = &parsed.count {
        dendro_ir::verify(&count.module).map_err(|errors| format!("count: {errors:?}"))?;
    }
    Ok(parsed)
}

#[test]
fn odata_apply_groupby_aggregate_filter_and_limits() {
    let (dir, provider) = fixture();
    let parsed = parse_odata(
        "entity:sales.order",
        "$apply=groupby((state),aggregate(amount%20with%20sum%20as%20total,%20$count%20as%20rows))\
         &$filter=tenant_id%20eq%2042&$top=5",
        IrDialect::Pg,
        &provider,
    )
    .expect("groupby apply lowers");
    assert_eq!(parsed.projected_fields, vec!["state", "total", "rows"]);
    assert_eq!(parsed.effective_limit, Some(5));
    let sql = parsed.emit_sql().expect("emit groupby SQL");
    assert!(sql.contains("GROUP BY"), "{sql}");
    assert!(sql.contains("SUM(amount) AS total"), "{sql}");
    assert!(sql.contains("COUNT(*) AS"), "{sql}");
    assert!(sql.contains("rows"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "policy+filter: {sql}");
    assert!(sql.contains("LIMIT 5"), "{sql}");
    assert!(sql.contains("state"), "{sql}");

    let standalone = parse_odata(
        "entity:sales.order",
        "$apply=filter(state%20eq%20'open')/aggregate(amount%20with%20max%20as%20max_amount,%20amount%20with%20average%20as%20avg_amount)",
        IrDialect::Pg,
        &provider,
    )
    .expect("aggregate apply lowers");
    assert_eq!(
        standalone.projected_fields,
        vec!["max_amount", "avg_amount"]
    );
    let sql = standalone.emit_sql().unwrap();
    assert!(sql.contains("MAX(amount) AS max_amount"), "{sql}");
    assert!(sql.contains("AVG(amount) AS avg_amount"), "{sql}");
    assert!(sql.contains("state = 'open'"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    assert!(!sql.contains("GROUP BY"), "empty group keys omit GROUP BY: {sql}");
    assert!(!sql.contains("LIMIT"), "{sql}");

    let filtered = parse_odata(
        "entity:sales.order",
        "$apply=filter(state%20eq%20'open')&$select=id,state",
        IrDialect::Pg,
        &provider,
    )
    .expect("filter-only apply delegates to normal query");
    let sql = filtered.emit_sql().unwrap();
    assert!(sql.contains("state = 'open'"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    assert!(sql.contains("SELECT"), "{sql}");

    let count_distinct = parse_odata(
        "entity:sales.order",
        "$apply=aggregate(state%20with%20countdistinct%20as%20states)",
        IrDialect::Mysql,
        &provider,
    )
    .expect("countdistinct apply lowers");
    let sql = count_distinct.emit_sql().unwrap();
    assert!(sql.contains("COUNT(DISTINCT state)"), "{sql}");

    let keys_alias = parse_odata(
        "entity:sales.order",
        "$apply=groupby((state%20as%20s))&$select=state",
        IrDialect::Pg,
        &provider,
    );
    // groupby with no aggregate and $select combination is rejected; check
    // keys-only groupby without select instead.
    assert!(keys_alias.is_err());
    let keys_only = parse_odata(
        "entity:sales.order",
        "$apply=groupby((state%20as%20s))",
        IrDialect::Pg,
        &provider,
    )
    .expect("keys-only groupby lowers");
    assert_eq!(keys_only.projected_fields, vec!["s"]);
    assert!(keys_only.emit_sql().unwrap().contains("GROUP BY"));

    for (query, expected) in [
        ("$apply=compute(amount%20add%201%20as%20x)", "unsupported `$apply` transformation"),
        ("$apply=groupby((state),aggregate(amount%20with%20median%20as%20x))", "unsupported aggregate function"),
        ("$apply=groupby((state))/filter(state%20eq%20'open')", "after groupby/aggregate"),
        ("$apply=groupby((state))&$select=state", "cannot be combined with `$select`"),
        ("$apply=groupby((state))&$orderby=state", "cannot be combined with `$orderby`"),
        ("$apply=groupby((state))&$count=true", "cannot be combined with `$count=true`"),
        ("$apply=aggregate(amount%20with%20sum%20as%20total)&$skiptoken=dck1.a.b", "cannot be combined with `$apply`"),
        ("$apply=", "`$apply` must not be empty"),
        ("$apply=groupby((missing))", "does not exist"),
        ("$apply=groupby((missing_second))", "does not exist"),
        ("$apply=aggregate($count)", "requires `as <alias>`"),
    ] {
        let error = parse_odata("entity:sales.order", query, IrDialect::Pg, &provider)
            .expect_err(query);
        assert!(
            error.contains(expected),
            "query `{query}` expected `{expected}` in `{error}`"
        );
    }
    let error = parse_odata(
        "view:sales.order.form",
        "$apply=groupby((line_qty))",
        IrDialect::Pg,
        &provider,
    )
    .expect_err("collection groupby rejected");
    assert!(error.contains("collection projection"), "{error}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn odata_lambda_any_all_lower_to_correlated_exists_and_fail_closed() {
    let (dir, provider) = fixture();
    let any = parse_odata(
        "view:sales.order.form",
        "$filter=lines/any(q:q/qty%20gt%201)&$select=order_no",
        IrDialect::Pg,
        &provider,
    )
    .expect("lambda any lowers");
    let sql = any.emit_sql().expect("emit lambda any");
    assert!(sql.contains("EXISTS (SELECT 1 FROM order_lines AS __dendro_lambda_0"), "{sql}");
    assert!(sql.contains("__dendro_lambda_0.order_id ="), "{sql}");
    assert!(sql.contains("__dendro_lambda_0.qty > 1"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "row policy: {sql}");

    let all = parse_odata(
        "view:sales.order.form",
        "$filter=lines/all(q:q/sku%20eq%20'A')&$select=order_no",
        IrDialect::Sqlite,
        &provider,
    )
    .expect("lambda all lowers");
    let sql = all.emit_sql().expect("emit lambda all");
    assert!(sql.contains("NOT EXISTS (SELECT 1 FROM order_lines AS __dendro_lambda_0"), "{sql}");
    assert!(sql.contains("__dendro_lambda_0.sku = 'A'"), "{sql}");
    assert!(sql.contains("IS NOT TRUE"), "{sql}");

    let null = parse_odata(
        "view:sales.order.form",
        "$filter=lines/any(q:q/sku%20eq%20null)&$select=order_no",
        IrDialect::Pg,
        &provider,
    )
    .expect("lambda null test lowers");
    let sql = null.emit_sql().unwrap();
    assert!(sql.contains("__dendro_lambda_0.sku IS NULL"), "{sql}");

    let nested = parse_odata(
        "view:sales.order.form",
        "$filter=lines/notes/any(q:q/body%20eq%20'audit')&$select=order_no",
        IrDialect::Pg,
        &provider,
    )
    .expect("nested lambda lowers");
    let sql = nested.emit_sql().unwrap();
    assert!(sql.contains("SELECT 1 FROM order_lines AS __dendro_lambda_0_0"), "{sql}");
    assert!(sql.contains("JOIN order_notes AS __dendro_lambda_0_1"), "{sql}");
    assert!(sql.contains("__dendro_lambda_0_1.body = 'audit'"), "{sql}");

    for (query, expected) in [
        ("$filter=lines/any()&$select=order_no", "requires a variable and predicate"),
        ("$filter=lines/any(q:q/missing%20gt%201)&$select=order_no", "does not exist on collection"),
        ("$filter=lines/any(q:q/qty%20gt%201%20and%20q/sku%20eq%20'A')&$select=order_no", "must be a single comparison"),
        ("$filter=lines/any(q:q/secret_note%20eq%20'x')&$select=order_no", "denied sensitive lambda field"),
        ("$filter=missing/any(q:q/qty%20gt%201)&$select=order_no", "is not exposed by target"),
    ] {
        let error = parse_odata("view:sales.order.form", query, IrDialect::Pg, &provider)
            .expect_err(query);
        assert!(
            error.contains(expected),
            "query `{query}` expected `{expected}` in `{error}`"
        );
    }
    let combined = parse_odata(
        "view:sales.order.form",
        "$filter=lines/any(q:q/qty%20gt%201)&$select=order_no&$orderby=order_no&$top=1",
        IrDialect::Pg,
        &provider,
    )
    .expect("lambda combines with orderby/top/select");
    assert!(combined.emit_sql().unwrap().contains("EXISTS ("));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn odata_nested_expand_flattens_with_parent_child_aliases() {
    let (dir, provider) = fixture();
    let parsed = parse_odata(
        "view:sales.order.form",
        "$select=order_no&$expand=lines($select=qty;$expand=notes($select=body))",
        IrDialect::Pg,
        &provider,
    )
    .expect("nested expand lowers");
    assert_eq!(
        parsed.projected_fields,
        vec!["order_no", "lines_qty", "lines_notes_body"]
    );
    assert_eq!(parsed.expanded_collections.len(), 1);
    let lines = &parsed.expanded_collections[0];
    assert_eq!(lines.collection, "lines");
    assert_eq!(lines.fields, vec!["lines_qty"]);
    assert_eq!(lines.children.len(), 1);
    assert_eq!(lines.children[0].collection, "notes");
    assert_eq!(lines.children[0].fields, vec!["lines_notes_body"]);
    let sql = parsed.emit_sql().expect("emit nested expand SQL");
    assert!(sql.contains("LEFT JOIN order_lines AS __dendro_join_0"), "{sql}");
    assert!(sql.contains("LEFT JOIN order_notes AS __dendro_join_1"), "{sql}");
    assert!(sql.contains("__dendro_join_0.qty AS lines_qty"), "{sql}");
    assert!(sql.contains("__dendro_join_1.body AS lines_notes_body"), "{sql}");

    for (query, expected) in [
        (
            "$expand=notes($expand=lines($select=qty))",
            "is not a child collection of `notes`",
        ),
        (
            "$expand=lines($expand=missing($select=body))",
            "not exposed by target view",
        ),
        (
            "$expand=lines($filter=state%20eq%20'open')",
            "unsupported `$expand` option",
        ),
        (
            "$expand=lines($select=qty;$expand=notes($select=body);$expand=notes($select=id))",
            "repeats `$expand`",
        ),
    ] {
        let error = parse_odata("view:sales.order.form", query, IrDialect::Pg, &provider)
            .expect_err(query);
        assert!(
            error.contains(expected),
            "query `{query}` expected `{expected}` in `{error}`"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

fn batch_context() -> (InMemoryCatalog, SemanticAccessContext) {
    (
        InMemoryCatalog::new(true),
        SemanticAccessContext::with_roles(["clerk"]),
    )
}

#[test]
fn odata_batch_lowers_query_parts_and_fails_closed_on_unsupported_forms() {
    let (dir, provider) = fixture();
    let (meta, access) = batch_context();
    let ctx = RewriteContext::with_semantic(&meta, &provider).with_access_context(&access);
    let body = "--batch_1\r\nContent-Type: application/http\r\nContent-Transfer-Encoding: binary\r\nContent-ID: 1\r\n\r\nGET sales.order?$filter=state%20eq%20'open'&$select=id,order_no HTTP/1.1\r\nOData-Version: 4.0\r\nAccept: application/json\r\n\r\n\r\n--batch_1\r\nContent-Type: application/http\r\nContent-Transfer-Encoding: binary\r\nContent-ID: 2\r\n\r\nGET view:sales.order.form?$apply=filter(state%20eq%20'open')&$select=order_no&$top=1 HTTP/1.1\r\nOData-Version: 4.0\r\n\r\n\r\n--batch_1--\r\n";
    let batch = parse_odata_batch_to_ssa(
        body,
        "multipart/mixed; boundary=\"batch_1\"",
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("batch parses");
    assert_eq!(batch.boundary, "batch_1");
    assert_eq!(batch.parts.len(), 2);
    assert_eq!(batch.parts[0].content_id.as_deref(), Some("1"));
    assert_eq!(batch.parts[0].target, "sales.order");
    assert_eq!(batch.parts[0].query, "$filter=state%20eq%20'open'&$select=id,order_no");
    let sql = batch.parts[0].parsed.emit_sql().expect("emit part 0");
    assert!(sql.contains("state = 'open'"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    dendro_ir::verify(&batch.parts[0].parsed.module).expect("part 0 verifies");
    let part1_sql = batch.parts[1].parsed.emit_sql().expect("emit part 1");
    assert!(part1_sql.contains("tenant_id = 42"), "{part1_sql}");
    assert_eq!(
        batch.parts[1].query,
        "$apply=filter(state%20eq%20'open')&$select=order_no&$top=1"
    );
    dendro_ir::verify(&batch.parts[1].parsed.module).expect("part 1 verifies");

    let part_body = |method: &str, target: &str, extra_header: &str, body: &str| {
        format!(
            "--b\r\nContent-Type: application/http\r\n\r\n{method} {target} HTTP/1.1\r\n{extra_header}\r\n{body}\r\n--b--\r\n"
        )
    };
    for (content_type, body, expected) in [
        ("application/json", part_body("GET", "sales.order", "", ""), "requires Content-Type `multipart/mixed`"),
        ("multipart/mixed", part_body("GET", "sales.order", "", ""), "missing boundary parameter"),
        (
            "multipart/mixed; boundary=b",
            part_body("POST", "sales.order", "", ""),
            "method `POST` is unsupported",
        ),
        (
            "multipart/mixed; boundary=b",
            part_body("GET", "http://example/sales.order", "", ""),
            "absolute request target",
        ),
        (
            "multipart/mixed; boundary=b",
            part_body("GET", "sales.order", "Content-Type: application/json\r\n", "{}"),
            "request header `content-type` is unsupported",
        ),
        (
            "multipart/mixed; boundary=b",
            part_body("GET", "sales.order", "", "{\"x\":1}"),
            "GET request body is not supported",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: multipart/mixed; boundary=changeset\r\n\r\n--changeset--\r\n--b--\r\n".to_string(),
            "changesets are not supported",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: application/http\r\n\r\nGET sales.order HTTP/1.0\r\n\r\n\r\n--b--\r\n".to_string(),
            "HTTP version `HTTP/1.0` is unsupported",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: application/http\r\n\r\nGET sales.order HTTP/1.1\r\nOData-Version: 3.0\r\n\r\n\r\n--b--\r\n".to_string(),
            "OData-Version `3.0` is unsupported",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: application/http\r\nContent-ID: dup\r\n\r\nGET sales.order?$select=id HTTP/1.1\r\n\r\n\r\n--b\r\nContent-Type: application/http\r\nContent-ID: dup\r\n\r\nGET sales.order?$select=id HTTP/1.1\r\n\r\n\r\n--b--\r\n".to_string(),
            "duplicate Content-ID",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: application/http\r\n\r\nGET sales.order HTTP/1.1\r\n\r\n\r\n".to_string(),
            "missing the closing boundary",
        ),
        (
            "multipart/mixed; boundary=b",
            "--other--\r\n".to_string(),
            "expected batch boundary",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b--\r\n".to_string(),
            "contains no parts",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b--\r\ntrailing\r\n".to_string(),
            "unexpected epilogue",
        ),
        (
            "multipart/mixed; boundary=b",
            "--b\r\nContent-Type: application/http\r\n\r\nGET sales.order?$top=-1 HTTP/1.1\r\n\r\n\r\n--b--\r\n".to_string(),
            "part[0]",
        ),
    ] {
        let error = parse_odata_batch_to_ssa(&body, content_type, IrDialect::Pg, Some(&ctx))
            .expect_err(&format!("{content_type}: {expected}"));
        assert!(
            error.contains(expected),
            "expected `{expected}` in `{error}`"
        );
    }
    let _ = fs::remove_dir_all(dir);
}
