//! MySQL 算术补全片 + CAST 剩余目标 golden（2026-12-13）：位运算
//! `| & ^ << >>`（TiDB 优先级）、二元 `DIV`/`MOD` 关键字、`||`/`&&`（默认
//! sql_mode 下的逻辑或/与）、`INTERVAL` 日期算术（`expr ± INTERVAL n unit`
//! 与反序 `INTERVAL n unit + expr` → DATE_ADD/DATE_SUB），以及 CAST 剩余
//! 目标 `YEAR`/`JSON`/`DOUBLE [PRECISION]`/`FLOAT[(p)]`/`REAL`（`VECTOR`
//! 仍显式拒绝）。
//!
//! 每个正例断言 canonical unparse 与 `parse -> unparse -> parse` 的 AST
//! （含字节 offset）同构；非 canonical 输入（`a MOD b`、`a * b ^ c`、
//! `INTERVAL 1 SQL_TSI_YEAR`、反序 INTERVAL）只要求规范化后不动点。负例
//! 断言仍不支持的形态保持显式 Unsupported / Syntax（不静默）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.15。

use dendro_parse::dialect::my::ast::{
    BinaryOperationExpr, ColumnName, ColumnNameExpr, Expr, FieldList, FieldType, FieldTypeTp,
    FuncCallExpr, FuncCallExprType, Op, ParseTree, SelectField, SelectStmt, Statement, TimeUnit,
    TimeUnitExpr, UnaryOperationExpr, Value, ValueExpr,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn first_field_expr(tree: &ParseTree) -> &Expr {
    let s = only_select(tree);
    let f = s.fields.fields.first().expect("one select field");
    f.expr.as_ref().expect("field has expr")
}

/// canonical 输入：unparse 输出逐字节相同，再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点（文本与 AST 均不动）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected unsupported marker: {text}");
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn bin_op(expr: &Expr) -> &BinaryOperationExpr {
    match expr {
        Expr::BinaryOperationExpr(b) => b,
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
}

fn col(name: &str, offset: usize) -> Expr {
    Expr::ColumnNameExpr(ColumnNameExpr {
        name: ColumnName { schema: String::new(), table: String::new(), name: name.into() },
        offset,
    })
}

fn int(v: i64, offset: usize) -> Expr {
    Expr::ValueExpr(ValueExpr { value: Value::Int(v), offset })
}

// ---------------------------------------------------------------------------
// 位运算 / 移位
// ---------------------------------------------------------------------------

#[test]
fn bitwise_operands_and_offsets() {
    // `SELECT a & b`：`&` 是位与（区别于 `AND`/`&&` 的逻辑与）。
    let t = parse_ok("SELECT a & b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::And);
    assert_eq!(e.offset, 7);
    assert_eq!(&*e.l, &col("a", 7));
    assert_eq!(&*e.r, &col("b", 11));

    let t = parse_ok("SELECT a | b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Or);
    assert_eq!(e.offset, 7);

    let t = parse_ok("SELECT a ^ b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Xor);

    let t = parse_ok("SELECT a << 2");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LeftShift);
    assert_eq!(&*e.r, &int(2, 12));

    let t = parse_ok("SELECT a >> 2");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::RightShift);

    assert_roundtrip("SELECT a & b");
    assert_roundtrip("SELECT a | b");
    assert_roundtrip("SELECT a ^ b");
    assert_roundtrip("SELECT a << 2");
    assert_roundtrip("SELECT a >> 2");
    assert_roundtrip("SELECT ~a | b");
}

#[test]
fn bitwise_precedence_matches_grammar_declarations() {
    // TiDB 优先级：`|` < 比较 < `&` < 移位 < `+ -` < `* /` < `^`。
    // `a | b & c` → Or(a, And(b, c))。
    let t = parse_ok("SELECT a | b & c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Or);
    assert_eq!(bin_op(&e.r).op, Op::And);

    // `a & b | c` → 同一 Or 顶层（左结合归并）。
    let t = parse_ok("SELECT a & b | c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Or);
    assert_eq!(bin_op(&e.l).op, Op::And);

    // 位运算低于比较：`a | 1 = 2` → Eq(Or(a, 1), 2)。
    let t = parse_ok("SELECT a | 1 = 2");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Eq);
    assert_eq!(bin_op(&e.l).op, Op::Or);

    // `&` 高于移位：`1 & 2 << 3` → And(1, LeftShift(2, 3))。
    let t = parse_ok("SELECT 1 & 2 << 3");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::And);
    assert_eq!(bin_op(&e.r).op, Op::LeftShift);

    // `+` 高于 `&`：`1 & 2 + 3` → And(1, Plus(2, 3))。
    let t = parse_ok("SELECT 1 & 2 + 3");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::And);
    assert_eq!(bin_op(&e.r).op, Op::Plus);

    // `^` 高于 `*`：`a ^ b * c` → Mul(Xor(a, b), c)。
    let t = parse_ok("SELECT a ^ b * c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Mul);
    assert_eq!(bin_op(&e.l).op, Op::Xor);

    // 位运算高于逻辑：`a & b AND c` → LogicAnd(And(a, b), c)。
    let t = parse_ok("SELECT a & b AND c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LogicAnd);
    assert_eq!(bin_op(&e.l).op, Op::And);

    // 移位同级左结合：`a << 2 >> 1` → RightShift(LeftShift(a, 2), 1)。
    let t = parse_ok("SELECT a << 2 >> 1");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::RightShift);
    assert_eq!(bin_op(&e.l).op, Op::LeftShift);

    assert_roundtrip("SELECT a | b & c");
    assert_roundtrip("SELECT a & b | c");
    assert_roundtrip("SELECT a | 1 = 2");
    assert_roundtrip("SELECT 1 & 2 << 3");
    assert_roundtrip("SELECT 1 & 2 + 3");
    assert_roundtrip("SELECT a ^ b * c");
    assert_roundtrip("SELECT a & b AND c");
    assert_roundtrip("SELECT a << 2 >> 1");
    // 括号是显式节点：`(a * b) ^ c` 保留 ParenthesesExpr，同样逐字节稳定。
    assert_roundtrip("SELECT (a * b) ^ c");
}

#[test]
fn bitwise_in_statement_positions() {
    assert_roundtrip("SELECT * FROM t WHERE a & 1 = 1");
    assert_roundtrip("UPDATE t SET a = a | 1");
    assert_roundtrip("INSERT INTO t VALUES (1 << 3)");
    assert_roundtrip("DELETE FROM t WHERE a & 1 = 0");
    assert_roundtrip("SELECT a & 1 AS mask, a | 2, a DIV 2 FROM t");
}

// ---------------------------------------------------------------------------
// DIV / MOD（二元关键字）
// ---------------------------------------------------------------------------

#[test]
fn div_and_mod_keywords() {
    // `DIV` → Op::IntDiv，canonical 输出 `DIV`。
    let t = parse_ok("SELECT a DIV b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::IntDiv);
    assert_eq!(e.offset, 7);
    assert_eq!(&*e.l, &col("a", 7));
    assert_eq!(&*e.r, &col("b", 13));
    assert_roundtrip("SELECT a DIV b");

    // `MOD` 与 `%` 同值（opcode.Mod），canonical 统一 `%`。
    let t = parse_ok("SELECT a MOD b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::Mod);
    let text = assert_reparse_stable("SELECT a MOD b");
    assert_eq!(text, "SELECT a % b");

    // `DIV`/`MOD` 与 `* / %` 同级、左结合。
    assert_roundtrip("SELECT a DIV b % c");
    assert_roundtrip("SELECT 10 DIV 3");
    // `DIV` 高于 `+`。
    assert_roundtrip("SELECT a + b DIV 2");
}

// ---------------------------------------------------------------------------
// `||` 与 `&&`（默认 sql_mode 语义：逻辑 OR / AND）
// ---------------------------------------------------------------------------

#[test]
fn pipes_is_logical_or_and_ampamp_is_logical_and() {
    // 默认 sql_mode（无 PIPES_AS_CONCAT）下 `||` 是逻辑或——与 `OR` 同一
    // AST；上游 scanner 同款（`lexer.go`：`pipes` 非拼接模式改判 `pipesAsOr`）。
    let t = parse_ok("SELECT a || b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LogicOr);
    assert_eq!(e.offset, 7);
    // 规范化为 `OR` 拼写（`||` 与 `OR` 同构，canonical 取 `OR`）。
    let text = assert_reparse_stable("SELECT a || b");
    assert_eq!(text, "SELECT a OR b");

    // `a || b OR c` 平铺左结合。
    let t = parse_ok("SELECT a || b OR c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LogicOr);
    assert_eq!(bin_op(&e.l).op, Op::LogicOr);

    // `&&` 与 `AND` 同值。
    let t = parse_ok("SELECT a && b");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LogicAnd);
    let text = assert_reparse_stable("SELECT a && b");
    assert_eq!(text, "SELECT a AND b");

    // 优先级：`||` 最低层（与 OR 同组）。
    let t = parse_ok("SELECT a && b || c");
    let e = bin_op(first_field_expr(&t));
    assert_eq!(e.op, Op::LogicOr);
    assert_eq!(bin_op(&e.l).op, Op::LogicAnd);
}

// ---------------------------------------------------------------------------
// INTERVAL 日期算术
// ---------------------------------------------------------------------------

fn expect_date_add<'a>(expr: &'a Expr, fn_name: &str) -> (&'a Expr, &'a Expr, TimeUnit) {
    match expr {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.tp, FuncCallExprType::Generic);
            assert_eq!(f.fn_name, fn_name);
            assert_eq!(f.args.len(), 3);
            let unit = match &f.args[2] {
                Expr::TimeUnitExpr(TimeUnitExpr { unit }) => *unit,
                other => panic!("expected TimeUnitExpr, got {other:?}"),
            };
            (&f.args[0], &f.args[1], unit)
        }
        other => panic!("expected FuncCallExpr({fn_name}), got {other:?}"),
    }
}

#[test]
fn interval_arithmetic_builds_date_add_and_sub() {
    // `d + INTERVAL 1 DAY` → DATE_ADD(d, 1, Day)；offset 取表达式起点。
    let t = parse_ok("SELECT d + INTERVAL 1 DAY");
    let (l, amount, unit) = expect_date_add(first_field_expr(&t), "DATE_ADD");
    assert_eq!(&*l, &col("d", 7));
    assert_eq!(&*amount, &int(1, 20));
    assert_eq!(unit, TimeUnit::Day);
    assert_roundtrip("SELECT d + INTERVAL 1 DAY");

    // `d - INTERVAL '2' MONTH` → DATE_SUB。
    let t = parse_ok("SELECT d - INTERVAL '2' MONTH");
    let (_, _, unit) = expect_date_add(first_field_expr(&t), "DATE_SUB");
    assert_eq!(unit, TimeUnit::Month);
    assert_roundtrip("SELECT d - INTERVAL '2' MONTH");

    // 复合单位与 SQL_TSI 同义拼写：`YEAR_MONTH` 直译；`SQL_TSI_YEAR` 折叠
    // 为 Year（canonical 输出 `YEAR`）。
    assert_roundtrip("SELECT d + INTERVAL 1 YEAR_MONTH");
    assert_roundtrip("SELECT d + INTERVAL 1 HOUR");
    let text = assert_reparse_stable("SELECT d + INTERVAL 1 SQL_TSI_YEAR");
    assert_eq!(text, "SELECT d + INTERVAL 1 YEAR");

    // 数量表达式是语法里的完整 `Expression`：`1 + 2` 整体进 AST，平铺
    // 渲染可再解析（显式括号会走 `INTERVAL(…)` 关键字函数路径，见负例）。
    let t = parse_ok("SELECT d + INTERVAL 1 + 2 HOUR");
    let (_, amount, unit) = expect_date_add(first_field_expr(&t), "DATE_ADD");
    assert_eq!(bin_op(amount).op, Op::Plus);
    assert_eq!(unit, TimeUnit::Hour);
    assert_roundtrip("SELECT d + INTERVAL 1 + 2 HOUR");

    // 逻辑表达式同样整体进 AST。
    let t = parse_ok("SELECT d + INTERVAL a AND b HOUR");
    let (_, amount, _) = expect_date_add(first_field_expr(&t), "DATE_ADD");
    assert_eq!(bin_op(amount).op, Op::LogicAnd);
    assert_roundtrip("SELECT d + INTERVAL a AND b HOUR");

    // 反序拼写 `INTERVAL 1 DAY + d`：同一 DATE_ADD 节点（日期排首位）。
    let t = parse_ok("SELECT INTERVAL 1 DAY + d");
    let (l, _, unit) = expect_date_add(first_field_expr(&t), "DATE_ADD");
    assert_eq!(&*l, &col("d", 24));
    assert_eq!(unit, TimeUnit::Day);
    let text = assert_reparse_stable("SELECT INTERVAL 1 DAY + d");
    assert_eq!(text, "SELECT d + INTERVAL 1 DAY");

    // 与普通算术组合：`(d + INTERVAL 1 DAY) + 3` 左折叠。
    assert_roundtrip("SELECT d + INTERVAL 1 DAY + 3");

    // WHERE / UPDATE 位置。
    assert_roundtrip("SELECT * FROM t WHERE d > NOW() - INTERVAL 1 DAY");
    assert_roundtrip("UPDATE t SET d = d + INTERVAL 1 DAY");
}

// ---------------------------------------------------------------------------
// CAST 剩余目标
// ---------------------------------------------------------------------------

fn expect_cast(expr: &Expr) -> (&FieldType, &Expr) {
    match expr {
        Expr::FuncCastExpr(c) => (&c.tp, &c.expr),
        other => panic!("expected FuncCastExpr, got {other:?}"),
    }
}

#[test]
fn cast_year_and_json() {
    // `YEAR`：`TypeYear` 不在默认表里，flen/decimal 保持未指定 (-1, -1)。
    let t = parse_ok("SELECT CAST(a AS YEAR)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Year);
    assert_eq!((tp.flen, tp.decimal), (-1, -1));
    assert_eq!(tp.offset, 17);
    assert_roundtrip("SELECT CAST(a AS YEAR)");

    // `JSON`：默认 (4194304, 0)（约 4M）由 CAST 主臂补齐。
    let t = parse_ok("SELECT CAST(a AS JSON)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Json);
    assert_eq!((tp.flen, tp.decimal), (4194304, 0));
    assert_roundtrip("SELECT CAST(a AS JSON)");
}

#[test]
fn cast_double_float_real_defaults() {
    // `DOUBLE`：臂内直接写默认 (22, -1)。
    let t = parse_ok("SELECT CAST(a AS DOUBLE)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Double);
    assert_eq!((tp.flen, tp.decimal), (22, -1));
    assert_roundtrip("SELECT CAST(a AS DOUBLE)");

    // `DOUBLE PRECISION`（adapt 增补臂）与 `DOUBLE` 同值，canonical 统一
    // `DOUBLE`。
    let t = parse_ok("SELECT CAST(a AS DOUBLE PRECISION)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Double);
    assert_eq!((tp.flen, tp.decimal), (22, -1));
    let text = assert_reparse_stable("SELECT CAST(a AS DOUBLE PRECISION)");
    assert_eq!(text, "SELECT CAST(a AS DOUBLE)");

    // `FLOAT`：默认 (12, -1)。
    let t = parse_ok("SELECT CAST(a AS FLOAT)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Float);
    assert_eq!((tp.flen, tp.decimal), (12, -1));
    assert_roundtrip("SELECT CAST(a AS FLOAT)");

    // `FLOAT(10)`（p < 25）：仍是 Float，精度不进入 AST，canonical
    // `CAST(a AS FLOAT)`。
    let t = parse_ok("SELECT CAST(a AS FLOAT(10))");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Float);
    assert_eq!((tp.flen, tp.decimal), (12, -1));
    let text = assert_reparse_stable("SELECT CAST(a AS FLOAT(10))");
    assert_eq!(text, "SELECT CAST(a AS FLOAT)");

    // `FLOAT(30)`（p >= 25）：上游改判 TypeDouble，默认 (22, -1)。
    let t = parse_ok("SELECT CAST(a AS FLOAT(30))");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Double);
    assert_eq!((tp.flen, tp.decimal), (22, -1));
    let text = assert_reparse_stable("SELECT CAST(a AS FLOAT(30))");
    assert_eq!(text, "SELECT CAST(a AS DOUBLE)");

    // `REAL`：默认 sql_mode（无 REAL_AS_FLOAT）→ Double (22, -1)；canonical
    // 统一 `DOUBLE`（CONVERT 同路）。
    let t = parse_ok("SELECT CAST(a AS REAL)");
    let (tp, _) = expect_cast(first_field_expr(&t));
    assert_eq!(tp.tp, FieldTypeTp::Double);
    assert_eq!((tp.flen, tp.decimal), (22, -1));
    let text = assert_reparse_stable("SELECT CAST(a AS REAL)");
    assert_eq!(text, "SELECT CAST(a AS DOUBLE)");

    let t = parse_ok("SELECT CONVERT(a, REAL)");
    match first_field_expr(&t) {
        Expr::FuncCastExpr(c) => {
            assert_eq!(c.function_type, dendro_parse::dialect::my::ast::CastFunctionType::CastConvertFunction);
            assert_eq!(c.tp.tp, FieldTypeTp::Double);
        }
        other => panic!("expected FuncCastExpr, got {other:?}"),
    }
    let text = assert_reparse_stable("SELECT CONVERT(a, REAL)");
    assert_eq!(text, "SELECT CONVERT(a, DOUBLE)");

    // 嵌套与组合形态。
    assert_roundtrip("SELECT CAST(CAST(a AS DOUBLE) AS SIGNED)");
    assert_roundtrip("SELECT CAST(a AS DOUBLE) + 1");
    assert_roundtrip("SELECT * FROM t WHERE CAST(a AS YEAR) = 2024");
    assert_roundtrip("SELECT CAST(a & 1 AS SIGNED)");
}

// ---------------------------------------------------------------------------
// 负例（显式拒绝 / 语法边界）
// ---------------------------------------------------------------------------

#[test]
fn vector_cast_target_is_explicitly_rejected() {
    // `VECTOR`（TiDB 专有 `TypeTiDBVectorFloat32` 形状不可表示）：保持显式
    // 拒绝，span = 类型关键字。
    match parse("SELECT CAST(a AS VECTOR(3))") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "CAST target type (VECTOR)");
            assert_eq!((span.start.offset, span.end.offset), (17, 23), "span {span:?}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

#[test]
fn float_cast_precision_out_of_range_is_syntax() {
    // `FLOAT(54)`：上游 ErrTooBigPrecision（p >= 54），消息三段格式镜像；
    // span = FloatOpt（`(54)`）。
    match parse("SELECT CAST(a AS FLOAT(54))") {
        Err(ParseError::Syntax { message, span }) => {
            assert!(
                message.contains("Too-big precision 54 specified for 'CAST'. Maximum is 53."),
                "message: {message}"
            );
            assert_eq!((span.start.offset, span.end.offset), (22, 26), "span {span:?}");
        }
        other => panic!("expected Syntax, got {other:?}"),
    }
}

#[test]
fn float_cast_two_parameter_precision_is_syntax() {
    // 片 37 MySQL 对齐：MySQL 26.10 的 CAST/CONVERT 目标只接受
    // `FLOAT[(p)]`；`FLOAT(p, s)` 是 1064（Syntax span = `,`）。
    for (sql, start, end) in [
        ("SELECT CAST(a AS FLOAT(10,2))", 25, 26),
        ("SELECT CONVERT(a, FLOAT(10,2))", 26, 27),
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { span, .. }) => assert_eq!(
                (span.start.offset, span.end.offset),
                (start, end),
                "wrong span for {sql:?}: {span:?}"
            ),
            other => panic!("expected Syntax for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn date_arith_function_forms_are_explicitly_rejected() {
    // `DATE_ADD(a, INTERVAL 1 DAY)`：`DATE_ADD` 紧跟 `(` 时是
    // `builtinDateAdd`（上游 scanner 同款），命中
    // `FunctionNameDateArith` 产生式族 → `SimpleExpr: FunctionCallNonKeyword`
    // 显式拒绝（上游会补 TimeUnit 第三实参，不静默当普通函数/丢单位）。
    match parse("SELECT DATE_ADD(a, INTERVAL 1 DAY)") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "function call (non-keyword)");
            assert_eq!((span.start.offset, span.end.offset), (7, 34), "span {span:?}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    // `ADDDATE`/`SUBDATE` 同路（NotKeywordToken 直达 MultiForms 产生式）。
    match parse("SELECT ADDDATE(a, 1)") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "function call (non-keyword)");
            assert_eq!((span.start.offset, span.end.offset), (7, 20), "span {span:?}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    // 括号化的数量表达式：`INTERVAL (…)` 是 FunctionNameConflict 的关键字
    // 函数路径（goyacc/bison 移进胜出，TiDB 同形），显式拒绝不静默。
    match parse("SELECT d + INTERVAL (1 + 2) HOUR") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "function call (keyword)");
            assert_eq!((span.start.offset, span.end.offset), (11, 27), "span {span:?}");
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    // 反引号形式是普通标识符，不受影响（NotKeywordToken 可安全裸写，
    // canonical 去掉多余反引号）。
    assert_roundtrip("SELECT date_add FROM t");
    let text = assert_reparse_stable("SELECT `date_add` FROM t");
    assert_eq!(text, "SELECT date_add FROM t");
}

#[test]
fn negative_bitwise_grammar_edges() {
    // `INTERVAL` 是保留字：裸写作列名 → 语法错误（反引号可用）。
    assert!(matches!(parse("SELECT interval FROM t"), Err(ParseError::Syntax { .. })));
    assert_roundtrip("SELECT `interval` FROM t");
    // 移位 token 不与比较/相等最长匹配冲突。
    assert_roundtrip("SELECT a <= b, a << 1, a >= b, a >> 1, a <> b");
    // 复合单位是保留字（与 MySQL 一致），反引号可用。
    assert!(matches!(parse("SELECT day_hour FROM t"), Err(ParseError::Syntax { .. })));
    assert_roundtrip("SELECT `day_hour` FROM t");
    // 简单单位是非保留字：仍可裸写作列名。
    assert_roundtrip("SELECT day, second, minute FROM t");
}

#[test]
fn hand_written_ast_unparse_for_new_ops() {
    // 手写 AST：位运算 / 移位 / IntDiv / TimeUnitExpr 的 canonical 渲染与
    // 优先级括号（右子同级必须括号化才能保结构）。
    let field = |expr: Expr| ParseTree {
        stmts: vec![Statement::Select(Box::new(SelectStmt {
            fields: FieldList {
                fields: vec![SelectField {
                    offset: 0,
                    wild_card: None,
                    expr: Some(expr),
                    as_name: String::new(),
                    text: String::new(),
                }],
            },
            ..Default::default()
        }))],
    };
    let bin = |op: Op, l: Expr, r: Expr| {
        Expr::BinaryOperationExpr(BinaryOperationExpr { op, l: Box::new(l), r: Box::new(r), offset: 0 })
    };
    let c = |n: &str| col(n, 0);

    assert_eq!(unparse(&field(bin(Op::Or, c("a"), c("b")))), "SELECT a | b");
    assert_eq!(unparse(&field(bin(Op::And, c("a"), c("b")))), "SELECT a & b");
    assert_eq!(unparse(&field(bin(Op::Xor, c("a"), c("b")))), "SELECT a ^ b");
    assert_eq!(unparse(&field(bin(Op::LeftShift, c("a"), int(1, 0)))), "SELECT a << 1");
    assert_eq!(unparse(&field(bin(Op::RightShift, c("a"), int(1, 0)))), "SELECT a >> 1");
    assert_eq!(unparse(&field(bin(Op::IntDiv, c("a"), c("b")))), "SELECT a DIV b");
    // `(a | b) & c`：左子优先级更低必须括号化。
    assert_eq!(
        unparse(&field(bin(Op::And, bin(Op::Or, c("a"), c("b")), c("c")))),
        "SELECT (a | b) & c"
    );
    // `a & (b | c)`：右子同/更高层也要括号（右子 `<=` 规则）。
    assert_eq!(
        unparse(&field(bin(Op::And, c("a"), bin(Op::Or, c("b"), c("c"))))),
        "SELECT a & (b | c)"
    );
    // 一元 `~` 与位运算组合。
    assert_eq!(
        unparse(&field(bin(
            Op::Or,
            Expr::UnaryOperationExpr(UnaryOperationExpr { op: Op::BitNeg, v: Box::new(c("a")), offset: 0 }),
            c("b")
        ))),
        "SELECT ~a | b"
    );
    // DATE_ADD 手写 AST → INTERVAL 拼写；数量为算术时按原子加括号。
    let dadd = |amount: Expr| {
        Expr::FuncCallExpr(FuncCallExpr {
            tp: FuncCallExprType::Generic,
            schema: String::new(),
            fn_name: "DATE_ADD".into(),
            args: vec![c("d"), amount, Expr::TimeUnitExpr(TimeUnitExpr { unit: TimeUnit::Day })],
            offset: 0,
        })
    };
    assert_eq!(unparse(&field(dadd(int(1, 0)))), "SELECT d + INTERVAL 1 DAY");
    assert_eq!(
        unparse(&field(dadd(bin(Op::Plus, int(1, 0), int(2, 0))))),
        "SELECT d + INTERVAL 1 + 2 DAY"
    );
    let dsub = Expr::FuncCallExpr(FuncCallExpr {
        tp: FuncCallExprType::Generic,
        schema: String::new(),
        fn_name: "DATE_SUB".into(),
        args: vec![c("d"), int(1, 0), Expr::TimeUnitExpr(TimeUnitExpr { unit: TimeUnit::YearMonth })],
        offset: 0,
    });
    assert_eq!(unparse(&field(dsub)), "SELECT d - INTERVAL 1 YEAR_MONTH");
}
