//! MySQL comprehensive metadata + observability coverage.
//!
//! Supplemental catalog queries cover `information_schema` objects beyond the
//! core table/column/constraint/index/trigger/statistics plan:
//! routines + parameters, partitions, events, tablespaces/files, privilege
//! views, collations/character sets, engines, keywords, spatial reference
//! systems, plugins, roles and key-column-usage extras.
//!
//! Runtime observability queries use `performance_schema` where available and
//! tolerate disabled performance_schema / missing privileges through optional
//! queries.  No raw SQL text is returned: `PROCESSLIST.INFO` is fingerprinted
//! with `MD5()` (and locally in the decoder when a synthetic result carries
//! only raw `INFO`), and statement-digest queries never select `DIGEST_TEXT`.

use std::collections::BTreeMap;

use dendro_ir::meta::{
    insert_dialect_attr, CatalogObjectMetadata, ExtendedStatisticsMetadata, MetaResult, MetaValue,
    MetadataSnapshot, ObjectName, PartitionMetadata, PrivilegeMetadata, RoutineKind,
    RoutineMetadata, TablespaceMetadata,
};
use dendro_ir::observe::{
    InMemoryObservability, IndexObservation, LockObservation, ObservabilityProvider,
    QueryObservation, RelationObservation, SessionObservation,
};

use crate::meta::unified::{
    IntrospectRequest, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

// ---------------------------------------------------------------------------
// Small text/SQL helpers
// ---------------------------------------------------------------------------

fn sql_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        match ch {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

fn push_eq_filter(sql: &mut String, column: &str, value: Option<&str>) {
    if let Some(value) = value {
        sql.push_str(" AND ");
        sql.push_str(column);
        sql.push_str(" = ");
        sql.push_str(&sql_literal(value));
    }
}

fn nonempty_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| rs.nonempty(row, name))
}

fn text_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| rs.text(row, name))
}

fn u64_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<u64> {
    names.iter().find_map(|name| rs.u64(row, name))
}

fn i64_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<i64> {
    names.iter().find_map(|name| rs.i64(row, name))
}

fn boolish_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<bool> {
    names.iter().find_map(|name| rs.boolish(row, name))
}

fn parse_bool_text(raw: Option<&str>) -> Option<bool> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }
    match raw.to_ascii_lowercase().as_str() {
        "yes" | "y" | "true" | "t" | "1" | "on" | "enabled" | "default" => Some(true),
        "no" | "n" | "false" | "f" | "0" | "off" | "disabled" | "unavailable" => Some(false),
        other if other.contains("not deterministic") => Some(false),
        other if other.contains("deterministic") => Some(true),
        _ => None,
    }
}

fn schema_matches(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, None) => true,
        _ => false,
    }
}

fn meta_int(value: u64) -> MetaValue {
    match i64::try_from(value) {
        Ok(value) => MetaValue::Int(value),
        Err(_) => MetaValue::Text(value.to_string()),
    }
}

fn attr_text(attrs: &mut BTreeMap<String, MetaValue>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        insert_dialect_attr(attrs, "mysql", key, MetaValue::Text(value));
    }
}

fn attr_u64(attrs: &mut BTreeMap<String, MetaValue>, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        insert_dialect_attr(attrs, "mysql", key, meta_int(value));
    }
}

fn attr_bool(attrs: &mut BTreeMap<String, MetaValue>, key: &str, value: Option<bool>) {
    if let Some(value) = value {
        insert_dialect_attr(attrs, "mysql", key, MetaValue::Bool(value));
    }
}

fn obj_text(obj: &mut CatalogObjectMetadata, key: &str, value: Option<String>) {
    if let Some(value) = value {
        obj.insert_attr(key, MetaValue::Text(value));
    }
}

fn obj_u64(obj: &mut CatalogObjectMetadata, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        obj.insert_attr(key, meta_int(value));
    }
}

fn obj_bool(obj: &mut CatalogObjectMetadata, key: &str, value: Option<bool>) {
    if let Some(value) = value {
        obj.insert_attr(key, MetaValue::Bool(value));
    }
}

fn obj_flag_text(obj: &mut CatalogObjectMetadata, key: &str, raw: Option<String>) {
    if let Some(raw) = raw {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(flag) = parse_bool_text(Some(trimmed)) {
            obj.insert_attr(key, MetaValue::Bool(flag));
        } else {
            obj.insert_attr(key, MetaValue::Text(trimmed.to_string()));
        }
    }
}

/// Pure-Rust MD5 hex digest used only as a defensive fallback when a
/// synthetic result set carries raw `PROCESSLIST.INFO` without `MD5(INFO)`.
/// Generated SQL always computes `MD5(INFO)` server-side so raw SQL never
/// leaves the server in normal operation.
fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14,
        20, 5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11,
        16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in msg.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (index, bytes) in chunk.as_chunks::<4>().0.iter().enumerate() {
            words[index] =
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let x = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(words[g]);
            b = b.wrapping_add(x.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Supplemental catalog query plan
// ---------------------------------------------------------------------------

pub fn supplemental_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    let schema = request.schema;
    let relation = request.relation;

    // Routines -------------------------------------------------------------
    let mut routines = String::from(
        "SELECT SPECIFIC_NAME AS specific_name, ROUTINE_SCHEMA AS schema_name, \
         ROUTINE_NAME AS routine_name, ROUTINE_TYPE AS routine_type, \
         DATA_TYPE AS data_type, DTD_IDENTIFIER AS dtd_identifier, \
         ROUTINE_BODY AS routine_body, ROUTINE_DEFINITION AS routine_definition, \
         EXTERNAL_LANGUAGE AS external_language, \
         IS_DETERMINISTIC AS is_deterministic, \
         SQL_DATA_ACCESS AS sql_data_access, SECURITY_TYPE AS security_type, \
         CREATED AS created, LAST_ALTERED AS last_altered, SQL_MODE AS sql_mode, \
         ROUTINE_COMMENT AS comment, DEFINER AS definer, \
         CHARACTER_SET_CLIENT AS character_set_client, \
         COLLATION_CONNECTION AS collation_connection, \
         DATABASE_COLLATION AS database_collation \
         FROM information_schema.ROUTINES WHERE TRUE",
    );
    push_eq_filter(&mut routines, "ROUTINE_SCHEMA", schema);
    push_eq_filter(&mut routines, "ROUTINE_NAME", relation);
    routines.push_str(
        " ORDER BY ROUTINE_SCHEMA, ROUTINE_NAME, SPECIFIC_NAME",
    );
    out.push(MetadataQuery::new(MetadataQueryKind::Routines, routines));

    // Routine parameters ---------------------------------------------------
    let mut params = String::from(
        "SELECT p.SPECIFIC_SCHEMA AS schema_name, p.SPECIFIC_NAME AS specific_name, \
         p.ROUTINE_TYPE AS routine_type, r.ROUTINE_NAME AS routine_name, \
         p.ORDINAL_POSITION AS ordinal_position, \
         p.PARAMETER_MODE AS parameter_mode, p.PARAMETER_NAME AS parameter_name, \
         p.DATA_TYPE AS data_type, p.DTD_IDENTIFIER AS dtd_identifier, \
         p.CHARACTER_MAXIMUM_LENGTH AS character_max_length, \
         p.CHARACTER_OCTET_LENGTH AS character_octet_length, \
         p.CHARACTER_SET_NAME AS charset_name, p.COLLATION_NAME AS collation_name, \
         p.NUMERIC_PRECISION AS numeric_precision, \
         p.NUMERIC_SCALE AS numeric_scale, \
         p.DATETIME_PRECISION AS datetime_precision \
         FROM information_schema.PARAMETERS p \
         LEFT JOIN information_schema.ROUTINES r \
           ON r.ROUTINE_SCHEMA = p.SPECIFIC_SCHEMA \
          AND r.SPECIFIC_NAME = p.SPECIFIC_NAME \
          AND r.ROUTINE_TYPE = p.ROUTINE_TYPE \
         WHERE TRUE",
    );
    push_eq_filter(&mut params, "p.SPECIFIC_SCHEMA", schema);
    push_eq_filter(&mut params, "r.ROUTINE_NAME", relation);
    params.push_str(
        " ORDER BY p.SPECIFIC_SCHEMA, p.SPECIFIC_NAME, p.ORDINAL_POSITION",
    );
    out.push(MetadataQuery::new(MetadataQueryKind::RoutineParameters, params));

    // Partitions -----------------------------------------------------------
    let mut partitions = String::from(
        "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
         PARTITION_NAME AS partition_name, SUBPARTITION_NAME AS subpartition_name, \
         PARTITION_ORDINAL_POSITION AS partition_ordinal_position, \
         SUBPARTITION_ORDINAL_POSITION AS subpartition_ordinal_position, \
         PARTITION_METHOD AS partition_method, \
         SUBPARTITION_METHOD AS subpartition_method, \
         PARTITION_EXPRESSION AS partition_expression, \
         SUBPARTITION_EXPRESSION AS subpartition_expression, \
         PARTITION_DESCRIPTION AS partition_description, \
         TABLE_ROWS AS table_rows, AVG_ROW_LENGTH AS avg_row_length, \
         DATA_LENGTH AS data_length, MAX_DATA_LENGTH AS max_data_length, \
         INDEX_LENGTH AS index_length, DATA_FREE AS data_free, \
         CREATE_TIME AS create_time, UPDATE_TIME AS update_time, \
         CHECK_TIME AS check_time, CHECKSUM AS checksum, \
         PARTITION_COMMENT AS partition_comment, NODEGROUP AS nodegroup, \
         TABLESPACE_NAME AS tablespace_name \
         FROM information_schema.PARTITIONS \
         WHERE (PARTITION_NAME IS NOT NULL OR PARTITION_METHOD IS NOT NULL)",
    );
    push_eq_filter(&mut partitions, "TABLE_SCHEMA", schema);
    push_eq_filter(&mut partitions, "TABLE_NAME", relation);
    partitions.push_str(
        " ORDER BY TABLE_SCHEMA, TABLE_NAME, PARTITION_ORDINAL_POSITION, \
         SUBPARTITION_ORDINAL_POSITION",
    );
    out.push(MetadataQuery::new(MetadataQueryKind::Partitions, partitions));

    // Privileges (global/schema/table/column) ------------------------------
    let schema_cond = schema
        .map(|s| format!("TABLE_SCHEMA = {}", sql_literal(s)))
        .unwrap_or_else(|| "TRUE".to_string());
    let table_cond = match (schema, relation) {
        (Some(s), Some(r)) => format!(
            "TABLE_SCHEMA = {} AND TABLE_NAME = {}",
            sql_literal(s),
            sql_literal(r)
        ),
        (Some(s), None) => format!("TABLE_SCHEMA = {}", sql_literal(s)),
        (None, Some(r)) => format!("TABLE_NAME = {}", sql_literal(r)),
        (None, None) => "TRUE".to_string(),
    };
    let privileges = format!(
        "SELECT 'user' AS privilege_level, GRANTEE AS grantee, NULL AS grantor, \
         TABLE_CATALOG AS table_catalog, NULL AS table_schema, NULL AS table_name, \
         NULL AS column_name, PRIVILEGE_TYPE AS privilege_type, \
         IS_GRANTABLE AS is_grantable \
         FROM information_schema.USER_PRIVILEGES \
         UNION ALL \
         SELECT 'schema' AS privilege_level, GRANTEE, NULL, TABLE_CATALOG, \
         TABLE_SCHEMA, NULL, NULL, PRIVILEGE_TYPE, IS_GRANTABLE \
         FROM information_schema.SCHEMA_PRIVILEGES WHERE {schema_cond} \
         UNION ALL \
         SELECT 'table' AS privilege_level, GRANTEE, NULL, TABLE_CATALOG, \
         TABLE_SCHEMA, TABLE_NAME, NULL, PRIVILEGE_TYPE, IS_GRANTABLE \
         FROM information_schema.TABLE_PRIVILEGES WHERE {table_cond} \
         UNION ALL \
         SELECT 'column' AS privilege_level, GRANTEE, NULL, TABLE_CATALOG, \
         TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, PRIVILEGE_TYPE, IS_GRANTABLE \
         FROM information_schema.COLUMN_PRIVILEGES WHERE {table_cond} \
         ORDER BY privilege_level, table_schema, table_name, column_name, privilege_type"
    );
    out.push(MetadataQuery::new(MetadataQueryKind::Privileges, privileges).optional());

    // Column histograms (extended statistics) ------------------------------
    let mut ext_stats = String::from(
        "SELECT SCHEMA_NAME AS schema_name, TABLE_NAME AS table_name, \
         COLUMN_NAME AS column_name, HISTOGRAM AS histogram_json \
         FROM information_schema.COLUMN_STATISTICS WHERE TRUE",
    );
    push_eq_filter(&mut ext_stats, "SCHEMA_NAME", schema);
    push_eq_filter(&mut ext_stats, "TABLE_NAME", relation);
    ext_stats.push_str(" ORDER BY SCHEMA_NAME, TABLE_NAME, COLUMN_NAME");
    out.push(
        MetadataQuery::new(MetadataQueryKind::ExtendedStatistics, ext_stats).optional(),
    );

    // Tablespaces (8.0; removed in 8.4+, hence optional) -------------------
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Tablespaces,
            "SELECT 'tablespaces' AS tablespace_source, \
             TABLESPACE_NAME AS tablespace_name, ENGINE AS engine, \
             TABLESPACE_TYPE AS tablespace_type, \
             LOGFILE_GROUP_NAME AS logfile_group_name, \
             EXTENT_SIZE AS extent_size, \
             AUTOEXTEND_SIZE AS autoextend_size, MAXIMUM_SIZE AS maximum_size, \
             NODEGROUP_ID AS nodegroup_id, \
             TABLESPACE_COMMENT AS tablespace_comment \
             FROM information_schema.TABLESPACES ORDER BY TABLESPACE_NAME",
        )
        .optional(),
    );
    let mut innodb_tablespaces = String::from(
        "SELECT 'innodb_tablespaces' AS tablespace_source, \
         NAME AS tablespace_name, SPACE AS space_id, FLAG AS flag, \
         ROW_FORMAT AS row_format, PAGE_SIZE AS page_size, \
         ZIP_PAGE_SIZE AS zip_page_size, SPACE_TYPE AS space_type, \
         FS_BLOCK_SIZE AS fs_block_size, FILE_SIZE AS file_size, \
         ALLOCATED_SIZE AS allocated_size, ENCRYPTION AS encryption \
         FROM information_schema.INNODB_TABLESPACES WHERE TRUE",
    );
    match (schema, relation) {
        (Some(s), Some(r)) => {
            let name = format!("{s}/{r}");
            innodb_tablespaces.push_str(&format!(
                " AND NAME = {}",
                sql_literal(&name)
            ));
        }
        (Some(s), None) => {
            innodb_tablespaces.push_str(&format!(
                " AND NAME LIKE CONCAT({}, '/%')",
                sql_literal(s)
            ));
        }
        (None, Some(r)) => {
            innodb_tablespaces.push_str(&format!(
                " AND NAME = {}",
                sql_literal(r)
            ));
        }
        (None, None) => {}
    }
    innodb_tablespaces.push_str(" ORDER BY NAME");
    out.push(
        MetadataQuery::new(MetadataQueryKind::Tablespaces, innodb_tablespaces)
            .optional(),
    );

    // Events -> CatalogObjects kind=event ----------------------------------
    let mut events = String::from(
        "SELECT 'event' AS object_kind, EVENT_SCHEMA AS schema_name, \
         EVENT_NAME AS event_name, DEFINER AS definer, TIME_ZONE AS time_zone, \
         EVENT_BODY AS event_body, EVENT_DEFINITION AS event_definition, \
         EVENT_TYPE AS event_type, EXECUTE_AT AS execute_at, \
         INTERVAL_VALUE AS interval_value, INTERVAL_FIELD AS interval_field, \
         SQL_MODE AS sql_mode, STARTS AS starts, ENDS AS ends, \
         STATUS AS status, ON_COMPLETION AS on_completion, \
         CREATED AS created, LAST_ALTERED AS last_altered, \
         LAST_EXECUTED AS last_executed, EVENT_COMMENT AS event_comment, \
         ORIGINATOR AS originator, \
         CHARACTER_SET_CLIENT AS character_set_client, \
         COLLATION_CONNECTION AS collation_connection, \
         DATABASE_COLLATION AS database_collation \
         FROM information_schema.EVENTS WHERE TRUE",
    );
    push_eq_filter(&mut events, "EVENT_SCHEMA", schema);
    events.push_str(" ORDER BY EVENT_SCHEMA, EVENT_NAME");
    out.push(MetadataQuery::new(MetadataQueryKind::CatalogObjects, events).optional());

    // Files -> CatalogObjects kind=tablespace_file (needs PROCESS) ---------
    let mut files = String::from(
        "SELECT 'tablespace_file' AS object_kind, FILE_ID AS file_id, \
         FILE_NAME AS file_name, FILE_TYPE AS file_type, \
         TABLESPACE_NAME AS tablespace_name, TABLE_CATALOG AS table_catalog, \
         TABLE_SCHEMA AS table_schema, TABLE_NAME AS table_name, \
         ENGINE AS engine, EXTENT_SIZE AS extent_size, \
         INITIAL_SIZE AS initial_size, TOTAL_EXTENTS AS total_extents, \
         FREE_EXTENTS AS free_extents, MAXIMUM_SIZE AS maximum_size, \
         AUTOEXTEND_SIZE AS autoextend_size, CREATION_TIME AS creation_time, \
         LAST_UPDATE_TIME AS last_update_time, VERSION AS version, \
         ROW_FORMAT AS row_format, TABLE_ROWS AS table_rows, \
         AVG_ROW_LENGTH AS avg_row_length, DATA_LENGTH AS data_length, \
         MAX_DATA_LENGTH AS max_data_length, INDEX_LENGTH AS index_length, \
         DATA_FREE AS data_free, CREATE_TIME AS create_time, \
         UPDATE_TIME AS update_time, CHECK_TIME AS check_time, \
         CHECKSUM AS checksum, STATUS AS status, EXTRA AS extra \
         FROM information_schema.FILES WHERE TRUE",
    );
    push_eq_filter(&mut files, "TABLE_SCHEMA", schema);
    push_eq_filter(&mut files, "TABLE_NAME", relation);
    files.push_str(" ORDER BY TABLESPACE_NAME, FILE_NAME");
    out.push(MetadataQuery::new(MetadataQueryKind::CatalogObjects, files).optional());

    // Collations + character sets ------------------------------------------
    out.push(MetadataQuery::new(
        MetadataQueryKind::Collations,
        "SELECT 'collation' AS object_kind, COLLATION_NAME AS collation_name, \
         CHARACTER_SET_NAME AS charset_name, ID AS collation_id, \
         IS_DEFAULT AS is_default, IS_COMPILED AS is_compiled, \
         SORTLEN AS sortlen, PAD_ATTRIBUTE AS pad_attribute, \
         NULL AS default_collation, NULL AS description, NULL AS maxlen \
         FROM information_schema.COLLATIONS \
         UNION ALL \
         SELECT 'charset' AS object_kind, NULL AS collation_name, \
         CHARACTER_SET_NAME AS charset_name, NULL AS collation_id, \
         NULL AS is_default, NULL AS is_compiled, \
         NULL AS sortlen, NULL AS pad_attribute, \
         DEFAULT_COLLATE_NAME AS default_collation, \
         DESCRIPTION AS description, MAXLEN AS maxlen \
         FROM information_schema.CHARACTER_SETS \
         ORDER BY object_kind, charset_name, collation_name",
    ));

    // Engines --------------------------------------------------------------
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        "SELECT 'engine' AS object_kind, ENGINE AS object_name, \
         SUPPORT AS support, TRANSACTIONS AS transactions, XA AS xa, \
         SAVEPOINTS AS savepoints, COMMENT AS comment \
         FROM information_schema.ENGINES ORDER BY ENGINE",
    ));

    // KEY_COLUMN_USAGE extras ---------------------------------------------
    let mut kcu = String::from(
        "SELECT 'key_column_usage' AS object_kind, \
         CONSTRAINT_SCHEMA AS constraint_schema, \
         CONSTRAINT_NAME AS constraint_name, TABLE_SCHEMA AS table_schema, \
         TABLE_NAME AS table_name, COLUMN_NAME AS column_name, \
         ORDINAL_POSITION AS ordinal_position, \
         POSITION_IN_UNIQUE_CONSTRAINT AS position_in_unique_constraint, \
         REFERENCED_TABLE_SCHEMA AS ref_schema_name, \
         REFERENCED_TABLE_NAME AS ref_table_name, \
         REFERENCED_COLUMN_NAME AS ref_column_name \
         FROM information_schema.KEY_COLUMN_USAGE WHERE TRUE",
    );
    push_eq_filter(&mut kcu, "TABLE_SCHEMA", schema);
    push_eq_filter(&mut kcu, "TABLE_NAME", relation);
    kcu.push_str(
        " ORDER BY CONSTRAINT_SCHEMA, CONSTRAINT_NAME, ORDINAL_POSITION",
    );
    out.push(MetadataQuery::new(MetadataQueryKind::CatalogObjects, kcu));

    // Spatial reference systems / keywords / plugins (version-dependent) ---
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'spatial_reference_system' AS object_kind, \
             SRS_NAME AS object_name, SRS_ID AS srs_id, \
             ORGANIZATION AS organization, \
             ORGANIZATION_COORDSYS_ID AS organization_coordsys_id, \
             DEFINITION AS definition, DESCRIPTION AS description \
             FROM information_schema.ST_SPATIAL_REFERENCE_SYSTEMS \
             ORDER BY SRS_ID",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'keyword' AS object_kind, WORD AS object_name, \
             RESERVED AS reserved FROM information_schema.KEYWORDS ORDER BY WORD",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'plugin' AS object_kind, PLUGIN_NAME AS object_name, \
             PLUGIN_STATUS AS status, PLUGIN_TYPE AS plugin_type, \
             PLUGIN_LIBRARY AS plugin_library, \
             PLUGIN_LIBRARY_VERSION AS plugin_library_version, \
             PLUGIN_AUTHOR AS author, PLUGIN_DESCRIPTION AS description, \
             PLUGIN_LICENSE AS license, LOAD_OPTION AS load_option, \
             PLUGIN_VERSION AS plugin_version \
             FROM information_schema.PLUGINS ORDER BY PLUGIN_NAME",
        )
        .optional(),
    );

    // Role/role-grant views and user attributes (8.0, optional) ------------
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'applicable_role' AS object_kind, GRANTEE AS grantee, \
             ROLE_NAME AS role_name, ROLE_HOST AS role_host, \
             IS_GRANTABLE AS is_grantable, IS_DEFAULT AS is_default \
             FROM information_schema.APPLICABLE_ROLES \
             ORDER BY GRANTEE, ROLE_NAME",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'enabled_role' AS object_kind, ROLE_NAME AS role_name, \
             ROLE_HOST AS role_host, IS_DEFAULT AS is_default \
             FROM information_schema.ENABLED_ROLES ORDER BY ROLE_NAME",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'role_table_grant' AS object_kind, GRANTEE AS grantee, \
             TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
             PRIVILEGE_TYPE AS privilege_type, IS_GRANTABLE AS is_grantable \
             FROM information_schema.ROLE_TABLE_GRANTS \
             ORDER BY GRANTEE, TABLE_SCHEMA, TABLE_NAME, PRIVILEGE_TYPE",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'role_column_grant' AS object_kind, GRANTEE AS grantee, \
             TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
             COLUMN_NAME AS column_name, PRIVILEGE_TYPE AS privilege_type, \
             IS_GRANTABLE AS is_grantable \
             FROM information_schema.ROLE_COLUMN_GRANTS \
             ORDER BY GRANTEE, TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'role_routine_grant' AS object_kind, GRANTEE AS grantee, \
             SPECIFIC_SCHEMA AS schema_name, SPECIFIC_NAME AS object_name, \
             PRIVILEGE_TYPE AS privilege_type, IS_GRANTABLE AS is_grantable \
             FROM information_schema.ROLE_ROUTINE_GRANTS \
             ORDER BY GRANTEE, SPECIFIC_SCHEMA, SPECIFIC_NAME",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'user_attribute' AS object_kind, USER AS user_name, \
             HOST AS host_name, ATTRIBUTE AS attribute \
             FROM information_schema.USER_ATTRIBUTES ORDER BY USER, HOST",
        )
        .optional(),
    );

    out
}

// ---------------------------------------------------------------------------
// Supplemental catalog decoding
// ---------------------------------------------------------------------------

pub fn decode_supplemental(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    decode_routines(snapshot, results);
    decode_routine_parameters(snapshot, results);
    decode_partitions(snapshot, results);
    decode_extended_statistics(snapshot, results);
    decode_tablespaces(snapshot, results);
    decode_privileges(snapshot, results);
    decode_collations(snapshot, results);
    decode_catalog_objects(snapshot, results);
    Ok(())
}

fn routine_kind(raw: &str) -> RoutineKind {
    match raw.trim().to_ascii_uppercase().as_str() {
        "FUNCTION" => RoutineKind::Function,
        "PROCEDURE" => RoutineKind::Procedure,
        "AGGREGATE" => RoutineKind::Aggregate,
        "WINDOW" => RoutineKind::Window,
        "MACRO" => RoutineKind::Macro,
        "" => RoutineKind::Function,
        other => RoutineKind::Other {
            raw: other.to_string(),
        },
    }
}

fn find_routine_index(
    snapshot: &MetadataSnapshot,
    schema: Option<&str>,
    name: &str,
    specific: Option<&str>,
) -> Option<usize> {
    snapshot.routines.iter().position(|routine| {
        routine.name.name.eq_ignore_ascii_case(name)
            && schema_matches(routine.name.schema.as_deref(), schema)
            && match specific {
                Some(specific) => match routine
                    .dialect_attrs
                    .get("mysql.specific_name")
                    .and_then(MetaValue::as_text)
                {
                    Some(existing) => existing.eq_ignore_ascii_case(specific),
                    None => true,
                },
                None => true,
            }
    })
}

fn decode_routines(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Routines) {
        for row in 0..rs.rows.len() {
            let Some(name) = nonempty_any(rs, row, &["routine_name", "name"]) else {
                continue;
            };
            let schema = nonempty_any(rs, row, &["schema_name", "routine_schema"]);
            let specific = nonempty_any(rs, row, &["specific_name"]);
            let routine_type = nonempty_any(rs, row, &["routine_type"]).unwrap_or_default();
            let kind = routine_kind(&routine_type);
            let data_type = nonempty_any(rs, row, &["data_type"]);
            let dtd = nonempty_any(rs, row, &["dtd_identifier"]);
            let routine_body = nonempty_any(rs, row, &["routine_body"]);
            let external_language = nonempty_any(rs, row, &["external_language"]);
            let deterministic = boolish_any(rs, row, &["is_deterministic", "deterministic"])
                .or_else(|| {
                    parse_bool_text(
                        nonempty_any(rs, row, &["is_deterministic"]).as_deref(),
                    )
                });
            let security_type = nonempty_any(rs, row, &["security_type"]);
            let security_definer = security_type
                .as_deref()
                .map(|value| value.eq_ignore_ascii_case("DEFINER"));
            let definition = nonempty_any(rs, row, &["routine_definition", "definition"]);
            let comment = nonempty_any(rs, row, &["comment", "routine_comment"]);
            let return_type = if matches!(kind, RoutineKind::Function) {
                dtd.clone().or_else(|| data_type.clone())
            } else {
                dtd.clone()
            };
            let mut dialect_attrs = BTreeMap::new();
            attr_text(&mut dialect_attrs, "specific_name", specific.clone());
            attr_text(
                &mut dialect_attrs,
                "routine_type",
                (!routine_type.is_empty()).then(|| routine_type.clone()),
            );
            attr_text(&mut dialect_attrs, "data_type", data_type.clone());
            attr_text(&mut dialect_attrs, "dtd_identifier", dtd.clone());
            attr_text(&mut dialect_attrs, "routine_body", routine_body.clone());
            attr_text(
                &mut dialect_attrs,
                "external_language",
                external_language.clone(),
            );
            attr_text(
                &mut dialect_attrs,
                "sql_data_access",
                nonempty_any(rs, row, &["sql_data_access"]),
            );
            attr_text(
                &mut dialect_attrs,
                "security_type",
                security_type.clone(),
            );
            attr_text(
                &mut dialect_attrs,
                "definer",
                nonempty_any(rs, row, &["definer"]),
            );
            attr_text(
                &mut dialect_attrs,
                "created",
                nonempty_any(rs, row, &["created"]),
            );
            attr_text(
                &mut dialect_attrs,
                "last_altered",
                nonempty_any(rs, row, &["last_altered"]),
            );
            attr_text(
                &mut dialect_attrs,
                "sql_mode",
                nonempty_any(rs, row, &["sql_mode"]),
            );
            attr_text(
                &mut dialect_attrs,
                "character_set_client",
                nonempty_any(rs, row, &["character_set_client"]),
            );
            attr_text(
                &mut dialect_attrs,
                "collation_connection",
                nonempty_any(rs, row, &["collation_connection"]),
            );
            attr_text(
                &mut dialect_attrs,
                "database_collation",
                nonempty_any(rs, row, &["database_collation"]),
            );
            attr_bool(&mut dialect_attrs, "deterministic", deterministic);
            let routine = RoutineMetadata {
                name: ObjectName {
                    catalog: None,
                    schema,
                    name,
                },
                kind,
                language: external_language.or(routine_body),
                arguments: None,
                arg_types: Vec::new(),
                return_type,
                returns_set: false,
                volatility: None,
                deterministic,
                strict: None,
                security_definer,
                definition,
                comment,
                dialect_attrs,
            };
            if let Some(index) = find_routine_index(
                snapshot,
                routine.name.schema.as_deref(),
                &routine.name.name,
                specific.as_deref(),
            ) {
                snapshot.routines[index] = routine;
            } else {
                snapshot.routines.push(routine);
            }
        }
    }
}

fn decode_routine_parameters(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::RoutineParameters) {
        for row in 0..rs.rows.len() {
            let schema = nonempty_any(
                rs,
                row,
                &["schema_name", "specific_schema", "routine_schema"],
            );
            let specific = nonempty_any(rs, row, &["specific_name"]);
            let routine_name = nonempty_any(rs, row, &["routine_name", "name"])
                .or_else(|| specific.clone());
            let Some(routine_name) = routine_name else {
                continue;
            };
            let routine_type = nonempty_any(rs, row, &["routine_type"]).unwrap_or_default();
            let ordinal = u64_any(rs, row, &["ordinal_position", "ordinal"]).unwrap_or(0);
            let mode = nonempty_any(rs, row, &["parameter_mode", "mode"]);
            let param_name = nonempty_any(rs, row, &["parameter_name", "name"]);
            let data_type = nonempty_any(rs, row, &["data_type"]);
            let dtd = nonempty_any(rs, row, &["dtd_identifier"]);
            let type_name = dtd.clone().or_else(|| data_type.clone()).unwrap_or_default();

            let index = if let Some(index) = find_routine_index(
                snapshot,
                schema.as_deref(),
                &routine_name,
                specific.as_deref(),
            ) {
                index
            } else {
                let mut dialect_attrs = BTreeMap::new();
                attr_text(&mut dialect_attrs, "specific_name", specific.clone());
                attr_text(
                    &mut dialect_attrs,
                    "routine_type",
                    (!routine_type.is_empty()).then(|| routine_type.clone()),
                );
                let index = snapshot.routines.len();
                snapshot.routines.push(RoutineMetadata {
                    name: ObjectName {
                        catalog: None,
                        schema: schema.clone(),
                        name: routine_name.clone(),
                    },
                    kind: routine_kind(&routine_type),
                    dialect_attrs,
                    ..Default::default()
                });
                index
            };

            if ordinal == 0 {
                // ORDINAL_POSITION = 0 is the function return value row, not
                // an argument.
                if !type_name.is_empty() {
                    let routine = &mut snapshot.routines[index];
                    if routine.return_type.is_none() {
                        routine.return_type = Some(type_name.clone());
                    }
                    insert_dialect_attr(
                        &mut routine.dialect_attrs,
                        "mysql",
                        "return_dtd_identifier",
                        MetaValue::Text(type_name.clone()),
                    );
                }
                continue;
            }

            let mut param_map = BTreeMap::new();
            param_map.insert("ordinal".into(), meta_int(ordinal));
            if let Some(mode) = &mode {
                param_map.insert("mode".into(), MetaValue::Text(mode.clone()));
            }
            if let Some(name) = &param_name {
                param_map.insert("name".into(), MetaValue::Text(name.clone()));
            }
            if let Some(value) = &data_type {
                param_map.insert("data_type".into(), MetaValue::Text(value.clone()));
            }
            if let Some(value) = &dtd {
                param_map.insert("dtd_identifier".into(), MetaValue::Text(value.clone()));
            }
            if let Some(value) = nonempty_any(rs, row, &["charset_name"]) {
                param_map.insert("charset_name".into(), MetaValue::Text(value));
            }
            if let Some(value) = nonempty_any(rs, row, &["collation_name"]) {
                param_map.insert("collation_name".into(), MetaValue::Text(value));
            }
            if let Some(value) = u64_any(rs, row, &["numeric_precision"]) {
                param_map.insert("numeric_precision".into(), meta_int(value));
            }
            if let Some(value) = i64_any(rs, row, &["numeric_scale"]) {
                param_map.insert("numeric_scale".into(), MetaValue::Int(value));
            }
            if let Some(value) = u64_any(rs, row, &["datetime_precision"]) {
                param_map.insert("datetime_precision".into(), meta_int(value));
            }
            if let Some(value) = u64_any(rs, row, &["character_max_length"]) {
                param_map.insert("character_max_length".into(), meta_int(value));
            }

            let routine = &mut snapshot.routines[index];
            if !type_name.is_empty() {
                routine.arg_types.push(type_name.clone());
            }
            if let Some(mode) = mode.as_deref() {
                if let Some(name) = param_name.as_deref() {
                    let spec = if type_name.is_empty() {
                        format!("{mode} {name}")
                    } else {
                        format!("{mode} {name} {type_name}")
                    };
                    match &mut routine.arguments {
                        Some(arguments) if !arguments.is_empty() => {
                            arguments.push_str(", ");
                            arguments.push_str(&spec);
                        }
                        Some(arguments) => *arguments = spec,
                        None => routine.arguments = Some(spec),
                    }
                }
            }
            let parameters = routine
                .dialect_attrs
                .entry("mysql.parameters".to_string())
                .or_insert_with(|| MetaValue::List(Vec::new()));
            if let MetaValue::List(list) = parameters {
                list.push(MetaValue::Map(param_map));
            }
        }
    }
}

fn partition_is_default(bound: Option<&str>, partition_name: &str) -> bool {
    if partition_name.eq_ignore_ascii_case("default") {
        return true;
    }
    bound
        .map(|value| value.to_ascii_uppercase().contains("MAXVALUE"))
        .unwrap_or(false)
}

fn partition_attrs_from_row(
    rs: &MetadataResultSet,
    row: usize,
    attrs: &mut BTreeMap<String, MetaValue>,
    is_subpartition: bool,
) {
    attr_text(
        attrs,
        "partition_method",
        nonempty_any(rs, row, &["partition_method"]),
    );
    attr_text(
        attrs,
        "partition_expression",
        nonempty_any(rs, row, &["partition_expression"]),
    );
    attr_text(
        attrs,
        "partition_description",
        nonempty_any(rs, row, &["partition_description"]),
    );
    attr_u64(
        attrs,
        "partition_ordinal_position",
        u64_any(rs, row, &["partition_ordinal_position"]),
    );
    attr_text(
        attrs,
        "subpartition_method",
        nonempty_any(rs, row, &["subpartition_method"]),
    );
    attr_text(
        attrs,
        "subpartition_expression",
        nonempty_any(rs, row, &["subpartition_expression"]),
    );
    attr_u64(
        attrs,
        "subpartition_ordinal_position",
        u64_any(rs, row, &["subpartition_ordinal_position"]),
    );
    attr_text(
        attrs,
        "subpartition_name",
        nonempty_any(rs, row, &["subpartition_name"]),
    );
    attr_text(
        attrs,
        "table_schema",
        nonempty_any(rs, row, &["schema_name", "table_schema"]),
    );
    attr_text(
        attrs,
        "table_name",
        nonempty_any(rs, row, &["table_name", "relation_name"]),
    );
    attr_u64(attrs, "table_rows", u64_any(rs, row, &["table_rows"]));
    attr_u64(
        attrs,
        "avg_row_length",
        u64_any(rs, row, &["avg_row_length"]),
    );
    attr_u64(attrs, "data_length", u64_any(rs, row, &["data_length"]));
    attr_u64(
        attrs,
        "max_data_length",
        u64_any(rs, row, &["max_data_length"]),
    );
    attr_u64(attrs, "index_length", u64_any(rs, row, &["index_length"]));
    attr_u64(attrs, "data_free", u64_any(rs, row, &["data_free"]));
    attr_text(attrs, "create_time", nonempty_any(rs, row, &["create_time"]));
    attr_text(attrs, "update_time", nonempty_any(rs, row, &["update_time"]));
    attr_text(attrs, "check_time", nonempty_any(rs, row, &["check_time"]));
    attr_u64(attrs, "checksum", u64_any(rs, row, &["checksum"]));
    attr_text(
        attrs,
        "partition_comment",
        nonempty_any(rs, row, &["partition_comment"]),
    );
    attr_text(attrs, "nodegroup", nonempty_any(rs, row, &["nodegroup"]));
    attr_text(
        attrs,
        "tablespace_name",
        nonempty_any(rs, row, &["tablespace_name"]),
    );
    attr_bool(attrs, "is_subpartition", Some(is_subpartition));
}

fn decode_partitions(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    let mut seen_partitions: Vec<(Option<String>, String, String)> = Vec::new();
    let mut seen_subpartitions: Vec<(Option<String>, String, String, String)> = Vec::new();
    for rs in super::results_of(results, MetadataQueryKind::Partitions) {
        for row in 0..rs.rows.len() {
            let Some(table) = nonempty_any(rs, row, &["table_name", "relation_name"]) else {
                continue;
            };
            let schema = nonempty_any(rs, row, &["schema_name", "table_schema"]);
            let partition_name = nonempty_any(rs, row, &["partition_name"]);
            let subpartition_name = nonempty_any(rs, row, &["subpartition_name"]);
            if partition_name.is_none() && subpartition_name.is_none() {
                continue;
            }
            let Some(partition_name) = partition_name else {
                continue;
            };
            let parent_key = (
                schema.clone(),
                table.to_ascii_lowercase(),
                partition_name.to_ascii_lowercase(),
            );
            let already = seen_partitions.iter().any(|existing| {
                existing.0.as_deref().map(str::to_ascii_lowercase)
                    == parent_key.0.as_deref().map(str::to_ascii_lowercase)
                    && existing.1 == parent_key.1
                    && existing.2 == parent_key.2
            });
            if !already {
                seen_partitions.push(parent_key);
                let strategy = nonempty_any(rs, row, &["partition_method"]);
                let expression = nonempty_any(rs, row, &["partition_expression"]);
                let bound = nonempty_any(rs, row, &["partition_description"]);
                let position = u64_any(rs, row, &["partition_ordinal_position"])
                    .map(|value| value.min(u32::MAX as u64) as u32);
                let tablespace = nonempty_any(rs, row, &["tablespace_name"]);
                let is_default = partition_is_default(bound.as_deref(), &partition_name);
                let mut attrs = BTreeMap::new();
                partition_attrs_from_row(rs, row, &mut attrs, false);
                attr_bool(&mut attrs, "is_default", Some(is_default));
                attr_text(
                    &mut attrs,
                    "partition_name",
                    Some(partition_name.clone()),
                );
                snapshot.partitions.push(PartitionMetadata {
                    parent: ObjectName {
                        catalog: None,
                        schema: schema.clone(),
                        name: table.clone(),
                    },
                    child: ObjectName {
                        catalog: None,
                        schema: schema.clone(),
                        name: partition_name.clone(),
                    },
                    strategy,
                    expression,
                    bound,
                    is_default,
                    position,
                    tablespace,
                    dialect_attrs: attrs,
                });
            }

            if let Some(subpartition_name) = subpartition_name {
                let sub_key = (
                    schema.clone(),
                    table.to_ascii_lowercase(),
                    partition_name.to_ascii_lowercase(),
                    subpartition_name.to_ascii_lowercase(),
                );
                let already = seen_subpartitions.iter().any(|existing| {
                    existing.0.as_deref().map(str::to_ascii_lowercase)
                        == sub_key.0.as_deref().map(str::to_ascii_lowercase)
                        && existing.1 == sub_key.1
                        && existing.2 == sub_key.2
                        && existing.3 == sub_key.3
                });
                if already {
                    continue;
                }
                seen_subpartitions.push(sub_key);
                let strategy = nonempty_any(rs, row, &["subpartition_method"])
                    .or_else(|| nonempty_any(rs, row, &["partition_method"]));
                let expression = nonempty_any(rs, row, &["subpartition_expression"])
                    .or_else(|| nonempty_any(rs, row, &["partition_expression"]));
                let bound = nonempty_any(rs, row, &["partition_description"]);
                let position = u64_any(rs, row, &["subpartition_ordinal_position"])
                    .or_else(|| u64_any(rs, row, &["partition_ordinal_position"]))
                    .map(|value| value.min(u32::MAX as u64) as u32);
                let tablespace = nonempty_any(rs, row, &["tablespace_name"]);
                let is_default = partition_is_default(bound.as_deref(), &subpartition_name);
                let mut attrs = BTreeMap::new();
                partition_attrs_from_row(rs, row, &mut attrs, true);
                attr_bool(&mut attrs, "is_default", Some(is_default));
                attr_text(
                    &mut attrs,
                    "partition_name",
                    Some(partition_name.clone()),
                );
                snapshot.partitions.push(PartitionMetadata {
                    parent: ObjectName {
                        catalog: None,
                        schema: schema.clone(),
                        name: partition_name,
                    },
                    child: ObjectName {
                        catalog: None,
                        schema,
                        name: subpartition_name,
                    },
                    strategy,
                    expression,
                    bound,
                    is_default,
                    position,
                    tablespace,
                    dialect_attrs: attrs,
                });
            }
        }
    }
}

fn decode_extended_statistics(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::ExtendedStatistics) {
        for row in 0..rs.rows.len() {
            let Some(table) = nonempty_any(rs, row, &["table_name", "relation_name"]) else {
                continue;
            };
            let Some(column) = nonempty_any(rs, row, &["column_name", "name"]) else {
                continue;
            };
            let schema = nonempty_any(rs, row, &["schema_name", "table_schema"]);
            let histogram = nonempty_any(rs, row, &["histogram_json", "histogram"]);
            let mut attrs = BTreeMap::new();
            attr_text(&mut attrs, "schema_name", schema.clone());
            attr_text(&mut attrs, "table_name", Some(table.clone()));
            attr_text(&mut attrs, "column_name", Some(column.clone()));
            attr_text(&mut attrs, "histogram_json", histogram.clone());
            snapshot.extended_statistics.push(ExtendedStatisticsMetadata {
                name: column.clone(),
                relation: ObjectName {
                    catalog: None,
                    schema,
                    name: table,
                },
                kinds: vec!["histogram".to_string()],
                expressions: vec![column],
                definition: histogram,
                comment: None,
                dialect_attrs: attrs,
            });
        }
    }
}

fn upsert_tablespace(snapshot: &mut MetadataSnapshot, tablespace: TablespaceMetadata) {
    if let Some(existing) = snapshot
        .tablespaces
        .iter_mut()
        .find(|existing| existing.name.eq_ignore_ascii_case(&tablespace.name))
    {
        if tablespace.owner.is_some() {
            existing.owner = tablespace.owner;
        }
        if tablespace.location.is_some() {
            existing.location = tablespace.location;
        }
        if tablespace.size_bytes.is_some() {
            existing.size_bytes = tablespace.size_bytes;
        }
        if tablespace.comment.is_some() {
            existing.comment = tablespace.comment;
        }
        for (key, value) in tablespace.dialect_attrs {
            existing.dialect_attrs.insert(key, value);
        }
    } else {
        snapshot.tablespaces.push(tablespace);
    }
}

fn decode_tablespaces(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Tablespaces) {
        for row in 0..rs.rows.len() {
            let Some(name) = nonempty_any(rs, row, &["tablespace_name", "name"]) else {
                continue;
            };
            let source_raw = nonempty_any(rs, row, &["tablespace_source"]);
            let is_innodb = source_raw
                .as_deref()
                .map(|value| value.eq_ignore_ascii_case("innodb_tablespaces"))
                .unwrap_or_else(|| {
                    rs.column_index("space_id").is_some()
                        || rs.column_index("space_type").is_some()
                });
            let mut attrs = BTreeMap::new();
            attr_text(&mut attrs, "tablespace_name", Some(name.clone()));
            if let Some(source) = source_raw {
                attr_text(&mut attrs, "tablespace_source", Some(source));
            } else if is_innodb {
                attr_text(
                    &mut attrs,
                    "tablespace_source",
                    Some("innodb_tablespaces".to_string()),
                );
            } else {
                attr_text(
                    &mut attrs,
                    "tablespace_source",
                    Some("tablespaces".to_string()),
                );
            }
            let size_bytes;
            let comment;
            if is_innodb {
                comment = None;
                let file_size = u64_any(rs, row, &["file_size"]);
                let allocated_size = u64_any(rs, row, &["allocated_size"]);
                size_bytes = file_size.or(allocated_size);
                attr_u64(&mut attrs, "space_id", u64_any(rs, row, &["space_id"]));
                attr_u64(&mut attrs, "flag", u64_any(rs, row, &["flag"]));
                attr_text(&mut attrs, "row_format", nonempty_any(rs, row, &["row_format"]));
                attr_u64(&mut attrs, "page_size", u64_any(rs, row, &["page_size"]));
                attr_u64(
                    &mut attrs,
                    "zip_page_size",
                    u64_any(rs, row, &["zip_page_size"]),
                );
                attr_text(&mut attrs, "space_type", nonempty_any(rs, row, &["space_type"]));
                attr_u64(
                    &mut attrs,
                    "fs_block_size",
                    u64_any(rs, row, &["fs_block_size"]),
                );
                attr_u64(&mut attrs, "file_size", file_size);
                attr_u64(&mut attrs, "allocated_size", allocated_size);
                attr_text(
                    &mut attrs,
                    "encryption",
                    nonempty_any(rs, row, &["encryption"]),
                );
            } else {
                let initial_size = u64_any(rs, row, &["initial_size"]);
                let maximum_size = u64_any(rs, row, &["maximum_size"]);
                size_bytes = initial_size.or(maximum_size);
                comment = nonempty_any(rs, row, &["tablespace_comment", "comment"]);
                attr_text(&mut attrs, "engine", nonempty_any(rs, row, &["engine"]));
                attr_text(
                    &mut attrs,
                    "tablespace_type",
                    nonempty_any(rs, row, &["tablespace_type"]),
                );
                attr_text(
                    &mut attrs,
                    "logfile_group_name",
                    nonempty_any(rs, row, &["logfile_group_name"]),
                );
                attr_u64(
                    &mut attrs,
                    "extent_size",
                    u64_any(rs, row, &["extent_size"]),
                );
                attr_u64(&mut attrs, "initial_size", initial_size);
                attr_u64(
                    &mut attrs,
                    "autoextend_size",
                    u64_any(rs, row, &["autoextend_size"]),
                );
                attr_u64(&mut attrs, "maximum_size", maximum_size);
                attr_u64(
                    &mut attrs,
                    "nodegroup_id",
                    u64_any(rs, row, &["nodegroup_id"]),
                );
                attr_text(
                    &mut attrs,
                    "tablespace_comment",
                    comment.clone(),
                );
            }
            upsert_tablespace(
                snapshot,
                TablespaceMetadata {
                    name,
                    owner: None,
                    location: None,
                    size_bytes,
                    comment,
                    dialect_attrs: attrs,
                },
            );
        }
    }
}

fn decode_privileges(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Privileges) {
        for row in 0..rs.rows.len() {
            let grantee = nonempty_any(rs, row, &["grantee", "user"]);
            let privilege = nonempty_any(rs, row, &["privilege_type", "privilege"])
                .unwrap_or_default();
            if grantee.is_none() && privilege.is_empty() {
                continue;
            }
            let table_catalog =
                nonempty_any(rs, row, &["table_catalog", "catalog_name"]);
            let table_schema =
                nonempty_any(rs, row, &["table_schema", "schema_name"]);
            let table_name =
                nonempty_any(rs, row, &["table_name", "relation_name"]);
            let column_name = nonempty_any(rs, row, &["column_name"]);
            let level_raw = nonempty_any(rs, row, &["privilege_level", "level"])
                .map(|value| value.to_ascii_lowercase())
                .unwrap_or_else(|| {
                    if column_name.is_some() {
                        "column".to_string()
                    } else if table_name.is_some() {
                        "table".to_string()
                    } else if table_schema.is_some() {
                        "schema".to_string()
                    } else {
                        "user".to_string()
                    }
                });
            let object_kind = match level_raw.as_str() {
                "global" | "user" => "user",
                "database" | "schema" => "schema",
                "table" => "table",
                "column" => "column",
                other => other,
            };
            let object = match object_kind {
                "user" => ObjectName {
                    catalog: table_catalog.clone(),
                    schema: None,
                    name: "*".to_string(),
                },
                "schema" => ObjectName {
                    catalog: table_catalog.clone(),
                    schema: table_schema.clone(),
                    name: "*".to_string(),
                },
                _ => ObjectName {
                    catalog: table_catalog.clone(),
                    schema: table_schema.clone(),
                    name: table_name.clone().unwrap_or_default(),
                },
            };
            let grantor = nonempty_any(rs, row, &["grantor"]);
            let grantable = boolish_any(rs, row, &["is_grantable", "grantable"])
                .or_else(|| parse_bool_text(nonempty_any(rs, row, &["is_grantable"]).as_deref()));
            let mut attrs = BTreeMap::new();
            attr_text(&mut attrs, "privilege_level", Some(object_kind.to_string()));
            attr_text(&mut attrs, "object_kind", Some(object_kind.to_string()));
            attr_text(&mut attrs, "grantee", grantee.clone());
            attr_text(&mut attrs, "grantor", grantor.clone());
            attr_text(&mut attrs, "table_catalog", table_catalog);
            attr_text(&mut attrs, "table_schema", table_schema);
            attr_text(&mut attrs, "table_name", table_name);
            attr_text(&mut attrs, "column_name", column_name);
            attr_text(
                &mut attrs,
                "privilege_type",
                (!privilege.is_empty()).then(|| privilege.clone()),
            );
            attr_bool(&mut attrs, "is_grantable", grantable);
            snapshot.privileges.push(PrivilegeMetadata {
                grantor,
                grantee,
                object,
                object_kind: Some(object_kind.to_string()),
                privilege,
                grantable,
                dialect_attrs: attrs,
            });
        }
    }
}

fn push_catalog_object(snapshot: &mut MetadataSnapshot, object: CatalogObjectMetadata) {
    snapshot.catalog_objects.push(object);
}

fn push_dialect_wide_object(snapshot: &mut MetadataSnapshot, object: CatalogObjectMetadata) {
    if !snapshot.dialect_attributes.contains(&object) {
        snapshot.dialect_attributes.push(object.clone());
    }
    snapshot.catalog_objects.push(object);
}

fn decode_collations(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Collations) {
        for row in 0..rs.rows.len() {
            let kind_raw = nonempty_any(rs, row, &["object_kind", "kind"]);
            let collation_name = nonempty_any(rs, row, &["collation_name"]);
            let charset_name =
                nonempty_any(rs, row, &["charset_name", "character_set_name"]);
            let is_charset = kind_raw
                .as_deref()
                .map(|kind| {
                    kind.eq_ignore_ascii_case("charset")
                        || kind.eq_ignore_ascii_case("character_set")
                })
                .unwrap_or_else(|| collation_name.is_none() && charset_name.is_some());
            if is_charset {
                let Some(name) = charset_name.clone() else {
                    continue;
                };
                let description = nonempty_any(rs, row, &["description"]);
                let mut obj = CatalogObjectMetadata {
                    namespace: "mysql".to_string(),
                    kind: "charset".to_string(),
                    name: ObjectName::simple(name.clone()),
                    parent: None,
                    definition: description.clone(),
                    attributes: BTreeMap::new(),
                };
                obj_text(&mut obj, "character_set_name", Some(name));
                obj_text(
                    &mut obj,
                    "default_collation",
                    nonempty_any(rs, row, &["default_collation"]),
                );
                obj_text(&mut obj, "description", description);
                obj_u64(&mut obj, "maxlen", u64_any(rs, row, &["maxlen"]));
                push_dialect_wide_object(snapshot, obj);
            } else if let Some(name) = collation_name {
                let mut obj = CatalogObjectMetadata {
                    namespace: "mysql".to_string(),
                    kind: "collation".to_string(),
                    name: ObjectName::simple(name.clone()),
                    parent: charset_name.clone().map(ObjectName::simple),
                    definition: None,
                    attributes: BTreeMap::new(),
                };
                obj_text(&mut obj, "collation_name", Some(name));
                obj_text(&mut obj, "character_set_name", charset_name);
                obj_u64(
                    &mut obj,
                    "collation_id",
                    u64_any(rs, row, &["collation_id", "id"]),
                );
                let is_default_raw = nonempty_any(rs, row, &["is_default"]);
                let is_default = boolish_any(rs, row, &["is_default"])
                    .or_else(|| parse_bool_text(is_default_raw.as_deref()));
                obj_bool(&mut obj, "is_default", is_default);
                let compiled_raw = nonempty_any(rs, row, &["is_compiled"]);
                let is_compiled = boolish_any(rs, row, &["is_compiled"])
                    .or_else(|| parse_bool_text(compiled_raw.as_deref()));
                obj_bool(&mut obj, "is_compiled", is_compiled);
                obj_u64(&mut obj, "sortlen", u64_any(rs, row, &["sortlen"]));
                obj_text(
                    &mut obj,
                    "pad_attribute",
                    nonempty_any(rs, row, &["pad_attribute"]),
                );
                push_dialect_wide_object(snapshot, obj);
            }
        }
    }
}

fn infer_catalog_object_kind(rs: &MetadataResultSet) -> String {
    let has = |name: &str| rs.column_index(name).is_some();
    if has("event_name") || has("event_definition") {
        "event".to_string()
    } else if has("support") && has("engine") {
        "engine".to_string()
    } else if has("file_id") || has("file_name") {
        "tablespace_file".to_string()
    } else if has("srs_name") || has("srs_id") {
        "spatial_reference_system".to_string()
    } else if has("plugin_name") {
        "plugin".to_string()
    } else if has("constraint_name") && has("ordinal_position") && has("column_name") {
        "key_column_usage".to_string()
    } else if has("word") && has("reserved") {
        "keyword".to_string()
    } else {
        "object".to_string()
    }
}

fn decode_event_object(
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) -> Option<CatalogObjectMetadata> {
    let event_name = nonempty_any(rs, row, &["event_name", "object_name", "name"])?;
    let schema = nonempty_any(rs, row, &["schema_name", "event_schema"]);
    let definition = nonempty_any(rs, row, &["event_definition", "definition"]);
    let mut obj = CatalogObjectMetadata {
        namespace: "mysql".to_string(),
        kind: kind.to_string(),
        name: ObjectName {
            catalog: None,
            schema: schema.clone(),
            name: event_name.clone(),
        },
        parent: schema.clone().map(ObjectName::simple),
        definition: definition.clone(),
        attributes: BTreeMap::new(),
    };
    obj_text(&mut obj, "event_schema", schema);
    obj_text(&mut obj, "event_name", Some(event_name));
    obj_text(&mut obj, "definer", nonempty_any(rs, row, &["definer"]));
    obj_text(
        &mut obj,
        "time_zone",
        nonempty_any(rs, row, &["time_zone"]),
    );
    obj_text(&mut obj, "event_body", nonempty_any(rs, row, &["event_body"]));
    obj_text(
        &mut obj,
        "event_definition",
        definition,
    );
    obj_text(
        &mut obj,
        "event_type",
        nonempty_any(rs, row, &["event_type"]),
    );
    let execute_at = nonempty_any(rs, row, &["execute_at"]);
    let interval_value = nonempty_any(rs, row, &["interval_value"]);
    let interval_field = nonempty_any(rs, row, &["interval_field"]);
    let starts = nonempty_any(rs, row, &["starts"]);
    let ends = nonempty_any(rs, row, &["ends"]);
    obj_text(&mut obj, "execute_at", execute_at.clone());
    obj_text(&mut obj, "interval_value", interval_value.clone());
    obj_text(&mut obj, "interval_field", interval_field.clone());
    obj_text(&mut obj, "starts", starts.clone());
    obj_text(&mut obj, "ends", ends.clone());
    let schedule = if let Some(execute_at) = &execute_at {
        Some(format!("AT {execute_at}"))
    } else if let (Some(value), Some(field)) = (&interval_value, &interval_field) {
        Some(format!("EVERY {value} {field}"))
    } else if starts.is_some() || ends.is_some() {
        Some(format!(
            "STARTS {} ENDS {}",
            starts.unwrap_or_default(),
            ends.unwrap_or_default()
        ))
    } else {
        None
    };
    obj_text(&mut obj, "schedule", schedule);
    obj_text(&mut obj, "sql_mode", nonempty_any(rs, row, &["sql_mode"]));
    obj_text(&mut obj, "status", nonempty_any(rs, row, &["status"]));
    obj_text(
        &mut obj,
        "on_completion",
        nonempty_any(rs, row, &["on_completion"]),
    );
    obj_text(&mut obj, "created", nonempty_any(rs, row, &["created"]));
    obj_text(
        &mut obj,
        "last_altered",
        nonempty_any(rs, row, &["last_altered"]),
    );
    obj_text(
        &mut obj,
        "last_executed",
        nonempty_any(rs, row, &["last_executed"]),
    );
    obj_text(
        &mut obj,
        "event_comment",
        nonempty_any(rs, row, &["event_comment", "comment"]),
    );
    obj_u64(&mut obj, "originator", u64_any(rs, row, &["originator"]));
    obj_text(
        &mut obj,
        "character_set_client",
        nonempty_any(rs, row, &["character_set_client"]),
    );
    obj_text(
        &mut obj,
        "collation_connection",
        nonempty_any(rs, row, &["collation_connection"]),
    );
    obj_text(
        &mut obj,
        "database_collation",
        nonempty_any(rs, row, &["database_collation"]),
    );
    Some(obj)
}

fn decode_tablespace_file_object(
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) -> Option<CatalogObjectMetadata> {
    let file_name = nonempty_any(rs, row, &["file_name", "object_name", "name"])?;
    let tablespace_name = nonempty_any(rs, row, &["tablespace_name"]);
    let mut obj = CatalogObjectMetadata {
        namespace: "mysql".to_string(),
        kind: kind.to_string(),
        name: ObjectName {
            catalog: None,
            schema: tablespace_name.clone(),
            name: file_name.clone(),
        },
        parent: tablespace_name.clone().map(ObjectName::simple),
        definition: None,
        attributes: BTreeMap::new(),
    };
    obj_u64(&mut obj, "file_id", u64_any(rs, row, &["file_id"]));
    obj_text(&mut obj, "file_name", Some(file_name));
    obj_text(&mut obj, "file_type", nonempty_any(rs, row, &["file_type"]));
    obj_text(
        &mut obj,
        "tablespace_name",
        tablespace_name,
    );
    obj_text(
        &mut obj,
        "table_catalog",
        nonempty_any(rs, row, &["table_catalog", "catalog_name"]),
    );
    obj_text(
        &mut obj,
        "table_schema",
        nonempty_any(rs, row, &["table_schema", "schema_name"]),
    );
    obj_text(
        &mut obj,
        "table_name",
        nonempty_any(rs, row, &["table_name", "relation_name"]),
    );
    obj_text(&mut obj, "engine", nonempty_any(rs, row, &["engine"]));
    obj_u64(
        &mut obj,
        "extent_size",
        u64_any(rs, row, &["extent_size"]),
    );
    obj_u64(
        &mut obj,
        "initial_size",
        u64_any(rs, row, &["initial_size"]),
    );
    obj_u64(
        &mut obj,
        "total_extents",
        u64_any(rs, row, &["total_extents"]),
    );
    obj_u64(
        &mut obj,
        "free_extents",
        u64_any(rs, row, &["free_extents"]),
    );
    obj_u64(
        &mut obj,
        "maximum_size",
        u64_any(rs, row, &["maximum_size"]),
    );
    obj_u64(
        &mut obj,
        "autoextend_size",
        u64_any(rs, row, &["autoextend_size"]),
    );
    obj_text(
        &mut obj,
        "creation_time",
        nonempty_any(rs, row, &["creation_time"]),
    );
    obj_text(
        &mut obj,
        "last_update_time",
        nonempty_any(rs, row, &["last_update_time"]),
    );
    obj_u64(&mut obj, "version", u64_any(rs, row, &["version"]));
    obj_text(
        &mut obj,
        "row_format",
        nonempty_any(rs, row, &["row_format"]),
    );
    obj_u64(&mut obj, "table_rows", u64_any(rs, row, &["table_rows"]));
    obj_u64(
        &mut obj,
        "avg_row_length",
        u64_any(rs, row, &["avg_row_length"]),
    );
    obj_u64(&mut obj, "data_length", u64_any(rs, row, &["data_length"]));
    obj_u64(
        &mut obj,
        "max_data_length",
        u64_any(rs, row, &["max_data_length"]),
    );
    obj_u64(
        &mut obj,
        "index_length",
        u64_any(rs, row, &["index_length"]),
    );
    obj_u64(&mut obj, "data_free", u64_any(rs, row, &["data_free"]));
    obj_text(&mut obj, "create_time", nonempty_any(rs, row, &["create_time"]));
    obj_text(&mut obj, "update_time", nonempty_any(rs, row, &["update_time"]));
    obj_text(&mut obj, "check_time", nonempty_any(rs, row, &["check_time"]));
    obj_u64(&mut obj, "checksum", u64_any(rs, row, &["checksum"]));
    obj_text(&mut obj, "status", nonempty_any(rs, row, &["status"]));
    obj_text(&mut obj, "extra", nonempty_any(rs, row, &["extra"]));
    Some(obj)
}

fn decode_key_column_usage_object(
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) -> Option<CatalogObjectMetadata> {
    let table_schema = nonempty_any(rs, row, &["table_schema", "schema_name"]);
    let table_name = nonempty_any(rs, row, &["table_name", "relation_name"]);
    let column_name = nonempty_any(rs, row, &["column_name"]);
    let constraint_schema = nonempty_any(rs, row, &["constraint_schema"]);
    let constraint_name = nonempty_any(rs, row, &["constraint_name"]);
    let name = match (table_schema.clone(), table_name.clone()) {
        (schema, Some(table)) => ObjectName {
            catalog: None,
            schema,
            name: table,
        },
        (Some(schema), None) => ObjectName {
            catalog: None,
            schema: Some(schema),
            name: column_name.clone().unwrap_or_else(|| "*".to_string()),
        },
        (None, None) => ObjectName::simple(
            constraint_name.clone().unwrap_or_else(|| "key_column_usage".to_string()),
        ),
    };
    let parent = constraint_name
        .clone()
        .map(|constraint| ObjectName {
            catalog: None,
            schema: constraint_schema.clone(),
            name: constraint,
        });
    let mut obj = CatalogObjectMetadata {
        namespace: "mysql".to_string(),
        kind: kind.to_string(),
        name,
        parent,
        definition: None,
        attributes: BTreeMap::new(),
    };
    obj_text(&mut obj, "constraint_schema", constraint_schema);
    obj_text(&mut obj, "constraint_name", constraint_name);
    obj_text(&mut obj, "table_schema", table_schema);
    obj_text(&mut obj, "table_name", table_name);
    obj_text(&mut obj, "column_name", column_name);
    obj_u64(
        &mut obj,
        "ordinal_position",
        u64_any(rs, row, &["ordinal_position", "ordinal"]),
    );
    obj_u64(
        &mut obj,
        "position_in_unique_constraint",
        u64_any(rs, row, &["position_in_unique_constraint"]),
    );
    obj_text(
        &mut obj,
        "ref_schema_name",
        nonempty_any(rs, row, &["ref_schema_name", "referenced_table_schema"]),
    );
    obj_text(
        &mut obj,
        "ref_table_name",
        nonempty_any(rs, row, &["ref_table_name", "referenced_table_name"]),
    );
    obj_text(
        &mut obj,
        "ref_column_name",
        nonempty_any(rs, row, &["ref_column_name", "referenced_column_name"]),
    );
    Some(obj)
}

fn decode_generic_catalog_object(
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) -> Option<CatalogObjectMetadata> {
    let schema = nonempty_any(rs, row, &["schema_name", "table_schema", "event_schema"]);
    let name = nonempty_any(
        rs,
        row,
        &[
            "object_name",
            "name",
            "event_name",
            "routine_name",
            "role_name",
            "srs_name",
            "plugin_name",
            "engine",
            "collation_name",
            "charset_name",
            "file_name",
            "user_name",
            "word",
            "grantee",
            "table_name",
        ],
    )?;
    let mut obj = CatalogObjectMetadata {
        namespace: "mysql".to_string(),
        kind: kind.to_string(),
        name: ObjectName {
            catalog: None,
            schema: schema.clone(),
            name,
        },
        parent: schema.map(ObjectName::simple),
        definition: nonempty_any(rs, row, &["definition", "event_definition", "description"]),
        attributes: BTreeMap::new(),
    };
    if let Some(row_values) = rs.rows.get(row) {
        for (index, column) in rs.columns.iter().enumerate() {
            let Some(value) = row_values.get(index).and_then(|value| value.as_deref()) else {
                continue;
            };
            let trimmed = value.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = column.to_ascii_lowercase();
            if key == "object_kind" {
                continue;
            }
            if let Ok(number) = trimmed.parse::<i64>() {
                obj.insert_attr(&key, MetaValue::Int(number));
            } else if let Some(flag) = parse_bool_text(Some(trimmed)) {
                if matches!(
                    key.as_str(),
                    "is_grantable"
                        | "is_default"
                        | "transactions"
                        | "xa"
                        | "savepoints"
                        | "reserved"
                ) {
                    obj.insert_attr(&key, MetaValue::Bool(flag));
                } else {
                    obj.insert_attr(&key, MetaValue::Text(trimmed.to_string()));
                }
            } else {
                obj.insert_attr(&key, MetaValue::Text(trimmed.to_string()));
            }
        }
    }
    Some(obj)
}

fn decode_catalog_objects(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::CatalogObjects) {
        for row in 0..rs.rows.len() {
            let kind_raw = nonempty_any(rs, row, &["object_kind", "kind"]);
            let kind = kind_raw
                .map(|value| value.to_ascii_lowercase())
                .unwrap_or_else(|| infer_catalog_object_kind(rs));
            let object = match kind.as_str() {
                "event" => decode_event_object(rs, row, &kind),
                "engine" => {
                    let Some(engine) = nonempty_any(rs, row, &["object_name", "engine", "name"])
                    else {
                        continue;
                    };
                    let mut obj = CatalogObjectMetadata {
                        namespace: "mysql".to_string(),
                        kind: kind.clone(),
                        name: ObjectName::simple(engine.clone()),
                        parent: None,
                        definition: None,
                        attributes: BTreeMap::new(),
                    };
                    obj_text(&mut obj, "engine", Some(engine));
                    obj_text(&mut obj, "support", nonempty_any(rs, row, &["support"]));
                    obj_flag_text(
                        &mut obj,
                        "transactions",
                        nonempty_any(rs, row, &["transactions"]),
                    );
                    obj_flag_text(&mut obj, "xa", nonempty_any(rs, row, &["xa"]));
                    obj_flag_text(
                        &mut obj,
                        "savepoints",
                        nonempty_any(rs, row, &["savepoints"]),
                    );
                    obj_text(&mut obj, "comment", nonempty_any(rs, row, &["comment"]));
                    Some(obj)
                }
                "tablespace_file" | "file" => {
                    decode_tablespace_file_object(rs, row, &kind)
                }
                "key_column_usage" => {
                    decode_key_column_usage_object(rs, row, &kind)
                }
                "spatial_reference_system" | "srs" => {
                    let Some(name) =
                        nonempty_any(rs, row, &["srs_name", "object_name", "name"])
                    else {
                        continue;
                    };
                    let definition = nonempty_any(rs, row, &["definition"]);
                    let mut obj = CatalogObjectMetadata {
                        namespace: "mysql".to_string(),
                        kind: kind.clone(),
                        name: ObjectName::simple(name.clone()),
                        parent: None,
                        definition: definition.clone(),
                        attributes: BTreeMap::new(),
                    };
                    obj_text(&mut obj, "srs_name", Some(name));
                    obj_u64(&mut obj, "srs_id", u64_any(rs, row, &["srs_id"]));
                    obj_text(
                        &mut obj,
                        "organization",
                        nonempty_any(rs, row, &["organization"]),
                    );
                    obj_u64(
                        &mut obj,
                        "organization_coordsys_id",
                        u64_any(rs, row, &["organization_coordsys_id"]),
                    );
                    obj_text(&mut obj, "definition", definition);
                    obj_text(
                        &mut obj,
                        "description",
                        nonempty_any(rs, row, &["description"]),
                    );
                    Some(obj)
                }
                "keyword" => {
                    let Some(word) = nonempty_any(rs, row, &["word", "object_name", "name"])
                    else {
                        continue;
                    };
                    let mut obj = CatalogObjectMetadata {
                        namespace: "mysql".to_string(),
                        kind: kind.clone(),
                        name: ObjectName::simple(word.clone()),
                        parent: None,
                        definition: None,
                        attributes: BTreeMap::new(),
                    };
                    obj_text(&mut obj, "word", Some(word));
                    obj_flag_text(
                        &mut obj,
                        "reserved",
                        nonempty_any(rs, row, &["reserved"]),
                    );
                    Some(obj)
                }
                "plugin" => {
                    let Some(name) = nonempty_any(
                        rs,
                        row,
                        &["plugin_name", "object_name", "name"],
                    ) else {
                        continue;
                    };
                    let description = nonempty_any(
                        rs,
                        row,
                        &["plugin_description", "description"],
                    );
                    let mut obj = CatalogObjectMetadata {
                        namespace: "mysql".to_string(),
                        kind: kind.clone(),
                        name: ObjectName::simple(name.clone()),
                        parent: None,
                        definition: description.clone(),
                        attributes: BTreeMap::new(),
                    };
                    obj_text(&mut obj, "plugin_name", Some(name));
                    obj_text(
                        &mut obj,
                        "status",
                        nonempty_any(rs, row, &["status", "plugin_status"]),
                    );
                    obj_text(
                        &mut obj,
                        "plugin_type",
                        nonempty_any(rs, row, &["plugin_type"]),
                    );
                    obj_text(
                        &mut obj,
                        "plugin_library",
                        nonempty_any(rs, row, &["plugin_library"]),
                    );
                    obj_text(
                        &mut obj,
                        "plugin_library_version",
                        nonempty_any(rs, row, &["plugin_library_version"]),
                    );
                    obj_text(
                        &mut obj,
                        "author",
                        nonempty_any(rs, row, &["author", "plugin_author"]),
                    );
                    obj_text(&mut obj, "description", description);
                    obj_text(
                        &mut obj,
                        "license",
                        nonempty_any(rs, row, &["license", "plugin_license"]),
                    );
                    obj_text(
                        &mut obj,
                        "load_option",
                        nonempty_any(rs, row, &["load_option"]),
                    );
                    obj_text(
                        &mut obj,
                        "plugin_version",
                        nonempty_any(rs, row, &["plugin_version"]),
                    );
                    Some(obj)
                }
                _ => decode_generic_catalog_object(rs, row, &kind),
            };
            if let Some(object) = object {
                let dialect_wide = matches!(
                    object.kind.as_str(),
                    "engine"
                        | "keyword"
                        | "plugin"
                        | "spatial_reference_system"
                        | "applicable_role"
                        | "enabled_role"
                        | "user_attribute"
                );
                if dialect_wide {
                    push_dialect_wide_object(snapshot, object);
                } else {
                    push_catalog_object(snapshot, object);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Observability query plan
// ---------------------------------------------------------------------------

pub fn observability_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    let schema = request.schema;
    let relation = request.relation;

    // Server info ----------------------------------------------------------
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerInfo,
            "SELECT VERSION() AS version, CURRENT_USER() AS `current_user`, \
             USER() AS `session_user`, DATABASE() AS current_database, \
             CONNECTION_ID() AS connection_id, @@hostname AS hostname, \
             @@version_comment AS version_comment, \
             @@version_compile_os AS version_compile_os, \
             @@version_compile_machine AS version_compile_machine, \
             @@server_id AS server_id, @@port AS port, \
             @@character_set_server AS character_set_server, \
             @@collation_server AS collation_server, \
             @@sql_mode AS sql_mode, @@time_zone AS time_zone, \
             @@system_time_zone AS system_time_zone, \
             @@lower_case_table_names AS lower_case_table_names, \
             @@transaction_isolation AS transaction_isolation",
        )
        .optional(),
    );

    // Relation I/O observations -------------------------------------------
    let mut relation_obs = String::from(
        "SELECT io.OBJECT_SCHEMA AS schema_name, io.OBJECT_NAME AS relation_name, \
         t.TABLE_ROWS AS table_rows, t.DATA_LENGTH AS data_length, \
         t.INDEX_LENGTH AS index_length, t.AVG_ROW_LENGTH AS avg_row_length, \
         t.DATA_FREE AS data_free, t.ENGINE AS engine, \
         io.COUNT_STAR AS count_star, io.COUNT_READ AS count_read, \
         io.COUNT_WRITE AS count_write, io.COUNT_FETCH AS count_fetch, \
         io.COUNT_INSERT AS count_insert, io.COUNT_UPDATE AS count_update, \
         io.COUNT_DELETE AS count_delete, \
         io.SUM_TIMER_WAIT AS sum_timer_wait, io.AVG_TIMER_WAIT AS avg_timer_wait, \
         io.MAX_TIMER_WAIT AS max_timer_wait, \
         io.SUM_TIMER_READ AS sum_timer_read, \
         io.SUM_TIMER_WRITE AS sum_timer_write \
         FROM performance_schema.table_io_waits_summary_by_table io \
         LEFT JOIN information_schema.TABLES t \
           ON t.TABLE_SCHEMA = io.OBJECT_SCHEMA \
          AND t.TABLE_NAME = io.OBJECT_NAME \
         WHERE io.OBJECT_TYPE = 'TABLE'",
    );
    push_eq_filter(&mut relation_obs, "io.OBJECT_SCHEMA", schema);
    push_eq_filter(&mut relation_obs, "io.OBJECT_NAME", relation);
    relation_obs.push_str(" ORDER BY io.OBJECT_SCHEMA, io.OBJECT_NAME");
    out.push(
        MetadataQuery::new(MetadataQueryKind::RelationObservations, relation_obs)
            .optional(),
    );

    // Index usage observations --------------------------------------------
    let mut index_obs = String::from(
        "SELECT iu.OBJECT_SCHEMA AS schema_name, iu.OBJECT_NAME AS relation_name, \
         iu.INDEX_NAME AS index_name, iu.COUNT_STAR AS count_star, \
         iu.COUNT_READ AS count_read, iu.COUNT_FETCH AS count_fetch, \
         iu.COUNT_INSERT AS count_insert, iu.COUNT_UPDATE AS count_update, \
         iu.COUNT_DELETE AS count_delete, \
         iu.SUM_TIMER_WAIT AS sum_timer_wait, iu.AVG_TIMER_WAIT AS avg_timer_wait, \
         iu.MIN_TIMER_WAIT AS min_timer_wait, iu.MAX_TIMER_WAIT AS max_timer_wait, \
         iu.SUM_TIMER_READ AS sum_timer_read, \
         iu.SUM_TIMER_WRITE AS sum_timer_write \
         FROM performance_schema.table_io_waits_summary_by_index_usage iu \
         WHERE iu.OBJECT_TYPE = 'TABLE'",
    );
    push_eq_filter(&mut index_obs, "iu.OBJECT_SCHEMA", schema);
    push_eq_filter(&mut index_obs, "iu.OBJECT_NAME", relation);
    index_obs.push_str(
        " ORDER BY iu.OBJECT_SCHEMA, iu.OBJECT_NAME, iu.INDEX_NAME",
    );
    out.push(
        MetadataQuery::new(MetadataQueryKind::IndexObservations, index_obs).optional(),
    );

    // Settings (performance_schema, with SHOW fallback) --------------------
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Settings,
            "SELECT 'global' AS scope, VARIABLE_NAME AS variable_name, \
             VARIABLE_VALUE AS variable_value \
             FROM performance_schema.global_variables \
             UNION ALL \
             SELECT 'session' AS scope, VARIABLE_NAME AS variable_name, \
             VARIABLE_VALUE AS variable_value \
             FROM performance_schema.session_variables \
             ORDER BY scope, variable_name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Settings,
            "SHOW GLOBAL VARIABLES",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Settings,
            "SHOW SESSION VARIABLES",
        )
        .optional(),
    );

    // Server status (performance_schema, with SHOW fallback) ---------------
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'global' AS scope, VARIABLE_NAME AS variable_name, \
             VARIABLE_VALUE AS variable_value \
             FROM performance_schema.global_status ORDER BY VARIABLE_NAME",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SHOW GLOBAL STATUS",
        )
        .optional(),
    );

    // Sessions (information_schema.PROCESSLIST; fingerprint only) ----------
    let mut sessions = String::from(
        "SELECT ID AS id, USER AS user, HOST AS host, DB AS db, \
         COMMAND AS command, TIME AS time_seconds, STATE AS state, \
         CASE WHEN INFO IS NULL THEN NULL ELSE MD5(INFO) END AS query_fingerprint, \
         CHAR_LENGTH(INFO) AS info_length \
         FROM information_schema.PROCESSLIST WHERE TRUE",
    );
    push_eq_filter(&mut sessions, "DB", schema);
    sessions.push_str(" ORDER BY ID");
    out.push(MetadataQuery::new(MetadataQueryKind::Sessions, sessions).optional());

    // Locks (performance_schema data_locks + metadata_locks) ---------------
    let mut data_locks = String::from(
        "SELECT 'data_lock' AS lock_source, l.ENGINE AS engine, \
         l.ENGINE_TRANSACTION_ID AS transaction_id, l.THREAD_ID AS thread_id, \
         l.OBJECT_SCHEMA AS schema_name, l.OBJECT_NAME AS relation_name, \
         l.PARTITION_NAME AS partition_name, l.INDEX_NAME AS index_name, \
         l.LOCK_TYPE AS lock_type, l.LOCK_MODE AS lock_mode, \
         l.LOCK_STATUS AS lock_status, l.LOCK_DATA AS lock_data, \
         w.REQUESTING_THREAD_ID AS requesting_thread_id, \
         w.BLOCKING_THREAD_ID AS blocking_thread_id, \
         w.BLOCKING_ENGINE_TRANSACTION_ID AS blocking_transaction_id, \
         CASE WHEN w.REQUESTING_ENGINE_LOCK_ID IS NULL THEN 0 ELSE 1 END AS is_waiting \
         FROM performance_schema.data_locks l \
         LEFT JOIN performance_schema.data_lock_waits w \
           ON w.REQUESTING_ENGINE_LOCK_ID = l.ENGINE_LOCK_ID \
         WHERE TRUE",
    );
    push_eq_filter(&mut data_locks, "l.OBJECT_SCHEMA", schema);
    push_eq_filter(&mut data_locks, "l.OBJECT_NAME", relation);
    data_locks.push_str(" ORDER BY l.ENGINE_TRANSACTION_ID, l.THREAD_ID");
    out.push(MetadataQuery::new(MetadataQueryKind::Locks, data_locks).optional());

    let mut metadata_locks = String::from(
        "SELECT 'metadata_lock' AS lock_source, ml.OBJECT_TYPE AS lock_type, \
         ml.OBJECT_SCHEMA AS schema_name, ml.OBJECT_NAME AS relation_name, \
         ml.LOCK_TYPE AS lock_mode, ml.LOCK_DURATION AS lock_duration, \
         ml.LOCK_STATUS AS lock_status, ml.OWNER_THREAD_ID AS thread_id, \
         ml.SOURCE AS source \
         FROM performance_schema.metadata_locks ml WHERE TRUE",
    );
    push_eq_filter(&mut metadata_locks, "ml.OBJECT_SCHEMA", schema);
    push_eq_filter(&mut metadata_locks, "ml.OBJECT_NAME", relation);
    metadata_locks.push_str(" ORDER BY ml.OWNER_THREAD_ID");
    out.push(
        MetadataQuery::new(MetadataQueryKind::Locks, metadata_locks).optional(),
    );

    // Query digest observations (no raw SQL text) --------------------------
    let mut query_obs = String::from(
        "SELECT SCHEMA_NAME AS schema_name, DIGEST AS query_fingerprint, \
         COUNT_STAR AS count_star, SUM_TIMER_WAIT AS sum_timer_wait, \
         AVG_TIMER_WAIT AS avg_timer_wait, MIN_TIMER_WAIT AS min_timer_wait, \
         MAX_TIMER_WAIT AS max_timer_wait, SUM_LOCK_TIME AS sum_lock_time, \
         SUM_ERRORS AS sum_errors, SUM_WARNINGS AS sum_warnings, \
         SUM_ROWS_AFFECTED AS sum_rows_affected, \
         SUM_ROWS_SENT AS sum_rows_sent, \
         SUM_ROWS_EXAMINED AS sum_rows_examined, \
         SUM_CREATED_TMP_TABLES AS sum_created_tmp_tables, \
         SUM_CREATED_TMP_DISK_TABLES AS sum_created_tmp_disk_tables, \
         SUM_SELECT_SCAN AS sum_select_scan, \
         SUM_SELECT_FULL_JOIN AS sum_select_full_join, \
         SUM_NO_INDEX_USED AS sum_no_index_used, \
         SUM_SORT_ROWS AS sum_sort_rows, \
         FIRST_SEEN AS first_seen, LAST_SEEN AS last_seen \
         FROM performance_schema.events_statements_summary_by_digest \
         WHERE TRUE",
    );
    push_eq_filter(&mut query_obs, "SCHEMA_NAME", schema);
    query_obs.push_str(" ORDER BY sum_timer_wait DESC");
    out.push(
        MetadataQuery::new(MetadataQueryKind::QueryObservations, query_obs).optional(),
    );

    out
}

// ---------------------------------------------------------------------------
// Observability decoding
// ---------------------------------------------------------------------------

fn ps_to_us(ps: u64) -> u64 {
    ps / 1_000_000
}

fn ps_to_ms(ps: u64) -> u64 {
    ps / 1_000_000_000
}

fn insert_extra(extra: &mut BTreeMap<String, String>, key: &str, value: impl ToString) {
    extra.insert(format!("mysql.{key}"), value.to_string());
}

fn insert_timer_extras(
    extra: &mut BTreeMap<String, String>,
    key: &str,
    ps: Option<u64>,
) {
    if let Some(ps) = ps {
        insert_extra(extra, &format!("{key}_us"), ps_to_us(ps));
        insert_extra(extra, &format!("{key}_ms"), ps_to_ms(ps));
    }
}

fn decode_server_info(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::ServerInfo) {
        for row in 0..rs.rows.len() {
            if let Some(version) = nonempty_any(rs, row, &["version", "server_version"]) {
                capabilities.server_version = Some(version.clone());
                observability.set_setting("mysql.version", version);
            }
            let mapping: &[(&str, &[&str])] = &[
                ("current_user", &["current_user"]),
                ("session_user", &["session_user"]),
                ("current_database", &["current_database", "database"]),
                ("connection_id", &["connection_id"]),
                ("hostname", &["hostname"]),
                ("version_comment", &["version_comment"]),
                ("version_compile_os", &["version_compile_os"]),
                ("version_compile_machine", &["version_compile_machine"]),
                ("server_id", &["server_id"]),
                ("port", &["port"]),
                ("character_set_server", &["character_set_server"]),
                ("collation_server", &["collation_server"]),
                ("sql_mode", &["sql_mode"]),
                ("time_zone", &["time_zone"]),
                ("system_time_zone", &["system_time_zone"]),
                ("lower_case_table_names", &["lower_case_table_names"]),
                ("transaction_isolation", &["transaction_isolation"]),
            ];
            for (key, aliases) in mapping {
                if let Some(value) = nonempty_any(rs, row, aliases) {
                    observability.set_setting(format!("mysql.{key}"), value);
                }
            }
        }
    }
}

fn decode_relation_observations(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::RelationObservations) {
        capabilities.runtime_relation_stats = true;
        for row in 0..rs.rows.len() {
            let Some(relation_name) =
                nonempty_any(rs, row, &["relation_name", "table_name", "object_name"])
            else {
                continue;
            };
            let schema = nonempty_any(
                rs,
                row,
                &["schema_name", "table_schema", "object_schema"],
            );
            let mut observation = RelationObservation {
                relation: ObjectName {
                    catalog: None,
                    schema,
                    name: relation_name,
                },
                ..Default::default()
            };
            let table_rows = u64_any(rs, row, &["table_rows", "row_estimate", "estimated_rows"]);
            observation.estimated_rows = table_rows;
            let count_insert = u64_any(rs, row, &["count_insert"]);
            let count_update = u64_any(rs, row, &["count_update"]);
            let count_delete = u64_any(rs, row, &["count_delete"]);
            observation.inserts = count_insert;
            observation.updates = count_update;
            observation.deletes = count_delete;
            observation.sequential_scans = u64_any(rs, row, &["count_read"]);
            observation.sequential_tuples_read = u64_any(rs, row, &["count_fetch"]);

            let mut extra = BTreeMap::new();
            for (key, aliases) in [
                ("count_star", &["count_star"][..]),
                ("count_read", &["count_read"][..]),
                ("count_write", &["count_write"][..]),
                ("count_fetch", &["count_fetch"][..]),
                ("count_insert", &["count_insert"][..]),
                ("count_update", &["count_update"][..]),
                ("count_delete", &["count_delete"][..]),
                ("table_rows", &["table_rows"][..]),
                ("data_length", &["data_length"][..]),
                ("index_length", &["index_length"][..]),
                ("avg_row_length", &["avg_row_length"][..]),
                ("data_free", &["data_free"][..]),
            ] {
                if let Some(value) = u64_any(rs, row, aliases) {
                    insert_extra(&mut extra, key, value);
                }
            }
            if let Some(engine) = nonempty_any(rs, row, &["engine"]) {
                insert_extra(&mut extra, "engine", engine);
            }
            insert_timer_extras(
                &mut extra,
                "sum_timer_wait",
                u64_any(rs, row, &["sum_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "avg_timer_wait",
                u64_any(rs, row, &["avg_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "max_timer_wait",
                u64_any(rs, row, &["max_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "sum_timer_read",
                u64_any(rs, row, &["sum_timer_read"]),
            );
            insert_timer_extras(
                &mut extra,
                "sum_timer_write",
                u64_any(rs, row, &["sum_timer_write"]),
            );
            observation.extra = extra;
            observability.record_relation(observation);
        }
    }
}

fn decode_index_observations(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::IndexObservations) {
        capabilities.runtime_index_stats = true;
        for row in 0..rs.rows.len() {
            let Some(relation_name) =
                nonempty_any(rs, row, &["relation_name", "table_name", "object_name"])
            else {
                continue;
            };
            let Some(index_name) = nonempty_any(rs, row, &["index_name", "index"]) else {
                continue;
            };
            let schema = nonempty_any(
                rs,
                row,
                &["schema_name", "table_schema", "object_schema"],
            );
            let mut observation = IndexObservation {
                relation: ObjectName {
                    catalog: None,
                    schema,
                    name: relation_name,
                },
                index: index_name,
                ..Default::default()
            };
            observation.scans = u64_any(rs, row, &["count_star", "scans"]);
            observation.tuples_read = u64_any(rs, row, &["count_read", "tuples_read"]);
            observation.tuples_fetched = u64_any(rs, row, &["count_fetch", "tuples_fetched"]);

            let mut extra = BTreeMap::new();
            for (key, aliases) in [
                ("count_star", &["count_star"][..]),
                ("count_read", &["count_read"][..]),
                ("count_fetch", &["count_fetch"][..]),
                ("count_insert", &["count_insert"][..]),
                ("count_update", &["count_update"][..]),
                ("count_delete", &["count_delete"][..]),
            ] {
                if let Some(value) = u64_any(rs, row, aliases) {
                    insert_extra(&mut extra, key, value);
                }
            }
            insert_timer_extras(
                &mut extra,
                "sum_timer_wait",
                u64_any(rs, row, &["sum_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "avg_timer_wait",
                u64_any(rs, row, &["avg_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "min_timer_wait",
                u64_any(rs, row, &["min_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "max_timer_wait",
                u64_any(rs, row, &["max_timer_wait"]),
            );
            insert_timer_extras(
                &mut extra,
                "sum_timer_read",
                u64_any(rs, row, &["sum_timer_read"]),
            );
            insert_timer_extras(
                &mut extra,
                "sum_timer_write",
                u64_any(rs, row, &["sum_timer_write"]),
            );
            observation.extra = extra;
            observability.record_index(observation);
        }
    }
}

fn canonical_mysql_key(name: &str) -> String {
    let local = name
        .trim()
        .strip_prefix("mysql.")
        .unwrap_or(name.trim())
        .to_ascii_lowercase();
    format!("mysql.{local}")
}

fn decode_settings(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Settings) {
        capabilities.server_settings = true;
        for row in 0..rs.rows.len() {
            let Some(name) = nonempty_any(rs, row, &["variable_name", "name"]) else {
                continue;
            };
            let Some(value) = text_any(rs, row, &["variable_value", "value"]) else {
                continue;
            };
            observability.set_setting(canonical_mysql_key(&name), value);
        }
    }
}

fn decode_server_status(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::ServerStatus) {
        capabilities.server_status = true;
        for row in 0..rs.rows.len() {
            let Some(name) = nonempty_any(rs, row, &["variable_name", "name"]) else {
                continue;
            };
            let Some(value) = text_any(rs, row, &["variable_value", "value"]) else {
                continue;
            };
            observability.set_server_status(canonical_mysql_key(&name), value);
        }
    }
}

fn decode_sessions(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Sessions) {
        capabilities.sessions_activity = true;
        for row in 0..rs.rows.len() {
            let Some(session_id) = nonempty_any(rs, row, &["id", "session_id", "thread_id"])
            else {
                continue;
            };
            let mut observation = SessionObservation {
                session_id,
                user: nonempty_any(rs, row, &["user", "user_name"]),
                database: nonempty_any(rs, row, &["db", "database", "schema_name"]),
                state: nonempty_any(rs, row, &["state"])
                    .or_else(|| nonempty_any(rs, row, &["command"])),
                client_addr: nonempty_any(rs, row, &["host", "client_addr"]),
                ..Default::default()
            };
            let mut fingerprint = nonempty_any(
                rs,
                row,
                &["query_fingerprint", "info_md5", "digest"],
            );
            if fingerprint.is_none() {
                if let Some(raw_info) = nonempty_any(rs, row, &["info", "sql_text"]) {
                    // Never expose raw SQL text; fingerprint a fallback only.
                    fingerprint = Some(md5_hex(raw_info.as_bytes()));
                }
            }
            observation.query_fingerprint = fingerprint;
            observation.elapsed_ms = u64_any(rs, row, &["time_seconds", "time"])
                .map(|seconds| seconds as f64 * 1000.0)
                .or_else(|| {
                    nonempty_any(rs, row, &["time_ms", "elapsed_ms"])
                        .and_then(|value| value.trim().parse::<f64>().ok())
                });
            let mut extra = BTreeMap::new();
            if let Some(command) = nonempty_any(rs, row, &["command"]) {
                insert_extra(&mut extra, "command", command);
            }
            if let Some(host) = nonempty_any(rs, row, &["host"]) {
                insert_extra(&mut extra, "host", host);
            }
            if let Some(state) = nonempty_any(rs, row, &["state"]) {
                insert_extra(&mut extra, "state", state);
            }
            if let Some(seconds) = u64_any(rs, row, &["time_seconds", "time"]) {
                insert_extra(&mut extra, "time_seconds", seconds);
            }
            if let Some(length) = u64_any(rs, row, &["info_length"]) {
                insert_extra(&mut extra, "info_length", length);
            }
            observation.extra = extra;
            observability.record_session(observation);
        }
    }
}

fn decode_locks(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::Locks) {
        capabilities.locks = true;
        for row in 0..rs.rows.len() {
            let source = nonempty_any(rs, row, &["lock_source"]).unwrap_or_default();
            let is_metadata = source.eq_ignore_ascii_case("metadata_lock")
                || (rs.column_index("lock_source").is_none()
                    && rs.column_index("object_type").is_some()
                    && rs.column_index("lock_data").is_none());
            let lock_type = nonempty_any(rs, row, &["lock_type", "object_type"]);
            let schema = nonempty_any(rs, row, &["schema_name", "database", "object_schema"]);
            let relation_name =
                nonempty_any(rs, row, &["relation_name", "object_name", "table_name"]);
            let relation = match (&schema, &relation_name) {
                (_, Some(name)) if !name.is_empty() => Some(ObjectName {
                    catalog: None,
                    schema: schema.clone(),
                    name: name.clone(),
                }),
                _ => None,
            };
            let lock_status = nonempty_any(rs, row, &["lock_status", "status"]);
            let waiting_flag = boolish_any(rs, row, &["is_waiting"]);
            let granted = match lock_status.as_deref().map(str::to_ascii_uppercase) {
                Some(status) if status == "GRANTED" => Some(true),
                Some(status) if status == "WAITING" || status == "PENDING" => Some(false),
                _ => boolish_any(rs, row, &["granted"]),
            };
            let mode = nonempty_any(rs, row, &["lock_mode", "mode"]);
            let thread_id = nonempty_any(rs, row, &["thread_id"]);
            let transaction_id = nonempty_any(rs, row, &["transaction_id"]);
            let requesting_thread_id = nonempty_any(rs, row, &["requesting_thread_id"]);
            let blocking_thread_id = nonempty_any(rs, row, &["blocking_thread_id"]);
            let blocking_transaction_id =
                nonempty_any(rs, row, &["blocking_transaction_id"]);
            let is_waiting = waiting_flag
                .or_else(|| {
                    lock_status.as_deref().map(|status| {
                        !status.eq_ignore_ascii_case("GRANTED")
                    })
                })
                .unwrap_or(false);
            let (holder, waiter) = if is_metadata {
                if granted.unwrap_or(true) {
                    (thread_id.clone(), None)
                } else {
                    (None, thread_id.clone())
                }
            } else if is_waiting {
                (
                    blocking_thread_id
                        .clone()
                        .or_else(|| blocking_transaction_id.clone()),
                    requesting_thread_id.clone().or_else(|| thread_id.clone()),
                )
            } else {
                (thread_id.clone().or_else(|| transaction_id.clone()), None)
            };
            let mut extra = BTreeMap::new();
            let extra_entries: [(&str, Option<String>); 16] = [
                ("lock_source", Some(source.clone())),
                ("engine", nonempty_any(rs, row, &["engine"])),
                ("transaction_id", transaction_id.clone()),
                ("thread_id", thread_id.clone()),
                ("lock_status", lock_status.clone()),
                ("lock_data", nonempty_any(rs, row, &["lock_data"])),
                ("partition_name", nonempty_any(rs, row, &["partition_name"])),
                ("index_name", nonempty_any(rs, row, &["index_name"])),
                ("requesting_thread_id", requesting_thread_id),
                ("blocking_thread_id", blocking_thread_id),
                ("blocking_transaction_id", blocking_transaction_id),
                ("lock_duration", nonempty_any(rs, row, &["lock_duration"])),
                ("source", nonempty_any(rs, row, &["source"])),
                ("object_type", nonempty_any(rs, row, &["object_type"])),
                ("schema_name", schema.clone()),
                ("relation_name", relation_name.clone()),
            ];
            for (key, value) in extra_entries {
                if let Some(value) = value {
                    if !value.is_empty() {
                        insert_extra(&mut extra, key, value);
                    }
                }
            }
            insert_extra(&mut extra, "is_waiting", is_waiting);
            let observation = LockObservation {
                lock_type,
                database: schema,
                relation,
                mode,
                granted,
                holder,
                waiter,
                extra,
            };
            observability.record_lock(observation);
        }
    }
}

fn decode_query_observations(
    observability: &mut InMemoryObservability,
    capabilities: &mut dendro_ir::observe::ObservabilityCapabilities,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in super::results_of(results, MetadataQueryKind::QueryObservations) {
        capabilities.statement_stats = true;
        for row in 0..rs.rows.len() {
            let Some(fingerprint) = nonempty_any(
                rs,
                row,
                &["query_fingerprint", "digest", "digest_hash"],
            ) else {
                continue;
            };
            let database = nonempty_any(rs, row, &["schema_name", "database"]);
            let calls = u64_any(rs, row, &["count_star", "calls"]);
            let sum_rows_sent = u64_any(rs, row, &["sum_rows_sent"]);
            let sum_rows_examined = u64_any(rs, row, &["sum_rows_examined"]);
            let sum_rows_affected = u64_any(rs, row, &["sum_rows_affected"]);
            let sum_timer_wait = u64_any(rs, row, &["sum_timer_wait"]);
            let avg_timer_wait = u64_any(rs, row, &["avg_timer_wait"]);
            let min_timer_wait = u64_any(rs, row, &["min_timer_wait"]);
            let max_timer_wait = u64_any(rs, row, &["max_timer_wait"]);
            let sum_lock_time = u64_any(rs, row, &["sum_lock_time"]);
            let observed_at = nonempty_any(rs, row, &["last_seen"])
                .or_else(|| nonempty_any(rs, row, &["first_seen"]));
            let mut extra = BTreeMap::new();
            if let Some(database) = &database {
                insert_extra(&mut extra, "schema_name", database);
            }
            if let Some(value) = sum_rows_affected {
                insert_extra(&mut extra, "sum_rows_affected", value);
            }
            for (key, aliases) in [
                ("count_star", &["count_star"][..]),
                ("sum_rows_sent", &["sum_rows_sent"][..]),
                ("sum_rows_examined", &["sum_rows_examined"][..]),
                ("sum_rows_affected", &["sum_rows_affected"][..]),
                ("sum_errors", &["sum_errors"][..]),
                ("sum_warnings", &["sum_warnings"][..]),
                ("sum_created_tmp_tables", &["sum_created_tmp_tables"][..]),
                (
                    "sum_created_tmp_disk_tables",
                    &["sum_created_tmp_disk_tables"][..],
                ),
                ("sum_select_scan", &["sum_select_scan"][..]),
                ("sum_select_full_join", &["sum_select_full_join"][..]),
                ("sum_no_index_used", &["sum_no_index_used"][..]),
                ("sum_sort_rows", &["sum_sort_rows"][..]),
            ] {
                if let Some(value) = u64_any(rs, row, aliases) {
                    insert_extra(&mut extra, key, value);
                }
            }
            if let Some(first_seen) = nonempty_any(rs, row, &["first_seen"]) {
                insert_extra(&mut extra, "first_seen", first_seen);
            }
            if let Some(last_seen) = nonempty_any(rs, row, &["last_seen"]) {
                insert_extra(&mut extra, "last_seen", last_seen);
            }
            insert_timer_extras(&mut extra, "sum_timer_wait", sum_timer_wait);
            insert_timer_extras(&mut extra, "avg_timer_wait", avg_timer_wait);
            insert_timer_extras(&mut extra, "min_timer_wait", min_timer_wait);
            insert_timer_extras(&mut extra, "max_timer_wait", max_timer_wait);
            insert_timer_extras(&mut extra, "sum_lock_time", sum_lock_time);
            let observation = QueryObservation {
                query_fingerprint: Some(fingerprint),
                database,
                calls,
                actual_rows: sum_rows_sent,
                total_rows: sum_rows_examined,
                actual_elapsed_us: sum_timer_wait.map(ps_to_us),
                mean_elapsed_us: avg_timer_wait.map(ps_to_us),
                observed_at,
                extra,
                ..Default::default()
            };
            observability.record_query(observation);
        }
    }
}

pub fn decode_observability(
    observability: &mut InMemoryObservability,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    let mut capabilities = observability.capabilities();

    decode_server_info(observability, &mut capabilities, results);
    decode_relation_observations(observability, &mut capabilities, results);
    decode_index_observations(observability, &mut capabilities, results);
    decode_settings(observability, &mut capabilities, results);
    decode_server_status(observability, &mut capabilities, results);
    decode_sessions(observability, &mut capabilities, results);
    decode_locks(observability, &mut capabilities, results);
    decode_query_observations(observability, &mut capabilities, results);

    observability.set_capabilities(capabilities);
    Ok(())
}
