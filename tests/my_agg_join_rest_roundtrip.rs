//! MySQL 聚合/窗口剩余 + JOIN 剩余片 golden：
//! - 聚合剩余：`BIT_AND/BIT_OR/BIT_XOR`（含 `ALL` 与 `OVER`）、
//!   `STDDEV_POP/STDDEV_SAMP/VAR_POP/VAR_SAMP`（含 `DISTINCT` 与 `OVER`）；
//!   `STDDEV(a)`/`VARIANCE(a)` 保持普通函数路径（上游 parser.y 的 `SumExpr`
//!   族没有这两个臂——parse 级即普通函数调用，不走聚合）。
//! - 窗口帧剩余：`INTERVAL <expr> <unit> PRECEDING/FOLLOWING` 边界
//!   （`FrameBound.unit = TimeUnit`）；`?` 参数边界仍显式拒绝（`?` 未词法化）。
//! - JOIN 剩余：派生表无别名（上游 `TableAsNameOpt` 可选，AST `as_name=""`，
//!   canonical 无别名形态）；`LATERAL` 派生表/表函数/普通函数 `FILTER`
//!   保持精确显式拒绝（上游 parser.y 无对应产生式）。
//!
//! 断言 canonical unparse 与 `parse -> unparse -> parse` 的 ParseTree（含字节
//! offset）同构；非 canonical 输入只要求“规范化后是不动点”。负例覆盖
//! 仍显式拒绝/报语法错误的形态与 span。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（聚合/窗口剩余 + JOIN 剩余片）。

use dendro_parse::dialect::my::ast::{
    AggregateFuncExpr, Expr, FrameBoundType, FrameType, FuncCallExpr, FuncCallExprType, Op,
    ParseTree, ResultSetNode, SelectStmt, Statement, TableSource, TimeUnit, Value,
    WindowFuncExpr,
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

fn field_expr(tree: &ParseTree) -> &Expr {
    let sel = only_select(tree);
    sel.fields.fields[0].expr.as_ref().expect("field expression")
}

fn aggregate(e: &Expr) -> &AggregateFuncExpr {
    match e {
        Expr::AggregateFuncExpr(a) => a,
        other => panic!("expected AggregateFuncExpr, got {other:?}"),
    }
}

fn window(e: &Expr) -> &WindowFuncExpr {
    match e {
        Expr::WindowFuncExpr(w) => w,
        other => panic!("expected WindowFuncExpr, got {other:?}"),
    }
}

fn func_call(e: &Expr) -> &FuncCallExpr {
    match e {
        Expr::FuncCallExpr(f) => f,
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
}

fn column_name(e: &Expr) -> &str {
    match e {
        Expr::ColumnNameExpr(c) => c.name.name.as_str(),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

/// 单表 FROM 的第一个 TableSource。
fn first_table_source(tree: &ParseTree) -> &TableSource {
    let sel = only_select(tree);
    let from = sel.from.as_ref().expect("FROM clause");
    match from.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => ts,
        other => panic!("expected TableSource, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 ParseTree 同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch for {canonical:?}");
    let b = parse_ok(&text);
    assert_eq!(a, b, "ParseTree changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：unparse 输出是不动点；返回 canonical 文本。
fn assert_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical ParseTree unstable for {sql:?}");
    text
}

fn syntax_error(sql: &str) -> (usize, usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => (span.start.offset, span.end.offset),
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

fn unsupported(sql: &str) -> (String, usize, usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production, span }) => {
            (production, span.start.offset, span.end.offset)
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

#[test]
fn canonical_bit_aggregates_roundtrip() {
    for sql in [
        "SELECT BIT_AND(a) FROM t",
        "SELECT BIT_OR(a) FROM t",
        "SELECT BIT_XOR(a) FROM t",
        "SELECT BIT_AND(a), BIT_OR(b), BIT_XOR(c) FROM t",
        // 窗口形态（上游两分支：无 OVER → AggregateFuncExpr，有 OVER →
        // WindowFuncExpr；位聚合没有 DISTINCT 修饰备选）。
        "SELECT BIT_AND(a) OVER (ORDER BY b) FROM t",
        "SELECT BIT_OR(a) OVER (PARTITION BY b ORDER BY c) FROM t",
        "SELECT BIT_XOR(a) OVER w FROM t WINDOW w AS (ORDER BY b)",
        "SELECT BIT_AND(a) OVER (ORDER BY b ROWS BETWEEN 1 PRECEDING AND 2 FOLLOWING) FROM t",
    ] {
        assert_roundtrip(sql);
    }
    // `BETWEEN … AND CURRENT ROW` 与单边界同 AST，canonical 规范化为单边界。
    let text = assert_stable(
        "SELECT BIT_AND(a) OVER (ORDER BY b ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t",
    );
    assert_eq!(text, "SELECT BIT_AND(a) OVER (ORDER BY b ROWS 1 PRECEDING) FROM t");
}

#[test]
fn canonical_stddev_var_roundtrip() {
    for sql in [
        "SELECT STDDEV_POP(a) FROM t",
        "SELECT STDDEV_SAMP(a) FROM t",
        "SELECT VAR_POP(a) FROM t",
        "SELECT VAR_SAMP(a) FROM t",
        // 窗口形态。
        "SELECT STDDEV_POP(a) OVER (ORDER BY b) FROM t",
        "SELECT VAR_SAMP(a) OVER (PARTITION BY b) FROM t",
    ] {
        assert_roundtrip(sql);
    }
    // `ALL` 与无修饰同构（canonical 去掉 ALL；MySQL 26.10 接受 ALL）。
    let text = assert_stable("SELECT STDDEV_POP(ALL a) FROM t");
    assert_eq!(text, "SELECT STDDEV_POP(a) FROM t");
    let text = assert_stable("SELECT VAR_SAMP(ALL a) FROM t");
    assert_eq!(text, "SELECT VAR_SAMP(a) FROM t");
}

#[test]
fn bit_aggregate_ast_shapes() {
    // BIT_AND(a)：AggregateFuncExpr{f:"bit_and", distinct:false}（canonical
    // 小写名与 TiDB ast.AggFuncBitAnd 常量同义）。
    let t = parse_ok("SELECT BIT_AND(a) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "bit_and");
    assert!(!a.distinct);
    assert_eq!(a.order, None);
    assert!(a.filter.is_none());
    assert_eq!(column_name(&a.args[0]), "a");
    assert_eq!(a.offset, 7);

    // BIT_AND(ALL a) 与无修饰同构（ALL 不进 AST），canonical 去掉 ALL。
    let text = assert_stable("SELECT BIT_AND(ALL a) FROM t");
    assert_eq!(text, "SELECT BIT_AND(a) FROM t");
    let text = assert_stable("SELECT BIT_XOR(ALL b) FROM t");
    assert_eq!(text, "SELECT BIT_XOR(b) FROM t");

    // 窗口形态：WindowFuncExpr{name:"bit_xor", distinct:false}。
    let t = parse_ok("SELECT BIT_XOR(a) OVER (ORDER BY b) FROM t");
    let w = window(field_expr(&t));
    assert_eq!(w.name, "bit_xor");
    assert!(!w.distinct);
    assert_eq!(column_name(&w.args[0]), "a");
    assert_eq!(w.offset, 7);

    // 名称大小写不敏感：`bit_and(a)` 与 `BIT_AND(a)` 同 AST（位置除外）。
    let t = parse_ok("SELECT bit_and(a) FROM t");
    assert_eq!(aggregate(field_expr(&t)).f, "bit_and");
}

#[test]
fn stddev_var_ast_shapes() {
    // STDDEV_POP：AggregateFuncExpr{f:"stddev_pop"}（上游动作显式写
    // ast.AggFuncStddevPop；本片同值）。
    let t = parse_ok("SELECT STDDEV_POP(a) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "stddev_pop");
    assert!(!a.distinct);
    assert_eq!(column_name(&a.args[0]), "a");
    assert_eq!(a.offset, 7);

    let t = parse_ok("SELECT STDDEV_SAMP(a) FROM t");
    assert_eq!(aggregate(field_expr(&t)).f, "stddev_samp");
    let t = parse_ok("SELECT VAR_POP(a) FROM t");
    assert_eq!(aggregate(field_expr(&t)).f, "var_pop");
    let t = parse_ok("SELECT VAR_SAMP(a) FROM t");
    assert_eq!(aggregate(field_expr(&t)).f, "var_samp");

    // 片 37 MySQL 对齐：MySQL 26.10 的方差族聚合不接受 DISTINCT（1064；
    // Syntax span = DISTINCT）；`ALL`/无修饰仍接受。
    for (sql, sp) in [
        ("SELECT STDDEV_POP(DISTINCT a) FROM t", (18, 26)),
        ("SELECT STDDEV_SAMP(DISTINCT a) FROM t", (19, 27)),
        ("SELECT VAR_POP(DISTINCT a) FROM t", (15, 23)),
        ("SELECT VAR_SAMP(DISTINCT a) FROM t", (16, 24)),
        ("SELECT STDDEV_SAMP(DISTINCT a) OVER (ORDER BY b) FROM t", (19, 27)),
    ] {
        assert_eq!(syntax_error(sql), sp, "wrong span for {sql:?}");
    }

    // STDDEV(a) / VARIANCE(a)：上游 parser.y 的 SumExpr 族没有这两个臂
    // （grep 证明），parse 级是普通函数调用（FunctionCallGeneric）——
    // 本片不私自改成聚合，保留词法原文拼写。
    let t = parse_ok("SELECT STDDEV(a) FROM t");
    let f = func_call(field_expr(&t));
    assert_eq!(f.tp, FuncCallExprType::Generic);
    assert_eq!(f.fn_name, "STDDEV");
    assert_eq!(f.args.len(), 1);
    let t = parse_ok("SELECT VARIANCE(a) FROM t");
    let f = func_call(field_expr(&t));
    assert_eq!(f.tp, FuncCallExprType::Generic);
    assert_eq!(f.fn_name, "VARIANCE");
    // canonical 稳定（拼写保留）。
    assert_roundtrip("SELECT STDDEV(a) FROM t");
    assert_roundtrip("SELECT VARIANCE(a) FROM t");
}

#[test]
fn bare_aggregate_names_are_identifiers() {
    // 非 `(` 位置：BIT_AND/STDDEV_POP 等仍是普通标识符（上游 UnReservedKeyword
    // → Identifier 同义；lexer 只在紧跟 `(` 时产出 builtin* token）。
    let t = parse_ok("SELECT bit_and, bitor FROM t");
    let sel = only_select(&t);
    assert_eq!(sel.fields.fields.len(), 2);
    assert_eq!(column_name(sel.fields.fields[0].expr.as_ref().unwrap()), "bit_and");
    assert_eq!(column_name(sel.fields.fields[1].expr.as_ref().unwrap()), "bitor");
    // canonical 对上下文关键字聚合名反引号化（同 COUNT 约定）；`bitor`
    // 不是任何词位（BIT_OR 才是），保持裸写。
    let text = assert_stable("SELECT bit_and, bitor FROM t");
    assert_eq!(text, "SELECT `bit_and`, bitor FROM t");

    let text = assert_stable("SELECT stddev_pop FROM t");
    assert_eq!(text, "SELECT `stddev_pop` FROM t");
}

#[test]
fn canonical_interval_frame_bounds_roundtrip() {
    for sql in [
        // 单边界（隐含终点 CURRENT ROW；单边界只允许 PRECEDING/CURRENT ROW，
        // 与上游 `WindowFrameExtent: WindowFrameStart` 一致）。
        "SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 DAY PRECEDING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b RANGE INTERVAL 2 HOUR PRECEDING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b GROUPS INTERVAL '3' MONTH PRECEDING) FROM t",
        // BETWEEN + INTERVAL/FOLLOWING 组合。
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND INTERVAL 1 DAY FOLLOWING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN INTERVAL 1 DAY PRECEDING AND INTERVAL 2 DAY FOLLOWING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN CURRENT ROW AND INTERVAL 5 MINUTE FOLLOWING) FROM t",
        // 复合单位原拼写。
        "SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 YEAR_MONTH PRECEDING) FROM t",
        // 数量是完整 Expression。
        "SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 + 2 HOUR PRECEDING) FROM t",
        // 与帧边界无关的既有形态不受影响。
        "SELECT STDDEV_POP(a) OVER (ROWS INTERVAL 1 DAY PRECEDING) FROM t",
    ] {
        assert_roundtrip(sql);
    }
    // `BETWEEN … AND CURRENT ROW` 与单边界同 AST，canonical 规范化为单边界。
    let text = assert_stable(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN INTERVAL 1 YEAR_MONTH PRECEDING AND CURRENT ROW) FROM t",
    );
    assert_eq!(
        text,
        "SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 YEAR_MONTH PRECEDING) FROM t"
    );
    // SQL_TSI_* 拼写折叠为基础单位（与日期算术同口径；adapted TimeUnit =
    // TimestampUnit + 复合单位，SQL_TSI_* 在 TimestampUnit 节）——非
    // canonical 输入。
    let text = assert_stable(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND INTERVAL 1 SQL_TSI_YEAR FOLLOWING) FROM t",
    );
    assert_eq!(
        text,
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND INTERVAL 1 YEAR FOLLOWING) FROM t"
    );
}

#[test]
fn interval_frame_ast_shapes() {
    // FrameBound{unit: Some(Day), expr: Int(1)}，单边界终点 CURRENT ROW。
    let t = parse_ok("SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 DAY PRECEDING) FROM t");
    let w = window(field_expr(&t));
    let f = w.spec.frame.as_ref().expect("frame");
    assert_eq!(f.type_, FrameType::Rows);
    assert_eq!(f.extent.start.type_, FrameBoundType::Preceding);
    assert!(!f.extent.start.unbounded);
    assert_eq!(f.extent.start.unit, Some(TimeUnit::Day));
    match f.extent.start.expr.as_deref().expect("interval expr") {
        Expr::ValueExpr(v) => assert_eq!(v.value, Value::Int(1)),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
    assert_eq!(f.extent.start.offset, 36);
    assert_eq!(f.extent.end.type_, FrameBoundType::CurrentRow);

    // BETWEEN + FOLLOWING + 复合单位。
    let t = parse_ok(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN INTERVAL 1 YEAR_MONTH PRECEDING AND INTERVAL 2 HOUR FOLLOWING) FROM t",
    );
    let w = window(field_expr(&t));
    let f = w.spec.frame.as_ref().expect("frame");
    assert_eq!(f.extent.start.unit, Some(TimeUnit::YearMonth));
    assert_eq!(f.extent.end.type_, FrameBoundType::Following);
    assert_eq!(f.extent.end.unit, Some(TimeUnit::Hour));

    // 数量是完整 Expression（1 + 2 整体进 AST，与日期算术同口径）。
    let t = parse_ok("SELECT SUM(a) OVER (ORDER BY b ROWS INTERVAL 1 + 2 HOUR PRECEDING) FROM t");
    let w = window(field_expr(&t));
    let f = w.spec.frame.as_ref().expect("frame");
    match f.extent.start.expr.as_deref().expect("interval expr") {
        Expr::BinaryOperationExpr(b) => assert_eq!(b.op, Op::Plus),
        other => panic!("expected Plus, got {other:?}"),
    }

    // SQL_TSI_YEAR 折叠为 Year（canonical 输出 YEAR）。
    let text = assert_stable(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND INTERVAL 1 SQL_TSI_YEAR FOLLOWING) FROM t",
    );
    assert_eq!(
        text,
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND INTERVAL 1 YEAR FOLLOWING) FROM t"
    );
}

#[test]
fn derived_table_without_alias() {
    // 上游 TableAsNameOpt 可选：无别名派生表进入 AST（as_name 为空串），
    // canonical 保持无别名形态（再解析同构）。
    let t = parse_ok("SELECT * FROM (SELECT 1)");
    let ts = first_table_source(&t);
    assert_eq!(ts.as_name, "");
    assert_eq!(ts.offset, 14);
    match ts.source.as_ref() {
        ResultSetNode::Select(sel) => {
            assert_eq!(sel.fields.fields.len(), 1);
            assert!(!sel.is_in_braces, "braces belong to the TableSource parens, not the inner SelectStmt");
        }
        other => panic!("expected Select source, got {other:?}"),
    }
    assert_roundtrip("SELECT * FROM (SELECT 1)");

    // AS 别名仍直译（既有行为不变）。
    assert_roundtrip("SELECT * FROM (SELECT 1) AS d");

    // JOIN 内的无别名派生表（外层 Join 的 right 是派生表 TableSource）。
    assert_roundtrip("SELECT * FROM t1 JOIN (SELECT 1) ON TRUE");
    let t = parse_ok("SELECT * FROM t1 JOIN (SELECT 1) ON TRUE");
    let sel = only_select(&t);
    let from = sel.from.as_ref().expect("FROM");
    match from.table_refs.right.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.as_name, "");
            assert_eq!(ts.offset, 22);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }

    // 逗号表清单内的无别名派生表。
    assert_roundtrip("SELECT * FROM (SELECT 1), t2");

    // 无别名 + 集合运算派生表。
    assert_roundtrip("SELECT * FROM ((SELECT 1) UNION (SELECT 2))");
}

#[test]
fn kept_rejects_lateral_table_func_filter() {
    // LATERAL 派生表：TiDB v8.5 parser.y 无 LATERAL 产生式（含 hint 语法），
    // 上游直接语法错误；本片保留精确的显式拒绝（消息不变）。
    let (p, s, e) = unsupported("SELECT * FROM LATERAL (SELECT 1) d");
    assert_eq!(p, "LATERAL derived table");
    assert_eq!((s, e), (14, 21));
    let (p, _, _) = unsupported("SELECT * FROM t1 JOIN LATERAL (SELECT 1) d ON TRUE");
    assert_eq!(p, "LATERAL derived table");

    // 表函数：TiDB v8.5 parser.y 无 TableFunc/JSON_TABLE 产生式。
    let (p, s, e) = unsupported("SELECT * FROM f()");
    assert_eq!(p, "table function in FROM");
    assert_eq!((s, e), (14, 15));
    let (p, _, _) = unsupported("SELECT * FROM f(a, b)");
    assert_eq!(p, "table function in FROM");

    // 普通函数 FILTER (WHERE …)：TiDB/MySQL 语法无该产生式（聚合 FILTER
    // 已直译）；消息保持精确，span 取臂首（函数调用 `foo(a)`）。
    let (p, s, e) = unsupported("SELECT foo(a) FILTER (WHERE a > 0)");
    assert_eq!(p, "function call FILTER clause");
    assert_eq!((s, e), (7, 13));

    // GROUP_CONCAT(… ORDER BY …) OVER：上游窗口路径会丢聚合内 ORDER BY，
    // 保持显式拒绝（不静默）。
    let (p, _, _) = unsupported("SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t");
    assert_eq!(p, "GROUP_CONCAT ... OVER");

    // 裸 `filter` / `lateral` 列名不受影响。
    assert_roundtrip("SELECT `filter`(a) IS NOT NULL");
    let t = parse_ok("SELECT `lateral` FROM t");
    assert_eq!(column_name(field_expr(&t)), "lateral");
}

#[test]
fn frame_and_arity_syntax_boundaries() {
    // 位聚合没有 DISTINCT 修饰备选（语法无该产生式 → Syntax；span = DISTINCT）。
    let (s, e) = syntax_error("SELECT BIT_AND(DISTINCT a) FROM t");
    assert_eq!((s, e), (15, 23));

    // 位聚合不接受多实参（span = 超出的 ','）。
    let (s, e) = syntax_error("SELECT BIT_AND(a, b) FROM t");
    assert_eq!((s, e), (16, 17));

    // 帧参数 `?`：DDL 剩余片起 `paramMarker` 词法化并直译为
    // `ParamMarkerExpr`（`FrameBound.Expr`），不再是语法错误——正例见
    // `my_dml_ddl_rest_roundtrip.rs` 的 `param_marker_frame_bound`。

    // 帧单边界不允许 FOLLOWING（WindowFrameStart 只有 PRECEDING/CURRENT ROW；
    // FOLLOWING 需要 BETWEEN——上游同形）。
    let (s, e) = syntax_error("SELECT SUM(a) OVER (ROWS 1 FOLLOWING) FROM t");
    assert_eq!((s, e), (27, 36));

    // 帧缺终点（WindowFrameBetween 必须有 AND <bound>）。
    let (s, e) = syntax_error("SELECT SUM(a) OVER (ROWS BETWEEN INTERVAL 1 DAY PRECEDING) FROM t");
    assert_eq!((s, e), (57, 58));

    // STDDEV_POP 只接受单实参（span = 超出的 ','）。
    let (s, e) = syntax_error("SELECT STDDEV_POP(a, b) FROM t");
    assert_eq!((s, e), (19, 20));

    // 帧的 INTERVAL 数量缺失：`DAY` 被当成列名 Expression，PRECEDING 处报错。
    let (s, e) = syntax_error("SELECT SUM(a) OVER (ROWS INTERVAL DAY PRECEDING) FROM t");
    assert_eq!((s, e), (38, 47));
}
