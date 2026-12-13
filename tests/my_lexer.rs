//! MySQL P2 首片词法 golden：TiDB `lexer.go` 最小移植的覆盖与偏差。
//!
//! 覆盖：标识符（裸/反引号/大小写）、整数/小数/浮点、单双引号字符串
//! （反斜杠转义 + 同引号加倍）、关键字（含 `DUAL`）、标点、`=`、注释、
//! EOF；错误：未闭合字符串/块注释、位字面量、TiDB 专有语句首关键字。

use dendro_parse::dialect::my::lexer::{LexLit, MyLexer, MyToken, LEX_ILLEGAL};
use dendro_parse::dialect::my::parser_gen::{
    all_, and_, as_, asc_, avg_, between_, builtinCount_, builtinGroupConcat_, builtinMax_,
    builtinMin_, builtinSum_, by_, decLit_, desc_, distinct_, dual_, eq_, escape_, except_,
    falseKwd_, floatLit_, from_, ge_, group_, having_, hexLit_, identifier_, in_, intLit_,
    intersect_, is_,
    le_, like_, limit_, max_, min_, neqSynonym_, neq_, not_, null_, nulleq_, offset_, or_, order_,
    over_, rollup_, row_, selectKwd_, stringLit_, sum_, tableKwd_, trueKwd_, union_, values_,
    where_, with_,
};
use dendro_parse::ParseError;

fn lex_all(sql: &str) -> Vec<MyToken> {
    let mut lx = MyLexer::new(sql);
    let mut out = Vec::new();
    while let Some(t) = lx.next_token() {
        if t.sym == LEX_ILLEGAL {
            out.push(t);
            break;
        }
        out.push(t);
    }
    out
}

#[test]
fn keyword_and_punctuation_stream() {
    let ts = lex_all("SELECT col FROM t WHERE x = 1");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![selectKwd_, identifier_, from_, identifier_, where_, identifier_, eq_, intLit_]
    );
    assert_eq!(ts[1].sval.as_deref(), Some("col"));
    assert_eq!(ts[3].sval.as_deref(), Some("t"));
    assert_eq!(ts[5].sval.as_deref(), Some("x"));
    assert_eq!(ts[7].lit, Some(LexLit::Int(1)));
    assert_eq!((ts[7].start, ts[7].end), (28, 29));

    // 单字符 token 直接给 ASCII 码。
    let ts = lex_all("a, b.c*d; (e)");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            identifier_, b',' as i32, identifier_, b'.' as i32, identifier_, b'*' as i32,
            identifier_, b';' as i32, b'(' as i32, identifier_, b')' as i32,
        ]
    );
}

#[test]
fn where_expression_keywords() {
    // WHERE 表达式片新增关键字（大小写不敏感由 keyword_and_punctuation_stream
    // 覆盖；这里逐个确认 token 码映射）。
    let ts = lex_all("WHERE a AND b OR NOT c IS NULL LIKE IN BETWEEN DISTINCT ESCAPE");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            where_, identifier_, and_, identifier_, or_, not_, identifier_, is_, null_,
            like_, in_, between_, distinct_, escape_,
        ]
    );
    // 关键字 token 也携带原文拼写（TiDB scanner 对标识符/关键字都写 ident）；
    // 非保留字（如 `ESCAPE`）靠它作为标识符回填名字。
    let kws: Vec<&str> = ts
        .iter()
        .filter(|t| t.sym != identifier_)
        .map(|t| t.sval.as_deref().expect("keyword ident"))
        .collect();
    assert_eq!(
        kws,
        vec!["WHERE", "AND", "OR", "NOT", "IS", "NULL", "LIKE", "IN", "BETWEEN", "DISTINCT", "ESCAPE"]
    );
}

#[test]
fn order_limit_keywords() {
    // ORDER/LIMIT 片新增关键字（SELECT 选项 + 排序 + 分页）。
    let ts = lex_all("ALL ORDER BY ASC DESC LIMIT OFFSET DISTINCT");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![all_, order_, by_, asc_, desc_, limit_, offset_, distinct_]
    );
    // 大小写不敏感；反引号形式仍是标识符。
    let ts = lex_all("all Order bY aSc dEsC LiMit OfFsEt");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![all_, order_, by_, asc_, desc_, limit_, offset_]
    );
    let ts = lex_all("`all` `order` `offset`");
    assert!(ts.iter().all(|t| t.sym == identifier_));
    assert_eq!(ts[0].sval.as_deref(), Some("all"));
}

#[test]
fn group_having_and_aggregate_keywords() {
    // GROUP/HAVING/WITH/OVER 是 MySQL 保留字；ROLLUP/AVG/SUM/MIN/MAX 是
    // 非保留字 token（仍可经 UnReservedKeyword 作标识符）。
    let ts = lex_all("GROUP HAVING WITH ROLLUP OVER AVG SUM MIN MAX");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            group_, having_, with_, rollup_, over_, avg_, sum_, min_, max_,
        ]
    );
    // 关键字 token 携带原文拼写（非保留字回填列名依赖它）。
    let svals: Vec<&str> = ts.iter().map(|t| t.sval.as_deref().unwrap()).collect();
    assert_eq!(
        svals,
        vec!["GROUP", "HAVING", "WITH", "ROLLUP", "OVER", "AVG", "SUM", "MIN", "MAX"]
    );

    // COUNT/SUM/MIN/MAX/GROUP_CONCAT 只在**紧跟** `(` 时映射到 builtin token。
    let ts = lex_all("COUNT(*) COUNT (a) count");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            builtinCount_, b'(' as i32, b'*' as i32, b')' as i32,
            identifier_, b'(' as i32, identifier_, b')' as i32,
            identifier_,
        ]
    );
    assert_eq!(ts[0].sval.as_deref(), Some("COUNT"));

    let ts = lex_all("SUM(a) SUM MIN(b) max MAX(c)");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            builtinSum_, b'(' as i32, identifier_, b')' as i32,
            sum_, builtinMin_, b'(' as i32, identifier_, b')' as i32,
            max_, builtinMax_, b'(' as i32, identifier_, b')' as i32,
        ]
    );

    // AVG 两种情况同一 token；GROUP_CONCAT 也只在紧跟 `(` 时成为 builtin。
    let ts = lex_all("AVG(a) AVG GROUP_CONCAT(a) GROUP_CONCAT");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            avg_, b'(' as i32, identifier_, b')' as i32,
            avg_, builtinGroupConcat_, b'(' as i32, identifier_, b')' as i32,
            identifier_,
        ]
    );

    // 反引号里的关键字不参与匹配。
    let ts = lex_all("`group` `having` `count` `sum` `over`");
    assert!(ts.iter().all(|t| t.sym == identifier_));
    assert_eq!(ts[0].sval.as_deref(), Some("group"));
    assert_eq!(ts[2].sval.as_deref(), Some("count"));
}

#[test]
fn set_operation_keywords() {
    // 集合运算片新增关键字：UNION/INTERSECT/EXCEPT 与 TABLE/VALUES/ROW
    // （MySQL 保留字；不在上游 UnReservedKeyword/NotKeywordToken/TiDBKeyword）。
    let ts = lex_all("UNION INTERSECT EXCEPT TABLE VALUES ROW");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![union_, intersect_, except_, tableKwd_, values_, row_]
    );
    // 关键字 token 携带原文拼写（保留输入大小写）。
    let svals: Vec<&str> = ts.iter().map(|t| t.sval.as_deref().unwrap()).collect();
    assert_eq!(
        svals,
        vec!["UNION", "INTERSECT", "EXCEPT", "TABLE", "VALUES", "ROW"]
    );
    // 大小写不敏感。
    let ts = lex_all("uNiOn InTeRsEcT eXcEpT tAbLe VaLuEs RoW");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![union_, intersect_, except_, tableKwd_, values_, row_]
    );
    // 反引号形式仍是标识符。
    let ts = lex_all("`union` `intersect` `except` `table` `values` `row`");
    assert!(ts.iter().all(|t| t.sym == identifier_));
    assert_eq!(ts[0].sval.as_deref(), Some("union"));
    assert_eq!(ts[5].sval.as_deref(), Some("row"));
}

#[test]
fn comparison_operators_longest_match() {
    // `<=>` 优先于 `<=`；`<=`/`<>` 优先于 `<`；`>=` 优先于 `>`；`!=` 成对。
    let ts = lex_all("= != <> < <= > >= <=>");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            eq_,
            neq_,
            neqSynonym_,
            b'<' as i32,
            le_,
            b'>' as i32,
            ge_,
            nulleq_,
        ]
    );
    // 区间是完整运算符（不会残留第二个字符）。
    let spans: Vec<(usize, usize)> = ts.iter().map(|t| (t.start, t.end)).collect();
    assert_eq!(
        spans,
        vec![(0, 1), (2, 4), (5, 7), (8, 9), (10, 12), (13, 14), (15, 17), (18, 21)]
    );

    // 单独的 `!` 是一元取反 token（`!=` 已最长匹配）。
    let ts = lex_all("! ~ + - * / %");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![
            b'!' as i32,
            b'~' as i32,
            b'+' as i32,
            b'-' as i32,
            b'*' as i32,
            b'/' as i32,
            b'%' as i32,
        ]
    );
    let spans: Vec<(usize, usize)> = ts.iter().map(|t| (t.start, t.end)).collect();
    assert_eq!(
        spans,
        vec![(0, 1), (2, 3), (4, 5), (6, 7), (8, 9), (10, 11), (12, 13)]
    );

    // `=>` 命名实参记号：词法层显式 Unsupported（带精确 span）。
    let mut lx = MyLexer::new("f(a => 1)");
    let mut hit = None;
    while let Some(t) = lx.next_token() {
        if t.sym == LEX_ILLEGAL {
            hit = lx.take_error();
            break;
        }
    }
    match hit {
        Some(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "named function argument (=>)");
            assert_eq!((span.start.offset, span.end.offset), (4, 6));
        }
        other => panic!("expected named-arg Unsupported, got {other:?}"),
    }
}

#[test]
fn keywords_are_ascii_case_insensitive() {
    let ts = lex_all("sElEcT TRUE false NuLl AS DUAL");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(
        syms,
        vec![selectKwd_, trueKwd_, falseKwd_, null_, as_, dual_]
    );
    // 大小写不敏感匹配，但 ident 载荷保留输入拼写（与上游 scanner 一致）。
    let svals: Vec<&str> = ts.iter().map(|t| t.sval.as_deref().unwrap()).collect();
    assert_eq!(svals, vec!["sElEcT", "TRUE", "false", "NuLl", "AS", "DUAL"]);
}

#[test]
fn identifiers_preserve_case_and_backticks() {
    let ts = lex_all("AbC `a``b` `select`");
    assert_eq!(ts[0].sym, identifier_);
    assert_eq!(ts[0].sval.as_deref(), Some("AbC"));
    assert_eq!(ts[1].sym, identifier_);
    assert_eq!(ts[1].sval.as_deref(), Some("a`b"));
    // 反引号里的关键字不参与关键字匹配。
    assert_eq!(ts[2].sym, identifier_);
    assert_eq!(ts[2].sval.as_deref(), Some("select"));
}

#[test]
fn numeric_literals() {
    let ts = lex_all("1 1.5 1e3 .5 2E-2");
    assert_eq!(ts.len(), 5);
    assert_eq!(ts[0].sym, intLit_);
    assert_eq!(ts[0].lit, Some(LexLit::Int(1)));
    assert_eq!(ts[1].sym, decLit_);
    assert_eq!(ts[1].lit, Some(LexLit::Decimal("1.5".into())));
    assert_eq!(ts[2].sym, floatLit_);
    assert_eq!(ts[2].lit, Some(LexLit::Float("1e3".into())));
    assert_eq!(ts[3].sym, decLit_);
    assert_eq!(ts[3].lit, Some(LexLit::Decimal(".5".into())));
    assert_eq!(ts[4].sym, floatLit_);
    assert_eq!(ts[4].lit, Some(LexLit::Float("2E-2".into())));
}

#[test]
fn string_literals_unescape() {
    let ts = lex_all("'a\\nb' 'a''b' \"a\"\"b\" 'a\\\\b' '\\%' '\\_' '\\x'");
    assert_eq!(ts[0].sym, stringLit_);
    assert_eq!(ts[0].sval.as_deref(), Some("a\nb"));
    assert_eq!(ts[1].sval.as_deref(), Some("a'b"));
    assert_eq!(ts[2].sym, stringLit_);
    assert_eq!(ts[2].sval.as_deref(), Some("a\"b"));
    assert_eq!(ts[3].sval.as_deref(), Some("a\\b"));
    // `\%` / `\_` 保留反斜杠（MySQL LIKE 模式语义）。
    assert_eq!(ts[4].sval.as_deref(), Some("\\%"));
    assert_eq!(ts[5].sval.as_deref(), Some("\\_"));
    // 未识别转义丢弃反斜杠、保留字符。
    assert_eq!(ts[6].sval.as_deref(), Some("x"));
}

#[test]
fn comments_are_skipped() {
    let ts = lex_all("-- line\nSELECT /* block */ 1 # hash\n");
    let syms: Vec<i32> = ts.iter().map(|t| t.sym).collect();
    assert_eq!(syms, vec![selectKwd_, intLit_]);
}

#[test]
fn eof_and_empty_input() {
    let mut lx = MyLexer::new("");
    assert!(lx.next_token().is_none());
}

#[test]
fn lexical_errors_are_loud_with_spans_and_kind() {
    // 未闭合字符串
    let mut lx = MyLexer::new("SELECT 'x");
    assert_eq!(lx.next_token().map(|t| t.sym), Some(selectKwd_));
    let t = lx.next_token().expect("error token");
    assert_eq!(t.sym, LEX_ILLEGAL);
    match lx.take_error() {
        Some(ParseError::Syntax { message, span }) => {
            assert!(message.contains("unterminated string literal"), "{message}");
            assert_eq!((span.start.offset, span.end.offset), (7, 9));
        }
        other => panic!("expected Syntax, got {other:?}"),
    }

    // 未闭合块注释
    let mut lx = MyLexer::new("/* x");
    let t = lx.next_token().expect("error token");
    assert_eq!(t.sym, LEX_ILLEGAL);
    assert!(matches!(
        lx.take_error(),
        Some(ParseError::Syntax { ref message, .. }) if message.contains("unterminated block comment")
    ));

    // 十六进制字面量：`0x…` 与 `X'…'` 都产出 `hexLit`，载荷规范化为大写
    // 数字串（DML/查询杂项片）；位字面量仍显式 Unsupported。
    for (sql, want) in [("0x1f", "1F"), ("X'1f'", "1F"), ("0x1_f", "1F")] {
        let mut lx = MyLexer::new(sql);
        let t = lx.next_token().expect("hex token");
        assert_eq!(t.sym, hexLit_, "token for {sql:?}");
        assert_eq!(
            t.lit,
            Some(LexLit::Hex(want.to_string())),
            "payload for {sql:?}"
        );
        assert_eq!(lx.next_token(), None, "trailing token for {sql:?}");
    }
    let mut lx = MyLexer::new("0b101");
    let t = lx.next_token().expect("error token");
    assert_eq!(t.sym, LEX_ILLEGAL);
    assert!(matches!(
        lx.take_error(),
        Some(ParseError::Unsupported { ref production, .. }) if production == "bit literal"
    ));
    // `X'1'`：奇数位十六进制数字是词法错误。
    let mut lx = MyLexer::new("X'1'");
    let t = lx.next_token().expect("error token");
    assert_eq!(t.sym, LEX_ILLEGAL);
    assert!(matches!(
        lx.take_error(),
        Some(ParseError::Syntax { ref message, .. }) if message.contains("even number of digits")
    ));
}

#[test]
fn tidb_statement_keywords_unsupported_only_at_statement_start() {
    // 语句起始（含分号后）：显式 Unsupported。
    for (sql, production) in [
        ("ADMIN SHOW PLACEMENT", "TiDB-specific statement ADMIN"),
        ("SPLIT TABLE t", "TiDB-specific statement SPLIT"),
        ("SELECT 1; FLASHBACK TABLE t TO t2", "TiDB-specific statement FLASHBACK"),
        ("CREATE PLACEMENT POLICY p", "TiDB-specific statement CREATE PLACEMENT"),
        ("SHOW PLACEMENT", "TiDB-specific statement SHOW PLACEMENT"),
        ("SET CONFIG tidb_x = 1", "TiDB-specific statement SET CONFIG"),
    ] {
        let mut lx = MyLexer::new(sql);
        let mut hit = None;
        while let Some(t) = lx.next_token() {
            if t.sym == LEX_ILLEGAL {
                hit = lx.take_error();
                break;
            }
        }
        match hit {
            Some(ParseError::Unsupported { production: got, .. }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
            }
            other => panic!("expected TiDB Unsupported for {sql:?}, got {other:?}"),
        }
    }

    // 反引号第二个词不参与双词前缀匹配（CREATE `x` PLACEMENT 不是 TiDB 语句）；
    // DDL 片起 `CREATE` 是关键字 token，反引号标识符与 `PLACEMENT` 仍是 identifier。
    let ts = lex_all("CREATE `x` PLACEMENT");
    assert_eq!(ts.len(), 3);
    assert_eq!(ts[0].sym, dendro_parse::dialect::my::parser_gen::create_);
    assert_eq!(ts[1].sym, identifier_);
    assert_eq!(ts[2].sym, identifier_);

    // 非语句起始：同名单词是普通标识符。
    let ts = lex_all("SELECT admin, flashback");
    assert_eq!(ts[1].sym, identifier_);
    assert_eq!(ts[1].sval.as_deref(), Some("admin"));
    assert_eq!(ts[3].sym, identifier_);
    assert_eq!(ts[3].sval.as_deref(), Some("flashback"));
}
