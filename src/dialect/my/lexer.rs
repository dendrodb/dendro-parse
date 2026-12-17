//! MySQL 词法器（P2 首片）：TiDB `lexer.go` 语义的最小移植。
//!
//! 覆盖范围（与 `docs/ACTION-TRANSLATION-MYSQL.md` 的“词法偏差”一致）：
//! - 标识符：裸标识符（保留输入大小写；MySQL 关键字大小写不敏感）与反引号
//!   标识符（`` ` `` 加倍表示一个反引号）；
//! - 数字：整数（i64）、小数 `decLit`（如 `1.5` / `.5`）、浮点 `floatLit`
//!   （带指数，如 `1e3` / `1.5e-2`）；十六进制/位字面量显式 Unsupported；
//! - 字符串：单引号/双引号（MySQL 默认 sql_mode 下双引号 = 字符串），支持
//!   反斜杠转义与同引号加倍；相邻字符串字面量由语法层 `StringLiteral`
//!   规则拼接；
//! - 关键字：`SELECT`/`FROM`/`WHERE`/`AS`/`TRUE`/`FALSE`/`NULL`（首片所需）、
//!   `AND`/`OR`/`NOT`/`DISTINCT`/`IS`/`LIKE`/`IN`/`BETWEEN`/`ESCAPE`（WHERE
//!   表达式片）、`ALL`/`ORDER`/`BY`/`ASC`/`DESC`/`LIMIT`/`OFFSET`（SELECT
//!   选项 + ORDER BY/LIMIT 片）、`JOIN`/`INNER`/`LEFT`/`RIGHT`/`CROSS`/`OUTER`/
//!   `ON`（JOIN 片）、`NATURAL`/`USING`/`STRAIGHT_JOIN`/`FULL`（JOIN 扩展片；
//!   `FULL` 非保留字；片 38 起由语法自然按裸表别名路径解析）、仅用于语法边界的
//!   `LATERAL`、`GROUP`/`HAVING`/`WITH`/`ROLLUP`/`OVER`（GROUP BY/
//!   HAVING 片；`OVER` 仅用于显式拒绝窗口）、`UNION`/`INTERSECT`/`EXCEPT` 与
//!   `TABLE`/`VALUES`/`ROW`（集合运算片；后三者使 `TABLE`/`VALUES` 语句的
//!   显式拒绝臂可达）、查询组合片 `RECURSIVE`（CTE 修饰，保留字）、
//!   `ANY`/`SOME`（非保留字 token，子查询量词；`ALL`/`EXISTS` 已在前述表中）、
//!   `INSERT`/`INTO`/`UPDATE`/`SET`/`DELETE`/`REPLACE`/
//!   `DUPLICATE`/`KEY` 与 `IGNORE`（DML 扩展片：INSERT/UPDATE 的 IGNORE 已
//!   支持；DELETE IGNORE 仍显式拒绝），以及仅用于显式拒绝的 `QUICK`/
//!   `LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED`/`DEFAULT`/`PARTITION`（DML 片；
//!   `VALUE` 与 `VALUES` 同表），算术/一元/普通函数片 `CASE`/`WHEN`/`THEN`/`ELSE`/`END`
//!   （CASE 表达式）、`COALESCE`（关键字函数名，窗口片起与 `LEFT`/`RIGHT`
//!   一起直译；其余关键字函数仍由 `FunctionCallKeyword` 的 Empty 防御拒绝）、
//!   `CAST`（保留字，恒产出 `builtinCast`）、CASE/CAST 片
//!   `CONVERT`/`CHAR`/`SIGNED`/`UNSIGNED`/`DATE`/`DATETIME`/`TIME`/
//!   `TIMESTAMP`（`CastType` 关键字族；`DATE`/`TIME`/`TIMESTAMP` 同时是
//!   类型化字面量首 token）与仅用于显式拒绝的 `ARRAY`（`CAST … ARRAY`）、
//!   `FILTER`（仅在 `)` 之后且紧跟 `(` 时产出：聚合 FILTER 直译，普通函数
//!   FILTER 显式拒绝），与聚合函数 `COUNT`/`SUM`/`MIN`/`MAX`/`AVG`
//!   （`COUNT`/`SUM`/`MIN`/`MAX` 仅在紧跟 `(` 时映射到上游 `builtin*`
//!   token；`AVG` 与其余位置分别落到非保留字 token；聚合/JOIN 剩余片起
//!   `BIT_AND`/`BIT_OR`/`BIT_XOR`/`STDDEV_POP`/`STDDEV_SAMP`/`VAR_POP`/
//!   `VAR_SAMP` 亦仅在紧跟 `(` 时映射到 `builtin*`，非 `(` 位置仍是
//!   标识符——上游同款），以及 `DUAL`（避免
//!   `FROM DUAL` 被静默当作表名）、窗口/关键字函数片 `WINDOW`/`ROWS`/
//!   `RANGE`/`GROUPS`/`UNBOUNDED`/`PRECEDING`/`FOLLOWING`/`CURRENT`/
//!   `UNKNOWN`/`ROW_NUMBER`/`RANK`/`DENSE_RANK`/`CUME_DIST`/`PERCENT_RANK`/
//!   `NTILE`/`LEAD`/`LAG`/`FIRST_VALUE`/`LAST_VALUE`/`NTH_VALUE`/`RESPECT`/
//!   `NULLS`/`FIRST`/`LAST`/`MOD`；
//!   DDL 剩余片新增视图修饰 `ALGORITHM`/`MERGE`/`TEMPTABLE`/`UNDEFINED`/
//!   `DEFINER`/`INVOKER`/`SECURITY`/`SQL`、`SET` 作用域 `GLOBAL`/`LOCAL`/
//!   `SESSION`、ALTER 族 `MODIFY`/`CHANGE`/`RENAME` 与 `TEMPORARY`
//!   （ALGORITHM 族在上游是 UnReservedKeyword，经 `Identifier` 仍可裸写作
//!   标识符，词法器携带原文载荷）；
//!   其余单词一律按标识符；
//! - 变量/参数（DDL 剩余片）：`?` 参数标记（`paramMarker` token）、
//!   `@var`（`singleAtIdentifier`，载荷含 `@`）与 `@@[global.|session.|local.]var`
//!   （`doubleAtIdentifier`，点链整词一个 token——语法动作剥离前缀并 Lower）；
//!   引号包裹的变量名显式 Unsupported；
//! - optimizer hint `/*+ … */`：无 hint 词法通道/AST 节点，静默跳过会丢
//!   语义——词法层显式 [`ParseError::Unsupported`]（带整个注释的 span；
//!   `/*! … */` 可执行注释仍按普通注释跳过，见 docs §7）；
//! - 标点/运算符：`,` `.` `*` `;` `(` `)` `<` `>` 以 ASCII 码直接返回（语法里的
//! - 标点/运算符：`,` `.` `*` `;` `(` `)` `<` `>` 以 ASCII 码直接返回（语法里的
//!   单字符 token）；算术/一元片新增 `+ - / % ! ~`（同样 ASCII）；算术补全片
//!   新增 `| & ^`（ASCII）与 `<<`/`>>`（具名 `lsh`/`rsh`）、`||`（默认
//!   sql_mode 下为逻辑或，恒产出 `pipesAsOr`，`pipes` 永不产出）与 `&&`
//!   （`andand`，与 `AND` 同值）；`=` `!=` `<>` `<=` `>=` `<=>` 返回具名
//!   token（`eq`/`neq`/`neqSynonym`/`le`/`ge`/`nulleq`）；`=>` 与实参位置的
//!   `VARIADIC` 自片 38 起按普通标识符放行（MySQL UDF 实参别名路径）；
//! - 注释：`-- `（后随空白）、`#` 行注释、`/* … */` 块注释（不做
//!   `/*! … */` 可执行注释语义，按普通注释跳过）；
//! - 输入结束返回 [`YYEOF_`](super::parser_gen::YYEOF_)。
//!
//! TiDB 专有语句的**首关键字**（ADMIN/SPLIT/PLACEMENT/FLASHBACK/CALIBRATE/
//! TRACE/RECOMMEND/TIFLASH）在语句起始位置被识别为显式
//! [`ParseError::Unsupported`]（TiDB 方言边界，MySQL 不做这些语法）；
//! 其余位置同名单词仍是普通标识符（如 `SELECT admin`）。
//!
//! 词法错误通过 `err` 字段 + [`LEX_ILLEGAL`] 占位 token 传递，由接胶层转成
//! 带字节区间的 [`ParseError`]；绝不静默跳过。

use super::parser_gen::{
    add_, all_, alter_, always_, and_, array_, as_, asc_, autoIncrement_, avg_, between_,
    bigIntType_, boolType_, booleanType_, btree_, builtinCast_, builtinCount_,
    builtinGroupConcat_, builtinMax_, builtinMin_, builtinSum_, by_, caseKwd_, charType_,
    character_, charsetKwd_, check_, coalesce_, collate_, column_, comment_, constraint_,
    convert_, create_, cross_, dateType_, datetimeType_, decLit_, decimalType_, defaultKwd_,
    delayed_, deleteKwd_, desc_, distinct_, drop_, dual_, duplicate_, elseKwd_, end_, engine_, eq_,
    escape_, except_, exists_, falseKwd_, filterKwd_, floatLit_, foreign_, from_, full_,
    ge_, hexLit_,
    generated_, group_, hash_, having_, highPriority_, identifier_, ifKwd_, ignore_, in_, index_,
    inner_, insert_, intLit_, intType_, integerType_, intersect_, into_, is_, join_, key_, lateral_,
    le_, left_, like_, limit_, lowPriority_, max_, min_, natural_, national_, ncharType_,
    neqSynonym_, neq_, not_, null_,
    nulleq_, offset_, on_, or_, order_, outer_, over_, partition_, primary_, quick_, references_,
    replace_, right_, rollup_, row_, selectKwd_, set_, signed_, straightJoin_, stringLit_, sum_,
    tableKwd_, textType_, then_, timeType_, timestampType_, trueKwd_, union_, unique_, unsigned_,
    update_, using_, value_, values_, varcharType_, view_, when_, where_, with_, any_, recursive_,
    some_,
    window_, rows_, rangeKwd_, groups_, unbounded_, preceding_, following_, current_, unknown_,
    rowNumber_, rank_, denseRank_, cumeDist_, percentRank_, ntile_, lead_, lag_, firstValue_,
    lastValue_, nthValue_, respect_, nulls_, first_, last_, mod_, separator_,
    // DDL 类型片：整数/字符串/浮点/二进制族类型名、类型修饰与 CHECK 的
    // `ENFORCED`，以及显式拒绝用的异种类型名（ENUM/SET/JSON/BIT/YEAR/VECTOR）。
    tinyIntType_, smallIntType_, mediumIntType_, middleIntType_, int1Type_, int2Type_,
    int3Type_, int4Type_, int8Type_, numericType_, fixed_, floatType_, realType_, precisionType_,
    doubleType_, float4Type_, float8Type_, binaryType_, varbinaryType_, tinyblobType_, blobType_,
    mediumblobType_, longblobType_, tinytextType_, mediumtextType_, longtextType_, zerofill_,
    enforced_, enum_, jsonType_, bitType_, yearType_, vectorType_,
    // 算术补全片：`&&`、`||`（默认 sql_mode 下是 `pipesAsOr`，见 `b'|'` 臂）、
    // `DIV`、`INTERVAL` 与时间单位族。
    andand_, pipesAsOr_, div_, interval_, lsh_, rsh_, second_, minute_, hour_, day_, week_,
    month_, quarter_, microsecond_, secondMicrosecond_, minuteMicrosecond_,
    minuteSecond_, hourMicrosecond_, hourSecond_, hourMinute_,
    dayMicrosecond_, daySecond_, dayMinute_, dayHour_, yearMonth_,
    sqlTsiSecond_, sqlTsiMinute_, sqlTsiHour_, sqlTsiDay_, sqlTsiWeek_,
    sqlTsiMonth_, sqlTsiQuarter_, sqlTsiYear_,
    // DATE_ADD/DATE_SUB/ADDDATE/SUBDATE 是 NotKeywordToken（日期函数专有名
    // 形态不译）；`DATE_ADD`/`DATE_SUB` 紧跟 `(` 时是 `builtinDateAdd`/
    // `builtinDateSub`（上游 scanner 同款），落进 `FunctionCallNonKeyword`
    // → `function call (keyword)` 显式拒绝，不静默当普通函数（上游会补
    // TimeUnit 第三实参）。
    dateAdd_, dateSub_, addDate_, subDate_, builtinDateAdd_, builtinDateSub_,
    // 聚合/JOIN 剩余片：位聚合与方差族聚合的 `builtin*` token（紧跟 `(` 时）。
    builtinBitAnd_, builtinBitOr_, builtinBitXor_,
    builtinStddevPop_, builtinStddevSamp_, builtinVarPop_, builtinVarSamp_,
    // DDL 剩余片：`?` 参数标记、`@`/`@@` 变量 token 与视图修饰 /
    // `SET [GLOBAL|SESSION]` / ALTER 族关键字。
    paramMarker_, singleAtIdentifier_, doubleAtIdentifier_,
    algorithm_, merge_, temptable_, undefined_, definer_, invoker_, security_, cascaded_, long_, option_,
    sql_, global_, local_, session_, modify_, change_, rename_, temporary_,
    names_, to_, after_, assignmentEq_,
    // 第十九片（DDL 余项）：外键 `MATCH/RESTRICT/CASCADE/PARTIAL/SIMPLE` 与
    // `NO ACTION`、分区族 `MAXVALUE/LESS/THAN/PARTITIONS/SUBPARTITION/
    // LINEAR/LIST`、管理族 `TRUNCATE/REBUILD/OPTIMIZE/REPAIR/EXCHANGE/
    // WITHOUT VALIDATION/NO_WRITE_TO_BINLOG`、表选项族 `MAX_ROWS/MIN_ROWS/
    // KEY_BLOCK_SIZE/AVG_ROW_LENGTH/ROW_FORMAT/DYNAMIC/FIXED/COMPRESSED/
    // REDUNDANT/COMPACT/FORCE`。均为 TiDB UnReservedKeyword 或 MySQL 保留字
    //（词法化后裸写作标识符需反引号——见 docs §7 词法偏差）。
    match_, restrict_, cascade_, partial_, simple_, no_, action_,
    maxValue_, less_, than_, partitions_, subpartition_, linear_, list_,
    truncate_, rebuild_, optimize_, repair_, exchange_, validation_, without_,
    noWriteToBinLog_,
    maxRows_, minRows_, keyBlockSize_, avgRowLength_, rowFormat_, dynamic_,
    compressed_, redundant_, compact_, force_, virtual_, stored_, columns_,
    // 片 39（诊断/元语句族）：`SHOW`/`EXPLAIN`/`DESCRIBE`/`DESC` 与 ShowStmt
    // 规则族目标/修饰关键字。
    show_, explain_, describe_, analyze_, format_, connection_, database_, databases_,
    grants_, forKwd_, privileges_, collation_, engines_, tables_, open_, status_,
    indexes_, keys_, fields_, warnings_, identSQLErrors_, variables_, triggers_,
    procedure_, function_, events_, plugins_, profiles_, profile_, cpu_, memory_,
    block_, io_, context_, switchesSym_, pageSym_, faultsSym_, ipc_, swaps_, source_,
    replica_, log_, user_, currentUser_, extended_, processlist_, query_,
    against_, language_, expansion_, mode_,
    // 片 40：utility / 管理 / 事务语句族关键字 token（含 MySQL 26.10 扩展
    // WORK/RELAY/CHANNEL/EXPORT/OPTIMIZER_COSTS/USER_RESOURCES/FAST/CHANGED/UPGRADE）。
    prepare_, execute_, deallocate_, flush_, use_, call_, do_, load_, grant_, lock_, unlock_,
    start_, rollback_, begin_, commit_, savepoint_, release_, work_, chain_, read_, write_,
    only_, consistent_, snapshot_, causal_, consistency_, pessimistic_, optimistic_,
    transaction_, hosts_, logs_, relay_, export_, channel_, optimizerCosts_, userResources_,
    tidb_, clientErrorsSummary_, histogram_, buckets_, topn_, cmSketch_, depth_, width_, samples_, sampleRate_, predicate_,
    incremental_, usage_, reload_, file_, super_, process_, shutdown_, event_, trigger_,
    proxy_, replication_, slave_, client_, config_, routine_, role_, identified_, password_,
    require_, none_, ssl_, x509_, issuer_, subject_, cipher_, san_, tokenIssuer_,
    maxQueriesPerHour_, maxUpdatesPerHour_, maxConnectionsPerHour_, maxUserConnections_,
    tablespace_, data_, infile_, lines_, terminated_, enclosed_, escaped_, starting_, defined_,
    optionally_, optionallyEnclosedBy_, fast_, changed_, upgrade_, medium_, errorKwd_, general_,
    slow_,
    // 片 41：字符集 introducer / SELECT 选项 / 表索引提示 / 临时表 / 全文本 /
    // 列可见性 / 锁子句 / ANALYZE TABLE / DDL 扩展。
    underscoreCS_, sqlCalcFoundRows_, sqlSmallResult_, sqlBigResult_, sqlBufferResult_,
    outfile_, fulltext_, enable_, disable_, invisible_, visible_, share_, nowait_, skip_, locked_,
    point_, geometryType_, linestringType_, polygonType_, multipointType_, multilinestringType_,
    multipolygonType_, geometrycollectionType_, returnKwd_, returnsKwd_, beforeKwd_, eachKwd_,
    dumpfile_, currentTs_, currentDate_, currentTime_, currentRole_, localTime_, localTs_,
    committed_, isolation_, level_, repeatable_, serializable_, uncommitted_, wait_,
};
use crate::error::ParseError;
use crate::span::Span;
use std::collections::HashMap;
use std::sync::OnceLock;

/// 词法非法标记（`err` 字段挂起时占位）。
pub const LEX_ILLEGAL: i32 = -3;

/// `%token <item>` 数字/二进制字面量载荷（接胶层写入 `YySymType.item`）。
#[derive(Debug, Clone, PartialEq)]
pub enum LexLit {
    /// `intLit`：i64 值。
    Int(i64),
    /// `intLit`：超出 i64 的十进制整数字面量（保留原文；片 41）。
    BigInt(String),
    /// `floatLit`：原文（含指数）。
    Float(String),
    /// `decLit`：原文（含小数点）。
    Decimal(String),
    /// `hexLit`（`ast.BinaryLiteral`）：规范化十六进制数字串（大写、无
    /// `0x` 前缀、去掉 `_`）。`0x1f` 与 `X'1f'` 同值。
    Hex(String),
}

/// 词法产物：符号号（generated parser 的外部 token 码或 ASCII）+ 区间 + 载荷。
#[derive(Debug, Clone, PartialEq)]
pub struct MyToken {
    /// 外部 token 码（`parser_gen` 的 `pub const`，或单字符 ASCII）。
    pub sym: i32,
    /// 起始字节偏移。
    pub start: usize,
    /// 结束字节偏移（半开区间）。
    pub end: usize,
    /// `%token <ident>` 载荷：标识符/关键字原文（保留大小写）或已解转义
    /// 的字符串。关键字也带原文，供非保留字规则（`UnReservedKeyword`）把
    /// 其当标识符使用。
    pub sval: Option<String>,
    /// `%token <item>` 载荷：数字字面量。
    pub lit: Option<LexLit>,
}

impl MyToken {
    pub fn span(&self, src: &str) -> Span {
        Span::from_offsets(src, self.start, self.end)
    }
}

/// 关键字表：MySQL 关键字大小写不敏感；值 = `parser_gen` 的 token 码。
/// Public keyword check used by IR→SQL emission to quote keyword identifiers.
pub fn is_keyword_word(word: &str) -> bool {
    keyword_sym(word.as_bytes()).is_some()
}

fn keyword_sym(word: &[u8]) -> Option<i32> {
    static KW: OnceLock<HashMap<&'static str, i32>> = OnceLock::new();
    let map = KW.get_or_init(|| {
        HashMap::from([
            ("SELECT", selectKwd_),
            ("FROM", from_),
            ("WHERE", where_),
            ("AS", as_),
            ("TRUE", trueKwd_),
            ("FALSE", falseKwd_),
            ("NULL", null_),
            ("DUAL", dual_),
            // WHERE 表达式片：布尔逻辑与谓词关键字（MySQL 保留字；`ESCAPE`
            // 上游是非保留字，本片按关键字处理，裸写作列名须反引号，见 docs
            // §7）。
            ("AND", and_),
            ("OR", or_),
            ("NOT", not_),
            ("DISTINCT", distinct_),
            ("IS", is_),
            ("LIKE", like_),
            ("IN", in_),
            ("BETWEEN", between_),
            ("ESCAPE", escape_),
            // ORDER/LIMIT 片：SELECT 选项与排序/分页关键字（MySQL 保留字；
            // `OFFSET` 在 MySQL 非保留字，本片按关键字处理，裸写作列名需
            // 反引号，见 docs §7）。
            ("ALL", all_),
            ("ORDER", order_),
            ("BY", by_),
            ("ASC", asc_),
            ("DESC", desc_),
            ("LIMIT", limit_),
            ("OFFSET", offset_),
            // JOIN 片：JOIN 方向/连接关键字（MySQL 保留字）。`FULL` 在 TiDB
            // 是非保留字（仍经 `UnReservedKeyword` 作标识符），这里词法化为
            // token 只为把 `FULL JOIN` 显式拒绝；`LATERAL` 在 MySQL 8 是保留
            // 字，在 TiDB v8.5 语法中不存在（本片新增 token 仅用于显式拒绝）。
            ("JOIN", join_),
            ("INNER", inner_),
            ("LEFT", left_),
            ("RIGHT", right_),
            ("CROSS", cross_),
            ("OUTER", outer_),
            ("ON", on_),
            ("NATURAL", natural_),
            ("USING", using_),
            ("STRAIGHT_JOIN", straightJoin_),
            ("FULL", full_),
            ("LATERAL", lateral_),
            // 片 38：`CREATE VIEW … WITH CASCADED CHECK OPTION`（CASCADED 在
            // 上游 UnReservedKeyword，词法化为 token 供 ViewCheckOption 到达；
            // 裸写作列名仍经 UnReservedKeyword 可用）。
            ("CASCADED", cascaded_),
            // 片 38：`WITH [CASCADED|LOCAL] CHECK OPTION` 的 OPTION token（保留字）。
            ("OPTION", option_),
            // GROUP/HAVING 片：`GROUP`/`HAVING`/`WITH` 是 MySQL 保留字；
            // `ROLLUP` 在 TiDB 是非保留字（经 `UnReservedKeyword` 仍可作
            // 标识符），这里词法化以支持 `GROUP BY … WITH ROLLUP`。
            ("GROUP", group_),
            ("HAVING", having_),
            ("WITH", with_),
            // 查询组合片：`RECURSIVE` 是 MySQL 8 保留字（CTE 修饰）；
            // `ANY`/`SOME` 在 TiDB 是非保留字 token（经 `UnReservedKeyword`
            // 仍可裸写作标识符），词法化以支持 `op ANY|SOME (subquery)`。
            ("RECURSIVE", recursive_),
            ("ANY", any_),
            ("SOME", some_),
            ("ROLLUP", rollup_),
            // `OVER` 是 MySQL 保留字；词法化后窗口子句才能到达
            // `OptWindowingClause` 的显式拒绝臂（否则先报语法错误）。
            ("OVER", over_),
            // 窗口/关键字函数片：命名窗口 `WINDOW`、帧单位/边界与具名窗口
            // 函数。`ROWS`/`RANGE`/`GROUPS`/`WINDOW` 与具名窗口函数在 TiDB
            // 是保留字；`UNBOUNDED`/`PRECEDING`/`FOLLOWING`/`CURRENT`/
            // `UNKNOWN`/`RESPECT`/`NULLS`/`FIRST`/`LAST` 是非保留字，经
            // `UnReservedKeyword` 仍可裸写作标识符。
            ("WINDOW", window_),
            ("ROWS", rows_),
            ("RANGE", rangeKwd_),
            ("GROUPS", groups_),
            ("UNBOUNDED", unbounded_),
            ("PRECEDING", preceding_),
            ("FOLLOWING", following_),
            ("CURRENT", current_),
            ("UNKNOWN", unknown_),
            ("ROW_NUMBER", rowNumber_),
            ("RANK", rank_),
            ("DENSE_RANK", denseRank_),
            ("CUME_DIST", cumeDist_),
            ("PERCENT_RANK", percentRank_),
            ("NTILE", ntile_),
            ("LEAD", lead_),
            ("LAG", lag_),
            ("FIRST_VALUE", firstValue_),
            ("LAST_VALUE", lastValue_),
            ("NTH_VALUE", nthValue_),
            ("RESPECT", respect_),
            ("NULLS", nulls_),
            ("FIRST", first_),
            ("LAST", last_),
            // `MOD(a, b)` 关键字函数（MySQL 保留字；上游 token `mod`）。
            ("MOD", mod_),
            // `GROUP_CONCAT(… SEPARATOR '…')`。`SEPARATOR` 是 MySQL 保留字
            // （上游 token `separator`），词法化后 `OptGConcatSeparator` 的
            // 非空臂才能到达；裸 `separator` 列名需反引号。
            ("SEPARATOR", separator_),
            // 聚合片：`AVG`/`SUM`/`MIN`/`MAX` 本身是上游非保留字 token；
            // `COUNT` 没有同名关键字 token（只在紧跟 `(` 时由 scanner 映射到
            // `builtinCount`）。见 `ident_or_keyword` 的相邻 `(` 判定。
            ("AVG", avg_),
            ("SUM", sum_),
            ("MIN", min_),
            ("MAX", max_),
            // 集合运算片：`UNION`/`INTERSECT`/`EXCEPT` 是 MySQL 保留字（不在
            // 上游 `UnReservedKeyword`/`NotKeywordToken`/`TiDBKeyword` 中），
            // 裸写作列名是语法错误。`TABLE`/`VALUES` 同为保留字：词法化后
            // `SelectStmt: "TABLE" …` / `"VALUES" …` 的显式拒绝臂才可达，
            // 集合运算的 `UNION TABLE t` / `UNION VALUES …` 也才能响亮拒绝。
            ("UNION", union_),
            ("INTERSECT", intersect_),
            ("EXCEPT", except_),
            ("TABLE", tableKwd_),
            ("VALUES", values_),
            // `ROW` 是 MySQL 8 保留字；词法化后 `VALUES ROW(…)` 才能走完
            // `ValuesStmtList` 并命中 `SelectStmt: "VALUES" …` 的显式拒绝臂。
            ("ROW", row_),
            // DML 片：`INSERT/INTO/UPDATE/SET/DELETE/REPLACE/DUPLICATE/KEY`
            // 是 MySQL 保留字（`KEY` 保留、`DUPLICATE` 非保留）；`IGNORE`/
            // `QUICK`/`VALUE`/`OFFSET` 是非保留字（经 `UnReservedKeyword`
            // 仍可裸写作标识符）。`LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED`
            // 仅用于把语句优先级显式拒绝。`DEFAULT` 是保留字：词法化后
            // `VALUES (DEFAULT)` 命中 `ExprOrDefault: "DEFAULT"` 的拒绝臂，
            // 不会静默当成列引用。
            ("INSERT", insert_),
            ("INTO", into_),
            ("UPDATE", update_),
            ("SET", set_),
            ("DELETE", deleteKwd_),
            ("REPLACE", replace_),
            ("DUPLICATE", duplicate_),
            ("KEY", key_),
            ("IGNORE", ignore_),
            ("QUICK", quick_),
            ("LOW_PRIORITY", lowPriority_),
            ("HIGH_PRIORITY", highPriority_),
            ("DELAYED", delayed_),
            ("VALUE", value_),
            ("DEFAULT", defaultKwd_),
            // `PARTITION` 是 MySQL 保留字（上游 token `partition`）；词法化后
            // `INSERT/DELETE … PARTITION (…)` 的分区选择才能命中
            // `PartitionNameListOpt` 的显式拒绝臂（此前只能得到语法错误）。
            ("PARTITION", partition_),
            // 算术/一元/普通函数片：`CASE … WHEN … THEN … ELSE … END` 是保留字，
            // 词法化后 `SimpleExpr: "CASE" …` 的显式拒绝臂才可达；`COALESCE`
            // 是上游非保留字 token（`coalesce`），词法化后 `COALESCE(…)` 走
            // FunctionCallKeyword 的显式拒绝（不静默当普通函数）。
            ("CASE", caseKwd_),
            ("WHEN", when_),
            ("THEN", then_),
            ("ELSE", elseKwd_),
            ("END", end_),
            ("COALESCE", coalesce_),
            // CASE/CAST 片：CastType 关键字族与 CONVERT。`CHAR`/`CONVERT`/
            // `UNSIGNED` 是 MySQL 保留字；`SIGNED`/`DATE`/`DATETIME`/`TIME`/
            // `TIMESTAMP` 在 TiDB 是非保留字，经 `UnReservedKeyword` 仍可裸写
            // 作标识符（`DATE`/`TIME`/`TIMESTAMP` 同时是类型化字面量的首
            // token，靠 `%prec lowerThanStringLitToken` 裁决）。
            ("CONVERT", convert_),
            ("CHAR", charType_),
            // 片 37 MySQL 对齐：`NCHAR[(n)]` / `NATIONAL CHAR[(ACTER)]` 是
            // MySQL 26.10 接受的 CAST/CONVERT 目标类型（NChar 产生式需
            // 词法化为 UnReservedKeyword token；裸写仍经 UnReservedKeyword
            // 作标识符）。
            ("NCHAR", ncharType_),
            ("NATIONAL", national_),
            ("SIGNED", signed_),
            ("UNSIGNED", unsigned_),
            ("DATE", dateType_),
            ("DATETIME", datetimeType_),
            ("TIME", timeType_),
            ("TIMESTAMP", timestampType_),
            // `ARRAY` 是 MySQL 8 保留字（TiDB `array` token）；词法化后
            // `CAST(expr AS type ARRAY)` 才能命中 `ArrayKwdOpt` 的显式拒绝臂
            // （否则先报 ARRAY 语法错误）。裸 `array` 列名需反引号。
            ("ARRAY", array_),
            // DDL 片：`CREATE TABLE/INDEX`、`DROP TABLE/VIEW`、`ALTER TABLE`、
            // 类型关键字与列/表约束关键字。MySQL 保留字（`ALTER/ADD/COLUMN/
            // CREATE/TABLE/INDEX/DROP/VIEW/INT/INTEGER/BIGINT/VARCHAR/TEXT/
            // BOOLEAN/BOOL/DECIMAL/PRIMARY/UNIQUE/CHECK/FOREIGN/REFERENCES/
            // GENERATED/ALWAYS/CONSTRAINT/CHARACTER/CHARSET/COLLATE/COMMENT/
            // AUTO_INCREMENT`）词法化后裸写作标识符需反引号；`ENGINE` 在
            // MySQL 是非保留字，本片按关键字处理（经 `UnReservedKeyword`
            // 仍可作标识符，canonical unparse 会反引号化）。
            ("CREATE", create_),
            ("DROP", drop_),
            ("ALTER", alter_),
            ("ADD", add_),
            ("IF", ifKwd_),
            ("EXISTS", exists_),
            ("COLUMN", column_),
            ("INDEX", index_),
            ("VIEW", view_),
            ("PRIMARY", primary_),
            ("UNIQUE", unique_),
            ("ENGINE", engine_),
            ("INT", intType_),
            ("INTEGER", integerType_),
            ("BIGINT", bigIntType_),
            ("VARCHAR", varcharType_),
            ("TEXT", textType_),
            ("BOOL", boolType_),
            ("BOOLEAN", booleanType_),
            ("DECIMAL", decimalType_),
            // DDL 片：仅用于把高级子句显式拒绝（不静默当标识符/表别名）。
            ("CONSTRAINT", constraint_),
            ("FOREIGN", foreign_),
            ("REFERENCES", references_),
            ("CHECK", check_),
            ("GENERATED", generated_),
            ("ALWAYS", always_),
            ("AUTO_INCREMENT", autoIncrement_),
            ("COMMENT", comment_),
            ("CHARACTER", character_),
            ("CHARSET", charsetKwd_),
            ("COLLATE", collate_),
            // 索引类型名：词法化后 `CREATE INDEX … USING BTREE` 才能到达
            // `IndexType` 的显式拒绝臂（否则先报 BTREE 语法错误）。
            ("BTREE", btree_),
            ("HASH", hash_),
            // DDL 类型片：整数/定点/浮点族。保留字（不在 UnReservedKeyword）
            // 词法化后裸写作列名即语法错误，与 MySQL 一致；INT1..INT8 /
            // MIDDLEINT 是 MySQL 同义别名。
            ("TINYINT", tinyIntType_),
            ("SMALLINT", smallIntType_),
            ("MEDIUMINT", mediumIntType_),
            ("MIDDLEINT", middleIntType_),
            ("INT1", int1Type_),
            ("INT2", int2Type_),
            ("INT3", int3Type_),
            ("INT4", int4Type_),
            ("INT8", int8Type_),
            ("NUMERIC", numericType_),
            ("FIXED", fixed_),
            ("FLOAT", floatType_),
            ("REAL", realType_),
            ("PRECISION", precisionType_),
            ("DOUBLE", doubleType_),
            ("FLOAT4", float4Type_),
            ("FLOAT8", float8Type_),
            // DDL 类型片：字符串/二进制族。`BINARY`/`VARBINARY`/BLOB 族
            // 置 `mysql.BinaryFlag`（canonical 用 `binary` 区分 TEXT/BLOB、
            // CHAR/BINARY）；BLOB 系是 MySQL 保留字。
            ("BINARY", binaryType_),
            ("VARBINARY", varbinaryType_),
            ("TINYBLOB", tinyblobType_),
            ("BLOB", blobType_),
            ("MEDIUMBLOB", mediumblobType_),
            ("LONGBLOB", longblobType_),
            ("TINYTEXT", tinytextType_),
            ("MEDIUMTEXT", mediumtextType_),
            ("LONGTEXT", longtextType_),
            // 片 38：`LONG VARCHAR`/`LONG`/`LONG VARBINARY` 列类型（LONG 是
            // MySQL 保留字，裸写作列名需反引号，与 MySQL 一致）。
            ("LONG", long_),
            // 数值类型修饰（`ZEROFILL` 隐含 `UNSIGNED`）。
            ("ZEROFILL", zerofill_),
            // `CHECK (…) [NOT] ENFORCED`。ENFORCED 是非保留字（经
            // `UnReservedKeyword` 仍可裸写作标识符）。
            ("ENFORCED", enforced_),
            // 异种类型名：仅用于把不支持的类型显式拒绝（不静默当列名/
            // 类型载荷）。ENUM/JSON/BIT/YEAR/VECTOR 是非保留字 token，经
            // `UnReservedKeyword` 仍可裸写作标识符；SET 是既有保留字 token。
            ("ENUM", enum_),
            ("JSON", jsonType_),
            ("BIT", bitType_),
            ("YEAR", yearType_),
            ("VECTOR", vectorType_),
            // 算术补全片：`DIV` 与 `INTERVAL` 是 MySQL 保留字（上游 token
            // `div`/`interval`，均在 ReservedKeyword 节）；裸写作列名报语法
            // 错误，反引号可用。
            ("DIV", div_),
            ("INTERVAL", interval_),
            // 日期函数专有名（NotKeywordToken；经 `Identifier` 仍是标识符）。
            // `DATE_ADD`/`DATE_SUB` 紧跟 `(` 时改判 `builtinDateAdd`/
            // `builtinDateSub`（上游 scanner 同款，见 `ident_or_keyword`），
            // 函数调用形态走 `SimpleExpr: FunctionCallNonKeyword` 的显式
            // 拒绝（上游会补 TimeUnit 第三实参，不静默当普通函数）。
            ("DATE_ADD", dateAdd_),
            ("DATE_SUB", dateSub_),
            ("ADDDATE", addDate_),
            ("SUBDATE", subDate_),
            // 时间单位族：简单单位与 `SQL_TSI_*` 同义拼写是 MySQL 非保留字
            // （上游 UnReservedKeyword 节，经 `UnReservedKeyword` 仍可裸写作
            // 列名）；复合单位（`DAY_HOUR`/`YEAR_MONTH` 等）是 MySQL 保留字。
            ("MICROSECOND", microsecond_),
            ("SECOND", second_),
            ("MINUTE", minute_),
            ("HOUR", hour_),
            ("DAY", day_),
            ("WEEK", week_),
            ("MONTH", month_),
            ("QUARTER", quarter_),
            ("SECOND_MICROSECOND", secondMicrosecond_),
            ("MINUTE_MICROSECOND", minuteMicrosecond_),
            ("MINUTE_SECOND", minuteSecond_),
            ("HOUR_MICROSECOND", hourMicrosecond_),
            ("HOUR_SECOND", hourSecond_),
            ("HOUR_MINUTE", hourMinute_),
            ("DAY_MICROSECOND", dayMicrosecond_),
            ("DAY_SECOND", daySecond_),
            ("DAY_MINUTE", dayMinute_),
            ("DAY_HOUR", dayHour_),
            ("YEAR_MONTH", yearMonth_),
            ("SQL_TSI_SECOND", sqlTsiSecond_),
            ("SQL_TSI_MINUTE", sqlTsiMinute_),
            ("SQL_TSI_HOUR", sqlTsiHour_),
            ("SQL_TSI_DAY", sqlTsiDay_),
            ("SQL_TSI_WEEK", sqlTsiWeek_),
            ("SQL_TSI_MONTH", sqlTsiMonth_),
            ("SQL_TSI_QUARTER", sqlTsiQuarter_),
            ("SQL_TSI_YEAR", sqlTsiYear_),
            // DDL 剩余片：视图修饰（ALGORITHM/MERGE/TEMPTABLE/UNDEFINED/
            // DEFINER/INVOKER/SECURITY/SQL）与 `SET [GLOBAL|SESSION]`、
            // ALTER 族（MODIFY/CHANGE/RENAME）、TEMPORARY。ALGORITHM 族
            // 在上游是 UnReservedKeyword（经 `Identifier` 仍可裸写作标识符，
            // 词法器携带原文载荷）；CHANGE/RENAME/SQL 是保留字。
            ("ALGORITHM", algorithm_),
            ("MERGE", merge_),
            ("TEMPTABLE", temptable_),
            ("UNDEFINED", undefined_),
            ("DEFINER", definer_),
            ("INVOKER", invoker_),
            ("SECURITY", security_),
            ("SQL", sql_),
            ("GLOBAL", global_),
            ("LOCAL", local_),
            ("SESSION", session_),
            ("MODIFY", modify_),
            ("CHANGE", change_),
            ("RENAME", rename_),
            ("TEMPORARY", temporary_),
            // `NAMES`（UnReservedKeyword）：`SET NAMES` 的显式拒绝臂需要它
            // 可达（否则 `SET NAMES x` 先被当成 `SET names = x` 的语法错误）。
            ("NAMES", names_),
            // `TO`（保留字）：RENAME COLUMN/TO 与 RENAME INDEX 的 TO；
            // `AFTER`（UnReservedKeyword）：ColumnPosition 的 AFTER col。
            ("TO", to_),
            ("AFTER", after_),
            // 第十九片（DDL 余项）：外键族（MATCH 是非保留字，TiDB
            // UnReservedKeyword；RESTRICT/CASCADE 在 TiDB 是 UnReservedKeyword，
            // MySQL 8 中 RESTRICT 非保留、CASCADE 保留；NO/ACTION 用于
            // `ON DELETE NO ACTION`）、分区族（MAXVALUE/LESS/THAN/PARTITIONS/
            // SUBPARTITION/LINEAR/LIST：TiDB UnReservedKeyword）、管理族
            // （TRUNCATE 保留字；REBUILD/OPTIMIZE/REPAIR/EXCHANGE/VALIDATION/
            // WITHOUT/NO_WRITE_TO_BINLOG 非保留字）、表选项族（全部非保留字）。
            ("MATCH", match_),
            ("RESTRICT", restrict_),
            ("CASCADE", cascade_),
            ("PARTIAL", partial_),
            ("SIMPLE", simple_),
            ("NO", no_),
            ("ACTION", action_),
            ("MAXVALUE", maxValue_),
            ("LESS", less_),
            ("THAN", than_),
            ("PARTITIONS", partitions_),
            ("SUBPARTITION", subpartition_),
            ("LINEAR", linear_),
            ("LIST", list_),
            ("TRUNCATE", truncate_),
            ("REBUILD", rebuild_),
            ("OPTIMIZE", optimize_),
            ("REPAIR", repair_),
            ("EXCHANGE", exchange_),
            ("VALIDATION", validation_),
            ("WITHOUT", without_),
            ("NO_WRITE_TO_BINLOG", noWriteToBinLog_),
            ("MAX_ROWS", maxRows_),
            ("MIN_ROWS", minRows_),
            ("KEY_BLOCK_SIZE", keyBlockSize_),
            ("AVG_ROW_LENGTH", avgRowLength_),
            ("ROW_FORMAT", rowFormat_),
            ("DYNAMIC", dynamic_),
            ("FIXED", fixed_),
            ("COMPRESSED", compressed_),
            ("REDUNDANT", redundant_),
            ("COMPACT", compact_),
            ("FORCE", force_),
            // 生成列 VirtualOrStored：VIRTUAL/STORED 是 MySQL 非保留字
            //（TiDB UnReservedKeyword）；词法化后生成列的 VIRTUAL/STORED
            // 后缀才可达（否则被当标识符报语法错误）。
            ("VIRTUAL", virtual_),
            ("STORED", stored_),
            // 分区 `RANGE|LIST COLUMNS (cols)`（FieldsOrColumns）；COLUMNS 是
            // MySQL 非保留字（FIELDS 仅 LOAD DATA 用，不词法化）。
            ("COLUMNS", columns_),
            // 片 39：诊断/元语句族（MySQL 26.10 对齐）。SHOW/EXPLAIN/
            // DESCRIBE/ANALYZE/DATABASE(S)/PROCEDURE/CURRENT_USER/FOR 为
            // 保留字；其余多为 UnReservedKeyword/NotKeywordToken（经
            // `Identifier` 仍可裸写作标识符）。SCHEMA/SCHEMAS 按 TiDB
            // scanner 语义映射到 database/databases token。TiDB 专有目标
            //（STATS_*/PLACEMENT/BINDINGS/BINDING_CACHE/BUILTINS/CONFIG/
            // RESTORES/BACKUPS/SEQUENCE/MASTER/SLAVE/IMPORT 等）不词法化，
            // 以保持 MySQL 26.10 的语法拒绝面。
            ("SHOW", show_),
            ("EXPLAIN", explain_),
            ("DESCRIBE", describe_),
            ("ANALYZE", analyze_),
            ("FORMAT", format_),
            ("CONNECTION", connection_),
            ("DATABASE", database_),
            ("DATABASES", databases_),
            ("SCHEMA", database_),
            ("SCHEMAS", databases_),
            ("CURRENT_USER", currentUser_),
            ("FOR", forKwd_),
            ("GRANTS", grants_),
            ("PRIVILEGES", privileges_),
            ("COLLATION", collation_),
            ("ENGINES", engines_),
            ("TABLES", tables_),
            ("OPEN", open_),
            ("STATUS", status_),
            ("INDEXES", indexes_),
            ("KEYS", keys_),
            ("FIELDS", fields_),
            ("WARNINGS", warnings_),
            ("ERRORS", identSQLErrors_),
            ("VARIABLES", variables_),
            ("TRIGGERS", triggers_),
            ("PROCEDURE", procedure_),
            ("FUNCTION", function_),
            ("EVENTS", events_),
            ("PLUGINS", plugins_),
            ("PROFILES", profiles_),
            ("PROFILE", profile_),
            ("CPU", cpu_),
            ("MEMORY", memory_),
            ("BLOCK", block_),
            ("IO", io_),
            ("CONTEXT", context_),
            ("SWITCHES", switchesSym_),
            ("PAGE", pageSym_),
            ("FAULTS", faultsSym_),
            ("IPC", ipc_),
            ("SWAPS", swaps_),
            ("SOURCE", source_),
            ("REPLICA", replica_),
            ("LOG", log_),
            ("USER", user_),
            ("EXTENDED", extended_),
            ("PROCESSLIST", processlist_),
            ("QUERY", query_),
            ("AGAINST", against_),
            ("LANGUAGE", language_),
            ("EXPANSION", expansion_),
            ("MODE", mode_),
            // 片 40：utility / 管理 / 事务语句族（MySQL 26.10 对齐）。
            // 保留字：USE/ANALYZE/CALL/LOAD/GRANT/LOCK/UNLOCK/RELEASE/CHECK/
            // BINARY/INFILE/LINES/TERMINATED/ENCLOSED/ESCAPED/STARTING/
            // OPTIONALLY/READ/WRITE/OPTIMIZER_COSTS（词法化后裸标识符拒绝，
            // 与 MySQL 26.10 一致）；其余非保留字经 UnReservedKeyword/
            // NotKeywordToken/TiDBKeyword 仍可裸写为标识符。
            ("PREPARE", prepare_),
            ("EXECUTE", execute_),
            ("DEALLOCATE", deallocate_),
            ("FLUSH", flush_),
            ("USE", use_),
            ("CALL", call_),
            ("DO", do_),
            ("LOAD", load_),
            ("TRUNCATE", truncate_),
            ("GRANT", grant_),
            ("LOCK", lock_),
            ("UNLOCK", unlock_),
            ("START", start_),
            ("ROLLBACK", rollback_),
            ("BEGIN", begin_),
            ("COMMIT", commit_),
            ("SAVEPOINT", savepoint_),
            ("RELEASE", release_),
            ("WORK", work_),
            ("CHAIN", chain_),
            ("NO", no_),
            ("READ", read_),
            ("WRITE", write_),
            ("ONLY", only_),
            ("CONSISTENT", consistent_),
            ("SNAPSHOT", snapshot_),
            ("CAUSAL", causal_),
            ("CONSISTENCY", consistency_),
            ("PESSIMISTIC", pessimistic_),
            ("OPTIMISTIC", optimistic_),
            ("TRANSACTION", transaction_),
            ("HOSTS", hosts_),
            ("LOGS", logs_),
            ("RELAY", relay_),
            ("ERROR", errorKwd_),
            ("GENERAL", general_),
            ("SLOW", slow_),
            ("FOR", forKwd_),
            ("EXPORT", export_),
            ("CHANNEL", channel_),
            ("TIDB", tidb_),
            ("OPTIMIZER_COSTS", optimizerCosts_),
            ("USER_RESOURCES", userResources_),
            ("CLIENT_ERRORS_SUMMARY", clientErrorsSummary_),
            ("HISTOGRAM", histogram_),
            ("BUCKETS", buckets_),
            ("TOPN", topn_),
            ("CMSKETCH", cmSketch_),
            ("DEPTH", depth_),
            ("WIDTH", width_),
            ("SAMPLES", samples_),
            ("SAMPLERATE", sampleRate_),
            ("PREDICATE", predicate_),
            ("INCREMENTAL", incremental_),
            ("USAGE", usage_),
            ("RELOAD", reload_),
            ("FILE", file_),
            ("SUPER", super_),
            ("PROCESS", process_),
            ("SHUTDOWN", shutdown_),
            ("EVENT", event_),
            ("TRIGGER", trigger_),
            ("PROXY", proxy_),
            ("REPLICATION", replication_),
            ("SLAVE", slave_),
            ("CLIENT", client_),
            ("CONFIG", config_),
            ("ROUTINE", routine_),
            ("ROLE", role_),
            ("IDENTIFIED", identified_),
            ("PASSWORD", password_),
            ("REQUIRE", require_),
            ("NONE", none_),
            ("SSL", ssl_),
            ("X509", x509_),
            ("ISSUER", issuer_),
            ("SUBJECT", subject_),
            ("CIPHER", cipher_),
            ("SAN", san_),
            ("TOKEN_ISSUER", tokenIssuer_),
            ("MAX_QUERIES_PER_HOUR", maxQueriesPerHour_),
            ("MAX_UPDATES_PER_HOUR", maxUpdatesPerHour_),
            ("MAX_CONNECTIONS_PER_HOUR", maxConnectionsPerHour_),
            ("MAX_USER_CONNECTIONS", maxUserConnections_),
            ("TABLESPACE", tablespace_),
            ("DATA", data_),
            ("INFILE", infile_),
            ("LINES", lines_),
            ("TERMINATED", terminated_),
            ("ENCLOSED", enclosed_),
            ("ESCAPED", escaped_),
            ("STARTING", starting_),
            ("DEFINED", defined_),
            ("OPTIONALLY", optionally_),
            ("DUPLICATE", duplicate_),
            ("QUICK", quick_),
            // 片 41：字符集 introducer / SELECT 选项 / 临时表 / 全文本 /
            // 可见性 / 锁子句关键字。`OUTFILE`/`FULLTEXT` 等词法化后其非保留
            // 形态仍经 UnReservedKeyword 使用。
            ("SQL_CALC_FOUND_ROWS", sqlCalcFoundRows_),
            ("SQL_SMALL_RESULT", sqlSmallResult_),
            ("SQL_BIG_RESULT", sqlBigResult_),
            ("SQL_BUFFER_RESULT", sqlBufferResult_),
            ("OUTFILE", outfile_),
            ("FULLTEXT", fulltext_),
            ("ENABLE", enable_),
            ("DISABLE", disable_),
            ("INVISIBLE", invisible_),
            ("VISIBLE", visible_),
            ("SHARE", share_),
            ("NOWAIT", nowait_),
            ("SKIP", skip_),
            ("LOCKED", locked_),
            // 片 41：空间列类型名与 routine/trigger 关键字。
            ("POINT", point_),
            ("GEOMETRY", geometryType_),
            ("LINESTRING", linestringType_),
            ("POLYGON", polygonType_),
            ("MULTIPOINT", multipointType_),
            ("MULTILINESTRING", multilinestringType_),
            ("MULTIPOLYGON", multipolygonType_),
            ("GEOMETRYCOLLECTION", geometrycollectionType_),
            ("RETURN", returnKwd_),
            ("RETURNS", returnsKwd_),
            ("BEFORE", beforeKwd_),
            ("EACH", eachKwd_),
            ("DUMPFILE", dumpfile_),
            // 片 41：日期时间关键字与事务隔离级别关键字。
            ("CURRENT_TIMESTAMP", currentTs_),
            ("CURRENT_DATE", currentDate_),
            ("CURRENT_TIME", currentTime_),
            ("CURRENT_ROLE", currentRole_),
            ("LOCALTIME", localTime_),
            ("LOCALTIMESTAMP", localTs_),
            ("ISOLATION", isolation_),
            ("LEVEL", level_),
            ("REPEATABLE", repeatable_),
            ("SERIALIZABLE", serializable_),
            ("COMMITTED", committed_),
            ("UNCOMMITTED", uncommitted_),
            ("WAIT", wait_),
            ("FAST", fast_),
            ("MEDIUM", medium_),
            ("EXTENDED", extended_),
            ("CHANGED", changed_),
            ("UPGRADE", upgrade_),
        ])
    });
    let s = std::str::from_utf8(word).ok()?;
    // ASCII 大小写不敏感整词匹配（MySQL 语义）。
    if !s.is_ascii() {
        return None;
    }
    let upper = s.to_ascii_uppercase();
    map.get(upper.as_str()).copied()
}

/// TiDB 专有语句首关键字（MySQL 方言边界；语句起始位置出现即显式 Unsupported）。
const TIDB_ONLY_STMT_START: &[&str] = &[
    "ADMIN",
    "SPLIT",
    "PLACEMENT",
    "FLASHBACK",
    "CALIBRATE",
    "TRACE",
    "RECOMMEND",
    "TIFLASH",
];

/// TiDB 专有语句的**双词前缀**（语句起始前两个标识符，均为大写）。
/// 覆盖以 MySQL 常见关键字开头、但语义是 TiDB 扩展的语句。
const TIDB_ONLY_STMT_PREFIX: &[(&str, &str)] = &[
    ("CREATE", "PLACEMENT"),
    ("ALTER", "PLACEMENT"),
    ("DROP", "PLACEMENT"),
    ("SHOW", "PLACEMENT"),
    ("CREATE", "BINDING"),
    ("DROP", "BINDING"),
    ("SET", "CONFIG"),
    ("SHOW", "STATS"),
    ("SHOW", "BINDINGS"),
    ("PLAN", "REPLAYER"),
    ("IMPORT", "INTO"),
];

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80
}

fn is_ident_cont(c: u8) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c)
}

fn is_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// 片 41：MySQL 26.10 字符集名集合（`SHOW CHARACTER SET` 快照；用于识别
/// `_charset'…'` / `_charset x'…'` 字符集 introducer）。
fn is_known_charset(name: &str) -> bool {
    matches!(
        name,
        "armscii8" | "ascii" | "big5" | "binary" | "cp1250" | "cp1251" | "cp1256" | "cp1257"
            | "cp850" | "cp852" | "cp866" | "cp932" | "dec8" | "eucjpms" | "euckr" | "gb18030"
            | "gb2312" | "gbk" | "geostd8" | "greek" | "hebrew" | "hp8" | "keybcs2" | "koi8r"
            | "koi8u" | "latin1" | "latin2" | "latin5" | "latin7" | "macce" | "macroman"
            | "sjis" | "swe7" | "tis620" | "ucs2" | "ujis" | "utf16" | "utf16le" | "utf32"
            | "utf8mb3" | "utf8mb4"
    )
}

/// MySQL 词法器（TiDB `lexer.go` 的最小语义移植）。
pub struct MyLexer<'a> {
    src: &'a [u8],
    src_str: &'a str,
    pos: usize,
    /// 语句起始位置（用于 TiDB 专有语句的显式 Unsupported 判定）。
    at_stmt_start: bool,
    /// 语句起始的第一个词（大写；用于 `CREATE PLACEMENT` 这类双词前缀判定）。
    stmt_prefix: Option<String>,
    /// 挂起的词法错误（随下一个 token 交给接胶层）。
    err: Option<ParseError>,
    /// 上一个已发出的 token 码（用于 JOIN 片 `FULL JOIN` 的别名位置判定）。
    prev_sym: i32,
    /// 跳过的注释（按源顺序；parse_with_trivia 返回）。
    trivia: Vec<crate::trivia::Comment>,
}

impl<'a> MyLexer<'a> {
    pub fn new(src: &'a str) -> MyLexer<'a> {
        MyLexer {
            src: src.as_bytes(),
            src_str: src,
            pos: 0,
            at_stmt_start: true,
            stmt_prefix: None,
            err: None,
            prev_sym: 0,
            trivia: Vec::new(),
        }
    }

    /// 取走按源顺序记录的注释。
    pub fn take_trivia(&mut self) -> Vec<crate::trivia::Comment> {
        std::mem::take(&mut self.trivia)
    }

    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn b(&self, i: usize) -> u8 {
        self.src.get(i).copied().unwrap_or(0)
    }

    fn tok(&self, sym: i32, start: usize, end: usize) -> MyToken {
        MyToken { sym, start, end, sval: None, lit: None }
    }

    fn tok_s(&self, sym: i32, start: usize, end: usize, s: String) -> MyToken {
        MyToken { sym, start, end, sval: Some(s), lit: None }
    }

    fn tok_lit(&self, sym: i32, start: usize, end: usize, lit: LexLit) -> MyToken {
        MyToken { sym, start, end, sval: None, lit: Some(lit) }
    }

    fn err_tok(&mut self, start: usize, end: usize, err: ParseError) -> MyToken {
        self.pos = end;
        self.err = Some(err);
        self.tok(LEX_ILLEGAL, start, end)
    }

    fn unsupported(&mut self, start: usize, end: usize, production: &str) -> MyToken {
        let err = ParseError::unsupported(
            Span::from_offsets(self.src_str, start, end),
            production.to_string(),
        );
        self.err_tok(start, end, err)
    }

    fn syntax_err(&mut self, start: usize, end: usize, msg: &str) -> MyToken {
        let err = ParseError::syntax(Span::from_offsets(self.src_str, start, end), msg);
        self.err_tok(start, end, err)
    }

    /// 取走挂起的词法错误（接胶层 `lex()` 用）。
    pub fn take_error(&mut self) -> Option<ParseError> {
        self.err.take()
    }

    /// 读 `start` 处的裸词（ASCII 标识符字符），返回（大写, 结束偏移）。
    fn word_at(&self, start: usize) -> Option<(String, usize)> {
        if !is_ident_start(self.b(start)) {
            return None;
        }
        let mut end = start;
        while end < self.src.len() && is_ident_cont(self.b(end)) {
            end += 1;
        }
        let s = std::str::from_utf8(&self.src[start..end]).ok()?;
        if !s.is_ascii() {
            return None;
        }
        Some((s.to_ascii_uppercase(), end))
    }

    /// 跳过空白/注释后的下一个裸词（不消费、不改变 `err`）。
    fn peek_word(&mut self, mut start: usize) -> Option<(String, usize)> {
        let saved_pos = self.pos;
        let saved_err = self.err.take();
        let saved_trivia_len = self.trivia.len();
        self.pos = start;
        let ok = self.skip_trivia();
        start = self.pos;
        self.pos = saved_pos;
        self.err = saved_err;
        self.trivia.truncate(saved_trivia_len);
        if !ok {
            return None;
        }
        self.word_at(start)
    }

    /// 跳过空白与注释。返回 `false` 表示遇到未闭合块注释（`err` 已挂起）。
    fn skip_trivia(&mut self) -> bool {
        loop {
            if self.eof() {
                return true;
            }
            let c = self.b(self.pos);
            if is_space(c) {
                self.pos += 1;
                continue;
            }
            // `-- ` 行注释（MySQL 要求 `--` 后跟空白/控制字符）。
            if c == b'-'
                && self.b(self.pos + 1) == b'-'
                && (self.pos + 2 >= self.src.len() || self.b(self.pos + 2) <= b' ')
            {
                let start = self.pos;
                while !self.eof() && self.b(self.pos) != b'\n' {
                    self.pos += 1;
                }
                self.trivia.push(crate::trivia::Comment::new(
                    Span::from_offsets(self.src_str, start, self.pos),
                    crate::trivia::CommentKind::LineDash,
                    self.src_str[start..self.pos].to_string(),
                ));
                continue;
            }
            // `#` 行注释。
            if c == b'#' {
                let start = self.pos;
                while !self.eof() && self.b(self.pos) != b'\n' {
                    self.pos += 1;
                }
                self.trivia.push(crate::trivia::Comment::new(
                    Span::from_offsets(self.src_str, start, self.pos),
                    crate::trivia::CommentKind::LineHash,
                    self.src_str[start..self.pos].to_string(),
                ));
                continue;
            }
            // `/* … */` 块注释（`/*! … */` 也按普通注释处理，偏差见 docs）。
            // `/*+ … */` 是 MySQL optimizer hint：本片无 hint 词法通道/AST
            // 节点，静默吞掉会丢语义——显式 Unsupported（DDL 剩余片起，
            // 精确拒绝而不是当作注释跳过）。
            if c == b'/' && self.b(self.pos + 1) == b'*' {
                let start = self.pos;
                let is_hint = self.b(self.pos + 2) == b'+';
                self.pos += 2;
                loop {
                    if self.pos + 1 >= self.src.len() {
                        self.pos = self.src.len();
                        self.err = Some(ParseError::syntax(
                            Span::from_offsets(self.src_str, start, self.src.len()),
                            "unterminated block comment",
                        ));
                        return false;
                    }
                    if self.b(self.pos) == b'*' && self.b(self.pos + 1) == b'/' {
                        self.pos += 2;
                        break;
                    }
                    self.pos += 1;
                }
                if is_hint {
                    self.trivia.push(crate::trivia::Comment::new(
                        Span::from_offsets(self.src_str, start, self.pos),
                        crate::trivia::CommentKind::OptimizerHint,
                        self.src_str[start..self.pos].to_string(),
                    ));
                    continue;
                }
                self.trivia.push(crate::trivia::Comment::new(
                    Span::from_offsets(self.src_str, start, self.pos),
                    crate::trivia::CommentKind::Block,
                    self.src_str[start..self.pos].to_string(),
                ));
                continue;
            }
            return true;
        }
    }

    /// 下一个 token；`None` = 输入结束（接胶层转 `YYEOF_`）。
    pub fn next_token(&mut self) -> Option<MyToken> {
        if !self.skip_trivia() {
            return Some(self.tok(LEX_ILLEGAL, self.pos, self.pos));
        }
        if self.eof() {
            return None;
        }
        let start = self.pos;
        let c = self.b(start);
        let tok = match c {
            b'`' => self.backtick_ident(start),
            b'\'' | b'"' => self.string_lit(start, c),
            b'0'..=b'9' => self.number(start, false),
            b'.' if self.b(start + 1).is_ascii_digit() => self.number(start, true),
            _ if is_ident_start(c) => self.ident_or_keyword(start),
            b',' => self.punct(start, b',' as i32),
            b';' => self.punct(start, b';' as i32),
            b'(' => self.punct(start, b'(' as i32),
            b')' => self.punct(start, b')' as i32),
            b'*' => self.punct(start, b'*' as i32),
            // 算术/一元片：`+ - / %` 与一元 `! ~`。`-` 只有在 `-- `（后随
            // 空白）时才是注释，已在 skip_trivia 处理；`/` 的 `/* */` 同理。
            b'+' => self.punct(start, b'+' as i32),
            b'-' => self.punct(start, b'-' as i32),
            b'/' => self.punct(start, b'/' as i32),
            b'%' => self.punct(start, b'%' as i32),
            b'~' => self.punct(start, b'~' as i32),
            b'.' => self.punct(start, b'.' as i32),
            b'=' => {
                // 普通函数片：`=>` 是 SQL 标准命名实参记号，TiDB/MySQL 语法
                // 没有该产生式；在词法层响亮拒绝（带 `=>` 的精确 span），
                // 不让它退化成 `=` + `>` 的语法错误。
                if self.b(start + 1) == b'>' {
                    self.unsupported(start, start + 2, "named function argument (=>)")
                } else {
                    self.punct(start, eq_)
                }
            }
            // 比较运算符：最长匹配（`<=>` > `<=`/`<>` > `<`；`>=` > `>`；
            // `!=` > `!`）。
            b'<' => {
                if self.b(start + 1) == b'=' && self.b(start + 2) == b'>' {
                    self.punct_n(start, nulleq_, 3)
                } else if self.b(start + 1) == b'=' {
                    self.punct_n(start, le_, 2)
                } else if self.b(start + 1) == b'>' {
                    self.punct_n(start, neqSynonym_, 2)
                } else if self.b(start + 1) == b'<' {
                    // 算术补全片：左移（具名 token `lsh`）。
                    self.punct_n(start, lsh_, 2)
                } else {
                    self.punct(start, b'<' as i32)
                }
            }
            b'>' => {
                if self.b(start + 1) == b'=' {
                    self.punct_n(start, ge_, 2)
                } else if self.b(start + 1) == b'>' {
                    // 算术补全片：右移（具名 token `rsh`）。
                    self.punct_n(start, rsh_, 2)
                } else {
                    self.punct(start, b'>' as i32)
                }
            }
            b'!' if self.b(start + 1) == b'=' => self.punct_n(start, neq_, 2),
            // 一元 `!`（`!=` 已在上一臂最长匹配）。
            b'!' => self.punct(start, b'!' as i32),
            // 算术补全片：位运算（最长匹配：`||`/`&&` 高于单字符）。`||` 在
            // 默认 sql_mode（无 PIPES_AS_CONCAT）下是逻辑或——上游 scanner
            // 同款（`lexer.go`：`pipes` 非拼接模式改判 `pipesAsOr`），本片恒
            // 产出 `pipesAsOr`；`pipes` token 永不产出，`SimpleExpr pipes
            // SimpleExpr` 的 CONCAT 拒绝臂保留为防线。`&&` 是逻辑与
            // （`logAnd: "&&"`，与 `AND` 同值）。
            b'|' if self.b(start + 1) == b'|' => self.punct_n(start, pipesAsOr_, 2),
            b'|' => self.punct(start, b'|' as i32),
            b'&' if self.b(start + 1) == b'&' => self.punct_n(start, andand_, 2),
            b'&' => self.punct(start, b'&' as i32),
            b'^' => self.punct(start, b'^' as i32),
            // DDL 剩余片：`?` 参数标记（`paramMarker` token；位置载荷由
            // 语法动作从 `@n.first` 取）。
            b'?' => self.punct(start, paramMarker_),
            // `:=` 赋值号（EqOrAssignmentEq 的 assignmentEq；裸 `:` 上游
            // 词法无产生式，语法错误）。
            b':' if self.b(start + 1) == b'=' => self.punct_n(start, assignmentEq_, 2),
            // DDL 剩余片：`@var` / `@@[global.|session.|local.]var` 变量
            // token（整词一个 token，含 `@@` 与点链，见 `at_identifier`）。
            b'@' => self.at_identifier(start),
            _ => {
                let mut end = start + 1;
                while end < self.src.len() && !self.src[end].is_ascii() {
                    end += 1;
                }
                let ch = self.src_str[start..end].to_string();
                self.syntax_err(start, end, &format!("unexpected character {ch:?}"))
            }
        };
        // 语句起始状态：分号后为真，其余 token 消费后为假。
        // 双词 TiDB 前缀（`CREATE PLACEMENT` 等）只在语句起始后紧跟第二个
        // 标识符时有效；任何非“词”token 都清空前缀。DML 片起 `SET` 等也是
        // 关键字 token，故“词”的判据从 `identifier_` 放宽为“带 ident 载荷
        // 且不是字符串字面量”（`SET CONFIG` 的双词拒绝因此保持可达）。
        if tok.sym == b';' as i32 {
            self.at_stmt_start = true;
            self.stmt_prefix = None;
        } else {
            self.at_stmt_start = false;
            let is_word = tok.sym == identifier_
                || (tok.sval.is_some() && tok.sym != stringLit_);
            if !is_word {
                self.stmt_prefix = None;
            }
        }
        self.prev_sym = tok.sym;
        Some(tok)
    }

    fn punct(&mut self, start: usize, sym: i32) -> MyToken {
        self.pos = start + 1;
        self.tok(sym, start, start + 1)
    }

    /// 多字符标点/运算符（如 `<=>`、`>=`）：`len` = 字节数。
    fn punct_n(&mut self, start: usize, sym: i32, len: usize) -> MyToken {
        self.pos = start + len;
        self.tok(sym, start, start + len)
    }

    /// `X'1f'`：十六进制字符串字面量（`hexLit`）。仅当单个 `X`/`x`
    /// **紧跟** 引号时成立（`X 'a'` 仍是标识符 + 字符串两个 token）。
    /// 值规范化为大写十六进制数字串（与 `0x…` 同值）；位数必须为偶数
    /// （MySQL 语义）。
    fn hex_string_lit(&mut self, start: usize) -> MyToken {
        self.pos = start + 2; // 'X' + '\''
        let mut digits = String::new();
        loop {
            if self.eof() {
                let end = self.src.len();
                return self.syntax_err(start, end, "unterminated hex string literal");
            }
            let c = self.b(self.pos);
            if c == b'\'' {
                self.pos += 1;
                break;
            }
            if !is_hex(c) {
                return self.syntax_err(start, self.pos + 1, "invalid hex string literal");
            }
            digits.push(c as char);
            self.pos += 1;
        }
        let end = self.pos;
        if !digits.len().is_multiple_of(2) {
            return self.syntax_err(
                start,
                end,
                "hex string literal must have an even number of digits",
            );
        }
        self.tok_lit(hexLit_, start, end, LexLit::Hex(digits.to_ascii_uppercase()))
    }

    /// 反引号标识符：`` `a``b` `` → `a`b`（仅做双写还原，不处理反斜杠）。
    fn backtick_ident(&mut self, start: usize) -> MyToken {
        let mut buf: Vec<u8> = Vec::new();
        self.pos = start + 1;
        loop {
            if self.eof() {
                let end = self.src.len();
                return self.syntax_err(start, end, "unterminated quoted identifier");
            }
            let c = self.b(self.pos);
            if c == b'`' {
                if self.b(self.pos + 1) == b'`' {
                    buf.push(b'`');
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                break;
            }
            buf.push(c);
            self.pos += 1;
        }
        let s = String::from_utf8_lossy(&buf).into_owned();
        // 反引号标识符不参与 TiDB 双词前缀匹配。
        self.stmt_prefix = None;
        self.tok_s(identifier_, start, self.pos, s)
    }

    /// `@var` / `@@var` 变量 token（DDL 剩余片）。
    ///
    /// 上游 scanner 把 `@name` / `@@name` 连前缀整词返回（`%token <ident>`
    /// 的 `singleAtIdentifier`/`doubleAtIdentifier`，载荷为含 `@` 的原文）；
    /// 系统变量的 `@@[global.|session.|local.]name` 点链由**同一个 token**
    /// 吞掉（语法没有 `doubleAtIdentifier '.' Identifier` 产生式，语义动作
    /// 从整词里剥离前缀）。用户变量不支持点链（`@a.b` 词法为 `@a` + `.b`，
    /// 语法层拒绝，与 MySQL 一致）。引号包裹的变量名（`@"a b"` 等）本片
    /// 不支持——显式 Unsupported（不猜测上游 quoting 语义）。
    fn at_identifier(&mut self, start: usize) -> MyToken {
        // 片 39：`'user'@'host'` / `user@'host'`（Username/Rolename 的
        // `StringName '@' StringName` 形态）——`@` 后紧跟引号且前一 token
        // 是字符串/标识符时，`@` 是单独的分隔符 token（ASCII `@`），不是
        // 引号包裹的变量名。`SELECT @'a b'`（前 token 为 SELECT）仍按下方
        // 引号变量名言 Unsupported。
        if self.b(start + 1) != b'@'
            && (self.prev_sym == stringLit_ || self.prev_sym == identifier_)
            && matches!(self.b(start + 1), b'\'' | b'"' | b'`')
        {
            return self.punct(start, b'@' as i32);
        }
        let mut pos = start + 1; // 越过首个 '@'
        let double = self.b(pos) == b'@';
        if double {
            pos += 1;
        }
        // 裸标识符名；`@@` 允许 `.` 链（`@@session.sql_mode` 一个 token）。
        if is_ident_start(self.b(pos)) {
            let mut end = pos;
            while end < self.src.len() && is_ident_cont(self.b(end)) {
                end += 1;
            }
            if double {
                while self.b(end) == b'.' && is_ident_start(self.b(end + 1)) {
                    end += 1;
                    while end < self.src.len() && is_ident_cont(self.b(end)) {
                        end += 1;
                    }
                }
            }
            self.pos = end;
            let s = self.src_str[start..end].to_string();
            let sym = if double { doubleAtIdentifier_ } else { singleAtIdentifier_ };
            return self.tok_s(sym, start, end, s);
        }
        // 引号包裹的变量名（`@'a b'` / `@"a b"` / `` @`a` `` / `@@"a"`）：
        // 上游词法支持（`DEFINER = 'root'@'localhost'` 等场景），本片不
        // 镜像——显式 Unsupported（span 覆盖完整名字，不猜测 quoting 语义）。
        let q = self.b(pos);
        if q == b'\'' || q == b'"' || q == b'`' {
            let mut end = pos + 1;
            while end < self.src.len() {
                let c = self.b(end);
                if c == b'\\' && q != b'`' {
                    end += 2;
                    continue;
                }
                if c == q {
                    if q == b'`' && self.b(end + 1) == b'`' {
                        end += 2;
                        continue;
                    }
                    end += 1;
                    break;
                }
                end += 1;
            }
            return self.unsupported(
                start,
                end,
                "quoted variable name (@\"...\" / @`...`)",
            );
        }
        // 其余（裸 `@` / `@@` 后无名字）：语法错误（上游同形）。
        self.syntax_err(start, start + 1, "unexpected character \"@\"")
    }

    /// 单/双引号字符串：反斜杠转义 + 同引号加倍。
    fn string_lit(&mut self, start: usize, quote: u8) -> MyToken {
        let mut buf: Vec<u8> = Vec::new();
        self.pos = start + 1;
        loop {
            if self.eof() {
                let end = self.src.len();
                return self.syntax_err(start, end, "unterminated string literal");
            }
            let c = self.b(self.pos);
            if c == quote {
                if self.b(self.pos + 1) == quote {
                    buf.push(quote);
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                break;
            }
            if c == b'\\' {
                self.pos += 1;
                if self.eof() {
                    return self.syntax_err(start, self.src.len(), "unterminated string literal");
                }
                let e = self.b(self.pos);
                self.pos += 1;
                match e {
                    b'0' => buf.push(0),
                    b'\'' => buf.push(b'\''),
                    b'"' => buf.push(b'"'),
                    b'b' => buf.push(0x08),
                    b'n' => buf.push(b'\n'),
                    b'r' => buf.push(b'\r'),
                    b't' => buf.push(b'\t'),
                    b'Z' => buf.push(0x1a),
                    b'\\' => buf.push(b'\\'),
                    // MySQL：`\%` / `\_` 保留反斜杠（供 LIKE 模式使用）。
                    b'%' => {
                        buf.push(b'\\');
                        buf.push(b'%');
                    }
                    b'_' => {
                        buf.push(b'\\');
                        buf.push(b'_');
                    }
                    // 其余 `\x`：丢弃反斜杠，保留字符本身（MySQL 语义）。
                    _ => {
                        buf.push(e);
                    }
                }
                continue;
            }
            buf.push(c);
            self.pos += 1;
        }
        let s = String::from_utf8_lossy(&buf).into_owned();
        self.tok_s(stringLit_, start, self.pos, s)
    }

    /// 数字/十六进制/位字面量：整数 / 小数 / 带指数浮点。
    /// `leading_dot` 表示以 `.` 开头。
    fn number(&mut self, start: usize, leading_dot: bool) -> MyToken {
        if !leading_dot && self.b(start) == b'0' {
            match self.b(start + 1) {
                // `0x…`：十六进制字面量（MySQL/TiDB `hexLit`）。至少一位
                // 十六进制数字；`_` 分隔符按 MySQL 语义忽略；值规范化为大写
                // 数字串（`0x1f` 与 `X'1f'` 同值）。
                b'x' | b'X' if is_hex(self.b(start + 2)) => {
                    let mut end = start + 2;
                    let mut digits = String::new();
                    while end < self.src.len()
                        && (is_hex(self.b(end)) || self.b(end) == b'_')
                    {
                        if self.b(end) != b'_' {
                            digits.push(self.b(end) as char);
                        }
                        end += 1;
                    }
                    self.pos = end;
                    return self.tok_lit(
                        hexLit_,
                        start,
                        end,
                        LexLit::Hex(digits.to_ascii_uppercase()),
                    );
                }
                // `0b…`：位字面量仍显式 Unsupported（不静默拆成 0 + 标识符）。
                b'b' | b'B' if matches!(self.b(start + 2), b'0' | b'1') => {
                    let mut end = start + 2;
                    while end < self.src.len() && (is_hex(self.b(end)) || self.b(end) == b'_') {
                        end += 1;
                    }
                    return self.unsupported(start, end, "bit literal");
                }
                _ => {}
            }
        }

        let mut is_float = false;
        let mut is_decimal = leading_dot;
        self.pos = start;
        if leading_dot {
            self.pos += 1; // '.'
            while self.b(self.pos).is_ascii_digit() {
                self.pos += 1;
            }
        } else {
            while self.b(self.pos).is_ascii_digit() {
                self.pos += 1;
            }
            if self.b(self.pos) == b'.' && self.b(self.pos + 1).is_ascii_digit() {
                is_decimal = true;
                self.pos += 1;
                while self.b(self.pos).is_ascii_digit() {
                    self.pos += 1;
                }
            }
        }
        // 指数（`e`/`E`，可选符号，至少一位数字）。
        if matches!(self.b(self.pos), b'e' | b'E') {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.b(self.pos), b'+' | b'-') {
                self.pos += 1;
            }
            if self.b(self.pos).is_ascii_digit() {
                is_float = true;
                while self.b(self.pos).is_ascii_digit() {
                    self.pos += 1;
                }
            } else {
                // 非法的指数后缀：回退，让 `e` 作为后续标识符处理。
                self.pos = save;
            }
        }
        let end = self.pos;
        let raw = self.src_str[start..end].to_string();
        if is_float {
            self.tok_lit(floatLit_, start, end, LexLit::Float(raw))
        } else if is_decimal {
            self.tok_lit(decLit_, start, end, LexLit::Decimal(raw))
        } else {
            match raw.parse::<i64>() {
                Ok(v) => self.tok_lit(intLit_, start, end, LexLit::Int(v)),
                // 片 41：超出 i64 的整数 MySQL 接受（UNSIGNED/DECIMAL 语义）；
                // 保留十进制原文，不静默截断/溢出。
                Err(_) => self.tok_lit(intLit_, start, end, LexLit::BigInt(raw)),
            }
        }
    }

    /// 跳过空白（不含注释）后是否紧跟 `(`；用于 `FILTER (` 的上下文识别。
    fn next_nonspace_is_lparen(&self, mut i: usize) -> bool {
        while i < self.src.len() && is_space(self.b(i)) {
            i += 1;
        }
        self.b(i) == b'('
    }

    /// 片 41：跳过空白/注释后是否以字符串/十六进制/位字面量开头（不消费、
    /// 不改变 `pos`/`err`）。
    fn peek_starts_literal(&mut self, start: usize) -> bool {
        let saved_pos = self.pos;
        let saved_err = self.err.take();
        self.pos = start;
        let ok = self.skip_trivia();
        let p = self.pos;
        self.pos = saved_pos;
        self.err = saved_err;
        if !ok {
            return false;
        }
        match self.b(p) {
            b'\'' | b'"' => true,
            b'x' | b'X' => self.b(p + 1) == b'\'',
            b'0' => match self.b(p + 1) {
                b'x' | b'X' => is_hex(self.b(p + 2)),
                b'b' | b'B' => matches!(self.b(p + 2), b'0' | b'1'),
                _ => false,
            },
            _ => false,
        }
    }

    /// 标识符/关键字；语句起始处的 TiDB 专有首关键字（及 `CREATE PLACEMENT`
    /// 这类双词前缀）显式 Unsupported。
    fn ident_or_keyword(&mut self, start: usize) -> MyToken {
        let mut end = start;
        while end < self.src.len() && is_ident_cont(self.b(end)) {
            end += 1;
        }
        self.pos = end;
        let raw = &self.src[start..end];
        // `X'…'` 十六进制字符串字面量：仅单字符 `X`/`x` 且**紧跟**引号。
        if end - start == 1 && self.b(end) == b'\'' && (raw[0] == b'x' || raw[0] == b'X') {
            return self.hex_string_lit(start);
        }
        // 片 41：字符集 introducer（`_latin1'…'` / `_koi8r x'…'` / `_utf8mb4 0x…`）。
        // 仅已知字符集且后随字面量时成立；否则仍是普通标识符（如列 `_foo`）。
        if end - start > 1 && raw[0] == b'_' {
            if let Ok(rest) = std::str::from_utf8(&raw[1..]) {
                if rest.is_ascii() {
                    let lower = rest.to_ascii_lowercase();
                    if is_known_charset(&lower) && self.peek_starts_literal(end) {
                        return self.tok_s(underscoreCS_, start, end, lower);
                    }
                }
            }
        }
        let upper = std::str::from_utf8(raw)
            .ok()
            .filter(|s| s.is_ascii())
            .map(|s| s.to_ascii_uppercase());
        // 片 38：`FULL` 是普通非保留字，不再做 FULL JOIN 上下文特判——
        // MySQL 26.10 无 FULL [OUTER] JOIN 语法，`t1 FULL JOIN t2 …` 实际是
        // `t1 AS full JOIN t2 …`（裸表别名路径）；真正的 FULL JOIN 形态在
        // 语法层自然报错（`FULL OUTER`/条件之后的 `FULL JOIN`）。
        if let Some(ref upper) = upper {
            if self.at_stmt_start {
                if TIDB_ONLY_STMT_START.contains(&upper.as_str()) {
                    let production = format!("TiDB-specific statement {upper}");
                    return self.unsupported(start, end, &production);
                }
                // 记录第一个词，供下一 token 做双词前缀判定。
                self.stmt_prefix = Some(upper.clone());
            } else if let Some(first) = self.stmt_prefix.take() {
                if TIDB_ONLY_STMT_PREFIX
                    .iter()
                    .any(|(a, b)| *a == first && *b == upper)
                {
                    let production = format!("TiDB-specific statement {first} {upper}");
                    return self.unsupported(start, end, &production);
                }
            }
        }
        // 片 41：MySQL `INTERVAL(N, N1, ...)` 标量函数——`INTERVAL(` 紧跟
        // 左括号时按普通函数名（`identifier`）放行，避免与 `INTERVAL expr
        // TimeUnit` 算术/行构造器产生语法歧义；函数名规范化由调用方保留。
        if upper.as_deref() == Some("INTERVAL") && self.b(end) == b'(' {
            let s = String::from_utf8_lossy(raw).into_owned();
            return self.tok_s(identifier_, start, end, s);
        }
        // 聚合函数：TiDB scanner 只在函数名**紧跟** `(` 时把 `COUNT`/`SUM`/
        // `MIN`/`MAX`/`GROUP_CONCAT` 映射到 `builtin*` token（不跳过空白）。
        // `AVG` 在语法里用的是非保留字 token `avg`，两种位置同一 token。
        // 聚合/JOIN 剩余片：位聚合 `BIT_AND/BIT_OR/BIT_XOR` 与方差族
        // `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP` 同款（上游 TiDBKeyword
        // 节的 `builtin*` token；非 `(` 位置与 MySQL/TiDB 一致仍是普通
        // 标识符——上游 UnReservedKeyword 节的同名 keyword token 经
        // `Identifier` 规则等价于标识符，故不进 keyword_sym 表）。
        let aggregate_sym = match upper.as_deref() {
            Some("COUNT") if self.b(end) == b'(' => Some(builtinCount_),
            Some("SUM") if self.b(end) == b'(' => Some(builtinSum_),
            Some("MIN") if self.b(end) == b'(' => Some(builtinMin_),
            Some("MAX") if self.b(end) == b'(' => Some(builtinMax_),
            Some("GROUP_CONCAT") if self.b(end) == b'(' => Some(builtinGroupConcat_),
            Some("BIT_AND") if self.b(end) == b'(' => Some(builtinBitAnd_),
            Some("BIT_OR") if self.b(end) == b'(' => Some(builtinBitOr_),
            Some("BIT_XOR") if self.b(end) == b'(' => Some(builtinBitXor_),
            Some("STDDEV_POP") if self.b(end) == b'(' => Some(builtinStddevPop_),
            Some("STDDEV_SAMP") if self.b(end) == b'(' => Some(builtinStddevSamp_),
            Some("VAR_POP") if self.b(end) == b'(' => Some(builtinVarPop_),
            Some("VAR_SAMP") if self.b(end) == b'(' => Some(builtinVarSamp_),
            _ => None,
        };
        if let Some(sym) = aggregate_sym {
            let s = String::from_utf8_lossy(raw).into_owned();
            return self.tok_s(sym, start, end, s);
        }
        // `CAST` 是 MySQL 保留字且上游 token 是 `builtinCast`（CAST 表达式
        // 专用，`CastType` 关键字族不词法化）。始终产出该 token：任何
        // `CAST …` 形态都会命中 SimpleExpr 的显式拒绝臂，而不是被静默当成
        // 普通函数 `CAST(...)`。
        if upper.as_deref() == Some("CAST") {
            let s = String::from_utf8_lossy(raw).into_owned();
            return self.tok_s(builtinCast_, start, end, s);
        }
        // `FILTER (WHERE …)`：TiDB/MySQL 语法没有该产生式。只在函数调用
        // 之后（上一 token 是 `)`）且后面紧跟 `(` 时识别，裸 `filter` 列名 /
        // 别名仍是标识符。
        if upper.as_deref() == Some("FILTER")
            && self.prev_sym == b')' as i32
            && self.next_nonspace_is_lparen(end)
        {
            let s = String::from_utf8_lossy(raw).into_owned();
            return self.tok_s(filterKwd_, start, end, s);
        }
        // 片 40：`OPTIONALLY ENCLOSED BY` 是上游单 token（`optionallyEnclosedBy`）；
        // 只有后续两词确实是 `ENCLOSED BY` 时合并，否则落到 `OPTIONALLY`
        // 关键字（`DEFINED NULL BY … OPTIONALLY ENCLOSED` 两 token 形态）。
        if upper.as_deref() == Some("OPTIONALLY") {
            if let Some((w_encl, e_encl)) = self.peek_word(end) {
                if w_encl == "ENCLOSED" {
                    if let Some((w_by, e_by)) = self.peek_word(e_encl) {
                        if w_by == "BY" {
                            self.pos = e_by;
                            let s = self.src_str[start..e_by].to_string();
                            return self.tok_s(optionallyEnclosedBy_, start, e_by, s);
                        }
                    }
                }
            }
        }
        // 片 38：`VARIADIC` 不是关键字；MySQL 26.10 里 `foo(VARIADIC a)`
        // 是 `foo` 的单参 `udf_expr`：表达式 `VARIADIC` + 实参别名 `a`
        // （`udf_expr: expr select_alias`），词法器按普通标识符放行。
        if let Some(sym) = keyword_sym(raw) {
            // `DATE_ADD`/`DATE_SUB` 紧跟 `(` 时是 `builtinDateAdd`/
            // `builtinDateSub`（TiDB scanner 只在函数调用位置切换，不跳过
            // 空白）；裸写仍是非保留字 `dateAdd`/`dateSub`（NotKeywordToken）。
            let builtin = match upper.as_deref() {
                Some("DATE_ADD") if self.b(end) == b'(' => Some(builtinDateAdd_),
                Some("DATE_SUB") if self.b(end) == b'(' => Some(builtinDateSub_),
                _ => None,
            };
            if let Some(sym) = builtin {
                let s = String::from_utf8_lossy(raw).into_owned();
                return self.tok_s(sym, start, end, s);
            }
            // 上游 TiDB scanner 对标识符与关键字都写 `lval.ident = lit`；
            // 关键字 token 同样携带原文拼写，供 `Identifier: UnReservedKeyword`
            // 这类非保留字规则把它当标识符使用（如 `SELECT offset`）。
            let s = String::from_utf8_lossy(raw).into_owned();
            return self.tok_s(sym, start, end, s);
        }
        let s = String::from_utf8_lossy(raw).into_owned();
        self.tok_s(identifier_, start, end, s)
    }
}
