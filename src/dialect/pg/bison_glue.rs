//! PG 词法器（lexer.rs，scan.l 移植）与 fork bison 直出解析器
//! （parser_gen.rs，lalr1.rust 骨架）的接胶层。
//!
//! 协议对照：
//! - token 外部码：PgToken.sym 与 parser_gen 的 `pub const` 同一编号空间
//!   （都源自 gram.tab.c 的 yytokentype），直接透传；
//! - EOF：lex 返回 `YYEOF_`(0)，解析器以 <= 0 视作输入结束（yacc.c:1842）；
//! - 词法错误：PgLexer 挂 err + LEX_ILLEGAL(-3) 占位 —— 接胶取走 err 暂存
//!   到诊断列表，向解析器回 `YYerror_`(256)，触发 yacc.c:1848 直入恢复；
//! - 语义值：`%union` 的 Rust 镜像见 [`super::ast::CoreYySType`]；接胶把
//!   yylval 载荷搬到对应字段（ICONST/PARAM→`ival`，串/标识符→`str`，
//!   关键字→`keyword`）；
//! - 位置：YyLoc{first,last} = token 字节区间（last 为半开终点）。
//!
//! 解析产物经 `%parse-param { out: &mut ParseTree }` 输出（对应上游
//! `pg_yyget_extra(yyscanner)->parsetree`），由 [`parse`] 暴露。

use super::ast::ParseTree;
use super::lexer::{PgLexer, PgToken, LEX_ILLEGAL};
use super::parser_gen::{yyparse, YyLexer, YYEOF_, YYerror_};
use crate::error::ParseError;
use crate::span::Span;
use std::sync::{Arc, Mutex};

/// 诊断条目：字节区间 + 文案（区间用于错误 span）。
pub type Diag = (usize, usize, String);

/// 诊断列表通道（yyparse 借用 self 期间由 yyerror 闭包写入）。
pub type MsgSink = Arc<Mutex<Vec<Diag>>>;

/// 驱动 PgLexer 过 yyparse 的接胶器。
pub struct BisonGlue<'a> {
    src: &'a str,
    lexer: PgLexer<'a>,
    diags: MsgSink,
    tree: ParseTree,
}

impl<'a> BisonGlue<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            lexer: PgLexer::new(src),
            diags: Arc::new(Mutex::new(Vec::new())),
            tree: ParseTree::default(),
        }
    }

    /// 解析整个输入。返回 yyparse 退出码：0=接受，1=YYABORT/语法错误，
    /// 2=内存耗尽。
    pub fn parse(&mut self) -> i32 {
        let sink = self.diags.clone();
        // 产物通道暂存为局部量，避开 yyparse 对 self 的可变借用。
        let mut tree = std::mem::take(&mut self.tree);
        let rc = yyparse(
            self,
            &mut move |loc: &super::parser_gen::YyLoc, msg: &str| {
                sink.lock().unwrap().push((loc.first, loc.last, msg.to_string()));
            },
            &mut tree,
        );
        self.tree = tree;
        rc
    }

    /// 诊断快照（词法错误 + 语法错误文案，按发生顺序）。
    pub fn messages(&self) -> Vec<String> {
        self.diags.lock().unwrap().iter().map(|(_, _, m)| m.clone()).collect()
    }

    /// 首条诊断的字节区间（错误定位用）。
    pub fn first_diag(&self) -> Option<Diag> {
        self.diags.lock().unwrap().first().cloned()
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
        match self.first_diag() {
            Some((start, end, msg)) => {
                ParseError::syntax(Span::from_offsets(self.src, start, end), msg)
            }
            None => ParseError::syntax(Span::START, "syntax error"),
        }
    }
}

/// `SQL 文本 -> PG AST` 入口。语法/词法错误带源位置返回（不 panic、不吞掉）。
pub fn parse(src: &str) -> Result<ParseTree, ParseError> {
    parse_with_trivia(src).map(|(tree, _)| tree)
}

/// Parse PG SQL and also return the ordered source comments (raw lexemes with
/// byte spans), preserving the existing AST shape.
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
    fn lex(&mut self, lval: &mut super::parser_gen::core_YYSType,
           lloc: &mut super::parser_gen::YyLoc) -> i32 {
        let t: PgToken = match self.lexer.next_token() {
            Some(t) => t,
            None => return YYEOF_,
        };
        if t.sym == LEX_ILLEGAL {
            // 词法错误：取走 err 暂存诊断，向解析器回 YYerror_
            // （yacc.c:1848：不留 lookahead，直入恢复）。
            if let Some(e) = self.lexer.take_error() {
                let span = e.span();
                // 诊断通道只存 message（span 单独存）：直接 push `e`（Display）
                // 会让 into_error 再包一层位置，形成“syntax error at …: syntax
                // error at …: …”的重复前缀。
                let message = match &e {
                    ParseError::Syntax { message, .. } => message.clone(),
                    ParseError::Unsupported { production, .. } => production.clone(),
                };
                self.diags
                    .lock()
                    .unwrap()
                    .push((span.start.offset, span.end.offset, message));
            }
            return YYerror_;
        }
        if let Some(i) = t.ival {
            // ICONST / PARAM 载荷（%token <ival>）。
            lval.ival = i;
        }
        if let Some(s) = &t.sval {
            // IDENT/SCONST/FCONST/BCONST/XCONST/Op（%token <str>）。
            lval.str.clone_from(s);
        }
        if let Some(k) = &t.keyword {
            // 关键字载荷（%token <keyword>）。
            lval.keyword.clone_from(k);
        }
        lloc.first = t.start;
        lloc.last = t.end;
        t.sym
    }
}
