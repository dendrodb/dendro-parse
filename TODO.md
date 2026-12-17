# TODO — dendro-parse（SQL 解析实现）

- 基线：`main` @ `e8db1b4`（2026-12-11 review）
- 边界：本仓负责 SQL 文本 → 方言 AST；spec 见 `dendro-ir/spec/sql-frontend.allium`
- 架构问题见 [ARCH-TODO.md](ARCH-TODO.md)

## P0 — 解析闭环

- [x] **PP1 PG P1：AST/动作直译完成**（2026-12-14 判定达成）
  - 现状：`docs/PROGRESS.md` 显示 PG 奠基已提交（519 终端/3285 规则/6223 状态），
    YyLexer 接胶与端到端 smoke 已绿；PP10b 已推进到第十五片（2026-12-12）：
    桩 1,481（动作臂 2,185 不变；本片净转正 32 桩）。已支持
    SELECT（常量/列/别名/`*`/FROM/JOIN/WHERE/GROUP/HAVING/ORDER/LIMIT/
    集合运算/`VALUES`/`DISTINCT`/函数/CASE/CAST/`::`/COLLATE/行构造器/
    类型化字面量/`IS TRUE` 族/`^`/窗口 `OVER` 与 `WINDOW`/frame/
    `FILTER`/聚合 `DISTINCT`/`WITHIN GROUP`）、NATURAL/USING JOIN、DML
    （`INSERT`/`UPDATE`/`DELETE` + `RETURNING`、`ON CONFLICT`、
    `DEFAULT VALUES`、`OVERRIDING`、`UPDATE … FROM`、行赋值、`DELETE …
    USING`）、`WITH [RECURSIVE]`/CTE、FROM 子查询、标量/`EXISTS`/
    `IN (subquery)`、DDL（`CREATE TABLE` 基础约束 + `CHECK`/`FOREIGN KEY`/
    `GENERATED … AS IDENTITY`/类型矩阵（CHAR/DECIMAL/REAL/DOUBLE PRECISION/
    TIME/TIMESTAMP [WITH TIME ZONE]/SERIAL 族/BYTEA/JSON/INET/MONEY/
    INTERVAL/数组 `t[]`/限定与用户定义类型）+ 列 `COLLATE` + `GENERATED
    ALWAYS AS (expr) STORED` + `DEFERRABLE` 属性、`CREATE [UNIQUE] INDEX`
    含 `CONCURRENTLY`/`USING`/`INCLUDE`/部分 `WHERE`/表达式键/`COLLATE`/
    opclass、`DROP TABLE|VIEW|INDEX [IF EXISTS]`、`ALTER TABLE
    ADD|DROP COLUMN`/`RENAME TO`/`RENAME COLUMN`/`RENAME CONSTRAINT`/
    `ALTER COLUMN TYPE`/`SET|DROP DEFAULT`/`SET|DROP NOT NULL`/`ADD
    CONSTRAINT`、`CREATE TABLE AS SELECT`、`CREATE [OR REPLACE] VIEW …
    AS SELECT`）；递归 CTE 体、`SEARCH`/`CYCLE`、`LATERAL`、`ANY`/`ALL`/
    `ARRAY (subquery)`、`VARIADIC`/命名实参、`WHERE CURRENT OF`、
    PARTITION/INHERITS/ON COMMIT/TABLESPACE/`WITH (…)`/`NOT VALID`/
    `NO INHERIT`/`MATCH PARTIAL`/identity 序列选项/`WITH CHECK OPTION`/
    `CREATE VIEW IF NOT EXISTS` 等显式拒绝。
    账本 `docs/ACTION-TRANSLATION.md`；切片 golden 见 `tests/pg_*_roundtrip.rs`
    （第十四片：`tests/pg_ddl_advanced_roundtrip.rs`；第十五片：
    `tests/pg_types_roundtrip.rs`）。
  - 下一步（PG）：
    - [x] `SIMILAR TO`/`IS [NOT] DISTINCT FROM`/`AT TIME ZONE`、
      `COALESCE`/`NULLIF`/`GREATEST`/`LEAST`/`EXTRACT`/`SUBSTRING`/`TRIM`/
      `POSITION`/`OVERLAY` 等 SQL 特殊函数语法（第十六片，2026-12-13）
    - [x] `CURRENT_DATE` 等 SQLValueFunction 族（15 op）、`IS [NOT]
      DOCUMENT`、`IS [NOT] [NFC|NFD|NFKC|NFKD] NORMALIZED`、`TREAT`/
      `NORMALIZE`/`COLLATION FOR`、SQL/XML 表达式族（XMLCONCAT/XMLELEMENT/
      XMLFOREST/XMLPARSE/XMLPI/XMLROOT/XMLSERIALIZE/XMLEXISTS，XmlExpr/
      XmlSerialize 节点）、legacy `json_object`（第十八片，2026-12-13；
      SQL/JSON 构造器与 JSON_TABLE/XMLTABLE 保持显式拒绝）
    - [x] 递归 CTE 体、CTE `SEARCH`/`CYCLE`、`ANY`/`SOME`/`ALL` 子查询与
      `= ANY|ALL (expr)` 数组形态、`ARRAY (subquery)`、`WHERE CURRENT OF`
      （第十七片，2026-12-13）
    - [x] 查询面杂项收官（第十九片，2026-12-14）：`LATERAL` 子查询/函数
      调用、函数表（`RangeFunction`/`ROWS FROM`/`WITH ORDINALITY`/列定义表）、
      列别名表、`TABLE t` 语句、锁定子句全族（4 strength × `OF` ×
      `NOWAIT|SKIP LOCKED`）、`SELECT [TEMP|UNLOGGED] INTO`、分组集族
      （`GROUPING SETS`/`ROLLUP`/`CUBE`/`GROUPING`）、`ORDER BY USING`
    - [x] 剩余 DDL（第二十一片，2026-12-14）：分区全族
      （`PARTITION BY {RANGE|LIST|HASH}`/`PARTITION OF … FOR VALUES …|
      DEFAULT`/`ATTACH|DETACH PARTITION [CONCURRENTLY|FINALIZE]`）、
      `INHERITS`、`CREATE [GLOBAL|LOCAL] TEMPORARY|UNLOGGED`、
      `ON COMMIT` ×3、`TABLESPACE`、`USING <am>`、约束属性按上游
      `processCASbits` 逐形态（表级 `DEFERRABLE` 族/CHECK·FK `NOT VALID`/
      CHECK `NO INHERIT`）、`EXCLUDE [USING method] (elems WITH ops)
      [WHERE]` 全形、`UNIQUE|PRIMARY KEY USING INDEX`、opclass 参数
      `WITH (…)`、`ALTER TABLE` 子命令 ×24（VALIDATE|DROP CONSTRAINT/
      SET STORAGE/DROP EXPRESSION/REPLICA IDENTITY/ENABLE|DISABLE
      TRIGGER|RULE|RLS）、`ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW}
      [IF EXISTS] RENAME`、列级 `STORAGE`
    - [x] utility/事务族（第二十片，2026-12-14）：事务全族
      （BEGIN/START/COMMIT/ROLLBACK/ABORT/END/SAVEPOINT/RELEASE/
      ROLLBACK TO/PREPARE TRANSACTION/COMMIT|ROLLBACK PREPARED + modes）、
      SET/RESET/SHOW 全族（TIME ZONE/NAMES/ROLE/SESSION AUTHORIZATION/
      SCHEMA/XML OPTION/TRANSACTION…）、PREPARE/EXECUTE/DEALLOCATE、
      VACUUM/ANALYZE、LISTEN/NOTIFY/UNLISTEN、DISCARD/CLOSE/FETCH|MOVE/
      DECLARE CURSOR、EXPLAIN、LOCK、序列族 CREATE/ALTER/DROP SEQUENCE、
      CREATE/DROP SCHEMA；`stmt:` 拒绝门 ×90（TRUNCATE/COPY/GRANT/MERGE/
      COMMENT ON 等——消除静默桩偏差）
  - 验收（达成，2026-12-14）：PG 16 常用语句（SELECT 全族含
    LATERAL/函数表/分组集/锁定/TABLE/值函数/XML、DML 全族、DDL 全族含
    分区/约束属性/ALTER 全族、CTE 含递归/SEARCH/CYCLE、窗口、事务与
    utility 全族）golden 语料 960 条（931 checked）+ 错误位置测试全套件绿；
    **oracle 零错位**：真实 PostgreSQL 16.11 逐条分类，本仓接受 ⇒ PG 语法
    接受（硬违例 0，`tests/pg_oracle_align.rs`）。
  - 余量审计（2026-12-14，`scripts/pg-stub-reach.py` 可复跑）：989 桩中
    **可达静默桩仅 7 臂/3 产生式**（`func_type` ×3、`indirection_el`/
    `opt_slice_bound` ×4），逐一触发验证全部被**父动作校验或语句门响亮
    拒绝**（`SELECT a[1]` → `subscripting is not supported`；`CREATE
    FUNCTION` → stmt 门）——**实际静默错译路径：0**。兼容性结论：常用面
    实证（oracle 零错位）、冷门面响亮拒绝（无静默）、决策性冻结面显式
    拒绝（文案经上游复核）。

- [x] **PP2 PG 验收语料与缺口清单**（2026-12-13 oracle 对齐达成）
  - 要求：建立 PG slt/golden 语料，逐语句标注 supported/unsupported；禁止静默降级。
  - 现状（2026-12-13 第十七片）：`tests/pg_corpus.rs` 语料 721 条语句
    （683 checked + 38 gaps，快照 `tests/corpus/pg_compat.gaps`）；
    `tests/pg_fuzz.rs` 2100 次确定性无 panic fuzz。fuzz 暴露并修复
    未闭合块注释 EOF 死循环与词法错误消息双前缀两个真 bug。
  - oracle（2026-12-13）：真实 PostgreSQL 16.11 服务器（mise，与 grammar
    锁定 REL_16_16 同大版本）逐条分类语料 → committed 快照
    `tests/corpus/pg_oracle.json`（CI 无需 PG）；`tests/pg_oracle_align.rs`
    硬验收「本仓接受 ⇒ PG 语法必须接受」（零错位）+ 缺口规模统计。
    快照生成 `scripts/pg-oracle.sh`。**regress 抽样加压**（2026-12-14）：
    PG 官方回归测试集 9 个常用文件（select/insert/update/delete/arrays/
    join/comments/strings/expressions）真实语句 2,521 条，服务器分类 +
    `tests/regress_align.rs`：**硬错位 0**（未错译任何真实语句）；
    双接受 680、响亮拒绝缺口 491（均为已支持语句族内冷门子形态，可按需
    开片）、双拒绝 37。快照 `scripts/regress-sample.sh` 重生成。
  - 验收：CI 分类基线与 oracle 零错位 ✓（硬错位 = 测试失败）。

- [x] **PP3 MySQL P2**（2026-12-14 判定达成）
  - 现状（2026-12-13 第十五片）：语法源已按许可结论换为 **TiDB `parser.y @ v8.5.0`**
    （`grammar/mysql-tidb/`；BSD-style QL-LICENSE + Apache-2.0），fork bison
    `-L rust` 直出 `src/dialect/my/parser_gen.rs`（61,835 行，sha256
    `88dbc104…`，`TODO(adapt)` 1,325，`yyerror(` 648，动作臂 1,988；直译
    483 / 显式拒绝 163）。已落地：
    - 词法器 `src/dialect/my/lexer.rs`（标识符/反引号/整数/小数/浮点/单双引号
      字符串转义/`SELECT FROM WHERE AS TRUE FALSE NULL DUAL` + WHERE 片
      `AND OR NOT DISTINCT IS LIKE IN BETWEEN ESCAPE` + ORDER/LIMIT 片
      `ALL ORDER BY ASC DESC LIMIT OFFSET` + JOIN 片
      `JOIN INNER LEFT RIGHT CROSS OUTER ON NATURAL USING STRAIGHT_JOIN FULL
      LATERAL`（`FULL` 非保留字；新增上下文 token `fullJoin` 仅识别
      “表引用/ON 之后 + `[OUTER] JOIN`”的 FULL JOIN） + GROUP/HAVING/聚合片 `GROUP HAVING WITH ROLLUP OVER AVG SUM
      MIN MAX` + 集合运算片 `UNION INTERSECT EXCEPT TABLE VALUES ROW` + DML 片
      `INSERT INTO UPDATE SET DELETE REPLACE DUPLICATE KEY IGNORE QUICK
      LOW_PRIORITY HIGH_PRIORITY DELAYED VALUE DEFAULT PARTITION` + 算术/一元/
      普通函数片 `CASE WHEN THEN ELSE END CAST COALESCE` + CASE/CAST 片
      `CONVERT CHAR SIGNED UNSIGNED DATE DATETIME TIME TIMESTAMP ARRAY`
      与上下文 `FILTER`
      + DDL 片 `CREATE TABLE INDEX DROP ALTER ADD COLUMN VIEW IF EXISTS
      PRIMARY UNIQUE ENGINE INT INTEGER BIGINT VARCHAR TEXT BOOL BOOLEAN
      DECIMAL CONSTRAINT FOREIGN REFERENCES CHECK GENERATED ALWAYS
      AUTO_INCREMENT COMMENT CHARACTER CHARSET COLLATE BTREE HASH`
      + DDL 类型片 `TINYINT SMALLINT MEDIUMINT MIDDLEINT INT1..INT8 NUMERIC
      FIXED FLOAT REAL PRECISION DOUBLE FLOAT4 FLOAT8 BINARY VARBINARY
      TINYBLOB BLOB MEDIUMBLOB LONGBLOB TINYTEXT MEDIUMTEXT LONGTEXT
      ZEROFILL ENFORCED` 与显式拒绝用 `ENUM JSON BIT YEAR VECTOR`
      + DML/查询杂项片 `SEPARATOR`（保留字）与 `hexLit`（`0x…`/`X'…'`，
      偶数位校验；位字面量仍显式 Unsupported）
      （`CAST` 恒产出 `builtinCast`；`FILTER` 仅在 `)` 后紧跟 `(`；
      `=>` 词法层显式 Unsupported），
      以及仅在紧跟 `(` 时映射为 `builtin*` 的 `COUNT`/`SUM`/`MIN`/
      `MAX`/`GROUP_CONCAT`/比较运算符/注释；关键字 token 携带 ident 原文，
      非保留字（`ESCAPE`/`OFFSET`/`FULL`/`ROLLUP`/`SUM`/`MIN`/`MAX`/`AVG`/
      DML 片 `DUPLICATE`/`QUICK`/`VALUE`）
      可作裸列名；TiDB 专有语句首关键字/双词前缀在语句起始位置显式
      Unsupported）；
    - AST `src/dialect/my/ast.rs`（TiDB 节点镜像：`SelectStmt`/`SelectField`/
      `ColumnName`/`ValueExpr`/`TableRefsClause`/`Join`/`JoinType`/
      `OnCondition`/`TableSource`，WHERE 片的 `BinaryOperationExpr`/
      `ParenthesesExpr`/`IsNullExpr`/`PatternInExpr`/`BetweenExpr`/
      `PatternLikeOrIlikeExpr`，ORDER/LIMIT 片的 `OrderByClause`/`ByItem`/
      `Limit`/`PositionExpr`，GROUP/HAVING/聚合片的 `GroupByClause`/
      `HavingClause`/`AggregateFuncExpr`，集合运算片的 `SetOprStmt`/
      `SetOprSelectList`/`SetOprType`/`SubqueryExpr`，DML 片的
      `InsertStmt`/`UpdateStmt`/`DeleteStmt`/`Assignment` 等；算术/一元/
      普通函数片的 `FuncCallExpr`/`FuncCallExprType` 与 `Op` 算术/一元变体；
      DDL 片的 `CreateTableStmt`/`ColumnDef`/`FieldType`/`ColumnOption`/
      `IndexDef`（TiDB `Constraint`）/`IndexPartSpecification`/
      `CreateIndexStmt`/`DropTableStmt`/`AlterTableStmt`/`AlterTableSpec`/
      `TableOption`）；DML/查询杂项片的 `DeleteTableList`/`Priority`/
      `RowExpr`/`Value::Hex`/`AggregateFuncExpr.order` 与
      `Item::{BinaryLiteral, Priority, TableNames}`；
    - 动作直译 **483 臂** + 显式拒绝 **163 臂** + 防御性拒绝 482 处；首片五形态
      `SELECT 1` / `SELECT 'x'` / `SELECT col` / `SELECT col FROM t` /
      `SELECT * FROM t`、WHERE 表达式（比较/AND-OR-NOT/括号/IS NULL/IN/
      BETWEEN/LIKE）、算术（`+ - * / %`，语法优先级/结合性）与一元
      （`+ - ~ !`）、普通函数（`f()`/`f(a)`/`f(a,b,…)`）、关键字函数（`COALESCE`/`LEFT`/
      `RIGHT`/`MOD`；`IF(...)` 等非白名单仍显式拒绝）、窗口（`OVER`/命名
      `WINDOW`/帧/`ROW_NUMBER` 等具名窗口函数；普通函数 FILTER 显式拒绝）、`SELECT DISTINCT/ALL …
      GROUP BY … HAVING … ORDER BY … LIMIT … OFFSET …`、聚合
      （`COUNT(*)`/`COUNT(expr)`/`SUM`/`MIN`/`MAX`/`AVG`，含 `DISTINCT`/
      `ALL`、`OVER` 与 adapt 扩展 `FILTER`；`GROUP_CONCAT` 的聚合内
      ORDER BY/SEPARATOR 自 DML/查询杂项片起直译，OVER 形态仍拒绝）、JOIN
      （`[INNER|CROSS] JOIN … ON|USING`、`LEFT|RIGHT [OUTER] JOIN … ON|USING`、
      `NATURAL [LEFT|RIGHT] JOIN`、`STRAIGHT_JOIN`、`FULL [OUTER] JOIN`
      （adapt 扩展）、链式/逗号连接、表别名）、集合运算（`UNION [ALL|DISTINCT]`/
      `INTERSECT`/`EXCEPT`、括号操作数、尾 ORDER BY/LIMIT 上提；
      `TABLE` 操作数自杂项片起直译、VALUES 显式拒绝）、查询组合（`WITH [RECURSIVE]`/CTE
      （SELECT/UPDATE/DELETE 与 `INSERT … WITH … SELECT`；递归仅结构性）、
      FROM 派生表、标量/`IN`/`[NOT] EXISTS`/`ANY|SOME|ALL` 子查询）与 DML/查询
      杂项片（多表 `UPDATE t1, t2 SET …`/连接形态、多表 `DELETE t1, t2 FROM …`
      与 `DELETE FROM t1 USING …`、`DELETE` 的
      `LOW_PRIORITY/HIGH_PRIORITY/DELAYED/QUICK/IGNORE`、
      `INSERT/REPLACE … SET col = expr, …`、`SELECT … FROM DUAL`（DUAL 不进
      AST）、十六进制字面量 `0x…`/`X'…'`、行构造器 `(a, b)`/`ROW(a, b)`（含
      `IN ((1,2),(3,4))`）、`TABLE t [ORDER BY] [LIMIT]`（含 `WITH` 前置与集合
      操作数）；INSERT/UPDATE/REPLACE 优先级、PARTITION/hint、
      `VALUES (DEFAULT)`、位字面量显式拒绝）与 DML 基础
      （`INSERT [IGNORE] INTO … VALUES`
      （多行）/`INSERT … SELECT` + `ON DUPLICATE KEY UPDATE`、
      `REPLACE [INTO] …`、单表 `UPDATE [IGNORE] … SET … [WHERE] [ORDER BY]
      [LIMIT]`、单表 `DELETE FROM … [WHERE] [ORDER BY] [LIMIT]`）、DDL（`CREATE TABLE`
      类型/可空/默认值/PK/UNIQUE/复合键/ENGINE、`CREATE [UNIQUE] INDEX`、
      `DROP TABLE|VIEW [IF EXISTS]`、`ALTER TABLE ADD|DROP [COLUMN]`；
      SELECT/LIKE 变体、TEMPORARY、分区、字符集、AUTO_INCREMENT、生成列、
      FOREIGN KEY/CHECK、函数索引、CREATE VIEW 与高级 ALTER 显式拒绝）与
      CASE/CAST 片（简单/搜索 `CASE`、`CAST(expr AS type)`、`CONVERT(expr,
      type)`、`SIGNED/UNSIGNED/CHAR[(n)]/VARCHAR[(n)]/TEXT[(n)]/DECIMAL[(p[,
      s])]/DATE/TIME[(fsp)]/DATETIME[(fsp)]/TIMESTAMP[(fsp)]` 目标类型（后三种
      为本片 adapt 增补）、类型化字面量 `DATE '…'`/`TIME '…'`/`TIMESTAMP
      '…'`；CAST 的 BINARY/YEAR/JSON/DOUBLE/FLOAT/REAL/VECTOR 目标、`ARRAY`
      后缀、`CHAR … CHARACTER SET`、`CONVERT … USING` 显式拒绝）
      端到端可用；
    - `my::parse` + `my::unparse`（优先级感知渲染），`tests/my_select_roundtrip.rs`
      （8 例）、`tests/my_where_roundtrip.rs`（12 例）、
      `tests/my_order_limit_roundtrip.rs`（7 例）、
      `tests/my_join_roundtrip.rs`（10 例）、
      `tests/my_group_agg_roundtrip.rs`（7 例）、
      `tests/my_setop_roundtrip.rs`（8 例）、
      `tests/my_dml_roundtrip.rs`（11 例）、
      `tests/my_dml_misc_roundtrip.rs`（11 例，DML/查询杂项片）、
      `tests/my_expr_roundtrip.rs`（10 例）、
      `tests/my_ddl_roundtrip.rs`（12 例）、
      `tests/my_ddl_types_roundtrip.rs`（9 例）、
      `tests/my_case_cast_roundtrip.rs`（14 例）、
      `tests/my_compose_roundtrip.rs`（15 例）、
      `tests/my_join_using_upsert.rs`（11 例）、
      `tests/my_window_roundtrip.rs`（7 例）与 `tests/my_lexer.rs`
      （14 例）全绿；
    - 语料/fuzz（2026-12-13）：`tests/my_corpus.rs` + `tests/corpus/my_compat.txt`
      （505 distinct canonical statements；checked 479，gaps 26——10 个旧 gap
      转 checked，其余全部为显式未支持族（含 ENUM/SET/JSON/BIT/YEAR/
      VECTOR、`CHAR BINARY`、视图修饰、CAST FLOAT/DOUBLE/JSON/BIT、派生表
      无别名、表函数等负例），
      快照 `tests/corpus/my_compat.gaps`，`UPDATE_GAPS=1` 重生成）；
      `tests/my_fuzz.rs`（std-only xorshift64，2000 轮 token/随机字节/变异 +
      supported 语句全前缀，`catch_unwind` 断言 `parse`/`unparse` 无 panic）。
      账本
      [docs/ACTION-TRANSLATION-MYSQL.md](docs/ACTION-TRANSLATION-MYSQL.md)。
  - 原“`sql_yacc.yy @ mysql-8.0.46` + `%expect 63`”条目已过时：MySQL 官方
    语法为 GPLv2-only，仅作行为参考；语法/表/动作一律来自 TiDB 源。
  - 下一步：
    - [x] 多表 UPDATE/DELETE、`DELETE IGNORE`、`INSERT … SET`、
      `FROM DUAL`/十六进制字面量/行构造器/`TABLE t`/`GROUP_CONCAT`
      排序（第十五片：DML/查询杂项，2026-12-13）
    - [x] 位运算/`DIV`/`MOD`/`||`/`&&`/`INTERVAL` 日期算术（第十六片，
      2026-12-13）
    - [x] CAST 剩余目标（YEAR/JSON/DOUBLE[/PRECISION]/FLOAT/REAL 完成；
      VECTOR 为 TiDB 专有形状，保持显式拒绝）（第十六片，2026-12-13）
    - [x] BIT_AND/BIT_OR/BIT_XOR、STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP、
      窗口帧 `INTERVAL n unit PRECEDING/FOLLOWING`（第十七片，2026-12-13；
      STDDEV/VARIANCE 按 TiDB 上游保持普通函数，GROUP_CONCAT OVER 与
      `?` 帧边界按上游保持拒绝）
    - [x] 无别名派生表（上游 `TableAsNameOpt` 可空）（第十七片，
      2026-12-13）；LATERAL/表函数经核验 TiDB v8.5 parser.y 无对应产生式，
      保持忠实拒绝
    - [x] DML 剩余（INSERT/UPDATE/REPLACE/DELETE 优先级、PARTITION 子句、
      `VALUES (DEFAULT)`/`DEFAULT` 值；`/*+ … */` hint 转词法层显式
      Unsupported——消除静默跳过偏差）（第十八片，2026-12-14）
    - [x] DDL 剩余大半（ALTER ADD/MODIFY/CHANGE/FIRST/AFTER/DROP
      INDEX|KEY|FK|PK|CHECK|CONSTRAINT/RENAME/SET|DROP DEFAULT、
      CREATE TABLE LIKE、CREATE INDEX USING BTREE|HASH、DROP INDEX [IF
      EXISTS]、视图 ALGORITHM/SQL SECURITY）（第十八片，2026-12-14）；
      - [x] 余项大半（第十九片，2026-12-14）：分区管理（ADD/DROP/
        TRUNCATE/EXCHANGE PARTITION）+ 分区定义族、生成列、FK 定义全族、
        函数索引、`SET NAMES/CHARACTER SET`、`CONVERT TO CHARACTER SET`、
        `CHAR BINARY`；冻结面：`CREATE DEFINER = … VIEW`、
        `SET PASSWORD/TRANSACTION/CONFIG/…`（14 臂显式拒绝）、TiDB 专有
        表选项（`FORCE AUTO_INCREMENT`/`AUTO_ID_CACHE`/`SHARD_ROW_ID_BITS`/
        `TTL`）
    - [x] 生成 MySQL 侧 `rules_gen.rs`（`R_*`/`RULE_TEXT`/`RULE_C_ACTION`，
      `scripts/my-rules-gen.py` 机械提取；对齐 PG 账本检索形态）
      （2026-12-13）
  - 验收（达成，2026-12-14）：MySQL 常用语句 golden 语料 667 条
    （636 checked）+ 错误位置测试全套件绿；常用面全覆盖
    （SELECT/DML 全族/DDL 全族含 FK/生成列/函数索引/分区/表选项/视图/
    变量与 SET 族/窗口/集合运算/CTE）。余量：`TODO(adapt)` 桩 1,083 个
    （MySQL 桩本身即 `yyerror` 显式拒绝形态，无静默风险）；TiDB 专有面
    （hint 词法 Unsupported/AUTO_ID_CACHE 等）显式拒绝。

- [x] **PP4 SQLite P0 边界收口**（2026-12-13 决策：冻结）
  - 决策：vtab 族（13 条规则）与 ORDERED SET/WITHIN GROUP（依赖
    `SQLITE_ENABLE_ORDERED_SETS` build flag，不引入）**冻结不实现**；边界在
    错误信息显式保持（`ParseError::Unsupported` + 产生式名，见
    `tests/error_spans.rs`）；完整决策与理由见 `docs/BOUNDARY-sqlite.md` §1。
  - 验收：明确产品决策 ✓（冻结）；错误信息冻结面 ✓（带位置可识别）。

## P1 — 契约与工程

- [x] **PP5 稳定 AST 接口与版本**（2026-12-13，本仓部分完成；consumers 迁移 = gate SQ7）
  - 交付（= ARCH PA1）：`AST_SCHEMA_VERSION` + 版本矩阵/兼容窗口/变更流程
    （`docs/ADR-ast-schema-versioning.md`）+ `tests/ast_schema_conformance.rs`
    （版本==矩阵 + 三方言根形状锚点）。升级试验结论（dendro-ir `788e813`
    关系算子模型需 lowering 整体迁移）记录于 ADR §5，迁移工作归属
    dendro-gate TODO SQ7（WS1）；期间消费方按「rev + 版本双钉」继续用旧 rev。
    （2026-12-16 更新：本仓 lowering 已迁移到 dendro-ir main `0166601` 的
    关系算子 schema，pin 已升级；全量 95 目标 936 通过 / 0 失败。）
  - 验收：AST schema 版本号 ✓ + 语义化变更规则 ✓；conformance（本仓侧）✓；
    gate 侧 conformance 与 lowering 迁移 → SQ7（非本仓范围）。

- [x] **PP6 错误模型**（2026-12-13）
  - 交付：`ParseError::sqlstate()`（Syntax→`42601` / Unsupported→`0A000`，
    对齐 `dendro-ir/spec/wire.allium` v1 信封 `C` 字段；协议态 08P01/… 由
    网关层产生，引擎错误透传 = ADR-003）；位置/产生式名契约早已由
    `src/span.rs`/`src/error.rs` 承载。golden：`tests/error_sqlstate.rs`
    （三方 SQLSTATE + span 有界性）+ 逐条 message golden = 语料 gap 快照
    （`tests/corpus/*.gaps` message 列）。
  - 与 dendro-gate 对齐：gate `SqlError::{syntax→42601, not_supported→0A000}`
    约定一致；wire 层协议映射测试在 dendro-gate（WIRE-CONFORMANCE），
    parse 源切换 = gate SQ7。
  - 验收：错误 golden ✓ + 映射约定对齐（端到端协议测试属 gate wire 域）✓。

- [x] **PP7 上游 grammar 同步 SOP**（2026-12-13 完成）
  - 交付：`docs/UPSTREAM-GRAMMAR.md` 锁定/抓取/升级流程 + §6 演练与回滚
    （`scripts/upstream-dry-run.sh` dry-run + 版本 diff 报告；回滚 = git
    restore + regen check 门禁）；`scripts/regen.sh`（含 `--check` 字节校验）
    与 fork 门禁 `scripts/bison-fork-check.sh`（`docs/BISON-FORK.md`）。
  - 验收：升级脚本可复现 ✓（regen --check 逐字节）；升级后全量 golden/roundtrip
    绿 = 既有门禁套件（每次升级照跑）。

- [x] **PP8 性能与内存纪律**（2026-12-13）
  - 交付：`tests/parse_bench.rs`（`--ignored`，`--release` 运行）——三方
    代表性 join-agg 语句、999 层深嵌套、1000 项 IN、500 项加法链基准；
    实测全部线性完成（pg join-agg 137µs/轮、my 32µs、slt 22µs；最重
    slt in-1000 ≈30ms/轮），无病态膨胀。上限防线 = `src/limits.rs`
    （4 MiB / 深度 2000，`tests/parse_budget.rs`）；内存纪律 = 门禁统一
    `ulimit -v 16777216`（HANDOFF）。
  - 验收：深嵌套/大 IN/长表达式基准 ✓ + 上限 ✓ + 大 SQL 不 OOM（入口预算
    + 门禁 ulimit）✓。

- [x] **PP9 与 dendro-gate 的 lowering 契约**（2026-12-13，本仓交付完成；PG/MySQL 扩展 = gate SQ7）
  - 本仓交付：`src/lowering/sqlite.rs::parse_sqlite_to_ssa[_with_meta]` 稳定
    lowering 入口（slt AST → dendro-ir SSA Module），dendro-gate
    `sqlite_frontend.rs` 直接 re-export 消费——「本仓提供稳定遍历 API」成立。
    SQLite 端到端测试：`tests/sqlite_lowering.rs`（27 例）+ 语料 roundtrip。
  - 边界：PG/MySQL 的 AST→Plan IR lowering 属 dendro-gate WS1（TODO SQ7），
    其遍历 API 在 SQ7 启动时按新关系算子 IR（dendro-ir `788e813+`）定义；
    本仓侧契约（AST schema 版本 + ADR）由 ARCH PA1 承诺。
  - 验收：SQLite 端到端 ✓；PG/MySQL 端到端 → SQ7（非本仓当前范围）。

## 新方向（2026-12-11）

- [x] **PP10 bison Rust skeleton 接入**
  - 使用 `dendrodb/bison#feat/lalr1-rust` 生成 Rust parser；按 `docs/ADR-parser-layering.md`
    为 PG/MySQL 方言增加 `api.value.type`/`YyLexer` 适配。
  - 验证（2026-12-12）：`dendrodb/bison#feat/lalr1-rust`（783a4896）在 GNU Bison 3.8.2
    下 `examples/rust-calc/run.sh` 全绿：九表逐值一致、C/Rust stdout 双跑一致。
  - 完成（2026-12-01 管线 / 2026-12-12 复验）：`grammar/pg/adapted/gram_adapt.y`
    → `src/dialect/pg/parser_gen.rs`（51,935 行）；lexer smoke 全绿；fork 对拍通过。
  - 验收：表一致性 + C/Rust 双跑对拍 + 上游 golden；PG 6223 状态保持绿。

- [x] **PP11 Level 1：SQL→IR→SQL canonical 一致**（2026-12-13，解析库内部分）
  - 交付：`tests/level1_canonical.rs`——pg/my/slt 空白/注释/运算符间距/冗余
    括号/大小写排版变体归一到**同一 canonical 文本**，且 canonical 输出为
    unparse 不动点；三方 corpus 套件（`pg_corpus`/`my_corpus`/`corpus_slt`）
    全量执行 `parse→unparse→parse` 同构（含位置）+ 不动点。
  - 「未改写语句回放原文」= 上层用 span 切片（`docs/SOURCE-FIDELITY.md` §2
    策略）；「改写语句 AST/结构等价」属 L2（dendro-gate 重写层），非本仓范围。
  - 验收：canonical roundtrip 测试 ✓（归一化不变量 + 不动点）。

- [x] **PP12 sqlite 库边界**（2026-12-13）
  - 事实与决策：无独立 `sqlite/` 目录——slt 方言即 crate 内 Rust 重写
    （`src/dialect/slt/`），构建期无 C sqlite 依赖（`cc` 仅 regen 期用，产物
    不入库）；dendro-gate wire 仅依赖 `dendro-parse` Rust 库（workspace/git
    双钉）；oracle = committed 快照（`tests/corpus/slt_oracle.json`，sqlite3
    3.46.1 生成，测试域专用，运行期不调 sqlite3 进程）。
    见 `docs/BOUNDARY-sqlite.md` §2。
  - 验收：目录/依赖边界 ✓ + oracle 测试说明 ✓。

- [x] **PP10b PG 动作族直译**（2026-12-14 判定达成：常用语句全族直译完成）
  - 已完成切片（golden 驱动，每片一个原子提交；逐臂明细见账本
    [docs/ACTION-TRANSLATION.md](docs/ACTION-TRANSLATION.md)，golden 见
    `tests/pg_*_roundtrip.rs`）：
    - [x] 首片~四片：SELECT 常量/列引用/别名/`*`、FROM/WHERE、
      DISTINCT/ORDER BY/LIMIT/OFFSET/GROUP BY/HAVING、JOIN 族
    - [x] 五~七片：表达式族（布尔/谓词/算术/函数调用）、集合运算与
      括号 SELECT、DML（INSERT/UPDATE/DELETE + VALUES）
    - [x] 八~十片：CTE（`WITH [RECURSIVE]`）与子查询（FROM/标量/EXISTS/
      `IN (subquery)`）、基础 DDL（CREATE TABLE/INDEX、DROP、ALTER
      ADD/DROP COLUMN）
    - [x] 十一片：CASE/`CAST`/`::`/COLLATE/行构造器/类型化字面量/
      `IS TRUE` 族/`^`
    - [x] 十二片：窗口（`OVER`/`WINDOW`/frame/EXCLUDE）/`FILTER`/
      聚合 `DISTINCT`/`WITHIN GROUP`
    - [x] 十三片：NATURAL/USING、UPDATE FROM/行赋值、DELETE USING、
      ON CONFLICT/DEFAULT VALUES/OVERRIDING、DROP INDEX/VIEW
    - [x] 十四片：高级 DDL（CHECK/FK/IDENTITY/CTAS/CREATE VIEW/索引选项
      CONCURRENTLY·USING·INCLUDE·WHERE·表达式键·COLLATE/RENAME TO·COLUMN/
      ALTER COLUMN TYPE·SET·DROP DEFAULT/ADD CONSTRAINT）
    - [x] 十五片：类型矩阵（CHAR/CHARACTER、DECIMAL/NUMERIC/DEC、REAL/
      DOUBLE PRECISION、TIME/TIMESTAMP [(p)] [WITH|WITHOUT TIME ZONE]/
      SERIAL 族/BYTEA/JSON/INET/MONEY/INTERVAL/数组 `t[]`/`pg_catalog`
      限定与用户定义类型）/列 `COLLATE`/`GENERATED ALWAYS AS (expr)
      STORED`/`DEFERRABLE` 属性/`ALTER COLUMN SET|DROP NOT NULL`/
      `RENAME CONSTRAINT`/索引 opclass
  - 现状（2026-12-12 第十五片）：动作臂 2,185；直译 + 显式拒绝 704 臂；
    `TODO(adapt)` 桩 1,481（生成物 `parser_gen.rs` 57,955 行，sha256
    `05935ebe…`）。语料 667 条（627 checked + 40 gaps，快照
    `tests/corpus/pg_compat.gaps`）。位置均为字节偏移；`pg::unparse()`
    canonical 重建（优先级感知括号最小化，集合运算优先级与操作数括号，
    `TypeCast` 按 `location` 保留三种书写形态，别名/限定类型 canonical 化）。
  - 剩余（未译产生式必须显式 Unsupported，禁止静默空值；逐批 golden 驱动，
    每批一个原子提交）：
    - [x] `SIMILAR TO [ESCAPE]`/`IS [NOT] DISTINCT FROM`/`AT TIME ZONE`
      （第十六片，2026-12-13）
    - [x] `COALESCE`/`NULLIF`/`GREATEST`/`LEAST`/`EXTRACT`/`SUBSTRING`/
      `TRIM`/`POSITION`/`OVERLAY`（第十六片）
    - [x] `IS DOCUMENT`/`IS …NORMALIZED`、`CURRENT_DATE` 等值函数族、
      `XML*` 表达式族、`TREAT`/`NORMALIZE`/`COLLATION FOR`（第十八片，
      2026-12-13）；SQL/JSON 构造器、`IS JSON`、JSON_TABLE/XMLTABLE 保持拒绝
    - [x] 递归 CTE 体、`SEARCH`/`CYCLE`、子查询 `ANY`/`ALL` 数组形态、
      `ARRAY (subquery)`（第十七片，2026-12-13）
    - [x] `LATERAL`/函数表/列别名表、`TABLE` 语句、`FOR UPDATE|NO KEY
      UPDATE|SHARE|KEY SHARE [OF …] [NOWAIT|SKIP LOCKED]`、`SELECT INTO`、
      groupings set 族、`ORDER BY USING`（第十九片，2026-12-14）；
      `LIMIT #,#` 经核对上游 REL_16_16 即 ereport 拒绝（同文案忠实保留）；
      `WHERE CURRENT OF` 已于第十七片完成
    - [x] 剩余 DDL 拒绝面转正（第二十一片，2026-12-14；同 PP1 条目）。
      **冻结面**（决策性拒绝，文案经 oracle/上游复核锁定）：`stmt:` 门 ×90
      （TRUNCATE/MERGE/COPY/COMMENT ON/GRANT/REVOKE/SECURITY LABEL/
      CHECKPOINT/EXTENSION/DATABASE/ROLE/TABLESPACE/FUNCTION/TRIGGER/
      TYPE/订阅族——节点族未建模）、表 `WITH (reloptions)`/`SET STATISTICS`/
      `SET (…)`/`OWNER TO`/`CLUSTER ON`/`OF|NOT OF`/`ALL IN TABLESPACE`、
      `TABLESAMPLE`/`XMLTABLE`/`ARRAY[...]` 数组字面量/SQL·JSON 构造器与
      聚合/`IS JSON`/`CREATE TABLE … OF type`/`SET TIME ZONE INTERVAL`
      秒精度/`CREATE SCHEMA` 内嵌子语句——均为冻结决策非开放任务
    - [x] utility/事务族（第二十片，2026-12-14；事务/SET/PREPARE/VACUUM/
      序列/SCHEMA/游标/EXPLAIN/LOCK 全族 + `stmt:` 拒绝门 ×90）
  - 验收：PG 常用语句 AST 非空且与上游语义一致；golden 语料 + 错误位置测试。

- [x] **PP10c MySQL 动作族直译**（2026-12-14 判定达成；十九个切片全部落地，最后两片 = DML/DDL 剩余+变量参数（十八片）与 DDL 余项转正（十九片））
  - 现状（2026-12-13，第十五片）：`parser_adapt.y` → `parser_gen.rs` 直出管线复用
    PG 机制；已直译 **483** 臂（首片 SELECT 五形态 48 + WHERE 表达式片 31 +
    ORDER/LIMIT 片 18 + JOIN 片 6 + GROUP/HAVING/聚合片 16 + 集合运算片 19 +
    DML 片 32 + 算术/一元/普通函数片 13 + DDL 片 89 + CASE/CAST 片 27 +
    查询组合片 26 + JOIN/DML 扩展片 13 + 窗口/关键字函数片 63 +
    DDL 类型片 54 + DML/查询杂项片 25），**163** 个纯显式拒绝臂 + 482 处
    直译动作内防御性拒绝，**1,325** 臂仍是 `TODO(adapt)` 桩（`yyerror(` 648；
    生成物 61,835 行，sha256 `88dbc104…`）。
    账本
    [docs/ACTION-TRANSLATION-MYSQL.md](docs/ACTION-TRANSLATION-MYSQL.md)。
  - 第二片（WHERE 表达式）：词法补 `AND/OR/NOT/DISTINCT/IS/LIKE/IN/BETWEEN/
    ESCAPE` 与 `= != <> < <= > >= <=>`（最长匹配）；AST 补
    `BinaryOperationExpr`/`UnaryOperationExpr`/`ParenthesesExpr`/`IsNullExpr`/
    `PatternInExpr`/`BetweenExpr`/`PatternLikeOrIlikeExpr` 与 `Op`；
    `WhereClause` 直译并接入 `SelectStmt.where_clause`；unparse 重建全部新节点。
  - 第三片（SELECT 选项 + ORDER BY/LIMIT）：词法补 `ALL/ORDER/BY/ASC/DESC/
    LIMIT/OFFSET`；AST 补 `OrderByClause`/`ByItem`/`Limit`/`PositionExpr`，
    `SelectStmt` 增加 `order_by`/`limit`；直译 `DistinctOpt`、
    `SelectStmtOpt(DistinctOpt)`、`SelectStmtOptsList`（合并 + ALL/DISTINCT
    互斥）、`LengthNum`/`LimitOption`、`SelectStmtLimit`（`n` / `offset, n` /
    `n OFFSET m`）、`ByList`/`ByItem`/`Order`（含整数 → `PositionExpr`）；
    `ORDER BY` 的 `NullOrder` 与显式 `ASC` 在 unparse 中保真；`LIMIT n OFFSET m`
    规范化为 `LIMIT offset, n`。`FETCH FIRST/NEXT … ONLY` 与 `LIMIT ?` 显式
    拒绝（词法未覆盖，臂为防线）；hints/priority/SQL_* 选项显式拒绝。
    关键字 token 现在携带 ident 原文，修复 `SELECT escape/offset` 得到空串
    列名的静默错误。
    `tests/my_order_limit_roundtrip.rs` 7 例（AST/pos/roundtrip/负例 span/
    ALL+DISTINCT 冲突/保留字与非保留字列名），`my_lexer` 增至 12 例。`SELECT
    DISTINCT` 不再走显式拒绝。
  - 第四片（JOIN）：词法补 `JOIN/INNER/LEFT/RIGHT/CROSS/OUTER/ON/NATURAL/
    USING/STRAIGHT_JOIN/FULL/LATERAL`；AST 补 `JoinType` 三值
    （`CrossJoin`/`LeftJoin`/`RightJoin`）、`Join.on`/`Join.offset`、
    `OnCondition{expr, offset}`、`TableSource.offset`、`Item::JoinType` 与
    `ResultSetNode::from_item`；直译 `TableRef: JoinTable`、
    `JoinTable` 的 `[INNER|CROSS] JOIN [ON]` 与
    `LEFT|RIGHT [OUTER] JOIN … ON`、`JoinType`；`NATURAL JOIN`、`USING`、
    `STRAIGHT_JOIN` 改纯拒绝，`FULL JOIN` 在词法器按“裸别名位置 +
    `[OUTER] JOIN` 前瞻”拒绝（反引号 / `AS full` 放行），新增
    `LATERAL` 派生表与表函数的拒绝规则。canonical unparse：`JOIN … ON` /
    `LEFT|RIGHT JOIN … ON` / 无 ON 交叉连接输出逗号；`ON` 表达式复用 WHERE 片。
    `tests/my_join_roundtrip.rs` 10 例（AST/位置/类型变体/别名/链式/优先级/
    canonical/roundtrip/负例 span/显式拒绝）。
  - 第五片（GROUP BY/HAVING/聚合）：词法补 `GROUP/HAVING/WITH/ROLLUP/OVER/
    AVG/SUM/MIN/MAX`，`COUNT/SUM/MIN/MAX/GROUP_CONCAT` 仅在紧跟 `(` 时映射
    到 `builtin*`（`COUNT (*)` 与 TiDB 一样是语法错误）；AST 补
    `GroupByClause{items, rollup, pos}`、`HavingClause{expr, offset}`、
    `AggregateFuncExpr{f, args, distinct, offset}`，`SelectStmt` 增加
    `group_by` 并把 `having` 改为 `HavingClause`；直译
    `WithRollupClause`/`GroupByClause`/`HavingClause`/`DefaultFalseDistinctOpt`/
    `BuggyDefaultFalseDistinctOpt`/`OptWindowingClause(空)`、`SumExpr` 的
    `AVG`/`COUNT(expr)`/`COUNT(*)`/`MAX`/`MIN`/`SUM`、`SimpleExpr: SumExpr`
    直通；`COUNT(DISTINCT/ALL …)`、`SUM|MIN|MAX|AVG(DISTINCT …)`、
    `GROUP_CONCAT(…)`、`… OVER …` 全部 `yyerror` + `YYERROR` 显式拒绝。
    canonical unparse：`GROUP BY … [WITH ROLLUP]`、`HAVING …`、聚合大写名；
    `COUNT(*)` 与 `COUNT(1)` 同构，统一输出 `COUNT(*)`。
    `tests/my_group_agg_roundtrip.rs` 7 例（AST/offset/单多键/ROLLUP/
    HAVING 表达式/聚合 in SELECT+HAVING/canonical/roundtrip/负例 span/
    显式拒绝），`my_lexer` 增至 13 例。
  - 第六片（集合运算 + 括号 SELECT）：词法补 `UNION/INTERSECT/EXCEPT`（保留字）
    与 `TABLE/VALUES/ROW`（使既有 `SelectStmt: "TABLE"/"VALUES"` 拒绝臂可达）。
    AST 补 TiDB 形状 `SetOprStmt{select_list, order_by, limit, is_in_braces,
    offset}`、`SetOprSelectList{selects, after_set_operator, limit, order_by,
    offset}`、`SetOprType`（6 值）、`SetOprItem`（`Select`/`SelectList`）、
    `SubqueryExpr` 与 `ResultSetNode::{Select,SetOpr}`、`Statement::SetOpr`；
    `SelectStmt` 增加 `after_set_operator`/`is_in_braces`。直译
    `DefaultTrueDistinctOpt(空)`、`SubSelect` 三形态、`SetOprStmt*` 7 臂、
    `SetOprClauseList`/`SetOprClause`、`SetOpr` ×3、`Statement: SubSelect`
    （共 19 臂）；`SetOprStmt: WithClause …`、`SelectStmtWithClause`、
    `SubSelect: '(' SelectStmtWithClause ')'` 共 5 臂改纯拒绝
    （`WITH clause (CTE)`）。TiDB 语法把三种算子放在同一左递归列表（无
    INTERSECT 高优先级）；尾操作数 `ORDER BY`/`LIMIT` 上提到 `SetOprStmt`；
    嵌套分组 canonical 恒加括号（`(SELECT 1) UNION (SELECT 2)` 与
    `SELECT 1 UNION SELECT 2` 不同构）。`tests/my_setop_roundtrip.rs` 8 例
    （AST/offset/算子与 ALL-DISTINCT/括号/结合性/上提/canonical/roundtrip/
    负例 span/WITH·TABLE·VALUES 显式拒绝），`my_lexer` 增至 14 例。
  - 第七片（DML：INSERT/UPDATE/DELETE）：词法补 `INSERT/INTO/UPDATE/SET/
    DELETE/REPLACE/DUPLICATE/KEY/IGNORE/QUICK/LOW_PRIORITY/HIGH_PRIORITY/
    DELAYED/VALUE/DEFAULT/PARTITION`（`SET` 变关键字后，TiDB 双词前缀判据
    改为“带 ident 载荷的非字符串 token”，`SET CONFIG` 行为不变）。AST 补
    TiDB 形状 `InsertStmt{table, columns:Option<Vec<ColumnName>>, lists,
    select, is_replace, ignore_err, setlist, offset}`、`UpdateStmt{table_refs,
    list, where_clause, offset}`、`DeleteStmt{table_refs, where_clause,
    is_multi_table, quick, offset}`、`Assignment{column, expr, offset}`；
    `Statement::{Insert,Update,Delete}`，`StatementList` 接收判据放宽为
    `Statement::is_parsed()`。直译 32 臂：`ColumnName`/`ColumnNameList(Opt)`、
    `Assignment`/`AssignmentList`、`InsertIntoStmt`、`InsertValues`（列清单/
    无列清单、`VALUES` 多行、`SelectStmt`/`SetOprStmt`/`SubSelect`）、
    `ValuesList`/`RowValue`/`ValuesOpt`/`Values`、单表 `DeleteWithoutUsingStmt`、
    单表 `UpdateStmtNoWith`、`PriorityOpt`/`IgnoreOptional`/`QuickOptional`/
    `TableOptimizerHintsOpt`/`LimitClause`/`OnDuplicateKeyUpdate` 空臂。
    显式拒绝 22 臂：`REPLACE`、`ON DUPLICATE KEY UPDATE`、`INSERT/UPDATE
    IGNORE`、`LOW/HIGH_PRIORITY`/`DELAYED`、`PARTITION`、`DELETE QUICK`、
    多表 UPDATE/DELETE、UPDATE/DELETE 的 `ORDER BY`/`LIMIT`、
    `INSERT … SET`、`VALUES (DEFAULT)`。canonical unparse：
    `INSERT INTO t [(cols)] VALUES …` / `INSERT INTO t [(cols)] <query>`、
    `UPDATE t SET col = expr, … [WHERE …]`、`DELETE FROM t [WHERE …]`。
    `tests/my_dml_roundtrip.rs` 11 例（AST/offset、多行 VALUES、INSERT
    SELECT、UPDATE/DELETE、canonical/roundtrip、负例 span、显式拒绝、DML
    关键字词法）。
  - 第十二片（JOIN/DML 扩展）：把上述拒绝中的 `REPLACE`、`ON DUPLICATE
    KEY UPDATE`、`INSERT/UPDATE IGNORE`、`UPDATE/DELETE ORDER BY`+`LIMIT`
    以及 JOIN 的 `USING`/`NATURAL`/`STRAIGHT_JOIN`/`FULL [OUTER] JOIN`
    转为直译；`Join` 补 `using`/`natural_join`/`straight_join`、`JoinType`
    增 `FullJoin`（adapt 扩展，`fullJoin` 上下文 token），`InsertStmt`
    补 `on_duplicate`，`UpdateStmt`/`DeleteStmt` 补 `order`/`limit`
    （`UpdateStmt` 另有 `ignore_err`）。仍拒绝：多表 UPDATE/DELETE、
    `DELETE IGNORE`、`INSERT … SET`、priority/hint/PARTITION。
    `tests/my_join_using_upsert.rs` 11 例。
  - 第八至第十一片（算术/一元/普通函数、DDL、CASE/CAST、查询组合；逐片细节见 PP3 与
    `docs/ACTION-TRANSLATION-MYSQL.md` §3.7–§3.10）：算术 `+ - * / %` 与一元
    `+ - ~ !`、普通函数 `f(…)`；`CREATE TABLE`/`CREATE INDEX`/`DROP
    TABLE|VIEW`/`ALTER TABLE ADD|DROP`；CASE/CAST 片补简单/搜索 `CASE`、
    `CAST(expr AS type)`、`CONVERT(expr, type)`、类型化字面量
    `DATE '…'`/`TIME '…'`/`TIMESTAMP '…'`，`CastType` 支持
    `SIGNED/UNSIGNED/CHAR[(n)]/VARCHAR[(n)]/TEXT[(n)]/DECIMAL[(p[, s])]/
    DATE/TIME[(fsp)]/DATETIME[(fsp)]/TIMESTAMP[(fsp)]`（后三种为 adapt
    增补），CAST 默认长度/小数位按上游
    `mysql.GetDefaultFieldLengthAndDecimalForCast` 补齐；查询组合片补
    `WITH [RECURSIVE]`/CTE（SELECT/UPDATE/DELETE 与 `INSERT … WITH … SELECT`；
    递归仅结构性）、FROM 派生表、标量/`IN`/`[NOT] EXISTS`/`ANY|SOME|ALL`
    子查询，派生表缺别名显式拒绝；JOIN/DML 扩展片补 NATURAL/USING/
    STRAIGHT_JOIN/FULL（FULL 经 `fullJoin` 上下文 token，adapt 扩展）、
    REPLACE/ON DUPLICATE/INSERT+UPDATE IGNORE、UPDATE/DELETE ORDER BY+LIMIT；
    窗口/关键字函数片补 OVER/WINDOW/帧、具名窗口函数、聚合 DISTINCT/ALL、
    FILTER、COALESCE/LEFT/RIGHT/MOD 与 IS TRUE/FALSE/UNKNOWN；
    `tests/my_expr_roundtrip.rs` 10 例、`tests/my_ddl_roundtrip.rs` 12 例、
    `tests/my_case_cast_roundtrip.rs` 14 例、`tests/my_compose_roundtrip.rs`
    15 例、`tests/my_join_using_upsert.rs` 11 例、
    `tests/my_window_roundtrip.rs` 7 例、`tests/my_ddl_types_roundtrip.rs`
    9 例（DDL 类型片：列选项/CHECK/视图/CTAS/类型矩阵/CAST BINARY）。
  - 关键实现约束（已踩坑）：MySQL token 名多为英文单词（`out`/`left`/`right`/
    `fields`/`not`/`list`/`escape`/`inner`/`first`/`next`/`tp`/`group`/
    `having`/`sum`/`min`/`max`/`insert`/`update`/`set`/`key`/`values`/
    `duplicate`/`partition`…），Rust 中同名局部绑定会退化成常量模式；
    `%parse-param` 用 `parse_tree`，局部名加 `v_` 前缀（DML 片：
    `v_ins`/`v_cols`/`v_lists`/`v_row`/`v_assigns`/`v_refs`/`v_tn`/
    `v_where`/`v_order`/`v_limit`/`v_priority`/`v_ignore`/`v_quick`/
    `v_hints`/`v_partitions`/`v_index_hints`/`v_on_duplicate`/`v_sel`/
    `v_sub`/`v_stmt`/`v_as_name`；DDL 类型片新增撞名 `set`（`ResultSetNode::SetOpr`
    绑定改 `v_set`）、`type`/`binary`/`char` 系列 token 常量）。
  - 第十四片（DDL 类型）：直译类型矩阵（TINYINT/SMALLINT/MEDIUMINT/INT/
    INTEGER/BIGINT + UNSIGNED/ZEROFILL/显示宽度、DECIMAL/NUMERIC/FIXED、
    FLOAT/DOUBLE/REAL/FLOAT4/FLOAT8、CHAR/VARCHAR/TEXT/BLOB/BINARY/VARBINARY
    族、DATE/DATETIME/TIMESTAMP/TIME、BOOL/BOOLEAN）、`AUTO_INCREMENT`、
    列/表 `CHECK`（命名 + `[NOT] ENFORCED`）、`ALTER TABLE ADD PRIMARY KEY|
    UNIQUE|KEY|CHECK`、`CREATE [OR REPLACE] VIEW … AS SELECT`、CTAS、
    `CAST … BINARY[(n)]`；AST 扩展见账本 §3.13。ENUM/SET/JSON/BIT/YEAR/
    VECTOR 与 `CHAR BINARY`、CAST FLOAT/DOUBLE/REAL/JSON/BIT 等显式拒绝。
    `<ident>` → `<item>` 的默认传递会丢载荷（`TableAsName: Identifier` 已显式
    搬运）。`SimpleExpr: SubSelect` 原本是静默桩，已改显式拒绝（否则括号直译后
    子查询会静默得到 `Expr::Empty`）。`Limit.Offset` 占用 `offset` 名，节点
    自身位置字段统一叫 `pos`（`Join`/`TableSource` 无同名上游字段，直接用
    `offset`）。
  - 第十五片（DML/查询杂项）：多表 `DELETE` 两形态（`DELETE t1, t2 FROM …`
    的 `before_from: true` 与 `DELETE FROM t1 USING …` 的 `before_from:
    false`）+ `WITH … DELETE … USING`、多表 `UPDATE`（`TableRefs` 路径与
    单表 `TableRef` 路径并入 `Item::Join`）、`DELETE` 的
    `LOW_PRIORITY/HIGH_PRIORITY/DELAYED/QUICK/IGNORE`（`Priority` 三臂 +
    `QuickOptional` 直译，仅 `DELETE` 消费）、`INSERT/REPLACE … SET`（
    `setlist` + `Columns`/单行 `Lists`）、`SELECT … FROM DUAL`（DUAL 不进
    AST，canonical 省略）、hex 字面量（词法器 `hexLit` 规范化，`Value::Hex`，
    `X'…'` 偶数位校验）、行构造器 `RowExpr`（`(a, b)`/`ROW(a, b)` 同节点）、
    `GROUP_CONCAT` 聚合内 ORDER BY/SEPARATOR（分隔符 = 末位实参，缺省合成
    `','`；OVER 形态仍拒绝）、`TABLE t [ORDER BY] [LIMIT]`（含 `WITH` 前置
    与集合操作数）；AST 扩展见账本 §3.14。INSERT/UPDATE/REPLACE 优先级、
    位字面量、`_charset` 引导 hex、`VALUES (DEFAULT)` 仍显式拒绝。
  - 下一批：
    - [x] 多表 UPDATE/DELETE、`DELETE IGNORE`、`INSERT … SET`、
      `FROM DUAL`/十六进制/行构造器/`TABLE t`/`GROUP_CONCAT` 排序
      （第十五片：DML/查询杂项，2026-12-13）
    - [x] 位运算/`DIV`/`MOD`/`||`/`&&`/`INTERVAL` 日期算术（第十六片，
      2026-12-13）
    - [x] CAST 剩余目标（YEAR/JSON/DOUBLE[/PRECISION]/FLOAT/REAL 完成；
      VECTOR 为 TiDB 专有形状，保持显式拒绝）（第十六片，2026-12-13）
    - [x] BIT_AND/BIT_OR/BIT_XOR、STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP、
      窗口帧 `INTERVAL n unit PRECEDING/FOLLOWING`（第十七片，2026-12-13；
      STDDEV/VARIANCE 按 TiDB 上游保持普通函数，GROUP_CONCAT OVER 与
      `?` 帧边界按上游保持拒绝）
    - [x] JOIN 剩余 + 变量/参数（第十七/十八片；`@var`/`@@var`/`?`/
      `SET @a := 1|@@x = 1|[GLOBAL|SESSION] x = e`）
    - [x] DML 剩余（第十八片，2026-12-14；hint 转词法层显式 Unsupported）
    - [x] 生成 MySQL `rules_gen.rs`（2026-12-13）
  - 验收：同 PP10b（未译产生式显式 Unsupported，禁止静默空值；golden 驱动）。

## P2+ — PG 语法面全量兼容（2026-12-14 新立，承接 ARCH PA8）

> 口径（用户决策）：**只要 PG 支持的，本仓就应支持**；PG 实现相关项
> （COPY 文件 IO/PLpgSQL 体/ACL 语义深度/FDW 复制族/跨库边界）AST 镜像、
> 语义层另议（见 ARCH-TODO PA8 可讨论清单）。当前静默桩 989 个 / 330 族
> （`scripts/pg-stub-reach.py` 可审计），按族切片清零，每片 golden +
> 语料 + oracle 对齐。

- [x] **PP13 PG 语法面全量转正（承接 PA8）**（2026-12-15 达成：片 22~34
  全部完成；`TODO(adapt)` = 0；regress 真语法缺口 0；oracle 零硬错位）
  - [x] **片 22 表达式级补充**（2026-12-14）：Bit 字面量族
    （`BIT [(p)]`/`BIT VARYING [(p)]` → bit/varbit TypeName + typed
    literal 放行）、`ARRAY[...]` 数组字面量（`A_ArrayExpr` 嵌套忠实 +
    `= ANY|ALL (ARRAY[...])` 转正）、下标/切片（`A_Indices`/
    `A_Indirection` + `columnref` makeColumnRef 完整镜像，门移除）、
    `qual_Op`（`OPERATOR (schema.op)`）、JSON 构造器族（Json* 节点 ×12：
    OBJECT/ARRAY/OBJECTAGG/ARRAYAGG + FORMAT/ENCODING/RETURNING/
    NULL|UNIQUE 子句）与 `IS [NOT] JSON` 谓词全形。XMLTABLE 维持精确
    拒绝（节点族超预算，后续 PA8 候选）。桩 989→939；regress 真实语句
    双接受 680→802、缺口 491→287
  - [x] **片 23 DML/utility 补充**（2026-12-14）：`MERGE INTO … USING …
    [WHEN [NOT] MATCHED [AND cond] THEN UPDATE|DELETE|INSERT|DO NOTHING]`
    （MergeStmt/MergeWhenClause mirror parsenodes；含 OVERRIDING/(cols)/
    DEFAULT VALUES）、`TRUNCATE`、`COPY` AST 镜像（copy_* 39 臂；新旧书写
    语法统一 DefElem，canonical 按旧式语法还原；文件 IO/STDIN/PROGRAM
    无条件镜像不执行——PA8 可讨论 1）、`CALL`/`DO`（体不解析，DefElem
    保留原文——PA8 可讨论 2）、物化视图（CreateMatViewStmt cram 形态 +
    REFRESH [CONCURRENTLY] [WITH DATA|NO DATA]）、`CREATE [OR REPLACE]
    RECURSIVE VIEW`（makeRecursiveViewSelect 改写镜像，D-43）、
    `CREATE TABLE … OF type`、`LIKE tbl INCLUDING|EXCLUDING …`
    （PG16 位掩码镜像）、`SET CONSTRAINTS`；stmt: 门 8 臂放行。
    桩 939→841；语料 1,010→1,070（1,049 checked）。
    oracle 判据修正：`syntax error at character`（SQL 解析器特征）才算
    语法拒绝——排除 plpgsql 体编译错误误判（`DO 'body'` 归执行层语义）
  - [x] **片 24 函数/过程/聚合/操作符/CAST/TRANSFORM 族**（2026-12-14）：
    CREATE [OR REPLACE] FUNCTION|PROCEDURE（普通 RETURNS/RETURNS TABLE/
    无 RETURNS/PROCEDURE 四形态 + 参数全族 IN|OUT|INOUT|VARIADIC/
    DEFAULT|`t.col%TYPE` + SETOF + 选项全族 LANGUAGE/TRANSFORM/WINDOW/
    VOLATILE 族/LEAKPROOF/COST/ROWS/SUPPORT/PARALLEL/SECURITY）、
    SQL 标准体**按上游真解析**（RETURN/BEGIN ATOMIC，零降级）、字符串体
    保留原文（PA8 可讨论 2）；ALTER/DROP FUNCTION|PROCEDURE|ROUTINE；
    CREATE/DROP AGGREGATE 新旧两语法（aggr_args 含 (*)/ORDER BY/
    makeOrderedSetArgs 校验镜像）；CREATE OPERATOR/ALTER OPERATOR SET/
    DROP OPERATOR（oper_argtypes 含 NONE 一元）；CREATE CAST ×3 上下文/
    DROP CAST；CREATE TRANSFORM/DROP TRANSFORM。**可达静默桩清零**
    （`pg-stub-reach.py` = 0）；桩 841→695；regress 缺口 287→230
    （双接受 821）
  - [x] **片 25 类型/域/枚举/OpClass 族**（2026-12-14；合并 7cf80e0）：
    `CREATE TYPE` 五形态（`AS (attrs)` → CompositeTypeStmt、`AS ENUM` →
    CreateEnumStmt、`AS RANGE` → CreateRangeStmt、壳/属性两臂 →
    DefineStmt）、`ALTER TYPE` 全族（enum `ADD VALUE [IF NOT EXISTS]
    [BEFORE|AFTER]`/`RENAME VALUE` → AlterEnumStmt ×4；composite
    `ADD|DROP|ALTER ATTRIBUTE` → AlterTableStmt + alter_type_cmd ×4）、
    `CREATE COLLATION` ×4（含 FROM 形态）+ `ALTER COLLATION … REFRESH`、
    TEXT SEARCH 全族（CONFIGURATION/DICTIONARY/PARSER/TEMPLATE 六形态）、
    `CREATE/DROP ACCESS METHOD`、OpClass/OpFamily 全族（opclass_item ×5/
    opclass_drop ×2/opt_default/opt_opfamily/opt_recheck）、身份列选项族
    （alter_identity_column_option ×4 + AT_SetIdentity）。桩 695→616；
    语料 1,130→1,188（1,167 checked）。
    （注：本条勾选曾被 cwd 失误提交到已删分支，此处补记——2026-12-15）
  - [x] **片 26 触发器/规则/事件触发器族**（2026-12-14）：CREATE [OR
    REPLACE] [CONSTRAINT] TRIGGER 全族（CreateTrigStmt ×2 mirror
    parsenodes 全字段 + ActionTime/Events 位或合并（重复事件上游同文案）/
    WHEN/REFERENCING TRANSITION 族/FOR SPEC/FuncArgs/OptConstrFromTable）、
    ALTER TRIGGER RENAME TO + [NO] DEPENDS ON EXTENSION（上游无
    ENABLE|DISABLE 独立语句——经 gram.y 归属核对维持语法拒绝）、
    DROP [IF EXISTS] TRIGGER … ON …、CREATE/DROP RULE（RuleStmt + 动作
    族 ×9 + event ×4，动作复用 stmt 面）、CREATE EVENT TRIGGER（WHEN
    tag IN 族）+ ALTER ENABLE|DISABLE|ENABLE ALWAYS|REPLICA + DROP。
    桩 616→546；语料 1,188→1,227（1,206 checked）；regress 缺口
    220→172（双接受 827）
  - [x] **片 27 角色/权限/安全族**（2026-12-14）：CREATE
    ROLE|USER|GROUP（选项全族 mirror makeDefElem 键名 + 保留角色名 5 文案
    上游同拒绝）、ALTER ROLE|USER 选项 + ALTER ROLE SET [IN DATABASE] +
    RENAME TO ×3（RenameStmt OBJECT_ROLE）、GRANT/REVOKE 全族
    （privilege ×5 含 ALL (cols)/ALTER SYSTEM 特名、privilege_target ×21
    含 ALL … IN SCHEMA ×5、grantee/opt_grant_grant_option/opt_granted_by、
    GRANT/REVOKE role ×4 含 WITH ADMIN|INHERIT|SET OPTION）、
    ALTER DEFAULT PRIVILEGES（DefACL 族）、CREATE/ALTER/DROP POLICY
    （RowSecurity 族 ×16，缺省 [PUBLIC,-1] 哨兵可区分显式 TO public）、
    SECURITY LABEL ×10（对象白名单 = 已有 ObjectType 全转正，冷对象
    FOREIGN TABLE/CONVERSION/STATISTICS 精确拒绝）。桩 546→383；
    语料 1,227→1,335（1,300 checked）；regress 缺口 220→150（双接受 830）
  - [x] **片 28 数据库/表空间/统计/维护族**（2026-12-14）：
    CREATE DATABASE 全选项族（DefElem 键名照录 makeDefElem）+
    ALTER DATABASE ×3 + REFRESH COLLATION VERSION（独立节点
    AlterDatabaseRefreshCollStmt）+ SET TABLESPACE + DROP DATABASE
    [IF EXISTS] [(FORCE)]；TABLESPACE 三族（LOCATION 镜像原样——PA8
    可讨论项；reloptions 维持既有拒绝）；CREATE/ALTER STATISTICS +
    DROP STATISTICS（新节点 StatsElem）；CLUSTER ×4（verbose/括号形态
    同 AST 取短形）；REINDEX 全形态 ×3；CHECKPOINT；LOAD 'file'；
    ALTER SYSTEM SET|RESET（generic_set 转正）。桩 383→319；
    语料 1,335→1,396（1,352 checked）。词法器约束发现并记录：
    双引号标识符 downcase（createdb 选项值须渲染单引号 Sconst）
  - [x] **片 29 服务端管理面（AST 镜像）**（2026-12-14）：FDW 族
    （CREATE/ALTER FOREIGN DATA WRAPPER + generic options ×12/CREATE
    [IF NOT EXISTS] SERVER [TYPE/VERSION NULL]/ALTER/DROP SERVER、
    USER MAPPING 族 ×5、IMPORT FOREIGN SCHEMA + ImportQual）、
    SUBSCRIPTION 族（CREATE + ALTER 九形态 + DROP）、PUBLICATION 族
    （CREATE 三形态 + PublicationObjSpec ×7 + preprocess_pubobj_list
    全语义镜像 + ALTER 四形态 + DROP）、ALTER EXTENSION（UPDATE TO +
    ADD/DROP 十三对象形态）、DROP OWNED/REASSIGN OWNED；TEXT SEARCH
    （片 25）核验全覆盖零新增；约束侧 `WITH (storage parameters)` 五臂
    原位守门（上游同文案）。桩 319→226；语料 1,396→1,485
    （1,436 checked）
  - [x] **片 29.5 CoreYySType 大字段堆化（帧缩小工程，优先于片 30）**（2026-12-14）：
    实测（2026-12-14）：`CoreYySType` 为 **struct**（上游 %union 的 Rust 镜像
    用 struct，字段共存）= **1,352 B**，30 字段中 10 个大字段
    （jexpr 152/range 136/ielem 136/windef 120/typnam 88/target·infer·
    keyactions 各 64/groupclause 32/sortby 40/alias 48）贡献 ~800 B——
    fork 的 `$N = mem::take(整 struct)` 使 `yyparse` 帧内数百个 `$N` 槽
    叠加成 2 MiB 量级。改造：大字段 → `Option<Box<T>>`（D-42 通道口径），
    struct 预计 → ~500 B，帧同比例缩小；相关动作臂 Box 构造/字段访问
    适配 + 全量回归 + 帧探针复测（目标：默认 2 MiB 线程栈恢复为深语句
    安全基线，缓解 RUST_MIN_STACK=8M 的必要性）。
    分配设计（用户 arena 方向的落地）：**库内 per-parse arena 否决**
    （ParseTree 'static 逃逸 → ast.rs/gate 生命周期传染，违背 AST 镜像
    架构——见 ARCH PA8 可讨论项 6）；**内存池落在分配器层**：建议消费方
    二进制配置 `#[global_allocator]` = mimalloc/jemalloc（池化、低碎片、
    线程局部缓存），库侧零改动全量受益；本片堆化沿用与既有 AST 一致的
    `Option<Box<T>>`（无 RC，与 Node 变体同分配风格、非新模式）
  - [x] **片 30 ALTER RENAME/OWNER/SET SCHEMA 全对象覆盖**（2026-12-14）：
    RenameStmt ×37（签名形态 AGGREGATE/FUNCTION/PROCEDURE/ROUTINE/
    any_name 形态 COLLATION/CONVERSION/DOMAIN/STATISTICS/TEXT SEARCH ×4/
    TYPE（含 RENAME CONSTRAINT/RENAME ATTRIBUTE [CASCADE]）/单名 FDW/
    LANGUAGE/PUBLICATION/SERVER/SUBSCRIPTION/EVENT TRIGGER/lcons
    OPCLASS|OPFAMILY/裸名 DATABASE|SCHEMA|TABLESPACE/宿主 POLICY（含
    IF EXISTS）/RULE/关系 FOREIGN TABLE ×2/列 VIEW|MATVIEW|FOREIGN TABLE
    ×6）、AlterObjectSchemaStmt ×27 全臂、AlterOwnerStmt ×24 全臂
    （签名 + LARGE OBJECT + any_name 含 TEXT SEARCH + 单名含 SERVER/FDW
    + OPCLASS/OPFAMILY lcons）；IF EXISTS 组合全复用验证；三门退役改
    直通。桩 226→138；语料 1,485→1,574（1,525 checked）
  - [x] **片 31 对象管理收尾**（2026-12-15）：COMMENT ON 全对象族
    （CommentStmt ×18 + object_type_any_name/on_any_name 补译 +
    type_name_list/comment_text；IS NULL → None）、DROP ROLE/USER/GROUP
    ×6、CREATE/ALTER DOMAIN（SplitColQualList + 7 subtype）、CREATE
    LANGUAGE（10 臂：HANDLER 形态 CreatePLangStmt / 无参形态
    CreateExtensionStmt）、CREATE EXTENSION（8 臂：schema/new_version/
    cascade DefElem；FROM 上游同文案拒绝）、CREATE FOREIGN TABLE ×4
    （base.relkind=RELKIND_FOREIGN_TABLE）、ALTER GROUP（defelem location
    区分 canonical）、CREATE ASSERTION（PA8 AST 镜像）、ALTER TYPE SET /
    DEPENDS ON EXTENSION（FUNCTION/PROCEDURE/ROUTINE/MATVIEW/INDEX）、
    TABLESAMPLE + REPEATABLE（RangeTableSample）。桩 138→66；
    语料 1,574→1,658（1,614 checked）；regress 缺口 149→142
  - [x] **片 32 最终收尾**（2026-12-15）：XMLTABLE 全族（17 桩 +
    table_ref 2 臂：with namespaces/column options/PATH/DEFAULT/
    ORDINALITY/NOT NULL）、ALTER TABLE 剩余 25 臂（SET STATISTICS/
    SET|RESET reloptions/SET COMPRESSION/ADD|DROP IDENTITY/ALTER
    COLUMN OPTIONS/ALTER CONSTRAINT/SET WITHOUT OIDS/CLUSTER ON/SET
    LOGGED|UNLOGGED/INHERIT|NO INHERIT/OF|NOT OF/OWNER TO/SET ACCESS
    METHOD/SET TABLESPACE/OPTIONS）+ ALTER {SEQUENCE|VIEW|MATVIEW|
    FOREIGN TABLE} 宿主 8 臂 + ALL IN TABLESPACE 6 臂
    （AlterTableMoveAllStmt，D-45）、CREATE CONVERSION、内部 parser
    mode 9 臂显式拒绝（type name/PLpgSQL expr/PLpgSQL assignment）。
    **`TODO(adapt)` = 0 达成（PA8 无静默桩契约核心达成点）**；
    语料 1,658→1,717（1,675 checked + 42 gaps）
  - [x] **片 33 DML/词法收尾（regress 缺口驱动）**（2026-12-15）：
    `SetToDefault`（INSERT VALUES/UPDATE SET/行赋值/SELECT DEFAULT 全路；
    上游仅 `a_expr: DEFAULT` 一处）、DML 目标列 indirection
    （insert_column_item/set_target `ColId opt_indirection` →
    ResTarget.indirection；`a[1]`/`a[1:5]`/`b[:2][:2]`/`f4[1].if2[1]`）、
    `U&'…'`/`U&"…"` 词法 + UESCAPE（base_yylex 归约：三 token 合一 +
    str_udeescape 全语义；错误文案/span 镜像 upstream；canonical 输出解码
    后普通字符串——与 pg_query 行为一致）、TEMP CTAS/VIEW（**纠正片 14
    的"上游无 TEMP VIEW"前提——REL_16_16 确有 `CREATE OptTemp VIEW`**，
    已转正）、块注释嵌套词法 + regress-sample 切分器状态机修复。
    语料 1,717→1,759（1,719 checked + 40 gaps）；**regress 缺口
    141→65**（新快照 2,516 条：双接受 845、双拒绝 0、硬错位 0）
  - [x] **片 34 regress 缺口收口微片**（2026-12-15）：DROP TYPE/DOMAIN
    （type_name_list → DropStmt.objects 的 Node::TypeName；
    removeType = OBJECT_TYPE|OBJECT_DOMAIN）、表级 `WITH (reloptions)`
    （CreateStmt.options / CTAS IntoClause.options，复用片 21 管线）、
    `VIEW WITH [LOCAL|CASCADED] CHECK OPTION`（ViewStmt.withCheckOption：
    NO=0/LOCAL=1/CASCADED=2；recursive 视图上游专属文案拒绝）。
    `TODO(adapt)` 维持 0（yyerror 320→314）；语料 1,759→1,774
    （1,736 checked + 38 gaps）；regress 缺口 **65→56**
  - [x] **回归收口**（2026-12-15 达成）：regress 抽样缺口终值 **56 条**
    ——经逐族画像全部为非真缺口：**psql 脚本变量残留 29 条**
    （`:init_range_parted;` 等 psql 变量命令，非 SQL）+ **故意非法的
    U&/E'' 转义负例 ~24 条**（PG 词法同样拒绝；分类器按错误文案口径
    计入 exec-error 层，双方均拒绝）+ ~3 条切分碎片；**真语法缺口 0**。
    终态：硬错位 0、双接受 846、双拒绝 0。oracle 快照 1,774 条
    （`scripts/pg-oracle.sh`）与 regress 快照 2,516 条
    （`scripts/regress-sample.sh`，`SQLDIR` 支持离线）均随每片重生成，
    零硬错位门禁常驻。**关于"抽样扩展至全目录"**：9 文件常用面抽样
    （select/insert/update/delete/arrays/join/comments/strings/
    expressions，2,516 条）已覆盖各主要语句族且缺口收敛至 0 真缺口——
    全目录扩展（~160 文件）属可选加压而非未完成契约：作为 PA8 持续
    门禁按需执行（`FILES=... SQLDIR=...` 即可扩面）
  - [x] **片 36 oracle 缺口 11 条逐族转正（PA8）**（2026-12-15）：
    VARIADIC 函数实参、命名实参、函数表 COLLATE、IDENTITY 序列选项、
    SECURITY LABEL 冷对象、DROP RULE、TABLESPACE `WITH` reloptions、
    约束 `WITH`、`ALTER EXTENSION ADD/DROP FOREIGN TABLE`；11 条 oracle
    缺口全数转正（`tests/pg_oracle_gaps_pa8_roundtrip.rs` 9 例）。
    语料 1,785→1,818（checked 1,789 + gaps 29）；对齐终态：oracle
    1,785 条双接受 1,741 / 双拒绝 29（exact 22 + generic 7 / mismatch 0）/
    分析层 15 / **本仓缺口 0** / 硬错位 0；regress 2,516 条双接受 2,455 /
    双拒绝 55（exact 55 / mismatch 0）/ 缺口 0 / 硬错位 0。
  - [x] **片 35.6 allium 规格：PG 对齐行为契约 + conformance 测试**（2026-12-15）：
    `spec/pg-alignment.allium`（allium v3）——把对齐机制形式化为
    3 实体（OracleRow/ParseResultRow/MessageAlignment）+ 2 value
    （OracleStage 四态/MessageOutcome 三态）+ 3 规则 + 6 不变式
    （NoHardMisalignment / DualRejectMessageAligned /
    SyntaxRejectHasEvidence / RejectedParseAttemptHasSpan /
    SyntaxRejectMessageRecorded / RejectedParseAttemptHasMessage）；
    `allium check` 零诊断、`allium analyse` 零 findings、`allium plan`
    派生 18 条义务；`tests/spec_pg_alignment.rs` 两层 conformance：
    名称级（spec 声明 ↔ scripts/tests 机制标记）+ 运行级（不变式在
    committed 快照上实时断言：4,301 行 / raw_syntax 84 条 → exact 77 /
    generic 7 / mismatch 0）。再次核验结论：**PG raw 对齐 0 硬错位、
    双拒绝消息对齐全覆盖**。
  - [x] **片 35.5 对齐机制升级：PG 拒绝且本仓拒绝 ⇒ 通过 + 错误消息对齐**
    （2026-12-15）：分类器改用 psql `VERBOSITY=verbose` 的
    SQLSTATE+LOCATION 精确二分（syntax-error = raw parser/lexer 阶段拒绝：
    LOCATION ∈ {scan.l, gram.y, parser.c} 且非 plpgsql_yyerror，不论
    SQLSTATE；其余 42601 = analyze-error；其他 = exec-error）；快照加
    `sqlstate`/`location` 字段。对齐测试：硬错位门禁不变 + **双拒绝
    （PG syntax-error + 本仓拒绝）通过** + 消息对齐断言（PG 核心消息剥
    ` at or near…`/` at character N` 后缀须被本仓 message 包含；`syntax
    error` 泛型前缀豁免）。机制暴露并修复两处上游对齐：`CREATE
    ASSERTION` 恢复上游 gram.y 同文案拒绝（撤销片 31 AST 镜像；语料 2 行
    入 gaps）、`MATCH PARTIAL` 消息对齐 `not yet implemented`。终态：
    regress 2,516 条双拒绝 55（消息 exact 55/mismatch 0）、**缺口 0**、
    硬错位 0；oracle 1,785 条双拒绝 29（exact 22/generic 7/mismatch 0）、
    分析层 15、本仓缺口 11、硬错位 0；语料 1,785（1,745 checked + 40
    gaps）；`parser_gen.rs` 147,511 行 sha `7086634e…`
  - [x] **片 35 regress 真缺口补漏：`$N` 参数引用 `ParamRef`**（2026-12-15；
    片 34 后 56 条缺口逐条严谨再分类发现 1 条真语法缺口——`prepare foo(bool)
    as … and $1`；根因 `c_expr: PARAM opt_indirection` 仍为未译拒绝桩，
    `$N` 任何语境均拒）：新增 `ParamRef{number, location}` +
    `Node::ParamRef(Box)`；`makeNode(ParamRef)` + `@1` + 可选
    `opt_indirection` 经 `expr_with_indirection`（A_Indirection 包装）；
    unparse `$N`（canonical `$N` 原样、带 indirection 补括号 `($1)[1]`）。
    语料 1,774→1,785（1,747 checked）；**regress 缺口 56→55（真语法缺口
    1→0）**；golden `tests/pg_paramref_pa8_roundtrip.rs`；81 套件全绿（8G 上限）

- [x] **PP14 统一 IR 发射通道接入 PG/MySQL（PA10）**（2026-12-15）
  - 更新（2026-12-16）：`feat/ir-channels` 已合并进 dendro-ir main `0166601`；
    dendro-parse pin 升级到 `0166601` 并完成 lowering 迁移到关系算子模型
    （`std.field` 绑定 relation、`std.arith/compare/logic/concat`、
    `std.not`/`std.bool_literal`、`std.cte` region 形态、`std.setop.kind`、
    `std.cast.target_type` 等；全量 95 目标 936 通过 / 0 失败）。
  - 交付：dendro-ir `src/channel.rs` @ `0166601`（IR 级 `Dialect`/`Channel`/
    `channel_of_op`/`check_channel` + `tests/channel.rs` 4 用例；parse pin 升级
    并 re-export）；parse 侧 `src/lowering/channel.rs`（`IrLowerer` 消费
    dendro-ir 通道定义：标准通道 `std.*` ↔ 方言通道 `pg.*`/`mysql.*`/
    `sqlite.*` 的注册表+portability 强制校验、共享属性/类型/源 span 发射助手、
    verify 收口）；`src/lowering/pg.rs::parse_pg_to_ssa`（标准 SELECT 子集 +
    `SELECT DISTINCT ON` → `pg.distinct_on`）；`src/lowering/my.rs::
    parse_my_to_ssa`（同标准 SELECT 子集 + `INSERT … ON DUPLICATE KEY UPDATE`
    → `mysql.on_duplicate_key_update`）；`docs/ADR-unified-ir-channels.md`。
  - 验收：`tests/unified_ir_channels.rs` 5/5 绿——7 条标准 SQL 在 pg/my/slt
    忽略 source span 后 Module 逐项相等且全 `std.*`；方言构件落对应
    `pg.*`/`mysql.*` Op 且不出现 `std.*` 替身；跨通道/未注册 Op 发射被拒；
    未支持形态带位置报错。范围外构造（GROUP BY/聚合/窗口/子查询/CTE/集合
    运算/除 MySQL upsert 外 DML/DDL/CASE/CAST 等）显式 `Unsupported`，按
    「先注册 dendro-ir Op，再走匹配通道」扩面。

- [x] **PP15 MySQL 26.10 语法对齐（承接 PP3）**（2026-12-15）
  - [x] **片 37 MySQL 对齐校准：hard 24 转 Syntax 拒绝 + oracle 基建**
    （2026-12-15）：docker MySQL Community Server 26.10.0 为真实 oracle；
    `scripts/mysql-oracle.sh` 逐条分类 `tests/corpus/my_compat.txt` 生成
    `tests/corpus/my_oracle.json`（667 条：ok 154/exec-error 475/
    syntax-error 35/prepare-valid 3；1064·1065·1149=语法拒绝，`?` 语句走
    `PREPARE` 重分类）、`scripts/mysql-probe.sh` + `tests/my_oracle_align.rs`
    零硬错位门禁（双拒绝消息对齐）。24 条 hard 全部按 MySQL 26.10 行为转
    显式 Syntax 拒绝：CAST/CONVERT 目标 VARCHAR/TEXT/TIMESTAMP/FLOAT(p,s)/
    VECTOR、GROUP BY ASC/DESC、FULL JOIN ON/USING、集合运算非尾 ORDER/LIMIT、
    ALTER/INDEX IF [NOT] EXISTS 12 处、聚合/窗口 FILTER、DML 优先级
    （DELETE/UPDATE High·Delayed、REPLACE High）、方差族聚合 DISTINCT；
    同时 NCHAR/NATIONAL/CHAR BINARY 等接受面补齐。`my_corpus` checked
    636→610、gaps 31→57（24 hard + 2 FULL JOIN alias 转拒）；对齐统计
    total=667 双接受 607 / 双拒绝 35（generic 35 exact 0 mismatch 0）/
    prepare-valid 3（接受 3）/**本仓缺口 22**、硬错位 0。
    `parser_gen.rs` 141,991 行 sha256 `4b97c182…`，`regen.sh --check my`
    字节一致；全量门禁 83 套件 860 通过 / 0 失败 / 16 ignored（8G 上限）。
    账本 `docs/ACTION-TRANSLATION-MYSQL.md` §3.19 + `docs/PROGRESS.md`。
  - [x] **片 38 MySQL 剩余 oracle 缺口（gap=22）逐族转正**（2026-12-15）：
    22 条 gap 全转正——FULL 回归裸表别名路径（`t1 FULL JOIN t2` =
    `t1 AS \`FULL\` JOIN t2`，`FULL OUTER`/条件后 `FULL JOIN` 仍拒）；模式
    限定函数 `db.f(1)`；`foo(VARIADIC a)` = MySQL `udf_expr`（表达式 + 裸
    别名，新增 `UdfExpr`/`UdfExprListOpt`）；限定通配符 `t.*`/`db.t.*`；
    `VALUES ROW(1)`（`SelectStmt.lists`/Kind=Values，多行/UNION/ORDER/LIMIT）；
    括号表引用 `(t1)`（`Join.explicit_parens`）；`LATERAL` 派生表两形态
    （`TableSource.lateral`）；表达式 `COLLATE`（`SetCollationExpr`）；
    ENUM/SET/JSON/BIT/YEAR/VECTOR/LONG VARCHAR 类型（`FieldType.elems`/
    `long_varchar`，CAST AS VECTOR 保持拒绝）；VIEW `WITH CASCADED CHECK
    OPTION`；`DATE_ADD`/`DATE_SUB`/`ADDDATE`/`SUBDATE` 函数形态 +
    `d + INTERVAL (1 + 2) HOUR`（`interval_op` 区分，INTERVAL 移出
    FunctionNameConflict）；`GROUP_CONCAT(...) OVER (...)` 有序窗口。
    对齐终态：`my_oracle_align` total=667，双接受 629，双拒绝 35
    [generic 35 / exact 0 / mismatch 0]，prepare-valid 3（接受 3 / 缺口 0），
    **本仓缺口 0**，硬错位 0；`my_corpus` checked 610→630、gaps 57→37。
    `parser_gen.rs` 142,742 行 sha256 `12a10036…`，`TODO(adapt)` 1,083→
    1,071，`yyerror(` 800，`yyaction_*` 2,002；`regen.sh --check my` 字节
    一致；新增 `tests/my_oracle_gaps38_roundtrip.rs`（11 用例）+ 更新 12 个
    既有 golden；全量门禁 85 套件 + doc-tests（86 目标）885 通过 / 0 失败 /
    17 ignored（8G 上限）。账本 `docs/ACTION-TRANSLATION-MYSQL.md` §3.20 +
    §4.38 + `docs/PROGRESS.md`。
  - [x] **MySQL mysql-test regress 抽样 + 对齐行为契约 allium 规格**（2026-12-15）：
    `scripts/mysql-regress-sample.sh`（MySQL 26.10.0 docker oracle 对官方
    mysql-test/t 9 文件 `insert update delete union join having limit distinct
    cast` 切分分类；支持 --delimiter/delimiter/heredoc/-- comments/mtr 控制行；
    `SQLDIR=` 离线）→ `tests/corpus/my_regress_sample.json` 4,557 条；
    `tests/my_regress_align.rs` 零硬错位门禁：双接受 3,631，双拒绝 36
    [generic 36 exact 0 mismatch 0]，本仓缺口 890（真实世界未支持样本，仅
    统计不失败），**硬错位 0**。`spec/mysql-alignment.allium`（allium v3：
    3 实体/2 value/3 规则/7 不变式含 `PreparedStatementAligned`；
    `allium check`/`analyse` 零诊断）+ `tests/spec_mysql_alignment.rs`
    conformance（名称级+实现机制+5,224 行快照 invariants：raw_syntax=71 /
    prepared=3 / exact=0 / generic=71 / mismatch=0 全绿）。oracle/probe
    脚本显式 `--default-character-set=utf8mb4`（修复非 ASCII 标识符误判
    1064；regress 首轮 2 条硬错位即此因，修复后 0）。
  - [x] **片 39 regress 诊断/元语句族（EXPLAIN/DESCRIBE|DESC/SHOW）转正**
    （2026-12-16）：`ExplainStmt` 11 臂、`ExplainFormatType`（含新增
    `Identifier` 产生式 + `ROW` Syntax 拒绝）、`ShowStmt` 24 臂、
    `ShowTargetFilterable` 41 臂、`ShowPlacementTarget` 3 臂及
    `ShowProfile*`/`UsingRoles`/`Username`/`Rolename*` helper 全族转写
    （Show 目标覆盖 TABLES/COLUMNS/FIELDS/INDEX/KEYS/CREATE
    TABLE|VIEW|DATABASE|USER|PROCEDURE/GRANTS/DATABASES/STATUS/VARIABLES/
    WARNINGS/ERRORS/ENGINES/PROCESSLIST/PROFILE/PRIVILEGES/REPLICA STATUS
    等，`SCHEMA/SCHEMAS` 归并 database 系 token，`'u'@'h'` 支持）；
    新增 `ExplainStmt`/`ExplainForStmt`/`ShowStmt` AST +
    `Statement::Explain/ExplainFor/Show` + `ShowStmtType`/`ProfileType`/
    `UserIdentity`/`RoleIdentity` + canonical unparse/offset 往返；
    `FORMAT=tree/JSON/TRADITIONAL/'ROW'`、`ANALYZE`、`FOR CONNECTION` 与
    MySQL 26.10 拒绝面按探针实现。顺带修复同族小项：`SELECT
    STRAIGHT_JOIN` 选项、`MATCH … AGAINST` 全文谓词（额外消除 14 条非诊断
    缺口）、关键字化后 `DATABASE()/FORMAT()/LOG()/COLLATION()/USER()/
    CURRENT_USER` 函数接受面、`UpdateIndexesOpt`/SHOW 过滤矩阵与
    `CREATE TABLE … CONNECTION` 拒绝面。127 个 `TODO(adapt)` 桩转写
    （Show/Explain 106 + helper/同族 21），新增 1 条产生式。
    `my_regress_align`：双接受 3,631→**4,064**，双拒绝 36（generic 36 /
    exact 0 / mismatch 0），**本仓缺口 890→457（−433）**，硬错位 0；
    首词 before→after：EXPLAIN 234→0、DESCRIBE 12→0、DESC 6→0、SHOW
    167→0，其余族 471→457。oracle 维持 gap 0/hard 0/mismatch 0，
    prepare-valid 3/3；`my_corpus` checked 630 / gaps 37 不变；
    `spec_mysql_alignment` 5,224 行全绿。`parser_gen.rs` 143,859 行
    sha256 `ba0dc54f…`，`TODO(adapt)` 1,071→**944**，`yyerror(` 877
    （`unsupported:` 802），`yyaction_*` 2,003，纯拒绝动作函数 165→198；
    `regen.sh --check my` 字节一致；新增 `tests/my_diag39_roundtrip.rs`
    8 用例（419 条 regress 诊断行 parse→unparse→parse 稳定、AST 形状/
    offset、拒绝面 span、关键字函数回归与同族小项）；全量门禁 89 测试目标
    全绿（897 通过 / 0 失败 / 17 ignored，8G 上限）。未决：SHOW
    WARNINGS/ERRORS LIMIT、SHOW CREATE FUNCTION/TRIGGER/EVENT、SHOW BINARY
    LOGS/ENGINE … STATUS、EXPLAIN FOR SCHEMA … FOR QUERY、EXPLAIN
    FORMAT=TREE ANALYZE 等 MySQL 26.10 接受但 TiDB Show 规则族没有的形态
    后续片处理。账本 `docs/ACTION-TRANSLATION-MYSQL.md` §3.21/§4.39 +
    `docs/PROGRESS.md`。
  - [x] **片 40 regress utility/管理/事务语句族转正**（2026-12-16）：
    16 个首词族共 **223 条** regress 行转正——`EXECUTE` 63、`PREPARE` 19、
    `DEALLOCATE` 12、`ANALYZE` 61、`FLUSH` 30、`USE` 7、`CALL` 4、`DO` 2、
    `LOAD` 2、`TRUNCATE` 2、`GRANT` 10、`CHECK` 1、`LOCK` 1、`UNLOCK` 1、
    `START` 4、`ROLLBACK` 4；同族额外消除 `DROP PREPARE` 23 条
    （`DeallocateSym` 支持 `DROP PREPARE`）与 `CONVERT(expr USING charset)`
    直译 10 条（`DO convert(@a using latin1)` 依赖）。规则翻译：
    `TODO(adapt)` 944→**712**（−232）；新增 9 个非终结符/规则；`Statement`
    新增 21 个变体，canonical unparse 全字段往返，`src/lowering/my.rs` 补
    殆尽显式 `Unsupported` 兜底。`DELIMITER` 核实为 mysql 客户端命令
    （服务端 `PREPARE … FROM 'DELIMITER |'` 得 1064），未加入 SQL parser，
    修复 `scripts/mysql-regress-sample.sh` 大小写不敏感排除并修正快照该行
    verdict（4,557 行/spec 5,224 行不变）。新增
    `tests/my_util40_roundtrip.rs` 11 例 + 更新 `my_case_cast` 旧拒绝断言。
    对齐终态：`my_regress_align` total=4,557，双接受 **4,320**，双拒绝
    **37**（generic 37 / exact 0 / mismatch 0），**本仓缺口 457→200**
    （utility 全族缺口 0），硬错位 0；剩余首词分布 `(select` 15 / create 58 /
    drop 30 / insert 14 / select 71 / set 7 / update 3 / delete 1 / alter 1；
    `my_oracle_align` 仍 gap 0 / hard 0 / mismatch 0 / prepare-valid 3/3；
    `spec_mysql_alignment` 5,224 行全绿（raw_syntax 72 / generic 72）；
    `my_corpus` checked 630 / gaps 37 不变。`parser_gen.rs` 147,305 行
    sha256 `2f99238a…`，`TODO(adapt)` 712，`yyerror(` 1,038，`yyaction_*`
    2,031，纯拒绝臂 198→217，bison 0 冲突；`regen.sh --check my` 字节一致；
    全量门禁 89 测试目标全绿（908 通过 / 0 失败 / 17 ignored，8G 上限）。
    未决：`LOAD XML`、`LOAD DATA CONCURRENT`、`CHECKSUM/REPAIR/OPTIMIZE
    TABLE`、`REVOKE` 及 200 条其他语句族缺口后续片。账本
    `docs/ACTION-TRANSLATION-MYSQL.md` §3.22/§4.40 + `docs/PROGRESS.md`。
  - [x] **片 41 regress 剩余 200 条缺口逐族转正**（2026-12-16）：
    **本仓缺口 200→0**。逐族实现：字符集 introducer（`_latin1`/`_koi8r`/
    `_binary`/`_utf8mb4` 等 41 个已知字符集仅后随字面量生效）+
    `Value::Introduced`；CAST charset/NCHAR/NATIONAL/BINARY、`BINARY expr`；
    列 charset/binary/collate/`ON UPDATE`/`INVISIBLE`/`VISIBLE`；超 i64
    字面量 `LexLit::BigInt`/`Value::BigInt` 原文无损贯通；`CREATE/DROP
    DATABASE|SCHEMA|USER|PROCEDURE|FUNCTION`（单语句体）、`CREATE TRIGGER`；
    `SQL_CALC_FOUND_ROWS` 等 4 个 SELECT 选项、中置/尾部 `SELECT … INTO`、
    `HAVING` 后置、括号集合运算、`FOR UPDATE/SHARE` 锁子句（非尾集合操作数
    尾部 INTO/ORDER/LIMIT 按 MySQL 1064 拒绝）；`VALUES(col)`、`INSERT …
    VALUES() AS alias`、`@var := expr`、`DEFAULT(col)`、`LIKE … ESCAPE
    <expr>`；`SET [GLOBAL|SESSION] TRANSACTION` 隔离级别/READ ONLY|WRITE；
    关键字函数白名单（HOUR/MINUTE/SECOND/DATE/IF/INTERVAL/ISNULL 等）、
    `ALTER TABLE DISABLE|ENABLE KEYS`、TEMPORARY 表、索引提示、FULLTEXT
    索引、8 个空间类型、`UNION=(…)`、括号 CTAS、派生表列别名 `der(y)`。
    新增 `tests/my_gap41_roundtrip.rs` 18 例 + 更新 8 个既有测试旧拒绝断言；
    `src/lowering/my.rs` 显式 Unsupported 兜底保持 `unified_ir_channels` 绿。
    对齐终态：`my_regress_align` total=4,557，双接受 **4,520**，双拒绝 37
    （generic 37 / exact 0 / mismatch 0），**本仓缺口 0**，硬错位 0；
    `my_oracle_align` total=667，双接受 629，双拒绝 35（generic 35 / exact 0
    / mismatch 0），prepare-valid 3/3，缺口 0，硬错位 0；
    `spec_mysql_alignment` 5,224 行全绿（raw_syntax 72 / prepared 3 /
    generic 72 / mismatch 0）；`my_corpus` checked 630 / gaps 37 不变。
    `parser_gen.rs` 146,558 行 sha256 `5edd11d2…`，`TODO(adapt)` 712→593，
    `yyerror(` 1,101（`unsupported:` 987），`yyaction_*` 1,995，纯拒绝臂
    216→189，bison 0 冲突；`regen.sh --check my` 字节一致；全量门禁 95 测试
    目标全绿（936 通过 / 0 失败 / 17 ignored，8G 上限）。未决：无（regress
    缺口 0/硬错位 0/mismatch 0 达成）。账本 `docs/ACTION-TRANSLATION-MYSQL.md`
    §3.23/§4.41 + `docs/PROGRESS.md`。

- [x] **PP16 SQLite 直连支持与对齐工作流（无 wire / 不走网关）**（2026-12-16）
  - [x] **同级对齐工作流（SQLite 3.50.4 + Turso 参考）**：
    `scripts/sqlite-oracle.sh`（真实 SQLite 3.50.4 CLI；缓存/自动下载
    `sqlite-tools-linux-x64-3500400`）对 `sqlite_compat.txt` 分类 →
    `tests/corpus/sqlite_oracle.json` 2,234 条（ok 613 / exec-error
    1,617 / syntax-error 4）；`tests/sqlite_oracle_align.rs`：双接受 2,230、
    双拒绝 4（消息对齐 exact 4 / generic 0 / mismatch 0）、**本仓缺口 0、
    硬错位 0**。`scripts/sqlite-regress-sample.sh` 从 Turso
    `sqlite/conformance/sqlite-sqltests`（钉死 commit
    `dfaca8d2570aacf935327057311bdd29a33f8789`）9 文件
    `insert update delete distinct create_table create_index cte views
    select/default` 的 setup/test 块抽取 SQL（引号/注释/trigger BEGIN…END
    感知切分）→ `tests/corpus/sqlite_regress_sample.json` 2,397 条（ok 858 /
    exec-error 1,536 / syntax-error 3）；`tests/sqlite_regress_align.rs`：
    双接受 2,394、双拒绝 3（exact 3 / generic 0 / mismatch 0）、**本仓缺口
    0、硬错位 0**。`spec/sqlite-alignment.allium`（allium v3：3 实体/2
    value/3 规则/5 不变式；`allium check`/`analyse` 零诊断）+
    `tests/spec_sqlite_alignment.rs`（名称级+机制标记+4,631 行快照
    invariants：raw_syntax=7 / exact=7 / generic=0 / mismatch=0 全绿）。
  - [x] **直连 parse 库入口/消费方边界**：新增顶层门面 `dendro_parse::sqlite`
    （`src/sqlite.rs`：`parse`/`unparse`/`unparse_batch`/
    `parse_sqlite_to_ssa`/`parse_sqlite_to_ssa_with_meta`，无 wire/无关 gateway
    依赖；`tests/sqlite_direct_api.rs` 4 用例）+ `docs/SQLITE-DIRECT.md` +
    README；扫描工作区确认唯一跨 crate 消费方为 dendro-gate（网关路径，按
    「不走网关」定位不把 SQLite 接入 wire；外部/新消费方直接依赖本库
    `dendro_parse::sqlite`）。SQLite 全套测试（corpus_slt/sqlite_oracle/
    sqlite_lowering/sqlite_fuzz/roundtrip/直连+对齐+spec）全绿；主线合并后
    全量门禁 94 个测试结果（93 套件 + doc-tests）全绿：918 通过 / 0 失败 /
    17 ignored（8G 内存上限纪律）。
  - [x] **生成器：Rust 复刻 lemon 评估 + regen 字节门禁**：
    `docs/ADR-sqlite-lemon-rust.md` 比较——维持上游 C `lemon.c` 仅作 regen
    期生成器（表与上游逐值同构、运行时纯 Rust、无 C/sqlite3 依赖）；Rust
    复刻 lemon（~6k 行 C）列为「regen 环境禁止 C 工具链」时的有条件未来项
    （验收须 `--check slt` 字节一致 + 全量对齐套件）；否决直接换
    lemon-rs/Turso 解析器（会替换已验证 sltAST 路径）。落地
    `regen -- sqlite --check`（内存生成并与 committed 三表逐字节比较、首个
    差异定位到行）+ `scripts/regen.sh --check slt`；实测三表字节一致
    （187 终端/323 符号/583 状态/409 规则/0 冲突）。

- [x] **PP17 Phase-1 SQL e2e 重构：trivia/提示 + 关系算子 lowering 收口**（2026-12-17）
  - 解析 trivia 侧车（不改既有 AST API）：`src/trivia.rs` 定义
    `Comment { span, kind, text }` / `CommentKind::{LineDash, LineHash, Block,
    OptimizerHint}`；`dialect::{pg,my,slt}` 的 `parse_with_trivia` 返回
    `(AST, Vec<Comment>)`，原 `parse()` 结果保持逐项相等。
    * PG 嵌套 `/* /* */ */` 记录为一个 block comment；字符串/`$$` 内不误报。
    * MySQL 记录 `#`/`--`/`/* */`，`/*+ ... */` 记录为 `OptimizerHint`
      而不是拒绝；新增公开 `my::lexer::is_keyword_word` 供发射端关键字引号。
    * SQLite slt lexer/parse 记录 block/line dash 注释。
  - IR 结构化与锚定：`src/lowering/trivia.rs` 将注释包装为类型保持的
    `std.comment`（kind/text/placement），MySQL 提示包装为方言通道
    `mysql.optimizer_hint`（带 span）；内部注释按“最小有效 start > 注释 start、
    并列取最大 OpId”锚定到 op，leading/trailing 以根包装保序；无原始 SQL
    字符串回放。`src/lowering/{pg,my,sqlite,channel}.rs` 迁移关系算子
    （`std.field/arith/compare/logic/concat/not/neg/pos/bool_literal`、region
    CTE、`std.setop.kind`、cast/aggregate 结构化属性），字面量/一元/注释/
    提示均写入 IR。
  - 测试：`tests/parse_trivia.rs`（5 例：PG/MySQL/SQLite trivia、嵌套注释/
    字符串边界、MySQL hint）、`tests/unified_ir_channels.rs`、各 lowering
    套件；全量 `cargo test --offline --no-fail-fast` 零失败（8G 上限纪律）。
  - e2e 支撑（消费端在 dendro-gate）：SQL→IR₁→SQL′→IR₂ 忽略 span 逐项比较；
    PG/MySQL/SQLite/SLT(Duck smoke) 9 份语料报告 `silent_loss=0`。
  - 遗留显式边界（绝不静默丢信息）：支持范围仍是核心 SELECT 子集
    （SQLite 另含 GROUP/HAVING/聚合/CASE/CAST/集合运算/CTE；MySQL 另含
    ON DUPLICATE KEY UPDATE）；DDL、除 MySQL upsert 外 DML、子查询/窗口/
    锁定等未覆盖构造统一返回带 span 的 `Unsupported`/0A000；DuckDB 专有语法
    在 SLT 侧为 parser boundary/显式 Unsupported。

- [x] **PP18 SLT(Duck) DuckDB parse-tree bridge 与统一 IR lowering**（2026-12-17）
  - 依赖：`dendro-peg@27dbd1b` 暴露 `parse_sql_tree`/`parse_sql_tree_sqlite`
    （`ParseTree { normalized_sql, tokens, nodes, root }`；不改 vendor grammar）；
    `dendro-ir` pin `@684b653`（新增 `duckdb.*` 14 ops / `Dialect::Duckdb`）。
  - 交付：
    * `src/dialect/duckdb/mod.rs`：DuckDB/SQLite 双 profile parse tree 入口、
      注释/trivia 扫描（line/block/nested/hint/`/*+`；跳过字符串/引号标识符/
      dollar-quote）、`is_keyword_word`。
    * `src/lowering/duckdb.rs`：`parse_duckdb_to_ssa`（SQLite 兼容 SQL 仍走语义
      SQLite lowering 保留 `std.*`；DuckDB 语法走 parse tree bridge）：
      grammar rule → `duckdb.rule`、token 词素 → `duckdb.token`、DuckDB 扩展
      识别为 `duckdb.option` feature、注释 → `duckdb.trivia`（token 序号锚定，
      `before_token`）；无整句 raw SQL 回放；SQLite profile fallback；错误带
      offset/显式 parse error。
  - 测试：`tests/duckdb_lowering.rs` 7 例（标准通道保持、DuckDB 扩展 feature、
    注释 trivia、scanner 边界、keyword helper、非法/不支持负例）+
    duckdb_feature_smoke 156/156 lower+verify；全量 parse 套件零失败。
  - 遗留显式边界：`slt_oracle` 47 条 parse_error 为截断快照（~11）或
    `BRANCH/DECLARE/GRANT/REVOKE/FOR SYSTEM_TIME/WITH MATERIALIZED` 等不在
    vendor DuckDB v2.0.1/SQLite 语法的 dendro 扩展；未静默。

- [x] **PP19 Stage-1 全量语料 e2e 还原 + 编码风格 IR + 策略 enum**（2026-12-17）
  - `std.encoding_style`（dendro-ir `74c9b66`）结构化 chunk 保存全部字节，
    禁止 raw_sql；`std.syntax_node`/`std.syntax_token` 结构化 fallback 语法树；
    `dendro_ir::encoding::strip_encoding_style` + `compact_live` 单步移除。
  - `src/encoding.rs`：方言感知 chunk scanner（空白/行块嵌套注释/hint/word/
    number/string/prefixed string/quoted/dollar-quote/operator/punct/@变量），
    chunk 拼接与源字节相等；确定性 fallback 语法树（括号嵌套 + comment token）。
  - `src/restore.rs`：`E2eStrategy::{Byte2Byte,Structural,Result}`、
    `parse_ir`、`ParsedIr::{emit_exact,emit_canonical,strip_encoding_style}`；
    Semantic 不可用的 parser-accepted 行落 fallback（不再 explicit unsupported）。
  - `src/emit_ir.rs` 从 gate 迁入 parse：`emit_sql_exact`（style chunks）、
    `render_syntax_tree`（canonical structural）、std/sqlite/duckdb 语义 emit；
    `src/duckdb.rs`/`src/sqlite.rs` 增直连 `emit_sql`；parse tree API 使用
    `DialectProfile` enum（`dendro-peg@549d667`）。
  - 全量 byte2byte 门禁（`examples/e2e_corpora.rs` + `scripts/e2e_corpora.sh`）：
    9 份语料 14,631 行，parser-accepted 行全部 supported，
    `explicit_unsupported=0`、`silent_loss=0`（structural 策略同语料复跑也全 0）（PG 1756/2461、MySQL 632/4520、
    SQLite 2230/2394、SLT(Duck) 227/156/45；parse_error 分别为 29/55/35/37/
    4/3/47/0/0）。
  - 目标 oracle 语料/脚本/报告迁入 parse（DuckDB 16/16 + SQLite 5/5）；
    `spec/parse-e2e.allium` + `tests/spec_e2e_restore.rs` 通过 allium check/analyse；
    `tests/restore_strategies.rs`、`tests/e2e_reports.rs`、`tests/oracle_reports.rs`。
  - 遗留：`Result` 策略为结果等价 scaffold（当前主口径 byte2byte）；parse_error
    行均为显式语法/快照截断/非 vendor 管理语法。

- [x] **PP20 Phase 2 结构对齐（structural alignment）**（2026-12-17）
  - API：`restore::structural_align(sql, source, target)` + `StructuralAlignment`
    （`ir_a == ir_b` 忽略 span、两侧 style-free、target SQL 非 raw replay）；
    `ParsedIr::emit_canonical_in(target)` 支持显式目标方言 canonical 发射。
  - 全量 structural 9 语料报告提交 `reports/e2e/structural/*.json`：
    14,631 行、parser-accepted supported=total-parse_error、
    `explicit_unsupported=0`、`silent_loss=0`、`emitted=supported`；
    `tests/e2e_reports.rs` 同时校验 byte2byte 与 structural 报告。
  - 跨目标方言标准子集：`tests/structural_alignment.rs` 覆盖 PG/MySQL/SQLite/
    DuckDB 任意 source→target 的 `std.*` SELECT 结构对齐；无法结构还原的
    方言特有构造显式 mismatch 错误。
  - Allium：`spec/parse-e2e.allium` 与 dendro-ir `spec/e2e-restore.allium`
    增加 StructuralAlignment 规则（`ir_equal=true`、`style_free=true`、
    target_sql 非空），check/analyse 零诊断。
  - Phase 3 暂缓：egg/结果等价需要数据库统计信息引入/版本机制；当前只有
    catalog-side `TableStats`/`stats_version` 类型，尚无目标库 stats 注入
    parse/IR 重写链路的通道；不引入 egg 依赖，`Result` 保持 style-free
    canonical scaffold。
