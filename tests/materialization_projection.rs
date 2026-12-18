//! Explicit materialization/export SQL rendering: OQL/IR query lowering with
//! policies/masking, snapshot marker columns and structured extension-table
//! projection (no implicit DB side effects).

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{MaterializationFormat, MaterializationTarget};
use dendro_parse::render_materialization_sql;
use dendro_semantic::{compile_directory, plan_materialization, MaterializationRequest};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_materialization_{name}_{}_{nanos}",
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
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
  - { id: amount, type: "decimal(18,2)", nullable: true, writable: false, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_number
  amount: amount
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.amount.read
resource: entity:sales.order
fields: [entity:sales.order#amount]
actions: [read]
effect: allow
roles: [finance]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk, finance]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.view
target: entity:sales.order
select: ["id", "tenant_id", "order_no", "amount"]
---
apiVersion: dendro.semantic/v1
kind: ExtensionTable
id: acme.esg.audit
label: ESG Audit
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: note, type: string(64), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.audit
target: extension_table:acme.esg.audit
relation: order_audit
fields:
  id: audit_id
  note: audit_note
"#;

fn compile(name: &str) -> (PathBuf, dendro_aef::semantic::SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, snapshot)
}

#[test]
fn render_table_and_export_projection_with_policies_masks_and_markers() {
    let (dir, snapshot) = compile("render");
    let table_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::View {
                id: "sales.order.view".into(),
            },
            "public.orders_export",
            Dialect::Pg,
        )
        .with_roles(["clerk", "finance"]),
    )
    .expect("table plan");
    let rendered = render_materialization_sql(&table_plan, &snapshot).expect("render table");
    assert_eq!(rendered.plan_hash, table_plan.plan_hash);
    assert_eq!(rendered.snapshot_id, snapshot.snapshot_id);
    assert_eq!(rendered.format, MaterializationFormat::Table);
    assert_eq!(rendered.statements.len(), 2);
    assert!(
        rendered.statements[0].starts_with("DROP TABLE IF EXISTS \"public\".\"orders_export\";"),
        "{}",
        rendered.statements[0]
    );
    assert!(
        rendered.statements[1].starts_with("CREATE TABLE \"public\".\"orders_export\" AS SELECT"),
        "{}",
        rendered.statements[1]
    );
    assert!(rendered.statements[1].contains("__dendro_src.*"));
    assert!(rendered.statements[1].contains(&snapshot.snapshot_id));
    assert!(rendered.statements[1].contains(&snapshot.content_hash));
    assert!(rendered.statements[1].contains("AS \"__dendro_snapshot_id\""));
    assert!(rendered.statements[1].contains("AS \"__dendro_content_hash\""));
    assert!(
        rendered.query_sql.to_ascii_lowercase().contains("orders"),
        "{}",
        rendered.query_sql
    );
    assert!(
        rendered.query_sql.contains("'***' AS amount"),
        "mask must be applied in projection: {}",
        rendered.query_sql
    );
    assert!(
        rendered.query_sql.contains("42"),
        "row policy predicate missing: {}",
        rendered.query_sql
    );

    // MySQL dialect uses backtick quoting in target DDL.
    let mysql_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            "public.orders_export",
            Dialect::Mysql,
        )
        .with_fields(["id", "order_no"])
        .with_roles(["clerk"]),
    )
    .expect("mysql table plan");
    let mysql = render_materialization_sql(&mysql_plan, &snapshot).expect("render mysql");
    assert!(
        mysql.statements[0].starts_with("DROP TABLE IF EXISTS `public`.`orders_export`;"),
        "{}",
        mysql.statements[0]
    );
    assert!(mysql.statements[1].starts_with("CREATE TABLE `public`.`orders_export` AS SELECT"));

    // Export plan renders a source query only (no DDL/DML statements).
    let export_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            MaterializationFormat::Json,
            Dialect::Sqlite,
        )
        .with_fields(["id", "order_no", "amount"])
        .with_roles(["finance"]),
    )
    .expect("export plan");
    let export = render_materialization_sql(&export_plan, &snapshot).expect("render export");
    assert!(export.statements.is_empty());
    assert!(
        export.query_sql.contains("'***' AS amount"),
        "{}",
        export.query_sql
    );
    assert!(
        export
            .query_sql
            .to_ascii_lowercase()
            .contains("order_number"),
        "{}",
        export.query_sql
    );
    assert!(
        !export.query_sql.contains("DROP TABLE"),
        "{}",
        export.query_sql
    );

    // Field target projects exactly the requested field.
    let field_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Field {
                entity: "sales.order".into(),
                field: "order_no".into(),
            },
            MaterializationFormat::Csv,
            Dialect::Pg,
        ),
    )
    .expect("field plan");
    let field = render_materialization_sql(&field_plan, &snapshot).expect("render field");
    assert!(field.statements.is_empty());
    assert!(
        field.query_sql.contains("AS order_no"),
        "{}",
        field.query_sql
    );
    assert!(!field.query_sql.contains("amount"), "{}", field.query_sql);

    // Extension table target renders a structured physical column projection.
    let extension_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::ExtensionTable {
                id: "acme.esg.audit".into(),
            },
            "public.audit_export",
            Dialect::Pg,
        ),
    )
    .expect("extension table plan");
    let extension =
        render_materialization_sql(&extension_plan, &snapshot).expect("render extension table");
    assert!(
        extension.query_sql.contains("\"audit_id\" AS \"id\""),
        "{}",
        extension.query_sql
    );
    assert!(
        extension.query_sql.contains("\"audit_note\" AS \"note\""),
        "{}",
        extension.query_sql
    );
    assert!(
        extension.query_sql.contains("FROM \"order_audit\""),
        "{}",
        extension.query_sql
    );
    assert_eq!(extension.statements.len(), 2);
    assert!(extension.statements[1].contains(&snapshot.snapshot_id));
    assert!(extension.statements[1].contains(&snapshot.content_hash));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn render_rejects_snapshot_hash_and_shape_mismatches() {
    let (dir, snapshot) = compile("negative");
    let plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            "public.orders_export",
            Dialect::Pg,
        )
        .with_fields(["id", "order_no"]),
    )
    .expect("plan");

    let mut wrong_snapshot = plan.clone();
    wrong_snapshot.snapshot_id = "snap_wrong".into();
    let err =
        render_materialization_sql(&wrong_snapshot, &snapshot).expect_err("snapshot mismatch");
    assert!(err.contains("does not match compiled snapshot"), "{err}");

    let mut wrong_version = plan.clone();
    wrong_version.plan_version = "dendro.materialization/v0".into();
    let err = render_materialization_sql(&wrong_version, &snapshot).unwrap_err();
    assert!(
        err.contains("unsupported materialization plan version"),
        "{err}"
    );

    let mut wrong_marker = plan.clone();
    wrong_marker.snapshot_marker.snapshot_id_column = "bad-name".into();
    let err = render_materialization_sql(&wrong_marker, &snapshot).unwrap_err();
    assert!(err.contains("snapshot marker column"), "{err}");

    let mut bad_output = plan.clone();
    bad_output.columns[0].output_name = "bad name".into();
    let err = render_materialization_sql(&bad_output, &snapshot).unwrap_err();
    assert!(err.contains("ASCII identifier"), "{err}");

    let mut export_with_relation = plan.clone();
    export_with_relation.format = MaterializationFormat::Csv;
    let err = render_materialization_sql(&export_with_relation, &snapshot).unwrap_err();
    assert!(
        err.contains("must not declare a physical relation"),
        "{err}"
    );

    let mut mismatch_query = plan;
    mismatch_query.query.fields[0] = "other".into();
    let err = render_materialization_sql(&mismatch_query, &snapshot).unwrap_err();
    assert!(err.contains("does not match column field"), "{err}");

    let _ = fs::remove_dir_all(dir);
}
