//! 解析错误。铁律：解析失败必须响亮（带位置），绝不静默错译；
//! 上游动作未翻译的产生式必须 [`ParseError::Unsupported`]（带产生式名）。

use crate::span::Span;
use thiserror::Error as ThisError;

#[derive(Debug, Clone, PartialEq, ThisError)]
pub enum ParseError {
    /// 语法错误（含词法级非法 token、不完整输入）。message 与上游诊断风格对齐
    /// （如 `near "X": syntax error` / `incomplete input` / `unrecognized token: "X"`）。
    #[error("syntax error at {span}: {message}")]
    Syntax { message: String, span: Span },

    /// 显式不支持：语法解析成功，但该产生式的动作未翻译/方言面未支持。
    /// 必须携带上游产生式名（`lhs ::= rhs…`），由调用方计入缺口清单。
    #[error("unsupported production `{production}` at {span}")]
    Unsupported { production: String, span: Span },
}

impl ParseError {
    pub fn syntax(span: Span, message: impl Into<String>) -> ParseError {
        ParseError::Syntax { message: message.into(), span }
    }

    pub fn unsupported(span: Span, production: impl Into<String>) -> ParseError {
        ParseError::Unsupported { production: production.into(), span }
    }

    pub fn span(&self) -> Span {
        match self {
            ParseError::Syntax { span, .. } | ParseError::Unsupported { span, .. } => *span,
        }
    }

    /// SQLSTATE 映射（TODO PP6，与 `dendro-ir spec/wire.allium` v1 错误信封的
    /// `C` 字段对齐；引擎错误透传自身 SQLSTATE = ADR-003，wire 协议态
    /// 08P01/28000/… 由网关层产生，不经本映射）。
    ///
    /// - `Syntax` → `42601`（syntax_error_or_access_rule_violation）；
    /// - `Unsupported` → `0A000`（feature_not_supported）。
    ///
    /// 与 dendro-gate `SqlError::{syntax, not_supported}` 的既有约定一致；
    /// wire 层映射测试在 dendro-gate（WIRE-CONFORMANCE），本仓 golden 见
    /// `tests/error_sqlstate.rs`。
    pub fn sqlstate(&self) -> &'static str {
        match self {
            ParseError::Syntax { .. } => "42601",
            ParseError::Unsupported { .. } => "0A000",
        }
    }
}
