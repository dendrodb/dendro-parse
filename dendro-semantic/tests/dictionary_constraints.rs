//! Dictionary BO, multilingual labels and value-constraint compile/runtime
//! validation.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_semantic::{
    build_migration_plan, check_snapshot_compatibility, compile_directory, DictionaryRuntime,
    ValueConstraintValidator,
};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_dict_constraints_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Dictionary
id: common.currency
label: Currencies
labels: { en: Currencies, zh-CN: 币种 }
items:
  - code: USD
    label: US Dollar
    labels: { en: US Dollar, zh-CN: 美元 }
    sortOrder: 2
    attributes: { symbol: "$" }
  - code: CNY
    label: Chinese Yuan
    labels: { zh-CN: 人民币 }
    sortOrder: 1
  - code: EUR
    label: Euro
    enabled: false
    sortOrder: 3
  - code: GBP
    label: Pound Sterling
    sortOrder: 4
---
apiVersion: dendro.semantic/v1
kind: Dictionary
id: common.region
label: Regions
items:
  - { code: GLOBAL, label: Global, sortOrder: 0 }
  - { code: CN, label: China, labels: { zh-CN: 中国 }, parent: GLOBAL, sortOrder: 1 }
  - { code: BJ, label: Beijing, labels: { zh-CN: 北京 }, parent: CN, sortOrder: 2 }
  - { code: SH, label: Shanghai, parent: CN, sortOrder: 1 }
  - { code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
label: Sales Order
labels: { en: Sales Order, zh-CN: 销售订单 }
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: currency, type: "dictionary:common.currency", nullable: true, writable: true, labels: { zh-CN: 币种 } }
  - id: amount
    type: decimal(18,2)
    nullable: true
    writable: true
    labels: { en: Amount, zh-CN: 金额 }
    constraints:
      - kind: range
        min: 0
        max: 1000000
      - kind: currency
        precision: 10
        scale: 2
        currencies: [USD, CNY]
        currencyField: currency
  - id: status
    type: string(16)
    nullable: true
    writable: true
    constraints:
      - kind: enum
        values: [draft, confirmed]
  - id: qty
    type: integer
    nullable: true
    writable: true
    constraints:
      - { kind: range, min: 1, max: 100, exclusiveMax: true }
  - id: weight
    type: decimal(10,2)
    nullable: true
    writable: true
    constraints:
      - { kind: unit, allowedUnits: [kg, g], unitField: weight_unit }
  - id: weight_unit
    type: string(8)
    nullable: true
    writable: true
crossFieldConstraints:
  - id: confirmed_requires_amount
    code: confirmed_amount_required
    message: confirmed orders require positive amount
    condition:
      op: or
      args:
        - op: ne
          args:
            - { op: field, ref: "entity:sales.order#status" }
            - { op: literal, value: confirmed }
        - op: gt
          args:
            - { op: field, ref: "entity:sales.order#amount" }
            - { op: literal, value: 0 }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  currency: currency
  amount: amount
  status: status
  qty: qty
  weight: weight
  weight_unit: weight_unit
write: { op: update, relation: orders, keys: [id] }
"#;

fn compile_model(
    name: &str,
    model: &str,
) -> dendro_semantic::SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), model).expect("write model");
    compile_directory(&dir, "default")
}

fn compile_in_dir(
    dir: &Path,
    model: &str,
) -> dendro_semantic::SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    fs::write(dir.join("model.yaml"), model).expect("write model");
    compile_directory(dir, "default")
}

fn valid_record() -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("id".to_string(), json!(1)),
        ("currency".to_string(), json!("USD")),
        ("amount".to_string(), json!(123.45)),
        ("status".to_string(), json!("confirmed")),
        ("qty".to_string(), json!(5)),
        ("weight".to_string(), json!(2.5)),
        ("weight_unit".to_string(), json!("kg")),
    ])
}

#[test]
fn dictionary_runtime_lookup_labels_order_and_hierarchy() {
    let snapshot = compile_model("dictionary", MODEL).expect("compile");
    let runtime = DictionaryRuntime::new(snapshot.clone());
    assert_eq!(runtime.dictionaries().len(), 2);

    let usd = runtime
        .validate_code("common.currency", "usd", true)
        .expect("case-insensitive enabled code");
    assert_eq!(usd.code, "USD");
    let eur = runtime
        .validate_code("common.currency", "EUR", false)
        .expect("disabled resolves for inspection");
    assert!(!eur.enabled);
    let err = runtime
        .validate_code("common.currency", "EUR", true)
        .expect_err("disabled code rejected when enabled required");
    assert_eq!(err.code, "semantic_dictionary");
    let err = runtime
        .resolve_item("common.currency", "XXX")
        .expect_err("missing code");
    assert_eq!(err.code, "semantic_dictionary");
    let enabled: Vec<&str> = runtime
        .enabled_items("common.currency")
        .unwrap()
        .into_iter()
        .map(|item| item.code.as_str())
        .collect();
    assert_eq!(enabled, vec!["CNY", "USD", "GBP"]);

    assert_eq!(
        runtime
            .dictionary_label("common.currency", "zh-CN")
            .unwrap(),
        Some("币种".to_string())
    );
    assert_eq!(
        runtime
            .item_label("common.currency", "USD", "zh-CN")
            .unwrap(),
        Some("美元".to_string())
    );
    // Requested locale absent -> base language fallback; base absent -> label
    // fallback; labels-only item falls back to the only locale.
    assert_eq!(
        runtime
            .item_label("common.currency", "USD", "en-US")
            .unwrap(),
        Some("US Dollar".to_string()),
        "en-US base en resolves item label"
    );
    assert_eq!(
        runtime.item_label("common.currency", "CNY", "en").unwrap(),
        Some("Chinese Yuan".to_string())
    );
    assert_eq!(
        runtime.item_label("common.region", "CN", "zh-TW").unwrap(),
        Some("中国".to_string())
    );

    let roots: Vec<&str> = runtime
        .children("common.region", None)
        .unwrap()
        .into_iter()
        .map(|item| item.code.as_str())
        .collect();
    assert_eq!(roots, vec!["GLOBAL"]);
    let global_children: Vec<&str> = runtime
        .children("common.region", Some("GLOBAL"))
        .unwrap()
        .into_iter()
        .map(|item| item.code.as_str())
        .collect();
    assert_eq!(global_children, vec!["CN"]);
    let cn_children: Vec<&str> = runtime
        .children("common.region", Some("CN"))
        .unwrap()
        .into_iter()
        .map(|item| item.code.as_str())
        .collect();
    assert_eq!(cn_children, vec!["SH", "BJ"]);
    let ancestors: Vec<&str> = runtime
        .ancestors("common.region", "BJ")
        .unwrap()
        .into_iter()
        .map(|item| item.code.as_str())
        .collect();
    assert_eq!(ancestors, vec!["GLOBAL", "CN"]);

    // Entity/field multilingual labels and dictionary-typed field resolution.
    let entity = snapshot.entity("sales.order").expect("entity");
    assert_eq!(entity.localized_label("zh-CN").as_deref(), Some("销售订单"));
    assert_eq!(entity.localized_label("fr").as_deref(), Some("Sales Order"));
    let amount = snapshot.entity_field("sales.order", "amount").unwrap();
    assert_eq!(amount.localized_label("zh-CN").as_deref(), Some("金额"));
    assert_eq!(amount.localized_label("en").as_deref(), Some("Amount"));
    assert_eq!(
        snapshot
            .entity_field("sales.order", "currency")
            .unwrap()
            .localized_label("zh-cn")
            .as_deref(),
        Some("币种")
    );
}

#[test]
fn value_constraints_validate_dictionary_enum_range_currency_unit_and_cross_field() {
    let snapshot = compile_model("constraints", MODEL).expect("compile");
    let validator = ValueConstraintValidator::new(snapshot);

    let report = validator
        .validate_record("sales.order", &valid_record())
        .expect("valid record validation");
    assert!(report.valid, "{:?}", report.violations);
    assert!(report.violations.is_empty());

    // Dictionary-typed field rejects disabled/unknown/non-string codes.
    for bad_currency in [json!("EUR"), json!("XXX"), json!(42)] {
        let mut record = valid_record();
        record.insert("currency".into(), bad_currency);
        let report = validator.validate_record("sales.order", &record).unwrap();
        assert!(!report.valid);
        assert!(report
            .violations
            .iter()
            .any(|violation| violation.code == "dictionary_value"));
    }

    // Enum constraint.
    let mut record = valid_record();
    record.insert("status".into(), json!("cancelled"));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report
        .violations
        .iter()
        .any(|violation| violation.code == "constraint_enum"
            && violation.field_id.as_deref() == Some("status")));

    // Range constraints (inclusive min, exclusive max).
    for bad_qty in [json!(0), json!(100), json!(-5)] {
        let mut record = valid_record();
        record.insert("qty".into(), bad_qty);
        let report = validator.validate_record("sales.order", &record).unwrap();
        assert!(report
            .violations
            .iter()
            .any(|violation| violation.code == "constraint_range"
                && violation.field_id.as_deref() == Some("qty")));
    }
    let mut record = valid_record();
    record.insert("qty".into(), json!(99));
    assert!(
        validator
            .validate_record("sales.order", &record)
            .unwrap()
            .valid
    );

    // Currency precision/scale and companion currency coupling.
    let mut record = valid_record();
    record.insert("amount".into(), json!(1.234));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report.violations.iter().any(|violation| {
        violation.code == "constraint_currency" && violation.constraint.ends_with(":scale")
    }));
    let mut record = valid_record();
    record.insert("amount".into(), json!(123456789.0));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report.violations.iter().any(|violation| {
        violation.code == "constraint_currency" && violation.constraint.ends_with(":precision")
    }));
    let mut record = valid_record();
    record.insert("currency".into(), json!("GBP"));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report.violations.iter().any(|violation| {
        violation.code == "constraint_currency" && violation.constraint.ends_with(":currency_field")
    }));
    let mut record = valid_record();
    record.remove("currency");
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report.violations.iter().any(|violation| {
        violation.code == "constraint_currency" && violation.constraint.ends_with(":currency_field")
    }));

    // Unit constraint and numeric requirement.
    let mut record = valid_record();
    record.insert("weight_unit".into(), json!("lb"));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report.violations.iter().any(|violation| {
        violation.code == "constraint_unit" && violation.field_id.as_deref() == Some("weight")
    }));
    let mut record = valid_record();
    record.remove("weight_unit");
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report
        .violations
        .iter()
        .any(|violation| violation.code == "constraint_unit"));
    let mut record = valid_record();
    record.insert("weight".into(), json!("heavy"));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(report
        .violations
        .iter()
        .any(|violation| violation.code == "constraint_unit"));

    // Cross-field constraint: confirmed requires positive amount.
    let mut record = valid_record();
    record.insert("amount".into(), json!(0));
    let report = validator.validate_record("sales.order", &record).unwrap();
    assert!(!report.valid);
    assert_eq!(report.violations.len(), 1);
    let violation = &report.violations[0];
    assert_eq!(violation.field_id, None);
    assert_eq!(
        violation.constraint,
        "cross_field:confirmed_requires_amount"
    );
    assert_eq!(violation.code, "confirmed_amount_required");
    assert_eq!(
        violation.message,
        "confirmed orders require positive amount"
    );
    let err = validator
        .validate_record_strict("sales.order", &record)
        .expect_err("strict rejects violation");
    assert_eq!(err.code, "semantic_constraint_validation");
    assert!(err.message.contains("confirmed_amount_required"));

    let mut draft = valid_record();
    draft.insert("status".into(), json!("draft"));
    draft.insert("amount".into(), json!(0));
    assert!(
        validator
            .validate_record("sales.order", &draft)
            .unwrap()
            .valid
    );
}

#[test]
fn dictionary_label_constraint_declarations_validate_and_compat_plan() {
    let cases = [
        (
            "duplicate_item",
            MODEL.replace(
                "  - code: GBP\n    label: Pound Sterling\n    sortOrder: 4",
                "  - code: GBP\n    label: Pound Sterling\n    sortOrder: 4\n  - { code: usd, label: Duplicate }",
            ),
            "semantic_dictionary",
            "repeats item code",
        ),
        (
            "missing_parent",
            MODEL.replace(
                "{ code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }",
                "{ code: OLD, label: Old, parent: MISSING, sortOrder: 3, enabled: false }",
            ),
            "semantic_dictionary",
            "unknown parent",
        ),
        (
            "empty_dictionary",
            MODEL.replace(
                "items:\n  - { code: GLOBAL, label: Global, sortOrder: 0 }\n  - { code: CN, label: China, labels: { zh-CN: 中国 }, parent: GLOBAL, sortOrder: 1 }\n  - { code: BJ, label: Beijing, labels: { zh-CN: 北京 }, parent: CN, sortOrder: 2 }\n  - { code: SH, label: Shanghai, parent: CN, sortOrder: 1 }\n  - { code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }",
                "items: []",
            ),
            "semantic_dictionary",
            "at least one item",
        ),
        (
            "bad_locale",
            MODEL.replace("labels: { en: Sales Order, zh-CN: 销售订单 }", "labels: { \"en us\": Sales }"),
            "semantic_label",
            "locale",
        ),
        (
            "unknown_dictionary",
            MODEL.replace("\"dictionary:common.currency\"", "\"dictionary:missing\""),
            "semantic_type",
            "unknown dictionary",
        ),
        (
            "bad_constraint_kind",
            MODEL.replace("kind: enum\n        values: [draft, confirmed]", "kind: regex\n        values: [a]"),
            "semantic_constraint",
            "unknown constraint kind",
        ),
        (
            "range_order",
            MODEL.replace("min: 1, max: 100, exclusiveMax: true", "min: 100, max: 1"),
            "semantic_constraint",
            "exceeds max",
        ),
        (
            "currency_precision",
            MODEL.replace("precision: 10\n        scale: 2", "precision: 0\n        scale: 2"),
            "semantic_constraint",
            "precision",
        ),
        (
            "missing_currency_field",
            MODEL.replace("currencyField: currency", "currencyField: nope"),
            "semantic_constraint",
            "currencyField",
        ),
        (
            "missing_unit_field",
            MODEL.replace("unitField: weight_unit", "unitField: nope"),
            "semantic_constraint",
            "unitField",
        ),
        (
            "bad_cross_expr",
            MODEL.replace(
                "op: or\n      args:\n        - op: ne\n          args:\n            - { op: field, ref: \"entity:sales.order#status\" }\n            - { op: literal, value: confirmed }\n        - op: gt\n          args:\n            - { op: field, ref: \"entity:sales.order#amount\" }\n            - { op: literal, value: 0 }",
                "op: literal\n      value: 1",
            ),
            "semantic_expr",
            "must be boolean",
        ),
    ];
    for (name, model, expected_code, expected_msg) in cases {
        let err = compile_model(name, &model).expect_err(name);
        assert_eq!(err.code, expected_code, "{name}: {err}");
        assert!(
            err.message.contains(expected_msg),
            "{name}: expected `{expected_msg}` in `{}`",
            err.message
        );
    }

    // Compatibility: label/order/item additions are compatible; removing or
    // disabling items / dictionaries is breaking; constraint changes are
    // breaking and produce review_constraint_or_security migration steps.
    let compat_dir = temp_dir("compat");
    let base = compile_in_dir(&compat_dir, MODEL).expect("base");
    let enriched = MODEL
        .replace("label: Regions", "label: Regions\nlabels: { en: Regions, zh-CN: 地区 }")
        .replace(
            "  - { code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }",
            "  - { code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }\n  - { code: SZ, label: Shenzhen, parent: CN, sortOrder: 3 }",
        )
        .replace(
            "labels: { en: Sales Order, zh-CN: 销售订单 }",
            "labels: { en: Sales Order, zh-CN: 销售订单, fr: Commande }",
        )
        .replace(
            "labels: { zh-CN: 币种 }",
            "labels: { en: Currency, zh-CN: 币种 }",
        );
    let next = compile_in_dir(&compat_dir, &enriched).expect("enriched");
    let report = check_snapshot_compatibility(&base, &next);
    assert!(report.compatible(), "{:?}", report.changes);
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "dictionary_item_added"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "dictionary_label_changed"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "entity_label_changed"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "field_label_changed"));

    let broken = MODEL
        .replace(
            "    labels: { en: US Dollar, zh-CN: 美元 }\n    sortOrder: 2",
            "    labels: { en: US Dollar, zh-CN: 美元 }\n    enabled: false\n    sortOrder: 2",
        )
        .replace("currencies: [USD, CNY]", "currencies: [USD]");
    let broken_snapshot = compile_in_dir(&compat_dir, &broken).expect("broken");
    let report = check_snapshot_compatibility(&base, &broken_snapshot);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "dictionary_item_disabled"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "field_constraints_changed"));
    let plan = build_migration_plan(&base, &broken_snapshot);
    assert!(plan.requires_migration());
    assert!(plan
        .steps
        .iter()
        .any(|step| step.code == "field_constraints_changed"
            && step.kind == "review_constraint_or_security"));

    let removed_dictionary = MODEL.replace(
        r#"apiVersion: dendro.semantic/v1
kind: Dictionary
id: common.region
label: Regions
items:
  - { code: GLOBAL, label: Global, sortOrder: 0 }
  - { code: CN, label: China, labels: { zh-CN: 中国 }, parent: GLOBAL, sortOrder: 1 }
  - { code: BJ, label: Beijing, labels: { zh-CN: 北京 }, parent: CN, sortOrder: 2 }
  - { code: SH, label: Shanghai, parent: CN, sortOrder: 1 }
  - { code: OLD, label: Old, parent: GLOBAL, sortOrder: 3, enabled: false }
---
"#,
        "",
    );
    let removed = compile_in_dir(&compat_dir, &removed_dictionary).expect("removed dict");
    let report = check_snapshot_compatibility(&base, &removed);
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "dictionary_removed"));
}
