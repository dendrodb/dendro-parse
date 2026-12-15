

// %locations：位置栈/合并全程启用（动作里的 @n 依赖它；fork skeleton 的
// YyLoc 为字节半开区间）。与 PG adapted 语法一致。
%locations

%define api.value.type {yySymType}
%code top {
// yySymType = 上游 %union 的 Rust 镜像（字段见 ast::YySymType）。
// 标签：<ident> -> String、<expr> -> ast::Expr、<item> -> ast::Item、
// <statement> -> ast::Statement；字段名与上游 %type/%token 标签同名。
pub type yySymType = crate::dialect::my::ast::YySymType;
use crate::dialect::my::ast;
}
// %parse-param 对应上游 parser.result 的输出通道（`parse_tree.stmts`）。
// PA9 起 fork skeleton 已修复首参逗号缺陷（b4_parse_param_decl 改 m4_map 直连），
// 前导逗号规避写法不再支持（会双逗号），不要再加回。
%parse-param {parse_tree: &mut ast::ParseTree }


%token	<ident>

	/*yy:token "%c"     */
	identifier           "identifier"
	asof                 "AS OF"
	toTimestamp          "TO TIMESTAMP"
	toTSO                "TO TSO"
	memberof             "MEMBER OF"
	optionallyEnclosedBy "OPTIONALLY ENCLOSED BY"

	/*yy:token "_%c"    */
	underscoreCS "UNDERSCORE_CHARSET"

	/*yy:token "\"%c\"" */
	stringLit          "string literal"
	singleAtIdentifier "identifier with single leading at"
	doubleAtIdentifier "identifier with double leading at"
	invalid            "a special token never used by parser, used by lexer to indicate error"
	hintComment        "an optimizer hint"
	andand             "&&"
	pipes              "||"

	/* The following tokens belong to ODBCDateTimeType. */
	odbcDateType      "d"
	odbcTimeType      "t"
	odbcTimestampType "ts"

	/* The following tokens belong to ReservedKeyword. Notice: make sure these tokens are contained in ReservedKeyword. */
	add               "ADD"
	all               "ALL"
	alter             "ALTER"
	analyze           "ANALYZE"
	and               "AND"
	array             "ARRAY"
	as                "AS"
	asc               "ASC"
	between           "BETWEEN"
	bigIntType        "BIGINT"
	binaryType        "BINARY"
	blobType          "BLOB"
	both              "BOTH"
	by                "BY"
	call              "CALL"
	cascade           "CASCADE"
	caseKwd           "CASE"
	change            "CHANGE"
	charType          "CHAR"
	character         "CHARACTER"
	check             "CHECK"
	collate           "COLLATE"
	column            "COLUMN"
	constraint        "CONSTRAINT"
	continueKwd       "CONTINUE"
	convert           "CONVERT"
	create            "CREATE"
	cross             "CROSS"
	cumeDist          "CUME_DIST"
	currentDate       "CURRENT_DATE"
	currentRole       "CURRENT_ROLE"
	currentTime       "CURRENT_TIME"
	currentTs         "CURRENT_TIMESTAMP"
	currentUser       "CURRENT_USER"
	cursor            "CURSOR"
	database          "DATABASE"
	databases         "DATABASES"
	dayHour           "DAY_HOUR"
	dayMicrosecond    "DAY_MICROSECOND"
	dayMinute         "DAY_MINUTE"
	daySecond         "DAY_SECOND"
	decimalType       "DECIMAL"
	defaultKwd        "DEFAULT"
	delayed           "DELAYED"
	deleteKwd         "DELETE"
	denseRank         "DENSE_RANK"
	desc              "DESC"
	describe          "DESCRIBE"
	distinct          "DISTINCT"
	distinctRow       "DISTINCTROW"
	div               "DIV"
	doubleType        "DOUBLE"
	drop              "DROP"
	dual              "DUAL"
	elseKwd           "ELSE"
	elseIfKwd         "ELSEIF"
	enclosed          "ENCLOSED"
	escaped           "ESCAPED"
	except            "EXCEPT"
	exists            "EXISTS"
	exit              "EXIT"
	explain           "EXPLAIN"
	falseKwd          "FALSE"
	fetch             "FETCH"
	firstValue        "FIRST_VALUE"
	floatType         "FLOAT"
	float4Type        "FLOAT4"
	float8Type        "FLOAT8"
	forKwd            "FOR"
	force             "FORCE"
	foreign           "FOREIGN"
	from              "FROM"
	fulltext          "FULLTEXT"
	generated         "GENERATED"
	grant             "GRANT"
	group             "GROUP"
	groups            "GROUPS"
	having            "HAVING"
	highPriority      "HIGH_PRIORITY"
	hourMicrosecond   "HOUR_MICROSECOND"
	hourMinute        "HOUR_MINUTE"
	hourSecond        "HOUR_SECOND"
	ifKwd             "IF"
	ignore            "IGNORE"
	ilike             "ILIKE"
	in                "IN"
	index             "INDEX"
	infile            "INFILE"
	inner             "INNER"
	inout             "INOUT"
	insert            "INSERT"
	intType           "INT"
	int1Type          "INT1"
	int2Type          "INT2"
	int3Type          "INT3"
	int4Type          "INT4"
	int8Type          "INT8"
	integerType       "INTEGER"
	intersect         "INTERSECT"
	interval          "INTERVAL"
	into              "INTO"
	is                "IS"
	iterate           "ITERATE"
	join              "JOIN"
	key               "KEY"
	keys              "KEYS"
	kill              "KILL"
	lag               "LAG"
	lastValue         "LAST_VALUE"
	lead              "LEAD"
	leading           "LEADING"
	leave             "LEAVE"
	left              "LEFT"
	/* JOIN 片新增：TiDB v8.5 语法没有 LATERAL（聚合/JOIN 剩余片复核：
	   parser.y 全文 grep LATERAL 零命中）；本 token 仅用于把 `LATERAL (…)`
	   派生表显式拒绝（MySQL 8 里 LATERAL 是保留字）。 */
	lateral           "LATERAL"
	/* 普通函数片：SQL 标准 `FILTER (WHERE …)` 在 TiDB/MySQL 语法里没有产生式。
	   本 token 只在词法器看到 `FILTER (` 时产出，供 `SimpleExpr` 的显式拒绝
	   臂使用；裸 `filter` 列名仍是 `identifier`。 */
	filterKwd         "FILTER"
	like              "LIKE"
	limit             "LIMIT"
	linear            "LINEAR"
	lines             "LINES"
	load              "LOAD"
	localTime         "LOCALTIME"
	localTs           "LOCALTIMESTAMP"
	lock              "LOCK"
	long              "LONG"
	longblobType      "LONGBLOB"
	longtextType      "LONGTEXT"
	lowPriority       "LOW_PRIORITY"
	match             "MATCH"
	maxValue          "MAXVALUE"
	mediumblobType    "MEDIUMBLOB"
	mediumIntType     "MEDIUMINT"
	mediumtextType    "MEDIUMTEXT"
	middleIntType     "MIDDLEINT"
	minuteMicrosecond "MINUTE_MICROSECOND"
	minuteSecond      "MINUTE_SECOND"
	mod               "MOD"
	natural           "NATURAL"
	not               "NOT"
	noWriteToBinLog   "NO_WRITE_TO_BINLOG"
	nthValue          "NTH_VALUE"
	ntile             "NTILE"
	null              "NULL"
	numericType       "NUMERIC"
	of                "OF"
	on                "ON"
	optimize          "OPTIMIZE"
	option            "OPTION"
	optionally        "OPTIONALLY"
	or                "OR"
	order             "ORDER"
	out               "OUT"
	outer             "OUTER"
	outfile           "OUTFILE"
	dumpfile          "DUMPFILE"
	over              "OVER"
	partition         "PARTITION"
	percentRank       "PERCENT_RANK"
	precisionType     "PRECISION"
	primary           "PRIMARY"
	procedure         "PROCEDURE"
	rangeKwd          "RANGE"
	rank              "RANK"
	read              "READ"
	realType          "REAL"
	recursive         "RECURSIVE"
	references        "REFERENCES"
	regexpKwd         "REGEXP"
	release           "RELEASE"
	rename            "RENAME"
	repeat            "REPEAT"
	replace           "REPLACE"
	require           "REQUIRE"
	restrict          "RESTRICT"
	revoke            "REVOKE"
	right             "RIGHT"
	rlike             "RLIKE"
	row               "ROW"
	rows              "ROWS"
	rowNumber         "ROW_NUMBER"
	secondMicrosecond "SECOND_MICROSECOND"
	selectKwd         "SELECT"
	set               "SET"
	show              "SHOW"
	smallIntType      "SMALLINT"
	spatial           "SPATIAL"
	sql               "SQL"
	sqlexception      "SQLEXCEPTION"
	sqlstate          "SQLSTATE"
	sqlwarning        "SQLWARNING"
	sqlBigResult      "SQL_BIG_RESULT"
	sqlCalcFoundRows  "SQL_CALC_FOUND_ROWS"
	sqlSmallResult    "SQL_SMALL_RESULT"
	ssl               "SSL"
	starting          "STARTING"
	stored            "STORED"
	straightJoin      "STRAIGHT_JOIN"
	tableKwd          "TABLE"
	tableSample       "TABLESAMPLE"
	terminated        "TERMINATED"
	then              "THEN"
	tidbCurrentTSO    "TIDB_CURRENT_TSO"
	tinyblobType      "TINYBLOB"
	tinyIntType       "TINYINT"
	tinytextType      "TINYTEXT"
	to                "TO"
	trailing          "TRAILING"
	trigger           "TRIGGER"
	trueKwd           "TRUE"
	union             "UNION"
	unique            "UNIQUE"
	unlock            "UNLOCK"
	unsigned          "UNSIGNED"
	until             "UNTIL"
	update            "UPDATE"
	usage             "USAGE"
	use               "USE"
	using             "USING"
	utcDate           "UTC_DATE"
	utcTime           "UTC_TIME"
	utcTimestamp      "UTC_TIMESTAMP"
	values            "VALUES"
	varbinaryType     "VARBINARY"
	varcharType       "VARCHAR"
	varcharacter      "VARCHARACTER"
	varying           "VARYING"
	virtual           "VIRTUAL"
	when              "WHEN"
	where             "WHERE"
	while             "WHILE"
	window            "WINDOW"
	with              "WITH"
	write             "WRITE"
	xor               "XOR"
	yearMonth         "YEAR_MONTH"
	zerofill          "ZEROFILL"

	/* The following tokens belong to UnReservedKeyword. Notice: make sure these tokens are contained in UnReservedKeyword. */
	account               "ACCOUNT"
	action                "ACTION"
	advise                "ADVISE"
	after                 "AFTER"
	against               "AGAINST"
	ago                   "AGO"
	algorithm             "ALGORITHM"
	always                "ALWAYS"
	any                   "ANY"
	apply                 "APPLY"
	ascii                 "ASCII"
	attribute             "ATTRIBUTE"
	attributes            "ATTRIBUTES"
	autoIdCache           "AUTO_ID_CACHE"
	autoIncrement         "AUTO_INCREMENT"
	autoRandom            "AUTO_RANDOM"
	autoRandomBase        "AUTO_RANDOM_BASE"
	avg                   "AVG"
	avgRowLength          "AVG_ROW_LENGTH"
	backend               "BACKEND"
	backup                "BACKUP"
	backups               "BACKUPS"
	bdr                   "BDR"
	begin                 "BEGIN"
	bernoulli             "BERNOULLI"
	binding               "BINDING"
	bindings              "BINDINGS"
	bindingCache          "BINDING_CACHE"
	binlog                "BINLOG"
	bitType               "BIT"
	block                 "BLOCK"
	boolType              "BOOL"
	booleanType           "BOOLEAN"
	btree                 "BTREE"
	byteType              "BYTE"
	cache                 "CACHE"
	calibrate             "CALIBRATE"
	capture               "CAPTURE"
	cascaded              "CASCADED"
	causal                "CAUSAL"
	chain                 "CHAIN"
	charsetKwd            "CHARSET"
	checkpoint            "CHECKPOINT"
	checksum              "CHECKSUM"
	checksumConcurrency   "CHECKSUM_CONCURRENCY"
	cipher                "CIPHER"
	cleanup               "CLEANUP"
	client                "CLIENT"
	clientErrorsSummary   "CLIENT_ERRORS_SUMMARY"
	close                 "CLOSE"
	cluster               "CLUSTER"
	clustered             "CLUSTERED"
	coalesce              "COALESCE"
	collation             "COLLATION"
	columns               "COLUMNS"
	columnFormat          "COLUMN_FORMAT"
	comment               "COMMENT"
	commit                "COMMIT"
	committed             "COMMITTED"
	compact               "COMPACT"
	compressed            "COMPRESSED"
	compression           "COMPRESSION"
	compressionLevel      "COMPRESSION_LEVEL"
	compressionType       "COMPRESSION_TYPE"
	concurrency           "CONCURRENCY"
	config                "CONFIG"
	connection            "CONNECTION"
	consistency           "CONSISTENCY"
	consistent            "CONSISTENT"
	context               "CONTEXT"
	cpu                   "CPU"
	csvBackslashEscape    "CSV_BACKSLASH_ESCAPE"
	csvDelimiter          "CSV_DELIMITER"
	csvHeader             "CSV_HEADER"
	csvNotNull            "CSV_NOT_NULL"
	csvNull               "CSV_NULL"
	csvSeparator          "CSV_SEPARATOR"
	csvTrimLastSeparators "CSV_TRIM_LAST_SEPARATORS"
	current               "CURRENT"
	cycle                 "CYCLE"
	data                  "DATA"
	dateType              "DATE"
	datetimeType          "DATETIME"
	day                   "DAY"
	deallocate            "DEALLOCATE"
	declare               "DECLARE"
	definer               "DEFINER"
	delayKeyWrite         "DELAY_KEY_WRITE"
	digest                "DIGEST"
	directory             "DIRECTORY"
	disable               "DISABLE"
	disabled              "DISABLED"
	discard               "DISCARD"
	disk                  "DISK"
	do                    "DO"
	duplicate             "DUPLICATE"
	dynamic               "DYNAMIC"
	enable                "ENABLE"
	enabled               "ENABLED"
	encryption            "ENCRYPTION"
	encryptionKeyFile     "ENCRYPTION_KEYFILE"
	encryptionMethod      "ENCRYPTION_METHOD"
	end                   "END"
	enforced              "ENFORCED"
	engine                "ENGINE"
	engines               "ENGINES"
	enum                  "ENUM"
	errorKwd              "ERROR"
	identSQLErrors        "ERRORS"
	escape                "ESCAPE"
	event                 "EVENT"
	events                "EVENTS"
	evolve                "EVOLVE"
	exchange              "EXCHANGE"
	exclusive             "EXCLUSIVE"
	execute               "EXECUTE"
	expansion             "EXPANSION"
	expire                "EXPIRE"
	extended              "EXTENDED"
	failedLoginAttempts   "FAILED_LOGIN_ATTEMPTS"
	faultsSym             "FAULTS"
	fields                "FIELDS"
	file                  "FILE"
	first                 "FIRST"
	fixed                 "FIXED"
	flush                 "FLUSH"
	following             "FOLLOWING"
	format                "FORMAT"
	found                 "FOUND"
	full                  "FULL"
	function              "FUNCTION"
	general               "GENERAL"
	global                "GLOBAL"
	grants                "GRANTS"
	handler               "HANDLER"
	hash                  "HASH"
	help                  "HELP"
	histogram             "HISTOGRAM"
	history               "HISTORY"
	hosts                 "HOSTS"
	hour                  "HOUR"
	hypo                  "HYPO"
	identified            "IDENTIFIED"
	ignoreStats           "IGNORE_STATS"
	importKwd             "IMPORT"
	imports               "IMPORTS"
	increment             "INCREMENT"
	incremental           "INCREMENTAL"
	indexes               "INDEXES"
	insertMethod          "INSERT_METHOD"
	instance              "INSTANCE"
	invisible             "INVISIBLE"
	invoker               "INVOKER"
	io                    "IO"
	ipc                   "IPC"
	isolation             "ISOLATION"
	issuer                "ISSUER"
	jsonType              "JSON"
	keyBlockSize          "KEY_BLOCK_SIZE"
	labels                "LABELS"
	language              "LANGUAGE"
	last                  "LAST"
	lastval               "LASTVAL"
	lastBackup            "LAST_BACKUP"
	less                  "LESS"
	level                 "LEVEL"
	list                  "LIST"
	loadStats             "LOAD_STATS"
	local                 "LOCAL"
	location              "LOCATION"
	locked                "LOCKED"
	logs                  "LOGS"
	master                "MASTER"
	maxConnectionsPerHour "MAX_CONNECTIONS_PER_HOUR"
	max_idxnum            "MAX_IDXNUM"
	max_minutes           "MAX_MINUTES"
	maxQueriesPerHour     "MAX_QUERIES_PER_HOUR"
	maxRows               "MAX_ROWS"
	maxUpdatesPerHour     "MAX_UPDATES_PER_HOUR"
	maxUserConnections    "MAX_USER_CONNECTIONS"
	mb                    "MB"
	member                "MEMBER"
	memory                "MEMORY"
	merge                 "MERGE"
	microsecond           "MICROSECOND"
	minute                "MINUTE"
	minValue              "MINVALUE"
	minRows               "MIN_ROWS"
	mode                  "MODE"
	modify                "MODIFY"
	month                 "MONTH"
	names                 "NAMES"
	national              "NATIONAL"
	ncharType             "NCHAR"
	never                 "NEVER"
	next                  "NEXT"
	nextval               "NEXTVAL"
	no                    "NO"
	nocache               "NOCACHE"
	nocycle               "NOCYCLE"
	nodegroup             "NODEGROUP"
	nomaxvalue            "NOMAXVALUE"
	nominvalue            "NOMINVALUE"
	nonclustered          "NONCLUSTERED"
	none                  "NONE"
	nowait                "NOWAIT"
	nulls                 "NULLS"
	nvarcharType          "NVARCHAR"
	off                   "OFF"
	offset                "OFFSET"
	oltpReadOnly          "OLTP_READ_ONLY"
	oltpReadWrite         "OLTP_READ_WRITE"
	oltpWriteOnly         "OLTP_WRITE_ONLY"
	online                "ONLINE"
	only                  "ONLY"
	onDuplicate           "ON_DUPLICATE"
	open                  "OPEN"
	optional              "OPTIONAL"
	packKeys              "PACK_KEYS"
	pageSym               "PAGE"
	parser                "PARSER"
	partial               "PARTIAL"
	partitioning          "PARTITIONING"
	partitions            "PARTITIONS"
	password              "PASSWORD"
	passwordLockTime      "PASSWORD_LOCK_TIME"
	pause                 "PAUSE"
	percent               "PERCENT"
	per_db                "PER_DB"
	per_table             "PER_TABLE"
	pipesAsOr
	plugins               "PLUGINS"
	point                 "POINT"
	geometryType          "GEOMETRY"
	linestringType        "LINESTRING"
	polygonType           "POLYGON"
	multipointType        "MULTIPOINT"
	multilinestringType   "MULTILINESTRING"
	multipolygonType      "MULTIPOLYGON"
	geometrycollectionType "GEOMETRYCOLLECTION"
	returnKwd             "RETURN"
	returnsKwd            "RETURNS"
	beforeKwd             "BEFORE"
	eachKwd               "EACH"
	policy                "POLICY"
	preceding             "PRECEDING"
	prepare               "PREPARE"
	preserve              "PRESERVE"
	preSplitRegions       "PRE_SPLIT_REGIONS"
	privileges            "PRIVILEGES"
	process               "PROCESS"
	processlist           "PROCESSLIST"
	profile               "PROFILE"
	profiles              "PROFILES"
	proxy                 "PROXY"
	purge                 "PURGE"
	quarter               "QUARTER"
	queries               "QUERIES"
	query                 "QUERY"
	quick                 "QUICK"
	rateLimit             "RATE_LIMIT"
	rebuild               "REBUILD"
	recommend             "RECOMMEND"
	recover               "RECOVER"
	redundant             "REDUNDANT"
	reload                "RELOAD"
	remove                "REMOVE"
	reorganize            "REORGANIZE"
	repair                "REPAIR"
	repeatable            "REPEATABLE"
	replica               "REPLICA"
	replicas              "REPLICAS"
	replication           "REPLICATION"
	required              "REQUIRED"
	resource              "RESOURCE"
	respect               "RESPECT"
	restart               "RESTART"
	restore               "RESTORE"
	restores              "RESTORES"
	resume                "RESUME"
	reuse                 "REUSE"
	reverse               "REVERSE"
	role                  "ROLE"
	rollback              "ROLLBACK"
	rollup                "ROLLUP"
	routine               "ROUTINE"
	rowCount              "ROW_COUNT"
	rowFormat             "ROW_FORMAT"
	rtree                 "RTREE"
	san                   "SAN"
	savepoint             "SAVEPOINT"
	second                "SECOND"
	secondary             "SECONDARY"
	secondaryEngine       "SECONDARY_ENGINE"
	secondaryLoad         "SECONDARY_LOAD"
	secondaryUnload       "SECONDARY_UNLOAD"
	security              "SECURITY"
	sendCredentialsToTiKV "SEND_CREDENTIALS_TO_TIKV"
	separator             "SEPARATOR"
	sequence              "SEQUENCE"
	serial                "SERIAL"
	serializable          "SERIALIZABLE"
	session               "SESSION"
	setval                "SETVAL"
	shardRowIDBits        "SHARD_ROW_ID_BITS"
	share                 "SHARE"
	shared                "SHARED"
	shutdown              "SHUTDOWN"
	signed                "SIGNED"
	simple                "SIMPLE"
	skip                  "SKIP"
	skipSchemaFiles       "SKIP_SCHEMA_FILES"
	slave                 "SLAVE"
	slow                  "SLOW"
	snapshot              "SNAPSHOT"
	some                  "SOME"
	source                "SOURCE"
	sqlBufferResult       "SQL_BUFFER_RESULT"
	sqlCache              "SQL_CACHE"
	sqlNoCache            "SQL_NO_CACHE"
	sqlTsiDay             "SQL_TSI_DAY"
	sqlTsiHour            "SQL_TSI_HOUR"
	sqlTsiMinute          "SQL_TSI_MINUTE"
	sqlTsiMonth           "SQL_TSI_MONTH"
	sqlTsiQuarter         "SQL_TSI_QUARTER"
	sqlTsiSecond          "SQL_TSI_SECOND"
	sqlTsiWeek            "SQL_TSI_WEEK"
	sqlTsiYear            "SQL_TSI_YEAR"
	start                 "START"
	statsAutoRecalc       "STATS_AUTO_RECALC"
	statsColChoice        "STATS_COL_CHOICE"
	statsColList          "STATS_COL_LIST"
	statsOptions          "STATS_OPTIONS"
	statsPersistent       "STATS_PERSISTENT"
	statsSamplePages      "STATS_SAMPLE_PAGES"
	statsSampleRate       "STATS_SAMPLE_RATE"
	status                "STATUS"
	storage               "STORAGE"
	strictFormat          "STRICT_FORMAT"
	subject               "SUBJECT"
	subpartition          "SUBPARTITION"
	subpartitions         "SUBPARTITIONS"
	super                 "SUPER"
	swaps                 "SWAPS"
	switchesSym           "SWITCHES"
	system                "SYSTEM"
	systemTime            "SYSTEM_TIME"
	tables                "TABLES"
	tablespace            "TABLESPACE"
	tableChecksum         "TABLE_CHECKSUM"
	temporary             "TEMPORARY"
	temptable             "TEMPTABLE"
	textType              "TEXT"
	than                  "THAN"
	tikvImporter          "TIKV_IMPORTER"
	timeType              "TIME"
	timestampType         "TIMESTAMP"
	tokenIssuer           "TOKEN_ISSUER"
	tpcc                  "TPCC"
	tpch10                "TPCH_10"
	trace                 "TRACE"
	traditional           "TRADITIONAL"
	transaction           "TRANSACTION"
	triggers              "TRIGGERS"
	truncate              "TRUNCATE"
	tsoType               "TSO"
	ttl                   "TTL"
	ttlEnable             "TTL_ENABLE"
	ttlJobInterval        "TTL_JOB_INTERVAL"
	tp                    "TYPE"
	unbounded             "UNBOUNDED"
	uncommitted           "UNCOMMITTED"
	undefined             "UNDEFINED"
	unicodeSym            "UNICODE"
	unknown               "UNKNOWN"
	unset                 "UNSET"
	user                  "USER"
	validation            "VALIDATION"
	value                 "VALUE"
	variables             "VARIABLES"
	vectorType            "VECTOR"
	view                  "VIEW"
	visible               "VISIBLE"
	wait                  "WAIT"
	waitTiflashReady      "WAIT_TIFLASH_READY"
	warnings              "WARNINGS"
	week                  "WEEK"
	weightString          "WEIGHT_STRING"
	without               "WITHOUT"
	withSysTable          "WITH_SYS_TABLE"
	workload              "WORKLOAD"
	x509                  "X509"
	yearType              "YEAR"

	/* The following tokens belong to NotKeywordToken. Notice: make sure these tokens are contained in NotKeywordToken. */
	addDate               "ADDDATE"
	approxCountDistinct   "APPROX_COUNT_DISTINCT"
	approxPercentile      "APPROX_PERCENTILE"
	background            "BACKGROUND"
	bitAnd                "BIT_AND"
	bitOr                 "BIT_OR"
	bitXor                "BIT_XOR"
	bound                 "BOUND"
	br                    "BR"
	briefType             "BRIEF"
	burstable             "BURSTABLE"
	cast                  "CAST"
	constraints           "CONSTRAINTS"
	cooldown              "COOLDOWN"
	copyKwd               "COPY"
	curDate               "CURDATE"
	curTime               "CURTIME"
	dateAdd               "DATE_ADD"
	dateSub               "DATE_SUB"
	defined               "DEFINED"
	dotType               "DOT"
	dryRun                "DRYRUN"
	dump                  "DUMP"
	endTime               "END_TIME"
	exact                 "EXACT"
	execElapsed           "EXEC_ELAPSED"
	exprPushdownBlacklist "EXPR_PUSHDOWN_BLACKLIST"
	extract               "EXTRACT"
	flashback             "FLASHBACK"
	follower              "FOLLOWER"
	followerConstraints   "FOLLOWER_CONSTRAINTS"
	followers             "FOLLOWERS"
	fullBackupStorage     "FULL_BACKUP_STORAGE"
	gcTTL                 "GC_TTL"
	getFormat             "GET_FORMAT"
	groupConcat           "GROUP_CONCAT"
	high                  "HIGH"
	inplace               "INPLACE"
	instant               "INSTANT"
	internal              "INTERNAL"
	ioReadBandwidth       "IO_READ_BANDWIDTH"
	ioWriteBandwidth      "IO_WRITE_BANDWIDTH"
	jsonArrayagg          "JSON_ARRAYAGG"
	jsonObjectAgg         "JSON_OBJECTAGG"
	leader                "LEADER"
	leaderConstraints     "LEADER_CONSTRAINTS"
	learner               "LEARNER"
	learnerConstraints    "LEARNER_CONSTRAINTS"
	learners              "LEARNERS"
	log                   "LOG"
	low                   "LOW"
	max                   "MAX"
	medium                "MEDIUM"
	metadata              "METADATA"
	min                   "MIN"
	hnsw                  "HNSW"
	next_row_id           "NEXT_ROW_ID"
	now                   "NOW"
	optRuleBlacklist      "OPT_RULE_BLACKLIST"
	placement             "PLACEMENT"
	planCache             "PLAN_CACHE"
	plan                  "PLAN"
	position              "POSITION"
	predicate             "PREDICATE"
	primaryRegion         "PRIMARY_REGION"
	priority              "PRIORITY"
	processedKeys         "PROCESSED_KEYS"
	queryLimit            "QUERY_LIMIT"
	recent                "RECENT"
	replayer              "REPLAYER"
	restoredTS            "RESTORED_TS"
	ru                    "RU"
	running               "RUNNING"
	ruRate                "RU_PER_SEC"
	s3                    "S3"
	schedule              "SCHEDULE"
	similar               "SIMILAR"
	staleness             "STALENESS"
	startTime             "START_TIME"
	startTS               "START_TS"
	stddev                "STDDEV"
	stddevPop             "STDDEV_POP"
	stddevSamp            "STDDEV_SAMP"
	std                   "STD"
	stop                  "STOP"
	strict                "STRICT"
	strong                "STRONG"
	subDate               "SUBDATE"
	substring             "SUBSTRING"
	sum                   "SUM"
	survivalPreferences   "SURVIVAL_PREFERENCES"
	switchGroup           "SWITCH_GROUP"
	target                "TARGET"
	taskTypes             "TASK_TYPES"
	tidbJson              "TIDB_JSON"
	timeDuration          "DURATION"
	timestampAdd          "TIMESTAMPADD"
	timestampDiff         "TIMESTAMPDIFF"
	tls                   "TLS"
	tokudbDefault         "TOKUDB_DEFAULT"
	tokudbFast            "TOKUDB_FAST"
	tokudbLzma            "TOKUDB_LZMA"
	tokudbQuickLZ         "TOKUDB_QUICKLZ"
	tokudbSmall           "TOKUDB_SMALL"
	tokudbSnappy          "TOKUDB_SNAPPY"
	tokudbUncompressed    "TOKUDB_UNCOMPRESSED"
	tokudbZlib            "TOKUDB_ZLIB"
	tokudbZstd            "TOKUDB_ZSTD"
	top                   "TOP"
	trim                  "TRIM"
	trueCardCost          "TRUE_CARD_COST"
	unlimited             "UNLIMITED"
	untilTS               "UNTIL_TS"
	utilizationLimit      "UTILIZATION_LIMIT"
	variance              "VARIANCE"
	varPop                "VAR_POP"
	varSamp               "VAR_SAMP"
	verboseType           "VERBOSE"
	voterConstraints      "VOTER_CONSTRAINTS"
	voters                "VOTERS"
	voter                 "VOTER"
	watch                 "WATCH"

	/* The following tokens belong to TiDBKeyword. Notice: make sure these tokens are contained in TiDBKeyword. */
	admin                      "ADMIN"
	batch                      "BATCH"
	buckets                    "BUCKETS"
	builtinApproxCountDistinct
	builtinApproxPercentile
	builtinBitAnd
	builtinBitOr
	builtinBitXor
	builtinCast
	builtinCount
	builtinCurDate
	builtinCurTime
	builtinDateAdd
	builtinDateSub
	builtinExtract
	builtinGroupConcat
	builtinMax
	builtinMin
	builtinNow
	builtinPosition
	builtins                   "BUILTINS"
	builtinStddevPop
	builtinStddevSamp
	builtinSubstring
	builtinSum
	builtinSysDate
	builtinTranslate
	builtinTrim
	builtinUser
	builtinVarPop
	builtinVarSamp
	cancel                     "CANCEL"
	cardinality                "CARDINALITY"
	cmSketch                   "CMSKETCH"
	columnStatsUsage           "COLUMN_STATS_USAGE"
	correlation                "CORRELATION"
	ddl                        "DDL"
	dependency                 "DEPENDENCY"
	depth                      "DEPTH"
	dry                        "DRY"
	histogramsInFlight         "HISTOGRAMS_IN_FLIGHT"
	job                        "JOB"
	jobs                       "JOBS"
	nodeID                     "NODE_ID"
	nodeState                  "NODE_STATE"
	optimistic                 "OPTIMISTIC"
	pessimistic                "PESSIMISTIC"
	region                     "REGION"
	regions                    "REGIONS"
	reset                      "RESET"
	run                        "RUN"
	sampleRate                 "SAMPLERATE"
	samples                    "SAMPLES"
	sessionStates              "SESSION_STATES"
	split                      "SPLIT"
	statistics                 "STATISTICS"
	stats                      "STATS"
	statsBuckets               "STATS_BUCKETS"
	statsExtended              "STATS_EXTENDED"
	statsHealthy               "STATS_HEALTHY"
	statsHistograms            "STATS_HISTOGRAMS"
	statsLocked                "STATS_LOCKED"
	statsMeta                  "STATS_META"
	statsTopN                  "STATS_TOPN"
	tidb                       "TIDB"
	tiFlash                    "TIFLASH"
	topn                       "TOPN"
	width                      "WIDTH"
	// 片 40：utility/管理/事务关键字（token 名取上游风格；除 OPTIMIZER_COSTS
	// 外均为 MySQL 26.10 非保留字，见 UnReservedKeyword 规则）。
	work                       "WORK"
	relay                      "RELAY"
	channel                    "CHANNEL"
	optimizerCosts             "OPTIMIZER_COSTS"
	userResources              "USER_RESOURCES"
	fast                       "FAST"
	changed                    "CHANGED"
	upgrade                    "UPGRADE"
	export                     "EXPORT"

%token	<item>

	/*yy:token "1.%d"   */
	floatLit "floating-point literal"

	/*yy:token "1.%d"   */
	decLit "decimal literal"

	/*yy:token "%d"     */
	intLit "integer literal"

	/*yy:token "%x"     */
	hexLit "hexadecimal literal"

	/*yy:token "%b"     */
	bitLit       "bit literal"
	andnot       "&^"
	assignmentEq ":="
	eq           "="
	ge           ">="
	le           "<="
	jss          "->"
	juss         "->>"
	lsh          "<<"
	neq          "!="
	neqSynonym   "<>"
	nulleq       "<=>"
	paramMarker  "?"
	rsh          ">>"

%token not2
%type	<expr>
	Expression                      "expression"
	MaxValueOrExpression            "maxvalue or expression"
	DefaultOrExpression             "default or expression"
	BoolPri                         "boolean primary expression"
	ExprOrDefault                   "expression or default"
	PredicateExpr                   "Predicate expression factor"
	SetExpr                         "Set variable statement value's expression"
	BitExpr                         "bit expression"
	SimpleExpr                      "simple expression"
	SimpleIdent                     "Simple Identifier expression"
	SumExpr                         "aggregate functions"
	FunctionCallGeneric             "Function call with Identifier"
	FunctionCallKeyword             "Function call with keyword as function name"
	FunctionCallNonKeyword          "Function call with nonkeyword as function name"
	Literal                         "literal value"
	Variable                        "User or system variable"
	SystemVariable                  "System defined variable name"
	UserVariable                    "User defined variable name"
	SubSelect                       "Sub Select"
	StringLiteral                   "text literal"
	ExpressionOpt                   "Optional expression"
	SignedLiteral                   "Literal or NumLiteral with sign"
	DefaultValueExpr                "DefaultValueExpr(Now or Signed Literal)"
	NowSymOptionFraction            "NowSym with optional fraction part"
	NowSymOptionFractionParentheses "NowSym with optional fraction part within potential parentheses"
	CharsetNameOrDefault            "Character set name or default"
	NextValueForSequenceParentheses "Default nextval expression within potential parentheses"
	NextValueForSequence            "Default nextval expression"
	BuiltinFunction                 "Default builtin functions for columns"
	FunctionNameSequence            "Function with sequence function call"
	WindowFuncCall                  "WINDOW function call"
	RepeatableOpt                   "Repeatable optional in sample clause"
	ProcedureCall                   "Procedure call with Identifier or identifier"
	LikeOrIlikeEscapeOpt            "like or ilike escape option"

%type	<statement>
	AdminStmt                  "Check table statement or show ddl statement"
	AlterDatabaseStmt          "Alter database statement"
	AlterTableStmt             "Alter table statement"
	AlterUserStmt              "Alter user statement"
	AlterInstanceStmt          "Alter instance statement"
	AlterRangeStmt             "Alter data range configuration statement"
	AlterPolicyStmt            "Alter Placement Policy statement"
	AlterResourceGroupStmt     "Alter Resource Group statement"
	AlterSequenceStmt          "Alter sequence statement"
	AnalyzeTableStmt           "Analyze table statement"
	CheckTableStmt             "CHECK TABLES statement"
	BeginTransactionStmt       "BEGIN TRANSACTION statement"
	BinlogStmt                 "Binlog base64 statement"
	BRIEStmt                   "BACKUP or RESTORE statement"
	CalibrateResourceStmt      "CALIBRATE RESOURCE statement"
	CommitStmt                 "COMMIT statement"
	CreateTableStmt            "CREATE TABLE statement"
	CreateViewStmt             "CREATE VIEW  statement"
	CreateUserStmt             "CREATE User statement"
	CreateRoleStmt             "CREATE Role statement"
	CreateDatabaseStmt         "Create Database Statement"
	CreateIndexStmt            "CREATE INDEX statement"
	CreateBindingStmt          "CREATE BINDING statement"
	CreatePolicyStmt           "CREATE PLACEMENT POLICY statement"
	CreateProcedureStmt        "CREATE PROCEDURE statement"
	CreateFunctionStmt         "CREATE FUNCTION statement"
	DropFunctionStmt           "DROP FUNCTION statement"
	CreateTriggerStmt          "CREATE TRIGGER statement"
	AddQueryWatchStmt          "ADD QUERY WATCH statement"
	CreateResourceGroupStmt    "CREATE RESOURCE GROUP statement"
	CreateSequenceStmt         "CREATE SEQUENCE statement"
	CreateStatisticsStmt       "CREATE STATISTICS statement"
	DoStmt                     "Do statement"
	DropDatabaseStmt           "DROP DATABASE statement"
	DropIndexStmt              "DROP INDEX statement"
	DropProcedureStmt          "DROP PROCEDURE statement"
	DropQueryWatchStmt         "DROP QUERY WATCH statement"
	DropResourceGroupStmt      "DROP RESOURCE GROUP statement"
	DropStatisticsStmt         "DROP STATISTICS statement"
	DropStatsStmt              "DROP STATS statement"
	DropTableStmt              "DROP TABLE statement"
	DropSequenceStmt           "DROP SEQUENCE statement"
	DropUserStmt               "DROP USER"
	DropRoleStmt               "DROP ROLE"
	DropViewStmt               "DROP VIEW statement"
	DropBindingStmt            "DROP BINDING  statement"
	DropPolicyStmt             "DROP PLACEMENT POLICY statement"
	DeallocateStmt             "Deallocate prepared statement"
	DeleteFromStmt             "DELETE FROM statement"
	DeleteWithoutUsingStmt     "Normal DELETE statement"
	DeleteWithUsingStmt        "DELETE USING statement"
	EmptyStmt                  "empty statement"
	ExecuteStmt                "Execute statement"
	ExplainStmt                "EXPLAIN statement"
	ExplainableStmt            "explainable statement"
	FlushStmt                  "Flush statement"
	FlashbackTableStmt         "Flashback table statement"
	FlashbackToTimestampStmt   "Flashback cluster statement"
	FlashbackDatabaseStmt      "Flashback Database statement"
	GrantStmt                  "Grant statement"
	GrantProxyStmt             "Grant proxy statement"
	GrantRoleStmt              "Grant role statement"
	InsertIntoStmt             "INSERT INTO statement"
	CallStmt                   "CALL statement"
	ImportIntoStmt             "IMPORT INTO statement"
	ImportFromSelectStmt       "SELECT statement of IMPORT INTO"
	KillStmt                   "Kill statement"
	LoadDataStmt               "Load data statement"
	LoadStatsStmt              "Load statistic statement"
	LockStatsStmt              "Lock statistic statement"
	UnlockStatsStmt            "Unlock statistic statement"
	LockTablesStmt             "Lock tables statement"
	NonTransactionalDMLStmt    "Non-transactional DML statement"
	OptimizeTableStmt          "OPTIMIZE statement"
	PlanReplayerStmt           "Plan replayer statement"
	PreparedStmt               "PreparedStmt"
	ProcedureProcStmt          "The entrance of procedure statements which contains all kinds of statements in procedure"
	ProcedureStatementStmt     "The normal statements in procedure, such as dml, select, set ..."
	SelectStmt                 "SELECT statement"
	SelectStmtWithClause       "common table expression SELECT statement"
	RenameTableStmt            "rename table statement"
	RenameUserStmt             "rename user statement"
	ReplaceIntoStmt            "REPLACE INTO statement"
	RecoverTableStmt           "recover table statement"
	RevokeStmt                 "Revoke statement"
	RevokeRoleStmt             "Revoke role statement"
	RollbackStmt               "ROLLBACK statement"
	ReleaseSavepointStmt       "RELEASE SAVEPOINT statement"
	SavepointStmt              "SAVEPOINT statement"
	SplitRegionStmt            "Split index region statement"
	SetStmt                    "Set variable statement"
	SetBindingStmt             "Set binding statement"
	SetRoleStmt                "Set active role statement"
	SetDefaultRoleStmt         "Set default statement for some user"
	ShowStmt                   "Show engines/databases/tables/user/columns/warnings/status statement"
	Statement                  "statement"
	TraceStmt                  "TRACE statement"
	TraceableStmt              "traceable statement"
	TruncateTableStmt          "TRUNCATE TABLE statement"
	UnlockTablesStmt           "Unlock tables statement"
	UpdateStmt                 "UPDATE statement"
	SetOprStmt                 "Union/Except/Intersect select statement"
	SetOprStmtWithLimitOrderBy "Union/Except/Intersect select statement with limit and order by"
	SetOprStmtWoutLimitOrderBy "Union/Except/Intersect select statement without limit and order by"
	UseStmt                    "USE statement"
	ShutdownStmt               "SHUTDOWN statement"
	RestartStmt                "RESTART statement"
	RecommendIndexStmt         "RECOMMEND INDEX statement"
	CreateViewSelectOpt        "Select/Union/Except/Intersect statement in CREATE VIEW ... AS SELECT"
	BindableStmt               "Statement that can be created binding on"
	UpdateStmtNoWith           "Update statement without CTE clause"
	HelpStmt                   "HELP statement"
	ShardableStmt              "Shardable statement that can be used in non-transactional DMLs"
	CancelImportStmt           "CANCEL IMPORT JOB statement"
	ProcedureUnlabeledBlock    "The statement block without label in procedure"
	ProcedureBlockContent      "The statement block in procedure expressed with 'Begin ... End'"
	SimpleWhenThen             "Procedure case when then"
	SearchWhenThen             "Procedure search when then"
	ProcedureIfstmt            "The if statement in procedure, expressed by if ... elseif .. else ... end if"
	procedurceElseIfs          "The else block in procedure, expressed by elseif or else or nil"
	ProcedureIf                "The if block in procedure, expressed by expr then statement procedurceElseIfs"
	ProcedureUnlabelLoopBlock  "The loop block without label in procedure "
	ProcedureUnlabelLoopStmt   "The loop statement in procedure, expressed by repeat/do while/loop"
	ProcedureCaseStmt          "Case statement in procedure, expressed by `case ... when.. then ..`"
	ProcedureSimpleCase        "The simpe case statement in procedure, expressed by `case expr when expr then statement ... end case`"
	ProcedureSearchedCase      "The searched case statement in procedure, expressed by `case when expr then statement ... end case`"
	ProcedureCursorSelectStmt  "The select stmt can used in procedure cursor."
	ProcedureOpenCur           "The open cursor statement in procedure, expressed by `open ...`"
	ProcedureCloseCur          "The close cursor statement in procedure, expressed by `close ...`"
	ProcedureFetchInto         "The fetch into statement in procedure, expressed by `fetch ... into ...`"
	ProcedureHcond             "The handler value statement in procedure, expressed by condition_value"
	ProcedurceCond             "The handler code statement in procedure, expressed by code error num or `sqlstate ...`"
	ProcedureLabeledBlock      "The statement block with label in procedure"
	ProcedurelabeledLoopStmt   "The loop block with label in procedure"
	ProcedureIterate           "The iterate statement in procedure, expressed by `iterate ...`"
	ProcedureLeave             "The leave statement in procedure, expressed by `leave ...`"

%type	<item>
	AdminShowSlow                          "Admin Show Slow statement"
	AdminStmtLimitOpt                      "Admin show ddl jobs limit option"
	AllOrPartitionNameList                 "All or partition name list"
	AlgorithmClause                        "Alter table algorithm"
	AlterJobOptionList                     "Alter job option list"
	AlterJobOption                         "Alter job option"
	AlterTableSpecSingleOpt                "Alter table single option"
	AlterTableSpec                         "Alter table specification"
	AlterTableSpecList                     "Alter table specification list"
	AlterTableSpecListOpt                  "Alter table specification list optional"
	AlterSequenceOption                    "Alter sequence option"
	AlterSequenceOptionList                "Alter sequence option list"
	ArrayKwdOpt                            "Array options"
	AnalyzeOption                          "Analyze option"
	AnalyzeOptionList                      "Analyze option list"
	AnalyzeOptionListOpt                   "Optional analyze option list"
	CheckTableOption                       "CHECK TABLE option"
	CheckTableOptionList                   "CHECK TABLE option list"
	TransactionCharacteristic              "transaction characteristic"
	TransactionCharacteristicList          "transaction characteristic list"
	ForExportOpt                           "FLUSH ... FOR EXPORT"
	ForChannelOpt                          "FLUSH ... FOR CHANNEL"
	WorkOpt                                "optional WORK"
	LockTableAliasOpt                      "optional LOCK TABLES alias"
	AnyOrAll                               "Any or All for subquery"
	Assignment                             "assignment"
	AssignmentList                         "assignment list"
	AuthOption                             "User auth option"
	AutoRandomOpt                          "Auto random option"
	Boolean                                "Boolean (0, 1, false, true)"
	BDRRole                                "BDR role (primary, secondary)"
	OptionalBraces                         "optional braces"
	CastType                               "Cast function target type"
	CharsetOpt                             "CHARACTER SET option in LOAD DATA"
	ColumnDef                              "table column definition"
	ColumnName                             "column name"
	ColumnNameOrUserVariable               "column name or user variable"
	ColumnNameList                         "column name list"
	ColumnNameOrUserVariableList           "column name or user variable list"
	ColumnList                             "column list"
	ColumnNameListOpt                      "column name list opt"
	IdentList                              "identifier list"
	IdentListWithParenOpt                  "column name list opt with parentheses"
	ColumnNameOrUserVarListOpt             "column name or user vairiabe list opt"
	ColumnNameOrUserVarListOptWithBrackets "column name or user variable list opt with brackets"
	ColumnSetValueList                     "insert statement set value by column name list"
	CompareOp                              "Compare opcode"
	ColumnOption                           "column definition option"
	ColumnOptionList                       "column definition option list"
	VirtualOrStored                        "indicate generated column is stored or not"
	ColumnOptionListOpt                    "optional column definition option list"
	CommonTableExpr                        "Common table expression"
	CompletionTypeWithinTransaction        "overwrite system variable completion_type within current transaction"
	ConnectionOption                       "single connection options"
	ConnectionOptionList                   "connection options for CREATE USER statement"
	ConnectionOptions                      "optional connection options for CREATE USER statement"
	Constraint                             "table constraint"
	ConstraintElem                         "table constraint element"
	ConstraintKeywordOpt                   "Constraint Keyword or empty"
	ConstraintVectorIndex                  "vector index"
	ConstraintWithVectorIndex              "table constraint with vector index"
	CreateSequenceOptionListOpt            "create sequence list opt"
	CreateTableOptionListOpt               "create table option list opt"
	CreateTableSelectOpt                   "Select/Union statement in CREATE TABLE ... SELECT"
	DatabaseOption                         "CREATE Database specification"
	DatabaseOptionList                     "CREATE Database specification list"
	DatabaseOptionListOpt                  "CREATE Database specification list opt"
	DistinctOpt                            "Explicit distinct option"
	DefaultFalseDistinctOpt                "Distinct option which defaults to false"
	DefaultTrueDistinctOpt                 "Distinct option which defaults to true"
	BuggyDefaultFalseDistinctOpt           "Distinct option which accepts DISTINCT ALL and defaults to false"
	RequireClause                          "Encrypted connections options"
	RequireClauseOpt                       "optional Encrypted connections options"
	EqOpt                                  "= or empty"
	EscapedTableRef                        "escaped table reference"
	ExpressionList                         "expression list"
	ExtendedPriv                           "Extended privileges like LOAD FROM S3 or dynamic privileges"
	MaxValueOrExpressionList               "maxvalue or expression list"
	DefaultOrExpressionList                "default or expression list"
	ExpressionListOpt                      "expression list opt"
	FetchFirstOpt                          "Fetch First/Next Option"
	FuncDatetimePrecListOpt                "Function datetime precision list opt"
	FuncDatetimePrecList                   "Function datetime precision list"
	Field                                  "field expression"
	Fields                                 "Fields clause"
	FieldList                              "field expression list"
	FlushOption                            "Flush option"
	ForceOpt                               "Force opt"
	InstanceOption                         "Instance option"
	FulltextSearchModifierOpt              "Fulltext modifier"
	PluginNameList                         "Plugin Name List"
	TableRefsClause                        "Table references clause"
	FieldItem                              "Field item for load data clause"
	FieldItemList                          "Field items for load data clause"
	FirstAndLastPartOpt                    "First and Last partition option"
	FuncDatetimePrec                       "Function datetime precision"
	GetFormatSelector                      "{DATE|DATETIME|TIME|TIMESTAMP}"
	GlobalOrLocal                          "{GLOBAL|LOCAL}"
	GlobalScope                            "The scope of variable"
	StatementScope                         "The scope of statement"
	GroupByClause                          "GROUP BY clause"
	GroupByList                            "GROUP BY list"
	GroupByItem                            "GROUP BY item"
	HavingClause                           "HAVING clause"
	AsOfClause                             "AS OF clause"
	AsOfClauseOpt                          "AS OF clause optional"
	HandleRange                            "handle range"
	HandleRangeList                        "handle range list"
	IfExists                               "If Exists"
	IfNotExists                            "If Not Exists"
	IgnoreOptional                         "IGNORE or empty"
	IndexHint                              "index hint"
	IndexHintList                          "index hint list"
	IndexHintListOpt                       "index hint list opt"
	IndexHintScope                         "index hint scope"
	IndexHintType                          "index hint type"
	IndexInvisible                         "index visible/invisible"
	IndexKeyTypeOpt                        "index key type"
	IndexLockAndAlgorithmOpt               "index lock and algorithm"
	IndexNameAndTypeOpt                    "index name and index type"
	IndexNameList                          "index name list"
	IndexOption                            "Index Option"
	IndexOptionList                        "Index Option List or empty"
	IndexType                              "index type"
	IndexName                              "index name"
	IndexTypeName                          "index type name"
	IndexTypeOpt                           "optional index type"
	IndexPartSpecification                 "Index column name or expression"
	IndexPartSpecificationList             "List of index column name or expression"
	IndexPartSpecificationListOpt          "Optional list of index column name or expression"
	InsertValues                           "Rest part of INSERT/REPLACE INTO statement"
	IntervalExpr                           "Interval expression"
	JoinTable                              "join table"
	JoinType                               "join type"
	KillOrKillTiDB                         "Kill or Kill TiDB"
	LocationLabelList                      "location label name list"
	LikeTableWithOrWithoutParen            "LIKE table_name or ( LIKE table_name )"
	LimitClause                            "LIMIT clause"
	LimitOption                            "Limit option could be integer or parameter marker."
	Lines                                  "Lines clause"
	LinesTerminated                        "Lines terminated by"
	LoadDataSetSpecOpt                     "Optional load data specification"
	LoadDataOptionListOpt                  "Optional load data option list"
	LoadDataOptionList                     "Load data option list"
	LoadDataOption                         "Load data option"
	LoadDataSetList                        "Load data specifications"
	LoadDataSetItem                        "Single load data specification"
	LocalOpt                               "Local opt"
	LockClause                             "Alter table lock clause"
	LogTypeOpt                             "Optional log type used in FLUSH statements"
	LowPriorityOpt                         "LOAD DATA low priority option"
	MaxValPartOpt                          "MAXVALUE partition option"
	NullPartOpt                            "NULL Partition option"
	NumLiteral                             "Num/Int/Float/Decimal Literal"
	NoWriteToBinLogAliasOpt                "NO_WRITE_TO_BINLOG alias LOCAL or empty"
	ObjectType                             "Grant statement object type"
	OnDuplicateKeyUpdate                   "ON DUPLICATE KEY UPDATE value list"
	OnCommitOpt                            "ON COMMIT DELETE |PRESERVE ROWS"
	DuplicateOpt                           "[IGNORE|REPLACE] in CREATE TABLE ... SELECT statement or LOAD DATA statement"
	FormatOpt                              "FORMAT 'SQL FILE'..."
	OfTablesOpt                            "OF table_name [, ...]"
	OptFull                                "Full or empty"
	OptTemporary                           "TEMPORARY or empty"
	OptOrder                               "Optional ordering keyword: ASC/DESC. Default to ASC"
	Order                                  "Ordering keyword: ASC or DESC"
	OptionLevel                            "3 levels used by lightning config"
	OrderBy                                "ORDER BY clause"
	OrReplace                              "or replace"
	ByItem                                 "BY item"
	OrderByOptional                        "Optional ORDER BY clause optional"
	ByList                                 "BY list"
	AlterOrderItem                         "Alter Order item"
	AlterOrderList                         "Alter Order list"
	QuickOptional                          "QUICK or empty"
	PartitionDefinition                    "Partition definition"
	PartitionDefinitionList                "Partition definition list"
	PartitionDefinitionListOpt             "Partition definition list option"
	PartitionIntervalOpt                   "Partition interval option"
	PartitionKeyAlgorithmOpt               "ALGORITHM = n option for KEY partition"
	PartitionMethod                        "Partition method"
	PartitionOpt                           "Partition option"
	PartitionNameList                      "Partition name list"
	PartitionNameListOpt                   "table partition names list optional"
	PartitionNumOpt                        "PARTITION NUM option"
	PartDefValuesOpt                       "VALUES {LESS THAN {(expr | value_list) | MAXVALUE} | IN {value_list}"
	PartDefOptionList                      "PartDefOption list"
	PartDefOption                          "COMMENT [=] xxx | TABLESPACE [=] tablespace_name | ENGINE [=] xxx"
	PasswordOrLockOption                   "Single password or lock option for create user statement"
	PasswordOrLockOptionList               "Password or lock options for create user statement"
	PasswordOrLockOptions                  "Optional password or lock options for create user statement"
	PlanReplayerDumpOpt                    "Plan Replayer Dump option"
	CommentOrAttributeOption               "Optional comment or attribute option for CREATE/ALTER USER statements"
	ColumnPosition                         "Column position [First|After ColumnName]"
	PrepareSQL                             "Prepare statement sql string"
	Priority                               "Statement priority"
	PriorityOpt                            "Statement priority option"
	PrivElem                               "Privilege element"
	PrivLevel                              "Privilege scope"
	PrivType                               "Privilege type"
	ReferDef                               "Reference definition"
	OnDelete                               "ON DELETE clause"
	OnUpdate                               "ON UPDATE clause"
	OnDeleteUpdateOpt                      "optional ON DELETE and UPDATE clause"
	OptGConcatSeparator                    "optional GROUP_CONCAT SEPARATOR"
	RecommendIndexOptionListOpt            "Optional recommend index option list"
	RecommendIndexOptionList               "Recommend index option list"
	RecommendIndexOption                   "Recommend index option"
	ReferOpt                               "reference option"
	ReorganizePartitionRuleOpt             "optional reorganize partition partition list and definitions"
	RequireList                            "require list for tls options"
	RequireListElement                     "require list element for tls option"
	ResourceGroupNameOption                "resource group name for user"
	Rolename                               "Rolename"
	RolenameComposed                       "Rolename that composed with more than 1 symbol"
	RolenameList                           "RolenameList"
	RolenameWithoutIdent                   "Rolename except identifier"
	RoleOrPrivElem                         "Element that may be a Rolename or PrivElem"
	RoleOrPrivElemList                     "RoleOrPrivElem list"
	RoleSpec                               "Rolename and auth option"
	RoleSpecList                           "Rolename and auth option list"
	RowFormat                              "Row format option"
	RowValue                               "Row value"
	RowStmt                                "Row constructor"
	SelectLockOpt                          "SELECT lock options"
	SelectStmtSQLCache                     "SELECT statement optional SQL_CAHCE/SQL_NO_CACHE"
	SelectStmtFieldList                    "SELECT statement field list"
	SelectStmtLimit                        "SELECT statement LIMIT clause"
	SelectStmtLimitOpt                     "SELECT statement optional LIMIT clause"
	SelectStmtOpt                          "Select statement option"
	SelectStmtOpts                         "Select statement options"
	SelectStmtOptsList                     "Select statement options list"
	SelectStmtBasic                        "SELECT statement from constant value"
	SelectStmtFromDualTable                "SELECT statement from dual table"
	SelectStmtFromTable                    "SELECT statement from table"
	SelectStmtGroup                        "SELECT statement optional GROUP BY clause"
	SelectStmtIntoOption                   "SELECT statement into clause"
	SelectIntoClause                       "SELECT statement non-empty INTO clause"
	SelectIntoClauseOpt                    "SELECT statement optional pre-FROM INTO clause"
	IntoVarList                            "SELECT INTO variable list"
	TriggerEvent                           "CREATE TRIGGER event"
	TriggerTime                            "CREATE TRIGGER time"
	GeometryType                           "Spatial column type"
	SequenceOption                         "Create sequence option"
	SequenceOptionList                     "Create sequence option list"
	SetRoleOpt                             "Set role options"
	SetDefaultRoleOpt                      "Set default role options"
	SetOpr                                 "Set operator contain UNION, EXCEPT and INTERSECT"
	SetOprClause                           "Union/Except/Intersect select clause"
	SetOprClauseList                       "Union/Except/Intersect select clause list"
	ShowTargetFilterable                   "Show target that can be filtered by WHERE or LIKE"
	ShowTableAliasOpt                      "Show table alias option"
	ShowLikeOrWhereOpt                     "Show like or where clause option"
	ShowPlacementTarget                    "Show placement target"
	ShowProfileArgsOpt                     "Show profile args option"
	ShowProfileTypesOpt                    "Show profile types option"
	ShowProfileType                        "Show profile type"
	ShowProfileTypes                       "Show profile types"
	SplitOption                            "Split Option"
	SplitSyntaxOption                      "Split syntax Option"
	Starting                               "Starting by"
	StatementList                          "statement list"
	StatsPersistentVal                     "stats_persistent value"
	StatsType                              "stats type value"
	StringLitOrUserVariable                "stringLit or user variable"
	StringLitOrUserVariableList            "stringLit or user variable list"
	BindingStatusType                      "binding status type value"
	StringList                             "string list"
	SubPartDefinition                      "SubPartition definition"
	SubPartDefinitionList                  "SubPartition definition list"
	SubPartDefinitionListOpt               "SubPartition definition list optional"
	SubPartitionMethod                     "SubPartition method"
	SubPartitionOpt                        "SubPartition option"
	SubPartitionNumOpt                     "SubPartition NUM option"
	TableAliasRefList                      "table alias reference list"
	TableAsName                            "table alias name"
	TableAsNameOpt                         "table alias name optional"
	TableElement                           "table definition element"
	TableElementList                       "table definition element list"
	TableElementListOpt                    "table definition element list optional"
	TableFactor                            "table factor"
	TableLock                              "Table name and lock type"
	TableLockList                          "Table lock list"
	TableName                              "Table name"
	TableNameOptWild                       "Table name with optional wildcard"
	TableNameList                          "Table name list"
	TableNameListOpt                       "Table name list opt"
	TableOption                            "create table option"
	TableOptionList                        "create table option list"
	TableRef                               "table reference"
	TableRefs                              "table references"
	TableSampleOpt                         "table sample clause optional"
	TableSampleMethodOpt                   "table sample method optional"
	TableSampleUnitOpt                     "table sample unit optional"
	TableToTable                           "rename table to table"
	TableToTableList                       "rename table to table by list"
	TextString                             "text string item"
	TextStringList                         "text string list"
	TimeUnit                               "Time unit for 'DATE_ADD', 'DATE_SUB', 'ADDDATE', 'SUBDATE', 'EXTRACT'"
	TimestampUnit                          "Time unit for 'TIMESTAMPADD' and 'TIMESTAMPDIFF'"
	LockType                               "Table locks type"
	TransactionChar                        "Transaction characteristic"
	TransactionChars                       "Transaction characteristic list"
	TrimDirection                          "Trim string direction"
	SetOprOpt                              "Union/Except/Intersect Option(empty/ALL/DISTINCT)"
	UpdateIndexElem                        "IndexName {GLOBAL|LOCAL}"
	UpdateIndexesList                      "UpdateIndexElem[,...]"
	UpdateIndexesOpt                       "UPDATE INDEXES (UpdateIndexesList) or empty"
	Username                               "Username"
	UsernameList                           "UsernameList"
	UserSpec                               "Username and auth option"
	UserSpecList                           "Username and auth option list"
	UserVariableList                       "User defined variable name list"
	UserToUser                             "rename user to user"
	UserToUserList                         "rename user to user by list"
	UsingRoles                             "UsingRoles is role option for SHOW GRANT"
	Values                                 "values"
	ValuesList                             "values list"
	ValuesOpt                              "values optional"
	ValuesStmtList                         "VALUES statement field list"
	VariableAssignment                     "set variable value"
	VariableAssignmentList                 "set variable value list"
	ViewAlgorithm                          "view algorithm"
	ViewCheckOption                        "view check option"
	ViewDefiner                            "view definer"
	ViewName                               "view name"
	ViewFieldList                          "create view statement field list"
	ViewSQLSecurity                        "view sql security"
	WhereClause                            "WHERE clause"
	WhereClauseOptional                    "Optional WHERE clause"
	WhenClause                             "When clause"
	WhenClauseList                         "When clause list"
	WithClustered                          "With Clustered Index Enabled"
	WithClause                             "With Clause"
	WithList                               "With list"
	WithReadLockOpt                        "With Read Lock opt"
	WithGrantOptionOpt                     "With Grant Option opt"
	WithValidation                         "with validation"
	WithValidationOpt                      "optional with validation"
	Writeable                              "Table writeable status"
	ElseOpt                                "Optional else clause"
	Type                                   "Types"
	OptExistingWindowName                  "Optional existing WINDOW name"
	OptFromFirstLast                       "Optional FROM FIRST/LAST"
	OptLLDefault                           "Optional LEAD/LAG default"
	OptLeadLagInfo                         "Optional LEAD/LAG info"
	OptNullTreatment                       "Optional NULL treatment"
	OptPartitionClause                     "Optional PARTITION clause"
	OptWild                                "Optional Wildcard"
	OptWindowOrderByClause                 "Optional ORDER BY clause in WINDOW"
	OptWindowFrameClause                   "Optional FRAME clause in WINDOW"
	OptWindowingClause                     "Optional OVER clause"
	WindowingClause                        "OVER clause"
	WindowClauseOptional                   "Optional WINDOW clause"
	WindowDefinitionList                   "WINDOW definition list"
	WindowDefinition                       "WINDOW definition"
	WindowFrameUnits                       "WINDOW frame units"
	WindowFrameBetween                     "WINDOW frame between"
	WindowFrameBound                       "WINDOW frame bound"
	WindowFrameExtent                      "WINDOW frame extent"
	WindowFrameStart                       "WINDOW frame start"
	WindowName                             "WINDOW name"
	WindowNameOrSpec                       "WINDOW name or spec"
	WindowSpec                             "WINDOW spec"
	WindowSpecDetails                      "WINDOW spec details"
	WithRollupClause                       "With rollup clause"
	BetweenOrNotOp                         "Between predicate"
	IsOrNotOp                              "Is predicate"
	InOrNotOp                              "In predicate"
	LikeOrNotOp                            "Like predicate"
	IlikeOrNotOp                           "Ilike predicate"
	RegexpOrNotOp                          "Regexp predicate"
	NumericType                            "Numeric types"
	IntegerType                            "Integer Types types"
	BooleanType                            "Boolean Types types"
	FixedPointType                         "Exact value types"
	FloatingPointType                      "Approximate value types"
	BitValueType                           "bit value types"
	StringType                             "String types"
	BlobType                               "Blob types"
	TextType                               "Text types"
	DateAndTimeType                        "Date and Time types"
	OptFieldLen                            "Field length or empty"
	FieldLen                               "Field length"
	FieldOpts                              "Field type definition option list"
	FieldOpt                               "Field type definition option"
	FloatOpt                               "Floating-point type option"
	Precision                              "Floating-point precision option"
	OptBinary                              "Optional BINARY"
	OptBinMod                              "Optional BINARY mode"
	OptCharsetWithOptBinary                "Optional BINARY or ASCII or UNICODE or BYTE"
	OptVectorElementType                   "Optional vector element type setting"
	IgnoreLines                            "Ignore num(int) lines"
	Int64Num                               "a number that can be safely converted to int64"
	NUM                                    "A number"
	NumList                                "Some numbers"
	LengthNum                              "Field length num(uint64)"
	SignedNum                              "Signed num(int64)"
	TableOptimizerHints                    "Table level optimizer hints"
	TableOptimizerHintsOpt                 "Table level optimizer hints option"
	EnforcedOrNot                          "{ENFORCED|NOT ENFORCED}"
	EnforcedOrNotOpt                       "Optional {ENFORCED|NOT ENFORCED}"
	EnforcedOrNotOrNotNullOpt              "{[ENFORCED|NOT ENFORCED|NOT NULL]}"
	Match                                  "[MATCH FULL | MATCH PARTIAL | MATCH SIMPLE]"
	MatchOpt                               "optional MATCH clause"
	BRIETables                             "List of tables or databases for BRIE statements"
	DBNameList                             "List of database names"
	BRIEOption                             "Single BRIE option"
	BRIEOptions                            "List of BRIE options"
	BRIEIntegerOptionName                  "Name of a BRIE option which takes an integer as input"
	BRIEBooleanOptionName                  "Name of a BRIE option which takes a boolean as input"
	BRIEStringOptionName                   "Name of a BRIE option which takes a string as input"
	BRIEKeywordOptionName                  "Name of a BRIE option which takes a case-insensitive string as input"
	PlacementPolicyOption                  "Anonymous or placement policy option"
	DirectPlacementOption                  "Subset of anonymous or direct placement option"
	PlacementOptionList                    "Anomymous or direct placement option list"
	DirectResourceGroupBackgroundOption    "Subset of direct resource group background option"
	DirectResourceGroupRunawayOption       "Subset of anonymous or direct resource group runaway option"
	ResourceGroupBackgroundOptionList      "Direct resource group background option list"
	ResourceGroupRunawayActionOption       "Resource group runaway action option"
	ResourceGroupRunawayWatchOption        "Resource group runaway watch option"
	ResourceGroupRunawayOptionList         "Anomymous or direct resource group runaway option list"
	WatchDurationOption                    "Runaway watch duration option"
	DirectResourceGroupOption              "Subset of anonymous or direct resource group option"
	ResourceGroupOptionList                "Anomymous or direct resource group option list"
	ResourceGroupPriorityOption            "Resource group priority option"
	DynamicCalibrateResourceOption         "Dynamic resource calibrate option"
	CalibrateOption                        "Dynamic or static calibrate option"
	DynamicCalibrateOptionList             "Anomymous or direct dynamic resource calibrate option list"
	CalibrateResourceWorkloadOption        "Calibrate Resource workload option"
	QueryWatchOptionList                   "Query watch option list"
	QueryWatchOption                       "Query watch option"
	QueryWatchTextOption                   "Query watch text option"
	AttributesOpt                          "Attributes options"
	AllColumnsOrPredicateColumnsOpt        "all columns or predicate columns option"
	StatsOptionsOpt                        "Stats options"
	DryRunOptions                          "Dry run options"
	OptionalShardColumn                    "Optional shard column"
	SpOptInout                             "Optional procedure param type"
	OptSpPdparams                          "Optional procedure param list"
	SpPdparams                             "Procedure params"
	SpPdparam                              "Procedure param"
	ProcedureOptDefault                    "Optional procedure variable default value"
	ProcedureProcStmts                     "Procedure statement list"
	ProcedureProcStmt1s                    "One more procedure statement"
	ProcedureDecl                          "Procedure variable statement"
	ProcedureDecls                         "Procedure variable statements"
	ProcedureDeclsOpt                      "Optional procedure variable statements"
	ProcedureDeclIdents                    "Procedure variable name identifiers"
	SimpleWhenThenList                     "Procedure case WhenThen list"
	SearchedWhenThenList                   "Procedure search WhenThen list"
	ElseCaseOpt                            "Optional procedure else statement, expressed by `else .../nil`"
	ProcedureFetchList                     "Procedure fetch into variables"
	ProcedureHandlerType                   "Procedure handler operation type"
	ProcedureHcondList                     "Procedure handler condition value list"

%type	<expr>
	IntoVar                                "SELECT INTO variable"

%type	<ident>
	RowAliasOpt       "INSERT VALUES row alias"
	AsOpt             "AS or EmptyString"
	KeyOrIndex        "{KEY|INDEX}"
	ColumnKeywordOpt  "Column keyword or empty"
	PrimaryOpt        "Optional primary keyword"
	NowSym            "CURRENT_TIMESTAMP/LOCALTIME/LOCALTIMESTAMP"
	NowSymFunc        "CURRENT_TIMESTAMP/LOCALTIME/LOCALTIMESTAMP/NOW"
	CurdateSym        "CURDATE or CURRENT_DATE"
	DefaultKwdOpt     "optional DEFAULT keyword"
	DatabaseSym       "DATABASE or SCHEMA"
	ExplainSym        "EXPLAIN or DESCRIBE or DESC"
	RegexpSym         "REGEXP or RLIKE"
	IntoOpt           "INTO or EmptyString"
	ValueSym          "Value or Values"
	NotSym            "Not token"
	Char              "{CHAR|CHARACTER}"
	NChar             "{NCHAR|NATIONAL CHARACTER|NATIONAL CHAR}"
	Varchar           "{VARCHAR|VARCHARACTER|CHARACTER VARYING|CHAR VARYING}"
	NVarchar          "{NATIONAL VARCHAR|NATIONAL VARCHARACTER|NVARCHAR|NCHAR VARCHAR|NATIONAL CHARACTER VARYING|NATIONAL CHAR VARYING|NCHAR VARYING}"
	Year              "{YEAR|SQL_TSI_YEAR}"
	DeallocateSym     "Deallocate or drop"
	OuterOpt          "optional OUTER clause"
	CrossOpt          "Cross join option"
	TablesTerminalSym "{TABLE|TABLES}"
	IsolationLevel    "Isolation level"
	ShowIndexKwd      "Show index/indexs/key keyword"
	DistinctKwd       "DISTINCT/DISTINCTROW keyword"
	FromOrIn          "From or In"
	OptTable          "Optional table keyword"
	OptInteger        "Optional Integer keyword"
	CharsetKw         "charset or charater set"
	logAnd            "logical and operator"
	logOr             "logical or operator"
	LinearOpt         "linear or empty"
	FieldsOrColumns   "Fields or columns"
	StorageMedia      "{DISK|MEMORY|DEFAULT}"
	EncryptionOpt     "Encryption option 'Y' or 'N'"
	FirstOrNext       "FIRST or NEXT"
	RowOrRows         "ROW or ROWS"
	Replica           "{REPLICA | SLAVE}"
	GlobalOrLocalOpt  "GLOBAL, LOCAL or empty"

%type	<ident>
	Identifier                      "identifier or unreserved keyword"
	NotKeywordToken                 "Tokens not mysql keyword but treated specially"
	UnReservedKeyword               "MySQL unreserved keywords"
	TiDBKeyword                     "TiDB added keywords"
	FunctionNameConflict            "Built-in function call names which are conflict with keywords"
	FunctionNameOptionalBraces      "Function with optional braces, all of them are reserved keywords."
	FunctionNameDatetimePrecision   "Function with optional datetime precision, all of them are reserved keywords."
	FunctionNameDateArith           "Date arith function call names (date_add or date_sub)"
	FunctionNameDateArithMultiForms "Date arith function call names (adddate or subdate)"
	VariableName                    "A simple Identifier like xx or the xx.xx form"
	ConfigItemName                  "A config item like aa or aa.bb or aa.bb-cc.dd"
	AuthString                      "Password string value"
	AuthPlugin                      "Authentication plugin name"
	CharsetName                     "Character set name"
	CollationName                   "Collation name"
	ColumnFormat                    "Column format"
	DBName                          "Database Name"
	PolicyName                      "Placement Policy Name"
	ResourceGroupName               "Resource Group Name"
	ExplainFormatType               "explain format type"
	FieldAsName                     "Field alias name"
	FieldAsNameOpt                  "Field alias name opt"
	FieldTerminator                 "Field terminator"
	FlashbackToNewName              "Flashback to new name"
	HashString                      "Hashed string"
	OptCharset                      "Optional Character setting"
	OptCollate                      "Optional Collate setting"
	PasswordOpt                     "Password option"
	RoleNameString                  "role name string"
	ShowDatabaseNameOpt             "Show tables/columns statement database name option"
	StringName                      "string literal or identifier"
	StringNameOrBRIEOptionKeyword   "string literal or identifier or keyword used for BRIE options"
	Symbol                          "Constraint Symbol"
	ProcedurceLabelOpt              "Optional Procedure label name"

%precedence empty
%precedence statsExtended
%precedence as
%precedence placement
%precedence lowerThanSelectOpt
%precedence sqlBufferResult
%precedence sqlBigResult
%precedence sqlSmallResult
%precedence sqlCache sqlNoCache
%precedence next
%precedence lowerThanValueKeyword
%precedence value
%precedence lowerThanWith
%precedence with
%precedence lowerThanStringLitToken
%precedence stringLit
%precedence lowerThanSetKeyword
%precedence set
%precedence selectKwd
%precedence lowerThanSelectStmt
%precedence lowerThanInsertValues
%precedence insertValues
%precedence lowerThanCreateTableSelect
%precedence createTableSelect
%precedence lowerThanCharsetKwd
%precedence charsetKwd
%precedence lowerThanKey
%precedence key
%precedence lowerThanLocal
%precedence local
%precedence lowerThanRemove
%precedence remove
%precedence lowerThenOrder
%precedence order
%precedence lowerThanFunction
%precedence function
%precedence constraint
%precedence vectorType

/* A dummy token to force the priority of TableRef production in a join. */
%left tableRefPriority
%precedence lowerThanParenthese
%right '('
%left ')'
%precedence higherThanParenthese
%left join straightJoin inner cross left right full natural
%precedence lowerThanOn
%precedence on using
%right assignmentEq
%left pipes or pipesAsOr
%left xor
%left andand and
%left between
%precedence lowerThanEq
%left eq ge le neq neqSynonym '>' '<' is like ilike in
%left '|'
%left '&'
%left rsh lsh
%left '-' '+'
%left '*' '/' '%' div mod
%left '^'
%left '~' neg
%precedence lowerThanNot
%right not not2
%right collate
%left interval
%right encryption
%left labels
%precedence quick
%precedence escape
%precedence lowerThanComma
%precedence ','
%precedence higherThanComma

%start	Start

%type	<item>
	UdfExpr "MySQL UDF expression argument"
	UdfExprList "MySQL UDF expression argument list"
	UdfExprListOpt "Optional MySQL UDF expression argument list"

%%

Start:
	StatementList

/**************************************AlterTableStmt***************************************
 * See https://dev.mysql.com/doc/refman/5.7/en/alter-table.html
 *******************************************************************************************/
AlterTableStmt:
	"ALTER" IgnoreOptional "TABLE" TableName AlterTableSpecListOpt AlterTableSpecSingleOpt
	{

// C: 		specs := $5.([]*ast.AlterTableSpec)
// C: 		if $6 != nil {
// C: 			specs = append(specs, $6.(*ast.AlterTableSpec))
// C: 		}
// C: 		$$ = &ast.AlterTableStmt{
// C: 			Table: $4.(*ast.TableName),
// C: 			Specs: specs,
// C: 		}

// DDL 片：`ALTER TABLE tbl <specs>`。本片只直译 ADD/DROP [COLUMN]，
// 其余 spec（ADD constraint/PARTITION、DROP PRIMARY KEY/INDEX/FOREIGN KEY、
// MODIFY/CHANGE、table option 等）在各自臂里显式拒绝。
let mut v_specs = match yyframe[(5) - 1].take_alter_specs() {
    Some(s) => s,
    None => {
        yyerror(&@5, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_single: ast::Item = $6;
match v_single {
    ast::Item::Empty => {}
    ast::Item::AlterTableSpec(s) => v_specs.push(s),
    _ => {
        yyerror(&@6, "unsupported: alter table specification");
        YYERROR();
    }
}
let v_ignore: ast::Item = $2;
match v_ignore {
    ast::Item::Bool(false) => {}
    _ => {
        yyerror(&@2, "unsupported: ALTER TABLE IGNORE");
        YYERROR();
    }
}
let v_tn = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
if v_specs.is_empty() {
    yyerror(&@1, "unsupported: empty ALTER TABLE");
    YYERROR();
}
(yyval).statement = ast::Statement::AlterTable(Box::new(ast::AlterTableStmt {
    table: v_tn,
    specs: v_specs,
    offset: @1.first,
}));
}
|	"ALTER" IgnoreOptional "TABLE" TableName "ANALYZE" "PARTITION" PartitionNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{TableNames: []*ast.TableName{$4.(*ast.TableName)}, PartitionNames: $7.([]model.CIStr), AnalyzeOpts: $8.([]ast.AnalyzeOpt)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" IgnoreOptional "TABLE" TableName "ANALYZE" "PARTITION" PartitionNameList "INDEX" IndexNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:     []*ast.TableName{$4.(*ast.TableName)},
// C: 			PartitionNames: $7.([]model.CIStr),
// C: 			IndexNames:     $9.([]model.CIStr),
// C: 			IndexFlag:      true,
// C: 			AnalyzeOpts:    $10.([]ast.AnalyzeOpt),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" IgnoreOptional "TABLE" TableName "COMPACT"
	{

// C: 		$$ = &ast.CompactTableStmt{
// C: 			Table:       $4.(*ast.TableName),
// C: 			ReplicaKind: ast.CompactReplicaKindAll,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" IgnoreOptional "TABLE" TableName "COMPACT" "TIFLASH" "REPLICA"
	{

// C: 		$$ = &ast.CompactTableStmt{
// C: 			Table:       $4.(*ast.TableName),
// C: 			ReplicaKind: ast.CompactReplicaKindTiFlash,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" IgnoreOptional "TABLE" TableName "COMPACT" "PARTITION" PartitionNameList
	{

// C: 		$$ = &ast.CompactTableStmt{
// C: 			Table:          $4.(*ast.TableName),
// C: 			PartitionNames: $7.([]model.CIStr),
// C: 			ReplicaKind:    ast.CompactReplicaKindAll,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" IgnoreOptional "TABLE" TableName "COMPACT" "PARTITION" PartitionNameList "TIFLASH" "REPLICA"
	{

// C: 		$$ = &ast.CompactTableStmt{
// C: 			Table:          $4.(*ast.TableName),
// C: 			PartitionNames: $7.([]model.CIStr),
// C: 			ReplicaKind:    ast.CompactReplicaKindTiFlash,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupOptionList:
	DirectResourceGroupOption
	{

// C: 		$$ = []*ast.ResourceGroupOption{$1.(*ast.ResourceGroupOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupOptionList DirectResourceGroupOption
	{

// C: 		if !ast.CheckAppend($1.([]*ast.ResourceGroupOption), $2.(*ast.ResourceGroupOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupOption), $2.(*ast.ResourceGroupOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupOptionList ',' DirectResourceGroupOption
	{

// C: 		if !ast.CheckAppend($1.([]*ast.ResourceGroupOption), $3.(*ast.ResourceGroupOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupOption), $3.(*ast.ResourceGroupOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupPriorityOption:
	"LOW"
	{

// C: 		$$ = uint64(1)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MEDIUM"
	{

// C: 		$$ = uint64(8)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"HIGH"
	{

// C: 		$$ = uint64(16)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupRunawayOptionList:
	DirectResourceGroupRunawayOption
	{

// C: 		$$ = []*ast.ResourceGroupRunawayOption{$1.(*ast.ResourceGroupRunawayOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupRunawayOptionList DirectResourceGroupRunawayOption
	{

// C: 		if !ast.CheckRunawayAppend($1.([]*ast.ResourceGroupRunawayOption), $2.(*ast.ResourceGroupRunawayOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated runaway options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupRunawayOption), $2.(*ast.ResourceGroupRunawayOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupRunawayOptionList ',' DirectResourceGroupRunawayOption
	{

// C: 		if !ast.CheckRunawayAppend($1.([]*ast.ResourceGroupRunawayOption), $3.(*ast.ResourceGroupRunawayOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated runaway options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupRunawayOption), $3.(*ast.ResourceGroupRunawayOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupRunawayWatchOption:
	"EXACT"
	{

// C: 		$$ = model.WatchExact

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SIMILAR"
	{

// C: 		$$ = model.WatchSimilar

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN"
	{

// C: 		$$ = model.WatchPlan

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupRunawayActionOption:
	"DRYRUN"
	{

// C: 		$$ = &ast.ResourceGroupRunawayActionOption{Type: model.RunawayActionDryRun}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"COOLDOWN"
	{

// C: 		$$ = &ast.ResourceGroupRunawayActionOption{Type: model.RunawayActionCooldown}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"KILL"
	{

// C: 		$$ = &ast.ResourceGroupRunawayActionOption{Type: model.RunawayActionKill}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SWITCH_GROUP" '(' ResourceGroupName ')'
	{

// C: 		$$ = &ast.ResourceGroupRunawayActionOption{
// C: 			Type:            model.RunawayActionSwitchGroup,
// C: 			SwitchGroupName: model.NewCIStr($3),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DirectResourceGroupRunawayOption:
	"EXEC_ELAPSED" EqOpt stringLit
	{

// C: 		_, err := time.ParseDuration($3)
// C: 		if err != nil {
// C: 			yylex.AppendError(yylex.Errorf("The EXEC_ELAPSED option is not a valid duration: %s", err.Error()))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.ResourceGroupRunawayOption{
// C: 			Tp:         model.RunawayRule,
// C: 			RuleOption: &ast.ResourceGroupRunawayRuleOption{Tp: ast.RunawayRuleExecElapsed, ExecElapsed: $3},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PROCESSED_KEYS" EqOpt intLit
	{

// C: 		$$ = &ast.ResourceGroupRunawayOption{
// C: 			Tp:         model.RunawayRule,
// C: 			RuleOption: &ast.ResourceGroupRunawayRuleOption{Tp: ast.RunawayRuleProcessedKeys, ProcessedKeys: $3.(int64)},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RU" EqOpt intLit
	{

// C: 		$$ = &ast.ResourceGroupRunawayOption{
// C: 			Tp:         model.RunawayRule,
// C: 			RuleOption: &ast.ResourceGroupRunawayRuleOption{Tp: ast.RunawayRuleRequestUnit, RequestUnit: $3.(int64)},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ACTION" EqOpt ResourceGroupRunawayActionOption
	{

// C: 		$$ = &ast.ResourceGroupRunawayOption{
// C: 			Tp:           model.RunawayAction,
// C: 			ActionOption: $3.(*ast.ResourceGroupRunawayActionOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WATCH" EqOpt ResourceGroupRunawayWatchOption WatchDurationOption
	{

// C: 		dur := strings.ToLower($4.(string))
// C: 		if dur == "unlimited" {
// C: 			dur = ""
// C: 		}
// C: 		if len(dur) > 0 {
// C: 			_, err := time.ParseDuration(dur)
// C: 			if err != nil {
// C: 				yylex.AppendError(yylex.Errorf("The WATCH DURATION option is not a valid duration: %s", err.Error()))
// C: 				return 1
// C: 			}
// C: 		}
// C: 		$$ = &ast.ResourceGroupRunawayOption{
// C: 			Tp: model.RunawayWatch,
// C: 			WatchOption: &ast.ResourceGroupRunawayWatchOption{
// C: 				Type:     $3.(model.RunawayWatchType),
// C: 				Duration: dur,
// C: 			},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

WatchDurationOption:
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DURATION" EqOpt stringLit
	{

// C: 		$$ = $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DURATION" EqOpt "UNLIMITED"
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DirectResourceGroupOption:
	"RU_PER_SEC" EqOpt LengthNum
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceRURate, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RU_PER_SEC" EqOpt "UNLIMITED"
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceRURate, BoolValue: true}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PRIORITY" EqOpt ResourceGroupPriorityOption
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourcePriority, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BURSTABLE"
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceBurstableOpiton, BoolValue: true}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BURSTABLE" EqOpt Boolean
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceBurstableOpiton, BoolValue: $3.(bool)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"QUERY_LIMIT" EqOpt '(' ResourceGroupRunawayOptionList ')'
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupRunaway, RunawayOptionList: $4.([]*ast.ResourceGroupRunawayOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"QUERY_LIMIT" EqOpt '(' ')'
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupRunaway, RunawayOptionList: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"QUERY_LIMIT" EqOpt "NULL"
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupRunaway, RunawayOptionList: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BACKGROUND" EqOpt '(' ResourceGroupBackgroundOptionList ')'
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupBackground, BackgroundOptions: $4.([]*ast.ResourceGroupBackgroundOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BACKGROUND" EqOpt '(' ')'
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupBackground, BackgroundOptions: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BACKGROUND" EqOpt "NULL"
	{

// C: 		$$ = &ast.ResourceGroupOption{Tp: ast.ResourceGroupBackground, BackgroundOptions: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupBackgroundOptionList:
	DirectResourceGroupBackgroundOption
	{

// C: 		$$ = []*ast.ResourceGroupBackgroundOption{$1.(*ast.ResourceGroupBackgroundOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupBackgroundOptionList DirectResourceGroupBackgroundOption
	{

// C: 		if !ast.CheckBackgroundAppend($1.([]*ast.ResourceGroupBackgroundOption), $2.(*ast.ResourceGroupBackgroundOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated background options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupBackgroundOption), $2.(*ast.ResourceGroupBackgroundOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ResourceGroupBackgroundOptionList ',' DirectResourceGroupBackgroundOption
	{

// C: 		if !ast.CheckBackgroundAppend($1.([]*ast.ResourceGroupBackgroundOption), $3.(*ast.ResourceGroupBackgroundOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated background options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.ResourceGroupBackgroundOption), $3.(*ast.ResourceGroupBackgroundOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DirectResourceGroupBackgroundOption:
	"TASK_TYPES" EqOpt stringLit
	{

// C: 		$$ = &ast.ResourceGroupBackgroundOption{Type: ast.BackgroundOptionTaskNames, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"UTILIZATION_LIMIT" EqOpt LengthNum
	{

// C: 		$$ = &ast.ResourceGroupBackgroundOption{Type: ast.BackgroundUtilizationLimit, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PlacementOptionList:
	DirectPlacementOption
	{

// C: 		$$ = []*ast.PlacementOption{$1.(*ast.PlacementOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PlacementOptionList DirectPlacementOption
	{

// C: 		$$ = append($1.([]*ast.PlacementOption), $2.(*ast.PlacementOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PlacementOptionList ',' DirectPlacementOption
	{

// C: 		$$ = append($1.([]*ast.PlacementOption), $3.(*ast.PlacementOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DirectPlacementOption:
	"PRIMARY_REGION" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionPrimaryRegion, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REGIONS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionRegions, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FOLLOWERS" EqOpt LengthNum
	{

// C: 		cnt := $3.(uint64)
// C: 		if cnt == 0 {
// C: 			yylex.AppendError(yylex.Errorf("FOLLOWERS must be positive"))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionFollowerCount, UintValue: cnt}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"VOTERS" EqOpt LengthNum
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionVoterCount, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LEARNERS" EqOpt LengthNum
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionLearnerCount, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SCHEDULE" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionSchedule, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CONSTRAINTS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionConstraints, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LEADER_CONSTRAINTS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionLeaderConstraints, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FOLLOWER_CONSTRAINTS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionFollowerConstraints, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"VOTER_CONSTRAINTS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionVoterConstraints, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LEARNER_CONSTRAINTS" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionLearnerConstraints, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SURVIVAL_PREFERENCES" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionSurvivalPreferences, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PlacementPolicyOption:
	"PLACEMENT" "POLICY" EqOpt stringLit
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionPolicy, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLACEMENT" "POLICY" EqOpt PolicyName
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionPolicy, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLACEMENT" "POLICY" EqOpt "DEFAULT"
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionPolicy, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLACEMENT" "POLICY" "SET" "DEFAULT"
	{

// C: 		$$ = &ast.PlacementOption{Tp: ast.PlacementOptionPolicy, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AttributesOpt:
	"ATTRIBUTES" EqOpt "DEFAULT"
	{

// C: 		$$ = &ast.AttributesSpec{Default: true}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ATTRIBUTES" EqOpt stringLit
	{

// C: 		$$ = &ast.AttributesSpec{Default: false, Attributes: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

StatsOptionsOpt:
	"STATS_OPTIONS" EqOpt "DEFAULT"
	{

// C: 		$$ = &ast.StatsOptionsSpec{Default: true}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"STATS_OPTIONS" EqOpt stringLit
	{

// C: 		$$ = &ast.StatsOptionsSpec{Default: false, StatsOptions: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

// Some spec can only have one, but not in a list
AlterTableSpecSingleOpt:
	PartitionOpt
	{

// C: 		if $1 != nil {
// C: 			$$ = &ast.AlterTableSpec{
// C: 				Tp:        ast.AlterTablePartition,
// C: 				Partition: $1.(*ast.PartitionOptions),
// C: 			}
// C: 		} else {
// C: 			$$ = nil
// C: 		}

// 第十九片：`ALTER TABLE … PARTITION BY …`（重建分区，破坏性重组）——显式
// 拒绝（`PARTITION BY` 定义族仅在 CREATE TABLE 直译）。注意 `PartitionOpt`
// 可为空（绝大多数 ALTER TABLE 语句的无单选项路径），空载荷放行。
let v_sso_item: ast::Item = $1;
match v_sso_item {
    ast::Item::Empty => $$ = ast::Item::Empty,
    _ => {
        yyerror(&@1, "unsupported: ALTER TABLE PARTITION BY (repartitioning)");
        YYERROR();
    }
}
}
|	"REMOVE" "PARTITIONING"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableRemovePartitioning,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: REMOVE PARTITIONING");
YYERROR();
}
|	"REORGANIZE" "PARTITION" NoWriteToBinLogAliasOpt ReorganizePartitionRuleOpt
	{

// C: 		ret := $4.(*ast.AlterTableSpec)
// C: 		ret.NoWriteToBinlog = $3.(bool)
// C: 		$$ = ret

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: REORGANIZE PARTITION");
YYERROR();
}
|	"SPLIT" "MAXVALUE" "PARTITION" "LESS" "THAN" '(' BitExpr ')'
	{

// C: 		partitionMethod := ast.PartitionMethod{Expr: $7}
// C: 		startOffset := parser.yyVAL.offset
// C: 		endOffset := parser.yylval.offset
// C: 		partitionMethod.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:        ast.AlterTableReorganizeLastPartition,
// C: 			Partition: &ast.PartitionOptions{PartitionMethod: partitionMethod},
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: SPLIT MAXVALUE PARTITION (TiDB-specific)");
YYERROR();
}
|	"MERGE" "FIRST" "PARTITION" "LESS" "THAN" '(' BitExpr ')'
	{

// C: 		partitionMethod := ast.PartitionMethod{Expr: $7}
// C: 		startOffset := parser.yyVAL.offset
// C: 		endOffset := parser.yylval.offset
// C: 		partitionMethod.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:        ast.AlterTableReorganizeFirstPartition,
// C: 			Partition: &ast.PartitionOptions{PartitionMethod: partitionMethod},
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: MERGE FIRST PARTITION (TiDB-specific)");
YYERROR();
}
|	"PARTITION" Identifier AttributesOpt
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTablePartitionAttributes,
// C: 			PartitionNames: []model.CIStr{model.NewCIStr($2)},
// C: 			AttributesSpec: $3.(*ast.AttributesSpec),
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: PARTITION name ATTRIBUTES (TiDB-specific)");
YYERROR();
}
|	"PARTITION" Identifier PartDefOptionList
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTablePartitionOptions,
// C: 			PartitionNames: []model.CIStr{model.NewCIStr($2)},
// C: 			Options:        $3.([]*ast.TableOption),
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: ALTER TABLE PARTITION name <options>");
YYERROR();
}
|	"REMOVE" "TTL"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableRemoveTTL,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: REMOVE TTL (TiDB-specific)");
YYERROR();
}

LocationLabelList:
	{

// C: 		$$ = []string{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCATION" "LABELS" StringList
	{

// C: 		$$ = $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterTableSpec:
	TableOptionList %prec higherThanComma
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:      ast.AlterTableOption,
// C: 			Options: $1.([]*ast.TableOption),
// C: 		}

// 第十九片：`ALTER TABLE tbl <表选项族>` 直译
// （`AlterTableSpec{Tp: AlterTableOption, Options}`——与 CREATE TABLE
// 复用同一 `TableOption` 家族）。
let v_ato = match yyframe[(1) - 1].take_table_options() {
    Some(o) => o,
    None => {
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::Option,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: v_ato,
    offset: @1.first,
});
}
|	"SET" "TIFLASH" "REPLICA" LengthNum LocationLabelList
	{

// C: 		tiflashReplicaSpec := &ast.TiFlashReplicaSpec{
// C: 			Count:  $4.(uint64),
// C: 			Labels: $5.([]string),
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTableSetTiFlashReplica,
// C: 			TiFlashReplica: tiflashReplicaSpec,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: SET TIFLASH REPLICA (TiDB-specific)");
YYERROR();
}
|	"SET" "HYPO" "TIFLASH" "REPLICA" LengthNum LocationLabelList
	{

// C: 		tiflashReplicaSpec := &ast.TiFlashReplicaSpec{
// C: 			Count:  $5.(uint64),
// C: 			Labels: $6.([]string),
// C: 			Hypo:   true,
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTableSetTiFlashReplica,
// C: 			TiFlashReplica: tiflashReplicaSpec,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: SET HYPO TIFLASH REPLICA (TiDB-specific)");
YYERROR();
}
|	"CONVERT" "TO" CharsetKw CharsetName OptCollate
	{

// C: 		op := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableOption,
// C: 			Options: []*ast.TableOption{{Tp: ast.TableOptionCharset, StrValue: $4,
// C: 				UintValue: ast.TableOptionCharsetWithConvertTo}},
// C: 		}
// C: 		if $5 != "" {
// C: 			op.Options = append(op.Options, &ast.TableOption{Tp: ast.TableOptionCollate, StrValue: $5})
// C: 		}
// C: 		$$ = op

// 第十九片：`CONVERT TO CHARACTER SET name [COLLATE x]` 直译
// （`TableOption{Tp: Charset, UintValue: WithConvertTo(1)}` + 可选
// `Collate` 选项，canonical 按 `AlterTableSpec.Restore` 的
// `CONVERT TO CHARACTER SET name [COLLATE x]` 重建）。
let v_ct_name: String = $4;
let v_ct_coll: String = $5;
let v_ct_coll = if v_ct_coll.is_empty() { None } else { Some(v_ct_coll) };
let mut v_ct_opts = vec![ast::TableOption {
    tp: ast::TableOptionType::Charset,
    str_value: v_ct_name,
    uint_value: 1,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
}];
if let Some(v_ct_c) = v_ct_coll {
    v_ct_opts.push(ast::TableOption {
        tp: ast::TableOptionType::Collate,
        str_value: v_ct_c,
        uint_value: 0,
        bool_value: false,
        default: false,
        table_names: Vec::new(),
        offset: @5.first,
    });
}
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::Option,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: v_ct_opts,
    offset: @1.first,
});
}
|	"CONVERT" "TO" CharsetKw "DEFAULT" OptCollate
	{

// C: 		op := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableOption,
// C: 			Options: []*ast.TableOption{{Tp: ast.TableOptionCharset, Default: true,
// C: 				UintValue: ast.TableOptionCharsetWithConvertTo}},
// C: 		}
// C: 		if $5 != "" {
// C: 			op.Options = append(op.Options, &ast.TableOption{Tp: ast.TableOptionCollate, StrValue: $5})
// C: 		}
// C: 		$$ = op

// 第十九片：`CONVERT TO CHARACTER SET DEFAULT [COLLATE x]` 直译
// （`Default: true` 镜像；canonical 输出 `CHARACTER SET DEFAULT`）。
let v_ctd_coll: String = $5;
let v_ctd_coll = if v_ctd_coll.is_empty() { None } else { Some(v_ctd_coll) };
let mut v_ctd_opts = vec![ast::TableOption {
    tp: ast::TableOptionType::Charset,
    str_value: String::new(),
    uint_value: 1,
    bool_value: false,
    default: true,
    table_names: Vec::new(),
    offset: @1.first,
}];
if let Some(v_ctd_c) = v_ctd_coll {
    v_ctd_opts.push(ast::TableOption {
        tp: ast::TableOptionType::Collate,
        str_value: v_ctd_c,
        uint_value: 0,
        bool_value: false,
        default: false,
        table_names: Vec::new(),
        offset: @5.first,
    });
}
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::Option,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: v_ctd_opts,
    offset: @1.first,
});
}
|	"ADD" ColumnKeywordOpt IfNotExists ColumnDef ColumnPosition
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfNotExists: $3.(bool),
// C: 			Tp:          ast.AlterTableAddColumns,
// C: 			NewColumns:  []*ast.ColumnDef{$4.(*ast.ColumnDef)},
// C: 			Position:    $5.(*ast.ColumnPosition),
// C: 		}

// DDL 片：`ALTER TABLE t ADD [COLUMN] col type [options]`。
let v_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
if v_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ALTER TABLE ADD COLUMN 不支持
    // IF NOT EXISTS（1064）。
    yyerror(&@3, "syntax error: IF NOT EXISTS is not supported in ALTER TABLE ADD COLUMN");
    YYERROR();
}
let v_cd = match yyframe[(4) - 1].take_column_def() {
    Some(c) => c,
    None => {
        yyerror(&@4, "unsupported: column definition");
        YYERROR();
        ast::ColumnDef::default()
    }
};
let v_pos: ast::Item = $5;
let v_pos = match v_pos {
    ast::Item::Empty => None,
    ast::Item::ColumnPosition(p) => Some(p),
    _ => {
        yyerror(&@5, "unsupported: column position (FIRST/AFTER)");
        YYERROR();
        None
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AddColumns,
    if_not_exists: v_ine,
    if_exists: false,
    new_columns: vec![v_cd],
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: v_pos,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ADD" ColumnKeywordOpt IfNotExists '(' TableElementList ')'
	{

// C: 		tes := $5.([]interface{})
// C: 		var columnDefs []*ast.ColumnDef
// C: 		var constraints []*ast.Constraint
// C: 		for _, te := range tes {
// C: 			switch te := te.(type) {
// C: 			case *ast.ColumnDef:
// C: 				columnDefs = append(columnDefs, te)
// C: 			case *ast.Constraint:
// C: 				constraints = append(constraints, te)
// C: 			}
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfNotExists:    $3.(bool),
// C: 			Tp:             ast.AlterTableAddColumns,
// C: 			NewColumns:     columnDefs,
// C: 			NewConstraints: constraints,
// C: 		}

// DDL 片：`ALTER TABLE … ADD (col defs…)` 未译——显式拒绝（不静默）。
yyerror(&@1, "unsupported: ALTER TABLE ADD (columns)");
YYERROR();
}
|	"ADD" Constraint
	{

// C: 		constraint := $2.(*ast.Constraint)
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAddConstraint,
// C: 			Constraint: constraint,
// C: 		}

// DDL 类型片：`ALTER TABLE … ADD <constraint>`（PK/UNIQUE/KEY/CHECK）。
let v_cst = match yyframe[(2) - 1].take_index_def() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: ALTER TABLE ADD constraint");
        YYERROR();
        ast::IndexDef::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AddConstraint,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: Some(v_cst),
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ADD" ConstraintVectorIndex
	{

// C: 		constraint := $2.(*ast.Constraint)
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAddConstraint,
// C: 			Constraint: constraint,
// C: 		}

// DDL 片：vector index（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: ALTER TABLE ADD vector index");
YYERROR();
}
|	"ADD" "PARTITION" IfNotExists NoWriteToBinLogAliasOpt PartitionDefinitionListOpt
	{

// C: 		var defs []*ast.PartitionDefinition
// C: 		if $5 != nil {
// C: 			defs = $5.([]*ast.PartitionDefinition)
// C: 		}
// C: 		noWriteToBinlog := $4.(bool)
// C: 		if noWriteToBinlog {
// C: 			yylex.AppendError(yylex.Errorf("The NO_WRITE_TO_BINLOG option is parsed but ignored for now."))
// C: 			parser.lastErrorAsWarn()
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfNotExists:     $3.(bool),
// C: 			NoWriteToBinlog: noWriteToBinlog,
// C: 			Tp:              ast.AlterTableAddPartitions,
// C: 			PartDefinitions: defs,
// C: 		}

// 第十九片：`ADD PARTITION [IF NOT EXISTS] [NO_WRITE_TO_BINLOG] [(defs…)]`
// 直译（`AlterTableSpec{Tp: AddPartitions, PartDefinitions}`）。
let v_ap_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
if v_ap_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ADD PARTITION 不支持 IF NOT EXISTS
    // （1064）。
    yyerror(&@3, "syntax error: IF NOT EXISTS is not supported in ADD PARTITION");
    YYERROR();
}
let v_ap_nw = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_ap_defs_item: ast::Item = $5;
let v_ap_defs = match v_ap_defs_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::PartitionDefinitions(d) => d,
    _ => {
        yyerror(&@5, "unsupported: partition definitions");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AddPartitions,
    if_not_exists: v_ap_ine,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: v_ap_defs,
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: v_ap_nw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ADD" "PARTITION" IfNotExists NoWriteToBinLogAliasOpt "PARTITIONS" NUM
	{

// C: 		noWriteToBinlog := $4.(bool)
// C: 		if noWriteToBinlog {
// C: 			yylex.AppendError(yylex.Errorf("The NO_WRITE_TO_BINLOG option is parsed but ignored for now."))
// C: 			parser.lastErrorAsWarn()
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfNotExists:     $3.(bool),
// C: 			NoWriteToBinlog: noWriteToBinlog,
// C: 			Tp:              ast.AlterTableAddPartitions,
// C: 			Num:             getUint64FromNUM($6),
// C: 		}

// 第十九片：`ADD PARTITION [IF NOT EXISTS] PARTITIONS n` 直译（`Num` 镜像）。
let v_apn_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
if v_apn_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ADD PARTITION 不支持 IF NOT EXISTS
    // （1064）。
    yyerror(&@3, "syntax error: IF NOT EXISTS is not supported in ADD PARTITION");
    YYERROR();
}
let v_apn_nw = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_apn_num = match yyframe[(6) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AddPartitions,
    if_not_exists: v_apn_ine,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: v_apn_num as u64,
    on_all_partitions: false,
    no_write_to_binlog: v_apn_nw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"LAST" "PARTITION" "LESS" "THAN" '(' BitExpr ')' NoWriteToBinLogAliasOpt
	{

// C: 		noWriteToBinlog := $8.(bool)
// C: 		if noWriteToBinlog {
// C: 			yylex.AppendError(yylex.Errorf("The NO_WRITE_TO_BINLOG option is parsed but ignored for now."))
// C: 			parser.lastErrorAsWarn()
// C: 		}
// C: 		partitionMethod := ast.PartitionMethod{Expr: $6}
// C: 		startOffset := parser.yyVAL.offset
// C: 		endOffset := parser.yylval.offset
// C: 		partitionMethod.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = &ast.AlterTableSpec{
// C: 			NoWriteToBinlog: noWriteToBinlog,
// C: 			Tp:              ast.AlterTableAddLastPartition,
// C: 			Partition:       &ast.PartitionOptions{PartitionMethod: partitionMethod},
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: ADD LAST PARTITION LESS THAN (TiDB-specific)");
YYERROR();
}
|	"ADD" "STATS_EXTENDED" IfNotExists Identifier StatsType '(' ColumnNameList ')'
	{

// C: 		statsSpec := &ast.StatisticsSpec{
// C: 			StatsName: $4,
// C: 			StatsType: $5.(uint8),
// C: 			Columns:   $7.([]*ast.ColumnName),
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:          ast.AlterTableAddStatistics,
// C: 			IfNotExists: $3.(bool),
// C: 			Statistics:  statsSpec,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: ADD STATS_EXTENDED (TiDB-specific)");
YYERROR();
}
|	AttributesOpt
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTableAttributes,
// C: 			AttributesSpec: $1.(*ast.AttributesSpec),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	StatsOptionsOpt
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:               ast.AlterTableStatsOptions,
// C: 			StatsOptionsSpec: $1.(*ast.StatsOptionsSpec),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHECK" "PARTITION" AllOrPartitionNameList
	{

// C: 		yylex.AppendError(yylex.Errorf("The CHECK PARTITIONING clause is parsed but not implement yet."))
// C: 		parser.lastErrorAsWarn()
// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableCheckPartitions,
// C: 		}
// C: 		if $3 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $3.([]model.CIStr)
// C: 		}
// C: 		$$ = ret

// 第十九片：`CHECK PARTITION`（上游解析后仅发警告“parsed but not implement
// yet”）——显式拒绝。
yyerror(&@1, "unsupported: CHECK PARTITION");
YYERROR();
}
|	"COALESCE" "PARTITION" NoWriteToBinLogAliasOpt NUM
	{

// C: 		noWriteToBinlog := $3.(bool)
// C: 		if noWriteToBinlog {
// C: 			yylex.AppendError(yylex.Errorf("The NO_WRITE_TO_BINLOG option is parsed but ignored for now."))
// C: 			parser.lastErrorAsWarn()
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:              ast.AlterTableCoalescePartitions,
// C: 			NoWriteToBinlog: noWriteToBinlog,
// C: 			Num:             getUint64FromNUM($4),
// C: 		}

// 第十九片：`COALESCE PARTITION [NO_WRITE_TO_BINLOG] n` 直译（`Num` 镜像）。
let v_cp_nw = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_cp_num = match yyframe[(4) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::CoalescePartitions,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: v_cp_num as u64,
    on_all_partitions: false,
    no_write_to_binlog: v_cp_nw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"DROP" ColumnKeywordOpt IfExists ColumnName RestrictOrCascadeOpt
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists:      $3.(bool),
// C: 			Tp:            ast.AlterTableDropColumn,
// C: 			OldColumnName: $4.(*ast.ColumnName),
// C: 		}

// DDL 片：`ALTER TABLE t DROP [COLUMN] col`。
let v_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
if v_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ALTER TABLE DROP COLUMN 不支持
    // IF EXISTS（1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in ALTER TABLE DROP COLUMN");
    YYERROR();
}
let v_cn = match yyframe[(4) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@4, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropColumn,
    if_not_exists: false,
    if_exists: v_ie,
    new_columns: Vec::new(),
    old_column_name: Some(v_cn),
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"DROP" "PRIMARY" "KEY"
	{

// C: 		$$ = &ast.AlterTableSpec{Tp: ast.AlterTableDropPrimaryKey}

// DDL 剩余片：`DROP PRIMARY KEY` 直译（`AlterTableSpec{Tp:
// DropPrimaryKey}`，无载荷）。
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropPrimaryKey,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"DROP" "PARTITION" IfExists PartitionNameList %prec lowerThanComma
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists:       $3.(bool),
// C: 			Tp:             ast.AlterTableDropPartition,
// C: 			PartitionNames: $4.([]model.CIStr),
// C: 		}

// 第十九片：`DROP PARTITION [IF EXISTS] p0, …` 直译
// （`PartitionNames` 镜像为 `Vec<String>`，保留输入拼写）。
let v_dp_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
if v_dp_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 DROP PARTITION 不支持 IF EXISTS
    // （1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in DROP PARTITION");
    YYERROR();
}
let v_dp_names = match yyframe[(4) - 1].take_strings() {
    Some(p) => p,
    None => {
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropPartitions,
    if_not_exists: false,
    if_exists: v_dp_ie,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: v_dp_names,
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"FIRST" "PARTITION" "LESS" "THAN" '(' BitExpr ')' IfExists
	{

// C: 		partitionMethod := ast.PartitionMethod{Expr: $6}
// C: 		startOffset := parser.yyVAL.offset
// C: 		endOffset := parser.yylval.offset
// C: 		partitionMethod.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists:  $8.(bool),
// C: 			Tp:        ast.AlterTableDropFirstPartition,
// C: 			Partition: &ast.PartitionOptions{PartitionMethod: partitionMethod},
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: DROP FIRST PARTITION LESS THAN (TiDB-specific)");
YYERROR();
}
|	"DROP" "STATS_EXTENDED" IfExists Identifier
	{

// C: 		statsSpec := &ast.StatisticsSpec{
// C: 			StatsName: $4,
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableDropStatistics,
// C: 			IfExists:   $3.(bool),
// C: 			Statistics: statsSpec,
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: DROP STATS_EXTENDED (TiDB-specific)");
YYERROR();
}
|	"EXCHANGE" "PARTITION" Identifier "WITH" "TABLE" TableName WithValidationOpt
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:             ast.AlterTableExchangePartition,
// C: 			PartitionNames: []model.CIStr{model.NewCIStr($3)},
// C: 			NewTable:       $6.(*ast.TableName),
// C: 			WithValidation: $7.(bool),
// C: 		}

// 第十九片：`EXCHANGE PARTITION p WITH TABLE tbl [WITH|WITHOUT VALIDATION]`
// 直译（`WithValidation` 缺省 true，与上游 `WithValidationOpt` 空臂一致）。
let v_ep_name: String = $3;
let v_ep_tbl = match yyframe[(6) - 1].take_table_name() {
    Some(t) => t,
    None => {
        YYERROR();
        ast::TableName::default()
    }
};
let v_ep_val = match yyframe[(7) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        true
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::ExchangePartition,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: Some(v_ep_tbl),
    position: None,
    partition_names: vec![v_ep_name],
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: v_ep_val,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"TRUNCATE" "PARTITION" AllOrPartitionNameList
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableTruncatePartition,
// C: 		}
// C: 		if $3 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $3.([]model.CIStr)
// C: 		}
// C: 		$$ = ret

// 第十九片：`TRUNCATE PARTITION [ALL|p0, …]` 直译（`ALL` →
// `OnAllPartitions: true`，与上游 nil 判定同构）。
let v_tp_item: ast::Item = $3;
let (v_tp_all, v_tp_names) = match v_tp_item {
    ast::Item::Empty => (true, Vec::new()),
    ast::Item::Strings(p) => (false, p),
    _ => {
        yyerror(&@3, "unsupported: partition name list");
        YYERROR();
        (false, Vec::new())
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::TruncatePartitions,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: v_tp_names,
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: v_tp_all,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"OPTIMIZE" "PARTITION" NoWriteToBinLogAliasOpt AllOrPartitionNameList
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			NoWriteToBinlog: $3.(bool),
// C: 			Tp:              ast.AlterTableOptimizePartition,
// C: 		}
// C: 		if $4 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $4.([]model.CIStr)
// C: 		}
// C: 		$$ = ret

// 第十九片：`OPTIMIZE PARTITION [NO_WRITE_TO_BINLOG] [ALL|p0, …]` 直译。
let v_pw = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_pn_item: ast::Item = $4;
let (v_pn_all, v_pn_names) = match v_pn_item {
    ast::Item::Empty => (true, Vec::new()),
    ast::Item::Strings(p) => (false, p),
    _ => {
        yyerror(&@4, "unsupported: partition name list");
        YYERROR();
        (false, Vec::new())
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::OptimizePartitions,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: v_pn_names,
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: v_pn_all,
    no_write_to_binlog: v_pw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"REPAIR" "PARTITION" NoWriteToBinLogAliasOpt AllOrPartitionNameList
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			NoWriteToBinlog: $3.(bool),
// C: 			Tp:              ast.AlterTableRepairPartition,
// C: 		}
// C: 		if $4 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $4.([]model.CIStr)
// C: 		}
// C: 		$$ = ret

// 第十九片：`REPAIR PARTITION [NO_WRITE_TO_BINLOG] [ALL|p0, …]` 直译。
let v_pw = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_pn_item: ast::Item = $4;
let (v_pn_all, v_pn_names) = match v_pn_item {
    ast::Item::Empty => (true, Vec::new()),
    ast::Item::Strings(p) => (false, p),
    _ => {
        yyerror(&@4, "unsupported: partition name list");
        YYERROR();
        (false, Vec::new())
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RepairPartitions,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: v_pn_names,
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: v_pn_all,
    no_write_to_binlog: v_pw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"IMPORT" "PARTITION" AllOrPartitionNameList "TABLESPACE"
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableImportPartitionTablespace,
// C: 		}
// C: 		if $3 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $3.([]model.CIStr)
// C: 		}
// C: 		$$ = ret
// C: 		yylex.AppendError(yylex.Errorf("The IMPORT PARTITION TABLESPACE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：`IMPORT PARTITION TABLESPACE`（上游解析后按警告忽略——
// 任何存储引擎都不实现）——显式拒绝。
yyerror(&@1, "unsupported: IMPORT PARTITION TABLESPACE");
YYERROR();
}
|	"DISCARD" "PARTITION" AllOrPartitionNameList "TABLESPACE"
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableDiscardPartitionTablespace,
// C: 		}
// C: 		if $3 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $3.([]model.CIStr)
// C: 		}
// C: 		$$ = ret
// C: 		yylex.AppendError(yylex.Errorf("The DISCARD PARTITION TABLESPACE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：`DISCARD PARTITION TABLESPACE`（上游解析后按警告忽略）——显式拒绝。
yyerror(&@1, "unsupported: DISCARD PARTITION TABLESPACE");
YYERROR();
}
|	"IMPORT" "TABLESPACE"
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableImportTablespace,
// C: 		}
// C: 		$$ = ret
// C: 		yylex.AppendError(yylex.Errorf("The IMPORT TABLESPACE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：`IMPORT TABLESPACE`（上游解析后按警告忽略）——显式拒绝。
yyerror(&@1, "unsupported: IMPORT TABLESPACE");
YYERROR();
}
|	"DISCARD" "TABLESPACE"
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableDiscardTablespace,
// C: 		}
// C: 		$$ = ret
// C: 		yylex.AppendError(yylex.Errorf("The DISCARD TABLESPACE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：`DISCARD TABLESPACE`（上游解析后按警告忽略）——显式拒绝。
yyerror(&@1, "unsupported: DISCARD TABLESPACE");
YYERROR();
}
|	"REBUILD" "PARTITION" NoWriteToBinLogAliasOpt AllOrPartitionNameList
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp:              ast.AlterTableRebuildPartition,
// C: 			NoWriteToBinlog: $3.(bool),
// C: 		}
// C: 		if $4 == nil {
// C: 			ret.OnAllPartitions = true
// C: 		} else {
// C: 			ret.PartitionNames = $4.([]model.CIStr)
// C: 		}
// C: 		$$ = ret

// 第十九片：`REBUILD PARTITION [NO_WRITE_TO_BINLOG] [ALL|p0, …]` 直译。
let v_pw = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
let v_pn_item: ast::Item = $4;
let (v_pn_all, v_pn_names) = match v_pn_item {
    ast::Item::Empty => (true, Vec::new()),
    ast::Item::Strings(p) => (false, p),
    _ => {
        yyerror(&@4, "unsupported: partition name list");
        YYERROR();
        (false, Vec::new())
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RebuildPartitions,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: v_pn_names,
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: v_pn_all,
    no_write_to_binlog: v_pw,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"DROP" KeyOrIndex IfExists Identifier
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists: $3.(bool),
// C: 			Tp:       ast.AlterTableDropIndex,
// C: 			Name:     $4,
// C: 		}

// DDL 剩余片：`DROP [INDEX|KEY] [IF EXISTS] name` 直译（`Name` 镜像为
// `AlterTableSpec.name`；INDEX 与 KEY 两拼写同一节点，canonical 输出
// `DROP INDEX`）。
let v_di_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
if v_di_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ALTER TABLE DROP INDEX/KEY 不支持
    // IF EXISTS（1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in ALTER TABLE DROP INDEX");
    YYERROR();
}
let v_di_name: String = $4;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropIndex,
    if_not_exists: false,
    if_exists: v_di_ie,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: v_di_name,
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"DROP" "FOREIGN" "KEY" Symbol
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:   ast.AlterTableDropForeignKey,
// C: 			Name: $4,
// C: 		}

// DDL 剩余片：`DROP FOREIGN KEY name` 直译（`Name` 镜像为
// `AlterTableSpec.name`）。
let v_dfk_name: String = $4;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropForeignKey,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: v_dfk_name,
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ORDER" "BY" AlterOrderList %prec lowerThenOrder
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:          ast.AlterTableOrderByColumns,
// C: 			OrderByList: $3.([]*ast.AlterOrderItem),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DISABLE" "KEYS"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableDisableKeys,
// C: 		}

// 片 41：`ALTER TABLE t DISABLE KEYS` 直译。
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DisableKeys,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ENABLE" "KEYS"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableEnableKeys,
// C: 		}

// 片 41：`ALTER TABLE t ENABLE KEYS` 直译。
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::EnableKeys,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"MODIFY" ColumnKeywordOpt IfExists ColumnDef ColumnPosition
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists:   $3.(bool),
// C: 			Tp:         ast.AlterTableModifyColumn,
// C: 			NewColumns: []*ast.ColumnDef{$4.(*ast.ColumnDef)},
// C: 			Position:   $5.(*ast.ColumnPosition),
// C: 		}

// DDL 剩余片：`MODIFY [COLUMN] [IF EXISTS] def [pos]` 直译。
let v_mod_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
if v_mod_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ALTER TABLE MODIFY COLUMN 不支持
    // IF EXISTS（1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in ALTER TABLE MODIFY COLUMN");
    YYERROR();
}
let v_mod_cd = match yyframe[(4) - 1].take_column_def() {
    Some(c) => c,
    None => {
        yyerror(&@4, "unsupported: column definition");
        YYERROR();
        ast::ColumnDef::default()
    }
};
let v_mod_pos: ast::Item = $5;
let v_mod_pos = match v_mod_pos {
    ast::Item::Empty => None,
    ast::Item::ColumnPosition(p) => Some(p),
    _ => {
        yyerror(&@5, "unsupported: column position (FIRST/AFTER)");
        YYERROR();
        None
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::ModifyColumn,
    if_not_exists: false,
    if_exists: v_mod_ie,
    new_columns: vec![v_mod_cd],
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: v_mod_pos,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"CHANGE" ColumnKeywordOpt IfExists ColumnName ColumnDef ColumnPosition
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			IfExists:      $3.(bool),
// C: 			Tp:            ast.AlterTableChangeColumn,
// C: 			OldColumnName: $4.(*ast.ColumnName),
// C: 			NewColumns:    []*ast.ColumnDef{$5.(*ast.ColumnDef)},
// C: 			Position:      $6.(*ast.ColumnPosition),
// C: 		}

// DDL 剩余片：`CHANGE [COLUMN] [IF EXISTS] old def [pos]` 直译。
let v_chg_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
if v_chg_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 ALTER TABLE CHANGE COLUMN 不支持
    // IF EXISTS（1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in ALTER TABLE CHANGE COLUMN");
    YYERROR();
}
let v_chg_old = match yyframe[(4) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@4, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_chg_cd = match yyframe[(5) - 1].take_column_def() {
    Some(c) => c,
    None => {
        yyerror(&@5, "unsupported: column definition");
        YYERROR();
        ast::ColumnDef::default()
    }
};
let v_chg_pos: ast::Item = $6;
let v_chg_pos = match v_chg_pos {
    ast::Item::Empty => None,
    ast::Item::ColumnPosition(p) => Some(p),
    _ => {
        yyerror(&@6, "unsupported: column position (FIRST/AFTER)");
        YYERROR();
        None
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::ChangeColumn,
    if_not_exists: false,
    if_exists: v_chg_ie,
    new_columns: vec![v_chg_cd],
    old_column_name: Some(v_chg_old),
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: v_chg_pos,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ALTER" ColumnKeywordOpt ColumnName "SET" "DEFAULT" SignedLiteral
	{

// C: 		option := &ast.ColumnOption{Expr: $6}
// C: 		colDef := &ast.ColumnDef{
// C: 			Name:    $3.(*ast.ColumnName),
// C: 			Options: []*ast.ColumnOption{option},
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAlterColumn,
// C: 			NewColumns: []*ast.ColumnDef{colDef},
// C: 		}

// DDL 剩余片：`ALTER [COLUMN] col SET DEFAULT <signed literal>` 直译。
// 上游把默认值包成 `ColumnOption{DefaultValue}` 挂在单列 `ColumnDef` 上。
let v_ac_name = match yyframe[(3) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_ac_lit: ast::Expr = $6;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AlterColumn,
    if_not_exists: false,
    if_exists: false,
    new_columns: vec![ast::ColumnDef {
        name: v_ac_name,
        tp: ast::FieldType::default(),
        options: vec![ast::ColumnOption {
            tp: ast::ColumnOptionType::DefaultValue,
            expr: Some(v_ac_lit),
            constraint_name: String::new(),
            enforced: false,
    stored: false,
    refer: None,
            str_value: String::new(),
            offset: @5.first,
        }],
        offset: @3.first,
    }],
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ALTER" ColumnKeywordOpt ColumnName "SET" "DEFAULT" '(' Expression ')'
	{

// C: 		option := &ast.ColumnOption{Expr: $7}
// C: 		colDef := &ast.ColumnDef{
// C: 			Name:    $3.(*ast.ColumnName),
// C: 			Options: []*ast.ColumnOption{option},
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAlterColumn,
// C: 			NewColumns: []*ast.ColumnDef{colDef},
// C: 		}

// DDL 剩余片：`ALTER [COLUMN] col SET DEFAULT (expr)` 直译。源里的显式
// 括号按本片惯例承载为 `ParenthesesExpr`（同 `SimpleExpr: '(' Expression
// ')'`），canonical 输出 `SET DEFAULT (expr)` 后再解析同构。
let v_acp_name = match yyframe[(3) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_acp_expr: ast::Expr = $7;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AlterColumn,
    if_not_exists: false,
    if_exists: false,
    new_columns: vec![ast::ColumnDef {
        name: v_acp_name,
        tp: ast::FieldType::default(),
        options: vec![ast::ColumnOption {
            tp: ast::ColumnOptionType::DefaultValue,
            expr: Some(ast::Expr::ParenthesesExpr(ast::ParenthesesExpr {
                expr: Box::new(v_acp_expr),
                offset: @6.first,
            })),
            constraint_name: String::new(),
            enforced: false,
    stored: false,
    refer: None,
            str_value: String::new(),
            offset: @5.first,
        }],
        offset: @3.first,
    }],
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ALTER" ColumnKeywordOpt ColumnName "DROP" "DEFAULT"
	{

// C: 		colDef := &ast.ColumnDef{
// C: 			Name: $3.(*ast.ColumnName),
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAlterColumn,
// C: 			NewColumns: []*ast.ColumnDef{colDef},
// C: 		}

// DDL 剩余片：`ALTER [COLUMN] col DROP DEFAULT` 直译（无 DEFAULT 选项的
// 单列 `ColumnDef`）。
let v_acd_name = match yyframe[(3) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::AlterColumn,
    if_not_exists: false,
    if_exists: false,
    new_columns: vec![ast::ColumnDef {
        name: v_acd_name,
        tp: ast::FieldType::default(),
        options: Vec::new(),
        offset: @3.first,
    }],
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"RENAME" "COLUMN" Identifier "TO" Identifier
	{

// C: 		oldColName := &ast.ColumnName{Name: model.NewCIStr($3)}
// C: 		newColName := &ast.ColumnName{Name: model.NewCIStr($5)}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:            ast.AlterTableRenameColumn,
// C: 			OldColumnName: oldColName,
// C: 			NewColumnName: newColName,
// C: 		}

// DDL 剩余片：`RENAME COLUMN old TO new` 直译。
let v_rc_old: String = $3;
let v_rc_new: String = $5;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RenameColumn,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: Some(ast::ColumnName {
        schema: String::new(),
        table: String::new(),
        name: v_rc_old,
    }),
    new_column_name: Some(ast::ColumnName {
        schema: String::new(),
        table: String::new(),
        name: v_rc_new,
    }),
    constraint: None,
    name: String::new(),
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"RENAME" "TO" TableName
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:       ast.AlterTableRenameTable,
// C: 			NewTable: $3.(*ast.TableName),
// C: 		}

// DDL 剩余片：`RENAME TO tbl` 直译（canonical 统一输出 `RENAME TO`）。
let v_rt_to = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RenameTable,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: Some(v_rt_to),
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"RENAME" EqOpt TableName
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:       ast.AlterTableRenameTable,
// C: 			NewTable: $3.(*ast.TableName),
// C: 		}

// DDL 剩余片：`RENAME [=] tbl` 直译（同一 `RenameTable` 节点，canonical
// 归一为 `RENAME TO` 拼写）。
let v_rt_eq = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RenameTable,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: Some(v_rt_eq),
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"RENAME" "AS" TableName
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:       ast.AlterTableRenameTable,
// C: 			NewTable: $3.(*ast.TableName),
// C: 		}

// DDL 剩余片：`RENAME AS tbl` 直译（同一 `RenameTable` 节点，canonical
// 归一为 `RENAME TO` 拼写）。
let v_rt_as = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RenameTable,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: String::new(),
    new_table: Some(v_rt_as),
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"RENAME" KeyOrIndex Identifier "TO" Identifier
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:      ast.AlterTableRenameIndex,
// C: 			FromKey: model.NewCIStr($3),
// C: 			ToKey:   model.NewCIStr($5),
// C: 		}

// DDL 剩余片：`RENAME [INDEX|KEY] a TO b` 直译（上游 `FromKey`/`ToKey`
// 镜像为 `name` + `new_column_name`——本片 `AlterTableSpec` 没有
// FromKey/ToKey 字段，用 `name`（源索引名）与 `new_column_name.name`
// （目标索引名）承载，canonical 输出 `RENAME INDEX a TO b`）。
let v_ri_from: String = $3;
let v_ri_to: String = $5;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::RenameIndex,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: Some(ast::ColumnName {
        schema: String::new(),
        table: String::new(),
        name: v_ri_to,
    }),
    constraint: None,
    name: v_ri_from,
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	LockClause
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:       ast.AlterTableLock,
// C: 			LockType: $1.(ast.LockType),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	Writeable
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:        ast.AlterTableWriteable,
// C: 			Writeable: $1.(bool),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	AlgorithmClause
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:        ast.AlterTableAlgorithm,
// C: 			Algorithm: $1.(ast.AlgorithmType),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FORCE"
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableForce,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH" "VALIDATION"
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableWithValidation,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITHOUT" "VALIDATION"
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableWithoutValidation,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
// Added in MySQL 8.0.13, see: https://dev.mysql.com/doc/refman/8.0/en/keywords.html for details
|	"SECONDARY_LOAD"
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableSecondaryLoad,
// C: 		}
// C: 		yylex.AppendError(yylex.Errorf("The SECONDARY_LOAD clause is parsed but not implement yet."))
// C: 		parser.lastErrorAsWarn()

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
// Added in MySQL 8.0.13, see: https://dev.mysql.com/doc/refman/8.0/en/keywords.html for details
|	"SECONDARY_UNLOAD"
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableSecondaryUnload,
// C: 		}
// C: 		yylex.AppendError(yylex.Errorf("The SECONDARY_UNLOAD VALIDATION clause is parsed but not implement yet."))
// C: 		parser.lastErrorAsWarn()

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" CheckConstraintKeyword Identifier EnforcedOrNot
	{

// C: 		c := &ast.Constraint{
// C: 			Name:     $3,
// C: 			Enforced: $4.(bool),
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableAlterCheck,
// C: 			Constraint: c,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" CheckConstraintKeyword Identifier
	{

// C: 		// Parse it and ignore it. Just for compatibility.
// C: 		c := &ast.Constraint{
// C: 			Name: $3,
// C: 		}
// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableDropCheck,
// C: 			Constraint: c,
// C: 		}

// DDL 剩余片：`DROP [CHECK|CONSTRAINT] name` 直译。上游把名字包进空
// `Constraint`（`Constraint.Name`）；本片 `AlterTableSpec` 没有 Check 变体
// 的 Constraint 载荷，镜像为 `name` 字段（`CHECK` 与 `CONSTRAINT` 两拼写
// 同一节点，canonical 输出 `DROP CHECK`）。
let v_dck_name: String = $3;
$$ = ast::Item::AlterTableSpec(ast::AlterTableSpec {
    tp: ast::AlterTableType::DropCheck,
    if_not_exists: false,
    if_exists: false,
    new_columns: Vec::new(),
    old_column_name: None,
    new_column_name: None,
    constraint: None,
    name: v_dck_name,
    new_table: None,
    position: None,
    partition_names: Vec::new(),
    part_definitions: Vec::new(),
    num: 0,
    on_all_partitions: false,
    no_write_to_binlog: false,
    with_validation: false,
    options: Vec::new(),
    offset: @1.first,
});
}
|	"ALTER" "INDEX" Identifier IndexInvisible
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp:         ast.AlterTableIndexInvisible,
// C: 			IndexName:  model.NewCIStr($3),
// C: 			Visibility: $4.(ast.IndexVisibility),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
// 	Support caching or non-caching a table in memory for tidb, It can be found in the official Oracle document, see: https://docs.oracle.com/database/121/SQLRF/statements_3001.htm
|	"CACHE"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableCache,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOCACHE"
	{

// C: 		$$ = &ast.AlterTableSpec{
// C: 			Tp: ast.AlterTableNoCache,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ReorganizePartitionRuleOpt:
	/* empty */ %prec lowerThanRemove
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp:              ast.AlterTableReorganizePartition,
// C: 			OnAllPartitions: true,
// C: 		}
// C: 		$$ = ret

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PartitionNameList "INTO" '(' PartitionDefinitionList ')'
	{

// C: 		ret := &ast.AlterTableSpec{
// C: 			Tp:              ast.AlterTableReorganizePartition,
// C: 			PartitionNames:  $1.([]model.CIStr),
// C: 			PartDefinitions: $4.([]*ast.PartitionDefinition),
// C: 		}
// C: 		$$ = ret

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AllOrPartitionNameList:
	"ALL"
	{

// C: 		$$ = nil

// 第十九片：`ALL`（nil 镜像；消费臂置 `OnAllPartitions: true`）。
$$ = ast::Item::Empty;
}
|	PartitionNameList %prec lowerThanComma

WithValidationOpt:
	{

// C: 		$$ = true

// 第十九片：未写 WITH/WITHOUT VALIDATION（缺省 true，与上游一致）。
$$ = ast::Item::Bool(true);
}
|	WithValidation

WithValidation:
	"WITH" "VALIDATION"
	{

// C: 		$$ = true

// 第十九片：`WITH VALIDATION`。
$$ = ast::Item::Bool(true);
}
|	"WITHOUT" "VALIDATION"
	{

// C: 		$$ = false

// 第十九片：`WITHOUT VALIDATION`（canonical 由 EXCHANGE PARTITION 臂在
// `WithValidation == false` 时重建 WITHOUT VALIDATION 后缀）。
$$ = ast::Item::Bool(false);
}

WithClustered:
	"CLUSTERED"
	{

// C: 		$$ = model.PrimaryKeyTypeClustered

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NONCLUSTERED"
	{

// C: 		$$ = model.PrimaryKeyTypeNonClustered

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

GlobalOrLocalOpt:
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCAL"
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GLOBAL"
	{

// C: 		$$ = "Global"

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlgorithmClause:
	"ALGORITHM" EqOpt "DEFAULT"
	{

// C: 		$$ = ast.AlgorithmTypeDefault

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALGORITHM" EqOpt "COPY"
	{

// C: 		$$ = ast.AlgorithmTypeCopy

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALGORITHM" EqOpt "INPLACE"
	{

// C: 		$$ = ast.AlgorithmTypeInplace

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALGORITHM" EqOpt "INSTANT"
	{

// C: 		$$ = ast.AlgorithmTypeInstant

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALGORITHM" EqOpt identifier
	{

// C: 		yylex.AppendError(ErrUnknownAlterAlgorithm.GenWithStackByArgs($1))
// C: 		return 1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

LockClause:
	"LOCK" EqOpt "DEFAULT"
	{

// C: 		$$ = ast.LockTypeDefault

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCK" EqOpt Identifier
	{

// C: 		id := strings.ToUpper($3)

// C: 		if id == "NONE" {
// C: 			$$ = ast.LockTypeNone
// C: 		} else if id == "SHARED" {
// C: 			$$ = ast.LockTypeShared
// C: 		} else if id == "EXCLUSIVE" {
// C: 			$$ = ast.LockTypeExclusive
// C: 		} else {
// C: 			yylex.AppendError(ErrUnknownAlterLock.GenWithStackByArgs($3))
// C: 			return 1
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

Writeable:
	"READ" "WRITE"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"READ" "ONLY"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

KeyOrIndex:
	"KEY"
|	"INDEX"

KeyOrIndexOpt:
	{}
|	KeyOrIndex

ColumnKeywordOpt:
	/* empty */ %prec empty
	{}
|	"COLUMN"

ColumnPosition:
	{

// C: 		$$ = &ast.ColumnPosition{Tp: ast.ColumnPositionNone}

$$ = ast::Item::Empty;
}
|	"FIRST"
	{

// C: 		$$ = &ast.ColumnPosition{Tp: ast.ColumnPositionFirst}

// DDL 剩余片：`FIRST` 列位置直译（`ast.ColumnPosition{Tp: First}`）。
$$ = ast::Item::ColumnPosition(ast::ColumnPosition {
    tp: ast::ColumnPositionType::First,
    relative_column: String::new(),
    offset: @1.first,
});
}
|	"AFTER" ColumnName
	{

// C: 		$$ = &ast.ColumnPosition{
// C: 			Tp:             ast.ColumnPositionAfter,
// C: 			RelativeColumn: $2.(*ast.ColumnName).Name,
// C: 		}

// DDL 剩余片：`AFTER col` 列位置直译（`RelativeColumn` 取列名部分，与
// 上游 `$2.(*ast.ColumnName).Name` 同形）。
let v_after_cn = match yyframe[(2) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
$$ = ast::Item::ColumnPosition(ast::ColumnPosition {
    tp: ast::ColumnPositionType::After,
    relative_column: v_after_cn.name,
    offset: @1.first,
});
}

AlterTableSpecListOpt:
	/* empty */
	{

// C: 		$$ = make([]*ast.AlterTableSpec, 0, 1)

$$ = ast::Item::AlterTableSpecs(Vec::new());
}
|	AlterTableSpecList

AlterTableSpecList:
	AlterTableSpec
	{

// C: 		$$ = []*ast.AlterTableSpec{$1.(*ast.AlterTableSpec)}

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::AlterTableSpec(s) => ast::Item::AlterTableSpecs(vec![s]),
    _ => {
        yyerror(&@1, "unsupported: alter table specification");
        YYERROR();
        ast::Item::AlterTableSpecs(Vec::new())
    }
};
}
|	AlterTableSpecList ',' AlterTableSpec
	{

// C: 		$$ = append($1.([]*ast.AlterTableSpec), $3.(*ast.AlterTableSpec))

let mut v_list = match yyframe[(1) - 1].take_alter_specs() {
    Some(s) => s,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_spec_item: ast::Item = $3;
match v_spec_item {
    ast::Item::AlterTableSpec(s) => v_list.push(s),
    _ => {
        yyerror(&@3, "unsupported: alter table specification");
        YYERROR();
    }
}
$$ = ast::Item::AlterTableSpecs(v_list);
}

PartitionNameList:
	Identifier
	{

// C: 		$$ = []model.CIStr{model.NewCIStr($1)}

// DDL 剩余片：分区名清单直译（保留输入拼写，与 `model.CIStr` 展平口径
// 一致——本片不做大小写折叠，见 docs“词法偏差”）。
let v_part_name: String = $1;
$$ = ast::Item::Strings(vec![v_part_name]);
}
|	PartitionNameList ',' Identifier
	{

// C: 		$$ = append($1.([]model.CIStr), model.NewCIStr($3))

// DDL 剩余片：追加分区名。
let mut v_parts = match yyframe[(1) - 1].take_strings() {
    Some(p) => p,
    None => {
        yyerror(&@1, "unsupported: PARTITION name list");
        YYERROR();
        Vec::new()
    }
};
let v_part_name: String = $3;
v_parts.push(v_part_name);
$$ = ast::Item::Strings(v_parts);
}

ConstraintKeywordOpt:
	/* empty */ %prec empty
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"CONSTRAINT"
	{

// C: 		$$ = nil

$$ = ast::Item::Str(String::new());
}
|	"CONSTRAINT" Symbol
	{

// C: 		$$ = $2

let v_sym: String = $2;
$$ = ast::Item::Str(v_sym);
}

Symbol:
	Identifier

/**************************************RenameTableStmt***************************************
 * See http://dev.mysql.com/doc/refman/5.7/en/rename-table.html
 *
 * RENAME TABLE
 *     tbl_name TO new_tbl_name
 *     [, tbl_name2 TO new_tbl_name2] ...
 *******************************************************************************************/
RenameTableStmt:
	"RENAME" "TABLE" TableToTableList
	{

// C: 		$$ = &ast.RenameTableStmt{
// C: 			TableToTables: $3.([]*ast.TableToTable),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TableToTableList:
	TableToTable
	{

// C: 		$$ = []*ast.TableToTable{$1.(*ast.TableToTable)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	TableToTableList ',' TableToTable
	{

// C: 		$$ = append($1.([]*ast.TableToTable), $3.(*ast.TableToTable))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TableToTable:
	TableName "TO" TableName
	{

// C: 		$$ = &ast.TableToTable{
// C: 			OldTable: $1.(*ast.TableName),
// C: 			NewTable: $3.(*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/**************************************RenameUserStmt***************************************
 * See https://dev.mysql.com/doc/refman/5.7/en/rename-user.html
 *
 * RENAME USER
 *     old_user TO new_user
 *     [, old_user2 TO new_user2] ...
 *******************************************************************************************/
RenameUserStmt:
	"RENAME" "USER" UserToUserList
	{

// C: 		$$ = &ast.RenameUserStmt{
// C: 			UserToUsers: $3.([]*ast.UserToUser),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UserToUserList:
	UserToUser
	{

// C: 		$$ = []*ast.UserToUser{$1.(*ast.UserToUser)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	UserToUserList ',' UserToUser
	{

// C: 		$$ = append($1.([]*ast.UserToUser), $3.(*ast.UserToUser))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UserToUser:
	Username "TO" Username
	{

// C: 		$$ = &ast.UserToUser{
// C: 			OldUser: $1.(*auth.UserIdentity),
// C: 			NewUser: $3.(*auth.UserIdentity),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Recover Table Statement
 *
 *  Example:
 *      RECOVER TABLE t1;
 *      RECOVER TABLE BY JOB 100;
 *
 *******************************************************************/
RecoverTableStmt:
	"RECOVER" "TABLE" "BY" "JOB" Int64Num
	{

// C: 		$$ = &ast.RecoverTableStmt{
// C: 			JobID: $5.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOVER" "TABLE" TableName
	{

// C: 		$$ = &ast.RecoverTableStmt{
// C: 			Table: $3.(*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOVER" "TABLE" TableName Int64Num
	{

// C: 		$$ = &ast.RecoverTableStmt{
// C: 			Table:  $3.(*ast.TableName),
// C: 			JobNum: $4.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  FLASHBACK [CLUSTER | DATABASE | TABLE] TO TIMESTAMP
 *
 *  Example:
 *
 *******************************************************************/
FlashbackToTimestampStmt:
	"FLASHBACK" "CLUSTER" toTimestamp stringLit
	{

// C: 		$$ = &ast.FlashBackToTimestampStmt{
// C: 			FlashbackTS:  ast.NewValueExpr($4, "", ""),
// C: 			FlashbackTSO: 0,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FLASHBACK" "TABLE" TableNameList toTimestamp stringLit
	{

// C: 		$$ = &ast.FlashBackToTimestampStmt{
// C: 			Tables:       $3.([]*ast.TableName),
// C: 			FlashbackTS:  ast.NewValueExpr($5, "", ""),
// C: 			FlashbackTSO: 0,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FLASHBACK" DatabaseSym DBName toTimestamp stringLit
	{

// C: 		$$ = &ast.FlashBackToTimestampStmt{
// C: 			DBName:       model.NewCIStr($3),
// C: 			FlashbackTS:  ast.NewValueExpr($5, "", ""),
// C: 			FlashbackTSO: 0,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FLASHBACK" "CLUSTER" toTSO LengthNum
	{

// C: 		if tsoValue, ok := $4.(uint64); ok && tsoValue > 0 {
// C: 			$$ = &ast.FlashBackToTimestampStmt{
// C: 				FlashbackTSO: tsoValue,
// C: 			}
// C: 		} else {
// C: 			yylex.AppendError(yylex.Errorf("Invalid TSO value provided: %d", $4))
// C: 			return 1
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FLASHBACK" "TABLE" TableNameList toTSO LengthNum
	{

// C: 		if tsoValue, ok := $5.(uint64); ok && tsoValue > 0 {
// C: 			$$ = &ast.FlashBackToTimestampStmt{
// C: 				Tables:       $3.([]*ast.TableName),
// C: 				FlashbackTSO: tsoValue,
// C: 			}
// C: 		} else {
// C: 			yylex.AppendError(yylex.Errorf("Invalid TSO value provided: %d", $5))
// C: 			return 1
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FLASHBACK" DatabaseSym DBName toTSO LengthNum
	{

// C: 		if tsoValue, ok := $5.(uint64); ok && tsoValue > 0 {
// C: 			$$ = &ast.FlashBackToTimestampStmt{
// C: 				DBName:       model.NewCIStr($3),
// C: 				FlashbackTSO: tsoValue,
// C: 			}
// C: 		} else {
// C: 			yylex.AppendError(yylex.Errorf("Invalid TSO value provided: %d", $5))
// C: 			return 1
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Flush Back Table Statement
 *
 *  Example:
 *
 *******************************************************************/
FlashbackTableStmt:
	"FLASHBACK" "TABLE" TableName FlashbackToNewName
	{

// C: 		$$ = &ast.FlashBackTableStmt{
// C: 			Table:   $3.(*ast.TableName),
// C: 			NewName: $4,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

FlashbackToNewName:
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TO" Identifier
	{

// C: 		$$ = $2

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Flush Back Database Statement
 *
 *  Example:
 *      FLASHBACK DATABASE/SCHEMA DBName TO newDBName
 *
 *******************************************************************/
FlashbackDatabaseStmt:
	"FLASHBACK" DatabaseSym DBName FlashbackToNewName
	{

// C: 		$$ = &ast.FlashBackDatabaseStmt{
// C: 			DBName:  model.NewCIStr($3),
// C: 			NewName: $4,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Split index region statement
 *
 *  Example:
 *      SPLIT TABLE table_name INDEX index_name BY (val1...),(val2...)...
 *
 *******************************************************************/
SplitRegionStmt:
	"SPLIT" SplitSyntaxOption "TABLE" TableName PartitionNameListOpt SplitOption
	{

// C: 		$$ = &ast.SplitRegionStmt{
// C: 			SplitSyntaxOpt: $2.(*ast.SplitSyntaxOption),
// C: 			Table:          $4.(*ast.TableName),
// C: 			PartitionNames: $5.([]model.CIStr),
// C: 			SplitOpt:       $6.(*ast.SplitOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SPLIT" SplitSyntaxOption "TABLE" TableName PartitionNameListOpt "INDEX" Identifier SplitOption
	{

// C: 		$$ = &ast.SplitRegionStmt{
// C: 			SplitSyntaxOpt: $2.(*ast.SplitSyntaxOption),
// C: 			Table:          $4.(*ast.TableName),
// C: 			PartitionNames: $5.([]model.CIStr),
// C: 			IndexName:      model.NewCIStr($7),
// C: 			SplitOpt:       $8.(*ast.SplitOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SplitOption:
	"BETWEEN" RowValue "AND" RowValue "REGIONS" Int64Num
	{

// C: 		$$ = &ast.SplitOption{
// C: 			Lower: $2.([]ast.ExprNode),
// C: 			Upper: $4.([]ast.ExprNode),
// C: 			Num:   $6.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BY" ValuesList
	{

// C: 		$$ = &ast.SplitOption{
// C: 			ValueLists: $2.([][]ast.ExprNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SplitSyntaxOption:
	/* empty */
	{

// C: 		$$ = &ast.SplitSyntaxOption{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REGION" "FOR"
	{

// C: 		$$ = &ast.SplitSyntaxOption{
// C: 			HasRegionFor: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PARTITION"
	{

// C: 		$$ = &ast.SplitSyntaxOption{
// C: 			HasPartition: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REGION" "FOR" "PARTITION"
	{

// C: 		$$ = &ast.SplitSyntaxOption{
// C: 			HasRegionFor: true,
// C: 			HasPartition: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AnalyzeTableStmt:
	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableNameList AllColumnsOrPredicateColumnsOpt AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{TableNames: $4.([]*ast.TableName), NoWriteToBinLog: $2.(bool), ColumnChoice: $5.(model.ColumnChoice), AnalyzeOpts: $6.([]ast.AnalyzeOpt)}

// 片 40：MySQL 26.10 接受普通 `ANALYZE [NO_WRITE_TO_BINLOG|LOCAL] TABLE tbl, …`；
// TiDB 列选择/`WITH` 选项（COLUMNS/ALL COLUMNS/PREDICATE COLUMNS/WITH n BUCKETS…）
// 为 1064（探针确认），这里显式 Syntax 拒绝。
let v_nw = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@2, "unsupported: ANALYZE NO_WRITE_TO_BINLOG"); YYERROR(); false }
};
let v_tables = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::TableNames(t) => t,
    _ => { yyerror(&@4, "unsupported: ANALYZE table names"); YYERROR(); Vec::new() }
};
let v_choice = match std::mem::replace(&mut yyframe[(5) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeColumnChoice(c) => c,
    _ => { yyerror(&@5, "unsupported: ANALYZE column choice"); YYERROR(); ast::ColumnChoice::DefaultChoice }
};
let v_opts = match std::mem::replace(&mut yyframe[(6) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpts(o) => o,
    _ => { yyerror(&@6, "unsupported: ANALYZE options"); YYERROR(); Vec::new() }
};
if v_choice != ast::ColumnChoice::DefaultChoice {
    yyerror(&@5, "You have an error in your SQL syntax");
    YYERROR();
}
if !v_opts.is_empty() {
    yyerror(&@6, "You have an error in your SQL syntax");
    YYERROR();
}
(yyval).statement = ast::Statement::AnalyzeTable(Box::new(ast::AnalyzeTableStmt {
    table_names: v_tables,
    no_write_to_binlog: v_nw,
    column_names: Vec::new(),
    column_choice: v_choice,
    index_names: Vec::new(),
    index_flag: false,
    incremental: false,
    partition_names: Vec::new(),
    histogram_operation: ast::HistogramOperation::None,
    analyze_opts: v_opts,
    offset: @1.first,
}));
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableName "INDEX" IndexNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{TableNames: []*ast.TableName{$4.(*ast.TableName)}, NoWriteToBinLog: $2.(bool), IndexNames: $6.([]model.CIStr), IndexFlag: true, AnalyzeOpts: $7.([]ast.AnalyzeOpt)}

yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "INCREMENTAL" "TABLE" TableName "INDEX" IndexNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{TableNames: []*ast.TableName{$5.(*ast.TableName)}, NoWriteToBinLog: $2.(bool), IndexNames: $7.([]model.CIStr), IndexFlag: true, Incremental: true, AnalyzeOpts: $8.([]ast.AnalyzeOpt)}

yyerror(&@3, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableName "PARTITION" PartitionNameList AllColumnsOrPredicateColumnsOpt AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{TableNames: []*ast.TableName{$4.(*ast.TableName)}, NoWriteToBinLog: $2.(bool), PartitionNames: $6.([]model.CIStr), ColumnChoice: $7.(model.ColumnChoice), AnalyzeOpts: $8.([]ast.AnalyzeOpt)}

yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableName "PARTITION" PartitionNameList "INDEX" IndexNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:      []*ast.TableName{$4.(*ast.TableName)},
// C: 			NoWriteToBinLog: $2.(bool),
// C: 			PartitionNames:  $6.([]model.CIStr),
// C: 			IndexNames:      $8.([]model.CIStr),
// C: 			IndexFlag:       true,
// C: 			AnalyzeOpts:     $9.([]ast.AnalyzeOpt),
// C: 		}

yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "INCREMENTAL" "TABLE" TableName "PARTITION" PartitionNameList "INDEX" IndexNameList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:      []*ast.TableName{$5.(*ast.TableName)},
// C: 			NoWriteToBinLog: $2.(bool),
// C: 			PartitionNames:  $7.([]model.CIStr),
// C: 			IndexNames:      $9.([]model.CIStr),
// C: 			IndexFlag:       true,
// C: 			Incremental:     true,
// C: 			AnalyzeOpts:     $10.([]ast.AnalyzeOpt),
// C: 		}

yyerror(&@3, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableNameList "UPDATE" "HISTOGRAM" "ON" IdentList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:         []*ast.TableName{$4.(*ast.TableName)},
// C: 			NoWriteToBinLog:    $2.(bool),
// C: 			ColumnNames:        $8.([]model.CIStr),
// C: 			AnalyzeOpts:        $9.([]ast.AnalyzeOpt),
// C: 			HistogramOperation: ast.HistogramOperationUpdate,
// C: 		}

// 片 40：MySQL 26.10 的 `UPDATE HISTOGRAM ON cols [WITH n BUCKETS]`：
// 唯一允许的 AnalyzeOpt 是单个 `n BUCKETS`（`TOPN`/`CMSKETCH`/`SAMPLES`/
// `SAMPLERATE` 与多选项均 1064，探针确认）。
let v_nw = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@2, "unsupported: ANALYZE NO_WRITE_TO_BINLOG"); YYERROR(); false }
};
let v_tables = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::TableNames(t) => t,
    _ => { yyerror(&@4, "unsupported: ANALYZE table names"); YYERROR(); Vec::new() }
};
let v_cols = match std::mem::replace(&mut yyframe[(8) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(c) => c,
    _ => { yyerror(&@8, "unsupported: ANALYZE histogram columns"); YYERROR(); Vec::new() }
};
let v_opts = match std::mem::replace(&mut yyframe[(9) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpts(o) => o,
    _ => { yyerror(&@9, "unsupported: ANALYZE options"); YYERROR(); Vec::new() }
};
if !v_opts.is_empty()
    && (v_opts.len() != 1 || v_opts[0].tp != ast::AnalyzeOptType::NumBuckets)
{
    yyerror(&@9, "You have an error in your SQL syntax");
    YYERROR();
}
(yyval).statement = ast::Statement::AnalyzeTable(Box::new(ast::AnalyzeTableStmt {
    table_names: v_tables,
    no_write_to_binlog: v_nw,
    column_names: v_cols,
    column_choice: ast::ColumnChoice::DefaultChoice,
    index_names: Vec::new(),
    index_flag: false,
    incremental: false,
    partition_names: Vec::new(),
    histogram_operation: ast::HistogramOperation::Update,
    analyze_opts: v_opts,
    offset: @1.first,
}));
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableNameList "DROP" "HISTOGRAM" "ON" IdentList
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:         []*ast.TableName{$4.(*ast.TableName)},
// C: 			NoWriteToBinLog:    $2.(bool),
// C: 			ColumnNames:        $8.([]model.CIStr),
// C: 			HistogramOperation: ast.HistogramOperationDrop,
// C: 		}

let v_nw = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@2, "unsupported: ANALYZE NO_WRITE_TO_BINLOG"); YYERROR(); false }
};
let v_tables = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::TableNames(t) => t,
    _ => { yyerror(&@4, "unsupported: ANALYZE table names"); YYERROR(); Vec::new() }
};
let v_cols = match std::mem::replace(&mut yyframe[(8) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(c) => c,
    _ => { yyerror(&@8, "unsupported: ANALYZE histogram columns"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::AnalyzeTable(Box::new(ast::AnalyzeTableStmt {
    table_names: v_tables,
    no_write_to_binlog: v_nw,
    column_names: v_cols,
    column_choice: ast::ColumnChoice::DefaultChoice,
    index_names: Vec::new(),
    index_flag: false,
    incremental: false,
    partition_names: Vec::new(),
    histogram_operation: ast::HistogramOperation::Drop,
    analyze_opts: Vec::new(),
    offset: @1.first,
}));
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableName "COLUMNS" IdentList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:      []*ast.TableName{$4.(*ast.TableName)},
// C: 			NoWriteToBinLog: $2.(bool),
// C: 			ColumnNames:     $6.([]model.CIStr),
// C: 			ColumnChoice:    model.ColumnList,
// C: 			AnalyzeOpts:     $7.([]ast.AnalyzeOpt)}

yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}
|	"ANALYZE" NoWriteToBinLogAliasOpt "TABLE" TableName "PARTITION" PartitionNameList "COLUMNS" IdentList AnalyzeOptionListOpt
	{

// C: 		$$ = &ast.AnalyzeTableStmt{
// C: 			TableNames:      []*ast.TableName{$4.(*ast.TableName)},
// C: 			NoWriteToBinLog: $2.(bool),
// C: 			PartitionNames:  $6.([]model.CIStr),
// C: 			ColumnNames:     $8.([]model.CIStr),
// C: 			ColumnChoice:    model.ColumnList,
// C: 			AnalyzeOpts:     $9.([]ast.AnalyzeOpt)}

yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}

AllColumnsOrPredicateColumnsOpt:
	/* empty */
	{

// C: 		$$ = model.DefaultChoice

(yyval).item = ast::Item::AnalyzeColumnChoice(ast::ColumnChoice::DefaultChoice);
}
|	"ALL" "COLUMNS"
	{

// C: 		$$ = model.AllColumns

(yyval).item = ast::Item::AnalyzeColumnChoice(ast::ColumnChoice::AllColumns);
}
|	"PREDICATE" "COLUMNS"
	{

// C: 		$$ = model.PredicateColumns

(yyval).item = ast::Item::AnalyzeColumnChoice(ast::ColumnChoice::PredicateColumns);
}

AnalyzeOptionListOpt:
	{

// C: 		$$ = []ast.AnalyzeOpt{}

(yyval).item = ast::Item::AnalyzeOpts(Vec::new());
}
|	"WITH" AnalyzeOptionList
	{

// C: 		$$ = $2.([]ast.AnalyzeOpt)

let v_opts = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpts(o) => o,
    _ => { yyerror(&@2, "unsupported: ANALYZE options"); YYERROR(); Vec::new() }
};
(yyval).item = ast::Item::AnalyzeOpts(v_opts);
}

AnalyzeOptionList:
	AnalyzeOption
	{

// C: 		$$ = []ast.AnalyzeOpt{$1.(ast.AnalyzeOpt)}

let v_opt = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpt(o) => o,
    _ => { yyerror(&@1, "unsupported: ANALYZE option"); YYERROR(); ast::AnalyzeOpt { tp: ast::AnalyzeOptType::NumBuckets, value: ast::Expr::Empty } }
};
(yyval).item = ast::Item::AnalyzeOpts(vec![v_opt]);
}
|	AnalyzeOptionList ',' AnalyzeOption
	{

// C: 		$$ = append($1.([]ast.AnalyzeOpt), $3.(ast.AnalyzeOpt))

let mut v_opts = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpts(o) => o,
    _ => { yyerror(&@1, "unsupported: ANALYZE option list"); YYERROR(); Vec::new() }
};
let v_opt = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::AnalyzeOpt(o) => o,
    _ => { yyerror(&@3, "unsupported: ANALYZE option"); YYERROR(); ast::AnalyzeOpt { tp: ast::AnalyzeOptType::NumBuckets, value: ast::Expr::Empty } }
};
v_opts.push(v_opt);
(yyval).item = ast::Item::AnalyzeOpts(v_opts);
}

AnalyzeOption:
	NUM "BUCKETS"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptNumBuckets, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::NumBuckets, value: v_value });
}
|	NUM "TOPN"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptNumTopN, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::NumTopN, value: v_value });
}
|	NUM "CMSKETCH" "DEPTH"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptCMSketchDepth, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::CMSketchDepth, value: v_value });
}
|	NUM "CMSKETCH" "WIDTH"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptCMSketchWidth, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::CMSketchWidth, value: v_value });
}
|	NUM "SAMPLES"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptNumSamples, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::NumSamples, value: v_value });
}
|	NumLiteral "SAMPLERATE"
	{

// C: 		$$ = ast.AnalyzeOpt{Type: ast.AnalyzeOptSampleRate, Value: ast.NewValueExpr($1, "", "")}

let v_num = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
let v_value = match ast::expr_from_num_literal(v_num, @1.first) {
    Some(e) => e,
    None => { yyerror(&@1, "unsupported: ANALYZE option value"); YYERROR(); ast::Expr::Empty }
};
(yyval).item = ast::Item::AnalyzeOpt(ast::AnalyzeOpt { tp: ast::AnalyzeOptType::SampleRate, value: v_value });
}

/*******************************************************************************************/
Assignment:
	ColumnName EqOrAssignmentEq ExprOrDefault
	{

// C: 		$$ = &ast.Assignment{Column: $1.(*ast.ColumnName), Expr: $3}

let v_col = match yyframe[(1) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@1, "unsupported: assignment column");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_expr: ast::Expr = $3;
(yyval).item = ast::Item::Assignment(ast::Assignment {
    column: v_col,
    expr: v_expr,
    offset: yyflocs[(1) - 1].first,
});
}

AssignmentList:
	Assignment
	{

// C: 		$$ = []*ast.Assignment{$1.(*ast.Assignment)}

let v_assign_item: ast::Item = $1;
let v_assigns = match v_assign_item {
    ast::Item::Assignment(a) => vec![a],
    _ => {
        yyerror(&@1, "unsupported: assignment list");
        YYERROR();
        Vec::new()
    }
};
(yyval).item = ast::Item::Assignments(v_assigns);
}
|	AssignmentList ',' Assignment
	{

// C: 		$$ = append($1.([]*ast.Assignment), $3.(*ast.Assignment))

let mut v_assigns = match yyframe[(1) - 1].take_assignments() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: assignment list");
        YYERROR();
        Vec::new()
    }
};
let v_assign_item: ast::Item = $3;
match v_assign_item {
    ast::Item::Assignment(a) => v_assigns.push(a),
    _ => {
        yyerror(&@3, "unsupported: assignment");
        YYERROR();
    }
}
(yyval).item = ast::Item::Assignments(v_assigns);
}

BeginTransactionStmt:
	"BEGIN"
	{

// C: 		$$ = &ast.BeginStmt{}

(yyval).statement = ast::Statement::Begin(Box::new(ast::BeginStmt {
    offset: @1.first,
    ..ast::BeginStmt::default()
}));
}
|	"BEGIN" "WORK"
	{

// C: 		$$ = &ast.BeginStmt{}

// 片 40：MySQL 26.10 `BEGIN WORK`（等价 `BEGIN`；canonical 归一 `BEGIN`）。
(yyval).statement = ast::Statement::Begin(Box::new(ast::BeginStmt {
    offset: @1.first,
    ..ast::BeginStmt::default()
}));
}
|	"BEGIN" "PESSIMISTIC"
	{

// C: 		$$ = &ast.BeginStmt{
// C: 			Mode: ast.Pessimistic,
// C: 		}

// 片 40：TiDB 专有 `BEGIN PESSIMISTIC`；MySQL 26.10 为 1064。
yyerror(&@2, "You have an error in your SQL syntax");
YYERROR();
}
|	"BEGIN" "OPTIMISTIC"
	{

// C: 		$$ = &ast.BeginStmt{
// C: 			Mode: ast.Optimistic,
// C: 		}

// 片 40：TiDB 专有 `BEGIN OPTIMISTIC`；MySQL 26.10 为 1064。
yyerror(&@2, "You have an error in your SQL syntax");
YYERROR();
}
|	"START" "TRANSACTION"
	{

// C: 		$$ = &ast.BeginStmt{}

(yyval).statement = ast::Statement::Begin(Box::new(ast::BeginStmt {
    offset: @1.first,
    ..ast::BeginStmt::default()
}));
}
|	"START" "TRANSACTION" TransactionCharacteristicList
	{

// C: 		$$ = &ast.BeginStmt{}

// 片 40：MySQL 26.10 事务特征列表（`,` 分隔；READ ONLY/READ WRITE 互斥，
// 重复同项接受；探针确认）。
let v_modes = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TransactionModes(m) => m,
    _ => { yyerror(&@3, "unsupported: transaction characteristics"); YYERROR(); Vec::new() }
};
let mut v_read_only = false;
let mut v_read_write = false;
let mut v_consistent = false;
for v_mode in v_modes {
    match v_mode {
        ast::TransactionMode::ReadOnly => v_read_only = true,
        ast::TransactionMode::ReadWrite => v_read_write = true,
        ast::TransactionMode::WithConsistentSnapshot => v_consistent = true,
        ast::TransactionMode::CausalConsistencyOnly => {
            yyerror(&@3, "You have an error in your SQL syntax");
            YYERROR();
        }
    }
}
if v_read_only && v_read_write {
    yyerror(&@3, "You have an error in your SQL syntax");
    YYERROR();
}
(yyval).statement = ast::Statement::Begin(Box::new(ast::BeginStmt {
    read_only: v_read_only,
    read_write: v_read_write,
    with_consistent_snapshot: v_consistent,
    offset: @1.first,
    ..ast::BeginStmt::default()
}));
}
|	"START" "TRANSACTION" "WITH" "CAUSAL" "CONSISTENCY" "ONLY"
	{

// C: 		$$ = &ast.BeginStmt{
// C: 			CausalConsistencyOnly: true,
// C: 		}

// 片 40：TiDB 专有；MySQL 26.10 1064（保留显式 Syntax 拒绝）。
yyerror(&@3, "You have an error in your SQL syntax");
YYERROR();
}
|	"START" "TRANSACTION" "READ" "ONLY" AsOfClause
	{

// C: 		$$ = &ast.BeginStmt{
// C: 			ReadOnly: true,
// C: 			AsOf:     $5.(*ast.AsOfClause),
// C: 		}

// 片 40：TiDB 时间旅行事务；MySQL 26.10 1064。
yyerror(&@5, "You have an error in your SQL syntax");
YYERROR();
}

TransactionCharacteristicList:
	TransactionCharacteristic
	{
let v_mode = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::TransactionMode(m) => m,
    _ => { yyerror(&@1, "unsupported: transaction characteristic"); YYERROR(); ast::TransactionMode::ReadOnly }
};
(yyval).item = ast::Item::TransactionModes(vec![v_mode]);
}
|	TransactionCharacteristicList ',' TransactionCharacteristic
	{
let mut v_modes = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::TransactionModes(m) => m,
    _ => { yyerror(&@1, "unsupported: transaction characteristics"); YYERROR(); Vec::new() }
};
let v_mode = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TransactionMode(m) => m,
    _ => { yyerror(&@3, "unsupported: transaction characteristic"); YYERROR(); ast::TransactionMode::ReadOnly }
};
v_modes.push(v_mode);
(yyval).item = ast::Item::TransactionModes(v_modes);
}

TransactionCharacteristic:
	"READ" "ONLY"
	{
(yyval).item = ast::Item::TransactionMode(ast::TransactionMode::ReadOnly);
}
|	"READ" "WRITE"
	{
(yyval).item = ast::Item::TransactionMode(ast::TransactionMode::ReadWrite);
}
|	"WITH" "CONSISTENT" "SNAPSHOT"
	{
(yyval).item = ast::Item::TransactionMode(ast::TransactionMode::WithConsistentSnapshot);
}

WorkOpt:
	{
(yyval).item = ast::Item::Empty;
}
|	"WORK"
	{
(yyval).item = ast::Item::Empty;
}

BinlogStmt:
	"BINLOG" stringLit
	{

// C: 		$$ = &ast.BinlogStmt{Str: $2}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ColumnDef:
	ColumnName Type ColumnOptionListOpt
	{

// C: 		colDef := &ast.ColumnDef{Name: $1.(*ast.ColumnName), Tp: $2.(*types.FieldType), Options: $3.([]*ast.ColumnOption)}
// C: 		if err := colDef.Validate(); err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = colDef

// DDL 片：`col_name type [options…]`。上游 `ColumnDef.Validate()` 只做
// 重复/互斥检查（本片选项集有限），这里不重复实现。
let v_cn = match yyframe[(1) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@1, "unsupported: collation name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_tp = match yyframe[(2) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: column type");
        YYERROR();
        ast::FieldType::default()
    }
};
let v_opts = match yyframe[(3) - 1].take_column_options() {
    Some(o) => o,
    None => {
        yyerror(&@3, "unsupported: column options");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::ColumnDef(ast::ColumnDef {
    name: v_cn,
    tp: v_tp,
    options: v_opts,
    offset: @1.first,
});
}
|	ColumnName "SERIAL" ColumnOptionListOpt
	{

// C: 		// TODO: check flen 0
// C: 		tp := types.NewFieldType(mysql.TypeLonglong)
// C: 		options := []*ast.ColumnOption{{Tp: ast.ColumnOptionNotNull}, {Tp: ast.ColumnOptionAutoIncrement}, {Tp: ast.ColumnOptionUniqKey}}
// C: 		options = append(options, $3.([]*ast.ColumnOption)...)
// C: 		tp.AddFlag(mysql.UnsignedFlag)
// C: 		colDef := &ast.ColumnDef{Name: $1.(*ast.ColumnName), Tp: tp, Options: options}
// C: 		if err := colDef.Validate(); err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = colDef

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ColumnName:
	Identifier
	{

// C: 		$$ = &ast.ColumnName{Name: model.NewCIStr($1)}

// DML 片：`*ast.ColumnName`（列清单 / SET 左值 / `t.col` / `db.t.col`）。
// TiDB 节点无位置字段；偏移由上层（Assignment / InsertStmt）记录。
let v_name: String = $1;
(yyval).item = ast::Item::ColumnName(ast::ColumnName {
    schema: String::new(),
    table: String::new(),
    name: v_name,
});
}
|	Identifier '.' Identifier
	{

// C: 		$$ = &ast.ColumnName{Table: model.NewCIStr($1), Name: model.NewCIStr($3)}

let v_table: String = $1;
let v_name: String = $3;
(yyval).item = ast::Item::ColumnName(ast::ColumnName {
    schema: String::new(),
    table: v_table,
    name: v_name,
});
}
|	Identifier '.' Identifier '.' Identifier
	{

// C: 		$$ = &ast.ColumnName{Schema: model.NewCIStr($1), Table: model.NewCIStr($3), Name: model.NewCIStr($5)}

let v_schema: String = $1;
let v_table: String = $3;
let v_name: String = $5;
(yyval).item = ast::Item::ColumnName(ast::ColumnName {
    schema: v_schema,
    table: v_table,
    name: v_name,
});
}

ColumnNameList:
	ColumnName
	{

// C: 		$$ = []*ast.ColumnName{$1.(*ast.ColumnName)}

let v_cols = match yyframe[(1) - 1].take_column_name() {
    Some(c) => vec![c],
    None => {
        yyerror(&@1, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
(yyval).item = ast::Item::ColumnNames(v_cols);
}
|	ColumnNameList ',' ColumnName
	{

// C: 		$$ = append($1.([]*ast.ColumnName), $3.(*ast.ColumnName))

let mut v_cols = match yyframe[(1) - 1].take_column_names() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_col_item: ast::Item = $3;
match v_col_item {
    ast::Item::ColumnName(c) => v_cols.push(c),
    _ => {
        yyerror(&@3, "unsupported: column name");
        YYERROR();
    }
}
(yyval).item = ast::Item::ColumnNames(v_cols);
}

ColumnNameListOpt:
	/* EMPTY */
	{

// C: 		$$ = []*ast.ColumnName{}

// 上游：空切片；`'(' ColumnNameListOpt ')'` 一定带括号，故 InsertStmt 用
// `Some(vec![])` 区分“显式空清单”与“无列清单”。
(yyval).item = ast::Item::ColumnNames(Vec::new());
}
|	ColumnNameList

IdentListWithParenOpt:
	/* EMPTY */
	{

// C: 		$$ = []model.CIStr{}

// 上游：空切片（无列清单）。
(yyval).item = ast::Item::Strings(Vec::new());
}
|	'(' IdentList ')'
	{

// C: 		$$ = $2

(yyval).item = $2;
}

IdentList:
	Identifier
	{

// C: 		$$ = []model.CIStr{model.NewCIStr($1)}

let v_first: String = $1;
(yyval).item = ast::Item::Strings(vec![v_first]);
}
|	IdentList ',' Identifier
	{

// C: 		$$ = append($1.([]model.CIStr), model.NewCIStr($3))

let mut v_idents = match yyframe[(1) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: identifier list");
        YYERROR();
        Vec::new()
    }
};
let v_next: String = $3;
v_idents.push(v_next);
(yyval).item = ast::Item::Strings(v_idents);
}

ColumnNameOrUserVarListOpt:
	/* EMPTY */
	{

// C: 		$$ = []*ast.ColumnNameOrUserVar{}

(yyval).item = ast::Item::ColumnNameOrUserVars(Vec::new());
}
|	ColumnNameOrUserVariableList

ColumnNameOrUserVariableList:
	ColumnNameOrUserVariable
	{

// C: 		$$ = []*ast.ColumnNameOrUserVar{$1.(*ast.ColumnNameOrUserVar)}

let v_cuv = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnNameOrUserVar(v) => *v,
    _ => { yyerror(&@1, "unsupported: column name or user variable"); YYERROR(); ast::ColumnNameOrUserVar::default() }
};
(yyval).item = ast::Item::ColumnNameOrUserVars(vec![v_cuv]);
}
|	ColumnNameOrUserVariableList ',' ColumnNameOrUserVariable
	{

// C: 		$$ = append($1.([]*ast.ColumnNameOrUserVar), $3.(*ast.ColumnNameOrUserVar))

let mut v_cuvs = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnNameOrUserVars(v) => v,
    _ => { yyerror(&@1, "unsupported: column name or user variable list"); YYERROR(); Vec::new() }
};
let v_cuv = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnNameOrUserVar(v) => *v,
    _ => { yyerror(&@3, "unsupported: column name or user variable"); YYERROR(); ast::ColumnNameOrUserVar::default() }
};
v_cuvs.push(v_cuv);
(yyval).item = ast::Item::ColumnNameOrUserVars(v_cuvs);
}

ColumnNameOrUserVariable:
	ColumnName
	{

// C: 		$$ = &ast.ColumnNameOrUserVar{ColumnName: $1.(*ast.ColumnName)}

let v_col = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnName(c) => c,
    _ => { yyerror(&@1, "unsupported: column name"); YYERROR(); ast::ColumnName::default() }
};
(yyval).item = ast::Item::ColumnNameOrUserVar(Box::new(ast::ColumnNameOrUserVar {
    column_name: Some(v_col),
    user_var: None,
}));
}
|	UserVariable
	{

// C: 		$$ = &ast.ColumnNameOrUserVar{UserVar: $1.(*ast.VariableExpr)}

let v_expr: ast::Expr = $1;
let v_var = match v_expr {
    ast::Expr::VariableExpr(v) => v,
    _ => { yyerror(&@1, "unsupported: user variable"); YYERROR(); ast::VariableExpr::default() }
};
(yyval).item = ast::Item::ColumnNameOrUserVar(Box::new(ast::ColumnNameOrUserVar {
    column_name: None,
    user_var: Some(v_var),
}));
}

ColumnNameOrUserVarListOptWithBrackets:
	/* EMPTY */
	{

// C: 		$$ = []*ast.ColumnNameOrUserVar{}

(yyval).item = ast::Item::ColumnNameOrUserVars(Vec::new());
}
|	'(' ColumnNameOrUserVarListOpt ')'
	{

// C: 		$$ = $2.([]*ast.ColumnNameOrUserVar)

(yyval).item = std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty);
}


CommitStmt:
	"COMMIT" WorkOpt
	{

// C: 		$$ = &ast.CommitStmt{}

(yyval).statement = ast::Statement::Commit(Box::new(ast::CommitStmt {
    completion_type: ast::CompletionType::Default,
    offset: @1.first,
}));
}
|	"COMMIT" WorkOpt CompletionTypeWithinTransaction
	{

// C: 		$$ = &ast.CommitStmt{CompletionType: $2.(ast.CompletionType)}

let v_completion = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::CompletionType(c) => c,
    _ => { yyerror(&@3, "unsupported: COMMIT completion type"); YYERROR(); ast::CompletionType::Default }
};
(yyval).statement = ast::Statement::Commit(Box::new(ast::CommitStmt {
    completion_type: v_completion,
    offset: @1.first,
}));
}

PrimaryOpt:
	{}
|	"PRIMARY"

NotSym:
	not
|	not2
	{

// C: 		$$ = "NOT"

// 上游：`$$ = "NOT"`（`not` 与 `not2` 同义）。取值方（IsOrNotOp 等）只关心
// 是否出现 NOT，不看该载荷，但仍显式填入避免静默默认。
$$ = "NOT".to_string();
}

EnforcedOrNot:
	"ENFORCED"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	NotSym "ENFORCED"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

EnforcedOrNotOpt:
	%prec lowerThanNot
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	EnforcedOrNot

EnforcedOrNotOrNotNullOpt:
	//	 This branch is needed to workaround the need of a lookahead of 2 for the grammar:
	//
	//	  { [NOT] NULL | CHECK(...) [NOT] ENFORCED } ...
	NotSym "NULL"
	{

// C: 		$$ = 0

$$ = ast::Item::Int(0);
}
|	EnforcedOrNotOpt
	{

// C: 		if $1.(bool) {
// C: 			$$ = 1
// C: 		} else {
// C: 			$$ = 2
// C: 		}

let v_enforced_item: ast::Item = $1;
$$ = match v_enforced_item {
    ast::Item::Bool(true) => ast::Item::Int(1),
    ast::Item::Bool(false) => ast::Item::Int(2),
    _ => {
        yyerror(&@1, "unsupported: CHECK enforcement");
        YYERROR();
        ast::Item::Int(1)
    }
};
}

ColumnOption:
	NotSym "NULL"
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionNotNull}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::NotNull,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"NULL"
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionNull}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Null,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"AUTO_INCREMENT"
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionAutoIncrement}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::AutoIncrement,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	PrimaryOpt "KEY" GlobalOrLocalOpt
	{

// C: 		// KEY is normally a synonym for INDEX. The key attribute PRIMARY KEY
// C: 		// can also be specified as just KEY when given in a column definition.
// C: 		// See http://dev.mysql.com/doc/refman/5.7/en/create-table.html
// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionPrimaryKey, StrValue: $3}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::PrimaryKey,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	PrimaryOpt "KEY" WithClustered GlobalOrLocalOpt
	{

// C: 		// KEY is normally a synonym for INDEX. The key attribute PRIMARY KEY
// C: 		// can also be specified as just KEY when given in a column definition.
// C: 		// See http://dev.mysql.com/doc/refman/5.7/en/create-table.html
// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionPrimaryKey, PrimaryKeyTp: $3.(model.PrimaryKeyType), StrValue: $4}

// DDL 片：聚簇/非聚簇（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: clustered PRIMARY KEY column option");
YYERROR();
}
|	"UNIQUE" "GLOBAL"
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionUniqKey, StrValue: "Global"}

// DDL 片：GLOBAL 索引（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: GLOBAL UNIQUE column option");
YYERROR();
}
|	"UNIQUE" "LOCAL"
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionUniqKey}

// DDL 片：LOCAL 索引（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: LOCAL UNIQUE column option");
YYERROR();
}
|	"UNIQUE" %prec lowerThanKey
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionUniqKey}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::UniqKey,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"UNIQUE" "KEY" GlobalOrLocalOpt
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionUniqKey, StrValue: $3}

$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::UniqKey,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"DEFAULT" DefaultValueExpr
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionDefaultValue, Expr: $2}

let v_expr: ast::Expr = $2;
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::DefaultValue,
    expr: Some(v_expr),
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"SERIAL" "DEFAULT" "VALUE"
	{

// C: 		$$ = []*ast.ColumnOption{{Tp: ast.ColumnOptionNotNull}, {Tp: ast.ColumnOptionAutoIncrement}, {Tp: ast.ColumnOptionUniqKey}}

// DDL 片：SERIAL 列未译——显式拒绝（不静默丢自增/唯一语义）。
yyerror(&@1, "unsupported: SERIAL column");
YYERROR();
}
|	"ON" "UPDATE" NowSymOptionFraction
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionOnUpdate, Expr: $3}

// 片 41：`ON UPDATE CURRENT_TIMESTAMP[(fsp)]` 列选项直译。
let v_onupd_expr: ast::Expr = $3;
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::OnUpdate,
    str_value: String::new(),
    expr: Some(v_onupd_expr),
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    offset: @1.first,
}]);
}
|	"INVISIBLE"
	{

// 片 41：`INVISIBLE` 列属性（MySQL 8.0 不可见列）。
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Invisible,
    str_value: String::new(),
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    offset: @1.first,
}]);
}
|	"VISIBLE"
	{

// 片 41：`VISIBLE` 列属性。
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Visible,
    str_value: String::new(),
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    offset: @1.first,
}]);
}
|	"COMMENT" stringLit
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionComment, Expr: ast.NewValueExpr($2, "", "")}

// 第十九片：列级 `COMMENT '…'` 直译（`ColumnOption{Tp: Comment,
// Expr: NewValueExpr(…)}`；canonical 按 `ColumnOption.Restore` 输出
// `COMMENT '…'`，无 `=`）。
let v_ccmt: String = $2;
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Comment,
    expr: Some(ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_ccmt),
        offset: @2.first,
    })),
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	ConstraintKeywordOpt "CHECK" '(' Expression ')' EnforcedOrNotOrNotNullOpt
	{

// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/create-table.html
// C: 		// The CHECK clause is parsed but ignored by all storage engines.
// C: 		// See the branch named `EnforcedOrNotOrNotNullOpt`.

// C: 		optionCheck := &ast.ColumnOption{
// C: 			Tp:       ast.ColumnOptionCheck,
// C: 			Expr:     $4,
// C: 			Enforced: true,
// C: 		}
// C: 		// Keep the column type check constraint name.
// C: 		if $1 != nil {
// C: 			optionCheck.ConstraintName = $1.(string)
// C: 		}
// C: 		switch $6.(int) {
// C: 		case 0:
// C: 			$$ = []*ast.ColumnOption{optionCheck, {Tp: ast.ColumnOptionNotNull}}
// C: 		case 1:
// C: 			optionCheck.Enforced = true
// C: 			$$ = optionCheck
// C: 		case 2:
// C: 			optionCheck.Enforced = false
// C: 			$$ = optionCheck
// C: 		default:
// C: 		}

// DDL 类型片：列级 `[[CONSTRAINT name] CHECK (expr)] [[NOT] ENFORCED]`。
// `EnforcedOrNotOrNotNullOpt` 的 0/1/2 编码（NOT NULL / 显式 ENFORCED /
// 显式 NOT ENFORCED）照搬上游 switch。
let v_cname_item: ast::Item = $1;
let v_cname = match v_cname_item {
    ast::Item::Empty => String::new(),
    ast::Item::Str(s) => s,
    _ => {
        yyerror(&@1, "unsupported: CHECK constraint name");
        YYERROR();
        String::new()
    }
};
let v_check_expr: ast::Expr = $4;
let v_enforced_kind = match yyframe[(6) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@6, "unsupported: CHECK enforcement");
        YYERROR();
        -1
    }
};
let mut v_opt = ast::ColumnOption {
    tp: ast::ColumnOptionType::Check,
    expr: Some(v_check_expr),
    constraint_name: v_cname,
    enforced: true,
    stored: false,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
};
let v_opts = match v_enforced_kind {
    0 => {
        // `CHECK (…) NOT NULL`：check + NOT NULL（上游 `Enforced: true`）。
        v_opt.enforced = true;
        vec![
            v_opt,
            ast::ColumnOption {
                tp: ast::ColumnOptionType::NotNull,
                expr: None,
                constraint_name: String::new(),
                enforced: false,
    stored: false,
    refer: None,
                str_value: String::new(),
                offset: @6.first,
            },
        ]
    }
    1 => {
        v_opt.enforced = true;
        vec![v_opt]
    }
    2 => {
        v_opt.enforced = false;
        vec![v_opt]
    }
    _ => {
        yyerror(&@6, "unsupported: CHECK enforcement");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::ColumnOptions(v_opts);
}
|	GeneratedAlways "AS" '(' Expression ')' VirtualOrStored
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt-2])
// C: 		endOffset := parser.endOffset(&yyS[yypt-1])
// C: 		expr := $4
// C: 		expr.SetText(parser.lexer.client, parser.src[startOffset:endOffset])

// C: 		$$ = &ast.ColumnOption{
// C: 			Tp:     ast.ColumnOptionGenerated,
// C: 			Expr:   expr,
// C: 			Stored: $6.(bool),
// C: 		}

// 第十九片：生成列 `[GENERATED ALWAYS] AS (expr) [VIRTUAL|STORED]` 直译
// （`ColumnOption{Tp: Generated, Expr, Stored}`）。上游把 AS..) 原文写进
// expr 的 SetText；本片表达式节点自带字节 offset，无 text 载荷（偏差见
// docs §7）。
let v_gen_expr: ast::Expr = $4;
let v_gen_stored = match yyframe[(6) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Generated,
    expr: Some(v_gen_expr),
    constraint_name: String::new(),
    enforced: false,
    stored: v_gen_stored,
    refer: None,
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	ReferDef
	{

// C: 		$$ = &ast.ColumnOption{
// C: 			Tp:    ast.ColumnOptionReference,
// C: 			Refer: $1.(*ast.ReferenceDef),
// C: 		}

// 第十九片：列级 `REFERENCES tbl (cols) …` 直译
// （`ColumnOption{Tp: Reference, Refer}` 镜像）。
let v_colref = match yyframe[(1) - 1].take_reference_def() {
    Some(r) => r,
    None => {
        YYERROR();
        ast::ReferenceDef::default()
    }
};
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Reference,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: Some(v_colref),
    str_value: String::new(),
    offset: @1.first,
}]);
}
|	"COLLATE" CollationName
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionCollate, StrValue: $2}

// 片 41：列级 `COLLATE name` 直译（`ColumnOption{Tp: Collate, StrValue}`）。
let v_colcol_name: String = $2;
$$ = ast::Item::ColumnOptions(vec![ast::ColumnOption {
    tp: ast::ColumnOptionType::Collate,
    str_value: v_colcol_name,
    expr: None,
    constraint_name: String::new(),
    enforced: false,
    stored: false,
    refer: None,
    offset: @1.first,
}]);
}
|	"COLUMN_FORMAT" ColumnFormat
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionColumnFormat, StrValue: $2}

// DDL 片：COLUMN_FORMAT 未译——显式拒绝。
yyerror(&@1, "unsupported: COLUMN_FORMAT");
YYERROR();
}
|	"STORAGE" StorageMedia
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionStorage, StrValue: $2}
// C: 		yylex.AppendError(yylex.Errorf("The STORAGE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// DDL 片：STORAGE 未译——显式拒绝。
yyerror(&@1, "unsupported: STORAGE column option");
YYERROR();
}
|	"AUTO_RANDOM" AutoRandomOpt
	{

// C: 		$$ = &ast.ColumnOption{Tp: ast.ColumnOptionAutoRandom, AutoRandOpt: $2.(ast.AutoRandomOption)}

// DDL 片：AUTO_RANDOM（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: AUTO_RANDOM column option");
YYERROR();
}

AutoRandomOpt:
	{

// C: 		$$ = ast.AutoRandomOption{ShardBits: types.UnspecifiedLength, RangeBits: types.UnspecifiedLength}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'(' LengthNum ')'
	{

// C: 		$$ = ast.AutoRandomOption{ShardBits: int($2.(uint64)), RangeBits: types.UnspecifiedLength}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'(' LengthNum ',' LengthNum ')'
	{

// C: 		$$ = ast.AutoRandomOption{ShardBits: int($2.(uint64)), RangeBits: int($4.(uint64))}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

StorageMedia:
	"DEFAULT"
|	"DISK"
|	"MEMORY"

ColumnFormat:
	"DEFAULT"
	{

// C: 		$$ = "DEFAULT"

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FIXED"
	{

// C: 		$$ = "FIXED"

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DYNAMIC"
	{

// C: 		$$ = "DYNAMIC"

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

GeneratedAlways:

{
// 第十九片：`col type AS (expr)` 短形态（无 GENERATED ALWAYS 前缀）。
// 存在性标记：上游两臂都只产出空串，AST 无对应字段——消费臂不读本载荷。
}
|	"GENERATED" "ALWAYS"
{
// 第十九片：`GENERATED ALWAYS` 前缀（同上，存在性标记）。
}

VirtualOrStored:
	{

// C: 		$$ = false

// 第十九片：生成列未写 VIRTUAL/STORED（上游 `Stored: false`——TiDB AST
// 无“未指定”态，canonical 按 `ColumnOption.Restore` 显式重建 `VIRTUAL`）。
$$ = ast::Item::Bool(false);
}
|	"VIRTUAL"
	{

// C: 		$$ = false

// 第十九片：生成列 `VIRTUAL`。
$$ = ast::Item::Bool(false);
}
|	"STORED"
	{

// C: 		$$ = true

// 第十九片：生成列 `STORED`。
$$ = ast::Item::Bool(true);
}

ColumnOptionList:
	ColumnOption
	{

// C: 		if columnOption, ok := $1.(*ast.ColumnOption); ok {
// C: 			$$ = []*ast.ColumnOption{columnOption}
// C: 		} else {
// C: 			$$ = $1
// C: 		}

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::ColumnOptions(o) => ast::Item::ColumnOptions(o),
    _ => {
        yyerror(&@1, "unsupported: column option");
        YYERROR();
        ast::Item::ColumnOptions(Vec::new())
    }
};
}
|	ColumnOptionList ColumnOption
	{

// C: 		if columnOption, ok := $2.(*ast.ColumnOption); ok {
// C: 			$$ = append($1.([]*ast.ColumnOption), columnOption)
// C: 		} else {
// C: 			$$ = append($1.([]*ast.ColumnOption), $2.([]*ast.ColumnOption)...)
// C: 		}

let mut v_list = match yyframe[(1) - 1].take_column_options() {
    Some(o) => o,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_opt_item: ast::Item = $2;
match v_opt_item {
    ast::Item::ColumnOptions(o) => v_list.extend(o),
    _ => {
        yyerror(&@2, "unsupported: column option");
        YYERROR();
    }
}
$$ = ast::Item::ColumnOptions(v_list);
}

ColumnOptionListOpt:
	{

// C: 		$$ = []*ast.ColumnOption{}

$$ = ast::Item::ColumnOptions(Vec::new());
}
|	ColumnOptionList

ConstraintElem:
	"PRIMARY" "KEY" IndexNameAndTypeOpt '(' IndexPartSpecificationList ')' IndexOptionList
	{

// C: 		c := &ast.Constraint{
// C: 			Tp:           ast.ConstraintPrimaryKey,
// C: 			Keys:         $5.([]*ast.IndexPartSpecification),
// C: 			Name:         $3.([]interface{})[0].(*ast.NullString).String,
// C: 			IsEmptyIndex: $3.([]interface{})[0].(*ast.NullString).Empty,
// C: 		}
// C: 		if $7 != nil {
// C: 			c.Option = $7.(*ast.IndexOption)
// C: 		}
// C: 		if indexType := $3.([]interface{})[1]; indexType != nil {
// C: 			if c.Option == nil {
// C: 				c.Option = &ast.IndexOption{}
// C: 			}
// C: 			c.Option.Tp = indexType.(model.IndexType)
// C: 		}
// C: 		$$ = c

let v_name = match yyframe[(3) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@3, "unsupported: index name");
        YYERROR();
        String::new()
    }
};
let v_keys = match yyframe[(5) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        yyerror(&@5, "unsupported: index part list");
        YYERROR();
        Vec::new()
    }
};
let v_opts: ast::Item = $7;
match v_opts {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: index option");
        YYERROR();
    }
}
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::PrimaryKey,
    name: v_name.clone(),
    if_not_exists: false,
    keys: v_keys,
    expr: None,
    enforced: false,
    is_empty_index: v_name.is_empty(),
    refer: None,
    offset: @1.first,
});
}
|	"FULLTEXT" KeyOrIndexOpt IndexName '(' IndexPartSpecificationList ')' IndexOptionList
	{

// C: 		c := &ast.Constraint{
// C: 			Tp:           ast.ConstraintFulltext,
// C: 			Keys:         $5.([]*ast.IndexPartSpecification),
// C: 			Name:         $3.(*ast.NullString).String,
// C: 			IsEmptyIndex: $3.(*ast.NullString).Empty,
// C: 		}
// C: 		if $7 != nil {
// C: 			c.Option = $7.(*ast.IndexOption)
// C: 		}
// C: 		$$ = c

// 片 41：`FULLTEXT [KEY|INDEX] [name] (cols)` 表级索引直译。
let v_ft_name = match yyframe[(3) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@3, "unsupported: FULLTEXT index name");
        YYERROR();
        String::new()
    }
};
let v_ft_keys = match yyframe[(5) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        yyerror(&@5, "unsupported: FULLTEXT index part list");
        YYERROR();
        Vec::new()
    }
};
let v_ft_opt: ast::Item = $7;
match v_ft_opt {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: index option");
        YYERROR();
    }
}
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::Fulltext,
    name: v_ft_name.clone(),
    if_not_exists: false,
    keys: v_ft_keys,
    expr: None,
    enforced: false,
    is_empty_index: v_ft_name.is_empty(),
    refer: None,
    offset: @1.first,
});
}
|	KeyOrIndex IfNotExists IndexNameAndTypeOpt '(' IndexPartSpecificationList ')' IndexOptionList
	{

// C: 		c := &ast.Constraint{
// C: 			IfNotExists:  $2.(bool),
// C: 			Tp:           ast.ConstraintIndex,
// C: 			Keys:         $5.([]*ast.IndexPartSpecification),
// C: 			Name:         $3.([]interface{})[0].(*ast.NullString).String,
// C: 			IsEmptyIndex: $3.([]interface{})[0].(*ast.NullString).Empty,
// C: 		}
// C: 		if $7 != nil {
// C: 			c.Option = $7.(*ast.IndexOption)
// C: 		}
// C: 		if indexType := $3.([]interface{})[1]; indexType != nil {
// C: 			if c.Option == nil {
// C: 				c.Option = &ast.IndexOption{}
// C: 			}
// C: 			c.Option.Tp = indexType.(model.IndexType)
// C: 		}
// C: 		$$ = c

let v_ine = match yyframe[(2) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@2, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
if v_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 不接受索引定义上的 IF NOT EXISTS
    // （CREATE TABLE / ALTER TABLE ADD INDEX|KEY，1064）。
    yyerror(&@2, "syntax error: IF NOT EXISTS is not supported on index definition");
    YYERROR();
}
let v_name = match yyframe[(3) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@3, "unsupported: index name");
        YYERROR();
        String::new()
    }
};
let v_keys = match yyframe[(5) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        yyerror(&@5, "unsupported: index part list");
        YYERROR();
        Vec::new()
    }
};
let v_opts: ast::Item = $7;
match v_opts {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: index option");
        YYERROR();
    }
}
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::Index,
    name: v_name.clone(),
    if_not_exists: v_ine,
    keys: v_keys,
    expr: None,
    enforced: false,
    is_empty_index: v_name.is_empty(),
    refer: None,
    offset: @1.first,
});
}
|	"UNIQUE" KeyOrIndexOpt IndexNameAndTypeOpt '(' IndexPartSpecificationList ')' IndexOptionList
	{

// C: 		c := &ast.Constraint{
// C: 			Tp:           ast.ConstraintUniq,
// C: 			Keys:         $5.([]*ast.IndexPartSpecification),
// C: 			Name:         $3.([]interface{})[0].(*ast.NullString).String,
// C: 			IsEmptyIndex: $3.([]interface{})[0].(*ast.NullString).Empty,
// C: 		}
// C: 		if $7 != nil {
// C: 			c.Option = $7.(*ast.IndexOption)
// C: 		}

// C: 		if indexType := $3.([]interface{})[1]; indexType != nil {
// C: 			if c.Option == nil {
// C: 				c.Option = &ast.IndexOption{}
// C: 			}
// C: 			c.Option.Tp = indexType.(model.IndexType)
// C: 		}
// C: 		$$ = c

let v_name = match yyframe[(3) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@3, "unsupported: index name");
        YYERROR();
        String::new()
    }
};
let v_keys = match yyframe[(5) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        yyerror(&@5, "unsupported: index part list");
        YYERROR();
        Vec::new()
    }
};
let v_opts: ast::Item = $7;
match v_opts {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: index option");
        YYERROR();
    }
}
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::Uniq,
    name: v_name.clone(),
    if_not_exists: false,
    keys: v_keys,
    expr: None,
    enforced: false,
    is_empty_index: v_name.is_empty(),
    refer: None,
    offset: @1.first,
});
}
|	"FOREIGN" "KEY" IfNotExists IndexName '(' IndexPartSpecificationList ')' ReferDef
	{

// C: 		$$ = &ast.Constraint{
// C: 			IfNotExists:  $3.(bool),
// C: 			Tp:           ast.ConstraintForeignKey,
// C: 			Keys:         $6.([]*ast.IndexPartSpecification),
// C: 			Name:         $4.(*ast.NullString).String,
// C: 			Refer:        $8.(*ast.ReferenceDef),
// C: 			IsEmptyIndex: $4.(*ast.NullString).Empty,
// C: 		}

// 第十九片：`FOREIGN KEY [IF NOT EXISTS] [name] (keys) REFERENCES …`
// 直译（`Constraint{Tp: ForeignKey, Refer: ReferenceDef}` 镜像）。
let v_fk_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
if v_fk_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 不接受 FOREIGN KEY 上的 IF NOT EXISTS
    // （CREATE TABLE / ALTER TABLE ADD FOREIGN KEY，1064）。
    yyerror(&@3, "syntax error: IF NOT EXISTS is not supported on FOREIGN KEY");
    YYERROR();
}
let v_fk_name = match yyframe[(4) - 1].take_string() {
    Some(s) => s,
    None => {
        YYERROR();
        String::new()
    }
};
let v_fk_keys = match yyframe[(6) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_fk_refer = match yyframe[(8) - 1].take_reference_def() {
    Some(r) => r,
    None => {
        YYERROR();
        ast::ReferenceDef::default()
    }
};
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::ForeignKey,
    name: v_fk_name.clone(),
    if_not_exists: v_fk_ine,
    keys: v_fk_keys,
    expr: None,
    enforced: false,
    is_empty_index: v_fk_name.is_empty(),
    refer: Some(v_fk_refer),
    offset: @1.first,
});
}
|	"CHECK" '(' Expression ')' EnforcedOrNotOpt
	{

// C: 		$$ = &ast.Constraint{
// C: 			Tp:       ast.ConstraintCheck,
// C: 			Expr:     $3.(ast.ExprNode),
// C: 			Enforced: $5.(bool),
// C: 		}

// DDL 类型片：表级 `CHECK (expr) [NOT ENFORCED]`（`Constraint` 外层可补
// `CONSTRAINT name`）。
let v_check_expr: ast::Expr = $3;
let v_enforced = match yyframe[(5) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@5, "unsupported: CHECK enforcement");
        YYERROR();
        true
    }
};
$$ = ast::Item::IndexDef(ast::IndexDef {
    tp: ast::IndexDefType::Check,
    name: String::new(),
    if_not_exists: false,
    keys: Vec::new(),
    expr: Some(v_check_expr),
    enforced: v_enforced,
    is_empty_index: false,
    refer: None,
    offset: @1.first,
});
}

Match:
	"MATCH" "FULL"
	{

// C: 		$$ = ast.MatchFull

// 第十九片：外键 `MATCH FULL`（上游 engine 端按警告忽略，AST 照记，
// canonical 按 `ReferenceDef.Restore` 原样重建）。
$$ = ast::Item::MatchType(ast::MatchType::Full);
}
|	"MATCH" "PARTIAL"
	{

// C: 		$$ = ast.MatchPartial

// 第十九片：外键 `MATCH PARTIAL`。
$$ = ast::Item::MatchType(ast::MatchType::Partial);
}
|	"MATCH" "SIMPLE"
	{

// C: 		$$ = ast.MatchSimple

// 第十九片：外键 `MATCH SIMPLE`。
$$ = ast::Item::MatchType(ast::MatchType::Simple);
}

MatchOpt:
	{

// C: 		$$ = ast.MatchNone

// 第十九片：未写 MATCH 子句（`ast.MatchNone`）。
$$ = ast::Item::MatchType(ast::MatchType::None);
}
|	Match
	{

// C: 		$$ = $1
// C: 		yylex.AppendError(yylex.Errorf("The MATCH clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：透传 MATCH 类型（上游另发引擎警告；本片无警告通道，
// canonical 原样重建 MATCH 子句）。
let v_match_item: ast::Item = $1;
match v_match_item {
    ast::Item::MatchType(m) => $$ = ast::Item::MatchType(m),
    _ => {
        yyerror(&@1, "unsupported: MATCH clause");
        YYERROR();
    }
}
}

ReferDef:
	"REFERENCES" TableName IndexPartSpecificationListOpt MatchOpt OnDeleteUpdateOpt
	{

// C: 		onDeleteUpdate := $5.([2]interface{})
// C: 		$$ = &ast.ReferenceDef{
// C: 			Table:                   $2.(*ast.TableName),
// C: 			IndexPartSpecifications: $3.([]*ast.IndexPartSpecification),
// C: 			OnDelete:                onDeleteUpdate[0].(*ast.OnDeleteOpt),
// C: 			OnUpdate:                onDeleteUpdate[1].(*ast.OnUpdateOpt),
// C: 			Match:                   $4.(ast.MatchType),
// C: 		}

// 第十九片：`REFERENCES tbl (cols) [MATCH …] [ON DELETE|UPDATE …]` 直译。
let v_ref_tbl = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        YYERROR();
        ast::TableName::default()
    }
};
let v_ref_parts = match yyframe[(3) - 1].take_index_parts() {
    Some(k) => k,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_ref_match = match yyframe[(4) - 1].take_match_type() {
    Some(m) => m,
    None => {
        YYERROR();
        ast::MatchType::None
    }
};
let v_ref_pair_item: ast::Item = $5;
let (v_ref_del, v_ref_upd) = match v_ref_pair_item {
    ast::Item::OnDeleteUpdate(d, u) => (d, u),
    _ => {
        yyerror(&@5, "unsupported: ON DELETE/UPDATE clause");
        YYERROR();
        (ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default())
    }
};
$$ = ast::Item::ReferenceDef(ast::ReferenceDef {
    table: v_ref_tbl,
    index_part_specifications: v_ref_parts,
    on_delete: v_ref_del,
    on_update: v_ref_upd,
    match_type: v_ref_match,
});
}

OnDelete:
	"ON" "DELETE" ReferOpt
	{

// C: 		$$ = &ast.OnDeleteOpt{ReferOpt: $3.(model.ReferOptionType)}

// 第十九片：`ON DELETE <refer opt>` 直译（配对载体复用
// `Item::OnDeleteUpdate`，OnUpdate 位为空选项）。
let v_od = match yyframe[(3) - 1].take_refer_option() {
    Some(r) => r,
    None => {
        YYERROR();
        ast::ReferOption::NoOption
    }
};
$$ = ast::Item::OnDeleteUpdate(ast::OnDeleteOpt { refer_opt: v_od }, ast::OnUpdateOpt::default());
}

OnUpdate:
	"ON" "UPDATE" ReferOpt
	{

// C: 		$$ = &ast.OnUpdateOpt{ReferOpt: $3.(model.ReferOptionType)}

// 第十九片：`ON UPDATE <refer opt>` 直译（OnDelete 位为空选项）。
let v_ou = match yyframe[(3) - 1].take_refer_option() {
    Some(r) => r,
    None => {
        YYERROR();
        ast::ReferOption::NoOption
    }
};
$$ = ast::Item::OnDeleteUpdate(ast::OnDeleteOpt::default(), ast::OnUpdateOpt { refer_opt: v_ou });
}

OnDeleteUpdateOpt:
	%prec lowerThanOn
	{

// C: 		$$ = [2]interface{}{&ast.OnDeleteOpt{}, &ast.OnUpdateOpt{}}

// 第十九片：未写 ON DELETE/UPDATE（上游给空选项指针对，
// `ReferOpt` 均为 `NoOption`）。
$$ = ast::Item::OnDeleteUpdate(ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default());
}
|	OnDelete %prec lowerThanOn
	{

// C: 		$$ = [2]interface{}{$1, &ast.OnUpdateOpt{}}

// 第十九片：只写 ON DELETE（OnDelete 臂已给出空 OnUpdate 配对）。
let v_odp_item: ast::Item = $1;
match v_odp_item {
    ast::Item::OnDeleteUpdate(d, u) => $$ = ast::Item::OnDeleteUpdate(d, u),
    _ => {
        yyerror(&@1, "unsupported: ON DELETE clause");
        YYERROR();
    }
}
}
|	OnUpdate %prec lowerThanOn
	{

// C: 		$$ = [2]interface{}{&ast.OnDeleteOpt{}, $1}

// 第十九片：只写 ON UPDATE（OnUpdate 臂已给出空 OnDelete 配对）。
let v_oup_item: ast::Item = $1;
match v_oup_item {
    ast::Item::OnDeleteUpdate(d, u) => $$ = ast::Item::OnDeleteUpdate(d, u),
    _ => {
        yyerror(&@1, "unsupported: ON UPDATE clause");
        YYERROR();
    }
}
}
|	OnDelete OnUpdate
	{

// C: 		$$ = [2]interface{}{$1, $2}

// 第十九片：ON DELETE … ON UPDATE …（按写入顺序收敛为 (delete, update) 对）。
let v_od2_item: ast::Item = $1;
let (v_od2, _) = match v_od2_item {
    ast::Item::OnDeleteUpdate(d, u) => (d, u),
    _ => {
        yyerror(&@1, "unsupported: ON DELETE clause");
        YYERROR();
        (ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default())
    }
};
let v_ou2_item: ast::Item = $2;
let (_, v_ou2) = match v_ou2_item {
    ast::Item::OnDeleteUpdate(d, u) => (d, u),
    _ => {
        yyerror(&@2, "unsupported: ON UPDATE clause");
        YYERROR();
        (ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default())
    }
};
$$ = ast::Item::OnDeleteUpdate(v_od2, v_ou2);
}
|	OnUpdate OnDelete
	{

// C: 		$$ = [2]interface{}{$2, $1}

// 第十九片：ON UPDATE … ON DELETE …（逆序输入同样收敛为 (delete, update) 对）。
let v_ou3_item: ast::Item = $1;
let (_, v_ou3) = match v_ou3_item {
    ast::Item::OnDeleteUpdate(d, u) => (d, u),
    _ => {
        yyerror(&@1, "unsupported: ON UPDATE clause");
        YYERROR();
        (ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default())
    }
};
let v_od3_item: ast::Item = $2;
let (v_od3, _) = match v_od3_item {
    ast::Item::OnDeleteUpdate(d, u) => (d, u),
    _ => {
        yyerror(&@2, "unsupported: ON DELETE clause");
        YYERROR();
        (ast::OnDeleteOpt::default(), ast::OnUpdateOpt::default())
    }
};
$$ = ast::Item::OnDeleteUpdate(v_od3, v_ou3);
}

ReferOpt:
	"RESTRICT"
	{

// C: 		$$ = model.ReferOptionRestrict

// 第十九片：`RESTRICT`（显式拼写按 `model.ReferOptionType` 原值还原）。
$$ = ast::Item::ReferOption(ast::ReferOption::Restrict);
}
|	"CASCADE"
	{

// C: 		$$ = model.ReferOptionCascade

// 第十九片：`CASCADE`。
$$ = ast::Item::ReferOption(ast::ReferOption::Cascade);
}
|	"SET" "NULL"
	{

// C: 		$$ = model.ReferOptionSetNull

// 第十九片：`SET NULL`。
$$ = ast::Item::ReferOption(ast::ReferOption::SetNull);
}
|	"NO" "ACTION"
	{

// C: 		$$ = model.ReferOptionNoAction

// 第十九片：`NO ACTION`（与 `RESTRICT` 同为显式拼写，不归一省略）。
$$ = ast::Item::ReferOption(ast::ReferOption::NoAction);
}
|	"SET" "DEFAULT"
	{

// C: 		$$ = model.ReferOptionSetDefault
// C: 		yylex.AppendError(yylex.Errorf("The SET DEFAULT clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：`SET DEFAULT`（上游 engine 端按警告忽略，AST 照记）。
$$ = ast::Item::ReferOption(ast::ReferOption::SetDefault);
}

/*
 * The DEFAULT clause specifies a default value for a column.
 * It can be a function or an expression. This means, for example,
 * that you can set the default for a date column to be the value of
 * a function such as NOW() or CURRENT_DATE. While in MySQL 8.0
 * expression default values are required to be enclosed in parentheses,
 * they are NOT required so in TiDB.
 *
 * See https://dev.mysql.com/doc/refman/8.0/en/create-table.html
 *     https://dev.mysql.com/doc/refman/8.0/en/data-type-defaults.html
 */
DefaultValueExpr:
	NowSymOptionFractionParentheses
|	SignedLiteral
|	NextValueForSequenceParentheses
|	BuiltinFunction

BuiltinFunction:
	'(' BuiltinFunction ')'
	{

// C: 		$$ = $2.(*ast.FuncCallExpr)

let v_expr: ast::Expr = $2;
$$ = v_expr;
}
|	identifier '(' ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 		}

let v_name: String = $1;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_name,
    args: Vec::new(),
    offset: @1.first,
    interval_op: false,
});
}
|	identifier '(' ExpressionList ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   $3.([]ast.ExprNode),
// C: 		}

let v_name: String = $1;
let v_args = match yyframe[(3) - 1].take_expr_list() {
    Some(l) => l,
    None => {
        yyerror(&@3, "unsupported: function call arguments");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_name,
    args: v_args,
    offset: @1.first,
    interval_op: false,
});
}
|	"REPLACE" '(' ExpressionList ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   $3.([]ast.ExprNode),
// C: 		}

let v_name: String = $1;
let v_args = match yyframe[(3) - 1].take_expr_list() {
    Some(l) => l,
    None => {
        yyerror(&@3, "unsupported: function call arguments");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_name,
    args: v_args,
    offset: @1.first,
    interval_op: false,
});
}

NowSymOptionFractionParentheses:
	'(' NowSymOptionFractionParentheses ')'
	{

// C: 		$$ = $2.(*ast.FuncCallExpr)

$$ = $2;
}
|	NowSymOptionFraction

NowSymOptionFraction:
	NowSym
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr("CURRENT_TIMESTAMP")}

let v_now_name: String = $1;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: v_now_name.to_ascii_uppercase(),
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	NowSymFunc '(' ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr("CURRENT_TIMESTAMP")}

let v_nowf_name: String = $1;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: v_nowf_name.to_ascii_uppercase(),
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	NowSymFunc '(' NUM ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr("CURRENT_TIMESTAMP"), Args: []ast.ExprNode{ast.NewValueExpr($3, parser.charset, parser.collation)}}

let v_nowfn_name: String = $1;
let v_nowfn_num: ast::Item = $3;
let v_nowfn_arg = match v_nowfn_num {
    ast::Item::Int(n) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Int(n),
        offset: @3.first,
    }),
    ast::Item::BigInt(s) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::BigInt(s),
        offset: @3.first,
    }),
    _ => {
        yyerror(&@3, "unsupported: datetime precision");
        YYERROR();
        ast::Expr::Empty
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: v_nowfn_name.to_ascii_uppercase(),
    args: vec![v_nowfn_arg],
    interval_op: false,
    offset: @1.first,
});
}
|	CurdateSym '(' ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr("CURRENT_DATE")}

let v_curd_name: String = $1;
let v_curd_fn = if v_curd_name.eq_ignore_ascii_case("CURDATE") {
    "CURRENT_DATE".to_string()
} else {
    v_curd_name.to_ascii_uppercase()
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: v_curd_fn,
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	"CURRENT_DATE"
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr("CURRENT_DATE")}

$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: "CURRENT_DATE".to_string(),
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}

NextValueForSequenceParentheses:
	'(' NextValueForSequenceParentheses ')'
	{

// C: 		$$ = $2.(*ast.FuncCallExpr)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	NextValueForSequence

NextValueForSequence:
	"NEXT" "VALUE" forKwd TableName
	{

// C: 		objNameExpr := &ast.TableNameExpr{
// C: 			Name: $4.(*ast.TableName),
// C: 		}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.NextVal),
// C: 			Args:   []ast.ExprNode{objNameExpr},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NEXTVAL" '(' TableName ')'
	{

// C: 		objNameExpr := &ast.TableNameExpr{
// C: 			Name: $3.(*ast.TableName),
// C: 		}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.NextVal),
// C: 			Args:   []ast.ExprNode{objNameExpr},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*
* See https://dev.mysql.com/doc/refman/5.7/en/date-and-time-functions.html#function_localtime
* TODO: Process other three keywords
*/
NowSymFunc:
	"CURRENT_TIMESTAMP"
|	"LOCALTIME"
|	"LOCALTIMESTAMP"
|	builtinNow

NowSym:
	"CURRENT_TIMESTAMP"
|	"LOCALTIME"
|	"LOCALTIMESTAMP"

CurdateSym:
	builtinCurDate
|	"CURRENT_DATE"

SignedLiteral:
	Literal
	{

// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

// 上游 Literal 已是 `ast.ExprNode`（`ast.NewValueExpr` 对 ValueExpr 是直通）。
let v_expr: ast::Expr = $1;
$$ = v_expr;
}
|	'+' NumLiteral
	{

// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Plus, V: ast.NewValueExpr($2, parser.charset, parser.collation)}

let v_num: ast::Item = $2;
let v_value = match v_num {
    ast::Item::Int(n) => ast::Value::Int(n),
    ast::Item::BigInt(s) => ast::Value::BigInt(s),
    ast::Item::Float(s) => ast::Value::Float(s),
    ast::Item::Decimal(s) => ast::Value::Decimal(s),
    _ => {
        yyerror(&@2, "unsupported: numeric literal");
        YYERROR();
        ast::Value::Int(0)
    }
};
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::Plus,
    v: Box::new(ast::Expr::ValueExpr(ast::ValueExpr {
        value: v_value,
        offset: @2.first,
    })),
    offset: @1.first,
});
}
|	'-' NumLiteral
	{

// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Minus, V: ast.NewValueExpr($2, parser.charset, parser.collation)}

let v_num: ast::Item = $2;
let v_value = match v_num {
    ast::Item::Int(n) => ast::Value::Int(n),
    ast::Item::BigInt(s) => ast::Value::BigInt(s),
    ast::Item::Float(s) => ast::Value::Float(s),
    ast::Item::Decimal(s) => ast::Value::Decimal(s),
    _ => {
        yyerror(&@2, "unsupported: numeric literal");
        YYERROR();
        ast::Value::Int(0)
    }
};
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::Minus,
    v: Box::new(ast::Expr::ValueExpr(ast::ValueExpr {
        value: v_value,
        offset: @2.first,
    })),
    offset: @1.first,
});
}

NumLiteral:
	intLit
|	floatLit
|	decLit

StatsType:
	"CARDINALITY"
	{

// C: 		$$ = ast.StatsTypeCardinality

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DEPENDENCY"
	{

// C: 		$$ = ast.StatsTypeDependency

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CORRELATION"
	{

// C: 		$$ = ast.StatsTypeCorrelation

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BindingStatusType:
	"ENABLED"
	{

// C: 		$$ = ast.BindingStatusTypeEnabled

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DISABLED"
	{

// C: 		$$ = ast.BindingStatusTypeDisabled

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CreateStatisticsStmt:
	"CREATE" "STATISTICS" IfNotExists Identifier '(' StatsType ')' "ON" TableName '(' ColumnNameList ')'
	{

// C: 		$$ = &ast.CreateStatisticsStmt{
// C: 			IfNotExists: $3.(bool),
// C: 			StatsName:   $4,
// C: 			StatsType:   $6.(uint8),
// C: 			Table:       $9.(*ast.TableName),
// C: 			Columns:     $11.([]*ast.ColumnName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropStatisticsStmt:
	"DROP" "STATISTICS" Identifier
	{

// C: 		$$ = &ast.DropStatisticsStmt{StatsName: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/**************************************CreateIndexStmt***************************************
 * See https://dev.mysql.com/doc/refman/8.0/en/create-index.html
 *
 * TYPE type_name is recognized as a synonym for USING type_name. However, USING is the preferred form.
 *
 * CREATE [UNIQUE | FULLTEXT | SPATIAL] INDEX index_name
 *     [index_type]
 *     ON tbl_name (key_part,...)
 *     [index_option]
 *     [algorithm_option | lock_option] ...
 *
 * key_part: {col_name [(length)] | (expr)} [ASC | DESC]
 *
 * index_option:
 *     KEY_BLOCK_SIZE [=] value
 *   | index_type
 *   | WITH PARSER parser_name
 *   | COMMENT 'string'
 *   | {VISIBLE | INVISIBLE}
 *   | GLOBAL
 *
 * index_type:
 *     USING {BTREE | HASH}
 *
 * algorithm_option:
 *     ALGORITHM [=] {DEFAULT | INPLACE | COPY}
 *
 * lock_option:
 *     LOCK [=] {DEFAULT | NONE | SHARED | EXCLUSIVE}
 *******************************************************************************************/
CreateIndexStmt:
	"CREATE" IndexKeyTypeOpt "INDEX" IfNotExists Identifier IndexTypeOpt "ON" TableName '(' IndexPartSpecificationList ')' IndexOptionList IndexLockAndAlgorithmOpt
	{

// C: 		var indexOption *ast.IndexOption
// C: 		if $12 != nil {
// C: 			indexOption = $12.(*ast.IndexOption)
// C: 			if indexOption.Tp == model.IndexTypeInvalid {
// C: 				if $6 != nil {
// C: 					indexOption.Tp = $6.(model.IndexType)
// C: 				}
// C: 			}
// C: 		} else {
// C: 			indexOption = &ast.IndexOption{}
// C: 			if $6 != nil {
// C: 				indexOption.Tp = $6.(model.IndexType)
// C: 			}
// C: 		}
// C: 		var indexLockAndAlgorithm *ast.IndexLockAndAlgorithm
// C: 		if $13 != nil {
// C: 			indexLockAndAlgorithm = $13.(*ast.IndexLockAndAlgorithm)
// C: 			if indexLockAndAlgorithm.LockTp == ast.LockTypeDefault && indexLockAndAlgorithm.AlgorithmTp == ast.AlgorithmTypeDefault {
// C: 				indexLockAndAlgorithm = nil
// C: 			}
// C: 		}

// C: 		keyType := $2.(ast.IndexKeyType)
// C: 		isVectorIndex := keyType == ast.IndexKeyTypeVector
// C: 		if isVectorIndex && indexOption.Tp == model.IndexTypeInvalid {
// C: 			indexOption.Tp = model.IndexTypeHNSW
// C: 		}
// C: 		if (isVectorIndex && indexOption.Tp != model.IndexTypeHNSW) || (!isVectorIndex && indexOption.Tp == model.IndexTypeHNSW) {
// C: 			yylex.AppendError(ErrSyntax)
// C: 			return 1
// C: 		}
// C: 		partSpecs := $10.([]*ast.IndexPartSpecification)
// C: 		if keyType == ast.IndexKeyTypeVector {
// C: 			if len(partSpecs) != 1 || partSpecs[0].Expr == nil {
// C: 				yylex.AppendError(ErrSyntax)
// C: 				return 1
// C: 			}
// C: 		}

// C: 		$$ = &ast.CreateIndexStmt{
// C: 			IfNotExists:             $4.(bool),
// C: 			IndexName:               $5,
// C: 			Table:                   $8.(*ast.TableName),
// C: 			IndexPartSpecifications: partSpecs,
// C: 			IndexOption:             indexOption,
// C: 			KeyType:                 $2.(ast.IndexKeyType),
// C: 			LockAlg:                 indexLockAndAlgorithm,
// C: 		}

let v_key = match yyframe[(2) - 1].take_index_key_type() {
    Some(k) => k,
    None => {
        yyerror(&@2, "unsupported: index key type");
        YYERROR();
        ast::IndexKeyType::None
    }
};
let v_ine = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
if v_ine {
    // 片 37 MySQL 对齐：MySQL 26.10 的 CREATE INDEX 不支持 IF NOT EXISTS
    // （1064）。
    yyerror(&@4, "syntax error: IF NOT EXISTS is not supported in CREATE INDEX");
    YYERROR();
}
let v_name: String = $5;
let v_itype: ast::Item = $6;
let v_itype = match v_itype {
    ast::Item::Empty => ast::IndexType::Invalid,
    ast::Item::IndexType(t) => t,
    _ => {
        yyerror(&@6, "unsupported: index type");
        YYERROR();
        ast::IndexType::Invalid
    }
};
let v_tbl = match yyframe[(8) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@8, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_parts = match yyframe[(10) - 1].take_index_parts() {
    Some(l) => l,
    None => {
        yyerror(&@10, "unsupported: index part list");
        YYERROR();
        Vec::new()
    }
};
let v_iopt: ast::Item = $12;
match v_iopt {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@12, "unsupported: index option");
        YYERROR();
    }
}
let v_lockalg: ast::Item = $13;
match v_lockalg {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@13, "unsupported: index algorithm/lock option");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::CreateIndex(Box::new(ast::CreateIndexStmt {
    if_not_exists: v_ine,
    index_name: v_name,
    table: v_tbl,
    index_part_specifications: v_parts,
    key_type: v_key,
    index_type: v_itype,
    offset: @1.first,
}));
}

IndexPartSpecificationListOpt:
	{

// C: 		$$ = ([]*ast.IndexPartSpecification)(nil)

// 第十九片：未写索引键清单（`ReferDef` 的引用列可省略）。
$$ = ast::Item::IndexPartSpecifications(Vec::new());
}
|	'(' IndexPartSpecificationList ')'
	{

// C: 		$$ = $2

// 第十九片：括号索引键清单透传。
let v_ipsl_item: ast::Item = $2;
match v_ipsl_item {
    ast::Item::IndexPartSpecifications(k) => $$ = ast::Item::IndexPartSpecifications(k),
    _ => {
        yyerror(&@2, "unsupported: index part list");
        YYERROR();
    }
}
}

IndexPartSpecificationList:
	IndexPartSpecification
	{

// C: 		$$ = []*ast.IndexPartSpecification{$1.(*ast.IndexPartSpecification)}

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::IndexPartSpecifications(l) => ast::Item::IndexPartSpecifications(l),
    _ => {
        yyerror(&@1, "unsupported: index part specification");
        YYERROR();
        ast::Item::IndexPartSpecifications(Vec::new())
    }
};
}
|	IndexPartSpecificationList ',' IndexPartSpecification
	{

// C: 		$$ = append($1.([]*ast.IndexPartSpecification), $3.(*ast.IndexPartSpecification))

let mut v_list = match yyframe[(1) - 1].take_index_parts() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_item: ast::Item = $3;
match v_item {
    ast::Item::IndexPartSpecifications(l) => v_list.extend(l),
    _ => {
        yyerror(&@3, "unsupported: index part specification");
        YYERROR();
    }
}
$$ = ast::Item::IndexPartSpecifications(v_list);
}

IndexPartSpecification:
	ColumnName OptFieldLen OptOrder
	{

// C: 		$$ = &ast.IndexPartSpecification{Column: $1.(*ast.ColumnName), Length: $2.(int), Desc: $3.(bool)}

let v_cn = match yyframe[(1) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@1, "unsupported: collation name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_desc = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: index part order");
        YYERROR();
        false
    }
};
$$ = ast::Item::IndexPartSpecifications(vec![ast::IndexPartSpecification {
    column: v_cn,
    length: v_len,
    desc: v_desc,
    expr: None,
    offset: @1.first,
}]);
}
|	'(' Expression ')' OptOrder
	{

// C: 		$$ = &ast.IndexPartSpecification{Expr: $2, Desc: $4.(bool)}

// 第十九片：函数索引表达式键 `((expr)) [ASC|DESC]` 直译
// （`IndexPartSpecification{Expr, Desc}`——`Expr != nil` 即表达式键，
// 与上游 `IndexPartSpecification.Expr` 字段镜像）。
let v_fi_expr: ast::Expr = $2;
let v_fi_desc = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
$$ = ast::Item::IndexPartSpecifications(vec![ast::IndexPartSpecification {
    column: ast::ColumnName::default(),
    length: -1,
    desc: v_fi_desc,
    expr: Some(v_fi_expr),
    offset: @1.first,
}]);
}

IndexLockAndAlgorithmOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	LockClause
	{

// C: 		$$ = &ast.IndexLockAndAlgorithm{
// C: 			LockTp:      $1.(ast.LockType),
// C: 			AlgorithmTp: ast.AlgorithmTypeDefault,
// C: 		}

// DDL 片：索引 LOCK 选项未译——显式拒绝。
yyerror(&@1, "unsupported: index algorithm/lock option");
YYERROR();
}
|	AlgorithmClause
	{

// C: 		$$ = &ast.IndexLockAndAlgorithm{
// C: 			LockTp:      ast.LockTypeDefault,
// C: 			AlgorithmTp: $1.(ast.AlgorithmType),
// C: 		}

// DDL 片：索引 ALGORITHM 选项未译——显式拒绝。
yyerror(&@1, "unsupported: index algorithm/lock option");
YYERROR();
}
|	LockClause AlgorithmClause
	{

// C: 		$$ = &ast.IndexLockAndAlgorithm{
// C: 			LockTp:      $1.(ast.LockType),
// C: 			AlgorithmTp: $2.(ast.AlgorithmType),
// C: 		}

// DDL 片：索引 LOCK/ALGORITHM 选项未译——显式拒绝。
yyerror(&@1, "unsupported: index algorithm/lock option");
YYERROR();
}
|	AlgorithmClause LockClause
	{

// C: 		$$ = &ast.IndexLockAndAlgorithm{
// C: 			LockTp:      $2.(ast.LockType),
// C: 			AlgorithmTp: $1.(ast.AlgorithmType),
// C: 		}

// DDL 片：索引 ALGORITHM/LOCK 选项未译——显式拒绝。
yyerror(&@1, "unsupported: index algorithm/lock option");
YYERROR();
}

IndexKeyTypeOpt:
	{

// C: 		$$ = ast.IndexKeyTypeNone

$$ = ast::Item::IndexKeyType(ast::IndexKeyType::None);
}
|	"UNIQUE"
	{

// C: 		$$ = ast.IndexKeyTypeUnique

$$ = ast::Item::IndexKeyType(ast::IndexKeyType::Unique);
}
|	"SPATIAL"
	{

// C: 		$$ = ast.IndexKeyTypeSpatial

// DDL 片：SPATIAL 索引未译——显式拒绝。
yyerror(&@1, "unsupported: SPATIAL index");
YYERROR();
}
|	"FULLTEXT"
	{

// C: 		$$ = ast.IndexKeyTypeFullText

// DDL 片：FULLTEXT 索引未译——显式拒绝。
yyerror(&@1, "unsupported: FULLTEXT index");
YYERROR();
}
|	"VECTOR"
	{

// C: 		$$ = ast.IndexKeyTypeVector

// DDL 片：VECTOR 索引（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: VECTOR index");
YYERROR();
}

/**************************************AlterDatabaseStmt***************************************
 * See https://dev.mysql.com/doc/refman/5.7/en/alter-database.html
 * 'ALTER DATABASE ... UPGRADE DATA DIRECTORY NAME' is not supported yet.
 *
 *  ALTER {DATABASE | SCHEMA} [db_name]
 *   alter_specification ...
 *
 *  alter_specification:
 *   [DEFAULT] CHARACTER SET [=] charset_name
 * | [DEFAULT] COLLATE [=] collation_name
 * | [DEFAULT] ENCRYPTION [=] {'Y' | 'N'}
 *******************************************************************************************/
AlterDatabaseStmt:
	"ALTER" DatabaseSym DBName DatabaseOptionList
	{

// C: 		$$ = &ast.AlterDatabaseStmt{
// C: 			Name:                 model.NewCIStr($3),
// C: 			AlterDefaultDatabase: false,
// C: 			Options:              $4.([]*ast.DatabaseOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" DatabaseSym DatabaseOptionList
	{

// C: 		$$ = &ast.AlterDatabaseStmt{
// C: 			Name:                 model.NewCIStr(""),
// C: 			AlterDefaultDatabase: true,
// C: 			Options:              $3.([]*ast.DatabaseOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Create Database Statement
 *  CREATE {DATABASE | SCHEMA} [IF NOT EXISTS] db_name
 *      [create_specification] ...
 *
 *  create_specification:
 *      [DEFAULT] CHARACTER SET [=] charset_name
 *    | [DEFAULT] COLLATE [=] collation_name
 *    | [DEFAULT] ENCRYPTION [=] {'Y' | 'N'}
 *******************************************************************/
CreateDatabaseStmt:
	"CREATE" DatabaseSym IfNotExists DBName DatabaseOptionListOpt
	{

// C: 		$$ = &ast.CreateDatabaseStmt{
// C: 			IfNotExists: $3.(bool),
// C: 			Name:        model.NewCIStr($4),
// C: 			Options:     $5.([]*ast.DatabaseOption),
// C: 		}

// 片 41：`CREATE DATABASE|SCHEMA [IF NOT EXISTS] name [options]` 直译。
let v_cdb_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_cdb_name: String = $4;
let v_cdb_opts = match yyframe[(5) - 1].take_database_options() {
    Some(o) => o,
    None => {
        yyerror(&@5, "unsupported: database options");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::CreateDatabase(Box::new(ast::CreateDatabaseStmt {
    if_not_exists: v_cdb_ine,
    name: v_cdb_name,
    options: v_cdb_opts,
    offset: @1.first,
}));
}

DBName:
	Identifier

PolicyName:
	Identifier

ResourceGroupName:
	Identifier
|	"DEFAULT"

DatabaseOption:
	DefaultKwdOpt CharsetKw EqOpt CharsetName
	{

// C: 		$$ = &ast.DatabaseOption{Tp: ast.DatabaseOptionCharset, Value: $4}

// 片 41：`[DEFAULT] CHARACTER SET [=] name` 数据库选项。
let v_dbo_cs: String = $4;
$$ = ast::Item::DatabaseOption(ast::DatabaseOption {
    tp: ast::DatabaseOptionType::Charset,
    value: v_dbo_cs,
    offset: @1.first,
});
}
|	DefaultKwdOpt "COLLATE" EqOpt CollationName
	{

// C: 		$$ = &ast.DatabaseOption{Tp: ast.DatabaseOptionCollate, Value: $4}

// 片 41：`[DEFAULT] COLLATE [=] name` 数据库选项。
let v_dbo_col: String = $4;
$$ = ast::Item::DatabaseOption(ast::DatabaseOption {
    tp: ast::DatabaseOptionType::Collate,
    value: v_dbo_col,
    offset: @1.first,
});
}
|	DefaultKwdOpt "ENCRYPTION" EqOpt EncryptionOpt
	{

// C: 		$$ = &ast.DatabaseOption{Tp: ast.DatabaseOptionEncryption, Value: $4}

// 片 41：`[DEFAULT] ENCRYPTION [=] 'Y'|'N'` 数据库选项。
let v_dbo_enc: String = $4;
$$ = ast::Item::DatabaseOption(ast::DatabaseOption {
    tp: ast::DatabaseOptionType::Encryption,
    value: v_dbo_enc,
    offset: @1.first,
});
}
|	DefaultKwdOpt PlacementPolicyOption
	{

// C: 		placementOptions := $2.(*ast.PlacementOption)
// C: 		$$ = &ast.DatabaseOption{
// C: 			// offset trick, enums are identical but of different type
// C: 			Tp:        ast.DatabaseOptionType(placementOptions.Tp),
// C: 			Value:     placementOptions.StrValue,
// C: 			UintValue: placementOptions.UintValue,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PlacementPolicyOption
	{

// C: 		placementOptions := $1.(*ast.PlacementOption)
// C: 		$$ = &ast.DatabaseOption{
// C: 			// offset trick, enums are identical but of different type
// C: 			Tp:        ast.DatabaseOptionType(placementOptions.Tp),
// C: 			Value:     placementOptions.StrValue,
// C: 			UintValue: placementOptions.UintValue,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SET" "TIFLASH" "REPLICA" LengthNum LocationLabelList
	{

// C: 		tiflashReplicaSpec := &ast.TiFlashReplicaSpec{
// C: 			Count:  $4.(uint64),
// C: 			Labels: $5.([]string),
// C: 		}
// C: 		$$ = &ast.DatabaseOption{
// C: 			Tp:             ast.DatabaseSetTiFlashReplica,
// C: 			TiFlashReplica: tiflashReplicaSpec,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DatabaseOptionListOpt:
	{

// C: 		$$ = []*ast.DatabaseOption{}

$$ = ast::Item::DatabaseOptions(Vec::new());
}
|	DatabaseOptionList

DatabaseOptionList:
	DatabaseOption
	{

// C: 		$$ = []*ast.DatabaseOption{$1.(*ast.DatabaseOption)}

let v_dbl_one = match yyframe[(1) - 1].take_database_option() {
    Some(o) => o,
    None => {
        yyerror(&@1, "unsupported: database option");
        YYERROR();
        ast::DatabaseOption::default()
    }
};
$$ = ast::Item::DatabaseOptions(vec![v_dbl_one]);
}
|	DatabaseOptionList DatabaseOption
	{

// C: 		$$ = append($1.([]*ast.DatabaseOption), $2.(*ast.DatabaseOption))

let mut v_dbl_list = match yyframe[(1) - 1].take_database_options() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: database option list");
        YYERROR();
        Vec::new()
    }
};
let v_dbl_next = match yyframe[(2) - 1].take_database_option() {
    Some(o) => o,
    None => {
        yyerror(&@2, "unsupported: database option");
        YYERROR();
        ast::DatabaseOption::default()
    }
};
v_dbl_list.push(v_dbl_next);
$$ = ast::Item::DatabaseOptions(v_dbl_list);
}

/*******************************************************************
 *
 *  Create Table Statement
 *
 *  Example:
 *      CREATE TABLE Persons
 *      (
 *          P_Id int NOT NULL,
 *          LastName varchar(255) NOT NULL,
 *          FirstName varchar(255),
 *          Address varchar(255),
 *          City varchar(255),
 *          PRIMARY KEY (P_Id)
 *      )
 *******************************************************************/
CreateTableStmt:
	"CREATE" OptTemporary "TABLE" IfNotExists TableName TableElementListOpt CreateTableOptionListOpt PartitionOpt DuplicateOpt AsOpt CreateTableSelectOpt OnCommitOpt
	{

// C: 		stmt := $6.(*ast.CreateTableStmt)
// C: 		stmt.Table = $5.(*ast.TableName)
// C: 		stmt.IfNotExists = $4.(bool)
// C: 		stmt.TemporaryKeyword = $2.(ast.TemporaryKeyword)
// C: 		stmt.Options = $7.([]*ast.TableOption)
// C: 		if $8 != nil {
// C: 			stmt.Partition = $8.(*ast.PartitionOptions)
// C: 		}
// C: 		stmt.OnDuplicate = $9.(ast.OnDuplicateKeyHandlingType)
// C: 		stmt.Select = $11.(*ast.CreateTableStmt).Select
// C: 		if ($12 != nil && stmt.TemporaryKeyword != ast.TemporaryGlobal) || (stmt.TemporaryKeyword == ast.TemporaryGlobal && $12 == nil) {
// C: 			yylex.AppendError(yylex.Errorf("GLOBAL TEMPORARY and ON COMMIT DELETE ROWS must appear together"))
// C: 		} else {
// C: 			if stmt.TemporaryKeyword == ast.TemporaryGlobal {
// C: 				stmt.OnCommitDelete = $12.(bool)
// C: 			}
// C: 		}
// C: 		$$ = stmt

let v_temp: ast::Item = $2;
let v_temp_kw = match v_temp {
    ast::Item::TemporaryKeyword(t) => t,
    ast::Item::Empty => ast::TemporaryKeyword::None,
    _ => {
        yyerror(&@2, "unsupported: TEMPORARY table");
        YYERROR();
        ast::TemporaryKeyword::None
    }
};
let v_ine = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_tbl = match yyframe[(5) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_elem = match yyframe[(6) - 1].take_create_table_stmt() {
    Some(c) => c,
    None => {
        yyerror(&@6, "unsupported: table element list");
        YYERROR();
        ast::CreateTableStmt::default()
    }
};
let v_opts = match yyframe[(7) - 1].take_table_options() {
    Some(o) => o,
    None => {
        yyerror(&@7, "unsupported: index option");
        YYERROR();
        Vec::new()
    }
};
let v_part: ast::Item = $8;
let v_part = match v_part {
    ast::Item::Empty => None,
    ast::Item::PartitionOptions(p) => Some(p),
    _ => {
        yyerror(&@8, "unsupported: partition definition");
        YYERROR();
        None
    }
};
let v_dup: ast::Item = $9;
match v_dup {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@9, "unsupported: CREATE TABLE ... SELECT modifier");
        YYERROR();
    }
}
let v_select_item: ast::Item = $11;
let v_select = match v_select_item {
    ast::Item::Empty => None,
    ast::Item::ResultSetNode(s) => Some(s),
    _ => {
        yyerror(&@11, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
        None
    }
};
let v_oncommit: ast::Item = $12;
match v_oncommit {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@12, "unsupported: ON COMMIT clause");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::CreateTable(Box::new(ast::CreateTableStmt {
    table: v_tbl,
    refer_table: None,
    if_not_exists: v_ine,
    cols: v_elem.cols,
    constraints: v_elem.constraints,
    options: v_opts,
    partition: v_part,
    select: v_select,
    temporary: v_temp_kw,
    offset: @1.first,
}));
}
|	"CREATE" OptTemporary "TABLE" IfNotExists TableName LikeTableWithOrWithoutParen OnCommitOpt
	{

// C: 		tmp := &ast.CreateTableStmt{
// C: 			Table:            $5.(*ast.TableName),
// C: 			ReferTable:       $6.(*ast.TableName),
// C: 			IfNotExists:      $4.(bool),
// C: 			TemporaryKeyword: $2.(ast.TemporaryKeyword),
// C: 		}
// C: 		if ($7 != nil && tmp.TemporaryKeyword != ast.TemporaryGlobal) || (tmp.TemporaryKeyword == ast.TemporaryGlobal && $7 == nil) {
// C: 			yylex.AppendError(yylex.Errorf("GLOBAL TEMPORARY and ON COMMIT DELETE ROWS must appear together"))
// C: 		} else {
// C: 			if tmp.TemporaryKeyword == ast.TemporaryGlobal {
// C: 				tmp.OnCommitDelete = $7.(bool)
// C: 			}
// C: 		}
// C: 		$$ = tmp

// DDL 剩余片：`CREATE TABLE [IF NOT EXISTS] tbl LIKE src` 直译
// （`CreateTableStmt{ReferTable}`；TEMPORARY 与 ON COMMIT 仍显式拒绝）。
let v_like_temp: ast::Item = $2;
let v_like_temp_kw = match v_like_temp {
    ast::Item::TemporaryKeyword(t) => t,
    ast::Item::Empty => ast::TemporaryKeyword::None,
    _ => {
        yyerror(&@2, "unsupported: TEMPORARY table");
        YYERROR();
        ast::TemporaryKeyword::None
    }
};
let v_like_ine = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_like_tbl = match yyframe[(5) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_like_ref = match yyframe[(6) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@6, "unsupported: LIKE source table");
        YYERROR();
        ast::TableName::default()
    }
};
let v_like_oncommit: ast::Item = $7;
match v_like_oncommit {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: ON COMMIT clause");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::CreateTable(Box::new(ast::CreateTableStmt {
    table: v_like_tbl,
    refer_table: Some(v_like_ref),
    if_not_exists: v_like_ine,
    cols: Vec::new(),
    constraints: Vec::new(),
    options: Vec::new(),
    select: None,
    partition: None,
    temporary: v_like_temp_kw,
    offset: @1.first,
}));
}
|	"CREATE" OptTemporary "TABLE" IfNotExists TableName SubSelect SetOpr SubSelect OrderByOptional SelectStmtLimitOpt OnCommitOpt
	{

// 片 41：MySQL `CREATE TABLE t (SELECT ...) UNION (SELECT ...) [ORDER BY/LIMIT]`
// 无列定义 CTAS 形态（裸括号查询表达式；`AS (SELECT ...)` 走既有规则）。
let v_ct2_temp: ast::Item = $2;
let v_ct2_temp_kw = match v_ct2_temp {
    ast::Item::TemporaryKeyword(t) => t,
    ast::Item::Empty => ast::TemporaryKeyword::None,
    _ => {
        yyerror(&@2, "unsupported: TEMPORARY table");
        YYERROR();
        ast::TemporaryKeyword::None
    }
};
let v_ct2_ine = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_ct2_tbl = match yyframe[(5) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_ct2_left_expr: ast::Expr = $6;
let v_ct2_left_sub = match v_ct2_left_expr {
    ast::Expr::SubqueryExpr(su) => su,
    _ => {
        yyerror(&@6, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @6.first,
        }
    }
};
let v_ct2_tp = match std::mem::replace(&mut yyframe[(7) - 1].item, ast::Item::Empty) {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&@7, "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_ct2_right_expr: ast::Expr = $8;
let v_ct2_right_sub = match v_ct2_right_expr {
    ast::Expr::SubqueryExpr(su) => su,
    _ => {
        yyerror(&@8, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @8.first,
        }
    }
};
let v_ct2_left_list = match ast::SetOprSelectList::from_subquery(v_ct2_left_sub) {
    Some(l) => l,
    None => {
        yyerror(&@6, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
let mut v_ct2_right_list = match ast::SetOprSelectList::from_subquery(v_ct2_right_sub) {
    Some(l) => l,
    None => {
        yyerror(&@8, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
v_ct2_right_list.after_set_operator = Some(v_ct2_tp);
let v_ct2_ob_item: ast::Item = $9;
let v_ct2_order_by = match v_ct2_ob_item {
    ast::Item::Empty => None,
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&@9, "unsupported: ORDER BY clause");
        YYERROR();
        None
    }
};
let v_ct2_lim_item: ast::Item = $10;
let v_ct2_limit = match v_ct2_lim_item {
    ast::Item::Empty => None,
    ast::Item::Limit(lim) => Some(lim),
    _ => {
        yyerror(&@10, "unsupported: LIMIT clause");
        YYERROR();
        None
    }
};
let v_ct2_oncommit: ast::Item = $11;
match v_ct2_oncommit {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@11, "unsupported: ON COMMIT clause");
        YYERROR();
    }
}
let v_ct2_set = ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: vec![
            ast::SetOprItem::SelectList(Box::new(v_ct2_left_list)),
            ast::SetOprItem::SelectList(Box::new(v_ct2_right_list)),
        ],
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: @6.first,
    },
    order_by: v_ct2_order_by,
    limit: v_ct2_limit,
    is_in_braces: false,
    with: None,
    offset: @6.first,
};
let v_ct2_sel = Some(Box::new(ast::ResultSetNode::SetOpr(Box::new(v_ct2_set))));
(yyval).statement = ast::Statement::CreateTable(Box::new(ast::CreateTableStmt {
    temporary: v_ct2_temp_kw,
    table: v_ct2_tbl,
    refer_table: None,
    if_not_exists: v_ct2_ine,
    cols: Vec::new(),
    constraints: Vec::new(),
    options: Vec::new(),
    partition: None,
    select: v_ct2_sel,
    offset: @1.first,
}));
}

OnCommitOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"ON" "COMMIT" "DELETE" "ROWS"
	{

// C: 		$$ = true

// DDL 片：ON COMMIT 未译——显式拒绝。
yyerror(&@1, "unsupported: ON COMMIT clause");
YYERROR();
}
|	"ON" "COMMIT" "PRESERVE" "ROWS"
	{

// C: 		$$ = false

// DDL 片：ON COMMIT 未译——显式拒绝。
yyerror(&@1, "unsupported: ON COMMIT clause");
YYERROR();
}

DefaultKwdOpt:
	%prec lowerThanCharsetKwd
	{}
|	"DEFAULT"

PartitionOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"PARTITION" "BY" PartitionMethod PartitionNumOpt SubPartitionOpt PartitionDefinitionListOpt UpdateIndexesOpt
	{

// C: 		method := $3.(*ast.PartitionMethod)
// C: 		method.Num = $4.(uint64)
// C: 		sub, _ := $5.(*ast.PartitionMethod)
// C: 		defs, _ := $6.([]*ast.PartitionDefinition)
// C: 		UpdateIndexes, _ := $7.([]*ast.Constraint)
// C: 		opt := &ast.PartitionOptions{
// C: 			PartitionMethod: *method,
// C: 			Sub:             sub,
// C: 			Definitions:     defs,
// C: 			UpdateIndexes:   UpdateIndexes,
// C: 		}
// C: 		if err := opt.Validate(); err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = opt

// 第十九片：`PARTITION BY <method> [PARTITIONS n] [(defs…)]` 基础形态直译
// （HASH/KEY/RANGE/LIST + 无 VALUES/VALUES LESS THAN/VALUES IN 定义）。
// `SUBPARTITION BY`/`UPDATE INDEXES`/`INTERVAL`/`SYSTEM_TIME` 在各自臂显式
// 拒绝；上游 `opt.Validate()` 的类型-定义匹配校验不进解析层（偏差见 docs）。
let mut v_po_method = match yyframe[(3) - 1].take_partition_method() {
    Some(m) => *m,
    None => {
        YYERROR();
        ast::PartitionMethod::default()
    }
};
let v_po_num_item: ast::Item = $4;
v_po_method.num = match v_po_num_item {
    ast::Item::Int(n) => n as u64,
    _ => {
        yyerror(&@4, "unsupported: PARTITIONS number");
        YYERROR();
        0
    }
};
let v_po_sub_item: ast::Item = $5;
match v_po_sub_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@5, "unsupported: SUBPARTITION BY");
        YYERROR();
    }
}
let v_po_defs_item: ast::Item = $6;
let v_po_defs = match v_po_defs_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::PartitionDefinitions(d) => d,
    _ => {
        yyerror(&@6, "unsupported: partition definitions");
        YYERROR();
        Vec::new()
    }
};
let v_po_ui_item: ast::Item = $7;
match v_po_ui_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: UPDATE INDEXES");
        YYERROR();
    }
}
$$ = ast::Item::PartitionOptions(Box::new(ast::PartitionOptions {
    method: v_po_method,
    num: 0,
    definitions: v_po_defs,
    offset: @1.first,
}));
}

GlobalOrLocal:
	"LOCAL"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GLOBAL"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UpdateIndexElem:
	Identifier GlobalOrLocal
	{

// C: 		opt := &ast.IndexOption{Global: $2.(bool)}
// C: 		$$ = &ast.Constraint{
// C: 			Name:   $1,
// C: 			Option: opt,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UpdateIndexesList:
	UpdateIndexElem
	{

// C: 		$$ = []*ast.Constraint{$1.(*ast.Constraint)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	UpdateIndexesList ',' UpdateIndexElem
	{

// C: 		$$ = append($1.([]*ast.Constraint), $3.(*ast.Constraint))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UpdateIndexesOpt:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"UPDATE" "INDEXES" '(' UpdateIndexesList ')'
	{

// C: 		$$ = $4

// 片 39：INDEXES 因 `SHOW INDEXES` 词法化后该臂才可达；MySQL 26.10 对
// `UPDATE INDEXES (…)` 报 1064（探针确认），显式拒绝（不静默丢分区选项）。
yyerror(&@1, "unsupported: UPDATE INDEXES");
YYERROR();
$$ = ast::Item::Empty;
}

SubPartitionMethod:
	LinearOpt "KEY" PartitionKeyAlgorithmOpt '(' ColumnNameListOpt ')'
	{

// C: 		keyAlgorithm, _ := $3.(*ast.PartitionKeyAlgorithm)
// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:           model.PartitionTypeKey,
// C: 			Linear:       len($1) != 0,
// C: 			ColumnNames:  $5.([]*ast.ColumnName),
// C: 			KeyAlgorithm: keyAlgorithm,
// C: 		}

// 第十九片：`[LINEAR] KEY [ALGORITHM = 1|2] (cols)` 直译（`ColumnNames`/
// `Linear`/`KeyAlgorithm` 镜像）。
let v_skm_linear: String = $1;
let v_skm_linear = !v_skm_linear.is_empty();
let v_skm_ka_item: ast::Item = $3;
let v_skm_ka = match v_skm_ka_item {
    ast::Item::Empty => None,
    ast::Item::Int(n) => Some(n as u64),
    _ => {
        yyerror(&@3, "unsupported: KEY ALGORITHM");
        YYERROR();
        None
    }
};
let v_skm_cols = match yyframe[(5) - 1].take_column_names() {
    Some(c) => c,
    None => {
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::Key,
    linear: v_skm_linear,
    expr: None,
    column_names: v_skm_cols,
    key_algorithm: v_skm_ka,
    num: 0,
}));
}
|	LinearOpt "HASH" '(' BitExpr ')'
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:     model.PartitionTypeHash,
// C: 			Linear: len($1) != 0,
// C: 			Expr:   $4.(ast.ExprNode),
// C: 		}

// 第十九片：`[LINEAR] HASH (expr)` 直译。
let v_shm_linear: String = $1;
let v_shm_linear = !v_shm_linear.is_empty();
let v_shm_expr: ast::Expr = $4;
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::Hash,
    linear: v_shm_linear,
    expr: Some(v_shm_expr),
    column_names: Vec::new(),
    key_algorithm: None,
    num: 0,
}));
}

PartitionKeyAlgorithmOpt:
	/* empty */
	{

// C: 		$$ = nil

// 第十九片：未写 KEY ALGORITHM（`KeyAlgorithm: nil` 镜像）。
$$ = ast::Item::Empty;
}
|	"ALGORITHM" eq NUM
	{

// C: 		tp := getUint64FromNUM($3)
// C: 		if tp != 1 && tp != 2 {
// C: 			yylex.AppendError(ErrSyntax)
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.PartitionKeyAlgorithm{
// C: 			Type: tp,
// C: 		}

// 第十九片：`ALGORITHM = 1|2` 直译（非 1/2 的值按上游 ErrSyntax 拒绝）。
let v_pka = match yyframe[(3) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
if v_pka != 1 && v_pka != 2 {
    yyerror(&@3, "syntax: KEY ALGORITHM must be 1 or 2");
    YYERROR();
}
$$ = ast::Item::Int(v_pka);
}

PartitionMethod:
	SubPartitionMethod
|	"RANGE" '(' BitExpr ')' PartitionIntervalOpt
	{

// C: 		partitionInterval, _ := $5.(*ast.PartitionInterval)
// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:       model.PartitionTypeRange,
// C: 			Expr:     $3.(ast.ExprNode),
// C: 			Interval: partitionInterval,
// C: 		}

// 第十九片：`RANGE (expr)` 直译（`PartitionMethod{Tp: Range, Expr}`；
// `INTERVAL` 语法糖在 `PartitionIntervalOpt` 的 INTERVAL 臂显式拒绝）。
let v_pm_expr: ast::Expr = $3;
let v_pm_iv_item: ast::Item = $5;
match v_pm_iv_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@5, "unsupported: RANGE INTERVAL");
        YYERROR();
    }
}
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::Range,
    linear: false,
    expr: Some(v_pm_expr),
    column_names: Vec::new(),
    key_algorithm: None,
    num: 0,
}));
}
|	"RANGE" FieldsOrColumns '(' ColumnNameList ')' PartitionIntervalOpt
	{

// C: 		partitionInterval, _ := $6.(*ast.PartitionInterval)
// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:          model.PartitionTypeRange,
// C: 			ColumnNames: $4.([]*ast.ColumnName),
// C: 			Interval:    partitionInterval,
// C: 		}

// 第十九片：`RANGE COLUMNS (cols)` 直译（`ColumnNames` 镜像）。
let v_pm_cols = match yyframe[(4) - 1].take_column_names() {
    Some(c) => c,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_pm_iv2_item: ast::Item = $6;
match v_pm_iv2_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@6, "unsupported: RANGE INTERVAL");
        YYERROR();
    }
}
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::Range,
    linear: false,
    expr: None,
    column_names: v_pm_cols,
    key_algorithm: None,
    num: 0,
}));
}
|	"LIST" '(' BitExpr ')'
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:   model.PartitionTypeList,
// C: 			Expr: $3.(ast.ExprNode),
// C: 		}

// 第十九片：`LIST (expr)` 直译。
let v_pm_lexpr: ast::Expr = $3;
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::List,
    linear: false,
    expr: Some(v_pm_lexpr),
    column_names: Vec::new(),
    key_algorithm: None,
    num: 0,
}));
}
|	"LIST" FieldsOrColumns '(' ColumnNameList ')'
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:          model.PartitionTypeList,
// C: 			ColumnNames: $4.([]*ast.ColumnName),
// C: 		}

// 第十九片：`LIST COLUMNS (cols)` 直译。
let v_pm_lcols = match yyframe[(4) - 1].take_column_names() {
    Some(c) => c,
    None => {
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::PartitionMethod(Box::new(ast::PartitionMethod {
    tp: ast::PartitionType::List,
    linear: false,
    expr: None,
    column_names: v_pm_lcols,
    key_algorithm: None,
    num: 0,
}));
}
|	"SYSTEM_TIME" "INTERVAL" Expression TimeUnit
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:   model.PartitionTypeSystemTime,
// C: 			Expr: $3.(ast.ExprNode),
// C: 			Unit: $4.(ast.TimeUnitType),
// C: 		}

// 第十九片：`SYSTEM_TIME INTERVAL …`（TiDB 版本化分区）——显式拒绝。
yyerror(&@1, "unsupported: SYSTEM_TIME INTERVAL partitioning (TiDB-specific)");
YYERROR();
}
|	"SYSTEM_TIME" "LIMIT" LengthNum
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp:    model.PartitionTypeSystemTime,
// C: 			Limit: $3.(uint64),
// C: 		}

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: SYSTEM_TIME LIMIT partitioning (TiDB-specific)");
YYERROR();
}
|	"SYSTEM_TIME"
	{

// C: 		$$ = &ast.PartitionMethod{
// C: 			Tp: model.PartitionTypeSystemTime,
// C: 		}

// 第十九片：`SYSTEM_TIME`（TiDB 版本化分区）——显式拒绝。
yyerror(&@1, "unsupported: SYSTEM_TIME partitioning (TiDB-specific)");
YYERROR();
}

PartitionIntervalOpt:
	{

// C: 		$$ = nil

// 第十九片：未写 INTERVAL（`PartitionMethod.Interval: nil` 镜像）。
$$ = ast::Item::Empty;
}
|	"INTERVAL" '(' IntervalExpr ')' FirstAndLastPartOpt NullPartOpt MaxValPartOpt
	{

// C: 		partitionInterval := &ast.PartitionInterval{
// C: 			IntervalExpr:  $3.(ast.PartitionIntervalExpr),
// C: 			FirstRangeEnd: $5.(ast.PartitionInterval).FirstRangeEnd,
// C: 			LastRangeEnd:  $5.(ast.PartitionInterval).LastRangeEnd,
// C: 			NullPart:      $6.(bool),
// C: 			MaxValPart:    $7.(bool),
// C: 		}
// C: 		startOffset := parser.yyVAL.offset
// C: 		endOffset := parser.yylval.offset
// C: 		partitionInterval.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = partitionInterval

// 第十九片：`RANGE … INTERVAL (…)` 语法糖（上游在 ddl 层展开为生成
// 分区定义）不进本片 AST——显式拒绝。
yyerror(&@1, "unsupported: RANGE INTERVAL partitioning");
YYERROR();
}

IntervalExpr:
	BitExpr
	{

// C: 		$$ = ast.PartitionIntervalExpr{Expr: $1, TimeUnit: ast.TimeUnitInvalid}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	BitExpr TimeUnit
	{

// C: 		$$ = ast.PartitionIntervalExpr{Expr: $1, TimeUnit: $2.(ast.TimeUnitType)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

NullPartOpt:
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NULL" "PARTITION"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

MaxValPartOpt:
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAXVALUE" "PARTITION"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

FirstAndLastPartOpt:
	{

// C: 		$$ = ast.PartitionInterval{} // First/LastRangeEnd defaults to nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FIRST" "PARTITION" "LESS" "THAN" '(' BitExpr ')' "LAST" "PARTITION" "LESS" "THAN" '(' BitExpr ')'
	{

// C: 		first := $6.(ast.ExprNode)
// C: 		last := $13.(ast.ExprNode)
// C: 		$$ = ast.PartitionInterval{
// C: 			FirstRangeEnd: &first,
// C: 			LastRangeEnd:  &last,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

LinearOpt:
	{

// C: 		$$ = ""

// 第十九片：未写 LINEAR（空串镜像，`<ident>` 标签）。
$$ = String::new();
}
|	"LINEAR"
	{

// C: 		$$ = "LINEAR"

// 第十九片：`LINEAR`（非空串镜像，`<ident>` 标签）。
$$ = "LINEAR".to_string();
}

SubPartitionOpt:
	{

// C: 		$$ = nil

// 第十九片：未写 SUBPARTITION BY（nil 镜像）。
$$ = ast::Item::Empty;
}
|	"SUBPARTITION" "BY" SubPartitionMethod SubPartitionNumOpt
	{

// C: 		method := $3.(*ast.PartitionMethod)
// C: 		method.Num = $4.(uint64)
// C: 		$$ = method

// 第十九片：`SUBPARTITION BY …`（复合分区）不进本片 AST——显式拒绝。
yyerror(&@1, "unsupported: SUBPARTITION BY");
YYERROR();
}

SubPartitionNumOpt:
	{

// C: 		$$ = uint64(0)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SUBPARTITIONS" LengthNum
	{

// C: 		res := $2.(uint64)
// C: 		if res == 0 {
// C: 			yylex.AppendError(ast.ErrNoParts.GenWithStackByArgs("subpartitions"))
// C: 			return 1
// C: 		}
// C: 		$$ = res

// 第十九片：`SUBPARTITIONS n`（复合分区的子分区数）——显式拒绝
// （`SUBPARTITION BY` 已在 `SubPartitionOpt` 拒绝，本臂为防御线）。
yyerror(&@1, "unsupported: SUBPARTITIONS n (composite partitioning)");
YYERROR();
}

PartitionNumOpt:
	{

// C: 		$$ = uint64(0)

// 第十九片：未写 PARTITIONS n（0 镜像）。
$$ = ast::Item::Int(0);
}
|	"PARTITIONS" LengthNum
	{

// C: 		res := $2.(uint64)
// C: 		if res == 0 {
// C: 			yylex.AppendError(ast.ErrNoParts.GenWithStackByArgs("partitions"))
// C: 			return 1
// C: 		}
// C: 		$$ = res

// 第十九片：`PARTITIONS n` 直译（n = 0 按上游 `ErrNoParts` 拒绝）。
let v_pno = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
if v_pno == 0 {
    yyerror(&@2, "unsupported: PARTITIONS = 0");
    YYERROR();
}
$$ = ast::Item::Int(v_pno);
}

PartitionDefinitionListOpt:
	/* empty */ %prec lowerThanCreateTableSelect
	{

// C: 		$$ = nil

// 第十九片：未写分区定义清单（nil 镜像；HASH/KEY 形态）。
$$ = ast::Item::Empty;
}
|	'(' PartitionDefinitionList ')'
	{

// C: 		$$ = $2.([]*ast.PartitionDefinition)

// 第十九片：`(PARTITION …, …)` 定义清单透传。
let v_pdl_item: ast::Item = $2;
match v_pdl_item {
    ast::Item::PartitionDefinitions(d) => $$ = ast::Item::PartitionDefinitions(d),
    _ => {
        yyerror(&@2, "unsupported: partition definition list");
        YYERROR();
    }
}
}

PartitionDefinitionList:
	PartitionDefinition
	{

// C: 		$$ = []*ast.PartitionDefinition{$1.(*ast.PartitionDefinition)}

// 第十九片：单分区定义收集。
let v_pd = match yyframe[(1) - 1].take_partition_definition() {
    Some(d) => d,
    None => {
        YYERROR();
        ast::PartitionDefinition::default()
    }
};
$$ = ast::Item::PartitionDefinitions(vec![v_pd]);
}
|	PartitionDefinitionList ',' PartitionDefinition
	{

// C: 		$$ = append($1.([]*ast.PartitionDefinition), $3.(*ast.PartitionDefinition))

// 第十九片：追加分区定义。
let mut v_pdl = match yyframe[(1) - 1].take_partition_definitions() {
    Some(d) => d,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_pd = match yyframe[(3) - 1].take_partition_definition() {
    Some(d) => d,
    None => {
        YYERROR();
        ast::PartitionDefinition::default()
    }
};
v_pdl.push(v_pd);
$$ = ast::Item::PartitionDefinitions(v_pdl);
}

PartitionDefinition:
	"PARTITION" Identifier PartDefValuesOpt PartDefOptionList SubPartDefinitionListOpt
	{

// C: 		$$ = &ast.PartitionDefinition{
// C: 			Name:    model.NewCIStr($2),
// C: 			Clause:  $3.(ast.PartitionDefinitionClause),
// C: 			Options: $4.([]*ast.TableOption),
// C: 			Sub:     $5.([]*ast.SubPartitionDefinition),
// C: 		}

// 第十九片：`PARTITION name [VALUES …] [options…]` 直译（`Name` 保留
// 输入拼写；`Clause` 为 None/LessThan/In 子集；子分区不可达——见
// `SubPartDefinitionListOpt`）。
let v_pdf_name: String = $2;
let v_pdf_vals_item: ast::Item = $3;
let v_pdf_clause = match v_pdf_vals_item {
    ast::Item::Empty => ast::PartitionDefinitionClause::None,
    ast::Item::PartitionLessThan(e) => ast::PartitionDefinitionClause::LessThan { exprs: e },
    ast::Item::PartitionIn(v) => ast::PartitionDefinitionClause::In { values: v },
    _ => {
        yyerror(&@3, "unsupported: partition values clause");
        YYERROR();
        ast::PartitionDefinitionClause::None
    }
};
let v_pdf_opts = match yyframe[(4) - 1].take_table_options() {
    Some(o) => o,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_pdf_sub_item: ast::Item = $5;
match v_pdf_sub_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@5, "unsupported: subpartition definitions");
        YYERROR();
    }
}
$$ = ast::Item::PartitionDefinition(ast::PartitionDefinition {
    name: v_pdf_name,
    clause: v_pdf_clause,
    options: v_pdf_opts,
    offset: @1.first,
});
}

SubPartDefinitionListOpt:
	/*empty*/
	{

// C: 		$$ = make([]*ast.SubPartitionDefinition, 0)

// 第十九片：未写子分区定义（空清单镜像）。
$$ = ast::Item::Empty;
}
|	'(' SubPartDefinitionList ')'
	{

// C: 		$$ = $2

// 第十九片：`(SUBPARTITION …, …)` 子分区定义——显式拒绝（复合分区）。
yyerror(&@1, "unsupported: subpartition definitions");
YYERROR();
}

SubPartDefinitionList:
	SubPartDefinition
	{

// C: 		$$ = []*ast.SubPartitionDefinition{$1.(*ast.SubPartitionDefinition)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SubPartDefinitionList ',' SubPartDefinition
	{

// C: 		list := $1.([]*ast.SubPartitionDefinition)
// C: 		$$ = append(list, $3.(*ast.SubPartitionDefinition))

// 第十九片：不进本片 AST——显式拒绝（不静默丢语义）。
yyerror(&@1, "unsupported: subpartition definitions");
YYERROR();
}

SubPartDefinition:
	"SUBPARTITION" Identifier PartDefOptionList
	{

// C: 		$$ = &ast.SubPartitionDefinition{
// C: 			Name:    model.NewCIStr($2),
// C: 			Options: $3.([]*ast.TableOption),
// C: 		}

// 第十九片：`SUBPARTITION name …` 子分区定义——显式拒绝（复合分区）。
yyerror(&@1, "unsupported: subpartition definition");
YYERROR();
}

PartDefOptionList:
	/*empty*/
	{

// C: 		$$ = make([]*ast.TableOption, 0)

// 第十九片：无分区定义选项（空清单镜像）。
$$ = ast::Item::TableOptions(Vec::new());
}
|	PartDefOptionList PartDefOption
	{

// C: 		list := $1.([]*ast.TableOption)
// C: 		$$ = append(list, $2.(*ast.TableOption))

// 第十九片：追加分区定义选项（`TableOption` 复用表选项家族）。
let mut v_pdol = match yyframe[(1) - 1].take_table_options() {
    Some(o) => o,
    None => {
        YYERROR();
        Vec::new()
    }
};
let v_pdo_item: ast::Item = $2;
match v_pdo_item {
    ast::Item::TableOption(o) => v_pdol.push(o),
    _ => {
        yyerror(&@2, "unsupported: partition definition option");
        YYERROR();
    }
}
$$ = ast::Item::TableOptions(v_pdol);
}

PartDefOption:
	"COMMENT" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionComment, StrValue: $3}

// 第十九片：`COMMENT = '…'`（表/分区定义注释）直译（canonical 按
// `TableOption.Restore` 输出 `COMMENT = '…'`）。
let v_pcmt: String = $3;
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::Comment,
    str_value: v_pcmt,
    uint_value: 0,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"ENGINE" EqOpt StringName
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionEngine, StrValue: $3}

let v_engine: String = $3;
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::Engine,
    str_value: v_engine,
    uint_value: 0,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"STORAGE" "ENGINE" EqOpt StringName
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionEngine, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INSERT_METHOD" EqOpt StringName
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionInsertMethod, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DATA" "DIRECTORY" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionDataDirectory, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INDEX" "DIRECTORY" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionIndexDirectory, StrValue: $4}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAX_ROWS" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionMaxRows, UintValue: $3.(uint64)}

// 第十九片：`MAX_ROWS = n` 直译（表选项与分区定义共用 `PartDefOption`）。
let v_pmr_item: ast::Item = $3;
let v_pmr = match v_pmr_item {
    ast::Item::Int(n) => n,
    _ => {
        yyerror(&@3, "unsupported: MAX_ROWS value");
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::MaxRows,
    str_value: String::new(),
    uint_value: v_pmr as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"MIN_ROWS" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionMinRows, UintValue: $3.(uint64)}

// 第十九片：`MIN_ROWS = n` 直译。
let v_pnr_item: ast::Item = $3;
let v_pnr = match v_pnr_item {
    ast::Item::Int(n) => n,
    _ => {
        yyerror(&@3, "unsupported: MIN_ROWS value");
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::MinRows,
    str_value: String::new(),
    uint_value: v_pnr as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"TABLESPACE" EqOpt Identifier
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionTablespace, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NODEGROUP" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionNodegroup, UintValue: $3.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PlacementPolicyOption
	{

// C: 		placementOptions := $1.(*ast.PlacementOption)
// C: 		$$ = &ast.TableOption{
// C: 			// offset trick, enums are identical but of different type
// C: 			Tp:        ast.TableOptionType(placementOptions.Tp),
// C: 			StrValue:  placementOptions.StrValue,
// C: 			UintValue: placementOptions.UintValue,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PartDefValuesOpt:
	{

// C: 		$$ = &ast.PartitionDefinitionClauseNone{}

// 第十九片：无 VALUES 子句（`PartitionDefinitionClauseNone` 镜像——
// HASH/KEY 定义形态）。
$$ = ast::Item::Empty;
}
|	"VALUES" "LESS" "THAN" "MAXVALUE"
	{

// C: 		$$ = &ast.PartitionDefinitionClauseLessThan{
// C: 			Exprs: []ast.ExprNode{&ast.MaxValueExpr{}},
// C: 		}

// 第十九片：`VALUES LESS THAN MAXVALUE`（无括号整分区上限形态）直译
// （`Exprs: [MaxValueExpr]` 镜像）。
$$ = ast::Item::PartitionLessThan(vec![ast::Expr::MaxValue]);
}
|	"VALUES" "LESS" "THAN" '(' MaxValueOrExpressionList ')'
	{

// C: 		$$ = &ast.PartitionDefinitionClauseLessThan{
// C: 			Exprs: $5.([]ast.ExprNode),
// C: 		}

// 第十九片：`VALUES LESS THAN (expr, …)` 直译（MAXVALUE 元素为
// `Expr::MaxValue`）。
let v_plt = match yyframe[(5) - 1].take_expr_list() {
    Some(e) => e,
    None => {
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::PartitionLessThan(v_plt);
}
|	"DEFAULT"
	{

// C: 		$$ = &ast.PartitionDefinitionClauseIn{
// C: 			Values: [][]ast.ExprNode{{&ast.DefaultExpr{}}},
// C: 		}

// 第十九片：裸 `DEFAULT` VALUES 子句（MariaDB 风格；上游映射为
// `In{[DefaultExpr]}`）——显式拒绝（MySQL 无该拼写）。
yyerror(&@1, "unsupported: DEFAULT partition values");
YYERROR();
}
|	"VALUES" "IN" '(' DefaultOrExpressionList ')'
	{

// C: 		exprs := $4.([]ast.ExprNode)
// C: 		values := make([][]ast.ExprNode, 0, len(exprs))
// C: 		for _, expr := range exprs {
// C: 			if row, ok := expr.(*ast.RowExpr); ok {
// C: 				values = append(values, row.Values)
// C: 			} else {
// C: 				values = append(values, []ast.ExprNode{expr})
// C: 			}
// C: 		}
// C: 		$$ = &ast.PartitionDefinitionClauseIn{Values: values}

// 第十九片：`VALUES IN (v, (a, b))` 直译（RowExpr 按上游动作解包为值组）。
let v_pin_exprs = match yyframe[(4) - 1].take_expr_list() {
    Some(e) => e,
    None => {
        YYERROR();
        Vec::new()
    }
};
let mut v_pin_values: Vec<Vec<ast::Expr>> = Vec::with_capacity(v_pin_exprs.len());
for v_pin_e in v_pin_exprs {
    match v_pin_e {
        // `row` 是 token 常量（§1.3 陷阱），绑定用 `v_row_e`。
        ast::Expr::RowExpr(v_row_e) => v_pin_values.push(v_row_e.values),
        other => v_pin_values.push(vec![other]),
    }
}
$$ = ast::Item::PartitionIn(v_pin_values);
}
|	"HISTORY"
	{

// C: 		$$ = &ast.PartitionDefinitionClauseHistory{Current: false}

// 第十九片：`HISTORY` VALUES 子句（TiDB SYSTEM_TIME 版本化分区）——显式拒绝。
yyerror(&@1, "unsupported: HISTORY partition values");
YYERROR();
}
|	"CURRENT"
	{

// C: 		$$ = &ast.PartitionDefinitionClauseHistory{Current: true}

// 第十九片：`CURRENT` VALUES 子句（TiDB SYSTEM_TIME 版本化分区）——显式拒绝。
yyerror(&@1, "unsupported: CURRENT partition values");
YYERROR();
}

DuplicateOpt:
	{

// C: 		$$ = ast.OnDuplicateKeyHandlingError

// 片 40：空选项（`Error`）；`CREATE TABLE … SELECT` 的拒绝逻辑留在
// CreateTableStmt 动作（非 Empty 即拒绝）。
$$ = ast::Item::Empty;
}
|	"IGNORE"
	{

// C: 		$$ = ast.OnDuplicateKeyHandlingIgnore

// 片 40：直译 `OnDuplicateKeyHandlingIgnore`（LOAD DATA 消费；
// CREATE TABLE … SELECT 动作仍拒绝非 Empty）。
$$ = ast::Item::OnDuplicate(ast::OnDuplicateKeyHandlingType::Ignore);
}
|	"REPLACE"
	{

// C: 		$$ = ast.OnDuplicateKeyHandlingReplace

// 片 40：直译 `OnDuplicateKeyHandlingReplace`。
$$ = ast::Item::OnDuplicate(ast::OnDuplicateKeyHandlingType::Replace);
}

AsOpt:
	{}
|	"AS"
	{}

CreateTableSelectOpt:
	/* empty */
	{

// C: 		$$ = &ast.CreateTableStmt{}

$$ = ast::Item::Empty;
}
|	SetOprStmt
	{

// C: 		$$ = &ast.CreateTableStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
match ast::Item::result_set_from_statement(v_stmt) {
    Some(it) => $$ = it,
    None => {
        yyerror(&@1, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
    }
}
}
|	SelectStmt
	{

// C: 		$$ = &ast.CreateTableStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
match ast::Item::result_set_from_statement(v_stmt) {
    Some(it) => $$ = it,
    None => {
        yyerror(&@1, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
    }
}
}
|	SelectStmtWithClause
	{

// C: 		$$ = &ast.CreateTableStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
match ast::Item::result_set_from_statement(v_stmt) {
    Some(it) => $$ = it,
    None => {
        yyerror(&@1, "unsupported: CREATE TABLE ... SELECT (WITH)");
        YYERROR();
    }
}
}
|	SubSelect
	{

// C: 		var sel ast.ResultSetNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = &ast.CreateTableStmt{Select: sel}

let v_sub_expr: ast::Expr = $1;
match ast::Item::result_set_from_subselect(v_sub_expr) {
    Some(it) => $$ = it,
    None => {
        yyerror(&@1, "unsupported: CREATE TABLE ... SELECT");
        YYERROR();
    }
}
}

CreateViewSelectOpt:
	SetOprStmt
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_stmt: ast::Statement = $1;
(yyval).statement = v_stmt;
}
|	SelectStmt
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_stmt: ast::Statement = $1;
(yyval).statement = v_stmt;
}
|	SelectStmtWithClause
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_stmt: ast::Statement = $1;
(yyval).statement = v_stmt;
}
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_sub_expr: ast::Expr = $1;
let v_sub = match v_sub_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@1, "unsupported: CREATE VIEW ... SELECT");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::default())),
            offset: @1.first,
        }
    }
};
let mut v_query = v_sub.query;
(yyval).statement = match v_query.as_mut() {
    ast::ResultSetNode::Select(v_sel) => {
        v_sel.is_in_braces = true;
        ast::Statement::Select(v_sel.clone())
    }
    ast::ResultSetNode::SetOpr(v_set) => {
        v_set.is_in_braces = true;
        ast::Statement::SetOpr(v_set.clone())
    }
    _ => {
        yyerror(&@1, "unsupported: CREATE VIEW ... SELECT");
        YYERROR();
        ast::Statement::Unsupported
    }
};
}

LikeTableWithOrWithoutParen:
	"LIKE" TableName
	{

// C: 		$$ = $2

// DDL 剩余片：`LIKE tbl` 直传（`*ast.TableName`）。
let v_lk_tbl = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: LIKE source table");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::TableName(v_lk_tbl);
}
|	'(' "LIKE" TableName ')'
	{

// C: 		$$ = $3

// DDL 剩余片：`LIKE (tbl)` 直传（括号不进 AST，与上游同构；canonical
// 输出无括号形态）。
let v_lkp_tbl = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: LIKE source table");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::TableName(v_lkp_tbl);
}

/*******************************************************************
 *
 *  Create View Statement
 *
 *  Example:
 *      CREATE VIEW OR REPLACE ALGORITHM = MERGE DEFINER="root@localhost" SQL SECURITY = definer view_name (col1,col2)
 *          as select Col1,Col2 from table WITH LOCAL CHECK OPTION
 *******************************************************************/
CreateViewStmt:
	"CREATE" OrReplace ViewAlgorithm ViewDefiner ViewSQLSecurity "VIEW" ViewName ViewFieldList "AS" CreateViewSelectOpt ViewCheckOption
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt-1])
// C: 		endOffset := parser.yylval.offset
// C: 		selStmt := $10.(ast.StmtNode)
// C: 		x := &ast.CreateViewStmt{
// C: 			OrReplace: $2.(bool),
// C: 			ViewName:  $7.(*ast.TableName),
// C: 			Select:    selStmt,
// C: 			Algorithm: $3.(model.ViewAlgorithm),
// C: 			Definer:   $4.(*auth.UserIdentity),
// C: 			Security:  $5.(model.ViewSecurity),
// C: 		}
// C: 		if $8 != nil {
// C: 			x.Cols = $8.([]model.CIStr)
// C: 		}
// C: 		if $11 != nil {
// C: 			x.CheckOption = $11.(model.ViewCheckOption)
// C: 			endOffset = parser.startOffset(&yyS[yypt])
// C: 		} else {
// C: 			x.CheckOption = model.CheckOptionCascaded
// C: 		}
// C: 		selStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:endOffset]))
// C: 		$$ = x

// DDL 类型片：`CREATE [OR REPLACE] VIEW name [(cols)] AS <select>`。
// `SourceText`（上游 SetText）不填充：yyparse 不持有源文本（同 SelectField.Text
// 的偏差，见 docs）。ALGORITHM/DEFINER/SQL SECURITY 的非空臂在各自规则里拒绝。
let v_or_replace = match yyframe[(2) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@2, "unsupported: OR REPLACE");
        YYERROR();
        false
    }
};
let v_alg_item: ast::Item = $3;
let v_algorithm = match v_alg_item {
    ast::Item::ViewAlgorithm(a) => a,
    _ => {
        yyerror(&@3, "unsupported: VIEW algorithm");
        YYERROR();
        ast::ViewAlgorithm::Undefined
    }
};
let v_def_item: ast::Item = $4;
match v_def_item {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@4, "unsupported: VIEW definer");
        YYERROR();
    }
}
let v_sec_item: ast::Item = $5;
let v_security = match v_sec_item {
    ast::Item::ViewSecurity(s) => s,
    _ => {
        yyerror(&@5, "unsupported: VIEW SQL SECURITY");
        YYERROR();
        ast::ViewSecurity::Definer
    }
};
let v_view_name = match yyframe[(7) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@7, "unsupported: VIEW name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_cols_item: ast::Item = $8;
let v_cols = match v_cols_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::Strings(v) => v,
    _ => {
        yyerror(&@8, "unsupported: VIEW column list");
        YYERROR();
        Vec::new()
    }
};
let v_sel_stmt: ast::Statement = $10;
let v_select = match ast::Item::result_set_from_statement(v_sel_stmt) {
    Some(ast::Item::ResultSetNode(q)) => q,
    _ => {
        yyerror(&@10, "unsupported: CREATE VIEW ... SELECT");
        YYERROR();
        Box::new(ast::ResultSetNode::Select(Box::default()))
    }
};
let v_check_item: ast::Item = $11;
let v_check_option = match v_check_item {
    ast::Item::Empty => None,
    ast::Item::ViewCheckOption(c) => Some(c),
    _ => {
        yyerror(&@11, "unsupported: VIEW CHECK OPTION");
        YYERROR();
        None
    }
};
(yyval).statement = ast::Statement::CreateView(Box::new(ast::CreateViewStmt {
    or_replace: v_or_replace,
    view_name: v_view_name,
    cols: v_cols,
    select: v_select,
    algorithm: v_algorithm,
    definer: None,
    security: v_security,
    check_option: v_check_option,
    offset: @1.first,
}));
}

OrReplace:
	/* EMPTY */
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"OR" "REPLACE"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

ViewAlgorithm:
	/* EMPTY */
	{

// C: 		$$ = model.AlgorithmUndefined

$$ = ast::Item::ViewAlgorithm(ast::ViewAlgorithm::Undefined);
}
|	"ALGORITHM" "=" "UNDEFINED"
	{

// C: 		$$ = model.AlgorithmUndefined

// DDL 剩余片：`ALGORITHM = UNDEFINED` 直译（缺省同值；canonical 不输出）。
$$ = ast::Item::ViewAlgorithm(ast::ViewAlgorithm::Undefined);
}
|	"ALGORITHM" "=" "MERGE"
	{

// C: 		$$ = model.AlgorithmMerge

// DDL 剩余片：`ALGORITHM = MERGE` 直译（`CreateViewStmt.Algorithm` 字段
// 已可表达）。
$$ = ast::Item::ViewAlgorithm(ast::ViewAlgorithm::Merge);
}
|	"ALGORITHM" "=" "TEMPTABLE"
	{

// C: 		$$ = model.AlgorithmTemptable

// DDL 剩余片：`ALGORITHM = TEMPTABLE` 直译。
$$ = ast::Item::ViewAlgorithm(ast::ViewAlgorithm::Temptable);
}

ViewDefiner:
	/* EMPTY */
	{

// C: 		$$ = &auth.UserIdentity{CurrentUser: true}

$$ = ast::Item::Empty;
}
|	"DEFINER" "=" Username
	{

// C: 		$$ = $3

// DDL 类型片：显式 DEFINER 未译——显式拒绝。
yyerror(&@1, "unsupported: VIEW DEFINER");
YYERROR();
}

ViewSQLSecurity:
	/* EMPTY */
	{

// C: 		$$ = model.SecurityDefiner

$$ = ast::Item::ViewSecurity(ast::ViewSecurity::Definer);
}
|	"SQL" "SECURITY" "DEFINER"
	{

// C: 		$$ = model.SecurityDefiner

// DDL 剩余片：`SQL SECURITY DEFINER` 直译（缺省同值；canonical 不输出）。
$$ = ast::Item::ViewSecurity(ast::ViewSecurity::Definer);
}
|	"SQL" "SECURITY" "INVOKER"
	{

// C: 		$$ = model.SecurityInvoker

// DDL 剩余片：`SQL SECURITY INVOKER` 直译（`CreateViewStmt.Security`
// 字段已可表达）。
$$ = ast::Item::ViewSecurity(ast::ViewSecurity::Invoker);
}

ViewName:
	TableName

ViewFieldList:
	/* Empty */
	{

// C: 		$$ = nil

$$ = ast::Item::Strings(Vec::new());
}
|	'(' ColumnList ')'
	{

// C: 		$$ = $2.([]model.CIStr)

let v_cols_item: ast::Item = $2;
match v_cols_item {
    ast::Item::Strings(v) => $$ = ast::Item::Strings(v),
    _ => {
        yyerror(&@2, "unsupported: VIEW column list");
        YYERROR();
    }
}
}

ColumnList:
	Identifier
	{

// C: 		$$ = []model.CIStr{model.NewCIStr($1)}

let v_name: String = $1;
$$ = ast::Item::Strings(vec![v_name]);
}
|	ColumnList ',' Identifier
	{

// C: 		$$ = append($1.([]model.CIStr), model.NewCIStr($3))

let mut v_cols = match yyframe[(1) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_name: String = $3;
v_cols.push(v_name);
$$ = ast::Item::Strings(v_cols);
}

ViewCheckOption:
	/* EMPTY */
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"WITH" "CASCADED" "CHECK" "OPTION"
	{

// C: 		$$ = model.CheckOptionCascaded

$$ = ast::Item::ViewCheckOption(ast::ViewCheckOption::Cascaded);
}
|	"WITH" "LOCAL" "CHECK" "OPTION"
	{

// C: 		$$ = model.CheckOptionLocal

$$ = ast::Item::ViewCheckOption(ast::ViewCheckOption::Local);
}

/******************************************************************
 * Do statement
 * See https://dev.mysql.com/doc/refman/5.7/en/do.html
 ******************************************************************/
DoStmt:
	"DO" ExpressionList
	{

// C: 		$$ = &ast.DoStmt{
// C: 			Exprs: $2.([]ast.ExprNode),
// C: 		}

let v_exprs = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::ExprList(e) => e,
    _ => { yyerror(&@2, "unsupported: DO expression list"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::Do(Box::new(ast::DoStmt {
    exprs: v_exprs,
    offset: @1.first,
}));
}

/*******************************************************************
 *
 *  Delete Statement
 *
 *******************************************************************/
DeleteWithoutUsingStmt:
	"DELETE" TableOptimizerHintsOpt PriorityOpt QuickOptional IgnoreOptional "FROM" TableName PartitionNameListOpt TableAsNameOpt IndexHintListOpt WhereClauseOptional OrderByOptional LimitClause
	{

// C: 		// Single Table
// C: 		tn := $7.(*ast.TableName)
// C: 		tn.IndexHints = $10.([]*ast.IndexHint)
// C: 		tn.PartitionNames = $8.([]model.CIStr)
// C: 		join := &ast.Join{Left: &ast.TableSource{Source: tn, AsName: $9.(model.CIStr)}, Right: nil}
// C: 		x := &ast.DeleteStmt{
// C: 			TableRefs: &ast.TableRefsClause{TableRefs: join},
// C: 			Priority:  $3.(mysql.PriorityEnum),
// C: 			Quick:     $4.(bool),
// C: 			IgnoreErr: $5.(bool),
// C: 		}
// C: 		if $2 != nil {
// C: 			x.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		if $11 != nil {
// C: 			x.Where = $11.(ast.ExprNode)
// C: 		}
// C: 		if $12 != nil {
// C: 			x.Order = $12.(*ast.OrderByClause)
// C: 		}
// C: 		if $13 != nil {
// C: 			x.Limit = $13.(*ast.Limit)
// C: 		}

// C: 		$$ = x

// DML 扩展片：单表 `DELETE FROM tbl [WHERE …] [ORDER BY …] [LIMIT n]`。
// hint/index hint 的非空形态已在各自规则里显式拒绝，这里再做防御性校验。
// DML/查询杂项片起 `LOW_PRIORITY`/`QUICK`/`IGNORE` 直译
// （`DeleteStmt.priority`/`quick`/`ignore_err`），不再拒绝。DDL 剩余片起
// `$8` PARTITION 直译（上游 `tn.PartitionNames = $8`，写在
// `TableName.partition_names` 上）。
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: DELETE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority | ast::Priority::DelayedPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 DELETE 只接受 LOW_PRIORITY
    // （HIGH_PRIORITY/DELAYED 为 1064）。
    yyerror(&@3, "syntax error: DELETE only supports LOW_PRIORITY (not HIGH_PRIORITY/DELAYED)");
    YYERROR();
}
let v_quick: ast::Item = $4;
let v_quick = match v_quick {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@4, "unsupported: QUICK modifier");
        YYERROR();
        false
    }
};
let v_ignore: ast::Item = $5;
let v_ignore = match v_ignore {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@5, "unsupported: DELETE IGNORE");
        YYERROR();
        false
    }
};
let v_partitions: ast::Item = $8;
let v_partitions = match v_partitions {
    ast::Item::Empty => Vec::new(),
    ast::Item::Strings(p) => p,
    _ => {
        yyerror(&@8, "unsupported: PARTITION selection");
        YYERROR();
        Vec::new()
    }
};
let v_index_hints: ast::Item = $10;
let v_del_index_hints = match v_index_hints {
    ast::Item::Empty => Vec::new(),
    ast::Item::IndexHints(h) => h,
    _ => {
        yyerror(&@10, "unsupported: index hint");
        YYERROR();
        Vec::new()
    }
};
let v_order_item: ast::Item = $12;
let v_order = match v_order_item {
    ast::Item::Empty => None,
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&@12, "unsupported: ORDER BY in DELETE");
        YYERROR();
        None
    }
};
let v_limit_item: ast::Item = $13;
let v_limit = match v_limit_item {
    ast::Item::Empty => None,
    ast::Item::Limit(l) => Some(l),
    _ => {
        yyerror(&@13, "unsupported: LIMIT clause in DELETE");
        YYERROR();
        None
    }
};
let mut v_tn = match yyframe[(7) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@7, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
v_tn.partition_names = v_partitions;
v_tn.index_hints = v_del_index_hints;
let v_alias_item: ast::Item = $9;
let (v_as_name, v_del_as_cols) = match v_alias_item {
    ast::Item::TableAlias(a) => (a.name, a.col_names),
    ast::Item::Str(s) => (s, Vec::new()),
    ast::Item::Empty => (String::new(), Vec::new()),
    _ => {
        yyerror(&@9, "unsupported: table alias");
        YYERROR();
        (String::new(), Vec::new())
    }
};
let v_where_item: ast::Item = $11;
let v_where = match v_where_item {
    ast::Item::Empty => None,
    ast::Item::Expr(e) => Some(e),
    _ => {
        yyerror(&@11, "unsupported: WHERE clause");
        YYERROR();
        None
    }
};
let v_join = ast::Join {
    left: Some(Box::new(ast::ResultSetNode::TableSource(ast::TableSource {
        source: Box::new(ast::ResultSetNode::TableName(v_tn)),
        as_name: v_as_name,
        offset: yyflocs[(7) - 1].first,
        as_col_names: v_del_as_cols,
        lateral: false,
    }))),
    right: None,
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: Vec::new(),
    natural_join: false,
    straight_join: false,
    offset: yyflocs[(7) - 1].first,
    explicit_parens: false,
};
(yyval).statement = ast::Statement::Delete(Box::new(ast::DeleteStmt {
    table_refs: ast::TableRefsClause { table_refs: Box::new(v_join) },
    tables: None,
    where_clause: v_where,
    order: v_order,
    limit: v_limit,
    with: None,
    priority: v_priority,
    is_multi_table: false,
    before_from: false,
    quick: v_quick,
    ignore_err: v_ignore,
    offset: yyflocs[(1) - 1].first,
}));
}
|	"DELETE" TableOptimizerHintsOpt PriorityOpt QuickOptional IgnoreOptional TableAliasRefList "FROM" TableRefs WhereClauseOptional
	{

// C: 		// Multiple Table
// C: 		x := &ast.DeleteStmt{
// C: 			Priority:     $3.(mysql.PriorityEnum),
// C: 			Quick:        $4.(bool),
// C: 			IgnoreErr:    $5.(bool),
// C: 			IsMultiTable: true,
// C: 			BeforeFrom:   true,
// C: 			Tables:       &ast.DeleteTableList{Tables: $6.([]*ast.TableName)},
// C: 			TableRefs:    &ast.TableRefsClause{TableRefs: $8.(*ast.Join)},
// C: 		}
// C: 		if $2 != nil {
// C: 			x.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		if $9 != nil {
// C: 			x.Where = $9.(ast.ExprNode)
// C: 		}
// C: 		$$ = x

// DML/查询杂项片：多表 DELETE（`DELETE t1, t2 FROM …` 形态）直译。
// `Tables`/`IsMultiTable`/`BeforeFrom=true` 与 modifiers 全部入 AST；
// table optimizer hint 仍显式拒绝（不静默丢 hint）；该产生式无 ORDER/LIMIT。
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: DELETE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority | ast::Priority::DelayedPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 DELETE 只接受 LOW_PRIORITY
    // （HIGH_PRIORITY/DELAYED 为 1064）。
    yyerror(&@3, "syntax error: DELETE only supports LOW_PRIORITY (not HIGH_PRIORITY/DELAYED)");
    YYERROR();
}
let v_quick: ast::Item = $4;
let v_quick = match v_quick {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@4, "unsupported: QUICK modifier");
        YYERROR();
        false
    }
};
let v_ignore: ast::Item = $5;
let v_ignore = match v_ignore {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@5, "unsupported: DELETE IGNORE");
        YYERROR();
        false
    }
};
let v_tables = match yyframe[(6) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@6, "unsupported: DELETE table list");
        YYERROR();
        Vec::new()
    }
};
let v_join = match yyframe[(8) - 1].take_join() {
    Some(j) => j,
    None => {
        yyerror(&@8, "unsupported: table references");
        YYERROR();
        ast::Join::default()
    }
};
let v_where_item: ast::Item = $9;
let v_where = match v_where_item {
    ast::Item::Empty => None,
    ast::Item::Expr(e) => Some(e),
    _ => {
        yyerror(&@9, "unsupported: WHERE clause");
        YYERROR();
        None
    }
};
(yyval).statement = ast::Statement::Delete(Box::new(ast::DeleteStmt {
    table_refs: ast::TableRefsClause { table_refs: Box::new(v_join) },
    tables: Some(ast::DeleteTableList { tables: v_tables }),
    where_clause: v_where,
    order: None,
    limit: None,
    with: None,
    priority: v_priority,
    is_multi_table: true,
    before_from: true,
    quick: v_quick,
    ignore_err: v_ignore,
    offset: yyflocs[(1) - 1].first,
}));
}

DeleteWithUsingStmt:
	"DELETE" TableOptimizerHintsOpt PriorityOpt QuickOptional IgnoreOptional "FROM" TableAliasRefList "USING" TableRefs WhereClauseOptional
	{

// C: 		// Multiple Table
// C: 		x := &ast.DeleteStmt{
// C: 			Priority:     $3.(mysql.PriorityEnum),
// C: 			Quick:        $4.(bool),
// C: 			IgnoreErr:    $5.(bool),
// C: 			IsMultiTable: true,
// C: 			Tables:       &ast.DeleteTableList{Tables: $7.([]*ast.TableName)},
// C: 			TableRefs:    &ast.TableRefsClause{TableRefs: $9.(*ast.Join)},
// C: 		}
// C: 		if $2 != nil {
// C: 			x.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		if $10 != nil {
// C: 			x.Where = $10.(ast.ExprNode)
// C: 		}
// C: 		$$ = x

// DML/查询杂项片：多表 DELETE（`DELETE FROM t1 USING …` 形态）直译。
// `BeforeFrom=false`（`FROM` 在表清单之前）；modifiers 与 `Tables` 同前。
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: DELETE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority | ast::Priority::DelayedPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 DELETE 只接受 LOW_PRIORITY
    // （HIGH_PRIORITY/DELAYED 为 1064）。
    yyerror(&@3, "syntax error: DELETE only supports LOW_PRIORITY (not HIGH_PRIORITY/DELAYED)");
    YYERROR();
}
let v_quick: ast::Item = $4;
let v_quick = match v_quick {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@4, "unsupported: QUICK modifier");
        YYERROR();
        false
    }
};
let v_ignore: ast::Item = $5;
let v_ignore = match v_ignore {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@5, "unsupported: DELETE IGNORE");
        YYERROR();
        false
    }
};
let v_tables = match yyframe[(7) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@7, "unsupported: DELETE table list");
        YYERROR();
        Vec::new()
    }
};
let v_join = match yyframe[(9) - 1].take_join() {
    Some(j) => j,
    None => {
        yyerror(&@9, "unsupported: table references");
        YYERROR();
        ast::Join::default()
    }
};
let v_where_item: ast::Item = $10;
let v_where = match v_where_item {
    ast::Item::Empty => None,
    ast::Item::Expr(e) => Some(e),
    _ => {
        yyerror(&@10, "unsupported: WHERE clause");
        YYERROR();
        None
    }
};
(yyval).statement = ast::Statement::Delete(Box::new(ast::DeleteStmt {
    table_refs: ast::TableRefsClause { table_refs: Box::new(v_join) },
    tables: Some(ast::DeleteTableList { tables: v_tables }),
    where_clause: v_where,
    order: None,
    limit: None,
    with: None,
    priority: v_priority,
    is_multi_table: true,
    before_from: false,
    quick: v_quick,
    ignore_err: v_ignore,
    offset: yyflocs[(1) - 1].first,
}));
}

DeleteFromStmt:
	DeleteWithoutUsingStmt
|	DeleteWithUsingStmt
|	WithClause DeleteWithoutUsingStmt
	{

// C: 		d := $2.(*ast.DeleteStmt)
// C: 		d.With = $1.(*ast.WithClause)
// C: 		$$ = d

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::Delete(mut v_del) => {
        v_del.with = Some(v_with);
        (yyval).statement = ast::Statement::Delete(v_del);
    }
    _ => {
        yyerror(&@2, "unsupported: delete statement");
        YYERROR();
    }
}
}
|	WithClause DeleteWithUsingStmt
	{

// C: 		d := $2.(*ast.DeleteStmt)
// C: 		d.With = $1.(*ast.WithClause)
// C: 		$$ = d

// DML/查询杂项片：`WITH … DELETE FROM t USING …` 与无 WITH 的同形规则
// 共用接线（多表 USING 形态自本片起支持）。
let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::Delete(mut v_del) => {
        v_del.with = Some(v_with);
        (yyval).statement = ast::Statement::Delete(v_del);
    }
    _ => {
        yyerror(&@2, "unsupported: delete statement");
        YYERROR();
    }
}
}

DatabaseSym:
	"DATABASE"

DropDatabaseStmt:
	"DROP" DatabaseSym IfExists DBName
	{

// C: 		$$ = &ast.DropDatabaseStmt{IfExists: $3.(bool), Name: model.NewCIStr($4)}

// 片 41：`DROP DATABASE|SCHEMA [IF EXISTS] name` 直译。
let v_ddb_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
let v_ddb_name: String = $4;
(yyval).statement = ast::Statement::DropDatabase(Box::new(ast::DropDatabaseStmt {
    if_exists: v_ddb_ie,
    name: v_ddb_name,
    offset: @1.first,
}));
}

/******************************************************************
 * Drop Index Statement
 * See https://dev.mysql.com/doc/refman/8.0/en/drop-index.html
 *
 *  DROP INDEX index_name ON tbl_name
 *      [algorithm_option | lock_option] ...
 *
 *  algorithm_option:
 *      ALGORITHM [=] {DEFAULT|INPLACE|COPY}
 *
 *  lock_option:
 *      LOCK [=] {DEFAULT|NONE|SHARED|EXCLUSIVE}
 ******************************************************************/
DropIndexStmt:
	"DROP" "INDEX" IfExists Identifier "ON" TableName IndexLockAndAlgorithmOpt
	{

// C: 		var indexLockAndAlgorithm *ast.IndexLockAndAlgorithm
// C: 		if $7 != nil {
// C: 			indexLockAndAlgorithm = $7.(*ast.IndexLockAndAlgorithm)
// C: 			if indexLockAndAlgorithm.LockTp == ast.LockTypeDefault && indexLockAndAlgorithm.AlgorithmTp == ast.AlgorithmTypeDefault {
// C: 				indexLockAndAlgorithm = nil
// C: 			}
// C: 		}
// C: 		$$ = &ast.DropIndexStmt{IfExists: $3.(bool), IndexName: $4, Table: $6.(*ast.TableName), LockAlg: indexLockAndAlgorithm}

// DDL 剩余片：`DROP INDEX [IF EXISTS] name ON tbl` 直译。
// `IndexLockAndAlgorithm`（`ALGORITHM`/`LOCK` 后缀）仍显式拒绝。
let v_dix_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
if v_dix_ie {
    // 片 37 MySQL 对齐：MySQL 26.10 的 DROP INDEX 不支持 IF EXISTS（1064）。
    yyerror(&@3, "syntax error: IF EXISTS is not supported in DROP INDEX");
    YYERROR();
}
let v_dix_name: String = $4;
let v_dix_tbl = match yyframe[(6) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@6, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_dix_lockalg: ast::Item = $7;
match v_dix_lockalg {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@7, "unsupported: index algorithm/lock option");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::DropIndex(Box::new(ast::DropIndexStmt {
    if_exists: v_dix_ie,
    index_name: v_dix_name,
    table: v_dix_tbl,
    offset: @1.first,
}));
}
|	"DROP" "HYPO" "INDEX" IfExists Identifier "ON" TableName
	{

// C: 		$$ = &ast.DropIndexStmt{IfExists: $4.(bool), IndexName: $5, Table: $7.(*ast.TableName), IsHypo: true}

// DDL 剩余片：`DROP HYPO INDEX`（TiDB 假想索引）未译——显式拒绝
// （`HYPO` 未词法化，该臂为防线）。
yyerror(&@1, "unsupported: DROP HYPO INDEX");
YYERROR();
}

DropTableStmt:
	"DROP" OptTemporary TableOrTables IfExists TableNameList RestrictOrCascadeOpt
	{

// C: 		$$ = &ast.DropTableStmt{IfExists: $4.(bool), Tables: $5.([]*ast.TableName), IsView: false, TemporaryKeyword: $2.(ast.TemporaryKeyword)}

let v_temp: ast::Item = $2;
let v_drop_temp_kw = match v_temp {
    ast::Item::TemporaryKeyword(t) => t,
    ast::Item::Empty => ast::TemporaryKeyword::None,
    _ => {
        yyerror(&@2, "unsupported: TEMPORARY table");
        YYERROR();
        ast::TemporaryKeyword::None
    }
};
let v_ie = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
let v_tables = match yyframe[(5) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name list");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::DropTable(Box::new(ast::DropTableStmt {
    if_exists: v_ie,
    tables: v_tables,
    is_view: false,
    temporary: v_drop_temp_kw,
    offset: @1.first,
}));
}

OptTemporary:
	/* empty */
	{

// C: 		$$ = ast.TemporaryNone

$$ = ast::Item::TemporaryKeyword(ast::TemporaryKeyword::None);
}
|	"TEMPORARY"
	{

// C: 		$$ = ast.TemporaryLocal

// 片 41：`TEMPORARY TABLE` 直译（`TemporaryKeyword::Local`）。
$$ = ast::Item::TemporaryKeyword(ast::TemporaryKeyword::Local);
}
|	"GLOBAL" "TEMPORARY"
	{

// C: 		$$ = ast.TemporaryGlobal

// DDL 片：GLOBAL TEMPORARY 表未译——显式拒绝。
yyerror(&@1, "unsupported: GLOBAL TEMPORARY table");
YYERROR();
}

DropViewStmt:
	"DROP" "VIEW" TableNameList RestrictOrCascadeOpt
	{

// C: 		$$ = &ast.DropTableStmt{Tables: $3.([]*ast.TableName), IsView: true}

let v_tables = match yyframe[(3) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: table name list");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::DropTable(Box::new(ast::DropTableStmt {
    if_exists: false,
    tables: v_tables,
    is_view: true,
    temporary: ast::TemporaryKeyword::None,
    offset: @1.first,
}));
}
|	"DROP" "VIEW" "IF" "EXISTS" TableNameList RestrictOrCascadeOpt
	{

// C: 		$$ = &ast.DropTableStmt{IfExists: true, Tables: $5.([]*ast.TableName), IsView: true}

let v_tables = match yyframe[(5) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name list");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::DropTable(Box::new(ast::DropTableStmt {
    if_exists: true,
    tables: v_tables,
    is_view: true,
    temporary: ast::TemporaryKeyword::None,
    offset: @1.first,
}));
}

DropUserStmt:
	"DROP" "USER" UsernameList
	{

// C: 		$$ = &ast.DropUserStmt{IsDropRole: false, IfExists: false, UserList: $3.([]*auth.UserIdentity)}

let v_du_users = match yyframe[(3) - 1].take_user_identities() {
    Some(u) => u,
    None => {
        yyerror(&@3, "unsupported: DROP USER list");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::DropUser(Box::new(ast::DropUserStmt {
    if_exists: false,
    users: v_du_users,
    offset: @1.first,
}));
}
|	"DROP" "USER" "IF" "EXISTS" UsernameList
	{

// C: 		$$ = &ast.DropUserStmt{IsDropRole: false, IfExists: true, UserList: $5.([]*auth.UserIdentity)}

let v_du_ie_users = match yyframe[(5) - 1].take_user_identities() {
    Some(u) => u,
    None => {
        yyerror(&@5, "unsupported: DROP USER list");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::DropUser(Box::new(ast::DropUserStmt {
    if_exists: true,
    users: v_du_ie_users,
    offset: @1.first,
}));
}

DropRoleStmt:
	"DROP" "ROLE" RolenameList
	{

// C: 		tmp := make([]*auth.UserIdentity, 0, 10)
// C: 		roleList := $3.([]*auth.RoleIdentity)
// C: 		for _, r := range roleList {
// C: 			tmp = append(tmp, &auth.UserIdentity{Username: r.Username, Hostname: r.Hostname})
// C: 		}
// C: 		$$ = &ast.DropUserStmt{IsDropRole: true, IfExists: false, UserList: tmp}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" "ROLE" "IF" "EXISTS" RolenameList
	{

// C: 		tmp := make([]*auth.UserIdentity, 0, 10)
// C: 		roleList := $5.([]*auth.RoleIdentity)
// C: 		for _, r := range roleList {
// C: 			tmp = append(tmp, &auth.UserIdentity{Username: r.Username, Hostname: r.Hostname})
// C: 		}
// C: 		$$ = &ast.DropUserStmt{IsDropRole: true, IfExists: true, UserList: tmp}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropStatsStmt:
	"DROP" "STATS" TableNameList
	{

// C: 		$$ = &ast.DropStatsStmt{Tables: $3.([]*ast.TableName)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" "STATS" TableName "PARTITION" PartitionNameList
	{

// C: 		yylex.AppendError(ErrWarnDeprecatedSyntaxNoReplacement.FastGenByArgs("'DROP STATS ... PARTITION ...'", ""))
// C: 		parser.lastErrorAsWarn()
// C: 		$$ = &ast.DropStatsStmt{
// C: 			Tables:         []*ast.TableName{$3.(*ast.TableName)},
// C: 			PartitionNames: $5.([]model.CIStr),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" "STATS" TableName "GLOBAL"
	{

// C: 		yylex.AppendError(ErrWarnDeprecatedSyntax.FastGenByArgs("DROP STATS ... GLOBAL", "DROP STATS ..."))
// C: 		parser.lastErrorAsWarn()
// C: 		$$ = &ast.DropStatsStmt{
// C: 			Tables:        []*ast.TableName{$3.(*ast.TableName)},
// C: 			IsGlobalStats: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RestrictOrCascadeOpt:
	{}
|	"RESTRICT"
|	"CASCADE"

TableOrTables:
	"TABLE"
|	"TABLES"

EqOpt:
	{}
|	eq

EmptyStmt:
	/* EMPTY */
	{


// C: 		$$ = nil

// 上游 `$$ = nil`：空语句（StatementList 跳过）。
$$ = ast::Statement::Empty;
}

TraceStmt:
	"TRACE" TraceableStmt
	{

// C: 		$$ = &ast.TraceStmt{
// C: 			Stmt:      $2,
// C: 			Format:    "row",
// C: 			TracePlan: false,
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		$2.SetText(parser.lexer.client, string(parser.src[startOffset:]))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TRACE" "FORMAT" "=" stringLit TraceableStmt
	{

// C: 		$$ = &ast.TraceStmt{
// C: 			Stmt:      $5,
// C: 			Format:    $4,
// C: 			TracePlan: false,
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		$5.SetText(parser.lexer.client, string(parser.src[startOffset:]))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TRACE" "PLAN" TraceableStmt
	{

// C: 		$$ = &ast.TraceStmt{
// C: 			Stmt:      $3,
// C: 			TracePlan: true,
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		$3.SetText(parser.lexer.client, string(parser.src[startOffset:]))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TRACE" "PLAN" "TARGET" "=" stringLit TraceableStmt
	{

// C: 		$$ = &ast.TraceStmt{
// C: 			Stmt:            $6,
// C: 			TracePlan:       true,
// C: 			TracePlanTarget: $5,
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		$6.SetText(parser.lexer.client, string(parser.src[startOffset:]))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ExplainSym:
	"EXPLAIN"
|	"DESCRIBE"
|	"DESC"

ExplainStmt:
	ExplainSym TableName
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt: &ast.ShowStmt{
// C: 				Tp:    ast.ShowColumns,
// C: 				Table: $2.(*ast.TableName),
// C: 			},
// C: 		}

let v_tbl = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: EXPLAIN table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_show = ast::ShowStmt {
    tp: ast::ShowStmtType::ShowColumns,
    table: Some(v_tbl),
    offset: @1.first,
    ..ast::ShowStmt::default()
};
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(ast::Statement::Show(Box::new(v_show))),
    format: String::new(),
    analyze: false,
    offset: @1.first,
}));
}
|	ExplainSym TableName ColumnName
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt: &ast.ShowStmt{
// C: 				Tp:     ast.ShowColumns,
// C: 				Table:  $2.(*ast.TableName),
// C: 				Column: $3.(*ast.ColumnName),
// C: 			},
// C: 		}

let v_tbl = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: EXPLAIN table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_col = match yyframe[(3) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: EXPLAIN column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_show = ast::ShowStmt {
    tp: ast::ShowStmtType::ShowColumns,
    table: Some(v_tbl),
    column: Some(v_col),
    offset: @1.first,
    ..ast::ShowStmt::default()
};
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(ast::Statement::Show(Box::new(v_show))),
    format: String::new(),
    analyze: false,
    offset: @1.first,
}));
}
|	ExplainSym ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:   $2,
// C: 			Format: "row",
// C: 		}

let v_inner: ast::Statement = $2;
if !v_inner.is_explainable_mysql() {
    yyerror(&@2, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: "row".to_string(),
    analyze: false,
    offset: @1.first,
}));
}
|	ExplainSym "FOR" "CONNECTION" NUM
	{

// C: 		$$ = &ast.ExplainForStmt{
// C: 			Format:       "row",
// C: 			ConnectionID: getUint64FromNUM($4),
// C: 		}

let v_id = match yyframe[(4) - 1].take_int() {
    Some(n) if n >= 0 => n as u64,
    _ => {
        yyerror(&@4, "unsupported: EXPLAIN FOR CONNECTION id");
        YYERROR();
        0
    }
};
$$ = ast::Statement::ExplainFor(Box::new(ast::ExplainForStmt {
    format: "row".to_string(),
    connection_id: v_id,
    offset: @1.first,
}));
}
|	ExplainSym "FORMAT" "=" stringLit "FOR" "CONNECTION" NUM
	{

// C: 		$$ = &ast.ExplainForStmt{
// C: 			Format:       $4,
// C: 			ConnectionID: getUint64FromNUM($7),
// C: 		}

let v_fmt_raw: String = $4;
let v_id = match yyframe[(7) - 1].take_int() {
    Some(n) if n >= 0 => n as u64,
    _ => {
        yyerror(&@7, "unsupported: EXPLAIN FOR CONNECTION id");
        YYERROR();
        0
    }
};
$$ = ast::Statement::ExplainFor(Box::new(ast::ExplainForStmt {
    format: ast::normalize_explain_format(&v_fmt_raw),
    connection_id: v_id,
    offset: @1.first,
}));
}
|	ExplainSym "FORMAT" "=" stringLit ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:   $5,
// C: 			Format: $4,
// C: 		}

let v_fmt_raw: String = $4;
let v_inner: ast::Statement = $5;
if !v_inner.is_explainable_mysql() {
    yyerror(&@5, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: ast::normalize_explain_format(&v_fmt_raw),
    analyze: false,
    offset: @1.first,
}));
}
|	ExplainSym "FORMAT" "=" ExplainFormatType "FOR" "CONNECTION" NUM
	{

// C: 		$$ = &ast.ExplainForStmt{
// C: 			Format:       $4,
// C: 			ConnectionID: getUint64FromNUM($7),
// C: 		}

let v_fmt_raw: String = $4;
let v_id = match yyframe[(7) - 1].take_int() {
    Some(n) if n >= 0 => n as u64,
    _ => {
        yyerror(&@7, "unsupported: EXPLAIN FOR CONNECTION id");
        YYERROR();
        0
    }
};
$$ = ast::Statement::ExplainFor(Box::new(ast::ExplainForStmt {
    format: ast::normalize_explain_format(&v_fmt_raw),
    connection_id: v_id,
    offset: @1.first,
}));
}
|	ExplainSym "FORMAT" "=" ExplainFormatType ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:   $5,
// C: 			Format: $4,
// C: 		}

let v_fmt_raw: String = $4;
let v_inner: ast::Statement = $5;
if !v_inner.is_explainable_mysql() {
    yyerror(&@5, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: ast::normalize_explain_format(&v_fmt_raw),
    analyze: false,
    offset: @1.first,
}));
}
|	ExplainSym "ANALYZE" ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:    $3,
// C: 			Format:  "row",
// C: 			Analyze: true,
// C: 		}

let v_inner: ast::Statement = $3;
if !v_inner.is_explainable_mysql() {
    yyerror(&@3, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: "row".to_string(),
    analyze: true,
    offset: @1.first,
}));
}
|	ExplainSym "ANALYZE" "FORMAT" "=" ExplainFormatType ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:    $6,
// C: 			Format:  $5,
// C: 			Analyze: true,
// C: 		}

let v_fmt_raw: String = $5;
let v_inner: ast::Statement = $6;
if !v_inner.is_explainable_mysql() {
    yyerror(&@6, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: ast::normalize_explain_format(&v_fmt_raw),
    analyze: true,
    offset: @1.first,
}));
}
|	ExplainSym "ANALYZE" "FORMAT" "=" stringLit ExplainableStmt
	{

// C: 		$$ = &ast.ExplainStmt{
// C: 			Stmt:    $6,
// C: 			Format:  $5,
// C: 			Analyze: true,
// C: 		}

let v_fmt_raw: String = $5;
let v_inner: ast::Statement = $6;
if !v_inner.is_explainable_mysql() {
    yyerror(&@6, "EXPLAIN of this statement form is not allowed by MySQL syntax");
    YYERROR();
}
$$ = ast::Statement::Explain(Box::new(ast::ExplainStmt {
    stmt: Box::new(v_inner),
    format: ast::normalize_explain_format(&v_fmt_raw),
    analyze: true,
    offset: @1.first,
}));
}

ExplainFormatType:
	"ROW"
	{
// 片 39：MySQL 26.10 的 `FORMAT=ROW` 是语法错误（ROW 为保留字，探针确认
// 1064 `near 'ROW SELECT 1'`）；TiDB 语法把 ROW 列为合法格式名，这里显式
// 拒绝以对齐 MySQL。字符串 `FORMAT='ROW'` 走 stringLit 规则（MySQL 语法
// 接受、运行期 1791），仍可达。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = String::new();
}
|	Identifier
	{
// 片 40：TRADITIONAL/JSON/DOT/BRIEF/VERBOSE/TRUE_CARD_COST/TIDB_JSON 等
// 非保留字均经 Identifier（UnReservedKeyword/NotKeywordToken）覆盖；删除
// 重复显式备选后消除与 `Identifier` 的 84 个 reduce/reduce 冲突（语言不变，
// payload 同样由词法器原文提供）。
let v_fmt: String = $1;
$$ = v_fmt;
}

SavepointStmt:
	"SAVEPOINT" Identifier
	{

// C: 		$$ = &ast.SavepointStmt{Name: $2}

let v_name: String = $2;
(yyval).statement = ast::Statement::Savepoint(Box::new(ast::SavepointStmt {
    name: v_name,
    offset: @1.first,
}));
}

ReleaseSavepointStmt:
	"RELEASE" "SAVEPOINT" Identifier
	{

// C: 		$$ = &ast.ReleaseSavepointStmt{Name: $3}

let v_name: String = $3;
(yyval).statement = ast::Statement::ReleaseSavepoint(Box::new(ast::ReleaseSavepointStmt {
    name: v_name,
    offset: @1.first,
}));
}

/*******************************************************************
 * Backup / restore / import statements
 *
 *	BACKUP DATABASE [ * | db1, db2, db3 ] TO 'scheme://location' [ options... ]
 *	BACKUP TABLE [ db1.tbl1, db2.tbl2 ] TO 'scheme://location' [ options... ]
 *	RESTORE DATABASE [ * | db1, db2, db3 ] FROM 'scheme://location' [ options... ]
 *	RESTORE TABLE [ db1.tbl1, db2.tbl2 ] FROM 'scheme://location' [ options... ]
 */
BRIEStmt:
	"BACKUP" BRIETables "TO" stringLit BRIEOptions
	{

// C: 		stmt := $2.(*ast.BRIEStmt)
// C: 		stmt.Kind = ast.BRIEKindBackup
// C: 		stmt.Storage = $4
// C: 		stmt.Options = $5.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BACKUP" "LOGS" "TO" stringLit BRIEOptions
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamStart
// C: 		stmt.Storage = $4
// C: 		stmt.Options = $5.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"STOP" "BACKUP" "LOGS"
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamStop
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PAUSE" "BACKUP" "LOGS" BRIEOptions
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamPause
// C: 		stmt.Options = $4.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESUME" "BACKUP" "LOGS"
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamResume
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PURGE" "BACKUP" "LOGS" "FROM" stringLit BRIEOptions
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamPurge
// C: 		stmt.Storage = $5
// C: 		stmt.Options = $6.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SHOW" "BACKUP" "LOGS" "STATUS"
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamStatus
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SHOW" "BACKUP" "LOGS" "METADATA" "FROM" stringLit
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindStreamMetaData
// C: 		stmt.Storage = $6
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SHOW" "BR" "JOB" Int64Num
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindShowJob
// C: 		stmt.JobID = $4.(int64)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SHOW" "BR" "JOB" "QUERY" Int64Num
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindShowQuery
// C: 		stmt.JobID = $5.(int64)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CANCEL" "BR" "JOB" Int64Num
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindCancelJob
// C: 		stmt.JobID = $4.(int64)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SHOW" "BACKUP" "METADATA" "FROM" stringLit
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindShowBackupMeta
// C: 		stmt.Storage = $5
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESTORE" BRIETables "FROM" stringLit BRIEOptions
	{

// C: 		stmt := $2.(*ast.BRIEStmt)
// C: 		stmt.Kind = ast.BRIEKindRestore
// C: 		stmt.Storage = $4
// C: 		stmt.Options = $5.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESTORE" "POINT" "FROM" stringLit BRIEOptions
	{

// C: 		stmt := &ast.BRIEStmt{}
// C: 		stmt.Kind = ast.BRIEKindRestorePIT
// C: 		stmt.Storage = $4
// C: 		stmt.Options = $5.([]*ast.BRIEOption)
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIETables:
	DatabaseSym '*'
	{

// C: 		$$ = &ast.BRIEStmt{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	DatabaseSym DBNameList
	{

// C: 		$$ = &ast.BRIEStmt{Schemas: $2.([]string)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TABLE" TableNameList
	{

// C: 		$$ = &ast.BRIEStmt{Tables: $2.([]*ast.TableName)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DBNameList:
	DBName
	{

// C: 		$$ = []string{$1}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	DBNameList ',' DBName
	{

// C: 		$$ = append($1.([]string), $3)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEOptions:
	%prec empty
	{

// C: 		$$ = []*ast.BRIEOption{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	BRIEOptions BRIEOption
	{

// C: 		$$ = append($1.([]*ast.BRIEOption), $2.(*ast.BRIEOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEIntegerOptionName:
	"CONCURRENCY"
	{

// C: 		$$ = ast.BRIEOptionConcurrency

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESUME"
	{

// C: 		$$ = ast.BRIEOptionResume

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHECKSUM_CONCURRENCY"
	{

// C: 		$$ = ast.BRIEOptionChecksumConcurrency

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"COMPRESSION_LEVEL"
	{

// C: 		$$ = ast.BRIEOptionCompressionLevel

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEBooleanOptionName:
	"SEND_CREDENTIALS_TO_TIKV"
	{

// C: 		$$ = ast.BRIEOptionSendCreds

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ONLINE"
	{

// C: 		$$ = ast.BRIEOptionOnline

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHECKPOINT"
	{

// C: 		$$ = ast.BRIEOptionCheckpoint

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SKIP_SCHEMA_FILES"
	{

// C: 		$$ = ast.BRIEOptionSkipSchemaFiles

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"STRICT_FORMAT"
	{

// C: 		$$ = ast.BRIEOptionStrictFormat

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_NOT_NULL"
	{

// C: 		$$ = ast.BRIEOptionCSVNotNull

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_BACKSLASH_ESCAPE"
	{

// C: 		$$ = ast.BRIEOptionCSVBackslashEscape

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_TRIM_LAST_SEPARATORS"
	{

// C: 		$$ = ast.BRIEOptionCSVTrimLastSeparators

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WAIT_TIFLASH_READY"
	{

// C: 		$$ = ast.BRIEOptionWaitTiflashReady

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH_SYS_TABLE"
	{

// C: 		$$ = ast.BRIEOptionWithSysTable

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"IGNORE_STATS"
	{

// C: 		$$ = ast.BRIEOptionIgnoreStats

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOAD_STATS"
	{

// C: 		$$ = ast.BRIEOptionLoadStats

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEStringOptionName:
	"TIKV_IMPORTER"
	{

// C: 		$$ = ast.BRIEOptionTiKVImporter

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_SEPARATOR"
	{

// C: 		$$ = ast.BRIEOptionCSVSeparator

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_DELIMITER"
	{

// C: 		$$ = ast.BRIEOptionCSVDelimiter

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_NULL"
	{

// C: 		$$ = ast.BRIEOptionCSVNull

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"COMPRESSION_TYPE"
	{

// C: 		$$ = ast.BRIEOptionCompression

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ENCRYPTION_METHOD"
	{

// C: 		$$ = ast.BRIEOptionEncryptionMethod

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ENCRYPTION_KEYFILE"
	{

// C: 		$$ = ast.BRIEOptionEncryptionKeyFile

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEKeywordOptionName:
	"BACKEND"
	{

// C: 		$$ = ast.BRIEOptionBackend

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ON_DUPLICATE"
	{

// C: 		$$ = ast.BRIEOptionOnDuplicate

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ON" "DUPLICATE"
	{

// C: 		$$ = ast.BRIEOptionOnDuplicate

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BRIEOption:
	BRIEIntegerOptionName EqOpt LengthNum
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        $1.(ast.BRIEOptionType),
// C: 			UintValue: $3.(uint64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	BRIEBooleanOptionName EqOpt Boolean
	{

// C: 		value := uint64(0)
// C: 		if $3.(bool) {
// C: 			value = 1
// C: 		}
// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        $1.(ast.BRIEOptionType),
// C: 			UintValue: value,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	BRIEStringOptionName EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       $1.(ast.BRIEOptionType),
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	BRIEKeywordOptionName EqOpt StringNameOrBRIEOptionKeyword
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       $1.(ast.BRIEOptionType),
// C: 			StrValue: strings.ToLower($3),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SNAPSHOT" EqOpt LengthNum TimestampUnit "AGO"
	{

// C: 		unit, err := $4.(ast.TimeUnitType).Duration()
// C: 		if err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		// TODO: check overflow?
// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionBackupTimeAgo,
// C: 			UintValue: $3.(uint64) * uint64(unit),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SNAPSHOT" EqOpt stringLit
	// not including this into BRIEStringOptionName to avoid shift/reduce conflict
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionBackupTS,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SNAPSHOT" EqOpt LengthNum
	// not including this into BRIEIntegerOptionName to avoid shift/reduce conflict
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionBackupTSO,
// C: 			UintValue: $3.(uint64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LAST_BACKUP" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionLastBackupTS,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LAST_BACKUP" EqOpt LengthNum
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionLastBackupTSO,
// C: 			UintValue: $3.(uint64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RATE_LIMIT" EqOpt LengthNum "MB" '/' "SECOND"
	{

// C: 		// TODO: check overflow?
// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionRateLimit,
// C: 			UintValue: $3.(uint64) * 1048576,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_HEADER" EqOpt FieldsOrColumns
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionCSVHeader,
// C: 			UintValue: ast.BRIECSVHeaderIsColumns,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CSV_HEADER" EqOpt LengthNum
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionCSVHeader,
// C: 			UintValue: $3.(uint64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHECKSUM" EqOpt Boolean
	{

// C: 		value := uint64(0)
// C: 		if $3.(bool) {
// C: 			value = 1
// C: 		}
// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionChecksum,
// C: 			UintValue: value,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHECKSUM" EqOpt OptionLevel
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionChecksum,
// C: 			UintValue: uint64($3.(ast.BRIEOptionLevel)),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ANALYZE" EqOpt Boolean
	{

// C: 		value := uint64(0)
// C: 		if $3.(bool) {
// C: 			value = 1
// C: 		}
// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionAnalyze,
// C: 			UintValue: value,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ANALYZE" EqOpt OptionLevel
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:        ast.BRIEOptionAnalyze,
// C: 			UintValue: uint64($3.(ast.BRIEOptionLevel)),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FULL_BACKUP_STORAGE" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionFullBackupStorage,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESTORED_TS" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionRestoredTS,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"START_TS" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionStartTS,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"UNTIL_TS" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionUntilTS,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GC_TTL" EqOpt stringLit
	{

// C: 		$$ = &ast.BRIEOption{
// C: 			Tp:       ast.BRIEOptionGCTTL,
// C: 			StrValue: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

LengthNum:
	NUM
	{

// C: 		$$ = getUint64FromNUM($1)

// 上游把 NUM 归一为 uint64；本片词法器只产非负 i64（溢出在词法层报错）。
let v_num = match yyframe[(1) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: length number");
        YYERROR();
        0
    }
};
$$ = ast::Item::Int(v_num);
}

Int64Num:
	NUM
	{

// C: 		v, rangeErrMsg := getInt64FromNUM($1)
// C: 		if len(rangeErrMsg) != 0 {
// C: 			yylex.AppendError(yylex.Errorf(rangeErrMsg))
// C: 			return 1
// C: 		}
// C: 		$$ = v

let v_num = match yyframe[(1) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: int64 number");
        YYERROR();
        0
    }
};
$$ = ast::Item::Int(v_num);
}

NUM:
	intLit

Boolean:
	NUM
	{

// C: 		$$ = $1.(int64) != 0

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FALSE"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TRUE"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OptionLevel:
	"OFF"
	{

// C: 		$$ = ast.BRIEOptionLevelOff

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"OPTIONAL"
	{

// C: 		$$ = ast.BRIEOptionLevelOptional

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REQUIRED"
	{

// C: 		$$ = ast.BRIEOptionLevelRequired

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CancelImportStmt:
	"CANCEL" "IMPORT" "JOB" Int64Num
	{

// C: 		$$ = &ast.ImportIntoActionStmt{
// C: 			Tp:    ast.ImportIntoCancel,
// C: 			JobID: $4.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

Expression:
	singleAtIdentifier assignmentEq Expression %prec assignmentEq
	{


// C: 		v := $1
// C: 		v = strings.TrimPrefix(v, "@")
// C: 		$$ = &ast.VariableExpr{
// C: 			Name:     v,
// C: 			IsGlobal: false,
// C: 			IsSystem: false,
// C: 			Value:    $3,
// C: 		}

// 片 41：`@var := expr` 表达式赋值（`VariableExpr{Value}`）。
let v_assin_raw: String = $1;
let v_assin_name = v_assin_raw
    .strip_prefix('@')
    .unwrap_or(&v_assin_raw)
    .to_string();
let v_assin_value: ast::Expr = $3;
$$ = ast::Expr::VariableExpr(ast::VariableExpr {
    name: v_assin_name,
    is_global: false,
    is_system: false,
    explicit_scope: false,
    value: Some(Box::new(v_assin_value)),
    offset: @1.first,
});
}
|	Expression logOr Expression %prec pipes
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.LogicOr, L: $1, R: $3}

// 上游：BinaryOperationExpr{Op: LogicOr, L: $1, R: $3}；offset 取 L 起点。
let l: ast::Expr = $1;
let r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::LogicOr,
    l: Box::new(l),
    r: Box::new(r),
    offset: @1.first,
});
}
|	Expression "XOR" Expression %prec xor
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.LogicXor, L: $1, R: $3}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: XOR expression");
  YYERROR();
}
|	Expression logAnd Expression %prec andand
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.LogicAnd, L: $1, R: $3}

// 上游：BinaryOperationExpr{Op: LogicAnd, L: $1, R: $3}；offset 取 L 起点。
let l: ast::Expr = $1;
let r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::LogicAnd,
    l: Box::new(l),
    r: Box::new(r),
    offset: @1.first,
});
}
|	"NOT" Expression %prec not
	{


// C: 		expr, ok := $2.(*ast.ExistsSubqueryExpr)
// C: 		if ok {
// C: 			expr.Not = !expr.Not
// C: 			$$ = $2
// C: 		} else {
// C: 			$$ = &ast.UnaryOperationExpr{Op: opcode.Not, V: $2}
// C: 		}

// 上游特例：`NOT EXISTS (…)` 翻转 ExistsSubqueryExpr.Not，而不是包一层
// UnaryOperationExpr（AST 镜像 + canonical 输出 `NOT EXISTS`）。
let v_expr: ast::Expr = $2;
match v_expr {
    ast::Expr::ExistsSubqueryExpr(mut v_exists) => {
        v_exists.not = !v_exists.not;
        (yyval).expr = ast::Expr::ExistsSubqueryExpr(v_exists);
    }
    v_other => {
        (yyval).expr = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
            op: ast::Op::Not,
            v: Box::new(v_other),
            offset: @1.first,
        });
    }
}
}
|	"MATCH" '(' ColumnNameList ')' "AGAINST" '(' BitExpr FulltextSearchModifierOpt ')'
	{


// C: 		$$ = &ast.MatchAgainst{
// C: 			ColumnNames: $3.([]*ast.ColumnName),
// C: 			Against:     $7,
// C: 			Modifier:    ast.FulltextSearchModifier($8.(int)),
// C: 		}

// 片 39 小项：MySQL 全文检索谓词直译（AST 镜像 ast.MatchAgainst）。
let v_cols = match yyframe[(3) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: MATCH column list");
        YYERROR();
        Vec::new()
    }
};
let v_against: ast::Expr = $7;
let v_modifier = match yyframe[(8) - 1].take_fulltext_search_modifier() {
    Some(m) => m,
    None => {
        yyerror(&@8, "unsupported: MATCH fulltext modifier");
        YYERROR();
        ast::FulltextSearchModifier::NaturalLanguageMode
    }
};
$$ = ast::Expr::MatchAgainst(ast::MatchAgainst {
    column_names: v_cols,
    against: Box::new(v_against),
    modifier: v_modifier,
    offset: @1.first,
});
}
|	BoolPri IsOrNotOp trueKwd %prec is
	{


// C: 		$$ = &ast.IsTruthExpr{Expr: $1, Not: !$2.(bool), True: int64(1)}

// 窗口/关键字函数片：`x IS [NOT] TRUE`。IsOrNotOp 返回「是否 IS」（IS=true、
// IS NOT=false），上游取反后写入 IsTruthExpr.Not。offset 取 Expr 起点。
let v_istrue_expr: ast::Expr = $1;
let v_istrue_not = match yyframe[(2) - 1].take_bool() {
    Some(b) => !b,
    None => {
        yyerror(&@2, "unsupported: IS TRUE expression");
        YYERROR();
        false
    }
};
$$ = ast::Expr::IsTruthExpr(ast::IsTruthExpr {
    expr: Box::new(v_istrue_expr),
    not: v_istrue_not,
    true_: 1,
    offset: @1.first,
});
}
|	BoolPri IsOrNotOp falseKwd %prec is
	{


// C: 		$$ = &ast.IsTruthExpr{Expr: $1, Not: !$2.(bool), True: int64(0)}

// 窗口/关键字函数片：`x IS [NOT] FALSE`（True 字段为 0）。
let v_isfalse_expr: ast::Expr = $1;
let v_isfalse_not = match yyframe[(2) - 1].take_bool() {
    Some(b) => !b,
    None => {
        yyerror(&@2, "unsupported: IS FALSE expression");
        YYERROR();
        false
    }
};
$$ = ast::Expr::IsTruthExpr(ast::IsTruthExpr {
    expr: Box::new(v_isfalse_expr),
    not: v_isfalse_not,
    true_: 0,
    offset: @1.first,
});
}
|	BoolPri IsOrNotOp "UNKNOWN" %prec is
	{


// C: 		/* https://dev.mysql.com/doc/refman/5.7/en/comparison-operators.html#operator_is */
// C: 		$$ = &ast.IsNullExpr{Expr: $1, Not: !$2.(bool)}

// 窗口/关键字函数片：`x IS [NOT] UNKNOWN` 在上游折叠成 `IS [NOT] NULL`
// （UNKNOWN 与 NULL 同义），因此 AST 用 IsNullExpr；canonical 输出
// `x IS [NOT] NULL`。
let v_isunknown_expr: ast::Expr = $1;
let v_isunknown_not = match yyframe[(2) - 1].take_bool() {
    Some(b) => !b,
    None => {
        yyerror(&@2, "unsupported: IS UNKNOWN expression");
        YYERROR();
        false
    }
};
$$ = ast::Expr::IsNullExpr(ast::IsNullExpr {
    expr: Box::new(v_isunknown_expr),
    not: v_isunknown_not,
    offset: @1.first,
});
}
|	BoolPri

DefaultOrExpression:
	"DEFAULT"
	{

// C: 		$$ = &ast.DefaultExpr{}

// 第十九片：VALUES IN 内的 `DEFAULT`（`ast.DefaultExpr{}` 镜像，`<expr>`
// 标签；canonical 按 `PartitionDefinitionClauseIn.Restore` 还原为 `DEFAULT`）。
$$ = ast::Expr::DefaultExpr(ast::DefaultExpr {
    name: None,
    offset: @1.first,
});
}
|	BitExpr

MaxValueOrExpression:
	"MAXVALUE"
	{

// C: 		$$ = &ast.MaxValueExpr{}

// 第十九片：`MAXVALUE`（`ast.MaxValueExpr{}` 镜像，`<expr>` 标签）。
$$ = ast::Expr::MaxValue;
}
|	BitExpr

FulltextSearchModifierOpt:
	/* empty */
	{

// C: 		$$ = ast.FulltextSearchModifierNaturalLanguageMode

$$ = ast::Item::FulltextSearchModifier(ast::FulltextSearchModifier::NaturalLanguageMode);
}
|	"IN" "NATURAL" "LANGUAGE" "MODE"
	{

// C: 		$$ = ast.FulltextSearchModifierNaturalLanguageMode

$$ = ast::Item::FulltextSearchModifier(ast::FulltextSearchModifier::NaturalLanguageMode);
}
|	"IN" "NATURAL" "LANGUAGE" "MODE" "WITH" "QUERY" "EXPANSION"
	{

// C: 		$$ = ast.FulltextSearchModifierNaturalLanguageMode | ast.FulltextSearchModifierWithQueryExpansion

$$ = ast::Item::FulltextSearchModifier(ast::FulltextSearchModifier::WithQueryExpansion);
}
|	"IN" "BOOLEAN" "MODE"
	{

// C: 		$$ = ast.FulltextSearchModifierBooleanMode

$$ = ast::Item::FulltextSearchModifier(ast::FulltextSearchModifier::BooleanMode);
}
|	"WITH" "QUERY" "EXPANSION"
	{

// C: 		$$ = ast.FulltextSearchModifierWithQueryExpansion

$$ = ast::Item::FulltextSearchModifier(ast::FulltextSearchModifier::WithQueryExpansion);
}

logOr:
	pipesAsOr
|	"OR"

logAnd:
	"&&"
|	"AND"

ExpressionList:
	Expression
	{

// C: 		$$ = []ast.ExprNode{$1}

let v_first: ast::Expr = $1;
$$ = ast::Item::ExprList(vec![v_first]);
}
|	ExpressionList ',' Expression
	{

// C: 		$$ = append($1.([]ast.ExprNode), $3)

// `list`/`next` 是 token 常量，局部名加 v_ 前缀。
let mut list_item: ast::Item = $1;
let v_next: ast::Expr = $3;
match &mut list_item {
    ast::Item::ExprList(items) => items.push(v_next),
    _ => {
        yyerror(&@1, "unsupported: expression list");
        YYERROR();
    }
}
$$ = list_item;
}

MaxValueOrExpressionList:
	MaxValueOrExpression
	{

// C: 		$$ = []ast.ExprNode{$1}

// 第十九片：单值收集（`<expr>` 元素 → `Item::ExprList` 载荷）。
let v_mvl: ast::Expr = $1;
$$ = ast::Item::ExprList(vec![v_mvl]);
}
|	MaxValueOrExpressionList ',' MaxValueOrExpression
	{

// C: 		$$ = append($1.([]ast.ExprNode), $3)

// 第十九片：追加 LESS THAN 值（`<expr>` 元素）。
let mut v_mvl = match yyframe[(1) - 1].take_expr_list() {
    Some(e) => e,
    None => {
        yyerror(&@1, "unsupported: VALUES LESS THAN value list");
        YYERROR();
        Vec::new()
    }
};
let v_mvr: ast::Expr = $3;
v_mvl.push(v_mvr);
$$ = ast::Item::ExprList(v_mvl);
}

DefaultOrExpressionList:
	DefaultOrExpression
	{

// C: 		$$ = []ast.ExprNode{$1}

// 第十九片：单值收集（`<expr>` 元素 → `Item::ExprList` 载荷）。
let v_dol: ast::Expr = $1;
$$ = ast::Item::ExprList(vec![v_dol]);
}
|	DefaultOrExpressionList ',' DefaultOrExpression
	{

// C: 		$$ = append($1.([]ast.ExprNode), $3)

// 第十九片：追加 VALUES IN 值（`<expr>` 元素）。
let mut v_dol = match yyframe[(1) - 1].take_expr_list() {
    Some(e) => e,
    None => {
        yyerror(&@1, "unsupported: VALUES IN value list");
        YYERROR();
        Vec::new()
    }
};
let v_dor: ast::Expr = $3;
v_dol.push(v_dor);
$$ = ast::Item::ExprList(v_dol);
}

ExpressionListOpt:
	{

// C: 		$$ = []ast.ExprNode{}

// 普通函数片：零实参形态（`f()`）。显式写空 `ExprList`，否则骨架默认
// 的 `Item::Empty` 会被 FunctionCallGeneric 当成“未译子臂”拒绝。
$$ = ast::Item::ExprList(Vec::new());
}
|	ExpressionList
	{

// 上游无动作（`$$ = $1`）；同为 `<item>`，显式上传避免整 union 克隆歧义。
$$ = $1;
}

FuncDatetimePrecListOpt:
	{

// C: 		$$ = []ast.ExprNode{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	FuncDatetimePrecList

FuncDatetimePrecList:
	intLit
	{

// C: 		expr := ast.NewValueExpr($1, parser.charset, parser.collation)
// C: 		$$ = []ast.ExprNode{expr}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BoolPri:
	BoolPri IsOrNotOp "NULL" %prec is
	{


// C: 		$$ = &ast.IsNullExpr{Expr: $1, Not: !$2.(bool)}

// 上游：IsNullExpr{Expr: $1, Not: !$2.(bool)}；offset 取 Expr 起点。
// 注意：`not` 是 token 常量（pub const r#not），局部名一律加 v_ 前缀避免
// 变成常量模式（见 docs §1.3）。
let expr: ast::Expr = $1;
let is_item: ast::Item = $2;
let v_not = match is_item {
    ast::Item::Bool(b) => !b,
    _ => {
        yyerror(&@2, "unsupported: IS NULL expression");
        YYERROR();
        false
    }
};
$$ = ast::Expr::IsNullExpr(ast::IsNullExpr {
    expr: Box::new(expr),
    not: v_not,
    offset: @1.first,
});
}
|	BoolPri CompareOp PredicateExpr %prec eq
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: $2.(opcode.Op), L: $1, R: $3}

// 上游：BinaryOperationExpr{Op: $2.(opcode.Op), L: $1, R: $3}。
let l: ast::Expr = $1;
let op_item: ast::Item = $2;
let op = match op_item {
    ast::Item::Op(o) => o,
    _ => {
        yyerror(&@2, "unsupported: comparison expression");
        YYERROR();
        ast::Op::Eq
    }
};
let r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op,
    l: Box::new(l),
    r: Box::new(r),
    offset: @1.first,
});
}
|	BoolPri CompareOp AnyOrAll SubSelect %prec eq
	{

// C: 		sq := $4.(*ast.SubqueryExpr)
// C: 		sq.MultiRows = true
// C: 		$$ = &ast.CompareSubqueryExpr{Op: $2.(opcode.Op), L: $1, R: sq, All: $3.(bool)}

let v_l: ast::Expr = $1;
let v_op = match yyframe[(2) - 1].take_op() {
    Some(o) => o,
    None => {
        yyerror(&@2, "unsupported: comparison subquery");
        YYERROR();
        ast::Op::Eq
    }
};
let v_all = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: ANY/SOME/ALL");
        YYERROR();
        false
    }
};
let v_sq_expr: ast::Expr = $4;
let v_sq = match v_sq_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@4, "unsupported: comparison subquery");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @4.first,
        }
    }
};
$$ = ast::Expr::CompareSubqueryExpr(ast::CompareSubqueryExpr {
    op: v_op,
    l: Box::new(v_l),
    r: v_sq,
    all: v_all,
    offset: @1.first,
});
}
|	BoolPri CompareOp singleAtIdentifier assignmentEq PredicateExpr %prec assignmentEq
	{


// C: 		v := $3
// C: 		v = strings.TrimPrefix(v, "@")
// C: 		variable := &ast.VariableExpr{
// C: 			Name:     v,
// C: 			IsGlobal: false,
// C: 			IsSystem: false,
// C: 			Value:    $5,
// C: 		}
// C: 		$$ = &ast.BinaryOperationExpr{Op: $2.(opcode.Op), L: $1, R: variable}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: comparison with user variable");
  YYERROR();
}
|	PredicateExpr

CompareOp:
	">="
	{

// C: 		$$ = opcode.GE

$$ = ast::Item::Op(ast::Op::Ge);
}
|	'>'
	{

// C: 		$$ = opcode.GT

$$ = ast::Item::Op(ast::Op::Gt);
}
|	"<="
	{

// C: 		$$ = opcode.LE

$$ = ast::Item::Op(ast::Op::Le);
}
|	'<'
	{

// C: 		$$ = opcode.LT

$$ = ast::Item::Op(ast::Op::Lt);
}
|	"!="
	{

// C: 		$$ = opcode.NE

$$ = ast::Item::Op(ast::Op::Ne);
}
|	"<>"
	{

// C: 		$$ = opcode.NE

// 上游 `!=` 与 `<>` 同值（opcode.NE）。
$$ = ast::Item::Op(ast::Op::Ne);
}
|	"="
	{

// C: 		$$ = opcode.EQ

$$ = ast::Item::Op(ast::Op::Eq);
}
|	"<=>"
	{

// C: 		$$ = opcode.NullEQ

$$ = ast::Item::Op(ast::Op::NullEq);
}

BetweenOrNotOp:
	"BETWEEN"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	NotSym "BETWEEN"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

IsOrNotOp:
	"IS"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	"IS" NotSym
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

InOrNotOp:
	"IN"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	NotSym "IN"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

LikeOrNotOp:
	"LIKE"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	NotSym "LIKE"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

IlikeOrNotOp:
	"ILIKE"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	NotSym "ILIKE"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RegexpOrNotOp:
	RegexpSym
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	NotSym RegexpSym
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AnyOrAll:
	"ANY"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"SOME"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"ALL"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

PredicateExpr:
	BitExpr InOrNotOp '(' ExpressionList ')'
	{


// C: 		$$ = &ast.PatternInExpr{Expr: $1, Not: !$2.(bool), List: $4.([]ast.ExprNode)}

// 上游：PatternInExpr{Expr: $1, Not: !$2.(bool), List: $4.([]ast.ExprNode)}。
let expr: ast::Expr = $1;
let in_item: ast::Item = $2;
let v_not = match in_item {
    ast::Item::Bool(b) => !b,
    _ => {
        yyerror(&@2, "unsupported: IN predicate");
        YYERROR();
        false
    }
};
let list_item: ast::Item = $4;
let v_list = match list_item {
    ast::Item::ExprList(v) => v,
    _ => {
        yyerror(&@4, "unsupported: IN predicate list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Expr::PatternInExpr(ast::PatternInExpr {
    expr: Box::new(expr),
    not: v_not,
    list: v_list,
    sel: None,
    offset: @1.first,
});
}
|	BitExpr InOrNotOp SubSelect
	{

// C: 		sq := $3.(*ast.SubqueryExpr)
// C: 		sq.MultiRows = true
// C: 		$$ = &ast.PatternInExpr{Expr: $1, Not: !$2.(bool), Sel: sq}

let v_expr: ast::Expr = $1;
let v_not = match yyframe[(2) - 1].take_bool() {
    Some(b) => !b,
    None => {
        yyerror(&@2, "unsupported: IN subquery");
        YYERROR();
        false
    }
};
let v_sq_expr: ast::Expr = $3;
let v_sq = match v_sq_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@3, "unsupported: IN subquery");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @3.first,
        }
    }
};
$$ = ast::Expr::PatternInExpr(ast::PatternInExpr {
    expr: Box::new(v_expr),
    not: v_not,
    list: Vec::new(),
    sel: Some(v_sq),
    offset: @1.first,
});
}
|	BitExpr BetweenOrNotOp BitExpr "AND" PredicateExpr
	{


// C: 		$$ = &ast.BetweenExpr{
// C: 			Expr:  $1,
// C: 			Left:  $3,
// C: 			Right: $5,
// C: 			Not:   !$2.(bool),
// C: 		}

// 上游：BetweenExpr{Expr: $1, Left: $3, Right: $5, Not: !$2.(bool)}。
// `left`/`right` 是 token 常量，局部名加 v_ 前缀。
let expr: ast::Expr = $1;
let between_item: ast::Item = $2;
let v_not = match between_item {
    ast::Item::Bool(b) => !b,
    _ => {
        yyerror(&@2, "unsupported: BETWEEN predicate");
        YYERROR();
        false
    }
};
let v_left: ast::Expr = $3;
let v_right: ast::Expr = $5;
$$ = ast::Expr::BetweenExpr(ast::BetweenExpr {
    expr: Box::new(expr),
    left: Box::new(v_left),
    right: Box::new(v_right),
    not: v_not,
    offset: @1.first,
});
}
|	BitExpr LikeOrNotOp SimpleExpr LikeOrIlikeEscapeOpt
	{


// C: 		escape := $4
// C: 		if len(escape) > 1 {
// C: 			yylex.AppendError(ErrWrongArguments.GenWithStackByArgs("ESCAPE"))
// C: 			return 1
// C: 		} else if len(escape) == 0 {
// C: 			escape = "\\"
// C: 		}
// C: 		$$ = &ast.PatternLikeOrIlikeExpr{
// C: 			Expr:    $1,
// C: 			Pattern: $3,
// C: 			Not:     !$2.(bool),
// C: 			Escape:  escape[0],
// C: 			IsLike:  true,
// C: 		}

// 上游：ESCAPE 超过 1 字节报错；空串回退 "\\"；Escape 取首字节。
// `not`/`escape` 是 token 常量，局部名加 v_ 前缀。
let expr: ast::Expr = $1;
let like_item: ast::Item = $2;
let v_not = match like_item {
    ast::Item::Bool(b) => !b,
    _ => {
        yyerror(&@2, "unsupported: LIKE predicate");
        YYERROR();
        false
    }
};
let pattern: ast::Expr = $3;
let v_like_escape_expr: ast::Expr = $4;
let (v_escape, v_escape_expr) = match v_like_escape_expr {
    ast::Expr::Empty => (b'\\', None),
    ast::Expr::ValueExpr(ast::ValueExpr { value: ast::Value::Str(s), .. }) => {
        if s.len() > 1 {
            yyerror(&@4, "ESCAPE must be a single character");
            YYERROR();
        }
        let b = if s.is_empty() { b'\\' } else { s.as_bytes()[0] };
        (b, None)
    }
    other => (b'\\', Some(Box::new(other))),
};
$$ = ast::Expr::PatternLikeOrIlikeExpr(ast::PatternLikeOrIlikeExpr {
    expr: Box::new(expr),
    pattern: Box::new(pattern),
    not: v_not,
    escape: v_escape,
    escape_expr: v_escape_expr,
    is_like: true,
    offset: @1.first,
});
}
|	BitExpr IlikeOrNotOp SimpleExpr LikeOrIlikeEscapeOpt
	{


// C: 		escape := $4
// C: 		if len(escape) > 1 {
// C: 			yylex.AppendError(ErrWrongArguments.GenWithStackByArgs("ESCAPE"))
// C: 			return 1
// C: 		} else if len(escape) == 0 {
// C: 			escape = "\\"
// C: 		}
// C: 		$$ = &ast.PatternLikeOrIlikeExpr{
// C: 			Expr:    $1,
// C: 			Pattern: $3,
// C: 			Not:     !$2.(bool),
// C: 			Escape:  escape[0],
// C: 			IsLike:  false,
// C: 		}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: ILIKE predicate");
  YYERROR();
}
|	BitExpr RegexpOrNotOp SimpleExpr
	{


// C: 		$$ = &ast.PatternRegexpExpr{Expr: $1, Pattern: $3, Not: !$2.(bool)}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: REGEXP predicate");
  YYERROR();
}
|	BitExpr memberof '(' SimpleExpr ')'
	{


// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.JSONMemberOf), Args: []ast.ExprNode{$1, $4}}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: MEMBER OF predicate");
  YYERROR();
}
|	BitExpr

RegexpSym:
	"REGEXP"
|	"RLIKE"

LikeOrIlikeEscapeOpt:
	%prec empty
	{

// 片 41：缺省 ESCAPE 用 `Expr::Empty` 哨兵（消费方按 `b'\\'`）。
$$ = ast::Expr::Empty;
}
|	"ESCAPE" SimpleExpr
	{

// C: 		$$ = $2

// 片 41：MySQL 允许 ESCAPE 后接表达式（string literal 之外如 CONVERT(...)）；
// 字符串字面量仍走单字节校验，其余表达式原样存入 `escape_expr`。
$$ = $2;
}

Field:
	'*' %prec '*'
	{


// C: 		$$ = &ast.SelectField{WildCard: &ast.WildCardField{}}

// 上游：`$$ = &ast.SelectField{WildCard: &ast.WildCardField{}}`；
// FieldList 负责 `field.Offset = startOffset(...)`，本片在构造时取 @1。
$$ = ast::Item::SelectField(ast::SelectField {
    offset: @1.first,
    wild_card: Some(ast::WildCardField::default()),
    expr: None,
    as_name: String::new(),
    text: String::new(),
});
}
|	Identifier '.' '*' %prec '*'
	{


// C: 		wildCard := &ast.WildCardField{Table: model.NewCIStr($1)}
// C: 		$$ = &ast.SelectField{WildCard: wildCard}

// 片 38：`t.*` 限定通配符（WildCardField 已有 table/schema 字段）。
let v_wc_table: String = $1;
$$ = ast::Item::SelectField(ast::SelectField {
    offset: @1.first,
    wild_card: Some(ast::WildCardField {
        schema: String::new(),
        table: v_wc_table,
    }),
    expr: None,
    as_name: String::new(),
    text: String::new(),
});
}
|	Identifier '.' Identifier '.' '*' %prec '*'
	{


// C: 		wildCard := &ast.WildCardField{Schema: model.NewCIStr($1), Table: model.NewCIStr($3)}
// C: 		$$ = &ast.SelectField{WildCard: wildCard}

// 片 38：`db.t.*` 限定通配符。
let v_wc_schema: String = $1;
let v_wc_table2: String = $3;
$$ = ast::Item::SelectField(ast::SelectField {
    offset: @1.first,
    wild_card: Some(ast::WildCardField {
        schema: v_wc_schema,
        table: v_wc_table2,
    }),
    expr: None,
    as_name: String::new(),
    text: String::new(),
});
}
|	Expression FieldAsNameOpt
	{


// C: 		expr := $1
// C: 		asName := $2
// C: 		$$ = &ast.SelectField{Expr: expr, AsName: model.NewCIStr(asName)}

let expr: ast::Expr = $1;
let as_name: String = $2;
$$ = ast::Item::SelectField(ast::SelectField {
    offset: @1.first,
    wild_card: None,
    expr: Some(expr),
    as_name,
    text: String::new(),
});
}

FieldAsNameOpt:
	/* EMPTY */
	{


// C: 		$$ = ""

// 上游：`$$ = ""`。
$$ = String::new();
}
|	FieldAsName

FieldAsName:
	Identifier
|	"AS" Identifier
	{


// C: 		$$ = $2

// 上游：`$$ = $2`（Identifier）。
$$ = $2;
}
|	stringLit
|	"AS" stringLit
	{


// C: 		$$ = $2

// 上游：`$$ = $2`（stringLit）。
$$ = $2;
}

FieldList:
	Field
	{


// C: 		field := $1.(*ast.SelectField)
// C: 		field.Offset = parser.startOffset(&yyS[yypt])
// C: 		if field.Expr != nil {
// C: 			endOffset := parser.yylval.offset
// C: 			field.SetText(parser.lexer.client, strings.TrimSpace(parser.src[field.Offset:endOffset]))
// C: 		}
// C: 		$$ = []*ast.SelectField{field}

let f_item: ast::Item = $1;
let f = match f_item {
    ast::Item::SelectField(f) => f,
    _ => {
        yyerror(&@1, "unsupported: SELECT field");
        YYERROR();
        ast::SelectField::default()
    }
};
$$ = ast::Item::FieldList(ast::FieldList { fields: vec![f] });
}
|	FieldList ',' Field
	{


// C: 		fl := $1.([]*ast.SelectField)
// C: 		field := $3.(*ast.SelectField)
// C: 		field.Offset = parser.startOffset(&yyS[yypt])
// C: 		if field.Expr != nil {
// C: 			endOffset := parser.yylval.offset
// C: 			field.SetText(parser.lexer.client, strings.TrimSpace(parser.src[field.Offset:endOffset]))
// C: 		}
// C: 		$$ = append(fl, field)

let fl_item: ast::Item = $1;
let mut fl = match fl_item {
    ast::Item::FieldList(v) => v,
    _ => {
        yyerror(&@1, "unsupported: SELECT field list");
        YYERROR();
        ast::FieldList::default()
    }
};
let f_item: ast::Item = $3;
let f = match f_item {
    ast::Item::SelectField(f) => f,
    _ => {
        yyerror(&@3, "unsupported: SELECT field");
        YYERROR();
        ast::SelectField::default()
    }
};
fl.fields.push(f);
$$ = ast::Item::FieldList(fl);
}

WithRollupClause:
	%prec lowerThanWith
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"WITH" "ROLLUP"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

GroupByClause:
	"GROUP" "BY" GroupByList WithRollupClause
	{

// C: 		$$ = &ast.GroupByClause{Items: $3.([]*ast.ByItem), Rollup: $4.(bool)}

let v_group_items = match yyframe[(3) - 1].take_by_items() {
    Some(items) => items,
    None => {
        yyerror(&@3, "unsupported: GROUP BY item list");
        YYERROR();
        Vec::new()
    }
};
let v_rollup = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: GROUP BY rollup");
        YYERROR();
        false
    }
};
$$ = ast::Item::GroupByClause(ast::GroupByClause {
    items: v_group_items,
    rollup: v_rollup,
    pos: @1.first,
});
}

/* 片 37 MySQL 对齐：MySQL 26.10 不接受 GROUP BY 项的 ASC/DESC（ORDER BY 的
   ByList 才能带方向）；GROUP BY 仍复用 ByItem 语义（整数位置改写等），
   但方向臂是显式语法拒绝。 */
GroupByList:
	GroupByItem
	{

let v_item: ast::Item = $1;
let v_by = match v_item {
    ast::Item::ByItem(item) => item,
    _ => {
        yyerror(&@1, "unsupported: GROUP BY item");
        YYERROR();
        ast::ByItem::new(ast::Expr::Empty, false, true, @1.first)
    }
};
$$ = ast::Item::ByItems(vec![v_by]);
}
|	GroupByList ',' GroupByItem
	{

let mut v_items = match yyframe[(1) - 1].take_by_items() {
    Some(items) => items,
    None => {
        yyerror(&@1, "unsupported: GROUP BY item list");
        YYERROR();
        Vec::new()
    }
};
let v_item: ast::Item = $3;
match v_item {
    ast::Item::ByItem(item) => v_items.push(item),
    _ => {
        yyerror(&@3, "unsupported: GROUP BY item");
        YYERROR();
    }
}
$$ = ast::Item::ByItems(v_items);
}

GroupByItem:
	Expression
	{

let v_expr: ast::Expr = $1;
$$ = ast::Item::ByItem(ast::ByItem::new(v_expr, false, true, @1.first));
}
|	Expression Order
	{

// MySQL 26.10：GROUP BY item 不接受 ASC/DESC（语法错误）。
  yyerror(&@2, "syntax error: GROUP BY ASC/DESC is not supported by MySQL");
  YYERROR();
}

HavingClause:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	"HAVING" Expression
	{


// C: 		$$ = &ast.HavingClause{Expr: $2}

let v_having_expr: ast::Expr = $2;
$$ = ast::Item::HavingClause(ast::HavingClause {
    expr: v_having_expr,
    offset: @1.first,
});
}

AsOfClauseOpt:
	%prec empty
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	AsOfClause
	{

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: AS OF TIMESTAMP clause");
  YYERROR();
}

AsOfClause:
	asof "TIMESTAMP" Expression
	{

// C: 		$$ = &ast.AsOfClause{
// C: 			TsExpr: $3.(ast.ExprNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

IfExists:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"IF" "EXISTS"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

IfNotExists:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"IF" NotSym "EXISTS"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

IgnoreOptional:
	{

// C: 		$$ = false

(yyval).item = ast::Item::Bool(false);
}
|	"IGNORE"
	{

// C: 		$$ = true

// DML 扩展片：`INSERT IGNORE` / `UPDATE IGNORE` 直译（`IgnoreErr`）。
// DML/查询杂项片起 `DELETE IGNORE` 也直译（`DeleteStmt.ignore_err`）。
(yyval).item = ast::Item::Bool(true);
}

IndexName:
	{

// C: 		$$ = &ast.NullString{
// C: 			String: "",
// C: 			Empty:  false,
// C: 		}

$$ = ast::Item::Str(String::new());
}
|	Identifier
	{

// C: 		$$ = &ast.NullString{
// C: 			String: $1,
// C: 			Empty:  len($1) == 0,
// C: 		}

let v_name: String = $1;
$$ = ast::Item::Str(v_name);
}

IndexOptionList:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	IndexOptionList IndexOption
	{

// C: 		// Merge the options
// C: 		if $1 == nil {
// C: 			$$ = $2
// C: 		} else {
// C: 			opt1 := $1.(*ast.IndexOption)
// C: 			opt2 := $2.(*ast.IndexOption)
// C: 			if len(opt2.Comment) > 0 {
// C: 				opt1.Comment = opt2.Comment
// C: 			} else if opt2.Tp != 0 {
// C: 				opt1.Tp = opt2.Tp
// C: 			} else if opt2.KeyBlockSize > 0 {
// C: 				opt1.KeyBlockSize = opt2.KeyBlockSize
// C: 			} else if len(opt2.ParserName.O) > 0 {
// C: 				opt1.ParserName = opt2.ParserName
// C: 			} else if opt2.Visibility != ast.IndexVisibilityDefault {
// C: 				opt1.Visibility = opt2.Visibility
// C: 			} else if opt2.PrimaryKeyTp != model.PrimaryKeyTypeDefault {
// C: 				opt1.PrimaryKeyTp = opt2.PrimaryKeyTp
// C: 			} else if opt2.Global {
// C: 				opt1.Global = true
// C: 			}
// C: 			$$ = opt1
// C: 		}

// DDL 片：索引选项（USING/COMMENT/KEY_BLOCK_SIZE/VISIBLE/…）未译——显式拒绝。
yyerror(&@2, "unsupported: index option");
YYERROR();
}

IndexOption:
	"KEY_BLOCK_SIZE" EqOpt LengthNum
	{

// C: 		$$ = &ast.IndexOption{
// C: 			KeyBlockSize: $3.(uint64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	IndexType
	{

// C: 		$$ = &ast.IndexOption{
// C: 			Tp: $1.(model.IndexType),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH" "PARSER" Identifier
	{

// C: 		$$ = &ast.IndexOption{
// C: 			ParserName: model.NewCIStr($3),
// C: 		}
// C: 		yylex.AppendError(yylex.Errorf("The WITH PARASER clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"COMMENT" stringLit
	{

// C: 		$$ = &ast.IndexOption{
// C: 			Comment: $2,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	IndexInvisible
	{

// C: 		$$ = &ast.IndexOption{
// C: 			Visibility: $1.(ast.IndexVisibility),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	WithClustered
	{

// C: 		$$ = &ast.IndexOption{
// C: 			PrimaryKeyTp: $1.(model.PrimaryKeyType),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GLOBAL"
	{

// C: 		$$ = &ast.IndexOption{
// C: 			Global: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCAL"
	{

// C: 		$$ = &ast.IndexOption{
// C: 			Global: false,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*
  See: https://github.com/mysql/mysql-server/blob/8.0/sql/sql_yacc.yy#L7179

  The syntax for defining an index is:

    ... INDEX [index_name] [USING|TYPE] <index_type> ...

  The problem is that whereas USING is a reserved word, TYPE is not. We can
  still handle it if an index name is supplied, i.e.:

    ... INDEX type TYPE <index_type> ...

  here the index's name is unmbiguously 'type', but for this:

    ... INDEX TYPE <index_type> ...

  it's impossible to know what this actually mean - is 'type' the name or the
  type? For this reason we accept the TYPE syntax only if a name is supplied.
*/
IndexNameAndTypeOpt:
	IndexName
	{

// C: 		$$ = []interface{}{$1, nil}

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::Str(s) => ast::Item::Str(s),
    _ => {
        yyerror(&@1, "unsupported: index name");
        YYERROR();
        ast::Item::Str(String::new())
    }
};
}
|	IndexName "USING" IndexTypeName
	{

// C: 		$$ = []interface{}{$1, $3}

// DDL 片：索引类型（USING BTREE/HASH）未译——显式拒绝。
yyerror(&@1, "unsupported: index type (USING)");
YYERROR();
}
|	Identifier "TYPE" IndexTypeName
	{

// C: 		$$ = []interface{}{&ast.NullString{String: $1, Empty: len($1) == 0}, $3}

// DDL 片：索引类型（TYPE）未译——显式拒绝。
yyerror(&@1, "unsupported: index type (TYPE)");
YYERROR();
}

IndexTypeOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	IndexType

IndexType:
	"USING" IndexTypeName
	{

// C: 		$$ = $2

// DDL 剩余片：`USING BTREE|HASH` 直译（`model.IndexType` →
// `Item::IndexType`；`TYPE` 变体未词法化 `TYPE` token，仍显式拒绝）。
let v_it = match yyframe[(2) - 1].take_index_type() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: index type name");
        YYERROR();
        ast::IndexType::Invalid
    }
};
$$ = ast::Item::IndexType(v_it);
}
|	"TYPE" IndexTypeName
	{

// C: 		$$ = $2

// DDL 片：索引类型 TYPE 未译（`TYPE` 未词法化）——显式拒绝。
yyerror(&@1, "unsupported: index type (TYPE)");
YYERROR();
}

IndexTypeName:
	"BTREE"
	{

// C: 		$$ = model.IndexTypeBtree

// DDL 剩余片：`BTREE` → `model.IndexTypeBtree`。
$$ = ast::Item::IndexType(ast::IndexType::Btree);
}
|	"HASH"
	{

// C: 		$$ = model.IndexTypeHash

// DDL 剩余片：`HASH` → `model.IndexTypeHash`。
$$ = ast::Item::IndexType(ast::IndexType::Hash);
}
|	"RTREE"
	{

// C: 		$$ = model.IndexTypeRtree

// DDL 剩余片：`RTREE` 未入本片 `IndexType` 子集——显式拒绝（不静默）。
yyerror(&@1, "unsupported: index type name (RTREE)");
YYERROR();
}
|	"HYPO"
	{

// C: 		$$ = model.IndexTypeHypo

// DDL 剩余片：`HYPO`（TiDB 假想索引）未入本片 `IndexType` 子集——显式
// 拒绝（不静默）。
yyerror(&@1, "unsupported: index type name (HYPO)");
YYERROR();
}
|	"HNSW"
	{

// C: 		$$ = model.IndexTypeHNSW

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

IndexInvisible:
	"VISIBLE"
	{

// C: 		$$ = ast.IndexVisibilityVisible

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INVISIBLE"
	{

// C: 		$$ = ast.IndexVisibilityInvisible

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/**********************************Identifier********************************************/
Identifier:
	identifier
|	UnReservedKeyword
|	NotKeywordToken
|	TiDBKeyword

UnReservedKeyword:
	"GEOMETRY"
|	"LINESTRING"
|	"POLYGON"
|	"MULTIPOINT"
|	"MULTILINESTRING"
|	"MULTIPOLYGON"
|	"GEOMETRYCOLLECTION"
|	"RETURNS"
|	"ACTION"
|	"ADVISE"
|	"ASCII"
|	"APPLY"
|	"ATTRIBUTE"
|	"ATTRIBUTES"
|	"BINDING_CACHE"
|	"STATS_OPTIONS"
|	"STATS_SAMPLE_RATE"
|	"STATS_COL_CHOICE"
|	"STATS_COL_LIST"
|	"AUTO_ID_CACHE"
|	"AUTO_INCREMENT"
|	"AFTER"
|	"ALWAYS"
|	"AVG"
|	"BDR"
|	"BEGIN"
|	"BIT"
|	"BOOL"
|	"BOOLEAN"
|	"BTREE"
|	"BYTE"
|	"CAPTURE"
|	"CAUSAL"
|	"CLEANUP"
|	"CLOSE"
|	"CHAIN"
|	"CHARSET"
|	"COLUMNS"
|	"CONFIG"
|	"SAN"
|	"COMMIT"
|	"COMPACT"
|	"COMPRESSED"
|	"CONSISTENCY"
|	"CONSISTENT"
|	"CURRENT"
|	"DATA"
|	"DATE" %prec lowerThanStringLitToken
|	"DATETIME"
|	"DAY"
|	"DEALLOCATE"
|	"DO"
|	"DUPLICATE"
|	"DYNAMIC"
|	"ENCRYPTION"
|	"END"
|	"ENFORCED"
|	"ENGINE"
|	"ENGINES"
|	"ENUM"
|	"ERROR"
|	"ERRORS"
|	"ESCAPE"
|	"EVOLVE"
|	"EXECUTE"
|	"EXTENDED"
|	"FIELDS"
|	"FILE"
|	"FIRST"
|	"FIXED"
|	"FLUSH"
|	"FOLLOWING"
|	"FORMAT"
|	"FULL"
|	"GENERAL"
|	"GLOBAL"
|	"HASH"
|	"HELP"
|	"HOUR"
|	"INSERT_METHOD"
|	"LESS"
|	"LOCAL"
|	"LAST"
|	"NAMES"
|	"NVARCHAR"
|	"OFFSET"
|	"PACK_KEYS"
|	"PARSER"
|	"PASSWORD" %prec lowerThanEq
|	"PREPARE"
|	"PRE_SPLIT_REGIONS"
|	"PROXY"
|	"QUICK"
|	"REBUILD"
|	"RECOMMEND"
|	"REDUNDANT"
|	"REORGANIZE"
|	"RESOURCE"
|	"RESTART"
|	"ROLE"
|	"ROLLBACK"
|	"ROLLUP"
|	"SESSION"
|	"SIGNED"
|	"SHARD_ROW_ID_BITS"
|	"SHUTDOWN"
|	"SNAPSHOT"
|	"START"
|	"STATUS"
|	"OPEN"
|	"POINT"
|	"SUBPARTITIONS"
|	"SUBPARTITION"
|	"TABLES"
|	"TABLESPACE"
|	"TEXT"
|	"THAN"
|	"TIME" %prec lowerThanStringLitToken
|	"TIMESTAMP" %prec lowerThanStringLitToken
|	"TRACE"
|	"TRANSACTION"
|	"TRUNCATE"
|	"TSO"
|	"UNBOUNDED"
|	"UNKNOWN"
|	"UNSET"
|	"VALUE" %prec lowerThanValueKeyword
|	"WARNINGS"
|	"YEAR"
|	"MODE"
|	"WEEK"
|	"WEIGHT_STRING"
|	"ANY"
|	"SOME"
|	"USER"
|	"IDENTIFIED"
|	"COLLATION"
|	"COMMENT"
|	"AVG_ROW_LENGTH"
|	"CONNECTION"
|	"CHECKSUM"
|	"COMPRESSION"
|	"KEY_BLOCK_SIZE"
|	"MASTER"
|	"MAX_ROWS"
|	"MIN_ROWS"
|	"NATIONAL"
|	"NCHAR"
|	"ROW_FORMAT"
|	"QUARTER"
|	"GRANTS"
|	"TRIGGERS"
|	"DELAY_KEY_WRITE"
|	"ISOLATION"
|	"JSON"
|	"REPEATABLE"
|	"RESPECT"
|	"COMMITTED"
|	"UNCOMMITTED"
|	"ONLY"
|	"SERIAL"
|	"SERIALIZABLE"
|	"LEVEL"
|	"VARIABLES"
|	"SQL_CACHE"
|	"INDEXES"
|	"PROCESSLIST"
|	"SQL_NO_CACHE"
|	"DISABLE"
|	"DISABLED"
|	"ENABLE"
|	"ENABLED"
|	"REVERSE"
|	"PRIVILEGES"
|	"NO"
|	"BINLOG"
|	"FUNCTION"
|	"VIEW"
|	"BINDING"
|	"BINDINGS"
|	"MODIFY"
|	"EVENTS"
|	"PARTITIONS"
|	"NONE"
|	"NULLS"
|	"SUPER"
|	"EXCLUSIVE"
|	"STATS_PERSISTENT"
|	"STATS_AUTO_RECALC"
|	"ROW_COUNT"
|	"COALESCE"
|	"MONTH"
|	"PROCESS"
|	"PROFILE"
|	"PROFILES"
|	"MICROSECOND"
|	"MINUTE"
|	"PLUGINS"
|	"PRECEDING"
|	"QUERY"
|	"QUERIES"
|	"SAVEPOINT"
|	"SECOND"
|	"SEPARATOR"
|	"SHARE"
|	"SHARED"
|	"SLOW"
|	"MAX_CONNECTIONS_PER_HOUR"
|	"MAX_QUERIES_PER_HOUR"
|	"MAX_UPDATES_PER_HOUR"
|	"MAX_USER_CONNECTIONS"
|	"REPLICATION"
|	"CLIENT"
|	"SLAVE"
|	"RELOAD"
|	"TEMPORARY"
|	"ROUTINE"
|	"EVENT"
|	"ALGORITHM"
|	"DEFINER"
|	"INVOKER"
|	"MERGE"
|	"TEMPTABLE"
|	"UNDEFINED"
|	"SECURITY"
|	"CASCADED"
|	"RECOVER"
|	"CIPHER"
|	"SUBJECT"
|	"ISSUER"
|	"X509"
|	"NEVER"
|	"EXPIRE"
|	"ACCOUNT"
|	"INCREMENTAL"
|	"CPU"
|	"MEMBER"
|	"MEMORY"
|	"BLOCK"
|	"IO"
|	"CONTEXT"
|	"SWITCHES"
|	"PAGE"
|	"FAULTS"
|	"IPC"
|	"SWAPS"
|	"SOURCE"
|	"TRADITIONAL"
|	"SQL_BUFFER_RESULT"
|	"DIRECTORY"
|	"HISTOGRAM"
|	"HISTORY"
|	"LIST"
|	"NODEGROUP"
|	"SYSTEM_TIME"
|	"PARTIAL"
|	"SIMPLE"
|	"REMOVE"
|	"PARTITIONING"
|	"STORAGE"
|	"DISK"
|	"STATS_SAMPLE_PAGES"
|	"SECONDARY"
|	"SECONDARY_ENGINE"
|	"SECONDARY_LOAD"
|	"SECONDARY_UNLOAD"
|	"VALIDATION"
|	"WITHOUT"
|	"RTREE"
|	"HYPO"
|	"EXCHANGE"
|	"COLUMN_FORMAT"
|	"REPAIR"
|	"IMPORT"
|	"IMPORTS"
|	"DISCARD"
|	"TABLE_CHECKSUM"
|	"UNICODE"
|	"AUTO_RANDOM"
|	"AUTO_RANDOM_BASE"
|	"SQL_TSI_DAY"
|	"SQL_TSI_HOUR"
|	"SQL_TSI_MINUTE"
|	"SQL_TSI_MONTH"
|	"SQL_TSI_QUARTER"
|	"SQL_TSI_SECOND"
|	"LANGUAGE"
|	"SQL_TSI_WEEK"
|	"SQL_TSI_YEAR"
|	"INVISIBLE"
|	"VISIBLE"
|	"TYPE"
|	"NOWAIT"
|	"INSTANCE"
|	"REPLICA"
|	"LOCATION"
|	"LABELS"
|	"LOGS"
|	"HOSTS"
|	"AGAINST"
|	"EXPANSION"
|	"INCREMENT"
|	"MINVALUE"
|	"NOMAXVALUE"
|	"NOMINVALUE"
|	"NOCACHE"
|	"CACHE"
|	"CYCLE"
|	"NOCYCLE"
|	"SEQUENCE"
|	"MAX_MINUTES"
|	"MAX_IDXNUM"
|	"PER_TABLE"
|	"PER_DB"
|	"NEXT"
|	"NEXTVAL"
|	"LASTVAL"
|	"SETVAL"
|	"AGO"
|	"BACKUP"
|	"BACKUPS"
|	"CONCURRENCY"
|	"MB"
|	"ONLINE"
|	"RATE_LIMIT"
|	"RESTORE"
|	"RESTORES"
|	"SEND_CREDENTIALS_TO_TIKV"
|	"LAST_BACKUP"
|	"CHECKPOINT"
|	"SKIP_SCHEMA_FILES"
|	"STRICT_FORMAT"
|	"BACKEND"
|	"CSV_BACKSLASH_ESCAPE"
|	"CSV_NOT_NULL"
|	"CSV_TRIM_LAST_SEPARATORS"
|	"CSV_DELIMITER"
|	"CSV_HEADER"
|	"CSV_NULL"
|	"CSV_SEPARATOR"
|	"ON_DUPLICATE"
|	"TIKV_IMPORTER"
|	"REPLICAS"
|	"POLICY"
|	"WAIT"
|	"CLIENT_ERRORS_SUMMARY"
|	"BERNOULLI"
|	"SYSTEM"
|	"PERCENT"
|	"PAUSE"
|	"RESUME"
|	"OFF"
|	"OPTIONAL"
|	"REQUIRED"
|	"PURGE"
|	"SKIP"
|	"LOCKED"
|	"CLUSTER"
|	"CLUSTERED"
|	"NONCLUSTERED"
|	"PRESERVE"
|	"TOKEN_ISSUER"
|	"TTL"
|	"TTL_ENABLE"
|	"TTL_JOB_INTERVAL"
|	"FAILED_LOGIN_ATTEMPTS"
|	"PASSWORD_LOCK_TIME"
|	"DIGEST"
|	"REUSE" %prec lowerThanEq
|	"WORK"
|	"RELAY"
|	"CHANNEL"
|	"USER_RESOURCES"
|	"FAST"
|	"CHANGED"
|	"UPGRADE"
|	"EXPORT"
|	"DECLARE"
|	"HANDLER"
|	"FOUND"
|	"CALIBRATE"
|	"WORKLOAD"
|	"TPCC"
|	"OLTP_READ_WRITE"
|	"OLTP_READ_ONLY"
|	"OLTP_WRITE_ONLY"
|	"VECTOR"
|	"TPCH_10"
|	"WITH_SYS_TABLE"
|	"WAIT_TIFLASH_READY"
|	"IGNORE_STATS"
|	"LOAD_STATS"
|	"CHECKSUM_CONCURRENCY"
|	"COMPRESSION_LEVEL"
|	"COMPRESSION_TYPE"
|	"ENCRYPTION_METHOD"
|	"ENCRYPTION_KEYFILE"

TiDBKeyword:
	"ADMIN"
|	"BATCH"
|	"BUCKETS"
|	"BUILTINS"
|	"CANCEL"
|	"CARDINALITY"
|	"CMSKETCH"
|	"COLUMN_STATS_USAGE"
|	"CORRELATION"
|	"DDL"
|	"DEPENDENCY"
|	"DEPTH"
|	"JOBS"
|	"JOB"
|	"NODE_ID"
|	"NODE_STATE"
|	"SAMPLES"
|	"SAMPLERATE"
|	"SESSION_STATES"
|	"STATISTICS"
|	"STATS"
|	"STATS_BUCKETS"
|	"STATS_EXTENDED"
|	"STATS_HEALTHY"
|	"STATS_HISTOGRAMS"
|	"STATS_LOCKED"
|	"STATS_META"
|	"STATS_TOPN"
|	"HISTOGRAMS_IN_FLIGHT"
|	"TIDB"
|	"TIFLASH"
|	"TOPN"
|	"SPLIT"
|	"OPTIMISTIC"
|	"PESSIMISTIC"
|	"WIDTH"
|	"REGIONS"
|	"REGION"
|	"RESET"
|	"DRY"
|	"RUN"

NotKeywordToken:
	"ADDDATE"
|	"APPROX_COUNT_DISTINCT"
|	"APPROX_PERCENTILE"
|	"BIT_AND"
|	"BIT_OR"
|	"BIT_XOR"
|	"BRIEF"
|	"CAST"
|	"COPY"
|	"CURTIME"
|	"CURDATE"
|	"DATE_ADD"
|	"DATE_SUB"
|	"DEFINED"
|	"DOT"
|	"DUMP"
|	"DURATION"
|	"EXTRACT"
|	"END_TIME"
|	"GET_FORMAT"
|	"GROUP_CONCAT"
|	"HNSW"
|	"INPLACE"
|	"INSTANT"
|	"INTERNAL"
|	"LOG"
|	"MIN"
|	"MAX"
|	"NOW"
|	"RECENT"
|	"REPLAYER"
|	"RUNNING"
|	"PLACEMENT"
|	"PLAN"
|	"PLAN_CACHE"
|	"POSITION"
|	"PREDICATE"
|	"S3"
|	"STRICT"
|	"SUBDATE"
|	"SUBSTRING"
|	"SUM"
|	"START_TIME"
|	"STD"
|	"STDDEV"
|	"STDDEV_POP"
|	"STDDEV_SAMP"
|	"STOP"
|	"VARIANCE"
|	"VAR_POP"
|	"VAR_SAMP"
|	"TARGET"
|	"TIMESTAMPADD"
|	"TIMESTAMPDIFF"
|	"TOKUDB_DEFAULT"
|	"TOKUDB_FAST"
|	"TOKUDB_LZMA"
|	"TOKUDB_QUICKLZ"
|	"TOKUDB_SNAPPY"
|	"TOKUDB_SMALL"
|	"TOKUDB_UNCOMPRESSED"
|	"TOKUDB_ZLIB"
|	"TOKUDB_ZSTD"
|	"TOP"
|	"TRIM"
|	"NEXT_ROW_ID"
|	"EXPR_PUSHDOWN_BLACKLIST"
|	"OPT_RULE_BLACKLIST"
|	"BOUND"
|	"EXACT" %prec lowerThanStringLitToken
|	"STALENESS"
|	"STRONG"
|	"FLASHBACK"
|	"JSON_OBJECTAGG"
|	"JSON_ARRAYAGG"
|	"TLS"
|	"FOLLOWER"
|	"FOLLOWERS"
|	"LEADER"
|	"LEARNER"
|	"LEARNERS"
|	"VERBOSE"
|	"TRUE_CARD_COST"
|	"VOTER"
|	"VOTERS"
|	"CONSTRAINTS"
|	"PRIMARY_REGION"
|	"SCHEDULE"
|	"SURVIVAL_PREFERENCES"
|	"LEADER_CONSTRAINTS"
|	"FOLLOWER_CONSTRAINTS"
|	"LEARNER_CONSTRAINTS"
|	"VOTER_CONSTRAINTS"
|	"TIDB_JSON"
|	"IO_READ_BANDWIDTH"
|	"IO_WRITE_BANDWIDTH"
|	"RU_PER_SEC"
|	"PRIORITY"
|	"HIGH"
|	"MEDIUM"
|	"LOW"
|	"BURSTABLE"
|	"BR"
|	"GC_TTL"
|	"METADATA"
|	"START_TS"
|	"UNTIL_TS"
|	"RESTORED_TS"
|	"FULL_BACKUP_STORAGE"
|	"EXEC_ELAPSED"
|	"PROCESSED_KEYS"
|	"RU"
|	"DRYRUN"
|	"COOLDOWN"
|	"SWITCH_GROUP"
|	"WATCH"
|	"SIMILAR"
|	"QUERY_LIMIT"
|	"BACKGROUND"
|	"TASK_TYPES"
|	"UNLIMITED"
|	"UTILIZATION_LIMIT"

/************************************************************************************
 *
 *  Call Statements
 *
 **********************************************************************************/
CallStmt:
	"CALL" ProcedureCall
	{

// C: 		$$ = &ast.CallStmt{
// C: 			Procedure: $2.(*ast.FuncCallExpr),
// C: 		}

let v_proc_expr: ast::Expr = $2;
let v_proc = match v_proc_expr {
    ast::Expr::FuncCallExpr(f) => f,
    _ => { yyerror(&@2, "unsupported: CALL procedure"); YYERROR(); ast::FuncCallExpr::default() }
};
(yyval).statement = ast::Statement::Call(Box::new(ast::CallStmt {
    procedure: v_proc,
    offset: @1.first,
}));
}

ProcedureCall:
	identifier
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			Tp:     ast.FuncCallExprTypeGeneric,
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{},
// C: 		}

let v_name: String = $1;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_name,
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	Identifier '.' Identifier
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			Tp:     ast.FuncCallExprTypeGeneric,
// C: 			Schema: model.NewCIStr($1),
// C: 			FnName: model.NewCIStr($3),
// C: 			Args:   []ast.ExprNode{},
// C: 		}

let v_schema: String = $1;
let v_name: String = $3;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: v_schema,
    fn_name: v_name,
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	identifier '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			Tp:     ast.FuncCallExprTypeGeneric,
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   $3.([]ast.ExprNode),
// C: 		}

let v_name: String = $1;
let v_args = match yyframe[(3) - 1].take_expr_list() {
    Some(l) => l,
    None => { yyerror(&@3, "unsupported: CALL arguments"); YYERROR(); Vec::new() }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_name,
    args: v_args,
    interval_op: false,
    offset: @1.first,
});
}
|	Identifier '.' Identifier '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			Tp:     ast.FuncCallExprTypeGeneric,
// C: 			Schema: model.NewCIStr($1),
// C: 			FnName: model.NewCIStr($3),
// C: 			Args:   $5.([]ast.ExprNode),
// C: 		}

let v_schema: String = $1;
let v_name: String = $3;
let v_args = match yyframe[(5) - 1].take_expr_list() {
    Some(l) => l,
    None => { yyerror(&@5, "unsupported: CALL arguments"); YYERROR(); Vec::new() }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: v_schema,
    fn_name: v_name,
    args: v_args,
    interval_op: false,
    offset: @1.first,
});
}

/************************************************************************************
 *
 *  Insert Statements
 *
 **********************************************************************************/
InsertIntoStmt:
	"INSERT" TableOptimizerHintsOpt PriorityOpt IgnoreOptional IntoOpt TableName PartitionNameListOpt InsertValues OnDuplicateKeyUpdate
	{

// C: 		x := $8.(*ast.InsertStmt)
// C: 		x.Priority = $3.(mysql.PriorityEnum)
// C: 		x.IgnoreErr = $4.(bool)
// C: 		// Wraps many layers here so that it can be processed the same way as select statement.
// C: 		ts := &ast.TableSource{Source: $6.(*ast.TableName)}
// C: 		x.Table = &ast.TableRefsClause{TableRefs: &ast.Join{Left: ts}}
// C: 		if $9 != nil {
// C: 			x.OnDuplicate = $9.([]*ast.Assignment)
// C: 		}
// C: 		if $2 != nil {
// C: 			x.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		x.PartitionNames = $7.([]model.CIStr)
// C: 		$$ = x

// DML 扩展片：`INSERT [INTO] tbl [(cols)] VALUES …` / `… SELECT …`，含
// `IGNORE` 与 `ON DUPLICATE KEY UPDATE`。选项位（$2 hint / $3 priority /
// $7 PARTITION）的非空形态已在各自规则里显式拒绝，这里再做一次防御性校验
// （不静默丢）。DDL 剩余片起 `$3` priority 与 `$7` PARTITION 直译
// （`InsertStmt.priority` / `InsertStmt.partition_names`，与上游动作同位）。
let v_ins_item: ast::Item = $8;
let mut v_ins = match v_ins_item {
    ast::Item::InsertStmt(x) => x,
    _ => {
        yyerror(&@8, "unsupported: INSERT values");
        YYERROR();
        ast::InsertStmt::default()
    }
};
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: INSERT priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
let v_ignore: ast::Item = $4;
match v_ignore {
    ast::Item::Bool(b) => v_ins.ignore_err = b,
    _ => {
        yyerror(&@4, "unsupported: INSERT IGNORE");
        YYERROR();
    }
}
let v_partitions: ast::Item = $7;
let v_partitions = match v_partitions {
    ast::Item::Empty => Vec::new(),
    ast::Item::Strings(p) => p,
    _ => {
        yyerror(&@7, "unsupported: PARTITION selection");
        YYERROR();
        Vec::new()
    }
};
let v_on_duplicate: ast::Item = $9;
match v_on_duplicate {
    ast::Item::Empty => {}
    ast::Item::Assignments(v_assigns) => v_ins.on_duplicate = v_assigns,
    _ => {
        yyerror(&@9, "unsupported: INSERT ... ON DUPLICATE KEY UPDATE");
        YYERROR();
    }
}
let v_tn = match yyframe[(6) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@6, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
v_ins.table = ast::TableRefsClause {
    table_refs: Box::new(ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ast::TableSource {
            source: Box::new(ast::ResultSetNode::TableName(v_tn)),
            as_name: String::new(),
            offset: yyflocs[(6) - 1].first,
            as_col_names: Vec::new(),
            lateral: false,
        }))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: yyflocs[(6) - 1].first,
        explicit_parens: false,
    }),
};
v_ins.priority = v_priority;
v_ins.partition_names = v_partitions;
v_ins.offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::Insert(Box::new(v_ins));
}

IntoOpt:
	{}
|	"INTO"

RowAliasOpt:
	{
$$ = String::new();
}
|	"AS" Identifier
	{
let v_ra_name: String = $2;
$$ = v_ra_name;
}

InsertValues:
	'(' ColumnNameListOpt ')' ValueSym ValuesList RowAliasOpt
	{

// C: 		$$ = &ast.InsertStmt{
// C: 			Columns: $2.([]*ast.ColumnName),
// C: 			Lists:   $5.([][]ast.ExprNode),
// C: 		}

let v_cols = match yyframe[(2) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_lists = match yyframe[(5) - 1].take_expr_lists() {
    Some(l) => l,
    None => {
        yyerror(&@5, "unsupported: values list");
        YYERROR();
        Vec::new()
    }
};
let v_ra_cols: String = $6;
let mut v_ins = ast::InsertStmt::default();
v_ins.columns = Some(v_cols);
v_ins.lists = v_lists;
v_ins.row_alias = v_ra_cols;
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	'(' ColumnNameListOpt ')' SetOprStmt
	{

// C: 		$$ = &ast.InsertStmt{Columns: $2.([]*ast.ColumnName), Select: $4.(ast.ResultSetNode)}

let v_cols = match yyframe[(2) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_stmt: ast::Statement = $4;
let v_sel = match v_stmt {
    ast::Statement::SetOpr(s) => Some(ast::ResultSetNode::SetOpr(s)),
    _ => {
        yyerror(&@4, "unsupported: set operation statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.columns = Some(v_cols);
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	'(' ColumnNameListOpt ')' SelectStmt
	{

// C: 		$$ = &ast.InsertStmt{Columns: $2.([]*ast.ColumnName), Select: $4.(ast.ResultSetNode)}

let v_cols = match yyframe[(2) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_stmt: ast::Statement = $4;
let v_sel = match v_stmt {
    ast::Statement::Select(s) => Some(ast::ResultSetNode::Select(s)),
    _ => {
        yyerror(&@4, "unsupported: select statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.columns = Some(v_cols);
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	'(' ColumnNameListOpt ')' SelectStmtWithClause
	{

// C: 		$$ = &ast.InsertStmt{Columns: $2.([]*ast.ColumnName), Select: $4.(ast.ResultSetNode)}

let v_cols = match yyframe[(2) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_stmt: ast::Statement = $4;
let v_sel = match v_stmt {
    ast::Statement::Select(s) => Some(ast::ResultSetNode::Select(s)),
    ast::Statement::SetOpr(s) => Some(ast::ResultSetNode::SetOpr(s)),
    _ => {
        yyerror(&@4, "unsupported: WITH select statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.columns = Some(v_cols);
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	'(' ColumnNameListOpt ')' SubSelect
	{

// C: 		var sel ast.ResultSetNode
// C: 		switch x := $4.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = &ast.InsertStmt{Columns: $2.([]*ast.ColumnName), Select: sel}

let v_cols = match yyframe[(2) - 1].take_column_names() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_sub: ast::Expr = $4;
let v_sel = match v_sub {
    ast::Expr::SubqueryExpr(sub) => match *sub.query {
        ast::ResultSetNode::Select(mut s) => {
            s.is_in_braces = true;
            Some(ast::ResultSetNode::Select(s))
        }
        ast::ResultSetNode::SetOpr(mut s) => {
            s.is_in_braces = true;
            Some(ast::ResultSetNode::SetOpr(s))
        }
        _ => {
            yyerror(&@4, "unsupported: subquery expression");
            YYERROR();
            None
        }
    },
    _ => {
        yyerror(&@4, "unsupported: subquery expression");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.columns = Some(v_cols);
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	ValueSym ValuesList RowAliasOpt %prec insertValues
	{

// C: 		$$ = &ast.InsertStmt{Lists: $2.([][]ast.ExprNode)}

let v_lists = match yyframe[(2) - 1].take_expr_lists() {
    Some(l) => l,
    None => {
        yyerror(&@2, "unsupported: values list");
        YYERROR();
        Vec::new()
    }
};
let v_ra_plain: String = $3;
let mut v_ins = ast::InsertStmt::default();
v_ins.lists = v_lists;
v_ins.row_alias = v_ra_plain;
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	SetOprStmt
	{

// C: 		$$ = &ast.InsertStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
let v_sel = match v_stmt {
    ast::Statement::SetOpr(s) => Some(ast::ResultSetNode::SetOpr(s)),
    _ => {
        yyerror(&@1, "unsupported: set operation statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	SelectStmt
	{

// C: 		$$ = &ast.InsertStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
let v_sel = match v_stmt {
    ast::Statement::Select(s) => Some(ast::ResultSetNode::Select(s)),
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	SelectStmtWithClause
	{

// C: 		$$ = &ast.InsertStmt{Select: $1.(ast.ResultSetNode)}

let v_stmt: ast::Statement = $1;
let v_sel = match v_stmt {
    ast::Statement::Select(s) => Some(ast::ResultSetNode::Select(s)),
    ast::Statement::SetOpr(s) => Some(ast::ResultSetNode::SetOpr(s)),
    _ => {
        yyerror(&@1, "unsupported: WITH select statement");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	SubSelect
	{

// C: 		var sel ast.ResultSetNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = &ast.InsertStmt{Select: sel}

let v_sub: ast::Expr = $1;
let v_sel = match v_sub {
    ast::Expr::SubqueryExpr(sub) => match *sub.query {
        ast::ResultSetNode::Select(mut s) => {
            s.is_in_braces = true;
            Some(ast::ResultSetNode::Select(s))
        }
        ast::ResultSetNode::SetOpr(mut s) => {
            s.is_in_braces = true;
            Some(ast::ResultSetNode::SetOpr(s))
        }
        _ => {
            yyerror(&@1, "unsupported: subquery expression");
            YYERROR();
            None
        }
    },
    _ => {
        yyerror(&@1, "unsupported: subquery expression");
        YYERROR();
        None
    }
};
let mut v_ins = ast::InsertStmt::default();
v_ins.select = v_sel.map(Box::new);
(yyval).item = ast::Item::InsertStmt(v_ins);
}
|	"SET" ColumnSetValueList
	{

// C: 		$$ = $2.(*ast.InsertStmt)

// DML/查询杂项片：`INSERT … SET col = expr, …` 直译。`ColumnSetValueList`
// 已构造 `Columns`/单行 `Lists`/`Setlist=true`，这里只做载荷校验与置位
// （不静默改写成 VALUES）。
let v_set_item: ast::Item = $2;
match v_set_item {
    ast::Item::InsertStmt(mut v_ins) => {
        v_ins.setlist = true;
        (yyval).item = ast::Item::InsertStmt(v_ins);
    }
    _ => {
        yyerror(&@2, "unsupported: INSERT ... SET");
        YYERROR();
    }
}
}

ValueSym:
	"VALUE"
|	"VALUES"

ValuesList:
	RowValue
	{

// C: 		$$ = [][]ast.ExprNode{$1.([]ast.ExprNode)}

let v_row = match yyframe[(1) - 1].take_expr_list() {
    Some(r) => r,
    None => {
        yyerror(&@1, "unsupported: values row");
        YYERROR();
        Vec::new()
    }
};
(yyval).item = ast::Item::ExprLists(vec![v_row]);
}
|	ValuesList ',' RowValue
	{

// C: 		$$ = append($1.([][]ast.ExprNode), $3.([]ast.ExprNode))

let mut v_lists = match yyframe[(1) - 1].take_expr_lists() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: values list");
        YYERROR();
        Vec::new()
    }
};
let v_row_item: ast::Item = $3;
match v_row_item {
    ast::Item::ExprList(r) => v_lists.push(r),
    _ => {
        yyerror(&@3, "unsupported: values row");
        YYERROR();
    }
}
(yyval).item = ast::Item::ExprLists(v_lists);
}

RowValue:
	'(' ValuesOpt ')'
	{

// C: 		$$ = $2

let v_row: ast::Item = $2;
(yyval).item = v_row;
}

ValuesOpt:
	{

// C: 		$$ = []ast.ExprNode{}

(yyval).item = ast::Item::ExprList(Vec::new());
}
|	Values

Values:
	Values ',' ExprOrDefault
	{

// C: 		$$ = append($1.([]ast.ExprNode), $3)

let mut v_list = match yyframe[(1) - 1].take_expr_list() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_expr: ast::Expr = $3;
v_list.push(v_expr);
(yyval).item = ast::Item::ExprList(v_list);
}
|	ExprOrDefault
	{

// C: 		$$ = []ast.ExprNode{$1}

let v_expr: ast::Expr = $1;
(yyval).item = ast::Item::ExprList(vec![v_expr]);
}

ExprOrDefault:
	Expression
|	"DEFAULT"
	{

// C: 		$$ = &ast.DefaultExpr{}

// DDL 剩余片：`VALUES (DEFAULT)` / `INSERT … SET col = DEFAULT` /
// `SET @@x = DEFAULT` 的 DEFAULT 值标记直译为 `ast.DefaultExpr{Name: nil}`
// （canonical 恒输出 `DEFAULT`，无名形态可再解析同构）。带列名的
// `DEFAULT(col)` 走 FunctionCallNonKeyword 的独立拒绝臂。
$$ = ast::Expr::DefaultExpr(ast::DefaultExpr {
    name: None,
    offset: @1.first,
});
}

ColumnSetValueList:
	ColumnName EqOrAssignmentEq ExprOrDefault
	{

// C: 		$$ = &ast.InsertStmt{
// C: 			Columns: []*ast.ColumnName{$1.(*ast.ColumnName)},
// C: 			Lists:   [][]ast.ExprNode{{$3.(ast.ExprNode)}},
// C: 			Setlist: true,
// C: 		}

// DML/查询杂项片：`INSERT/REPLACE … SET col = expr` 直译。AST 与上游同形：
// `Columns` 是左值清单、`Lists` 恒为单行、`Setlist = true`（canonical
// unparse 据此输出 `SET` 而不是 `VALUES`）。
let v_csv_col = match yyframe[(1) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@1, "unsupported: SET column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_csv_expr: ast::Expr = $3;
let mut v_csv_ins = ast::InsertStmt::default();
v_csv_ins.columns = Some(vec![v_csv_col]);
v_csv_ins.lists = vec![vec![v_csv_expr]];
v_csv_ins.setlist = true;
(yyval).item = ast::Item::InsertStmt(v_csv_ins);
}
|	ColumnSetValueList ',' ColumnName EqOrAssignmentEq ExprOrDefault
	{

// C: 		ins := $1.(*ast.InsertStmt)
// C: 		ins.Columns = append(ins.Columns, $3.(*ast.ColumnName))
// C: 		ins.Lists[0] = append(ins.Lists[0], $5.(ast.ExprNode))
// C: 		$$ = ins

let v_csv_list_item: ast::Item = $1;
let mut v_csv_ins = match v_csv_list_item {
    ast::Item::InsertStmt(x) => x,
    _ => {
        yyerror(&@1, "unsupported: INSERT ... SET list");
        YYERROR();
        ast::InsertStmt::default()
    }
};
let v_csv_col = match yyframe[(3) - 1].take_column_name() {
    Some(c) => c,
    None => {
        yyerror(&@3, "unsupported: SET column name");
        YYERROR();
        ast::ColumnName::default()
    }
};
let v_csv_expr: ast::Expr = $5;
match v_csv_ins.columns.as_mut() {
    Some(cols) => cols.push(v_csv_col),
    None => {
        yyerror(&@3, "unsupported: INSERT ... SET column list");
        YYERROR();
    }
}
match v_csv_ins.lists.first_mut() {
    Some(v_csv_row) => v_csv_row.push(v_csv_expr),
    None => {
        yyerror(&@5, "unsupported: INSERT ... SET value list");
        YYERROR();
    }
}
(yyval).item = ast::Item::InsertStmt(v_csv_ins);
}

/*
 * ON DUPLICATE KEY UPDATE col_name=expr [, col_name=expr] ...
 * See https://dev.mysql.com/doc/refman/5.7/en/insert-on-duplicate.html
 */
OnDuplicateKeyUpdate:
	{

// C: 		$$ = nil

(yyval).item = ast::Item::Empty;
}
|	"ON" "DUPLICATE" "KEY" "UPDATE" AssignmentList
	{

// C: 		$$ = $5

// DML 扩展片：直译 `ON DUPLICATE KEY UPDATE`（`InsertStmt.OnDuplicate`）。
let v_assigns_item: ast::Item = $5;
$$ = match v_assigns_item {
    ast::Item::Assignments(_) => v_assigns_item,
    _ => {
        yyerror(&@5, "unsupported: ON DUPLICATE KEY UPDATE assignment list");
        YYERROR();
        ast::Item::Empty
    }
};
}

/************************************************************************************
 *  Replace Statements
 *  See https://dev.mysql.com/doc/refman/5.7/en/replace.html
 *
 **********************************************************************************/
ReplaceIntoStmt:
	"REPLACE" TableOptimizerHintsOpt PriorityOpt IntoOpt TableName PartitionNameListOpt InsertValues
	{

// C: 		x := $7.(*ast.InsertStmt)
// C: 		if $2 != nil {
// C: 			x.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		x.IsReplace = true
// C: 		x.Priority = $3.(mysql.PriorityEnum)
// C: 		ts := &ast.TableSource{Source: $5.(*ast.TableName)}
// C: 		x.Table = &ast.TableRefsClause{TableRefs: &ast.Join{Left: ts}}
// C: 		x.PartitionNames = $6.([]model.CIStr)
// C: 		$$ = x

// DML 扩展片：直译 `REPLACE [INTO] tbl [(cols)] VALUES … / SELECT …`。
// `InsertStmt.IsReplace` 置位；hint 的非空形态已在各自规则里显式拒绝。
// DDL 剩余片起 `$3` priority 与 `$6` PARTITION 直译
// （`InsertStmt.priority` / `InsertStmt.partition_names`）。
let v_ins_item: ast::Item = $7;
let mut v_ins = match v_ins_item {
    ast::Item::InsertStmt(x) => x,
    _ => {
        yyerror(&@7, "unsupported: REPLACE values");
        YYERROR();
        ast::InsertStmt::default()
    }
};
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: REPLACE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 REPLACE 只接受 LOW_PRIORITY/DELAYED
    // （HIGH_PRIORITY 为 1064；IGNORE 语法本身无产生式）。
    yyerror(&@3, "syntax error: REPLACE does not support HIGH_PRIORITY");
    YYERROR();
}
let v_partitions: ast::Item = $6;
let v_partitions = match v_partitions {
    ast::Item::Empty => Vec::new(),
    ast::Item::Strings(p) => p,
    _ => {
        yyerror(&@6, "unsupported: PARTITION selection");
        YYERROR();
        Vec::new()
    }
};
let v_tn = match yyframe[(5) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
v_ins.table = ast::TableRefsClause {
    table_refs: Box::new(ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ast::TableSource {
            source: Box::new(ast::ResultSetNode::TableName(v_tn)),
            as_name: String::new(),
            offset: yyflocs[(5) - 1].first,
            as_col_names: Vec::new(),
            lateral: false,
        }))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: yyflocs[(5) - 1].first,
        explicit_parens: false,
    }),
};
v_ins.is_replace = true;
v_ins.priority = v_priority;
v_ins.partition_names = v_partitions;
v_ins.offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::Insert(Box::new(v_ins));
}

Literal:
	"FALSE"
	{


// C: 		$$ = ast.NewValueExpr(false, parser.charset, parser.collation)

// 上游：ast.NewValueExpr(false, ...)
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Bool(false),
    offset: @1.first,
});
}
|	"NULL"
	{


// C: 		$$ = ast.NewValueExpr(nil, parser.charset, parser.collation)

// 上游：ast.NewValueExpr(nil, ...)
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Null,
    offset: @1.first,
});
}
|	"TRUE"
	{


// C: 		$$ = ast.NewValueExpr(true, parser.charset, parser.collation)

// 上游：ast.NewValueExpr(true, ...)
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Bool(true),
    offset: @1.first,
});
}
|	floatLit
	{


// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

let lit: ast::Item = $1;
$$ = match lit {
    ast::Item::Float(f) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Float(f),
        offset: @1.first,
    }),
    _ => {
        yyerror(&@1, "unsupported: float literal");
        YYERROR();
        ast::Expr::Empty
    }
};
}
|	decLit
	{


// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

let lit: ast::Item = $1;
$$ = match lit {
    ast::Item::Decimal(d) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Decimal(d),
        offset: @1.first,
    }),
    _ => {
        yyerror(&@1, "unsupported: decimal literal");
        YYERROR();
        ast::Expr::Empty
    }
};
}
|	intLit
	{


// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

let lit: ast::Item = $1;
$$ = match lit {
    ast::Item::Int(i) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Int(i),
        offset: @1.first,
    }),
    ast::Item::BigInt(b) => ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::BigInt(b),
        offset: @1.first,
    }),
    _ => {
        yyerror(&@1, "unsupported: integer literal");
        YYERROR();
        ast::Expr::Empty
    }
};
}
|	StringLiteral %prec lowerThanStringLitToken
|	"UNDERSCORE_CHARSET" stringLit
	{


// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/charset-literal.html
// C: 		co, err := charset.GetDefaultCollationLegacy($1)
// C: 		if err != nil {
// C: 			yylex.AppendError(ast.ErrUnknownCharacterSet.GenWithStack("Unsupported character introducer: '%-.64s'", $1))
// C: 			return 1
// C: 		}
// C: 		expr := ast.NewValueExpr($2, $1, co)
// C: 		tp := expr.GetType()
// C: 		tp.SetCharset($1)
// C: 		tp.SetCollate(co)
// C: 		tp.AddFlag(mysql.UnderScoreCharsetFlag)
// C: 		if tp.GetCollate() == charset.CollationBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = expr

// 片 41：`_charset'…'` 字符集 introducer（词法器仅对已知字符集产出
// `underscoreCS`）。AST 用 `Value::Introduced` 保留 introducer + 内层值，
// canonical 重建 `_charset'…'`。
let v_ucs_str_cs: String = $1;
let v_ucs_str_val: String = $2;
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Introduced {
        charset: v_ucs_str_cs,
        value: Box::new(ast::Value::Str(v_ucs_str_val)),
    },
    offset: @1.first,
});
}
|	hexLit
	{


// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

// DML/查询杂项片：`0x…` / `X'…'` 十六进制字面量（`hexLit` 载荷 =
// `ast.BinaryLiteral`，词法器已规范化为大写数字串）。AST 用
// `Value::Hex` 承载，canonical unparse 统一输出 `0x<digits>`。
let v_hex_item: ast::Item = $1;
match v_hex_item {
    ast::Item::BinaryLiteral(digits) => {
        (yyval).expr = ast::Expr::ValueExpr(ast::ValueExpr {
            value: ast::Value::Hex(digits),
            offset: @1.first,
        });
    }
    _ => {
        yyerror(&@1, "unsupported: hexadecimal literal");
        YYERROR();
    }
}
}
|	bitLit
	{


// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: bit literal");
  YYERROR();
}
|	"UNDERSCORE_CHARSET" hexLit
	{


// C: 		co, err := charset.GetDefaultCollationLegacy($1)
// C: 		if err != nil {
// C: 			yylex.AppendError(ast.ErrUnknownCharacterSet.GenWithStack("Unsupported character introducer: '%-.64s'", $1))
// C: 			return 1
// C: 		}
// C: 		expr := ast.NewValueExpr($2, $1, co)
// C: 		tp := expr.GetType()
// C: 		tp.SetCharset($1)
// C: 		tp.SetCollate(co)
// C: 		tp.AddFlag(mysql.UnderScoreCharsetFlag)
// C: 		if tp.GetCollate() == charset.CollationBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = expr

// 片 41：`_charset x'…'` / `_charset 0x…` 字符集 introducer 十六进制字面量。
let v_ucs_hex_cs: String = $1;
let v_ucs_hex_item: ast::Item = $2;
let v_ucs_hex_val = match v_ucs_hex_item {
    ast::Item::BinaryLiteral(d) => d,
    _ => {
        yyerror(&@2, "unsupported: hexadecimal literal");
        YYERROR();
        String::new()
    }
};
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Introduced {
        charset: v_ucs_hex_cs,
        value: Box::new(ast::Value::Hex(v_ucs_hex_val)),
    },
    offset: @1.first,
});
}
|	"UNDERSCORE_CHARSET" bitLit
	{


// C: 		co, err := charset.GetDefaultCollationLegacy($1)
// C: 		if err != nil {
// C: 			yylex.AppendError(ast.ErrUnknownCharacterSet.GenWithStack("Unsupported character introducer: '%-.64s'", $1))
// C: 			return 1
// C: 		}
// C: 		expr := ast.NewValueExpr($2, $1, co)
// C: 		tp := expr.GetType()
// C: 		tp.SetCharset($1)
// C: 		tp.SetCollate(co)
// C: 		tp.AddFlag(mysql.UnderScoreCharsetFlag)
// C: 		if tp.GetCollate() == charset.CollationBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = expr

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: character set introducer bit literal");
  YYERROR();
}

StringLiteral:
	stringLit
	{


// C: 		expr := ast.NewValueExpr($1, parser.charset, parser.collation)
// C: 		$$ = expr

let s: String = $1;
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Str(s),
    offset: @1.first,
});
}
|	StringLiteral stringLit
	{


// C: 		valExpr := $1.(ast.ValueExpr)
// C: 		strLit := valExpr.GetString()
// C: 		expr := ast.NewValueExpr(strLit+$2, parser.charset, parser.collation)
// C: 		// Fix #4239, use first string literal as projection name.
// C: 		if valExpr.GetProjectionOffset() >= 0 {
// C: 			expr.SetProjectionOffset(valExpr.GetProjectionOffset())
// C: 		} else {
// C: 			expr.SetProjectionOffset(len(strLit))
// C: 		}
// C: 		$$ = expr

// 上游：相邻字符串字面量拼接（保留首个字面量的 projection offset 语义
// 未建模；见 docs 偏差）。
let prev: ast::Expr = $1;
let s: String = $2;
$$ = match prev {
    ast::Expr::ValueExpr(mut v) => {
        let mut combined = match v.value {
            ast::Value::Str(t) => t,
            _ => String::new(),
        };
        combined.push_str(&s);
        v.value = ast::Value::Str(combined);
        ast::Expr::ValueExpr(v)
    }
    _ => {
        yyerror(&@1, "unsupported: string literal concatenation");
        YYERROR();
        ast::Expr::Empty
    }
};
}

AlterOrderList:
	AlterOrderItem
	{

// C: 		$$ = []*ast.AlterOrderItem{$1.(*ast.AlterOrderItem)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	AlterOrderList ',' AlterOrderItem
	{

// C: 		$$ = append($1.([]*ast.AlterOrderItem), $3.(*ast.AlterOrderItem))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterOrderItem:
	ColumnName OptOrder
	{

// C: 		$$ = &ast.AlterOrderItem{Column: $1.(*ast.ColumnName), Desc: $2.(bool)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OrderBy:
	"ORDER" "BY" ByList
	{

// C: 		$$ = &ast.OrderByClause{Items: $3.([]*ast.ByItem)}

let v_items = match yyframe[(3) - 1].take_by_items() {
    Some(items) => items,
    None => {
        yyerror(&@3, "unsupported: ORDER BY item list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::OrderByClause(ast::OrderByClause { items: v_items, pos: @1.first });
}

ByList:
	ByItem
	{

// C: 		$$ = []*ast.ByItem{$1.(*ast.ByItem)}

let v_item: ast::Item = $1;
let v_by = match v_item {
    ast::Item::ByItem(item) => item,
    _ => {
        yyerror(&@1, "unsupported: ORDER BY item");
        YYERROR();
        ast::ByItem::new(ast::Expr::Empty, false, true, @1.first)
    }
};
$$ = ast::Item::ByItems(vec![v_by]);
}
|	ByList ',' ByItem
	{

// C: 		$$ = append($1.([]*ast.ByItem), $3.(*ast.ByItem))

let mut v_items = match yyframe[(1) - 1].take_by_items() {
    Some(items) => items,
    None => {
        yyerror(&@1, "unsupported: ORDER BY item list");
        YYERROR();
        Vec::new()
    }
};
let v_item: ast::Item = $3;
match v_item {
    ast::Item::ByItem(item) => v_items.push(item),
    _ => {
        yyerror(&@3, "unsupported: ORDER BY item");
        YYERROR();
    }
}
$$ = ast::Item::ByItems(v_items);
}

ByItem:
	Expression
	{

// C: 		expr := $1
// C: 		valueExpr, ok := expr.(ast.ValueExpr)
// C: 		if ok {
// C: 			position, isPosition := valueExpr.GetValue().(int64)
// C: 			if isPosition {
// C: 				expr = &ast.PositionExpr{N: int(position)}
// C: 			}
// C: 		}
// C: 		$$ = &ast.ByItem{Expr: expr, NullOrder: true}

// 上游：整数字面量改写为 `PositionExpr`（见 ast::ByItem::new）。
let v_expr: ast::Expr = $1;
$$ = ast::Item::ByItem(ast::ByItem::new(v_expr, false, true, @1.first));
}
|	Expression Order
	{

// C: 		expr := $1
// C: 		valueExpr, ok := expr.(ast.ValueExpr)
// C: 		if ok {
// C: 			position, isPosition := valueExpr.GetValue().(int64)
// C: 			if isPosition {
// C: 				expr = &ast.PositionExpr{N: int(position)}
// C: 			}
// C: 		}
// C: 		$$ = &ast.ByItem{Expr: expr, Desc: $2.(bool)}

let v_expr: ast::Expr = $1;
let v_desc = match yyframe[(2) - 1].take_bool() {
    Some(d) => d,
    None => {
        yyerror(&@2, "unsupported: ORDER BY direction");
        YYERROR();
        false
    }
};
// 显式 ASC/DESC 时上游不置 NullOrder（= false）。
$$ = ast::Item::ByItem(ast::ByItem::new(v_expr, v_desc, false, @1.first));
}

Order:
	"ASC"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"DESC"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

OptOrder:
	/* EMPTY */
	{

// C: 		$$ = false // ASC by default

$$ = ast::Item::Bool(false);
}
|	"ASC"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"DESC"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

OrderByOptional:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	OrderBy
	{

// C: 上游由 SelectStmt 的 `st.OrderBy = $4.(*ast.OrderByClause)` 接线。
let v_ob_item: ast::Item = $1;
$$ = v_ob_item;
}

BitExpr:
	BitExpr '|' BitExpr %prec '|'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Or, L: $1, R: $3}

// 算术补全片：位或（优先级低于比较、高于 `&`，`%left '|'` 声明裁决）；
// offset 取 L 起点（与既有算术一致）。
let v_bor_l: ast::Expr = $1;
let v_bor_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Or,
    l: Box::new(v_bor_l),
    r: Box::new(v_bor_r),
    offset: @1.first,
});
}
|	BitExpr '&' BitExpr %prec '&'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.And, L: $1, R: $3}

// 算术补全片：位与（高于 `|`，低于移位）。`and`/`andand` 是 `AND` 逻辑与。
let v_band_l: ast::Expr = $1;
let v_band_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::And,
    l: Box::new(v_band_l),
    r: Box::new(v_band_r),
    offset: @1.first,
});
}
|	BitExpr "<<" BitExpr %prec lsh
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.LeftShift, L: $1, R: $3}

// 算术补全片：左移（`%left rsh lsh`，高于 `&`）。
let v_lsh_l: ast::Expr = $1;
let v_lsh_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::LeftShift,
    l: Box::new(v_lsh_l),
    r: Box::new(v_lsh_r),
    offset: @1.first,
});
}
|	BitExpr ">>" BitExpr %prec rsh
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.RightShift, L: $1, R: $3}

// 算术补全片：右移（与 `<<` 同级、左结合）。
let v_rsh_l: ast::Expr = $1;
let v_rsh_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::RightShift,
    l: Box::new(v_rsh_l),
    r: Box::new(v_rsh_r),
    offset: @1.first,
});
}
|	BitExpr '+' BitExpr %prec '+'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Plus, L: $1, R: $3}

// 算术片：上游同款 BinaryOperationExpr；offset 取 L 起点（与比较/逻辑一致）。
let v_add_l: ast::Expr = $1;
let v_add_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Plus,
    l: Box::new(v_add_l),
    r: Box::new(v_add_r),
    offset: @1.first,
});
}
|	BitExpr '-' BitExpr %prec '-'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Minus, L: $1, R: $3}

// 算术片：`-` 左结合，优先级由 `%left '-' '+'` 声明裁决。
let v_sub_l: ast::Expr = $1;
let v_sub_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Minus,
    l: Box::new(v_sub_l),
    r: Box::new(v_sub_r),
    offset: @1.first,
});
}
|	BitExpr '+' "INTERVAL" Expression TimeUnit %prec '+'
	{


// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr("DATE_ADD"),
// C: 			Args: []ast.ExprNode{
// C: 				$1,
// C: 				$4,
// C: 				&ast.TimeUnitExpr{Unit: $5.(ast.TimeUnitType)},
// C: 			},
// C: 		}

// 算术补全片：`expr + INTERVAL n unit` → DATE_ADD 三实参（时间单位为
// TimeUnitExpr 实参）；offset 取表达式起点（无函数名可取）。canonical
// unparse 按 `+ INTERVAL` 拼写重建，再解析同构。
let v_dadd_date: ast::Expr = $1;
let v_dadd_amount: ast::Expr = $4;
let v_dadd_unit = match yyframe[(5) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@5, "unsupported: time unit");
        YYERROR();
        ast::TimeUnit::Day
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: String::from("DATE_ADD"),
    args: vec![
        v_dadd_date,
        v_dadd_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: v_dadd_unit }),
    ],
    offset: @1.first,
    interval_op: true,
});
}
|	BitExpr '-' "INTERVAL" Expression TimeUnit %prec '+'
	{


// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr("DATE_SUB"),
// C: 			Args: []ast.ExprNode{
// C: 				$1,
// C: 				$4,
// C: 				&ast.TimeUnitExpr{Unit: $5.(ast.TimeUnitType)},
// C: 			},
// C: 		}

// 算术补全片：`expr - INTERVAL n unit` → DATE_SUB，同上加臂。
let v_dsub_date: ast::Expr = $1;
let v_dsub_amount: ast::Expr = $4;
let v_dsub_unit = match yyframe[(5) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@5, "unsupported: time unit");
        YYERROR();
        ast::TimeUnit::Day
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: String::from("DATE_SUB"),
    args: vec![
        v_dsub_date,
        v_dsub_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: v_dsub_unit }),
    ],
    offset: @1.first,
    interval_op: true,
});
}
|	"INTERVAL" Expression TimeUnit '+' BitExpr %prec '+'
	{


// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr("DATE_ADD"),
// C: 			Args: []ast.ExprNode{
// C: 				$5,
// C: 				$2,
// C: 				&ast.TimeUnitExpr{Unit: $3.(ast.TimeUnitType)},
// C: 		},
// C: 		}

// 算术补全片：`INTERVAL n unit + expr`（反序拼写）→ 同一 DATE_ADD 节点
// （上游把日期表达式排首位），与 `expr + INTERVAL n unit` 同构。
let v_rint_amount: ast::Expr = $2;
let v_rint_unit = match yyframe[(3) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@3, "unsupported: time unit");
        YYERROR();
        ast::TimeUnit::Day
    }
};
let v_rint_date: ast::Expr = $5;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: String::from("DATE_ADD"),
    args: vec![
        v_rint_date,
        v_rint_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: v_rint_unit }),
    ],
    offset: @1.first,
    interval_op: true,
});
}
|	BitExpr '*' BitExpr %prec '*'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Mul, L: $1, R: $3}

// 算术片：`*` 优先级高于 '+'/'-'（`%left '*' '/' '%' div mod`）。
let v_mul_l: ast::Expr = $1;
let v_mul_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Mul,
    l: Box::new(v_mul_l),
    r: Box::new(v_mul_r),
    offset: @1.first,
});
}
|	BitExpr '/' BitExpr %prec '/'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Div, L: $1, R: $3}

// 算术片：opcode.Div（普通除法，与 MySQL 一致；`DIV` 整除法自算术补全片
// 起直译为 IntDiv）。
let v_div_l: ast::Expr = $1;
let v_div_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Div,
    l: Box::new(v_div_l),
    r: Box::new(v_div_r),
    offset: @1.first,
});
}
|	BitExpr '%' BitExpr %prec '%'
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Mod, L: $1, R: $3}

// 算术片：`%` 与 `MOD` 上游同值（opcode.Mod）；两种拼写同一节点，
// canonical 输出 `%`。
let v_mod_l: ast::Expr = $1;
let v_mod_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Mod,
    l: Box::new(v_mod_l),
    r: Box::new(v_mod_r),
    offset: @1.first,
});
}
|	BitExpr "DIV" BitExpr %prec div
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.IntDiv, L: $1, R: $3}

// 算术补全片：`DIV`（整数除法；`div` 是 MySQL 保留字 token）。canonical
// 输出 `DIV` 拼写。
let v_idiv_l: ast::Expr = $1;
let v_idiv_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::IntDiv,
    l: Box::new(v_idiv_l),
    r: Box::new(v_idiv_r),
    offset: @1.first,
});
}
|	BitExpr "MOD" BitExpr %prec mod
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Mod, L: $1, R: $3}

// 算术补全片：`MOD` 与 `%` 上游同值（opcode.Mod），canonical 输出 `%`
// （与 `MOD(a, b)` 函数形态的规范化一致）。
let v_bmod_l: ast::Expr = $1;
let v_bmod_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Mod,
    l: Box::new(v_bmod_l),
    r: Box::new(v_bmod_r),
    offset: @1.first,
});
}
|	BitExpr '^' BitExpr
	{


// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Xor, L: $1, R: $3}

// 算术补全片：位异或（`%left '^'`，高于 `*`/`/`；与逻辑 `XOR` 的
// `Op::LogicXor` 区分）。
let v_bxor_l: ast::Expr = $1;
let v_bxor_r: ast::Expr = $3;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Xor,
    l: Box::new(v_bxor_l),
    r: Box::new(v_bxor_r),
    offset: @1.first,
});
}
|	SimpleExpr

SimpleIdent:
	Identifier
	{


// C: 		$$ = &ast.ColumnNameExpr{Name: &ast.ColumnName{
// C: 			Name: model.NewCIStr($1),
// C: 		}}

let name: String = $1;
$$ = ast::Expr::ColumnNameExpr(ast::ColumnNameExpr {
    name: ast::ColumnName { schema: String::new(), table: String::new(), name },
    offset: @1.first,
});
}
|	Identifier '.' Identifier
	{


// C: 		$$ = &ast.ColumnNameExpr{Name: &ast.ColumnName{
// C: 			Table: model.NewCIStr($1),
// C: 			Name:  model.NewCIStr($3),
// C: 		}}

let table: String = $1;
let name: String = $3;
$$ = ast::Expr::ColumnNameExpr(ast::ColumnNameExpr {
    name: ast::ColumnName { schema: String::new(), table, name },
    offset: @1.first,
});
}
|	Identifier '.' Identifier '.' Identifier
	{


// C: 		$$ = &ast.ColumnNameExpr{Name: &ast.ColumnName{
// C: 			Schema: model.NewCIStr($1),
// C: 			Table:  model.NewCIStr($3),
// C: 			Name:   model.NewCIStr($5),
// C: 		}}

let schema: String = $1;
let table: String = $3;
let name: String = $5;
$$ = ast::Expr::ColumnNameExpr(ast::ColumnNameExpr {
    name: ast::ColumnName { schema, table, name },
    offset: @1.first,
});
}

SimpleExpr:
	SimpleIdent
|	FunctionCallKeyword
	{

// CASE/CAST 片：类型化字面量（`DATE '…'` / `TIME '…'` / `TIMESTAMP '…'`）
// 由 FunctionCallKeyword 构造 FuncCallExpr；其余关键字函数臂仍是桩
// （`Expr::Empty`），这里显式拒绝，不静默当普通函数。
let v_kw_fn_expr: ast::Expr = $1;
if matches!(v_kw_fn_expr, ast::Expr::Empty) {
    yyerror(&@1, "unsupported: function call (keyword)");
    YYERROR();
}
$$ = v_kw_fn_expr;
}
|	FunctionCallNonKeyword
	{

// 片 38：日期函数族（DATE_ADD/DATE_SUB/ADDDATE/SUBDATE）已直译；其余
// FunctionCallNonKeyword 臂仍是 Empty 桩，这里显式拒绝（不静默）。
let v_nkw_fn_expr: ast::Expr = $1;
if matches!(v_nkw_fn_expr, ast::Expr::Empty) {
    yyerror(&@1, "unsupported: function call (non-keyword)");
    YYERROR();
}
$$ = v_nkw_fn_expr;
}
|	FunctionCallGeneric
	{

// 算术/一元/普通函数片：`$$ = $1`（`<expr>` 直通），节点由
// FunctionCallGeneric 各臂构造；空表达式说明子臂未译，显式拒绝而不静默。
let v_fn_expr: ast::Expr = $1;
if matches!(v_fn_expr, ast::Expr::Empty) {
    yyerror(&@1, "unsupported: function call");
    YYERROR();
}
$$ = v_fn_expr;
}
|	FunctionCallGeneric WindowingClause
	{

// 窗口片：普通函数 `f(...) OVER …`。TiDB 普通函数没有 OVER（窗口函数是
// 具名 WindowFuncCall，聚合才有 OptWindowingClause），本臂为 adapt 扩展：
// 用同一 `WindowFuncExpr`（Name = 函数名，Args = 实参，Spec = 窗口）承载。
let v_win_fn_expr: ast::Expr = $1;
let v_win_fn_spec = match yyframe[(2) - 1].take_window_spec() {
    Some(s) => s,
    None => {
        yyerror(&@2, "unsupported: function call window (OVER)");
        YYERROR();
        ast::WindowSpec::default()
    }
};
let v_win_fn_call = match v_win_fn_expr {
    ast::Expr::FuncCallExpr(f) => ast::WindowFuncExpr {
        name: f.fn_name,
        args: f.args,
        distinct: false,
        ignore_null: false,
        from_last: false,
        spec: v_win_fn_spec,
        filter: None,
        offset: f.offset,
        order: None,
    },
    _ => {
        yyerror(&@1, "unsupported: function call window (OVER)");
        YYERROR();
        ast::WindowFuncExpr {
            name: String::new(),
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: ast::WindowSpec::default(),
            filter: None,
            offset: @1.first,
            order: None,
        }
    }
};
$$ = ast::Expr::WindowFuncExpr(v_win_fn_call);
}
|	FunctionCallGeneric filterKwd '(' "WHERE" Expression ')'
	{

// SQL 标准 `FILTER (WHERE …)` 过滤：TiDB/MySQL 语法没有该产生式。聚合
// （SumExpr）的 FILTER 已在下方直译；普通函数的 FILTER 仍显式拒绝
// （不静默当别名/丢条件）。
  yyerror(&@1, "unsupported: function call FILTER clause");
  YYERROR();
}
|	SumExpr filterKwd '(' "WHERE" Expression ')'
	{

// 片 37 MySQL 对齐：MySQL 26.10 没有任何 FILTER (WHERE …) 形态（探测
// 聚合/窗口/普通函数全为 1064）；aggregate FILTER 是原 adapt 扩展，现
// 收紧为语法拒绝（span = FILTER token）。
  yyerror(&@2, "syntax error: aggregate function FILTER clause is not supported by MySQL");
  YYERROR();
}
|	SimpleExpr "COLLATE" CollationName
	{


// C: 		$$ = &ast.SetCollationExpr{Expr: $1, Collate: $3}

// 片 38：表达式 `COLLATE`（TiDB `ast.SetCollationExpr`；CollationName
// 已直传字符串，canonical 保留拼写；`COLLATE binary` 等可用）。
let v_scol_expr: ast::Expr = $1;
let v_scol_name: String = $3;
$$ = ast::Expr::SetCollationExpr(ast::SetCollationExpr {
    expr: Box::new(v_scol_expr),
    collate: v_scol_name,
    offset: @1.first,
});
}
|	WindowFuncCall
	{

// 窗口片：`ROW_NUMBER() OVER …` 等具名窗口函数，节点由 WindowFuncCall
// 各臂构造；空表达式说明子臂未译，显式拒绝而不静默。
let v_winfunc_expr: ast::Expr = $1;
if matches!(v_winfunc_expr, ast::Expr::Empty) {
    yyerror(&@1, "unsupported: window function");
    YYERROR();
}
$$ = v_winfunc_expr;
}
|	Literal
|	paramMarker
	{

// C: 		$$ = ast.NewParamMarkerExpr(yyS[yypt].offset)

// DDL 剩余片：`?` 占位符直译（`ast.ParamMarkerExpr{Offset}`——上游 `Offset`
// 字段即记录的 token 偏移；canonical 恒输出 `?`，无参数名）。
$$ = ast::Expr::ParamMarkerExpr(ast::ParamMarkerExpr {
    offset: @1.first,
});
}
|	Variable
	{

// C: 		$$ = $1

// DDL 剩余片：`@var` / `@@var` 直传（`VariableExpr` 由 SystemVariable/
// UserVariable 两臂构造；空表达式说明子臂未译，显式拒绝而不静默）。
let v_var_expr: ast::Expr = $1;
if matches!(v_var_expr, ast::Expr::Empty) {
    yyerror(&@1, "unsupported: user/system variable");
    YYERROR();
}
$$ = v_var_expr;
}
|	SumExpr
	{

// 上游 `$$ = $1`（`<expr>` 直通）；聚合节点由 SumExpr 各臂构造。
$$ = $1;
}
|	'!' SimpleExpr %prec neg
	{


// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Not2, V: $2}

// 算术/一元片：`!` → opcode.Not2（与 `NOT` 的 opcode.Not 区分，
// unparse 才能逐字节重建 `!x`）。
let v_not2_v: ast::Expr = $2;
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::Not2,
    v: Box::new(v_not2_v),
    offset: @1.first,
});
}
|	'~' SimpleExpr %prec neg
	{


// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.BitNeg, V: $2}

// 算术/一元片：`~` → opcode.BitNeg；`%prec neg` 使其高于二元算术。
let v_bitneg_v: ast::Expr = $2;
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::BitNeg,
    v: Box::new(v_bitneg_v),
    offset: @1.first,
});
}
|	'-' SimpleExpr %prec neg
	{


// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Minus, V: $2}

// 算术/一元片：一元负号是显式 UnaryOperationExpr（不折叠进字面量），
// 与上游 AST 同形。
let v_neg_v: ast::Expr = $2;
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::Minus,
    v: Box::new(v_neg_v),
    offset: @1.first,
});
}
|	'+' SimpleExpr %prec neg
	{


// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Plus, V: $2}

// 算术/一元片：一元正号保留为节点（与上游一致，不消去）。
let v_uplus_v: ast::Expr = $2;
$$ = ast::Expr::UnaryOperationExpr(ast::UnaryOperationExpr {
    op: ast::Op::Plus,
    v: Box::new(v_uplus_v),
    offset: @1.first,
});
}
|	SimpleExpr pipes SimpleExpr
	{


// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.Concat), Args: []ast.ExprNode{$1, $3}}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: || concatenation");
  YYERROR();
}
|	not2 SimpleExpr %prec neg
	{


// C: 		$$ = &ast.UnaryOperationExpr{Op: opcode.Not2, V: $2}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: unary not2");
  YYERROR();
}
|	SubSelect %prec neg
	{

// 标量子查询：`SubSelect` 已是 `<expr>`（`*ast.SubqueryExpr`），直接上传。
$$ = $1;
}
|	'(' Expression ')'
	{


// C: 		startOffset := parser.startOffset(&yyS[yypt-1])
// C: 		endOffset := parser.endOffset(&yyS[yypt])
// C: 		expr := $2
// C: 		expr.SetText(parser.lexer.client, parser.src[startOffset:endOffset])
// C: 		$$ = &ast.ParenthesesExpr{Expr: expr}

// 上游同时记录源文本切片；本片不持有源文本，只建 ParenthesesExpr。
// `inner` 是 token 常量，局部名加 v_ 前缀。
let v_inner: ast::Expr = $2;
$$ = ast::Expr::ParenthesesExpr(ast::ParenthesesExpr {
    expr: Box::new(v_inner),
    offset: @1.first,
});
}
|	'(' ExpressionList ',' Expression ')'
	{


// C: 		values := append($2.([]ast.ExprNode), $4)
// C: 		$$ = &ast.RowExpr{Values: values}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
// DML/查询杂项片：行构造器 `(a, b[, …])`（至少两项；单元素仍是
// `ParenthesesExpr`）。`IN ((1,2),(3,4))` 的列表元素同此节点。
let mut v_row_values = match yyframe[(2) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@2, "unsupported: row constructor list");
        YYERROR();
        Vec::new()
    }
};
let v_row_last: ast::Expr = $4;
v_row_values.push(v_row_last);
(yyval).expr = ast::Expr::RowExpr(ast::RowExpr {
    values: v_row_values,
    offset: @1.first,
});
}
|	"ROW" '(' ExpressionList ',' Expression ')'
	{


// C: 		values := append($3.([]ast.ExprNode), $5)
// C: 		$$ = &ast.RowExpr{Values: values}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
// `ROW(a, b[, …])` 与 `(a, b[, …])` 同构（上游不记录拼写）；canonical
// unparse 统一输出括号形态。
let mut v_row_values = match yyframe[(3) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: row constructor list");
        YYERROR();
        Vec::new()
    }
};
let v_row_last: ast::Expr = $5;
v_row_values.push(v_row_last);
(yyval).expr = ast::Expr::RowExpr(ast::RowExpr {
    values: v_row_values,
    offset: @1.first,
});
}
|	"EXISTS" SubSelect
	{

// C: 		sq := $2.(*ast.SubqueryExpr)
// C: 		sq.Exists = true
// C: 		$$ = &ast.ExistsSubqueryExpr{Sel: sq}

let v_sq_expr: ast::Expr = $2;
let v_sq = match v_sq_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@2, "unsupported: EXISTS subquery");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @2.first,
        }
    }
};
$$ = ast::Expr::ExistsSubqueryExpr(ast::ExistsSubqueryExpr {
    sel: v_sq,
    not: false,
    offset: @1.first,
});
}
|	'{' Identifier Expression '}'
	{


// C: 		/*
// C: 		 * ODBC escape syntax.
// C: 		 * See https://dev.mysql.com/doc/refman/5.7/en/expressions.html
// C: 		 */
// C: 		tp := $3.GetType()
// C: 		switch $2 {
// C: 		case "d":
// C: 			tp.SetCharset("")
// C: 			tp.SetCollate("")
// C: 			$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.DateLiteral), Args: []ast.ExprNode{$3}}
// C: 		case "t":
// C: 			tp.SetCharset("")
// C: 			tp.SetCollate("")
// C: 			$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.TimeLiteral), Args: []ast.ExprNode{$3}}
// C: 		case "ts":
// C: 			tp.SetCharset("")
// C: 			tp.SetCollate("")
// C: 			$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.TimestampLiteral), Args: []ast.ExprNode{$3}}
// C: 		default:
// C: 			$$ = $3
// C: 		}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: ODBC escape expression");
  YYERROR();
}
|	"BINARY" SimpleExpr %prec neg
	{


// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/cast-functions.html#operator_binary
// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CharsetBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = &ast.FuncCastExpr{
// C: 			Expr:         $2,
// C: 			Tp:           tp,
// C: 			FunctionType: ast.CastBinaryOperator,
// C: 		}

// 片 41：`BINARY expr` 运算符（`CastBinaryOperator`；FieldType TypeString +
// BinaryFlag）。
let v_binop_expr: ast::Expr = $2;
$$ = ast::Expr::FuncCastExpr(ast::FuncCastExpr {
    expr: Box::new(v_binop_expr),
    tp: ast::FieldType {
        tp: ast::FieldTypeTp::String,
        flen: -1,
        decimal: -1,
        unsigned: false,
        zerofill: false,
        binary: true,
        charset: String::new(),
        collate: String::new(),
        offset: @1.first,
        ..ast::FieldType::default()
    },
    function_type: ast::CastFunctionType::CastBinaryOperator,
    explicit_charset: false,
    offset: @1.first,
});
}
|	builtinCast '(' Expression "AS" identifier ')'
	{

// CAST 片：非 CastType 关键字的目标类型（`BINARY`/`YEAR`/`JSON`/`DOUBLE`/
// `FLOAT`/`REAL`/`VECTOR`/`NCHAR` 等未词法化的类型名）在这里落为
// `identifier`，显式拒绝；不静默当成普通函数并丢失 CAST 语义。
// span 取目标类型标识符（`@5`），不是 `CAST` 关键字。
  yyerror(&@5, "unsupported: CAST target type");
  YYERROR();
}
|	builtinCast '(' Expression "AS" identifier '(' intLit ')' ')'
	{

// CAST 带精度：`CAST(x AS BINARY(10))` 等未译目标类型（带长度）。
  yyerror(&@5, "unsupported: CAST target type");
  YYERROR();
}
|	builtinCast '(' Expression "AS" identifier '(' intLit ',' intLit ')' ')'
	{

// CAST 带精度与小数位：`CAST(x AS FLOAT(10, 2))` 等未译目标类型。
  yyerror(&@5, "unsupported: CAST target type");
  YYERROR();
}
|	builtinCast '(' Expression "AS" CastType ArrayKwdOpt ')'
	{


// C: 		/* See https://dev.mysql.com/doc/refman/5.7/en/cast-functions.html#function_cast */
// C: 		tp := $5.(*types.FieldType)
// C: 		defaultFlen, defaultDecimal := mysql.GetDefaultFieldLengthAndDecimalForCast(tp.GetType())
// C: 		if tp.GetFlen() == types.UnspecifiedLength {
// C: 			tp.SetFlen(defaultFlen)
// C: 		}
// C: 		if tp.GetDecimal() == types.UnspecifiedLength {
// C: 			tp.SetDecimal(defaultDecimal)
// C: 		}
// C: 		isArray := $6.(bool)
// C: 		tp.SetArray(isArray)
// C: 		explicitCharset := parser.explicitCharset
// C: 		if isArray && !explicitCharset && tp.GetCharset() != charset.CharsetBin {
// C: 			tp.SetCharset(charset.CharsetUTF8MB4)
// C: 			tp.SetCollate(charset.CollationUTF8MB4)
// C: 		}
// C: 		parser.explicitCharset = false
// C: 		$$ = &ast.FuncCastExpr{
// C: 			Expr:            $3,
// C: 			Tp:              tp,
// C: 			FunctionType:    ast.CastFunction,
// C: 			ExplicitCharSet: explicitCharset,
// C: 		}

// CAST 片：`CAST(expr AS type)`。`$5` 由 CastType 各臂构造，缺省长度/小数位
// 按 `mysql.GetDefaultFieldLengthAndDecimalForCast` 补齐；`ARRAY` 后缀
// 显式拒绝（ArrayKwdOpt 空臂为 Bool(false)）；`explicitCharset` 只在
// CastType CHAR 分支可能置位，而带字符集的 CHAR 已在 CastType 拒绝，故恒 false。
let v_cast_operand: ast::Expr = $3;
let mut v_cast_tp = match yyframe[(5) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: CAST target type");
        YYERROR();
        ast::FieldType::default()
    }
};
let v_cast_array: ast::Item = $6;
match v_cast_array {
    ast::Item::Bool(false) => {}
    _ => {
        yyerror(&@6, "unsupported: CAST ... ARRAY");
        YYERROR();
    }
}
v_cast_tp.apply_cast_defaults();
let v_cast_explicit_charset = !v_cast_tp.charset.is_empty();
$$ = ast::Expr::FuncCastExpr(ast::FuncCastExpr {
    expr: Box::new(v_cast_operand),
    tp: v_cast_tp,
    function_type: ast::CastFunctionType::CastFunction,
    explicit_charset: v_cast_explicit_charset,
    offset: @1.first,
});
}
|	"CASE" ExpressionOpt WhenClauseList ElseOpt "END"
	{


// C: 		x := &ast.CaseExpr{WhenClauses: $3.([]*ast.WhenClause)}
// C: 		if $2 != nil {
// C: 			x.Value = $2
// C: 		}
// C: 		if $4 != nil {
// C: 			x.ElseClause = $4.(ast.ExprNode)
// C: 		}
// C: 		$$ = x

// CASE 片：简单 CASE（`$2` 非 Empty）与搜索 CASE（`$2` 为 Empty）同节点；
// `$3` 至少一项（WhenClauseList 语法保证），`$4` 为 Item::Empty / Item::Expr。
let v_case_value: ast::Expr = $2;
let v_case_whens = match yyframe[(3) - 1].take_when_clauses() {
    Some(w) => w,
    None => {
        yyerror(&@3, "unsupported: CASE WHEN clause list");
        YYERROR();
        Vec::new()
    }
};
let mut v_case = ast::CaseExpr {
    value: None,
    when_clauses: v_case_whens,
    else_clause: None,
    offset: @1.first,
};
if !matches!(v_case_value, ast::Expr::Empty) {
    v_case.value = Some(Box::new(v_case_value));
}
let v_case_else: ast::Item = $4;
match v_case_else {
    ast::Item::Empty => {}
    ast::Item::Expr(e) => v_case.else_clause = Some(Box::new(e)),
    _ => {
        yyerror(&@4, "unsupported: CASE ELSE clause");
        YYERROR();
    }
}
$$ = ast::Expr::CaseExpr(v_case);
}
|	"CONVERT" '(' Expression ',' CastType ')'
	{


// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/cast-functions.html#function_convert
// C: 		tp := $5.(*types.FieldType)
// C: 		defaultFlen, defaultDecimal := mysql.GetDefaultFieldLengthAndDecimalForCast(tp.GetType())
// C: 		if tp.GetFlen() == types.UnspecifiedLength {
// C: 			tp.SetFlen(defaultFlen)
// C: 		}
// C: 		if tp.GetDecimal() == types.UnspecifiedLength {
// C: 			tp.SetDecimal(defaultDecimal)
// C: 		}
// C: 		explicitCharset := parser.explicitCharset
// C: 		parser.explicitCharset = false
// C: 		$$ = &ast.FuncCastExpr{
// C: 			Expr:            $3,
// C: 			Tp:              tp,
// C: 			FunctionType:    ast.CastConvertFunction,
// C: 			ExplicitCharSet: explicitCharset,
// C: 		}

// CAST 片：`CONVERT(expr, type)`。TiDB 与 CAST 共用 `ast.FuncCastExpr`，
// 靠 `FunctionType = CastConvertFunction` 区分（本片别名 FuncConvertExpr）。
let v_conv_operand: ast::Expr = $3;
let mut v_conv_tp = match yyframe[(5) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@5, "unsupported: CONVERT target type");
        YYERROR();
        ast::FieldType::default()
    }
};
v_conv_tp.apply_cast_defaults();
let v_conv_explicit_charset = !v_conv_tp.charset.is_empty();
$$ = ast::Expr::FuncCastExpr(ast::FuncCastExpr {
    expr: Box::new(v_conv_operand),
    tp: v_conv_tp,
    function_type: ast::CastFunctionType::CastConvertFunction,
    explicit_charset: v_conv_explicit_charset,
    offset: @1.first,
});
}
|	"CONVERT" '(' Expression "USING" CharsetName ')'
	{


// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/cast-functions.html#function_convert
// C: 		charset1 := ast.NewValueExpr($5, "", "")
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, charset1},
// C: 		}

// 片 40：`DO convert(@a using latin1)`（regress cast 行）依赖的
// `CONVERT(expr USING charset)`；镜像上游 FuncCallExpr（第二实参为 charset
// 字符串值，canonical 重建 `CONVERT(expr USING charset)`）。
let v_conv_fn: String = $1;
let v_conv_expr: ast::Expr = $3;
let v_conv_charset: String = $5;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_conv_fn,
    args: vec![
        v_conv_expr,
        ast::Expr::ValueExpr(ast::ValueExpr {
            value: ast::Value::Str(v_conv_charset),
            offset: @5.first,
        }),
    ],
    interval_op: false,
    offset: @1.first,
});
}
|	"DEFAULT" '(' SimpleIdent ')'
	{


// C: 		$$ = &ast.DefaultExpr{Name: $3.(*ast.ColumnNameExpr).Name}

// 片 41：`DEFAULT(col)` 表达式（`DefaultExpr{Name}`）。
let v_defcol_expr: ast::Expr = $3;
let v_defcol_name = match v_defcol_expr {
    ast::Expr::ColumnNameExpr(c) => c.name,
    _ => {
        yyerror(&@3, "unsupported: DEFAULT(column)");
        YYERROR();
        ast::ColumnName::default()
    }
};
$$ = ast::Expr::DefaultExpr(ast::DefaultExpr {
    name: Some(v_defcol_name),
    offset: @1.first,
});
}
|	"VALUES" '(' SimpleIdent ')' %prec lowerThanInsertValues
	{


// C: 		$$ = &ast.ValuesExpr{Column: $3.(*ast.ColumnNameExpr)}

// 片 41：`VALUES(col)`（`*ast.ValuesExpr`；ON DUPLICATE KEY UPDATE 上下文）。
let v_valcol_expr: ast::Expr = $3;
let v_valcol_col = match v_valcol_expr {
    ast::Expr::ColumnNameExpr(c) => c,
    _ => {
        yyerror(&@3, "unsupported: VALUES(column)");
        YYERROR();
        ast::ColumnNameExpr::default()
    }
};
$$ = ast::Expr::ValuesExpr(ast::ValuesExpr {
    column: v_valcol_col,
    offset: @1.first,
});
}
|	SimpleIdent jss stringLit
	{


// C: 		expr := ast.NewValueExpr($3, parser.charset, parser.collation)
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.JSONExtract), Args: []ast.ExprNode{$1, expr}}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: JSON -> extract");
  YYERROR();
}
|	SimpleIdent juss stringLit
	{


// C: 		expr := ast.NewValueExpr($3, parser.charset, parser.collation)
// C: 		extract := &ast.FuncCallExpr{FnName: model.NewCIStr(ast.JSONExtract), Args: []ast.ExprNode{$1, expr}}
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.JSONUnquote), Args: []ast.ExprNode{extract}}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: JSON ->> extract");
  YYERROR();
}

ArrayKwdOpt:
	{

// C: 		$$ = false

// CAST 片：无 `ARRAY` 后缀（`Item::Bool(false)`；CAST 动作按此校验）。
$$ = ast::Item::Bool(false);
}
|	"ARRAY"
	{

// C: 		$$ = true

// CAST 片：`CAST(expr AS type ARRAY)` 是 TiDB 的数组转换，本片未译——显式
// 拒绝（词法器暂不产出 `array` token，本臂是词法扩展后的防线）。
yyerror(&@1, "unsupported: CAST ... ARRAY");
YYERROR();
}

DistinctKwd:
	"DISTINCT"
|	"DISTINCTROW"

DistinctOpt:
	"ALL"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	DistinctKwd
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

DefaultFalseDistinctOpt:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	DistinctOpt

DefaultTrueDistinctOpt:
	{

// C: 		$$ = true

// 集合运算片：`SetOprOpt: DefaultTrueDistinctOpt` 的“未写 = DISTINCT”语义。
// 空规则置 true；`DistinctOpt` 分支（ALL=false / DISTINCT=true）默认直通
// `<item>` 同标签克隆。`SetOpr` 再按 `$2 == false` 反转成 `*All` 变体。
$$ = ast::Item::Bool(true);
}
|	DistinctOpt

BuggyDefaultFalseDistinctOpt:
	DefaultFalseDistinctOpt
	{

// C: 		（上游无显式动作；`DefaultFalseDistinctOpt` 直通）

// 上游 `$$ = $1`；同为 `<item>` 标签，显式上传避免默认整 union 克隆歧义。
$$ = $1;
}
|	DistinctKwd "ALL"
	{

// C: 		$$ = true

// 上游的 buggy 形态：`DISTINCT ALL` 仍置 Distinct=true，由聚合动作显式拒绝。
$$ = ast::Item::Bool(true);
}

FunctionNameConflict:
	"ASCII"
|	"CHARSET"
|	"COALESCE"
|	"COLLATION"
|	"DATE"
|	"DATABASE"
|	"DAY"
|	"HOUR"
|	"IF"
|	"LOG"
|	"FORMAT"
|	"LEFT"
|	"MICROSECOND"
|	"MINUTE"
|	"MONTH"
|	builtinNow
|	"POINT"
|	"QUARTER"
|	"REPEAT"
|	"REPLACE"
|	"REVERSE"
|	"RIGHT"
|	"ROW_COUNT"
|	"SECOND"
|	"TIME"
|	"TIMESTAMP"
|	"TRUNCATE"
|	"USER"
|	"WEEK"
|	"YEAR"

OptionalBraces:
	{}
|	'(' ')'
	{}

FunctionNameOptionalBraces:
	"CURRENT_USER"
|	"CURRENT_DATE"
|	"CURRENT_ROLE"
|	"UTC_DATE"
|	"TIDB_CURRENT_TSO"

FunctionNameDatetimePrecision:
	"CURRENT_TIME"
|	"CURRENT_TIMESTAMP"
|	"LOCALTIME"
|	"LOCALTIMESTAMP"
|	"UTC_TIME"
|	"UTC_TIMESTAMP"

FunctionCallKeyword:
	FunctionNameConflict '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: $3.([]ast.ExprNode)}

// 窗口/关键字函数片：SQL 特殊函数关键字 `COALESCE(...)` / `LEFT(...)` /
// `RIGHT(...)` 走本臂（构造带 `Tp=Keyword` 的 FuncCallExpr，canonical 按
// 关键字裸写重建）。FunctionNameConflict 还包含 IF/DATE/CHATSET 等尚未
// 直译的关键字函数名：返回 `Expr::Empty`，由外层 `SimpleExpr:
// FunctionCallKeyword` 统一显式拒绝（不静默当普通函数）。
let v_kwfc_name: String = $1;
let v_kwfc_args = match yyframe[(3) - 1].take_expr_list() {
    Some(v_kwargs) => v_kwargs,
    None => {
        yyerror(&@3, "unsupported: function call arguments");
        YYERROR();
        Vec::new()
    }
};
let v_kwfc_upper = v_kwfc_name.to_ascii_uppercase();
// 片 39：`DATABASE/FORMAT/LOG/COLLATION/USER` 因 SHOW 目标/元语句词法化为
// 关键字 token 后改走本关键字函数臂（此前是普通标识符函数）；保持接受
// （MySQL 26.10 均接受这些函数），Tp=Keyword，canonical 裸写函数名。
if matches!(
    v_kwfc_upper.as_str(),
    "COALESCE" | "LEFT" | "RIGHT" | "DATABASE" | "FORMAT" | "LOG" | "COLLATION" | "USER"
        // 片 41：HOUR/MINUTE/SECOND/DATE/IF/ASCII/CHARSET/DAY/MICROSECOND/MONTH/
        // QUARTER/REPEAT/REPLACE/REVERSE/ROW_COUNT/TRUNCATE/WEEK/YEAR 等
        // FunctionNameConflict 关键字函数（MySQL 26.10 接受）。
        | "HOUR" | "MINUTE" | "SECOND" | "DATE" | "IF" | "ASCII" | "CHARSET"
        | "DAY" | "MICROSECOND" | "MONTH" | "QUARTER" | "REPEAT" | "REPLACE"
        | "REVERSE" | "ROW_COUNT" | "TRUNCATE" | "WEEK" | "YEAR" | "TIME"
        | "TIMESTAMP" | "POINT"
) {
    $$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
        tp: ast::FuncCallExprType::Keyword,
        schema: String::new(),
        fn_name: v_kwfc_name,
        args: v_kwfc_args,
        offset: @1.first,
        interval_op: false,
    });
} else {
    // 未直译的关键字函数族：交给外层 SimpleExpr 的 Empty 防御拒绝。
    $$ = ast::Expr::Empty;
}
}
|	builtinUser '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	FunctionNameOptionalBraces OptionalBraces
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1)}

// 片 39：`CURRENT_USER` 因 SHOW GRANTS/USER 词法化后可达；`OptionalBraces`
// 覆盖无括号与 `()` 两形态（同一 AST，canonical 输出 `CURRENT_USER()`）。
let v_ob_fn_name: String = $1;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Keyword,
    schema: String::new(),
    fn_name: v_ob_fn_name,
    args: Vec::new(),
    interval_op: false,
    offset: @1.first,
});
}
|	builtinCurDate '(' ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	FunctionNameDatetimePrecision FuncDatetimePrec
	{

// C: 		args := []ast.ExprNode{}
// C: 		if $2 != nil {
// C: 			args = append(args, $2.(ast.ExprNode))
// C: 		}
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: args}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHAR" '(' ExpressionList ')'
	{

// C: 		nilVal := ast.NewValueExpr(nil, parser.charset, parser.collation)
// C: 		args := $3.([]ast.ExprNode)
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.CharFunc),
// C: 			Args:   append(args, nilVal),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CHAR" '(' ExpressionList "USING" CharsetName ')'
	{

// C: 		charset1 := ast.NewValueExpr($5, "", "")
// C: 		args := $3.([]ast.ExprNode)
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.CharFunc),
// C: 			Args:   append(args, charset1),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DATE" stringLit
	{

// C: 		expr := ast.NewValueExpr($2, "", "")
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.DateLiteral), Args: []ast.ExprNode{expr}}

// CASE/CAST 片：类型化字面量 `DATE '…'`。TiDB 的 AST 形态是
// `FuncCallExpr{FnName: ast.DateLiteral("date"), Args: [ValueExpr(string)]}`，
// 没有独立的 Value 变体；`ValueExpr.offset` 取字符串字面量起点。
let v_date_str: String = $2;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: "date".to_string(),
    args: vec![ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_date_str),
        offset: @2.first,
    })],
    offset: @1.first,
    interval_op: false,
});
}
|	"TIME" stringLit
	{

// C: 		expr := ast.NewValueExpr($2, "", "")
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.TimeLiteral), Args: []ast.ExprNode{expr}}

// CASE/CAST 片：类型化字面量 `TIME '…'`（`ast.TimeLiteral` = "time"）。
let v_time_str: String = $2;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: "time".to_string(),
    args: vec![ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_time_str),
        offset: @2.first,
    })],
    offset: @1.first,
    interval_op: false,
});
}
|	"TIMESTAMP" stringLit
	{

// C: 		expr := ast.NewValueExpr($2, "", "")
// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.TimestampLiteral), Args: []ast.ExprNode{expr}}

// CASE/CAST 片：类型化字面量 `TIMESTAMP '…'`（`ast.TimestampLiteral` =
// "timestamp"）。
let v_ts_str: String = $2;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: "timestamp".to_string(),
    args: vec![ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_ts_str),
        offset: @2.first,
    })],
    offset: @1.first,
    interval_op: false,
});
}
|	"INSERT" '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.InsertFunc), Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MOD" '(' BitExpr ',' BitExpr ')'
	{

// C: 		$$ = &ast.BinaryOperationExpr{Op: opcode.Mod, L: $3, R: $5}

// 窗口/关键字函数片：`MOD(a, b)` 在上游折成 `BinaryOperationExpr{Mod}`，
// 因此 canonical 输出 `a % b`（与 `%` 同节点；再解析 AST 同构）。
let v_mod_l: ast::Expr = $3;
let v_mod_r: ast::Expr = $5;
$$ = ast::Expr::BinaryOperationExpr(ast::BinaryOperationExpr {
    op: ast::Op::Mod,
    l: Box::new(v_mod_l),
    r: Box::new(v_mod_r),
    offset: @1.first,
});
}
|	"PASSWORD" '(' ExpressionListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr(ast.PasswordFunc), Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

FunctionCallNonKeyword:
	builtinCurTime '(' FuncDatetimePrecListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinSysDate '(' FuncDatetimePrecListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	FunctionNameDateArithMultiForms '(' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args: []ast.ExprNode{
// C: 				$3,
// C: 				$5,
// C: 				&ast.TimeUnitExpr{Unit: ast.TimeUnitDay},
// C: 			},
// C: 		}

// 片 38：`ADDDATE(a, 1)` 两参形态（默认 DAY）；func_name 归一为大写。
let v_da_name: String = $1;
let v_da_date: ast::Expr = $3;
let v_da_amount: ast::Expr = $5;
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_da_name.to_ascii_uppercase(),
    args: vec![
        v_da_date,
        v_da_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: ast::TimeUnit::Day }),
    ],
    interval_op: false,
    offset: @1.first,
});
}
|	FunctionNameDateArithMultiForms '(' Expression ',' "INTERVAL" Expression TimeUnit ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args: []ast.ExprNode{
// C: 				$3,
// C: 				$6,
// C: 				&ast.TimeUnitExpr{Unit: $7.(ast.TimeUnitType)},
// C: 			},
// C: 		}

// 片 38：`ADDDATE(a, INTERVAL 1 HOUR)` 显式单位形态。
let v_dai_name: String = $1;
let v_dai_date: ast::Expr = $3;
let v_dai_amount: ast::Expr = $6;
let v_dai_unit = match yyframe[(7) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@7, "unsupported: time unit");
        YYERROR();
        ast::TimeUnit::Day
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_dai_name.to_ascii_uppercase(),
    args: vec![
        v_dai_date,
        v_dai_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: v_dai_unit }),
    ],
    interval_op: false,
    offset: @1.first,
});
}
|	FunctionNameDateArith '(' Expression ',' "INTERVAL" Expression TimeUnit ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args: []ast.ExprNode{
// C: 				$3,
// C: 				$6,
// C: 				&ast.TimeUnitExpr{Unit: $7.(ast.TimeUnitType)},
// C: 			},
// C: 		}

// 片 38：`DATE_ADD/DATE_SUB(a, INTERVAL 1 DAY)` 函数形态（canonical
// 通过 interval_op=false 保留函数拼写）。
let v_daf_name: String = $1;
let v_daf_date: ast::Expr = $3;
let v_daf_amount: ast::Expr = $6;
let v_daf_unit = match yyframe[(7) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@7, "unsupported: time unit");
        YYERROR();
        ast::TimeUnit::Day
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_daf_name.to_ascii_uppercase(),
    args: vec![
        v_daf_date,
        v_daf_amount,
        ast::Expr::TimeUnitExpr(ast::TimeUnitExpr { unit: v_daf_unit }),
    ],
    interval_op: false,
    offset: @1.first,
});
}
|	builtinExtract '(' TimeUnit "FROM" Expression ')'
	{

// C: 		timeUnit := &ast.TimeUnitExpr{Unit: $3.(ast.TimeUnitType)}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{timeUnit, $5},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GET_FORMAT" '(' GetFormatSelector ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args: []ast.ExprNode{
// C: 				&ast.GetFormatSelectorExpr{Selector: $3.(ast.GetFormatSelectorType)},
// C: 				$5,
// C: 			},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinPosition '(' BitExpr "IN" Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{FnName: model.NewCIStr($1), Args: []ast.ExprNode{$3, $5}}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinSubstring '(' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, $5},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinSubstring '(' Expression "FROM" Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, $5},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinSubstring '(' Expression ',' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, $5, $7},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinSubstring '(' Expression "FROM" Expression "FOR" Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, $5, $7},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TIMESTAMPADD" '(' TimestampUnit ',' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{&ast.TimeUnitExpr{Unit: $3.(ast.TimeUnitType)}, $5, $7},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TIMESTAMPDIFF" '(' TimestampUnit ',' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{&ast.TimeUnitExpr{Unit: $3.(ast.TimeUnitType)}, $5, $7},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinTrim '(' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinTrim '(' Expression "FROM" Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$5, $3},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinTrim '(' TrimDirection "FROM" Expression ')'
	{

// C: 		spaceVal := ast.NewValueExpr(" ", parser.charset, parser.collation)
// C: 		direction := &ast.TrimDirectionExpr{Direction: $3.(ast.TrimDirectionType)}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$5, spaceVal, direction},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinTrim '(' TrimDirection Expression "FROM" Expression ')'
	{

// C: 		direction := &ast.TrimDirectionExpr{Direction: $3.(ast.TrimDirectionType)}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$6, $4, direction},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	weightString '(' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	weightString '(' Expression "AS" Char FieldLen ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, ast.NewValueExpr("CHAR", parser.charset, parser.collation), ast.NewValueExpr($6, parser.charset, parser.collation)},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	weightString '(' Expression "AS" "BINARY" FieldLen ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, ast.NewValueExpr("BINARY", parser.charset, parser.collation), ast.NewValueExpr($6, parser.charset, parser.collation)},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	FunctionNameSequence
|	builtinTranslate '(' Expression ',' Expression ',' Expression ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   []ast.ExprNode{$3, $5, $7},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

GetFormatSelector:
	"DATE"
	{

// C: 		$$ = ast.GetFormatSelectorDate

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DATETIME"
	{

// C: 		$$ = ast.GetFormatSelectorDatetime

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TIME"
	{

// C: 		$$ = ast.GetFormatSelectorTime

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TIMESTAMP"
	{

// C: 		$$ = ast.GetFormatSelectorDatetime

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

FunctionNameDateArith:
	builtinDateAdd
|	builtinDateSub

FunctionNameDateArithMultiForms:
	addDate
|	subDate

TrimDirection:
	"BOTH"
	{

// C: 		$$ = ast.TrimBoth

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LEADING"
	{

// C: 		$$ = ast.TrimLeading

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TRAILING"
	{

// C: 		$$ = ast.TrimTrailing

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

FunctionNameSequence:
	"LASTVAL" '(' TableName ')'
	{

// C: 		objNameExpr := &ast.TableNameExpr{
// C: 			Name: $3.(*ast.TableName),
// C: 		}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.LastVal),
// C: 			Args:   []ast.ExprNode{objNameExpr},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SETVAL" '(' TableName ',' SignedNum ')'
	{

// C: 		objNameExpr := &ast.TableNameExpr{
// C: 			Name: $3.(*ast.TableName),
// C: 		}
// C: 		valueExpr := ast.NewValueExpr($5, parser.charset, parser.collation)
// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr(ast.SetVal),
// C: 			Args:   []ast.ExprNode{objNameExpr, valueExpr},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	NextValueForSequence

SumExpr:
	"AVG" '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 窗口/关键字函数片：AVG 支持 DISTINCT 与 OVER（有 spec 时构造
// WindowFuncExpr，否则 AggregateFuncExpr，与上游同分支）。
let v_avg_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
let v_avg_arg: ast::Expr = $4;
let v_avg_win_item: ast::Item = $6;
match v_avg_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "avg".to_string(),
            args: vec![v_avg_arg],
            distinct: v_avg_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_avg_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "avg".to_string(),
            args: vec![v_avg_arg],
            distinct: v_avg_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_avg_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinApproxCountDistinct '(' ExpressionList ')'
	{

// C: 		$$ = &ast.AggregateFuncExpr{F: $1, Args: $3.([]ast.ExprNode), Distinct: false}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinApproxPercentile '(' ExpressionList ')'
	{

// C: 		$$ = &ast.AggregateFuncExpr{F: $1, Args: $3.([]ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	builtinBitAnd '(' Expression ')' OptWindowingClause
	{

// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3}}
// C: 		}

// 聚合/窗口剩余片：`BIT_AND(expr)` 直译（含 `OVER` 窗口形态；canonical 小写 `bit_and`，与 TiDB `ast.AggFunc` 常量同义）。位聚合没有 `DISTINCT` 修饰备选（语法无该产生式）；上游两分支均不写 `Distinct`（goyacc 零值 = false）。
let v_bitand_arg: ast::Expr = $3;
let v_bitand_win_item: ast::Item = $5;
match v_bitand_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_and".to_string(),
            args: vec![v_bitand_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitand_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_and".to_string(),
            args: vec![v_bitand_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitand_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinBitAnd '(' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}}
// C: 		}

// 聚合/窗口剩余片：`BIT_AND(ALL expr)` 与无修饰同构（`ALL` 不进 AST，上游同款）。
let v_bitand_arg: ast::Expr = $4;
let v_bitand_win_item: ast::Item = $6;
match v_bitand_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_and".to_string(),
            args: vec![v_bitand_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitand_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_and".to_string(),
            args: vec![v_bitand_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitand_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinBitOr '(' Expression ')' OptWindowingClause
	{

// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3}}
// C: 		}

// 聚合/窗口剩余片：`BIT_OR(expr)` 直译（含 `OVER` 窗口形态；canonical 小写 `bit_or`，与 TiDB `ast.AggFunc` 常量同义）。位聚合没有 `DISTINCT` 修饰备选（语法无该产生式）；上游两分支均不写 `Distinct`（goyacc 零值 = false）。
let v_bitor_arg: ast::Expr = $3;
let v_bitor_win_item: ast::Item = $5;
match v_bitor_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_or".to_string(),
            args: vec![v_bitor_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitor_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_or".to_string(),
            args: vec![v_bitor_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitor_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinBitOr '(' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}}
// C: 		}

// 聚合/窗口剩余片：`BIT_OR(ALL expr)` 与无修饰同构（`ALL` 不进 AST，上游同款）。
let v_bitor_arg: ast::Expr = $4;
let v_bitor_win_item: ast::Item = $6;
match v_bitor_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_or".to_string(),
            args: vec![v_bitor_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitor_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_or".to_string(),
            args: vec![v_bitor_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitor_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinBitXor '(' Expression ')' OptWindowingClause
	{

// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3}}
// C: 		}

// 聚合/窗口剩余片：`BIT_XOR(expr)` 直译（含 `OVER` 窗口形态；canonical 小写 `bit_xor`，与 TiDB `ast.AggFunc` 常量同义）。位聚合没有 `DISTINCT` 修饰备选（语法无该产生式）；上游两分支均不写 `Distinct`（goyacc 零值 = false）。
let v_bitxor_arg: ast::Expr = $3;
let v_bitxor_win_item: ast::Item = $5;
match v_bitxor_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_xor".to_string(),
            args: vec![v_bitxor_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitxor_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_xor".to_string(),
            args: vec![v_bitxor_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitxor_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinBitXor '(' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}}
// C: 		}

// 聚合/窗口剩余片：`BIT_XOR(ALL expr)` 与无修饰同构（`ALL` 不进 AST，上游同款）。
let v_bitxor_arg: ast::Expr = $4;
let v_bitxor_win_item: ast::Item = $6;
match v_bitxor_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "bit_xor".to_string(),
            args: vec![v_bitxor_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_bitxor_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "bit_xor".to_string(),
            args: vec![v_bitxor_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_bitxor_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinCount '(' DistinctKwd ExpressionList ')'
	{

// C: 		$$ = &ast.AggregateFuncExpr{F: $1, Args: $4.([]ast.ExprNode), Distinct: true}

// 窗口/关键字函数片：`COUNT(DISTINCT …)` 直译（Distinct=true）。
let v_cd_args = match yyframe[(4) - 1].take_expr_list() {
    Some(v_cd_list) => v_cd_list,
    None => {
        yyerror(&@4, "unsupported: aggregate function arguments");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
    f: "count".to_string(),
    args: v_cd_args,
    distinct: true,
    order: None,
    filter: None,
    offset: @1.first,
});
}
|	builtinCount '(' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}}
// C: 		}

// 窗口/关键字函数片：`COUNT(ALL expr)` 与无修饰同构（Distinct=false），
// 窗口形态构造 WindowFuncExpr。
let v_ca_arg: ast::Expr = $4;
let v_ca_win_item: ast::Item = $6;
match v_ca_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "count".to_string(),
            args: vec![v_ca_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_ca_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "count".to_string(),
            args: vec![v_ca_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_ca_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinCount '(' Expression ')' OptWindowingClause
	{

// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3}}
// C: 		}

// 窗口/关键字函数片：`COUNT(expr)` 支持 OVER（聚合/窗口双形态）。
let v_count_arg: ast::Expr = $3;
let v_count_win_item: ast::Item = $5;
match v_count_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "count".to_string(),
            args: vec![v_count_arg],
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_count_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "count".to_string(),
            args: vec![v_count_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_count_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinCount '(' '*' ')' OptWindowingClause
	{

// C: 		args := []ast.ExprNode{ast.NewValueExpr(1, parser.charset, parser.collation)}
// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: args, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: args}
// C: 		}

// 上游把 COUNT(*) 记为合成的 `ValueExpr(1)`；位置取 `*` 起点。
let v_count_star_win_item: ast::Item = $5;
let v_count_star_args = vec![ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Int(1),
    offset: @3.first,
})];
match v_count_star_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "count".to_string(),
            args: v_count_star_args,
            distinct: false,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_count_star_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "count".to_string(),
            args: v_count_star_args,
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec: v_count_star_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinGroupConcat '(' BuggyDefaultFalseDistinctOpt ExpressionList OrderByOptional OptGConcatSeparator ')' OptWindowingClause
	{

// C: 		args := $4.([]ast.ExprNode)
// C: 		args = append(args, $6.(ast.ExprNode))
// C: 		if $8 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: args, Distinct: $3.(bool), Spec: *($8.(*ast.WindowSpec))}
// C: 		} else {
// C: 			agg := &ast.AggregateFuncExpr{F: $1, Args: args, Distinct: $3.(bool)}
// C: 			if $5 != nil {
// C: 				agg.Order = $5.(*ast.OrderByClause)
// C: 			}
// C: 			$$ = agg
// C: 		}

// DML/查询杂项片：`GROUP_CONCAT([DISTINCT] e, … [ORDER BY …]
// [SEPARATOR '…'])` 直译。AST 与上游同形：`SEPARATOR` 的值作为**最后一个
// 实参**追加到 `Args`（缺省 `','` 也是合成实参）；聚合内 `ORDER BY` 写入
// `AggregateFuncExpr.order`。分隔符 `ValueExpr.offset` 固定 0（上游合成
// 节点无位置；显式 SEPARATOR 也不建模位置，保证 canonical 省略默认分隔符
// 后 AST 仍同构）。`GROUP_CONCAT(…) OVER (…)` 上游会丢 ORDER BY，本片仍
// 显式拒绝（不静默丢）。
let mut v_gc_args = match yyframe[(4) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@4, "unsupported: GROUP_CONCAT argument list");
        YYERROR();
        Vec::new()
    }
};
let v_gc_sep_item: ast::Item = $6;
let v_gc_sep = match v_gc_sep_item {
    ast::Item::Empty => ast::ValueExpr {
        value: ast::Value::Str(",".to_string()),
        offset: 0,
    },
    ast::Item::Expr(ast::Expr::ValueExpr(ve)) => ast::ValueExpr {
        value: ve.value,
        offset: 0,
    },
    _ => {
        yyerror(&@6, "unsupported: GROUP_CONCAT separator");
        YYERROR();
        ast::ValueExpr { value: ast::Value::Str(",".to_string()), offset: 0 }
    }
};
v_gc_args.push(ast::Expr::ValueExpr(v_gc_sep));
let v_gc_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
let v_gc_order_item: ast::Item = $5;
let v_gc_order = match v_gc_order_item {
    ast::Item::Empty => None,
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&@5, "unsupported: ORDER BY in aggregate");
        YYERROR();
        None
    }
};
let v_gc_win_item: ast::Item = $8;
match v_gc_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "group_concat".to_string(),
            args: v_gc_args,
            distinct: v_gc_distinct,
            order: v_gc_order,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_gc_spec) => {
        // 片 38：`GROUP_CONCAT(...) OVER (...)` 直译；MySQL 26.10 语法接受
        // （执行层报 1235 "not yet supported"）；聚合内 ORDER BY 单独存入
        // WindowFuncExpr.order（adapt 扩展，避免上游窗口分支丢字段）。
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "group_concat".to_string(),
            args: v_gc_args,
            distinct: v_gc_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_gc_spec,
            order: v_gc_order,
            filter: None,
            offset: @1.first,
        });
    }
    _ => {
        yyerror(&@8, "unsupported: GROUP_CONCAT window spec");
        YYERROR();
    }
}
}
|	builtinMax '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 窗口/关键字函数片：MAX 支持 DISTINCT 与 OVER。
let v_max_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
let v_max_arg: ast::Expr = $4;
let v_max_win_item: ast::Item = $6;
match v_max_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "max".to_string(),
            args: vec![v_max_arg],
            distinct: v_max_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_max_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "max".to_string(),
            args: vec![v_max_arg],
            distinct: v_max_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_max_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinMin '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 窗口/关键字函数片：MIN 支持 DISTINCT 与 OVER。
let v_min_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
let v_min_arg: ast::Expr = $4;
let v_min_win_item: ast::Item = $6;
match v_min_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "min".to_string(),
            args: vec![v_min_arg],
            distinct: v_min_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_min_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "min".to_string(),
            args: vec![v_min_arg],
            distinct: v_min_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_min_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinSum '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 窗口/关键字函数片：SUM 支持 DISTINCT 与 OVER。
let v_sum_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
let v_sum_arg: ast::Expr = $4;
let v_sum_win_item: ast::Item = $6;
match v_sum_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "sum".to_string(),
            args: vec![v_sum_arg],
            distinct: v_sum_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_sum_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "sum".to_string(),
            args: vec![v_sum_arg],
            distinct: v_sum_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_sum_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinStddevPop '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: ast.AggFuncStddevPop, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: ast.AggFuncStddevPop, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 聚合/窗口剩余片：`STDDEV_POP([DISTINCT] expr)` 直译（含 `OVER` 窗口形态）。名称用上游显式写的 `ast.AggFuncStddevPop`（canonical 小写 `stddev_pop`），支持 `DISTINCT`。
let v_stddevpop_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
if v_stddevpop_distinct {
    // 片 37 MySQL 对齐：MySQL 26.10 STDDEV_POP 不接受 DISTINCT（1064）；
    // ALL/无修饰仍接受。
    yyerror(&@3, "syntax error: STDDEV_POP does not support DISTINCT");
    YYERROR();
}
let v_stddevpop_arg: ast::Expr = $4;
let v_stddevpop_win_item: ast::Item = $6;
match v_stddevpop_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "stddev_pop".to_string(),
            args: vec![v_stddevpop_arg],
            distinct: v_stddevpop_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_stddevpop_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "stddev_pop".to_string(),
            args: vec![v_stddevpop_arg],
            distinct: v_stddevpop_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_stddevpop_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinStddevSamp '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 聚合/窗口剩余片：`STDDEV_SAMP([DISTINCT] expr)` 直译（含 `OVER` 窗口形态）。上游名称取 `$1`（token 文本）；本片按 TiDB `ast.AggFuncStddevSamp` 常量写 canonical 小写 `stddev_samp`（与 SUM/COUNT 片同名约定），支持 `DISTINCT`。
let v_stddevsamp_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
if v_stddevsamp_distinct {
    // 片 37 MySQL 对齐：MySQL 26.10 STDDEV_SAMP 不接受 DISTINCT（1064）；
    // ALL/无修饰仍接受。
    yyerror(&@3, "syntax error: STDDEV_SAMP does not support DISTINCT");
    YYERROR();
}
let v_stddevsamp_arg: ast::Expr = $4;
let v_stddevsamp_win_item: ast::Item = $6;
match v_stddevsamp_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "stddev_samp".to_string(),
            args: vec![v_stddevsamp_arg],
            distinct: v_stddevsamp_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_stddevsamp_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "stddev_samp".to_string(),
            args: vec![v_stddevsamp_arg],
            distinct: v_stddevsamp_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_stddevsamp_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinVarPop '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: ast.AggFuncVarPop, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: ast.AggFuncVarPop, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 聚合/窗口剩余片：`VAR_POP([DISTINCT] expr)` 直译（含 `OVER` 窗口形态）。名称用上游显式写的 `ast.AggFuncVarPop`（canonical 小写 `var_pop`），支持 `DISTINCT`。
let v_varpop_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
if v_varpop_distinct {
    // 片 37 MySQL 对齐：MySQL 26.10 VAR_POP 不接受 DISTINCT（1064）；
    // ALL/无修饰仍接受。
    yyerror(&@3, "syntax error: VAR_POP does not support DISTINCT");
    YYERROR();
}
let v_varpop_arg: ast::Expr = $4;
let v_varpop_win_item: ast::Item = $6;
match v_varpop_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "var_pop".to_string(),
            args: vec![v_varpop_arg],
            distinct: v_varpop_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_varpop_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "var_pop".to_string(),
            args: vec![v_varpop_arg],
            distinct: v_varpop_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_varpop_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	builtinVarSamp '(' BuggyDefaultFalseDistinctOpt Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool), Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}, Distinct: $3.(bool)}
// C: 		}

// 聚合/窗口剩余片：`VAR_SAMP([DISTINCT] expr)` 直译（含 `OVER` 窗口形态）。上游名称取 `$1`（token 文本）；本片按 TiDB `ast.AggFuncVarSamp` 常量写 canonical 小写 `var_samp`（与 SUM/COUNT 片同名约定），支持 `DISTINCT`。
let v_varsamp_distinct = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: aggregate function distinct option");
        YYERROR();
        false
    }
};
if v_varsamp_distinct {
    // 片 37 MySQL 对齐：MySQL 26.10 VAR_SAMP 不接受 DISTINCT（1064）；
    // ALL/无修饰仍接受。
    yyerror(&@3, "syntax error: VAR_SAMP does not support DISTINCT");
    YYERROR();
}
let v_varsamp_arg: ast::Expr = $4;
let v_varsamp_win_item: ast::Item = $6;
match v_varsamp_win_item {
    ast::Item::Empty => {
        (yyval).expr = ast::Expr::AggregateFuncExpr(ast::AggregateFuncExpr {
            f: "var_samp".to_string(),
            args: vec![v_varsamp_arg],
            distinct: v_varsamp_distinct,
            order: None,
            filter: None,
            offset: @1.first,
        });
    }
    ast::Item::WindowSpec(v_varsamp_spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: "var_samp".to_string(),
            args: vec![v_varsamp_arg],
            distinct: v_varsamp_distinct,
            ignore_null: false,
            from_last: false,
            spec: v_varsamp_spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: aggregate function window (OVER)");
        YYERROR();
    }
}
}
|	"JSON_ARRAYAGG" '(' Expression ')' OptWindowingClause
	{

// C: 		if $5 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: *($5.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"JSON_ARRAYAGG" '(' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $6 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4}, Spec: *($6.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"JSON_OBJECTAGG" '(' Expression ',' Expression ')' OptWindowingClause
	{

// C: 		if $7 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3, $5}, Spec: *($7.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3, $5}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"JSON_OBJECTAGG" '(' "ALL" Expression ',' Expression ')' OptWindowingClause
	{

// C: 		if $8 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4, $6}, Spec: *($8.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4, $6}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"JSON_OBJECTAGG" '(' Expression ',' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $8 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3, $6}, Spec: *($8.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$3, $6}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"JSON_OBJECTAGG" '(' "ALL" Expression ',' "ALL" Expression ')' OptWindowingClause
	{

// C: 		if $9 != nil {
// C: 			$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$4, $7}, Spec: *($9.(*ast.WindowSpec))}
// C: 		} else {
// C: 			$$ = &ast.AggregateFuncExpr{F: $1, Args: []ast.ExprNode{$4, $7}}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OptGConcatSeparator:
	{

// C: 		$$ = ast.NewValueExpr(",", "", "")

// DML/查询杂项片：缺省分隔符由 `GROUP_CONCAT` 动作合成
// `ValueExpr(Str(","), offset: 0)`（上游同样合成节点）；此臂返回 Empty 表示
// “未显式写 SEPARATOR”。
(yyval).item = ast::Item::Empty;
}
|	"SEPARATOR" stringLit
	{

// C: 		$$ = ast.NewValueExpr($2, "", "")

// 显式分隔符：上游 `NewValueExpr($2)`；位置固定 0（见 GROUP_CONCAT 动作
// 注释：canonical 省略默认分隔符后仍要 AST 同构）。
let v_gc_sep_str: String = $2;
(yyval).item = ast::Item::Expr(ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Str(v_gc_sep_str),
    offset: 0,
}));
}

FunctionCallGeneric:
	identifier '(' UdfExprListOpt ')'
	{

// C: 		$$ = &ast.FuncCallExpr{
// C: 			FnName: model.NewCIStr($1),
// C: 			Args:   $3.([]ast.ExprNode),
// C: 		}

// 普通函数片：`f()` / `f(a)` / `f(a, b, …)`（非聚合）直译。
// `identifier` 是词法层的裸词/反引号标识符（保留原文拼写），因此
// FnName 保留大小写；Tp 恒为 Generic。TiDB 节点无位置字段，offset 取
// 函数名起点（`@1.first`）。
let v_fc_name: String = $1;
let v_fc_args = match yyframe[(3) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: function call arguments");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: ast::FuncCallExprType::Generic,
    schema: String::new(),
    fn_name: v_fc_name,
    args: v_fc_args,
    offset: @1.first,
    interval_op: false,
});
}
|	Identifier '.' Identifier '(' ExpressionListOpt ')'
	{

// C: 		var tp ast.FuncCallExprType
// C: 		if isInTokenMap($3) {
// C: 			tp = ast.FuncCallExprTypeKeyword
// C: 		} else {
// C: 			tp = ast.FuncCallExprTypeGeneric
// C: 		}
// C: 		$$ = &ast.FuncCallExpr{
// C: 			Tp:     tp,
// C: 			Schema: model.NewCIStr($1),
// C: 			FnName: model.NewCIStr($3),
// C: 			Args:   $5.([]ast.ExprNode),
// C: 		}

// 片 38：模式限定函数 `db.f(...)` 直译（`FuncCallExpr.schema` 已有字段）。
// `isInTokenMap` 以函数名关键字集合近似（Keyword 影响 canonical 是否裸写）；
// 参数表按 MySQL 语法为 `ExpressionListOpt`（不接受 UDF 实参别名）。
let v_sqf_schema: String = $1;
let v_sqf_name: String = $3;
let v_sqf_args = match yyframe[(5) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@5, "unsupported: function call arguments");
        YYERROR();
        Vec::new()
    }
};
let v_sqf_tp = if ast::is_keyword_function_name(&v_sqf_name) {
    ast::FuncCallExprType::Keyword
} else {
    ast::FuncCallExprType::Generic
};
$$ = ast::Expr::FuncCallExpr(ast::FuncCallExpr {
    tp: v_sqf_tp,
    schema: v_sqf_schema,
    fn_name: v_sqf_name,
    args: v_sqf_args,
    interval_op: false,
    offset: @1.first,
});
}

FuncDatetimePrec:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'(' ')'
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'(' intLit ')'
	{

// C: 		expr := ast.NewValueExpr($2, parser.charset, parser.collation)
// C: 		$$ = expr

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TimeUnit:
	TimestampUnit
|	"SECOND_MICROSECOND"
	{

// C: 		$$ = ast.TimeUnitSecondMicrosecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::SecondMicrosecond);
}
|	"MINUTE_MICROSECOND"
	{

// C: 		$$ = ast.TimeUnitMinuteMicrosecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::MinuteMicrosecond);
}
|	"MINUTE_SECOND"
	{

// C: 		$$ = ast.TimeUnitMinuteSecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::MinuteSecond);
}
|	"HOUR_MICROSECOND"
	{

// C: 		$$ = ast.TimeUnitHourMicrosecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::HourMicrosecond);
}
|	"HOUR_SECOND"
	{

// C: 		$$ = ast.TimeUnitHourSecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::HourSecond);
}
|	"HOUR_MINUTE"
	{

// C: 		$$ = ast.TimeUnitHourMinute

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::HourMinute);
}
|	"DAY_MICROSECOND"
	{

// C: 		$$ = ast.TimeUnitDayMicrosecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::DayMicrosecond);
}
|	"DAY_SECOND"
	{

// C: 		$$ = ast.TimeUnitDaySecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::DaySecond);
}
|	"DAY_MINUTE"
	{

// C: 		$$ = ast.TimeUnitDayMinute

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::DayMinute);
}
|	"DAY_HOUR"
	{

// C: 		$$ = ast.TimeUnitDayHour

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::DayHour);
}
|	"YEAR_MONTH"
	{

// C: 		$$ = ast.TimeUnitYearMonth

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::YearMonth);
}

TimestampUnit:
	"MICROSECOND"
	{

// C: 		$$ = ast.TimeUnitMicrosecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Microsecond);
}
|	"SECOND"
	{

// C: 		$$ = ast.TimeUnitSecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Second);
}
|	"MINUTE"
	{

// C: 		$$ = ast.TimeUnitMinute

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Minute);
}
|	"HOUR"
	{

// C: 		$$ = ast.TimeUnitHour

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Hour);
}
|	"DAY"
	{

// C: 		$$ = ast.TimeUnitDay

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Day);
}
|	"WEEK"
	{

// C: 		$$ = ast.TimeUnitWeek

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Week);
}
|	"MONTH"
	{

// C: 		$$ = ast.TimeUnitMonth

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Month);
}
|	"QUARTER"
	{

// C: 		$$ = ast.TimeUnitQuarter

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Quarter);
}
|	"YEAR"
	{

// C: 		$$ = ast.TimeUnitYear

// 算术补全片：时间单位直译（`Item::TimeUnit`）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Year);
}
|	"SQL_TSI_SECOND"
	{

// C: 		$$ = ast.TimeUnitSecond

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Second);
}
|	"SQL_TSI_MINUTE"
	{

// C: 		$$ = ast.TimeUnitMinute

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Minute);
}
|	"SQL_TSI_HOUR"
	{

// C: 		$$ = ast.TimeUnitHour

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Hour);
}
|	"SQL_TSI_DAY"
	{

// C: 		$$ = ast.TimeUnitDay

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Day);
}
|	"SQL_TSI_WEEK"
	{

// C: 		$$ = ast.TimeUnitWeek

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Week);
}
|	"SQL_TSI_MONTH"
	{

// C: 		$$ = ast.TimeUnitMonth

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Month);
}
|	"SQL_TSI_QUARTER"
	{

// C: 		$$ = ast.TimeUnitQuarter

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Quarter);
}
|	"SQL_TSI_YEAR"
	{

// C: 		$$ = ast.TimeUnitYear

// 算术补全片：时间单位直译（`Item::TimeUnit`）；`SQL_TSI_*` 同义拼写折叠为基础单位（上游动作同款）。
(yyval).item = ast::Item::TimeUnit(ast::TimeUnit::Year);
}

ExpressionOpt:
	{

// C: 		$$ = nil

// CASE 片：`CASE WHEN …`（搜索 CASE）没有被比较表达式；上游 `nil` 在本片用
// `Expr::Empty` 哨兵表示（`SimpleExpr` 的 Empty 另有显式拒绝，不会混淆）。
$$ = ast::Expr::Empty;
}
|	Expression

WhenClauseList:
	WhenClause
	{

// C: 		$$ = []*ast.WhenClause{$1.(*ast.WhenClause)}

let v_when: ast::Item = $1;
$$ = match v_when {
    ast::Item::WhenClause(w) => ast::Item::WhenClauses(vec![w]),
    _ => {
        yyerror(&@1, "unsupported: CASE WHEN clause");
        YYERROR();
        ast::Item::Empty
    }
};
}
|	WhenClauseList WhenClause
	{

// C: 		$$ = append($1.([]*ast.WhenClause), $2.(*ast.WhenClause))

let mut v_whens = match yyframe[(1) - 1].take_when_clauses() {
    Some(w) => w,
    None => {
        yyerror(&@1, "unsupported: CASE WHEN clause list");
        YYERROR();
        Vec::new()
    }
};
let v_when: ast::Item = $2;
match v_when {
    ast::Item::WhenClause(w) => v_whens.push(w),
    _ => {
        yyerror(&@2, "unsupported: CASE WHEN clause");
        YYERROR();
    }
}
$$ = ast::Item::WhenClauses(v_whens);
}

WhenClause:
	"WHEN" Expression "THEN" Expression
	{

// C: 		$$ = &ast.WhenClause{
// C: 			Expr:   $2,
// C: 			Result: $4,
// C: 		}

// CASE 片：`offset` 取 `WHEN` 关键字起点（TiDB 节点无位置字段）。
let v_when_expr: ast::Expr = $2;
let v_when_result: ast::Expr = $4;
$$ = ast::Item::WhenClause(ast::WhenClause {
    expr: Box::new(v_when_expr),
    result: Box::new(v_when_result),
    offset: @1.first,
});
}

ElseOpt:
	/* empty */
	{

// C: 		$$ = nil

// 上游 `nil`（无 ELSE）；本片用 Item::Empty 表示。
$$ = ast::Item::Empty;
}
|	"ELSE" Expression
	{

// C: 		$$ = $2

let v_else_expr: ast::Expr = $2;
$$ = ast::Item::Expr(v_else_expr);
}

CastType:
	"BINARY" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeVarString)
// C: 		tp.SetFlen($2.(int)) // TODO: Flen should be the flen of expression
// C: 		if tp.GetFlen() != types.UnspecifiedLength {
// C: 			tp.SetType(mysql.TypeString)
// C: 		}
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// DDL 类型片：`CAST(x AS BINARY[(n)])`。上游：无长度 TypeVarString、
// 有长度改 TypeString，均置 BinaryFlag（canonical 依 `binary` 输出 BINARY）。
let v_bin_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let v_bin_tp = if v_bin_len != -1 {
    ast::FieldTypeTp::String
} else {
    ast::FieldTypeTp::VarString
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_bin_tp,
    flen: v_bin_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	Char OptFieldLen OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeVarString)
// C: 		tp.SetFlen($2.(int)) // TODO: Flen should be the flen of expression
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 			tp.SetCharset(charset.CharsetBin)
// C: 			tp.SetCollate(charset.CollationBin)
// C: 		} else if tp.GetCharset() != "" {
// C: 			co, err := charset.GetDefaultCollation(tp.GetCharset())
// C: 			if err != nil { … }
// C: 			tp.SetCollate(co)
// C: 			parser.explicitCharset = true
// C: 		} else {
// C: 			tp.SetCharset(parser.charset)
// C: 			tp.SetCollate(parser.collation)
// C: 		}
// C: 		$$ = tp

// CAST 片：`CHAR[(n)]`。上游无长度时是 `TypeVarString`、有长度时改
// `TypeString`（本片保留该区分，供 canonical 重建 `CHAR` / `CHAR(n)`）。
// 片 37 MySQL 对齐：MySQL 接受 `CHAR[(n)] BINARY`（映射 BinaryFlag，
// canonical 归一为 `BINARY[(n)]`，与 DDL 的 `CHAR BINARY` 同口径）；
// `CHAR … CHARACTER SET/CHARSET` 仍显式拒绝（FieldType 不收字符集）。
let v_char_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let v_char_opt: ast::Item = $3;
let v_char_ob = match v_char_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: CAST target type CHAR with charset/BINARY");
        YYERROR();
        ast::OptBinary::default()
    }
};
let v_char_tp = if v_char_len != -1 {
    ast::FieldTypeTp::String
} else {
    ast::FieldTypeTp::VarString
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_char_tp,
    flen: v_char_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_char_ob.binary,
    charset: v_char_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	NChar OptFieldLen
	{

// 片 37 MySQL 对齐：MySQL 26.10 CAST/CONVERT 接受 `NCHAR[(n)]`（拒绝
// `NCHAR BINARY` / `NCHAR CHARACTER SET`）。AST 与 CHAR 同形（无字符集
// 载荷），canonical 归一为 `CHAR[(n)]`，再解析同构。
let v_nchar_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let v_nchar_tp = if v_nchar_len != -1 {
    ast::FieldTypeTp::String
} else {
    ast::FieldTypeTp::VarString
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_nchar_tp,
    flen: v_nchar_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DATE"
	{

// C: 		tp := types.NewFieldType(mysql.TypeDate)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// CAST 片：默认长度/小数位由 CAST/CONVERT 动作按
// `mysql.GetDefaultFieldLengthAndDecimalForCast` 补齐（Date → (10, 0)）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Date,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"YEAR"
	{

// C: 		tp := types.NewFieldType(mysql.TypeYear)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// 算术补全片：`CAST(x AS YEAR)`。`TypeYear` 不在
// `GetDefaultFieldLengthAndDecimalForCast` 默认表里（返回 -1/-1），长度
// 保持未指定；上游 charset/BinaryFlag 不镜像（与 DATE/DATETIME 臂同口径）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Year,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DATETIME" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeDatetime)
// C: 		flen, _ := mysql.GetDefaultFieldLengthAndDecimalForCast(mysql.TypeDatetime)
// C: 		tp.SetFlen(flen)
// C: 		tp.SetDecimal($2.(int))
// C: 		if tp.GetDecimal() > 0 {
// C: 			tp.SetFlen(tp.GetFlen() + 1 + tp.GetDecimal())
// C: 		}
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// CAST 片：`DATETIME[(fsp)]`；上游以 19 为基准，小数位 > 0 时
// `flen += 1 + decimal`。未指定小数位保留 -1，由 CAST 动作补成 0。
let v_dt_dec = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let mut v_dt_flen: i64 = 19;
if v_dt_dec > 0 {
    v_dt_flen += 1 + v_dt_dec;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Datetime,
    flen: v_dt_flen,
    decimal: v_dt_dec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DECIMAL" FloatOpt
	{

// C: 		fopt := $2.(*ast.FloatOpt)
// C: 		tp := types.NewFieldType(mysql.TypeNewDecimal)
// C: 		tp.SetFlen(fopt.Flen)
// C: 		tp.SetDecimal(fopt.Decimal)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// CAST 片：`DECIMAL[(p[, s])]`；未指定的 p/s 保留 -1，由 CAST 动作补成
// (10, 0)（`GetDefaultFieldLengthAndDecimalForCast(TypeNewDecimal)`）。
let v_dec_fopt_item: ast::Item = $2;
let (v_dec_flen, v_dec_scale) = match v_dec_fopt_item {
    ast::Item::FloatOpt { flen, decimal } => (flen, decimal),
    _ => {
        yyerror(&@2, "unsupported: CAST target type precision");
        YYERROR();
        (-1, -1)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::NewDecimal,
    flen: v_dec_flen,
    decimal: v_dec_scale,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"TIME" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeDuration)
// C: 		flen, _ := mysql.GetDefaultFieldLengthAndDecimalForCast(mysql.TypeDuration)
// C: 		tp.SetFlen(flen)
// C: 		tp.SetDecimal($2.(int))
// C: 		if tp.GetDecimal() > 0 {
// C: 			tp.SetFlen(tp.GetFlen() + 1 + tp.GetDecimal())
// C: 		}
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// CAST 片：`TIME[(fsp)]`（TypeDuration）；基准 10，小数位 > 0 时
// `flen += 1 + decimal`。
let v_time_dec = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let mut v_time_flen: i64 = 10;
if v_time_dec > 0 {
    v_time_flen += 1 + v_time_dec;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Duration,
    flen: v_time_flen,
    decimal: v_time_dec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"SIGNED" OptInteger
	{

// C: 		tp := types.NewFieldType(mysql.TypeLonglong)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// CAST 片：`SIGNED [INTEGER]` → TypeLonglong（默认长度 22 / 小数位 0 由
// CAST 动作补齐；`OptInteger` 的 INT/INTEGER 拼写不进 AST）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Longlong,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"UNSIGNED" OptInteger
	{

// C: 		tp := types.NewFieldType(mysql.TypeLonglong)
// C: 		tp.AddFlag(mysql.UnsignedFlag | mysql.BinaryFlag)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// CAST 片：`UNSIGNED [INTEGER]` → TypeLonglong + UnsignedFlag（canonical
// 输出 `UNSIGNED`，与 `SIGNED` 靠 `unsigned` 布尔区分）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Longlong,
    flen: -1,
    decimal: -1,
    unsigned: true,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"JSON"
	{

// C: 		tp := types.NewFieldType(mysql.TypeJSON)
// C: 		tp.AddFlag(mysql.BinaryFlag | mysql.ParseToJSONFlag)
// C: 		tp.SetCharset(mysql.DefaultCharset)
// C: 		tp.SetCollate(mysql.DefaultCollationName)
// C: 		$$ = tp

// 算术补全片：`CAST(x AS JSON)`。`TypeJSON` 的默认 (flen, decimal) =
// (4194304, 0)（约 4M），由 CAST/CONVERT 动作的默认值补齐；上游
// ParseToJSONFlag/charset 不镜像（与 DATE 臂同口径）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Json,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DOUBLE"
	{

// C: 		tp := types.NewFieldType(mysql.TypeDouble)
// C: 		flen, decimal := mysql.GetDefaultFieldLengthAndDecimalForCast(mysql.TypeDouble)
// C: 		tp.SetFlen(flen)
// C: 		tp.SetDecimal(decimal)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// 算术补全片：`CAST(x AS DOUBLE)`。上游在臂内直接写默认值 (22, -1)
// （`GetDefaultFieldLengthAndDecimalForCast(TypeDouble)`），不接输入精度。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Double,
    flen: 22,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DOUBLE" "PRECISION"
	{

// 算术补全片（adapt 增补臂）：`CAST(x AS DOUBLE PRECISION)`。TiDB v8.5
// `CastType` 没有 `DOUBLE PRECISION` 备选（MySQL 官方语法有），本片按任务
// 口径接受：与 `"DOUBLE"` 臂同型（`TypeDouble` (22, -1)），属**接受面扩展**
// ，canonical 统一输出 `DOUBLE`。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Double,
    flen: 22,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"FLOAT" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeFloat)
// C: 		fopt := $2.(*ast.FloatOpt)
// C: 		if fopt.Flen >= 54 { … } else if fopt.Flen >= 25 { tp = TypeDouble }
// C: 		flen, decimal := mysql.GetDefaultFieldLengthAndDecimalForCast(tp.GetType())
// C: 		tp.SetFlen(flen)
// C: 		tp.SetDecimal(decimal)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// 算术补全片：`CAST(x AS FLOAT[(p)])`。输入精度只影响类型改判
// （`p >= 25` 改 `TypeDouble`；`p >= 54` 报 `Too-big precision`，与 MySQL
// 一致）；flen/decimal 恒为对应类型的默认值 (12, -1) / (22, -1)，输入的
// 精度不进入 AST（上游同款：精度被丢弃）。
// 片 37 MySQL 对齐：MySQL 26.10 的 CAST/CONVERT 目标只接受 `FLOAT[(p)]`，
// `FLOAT(p, s)` 为 1064 语法错误；这里改用与 `OptFieldLen` 同形的可选
// 单精度参数（不再接 `FloatOpt` 的 Precision 臂）。
let v_flt_flen = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type precision");
        YYERROR();
        -1
    }
};
// 片 41：MySQL 26.10 语法层接受 `FLOAT(54)`（执行层再报 1426）；解析器
// 不做精度上限拒绝，按 `p >= 25` 归一为 DOUBLE。
let v_flt_tp = if v_flt_flen >= 25 {
    ast::FieldTypeTp::Double
} else {
    ast::FieldTypeTp::Float
};
let (v_flt_dflen, v_flt_ddec) = v_flt_tp.default_flen_decimal_for_cast();
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_flt_tp,
    flen: v_flt_dflen,
    decimal: v_flt_ddec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"REAL"
	{

// C: 		var tp *types.FieldType
// C: 		if parser.lexer.GetSQLMode().HasRealAsFloatMode() { tp = TypeFloat } else { tp = TypeDouble }
// C: 		flen, decimal := mysql.GetDefaultFieldLengthAndDecimalForCast(tp.GetType())
// C: 		tp.SetFlen(flen)
// C: 		tp.SetDecimal(decimal)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// 算术补全片：`CAST(x AS REAL)`。上游按 `REAL_AS_FLOAT` sql_mode 二选一；
// 本片不建模 sql_mode，按默认（无该 mode）取 `TypeDouble` (22, -1)——
// 与 DDL 类型片 `REAL`→`Double` 的归一一致（偏差已记 docs）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Double,
    flen: 22,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"VECTOR" OptVectorElementType OptFieldLen
	{

// C: 		elementType := $2.(*ast.VectorElementType)
// C: 		if elementType.Tp != mysql.TypeFloat { … }
// C: 		tp := types.NewFieldType(mysql.TypeTiDBVectorFloat32)
// C: 		tp.SetFlen($3.(int))
// C: 		tp.SetDecimal(0)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// CAST 片：TiDB 专有 `VECTOR` 目标类型——显式拒绝。
yyerror(&@1, "unsupported: CAST target type (VECTOR)");
YYERROR();
}
|	"VARCHAR" OptFieldLen
	{

// 片 37 MySQL 对齐：MySQL 26.10 的 CAST/CONVERT 不接受 VARCHAR（1064，
// 与 CONVERT 共用 CastType）。原 adapt 增补臂接受面过宽，现显式语法拒绝。
  yyerror(&@1, "syntax error: CAST target type VARCHAR is not supported by MySQL");
  YYERROR();
}
|	"TEXT" OptFieldLen
	{

// 片 37 MySQL 对齐：MySQL 26.10 的 CAST/CONVERT 不接受 TEXT（1064）。
  yyerror(&@1, "syntax error: CAST target type TEXT is not supported by MySQL");
  YYERROR();
}
|	"TIMESTAMP" OptFieldLen
	{

// 片 37 MySQL 对齐：MySQL 26.10 的 CAST/CONVERT 不接受 TIMESTAMP（1064；
// 与 DATETIME 同形但不在 CAST 目标集合里）。
  yyerror(&@1, "syntax error: CAST target type TIMESTAMP is not supported by MySQL");
  YYERROR();
}

Priority:
	"LOW_PRIORITY"
	{

// C: 		$$ = mysql.LowPriority

// DML/查询杂项片：`mysql.PriorityEnum` 直译（`Item::Priority`）。目前只有
// `DELETE` 消费该值（`DeleteStmt.priority`）；UPDATE/INSERT 的防御校验仍
// 显式拒绝非空优先级（不静默丢修饰）。
(yyval).item = ast::Item::Priority(ast::Priority::LowPriority);
}
|	"HIGH_PRIORITY"
	{

// C: 		$$ = mysql.HighPriority

(yyval).item = ast::Item::Priority(ast::Priority::HighPriority);
}
|	"DELAYED"
	{

// C: 		$$ = mysql.DelayedPriority

(yyval).item = ast::Item::Priority(ast::Priority::DelayedPriority);
}

PriorityOpt:
	{

// C: 		$$ = mysql.NoPriority

// 上游 `NoPriority`（0）；本片用 Item::Empty 表示“未写优先级”。
(yyval).item = ast::Item::Empty;
}
|	Priority
	{

// C: 上游无动作（`$$ = $1`）。`Priority` 三个臂均已直译为 `Item::Priority`，
// 这里原样上传；由各 DML 规则决定消费或显式拒绝。
let v_priority_item: ast::Item = $1;
match v_priority_item {
    ast::Item::Priority(_) => (yyval).item = v_priority_item,
    _ => {
        yyerror(&@1, "unsupported: statement priority");
        YYERROR();
    }
}
}

TableName:
	Identifier
	{


// C: 		$$ = &ast.TableName{Name: model.NewCIStr($1)}

let name: String = $1;
$$ = ast::Item::TableName(ast::TableName { schema: String::new(), name, partition_names: Vec::new(), index_hints: Vec::new(),});
}
|	Identifier '.' Identifier
	{


// C: 		schema := $1
// C: 		if isInCorrectIdentifierName(schema) {
// C: 			yylex.AppendError(ErrWrongDBName.GenWithStackByArgs(schema))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.TableName{Schema: model.NewCIStr(schema), Name: model.NewCIStr($3)}

let schema: String = $1;
let name: String = $3;
$$ = ast::Item::TableName(ast::TableName { schema, name, partition_names: Vec::new(), index_hints: Vec::new(),});
}
|	'*' '.' Identifier
	{


// C: 		$$ = &ast.TableName{Schema: model.NewCIStr("*"), Name: model.NewCIStr($3)}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: *.* table name");
  YYERROR();
}

TableNameList:
	TableName
	{

// C: 		tbl := []*ast.TableName{$1.(*ast.TableName)}
// C: 		$$ = tbl

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::TableName(t) => ast::Item::TableNames(vec![t]),
    _ => {
        yyerror(&@1, "unsupported: table name");
        YYERROR();
        ast::Item::TableNames(Vec::new())
    }
};
}
|	TableNameList ',' TableName
	{

// C: 		$$ = append($1.([]*ast.TableName), $3.(*ast.TableName))

let mut v_list = match yyframe[(1) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_tn_item: ast::Item = $3;
match v_tn_item {
    ast::Item::TableName(t) => v_list.push(t),
    _ => {
        yyerror(&@3, "unsupported: table name");
        YYERROR();
    }
}
$$ = ast::Item::TableNames(v_list);
}

TableNameOptWild:
	Identifier OptWild
	{

// C: 		$$ = &ast.TableName{Name: model.NewCIStr($1)}

// DML/查询杂项片：多表 DELETE 的左值表清单。`OptWild`（`t.*` 形式）只是
// MySQL 兼容占位（上游 AST 不记录），canonical 省略 `.*`。
let v_tnw_name: String = $1;
(yyval).item = ast::Item::TableName(ast::TableName {
    schema: String::new(),
    name: v_tnw_name,
    index_hints: Vec::new(),
    partition_names: Vec::new(),
});
}
|	Identifier '.' Identifier OptWild
	{

// C: 		$$ = &ast.TableName{Schema: model.NewCIStr($1), Name: model.NewCIStr($3)}

let v_tnw_schema: String = $1;
let v_tnw_name: String = $3;
(yyval).item = ast::Item::TableName(ast::TableName {
    schema: v_tnw_schema,
    name: v_tnw_name,
    index_hints: Vec::new(),
    partition_names: Vec::new(),
});
}

TableAliasRefList:
	TableNameOptWild
	{

// C: 		tbl := []*ast.TableName{$1.(*ast.TableName)}
// C: 		$$ = tbl

let v_tarl_item: ast::Item = $1;
match v_tarl_item {
    ast::Item::TableName(t) => (yyval).item = ast::Item::TableNames(vec![t]),
    _ => {
        yyerror(&@1, "unsupported: DELETE table list");
        YYERROR();
    }
}
}
|	TableAliasRefList ',' TableNameOptWild
	{

// C: 		$$ = append($1.([]*ast.TableName), $3.(*ast.TableName))

let mut v_tarl_list = match yyframe[(1) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: DELETE table list");
        YYERROR();
        Vec::new()
    }
};
let v_tarl_next: ast::Item = $3;
match v_tarl_next {
    ast::Item::TableName(t) => v_tarl_list.push(t),
    _ => {
        yyerror(&@3, "unsupported: DELETE table name");
        YYERROR();
    }
}
(yyval).item = ast::Item::TableNames(v_tarl_list);
}

OptWild:
	%prec empty
	{}
|	'.' '*'
	{}

QuickOptional:
	%prec empty
	{

// C: 		$$ = false

(yyval).item = ast::Item::Bool(false);
}
|	"QUICK"
	{

// C: 		$$ = true

// DML/查询杂项片：`DELETE QUICK` 直译（`DeleteStmt.quick`）。
(yyval).item = ast::Item::Bool(true);
}

/***************************Prepared Statement Start******************************
 * See https://dev.mysql.com/doc/refman/5.7/en/prepare.html
 * Example:
 * PREPARE stmt_name FROM 'SELECT SQRT(POW(?,2) + POW(?,2)) AS hypotenuse';
 * OR
 * SET @s = 'SELECT SQRT(POW(?,2) + POW(?,2)) AS hypotenuse';
 * PREPARE stmt_name FROM @s;
 */
PreparedStmt:
	"PREPARE" Identifier "FROM" PrepareSQL
	{

// C: 		var sqlText string
// C: 		var sqlVar *ast.VariableExpr
// C: 		switch x := $4.(type) {
// C: 		case string:
// C: 			sqlText = x
// C: 		case *ast.VariableExpr:
// C: 			sqlVar = x
// C: 		}
// C: 		$$ = &ast.PrepareStmt{
// C: 			Name:    $2,
// C: 			SQLText: sqlText,
// C: 			SQLVar:  sqlVar,
// C: 		}

let v_name: String = $2;
let v_prep = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::Str(v_sql_text) => ast::PrepareStmt {
        name: v_name,
        sql_text: v_sql_text,
        sql_var: None,
        offset: @1.first,
    },
    ast::Item::Expr(ast::Expr::VariableExpr(v)) => ast::PrepareStmt {
        name: v_name,
        sql_text: String::new(),
        sql_var: Some(v),
        offset: @1.first,
    },
    _ => { yyerror(&@4, "unsupported: PREPARE source"); YYERROR(); ast::PrepareStmt::default() }
};
(yyval).statement = ast::Statement::Prepare(Box::new(v_prep));
}

PrepareSQL:
	stringLit
	{

// C: 		$$ = $1

let v_sql: String = $1;
(yyval).item = ast::Item::Str(v_sql);
}
|	UserVariable
	{

// C: 		$$ = $1

let v_var: ast::Expr = $1;
(yyval).item = ast::Item::Expr(v_var);
}


/*
 * See https://dev.mysql.com/doc/refman/5.7/en/execute.html
 * Example:
 * EXECUTE stmt1 USING @a, @b;
 * OR
 * EXECUTE stmt1;
 */
ExecuteStmt:
	"EXECUTE" Identifier
	{

// C: 		$$ = &ast.ExecuteStmt{Name: $2}

let v_name: String = $2;
(yyval).statement = ast::Statement::Execute(Box::new(ast::ExecuteStmt {
    name: v_name,
    using_vars: Vec::new(),
    offset: @1.first,
}));
}
|	"EXECUTE" Identifier "USING" UserVariableList
	{

// C: 		$$ = &ast.ExecuteStmt{
// C: 			Name:      $2,
// C: 			UsingVars: $4.([]ast.ExprNode),
// C: 		}

let v_name: String = $2;
let v_vars = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::ExprList(v) => v,
    _ => { yyerror(&@4, "unsupported: EXECUTE USING variables"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::Execute(Box::new(ast::ExecuteStmt {
    name: v_name,
    using_vars: v_vars,
    offset: @1.first,
}));
}

UserVariableList:
	UserVariable
	{

// C: 		$$ = []ast.ExprNode{$1}

let v_var: ast::Expr = $1;
(yyval).item = ast::Item::ExprList(vec![v_var]);
}
|	UserVariableList ',' UserVariable
	{

// C: 		$$ = append($1.([]ast.ExprNode), $3)

let mut v_vars = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::ExprList(v) => v,
    _ => { yyerror(&@1, "unsupported: user variable list"); YYERROR(); Vec::new() }
};
let v_var: ast::Expr = $3;
v_vars.push(v_var);
(yyval).item = ast::Item::ExprList(v_vars);
}

DeallocateStmt:
	DeallocateSym "PREPARE" Identifier
	{

// C: 		$$ = &ast.DeallocateStmt{Name: $3}

let v_name: String = $3;
(yyval).statement = ast::Statement::Deallocate(Box::new(ast::DeallocateStmt {
    name: v_name,
    offset: @1.first,
}));
}


DeallocateSym:
	"DEALLOCATE"
|	"DROP"

RollbackStmt:
	"ROLLBACK" WorkOpt
	{

// C: 		$$ = &ast.RollbackStmt{}

(yyval).statement = ast::Statement::Rollback(Box::new(ast::RollbackStmt {
    completion_type: ast::CompletionType::Default,
    savepoint_name: String::new(),
    offset: @1.first,
}));
}
|	"ROLLBACK" WorkOpt CompletionTypeWithinTransaction
	{

// C: 		$$ = &ast.RollbackStmt{CompletionType: $2.(ast.CompletionType)}

let v_completion = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::CompletionType(c) => c,
    _ => { yyerror(&@3, "unsupported: ROLLBACK completion type"); YYERROR(); ast::CompletionType::Default }
};
(yyval).statement = ast::Statement::Rollback(Box::new(ast::RollbackStmt {
    completion_type: v_completion,
    savepoint_name: String::new(),
    offset: @1.first,
}));
}
|	"ROLLBACK" WorkOpt "TO" Identifier
	{

// C: 		$$ = &ast.RollbackStmt{SavepointName: $3}

let v_name: String = $4;
(yyval).statement = ast::Statement::Rollback(Box::new(ast::RollbackStmt {
    completion_type: ast::CompletionType::Default,
    savepoint_name: v_name,
    offset: @1.first,
}));
}
|	"ROLLBACK" WorkOpt "TO" "SAVEPOINT" Identifier
	{

// C: 		$$ = &ast.RollbackStmt{SavepointName: $4}

let v_name: String = $5;
(yyval).statement = ast::Statement::Rollback(Box::new(ast::RollbackStmt {
    completion_type: ast::CompletionType::Default,
    savepoint_name: v_name,
    offset: @1.first,
}));
}

CompletionTypeWithinTransaction:
	"AND" "CHAIN" "NO" "RELEASE"
	{

// C: 		$$ = ast.CompletionTypeChain

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Chain);
}
|	"AND" "NO" "CHAIN" "RELEASE"
	{

// C: 		$$ = ast.CompletionTypeRelease

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Release);
}
|	"AND" "NO" "CHAIN" "NO" "RELEASE"
	{

// C: 		$$ = ast.CompletionTypeDefault

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Default);
}
|	"AND" "CHAIN"
	{

// C: 		$$ = ast.CompletionTypeChain

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Chain);
}
|	"AND" "NO" "CHAIN"
	{

// C: 		$$ = ast.CompletionTypeDefault

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Default);
}
|	"RELEASE"
	{

// C: 		$$ = ast.CompletionTypeRelease

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Release);
}
|	"NO" "RELEASE"
	{

// C: 		$$ = ast.CompletionTypeDefault

(yyval).item = ast::Item::CompletionType(ast::CompletionType::Default);
}


ShutdownStmt:
	"SHUTDOWN"
	{

// C: 		$$ = &ast.ShutdownStmt{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RestartStmt:
	"RESTART"
	{

// C: 		$$ = &ast.RestartStmt{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

HelpStmt:
	"HELP" stringLit
	{

// C: 		$$ = &ast.HelpStmt{Topic: $2}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SelectStmtBasic:
	"SELECT" SelectStmtOpts SelectStmtFieldList
	{


// C: 		st := &ast.SelectStmt{
// C: 			SelectStmtOpts: $2.(*ast.SelectStmtOpts),
// C: 			Distinct:       $2.(*ast.SelectStmtOpts).Distinct,
// C: 			Fields:         $3.(*ast.FieldList),
// C: 			Kind:           ast.SelectStmtKindSelect,
// C: 		}
// C: 		if st.SelectStmtOpts.TableHints != nil {
// C: 			st.TableHints = st.SelectStmtOpts.TableHints
// C: 		}
// C: 		if $4 != nil {
// C: 			st.Having = $4.(*ast.HavingClause)
// C: 		}
// C: 		$$ = st

let opts_item: ast::Item = $2;
let opts = match opts_item {
    ast::Item::SelectStmtOpts(o) => o,
    _ => {
        yyerror(&@2, "unsupported: SELECT options");
        YYERROR();
        ast::SelectStmtOpts::default()
    }
};
let fields_item: ast::Item = $3;
let v_fields = match fields_item {
    ast::Item::FieldList(f) => f,
    _ => {
        yyerror(&@3, "unsupported: SELECT field list");
        YYERROR();
        ast::FieldList::default()
    }
};
let mut st = ast::SelectStmt::default();
st.distinct = opts.distinct;
st.select_stmt_opts = opts;
st.fields = v_fields;
st.kind = ast::SelectStmtKind::Select;
$$ = ast::Item::SelectStmt(st);
}

SelectStmtFromDualTable:
	SelectStmtBasic FromDual WhereClauseOptional
	{


// C: 		st := $1.(*ast.SelectStmt)
// C: 		lastField := st.Fields.Fields[len(st.Fields.Fields)-1]
// C: 		if lastField.Expr != nil && lastField.AsName.O == "" {
// C: 			lastEnd := yyS[yypt-1].offset - 1
// C: 			lastField.SetText(parser.lexer.client, parser.src[lastField.Offset:lastEnd])
// C: 		}
// C: 		if $3 != nil {
// C: 			st.Where = $3.(ast.ExprNode)
// C: 		}

// DML/查询杂项片：`SELECT … FROM DUAL [WHERE …]` 直译。上游 AST 不记录
// DUAL（`From` 保持 `nil`），canonical unparse 因此省略 `FROM DUAL`；
// `FromDual` 无动作（只做语法占位）。
let v_dual_st_item: ast::Item = $1;
let mut v_dual_st = match v_dual_st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
let v_dual_where_item: ast::Item = $3;
match v_dual_where_item {
    ast::Item::Empty => {}
    ast::Item::Expr(cond) => v_dual_st.where_clause = Some(cond),
    _ => {
        yyerror(&@3, "unsupported: WHERE clause");
        YYERROR();
    }
}
(yyval).item = ast::Item::SelectStmt(v_dual_st);
}

SelectStmtFromTable:
	SelectStmtBasic "FROM" TableRefsClause WhereClauseOptional SelectStmtGroup HavingClause WindowClauseOptional
	{


// C: 		st := $1.(*ast.SelectStmt)
// C: 		st.From = $3.(*ast.TableRefsClause)
// C: 		lastField := st.Fields.Fields[len(st.Fields.Fields)-1]
// C: 		if lastField.Expr != nil && lastField.AsName.O == "" {
// C: 			lastEnd := parser.endOffset(&yyS[yypt-5])
// C: 			lastField.SetText(parser.lexer.client, parser.src[lastField.Offset:lastEnd])
// C: 		}
// C: 		if $4 != nil {
// C: 			st.Where = $4.(ast.ExprNode)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.GroupBy = $5.(*ast.GroupByClause)
// C: 		}
// C: 		if $6 != nil {
// C: 			st.Having = $6.(*ast.HavingClause)
// C: 		}
// C: 		if $7 != nil {
// C: 			st.WindowSpecs = ($7.([]ast.WindowSpec))
// C: 		}
// C: 		$$ = st

let st_item: ast::Item = $1;
let mut st = match st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
let from_item: ast::Item = $3;
match from_item {
    ast::Item::TableRefsClause(t) => st.from = Some(t),
    _ => {
        yyerror(&@3, "unsupported: FROM clause");
        YYERROR();
    }
}
// $4 WHERE：空臂 Item::Empty；非空为 Item::Expr（WhereClause 直译）。
let where_item: ast::Item = $4;
match where_item {
    ast::Item::Empty => {}
    ast::Item::Expr(cond) => st.where_clause = Some(cond),
    _ => {
        yyerror(&@4, "unsupported: WHERE clause");
        YYERROR();
    }
}
// $5 GROUP BY / $6 HAVING：空臂 Item::Empty；非空为对应节点。
let v_from_group_item: ast::Item = $5;
match v_from_group_item {
    ast::Item::Empty => {}
    ast::Item::GroupByClause(g) => st.group_by = Some(g),
    _ => {
        yyerror(&@5, "unsupported: GROUP BY clause");
        YYERROR();
    }
}
let v_from_having_item: ast::Item = $6;
match v_from_having_item {
    ast::Item::Empty => {}
    ast::Item::HavingClause(h) => st.having = Some(h),
    _ => {
        yyerror(&@6, "unsupported: HAVING clause");
        YYERROR();
    }
}
// $7 WINDOW：空臂 Item::Empty；非空为命名窗口定义清单。
let v_from_window_item: ast::Item = $7;
match v_from_window_item {
    ast::Item::Empty => {}
    ast::Item::WindowSpecs(v_wlist) => st.window_specs = v_wlist,
    _ => {
        yyerror(&@7, "unsupported: WINDOW clause");
        YYERROR();
    }
}
// 上游对末字段的 SetText 依赖源文本切片，本片不填充 SelectField::text
// （见 docs 偏差）。
$$ = ast::Item::SelectStmt(st);
}
|	SelectStmtBasic SelectIntoClause "FROM" TableRefsClause WhereClauseOptional SelectStmtGroup HavingClause WindowClauseOptional
	{

// 片 41：MySQL `SELECT ... INTO ... FROM ...` 中置 INTO 形态（MySQL 专有；
// TiDB 只有尾部 INTO）。动作与上方 FromTable 同形，另把 $2 写入
// `SelectStmt.select_into`。
let st_item: ast::Item = $1;
let mut st = match st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
let v_mid_into_item: ast::Item = $2;
match v_mid_into_item {
    ast::Item::SelectIntoOption(x) => st.select_into = Some(*x),
    _ => {
        yyerror(&@2, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
let from_item: ast::Item = $4;
match from_item {
    ast::Item::TableRefsClause(t) => st.from = Some(t),
    _ => {
        yyerror(&@4, "unsupported: FROM clause");
        YYERROR();
    }
}
let where_item: ast::Item = $5;
match where_item {
    ast::Item::Empty => {}
    ast::Item::Expr(cond) => st.where_clause = Some(cond),
    _ => {
        yyerror(&@5, "unsupported: WHERE clause");
        YYERROR();
    }
}
let v_mid_group_item: ast::Item = $6;
match v_mid_group_item {
    ast::Item::Empty => {}
    ast::Item::GroupByClause(g) => st.group_by = Some(g),
    _ => {
        yyerror(&@6, "unsupported: GROUP BY clause");
        YYERROR();
    }
}
let v_mid_having_item: ast::Item = $7;
match v_mid_having_item {
    ast::Item::Empty => {}
    ast::Item::HavingClause(h) => st.having = Some(h),
    _ => {
        yyerror(&@7, "unsupported: HAVING clause");
        YYERROR();
    }
}
let v_mid_window_item: ast::Item = $8;
match v_mid_window_item {
    ast::Item::Empty => {}
    ast::Item::WindowSpecs(v_wlist) => st.window_specs = v_wlist,
    _ => {
        yyerror(&@8, "unsupported: WINDOW clause");
        YYERROR();
    }
}
$$ = ast::Item::SelectStmt(st);
}

TableSampleOpt:
	%prec empty
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	"TABLESAMPLE" TableSampleMethodOpt '(' Expression TableSampleUnitOpt ')' RepeatableOpt
	{


// C: 		var repSeed ast.ExprNode
// C: 		if $7 != nil {
// C: 			repSeed = ast.NewValueExpr($7, parser.charset, parser.collation)
// C: 		}
// C: 		$$ = &ast.TableSample{
// C: 			SampleMethod:     $2.(ast.SampleMethodType),
// C: 			Expr:             ast.NewValueExpr($4, parser.charset, parser.collation),
// C: 			SampleClauseUnit: $5.(ast.SampleClauseUnitType),
// C: 			RepeatableSeed:   repSeed,
// C: 		}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: TABLESAMPLE");
  YYERROR();
}
|	"TABLESAMPLE" TableSampleMethodOpt '(' ')' RepeatableOpt
	{


// C: 		var repSeed ast.ExprNode
// C: 		if $5 != nil {
// C: 			repSeed = ast.NewValueExpr($5, parser.charset, parser.collation)
// C: 		}
// C: 		$$ = &ast.TableSample{
// C: 			SampleMethod:   $2.(ast.SampleMethodType),
// C: 			RepeatableSeed: repSeed,
// C: 		}

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: TABLESAMPLE");
  YYERROR();
}

TableSampleMethodOpt:
	%prec empty
	{

// C: 		$$ = ast.SampleMethodTypeNone

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SYSTEM"
	{

// C: 		$$ = ast.SampleMethodTypeSystem

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"BERNOULLI"
	{

// C: 		$$ = ast.SampleMethodTypeBernoulli

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REGIONS"
	{

// C: 		$$ = ast.SampleMethodTypeTiDBRegion

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TableSampleUnitOpt:
	%prec empty
	{

// C: 		$$ = ast.SampleClauseUnitTypeDefault

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROWS"
	{

// C: 		$$ = ast.SampleClauseUnitTypeRow

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PERCENT"
	{

// C: 		$$ = ast.SampleClauseUnitTypePercent

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RepeatableOpt:
	%prec empty
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REPEATABLE" '(' Expression ')'
	{

// C: 		$$ = $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SelectStmt:
	SelectStmtBasic SelectIntoClauseOpt WhereClauseOptional SelectStmtGroup HavingClause OrderByOptional SelectStmtLimitOpt SelectLockOpt
	{


// C: 		st := $1.(*ast.SelectStmt)
// C: 		if $6 != nil {
// C: 			st.LockInfo = $6.(*ast.SelectLockInfo)
// C: 		}
// C: 		if $2 != nil {
// C: 			st.Where = $2.(ast.ExprNode)
// C: 		}
// C: 		if $3 != nil {
// C: 			st.GroupBy = $3.(*ast.GroupByClause)
// C: 		}
// C: 		if $4 != nil {
// C: 			st.OrderBy = $4.(*ast.OrderByClause)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.Limit = $5.(*ast.Limit)
// C: 		}
// C: 		if $7 != nil {
// C: 			st.SelectIntoOpt = $7.(*ast.SelectIntoOption)
// C: 		}
// C: 		$$ = st

let st_item: ast::Item = $1;
let mut st = match st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
// $2 pre-FROM INTO（`SELECT ... INTO ...` 无 FROM 形态；有 FROM 的由
// SelectStmtFromTable 中置 INTO 规则处理）。
let v_pre_into_item: ast::Item = $2;
match v_pre_into_item {
    ast::Item::Empty => {}
    ast::Item::SelectIntoOption(x) => st.select_into = Some(*x),
    _ => {
        yyerror(&@2, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
// $3 WhereClauseOptional：空臂 Item::Empty；非空为 Item::Expr（直译）。
let where_item: ast::Item = $3;
match where_item {
    ast::Item::Empty => {}
    ast::Item::Expr(cond) => st.where_clause = Some(cond),
    _ => {
        yyerror(&@3, "unsupported: WHERE clause");
        YYERROR();
    }
}
// $4 GROUP BY：空臂 Item::Empty；非空为 GroupByClause。
let v_plain_group_item: ast::Item = $4;
match v_plain_group_item {
    ast::Item::Empty => {}
    ast::Item::GroupByClause(g) => st.group_by = Some(g),
    _ => {
        yyerror(&@4, "unsupported: GROUP BY clause");
        YYERROR();
    }
}
// $5 HAVING 可出现在 WHERE/GROUP 之后（MySQL `SELECT 1 WHERE TRUE HAVING ...`）。
let v_direct_having_item: ast::Item = $5;
match v_direct_having_item {
    ast::Item::Empty => {}
    ast::Item::HavingClause(h) => st.having = Some(h),
    _ => {
        yyerror(&@5, "unsupported: HAVING clause");
        YYERROR();
    }
}
let v_ob_item: ast::Item = $6;
match v_ob_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(ob) => st.order_by = Some(ob),
    _ => {
        yyerror(&@6, "unsupported: ORDER BY clause");
        YYERROR();
    }
}
let v_limit_item: ast::Item = $7;
match v_limit_item {
    ast::Item::Empty => {}
    ast::Item::Limit(lim) => st.limit = Some(lim),
    _ => {
        yyerror(&@7, "unsupported: LIMIT clause");
        YYERROR();
    }
}
let v_lock_item: ast::Item = $8;
match v_lock_item {
    ast::Item::Empty => {}
    ast::Item::SelectLockInfo(l) => st.lock_info = Some(*l),
    _ => {
        yyerror(&@8, "unsupported: SELECT lock clause");
        YYERROR();
    }
}
$$ = ast::Statement::Select(Box::new(st));
}
|	SelectStmtFromDualTable SelectStmtGroup OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption
	{


// C: 		st := $1.(*ast.SelectStmt)
// C: 		if $2 != nil {
// C: 			st.GroupBy = $2.(*ast.GroupByClause)
// C: 		}
// C: 		if $3 != nil {
// C: 			st.OrderBy = $3.(*ast.OrderByClause)
// C: 		}
// C: 		if $4 != nil {
// C: 			st.Limit = $4.(*ast.Limit)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.LockInfo = $5.(*ast.SelectLockInfo)
// C: 		}
// C: 		if $6 != nil {
// C: 			st.SelectIntoOpt = $6.(*ast.SelectIntoOption)
// C: 		}
// C: 		$$ = st

// DML/查询杂项片：`SELECT … FROM DUAL [GROUP BY] [ORDER BY] [LIMIT]` 的
// 外层接线（`From` 仍为 `None`，DUAL 不进 AST）。
let v_dual_st_item: ast::Item = $1;
let mut v_dual_st = match v_dual_st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
let v_dual_group_item: ast::Item = $2;
match v_dual_group_item {
    ast::Item::Empty => {}
    ast::Item::GroupByClause(g) => v_dual_st.group_by = Some(g),
    _ => {
        yyerror(&@2, "unsupported: GROUP BY clause");
        YYERROR();
    }
}
let v_dual_ob_item: ast::Item = $3;
match v_dual_ob_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(ob) => v_dual_st.order_by = Some(ob),
    _ => {
        yyerror(&@3, "unsupported: ORDER BY clause");
        YYERROR();
    }
}
let v_dual_limit_item: ast::Item = $4;
match v_dual_limit_item {
    ast::Item::Empty => {}
    ast::Item::Limit(lim) => v_dual_st.limit = Some(lim),
    _ => {
        yyerror(&@4, "unsupported: LIMIT clause");
        YYERROR();
    }
}
let v_dual_lock_item: ast::Item = $5;
match v_dual_lock_item {
    ast::Item::Empty => {}
    ast::Item::SelectLockInfo(l) => v_dual_st.lock_info = Some(*l),
    _ => {
        yyerror(&@5, "unsupported: SELECT lock clause");
        YYERROR();
    }
}
let v_dual_into_item: ast::Item = $6;
match v_dual_into_item {
    ast::Item::Empty => {}
    ast::Item::SelectIntoOption(x) => {
        v_dual_st.select_into = Some(*x);
        v_dual_st.select_into_trailing = true;
    },
    _ => {
        yyerror(&@6, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::Select(Box::new(v_dual_st));
}
|	SelectStmtFromTable OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption
	{


// C: 		st := $1.(*ast.SelectStmt)
// C: 		if $4 != nil {
// C: 			st.LockInfo = $4.(*ast.SelectLockInfo)
// C: 		}
// C: 		if $2 != nil {
// C: 			st.OrderBy = $2.(*ast.OrderByClause)
// C: 		}
// C: 		if $3 != nil {
// C: 			st.Limit = $3.(*ast.Limit)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.SelectIntoOpt = $5.(*ast.SelectIntoOption)
// C: 		}
// C: 		$$ = st

let st_item: ast::Item = $1;
let mut st = match st_item {
    ast::Item::SelectStmt(s) => s,
    _ => {
        yyerror(&@1, "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
// FROM 已在 SelectStmtFromTable 动作里填入；$2 ORDER BY / $3 LIMIT 已直译；
// $4 lock / $5 INTO 的非空臂在各自 wrapper 动作里拒绝。
let v_ob_item: ast::Item = $2;
match v_ob_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(ob) => st.order_by = Some(ob),
    _ => {
        yyerror(&@2, "unsupported: ORDER BY clause");
        YYERROR();
    }
}
let v_limit_item: ast::Item = $3;
match v_limit_item {
    ast::Item::Empty => {}
    ast::Item::Limit(lim) => st.limit = Some(lim),
    _ => {
        yyerror(&@3, "unsupported: LIMIT clause");
        YYERROR();
    }
}
let v_lock_item: ast::Item = $4;
match v_lock_item {
    ast::Item::Empty => {}
    ast::Item::SelectLockInfo(l) => st.lock_info = Some(*l),
    _ => {
        yyerror(&@4, "unsupported: SELECT lock clause");
        YYERROR();
    }
}
let v_into_item: ast::Item = $5;
match v_into_item {
    ast::Item::Empty => {}
    ast::Item::SelectIntoOption(x) => {
        st.select_into = Some(*x);
        st.select_into_trailing = true;
    },
    _ => {
        yyerror(&@5, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
$$ = ast::Statement::Select(Box::new(st));
}
|	"TABLE" TableName OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption
	{


// C: 		st := &ast.SelectStmt{
// C: 			Kind:   ast.SelectStmtKindTable,
// C: 			Fields: &ast.FieldList{Fields: []*ast.SelectField{{WildCard: &ast.WildCardField{}}}},
// C: 		}
// C: 		ts := &ast.TableSource{Source: $2.(*ast.TableName)}
// C: 		st.From = &ast.TableRefsClause{TableRefs: &ast.Join{Left: ts}}
// C: 		if $3 != nil {
// C: 			st.OrderBy = $3.(*ast.OrderByClause)
// C: 		}
// C: 		if $4 != nil {
// C: 			st.Limit = $4.(*ast.Limit)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.LockInfo = $5.(*ast.SelectLockInfo)
// C: 		}
// C: 		if $6 != nil {
// C: 			st.SelectIntoOpt = $6.(*ast.SelectIntoOption)
// C: 		}
// C: 		$$ = st

// DML/查询杂项片：`TABLE t [ORDER BY …] [LIMIT n]` 直译（MySQL
// `query_expression` 成员；也是集合运算操作数）。上游节点：
// `SelectStmt{Kind: SelectStmtKindTable, Fields: [*]}` + 单表 `From`。
// `SelectField` 的 `Offset` 上游不设置（保持 0），本片同口径。
let mut v_tbl_st = ast::SelectStmt::default();
v_tbl_st.kind = ast::SelectStmtKind::Table;
v_tbl_st.fields = ast::FieldList {
    fields: vec![ast::SelectField {
        offset: 0,
        wild_card: Some(ast::WildCardField::default()),
        expr: None,
        as_name: String::new(),
        text: String::new(),
    }],
};
let v_tbl_name = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
v_tbl_st.from = Some(ast::TableRefsClause {
    table_refs: Box::new(ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ast::TableSource {
            source: Box::new(ast::ResultSetNode::TableName(v_tbl_name)),
            as_name: String::new(),
            offset: yyflocs[(2) - 1].first,
            as_col_names: Vec::new(),
            lateral: false,
        }))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: yyflocs[(2) - 1].first,
        explicit_parens: false,
    }),
});
let v_tbl_ob_item: ast::Item = $3;
match v_tbl_ob_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(ob) => v_tbl_st.order_by = Some(ob),
    _ => {
        yyerror(&@3, "unsupported: ORDER BY clause");
        YYERROR();
    }
}
let v_tbl_limit_item: ast::Item = $4;
match v_tbl_limit_item {
    ast::Item::Empty => {}
    ast::Item::Limit(lim) => v_tbl_st.limit = Some(lim),
    _ => {
        yyerror(&@4, "unsupported: LIMIT clause");
        YYERROR();
    }
}
let v_tbl_lock_item: ast::Item = $5;
match v_tbl_lock_item {
    ast::Item::Empty => {}
    ast::Item::SelectLockInfo(l) => v_tbl_st.lock_info = Some(*l),
    _ => {
        yyerror(&@5, "unsupported: SELECT lock clause");
        YYERROR();
    }
}
let v_tbl_into_item: ast::Item = $6;
match v_tbl_into_item {
    ast::Item::Empty => {}
    ast::Item::SelectIntoOption(x) => {
        v_tbl_st.select_into = Some(*x);
        v_tbl_st.select_into_trailing = true;
    },
    _ => {
        yyerror(&@6, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::Select(Box::new(v_tbl_st));
}
|	"VALUES" ValuesStmtList OrderByOptional SelectStmtLimitOpt SelectLockOpt SelectStmtIntoOption
	{


// C: 		st := &ast.SelectStmt{
// C: 			Kind:   ast.SelectStmtKindValues,
// C: 			Fields: &ast.FieldList{Fields: []*ast.SelectField{{WildCard: &ast.WildCardField{}}}},
// C: 			Lists:  $2.([]*ast.RowExpr),
// C: 		}
// C: 		if $3 != nil {
// C: 			st.OrderBy = $3.(*ast.OrderByClause)
// C: 		}
// C: 		if $4 != nil {
// C: 			st.Limit = $4.(*ast.Limit)
// C: 		}
// C: 		if $5 != nil {
// C: 			st.LockInfo = $5.(*ast.SelectLockInfo)
// C: 		}
// C: 		if $6 != nil {
// C: 			st.SelectIntoOpt = $6.(*ast.SelectIntoOption)
// C: 		}
// C: 		$$ = st

// 片 38：`VALUES ROW(…), … [ORDER BY …] [LIMIT …]` 独立语句（TiDB
// `SelectStmtKindValues` + `Fields:[*]` + `Lists []*RowExpr`；`VALUES ROW(1)`
// 的 Fields 通配字段 offset 保持 0，与 `TABLE t` 同口径）。
let v_val_lists_item: ast::Item = $2;
let v_val_lists = match v_val_lists_item {
    ast::Item::Rows(v_val_rows) => v_val_rows,
    _ => {
        yyerror(&@2, "unsupported: VALUES row list");
        YYERROR();
        Vec::new()
    }
};
let mut v_val_st = ast::SelectStmt::default();
v_val_st.kind = ast::SelectStmtKind::Values;
v_val_st.fields = ast::FieldList {
    fields: vec![ast::SelectField {
        offset: 0,
        wild_card: Some(ast::WildCardField::default()),
        expr: None,
        as_name: String::new(),
        text: String::new(),
    }],
};
v_val_st.lists = v_val_lists;
let v_val_ob_item: ast::Item = $3;
match v_val_ob_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(ob) => v_val_st.order_by = Some(ob),
    _ => {
        yyerror(&@3, "unsupported: ORDER BY clause");
        YYERROR();
    }
}
let v_val_limit_item: ast::Item = $4;
match v_val_limit_item {
    ast::Item::Empty => {}
    ast::Item::Limit(lim) => v_val_st.limit = Some(lim),
    _ => {
        yyerror(&@4, "unsupported: LIMIT clause");
        YYERROR();
    }
}
let v_val_lock_item: ast::Item = $5;
match v_val_lock_item {
    ast::Item::Empty => {}
    ast::Item::SelectLockInfo(l) => v_val_st.lock_info = Some(*l),
    _ => {
        yyerror(&@5, "unsupported: SELECT lock clause");
        YYERROR();
    }
}
let v_val_into_item: ast::Item = $6;
match v_val_into_item {
    ast::Item::Empty => {}
    ast::Item::SelectIntoOption(x) => {
        v_val_st.select_into = Some(*x);
        v_val_st.select_into_trailing = true;
    },
    _ => {
        yyerror(&@6, "unsupported: SELECT INTO clause");
        YYERROR();
    }
}
(yyval).statement = ast::Statement::Select(Box::new(v_val_st));
}

SelectStmtWithClause:
	WithClause SelectStmt
	{

// C: 		sel := $2.(*ast.SelectStmt)
// C: 		sel.With = $1.(*ast.WithClause)
// C: 		$$ = sel

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::Select(mut v_sel) => {
        v_sel.with = Some(v_with);
        (yyval).statement = ast::Statement::Select(v_sel);
    }
    _ => {
        yyerror(&@2, "unsupported: select statement");
        YYERROR();
    }
}
}
|	WithClause SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $2.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			x.WithBeforeBraces = true
// C: 			x.With = $1.(*ast.WithClause)
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			x.With = $1.(*ast.WithClause)
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_expr: ast::Expr = $2;
match v_expr {
    ast::Expr::SubqueryExpr(v_sub) => match *v_sub.query {
        ast::ResultSetNode::Select(mut v_sel) => {
            v_sel.is_in_braces = true;
            v_sel.with_before_braces = true;
            v_sel.with = Some(v_with);
            (yyval).statement = ast::Statement::Select(v_sel);
        }
        ast::ResultSetNode::SetOpr(mut v_set) => {
            v_set.is_in_braces = true;
            v_set.with = Some(v_with);
            (yyval).statement = ast::Statement::SetOpr(v_set);
        }
        _ => {
            yyerror(&@2, "unsupported: subquery expression");
            YYERROR();
        }
    },
    _ => {
        yyerror(&@2, "unsupported: subquery expression");
        YYERROR();
    }
}
}

WithClause:
	"WITH" WithList
	{

// C: 		$$ = $2

// 上游：`$$ = $2`（WithList 已构造 WithClause，offset 取 WITH 起点）。
let v_list_item: ast::Item = $2;
let mut v_ws = match v_list_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@2, "unsupported: WITH list");
        YYERROR();
        ast::WithClause::default()
    }
};
v_ws.offset = @1.first;
(yyval).item = ast::Item::WithClause(v_ws);
}
|	"WITH" recursive WithList
	{

// C: 		ws := $3.(*ast.WithClause)
// C: 		ws.IsRecursive = true
// C: 		for _, cte := range ws.CTEs {
// C: 			cte.IsRecursive = true
// C: 		}
// C: 		$$ = ws

// 递归 CTE 只做**结构性**支持：记录 IsRecursive 并传播到各 CTE，不校验
// 递归体（执行/绑定层语义不在解析器范围）。
let v_list_item: ast::Item = $3;
let mut v_ws = match v_list_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@3, "unsupported: WITH list");
        YYERROR();
        ast::WithClause::default()
    }
};
v_ws.is_recursive = true;
for v_cte in v_ws.ctes.iter_mut() {
    v_cte.is_recursive = true;
}
v_ws.offset = @1.first;
(yyval).item = ast::Item::WithClause(v_ws);
}

WithList:
	WithList ',' CommonTableExpr
	{

// C: 		ws := $1.(*ast.WithClause)
// C: 		ws.CTEs = append(ws.CTEs, $3.(*ast.CommonTableExpression))
// C: 		$$ = ws

let v_ws_item: ast::Item = $1;
let mut v_ws = match v_ws_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH list");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_cte_item: ast::Item = $3;
match v_cte_item {
    ast::Item::CommonTableExpr(c) => v_ws.ctes.push(c),
    _ => {
        yyerror(&@3, "unsupported: common table expression");
        YYERROR();
    }
}
(yyval).item = ast::Item::WithClause(v_ws);
}
|	CommonTableExpr
	{

// C: 		ws := &ast.WithClause{}
// C: 		ws.CTEs = make([]*ast.CommonTableExpression, 0, 4)
// C: 		ws.CTEs = append(ws.CTEs, $1.(*ast.CommonTableExpression))
// C: 		$$ = ws

let v_cte = match yyframe[(1) - 1].take_common_table_expr() {
    Some(c) => c,
    None => {
        yyerror(&@1, "unsupported: common table expression");
        YYERROR();
        ast::CommonTableExpression {
            name: String::new(),
            col_name_list: Vec::new(),
            query: ast::SubqueryExpr {
                query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
                offset: @1.first,
            },
            is_recursive: false,
            offset: @1.first,
        }
    }
};
(yyval).item = ast::Item::WithClause(ast::WithClause {
    ctes: vec![v_cte],
    is_recursive: false,
    offset: @1.first,
});
}

CommonTableExpr:
	Identifier IdentListWithParenOpt "AS" SubSelect
	{

// C: 		cte := &ast.CommonTableExpression{}
// C: 		cte.Name = model.NewCIStr($1)
// C: 		cte.ColNameList = $2.([]model.CIStr)
// C: 		cte.Query = $4.(*ast.SubqueryExpr)
// C: 		$$ = cte

let v_name: String = $1;
let v_cols = match yyframe[(2) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@2, "unsupported: column name list");
        YYERROR();
        Vec::new()
    }
};
let v_query_expr: ast::Expr = $4;
let v_query = match v_query_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@4, "unsupported: CTE query");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @4.first,
        }
    }
};
(yyval).item = ast::Item::CommonTableExpr(ast::CommonTableExpression {
    name: v_name,
    col_name_list: v_cols,
    query: v_query,
    is_recursive: false,
    offset: @1.first,
});
}

FromDual:
	"FROM" "DUAL"

WindowClauseOptional:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	"WINDOW" WindowDefinitionList
	{


// C: 		$$ = $2.([]ast.WindowSpec)

// 窗口片：`WINDOW w AS (…), …` 命名窗口定义清单（上游写
// `SelectStmt.WindowSpecs`）。
let v_wnd_list_item: ast::Item = $2;
match v_wnd_list_item {
    ast::Item::WindowSpecs(v_wlist) => (yyval).item = ast::Item::WindowSpecs(v_wlist),
    _ => {
        yyerror(&@2, "unsupported: WINDOW clause");
        YYERROR();
    }
}
}

WindowDefinitionList:
	WindowDefinition
	{

// C: 		$$ = []ast.WindowSpec{$1.(ast.WindowSpec)}

let v_wndl_one_item: ast::Item = $1;
match v_wndl_one_item {
    ast::Item::WindowSpec(s) => (yyval).item = ast::Item::WindowSpecs(vec![s]),
    _ => {
        yyerror(&@1, "unsupported: WINDOW definition");
        YYERROR();
    }
}
}
|	WindowDefinitionList ',' WindowDefinition
	{

// C: 		$$ = append($1.([]ast.WindowSpec), $3.(ast.WindowSpec))

let v_wndl_list_item: ast::Item = $1;
let v_wndl_next_item: ast::Item = $3;
let mut v_wndl_list = match v_wndl_list_item {
    ast::Item::WindowSpecs(v_wlist) => v_wlist,
    _ => {
        yyerror(&@1, "unsupported: WINDOW definition list");
        YYERROR();
        Vec::new()
    }
};
match v_wndl_next_item {
    ast::Item::WindowSpec(s) => v_wndl_list.push(s),
    _ => {
        yyerror(&@3, "unsupported: WINDOW definition");
        YYERROR();
    }
}
(yyval).item = ast::Item::WindowSpecs(v_wndl_list);
}

WindowDefinition:
	WindowName "AS" WindowSpec
	{

// C: 		var spec = $3.(ast.WindowSpec)
// C: 		spec.Name = $1.(model.CIStr)
// C: 		$$ = spec

let v_wnddef_name = match yyframe[(1) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@1, "unsupported: WINDOW name");
        YYERROR();
        String::new()
    }
};
let v_wnddef_spec_item: ast::Item = $3;
match v_wnddef_spec_item {
    ast::Item::WindowSpec(mut s) => {
        s.name = v_wnddef_name;
        (yyval).item = ast::Item::WindowSpec(s);
    }
    _ => {
        yyerror(&@3, "unsupported: WINDOW spec");
        YYERROR();
    }
}
}

WindowName:
	Identifier
	{

// C: 		$$ = model.NewCIStr($1)

let v_wndname: String = $1;
(yyval).item = ast::Item::Str(v_wndname);
}

WindowSpec:
	'(' WindowSpecDetails ')'
	{

// C: 		$$ = $2.(ast.WindowSpec)

let v_wndspec_item: ast::Item = $2;
match v_wndspec_item {
    ast::Item::WindowSpec(s) => (yyval).item = ast::Item::WindowSpec(s),
    _ => {
        yyerror(&@2, "unsupported: WINDOW spec");
        YYERROR();
    }
}
}

WindowSpecDetails:
	OptExistingWindowName OptPartitionClause OptWindowOrderByClause OptWindowFrameClause
	{

// C: 		spec := ast.WindowSpec{Ref: $1.(model.CIStr)}
// C: 		if $2 != nil {
// C: 			spec.PartitionBy = $2.(*ast.PartitionByClause)
// C: 		}
// C: 		if $3 != nil {
// C: 			spec.OrderBy = $3.(*ast.OrderByClause)
// C: 		}
// C: 		if $4 != nil {
// C: 			spec.Frame = $4.(*ast.FrameClause)
// C: 		}
// C: 		$$ = spec

let v_wsd_ref = match yyframe[(1) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@1, "unsupported: WINDOW reference name");
        YYERROR();
        String::new()
    }
};
let v_wsd_part_item: ast::Item = $2;
let v_wsd_order_item: ast::Item = $3;
let v_wsd_frame_item: ast::Item = $4;
let mut v_wsd_spec = ast::WindowSpec { ref_name: v_wsd_ref, offset: @1.first, ..ast::WindowSpec::default() };
match v_wsd_part_item {
    ast::Item::Empty => {}
    ast::Item::PartitionByClause(p) => v_wsd_spec.partition_by = Some(p),
    _ => {
        yyerror(&@2, "unsupported: WINDOW PARTITION BY");
        YYERROR();
    }
}
match v_wsd_order_item {
    ast::Item::Empty => {}
    ast::Item::OrderByClause(o) => v_wsd_spec.order_by = Some(o),
    _ => {
        yyerror(&@3, "unsupported: WINDOW ORDER BY");
        YYERROR();
    }
}
match v_wsd_frame_item {
    ast::Item::Empty => {}
    ast::Item::FrameClause(f) => v_wsd_spec.frame = Some(f),
    _ => {
        yyerror(&@4, "unsupported: WINDOW frame");
        YYERROR();
    }
}
(yyval).item = ast::Item::WindowSpec(v_wsd_spec);
}

OptExistingWindowName:
	{

// C: 		$$ = model.CIStr{}

// 规则声明为 `<item>`：空窗口名以 `Item::Str("")` 表示（下游按空串忽略）。
(yyval).item = ast::Item::Str(String::new());
}
|	WindowName
	{

// C: 		（上游无显式动作；`$$ = $1`）

// 上游 `OptExistingWindowName: WindowName` 默认直通；同为 `<item>` 标签，
// 显式上传避免骨架默认整 union 克隆产生歧义。
$$ = $1;
}

OptPartitionClause:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"PARTITION" "BY" ByList
	{

// C: 		$$ = &ast.PartitionByClause{Items: $3.([]*ast.ByItem)}

let v_part_items_item: ast::Item = $3;
match v_part_items_item {
    ast::Item::ByItems(items) => {
        (yyval).item = ast::Item::PartitionByClause(ast::PartitionByClause {
            items,
            offset: @1.first,
        });
    }
    _ => {
        yyerror(&@3, "unsupported: WINDOW PARTITION BY list");
        YYERROR();
    }
}
}

OptWindowOrderByClause:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"ORDER" "BY" ByList
	{

// C: 		$$ = &ast.OrderByClause{Items: $3.([]*ast.ByItem)}

let v_wob_items_item: ast::Item = $3;
match v_wob_items_item {
    ast::Item::ByItems(items) => {
        (yyval).item = ast::Item::OrderByClause(ast::OrderByClause { items, pos: @1.first });
    }
    _ => {
        yyerror(&@3, "unsupported: WINDOW ORDER BY list");
        YYERROR();
    }
}
}

OptWindowFrameClause:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	WindowFrameUnits WindowFrameExtent
	{

// C: 		$$ = &ast.FrameClause{
// C: 			Type:   $1.(ast.FrameType),
// C: 			Extent: $2.(ast.FrameExtent),
// C: 		}

let v_frame_type_item: ast::Item = $1;
let v_frame_extent_item: ast::Item = $2;
let v_frame_type = match v_frame_type_item {
    ast::Item::FrameType(t) => t,
    _ => {
        yyerror(&@1, "unsupported: WINDOW frame units");
        YYERROR();
        ast::FrameType::Rows
    }
};
let v_frame_extent = match v_frame_extent_item {
    ast::Item::FrameExtent(e) => e,
    _ => {
        yyerror(&@2, "unsupported: WINDOW frame extent");
        YYERROR();
        ast::FrameExtent::default()
    }
};
(yyval).item = ast::Item::FrameClause(ast::FrameClause {
    type_: v_frame_type,
    extent: v_frame_extent,
    offset: @1.first,
});
}

WindowFrameUnits:
	"ROWS"
	{

// C: 		$$ = ast.FrameType(ast.Rows)

(yyval).item = ast::Item::FrameType(ast::FrameType::Rows);
}
|	"RANGE"
	{

// C: 		$$ = ast.FrameType(ast.Ranges)

(yyval).item = ast::Item::FrameType(ast::FrameType::Ranges);
}
|	"GROUPS"
	{

// C: 		$$ = ast.FrameType(ast.Groups)

(yyval).item = ast::Item::FrameType(ast::FrameType::Groups);
}

WindowFrameExtent:
	WindowFrameStart
	{

// C: 		$$ = ast.FrameExtent{
// C: 			Start: $1.(ast.FrameBound),
// C: 			End:   ast.FrameBound{Type: ast.CurrentRow},
// C: 		}

let v_fext_start = match yyframe[(1) - 1].take_frame_bound() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: WINDOW frame bound");
        YYERROR();
        ast::FrameBound::default()
    }
};
let v_fext_end = ast::FrameBound::current_row(@1.last);
(yyval).item = ast::Item::FrameExtent(ast::FrameExtent { start: v_fext_start, end: v_fext_end });
}
|	WindowFrameBetween

WindowFrameStart:
	"UNBOUNDED" "PRECEDING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Preceding, UnBounded: true}

(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Preceding,
    unbounded: true,
    expr: None,
    unit: None,
    offset: @1.first,
});
}
|	NumLiteral "PRECEDING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Preceding, Expr: ast.NewValueExpr($1, parser.charset, parser.collation)}

let v_prec_num_item: ast::Item = $1;
let v_prec_expr = match ast::expr_from_num_literal(v_prec_num_item, @1.first) {
    Some(e) => e,
    None => {
        yyerror(&@1, "unsupported: WINDOW frame bound");
        YYERROR();
        ast::Expr::Empty
    }
};
(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Preceding,
    unbounded: false,
    expr: Some(Box::new(v_prec_expr)),
    unit: None,
    offset: @1.first,
});
}
|	paramMarker "PRECEDING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Preceding, Expr: ast.NewParamMarkerExpr(yyS[yypt].offset)}

// DDL 剩余片：`? PRECEDING` 帧边界直译（`FrameBound.Expr` = `?`
// `ParamMarkerExpr`，与上游 `NewParamMarkerExpr` 同构）。
$$ = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Preceding,
    unbounded: false,
    expr: Some(Box::new(ast::Expr::ParamMarkerExpr(ast::ParamMarkerExpr {
        offset: @1.first,
    }))),
    unit: None,
    offset: @1.first,
});
}
|	"INTERVAL" Expression TimeUnit "PRECEDING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Preceding, Expr: $2, Unit: $3.(ast.TimeUnitType)}

// 聚合/窗口剩余片：`INTERVAL <expr> <unit> PRECEDING` 帧边界直译。上游 `FrameBound.Unit` 为 `ast.TimeUnitType`、`Expr` 为完整 `Expression`（与日期算术同形）；本片以 `FrameBound.unit: Option<TimeUnit>`（TimeUnit 枚举）+ `expr` 承载，canonical 平铺输出 `INTERVAL <amount> <UNIT> PRECEDING`。
let v_fint_expr: ast::Expr = $2;
let v_fint_unit = match yyframe[(3) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@3, "unsupported: INTERVAL time unit");
        YYERROR();
        ast::TimeUnit::Second
    }
};
(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Preceding,
    unbounded: false,
    expr: Some(Box::new(v_fint_expr)),
    unit: Some(v_fint_unit),
    offset: @1.first,
});
}
|	"CURRENT" "ROW"
	{

// C: 		$$ = ast.FrameBound{Type: ast.CurrentRow}

(yyval).item = ast::Item::FrameBound(ast::FrameBound::current_row(@1.first));
}

WindowFrameBetween:
	"BETWEEN" WindowFrameBound "AND" WindowFrameBound
	{

// C: 		$$ = ast.FrameExtent{Start: $2.(ast.FrameBound), End: $4.(ast.FrameBound)}

let v_fbetween_start_item: ast::Item = $2;
let v_fbetween_end_item: ast::Item = $4;
let v_fbetween_start = match v_fbetween_start_item {
    ast::Item::FrameBound(b) => b,
    _ => {
        yyerror(&@2, "unsupported: WINDOW frame bound");
        YYERROR();
        ast::FrameBound::default()
    }
};
let v_fbetween_end = match v_fbetween_end_item {
    ast::Item::FrameBound(b) => b,
    _ => {
        yyerror(&@4, "unsupported: WINDOW frame bound");
        YYERROR();
        ast::FrameBound::default()
    }
};
(yyval).item = ast::Item::FrameExtent(ast::FrameExtent {
    start: v_fbetween_start,
    end: v_fbetween_end,
});
}

WindowFrameBound:
	WindowFrameStart
|	"UNBOUNDED" "FOLLOWING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Following, UnBounded: true}

(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Following,
    unbounded: true,
    expr: None,
    unit: None,
    offset: @1.first,
});
}
|	NumLiteral "FOLLOWING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Following, Expr: ast.NewValueExpr($1, parser.charset, parser.collation)}

let v_foll_num_item: ast::Item = $1;
let v_foll_expr = match ast::expr_from_num_literal(v_foll_num_item, @1.first) {
    Some(e) => e,
    None => {
        yyerror(&@1, "unsupported: WINDOW frame bound");
        YYERROR();
        ast::Expr::Empty
    }
};
(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Following,
    unbounded: false,
    expr: Some(Box::new(v_foll_expr)),
    unit: None,
    offset: @1.first,
});
}
|	paramMarker "FOLLOWING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Following, Expr: ast.NewParamMarkerExpr(yyS[yypt].offset)}

// DDL 剩余片：`? FOLLOWING` 帧边界直译（仅 `BETWEEN` 形态可达，同上游）。
$$ = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Following,
    unbounded: false,
    expr: Some(Box::new(ast::Expr::ParamMarkerExpr(ast::ParamMarkerExpr {
        offset: @1.first,
    }))),
    unit: None,
    offset: @1.first,
});
}
|	"INTERVAL" Expression TimeUnit "FOLLOWING"
	{

// C: 		$$ = ast.FrameBound{Type: ast.Following, Expr: $2, Unit: $3.(ast.TimeUnitType)}

// 聚合/窗口剩余片：`INTERVAL <expr> <unit> FOLLOWING` 帧边界直译。上游 `FrameBound.Unit` 为 `ast.TimeUnitType`、`Expr` 为完整 `Expression`（与日期算术同形）；本片以 `FrameBound.unit: Option<TimeUnit>`（TimeUnit 枚举）+ `expr` 承载，canonical 平铺输出 `INTERVAL <amount> <UNIT> FOLLOWING`。
let v_fint_expr: ast::Expr = $2;
let v_fint_unit = match yyframe[(3) - 1].take_time_unit() {
    Some(u) => u,
    None => {
        yyerror(&@3, "unsupported: INTERVAL time unit");
        YYERROR();
        ast::TimeUnit::Second
    }
};
(yyval).item = ast::Item::FrameBound(ast::FrameBound {
    type_: ast::FrameBoundType::Following,
    unbounded: false,
    expr: Some(Box::new(v_fint_expr)),
    unit: Some(v_fint_unit),
    offset: @1.first,
});
}

OptWindowingClause:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	WindowingClause
	{

// C: 		spec := $1.(ast.WindowSpec)
// C: 		$$ = &spec

// 窗口片：非空 `OVER` 以 `Item::WindowSpec` 上传给 SumExpr / SimpleExpr。
let v_owc_item: ast::Item = $1;
match v_owc_item {
    ast::Item::WindowSpec(s) => (yyval).item = ast::Item::WindowSpec(s),
    _ => {
        yyerror(&@1, "unsupported: OVER clause");
        YYERROR();
    }
}
}

WindowingClause:
	"OVER" WindowNameOrSpec
	{

// C: 		$$ = $2.(ast.WindowSpec)

let v_over_spec_item: ast::Item = $2;
match v_over_spec_item {
    ast::Item::WindowSpec(s) => (yyval).item = ast::Item::WindowSpec(s),
    _ => {
        yyerror(&@2, "unsupported: OVER spec");
        YYERROR();
    }
}
}

WindowNameOrSpec:
	WindowName
	{

// C: 		$$ = ast.WindowSpec{Name: $1.(model.CIStr), OnlyAlias: true}

let v_wnos_name_item: ast::Item = $1;
match v_wnos_name_item {
    ast::Item::Str(name) => {
        (yyval).item = ast::Item::WindowSpec(ast::WindowSpec {
            name,
            only_alias: true,
            offset: @1.first,
            ..ast::WindowSpec::default()
        });
    }
    _ => {
        yyerror(&@1, "unsupported: OVER window name");
        YYERROR();
    }
}
}
|	WindowSpec

WindowFuncCall:
	"ROW_NUMBER" '(' ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Spec: $4.(ast.WindowSpec)}

let v_rn_name: String = $1;
let v_rn_spec_item: ast::Item = $4;
match v_rn_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_rn_name,
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@4, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"RANK" '(' ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Spec: $4.(ast.WindowSpec)}

let v_rank_name: String = $1;
let v_rank_spec_item: ast::Item = $4;
match v_rank_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_rank_name,
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@4, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"DENSE_RANK" '(' ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Spec: $4.(ast.WindowSpec)}

let v_dr_name: String = $1;
let v_dr_spec_item: ast::Item = $4;
match v_dr_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_dr_name,
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@4, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"CUME_DIST" '(' ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Spec: $4.(ast.WindowSpec)}

let v_cd_name: String = $1;
let v_cd_spec_item: ast::Item = $4;
match v_cd_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_cd_name,
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@4, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"PERCENT_RANK" '(' ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Spec: $4.(ast.WindowSpec)}

let v_pr_name: String = $1;
let v_pr_spec_item: ast::Item = $4;
match v_pr_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_pr_name,
            args: Vec::new(),
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@4, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"NTILE" '(' SimpleExpr ')' WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, Spec: $5.(ast.WindowSpec)}

let v_ntile_name: String = $1;
let v_ntile_arg: ast::Expr = $3;
let v_ntile_spec_item: ast::Item = $5;
match v_ntile_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_ntile_name,
            args: vec![v_ntile_arg],
            distinct: false,
            ignore_null: false,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@5, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"LEAD" '(' Expression OptLeadLagInfo ')' OptNullTreatment WindowingClause
	{

// C: 		args := []ast.ExprNode{$3}
// C: 		if $4 != nil {
// C: 			args = append(args, $4.([]ast.ExprNode)...)
// C: 		}
// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: args, IgnoreNull: $6.(bool), Spec: $7.(ast.WindowSpec)}

let v_lead_name: String = $1;
let v_lead_arg: ast::Expr = $3;
let v_lead_extra_item: ast::Item = $4;
let v_lead_ignore_item: ast::Item = $6;
let v_lead_spec_item: ast::Item = $7;
let mut v_lead_args = vec![v_lead_arg];
match v_lead_extra_item {
    ast::Item::Empty => {}
    ast::Item::ExprList(extra) => v_lead_args.extend(extra),
    _ => {
        yyerror(&@4, "unsupported: LEAD/LAG arguments");
        YYERROR();
    }
}
let v_lead_ignore = match v_lead_ignore_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@6, "unsupported: NULL treatment");
        YYERROR();
        false
    }
};
match v_lead_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_lead_name,
            args: v_lead_args,
            distinct: false,
            ignore_null: v_lead_ignore,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@7, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"LAG" '(' Expression OptLeadLagInfo ')' OptNullTreatment WindowingClause
	{

// C: 		args := []ast.ExprNode{$3}
// C: 		if $4 != nil {
// C: 			args = append(args, $4.([]ast.ExprNode)...)
// C: 		}
// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: args, IgnoreNull: $6.(bool), Spec: $7.(ast.WindowSpec)}

let v_lag_name: String = $1;
let v_lag_arg: ast::Expr = $3;
let v_lag_extra_item: ast::Item = $4;
let v_lag_ignore_item: ast::Item = $6;
let v_lag_spec_item: ast::Item = $7;
let mut v_lag_args = vec![v_lag_arg];
match v_lag_extra_item {
    ast::Item::Empty => {}
    ast::Item::ExprList(extra) => v_lag_args.extend(extra),
    _ => {
        yyerror(&@4, "unsupported: LEAD/LAG arguments");
        YYERROR();
    }
}
let v_lag_ignore = match v_lag_ignore_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@6, "unsupported: NULL treatment");
        YYERROR();
        false
    }
};
match v_lag_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_lag_name,
            args: v_lag_args,
            distinct: false,
            ignore_null: v_lag_ignore,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@7, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"FIRST_VALUE" '(' Expression ')' OptNullTreatment WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, IgnoreNull: $5.(bool), Spec: $6.(ast.WindowSpec)}

let v_fv_name: String = $1;
let v_fv_arg: ast::Expr = $3;
let v_fv_ignore_item: ast::Item = $5;
let v_fv_spec_item: ast::Item = $6;
let v_fv_ignore = match v_fv_ignore_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@5, "unsupported: NULL treatment");
        YYERROR();
        false
    }
};
match v_fv_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_fv_name,
            args: vec![v_fv_arg],
            distinct: false,
            ignore_null: v_fv_ignore,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"LAST_VALUE" '(' Expression ')' OptNullTreatment WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3}, IgnoreNull: $5.(bool), Spec: $6.(ast.WindowSpec)}

let v_lv_name: String = $1;
let v_lv_arg: ast::Expr = $3;
let v_lv_ignore_item: ast::Item = $5;
let v_lv_spec_item: ast::Item = $6;
let v_lv_ignore = match v_lv_ignore_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@5, "unsupported: NULL treatment");
        YYERROR();
        false
    }
};
match v_lv_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_lv_name,
            args: vec![v_lv_arg],
            distinct: false,
            ignore_null: v_lv_ignore,
            from_last: false,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@6, "unsupported: window function spec");
        YYERROR();
    }
}
}
|	"NTH_VALUE" '(' Expression ',' SimpleExpr ')' OptFromFirstLast OptNullTreatment WindowingClause
	{

// C: 		$$ = &ast.WindowFuncExpr{Name: $1, Args: []ast.ExprNode{$3, $5}, FromLast: $7.(bool), IgnoreNull: $8.(bool), Spec: $9.(ast.WindowSpec)}

let v_nth_name: String = $1;
let v_nth_arg1: ast::Expr = $3;
let v_nth_arg2: ast::Expr = $5;
let v_nth_from_item: ast::Item = $7;
let v_nth_ignore_item: ast::Item = $8;
let v_nth_spec_item: ast::Item = $9;
let v_nth_from = match v_nth_from_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@7, "unsupported: FROM FIRST/LAST");
        YYERROR();
        false
    }
};
let v_nth_ignore = match v_nth_ignore_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@8, "unsupported: NULL treatment");
        YYERROR();
        false
    }
};
match v_nth_spec_item {
    ast::Item::WindowSpec(spec) => {
        (yyval).expr = ast::Expr::WindowFuncExpr(ast::WindowFuncExpr {
            name: v_nth_name,
            args: vec![v_nth_arg1, v_nth_arg2],
            distinct: false,
            ignore_null: v_nth_ignore,
            from_last: v_nth_from,
            spec,
            filter: None,
            offset: @1.first,
            order: None,
        });
    }
    _ => {
        yyerror(&@9, "unsupported: window function spec");
        YYERROR();
    }
}
}

OptLeadLagInfo:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	',' NumLiteral OptLLDefault
	{

// C: 		args := []ast.ExprNode{ast.NewValueExpr($2, parser.charset, parser.collation)}
// C: 		if $3 != nil {
// C: 			args = append(args, $3.(ast.ExprNode))
// C: 		}
// C: 		$$ = args

let v_ll_num_item: ast::Item = $2;
let v_ll_default_item: ast::Item = $3;
let mut v_ll_args = Vec::new();
match ast::expr_from_num_literal(v_ll_num_item, @2.first) {
    Some(e) => v_ll_args.push(e),
    None => {
        yyerror(&@2, "unsupported: LEAD/LAG offset");
        YYERROR();
    }
}
match v_ll_default_item {
    ast::Item::Empty => {}
    ast::Item::Expr(e) => v_ll_args.push(e),
    _ => {
        yyerror(&@3, "unsupported: LEAD/LAG default");
        YYERROR();
    }
}
(yyval).item = ast::Item::ExprList(v_ll_args);
}
|	',' paramMarker OptLLDefault
	{

// C: 		args := []ast.ExprNode{ast.NewParamMarkerExpr(yyS[yypt-1].offset)}
// C: 		if $3 != nil {
// C: 			args = append(args, $3.(ast.ExprNode))
// C: 		}
// C: 		$$ = args

// DDL 剩余片：`LEAD/LAG(a, ?[, default])` 的偏移占位符直译
// （args[1] = `ParamMarkerExpr`）。
let mut v_llp_args: Vec<ast::Expr> = Vec::new();
v_llp_args.push(ast::Expr::ParamMarkerExpr(ast::ParamMarkerExpr {
    offset: @2.first,
}));
let v_llp_default: ast::Item = $3;
if let ast::Item::Expr(e) = v_llp_default {
    v_llp_args.push(e);
}
$$ = ast::Item::ExprList(v_llp_args);
}

OptLLDefault:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	',' Expression
	{

// C: 		$$ = $2

let v_lld_expr: ast::Expr = $2;
(yyval).item = ast::Item::Expr(v_lld_expr);
}

OptNullTreatment:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"RESPECT" "NULLS"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"IGNORE" "NULLS"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

OptFromFirstLast:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"FROM" "FIRST"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"FROM" "LAST"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

TableRefsClause:
	TableRefs
	{


// C: 		$$ = &ast.TableRefsClause{TableRefs: $1.(*ast.Join)}

let j_item: ast::Item = $1;
let j = match j_item {
    ast::Item::Join(j) => j,
    _ => {
        yyerror(&@1, "unsupported: table reference");
        YYERROR();
        ast::Join::default()
    }
};
$$ = ast::Item::TableRefsClause(ast::TableRefsClause { table_refs: Box::new(j) });
}

TableRefs:
	EscapedTableRef
	{


// C: 		if j, ok := $1.(*ast.Join); ok {
// C: 			// if $1 is Join, use it directly
// C: 			$$ = j
// C: 		} else {
// C: 			$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: nil}
// C: 		}

let r: ast::Item = $1;
$$ = match r {
    ast::Item::Join(j) => ast::Item::Join(j),
    ast::Item::TableSource(ts) => ast::Item::Join(ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ts))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: @1.first,
        explicit_parens: false,
    }),
    _ => {
        yyerror(&@1, "unsupported: table reference");
        YYERROR();
        ast::Item::Empty
    }
};
}
|	TableRefs ',' EscapedTableRef
	{


// C: 		/* from a, b is default cross join */
// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), Tp: ast.CrossJoin}

let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_left = match left_item {
    ast::Item::Join(j) => ast::ResultSetNode::Join(Box::new(j)),
    ast::Item::TableSource(ts) => ast::ResultSetNode::TableSource(ts),
    _ => {
        yyerror(&@1, "unsupported: table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match right_item {
    ast::Item::Join(j) => ast::ResultSetNode::Join(Box::new(j)),
    ast::Item::TableSource(ts) => ast::ResultSetNode::TableSource(ts),
    _ => {
        yyerror(&@3, "unsupported: table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: Vec::new(),
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}

EscapedTableRef:
	TableRef %prec lowerThanSetKeyword
|	'{' Identifier TableRef '}'
	{


// C: 		/*
// C: 		 * ODBC escape syntax for outer join is { OJ join_table }
// C: 		 * Use an Identifier for OJ
// C: 		 */
// C: 		$$ = $3

  // 未翻译的产生式族：显式拒绝，避免骨架默认 $$ = $1 静默丢语义。
  yyerror(&@1, "unsupported: ODBC escape table reference");
  YYERROR();
}

TableRef:
	TableFactor
|	JoinTable
	{

// C: 上游无动作：`$$ = $1`（TableFactor 给 *ast.TableSource，
// C: JoinTable 给 *ast.Join；两者都是 ast.ResultSetNode）。
let v_ref: ast::Item = $1;
$$ = v_ref;
}

TableFactor:
	TableName PartitionNameListOpt TableAsNameOpt AsOfClauseOpt IndexHintListOpt TableSampleOpt
	{


// C: 		tn := $1.(*ast.TableName)
// C: 		tn.PartitionNames = $2.([]model.CIStr)
// C: 		tn.IndexHints = $5.([]*ast.IndexHint)
// C: 		if $6 != nil {
// C: 			tn.TableSample = $6.(*ast.TableSample)
// C: 		}
// C: 		if $4 != nil {
// C: 			tn.AsOf = $4.(*ast.AsOfClause)
// C: 		}
// C: 		$$ = &ast.TableSource{Source: tn, AsName: $3.(model.CIStr)}

let tn_item: ast::Item = $1;
let mut tn = match tn_item {
    ast::Item::TableName(t) => t,
    _ => {
        yyerror(&@1, "unsupported: table name");
        YYERROR();
        ast::TableName::default()
    }
};
// DDL 剩余片：`$2` PARTITION 直译（上游 `tn.PartitionNames = $2`，写进
// `TableName.partition_names`；`SELECT/UPDATE` 的分区选择经此路径）。
let v_parts_item: ast::Item = $2;
let v_parts = match v_parts_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::Strings(p) => p,
    _ => {
        yyerror(&@2, "unsupported: PARTITION selection");
        YYERROR();
        Vec::new()
    }
};
tn.partition_names = v_parts;
let alias_item: ast::Item = $3;
let (as_name, as_col_names) = match alias_item {
    ast::Item::TableAlias(a) => (a.name, a.col_names),
    ast::Item::Str(s) => (s, Vec::new()),
    ast::Item::Empty => (String::new(), Vec::new()),
    _ => {
        yyerror(&@3, "unsupported: table alias");
        YYERROR();
        (String::new(), Vec::new())
    }
};
// 片 41：`$5` 索引提示（USE/IGNORE/FORCE INDEX|KEY）。
let v_ih_item: ast::Item = $5;
let v_ih = match v_ih_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::IndexHints(h) => h,
    _ => {
        yyerror(&@5, "unsupported: index hint");
        YYERROR();
        Vec::new()
    }
};
tn.index_hints = v_ih;
$$ = ast::Item::TableSource(ast::TableSource {
    source: Box::new(ast::ResultSetNode::TableName(tn)),
    as_name,
    offset: @1.first,
    as_col_names: as_col_names,
    lateral: false,
});
}
|	SubSelect TableAsNameOpt
	{


// C: 		resultNode := $1.(*ast.SubqueryExpr).Query
// C: 		$$ = &ast.TableSource{Source: resultNode, AsName: $2.(model.CIStr)}

// 派生表：`(SELECT …) [AS] alias`。上游 `TableAsNameOpt` 可选，缺别名时
// `AsName` 是空 `model.CIStr`（语义/计划层才补名），本片同构接受：空别名
// 进入 AST，canonical 输出无别名形态（再解析仍同构）。聚合/JOIN 剩余片
// 起由显式拒绝改为直译。
let v_sub_expr: ast::Expr = $1;
let v_sub = match v_sub_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@1, "unsupported: derived table");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @1.first,
        }
    }
};
let v_alias_item: ast::Item = $2;
let (v_as_name, v_as_cols) = match v_alias_item {
    ast::Item::TableAlias(a) => (a.name, a.col_names),
    ast::Item::Str(s) => (s, Vec::new()),
    ast::Item::Empty => (String::new(), Vec::new()),
    _ => {
        yyerror(&@2, "unsupported: derived table alias");
        YYERROR();
        (String::new(), Vec::new())
    }
};
$$ = ast::Item::TableSource(ast::TableSource {
    source: v_sub.query,
    as_name: v_as_name,
    as_col_names: v_as_cols,
    lateral: false,
    offset: @1.first,
});
}
|	'(' TableRefs ')'
	{


// C: 		j := $2.(*ast.Join)
// C: 		j.ExplicitParens = true
// C: 		$$ = $2

// 片 38：括号表引用（MySQL `single_table_parens`/`joined_table_parens`/
// `table_reference_list_parens`）：`FROM (t1)` / `(t1, t2)` /
// `(t1 JOIN t2 ON …)`；`Join.explicit_parens` 记录括号，canonical 重建。
// MySQL 不接受 `(t1) alias`（语法无别名位），本规则同样无 alias 位置。
let v_pt_item: ast::Item = $2;
let mut v_pt_j = match v_pt_item {
    ast::Item::Join(j) => j,
    _ => {
        yyerror(&@2, "unsupported: parenthesized table reference");
        YYERROR();
        ast::Join::default()
    }
};
v_pt_j.explicit_parens = true;
$$ = ast::Item::Join(v_pt_j);
}

PartitionNameListOpt:
	/* empty */
	{


// C: 		$$ = []model.CIStr{}

// 上游：`$$ = []model.CIStr{}`；本片用 Item::Empty 表示“无 PARTITION”。
$$ = ast::Item::Empty;
}
|	"PARTITION" '(' PartitionNameList ')'
	{

// C: 		$$ = $3

// DDL 剩余片：`PARTITION (p0, …)` 分区选择直译（`[]model.CIStr` →
// `Item::Strings`；消费者写进 `TableName.partition_names` 或
// `InsertStmt.partition_names`）。
let v_parts = match yyframe[(3) - 1].take_strings() {
    Some(p) => p,
    None => {
        yyerror(&@3, "unsupported: PARTITION name list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::Strings(v_parts);
}

TableAsNameOpt:
	%prec empty
	{


// C: 		$$ = model.CIStr{}

// 上游：`$$ = model.CIStr{}`。
$$ = ast::Item::TableAlias(ast::TableAlias::default());
}
|	TableAsName

TableAsName:
	Identifier
	{


// C: 		$$ = model.NewCIStr($1)

// 上游无动作（`<ident>` -> `<item>` 的自动传递在 Rust 骨架里会丢载荷，
// 这里显式搬运）。
let s: String = $1;
$$ = ast::Item::TableAlias(ast::TableAlias { name: s, col_names: Vec::new() });
}
|	"AS" Identifier
	{


// C: 		$$ = model.NewCIStr($2)

// 上游：`$$ = model.NewCIStr($2)`。
let s: String = $2;
$$ = ast::Item::TableAlias(ast::TableAlias { name: s, col_names: Vec::new() });
}
|	Identifier '(' IdentList ')'
	{

// 片 41：MySQL 派生表列别名清单（`AS der(y, z)`；TiDB 语法未列）。
let v_tan_name: String = $1;
let v_tan_cols = match yyframe[(3) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: table alias column list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::TableAlias(ast::TableAlias { name: v_tan_name, col_names: v_tan_cols });
}
|	"AS" Identifier '(' IdentList ')'
	{

// 片 41：`AS der(y)` 派生表列别名清单。
let v_tan2_name: String = $2;
let v_tan2_cols = match yyframe[(4) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@4, "unsupported: table alias column list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::TableAlias(ast::TableAlias { name: v_tan2_name, col_names: v_tan2_cols });
}

IndexHintType:
	"USE" KeyOrIndex
	{

// C: 		$$ = ast.HintUse

$$ = ast::Item::IndexHintType(ast::IndexHintType::Use);
}
|	"IGNORE" KeyOrIndex
	{

// C: 		$$ = ast.HintIgnore

$$ = ast::Item::IndexHintType(ast::IndexHintType::Ignore);
}
|	"FORCE" KeyOrIndex
	{

// C: 		$$ = ast.HintForce

$$ = ast::Item::IndexHintType(ast::IndexHintType::Force);
}

IndexHintScope:
	{

// C: 		$$ = ast.HintForScan

$$ = ast::Item::IndexHintScope(ast::IndexHintScope::Scan);
}
|	"FOR" "JOIN"
	{

// C: 		$$ = ast.HintForJoin

$$ = ast::Item::IndexHintScope(ast::IndexHintScope::Join);
}
|	"FOR" "ORDER" "BY"
	{

// C: 		$$ = ast.HintForOrderBy

$$ = ast::Item::IndexHintScope(ast::IndexHintScope::OrderBy);
}
|	"FOR" "GROUP" "BY"
	{

// C: 		$$ = ast.HintForGroupBy

$$ = ast::Item::IndexHintScope(ast::IndexHintScope::GroupBy);
}

IndexHint:
	IndexHintType IndexHintScope '(' IndexNameList ')'
	{

// C: 		$$ = &ast.IndexHint{
// C: 			IndexNames: $4.([]model.CIStr),
// C: 			HintType:   $1.(ast.IndexHintType),
// C: 			HintScope:  $2.(ast.IndexHintScope),
// C: 		}

// 片 41：`USE/IGNORE/FORCE INDEX|KEY (...)` 索引提示直译。
let v_ih_type = match yyframe[(1) - 1].take_index_hint_type() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: index hint type");
        YYERROR();
        ast::IndexHintType::Use
    }
};
let v_ih_scope = match yyframe[(2) - 1].take_index_hint_scope() {
    Some(s) => s,
    None => {
        yyerror(&@2, "unsupported: index hint scope");
        YYERROR();
        ast::IndexHintScope::Scan
    }
};
let v_ih_names = match yyframe[(4) - 1].take_strings() {
    Some(n) => n,
    None => {
        yyerror(&@4, "unsupported: index hint names");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::IndexHint(ast::IndexHint {
    index_names: v_ih_names,
    hint_type: v_ih_type,
    hint_scope: v_ih_scope,
    offset: @1.first,
});
}

IndexNameList:
	{

// C: 		var nameList []model.CIStr
// C: 		$$ = nameList

(yyval).item = ast::Item::Strings(Vec::new());
}
|	Identifier
	{

// C: 		$$ = []model.CIStr{model.NewCIStr($1)}

let v_name: String = $1;
(yyval).item = ast::Item::Strings(vec![v_name]);
}
|	IndexNameList ',' Identifier
	{

// C: 		$$ = append($1.([]model.CIStr), model.NewCIStr($3))

let mut v_names = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(v) => v,
    _ => { yyerror(&@1, "unsupported: index name list"); YYERROR(); Vec::new() }
};
let v_name: String = $3;
v_names.push(v_name);
(yyval).item = ast::Item::Strings(v_names);
}
|	"PRIMARY"
	{

// C: 		$$ = []model.CIStr{model.NewCIStr($1)}

(yyval).item = ast::Item::Strings(vec!["PRIMARY".to_string()]);
}
|	IndexNameList ',' "PRIMARY"
	{

// C: 		$$ = append($1.([]model.CIStr), model.NewCIStr($3))

let mut v_names = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(v) => v,
    _ => { yyerror(&@1, "unsupported: index name list"); YYERROR(); Vec::new() }
};
v_names.push("PRIMARY".to_string());
(yyval).item = ast::Item::Strings(v_names);
}

IndexHintList:
	IndexHint
	{

// C: 		$$ = []*ast.IndexHint{$1.(*ast.IndexHint)}

let v_ihl_one = match yyframe[(1) - 1].take_index_hint() {
    Some(h) => h,
    None => {
        yyerror(&@1, "unsupported: index hint");
        YYERROR();
        ast::IndexHint::default()
    }
};
$$ = ast::Item::IndexHints(vec![v_ihl_one]);
}
|	IndexHintList IndexHint
	{

// C: 		$$ = append($1.([]*ast.IndexHint), $2.(*ast.IndexHint))

let mut v_ihl_list = match yyframe[(1) - 1].take_index_hints() {
    Some(h) => h,
    None => {
        yyerror(&@1, "unsupported: index hint list");
        YYERROR();
        Vec::new()
    }
};
let v_ihl_next = match yyframe[(2) - 1].take_index_hint() {
    Some(h) => h,
    None => {
        yyerror(&@2, "unsupported: index hint");
        YYERROR();
        ast::IndexHint::default()
    }
};
v_ihl_list.push(v_ihl_next);
$$ = ast::Item::IndexHints(v_ihl_list);
}

IndexHintListOpt:
	{


// C: 		$$ = []*ast.IndexHint{}

// 上游：`$$ = []*ast.IndexHint{}`。
$$ = ast::Item::IndexHints(Vec::new());
}
|	IndexHintList
	{

// 片 41：索引提示列表直通。
$$ = $1;
}

JoinTable:
	/* Use %prec to evaluate production TableRef before cross join */
	TableRef CrossOpt TableRef %prec tableRefPriority
	{

// C: 		$$ = ast.NewCrossJoin($1.(ast.ResultSetNode), $3.(ast.ResultSetNode))

let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: Vec::new(),
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef CrossOpt TableRef "ON" Expression
	{

// C: 		on := &ast.OnCondition{Expr: $5}
// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), Tp: ast.CrossJoin, On: on}

let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_expr: ast::Expr = $5;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: Some(ast::OnCondition { expr: v_expr, offset: @4.first }),
    r#using: Vec::new(),
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef CrossOpt TableRef "USING" '(' ColumnNameList ')'
	{

// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), Tp: ast.CrossJoin, Using: $6.([]*ast.ColumnName)}

// JOIN 扩展片：`USING (col, …)` 直译（`Join.Using`）。
let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_using_item: ast::Item = $6;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_using = match v_using_item {
    ast::Item::ColumnNames(cols) => cols,
    _ => {
        yyerror(&@6, "unsupported: USING column list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: v_using,
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef JoinType OuterOpt "JOIN" TableRef "ON" Expression
	{

// C: 		on := &ast.OnCondition{Expr: $7}
// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $5.(ast.ResultSetNode), Tp: $2.(ast.JoinType), On: on}

let left_item: ast::Item = $1;
let jt_item: ast::Item = $2;
let right_item: ast::Item = $5;
let v_expr: ast::Expr = $7;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_tp = match jt_item {
    ast::Item::JoinType(v_t) => v_t,
    _ => {
        yyerror(&@2, "unsupported: join type");
        YYERROR();
        ast::JoinType::CrossJoin
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@5, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: v_tp,
    on: Some(ast::OnCondition { expr: v_expr, offset: @6.first }),
    r#using: Vec::new(),
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef JoinType OuterOpt "JOIN" TableRef "USING" '(' ColumnNameList ')'
	{

// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $5.(ast.ResultSetNode), Tp: $2.(ast.JoinType), Using: $8.([]*ast.ColumnName)}

// JOIN 扩展片：`LEFT|RIGHT [OUTER] JOIN … USING (col, …)`。
let left_item: ast::Item = $1;
let jt_item: ast::Item = $2;
let right_item: ast::Item = $5;
let v_using_item: ast::Item = $8;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_tp = match jt_item {
    ast::Item::JoinType(v_t) => v_t,
    _ => {
        yyerror(&@2, "unsupported: join type");
        YYERROR();
        ast::JoinType::CrossJoin
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@5, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_using = match v_using_item {
    ast::Item::ColumnNames(cols) => cols,
    _ => {
        yyerror(&@8, "unsupported: USING column list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: v_tp,
    on: None,
    r#using: v_using,
    natural_join: false,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef "NATURAL" "JOIN" TableRef
	{

// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $4.(ast.ResultSetNode), NaturalJoin: true}

// JOIN 扩展片：`NATURAL JOIN`（无条件；`NaturalJoin` 置位）。
let left_item: ast::Item = $1;
let right_item: ast::Item = $4;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@4, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: Vec::new(),
    natural_join: true,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef "NATURAL" JoinType OuterOpt "JOIN" TableRef
	{

// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $6.(ast.ResultSetNode), Tp: $3.(ast.JoinType), NaturalJoin: true}

// JOIN 扩展片：`NATURAL LEFT|RIGHT [OUTER] JOIN`（无条件）。
let left_item: ast::Item = $1;
let jt_item: ast::Item = $3;
let right_item: ast::Item = $6;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_tp = match jt_item {
    ast::Item::JoinType(v_t) => v_t,
    _ => {
        yyerror(&@3, "unsupported: join type");
        YYERROR();
        ast::JoinType::CrossJoin
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@6, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: v_tp,
    on: None,
    r#using: Vec::new(),
    natural_join: true,
    straight_join: false,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef "STRAIGHT_JOIN" TableRef
	{

// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), StraightJoin: true}

// JOIN 扩展片：`STRAIGHT_JOIN`（无条件）。
let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: Vec::new(),
    natural_join: false,
    straight_join: true,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef "STRAIGHT_JOIN" TableRef "ON" Expression
	{

// C: 		on := &ast.OnCondition{Expr: $5}
// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), StraightJoin: true, On: on}

// JOIN 扩展片：`STRAIGHT_JOIN … ON`。
let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_expr: ast::Expr = $5;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: Some(ast::OnCondition { expr: v_expr, offset: @4.first }),
    r#using: Vec::new(),
    natural_join: false,
    straight_join: true,
    offset: @1.first,
    explicit_parens: false,
});
}
|	TableRef "STRAIGHT_JOIN" TableRef "USING" '(' ColumnNameList ')'
	{

// C: 		on := nil
// C: 		$$ = &ast.Join{Left: $1.(ast.ResultSetNode), Right: $3.(ast.ResultSetNode), StraightJoin: true, Using: $6.([]*ast.ColumnName)}

// JOIN 扩展片：`STRAIGHT_JOIN … USING`。
let left_item: ast::Item = $1;
let right_item: ast::Item = $3;
let v_using_item: ast::Item = $6;
let v_left = match ast::ResultSetNode::from_item(left_item) {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_right = match ast::ResultSetNode::from_item(right_item) {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: join table reference");
        YYERROR();
        ast::ResultSetNode::Join(Box::new(ast::Join::default()))
    }
};
let v_using = match v_using_item {
    ast::Item::ColumnNames(cols) => cols,
    _ => {
        yyerror(&@6, "unsupported: USING column list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::Join(ast::Join {
    left: Some(Box::new(v_left)),
    right: Some(Box::new(v_right)),
    tp: ast::JoinType::CrossJoin,
    on: None,
    r#using: v_using,
    natural_join: false,
    straight_join: true,
    offset: @1.first,
    explicit_parens: false,
});
}

JoinType:
	"LEFT"
	{

// C: 		$$ = ast.LeftJoin

$$ = ast::Item::JoinType(ast::JoinType::LeftJoin);
}
|	"RIGHT"
	{

// C: 		$$ = ast.RightJoin

$$ = ast::Item::JoinType(ast::JoinType::RightJoin);
}

OuterOpt:
	{}
|	"OUTER"

CrossOpt:
	"JOIN"
|	"CROSS" "JOIN"
|	"INNER" "JOIN"

LimitClause:
	{

// C: 		$$ = nil

(yyval).item = ast::Item::Empty;
}
|	"LIMIT" LimitOption
	{

// C: 		$$ = &ast.Limit{Count: $2.(ast.ValueExpr)}

// DML 扩展片：`UPDATE/DELETE … LIMIT n` 直译。
let v_count = match yyframe[(2) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@2, "unsupported: LIMIT count");
        YYERROR();
        ast::Expr::Empty
    }
};
$$ = ast::Item::Limit(ast::Limit {
    count: Some(Box::new(v_count)),
    offset: None,
    pos: @1.first,
});
}

LimitOption:
	LengthNum
	{

// C: 		$$ = ast.NewValueExpr($1, parser.charset, parser.collation)

// `ast.NewValueExpr(uint64)`：位置取数字字面量起始（TiDB 节点无 offset）。
let v_len = match yyframe[(1) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: LIMIT count");
        YYERROR();
        0
    }
};
$$ = ast::Item::Expr(ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Int(v_len),
    offset: @1.first,
}));
}
|	paramMarker
	{

// C: 		$$ = ast.NewParamMarkerExpr(yyS[yypt].offset)

// DDL 剩余片：`LIMIT ?` / `LIMIT ?, ?` 的占位符直译（`ParamMarkerExpr`
// 走 `Item::Expr` 通道，与 LengthNum 臂同形；canonical 恒输出 `?`）。
$$ = ast::Item::Expr(ast::Expr::ParamMarkerExpr(ast::ParamMarkerExpr {
    offset: @1.first,
}));
}

RowOrRows:
	"ROW"
|	"ROWS"

FirstOrNext:
	"FIRST"
|	"NEXT"

FetchFirstOpt:
	{

// C: 		$$ = ast.NewValueExpr(uint64(1), parser.charset, parser.collation)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	LimitOption

SelectStmtLimit:
	"LIMIT" LimitOption
	{

// C: 		$$ = &ast.Limit{Count: $2.(ast.ExprNode)}

let v_count = match yyframe[(2) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@2, "unsupported: LIMIT count");
        YYERROR();
        ast::Expr::Empty
    }
};
$$ = ast::Item::Limit(ast::Limit {
    count: Some(Box::new(v_count)),
    offset: None,
    pos: @1.first,
});
}
|	"LIMIT" LimitOption ',' LimitOption
	{

// C: 		$$ = &ast.Limit{Offset: $2.(ast.ExprNode), Count: $4.(ast.ExprNode)}

let v_offset = match yyframe[(2) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@2, "unsupported: LIMIT offset");
        YYERROR();
        ast::Expr::Empty
    }
};
let v_count = match yyframe[(4) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@4, "unsupported: LIMIT count");
        YYERROR();
        ast::Expr::Empty
    }
};
$$ = ast::Item::Limit(ast::Limit {
    count: Some(Box::new(v_count)),
    offset: Some(Box::new(v_offset)),
    pos: @1.first,
});
}
|	"LIMIT" LimitOption "OFFSET" LimitOption
	{

// C: 		$$ = &ast.Limit{Offset: $4.(ast.ExprNode), Count: $2.(ast.ExprNode)}

let v_count = match yyframe[(2) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@2, "unsupported: LIMIT count");
        YYERROR();
        ast::Expr::Empty
    }
};
let v_offset = match yyframe[(4) - 1].take_expr() {
    Some(e) => e,
    None => {
        yyerror(&@4, "unsupported: LIMIT offset");
        YYERROR();
        ast::Expr::Empty
    }
};
$$ = ast::Item::Limit(ast::Limit {
    count: Some(Box::new(v_count)),
    offset: Some(Box::new(v_offset)),
    pos: @1.first,
});
}
|	"FETCH" FirstOrNext FetchFirstOpt RowOrRows "ONLY"
	{

// C: 		$$ = &ast.Limit{Count: $3.(ast.ExprNode)}

// SQL:2008 FETCH FIRST/NEXT 分页形式：本片未译，显式拒绝。
yyerror(&@1, "unsupported: FETCH FIRST/NEXT ... ONLY");
YYERROR();
}

SelectStmtLimitOpt:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	SelectStmtLimit
	{

// C: 上游由 SelectStmt 的 `st.Limit = $5.(*ast.Limit)` 接线。
let v_limit_item: ast::Item = $1;
$$ = v_limit_item;
}

SelectStmtOpt:
	TableOptimizerHints
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.TableHints = $1.([]*ast.TableOptimizerHint)
// C: 		$$ = opt

// 优化器 hint 注释（`/*+ … */`）尚未词法化；显式拒绝，不静默丢 hint。
yyerror(&@1, "unsupported: SELECT option (table hints)");
YYERROR();
}
|	DistinctOpt
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		if $1.(bool) {
// C: 			opt.Distinct = true
// C: 		} else {
// C: 			opt.Distinct = false
// C: 			opt.ExplicitAll = true
// C: 		}
// C: 		$$ = opt

let v_is_distinct = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: SELECT options");
        YYERROR();
        false
    }
};
let mut v_opt = ast::SelectStmtOpts::default();
v_opt.sql_cache = true;
if v_is_distinct {
    v_opt.distinct = true;
} else {
    v_opt.distinct = false;
    v_opt.explicit_all = true;
}
$$ = ast::Item::SelectStmtOpts(v_opt);
}
|	Priority
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.Priority = $1.(mysql.PriorityEnum)
// C: 		$$ = opt

yyerror(&@1, "unsupported: SELECT option (priority)");
YYERROR();
}
|	"SQL_SMALL_RESULT"
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.SQLSmallResult = true
// C: 		$$ = opt

// 片 41：`SQL_SMALL_RESULT` 直译（`SelectStmtOpts.sql_small_result`）。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts {
    sql_small_result: true,
    ..ast::SelectStmtOpts::default()
});
}
|	"SQL_BIG_RESULT"
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.SQLBigResult = true
// C: 		$$ = opt

// 片 41：`SQL_BIG_RESULT` 直译（`SelectStmtOpts.sql_big_result`）。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts {
    sql_big_result: true,
    ..ast::SelectStmtOpts::default()
});
}
|	"SQL_BUFFER_RESULT"
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.SQLBufferResult = true
// C: 		$$ = opt

// 片 41：`SQL_BUFFER_RESULT` 直译（`SelectStmtOpts.sql_buffer_result`）。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts {
    sql_buffer_result: true,
    ..ast::SelectStmtOpts::default()
});
}
|	SelectStmtSQLCache
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = $1.(bool)
// C: 		$$ = opt

yyerror(&@1, "unsupported: SELECT option (SQL_CACHE/SQL_NO_CACHE)");
YYERROR();
}
|	"SQL_CALC_FOUND_ROWS"
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.CalcFoundRows = true
// C: 		$$ = opt

// 片 41：`SQL_CALC_FOUND_ROWS` 直译（`SelectStmtOpts.calc_found_rows`）。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts {
    calc_found_rows: true,
    ..ast::SelectStmtOpts::default()
});
}
|	"STRAIGHT_JOIN"
	{

// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		opt.StraightJoin = true
// C: 		$$ = opt

// 片 39 小项：`SELECT STRAIGHT_JOIN` 选项直接进入 `SelectStmtOpts`（MySQL
// 26.10 接受；EXPLAIN 样本中出现）。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts {
    straight_join: true,
    ..ast::SelectStmtOpts::default()
});
}

SelectStmtOpts:
	%prec empty
	{


// C: 		opt := &ast.SelectStmtOpts{}
// C: 		opt.SQLCache = true
// C: 		$$ = opt

// 上游：`opt := &ast.SelectStmtOpts{}; opt.SQLCache = true`。
$$ = ast::Item::SelectStmtOpts(ast::SelectStmtOpts::default());
}
|	SelectStmtOptsList %prec lowerThanSelectOpt
	{

// C: 上游把 `SelectStmtOptsList` 的 `*ast.SelectStmtOpts` 直接上传。
let v_opts_item: ast::Item = $1;
$$ = v_opts_item;
}

SelectStmtOptsList:
	SelectStmtOptsList SelectStmtOpt
	{

// C: 		opts := $1.(*ast.SelectStmtOpts)
// C: 		opt := $2.(*ast.SelectStmtOpts)

// C: 		// Merge options.
// C: 		// Always use the first hint.
// C: 		if opt.TableHints != nil && opts.TableHints == nil {
// C: 			opts.TableHints = opt.TableHints
// C: 		}
// C: 		if opt.Distinct {
// C: 			opts.Distinct = true
// C: 		}
// C: 		if opt.Priority != mysql.NoPriority {
// C: 			opts.Priority = opt.Priority
// C: 		}
// C: 		if opt.SQLSmallResult {
// C: 			opts.SQLSmallResult = true
// C: 		}
// C: 		if opt.SQLBigResult {
// C: 			opts.SQLBigResult = true
// C: 		}
// C: 		if opt.SQLBufferResult {
// C: 			opts.SQLBufferResult = true
// C: 		}
// C: 		if !opt.SQLCache {
// C: 			opts.SQLCache = false
// C: 		}
// C: 		if opt.CalcFoundRows {
// C: 			opts.CalcFoundRows = true
// C: 		}
// C: 		if opt.StraightJoin {
// C: 			opts.StraightJoin = true
// C: 		}
// C: 		if opt.ExplicitAll {
// C: 			opts.ExplicitAll = true
// C: 		}

// C: 		if opts.Distinct && opts.ExplicitAll {
// C: 			yylex.AppendError(ErrWrongUsage.GenWithStackByArgs("ALL", "DISTINCT"))
// C: 			return 1
// C: 		}

// C: 		$$ = opts

let mut v_opts = match yyframe[(1) - 1].take_select_stmt_opts() {
    Some(o) => o,
    None => {
        yyerror(&@1, "unsupported: SELECT options");
        YYERROR();
        ast::SelectStmtOpts::default()
    }
};
let v_opt = match yyframe[(2) - 1].take_select_stmt_opts() {
    Some(o) => o,
    None => {
        yyerror(&@2, "unsupported: charset/binary type option");
        YYERROR();
        ast::SelectStmtOpts::default()
    }
};
if v_opt.distinct {
    v_opts.distinct = true;
}
if !v_opt.sql_cache {
    v_opts.sql_cache = false;
}
if v_opt.explicit_all {
    v_opts.explicit_all = true;
}
if v_opt.straight_join {
    v_opts.straight_join = true;
}
if v_opt.sql_small_result {
    v_opts.sql_small_result = true;
}
if v_opt.sql_big_result {
    v_opts.sql_big_result = true;
}
if v_opt.sql_buffer_result {
    v_opts.sql_buffer_result = true;
}
if v_opt.calc_found_rows {
    v_opts.calc_found_rows = true;
}
if v_opts.distinct && v_opts.explicit_all {
    yyerror(&@2, "ALL and DISTINCT can't be used together");
    YYERROR();
}
$$ = ast::Item::SelectStmtOpts(v_opts);
}
|	SelectStmtOpt

TableOptimizerHints:
	hintComment
	{

// C: 		hints, warns := parser.parseHint($1)
// C: 		for _, w := range warns {
// C: 			yylex.AppendError(w)
// C: 			parser.lastErrorAsWarn()
// C: 		}
// C: 		$$ = hints

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TableOptimizerHintsOpt:
	/* empty */
	{

// C: 		$$ = nil

(yyval).item = ast::Item::Empty;
}
|	TableOptimizerHints
	{

// C: 上游无动作（`$$ = $1`）。

// DML 片：`/*+ … */` 优化器 hint 未译——显式拒绝（不静默丢弃 hint）。
yyerror(&@1, "unsupported: table optimizer hint");
YYERROR();
}

SelectStmtSQLCache:
	"SQL_CACHE"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SQL_NO_CACHE"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SelectStmtFieldList:
	FieldList
	{


// C: 		$$ = &ast.FieldList{Fields: $1.([]*ast.SelectField)}

let f: ast::Item = $1;
$$ = match f {
    ast::Item::FieldList(fl) => ast::Item::FieldList(fl),
    _ => {
        yyerror(&@1, "unsupported: SELECT field list");
        YYERROR();
        ast::Item::Empty
    }
};
}

SelectStmtGroup:
	/* EMPTY */
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	GroupByClause
	{

// 上游 `$$ = $1`（`<item>` 直通）；GroupByClause 自身动作已构造节点。
let v_select_group_item: ast::Item = $1;
$$ = v_select_group_item;
}

SelectStmtIntoOption:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	SelectIntoClause
	{

// 片 41：`INTO OUTFILE|DUMPFILE|var_list` 透传。
$$ = $1;
}

SelectIntoClauseOpt:
	{
$$ = ast::Item::Empty;
}
|	SelectIntoClause
	{
$$ = $1;
}

SelectIntoClause:
	"INTO" "OUTFILE" stringLit Fields Lines
	{


// C: 		x := &ast.SelectIntoOption{
// C: 			Tp:       ast.SelectIntoOutfile,
// C: 			FileName: $3,
// C: 		}
// C: 		if $4 != nil {
// C: 			x.FieldsInfo = $4.(*ast.FieldsClause)
// C: 		}
// C: 		if $5 != nil {
// C: 			x.LinesInfo = $5.(*ast.LinesClause)
// C: 		}

// C: 		$$ = x

// 片 41：`SELECT … INTO OUTFILE '…' [FIELDS …] [LINES …]` 直译。
let v_sio_file: String = $3;
let v_sio_fields_item: ast::Item = $4;
let v_sio_fields = match v_sio_fields_item {
    ast::Item::Empty => None,
    ast::Item::FieldsClause(f) => Some(*f),
    _ => {
        yyerror(&@4, "unsupported: INTO OUTFILE FIELDS clause");
        YYERROR();
        None
    }
};
let v_sio_lines_item: ast::Item = $5;
let v_sio_lines = match v_sio_lines_item {
    ast::Item::Empty => None,
    ast::Item::LinesClause(l) => Some(*l),
    _ => {
        yyerror(&@5, "unsupported: INTO OUTFILE LINES clause");
        YYERROR();
        None
    }
};
$$ = ast::Item::SelectIntoOption(Box::new(ast::SelectIntoOption {
    tp: ast::SelectIntoType::Outfile,
    file_name: v_sio_file,
    fields_info: v_sio_fields,
    lines_info: v_sio_lines,
    vars: Vec::new(),
    offset: @1.first,
}));
}
|	"INTO" "DUMPFILE" stringLit
	{

// 片 41：`SELECT … INTO DUMPFILE '…'`。
let v_sio_dump: String = $3;
$$ = ast::Item::SelectIntoOption(Box::new(ast::SelectIntoOption {
    tp: ast::SelectIntoType::Dumpfile,
    file_name: v_sio_dump,
    fields_info: None,
    lines_info: None,
    vars: Vec::new(),
    offset: @1.first,
}));
}
|	"INTO" IntoVarList
	{

// 片 41：`SELECT … INTO @v, local_var`。
let v_sio_vars = match yyframe[(2) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@2, "unsupported: SELECT INTO variable list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectIntoOption(Box::new(ast::SelectIntoOption {
    tp: ast::SelectIntoType::Variables,
    file_name: String::new(),
    fields_info: None,
    lines_info: None,
    vars: v_sio_vars,
    offset: @1.first,
}));
}

IntoVarList:
	IntoVar
	{

let v_ivl_one: ast::Expr = $1;
$$ = ast::Item::ExprList(vec![v_ivl_one]);
}
|	IntoVarList ',' IntoVar
	{

let mut v_ivl_list = match yyframe[(1) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: SELECT INTO variable list");
        YYERROR();
        Vec::new()
    }
};
let v_ivl_next: ast::Expr = $3;
v_ivl_list.push(v_ivl_next);
$$ = ast::Item::ExprList(v_ivl_list);
}

IntoVar:
	Identifier
	{

// 局部变量（未带 `@`）：镜像为 ColumnNameExpr；canonical 裸写。
let v_iv_name: String = $1;
$$ = ast::Expr::ColumnNameExpr(ast::ColumnNameExpr {
    name: ast::ColumnName { schema: String::new(), table: String::new(), name: v_iv_name },
    offset: @1.first,
});
}
|	singleAtIdentifier
	{

// 用户变量 `@var`。
let v_iv_at: String = $1;
let v_iv_u = v_iv_at.strip_prefix('@').unwrap_or(&v_iv_at).to_string();
$$ = ast::Expr::VariableExpr(ast::VariableExpr {
    name: v_iv_u,
    is_global: false,
    is_system: false,
    explicit_scope: false,
    value: None,
    offset: @1.first,
});
}

// See https://dev.mysql.com/doc/refman/5.7/en/subqueries.html
SubSelect:
	'(' SelectStmt ')'
	{

// C: 		rs := $2.(*ast.SelectStmt)
// C: 		endOffset := parser.endOffset(&yyS[yypt])
// C: 		parser.setLastSelectFieldText(rs, endOffset)
// C: 		src := parser.src
// C: 		// See the implementation of yyParse function
// C: 		rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 		$$ = &ast.SubqueryExpr{Query: rs}

// 集合运算片：`SubSelect` 是 `<expr>`（上游 `*ast.SubqueryExpr`）。这里只
// 构造 `SubqueryExpr{Query}`；`SetText` 是 projection 源文本切片，本片
// `SelectField.text` 恒空，跳过。`SimpleExpr: SubSelect` 仍是显式拒绝，
// 因此本节点目前只经集合运算操作数路径进入 AST。
let v_stmt: ast::Statement = (::std::mem::take(&mut yyframe[(2) - 1])).statement;
match v_stmt {
    ast::Statement::Select(v_sel) => {
        (yyval).expr = ast::Expr::SubqueryExpr(ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(v_sel)),
            offset: yyflocs[(1) - 1].first,
        });
    }
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: select statement");
        YYERROR();
    }
}
}
|	'(' SetOprStmt ')'
	{

// C: 		rs := $2.(*ast.SetOprStmt)
// C: 		src := parser.src
// C: 		rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 		$$ = &ast.SubqueryExpr{Query: rs}

let v_stmt: ast::Statement = (::std::mem::take(&mut yyframe[(2) - 1])).statement;
match v_stmt {
    ast::Statement::SetOpr(v_set) => {
        (yyval).expr = ast::Expr::SubqueryExpr(ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::SetOpr(v_set)),
            offset: yyflocs[(1) - 1].first,
        });
    }
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operation statement");
        YYERROR();
    }
}
}
|	'(' SelectStmtWithClause ')'
	{

// C: 		switch rs := $2.(type) {
// C: 		case *ast.SelectStmt:
// C: 			endOffset := parser.endOffset(&yyS[yypt])
// C: 			parser.setLastSelectFieldText(rs, endOffset)
// C: 			src := parser.src
// C: 			// See the implementation of yyParse function
// C: 			rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 			$$ = &ast.SubqueryExpr{Query: rs}
// C: 		case *ast.SetOprStmt:
// C: 			src := parser.src
// C: 			rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 			$$ = &ast.SubqueryExpr{Query: rs}
// C: 		}

// `(WITH … SELECT …)`：内层 `<statement>` 已携带 WithClause；直接包成
// SubqueryExpr（源文本切片 SetText 不建模）。
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::Select(v_sel) => {
        (yyval).expr = ast::Expr::SubqueryExpr(ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(v_sel)),
            offset: @1.first,
        });
    }
    ast::Statement::SetOpr(v_set) => {
        (yyval).expr = ast::Expr::SubqueryExpr(ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::SetOpr(v_set)),
            offset: @1.first,
        });
    }
    _ => {
        yyerror(&@2, "unsupported: subquery statement");
        YYERROR();
    }
}
}
|	'(' SubSelect ')'
	{

// C: 		subQuery := $2.(*ast.SubqueryExpr).Query
// C: 		isRecursive := true
// C: 		// remove redundant brackets like '((select 1))'
// C: 		for isRecursive {
// C: 			if _, isRecursive = subQuery.(*ast.SubqueryExpr); isRecursive {
// C: 				subQuery = subQuery.(*ast.SubqueryExpr).Query
// C: 			}
// C: 		}
// C: 		switch rs := subQuery.(type) {
// C: 		case *ast.SelectStmt:
// C: 			endOffset := parser.endOffset(&yyS[yypt])
// C: 			parser.setLastSelectFieldText(rs, endOffset)
// C: 			src := parser.src
// C: 			rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 			$$ = &ast.SubqueryExpr{Query: rs}
// C: 		case *ast.SetOprStmt:
// C: 			src := parser.src
// C: 			rs.SetText(parser.lexer.client, src[yyS[yypt-1].offset:yyS[yypt].offset])
// C: 			$$ = &ast.SubqueryExpr{Query: rs}
// C: 		}

// 去掉多余括号（`((SELECT 1))`）：本片 `SubqueryExpr.Query` 已直接指向
// SelectStmt/SetOprStmt（不会嵌套 SubqueryExpr），保持上游语义；外层括号
// 起点覆盖 offset。
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(2) - 1])).expr;
match v_expr {
    ast::Expr::SubqueryExpr(v_sub) => {
        (yyval).expr = ast::Expr::SubqueryExpr(ast::SubqueryExpr {
            query: v_sub.query,
            offset: yyflocs[(1) - 1].first,
        });
    }
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: subquery expression");
        YYERROR();
    }
}
}

// See https://dev.mysql.com/doc/refman/8.0/en/innodb-locking-reads.html
SelectLockOpt:
	/* empty */
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	"FOR" "UPDATE" OfTablesOpt
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForUpdate,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

// 片 41：`FOR UPDATE` 锁定子句（`SelectLockInfo`）。
let v_lock_upd_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR UPDATE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForUpdate,
    tables: v_lock_upd_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"FOR" "SHARE" OfTablesOpt
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForShare,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_shr_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR SHARE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForShare,
    tables: v_lock_shr_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"FOR" "UPDATE" OfTablesOpt "NOWAIT"
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForUpdateNoWait,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_unw_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR UPDATE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForUpdateNoWait,
    tables: v_lock_unw_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"FOR" "UPDATE" OfTablesOpt "WAIT" NUM
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForUpdateWaitN,
// C: 			WaitSec:  getUint64FromNUM($5),
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_uw_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR UPDATE OF table list");
        YYERROR();
        Vec::new()
    }
};
let v_lock_wait_num = match yyframe[(5) - 1].take_int() {
    Some(n) if n >= 0 => n as u64,
    _ => {
        yyerror(&@5, "unsupported: FOR UPDATE WAIT seconds");
        YYERROR();
        0
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForUpdateWaitN,
    tables: v_lock_uw_tables,
    wait_sec: v_lock_wait_num,
    offset: @1.first,
}));
}
|	"FOR" "SHARE" OfTablesOpt "NOWAIT"
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForShareNoWait,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_snw_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR SHARE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForShareNoWait,
    tables: v_lock_snw_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"FOR" "UPDATE" OfTablesOpt "SKIP" "LOCKED"
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForUpdateSkipLocked,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_usl_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR UPDATE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForUpdateSkipLocked,
    tables: v_lock_usl_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"FOR" "SHARE" OfTablesOpt "SKIP" "LOCKED"
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForShareSkipLocked,
// C: 			Tables:   $3.([]*ast.TableName),
// C: 		}

let v_lock_ssl_tables = match yyframe[(3) - 1].take_table_names() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: FOR SHARE OF table list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForShareSkipLocked,
    tables: v_lock_ssl_tables,
    wait_sec: 0,
    offset: @1.first,
}));
}
|	"LOCK" "IN" "SHARE" "MODE"
	{

// C: 		$$ = &ast.SelectLockInfo{
// C: 			LockType: ast.SelectLockForShare,
// C: 			Tables:   []*ast.TableName{},
// C: 		}

$$ = ast::Item::SelectLockInfo(Box::new(ast::SelectLockInfo {
    lock_type: ast::SelectLockType::ForShare,
    tables: Vec::new(),
    wait_sec: 0,
    offset: @1.first,
}));
}

OfTablesOpt:
	/* empty */
	{

// C: 		$$ = []*ast.TableName{}

$$ = ast::Item::TableNames(Vec::new());
}
|	"OF" TableNameList
	{

// C: 		$$ = $2.([]*ast.TableName)

let v_oft_item: ast::Item = $2;
$$ = match v_oft_item {
    ast::Item::TableNames(t) => ast::Item::TableNames(t),
    _ => {
        yyerror(&@2, "unsupported: OF table list");
        YYERROR();
        ast::Item::TableNames(Vec::new())
    }
};
}

SetOprStmt:
	SetOprStmtWoutLimitOrderBy
|	SetOprStmtWithLimitOrderBy
|	WithClause SetOprStmtWithLimitOrderBy
	{

// C: 		setOpr := $2.(*ast.SetOprStmt)
// C: 		setOpr.With = $1.(*ast.WithClause)
// C: 		$$ = setOpr

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::SetOpr(mut v_set) => {
        v_set.with = Some(v_with);
        (yyval).statement = ast::Statement::SetOpr(v_set);
    }
    _ => {
        yyerror(&@2, "unsupported: set operation statement");
        YYERROR();
    }
}
}
|	WithClause SetOprStmtWoutLimitOrderBy
	{

// C: 		setOpr := $2.(*ast.SetOprStmt)
// C: 		setOpr.With = $1.(*ast.WithClause)
// C: 		$$ = setOpr

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::SetOpr(mut v_set) => {
        v_set.with = Some(v_with);
        (yyval).statement = ast::Statement::SetOpr(v_set);
    }
    _ => {
        yyerror(&@2, "unsupported: set operation statement");
        YYERROR();
    }
}
}

// See https://dev.mysql.com/doc/refman/5.7/en/union.html
// See https://mariadb.com/kb/en/intersect/
// See https://mariadb.com/kb/en/except/
SetOprStmtWoutLimitOrderBy:
	SetOprClauseList SetOpr SelectStmt
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-1])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: $1.([]ast.Node)}}
// C: 		st := $3.(*ast.SelectStmt)
// C: 		setOpr.Limit = st.Limit
// C: 		setOpr.OrderBy = st.OrderBy
// C: 		st.Limit = nil
// C: 		st.OrderBy = nil
// C: 		st.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		setOpr.SelectList.Selects = append(setOpr.SelectList.Selects, st)
// C: 		$$ = setOpr

// 尾操作数 `SelectStmt`：其 ORDER BY / LIMIT 上提到 SetOprStmt，随后在
// SelectStmt 上清空（与上游同序）。`setLastSelectFieldText` 只写 projection
// 源文本切片，本片 `SelectField.text` 恒空，跳过。
let v_nodes_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_selects = match v_nodes_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_stmt: ast::Statement = (::std::mem::take(&mut yyframe[(3) - 1])).statement;
let mut st = match v_stmt {
    ast::Statement::Select(s) => *s,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: select statement");
        YYERROR();
        ast::SelectStmt::default()
    }
};
st.after_set_operator = Some(v_tp);
let v_order_by = st.order_by.take();
let v_limit = st.limit.take();
v_selects.push(ast::SetOprItem::Select(Box::new(st)));
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: v_selects,
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: v_order_by,
    limit: v_limit,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SetOprClauseList SetOpr SubSelect
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-1])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		var setOprList2 []ast.Node
// C: 		var with2 *ast.WithClause
// C: 		var limit2 *ast.Limit
// C: 		var orderBy2 *ast.OrderByClause
// C: 		switch x := $3.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList2 = []ast.Node{x}
// C: 			with2 = x.With
// C: 		case *ast.SetOprStmt:
// C: 			// child setOprStmt's limit and order should also make sense
// C: 			// we should separate it out from other normal SetOprSelectList.
// C: 			setOprList2 = x.SelectList.Selects
// C: 			with2 = x.With
// C: 			limit2 = x.Limit
// C: 			orderBy2 = x.OrderBy
// C: 		}
// C: 		nextSetOprList := &ast.SetOprSelectList{Selects: setOprList2, With: with2, Limit: limit2, OrderBy: orderBy2}
// C: 		nextSetOprList.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		setOprList := append(setOprList1, nextSetOprList)
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		$$ = setOpr

// 尾操作数 `SubSelect`：解包成嵌套 `SetOprSelectList`（`from_subquery` 复刻
// 上游两分支；`With` 恒 nil，CTE 走显式拒绝）。
let v_nodes_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_selects = match v_nodes_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(3) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(3) - 1].first,
        }
    }
};
let mut v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
v_inner.after_set_operator = Some(v_tp);
v_selects.push(ast::SetOprItem::SelectList(Box::new(v_inner)));
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: v_selects,
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: None,
    limit: None,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}

SetOprStmtWithLimitOrderBy:
	SetOprClauseList SetOpr SubSelect OrderBy
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-2])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		var setOprList2 []ast.Node
// C: 		var with2 *ast.WithClause
// C: 		var limit2 *ast.Limit
// C: 		var orderBy2 *ast.OrderByClause
// C: 		switch x := $3.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList2 = []ast.Node{x}
// C: 			with2 = x.With
// C: 		case *ast.SetOprStmt:
// C: 			setOprList2 = x.SelectList.Selects
// C: 			with2 = x.With
// C: 			limit2 = x.Limit
// C: 			orderBy2 = x.OrderBy
// C: 		}
// C: 		nextSetOprList := &ast.SetOprSelectList{Selects: setOprList2, With: with2, Limit: limit2, OrderBy: orderBy2}
// C: 		nextSetOprList.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		setOprList := append(setOprList1, nextSetOprList)
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.OrderBy = $4.(*ast.OrderByClause)
// C: 		$$ = setOpr

let v_nodes_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_selects = match v_nodes_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(3) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(3) - 1].first,
        }
    }
};
let mut v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
v_inner.after_set_operator = Some(v_tp);
v_selects.push(ast::SetOprItem::SelectList(Box::new(v_inner)));
let v_ob_item: ast::Item = (::std::mem::take(&mut yyframe[(4) - 1])).item;
let v_order_by = match v_ob_item {
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&yyflocs[(4) - 1], "unsupported: ORDER BY clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: v_selects,
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: v_order_by,
    limit: None,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SetOprClauseList SetOpr SubSelect SelectStmtLimit
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-2])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		var setOprList2 []ast.Node
// C: 		var with2 *ast.WithClause
// C: 		var limit2 *ast.Limit
// C: 		var orderBy2 *ast.OrderByClause
// C: 		switch x := $3.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList2 = []ast.Node{x}
// C: 			with2 = x.With
// C: 		case *ast.SetOprStmt:
// C: 			setOprList2 = x.SelectList.Selects
// C: 			with2 = x.With
// C: 			limit2 = x.Limit
// C: 			orderBy2 = x.OrderBy
// C: 		}
// C: 		nextSetOprList := &ast.SetOprSelectList{Selects: setOprList2, With: with2, Limit: limit2, OrderBy: orderBy2}
// C: 		nextSetOprList.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		setOprList := append(setOprList1, nextSetOprList)
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.Limit = $4.(*ast.Limit)
// C: 		$$ = setOpr

let v_nodes_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_selects = match v_nodes_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(3) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(3) - 1].first,
        }
    }
};
let mut v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
v_inner.after_set_operator = Some(v_tp);
v_selects.push(ast::SetOprItem::SelectList(Box::new(v_inner)));
let v_lim_item: ast::Item = (::std::mem::take(&mut yyframe[(4) - 1])).item;
let v_limit = match v_lim_item {
    ast::Item::Limit(lim) => Some(lim),
    _ => {
        yyerror(&yyflocs[(4) - 1], "unsupported: LIMIT clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: v_selects,
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: None,
    limit: v_limit,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SetOprClauseList SetOpr SubSelect OrderBy SelectStmtLimit
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-3])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		var setOprList2 []ast.Node
// C: 		var with2 *ast.WithClause
// C: 		var limit2 *ast.Limit
// C: 		var orderBy2 *ast.OrderByClause
// C: 		switch x := $3.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList2 = []ast.Node{x}
// C: 			with2 = x.With
// C: 		case *ast.SetOprStmt:
// C: 			setOprList2 = x.SelectList.Selects
// C: 			with2 = x.With
// C: 			limit2 = x.Limit
// C: 			orderBy2 = x.OrderBy
// C: 		}
// C: 		nextSetOprList := &ast.SetOprSelectList{Selects: setOprList2, With: with2, Limit: limit2, OrderBy: orderBy2}
// C: 		nextSetOprList.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		setOprList := append(setOprList1, nextSetOprList)
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.OrderBy = $4.(*ast.OrderByClause)
// C: 		setOpr.Limit = $5.(*ast.Limit)
// C: 		$$ = setOpr

let v_nodes_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_selects = match v_nodes_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(3) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(3) - 1].first,
        }
    }
};
let mut v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
v_inner.after_set_operator = Some(v_tp);
v_selects.push(ast::SetOprItem::SelectList(Box::new(v_inner)));
let v_ob_item: ast::Item = (::std::mem::take(&mut yyframe[(4) - 1])).item;
let v_order_by = match v_ob_item {
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&yyflocs[(4) - 1], "unsupported: ORDER BY clause");
        YYERROR();
        None
    }
};
let v_lim_item: ast::Item = (::std::mem::take(&mut yyframe[(5) - 1])).item;
let v_limit = match v_lim_item {
    ast::Item::Limit(lim) => Some(lim),
    _ => {
        yyerror(&yyflocs[(5) - 1], "unsupported: LIMIT clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: v_selects,
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: v_order_by,
    limit: v_limit,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SubSelect OrderBy
	{

// C: 		var setOprList []ast.Node
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: []ast.Node{x}, With: x.With}}
// C: 		case *ast.SetOprStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: x.SelectList.Selects, With: x.With, Limit: x.Limit, OrderBy: x.OrderBy}}
// C: 		}
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.OrderBy = $2.(*ast.OrderByClause)
// C: 		$$ = setOpr

let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(1) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(1) - 1].first,
        }
    }
};
let v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
let v_ob_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_order_by = match v_ob_item {
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: ORDER BY clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: vec![ast::SetOprItem::SelectList(Box::new(v_inner))],
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: v_order_by,
    limit: None,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SubSelect SelectStmtLimit
	{

// C: 		var setOprList []ast.Node
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: []ast.Node{x}, With: x.With}}
// C: 		case *ast.SetOprStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: x.SelectList.Selects, With: x.With, Limit: x.Limit, OrderBy: x.OrderBy}}
// C: 		}
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.Limit = $2.(*ast.Limit)
// C: 		$$ = setOpr

let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(1) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(1) - 1].first,
        }
    }
};
let v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
let v_lim_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_limit = match v_lim_item {
    ast::Item::Limit(lim) => Some(lim),
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: LIMIT clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: vec![ast::SetOprItem::SelectList(Box::new(v_inner))],
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: None,
    limit: v_limit,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}
|	SubSelect OrderBy SelectStmtLimit
	{

// C: 		var setOprList []ast.Node
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: []ast.Node{x}, With: x.With}}
// C: 		case *ast.SetOprStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: x.SelectList.Selects, With: x.With, Limit: x.Limit, OrderBy: x.OrderBy}}
// C: 		}
// C: 		setOpr := &ast.SetOprStmt{SelectList: &ast.SetOprSelectList{Selects: setOprList}}
// C: 		setOpr.OrderBy = $2.(*ast.OrderByClause)
// C: 		setOpr.Limit = $3.(*ast.Limit)
// C: 		$$ = setOpr

let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(1) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(1) - 1].first,
        }
    }
};
let v_inner = match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => l,
    None => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select clause");
        YYERROR();
        ast::SetOprSelectList::default()
    }
};
let v_ob_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_order_by = match v_ob_item {
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: ORDER BY clause");
        YYERROR();
        None
    }
};
let v_lim_item: ast::Item = (::std::mem::take(&mut yyframe[(3) - 1])).item;
let v_limit = match v_lim_item {
    ast::Item::Limit(lim) => Some(lim),
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: LIMIT clause");
        YYERROR();
        None
    }
};
let v_offset = yyflocs[(1) - 1].first;
(yyval).statement = ast::Statement::SetOpr(Box::new(ast::SetOprStmt {
    select_list: ast::SetOprSelectList {
        selects: vec![ast::SetOprItem::SelectList(Box::new(v_inner))],
        after_set_operator: None,
        limit: None,
        order_by: None,
        offset: v_offset,
    },
    order_by: v_order_by,
    limit: v_limit,
    is_in_braces: false,
    with: None,
    offset: v_offset,
}));
}

SetOprClauseList:
	SetOprClause
|	SetOprClauseList SetOpr SetOprClause
	{

// C: 		setOprList1 := $1.([]ast.Node)
// C: 		setOprList2 := $3.([]ast.Node)
// C: 		if sel, isSelect := setOprList1[len(setOprList1)-1].(*ast.SelectStmt); isSelect && !sel.IsInBraces {
// C: 			endOffset := parser.endOffset(&yyS[yypt-1])
// C: 			parser.setLastSelectFieldText(sel, endOffset)
// C: 		}
// C: 		switch x := setOprList2[0].(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		case *ast.SetOprSelectList:
// C: 			x.AfterSetOperator = $2.(*ast.SetOprType)
// C: 		}
// C: 		$$ = append(setOprList1, setOprList2...)

let v_list1_item: ast::Item = (::std::mem::take(&mut yyframe[(1) - 1])).item;
let mut v_list1 = match v_list1_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select clause list");
        YYERROR();
        Vec::new()
    }
};
let v_tp_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_tp = match v_tp_item {
    ast::Item::SetOprType(t) => t,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operator");
        YYERROR();
        ast::SetOprType::Union
    }
};
let v_list2_item: ast::Item = (::std::mem::take(&mut yyframe[(3) - 1])).item;
let mut v_list2 = match v_list2_item {
    ast::Item::SetOprNodes(v) => v,
    _ => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause");
        YYERROR();
        Vec::new()
    }
};
match v_list2.first_mut() {
    Some(v_first) => v_first.set_after_set_operator(v_tp),
    None => {
        yyerror(&yyflocs[(3) - 1], "unsupported: set operation select clause list");
        YYERROR();
    }
}
v_list1.extend(v_list2);
$$ = ast::Item::SetOprNodes(v_list1);
}

SetOprClause:
	SelectStmt
	{

// C: 		$$ = []ast.Node{$1.(*ast.SelectStmt)}

let v_stmt: ast::Statement = (::std::mem::take(&mut yyframe[(1) - 1])).statement;
match v_stmt {
    ast::Statement::Select(s) => {
        // 片 37 MySQL 对齐：集合运算的非尾操作数不得携带 ORDER BY/LIMIT
        // （MySQL 26.10：`SELECT 1 ORDER BY 1 UNION SELECT 2` 1064；括号
        // 形式 `(SELECT 1 ORDER BY 1) UNION SELECT 2` 合法，走 SubSelect 臂；
        // 只有尾操作数的 ORDER BY/LIMIT 合法且由 SetOprStmt 上提）。
        if s.order_by.is_some() || s.limit.is_some() {
            yyerror(&yyflocs[(1) - 1], "syntax error: ORDER BY/LIMIT is not allowed in non-final set operation operand");
            YYERROR();
        }
        // 片 41：MySQL 26.10 拒绝非尾集合运算操作数的尾部 INTO
        // （`SELECT ... FROM t INTO OUTFILE ... UNION ...` 1064；mid-INTO
        //  `SELECT ... INTO ... FROM t UNION ...` 语法合法）。
        if s.select_into_trailing {
            yyerror(&yyflocs[(1) - 1], "syntax error: INTO clause is not allowed in non-final set operation operand");
            YYERROR();
        }
        $$ = ast::Item::SetOprNodes(vec![ast::SetOprItem::Select(s)]);
    }
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: select statement");
        YYERROR();
    }
}
}
|	SubSelect
	{

// C: 		var setOprList []ast.Node
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: []ast.Node{x}}}
// C: 		case *ast.SetOprStmt:
// C: 			setOprList = []ast.Node{&ast.SetOprSelectList{Selects: x.SelectList.Selects, With: x.With, Limit: x.Limit, OrderBy: x.OrderBy}}
// C: 		}
// C: 		$$ = setOprList

let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(1) - 1])).expr;
let v_sub = match v_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: yyflocs[(1) - 1].first,
        }
    }
};
match ast::SetOprSelectList::from_subquery(v_sub) {
    Some(l) => {
        $$ = ast::Item::SetOprNodes(vec![ast::SetOprItem::SelectList(Box::new(l))]);
    }
    None => {
        yyerror(&yyflocs[(1) - 1], "unsupported: set operation select clause");
        YYERROR();
    }
}
}

SetOpr:
	"UNION" SetOprOpt
	{

// C: 		var tp ast.SetOprType
// C: 		tp = ast.Union
// C: 		if $2 == false {
// C: 			tp = ast.UnionAll
// C: 		}
// C: 		$$ = &tp

let v_opt_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_distinct = match v_opt_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operation option");
        YYERROR();
        true
    }
};
let v_tp = if v_distinct { ast::SetOprType::Union } else { ast::SetOprType::UnionAll };
$$ = ast::Item::SetOprType(v_tp);
}
|	"EXCEPT" SetOprOpt
	{

// C: 		var tp ast.SetOprType
// C: 		tp = ast.Except
// C: 		if $2 == false {
// C: 			tp = ast.ExceptAll
// C: 		}
// C: 		$$ = &tp

let v_opt_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_distinct = match v_opt_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operation option");
        YYERROR();
        true
    }
};
let v_tp = if v_distinct { ast::SetOprType::Except } else { ast::SetOprType::ExceptAll };
$$ = ast::Item::SetOprType(v_tp);
}
|	"INTERSECT" SetOprOpt
	{

// C: 		var tp ast.SetOprType
// C: 		tp = ast.Intersect
// C: 		if $2 == false {
// C: 			tp = ast.IntersectAll
// C: 		}
// C: 		$$ = &tp

let v_opt_item: ast::Item = (::std::mem::take(&mut yyframe[(2) - 1])).item;
let v_distinct = match v_opt_item {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&yyflocs[(2) - 1], "unsupported: set operation option");
        YYERROR();
        true
    }
};
let v_tp = if v_distinct { ast::SetOprType::Intersect } else { ast::SetOprType::IntersectAll };
$$ = ast::Item::SetOprType(v_tp);
}

SetOprOpt:
	DefaultTrueDistinctOpt

/********************Set Statement*******************************/
SetStmt:
	"SET" VariableAssignmentList
	{

// C: 		$$ = &ast.SetStmt{Variables: $2.([]*ast.VariableAssignment)}

// DDL 剩余片：`SET @a = 1` / `SET @@x = 1` / `SET [GLOBAL|SESSION] x = 1`
// 的 `VariableAssignmentList` 子集直译（TiDB `ast.SetStmt`）。其余 `SET`
// 形态（PASSWORD/TRANSACTION/CONFIG…）在各自臂显式拒绝。
let v_set_list = match yyframe[(2) - 1].take_variable_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@2, "unsupported: variable assignment list");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Statement::Set(Box::new(ast::SetStmt {
    variables: v_set_list,
    offset: @1.first,
}));
}
|	"SET" "PASSWORD" EqOrAssignmentEq PasswordOpt
	{

// C: 		$$ = &ast.SetPwdStmt{Password: $4}

// DDL 剩余片：`SET PASSWORD` 未译——显式拒绝。
yyerror(&@1, "unsupported: SET PASSWORD");
YYERROR();
}
|	"SET" "PASSWORD" "FOR" Username EqOrAssignmentEq PasswordOpt
	{

// C: 		$$ = &ast.SetPwdStmt{User: $4.(*auth.UserIdentity), Password: $6}

// DDL 剩余片：`SET PASSWORD FOR` 未译——显式拒绝。
yyerror(&@1, "unsupported: SET PASSWORD FOR");
YYERROR();
}
|	"SET" "GLOBAL" "TRANSACTION" TransactionChars
	{

// C: 		vars := $4.([]*ast.VariableAssignment)
// C: 		for _, v := range vars {
// C: 			v.IsGlobal = true
// C: 		}
// C: 		$$ = &ast.SetStmt{Variables: vars}

// 片 41：`SET GLOBAL TRANSACTION ...` 直译（`IsGlobal` 置位）。
let mut v_setg_vars = match yyframe[(4) - 1].take_variable_assignments() {
    Some(v) => v,
    None => {
        yyerror(&@4, "unsupported: transaction characteristics");
        YYERROR();
        Vec::new()
    }
};
for v_item in v_setg_vars.iter_mut() {
    v_item.is_global = true;
}
$$ = ast::Statement::Set(Box::new(ast::SetStmt {
    variables: v_setg_vars,
    offset: @1.first,
}));
}
|	"SET" "SESSION" "TRANSACTION" TransactionChars
	{

// C: 		$$ = &ast.SetStmt{Variables: $4.([]*ast.VariableAssignment)}

// 片 41：`SET SESSION TRANSACTION ...` 直译。
let v_sets_vars = match yyframe[(4) - 1].take_variable_assignments() {
    Some(v) => v,
    None => {
        yyerror(&@4, "unsupported: transaction characteristics");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Statement::Set(Box::new(ast::SetStmt {
    variables: v_sets_vars,
    offset: @1.first,
}));
}
|	"SET" "TRANSACTION" TransactionChars
	{

// C: 		assigns := $3.([]*ast.VariableAssignment)
// C: 		for i := 0; i < len(assigns); i++ {
// C: 			if assigns[i].Name == "tx_isolation" {
// C: 				// A special session variable that make setting tx_isolation take effect one time.
// C: 				assigns[i].Name = "tx_isolation_one_shot"
// C: 			}
// C: 		}
// C: 		$$ = &ast.SetStmt{Variables: assigns}

// 片 41：`SET TRANSACTION ...` 直译（tx_isolation 改名为
// tx_isolation_one_shot，镜像上游动作）。
let mut v_sett_vars = match yyframe[(3) - 1].take_variable_assignments() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: transaction characteristics");
        YYERROR();
        Vec::new()
    }
};
for v_item in v_sett_vars.iter_mut() {
    if v_item.name == "tx_isolation" {
        v_item.name = "tx_isolation_one_shot".to_string();
    }
}
$$ = ast::Statement::Set(Box::new(ast::SetStmt {
    variables: v_sett_vars,
    offset: @1.first,
}));
}
|	"SET" "CONFIG" Identifier ConfigItemName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.SetConfigStmt{Type: strings.ToLower($3), Name: $4, Value: $6}

// DDL 剩余片：`SET CONFIG`（TiDB 专有）未译——显式拒绝（词法器另有
// `SET CONFIG` 双词前缀防线）。
yyerror(&@1, "unsupported: SET CONFIG");
YYERROR();
}
|	"SET" "CONFIG" stringLit ConfigItemName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.SetConfigStmt{Instance: $3, Name: $4, Value: $6}

// DDL 剩余片：`SET CONFIG <instance>`（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: SET CONFIG instance");
YYERROR();
}
|	"SET" "SESSION_STATES" stringLit
	{

// C: 		$$ = &ast.SetSessionStatesStmt{SessionStates: $3}

// DDL 剩余片：`SET SESSION_STATES`（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: SET SESSION_STATES");
YYERROR();
}
|	"SET" "RESOURCE" "GROUP" ResourceGroupName
	{

// C: 		$$ = &ast.SetResourceGroupStmt{Name: model.NewCIStr($4)}

// DDL 剩余片：`SET RESOURCE GROUP` 未译——显式拒绝。
yyerror(&@1, "unsupported: SET RESOURCE GROUP");
YYERROR();
}

SetRoleStmt:
	"SET" "ROLE" SetRoleOpt
	{

// C: 		$$ = $3.(*ast.SetRoleStmt)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SetDefaultRoleStmt:
	"SET" "DEFAULT" "ROLE" SetDefaultRoleOpt "TO" UsernameList
	{

// C: 		tmp := $4.(*ast.SetRoleStmt)
// C: 		$$ = &ast.SetDefaultRoleStmt{
// C: 			SetRoleOpt: tmp.SetRoleOpt,
// C: 			RoleList:   tmp.RoleList,
// C: 			UserList:   $6.([]*auth.UserIdentity),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SetDefaultRoleOpt:
	"NONE"
	{

// C: 		$$ = &ast.SetRoleStmt{SetRoleOpt: ast.SetRoleNone, RoleList: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALL"
	{

// C: 		$$ = &ast.SetRoleStmt{SetRoleOpt: ast.SetRoleAll, RoleList: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	RolenameList
	{

// C: 		$$ = &ast.SetRoleStmt{SetRoleOpt: ast.SetRoleRegular, RoleList: $1.([]*auth.RoleIdentity)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SetRoleOpt:
	"ALL" "EXCEPT" RolenameList
	{

// C: 		$$ = &ast.SetRoleStmt{SetRoleOpt: ast.SetRoleAllExcept, RoleList: $3.([]*auth.RoleIdentity)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SetDefaultRoleOpt
|	"DEFAULT"
	{

// C: 		$$ = &ast.SetRoleStmt{SetRoleOpt: ast.SetRoleDefault, RoleList: nil}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TransactionChars:
	TransactionChar
	{

// C: 		if $1 != nil {
// C: 			$$ = $1
// C: 		} else {
// C: 			$$ = []*ast.VariableAssignment{}
// C: 		}

$$ = $1;
}
|	TransactionChars ',' TransactionChar
	{

// C: 		if $3 != nil {
// C: 			varAssigns := $3.([]*ast.VariableAssignment)
// C: 			$$ = append($1.([]*ast.VariableAssignment), varAssigns...)
// C: 		} else {
// C: 			$$ = $1
// C: 		}

let mut v_tcs_list = match yyframe[(1) - 1].take_variable_assignments() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: transaction characteristics");
        YYERROR();
        Vec::new()
    }
};
if let Some(v_more) = yyframe[(3) - 1].take_variable_assignments() {
    v_tcs_list.extend(v_more);
}
$$ = ast::Item::VariableAssignments(v_tcs_list);
}

TransactionChar:
	"ISOLATION" "LEVEL" IsolationLevel
	{

// C: 		varAssigns := []*ast.VariableAssignment{}
// C: 		expr := ast.NewValueExpr($3, parser.charset, parser.collation)
// C: 		varAssigns = append(varAssigns, &ast.VariableAssignment{Name: "tx_isolation", Value: expr, IsSystem: true})
// C: 		$$ = varAssigns

let v_tc_iso: String = $3;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "tx_isolation".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_tc_iso),
        offset: @3.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: true,
    offset: @1.first,
}]);
}
|	"READ" "WRITE"
	{

// C: 		varAssigns := []*ast.VariableAssignment{}
// C: 		expr := ast.NewValueExpr("0", parser.charset, parser.collation)
// C: 		varAssigns = append(varAssigns, &ast.VariableAssignment{Name: "tx_read_only", Value: expr, IsSystem: true})
// C: 		$$ = varAssigns

$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "tx_read_only".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str("0".to_string()),
        offset: @1.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: true,
    offset: @1.first,
}]);
}
|	"READ" "ONLY"
	{

// C: 		varAssigns := []*ast.VariableAssignment{}
// C: 		expr := ast.NewValueExpr("1", parser.charset, parser.collation)
// C: 		varAssigns = append(varAssigns, &ast.VariableAssignment{Name: "tx_read_only", Value: expr, IsSystem: true})
// C: 		$$ = varAssigns

$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "tx_read_only".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str("1".to_string()),
        offset: @1.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: true,
    offset: @1.first,
}]);
}
|	"READ" "ONLY" AsOfClause
	{

// C: 		varAssigns := []*ast.VariableAssignment{}
// C: 		asof := $3.(*ast.AsOfClause)
// C: 		if asof != nil {
// C: 			varAssigns = append(varAssigns, &ast.VariableAssignment{Name: "tx_read_ts", Value: asof.TsExpr, IsSystem: true})
// C: 		}
// C: 		$$ = varAssigns

// 片 41：`READ ONLY AS OF ...`（TiDB 专有 AS OF 已显式拒绝；保持拒绝）。
yyerror(&@1, "unsupported: SET TRANSACTION READ ONLY AS OF");
YYERROR();
}

IsolationLevel:
	"REPEATABLE" "READ"
	{

// C: 		$$ = ast.RepeatableRead

$$ = "REPEATABLE-READ".to_string();
}
|	"READ" "COMMITTED"
	{

// C: 		$$ = ast.ReadCommitted

$$ = "READ-COMMITTED".to_string();
}
|	"READ" "UNCOMMITTED"
	{

// C: 		$$ = ast.ReadUncommitted

$$ = "READ-UNCOMMITTED".to_string();
}
|	"SERIALIZABLE"
	{

// C: 		$$ = ast.Serializable

$$ = "SERIALIZABLE".to_string();
}

SetExpr:
	"ON"
	{

// C: 		$$ = ast.NewValueExpr("ON", parser.charset, parser.collation)

// DDL 剩余片：`SET … = ON` 的字面值直译（`ValueExpr{Str("ON")}`；canonical
// 输出字符串字面量拼写 `'ON'`，再解析同值）。
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Str("ON".to_string()),
    offset: @1.first,
});
}
|	"BINARY"
	{

// C: 		$$ = ast.NewValueExpr("BINARY", parser.charset, parser.collation)

// DDL 剩余片：`SET … = BINARY` 的字面值直译（`ValueExpr{Str("BINARY")}`）。
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Str("BINARY".to_string()),
    offset: @1.first,
});
}
|	ExprOrDefault

EqOrAssignmentEq:
	eq
|	assignmentEq

VariableName:
	Identifier
|	Identifier '.' Identifier
	{

// C: 		$$ = $1 + "." + $3

// DDL 剩余片：点分变量名（`SET GLOBAL a.b = 1`）直译（字符串拼接；
// VariableName 是 <ident>，`$$ = $1` 单臂由骨架默认克隆携带）。
let v_vn_l: String = $1;
let v_vn_r: String = $3;
(yyval).ident = format!("{v_vn_l}.{v_vn_r}");
}

ConfigItemName:
	Identifier
|	Identifier '.' ConfigItemName
	{

// C: 		$$ = $1 + "." + $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	Identifier '-' ConfigItemName
	{

// C: 		$$ = $1 + "-" + $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

VariableAssignment:
	VariableName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.VariableAssignment{Name: $1, Value: $3, IsSystem: true}

// DDL 剩余片：`SET name = expr` 直译（`IsSystem: true`，无显式作用域——
// canonical 输出裸 `name = expr`，可再解析同构）。
let v_va_name: String = $1;
let v_va_value: ast::Expr = $3;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_name,
    value: v_va_value,
    is_global: false,
    is_system: true,
    extend_value: None,
    offset: @1.first,
}]);
}
|	"GLOBAL" VariableName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.VariableAssignment{Name: $2, Value: $4, IsGlobal: true, IsSystem: true}

// DDL 剩余片：`SET GLOBAL name = expr` 直译。
let v_va_gname: String = $2;
let v_va_gvalue: ast::Expr = $4;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_gname,
    value: v_va_gvalue,
    is_global: true,
    is_system: true,
    extend_value: None,
    offset: @1.first,
}]);
}
|	"SESSION" VariableName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.VariableAssignment{Name: $2, Value: $4, IsSystem: true}

// DDL 剩余片：`SET SESSION name = expr` 直译（作用域不进 AST，canonical
// 输出裸 `name = expr`，与上游节点同构）。
let v_va_sname: String = $2;
let v_va_svalue: ast::Expr = $4;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_sname,
    value: v_va_svalue,
    is_global: false,
    is_system: true,
    extend_value: None,
    offset: @1.first,
}]);
}
|	"LOCAL" VariableName EqOrAssignmentEq SetExpr
	{

// C: 		$$ = &ast.VariableAssignment{Name: $2, Value: $4, IsSystem: true}

// DDL 剩余片：`SET LOCAL name = expr` 直译（同 SESSION：作用域不进 AST）。
let v_va_lname: String = $2;
let v_va_lvalue: ast::Expr = $4;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_lname,
    value: v_va_lvalue,
    is_global: false,
    is_system: true,
    extend_value: None,
    offset: @1.first,
}]);
}
|	doubleAtIdentifier EqOrAssignmentEq SetExpr
	{

// C: 		v := strings.ToLower($1)
// C: 		var isGlobal bool
// C: 		if strings.HasPrefix(v, "@@global.") {
// C: 			isGlobal = true
// C: 			v = strings.TrimPrefix(v, "@@global.")
// C: 		} else if strings.HasPrefix(v, "@@session.") {
// C: 			v = strings.TrimPrefix(v, "@@session.")
// C: 		} else if strings.HasPrefix(v, "@@local.") {
// C: 			v = strings.TrimPrefix(v, "@@local.")
// C: 		} else if strings.HasPrefix(v, "@@") {
// C: 			v = strings.TrimPrefix(v, "@@")
// C: 		}
// C: 		$$ = &ast.VariableAssignment{Name: v, Value: $3, IsGlobal: isGlobal, IsSystem: true}

// DDL 剩余片：`SET @@[global.|session.|local.]name = expr` 直译（名字
// Lower + 前缀剥离，与上游一致；canonical 归一为 `GLOBAL name = expr` /
// 裸 `name = expr`）。
let v_va_sys_raw: String = $1;
let mut v_va_sys = v_va_sys_raw.to_lowercase();
let mut v_va_is_global = false;
if let Some(v_rest) = v_va_sys.strip_prefix("@@global.") {
    v_va_is_global = true;
    v_va_sys = v_rest.to_string();
} else if let Some(v_rest) = v_va_sys.strip_prefix("@@session.") {
    v_va_sys = v_rest.to_string();
} else if let Some(v_rest) = v_va_sys.strip_prefix("@@local.") {
    v_va_sys = v_rest.to_string();
} else if let Some(v_rest) = v_va_sys.strip_prefix("@@") {
    v_va_sys = v_rest.to_string();
}
let v_va_sys_value: ast::Expr = $3;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_sys,
    value: v_va_sys_value,
    is_global: v_va_is_global,
    is_system: true,
    extend_value: None,
    offset: @1.first,
}]);
}
|	singleAtIdentifier EqOrAssignmentEq Expression
	{

// C: 		v := $1
// C: 		v = strings.TrimPrefix(v, "@")
// C: 		$$ = &ast.VariableAssignment{Name: v, Value: $3}

// DDL 剩余片：`SET @name = expr` 直译（用户变量，`IsSystem: false`，
// canonical 输出 `@name = expr`）。
let v_va_usr_raw: String = $1;
let v_va_usr_name = v_va_usr_raw
    .strip_prefix('@')
    .unwrap_or(&v_va_usr_raw)
    .to_string();
let v_va_usr_value: ast::Expr = $3;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: v_va_usr_name,
    value: v_va_usr_value,
    is_global: false,
    is_system: false,
    extend_value: None,
    offset: @1.first,
}]);
}
|	"NAMES" CharsetName
	{

// C: 		$$ = &ast.VariableAssignment{
// C: 			Name:  ast.SetNames,
// C: 			Value: ast.NewValueExpr($2, "", ""),
// C: 		}

// 第十九片：`SET NAMES <charset>` 直译（`VariableAssignment{Name:
// ast.SetNames("SetNAMES"), Value: NewValueExpr(…)}` 镜像；`IsSystem` 保持
// false，与上游动作同形）。charset 名不做注册表校验（接受性偏差）。
let v_sn_cs: String = $2;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "SetNAMES".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_sn_cs),
        offset: @2.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: false,
    offset: @1.first,
}]);
}
|	"NAMES" CharsetName "COLLATE" "DEFAULT"
	{

// C: 		$$ = &ast.VariableAssignment{
// C: 			Name:  ast.SetNames,
// C: 			Value: ast.NewValueExpr($2, "", ""),
// C: 		}

// 第十九片：`SET NAMES <charset> COLLATE DEFAULT`（上游丢弃 COLLATE
// DEFAULT，只留 charset）直译为同 `SET NAMES <charset>` 节点（canonical
// 输出 `SET NAMES '<charset>'`）。
let v_sncd_cs: String = $2;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "SetNAMES".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_sncd_cs),
        offset: @2.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: false,
    offset: @1.first,
}]);
}
|	"NAMES" CharsetName "COLLATE" StringName
	{

// C: 		$$ = &ast.VariableAssignment{
// C: 			Name:        ast.SetNames,
// C: 			Value:       ast.NewValueExpr($2, "", ""),
// C: 			ExtendValue: ast.NewValueExpr($4, "", ""),
// C: 		}

// 第十九片：`SET NAMES <charset> COLLATE <collation>` 直译
// （`ExtendValue` 镜像为本片 `VariableAssignment.extend_value`）。
let v_sncc_cs: String = $2;
let v_sncc_co: String = $4;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "SetNAMES".to_string(),
    value: ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_sncc_cs),
        offset: @2.first,
    }),
    extend_value: Some(ast::Expr::ValueExpr(ast::ValueExpr {
        value: ast::Value::Str(v_sncc_co),
        offset: @4.first,
    })),
    is_global: false,
    is_system: false,
    offset: @1.first,
}]);
}
|	"NAMES" "DEFAULT"
	{

// C: 		v := &ast.DefaultExpr{}
// C: 		$$ = &ast.VariableAssignment{Name: ast.SetNames, Value: v}

// 第十九片：`SET NAMES DEFAULT` 直译（`Value: DefaultExpr{}` 镜像）。
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "SetNAMES".to_string(),
    value: ast::Expr::DefaultExpr(ast::DefaultExpr {
        name: None,
        offset: @2.first,
    }),
    extend_value: None,
    is_global: false,
    is_system: false,
    offset: @1.first,
}]);
}
|	CharsetKw CharsetNameOrDefault
	{

// C: 		$$ = &ast.VariableAssignment{Name: ast.SetCharset, Value: $2}

// 第十九片：`SET CHARACTER SET <charset>|DEFAULT`（`SET CHARSET` 短拼写）
// 直译（`VariableAssignment{Name: ast.SetCharset("SetCharset")}` 镜像）。
let v_scs_v: ast::Expr = $2;
$$ = ast::Item::VariableAssignments(vec![ast::VariableAssignment {
    name: "SetCharset".to_string(),
    value: v_scs_v,
    extend_value: None,
    is_global: false,
    is_system: false,
    offset: @1.first,
}]);
}

CharsetNameOrDefault:
	CharsetName
	{

// C: 		$$ = ast.NewValueExpr($1, "", "")

// 第十九片：charset 名（`ast.NewValueExpr` 镜像，`<expr>` 标签）。
let v_csn: String = $1;
$$ = ast::Expr::ValueExpr(ast::ValueExpr {
    value: ast::Value::Str(v_csn),
    offset: @1.first,
});
}
|	"DEFAULT"
	{

// C: 		$$ = &ast.DefaultExpr{}

// 第十九片：`DEFAULT`（`&ast.DefaultExpr{}` 镜像，`<expr>` 标签）。
$$ = ast::Expr::DefaultExpr(ast::DefaultExpr {
    name: None,
    offset: @1.first,
});
}

CharsetName:
	StringName
	{

// C: 		// Validate input charset name to keep the same behavior as parser of MySQL.
// C: 		cs, err := charset.GetCharsetInfo($1)
// C: 		if err != nil {
// C: 			yylex.AppendError(ErrUnknownCharacterSet.GenWithStackByArgs($1))
// C: 			return 1
// C: 		}
// C: 		// Use charset name returned from charset.GetCharsetInfo(),
// C: 		// to keep lower case of input for generated column restore.
// C: 		$$ = cs.Name

// 第十九片：charset 名直传（上游经 `charset.GetCharsetInfo` 校验并取规范名；
// 本片无 charset 注册表，接受任意名并保留原拼写——接受性偏差，见 docs）。
let v_cn: String = $1;
$$ = v_cn;
}
|	binaryType
	{

// C: 		$$ = charset.CharsetBin

// 第十九片：`binary`（`charset.CharsetBin = "binary"` 镜像，`<ident>` 标签）。
$$ = "binary".to_string();
}

CollationName:
	StringName
	{

// C: 		info, err := charset.GetCollationByName($1)
// C: 		if err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = info.Name

// 第十九片：collation 名直传（上游经 `charset.GetCollationByName` 校验并取
// 规范名；本片无注册表，接受任意名——接受性偏差，见 docs）。
let v_cln: String = $1;
$$ = v_cln;
}
|	binaryType
	{

// C: 		$$ = charset.CollationBin

// 第十九片：`binary`（`charset.CollationBin = "binary"` 镜像，`<ident>` 标签）。
$$ = "binary".to_string();
}

VariableAssignmentList:
	VariableAssignment
	{

// C: 		$$ = []*ast.VariableAssignment{$1.(*ast.VariableAssignment)}

// DDL 剩余片：单赋值项直传（各 VariableAssignment 臂已直译为
// `Item::VariableAssignments`）。
let v_val = match yyframe[(1) - 1].take_variable_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: variable assignment");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::VariableAssignments(v_val);
}
|	VariableAssignmentList ',' VariableAssignment
	{

// C: 		$$ = append($1.([]*ast.VariableAssignment), $3.([]*ast.VariableAssignment))

// DDL 剩余片：追加赋值项。
let mut v_val_list = match yyframe[(1) - 1].take_variable_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: variable assignment list");
        YYERROR();
        Vec::new()
    }
};
let v_val_next = match yyframe[(3) - 1].take_variable_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@3, "unsupported: variable assignment");
        YYERROR();
        Vec::new()
    }
};
v_val_list.extend(v_val_next);
$$ = ast::Item::VariableAssignments(v_val_list);
}

Variable:
	SystemVariable
|	UserVariable

SystemVariable:
	doubleAtIdentifier
	{

// C: 		v := strings.ToLower($1)
// C: 		var isGlobal bool
// C: 		explicitScope := true
// C: 		if strings.HasPrefix(v, "@@global.") {
// C: 			isGlobal = true
// C: 			v = strings.TrimPrefix(v, "@@global.")
// C: 		} else if strings.HasPrefix(v, "@@session.") {
// C: 			v = strings.TrimPrefix(v, "@@session.")
// C: 		} else if strings.HasPrefix(v, "@@local.") {
// C: 			v = strings.TrimPrefix(v, "@@local.")
// C: 		} else if strings.HasPrefix(v, "@@") {
// C: 			v, explicitScope = strings.TrimPrefix(v, "@@"), false
// C: 		}
// C: 		$$ = &ast.VariableExpr{Name: v, IsGlobal: isGlobal, IsSystem: true, ExplicitScope: explicitScope}

// DDL 剩余片：系统变量 `@@[global.|session.|local.]name` 直译。名字按
// 上游 `strings.ToLower` 归一小写（canonical 输出小写）；`@@local.` 与
// `@@session.` 同一节点（canonical 归一 `@@session.`）。
let v_sys_raw: String = $1;
let mut v_sys = v_sys_raw.to_lowercase();
let mut v_is_global = false;
let mut v_explicit_scope = true;
if let Some(v_rest) = v_sys.strip_prefix("@@global.") {
    v_is_global = true;
    v_sys = v_rest.to_string();
} else if let Some(v_rest) = v_sys.strip_prefix("@@session.") {
    v_sys = v_rest.to_string();
} else if let Some(v_rest) = v_sys.strip_prefix("@@local.") {
    v_sys = v_rest.to_string();
} else if let Some(v_rest) = v_sys.strip_prefix("@@") {
    v_explicit_scope = false;
    v_sys = v_rest.to_string();
}
$$ = ast::Expr::VariableExpr(ast::VariableExpr {
    name: v_sys,
    is_global: v_is_global,
    is_system: true,
    explicit_scope: v_explicit_scope,
    value: None,
    offset: @1.first,
});
}

UserVariable:
	singleAtIdentifier
	{

// C: 		v := $1
// C: 		v = strings.TrimPrefix(v, "@")
// C: 		$$ = &ast.VariableExpr{Name: v, IsGlobal: false, IsSystem: false}

// DDL 剩余片：用户变量 `@name` 直译（名字保留词法原文大小写，仅去 `@`；
// 与上游一致不做 Lower）。
let v_usr_raw: String = $1;
let v_usr_name = v_usr_raw
    .strip_prefix('@')
    .unwrap_or(&v_usr_raw)
    .to_string();
$$ = ast::Expr::VariableExpr(ast::VariableExpr {
    name: v_usr_name,
    is_global: false,
    is_system: false,
    explicit_scope: false,
    value: None,
    offset: @1.first,
});
}

Username:
	StringName
	{

// C: 		$$ = &auth.UserIdentity{Username: $1, Hostname: "%"}

let v_name: String = $1;
$$ = ast::Item::UserIdentity(ast::UserIdentity {
    username: v_name,
    hostname: "%".to_string(),
    current_user: false,
});
}
|	StringName '@' StringName
	{

// C: 		$$ = &auth.UserIdentity{Username: $1, Hostname: strings.ToLower($3)}

let v_name: String = $1;
let v_host: String = $3;
$$ = ast::Item::UserIdentity(ast::UserIdentity {
    username: v_name,
    hostname: v_host.to_ascii_lowercase(),
    current_user: false,
});
}
|	StringName singleAtIdentifier
	{

// C: 		$$ = &auth.UserIdentity{Username: $1, Hostname: strings.ToLower(strings.TrimPrefix($2, "@"))}

let v_name: String = $1;
let v_at: String = $2;
let v_host = v_at
    .strip_prefix('@')
    .unwrap_or(v_at.as_str())
    .to_ascii_lowercase();
$$ = ast::Item::UserIdentity(ast::UserIdentity {
    username: v_name,
    hostname: v_host,
    current_user: false,
});
}
|	"CURRENT_USER" OptionalBraces
	{

// C: 		$$ = &auth.UserIdentity{CurrentUser: true}

$$ = ast::Item::UserIdentity(ast::UserIdentity {
    username: String::new(),
    hostname: String::new(),
    current_user: true,
});
}

UsernameList:
	Username
	{

// C: 		$$ = []*auth.UserIdentity{$1.(*auth.UserIdentity)}

let v_user = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentity(u) => u,
    _ => { yyerror(&@1, "unsupported: username"); YYERROR(); ast::UserIdentity::default() }
};
(yyval).item = ast::Item::UserIdentities(vec![v_user]);
}
|	UsernameList ',' Username
	{

// C: 		$$ = append($1.([]*auth.UserIdentity), $3.(*auth.UserIdentity))

let mut v_users = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentities(u) => u,
    _ => { yyerror(&@1, "unsupported: username list"); YYERROR(); Vec::new() }
};
let v_user = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentity(u) => u,
    _ => { yyerror(&@3, "unsupported: username"); YYERROR(); ast::UserIdentity::default() }
};
v_users.push(v_user);
(yyval).item = ast::Item::UserIdentities(v_users);
}

PasswordOpt:
	stringLit
|	"PASSWORD" '(' AuthString ')'
	{

// C: 		$$ = $3

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AuthString:
	stringLit

RoleNameString:
	stringLit
|	identifier

RolenameComposed:
	StringName '@' StringName
	{

// C: 		$$ = &auth.RoleIdentity{Username: $1, Hostname: strings.ToLower($3)}

let v_name: String = $1;
let v_host: String = $3;
$$ = ast::Item::RoleIdentity(ast::RoleIdentity {
    username: v_name,
    hostname: v_host.to_ascii_lowercase(),
});
}
|	StringName singleAtIdentifier
	{

// C: 		$$ = &auth.RoleIdentity{Username: $1, Hostname: strings.ToLower(strings.TrimPrefix($2, "@"))}

let v_name: String = $1;
let v_at: String = $2;
let v_host = v_at
    .strip_prefix('@')
    .unwrap_or(v_at.as_str())
    .to_ascii_lowercase();
$$ = ast::Item::RoleIdentity(ast::RoleIdentity {
    username: v_name,
    hostname: v_host,
});
}

RolenameWithoutIdent:
	stringLit
	{

// C: 		$$ = &auth.RoleIdentity{Username: $1, Hostname: "%"}

let v_name: String = $1;
$$ = ast::Item::RoleIdentity(ast::RoleIdentity {
    username: v_name,
    hostname: "%".to_string(),
});
}
|	RolenameComposed
	{

// C: 		$$ = $1

let v_role: ast::Item = $1;
$$ = v_role;
}

Rolename:
	RoleNameString
	{

// C: 		$$ = &auth.RoleIdentity{Username: $1, Hostname: "%"}

let v_name: String = $1;
$$ = ast::Item::RoleIdentity(ast::RoleIdentity {
    username: v_name,
    hostname: "%".to_string(),
});
}
|	RolenameComposed
	{

// C: 		$$ = $1

let v_role: ast::Item = $1;
$$ = v_role;
}

RolenameList:
	Rolename
	{

// C: 		$$ = []*auth.RoleIdentity{$1.(*auth.RoleIdentity)}

let v_role = match yyframe[(1) - 1].take_role_identity() {
    Some(r) => r,
    None => {
        yyerror(&@1, "unsupported: rolename list");
        YYERROR();
        ast::RoleIdentity::default()
    }
};
$$ = ast::Item::RoleIdentities(vec![v_role]);
}
|	RolenameList ',' Rolename
	{

// C: 		$$ = append($1.([]*auth.RoleIdentity), $3.(*auth.RoleIdentity))

let mut v_roles = match yyframe[(1) - 1].take_role_identities() {
    Some(r) => r,
    None => {
        yyerror(&@1, "unsupported: rolename list");
        YYERROR();
        Vec::new()
    }
};
let v_role = match yyframe[(3) - 1].take_role_identity() {
    Some(r) => r,
    None => {
        yyerror(&@3, "unsupported: rolename");
        YYERROR();
        ast::RoleIdentity::default()
    }
};
v_roles.push(v_role);
$$ = ast::Item::RoleIdentities(v_roles);
}

/****************************Admin Statement*******************************/
AdminStmtLimitOpt:
	"LIMIT" LengthNum
	{

// C: 		$$ = &ast.LimitSimple{Offset: 0, Count: $2.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LIMIT" LengthNum ',' LengthNum
	{

// C: 		$$ = &ast.LimitSimple{Offset: $2.(uint64), Count: $4.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LIMIT" LengthNum "OFFSET" LengthNum
	{

// C: 		$$ = &ast.LimitSimple{Offset: $4.(uint64), Count: $2.(uint64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BDRRole:
	"PRIMARY"
	{

// C: 		$$ = ast.BDRRolePrimary

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SECONDARY"
	{

// C: 		$$ = ast.BDRRoleSecondary

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AdminStmt:
	"ADMIN" "SHOW" "DDL"
	{

// C: 		$$ = &ast.AdminStmt{Tp: ast.AdminShowDDL}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "DDL" "JOBS" WhereClauseOptional
	{

// C: 		stmt := &ast.AdminStmt{Tp: ast.AdminShowDDLJobs}
// C: 		if $5 != nil {
// C: 			stmt.Where = $5.(ast.ExprNode)
// C: 		}
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "DDL" "JOBS" Int64Num WhereClauseOptional
	{

// C: 		stmt := &ast.AdminStmt{
// C: 			Tp:        ast.AdminShowDDLJobs,
// C: 			JobNumber: $5.(int64),
// C: 		}
// C: 		if $6 != nil {
// C: 			stmt.Where = $6.(ast.ExprNode)
// C: 		}
// C: 		$$ = stmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" TableName "NEXT_ROW_ID"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminShowNextRowID,
// C: 			Tables: []*ast.TableName{$3.(*ast.TableName)},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CHECK" "TABLE" TableNameList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminCheckTable,
// C: 			Tables: $4.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CHECK" "INDEX" TableName Identifier
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminCheckIndex,
// C: 			Tables: []*ast.TableName{$4.(*ast.TableName)},
// C: 			Index:  string($5),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RECOVER" "INDEX" TableName Identifier
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminRecoverIndex,
// C: 			Tables: []*ast.TableName{$4.(*ast.TableName)},
// C: 			Index:  string($5),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CLEANUP" "INDEX" TableName Identifier
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminCleanupIndex,
// C: 			Tables: []*ast.TableName{$4.(*ast.TableName)},
// C: 			Index:  string($5),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CHECK" "INDEX" TableName Identifier HandleRangeList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:           ast.AdminCheckIndexRange,
// C: 			Tables:       []*ast.TableName{$4.(*ast.TableName)},
// C: 			Index:        string($5),
// C: 			HandleRanges: $6.([]ast.HandleRange),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CHECKSUM" "TABLE" TableNameList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminChecksumTable,
// C: 			Tables: $4.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CANCEL" "DDL" "JOBS" NumList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminCancelDDLJobs,
// C: 			JobIDs: $5.([]int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "PAUSE" "DDL" "JOBS" NumList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminPauseDDLJobs,
// C: 			JobIDs: $5.([]int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RESUME" "DDL" "JOBS" NumList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminResumeDDLJobs,
// C: 			JobIDs: $5.([]int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "DDL" "JOB" "QUERIES" NumList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:     ast.AdminShowDDLJobQueries,
// C: 			JobIDs: $6.([]int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "DDL" "JOB" "QUERIES" AdminStmtLimitOpt
	{

// C: 		ret := &ast.AdminStmt{
// C: 			Tp: ast.AdminShowDDLJobQueriesWithRange,
// C: 		}
// C: 		ret.LimitSimple.Count = $6.(*ast.LimitSimple).Count
// C: 		ret.LimitSimple.Offset = $6.(*ast.LimitSimple).Offset
// C: 		$$ = ret

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "SLOW" AdminShowSlow
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:       ast.AdminShowSlow,
// C: 			ShowSlow: $4.(*ast.ShowSlow),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RELOAD" "EXPR_PUSHDOWN_BLACKLIST"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminReloadExprPushdownBlacklist,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RELOAD" "OPT_RULE_BLACKLIST"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminReloadOptRuleBlacklist,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "PLUGINS" "ENABLE" PluginNameList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:      ast.AdminPluginEnable,
// C: 			Plugins: $4.([]string),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "PLUGINS" "DISABLE" PluginNameList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:      ast.AdminPluginDisable,
// C: 			Plugins: $4.([]string),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CLEANUP" "TABLE" "LOCK" TableNameList
	{

// C: 		$$ = &ast.CleanupTableLockStmt{
// C: 			Tables: $5.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "REPAIR" "TABLE" TableName CreateTableStmt
	{

// C: 		$$ = &ast.RepairTableStmt{
// C: 			Table:      $4.(*ast.TableName),
// C: 			CreateStmt: $5.(*ast.CreateTableStmt),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "FLUSH" "BINDINGS"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminFlushBindings,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "CAPTURE" "BINDINGS"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminCaptureBindings,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "EVOLVE" "BINDINGS"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminEvolveBindings,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RELOAD" "BINDINGS"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminReloadBindings,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RELOAD" "STATS_EXTENDED"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminReloadStatistics,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "RELOAD" "STATISTICS"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminReloadStatistics,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "FLUSH" StatementScope "PLAN_CACHE"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:             ast.AdminFlushPlanCache,
// C: 			StatementScope: $3.(ast.StatementScope),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SET" "BDR" "ROLE" BDRRole
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:      ast.AdminSetBDRRole,
// C: 			BDRRole: $5.(ast.BDRRole),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "SHOW" "BDR" "ROLE"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminShowBDRRole,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "UNSET" "BDR" "ROLE"
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp: ast.AdminUnsetBDRRole,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ADMIN" "ALTER" "DDL" "JOBS" Int64Num AlterJobOptionList
	{

// C: 		$$ = &ast.AdminStmt{
// C: 			Tp:              ast.AdminAlterDDLJob,
// C: 			JobNumber:       $5.(int64),
// C: 			AlterJobOptions: $6.([]*ast.AlterJobOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterJobOptionList:
	AlterJobOption
	{

// C: 		$$ = []*ast.AlterJobOption{$1.(*ast.AlterJobOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	AlterJobOptionList ',' AlterJobOption
	{

// C: 		$$ = append($1.([]*ast.AlterJobOption), $3.(*ast.AlterJobOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterJobOption:
	identifier "=" SignedLiteral
	{

// C: 		$$ = &ast.AlterJobOption{
// C: 			Name:  strings.ToLower($1),
// C: 			Value: $3.(ast.ExprNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AdminShowSlow:
	"RECENT" NUM
	{

// C: 		$$ = &ast.ShowSlow{
// C: 			Tp:    ast.ShowSlowRecent,
// C: 			Count: getUint64FromNUM($2),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TOP" NUM
	{

// C: 		$$ = &ast.ShowSlow{
// C: 			Tp:    ast.ShowSlowTop,
// C: 			Kind:  ast.ShowSlowKindDefault,
// C: 			Count: getUint64FromNUM($2),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TOP" "INTERNAL" NUM
	{

// C: 		$$ = &ast.ShowSlow{
// C: 			Tp:    ast.ShowSlowTop,
// C: 			Kind:  ast.ShowSlowKindInternal,
// C: 			Count: getUint64FromNUM($3),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"TOP" "ALL" NUM
	{

// C: 		$$ = &ast.ShowSlow{
// C: 			Tp:    ast.ShowSlowTop,
// C: 			Kind:  ast.ShowSlowKindAll,
// C: 			Count: getUint64FromNUM($3),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

HandleRangeList:
	HandleRange
	{

// C: 		$$ = []ast.HandleRange{$1.(ast.HandleRange)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	HandleRangeList ',' HandleRange
	{

// C: 		$$ = append($1.([]ast.HandleRange), $3.(ast.HandleRange))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

HandleRange:
	'(' Int64Num ',' Int64Num ')'
	{

// C: 		$$ = ast.HandleRange{Begin: $2.(int64), End: $4.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

NumList:
	Int64Num
	{

// C: 		$$ = []int64{$1.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	NumList ',' Int64Num
	{

// C: 		$$ = append($1.([]int64), $3.(int64))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/****************************Show Statement*******************************/
ShowStmt:
	"SHOW" ShowTargetFilterable ShowLikeOrWhereOpt
	{

// C: 		stmt := $2.(*ast.ShowStmt)
// C: 		if $3 != nil {
// C: 			if x, ok := $3.(*ast.PatternLikeOrIlikeExpr); ok && x.Expr == nil {
// C: 				stmt.Pattern = x
// C: 			} else {
// C: 				stmt.Where = $3.(ast.ExprNode)
// C: 			}
// C: 		}
// C: 		$$ = stmt

let mut v_show = match yyframe[(2) - 1].take_show_stmt() {
    Some(s) => s,
    None => {
        yyerror(&@2, "unsupported: SHOW statement target");
        YYERROR();
        ast::ShowStmt::default()
    }
};
v_show.offset = @1.first;
match yyframe[(3) - 1].take_expr() {
    None => {}
    Some(ast::Expr::PatternLikeOrIlikeExpr(v_pat))
        if matches!(v_pat.expr.as_ref(), ast::Expr::Empty) =>
    {
        v_show.pattern = Some(v_pat);
    }
    Some(v_where) => {
        v_show.where_clause = Some(v_where);
    }
}
// 片 39：MySQL 26.10 的 `SHOW … [LIKE|WHERE]` 过滤面按目标收窄（探针确认）：
// ENGINES/PLUGINS/WARNINGS/ERRORS 不接受过滤；INDEX 只接受 WHERE（LIKE 为
// 1064）；其余目标 LIKE/WHERE 均接受。
let v_show_like_ok = matches!(
    v_show.tp,
    ast::ShowStmtType::ShowDatabases
        | ast::ShowStmtType::ShowCharset
        | ast::ShowStmtType::ShowTables
        | ast::ShowStmtType::ShowOpenTables
        | ast::ShowStmtType::ShowTableStatus
        | ast::ShowStmtType::ShowColumns
        | ast::ShowStmtType::ShowTriggers
        | ast::ShowStmtType::ShowProcedureStatus
        | ast::ShowStmtType::ShowFunctionStatus
        | ast::ShowStmtType::ShowEvents
        | ast::ShowStmtType::ShowVariables
        | ast::ShowStmtType::ShowStatus
        | ast::ShowStmtType::ShowCollation
);
let v_show_where_ok = v_show_like_ok || matches!(v_show.tp, ast::ShowStmtType::ShowIndex);
if (v_show.pattern.is_some() && !v_show_like_ok)
    || (v_show.where_clause.is_some() && !v_show_where_ok)
{
    yyerror(&@3, "You have an error in your SQL syntax");
    YYERROR();
}
$$ = ast::Statement::Show(Box::new(v_show));
}
|	"SHOW" "CREATE" "TABLE" TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowCreateTable,
// C: 			Table: $4.(*ast.TableName),
// C: 		}

let v_tbl = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: SHOW CREATE TABLE");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowCreateTable,
    table: Some(v_tbl),
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "CREATE" "VIEW" TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowCreateView,
// C: 			Table: $4.(*ast.TableName),
// C: 		}

let v_tbl = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: SHOW CREATE VIEW");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowCreateView,
    table: Some(v_tbl),
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "CREATE" "DATABASE" IfNotExists DBName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:          ast.ShowCreateDatabase,
// C: 			IfNotExists: $4.(bool),
// C: 			DBName:      $5,
// C: 		}

let v_ine = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: SHOW CREATE DATABASE");
        YYERROR();
        false
    }
};
let v_db: String = $5;
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowCreateDatabase,
    if_not_exists: v_ine,
    db_name: v_db,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "CREATE" "SEQUENCE" TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowCreateSequence,
// C: 			Table: $4.(*ast.TableName),
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "CREATE" "PLACEMENT" "POLICY" PolicyName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowCreatePlacementPolicy,
// C: 			DBName: $5,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "CREATE" "RESOURCE" "GROUP" ResourceGroupName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:                ast.ShowCreateResourceGroup,
// C: 			ResourceGroupName: $5,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "CREATE" "USER" Username
	{

// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/show-create-user.html
// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:   ast.ShowCreateUser,
// C: 			User: $4.(*auth.UserIdentity),
// C: 		}

let v_user = match yyframe[(4) - 1].take_user_identity() {
    Some(u) => u,
    None => {
        yyerror(&@4, "unsupported: SHOW CREATE USER");
        YYERROR();
        ast::UserIdentity::default()
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowCreateUser,
    user: Some(v_user),
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "TABLE" TableName PartitionNameListOpt "REGIONS" WhereClauseOptional
	{

// C: 		stmt := &ast.ShowStmt{
// C: 			Tp:    ast.ShowRegions,
// C: 			Table: $3.(*ast.TableName),
// C: 		}
// C: 		stmt.Table.PartitionNames = $4.([]model.CIStr)
// C: 		if $6 != nil {
// C: 			stmt.Where = $6.(ast.ExprNode)
// C: 		}
// C: 		$$ = stmt

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "TABLE" TableName "NEXT_ROW_ID"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowTableNextRowId,
// C: 			Table: $3.(*ast.TableName),
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "TABLE" TableName PartitionNameListOpt "INDEX" Identifier "REGIONS" WhereClauseOptional
	{

// C: 		stmt := &ast.ShowStmt{
// C: 			Tp:        ast.ShowRegions,
// C: 			Table:     $3.(*ast.TableName),
// C: 			IndexName: model.NewCIStr($6),
// C: 		}
// C: 		stmt.Table.PartitionNames = $4.([]model.CIStr)
// C: 		if $8 != nil {
// C: 			stmt.Where = $8.(ast.ExprNode)
// C: 		}
// C: 		$$ = stmt

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "GRANTS"
	{

// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/show-grants.html
// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowGrants}

$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowGrants,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "GRANTS" "FOR" Username UsingRoles
	{

// C: 		// See https://dev.mysql.com/doc/refman/5.7/en/show-grants.html
// C: 		if $5 != nil {
// C: 			$$ = &ast.ShowStmt{
// C: 				Tp:    ast.ShowGrants,
// C: 				User:  $4.(*auth.UserIdentity),
// C: 				Roles: $5.([]*auth.RoleIdentity),
// C: 			}
// C: 		} else {
// C: 			$$ = &ast.ShowStmt{
// C: 				Tp:    ast.ShowGrants,
// C: 				User:  $4.(*auth.UserIdentity),
// C: 				Roles: nil,
// C: 			}
// C: 		}

let v_user = match yyframe[(4) - 1].take_user_identity() {
    Some(u) => u,
    None => {
        yyerror(&@4, "unsupported: SHOW GRANTS user");
        YYERROR();
        ast::UserIdentity::default()
    }
};
let v_roles = match yyframe[(5) - 1].take_role_identities_opt() {
    Some(r) => r,
    None => {
        yyerror(&@5, "unsupported: SHOW GRANTS roles");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowGrants,
    user: Some(v_user),
    roles: v_roles,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "MASTER" "STATUS"
	// "SHOW MASTER STATUS" was deprecated in MySQL 8.2.0 in favor of "SHOW BINARY LOG STATUS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowMasterStatus,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "BINARY" "LOG" "STATUS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowBinlogStatus,
// C: 		}

$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowBinlogStatus,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" Replica "STATUS"
	// From MySQL 8.0.22, use SHOW REPLICA STATUS in place of SHOW SLAVE STATUS,
	// which is deprecated from that release. In releases before MySQL 8.0.22,
	// use SHOW SLAVE STATUS.
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowReplicaStatus,
// C: 		}

$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowReplicaStatus,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" OptFull "PROCESSLIST"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:   ast.ShowProcessList,
// C: 			Full: $2.(bool),
// C: 		}

let v_full = match yyframe[(2) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@2, "unsupported: SHOW PROCESSLIST");
        YYERROR();
        false
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowProcessList,
    full: v_full,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "PROFILES"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowProfiles,
// C: 		}

$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowProfiles,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "PROFILE" ShowProfileTypesOpt ShowProfileArgsOpt SelectStmtLimitOpt
	{

// C: 		v := &ast.ShowStmt{
// C: 			Tp: ast.ShowProfile,
// C: 		}
// C: 		if $3 != nil {
// C: 			v.ShowProfileTypes = $3.([]int)
// C: 		}
// C: 		if $4 != nil {
// C: 			v.ShowProfileArgs = $4.(*int64)
// C: 		}
// C: 		if $5 != nil {
// C: 			v.ShowProfileLimit = $5.(*ast.Limit)
// C: 		}
// C: 		$$ = v

let v_types = match yyframe[(3) - 1].take_profile_types_opt() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: SHOW PROFILE types");
        YYERROR();
        Vec::new()
    }
};
let v_arg = yyframe[(4) - 1].take_int();
let v_lim = yyframe[(5) - 1].take_limit();
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowProfile,
    show_profile_types: v_types,
    show_profile_args: v_arg,
    show_profile_limit: v_lim,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "PRIVILEGES"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowPrivileges,
// C: 		}

$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowPrivileges,
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}
|	"SHOW" "BUILTINS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowBuiltins,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "PLACEMENT" "FOR" ShowPlacementTarget
	{

// C: 		$$ = $4.(*ast.ShowStmt)

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "IMPORT" "JOB" Int64Num
	{

// C: 		v := $4.(int64)
// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:          ast.ShowImportJobs,
// C: 			ImportJobID: &v,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Statement::Unsupported;
}
|	"SHOW" "CREATE" "PROCEDURE" TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:        ast.ShowCreateProcedure,
// C: 			Procedure: $4.(*ast.TableName),
// C: 		}

let v_proc = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: SHOW CREATE PROCEDURE");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Statement::Show(Box::new(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowCreateProcedure,
    procedure: Some(v_proc),
    offset: @1.first,
    ..ast::ShowStmt::default()
}));
}

ShowPlacementTarget:
	DatabaseSym DBName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowPlacementForDatabase,
// C: 			DBName: $2,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"TABLE" TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowPlacementForTable,
// C: 			Table: $2.(*ast.TableName),
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"TABLE" TableName "PARTITION" Identifier
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:        ast.ShowPlacementForPartition,
// C: 			Table:     $2.(*ast.TableName),
// C: 			Partition: model.NewCIStr($4),
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}

ShowProfileTypesOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	ShowProfileTypes

ShowProfileTypes:
	ShowProfileType
	{

// C: 		$$ = []int{$1.(int)}

let v_tp = match yyframe[(1) - 1].take_profile_type() {
    Some(p) => p,
    None => {
        yyerror(&@1, "unsupported: SHOW PROFILE type");
        YYERROR();
        ast::ProfileType::Cpu
    }
};
$$ = ast::Item::ProfileTypes(vec![v_tp]);
}
|	ShowProfileTypes ',' ShowProfileType
	{

// C: 		l := $1.([]int)
// C: 		l = append(l, $3.(int))
// C: 		$$ = l

let mut v_types = match yyframe[(1) - 1].take_profile_types() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: SHOW PROFILE types");
        YYERROR();
        Vec::new()
    }
};
let v_tp = match yyframe[(3) - 1].take_profile_type() {
    Some(p) => p,
    None => {
        yyerror(&@3, "unsupported: SHOW PROFILE type");
        YYERROR();
        ast::ProfileType::Cpu
    }
};
v_types.push(v_tp);
$$ = ast::Item::ProfileTypes(v_types);
}

ShowProfileType:
	"CPU"
	{

// C: 		$$ = ast.ProfileTypeCPU

$$ = ast::Item::ProfileType(ast::ProfileType::Cpu);
}
|	"MEMORY"
	{

// C: 		$$ = ast.ProfileTypeMemory

$$ = ast::Item::ProfileType(ast::ProfileType::Memory);
}
|	"BLOCK" "IO"
	{

// C: 		$$ = ast.ProfileTypeBlockIo

$$ = ast::Item::ProfileType(ast::ProfileType::BlockIo);
}
|	"CONTEXT" "SWITCHES"
	{

// C: 		$$ = ast.ProfileTypeContextSwitch

$$ = ast::Item::ProfileType(ast::ProfileType::ContextSwitch);
}
|	"PAGE" "FAULTS"
	{

// C: 		$$ = ast.ProfileTypePageFaults

$$ = ast::Item::ProfileType(ast::ProfileType::PageFaults);
}
|	"IPC"
	{

// C: 		$$ = ast.ProfileTypeIpc

$$ = ast::Item::ProfileType(ast::ProfileType::Ipc);
}
|	"SWAPS"
	{

// C: 		$$ = ast.ProfileTypeSwaps

$$ = ast::Item::ProfileType(ast::ProfileType::Swaps);
}
|	"SOURCE"
	{

// C: 		$$ = ast.ProfileTypeSource

$$ = ast::Item::ProfileType(ast::ProfileType::Source);
}
|	"ALL"
	{

// C: 		$$ = ast.ProfileTypeAll

$$ = ast::Item::ProfileType(ast::ProfileType::All);
}

ShowProfileArgsOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"FOR" "QUERY" Int64Num
	{

// C: 		v := $3.(int64)
// C: 		$$ = &v

let v_id = match yyframe[(3) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: SHOW PROFILE FOR QUERY");
        YYERROR();
        0
    }
};
$$ = ast::Item::Int(v_id);
}

UsingRoles:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"USING" RolenameList
	{

// C: 		$$ = $2.([]*auth.RoleIdentity)

let v_roles = match yyframe[(2) - 1].take_role_identities() {
    Some(r) => r,
    None => {
        yyerror(&@2, "unsupported: USING roles");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::RoleIdentities(v_roles);
}

ShowIndexKwd:
	"INDEX"
|	"INDEXES"
|	"KEYS"

FromOrIn:
	"FROM"
|	"IN"

ShowTargetFilterable:
	"ENGINES"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowEngines}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowEngines, ..ast::ShowStmt::default() });
}
|	"DATABASES"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowDatabases}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowDatabases, ..ast::ShowStmt::default() });
}
|	"CONFIG"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowConfig}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	CharsetKw
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowCharset}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowCharset, ..ast::ShowStmt::default() });
}
|	OptFull "TABLES" ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowTables,
// C: 			DBName: $3,
// C: 			Full:   $1.(bool),
// C: 		}

let v_full = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: SHOW TABLES");
        YYERROR();
        false
    }
};
let v_db: String = $3;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowTables,
    db_name: v_db,
    full: v_full,
    ..ast::ShowStmt::default()
});
}
|	"OPEN" "TABLES" ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowOpenTables,
// C: 			DBName: $3,
// C: 		}

let v_db: String = $3;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowOpenTables,
    db_name: v_db,
    ..ast::ShowStmt::default()
});
}
|	"TABLE" "STATUS" ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowTableStatus,
// C: 			DBName: $3,
// C: 		}

let v_db: String = $3;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowTableStatus,
    db_name: v_db,
    ..ast::ShowStmt::default()
});
}
|	ShowIndexKwd FromOrIn TableName
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:    ast.ShowIndex,
// C: 			Table: $3.(*ast.TableName),
// C: 		}

let v_tbl = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: SHOW INDEX table");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowIndex,
    table: Some(v_tbl),
    ..ast::ShowStmt::default()
});
}
|	ShowIndexKwd FromOrIn Identifier FromOrIn Identifier
	{

// C: 		show := &ast.ShowStmt{
// C: 			Tp:    ast.ShowIndex,
// C: 			Table: &ast.TableName{Name: model.NewCIStr($3), Schema: model.NewCIStr($5)},
// C: 		}
// C: 		$$ = show

let v_name: String = $3;
let v_schema: String = $5;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowIndex,
    table: Some(ast::TableName {
        schema: v_schema,
        name: v_name,
        index_hints: Vec::new(),
        partition_names: Vec::new(),
    }),
    ..ast::ShowStmt::default()
});
}
|	OptFull FieldsOrColumns ShowTableAliasOpt ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowColumns,
// C: 			Table:  $3.(*ast.TableName),
// C: 			DBName: $4,
// C: 			Full:   $1.(bool),
// C: 		}

let v_full = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: SHOW COLUMNS");
        YYERROR();
        false
    }
};
let v_tbl = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: SHOW COLUMNS table");
        YYERROR();
        ast::TableName::default()
    }
};
let v_db: String = $4;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowColumns,
    table: Some(v_tbl),
    db_name: v_db,
    full: v_full,
    ..ast::ShowStmt::default()
});
}
|	"EXTENDED" OptFull FieldsOrColumns ShowTableAliasOpt ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:       ast.ShowColumns,
// C: 			Table:    $4.(*ast.TableName),
// C: 			DBName:   $5,
// C: 			Full:     $2.(bool),
// C: 			Extended: true,
// C: 		}

let v_full = match yyframe[(2) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@2, "unsupported: SHOW EXTENDED COLUMNS");
        YYERROR();
        false
    }
};
let v_tbl = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: SHOW EXTENDED COLUMNS table");
        YYERROR();
        ast::TableName::default()
    }
};
let v_db: String = $5;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowColumns,
    table: Some(v_tbl),
    db_name: v_db,
    full: v_full,
    extended: true,
    ..ast::ShowStmt::default()
});
}
|	builtinCount '(' '*' ')' "WARNINGS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowWarnings, CountWarningsOrErrors: true}

$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowWarnings,
    count_warnings_or_errors: true,
    ..ast::ShowStmt::default()
});
}
|	"WARNINGS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowWarnings}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowWarnings, ..ast::ShowStmt::default() });
}
|	builtinCount '(' '*' ')' "ERRORS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowErrors, CountWarningsOrErrors: true}

$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowErrors,
    count_warnings_or_errors: true,
    ..ast::ShowStmt::default()
});
}
|	"ERRORS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowErrors}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowErrors, ..ast::ShowStmt::default() });
}
|	GlobalScope "VARIABLES"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:          ast.ShowVariables,
// C: 			GlobalScope: $1.(bool),
// C: 		}

let v_global = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: SHOW VARIABLES scope");
        YYERROR();
        false
    }
};
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowVariables,
    global_scope: v_global,
    ..ast::ShowStmt::default()
});
}
|	GlobalScope "STATUS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:          ast.ShowStatus,
// C: 			GlobalScope: $1.(bool),
// C: 		}

let v_global = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@1, "unsupported: SHOW STATUS scope");
        YYERROR();
        false
    }
};
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowStatus,
    global_scope: v_global,
    ..ast::ShowStmt::default()
});
}
|	GlobalScope "BINDINGS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:          ast.ShowBindings,
// C: 			GlobalScope: $1.(bool),
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"COLLATION"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowCollation,
// C: 		}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowCollation, ..ast::ShowStmt::default() });
}
|	"TRIGGERS" ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowTriggers,
// C: 			DBName: $2,
// C: 		}

let v_db: String = $2;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowTriggers,
    db_name: v_db,
    ..ast::ShowStmt::default()
});
}
|	"BINDING_CACHE" "STATUS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowBindingCacheStatus,
// C: 		}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"PROCEDURE" "STATUS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowProcedureStatus,
// C: 		}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowProcedureStatus, ..ast::ShowStmt::default() });
}
|	"FUNCTION" "STATUS"
	{

// C: 		// This statement is similar to SHOW PROCEDURE STATUS but for stored functions.
// C: 		// See http://dev.mysql.com/doc/refman/5.7/en/show-function-status.html
// C: 		// We do not support neither stored functions nor stored procedures.
// C: 		// So we reuse show procedure status process logic.
// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowFunctionStatus,
// C: 		}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowFunctionStatus, ..ast::ShowStmt::default() });
}
|	"EVENTS" ShowDatabaseNameOpt
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp:     ast.ShowEvents,
// C: 			DBName: $2,
// C: 		}

let v_db: String = $2;
$$ = ast::Item::ShowStmt(ast::ShowStmt {
    tp: ast::ShowStmtType::ShowEvents,
    db_name: v_db,
    ..ast::ShowStmt::default()
});
}
|	"PLUGINS"
	{

// C: 		$$ = &ast.ShowStmt{
// C: 			Tp: ast.ShowPlugins,
// C: 		}

$$ = ast::Item::ShowStmt(ast::ShowStmt { tp: ast::ShowStmtType::ShowPlugins, ..ast::ShowStmt::default() });
}
|	"SESSION_STATES"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowSessionStates}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_EXTENDED"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsExtended}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_META"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsMeta, Table: &ast.TableName{Name: model.NewCIStr("STATS_META"), Schema: model.NewCIStr(mysql.SystemDB)}}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_HISTOGRAMS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsHistograms, Table: &ast.TableName{Name: model.NewCIStr("STATS_HISTOGRAMS"), Schema: model.NewCIStr(mysql.SystemDB)}}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_TOPN"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsTopN}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_BUCKETS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsBuckets, Table: &ast.TableName{Name: model.NewCIStr("STATS_BUCKETS"), Schema: model.NewCIStr(mysql.SystemDB)}}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_HEALTHY"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsHealthy}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"STATS_LOCKED"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowStatsLocked, Table: &ast.TableName{Name: model.NewCIStr("STATS_TABLE_LOCKED"), Schema: model.NewCIStr(mysql.SystemDB)}}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"HISTOGRAMS_IN_FLIGHT"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowHistogramsInFlight}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"COLUMN_STATS_USAGE"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowColumnStatsUsage}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"ANALYZE" "STATUS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowAnalyzeStatus}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"BACKUPS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowBackups}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"RESTORES"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowRestores}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"PLACEMENT"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowPlacement}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"PLACEMENT" "LABELS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowPlacementLabels}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}
|	"IMPORT" "JOBS"
	{

// C: 		$$ = &ast.ShowStmt{Tp: ast.ShowImportJobs}

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
$$ = ast::Item::Empty;
}

ShowLikeOrWhereOpt:
	{

// C: 		$$ = nil

$$ = ast::Item::Empty;
}
|	"LIKE" SimpleExpr
	{

// C: 		$$ = &ast.PatternLikeOrIlikeExpr{
// C: 			Pattern: $2,
// C: 			Escape:  '\\',
// C: 			IsLike:  true,
// C: 		}

let v_pat: ast::Expr = $2;
$$ = ast::Item::Expr(ast::Expr::PatternLikeOrIlikeExpr(ast::PatternLikeOrIlikeExpr {
    expr: Box::new(ast::Expr::Empty),
    pattern: Box::new(v_pat),
    not: false,
    escape: b'\\',
    escape_expr: None,
    is_like: true,
    offset: @1.first,
}));
}
|	"WHERE" Expression
	{

// C: 		$$ = $2

let v_expr: ast::Expr = $2;
$$ = ast::Item::Expr(v_expr);
}

GlobalScope:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"GLOBAL"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}
|	"SESSION"
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}

StatementScope:
	{

// C: 		$$ = ast.StatementScopeSession

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"GLOBAL"
	{

// C: 		$$ = ast.StatementScopeGlobal

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INSTANCE"
	{

// C: 		$$ = ast.StatementScopeInstance

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SESSION"
	{

// C: 		$$ = ast.StatementScopeSession

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OptFull:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"FULL"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

ShowDatabaseNameOpt:
	{

// C: 		$$ = ""

$$ = String::new();
}
|	FromOrIn DBName
	{

// C: 		$$ = $2

let v_db: String = $2;
$$ = v_db;
}

ShowTableAliasOpt:
	FromOrIn TableName
	{

// C: 		$$ = $2.(*ast.TableName)

let v_tbl = match yyframe[(2) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@2, "unsupported: SHOW table alias");
        YYERROR();
        ast::TableName::default()
    }
};
$$ = ast::Item::TableName(v_tbl);
}

Replica:
	"REPLICA"
|	"SLAVE"
	{
// 片 40：SLAVE 词法化为 token 供 GRANT REPLICATION SLAVE；但 MySQL 26.10
// `SHOW SLAVE STATUS` 已移除（1064，片 39 探针确认），保持 Syntax 拒绝。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}

FlushStmt:
	"FLUSH" NoWriteToBinLogAliasOpt FlushOption
	{

// C: 		tmp := $3.(*ast.FlushStmt)
// C: 		tmp.NoWriteToBinLog = $2.(bool)
// C: 		$$ = tmp

let mut v_stmt = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::FlushStmt(f) => *f,
    _ => { yyerror(&@3, "unsupported: FLUSH option"); YYERROR(); ast::FlushStmt::default() }
};
let v_nw = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@2, "unsupported: FLUSH NO_WRITE_TO_BINLOG"); YYERROR(); false }
};
v_stmt.no_write_to_binlog = v_nw;
v_stmt.offset = @1.first;
(yyval).statement = ast::Statement::Flush(Box::new(v_stmt));
}

PluginNameList:
	Identifier
	{

// C: 		$$ = []string{$1}

let v_name: String = $1;
(yyval).item = ast::Item::Strings(vec![v_name]);
}
|	PluginNameList ',' Identifier
	{

// C: 		$$ = append($1.([]string), $3)

let mut v_names = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(s) => s,
    _ => { yyerror(&@1, "unsupported: plugin name list"); YYERROR(); Vec::new() }
};
let v_name: String = $3;
v_names.push(v_name);
(yyval).item = ast::Item::Strings(v_names);
}

FlushOption:
	"PRIVILEGES"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushPrivileges,
// C: 		}

(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushPrivileges,
    ..ast::FlushStmt::default()
}));
}
|	"STATUS"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushStatus,
// C: 		}

(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushStatus,
    ..ast::FlushStmt::default()
}));
}
|	"TIDB" "PLUGINS" PluginNameList
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp:      ast.FlushTiDBPlugin,
// C: 			Plugins: $3.([]string),
// C: 		}

// 片 40：TiDB 专有 `FLUSH TIDB PLUGINS`；MySQL 26.10 为 1064（探针确认）。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"HOSTS"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushHosts,
// C: 		}

// 片 40：MySQL 26.10 已移除 `FLUSH HOSTS`（1064，探针确认）。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	LogTypeOpt "LOGS" ForChannelOpt
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp:      ast.FlushLogs,
// C: 			LogType: $1.(ast.LogType),
// C: 		}

let v_log_type = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::LogType(t) => t,
    _ => { yyerror(&@1, "unsupported: FLUSH log type"); YYERROR(); ast::LogType::Default }
};
let v_channel = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Str(s) => Some(s),
    _ => { yyerror(&@3, "unsupported: FLUSH log channel"); YYERROR(); None }
};
if v_channel.is_some() && v_log_type != ast::LogType::Relay {
    yyerror(&@3, "You have an error in your SQL syntax");
    YYERROR();
}
(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushLogs,
    log_type: v_log_type,
    channel: v_channel,
    ..ast::FlushStmt::default()
}));
}
|	TableOrTables TableNameListOpt WithReadLockOpt ForExportOpt
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp:       ast.FlushTables,
// C: 			Tables:   $2.([]*ast.TableName),
// C: 			ReadLock: $3.(bool),
// C: 		}

// 片 40：MySQL 26.10 `FLUSH TABLES [tbl_list] [WITH READ LOCK | FOR EXPORT]`；
// `FOR EXPORT` 必须带表且不能与 `WITH READ LOCK` 并用，否则 1064（探针确认）。
let v_tables = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::TableNames(t) => t,
    _ => { yyerror(&@2, "unsupported: FLUSH table names"); YYERROR(); Vec::new() }
};
let v_read_lock = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@3, "unsupported: FLUSH WITH READ LOCK"); YYERROR(); false }
};
let v_for_export = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@4, "unsupported: FLUSH FOR EXPORT"); YYERROR(); false }
};
if v_for_export && v_tables.is_empty() {
    yyerror(&@4, "No tables used near 'FOR EXPORT'");
    YYERROR();
}
if v_for_export && v_read_lock {
    yyerror(&@4, "You have an error in your SQL syntax");
    YYERROR();
}
(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushTables,
    tables: v_tables,
    read_lock: v_read_lock,
    for_export: v_for_export,
    ..ast::FlushStmt::default()
}));
}
|	"CLIENT_ERRORS_SUMMARY"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushClientErrorsSummary,
// C: 		}

// 片 40：TiDB 专有 `FLUSH CLIENT_ERRORS_SUMMARY`；MySQL 26.10 为 1064。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"OPTIMIZER_COSTS"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushOptimizerCosts,
// C: 		}

// 片 40：MySQL 26.10 `FLUSH OPTIMIZER_COSTS`。
(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushOptimizerCosts,
    ..ast::FlushStmt::default()
}));
}
|	"USER_RESOURCES"
	{

// C: 		$$ = &ast.FlushStmt{
// C: 			Tp: ast.FlushUserResources,
// C: 		}

// 片 40：MySQL 26.10 `FLUSH USER_RESOURCES`。
(yyval).item = ast::Item::FlushStmt(Box::new(ast::FlushStmt {
    tp: ast::FlushStmtType::FlushUserResources,
    ..ast::FlushStmt::default()
}));
}

LogTypeOpt:
	/* empty */
	{

// C: 		$$ = ast.LogTypeDefault

(yyval).item = ast::Item::LogType(ast::LogType::Default);
}
|	"BINARY"
	{

// C: 		$$ = ast.LogTypeBinary

(yyval).item = ast::Item::LogType(ast::LogType::Binary);
}
|	"ENGINE"
	{

// C: 		$$ = ast.LogTypeEngine

(yyval).item = ast::Item::LogType(ast::LogType::Engine);
}
|	"ERROR"
	{

// C: 		$$ = ast.LogTypeError

(yyval).item = ast::Item::LogType(ast::LogType::Error);
}
|	"GENERAL"
	{

// C: 		$$ = ast.LogTypeGeneral

(yyval).item = ast::Item::LogType(ast::LogType::General);
}
|	"SLOW"
	{

// C: 		$$ = ast.LogTypeSlow

(yyval).item = ast::Item::LogType(ast::LogType::Slow);
}
|	"RELAY"
	{

// C: 		$$ = ast.LogTypeRelay

// 片 40：MySQL 26.10 `FLUSH RELAY LOGS [FOR CHANNEL '…']`（TiDB 无该取值）。
(yyval).item = ast::Item::LogType(ast::LogType::Relay);
}

NoWriteToBinLogAliasOpt:
	%prec lowerThanLocal
	{

// C: 		$$ = false

// 第十九片：未写 NO_WRITE_TO_BINLOG/LOCAL。
$$ = ast::Item::Bool(false);
}
|	"NO_WRITE_TO_BINLOG"
	{

// C: 		$$ = true

// 第十九片：`NO_WRITE_TO_BINLOG`（上游按警告忽略，AST 照记；canonical
// 原样重建）。
$$ = ast::Item::Bool(true);
}
|	"LOCAL"
	{

// C: 		$$ = true

// 第十九片：`LOCAL`（`NO_WRITE_TO_BINLOG` 同义拼写，同一布尔标记；
// canonical 归一 `NO_WRITE_TO_BINLOG`）。
$$ = ast::Item::Bool(true);
}

TableNameListOpt:
	%prec empty
	{

// C: 		$$ = []*ast.TableName{}

(yyval).item = ast::Item::TableNames(Vec::new());
}
|	TableNameList
	{
(yyval).item = std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty);
}

WithReadLockOpt:
	{

// C: 		$$ = false

(yyval).item = ast::Item::Bool(false);
}
|	"WITH" "READ" "LOCK"
	{

// C: 		$$ = true

(yyval).item = ast::Item::Bool(true);
}

ForExportOpt:
	{
(yyval).item = ast::Item::Bool(false);
}
|	"FOR" "EXPORT"
	{
(yyval).item = ast::Item::Bool(true);
}

ForChannelOpt:
	{
(yyval).item = ast::Item::Empty;
}
|	"FOR" "CHANNEL" stringLit
	{
let v_channel: String = $3;
(yyval).item = ast::Item::Str(v_channel);
}

Statement:
	EmptyStmt
|	AdminStmt
|	AlterDatabaseStmt
|	AlterTableStmt
|	AlterUserStmt
|	AlterInstanceStmt
|	AlterRangeStmt
|	AlterSequenceStmt
|	AlterPolicyStmt
|	AlterResourceGroupStmt
|	AnalyzeTableStmt
|	CheckTableStmt
|	BeginTransactionStmt
|	BinlogStmt
|	BRIEStmt
|	CommitStmt
|	DeallocateStmt
|	DeleteFromStmt
|	ExecuteStmt
|	ExplainStmt
|	CalibrateResourceStmt
|	CreateDatabaseStmt
|	CreateIndexStmt
|	CreateTableStmt
|	CreateViewStmt
|	CreateUserStmt
|	CreateRoleStmt
|	CreateBindingStmt
|	CreatePolicyStmt
|	CreateProcedureStmt
|	CreateFunctionStmt
|	CreateTriggerStmt
|	CreateResourceGroupStmt
|	AddQueryWatchStmt
|	CreateSequenceStmt
|	CreateStatisticsStmt
|	DoStmt
|	DropDatabaseStmt
|	DropIndexStmt
|	DropTableStmt
|	DropProcedureStmt
|	DropFunctionStmt
|	DropPolicyStmt
|	DropSequenceStmt
|	DropViewStmt
|	DropUserStmt
|	DropResourceGroupStmt
|	DropQueryWatchStmt
|	DropRoleStmt
|	DropStatisticsStmt
|	DropStatsStmt
|	DropBindingStmt
|	FlushStmt
|	FlashbackTableStmt
|	FlashbackToTimestampStmt
|	FlashbackDatabaseStmt
|	GrantStmt
|	GrantProxyStmt
|	GrantRoleStmt
|	CallStmt
|	ImportIntoStmt
|	InsertIntoStmt
|	KillStmt
|	LoadDataStmt
|	LoadStatsStmt
|	LockStatsStmt
|	UnlockStatsStmt
|	PlanReplayerStmt
|	PreparedStmt
|	RollbackStmt
|	RenameTableStmt
|	RenameUserStmt
|	ReplaceIntoStmt
|	RecoverTableStmt
|	ReleaseSavepointStmt
|	RevokeStmt
|	RevokeRoleStmt
|	SavepointStmt
|	SetOprStmt
|	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

// 集合运算片：顶层 `(SELECT …)` / `(… UNION …)`——解包 SubqueryExpr 并把
// `IsInBraces` 置位（canonical unparse 重建括号）。
let v_expr: ast::Expr = (::std::mem::take(&mut yyframe[(1) - 1])).expr;
match v_expr {
    ast::Expr::SubqueryExpr(v_sub) => match *v_sub.query {
        ast::ResultSetNode::Select(mut v_sel) => {
            v_sel.is_in_braces = true;
            (yyval).statement = ast::Statement::Select(v_sel);
        }
        ast::ResultSetNode::SetOpr(mut v_set) => {
            v_set.is_in_braces = true;
            (yyval).statement = ast::Statement::SetOpr(v_set);
        }
        _ => {
            yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
            YYERROR();
        }
    },
    _ => {
        yyerror(&yyflocs[(1) - 1], "unsupported: subquery expression");
        YYERROR();
    }
}
}
|	SetStmt
|	SetBindingStmt
|	SetRoleStmt
|	SetDefaultRoleStmt
|	SplitRegionStmt
|	ShowStmt
|	TraceStmt
|	TruncateTableStmt
|	UpdateStmt
|	UseStmt
|	UnlockTablesStmt
|	LockTablesStmt
|	ShutdownStmt
|	RestartStmt
|	RecommendIndexStmt
|	HelpStmt
|	NonTransactionalDMLStmt
|	OptimizeTableStmt
|	CancelImportStmt

TraceableStmt:
	DeleteFromStmt
|	UpdateStmt
|	InsertIntoStmt
|	ReplaceIntoStmt
|	SetOprStmt
|	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	LoadDataStmt
|	BeginTransactionStmt
|	CommitStmt
|	SavepointStmt
|	ReleaseSavepointStmt
|	RollbackStmt
|	SetStmt
|	AnalyzeTableStmt

ExplainableStmt:
	DeleteFromStmt
|	UpdateStmt
|	InsertIntoStmt
|	ReplaceIntoStmt
|	SetOprStmt
|	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

let v_stmt = match $1 {
    ast::Expr::SubqueryExpr(v_sub) => match *v_sub.query {
        ast::ResultSetNode::Select(mut v_sel) => {
            v_sel.is_in_braces = true;
            ast::Statement::Select(v_sel)
        }
        ast::ResultSetNode::SetOpr(mut v_set) => {
            v_set.is_in_braces = true;
            ast::Statement::SetOpr(v_set)
        }
        _ => {
            yyerror(&@1, "unsupported: explain subquery statement");
            YYERROR();
            ast::Statement::Unsupported
        }
    },
    _ => {
        yyerror(&@1, "unsupported: explain subquery statement");
        YYERROR();
        ast::Statement::Unsupported
    }
};
$$ = v_stmt;
}
|	AlterTableStmt
|	ImportIntoStmt

StatementList:
	Statement
	{


// C: 		if $1 != nil {
// C: 			s := $1
// C: 			if lexer, ok := yylex.(stmtTexter); ok {
// C: 				s.SetText(parser.lexer.client, lexer.stmtText())
// C: 			}
// C: 			parser.result = append(parser.result, s)
// C: 		}

let st: ast::Statement = $1;
if st.is_parsed() {
    parse_tree.stmts.push(st);
} else if st.is_unsupported() {
    // 非 SELECT 语句族未翻译：响亮拒绝（不是静默跳过）。
    yyerror(&@1, "unsupported: statement");
    YYERROR();
}
$$ = ast::Item::Empty;
}
|	StatementList ';' Statement
	{


// C: 		if $3 != nil {
// C: 			s := $3
// C: 			if lexer, ok := yylex.(stmtTexter); ok {
// C: 				s.SetText(parser.lexer.client, lexer.stmtText())
// C: 			}
// C: 			parser.result = append(parser.result, s)
// C: 		}

let st: ast::Statement = $3;
if st.is_parsed() {
    parse_tree.stmts.push(st);
} else if st.is_unsupported() {
    yyerror(&@3, "unsupported: statement");
    YYERROR();
}
$$ = ast::Item::Empty;
}

Constraint:
	ConstraintKeywordOpt ConstraintElem
	{

// C: 		cst := $2.(*ast.Constraint)
// C: 		if $1 != nil {
// C: 			cst.Name = $1.(string)
// C: 			cst.IsEmptyIndex = len(cst.Name) == 0
// C: 		}
// C: 		$$ = cst

let v_name_item: ast::Item = $1;
let v_name = match v_name_item {
    ast::Item::Str(s) => s,
    ast::Item::Empty => String::new(),
    _ => {
        yyerror(&@1, "unsupported: constraint name");
        YYERROR();
        String::new()
    }
};
let mut v_def = match yyframe[(2) - 1].take_index_def() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: constraint");
        YYERROR();
        ast::IndexDef::default()
    }
};
if !v_name.is_empty() {
    v_def.name = v_name;
    v_def.is_empty_index = false;
}
$$ = ast::Item::IndexDef(v_def);
}

// ConstraintVectorIndex does not put in Constraint to resolve syntax conflicts.
ConstraintVectorIndex:
	"VECTOR" "INDEX" IfNotExists IndexNameAndTypeOpt '(' IndexPartSpecificationList ')' IndexOptionList
	{

// C: 		c := &ast.Constraint{
// C: 			IfNotExists:  $3.(bool),
// C: 			Tp:           ast.ConstraintVector,
// C: 			Keys:         $6.([]*ast.IndexPartSpecification),
// C: 			Name:         $4.([]interface{})[0].(*ast.NullString).String,
// C: 			IsEmptyIndex: $4.([]interface{})[0].(*ast.NullString).Empty,
// C: 		}

// C: 		if $8 != nil {
// C: 			c.Option = $8.(*ast.IndexOption)
// C: 		}
// C: 		if indexType := $4.([]interface{})[1]; indexType != nil {
// C: 			if c.Option == nil {
// C: 				c.Option = &ast.IndexOption{}
// C: 			}
// C: 			c.Option.Tp = indexType.(model.IndexType)
// C: 		}
// C: 		if c.Option == nil {
// C: 			c.Option = &ast.IndexOption{Tp: model.IndexTypeHNSW}
// C: 		} else if c.Option.Tp == model.IndexTypeInvalid {
// C: 			c.Option.Tp = model.IndexTypeHNSW
// C: 		}
// C: 		if c.Option.Tp != model.IndexTypeHNSW {
// C: 			yylex.AppendError(ErrSyntax)
// C: 			return 1
// C: 		}

// C: 		if len(c.Keys) != 1 || c.Keys[0].Expr == nil {
// C: 			yylex.AppendError(ErrSyntax)
// C: 			return 1
// C: 		}
// C: 		$$ = c

// DDL 片：VECTOR INDEX（TiDB 专有）未译——显式拒绝。
yyerror(&@1, "unsupported: VECTOR INDEX constraint");
YYERROR();
}

ConstraintWithVectorIndex:
	ConstraintKeywordOpt ConstraintElem
	{

// C: 		cst := $2.(*ast.Constraint)
// C: 		if $1 != nil {
// C: 			cst.Name = $1.(string)
// C: 			cst.IsEmptyIndex = len(cst.Name) == 0
// C: 		}
// C: 		$$ = cst

let v_name_item: ast::Item = $1;
let v_name = match v_name_item {
    ast::Item::Str(s) => s,
    ast::Item::Empty => String::new(),
    _ => {
        yyerror(&@1, "unsupported: constraint name");
        YYERROR();
        String::new()
    }
};
let mut v_def = match yyframe[(2) - 1].take_index_def() {
    Some(c) => c,
    None => {
        yyerror(&@2, "unsupported: constraint");
        YYERROR();
        ast::IndexDef::default()
    }
};
if !v_name.is_empty() {
    v_def.name = v_name;
    v_def.is_empty_index = false;
}
$$ = ast::Item::IndexDef(v_def);
}
|	ConstraintVectorIndex
	{

// C: 		$$ = $1.(*ast.Constraint)

yyerror(&@1, "unsupported: VECTOR INDEX constraint");
YYERROR();
}

CheckConstraintKeyword:
	"CHECK"
|	"CONSTRAINT"

TableElement:
	ColumnDef
|	ConstraintWithVectorIndex

TableElementList:
	TableElement
	{

// C: 		if $1 != nil {
// C: 			$$ = []interface{}{$1.(interface{})}
// C: 		} else {
// C: 			$$ = []interface{}{}
// C: 		}

let v_item: ast::Item = $1;
$$ = match v_item {
    ast::Item::ColumnDef(c) => ast::Item::TableElements(vec![ast::TableElement::ColumnDef(c)]),
    ast::Item::IndexDef(c) => ast::Item::TableElements(vec![ast::TableElement::IndexDef(c)]),
    ast::Item::TableElement(e) => ast::Item::TableElements(vec![e]),
    _ => {
        yyerror(&@1, "unsupported: table element");
        YYERROR();
        ast::Item::TableElements(Vec::new())
    }
};
}
|	TableElementList ',' TableElement
	{

// C: 		if $3 != nil {
// C: 			$$ = append($1.([]interface{}), $3)
// C: 		} else {
// C: 			$$ = $1
// C: 		}

let mut v_list = match yyframe[(1) - 1].take_table_elements() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_item: ast::Item = $3;
match v_item {
    ast::Item::ColumnDef(c) => v_list.push(ast::TableElement::ColumnDef(c)),
    ast::Item::IndexDef(c) => v_list.push(ast::TableElement::IndexDef(c)),
    ast::Item::TableElement(e) => v_list.push(e),
    _ => {
        yyerror(&@3, "unsupported: table element");
        YYERROR();
    }
}
$$ = ast::Item::TableElements(v_list);
}

TableElementListOpt:
	/* empty */ %prec lowerThanCreateTableSelect
	{

// C: 		var columnDefs []*ast.ColumnDef
// C: 		var constraints []*ast.Constraint
// C: 		$$ = &ast.CreateTableStmt{
// C: 			Cols:        columnDefs,
// C: 			Constraints: constraints,
// C: 		}

$$ = ast::Item::CreateTableStmt(ast::CreateTableStmt::default());
}
|	'(' TableElementList ')'
	{

// C: 		tes := $2.([]interface{})
// C: 		var columnDefs []*ast.ColumnDef
// C: 		var constraints []*ast.Constraint
// C: 		for _, te := range tes {
// C: 			switch te := te.(type) {
// C: 			case *ast.ColumnDef:
// C: 				columnDefs = append(columnDefs, te)
// C: 			case *ast.Constraint:
// C: 				constraints = append(constraints, te)
// C: 			}
// C: 		}
// C: 		$$ = &ast.CreateTableStmt{
// C: 			Cols:        columnDefs,
// C: 			Constraints: constraints,
// C: 		}

let v_tes = match yyframe[(2) - 1].take_table_elements() {
    Some(l) => l,
    None => {
        yyerror(&@2, "unsupported: table element list");
        YYERROR();
        Vec::new()
    }
};
let mut v_cols = Vec::new();
let mut v_constraints = Vec::new();
for v_te in v_tes {
    match v_te {
        ast::TableElement::ColumnDef(c) => v_cols.push(c),
        ast::TableElement::IndexDef(c) => v_constraints.push(c),
    }
}
$$ = ast::Item::CreateTableStmt(ast::CreateTableStmt {
    table: ast::TableName::default(),
    refer_table: None,
    if_not_exists: false,
    cols: v_cols,
    constraints: v_constraints,
    options: Vec::new(),
    select: None,
    partition: None,
    temporary: ast::TemporaryKeyword::None,
    offset: 0,
});
}

TableOption:
	PartDefOption
|	DefaultKwdOpt CharsetKw EqOpt CharsetName
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionCharset, StrValue: $4,
// C: 			UintValue: ast.TableOptionCharsetWithoutConvertTo}

// 第十九片：`[DEFAULT] CHARACTER SET [ = ] name` 直译（`TableOption{Tp:
// Charset, UintValue: CharsetWithoutConvertTo(0)}`；DefaultKwdOpt 上游不落
// AST（BoolValue 未写），canonical 按 `TableOption.Restore` 输出
// `DEFAULT CHARACTER SET = name`）。charset 名不做注册表校验（上游
// `charset.GetCharsetInfo` 会拒绝未知名——接受性偏差，见 docs）。
let v_tcs_name: String = $4;
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::Charset,
    str_value: v_tcs_name,
    uint_value: 0,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	DefaultKwdOpt "COLLATE" EqOpt CollationName
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionCollate, StrValue: $4,
// C: 			UintValue: ast.TableOptionCharsetWithoutConvertTo}

// 第十九片：`[DEFAULT] COLLATE [ = ] name` 直译（canonical 按
// `TableOption.Restore` 输出 `DEFAULT COLLATE = name`）。
let v_tco_name: String = $4;
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::Collate,
    str_value: v_tco_name,
    uint_value: 0,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	ForceOpt "AUTO_INCREMENT" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionAutoIncrement, UintValue: $4.(uint64), BoolValue: $1.(bool)}

// 第十九片：`AUTO_INCREMENT = n` 直译（`TableOption{Tp: AutoIncrement,
// UintValue, BoolValue}`）。`FORCE` 前缀（TiDB 专有拼写，上游 Restore 用
// TiDB 特殊注释重建）显式拒绝。
let v_tai_force = match yyframe[(1) - 1].take_bool() {
    Some(b) => b,
    None => {
        YYERROR();
        false
    }
};
if v_tai_force {
    yyerror(&@1, "unsupported: FORCE AUTO_INCREMENT");
    YYERROR();
}
let v_tai_num = match yyframe[(4) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::AutoIncrement,
    str_value: String::new(),
    uint_value: v_tai_num as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"AUTO_ID_CACHE" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionAutoIdCache, UintValue: $3.(uint64)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: AUTO_ID_CACHE table option (TiDB-specific)");
YYERROR();
}
|	ForceOpt "AUTO_RANDOM_BASE" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionAutoRandomBase, UintValue: $4.(uint64), BoolValue: $1.(bool)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: AUTO_RANDOM_BASE table option (TiDB-specific)");
YYERROR();
}
|	"AVG_ROW_LENGTH" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionAvgRowLength, UintValue: $3.(uint64)}

// 第十九片：`AVG_ROW_LENGTH = n` 直译（`TableOption.UintValue` 镜像）。
let v_tarl = match yyframe[(3) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::AvgRowLength,
    str_value: String::new(),
    uint_value: v_tarl as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"CONNECTION" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionConnection, StrValue: $3}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: CONNECTION table option");
YYERROR();
}
|	"CHECKSUM" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionCheckSum, UintValue: $3.(uint64)}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: CHECKSUM table option");
YYERROR();
}
|	"TABLE_CHECKSUM" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionTableCheckSum, UintValue: $3.(uint64)}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: TABLE_CHECKSUM table option");
YYERROR();
}
|	"PASSWORD" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionPassword, StrValue: $3}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: PASSWORD table option");
YYERROR();
}
|	"COMPRESSION" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionCompression, StrValue: $3}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: COMPRESSION table option");
YYERROR();
}
|	"KEY_BLOCK_SIZE" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionKeyBlockSize, UintValue: $3.(uint64)}

// 第十九片：`KEY_BLOCK_SIZE = n` 直译（`TableOption.UintValue` 镜像）。
let v_tkbs = match yyframe[(3) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::KeyBlockSize,
    str_value: String::new(),
    uint_value: v_tkbs as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"DELAY_KEY_WRITE" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionDelayKeyWrite, UintValue: $3.(uint64)}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: DELAY_KEY_WRITE table option");
YYERROR();
}
|	RowFormat
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionRowFormat, UintValue: $1.(uint64)}

// 第十九片：`ROW_FORMAT = <fmt>` 透传（`RowFormat` 各臂产出上游 uint64
// 常量镜像：Default=0/Dynamic=1/Fixed=2/Compressed=3/Redundant=4/
// Compact=5）。
let v_trf = match yyframe[(1) - 1].take_int() {
    Some(n) => n,
    None => {
        YYERROR();
        0
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::RowFormat,
    str_value: String::new(),
    uint_value: v_trf as u64,
    bool_value: false,
    default: false,
    table_names: Vec::new(),
    offset: @1.first,
});
}
|	"STATS_PERSISTENT" EqOpt StatsPersistentVal
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsPersistent}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STATS_PERSISTENT table option");
YYERROR();
}
|	"STATS_AUTO_RECALC" EqOpt LengthNum
	{

// C: 		n := $3.(uint64)
// C: 		if n != 0 && n != 1 {
// C: 			yylex.AppendError(yylex.Errorf("The value of STATS_AUTO_RECALC must be one of [0|1|DEFAULT]."))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsAutoRecalc, UintValue: n}
// C: 		yylex.AppendError(yylex.Errorf("The STATS_AUTO_RECALC is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STATS_AUTO_RECALC table option");
YYERROR();
}
|	"STATS_AUTO_RECALC" EqOpt "DEFAULT"
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsAutoRecalc, Default: true}
// C: 		yylex.AppendError(yylex.Errorf("The STATS_AUTO_RECALC is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STATS_AUTO_RECALC table option");
YYERROR();
}
|	"STATS_SAMPLE_PAGES" EqOpt LengthNum
	{

// C: 		// Parse it but will ignore it.
// C: 		// In MySQL, STATS_SAMPLE_PAGES=N(Where 0<N<=65535) or STAS_SAMPLE_PAGES=DEFAULT.
// C: 		// Cause we don't support it, so we don't check range of the value.
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsSamplePages, UintValue: $3.(uint64)}
// C: 		yylex.AppendError(yylex.Errorf("The STATS_SAMPLE_PAGES is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STATS_SAMPLE_PAGES table option");
YYERROR();
}
|	"STATS_SAMPLE_PAGES" EqOpt "DEFAULT"
	{

// C: 		// Parse it but will ignore it.
// C: 		// In MySQL, default value of STATS_SAMPLE_PAGES is 0.
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsSamplePages, Default: true}
// C: 		yylex.AppendError(yylex.Errorf("The STATS_SAMPLE_PAGES is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STATS_SAMPLE_PAGES table option");
YYERROR();
}
|	"STATS_BUCKETS" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsBuckets, UintValue: $3.(uint64)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: STATS_BUCKETS table option (TiDB-specific)");
YYERROR();
}
|	"STATS_TOPN" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsTopN, UintValue: $3.(uint64)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: STATS_TOPN table option (TiDB-specific)");
YYERROR();
}
|	"STATS_SAMPLE_RATE" EqOpt NumLiteral
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsSampleRate, Value: ast.NewValueExpr($3, "", "")}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: STATS_SAMPLE_RATE table option (TiDB-specific)");
YYERROR();
}
|	"STATS_COL_CHOICE" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsColsChoice, StrValue: $3}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: STATS_COL_CHOICE table option (TiDB-specific)");
YYERROR();
}
|	"STATS_COL_LIST" EqOpt stringLit
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStatsColList, StrValue: $3}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: STATS_COL_LIST table option (TiDB-specific)");
YYERROR();
}
|	"SHARD_ROW_ID_BITS" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionShardRowID, UintValue: $3.(uint64)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: SHARD_ROW_ID_BITS table option (TiDB-specific)");
YYERROR();
}
|	"PRE_SPLIT_REGIONS" EqOpt LengthNum
	{

// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionPreSplitRegion, UintValue: $3.(uint64)}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: PRE_SPLIT_REGIONS table option (TiDB-specific)");
YYERROR();
}
|	"PACK_KEYS" EqOpt StatsPersistentVal
	{

// C: 		// Parse it but will ignore it.
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionPackKeys}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: PACK_KEYS table option");
YYERROR();
}
|	"STORAGE" "MEMORY"
	{

// C: 		// Parse it but will ignore it.
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStorageMedia, StrValue: "MEMORY"}
// C: 		yylex.AppendError(yylex.Errorf("The STORAGE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STORAGE MEMORY table option");
YYERROR();
}
|	"STORAGE" "DISK"
	{

// C: 		// Parse it but will ignore it.
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionStorageMedia, StrValue: "DISK"}
// C: 		yylex.AppendError(yylex.Errorf("The STORAGE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: STORAGE DISK table option");
YYERROR();
}
|	"SECONDARY_ENGINE" EqOpt "NULL"
	{

// C: 		// Parse it but will ignore it
// C: 		// See https://github.com/mysql/mysql-server/blob/8.0/sql/sql_yacc.yy#L5977-L5984
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionSecondaryEngineNull}
// C: 		yylex.AppendError(yylex.Errorf("The SECONDARY_ENGINE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: SECONDARY_ENGINE table option");
YYERROR();
}
|	"SECONDARY_ENGINE" EqOpt StringName
	{

// C: 		// Parse it but will ignore it
// C: 		// See https://github.com/mysql/mysql-server/blob/8.0/sql/sql_yacc.yy#L5977-L5984
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionSecondaryEngine, StrValue: $3}
// C: 		yylex.AppendError(yylex.Errorf("The SECONDARY_ENGINE clause is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: SECONDARY_ENGINE table option");
YYERROR();
}
|	"UNION" EqOpt '(' TableNameListOpt ')'
	{

// C: 		// Parse it but will ignore it
// C: 		$$ = &ast.TableOption{
// C: 			Tp:         ast.TableOptionUnion,
// C: 			TableNames: $4.([]*ast.TableName),
// C: 		}
// C: 		yylex.AppendError(yylex.Errorf("The UNION option is parsed but ignored by all storage engines."))
// C: 		parser.lastErrorAsWarn()

// 片 41：MERGE 表 `UNION = (t1, t2)` 表选项直译（`TableOptionType::Union`）。
let v_tou_tables = match yyframe[(4) - 1].take_table_names() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: UNION table option names");
        YYERROR();
        Vec::new()
    }
};
$$ = ast::Item::TableOption(ast::TableOption {
    tp: ast::TableOptionType::Union,
    table_names: v_tou_tables,
    str_value: String::new(),
    uint_value: 0,
    bool_value: false,
    default: false,
    offset: @1.first,
});
}
|	"ENCRYPTION" EqOpt EncryptionOpt
	{

// C: 		// Parse it but will ignore it
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionEncryption, StrValue: $3}

// 第十九片：该表选项不进本片 AST——显式拒绝（不静默丢选项）。
yyerror(&@1, "unsupported: ENCRYPTION table option");
YYERROR();
}
|	"TTL" EqOpt Identifier '+' "INTERVAL" Literal TimeUnit
	{

// C: 		$$ = &ast.TableOption{
// C: 			Tp:            ast.TableOptionTTL,
// C: 			ColumnName:    &ast.ColumnName{Name: model.NewCIStr($3)},
// C: 			Value:         ast.NewValueExpr($6, parser.charset, parser.collation),
// C: 			TimeUnitValue: &ast.TimeUnitExpr{Unit: $7.(ast.TimeUnitType)},
// C: 		}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: TTL table option (TiDB-specific)");
YYERROR();
}
|	"TTL_ENABLE" EqOpt stringLit
	{

// C: 		onOrOff := strings.ToLower($3)
// C: 		if onOrOff == "on" {
// C: 			$$ = &ast.TableOption{Tp: ast.TableOptionTTLEnable, BoolValue: true}
// C: 		} else if onOrOff == "off" {
// C: 			$$ = &ast.TableOption{Tp: ast.TableOptionTTLEnable, BoolValue: false}
// C: 		} else {
// C: 			yylex.AppendError(yylex.Errorf("The TTL_ENABLE option has to be set 'ON' or 'OFF'"))
// C: 			return 1
// C: 		}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: TTL_ENABLE table option (TiDB-specific)");
YYERROR();
}
|	"TTL_JOB_INTERVAL" EqOpt stringLit
	{

// C: 		_, err := duration.ParseDuration($3)
// C: 		if err != nil {
// C: 			yylex.AppendError(yylex.Errorf("The TTL_JOB_INTERVAL option is not a valid duration: %s", err.Error()))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.TableOption{Tp: ast.TableOptionTTLJobInterval, StrValue: $3}

// 第十九片：TiDB 专有表选项——显式拒绝（MySQL 无该语法）。
yyerror(&@1, "unsupported: TTL_JOB_INTERVAL table option (TiDB-specific)");
YYERROR();
}

ForceOpt:
	/* empty */
	{

// C: 		$$ = false

// 第十九片：未写 FORCE（存在性标记）。
$$ = ast::Item::Bool(false);
}
|	"FORCE"
	{

// C: 		$$ = true

// 第十九片：`FORCE` 前缀（TiDB 专有；消费臂显式拒绝）。
$$ = ast::Item::Bool(true);
}

StatsPersistentVal:
	"DEFAULT"
	{}
|	LengthNum
	{}

CreateTableOptionListOpt:
	/* empty */ %prec lowerThanCreateTableSelect
	{

// C: 		$$ = []*ast.TableOption{}

$$ = ast::Item::TableOptions(Vec::new());
}
|	TableOptionList %prec lowerThanComma

TableOptionList:
	TableOption
	{

// C: 		$$ = []*ast.TableOption{$1.(*ast.TableOption)}

let v_opt_item: ast::Item = $1;
$$ = match v_opt_item {
    ast::Item::TableOption(o) => ast::Item::TableOptions(vec![o]),
    _ => {
        yyerror(&@1, "unsupported: table option");
        YYERROR();
        ast::Item::TableOptions(Vec::new())
    }
};
}
|	TableOptionList TableOption
	{

// C: 		$$ = append($1.([]*ast.TableOption), $2.(*ast.TableOption))

let mut v_list = match yyframe[(1) - 1].take_table_options() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_opt_item: ast::Item = $2;
match v_opt_item {
    ast::Item::TableOption(o) => v_list.push(o),
    _ => {
        yyerror(&@2, "unsupported: table option");
        YYERROR();
    }
}
$$ = ast::Item::TableOptions(v_list);
}
|	TableOptionList ',' TableOption
	{

// C: 		$$ = append($1.([]*ast.TableOption), $3.(*ast.TableOption))

let mut v_list = match yyframe[(1) - 1].take_table_options() {
    Some(l) => l,
    None => {
        yyerror(&@1, "unsupported: alter table specification list");
        YYERROR();
        Vec::new()
    }
};
let v_opt_item: ast::Item = $3;
match v_opt_item {
    ast::Item::TableOption(o) => v_list.push(o),
    _ => {
        yyerror(&@3, "unsupported: table option");
        YYERROR();
    }
}
$$ = ast::Item::TableOptions(v_list);
}

OptTable:
	{}
|	"TABLE"

CheckTableStmt:
	"CHECK" TableOrTables TableNameList CheckTableOptionList
	{

// 片 40：MySQL 26.10 `CHECK TABLE|TABLES tbl [, tbl] [QUICK|FAST|MEDIUM|
// EXTENDED|CHANGED|FOR UPGRADE …]`（TiDB v8.5 无对应产生式；探针确认
// 选项为空格分隔重复列表，逗号分隔选项为 1064）。
let v_tables = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TableNames(t) => t,
    _ => { yyerror(&@3, "unsupported: CHECK TABLE names"); YYERROR(); Vec::new() }
};
let v_options = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::CheckTableOptions(o) => o,
    _ => { yyerror(&@4, "unsupported: CHECK TABLE options"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::CheckTable(Box::new(ast::CheckTableStmt {
    tables: v_tables,
    options: v_options,
    offset: @1.first,
}));
}

CheckTableOptionList:
	{
(yyval).item = ast::Item::CheckTableOptions(Vec::new());
}
|	CheckTableOptionList CheckTableOption
	{
let mut v_options = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::CheckTableOptions(o) => o,
    _ => { yyerror(&@1, "unsupported: CHECK TABLE options"); YYERROR(); Vec::new() }
};
let v_opt = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::CheckTableOption(o) => o,
    _ => { yyerror(&@2, "unsupported: CHECK TABLE option"); YYERROR(); ast::CheckTableOption::Quick }
};
v_options.push(v_opt);
(yyval).item = ast::Item::CheckTableOptions(v_options);
}

CheckTableOption:
	"QUICK"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::Quick);
}
|	"FAST"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::Fast);
}
|	"MEDIUM"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::Medium);
}
|	"EXTENDED"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::Extended);
}
|	"CHANGED"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::Changed);
}
|	"FOR" "UPGRADE"
	{
(yyval).item = ast::Item::CheckTableOption(ast::CheckTableOption::ForUpgrade);
}

TruncateTableStmt:
	"TRUNCATE" OptTable TableName
	{

// C: 		$$ = &ast.TruncateTableStmt{Table: $3.(*ast.TableName)}

let v_tbl = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TableName(t) => t,
    _ => { yyerror(&@3, "unsupported: TRUNCATE table"); YYERROR(); ast::TableName::default() }
};
(yyval).statement = ast::Statement::TruncateTable(Box::new(ast::TruncateTableStmt {
    table: v_tbl,
    offset: @1.first,
}));
}

RowFormat:
	"ROW_FORMAT" EqOpt "DEFAULT"
	{

// C: 		$$ = ast.RowFormatDefault

// 第十九片：`ROW_FORMAT = DEFAULT`（上游 uint64 常量 0）。
$$ = ast::Item::Int(0);
}
|	"ROW_FORMAT" EqOpt "DYNAMIC"
	{

// C: 		$$ = ast.RowFormatDynamic

// 第十九片：`ROW_FORMAT = DYNAMIC`（常量 1）。
$$ = ast::Item::Int(1);
}
|	"ROW_FORMAT" EqOpt "FIXED"
	{

// C: 		$$ = ast.RowFormatFixed

// 第十九片：`ROW_FORMAT = FIXED`（常量 2）。
$$ = ast::Item::Int(2);
}
|	"ROW_FORMAT" EqOpt "COMPRESSED"
	{

// C: 		$$ = ast.RowFormatCompressed

// 第十九片：`ROW_FORMAT = COMPRESSED`（常量 3）。
$$ = ast::Item::Int(3);
}
|	"ROW_FORMAT" EqOpt "REDUNDANT"
	{

// C: 		$$ = ast.RowFormatRedundant

// 第十九片：`ROW_FORMAT = REDUNDANT`（常量 4）。
$$ = ast::Item::Int(4);
}
|	"ROW_FORMAT" EqOpt "COMPACT"
	{

// C: 		$$ = ast.RowFormatCompact

// 第十九片：`ROW_FORMAT = COMPACT`（常量 5）。
$$ = ast::Item::Int(5);
}
|	"ROW_FORMAT" EqOpt "TOKUDB_DEFAULT"
	{

// C: 		$$ = ast.TokuDBRowFormatDefault

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_FAST"
	{

// C: 		$$ = ast.TokuDBRowFormatFast

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_SMALL"
	{

// C: 		$$ = ast.TokuDBRowFormatSmall

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_ZLIB"
	{

// C: 		$$ = ast.TokuDBRowFormatZlib

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_ZSTD"
	{

// C: 		$$ = ast.TokuDBRowFormatZstd

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_QUICKLZ"
	{

// C: 		$$ = ast.TokuDBRowFormatQuickLZ

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_LZMA"
	{

// C: 		$$ = ast.TokuDBRowFormatLzma

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_SNAPPY"
	{

// C: 		$$ = ast.TokuDBRowFormatSnappy

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ROW_FORMAT" EqOpt "TOKUDB_UNCOMPRESSED"
	{

// C: 		$$ = ast.TokuDBRowFormatUncompressed

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*************************************Type Begin***************************************/
Type:
	NumericType
|	StringType
|	DateAndTimeType
|	GeometryType

GeometryType:
	"GEOMETRY" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::Geometry, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"POINT" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::Point, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"LINESTRING" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::LineString, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"POLYGON" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::Polygon, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"MULTIPOINT" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::MultiPoint, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"MULTILINESTRING" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::MultiLineString, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"MULTIPOLYGON" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::MultiPolygon, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }
|	"GEOMETRYCOLLECTION" { $$ = ast::Item::FieldType(ast::FieldType { tp: ast::FieldTypeTp::GeometryCollection, flen: -1, decimal: -1, unsigned: false, zerofill: false, binary: false, charset: String::new(), collate: String::new(), offset: @1.first, ..ast::FieldType::default() }); }

NumericType:
	IntegerType OptFieldLen FieldOpts
	{

// C: 		// TODO: check flen 0
// C: 		tp := types.NewFieldType($1.(byte))
// C: 		tp.SetFlen($2.(int))
// C: 		for _, o := range $3.([]*ast.TypeOpt) {
// C: 			if o.IsUnsigned {
// C: 				tp.AddFlag(mysql.UnsignedFlag)
// C: 			}
// C: 			if o.IsZerofill {
// C: 				tp.AddFlag(mysql.ZerofillFlag)
// C: 			}
// C: 		}
// C: 		$$ = tp

let v_tp = match yyframe[(1) - 1].take_type_tp() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldTypeTp::Long
    }
};
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_opts: ast::Item = $3;
let (v_unsigned, v_zerofill) = match v_opts.type_opt_flags() {
    Some((u, z)) => (u, z),
    None => {
        yyerror(&@3, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        (false, false)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_tp,
    flen: v_len,
    decimal: -1,
    unsigned: v_unsigned,
    zerofill: v_zerofill,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	BooleanType FieldOpts
	{

// C: 		// TODO: check flen 0
// C: 		tp := types.NewFieldType($1.(byte))
// C: 		tp.SetFlen(1)
// C: 		for _, o := range $2.([]*ast.TypeOpt) {
// C: 			if o.IsUnsigned {
// C: 				tp.AddFlag(mysql.UnsignedFlag)
// C: 			}
// C: 			if o.IsZerofill {
// C: 				tp.AddFlag(mysql.ZerofillFlag)
// C: 			}
// C: 		}
// C: 		$$ = tp

let v_tp = match yyframe[(1) - 1].take_type_tp() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldTypeTp::Tiny
    }
};
let v_opts: ast::Item = $2;
let (v_unsigned, v_zerofill) = match v_opts.type_opt_flags() {
    Some((u, z)) => (u, z),
    None => {
        yyerror(&@2, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        (false, false)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_tp,
    flen: 1,
    decimal: -1,
    unsigned: v_unsigned,
    zerofill: v_zerofill,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	FixedPointType FloatOpt FieldOpts
	{

// C: 		fopt := $2.(*ast.FloatOpt)
// C: 		tp := types.NewFieldType($1.(byte))
// C: 		tp.SetFlen(fopt.Flen)
// C: 		tp.SetDecimal(fopt.Decimal)
// C: 		for _, o := range $3.([]*ast.TypeOpt) {
// C: 			if o.IsUnsigned {
// C: 				tp.AddFlag(mysql.UnsignedFlag)
// C: 			}
// C: 			if o.IsZerofill {
// C: 				tp.AddFlag(mysql.ZerofillFlag)
// C: 			}
// C: 		}
// C: 		$$ = tp

let v_tp = match yyframe[(1) - 1].take_type_tp() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldTypeTp::NewDecimal
    }
};
let v_fopt_item: ast::Item = $2;
let (v_flen, v_dec) = match v_fopt_item {
    ast::Item::FloatOpt { flen, decimal } => (flen, decimal),
    _ => {
        yyerror(&@2, "unsupported: float option");
        YYERROR();
        (-1, -1)
    }
};
let v_opts: ast::Item = $3;
let (v_unsigned, v_zerofill) = match v_opts.type_opt_flags() {
    Some((u, z)) => (u, z),
    None => {
        yyerror(&@3, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        (false, false)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_tp,
    flen: v_flen,
    decimal: v_dec,
    unsigned: v_unsigned,
    zerofill: v_zerofill,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	FloatingPointType FloatOpt FieldOpts
	{

// C: 		fopt := $2.(*ast.FloatOpt)
// C: 		tp := types.NewFieldType($1.(byte))
// C: 		// check for a double(10) for syntax error
// C: 		if tp.GetType() == mysql.TypeDouble && parser.strictDoubleFieldType {
// C: 			if fopt.Flen != types.UnspecifiedLength && fopt.Decimal == types.UnspecifiedLength {
// C: 				yylex.AppendError(ErrSyntax)
// C: 				return 1
// C: 			}
// C: 		}
// C: 		tp.SetFlen(fopt.Flen)
// C: 		if tp.GetType() == mysql.TypeFloat && fopt.Decimal == types.UnspecifiedLength && tp.GetFlen() <= mysql.MaxDoublePrecisionLength {
// C: 			if tp.GetFlen() > mysql.MaxFloatPrecisionLength {
// C: 				tp.SetType(mysql.TypeDouble)
// C: 			}
// C: 			tp.SetFlen(types.UnspecifiedLength)
// C: 		}
// C: 		tp.SetDecimal(fopt.Decimal)
// C: 		for _, o := range $3.([]*ast.TypeOpt) {
// C: 			if o.IsUnsigned {
// C: 				tp.AddFlag(mysql.UnsignedFlag)
// C: 			}
// C: 			if o.IsZerofill {
// C: 				tp.AddFlag(mysql.ZerofillFlag)
// C: 			}
// C: 		}
// C: 		$$ = tp

// DDL 类型片：FLOAT/DOUBLE/REAL + FloatOpt。上游对 `FLOAT(p)`（无小数位
// 且 p <= MaxDoublePrecisionLength）把 flen 归一为 UnspecifiedLength，并在
// p > MaxFloatPrecisionLength 时改判 `TypeDouble`；这里照搬
// （MaxFloatPrecisionLength = 24，MaxDoublePrecisionLength = 53）。
let mut v_tp = match yyframe[(1) - 1].take_type_tp() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldTypeTp::Double
    }
};
let v_fopt_item: ast::Item = $2;
let (v_fopt_flen, v_fopt_dec) = match v_fopt_item {
    ast::Item::FloatOpt { flen, decimal } => (flen, decimal),
    _ => {
        yyerror(&@2, "unsupported: float option");
        YYERROR();
        (-1, -1)
    }
};
let mut v_flen = v_fopt_flen;
if v_tp == ast::FieldTypeTp::Float && v_fopt_dec == -1 && v_flen <= 53 {
    if v_flen > 24 {
        v_tp = ast::FieldTypeTp::Double;
    }
    v_flen = -1;
}
let v_opts: ast::Item = $3;
let (v_unsigned, v_zerofill) = match v_opts.type_opt_flags() {
    Some((u, z)) => (u, z),
    None => {
        yyerror(&@3, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        (false, false)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_tp,
    flen: v_flen,
    decimal: v_fopt_dec,
    unsigned: v_unsigned,
    zerofill: v_zerofill,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	BitValueType OptFieldLen
	{

// C: 		tp := types.NewFieldType($1.(byte))
// C: 		tp.SetFlen($2.(int))
// C: 		if tp.GetFlen() == types.UnspecifiedLength {
// C: 			tp.SetFlen(1)
// C: 		}
// C: 		$$ = tp

// 片 38：`BIT[(n)]`（未指定长度归一为 flen=1，与上游一致）。
let v_bit_tp = match yyframe[(1) - 1].take_type_tp() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: BIT type");
        YYERROR();
        ast::FieldTypeTp::Bit
    }
};
let mut v_bit_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: field length");
        YYERROR();
        -1
    }
};
if v_bit_len == -1 {
    v_bit_len = 1;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: v_bit_tp,
    flen: v_bit_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    elems: Vec::new(),
    long_varchar: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
});
}

IntegerType:
	"TINYINT"
	{

// C: 		$$ = mysql.TypeTiny

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Tiny);
}
|	"SMALLINT"
	{

// C: 		$$ = mysql.TypeShort

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Short);
}
|	"MEDIUMINT"
	{

// C: 		$$ = mysql.TypeInt24

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Int24);
}
|	"MIDDLEINT"
	{

// C: 		$$ = mysql.TypeInt24

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Int24);
}
|	"INT"
	{

// C: 		$$ = mysql.TypeLong

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Long);
}
|	"INT1"
	{

// C: 		$$ = mysql.TypeTiny

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Tiny);
}
|	"INT2"
	{

// C: 		$$ = mysql.TypeShort

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Short);
}
|	"INT3"
	{

// C: 		$$ = mysql.TypeInt24

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Int24);
}
|	"INT4"
	{

// C: 		$$ = mysql.TypeLong

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Long);
}
|	"INT8"
	{

// C: 		$$ = mysql.TypeLonglong

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Longlong);
}
|	"INTEGER"
	{

// C: 		$$ = mysql.TypeLong

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Long);
}
|	"BIGINT"
	{

// C: 		$$ = mysql.TypeLonglong

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Longlong);
}

BooleanType:
	"BOOL"
	{

// C: 		$$ = mysql.TypeTiny

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Tiny);
}
|	"BOOLEAN"
	{

// C: 		$$ = mysql.TypeTiny

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Tiny);
}

OptInteger:
	{}
|	"INTEGER"
|	"INT"

FixedPointType:
	"DECIMAL"
	{

// C: 		$$ = mysql.TypeNewDecimal

$$ = ast::Item::TypeTp(ast::FieldTypeTp::NewDecimal);
}
|	"NUMERIC"
	{

// C: 		$$ = mysql.TypeNewDecimal

$$ = ast::Item::TypeTp(ast::FieldTypeTp::NewDecimal);
}
|	"FIXED"
	{

// C: 		$$ = mysql.TypeNewDecimal

$$ = ast::Item::TypeTp(ast::FieldTypeTp::NewDecimal);
}

FloatingPointType:
	"FLOAT"
	{

// C: 		$$ = mysql.TypeFloat

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Float);
}
|	"REAL"
	{

// C: 		if parser.lexer.GetSQLMode().HasRealAsFloatMode() {
// C: 			$$ = mysql.TypeFloat
// C: 		} else {
// C: 			$$ = mysql.TypeDouble
// C: 		}

// 本片不实现 sql_mode：按 MySQL 默认（非 REAL_AS_FLOAT）取 TypeDouble。
$$ = ast::Item::TypeTp(ast::FieldTypeTp::Double);
}
|	"DOUBLE"
	{

// C: 		$$ = mysql.TypeDouble

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Double);
}
|	"DOUBLE" "PRECISION"
	{

// C: 		$$ = mysql.TypeDouble

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Double);
}
|	"FLOAT4"
	{

// C: 		$$ = mysql.TypeFloat

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Float);
}
|	"FLOAT8"
	{

// C: 		$$ = mysql.TypeDouble

$$ = ast::Item::TypeTp(ast::FieldTypeTp::Double);
}

BitValueType:
	"BIT"
	{

// C: 		$$ = mysql.TypeBit

// 片 38：`BIT[(n)]` 列类型（`mysql.TypeBit`；默认 flen=1 在消费臂补齐）。
$$ = ast::Item::TypeTp(ast::FieldTypeTp::Bit);
}

StringType:
	Char FieldLen OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// DDL 类型片：`CHAR(n)`。第十九片转正 `CHAR(n) BINARY` 短形态
// （`OptBinary` 的 `BINARY` 臂 → `AddFlag(mysql.BinaryFlag)` → 本片
// `FieldType.binary`）；带 `CHARACTER SET/CHARSET` 的形态（OptBinary 载荷
// 为 `Item::Str`）仍显式拒绝——FieldType 不收 charset 载荷。
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_opt: ast::Item = $3;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::String,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_ob.binary,
    charset: v_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	Char OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetCharset($2.(*ast.OptBinary).Charset)
// C: 		if $2.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 第十九片：`CHAR`（无长度）转正 `CHAR BINARY` 短形态（同 `CHAR(n)
// BINARY`：`AddFlag(mysql.BinaryFlag)` → `FieldType.binary`，canonical
// 归一为 `BINARY`）；charset 载荷仍显式拒绝。
let v_opt: ast::Item = $2;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@2, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::String,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_ob.binary,
    charset: v_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	NChar FieldLen OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 第十九片：`NCHAR(n)` / `NCHAR(n) BINARY` 直译（NATIONAL CHAR 短拼写，
// 上游同 `CHAR(n)` 走 TypeString + BinaryFlag；canonical 归一
// `BINARY(n)`/`CHAR(n)`）；charset 载荷显式拒绝。
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_opt: ast::Item = $3;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::String,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_ob.binary,
    charset: v_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	NChar OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetCharset($2.(*ast.OptBinary).Charset)
// C: 		if $2.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 第十九片：`NCHAR` / `NCHAR BINARY` 直译（同 `CHAR` 无长度臂；
// canonical 归一 `BINARY`/`CHAR`）；charset 载荷显式拒绝。
let v_opt: ast::Item = $2;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@2, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::String,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_ob.binary,
    charset: v_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	Varchar FieldLen OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeVarchar)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_opt: ast::Item = $3;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Varchar,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_ob.binary,
    charset: v_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	NVarchar FieldLen OptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeVarchar)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 片 41：`NATIONAL VARCHAR(n)` / `NVARCHAR(n)` 补直译（同 Varchar）。
let v_nv_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
let v_nv_opt: ast::Item = $3;
let v_nv_ob = match v_nv_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Varchar,
    flen: v_nv_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_nv_ob.binary,
    charset: v_nv_ob.charset,
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"BINARY" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeString)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CharsetBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// DDL 类型片：`BINARY[(n)]`（TypeString + BinaryFlag；无长度时 flen
// UnspecifiedLength）。canonical 依 `binary` 输出 `BINARY`/`BINARY(n)`。
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::String,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"VARBINARY" FieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeVarchar)
// C: 		tp.SetFlen($2.(int))
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CharsetBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// DDL 类型片：`VARBINARY(n)`（TypeVarchar + BinaryFlag）。
let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Varchar,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	BlobType
	{

// C: 		tp := $1.(*types.FieldType)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CharsetBin)
// C: 		tp.AddFlag(mysql.BinaryFlag)
// C: 		$$ = tp

// DDL 类型片：BLOB 族（BlobType 已置 binary=true，这里再确认 BinaryFlag）。
let mut v_tp = match yyframe[(1) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldType::default()
    }
};
v_tp.binary = true;
$$ = ast::Item::FieldType(v_tp);
}
|	TextType OptCharsetWithOptBinary
	{

// C: 		tp := $1.(*types.FieldType)
// C: 		tp.SetCharset($2.(*ast.OptBinary).Charset)
// C: 		if $2.(*ast.OptBinary).Charset == charset.CharsetBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 			tp.SetCollate(charset.CollationBin)
// C: 		}
// C: 		if $2.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

let v_tp = match yyframe[(1) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@1, "unsupported: integer type");
        YYERROR();
        ast::FieldType::default()
    }
};
let v_opt: ast::Item = $2;
let v_ob = match v_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@2, "unsupported: charset/binary type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
let mut v_tp = v_tp;
v_tp.charset = v_ob.charset;
if v_ob.binary {
    v_tp.binary = true;
}
$$ = ast::Item::FieldType(v_tp);
}
|	"ENUM" '(' TextStringList ')' OptCharsetWithOptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeEnum)
// C: 		elems := $3.([]*ast.TextString)
// C: 		opt := $5.(*ast.OptBinary)
// C: 		tp.SetElems(make([]string, len(elems)))
// C: 		fieldLen := -1 // enum_flen = max(ele_flen)
// C: 		for i, e := range elems {
// C: 			trimmed := strings.TrimRight(e.Value, " ")
// C: 			tp.SetElemWithIsBinaryLit(i, trimmed, e.IsBinaryLiteral)
// C: 			if len(trimmed) > fieldLen {
// C: 				fieldLen = len(trimmed)
// C: 			}
// C: 		}
// C: 		tp.SetFlen(fieldLen)
// C: 		tp.SetCharset(opt.Charset)
// C: 		if opt.IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 片 38：`ENUM('a', 'b', …)` 直译（元素去尾部空格、flen = 最长元素
// 字节长；charset 载荷仍显式拒绝，BINARY 置 binary 标志）。
let v_enum_elems = match yyframe[(3) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: ENUM element list");
        YYERROR();
        Vec::new()
    }
};
let v_enum_opt: ast::Item = $5;
let v_enum_ob = match v_enum_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@5, "unsupported: charset type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
let mut v_enum_flen: i64 = -1;
let mut v_enum_trimmed: Vec<String> = Vec::new();
for v_e in v_enum_elems {
    let v_t = v_e.trim_end_matches(' ').to_string();
    let v_l = v_t.len() as i64;
    if v_l > v_enum_flen {
        v_enum_flen = v_l;
    }
    v_enum_trimmed.push(v_t);
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Enum,
    flen: v_enum_flen,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_enum_ob.binary,
    elems: v_enum_trimmed,
    long_varchar: false,
    charset: v_enum_ob.charset,
    collate: String::new(),
    offset: @1.first,
});
}
|	"SET" '(' TextStringList ')' OptCharsetWithOptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeSet)
// C: 		elems := $3.([]*ast.TextString)
// C: 		opt := $5.(*ast.OptBinary)
// C: 		tp.SetElems(make([]string, len(elems)))
// C: 		fieldLen := len(elems) - 1 // set_flen = sum(ele_flen) + number_of_ele - 1
// C: 		for i, e := range elems {
// C: 			trimmed := strings.TrimRight(e.Value, " ")
// C: 			tp.SetElemWithIsBinaryLit(i, trimmed, e.IsBinaryLiteral)
// C: 			fieldLen += len(trimmed)
// C: 		}
// C: 		tp.SetFlen(fieldLen)
// C: 		tp.SetCharset(opt.Charset)
// C: 		if opt.IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 片 38：`SET('a', 'b', …)` 直译（flen = 元素总长 + 元素数 - 1）。
let v_set_elems = match yyframe[(3) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@3, "unsupported: SET element list");
        YYERROR();
        Vec::new()
    }
};
let v_set_opt: ast::Item = $5;
let v_set_ob = match v_set_opt {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@5, "unsupported: charset type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
let mut v_set_flen: i64 = v_set_elems.len() as i64 - 1;
let mut v_set_trimmed: Vec<String> = Vec::new();
for v_e in v_set_elems {
    let v_t = v_e.trim_end_matches(' ').to_string();
    v_set_flen += v_t.len() as i64;
    v_set_trimmed.push(v_t);
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Set,
    flen: v_set_flen,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_set_ob.binary,
    elems: v_set_trimmed,
    long_varchar: false,
    charset: v_set_ob.charset,
    collate: String::new(),
    offset: @1.first,
});
}
|	"JSON"
	{

// C: 		tp := types.NewFieldType(mysql.TypeJSON)
// C: 		tp.SetDecimal(0)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// 片 38：`JSON` 列类型（TypeJSON，decimal=0，flen 未指定）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Json,
    flen: -1,
    decimal: 0,
    unsigned: false,
    zerofill: false,
    binary: false,
    elems: Vec::new(),
    long_varchar: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
});
}
|	"LONG" Varchar OptCharsetWithOptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeMediumBlob)
// C: 		tp.SetCharset($3.(*ast.OptBinary).Charset)
// C: 		if $3.(*ast.OptBinary).Charset == charset.CharsetBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 			tp.SetCollate(charset.CollationBin)
// C: 		}
// C: 		if $3.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 片 38：`LONG VARCHAR`（MySQL 同义 MEDIUMTEXT）；canonical 保留
// `LONG VARCHAR` 拼写（long_varchar 标记），charset 载荷仍显式拒绝。
let v_lv_item: ast::Item = $3;
let v_lv_ob = match v_lv_item {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@3, "unsupported: charset type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::MediumBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_lv_ob.binary,
    elems: Vec::new(),
    long_varchar: !v_lv_ob.binary,
    charset: v_lv_ob.charset,
    collate: String::new(),
    offset: @1.first,
});
}
|	"LONG" OptCharsetWithOptBinary
	{

// C: 		tp := types.NewFieldType(mysql.TypeMediumBlob)
// C: 		tp.SetCharset($2.(*ast.OptBinary).Charset)
// C: 		if $2.(*ast.OptBinary).Charset == charset.CharsetBin {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 			tp.SetCollate(charset.CollationBin)
// C: 		}
// C: 		if $2.(*ast.OptBinary).IsBinary {
// C: 			tp.AddFlag(mysql.BinaryFlag)
// C: 		}
// C: 		$$ = tp

// 片 38：`LONG`（MySQL 同义 MEDIUMTEXT；canonical 归一 MEDIUMTEXT）。
let v_long_item: ast::Item = $2;
let v_long_ob = match v_long_item {
    ast::Item::OptBinary(o) => o,
    _ => {
        yyerror(&@2, "unsupported: charset type option");
        YYERROR();
        ast::OptBinary::default()
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::MediumBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: v_long_ob.binary,
    elems: Vec::new(),
    long_varchar: false,
    charset: v_long_ob.charset,
    collate: String::new(),
    offset: @1.first,
});
}
|	"VECTOR" OptVectorElementType OptFieldLen
	{

// C: 		elementType := $2.(*ast.VectorElementType)
// C: 		if elementType.Tp != mysql.TypeFloat {
// C: 			yylex.AppendError(yylex.Errorf("Only VECTOR is supported for now"))
// C: 		}
// C: 		tp := types.NewFieldType(mysql.TypeTiDBVectorFloat32)
// C: 		tp.SetFlen($3.(int))
// C: 		tp.SetDecimal(0)
// C: 		tp.SetCharset(charset.CharsetBin)
// C: 		tp.SetCollate(charset.CollationBin)
// C: 		$$ = tp

// 片 38：`VECTOR[(n)]` 列类型（MySQL 26.10 接受；类型映射 TypeVector，
// decimal=0；CAST 目标 VECTOR 仍显式拒绝）。
let v_vec_len = match yyframe[(3) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@3, "unsupported: field length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Vector,
    flen: v_vec_len,
    decimal: 0,
    unsigned: false,
    zerofill: false,
    binary: false,
    elems: Vec::new(),
    long_varchar: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
});
}

Char:
	"CHARACTER"
|	"CHAR"

NChar:
	"NCHAR"
|	"NATIONAL" "CHARACTER"
|	"NATIONAL" "CHAR"

Varchar:
	"CHARACTER" "VARYING"
|	"CHAR" "VARYING"
|	"VARCHAR"
|	"VARCHARACTER"

NVarchar:
	"NATIONAL" "VARCHAR"
|	"NATIONAL" "VARCHARACTER"
|	"NVARCHAR"
|	"NCHAR" "VARCHAR"
|	"NCHAR" "VARCHARACTER"
|	"NATIONAL" "CHARACTER" "VARYING"
|	"NATIONAL" "CHAR" "VARYING"
|	"NCHAR" "VARYING"

Year:
	"YEAR"
|	"SQL_TSI_YEAR"

BlobType:
	"TINYBLOB"
	{

// C: 		tp := types.NewFieldType(mysql.TypeTinyBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::TinyBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"BLOB" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeBlob)
// C: 		tp.SetFlen($2.(int))
// C: 		$$ = tp

let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Blob,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"MEDIUMBLOB"
	{

// C: 		tp := types.NewFieldType(mysql.TypeMediumBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::MediumBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"LONGBLOB"
	{

// C: 		tp := types.NewFieldType(mysql.TypeLongBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::LongBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"LONG" "VARBINARY"
	{

// C: 		tp := types.NewFieldType(mysql.TypeMediumBlob)
// C: 		$$ = tp

// 片 38：`LONG VARBINARY`（MySQL 同义 MEDIUMBLOB；canonical 归一
// MEDIUMBLOB）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::MediumBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: true,
    elems: Vec::new(),
    long_varchar: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
});
}

TextType:
	"TINYTEXT"
	{

// C: 		tp := types.NewFieldType(mysql.TypeTinyBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::TinyBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"TEXT" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeBlob)
// C: 		tp.SetFlen($2.(int))
// C: 		$$ = tp

let v_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: index part length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Blob,
    flen: v_len,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"MEDIUMTEXT"
	{

// C: 		tp := types.NewFieldType(mysql.TypeMediumBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::MediumBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"LONGTEXT"
	{

// C: 		tp := types.NewFieldType(mysql.TypeLongBlob)
// C: 		$$ = tp

$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::LongBlob,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}

OptCharsetWithOptBinary:
	OptBinary
|	"ASCII"
	{

// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: false,
// C: 			Charset:  charset.CharsetLatin1,
// C: 		}

$$ = ast::Item::OptBinary(ast::OptBinary { binary: false, charset: "latin1".to_string() });
}
|	"UNICODE"
	{

// C: 		cs, err := charset.GetCharsetInfo("ucs2")
// C: 		if err != nil {
// C: 			yylex.AppendError(ErrUnknownCharacterSet.GenWithStackByArgs("ucs2"))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: false,
// C: 			Charset:  cs.Name,
// C: 		}

$$ = ast::Item::OptBinary(ast::OptBinary { binary: false, charset: "ucs2".to_string() });
}
|	"BYTE"
	{

// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: false,
// C: 			Charset:  charset.CharsetBin,
// C: 		}

$$ = ast::Item::OptBinary(ast::OptBinary { binary: false, charset: "binary".to_string() });
}

DateAndTimeType:
	"DATE"
	{

// C: 		tp := types.NewFieldType(mysql.TypeDate)
// C: 		$$ = tp

// DDL 类型片：`DATE`（NewFieldType 的 flen/decimal 均为 UnspecifiedLength）。
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Date,
    flen: -1,
    decimal: -1,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"DATETIME" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeDatetime)
// C: 		tp.SetFlen(mysql.MaxDatetimeWidthNoFsp)
// C: 		tp.SetDecimal($2.(int))
// C: 		if tp.GetDecimal() > 0 {
// C: 			tp.SetFlen(tp.GetFlen() + 1 + tp.GetDecimal())
// C: 		}
// C: 		$$ = tp

// DDL 类型片：`DATETIME[(fsp)]`（MaxDatetimeWidthNoFsp = 19）。
let v_dt_dec = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let mut v_dt_flen: i64 = 19;
if v_dt_dec > 0 {
    v_dt_flen += 1 + v_dt_dec;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Datetime,
    flen: v_dt_flen,
    decimal: v_dt_dec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"TIMESTAMP" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeTimestamp)
// C: 		tp.SetFlen(mysql.MaxDatetimeWidthNoFsp)
// C: 		tp.SetDecimal($2.(int))
// C: 		if tp.GetDecimal() > 0 {
// C: 			tp.SetFlen(tp.GetFlen() + 1 + tp.GetDecimal())
// C: 		}
// C: 		$$ = tp

// DDL 类型片：`TIMESTAMP[(fsp)]`（MaxDatetimeWidthNoFsp = 19）。
let v_ts_dec = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: CAST target type length");
        YYERROR();
        -1
    }
};
let mut v_ts_flen: i64 = 19;
if v_ts_dec > 0 {
    v_ts_flen += 1 + v_ts_dec;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Timestamp,
    flen: v_ts_flen,
    decimal: v_ts_dec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	"TIME" OptFieldLen
	{

// C: 		tp := types.NewFieldType(mysql.TypeDuration)
// C: 		tp.SetFlen(mysql.MaxDurationWidthNoFsp)
// C: 		tp.SetDecimal($2.(int))
// C: 		if tp.GetDecimal() > 0 {
// C: 			tp.SetFlen(tp.GetFlen() + 1 + tp.GetDecimal())
// C: 		}
// C: 		$$ = tp

// DDL 类型片：`TIME[(fsp)]`（MaxDurationWidthNoFsp = 10）。
let v_tm_dec = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: field length");
        YYERROR();
        -1
    }
};
let mut v_tm_flen: i64 = 10;
if v_tm_dec > 0 {
    v_tm_flen += 1 + v_tm_dec;
}
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Duration,
    flen: v_tm_flen,
    decimal: v_tm_dec,
    unsigned: false,
    zerofill: false,
    binary: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
    ..ast::FieldType::default()
});
}
|	Year OptFieldLen FieldOpts
	{

// C: 		tp := types.NewFieldType(mysql.TypeYear)
// C: 		tp.SetFlen($2.(int))
// C: 		if tp.GetFlen() != types.UnspecifiedLength && tp.GetFlen() != 4 {
// C: 			yylex.AppendError(ErrInvalidYearColumnLength.GenWithStackByArgs())
// C: 			return -1
// C: 		}
// C: 		$$ = tp

// 片 38：`YEAR[(4)]` 直译（TypeYear；flen 保留 -1/4，canonical 重建；
// 长度语义校验（YEAR(2) 等）留给上层——MySQL 语法层接受、执行层报 1818）。
let v_year_len = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: field length");
        YYERROR();
        -1
    }
};
let v_year_opts: ast::Item = $3;
let (v_year_unsigned, v_year_zerofill) = match v_year_opts.type_opt_flags() {
    Some((u, z)) => (u, z),
    None => {
        yyerror(&@3, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        (false, false)
    }
};
$$ = ast::Item::FieldType(ast::FieldType {
    tp: ast::FieldTypeTp::Year,
    flen: v_year_len,
    decimal: -1,
    unsigned: v_year_unsigned,
    zerofill: v_year_zerofill,
    binary: false,
    elems: Vec::new(),
    long_varchar: false,
    charset: String::new(),
    collate: String::new(),
    offset: @1.first,
});
}

FieldLen:
	'(' LengthNum ')'
	{

// C: 		$$ = int($2.(uint64))

let v_len_item: ast::Item = $2;
$$ = match v_len_item {
    ast::Item::Int(n) => ast::Item::Int(n),
    _ => {
        yyerror(&@2, "unsupported: field length");
        YYERROR();
        ast::Item::Int(-1)
    }
};
}

OptFieldLen:
	{

// C: 		$$ = types.UnspecifiedLength

$$ = ast::Item::Int(-1);
}
|	FieldLen

FieldOpt:
	"UNSIGNED"
	{

// C: 		$$ = &ast.TypeOpt{IsUnsigned: true}

$$ = ast::Item::TypeOpts(vec![ast::TypeOpt { unsigned: true, zerofill: false }]);
}
|	"SIGNED"
	{

// C: 		$$ = &ast.TypeOpt{IsUnsigned: false}

// 上游只追加 `IsUnsigned: false` 的 TypeOpt（不撤销先前的 UNSIGNED）。
$$ = ast::Item::TypeOpts(vec![ast::TypeOpt { unsigned: false, zerofill: false }]);
}
|	"ZEROFILL"
	{

// C: 		$$ = &ast.TypeOpt{IsZerofill: true, IsUnsigned: true}

$$ = ast::Item::TypeOpts(vec![ast::TypeOpt { unsigned: true, zerofill: true }]);
}

FieldOpts:
	{

// C: 		$$ = []*ast.TypeOpt{}

$$ = ast::Item::Empty;
}
|	FieldOpts FieldOpt
	{

// C: 		$$ = append($1.([]*ast.TypeOpt), $2.(*ast.TypeOpt))

let v_opts_item: ast::Item = $1;
let mut v_opts = match v_opts_item {
    ast::Item::Empty => Vec::new(),
    ast::Item::TypeOpts(o) => o,
    _ => {
        yyerror(&@1, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
        Vec::new()
    }
};
let v_opt_item: ast::Item = $2;
match v_opt_item {
    ast::Item::TypeOpts(o) => v_opts.extend(o),
    _ => {
        yyerror(&@2, "unsupported: type option (UNSIGNED/SIGNED/ZEROFILL)");
        YYERROR();
    }
}
$$ = ast::Item::TypeOpts(v_opts);
}

FloatOpt:
	{

// C: 		$$ = &ast.FloatOpt{Flen: types.UnspecifiedLength, Decimal: types.UnspecifiedLength}

$$ = ast::Item::FloatOpt { flen: -1, decimal: -1 };
}
|	FieldLen
	{

// C: 		$$ = &ast.FloatOpt{Flen: $1.(int), Decimal: types.UnspecifiedLength}

let v_len = match yyframe[(1) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@1, "unsupported: LIMIT count");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FloatOpt { flen: v_len, decimal: -1 };
}
|	Precision

Precision:
	'(' LengthNum ',' LengthNum ')'
	{

// C: 		$$ = &ast.FloatOpt{Flen: int($2.(uint64)), Decimal: int($4.(uint64))}

let v_flen = match yyframe[(2) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@2, "unsupported: field length");
        YYERROR();
        -1
    }
};
let v_dec = match yyframe[(4) - 1].take_int() {
    Some(n) => n,
    None => {
        yyerror(&@4, "unsupported: decimal length");
        YYERROR();
        -1
    }
};
$$ = ast::Item::FloatOpt { flen: v_flen, decimal: v_dec };
}

OptBinMod:
	{

// C: 		$$ = false

$$ = ast::Item::Bool(false);
}
|	"BINARY"
	{

// C: 		$$ = true

$$ = ast::Item::Bool(true);
}

OptVectorElementType:
	{

// C: 		$$ = &ast.VectorElementType{
// C: 			Tp: mysql.TypeFloat,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'<' "FLOAT" '>'
	{

// C: 		$$ = &ast.VectorElementType{
// C: 			Tp: mysql.TypeFloat,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'<' "DOUBLE" '>'
	{

// C: 		$$ = &ast.VectorElementType{
// C: 			Tp: mysql.TypeDouble,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OptBinary:
	{

// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: false,
// C: 			Charset:  "",
// C: 		}

// 片 41：`OptBinary` 载荷改为 `Item::OptBinary{binary, charset}`，同时承接
// 列类型/CAST 目标的 `BINARY` 与 `CHARACTER SET` 选项。
$$ = ast::Item::OptBinary(ast::OptBinary { binary: false, charset: String::new() });
}
|	"BINARY" OptCharset
	{

// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: true,
// C: 			Charset:  $2,
// C: 		}

let v_ob_bin: bool = true;
let v_ob_bin_cs: String = $2;
$$ = ast::Item::OptBinary(ast::OptBinary { binary: v_ob_bin, charset: v_ob_bin_cs });
}
|	CharsetKw CharsetName OptBinMod
	{

// C: 		$$ = &ast.OptBinary{
// C: 			IsBinary: $3.(bool),
// C: 			Charset:  $2,
// C: 		}

let v_ob_cs: String = $2;
let v_ob_mod: ast::Item = $3;
let v_ob_is_bin = match v_ob_mod {
    ast::Item::Bool(b) => b,
    _ => {
        yyerror(&@3, "unsupported: BINARY type modifier");
        YYERROR();
        false
    }
};
$$ = ast::Item::OptBinary(ast::OptBinary { binary: v_ob_is_bin, charset: v_ob_cs });
}

OptCharset:
	{

// C: 		$$ = ""

$$ = String::new();
}
|	CharsetKw CharsetName
	{

// C: 		$$ = $2

let v_ocs_name: String = $2;
$$ = v_ocs_name;
}

CharsetKw:
	"CHARACTER" "SET"
|	"CHARSET"
|	"CHAR" "SET"

OptCollate:
	{

// C: 		$$ = ""

// 第十九片：未写 COLLATE（空串镜像，`<ident>` 标签）。
$$ = String::new();
}
|	"COLLATE" CollationName
	{

// C: 		$$ = $2

// 第十九片：`COLLATE name` 透传（`<ident>` 标签）。
let v_oc: String = $2;
$$ = v_oc;
}

StringList:
	stringLit
	{

// C: 		$$ = []string{$1}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	StringList ',' stringLit
	{

// C: 		$$ = append($1.([]string), $3)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

TextString:
	stringLit
	{

// C: 		$$ = &ast.TextString{Value: $1}

// 片 38：ENUM/SET 元素字符串（`TextString.IsBinaryLiteral` 不建模；
// 十六进制元素显式拒绝，不静默转字符串）。
let v_ts_str: String = $1;
$$ = ast::Item::Str(v_ts_str);
}
|	hexLit
	{

// C: 		$$ = &ast.TextString{Value: $1.(ast.BinaryLiteral).ToString(), IsBinaryLiteral: true}

// 片 38：ENUM/SET 的十六进制元素暂不建模 `IsBinaryLiteral`，显式拒绝。
yyerror(&@1, "unsupported: hex literal in ENUM/SET element");
YYERROR();
}
|	bitLit
	{

// C: 		$$ = &ast.TextString{Value: $1.(ast.BinaryLiteral).ToString(), IsBinaryLiteral: true}

// 片 38：位字面量词法层即拒绝（bit literal）；保留防御。
yyerror(&@1, "unsupported: bit literal in ENUM/SET element");
YYERROR();
}

TextStringList:
	TextString
	{

// C: 		$$ = []*ast.TextString{$1.(*ast.TextString)}

// 片 38：ENUM/SET 元素清单。
let v_ts_item: ast::Item = $1;
let v_ts_one = match v_ts_item {
    ast::Item::Str(s) => s,
    _ => {
        yyerror(&@1, "unsupported: ENUM/SET element");
        YYERROR();
        String::new()
    }
};
$$ = ast::Item::Strings(vec![v_ts_one]);
}
|	TextStringList ',' TextString
	{

// C: 		$$ = append($1.([]*ast.TextString), $3.(*ast.TextString))

// 片 38：追加元素。
let mut v_ts_list = match yyframe[(1) - 1].take_strings() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: ENUM/SET element list");
        YYERROR();
        Vec::new()
    }
};
let v_ts_item2: ast::Item = $3;
match v_ts_item2 {
    ast::Item::Str(s) => v_ts_list.push(s),
    _ => {
        yyerror(&@3, "unsupported: ENUM/SET element");
        YYERROR();
    }
}
$$ = ast::Item::Strings(v_ts_list);
}

StringName:
	stringLit
|	Identifier

StringNameOrBRIEOptionKeyword:
	StringName
|	"IGNORE"
|	"REPLACE"

/***********************************************************************************
 * Update Statement
 * See https://dev.mysql.com/doc/refman/5.7/en/update.html
 ***********************************************************************************/
UpdateStmt:
	UpdateStmtNoWith
|	WithClause UpdateStmtNoWith
	{

// C: 		u := $2.(*ast.UpdateStmt)
// C: 		u.With = $1.(*ast.WithClause)
// C: 		$$ = u

let v_with_item: ast::Item = $1;
let v_with = match v_with_item {
    ast::Item::WithClause(w) => w,
    _ => {
        yyerror(&@1, "unsupported: WITH clause");
        YYERROR();
        ast::WithClause::default()
    }
};
let v_stmt: ast::Statement = $2;
match v_stmt {
    ast::Statement::Update(mut v_upd) => {
        v_upd.with = Some(v_with);
        (yyval).statement = ast::Statement::Update(v_upd);
    }
    _ => {
        yyerror(&@2, "unsupported: update statement");
        YYERROR();
    }
}
}

UpdateStmtNoWith:
	"UPDATE" TableOptimizerHintsOpt PriorityOpt IgnoreOptional TableRef "SET" AssignmentList WhereClauseOptional OrderByOptional LimitClause
	{

// C: 		var refs *ast.Join
// C: 		if x, ok := $5.(*ast.Join); ok {
// C: 			refs = x
// C: 		} else {
// C: 			refs = &ast.Join{Left: $5.(ast.ResultSetNode)}
// C: 		}
// C: 		st := &ast.UpdateStmt{
// C: 			Priority:  $3.(mysql.PriorityEnum),
// C: 			TableRefs: &ast.TableRefsClause{TableRefs: refs},
// C: 			List:      $7.([]*ast.Assignment),
// C: 			IgnoreErr: $4.(bool),
// C: 		}
// C: 		if $2 != nil {
// C: 			st.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		if $8 != nil {
// C: 			st.Where = $8.(ast.ExprNode)
// C: 		}
// C: 		if $9 != nil {
// C: 			st.Order = $9.(*ast.OrderByClause)
// C: 		}
// C: 		if $10 != nil {
// C: 			st.Limit = $10.(*ast.Limit)
// C: 		}
// C: 		$$ = st

// DML 扩展片：单表 `UPDATE [IGNORE] tbl SET … [WHERE …] [ORDER BY …]
// [LIMIT n]`。hint 的非空形态已在各自规则里显式拒绝，这里再做防御性校验。
// DML/查询杂项片起 `TableRef` 为 `*ast.Join` 的形态（连接/逗号表引用 +
// ORDER/LIMIT）也直译，不再拒绝。DDL 剩余片起 `$3` priority 直译
// （`UpdateStmt.priority`）。
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: UPDATE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority | ast::Priority::DelayedPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 UPDATE 只接受 LOW_PRIORITY
    // （HIGH_PRIORITY/DELAYED 为 1064）。
    yyerror(&@3, "syntax error: UPDATE only supports LOW_PRIORITY (not HIGH_PRIORITY/DELAYED)");
    YYERROR();
}
let v_ignore = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: INSERT IGNORE");
        YYERROR();
        false
    }
};
let v_order_item: ast::Item = $9;
let v_order = match v_order_item {
    ast::Item::Empty => None,
    ast::Item::OrderByClause(ob) => Some(ob),
    _ => {
        yyerror(&@9, "unsupported: ORDER BY in UPDATE");
        YYERROR();
        None
    }
};
let v_limit_item: ast::Item = $10;
let v_limit = match v_limit_item {
    ast::Item::Empty => None,
    ast::Item::Limit(l) => Some(l),
    _ => {
        yyerror(&@10, "unsupported: LIMIT clause in UPDATE");
        YYERROR();
        None
    }
};
let v_ref_item: ast::Item = $5;
let v_refs = match v_ref_item {
    ast::Item::TableSource(ts) => ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ts))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: yyflocs[(5) - 1].first,
        explicit_parens: false,
    },
    ast::Item::Join(j) => j,
    _ => {
        yyerror(&@5, "unsupported: table reference");
        YYERROR();
        ast::Join::default()
    }
};
let v_list = match yyframe[(7) - 1].take_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@7, "unsupported: assignment list");
        YYERROR();
        Vec::new()
    }
};
let v_where_item: ast::Item = $8;
let v_where = match v_where_item {
    ast::Item::Empty => None,
    ast::Item::Expr(e) => Some(e),
    _ => {
        yyerror(&@8, "unsupported: WHERE clause");
        YYERROR();
        None
    }
};
(yyval).statement = ast::Statement::Update(Box::new(ast::UpdateStmt {
    table_refs: ast::TableRefsClause { table_refs: Box::new(v_refs) },
    list: v_list,
    where_clause: v_where,
    order: v_order,
    limit: v_limit,
    ignore_err: v_ignore,
    priority: v_priority,
    with: None,
    offset: yyflocs[(1) - 1].first,
}));
}
|	"UPDATE" TableOptimizerHintsOpt PriorityOpt IgnoreOptional TableRefs "SET" AssignmentList WhereClauseOptional
	{

// C: 		st := &ast.UpdateStmt{
// C: 			Priority:  $3.(mysql.PriorityEnum),
// C: 			TableRefs: &ast.TableRefsClause{TableRefs: $5.(*ast.Join)},
// C: 			List:      $7.([]*ast.Assignment),
// C: 			IgnoreErr: $4.(bool),
// C: 		}
// C: 		if $2 != nil {
// C: 			st.TableHints = $2.([]*ast.TableOptimizerHint)
// C: 		}
// C: 		if $8 != nil {
// C: 			st.Where = $8.(ast.ExprNode)
// C: 		}
// C: 		$$ = st

// DML/查询杂项片：多表 UPDATE（`UPDATE t1, t2 SET …` / 连接形态）直译。
// `TableRefs` 直接承载表引用（无 ORDER/LIMIT，与上游同形）；hint 仍显式
// 拒绝。DDL 剩余片起 `$3` priority 直译（`UpdateStmt.priority`）。
let v_hints: ast::Item = $2;
match v_hints {
    ast::Item::Empty => {}
    _ => {
        yyerror(&@2, "unsupported: table optimizer hint");
        YYERROR();
    }
}
let v_priority: ast::Item = $3;
let v_priority = match v_priority {
    ast::Item::Empty => ast::Priority::NoPriority,
    ast::Item::Priority(p) => p,
    _ => {
        yyerror(&@3, "unsupported: UPDATE priority");
        YYERROR();
        ast::Priority::NoPriority
    }
};
if matches!(v_priority, ast::Priority::HighPriority | ast::Priority::DelayedPriority) {
    // 片 37 MySQL 对齐：MySQL 26.10 UPDATE 只接受 LOW_PRIORITY
    // （HIGH_PRIORITY/DELAYED 为 1064）。
    yyerror(&@3, "syntax error: UPDATE only supports LOW_PRIORITY (not HIGH_PRIORITY/DELAYED)");
    YYERROR();
}
let v_ignore = match yyframe[(4) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@4, "unsupported: INSERT IGNORE");
        YYERROR();
        false
    }
};
let v_refs_item: ast::Item = $5;
let v_refs = match v_refs_item {
    ast::Item::Join(j) => j,
    ast::Item::TableSource(ts) => ast::Join {
        left: Some(Box::new(ast::ResultSetNode::TableSource(ts))),
        right: None,
        tp: ast::JoinType::CrossJoin,
        on: None,
        r#using: Vec::new(),
        natural_join: false,
        straight_join: false,
        offset: yyflocs[(5) - 1].first,
        explicit_parens: false,
    },
    _ => {
        yyerror(&@5, "unsupported: table references");
        YYERROR();
        ast::Join::default()
    }
};
let v_list = match yyframe[(7) - 1].take_assignments() {
    Some(l) => l,
    None => {
        yyerror(&@7, "unsupported: assignment list");
        YYERROR();
        Vec::new()
    }
};
let v_where_item: ast::Item = $8;
let v_where = match v_where_item {
    ast::Item::Empty => None,
    ast::Item::Expr(e) => Some(e),
    _ => {
        yyerror(&@8, "unsupported: WHERE clause");
        YYERROR();
        None
    }
};
(yyval).statement = ast::Statement::Update(Box::new(ast::UpdateStmt {
    table_refs: ast::TableRefsClause { table_refs: Box::new(v_refs) },
    list: v_list,
    where_clause: v_where,
    order: None,
    limit: None,
    ignore_err: v_ignore,
    priority: v_priority,
    with: None,
    offset: yyflocs[(1) - 1].first,
}));
}

UseStmt:
	"USE" DBName
	{

// C: 		$$ = &ast.UseStmt{DBName: $2}

let v_db: String = $2;
(yyval).statement = ast::Statement::Use(Box::new(ast::UseStmt {
    db_name: v_db,
    offset: @1.first,
}));
}

WhereClause:
	"WHERE" Expression
	{


// C: 		$$ = $2

// 上游：`$$ = $2`（WhereClause 是 <item>，装 Expr）。空臂由
// WhereClauseOptional 表示为 Item::Empty。
let cond: ast::Expr = $2;
$$ = ast::Item::Expr(cond);
}

WhereClauseOptional:
	{


// C: 		$$ = nil

// 上游：`$$ = nil`。
$$ = ast::Item::Empty;
}
|	WhereClause

/************************************************************************************
 *  Account Management Statements
 *  https://dev.mysql.com/doc/refman/5.7/en/account-management-sql.html
 ************************************************************************************/
CreateUserStmt:
	"CREATE" "USER" IfNotExists UserSpecList RequireClauseOpt ConnectionOptions PasswordOrLockOptions CommentOrAttributeOption ResourceGroupNameOption
	{

// C: 		// See https://dev.mysql.com/doc/refman/8.0/en/create-user.html
// C: 		ret := &ast.CreateUserStmt{
// C: 			IsCreateRole:          false,
// C: 			IfNotExists:           $3.(bool),
// C: 			Specs:                 $4.([]*ast.UserSpec),
// C: 			AuthTokenOrTLSOptions: $5.([]*ast.AuthTokenOrTLSOption),
// C: 			ResourceOptions:       $6.([]*ast.ResourceOption),
// C: 			PasswordOrLockOptions: $7.([]*ast.PasswordOrLockOption),
// C: 		}
// C: 		if $8 != nil {
// C: 			ret.CommentOrAttributeOption = $8.(*ast.CommentOrAttributeOption)
// C: 		}
// C: 		if $9 != nil {
// C: 			ret.ResourceGroupNameOption = $9.(*ast.ResourceGroupNameOption)
// C: 		}
// C: 		$$ = ret

// 片 41：`CREATE USER [IF NOT EXISTS] user_specs` 直译（简单用户清单；
// 其余账号选项由各自空/拒绝规则处理）。
let v_cu_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_cu_users = match yyframe[(4) - 1].take_user_specs() {
    Some(u) => u,
    None => {
        yyerror(&@4, "unsupported: CREATE USER specifications");
        YYERROR();
        Vec::new()
    }
};
(yyval).statement = ast::Statement::CreateUser(Box::new(ast::CreateUserStmt {
    if_not_exists: v_cu_ine,
    users: v_cu_users,
    offset: @1.first,
}));
}

CreateRoleStmt:
	"CREATE" "ROLE" IfNotExists RoleSpecList
	{

// C: 		// See https://dev.mysql.com/doc/refman/8.0/en/create-role.html
// C: 		$$ = &ast.CreateUserStmt{
// C: 			IsCreateRole: true,
// C: 			IfNotExists:  $3.(bool),
// C: 			Specs:        $4.([]*ast.UserSpec),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/* See http://dev.mysql.com/doc/refman/8.0/en/alter-user.html */
AlterUserStmt:
	"ALTER" "USER" IfExists UserSpecList RequireClauseOpt ConnectionOptions PasswordOrLockOptions CommentOrAttributeOption ResourceGroupNameOption
	{

// C: 		ret := &ast.AlterUserStmt{
// C: 			IfExists:              $3.(bool),
// C: 			Specs:                 $4.([]*ast.UserSpec),
// C: 			AuthTokenOrTLSOptions: $5.([]*ast.AuthTokenOrTLSOption),
// C: 			ResourceOptions:       $6.([]*ast.ResourceOption),
// C: 			PasswordOrLockOptions: $7.([]*ast.PasswordOrLockOption),
// C: 		}
// C: 		if $8 != nil {
// C: 			ret.CommentOrAttributeOption = $8.(*ast.CommentOrAttributeOption)
// C: 		}
// C: 		if $9 != nil {
// C: 			ret.ResourceGroupNameOption = $9.(*ast.ResourceGroupNameOption)
// C: 		}
// C: 		$$ = ret

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ALTER" "USER" IfExists "USER" '(' ')' "IDENTIFIED" "BY" AuthString
	{

// C: 		auth := &ast.AuthOption{
// C: 			AuthString:   $9,
// C: 			ByAuthString: true,
// C: 		}
// C: 		$$ = &ast.AlterUserStmt{
// C: 			IfExists:    $3.(bool),
// C: 			CurrentAuth: auth,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/* See https://dev.mysql.com/doc/refman/8.0/en/alter-instance.html */
AlterInstanceStmt:
	"ALTER" "INSTANCE" InstanceOption
	{

// C: 		$$ = $3.(*ast.AlterInstanceStmt)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterRangeStmt:
	"ALTER" "RANGE" Identifier PlacementPolicyOption
	{

// C: 		option := $4.(*ast.PlacementOption)
// C: 		$$ = &ast.AlterRangeStmt{RangeName: model.NewCIStr($3), PlacementOption: option}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

InstanceOption:
	"RELOAD" "TLS"
	{

// C: 		$$ = &ast.AlterInstanceStmt{
// C: 			ReloadTLS: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RELOAD" "TLS" "NO" "ROLLBACK" "ON" "ERROR"
	{

// C: 		$$ = &ast.AlterInstanceStmt{
// C: 			ReloadTLS:         true,
// C: 			NoRollbackOnError: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UserSpec:
	Username AuthOption
	{

// C: 		userSpec := &ast.UserSpec{
// C: 			User: $1.(*auth.UserIdentity),
// C: 		}
// C: 		if $2 != nil {
// C: 			userSpec.AuthOpt = $2.(*ast.AuthOption)
// C: 		}
// C: 		$$ = userSpec

let v_user = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentity(u) => u,
    _ => { yyerror(&@1, "unsupported: GRANT user"); YYERROR(); ast::UserIdentity::default() }
};
let v_auth = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::AuthOption(a) => Some(*a),
    _ => { yyerror(&@2, "unsupported: auth option"); YYERROR(); None }
};
(yyval).item = ast::Item::UserSpec(Box::new(ast::UserSpec {
    user: v_user,
    auth_opt: v_auth,
    is_role: false,
}));
}

UserSpecList:
	UserSpec
	{

// C: 		$$ = []*ast.UserSpec{$1.(*ast.UserSpec)}

let v_spec = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::UserSpec(s) => *s,
    _ => { yyerror(&@1, "unsupported: user spec"); YYERROR(); ast::UserSpec::default() }
};
(yyval).item = ast::Item::UserSpecs(vec![v_spec]);
}
|	UserSpecList ',' UserSpec
	{

// C: 		$$ = append($1.([]*ast.UserSpec), $3.(*ast.UserSpec))

let mut v_specs = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::UserSpecs(s) => s,
    _ => { yyerror(&@1, "unsupported: user spec list"); YYERROR(); Vec::new() }
};
let v_spec = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::UserSpec(s) => *s,
    _ => { yyerror(&@3, "unsupported: user spec"); YYERROR(); ast::UserSpec::default() }
};
v_specs.push(v_spec);
(yyval).item = ast::Item::UserSpecs(v_specs);
}

ConnectionOptions:
	{

// C: 		l := []*ast.ResourceOption{}
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH" ConnectionOptionList
	{

// C: 		$$ = $2
// C: 		yylex.AppendError(yylex.Errorf("TiDB does not support WITH ConnectionOptions now, they would be parsed but ignored."))
// C: 		parser.lastErrorAsWarn()

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ConnectionOptionList:
	ConnectionOption
	{

// C: 		$$ = []*ast.ResourceOption{$1.(*ast.ResourceOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ConnectionOptionList ConnectionOption
	{

// C: 		l := $1.([]*ast.ResourceOption)
// C: 		l = append(l, $2.(*ast.ResourceOption))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ConnectionOption:
	"MAX_QUERIES_PER_HOUR" Int64Num
	{

// C: 		$$ = &ast.ResourceOption{
// C: 			Type:  ast.MaxQueriesPerHour,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAX_UPDATES_PER_HOUR" Int64Num
	{

// C: 		$$ = &ast.ResourceOption{
// C: 			Type:  ast.MaxUpdatesPerHour,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAX_CONNECTIONS_PER_HOUR" Int64Num
	{

// C: 		$$ = &ast.ResourceOption{
// C: 			Type:  ast.MaxConnectionsPerHour,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAX_USER_CONNECTIONS" Int64Num
	{

// C: 		$$ = &ast.ResourceOption{
// C: 			Type:  ast.MaxUserConnections,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RequireClauseOpt:
	{

// C: 		$$ = []*ast.AuthTokenOrTLSOption{}

(yyval).item = ast::Item::AuthTokenOrTLSOptions(Vec::new());
}
|	RequireClause

RequireClause:
	"REQUIRE" "NONE"
	{

// C: 		t := &ast.AuthTokenOrTLSOption{
// C: 			Type: ast.TlsNone,
// C: 		}
// C: 		$$ = []*ast.AuthTokenOrTLSOption{t}

(yyval).item = ast::Item::AuthTokenOrTLSOptions(vec![ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::TlsNone,
    value: String::new(),
    offset: @1.first,
}]);
}
|	"REQUIRE" "SSL"
	{

// C: 		t := &ast.AuthTokenOrTLSOption{
// C: 			Type: ast.Ssl,
// C: 		}
// C: 		$$ = []*ast.AuthTokenOrTLSOption{t}

(yyval).item = ast::Item::AuthTokenOrTLSOptions(vec![ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::Ssl,
    value: String::new(),
    offset: @1.first,
}]);
}
|	"REQUIRE" "X509"
	{

// C: 		t := &ast.AuthTokenOrTLSOption{
// C: 			Type: ast.X509,
// C: 		}
// C: 		$$ = []*ast.AuthTokenOrTLSOption{t}

(yyval).item = ast::Item::AuthTokenOrTLSOptions(vec![ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::X509,
    value: String::new(),
    offset: @1.first,
}]);
}
|	"REQUIRE" RequireList
	{

// C: 		$$ = $2

(yyval).item = std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty);
}

RequireList:
	RequireListElement
	{

// C: 		$$ = []*ast.AuthTokenOrTLSOption{$1.(*ast.AuthTokenOrTLSOption)}

let v_opt = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOption(o) => o,
    _ => { yyerror(&@1, "unsupported: REQUIRE option"); YYERROR(); ast::AuthTokenOrTLSOption::default() }
};
(yyval).item = ast::Item::AuthTokenOrTLSOptions(vec![v_opt]);
}
|	RequireList "AND" RequireListElement
	{

// C: 		l := $1.([]*ast.AuthTokenOrTLSOption)
// C: 		l = append(l, $3.(*ast.AuthTokenOrTLSOption))
// C: 		$$ = l

let mut v_opts = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOptions(o) => o,
    _ => { yyerror(&@1, "unsupported: REQUIRE option list"); YYERROR(); Vec::new() }
};
let v_opt = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOption(o) => o,
    _ => { yyerror(&@3, "unsupported: REQUIRE option"); YYERROR(); ast::AuthTokenOrTLSOption::default() }
};
v_opts.push(v_opt);
(yyval).item = ast::Item::AuthTokenOrTLSOptions(v_opts);
}
|	RequireList RequireListElement
	{

// C: 		l := $1.([]*ast.AuthTokenOrTLSOption)
// C: 		l = append(l, $2.(*ast.AuthTokenOrTLSOption))
// C: 		$$ = l

let mut v_opts = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOptions(o) => o,
    _ => { yyerror(&@1, "unsupported: REQUIRE option list"); YYERROR(); Vec::new() }
};
let v_opt = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOption(o) => o,
    _ => { yyerror(&@2, "unsupported: REQUIRE option"); YYERROR(); ast::AuthTokenOrTLSOption::default() }
};
v_opts.push(v_opt);
(yyval).item = ast::Item::AuthTokenOrTLSOptions(v_opts);
}

RequireListElement:
	"ISSUER" stringLit
	{

// C: 		$$ = &ast.AuthTokenOrTLSOption{
// C: 			Type:  ast.Issuer,
// C: 			Value: $2,
// C: 		}

let v_val: String = $2;
(yyval).item = ast::Item::AuthTokenOrTLSOption(ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::Issuer,
    value: v_val,
    offset: @1.first,
});
}
|	"SUBJECT" stringLit
	{

// C: 		$$ = &ast.AuthTokenOrTLSOption{
// C: 			Type:  ast.Subject,
// C: 			Value: $2,
// C: 		}

let v_val: String = $2;
(yyval).item = ast::Item::AuthTokenOrTLSOption(ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::Subject,
    value: v_val,
    offset: @1.first,
});
}
|	"CIPHER" stringLit
	{

// C: 		$$ = &ast.AuthTokenOrTLSOption{
// C: 			Type:  ast.Cipher,
// C: 			Value: $2,
// C: 		}

let v_val: String = $2;
(yyval).item = ast::Item::AuthTokenOrTLSOption(ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::Cipher,
    value: v_val,
    offset: @1.first,
});
}
|	"SAN" stringLit
	{

// C: 		$$ = &ast.AuthTokenOrTLSOption{
// C: 			Type:  ast.SAN,
// C: 			Value: $2,
// C: 		}

let v_val: String = $2;
(yyval).item = ast::Item::AuthTokenOrTLSOption(ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::San,
    value: v_val,
    offset: @1.first,
});
}
|	"TOKEN_ISSUER" stringLit
	{

// C: 		$$ = &ast.AuthTokenOrTLSOption{
// C: 			Type:  ast.TokenIssuer,
// C: 			Value: $2,
// C: 		}

let v_val: String = $2;
(yyval).item = ast::Item::AuthTokenOrTLSOption(ast::AuthTokenOrTLSOption {
    tp: ast::AuthTokenOrTLSOptionType::TokenIssuer,
    value: v_val,
    offset: @1.first,
});
}

CommentOrAttributeOption:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"COMMENT" stringLit
	{

// C: 		$$ = &ast.CommentOrAttributeOption{Type: ast.UserCommentType, Value: $2}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ATTRIBUTE" stringLit
	{

// C: 		$$ = &ast.CommentOrAttributeOption{Type: ast.UserAttributeType, Value: $2}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ResourceGroupNameOption:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESOURCE" "GROUP" ResourceGroupName
	{

// C: 		$$ = &ast.ResourceGroupNameOption{Value: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PasswordOrLockOptions:
	{

// C: 		$$ = []*ast.PasswordOrLockOption{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PasswordOrLockOptionList
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PasswordOrLockOptionList:
	PasswordOrLockOption
	{

// C: 		$$ = []*ast.PasswordOrLockOption{$1.(*ast.PasswordOrLockOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	PasswordOrLockOptionList PasswordOrLockOption
	{

// C: 		l := $1.([]*ast.PasswordOrLockOption)
// C: 		l = append(l, $2.(*ast.PasswordOrLockOption))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PasswordOrLockOption:
	"ACCOUNT" "UNLOCK"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.Unlock,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ACCOUNT" "LOCK"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.Lock,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "HISTORY" "DEFAULT"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordHistoryDefault,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "HISTORY" NUM
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type:  ast.PasswordHistory,
// C: 			Count: $3.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "REUSE" "INTERVAL" "DEFAULT"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordReuseDefault,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "REUSE" "INTERVAL" NUM "DAY"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type:  ast.PasswordReuseInterval,
// C: 			Count: $4.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "EXPIRE"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordExpire,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "EXPIRE" "INTERVAL" Int64Num "DAY"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type:  ast.PasswordExpireInterval,
// C: 			Count: $4.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "EXPIRE" "NEVER"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordExpireNever,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "EXPIRE" "DEFAULT"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordExpireDefault,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"FAILED_LOGIN_ATTEMPTS" Int64Num
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type:  ast.FailedLoginAttempts,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD_LOCK_TIME" Int64Num
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type:  ast.PasswordLockTime,
// C: 			Count: $2.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD_LOCK_TIME" "UNBOUNDED"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordLockTimeUnbounded,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PASSWORD" "REQUIRE" "CURRENT" "DEFAULT"
	{

// C: 		$$ = &ast.PasswordOrLockOption{
// C: 			Type: ast.PasswordRequireCurrentDefault,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AuthOption:
	{

// C: 		$$ = nil

(yyval).item = ast::Item::Empty;
}
|	"IDENTIFIED" "BY" AuthString
	{

// C: 		$$ = &ast.AuthOption{
// C: 			AuthString:   $3,
// C: 			ByAuthString: true,
// C: 		}

let v_auth: String = $3;
(yyval).item = ast::Item::AuthOption(Box::new(ast::AuthOption {
    auth_string: v_auth,
    by_auth_string: true,
    auth_plugin: String::new(),
    hash_string: String::new(),
    by_hash_string: false,
    offset: @1.first,
}));
}
|	"IDENTIFIED" "WITH" AuthPlugin
	{

// C: 		$$ = &ast.AuthOption{
// C: 			AuthPlugin: $3,
// C: 		}

let v_plugin: String = $3;
(yyval).item = ast::Item::AuthOption(Box::new(ast::AuthOption {
    auth_string: String::new(),
    by_auth_string: false,
    auth_plugin: v_plugin,
    hash_string: String::new(),
    by_hash_string: false,
    offset: @1.first,
}));
}
|	"IDENTIFIED" "WITH" AuthPlugin "BY" AuthString
	{

// C: 		$$ = &ast.AuthOption{
// C: 			AuthPlugin:   $3,
// C: 			AuthString:   $5,
// C: 			ByAuthString: true,
// C: 		}

let v_plugin: String = $3;
let v_auth: String = $5;
(yyval).item = ast::Item::AuthOption(Box::new(ast::AuthOption {
    auth_string: v_auth,
    by_auth_string: true,
    auth_plugin: v_plugin,
    hash_string: String::new(),
    by_hash_string: false,
    offset: @1.first,
}));
}
|	"IDENTIFIED" "WITH" AuthPlugin "AS" HashString
	{

// C: 		$$ = &ast.AuthOption{
// C: 			AuthPlugin:   $3,
// C: 			HashString:   $5,
// C: 			ByHashString: true,
// C: 		}

let v_plugin: String = $3;
let v_hash: String = $5;
(yyval).item = ast::Item::AuthOption(Box::new(ast::AuthOption {
    auth_string: String::new(),
    by_auth_string: false,
    auth_plugin: v_plugin,
    hash_string: v_hash,
    by_hash_string: true,
    offset: @1.first,
}));
}
|	"IDENTIFIED" "BY" "PASSWORD" HashString
	{

// C: 		$$ = &ast.AuthOption{
// C: 			AuthPlugin:   mysql.AuthNativePassword,
// C: 			HashString:   $4,
// C: 			ByHashString: true,
// C: 		}

let v_hash: String = $4;
(yyval).item = ast::Item::AuthOption(Box::new(ast::AuthOption {
    auth_string: String::new(),
    by_auth_string: false,
    auth_plugin: "mysql_native_password".to_string(),
    hash_string: v_hash,
    by_hash_string: true,
    offset: @1.first,
}));
}

AuthPlugin:
	StringName

HashString:
	stringLit
|	hexLit
	{

// C: 		$$ = $1.(ast.BinaryLiteral).ToString()

let v_digits = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::BinaryLiteral(d) => d,
    _ => { yyerror(&@1, "unsupported: hash string"); YYERROR(); String::new() }
};
$$ = v_digits;
}

RoleSpec:
	Rolename
	{

// C: 		role := $1.(*auth.RoleIdentity)
// C: 		roleSpec := &ast.UserSpec{
// C: 			User: &auth.UserIdentity{
// C: 				Username: role.Username,
// C: 				Hostname: role.Hostname,
// C: 			},
// C: 			IsRole: true,
// C: 		}
// C: 		$$ = roleSpec

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RoleSpecList:
	RoleSpec
	{

// C: 		$$ = []*ast.UserSpec{$1.(*ast.UserSpec)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	RoleSpecList ',' RoleSpec
	{

// C: 		$$ = append($1.([]*ast.UserSpec), $3.(*ast.UserSpec))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

BindableStmt:
	SetOprStmt
|	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	UpdateStmt
|	DeleteWithoutUsingStmt
|	InsertIntoStmt
|	ReplaceIntoStmt

/*******************************************************************
 *
 *  Create Binding Statement
 *
 *  Example:
 *      CREATE GLOBAL BINDING FOR select Col1,Col2 from table USING select Col1,Col2 from table use index(Col1)
 *******************************************************************/
CreateBindingStmt:
	"CREATE" GlobalScope "BINDING" "FOR" BindableStmt "USING" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt-2])
// C: 		endOffset := parser.startOffset(&yyS[yypt-1])
// C: 		originStmt := $5
// C: 		originStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:endOffset]))

// C: 		startOffset = parser.startOffset(&yyS[yypt])
// C: 		hintedStmt := $7
// C: 		hintedStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.CreateBindingStmt{
// C: 			OriginNode:  originStmt,
// C: 			HintedNode:  hintedStmt,
// C: 			GlobalScope: $2.(bool),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CREATE" GlobalScope "BINDING" "USING" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		hintedStmt := $5
// C: 		hintedStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.CreateBindingStmt{
// C: 			OriginNode:  hintedStmt,
// C: 			HintedNode:  hintedStmt,
// C: 			GlobalScope: $2.(bool),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CREATE" GlobalScope "BINDING" "FROM" "HISTORY" "USING" "PLAN" "DIGEST" StringLitOrUserVariableList
	{

// C: 		x := &ast.CreateBindingStmt{
// C: 			GlobalScope: $2.(bool),
// C: 			PlanDigests: $9.([]*ast.StringOrUserVar),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

StringLitOrUserVariableList:
	StringLitOrUserVariable
	{

// C: 		$$ = []*ast.StringOrUserVar{$1.(*ast.StringOrUserVar)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	StringLitOrUserVariableList ',' StringLitOrUserVariable
	{

// C: 		$$ = append($1.([]*ast.StringOrUserVar), $3.(*ast.StringOrUserVar))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

StringLitOrUserVariable:
	stringLit
	{

// C: 		$$ = &ast.StringOrUserVar{StringLit: $1}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	UserVariable
	{

// C: 		$$ = &ast.StringOrUserVar{UserVar: $1.(*ast.VariableExpr)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*******************************************************************
 *
 *  Drop Binding Statement
 *
 *  Example:
 *      DROP GLOBAL BINDING FOR select Col1,Col2 from table
 *******************************************************************/
DropBindingStmt:
	"DROP" GlobalScope "BINDING" "FOR" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		originStmt := $5
// C: 		originStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.DropBindingStmt{
// C: 			OriginNode:  originStmt,
// C: 			GlobalScope: $2.(bool),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" GlobalScope "BINDING" "FOR" BindableStmt "USING" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt-2])
// C: 		endOffset := parser.startOffset(&yyS[yypt-1])
// C: 		originStmt := $5
// C: 		originStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:endOffset]))

// C: 		startOffset = parser.startOffset(&yyS[yypt])
// C: 		hintedStmt := $7
// C: 		hintedStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.DropBindingStmt{
// C: 			OriginNode:  originStmt,
// C: 			HintedNode:  hintedStmt,
// C: 			GlobalScope: $2.(bool),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DROP" GlobalScope "BINDING" "FOR" "SQL" "DIGEST" StringLitOrUserVariableList
	{

// C: 		x := &ast.DropBindingStmt{
// C: 			GlobalScope: $2.(bool),
// C: 			SQLDigests:  $7.([]*ast.StringOrUserVar),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SetBindingStmt:
	"SET" "BINDING" BindingStatusType "FOR" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		originStmt := $5
// C: 		originStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.SetBindingStmt{
// C: 			BindingStatusType: $3.(ast.BindingStatusType),
// C: 			OriginNode:        originStmt,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SET" "BINDING" BindingStatusType "FOR" BindableStmt "USING" BindableStmt
	{

// C: 		startOffset := parser.startOffset(&yyS[yypt-2])
// C: 		endOffset := parser.startOffset(&yyS[yypt-1])
// C: 		originStmt := $5
// C: 		originStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:endOffset]))

// C: 		startOffset = parser.startOffset(&yyS[yypt])
// C: 		hintedStmt := $7
// C: 		hintedStmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		x := &ast.SetBindingStmt{
// C: 			BindingStatusType: $3.(ast.BindingStatusType),
// C: 			OriginNode:        originStmt,
// C: 			HintedNode:        hintedStmt,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SET" "BINDING" BindingStatusType "FOR" "SQL" "DIGEST" stringLit
	{

// C: 		x := &ast.SetBindingStmt{
// C: 			BindingStatusType: $3.(ast.BindingStatusType),
// C: 			SQLDigest:         $7,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RecommendIndexStmt:
	"RECOMMEND" "INDEX" "RUN" "FOR" stringLit RecommendIndexOptionListOpt
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action:  "run",
// C: 			SQL:     $5,
// C: 			Options: $6.([]ast.RecommendIndexOption),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOMMEND" "INDEX" "RUN" RecommendIndexOptionListOpt
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action:  "run",
// C: 			Options: $4.([]ast.RecommendIndexOption),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOMMEND" "INDEX" "SHOW"
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action: "show",
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOMMEND" "INDEX" "APPLY" NUM
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action: "apply",
// C: 			ID:     $4.(int64),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOMMEND" "INDEX" "IGNORE" NUM
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action: "ignore",
// C: 			ID:     $4.(int64),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RECOMMEND" "INDEX" "SET" RecommendIndexOptionList
	{

// C: 		x := &ast.RecommendIndexStmt{
// C: 			Action:  "set",
// C: 			Options: $4.([]ast.RecommendIndexOption),
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RecommendIndexOptionListOpt:
	{

// C: 		$$ = []ast.RecommendIndexOption{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH" RecommendIndexOptionList
	{

// C: 		$$ = $2.([]ast.RecommendIndexOption)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RecommendIndexOptionList:
	RecommendIndexOption
	{

// C: 		$$ = []ast.RecommendIndexOption{$1.(ast.RecommendIndexOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	RecommendIndexOptionList ',' RecommendIndexOption
	{

// C: 		$$ = append($1.([]ast.RecommendIndexOption), $3.(ast.RecommendIndexOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RecommendIndexOption:
	Identifier "=" Literal
	{

// C: 		$$ = ast.RecommendIndexOption{
// C: 			Option: $1,
// C: 			Value:  ast.NewValueExpr($3, parser.charset, parser.collation),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*************************************************************************************
 * Grant statement
 * See https://dev.mysql.com/doc/refman/5.7/en/grant.html
 *************************************************************************************/
GrantStmt:
	"GRANT" RoleOrPrivElemList "ON" ObjectType PrivLevel "TO" UserSpecList RequireClauseOpt WithGrantOptionOpt
	{

// C: 		p, err := convertToPriv($2.([]*ast.RoleOrPriv))
// C: 		if err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.GrantStmt{
// C: 			Privs:                 p,
// C: 			ObjectType:            $4.(ast.ObjectTypeType),
// C: 			Level:                 $5.(*ast.GrantLevel),
// C: 			Users:                 $7.([]*ast.UserSpec),
// C: 			AuthTokenOrTLSOptions: $8.([]*ast.AuthTokenOrTLSOption),
// C: 			WithGrant:             $9.(bool),
// C: 		}

// 片 40：MySQL 26.10 GRANT 语法面（探针确认）：
// - 未知权限名/角色在权限位 -> 1064（动态权限白名单 `is_mysql_dynamic_privilege`）；
// - ALL [PRIVILEGES] 不能与其他权限并列（1064）；
// - GRANT 内 `IDENTIFIED BY|WITH` 与 `REQUIRE …` 在 26.10 已为 1064；
// - `WITH GRANT OPTION` 为唯一合法 WITH 选项；`WITH MAX_*` 等 1064。
let v_elems = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::RoleOrPrivs(v) => v,
    _ => { yyerror(&@2, "unsupported: GRANT privilege list"); YYERROR(); Vec::new() }
};
let mut v_privs: Vec<ast::PrivElem> = Vec::new();
for v_elem in v_elems {
    match v_elem {
        ast::RoleOrPriv::Priv(p) => v_privs.push(p),
        ast::RoleOrPriv::Symbols(s) => {
            if ast::is_mysql_dynamic_privilege(&s) {
                v_privs.push(ast::PrivElem {
                    priv_: ast::PrivilegeType::All,
                    cols: Vec::new(),
                    symbols: s,
                });
            } else {
                yyerror(&@2, "You have an error in your SQL syntax");
                YYERROR();
            }
        }
        ast::RoleOrPriv::Role(_) => {
            yyerror(&@2, "You have an error in your SQL syntax");
            YYERROR();
        }
    }
}
if v_privs.len() > 1
    && v_privs.iter().any(|p| p.symbols.is_empty() && p.priv_ == ast::PrivilegeType::All)
{
    yyerror(&@2, "You have an error in your SQL syntax");
    YYERROR();
}
let v_obj = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::ObjectType(o) => o,
    _ => { yyerror(&@4, "unsupported: GRANT object type"); YYERROR(); ast::ObjectTypeType::None }
};
let v_level = match std::mem::replace(&mut yyframe[(5) - 1].item, ast::Item::Empty) {
    ast::Item::GrantLevel(l) => *l,
    _ => { yyerror(&@5, "unsupported: GRANT privilege level"); YYERROR(); ast::GrantLevel::default() }
};
let v_users = match std::mem::replace(&mut yyframe[(7) - 1].item, ast::Item::Empty) {
    ast::Item::UserSpecs(u) => u,
    _ => { yyerror(&@7, "unsupported: GRANT users"); YYERROR(); Vec::new() }
};
for v_user in &v_users {
    if v_user.auth_opt.is_some() {
        yyerror(&@7, "You have an error in your SQL syntax");
        YYERROR();
    }
}
let v_tls = match std::mem::replace(&mut yyframe[(8) - 1].item, ast::Item::Empty) {
    ast::Item::AuthTokenOrTLSOptions(o) => o,
    _ => { yyerror(&@8, "unsupported: GRANT REQUIRE clause"); YYERROR(); Vec::new() }
};
if !v_tls.is_empty() {
    yyerror(&@8, "You have an error in your SQL syntax");
    YYERROR();
}
let v_with_grant = match std::mem::replace(&mut yyframe[(9) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@9, "unsupported: GRANT option"); YYERROR(); false }
};
(yyval).statement = ast::Statement::Grant(Box::new(ast::GrantStmt {
    privs: v_privs,
    object_type: v_obj,
    level: v_level,
    users: v_users,
    auth_token_or_tls_options: v_tls,
    with_grant: v_with_grant,
    offset: @1.first,
}));
}

GrantProxyStmt:
	"GRANT" "PROXY" "ON" Username "TO" UsernameList WithGrantOptionOpt
	{

// C: 		$$ = &ast.GrantProxyStmt{
// C: 			LocalUser:     $4.(*auth.UserIdentity),
// C: 			ExternalUsers: $6.([]*auth.UserIdentity),
// C: 			WithGrant:     $7.(bool),
// C: 		}

let v_local = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentity(u) => u,
    _ => { yyerror(&@4, "unsupported: GRANT PROXY user"); YYERROR(); ast::UserIdentity::default() }
};
let v_external = match std::mem::replace(&mut yyframe[(6) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentities(u) => u,
    _ => { yyerror(&@6, "unsupported: GRANT PROXY users"); YYERROR(); Vec::new() }
};
let v_with_grant = match std::mem::replace(&mut yyframe[(7) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@7, "unsupported: GRANT PROXY option"); YYERROR(); false }
};
(yyval).statement = ast::Statement::GrantProxy(Box::new(ast::GrantProxyStmt {
    local_user: v_local,
    external_users: v_external,
    with_grant: v_with_grant,
    offset: @1.first,
}));
}

GrantRoleStmt:
	"GRANT" RoleOrPrivElemList "TO" UsernameList
	{

// C: 		r, err := convertToRole($2.([]*ast.RoleOrPriv))
// C: 		if err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.GrantRoleStmt{
// C: 			Roles: r,
// C: 			Users: $4.([]*auth.UserIdentity),
// C: 		}

let v_elems = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::RoleOrPrivs(v) => v,
    _ => { yyerror(&@2, "unsupported: GRANT role list"); YYERROR(); Vec::new() }
};
let mut v_roles: Vec<ast::RoleIdentity> = Vec::new();
for v_elem in v_elems {
    match v_elem {
        ast::RoleOrPriv::Role(r) => v_roles.push(r),
        ast::RoleOrPriv::Symbols(s) => {
            let v_valid = !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
            if !v_valid {
                yyerror(&@2, "You have an error in your SQL syntax");
                YYERROR();
            }
            v_roles.push(ast::RoleIdentity {
                username: s,
                hostname: "%".to_string(),
            });
        }
        ast::RoleOrPriv::Priv(_) => {
            yyerror(&@2, "You have an error in your SQL syntax");
            YYERROR();
        }
    }
}
let v_users = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::UserIdentities(u) => u,
    _ => { yyerror(&@4, "unsupported: GRANT role users"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::GrantRole(Box::new(ast::GrantRoleStmt {
    roles: v_roles,
    users: v_users,
    offset: @1.first,
}));
}


WithGrantOptionOpt:
	{

// C: 		$$ = false

(yyval).item = ast::Item::Bool(false);
}
|	"WITH" "GRANT" "OPTION"
	{

// C: 		$$ = true

(yyval).item = ast::Item::Bool(true);
}
|	"WITH" "MAX_QUERIES_PER_HOUR" NUM
	{

// C: 		$$ = false

// 片 40：MySQL 26.10 删除 GRANT 的 MAX_* 资源限制选项（1064，探针确认）。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"WITH" "MAX_UPDATES_PER_HOUR" NUM
	{

// C: 		$$ = false

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"WITH" "MAX_CONNECTIONS_PER_HOUR" NUM
	{

// C: 		$$ = false

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"WITH" "MAX_USER_CONNECTIONS" NUM
	{

// C: 		$$ = false

yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}

ExtendedPriv:
	identifier
	{

// C: 		$$ = []string{$1}

let v_word: String = $1;
(yyval).item = ast::Item::Strings(vec![v_word]);
}
|	ExtendedPriv identifier
	{

// C: 		$$ = append($1.([]string), $2)

let mut v_words = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(v) => v,
    _ => { yyerror(&@1, "unsupported: extended privilege"); YYERROR(); Vec::new() }
};
let v_word: String = $2;
v_words.push(v_word);
(yyval).item = ast::Item::Strings(v_words);
}

RoleOrPrivElem:
	PrivElem
	{

// C: 		$$ = &ast.RoleOrPriv{
// C: 			Node: $1,
// C: 		}

let v_priv = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::PrivElem(p) => *p,
    _ => { yyerror(&@1, "unsupported: privilege element"); YYERROR(); ast::PrivElem::default() }
};
(yyval).item = ast::Item::RoleOrPriv(Box::new(ast::RoleOrPriv::Priv(v_priv)));
}
|	RolenameWithoutIdent
	{

// C: 		$$ = &ast.RoleOrPriv{
// C: 			Node: $1,
// C: 		}

let v_role = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::RoleIdentity(r) => r,
    _ => { yyerror(&@1, "unsupported: role element"); YYERROR(); ast::RoleIdentity::default() }
};
(yyval).item = ast::Item::RoleOrPriv(Box::new(ast::RoleOrPriv::Role(v_role)));
}
|	ExtendedPriv
	{

// C: 		$$ = &ast.RoleOrPriv{
// C: 			Symbols: strings.Join($1.([]string), " "),
// C: 		}

let v_words = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Strings(v) => v,
    _ => { yyerror(&@1, "unsupported: extended privilege"); YYERROR(); Vec::new() }
};
(yyval).item = ast::Item::RoleOrPriv(Box::new(ast::RoleOrPriv::Symbols(v_words.join(" "))));
}
|	"LOAD" "FROM" "S3"
	{

// C: 		$$ = &ast.RoleOrPriv{
// C: 			Symbols: "LOAD FROM S3",
// C: 		}

// 片 40：TiDB 专有；MySQL 26.10 权限位 1064（GrantStmt 白名单校验拒绝）。
(yyval).item = ast::Item::RoleOrPriv(Box::new(ast::RoleOrPriv::Symbols("LOAD FROM S3".to_string())));
}
|	"SELECT" "INTO" "S3"
	{

// C: 		$$ = &ast.RoleOrPriv{
// C: 			Symbols: "SELECT INTO S3",
// C: 		}

(yyval).item = ast::Item::RoleOrPriv(Box::new(ast::RoleOrPriv::Symbols("SELECT INTO S3".to_string())));
}

RoleOrPrivElemList:
	RoleOrPrivElem
	{

// C: 		$$ = []*ast.RoleOrPriv{$1.(*ast.RoleOrPriv)}

let v_elem = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::RoleOrPriv(e) => *e,
    _ => { yyerror(&@1, "unsupported: role or privilege element"); YYERROR(); ast::RoleOrPriv::Symbols(String::new()) }
};
(yyval).item = ast::Item::RoleOrPrivs(vec![v_elem]);
}
|	RoleOrPrivElemList ',' RoleOrPrivElem
	{

// C: 		$$ = append($1.([]*ast.RoleOrPriv), $3.(*ast.RoleOrPriv))

let mut v_elems = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::RoleOrPrivs(v) => v,
    _ => { yyerror(&@1, "unsupported: role or privilege list"); YYERROR(); Vec::new() }
};
let v_elem = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::RoleOrPriv(e) => *e,
    _ => { yyerror(&@3, "unsupported: role or privilege element"); YYERROR(); ast::RoleOrPriv::Symbols(String::new()) }
};
v_elems.push(v_elem);
(yyval).item = ast::Item::RoleOrPrivs(v_elems);
}

PrivElem:
	PrivType
	{

// C: 		$$ = &ast.PrivElem{
// C: 			Priv: $1.(mysql.PrivilegeType),
// C: 		}

let v_tp = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::PrivilegeType(t) => t,
    _ => { yyerror(&@1, "unsupported: privilege type"); YYERROR(); ast::PrivilegeType::All }
};
(yyval).item = ast::Item::PrivElem(Box::new(ast::PrivElem {
    priv_: v_tp,
    cols: Vec::new(),
    symbols: String::new(),
}));
}
|	PrivType '(' ColumnNameList ')'
	{

// C: 		$$ = &ast.PrivElem{
// C: 			Priv: $1.(mysql.PrivilegeType),
// C: 			Cols: $3.([]*ast.ColumnName),
// C: 		}

let v_tp = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::PrivilegeType(t) => t,
    _ => { yyerror(&@1, "unsupported: privilege type"); YYERROR(); ast::PrivilegeType::All }
};
let v_cols = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnNames(c) => c,
    _ => { yyerror(&@3, "unsupported: privilege column list"); YYERROR(); Vec::new() }
};
(yyval).item = ast::Item::PrivElem(Box::new(ast::PrivElem {
    priv_: v_tp,
    cols: v_cols,
    symbols: String::new(),
}));
}

PrivType:
	"ALL"
	{

// C: 		$$ = mysql.AllPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::All);
}
|	"ALL" "PRIVILEGES"
	{

// C: 		$$ = mysql.AllPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::All);
}
|	"ALTER"
	{

// C: 		$$ = mysql.AlterPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Alter);
}
|	"CREATE"
	{

// C: 		$$ = mysql.CreatePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Create);
}
|	"CREATE" "USER"
	{

// C: 		$$ = mysql.CreateUserPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateUser);
}
|	"CREATE" "TABLESPACE"
	{

// C: 		$$ = mysql.CreateTablespacePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateTablespace);
}
|	"TRIGGER"
	{

// C: 		$$ = mysql.TriggerPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Trigger);
}
|	"DELETE"
	{

// C: 		$$ = mysql.DeletePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Delete);
}
|	"DROP"
	{

// C: 		$$ = mysql.DropPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Drop);
}
|	"PROCESS"
	{

// C: 		$$ = mysql.ProcessPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Process);
}
|	"EXECUTE"
	{

// C: 		$$ = mysql.ExecutePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Execute);
}
|	"INDEX"
	{

// C: 		$$ = mysql.IndexPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Index);
}
|	"INSERT"
	{

// C: 		$$ = mysql.InsertPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Insert);
}
|	"SELECT"
	{

// C: 		$$ = mysql.SelectPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Select);
}
|	"SUPER"
	{

// C: 		$$ = mysql.SuperPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Super);
}
|	"SHOW" "DATABASES"
	{

// C: 		$$ = mysql.ShowDBPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::ShowDB);
}
|	"UPDATE"
	{

// C: 		$$ = mysql.UpdatePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Update);
}
|	"GRANT" "OPTION"
	{

// C: 		$$ = mysql.GrantPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Grant);
}
|	"REFERENCES"
	{

// C: 		$$ = mysql.ReferencesPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::References);
}
|	"REPLICATION" "SLAVE"
	{

// C: 		$$ = mysql.ReplicationSlavePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::ReplicationSlave);
}
|	"REPLICATION" "CLIENT"
	{

// C: 		$$ = mysql.ReplicationClientPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::ReplicationClient);
}
|	"USAGE"
	{

// C: 		$$ = mysql.UsagePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Usage);
}
|	"RELOAD"
	{

// C: 		$$ = mysql.ReloadPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Reload);
}
|	"FILE"
	{

// C: 		$$ = mysql.FilePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::File);
}
|	"CONFIG"
	{

// C: 		$$ = mysql.ConfigPriv

// 片 40：MySQL 26.10 已移除 CONFIG 权限（1064，探针确认）。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}
|	"CREATE" "TEMPORARY" "TABLES"
	{

// C: 		$$ = mysql.CreateTMPTablePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateTmpTable);
}
|	"LOCK" "TABLES"
	{

// C: 		$$ = mysql.LockTablesPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::LockTables);
}
|	"CREATE" "VIEW"
	{

// C: 		$$ = mysql.CreateViewPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateView);
}
|	"SHOW" "VIEW"
	{

// C: 		$$ = mysql.ShowViewPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::ShowView);
}
|	"CREATE" "ROLE"
	{

// C: 		$$ = mysql.CreateRolePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateRole);
}
|	"DROP" "ROLE"
	{

// C: 		$$ = mysql.DropRolePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::DropRole);
}
|	"CREATE" "ROUTINE"
	{

// C: 		$$ = mysql.CreateRoutinePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::CreateRoutine);
}
|	"ALTER" "ROUTINE"
	{

// C: 		$$ = mysql.AlterRoutinePriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::AlterRoutine);
}
|	"EVENT"
	{

// C: 		$$ = mysql.EventPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Event);
}
|	"SHUTDOWN"
	{

// C: 		$$ = mysql.ShutdownPriv

(yyval).item = ast::Item::PrivilegeType(ast::PrivilegeType::Shutdown);
}

ObjectType:
	%prec lowerThanFunction
	{

// C: 		$$ = ast.ObjectTypeNone

(yyval).item = ast::Item::ObjectType(ast::ObjectTypeType::None);
}
|	"TABLE"
	{

// C: 		$$ = ast.ObjectTypeTable

(yyval).item = ast::Item::ObjectType(ast::ObjectTypeType::Table);
}
|	"FUNCTION"
	{

// C: 		$$ = ast.ObjectTypeFunction

(yyval).item = ast::Item::ObjectType(ast::ObjectTypeType::Function);
}
|	"PROCEDURE"
	{

// C: 		$$ = ast.ObjectTypeProcedure

(yyval).item = ast::Item::ObjectType(ast::ObjectTypeType::Procedure);
}

PrivLevel:
	'*'
	{

// C: 		$$ = &ast.GrantLevel{
// C: 			Level: ast.GrantLevelDB,
// C: 		}

(yyval).item = ast::Item::GrantLevel(Box::new(ast::GrantLevel {
    level: ast::GrantLevelType::DB,
    db_name: String::new(),
    table_name: String::new(),
}));
}
|	'*' '.' '*'
	{

// C: 		$$ = &ast.GrantLevel{
// C: 			Level: ast.GrantLevelGlobal,
// C: 		}

(yyval).item = ast::Item::GrantLevel(Box::new(ast::GrantLevel {
    level: ast::GrantLevelType::Global,
    db_name: String::new(),
    table_name: String::new(),
}));
}
|	Identifier '.' '*'
	{

// C: 		$$ = &ast.GrantLevel{
// C: 			Level:  ast.GrantLevelDB,
// C: 			DBName: $1,
// C: 		}

let v_db: String = $1;
(yyval).item = ast::Item::GrantLevel(Box::new(ast::GrantLevel {
    level: ast::GrantLevelType::DB,
    db_name: v_db,
    table_name: String::new(),
}));
}
|	Identifier '.' Identifier
	{

// C: 		$$ = &ast.GrantLevel{
// C: 			Level:     ast.GrantLevelTable,
// C: 			DBName:    $1,
// C: 			TableName: $3,
// C: 		}

let v_db: String = $1;
let v_tbl: String = $3;
(yyval).item = ast::Item::GrantLevel(Box::new(ast::GrantLevel {
    level: ast::GrantLevelType::Table,
    db_name: v_db,
    table_name: v_tbl,
}));
}
|	Identifier
	{

// C: 		$$ = &ast.GrantLevel{
// C: 			Level:     ast.GrantLevelTable,
// C: 			TableName: $1,
// C: 		}

let v_tbl: String = $1;
(yyval).item = ast::Item::GrantLevel(Box::new(ast::GrantLevel {
    level: ast::GrantLevelType::Table,
    db_name: String::new(),
    table_name: v_tbl,
}));
}


/**************************************RevokeStmt*******************************************
 * See https://dev.mysql.com/doc/refman/5.7/en/revoke.html
 *******************************************************************************************/
RevokeStmt:
	"REVOKE" RoleOrPrivElemList "ON" ObjectType PrivLevel "FROM" UserSpecList
	{

// C: 		p, err := convertToPriv($2.([]*ast.RoleOrPriv))
// C: 		if err != nil {
// C: 			yylex.AppendError(err)
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.RevokeStmt{
// C: 			Privs:      p,
// C: 			ObjectType: $4.(ast.ObjectTypeType),
// C: 			Level:      $5.(*ast.GrantLevel),
// C: 			Users:      $7.([]*ast.UserSpec),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

RevokeRoleStmt:
	"REVOKE" RoleOrPrivElemList "FROM" UsernameList
	{

// C: 		// MySQL has special syntax for REVOKE ALL [PRIVILEGES], GRANT OPTION
// C: 		// which uses the RevokeRoleStmt syntax but is of type RevokeStmt.
// C: 		// It is documented at https://dev.mysql.com/doc/refman/5.7/en/revoke.html
// C: 		// as the "second syntax" for REVOKE. It is only valid if *both*
// C: 		// ALL PRIVILEGES + GRANT OPTION are specified in that order.
// C: 		if isRevokeAllGrant($2.([]*ast.RoleOrPriv)) {
// C: 			var users []*ast.UserSpec
// C: 			for _, u := range $4.([]*auth.UserIdentity) {
// C: 				users = append(users, &ast.UserSpec{
// C: 					User: u,
// C: 				})
// C: 			}
// C: 			$$ = &ast.RevokeStmt{
// C: 				Privs:      []*ast.PrivElem{{Priv: mysql.AllPriv}, {Priv: mysql.GrantPriv}},
// C: 				ObjectType: ast.ObjectTypeNone,
// C: 				Level:      &ast.GrantLevel{Level: ast.GrantLevelGlobal},
// C: 				Users:      users,
// C: 			}
// C: 		} else {
// C: 			r, err := convertToRole($2.([]*ast.RoleOrPriv))
// C: 			if err != nil {
// C: 				yylex.AppendError(err)
// C: 				return 1
// C: 			}
// C: 			$$ = &ast.RevokeRoleStmt{
// C: 				Roles: r,
// C: 				Users: $4.([]*auth.UserIdentity),
// C: 			}
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/**************************************LoadDataStmt*****************************************
 * See https://dev.mysql.com/doc/refman/5.7/en/load-data.html
 * for load stmt with format see https://github.com/pingcap/tidb/issues/40499
 *******************************************************************************************/
LoadDataStmt:
	"LOAD" "DATA" LowPriorityOpt LocalOpt "INFILE" stringLit FormatOpt DuplicateOpt "INTO" "TABLE" TableName CharsetOpt Fields Lines IgnoreLines ColumnNameOrUserVarListOptWithBrackets LoadDataSetSpecOpt LoadDataOptionListOpt
	{

// C: 		x := &ast.LoadDataStmt{
// C: 			LowPriority:        $3.(bool),
// C: 			FileLocRef:         ast.FileLocServerOrRemote,
// C: 			Path:               $6,
// C: 			Format:             $7.(*string),
// C: 			OnDuplicate:        $8.(ast.OnDuplicateKeyHandlingType),
// C: 			Table:              $11.(*ast.TableName),
// C: 			Charset:            $12.(*string),
// C: 			FieldsInfo:         $13.(*ast.FieldsClause),
// C: 			LinesInfo:          $14.(*ast.LinesClause),
// C: 			IgnoreLines:        $15.(*uint64),
// C: 			ColumnsAndUserVars: $16.([]*ast.ColumnNameOrUserVar),
// C: 			ColumnAssignments:  $17.([]*ast.Assignment),
// C: 			Options:            $18.([]*ast.LoadDataOpt),
// C: 		}
// C: 		if $4 != nil {
// C: 			x.FileLocRef = ast.FileLocClient
// C: 			// See https://dev.mysql.com/doc/refman/5.7/en/load-data.html#load-data-duplicate-key-handling
// C: 			// If you do not specify IGNORE or REPLACE modifier , then we set default behavior to IGNORE when LOCAL modifier is specified
// C: 			if x.OnDuplicate == ast.OnDuplicateKeyHandlingError {
// C: 				x.OnDuplicate = ast.OnDuplicateKeyHandlingIgnore
// C: 			}
// C: 		}
// C: 		columns := []*ast.ColumnName{}
// C: 		for _, v := range x.ColumnsAndUserVars {
// C: 			if v.ColumnName != nil {
// C: 				columns = append(columns, v.ColumnName)
// C: 			}
// C: 		}
// C: 		x.Columns = columns

// C: 		$$ = x

// 片 40：TiDB/MySQL 26.10 LOAD DATA 直译；MySQL 拒绝的 `FORMAT '…'`（1064）
// 与尾部 `WITH option…`（1064）显式 Syntax 拒绝（探针确认）。
let v_low = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@3, "unsupported: LOAD DATA LOW_PRIORITY"); YYERROR(); false }
};
let v_local = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::Bool(b) => b,
    _ => { yyerror(&@4, "unsupported: LOAD DATA LOCAL"); YYERROR(); false }
};
let v_path: String = $6;
let v_format = match std::mem::replace(&mut yyframe[(7) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Str(s) => Some(s),
    _ => { yyerror(&@7, "unsupported: LOAD DATA FORMAT"); YYERROR(); None }
};
if v_format.is_some() {
    yyerror(&@7, "You have an error in your SQL syntax");
    YYERROR();
}
let mut v_dup = match std::mem::replace(&mut yyframe[(8) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => ast::OnDuplicateKeyHandlingType::Error,
    ast::Item::OnDuplicate(t) => t,
    _ => { yyerror(&@8, "unsupported: LOAD DATA duplicate handling"); YYERROR(); ast::OnDuplicateKeyHandlingType::Error }
};
let v_tbl = match std::mem::replace(&mut yyframe[(11) - 1].item, ast::Item::Empty) {
    ast::Item::TableName(t) => t,
    _ => { yyerror(&@11, "unsupported: LOAD DATA table"); YYERROR(); ast::TableName::default() }
};
let v_charset = match std::mem::replace(&mut yyframe[(12) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Str(s) => Some(s),
    _ => { yyerror(&@12, "unsupported: LOAD DATA charset"); YYERROR(); None }
};
let v_fields = match std::mem::replace(&mut yyframe[(13) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::FieldsClause(f) => Some(*f),
    _ => { yyerror(&@13, "unsupported: LOAD DATA FIELDS clause"); YYERROR(); None }
};
let v_lines = match std::mem::replace(&mut yyframe[(14) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::LinesClause(l) => Some(*l),
    _ => { yyerror(&@14, "unsupported: LOAD DATA LINES clause"); YYERROR(); None }
};
let v_ignore = match std::mem::replace(&mut yyframe[(15) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Int(n) => Some(n as u64),
    _ => { yyerror(&@15, "unsupported: LOAD DATA IGNORE LINES"); YYERROR(); None }
};
let v_cols = match std::mem::replace(&mut yyframe[(16) - 1].item, ast::Item::Empty) {
    ast::Item::ColumnNameOrUserVars(v) => v,
    _ => { yyerror(&@16, "unsupported: LOAD DATA column list"); YYERROR(); Vec::new() }
};
let v_assigns = match std::mem::replace(&mut yyframe[(17) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => Vec::new(),
    ast::Item::Assignments(a) => a,
    _ => { yyerror(&@17, "unsupported: LOAD DATA SET clause"); YYERROR(); Vec::new() }
};
let v_options = match std::mem::replace(&mut yyframe[(18) - 1].item, ast::Item::Empty) {
    ast::Item::LoadDataOpts(o) => o,
    _ => { yyerror(&@18, "unsupported: LOAD DATA options"); YYERROR(); Vec::new() }
};
if !v_options.is_empty() {
    yyerror(&@18, "You have an error in your SQL syntax");
    YYERROR();
}
let mut v_file_loc = ast::FileLocRef::ServerOrRemote;
if v_local {
    v_file_loc = ast::FileLocRef::Client;
    if v_dup == ast::OnDuplicateKeyHandlingType::Error {
        v_dup = ast::OnDuplicateKeyHandlingType::Ignore;
    }
}
let mut v_columns: Vec<ast::ColumnName> = Vec::new();
for v_cuv in &v_cols {
    if let Some(c) = &v_cuv.column_name {
        v_columns.push(c.clone());
    }
}
(yyval).statement = ast::Statement::LoadData(Box::new(ast::LoadDataStmt {
    low_priority: v_low,
    file_loc_ref: v_file_loc,
    path: v_path,
    format: v_format,
    on_duplicate: v_dup,
    table: v_tbl,
    charset: v_charset,
    fields_info: v_fields,
    lines_info: v_lines,
    ignore_lines: v_ignore,
    columns_and_user_vars: v_cols,
    column_assignments: v_assigns,
    columns: v_columns,
    options: v_options,
    offset: @1.first,
}));
}

LowPriorityOpt:
	{

// C: 		$$ = false

(yyval).item = ast::Item::Bool(false);
}
|	"LOW_PRIORITY"
	{

// C: 		$$ = true

(yyval).item = ast::Item::Bool(true);
}

FormatOpt:
	{

// C: 		$$ = (*string)(nil)

(yyval).item = ast::Item::Empty;
}
|	"FORMAT" stringLit
	{

// C: 		str := $2
// C: 		$$ = &str

let v_str: String = $2;
(yyval).item = ast::Item::Str(v_str);
}

IgnoreLines:
	{

// C: 		$$ = (*uint64)(nil)

(yyval).item = ast::Item::Empty;
}
|	"IGNORE" NUM "LINES"
	{

// C: 		v := getUint64FromNUM($2)
// C: 		$$ = &v

let v_num = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Int(n) => n,
    _ => { yyerror(&@2, "unsupported: LOAD DATA IGNORE count"); YYERROR(); 0 }
};
(yyval).item = ast::Item::Int(v_num);
}

CharsetOpt:
	{

// C: 		$$ = (*string)(nil)

(yyval).item = ast::Item::Empty;
}
|	"CHARACTER" "SET" CharsetName
	{

// C: 		v := $3
// C: 		$$ = &v

let v_cs: String = $3;
(yyval).item = ast::Item::Str(v_cs);
}

LocalOpt:
	{

// C: 		$$ = nil

(yyval).item = ast::Item::Bool(false);
}
|	"LOCAL"
	{

// C: 		$$ = $1

(yyval).item = ast::Item::Bool(true);
}

Fields:
	{

// C: 		$$ = (*ast.FieldsClause)(nil)

(yyval).item = ast::Item::Empty;
}
|	FieldsOrColumns FieldItemList
	{

// C: 		fieldsClause := &ast.FieldsClause{}
// C: 		fieldItems := $2.([]*ast.FieldItem)
// C: 		for _, item := range fieldItems {
// C: 			switch item.Type {
// C: 			case ast.Terminated:
// C: 				fieldsClause.Terminated = &item.Value
// C: 			case ast.Enclosed:
// C: 				fieldsClause.Enclosed = &item.Value
// C: 				fieldsClause.OptEnclosed = item.OptEnclosed
// C: 			case ast.Escaped:
// C: 				fieldsClause.Escaped = &item.Value
// C: 			case ast.DefinedNullBy:
// C: 				fieldsClause.DefinedNullBy = &item.Value
// C: 				fieldsClause.NullValueOptEnclosed = item.OptEnclosed
// C: 			}
// C: 		}
// C: 		$$ = fieldsClause

let v_items = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::FieldItems(v) => v,
    _ => { yyerror(&@2, "unsupported: LOAD DATA FIELDS items"); YYERROR(); Vec::new() }
};
let mut v_clause = ast::FieldsClause::default();
for v_item in v_items {
    match v_item.tp {
        ast::FieldItemType::Terminated => v_clause.terminated = Some(v_item.value),
        ast::FieldItemType::Enclosed => {
            v_clause.enclosed = Some(v_item.value);
            v_clause.opt_enclosed = v_item.opt_enclosed;
        }
        ast::FieldItemType::Escaped => v_clause.escaped = Some(v_item.value),
        ast::FieldItemType::DefinedNullBy => {
            v_clause.defined_null_by = Some(v_item.value);
            v_clause.null_value_opt_enclosed = v_item.opt_enclosed;
        }
    }
}
(yyval).item = ast::Item::FieldsClause(Box::new(v_clause));
}

FieldsOrColumns:
	"FIELDS"
|	"COLUMNS"

FieldItemList:
	FieldItemList FieldItem
	{

// C: 		fieldItems := $1.([]*ast.FieldItem)
// C: 		$$ = append(fieldItems, $2.(*ast.FieldItem))

let mut v_items = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::FieldItems(v) => v,
    _ => { yyerror(&@1, "unsupported: LOAD DATA FIELDS items"); YYERROR(); Vec::new() }
};
let v_item = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::FieldItem(v) => v,
    _ => { yyerror(&@2, "unsupported: LOAD DATA FIELDS item"); YYERROR(); ast::FieldItem::default() }
};
v_items.push(v_item);
(yyval).item = ast::Item::FieldItems(v_items);
}
|	FieldItem
	{

// C: 		fieldItems := make([]*ast.FieldItem, 1, 1)
// C: 		fieldItems[0] = $1.(*ast.FieldItem)
// C: 		$$ = fieldItems

let v_item = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::FieldItem(v) => v,
    _ => { yyerror(&@1, "unsupported: LOAD DATA FIELDS item"); YYERROR(); ast::FieldItem::default() }
};
(yyval).item = ast::Item::FieldItems(vec![v_item]);
}

FieldItem:
	"TERMINATED" "BY" FieldTerminator
	{

// C: 		$$ = &ast.FieldItem{
// C: 			Type:  ast.Terminated,
// C: 			Value: $3,
// C: 		}

let v_val: String = $3;
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::Terminated,
    value: v_val,
    opt_enclosed: false,
});
}
|	optionallyEnclosedBy FieldTerminator
	{

// C: 		str := $2
// C: 		if str != "\\" && len(str) > 1 {
// C: 			yylex.AppendError(ErrWrongFieldTerminators.GenWithStackByArgs())
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.FieldItem{
// C: 			Type:        ast.Enclosed,
// C: 			Value:       str,
// C: 			OptEnclosed: true,
// C: 		}

// 片 40：MySQL 26.10 把多字节 ENCLOSED 判为执行期 1083（非 1064），
// 语法层接受（探针确认）；不做长度错误。
let v_val: String = $2;
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::Enclosed,
    value: v_val,
    opt_enclosed: true,
});
}
|	"ENCLOSED" "BY" FieldTerminator
	{

// C: 		str := $3
// C: 		if str != "\\" && len(str) > 1 {
// C: 			yylex.AppendError(ErrWrongFieldTerminators.GenWithStackByArgs())
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.FieldItem{
// C: 			Type:  ast.Enclosed,
// C: 			Value: str,
// C: 		}

let v_val: String = $3;
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::Enclosed,
    value: v_val,
    opt_enclosed: false,
});
}
|	"ESCAPED" "BY" FieldTerminator
	{

// C: 		str := $3
// C: 		if str != "\\" && len(str) > 1 {
// C: 			yylex.AppendError(ErrWrongFieldTerminators.GenWithStackByArgs())
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.FieldItem{
// C: 			Type:  ast.Escaped,
// C: 			Value: str,
// C: 		}

let v_val: String = $3;
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::Escaped,
    value: v_val,
    opt_enclosed: false,
});
}
|	"DEFINED" "NULL" "BY" TextString
	{

// C: 		$$ = &ast.FieldItem{
// C: 			Type:  ast.DefinedNullBy,
// C: 			Value: $4.(*ast.TextString).Value,
// C: 		}

let v_val = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::Str(s) => s,
    _ => { yyerror(&@4, "unsupported: LOAD DATA DEFINED NULL BY value"); YYERROR(); String::new() }
};
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::DefinedNullBy,
    value: v_val,
    opt_enclosed: false,
});
}
|	"DEFINED" "NULL" "BY" TextString "OPTIONALLY" "ENCLOSED"
	{

// C: 		$$ = &ast.FieldItem{
// C: 			Type:        ast.DefinedNullBy,
// C: 			Value:       $4.(*ast.TextString).Value,
// C: 			OptEnclosed: true,
// C: 		}

let v_val = match std::mem::replace(&mut yyframe[(4) - 1].item, ast::Item::Empty) {
    ast::Item::Str(s) => s,
    _ => { yyerror(&@4, "unsupported: LOAD DATA DEFINED NULL BY value"); YYERROR(); String::new() }
};
(yyval).item = ast::Item::FieldItem(ast::FieldItem {
    tp: ast::FieldItemType::DefinedNullBy,
    value: v_val,
    opt_enclosed: true,
});
}

FieldTerminator:
	stringLit
|	hexLit
	{

// C: 		$$ = $1.(ast.BinaryLiteral).ToString()

let v_digits = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::BinaryLiteral(d) => d,
    _ => { yyerror(&@1, "unsupported: LOAD DATA hex terminator"); YYERROR(); String::new() }
};
let mut v_bytes: Vec<u8> = Vec::with_capacity(v_digits.len() / 2);
let v_bytes_slice = v_digits.as_bytes();
let mut v_i = 0usize;
while v_i + 1 < v_bytes_slice.len() {
    let v_hi = (v_bytes_slice[v_i] as char).to_digit(16).unwrap_or(0) as u8;
    let v_lo = (v_bytes_slice[v_i + 1] as char).to_digit(16).unwrap_or(0) as u8;
    v_bytes.push((v_hi << 4) | v_lo);
    v_i += 2;
}
let v_s = String::from_utf8_lossy(&v_bytes).into_owned();
$$ = v_s;
}
|	bitLit
	{

// C: 		$$ = $1.(ast.BinaryLiteral).ToString()

// bitLit 词法层已拒绝；保留防御性 Syntax。
yyerror(&@1, "You have an error in your SQL syntax");
YYERROR();
}

Lines:
	{

// C: 		$$ = (*ast.LinesClause)(nil)

(yyval).item = ast::Item::Empty;
}
|	"LINES" Starting LinesTerminated
	{

// C: 		$$ = &ast.LinesClause{Starting: $2.(*string), Terminated: $3.(*string)}

let v_starting = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Str(s) => Some(s),
    _ => { yyerror(&@2, "unsupported: LOAD DATA STARTING BY"); YYERROR(); None }
};
let v_terminated = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => None,
    ast::Item::Str(s) => Some(s),
    _ => { yyerror(&@3, "unsupported: LOAD DATA TERMINATED BY"); YYERROR(); None }
};
(yyval).item = ast::Item::LinesClause(Box::new(ast::LinesClause {
    starting: v_starting,
    terminated: v_terminated,
}));
}

Starting:
	{

// C: 		$$ = (*string)(nil)

(yyval).item = ast::Item::Empty;
}
|	"STARTING" "BY" FieldTerminator
	{

// C: 		s := $3
// C: 		$$ = &s

let v_s: String = $3;
(yyval).item = ast::Item::Str(v_s);
}

LinesTerminated:
	{

// C: 		$$ = (*string)(nil)

(yyval).item = ast::Item::Empty;
}
|	"TERMINATED" "BY" FieldTerminator
	{

// C: 		s := $3
// C: 		$$ = &s

let v_s: String = $3;
(yyval).item = ast::Item::Str(v_s);
}

LoadDataSetSpecOpt:
	{

// C: 		$$ = ([]*ast.Assignment)(nil)

(yyval).item = ast::Item::Empty;
}
|	"SET" LoadDataSetList
	{

// C: 		$$ = $2

(yyval).item = std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty);
}

LoadDataSetList:
	LoadDataSetList ',' LoadDataSetItem
	{

// C: 		l := $1.([]*ast.Assignment)
// C: 		$$ = append(l, $3.(*ast.Assignment))

let mut v_assigns = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Assignments(v) => v,
    _ => { yyerror(&@1, "unsupported: LOAD DATA SET list"); YYERROR(); Vec::new() }
};
let v_assign = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::Assignment(a) => a,
    _ => { yyerror(&@3, "unsupported: LOAD DATA SET item"); YYERROR(); ast::Assignment { column: ast::ColumnName::default(), expr: ast::Expr::Empty, offset: @1.first } }
};
v_assigns.push(v_assign);
(yyval).item = ast::Item::Assignments(v_assigns);
}
|	LoadDataSetItem
	{

// C: 		$$ = []*ast.Assignment{$1.(*ast.Assignment)}

let v_assign = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::Assignment(a) => a,
    _ => { yyerror(&@1, "unsupported: LOAD DATA SET item"); YYERROR(); ast::Assignment { column: ast::ColumnName::default(), expr: ast::Expr::Empty, offset: @1.first } }
};
(yyval).item = ast::Item::Assignments(vec![v_assign]);
}

LoadDataSetItem:
	SimpleIdent "=" ExprOrDefault
	{

// C: 		$$ = &ast.Assignment{
// C: 			Column: $1.(*ast.ColumnNameExpr).Name,
// C: 			Expr:   $3,
// C: 		}

let v_lhs: ast::Expr = $1;
let v_col = match v_lhs {
    ast::Expr::ColumnNameExpr(c) => c.name,
    _ => { yyerror(&@1, "unsupported: LOAD DATA SET column"); YYERROR(); ast::ColumnName::default() }
};
let v_expr: ast::Expr = $3;
(yyval).item = ast::Item::Assignment(ast::Assignment {
    column: v_col,
    expr: v_expr,
    offset: @1.first,
});
}

LoadDataOptionListOpt:
	{

// C: 		$$ = []*ast.LoadDataOpt{}

(yyval).item = ast::Item::LoadDataOpts(Vec::new());
}
|	"WITH" LoadDataOptionList
	{

// C: 		$$ = $2.([]*ast.LoadDataOpt)

(yyval).item = std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty);
}

LoadDataOptionList:
	LoadDataOption
	{

// C: 		$$ = []*ast.LoadDataOpt{$1.(*ast.LoadDataOpt)}

let v_opt = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::LoadDataOpt(o) => *o,
    _ => { yyerror(&@1, "unsupported: LOAD DATA option"); YYERROR(); ast::LoadDataOpt { name: String::new(), value: None } }
};
(yyval).item = ast::Item::LoadDataOpts(vec![v_opt]);
}
|	LoadDataOptionList ',' LoadDataOption
	{

// C: 		$$ = append($1.([]*ast.LoadDataOpt), $3.(*ast.LoadDataOpt))

let mut v_opts = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::LoadDataOpts(v) => v,
    _ => { yyerror(&@1, "unsupported: LOAD DATA option list"); YYERROR(); Vec::new() }
};
let v_opt = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::LoadDataOpt(o) => *o,
    _ => { yyerror(&@3, "unsupported: LOAD DATA option"); YYERROR(); ast::LoadDataOpt { name: String::new(), value: None } }
};
v_opts.push(v_opt);
(yyval).item = ast::Item::LoadDataOpts(v_opts);
}

LoadDataOption:
	identifier
	{

// C: 		$$ = &ast.LoadDataOpt{Name: strings.ToLower($1)}

let v_name: String = $1;
(yyval).item = ast::Item::LoadDataOpt(Box::new(ast::LoadDataOpt {
    name: v_name.to_ascii_lowercase(),
    value: None,
}));
}
|	identifier "=" SignedLiteral
	{

// C: 		$$ = &ast.LoadDataOpt{Name: strings.ToLower($1), Value: $3.(ast.ExprNode)}

let v_name: String = $1;
let v_val: ast::Expr = $3;
(yyval).item = ast::Item::LoadDataOpt(Box::new(ast::LoadDataOpt {
    name: v_name.to_ascii_lowercase(),
    value: Some(v_val),
}));
}

ImportIntoStmt:
	"IMPORT" "INTO" TableName ColumnNameOrUserVarListOptWithBrackets LoadDataSetSpecOpt "FROM" stringLit FormatOpt LoadDataOptionListOpt
	{

// C: 		$$ = &ast.ImportIntoStmt{
// C: 			Table:              $3.(*ast.TableName),
// C: 			ColumnsAndUserVars: $4.([]*ast.ColumnNameOrUserVar),
// C: 			ColumnAssignments:  $5.([]*ast.Assignment),
// C: 			Path:               $7,
// C: 			Format:             $8.(*string),
// C: 			Options:            $9.([]*ast.LoadDataOpt),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"IMPORT" "INTO" TableName ColumnNameOrUserVarListOptWithBrackets LoadDataSetSpecOpt "FROM" ImportFromSelectStmt LoadDataOptionListOpt
	/* LoadDataSetSpecOpt is used to avoid shift/reduce conflict, we don't support it actually */
	{

// C: 		st := &ast.ImportIntoStmt{
// C: 			Table:              $3.(*ast.TableName),
// C: 			ColumnsAndUserVars: $4.([]*ast.ColumnNameOrUserVar),
// C: 			Select:             $7.(ast.ResultSetNode),
// C: 			Options:            $8.([]*ast.LoadDataOpt),
// C: 		}
// C: 		for _, cu := range st.ColumnsAndUserVars {
// C: 			if cu.ColumnName == nil {
// C: 				yylex.AppendError(yylex.Errorf("Cannot use user variable(%s) in IMPORT INTO FROM SELECT statement.", cu.UserVar.Name))
// C: 				return 1
// C: 			}
// C: 		}
// C: 		if $5.([]*ast.Assignment) != nil {
// C: 			yylex.AppendError(yylex.Errorf("Cannot use SET clause in IMPORT INTO FROM SELECT statement."))
// C: 			return 1
// C: 		}
// C: 		$$ = st

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ImportFromSelectStmt:
	SelectStmt
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SetOprStmt
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SelectStmtWithClause
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SubSelect
	{

// C: 		var sel ast.ResultSetNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel.(ast.StmtNode)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/*********************************************************************
 * Lock/Unlock Tables
 * See http://dev.mysql.com/doc/refman/5.7/en/lock-tables.html
 * All the statement leaves empty. This is used to prevent mysqldump error.
 *********************************************************************/
UnlockTablesStmt:
	"UNLOCK" TablesTerminalSym
	{

// C: 		$$ = &ast.UnlockTablesStmt{}

(yyval).statement = ast::Statement::UnlockTables(Box::new(ast::UnlockTablesStmt {
    offset: @1.first,
}));
}

LockTablesStmt:
	"LOCK" TablesTerminalSym TableLockList
	{

// C: 		$$ = &ast.LockTablesStmt{
// C: 			TableLocks: $3.([]ast.TableLock),
// C: 		}

let v_locks = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TableLocks(l) => l,
    _ => { yyerror(&@3, "unsupported: LOCK TABLES list"); YYERROR(); Vec::new() }
};
(yyval).statement = ast::Statement::LockTables(Box::new(ast::LockTablesStmt {
    table_locks: v_locks,
    offset: @1.first,
}));
}

TablesTerminalSym:
	"TABLES"
|	"TABLE"

TableLock:
	TableName LockTableAliasOpt LockType
	{

// C: 		$$ = ast.TableLock{
// C: 			Table: $1.(*ast.TableName),
// C: 			Type:  $2.(model.TableLockType),
// C: 		}

let v_tbl = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::TableName(t) => t,
    _ => { yyerror(&@1, "unsupported: LOCK TABLE name"); YYERROR(); ast::TableName::default() }
};
let v_alias = match std::mem::replace(&mut yyframe[(2) - 1].item, ast::Item::Empty) {
    ast::Item::Empty => String::new(),
    ast::Item::Str(s) => s,
    _ => { yyerror(&@2, "unsupported: LOCK TABLE alias"); YYERROR(); String::new() }
};
let v_lock_type = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TableLockType(t) => t,
    _ => { yyerror(&@3, "unsupported: LOCK TABLE type"); YYERROR(); ast::TableLockType::Read }
};
(yyval).item = ast::Item::TableLock(ast::TableLock {
    table: v_tbl,
    alias: v_alias,
    lock_type: v_lock_type,
    offset: @1.first,
});
}

LockTableAliasOpt:
	{
(yyval).item = ast::Item::Empty;
}
|	"AS" Identifier
	{
let v_alias: String = $2;
(yyval).item = ast::Item::Str(v_alias);
}
|	Identifier
	{
let v_alias: String = $1;
(yyval).item = ast::Item::Str(v_alias);
}

LockType:
	"READ"
	{

// C: 		$$ = model.TableLockRead

(yyval).item = ast::Item::TableLockType(ast::TableLockType::Read);
}
|	"READ" "LOCAL"
	{

// C: 		$$ = model.TableLockReadLocal

(yyval).item = ast::Item::TableLockType(ast::TableLockType::ReadLocal);
}
|	"WRITE"
	{

// C: 		$$ = model.TableLockWrite

(yyval).item = ast::Item::TableLockType(ast::TableLockType::Write);
}
|	"WRITE" "LOCAL"
	{

// C: 		$$ = model.TableLockWriteLocal

// 片 40：MySQL 26.10 只接受 READ LOCAL；`WRITE LOCAL` 为 1064（探针确认）。
yyerror(&@2, "You have an error in your SQL syntax");
YYERROR();
}

TableLockList:
	TableLock
	{

// C: 		$$ = []ast.TableLock{$1.(ast.TableLock)}

let v_lock = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::TableLock(l) => l,
    _ => { yyerror(&@1, "unsupported: LOCK TABLE entry"); YYERROR(); ast::TableLock::default() }
};
(yyval).item = ast::Item::TableLocks(vec![v_lock]);
}
|	TableLockList ',' TableLock
	{

// C: 		$$ = append($1.([]ast.TableLock), $3.(ast.TableLock))

let mut v_locks = match std::mem::replace(&mut yyframe[(1) - 1].item, ast::Item::Empty) {
    ast::Item::TableLocks(l) => l,
    _ => { yyerror(&@1, "unsupported: LOCK TABLE list"); YYERROR(); Vec::new() }
};
let v_lock = match std::mem::replace(&mut yyframe[(3) - 1].item, ast::Item::Empty) {
    ast::Item::TableLock(l) => l,
    _ => { yyerror(&@3, "unsupported: LOCK TABLE entry"); YYERROR(); ast::TableLock::default() }
};
v_locks.push(v_lock);
(yyval).item = ast::Item::TableLocks(v_locks);
}

/********************************************************************
 * Non-transactional Delete Statement
 * Split a SQL on a column. Used for bulk delete that doesn't need ACID.
 *******************************************************************/
NonTransactionalDMLStmt:
	"BATCH" OptionalShardColumn "LIMIT" NUM DryRunOptions ShardableStmt
	{

// C: 		$$ = &ast.NonTransactionalDMLStmt{
// C: 			DryRun:      $5.(int),
// C: 			ShardColumn: $2.(*ast.ColumnName),
// C: 			Limit:       getUint64FromNUM($4),
// C: 			DMLStmt:     $6.(ast.ShardableDMLStmt),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ShardableStmt:
	DeleteFromStmt
|	UpdateStmt
|	InsertIntoStmt
|	ReplaceIntoStmt

DryRunOptions:
	{

// C: 		$$ = ast.NoDryRun

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DRY" "RUN"
	{

// C: 		$$ = ast.DryRunSplitDml

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DRY" "RUN" "QUERY"
	{

// C: 		$$ = ast.DryRunQuery

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

OptionalShardColumn:
	{

// C: 		$$ = (*ast.ColumnName)(nil)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ON" ColumnName
	{

// C: 		$$ = $2.(*ast.ColumnName)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/********************************************************************
 * OptimizeTableStmt
 *
 * OPTIMIZE [NO_WRITE_TO_BINLOG | LOCAL]
 *     TABLE tbl_name [, tbl_name] ...
 *******************************************************************/
OptimizeTableStmt:
	"OPTIMIZE" NoWriteToBinLogAliasOpt TableOrTables TableNameList
	{

// C: 		$$ = &ast.OptimizeTableStmt{
// C: 			Tables:          $4.([]*ast.TableName),
// C: 			NoWriteToBinLog: $2.(bool),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/********************************************************************
 * Kill Statement
 * See https://dev.mysql.com/doc/refman/5.7/en/kill.html
 *******************************************************************/
KillStmt:
	KillOrKillTiDB NUM
	{

// C: 		$$ = &ast.KillStmt{
// C: 			ConnectionID:  getUint64FromNUM($2),
// C: 			TiDBExtension: $1.(bool),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	KillOrKillTiDB "CONNECTION" NUM
	{

// C: 		$$ = &ast.KillStmt{
// C: 			ConnectionID:  getUint64FromNUM($3),
// C: 			TiDBExtension: $1.(bool),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	KillOrKillTiDB "QUERY" NUM
	{

// C: 		$$ = &ast.KillStmt{
// C: 			ConnectionID:  getUint64FromNUM($3),
// C: 			Query:         true,
// C: 			TiDBExtension: $1.(bool),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	KillOrKillTiDB BuiltinFunction
	{

// C: 		$$ = &ast.KillStmt{
// C: 			TiDBExtension: $1.(bool),
// C: 			Expr:          $2,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

KillOrKillTiDB:
	"KILL"
	{

// C: 		$$ = false

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
/* KILL TIDB is a special grammar extension in TiDB, it can be used only when
   the client connect to TiDB directly, not proxied under LVS. */
|	"KILL" "TIDB"
	{

// C: 		$$ = true

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

LoadStatsStmt:
	"LOAD" "STATS" stringLit
	{

// C: 		$$ = &ast.LoadStatsStmt{
// C: 			Path: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

LockStatsStmt:
	"LOCK" "STATS" TableNameList
	{

// C: 		$$ = &ast.LockStatsStmt{
// C: 			Tables: $3.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCK" "STATS" TableName "PARTITION" PartitionNameList
	{

// C: 		x := $3.(*ast.TableName)
// C: 		x.PartitionNames = $5.([]model.CIStr)
// C: 		$$ = &ast.LockStatsStmt{
// C: 			Tables: []*ast.TableName{x},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"LOCK" "STATS" TableName "PARTITION" '(' PartitionNameList ')'
	{

// C: 		x := $3.(*ast.TableName)
// C: 		x.PartitionNames = $6.([]model.CIStr)
// C: 		$$ = &ast.LockStatsStmt{
// C: 			Tables: []*ast.TableName{x},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

UnlockStatsStmt:
	"UNLOCK" "STATS" TableNameList
	{

// C: 		$$ = &ast.UnlockStatsStmt{
// C: 			Tables: $3.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"UNLOCK" "STATS" TableName "PARTITION" PartitionNameList
	{

// C: 		x := $3.(*ast.TableName)
// C: 		x.PartitionNames = $5.([]model.CIStr)
// C: 		$$ = &ast.UnlockStatsStmt{
// C: 			Tables: []*ast.TableName{x},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"UNLOCK" "STATS" TableName "PARTITION" '(' PartitionNameList ')'
	{

// C: 		x := $3.(*ast.TableName)
// C: 		x.PartitionNames = $6.([]model.CIStr)
// C: 		$$ = &ast.UnlockStatsStmt{
// C: 			Tables: []*ast.TableName{x},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropPolicyStmt:
	"DROP" "PLACEMENT" "POLICY" IfExists PolicyName
	{

// C: 		$$ = &ast.DropPlacementPolicyStmt{
// C: 			IfExists:   $4.(bool),
// C: 			PolicyName: model.NewCIStr($5),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CreateResourceGroupStmt:
	"CREATE" "RESOURCE" "GROUP" IfNotExists ResourceGroupName ResourceGroupOptionList
	{

// C: 		$$ = &ast.CreateResourceGroupStmt{
// C: 			IfNotExists:             $4.(bool),
// C: 			ResourceGroupName:       model.NewCIStr($5),
// C: 			ResourceGroupOptionList: $6.([]*ast.ResourceGroupOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterResourceGroupStmt:
	"ALTER" "RESOURCE" "GROUP" IfExists ResourceGroupName ResourceGroupOptionList
	{

// C: 		$$ = &ast.AlterResourceGroupStmt{
// C: 			IfExists:                $4.(bool),
// C: 			ResourceGroupName:       model.NewCIStr($5),
// C: 			ResourceGroupOptionList: $6.([]*ast.ResourceGroupOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropResourceGroupStmt:
	"DROP" "RESOURCE" "GROUP" IfExists ResourceGroupName
	{

// C: 		$$ = &ast.DropResourceGroupStmt{
// C: 			IfExists:          $4.(bool),
// C: 			ResourceGroupName: model.NewCIStr($5),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CreatePolicyStmt:
	"CREATE" OrReplace "PLACEMENT" "POLICY" IfNotExists PolicyName PlacementOptionList
	{

// C: 		$$ = &ast.CreatePlacementPolicyStmt{
// C: 			OrReplace:        $2.(bool),
// C: 			IfNotExists:      $5.(bool),
// C: 			PolicyName:       model.NewCIStr($6),
// C: 			PlacementOptions: $7.([]*ast.PlacementOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterPolicyStmt:
	"ALTER" "PLACEMENT" "POLICY" IfExists PolicyName PlacementOptionList
	{

// C: 		$$ = &ast.AlterPlacementPolicyStmt{
// C: 			IfExists:         $4.(bool),
// C: 			PolicyName:       model.NewCIStr($5),
// C: 			PlacementOptions: $6.([]*ast.PlacementOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/********************************************************************************************
 *
 *  Create Sequence Statement
 *
 *  Example:
 *	CREATE [TEMPORARY] SEQUENCE [IF NOT EXISTS] sequence_name
 *	[ INCREMENT [ BY | = ] increment ]
 *	[ MINVALUE [=] minvalue | NO MINVALUE | NOMINVALUE ]
 *	[ MAXVALUE [=] maxvalue | NO MAXVALUE | NOMAXVALUE ]
 *	[ START [ WITH | = ] start ]
 *	[ CACHE [=] cache | NOCACHE | NO CACHE]
 *	[ CYCLE | NOCYCLE | NO CYCLE]
 *	[table_options]
 ********************************************************************************************/
CreateSequenceStmt:
	"CREATE" "SEQUENCE" IfNotExists TableName CreateSequenceOptionListOpt CreateTableOptionListOpt
	{

// C: 		$$ = &ast.CreateSequenceStmt{
// C: 			IfNotExists: $3.(bool),
// C: 			Name:        $4.(*ast.TableName),
// C: 			SeqOptions:  $5.([]*ast.SequenceOption),
// C: 			TblOptions:  $6.([]*ast.TableOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CreateSequenceOptionListOpt:
	{

// C: 		$$ = []*ast.SequenceOption{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SequenceOptionList

SequenceOptionList:
	SequenceOption
	{

// C: 		$$ = []*ast.SequenceOption{$1.(*ast.SequenceOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SequenceOptionList SequenceOption
	{

// C: 		$$ = append($1.([]*ast.SequenceOption), $2.(*ast.SequenceOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SequenceOption:
	"INCREMENT" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceOptionIncrementBy, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INCREMENT" "BY" SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceOptionIncrementBy, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"START" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceStartWith, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"START" "WITH" SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceStartWith, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MINVALUE" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceMinValue, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOMINVALUE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoMinValue}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NO" "MINVALUE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoMinValue}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"MAXVALUE" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceMaxValue, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOMAXVALUE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoMaxValue}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NO" "MAXVALUE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoMaxValue}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CACHE" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceCache, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOCACHE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoCache}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NO" "CACHE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoCache}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"CYCLE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceCycle}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOCYCLE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoCycle}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NO" "CYCLE"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceNoCycle}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SignedNum:
	Int64Num
|	'+' Int64Num
	{

// C: 		$$ = $2

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	'-' NUM
	{

// C: 		unsigned_num := getUint64FromNUM($2)
// C: 		if unsigned_num > 9223372036854775808 {
// C: 			yylex.AppendError(yylex.Errorf("the Signed Value should be at the range of [-9223372036854775808, 9223372036854775807]."))
// C: 			return 1
// C: 		} else if unsigned_num == 9223372036854775808 {
// C: 			signed_one := int64(1)
// C: 			$$ = signed_one << 63
// C: 		} else {
// C: 			$$ = -int64(unsigned_num)
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropSequenceStmt:
	"DROP" "SEQUENCE" IfExists TableNameList
	{

// C: 		$$ = &ast.DropSequenceStmt{
// C: 			IfExists:  $3.(bool),
// C: 			Sequences: $4.([]*ast.TableName),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/********************************************************************************************
 *
 *  Alter Sequence Statement
 *
 *  Example:
 *	ALTER SEQUENCE [IF EXISTS] sequence_name
 *	[ INCREMENT [ BY | = ] increment ]
 *	[ MINVALUE [=] minvalue | NO MINVALUE | NOMINVALUE ]
 *	[ MAXVALUE [=] maxvalue | NO MAXVALUE | NOMAXVALUE ]
 *	[ START [ WITH | = ] start ]
 *	[ CACHE [=] cache | NOCACHE | NO CACHE]
 *	[ CYCLE | NOCYCLE | NO CYCLE]
 *	[ RESTART [WITH | = ] restart ]
 ********************************************************************************************/
AlterSequenceStmt:
	"ALTER" "SEQUENCE" IfExists TableName AlterSequenceOptionList
	{

// C: 		$$ = &ast.AlterSequenceStmt{
// C: 			IfExists:   $3.(bool),
// C: 			Name:       $4.(*ast.TableName),
// C: 			SeqOptions: $5.([]*ast.SequenceOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterSequenceOptionList:
	AlterSequenceOption
	{

// C: 		$$ = []*ast.SequenceOption{$1.(*ast.SequenceOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	AlterSequenceOptionList AlterSequenceOption
	{

// C: 		$$ = append($1.([]*ast.SequenceOption), $2.(*ast.SequenceOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

AlterSequenceOption:
	SequenceOption
|	"RESTART"
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceRestart}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESTART" EqOpt SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceRestartWith, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESTART" "WITH" SignedNum
	{

// C: 		$$ = &ast.SequenceOption{Tp: ast.SequenceRestartWith, IntValue: $3.(int64)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

EncryptionOpt:
	stringLit
	{

// C: 		// Parse it but will ignore it
// C: 		switch $1 {
// C: 		case "Y", "y":
// C: 			yylex.AppendError(yylex.Errorf("The ENCRYPTION clause is parsed but ignored by all storage engines."))
// C: 			parser.lastErrorAsWarn()
// C: 		case "N", "n":
// C: 			break
// C: 		default:
// C: 			yylex.AppendError(ErrWrongValue.GenWithStackByArgs("argument (should be Y or N)", $1))
// C: 			return 1
// C: 		}
// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ValuesStmtList:
	RowStmt
	{

// C: 		$$ = append([]*ast.RowExpr{}, $1.(*ast.RowExpr))

// 片 38：`VALUES` 行清单（`RowStmt` 返回 `Expr::RowExpr`）。
let v_vsl_item: ast::Item = $1;
let v_vsl_row = match v_vsl_item {
    ast::Item::Expr(ast::Expr::RowExpr(r)) => r,
    _ => {
        yyerror(&@1, "unsupported: VALUES row");
        YYERROR();
        ast::RowExpr::default()
    }
};
(yyval).item = ast::Item::Rows(vec![v_vsl_row]);
}
|	ValuesStmtList ',' RowStmt
	{

// C: 		$$ = append($1.([]*ast.RowExpr), $3.(*ast.RowExpr))

// 片 38：追加一行。
let mut v_vsl_rows = match yyframe[(1) - 1].take_rows() {
    Some(r) => r,
    None => {
        yyerror(&@1, "unsupported: VALUES row list");
        YYERROR();
        Vec::new()
    }
};
let v_vsl_item2: ast::Item = $3;
match v_vsl_item2 {
    ast::Item::Expr(ast::Expr::RowExpr(r)) => v_vsl_rows.push(r),
    _ => {
        yyerror(&@3, "unsupported: VALUES row");
        YYERROR();
    }
}
(yyval).item = ast::Item::Rows(v_vsl_rows);
}

RowStmt:
	"ROW" RowValue
	{

// C: 		$$ = &ast.RowExpr{Values: $2.([]ast.ExprNode)}

// 片 38：`ROW(v1, v2, …)` 行（VALUES 语句专用；`RowValue` 返回
// `Item::ExprList`）。offset 取 ROW 起点。
let v_rs_vals = match yyframe[(2) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@2, "unsupported: VALUES row");
        YYERROR();
        Vec::new()
    }
};
(yyval).item = ast::Item::Expr(ast::Expr::RowExpr(ast::RowExpr {
    values: v_rs_vals,
    offset: @1.first,
}));
}

/********************************************************************
 *
 * Plan Replayer Statement
 *
 * PLAN REPLAYER
 * 		[DUMP EXPLAIN
 *			[ANALYZE]
 *			{ExplainableStmt
 *			| [WHERE where_condition]
 *			  [ORDER BY {col_name | expr | position}
 *    			[ASC | DESC], ... [WITH ROLLUP]]
 *  		  [LIMIT {[offset,] row_count | row_count OFFSET offset}]}
 *			| 'file_name'
 *		| LOAD 'file_name'
 *		| CAPTURE `sql_digest` `plan_digest`]
 *******************************************************************/
PlanReplayerStmt:
	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" ExplainableStmt
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    $6,
// C: 			Analyze: false,
// C: 			Load:    false,
// C: 			File:    "",
// C: 			Where:   nil,
// C: 			OrderBy: nil,
// C: 			Limit:   nil,
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		x.Stmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" "ANALYZE" ExplainableStmt
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    $7,
// C: 			Analyze: true,
// C: 			Load:    false,
// C: 			File:    "",
// C: 			Where:   nil,
// C: 			OrderBy: nil,
// C: 			Limit:   nil,
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		startOffset := parser.startOffset(&yyS[yypt])
// C: 		x.Stmt.SetText(parser.lexer.client, strings.TrimSpace(parser.src[startOffset:]))

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" "SLOW" "QUERY" WhereClauseOptional OrderByOptional SelectStmtLimitOpt
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    nil,
// C: 			Analyze: false,
// C: 			Load:    false,
// C: 			File:    "",
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		if $8 != nil {
// C: 			x.Where = $8.(ast.ExprNode)
// C: 		}
// C: 		if $9 != nil {
// C: 			x.OrderBy = $9.(*ast.OrderByClause)
// C: 		}
// C: 		if $10 != nil {
// C: 			x.Limit = $10.(*ast.Limit)
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" "ANALYZE" "SLOW" "QUERY" WhereClauseOptional OrderByOptional SelectStmtLimitOpt
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    nil,
// C: 			Analyze: true,
// C: 			Load:    false,
// C: 			File:    "",
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		if $9 != nil {
// C: 			x.Where = $9.(ast.ExprNode)
// C: 		}
// C: 		if $10 != nil {
// C: 			x.OrderBy = $10.(*ast.OrderByClause)
// C: 		}
// C: 		if $11 != nil {
// C: 			x.Limit = $11.(*ast.Limit)
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" stringLit
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    nil,
// C: 			Analyze: false,
// C: 			Load:    false,
// C: 			File:    $6,
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "DUMP" PlanReplayerDumpOpt "EXPLAIN" "ANALYZE" stringLit
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    nil,
// C: 			Analyze: true,
// C: 			Load:    false,
// C: 			File:    $7,
// C: 		}
// C: 		if $4 != nil {
// C: 			x.HistoricalStatsInfo = $4.(*ast.AsOfClause)
// C: 		}
// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "LOAD" stringLit
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:    nil,
// C: 			Analyze: false,
// C: 			Load:    true,
// C: 			File:    $4,
// C: 			Where:   nil,
// C: 			OrderBy: nil,
// C: 			Limit:   nil,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "CAPTURE" stringLit stringLit
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:       nil,
// C: 			Analyze:    false,
// C: 			Capture:    true,
// C: 			SQLDigest:  $4,
// C: 			PlanDigest: $5,
// C: 			Where:      nil,
// C: 			OrderBy:    nil,
// C: 			Limit:      nil,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "REPLAYER" "CAPTURE" "REMOVE" stringLit stringLit
	{

// C: 		x := &ast.PlanReplayerStmt{
// C: 			Stmt:       nil,
// C: 			Analyze:    false,
// C: 			Remove:     true,
// C: 			SQLDigest:  $5,
// C: 			PlanDigest: $6,
// C: 			Where:      nil,
// C: 			OrderBy:    nil,
// C: 			Limit:      nil,
// C: 		}

// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

PlanReplayerDumpOpt:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WITH" "STATS" AsOfClause
	{

// C: 		$$ = $3.(*ast.AsOfClause)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/* Stored PROCEDURE parameter declaration list */
OptSpPdparams:
	/* Empty */
	{

// C: 		$$ = []*ast.StoreParameter{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SpPdparams
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SpPdparams:
	SpPdparams ',' SpPdparam
	{

// C: 		l := $1.([]*ast.StoreParameter)
// C: 		l = append(l, $3.(*ast.StoreParameter))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SpPdparam
	{

// C: 		$$ = []*ast.StoreParameter{$1.(*ast.StoreParameter)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SpPdparam:
	SpOptInout Identifier Type
	{

// C: 		x := &ast.StoreParameter{
// C: 			Paramstatus: $1.(int),
// C: 			ParamType:   $3.(*types.FieldType),
// C: 			ParamName:   $2,
// C: 		}
// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SpOptInout:
	/* Empty */
	{

// C: 		$$ = ast.MODE_IN

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"IN"
	{

// C: 		$$ = ast.MODE_IN

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"OUT"
	{

// C: 		$$ = ast.MODE_OUT

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"INOUT"
	{

// C: 		$$ = ast.MODE_INOUT

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureStatementStmt:
	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SetStmt
|	UpdateStmt
|	UseStmt
|	InsertIntoStmt
|	ReplaceIntoStmt
|	CommitStmt
|	RollbackStmt
|	ExplainStmt
|	SetOprStmt
|	DeleteFromStmt
|	AnalyzeTableStmt
|	TruncateTableStmt

ProcedureCursorSelectStmt:
	SelectStmt
|	SelectStmtWithClause
|	SubSelect
	{

// C: 		var sel ast.StmtNode
// C: 		switch x := $1.(*ast.SubqueryExpr).Query.(type) {
// C: 		case *ast.SelectStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		case *ast.SetOprStmt:
// C: 			x.IsInBraces = true
// C: 			sel = x
// C: 		}
// C: 		$$ = sel

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SetOprStmt

ProcedureUnlabeledBlock:
	ProcedureBlockContent
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureDeclIdents:
	Identifier
	{

// C: 		$$ = []string{strings.ToLower($1)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureDeclIdents ',' Identifier
	{

// C: 		l := $1.([]string)
// C: 		l = append(l, strings.ToLower($3))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureOptDefault:
	/* Empty */
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DEFAULT" Expression
	{

// C: 		$$ = $2

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureDecl:
	"DECLARE" ProcedureDeclIdents Type ProcedureOptDefault
	{

// C: 		x := &ast.ProcedureDecl{
// C: 			DeclNames: $2.([]string),
// C: 			DeclType:  $3.(*types.FieldType),
// C: 		}
// C: 		if $4 != nil {
// C: 			x.DeclDefault = $4.(ast.ExprNode)
// C: 		}
// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DECLARE" identifier "CURSOR" "FOR" ProcedureCursorSelectStmt
	{

// C: 		name := strings.ToLower($2)
// C: 		$$ = &ast.ProcedureCursor{
// C: 			CurName:      name,
// C: 			Selectstring: $5.(ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DECLARE" ProcedureHandlerType "HANDLER" "FOR" ProcedureHcondList ProcedureProcStmt
	{

// C: 		$$ = &ast.ProcedureErrorControl{
// C: 			ControlHandle: $2.(int),
// C: 			ErrorCon:      $5.([]ast.ErrNode),
// C: 			Operate:       $6.(ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureHandlerType:
	"CONTINUE"
	{

// C: 		$$ = ast.PROCEDUR_CONTINUE

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"EXIT"
	{

// C: 		$$ = ast.PROCEDUR_EXIT

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureHcondList:
	ProcedureHcond
	{

// C: 		$$ = []ast.ErrNode{$1.(ast.ErrNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureHcondList ',' ProcedureHcond
	{

// C: 		l := $1.([]ast.ErrNode)
// C: 		l = append(l, $3.(ast.ErrNode))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureHcond:
	ProcedurceCond
	{

// C: 		$$ = $1.(ast.ErrNode)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SQLWARNING"
	/* SQLSTATEs 01??? */
	{

// C: 		$$ = &ast.ProcedureErrorCon{
// C: 			ErrorCon: ast.PROCEDUR_SQLWARNING,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"NOT" "FOUND"
	/* SQLSTATEs 02??? */
	{

// C: 		$$ = &ast.ProcedureErrorCon{
// C: 			ErrorCon: ast.PROCEDUR_NOT_FOUND,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SQLEXCEPTION"
	/* All other SQLSTATEs */
	{

// C: 		$$ = &ast.ProcedureErrorCon{
// C: 			ErrorCon: ast.PROCEDUR_SQLEXCEPTION,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedurceCond:
	NUM
	{

// C: 		$$ = &ast.ProcedureErrorVal{
// C: 			ErrorNum: getUint64FromNUM($1),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SQLSTATE" optValue stringLit
	{

// C: 		$$ = &ast.ProcedureErrorState{
// C: 			CodeStatus: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

optValue:
	{}
|	"VALUE"

ProcedureOpenCur:
	"OPEN" identifier
	{

// C: 		name := strings.ToLower($2)
// C: 		$$ = &ast.ProcedureOpenCur{
// C: 			CurName: name,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureFetchInto:
	"FETCH" ProcedureOptFetchNo identifier "INTO" ProcedureFetchList
	{

// C: 		name := strings.ToLower($3)
// C: 		$$ = &ast.ProcedureFetchInto{
// C: 			CurName:   name,
// C: 			Variables: $5.([]string),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureCloseCur:
	"CLOSE" identifier
	{

// C: 		name := strings.ToLower($2)
// C: 		$$ = &ast.ProcedureCloseCur{
// C: 			CurName: name,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureOptFetchNo:

/* Empty */
|	"NEXT" "FROM"
|	"FROM"

ProcedureFetchList:
	identifier
	{

// C: 		$$ = []string{strings.ToLower($1)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureFetchList ',' identifier
	{

// C: 		l := $1.([]string)
// C: 		l = append(l, strings.ToLower($3))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureDeclsOpt:
	/* Empty */
	{

// C: 		$$ = []ast.DeclNode{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureDecls
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureDecls:
	ProcedureDecl ';'
	{

// C: 		$$ = []ast.DeclNode{$1.(ast.DeclNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureDecls ProcedureDecl ';'
	{

// C: 		l := $1.([]ast.DeclNode)
// C: 		l = append(l, $2.(ast.DeclNode))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureProcStmts:
	/* Empty */
	{

// C: 		$$ = []ast.StmtNode{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureProcStmts ProcedureProcStmt ';'
	{

// C: 		l := $1.([]ast.StmtNode)
// C: 		l = append(l, $2.(ast.StmtNode))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureProcStmt1s:
	ProcedureProcStmt ';'
	{

// C: 		$$ = []ast.StmtNode{$1.(ast.StmtNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureProcStmt1s ProcedureProcStmt ';'
	{

// C: 		l := $1.([]ast.StmtNode)
// C: 		l = append(l, $2.(ast.StmtNode))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureBlockContent:
	"BEGIN" ProcedureDeclsOpt ProcedureProcStmts "END"
	{

// C: 		x := &ast.ProcedureBlock{
// C: 			ProcedureVars:      $2.([]ast.DeclNode),
// C: 			ProcedureProcStmts: $3.([]ast.StmtNode),
// C: 		}
// C: 		$$ = x

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureIfstmt:
	"IF" ProcedureIf "END" "IF"
	{

// C: 		$$ = &ast.ProcedureIfInfo{
// C: 			IfBody: $2.(*ast.ProcedureIfBlock),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureIf:
	Expression "THEN" ProcedureProcStmt1s procedurceElseIfs
	{

// C: 		ifBlock := &ast.ProcedureIfBlock{
// C: 			IfExpr:           $1.(ast.ExprNode),
// C: 			ProcedureIfStmts: $3.([]ast.StmtNode),
// C: 		}
// C: 		if $4 != nil {
// C: 			ifBlock.ProcedureElseStmt = $4.(ast.StmtNode)
// C: 		}
// C: 		$$ = ifBlock

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

procedurceElseIfs:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ELSEIF" ProcedureIf
	{

// C: 		$$ = &ast.ProcedureElseIfBlock{
// C: 			ProcedureIfStmt: $2.(*ast.ProcedureIfBlock),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ELSE" ProcedureProcStmt1s
	{

// C: 		$$ = &ast.ProcedureElseBlock{
// C: 			ProcedureIfStmts: $2.([]ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureCaseStmt:
	ProcedureSimpleCase
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	ProcedureSearchedCase
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SimpleWhenThenList:
	SimpleWhenThen
	{

// C: 		$$ = []*ast.SimpleWhenThenStmt{$1.(*ast.SimpleWhenThenStmt)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SimpleWhenThenList SimpleWhenThen
	{

// C: 		l := $1.([]*ast.SimpleWhenThenStmt)
// C: 		l = append(l, $2.(*ast.SimpleWhenThenStmt))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SearchedWhenThenList:
	SearchWhenThen
	{

// C: 		$$ = []*ast.SearchWhenThenStmt{$1.(*ast.SearchWhenThenStmt)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	SearchedWhenThenList SearchWhenThen
	{

// C: 		l := $1.([]*ast.SearchWhenThenStmt)
// C: 		l = append(l, $2.(*ast.SearchWhenThenStmt))
// C: 		$$ = l

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SimpleWhenThen:
	"WHEN" Expression "THEN" ProcedureProcStmt1s
	{

// C: 		$$ = &ast.SimpleWhenThenStmt{
// C: 			Expr:           $2.(ast.ExprNode),
// C: 			ProcedureStmts: $4.([]ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

SearchWhenThen:
	"WHEN" Expression "THEN" ProcedureProcStmt1s
	{

// C: 		$$ = &ast.SearchWhenThenStmt{
// C: 			Expr:           $2.(ast.ExprNode),
// C: 			ProcedureStmts: $4.([]ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ElseCaseOpt:
	{

// C: 		$$ = nil

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ELSE" ProcedureProcStmt1s
	{

// C: 		$$ = $2.([]ast.StmtNode)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureSimpleCase:
	"CASE" Expression SimpleWhenThenList ElseCaseOpt "END" "CASE"
	{

// C: 		caseStmt := &ast.SimpleCaseStmt{
// C: 			Condition: $2.(ast.ExprNode),
// C: 			WhenCases: $3.([]*ast.SimpleWhenThenStmt),
// C: 		}
// C: 		if $4 != nil {
// C: 			caseStmt.ElseCases = $4.([]ast.StmtNode)
// C: 		}
// C: 		$$ = caseStmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureSearchedCase:
	"CASE" SearchedWhenThenList ElseCaseOpt "END" "CASE"
	{

// C: 		caseStmt := &ast.SearchCaseStmt{
// C: 			WhenCases: $2.([]*ast.SearchWhenThenStmt),
// C: 		}
// C: 		if $3 != nil {
// C: 			caseStmt.ElseCases = $3.([]ast.StmtNode)
// C: 		}
// C: 		$$ = caseStmt

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureUnlabelLoopBlock:
	ProcedureUnlabelLoopStmt
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureUnlabelLoopStmt:
	"WHILE" Expression "DO" ProcedureProcStmt1s "END" "WHILE"
	{

// C: 		$$ = &ast.ProcedureWhileStmt{
// C: 			Condition: $2.(ast.ExprNode),
// C: 			Body:      $4.([]ast.StmtNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"REPEAT" ProcedureProcStmt1s "UNTIL" Expression "END" "REPEAT"
	{

// C: 		$$ = &ast.ProcedureRepeatStmt{
// C: 			Body:      $2.([]ast.StmtNode),
// C: 			Condition: $4.(ast.ExprNode),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureLabeledBlock:
	identifier ':' ProcedureBlockContent ProcedurceLabelOpt
	{

// C: 		labelBlock := &ast.ProcedureLabelBlock{
// C: 			LabelName: $1,
// C: 			Block:     $3.(*ast.ProcedureBlock),
// C: 		}
// C: 		if $4 != "" && ($1 != $4) {
// C: 			labelBlock.LabelError = true
// C: 			labelBlock.LabelEnd = $4
// C: 		}
// C: 		$$ = labelBlock

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedurceLabelOpt:
	/* Empty  */
	{

// C: 		$$ = ""

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	identifier
	{

// C: 		$$ = $1

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedurelabeledLoopStmt:
	identifier ':' ProcedureUnlabelLoopStmt ProcedurceLabelOpt
	{

// C: 		labelLoop := &ast.ProcedureLabelLoop{
// C: 			LabelName: $1,
// C: 			Block:     $3.(ast.StmtNode),
// C: 		}
// C: 		if $4 != "" && ($1 != $4) {
// C: 			labelLoop.LabelError = true
// C: 			labelLoop.LabelEnd = $4
// C: 		}
// C: 		$$ = labelLoop

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureIterate:
	"ITERATE" identifier
	{

// C: 		$$ = &ast.ProcedureJump{
// C: 			Name:    $2,
// C: 			IsLeave: false,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureLeave:
	"LEAVE" identifier
	{

// C: 		$$ = &ast.ProcedureJump{
// C: 			Name:    $2,
// C: 			IsLeave: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

ProcedureProcStmt:
	ProcedureStatementStmt
|	ProcedureUnlabeledBlock
|	ProcedureIfstmt
|	ProcedureCaseStmt
|	ProcedureUnlabelLoopBlock
|	ProcedureOpenCur
|	ProcedureCloseCur
|	ProcedureFetchInto
|	ProcedureLabeledBlock
|	ProcedurelabeledLoopStmt
|	ProcedureIterate
|	ProcedureLeave

/********************************************************************************************
 *
 *  Create Procedure Statement
 *
 *  Example:
 *	CREATE
 *  [DEFINER = user]
 *  PROCEDURE [IF NOT EXISTS] sp_name ([proc_parameter[,...]])
 *  routine_body
 *  proc_parameter:
 *  [ IN | OUT | INOUT ] param_name type
 *  func_parameter:
 *  param_name type
 *  type:
 *  Any valid MySQL data type
 * routine_body:
 *  Valid SQL routine statement
 ********************************************************************************************/
CreateProcedureStmt:
	"CREATE" "PROCEDURE" IfNotExists TableName '(' ')' ProcedureStatementStmt
	{

// C: 		x := &ast.ProcedureInfo{
// C: 			IfNotExists:    $3.(bool),
// C: 			ProcedureName:  $4.(*ast.TableName),
// C: 			ProcedureParam: $6.([]*ast.StoreParameter),
// C: 			ProcedureBody:  $8,
// C: 		}

// 片 41：单语句 routine body 形态（MySQL 26.10 regress：`CREATE PROCEDURE
// p1() DELETE ...` / `SELECT ... UNION ...`；`BEGIN ... END` 复合块未纳入）。
let v_cp_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_cp_name = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: procedure name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_cp_body: ast::Statement = $7;
match v_cp_body {
    ast::Statement::Unsupported | ast::Statement::Empty => {
        yyerror(&@7, "unsupported: procedure body");
        YYERROR();
    }
    _ => {}
}
(yyval).statement = ast::Statement::CreateProcedure(Box::new(ast::CreateProcedureStmt {
    if_not_exists: v_cp_ine,
    name: v_cp_name,
    body: Box::new(v_cp_body),
    offset: @1.first,
}));
}

/********************************************************************************************
*  DROP PROCEDURE  [IF EXISTS] sp_name
********************************************************************************************/
DropProcedureStmt:
	"DROP" "PROCEDURE" IfExists TableName
	{

// C: 		$$ = &ast.DropProcedureStmt{
// C: 			IfExists:      $3.(bool),
// C: 			ProcedureName: $4.(*ast.TableName),
// C: 		}

// 片 41：`DROP PROCEDURE [IF EXISTS] name` 直译。
let v_dp_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
let v_dp_name = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: procedure name");
        YYERROR();
        ast::TableName::default()
    }
};
(yyval).statement = ast::Statement::DropProcedure(Box::new(ast::DropProcedureStmt {
    if_exists: v_dp_ie,
    name: v_dp_name,
    offset: @1.first,
}));
}

// 片 41：MySQL `CREATE FUNCTION [IF NOT EXISTS] name() RETURNS type RETURN expr`
// （TiDB 语法无 CREATE FUNCTION；按 MySQL 26.10 regress 接受面补充单语句
// RETURN 形态，`RETURN`/`RETURNS` 以 Identifier 校验避免新增保留字）。
CreateFunctionStmt:
	"CREATE" "FUNCTION" IfNotExists TableName '(' ')' "RETURNS" Type "RETURN" Expression
	{

let v_cf_ine = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF NOT EXISTS");
        YYERROR();
        false
    }
};
let v_cf_name = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: function name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_cf_type = match yyframe[(8) - 1].take_field_type() {
    Some(t) => t,
    None => {
        yyerror(&@8, "unsupported: function return type");
        YYERROR();
        ast::FieldType::default()
    }
};
let v_cf_body: ast::Expr = $10;
(yyval).statement = ast::Statement::CreateFunction(Box::new(ast::CreateFunctionStmt {
    if_not_exists: v_cf_ine,
    name: v_cf_name,
    returns_type: v_cf_type,
    body: v_cf_body,
    offset: @1.first,
}));
}

DropFunctionStmt:
	"DROP" "FUNCTION" IfExists TableName
	{

let v_df_ie = match yyframe[(3) - 1].take_bool() {
    Some(b) => b,
    None => {
        yyerror(&@3, "unsupported: IF EXISTS");
        YYERROR();
        false
    }
};
let v_df_name = match yyframe[(4) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@4, "unsupported: function name");
        YYERROR();
        ast::TableName::default()
    }
};
(yyval).statement = ast::Statement::DropFunction(Box::new(ast::DropFunctionStmt {
    if_exists: v_df_ie,
    name: v_df_name,
    offset: @1.first,
}));
}

CreateTriggerStmt:
	"CREATE" "TRIGGER" TableName TriggerTime TriggerEvent "ON" TableName "FOR" "EACH" "ROW" ProcedureStatementStmt
	{

let v_ct_name = match yyframe[(3) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@3, "unsupported: trigger name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_ct_time_item: ast::Item = $4;
let v_ct_time_upper = match v_ct_time_item {
    ast::Item::Str(s) => s,
    _ => {
        yyerror(&@4, "unsupported: trigger time");
        YYERROR();
        String::new()
    }
};
let v_ct_event = match yyframe[(5) - 1].take_string() {
    Some(s) => s,
    None => {
        yyerror(&@5, "unsupported: trigger event");
        YYERROR();
        String::new()
    }
};
let v_ct_table = match yyframe[(7) - 1].take_table_name() {
    Some(t) => t,
    None => {
        yyerror(&@7, "unsupported: trigger table name");
        YYERROR();
        ast::TableName::default()
    }
};
let v_ct_body: ast::Statement = $11;
match v_ct_body {
    ast::Statement::Unsupported | ast::Statement::Empty => {
        yyerror(&@11, "unsupported: trigger body");
        YYERROR();
    }
    _ => {}
}
(yyval).statement = ast::Statement::CreateTrigger(Box::new(ast::CreateTriggerStmt {
    name: v_ct_name,
    time: v_ct_time_upper,
    event: v_ct_event,
    table: v_ct_table,
    body: Box::new(v_ct_body),
    offset: @1.first,
}));
}

TriggerTime:
	"BEFORE"
	{
$$ = ast::Item::Str("BEFORE".to_string());
}
|	"AFTER"
	{
$$ = ast::Item::Str("AFTER".to_string());
}

TriggerEvent:
	"INSERT"
	{
$$ = ast::Item::Str("INSERT".to_string());
}
|	"UPDATE"
	{
$$ = ast::Item::Str("UPDATE".to_string());
}
|	"DELETE"
	{
$$ = ast::Item::Str("DELETE".to_string());
}

/********************************************************************
 *
 * Calibrate Resource Statement
 *
 * CALIBRATE RESOURCE
 *******************************************************************/
CalibrateResourceStmt:
	"CALIBRATE" "RESOURCE" CalibrateOption
	{

// C: 		$$ = $3.(*ast.CalibrateResourceStmt)

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CalibrateOption:
	{

// C: 		$$ = &ast.CalibrateResourceStmt{}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	DynamicCalibrateOptionList
	{

// C: 		$$ = &ast.CalibrateResourceStmt{
// C: 			DynamicCalibrateResourceOptionList: $1.([]*ast.DynamicCalibrateResourceOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	CalibrateResourceWorkloadOption
	{

// C: 		$$ = &ast.CalibrateResourceStmt{
// C: 			Tp: $1.(ast.CalibrateResourceType),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DynamicCalibrateOptionList:
	DynamicCalibrateResourceOption
	{

// C: 		$$ = []*ast.DynamicCalibrateResourceOption{$1.(*ast.DynamicCalibrateResourceOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	DynamicCalibrateOptionList DynamicCalibrateResourceOption
	{

// C: 		if $1.([]*ast.DynamicCalibrateResourceOption)[0].Tp == $2.(*ast.DynamicCalibrateResourceOption).Tp ||
// C: 			(len($1.([]*ast.DynamicCalibrateResourceOption)) > 1 && $1.([]*ast.DynamicCalibrateResourceOption)[1].Tp == $2.(*ast.DynamicCalibrateResourceOption).Tp) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.DynamicCalibrateResourceOption), $2.(*ast.DynamicCalibrateResourceOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	DynamicCalibrateOptionList ',' DynamicCalibrateResourceOption
	{

// C: 		if $1.([]*ast.DynamicCalibrateResourceOption)[0].Tp == $3.(*ast.DynamicCalibrateResourceOption).Tp ||
// C: 			(len($1.([]*ast.DynamicCalibrateResourceOption)) > 1 && $1.([]*ast.DynamicCalibrateResourceOption)[1].Tp == $3.(*ast.DynamicCalibrateResourceOption).Tp) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.DynamicCalibrateResourceOption), $3.(*ast.DynamicCalibrateResourceOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DynamicCalibrateResourceOption:
	"START_TIME" EqOpt Expression
	{

// C: 		$$ = &ast.DynamicCalibrateResourceOption{Tp: ast.CalibrateStartTime, Ts: $3.(ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"END_TIME" EqOpt Expression
	{

// C: 		$$ = &ast.DynamicCalibrateResourceOption{Tp: ast.CalibrateEndTime, Ts: $3.(ast.ExprNode)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DURATION" EqOpt stringLit
	{

// C: 		_, err := duration.ParseDuration($3)
// C: 		if err != nil {
// C: 			yylex.AppendError(yylex.Errorf("The DURATION option is not a valid duration: %s", err.Error()))
// C: 			return 1
// C: 		}
// C: 		$$ = &ast.DynamicCalibrateResourceOption{Tp: ast.CalibrateDuration, StrValue: $3}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"DURATION" EqOpt "INTERVAL" Expression TimeUnit
	{

// C: 		$$ = &ast.DynamicCalibrateResourceOption{Tp: ast.CalibrateDuration, Ts: $4.(ast.ExprNode), Unit: $5.(ast.TimeUnitType)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

CalibrateResourceWorkloadOption:
	"WORKLOAD" "TPCC"
	{

// C: 		$$ = ast.TPCC

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WORKLOAD" "OLTP_READ_WRITE"
	{

// C: 		$$ = ast.OLTPREADWRITE

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WORKLOAD" "OLTP_READ_ONLY"
	{

// C: 		$$ = ast.OLTPREADONLY

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WORKLOAD" "OLTP_WRITE_ONLY"
	{

// C: 		$$ = ast.OLTPWRITEONLY

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"WORKLOAD" "TPCH_10"
	{

// C: 		$$ = ast.TPCH10

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

/********************************************************************
 *
 * Query Watch Statement
 *
 * Query Watch
 *******************************************************************/
AddQueryWatchStmt:
	"QUERY" "WATCH" "ADD" QueryWatchOptionList
	{

// C: 		$$ = &ast.AddQueryWatchStmt{
// C: 			QueryWatchOptionList: $4.([]*ast.QueryWatchOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

QueryWatchOptionList:
	QueryWatchOption
	{

// C: 		$$ = []*ast.QueryWatchOption{$1.(*ast.QueryWatchOption)}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	QueryWatchOptionList QueryWatchOption
	{

// C: 		if !ast.CheckQueryWatchAppend($1.([]*ast.QueryWatchOption), $2.(*ast.QueryWatchOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.QueryWatchOption), $2.(*ast.QueryWatchOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	QueryWatchOptionList ',' QueryWatchOption
	{

// C: 		if !ast.CheckQueryWatchAppend($1.([]*ast.QueryWatchOption), $3.(*ast.QueryWatchOption)) {
// C: 			yylex.AppendError(yylex.Errorf("Dupliated options specified"))
// C: 			return 1
// C: 		}
// C: 		$$ = append($1.([]*ast.QueryWatchOption), $3.(*ast.QueryWatchOption))

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

QueryWatchOption:
	"RESOURCE" "GROUP" ResourceGroupName
	{

// C: 		$$ = &ast.QueryWatchOption{
// C: 			Tp: ast.QueryWatchResourceGroup,
// C: 			ResourceGroupOption: &ast.QueryWatchResourceGroupOption{
// C: 				GroupNameStr: model.NewCIStr($3),
// C: 			},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"RESOURCE" "GROUP" UserVariable
	{

// C: 		$$ = &ast.QueryWatchOption{
// C: 			Tp: ast.QueryWatchResourceGroup,
// C: 			ResourceGroupOption: &ast.QueryWatchResourceGroupOption{
// C: 				GroupNameExpr: $3,
// C: 			},
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"ACTION" EqOpt ResourceGroupRunawayActionOption
	{

// C: 		$$ = &ast.QueryWatchOption{
// C: 			Tp:           ast.QueryWatchAction,
// C: 			ActionOption: $3.(*ast.ResourceGroupRunawayActionOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	QueryWatchTextOption
	{

// C: 		$$ = &ast.QueryWatchOption{
// C: 			Tp:         ast.QueryWatchType,
// C: 			TextOption: $1.(*ast.QueryWatchTextOption),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

QueryWatchTextOption:
	"SQL" "DIGEST" SimpleExpr
	{

// C: 		$$ = &ast.QueryWatchTextOption{
// C: 			Type:        model.WatchSimilar,
// C: 			PatternExpr: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"PLAN" "DIGEST" SimpleExpr
	{

// C: 		$$ = &ast.QueryWatchTextOption{
// C: 			Type:        model.WatchPlan,
// C: 			PatternExpr: $3,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}
|	"SQL" "TEXT" ResourceGroupRunawayWatchOption "TO" SimpleExpr
	{

// C: 		$$ = &ast.QueryWatchTextOption{
// C: 			Type:          $3.(model.RunawayWatchType),
// C: 			PatternExpr:   $5,
// C: 			TypeSpecified: true,
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

DropQueryWatchStmt:
	"QUERY" "WATCH" "REMOVE" NUM
	{

// C: 		$$ = &ast.DropQueryWatchStmt{
// C: 			IntValue: $4.(int64),
// C: 		}

  // TODO(adapt): 按规则族手译为 Rust；未译=Unsupported 桩
}

// TODO(adapt)：原 epilogue 为消费者语言代码（已摘除至 grammar/mysql-tidb/adapted/parser_adapt.y.epilogue），按需手译。

/* ---------------------------------------------------------------------------
 * JOIN/LATERAL 等末尾追加规则（保持既有规则用户规则号 yyn 不变）。
 *
 * 片 38 起 `FULL` 恢复为普通非保留字（`t1 FULL JOIN t2 …` 即 MySQL 的
 * `t1 AS full JOIN t2 …` 裸表别名路径，不再有 fullJoin 上下文 token/规则；
 * `FULL OUTER` 与 ON 条件之后的 `FULL JOIN` 由正常语法错误拒绝）。
 * ------------------------------------------------------------------------- */

TableFactor:
	/* MySQL 8 的 LATERAL 派生表；TiDB v8.5 parser.y 全文（含 hint 语法）
	   没有 LATERAL 产生式（聚合/JOIN 剩余片核对：grep LATERAL 零命中），
	   上游对 `LATERAL (SELECT …) d` 直接报语法错误。本 token 仅用于把该
	   形态显式拒绝（比裸语法错误更精确，不猜测语义）。
	   `FROM t, LATERAL (...)` 与 `FROM t JOIN LATERAL (...)` 都经 TableRef
	   → TableFactor 到达这里。 */
	"LATERAL" SubSelect TableAsNameOpt
	{

// 片 38：`LATERAL (SELECT …) [AS] alias` 派生表（MySQL `derived_table:
// LATERAL table_subquery opt_table_alias`；TableSource.lateral 记录）。
let v_lat_expr: ast::Expr = $2;
let v_lat_sub = match v_lat_expr {
    ast::Expr::SubqueryExpr(s) => s,
    _ => {
        yyerror(&@2, "unsupported: LATERAL derived table");
        YYERROR();
        ast::SubqueryExpr {
            query: Box::new(ast::ResultSetNode::Select(Box::new(ast::SelectStmt::default()))),
            offset: @2.first,
        }
    }
};
let v_lat_alias_item: ast::Item = $3;
let (v_lat_as_name, v_lat_as_cols) = match v_lat_alias_item {
    ast::Item::TableAlias(a) => (a.name, a.col_names),
    ast::Item::Str(s) => (s, Vec::new()),
    ast::Item::Empty => (String::new(), Vec::new()),
    _ => {
        yyerror(&@3, "unsupported: derived table alias");
        YYERROR();
        (String::new(), Vec::new())
    }
};
$$ = ast::Item::TableSource(ast::TableSource {
    source: v_lat_sub.query,
    as_name: v_lat_as_name,
    as_col_names: v_lat_as_cols,
    lateral: true,
    offset: @1.first,
});
}
|	"LATERAL" '(' TableRefs ')' TableAsNameOpt
	{

// MySQL 只允许 LATERAL 后接 table_subquery；`LATERAL (t1)` 是 1064。
  yyerror(&@1, "syntax error: LATERAL requires a subquery");
  YYERROR();
}
|	/* 表函数（`FROM f()` / `FROM f(args)`，如 MySQL 8 的 JSON_TABLE）
	   不在 TiDB v8.5 parser.y 范围（聚合/JOIN 剩余片核对：无
	   TableFunc/JSON_TABLE 产生式），显式拒绝；消息即上游语法边界的
	   忠实描述。 */
	Identifier '(' ')' TableAsNameOpt
	{

  yyerror(&@1, "unsupported: table function in FROM");
  YYERROR();
}
|	Identifier '(' ExpressionList ')' TableAsNameOpt
	{

  yyerror(&@1, "unsupported: table function in FROM");
  YYERROR();
}


/* ---------------------------------------------------------------------------
 * 片 38：MySQL 剩余 oracle 缺口（gap=22）——UDF 实参别名 / INTERVAL 函数 /
 * WITH CHECK OPTION。
 *
 * 追加在文件末尾（而非插在原位置），保持既有规则用户规则号（yyn）不变。
 * ------------------------------------------------------------------------- */

UdfExpr:
	Expression
	{

// 片 38：MySQL functional `udf_expr: expr select_alias`；无别名时只是普通
// 表达式（`<expr>` → `<item>` 需显式搬运，不能依赖骨架默认整 union 克隆）。
let v_udf_plain: ast::Expr = $1;
(yyval).item = ast::Item::Expr(v_udf_plain);
}
|	Expression Identifier
	{

// 片 38：裸别名 `foo(a b)`（MySQL `select_alias: ident`）。
let v_udf_e1: ast::Expr = $1;
let v_udf_a1: String = $2;
(yyval).item = ast::Item::Expr(ast::Expr::UdfExpr(ast::UdfExpr {
    expr: Box::new(v_udf_e1),
    as_name: v_udf_a1,
    explicit_as: false,
    offset: @1.first,
}));
}
|	Expression "AS" Identifier
	{

// 片 38：显式 `AS` 别名 `foo(a AS b)`。
let v_udf_e2: ast::Expr = $1;
let v_udf_a2: String = $3;
(yyval).item = ast::Item::Expr(ast::Expr::UdfExpr(ast::UdfExpr {
    expr: Box::new(v_udf_e2),
    as_name: v_udf_a2,
    explicit_as: true,
    offset: @1.first,
}));
}

UdfExprList:
	UdfExpr
	{

// 片 38：普通函数（`FunctionCallGeneric`）的 UDF 实参表。
let v_udfl_item: ast::Item = $1;
match v_udfl_item {
    ast::Item::Expr(e) => (yyval).item = ast::Item::ExprList(vec![e]),
    _ => {
        yyerror(&@1, "unsupported: function argument");
        YYERROR();
    }
}
}
|	UdfExprList ',' UdfExpr
	{

let mut v_udfl_args = match yyframe[(1) - 1].take_expr_list() {
    Some(v) => v,
    None => {
        yyerror(&@1, "unsupported: function argument list");
        YYERROR();
        Vec::new()
    }
};
let v_udfl_item2: ast::Item = $3;
match v_udfl_item2 {
    ast::Item::Expr(e) => v_udfl_args.push(e),
    _ => {
        yyerror(&@3, "unsupported: function argument");
        YYERROR();
    }
}
(yyval).item = ast::Item::ExprList(v_udfl_args);
}

UdfExprListOpt:
	%empty
	{

// 片 38：`f()` 空实参表。
(yyval).item = ast::Item::ExprList(Vec::new());
}
|	UdfExprList

ViewCheckOption:
	"WITH" "CHECK" "OPTION"
	{

// 片 38：MySQL `WITH [CASCADED|LOCAL] CHECK OPTION` 的省略形态等价于
// CASCADED（上游 model.CheckOptionCascaded）。
$$ = ast::Item::ViewCheckOption(ast::ViewCheckOption::Cascaded);
}
