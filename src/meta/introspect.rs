//! DB 元数据表 introspect：**查询构造 + 行解码**，不执行 IO。
//!
//! 调用方（嵌入式 SQLite / 网关后端连接）执行 SQL、把行填进
//! [`IntrospectColumn`] / [`IntrospectIndex`]，再交给
//! [`table_from_introspection`] 得到 `TableDef`。provenance 记为
//! `introspect:<dialect>`（DISTINCT/JOIN 消除等重写只信 introspect 事实）。

use dendro_ir::meta::{
    ColumnDef, IndexDef, IndexMethod, Nullable, SqlType, TableDef, TableName,
};

/// 方言（只影响 introspect SQL 与类型解析亲和性）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrospectDialect {
    Sqlite,
    Pg,
    MySql,
    Duckdb,
}

impl IntrospectDialect {
    pub fn as_str(self) -> &'static str {
        match self {
            IntrospectDialect::Sqlite => "sqlite",
            IntrospectDialect::Pg => "pg",
            IntrospectDialect::MySql => "mysql",
            IntrospectDialect::Duckdb => "duckdb",
        }
    }

    pub fn from_ir(dialect: dendro_ir::channel::Dialect) -> Self {
        match dialect {
            dendro_ir::channel::Dialect::Pg => Self::Pg,
            dendro_ir::channel::Dialect::Mysql => Self::MySql,
            dendro_ir::channel::Dialect::Sqlite => Self::Sqlite,
            dendro_ir::channel::Dialect::Duckdb => Self::Duckdb,
        }
    }
}

/// 一列的内省事实（调用方按方言查询后填充）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntrospectColumn {
    pub name: String,
    /// 物理类型原文（如 `varchar(32)` / `INTEGER`）。
    pub raw_type: String,
    pub nullable: bool,
    pub default: Option<String>,
    pub primary_key: bool,
    pub generated: bool,
    pub collation: Option<String>,
}

/// 一个索引的内省事实。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntrospectIndex {
    pub name: String,
    /// 按索引序号排好的列名。
    pub columns: Vec<String>,
    pub unique: bool,
    /// `btree` / `hash` / `fulltext` / …（小写）。
    pub method: String,
}

/// 构建 `TableDef`（列 + 主键 + 索引 + provenance）。
pub fn table_from_introspection(
    name: TableName,
    dialect: IntrospectDialect,
    columns: &[IntrospectColumn],
    indexes: &[IntrospectIndex],
) -> TableDef {
    let cols: Vec<ColumnDef> = columns
        .iter()
        .map(|c| ColumnDef {
            name: c.name.clone(),
            ty: parse_sql_type(dialect, &c.raw_type),
            raw: Some(c.raw_type.clone()),
            nullable: if c.nullable { Nullable::Yes } else { Nullable::No },
            default: c.default.clone().map(|d| {
                dendro_ir::meta::DefaultSpec::Literal(dendro_ir::meta::Literal::Text(d))
            }),
            generated: c.generated,
            collation: c.collation.clone(),
        })
        .collect();
    let primary_key: Vec<String> = columns
        .iter()
        .filter(|c| c.primary_key)
        .map(|c| c.name.clone())
        .collect();
    let idx: Vec<IndexDef> = indexes
        .iter()
        .map(|i| IndexDef {
            name: i.name.clone(),
            columns: i.columns.clone(),
            unique: i.unique,
            method: index_method(&i.method),
            provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
        })
        .collect();
    TableDef {
        name,
        scope: dendro_ir::meta::Scope::Shared,
        columns: cols,
        constraints: dendro_ir::meta::TableConstraints::default(),
        primary_key,
        primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
        indexes: idx,
        value_types: Vec::new(),
        ext_fields: Vec::new(),
        checks: Vec::new(),
        sources: vec![format!("introspect:{}", dialect.as_str())],
    }
}

pub(crate) fn index_method(m: &str) -> IndexMethod {
    match m.trim().to_ascii_lowercase().as_str() {
        "btree" | "btree_ops" | "primary" | "art" | "" => IndexMethod::BTree,
        "hash" => IndexMethod::Hash,
        "fulltext" | "fts" => IndexMethod::Fulltext,
        "vector" | "ivfflat" | "hnsw" => IndexMethod::Vector,
        "gin" => IndexMethod::Gin,
        "gist" => IndexMethod::Gist,
        "brin" => IndexMethod::Brin,
        "spatial" | "rtree" => IndexMethod::Spatial,
        "bitmap" => IndexMethod::Bitmap,
        other => IndexMethod::Other { raw: other.to_string() },
    }
}

/// 物理类型 → `SqlType`。按方言做最小亲和性归类；未知/复杂类型进 `Other{raw}`
///（绝不静默归错类，跨方言发射对 `Other` 走 `Unrepresentable`）。
pub fn parse_sql_type(dialect: IntrospectDialect, raw: &str) -> SqlType {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    let head = lower.split(['(', ' ']).next().unwrap_or("");
    let args = paren_args(&lower);

    // DuckDB/通用数组后缀：`INTEGER[]` / `VARCHAR[3]`。
    if lower.ends_with("[]") {
        let elem = parse_sql_type(dialect, lower[..lower.len() - 2].trim());
        return SqlType::Array { elem: Box::new(elem) };
    }
    if lower.starts_with("list(") && lower.ends_with(')') {
        let elem = parse_sql_type(dialect, lower[5..lower.len() - 1].trim());
        return SqlType::Array { elem: Box::new(elem) };
    }
    if lower.starts_with("enum(")
        && matches!(dialect, IntrospectDialect::Duckdb | IntrospectDialect::MySql)
    {
        let values = args
            .iter()
            .map(|v| v.trim().trim_matches('\'').replace("''", "'"))
            .collect();
        return SqlType::Enum { name: None, values };
    }
    if head == "vector" {
        let dim = args.first().and_then(|v| v.parse::<u32>().ok());
        return SqlType::Vector {
            dim,
            elem: dendro_ir::meta::VectorElem::F32,
        };
    }
    if dialect == IntrospectDialect::Duckdb {
        match head {
            "hugeint" => return SqlType::Int { bits: 128, signed: true },
            "uhugeint" => return SqlType::Int { bits: 128, signed: false },
            "utinyint" => return SqlType::Int { bits: 8, signed: false },
            "usmallint" => return SqlType::Int { bits: 16, signed: false },
            "uinteger" | "uinteger32" => return SqlType::Int { bits: 32, signed: false },
            "ubigint" => return SqlType::Int { bits: 64, signed: false },
            "struct" | "map" | "union" => return SqlType::Other { raw: t.to_string() },
            _ => {}
        }
    }

    // 多词类型名先判（否则 head 会截断成 `timestamp`/`time` 丢 tz 语义）。
    if lower.starts_with("timestamp with time zone")
        || lower.starts_with("timestamptz")
        || lower.starts_with("timestamp_tz")
    {
        let precision = args.first().and_then(|v| v.parse::<u8>().ok());
        return SqlType::Timestamp {
            instant: true,
            precision,
        };
    }
    if lower.starts_with("timestamp") {
        let precision = args.first().and_then(|v| v.parse::<u8>().ok());
        // MySQL TIMESTAMP is an instant (UTC-normalized); DATETIME is wall-clock.
        return SqlType::Timestamp {
            instant: dialect == IntrospectDialect::MySql,
            precision,
        };
    }
    if lower.starts_with("time with time zone") || lower.starts_with("timetz") {
        return SqlType::Time { tz: true };
    }

    // MySQL unsigned 修饰（先剥后缀再归类；否则 `bigint` 已先命中）。
    if let Some(base) = lower.strip_suffix(" unsigned") {
        let mut ty = parse_sql_type(dialect, base);
        if let SqlType::Int { bits, .. } = ty {
            ty = SqlType::Int { bits, signed: false };
        }
        return ty;
    }

    // SQLite INTEGER 亲和性一律 64 位（覆盖通用 int32 别名）。
    if dialect == IntrospectDialect::Sqlite
        && matches!(
            head,
            "integer" | "int" | "int2" | "int4" | "int8" | "bigint" | "smallint"
                | "tinyint" | "mediumint"
        )
    {
        return SqlType::Int { bits: 64, signed: true };
    }

    // 通用/方言别名
    match head {
        "bool" | "boolean" => return SqlType::Bool,
        "int" | "integer" | "int4" | "mediumint" => {
            return SqlType::Int { bits: 32, signed: true }
        }
        "int8" | "bigint" => return SqlType::Int { bits: 64, signed: true },
        "int2" | "smallint" => return SqlType::Int { bits: 16, signed: true },
        "tinyint" => return SqlType::Int { bits: 8, signed: true },
        "float4" | "real" => return SqlType::Float { bits: 32 },
        "float8" | "double" | "double precision" => return SqlType::Float { bits: 64 },
        "float" => return SqlType::Float { bits: 32 },
        "text" | "varchar" | "character varying" | "char" | "character" | "varchar2"
        | "tinytext" | "mediumtext" | "longtext" => {
            let max = args.first().and_then(|s| s.parse::<u32>().ok());
            let padded = matches!(head, "char" | "character");
            return SqlType::Text { max, padded };
        }
        "bytea" | "blob" | "binary" | "varbinary" | "raw" | "tinyblob" | "mediumblob"
        | "longblob" => {
            return SqlType::Bytes { max: args.first().and_then(|s| s.parse().ok()) }
        }
        "date" => return SqlType::Date,
        "time" => return SqlType::Time { tz: false },
        "timetz" | "time with time zone" => return SqlType::Time { tz: true },
        "timestamp" | "datetime" | "timestamp_s" | "timestamp_ms" | "timestamp_ns" => {
            return SqlType::Timestamp { instant: false, precision: None }
        }
        "timestamptz" | "timestamp with time zone" | "timestamp_tz" => {
            return SqlType::Timestamp { instant: true, precision: None }
        }
        "interval" => return SqlType::Interval,
        "json" => {
            return SqlType::Json {
                normalized: dialect == IntrospectDialect::MySql,
            }
        }
        "jsonb" => return SqlType::Json { normalized: true },
        "uuid" => return SqlType::Uuid,
        "numeric" | "decimal" | "dec" | "number" => {
            let p = args.first().and_then(|s| s.parse::<u8>().ok());
            let s = args.get(1).and_then(|s| s.parse::<i8>().ok());
            return SqlType::Decimal { p, s };
        }
        _ => {}
    }

    // SQLite 类型亲和性（无参数名精确匹配后）：INTEGER/TEXT/REAL/BLOB/NUMERIC 前缀。
    if dialect == IntrospectDialect::Sqlite {
        if lower.contains("int") {
            return SqlType::Int { bits: 64, signed: true };
        }
        if lower.contains("char") || lower.contains("clob") || lower.contains("text") {
            return SqlType::Text { max: None, padded: false };
        }
        if lower.contains("blob") || lower.is_empty() {
            return SqlType::Bytes { max: None };
        }
        if lower.contains("real") || lower.contains("floa") || lower.contains("doub") {
            return SqlType::Float { bits: 64 };
        }
        if lower.contains("bool") {
            return SqlType::Bool;
        }
        if lower.contains("date") || lower.contains("time") {
            return SqlType::Timestamp { instant: false, precision: None };
        }
        if lower.contains("numeric") || lower.contains("decimal") {
            return SqlType::Decimal { p: None, s: None };
        }
    }

    SqlType::Other { raw: t.to_string() }
}

fn paren_args(lower: &str) -> Vec<&str> {
    match (lower.find('('), lower.rfind(')')) {
        (Some(a), Some(b)) if b > a => lower[a + 1..b]
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// SQL 构造（调用方执行；占位符/引号按方言）
// ---------------------------------------------------------------------------

/// SQLite: `PRAGMA table_info("t")` → cid,name,type,notnull,dflt_value,pk。
pub fn sqlite_table_info_sql(table: &str) -> String {
    format!("PRAGMA table_info({})", quote_ident(table, '"'))
}

/// SQLite: `PRAGMA index_list("t")` → seq,name,unique,origin,partial。
pub fn sqlite_index_list_sql(table: &str) -> String {
    format!("PRAGMA index_list({})", quote_ident(table, '"'))
}

/// SQLite: `PRAGMA index_info("idx")` → seqno,cid,name。
pub fn sqlite_index_info_sql(index: &str) -> String {
    format!("PRAGMA index_info({})", quote_ident(index, '"'))
}

/// PG（$1=schema，$2=table）：information_schema.columns。
pub const PG_COLUMNS_SQL: &str = "SELECT column_name, data_type, udt_name, is_nullable, \
     column_default, is_generated, collation_name \
     FROM information_schema.columns WHERE table_schema = $1 AND table_name = $2 \
     ORDER BY ordinal_position";

/// PG（$1=schema，$2=table）：索引（含唯一/方法/列序）。
pub const PG_INDEXES_SQL: &str = "SELECT i.relname AS index_name, ix.indisunique AS is_unique, \
     am.amname AS method, a.attname AS column_name, k.ord \
     FROM pg_index ix JOIN pg_class i ON i.oid = ix.indexrelid \
     JOIN pg_class t ON t.oid = ix.indrelid \
     JOIN pg_namespace n ON n.oid = t.relnamespace \
     JOIN pg_am am ON am.oid = i.relam \
     JOIN LATERAL unnest(ix.indkey) WITH ORDINALITY AS k(attnum, ord) ON true \
     JOIN pg_attribute a ON a.attrelid = t.oid AND a.attnum = k.attnum \
     WHERE n.nspname = $1 AND t.relname = $2 ORDER BY i.relname, k.ord";

/// MySQL（?=schema，?=table）：列。
pub const MYSQL_COLUMNS_SQL: &str = "SELECT COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, \
     COLUMN_DEFAULT, EXTRA, COLLATION_NAME \
     FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
     ORDER BY ORDINAL_POSITION";

/// MySQL（?=schema，?=table）：索引。
pub const MYSQL_INDEXES_SQL: &str = "SELECT INDEX_NAME, NON_UNIQUE, INDEX_TYPE, COLUMN_NAME, SEQ_IN_INDEX \
     FROM information_schema.STATISTICS WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
     ORDER BY INDEX_NAME, SEQ_IN_INDEX";

fn quote_ident(s: &str, q: char) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push(q);
    for c in s.chars() {
        if c == q {
            out.push(q);
        }
        out.push(c);
    }
    out.push(q);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_introspection_builds_table_def() {
        let cols = vec![
            IntrospectColumn {
                name: "id".into(),
                raw_type: "INTEGER".into(),
                nullable: false,
                default: None,
                primary_key: true,
                generated: false,
                collation: None,
            },
            IntrospectColumn {
                name: "name".into(),
                raw_type: "TEXT".into(),
                nullable: true,
                default: Some("'x'".into()),
                primary_key: false,
                generated: false,
                collation: Some("BINARY".into()),
            },
        ];
        let idx = vec![IntrospectIndex {
            name: "users_name".into(),
            columns: vec!["name".into()],
            unique: false,
            method: "btree".into(),
        }];
        let t = table_from_introspection(
            TableName::simple("users"),
            IntrospectDialect::Sqlite,
            &cols,
            &idx,
        );
        assert_eq!(t.primary_key, vec!["id".to_string()]);
        assert_eq!(t.columns[0].ty, SqlType::Int { bits: 64, signed: true });
        assert_eq!(t.columns[1].ty, SqlType::Text { max: None, padded: false });
        assert_eq!(t.indexes[0].method, IndexMethod::BTree);
        assert_eq!(t.sources, vec!["introspect:sqlite".to_string()]);
    }

    #[test]
    fn unknown_types_go_to_other_not_guessed() {
        assert_eq!(
            parse_sql_type(IntrospectDialect::Pg, "inet"),
            SqlType::Other { raw: "inet".into() }
        );
        assert_eq!(
            parse_sql_type(IntrospectDialect::Pg, "numeric(12,2)"),
            SqlType::Decimal { p: Some(12), s: Some(2) }
        );
        assert_eq!(
            parse_sql_type(IntrospectDialect::MySql, "bigint unsigned"),
            SqlType::Int { bits: 64, signed: false }
        );
    }

    #[test]
    fn sql_builders_quote() {
        assert_eq!(sqlite_table_info_sql("t"), "PRAGMA table_info(\"t\")");
        assert_eq!(sqlite_index_info_sql("a\"b"), "PRAGMA index_info(\"a\"\"b\")");
    }
}
