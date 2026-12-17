//! MySQL comprehensive metadata + observability coverage tests.
//!
//! All result sets are synthetic rows shaped like MySQL 8
//! `information_schema` / `performance_schema` output; no live MySQL server
//! is required.

use std::collections::BTreeMap;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    CatalogObjectMetadata, MetaError, MetaValue, MetadataSnapshot, ObjectName,
    PartitionMetadata, PrivilegeMetadata, RoutineKind, RoutineMetadata,
    TablespaceMetadata,
};
use dendro_ir::observe::{ObservabilityProvider};
use dendro_parse::meta::{
    collect_observability, decode_observability, decode_supplemental,
    introspection_queries, observability_queries, supplemental_queries, IntrospectRequest,
    MetadataQueryKind, MetadataResultSet,
};

macro_rules! row {
    ($($cell:expr),* $(,)?) => { vec![$($cell),*] };
}

fn table(columns: &[&str], rows: Vec<Vec<Option<&str>>>) -> MetadataResultSet {
    let rows = rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| cell.map(str::to_string))
                .collect()
        })
        .collect();
    MetadataResultSet::from_rows(columns.iter().copied(), rows)
}

fn assert_mysql_attrs(attrs: &BTreeMap<String, MetaValue>, context: &str) {
    for key in attrs.keys() {
        assert!(
            key.starts_with("mysql."),
            "{context}: expected mysql.* namespace, got {key:?}"
        );
    }
}

fn assert_mysql_attr_map(attrs: &BTreeMap<String, String>, context: &str) {
    for key in attrs.keys() {
        assert!(
            key.starts_with("mysql."),
            "{context}: expected mysql.* namespace, got {key:?}"
        );
    }
}

fn assert_catalog_object_shape(object: &CatalogObjectMetadata) {
    assert_eq!(object.namespace, "mysql", "object {:?}", object.name);
    assert_mysql_attrs(&object.attributes, &format!("catalog object {:?}", object.name));
}

// ---------------------------------------------------------------------------
// Synthetic fixtures (MySQL 8 information_schema / performance_schema shape)
// ---------------------------------------------------------------------------

fn routines_rs() -> MetadataResultSet {
    table(
        &[
            "specific_name",
            "schema_name",
            "routine_name",
            "routine_type",
            "data_type",
            "dtd_identifier",
            "routine_body",
            "routine_definition",
            "external_language",
            "is_deterministic",
            "sql_data_access",
            "security_type",
            "created",
            "last_altered",
            "sql_mode",
            "comment",
            "definer",
            "character_set_client",
            "collation_connection",
            "database_collation",
        ],
        vec![
            row![
                Some("calculate_tax"),
                Some("app"),
                Some("calculate_tax"),
                Some("FUNCTION"),
                Some("decimal"),
                Some("decimal(10,2)"),
                Some("SQL"),
                Some("BEGIN RETURN p_amount * p_rate; END"),
                Some("SQL"),
                Some("YES"),
                Some("READS SQL DATA"),
                Some("DEFINER"),
                Some("2026-01-01 10:00:00"),
                Some("2026-01-02 10:00:00"),
                Some("STRICT_TRANS_TABLES"),
                Some("Compute tax"),
                Some("root@localhost"),
                Some("utf8mb4"),
                Some("utf8mb4_0900_ai_ci"),
                Some("utf8mb4_0900_ai_ci")
            ],
            row![
                Some("rebuild_cache"),
                Some("app"),
                Some("rebuild_cache"),
                Some("PROCEDURE"),
                None,
                None,
                Some("SQL"),
                Some("BEGIN DELETE FROM cache; END"),
                Some("SQL"),
                Some("NO"),
                Some("MODIFIES SQL DATA"),
                Some("INVOKER"),
                Some("2026-01-01 11:00:00"),
                Some("2026-01-01 11:00:00"),
                Some("STRICT_TRANS_TABLES"),
                Some("Rebuild cache"),
                Some("app@%"),
                Some("utf8mb4"),
                Some("utf8mb4_0900_ai_ci"),
                Some("utf8mb4_0900_ai_ci")
            ],
        ],
    )
}

fn parameters_rs() -> MetadataResultSet {
    table(
        &[
            "schema_name",
            "specific_name",
            "routine_type",
            "routine_name",
            "ordinal_position",
            "parameter_mode",
            "parameter_name",
            "data_type",
            "dtd_identifier",
            "character_max_length",
            "character_octet_length",
            "charset_name",
            "collation_name",
            "numeric_precision",
            "numeric_scale",
            "datetime_precision",
        ],
        vec![
            row![
                Some("app"),
                Some("calculate_tax"),
                Some("FUNCTION"),
                Some("calculate_tax"),
                Some("0"),
                None,
                None,
                Some("decimal"),
                Some("decimal(10,2)"),
                None,
                None,
                None,
                None,
                Some("10"),
                Some("2"),
                None
            ],
            row![
                Some("app"),
                Some("calculate_tax"),
                Some("FUNCTION"),
                Some("calculate_tax"),
                Some("1"),
                Some("IN"),
                Some("p_amount"),
                Some("decimal"),
                Some("decimal(10,2)"),
                None,
                None,
                None,
                None,
                Some("10"),
                Some("2"),
                None
            ],
            row![
                Some("app"),
                Some("calculate_tax"),
                Some("FUNCTION"),
                Some("calculate_tax"),
                Some("2"),
                Some("IN"),
                Some("p_rate"),
                Some("decimal"),
                Some("decimal(5,4)"),
                None,
                None,
                None,
                None,
                Some("5"),
                Some("4"),
                None
            ],
            row![
                Some("app"),
                Some("rebuild_cache"),
                Some("PROCEDURE"),
                Some("rebuild_cache"),
                Some("1"),
                Some("INOUT"),
                Some("p_count"),
                Some("int"),
                Some("int"),
                None,
                None,
                None,
                None,
                Some("10"),
                Some("0"),
                None
            ],
        ],
    )
}

fn partitions_rs() -> MetadataResultSet {
    table(
        &[
            "schema_name",
            "table_name",
            "partition_name",
            "subpartition_name",
            "partition_ordinal_position",
            "subpartition_ordinal_position",
            "partition_method",
            "subpartition_method",
            "partition_expression",
            "subpartition_expression",
            "partition_description",
            "table_rows",
            "avg_row_length",
            "data_length",
            "max_data_length",
            "index_length",
            "data_free",
            "create_time",
            "update_time",
            "check_time",
            "checksum",
            "partition_comment",
            "nodegroup",
            "tablespace_name",
        ],
        vec![
            row![
                Some("app"),
                Some("orders"),
                Some("p2024"),
                None,
                Some("1"),
                None,
                Some("RANGE"),
                None,
                Some("YEAR(created_at)"),
                None,
                Some("2024"),
                Some("1000"),
                Some("128"),
                Some("65536"),
                None,
                Some("32768"),
                Some("0"),
                Some("2026-01-01 00:00:00"),
                Some("2026-01-02 00:00:00"),
                None,
                None,
                Some("2024 partition"),
                None,
                Some("ts_2024")
            ],
            row![
                Some("app"),
                Some("orders"),
                Some("pmax"),
                None,
                Some("2"),
                None,
                Some("RANGE"),
                None,
                Some("YEAR(created_at)"),
                None,
                Some("MAXVALUE"),
                Some("500"),
                Some("128"),
                Some("32768"),
                None,
                Some("16384"),
                Some("0"),
                Some("2026-01-01 00:00:00"),
                Some("2026-01-02 00:00:00"),
                None,
                None,
                Some("max partition"),
                None,
                Some("innodb_file_per_table")
            ],
            row![
                Some("app"),
                Some("orders"),
                Some("p2024"),
                Some("sp0"),
                Some("1"),
                Some("1"),
                Some("RANGE"),
                Some("HASH"),
                Some("YEAR(created_at)"),
                Some("HASH(created_at)"),
                Some("2024"),
                Some("1000"),
                Some("128"),
                Some("65536"),
                None,
                Some("32768"),
                Some("0"),
                Some("2026-01-01 00:00:00"),
                Some("2026-01-02 00:00:00"),
                None,
                None,
                Some("2024 partition"),
                None,
                Some("ts_2024")
            ],
            row![
                Some("app"),
                Some("plain_table"),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some("10"),
                Some("0"),
                Some("16384"),
                None,
                Some("0"),
                Some("0"),
                None,
                None,
                None,
                None,
                None,
                None,
                None
            ],
        ],
    )
}

fn tablespaces_rs() -> MetadataResultSet {
    table(
        &[
            "tablespace_source",
            "tablespace_name",
            "engine",
            "tablespace_type",
            "logfile_group_name",
            "extent_size",
            "initial_size",
            "autoextend_size",
            "maximum_size",
            "nodegroup_id",
            "tablespace_comment",
        ],
        vec![row![
            Some("tablespaces"),
            Some("ts_2024"),
            Some("InnoDB"),
            Some("GENERAL"),
            None,
            Some("1048576"),
            Some("4194304"),
            Some("1048576"),
            Some("8388608"),
            Some("1"),
            Some("warm tablespace")
        ]],
    )
}

fn innodb_tablespaces_rs() -> MetadataResultSet {
    table(
        &[
            "tablespace_source",
            "tablespace_name",
            "space_id",
            "flag",
            "row_format",
            "page_size",
            "zip_page_size",
            "space_type",
            "fs_block_size",
            "file_size",
            "allocated_size",
            "encryption",
        ],
        vec![row![
            Some("innodb_tablespaces"),
            Some("app/orders"),
            Some("42"),
            Some("16417"),
            Some("Dynamic"),
            Some("16384"),
            Some("0"),
            Some("Single"),
            Some("4096"),
            Some("98304"),
            Some("98304"),
            Some("N")
        ]],
    )
}

fn privileges_rs() -> MetadataResultSet {
    table(
        &[
            "privilege_level",
            "grantee",
            "grantor",
            "table_catalog",
            "table_schema",
            "table_name",
            "column_name",
            "privilege_type",
            "is_grantable",
        ],
        vec![
            row![
                Some("user"),
                Some("'root'@'localhost'"),
                None,
                Some("def"),
                None,
                None,
                None,
                Some("SELECT"),
                Some("YES")
            ],
            row![
                Some("schema"),
                Some("'app'@'%'"),
                None,
                Some("def"),
                Some("app"),
                None,
                None,
                Some("DELETE"),
                Some("NO")
            ],
            row![
                Some("table"),
                Some("'app'@'%'"),
                None,
                Some("def"),
                Some("app"),
                Some("orders"),
                None,
                Some("INSERT"),
                Some("YES")
            ],
            row![
                Some("column"),
                Some("'app'@'%'"),
                None,
                Some("def"),
                Some("app"),
                Some("orders"),
                Some("amount"),
                Some("SELECT"),
                Some("NO")
            ],
        ],
    )
}

fn collations_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "collation_name",
            "charset_name",
            "collation_id",
            "is_default",
            "is_compiled",
            "sortlen",
            "pad_attribute",
            "default_collation",
            "description",
            "maxlen",
        ],
        vec![
            row![
                Some("collation"),
                Some("utf8mb4_general_ci"),
                Some("utf8mb4"),
                Some("45"),
                Some("Yes"),
                Some("Yes"),
                Some("1"),
                Some("PAD SPACE"),
                None,
                None,
                None
            ],
            row![
                Some("charset"),
                None,
                Some("utf8mb4"),
                None,
                None,
                None,
                None,
                None,
                Some("utf8mb4_0900_ai_ci"),
                Some("UTF-8 Unicode"),
                Some("4")
            ],
        ],
    )
}

fn extended_stats_rs() -> MetadataResultSet {
    table(
        &["schema_name", "table_name", "column_name", "histogram_json"],
        vec![row![
            Some("app"),
            Some("orders"),
            Some("amount"),
            Some("{\"histogram-type\":\"equi-height\",\"buckets\":[[0.0,10.0,0.25]]}")
        ]],
    )
}

fn events_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "schema_name",
            "event_name",
            "definer",
            "time_zone",
            "event_body",
            "event_definition",
            "event_type",
            "execute_at",
            "interval_value",
            "interval_field",
            "sql_mode",
            "starts",
            "ends",
            "status",
            "on_completion",
            "created",
            "last_altered",
            "last_executed",
            "event_comment",
            "originator",
            "character_set_client",
            "collation_connection",
            "database_collation",
        ],
        vec![row![
            Some("event"),
            Some("app"),
            Some("nightly_cleanup"),
            Some("root@localhost"),
            Some("UTC"),
            Some("SQL"),
            Some("DELETE FROM app.staging WHERE created_at < NOW() - INTERVAL 7 DAY"),
            Some("RECURRING"),
            None,
            Some("1"),
            Some("DAY"),
            Some("STRICT_TRANS_TABLES"),
            Some("2026-01-01 00:00:00"),
            None,
            Some("ENABLED"),
            Some("PRESERVE"),
            Some("2026-01-01 00:00:00"),
            Some("2026-01-01 00:00:00"),
            None,
            Some("nightly cleanup"),
            Some("7"),
            Some("utf8mb4"),
            Some("utf8mb4_0900_ai_ci"),
            Some("utf8mb4_0900_ai_ci")
        ]],
    )
}

fn engines_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "object_name",
            "support",
            "transactions",
            "xa",
            "savepoints",
            "comment",
        ],
        vec![row![
            Some("engine"),
            Some("InnoDB"),
            Some("DEFAULT"),
            Some("YES"),
            Some("NO"),
            Some("YES"),
            Some("Supports transactions, row-level locking, and foreign keys")
        ]],
    )
}

fn files_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "file_id",
            "file_name",
            "file_type",
            "tablespace_name",
            "table_catalog",
            "table_schema",
            "table_name",
            "engine",
            "extent_size",
            "initial_size",
            "total_extents",
            "free_extents",
            "maximum_size",
            "autoextend_size",
            "creation_time",
            "last_update_time",
            "version",
            "row_format",
            "table_rows",
            "avg_row_length",
            "data_length",
            "max_data_length",
            "index_length",
            "data_free",
            "create_time",
            "update_time",
            "check_time",
            "checksum",
            "status",
            "extra",
        ],
        vec![row![
            Some("tablespace_file"),
            Some("1"),
            Some("./ibdata1"),
            Some("TABLESPACE"),
            Some("app/orders"),
            Some("def"),
            Some("app"),
            Some("orders"),
            Some("InnoDB"),
            Some("1048576"),
            Some("12582912"),
            Some("12"),
            Some("3"),
            Some("0"),
            Some("0"),
            Some("2026-01-01 00:00:00"),
            Some("2026-01-02 00:00:00"),
            Some("9"),
            Some("Dynamic"),
            Some("1500"),
            Some("170"),
            Some("262144"),
            Some("0"),
            Some("65536"),
            Some("0"),
            Some("2026-01-01 00:00:00"),
            Some("2026-01-02 00:00:00"),
            None,
            None,
            Some("Normal"),
            None
        ]],
    )
}

fn kcu_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "constraint_schema",
            "constraint_name",
            "table_schema",
            "table_name",
            "column_name",
            "ordinal_position",
            "position_in_unique_constraint",
            "ref_schema_name",
            "ref_table_name",
            "ref_column_name",
        ],
        vec![row![
            Some("key_column_usage"),
            Some("app"),
            Some("fk_orders_customer"),
            Some("app"),
            Some("orders"),
            Some("customer_id"),
            Some("1"),
            Some("1"),
            Some("app"),
            Some("customers"),
            Some("id")
        ]],
    )
}

fn spatial_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "object_name",
            "srs_id",
            "organization",
            "organization_coordsys_id",
            "definition",
            "description",
        ],
        vec![row![
            Some("spatial_reference_system"),
            Some("WGS 84"),
            Some("4326"),
            Some("EPSG"),
            Some("4326"),
            Some("GEOGCS[\"WGS 84\"]"),
            Some("World Geodetic System 1984")
        ]],
    )
}

fn keywords_rs() -> MetadataResultSet {
    table(
        &["object_kind", "object_name", "reserved"],
        vec![row![Some("keyword"), Some("SELECT"), Some("1")]],
    )
}

fn plugins_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "object_name",
            "status",
            "plugin_type",
            "plugin_library",
            "plugin_library_version",
            "author",
            "description",
            "license",
            "load_option",
            "plugin_version",
        ],
        vec![row![
            Some("plugin"),
            Some("InnoDB"),
            Some("ACTIVE"),
            Some("STORAGE ENGINE"),
            Some("ha_innodb.so"),
            Some("1.0"),
            Some("Oracle Corporation"),
            Some("InnoDB storage engine"),
            Some("GPL"),
            Some("FORCE"),
            Some("8.0.46")
        ]],
    )
}

fn role_table_grant_rs() -> MetadataResultSet {
    table(
        &[
            "object_kind",
            "grantee",
            "schema_name",
            "table_name",
            "privilege_type",
            "is_grantable",
        ],
        vec![row![
            Some("role_table_grant"),
            Some("'role_r'@'%'"),
            Some("app"),
            Some("orders"),
            Some("SELECT"),
            Some("YES")
        ]],
    )
}

fn server_info_rs() -> MetadataResultSet {
    table(
        &[
            "version",
            "current_user",
            "session_user",
            "current_database",
            "connection_id",
            "hostname",
            "version_comment",
            "version_compile_os",
            "version_compile_machine",
            "server_id",
            "port",
            "character_set_server",
            "collation_server",
            "sql_mode",
            "time_zone",
            "system_time_zone",
            "lower_case_table_names",
            "transaction_isolation",
        ],
        vec![row![
            Some("8.0.46"),
            Some("app@%"),
            Some("app@localhost"),
            Some("app"),
            Some("42"),
            Some("db1"),
            Some("MySQL Community Server - GPL"),
            Some("Linux"),
            Some("x86_64"),
            Some("7"),
            Some("3306"),
            Some("utf8mb4"),
            Some("utf8mb4_0900_ai_ci"),
            Some("STRICT_TRANS_TABLES"),
            Some("UTC"),
            Some("UTC"),
            Some("0"),
            Some("REPEATABLE-READ")
        ]],
    )
}

fn relation_observations_rs() -> MetadataResultSet {
    table(
        &[
            "schema_name",
            "relation_name",
            "table_rows",
            "data_length",
            "index_length",
            "avg_row_length",
            "data_free",
            "engine",
            "count_star",
            "count_read",
            "count_write",
            "count_fetch",
            "count_insert",
            "count_update",
            "count_delete",
            "sum_timer_wait",
            "avg_timer_wait",
            "max_timer_wait",
            "sum_timer_read",
            "sum_timer_write",
        ],
        vec![row![
            Some("app"),
            Some("orders"),
            Some("1500"),
            Some("262144"),
            Some("65536"),
            Some("170"),
            Some("0"),
            Some("InnoDB"),
            Some("5000"),
            Some("1200"),
            Some("800"),
            Some("1200"),
            Some("100"),
            Some("500"),
            Some("200"),
            Some("123456000000"),
            Some("1000000"),
            Some("50000000"),
            Some("4000000"),
            Some("6000000")
        ]],
    )
}

fn index_observations_rs() -> MetadataResultSet {
    table(
        &[
            "schema_name",
            "relation_name",
            "index_name",
            "count_star",
            "count_read",
            "count_fetch",
            "count_insert",
            "count_update",
            "count_delete",
            "sum_timer_wait",
            "avg_timer_wait",
            "min_timer_wait",
            "max_timer_wait",
            "sum_timer_read",
            "sum_timer_write",
        ],
        vec![row![
            Some("app"),
            Some("orders"),
            Some("idx_created"),
            Some("300"),
            Some("280"),
            Some("280"),
            Some("10"),
            Some("5"),
            Some("5"),
            Some("5000000000"),
            Some("1000000"),
            Some("1000000"),
            Some("20000000"),
            Some("3000000000"),
            Some("2000000000")
        ]],
    )
}

fn settings_perf_rs() -> MetadataResultSet {
    table(
        &["scope", "variable_name", "variable_value"],
        vec![
            row![
                Some("global"),
                Some("sql_mode"),
                Some("STRICT_TRANS_TABLES,NO_ZERO_DATE")
            ],
            row![Some("global"), Some("max_connections"), Some("151")],
            row![Some("session"), Some("sql_mode"), Some("STRICT_TRANS_TABLES")],
            row![Some("session"), Some("max_connections"), Some("151")],
        ],
    )
}

fn settings_show_rs() -> MetadataResultSet {
    table(
        &["Variable_name", "Value"],
        vec![row![Some("read_only"), Some("ON")]],
    )
}

fn server_status_perf_rs() -> MetadataResultSet {
    table(
        &["scope", "variable_name", "variable_value"],
        vec![
            row![Some("global"), Some("Uptime"), Some("3600")],
            row![Some("global"), Some("Threads_connected"), Some("5")],
            row![Some("global"), Some("Questions"), Some("100")],
        ],
    )
}

fn server_status_show_rs() -> MetadataResultSet {
    table(
        &["Variable_name", "Value"],
        vec![row![Some("Slow_queries"), Some("2")]],
    )
}

fn sessions_rs() -> MetadataResultSet {
    table(
        &[
            "id",
            "user",
            "host",
            "db",
            "command",
            "time_seconds",
            "state",
            "query_fingerprint",
            "info_length",
        ],
        vec![
            row![
                Some("42"),
                Some("app"),
                Some("10.0.0.5:54321"),
                Some("app"),
                Some("Query"),
                Some("2"),
                Some("Sending data"),
                Some("900150983cd24fb0d6963f7d28e17f72"),
                Some("120")
            ],
            row![
                Some("43"),
                Some("app"),
                Some("10.0.0.6:54321"),
                Some("app"),
                Some("Sleep"),
                Some("10"),
                None,
                None,
                None
            ],
        ],
    )
}

fn data_locks_rs() -> MetadataResultSet {
    table(
        &[
            "lock_source",
            "engine",
            "transaction_id",
            "thread_id",
            "schema_name",
            "relation_name",
            "partition_name",
            "index_name",
            "lock_type",
            "lock_mode",
            "lock_status",
            "lock_data",
            "requesting_thread_id",
            "blocking_thread_id",
            "blocking_transaction_id",
            "is_waiting",
        ],
        vec![row![
            Some("data_lock"),
            Some("INNODB"),
            Some("101"),
            Some("12"),
            Some("app"),
            Some("orders"),
            Some("p2024"),
            Some("PRIMARY"),
            Some("RECORD"),
            Some("X,REC_NOT_GAP"),
            Some("WAITING"),
            Some("1:2:3"),
            Some("12"),
            Some("13"),
            Some("102"),
            Some("1")
        ]],
    )
}

fn metadata_locks_rs() -> MetadataResultSet {
    table(
        &[
            "lock_source",
            "lock_type",
            "schema_name",
            "relation_name",
            "lock_mode",
            "lock_duration",
            "lock_status",
            "thread_id",
            "source",
        ],
        vec![row![
            Some("metadata_lock"),
            Some("TABLE"),
            Some("app"),
            Some("orders"),
            Some("SHARED_READ"),
            Some("TRANSACTION"),
            Some("GRANTED"),
            Some("14"),
            Some("mysqld")
        ]],
    )
}

fn query_observations_rs() -> MetadataResultSet {
    table(
        &[
            "schema_name",
            "query_fingerprint",
            "count_star",
            "sum_timer_wait",
            "avg_timer_wait",
            "min_timer_wait",
            "max_timer_wait",
            "sum_lock_time",
            "sum_errors",
            "sum_warnings",
            "sum_rows_affected",
            "sum_rows_sent",
            "sum_rows_examined",
            "sum_created_tmp_tables",
            "sum_created_tmp_disk_tables",
            "sum_select_scan",
            "sum_select_full_join",
            "sum_no_index_used",
            "sum_sort_rows",
            "first_seen",
            "last_seen",
        ],
        vec![row![
            Some("app"),
            Some("abc123digest"),
            Some("10"),
            Some("20000000000"),
            Some("2000000000"),
            Some("1000000000"),
            Some("5000000000"),
            Some("7000000"),
            Some("0"),
            Some("1"),
            Some("5"),
            Some("250"),
            Some("1000"),
            Some("3"),
            Some("1"),
            Some("4"),
            Some("2"),
            Some("1"),
            Some("50"),
            Some("2026-01-01 00:00:00"),
            Some("2026-01-02 00:00:00")
        ]],
    )
}

// ---------------------------------------------------------------------------
// Query plan tests
// ---------------------------------------------------------------------------

#[test]
fn supplemental_and_observability_query_plans_cover_mysql() {
    let req = IntrospectRequest::new(Dialect::Mysql)
        .with_schema("app")
        .with_relation("orders");

    let supplemental = supplemental_queries(&req);
    let kinds: Vec<_> = supplemental.iter().map(|query| query.kind).collect();
    for expected in [
        MetadataQueryKind::Routines,
        MetadataQueryKind::RoutineParameters,
        MetadataQueryKind::Partitions,
        MetadataQueryKind::ExtendedStatistics,
        MetadataQueryKind::Privileges,
        MetadataQueryKind::Tablespaces,
        MetadataQueryKind::Collations,
        MetadataQueryKind::CatalogObjects,
    ] {
        assert!(
            kinds.contains(&expected),
            "missing supplemental kind {expected:?}"
        );
    }
    for absent in [
        MetadataQueryKind::Sequences,
        MetadataQueryKind::Types,
        MetadataQueryKind::Extensions,
        MetadataQueryKind::Policies,
    ] {
        assert!(
            !kinds.contains(&absent),
            "MySQL should not emit {absent:?}"
        );
    }

    let all = introspection_queries(Dialect::Mysql, &req);
    assert!(all.len() > supplemental.len());
    for query in &supplemental {
        assert!(
            all.iter().any(|candidate| {
                candidate.kind == query.kind && candidate.sql == query.sql
            }),
            "introspection_queries did not include supplemental query {:?}",
            query.kind
        );
    }

    let partitions = supplemental
        .iter()
        .find(|query| query.kind == MetadataQueryKind::Partitions)
        .unwrap();
    assert!(!partitions.optional);
    assert!(partitions.sql.contains("TABLE_SCHEMA = 'app'"));
    assert!(partitions.sql.contains("TABLE_NAME = 'orders'"));
    assert!(partitions.sql.contains("PARTITION_NAME IS NOT NULL"));
    assert!(partitions.sql.contains("information_schema.PARTITIONS"));
    for column in [
        "PARTITION_METHOD",
        "PARTITION_EXPRESSION",
        "PARTITION_DESCRIPTION",
        "PARTITION_ORDINAL_POSITION",
        "TABLESPACE_NAME",
    ] {
        assert!(partitions.sql.contains(column), "partitions SQL missing {column}");
    }

    let parameters = supplemental
        .iter()
        .find(|query| query.kind == MetadataQueryKind::RoutineParameters)
        .unwrap();
    assert!(!parameters.optional);
    assert!(parameters.sql.contains("information_schema.PARAMETERS"));
    assert!(parameters.sql.contains("information_schema.ROUTINES"));
    assert!(parameters.sql.contains("SPECIFIC_NAME"));

    let extended_stats = supplemental
        .iter()
        .find(|query| query.kind == MetadataQueryKind::ExtendedStatistics)
        .unwrap();
    assert!(extended_stats.optional);
    assert!(extended_stats.sql.contains("information_schema.COLUMN_STATISTICS"));
    assert!(extended_stats.sql.contains("HISTOGRAM"));
    assert!(extended_stats.sql.contains("SCHEMA_NAME = 'app'"));
    assert!(extended_stats.sql.contains("TABLE_NAME = 'orders'"));

    let privileges = supplemental
        .iter()
        .find(|query| query.kind == MetadataQueryKind::Privileges)
        .unwrap();
    assert!(privileges.optional);
    for view in [
        "USER_PRIVILEGES",
        "SCHEMA_PRIVILEGES",
        "TABLE_PRIVILEGES",
        "COLUMN_PRIVILEGES",
    ] {
        assert!(privileges.sql.contains(view), "privileges SQL missing {view}");
    }
    assert!(privileges.sql.contains("TABLE_SCHEMA = 'app'"));
    assert!(privileges.sql.contains("TABLE_NAME = 'orders'"));

    let tablespaces: Vec<_> = supplemental
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::Tablespaces)
        .collect();
    assert!(tablespaces.iter().all(|query| query.optional));
    assert!(tablespaces
        .iter()
        .any(|query| query.sql.contains("information_schema.TABLESPACES")));
    assert!(tablespaces
        .iter()
        .any(|query| query.sql.contains("information_schema.INNODB_TABLESPACES")));

    let collations = supplemental
        .iter()
        .find(|query| query.kind == MetadataQueryKind::Collations)
        .unwrap();
    assert!(!collations.optional);
    assert!(collations.sql.contains("information_schema.COLLATIONS"));
    assert!(collations.sql.contains("information_schema.CHARACTER_SETS"));

    let catalog_objects: Vec<_> = supplemental
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::CatalogObjects)
        .collect();
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.EVENTS")));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.FILES") && query.optional));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.ENGINES")));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.KEY_COLUMN_USAGE")));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("ST_SPATIAL_REFERENCE_SYSTEMS")));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.KEYWORDS")));
    assert!(catalog_objects
        .iter()
        .any(|query| query.sql.contains("information_schema.PLUGINS")));

    let obs_queries = observability_queries(&req);
    let obs_kinds: Vec<_> = obs_queries.iter().map(|query| query.kind).collect();
    for expected in [
        MetadataQueryKind::ServerInfo,
        MetadataQueryKind::RelationObservations,
        MetadataQueryKind::IndexObservations,
        MetadataQueryKind::Settings,
        MetadataQueryKind::ServerStatus,
        MetadataQueryKind::Sessions,
        MetadataQueryKind::Locks,
        MetadataQueryKind::QueryObservations,
    ] {
        assert!(
            obs_kinds.contains(&expected),
            "missing observability kind {expected:?}"
        );
    }
    assert!(
        obs_queries.iter().all(|query| query.optional),
        "all performance_schema/SHOW observability queries should be optional"
    );

    let server_info = obs_queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::ServerInfo)
        .unwrap();
    for token in [
        "VERSION()",
        "CURRENT_USER()",
        "DATABASE()",
        "@@hostname",
        "@@version_comment",
    ] {
        assert!(server_info.sql.contains(token), "server info missing {token}");
    }

    let relation_obs = obs_queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::RelationObservations)
        .unwrap();
    assert!(relation_obs
        .sql
        .contains("performance_schema.table_io_waits_summary_by_table"));
    assert!(relation_obs.sql.contains("information_schema.TABLES"));
    assert!(relation_obs.sql.contains("OBJECT_SCHEMA = 'app'"));
    assert!(relation_obs.sql.contains("OBJECT_NAME = 'orders'"));
    assert!(relation_obs.sql.contains("SUM_TIMER_WAIT"));

    let index_obs = obs_queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::IndexObservations)
        .unwrap();
    assert!(index_obs
        .sql
        .contains("performance_schema.table_io_waits_summary_by_index_usage"));
    assert!(index_obs.sql.contains("INDEX_NAME"));
    assert!(index_obs.sql.contains("OBJECT_SCHEMA = 'app'"));

    let settings_queries: Vec<_> = obs_queries
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::Settings)
        .collect();
    assert!(settings_queries.iter().any(|query| {
        query.sql.contains("performance_schema.global_variables")
            && query.sql.contains("performance_schema.session_variables")
    }));
    assert!(settings_queries
        .iter()
        .any(|query| query.sql.contains("SHOW SESSION VARIABLES")));
    assert!(settings_queries
        .iter()
        .all(|query| !query.sql.contains("information_schema.GLOBAL_VARIABLES")));

    let status_queries: Vec<_> = obs_queries
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::ServerStatus)
        .collect();
    assert!(status_queries
        .iter()
        .any(|query| query.sql.contains("performance_schema.global_status")));
    assert!(status_queries
        .iter()
        .any(|query| query.sql.contains("SHOW GLOBAL STATUS")));
    assert!(status_queries
        .iter()
        .all(|query| !query.sql.contains("information_schema.GLOBAL_STATUS")));

    let sessions = obs_queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::Sessions)
        .unwrap();
    assert!(sessions.sql.contains("information_schema.PROCESSLIST"));
    assert!(sessions.sql.contains("MD5(INFO)"));
    assert!(sessions.sql.contains("DB = 'app'"));
    assert!(!sessions.sql.contains("INFO AS"));
    assert!(!sessions.sql.contains(" AS info,"));

    let lock_queries: Vec<_> = obs_queries
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::Locks)
        .collect();
    assert!(lock_queries
        .iter()
        .any(|query| query.sql.contains("performance_schema.data_locks")
            && query.sql.contains("data_lock_waits")));
    assert!(lock_queries
        .iter()
        .any(|query| query.sql.contains("performance_schema.metadata_locks")));

    let query_obs = obs_queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::QueryObservations)
        .unwrap();
    assert!(query_obs
        .sql
        .contains("performance_schema.events_statements_summary_by_digest"));
    assert!(query_obs.sql.contains("DIGEST AS query_fingerprint"));
    assert!(query_obs.sql.contains("SUM_ROWS_SENT"));
    assert!(query_obs.sql.contains("SUM_ROWS_EXAMINED"));
    assert!(query_obs.sql.contains("SUM_TIMER_WAIT"));
    assert!(!query_obs.sql.contains("DIGEST_TEXT"));
    assert!(!query_obs.sql.contains("QUERY_SAMPLE_TEXT"));
    assert!(!query_obs.sql.contains("SQL_TEXT"));
    assert!(query_obs.sql.contains("SCHEMA_NAME = 'app'"));
}

// ---------------------------------------------------------------------------
// Supplemental metadata decoding
// ---------------------------------------------------------------------------

#[test]
fn decodes_supplemental_mysql_catalog_objects() {
    let results = vec![
        (MetadataQueryKind::Routines, routines_rs()),
        (MetadataQueryKind::RoutineParameters, parameters_rs()),
        (MetadataQueryKind::Partitions, partitions_rs()),
        (MetadataQueryKind::ExtendedStatistics, extended_stats_rs()),
        (MetadataQueryKind::Tablespaces, tablespaces_rs()),
        (MetadataQueryKind::Tablespaces, innodb_tablespaces_rs()),
        (MetadataQueryKind::Privileges, privileges_rs()),
        (MetadataQueryKind::Collations, collations_rs()),
        (MetadataQueryKind::CatalogObjects, events_rs()),
        (MetadataQueryKind::CatalogObjects, engines_rs()),
        (MetadataQueryKind::CatalogObjects, files_rs()),
        (MetadataQueryKind::CatalogObjects, kcu_rs()),
        (MetadataQueryKind::CatalogObjects, spatial_rs()),
        (MetadataQueryKind::CatalogObjects, keywords_rs()),
        (MetadataQueryKind::CatalogObjects, plugins_rs()),
        (MetadataQueryKind::CatalogObjects, role_table_grant_rs()),
    ];
    let mut snapshot = MetadataSnapshot::new(Dialect::Mysql);
    decode_supplemental(Dialect::Mysql, &mut snapshot, &results).expect("decode supplemental");

    // Routines + parameters -------------------------------------------------
    assert_eq!(snapshot.routines.len(), 2);
    let function: &RoutineMetadata = snapshot
        .routines
        .iter()
        .find(|routine| routine.name.name == "calculate_tax")
        .unwrap();
    assert_eq!(function.kind, RoutineKind::Function);
    assert_eq!(function.name.schema.as_deref(), Some("app"));
    assert_eq!(function.language.as_deref(), Some("SQL"));
    assert_eq!(function.deterministic, Some(true));
    assert_eq!(function.security_definer, Some(true));
    assert_eq!(function.comment.as_deref(), Some("Compute tax"));
    assert_eq!(
        function.definition.as_deref(),
        Some("BEGIN RETURN p_amount * p_rate; END")
    );
    assert_eq!(function.return_type.as_deref(), Some("decimal(10,2)"));
    assert_eq!(
        function.arguments.as_deref(),
        Some("IN p_amount decimal(10,2), IN p_rate decimal(5,4)")
    );
    assert_eq!(
        function.arg_types,
        vec!["decimal(10,2)".to_string(), "decimal(5,4)".to_string()]
    );
    assert_mysql_attrs(&function.dialect_attrs, "function routine");
    assert_eq!(
        function.dialect_attrs.get("mysql.sql_data_access"),
        Some(&MetaValue::Text("READS SQL DATA".into()))
    );
    assert_eq!(
        function.dialect_attrs.get("mysql.security_type"),
        Some(&MetaValue::Text("DEFINER".into()))
    );
    assert_eq!(
        function.dialect_attrs.get("mysql.definer"),
        Some(&MetaValue::Text("root@localhost".into()))
    );
    assert_eq!(
        function.dialect_attrs.get("mysql.specific_name"),
        Some(&MetaValue::Text("calculate_tax".into()))
    );
    match function.dialect_attrs.get("mysql.parameters") {
        Some(MetaValue::List(parameters)) => assert_eq!(parameters.len(), 2),
        other => panic!("expected mysql.parameters list, got {other:?}"),
    }

    let procedure: &RoutineMetadata = snapshot
        .routines
        .iter()
        .find(|routine| routine.name.name == "rebuild_cache")
        .unwrap();
    assert_eq!(procedure.kind, RoutineKind::Procedure);
    assert_eq!(procedure.deterministic, Some(false));
    assert_eq!(procedure.security_definer, Some(false));
    assert_eq!(procedure.arg_types, vec!["int".to_string()]);
    assert_eq!(procedure.arguments.as_deref(), Some("INOUT p_count int"));
    assert_mysql_attrs(&procedure.dialect_attrs, "procedure routine");

    // Partitions ------------------------------------------------------------
    assert_eq!(snapshot.partitions.len(), 3);
    let p2024: &PartitionMetadata = snapshot
        .partitions
        .iter()
        .find(|partition| partition.child.name == "p2024")
        .unwrap();
    assert_eq!(p2024.parent, ObjectName::qualified("app", "orders"));
    assert_eq!(p2024.child, ObjectName::qualified("app", "p2024"));
    assert_eq!(p2024.strategy.as_deref(), Some("RANGE"));
    assert_eq!(p2024.expression.as_deref(), Some("YEAR(created_at)"));
    assert_eq!(p2024.bound.as_deref(), Some("2024"));
    assert!(!p2024.is_default);
    assert_eq!(p2024.position, Some(1));
    assert_eq!(p2024.tablespace.as_deref(), Some("ts_2024"));
    assert_mysql_attrs(&p2024.dialect_attrs, "partition p2024");
    assert_eq!(
        p2024.dialect_attrs.get("mysql.partition_method"),
        Some(&MetaValue::Text("RANGE".into()))
    );
    assert_eq!(
        p2024.dialect_attrs.get("mysql.table_rows"),
        Some(&MetaValue::Int(1000))
    );
    assert_eq!(
        p2024.dialect_attrs.get("mysql.data_length"),
        Some(&MetaValue::Int(65536))
    );
    assert_eq!(
        p2024.dialect_attrs.get("mysql.is_subpartition"),
        Some(&MetaValue::Bool(false))
    );

    let pmax: &PartitionMetadata = snapshot
        .partitions
        .iter()
        .find(|partition| partition.child.name == "pmax")
        .unwrap();
    assert!(pmax.is_default);
    assert_eq!(pmax.bound.as_deref(), Some("MAXVALUE"));
    assert_eq!(pmax.position, Some(2));
    assert_eq!(
        pmax.dialect_attrs.get("mysql.is_default"),
        Some(&MetaValue::Bool(true))
    );

    let subpartition: &PartitionMetadata = snapshot
        .partitions
        .iter()
        .find(|partition| partition.child.name == "sp0")
        .unwrap();
    assert_eq!(subpartition.parent, ObjectName::qualified("app", "p2024"));
    assert_eq!(subpartition.child, ObjectName::qualified("app", "sp0"));
    assert_eq!(subpartition.strategy.as_deref(), Some("HASH"));
    assert_eq!(
        subpartition.expression.as_deref(),
        Some("HASH(created_at)")
    );
    assert_mysql_attrs(&subpartition.dialect_attrs, "subpartition sp0");
    assert_eq!(
        subpartition.dialect_attrs.get("mysql.is_subpartition"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        subpartition.dialect_attrs.get("mysql.partition_name"),
        Some(&MetaValue::Text("p2024".into()))
    );

    // Extended statistics (column histograms) --------------------------------
    assert_eq!(snapshot.extended_statistics.len(), 1);
    let histogram = &snapshot.extended_statistics[0];
    assert_eq!(histogram.name, "amount");
    assert_eq!(histogram.relation, ObjectName::qualified("app", "orders"));
    assert_eq!(histogram.kinds, vec!["histogram".to_string()]);
    assert_eq!(histogram.expressions, vec!["amount".to_string()]);
    assert!(histogram
        .definition
        .as_deref()
        .is_some_and(|value| value.contains("equi-height")));
    assert_mysql_attrs(&histogram.dialect_attrs, "extended statistics");
    assert!(histogram
        .dialect_attrs
        .get("mysql.histogram_json")
        .and_then(MetaValue::as_text)
        .is_some_and(|value| value.contains("buckets")));

    // Tablespaces -----------------------------------------------------------
    assert_eq!(snapshot.tablespaces.len(), 2);
    let ts_2024: &TablespaceMetadata = snapshot
        .tablespaces
        .iter()
        .find(|tablespace| tablespace.name == "ts_2024")
        .unwrap();
    assert_eq!(ts_2024.size_bytes, Some(4_194_304));
    assert_eq!(ts_2024.comment.as_deref(), Some("warm tablespace"));
    assert_mysql_attrs(&ts_2024.dialect_attrs, "tablespace ts_2024");
    assert_eq!(
        ts_2024.dialect_attrs.get("mysql.engine"),
        Some(&MetaValue::Text("InnoDB".into()))
    );
    assert_eq!(
        ts_2024.dialect_attrs.get("mysql.tablespace_type"),
        Some(&MetaValue::Text("GENERAL".into()))
    );
    assert_eq!(
        ts_2024.dialect_attrs.get("mysql.extent_size"),
        Some(&MetaValue::Int(1_048_576))
    );
    assert_eq!(
        ts_2024.dialect_attrs.get("mysql.tablespace_source"),
        Some(&MetaValue::Text("tablespaces".into()))
    );

    let innodb_ts: &TablespaceMetadata = snapshot
        .tablespaces
        .iter()
        .find(|tablespace| tablespace.name == "app/orders")
        .unwrap();
    assert_eq!(innodb_ts.size_bytes, Some(98_304));
    assert_mysql_attrs(&innodb_ts.dialect_attrs, "innodb tablespace");
    assert_eq!(
        innodb_ts.dialect_attrs.get("mysql.space_id"),
        Some(&MetaValue::Int(42))
    );
    assert_eq!(
        innodb_ts.dialect_attrs.get("mysql.space_type"),
        Some(&MetaValue::Text("Single".into()))
    );
    assert_eq!(
        innodb_ts.dialect_attrs.get("mysql.file_size"),
        Some(&MetaValue::Int(98_304))
    );
    assert_eq!(
        innodb_ts.dialect_attrs.get("mysql.encryption"),
        Some(&MetaValue::Text("N".into()))
    );

    // Privileges ------------------------------------------------------------
    assert_eq!(snapshot.privileges.len(), 4);
    for privilege in &snapshot.privileges {
        assert_mysql_attrs(&privilege.dialect_attrs, "privilege");
        assert!(privilege.object_kind.is_some());
    }
    let user_priv: &PrivilegeMetadata = snapshot
        .privileges
        .iter()
        .find(|privilege| privilege.object_kind.as_deref() == Some("user"))
        .unwrap();
    assert_eq!(user_priv.grantee.as_deref(), Some("'root'@'localhost'"));
    assert_eq!(user_priv.privilege, "SELECT");
    assert_eq!(user_priv.grantable, Some(true));
    assert_eq!(user_priv.object.name, "*");
    assert_eq!(user_priv.object.schema, None);
    assert_eq!(
        user_priv.dialect_attrs.get("mysql.privilege_level"),
        Some(&MetaValue::Text("user".into()))
    );

    let schema_priv = snapshot
        .privileges
        .iter()
        .find(|privilege| privilege.object_kind.as_deref() == Some("schema"))
        .unwrap();
    assert_eq!(
        schema_priv.object,
        ObjectName::full(Some("def"), Some("app"), "*")
    );
    assert_eq!(schema_priv.privilege, "DELETE");
    assert_eq!(schema_priv.grantable, Some(false));

    let table_priv = snapshot
        .privileges
        .iter()
        .find(|privilege| privilege.object_kind.as_deref() == Some("table"))
        .unwrap();
    assert_eq!(
        table_priv.object,
        ObjectName::full(Some("def"), Some("app"), "orders")
    );
    assert_eq!(table_priv.privilege, "INSERT");
    assert_eq!(table_priv.grantable, Some(true));

    let column_priv = snapshot
        .privileges
        .iter()
        .find(|privilege| privilege.object_kind.as_deref() == Some("column"))
        .unwrap();
    assert_eq!(
        column_priv.object,
        ObjectName::full(Some("def"), Some("app"), "orders")
    );
    assert_eq!(column_priv.privilege, "SELECT");
    assert_eq!(
        column_priv.dialect_attrs.get("mysql.column_name"),
        Some(&MetaValue::Text("amount".into()))
    );

    // Collations / character sets ------------------------------------------
    let collation = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "collation")
        .expect("collation object");
    assert_catalog_object_shape(collation);
    assert_eq!(collation.name.name, "utf8mb4_general_ci");
    assert_eq!(collation.parent, Some(ObjectName::simple("utf8mb4")));
    assert_eq!(
        collation.attributes.get("mysql.character_set_name"),
        Some(&MetaValue::Text("utf8mb4".into()))
    );
    assert_eq!(
        collation.attributes.get("mysql.collation_id"),
        Some(&MetaValue::Int(45))
    );
    assert_eq!(
        collation.attributes.get("mysql.is_default"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        collation.attributes.get("mysql.is_compiled"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        collation.attributes.get("mysql.sortlen"),
        Some(&MetaValue::Int(1))
    );
    assert_eq!(
        collation.attributes.get("mysql.pad_attribute"),
        Some(&MetaValue::Text("PAD SPACE".into()))
    );

    let charset = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "charset")
        .expect("charset object");
    assert_catalog_object_shape(charset);
    assert_eq!(charset.name.name, "utf8mb4");
    assert_eq!(charset.definition.as_deref(), Some("UTF-8 Unicode"));
    assert_eq!(
        charset.attributes.get("mysql.default_collation"),
        Some(&MetaValue::Text("utf8mb4_0900_ai_ci".into()))
    );
    assert_eq!(
        charset.attributes.get("mysql.maxlen"),
        Some(&MetaValue::Int(4))
    );

    // Events ----------------------------------------------------------------
    let event = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "event")
        .expect("event object");
    assert_catalog_object_shape(event);
    assert_eq!(event.name, ObjectName::qualified("app", "nightly_cleanup"));
    assert_eq!(event.parent, Some(ObjectName::simple("app")));
    assert_eq!(
        event.definition.as_deref(),
        Some("DELETE FROM app.staging WHERE created_at < NOW() - INTERVAL 7 DAY")
    );
    assert_eq!(
        event.attributes.get("mysql.status"),
        Some(&MetaValue::Text("ENABLED".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.event_type"),
        Some(&MetaValue::Text("RECURRING".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.interval_value"),
        Some(&MetaValue::Text("1".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.interval_field"),
        Some(&MetaValue::Text("DAY".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.schedule"),
        Some(&MetaValue::Text("EVERY 1 DAY".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.definer"),
        Some(&MetaValue::Text("root@localhost".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.on_completion"),
        Some(&MetaValue::Text("PRESERVE".into()))
    );
    assert_eq!(
        event.attributes.get("mysql.originator"),
        Some(&MetaValue::Int(7))
    );

    // Tablespace files ------------------------------------------------------
    let file = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "tablespace_file")
        .expect("file object");
    assert_catalog_object_shape(file);
    assert_eq!(file.name.name, "./ibdata1");
    assert_eq!(file.name.schema.as_deref(), Some("app/orders"));
    assert_eq!(file.parent, Some(ObjectName::simple("app/orders")));
    assert_eq!(
        file.attributes.get("mysql.file_id"),
        Some(&MetaValue::Int(1))
    );
    assert_eq!(
        file.attributes.get("mysql.file_type"),
        Some(&MetaValue::Text("TABLESPACE".into()))
    );
    assert_eq!(
        file.attributes.get("mysql.tablespace_name"),
        Some(&MetaValue::Text("app/orders".into()))
    );
    assert_eq!(
        file.attributes.get("mysql.data_length"),
        Some(&MetaValue::Int(262_144))
    );
    assert_eq!(
        file.attributes.get("mysql.total_extents"),
        Some(&MetaValue::Int(12))
    );
    assert_eq!(
        file.attributes.get("mysql.status"),
        Some(&MetaValue::Text("Normal".into()))
    );

    // Engines / spatial / keywords / plugins / KCU / role grant ------------
    let engine = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "engine")
        .expect("engine object");
    assert_catalog_object_shape(engine);
    assert_eq!(engine.name.name, "InnoDB");
    assert_eq!(
        engine.attributes.get("mysql.support"),
        Some(&MetaValue::Text("DEFAULT".into()))
    );
    assert_eq!(
        engine.attributes.get("mysql.transactions"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        engine.attributes.get("mysql.xa"),
        Some(&MetaValue::Bool(false))
    );
    assert_eq!(
        engine.attributes.get("mysql.savepoints"),
        Some(&MetaValue::Bool(true))
    );

    let spatial = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "spatial_reference_system")
        .expect("spatial object");
    assert_catalog_object_shape(spatial);
    assert_eq!(spatial.name.name, "WGS 84");
    assert_eq!(
        spatial.attributes.get("mysql.srs_id"),
        Some(&MetaValue::Int(4326))
    );
    assert_eq!(
        spatial.attributes.get("mysql.organization"),
        Some(&MetaValue::Text("EPSG".into()))
    );
    assert_eq!(
        spatial.attributes.get("mysql.organization_coordsys_id"),
        Some(&MetaValue::Int(4326))
    );

    let keyword = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "keyword")
        .expect("keyword object");
    assert_catalog_object_shape(keyword);
    assert_eq!(keyword.name.name, "SELECT");
    assert_eq!(
        keyword.attributes.get("mysql.reserved"),
        Some(&MetaValue::Bool(true))
    );

    let plugin = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "plugin")
        .expect("plugin object");
    assert_catalog_object_shape(plugin);
    assert_eq!(plugin.name.name, "InnoDB");
    assert_eq!(
        plugin.attributes.get("mysql.status"),
        Some(&MetaValue::Text("ACTIVE".into()))
    );
    assert_eq!(
        plugin.attributes.get("mysql.plugin_type"),
        Some(&MetaValue::Text("STORAGE ENGINE".into()))
    );

    let kcu = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "key_column_usage")
        .expect("kcu object");
    assert_catalog_object_shape(kcu);
    assert_eq!(kcu.name, ObjectName::qualified("app", "orders"));
    assert_eq!(
        kcu.attributes.get("mysql.column_name"),
        Some(&MetaValue::Text("customer_id".into()))
    );
    assert_eq!(
        kcu.attributes.get("mysql.ordinal_position"),
        Some(&MetaValue::Int(1))
    );
    assert_eq!(
        kcu.attributes.get("mysql.position_in_unique_constraint"),
        Some(&MetaValue::Int(1))
    );
    assert_eq!(
        kcu.attributes.get("mysql.ref_table_name"),
        Some(&MetaValue::Text("customers".into()))
    );
    assert_eq!(
        kcu.attributes.get("mysql.ref_column_name"),
        Some(&MetaValue::Text("id".into()))
    );

    let role_grant = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "role_table_grant")
        .expect("role table grant object");
    assert_catalog_object_shape(role_grant);
    assert_eq!(
        role_grant.attributes.get("mysql.grantee"),
        Some(&MetaValue::Text("'role_r'@'%'".into()))
    );
    assert_eq!(
        role_grant.attributes.get("mysql.privilege_type"),
        Some(&MetaValue::Text("SELECT".into()))
    );
    assert_eq!(
        role_grant.attributes.get("mysql.is_grantable"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        role_grant.attributes.get("mysql.table_name"),
        Some(&MetaValue::Text("orders".into()))
    );

    for object in &snapshot.catalog_objects {
        assert_catalog_object_shape(object);
    }
    assert!(
        !snapshot.dialect_attributes.is_empty(),
        "dialect-wide MySQL objects should also be mirrored into dialect_attributes"
    );
    for object in &snapshot.dialect_attributes {
        assert_catalog_object_shape(object);
    }
    assert!(snapshot
        .dialect_attributes
        .iter()
        .any(|object| object.kind == "engine"));
    assert!(snapshot
        .dialect_attributes
        .iter()
        .any(|object| object.kind == "collation"));
}

#[test]
fn introspect_mysql_closes_supplemental_queries_and_skips_optional_failures() {
    let mut seen = Vec::new();
    let mut executor = |query: &dendro_parse::meta::MetadataQuery| {
        seen.push((query.kind, query.sql.clone()));
        match query.kind {
            MetadataQueryKind::Routines => Ok(routines_rs()),
            MetadataQueryKind::RoutineParameters => Ok(parameters_rs()),
            MetadataQueryKind::Partitions => Ok(partitions_rs()),
            MetadataQueryKind::ExtendedStatistics => Ok(extended_stats_rs()),
            MetadataQueryKind::Privileges => Ok(privileges_rs()),
            MetadataQueryKind::Tablespaces => {
                if query.sql.contains("INNODB_TABLESPACES") {
                    Ok(innodb_tablespaces_rs())
                } else {
                    Ok(tablespaces_rs())
                }
            }
            MetadataQueryKind::Collations => Ok(collations_rs()),
            MetadataQueryKind::CatalogObjects => {
                if query.sql.contains("information_schema.EVENTS") {
                    Ok(events_rs())
                } else if query.sql.contains("information_schema.FILES") {
                    Err(MetaError::new("simulated PROCESS privilege failure"))
                } else if query.sql.contains("information_schema.ENGINES") {
                    Ok(engines_rs())
                } else if query.sql.contains("information_schema.KEY_COLUMN_USAGE") {
                    Ok(kcu_rs())
                } else if query.sql.contains("ST_SPATIAL_REFERENCE_SYSTEMS") {
                    Ok(spatial_rs())
                } else if query.sql.contains("information_schema.KEYWORDS") {
                    Ok(keywords_rs())
                } else if query.sql.contains("information_schema.PLUGINS") {
                    Ok(plugins_rs())
                } else if query.sql.contains("ROLE_TABLE_GRANTS") {
                    Ok(role_table_grant_rs())
                } else {
                    Ok(MetadataResultSet::empty())
                }
            }
            _ => Ok(MetadataResultSet::empty()),
        }
    };

    let request = IntrospectRequest::new(Dialect::Mysql).with_schema("app");
    let snapshot = dendro_parse::meta::introspect(&mut executor, &request)
        .expect("introspection tolerates optional failures");

    assert_eq!(snapshot.dialect, Dialect::Mysql);
    assert_eq!(snapshot.routines.len(), 2);
    assert_eq!(snapshot.partitions.len(), 3);
    assert_eq!(snapshot.extended_statistics.len(), 1);
    assert_eq!(snapshot.privileges.len(), 4);
    assert_eq!(snapshot.tablespaces.len(), 2);
    assert!(snapshot
        .catalog_objects
        .iter()
        .any(|object| object.kind == "event"));
    assert!(snapshot
        .catalog_objects
        .iter()
        .all(|object| object.kind != "tablespace_file"));

    for kind in [
        MetadataQueryKind::Routines,
        MetadataQueryKind::RoutineParameters,
        MetadataQueryKind::Partitions,
        MetadataQueryKind::ExtendedStatistics,
        MetadataQueryKind::Privileges,
        MetadataQueryKind::Tablespaces,
        MetadataQueryKind::Collations,
        MetadataQueryKind::CatalogObjects,
    ] {
        assert!(
            seen.iter().any(|(seen_kind, _)| *seen_kind == kind),
            "executor did not receive supplemental kind {kind:?}"
        );
    }
    assert!(seen
        .iter()
        .any(|(kind, sql)| *kind == MetadataQueryKind::CatalogObjects
            && sql.contains("information_schema.FILES")));
    assert!(seen
        .iter()
        .any(|(kind, sql)| *kind == MetadataQueryKind::CatalogObjects
            && sql.contains("ROLE_TABLE_GRANTS")));
}

// ---------------------------------------------------------------------------
// Observability decoding tests
// ---------------------------------------------------------------------------

#[test]
fn decodes_mysql_observability_families() {
    let results = vec![
        (MetadataQueryKind::ServerInfo, server_info_rs()),
        (
            MetadataQueryKind::RelationObservations,
            relation_observations_rs(),
        ),
        (
            MetadataQueryKind::IndexObservations,
            index_observations_rs(),
        ),
        (MetadataQueryKind::Settings, settings_perf_rs()),
        (MetadataQueryKind::Settings, settings_show_rs()),
        (MetadataQueryKind::ServerStatus, server_status_perf_rs()),
        (MetadataQueryKind::ServerStatus, server_status_show_rs()),
        (MetadataQueryKind::Sessions, sessions_rs()),
        (MetadataQueryKind::Locks, data_locks_rs()),
        (MetadataQueryKind::Locks, metadata_locks_rs()),
        (MetadataQueryKind::QueryObservations, query_observations_rs()),
    ];
    let obs = decode_observability(Dialect::Mysql, &results).expect("decode observability");

    let capabilities = obs.capabilities();
    assert_eq!(capabilities.server_version.as_deref(), Some("8.0.46"));
    assert!(capabilities.runtime_relation_stats);
    assert!(capabilities.runtime_index_stats);
    assert!(capabilities.server_settings);
    assert!(capabilities.server_status);
    assert!(capabilities.sessions_activity);
    assert!(capabilities.locks);
    assert!(capabilities.statement_stats);
    assert!(!capabilities.execution_profiles);
    assert!(!capabilities.query_feedback);
    assert!(!capabilities.explain_estimates);
    assert!(!capabilities.explain_analyze);

    // ServerInfo + settings ------------------------------------------------
    let settings = obs.settings();
    assert_mysql_attr_map(&settings, "settings");
    assert_eq!(
        settings.get("mysql.version").map(String::as_str),
        Some("8.0.46")
    );
    assert_eq!(
        settings.get("mysql.current_user").map(String::as_str),
        Some("app@%")
    );
    assert_eq!(
        settings.get("mysql.current_database").map(String::as_str),
        Some("app")
    );
    assert_eq!(
        settings.get("mysql.hostname").map(String::as_str),
        Some("db1")
    );
    assert_eq!(
        settings.get("mysql.sql_mode").map(String::as_str),
        Some("STRICT_TRANS_TABLES")
    );
    assert_eq!(
        settings.get("mysql.max_connections").map(String::as_str),
        Some("151")
    );
    assert_eq!(
        settings.get("mysql.read_only").map(String::as_str),
        Some("ON")
    );

    // Server status --------------------------------------------------------
    let status = obs.server_status();
    assert_mysql_attr_map(&status, "server status");
    assert_eq!(
        status.get("mysql.uptime").map(String::as_str),
        Some("3600")
    );
    assert_eq!(
        status.get("mysql.threads_connected").map(String::as_str),
        Some("5")
    );
    assert_eq!(
        status.get("mysql.questions").map(String::as_str),
        Some("100")
    );
    assert_eq!(
        status.get("mysql.slow_queries").map(String::as_str),
        Some("2")
    );

    // Relations ------------------------------------------------------------
    let relations = obs.relations();
    assert_eq!(relations.len(), 1);
    let relation = obs
        .relation(&ObjectName::qualified("app", "orders"))
        .expect("relation observation");
    assert_eq!(relation, relations[0]);
    assert_eq!(relation.estimated_rows, Some(1500));
    assert_eq!(relation.inserts, Some(100));
    assert_eq!(relation.updates, Some(500));
    assert_eq!(relation.deletes, Some(200));
    assert_eq!(relation.sequential_scans, Some(1200));
    assert_eq!(relation.sequential_tuples_read, Some(1200));
    assert_mysql_attr_map(&relation.extra, "relation extra");
    assert_eq!(
        relation.extra.get("mysql.count_star").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        relation
            .extra
            .get("mysql.sum_timer_wait_us")
            .map(String::as_str),
        Some("123456")
    );
    assert_eq!(
        relation
            .extra
            .get("mysql.sum_timer_wait_ms")
            .map(String::as_str),
        Some("123")
    );
    assert_eq!(
        relation
            .extra
            .get("mysql.avg_timer_wait_us")
            .map(String::as_str),
        Some("1")
    );
    assert_eq!(
        relation
            .extra
            .get("mysql.max_timer_wait_us")
            .map(String::as_str),
        Some("50")
    );
    assert_eq!(
        relation
            .extra
            .get("mysql.sum_timer_write_us")
            .map(String::as_str),
        Some("6")
    );
    assert_eq!(
        relation.extra.get("mysql.engine").map(String::as_str),
        Some("InnoDB")
    );
    assert_eq!(
        relation.extra.get("mysql.table_rows").map(String::as_str),
        Some("1500")
    );
    assert_eq!(
        relation.extra.get("mysql.data_length").map(String::as_str),
        Some("262144")
    );

    // Indexes --------------------------------------------------------------
    let indexes = obs.indexes();
    assert_eq!(indexes.len(), 1);
    let index = obs
        .index(&ObjectName::qualified("app", "orders"), "idx_created")
        .expect("index observation");
    assert_eq!(index, indexes[0]);
    assert_eq!(index.scans, Some(300));
    assert_eq!(index.tuples_read, Some(280));
    assert_eq!(index.tuples_fetched, Some(280));
    assert_mysql_attr_map(&index.extra, "index extra");
    assert_eq!(
        index.extra.get("mysql.count_star").map(String::as_str),
        Some("300")
    );
    assert_eq!(
        index.extra.get("mysql.sum_timer_wait_us").map(String::as_str),
        Some("5000")
    );
    assert_eq!(
        index.extra.get("mysql.sum_timer_wait_ms").map(String::as_str),
        Some("5")
    );
    assert_eq!(
        index.extra.get("mysql.max_timer_wait_us").map(String::as_str),
        Some("20")
    );
    assert_eq!(
        index
            .extra
            .get("mysql.sum_timer_read_us")
            .map(String::as_str),
        Some("3000")
    );

    // Sessions -------------------------------------------------------------
    let sessions = obs.sessions();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0].session_id, "42");
    assert_eq!(sessions[0].user.as_deref(), Some("app"));
    assert_eq!(sessions[0].database.as_deref(), Some("app"));
    assert_eq!(sessions[0].state.as_deref(), Some("Sending data"));
    assert_eq!(
        sessions[0].query_fingerprint.as_deref(),
        Some("900150983cd24fb0d6963f7d28e17f72")
    );
    assert_eq!(sessions[0].elapsed_ms, Some(2000.0));
    assert_eq!(sessions[0].client_addr.as_deref(), Some("10.0.0.5:54321"));
    assert_mysql_attr_map(&sessions[0].extra, "session extra");
    assert_eq!(
        sessions[0].extra.get("mysql.command").map(String::as_str),
        Some("Query")
    );
    assert_eq!(
        sessions[0].extra.get("mysql.time_seconds").map(String::as_str),
        Some("2")
    );
    assert_eq!(
        sessions[0].extra.get("mysql.info_length").map(String::as_str),
        Some("120")
    );
    assert_eq!(sessions[1].session_id, "43");
    assert_eq!(sessions[1].state.as_deref(), Some("Sleep"));
    assert_eq!(sessions[1].query_fingerprint, None);
    assert_eq!(sessions[1].elapsed_ms, Some(10000.0));

    // Locks ----------------------------------------------------------------
    let locks = obs.locks();
    assert_eq!(locks.len(), 2);
    let data_lock = &locks[0];
    assert_eq!(data_lock.lock_type.as_deref(), Some("RECORD"));
    assert_eq!(data_lock.database.as_deref(), Some("app"));
    assert_eq!(
        data_lock.relation,
        Some(ObjectName::qualified("app", "orders"))
    );
    assert_eq!(data_lock.mode.as_deref(), Some("X,REC_NOT_GAP"));
    assert_eq!(data_lock.granted, Some(false));
    assert_eq!(data_lock.holder.as_deref(), Some("13"));
    assert_eq!(data_lock.waiter.as_deref(), Some("12"));
    assert_mysql_attr_map(&data_lock.extra, "data lock extra");
    assert_eq!(
        data_lock.extra.get("mysql.lock_source").map(String::as_str),
        Some("data_lock")
    );
    assert_eq!(
        data_lock.extra.get("mysql.engine").map(String::as_str),
        Some("INNODB")
    );
    assert_eq!(
        data_lock.extra.get("mysql.lock_status").map(String::as_str),
        Some("WAITING")
    );
    assert_eq!(
        data_lock.extra.get("mysql.lock_data").map(String::as_str),
        Some("1:2:3")
    );
    assert_eq!(
        data_lock.extra.get("mysql.index_name").map(String::as_str),
        Some("PRIMARY")
    );
    assert_eq!(
        data_lock
            .extra
            .get("mysql.blocking_transaction_id")
            .map(String::as_str),
        Some("102")
    );
    assert_eq!(
        data_lock.extra.get("mysql.is_waiting").map(String::as_str),
        Some("true")
    );

    let metadata_lock = &locks[1];
    assert_eq!(metadata_lock.lock_type.as_deref(), Some("TABLE"));
    assert_eq!(metadata_lock.mode.as_deref(), Some("SHARED_READ"));
    assert_eq!(metadata_lock.granted, Some(true));
    assert_eq!(metadata_lock.holder.as_deref(), Some("14"));
    assert_eq!(metadata_lock.waiter, None);
    assert_eq!(
        metadata_lock
            .extra
            .get("mysql.lock_source")
            .map(String::as_str),
        Some("metadata_lock")
    );
    assert_eq!(
        metadata_lock
            .extra
            .get("mysql.lock_duration")
            .map(String::as_str),
        Some("TRANSACTION")
    );
    assert_eq!(
        metadata_lock.extra.get("mysql.source").map(String::as_str),
        Some("mysqld")
    );

    // Query digest observations -------------------------------------------
    let queries = obs.query_observations();
    assert_eq!(queries.len(), 1);
    let query = obs
        .query_observation_by_fingerprint("abc123digest")
        .expect("query observation by fingerprint");
    assert_eq!(query, queries[0]);
    assert_eq!(query.query_fingerprint.as_deref(), Some("abc123digest"));
    assert_eq!(query.database.as_deref(), Some("app"));
    assert_eq!(query.calls, Some(10));
    assert_eq!(query.actual_rows, Some(250));
    assert_eq!(query.total_rows, Some(1000));
    assert_eq!(query.actual_elapsed_us, Some(20_000));
    assert_eq!(query.mean_elapsed_us, Some(2_000));
    assert_eq!(
        query.observed_at.as_deref(),
        Some("2026-01-02 00:00:00")
    );
    assert_mysql_attr_map(&query.extra, "query extra");
    assert_eq!(
        query.extra.get("mysql.schema_name").map(String::as_str),
        Some("app")
    );
    assert_eq!(
        query.extra.get("mysql.count_star").map(String::as_str),
        Some("10")
    );
    assert_eq!(
        query.extra.get("mysql.sum_rows_sent").map(String::as_str),
        Some("250")
    );
    assert_eq!(
        query
            .extra
            .get("mysql.sum_rows_examined")
            .map(String::as_str),
        Some("1000")
    );
    assert_eq!(
        query
            .extra
            .get("mysql.sum_rows_affected")
            .map(String::as_str),
        Some("5")
    );
    assert_eq!(
        query
            .extra
            .get("mysql.sum_created_tmp_tables")
            .map(String::as_str),
        Some("3")
    );
    assert_eq!(
        query
            .extra
            .get("mysql.sum_created_tmp_disk_tables")
            .map(String::as_str),
        Some("1")
    );
    assert_eq!(
        query.extra.get("mysql.sum_timer_wait_us").map(String::as_str),
        Some("20000")
    );
    assert_eq!(
        query.extra.get("mysql.sum_timer_wait_ms").map(String::as_str),
        Some("20")
    );
    assert_eq!(
        query.extra.get("mysql.avg_timer_wait_us").map(String::as_str),
        Some("2000")
    );
    assert_eq!(
        query.extra.get("mysql.sum_lock_time_us").map(String::as_str),
        Some("7")
    );
    assert_eq!(
        query.extra.get("mysql.first_seen").map(String::as_str),
        Some("2026-01-01 00:00:00")
    );
}

#[test]
fn sessions_md5_fallback_never_keeps_raw_sql_text() {
    let raw_sql = "SELECT * FROM orders";
    let sessions = table(
        &["ID", "USER", "HOST", "DB", "COMMAND", "TIME", "STATE", "INFO"],
        vec![row![
            Some("7"),
            Some("app"),
            Some("db1:3306"),
            Some("app"),
            Some("Query"),
            Some("3"),
            Some("Sending data"),
            Some(raw_sql)
        ]],
    );
    let results = vec![(MetadataQueryKind::Sessions, sessions)];
    let obs = decode_observability(Dialect::Mysql, &results).expect("decode sessions");
    let sessions = obs.sessions();
    assert_eq!(sessions.len(), 1);
    let session = &sessions[0];
    assert_eq!(session.session_id, "7");
    assert_eq!(session.elapsed_ms, Some(3000.0));
    assert_eq!(
        session.query_fingerprint.as_deref(),
        Some("8c1529230b2aa0365a5756eebed1ecd2")
    );
    assert_ne!(session.query_fingerprint.as_deref(), Some(raw_sql));
    assert_mysql_attr_map(&session.extra, "raw fallback session extra");
    assert!(session
        .extra
        .values()
        .all(|value| !value.contains("SELECT * FROM orders")));
}

#[test]
fn collect_observability_runs_all_families_and_tolerates_performance_schema_off() {
    // First: all families succeed.
    let mut seen_sql = Vec::new();
    let mut executor = |query: &dendro_parse::meta::MetadataQuery| {
        seen_sql.push(query.sql.clone());
        match query.kind {
            MetadataQueryKind::ServerInfo => Ok(server_info_rs()),
            MetadataQueryKind::RelationObservations => Ok(relation_observations_rs()),
            MetadataQueryKind::IndexObservations => Ok(index_observations_rs()),
            MetadataQueryKind::Settings => {
                if query.sql.starts_with("SHOW") {
                    Ok(MetadataResultSet::empty())
                } else {
                    Ok(settings_perf_rs())
                }
            }
            MetadataQueryKind::ServerStatus => {
                if query.sql.starts_with("SHOW") {
                    Ok(MetadataResultSet::empty())
                } else {
                    Ok(server_status_perf_rs())
                }
            }
            MetadataQueryKind::Sessions => Ok(sessions_rs()),
            MetadataQueryKind::Locks => {
                if query.sql.contains("metadata_locks") {
                    Ok(metadata_locks_rs())
                } else {
                    Ok(data_locks_rs())
                }
            }
            MetadataQueryKind::QueryObservations => Ok(query_observations_rs()),
            _ => Err(MetaError::new("unexpected query")),
        }
    };
    let request = IntrospectRequest::new(Dialect::Mysql)
        .with_schema("app")
        .with_relation("orders");
    let obs = collect_observability(&mut executor, &request).expect("collect observability");
    let capabilities = obs.capabilities();
    assert_eq!(capabilities.server_version.as_deref(), Some("8.0.46"));
    assert!(capabilities.runtime_relation_stats);
    assert!(capabilities.runtime_index_stats);
    assert!(capabilities.server_settings);
    assert!(capabilities.server_status);
    assert!(capabilities.sessions_activity);
    assert!(capabilities.locks);
    assert!(capabilities.statement_stats);
    assert_eq!(obs.sessions().len(), 2);
    assert_eq!(obs.locks().len(), 2);
    assert_eq!(obs.query_observations().len(), 1);
    assert!(seen_sql
        .iter()
        .any(|sql| sql.contains("performance_schema.table_io_waits_summary_by_table")));
    assert!(seen_sql
        .iter()
        .any(|sql| sql.contains("performance_schema.events_statements_summary_by_digest")));

    // Second: performance_schema disabled; optional queries fail, SHOW
    // fallbacks and PROCESSLIST still populate settings/status/sessions.
    let mut executor_off = |query: &dendro_parse::meta::MetadataQuery| match query.kind {
        MetadataQueryKind::ServerInfo => Ok(server_info_rs()),
        MetadataQueryKind::Settings => {
            if query.sql == "SHOW SESSION VARIABLES" {
                Ok(settings_show_rs())
            } else if query.sql.starts_with("SHOW") {
                Ok(MetadataResultSet::empty())
            } else {
                Err(MetaError::new("performance_schema disabled"))
            }
        }
        MetadataQueryKind::ServerStatus => {
            if query.sql == "SHOW GLOBAL STATUS" {
                Ok(server_status_show_rs())
            } else {
                Err(MetaError::new("performance_schema disabled"))
            }
        }
        MetadataQueryKind::Sessions => Ok(sessions_rs()),
        _ => Err(MetaError::new("performance_schema disabled")),
    };
    let obs = collect_observability(&mut executor_off, &request)
        .expect("optional failures are tolerated");
    let capabilities = obs.capabilities();
    assert_eq!(capabilities.server_version.as_deref(), Some("8.0.46"));
    assert!(!capabilities.runtime_relation_stats);
    assert!(!capabilities.runtime_index_stats);
    assert!(!capabilities.locks);
    assert!(!capabilities.statement_stats);
    assert!(capabilities.server_settings);
    assert!(capabilities.server_status);
    assert!(capabilities.sessions_activity);
    assert_eq!(
        obs.settings().get("mysql.read_only").map(String::as_str),
        Some("ON")
    );
    assert_eq!(
        obs.settings().get("mysql.version").map(String::as_str),
        Some("8.0.46")
    );
    assert_eq!(
        obs.server_status().get("mysql.slow_queries").map(String::as_str),
        Some("2")
    );
    assert_eq!(obs.sessions().len(), 2);
}
