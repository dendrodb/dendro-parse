//! MySQL 词法器（[`super::lexer`]）与 fork bison 直出解析器
//! （[`super::parser_gen`]）的接胶层。
//!
//! 协议与 PG（`src/dialect/pg/bison_glue.rs`）一致：
//! - token 外部码：词法器返回的 `parser_gen` 常量与语法同一编号空间，
//!   直接透传；单字符 token 用 ASCII；
//! - EOF：`next_token()` 返回 `None` → 回 `YYEOF_`(0)；
//! - 词法错误：词法器挂 `err` + [`LEX_ILLEGAL`] 占位 → 接胶取走错误存入
//!   诊断通道，向解析器回 `YYerror_`(256) 触发错误分支；
//! - 语义值：`%token <ident>` → `lval.ident`；`%token <item>` 数字载荷 →
//!   `lval.item`（[`Item::Int`]/[`Item::Float`]/[`Item::Decimal`]）；
//! - 位置：`YyLoc{first,last}` = token 字节半开区间（`%locations`）。
//!
//! 诊断消息约定：动作里的显式拒绝写作 `yyerror(&loc, "unsupported: <产生式>")`，
//! 接胶把该前缀转成 [`ParseError::Unsupported`]（带产生式名）；其余消息为
//! [`ParseError::Syntax`]。词法错误本身已带结构化 [`ParseError`]，原样透传。

use super::ast::{Item, ParseTree};
use super::lexer::{LexLit, LEX_ILLEGAL, MyLexer, MyToken};
use super::parser_gen::{yyparse, YyLexer, YYEOF_, YYerror_};
use crate::error::ParseError;
use crate::span::Span;
use std::sync::{Arc, Mutex};

/// 诊断条目：语法/拒绝消息（位置 + 文案）或结构化词法错误。
#[derive(Clone, Debug)]
pub enum Diag {
    /// `yyerror` 消息（`unsupported: ` 前缀在出参时转 Unsupported）。
    Message { start: usize, end: usize, text: String },
    /// 词法错误（已含 span 与类别）。
    Error(ParseError),
}

/// 诊断列表通道（yyparse 借用 self 期间由 yyerror 闭包写入）。
pub type MsgSink = Arc<Mutex<Vec<Diag>>>;

/// 驱动 [`MyLexer`] 过 `yyparse` 的接胶器。
pub struct BisonGlue<'a> {
    src: &'a str,
    lexer: MyLexer<'a>,
    diags: MsgSink,
    tree: ParseTree,
}

impl<'a> BisonGlue<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            lexer: MyLexer::new(src),
            diags: Arc::new(Mutex::new(Vec::new())),
            tree: ParseTree::default(),
        }
    }

    /// 解析整个输入。返回 yyparse 退出码：0=接受，1=语法错误，2=内存耗尽。
    pub fn parse(&mut self) -> i32 {
        let sink = self.diags.clone();
        let mut tree = std::mem::take(&mut self.tree);
        let rc = yyparse(
            self,
            &mut move |loc: &super::parser_gen::YyLoc, msg: &str| {
                sink.lock().unwrap().push(Diag::Message {
                    start: loc.first,
                    end: loc.last,
                    text: msg.to_string(),
                });
            },
            &mut tree,
        );
        self.tree = tree;
        rc
    }

    /// 诊断快照（文案，按发生顺序）。
    pub fn messages(&self) -> Vec<String> {
        self.diags
            .lock()
            .unwrap()
            .iter()
            .map(|d| match d {
                Diag::Message { text, .. } => text.clone(),
                Diag::Error(e) => format!("{e}"),
            })
            .collect()
    }

    /// 解析产物（仅 rc==0 时有意义）。
    pub fn tree(&self) -> &ParseTree {
        &self.tree
    }

    /// 取出解析产物。
    pub fn into_tree(self) -> ParseTree {
        self.tree
    }

    /// 把首条诊断转成带位置的 [`ParseError`]；无诊断时给 START 哨兵。
    pub fn into_error(self) -> ParseError {
        let first = self.diags.lock().unwrap().first().cloned();
        match first {
            Some(Diag::Error(e)) => e,
            Some(Diag::Message { start, end, text }) => {
                let span = Span::from_offsets(self.src, start, end);
                match text.strip_prefix("unsupported: ") {
                    Some(production) => ParseError::unsupported(span, production.to_string()),
                    None => ParseError::syntax(span, text),
                }
            }
            None => ParseError::syntax(Span::START, "syntax error"),
        }
    }
}

/// `SQL 文本 -> MySQL AST` 入口。语法/词法错误带源位置返回（不 panic、不吞掉）。
pub fn parse(src: &str) -> Result<ParseTree, ParseError> {
    parse_with_trivia(src).map(|(tree, _)| tree)
}

/// Parse MySQL SQL and also return the ordered source comments (raw lexemes
/// with byte spans), preserving the existing AST shape.
pub fn parse_with_trivia(
    src: &str,
) -> Result<(ParseTree, Vec<crate::trivia::Comment>), ParseError> {
    // ARCH PA5：入口预算（长度/嵌套上限），超限可识别拒绝。
    crate::limits::check(src)?;
    let mut g = BisonGlue::new(src);
    let rc = g.parse();
    if rc == 0 {
        let trivia = g.lexer.take_trivia();
        Ok((g.into_tree(), trivia))
    } else {
        Err(g.into_error())
    }
}

impl<'a> YyLexer for BisonGlue<'a> {
    fn lex(
        &mut self,
        lval: &mut super::parser_gen::yySymType,
        lloc: &mut super::parser_gen::YyLoc,
    ) -> i32 {
        let t: MyToken = match self.lexer.next_token() {
            Some(t) => t,
            None => return YYEOF_,
        };
        if t.sym == LEX_ILLEGAL {
            // 词法错误：取走 err 的结构化错误，向解析器回 YYerror_。
            if let Some(e) = self.lexer.take_error() {
                self.diags.lock().unwrap().push(Diag::Error(e));
            }
            return YYerror_;
        }
        if let Some(s) = &t.sval {
            // `%token <ident>`：identifier / stringLit。
            lval.ident.clone_from(s);
        }
        if let Some(lit) = &t.lit {
            // `%token <item>`：intLit / floatLit / decLit。
            lval.item = match lit {
                LexLit::Int(v) => Item::Int(*v),
                LexLit::BigInt(s) => Item::BigInt(s.clone()),
                LexLit::Float(s) => Item::Float(s.clone()),
                LexLit::Decimal(s) => Item::Decimal(s.clone()),
                LexLit::Hex(s) => Item::BinaryLiteral(s.clone()),
            };
        }
        lloc.first = t.start;
        lloc.last = t.end;
        t.sym
    }
}
