//! JSON Schema generation and structural validation for semantic declarations
//! and compiled snapshots.
//!
//! The declaration schema is validated at the parse boundary before serde
//! parsing so schema/struct drift fails closed with a source location.  The
//! validator implements the JSON Schema subset used by the generated schemas
//! (`$ref`, `type`, `enum`, `const`, `required`, `properties`,
//! `additionalProperties`, `items`, `oneOf`, `anyOf`, `minLength`,
//! `minItems`, `minimum`) without adding a runtime dependency.

use std::collections::BTreeSet;

use serde_json::{json, Map, Value};

use crate::error::{SemanticError, SemanticResult};

fn nullable(kind: &str) -> Value {
    json!({ "type": [kind, "null"] })
}

fn string_or_null() -> Value {
    nullable("string")
}

fn bool_or_null() -> Value {
    nullable("boolean")
}

fn expr_ref() -> Value {
    json!({ "$ref": "#/$defs/SemanticExpr" })
}

fn nullable_expr_ref() -> Value {
    json!({ "$ref": "#/$defs/NullableSemanticExpr" })
}

fn nullable_write_plan_ref() -> Value {
    json!({
        "anyOf": [
            { "type": "null" },
            { "$ref": "#/$defs/WritePlan" }
        ]
    })
}

fn array_of(item: Value) -> Value {
    json!({ "type": "array", "items": item })
}

fn ref_schema(name: &str) -> Value {
    json!({ "$ref": format!("#/$defs/{name}") })
}

fn string_schema() -> Value {
    json!({ "type": "string" })
}

fn object_with(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

fn str_map() -> Value {
    json!({
        "type": "object",
        "additionalProperties": { "type": "string" }
    })
}

fn expression_map() -> Value {
    json!({
        "type": "object",
        "additionalProperties": { "$ref": "#/$defs/SemanticExpr" }
    })
}

fn envelope_properties(kind_aliases: &[&str]) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert(
        "apiVersion".to_string(),
        json!({ "type": "string", "const": dendro_aef::semantic::SEMANTIC_API_VERSION }),
    );
    map.insert(
        "kind".to_string(),
        json!({ "type": "string", "enum": kind_aliases }),
    );
    map.insert(
        "id".to_string(),
        json!({ "type": "string", "minLength": 1 }),
    );
    map
}

fn document(
    kind_aliases: &[&str],
    body_properties: Value,
    body_required: &[&str],
) -> Value {
    let mut properties = envelope_properties(kind_aliases);
    if let Value::Object(body) = body_properties {
        for (key, value) in body {
            properties.insert(key, value);
        }
    }
    let mut required = vec!["apiVersion", "kind", "id"];
    required.extend_from_slice(body_required);
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

/// JSON Schema (draft 2020-12) for semantic declaration documents.
pub fn declaration_json_schema() -> Value {
    let field_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "name": string_or_null(),
            "aliases": array_of(json!({ "type": "string" })),
            "labels": {
                "anyOf": [
                    { "type": "null" },
                    str_map()
                ]
            },
            "type": { "type": "string", "minLength": 1 },
            "nullable": bool_or_null(),
            "writable": bool_or_null(),
            "sensitive": bool_or_null(),
            "unique": bool_or_null(),
            "default": nullable_expr_ref(),
            "derived": nullable_expr_ref(),
            "constraints": {
                "anyOf": [
                    { "type": "null" },
                    { "type": "array", "items": { "type": "object" } }
                ]
            },
            "binding": string_or_null(),
            "indexHints": array_of(ref_schema("IndexHint")),
            "index_hints": array_of(ref_schema("IndexHint")),
            "annotations": str_map(),
            "lifecycle": string_or_null(),
            "replacedBy": string_or_null(),
            "replaced_by": string_or_null(),
            "reason": string_or_null()
        }),
        &["id", "type"],
    );

    let index_hint_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "fields": array_of(json!({ "type": "string" })),
            "unique": { "type": "boolean" }
        }),
        &["id"],
    );

    let extensible_schema = object_with(
        json!({
            "fields": { "type": "boolean" },
            "fieldPolicies": { "type": "boolean" },
            "field_policies": { "type": "boolean" },
            "indexHints": { "type": "boolean" },
            "index_hints": { "type": "boolean" },
            "members": { "type": "boolean" }
        }),
        &[],
    );

    let key_schema = object_with(
        json!({
            "fields": array_of(json!({ "type": "string" })),
            "primary": { "type": "boolean" }
        }),
        &[],
    );

    let join_schema = object_with(
        json!({
            "member_fields": array_of(json!({ "type": "string" })),
            "parent_fields": array_of(json!({ "type": "string" }))
        }),
        &[],
    );

    let member_schema = object_with(
        json!({
            "entity": { "type": "string", "minLength": 1 },
            "role": string_or_null(),
            "parent": string_or_null(),
            "ownership": string_or_null(),
            "collection": string_or_null(),
            "cardinality": string_or_null(),
            "versioning": string_or_null(),
            "join": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Join" }
                ]
            },
            "deletePolicy": string_or_null(),
            "delete_policy": string_or_null(),
            "softDeleteField": string_or_null(),
            "soft_delete_field": string_or_null(),
            "softDeleteValue": {},
            "soft_delete_value": {}
        }),
        &["entity"],
    );

    let select_item_schema = json!({
        "oneOf": [
            { "type": "string", "minLength": 1 },
            { "$ref": "#/$defs/SelectMap" }
        ]
    });
    let select_map_schema = object_with(
        json!({
            "field": { "type": "string", "minLength": 1 },
            "as": string_or_null()
        }),
        &["field"],
    );

    let expose_schema = object_with(
        json!({
            "field": { "type": "string", "minLength": 1 },
            "alias": string_or_null()
        }),
        &["field"],
    );

    let extension_policy_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "fields": array_of(json!({ "type": "string" })),
            "actions": array_of(json!({ "type": "string" })),
            "effect": string_or_null(),
            "roles": array_of(json!({ "type": "string" })),
            "condition": nullable_expr_ref()
        }),
        &["id"],
    );

    let field_group_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "fields": array_of(json!({ "type": "string" }))
        }),
        &["id"],
    );

    let scope_schema = object_with(
        json!({
            "dialect": string_or_null(),
            "deployment": string_or_null(),
            "tenant": string_or_null()
        }),
        &[],
    );

    let binding_field_object_schema = object_with(
        json!({
            "column": string_or_null(),
            "expr": nullable_expr_ref(),
            "jsonPath": string_or_null(),
            "json_path": string_or_null(),
            "join": string_or_null(),
            "members": {
                "type": "object",
                "additionalProperties": { "$ref": "#/$defs/BindingField" }
            }
        }),
        &[],
    );
    let binding_field_schema = json!({
        "oneOf": [
            { "type": "string", "minLength": 1 },
            { "$ref": "#/$defs/BindingFieldObject" }
        ]
    });

    let binding_field_group_member_object_schema = object_with(
        json!({
            "column": string_or_null(),
            "jsonPath": string_or_null(),
            "json_path": string_or_null()
        }),
        &[],
    );
    let binding_field_group_member_schema = json!({
        "oneOf": [
            { "type": "string", "minLength": 1 },
            { "$ref": "#/$defs/BindingFieldGroupMemberObject" }
        ]
    });
    let binding_field_group_schema = object_with(
        json!({
            "extension": { "type": "string", "minLength": 1 },
            "extensionId": string_or_null(),
            "extension_id": string_or_null(),
            "group": { "type": "string", "minLength": 1 },
            "groupId": string_or_null(),
            "group_id": string_or_null(),
            "column": string_or_null(),
            "jsonPath": string_or_null(),
            "json_path": string_or_null(),
            "join": string_or_null(),
            "fields": {
                "type": "object",
                "additionalProperties": { "$ref": "#/$defs/BindingFieldGroupMember" }
            }
        }),
        &[],
    );

    let binding_join_pair_schema = object_with(
        json!({
            "left": { "type": "string", "minLength": 1 },
            "right": { "type": "string", "minLength": 1 }
        }),
        &["left", "right"],
    );
    let binding_join_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "parent": string_or_null(),
            "from": string_or_null(),
            "relation": { "type": "string", "minLength": 1 },
            "kind": string_or_null(),
            "on": array_of(ref_schema("BindingJoinPair"))
        }),
        &["id", "relation"],
    );

    let mask_schema = object_with(
        json!({
            "kind": { "type": "string" },
            "replacement": string_or_null(),
            "keep_prefix": nullable("integer"),
            "keep_suffix": nullable("integer")
        }),
        &["kind"],
    );

    let type_field_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "type": { "type": "string", "minLength": 1 },
            "nullable": bool_or_null()
        }),
        &["id", "type"],
    );

    let state_schema = object_with(
        json!({
            "name": { "type": "string", "minLength": 1 },
            "terminal": bool_or_null()
        }),
        &["name"],
    );
    let approval_schema = object_with(
        json!({
            "roles": array_of(string_schema()),
            "approvalsRequired": nullable("integer"),
            "approvals_required": nullable("integer"),
            "rejectTo": string_or_null(),
            "reject_to": string_or_null()
        }),
        &[],
    );
    let transition_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "from": { "type": "string", "minLength": 1 },
            "to": { "type": "string", "minLength": 1 },
            "guard": nullable_expr_ref(),
            "actions": array_of(string_schema()),
            "approval": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/StateApproval" }
                ]
            }
        }),
        &["id", "from", "to"],
    );

    let package_dependency_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "version": string_or_null()
        }),
        &["id"],
    );

    let write_step_schema = object_with(
        json!({
            "op": { "type": "string", "enum": ["insert", "update", "delete", "upsert", "merge"] },
            "relation": string_or_null(),
            "keys": array_of(string_schema()),
            "conflict": array_of(string_schema()),
            "conflict_keys": array_of(string_schema()),
            "conflictKeys": array_of(string_schema()),
            "assignments": array_of(string_schema())
        }),
        &["op"],
    );
    let write_plan_schema = json!({
        "oneOf": [
            write_step_schema,
            object_with(
                json!({ "steps": { "type": "array", "minItems": 1, "items": write_step_schema } }),
                &["steps"],
            )
        ]
    });

    let cross_field_constraint_schema = object_with(
        json!({
            "id": { "type": "string", "minLength": 1 },
            "condition": expr_ref(),
            "message": string_or_null(),
            "code": string_or_null()
        }),
        &["id", "condition"],
    );
    let dictionary_item_schema = object_with(
        json!({
            "code": { "type": "string", "minLength": 1 },
            "label": string_or_null(),
            "labels": {
                "anyOf": [
                    { "type": "null" },
                    str_map()
                ]
            },
            "enabled": bool_or_null(),
            "sortOrder": nullable("integer"),
            "sort_order": nullable("integer"),
            "parent": string_or_null(),
            "attributes": {
                "anyOf": [
                    { "type": "null" },
                    { "type": "object" }
                ]
            }
        }),
        &["code"],
    );

    let mut defs = Map::new();
    // Expression value domains are validated by the semantic expression
    // compiler (`semantic_expr`) so diagnostics keep their stable semantic
    // error codes; write plans have structural schema plus compile-time
    // relation/key/conflict validation (`semantic_binding`).
    defs.insert("SemanticExpr".to_string(), json!({}));
    defs.insert("NullableSemanticExpr".to_string(), json!({}));
    defs.insert("WritePlan".to_string(), write_plan_schema);
    defs.insert("Field".to_string(), field_schema);
    defs.insert("IndexHint".to_string(), index_hint_schema);
    defs.insert("Extensible".to_string(), extensible_schema);
    defs.insert("Key".to_string(), key_schema);
    defs.insert("Join".to_string(), join_schema);
    defs.insert("Member".to_string(), member_schema);
    defs.insert("SelectItem".to_string(), select_item_schema);
    defs.insert("SelectMap".to_string(), select_map_schema);
    defs.insert("Expose".to_string(), expose_schema);
    defs.insert("ExtensionPolicy".to_string(), extension_policy_schema);
    defs.insert("FieldGroup".to_string(), field_group_schema);
    defs.insert("Scope".to_string(), scope_schema);
    defs.insert("BindingField".to_string(), binding_field_schema);
    defs.insert("BindingFieldObject".to_string(), binding_field_object_schema);
    defs.insert(
        "BindingFieldGroupMember".to_string(),
        binding_field_group_member_schema,
    );
    defs.insert(
        "BindingFieldGroupMemberObject".to_string(),
        binding_field_group_member_object_schema,
    );
    defs.insert("BindingFieldGroup".to_string(), binding_field_group_schema);
    defs.insert("BindingJoinPair".to_string(), binding_join_pair_schema);
    defs.insert("BindingJoin".to_string(), binding_join_schema);
    defs.insert("Mask".to_string(), mask_schema);
    defs.insert("TypeField".to_string(), type_field_schema);
    defs.insert("CrossFieldConstraint".to_string(), cross_field_constraint_schema);
    defs.insert("DictionaryItem".to_string(), dictionary_item_schema);
    defs.insert("PackageDependency".to_string(), package_dependency_schema);
    defs.insert("State".to_string(), state_schema);
    defs.insert("StateApproval".to_string(), approval_schema);
    defs.insert("StateTransition".to_string(), transition_schema);

    let entity = document(
        &["Entity"],
        json!({
            "label": string_or_null(),
            "labels": {
                "anyOf": [
                    { "type": "null" },
                    str_map()
                ]
            },
            "versioning": string_or_null(),
            "extensible": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Extensible" }
                ]
            },
            "keys": array_of(ref_schema("Key")),
            "fields": array_of(ref_schema("Field")),
            "crossFieldConstraints": array_of(ref_schema("CrossFieldConstraint")),
            "cross_field_constraints": array_of(ref_schema("CrossFieldConstraint"))
        }),
        &[],
    );
    let aggregate = document(
        &["Aggregate"],
        json!({
            "label": string_or_null(),
            "root": { "type": "string", "minLength": 1 },
            "extensible": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Extensible" }
                ]
            },
            "deletePolicy": string_or_null(),
            "delete_policy": string_or_null(),
            "softDeleteField": string_or_null(),
            "soft_delete_field": string_or_null(),
            "softDeleteValue": {},
            "soft_delete_value": {},
            "members": array_of(ref_schema("Member"))
        }),
        &["root"],
    );
    let view = document(
        &["View"],
        json!({
            "label": string_or_null(),
            "target": { "type": "string", "minLength": 1 },
            "select": array_of(ref_schema("SelectItem")),
            "exclude": array_of(string_schema()),
            "fields": array_of(ref_schema("Field")),
            "persistence": string_or_null(),
            "extensible": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Extensible" }
                ]
            }
        }),
        &["target"],
    );
    let extension = document(
        &["Extension"],
        json!({
            "version": string_or_null(),
            "namespace": string_or_null(),
            "owner": string_or_null(),
            "lifecycle": string_or_null(),
            "target": { "type": "string", "minLength": 1 },
            "fields": array_of(ref_schema("Field")),
            "fieldGroups": array_of(ref_schema("FieldGroup")),
            "field_groups": array_of(ref_schema("FieldGroup")),
            "expose": array_of(ref_schema("Expose")),
            "members": array_of(ref_schema("Member")),
            "policies": array_of(ref_schema("ExtensionPolicy"))
        }),
        &["target"],
    );
    let binding = document(
        &["Binding"],
        json!({
            "target": { "type": "string", "minLength": 1 },
            "scope": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Scope" }
                ]
            },
            "relation": { "type": "string", "minLength": 1 },
            "joins": array_of(ref_schema("BindingJoin")),
            "fields": {
                "type": "object",
                "additionalProperties": { "$ref": "#/$defs/BindingField" }
            },
            "fieldGroups": array_of(ref_schema("BindingFieldGroup")),
            "field_groups": array_of(ref_schema("BindingFieldGroup")),
            "write": nullable_write_plan_ref(),
            "annotations": str_map()
        }),
        &["target", "relation"],
    );
    let policy = document(
        &["Policy"],
        json!({
            "resource": { "type": "string", "minLength": 1 },
            "fields": array_of(string_schema()),
            "actions": array_of(string_schema()),
            "effect": string_or_null(),
            "roles": array_of(string_schema()),
            "condition": nullable_expr_ref(),
            "mask": {
                "anyOf": [
                    { "type": "null" },
                    { "$ref": "#/$defs/Mask" }
                ]
            },
            "lane": string_or_null()
        }),
        &["resource"],
    );
    let type_def = document(
        &["Type"],
        json!({
            "form": string_or_null(),
            "fields": array_of(ref_schema("TypeField")),
            "variants": array_of(string_schema())
        }),
        &[],
    );
    let extension_table = document(
        &["ExtensionTable", "extension_table"],
        json!({
            "label": string_or_null(),
            "fields": array_of(ref_schema("Field"))
        }),
        &[],
    );
    let rule = document(
        &["Rule"],
        json!({
            "target": { "type": "string", "minLength": 1 },
            "when": nullable_expr_ref(),
            "condition": expr_ref(),
            "phase": string_or_null(),
            "severity": string_or_null(),
            "message": string_or_null(),
            "actions": array_of(string_schema())
        }),
        &["target", "condition"],
    );
    let action = document(
        &["Action"],
        json!({
            "target": { "type": "string", "minLength": 1 },
            "when": nullable_expr_ref(),
            "effect": { "type": "string" },
            "message": string_or_null(),
            "field": string_or_null(),
            "value": nullable_expr_ref(),
            "event": string_or_null(),
            "payload": expression_map(),
            "handler": string_or_null(),
            "input": {
                "anyOf": [
                    { "type": "null" },
                    { "type": "object" }
                ]
            },
            "args": {
                "anyOf": [
                    { "type": "null" },
                    { "type": "object" }
                ]
            },
            "arguments": {
                "anyOf": [
                    { "type": "null" },
                    { "type": "object" }
                ]
            }
        }),
        &["target", "effect"],
    );
    let dictionary = document(
        &["Dictionary", "DictionaryBO"],
        json!({
            "label": string_or_null(),
            "labels": {
                "anyOf": [
                    { "type": "null" },
                    str_map()
                ]
            },
            "items": array_of(ref_schema("DictionaryItem"))
        }),
        &[],
    );
    let state_machine = document(
        &["StateMachine", "ApprovalFlow"],
        json!({
            "target": { "type": "string", "minLength": 1 },
            "field": { "type": "string", "minLength": 1 },
            "initial": { "type": "string", "minLength": 1 },
            "states": array_of(ref_schema("State")),
            "transitions": array_of(ref_schema("StateTransition"))
        }),
        &["target", "field", "initial"],
    );
    let search_index = document(
        &["SearchIndex", "Search"],
        json!({
            "target": { "type": "string", "minLength": 1 },
            "fields": array_of(string_schema()),
            "lane": string_or_null(),
            "provider": string_or_null(),
            "language": string_or_null()
        }),
        &["target"],
    );
    let package = document(
        &["Package", "ExtensionPackage"],
        json!({
            "version": string_or_null(),
            "namespace": string_or_null(),
            "label": string_or_null(),
            "description": string_or_null(),
            "dependencies": array_of(ref_schema("PackageDependency")),
            "extensions": array_of(string_schema()),
            "views": array_of(string_schema()),
            "bindings": array_of(string_schema()),
            "policies": array_of(string_schema()),
            "types": array_of(string_schema()),
            "extensionTables": array_of(string_schema()),
            "extension_tables": array_of(string_schema()),
            "rules": array_of(string_schema()),
            "actions": array_of(string_schema())
        }),
        &[],
    );

    for (name, value) in [
        ("EntityDocument", entity),
        ("AggregateDocument", aggregate),
        ("ViewDocument", view),
        ("ExtensionDocument", extension),
        ("BindingDocument", binding),
        ("PolicyDocument", policy),
        ("TypeDocument", type_def),
        ("ExtensionTableDocument", extension_table),
        ("RuleDocument", rule),
        ("ActionDocument", action),
        ("DictionaryDocument", dictionary),
        ("StateMachineDocument", state_machine),
        ("SearchIndexDocument", search_index),
        ("PackageDocument", package),
    ] {
        defs.insert(name.to_string(), value);
    }

    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://dendrodb.dev/schema/semantic-declarations-v1.json",
        "title": "dendro semantic declarations v1",
        "oneOf": [
            { "$ref": "#/$defs/EntityDocument" },
            { "$ref": "#/$defs/AggregateDocument" },
            { "$ref": "#/$defs/ViewDocument" },
            { "$ref": "#/$defs/ExtensionDocument" },
            { "$ref": "#/$defs/BindingDocument" },
            { "$ref": "#/$defs/PolicyDocument" },
            { "$ref": "#/$defs/TypeDocument" },
            { "$ref": "#/$defs/ExtensionTableDocument" },
            { "$ref": "#/$defs/RuleDocument" },
            { "$ref": "#/$defs/ActionDocument" },
            { "$ref": "#/$defs/DictionaryDocument" },
            { "$ref": "#/$defs/StateMachineDocument" },
            { "$ref": "#/$defs/SearchIndexDocument" },
            { "$ref": "#/$defs/PackageDocument" }
        ],
        "$defs": Value::Object(defs)
    })
}

/// JSON Schema for the top-level compiled semantic snapshot document.
///
/// Nested compiled IR objects remain governed by `dendro-ir` serde contracts;
/// this schema pins the snapshot envelope and relation-map structure.
pub fn snapshot_json_schema() -> Value {
    let object_map = || {
        json!({
            "type": "object",
            "additionalProperties": { "type": "object" }
        })
    };
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://dendrodb.dev/schema/semantic-snapshot-v1.json",
        "title": "dendro compiled semantic snapshot v1",
        "type": "object",
        "required": [
            "api_version", "scope", "snapshot_id", "content_hash",
            "entities", "aggregates", "views", "extensions", "bindings",
            "policies", "types", "dictionaries", "packages", "extension_tables", "rules",
            "actions", "state_machines", "search_indexes", "provenance"
        ],
        "properties": {
            "api_version": { "type": "string", "const": dendro_aef::semantic::SEMANTIC_API_VERSION },
            "scope": { "type": "string" },
            "snapshot_id": { "type": "string" },
            "content_hash": { "type": "string" },
            "entities": object_map(),
            "aggregates": object_map(),
            "views": object_map(),
            "extensions": object_map(),
            "bindings": object_map(),
            "policies": object_map(),
            "types": object_map(),
            "dictionaries": object_map(),
            "packages": object_map(),
            "extension_tables": object_map(),
            "rules": object_map(),
            "actions": object_map(),
            "state_machines": object_map(),
            "search_indexes": object_map(),
            "provenance": {
                "type": "object",
                "additionalProperties": {
                    "type": "array",
                    "items": { "type": "string" }
                }
            }
        },
        "additionalProperties": false
    })
}

fn type_matches(kind: &str, instance: &Value) -> bool {
    match kind {
        "object" => instance.is_object(),
        "array" => instance.is_array(),
        "string" => instance.is_string(),
        "boolean" => instance.is_boolean(),
        "null" => instance.is_null(),
        "number" => instance.is_number(),
        "integer" => instance.is_i64() || instance.is_u64(),
        _ => true,
    }
}

fn resolve_ref<'a>(root: &'a Value, reference: &str) -> Result<&'a Value, String> {
    let Some(pointer) = reference.strip_prefix('#') else {
        return Err(format!("only local $ref is supported, got `{reference}`"));
    };
    if pointer.is_empty() {
        return Ok(root);
    }
    let Some(pointer) = pointer.strip_prefix('/') else {
        return Err(format!("malformed $ref `{reference}`"));
    };
    let mut node = root;
    for segment in pointer.split('/') {
        let segment = segment.replace("~1", "/").replace("~0", "~");
        let Some(next) = node.get(&segment) else {
            return Err(format!("unresolved $ref `{reference}`"));
        };
        node = next;
    }
    Ok(node)
}

fn validate_node(
    root: &Value,
    schema: &Value,
    instance: &Value,
    path: &str,
) -> Result<(), String> {
    let Some(obj) = schema.as_object() else {
        return Err(format!("{path}: schema node must be an object"));
    };
    if let Some(reference) = obj.get("$ref").and_then(Value::as_str) {
        let target = resolve_ref(root, reference)?;
        return validate_node(root, target, instance, path);
    }
    if let Some(branches) = obj.get("oneOf").and_then(Value::as_array) {
        let matches = branches
            .iter()
            .filter(|schema| validate_node(root, schema, instance, path).is_ok())
            .count();
        if matches != 1 {
            return Err(format!(
                "{path}: value matches {matches} oneOf branches (expected exactly 1)"
            ));
        }
        return Ok(());
    }
    if let Some(branches) = obj.get("anyOf").and_then(Value::as_array) {
        let matches = branches
            .iter()
            .any(|schema| validate_node(root, schema, instance, path).is_ok());
        if !matches {
            return Err(format!("{path}: value matches no anyOf branch"));
        }
        return Ok(());
    }
    if let Some(branches) = obj.get("allOf").and_then(Value::as_array) {
        for schema in branches {
            validate_node(root, schema, instance, path)?;
        }
    }
    if let Some(constant) = obj.get("const") {
        if instance != constant {
            return Err(format!(
                "{path}: expected constant `{constant}`, got `{instance}`"
            ));
        }
    }
    if let Some(values) = obj.get("enum").and_then(Value::as_array) {
        if !values.iter().any(|value| value == instance) {
            return Err(format!(
                "{path}: value `{instance}` is not one of the allowed enum values"
            ));
        }
    }
    if let Some(types) = obj.get("type") {
        let matched = match types {
            Value::String(kind) => type_matches(kind, instance),
            Value::Array(kinds) => kinds
                .iter()
                .filter_map(Value::as_str)
                .any(|kind| type_matches(kind, instance)),
            _ => false,
        };
        if !matched {
            return Err(format!(
                "{path}: expected type {types}, got `{instance}`"
            ));
        }
    }
    if let Some(text) = instance.as_str() {
        if let Some(min) = obj.get("minLength").and_then(Value::as_u64) {
            if text.chars().count() < min as usize {
                return Err(format!("{path}: string shorter than {min} chars"));
            }
        }
    }
    if let Some(value) = instance.as_i64() {
        if let Some(min) = obj.get("minimum").and_then(Value::as_i64) {
            if value < min {
                return Err(format!("{path}: number {value} below minimum {min}"));
            }
        }
    }
    if let Some(items) = instance.as_array() {
        if let Some(min) = obj.get("minItems").and_then(Value::as_u64) {
            if items.len() < min as usize {
                return Err(format!("{path}: array shorter than {min} items"));
            }
        }
        if let Some(item_schema) = obj.get("items") {
            for (index, item) in items.iter().enumerate() {
                validate_node(root, item_schema, item, &format!("{path}[{index}]"))?;
            }
        }
    }
    if let Some(map) = instance.as_object() {
        let required = obj
            .get("required")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for field in required {
            let Some(field) = field.as_str() else {
                continue;
            };
            if !map.contains_key(field) {
                return Err(format!("{path}: missing required property `{field}`"));
            }
        }
        let properties = obj.get("properties").and_then(Value::as_object);
        let additional = obj.get("additionalProperties");
        for (key, value) in map {
            let child_path = format!("{path}.{key}");
            if let Some(property_schema) = properties.and_then(|props| props.get(key)) {
                validate_node(root, property_schema, value, &child_path)?;
                continue;
            }
            match additional {
                Some(Value::Bool(false)) => {
                    return Err(format!("{path}: unknown property `{key}`"));
                }
                Some(schema @ Value::Object(_)) => {
                    validate_node(root, schema, value, &child_path)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Validate one JSON value against a JSON Schema value.
pub fn validate_json_schema(instance: &Value, schema: &Value) -> Result<(), String> {
    validate_node(schema, schema, instance, "$")
}

/// Validate a declaration document before serde parsing.
pub(crate) fn validate_declaration_value(source: &str, value: &Value) -> SemanticResult<()> {
    validate_json_schema(value, &declaration_json_schema()).map_err(|error| {
        SemanticError::new(
            "semantic_parse",
            format!("{source}: declaration schema validation failed: {error}"),
        )
    })
}

/// Public declaration-document validation helper.
pub fn validate_declaration(value: &Value) -> SemanticResult<()> {
    validate_json_schema(value, &declaration_json_schema()).map_err(|error| {
        SemanticError::new(
            "semantic_parse",
            format!("declaration schema validation failed: {error}"),
        )
    })
}

/// Validate a compiled snapshot document against the snapshot schema.
pub fn validate_snapshot_document(value: &Value) -> SemanticResult<()> {
    validate_json_schema(value, &snapshot_json_schema()).map_err(|error| {
        SemanticError::new(
            "semantic_parse",
            format!("snapshot schema validation failed: {error}"),
        )
    })
}

/// Property names generated for a schema definition (used by drift tests).
pub fn schema_definition_properties(def: &str) -> SemanticResult<BTreeSet<String>> {
    let schema = declaration_json_schema();
    let node = schema
        .get("$defs")
        .and_then(|defs| defs.get(def))
        .ok_or_else(|| {
            SemanticError::new("semantic_parse", format!("schema definition `{def}` not found"))
        })?;
    let properties = node
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            SemanticError::new(
                "semantic_parse",
                format!("schema definition `{def}` has no properties"),
            )
        })?;
    Ok(properties.keys().cloned().collect())
}
