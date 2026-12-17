//! PostgreSQL comprehensive catalog metadata + runtime observability coverage.
//!
//! Offline synthetic tests verify every supplemental query/decoder kind and
//! every observability kind.  An optional live test runs the generated SQL
//! against a PostgreSQL server when `DENDRO_PG_PSQL` (and optionally
//! `DENDRO_PG_DSN`) are set; it is skipped otherwise.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::process::{Command, Stdio};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    ConstraintKind, MetaError, MetaValue, ObjectName, RoutineKind, TypeObjectKind,
};
use dendro_parse::meta::{
    collect_observability, decode_observability, decode_snapshot, introspection_queries,
    observability_queries, supplemental_queries, IntrospectRequest, MetadataQuery,
    MetadataQueryKind, MetadataResultSet, ObservabilityProvider,
};

fn r(cells: &[Option<&str>]) -> Vec<Option<String>> {
    cells.iter().map(|cell| cell.map(str::to_string)).collect()
}

fn rs(columns: &[&str], rows: Vec<Vec<Option<String>>>) -> MetadataResultSet {
    MetadataResultSet::from_rows(columns.iter().copied(), rows)
}

fn obj(catalog: &str, schema: &str, name: &str) -> ObjectName {
    ObjectName {
        catalog: Some(catalog.to_string()),
        schema: Some(schema.to_string()),
        name: name.to_string(),
    }
}

fn synthetic_supplemental() -> Vec<(MetadataQueryKind, MetadataResultSet)> {
    let mut results = Vec::new();

    // Sequences (main + optional pg_sequences last_value).
    results.push((
        MetadataQueryKind::Sequences,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "sequence_name",
                "sequence_oid",
                "raw_type",
                "start_value",
                "increment_by",
                "min_value",
                "max_value",
                "cache_size",
                "cycle",
                "owner",
                "persistence",
                "comment",
                "owned_by_schema",
                "owned_by_table",
                "owned_by_column",
                "owned_by_dep_type",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("custom_seq"),
                Some("16524"),
                Some("bigint"),
                Some("5"),
                Some("2"),
                Some("1"),
                Some("100"),
                Some("3"),
                Some("t"),
                Some("postgres"),
                Some("p"),
                Some("custom sequence"),
                Some("app"),
                Some("users"),
                Some("id"),
                Some("a"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::Sequences,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "sequence_name",
                "owner",
                "raw_type",
                "last_value",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("custom_seq"),
                Some("postgres"),
                Some("bigint"),
                Some("42"),
            ])],
        ),
    ));

    // Types (enum, domain with constraint, composite, range) + enum members.
    let type_columns = [
        "catalog_name",
        "schema_name",
        "type_name",
        "type_oid",
        "type_kind",
        "category",
        "formatted_type",
        "base_type",
        "base_type_oid",
        "not_null",
        "default_value",
        "delimiter",
        "relation_oid",
        "relation_kind",
        "composite_attributes",
        "element_oid",
        "array_oid",
        "ndims",
        "typlen",
        "byval",
        "alignment",
        "storage",
        "is_preferred",
        "is_defined",
        "range_subtype_oid",
        "range_subtype_schema",
        "range_subtype",
        "multirange_oid",
        "owner",
        "acl",
        "comment",
        "domain_constraint_name",
        "domain_constraint_def",
        "domain_constraint_validated",
        "domain_constraint_deferrable",
        "domain_constraint_deferred",
        "domain_constraint_no_inherit",
        "domain_constraint_comment",
    ];
    results.push((
        MetadataQueryKind::Types,
        rs(
            &type_columns,
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("mood"),
                    Some("16527"),
                    Some("e"),
                    Some("E"),
                    Some("app.mood"),
                    None,
                    Some("0"),
                    Some("f"),
                    None,
                    Some(","),
                    Some("0"),
                    None,
                    None,
                    Some("0"),
                    Some("16526"),
                    Some("0"),
                    Some("-1"),
                    Some("f"),
                    Some("i"),
                    Some("p"),
                    Some("f"),
                    Some("t"),
                    None,
                    None,
                    None,
                    None,
                    Some("postgres"),
                    None,
                    Some("mood comment"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("email_addr"),
                    Some("16534"),
                    Some("d"),
                    Some("S"),
                    Some("app.email_addr"),
                    Some("text"),
                    Some("25"),
                    Some("f"),
                    None,
                    Some(","),
                    Some("0"),
                    None,
                    None,
                    Some("0"),
                    Some("16533"),
                    Some("0"),
                    Some("-1"),
                    Some("f"),
                    Some("i"),
                    Some("x"),
                    Some("f"),
                    Some("t"),
                    None,
                    None,
                    None,
                    None,
                    Some("postgres"),
                    None,
                    Some("domain comment"),
                    Some("email_len"),
                    Some("CHECK (POSITION(('@'::text) IN (VALUE)) > 1)"),
                    Some("t"),
                    Some("f"),
                    Some("f"),
                    Some("f"),
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("pair"),
                    Some("16539"),
                    Some("c"),
                    Some("C"),
                    Some("app.pair"),
                    None,
                    Some("0"),
                    Some("f"),
                    None,
                    Some(","),
                    Some("16537"),
                    Some("c"),
                    Some("{\"a integer\",\"b text\"}"),
                    Some("0"),
                    Some("16538"),
                    Some("0"),
                    Some("-1"),
                    Some("f"),
                    Some("d"),
                    Some("x"),
                    Some("f"),
                    Some("t"),
                    None,
                    None,
                    None,
                    None,
                    Some("postgres"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("float_range"),
                    Some("16543"),
                    Some("r"),
                    Some("R"),
                    Some("app.float_range"),
                    None,
                    Some("0"),
                    Some("f"),
                    None,
                    Some(","),
                    Some("0"),
                    None,
                    None,
                    Some("0"),
                    Some("16540"),
                    Some("0"),
                    Some("-1"),
                    Some("f"),
                    Some("d"),
                    Some("x"),
                    Some("f"),
                    Some("t"),
                    Some("701"),
                    Some("pg_catalog"),
                    Some("float8"),
                    Some("16541"),
                    Some("postgres"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ]),
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::TypeMembers,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "type_name",
                "label",
                "sort_order",
                "member_oid",
            ],
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("mood"),
                    Some("sad"),
                    Some("1"),
                    Some("16528"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("mood"),
                    Some("ok"),
                    Some("2"),
                    Some("16530"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("mood"),
                    Some("happy"),
                    Some("3"),
                    Some("16532"),
                ]),
            ],
        ),
    ));

    // Routines + parameters.
    let routine_columns = [
        "catalog_name",
        "schema_name",
        "routine_name",
        "routine_oid",
        "kind_code",
        "language",
        "security_definer",
        "leakproof",
        "strict",
        "returns_set",
        "volatility_code",
        "parallel_safety",
        "arg_count",
        "default_arg_count",
        "cost",
        "row_count_estimate",
        "variadic_oid",
        "support_oid",
        "return_type",
        "return_type_oid",
        "arguments",
        "identity_arguments",
        "result_signature",
        "definition",
        "source",
        "config",
        "owner",
        "acl",
        "comment",
        "agg_fn_oid",
        "agg_kind",
        "agg_num_direct_args",
        "agg_transfn",
        "agg_finalfn",
        "agg_combinefn",
        "agg_serialfn",
        "agg_deserialfn",
        "agg_mtransfn",
        "agg_minvtransfn",
        "agg_mfinalfn",
        "agg_trans_type",
        "agg_initval",
        "agg_minitval",
        "agg_sortop_oid",
        "agg_trans_space",
        "agg_mtrans_type",
        "agg_mtrans_space",
    ];
    let base_routine = |name: &str,
                        oid: &str,
                        kind: &str,
                        lang: &str,
                        volatility: &str,
                        strict: &str,
                        returns_set: &str,
                        args: &str,
                        return_type: &str,
                        definition: Option<&str>,
                        source: &str| {
        r(&[
            Some("postgres"),
            Some("app"),
            Some(name),
            Some(oid),
            Some(kind),
            Some(lang),
            Some("f"),
            Some("f"),
            Some(strict),
            Some(returns_set),
            Some(volatility),
            Some("u"),
            Some("1"),
            Some("0"),
            Some("100"),
            Some("0"),
            Some("0"),
            Some("-"),
            Some(return_type),
            Some("23"),
            Some(args),
            Some(args),
            Some(return_type),
            definition,
            Some(source),
            None,
            Some("postgres"),
            None,
            Some("routine comment"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ])
    };
    let mut aggregate_row = base_routine(
        "my_sum",
        "16553",
        "a",
        "internal",
        "i",
        "f",
        "f",
        "integer",
        "integer",
        None,
        "aggregate_dummy",
    );
    // Fill aggregate-specific columns (indices based on routine_columns):
    // agg_fn_oid=29, agg_kind=30, agg_num_direct_args=31, agg_transfn=32,
    // agg_trans_type=40, agg_initval=41.
    aggregate_row[29] = Some("16553".to_string());
    aggregate_row[30] = Some("n".to_string());
    aggregate_row[31] = Some("0".to_string());
    aggregate_row[32] = Some("int4pl".to_string());
    aggregate_row[40] = Some("integer".to_string());
    aggregate_row[41] = Some("0".to_string());
    results.push((
        MetadataQueryKind::Routines,
        rs(
            &routine_columns,
            vec![
                base_routine(
                    "add_one",
                    "16550",
                    "f",
                    "sql",
                    "i",
                    "t",
                    "f",
                    "x integer",
                    "integer",
                    Some("CREATE FUNCTION app.add_one(x integer) RETURNS integer LANGUAGE sql AS 'SELECT x + 1'"),
                    "SELECT x + 1",
                ),
                base_routine(
                    "set_rows",
                    "16551",
                    "f",
                    "sql",
                    "v",
                    "f",
                    "f",
                    "a integer, OUT b integer, INOUT c text",
                    "record",
                    Some("CREATE FUNCTION app.set_rows(...)"),
                    "SELECT a, c",
                ),
                aggregate_row,
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::RoutineParameters,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "routine_name",
                "routine_oid",
                "ordinal",
                "mode",
                "parameter_name",
                "parameter_type",
                "type_oid",
            ],
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("add_one"),
                    Some("16550"),
                    Some("1"),
                    Some("i"),
                    Some("x"),
                    Some("integer"),
                    Some("23"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("set_rows"),
                    Some("16551"),
                    Some("1"),
                    Some("i"),
                    Some("a"),
                    Some("integer"),
                    Some("23"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("set_rows"),
                    Some("16551"),
                    Some("2"),
                    Some("o"),
                    Some("b"),
                    Some("integer"),
                    Some("23"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("set_rows"),
                    Some("16551"),
                    Some("3"),
                    Some("b"),
                    Some("c"),
                    Some("text"),
                    Some("25"),
                ]),
            ],
        ),
    ));

    // Operators.
    results.push((
        MetadataQueryKind::Operators,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "operator_name",
                "operator_oid",
                "operator_kind",
                "can_merge",
                "can_hash",
                "left_type",
                "right_type",
                "result_type",
                "left_type_oid",
                "right_type_oid",
                "result_type_oid",
                "owner",
                "commutator_name",
                "commutator_schema",
                "negator_name",
                "negator_schema",
                "function_name",
                "function_schema",
                "function_arguments",
                "function_regproc",
                "commutator_regoperator",
                "negator_regoperator",
                "restriction_estimator",
                "join_estimator",
                "comment",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("@@@"),
                Some("16555"),
                Some("b"),
                Some("t"),
                Some("f"),
                Some("integer"),
                Some("integer"),
                Some("integer"),
                Some("23"),
                Some("23"),
                Some("23"),
                Some("postgres"),
                None,
                None,
                None,
                None,
                Some("op_fn"),
                Some("app"),
                Some("integer, integer"),
                Some("app.op_fn"),
                None,
                None,
                Some("-"),
                Some("-"),
                Some("custom operator"),
            ])],
        ),
    ));

    // Casts.
    results.push((
        MetadataQueryKind::Casts,
        rs(
            &[
                "cast_oid",
                "object_name",
                "schema_name",
                "source_type",
                "source_schema",
                "target_type",
                "target_schema",
                "source_formatted",
                "target_formatted",
                "source_type_oid",
                "target_type_oid",
                "function_name",
                "function_schema",
                "function_arguments",
                "context_code",
                "context_name",
                "method_code",
                "method_name",
                "comment",
            ],
            vec![r(&[
                Some("16556"),
                Some("app.pair -> text"),
                Some("pg_catalog"),
                Some("pair"),
                Some("app"),
                Some("text"),
                Some("pg_catalog"),
                Some("app.pair"),
                Some("text"),
                Some("16539"),
                Some("25"),
                None,
                None,
                None,
                Some("a"),
                Some("assignment"),
                Some("i"),
                Some("inout"),
                None,
            ])],
        ),
    ));

    // Extensions.
    results.push((
        MetadataQueryKind::Extensions,
        rs(
            &[
                "extension_oid",
                "extension_name",
                "schema_name",
                "version",
                "relocatable",
                "owner",
                "config_tables",
                "conditions",
                "comment",
            ],
            vec![r(&[
                Some("13708"),
                Some("plpgsql"),
                Some("pg_catalog"),
                Some("1.0"),
                Some("f"),
                Some("postgres"),
                None,
                None,
                Some("PL/pgSQL procedural language"),
            ])],
        ),
    ));

    // Policies / RLS.
    results.push((
        MetadataQueryKind::Policies,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "table_name",
                "table_oid",
                "policy_name",
                "policy_oid",
                "command_code",
                "command",
                "permissive",
                "using_expression",
                "with_check_expression",
                "roles",
                "row_security_enabled",
                "force_row_security",
                "comment",
            ],
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("users"),
                    Some("16513"),
                    Some("users_select"),
                    Some("16586"),
                    Some("r"),
                    Some("select"),
                    Some("t"),
                    Some("true"),
                    None,
                    Some("{PUBLIC}"),
                    Some("t"),
                    Some("f"),
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("users"),
                    Some("16513"),
                    Some("users_ins"),
                    Some("16587"),
                    Some("a"),
                    Some("insert"),
                    Some("t"),
                    None,
                    Some("(status <> ''::text)"),
                    Some("{PUBLIC}"),
                    Some("t"),
                    Some("f"),
                    None,
                ]),
            ],
        ),
    ));

    // Partitions + inheritance (overlap row verifies merge/dedup).
    results.push((
        MetadataQueryKind::Partitions,
        rs(
            &[
                "catalog_name",
                "parent_schema",
                "parent_table",
                "parent_oid",
                "child_schema",
                "child_table",
                "child_oid",
                "position",
                "strategy_code",
                "strategy",
                "partition_key",
                "key_expression",
                "partition_bound",
                "is_default",
                "tablespace",
                "owner",
                "comment",
            ],
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("events"),
                    Some("16567"),
                    Some("app"),
                    Some("events_2026"),
                    Some("16570"),
                    Some("1"),
                    Some("r"),
                    Some("range"),
                    Some("RANGE (created)"),
                    None,
                    Some("FOR VALUES FROM ('2026-01-01') TO ('2027-01-01')"),
                    Some("f"),
                    None,
                    Some("postgres"),
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("events"),
                    Some("16567"),
                    Some("app"),
                    Some("events_default"),
                    Some("16575"),
                    Some("1"),
                    Some("r"),
                    Some("range"),
                    Some("RANGE (created)"),
                    None,
                    Some("DEFAULT"),
                    Some("t"),
                    None,
                    Some("postgres"),
                    None,
                ]),
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::Inheritance,
        rs(
            &[
                "catalog_name",
                "parent_schema",
                "parent_table",
                "parent_oid",
                "child_schema",
                "child_table",
                "child_oid",
                "position",
                "detach_pending",
                "is_partition",
                "parent_kind",
                "child_kind",
                "comment",
            ],
            vec![
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("events"),
                    Some("16567"),
                    Some("app"),
                    Some("events_2026"),
                    Some("16570"),
                    Some("1"),
                    Some("f"),
                    Some("t"),
                    Some("p"),
                    Some("r"),
                    None,
                ]),
                r(&[
                    Some("postgres"),
                    Some("app"),
                    Some("org"),
                    Some("16557"),
                    Some("app"),
                    Some("org_child"),
                    Some("16562"),
                    Some("1"),
                    Some("f"),
                    Some("f"),
                    Some("r"),
                    Some("r"),
                    None,
                ]),
            ],
        ),
    ));

    // Privileges.
    let privilege_columns = [
        "catalog_name",
        "object_kind",
        "schema_name",
        "object_name",
        "column_name",
        "object_subkind",
        "object_oid",
        "object_signature",
        "grantor",
        "grantee",
        "privilege",
        "grantable",
        "acl_text",
    ];
    results.push((
        MetadataQueryKind::Privileges,
        rs(
            &privilege_columns,
            vec![
                r(&[
                    Some("postgres"),
                    Some("relation"),
                    Some("app"),
                    Some("users"),
                    None,
                    Some("r"),
                    Some("16513"),
                    None,
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("SELECT"),
                    Some("f"),
                    Some("{postgres=arwdDxtm/postgres,=r/postgres}"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("column"),
                    Some("app"),
                    Some("users"),
                    Some("email"),
                    None,
                    Some("16513"),
                    Some("2"),
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("UPDATE"),
                    Some("f"),
                    Some("{=w/postgres}"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("schema"),
                    None,
                    Some("app"),
                    None,
                    None,
                    Some("16511"),
                    None,
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("USAGE"),
                    Some("f"),
                    Some("{postgres=UC/postgres,=U/postgres}"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("function"),
                    Some("app"),
                    Some("add_one"),
                    None,
                    Some("f"),
                    Some("16550"),
                    Some("x integer"),
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("EXECUTE"),
                    Some("f"),
                    Some("{=X/postgres}"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("type"),
                    Some("app"),
                    Some("mood"),
                    None,
                    Some("e"),
                    Some("16527"),
                    None,
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("USAGE"),
                    Some("t"),
                    Some("{=U/postgres}"),
                ]),
                r(&[
                    Some("postgres"),
                    Some("database"),
                    None,
                    Some("postgres"),
                    None,
                    None,
                    Some("5"),
                    None,
                    Some("postgres"),
                    Some("PUBLIC"),
                    Some("CONNECT"),
                    Some("f"),
                    Some("{=c/postgres}"),
                ]),
            ],
        ),
    ));

    // Tablespaces (main + optional location/size details).
    results.push((
        MetadataQueryKind::Tablespaces,
        rs(
            &[
                "tablespace_oid",
                "tablespace_name",
                "owner",
                "options",
                "acl",
                "comment",
            ],
            vec![r(&[
                Some("1663"),
                Some("pg_default"),
                Some("postgres"),
                None,
                None,
                Some("default tablespace"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::Tablespaces,
        rs(
            &[
                "tablespace_oid",
                "tablespace_name",
                "location",
                "size_bytes",
            ],
            vec![r(&[
                Some("1663"),
                Some("pg_default"),
                Some("/var/lib/postgresql/data"),
                Some("8192"),
            ])],
        ),
    ));

    // Extended statistics.
    results.push((
        MetadataQueryKind::ExtendedStatistics,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "table_name",
                "statistics_name",
                "statistics_oid",
                "kinds",
                "statistics_target",
                "columns",
                "expressions",
                "definition",
                "owner",
                "comment",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("users"),
                Some("users_stats"),
                Some("16588"),
                Some("{f,m}"),
                None,
                Some("{email,status}"),
                Some("{lower(email)}"),
                Some("CREATE STATISTICS app.users_stats (dependencies, mcv) ON email, status FROM app.users"),
                Some("postgres"),
                Some("stats comment"),
            ])],
        ),
    ));

    // Collations (main + optional PG17 locale/ICU rules).
    results.push((
        MetadataQueryKind::Collations,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "collation_name",
                "collation_oid",
                "provider_code",
                "provider",
                "deterministic",
                "encoding",
                "collate",
                "ctype",
                "version",
                "owner",
                "comment",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("case_insensitive"),
                Some("16590"),
                Some("i"),
                Some("icu"),
                Some("f"),
                Some("-1"),
                None,
                None,
                Some("153.136"),
                Some("postgres"),
                None,
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::Collations,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "collation_name",
                "collation_oid",
                "locale",
                "icu_rules",
            ],
            vec![r(&[
                Some("postgres"),
                Some("app"),
                Some("case_insensitive"),
                Some("16590"),
                Some("und-u-ks-level2"),
                Some("&a < b"),
            ])],
        ),
    ));

    // Generic catalog objects.
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "catalog_name",
                "object_oid",
                "object_name",
                "owner",
                "all_tables",
                "publish_insert",
                "publish_update",
                "publish_delete",
                "publish_truncate",
                "publish_via_root",
                "comment",
            ],
            vec![r(&[
                Some("publication"),
                Some("postgres"),
                Some("17000"),
                Some("app_pub"),
                Some("postgres"),
                Some("f"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("f"),
                None,
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "catalog_name",
                "object_oid",
                "object_name",
                "schema_name",
                "parent_schema",
                "parent_name",
                "event_type",
                "enabled_code",
                "instead",
                "definition",
                "comment",
            ],
            vec![r(&[
                Some("rule"),
                Some("postgres"),
                Some("17001"),
                Some("users_rule"),
                Some("app"),
                Some("app"),
                Some("users"),
                Some("2"),
                Some("O"),
                Some("t"),
                Some("CREATE RULE users_rule AS ON UPDATE TO app.users WHERE false DO INSTEAD NOTHING"),
                None,
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "catalog_name",
                "object_oid",
                "object_name",
                "superuser",
                "inherit",
                "create_role",
                "create_db",
                "can_login",
                "replication",
                "connection_limit",
                "valid_until",
                "bypass_rls",
                "role_config",
            ],
            vec![r(&[
                Some("role"),
                None,
                Some("10"),
                Some("postgres"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("t"),
                Some("-1"),
                None,
                Some("t"),
                None,
            ])],
        ),
    ));

    results
}

fn assert_all_dialect_keys_pg(snapshot: &dendro_ir::meta::MetadataSnapshot) {
    let check = |obj: &str, attrs: &std::collections::BTreeMap<String, MetaValue>| {
        for key in attrs.keys() {
            assert!(
                key.starts_with("pg."),
                "{obj} has unprefixed dialect attribute key {key:?}"
            );
        }
    };
    for seq in &snapshot.sequences {
        check("sequence", &seq.dialect_attrs);
    }
    for ty in &snapshot.types {
        check("type", &ty.dialect_attrs);
    }
    for routine in &snapshot.routines {
        check("routine", &routine.dialect_attrs);
    }
    for extension in &snapshot.extensions {
        check("extension", &extension.dialect_attrs);
    }
    for policy in &snapshot.policies {
        check("policy", &policy.dialect_attrs);
    }
    for partition in &snapshot.partitions {
        check("partition", &partition.dialect_attrs);
    }
    for privilege in &snapshot.privileges {
        check("privilege", &privilege.dialect_attrs);
    }
    for tablespace in &snapshot.tablespaces {
        check("tablespace", &tablespace.dialect_attrs);
    }
    for stats in &snapshot.extended_statistics {
        check("extended_statistics", &stats.dialect_attrs);
    }
    for object in &snapshot.catalog_objects {
        assert_eq!(object.namespace, "pg", "catalog object {} has wrong namespace", object.kind);
        check(&format!("catalog_object:{}", object.kind), &object.attributes);
    }
    for object in &snapshot.dialect_attributes {
        assert_eq!(object.namespace, "pg");
        check("dialect_attribute", &object.attributes);
    }
}

#[test]
fn pg_supplemental_query_plan_covers_catalog_families() {
    let request = IntrospectRequest::new(Dialect::Pg).with_schema("app");
    let queries = introspection_queries(Dialect::Pg, &request);
    let kinds: HashSet<MetadataQueryKind> = queries.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::Sequences,
        MetadataQueryKind::Types,
        MetadataQueryKind::TypeMembers,
        MetadataQueryKind::Routines,
        MetadataQueryKind::RoutineParameters,
        MetadataQueryKind::Operators,
        MetadataQueryKind::Casts,
        MetadataQueryKind::Extensions,
        MetadataQueryKind::Policies,
        MetadataQueryKind::Partitions,
        MetadataQueryKind::Inheritance,
        MetadataQueryKind::Privileges,
        MetadataQueryKind::Tablespaces,
        MetadataQueryKind::ExtendedStatistics,
        MetadataQueryKind::Collations,
        MetadataQueryKind::CatalogObjects,
    ] {
        assert!(kinds.contains(&kind), "missing supplemental query kind {kind:?}");
    }

    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Sequences && q.sql.contains("pg_sequence")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Types && q.sql.contains("pg_type")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Types && q.sql.contains("'app'")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Routines && q.sql.contains("pg_proc")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Operators && q.sql.contains("pg_operator")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Casts && q.sql.contains("pg_cast")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Policies && q.sql.contains("pg_policy")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Partitions && q.sql.contains("pg_partitioned_table")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Privileges && q.sql.contains("aclexplode")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Tablespaces && q.sql.contains("shobj_description")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::ExtendedStatistics && q.sql.contains("pg_statistic_ext")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Collations && q.sql.contains("pg_collation")));
    assert!(queries
        .iter()
        .filter(|q| q.kind == MetadataQueryKind::CatalogObjects)
        .any(|q| q.sql.contains("pg_roles")));
    assert!(queries
        .iter()
        .filter(|q| q.kind == MetadataQueryKind::Tablespaces)
        .any(|q| q.optional));
    assert!(queries
        .iter()
        .filter(|q| q.kind == MetadataQueryKind::CatalogObjects)
        .any(|q| q.optional));

    // Every optional supplemental query must be marked optional; query strings
    // must not reference PG19-only removed/added columns directly.
    for query in &queries {
        assert!(!query.sql.trim().is_empty());
        for forbidden in [
            "relallfrozen",
            "conenforced",
            "conperiod",
            "fdwconnection",
            "puballsequences",
            "pubgencols",
            "attcacheoff",
        ] {
            assert!(
                !query.sql.contains(forbidden),
                "{:?} query references unsupported column {forbidden}",
                query.kind
            );
        }
    }

    // standalone supplemental_queries covers the same new families.
    let supplemental = supplemental_queries(&request);
    let supplemental_kinds: HashSet<MetadataQueryKind> =
        supplemental.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::Sequences,
        MetadataQueryKind::Types,
        MetadataQueryKind::Routines,
        MetadataQueryKind::Operators,
        MetadataQueryKind::Privileges,
        MetadataQueryKind::CatalogObjects,
    ] {
        assert!(supplemental_kinds.contains(&kind));
    }
    assert!(supplemental
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Sequences && q.sql.contains("pg_sequences")));
}

#[test]
fn pg_supplemental_decodes_all_catalog_families() {
    let results = synthetic_supplemental();
    let snapshot = decode_snapshot(Dialect::Pg, &results).expect("decode PG supplemental snapshot");
    assert_eq!(snapshot.dialect, Dialect::Pg);

    // Sequences: merged main + optional last_value.
    assert_eq!(snapshot.sequences.len(), 1);
    let seq = &snapshot.sequences[0];
    assert_eq!(seq.name, obj("postgres", "app", "custom_seq"));
    assert_eq!(seq.start, Some(5));
    assert_eq!(seq.increment, Some(2));
    assert_eq!(seq.min, Some(1));
    assert_eq!(seq.max, Some(100));
    assert_eq!(seq.cache, Some(3));
    assert!(seq.cycle);
    assert_eq!(seq.owned_by.as_ref().map(|o| o.name.as_str()), Some("users"));
    assert_eq!(seq.comment.as_deref(), Some("custom sequence"));
    assert_eq!(seq.dialect_attrs.get("pg.last_value"), Some(&MetaValue::Int(42)));
    assert_eq!(
        seq.dialect_attrs.get("pg.owned_by_column"),
        Some(&MetaValue::Text("id".into()))
    );

    // Types / enum members / composite / domain constraints / range metadata.
    assert_eq!(snapshot.types.len(), 4);
    let mood = snapshot.types.iter().find(|t| t.name.name == "mood").unwrap();
    assert!(matches!(mood.kind, TypeObjectKind::Enum));
    assert_eq!(mood.enum_values, vec!["sad", "ok", "happy"]);
    assert_eq!(mood.comment.as_deref(), Some("mood comment"));
    let domain = snapshot.types.iter().find(|t| t.name.name == "email_addr").unwrap();
    assert!(matches!(domain.kind, TypeObjectKind::Domain));
    assert!(domain.base_type.is_some());
    assert_eq!(domain.domain_constraints.len(), 1);
    let domain_constraint = &domain.domain_constraints[0];
    assert_eq!(domain_constraint.name.as_deref(), Some("email_len"));
    assert!(matches!(domain_constraint.kind, ConstraintKind::Check));
    assert_eq!(domain_constraint.validated, Some(true));
    let composite = snapshot.types.iter().find(|t| t.name.name == "pair").unwrap();
    assert!(matches!(composite.kind, TypeObjectKind::Composite));
    assert_eq!(
        composite.dialect_attrs.get("pg.composite_attributes"),
        Some(&MetaValue::Text("{\"a integer\",\"b text\"}".into()))
    );
    let range = snapshot.types.iter().find(|t| t.name.name == "float_range").unwrap();
    assert!(matches!(range.kind, TypeObjectKind::Range));
    assert_eq!(range.dialect_attrs.get("pg.multirange_oid"), Some(&MetaValue::Int(16541)));

    // Routines + parameter ordering with OUT argument excluded from arg_types.
    assert_eq!(snapshot.routines.len(), 3);
    let add_one = snapshot.routines.iter().find(|r| r.name.name == "add_one").unwrap();
    assert!(matches!(add_one.kind, RoutineKind::Function));
    assert_eq!(add_one.language.as_deref(), Some("sql"));
    assert_eq!(add_one.volatility.as_deref(), Some("immutable"));
    assert_eq!(add_one.deterministic, Some(true));
    assert_eq!(add_one.strict, Some(true));
    assert_eq!(add_one.returns_set, false);
    assert_eq!(add_one.arg_types, vec!["integer"]);
    assert_eq!(add_one.return_type.as_deref(), Some("integer"));
    assert!(add_one.definition.as_deref().unwrap_or_default().contains("add_one"));
    let set_rows = snapshot.routines.iter().find(|r| r.name.name == "set_rows").unwrap();
    assert_eq!(set_rows.arg_types, vec!["integer", "text"]);
    assert_eq!(
        set_rows.dialect_attrs.get("pg.param_2_mode"),
        Some(&MetaValue::Text("o".into()))
    );
    let my_sum = snapshot.routines.iter().find(|r| r.name.name == "my_sum").unwrap();
    assert!(matches!(my_sum.kind, RoutineKind::Aggregate));
    assert_eq!(my_sum.definition, None);
    assert_eq!(my_sum.dialect_attrs.get("pg.agg_transfn"), Some(&MetaValue::Text("int4pl".into())));
    assert_eq!(my_sum.dialect_attrs.get("pg.agg_initval"), Some(&MetaValue::Int(0)));

    // Extensions.
    assert_eq!(snapshot.extensions.len(), 1);
    let extension = &snapshot.extensions[0];
    assert_eq!(extension.name, "plpgsql");
    assert_eq!(extension.schema.as_deref(), Some("pg_catalog"));
    assert_eq!(extension.version.as_deref(), Some("1.0"));
    assert_eq!(extension.relocatable, Some(false));
    assert_eq!(extension.comment.as_deref(), Some("PL/pgSQL procedural language"));
    assert_eq!(extension.dialect_attrs.get("pg.owner"), Some(&MetaValue::Text("postgres".into())));

    // Policies / RLS.
    assert_eq!(snapshot.policies.len(), 2);
    let policy = snapshot.policies.iter().find(|p| p.name == "users_select").unwrap();
    assert_eq!(policy.relation, obj("postgres", "app", "users"));
    assert_eq!(policy.command.as_deref(), Some("select"));
    assert_eq!(policy.permissive, Some(true));
    assert_eq!(policy.roles, vec!["PUBLIC"]);
    assert_eq!(policy.using_expression.as_deref(), Some("true"));
    assert_eq!(policy.enabled, Some(true));
    assert_eq!(policy.dialect_attrs.get("pg.row_security_enabled"), Some(&MetaValue::Bool(true)));
    let insert_policy = snapshot.policies.iter().find(|p| p.name == "users_ins").unwrap();
    assert_eq!(insert_policy.command.as_deref(), Some("insert"));
    assert_eq!(insert_policy.with_check_expression.as_deref(), Some("(status <> ''::text)"));

    // Partitions + inheritance merged/deduplicated.
    assert_eq!(snapshot.partitions.len(), 3);
    let events_2026 = snapshot
        .partitions
        .iter()
        .find(|p| p.child.name == "events_2026")
        .expect("events partition");
    assert_eq!(events_2026.parent, obj("postgres", "app", "events"));
    assert_eq!(events_2026.strategy.as_deref(), Some("range"));
    assert_eq!(
        events_2026.bound.as_deref(),
        Some("FOR VALUES FROM ('2026-01-01') TO ('2027-01-01')")
    );
    assert!(!events_2026.is_default);
    assert_eq!(events_2026.position, Some(1));
    assert_eq!(
        events_2026.dialect_attrs.get("pg.is_partition"),
        Some(&MetaValue::Bool(true))
    );
    assert_eq!(
        events_2026.dialect_attrs.get("pg.inheritance"),
        Some(&MetaValue::Bool(true))
    );
    let events_default = snapshot
        .partitions
        .iter()
        .find(|p| p.child.name == "events_default")
        .unwrap();
    assert!(events_default.is_default);
    let org_child = snapshot
        .partitions
        .iter()
        .find(|p| p.child.name == "org_child")
        .unwrap();
    assert_eq!(org_child.strategy, None);
    assert_eq!(org_child.bound, None);
    assert_eq!(
        org_child.dialect_attrs.get("pg.inheritance"),
        Some(&MetaValue::Bool(true))
    );

    // Privileges.
    assert_eq!(snapshot.privileges.len(), 6);
    let relation_privilege = snapshot
        .privileges
        .iter()
        .find(|p| p.object_kind.as_deref() == Some("relation"))
        .unwrap();
    assert_eq!(relation_privilege.object, obj("postgres", "app", "users"));
    assert_eq!(relation_privilege.grantee.as_deref(), Some("PUBLIC"));
    assert_eq!(relation_privilege.privilege, "SELECT");
    assert_eq!(relation_privilege.grantable, Some(false));
    let column_privilege = snapshot
        .privileges
        .iter()
        .find(|p| p.object_kind.as_deref() == Some("column"))
        .unwrap();
    assert_eq!(column_privilege.privilege, "UPDATE");
    assert_eq!(
        column_privilege.dialect_attrs.get("pg.column_name"),
        Some(&MetaValue::Text("email".into()))
    );
    let schema_privilege = snapshot
        .privileges
        .iter()
        .find(|p| p.object_kind.as_deref() == Some("schema"))
        .unwrap();
    assert_eq!(schema_privilege.object.schema, None);
    assert_eq!(schema_privilege.object.name, "app");
    let type_privilege = snapshot
        .privileges
        .iter()
        .find(|p| p.object_kind.as_deref() == Some("type"))
        .unwrap();
    assert_eq!(type_privilege.grantable, Some(true));

    // Tablespaces: main + optional details merged by name.
    assert_eq!(snapshot.tablespaces.len(), 1);
    let tablespace = &snapshot.tablespaces[0];
    assert_eq!(tablespace.name, "pg_default");
    assert_eq!(tablespace.owner.as_deref(), Some("postgres"));
    assert_eq!(tablespace.location.as_deref(), Some("/var/lib/postgresql/data"));
    assert_eq!(tablespace.size_bytes, Some(8192));
    assert_eq!(tablespace.comment.as_deref(), Some("default tablespace"));

    // Extended statistics.
    assert_eq!(snapshot.extended_statistics.len(), 1);
    let stats = &snapshot.extended_statistics[0];
    assert_eq!(stats.name, "users_stats");
    assert_eq!(stats.relation, obj("postgres", "app", "users"));
    assert_eq!(stats.kinds, vec!["dependencies", "mcv"]);
    assert_eq!(stats.expressions, vec!["lower(email)"]);
    assert!(stats.definition.as_deref().unwrap_or_default().contains("CREATE STATISTICS"));
    assert!(matches!(
        stats.dialect_attrs.get("pg.columns"),
        Some(MetaValue::List(values)) if values.len() == 2
    ));

    // Generic catalog objects: operators, casts, collations, publications,
    // rules and roles all land in catalog_objects with `pg.*` attributes.
    let find_object = |kind: &str, name: &str| {
        snapshot
            .catalog_objects
            .iter()
            .find(|o| o.kind == kind && o.name.name == name)
            .unwrap_or_else(|| panic!("missing catalog object {kind}/{name}"))
    };
    let operator = find_object("operator", "@@@");
    assert_eq!(operator.namespace, "pg");
    assert_eq!(operator.name.schema.as_deref(), Some("app"));
    assert_eq!(operator.attributes.get("pg.can_merge"), Some(&MetaValue::Bool(true)));
    assert_eq!(operator.attributes.get("pg.can_hash"), Some(&MetaValue::Bool(false)));
    assert_eq!(operator.attributes.get("pg.function_name"), Some(&MetaValue::Text("op_fn".into())));
    let cast = find_object("cast", "app.pair -> text");
    assert_eq!(cast.attributes.get("pg.context_name"), Some(&MetaValue::Text("assignment".into())));
    assert_eq!(cast.attributes.get("pg.method_name"), Some(&MetaValue::Text("inout".into())));
    let collation = find_object("collation", "case_insensitive");
    assert_eq!(collation.attributes.get("pg.provider"), Some(&MetaValue::Text("icu".into())));
    assert_eq!(collation.attributes.get("pg.deterministic"), Some(&MetaValue::Bool(false)));
    assert_eq!(collation.attributes.get("pg.locale"), Some(&MetaValue::Text("und-u-ks-level2".into())));
    assert_eq!(collation.attributes.get("pg.icu_rules"), Some(&MetaValue::Text("&a < b".into())));
    let publication = find_object("publication", "app_pub");
    assert_eq!(publication.attributes.get("pg.publish_insert"), Some(&MetaValue::Bool(true)));
    let rule = find_object("rule", "users_rule");
    assert_eq!(rule.parent.as_ref().map(|p| p.name.as_str()), Some("users"));
    assert_eq!(rule.attributes.get("pg.event_type"), Some(&MetaValue::Int(2)));
    assert!(rule.definition.as_deref().unwrap_or_default().contains("CREATE RULE"));
    let role = find_object("role", "postgres");
    assert_eq!(role.attributes.get("pg.superuser"), Some(&MetaValue::Bool(true)));

    assert_all_dialect_keys_pg(&snapshot);

    // decode_supplemental also works directly on an existing snapshot.
    let mut direct = dendro_ir::meta::MetadataSnapshot::new(Dialect::Pg);
    dendro_parse::meta::decode_supplemental(Dialect::Pg, &mut direct, &results)
        .expect("direct decode_supplemental");
    assert_eq!(direct.sequences.len(), 1);
    assert_eq!(direct.types.len(), 4);
    assert_eq!(direct.catalog_objects.len(), snapshot.catalog_objects.len());
}

fn synthetic_observability_results() -> Vec<(MetadataQueryKind, MetadataResultSet)> {
    vec![
        (
            MetadataQueryKind::ServerInfo,
            rs(
                &[
                    "server_version",
                    "server_version_num",
                    "database_name",
                    "current_user",
                    "session_user",
                    "current_schema",
                    "search_path",
                    "timezone",
                    "server_addr",
                    "server_port",
                    "backend_pid",
                    "transaction_isolation",
                    "standard_conforming_strings",
                    "block_size",
                    "version",
                ],
                vec![r(&[
                    Some("17.8"),
                    Some("170008"),
                    Some("appdb"),
                    Some("appuser"),
                    Some("appuser"),
                    Some("app"),
                    Some("\"$user\", public"),
                    Some("UTC"),
                    None,
                    Some("5432"),
                    Some("42"),
                    Some("read committed"),
                    Some("on"),
                    Some("8192"),
                    Some("PostgreSQL 17.8 on x86_64-pc-linux-gnu"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::RelationObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "relid",
                    "estimated_rows",
                    "page_count",
                    "seq_scan",
                    "seq_tup_read",
                    "idx_scan",
                    "idx_tup_fetch",
                    "n_tup_ins",
                    "n_tup_upd",
                    "n_tup_del",
                    "n_tup_hot_upd",
                    "n_live_tup",
                    "n_dead_tup",
                    "n_mod_since_analyze",
                    "n_ins_since_vacuum",
                    "last_vacuum",
                    "last_autovacuum",
                    "last_analyze",
                    "last_autoanalyze",
                    "vacuum_count",
                    "autovacuum_count",
                    "analyze_count",
                    "autoanalyze_count",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("16513"),
                    Some("1000"),
                    Some("10"),
                    Some("7"),
                    Some("70"),
                    Some("3"),
                    Some("12"),
                    Some("5"),
                    Some("4"),
                    Some("2"),
                    Some("3"),
                    Some("900"),
                    Some("10"),
                    Some("6"),
                    Some("1"),
                    Some("2026-01-01 00:00:00+00"),
                    None,
                    Some("2026-01-02 00:00:00+00"),
                    None,
                    Some("2"),
                    Some("1"),
                    Some("2"),
                    Some("1"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::RelationObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "relid",
                    "total_size_bytes",
                    "relation_size_bytes",
                    "indexes_size_bytes",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("16513"),
                    Some("24576"),
                    Some("8192"),
                    Some("16384"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::RelationObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "stats_reset",
                    "total_vacuum_time",
                    "total_autovacuum_time",
                    "total_analyze_time",
                    "total_autoanalyze_time",
                    "row_json",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("2026-01-01 00:00:00+00"),
                    None,
                    None,
                    None,
                    None,
                    Some("{\"relname\":\"users\"}"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::IndexObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "index_name",
                    "relid",
                    "indexrelid",
                    "idx_scan",
                    "idx_tup_read",
                    "idx_tup_fetch",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("users_email_idx"),
                    Some("16513"),
                    Some("16523"),
                    Some("5"),
                    Some("10"),
                    Some("8"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::IndexObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "index_name",
                    "indexrelid",
                    "size_bytes",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("users_email_idx"),
                    Some("16523"),
                    Some("16384"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::IndexObservations,
            rs(
                &[
                    "catalog_name",
                    "schema_name",
                    "table_name",
                    "index_name",
                    "last_idx_scan",
                    "row_json",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("app"),
                    Some("users"),
                    Some("users_email_idx"),
                    Some("2026-01-03 00:00:00+00"),
                    Some("{\"indexrelname\":\"users_email_idx\"}"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::Settings,
            rs(
                &[
                    "name",
                    "setting",
                    "unit",
                    "source",
                    "context",
                    "vartype",
                    "boot_val",
                    "reset_val",
                    "pending_restart",
                ],
                vec![
                    r(&[
                        Some("work_mem"),
                        Some("4096"),
                        Some("kB"),
                        Some("default"),
                        Some("user"),
                        Some("integer"),
                        Some("4096"),
                        Some("4096"),
                        Some("f"),
                    ]),
                    r(&[
                        Some("search_path"),
                        Some("\"$user\", public"),
                        None,
                        Some("user"),
                        Some("user"),
                        Some("string"),
                        None,
                        Some("\"$user\", public"),
                        Some("f"),
                    ]),
                    r(&[
                        Some("default_transaction_read_only"),
                        Some("off"),
                        None,
                        Some("default"),
                        Some("user"),
                        Some("bool"),
                        Some("off"),
                        Some("off"),
                        Some("f"),
                    ]),
                ],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &[
                    "database",
                    "numbackends",
                    "xact_commit",
                    "xact_rollback",
                    "blks_read",
                    "blks_hit",
                    "tup_returned",
                    "tup_fetched",
                    "tup_inserted",
                    "tup_updated",
                    "tup_deleted",
                    "conflicts",
                    "temp_files",
                    "temp_bytes",
                    "deadlocks",
                    "blk_read_time",
                    "blk_write_time",
                    "session_time",
                    "active_time",
                    "idle_in_transaction_time",
                    "sessions",
                    "sessions_abandoned",
                    "sessions_fatal",
                    "sessions_killed",
                    "db_stats_reset",
                    "buffers_clean",
                    "maxwritten_clean",
                    "buffers_alloc",
                    "bgwriter_stats_reset",
                ],
                vec![r(&[
                    Some("appdb"),
                    Some("3"),
                    Some("100"),
                    Some("2"),
                    Some("50"),
                    Some("500"),
                    Some("1000"),
                    Some("800"),
                    Some("10"),
                    Some("20"),
                    Some("5"),
                    Some("0"),
                    Some("1"),
                    Some("1024"),
                    Some("0"),
                    Some("1.5"),
                    Some("2.5"),
                    Some("300"),
                    Some("200"),
                    Some("10"),
                    Some("4"),
                    Some("1"),
                    Some("0"),
                    Some("0"),
                    Some("2026-01-01 00:00:00+00"),
                    Some("5"),
                    Some("1"),
                    Some("8"),
                    Some("2026-01-01 00:00:00+00"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::Sessions,
            rs(
                &[
                    "pid",
                    "database_name",
                    "user_name",
                    "application_name",
                    "client_addr",
                    "client_hostname",
                    "client_port",
                    "backend_start",
                    "xact_start",
                    "query_start",
                    "state_change",
                    "wait_event_type",
                    "wait_event",
                    "state",
                    "backend_type",
                    "leader_pid",
                    "query_id",
                    "query_fingerprint",
                    "elapsed_ms",
                ],
                vec![r(&[
                    Some("123"),
                    Some("appdb"),
                    Some("appuser"),
                    Some("psql"),
                    Some("127.0.0.1"),
                    None,
                    Some("54321"),
                    Some("2026-01-01 00:00:00+00"),
                    Some("2026-01-01 00:00:01+00"),
                    Some("2026-01-01 00:00:02+00"),
                    Some("2026-01-01 00:00:02+00"),
                    Some("Client"),
                    Some("ClientRead"),
                    Some("active"),
                    Some("client backend"),
                    None,
                    Some("999"),
                    Some("7c8d86f46a4097001ad880bd760d610d"),
                    Some("12.5"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::Locks,
            rs(
                &[
                    "locktype",
                    "database_oid",
                    "database_name",
                    "relation_oid",
                    "schema_name",
                    "relation_name",
                    "relation_kind",
                    "page",
                    "tuple",
                    "virtualxid",
                    "transactionid",
                    "classid",
                    "objid",
                    "objsubid",
                    "virtualtransaction",
                    "pid",
                    "mode",
                    "granted",
                    "fastpath",
                    "waitstart",
                ],
                vec![
                    r(&[
                        Some("relation"),
                        Some("5"),
                        Some("appdb"),
                        Some("16513"),
                        Some("app"),
                        Some("users"),
                        Some("r"),
                        None,
                        None,
                        None,
                        Some("123"),
                        None,
                        None,
                        None,
                        Some("42/1"),
                        Some("123"),
                        Some("AccessShareLock"),
                        Some("t"),
                        Some("f"),
                        None,
                    ]),
                    r(&[
                        Some("relation"),
                        Some("5"),
                        Some("appdb"),
                        Some("16513"),
                        Some("app"),
                        Some("users"),
                        Some("r"),
                        None,
                        None,
                        None,
                        Some("456"),
                        None,
                        None,
                        None,
                        Some("43/2"),
                        Some("456"),
                        Some("RowExclusiveLock"),
                        Some("f"),
                        Some("f"),
                        Some("2026-01-01 00:00:00+00"),
                    ]),
                ],
            ),
        ),
        (
            MetadataQueryKind::QueryObservations,
            rs(
                &[
                    "queryid",
                    "dbid",
                    "userid",
                    "database_name",
                    "user_name",
                    "calls",
                    "row_count",
                    "total_exec_time",
                    "mean_exec_time",
                    "min_exec_time",
                    "max_exec_time",
                    "stddev_exec_time",
                    "shared_blks_hit",
                    "shared_blks_read",
                    "shared_blks_dirtied",
                    "shared_blks_written",
                    "temp_blks_read",
                    "temp_blks_written",
                ],
                vec![r(&[
                    Some("-123"),
                    Some("5"),
                    Some("10"),
                    Some("appdb"),
                    Some("appuser"),
                    Some("7"),
                    Some("42"),
                    Some("12.5"),
                    Some("1.7857142857"),
                    Some("0.1"),
                    Some("3.0"),
                    Some("0.5"),
                    Some("100"),
                    Some("10"),
                    Some("2"),
                    Some("1"),
                    Some("0"),
                    Some("0"),
                ])],
            ),
        ),
    ]
}

#[test]
fn pg_observability_query_plan_and_decoding() {
    let request = IntrospectRequest::new(Dialect::Pg)
        .with_schema("app")
        .with_relation("users");
    let queries = observability_queries(&request);
    let kinds: HashSet<MetadataQueryKind> = queries.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::ServerInfo,
        MetadataQueryKind::RelationObservations,
        MetadataQueryKind::IndexObservations,
        MetadataQueryKind::Settings,
        MetadataQueryKind::ServerStatus,
        MetadataQueryKind::Sessions,
        MetadataQueryKind::Locks,
        MetadataQueryKind::QueryObservations,
    ] {
        assert!(kinds.contains(&kind), "missing observability kind {kind:?}");
    }
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::ServerInfo && q.optional));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::QueryObservations && q.optional));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Settings && q.sql.contains("pg_settings")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::Sessions && q.sql.contains("md5(query)")));
    assert!(queries.iter().any(|q| q.kind == MetadataQueryKind::Locks
        && q.sql.contains("pg_locks")
        && q.sql.contains("pg_class")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::RelationObservations
            && q.sql.contains("'app'")
            && q.sql.contains("'users'")));
    assert!(queries
        .iter()
        .any(|q| q.kind == MetadataQueryKind::IndexObservations
            && q.sql.contains("'app'")
            && q.sql.contains("'users'")));

    let results = synthetic_observability_results();
    let observability =
        decode_observability(Dialect::Pg, &results).expect("decode PG observability");
    let capabilities = observability.capabilities();
    assert_eq!(capabilities.server_version.as_deref(), Some("17.8"));
    assert!(capabilities.runtime_relation_stats);
    assert!(capabilities.runtime_index_stats);
    assert!(capabilities.server_settings);
    assert!(capabilities.sessions_activity);
    assert!(capabilities.locks);
    assert!(capabilities.server_status);
    assert!(capabilities.statement_stats);
    assert!(!capabilities.execution_profiles);
    assert!(!capabilities.query_feedback);
    assert!(!capabilities.explain_estimates);
    assert!(!capabilities.explain_analyze);

    let settings = observability.settings();
    assert!(!settings.is_empty());
    for key in settings.keys() {
        assert!(key.starts_with("pg."), "setting key must be pg.*: {key}");
    }
    assert_eq!(settings.get("pg.work_mem").map(String::as_str), Some("4096"));
    assert_eq!(
        settings.get("pg.search_path").map(String::as_str),
        Some("\"$user\", public")
    );
    assert_eq!(
        settings.get("pg.default_transaction_read_only").map(String::as_str),
        Some("off")
    );

    let server_status = observability.server_status();
    assert!(!server_status.is_empty());
    for key in server_status.keys() {
        assert!(key.starts_with("pg."), "server_status key must be pg.*: {key}");
    }
    assert_eq!(server_status.get("pg.server_version").map(String::as_str), Some("17.8"));
    assert_eq!(server_status.get("pg.block_size").map(String::as_str), Some("8192"));
    assert_eq!(server_status.get("pg.numbackends").map(String::as_str), Some("3"));
    assert_eq!(server_status.get("pg.xact_commit").map(String::as_str), Some("100"));
    assert_eq!(server_status.get("pg.buffers_clean").map(String::as_str), Some("5"));

    // Relation observations merged stats + sizes + optional extras.
    let relation = observability
        .relation(&obj("appdb", "app", "users"))
        .expect("users relation observation");
    assert_eq!(relation.estimated_rows, Some(1000));
    assert_eq!(relation.live_rows, Some(900));
    assert_eq!(relation.dead_rows, Some(10));
    assert_eq!(relation.inserts, Some(5));
    assert_eq!(relation.updates, Some(4));
    assert_eq!(relation.deletes, Some(2));
    assert_eq!(relation.hot_updates, Some(3));
    assert_eq!(relation.sequential_scans, Some(7));
    assert_eq!(relation.sequential_tuples_read, Some(70));
    assert_eq!(relation.index_scans, Some(3));
    assert_eq!(relation.index_tuples_fetched, Some(12));
    assert_eq!(relation.last_analyzed.as_deref(), Some("2026-01-02 00:00:00+00"));
    assert_eq!(relation.last_vacuum.as_deref(), Some("2026-01-01 00:00:00+00"));
    assert_eq!(relation.stats_reset.as_deref(), Some("2026-01-01 00:00:00+00"));
    assert_eq!(relation.extra.get("pg.total_size_bytes").map(String::as_str), Some("24576"));
    assert_eq!(relation.extra.get("pg.vacuum_count").map(String::as_str), Some("2"));
    assert_eq!(relation.extra.get("pg.row_json").map(String::as_str), Some("{\"relname\":\"users\"}"));
    for key in relation.extra.keys() {
        assert!(key.starts_with("pg."), "relation extra key must be pg.*: {key}");
    }
    assert_eq!(observability.relations().len(), 1);

    // Index observations merged stats + size + optional last scan.
    let index = observability
        .index(&obj("appdb", "app", "users"), "users_email_idx")
        .expect("users_email_idx observation");
    assert_eq!(index.scans, Some(5));
    assert_eq!(index.tuples_read, Some(10));
    assert_eq!(index.tuples_fetched, Some(8));
    assert_eq!(index.size_bytes, Some(16384));
    assert_eq!(index.last_used.as_deref(), Some("2026-01-03 00:00:00+00"));
    assert_eq!(index.extra.get("pg.indexrelid").map(String::as_str), Some("16523"));
    for key in index.extra.keys() {
        assert!(key.starts_with("pg."), "index extra key must be pg.*: {key}");
    }
    assert_eq!(observability.indexes().len(), 1);

    // Sessions: no raw SQL, md5 fingerprint + structured fields/extras.
    let sessions = observability.sessions();
    assert_eq!(sessions.len(), 1);
    let session = &sessions[0];
    assert_eq!(session.session_id, "123");
    assert_eq!(session.user.as_deref(), Some("appuser"));
    assert_eq!(session.database.as_deref(), Some("appdb"));
    assert_eq!(session.state.as_deref(), Some("active"));
    assert_eq!(session.query_fingerprint.as_deref(), Some("7c8d86f46a4097001ad880bd760d610d"));
    assert_eq!(session.elapsed_ms, Some(12.5));
    assert_eq!(session.wait_event.as_deref(), Some("ClientRead"));
    assert_eq!(session.client_addr.as_deref(), Some("127.0.0.1"));
    assert_eq!(session.backend_type.as_deref(), Some("client backend"));
    assert_eq!(session.extra.get("pg.wait_event_type").map(String::as_str), Some("Client"));
    assert_eq!(session.extra.get("pg.query_id").map(String::as_str), Some("999"));
    for key in session.extra.keys() {
        assert!(key.starts_with("pg."), "session extra key must be pg.*: {key}");
    }

    // Locks: held vs waiting rows.
    let locks = observability.locks();
    assert_eq!(locks.len(), 2);
    let held = locks.iter().find(|l| l.holder.as_deref() == Some("123")).unwrap();
    assert_eq!(held.lock_type.as_deref(), Some("relation"));
    assert_eq!(held.database.as_deref(), Some("appdb"));
    assert_eq!(held.relation, Some(obj("appdb", "app", "users")));
    assert_eq!(held.mode.as_deref(), Some("AccessShareLock"));
    assert_eq!(held.granted, Some(true));
    assert_eq!(held.waiter, None);
    let waiting = locks.iter().find(|l| l.waiter.as_deref() == Some("456")).unwrap();
    assert_eq!(waiting.granted, Some(false));
    assert_eq!(waiting.holder, None);
    assert_eq!(waiting.extra.get("pg.waitstart").map(String::as_str), Some("2026-01-01 00:00:00+00"));
    for lock in &locks {
        for key in lock.extra.keys() {
            assert!(key.starts_with("pg."), "lock extra key must be pg.*: {key}");
        }
    }

    // pg_stat_statements query observations keyed by queryid fingerprint.
    let query = observability
        .query_observation_by_fingerprint("-123")
        .expect("query observation by queryid fingerprint");
    assert_eq!(query.query_fingerprint.as_deref(), Some("-123"));
    assert_eq!(query.database.as_deref(), Some("appdb"));
    assert_eq!(query.user.as_deref(), Some("appuser"));
    assert_eq!(query.calls, Some(7));
    assert_eq!(query.total_rows, Some(42));
    assert_eq!(query.actual_rows, Some(42));
    assert_eq!(query.actual_elapsed_us, Some(12500));
    assert_eq!(query.mean_elapsed_us, Some(1786));
    assert_eq!(query.plan_hash, None);
    assert_eq!(query.extra.get("pg.shared_blks_hit").map(String::as_str), Some("100"));
    for key in query.extra.keys() {
        assert!(key.starts_with("pg."), "query extra key must be pg.*: {key}");
    }
    assert_eq!(observability.query_observations().len(), 1);
}

#[test]
fn pg_collect_observability_with_closure_executor_skips_optional_failures() {
    let request = IntrospectRequest::new(Dialect::Pg);
    let results = synthetic_observability_results();

    // Successful collection: executor yields synthetic rows in query-plan order.
    let mut call_index: HashMap<MetadataQueryKind, usize> = HashMap::new();
    let mut executor = |query: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
        let position = {
            let slot = call_index.entry(query.kind).or_insert(0);
            let current = *slot;
            *slot += 1;
            current
        };
        let matching: Vec<&MetadataResultSet> = results
            .iter()
            .filter(|(kind, _)| *kind == query.kind)
            .map(|(_, rs)| rs)
            .collect();
        if let Some(result) = matching.get(position) {
            Ok((*result).clone())
        } else if query.optional {
            Err(MetaError::new("optional query unavailable"))
        } else {
            Err(MetaError::new(format!("missing synthetic result for {:?}", query.kind)))
        }
    };
    let observability = collect_observability(&mut executor, &request)
        .expect("collect_observability via closure executor");
    assert!(observability.capabilities().statement_stats);
    assert_eq!(
        observability.capabilities().server_version.as_deref(),
        Some("17.8")
    );
    assert_eq!(
        observability
            .relation(&obj("appdb", "app", "users"))
            .and_then(|obs| obs.live_rows),
        Some(900)
    );

    // Optional query failures (ServerInfo + QueryObservations) are skipped and
    // capabilities must not claim the unavailable families.
    let mut unavailable_index: HashMap<MetadataQueryKind, usize> = HashMap::new();
    let mut failing_optional = |query: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
        if matches!(
            query.kind,
            MetadataQueryKind::ServerInfo | MetadataQueryKind::QueryObservations
        ) {
            assert!(query.optional);
            return Err(MetaError::new("optional observability query unavailable"));
        }
        let position = {
            let slot = unavailable_index.entry(query.kind).or_insert(0);
            let current = *slot;
            *slot += 1;
            current
        };
        let matching: Vec<&MetadataResultSet> = results
            .iter()
            .filter(|(kind, _)| *kind == query.kind)
            .map(|(_, rs)| rs)
            .collect();
        if let Some(result) = matching.get(position) {
            Ok((*result).clone())
        } else if query.optional {
            Err(MetaError::new("optional size query unavailable"))
        } else {
            Err(MetaError::new("missing synthetic result"))
        }
    };
    let observability = collect_observability(&mut failing_optional, &request)
        .expect("collect_observability skips optional failures");
    let caps = observability.capabilities();
    assert_eq!(caps.server_version, None);
    assert!(!caps.statement_stats);
    assert!(caps.runtime_relation_stats);
    assert!(caps.runtime_index_stats);
    assert!(caps.server_settings);
    assert!(caps.locks);
    assert!(caps.sessions_activity);
    assert!(caps.server_status);
    assert!(observability.query_observations().is_empty());

    // Empty results produce conservative capabilities.
    let empty = decode_observability(Dialect::Pg, &[]).expect("decode empty observability");
    let caps = empty.capabilities();
    assert_eq!(caps, dendro_parse::meta::ObservabilityCapabilities::default());
    assert!(empty.settings().is_empty());
    assert!(empty.server_status().is_empty());
}

#[test]
fn live_pg17_queries_if_available() {
    let Ok(psql) = std::env::var("DENDRO_PG_PSQL") else {
        return;
    };
    let dsn = std::env::var("DENDRO_PG_DSN")
        .unwrap_or_else(|_| "postgres".to_string());
    let request = IntrospectRequest::new(Dialect::Pg);

    let mut queries: Vec<(String, String, bool)> = Vec::new();
    for query in introspection_queries(Dialect::Pg, &request) {
        // Core + supplemental queries; optional failures are tolerated.
        queries.push((
            format!("introspection:{:?}", query.kind),
            query.sql,
            query.optional,
        ));
    }
    for query in supplemental_queries(&request) {
        // Keep explicit supplemental verification independent of the core
        // introspection dispatcher.
        queries.push((
            format!("supplemental:{:?}", query.kind),
            query.sql,
            query.optional,
        ));
    }
    for query in observability_queries(&request) {
        queries.push((
            format!("observability:{:?}", query.kind),
            query.sql,
            query.optional,
        ));
    }

    for (label, sql, optional) in queries {
        let mut child = Command::new(&psql)
            .args([
                "-X",
                "-v",
                "ON_ERROR_STOP=1",
                "-At",
                "--dbname",
                &dsn,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn psql");
        {
            let stdin = child.stdin.as_mut().expect("psql stdin");
            stdin.write_all(sql.as_bytes()).expect("write SQL to psql");
            stdin.write_all(b";\n").expect("write SQL terminator");
        }
        let output = child.wait_with_output().expect("wait for psql");
        let require_optional = std::env::var("DENDRO_PG_REQUIRE_OPTIONAL").is_ok();
        if !output.status.success() && (!optional || require_optional) {
            panic!(
                "live PG query failed for {label}:\n{}\nSQL:\n{}",
                String::from_utf8_lossy(&output.stderr),
                sql
            );
        }
    }
}
