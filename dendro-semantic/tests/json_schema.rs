//! JSON Schema generation, declaration validation and declaration-struct drift checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_semantic::{
    compile_directory, declaration_json_schema, schema_definition_properties, snapshot_json_schema,
    validate_declaration, validate_snapshot_document,
};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_json_schema_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn sample_documents() -> Vec<Value> {
    vec![
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Entity",
            "id": "sales.order",
            "label": "Order",
            "versioning": "latest",
            "extensible": { "fields": true, "fieldPolicies": true, "indexHints": true },
            "keys": [{ "fields": ["id"], "primary": true }],
            "fields": [
                { "id": "id", "type": "integer", "nullable": false, "writable": false },
                {
                    "id": "code",
                    "type": "string(16)",
                    "aliases": ["order_code"],
                    "default": { "op": "literal", "value": "X" },
                    "derived": { "op": "upper", "args": [{ "op": "field", "ref": "entity:sales.order#id" }] },
                    "indexHints": [{ "id": "ix", "fields": ["entity:sales.order#code"], "unique": false }],
                    "annotations": { "acme.label": "Code" }
                }
            ]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Aggregate",
            "id": "sales.order",
            "root": "entity:sales.order",
            "extensible": { "members": true },
            "members": [{
                "entity": "entity:sales.order_line",
                "role": "child",
                "parent": "entity:sales.order",
                "ownership": "owned",
                "collection": "lines",
                "cardinality": "many",
                "versioning": "inherit",
                "join": { "member_fields": ["entity:sales.order_line#order_id"], "parent_fields": ["entity:sales.order#id"] }
            }]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "View",
            "id": "sales.order.form",
            "target": "aggregate:sales.order",
            "select": ["*", { "field": "lines.*", "as": "line" }],
            "exclude": ["lines.sku"],
            "fields": [{ "id": "line_count", "type": "integer", "derived": { "op": "count", "input": { "op": "collection", "ref": "lines" } } }],
            "persistence": "inline",
            "extensible": { "fields": true }
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Extension",
            "id": "acme.esg",
            "version": "1.0.0",
            "namespace": "acme",
            "owner": "ACME",
            "lifecycle": "active",
            "target": "entity:sales.order",
            "fields": [{ "id": "eco", "type": "string(1)", "lifecycle": "deprecated", "reason": "use eco2" }],
            "fieldGroups": [{ "id": "eco_group", "fields": ["eco"] }],
            "field_groups": [{ "id": "eco_group", "fields": ["eco"] }],
            "expose": [{ "field": "entity:sales.order#order_no", "alias": "code" }],
            "members": [],
            "policies": [{ "id": "acme.esg.deny", "fields": ["extension:acme.esg#eco"], "actions": ["read"], "effect": "deny", "condition": { "op": "literal", "value": true } }]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Binding",
            "id": "b.order",
            "target": "entity:sales.order",
            "scope": { "dialect": "pg", "deployment": "prod", "tenant": "t1" },
            "relation": "public.orders",
            "joins": [{ "id": "ext", "parent": "base", "from": "base", "relation": "public.order_ext", "kind": "left", "on": [{ "left": "id", "right": "order_id" }] }],
            "fields": {
                "id": "id",
                "code": {
                    "column": "payload",
                    "expr": { "op": "literal", "value": 1 },
                    "jsonPath": "a.b",
                    "members": { "street": "street_col", "geo": { "members": { "lat": "lat_col" } } }
                }
            },
            "fieldGroups": [{
                "extension": "acme.esg",
                "group": "eco_group",
                "column": "extmap",
                "jsonPath": "eco",
                "fields": {
                    "eco": "eco_value",
                    "carbon": { "jsonPath": "metrics.carbon" }
                }
            }],
            "write": { "op": "update", "relation": "public.orders", "keys": ["id"] },
            "annotations": { "acme.owner": "sales" }
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Policy",
            "id": "row.tenant",
            "resource": "entity:sales.order",
            "fields": ["entity:sales.order#code"],
            "actions": ["read"],
            "effect": "allow",
            "roles": ["clerk"],
            "condition": { "op": "eq", "args": [{ "op": "field", "ref": "entity:sales.order#id" }, { "op": "literal", "value": 1 }] },
            "mask": { "kind": "partial", "keep_prefix": 1, "keep_suffix": 1, "replacement": "*" },
            "lane": "semantic_filter"
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Type",
            "id": "common.Money",
            "form": "struct",
            "fields": [{ "id": "amount", "type": "decimal(18,2)", "nullable": false }],
            "variants": []
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "ExtensionTable",
            "id": "acme.ext",
            "label": "Ext",
            "fields": [{ "id": "code", "type": "string(8)" }]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "extension_table",
            "id": "acme.ext2",
            "fields": []
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Rule",
            "id": "rule.check",
            "target": "entity:sales.order",
            "when": { "op": "literal", "value": true },
            "condition": { "op": "literal", "value": true },
            "severity": "error",
            "message": "bad",
            "actions": ["action.reject"]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Action",
            "id": "action.reject",
            "target": "entity:sales.order",
            "when": { "op": "literal", "value": true },
            "effect": "set_field",
            "field": "code",
            "value": { "op": "literal", "value": "X" },
            "event": "changed",
            "payload": { "x": { "op": "literal", "value": 1 } }
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "SearchIndex",
            "id": "orders_search",
            "target": "entity:sales.order",
            "fields": ["code"],
            "lane": "db_native",
            "language": "simple"
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Search",
            "id": "orders_external",
            "target": "entity:sales.order",
            "fields": ["code"],
            "lane": "external",
            "provider": "memory"
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "Package",
            "id": "acme.pkg",
            "version": "1.0.0",
            "namespace": "acme",
            "label": "ACME",
            "description": "desc",
            "dependencies": [{ "id": "core", "version": "1" }],
            "extensions": ["acme.esg"],
            "views": ["sales.order.form"],
            "bindings": ["b.order"],
            "policies": ["row.tenant"],
            "types": ["common.Money"],
            "extensionTables": ["acme.ext"],
            "extension_tables": ["acme.ext2"],
            "rules": ["rule.check"],
            "actions": ["action.reject"]
        }),
        json!({
            "apiVersion": "dendro.semantic/v1",
            "kind": "ExtensionPackage",
            "id": "acme.pkg2"
        }),
    ]
}

#[test]
fn schema_accepts_all_declaration_kinds_and_rejects_structural_errors() {
    let schema = declaration_json_schema();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    for document in sample_documents() {
        validate_declaration(&document)
            .unwrap_or_else(|error| panic!("sample rejected: {error}\n{document}"));
    }

    let base = sample_documents().remove(0);
    let cases: Vec<(&str, Value)> = vec![
        (
            "missing apiVersion",
            {
                let mut doc = base.clone();
                doc.as_object_mut().unwrap().remove("apiVersion");
                doc
            },
        ),
        (
            "unknown kind",
            {
                let mut doc = base.clone();
                doc["kind"] = json!("Unknown");
                doc
            },
        ),
        (
            "unknown property",
            {
                let mut doc = base.clone();
                doc["extra"] = json!(true);
                doc
            },
        ),
        (
            "wrong field type",
            {
                let mut doc = base.clone();
                doc["fields"][0]["nullable"] = json!("yes");
                doc
            },
        ),
        (
            "invalid view select item",
            {
                let mut doc = sample_documents()[2].clone();
                doc["select"] = json!([{ "field": 1 }]);
                doc
            },
        ),
        (
            "invalid binding field object",
            {
                let mut doc = sample_documents()[4].clone();
                doc["fields"]["bad"] = json!({ "unknown": "x" });
                doc
            },
        ),
        (
            "invalid policy mask",
            {
                let mut doc = sample_documents()[5].clone();
                doc["mask"] = json!({ "kind": 12 });
                doc
            },
        ),
    ];
    for (name, document) in cases {
        let error = validate_declaration(&document).expect_err(name);
        assert_eq!(error.code, "semantic_parse", "{name}: {error}");
        assert!(
            error.message.contains("declaration schema validation failed"),
            "{name}: {error}"
        );
    }
}

#[test]
fn snapshot_schema_validates_compiled_snapshot_document() {
    let dir = temp_dir("snapshot");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
"#,
    )
    .expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile");
    let document = serde_json::to_value(&snapshot).expect("snapshot json");
    validate_snapshot_document(&document).expect("snapshot schema");
    let schema = snapshot_json_schema();
    assert!(schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "snapshot_id"));

    let mut broken = document;
    broken.as_object_mut().unwrap().remove("snapshot_id");
    let err = validate_snapshot_document(&broken).expect_err("missing snapshot_id");
    assert_eq!(err.code, "semantic_parse");
    let _ = fs::remove_dir_all(dir);
}

fn raw_struct_properties(source: &str, name: &str) -> BTreeSet<String> {
    let needle = format!("struct {name} {{");
    let start = source
        .find(&needle)
        .unwrap_or_else(|| panic!("struct {name} not found in declaration.rs"));
    let block = &source[start + needle.len()..];
    let mut depth = 1i32;
    let mut lines = Vec::new();
    for line in block.lines() {
        if line.trim() == "}" && depth == 1 {
            break;
        }
        if line.contains('{') {
            depth += 1;
        }
        if line.contains('}') {
            depth -= 1;
        }
        lines.push(line);
    }
    let mut props = BTreeSet::new();
    let mut pending = String::new();
    let mut attr_depth = 0i32;
    for line in lines {
        let trimmed = line.trim();
        if attr_depth > 0 || trimmed.starts_with("#[serde(") {
            pending.push_str(trimmed);
            attr_depth += trimmed.matches('(').count() as i32;
            attr_depth -= trimmed.matches(')').count() as i32;
            continue;
        }
        if trimmed.starts_with("///") || trimmed.is_empty() {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("pub ") else {
            pending.clear();
            continue;
        };
        let field = rest.split(':').next().unwrap_or("").trim().to_string();
        if pending.contains("skip") {
            pending.clear();
            continue;
        }
        let quoted_values = |key: &str| -> Vec<String> {
            let mut out = Vec::new();
            let mut rest = pending.as_str();
            let pattern = format!("{key} = \"");
            while let Some(pos) = rest.find(&pattern) {
                let after = &rest[pos + pattern.len()..];
                if let Some(end) = after.find('"') {
                    out.push(after[..end].to_string());
                    rest = &after[end + 1..];
                } else {
                    break;
                }
            }
            out
        };
        let renamed = quoted_values("rename");
        if let Some(name) = renamed.first() {
            props.insert(name.clone());
        } else {
            props.insert(field);
        }
        for alias in quoted_values("alias") {
            props.insert(alias);
        }
        pending.clear();
        attr_depth = 0;
    }
    props
}

#[test]
fn schema_properties_stay_aligned_with_raw_declaration_structs() {
    let source = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/declaration.rs"))
        .expect("read declaration.rs");
    let envelope: BTreeSet<String> = ["apiVersion", "kind", "id"]
        .into_iter()
        .map(str::to_string)
        .collect();
    let documents: BTreeMap<&str, &str> = BTreeMap::from([
        ("EntityDocument", "RawEntityBody"),
        ("AggregateDocument", "RawAggregateBody"),
        ("ViewDocument", "RawViewBody"),
        ("ExtensionDocument", "RawExtensionBody"),
        ("BindingDocument", "RawBindingBody"),
        ("PolicyDocument", "RawPolicyBody"),
        ("TypeDocument", "RawTypeBody"),
        ("DictionaryDocument", "RawDictionaryBody"),
        ("ExtensionTableDocument", "RawExtensionTableBody"),
        ("RuleDocument", "RawRuleBody"),
        ("ActionDocument", "RawActionBody"),
        ("StateMachineDocument", "RawStateMachineBody"),
        ("SearchIndexDocument", "RawSearchIndexBody"),
        ("PackageDocument", "RawPackageBody"),
    ]);
    for (def, raw_struct) in documents {
        let mut expected = envelope.clone();
        expected.extend(raw_struct_properties(&source, raw_struct));
        let actual = schema_definition_properties(def).expect(def);
        assert_eq!(actual, expected, "schema definition {def} drifted from {raw_struct}");
    }
    let nested: BTreeMap<&str, &str> = BTreeMap::from([
        ("Field", "RawField"),
        ("IndexHint", "RawIndexHint"),
        ("Extensible", "RawExtensible"),
        ("Key", "RawKey"),
        ("Join", "RawJoin"),
        ("Member", "RawMember"),
        ("SelectMap", "RawSelectMap"),
        ("Expose", "RawExpose"),
        ("ExtensionPolicy", "RawExtensionPolicy"),
        ("FieldGroup", "RawFieldGroup"),
        ("Scope", "RawScope"),
        ("BindingFieldObject", "RawBindingFieldObject"),
        ("BindingFieldGroupMemberObject", "RawBindingFieldGroupMemberObject"),
        ("BindingFieldGroup", "RawBindingFieldGroup"),
        ("BindingJoinPair", "RawBindingJoinPair"),
        ("BindingJoin", "RawBindingJoin"),
        ("Mask", "RawMask"),
        ("TypeField", "RawTypeField"),
        ("CrossFieldConstraint", "RawCrossFieldConstraint"),
        ("DictionaryItem", "RawDictionaryItem"),
        ("State", "RawState"),
        ("StateApproval", "RawApproval"),
        ("StateTransition", "RawTransition"),
        ("PackageDependency", "RawPackageDependency"),
    ]);
    for (def, raw_struct) in nested {
        let expected = raw_struct_properties(&source, raw_struct);
        let actual = schema_definition_properties(def).expect(def);
        assert_eq!(actual, expected, "schema definition {def} drifted from {raw_struct}");
    }
}
