//! Direct SQL resolution of an owned `inherit` entity fails closed without
//! an aggregate context; aggregate/root views still resolve.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_inherit_gate_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn inherit_entity_requires_aggregate_context_and_view_on_aggregate_works() {
    let dir = temp_dir();
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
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
    versioning: inherit
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: aggregate:sales.order
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields: { id: id }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order_line
target: entity:sales.order_line
relation: order_lines
fields: { id: id, order_id: order_id }
"#,
    )
    .unwrap();
    let snapshot = compile_directory(&dir, "default").expect("compile inherit fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    let err = parse_to_ssa(
        "SELECT id FROM sales_order_line",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("direct inherit member reference must fail closed");
    assert!(err.contains("requires an aggregate context"), "{err}");

    let parsed = parse_to_ssa(
        "SELECT id FROM sales_order_form",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("aggregate root view resolves");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("FROM orders"), "{sql}");
    let _ = fs::remove_dir_all(&dir);
}
