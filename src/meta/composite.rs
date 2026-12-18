//! `CompositeCatalog`：**introspect 事实（base） + 文件扩展（overlay）** 合并。
//!
//! 合并规则（安全不变量）：
//! - **结构事实以 base 为准**（物理列/索引/主键：文件不得覆盖库内实际）；
//! - overlay 只**追加** `ext_fields` / `value_types` / `checks`（同名 overlay 覆盖）；
//! - `sources` 并列保留（`introspect:*` 与 `file:*`），改写阶段据 provenance 取信；
//! - base 缺表时整表取自 overlay（纯文件扩展表）。

use std::sync::Arc;

use dendro_ir::meta::{
    CheckDef, ExtFieldBinding, InMemoryCatalog, MetaProvider, MetaResult, RelationMetadata,
    TableDef, TableName, ValueType,
};

/// 组合 provider。
pub struct CompositeCatalog {
    base: Arc<dyn MetaProvider>,
    overlay: InMemoryCatalog,
}

impl CompositeCatalog {
    pub fn new(base: Arc<dyn MetaProvider>, overlay: InMemoryCatalog) -> Self {
        Self { base, overlay }
    }

    /// 合并单表（公开以便测试与复用）。
    pub fn merge(base: &TableDef, overlay: &TableDef) -> TableDef {
        let structural_empty = base.columns.is_empty();
        let mut out = if structural_empty {
            // 文件声明的纯扩展表：结构也来自 overlay。
            overlay.clone()
        } else {
            base.clone()
        };
        if !structural_empty {
            // 结构事实不可被文件覆盖。
            for e in &overlay.ext_fields {
                upsert_ext(&mut out.ext_fields, e);
            }
            for v in &overlay.value_types {
                if !out.value_types.iter().any(|x| x.value_type.name == v.value_type.name) {
                    out.value_types.push(v.clone());
                }
            }
            for c in &overlay.checks {
                upsert_check(&mut out.checks, c);
            }
        }
        for s in &overlay.sources {
            if !out.sources.contains(s) {
                out.sources.push(s.clone());
            }
        }
        out
    }
}

fn upsert_ext(into: &mut Vec<ExtFieldBinding>, e: &ExtFieldBinding) {
    if let Some(slot) = into.iter_mut().find(|x| x.name == e.name) {
        *slot = e.clone();
    } else {
        into.push(e.clone());
    }
}

fn upsert_check(into: &mut Vec<CheckDef>, c: &CheckDef) {
    if let Some(slot) = into.iter_mut().find(|x| x.name == c.name) {
        *slot = c.clone();
    } else {
        into.push(c.clone());
    }
}

impl MetaProvider for CompositeCatalog {
    fn epoch(&self) -> u64 {
        self.base.epoch().wrapping_add(self.overlay.epoch())
    }

    fn table(&self, name: &TableName) -> MetaResult<Option<Arc<TableDef>>> {
        let base = self.base.table(name)?;
        let overlay = self.overlay.table(name)?;
        match (base, overlay) {
            (Some(b), Some(o)) => Ok(Some(Arc::new(Self::merge(&b, &o)))),
            (Some(b), None) => Ok(Some(b)),
            (None, Some(o)) => Ok(Some(o)),
            (None, None) => Ok(None),
        }
    }

    fn value_type(&self, name: &str) -> MetaResult<Option<Arc<ValueType>>> {
        match self.base.value_type(name)? {
            Some(v) => Ok(Some(v)),
            None => self.overlay.value_type(name),
        }
    }

    fn function(
        &self,
        name: &str,
    ) -> MetaResult<Option<dendro_ir::meta::FunctionMeta>> {
        match self.base.function(name)? {
            Some(f) => Ok(Some(f)),
            None => self.overlay.function(name),
        }
    }

    fn relation_metadata(
        &self,
        name: &TableName,
    ) -> MetaResult<Option<std::sync::Arc<RelationMetadata>>> {
        self.base.relation_metadata(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dendro_ir::meta::{
        ColumnDef, ExtStrategy, IndexDef, IndexMethod, Nullable, Scope, SqlType,
    };

    fn table(name: &str, with_col: bool) -> TableDef {
        TableDef {
            name: TableName::simple(name),
            scope: Scope::Shared,
            columns: if with_col {
                vec![ColumnDef {
                    name: "id".into(),
                    ty: SqlType::Int { bits: 64, signed: true },
                    raw: Some("int8".into()),
                    nullable: Nullable::No,
                    default: None,
                    generated: false,
                    collation: None,
                }]
            } else {
                vec![]
            },
            constraints: dendro_ir::meta::TableConstraints::default(),
            primary_key: vec!["id".into()],
            primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
            indexes: vec![IndexDef {
                name: "pk".into(),
                columns: vec!["id".into()],
                unique: true,
                method: IndexMethod::BTree,
                provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
            }],
            value_types: vec![],
            ext_fields: vec![],
            checks: vec![],
            sources: vec!["introspect:sqlite".into()],
        }
    }

    #[test]
    fn overlay_adds_ext_but_not_structure() {
        let base = table("t", true);
        let mut o = table("t", true);
        o.columns[0].nullable = Nullable::Yes; // 尝试覆盖结构 → 应被忽略
        o.ext_fields.push(ExtFieldBinding {
            name: "tags".into(),
            strategy: ExtStrategy::SidecarJsonb { table: "t_ext".into() },
            json_path: vec!["tags".into()],
        });
        o.sources = vec!["file:x.yaml".into()];
        let m = CompositeCatalog::merge(&base, &o);
        assert_eq!(m.columns[0].nullable, Nullable::No);
        assert_eq!(m.ext_fields.len(), 1);
        assert_eq!(
            m.sources,
            vec!["introspect:sqlite".to_string(), "file:x.yaml".to_string()]
        );
    }

    #[test]
    fn composite_provider_merges_on_lookup_and_epoch_tracks() {
        let mut b = InMemoryCatalog::new(true);
        b.put_table(table("t", true));
        let mut o = InMemoryCatalog::new(true);
        let mut ot = table("t", false);
        ot.ext_fields.push(ExtFieldBinding {
            name: "x".into(),
            strategy: ExtStrategy::NewTable { table: "t_x".into() },
            json_path: vec![],
        });
        o.put_table(ot);
        let c = CompositeCatalog::new(Arc::new(b), o);
        let t = c.table(&TableName::simple("t")).unwrap().unwrap();
        assert_eq!(t.ext_fields.len(), 1);
        let e1 = c.epoch();
        // overlay 变更 → epoch 变化（缓存失效）
        let o2 = InMemoryCatalog::new(true);
        let c2 = CompositeCatalog::new(Arc::new(InMemoryCatalog::new(true)), o2);
        assert_ne!(e1, c2.epoch());
    }
}
