//! SQLite 方言（P0 试点）：
//! - 词法器：tokenize.c 语义移植（含 WINDOW/OVER/FILTER 上下文分析、QNUMBER）
//! - 引擎：lempar.c 查表语义移植（SHIFTREDUCE/fallback/wildcard/EOF 注入）
//! - 表：上游 lemon 本体对 parse.y 生成的数据（tables_gen.rs，与上游逐值同构）
//! - AST：sltAST（镜像 sqlite3 Expr/Select 链），动作 = 上游 C 动作逐条直译
//!
//! 再生成：cargo run -p dendro-parse --bin regen -- sqlite

#[allow(dead_code, non_upper_case_globals, non_camel_case_types)]
pub mod actions;
pub mod ast;
pub mod unparse;
pub mod engine;
#[allow(non_upper_case_globals)]
pub mod keywords_gen;
pub mod lexer;
#[allow(non_upper_case_globals)]
pub mod rules_gen;
#[allow(non_upper_case_globals)]
pub mod tables_gen;

use crate::error::ParseError;
use crate::span::Span;
use engine::{Engine, Token, Val};
use lexer::{Lexer, LEX_ILLEGAL};

/// 解析一段 SQLite SQL（可含多语句批），产出 sltAST。
///
/// 铁律：词法非法 token / 语法错误 / 未翻译动作（Unsupported）全部响亮返回，
/// 带源码位置；绝不静默错译。
pub fn parse(src: &str) -> Result<ast::Batch, ParseError> {
    parse_with_trivia(src).map(|(batch, _)| batch)
}

/// Parse SQLite SQL and also return the ordered source comments.
pub fn parse_with_trivia(src: &str) -> Result<(ast::Batch, Vec<crate::trivia::Comment>), ParseError> {
    // ARCH PA5：入口预算（长度/嵌套上限），超限可识别拒绝。
    crate::limits::check(src)?;
    let mut lx = Lexer::new(src);
    let mut toks: Vec<Token> = Vec::new();
    while let Some(t) = lx.next_token() {
        if t.sym == LEX_ILLEGAL {
            return Err(ParseError::syntax(
                Span::from_offsets(src, t.start, t.end),
                format!("unrecognized token: \"{}\"", &src[t.start..t.end]),
            ));
        }
        toks.push(Token { sym: t.sym, start: t.start, end: t.end });
    }
    let trivia = lx.take_trivia();
    let batch = match Engine::new(src).run(&toks)? {
        Val::Batch(b) => b,
        Val::Cmd(c) => {
            let mut b = ast::Batch::default();
            b.stmts.push(*c);
            b
        }
        Val::Select(s) => {
            let mut b = ast::Batch::default();
            b.stmts.push(ast::SltCmd::Select(s));
            b
        }
        other => {
            return Err(ParseError::syntax(
                Span::from_offsets(src, src.len(), src.len()),
                format!("解析根值形态异常: {other:?}"),
            ))
        }
    };
    Ok((batch, trivia))
}
