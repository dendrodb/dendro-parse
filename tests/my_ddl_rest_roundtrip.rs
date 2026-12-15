//! MySQL 第十九片（DDL 余项转正）golden（2026-12-14）：
//! 外键（表级 `FOREIGN KEY … REFERENCES` / 列级 `REFERENCES`，`MATCH` 与
//! `ON DELETE|UPDATE` 引用动作）、生成列（`GENERATED ALWAYS AS (expr)`
//! `[VIRTUAL|STORED]`）、列注释、表选项族（`AUTO_INCREMENT`/`COMMENT`/
//! `[DEFAULT] CHARACTER SET`/`[DEFAULT] COLLATE`/`MAX_ROWS` 等 uint 族/
//! `ROW_FORMAT`）、`CONVERT TO CHARACTER SET`、函数索引（`((expr))`）、
//! `CHAR BINARY` 短形态、分区管理族（`ADD/DROP/TRUNCATE/COALESCE/REBUILD/
//! OPTIMIZE/REPAIR/EXCHANGE PARTITION`）、`PARTITION BY` 定义族
//! （HASH/KEY/RANGE/LIST 基础形态 + 无 VALUES/VALUES LESS THAN/VALUES IN）、
//! `SET NAMES`/`SET CHARACTER SET`。
//!
//! 每个正例断言 canonical unparse 逐字节还原 + `parse -> unparse -> parse`
//! 的 AST（含字节 offset）同构；负例断言保持显式 Unsupported / Syntax
//! （不静默丢语义）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.18。

use dendro_parse::dialect::my::ast::{
    AlterTableSpec, AlterTableStmt, AlterTableType, ColumnOptionType, CreateTableStmt,
    Expr, IndexDefType, IndexPartSpecification, MatchType, ParseTree, PartitionDefinitionClause,
    PartitionType, ReferOption, ReferenceDef, SetStmt, Statement, TableOptionType, TableName,
    Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_stmt(tree: &ParseTree) -> &Statement {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    &tree.stmts[0]
}

fn only_create_table(tree: &ParseTree) -> &CreateTableStmt {
    match only_stmt(tree) {
        Statement::CreateTable(c) => c,
        other => panic!("expected CreateTable, got {other:?}"),
    }
}

fn only_alter(tree: &ParseTree) -> &AlterTableStmt {
    match only_stmt(tree) {
        Statement::AlterTable(a) => a,
        other => panic!("expected AlterTable, got {other:?}"),
    }
}

fn only_set(tree: &ParseTree) -> &SetStmt {
    match only_stmt(tree) {
        Statement::Set(s) => s,
        other => panic!("expected Set, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出逐字节相同，再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点（文本与 AST 均不动）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected unsupported marker: {text}");
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn unsupported(sql: &str, production: &str, start: usize, end: usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production: got, span }) => {
            assert_eq!(got, production, "wrong production for {sql:?}");
            assert_eq!(
                (span.start.offset, span.end.offset),
                (start, end),
                "wrong span for {sql:?}: {span:?}"
            );
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

fn syntax_error(sql: &str, start: usize, end: usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => {
            assert_eq!(
                (span.start.offset, span.end.offset),
                (start, end),
                "wrong span for {sql:?}: {span:?}"
            );
        }
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 外键：表级 FOREIGN KEY + 列级 REFERENCES
// ---------------------------------------------------------------------------

#[test]
fn table_level_foreign_key() {
    let sql = "CREATE TABLE t (a INT, PRIMARY KEY (a), FOREIGN KEY fk (a) REFERENCES t2 (id) ON DELETE CASCADE ON UPDATE RESTRICT)";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    assert_eq!(c.constraints.len(), 2);
    let fk = &c.constraints[1];
    assert_eq!(fk.tp, IndexDefType::ForeignKey);
    assert_eq!(fk.name, "fk");
    assert_eq!(fk.keys.len(), 1);
    let r: &ReferenceDef = fk.refer.as_ref().unwrap();
    assert_eq!(r.table.name, "t2");
    assert_eq!(r.index_part_specifications.len(), 1);
    let ips: &IndexPartSpecification = &r.index_part_specifications[0];
    assert_eq!(ips.column.name, "id");
    assert_eq!(ips.expr, None, "FK keys are column keys");
    assert_eq!(r.on_delete.refer_opt, ReferOption::Cascade);
    assert_eq!(r.on_update.refer_opt, ReferOption::Restrict);
    assert_eq!(r.match_type, MatchType::None);
}

#[test]
fn column_level_references() {
    let sql = "CREATE TABLE t (a INT REFERENCES t2 (id) ON DELETE SET NULL)";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let opt = &c.cols[0].options[0];
    assert_eq!(opt.tp, ColumnOptionType::Reference);
    let r = opt.refer.as_ref().unwrap();
    assert_eq!(r.table.name, "t2");
    assert_eq!(r.on_delete.refer_opt, ReferOption::SetNull);
    assert_eq!(r.on_update.refer_opt, ReferOption::NoOption);
}

#[test]
fn foreign_key_match_and_explicit_actions() {
    // `MATCH FULL` 与显式 `NO ACTION` 按写入值还原（不归一省略——上游
    // `ReferenceDef.Restore` 仅在 `ReferOpt != ReferOptionNoOption` 时输出）。
    let sql = "CREATE TABLE t (a INT, FOREIGN KEY (a) REFERENCES t2 (id) MATCH FULL ON DELETE NO ACTION)";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let r = c.constraints[0].refer.as_ref().unwrap();
    assert_eq!(r.match_type, MatchType::Full);
    assert_eq!(r.on_delete.refer_opt, ReferOption::NoAction);
    // MATCH SIMPLE/PARTIAL 同节点；SET DEFAULT 上游解析照记（engine 端警告忽略）。
    assert_reparse_stable(
        "CREATE TABLE t (a INT, FOREIGN KEY (a) REFERENCES t2 (id) MATCH SIMPLE ON DELETE SET DEFAULT)",
    );
    assert_reparse_stable("CREATE TABLE t (a INT, FOREIGN KEY (a) REFERENCES t2 (id) ON UPDATE CASCADE)");
    // 引用列可省略（IndexPartSpecificationListOpt 空）。
    assert_reparse_stable("CREATE TABLE t (a INT, FOREIGN KEY (a) REFERENCES t2)");
}

#[test]
fn alter_table_add_drop_foreign_key() {
    let sql = "ALTER TABLE t ADD FOREIGN KEY fk (a) REFERENCES t2 (id) ON DELETE CASCADE";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let a = only_alter(&__tree);
    assert_eq!(a.specs.len(), 1);
    assert_eq!(a.specs[0].tp, AlterTableType::AddConstraint);
    let fk = a.specs[0].constraint.as_ref().unwrap();
    assert_eq!(fk.tp, IndexDefType::ForeignKey);
    assert_eq!(fk.refer.as_ref().unwrap().on_delete.refer_opt, ReferOption::Cascade);
    // DROP FOREIGN KEY 已在第十八片直译。
    assert_reparse_stable("ALTER TABLE t DROP FOREIGN KEY fk");
}

// ---------------------------------------------------------------------------
// 生成列 + 列注释
// ---------------------------------------------------------------------------

#[test]
fn generated_columns() {
    let sql = "CREATE TABLE t (a INT GENERATED ALWAYS AS (b + 1) VIRTUAL, b INT GENERATED ALWAYS AS (a * 2) STORED)";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let o1 = &c.cols[0].options[0];
    assert_eq!(o1.tp, ColumnOptionType::Generated);
    assert!(!o1.stored);
    let o2 = &c.cols[1].options[0];
    assert_eq!(o2.tp, ColumnOptionType::Generated);
    assert!(o2.stored);
    // 短形态 `AS (expr)`（无 GENERATED ALWAYS）canonical 补全前缀；缺省
    // VIRTUAL/STORED 按 `ColumnOption.Restore` 显式重建 VIRTUAL。
    let text = assert_reparse_stable("CREATE TABLE t (z INT AS (b + 1))");
    assert_eq!(text, "CREATE TABLE t (z INT GENERATED ALWAYS AS (b + 1) VIRTUAL)");
}

#[test]
fn column_comment() {
    let sql = "CREATE TABLE t (a INT COMMENT 'col')";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let opt = &c.cols[0].options[0];
    assert_eq!(opt.tp, ColumnOptionType::Comment);
    assert_eq!(
        opt.expr.as_ref().unwrap(),
        &Expr::ValueExpr(dendro_parse::dialect::my::ast::ValueExpr {
            value: Value::Str("col".to_string()),
            offset: 30,
        })
    );
}

// ---------------------------------------------------------------------------
// 表选项族 + CONVERT TO
// ---------------------------------------------------------------------------

#[test]
fn table_options_family() {
    let sql = "CREATE TABLE t (a INT) AUTO_INCREMENT = 5 COMMENT = 'tbl' DEFAULT CHARACTER SET = utf8mb4 DEFAULT COLLATE = utf8mb4_bin MAX_ROWS = 100 MIN_ROWS = 10 KEY_BLOCK_SIZE = 8 AVG_ROW_LENGTH = 32 ROW_FORMAT = DYNAMIC";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    assert_eq!(c.options.len(), 9);
    assert_eq!(c.options[0].tp, TableOptionType::AutoIncrement);
    assert_eq!(c.options[0].uint_value, 5);
    assert_eq!(c.options[1].tp, TableOptionType::Comment);
    assert_eq!(c.options[1].str_value, "tbl");
    assert_eq!(c.options[2].tp, TableOptionType::Charset);
    assert_eq!(c.options[2].str_value, "utf8mb4");
    assert_eq!(c.options[2].uint_value, 0, "CharsetWithoutConvertTo");
    assert_eq!(c.options[3].tp, TableOptionType::Collate);
    assert_eq!(c.options[6].tp, TableOptionType::KeyBlockSize);
    assert_eq!(c.options[8].tp, TableOptionType::RowFormat);
    assert_eq!(c.options[8].uint_value, 1, "RowFormatDynamic");
    // 其余 ROW_FORMAT 拼写与等号形态。
    assert_reparse_stable("CREATE TABLE t (a INT) ROW_FORMAT = COMPRESSED");
    assert_reparse_stable("CREATE TABLE t (a INT) ROW_FORMAT = REDUNDANT");
    assert_reparse_stable("CREATE TABLE t (a INT) ROW_FORMAT = COMPACT");
    assert_reparse_stable("CREATE TABLE t (a INT) ROW_FORMAT = FIXED");
    assert_reparse_stable("CREATE TABLE t (a INT) ROW_FORMAT = DEFAULT");
    assert_reparse_stable("CREATE TABLE t (a INT) AUTO_INCREMENT=3");
}

#[test]
fn alter_table_table_options() {
    let sql = "ALTER TABLE t COMMENT = 'x', ENGINE = InnoDB";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let a = only_alter(&__tree);
    assert_eq!(a.specs.len(), 2, "逗号分隔的表选项逐项成 spec");
    assert_eq!(a.specs[0].tp, AlterTableType::Option);
    assert_eq!(a.specs[0].options.len(), 1);
    assert_eq!(a.specs[1].tp, AlterTableType::Option);
    assert_eq!(a.specs[1].options.len(), 1);
    // CREATE TABLE 上的表选项与 ALTER 同构。
    assert_roundtrip("CREATE TABLE t (a INT) ENGINE = InnoDB AUTO_INCREMENT = 3");
}

#[test]
fn convert_to_character_set() {
    let sql = "ALTER TABLE t CONVERT TO CHARACTER SET utf8mb4 COLLATE utf8mb4_bin";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::Option);
    let opts = &a.specs[0].options;
    assert_eq!(opts.len(), 2);
    assert_eq!(opts[0].tp, TableOptionType::Charset);
    assert_eq!(opts[0].uint_value, 1, "CharsetWithConvertTo");
    assert_eq!(opts[1].tp, TableOptionType::Collate);
    assert_roundtrip("ALTER TABLE t CONVERT TO CHARACTER SET DEFAULT");
    assert_reparse_stable("ALTER TABLE t CONVERT TO CHARSET utf8mb4");
}

// ---------------------------------------------------------------------------
// 函数索引 + CHAR BINARY 短形态
// ---------------------------------------------------------------------------

#[test]
fn functional_index() {
    let sql = "CREATE INDEX i ON t ((a + b), (a * c) DESC)";
    assert_roundtrip(sql);
    let t = parse_ok(sql);
    let c = match only_stmt(&t) {
        Statement::CreateIndex(c) => c,
        other => panic!("expected CreateIndex, got {other:?}"),
    };
    let parts = &c.index_part_specifications;
    assert_eq!(parts.len(), 2);
    assert!(parts[0].expr.is_some());
    assert!(!parts[0].desc);
    assert!(parts[1].expr.is_some());
    assert!(parts[1].desc);
    // UNIQUE 函数索引 + 单表达式 ASC（升序省略）。
    assert_roundtrip("CREATE UNIQUE INDEX u ON t ((a + 1))");
    assert_reparse_stable("CREATE INDEX i ON t ((a))");
    // 表级约束形态同样接受表达式键（ADD INDEX）。
    assert_reparse_stable("ALTER TABLE t ADD INDEX ((a + 1))");
}

#[test]
fn char_binary_short_form() {
    // `CHAR(n) BINARY` ≡ `BINARY(n)`（同一 FieldType：TypeString + BinaryFlag）；
    // canonical 归一为 BINARY 拼写。
    let text = assert_reparse_stable("CREATE TABLE t (a CHAR(3) BINARY)");
    assert_eq!(text, "CREATE TABLE t (a BINARY(3))");
    let text = assert_reparse_stable("CREATE TABLE t (a CHAR BINARY)");
    assert_eq!(text, "CREATE TABLE t (a BINARY)");
    // 片 41：带 charset 载荷的 OptBinary 直译（FieldType 收 charset）。
    let text = assert_reparse_stable("CREATE TABLE t (a CHAR CHARACTER SET utf8mb4)");
    assert_eq!(text, "CREATE TABLE t (a CHAR CHARACTER SET utf8mb4)");
    let __tree = parse_ok("CREATE TABLE t (a CHAR CHARACTER SET utf8mb4)");
    let c = only_create_table(&__tree);
    assert_eq!(c.cols[0].tp.charset, "utf8mb4");
}

// ---------------------------------------------------------------------------
// 分区管理族
// ---------------------------------------------------------------------------

#[test]
fn partition_management_specs() {
    assert_roundtrip(
        "ALTER TABLE t ADD PARTITION (PARTITION p1 VALUES LESS THAN (10), PARTITION pmax VALUES LESS THAN (MAXVALUE))",
    );
    let __tree = parse_ok("ALTER TABLE t ADD PARTITION (PARTITION p1 VALUES LESS THAN (10))",);
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::AddPartitions);
    assert_eq!(a.specs[0].part_definitions.len(), 1);
    assert!(matches!(
        a.specs[0].part_definitions[0].clause,
        PartitionDefinitionClause::LessThan { .. }
    ));
    assert_eq!(
        a.specs[0].part_definitions[0].options.len(),
        0,
        "no options by default"
    );
    // ADD PARTITION 定义内选项 + NO_WRITE_TO_BINLOG。
    assert_roundtrip(
        "ALTER TABLE t ADD PARTITION NO_WRITE_TO_BINLOG (PARTITION p1 VALUES LESS THAN (5) COMMENT = 'x')",
    );
    // 片 37 MySQL 对齐：ADD/DROP PARTITION 不支持 IF [NOT] EXISTS（1064）。
    syntax_error(
        "ALTER TABLE t ADD PARTITION IF NOT EXISTS NO_WRITE_TO_BINLOG (PARTITION p1 VALUES LESS THAN (5) COMMENT = 'x')",
        28,
        41,
    );
    // PARTITIONS n 形态。
    assert_roundtrip("ALTER TABLE t ADD PARTITION PARTITIONS 4");
    let __tree = parse_ok("ALTER TABLE t ADD PARTITION PARTITIONS 4");
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].num, 4);
    assert!(a.specs[0].part_definitions.is_empty());
    syntax_error("ALTER TABLE t ADD PARTITION IF NOT EXISTS PARTITIONS 4", 28, 41);

    assert_roundtrip("ALTER TABLE t DROP PARTITION p1, p2");
    let __tree = parse_ok("ALTER TABLE t DROP PARTITION p1");
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::DropPartitions);
    assert!(!a.specs[0].if_exists);
    assert_eq!(a.specs[0].partition_names, vec!["p1".to_string()]);
    assert_roundtrip("ALTER TABLE t DROP PARTITION p1");
    syntax_error("ALTER TABLE t DROP PARTITION IF EXISTS p1", 29, 38);

    assert_roundtrip("ALTER TABLE t TRUNCATE PARTITION ALL");
    let __tree = parse_ok("ALTER TABLE t TRUNCATE PARTITION ALL");
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::TruncatePartitions);
    assert!(a.specs[0].on_all_partitions);
    assert_roundtrip("ALTER TABLE t TRUNCATE PARTITION p0, p1");

    assert_roundtrip("ALTER TABLE t COALESCE PARTITION 2");
    let __tree = parse_ok("ALTER TABLE t COALESCE PARTITION LOCAL 3");
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::CoalescePartitions);
    assert_eq!(a.specs[0].num, 3);
    assert!(a.specs[0].no_write_to_binlog, "LOCAL = NO_WRITE_TO_BINLOG 别名");

    for (sql, tp) in [
        (
            "ALTER TABLE t REBUILD PARTITION ALL",
            AlterTableType::RebuildPartitions,
        ),
        (
            "ALTER TABLE t OPTIMIZE PARTITION p0",
            AlterTableType::OptimizePartitions,
        ),
        (
            "ALTER TABLE t REPAIR PARTITION p0, p1",
            AlterTableType::RepairPartitions,
        ),
    ] {
        assert_roundtrip(sql);
        let __tree = parse_ok(sql);
        let a = only_alter(&__tree);
        assert_eq!(a.specs[0].tp, tp);
    }
}

#[test]
fn exchange_partition() {
    let sql = "ALTER TABLE t EXCHANGE PARTITION p0 WITH TABLE t2 WITHOUT VALIDATION";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let a = only_alter(&__tree);
    assert_eq!(a.specs[0].tp, AlterTableType::ExchangePartition);
    assert_eq!(a.specs[0].partition_names, vec!["p0".to_string()]);
    assert_eq!(a.specs[0].new_table.as_ref().unwrap().name, "t2");
    assert!(!a.specs[0].with_validation);
    // 缺省（WITH VALIDATION）不输出后缀——与上游 `AlterTableSpec.Restore`
    // 的 `!WithValidation` 条件一致。
    assert_roundtrip("ALTER TABLE t EXCHANGE PARTITION p0 WITH TABLE t2");
    assert_reparse_stable("ALTER TABLE t EXCHANGE PARTITION p0 WITH TABLE t2 WITH VALIDATION");
}

// ---------------------------------------------------------------------------
// PARTITION BY 定义族
// ---------------------------------------------------------------------------

#[test]
fn partition_by_hash_key() {
    let sql = "CREATE TABLE t (a INT) PARTITION BY HASH (a) PARTITIONS 4";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let p = c.partition.as_ref().unwrap();
    assert_eq!(p.method.tp, PartitionType::Hash);
    assert!(p.method.expr.is_some());
    assert_eq!(p.method.num, 4);
    assert!(p.definitions.is_empty());
    // LINEAR 前缀 + KEY 列清单 + ALGORITHM（上游 Restore 的 `ALGORITHM = n`
    // 拼写在 KEY 列清单之前）。
    assert_roundtrip("CREATE TABLE t (a INT) PARTITION BY LINEAR KEY (a,b)");
    assert_roundtrip("CREATE TABLE t (a INT) PARTITION BY KEY ALGORITHM = 2 (a)");
    let __tree = parse_ok("CREATE TABLE t (a INT) PARTITION BY LINEAR KEY ALGORITHM = 2 (a,b)");
    let c = only_create_table(&__tree);
    let p = c.partition.as_ref().unwrap();
    assert_eq!(p.method.tp, PartitionType::Key);
    assert!(p.method.linear);
    assert_eq!(p.method.key_algorithm, Some(2));
    assert_eq!(p.method.column_names.len(), 2);
}

#[test]
fn partition_by_range_list() {
    let sql = "CREATE TABLE t (a INT) PARTITION BY RANGE (a) (PARTITION p0 VALUES LESS THAN (10), PARTITION p1 VALUES LESS THAN (MAXVALUE))";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    let p = c.partition.as_ref().unwrap();
    assert_eq!(p.method.tp, PartitionType::Range);
    assert_eq!(p.definitions.len(), 2);
    assert!(matches!(
        p.definitions[0].clause,
        PartitionDefinitionClause::LessThan { .. }
    ));
    // `VALUES LESS THAN MAXVALUE`（无括号整分区上限）镜像为 [MaxValue]。
    assert!(matches!(
        &p.definitions[1].clause,
        PartitionDefinitionClause::LessThan { exprs } if exprs.len() == 1 && exprs[0] == Expr::MaxValue
    ));
    // RANGE COLUMNS + 定义内 ENGINE。
    assert_roundtrip(
        "CREATE TABLE t (a INT) PARTITION BY RANGE COLUMNS (a) (PARTITION p0 VALUES LESS THAN (10) ENGINE = InnoDB)",
    );
    // LIST + VALUES IN（多值）。
    assert_roundtrip(
        "CREATE TABLE t (a INT) PARTITION BY LIST (a) (PARTITION p0 VALUES IN (1, 2), PARTITION p1 VALUES IN (3))",
    );
    let __tree = parse_ok("CREATE TABLE t (a INT) PARTITION BY LIST COLUMNS (a) (PARTITION p0 VALUES IN (1, 2))",);
    let c = only_create_table(&__tree);
    let p = c.partition.as_ref().unwrap();
    assert_eq!(p.method.tp, PartitionType::List);
    assert!(matches!(
        &p.definitions[0].clause,
        PartitionDefinitionClause::In { values } if values.len() == 2
    ));
}

// ---------------------------------------------------------------------------
// SET NAMES / SET CHARACTER SET
// ---------------------------------------------------------------------------

#[test]
fn set_names_family() {
    assert_roundtrip("SET NAMES 'utf8mb4'");
    let __tree = parse_ok("SET NAMES 'utf8mb4'");
    let s = only_set(&__tree);
    assert_eq!(s.variables.len(), 1);
    let v = &s.variables[0];
    assert_eq!(v.name, "SetNAMES", "上游 ast.SetNames 常量镜像");
    assert!(!v.is_system);
    assert!(v.extend_value.is_none());

    assert_roundtrip("SET NAMES 'utf8mb4' COLLATE 'utf8mb4_bin'");
    let __tree = parse_ok("SET NAMES 'utf8mb4' COLLATE 'utf8mb4_bin'");
    let s = only_set(&__tree);
    let ext = s.variables[0].extend_value.as_ref().unwrap();
    assert_eq!(
        ext,
        &Expr::ValueExpr(dendro_parse::dialect::my::ast::ValueExpr {
            value: Value::Str("utf8mb4_bin".to_string()),
            offset: 28,
        })
    );

    assert_roundtrip("SET NAMES DEFAULT");
    let __tree = parse_ok("SET NAMES DEFAULT");
    let s = only_set(&__tree);
    assert!(matches!(s.variables[0].value, Expr::DefaultExpr(_)));

    // `SET CHARACTER SET x` canonical 归一 `SET CHARSET 'x'`；`binary` 走
    // `CharsetName: binaryType` 臂（charset.CharsetBin）。
    let text = assert_reparse_stable("SET CHARACTER SET binary");
    assert_eq!(text, "SET CHARSET 'binary'");
    let __tree = parse_ok("SET CHARSET 'binary'");
    let s = only_set(&__tree);
    assert_eq!(s.variables[0].name, "SetCharset", "上游 ast.SetCharset 常量镜像");
    // 混合 `SET NAMES …, @a = 1` 同语句。
    assert_roundtrip("SET NAMES 'utf8mb4', @a = 1");
}

// ---------------------------------------------------------------------------
// 保持精确拒绝（第十九片不转正的形态）
// ---------------------------------------------------------------------------

#[test]
fn kept_rejections_with_spans() {
    // FORCE AUTO_INCREMENT：TiDB 专有拼写（上游 Restore 用 TiDB 特殊注释
    // 重建，MySQL 无该语法）。
    unsupported(
        "CREATE TABLE t (a INT) FORCE AUTO_INCREMENT = 5",
        "FORCE AUTO_INCREMENT",
        23,
        28,
    );
    // TiDB 专有表选项。
    syntax_error("CREATE TABLE t (a INT) AUTO_ID_CACHE = 3", 23, 36);
    syntax_error("CREATE TABLE t (a INT) SHARD_ROW_ID_BITS = 4", 23, 40);
    // TTL 未词法化（TiDB 专有）→ 语法错误；TableOption 的 TTL 拒绝臂为防线。
    syntax_error("CREATE TABLE t (a INT) TTL = c + INTERVAL 1 DAY", 23, 26);
    // 上游解析照记的修饰（CHECKSUM/CONNECTION 等）保持拒绝。片 39 起
    // CONNECTION 为 `EXPLAIN FOR CONNECTION` 词法化，故命中 TableOption 的
    // CONNECTION 显式拒绝臂（Unsupported，不再是语法错误）。
    unsupported(
        "CREATE TABLE t (a INT) CONNECTION = 'x'",
        "CONNECTION table option",
        23,
        33,
    );
    // ALTER TABLE 重分区/管理剩余：REORGANIZE / REMOVE PARTITIONING /
    // CHECK / IMPORT|DISCARD [PARTITION] TABLESPACE / FIRST|LAST PARTITION。
    unsupported(
        "ALTER TABLE t PARTITION BY HASH (a)",
        "ALTER TABLE PARTITION BY (repartitioning)",
        14,
        35,
    );
    // 这些形态经 LALR 走到 AlterTableStmt 动作时 specs 已为空，落在
    // "empty ALTER TABLE" 显式拒绝上（与 HEAD 行为一致——产生式内的
    // 逐臂拒绝为防线）。断言显式错误即可。
    for sql in [
        "ALTER TABLE t REMOVE PARTITIONING",
        "ALTER TABLE t REORGANIZE PARTITION",
        "ALTER TABLE t CHECK PARTITION ALL",
        "ALTER TABLE t IMPORT PARTITION p0 TABLESPACE",
        "ALTER TABLE t DISCARD TABLESPACE",
        "ALTER TABLE t ADD LAST PARTITION LESS THAN (10)",
        "ALTER TABLE t ADD STATS_EXTENDED s1 CARDINALITY(a)",
    ] {
        assert!(
            parse(sql).is_err(),
            "expected explicit error for {sql:?}"
        );
    }
    // 分区定义：TiDB SYSTEM_TIME 版本化分区与 MariaDB 风格 DEFAULT。
    // SYSTEM_TIME 未词法化（TiDB 专有）→ 语法错误；PartitionMethod 的
    // SYSTEM_TIME 拒绝臂为防线。
    syntax_error("CREATE TABLE t (a INT) PARTITION BY SYSTEM_TIME", 36, 47);
    unsupported(
        "CREATE TABLE t (a INT) PARTITION BY LIST (a) (PARTITION p DEFAULT)",
        "DEFAULT partition values",
        58,
        65,
    );
    // 复合分区（SUBPARTITION BY / SUBPARTITION 定义 / SUBPARTITIONS n）。
    unsupported(
        "CREATE TABLE t (a INT) PARTITION BY HASH (a) SUBPARTITION BY HASH (a)",
        "SUBPARTITION BY",
        45,
        57,
    );
    // RANGE INTERVAL 语法糖（上游 ddl 层展开为生成定义）。
    unsupported(
        "CREATE TABLE t (a INT) PARTITION BY RANGE (a) INTERVAL (1 DAY)",
        "RANGE INTERVAL partitioning",
        46,
        54,
    );
    // UPDATE INDEXES / SET TIFLASH。
    // 片 39 起 INDEXES 为 `SHOW INDEXES` 词法化，`UPDATE INDEXES` 命中
    // PartitionOpt 的显式拒绝臂（Unsupported；MySQL 26.10 同为 1064 拒绝）。
    unsupported(
        "CREATE TABLE t (a INT) PARTITION BY HASH (a) UPDATE INDEXES (i LOCAL)",
        "UPDATE INDEXES",
        45,
        51,
    );
    // TIFLASH 未词法化（TiDB 专有）→ 语法错误；SetTiFlash 拒绝臂为防线。
    syntax_error("ALTER TABLE t SET TIFLASH REPLICA 1", 18, 25);
    // SET 族剩余：CONFIG / RESOURCE GROUP 是 TiDB 专有语句（词法/语句
    // 层的 TiDB 边界防线显式拒绝）。
    unsupported("SET CONFIG t1 a = 1", "TiDB-specific statement SET CONFIG", 4, 10);
    // RESOURCE GROUP 未词法化 → 语法错误（SetStmt 的拒绝臂为防线）。
    syntax_error("SET RESOURCE GROUP rg", 13, 18);
    // STATS_AUTO_RECALC / PACK_KEYS 等未收选项——未词法化 → 语法错误
    // （TableOption 的 STATS_* 拒绝臂为防线）。
    syntax_error("CREATE TABLE t (a INT) STATS_AUTO_RECALC = 1", 23, 40);
    // AUTO_RANDOM_BASE（TiDB 专有）未词法化 → 语法错误（拒绝臂为防线）。
    syntax_error("CREATE TABLE t (a INT) AUTO_RANDOM_BASE = 1", 23, 39);
}

#[test]
fn kept_syntax_errors() {
    // 未词法化的 TiDB 词汇 → 语法错误（拒绝臂为防线）。
    syntax_error("CREATE TABLE t (a INT) STATS_PERSISTENT = 1", 23, 39);
    syntax_error("CREATE TABLE t (a INT) ROW_FORMAT = TOKUDB_DEFAULT", 36, 50);
    // HISTORY/CURRENT VALUES 子句（TiDB 版本化分区）。
    syntax_error(
        "CREATE TABLE t (a INT) PARTITION BY LIST (a) (PARTITION p HISTORY)",
        58,
        65,
    );
    // 表名/列名位置的关键字回归：第十九片词法化的 UnReservedKeyword 仍可经
    // 反引号作标识符。
    assert_reparse_stable("SELECT `match`, `less`, `partition` FROM `partial`");
}

#[test]
fn statement_roundtrip_table() {
    // 语用打包：单语句多家族组合，canonical 稳定。
    let sql = "CREATE TABLE t (a INT PRIMARY KEY, b INT GENERATED ALWAYS AS (a + 1) VIRTUAL COMMENT 'gen', c INT REFERENCES t2 (id) ON DELETE CASCADE, FOREIGN KEY fk (a) REFERENCES t2 (id) MATCH SIMPLE ON UPDATE SET NULL) ENGINE = InnoDB AUTO_INCREMENT = 7 DEFAULT CHARACTER SET = utf8mb4 COMMENT = 'tbl' PARTITION BY HASH (a) PARTITIONS 3";
    assert_roundtrip(sql);
    let __tree = parse_ok(sql);
    let c = only_create_table(&__tree);
    assert_eq!(c.cols.len(), 3);
    assert_eq!(c.constraints.len(), 1);
    assert_eq!(c.options.len(), 4);
    assert!(c.partition.is_some());
}

#[test]
fn table_name_offsets_survive_partition_rewrite() {
    // ALTER TABLE 目标表的 offset 在分区管理重写后保持稳定。
    let __tree = parse_ok("ALTER TABLE t TRUNCATE PARTITION ALL");
    let a = only_alter(&__tree);
    assert_eq!(a.table, TableName { schema: String::new(), name: "t".to_string(), partition_names: Vec::new(), index_hints: Vec::new() });
    assert_eq!(a.offset, 0);
}
