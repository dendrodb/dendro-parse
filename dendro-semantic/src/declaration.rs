//! Text declaration parsing (raw schema before linking/validation).
//!
//! The raw structs intentionally live here, not in `dendro-ir`: declaration
//! text is the authoritative source, while `dendro_aef::semantic` is the
//! compiled contract.  Every body uses `deny_unknown_fields` so unsupported
//! keys fail closed instead of being silently dropped.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::error::{SemanticError, SemanticResult};

#[derive(Debug)]
pub(crate) enum RawBody {
    Entity(RawEntityBody),
    Aggregate(RawAggregateBody),
    View(RawViewBody),
    Extension(RawExtensionBody),
    Binding(RawBindingBody),
    Policy(RawPolicyBody),
    Type(RawTypeBody),
    Dictionary(RawDictionaryBody),
    ExtensionTable(RawExtensionTableBody),
    Rule(RawRuleBody),
    Action(RawActionBody),
    StateMachine(RawStateMachineBody),
    SearchIndex(RawSearchIndexBody),
    Package(RawPackageBody),
}

#[derive(Debug)]
pub(crate) struct RawRecord {
    pub id: String,
    pub source: String,
    pub body: RawBody,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawField {
    pub id: String,
    pub name: Option<String>,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(rename = "type")]
    pub type_name: String,
    pub nullable: Option<bool>,
    pub writable: Option<bool>,
    pub sensitive: Option<bool>,
    pub unique: Option<bool>,
    pub default: Option<Value>,
    pub derived: Option<Value>,
    #[serde(default)]
    pub constraints: Option<Vec<Value>>,
    pub binding: Option<String>,
    #[serde(default, rename = "indexHints", alias = "index_hints")]
    pub index_hints: Option<Vec<RawIndexHint>>,
    pub annotations: Option<BTreeMap<String, String>>,
    /// Extension-field lifecycle (only valid inside Extension declarations).
    pub lifecycle: Option<String>,
    #[serde(default, rename = "replacedBy", alias = "replaced_by")]
    pub replaced_by: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawIndexHint {
    pub id: String,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub unique: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtensible {
    #[serde(default)]
    pub fields: bool,
    #[serde(default, rename = "fieldPolicies", alias = "field_policies")]
    pub field_policies: bool,
    #[serde(default, rename = "indexHints", alias = "index_hints")]
    pub index_hints: bool,
    #[serde(default)]
    pub members: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawKey {
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub primary: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawEntityBody {
    pub label: Option<String>,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    pub versioning: Option<String>,
    pub extensible: Option<RawExtensible>,
    #[serde(default)]
    pub keys: Vec<RawKey>,
    #[serde(default)]
    pub fields: Vec<RawField>,
    #[serde(
        default,
        rename = "crossFieldConstraints",
        alias = "cross_field_constraints"
    )]
    pub cross_field_constraints: Vec<RawCrossFieldConstraint>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawCrossFieldConstraint {
    pub id: String,
    pub condition: Value,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDictionaryItem {
    pub code: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default, rename = "sortOrder", alias = "sort_order")]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub attributes: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDictionaryBody {
    pub label: Option<String>,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub items: Vec<RawDictionaryItem>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawJoin {
    #[serde(default)]
    pub member_fields: Vec<String>,
    #[serde(default)]
    pub parent_fields: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawMember {
    pub entity: String,
    pub role: Option<String>,
    pub parent: Option<String>,
    pub ownership: Option<String>,
    pub collection: Option<String>,
    pub cardinality: Option<String>,
    pub versioning: Option<String>,
    pub join: Option<RawJoin>,
    #[serde(default, rename = "deletePolicy", alias = "delete_policy")]
    pub delete_policy: Option<String>,
    #[serde(default, rename = "softDeleteField", alias = "soft_delete_field")]
    pub soft_delete_field: Option<String>,
    #[serde(default, rename = "softDeleteValue", alias = "soft_delete_value")]
    pub soft_delete_value: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAggregateBody {
    pub label: Option<String>,
    pub root: String,
    pub extensible: Option<RawExtensible>,
    #[serde(default, rename = "deletePolicy", alias = "delete_policy")]
    pub delete_policy: Option<String>,
    #[serde(default, rename = "softDeleteField", alias = "soft_delete_field")]
    pub soft_delete_field: Option<String>,
    #[serde(default, rename = "softDeleteValue", alias = "soft_delete_value")]
    pub soft_delete_value: Option<Value>,
    #[serde(default)]
    pub members: Vec<RawMember>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum RawSelectItem {
    Path(String),
    Map(RawSelectMap),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSelectMap {
    pub field: String,
    #[serde(rename = "as")]
    pub alias: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawViewBody {
    pub label: Option<String>,
    pub target: String,
    #[serde(default)]
    pub select: Vec<RawSelectItem>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
    pub persistence: Option<String>,
    pub extensible: Option<RawExtensible>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExpose {
    pub field: String,
    pub alias: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtensionPolicy {
    pub id: String,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
    pub effect: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    pub condition: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawFieldGroup {
    pub id: String,
    #[serde(default)]
    pub fields: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtensionBody {
    pub version: Option<String>,
    pub namespace: Option<String>,
    pub owner: Option<String>,
    pub lifecycle: Option<String>,
    pub target: String,
    #[serde(default)]
    pub fields: Vec<RawField>,
    #[serde(default, rename = "fieldGroups", alias = "field_groups")]
    pub field_groups: Vec<RawFieldGroup>,
    #[serde(default)]
    pub expose: Vec<RawExpose>,
    #[serde(default)]
    pub members: Vec<RawMember>,
    #[serde(default)]
    pub policies: Vec<RawExtensionPolicy>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawScope {
    pub dialect: Option<String>,
    pub deployment: Option<String>,
    pub tenant: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum RawBindingField {
    Column(String),
    Object(RawBindingFieldObject),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingFieldObject {
    pub column: Option<String>,
    pub expr: Option<Value>,
    #[serde(default, rename = "jsonPath", alias = "json_path")]
    pub json_path: Option<String>,
    #[serde(default)]
    pub join: Option<String>,
    #[serde(default)]
    pub members: BTreeMap<String, RawBindingField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingJoinPair {
    pub left: String,
    pub right: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingJoin {
    pub id: String,
    #[serde(default, alias = "from")]
    pub parent: Option<String>,
    pub relation: String,
    pub kind: Option<String>,
    #[serde(default)]
    pub on: Vec<RawBindingJoinPair>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingFieldGroupMemberObject {
    pub column: Option<String>,
    #[serde(default, rename = "jsonPath", alias = "json_path")]
    pub json_path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum RawBindingFieldGroupMemberSpec {
    ColumnOrPath(String),
    Object(RawBindingFieldGroupMemberObject),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingFieldGroup {
    #[serde(alias = "extensionId", alias = "extension_id")]
    pub extension: String,
    #[serde(alias = "groupId", alias = "group_id")]
    pub group: String,
    pub column: Option<String>,
    #[serde(default, rename = "jsonPath", alias = "json_path")]
    pub json_path: Option<String>,
    pub join: Option<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, RawBindingFieldGroupMemberSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBindingBody {
    pub target: String,
    pub scope: Option<RawScope>,
    pub relation: String,
    #[serde(default)]
    pub joins: Vec<RawBindingJoin>,
    #[serde(default)]
    pub fields: BTreeMap<String, RawBindingField>,
    #[serde(default, rename = "fieldGroups", alias = "field_groups")]
    pub field_groups: Vec<RawBindingFieldGroup>,
    pub write: Option<Value>,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawMask {
    pub kind: String,
    pub replacement: Option<String>,
    #[serde(default)]
    pub keep_prefix: Option<usize>,
    #[serde(default)]
    pub keep_suffix: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPolicyBody {
    pub resource: String,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
    pub effect: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    pub condition: Option<Value>,
    pub mask: Option<RawMask>,
    pub lane: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTypeField {
    pub id: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub nullable: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtensionTableBody {
    pub label: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRuleBody {
    pub target: String,
    #[serde(default)]
    pub when: Option<Value>,
    pub condition: Value,
    pub phase: Option<String>,
    pub severity: Option<String>,
    pub message: Option<String>,
    #[serde(default)]
    pub actions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawActionBody {
    pub target: String,
    #[serde(default)]
    pub when: Option<Value>,
    pub effect: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub payload: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub handler: Option<String>,
    #[serde(default, alias = "args", alias = "arguments")]
    pub input: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawState {
    pub name: String,
    #[serde(default)]
    pub terminal: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawApproval {
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default, rename = "approvalsRequired", alias = "approvals_required")]
    pub approvals_required: Option<u32>,
    #[serde(default, rename = "rejectTo", alias = "reject_to")]
    pub reject_to: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTransition {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub guard: Option<Value>,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub approval: Option<RawApproval>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawStateMachineBody {
    pub target: String,
    pub field: String,
    pub initial: String,
    #[serde(default)]
    pub states: Vec<RawState>,
    #[serde(default)]
    pub transitions: Vec<RawTransition>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSearchIndexBody {
    pub target: String,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub lane: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPackageDependency {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPackageBody {
    pub version: Option<String>,
    pub namespace: Option<String>,
    pub label: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<RawPackageDependency>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub views: Vec<String>,
    #[serde(default)]
    pub bindings: Vec<String>,
    #[serde(default)]
    pub policies: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default, rename = "extensionTables", alias = "extension_tables")]
    pub extension_tables: Vec<String>,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTypeBody {
    pub form: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawTypeField>,
    #[serde(default)]
    pub variants: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileKind {
    Yaml,
    Json,
}

fn file_kind(path: &Path) -> Option<FileKind> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("yaml") | Some("yml") => Some(FileKind::Yaml),
        Some("json") => Some(FileKind::Json),
        _ => None,
    }
}

pub(crate) fn load_directory_records(root: &Path) -> SemanticResult<Vec<RawRecord>> {
    if !root.is_dir() {
        return Err(SemanticError::new(
            "semantic_io",
            format!("semantic config path is not a directory: {}", root.display()),
        ));
    }
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    files.sort();
    let mut records = Vec::new();
    for path in files {
        let kind = file_kind(&path).expect("collect_files filters extensions");
        let text = fs::read_to_string(&path).map_err(|error| {
            SemanticError::new(
                "semantic_io",
                format!("{}: {error}", path.display()),
            )
        })?;
        let mut parsed = parse_text(&path.display().to_string(), &text, kind)?;
        records.append(&mut parsed);
    }
    Ok(records)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> SemanticResult<()> {
    let entries = fs::read_dir(dir).map_err(|error| {
        SemanticError::new("semantic_io", format!("{}: {error}", dir.display()))
    })?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if file_kind(&path).is_some() {
            out.push(path);
        }
    }
    Ok(())
}

fn parse_text(source: &str, text: &str, kind: FileKind) -> SemanticResult<Vec<RawRecord>> {
    let values: Vec<Value> = match kind {
        FileKind::Yaml => {
            let mut values = Vec::new();
            for document in serde_yaml::Deserializer::from_str(text) {
                let yaml = serde_yaml::Value::deserialize(document).map_err(|error| {
                    SemanticError::new("semantic_parse", format!("{source}: {error}"))
                })?;
                if yaml.is_null() {
                    continue;
                }
                let value = serde_json::to_value(yaml).map_err(|error| {
                    SemanticError::new(
                        "semantic_parse",
                        format!("{source}: yaml-to-json: {error}"),
                    )
                })?;
                values.push(value);
            }
            values
        }
        FileKind::Json => {
            let value: Value = serde_json::from_str(text).map_err(|error| {
                SemanticError::new("semantic_parse", format!("{source}: {error}"))
            })?;
            match value {
                Value::Array(items) => items,
                other => vec![other],
            }
        }
    };
    let mut out = Vec::new();
    for value in values {
        out.push(parse_record(source, value)?);
    }
    Ok(out)
}

fn parse_record(source: &str, value: Value) -> SemanticResult<RawRecord> {
    crate::schema::validate_declaration_value(source, &value)?;
    let Value::Object(mut map) = value else {
        return Err(SemanticError::new(
            "semantic_parse",
            format!("{source}: semantic declaration must be a mapping"),
        ));
    };
    let api_version = take_string(&mut map, "apiVersion", source)?;
    if api_version != dendro_aef::semantic::SEMANTIC_API_VERSION {
        return Err(SemanticError::new(
            "semantic_version",
            format!(
                "{source}: unsupported apiVersion `{api_version}`, expected {}",
                dendro_aef::semantic::SEMANTIC_API_VERSION
            ),
        ));
    }
    let kind = take_string(&mut map, "kind", source)?;
    let id = take_string(&mut map, "id", source)?;
    let body_value = Value::Object(map);
    let body = match kind.as_str() {
        "Entity" => RawBody::Entity(parse_body::<RawEntityBody>(source, &kind, body_value)?),
        "Aggregate" => RawBody::Aggregate(parse_body::<RawAggregateBody>(source, &kind, body_value)?),
        "View" => RawBody::View(parse_body::<RawViewBody>(source, &kind, body_value)?),
        "Extension" => RawBody::Extension(parse_body::<RawExtensionBody>(source, &kind, body_value)?),
        "Binding" => RawBody::Binding(parse_body::<RawBindingBody>(source, &kind, body_value)?),
        "Policy" => RawBody::Policy(parse_body::<RawPolicyBody>(source, &kind, body_value)?),
        "Type" => RawBody::Type(parse_body::<RawTypeBody>(source, &kind, body_value)?),
        "Dictionary" | "DictionaryBO" => {
            RawBody::Dictionary(parse_body::<RawDictionaryBody>(source, &kind, body_value)?)
        }
        "ExtensionTable" | "extension_table" => {
            RawBody::ExtensionTable(parse_body::<RawExtensionTableBody>(source, &kind, body_value)?)
        }
        "Rule" => RawBody::Rule(parse_body::<RawRuleBody>(source, &kind, body_value)?),
        "Action" => RawBody::Action(parse_body::<RawActionBody>(source, &kind, body_value)?),
        "StateMachine" | "ApprovalFlow" => RawBody::StateMachine(parse_body::<
            RawStateMachineBody,
        >(source, &kind, body_value)?),
        "SearchIndex" | "Search" => RawBody::SearchIndex(parse_body::<
            RawSearchIndexBody,
        >(source, &kind, body_value)?),
        "Package" | "ExtensionPackage" => {
            RawBody::Package(parse_body::<RawPackageBody>(source, &kind, body_value)?)
        }
        other => {
            return Err(SemanticError::new(
                "semantic_kind",
                format!("{source}: unknown semantic declaration kind `{other}`"),
            ))
        }
    };
    Ok(RawRecord { id, source: source.to_string(), body })
}

fn take_string(
    map: &mut serde_json::Map<String, Value>,
    key: &str,
    source: &str,
) -> SemanticResult<String> {
    match map.remove(key) {
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value),
        Some(_) => Err(SemanticError::new(
            "semantic_parse",
            format!("{source}: `{key}` must be a non-empty string"),
        )),
        None => Err(SemanticError::new(
            "semantic_parse",
            format!("{source}: missing required `{key}`"),
        )),
    }
}

fn parse_body<T: for<'de> Deserialize<'de>>(
    source: &str,
    kind: &str,
    value: Value,
) -> SemanticResult<T> {
    serde_json::from_value(value).map_err(|error| {
        SemanticError::new(
            "semantic_parse",
            format!("{source}: invalid {kind} declaration: {error}"),
        )
    })
}
