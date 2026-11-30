//! PG 词法器（lexer.rs，scan.l 移植）与 fork bison 直出解析器
//! （parser_gen.rs，lalr1.rust 骨架）的接胶层。
//!
//! 协议对照：
//! - token 外部码：PgToken.sym 与 parser_gen 的 `pub const` 同一编号空间
//!   （都源自 gram.tab.c 的 yytokentype），直接透传；
//! - EOF：lex 返回 `YYEOF_`(0)，解析器以 <= 0 视作输入结束（yacc.c:1842）；
//! - 词法错误：PgLexer 挂 err + LEX_ILLEGAL(-3) 占位 —— 接胶取走 err 暂存
//!   到诊断列表，向解析器回 `YYerror_`(256)，触发 yacc.c:1848 直入恢复；
//! - 语义值：v0 动作全桩，core_YYSType 为空壳，不搬运 yylval 内容；
//! - 位置：YyLoc{first,last} = token 字节区间。

use super::lexer::{PgLexer, PgToken, LEX_ILLEGAL};
use super::parser_gen::{yyparse, YyLexer, YYEOF_, YYerror_};
use crate::error::ParseError;
use std::sync::{Arc, Mutex};

/// 诊断列表通道（yyparse 借用 self 期间由 yyerror 闭包写入）。
pub type MsgSink = Arc<Mutex<Vec<String>>>;

/// 驱动 PgLexer 过 yyparse 的接胶器。
pub struct BisonGlue<'a> {
    lexer: PgLexer<'a>,
    messages: MsgSink,
}

impl<'a> BisonGlue<'a> {
    pub fn new(src: &'a str) -> Self {
        Self { lexer: PgLexer::new(src), messages: Arc::new(Mutex::new(Vec::new())) }
    }

    /// 解析整个输入。返回 yyparse 退出码：0=接受，1=YYABORT/语法错误，
    /// 2=内存耗尽。
    pub fn parse(&mut self) -> i32 {
        let sink = self.messages.clone();
        let rc = yyparse(self, &mut move |loc: &super::parser_gen::YyLoc, msg: &str| {
            let _ = loc;
            sink.lock().unwrap().push(msg.to_string());
        });
        rc
    }

    /// 诊断快照（词法错误 + 语法错误文案，按发生顺序）。
    pub fn messages(&self) -> Vec<String> {
        self.messages.lock().unwrap().clone()
    }
}

impl<'a> YyLexer for BisonGlue<'a> {
    fn lex(&mut self, _lval: &mut super::parser_gen::core_YYSType,
           lloc: &mut super::parser_gen::YyLoc) -> i32 {
        let t: PgToken = match self.lexer.next_token() {
            Some(t) => t,
            None => return YYEOF_,
        };
        if t.sym == LEX_ILLEGAL {
            // 词法错误：取走 err 暂存诊断，向解析器回 YYerror_
            // （yacc.c:1848：不留 lookahead，直入恢复）。
            if let Some(e) = self.lexer.take_error() {
                self.messages.lock().unwrap().push(format!("{}", e));
            }
            return YYerror_;
        }
        lloc.first = t.start;
        lloc.last = t.end;
        t.sym
    }
}
