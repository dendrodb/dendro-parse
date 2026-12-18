//! OQL (Object Query Language) parser and lowering entry.
//!
//! OQL is a semantic-only query syntax lowered directly to the same
//! `dendro-ir` standard SSA ops used by SQL lowering (`std.scan`,
//! `std.field`, `std.project`, `std.filter`, `std.sort`, `std.limit`).
//! It requires a `SemanticProvider` in the [`RewriteContext`] and never falls
//! back to physical metadata or raw SQL text replay.  A semantic View's
//! exposed fields, collection expansions and derived `count(collection)` fields
//! are queryable exactly like SQL queries over the view.

use dendro_ir::channel::Dialect;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::ResolvedSemanticColumn;
use dendro_ir::{Attr, Module, Type, ValueId};

use super::channel::{
    expr_type, put_bool, put_len, put_str, put_strings, Attrs, IrLowerer,
};
use super::semantic::{
    apply_cost_aware_rewrites, apply_index_selection, apply_large_result_aggregate_pushdown,
    apply_many_to_many_dedup, apply_semantic_field_maps, resolve_semantic_scan,
};

/// Result of lowering one OQL statement to verified `dendro-ir` SSA.
#[derive(Clone, Debug)]
pub struct ParsedOql {
    pub module: Module,
    pub root: ValueId,
    pub output_dialect: Dialect,
}

impl ParsedOql {
    /// Emit canonical SQL for the configured output dialect.
    pub fn emit_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql(&self.module, self.root, self.output_dialect)
    }

    /// Byte-exact emit when encoding-style IR is present.
    pub fn emit_exact_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql_exact(&self.module, self.root, self.output_dialect)
    }
}

/// Public dialect-neutral OQL lowering entry.
///
/// `output_dialect` selects the semantic binding scope and SQL emit target;
/// OQL itself is input-dialect neutral.  Every expression lowers to standard
/// IR ops and goes through the same semantic field mapping, policy, masking
/// and collection-expansion postpass as SQL lowering.
pub fn parse_oql_to_ssa(
    oql: &str,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedOql, String> {
    let query = Parser::new(oql)?.parse_query()?;
    lower_query(&query, output_dialect, context)
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Ident(String),
    Number(String),
    Str(String),
    Comma,
    Dot,
    Star,
    LParen,
    RParen,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Slash,
    Percent,
    Semicolon,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    offset: usize,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut offsets = Vec::with_capacity(chars.len() + 1);
    let mut byte = 0usize;
    for ch in &chars {
        offsets.push(byte);
        byte += ch.len_utf8();
    }
    offsets.push(byte);
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        let offset = offsets[index];
        match ch {
            ',' => {
                tokens.push(Token { kind: TokenKind::Comma, offset });
                index += 1;
            }
            '.' => {
                tokens.push(Token { kind: TokenKind::Dot, offset });
                index += 1;
            }
            '*' => {
                tokens.push(Token { kind: TokenKind::Star, offset });
                index += 1;
            }
            '(' => {
                tokens.push(Token { kind: TokenKind::LParen, offset });
                index += 1;
            }
            ')' => {
                tokens.push(Token { kind: TokenKind::RParen, offset });
                index += 1;
            }
            '+' => {
                tokens.push(Token { kind: TokenKind::Plus, offset });
                index += 1;
            }
            '-' => {
                tokens.push(Token { kind: TokenKind::Minus, offset });
                index += 1;
            }
            '/' => {
                tokens.push(Token { kind: TokenKind::Slash, offset });
                index += 1;
            }
            '%' => {
                tokens.push(Token { kind: TokenKind::Percent, offset });
                index += 1;
            }
            ';' => {
                tokens.push(Token { kind: TokenKind::Semicolon, offset });
                index += 1;
            }
            '=' => {
                tokens.push(Token { kind: TokenKind::Eq, offset });
                index += 1;
            }
            '!' if chars.get(index + 1) == Some(&'=') => {
                tokens.push(Token { kind: TokenKind::Ne, offset });
                index += 2;
            }
            '<' => {
                if chars.get(index + 1) == Some(&'=') {
                    tokens.push(Token { kind: TokenKind::Le, offset });
                    index += 2;
                } else if chars.get(index + 1) == Some(&'>') {
                    tokens.push(Token { kind: TokenKind::Ne, offset });
                    index += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Lt, offset });
                    index += 1;
                }
            }
            '>' => {
                if chars.get(index + 1) == Some(&'=') {
                    tokens.push(Token { kind: TokenKind::Ge, offset });
                    index += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Gt, offset });
                    index += 1;
                }
            }
            '\'' => {
                let mut value = String::new();
                let mut cursor = index + 1;
                let mut terminated = false;
                while cursor < chars.len() {
                    if chars[cursor] == '\'' {
                        if chars.get(cursor + 1) == Some(&'\'') {
                            value.push('\'');
                            cursor += 2;
                            continue;
                        }
                        cursor += 1;
                        terminated = true;
                        break;
                    }
                    value.push(chars[cursor]);
                    cursor += 1;
                }
                if !terminated {
                    return Err(format!(
                        "OQL parse error at byte {offset}: unterminated string literal"
                    ));
                }
                tokens.push(Token { kind: TokenKind::Str(value), offset });
                index = cursor;
            }
            '0'..='9' => {
                let start = index;
                let mut dots = 0usize;
                while index < chars.len()
                    && (chars[index].is_ascii_digit() || chars[index] == '.')
                {
                    if chars[index] == '.' {
                        dots += 1;
                    }
                    index += 1;
                }
                if dots > 1 {
                    return Err(format!(
                        "OQL parse error at byte {offset}: malformed numeric literal"
                    ));
                }
                let text: String = chars[start..index].iter().collect();
                if text.ends_with('.') {
                    return Err(format!(
                        "OQL parse error at byte {offset}: malformed numeric literal `{text}`"
                    ));
                }
                tokens.push(Token { kind: TokenKind::Number(text), offset });
            }
            ch if ch.is_ascii_alphabetic() || ch == '_' => {
                let start = index;
                index += 1;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                }
                let text: String = chars[start..index].iter().collect();
                tokens.push(Token { kind: TokenKind::Ident(text), offset });
            }
            other => {
                return Err(format!(
                    "OQL parse error at byte {offset}: unsupported character `{other}`"
                ))
            }
        }
    }
    Ok(tokens)
}

#[derive(Debug, Clone)]
enum Literal {
    Int(String),
    Float(String),
    Str(String),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(Literal),
    Path(Vec<String>),
    Compare {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    IsNull {
        expr: Box<Expr>,
        negated: bool,
    },
    In {
        expr: Box<Expr>,
        values: Vec<Expr>,
        negated: bool,
    },
    Between {
        expr: Box<Expr>,
        low: Box<Expr>,
        high: Box<Expr>,
        negated: bool,
    },
    Arith {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Neg(Box<Expr>),
}

#[derive(Debug, Clone)]
enum SelectItem {
    Star,
    Expr { expr: Expr, alias: Option<String> },
}

#[derive(Debug, Clone)]
struct Query {
    distinct: bool,
    items: Vec<SelectItem>,
    from: String,
    alias: Option<String>,
    where_clause: Option<Expr>,
    order_by: Vec<(Expr, bool)>,
    limit: Option<i64>,
    offset: i64,
}

#[derive(Debug, Clone)]
struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    input_len: usize,
}

impl Parser {
    fn new(input: &str) -> Result<Self, String> {
        Ok(Self {
            tokens: tokenize(input)?,
            pos: 0,
            input_len: input.len(),
        })
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_offset(&self) -> usize {
        self.peek()
            .map(|token| token.offset)
            .unwrap_or(self.input_len)
    }

    fn error(&self, message: impl Into<String>) -> String {
        format!("OQL parse error at byte {}: {}", self.peek_offset(), message.into())
    }

    fn peek_keyword(&self, keyword: &str) -> bool {
        matches!(
            self.peek().map(|token| &token.kind),
            Some(TokenKind::Ident(value)) if value.eq_ignore_ascii_case(keyword)
        )
    }

    fn eat_keyword(&mut self, keyword: &str) -> bool {
        if self.peek_keyword(keyword) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<(), String> {
        if self.eat_keyword(keyword) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{keyword}`")))
        }
    }

    fn eat_kind(&mut self, expected: &TokenKind) -> bool {
        if self.peek().map(|token| &token.kind) == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, String> {
        match self.peek().map(|token| token.kind.clone()) {
            Some(TokenKind::Ident(value)) => {
                self.pos += 1;
                Ok(value)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    fn expect_number(&mut self, what: &str) -> Result<String, String> {
        match self.peek().map(|token| token.kind.clone()) {
            Some(TokenKind::Number(value)) => {
                self.pos += 1;
                Ok(value)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    fn parse_path(&mut self) -> Result<Vec<String>, String> {
        let mut parts = vec![self.expect_ident("identifier")?];
        while self.eat_kind(&TokenKind::Dot) {
            parts.push(self.expect_ident("identifier after `.`")?);
        }
        Ok(parts)
    }

    fn parse_query(&mut self) -> Result<Query, String> {
        self.expect_keyword("SELECT")?;
        let distinct = self.eat_keyword("DISTINCT");
        if self.eat_keyword("ALL") {
            return Err(self.error("OQL only accepts SELECT or SELECT DISTINCT"));
        }
        let mut items = Vec::new();
        loop {
            if self.eat_kind(&TokenKind::Star) {
                items.push(SelectItem::Star);
                if self.eat_kind(&TokenKind::Comma) {
                    return Err(self.error("`*` projection cannot be combined with other items"));
                }
                break;
            }
            let expr = self.parse_expr()?;
            let alias = if self.eat_keyword("AS") {
                Some(self.expect_ident("projection alias")?)
            } else {
                None
            };
            items.push(SelectItem::Expr { expr, alias });
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }
        if items.is_empty() {
            return Err(self.error("SELECT requires at least one projection item"));
        }
        self.expect_keyword("FROM")?;
        let from_parts = self.parse_path()?;
        if from_parts.is_empty() {
            return Err(self.error("FROM requires a semantic object name"));
        }
        let from = from_parts.join(".");
        let alias = if self.eat_keyword("AS") {
            Some(self.expect_ident("FROM alias")?)
        } else {
            None
        };
        if let Some(alias) = &alias {
            validate_alias(alias, self.peek_offset())?;
        }
        let where_clause = if self.eat_keyword("WHERE") {
            Some(self.parse_expr()?)
        } else {
            None
        };
        let mut order_by = Vec::new();
        if self.eat_keyword("ORDER") {
            self.expect_keyword("BY")?;
            loop {
                let expr = self.parse_expr()?;
                let asc = if self.eat_keyword("DESC") {
                    false
                } else {
                    let _ = self.eat_keyword("ASC");
                    true
                };
                order_by.push((expr, asc));
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
            }
        }
        let mut limit = None;
        if self.eat_keyword("LIMIT") {
            let value = self.expect_number("non-negative integer LIMIT")?;
            if value.contains('.') {
                return Err(self.error("LIMIT requires an integer literal"));
            }
            let parsed = value
                .parse::<i64>()
                .map_err(|_| self.error("LIMIT is out of range"))?;
            if parsed < 0 {
                return Err(self.error("LIMIT must be non-negative"));
            }
            limit = Some(parsed);
        }
        let mut offset = 0i64;
        if self.eat_keyword("OFFSET") {
            let value = self.expect_number("non-negative integer OFFSET")?;
            if value.contains('.') {
                return Err(self.error("OFFSET requires an integer literal"));
            }
            let parsed = value
                .parse::<i64>()
                .map_err(|_| self.error("OFFSET is out of range"))?;
            if parsed < 0 {
                return Err(self.error("OFFSET must be non-negative"));
            }
            offset = parsed;
        }
        let _ = self.eat_kind(&TokenKind::Semicolon);
        if self.pos != self.tokens.len() {
            return Err(self.error("unexpected trailing tokens"));
        }
        Ok(Query {
            distinct,
            items,
            from,
            alias,
            where_clause,
            order_by,
            limit,
            offset,
        })
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.eat_keyword("OR") {
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_not()?;
        while self.eat_keyword("AND") {
            let right = self.parse_not()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, String> {
        if self.eat_keyword("NOT") {
            let inner = self.parse_not()?;
            return Ok(Expr::Not(Box::new(inner)));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let left = self.parse_additive()?;
        let compare_op = match self.peek().map(|token| &token.kind) {
            Some(TokenKind::Eq) => Some("="),
            Some(TokenKind::Ne) => Some("<>"),
            Some(TokenKind::Lt) => Some("<"),
            Some(TokenKind::Le) => Some("<="),
            Some(TokenKind::Gt) => Some(">"),
            Some(TokenKind::Ge) => Some(">="),
            _ => None,
        };
        if let Some(op) = compare_op {
            self.pos += 1;
            let right = self.parse_additive()?;
            return Ok(Expr::Compare {
                op: op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        if self.eat_keyword("IS") {
            let negated = self.eat_keyword("NOT");
            self.expect_keyword("NULL")?;
            return Ok(Expr::IsNull {
                expr: Box::new(left),
                negated,
            });
        }
        let mut negated = false;
        if self.peek_keyword("NOT") {
            self.pos += 1;
            negated = true;
        }
        if self.eat_keyword("IN") {
            if !self.eat_kind(&TokenKind::LParen) {
                return Err(self.error("IN requires `(`"));
            }
            let mut values = Vec::new();
            if self.eat_kind(&TokenKind::RParen) {
                return Err(self.error("IN requires at least one value"));
            }
            loop {
                values.push(self.parse_expr()?);
                if self.eat_kind(&TokenKind::RParen) {
                    break;
                }
                if !self.eat_kind(&TokenKind::Comma) {
                    return Err(self.error("expected `,` or `)` in IN list"));
                }
            }
            return Ok(Expr::In {
                expr: Box::new(left),
                values,
                negated,
            });
        }
        if self.eat_keyword("BETWEEN") {
            let low = self.parse_additive()?;
            self.expect_keyword("AND")?;
            let high = self.parse_additive()?;
            return Ok(Expr::Between {
                expr: Box::new(left),
                low: Box::new(low),
                high: Box::new(high),
                negated,
            });
        }
        if negated {
            return Err(self.error("expected IN or BETWEEN after NOT"));
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = if self.eat_kind(&TokenKind::Plus) {
                "+"
            } else if self.eat_kind(&TokenKind::Minus) {
                "-"
            } else {
                break;
            };
            let right = self.parse_multiplicative()?;
            left = Expr::Arith {
                op: op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = if self.eat_kind(&TokenKind::Star) {
                "*"
            } else if self.eat_kind(&TokenKind::Slash) {
                "/"
            } else if self.eat_kind(&TokenKind::Percent) {
                "%"
            } else {
                break;
            };
            let right = self.parse_unary()?;
            left = Expr::Arith {
                op: op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat_kind(&TokenKind::Minus) {
            return Ok(Expr::Neg(Box::new(self.parse_unary()?)));
        }
        if self.eat_kind(&TokenKind::Plus) {
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let Some(token) = self.peek().cloned() else {
            return Err(self.error("unexpected end of OQL expression"));
        };
        match token.kind {
            TokenKind::Number(value) => {
                self.pos += 1;
                if value.contains('.') {
                    Ok(Expr::Literal(Literal::Float(value)))
                } else {
                    value
                        .parse::<i64>()
                        .map_err(|_| {
                            format!(
                                "OQL parse error at byte {}: integer literal `{value}` is out of range",
                                token.offset
                            )
                        })?;
                    Ok(Expr::Literal(Literal::Int(value)))
                }
            }
            TokenKind::Str(value) => {
                self.pos += 1;
                Ok(Expr::Literal(Literal::Str(value)))
            }
            TokenKind::LParen => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                if !self.eat_kind(&TokenKind::RParen) {
                    return Err(self.error("expected `)`"));
                }
                Ok(inner)
            }
            TokenKind::Ident(value) => {
                self.pos += 1;
                if value.eq_ignore_ascii_case("TRUE") {
                    return Ok(Expr::Literal(Literal::Bool(true)));
                }
                if value.eq_ignore_ascii_case("FALSE") {
                    return Ok(Expr::Literal(Literal::Bool(false)));
                }
                if value.eq_ignore_ascii_case("NULL") {
                    return Ok(Expr::Literal(Literal::Null));
                }
                let mut parts = vec![value];
                while self.eat_kind(&TokenKind::Dot) {
                    parts.push(self.expect_ident("identifier after `.`")?);
                }
                if self.eat_kind(&TokenKind::LParen) {
                    return Err(format!(
                        "OQL parse error at byte {}: function calls are not supported",
                        token.offset
                    ));
                }
                Ok(Expr::Path(parts))
            }
            _ => Err(self.error("expected expression")),
        }
    }
}

fn validate_alias(alias: &str, offset: usize) -> Result<(), String> {
    let mut chars = alias.chars();
    let Some(first) = chars.next() else {
        return Err(format!("OQL parse error at byte {offset}: empty alias"));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!(
            "OQL parse error at byte {offset}: invalid alias `{alias}`"
        ));
    }
    Ok(())
}

fn is_boolean_column(column: &ResolvedSemanticColumn) -> bool {
    matches!(
        column.type_name.trim().to_ascii_lowercase().as_str(),
        "bool" | "boolean"
    ) || column
        .type_name
        .trim()
        .to_ascii_lowercase()
        .starts_with("bool(")
}

fn resolve_field_path(
    path: &[String],
    columns: &[ResolvedSemanticColumn],
    qualifiers: &[String],
    from: &str,
    scan_alias: &str,
) -> Result<(Vec<String>, bool), String> {
    if path.is_empty() {
        return Err(format!("OQL field reference on `{from}` is empty"));
    }
    if path.len() == 1 {
        let name = &path[0];
        let matches: Vec<&ResolvedSemanticColumn> = columns
            .iter()
            .filter(|column| column.matches_name(name))
            .collect();
        if matches.is_empty() {
            return Err(format!(
                "OQL field `{name}` does not exist on `{from}`"
            ));
        }
        if matches.len() > 1 {
            return Err(format!(
                "OQL field `{name}` is ambiguous on `{from}`"
            ));
        }
        return Ok((vec![name.clone()], is_boolean_column(matches[0])));
    }
    let joined = path.join(".");
    if let Some(column) = columns
        .iter()
        .find(|column| column.field_id.eq_ignore_ascii_case(&joined))
    {
        return Ok((vec![column.logical_name.clone()], is_boolean_column(column)));
    }
    if path.len() == 2 {
        let qualifier = &path[0];
        let field = &path[1];
        if qualifiers
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(qualifier))
        {
            let matches: Vec<&ResolvedSemanticColumn> = columns
                .iter()
                .filter(|column| column.matches_name(field))
                .collect();
            if matches.is_empty() {
                return Err(format!(
                    "OQL field `{qualifier}.{field}` does not exist on `{from}`"
                ));
            }
            if matches.len() > 1 {
                return Err(format!(
                    "OQL field `{qualifier}.{field}` is ambiguous on `{from}`"
                ));
            }
            return Ok((
                vec![qualifier.clone(), field.clone()],
                is_boolean_column(matches[0]),
            ));
        }
        return Err(format!(
            "OQL qualifier `{qualifier}` does not match `{from}` alias `{scan_alias}`"
        ));
    }
    Err(format!(
        "OQL unknown field path `{joined}` on `{from}`"
    ))
}

fn lower_expr(
    ir: &mut IrLowerer,
    scan: ValueId,
    columns: &[ResolvedSemanticColumn],
    qualifiers: &[String],
    from: &str,
    scan_alias: &str,
    expr: &Expr,
) -> Result<(ValueId, bool), String> {
    match expr {
        Expr::Literal(literal) => match literal {
            Literal::Int(value) => Ok((
                ir.literal("int", Some(value), expr_type(false), None)?,
                false,
            )),
            Literal::Float(value) => Ok((
                ir.literal("float", Some(value), expr_type(false), None)?,
                false,
            )),
            Literal::Str(value) => Ok((
                ir.literal("text", Some(value), expr_type(false), None)?,
                false,
            )),
            Literal::Bool(value) => Ok((ir.bool_const(*value, None)?, true)),
            Literal::Null => Ok((
                ir.literal("null", None, expr_type(false), None)?,
                false,
            )),
        },
        Expr::Path(path) => {
            let (parts, is_bool) =
                resolve_field_path(path, columns, qualifiers, from, scan_alias)?;
            let value = ir.column(scan, &parts, is_bool, None)?;
            Ok((value, is_bool))
        }
        Expr::Compare { op, left, right } => {
            let (left, left_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, left)?;
            let (right, right_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, right)?;
            if left_bool || right_bool {
                return Err(
                    "OQL comparison operands must be scalar values, not boolean predicates"
                        .to_string(),
                );
            }
            let value = ir.binary(op, left, right, true, None)?;
            Ok((value, true))
        }
        Expr::And(left, right) | Expr::Or(left, right) => {
            let is_and = matches!(expr, Expr::And(_, _));
            let (left_value, left_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, left)?;
            let (right_value, right_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, right)?;
            if !left_bool || !right_bool {
                return Err(format!(
                    "OQL `{}` operands must be boolean expressions",
                    if is_and { "AND" } else { "OR" }
                ));
            }
            let value = ir.binary(
                if is_and { "AND" } else { "OR" },
                left_value,
                right_value,
                true,
                None,
            )?;
            Ok((value, true))
        }
        Expr::Not(inner) => {
            let (value, is_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, inner)?;
            if !is_bool {
                return Err("OQL NOT operand must be a boolean expression".to_string());
            }
            Ok((ir.not(value, None)?, true))
        }
        Expr::IsNull { expr, negated } => {
            let (value, _) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, expr)?;
            let mut attrs = Attrs::new();
            put_bool(&mut attrs, "negated", *negated);
            let result = ir.standard_expr(
                "std.is_null",
                vec![value],
                attrs,
                Type::Bool,
                None,
            )?;
            Ok((result, true))
        }
        Expr::In {
            expr,
            values,
            negated,
        } => {
            let (value, is_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, expr)?;
            if is_bool {
                return Err("OQL IN left operand must be a scalar value".to_string());
            }
            let mut operands = vec![value];
            for item in values {
                let (item_value, item_bool) =
                    lower_expr(ir, scan, columns, qualifiers, from, scan_alias, item)?;
                if item_bool {
                    return Err("OQL IN list items must be scalar values".to_string());
                }
                operands.push(item_value);
            }
            let mut attrs = Attrs::new();
            put_bool(&mut attrs, "negated", *negated);
            let result = ir.standard_expr(
                "std.in_list",
                operands,
                attrs,
                Type::Bool,
                None,
            )?;
            Ok((result, true))
        }
        Expr::Between {
            expr,
            low,
            high,
            negated,
        } => {
            let (value, is_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, expr)?;
            if is_bool {
                return Err("OQL BETWEEN left operand must be a scalar value".to_string());
            }
            let (low_value, low_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, low)?;
            let (high_value, high_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, high)?;
            if low_bool || high_bool {
                return Err("OQL BETWEEN bounds must be scalar values".to_string());
            }
            let mut attrs = Attrs::new();
            put_bool(&mut attrs, "negated", *negated);
            let result = ir.standard_expr(
                "std.between",
                vec![value, low_value, high_value],
                attrs,
                Type::Bool,
                None,
            )?;
            Ok((result, true))
        }
        Expr::Arith { op, left, right } => {
            let (left_value, left_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, left)?;
            let (right_value, right_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, right)?;
            if left_bool || right_bool {
                return Err("OQL arithmetic operands must be scalar values".to_string());
            }
            let value = ir.binary(op, left_value, right_value, false, None)?;
            Ok((value, false))
        }
        Expr::Neg(inner) => {
            let (value, is_bool) =
                lower_expr(ir, scan, columns, qualifiers, from, scan_alias, inner)?;
            if is_bool {
                return Err("OQL unary minus requires a scalar value".to_string());
            }
            Ok((ir.unary("-", value, expr_type(false), None)?, false))
        }
    }
}

fn lower_query(
    query: &Query,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedOql, String> {
    let resolution = resolve_semantic_scan(
        context,
        output_dialect,
        &query.from,
        query.alias.as_deref(),
    )?;
    let semantic = resolution
        .semantic
        .as_ref()
        .ok_or_else(|| format!("OQL target `{}` did not resolve semantically", query.from))?;
    let columns = semantic.columns.clone();
    let scan_alias = resolution.alias.clone().unwrap_or_default();
    let mut qualifiers = vec![query.from.to_ascii_lowercase(), scan_alias.to_ascii_lowercase()];
    if let Some(last) = query.from.rsplit('.').next() {
        qualifiers.push(last.to_ascii_lowercase());
    }
    qualifiers.sort();
    qualifiers.dedup();

    let mut ir = IrLowerer::new(output_dialect, "query");
    let mut scan_attrs = Attrs::new();
    resolution.write_attrs(&mut scan_attrs);
    let scan = ir.standard_plan("std.scan", Vec::new(), scan_attrs, None)?;
    let mut input = scan;

    if let Some(where_clause) = &query.where_clause {
        let (predicate, is_bool) = lower_expr(
            &mut ir,
            scan,
            &columns,
            &qualifiers,
            &query.from,
            &scan_alias,
            where_clause,
        )?;
        if !is_bool {
            return Err("OQL WHERE clause must be a boolean expression".to_string());
        }
        input = ir.standard_plan(
            "std.filter",
            vec![input, predicate],
            Attrs::new(),
            None,
        )?;
    }

    let mut seen_aliases = std::collections::BTreeSet::new();
    let mut project_operands = vec![input];
    let mut names = Vec::new();
    let mut wildcard = false;
    for item in &query.items {
        match item {
            SelectItem::Star => {
                wildcard = true;
            }
            SelectItem::Expr { expr, alias } => {
                let (value, _) = lower_expr(
                    &mut ir,
                    scan,
                    &columns,
                    &qualifiers,
                    &query.from,
                    &scan_alias,
                    expr,
                )?;
                let name = match alias {
                    Some(alias) => alias.clone(),
                    None => match expr {
                        Expr::Path(path) => path
                            .last()
                            .cloned()
                            .ok_or_else(|| "OQL projection path is empty".to_string())?,
                        _ => {
                            return Err(
                                "OQL non-field projection expressions require an AS alias"
                                    .to_string(),
                            )
                        }
                    },
                };
                validate_alias(&name, 0)?;
                if !seen_aliases.insert(name.to_ascii_lowercase()) {
                    return Err(format!(
                        "OQL duplicate projection output name `{name}`"
                    ));
                }
                project_operands.push(value);
                names.push(name);
            }
        }
    }
    let mut project_attrs = Attrs::new();
    put_strings(&mut project_attrs, "names", &names);
    put_bool(&mut project_attrs, "wildcard", wildcard);
    put_len(&mut project_attrs, "prefixes_len", 0);
    input = ir.standard_plan("std.project", project_operands, project_attrs, None)?;

    if query.distinct {
        input = ir.standard_plan("std.distinct", vec![input], Attrs::new(), None)?;
    }

    if !query.order_by.is_empty() {
        let mut operands = vec![input];
        let mut attrs = Attrs::new();
        let mut asc_values = Vec::new();
        for (index, (expr, asc)) in query.order_by.iter().enumerate() {
            let (value, is_bool) = lower_expr(
                &mut ir,
                scan,
                &columns,
                &qualifiers,
                &query.from,
                &scan_alias,
                expr,
            )?;
            if is_bool {
                return Err("OQL ORDER BY key must be a scalar value".to_string());
            }
            operands.push(value);
            put_bool(&mut attrs, &format!("sort_keys.{index}.asc"), *asc);
            asc_values.push(if *asc { "1" } else { "0" });
        }
        put_str(&mut attrs, "asc", asc_values.join(","));
        input = ir.standard_plan("std.sort", operands, attrs, None)?;
    }

    if query.limit.is_some() || query.offset > 0 {
        let mut attrs = Attrs::new();
        if let Some(limit) = query.limit {
            attrs.insert("limit".to_string(), Attr::Int(limit));
        }
        attrs.insert("offset".to_string(), Attr::Int(query.offset));
        input = ir.standard_plan("std.limit", vec![input], attrs, None)?;
    }

    apply_semantic_field_maps(&mut ir.module, context, output_dialect)?;
    apply_many_to_many_dedup(&mut ir.module)?;
    apply_large_result_aggregate_pushdown(&mut ir.module, context)?;
    apply_index_selection(&mut ir.module, context, output_dialect)?;
    apply_cost_aware_rewrites(&mut ir.module)?;
    let (module, root) = ir.finish(input)?;
    Ok(ParsedOql {
        module,
        root,
        output_dialect,
    })
}
