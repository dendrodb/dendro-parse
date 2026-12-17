//! YAML / TOML 元数据扩展配置 → `InMemoryCatalog`（C4）。
//!
//! 只承载**实体扩展**（亦可声明整表）：schema 结构事实由 introspect 提供，
//! 文件负责 `ext_fields` / `value_types` / 约束等声明层扩展，provenance 记
//! `file:<label>`。`load_str` 纯字符串解析；`load_path` 才读文件（feature `meta-file`）。

use serde::Deserialize;

use dendro_ir::meta::{
    CheckDef, ColumnDef, ExtFieldBinding, ExtStrategy, InMemoryCatalog, IndexDef, IndexMethod,
    MetaError, MetaResult, Nullable, Scope, TableDef, TableName,
};

use crate::meta::introspect::{parse_sql_type, IntrospectDialect};

/// 配置格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    Yaml,
    Toml,
}

impl FileFormat {
    /// 按扩展名推断（`.yml`/`.yaml` → YAML；`.toml` → TOML）。
    pub fn from_path(path: &std::path::Path) -> MetaResult<Self> {
        match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()) {
            Some(e) if e == "yml" || e == "yaml" => Ok(FileFormat::Yaml),
            Some(e) if e == "toml" => Ok(FileFormat::Toml),
            _ => Err(MetaError::new(format!(
                "unsupported metadata config extension: {}",
                path.display()
            ))),
        }
    }
}

/// 顶层文档。
#[derive(Debug, Clone, Deserialize)]
pub struct FileDoc {
    /// 类型解析亲和性：pg|mysql|sqlite；缺省 pg（通用拼写）。
    #[serde(default)]
    pub dialect: Option<String>,
    #[serde(default)]
    pub tables: Vec<FileTable>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileTable {
    pub name: String,
    #[serde(default)]
    pub schema: Option<String>,
    #[serde(default)]
    pub columns: Vec<FileColumn>,
    #[serde(default)]
    pub primary_key: Vec<String>,
    #[serde(default)]
    pub indexes: Vec<FileIndex>,
    #[serde(default)]
    pub ext_fields: Vec<FileExtField>,
    #[serde(default)]
    pub checks: Vec<FileCheck>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileColumn {
    pub name: String,
    /// 物理类型原文（`int8` / `varchar(32)` / `numeric(12,2)` …）。
    pub ty: String,
    /// 缺省可空。
    #[serde(default = "default_true")]
    pub nullable: bool,
    #[serde(default)]
    pub generated: bool,
    #[serde(default)]
    pub collation: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileIndex {
    pub name: String,
    pub columns: Vec<String>,
    #[serde(default)]
    pub unique: bool,
    /// btree|hash|fulltext|vector（缺省 btree）。
    #[serde(default)]
    pub method: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileExtField {
    pub name: String,
    /// `sidecar_jsonb` | `new_table`。
    pub strategy: String,
    /// 承载表名（sidecar 表 / 扩展表）。
    pub table: String,
    #[serde(default)]
    pub json_path: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileCheck {
    pub name: Option<String>,
    pub expr: String,
}

fn default_true() -> bool {
    true
}

fn dialect_of(doc: &FileDoc) -> IntrospectDialect {
    match doc.dialect.as_deref().map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("mysql") => IntrospectDialect::MySql,
        Some("sqlite") => IntrospectDialect::Sqlite,
        Some("duckdb") => IntrospectDialect::Duckdb,
        _ => IntrospectDialect::Pg,
    }
}

/// 解析配置文本为 catalog（`label` 仅用于 provenance，通常是文件路径）。
pub fn load_str(label: &str, text: &str, format: FileFormat) -> MetaResult<InMemoryCatalog> {
    let doc: FileDoc = match format {
        FileFormat::Yaml => {
            serde_yaml::from_str(text).map_err(|e| MetaError::new(format!("{label}: {e}")))?
        }
        FileFormat::Toml => {
            toml::from_str(text).map_err(|e| MetaError::new(format!("{label}: {e}")))?
        }
    };
    doc_to_catalog(label, &doc)
}

/// 从路径加载（按扩展名推断格式）。
#[cfg(feature = "meta-file")]
pub fn load_path(path: impl AsRef<std::path::Path>) -> MetaResult<InMemoryCatalog> {
    let path = path.as_ref();
    let format = FileFormat::from_path(path)?;
    let text = std::fs::read_to_string(path)
        .map_err(|e| MetaError::new(format!("{}: {e}", path.display())))?;
    load_str(&path.display().to_string(), &text, format)
}

/// `FileDoc` → `InMemoryCatalog`（纯函数，便于测试）。
pub fn doc_to_catalog(label: &str, doc: &FileDoc) -> MetaResult<InMemoryCatalog> {
    let dialect = dialect_of(doc);
    let mut cat = InMemoryCatalog::new(true);
    for t in &doc.tables {
        cat.put_table(table_from_file(label, dialect, t)?);
    }
    Ok(cat)
}

fn table_from_file(
    label: &str,
    dialect: IntrospectDialect,
    t: &FileTable,
) -> MetaResult<TableDef> {
    let columns = t
        .columns
        .iter()
        .map(|c| ColumnDef {
            name: c.name.clone(),
            ty: parse_sql_type(dialect, &c.ty),
            raw: Some(c.ty.clone()),
            nullable: if c.nullable { Nullable::Yes } else { Nullable::No },
            default: None,
            generated: c.generated,
            collation: c.collation.clone(),
        })
        .collect();
    let indexes = t
        .indexes
        .iter()
        .map(|i| IndexDef {
            name: i.name.clone(),
            columns: i.columns.clone(),
            unique: i.unique,
            method: match i.method.as_deref().map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("hash") => IndexMethod::Hash,
                Some("fulltext") | Some("fts") => IndexMethod::Fulltext,
                Some("vector") | Some("hnsw") | Some("ivfflat") => IndexMethod::Vector,
                Some("gin") => IndexMethod::Gin,
                Some("gist") => IndexMethod::Gist,
                Some("brin") => IndexMethod::Brin,
                Some("spatial") | Some("rtree") => IndexMethod::Spatial,
                Some("bitmap") => IndexMethod::Bitmap,
                Some(other) => IndexMethod::Other { raw: other.to_string() },
                None => IndexMethod::BTree,
            },
            provenance: dendro_ir::meta::ConstraintProvenance::Logical,
        })
        .collect();
    let ext_fields = t
        .ext_fields
        .iter()
        .map(|e| {
            let strategy = match e.strategy.to_ascii_lowercase().as_str() {
                "sidecar_jsonb" | "sidecar" => ExtStrategy::SidecarJsonb {
                    table: e.table.clone(),
                },
                "new_table" | "table" => ExtStrategy::NewTable {
                    table: e.table.clone(),
                },
                other => {
                    return Err(MetaError::new(format!(
                        "{label}: table `{}` ext field `{}`: unknown strategy `{other}`",
                        t.name, e.name
                    )))
                }
            };
            Ok(ExtFieldBinding {
                name: e.name.clone(),
                strategy,
                json_path: e.json_path.clone(),
            })
        })
        .collect::<MetaResult<Vec<_>>>()?;
    let checks = t
        .checks
        .iter()
        .map(|c| CheckDef {
            name: c.name.clone(),
            expr: c.expr.clone(),
        })
        .collect();
    Ok(TableDef {
        name: match &t.schema {
            Some(s) => TableName::qualified(s.clone(), t.name.clone()),
            None => TableName::simple(t.name.clone()),
        },
        scope: Scope::Shared,
        columns,
        constraints: dendro_ir::meta::TableConstraints::default(),
        primary_key: t.primary_key.clone(),
        primary_key_provenance: dendro_ir::meta::ConstraintProvenance::Logical,
        indexes,
        value_types: Vec::new(),
        ext_fields,
        checks,
        sources: vec![format!("file:{label}")],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dendro_ir::meta::{MetaProvider, SqlType};

    const YAML: &str = r#"
dialect: sqlite
tables:
  - name: users
    columns:
      - { name: id, ty: INTEGER, nullable: false }
      - { name: name, ty: TEXT }
    primary_key: [id]
    ext_fields:
      - { name: tags, strategy: sidecar_jsonb, table: users_ext, json_path: [tags] }
"#;

    #[test]
    fn yaml_loads_table_and_ext() {
        let cat = load_str("users.yaml", YAML, FileFormat::Yaml).unwrap();
        let t = cat.table(&TableName::simple("users")).unwrap().unwrap();
        assert_eq!(t.columns[0].ty, SqlType::Int { bits: 64, signed: true });
        assert_eq!(t.primary_key, vec!["id".to_string()]);
        assert_eq!(t.ext_fields.len(), 1);
        assert_eq!(t.sources, vec!["file:users.yaml".to_string()]);
    }

    #[test]
    fn toml_loads_same_shape() {
        let toml_src = r#"
[[tables]]
name = "orders"
primary_key = ["id"]
[[tables.columns]]
name = "id"
ty = "int8"
nullable = false
[[tables.columns]]
name = "total"
ty = "numeric(12,2)"
"#;
        let cat = load_str("orders.toml", toml_src, FileFormat::Toml).unwrap();
        let t = cat.table(&TableName::simple("orders")).unwrap().unwrap();
        assert_eq!(t.columns[1].ty, SqlType::Decimal { p: Some(12), s: Some(2) });
    }

    #[test]
    fn bad_strategy_is_loud() {
        let bad = r#"
tables:
  - name: t
    columns: [{ name: id, ty: int8 }]
    ext_fields: [{ name: x, strategy: mystery, table: side }]
"#;
        let err = load_str("bad.yaml", bad, FileFormat::Yaml).err().unwrap();
        assert!(err.message.contains("unknown strategy"), "{err:?}");
    }
}
