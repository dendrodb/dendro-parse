//! Transaction-fixed semantic snapshots, composite semantic providers,
//! composite observability providers and file-backed storage semantic provider.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{MetaResult, ObjectName};
use dendro_ir::observe::{
    InMemoryObservability, ObservabilityCapabilities, ObservabilityProvider, RelationObservation,
};
use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticProvider, SemanticScopeContext};
use dendro_semantic::{
    compile_directory, CompositeObservabilityProvider, CompositeSemanticProvider,
    FixedSnapshotSemanticProvider, InMemorySemanticProvider, ObservabilityProviderLayer,
    RuntimeProviderComposition, SemanticProviderLayer, SemanticStorageAdapter,
    StorageSemanticProvider,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_provider_comp_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn compile_model(name: &str, body: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), body).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, snapshot)
}

fn entity_model(entity: &str, relation: &str, policy_value: Option<&str>) -> String {
    let policy = policy_value
        .map(|value| {
            format!(
                r#"---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.only
resource: entity:{entity}
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - {{ op: field, ref: "entity:{entity}#amount" }}
    - {{ op: literal, value: "{value}" }}
"#
            )
        })
        .unwrap_or_default();
    format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: {entity}
versioning: pinned
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: amount, type: string(16), nullable: true, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.{entity}
target: entity:{entity}
relation: {relation}
fields: {{ id: id, amount: amount }}
{policy}"#
    )
}

fn ext_model(entity: &str, relation: &str) -> String {
    format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: {entity}
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.{entity}
target: entity:{entity}
relation: {relation}
fields: {{ id: id }}
"#
    )
}

#[derive(Clone)]
struct SwitchableProvider {
    active: Arc<Mutex<Arc<SemanticCatalogSnapshot>>>,
    history: Arc<Mutex<BTreeMap<String, Arc<SemanticCatalogSnapshot>>>>,
    epoch: Arc<AtomicU64>,
}

impl SwitchableProvider {
    fn new(initial: SemanticCatalogSnapshot) -> Self {
        let initial = Arc::new(initial);
        let mut history = BTreeMap::new();
        history.insert(initial.snapshot_id.clone(), initial.clone());
        Self {
            active: Arc::new(Mutex::new(initial)),
            history: Arc::new(Mutex::new(history)),
            epoch: Arc::new(AtomicU64::new(1)),
        }
    }

    fn switch_to(&self, snapshot: SemanticCatalogSnapshot) -> u64 {
        let snapshot = Arc::new(snapshot);
        self.history
            .lock()
            .unwrap()
            .insert(snapshot.snapshot_id.clone(), snapshot.clone());
        *self.active.lock().unwrap() = snapshot;
        self.epoch.fetch_add(1, Ordering::SeqCst) + 1
    }
}

impl SemanticProvider for SwitchableProvider {
    fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        Ok(Some(self.active.lock().unwrap().clone()))
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        if self.active.lock().unwrap().snapshot_id == snapshot_id {
            return Ok(Some(self.active.lock().unwrap().clone()));
        }
        Ok(self.history.lock().unwrap().get(snapshot_id).cloned())
    }
}

#[test]
fn fixed_snapshot_provider_freezes_resolution_epoch_and_policy_overlay() {
    let (_dir_a, snap_a) = compile_model("fixed_a", &entity_model("sales.order", "orders_a", None));
    let (_dir_b, snap_b) = compile_model("fixed_b", &entity_model("sales.order", "orders_b", None));
    let base = SwitchableProvider::new(snap_a.clone());
    let base_dyn: Arc<dyn SemanticProvider> = Arc::new(base.clone());
    let fixed = FixedSnapshotSemanticProvider::begin(base_dyn.clone()).expect("begin fixed");

    assert_eq!(fixed.pin().snapshot_id, snap_a.snapshot_id);
    assert_eq!(fixed.pin().content_hash, snap_a.content_hash);
    assert_eq!(fixed.pin().epoch, 1);
    let base_epoch = base.switch_to(snap_b.clone());
    assert_eq!(base_epoch, 2);
    assert_eq!(fixed.epoch(), 1);
    assert_eq!(
        fixed.active_snapshot().unwrap().unwrap().snapshot_id,
        snap_a.snapshot_id
    );
    let resolved = fixed
        .resolve_relation("sales.order", Dialect::Pg)
        .unwrap()
        .expect("fixed relation");
    assert_eq!(resolved.physical_relation.name, "orders_a");
    let base_resolved = base
        .resolve_relation("sales.order", Dialect::Pg)
        .unwrap()
        .expect("base relation");
    assert_eq!(base_resolved.physical_relation.name, "orders_b");
    // Historical snapshots remain accessible through the fixed provider.
    assert_eq!(
        fixed
            .snapshot(&snap_b.snapshot_id)
            .unwrap()
            .unwrap()
            .content_hash,
        snap_b.content_hash
    );
    // Pinning an explicit historical snapshot works after active switch.
    let pinned_old = FixedSnapshotSemanticProvider::begin_at(base_dyn.clone(), &snap_a.snapshot_id)
        .expect("pin historical");
    assert_eq!(pinned_old.pin().snapshot_id, snap_a.snapshot_id);

    let (_dir_c, snap_c) = compile_model(
        "fixed_policy_c",
        &entity_model("sales.order", "orders_policy", Some("c")),
    );
    let (_dir_h, snap_h) = compile_model(
        "fixed_policy_h",
        &entity_model("sales.order", "orders_policy", Some("h")),
    );
    let (_dir_p, snap_policy_a) = compile_model(
        "fixed_policy_a",
        &entity_model("sales.order", "orders_policy", Some("a")),
    );
    let policy_base = SwitchableProvider::new(snap_h.clone());
    policy_base.switch_to(snap_policy_a.clone());
    policy_base.switch_to(snap_c.clone());
    policy_base.switch_to(snap_policy_a.clone());
    let policy_base_dyn: Arc<dyn SemanticProvider> = Arc::new(policy_base.clone());
    let policy_fixed =
        FixedSnapshotSemanticProvider::begin(policy_base_dyn.clone()).expect("policy fixed");
    policy_base.switch_to(snap_c.clone());
    let historical = policy_fixed
        .resolve_relation_at_snapshot("sales.order", Dialect::Pg, &snap_h.snapshot_id)
        .expect("historical policy resolution")
        .expect("pinned row");
    assert_eq!(historical.policies.len(), 1);
    assert_eq!(
        historical.policies[0].condition.as_ref().unwrap().value()["args"][1]["value"],
        serde_json::json!("a"),
        "transaction-fixed current policies must come from snapshot A, not later C"
    );
    let scope = SemanticScopeContext::new(Dialect::Pg);
    let scoped = policy_fixed
        .resolve_relation_in_scope("sales.order", &scope)
        .unwrap()
        .expect("scoped fixed relation");
    assert_eq!(scoped.physical_relation.name, "orders_policy");
    let _ = (_dir_a, _dir_b, _dir_c, _dir_h, _dir_p);
}

#[test]
fn composite_semantic_provider_resolves_layers_unions_names_and_fails_on_conflicts() {
    let (dir_base, snap_base) =
        compile_model("comp_base", &entity_model("sales.order", "orders", None));
    let (dir_ext, snap_ext) =
        compile_model("comp_ext", &ext_model("analytics.invoice", "invoices"));
    let base_provider = Arc::new(InMemorySemanticProvider::new(snap_base.clone()));
    let ext_provider = Arc::new(InMemorySemanticProvider::new(snap_ext.clone()));
    let composite = CompositeSemanticProvider::new(vec![
        SemanticProviderLayer {
            name: "base".into(),
            provider: base_provider.clone(),
        },
        SemanticProviderLayer {
            name: "extension".into(),
            provider: ext_provider.clone(),
        },
    ])
    .expect("composite semantic provider");
    assert_eq!(composite.layer_names(), vec!["base", "extension"]);
    assert_eq!(
        composite.active_snapshot().unwrap().unwrap().snapshot_id,
        snap_base.snapshot_id
    );
    let order = composite
        .resolve_relation_in_scope("sales.order", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("base entity");
    assert_eq!(order.physical_relation.name, "orders");
    let invoice = composite
        .resolve_relation_in_scope("analytics.invoice", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("extension entity");
    assert_eq!(invoice.physical_relation.name, "invoices");
    let names = composite.semantic_names().unwrap();
    assert!(names.contains("sales.order"));
    assert!(names.contains("analytics.invoice"));
    assert_eq!(
        composite
            .snapshot(&snap_ext.snapshot_id)
            .unwrap()
            .unwrap()
            .snapshot_id,
        snap_ext.snapshot_id
    );

    // Duplicate identical resolution across layers is accepted.
    let same = CompositeSemanticProvider::new(vec![
        SemanticProviderLayer {
            name: "one".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_base.clone())),
        },
        SemanticProviderLayer {
            name: "two".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_base.clone())),
        },
    ])
    .expect("same layers");
    assert!(same
        .resolve_relation("sales.order", Dialect::Pg)
        .unwrap()
        .is_some());

    // Divergent resolution for the same logical entity fails closed.
    let (_dir_alt, snap_alt) =
        compile_model("comp_alt", &entity_model("sales.order", "orders_alt", None));
    let conflict = CompositeSemanticProvider::new(vec![
        SemanticProviderLayer {
            name: "orders".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_base.clone())),
        },
        SemanticProviderLayer {
            name: "alt".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_alt)),
        },
    ])
    .expect("conflict layers");
    let err = conflict
        .resolve_relation_in_scope("sales.order", &SemanticScopeContext::new(Dialect::Pg))
        .expect_err("conflicting resolution fails closed");
    assert!(err.message.contains("conflict"), "{err:?}");
    assert_eq!(
        composite.epoch(),
        composite.epoch(),
        "composite epoch is deterministic while layers are unchanged"
    );
    let bumped = CompositeSemanticProvider::new(vec![
        SemanticProviderLayer {
            name: "base".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_base).with_epoch(7)),
        },
        SemanticProviderLayer {
            name: "extension".into(),
            provider: ext_provider,
        },
    ])
    .unwrap();
    assert_ne!(composite.epoch(), bumped.epoch());
    let _ = (dir_base, dir_ext);
}

#[test]
fn composite_pin_transaction_freezes_every_layer() {
    let (_dir_a, snap_a) =
        compile_model("comp_pin_a", &entity_model("sales.order", "orders_a", None));
    let (_dir_b, snap_b) =
        compile_model("comp_pin_b", &entity_model("sales.order", "orders_b", None));
    let (_dir_ext, snap_ext) =
        compile_model("comp_pin_ext", &ext_model("analytics.invoice", "invoices"));
    let switchable = SwitchableProvider::new(snap_a.clone());
    let composite = CompositeSemanticProvider::new(vec![
        SemanticProviderLayer {
            name: "storage".into(),
            provider: Arc::new(switchable.clone()),
        },
        SemanticProviderLayer {
            name: "extension".into(),
            provider: Arc::new(InMemorySemanticProvider::new(snap_ext.clone())),
        },
    ])
    .unwrap();
    let pinned = composite
        .pin_transaction()
        .expect("pin composite transaction");
    assert_eq!(pinned.pins().len(), 2);
    assert_eq!(pinned.pins()[0].0, "storage");
    assert_eq!(pinned.pins()[0].1.snapshot_id, snap_a.snapshot_id);
    assert_eq!(pinned.pins()[1].0, "extension");
    assert_eq!(pinned.pins()[1].1.snapshot_id, snap_ext.snapshot_id);
    assert_eq!(pinned.primary_pin().snapshot_id, snap_a.snapshot_id);
    switchable.switch_to(snap_b.clone());
    let in_tx = pinned
        .resolve_relation_in_scope("sales.order", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("pinned order");
    assert_eq!(in_tx.physical_relation.name, "orders_a");
    let ext = pinned
        .resolve_relation_in_scope("analytics.invoice", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("pinned extension");
    assert_eq!(ext.physical_relation.name, "invoices");
    let outside = composite
        .resolve_relation_in_scope("sales.order", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("new transaction order");
    assert_eq!(outside.physical_relation.name, "orders_b");

    // Runtime bundle exposes a RewriteContext pinned to the transaction view.
    let bundle = RuntimeProviderComposition::new(
        Arc::new(dendro_ir::meta::InMemoryCatalog::new(true)),
        Arc::new(InMemoryObservability::new()),
        vec![
            SemanticProviderLayer {
                name: "storage".into(),
                provider: Arc::new(switchable.clone()),
            },
            SemanticProviderLayer {
                name: "extension".into(),
                provider: Arc::new(InMemorySemanticProvider::new(snap_ext)),
            },
        ],
    )
    .expect("runtime bundle");
    let tx = bundle.begin_transaction().expect("bundle transaction");
    assert_eq!(tx.primary_pin().snapshot_id, snap_b.snapshot_id);
    let ctx = tx.rewrite_context();
    let resolved = ctx
        .semantic
        .unwrap()
        .resolve_relation_in_scope("sales.order", &SemanticScopeContext::new(Dialect::Pg))
        .unwrap()
        .expect("context semantic");
    assert_eq!(resolved.physical_relation.name, "orders_b");
    let _ = (_dir_a, _dir_b, _dir_ext);
}

#[test]
fn composite_observability_merges_capabilities_first_wins_and_lists() {
    let mut layer1 = InMemoryObservability::new().with_capabilities(ObservabilityCapabilities {
        server_version: Some("pg16".into()),
        runtime_relation_stats: true,
        server_settings: true,
        ..Default::default()
    });
    layer1.set_setting("pg.search_path", "public");
    layer1.record_relation(RelationObservation {
        relation: ObjectName::simple("orders"),
        estimated_rows: Some(100),
        ..Default::default()
    });
    let mut layer2 = InMemoryObservability::new().with_capabilities(ObservabilityCapabilities {
        server_version: Some("mysql8".into()),
        explain_analyze: true,
        server_status: true,
        ..Default::default()
    });
    layer2.set_setting("mysql.sql_mode", "STRICT");
    layer2.record_relation(RelationObservation {
        relation: ObjectName::simple("orders"),
        estimated_rows: Some(999),
        ..Default::default()
    });
    layer2.record_relation(RelationObservation {
        relation: ObjectName::simple("invoices"),
        estimated_rows: Some(50),
        ..Default::default()
    });
    let composite = CompositeObservabilityProvider::new(vec![
        ObservabilityProviderLayer {
            name: "db".into(),
            provider: Arc::new(layer1.clone()),
        },
        ObservabilityProviderLayer {
            name: "external".into(),
            provider: Arc::new(layer2.clone()),
        },
    ])
    .expect("observability composite");
    assert_eq!(composite.layer_names(), vec!["db", "external"]);
    let caps = composite.capabilities();
    assert_eq!(caps.server_version.as_deref(), Some("pg16"));
    assert!(caps.runtime_relation_stats);
    assert!(caps.explain_analyze);
    assert!(caps.server_settings);
    assert!(caps.server_status);
    let settings = composite.settings();
    assert_eq!(
        settings.get("pg.search_path").map(String::as_str),
        Some("public")
    );
    assert_eq!(
        settings.get("mysql.sql_mode").map(String::as_str),
        Some("STRICT")
    );
    assert_eq!(
        composite
            .relation(&ObjectName::simple("orders"))
            .unwrap()
            .estimated_rows,
        Some(100),
        "first layer wins for duplicate relation observation"
    );
    assert_eq!(
        composite
            .relation(&ObjectName::simple("invoices"))
            .unwrap()
            .estimated_rows,
        Some(50)
    );
    assert_eq!(composite.relations().len(), 2);
    let mut bumped_layer = layer2.clone();
    bumped_layer.bump_epoch();
    let bumped = CompositeObservabilityProvider::new(vec![
        ObservabilityProviderLayer {
            name: "db".into(),
            provider: Arc::new(layer1),
        },
        ObservabilityProviderLayer {
            name: "external".into(),
            provider: Arc::new(bumped_layer),
        },
    ])
    .unwrap();
    assert_ne!(composite.epoch(), bumped.epoch());
}

#[test]
fn storage_semantic_provider_follows_active_snapshot_and_keeps_history() {
    let model_a = temp_dir("storage_model_a");
    fs::write(
        model_a.join("model.yaml"),
        entity_model("sales.order", "orders_a", None),
    )
    .unwrap();
    let store_dir = temp_dir("storage_store");
    let adapter = SemanticStorageAdapter::open(&store_dir).expect("open storage");
    let first = adapter
        .sync_directory(&model_a, "default", true, "t1")
        .expect("sync A");
    let provider = StorageSemanticProvider::new(adapter.clone(), "default");
    let snapshot_a = provider.active_snapshot().unwrap().expect("active A");
    assert_eq!(snapshot_a.snapshot_id, first.snapshot_id);
    assert_eq!(provider.epoch(), 1);
    let resolved_a = provider
        .resolve_relation("sales.order", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert_eq!(resolved_a.physical_relation.name, "orders_a");

    let model_b = temp_dir("storage_model_b");
    fs::write(
        model_b.join("model.yaml"),
        format!(
            "{}\n---\n{}",
            entity_model("sales.order", "orders_a", None),
            ext_model("analytics.invoice", "invoices")
        ),
    )
    .unwrap();
    let second = adapter
        .sync_directory(&model_b, "default", true, "t2")
        .expect("sync B");
    assert_ne!(first.snapshot_id, second.snapshot_id);
    let snapshot_b = provider.active_snapshot().unwrap().expect("active B");
    assert_eq!(snapshot_b.snapshot_id, second.snapshot_id);
    assert_eq!(provider.epoch(), 2);
    let resolved_b = provider
        .resolve_relation("sales.order", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert_eq!(resolved_b.physical_relation.name, "orders_a");
    let invoice = provider
        .resolve_relation("analytics.invoice", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert_eq!(invoice.physical_relation.name, "invoices");
    assert_eq!(
        provider
            .snapshot(&first.snapshot_id)
            .unwrap()
            .unwrap()
            .snapshot_id,
        first.snapshot_id
    );
}
