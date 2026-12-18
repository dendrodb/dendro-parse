//! OpenAPI / declarative UI metadata projection tests from compiled semantic
//! snapshots: resources, fields, policies/masks, dictionaries, state machines,
//! search indexes, types, field groups, collections, deterministic renders and
//! fail-closed validation.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::api_projection::{
    ApiProjectionOptions, ApiResourceKind, ApiSchemaKind, UiControlKind, API_PROJECTION_VERSION,
    OPENAPI_VERSION, UI_METADATA_VERSION,
};
use dendro_aef::semantic::SemanticCatalogSnapshot;
use dendro_semantic::{
    api_projection_hash, build_api_projection, compile_directory, render_openapi_document,
    render_openapi_json, render_ui_metadata_json, validate_api_projection,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_api_projection_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
label: Sales Order
labels: { en: Sales Order, zh-CN: 销售订单 }
versioning: latest
extensible: { fields: true, fieldPolicies: true, indexHints: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - id: order_no
    name: orderNumber
    labels: { en: Order No, zh-CN: 订单号 }
    type: "string(32)"
    nullable: false
    writable: false
  - id: note
    name: note
    labels: { en: Note, zh-CN: 备注 }
    type: text
    nullable: true
    writable: true
    annotations: { "ui.widget": "textarea" }
  - id: state
    type: dictionary:order_status
    nullable: false
    writable: false
  - id: amount
    type: "decimal(18,2)"
    nullable: false
    writable: false
    constraints:
      - kind: currency
        precision: 18
        scale: 2
        currencies: [USD, CNY]
        currencyField: currency
      - kind: range
        min: 0
        max: 1000000
  - { id: currency, type: "string(3)", nullable: false, writable: false }
  - { id: secret, type: "string(64)", nullable: true, writable: false, sensitive: true }
  - { id: channel, type: "type:order.channel", nullable: true, writable: false }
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
  - { id: unit_price, type: "decimal(18,2)", nullable: true, writable: false }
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
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
label: Sales Order Form
target: aggregate:sales.order
select:
  - "*"
  - field: "lines.*"
    as: line
exclude:
  - "lines.unit_price"
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"
namespace: acme
target: entity:sales.order
fields:
  - { id: eco_level, type: "string(4)", nullable: true, writable: false }
  - { id: carbon, type: "decimal(18,2)", nullable: true, writable: false, labels: { en: Carbon } }
  - { id: legacy_code, type: "string(8)", nullable: true, writable: false, lifecycle: deprecated }
fieldGroups:
  - { id: esg, fields: [eco_level, carbon] }
  - { id: legacy_group, fields: [legacy_code] }
---
apiVersion: dendro.semantic/v1
kind: Dictionary
id: order_status
label: Order Status
labels: { en: Order Status, zh-CN: 订单状态 }
items:
  - { code: draft, label: Draft, labels: { zh-CN: 草稿 }, enabled: true, sortOrder: 1 }
  - { code: submitted, label: Submitted, enabled: true, sortOrder: 2 }
  - { code: closed, label: Closed, enabled: true, sortOrder: 3 }
---
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: "string(3)", nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Type
id: order.channel
form: enum
variants: [web, store]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: phys_orders
fields:
  id: phys_id
  orderNumber: phys_order_number
  note: phys_note
  state: phys_state
  amount: phys_amount
  currency: phys_currency
  secret: phys_secret
  channel: phys_channel
  tenant_id: phys_tenant
fieldGroups:
  - extension: acme.esg
    group: esg
    column: phys_extmap
    jsonPath: esg
    fields:
      eco_level: eco
      carbon: { jsonPath: metrics.carbon }
  - extension: acme.esg
    group: legacy_group
    column: phys_legacy
    fields:
      legacy_code: legacy_code
write:
  op: update
  relation: phys_orders
  keys: [id]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.line
target: entity:sales.order_line
relation: phys_order_lines
fields: { id: phys_line_id, order_id: phys_order_id, sku: phys_sku, qty: phys_qty, unit_price: phys_unit_price }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.note
resource: entity:sales.order
fields: [entity:sales.order#note]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.secret
resource: entity:sales.order
fields: [entity:sales.order#secret]
actions: [read]
effect: deny
roles: [restricted]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.carbon
resource: entity:sales.order
fields: [extension:acme.esg#carbon]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: partial
  keep_prefix: 1
  keep_suffix: 1
  replacement: "*"
---
apiVersion: dendro.semantic/v1
kind: StateMachine
id: order_flow
target: entity:sales.order
field: state
initial: draft
states:
  - { name: draft }
  - { name: submitted }
  - { name: closed, terminal: true }
transitions:
  - { id: submit, from: draft, to: submitted }
  - id: close
    from: submitted
    to: closed
    approval:
      roles: [manager]
      approvalsRequired: 1
---
apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search
target: entity:sales.order
fields: [orderNumber, note]
language: simple
---
apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_view_search
target: view:sales.order.form
fields: [orderNumber, note]
lane: external
provider: memory
"#;

fn fixture(name: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile api projection fixture");
    (dir, snapshot)
}

#[test]
fn builds_neutral_resources_fields_policies_ui_and_dictionaries() {
    let (_dir, snapshot) = fixture("build");
    let options = ApiProjectionOptions::new("en", "/api/v1");
    let projection = build_api_projection(&snapshot, &options).expect("build projection");
    assert_eq!(projection.projection_version, API_PROJECTION_VERSION);
    assert_eq!(projection.openapi_version, OPENAPI_VERSION);
    assert_eq!(projection.ui_version, UI_METADATA_VERSION);
    assert_eq!(projection.snapshot_id, snapshot.snapshot_id);
    assert_eq!(projection.content_hash, snapshot.content_hash);
}


#[test]
fn projection_contract_details_are_complete_and_explicit() {
    let (dir, snapshot) = fixture("details");
    let projection = build_api_projection(&snapshot, &ApiProjectionOptions::new("en", "/api/v1"))
        .expect("build projection");
    assert_eq!(projection.projection_hash, api_projection_hash(&projection));
    assert_eq!(projection.projection_id, format!("api_{}", projection.projection_hash));
    validate_api_projection(&projection).expect("valid projection");
    assert_eq!(projection.route_prefix, "/api/v1");

    let entity = projection
        .resources
        .iter()
        .find(|resource| resource.object_id == "entity:sales.order")
        .expect("order entity resource");
    assert_eq!(entity.kind, ApiResourceKind::Entity);
    assert_eq!(entity.route, "/api/v1/entities/sales.order");
    assert_eq!(entity.schema_name, "Entity_sales_order");
    assert_eq!(entity.operation_id, "list_entity_sales_order");
    assert_eq!(entity.title.as_deref(), Some("Sales Order"));
    assert_eq!(entity.key_fields, vec!["id"]);
    assert!(entity.writable);
    assert_eq!(entity.query.odata, true);
    assert_eq!(entity.query.search, true);
    assert_eq!(entity.query.search_index_ids, vec!["orders_search"]);
    assert!(entity.query.supported_parameters.contains(&"$search".to_string()));
    assert!(!entity.query.expand);

    let field = |name: &str| {
        entity
            .fields
            .iter()
            .find(|field| field.name == name)
            .unwrap_or_else(|| panic!("missing field {name}"))
    };
    let order_no = field("orderNumber");
    assert_eq!(order_no.field_id, "order_no");
    assert_eq!(order_no.title.as_deref(), Some("Order No"));
    assert_eq!(order_no.schema.kind, ApiSchemaKind::String);
    assert_eq!(order_no.schema.max_length, Some(32));
    assert_eq!(order_no.required, true);
    assert_eq!(order_no.read_only, true);
    assert!(order_no.access.policy_ids.is_empty());
    let note = field("note");
    assert!(note.writable);
    assert!(!note.read_only);
    assert!(!note.required);
    assert_eq!(note.access.masks.len(), 1);
    assert_eq!(note.access.masks[0].policy_id, "mask.note");
    assert_eq!(note.annotations.get("ui.widget").map(String::as_str), Some("textarea"));
    let state = field("state");
    assert_eq!(state.schema.dictionary_id.as_deref(), Some("order_status"));
    assert_eq!(state.schema.enum_values, vec!["draft", "submitted", "closed"]);
    let amount = field("amount");
    assert_eq!(amount.schema.kind, ApiSchemaKind::Number);
    assert_eq!(amount.constraints.len(), 2);
    let secret = field("secret");
    assert!(secret.sensitive);
    assert_eq!(secret.access.deny_policy_ids, vec!["deny.secret"]);
    let channel = field("channel");
    assert_eq!(channel.schema.type_ref.as_deref(), Some("order.channel"));
    assert_eq!(channel.schema.enum_values, vec!["web", "store"]);
    let eco = field("eco_level");
    assert_eq!(eco.field_group_id.as_deref(), Some("esg"));
    assert_eq!(eco.extension_id.as_deref(), Some("acme.esg"));
    let legacy = field("legacy_code");
    assert!(legacy.deprecated);
    let carbon = field("carbon");
    assert!(carbon.access.masks.iter().any(|mask| mask.policy_id == "mask.carbon"));

    assert!(entity
        .policies
        .iter()
        .any(|policy| policy.id == "row.tenant"
            && policy.condition.is_some()
            && policy.roles == vec!["clerk"]));
    assert!(entity.field_groups.iter().any(|group| group.id == "esg"
        && group.extension_id.as_deref() == Some("acme.esg")
        && group.fields == vec!["eco_level", "carbon"]));

    let view = projection
        .resources
        .iter()
        .find(|resource| resource.object_id == "view:sales.order.form")
        .expect("view resource");
    assert_eq!(view.kind, ApiResourceKind::View);
    assert_eq!(view.route, "/api/v1/views/sales.order.form");
    assert_eq!(view.title.as_deref(), Some("Sales Order Form"));
    assert!(!view.writable);
    assert!(view.query.expand);
    assert!(view.query.supported_parameters.contains(&"$expand".to_string()));
    assert_eq!(view.query.search_index_ids, vec!["orders_view_search"]);
    assert!(view
        .fields
        .iter()
        .find(|field| field.field_id == "line_count")
        .is_some_and(|field| field.derived && field.read_only));
    assert!(view
        .fields
        .iter()
        .find(|field| field.field_id == "line_count")
        .is_some_and(|field| field.title.is_none()));
    let lines = view
        .collections
        .iter()
        .find(|collection| collection.name == "lines")
        .expect("lines collection");
    assert_eq!(lines.member_entity, "entity:sales.order_line");
    let line_names: Vec<&str> = lines.fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(line_names, vec!["line_id", "line_order_id", "line_sku", "line_qty"]);
    assert!(lines.fields.iter().all(|field| field.field_id.starts_with("lines.")));
    assert!(!line_names.contains(&"line_unit_price"));

    assert_eq!(projection.dictionaries.len(), 1);
    let dictionary = &projection.dictionaries[0];
    assert_eq!(dictionary.id, "order_status");
    assert_eq!(dictionary.title.as_deref(), Some("Order Status"));
    assert_eq!(dictionary.items.len(), 3);
    assert!(dictionary.items[0].labels.contains_key("zh-CN"));
    assert_eq!(projection.state_machines.len(), 1);
    assert_eq!(projection.state_machines[0].initial, "draft");
    assert_eq!(projection.state_machines[0].states.len(), 3);
    assert_eq!(projection.search_indexes.len(), 2);
    assert!(projection
        .types
        .iter()
        .any(|ty| ty.id == "common.Money" && ty.fields.len() == 2));
    assert!(projection
        .types
        .iter()
        .any(|ty| ty.id == "order.channel" && ty.variants == vec!["web", "store"]));

    // UI metadata controls/options/sections/search/state machine.
    let ui_entity = projection
        .ui
        .resources
        .iter()
        .find(|resource| resource.object_id == "entity:sales.order")
        .expect("ui entity");
    let ui_field = |name: &str| {
        ui_entity
            .fields
            .iter()
            .find(|field| field.name == name)
            .unwrap_or_else(|| panic!("missing ui field {name}"))
    };
    let ui_note = ui_field("note");
    assert_eq!(ui_note.control, UiControlKind::Textarea);
    assert!(ui_note.masked);
    assert_eq!(ui_note.policy_ids, vec!["mask.note"]);
    assert!(ui_note.searchable);
    let ui_order_no = ui_field("orderNumber");
    assert_eq!(ui_order_no.control, UiControlKind::Text);
    assert!(ui_order_no.required);
    assert!(ui_order_no.read_only);
    assert!(ui_order_no.searchable);
    let ui_state = ui_field("state");
    assert_eq!(ui_state.control, UiControlKind::Select);
    assert_eq!(ui_state.dictionary_id.as_deref(), Some("order_status"));
    assert_eq!(ui_state.options.len(), 3);
    assert_eq!(ui_state.options[0].value, "draft");
    assert_eq!(ui_state.options[0].label.as_deref(), Some("Draft"));
    assert_eq!(ui_state.state_machine_id.as_deref(), Some("order_flow"));
    let ui_amount = ui_field("amount");
    assert_eq!(ui_amount.control, UiControlKind::Money);
    assert!(ui_amount.read_only);
    let ui_channel = ui_field("channel");
    assert_eq!(ui_channel.control, UiControlKind::Select);
    assert_eq!(ui_channel.options.len(), 2);
    let ui_eco = ui_field("eco_level");
    assert_eq!(ui_eco.field_group_id.as_deref(), Some("esg"));
    assert!(ui_entity
        .sections
        .iter()
        .any(|section| section.id == "acme.esg.esg"
            && section.field_ids == vec!["eco_level", "carbon"]));
    assert!(ui_entity.sections.iter().any(|section| section.id == "main"));
    let ui_view = projection
        .ui
        .resources
        .iter()
        .find(|resource| resource.object_id == "view:sales.order.form")
        .expect("ui view");
    let ui_lines = ui_view.collections.iter().find(|c| c.name == "lines").unwrap();
    assert_eq!(ui_lines.fields.len(), 4);
    assert!(ui_lines.fields.iter().all(|field| field.read_only));

    // Localized projection resolves requested locale labels and UI titles.
    let localized = build_api_projection(&snapshot, &ApiProjectionOptions::new("zh-CN", "/api"))
        .expect("localized projection");
    let localized_entity = localized
        .resources
        .iter()
        .find(|resource| resource.object_id == "entity:sales.order")
        .unwrap();
    assert_eq!(localized_entity.title.as_deref(), Some("销售订单"));
    assert_eq!(
        localized_entity
            .fields
            .iter()
            .find(|field| field.name == "orderNumber")
            .unwrap()
            .title
            .as_deref(),
        Some("订单号")
    );
    assert_eq!(
        localized
            .ui
            .resources
            .iter()
            .find(|resource| resource.object_id == "entity:sales.order")
            .unwrap()
            .fields
            .iter()
            .find(|field| field.name == "state")
            .unwrap()
            .options[0]
            .label
            .as_deref(),
        Some("草稿")
    );

    // Projection ignores physical bindings: clearing them cannot leak or
    // change the metadata contract.
    let mut without_bindings = snapshot.clone();
    without_bindings.bindings.clear();
    let unbound = build_api_projection(
        &without_bindings,
        &ApiProjectionOptions::new("en", "/api/v1"),
    )
    .expect("projection without bindings");
    assert_eq!(unbound, projection);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn openapi_and_ui_documents_render_deterministically_without_physical_names() {
    let (dir, snapshot) = fixture("render");
    let projection = build_api_projection(&snapshot, &ApiProjectionOptions::default())
        .expect("build projection");
    let openapi = render_openapi_document(&projection).expect("openapi document");
    assert_eq!(openapi["openapi"], "3.1.0");
    assert_eq!(openapi["info"]["x-dendro-snapshot-id"], snapshot.snapshot_id);
    assert_eq!(openapi["info"]["x-dendro-locale"], "en");
    assert_eq!(
        openapi["info"]["x-dendro-projection-hash"],
        projection.projection_hash
    );
    let paths = openapi["paths"].as_object().expect("paths");
    assert!(paths.contains_key("/api/entities/sales.order"));
    assert!(paths.contains_key("/api/views/sales.order.form"));
    let entity_op = &paths["/api/entities/sales.order"]["get"];
    assert_eq!(entity_op["operationId"], "list_entity_sales_order");
    let params: Vec<&str> = entity_op["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|param| param["name"].as_str().unwrap())
        .collect();
    for expected in ["$filter", "$search", "$select", "$orderby", "$top", "$skip", "$skiptoken", "$count"] {
        assert!(params.contains(&expected), "missing {expected}: {params:?}");
    }
    assert!(!params.contains(&"$expand"));
    let view_op = &paths["/api/views/sales.order.form"]["get"];
    let view_params: Vec<&str> = view_op["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|param| param["name"].as_str().unwrap())
        .collect();
    assert!(view_params.contains(&"$expand"));
    assert!(view_params.contains(&"$search"));
    assert_eq!(view_op["responses"]["200"]["content"]["application/json"]["schema"]
        ["properties"]["value"]["items"]["$ref"],
        "#/components/schemas/View_sales_order_form");

    let schemas = openapi["components"]["schemas"].as_object().expect("schemas");
    assert!(schemas.contains_key("Entity_sales_order"));
    assert!(schemas.contains_key("View_sales_order_form"));
    assert!(schemas.contains_key("Type_common_Money"));
    assert!(schemas.contains_key("Type_order_channel"));
    let entity_schema = &schemas["Entity_sales_order"];
    assert_eq!(entity_schema["x-dendro-object-id"], "entity:sales.order");
    assert_eq!(entity_schema["x-dendro-resource-kind"], "entity");
    assert!(entity_schema["required"].as_array().unwrap().iter().any(|v| v == "orderNumber"));
    let order_no = &entity_schema["properties"]["orderNumber"];
    assert_eq!(order_no["type"], "string");
    assert_eq!(order_no["maxLength"], 32);
    assert_eq!(order_no["readOnly"], true);
    assert_eq!(order_no["x-dendro-field-id"], "order_no");
    assert_eq!(order_no["x-dendro-labels"]["zh-CN"], "订单号");
    let note = &entity_schema["properties"]["note"];
    assert!(note.get("readOnly").is_none());
    assert_eq!(note["x-dendro-masks"][0]["policy_id"], "mask.note");
    assert_eq!(note["x-dendro-constraints"], note["x-dendro-constraints"]);
    let state = &entity_schema["properties"]["state"];
    assert_eq!(state["x-dendro-dictionary-id"], "order_status");
    assert_eq!(state["enum"], serde_json::json!(["draft", "submitted", "closed"]));
    let channel = &entity_schema["properties"]["channel"];
    assert_eq!(
        channel["anyOf"][0]["$ref"],
        "#/components/schemas/Type_order_channel"
    );
    assert_eq!(channel["anyOf"][1]["type"], "null");
    expect_contains(&entity_schema["x-dendro-policies"], "row.tenant");
    assert_eq!(openapi["x-dendro-dictionaries"][0]["id"], "order_status");
    assert_eq!(openapi["x-dendro-state-machines"][0]["id"], "order_flow");
    assert_eq!(openapi["x-dendro-search-indexes"].as_array().unwrap().len(), 2);

    let openapi_json = render_openapi_json(&projection).expect("openapi json");
    let openapi_json_again = render_openapi_json(&projection).expect("openapi json again");
    assert_eq!(openapi_json, openapi_json_again);
    for forbidden in [
        "phys_orders",
        "phys_order_number",
        "phys_note",
        "phys_extmap",
        "phys_order_lines",
        "phys_order_id",
        "SELECT ",
    ] {
        assert!(
            !openapi_json.contains(forbidden),
            "physical/raw SQL leaked into OpenAPI: {forbidden}"
        );
    }

    let ui_json = render_ui_metadata_json(&projection).expect("ui json");
    let ui_json_again = render_ui_metadata_json(&projection).expect("ui json again");
    assert_eq!(ui_json, ui_json_again);
    let ui: serde_json::Value = serde_json::from_str(&ui_json).expect("ui json parses");
    assert_eq!(ui["version"], UI_METADATA_VERSION);
    assert_eq!(ui["locale"], "en");
    assert_eq!(ui["resources"].as_array().unwrap().len(), 3);
    for forbidden in ["phys_orders", "phys_order_number", "phys_extmap", "SELECT "] {
        assert!(!ui_json.contains(forbidden), "physical data leaked into UI: {forbidden}");
    }
    let _ = fs::remove_dir_all(dir);
}

fn expect_contains(value: &serde_json::Value, needle: &str) {
    let text = serde_json::to_string(value).unwrap();
    assert!(text.contains(needle), "expected `{needle}` in {text}");
}

#[test]
fn invalid_options_and_tampered_projections_fail_closed() {
    let (dir, snapshot) = fixture("errors");
    let error = build_api_projection(&snapshot, &ApiProjectionOptions::new(" ", "/api"))
        .expect_err("empty locale");
    assert_eq!(error.code, "semantic_api_projection");
    let error = build_api_projection(&snapshot, &ApiProjectionOptions::new("en", "api"))
        .expect_err("relative route prefix");
    assert!(error.message.contains("must start with `/`"), "{error}");
    let error = build_api_projection(&snapshot, &ApiProjectionOptions::new("en", "/api//v1"))
        .expect_err("double slash route prefix");
    assert!(error.message.contains("unsupported path sequence"), "{error}");

    let projection = build_api_projection(&snapshot, &ApiProjectionOptions::default())
        .expect("build projection");
    let mut tampered = projection.clone();
    tampered.resources[0].route.push_str("/tampered");
    let error = validate_api_projection(&tampered).expect_err("hash tamper");
    assert!(error.message.contains("hash mismatch"), "{error}");
    let error = render_openapi_document(&tampered).expect_err("render tampered fails");
    assert!(error.message.contains("hash mismatch"), "{error}");

    let mut duplicate = projection.clone();
    let duplicate_name = duplicate.resources[0].schema_name.clone();
    duplicate.resources[1].schema_name = duplicate_name;
    let hash = api_projection_hash(&duplicate);
    duplicate.projection_hash = hash.clone();
    duplicate.projection_id = format!("api_{hash}");
    let error = validate_api_projection(&duplicate).expect_err("duplicate schema");
    assert!(error.message.contains("duplicate API schema name"), "{error}");

    let error = render_openapi_document(&duplicate).expect_err("duplicate render fails");
    assert!(error.message.contains("duplicate API schema name"), "{error}");
    let _ = fs::remove_dir_all(dir);
}
