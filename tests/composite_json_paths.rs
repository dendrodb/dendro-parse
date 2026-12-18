//! Composite struct multi-column/nested member bindings and complex JSON key
//! paths: compile validation, semantic resolution and per-dialect lowering.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::Attr;
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_composite_json_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Type
id: common.Geo
form: struct
fields:
  - { id: lat, type: string(16), nullable: false }
  - { id: lng, type: string(16), nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Type
id: common.Address
form: struct
fields:
  - { id: street, type: string(64), nullable: false }
  - { id: geo, type: "type:common.Geo", nullable: true }
---
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: string(3), nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: invoice
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: address, type: "type:common.Address", nullable: true, writable: false }
  - { id: json_address, type: "type:common.Address", nullable: true, writable: false }
  - { id: money, type: "type:common.Money", nullable: true, writable: false }
  - { id: raw_payload, type: string(128), nullable: true, writable: false }
  - { id: city, type: string(32), nullable: true, writable: false }
  - { id: first_tag, type: string(16), nullable: true, writable: false }
  - id: display_name
    type: string(32)
    nullable: true
    writable: false
    derived:
      op: json_get
      args:
        - { op: field, ref: "entity:invoice#raw_payload" }
        - { op: literal, value: 'meta["display.name"]' }
  - id: street
    type: string(64)
    nullable: true
    writable: false
    derived:
      op: member
      args: [{ op: field, ref: "entity:invoice#address" }]
      member: street
  - id: geo_lat
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: member
      args: [{ op: field, ref: "entity:invoice#address" }]
      member: geo.lat
  - id: nested_geo_lat
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - op: member
          args: [{ op: field, ref: "entity:invoice#address" }]
          member: geo
      member: lat
  - id: json_geo_lng
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: member
      args: [{ op: field, ref: "entity:invoice#json_address" }]
      member: geo.lng
  - id: money_amount
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: member
      args: [{ op: field, ref: "entity:invoice#money" }]
      member: amount
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.invoice
target: entity:invoice
relation: invoices
fields:
  id: id
  address:
    members:
      street: street_col
      geo:
        members:
          lat: geo_lat_col
          lng: geo_lng_col
  json_address:
    column: addr_payload
    jsonPath: addr
  money:
    column: money_payload
    jsonPath: money
  raw_payload: raw_payload
  city:
    column: meta_payload
    jsonPath: 'meta["geo.city"]["display name"]'
  first_tag:
    column: tags_payload
    jsonPath: 'tags[0]["label-name"]'
"#;

fn fixture() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile composite/json model");
    (dir, InMemorySemanticProvider::new(snapshot))
}

#[test]
fn composite_bindings_resolve_multicolumn_and_nested_members() {
    let (dir, provider) = fixture();
    let snapshot = provider.snapshot();
    let resolved = snapshot
        .resolve_relation("invoice", IrDialect::Sqlite)
        .expect("resolve")
        .expect("invoice resolves");
    let address = resolved.column("address").expect("address");
    assert!(address.physical_column.is_none());
    assert_eq!(address.members["street"].physical_column.as_deref(), Some("street_col"));
    let geo = &address.members["geo"];
    assert!(geo.physical_column.is_none());
    assert_eq!(geo.members["lat"].physical_column.as_deref(), Some("geo_lat_col"));
    assert_eq!(geo.members["lng"].physical_column.as_deref(), Some("geo_lng_col"));
    assert_eq!(geo.members["lat"].type_name, "string(16)");

    let json_address = resolved.column("json_address").expect("json_address");
    assert_eq!(json_address.json_path.as_deref(), Some("addr"));
    assert_eq!(
        json_address.members["geo"].members["lng"].json_path.as_deref(),
        Some("addr.geo.lng")
    );
    let money = resolved.column("money").expect("money");
    assert_eq!(
        money.members["amount"].json_path.as_deref(),
        Some("money.amount")
    );
    assert_eq!(
        resolved.column("city").expect("city").json_path.as_deref(),
        Some(r#"meta["geo.city"]["display name"]"#)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn nested_members_and_complex_json_paths_lower_per_dialect() {
    let (dir, provider) = fixture();
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let sql_text = "SELECT street, geo_lat, nested_geo_lat, json_geo_lng, money_amount, \
                    city, first_tag, display_name FROM invoice \
                    WHERE geo_lat = 'X' ORDER BY city";
    let cases = [
        (IrDialect::Sqlite, "json_extract(", "json_extract("),
        (IrDialect::Pg, "#>>", "#>>"),
        (IrDialect::Mysql, "JSON_UNQUOTE(JSON_EXTRACT(", "JSON_UNQUOTE(JSON_EXTRACT("),
        (IrDialect::Duckdb, "json_extract_string(", "json_extract_string("),
    ];
    for (dialect, function, function2) in cases {
        let parsed = parse_to_ssa(sql_text, IrDialect::Sqlite, dialect, Some(&ctx))
            .unwrap_or_else(|error| panic!("lower {:?}: {error}", dialect));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("verify {:?}: {errors:?}", dialect));
        let sql = parsed.emit_sql().expect("emit composite/json SQL");
        assert!(sql.contains(function), "{:?} sql: {sql}", dialect);
        assert!(sql.contains(function2), "{:?} sql: {sql}", dialect);
        assert!(sql.contains("street_col"), "{:?} sql: {sql}", dialect);
        assert!(sql.contains("geo_lat_col"), "{:?} sql: {sql}", dialect);
        match dialect {
            IrDialect::Pg => {
                assert!(sql.contains("'{addr,geo,lng}'"), "{:?} sql: {sql}", dialect);
                assert!(sql.contains("'{money,amount}'"), "{:?} sql: {sql}", dialect);
                assert!(
                    sql.contains(r#"'{meta,"geo.city","display name"}'"#),
                    "{:?} sql: {sql}",
                    dialect
                );
                assert!(
                    sql.contains(r#"'{tags,0,"label-name"}'"#),
                    "{:?} sql: {sql}",
                    dialect
                );
                assert!(sql.contains(r#"'{meta,"display.name"}'"#), "{:?} sql: {sql}", dialect);
            }
            _ => {
                assert!(sql.contains("'$.addr.geo.lng'"), "{:?} sql: {sql}", dialect);
                assert!(sql.contains("'$.money.amount'"), "{:?} sql: {sql}", dialect);
                assert!(
                    sql.contains(r#"'$.meta."geo.city"."display name"'"#),
                    "{:?} sql: {sql}",
                    dialect
                );
                assert!(
                    sql.contains(r#"'$.tags[0]."label-name"'"#),
                    "{:?} sql: {sql}",
                    dialect
                );
                assert!(sql.contains(r#"'$.meta."display.name"'"#), "{:?} sql: {sql}", dialect);
            }
        }
    }

    // Composite member metadata is carried on the semantic scan attrs.
    let parsed = parse_to_ssa(
        "SELECT geo_lat FROM invoice",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("lower member query");
    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert!(scan.attrs.keys().any(|key| key.ends_with(".members")
        && matches!(scan.attrs.get(key), Some(Attr::Str(text)) if text.contains("geo_lat_col"))));
    let _ = fs::remove_dir_all(dir);
}

fn compile_case(name: &str, model: &str) -> dendro_semantic::SemanticError {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), model).expect("write invalid model");
    let err = compile_directory(&dir, "default").expect_err("invalid model must fail");
    let _ = fs::remove_dir_all(dir);
    err
}

#[test]
fn composite_binding_and_complex_path_validation_fails_closed() {
    // Missing struct member in a multi-column binding.
    let missing = MODEL.replace(
        r#"      geo:
        members:
          lat: geo_lat_col
          lng: geo_lng_col"#,
        r#"      geo:
        members:
          lat: geo_lat_col"#,
    );
    let err = compile_case("missing_member", &missing);
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("missing member `lng`"), "{}", err.message);

    // Unknown struct member.
    let unknown = MODEL.replace(
        "      street: street_col\n",
        "      street: street_col\n      bogus: nope\n",
    );
    let err = compile_case("unknown_member", &unknown);
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("maps unknown member `bogus`"), "{}", err.message);

    // members on a scalar-typed field.
    let scalar = MODEL.replace(
        "  raw_payload: raw_payload\n",
        "  raw_payload:\n    members:\n      x: y\n",
    );
    let err = compile_case("scalar_members", &scalar);
    assert_eq!(err.code, "semantic_binding");
    assert!(
        err.message.contains("cannot combine members") || err.message.contains("not a declared struct Type"),
        "{}",
        err.message
    );

    // Combining members with column/expr/jsonPath/join fails closed.
    let mixed = MODEL.replace(
        "    members:\n      street: street_col",
        "    column: street_col\n    members:\n      street: street_col",
    );
    let err = compile_case("mixed_members", &mixed);
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("cannot combine members with column/expr/jsonPath/join"), "{}", err.message);

    // expr inside a composite member mapping.
    let expr_member = MODEL.replace(
        "          lat: geo_lat_col\n          lng: geo_lng_col",
        "          lat: geo_lat_col\n          lng: { expr: { op: literal, value: 'x' } }",
    );
    let err = compile_case("expr_member", &expr_member);
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("cannot use expr"), "{}", err.message);

    // Malformed complex JSON path in a Binding jsonPath.
    let bad_json = MODEL.replace(
        r#"    jsonPath: 'meta["geo.city"]["display name"]'"#,
        r#"    jsonPath: 'meta["unterminated]'"#,
    );
    let err = compile_case("bad_json_path", &bad_json);
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("unterminated quoted key"), "{}", err.message);

    // Malformed JSON path in json_get expression.
    let bad_get = MODEL.replace(
        r#"- { op: literal, value: 'meta["display.name"]' }"#,
        r#"- { op: literal, value: 'meta[?]' }"#,
    );
    let err = compile_case("bad_json_get", &bad_get);
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("bracket segment"), "{}", err.message);

    // Unknown nested member path in a member expression.
    let bad_member = MODEL.replace(
        "      member: geo.lat",
        "      member: geo.missing",
    );
    let err = compile_case("bad_member_path", &bad_member);
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("has no member `missing`"), "{}", err.message);

    // Selecting an intermediate composite member as a scalar fails closed.
    let struct_member = MODEL.replace(
        "      member: geo.lat",
        "      member: geo",
    );
    let err = compile_case("struct_member", &struct_member);
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("resolves to composite Type"), "{}", err.message);
}
