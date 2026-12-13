//! 解析输入预算（ARCH PA5：解析安全与资源治理）。
//!
//! 在方言 `parse()` 入口做一次线性扫描：拒绝超长输入与超深括号嵌套，
//! 错误走 [`crate::ParseError::Syntax`]、消息带稳定前缀 `parse budget
//! exceeded`（消息体含稳定前缀（Display 外层为 `syntax error at ...: <message>`），消费方对 message 按前缀识别，不新增公共错误变体——见
//! `docs/ADR-ast-schema-versioning.md` 对公共诊断层的 MAJOR 约定）。
//!
//! 背景：三方运行时均为迭代栈机（无递归栈溢出风险），真正的风险是
//! 深嵌套导致的栈机/AST 内存膨胀与 OOM；预算化解析把资源上限前移到
//! 可识别、可测试的入口检查。

use crate::span::Span;
use crate::ParseError;

/// 输入长度上限（字节）。wire 层语句上限（见 dendro-ir spec/wire.allium）远小于此；
/// 此处仅作为解析库自身的最后防线。
pub const MAX_INPUT_LEN: usize = 4 * 1024 * 1024;

/// 括号嵌套深度上限（`(` `)` 与 `[` `]` 合并计）。
pub const MAX_NEST_DEPTH: usize = 2_000;

/// 错误消息前缀（消费方识别面；变更 = 公共契约 MAJOR）。
pub const BUDGET_ERROR_PREFIX: &str = "parse budget exceeded";

/// 括号开闭符：扫描只识别 ASCII `(`/`)`/`[`/`]`。为避免每方言维护
/// 「带词法上下文的深度计数」，采用**保守上界**：所有括号都计数
/// （字符串/注释里的括号只会让深度估计偏大、更早拒绝，不会漏掉真超深输入）。
///
/// 超限返回 `ParseError::Syntax`，消息形如
/// `parse budget exceeded: input length 5242880 > 4194304` /
/// `parse budget exceeded: nesting depth 2001 > 2000 at byte 12345`。
pub fn check(src: &str) -> Result<(), ParseError> {
    if src.len() > MAX_INPUT_LEN {
        return Err(ParseError::syntax(
            Span::START,
            format!("{BUDGET_ERROR_PREFIX}: input length {} > {MAX_INPUT_LEN}", src.len()),
        ));
    }
    let mut depth: usize = 0;
    for (i, b) in src.as_bytes().iter().enumerate() {
        match b {
            b'(' | b'[' => {
                depth += 1;
                if depth > MAX_NEST_DEPTH {
                    return Err(ParseError::syntax(
                        Span::from_offsets(src, i, i + 1),
                        format!(
                            "{BUDGET_ERROR_PREFIX}: nesting depth {depth} > {MAX_NEST_DEPTH} at byte {i}"
                        ),
                    ));
                }
            }
            b')' | b']' => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_cap() {
        let big = " ".repeat(MAX_INPUT_LEN + 1);
        let err = check(&big).expect_err("超长输入应被拒");
        assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
    }

    #[test]
    fn depth_cap() {
        let deep = "(".repeat(MAX_NEST_DEPTH + 1);
        let err = check(&deep).expect_err("超深嵌套应被拒");
        assert!(err.to_string().contains(BUDGET_ERROR_PREFIX));
        assert!(err.to_string().contains(&MAX_NEST_DEPTH.to_string()));
    }

    #[test]
    fn normal_inputs_pass() {
        check("SELECT 1 FROM t WHERE a IN (1, (2, 3)) [x]").expect("普通输入应通过");
        check("").expect("空输入应通过");
    }
}
