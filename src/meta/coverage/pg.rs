//! PostgreSQL comprehensive metadata + observability coverage.
//!
//! Supplemental catalog queries cover the PostgreSQL object families that are
//! not part of the core table/column/constraint/index/trigger/statistics
//! introspection plan: sequences, types/enums/domains/ranges, routines and
//! their parameters, operators, casts, extensions, row-level security
//! policies, partition/inheritance trees, ACL privileges, tablespaces,
//! extended statistics, collations and the remaining generic catalog objects
//! (publications, subscriptions, foreign servers/wrappers, rules, event
//! triggers, conversions and foreign tables).
//!
//! Runtime observability queries cover server info, per-relation/index stats,
//! GUC settings, database/bgwriter status, sessions, locks and optional
//! `pg_stat_statements` execution aggregates.  Every dialect-owned attribute is
//! namespace-prefixed with `pg.`.

use std::collections::{BTreeMap, HashMap};

use dendro_ir::meta::{
    insert_dialect_attr, namespaced_attr_key, CatalogObjectMetadata, ConstraintDialectAttrs,
    ConstraintKind, ConstraintMetadata, ExtendedStatisticsMetadata, ExtensionMetadata, MetaResult,
    MetaValue, MetadataSnapshot, ObjectName, PartitionMetadata, PgConstraintAttrs, PolicyMetadata,
    PrivilegeMetadata, RoutineKind, RoutineMetadata, SequenceMetadata, SqlType, TablespaceMetadata,
    TypeMetadata, TypeObjectKind,
};
use dendro_ir::observe::{
    IndexObservation, InMemoryObservability, LockObservation, ObservabilityCapabilities,
    QueryObservation, RelationObservation, SessionObservation,
};

use crate::meta::introspect::{parse_sql_type, IntrospectDialect};
use crate::meta::unified::{
    IntrospectRequest, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

use super::results_of;

const PG_NS: &str = "pg";

// ---------------------------------------------------------------------------
// Small SQL / cell helpers
// ---------------------------------------------------------------------------

fn sql_lit(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn push_and(where_clause: &mut String, condition: String) {
    if !condition.is_empty() {
        where_clause.push_str(" AND ");
        where_clause.push_str(&condition);
    }
}

fn push_schema_filter(where_clause: &mut String, column: &str, schema: Option<&str>) {
    if let Some(schema) = schema {
        push_and(where_clause, format!("{column} = {}", sql_lit(schema)));
    }
}

fn push_relation_filter(where_clause: &mut String, column: &str, relation: Option<&str>) {
    if let Some(relation) = relation {
        push_and(where_clause, format!("{column} = {}", sql_lit(relation)));
    }
}

fn parse_pg_type(raw: &str) -> SqlType {
    parse_sql_type(IntrospectDialect::Pg, raw)
}

fn parse_meta_cell(raw: &str) -> Option<MetaValue> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return None;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "t" | "true" => return Some(MetaValue::Bool(true)),
        "f" | "false" => return Some(MetaValue::Bool(false)),
        _ => {}
    }
    if let Ok(value) = trimmed.parse::<i64>() {
        return Some(MetaValue::Int(value));
    }
    Some(MetaValue::Text(raw.to_string()))
}

fn normalized_attr_key(column: &str) -> String {
    column
        .trim()
        .trim_start_matches("pg.")
        .replace('.', "_")
        .to_ascii_lowercase()
}

fn insert_all_columns_meta(
    attrs: &mut BTreeMap<String, MetaValue>,
    rs: &MetadataResultSet,
    row: usize,
) {
    for (idx, column) in rs.columns.iter().enumerate() {
        let Some(Some(raw)) = rs.rows.get(row).and_then(|r| r.get(idx)) else {
            continue;
        };
        if let Some(value) = parse_meta_cell(raw) {
            let key = normalized_attr_key(column);
            if !key.is_empty() {
                insert_dialect_attr(attrs, PG_NS, &key, value);
            }
        }
    }
}

fn row_attrs(rs: &MetadataResultSet, row: usize) -> BTreeMap<String, MetaValue> {
    let mut attrs = BTreeMap::new();
    insert_all_columns_meta(&mut attrs, rs, row);
    attrs
}

fn insert_all_string_columns(
    extra: &mut BTreeMap<String, String>,
    rs: &MetadataResultSet,
    row: usize,
) {
    for (idx, column) in rs.columns.iter().enumerate() {
        let Some(Some(raw)) = rs.rows.get(row).and_then(|r| r.get(idx)) else {
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
            continue;
        }
        let key = normalized_attr_key(column);
        if !key.is_empty() {
            extra.insert(namespaced_attr_key(PG_NS, &key), raw.to_string());
        }
    }
}

fn first_nonempty(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| rs.nonempty(row, name))
}

fn first_u64(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<u64> {
    names.iter().find_map(|name| rs.u64(row, name))
}

fn first_i64(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<i64> {
    names.iter().find_map(|name| rs.i64(row, name))
}

fn first_f64(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<f64> {
    names.iter().find_map(|name| rs.f64(row, name))
}

fn first_boolish(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<bool> {
    names.iter().find_map(|name| rs.boolish(row, name))
}

fn set_some<T>(slot: &mut Option<T>, value: Option<T>) {
    if value.is_some() {
        *slot = value;
    }
}

// ---------------------------------------------------------------------------
// Supplemental catalog queries
// ---------------------------------------------------------------------------

fn pg_sequences_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, c.relname AS sequence_name, \
         c.oid::text AS sequence_oid, \
         format_type(s.seqtypid, NULL) AS raw_type, \
         s.seqstart::text AS start_value, s.seqincrement::text AS increment_by, \
         s.seqmin::text AS min_value, s.seqmax::text AS max_value, \
         s.seqcache::text AS cache_size, s.seqcycle AS cycle, \
         pg_get_userbyid(c.relowner) AS owner, \
         c.relpersistence::text AS persistence, \
         obj_description(c.oid, 'pg_class') AS comment, \
         own.schema_name AS owned_by_schema, own.table_name AS owned_by_table, \
         own.column_name AS owned_by_column, own.dep_type AS owned_by_dep_type \
         FROM pg_sequence s \
         JOIN pg_class c ON c.oid = s.seqrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         LEFT JOIN LATERAL ( \
           SELECT dn.nspname AS schema_name, dc.relname AS table_name, \
                  a.attname AS column_name, d.deptype::text AS dep_type \
           FROM pg_depend d \
           JOIN pg_class dc ON dc.oid = d.refobjid \
           JOIN pg_namespace dn ON dn.oid = dc.relnamespace \
           LEFT JOIN pg_attribute a ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid \
           WHERE d.objid = c.oid AND d.classid = 'pg_class'::regclass \
             AND d.refclassid = 'pg_class'::regclass AND d.deptype IN ('a','i') \
           LIMIT 1 \
         ) own ON true \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname"
    )
}

fn pg_sequence_values_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "schemaname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "schemaname", request.schema);
    push_relation_filter(&mut where_clause, "sequencename", request.relation);
    format!(
        "SELECT current_database() AS catalog_name,          schemaname AS schema_name, sequencename AS sequence_name,          sequenceowner AS owner, data_type AS raw_type,          last_value::text AS last_value          FROM pg_sequences          WHERE {where_clause}          ORDER BY schemaname, sequencename"
    )
}

fn pg_types_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, t.typname AS type_name, t.oid::text AS type_oid, \
         t.typtype::text AS type_kind, t.typcategory::text AS category, \
         format_type(t.oid, t.typtypmod) AS formatted_type, \
         CASE WHEN t.typbasetype <> 0 THEN format_type(t.typbasetype, t.typtypmod) ELSE NULL END AS base_type, \
         t.typbasetype::text AS base_type_oid, \
         t.typnotnull AS not_null, t.typdefault AS default_value, \
         t.typdelim::text AS delimiter, t.typrelid::text AS relation_oid, \
         c.relkind::text AS relation_kind, \
         t.typelem::text AS element_oid, t.typarray::text AS array_oid, \
         t.typndims AS ndims, t.typlen AS typlen, t.typbyval AS byval, \
         t.typalign::text AS alignment, t.typstorage::text AS storage, \
         t.typispreferred AS is_preferred, t.typisdefined AS is_defined, \
         CASE WHEN t.typtype = 'c' THEN ARRAY( \
           SELECT a.attname || ' ' || format_type(a.atttypid, a.atttypmod) \
           FROM pg_attribute a \
           WHERE a.attrelid = t.typrelid AND a.attnum > 0 AND NOT a.attisdropped \
           ORDER BY a.attnum)::text END AS composite_attributes, \
         rng.rngsubtype::text AS range_subtype_oid, \
         rn.nspname AS range_subtype_schema, rt.typname AS range_subtype, \
         rng.rngmultitypid::text AS multirange_oid, \
         pg_get_userbyid(t.typowner) AS owner, \
         t.typacl::text AS acl, \
         obj_description(t.oid, 'pg_type') AS comment, \
         dc.conname AS domain_constraint_name, \
         dc.condef AS domain_constraint_def, \
         dc.convalidated AS domain_constraint_validated, \
         dc.condeferrable AS domain_constraint_deferrable, \
         dc.condeferred AS domain_constraint_deferred, \
         dc.connoinherit AS domain_constraint_no_inherit, \
         dc.comment AS domain_constraint_comment \
         FROM pg_type t \
         JOIN pg_namespace n ON n.oid = t.typnamespace \
         LEFT JOIN pg_class c ON c.oid = t.typrelid \
         LEFT JOIN pg_range rng ON rng.rngtypid = t.oid \
         LEFT JOIN pg_type rt ON rt.oid = rng.rngsubtype \
         LEFT JOIN pg_namespace rn ON rn.oid = rt.typnamespace \
         LEFT JOIN LATERAL ( \
           SELECT con.conname, pg_get_constraintdef(con.oid, true) AS condef, \
                  con.convalidated, con.condeferrable, con.condeferred, con.connoinherit, \
                  obj_description(con.oid, 'pg_constraint') AS comment \
           FROM pg_constraint con WHERE con.contypid = t.oid ORDER BY con.conname \
         ) dc ON true \
         WHERE {where_clause} \
           AND t.typtype IN ('b','c','d','e','r','m') \
           AND NOT (t.typtype = 'b' AND t.typelem <> 0 AND t.typcategory = 'A') \
           AND NOT (t.typtype = 'c' AND COALESCE(c.relkind, 'c') <> 'c') \
         ORDER BY n.nspname, t.typname, dc.conname"
    )
}

fn pg_type_members_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, t.typname AS type_name, \
         e.enumlabel AS label, e.enumsortorder::text AS sort_order, \
         e.oid::text AS member_oid \
         FROM pg_enum e \
         JOIN pg_type t ON t.oid = e.enumtypid \
         JOIN pg_namespace n ON n.oid = t.typnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, t.typname, e.enumsortorder"
    )
}

fn pg_routines_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, p.proname AS routine_name, p.oid::text AS routine_oid, \
         p.prokind::text AS kind_code, \
         l.lanname AS language, \
         p.prosecdef AS security_definer, p.proleakproof AS leakproof, \
         p.proisstrict AS strict, p.proretset AS returns_set, \
         p.provolatile::text AS volatility_code, \
         p.proparallel::text AS parallel_safety, \
         p.pronargs AS arg_count, p.pronargdefaults AS default_arg_count, \
         p.procost AS cost, p.prorows AS row_count_estimate, \
         p.provariadic::text AS variadic_oid, p.prosupport::text AS support_oid, \
         format_type(p.prorettype, NULL) AS return_type, \
         p.prorettype::text AS return_type_oid, \
         pg_get_function_arguments(p.oid) AS arguments, \
         pg_get_function_identity_arguments(p.oid) AS identity_arguments, \
         pg_get_function_result(p.oid) AS result_signature, \
         CASE WHEN p.prokind IN ('f','p','w') THEN pg_get_functiondef(p.oid) END AS definition, \
         p.prosrc AS source, \
         p.proconfig::text AS config, \
         pg_get_userbyid(p.proowner) AS owner, \
         p.proacl::text AS acl, \
         obj_description(p.oid, 'pg_proc') AS comment, \
         a.aggfnoid::text AS agg_fn_oid, a.aggkind::text AS agg_kind, \
         a.aggnumdirectargs::text AS agg_num_direct_args, \
         a.aggtransfn::regproc::text AS agg_transfn, \
         a.aggfinalfn::regproc::text AS agg_finalfn, \
         a.aggcombinefn::regproc::text AS agg_combinefn, \
         a.aggserialfn::regproc::text AS agg_serialfn, \
         a.aggdeserialfn::regproc::text AS agg_deserialfn, \
         a.aggmtransfn::regproc::text AS agg_mtransfn, \
         a.aggminvtransfn::regproc::text AS agg_minvtransfn, \
         a.aggmfinalfn::regproc::text AS agg_mfinalfn, \
         CASE WHEN a.aggfnoid IS NOT NULL THEN format_type(a.aggtranstype, NULL) END AS agg_trans_type, \
         a.agginitval AS agg_initval, a.aggminitval AS agg_minitval, \
         a.aggsortop::text AS agg_sortop_oid, a.aggtransspace::text AS agg_trans_space, \
         a.aggmtranstype::text AS agg_mtrans_type, a.aggmtransspace::text AS agg_mtrans_space \
         FROM pg_proc p \
         JOIN pg_namespace n ON n.oid = p.pronamespace \
         LEFT JOIN pg_language l ON l.oid = p.prolang \
         LEFT JOIN pg_aggregate a ON a.aggfnoid = p.oid \
         WHERE {where_clause} AND p.prokind IN ('f','p','a','w') \
         ORDER BY n.nspname, p.proname, p.oid"
    )
}

fn pg_routine_parameters_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, p.proname AS routine_name, p.oid::text AS routine_oid, \
         u.ord::text AS ordinal, \
         COALESCE(p.proargmodes[u.ord::int], 'i') AS mode, \
         COALESCE(p.proargnames[u.ord::int], '') AS parameter_name, \
         format_type(u.typoid, NULL) AS parameter_type, \
         u.typoid::text AS type_oid \
         FROM pg_proc p \
         JOIN pg_namespace n ON n.oid = p.pronamespace \
         CROSS JOIN LATERAL unnest(COALESCE(p.proallargtypes, p.proargtypes::oid[])) WITH ORDINALITY AS u(typoid, ord) \
         WHERE {where_clause} AND p.prokind IN ('f','p','a','w') \
         ORDER BY n.nspname, p.proname, p.oid, u.ord"
    )
}

fn pg_operators_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, o.oprname AS operator_name, o.oid::text AS operator_oid, \
         o.oprkind::text AS operator_kind, o.oprcanmerge AS can_merge, o.oprcanhash AS can_hash, \
         CASE WHEN o.oprleft = 0 THEN NULL ELSE format_type(o.oprleft, NULL) END AS left_type, \
         format_type(o.oprright, NULL) AS right_type, \
         CASE WHEN o.oprresult = 0 THEN NULL ELSE format_type(o.oprresult, NULL) END AS result_type, \
         o.oprleft::text AS left_type_oid, o.oprright::text AS right_type_oid, \
         o.oprresult::text AS result_type_oid, \
         pg_get_userbyid(o.oprowner) AS owner, \
         com.oprname AS commutator_name, comn.nspname AS commutator_schema, \
         neg.oprname AS negator_name, negn.nspname AS negator_schema, \
         p.proname AS function_name, pn.nspname AS function_schema, \
         pg_get_function_identity_arguments(p.oid) AS function_arguments, \
         o.oprcode::regproc::text AS function_regproc, \
         CASE WHEN o.oprcom = 0 THEN NULL ELSE o.oprcom::regoperator::text END AS commutator_regoperator, \
         CASE WHEN o.oprnegate = 0 THEN NULL ELSE o.oprnegate::regoperator::text END AS negator_regoperator, \
         o.oprrest::regproc::text AS restriction_estimator, \
         o.oprjoin::regproc::text AS join_estimator, \
         obj_description(o.oid, 'pg_operator') AS comment \
         FROM pg_operator o \
         JOIN pg_namespace n ON n.oid = o.oprnamespace \
         LEFT JOIN pg_operator com ON com.oid = o.oprcom \
         LEFT JOIN pg_namespace comn ON comn.oid = com.oprnamespace \
         LEFT JOIN pg_operator neg ON neg.oid = o.oprnegate \
         LEFT JOIN pg_namespace negn ON negn.oid = neg.oprnamespace \
         LEFT JOIN pg_proc p ON p.oid = o.oprcode \
         LEFT JOIN pg_namespace pn ON pn.oid = p.pronamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, o.oprname, o.oid"
    )
}

fn pg_casts_sql() -> String {
    "SELECT c.oid::text AS cast_oid, \
     format_type(c.castsource, NULL) || ' -> ' || format_type(c.casttarget, NULL) AS object_name, \
     tn.nspname AS schema_name, \
     st.typname AS source_type, sn.nspname AS source_schema, \
     tt.typname AS target_type, tn.nspname AS target_schema, \
     format_type(c.castsource, NULL) AS source_formatted, \
     format_type(c.casttarget, NULL) AS target_formatted, \
     c.castsource::text AS source_type_oid, c.casttarget::text AS target_type_oid, \
     p.proname AS function_name, pn.nspname AS function_schema, \
     pg_get_function_identity_arguments(p.oid) AS function_arguments, \
     c.castcontext::text AS context_code, \
     CASE c.castcontext WHEN 'i' THEN 'implicit' WHEN 'a' THEN 'assignment' WHEN 'e' THEN 'explicit' ELSE c.castcontext::text END AS context_name, \
     c.castmethod::text AS method_code, \
     CASE c.castmethod WHEN 'f' THEN 'function' WHEN 'i' THEN 'inout' WHEN 'b' THEN 'binary' ELSE c.castmethod::text END AS method_name, \
     obj_description(c.oid, 'pg_cast') AS comment \
     FROM pg_cast c \
     JOIN pg_type st ON st.oid = c.castsource \
     JOIN pg_namespace sn ON sn.oid = st.typnamespace \
     JOIN pg_type tt ON tt.oid = c.casttarget \
     JOIN pg_namespace tn ON tn.oid = tt.typnamespace \
     LEFT JOIN pg_proc p ON p.oid = c.castfunc \
     LEFT JOIN pg_namespace pn ON pn.oid = p.pronamespace \
     WHERE NOT (sn.nspname IN ('pg_catalog','information_schema') \
                AND tn.nspname IN ('pg_catalog','information_schema')) \
     ORDER BY c.oid"
    .to_string()
}

fn pg_extensions_sql() -> String {
    "SELECT e.oid::text AS extension_oid, e.extname AS extension_name, \
     n.nspname AS schema_name, e.extversion AS version, \
     e.extrelocatable AS relocatable, \
     pg_get_userbyid(e.extowner) AS owner, \
     e.extconfig::text AS config_tables, e.extcondition::text AS conditions, \
     obj_description(e.oid, 'pg_extension') AS comment \
     FROM pg_extension e \
     LEFT JOIN pg_namespace n ON n.oid = e.extnamespace \
     ORDER BY e.extname"
        .to_string()
}

fn pg_policies_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause =
        "n.nspname NOT IN ('pg_catalog','information_schema') AND c.relkind IN ('r','p')"
            .to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, c.relname AS table_name, c.oid::text AS table_oid, \
         pol.polname AS policy_name, pol.oid::text AS policy_oid, \
         pol.polcmd::text AS command_code, \
         CASE pol.polcmd WHEN 'r' THEN 'select' WHEN 'a' THEN 'insert' WHEN 'w' THEN 'update' WHEN 'd' THEN 'delete' WHEN '*' THEN 'all' ELSE pol.polcmd::text END AS command, \
         pol.polpermissive AS permissive, \
         pg_get_expr(pol.polqual, pol.polrelid) AS using_expression, \
         pg_get_expr(pol.polwithcheck, pol.polrelid) AS with_check_expression, \
         ARRAY(SELECT CASE WHEN r.oid = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(r.oid) END \
               FROM unnest(pol.polroles) AS r(oid))::text AS roles, \
         c.relrowsecurity AS row_security_enabled, \
         c.relforcerowsecurity AS force_row_security, \
         obj_description(pol.oid, 'pg_policy') AS comment \
         FROM pg_policy pol \
         JOIN pg_class c ON c.oid = pol.polrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname, pol.polname"
    )
}

fn pg_partitions_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "cc.relispartition \
         AND cc.relkind IN ('r','p','m','f') AND pc.relkind IN ('r','p','m','f') \
         AND cn.nspname NOT IN ('pg_catalog','information_schema') \
         AND pn.nspname NOT IN ('pg_catalog','information_schema')"
        .to_string();
    if let Some(schema) = request.schema {
        push_and(
            &mut where_clause,
            format!(
                "(cn.nspname = {0} OR pn.nspname = {0})",
                sql_lit(schema)
            ),
        );
    }
    if let Some(relation) = request.relation {
        push_and(
            &mut where_clause,
            format!(
                "(cc.relname = {0} OR pc.relname = {0})",
                sql_lit(relation)
            ),
        );
    }
    format!(
        "SELECT current_database() AS catalog_name, \
         pn.nspname AS parent_schema, pc.relname AS parent_table, pc.oid::text AS parent_oid, \
         cn.nspname AS child_schema, cc.relname AS child_table, cc.oid::text AS child_oid, \
         i.inhseqno::text AS position, \
         pt.partstrat::text AS strategy_code, \
         CASE pt.partstrat WHEN 'r' THEN 'range' WHEN 'l' THEN 'list' WHEN 'h' THEN 'hash' ELSE pt.partstrat::text END AS strategy, \
         pg_get_partkeydef(pc.oid) AS partition_key, \
         pg_get_expr(pt.partexprs, pt.partrelid) AS key_expression, \
         pg_get_expr(cc.relpartbound, cc.oid) AS partition_bound, \
         (pt.partdefid IS NOT NULL AND pt.partdefid = cc.oid) AS is_default, \
         ts.spcname AS tablespace, \
         pg_get_userbyid(cc.relowner) AS owner, \
         obj_description(cc.oid, 'pg_class') AS comment \
         FROM pg_inherits i \
         JOIN pg_class cc ON cc.oid = i.inhrelid \
         JOIN pg_namespace cn ON cn.oid = cc.relnamespace \
         JOIN pg_class pc ON pc.oid = i.inhparent \
         JOIN pg_namespace pn ON pn.oid = pc.relnamespace \
         LEFT JOIN pg_partitioned_table pt ON pt.partrelid = pc.oid \
         LEFT JOIN pg_tablespace ts ON ts.oid = cc.reltablespace \
         WHERE {where_clause} \
         ORDER BY pn.nspname, pc.relname, i.inhseqno"
    )
}

fn pg_inheritance_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "cc.relkind IN ('r','p','m','f') AND pc.relkind IN ('r','p','m','f') \
         AND cn.nspname NOT IN ('pg_catalog','information_schema') \
         AND pn.nspname NOT IN ('pg_catalog','information_schema')"
        .to_string();
    if let Some(schema) = request.schema {
        push_and(
            &mut where_clause,
            format!(
                "(cn.nspname = {0} OR pn.nspname = {0})",
                sql_lit(schema)
            ),
        );
    }
    if let Some(relation) = request.relation {
        push_and(
            &mut where_clause,
            format!(
                "(cc.relname = {0} OR pc.relname = {0})",
                sql_lit(relation)
            ),
        );
    }
    format!(
        "SELECT current_database() AS catalog_name, \
         pn.nspname AS parent_schema, pc.relname AS parent_table, pc.oid::text AS parent_oid, \
         cn.nspname AS child_schema, cc.relname AS child_table, cc.oid::text AS child_oid, \
         i.inhseqno::text AS position, i.inhdetachpending AS detach_pending, \
         cc.relispartition AS is_partition, pc.relkind::text AS parent_kind, \
         cc.relkind::text AS child_kind, \
         obj_description(cc.oid, 'pg_class') AS comment \
         FROM pg_inherits i \
         JOIN pg_class pc ON pc.oid = i.inhparent \
         JOIN pg_namespace pn ON pn.oid = pc.relnamespace \
         JOIN pg_class cc ON cc.oid = i.inhrelid \
         JOIN pg_namespace cn ON cn.oid = cc.relnamespace \
         WHERE {where_clause} \
         ORDER BY pn.nspname, pc.relname, i.inhseqno"
    )
}

fn pg_privileges_sql(request: &IntrospectRequest<'_>) -> String {
    let mut class_where =
        "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut class_where, "n.nspname", request.schema);
    push_relation_filter(&mut class_where, "c.relname", request.relation);
    let mut att_where = "att.attnum > 0 AND NOT att.attisdropped \
         AND n.nspname NOT IN ('pg_catalog','information_schema')"
        .to_string();
    push_schema_filter(&mut att_where, "n.nspname", request.schema);
    push_relation_filter(&mut att_where, "c.relname", request.relation);
    let mut ns_where =
        "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut ns_where, "n.nspname", request.schema);
    let mut proc_where =
        "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut proc_where, "n.nspname", request.schema);
    if let Some(relation) = request.relation {
        push_and(&mut proc_where, format!("p.proname = {}", sql_lit(relation)));
    }
    let mut type_where =
        "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut type_where, "n.nspname", request.schema);
    if let Some(relation) = request.relation {
        push_and(&mut type_where, format!("t.typname = {}", sql_lit(relation)));
    }
    let database_where = request
        .catalog
        .map(|catalog| format!("db.datname = {}", sql_lit(catalog)))
        .unwrap_or_else(|| "db.datname = current_database()".to_string());
    format!(
        "SELECT current_database() AS catalog_name, 'relation'::text AS object_kind, \
         n.nspname AS schema_name, c.relname AS object_name, NULL::text AS column_name, \
         c.relkind::text AS object_subkind, c.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(c.relacl, acldefault(CASE WHEN c.relkind = 'S' THEN 's'::\"char\" ELSE 'r'::\"char\" END, c.relowner))::text AS acl_text \
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
         CROSS JOIN LATERAL aclexplode(COALESCE(c.relacl, acldefault(CASE WHEN c.relkind = 'S' THEN 's'::\"char\" ELSE 'r'::\"char\" END, c.relowner))) a \
         WHERE {class_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'column'::text AS object_kind, \
         n.nspname AS schema_name, c.relname AS object_name, att.attname AS column_name, \
         NULL::text AS object_subkind, c.oid::text AS object_oid, \
         att.attnum::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(att.attacl, acldefault('c'::\"char\", c.relowner))::text AS acl_text \
         FROM pg_attribute att \
         JOIN pg_class c ON c.oid = att.attrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         CROSS JOIN LATERAL aclexplode(COALESCE(att.attacl, acldefault('c'::\"char\", c.relowner))) a \
         WHERE {att_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'schema'::text AS object_kind, \
         NULL::text AS schema_name, n.nspname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, n.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(n.nspacl, acldefault('n'::\"char\", n.nspowner))::text AS acl_text \
         FROM pg_namespace n \
         CROSS JOIN LATERAL aclexplode(COALESCE(n.nspacl, acldefault('n'::\"char\", n.nspowner))) a \
         WHERE {ns_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, \
         CASE p.prokind WHEN 'p' THEN 'procedure' WHEN 'a' THEN 'aggregate' WHEN 'w' THEN 'window' ELSE 'function' END AS object_kind, \
         n.nspname AS schema_name, p.proname AS object_name, NULL::text AS column_name, \
         p.prokind::text AS object_subkind, p.oid::text AS object_oid, \
         pg_get_function_identity_arguments(p.oid) AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(p.proacl, acldefault('f'::\"char\", p.proowner))::text AS acl_text \
         FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
         CROSS JOIN LATERAL aclexplode(COALESCE(p.proacl, acldefault('f'::\"char\", p.proowner))) a \
         WHERE {proc_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'type'::text AS object_kind, \
         n.nspname AS schema_name, t.typname AS object_name, NULL::text AS column_name, \
         t.typtype::text AS object_subkind, t.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(t.typacl, acldefault('T'::\"char\", t.typowner))::text AS acl_text \
         FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
         CROSS JOIN LATERAL aclexplode(COALESCE(t.typacl, acldefault('T'::\"char\", t.typowner))) a \
         WHERE {type_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'database'::text AS object_kind, \
         NULL::text AS schema_name, db.datname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, db.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(db.datacl, acldefault('d'::\"char\", db.datdba))::text AS acl_text \
         FROM pg_database db \
         CROSS JOIN LATERAL aclexplode(COALESCE(db.datacl, acldefault('d'::\"char\", db.datdba))) a \
         WHERE {database_where} \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'tablespace'::text AS object_kind, \
         NULL::text AS schema_name, ts.spcname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, ts.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(ts.spcacl, acldefault('t'::\"char\", ts.spcowner))::text AS acl_text \
         FROM pg_tablespace ts \
         CROSS JOIN LATERAL aclexplode(COALESCE(ts.spcacl, acldefault('t'::\"char\", ts.spcowner))) a \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'language'::text AS object_kind, \
         NULL::text AS schema_name, l.lanname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, l.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(l.lanacl, acldefault('l'::\"char\", l.lanowner))::text AS acl_text \
         FROM pg_language l \
         CROSS JOIN LATERAL aclexplode(COALESCE(l.lanacl, acldefault('l'::\"char\", l.lanowner))) a \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'foreign_data_wrapper'::text AS object_kind, \
         NULL::text AS schema_name, f.fdwname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, f.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(f.fdwacl, acldefault('F'::\"char\", f.fdwowner))::text AS acl_text \
         FROM pg_foreign_data_wrapper f \
         CROSS JOIN LATERAL aclexplode(COALESCE(f.fdwacl, acldefault('F'::\"char\", f.fdwowner))) a \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'foreign_server'::text AS object_kind, \
         NULL::text AS schema_name, s.srvname AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, s.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(s.srvacl, acldefault('S'::\"char\", s.srvowner))::text AS acl_text \
         FROM pg_foreign_server s \
         CROSS JOIN LATERAL aclexplode(COALESCE(s.srvacl, acldefault('S'::\"char\", s.srvowner))) a \
         UNION ALL \
         SELECT current_database() AS catalog_name, 'large_object'::text AS object_kind, \
         NULL::text AS schema_name, lo.oid::text AS object_name, NULL::text AS column_name, \
         NULL::text AS object_subkind, lo.oid::text AS object_oid, \
         NULL::text AS object_signature, \
         pg_get_userbyid(a.grantor) AS grantor, \
         CASE WHEN a.grantee = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(a.grantee) END AS grantee, \
         a.privilege_type AS privilege, a.is_grantable AS grantable, \
         COALESCE(lo.lomacl, acldefault('L'::\"char\", lo.lomowner))::text AS acl_text \
         FROM pg_largeobject_metadata lo \
         CROSS JOIN LATERAL aclexplode(COALESCE(lo.lomacl, acldefault('L'::\"char\", lo.lomowner))) a \
         ORDER BY object_kind, schema_name, object_name, privilege"
    )
}

fn pg_tablespaces_sql() -> String {
    "SELECT t.oid::text AS tablespace_oid, t.spcname AS tablespace_name, \
     pg_get_userbyid(t.spcowner) AS owner, t.spcoptions::text AS options, \
     t.spcacl::text AS acl, shobj_description(t.oid, 'pg_tablespace') AS comment \
     FROM pg_tablespace t ORDER BY t.spcname"
        .to_string()
}

fn pg_tablespace_details_sql() -> String {
    "SELECT t.oid::text AS tablespace_oid, t.spcname AS tablespace_name, \
     pg_tablespace_location(t.oid) AS location, \
     pg_tablespace_size(t.oid)::text AS size_bytes \
     FROM pg_tablespace t ORDER BY t.spcname"
        .to_string()
}

fn pg_extended_statistics_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, c.relname AS table_name, \
         s.stxname AS statistics_name, s.oid::text AS statistics_oid, \
         s.stxkind::text AS kinds, s.stxstattarget::text AS statistics_target, \
         ARRAY(SELECT a.attname FROM unnest(s.stxkeys) WITH ORDINALITY k(attnum, ord) \
               JOIN pg_attribute a ON a.attrelid = s.stxrelid AND a.attnum = k.attnum \
               ORDER BY k.ord)::text AS columns, \
         pg_get_statisticsobjdef_expressions(s.oid)::text AS expressions, \
         pg_get_statisticsobjdef(s.oid) AS definition, \
         pg_get_userbyid(s.stxowner) AS owner, \
         obj_description(s.oid, 'pg_statistic_ext') AS comment \
         FROM pg_statistic_ext s \
         JOIN pg_class c ON c.oid = s.stxrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname, s.stxname"
    )
}

fn pg_collations_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
         co.collname AS collation_name, co.oid::text AS collation_oid, \
         co.collprovider::text AS provider_code, \
         CASE co.collprovider WHEN 'd' THEN 'default' WHEN 'c' THEN 'libc' WHEN 'i' THEN 'icu' WHEN 'b' THEN 'builtin' ELSE co.collprovider::text END AS provider, \
         co.collisdeterministic AS deterministic, \
         co.collencoding::text AS encoding, \
         co.collcollate AS collate, co.collctype AS ctype, \
         co.collversion AS version, \
         pg_get_userbyid(co.collowner) AS owner, \
         obj_description(co.oid, 'pg_collation') AS comment \
         FROM pg_collation co \
         JOIN pg_namespace n ON n.oid = co.collnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, co.collname"
    )
}

fn pg_collation_details_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
         co.collname AS collation_name, co.oid::text AS collation_oid, \
         co.colllocale AS locale, co.collicurules AS icu_rules \
         FROM pg_collation co \
         JOIN pg_namespace n ON n.oid = co.collnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, co.collname"
    )
}

fn pg_publications_sql() -> String {
    "SELECT 'publication'::text AS object_kind, current_database() AS catalog_name, \
     p.oid::text AS object_oid, p.pubname AS object_name, \
     pg_get_userbyid(p.pubowner) AS owner, \
     p.puballtables AS all_tables, p.pubinsert AS publish_insert, \
     p.pubupdate AS publish_update, p.pubdelete AS publish_delete, \
     p.pubtruncate AS publish_truncate, p.pubviaroot AS publish_via_root, \
     obj_description(p.oid, 'pg_publication') AS comment \
     FROM pg_publication p ORDER BY p.pubname"
        .to_string()
}

fn pg_subscriptions_sql() -> String {
    "SELECT 'subscription'::text AS object_kind, current_database() AS catalog_name, \
     s.oid::text AS object_oid, s.subname AS object_name, \
     pg_get_userbyid(s.subowner) AS owner, \
     s.subenabled AS enabled, s.subbinary AS binary, \
     s.substream::text AS stream_mode, \
     s.subslotname AS slot_name, s.subpublications::text AS publications \
     FROM pg_subscription s \
     LEFT JOIN pg_database d ON d.oid = s.subdbid \
     WHERE d.datname = current_database() \
     ORDER BY s.subname"
        .to_string()
}

fn pg_foreign_data_wrappers_sql() -> String {
    "SELECT 'foreign_data_wrapper'::text AS object_kind, NULL::text AS catalog_name, \
     f.oid::text AS object_oid, f.fdwname AS object_name, \
     pg_get_userbyid(f.fdwowner) AS owner, \
     h.proname AS handler_name, hn.nspname AS handler_schema, \
     v.proname AS validator_name, vn.nspname AS validator_schema, \
     f.fdwoptions::text AS options, f.fdwacl::text AS acl, \
     obj_description(f.oid, 'pg_foreign_data_wrapper') AS comment \
     FROM pg_foreign_data_wrapper f \
     LEFT JOIN pg_proc h ON h.oid = f.fdwhandler \
     LEFT JOIN pg_namespace hn ON hn.oid = h.pronamespace \
     LEFT JOIN pg_proc v ON v.oid = f.fdwvalidator \
     LEFT JOIN pg_namespace vn ON vn.oid = v.pronamespace \
     ORDER BY f.fdwname"
        .to_string()
}

fn pg_foreign_servers_sql() -> String {
    "SELECT 'foreign_server'::text AS object_kind, NULL::text AS catalog_name, \
     s.oid::text AS object_oid, s.srvname AS object_name, \
     f.fdwname AS wrapper_name, \
     pg_get_userbyid(s.srvowner) AS owner, \
     s.srvtype AS server_type, s.srvversion AS server_version, \
     s.srvoptions::text AS options, s.srvacl::text AS acl, \
     obj_description(s.oid, 'pg_foreign_server') AS comment \
     FROM pg_foreign_server s \
     LEFT JOIN pg_foreign_data_wrapper f ON f.oid = s.srvfdw \
     ORDER BY s.srvname"
        .to_string()
}

fn pg_rules_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT 'rule'::text AS object_kind, current_database() AS catalog_name, \
         r.oid::text AS object_oid, r.rulename AS object_name, \
         n.nspname AS schema_name, n.nspname AS parent_schema, \
         c.relname AS parent_name, \
         r.ev_type::text AS event_type, r.ev_enabled::text AS enabled_code, \
         r.is_instead AS instead, \
         pg_get_ruledef(r.oid, true) AS definition, \
         obj_description(r.oid, 'pg_rewrite') AS comment \
         FROM pg_rewrite r \
         JOIN pg_class c ON c.oid = r.ev_class \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname, r.rulename"
    )
}

fn pg_event_triggers_sql() -> String {
    "SELECT 'event_trigger'::text AS object_kind, current_database() AS catalog_name, \
     e.oid::text AS object_oid, e.evtname AS object_name, \
     pg_get_userbyid(e.evtowner) AS owner, \
     e.evtevent AS event, f.proname AS function_name, fn.nspname AS function_schema, \
     e.evtenabled::text AS enabled_code, e.evttags::text AS tags, \
     obj_description(e.oid, 'pg_event_trigger') AS comment \
     FROM pg_event_trigger e \
     LEFT JOIN pg_proc f ON f.oid = e.evtfoid \
     LEFT JOIN pg_namespace fn ON fn.oid = f.pronamespace \
     ORDER BY e.evtname"
        .to_string()
}

fn pg_conversions_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'conversion'::text AS object_kind, current_database() AS catalog_name, \
         c.oid::text AS object_oid, c.conname AS object_name, \
         n.nspname AS schema_name, pg_get_userbyid(c.conowner) AS owner, \
         pg_encoding_to_char(c.conforencoding) AS for_encoding, \
         pg_encoding_to_char(c.contoencoding) AS to_encoding, \
         p.proname AS function_name, pn.nspname AS function_schema, \
         c.condefault AS is_default, \
         obj_description(c.oid, 'pg_conversion') AS comment \
         FROM pg_conversion c \
         JOIN pg_namespace n ON n.oid = c.connamespace \
         LEFT JOIN pg_proc p ON p.oid = c.conproc \
         LEFT JOIN pg_namespace pn ON pn.oid = p.pronamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.conname"
    )
}

fn pg_foreign_tables_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT 'foreign_table'::text AS object_kind, current_database() AS catalog_name, \
         c.oid::text AS object_oid, c.relname AS object_name, \
         n.nspname AS schema_name, NULL::text AS parent_schema, \
         s.srvname AS parent_name, s.srvname AS server_name, \
         pg_get_userbyid(c.relowner) AS owner, \
         ft.ftoptions::text AS options, \
         obj_description(c.oid, 'pg_class') AS comment \
         FROM pg_foreign_table ft \
         JOIN pg_class c ON c.oid = ft.ftrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         LEFT JOIN pg_foreign_server s ON s.oid = ft.ftserver \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname"
    )
}

fn pg_roles_sql() -> String {
    "SELECT 'role'::text AS object_kind, NULL::text AS catalog_name, \
     oid::text AS object_oid, rolname AS object_name, \
     rolsuper AS superuser, rolinherit AS inherit, rolcreaterole AS create_role, \
     rolcreatedb AS create_db, rolcanlogin AS can_login, \
     rolreplication AS replication, rolconnlimit AS connection_limit, \
     rolvaliduntil::text AS valid_until, rolbypassrls AS bypass_rls, \
     rolconfig::text AS role_config \
     FROM pg_roles ORDER BY rolname"
        .to_string()
}

fn pg_role_memberships_sql() -> String {
    "SELECT 'role_membership'::text AS object_kind, NULL::text AS catalog_name, \
     (m.roleid::text || ':' || m.member::text) AS object_oid, \
     r.rolname AS object_name, me.rolname AS member_name, \
     gr.rolname AS grantor_name, m.admin_option AS admin_option \
     FROM pg_auth_members m \
     JOIN pg_roles r ON r.oid = m.roleid \
     JOIN pg_roles me ON me.oid = m.member \
     LEFT JOIN pg_roles gr ON gr.oid = m.grantor \
     ORDER BY r.rolname, me.rolname"
        .to_string()
}

fn pg_default_acl_sql() -> String {
    "SELECT 'default_acl'::text AS object_kind, current_database() AS catalog_name, \
     d.oid::text AS object_oid, \
     pg_get_userbyid(d.defaclrole) || ':' || COALESCE(n.nspname, '*') || ':' || d.defaclobjtype::text AS object_name, \
     pg_get_userbyid(d.defaclrole) AS owner, n.nspname AS schema_name, \
     d.defaclobjtype::text AS target_kind, d.defaclacl::text AS acl \
     FROM pg_default_acl d \
     LEFT JOIN pg_namespace n ON n.oid = d.defaclnamespace \
     ORDER BY 4"
        .to_string()
}

fn pg_opclasses_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'opclass'::text AS object_kind, current_database() AS catalog_name, \
         o.oid::text AS object_oid, o.opcname AS object_name, \
         n.nspname AS schema_name, am.amname AS access_method, \
         pg_get_userbyid(o.opcowner) AS owner, \
         of.opfname AS opfamily_name, format_type(o.opcintype, NULL) AS input_type, \
         o.opcdefault AS is_default, \
         CASE WHEN o.opckeytype = 0 THEN NULL ELSE format_type(o.opckeytype, NULL) END AS key_type, \
         obj_description(o.oid, 'pg_opclass') AS comment \
         FROM pg_opclass o \
         JOIN pg_namespace n ON n.oid = o.opcnamespace \
         LEFT JOIN pg_am am ON am.oid = o.opcmethod \
         LEFT JOIN pg_opfamily of ON of.oid = o.opcfamily \
         WHERE {where_clause} \
         ORDER BY n.nspname, o.opcname, o.oid"
    )
}

fn pg_opfamilies_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'opfamily'::text AS object_kind, current_database() AS catalog_name, \
         f.oid::text AS object_oid, f.opfname AS object_name, \
         n.nspname AS schema_name, am.amname AS access_method, \
         pg_get_userbyid(f.opfowner) AS owner, \
         obj_description(f.oid, 'pg_opfamily') AS comment \
         FROM pg_opfamily f \
         JOIN pg_namespace n ON n.oid = f.opfnamespace \
         LEFT JOIN pg_am am ON am.oid = f.opfmethod \
         WHERE {where_clause} \
         ORDER BY n.nspname, f.opfname, f.oid"
    )
}

fn pg_ts_configs_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'text_search_config'::text AS object_kind, current_database() AS catalog_name, \
         c.oid::text AS object_oid, c.cfgname AS object_name, \
         n.nspname AS schema_name, pg_get_userbyid(c.cfgowner) AS owner, \
         p.prsname AS parser_name, obj_description(c.oid, 'pg_ts_config') AS comment \
         FROM pg_ts_config c \
         JOIN pg_namespace n ON n.oid = c.cfgnamespace \
         LEFT JOIN pg_ts_parser p ON p.oid = c.cfgparser \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.cfgname"
    )
}

fn pg_ts_dicts_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'text_search_dictionary'::text AS object_kind, current_database() AS catalog_name, \
         d.oid::text AS object_oid, d.dictname AS object_name, \
         n.nspname AS schema_name, pg_get_userbyid(d.dictowner) AS owner, \
         t.tmplname AS template_name, d.dictinitoption AS init_options, \
         obj_description(d.oid, 'pg_ts_dict') AS comment \
         FROM pg_ts_dict d \
         JOIN pg_namespace n ON n.oid = d.dictnamespace \
         LEFT JOIN pg_ts_template t ON t.oid = d.dicttemplate \
         WHERE {where_clause} \
         ORDER BY n.nspname, d.dictname"
    )
}

fn pg_ts_parsers_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'text_search_parser'::text AS object_kind, current_database() AS catalog_name, \
         p.oid::text AS object_oid, p.prsname AS object_name, \
         n.nspname AS schema_name, \
         p.prsstart::regproc::text AS start_function, \
         p.prstoken::regproc::text AS token_function, \
         p.prsend::regproc::text AS end_function, \
         obj_description(p.oid, 'pg_ts_parser') AS comment \
         FROM pg_ts_parser p \
         JOIN pg_namespace n ON n.oid = p.prsnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, p.prsname"
    )
}

fn pg_ts_templates_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "n.nspname NOT IN ('pg_catalog','information_schema')".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    format!(
        "SELECT 'text_search_template'::text AS object_kind, current_database() AS catalog_name, \
         t.oid::text AS object_oid, t.tmplname AS object_name, \
         n.nspname AS schema_name, \
         CASE WHEN t.tmplinit = 0 THEN NULL ELSE t.tmplinit::regproc::text END AS init_function, \
         t.tmpllexize::regproc::text AS lexize_function, \
         obj_description(t.oid, 'pg_ts_template') AS comment \
         FROM pg_ts_template t \
         JOIN pg_namespace n ON n.oid = t.tmplnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, t.tmplname"
    )
}

pub fn supplemental_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    out.push(MetadataQuery::new(
        MetadataQueryKind::Sequences,
        pg_sequences_sql(request),
    ));
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Sequences,
            pg_sequence_values_sql(request),
        )
        .optional(),
    );
    out.push(MetadataQuery::new(
        MetadataQueryKind::Types,
        pg_types_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::TypeMembers,
        pg_type_members_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Routines,
        pg_routines_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::RoutineParameters,
        pg_routine_parameters_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Operators,
        pg_operators_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Casts,
        pg_casts_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Extensions,
        pg_extensions_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Policies,
        pg_policies_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Partitions,
        pg_partitions_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Inheritance,
        pg_inheritance_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Privileges,
        pg_privileges_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Tablespaces,
        pg_tablespaces_sql(),
    ));
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Tablespaces,
            pg_tablespace_details_sql(),
        )
        .optional(),
    );
    out.push(MetadataQuery::new(
        MetadataQueryKind::ExtendedStatistics,
        pg_extended_statistics_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Collations,
        pg_collations_sql(request),
    ));
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Collations,
            pg_collation_details_sql(request),
        )
        .optional(),
    );

    // Generic catalog objects (remaining PostgreSQL object families).
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_publications_sql(),
    ));
    out.push(
        MetadataQuery::new(MetadataQueryKind::CatalogObjects, pg_subscriptions_sql()).optional(),
    );
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_foreign_data_wrappers_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_foreign_servers_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_rules_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_event_triggers_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_conversions_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_foreign_tables_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_roles_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_role_memberships_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_default_acl_sql(),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_opclasses_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_opfamilies_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_ts_configs_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_ts_dicts_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_ts_parsers_sql(request),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        pg_ts_templates_sql(request),
    ));
    out
}

// ---------------------------------------------------------------------------
// Supplemental catalog decoding
// ---------------------------------------------------------------------------

fn decode_sequences(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Sequences) {
        for row in 0..rs.rows.len() {
            let Some(name) =
                first_nonempty(rs, row, &["sequence_name", "name", "relname"])
            else {
                continue;
            };
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let key = type_key(schema.as_deref(), &name);
            let idx = match snapshot
                .sequences
                .iter()
                .position(|seq| type_key(seq.name.schema.as_deref(), &seq.name.name) == key)
            {
                Some(idx) => idx,
                None => {
                    let idx = snapshot.sequences.len();
                    snapshot.sequences.push(SequenceMetadata {
                        name: ObjectName {
                            catalog: catalog.clone(),
                            schema: schema.clone(),
                            name: name.clone(),
                        },
                        ..Default::default()
                    });
                    idx
                }
            };
            let seq = &mut snapshot.sequences[idx];
            if let Some(raw_type) = first_nonempty(rs, row, &["raw_type", "data_type"]) {
                seq.data_type = parse_pg_type(&raw_type);
                seq.raw_type = raw_type;
            }
            set_some(&mut seq.start, first_i64(rs, row, &["start_value", "start", "seqstart"]));
            set_some(
                &mut seq.increment,
                first_i64(rs, row, &["increment_by", "increment", "seqincrement"]),
            );
            set_some(&mut seq.min, first_i64(rs, row, &["min_value", "min", "seqmin"]));
            set_some(&mut seq.max, first_i64(rs, row, &["max_value", "max", "seqmax"]));
            set_some(&mut seq.cache, first_i64(rs, row, &["cache_size", "cache", "seqcache"]));
            if let Some(cycle) = first_boolish(rs, row, &["cycle", "seqcycle"]) {
                seq.cycle = cycle;
            }
            if let Some(table) = first_nonempty(rs, row, &["owned_by_table", "owned_by"]) {
                let owned_schema = first_nonempty(rs, row, &["owned_by_schema"])
                    .or_else(|| seq.name.schema.clone());
                seq.owned_by = Some(ObjectName {
                    catalog: seq.name.catalog.clone(),
                    schema: owned_schema,
                    name: table,
                });
            }
            if let Some(comment) = first_nonempty(rs, row, &["comment"]) {
                seq.comment = Some(comment);
            }
            let attrs = row_attrs(rs, row);
            for (k, v) in attrs {
                seq.dialect_attrs.entry(k).or_insert(v);
            }
            if let Some(column) = first_nonempty(rs, row, &["owned_by_column"]) {
                insert_dialect_attr(
                    &mut seq.dialect_attrs,
                    PG_NS,
                    "owned_by_column",
                    MetaValue::Text(column),
                );
            }
        }
    }
}

fn pg_type_kind(code: &str, category: Option<&str>, element_oid: Option<u64>) -> TypeObjectKind {
    let lower = code.trim().to_ascii_lowercase();
    match lower.as_str() {
        "b" | "base" => {
            if element_oid.unwrap_or(0) != 0 && category == Some("A") {
                TypeObjectKind::Other {
                    raw: "array".to_string(),
                }
            } else {
                TypeObjectKind::Base
            }
        }
        "c" | "composite" => TypeObjectKind::Composite,
        "d" | "domain" => TypeObjectKind::Domain,
        "e" | "enum" => TypeObjectKind::Enum,
        "r" | "range" => TypeObjectKind::Range,
        "m" | "multirange" => TypeObjectKind::Multirange,
        "p" | "pseudo" | "alias" => TypeObjectKind::Other { raw: code.to_string() },
        other => TypeObjectKind::Other {
            raw: other.to_string(),
        },
    }
}

fn type_key(schema: Option<&str>, name: &str) -> String {
    format!(
        "{}|{}",
        schema.unwrap_or("").to_ascii_lowercase(),
        name.to_ascii_lowercase()
    )
}

fn decode_types(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Types) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["type_name", "name", "typname"]) else {
                continue;
            };
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let key = type_key(schema.as_deref(), &name);
            let idx = match snapshot
                .types
                .iter()
                .position(|t| type_key(t.name.schema.as_deref(), &t.name.name) == key)
            {
                Some(idx) => idx,
                None => {
                    let idx = snapshot.types.len();
                    snapshot.types.push(TypeMetadata {
                        name: ObjectName {
                            catalog: catalog.clone(),
                            schema: schema.clone(),
                            name: name.clone(),
                        },
                        kind: TypeObjectKind::Base,
                        ..Default::default()
                    });
                    idx
                }
            };
            let ty = &mut snapshot.types[idx];
            let type_kind = first_nonempty(rs, row, &["type_kind", "typtype", "kind"]);
            let element_oid = first_u64(rs, row, &["element_oid", "typelem"]);
            let category = first_nonempty(rs, row, &["category", "typcategory"]);
            if let Some(code) = type_kind {
                ty.kind = pg_type_kind(&code, category.as_deref(), element_oid);
            }
            if let Some(raw) = first_nonempty(rs, row, &["formatted_type", "formatted", "raw_type"]) {
                ty.raw_type = Some(raw);
            }
            if let Some(base) = first_nonempty(rs, row, &["base_type", "domain_base_type"]) {
                ty.base_type = Some(parse_pg_type(&base));
            }
            if let Some(comment) = first_nonempty(rs, row, &["comment"]) {
                ty.comment = Some(comment);
            }
            for value in rs.list(row, "enum_values") {
                if !ty.enum_values.iter().any(|existing| existing == &value) {
                    ty.enum_values.push(value);
                }
            }
            let attrs = row_attrs(rs, row);
            for (k, v) in attrs {
                ty.dialect_attrs.entry(k).or_insert(v);
            }
            if let Some(con_name) = first_nonempty(
                rs,
                row,
                &["domain_constraint_name", "constraint_name"],
            ) {
                let definition = first_nonempty(
                    rs,
                    row,
                    &["domain_constraint_def", "constraint_def", "constraint_definition"],
                );
                let duplicate = ty.domain_constraints.iter().any(|c| {
                    c.name.as_deref() == Some(con_name.as_str())
                        && c.expression.as_deref() == definition.as_deref()
                });
                if !duplicate {
                    ty.domain_constraints.push(ConstraintMetadata {
                        name: Some(con_name),
                        kind: ConstraintKind::Check,
                        columns: Vec::new(),
                        referenced: None,
                        expression: definition.clone(),
                        deferrable: first_boolish(
                            rs,
                            row,
                            &[
                                "domain_constraint_deferrable",
                                "is_deferrable",
                            ],
                        )
                        .unwrap_or(false),
                        initially_deferred: first_boolish(
                            rs,
                            row,
                            &[
                                "domain_constraint_deferred",
                                "initially_deferred",
                            ],
                        )
                        .unwrap_or(false),
                        enforced: Some(true),
                        validated: first_boolish(
                            rs,
                            row,
                            &[
                                "domain_constraint_validated",
                                "is_validated",
                            ],
                        ),
                        comment: first_nonempty(rs, row, &["domain_constraint_comment"]),
                        dialect: Some(ConstraintDialectAttrs::Pg(PgConstraintAttrs {
                            definition,
                            match_type: None,
                            no_inherit: first_boolish(
                                rs,
                                row,
                                &[
                                    "domain_constraint_no_inherit",
                                    "no_inherit",
                                ],
                            ),
                            is_local: Some(true),
                            inh_count: None,
                        })),
                        options: BTreeMap::new(),
                    });
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::TypeMembers) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["type_name", "name"]) else {
                continue;
            };
            let Some(label) = first_nonempty(rs, row, &["label", "enumlabel", "value"]) else {
                continue;
            };
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let key = type_key(schema.as_deref(), &name);
            let idx = match snapshot
                .types
                .iter()
                .position(|t| type_key(t.name.schema.as_deref(), &t.name.name) == key)
            {
                Some(idx) => idx,
                None => {
                    let idx = snapshot.types.len();
                    snapshot.types.push(TypeMetadata {
                        name: ObjectName {
                            catalog,
                            schema,
                            name,
                        },
                        kind: TypeObjectKind::Enum,
                        ..Default::default()
                    });
                    idx
                }
            };
            let ty = &mut snapshot.types[idx];
            if !ty.enum_values.iter().any(|v| v == &label) {
                ty.enum_values.push(label.clone());
            }
            if let Some(order) = first_nonempty(rs, row, &["sort_order", "enumsortorder"]) {
                insert_dialect_attr(
                    &mut ty.dialect_attrs,
                    PG_NS,
                    &format!("enum_{}_sort_order", ty.enum_values.len()),
                    MetaValue::Text(order),
                );
            }
        }
    }
}

fn pg_routine_kind(code: &str) -> RoutineKind {
    match code.trim().to_ascii_lowercase().as_str() {
        "f" | "function" => RoutineKind::Function,
        "p" | "procedure" => RoutineKind::Procedure,
        "a" | "aggregate" => RoutineKind::Aggregate,
        "w" | "window" => RoutineKind::Window,
        "m" | "macro" => RoutineKind::Macro,
        other => RoutineKind::Other {
            raw: other.to_string(),
        },
    }
}

fn pg_volatility(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "i" | "immutable" => Some("immutable".to_string()),
        "s" | "stable" => Some("stable".to_string()),
        "v" | "volatile" => Some("volatile".to_string()),
        "" => None,
        other => Some(other.to_string()),
    }
}

fn find_routine_idx(
    snapshot: &MetadataSnapshot,
    schema: Option<&str>,
    name: &str,
    oid: Option<&str>,
) -> Option<usize> {
    if let Some(oid) = oid {
        if let Some(idx) = snapshot.routines.iter().position(|r| {
            r.dialect_attrs
                .get("pg.routine_oid")
                .and_then(MetaValue::as_text)
                == Some(oid)
        }) {
            return Some(idx);
        }
    }
    snapshot.routines.iter().position(|r| {
        r.name.name.eq_ignore_ascii_case(name)
            && schema.is_none_or(|s| {
                r.name
                    .schema
                    .as_deref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(s))
            })
    })
}

fn decode_routines(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Routines) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["routine_name", "name", "proname"]) else {
                continue;
            };
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let kind_code = first_nonempty(rs, row, &["kind_code", "kind", "prokind"])
                .unwrap_or_default();
            let kind = pg_routine_kind(&kind_code);
            let volatility = first_nonempty(rs, row, &["volatility", "volatility_code"])
                .and_then(|raw| pg_volatility(&raw));
            let deterministic = first_boolish(rs, row, &["deterministic"]).or_else(|| {
                volatility.as_deref().map(|v| v == "immutable")
            });
            let definition = first_nonempty(rs, row, &["definition"])
                .or_else(|| {
                    if matches!(kind, RoutineKind::Aggregate) {
                        None
                    } else {
                        first_nonempty(rs, row, &["source", "prosrc"])
                    }
                });
            let routine = RoutineMetadata {
                name: ObjectName {
                    catalog,
                    schema,
                    name,
                },
                kind,
                language: first_nonempty(rs, row, &["language", "lanname"]),
                arguments: first_nonempty(rs, row, &["arguments", "identity_arguments"]),
                arg_types: rs.list(row, "arg_types"),
                return_type: first_nonempty(rs, row, &["return_type", "result_type"])
                    .or_else(|| first_nonempty(rs, row, &["result_signature"])),
                returns_set: first_boolish(rs, row, &["returns_set", "proretset"])
                    .unwrap_or(false),
                volatility,
                deterministic,
                strict: first_boolish(rs, row, &["strict", "proisstrict"]),
                security_definer: first_boolish(rs, row, &["security_definer", "prosecdef"]),
                definition,
                comment: first_nonempty(rs, row, &["comment"]),
                dialect_attrs: row_attrs(rs, row),
            };
            snapshot.routines.push(routine);
        }
    }

    for rs in results_of(results, MetadataQueryKind::RoutineParameters) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["routine_name", "name", "proname"]) else {
                continue;
            };
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let routine_oid = first_nonempty(rs, row, &["routine_oid", "oid"]);
            let idx = match find_routine_idx(
                snapshot,
                schema.as_deref(),
                &name,
                routine_oid.as_deref(),
            ) {
                Some(idx) => idx,
                None => {
                    let idx = snapshot.routines.len();
                    snapshot.routines.push(RoutineMetadata {
                        name: ObjectName {
                            catalog: catalog.clone(),
                            schema: schema.clone(),
                            name: name.clone(),
                        },
                        ..Default::default()
                    });
                    idx
                }
            };
            let ordinal = first_u64(rs, row, &["ordinal", "ord"]).unwrap_or(0);
            let mode = first_nonempty(rs, row, &["mode", "parameter_mode"])
                .unwrap_or_else(|| "i".to_string());
            let parameter_name = first_nonempty(rs, row, &["parameter_name", "name"]);
            let parameter_type =
                first_nonempty(rs, row, &["parameter_type", "type", "data_type"]);
            let type_oid = first_nonempty(rs, row, &["type_oid"]);
            let routine = &mut snapshot.routines[idx];
            if !matches!(mode.to_ascii_lowercase().as_str(), "o" | "out" | "t" | "table")
                && parameter_type.is_some()
            {
                if let Some(ty) = parameter_type.clone() {
                    routine.arg_types.push(ty);
                }
            }
            let prefix = format!("param_{}", ordinal);
            insert_dialect_attr(
                &mut routine.dialect_attrs,
                PG_NS,
                &format!("{prefix}_mode"),
                MetaValue::Text(mode),
            );
            if let Some(parameter_name) = parameter_name {
                insert_dialect_attr(
                    &mut routine.dialect_attrs,
                    PG_NS,
                    &format!("{prefix}_name"),
                    MetaValue::Text(parameter_name),
                );
            }
            if let Some(parameter_type) = parameter_type {
                insert_dialect_attr(
                    &mut routine.dialect_attrs,
                    PG_NS,
                    &format!("{prefix}_type"),
                    MetaValue::Text(parameter_type),
                );
            }
            if let Some(type_oid) = type_oid {
                insert_dialect_attr(
                    &mut routine.dialect_attrs,
                    PG_NS,
                    &format!("{prefix}_type_oid"),
                    MetaValue::Text(type_oid),
                );
            }
        }
    }
}

fn decode_extensions(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Extensions) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(
                rs,
                row,
                &["extension_name", "object_name", "name", "extname"],
            ) else {
                continue;
            };
            let comment = first_nonempty(rs, row, &["comment", "description"]);
            let extension = ExtensionMetadata {
                name,
                schema: first_nonempty(rs, row, &["schema_name", "schema"]),
                version: first_nonempty(rs, row, &["version", "extversion"]),
                relocatable: first_boolish(rs, row, &["relocatable", "extrelocatable"]),
                description: first_nonempty(rs, row, &["description"]).or_else(|| comment.clone()),
                comment,
                dialect_attrs: row_attrs(rs, row),
            };
            snapshot.extensions.push(extension);
        }
    }
}

fn decode_policies(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Policies) {
        for row in 0..rs.rows.len() {
            let Some(name) =
                first_nonempty(rs, row, &["policy_name", "name", "polname"])
            else {
                continue;
            };
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let table = first_nonempty(
                rs,
                row,
                &["table_name", "relation_name", "relname"],
            )
            .unwrap_or_default();
            let command = first_nonempty(rs, row, &["command", "command_name"]).or_else(|| {
                first_nonempty(rs, row, &["command_code", "polcmd"]).map(|code| match code.as_str() {
                    "r" => "select".to_string(),
                    "a" => "insert".to_string(),
                    "w" => "update".to_string(),
                    "d" => "delete".to_string(),
                    "*" => "all".to_string(),
                    other => other.to_string(),
                })
            });
            let roles = {
                let mut roles = rs.list(row, "roles");
                if roles.is_empty() {
                    roles = rs.list(row, "polroles");
                }
                roles
            };
            let enabled = first_boolish(rs, row, &["enabled"]).or_else(|| {
                first_boolish(rs, row, &["row_security_enabled"])
            });
            let policy = PolicyMetadata {
                name,
                relation: ObjectName {
                    catalog,
                    schema,
                    name: table,
                },
                command,
                permissive: first_boolish(rs, row, &["permissive", "polpermissive"]),
                roles,
                using_expression: first_nonempty(rs, row, &["using_expression", "using_expr", "polqual"]),
                with_check_expression: first_nonempty(
                    rs,
                    row,
                    &["with_check_expression", "with_check_expr", "polwithcheck"],
                ),
                enabled,
                dialect_attrs: row_attrs(rs, row),
            };
            snapshot.policies.push(policy);
        }
    }
}

fn partition_key(parent: &ObjectName, child: &ObjectName) -> String {
    format!(
        "{}|{}",
        parent.fold_key(true),
        child.fold_key(true)
    )
}

fn pg_partition_strategy(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "r" | "range" => Some("range".to_string()),
        "l" | "list" => Some("list".to_string()),
        "h" | "hash" => Some("hash".to_string()),
        "" => None,
        other => Some(other.to_string()),
    }
}

fn upsert_partition(
    snapshot: &mut MetadataSnapshot,
    parent: ObjectName,
    child: ObjectName,
    is_inheritance: bool,
) -> usize {
    let key = partition_key(&parent, &child);
    if let Some(idx) = snapshot
        .partitions
        .iter()
        .position(|p| partition_key(&p.parent, &p.child) == key)
    {
        return idx;
    }
    let idx = snapshot.partitions.len();
    snapshot.partitions.push(PartitionMetadata {
        parent,
        child,
        dialect_attrs: if is_inheritance {
            let mut attrs = BTreeMap::new();
            insert_dialect_attr(&mut attrs, PG_NS, "inheritance", MetaValue::Bool(true));
            attrs
        } else {
            BTreeMap::new()
        },
        ..Default::default()
    });
    idx
}

fn decode_partitions(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for (is_inheritance, kind) in [
        (false, MetadataQueryKind::Partitions),
        (true, MetadataQueryKind::Inheritance),
    ] {
        for rs in results_of(results, kind) {
            for row in 0..rs.rows.len() {
                let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
                let parent_schema = first_nonempty(rs, row, &["parent_schema", "parent_schema_name"]);
                let parent_name = first_nonempty(rs, row, &["parent_table", "parent_name", "parent_relation"]);
                let child_schema = first_nonempty(rs, row, &["child_schema", "child_schema_name"]);
                let child_name = first_nonempty(rs, row, &["child_table", "child_name", "child_relation"]);
                let (Some(parent_name), Some(child_name)) = (parent_name, child_name) else {
                    continue;
                };
                let parent = ObjectName {
                    catalog: catalog.clone(),
                    schema: parent_schema,
                    name: parent_name,
                };
                let child = ObjectName {
                    catalog,
                    schema: child_schema,
                    name: child_name,
                };
                let idx = upsert_partition(snapshot, parent, child, is_inheritance);
                let partition = &mut snapshot.partitions[idx];
                let strategy_raw = first_nonempty(rs, row, &["strategy"])
                    .or_else(|| first_nonempty(rs, row, &["strategy_code"]));
                if let Some(raw) = strategy_raw {
                    set_some(&mut partition.strategy, pg_partition_strategy(&raw));
                }
                if let Some(expression) = first_nonempty(
                    rs,
                    row,
                    &["key_expression", "expression", "partition_key"],
                ) {
                    partition.expression = Some(expression);
                }
                if let Some(bound) = first_nonempty(rs, row, &["partition_bound", "bound"]) {
                    if bound.trim().eq_ignore_ascii_case("DEFAULT") {
                        partition.is_default = true;
                    }
                    partition.bound = Some(bound);
                }
                if let Some(is_default) = first_boolish(rs, row, &["is_default"]) {
                    partition.is_default = is_default;
                }
                if let Some(position) = first_u64(rs, row, &["position", "inhseqno"]) {
                    partition.position = Some(position as u32);
                }
                if let Some(tablespace) = first_nonempty(rs, row, &["tablespace"]) {
                    partition.tablespace = Some(tablespace);
                }
                let attrs = row_attrs(rs, row);
                for (k, v) in attrs {
                    partition.dialect_attrs.entry(k).or_insert(v);
                }
                if is_inheritance {
                    insert_dialect_attr(
                        &mut partition.dialect_attrs,
                        PG_NS,
                        "inheritance",
                        MetaValue::Bool(true),
                    );
                }
            }
        }
    }
}

fn decode_privileges(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Privileges) {
        for row in 0..rs.rows.len() {
            let Some(privilege) = first_nonempty(rs, row, &["privilege", "privilege_type"]) else {
                continue;
            };
            let Some(object_name) = first_nonempty(rs, row, &["object_name", "name"]) else {
                continue;
            };
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let schema = first_nonempty(rs, row, &["schema_name", "schema"]);
            let object_kind = first_nonempty(rs, row, &["object_kind", "kind"]);
            let object_schema = if object_kind.as_deref().map(|k| k.eq_ignore_ascii_case("schema")).unwrap_or(false) {
                None
            } else {
                schema
            };
            let privilege_meta = PrivilegeMetadata {
                grantor: first_nonempty(rs, row, &["grantor"]),
                grantee: first_nonempty(rs, row, &["grantee"]),
                object: ObjectName {
                    catalog,
                    schema: object_schema,
                    name: object_name,
                },
                object_kind,
                privilege,
                grantable: first_boolish(rs, row, &["grantable", "is_grantable"]),
                dialect_attrs: row_attrs(rs, row),
            };
            snapshot.privileges.push(privilege_meta);
        }
    }
}

fn decode_tablespaces(snapshot: &mut MetadataSnapshot, results: &[(MetadataQueryKind, MetadataResultSet)]) {
    for rs in results_of(results, MetadataQueryKind::Tablespaces) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["tablespace_name", "name", "spcname"]) else {
                continue;
            };
            let idx = match snapshot
                .tablespaces
                .iter()
                .position(|t| t.name.eq_ignore_ascii_case(&name))
            {
                Some(idx) => idx,
                None => {
                    let idx = snapshot.tablespaces.len();
                    snapshot.tablespaces.push(TablespaceMetadata {
                        name: name.clone(),
                        ..Default::default()
                    });
                    idx
                }
            };
            let tablespace = &mut snapshot.tablespaces[idx];
            if let Some(owner) = first_nonempty(rs, row, &["owner"]) {
                tablespace.owner = Some(owner);
            }
            if let Some(location) = first_nonempty(rs, row, &["location"]) {
                tablespace.location = Some(location);
            }
            if let Some(size) = first_u64(rs, row, &["size_bytes", "size"]) {
                tablespace.size_bytes = Some(size);
            }
            if let Some(comment) = first_nonempty(rs, row, &["comment"]) {
                tablespace.comment = Some(comment);
            }
            let attrs = row_attrs(rs, row);
            for (k, v) in attrs {
                tablespace.dialect_attrs.entry(k).or_insert(v);
            }
        }
    }
}

fn normalize_stat_kind(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "d" | "ndistinct" => "ndistinct".to_string(),
        "f" | "dependencies" => "dependencies".to_string(),
        "m" | "mcv" => "mcv".to_string(),
        other => other.to_string(),
    }
}

fn decode_extended_statistics(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in results_of(results, MetadataQueryKind::ExtendedStatistics) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(
                rs,
                row,
                &["statistics_name", "object_name", "name", "stxname"],
            ) else {
                continue;
            };
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let schema = first_nonempty(rs, row, &["schema_name", "schema", "nspname"]);
            let table = first_nonempty(rs, row, &["table_name", "relation_name", "relname"])
                .unwrap_or_default();
            let kinds_raw = {
                let mut kinds = rs.list(row, "kinds");
                if kinds.is_empty() {
                    kinds = rs.list(row, "stxkind");
                }
                kinds
            };
            let kinds: Vec<String> = kinds_raw
                .iter()
                .map(|k| normalize_stat_kind(k))
                .filter(|k| !k.is_empty())
                .collect();
            let expressions = {
                let mut expressions = rs.list(row, "expressions");
                if expressions.is_empty() {
                    expressions = rs.list(row, "expressions_text");
                }
                expressions
            };
            let mut attrs = row_attrs(rs, row);
            let columns = rs.list(row, "columns");
            if !columns.is_empty() {
                insert_dialect_attr(
                    &mut attrs,
                    PG_NS,
                    "columns",
                    MetaValue::List(columns.into_iter().map(MetaValue::Text).collect()),
                );
            }
            snapshot.extended_statistics.push(ExtendedStatisticsMetadata {
                name,
                relation: ObjectName {
                    catalog,
                    schema,
                    name: table,
                },
                kinds,
                expressions,
                definition: first_nonempty(rs, row, &["definition"]),
                comment: first_nonempty(rs, row, &["comment"]),
                dialect_attrs: attrs,
            });
        }
    }
}

/// Decode a result set whose rows are generic catalog objects.  `forced_kind`
/// maps a dedicated query kind (operators, casts, collations) to its local
/// object kind; generic `CatalogObjects` rows carry their own `object_kind`.
fn decode_catalog_objects(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    forced_kind: Option<&str>,
    keys: &mut HashMap<String, usize>,
) {
    for row in 0..rs.rows.len() {
        let object_kind = forced_kind
            .map(str::to_string)
            .or_else(|| first_nonempty(rs, row, &["object_kind", "kind"]))
            .unwrap_or_else(|| "catalog_object".to_string());
        let raw_name = first_nonempty(
            rs,
            row,
            &[
                "object_name",
                "name",
                "operator_name",
                "cast_name",
                "collation_name",
                "extension_name",
                "publication_name",
                "subscription_name",
                "wrapper_name",
                "server_name",
                "rule_name",
                "routine_name",
                "type_name",
                "statistics_name",
                "policy_name",
                "tablespace_name",
                "sequence_name",
            ],
        );
        let Some(raw_name) = raw_name else {
            continue;
        };
        let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
        let schema = first_nonempty(rs, row, &["schema_name", "schema"]);
        let parent_name = first_nonempty(
            rs,
            row,
            &["parent_name", "parent_table", "parent_relation"],
        );
        let parent_schema = first_nonempty(rs, row, &["parent_schema", "parent_schema_name"]);
        let parent = parent_name.map(|name| ObjectName {
            catalog: catalog.clone(),
            schema: parent_schema,
            name,
        });
        let definition = first_nonempty(rs, row, &["definition", "object_definition"]);
        let attrs = row_attrs(rs, row);
        let identity = first_nonempty(
            rs,
            row,
            &[
                "operator_oid",
                "cast_oid",
                "collation_oid",
                "tablespace_oid",
                "extension_oid",
                "object_oid",
                "oid",
            ],
        )
        .unwrap_or_else(|| {
            let parent_part = parent
                .as_ref()
                .map(|p| p.fold_key(true))
                .unwrap_or_default();
            format!("{}|{}", parent_part, raw_name.to_ascii_lowercase())
        });
        let key = format!("{PG_NS}|{object_kind}|{identity}");
        let object = CatalogObjectMetadata {
            namespace: PG_NS.to_string(),
            kind: object_kind,
            name: ObjectName {
                catalog,
                schema,
                name: raw_name,
            },
            parent,
            definition,
            attributes: attrs,
        };
        if let Some(idx) = keys.get(&key).copied() {
            let existing = &mut snapshot.catalog_objects[idx];
            if existing.definition.is_none() {
                existing.definition = object.definition;
            }
            for (k, v) in object.attributes {
                existing.attributes.entry(k).or_insert(v);
            }
        } else {
            let idx = snapshot.catalog_objects.len();
            snapshot.catalog_objects.push(object);
            keys.insert(key, idx);
        }
    }
}

pub fn decode_supplemental(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    decode_sequences(snapshot, results);
    decode_types(snapshot, results);
    decode_routines(snapshot, results);
    decode_extensions(snapshot, results);
    decode_policies(snapshot, results);
    decode_partitions(snapshot, results);
    decode_privileges(snapshot, results);
    decode_tablespaces(snapshot, results);
    decode_extended_statistics(snapshot, results);

    let mut catalog_keys: HashMap<String, usize> = HashMap::new();
    for rs in results_of(results, MetadataQueryKind::Operators) {
        decode_catalog_objects(snapshot, rs, Some("operator"), &mut catalog_keys);
    }
    for rs in results_of(results, MetadataQueryKind::Casts) {
        decode_catalog_objects(snapshot, rs, Some("cast"), &mut catalog_keys);
    }
    for rs in results_of(results, MetadataQueryKind::Collations) {
        decode_catalog_objects(snapshot, rs, Some("collation"), &mut catalog_keys);
    }
    for rs in results_of(results, MetadataQueryKind::CatalogObjects) {
        decode_catalog_objects(snapshot, rs, None, &mut catalog_keys);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Observability queries
// ---------------------------------------------------------------------------

fn obs_server_info_sql() -> String {
    "SELECT current_setting('server_version') AS server_version, \
     current_setting('server_version_num') AS server_version_num, \
     current_database() AS database_name, \
     current_user AS current_user, session_user AS session_user, \
     current_schema() AS current_schema, \
     current_setting('search_path') AS search_path, \
     current_setting('timezone') AS timezone, \
     inet_server_addr()::text AS server_addr, \
     inet_server_port()::text AS server_port, \
     pg_backend_pid()::text AS backend_pid, \
     current_setting('transaction_isolation') AS transaction_isolation, \
     current_setting('standard_conforming_strings') AS standard_conforming_strings, \
     current_setting('block_size') AS block_size, \
     version() AS version"
        .to_string()
}

fn obs_relation_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    push_schema_filter(&mut where_clause, "st.schemaname", request.schema);
    push_relation_filter(&mut where_clause, "st.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         st.relid::text AS relid, \
         st.schemaname AS schema_name, st.relname AS table_name, \
         c.reltuples::bigint AS estimated_rows, c.relpages::bigint AS page_count, \
         st.seq_scan::text AS seq_scan, st.seq_tup_read::text AS seq_tup_read, \
         st.idx_scan::text AS idx_scan, st.idx_tup_fetch::text AS idx_tup_fetch, \
         st.n_tup_ins::text AS n_tup_ins, st.n_tup_upd::text AS n_tup_upd, \
         st.n_tup_del::text AS n_tup_del, st.n_tup_hot_upd::text AS n_tup_hot_upd, \
         st.n_live_tup::text AS n_live_tup, st.n_dead_tup::text AS n_dead_tup, \
         st.n_mod_since_analyze::text AS n_mod_since_analyze, \
         st.n_ins_since_vacuum::text AS n_ins_since_vacuum, \
         st.last_vacuum::text AS last_vacuum, \
         st.last_autovacuum::text AS last_autovacuum, \
         st.last_analyze::text AS last_analyze, \
         st.last_autoanalyze::text AS last_autoanalyze, \
         st.vacuum_count::text AS vacuum_count, \
         st.autovacuum_count::text AS autovacuum_count, \
         st.analyze_count::text AS analyze_count, \
         st.autoanalyze_count::text AS autoanalyze_count \
         FROM pg_stat_user_tables st \
         LEFT JOIN pg_class c ON c.oid = st.relid \
         WHERE {where_clause} \
         ORDER BY st.schemaname, st.relname"
    )
}

fn obs_relation_sizes_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause =
        "c.relkind IN ('r','m') AND n.nspname NOT IN ('pg_catalog','information_schema') \
         AND n.nspname !~ '^pg_toast'"
            .to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, c.relname AS table_name, c.oid::text AS relid, \
         pg_total_relation_size(c.oid)::text AS total_size_bytes, \
         pg_relation_size(c.oid)::text AS relation_size_bytes, \
         pg_indexes_size(c.oid)::text AS indexes_size_bytes \
         FROM pg_class c \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname"
    )
}

fn obs_index_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    push_schema_filter(&mut where_clause, "si.schemaname", request.schema);
    push_relation_filter(&mut where_clause, "si.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         si.relid::text AS relid, si.indexrelid::text AS indexrelid, \
         si.schemaname AS schema_name, si.relname AS table_name, \
         si.indexrelname AS index_name, \
         si.idx_scan::text AS idx_scan, \
         si.idx_tup_read::text AS idx_tup_read, \
         si.idx_tup_fetch::text AS idx_tup_fetch \
         FROM pg_stat_user_indexes si \
         WHERE {where_clause} \
         ORDER BY si.schemaname, si.relname, si.indexrelname"
    )
}

fn obs_index_sizes_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause =
        "n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname !~ '^pg_toast'"
            .to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name, \
         n.nspname AS schema_name, c.relname AS table_name, \
         i.relname AS index_name, i.oid::text AS indexrelid, \
         pg_relation_size(i.oid)::text AS size_bytes \
         FROM pg_index x \
         JOIN pg_class i ON i.oid = x.indexrelid \
         JOIN pg_class c ON c.oid = x.indrelid \
         JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY n.nspname, c.relname, i.relname"
    )
}

fn obs_relation_extra_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    push_schema_filter(&mut where_clause, "st.schemaname", request.schema);
    push_relation_filter(&mut where_clause, "st.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name,          st.schemaname AS schema_name, st.relname AS table_name,          to_jsonb(st)->>'stats_reset' AS stats_reset,          to_jsonb(st)->>'total_vacuum_time' AS total_vacuum_time,          to_jsonb(st)->>'total_autovacuum_time' AS total_autovacuum_time,          to_jsonb(st)->>'total_analyze_time' AS total_analyze_time,          to_jsonb(st)->>'total_autoanalyze_time' AS total_autoanalyze_time,          to_jsonb(st)::text AS row_json          FROM pg_stat_user_tables st          WHERE {where_clause}          ORDER BY st.schemaname, st.relname"
    )
}

fn obs_index_extra_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    push_schema_filter(&mut where_clause, "si.schemaname", request.schema);
    push_relation_filter(&mut where_clause, "si.relname", request.relation);
    format!(
        "SELECT current_database() AS catalog_name,          si.schemaname AS schema_name, si.relname AS table_name,          si.indexrelname AS index_name,          to_jsonb(si)->>'last_idx_scan' AS last_idx_scan,          to_jsonb(si)::text AS row_json          FROM pg_stat_user_indexes si          WHERE {where_clause}          ORDER BY si.schemaname, si.relname, si.indexrelname"
    )
}

fn obs_settings_sql() -> String {
    "SELECT name, setting, unit, category, short_desc, context, vartype, source, \
     min_val, max_val, enumvals, boot_val, reset_val, sourcefile, sourceline, \
     pending_restart \
     FROM pg_settings ORDER BY name"
        .to_string()
}

fn obs_server_status_sql() -> String {
    "SELECT current_database() AS database, \
     d.numbackends::text AS numbackends, \
     d.xact_commit::text AS xact_commit, \
     d.xact_rollback::text AS xact_rollback, \
     d.blks_read::text AS blks_read, d.blks_hit::text AS blks_hit, \
     d.tup_returned::text AS tup_returned, d.tup_fetched::text AS tup_fetched, \
     d.tup_inserted::text AS tup_inserted, d.tup_updated::text AS tup_updated, \
     d.tup_deleted::text AS tup_deleted, d.conflicts::text AS conflicts, \
     d.temp_files::text AS temp_files, d.temp_bytes::text AS temp_bytes, \
     d.deadlocks::text AS deadlocks, \
     d.blk_read_time::text AS blk_read_time, d.blk_write_time::text AS blk_write_time, \
     d.session_time::text AS session_time, d.active_time::text AS active_time, \
     d.idle_in_transaction_time::text AS idle_in_transaction_time, \
     d.sessions::text AS sessions, d.sessions_abandoned::text AS sessions_abandoned, \
     d.sessions_fatal::text AS sessions_fatal, d.sessions_killed::text AS sessions_killed, \
     d.stats_reset::text AS db_stats_reset, \
     b.buffers_clean::text AS buffers_clean, \
     b.maxwritten_clean::text AS maxwritten_clean, \
     b.buffers_alloc::text AS buffers_alloc, \
     b.stats_reset::text AS bgwriter_stats_reset \
     FROM pg_stat_database d CROSS JOIN pg_stat_bgwriter b \
     WHERE d.datname = current_database()"
        .to_string()
}

fn obs_sessions_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    if let Some(database) = request.catalog {
        push_and(&mut where_clause, format!("datname = {}", sql_lit(database)));
    }
    format!(
        "SELECT pid::text AS pid, datname AS database_name, usename AS user_name, \
         application_name, client_addr::text AS client_addr, client_hostname, \
         client_port::text AS client_port, \
         backend_start::text AS backend_start, xact_start::text AS xact_start, \
         query_start::text AS query_start, state_change::text AS state_change, \
         wait_event_type, wait_event, state, backend_type, leader_pid::text AS leader_pid, \
         query_id::text AS query_id, md5(query) AS query_fingerprint, \
         EXTRACT(EPOCH FROM (now() - query_start)) * 1000 AS elapsed_ms \
         FROM pg_stat_activity \
         WHERE {where_clause} \
         ORDER BY pid"
    )
}

fn obs_locks_sql(request: &IntrospectRequest<'_>) -> String {
    let mut where_clause = "TRUE".to_string();
    push_schema_filter(&mut where_clause, "n.nspname", request.schema);
    push_relation_filter(&mut where_clause, "c.relname", request.relation);
    format!(
        "SELECT l.locktype, l.database::text AS database_oid, d.datname AS database_name, \
         l.relation::text AS relation_oid, n.nspname AS schema_name, \
         c.relname AS relation_name, c.relkind::text AS relation_kind, \
         l.page::text AS page, l.tuple::text AS tuple, l.virtualxid, \
         l.transactionid::text AS transactionid, l.classid::text AS classid, \
         l.objid::text AS objid, l.objsubid::text AS objsubid, \
         l.virtualtransaction, l.pid::text AS pid, l.mode, l.granted, l.fastpath, \
         l.waitstart::text AS waitstart \
         FROM pg_locks l \
         LEFT JOIN pg_database d ON d.oid = l.database \
         LEFT JOIN pg_class c ON c.oid = l.relation \
         LEFT JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE {where_clause} \
         ORDER BY l.pid, l.locktype, l.mode"
    )
}

fn obs_query_statements_sql() -> String {
    "SELECT s.queryid::text AS queryid, s.dbid::text AS dbid, s.userid::text AS userid, \
     d.datname AS database_name, pg_get_userbyid(s.userid) AS user_name, \
     s.calls::text AS calls, s.rows::text AS row_count, \
     s.total_exec_time::text AS total_exec_time, \
     s.mean_exec_time::text AS mean_exec_time, \
     s.min_exec_time::text AS min_exec_time, \
     s.max_exec_time::text AS max_exec_time, \
     s.stddev_exec_time::text AS stddev_exec_time, \
     s.shared_blks_hit::text AS shared_blks_hit, \
     s.shared_blks_read::text AS shared_blks_read, \
     s.shared_blks_dirtied::text AS shared_blks_dirtied, \
     s.shared_blks_written::text AS shared_blks_written, \
     s.temp_blks_read::text AS temp_blks_read, \
     s.temp_blks_written::text AS temp_blks_written \
     FROM pg_stat_statements s \
     LEFT JOIN pg_database d ON d.oid = s.dbid \
     ORDER BY s.total_exec_time DESC"
        .to_string()
}

pub fn observability_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    vec![
        MetadataQuery::new(MetadataQueryKind::ServerInfo, obs_server_info_sql()).optional(),
        MetadataQuery::new(
            MetadataQueryKind::RelationObservations,
            obs_relation_sql(request),
        ),
        MetadataQuery::new(
            MetadataQueryKind::RelationObservations,
            obs_relation_sizes_sql(request),
        )
        .optional(),
        MetadataQuery::new(
            MetadataQueryKind::RelationObservations,
            obs_relation_extra_sql(request),
        )
        .optional(),
        MetadataQuery::new(
            MetadataQueryKind::IndexObservations,
            obs_index_sql(request),
        ),
        MetadataQuery::new(
            MetadataQueryKind::IndexObservations,
            obs_index_sizes_sql(request),
        )
        .optional(),
        MetadataQuery::new(
            MetadataQueryKind::IndexObservations,
            obs_index_extra_sql(request),
        )
        .optional(),
        MetadataQuery::new(MetadataQueryKind::Settings, obs_settings_sql()),
        MetadataQuery::new(MetadataQueryKind::ServerStatus, obs_server_status_sql()),
        MetadataQuery::new(MetadataQueryKind::Sessions, obs_sessions_sql(request)),
        MetadataQuery::new(MetadataQueryKind::Locks, obs_locks_sql(request)),
        MetadataQuery::new(
            MetadataQueryKind::QueryObservations,
            obs_query_statements_sql(),
        )
        .optional(),
    ]
}

// ---------------------------------------------------------------------------
// Observability decoding
// ---------------------------------------------------------------------------

fn obs_key(column: &str) -> String {
    format!("pg.{}", normalized_attr_key(column))
}

fn decode_observability_relations(
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> Vec<RelationObservation> {
    let mut relations: BTreeMap<String, RelationObservation> = BTreeMap::new();
    for rs in results_of(results, MetadataQueryKind::RelationObservations) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["table_name", "relname", "object_name"])
            else {
                continue;
            };
            let schema =
                first_nonempty(rs, row, &["schema_name", "schemaname", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let relation = ObjectName {
                catalog,
                schema,
                name,
            };
            let key = relation.fold_key(true);
            let entry = relations.entry(key).or_insert_with(|| RelationObservation {
                relation: relation.clone(),
                ..Default::default()
            });
            set_some(
                &mut entry.estimated_rows,
                first_u64(rs, row, &["estimated_rows", "row_estimate"]),
            );
            set_some(&mut entry.live_rows, first_u64(rs, row, &["n_live_tup", "live_rows"]));
            set_some(&mut entry.dead_rows, first_u64(rs, row, &["n_dead_tup", "dead_rows"]));
            set_some(&mut entry.inserts, first_u64(rs, row, &["n_tup_ins", "inserts"]));
            set_some(&mut entry.updates, first_u64(rs, row, &["n_tup_upd", "updates"]));
            set_some(&mut entry.deletes, first_u64(rs, row, &["n_tup_del", "deletes"]));
            set_some(
                &mut entry.sequential_scans,
                first_u64(rs, row, &["seq_scan", "sequential_scans"]),
            );
            set_some(
                &mut entry.sequential_tuples_read,
                first_u64(rs, row, &["seq_tup_read", "sequential_tuples_read"]),
            );
            set_some(
                &mut entry.index_scans,
                first_u64(rs, row, &["idx_scan", "index_scans"]),
            );
            set_some(
                &mut entry.index_tuples_fetched,
                first_u64(rs, row, &["idx_tup_fetch", "index_tuples_fetched"]),
            );
            set_some(
                &mut entry.hot_updates,
                first_u64(rs, row, &["n_tup_hot_upd", "hot_updates"]),
            );
            if let Some(value) = first_nonempty(rs, row, &["last_analyze", "last_analyzed"]) {
                entry.last_analyzed = Some(value);
            }
            if let Some(value) = first_nonempty(rs, row, &["last_autoanalyze", "last_autoanalyzed"]) {
                entry.last_autoanalyzed = Some(value);
            }
            if let Some(value) = first_nonempty(rs, row, &["last_vacuum"]) {
                entry.last_vacuum = Some(value);
            }
            if let Some(value) = first_nonempty(rs, row, &["last_autovacuum"]) {
                entry.last_autovacuum = Some(value);
            }
            if let Some(value) = first_nonempty(rs, row, &["stats_reset"]) {
                entry.stats_reset = Some(value);
            }
            insert_all_string_columns(&mut entry.extra, rs, row);
        }
    }
    relations.into_values().collect()
}

fn decode_observability_indexes(
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> Vec<IndexObservation> {
    let mut indexes: BTreeMap<String, IndexObservation> = BTreeMap::new();
    for rs in results_of(results, MetadataQueryKind::IndexObservations) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["index_name", "indexrelname", "index"])
            else {
                continue;
            };
            let Some(table) = first_nonempty(rs, row, &["table_name", "relname", "object_name"])
            else {
                continue;
            };
            let schema =
                first_nonempty(rs, row, &["schema_name", "schemaname", "nspname"]);
            let catalog = first_nonempty(rs, row, &["catalog_name", "catalog"]);
            let relation = ObjectName {
                catalog,
                schema,
                name: table,
            };
            let key = format!("{}|{}", relation.fold_key(true), name.to_ascii_lowercase());
            let entry = indexes.entry(key).or_insert_with(|| IndexObservation {
                relation: relation.clone(),
                index: name.clone(),
                ..Default::default()
            });
            set_some(&mut entry.scans, first_u64(rs, row, &["idx_scan", "scans"]));
            set_some(
                &mut entry.tuples_read,
                first_u64(rs, row, &["idx_tup_read", "tuples_read"]),
            );
            set_some(
                &mut entry.tuples_fetched,
                first_u64(rs, row, &["idx_tup_fetch", "tuples_fetched"]),
            );
            set_some(
                &mut entry.entries,
                first_u64(rs, row, &["entries", "entries_estimate"]),
            );
            set_some(
                &mut entry.size_bytes,
                first_u64(rs, row, &["size_bytes", "index_size_bytes"]),
            );
            if let Some(value) = first_nonempty(rs, row, &["last_idx_scan", "last_used"]) {
                entry.last_used = Some(value);
            }
            insert_all_string_columns(&mut entry.extra, rs, row);
        }
    }
    indexes.into_values().collect()
}

fn decode_observability_sessions(
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> Vec<SessionObservation> {
    let mut sessions = Vec::new();
    for rs in results_of(results, MetadataQueryKind::Sessions) {
        for row in 0..rs.rows.len() {
            let Some(session_id) = first_nonempty(rs, row, &["pid", "session_id", "session"]) else {
                continue;
            };
            let mut extra = BTreeMap::new();
            insert_all_string_columns(&mut extra, rs, row);
            sessions.push(SessionObservation {
                session_id,
                user: first_nonempty(rs, row, &["user_name", "usename", "user"]),
                database: first_nonempty(rs, row, &["database_name", "datname", "database"]),
                state: first_nonempty(rs, row, &["state"]),
                query_fingerprint: first_nonempty(
                    rs,
                    row,
                    &["query_fingerprint", "fingerprint", "query_hash", "query_id"],
                ),
                elapsed_ms: first_f64(rs, row, &["elapsed_ms", "duration_ms"]),
                wait_event: first_nonempty(rs, row, &["wait_event"]),
                client_addr: first_nonempty(rs, row, &["client_addr"]),
                backend_type: first_nonempty(rs, row, &["backend_type"]),
                extra,
            });
        }
    }
    sessions
}

fn decode_observability_locks(
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> Vec<LockObservation> {
    let mut locks = Vec::new();
    for rs in results_of(results, MetadataQueryKind::Locks) {
        for row in 0..rs.rows.len() {
            let pid = first_nonempty(rs, row, &["pid", "holder_pid", "waiter_pid"]);
            let granted = first_boolish(rs, row, &["granted"]);
            let relation_name =
                first_nonempty(rs, row, &["relation_name", "table_name", "relname"]);
            let database = first_nonempty(rs, row, &["database_name", "database", "datname"])
                .or_else(|| first_nonempty(rs, row, &["database_oid"]));
            let relation = relation_name.map(|name| ObjectName {
                catalog: first_nonempty(rs, row, &["catalog_name"])
                    .or_else(|| first_nonempty(rs, row, &["database_name", "datname"])),
                schema: first_nonempty(rs, row, &["schema_name", "nspname"]),
                name,
            });
            let explicit_holder = first_nonempty(rs, row, &["holder", "holding_pid"]);
            let explicit_waiter = first_nonempty(rs, row, &["waiter", "waiting_pid"]);
            let (holder, waiter) = match granted {
                Some(true) => (pid.clone().or(explicit_holder), explicit_waiter),
                Some(false) => (explicit_holder, pid.clone().or(explicit_waiter)),
                None => (explicit_holder, explicit_waiter),
            };
            let mut extra = BTreeMap::new();
            insert_all_string_columns(&mut extra, rs, row);
            locks.push(LockObservation {
                lock_type: first_nonempty(rs, row, &["locktype", "lock_type"]),
                database,
                relation,
                mode: first_nonempty(rs, row, &["mode"]),
                granted,
                holder,
                waiter,
                extra,
            });
        }
    }
    locks
}

pub fn decode_observability(
    observability: &mut InMemoryObservability,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    let has = |kind: MetadataQueryKind| results.iter().any(|(k, _)| *k == kind);
    let mut capabilities = ObservabilityCapabilities::default();

    // ServerInfo -> capabilities.server_version + pg.* server status keys.
    for rs in results_of(results, MetadataQueryKind::ServerInfo) {
        for row in 0..rs.rows.len() {
            if let Some(version) = first_nonempty(rs, row, &["server_version", "version"]) {
                if capabilities.server_version.is_none() {
                    capabilities.server_version = Some(version);
                }
            }
            for (idx, column) in rs.columns.iter().enumerate() {
                let Some(Some(raw)) = rs.rows.get(row).and_then(|r| r.get(idx)) else {
                    continue;
                };
                let trimmed = raw.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
                    continue;
                }
                let key = obs_key(column);
                if key != "pg." {
                    observability.set_server_status(key, raw.clone());
                }
            }
        }
    }

    // Relations / indexes are merged across the primary stats query and the
    // optional size query before recording into the provider.
    for observation in decode_observability_relations(results) {
        observability.record_relation(observation);
    }
    for observation in decode_observability_indexes(results) {
        observability.record_index(observation);
    }

    // pg_settings -> settings keys are `pg.<name>`.
    for rs in results_of(results, MetadataQueryKind::Settings) {
        for row in 0..rs.rows.len() {
            let Some(name) = first_nonempty(rs, row, &["name"]) else {
                continue;
            };
            let Some(setting) = rs.cell(row, "setting").map(str::to_string) else {
                continue;
            };
            observability.set_setting(format!("pg.{}", name.trim()), setting);
        }
    }

    // pg_stat_database + pg_stat_bgwriter -> server_status keys `pg.*`.
    for rs in results_of(results, MetadataQueryKind::ServerStatus) {
        for row in 0..rs.rows.len() {
            for (idx, column) in rs.columns.iter().enumerate() {
                let Some(Some(raw)) = rs.rows.get(row).and_then(|r| r.get(idx)) else {
                    continue;
                };
                let trimmed = raw.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
                    continue;
                }
                let key = obs_key(column);
                if key != "pg." {
                    observability.set_server_status(key, raw.clone());
                }
            }
        }
    }

    for session in decode_observability_sessions(results) {
        observability.record_session(session);
    }
    for lock in decode_observability_locks(results) {
        observability.record_lock(lock);
    }

    // Optional pg_stat_statements aggregates.
    for rs in results_of(results, MetadataQueryKind::QueryObservations) {
        for row in 0..rs.rows.len() {
            let queryid = first_nonempty(
                rs,
                row,
                &["queryid", "query_fingerprint", "fingerprint"],
            );
            let calls = first_u64(rs, row, &["calls"]);
            let rows = first_u64(rs, row, &["row_count", "rows", "total_rows"]);
            let total_exec_time = first_f64(rs, row, &["total_exec_time", "total_exec_time_ms"]);
            let mean_exec_time = first_f64(rs, row, &["mean_exec_time", "mean_exec_time_ms"]);
            let actual_elapsed_us = total_exec_time
                .map(|ms| (ms.max(0.0) * 1000.0).round() as u64)
                .or_else(|| first_u64(rs, row, &["total_exec_time_us"]));
            let mean_elapsed_us = mean_exec_time
                .map(|ms| (ms.max(0.0) * 1000.0).round() as u64)
                .or_else(|| first_u64(rs, row, &["mean_exec_time_us"]));
            let mut extra = BTreeMap::new();
            insert_all_string_columns(&mut extra, rs, row);
            observability.record_query(QueryObservation {
                query_fingerprint: queryid,
                plan_hash: None,
                database: first_nonempty(rs, row, &["database_name", "datname", "database"]),
                user: first_nonempty(rs, row, &["user_name", "usename", "user"]),
                calls,
                estimated_rows: first_f64(rs, row, &["estimated_rows"]),
                actual_rows: rows,
                total_rows: rows,
                estimated_cost: first_f64(rs, row, &["estimated_cost"]),
                actual_elapsed_us,
                mean_elapsed_us,
                actual_bytes: first_u64(rs, row, &["actual_bytes"]),
                profile: None,
                feedback: None,
                observed_at: first_nonempty(rs, row, &["observed_at"]),
                extra,
            });
        }
    }

    capabilities.runtime_relation_stats = has(MetadataQueryKind::RelationObservations);
    capabilities.runtime_index_stats = has(MetadataQueryKind::IndexObservations);
    capabilities.server_settings = has(MetadataQueryKind::Settings);
    capabilities.sessions_activity = has(MetadataQueryKind::Sessions);
    capabilities.locks = has(MetadataQueryKind::Locks);
    capabilities.server_status = has(MetadataQueryKind::ServerStatus);
    capabilities.statement_stats = has(MetadataQueryKind::QueryObservations);
    observability.set_capabilities(capabilities);
    Ok(())
}
