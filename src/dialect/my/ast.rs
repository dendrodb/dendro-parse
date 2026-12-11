//! MySQL AST（TiDB `pkg/parser/ast` 节点镜像）——P2 首片 `SELECT` 子集。
//!
//! 口径与 `docs/ACTION-TRANSLATION-MYSQL.md` 一致：节点名/字段名尽量与 TiDB
//! 上游一致（`SelectStmt`/`SelectField`/`FieldList`/`ColumnName`/
//! `ColumnNameExpr`/`ValueExpr`/`TableRefsClause`/`Join`/`TableSource`/
//! `TableName`），`model.CIStr` 展平为 `String`（本片不做大小写折叠，
//! 见 docs 的“词法偏差”）。未入本片的字段以 `Option`/`Vec`/默认值显式保留，
//! 不静默丢弃。
//!
//! 位置：`offset` 为**字节偏移**（TiDB 的 `Offset int` 同义），取自 `@n.first`。
//! `SelectField::text` 对应上游 `SelectField.Text`（源文本切片），本片不填充
//! （yyparse 不持有源文本），恒为空串，已记入 docs 偏差。

/// `%union` 的 Rust 镜像：字段名 = 上游 `%type`/`%token` 标签名，供 fork
/// bison 的 `$n`/`$$` 展开（`(yyframe[i]).item` 等）直接投影。
///
/// 标签与上游一一对应：
/// - `<ident>`：`identifier` / `stringLit` 等 token 与 `Identifier` /
///   `FieldAsName` 等非终结符（`String`）；
/// - `<item>`：TiDB 的 `interface{}`（本片用 [`Item`] 枚举收窄）；
/// - `<expr>`：`ast.ExprNode`（[`Expr`]）；
/// - `<statement>`：`ast.StmtNode`（[`Statement`]）。
#[allow(non_camel_case_types)]
#[derive(Clone, Debug, Default)]
pub struct YySymType {
    /// `%type <ident>` / `%token <ident>`
    pub ident: String,
    /// `%type <expr>`
    pub expr: Expr,
    /// `%type <item>` / `%token <item>`
    pub item: Item,
    /// `%type <statement>`
    pub statement: Statement,
}

/// 解析产物：对应 TiDB `parser.result []ast.StmtNode`（`%parse-param out`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseTree {
    pub stmts: Vec<Statement>,
}

/// 顶层语句（TiDB `ast.StmtNode` 的本片子集）。
///
/// 默认值 [`Statement::Unsupported`] 是**风险哨兵**：任何未翻译动作臂经骨架
/// 默认 `$$ = $1` 落到这里时，`StatementList` 会显式 `yyerror`（不会静默跳过）。
/// [`Statement::Empty`] 只由 `EmptyStmt`（`/* EMPTY */`）显式构造。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Statement {
    /// 未翻译语句族（骨架默认值的落点，由 `StatementList` 响亮拒绝）。
    #[default]
    Unsupported,
    /// 空语句（`EmptyStmt`，对应上游 `$$ = nil`）。
    Empty,
    /// `*ast.SelectStmt`
    Select(Box<SelectStmt>),
}

impl Statement {
    pub fn is_select(&self) -> bool {
        matches!(self, Statement::Select(_))
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self, Statement::Unsupported)
    }
}

/// TiDB `ast.SelectStmt`（本片字段子集）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectStmt {
    /// `SelectStmtOpts`（`SELECT` 后的选项；本片只有空选项）。
    pub select_stmt_opts: SelectStmtOpts,
    /// `Distinct`（由 `SelectStmtOpts.Distinct` 派生）。
    pub distinct: bool,
    /// `Fields *ast.FieldList`
    pub fields: FieldList,
    /// `From *ast.TableRefsClause`（无 FROM 为 `None`）。
    pub from: Option<TableRefsClause>,
    /// `Where ast.ExprNode`（本片未译 WHERE，恒为 `None`；见 docs 账本）。
    pub where_clause: Option<Expr>,
    /// `Having *ast.HavingClause`（本片未译 HAVING，恒为 `None`）。
    pub having: Option<Expr>,
    /// `Kind ast.SelectStmtKind`
    pub kind: SelectStmtKind,
}

/// TiDB `ast.SelectStmtOpts`（本片字段子集）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectStmtOpts {
    /// `SQLCache`（上游空规则置 `true`）。
    pub sql_cache: bool,
    /// `Distinct`。
    pub distinct: bool,
    /// `ExplicitAll`（`SELECT ALL`；本片未译，恒 `false`）。
    pub explicit_all: bool,
}

impl Default for SelectStmtOpts {
    fn default() -> Self {
        // 对应上游 `SelectStmtOpts: %empty { opt.SQLCache = true; ... }`。
        SelectStmtOpts { sql_cache: true, distinct: false, explicit_all: false }
    }
}

/// TiDB `ast.SelectStmtKind`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectStmtKind {
    /// `ast.SelectStmtKindSelect`（0）
    #[default]
    Select,
    /// `ast.SelectStmtKindTable`（1）
    Table,
    /// `ast.SelectStmtKindValues`（2）
    Values,
}

/// TiDB `ast.FieldList`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldList {
    /// `Fields []*ast.SelectField`
    pub fields: Vec<SelectField>,
}

/// TiDB `ast.SelectField`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectField {
    /// `Offset int`：字段起始字节偏移（`@1.first`）。
    pub offset: usize,
    /// `WildCard *ast.WildCardField`（`*` / `t.*`）。
    pub wild_card: Option<WildCardField>,
    /// `Expr ast.ExprNode`（普通表达式字段）。
    pub expr: Option<Expr>,
    /// `AsName model.CIStr`（无别名为空串）。
    pub as_name: String,
    /// `Text string`：源文本切片。本片不填充（yyparse 不持有源文本）。
    pub text: String,
}

/// TiDB `ast.WildCardField`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WildCardField {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Table model.CIStr`
    pub table: String,
}

/// TiDB `ast.ExprNode` 的本片子集。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Expr {
    /// 未填充 / 未翻译表达式（骨架默认值；可被到达的未译族显式拒绝）。
    #[default]
    Empty,
    /// `*ast.ValueExpr`
    ValueExpr(ValueExpr),
    /// `*ast.ColumnNameExpr`
    ColumnNameExpr(ColumnNameExpr),
}

/// TiDB `ast.ValueExpr`（`Value interface{}` 展平为 [`Value`]）。
#[derive(Clone, Debug, PartialEq)]
pub struct ValueExpr {
    /// `Value`：字面量值。
    pub value: Value,
    /// 字面量起始字节偏移（`@1.first`；TiDB 节点无此字段，本片用于位置断言）。
    pub offset: usize,
}

/// 字面量值（TiDB `ValueExpr.Value` 的 `interface{}` 子集）。
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `int64`（`intLit`；本片解析为 i64，溢出为词法错误）。
    Int(i64),
    /// `float64`（`floatLit`，保留原文拼写，如 `1e3`）。
    Float(String),
    /// `types.MyDecimal`（`decLit`，保留原文拼写，如 `1.5`）。
    Decimal(String),
    /// `string`（字符串字面量，已解转义）。
    Str(String),
    /// `bool`（`TRUE` / `FALSE`）。
    Bool(bool),
    /// `nil`（`NULL`）。
    Null,
}

/// TiDB `ast.ColumnNameExpr`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnNameExpr {
    /// `Name *ast.ColumnName`
    pub name: ColumnName,
    /// 列引用起始字节偏移（`@1.first`）。
    pub offset: usize,
}

/// TiDB `ast.ColumnName`（`model.CIStr` → `String`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnName {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Table model.CIStr`
    pub table: String,
    /// `Name model.CIStr`
    pub name: String,
}

/// TiDB `ast.TableRefsClause`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRefsClause {
    /// `TableRefs *ast.Join`
    pub table_refs: Box<Join>,
}

/// TiDB `ast.Join`（本片只有逗号交叉连接：`Tp = CrossJoin`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Join {
    /// `Left ast.ResultSetNode`
    pub left: Option<Box<ResultSetNode>>,
    /// `Right ast.ResultSetNode`
    pub right: Option<Box<ResultSetNode>>,
    /// `Tp JoinType`
    pub tp: JoinType,
}

/// TiDB `ast.JoinType`（零值 = `CrossJoin`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinType {
    /// `ast.CrossJoin`（0）
    #[default]
    CrossJoin,
}

/// TiDB `ast.ResultSetNode` 的本片子集。
#[derive(Clone, Debug, PartialEq)]
pub enum ResultSetNode {
    /// `*ast.TableSource`
    TableSource(TableSource),
    /// 嵌套 `*ast.Join`（`a, b, c` 左结合）。
    Join(Box<Join>),
}

/// TiDB `ast.TableSource`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableSource {
    /// `Source ast.ResultSetNode`（本片只有 `*ast.TableName`）。
    pub source: TableName,
    /// `AsName model.CIStr`（无别名为空串）。
    pub as_name: String,
}

/// TiDB `ast.TableName`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableName {
    /// `Schema model.CIStr`
    pub schema: String,
    /// `Name model.CIStr`
    pub name: String,
}

/// `<item>`（TiDB `interface{}`）的本片收窄。
///
/// 默认值 [`Item::Empty`] 对应上游 `nil`。骨架默认动作是整 union 克隆，
/// 因此 `<item>` 规则中跨标签的默认传递不会丢失本枚举载荷；但
/// `TableAsName: Identifier`（`<ident>` → `<item>`）必须显式搬运，已直译。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Item {
    /// 上游 `nil` / 空选项。
    #[default]
    Empty,
    /// `%token <item> intLit` 的载荷。
    Int(i64),
    /// `%token <item> floatLit` 的载荷（原文拼写）。
    Float(String),
    /// `%token <item> decLit` 的载荷（原文拼写）。
    Decimal(String),
    /// `model.CIStr` / 裸字符串（`TableAsNameOpt` / `FieldAsNameOpt` 等）。
    Str(String),
    /// `ast.ExprNode`（`WhereClause` 等 `<item>` 规则）。
    Expr(Expr),
    /// `[]ast.StmtNode`（`StatementList`；本片只用于占位，结果走 `parse_tree`）。
    StatementList(Vec<Statement>),
    /// `*ast.SelectStmt`
    SelectStmt(SelectStmt),
    /// `*ast.SelectStmtOpts`
    SelectStmtOpts(SelectStmtOpts),
    /// `*ast.FieldList`
    FieldList(FieldList),
    /// `*ast.SelectField`
    SelectField(SelectField),
    /// `*ast.TableName`
    TableName(TableName),
    /// `*ast.TableSource`
    TableSource(TableSource),
    /// `*ast.Join`
    Join(Join),
    /// `*ast.TableRefsClause`
    TableRefsClause(TableRefsClause),
}
