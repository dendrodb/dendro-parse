//! PG AST（`parsenodes.h` 的 Rust 镜像）——PP10b 已直译的 `SELECT` 子集。
//!
//! 包含常量（整数/浮点/字符串/位串/布尔/NULL）、列引用、`SELECT *`、
//! 基础 FROM（`RangeVar`/`Alias`）与 WHERE 的二元比较（`A_Expr`）所实际
//! 构造的节点与字段；字段名与上游一致（`stmt_location`/`stmt_len`/
//! `target_list` 等按 Rust 风格命名），未入本片的字段以默认值（`Node::Empty` /
//! `Vec::new()`）显式保留，不做静默丢弃。
//!
//! 位置语义与上游一致：`location` / `stmt_location` / `stmt_len` 均为**字节偏移**
//! （i32，和 PG 的 `int` 相同）；`YyLoc.first` 是 token 起点，`YyLoc.last` 是终点
//! （半开区间）。换算见 `bison_glue`。

/// `SelectStmt` 的 targetList 元素（PG `List *targetList` 的 `Node *`）。
/// 其余变体随规则族翻译逐步引入。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Node {
    /// 上游 `NULL` 语义（空语句、未填充字段）。
    #[default]
    Empty,
    /// 顶层语句包装（`makeRawStmt`）。
    RawStmt(RawStmt),
    /// `SelectStmt`（Box 对应上游 `Node *` 间接层）。
    SelectStmt(Box<SelectStmt>),
    /// 目标列（`ResTarget`）。
    ResTarget(ResTarget),
    /// 常量（`A_Const`）。
    AConst(AConst),
    /// `makeString` 产物（列引用 `fields` 里的字段名等）。
    String(String),
    /// `A_Star`（`.*` / `*`）。
    AStar,
    /// 列引用（`ColumnRef`）。
    ColumnRef(ColumnRef),
    /// 范围表项（`RangeVar`，FROM 的基表；`table_ref: relation_expr …`）。
    RangeVar(RangeVar),
    /// 表达式树节点（`A_Expr`，本片只有 `AEXPR_OP` 的二元比较）。
    AExpr(AExpr),
}

impl Node {
    /// 上游 `node == NULL` 的镜像判定。
    pub fn is_empty(&self) -> bool {
        matches!(self, Node::Empty)
    }
}

/// PG `RawStmt`：顶层语句 + 文本区间。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawStmt {
    pub stmt: Box<Node>,
    /// 语句起始字节偏移（`@2 + 1` / 0）。
    pub stmt_location: i32,
    /// 语句长度；无分号时为 0（上游同语义，`updateRawStmtEnd` 补齐）。
    pub stmt_len: i32,
}

impl RawStmt {
    pub fn new(stmt: Node, stmt_location: i32) -> Self {
        Self { stmt: Box::new(stmt), stmt_location, stmt_len: 0 }
    }
}

/// PG `SelectStmt`。由用户规则 1678（生成臂 1679）构造：本片仅 `target_list`
/// 有值，其余字段对应上游默认（`NIL` / `NULL` / `false`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectStmt {
    /// `distinctClause`（`SELECT DISTINCT` 规则未译，本片为空）。
    pub distinct_clause: Vec<Node>,
    /// `targetList`。
    pub target_list: Vec<Node>,
    /// `intoClause`（对应上游 `IntoClause *`）。
    pub into_clause: Box<Node>,
    /// `fromClause`。
    pub from_clause: Vec<Node>,
    /// `whereClause`（对应上游 `Node *`）。
    pub where_clause: Box<Node>,
    /// `groupClause`（PG 16 拆成 `groupClause` + `groupDistinct`）。
    pub group_clause: Vec<Node>,
    /// `groupDistinct`。
    pub group_distinct: bool,
    /// `havingClause`（对应上游 `Node *`）。
    pub having_clause: Box<Node>,
    /// `windowClause`。
    pub window_clause: Vec<Node>,
}

/// PG `ResTarget`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResTarget {
    /// 别名（`AS ColLabel` / `BareColLabel`；无别名为 `None`）。
    pub name: Option<String>,
    /// `indirection`（`NIL`）。
    pub indirection: Vec<Node>,
    /// 表达式（对应上游 `Node *`，NULL 用 `Node::Empty`）。
    pub val: Box<Node>,
    /// 表达式起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `A_Const`。上游（PG 16）是
/// `union ValUnion { Integer ival; Float fval; Boolean boolval; String sval;
/// BitString bsval; }` + `bool isnull` + `location`；Rust 镜像把 union 展平成
/// 各字段（`Option` 表示“未设置”），并记录不变量：**至多一个值字段为 `Some`**，
/// 全为 `None` 且 `!isnull` 时按整数 `ival` 解释。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AConst {
    /// `val.ival.ival`（整数常量的值；其余形态下为 0，不参与判定）。
    pub ival: i64,
    /// `val.fval.fval`：FCONST 原文（保留输入拼写，如 `1.5` / `1e3`）。
    pub fval: Option<String>,
    /// `val.sval.sval`：SCONST 已解转义后的内容。
    pub sval: Option<String>,
    /// `val.boolval.boolval`：TRUE / FALSE。
    pub bool: Option<bool>,
    /// `val.bsval.bsval`：位/十六进制串原文，保留前缀（`b0101` / `x1f`）。
    pub bsval: Option<String>,
    /// SQL NULL 常量（`makeNullAConst`）。
    pub isnull: bool,
    /// 字面量起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `ColumnRef`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnRef {
    /// `fields`：`Node::String`（字段名）或 `Node::AStar`（`*`）。
    pub fields: Vec<Node>,
    /// 列引用起始字节偏移（`@1`）。
    pub location: i32,
}

/// PG `Alias`（`FROM t AS x` 的表别名）。
///
/// 上游 `colnames` 是 `List *`（列别名表）；本片 `alias_clause` 只直译
/// `AS ColId` / `ColId`，带列别名表的两个产生式显式拒绝，因此 `colnames`
/// 恒为空（保留字段以便后续翻译）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alias {
    /// `aliasname`。
    pub aliasname: String,
    /// `colnames`（`AS x(a, b)`；本片未支持，恒为空）。
    pub colnames: Vec<String>,
}

/// PG `RangeVar`（FROM 中的基表引用）。
///
/// `inh` 对应上游 `inh`：`relation_expr: qualified_name` 置 `true`（隐式继承），
/// `extended_relation_expr` 的 `ONLY …` 置 `false`；`relpersistence` 取上游
/// `RELPERSISTENCE_PERMANENT`（`'p'`）。
#[derive(Clone, Debug, PartialEq)]
pub struct RangeVar {
    /// `catalogname`（`db.schema.tbl` 的第一段；无则 `None`）。
    pub catalogname: Option<String>,
    /// `schemaname`（`schema.tbl`；无则 `None`）。
    pub schemaname: Option<String>,
    /// `relname`。
    pub relname: String,
    /// `inh`（继承查询；只有 `ONLY` 为 `false`）。
    pub inh: bool,
    /// `relpersistence`：`'p'` = RELPERSISTENCE_PERMANENT。
    pub relpersistence: char,
    /// `alias`（`Alias *`；无别名为 `None`）。
    pub alias: Option<Alias>,
    /// 关系名起始字节偏移（`@1`）。
    pub location: i32,
}

impl Default for RangeVar {
    fn default() -> Self {
        Self {
            catalogname: None,
            schemaname: None,
            relname: String::new(),
            inh: false,
            relpersistence: 'p',
            alias: None,
            location: 0,
        }
    }
}

/// PG `A_Expr_Kind`（本片只翻译 `AEXPR_OP` 的二元形式）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AExprKind {
    /// `AEXPR_OP`（`+`/`-`/`=`/`<` 等普通运算符）。
    #[default]
    Op,
}

/// PG `A_Expr`（表达式树；本片由 `makeSimpleA_Expr` 等价构造）。
///
/// 字段名与上游一致：`kind`、`name`（运算符名 `List *`，这里为
/// `Node::String` 列表）、`lexpr`、`rexpr`、`location`（运算符起点）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AExpr {
    /// 表达式种类（本片只有 `AEXPR_OP`）。
    pub kind: AExprKind,
    /// 运算符名（`list_make1(makeString(op))`）。
    pub name: Vec<Node>,
    /// 左操作数（对应 `Node *`，NULL 用 `Node::Empty`）。
    pub lexpr: Box<Node>,
    /// 右操作数。
    pub rexpr: Box<Node>,
    /// 运算符起始字节偏移（`@2`）。
    pub location: i32,
}

/// `parse_toplevel` 的产物（对应 `pg_yyget_extra(yyscanner)->parsetree`）：
/// 语句列表，元素为 `Node::RawStmt`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseTree {
    pub stmts: Vec<Node>,
}

/// `%union` 的 Rust 镜像：字段名 = 上游 union 成员名，供 fork bison 的
/// `$n`/`$$` 展开（`(yyframe[i]).node` 等）直接投影。
///
/// 只声明已翻译动作实际使用的标签；新规则族翻译时按需补字段（保持上游名）。
#[allow(non_camel_case_types)]
#[derive(Clone, Debug, Default)]
pub struct CoreYySType {
    /// `%type <node>` / `%token <node>`
    pub node: Node,
    /// `%type <list>`（stmtmulti / target_list / opt_target_list / indirection）
    pub list: Vec<Node>,
    /// `%type <target>`（target_el）
    pub target: ResTarget,
    /// `%type <ival>` / `%token <ival>`（Iconst / ICONST / PARAM）
    pub ival: i64,
    /// `%type <str>` / `%token <str>`（IDENT/SCONST/FCONST/BCONST/XCONST/Op、
    /// Sconst/ColId/ColLabel/BareColLabel/attr_name…）
    pub str: String,
    /// `%type <keyword>` / `%token <keyword>`（关键词类别：unreserved_keyword 等；
    /// 值 = kwlist 规范小写拼写，与上游 `GetScanKeyword` 一致）
    pub keyword: String,
    /// `%type <range>`（qualified_name / relation_expr / extended_relation_expr；
    /// 上游 union 成员是 `RangeVar *`，这里用值类型 + `Node::RangeVar` 包装）
    pub range: RangeVar,
    /// `%type <alias>`（alias_clause / opt_alias_clause；上游是 `Alias *`，
    /// `NULL` 用 `Option::None` 表示）
    pub alias: Option<Alias>,
}
