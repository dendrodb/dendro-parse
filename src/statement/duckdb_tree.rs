//! DuckDB parse-tree → IR-aligned Statement AST for DuckDB syntax extensions.
//!
//! Standard SQLite-compatible SQL is handled by `raw_sqlite`; this fallback
//! walks the generated DuckDB v2.0.1 PEG parse tree for DuckDB syntax
//! (EXCLUDE/REPLACE/RENAME, PIVOT/UNPIVOT, QUALIFY, GROUP/ORDER BY ALL,
//! FROM-first, DISTINCT ON, TRY_CAST, windows, CTEs, set ops, subqueries...).
//! Expressions that are standard SQL are delegated back to the SQLite
//! expression parser via token text and then lowered to `dendro-ir` SSA.

use std::collections::BTreeMap;

use dendro_peg_rust_parser::{grammar_spec, GrammarSpec, Node, NodeKind, ParseTree, TokenType};

use crate::dialect::duckdb::{parse_tree, DialectProfile};
use crate::error::ParseError;
use crate::span::Span;

use super::{
    CommandPart, CommandStatement, Cte, Delete, Dialect, FrameBound, Insert, IrBuilder,
    JoinKind, OnConflictAction, OnConflictClause, OrderItem, PivotClause, Query, Script,
    SelectItem, SetOpBranch, SetOpKind, Stmt, TableRef, UnpivotClause, Update, WindowDef,
    WindowFrame, WindowFrameExclude, WindowFrameMode,
};

struct Tree<'a> {
    tree: &'a ParseTree,
    spec: &'a GrammarSpec,
    sql: &'a str,
}

impl<'a> Tree<'a> {
    fn node(&self, id: usize) -> &'a Node {
        &self.tree.nodes[id]
    }

    fn name(&self, id: usize) -> Option<&'static str> {
        let node = self.node(id);
        if node.kind != NodeKind::Rule {
            return None;
        }
        self.spec.rule_names.get(node.rule_id as usize).copied()
    }

    fn children(&self, id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        self.collect_rules(id, &mut out);
        out
    }

    fn collect_rules(&self, id: usize, out: &mut Vec<usize>) {
        let node = self.node(id);
        for &child in &node.children {
            let child_node = self.node(child);
            match child_node.kind {
                NodeKind::Rule => out.push(child),
                NodeKind::Literal | NodeKind::Atom => {}
                _ => self.collect_rules(child, out),
            }
        }
    }

    fn child_named(&self, id: usize, name: &str) -> Option<usize> {
        self.children(id)
            .into_iter()
            .find(|child| self.name(*child) == Some(name))
    }

    fn children_named(&self, id: usize, name: &str) -> Vec<usize> {
        self.children(id)
            .into_iter()
            .filter(|child| self.name(*child) == Some(name))
            .collect()
    }

    fn descendant(&self, id: usize, name: &str) -> Option<usize> {
        for child in self.children(id) {
            if self.name(child) == Some(name) {
                return Some(child);
            }
            if let Some(found) = self.descendant(child, name) {
                return Some(found);
            }
        }
        None
    }

    fn descendants_list(&self, id: usize, name: &str) -> Vec<usize> {
        let mut out = Vec::new();
        self.collect_descendants(id, name, &mut out);
        out
    }

    fn collect_descendants(&self, id: usize, name: &str, out: &mut Vec<usize>) {
        for child in self.children(id) {
            if self.name(child) == Some(name) {
                out.push(child);
            } else {
                self.collect_descendants(child, name, out);
            }
        }
    }

    fn text(&self, id: usize) -> String {
        let node = self.node(id);
        if node.kind != NodeKind::Rule {
            return String::new();
        }
        let tokens = &self.tree.tokens;
        let begin = node.begin_tok.min(tokens.len());
        let end = node.end_tok.min(tokens.len());
        if begin >= end {
            return String::new();
        }
        let start = tokens[begin].offset;
        let last = &tokens[end - 1];
        let finish = (last.offset + last.length).min(self.sql.len()).max(start);
        if start <= finish && self.sql.is_char_boundary(start) && self.sql.is_char_boundary(finish) {
            self.sql[start..finish].trim().to_string()
        } else {
            tokens[begin..end]
                .iter()
                .filter(|t| t.token_type != TokenType::EndOfInput && !t.text.is_empty())
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        }
    }

    fn tokens(&self, id: usize) -> Vec<&'a str> {
        let node = self.node(id);
        let tokens = &self.tree.tokens;
        let begin = node.begin_tok.min(tokens.len());
        let end = node.end_tok.min(tokens.len());
        tokens[begin..end]
            .iter()
            .filter(|t| t.token_type != TokenType::EndOfInput && !t.text.is_empty())
            .map(|t| t.text.as_str())
            .collect()
    }

    fn identifier(&self, id: usize) -> String {
        let text = self.text(id);
        unquote_identifier(text.trim())
    }

    fn scalar_name(&self, id: usize) -> String {
        let text = self.text(id);
        let last = text.rsplit('.').next().unwrap_or(&text);
        unquote_identifier(last.trim())
    }

    fn alias_info(&self, id: usize) -> (Option<String>, Vec<String>) {
        let tokens = self.tokens(id);
        let mut index = 0usize;
        if tokens
            .get(index)
            .is_some_and(|t| t.eq_ignore_ascii_case("AS"))
        {
            index += 1;
        }
        let Some(alias_tok) = tokens.get(index) else {
            return (None, Vec::new());
        };
        let alias = unquote_identifier(alias_tok);
        index += 1;
        let mut columns = Vec::new();
        if tokens.get(index) == Some(&"(") {
            index += 1;
            while index < tokens.len() && tokens[index] != ")" {
                if tokens[index] != "," {
                    columns.push(unquote_identifier(tokens[index]));
                }
                index += 1;
            }
        }
        (Some(alias), columns)
    }
}

fn unquote_identifier(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 {
        let first = trimmed.as_bytes()[0];
        let last = trimmed.as_bytes()[trimmed.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'`' && last == b'`') {
            return trimmed[1..trimmed.len() - 1].replace("\"\"", "\"");
        }
    }
    trimmed.to_string()
}

struct Parser<'a> {
    tree: Tree<'a>,
    builder: IrBuilder,
    params: usize,
}

pub(super) fn parse_script(sql: &str) -> Result<Script, ParseError> {
    let tree = parse_tree(sql, DialectProfile::DuckDb).map_err(|message| {
        let offset = message
            .split("offset ")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|digits| digits.parse::<usize>().ok())
            .unwrap_or(0)
            .min(sql.len());
        ParseError::syntax(
            Span::from_offsets(sql, offset, offset),
            message,
        )
    })?;
    let spec = grammar_spec();
    let tree = Tree {
        tree: &tree,
        spec,
        sql: &tree.normalized_sql,
    };
    let mut parser = Parser {
        tree,
        builder: IrBuilder::new(Dialect::Duckdb),
        params: 0,
    };
    let root = parser.tree.node(parser.tree.tree.root);
    if root.kind != NodeKind::Rule {
        return Err(ParseError::syntax(Span::START, "empty DuckDB parse tree"));
    }
    let statements = parser.tree.descendants_list(parser.tree.tree.root, "Statement");
    let mut statements_out = Vec::new();
    if statements.is_empty() {
        return Err(ParseError::syntax(Span::START, "empty DuckDB statement"));
    }
    for statement in statements {
        let child = parser
            .tree
            .children(statement)
            .into_iter()
            .find(|id| parser.tree.name(*id).is_some_and(|name| name != "Statement"));
        let Some(child) = child else {
            continue;
        };
        let name = parser.tree.name(child).unwrap_or("");
        match name {
            "SelectStatement" => {
                if let Some(describe) = parser.tree.descendant(child, "DescribeStatement") {
                    let kind = parser.command_kind(describe, "DescribeStatement");
                    let mut parts = Vec::new();
                    parser.collect_command_parts(describe, &mut parts)?;
                    statements_out.push(Stmt::Command(CommandStatement { kind, parts }));
                } else {
                    let query = parser.parse_select_statement(child)?;
                    statements_out.push(Stmt::Query(query));
                }
            }
            "ValuesClause" => {
                let query = parser.parse_values_query(child)?;
                statements_out.push(Stmt::Query(query));
            }
            "InsertStatement" => {
                statements_out.push(Stmt::Insert(parser.parse_insert_statement(child)?));
            }
            "UpdateStatement" => {
                statements_out.push(Stmt::Update(parser.parse_update_statement(child)?));
            }
            "DeleteStatement" => {
                statements_out.push(Stmt::Delete(parser.parse_delete_statement(child)?));
            }
            "TransactionStatement" => {
                let text = parser.tree.text(child).to_ascii_uppercase();
                if text.starts_with("COMMIT") || text.starts_with("END") {
                    statements_out.push(Stmt::Commit);
                } else if text.starts_with("ROLLBACK") || text.starts_with("ABORT") {
                    statements_out.push(Stmt::Rollback);
                } else {
                    statements_out.push(Stmt::Begin);
                }
            }
            "TruncateStatement" => {
                let name = parser
                    .tree
                    .descendant(child, "BaseTableName")
                    .map(|n| parser.tree.scalar_name(n))
                    .unwrap_or_default();
                statements_out.push(Stmt::Truncate { names: vec![name] });
            }
            other => {
                let kind = parser.command_kind(child, other);
                let mut parts = Vec::new();
                parser.collect_command_parts(child, &mut parts)?;
                statements_out.push(Stmt::Command(CommandStatement { kind, parts }));
            }
        }
    }
    let (module, subqueries) = parser.builder.finish()?;
    Ok(Script {
        dialect: Dialect::Duckdb,
        module,
        statements: statements_out,
        params: parser.params,
        subqueries,
    })
}

impl<'a> Parser<'a> {
    fn unsupported<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError::unsupported(Span::START, message))
    }

    fn empty_query(&self) -> Query {
        Query {
            distinct: false,
            distinct_on: Vec::new(),
            items: Vec::new(),
            from: None,
            filter: None,
            group_by: Vec::new(),
            group_by_all: false,
            having: None,
            window_defs: Vec::new(),
            qualify: None,
            order_by: Vec::new(),
            order_by_all: false,
            limit: None,
            offset: None,
            limit_percent: false,
            fetch_with_ties: false,
            with: Vec::new(),
            recursive: false,
            set_ops: Vec::new(),
            values: None,
        }
    }

    fn command_kind(&self, id: usize, rule: &str) -> String {
        let tokens: Vec<String> = self
            .tree
            .tokens(id)
            .into_iter()
            .map(|t| t.to_ascii_uppercase())
            .collect();
        let after = |keyword: &str| -> Option<String> {
            let pos = tokens.iter().position(|t| t == keyword)?;
            tokens[pos + 1..]
                .iter()
                .find(|t| {
                    !matches!(
                        t.as_str(),
                        "OR" | "REPLACE" | "TEMP" | "TEMPORARY" | "PERSISTENT" | "UNIQUE"
                            | "SECURE" | "DATABASE" | "IF" | "NOT" | "EXISTS" | "FORCE"
                    )
                })
                .cloned()
        };
        match rule {
            "CreateStatement" => format!(
                "CREATE {}",
                tokens
                    .iter()
                    .skip_while(|t| *t == "CREATE")
                    .find(|t| {
                        matches!(
                            t.as_str(),
                            "TABLE" | "VIEW" | "INDEX" | "SEQUENCE" | "TYPE" | "MACRO"
                                | "SCHEMA" | "SECRET" | "TRIGGER" | "EXTENSION" | "FUNCTION"
                        )
                    })
                    .cloned()
                    .unwrap_or_else(|| "OBJECT".to_string())
            ),
            "AlterStatement" => format!("ALTER {}", after("ALTER").unwrap_or_else(|| "OBJECT".to_string())),
            "DropStatement" => format!("DROP {}", after("DROP").unwrap_or_else(|| "OBJECT".to_string())),
            "DescribeStatement" => tokens
                .first()
                .cloned()
                .unwrap_or_else(|| "DESCRIBE".to_string()),
            "TransactionStatement" => tokens
                .first()
                .cloned()
                .unwrap_or_else(|| "TRANSACTION".to_string()),
            "CopyStatement" => "COPY".to_string(),
            "ExportStatement" => "EXPORT DATABASE".to_string(),
            "ImportStatement" => "IMPORT DATABASE".to_string(),
            "AttachStatement" => "ATTACH".to_string(),
            "DetachStatement" => "DETACH".to_string(),
            "LoadStatement" => "LOAD".to_string(),
            "InstallStatement" => "INSTALL".to_string(),
            "UseStatement" => "USE".to_string(),
            "CallStatement" => "CALL".to_string(),
            "PragmaStatement" => "PRAGMA".to_string(),
            "CheckpointStatement" => "CHECKPOINT".to_string(),
            "VacuumStatement" => "VACUUM".to_string(),
            "AnalyzeStatement" => "ANALYZE".to_string(),
            "CommentStatement" => "COMMENT".to_string(),
            "PrepareStatement" => "PREPARE".to_string(),
            "ExecuteStatement" => "EXECUTE".to_string(),
            "DeallocateStatement" => "DEALLOCATE".to_string(),
            "ExplainStatement" => "EXPLAIN".to_string(),
            "SetStatement" => "SET".to_string(),
            "ResetStatement" => "RESET".to_string(),
            "MergeIntoStatement" => "MERGE".to_string(),
            "UpdateExtensionsStatement" => "UPDATE EXTENSIONS".to_string(),
            "CreateExtensionRepositoryStmt" | "CreateExtensionRepositoryFromHostStmt" => {
                "CREATE EXTENSION REPOSITORY".to_string()
            }
            "DropExtensionRepositoryStmt" => "DROP EXTENSION REPOSITORY".to_string(),
            other => format!("DUCKDB {}", other.to_ascii_uppercase()),
        }
    }

    fn token_part(token_type: TokenType, text: &str) -> CommandPart {
        match token_type {
            TokenType::Keyword => CommandPart::Keyword(text.to_string()),
            TokenType::Identifier => CommandPart::Identifier(text.to_string()),
            TokenType::NumberLiteral | TokenType::StringLiteral => {
                CommandPart::Literal(text.to_string())
            }
            TokenType::Operator | TokenType::Terminator => CommandPart::Operator(text.to_string()),
            _ => CommandPart::Literal(text.to_string()),
        }
    }

    fn collect_raw_token_parts(&self, id: usize, parts: &mut Vec<CommandPart>) {
        let node = self.tree.node(id);
        match node.kind {
            NodeKind::Rule
            | NodeKind::Sequence
            | NodeKind::Choice
            | NodeKind::Optional
            | NodeKind::Repeat
            | NodeKind::OptionalRepeat => {
                for &child in &node.children {
                    self.collect_raw_token_parts(child, parts);
                }
            }
            NodeKind::Literal | NodeKind::Atom => {
                let tokens = &self.tree.tree.tokens;
                let begin = node.begin_tok.min(tokens.len());
                let end = node.end_tok.min(tokens.len());
                for token in &tokens[begin..end] {
                    if token.token_type == TokenType::EndOfInput || token.text.is_empty() {
                        continue;
                    }
                    parts.push(Self::token_part(token.token_type, &token.text));
                }
            }
        }
    }

    fn collect_command_parts(
        &mut self,
        id: usize,
        parts: &mut Vec<CommandPart>,
    ) -> Result<(), ParseError> {
        let node = self.tree.node(id);
        if node.kind == NodeKind::Rule {
            let name = self.tree.name(id).unwrap_or("");
            if name == "Expression" {
                match self.parse_expr(id) {
                    Ok(expr) => {
                        parts.push(CommandPart::Expression(expr));
                        return Ok(());
                    }
                    Err(_) => {
                        self.collect_raw_token_parts(id, parts);
                        return Ok(());
                    }
                }
            }
            if name == "SelectStatementInternal" || name == "SelectStatement" {
                match self.parse_select_internal(if name == "SelectStatement" {
                    self.tree
                        .child_named(id, "SelectStatementInternal")
                        .unwrap_or(id)
                } else {
                    id
                }) {
                    Ok(query) => {
                        parts.push(CommandPart::Query(Box::new(query)));
                        return Ok(());
                    }
                    Err(_) => {
                        self.collect_raw_token_parts(id, parts);
                        return Ok(());
                    }
                }
            }
        }
        match node.kind {
            NodeKind::Rule
            | NodeKind::Sequence
            | NodeKind::Choice
            | NodeKind::Optional
            | NodeKind::Repeat
            | NodeKind::OptionalRepeat => {
                for &child in &node.children {
                    self.collect_command_parts(child, parts)?;
                }
            }
            NodeKind::Literal | NodeKind::Atom => {
                let tokens = &self.tree.tree.tokens;
                let begin = node.begin_tok.min(tokens.len());
                let end = node.end_tok.min(tokens.len());
                for token in &tokens[begin..end] {
                    if token.token_type == TokenType::EndOfInput || token.text.is_empty() {
                        continue;
                    }
                    parts.push(Self::token_part(token.token_type, &token.text));
                }
            }
        }
        Ok(())
    }

    fn parse_returning(&mut self, id: usize) -> Result<Vec<SelectItem>, ParseError> {
        let Some(returning) = self.tree.child_named(id, "ReturningClause") else {
            return Ok(Vec::new());
        };
        let Some(targets) = self.tree.child_named(returning, "TargetList") else {
            return Ok(Vec::new());
        };
        self.parse_target_list(targets)
    }

    fn parse_update_set_list(
        &mut self,
        id: usize,
        assignments: &mut Vec<(String, super::Expr)>,
        tuple_assignments: &mut Vec<(Vec<String>, super::Expr)>,
    ) -> Result<(), ParseError> {
        for clause in self.tree.children_named(id, "UpdateSetClause") {
            let child = self
                .tree
                .children(clause)
                .into_iter()
                .next()
                .unwrap_or(clause);
            match self.tree.name(child) {
                Some("UpdateSetElement") => {
                    let target = self
                        .tree
                        .child_named(child, "UpdateSetColumnTarget")
                        .map(|n| self.tree.scalar_name(n))
                        .unwrap_or_default();
                    if let Some(expr) = self.find_expression(child) {
                        assignments.push((target, self.parse_expr(expr)?));
                    }
                }
                Some("UpdateSetTuple") => {
                    let columns = self
                        .tree
                        .descendants_list(child, "ColumnName")
                        .into_iter()
                        .map(|n| self.tree.scalar_name(n))
                        .collect::<Vec<_>>();
                    if let Some(expr) = self.find_expression(child) {
                        tuple_assignments.push((columns, self.parse_expr(expr)?));
                    }
                }
                other => {
                    // Fallback: parse direct UpdateSetColumnTarget/Expression.
                    if let (Some(target), Some(expr)) = (
                        self.tree.descendant(child, "UpdateSetColumnTarget"),
                        self.find_expression(child),
                    ) {
                        assignments.push((self.tree.scalar_name(target), self.parse_expr(expr)?));
                    } else if let Some(expr) = self.find_expression(child) {
                        let _ = other;
                        assignments.push((String::new(), self.parse_expr(expr)?));
                    }
                }
            }
        }
        Ok(())
    }

    fn parse_insert_statement(&mut self, id: usize) -> Result<Insert, ParseError> {
        let text = self.tree.text(id).to_ascii_uppercase();
        let table = self
            .tree
            .descendant(id, "BaseTableName")
            .map(|n| self.tree.scalar_name(n))
            .ok_or_else(|| ParseError::unsupported(Span::START, "INSERT target missing"))?;
        let columns = self
            .tree
            .descendant(id, "InsertColumnList")
            .map(|list| {
                self.tree
                    .descendants_list(list, "ColId")
                    .into_iter()
                    .map(|n| self.tree.identifier(n))
                    .collect::<Vec<_>>()
            });
        let mut rows = Vec::new();
        let mut source = None;
        let default_values = text.contains("DEFAULT VALUES");
        if let Some(internal) = self.tree.descendant(id, "SelectStatementInternal") {
            let query = self.parse_select_internal(internal)?;
            if let Some(values) = query.values.clone() {
                rows = values;
            } else {
                source = Some(Box::new(query));
            }
        }
        let returning = self.parse_returning(id)?;
        let on_conflict = self.parse_on_conflict(id)?;
        Ok(Insert {
            table,
            columns,
            rows,
            source,
            default_values,
            returning,
            by_name: text.contains("BY NAME"),
            or_replace: text.contains("OR REPLACE"),
            or_ignore: text.contains("OR IGNORE"),
            on_conflict,
        })
    }

    fn parse_on_conflict(&mut self, id: usize) -> Result<Option<OnConflictClause>, ParseError> {
        let Some(clause) = self.tree.descendant(id, "OnConflictClause") else {
            return Ok(None);
        };
        let target = self
            .tree
            .descendant(clause, "ColumnIdList")
            .map(|list| {
                let text = self.tree.text(list);
                let trimmed = text.trim();
                let inner = trimmed
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(trimmed);
                inner
                    .split(',')
                    .map(|part| unquote_identifier(part.trim()))
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let update = self.tree.descendant(clause, "OnConflictUpdate");
        let (action, assignments, where_expr) = if let Some(update) = update {
            let mut assignments = Vec::new();
            let mut tuple_assignments = Vec::new();
            if let Some(list) = self.tree.child_named(update, "UpdateSetClauseList") {
                self.parse_update_set_list(list, &mut assignments, &mut tuple_assignments)?;
            }
            let where_expr = self
                .tree
                .child_named(update, "WhereClause")
                .and_then(|w| self.tree.child_named(w, "Expression"))
                .map(|e| self.parse_expr(e))
                .transpose()?;
            (OnConflictAction::Update, assignments, where_expr)
        } else {
            (OnConflictAction::Nothing, Vec::new(), None)
        };
        Ok(Some(OnConflictClause {
            target,
            action,
            assignments,
            where_expr,
        }))
    }

    fn parse_update_statement(&mut self, id: usize) -> Result<Update, ParseError> {
        let target = self
            .tree
            .descendant(id, "BaseTableName")
            .map(|n| self.tree.scalar_name(n))
            .ok_or_else(|| ParseError::unsupported(Span::START, "UPDATE target missing"))?;
        let alias = self
            .tree
            .descendant(id, "UpdateAlias")
            .map(|n| self.tree.identifier(n));
        let mut assignments = Vec::new();
        let mut tuple_assignments = Vec::new();
        if let Some(list) = self.tree.descendant(id, "UpdateSetClauseList") {
            self.parse_update_set_list(list, &mut assignments, &mut tuple_assignments)?;
        }
        let from = match self.tree.child_named(id, "FromClause") {
            Some(from) => self.parse_from_clause(from)?,
            None => None,
        };
        let filter = self
            .tree
            .child_named(id, "WhereClause")
            .and_then(|w| self.tree.child_named(w, "Expression"))
            .map(|e| self.parse_expr(e))
            .transpose()?;
        let returning = self.parse_returning(id)?;
        Ok(Update {
            table: target,
            alias,
            assignments,
            tuple_assignments,
            from,
            filter,
            returning,
        })
    }

    fn parse_delete_statement(&mut self, id: usize) -> Result<Delete, ParseError> {
        let target = self
            .tree
            .descendant(id, "BaseTableName")
            .map(|n| self.tree.scalar_name(n))
            .ok_or_else(|| ParseError::unsupported(Span::START, "DELETE target missing"))?;
        let alias = self
            .tree
            .descendant(id, "TargetOptAlias")
            .and_then(|n| self.tree.child_named(n, "TargetAlias"))
            .map(|a| self.tree.alias_info(a).0)
            .unwrap_or(None);
        let mut using = Vec::new();
        if let Some(using_clause) = self.tree.child_named(id, "DeleteUsingClause") {
            for table in self.tree.children_named(using_clause, "TableRef") {
                using.push(self.parse_table_ref(table)?);
            }
        }
        let filter = self
            .tree
            .child_named(id, "WhereClause")
            .and_then(|w| self.tree.child_named(w, "Expression"))
            .map(|e| self.parse_expr(e))
            .transpose()?;
        let returning = self.parse_returning(id)?;
        Ok(Delete {
            table: target,
            alias,
            using,
            filter,
            returning,
        })
    }

    fn parse_select_statement(&mut self, id: usize) -> Result<Query, ParseError> {
        let internal = self
            .tree
            .child_named(id, "SelectStatementInternal")
            .ok_or_else(|| ParseError::syntax(Span::START, "missing SelectStatementInternal"))?;
        self.parse_select_internal(internal)
    }

    fn parse_select_internal(&mut self, id: usize) -> Result<Query, ParseError> {
        let mut with = Vec::new();
        let mut recursive = false;
        if let Some(with_node) = self.tree.child_named(id, "WithClause") {
            let (ctes, is_recursive) = self.parse_with(with_node)?;
            with = ctes;
            recursive = is_recursive;
        }
        let chain = self
            .tree
            .child_named(id, "SelectSetOpChain")
            .ok_or_else(|| ParseError::unsupported(Span::START, "DuckDB SELECT without set-op chain"))?;
        let mut query = self.parse_select_chain(chain)?;
        if !with.is_empty() {
            query.with = with;
            query.recursive = recursive;
        }
        if let Some(modifiers) = self.tree.child_named(id, "ResultModifiers") {
            self.apply_result_modifiers(&mut query, modifiers)?;
        }
        Ok(query)
    }

    fn parse_with(&mut self, id: usize) -> Result<(Vec<Cte>, bool), ParseError> {
        let text = self.tree.text(id).to_ascii_uppercase();
        let recursive = text.starts_with("WITH RECURSIVE")
            || self.tree.child_named(id, "Recursive").is_some();
        let mut ctes = Vec::new();
        for stmt in self.tree.children_named(id, "WithStatement") {
            let name = match self.tree.child_named(stmt, "ColIdOrString") {
                Some(node) => self.tree.identifier(node),
                None => return self.unsupported("CTE without a name"),
            };
            let columns = self.tree.child_named(stmt, "ColumnAliases").map(|alias| {
                self.tree
                    .children_named(alias, "ColIdOrString")
                    .into_iter()
                    .map(|c| self.tree.identifier(c))
                    .collect::<Vec<_>>()
            });
            let materialized = self.tree.child_named(stmt, "Materialized").map(|node| {
                !self.tree.text(node).to_ascii_uppercase().contains("NOT")
            });
            let body = self
                .tree
                .child_named(stmt, "CTEBody")
                .ok_or_else(|| ParseError::unsupported(Span::START, "CTE without a body"))?;
            let select_body = self
                .tree
                .child_named(body, "CTESelectBody")
                .ok_or_else(|| ParseError::unsupported(Span::START, "DML body in CTE is not supported"))?;
            let internal = self
                .tree
                .child_named(select_body, "SelectStatementInternal")
                .ok_or_else(|| ParseError::unsupported(Span::START, "CTE SELECT body missing"))?;
            let query = self.parse_select_internal(internal)?;
            ctes.push(Cte {
                name,
                columns,
                query: Box::new(query),
                materialized,
            });
        }
        Ok((ctes, recursive))
    }

    fn parse_select_chain(&mut self, id: usize) -> Result<Query, ParseError> {
        let mut left = {
            let first = self
                .tree
                .child_named(id, "IntersectChain")
                .ok_or_else(|| ParseError::unsupported(Span::START, "empty SELECT chain"))?;
            self.parse_intersect_chain(first)?
        };
        for tail in self.tree.children_named(id, "SelectSetOpChainTail") {
            let clause = self
                .tree
                .child_named(tail, "SetopClause")
                .ok_or_else(|| ParseError::unsupported(Span::START, "set-op tail without clause"))?;
            let (kind, all, by_name) = self.parse_setop_clause(clause)?;
            let right_chain = self
                .tree
                .child_named(tail, "IntersectChain")
                .ok_or_else(|| ParseError::unsupported(Span::START, "set-op without right operand"))?;
            let right = self.parse_intersect_chain(right_chain)?;
            left.set_ops.push(SetOpBranch {
                kind,
                all,
                by_name,
                query: Box::new(right),
            });
        }
        Ok(left)
    }

    fn parse_intersect_chain(&mut self, id: usize) -> Result<Query, ParseError> {
        let mut left = match self.tree.child_named(id, "SelectAtom") {
            Some(atom) => self.parse_select_atom(atom)?,
            None => return self.unsupported("empty INTERSECT chain"),
        };
        for tail in self.tree.children_named(id, "IntersectChainTail") {
            let clause = self
                .tree
                .child_named(tail, "SetIntersectClause")
                .ok_or_else(|| ParseError::unsupported(Span::START, "INTERSECT tail without clause"))?;
            let text = self.tree.text(clause).to_ascii_uppercase();
            let all = text.contains("ALL") && !text.contains("DISTINCT");
            let atom = self
                .tree
                .child_named(tail, "SelectAtom")
                .ok_or_else(|| ParseError::unsupported(Span::START, "INTERSECT without right operand"))?;
            let right = self.parse_select_atom(atom)?;
            left.set_ops.push(SetOpBranch {
                kind: SetOpKind::Intersect,
                all,
                by_name: false,
                query: Box::new(right),
            });
        }
        Ok(left)
    }

    fn parse_setop_clause(&self, id: usize) -> Result<(SetOpKind, bool, bool), ParseError> {
        let text = self.tree.text(id).to_ascii_uppercase();
        let kind = if text.contains("EXCEPT") {
            SetOpKind::Except
        } else if text.contains("UNION") {
            SetOpKind::Union
        } else {
            return Err(ParseError::unsupported(Span::START, "unsupported set operation"));
        };
        let all = text.contains("ALL") && !text.contains("DISTINCT");
        let by_name = text.contains("BY NAME");
        Ok((kind, all, by_name))
    }

    fn parse_select_atom(&mut self, id: usize) -> Result<Query, ParseError> {
        if let Some(parens) = self.tree.child_named(id, "SelectParens") {
            let internal = self
                .tree
                .child_named(parens, "SelectStatementInternal")
                .ok_or_else(|| ParseError::unsupported(Span::START, "parenthesized SELECT missing body"))?;
            return self.parse_select_internal(internal);
        }
        let statement_type = self
            .tree
            .child_named(id, "SelectStatementType")
            .ok_or_else(|| ParseError::unsupported(Span::START, "unsupported SELECT atom"))?;
        let child = self
            .tree
            .children(statement_type)
            .into_iter()
            .next()
            .ok_or_else(|| ParseError::unsupported(Span::START, "empty SELECT atom"))?;
        match self.tree.name(child) {
            Some("OptionalParensSimpleSelect") => {
                let simple = if let Some(parens) = self.tree.child_named(child, "SimpleSelectParens") {
                    self.tree.child_named(parens, "SimpleSelect")
                } else {
                    Some(child).filter(|_| self.tree.name(child) == Some("SimpleSelect"))
                        .or_else(|| self.tree.child_named(child, "SimpleSelect"))
                };
                let simple = simple.ok_or_else(|| ParseError::unsupported(Span::START, "missing SimpleSelect"))?;
                self.parse_simple_select(simple)
            }
            Some("ValuesClause") => self.parse_values_query(child),
            Some("TableStatement") => {
                let name = self
                    .tree
                    .descendant(child, "TableName")
                    .map(|n| self.tree.scalar_name(n))
                    .ok_or_else(|| ParseError::unsupported(Span::START, "TABLE without a name"))?;
                let mut query = self.empty_query();
                query.items.push(SelectItem::Wildcard {
                    table: None,
                    exclude: Vec::new(),
                    replace: Vec::new(),
                    rename: Vec::new(),
                });
                query.from = Some(TableRef::Table { name, alias: None });
                Ok(query)
            }
            Some("PivotStatement") => self.parse_pivot_statement(child),
            Some("UnpivotStatement") => self.parse_unpivot_statement(child),
            other => self.unsupported(format!("DuckDB SELECT atom {other:?}")),
        }
    }

    fn parse_simple_select(&mut self, id: usize) -> Result<Query, ParseError> {
        let mut query = self.empty_query();
        if let Some(select_from) = self.tree.child_named(id, "SelectFrom") {
            let child = self
                .tree
                .children(select_from)
                .into_iter()
                .next()
                .ok_or_else(|| ParseError::unsupported(Span::START, "empty SelectFrom"))?;
            let (select_clause, from_clause) = match self.tree.name(child) {
                Some("SelectFromClause") => (
                    self.tree.child_named(child, "SelectClause"),
                    self.tree.child_named(child, "FromClause"),
                ),
                Some("FromSelectClause") => (
                    self.tree.child_named(child, "SelectClause"),
                    self.tree.child_named(child, "FromClause"),
                ),
                other => return self.unsupported(format!("DuckDB SelectFrom {other:?}")),
            };
            if let Some(clause) = select_clause {
                self.parse_select_clause(clause, &mut query)?;
            }
            if let Some(from) = from_clause {
                query.from = self.parse_from_clause(from)?;
            }
        } else if let Some(clause) = self.tree.child_named(id, "SelectClause") {
            self.parse_select_clause(clause, &mut query)?;
        }
        if let Some(where_clause) = self.tree.child_named(id, "WhereClause") {
            if let Some(expr) = self.tree.child_named(where_clause, "Expression") {
                query.filter = Some(self.parse_expr(expr)?);
            }
        }
        if let Some(group) = self.tree.child_named(id, "GroupByClause") {
            let exprs = self.tree.child_named(group, "GroupByExpressions").ok_or_else(|| {
                ParseError::unsupported(Span::START, "GROUP BY without expressions")
            })?;
            if self.tree.child_named(exprs, "GroupByAll").is_some() {
                query.group_by_all = true;
            } else if let Some(list) = self.tree.child_named(exprs, "GroupByList") {
                for item in self.tree.children_named(list, "GroupByExpression") {
                    if let Some(expr) = self.find_expression(item) {
                        query.group_by.push(self.parse_expr(expr)?);
                    }
                }
            }
        }
        if let Some(having) = self.tree.child_named(id, "HavingClause") {
            if let Some(expr) = self.tree.child_named(having, "Expression") {
                query.having = Some(self.parse_expr(expr)?);
            }
        }
        if let Some(window_clause) = self.tree.child_named(id, "WindowClause") {
            for definition in self.tree.children_named(window_clause, "WindowDefinition") {
                query.window_defs.push(self.parse_window_definition(definition)?);
            }
        }
        if let Some(qualify) = self.tree.child_named(id, "QualifyClause") {
            if let Some(expr) = self.tree.child_named(qualify, "Expression") {
                query.qualify = Some(self.parse_expr(expr)?);
            }
        }
        Ok(query)
    }

    fn find_expression(&self, id: usize) -> Option<usize> {
        if self.tree.name(id) == Some("Expression") {
            return Some(id);
        }
        self.tree.descendant(id, "Expression")
    }

    fn parse_select_clause(&mut self, id: usize, query: &mut Query) -> Result<(), ParseError> {
        if let Some(distinct) = self.tree.child_named(id, "DistinctClause") {
            if let Some(on) = self.tree.child_named(distinct, "DistinctOn") {
                query.distinct = true;
                if let Some(targets) = self.tree.child_named(on, "DistinctOnTargets") {
                    for expr in self.tree.children_named(targets, "Expression") {
                        query.distinct_on.push(self.parse_expr(expr)?);
                    }
                }
            } else {
                query.distinct = true;
            }
        }
        if let Some(targets) = self.tree.child_named(id, "TargetList") {
            query.items = self.parse_target_list(targets)?;
        }
        Ok(())
    }

    fn parse_target_list(&mut self, id: usize) -> Result<Vec<SelectItem>, ParseError> {
        let mut items = Vec::new();
        for aliased in self.tree.children_named(id, "AliasedExpression") {
            if let Some(item) = self.parse_aliased_expression(aliased)? {
                items.push(item);
            }
        }
        Ok(items)
    }

    fn parse_aliased_expression(&mut self, id: usize) -> Result<Option<SelectItem>, ParseError> {
        let mut alias = None;
        let expr_node = if let Some(as_col) = self.tree.child_named(id, "ExpressionAsCollabel") {
            if let Some(label) = self.tree.child_named(as_col, "ColLabelOrString") {
                alias = Some(self.tree.identifier(label));
            }
            self.tree
                .child_named(as_col, "Expression")
                .ok_or_else(|| ParseError::unsupported(Span::START, "aliased expression missing body"))?
        } else if let Some(opt) = self.tree.child_named(id, "ExpressionOptIdentifier") {
            let expr = self
                .tree
                .child_named(opt, "Expression")
                .ok_or_else(|| ParseError::unsupported(Span::START, "expression missing body"))?;
            let whole = self.tree.text(opt);
            let expr_text = self.tree.text(expr);
            if whole.len() > expr_text.len() && whole.starts_with(&expr_text) {
                let rest = whole[expr_text.len()..].trim();
                if !rest.is_empty() {
                    alias = Some(unquote_identifier(rest));
                }
            } else if let Some(label) = self.tree.child_named(opt, "BareColLabel") {
                alias = Some(self.tree.identifier(label));
            }
            expr
        } else if let Some(named) = self.tree.child_named(id, "ColIdExpression") {
            alias = self.tree.child_named(named, "ColId").map(|n| self.tree.identifier(n));
            self.tree
                .child_named(named, "Expression")
                .ok_or_else(|| ParseError::unsupported(Span::START, "named expression missing body"))?
        } else {
            return self.unsupported("unsupported DuckDB target expression");
        };

        if let Some(star) = self.tree.descendant(expr_node, "StarExpression") {
            return Ok(Some(self.parse_star_expression(star)?));
        }
        let expr = self.parse_expr(expr_node)?;
        Ok(Some(SelectItem::Expr { expr, alias }))
    }

    fn parse_star_expression(&mut self, id: usize) -> Result<SelectItem, ParseError> {
        let mut table = None;
        if let Some(qualifier) = self.tree.child_named(id, "StarQualifierList") {
            let text = self.tree.text(qualifier);
            let trimmed = text.trim().trim_end_matches('.').trim();
            let last = trimmed.rsplit('.').next().unwrap_or(trimmed);
            if !last.is_empty() {
                table = Some(unquote_identifier(last));
            }
        }
        let mut exclude = Vec::new();
        if let Some(list) = self.tree.child_named(id, "ExcludeList") {
            for name in self.tree.descendants_list(list, "ExcludeName") {
                exclude.push(self.tree.scalar_name(name));
            }
        }
        let mut replace = Vec::new();
        if let Some(list) = self.tree.child_named(id, "ReplaceList") {
            for entry in self.tree.descendants_list(list, "ReplaceEntry") {
                let expr_node = self
                    .tree
                    .child_named(entry, "Expression")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "REPLACE entry without expression"))?;
                let alias = self
                    .tree
                    .child_named(entry, "ColumnReference")
                    .map(|n| self.tree.scalar_name(n))
                    .unwrap_or_else(|| "?column?".to_string());
                let expr = self.parse_expr(expr_node)?;
                replace.push((expr, alias));
            }
        }
        let mut rename = Vec::new();
        if let Some(list) = self.tree.child_named(id, "RenameList") {
            for entry in self.tree.descendants_list(list, "RenameEntry") {
                let old = self
                    .tree
                    .child_named(entry, "ExcludeName")
                    .map(|n| self.tree.scalar_name(n))
                    .unwrap_or_default();
                let new = self
                    .tree
                    .child_named(entry, "Identifier")
                    .map(|n| self.tree.identifier(n))
                    .unwrap_or_default();
                if !old.is_empty() && !new.is_empty() {
                    rename.push((old, new));
                }
            }
        }
        Ok(SelectItem::Wildcard {
            table,
            exclude,
            replace,
            rename,
        })
    }

    fn parse_from_clause(&mut self, id: usize) -> Result<Option<TableRef>, ParseError> {
        let mut tables = Vec::new();
        for table_ref in self.tree.children_named(id, "TableRef") {
            tables.push(self.parse_table_ref(table_ref)?);
        }
        if tables.is_empty() {
            return Ok(None);
        }
        let mut iter = tables.into_iter();
        let mut current = iter.next().expect("non-empty");
        for right in iter {
            current = TableRef::Join {
                left: Box::new(current),
                right: Box::new(right),
                kind: JoinKind::Cross,
                on: None,
                using: Vec::new(),
            };
        }
        Ok(Some(current))
    }

    fn parse_table_ref(&mut self, id: usize) -> Result<TableRef, ParseError> {
        let mut current = {
            let inner = self
                .tree
                .child_named(id, "InnerTableRef")
                .ok_or_else(|| ParseError::unsupported(Span::START, "TableRef without InnerTableRef"))?;
            self.parse_inner_table_ref(inner)?
        };
        for child in self.tree.children(id) {
            if self.tree.name(child) == Some("InnerTableRef") {
                continue;
            }
            let join_or_pivot = if self.tree.name(child) == Some("JoinOrPivot") {
                self.tree
                    .children(child)
                    .into_iter()
                    .next()
                    .unwrap_or(child)
            } else {
                child
            };
            match self.tree.name(join_or_pivot) {
                Some("JoinClause") => {
                    let join = self.parse_join_clause(join_or_pivot)?;
                    current = TableRef::Join {
                        left: Box::new(current),
                        right: Box::new(join.0),
                        kind: join.1,
                        on: join.2,
                        using: join.3,
                    };
                }
                Some("TablePivotClause") => {
                    current = self.parse_table_pivot(join_or_pivot, current)?;
                }
                Some("TableUnpivotClause") => {
                    current = self.parse_table_unpivot(join_or_pivot, current)?;
                }
                _ => {}
            }
        }
        Ok(current)
    }

    fn parse_inner_table_ref(&mut self, id: usize) -> Result<TableRef, ParseError> {
        let child = self
            .tree
            .children(id)
            .into_iter()
            .next()
            .ok_or_else(|| ParseError::unsupported(Span::START, "empty InnerTableRef"))?;
        match self.tree.name(child) {
            Some("BaseTableRef") => {
                let name = self
                    .tree
                    .child_named(child, "BaseTableName")
                    .map(|n| self.tree.scalar_name(n))
                    .ok_or_else(|| ParseError::unsupported(Span::START, "table name missing"))?;
                let (alias, _) = self
                    .tree
                    .child_named(child, "TableAlias")
                    .map(|a| self.tree.alias_info(a))
                    .unwrap_or((None, Vec::new()));
                Ok(TableRef::Table { name, alias })
            }
            Some("TableSubquery") => {
                let sub = self
                    .tree
                    .child_named(child, "SubqueryReference")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "subquery reference missing"))?;
                let internal = self
                    .tree
                    .child_named(sub, "SelectStatementInternal")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "subquery SELECT missing"))?;
                let query = self.parse_select_internal(internal)?;
                let (alias, column_aliases) = self
                    .tree
                    .child_named(child, "TableAlias")
                    .map(|a| self.tree.alias_info(a))
                    .unwrap_or((None, Vec::new()));
                let lateral = self.tree.text(child).to_ascii_uppercase().contains("LATERAL");
                Ok(TableRef::Subquery {
                    query: Box::new(query),
                    alias,
                    column_aliases,
                    lateral,
                })
            }
            Some("ParensTableRef") => {
                let joined = self
                    .tree
                    .child_named(child, "JoinedTableRef")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "parenthesized table ref missing"))?;
                self.parse_joined_table_ref(joined)
            }
            Some("ValuesRef") => {
                let values = self
                    .tree
                    .child_named(child, "ValuesClause")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "VALUES ref without VALUES"))?;
                let rows = self.parse_values_rows(values)?;
                let (alias, column_aliases) = self
                    .tree
                    .child_named(child, "TableAlias")
                    .map(|a| self.tree.alias_info(a))
                    .unwrap_or((None, Vec::new()));
                Ok(TableRef::Values {
                    rows,
                    alias,
                    column_aliases,
                })
            }
            Some("TableFunction") => {
                let qual = self
                    .tree
                    .descendant(child, "QualifiedTableFunction")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "table function name missing"))?;
                let name = self.tree.scalar_name(qual);
                let mut args = Vec::new();
                if let Some(arguments) = self.tree.child_named(child, "TableFunctionArguments") {
                    for arg in self.tree.descendants_list(arguments, "FunctionArgument") {
                        if let Some(expr) = self.find_expression(arg) {
                            args.push(self.parse_expr(expr)?);
                        }
                    }
                }
                let (alias, column_aliases) = self
                    .tree
                    .child_named(child, "TableAlias")
                    .map(|a| self.tree.alias_info(a))
                    .unwrap_or((None, Vec::new()));
                Ok(TableRef::TableFunction {
                    name,
                    args,
                    alias,
                    column_aliases,
                })
            }
            other => self.unsupported(format!("DuckDB FROM item {other:?}")),
        }
    }

    fn parse_joined_table_ref(&mut self, id: usize) -> Result<TableRef, ParseError> {
        if let Some(chain) = self.tree.child_named(id, "JoinedTableRefChain") {
            let mut parts = self.tree.children(chain);
            if parts.is_empty() {
                return self.unsupported("empty joined table chain");
            }
            let first = parts.remove(0);
            let mut current = self.parse_inner_table_ref(first)?;
            for child in parts {
                let join_clause = if self.tree.name(child) == Some("JoinOrPivot") {
                    self.tree.children(child).into_iter().next().unwrap_or(child)
                } else {
                    child
                };
                match self.tree.name(join_clause) {
                    Some("JoinClause") => {
                        let (right, kind, on, using) = self.parse_join_clause(join_clause)?;
                        current = TableRef::Join {
                            left: Box::new(current),
                            right: Box::new(right),
                            kind,
                            on,
                            using,
                        };
                    }
                    _ => {}
                }
            }
            Ok(current)
        } else if let Some(parens) = self.tree.child_named(id, "ParensTableRef") {
            self.parse_inner_table_ref(parens)
        } else {
            self.unsupported("unsupported joined table ref")
        }
    }

    fn parse_join_clause(
        &mut self,
        id: usize,
    ) -> Result<(TableRef, JoinKind, Option<super::Expr>, Vec<String>), ParseError> {
        let child = self
            .tree
            .children(id)
            .into_iter()
            .next()
            .ok_or_else(|| ParseError::unsupported(Span::START, "empty join clause"))?;
        let kind_name = self.tree.name(child).unwrap_or("");
        let clause = match kind_name {
            "JoinClause" => child,
            "RegularJoinClause" | "JoinWithoutOnClause" | "JoinByClause" | "NearestJoinClause" => child,
            _ => child,
        };
        let clause_name = self.tree.name(clause).unwrap_or("");
        let (right_id, kind, qualifier) = match clause_name {
            "RegularJoinClause" => {
                let right = self
                    .tree
                    .child_named(clause, "TableRef")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "join without right table"))?;
                let kind_text = self
                    .tree
                    .child_named(clause, "JoinType")
                    .map(|n| self.tree.text(n).to_ascii_uppercase())
                    .unwrap_or_default();
                let clause_text = self.tree.text(clause).to_ascii_uppercase();
                let join_kind = if clause_text.contains("NATURAL") {
                    // Preserve NATURAL as an explicit join kind; do not
                    // silently degrade it to INNER.
                    JoinKind::Natural
                } else if kind_text.contains("ASOF")
                    || self.tree.child_named(clause, "Asof").is_some()
                    || clause_text.contains("ASOF")
                {
                    JoinKind::Asof
                } else if kind_text.contains("SEMI") {
                    JoinKind::Semi
                } else if kind_text.contains("ANTI") {
                    JoinKind::Anti
                } else if kind_text.contains("LEFT") {
                    JoinKind::Left
                } else if kind_text.contains("RIGHT") {
                    JoinKind::Right
                } else if kind_text.contains("FULL") {
                    JoinKind::Full
                } else {
                    JoinKind::Inner
                };
                (right, join_kind, self.tree.child_named(clause, "JoinQualifier"))
            }
            "JoinWithoutOnClause" => {
                let right = self
                    .tree
                    .child_named(clause, "InnerTableRef")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "join without right table"))?;
                let right = self.parse_inner_table_ref(right)?;
                let prefix = self
                    .tree
                    .child_named(clause, "JoinPrefix")
                    .map(|n| self.tree.text(n).to_ascii_uppercase())
                    .unwrap_or_default();
                let kind = if prefix.contains("POSITIONAL") {
                    JoinKind::Positional
                } else if prefix.contains("NATURAL") {
                    JoinKind::Natural
                } else {
                    JoinKind::Cross
                };
                return Ok((right, kind, None, Vec::new()));
            }
            "JoinClause" => {
                let inner = self
                    .tree
                    .children(clause)
                    .into_iter()
                    .next()
                    .ok_or_else(|| ParseError::unsupported(Span::START, "empty JoinClause"))?;
                return self.parse_join_clause(inner);
            }
            other => return self.unsupported(format!("DuckDB join clause {other}")),
        };
        let right = self.parse_table_ref(right_id)?;
        let mut on = None;
        let mut using = Vec::new();
        if let Some(qualifier) = qualifier {
            if let Some(on_clause) = self.tree.child_named(qualifier, "OnClause") {
                if let Some(expr) = self.tree.child_named(on_clause, "Expression") {
                    on = Some(self.parse_expr(expr)?);
                }
            }
            if let Some(using_clause) = self.tree.child_named(qualifier, "UsingClause") {
                for name in self.tree.children_named(using_clause, "UsingColumnName") {
                    using.push(self.tree.identifier(name));
                }
            }
        }
        Ok((right, kind, on, using))
    }

    fn parse_table_pivot(&mut self, id: usize, source: TableRef) -> Result<TableRef, ParseError> {
        let body = self
            .tree
            .child_named(id, "TablePivotClauseBody")
            .ok_or_else(|| ParseError::unsupported(Span::START, "PIVOT body missing"))?;
        let aggregates = match self.tree.child_named(body, "TargetList") {
            Some(targets) => self.parse_target_list(targets)?,
            None => Vec::new(),
        };
        let mut for_columns = Vec::new();
        let mut in_values = Vec::new();
        for value_list in self.tree.children_named(body, "PivotValueList") {
            let header = self
                .tree
                .child_named(value_list, "PivotHeader")
                .or_else(|| self.tree.child_named(value_list, "BaseExpression"))
                .ok_or_else(|| ParseError::unsupported(Span::START, "PIVOT FOR header missing"))?;
            let header_expr = self.parse_expr(header)?;
            for_columns.push(header_expr);
            let target = self
                .tree
                .child_named(value_list, "PivotValueTarget")
                .ok_or_else(|| ParseError::unsupported(Span::START, "PIVOT IN target missing"))?;
            if let Some(enum_target) = self.tree.child_named(target, "PivotEnumTarget") {
                let name = self.tree.identifier(enum_target);
                let expr = self.builder.column(&[name]).clone();
                in_values.push(vec![expr]);
            } else if let Some(list_target) = self.tree.child_named(target, "PivotListTarget") {
                if let Some(targets) = self.tree.descendant(list_target, "TargetList") {
                    let mut row = Vec::new();
                    for item in self.parse_target_list(targets)? {
                        if let SelectItem::Expr { expr, .. } = item {
                            row.push(expr);
                        }
                    }
                    in_values.push(row);
                }
            }
        }
        let mut group_by = Vec::new();
        if let Some(group) = self.tree.child_named(body, "PivotGroupByList") {
            let group_text = self.tree.text(group);
            if let Some(pos) = group_text.to_ascii_uppercase().find("BY") {
                let rest = group_text[pos + 2..].trim().trim_matches(|c| c == '(' || c == ')');
                for part in rest.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    let name = unquote_identifier(part.rsplit('.').next().unwrap_or(part));
                    group_by.push(self.builder.column(&[name]));
                }
            }
        }
        let (alias, _) = self
            .tree
            .child_named(id, "TableAlias")
            .map(|a| self.tree.alias_info(a))
            .unwrap_or((None, Vec::new()));
        Ok(TableRef::Pivot {
            source: Box::new(source),
            clause: PivotClause {
                aggregates,
                for_columns,
                in_values,
                group_by,
            },
            alias,
        })
    }

    fn parse_table_unpivot(&mut self, id: usize, source: TableRef) -> Result<TableRef, ParseError> {
        let text = self.tree.text(id);
        let upper = text.to_ascii_uppercase();
        let include_nulls = if upper.contains("EXCLUDE NULLS") {
            Some(false)
        } else if upper.contains("INCLUDE NULLS") {
            Some(true)
        } else {
            None
        };
        let body = self
            .tree
            .child_named(id, "TableUnpivotClauseBody")
            .ok_or_else(|| ParseError::unsupported(Span::START, "UNPIVOT body missing"))?;
        let mut value_columns = Vec::new();
        let mut name_columns = Vec::new();
        let mut for_columns = Vec::new();
        if let Some(header) = self.tree.child_named(body, "UnpivotHeader") {
            if let Some(expr) = self.find_expression(header) {
                for_columns.push(self.parse_expr(expr)?);
            }
            // simple token extraction for `INTO NAME k VALUE v`
            let header_text = self.tree.text(header).to_ascii_uppercase();
            let _ = header_text;
        }
        for value_list in self.tree.children_named(body, "UnpivotValueList") {
            if let Some(header) = self.tree.child_named(value_list, "UnpivotHeader") {
                if let Some(expr) = self.find_expression(header) {
                    for_columns.push(self.parse_expr(expr)?);
                }
            }
            if let Some(targets) = self
                .tree
                .child_named(value_list, "UnpivotTargetList")
                .or_else(|| self.tree.child_named(value_list, "PivotTargetList"))
            {
                for target in self.tree.children_named(targets, "TargetList") {
                    for item in self.parse_target_list(target)? {
                        if let SelectItem::Expr { expr, .. } = item {
                            for_columns.push(expr);
                        }
                    }
                }
            }
        }
        // Extract `INTO NAME x VALUE y` names from tokens when present.
        let tokens = self.tree.tokens(id);
        for index in 0..tokens.len() {
            if tokens[index].eq_ignore_ascii_case("NAME") && index + 1 < tokens.len() {
                name_columns.push(unquote_identifier(tokens[index + 1]));
            }
            if tokens[index].eq_ignore_ascii_case("VALUE") && index + 1 < tokens.len() {
                value_columns.push(unquote_identifier(tokens[index + 1]));
            }
        }
        let (alias, _) = self
            .tree
            .child_named(id, "TableAlias")
            .map(|a| self.tree.alias_info(a))
            .unwrap_or((None, Vec::new()));
        Ok(TableRef::Unpivot {
            source: Box::new(source),
            clause: UnpivotClause {
                include_nulls,
                value_columns,
                name_columns,
                for_columns,
            },
            alias,
        })
    }

    fn parse_pivot_statement(&mut self, id: usize) -> Result<Query, ParseError> {
        let table_ref = self
            .tree
            .child_named(id, "TableRef")
            .ok_or_else(|| ParseError::unsupported(Span::START, "PIVOT statement without table"))?;
        let source = self.parse_table_ref(table_ref)?;
        let mut clause = PivotClause {
            aggregates: Vec::new(),
            for_columns: Vec::new(),
            in_values: Vec::new(),
            group_by: Vec::new(),
        };
        if let Some(using) = self.tree.child_named(id, "PivotUsing") {
            if let Some(targets) = self.tree.child_named(using, "TargetList") {
                clause.aggregates = self.parse_target_list(targets)?;
            }
        }
        if let Some(on) = self.tree.child_named(id, "PivotOn") {
            if let Some(list) = self.tree.child_named(on, "PivotColumnList") {
                for entry in self.tree.children_named(list, "PivotColumnEntry") {
                    if let Some(value_list) = self.tree.child_named(entry, "PivotValueList") {
                        if let Some(header) = self.tree.child_named(value_list, "PivotHeader") {
                            clause.for_columns.push(self.parse_expr(header)?);
                        }
                    }
                }
            }
        }
        let mut query = self.empty_query();
        query.items.push(SelectItem::Wildcard {
            table: None,
            exclude: Vec::new(),
            replace: Vec::new(),
            rename: Vec::new(),
        });
        query.from = Some(TableRef::Pivot {
            source: Box::new(source),
            clause,
            alias: None,
        });
        Ok(query)
    }

    fn parse_unpivot_statement(&mut self, id: usize) -> Result<Query, ParseError> {
        let table_ref = self
            .tree
            .child_named(id, "TableRef")
            .ok_or_else(|| ParseError::unsupported(Span::START, "UNPIVOT statement without table"))?;
        let source = self.parse_table_ref(table_ref)?;
        let mut query = self.empty_query();
        query.items.push(SelectItem::Wildcard {
            table: None,
            exclude: Vec::new(),
            replace: Vec::new(),
            rename: Vec::new(),
        });
        query.from = Some(TableRef::Unpivot {
            source: Box::new(source),
            clause: UnpivotClause {
                include_nulls: None,
                value_columns: Vec::new(),
                name_columns: Vec::new(),
                for_columns: Vec::new(),
            },
            alias: None,
        });
        Ok(query)
    }

    fn parse_values_rows(&mut self, id: usize) -> Result<Vec<Vec<super::Expr>>, ParseError> {
        let mut rows = Vec::new();
        for row in self.tree.children_named(id, "ValuesExpressions") {
            let mut values = Vec::new();
            for expr in self.tree.children_named(row, "Expression") {
                values.push(self.parse_expr(expr)?);
            }
            rows.push(values);
        }
        Ok(rows)
    }

    fn parse_values_query(&mut self, id: usize) -> Result<Query, ParseError> {
        let mut query = self.empty_query();
        query.values = Some(self.parse_values_rows(id)?);
        Ok(query)
    }

    fn parse_order_by(&mut self, id: usize) -> Result<(Vec<OrderItem>, bool), ParseError> {
        let Some(expressions) = self.tree.child_named(id, "OrderByExpressions") else {
            return Ok((Vec::new(), false));
        };
        if self.tree.child_named(expressions, "OrderByAll").is_some() {
            return Ok((Vec::new(), true));
        }
        let mut out = Vec::new();
        if let Some(list) = self.tree.child_named(expressions, "OrderByExpressionList") {
            for item in self.tree.children_named(list, "OrderByExpression") {
                let expr_node = self
                    .find_expression(item)
                    .ok_or_else(|| ParseError::unsupported(Span::START, "ORDER BY item without expression"))?;
                let text = self.tree.text(item).to_ascii_uppercase();
                let desc = text.contains("DESC");
                let nulls_first = if text.contains("NULLS FIRST") {
                    Some(true)
                } else if text.contains("NULLS LAST") {
                    Some(false)
                } else {
                    None
                };
                out.push(OrderItem {
                    expr: self.parse_expr(expr_node)?,
                    desc,
                    nulls_first,
                });
            }
        }
        Ok((out, false))
    }

    fn parse_expr_list(&mut self, id: usize) -> Result<Vec<super::Expr>, ParseError> {
        let mut exprs = Vec::new();
        for expr in self.tree.children_named(id, "Expression") {
            exprs.push(self.parse_expr(expr)?);
        }
        Ok(exprs)
    }

    fn parse_window_definition(&mut self, id: usize) -> Result<WindowDef, ParseError> {
        let name = self
            .tree
            .child_named(id, "Identifier")
            .map(|n| self.tree.identifier(n))
            .unwrap_or_default();
        let frame_def = self
            .tree
            .child_named(id, "WindowFrameDefinition")
            .or_else(|| self.tree.child_named(id, "WindowFrame"))
            .unwrap_or(id);
        let mut window = self.parse_window_frame_definition(frame_def)?;
        window.name = name;
        Ok(window)
    }

    fn parse_window_frame_definition(&mut self, id: usize) -> Result<WindowDef, ParseError> {
        if let Some(contents_parens) = self.tree.child_named(id, "WindowFrameContentsParens") {
            if let Some(contents) = self.tree.child_named(contents_parens, "WindowFrameContents") {
                return self.parse_window_contents(contents, None);
            }
        }
        if let Some(name_parens) = self.tree.child_named(id, "WindowFrameNameContentsParens") {
            if let Some(contents) = self.tree.child_named(name_parens, "WindowFrameNameContents") {
                let base = self
                    .tree
                    .child_named(contents, "BaseWindowName")
                    .map(|n| self.tree.identifier(n));
                let frame = self
                    .tree
                    .child_named(contents, "WindowFrameContents")
                    .ok_or_else(|| ParseError::unsupported(Span::START, "window frame contents missing"))?;
                return self.parse_window_contents(frame, base);
            }
        }
        self.unsupported("unsupported window frame definition")
    }

    fn parse_window_contents(
        &mut self,
        id: usize,
        ref_name: Option<String>,
    ) -> Result<WindowDef, ParseError> {
        let mut partition_by = Vec::new();
        if let Some(partition) = self.tree.child_named(id, "WindowPartition") {
            partition_by = self.parse_expr_list(partition)?;
        }
        let mut order_by = Vec::new();
        if let Some(order) = self.tree.child_named(id, "OrderByClause") {
            let (items, _) = self.parse_order_by(order)?;
            order_by = items;
        }
        let frame = match self.tree.child_named(id, "FrameClause") {
            Some(frame) => Some(self.parse_frame_clause(frame)?),
            None => None,
        };
        Ok(WindowDef {
            name: String::new(),
            ref_name,
            partition_by,
            order_by,
            frame,
        })
    }

    fn parse_frame_clause(&mut self, id: usize) -> Result<WindowFrame, ParseError> {
        let mode = self
            .tree
            .child_named(id, "Framing")
            .map(|n| self.tree.text(n).to_ascii_uppercase())
            .map(|text| {
                if text.contains("GROUPS") {
                    WindowFrameMode::Groups
                } else if text.contains("RANGE") {
                    WindowFrameMode::Range
                } else {
                    WindowFrameMode::Rows
                }
            })
            .unwrap_or(WindowFrameMode::Rows);
        let extent = self
            .tree
            .child_named(id, "FrameExtent")
            .ok_or_else(|| ParseError::unsupported(Span::START, "frame extent missing"))?;
        let (start, end) = if let Some(between) = self.tree.child_named(extent, "BetweenFrameExtent") {
            let bounds = self.tree.children_named(between, "FrameBound");
            let start = bounds
                .first()
                .ok_or_else(|| ParseError::unsupported(Span::START, "BETWEEN frame needs bounds"))?;
            let end = bounds.get(1).copied();
            (
                self.parse_frame_bound(*start)?,
                match end {
                    Some(end) => Some(self.parse_frame_bound(end)?),
                    None => None,
                },
            )
        } else {
            let single = self
                .tree
                .child_named(extent, "SingleFrameExtent")
                .and_then(|n| self.tree.child_named(n, "FrameBound"))
                .ok_or_else(|| ParseError::unsupported(Span::START, "frame bound missing"))?;
            (self.parse_frame_bound(single)?, None)
        };
        let exclude = self
            .tree
            .child_named(id, "WindowExcludeClause")
            .map(|n| {
                let text = self.tree.text(n).to_ascii_uppercase();
                if text.contains("CURRENT ROW") {
                    WindowFrameExclude::CurrentRow
                } else if text.contains("TIES") {
                    WindowFrameExclude::Ties
                } else if text.contains("GROUP") {
                    WindowFrameExclude::Group
                } else {
                    WindowFrameExclude::NoOthers
                }
            });
        Ok(WindowFrame {
            mode,
            start,
            end,
            exclude,
        })
    }

    fn parse_frame_bound(&mut self, id: usize) -> Result<FrameBound, ParseError> {
        let child = self
            .tree
            .children(id)
            .into_iter()
            .next()
            .unwrap_or(id);
        match self.tree.name(child) {
            Some("FrameCurrentRow") => Ok(FrameBound::CurrentRow),
            Some("FrameUnbounded") => {
                let text = self.tree.text(child).to_ascii_uppercase();
                if text.contains("FOLLOWING") {
                    Ok(FrameBound::UnboundedFollowing)
                } else {
                    Ok(FrameBound::UnboundedPreceding)
                }
            }
            Some("FrameExpression") => {
                let expr = self
                    .find_expression(child)
                    .map(|e| self.parse_expr(e))
                    .transpose()?
                    .map(Box::new);
                let text = self.tree.text(child).to_ascii_uppercase();
                if text.contains("FOLLOWING") {
                    Ok(FrameBound::Following(expr))
                } else {
                    Ok(FrameBound::Preceding(expr))
                }
            }
            _ => {
                let text = self.tree.text(id).to_ascii_uppercase();
                if text.contains("UNBOUNDED")
                    && text.contains("FOLLOWING")
                {
                    Ok(FrameBound::UnboundedFollowing)
                } else if text.contains("UNBOUNDED") {
                    Ok(FrameBound::UnboundedPreceding)
                } else if text.contains("CURRENT ROW") {
                    Ok(FrameBound::CurrentRow)
                } else {
                    self.unsupported(format!("frame bound `{}`", self.tree.text(id)))
                }
            }
        }
    }

    fn parse_expr(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let name = self.tree.name(id).unwrap_or("");
        match name {
            "Expression" => {
                // Unwrap a single expression child where possible; fall through
                // to the generic text/IR bridge for chained expressions.
                let children = self.tree.children(id);
                if children.len() == 1 {
                    return self.parse_expr(children[0]);
                }
            }
            "SubqueryExpression" => return self.parse_subquery_expression(id),
            "CastExpression" => return self.parse_cast_expression(id),
            "FunctionExpression" => return self.parse_function_expression(id),
            "IntervalLiteral" => return self.parse_interval_literal(id),
            "ListExpression" => return self.parse_list_expression(id),
            "StructExpression" => return self.parse_struct_expression(id),
            "MapExpression" => return self.parse_map_expression(id),
            "Parameter" | "NumberedParameter" | "AnonymousParameter" => {
                return self.parse_parameter(id);
            }
            "StarExpression" => {
                return self.unsupported("`*` is only valid as a wildcard projection");
            }
            "NullLiteral" => return Ok(self.builder.literal("null", "")),
            "TrueLiteral" => return Ok(self.builder.bool_literal(true)),
            "FalseLiteral" => return Ok(self.builder.bool_literal(false)),
            "StringLiteral" => {
                let text = self.tree.text(id);
                let value = text
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .unwrap_or(&text)
                    .replace("''", "'");
                return Ok(self.builder.literal("text", value));
            }
            "NumberLiteral" => {
                let text = self.tree.text(id);
                if text.contains('.') || text.contains('e') || text.contains('E') {
                    return Ok(self.builder.literal("float", text));
                }
                return Ok(self.builder.literal("int", text));
            }
            _ => {}
        }
        // Standard expression fallback through the SQLite expression parser
        // (works for arithmetic/comparison/CASE/column refs/window functions).
        let text = self.tree.text(id);
        if let Ok(expr) = self.builder.parse_std_expr_text(&text) {
            return Ok(expr);
        }
        if let Some(cast) = self.tree.descendant(id, "CastExpression") {
            return self.parse_cast_expression(cast);
        }
        if let Some(func) = self.tree.descendant(id, "FunctionExpression") {
            return self.parse_function_expression(func);
        }
        if let Some(sub) = self.tree.descendant(id, "SubqueryExpression") {
            return self.parse_subquery_expression(sub);
        }
        if let Some(interval) = self.tree.descendant(id, "IntervalLiteral") {
            return self.parse_interval_literal(interval);
        }
        if let Some(list) = self.tree.descendant(id, "ListExpression") {
            return self.parse_list_expression(list);
        }
        if let Some(strukt) = self.tree.descendant(id, "StructExpression") {
            return self.parse_struct_expression(strukt);
        }
        if let Some(map) = self.tree.descendant(id, "MapExpression") {
            return self.parse_map_expression(map);
        }
        // Column reference fallback.
        if self.tree.descendant(id, "ColumnReference").is_some() {
            let text = self.tree.text(id);
            let parts: Vec<String> = text
                .split('.')
                .map(|p| unquote_identifier(p.trim()))
                .filter(|p| !p.is_empty())
                .collect();
            if !parts.is_empty() {
                return Ok(self.builder.column(&parts[..]));
            }
        }
        self.unsupported(format!(
            "DuckDB expression `{}` ({name})",
            self.tree.text(id)
        ))
    }

    fn parse_parameter(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let text = self.tree.text(id);
        let trimmed = text.trim();
        if let Some(rest) = trimmed.strip_prefix('$') {
            let index: usize = rest
                .parse()
                .map_err(|_| ParseError::unsupported(Span::START, format!("parameter {trimmed}")))?;
            if index == 0 {
                return self.unsupported("parameter index must be positive");
            }
            self.params = self.params.max(index);
            Ok(self.builder.literal("param", (index - 1).to_string()))
        } else if trimmed == "?" || trimmed.is_empty() {
            let index = self.params;
            self.params += 1;
            Ok(self.builder.literal("param", index.to_string()))
        } else {
            self.unsupported(format!("named parameter `{trimmed}`"))
        }
    }

    fn parse_subquery_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let negated = self.tree.descendant(id, "SubqueryNot").is_some();
        let exists = self.tree.descendant(id, "SubqueryExists").is_some();
        let reference = self
            .tree
            .descendant(id, "SubqueryReference")
            .ok_or_else(|| ParseError::unsupported(Span::START, "subquery expression without body"))?;
        let internal = self
            .tree
            .child_named(reference, "SelectStatementInternal")
            .ok_or_else(|| ParseError::unsupported(Span::START, "subquery SELECT missing"))?;
        let query = self.parse_select_internal(internal)?;
        let kind = if exists {
            super::raw::SubqueryKind::Exists
        } else {
            super::raw::SubqueryKind::Scalar
        };
        Ok(self
            .builder
            .subquery_public(kind, query, None, None, negated))
    }

    fn parse_cast_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let text = self.tree.text(id).to_ascii_uppercase();
        let try_cast = text.starts_with("TRY_CAST");
        let args = self
            .tree
            .child_named(id, "CastArguments")
            .ok_or_else(|| ParseError::unsupported(Span::START, "CAST arguments missing"))?;
        let children = self.tree.children(args);
        if children.is_empty() {
            return self.unsupported("CAST without operand");
        }
        let expr_id = children[0];
        let inner = self.parse_expr(expr_id)?;
        let type_text = if children.len() > 1 {
            self.tree.text(children[1])
        } else {
            let raw = self.tree.text(args);
            raw.split_once(" AS ").map(|(_, t)| t.trim().to_string()).unwrap_or_else(|| "TEXT".to_string())
        };
        Ok(self.builder.cast(inner, &type_text, try_cast))
    }

    fn parse_interval_literal(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let tokens = self.tree.tokens(id);
        let mut parts = Vec::new();
        let mut index = 0usize;
        while index < tokens.len() {
            if tokens[index].eq_ignore_ascii_case("INTERVAL") {
                index += 1;
                continue;
            }
            parts.push(tokens[index]);
            index += 1;
        }
        let value = parts.first().copied().unwrap_or("1").trim_matches('\'');
        let unit = parts.get(1).copied().unwrap_or("DAY");
        let value_lit = if value.parse::<i64>().is_ok() {
            self.builder.literal("int", value)
        } else {
            self.builder.literal("text", value)
        };
        let unit_lit = self.builder.literal("text", unit);
        let mut attrs = BTreeMap::new();
        IrBuilder::str_attr(&mut attrs, "name_len", "1");
        // Use the standard function channel with a structured interval name.
        Ok(self.builder.window_function(
            "__interval",
            vec![value_lit, unit_lit],
            false,
            false,
            None,
            Vec::new(),
            false,
            WindowDef::default(),
        ))
        .map(|v| {
            let _ = &attrs;
            v
        })
    }

    fn parse_list_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let bounded = self
            .tree
            .descendant(id, "BoundedListExpression")
            .ok_or_else(|| ParseError::unsupported(Span::START, "DuckDB list expression"))?;
        let exprs = self.parse_expr_list(bounded)?;
        Ok(self.builder.array_literal(exprs))
    }

    fn parse_struct_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let fields = self.tree.children_named(id, "StructField");
        let mut values = Vec::new();
        for field in fields {
            if let Some(expr) = self.find_expression(field) {
                values.push(self.parse_expr(expr)?);
            }
        }
        Ok(self.builder.function("__struct", values, false, false))
    }

    fn parse_map_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let fields = self.tree.descendants_list(id, "MapStructField");
        let mut values = Vec::new();
        for field in fields {
            for expr in self.tree.children_named(field, "Expression") {
                values.push(self.parse_expr(expr)?);
            }
        }
        Ok(self.builder.function("__map", values, false, false))
    }

    fn parse_function_expression(&mut self, id: usize) -> Result<super::Expr, ParseError> {
        let name = self
            .tree
            .child_named(id, "FunctionIdentifier")
            .or_else(|| self.tree.descendant(id, "FunctionIdentifier"))
            .map(|n| self.tree.scalar_name(n))
            .ok_or_else(|| ParseError::unsupported(Span::START, "function without name"))?;
        let mut distinct = false;
        let mut star = false;
        let mut args = Vec::new();
        let mut within_group = Vec::new();
        let mut ignore_nulls = false;
        let mut filter = None;
        let mut window: Option<WindowDef> = None;

        if let Some(arguments) = self.tree.child_named(id, "FunctionExpressionArguments") {
            if self.tree.descendant(arguments, "DistinctKeyword").is_some() {
                distinct = true;
            }
            if self.tree.descendant(arguments, "IgnoreNulls").is_some() {
                ignore_nulls = true;
            }
            if let Some(order) = self.tree.child_named(arguments, "OrderByClause") {
                let (items, _) = self.parse_order_by(order)?;
                within_group = items;
            }
            for arg in self.tree.descendants_list(arguments, "FunctionArgument") {
                if let Some(star_node) = self.tree.descendant(arg, "StarExpression") {
                    let _ = star_node;
                    star = true;
                    continue;
                }
                if let Some(expr) = self.find_expression(arg) {
                    args.push(self.parse_expr(expr)?);
                }
            }
        }
        if let Some(filter_node) = self.tree.child_named(id, "FilterClause") {
            if let Some(expr) = self.tree.descendant(filter_node, "Expression") {
                filter = Some(self.parse_expr(expr)?);
            }
        }
        if let Some(within) = self.tree.child_named(id, "WithinGroupClause") {
            if let Some(order) = self.tree.child_named(within, "OrderByClause") {
                let (items, _) = self.parse_order_by(order)?;
                within_group = items;
            }
        }
        if let Some(over) = self.tree.child_named(id, "OverClause") {
            window = Some(self.parse_over_clause(over)?);
        }
        if let Some(window) = window {
            Ok(self.builder.window_function(
                &name,
                args,
                distinct,
                star,
                filter,
                within_group,
                ignore_nulls,
                window,
            ))
        } else if filter.is_some() || !within_group.is_empty() || ignore_nulls {
            Ok(self.builder.window_function(
                &name,
                args,
                distinct,
                star,
                filter,
                within_group,
                ignore_nulls,
                WindowDef::default(),
            ))
        } else {
            Ok(self.builder.function(&name, args, distinct, star))
        }
    }

    fn parse_over_clause(&mut self, id: usize) -> Result<WindowDef, ParseError> {
        let frame = self
            .tree
            .child_named(id, "WindowFrame")
            .ok_or_else(|| ParseError::unsupported(Span::START, "OVER without window frame"))?;
        if let Some(identifier_frame) = self.tree.child_named(frame, "IdentifierWindowFrame") {
            let name = self
                .tree
                .child_named(identifier_frame, "Identifier")
                .map(|n| self.tree.identifier(n))
                .unwrap_or_default();
            return Ok(WindowDef {
                ref_name: Some(name),
                ..WindowDef::default()
            });
        }
        if let Some(parens_identifier) = self.tree.child_named(frame, "ParensIdentifier") {
            let name = self
                .tree
                .descendant(parens_identifier, "Identifier")
                .map(|n| self.tree.identifier(n))
                .unwrap_or_default();
            return Ok(WindowDef {
                ref_name: Some(name),
                ..WindowDef::default()
            });
        }
        if let Some(definition) = self.tree.child_named(frame, "WindowFrameDefinition") {
            return self.parse_window_frame_definition(definition);
        }
        // Flat fallback for simple WindowFrame wrappers.
        if let Some(contents) = self.tree.descendant(frame, "WindowFrameContents") {
            let ref_name = self
                .tree
                .descendant(frame, "BaseWindowName")
                .map(|n| self.tree.identifier(n));
            return self.parse_window_contents(contents, ref_name);
        }
        self.unsupported("unsupported OVER clause")
    }

    fn apply_result_modifiers(&mut self, query: &mut Query, id: usize) -> Result<(), ParseError> {
        if let Some(order) = self.tree.child_named(id, "OrderByClause") {
            let (items, all) = self.parse_order_by(order)?;
            if all {
                query.order_by_all = true;
            } else {
                query.order_by.extend(items);
            }
        }
        if let Some(limit_offset) = self.tree.child_named(id, "LimitOffset") {
            let text = self.tree.text(limit_offset);
            let upper = text.to_ascii_uppercase();
            if upper.contains("FETCH") {
                if self.tree.descendant(limit_offset, "FetchClause").is_some() {
                    // Extract FETCH FIRST/NEXT n ROW(S) ONLY [WITH TIES].
                    let tokens = self.tree.tokens(limit_offset);
                    let mut iter = tokens.iter().peekable();
                    while let Some(tok) = iter.next() {
                        if tok.eq_ignore_ascii_case("FIRST")
                            || tok.eq_ignore_ascii_case("NEXT")
                        {
                            if let Some(value) = iter.next() {
                                if let Some(expr) = self.parse_limit_value(value)? {
                                    query.limit = Some(expr);
                                }
                            }
                            break;
                        }
                    }
                    query.fetch_with_ties = upper.contains("WITH TIES");
                }
                if let Some(offset) = self.tree.descendant(limit_offset, "OffsetClause") {
                    if let Some(expr) = self.parse_named_expression(offset)? {
                        query.offset = Some(expr);
                    }
                }
            } else {
                if let Some(limit) = self.tree.descendant(limit_offset, "LimitClause") {
                    query.limit_percent = upper.contains("PERCENT");
                    if let Some(expr) = self.parse_named_expression(limit)? {
                        query.limit = Some(expr);
                    }
                }
                if let Some(offset) = self.tree.descendant(limit_offset, "OffsetClause") {
                    if let Some(expr) = self.parse_named_expression(offset)? {
                        query.offset = Some(expr);
                    }
                }
            }
        }
        Ok(())
    }

    fn parse_named_expression(&mut self, id: usize) -> Result<Option<super::Expr>, ParseError> {
        if let Some(expr) = self.find_expression(id) {
            return Ok(Some(self.parse_expr(expr)?));
        }
        let tokens = self.tree.tokens(id);
        if tokens.len() >= 2 {
            let value = tokens[1];
            return self.parse_limit_value(value);
        }
        Ok(None)
    }

    fn parse_limit_value(&mut self, token: &str) -> Result<Option<super::Expr>, ParseError> {
        let cleaned = token.trim();
        if cleaned.eq_ignore_ascii_case("ALL") {
            return Ok(None);
        }
        let numeric = cleaned.trim_end_matches('%');
        if numeric.parse::<i64>().is_ok() {
            return Ok(Some(self.builder.literal("int", numeric.to_string())));
        }
        if cleaned.starts_with('$') || cleaned == "?" {
            return Ok(Some(self.parse_parameter_text(cleaned)?));
        }
        Ok(None)
    }

    fn parse_parameter_text(&mut self, text: &str) -> Result<super::Expr, ParseError> {
        let trimmed = text.trim();
        if let Some(rest) = trimmed.strip_prefix('$') {
            let index: usize = rest
                .parse()
                .map_err(|_| ParseError::unsupported(Span::START, format!("parameter {trimmed}")))?;
            if index == 0 {
                return self.unsupported("parameter index must be positive");
            }
            self.params = self.params.max(index);
            Ok(self.builder.literal("param", (index - 1).to_string()))
        } else if trimmed == "?" {
            let index = self.params;
            self.params += 1;
            Ok(self.builder.literal("param", index.to_string()))
        } else {
            self.unsupported(format!("named parameter `{trimmed}`"))
        }
    }
}
