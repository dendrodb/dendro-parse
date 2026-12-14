//! PP10b 第二十四片 golden：函数 / 过程 / 聚合 / 操作符 / CAST / TRANSFORM（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE [OR REPLACE] FUNCTION|PROCEDURE` ×4（普通 RETURNS、`RETURNS TABLE`
//!   含 `mergeTableFuncParameters` / `TableFuncTypeName`、无 RETURNS、`PROCEDURE`）
//!   + `func_args_with_defaults` / `func_arg` ×5 / `arg_class` ×5 / `func_return` /
//!   `func_type` ×3（含 `SETOF` 与 `t.col%TYPE`）+ `createfunc_opt_item` ×5 +
//!   `common_func_opt_item` ×17 + `FunctionSetResetClause` ×2 + `func_as` ×2；
//! - SQL 标准函数体（`opt_routine_body` / `routine_body_stmt_list` / `ReturnStmt`）
//!   按上游真解析：`RETURN a_expr` → `ReturnStmt`，`BEGIN ATOMIC … END` →
//!   单元素外层列表 `Node::List([Node::List(stmts)])`（区分空复合体与无体）；
//!   字符串体（`LANGUAGE plpgsql` / `sql` / `c`）保留原文不解析（PA8 讨论项 2）；
//! - `ALTER FUNCTION|PROCEDURE|ROUTINE` ×3 + `alterfunc_opt_list`；
//! - `DROP FUNCTION|PROCEDURE|ROUTINE` ×6（`RemoveFuncStmt` → `DropStmt`，
//!   `ObjectWithArgs` 含 `extractArgTypes` 与省略参数括号形态）；
//! - `CREATE [OR REPLACE] AGGREGATE` 新语法（`DefineStmt` + `aggr_args` ×4 含
//!   `(*)` / ordered-set / `makeOrderedSetArgs` VARIADIC 折叠 + `definition`）与
//!   旧语法（`old_aggr_definition`）+ `DROP AGGREGATE` ×2（`RemoveAggrStmt`）；
//! - `CREATE OPERATOR`（`DefineStmt` 变体）+ `ALTER OPERATOR … SET (…)`
//!   （`AlterOperatorStmt` + `operator_def_*`）+ `DROP OPERATOR` ×2（`RemoveOperStmt`
//!   + `oper_argtypes` ×4 含 unary `NONE` 与单参数 `missing argument` 校验）；
//! - `CREATE CAST` ×3 + `cast_context` ×3 + `DROP CAST`（`DropStmt`）；
//! - `CREATE [OR REPLACE] TRANSFORM` + `transform_element_list` ×4 +
//!   `transform_type_list` ×2 + `DROP TRANSFORM`（`DropStmt`）。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入断言；
//! 非 canonical 输入（`IN OUT`、`x IN INTEGER`、`= default`、`RETURNS NULL ON
//! NULL INPUT`、`EXTERNAL SECURITY`、`RESTRICT`、`TO SQL, FROM SQL`、`$$...$$`
//! 等）单独断言 canonical 化文本。

use dendro_parse::pg::ast::{
    CoercionContext, DropBehavior, FunctionParameterMode, Node, ObjectType, ParseTree,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn stmt(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    &raw.stmt
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err(&format!("expected parse error for {src:?}"));
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax for {src:?}, got {other:?}"),
    }
}

/// canonical 输入的完整口径：`parse -> unparse` 逐字节一致，且
/// `parse -> unparse -> parse` 的 AST（含字节位置）同构、二次 unparse 不动点。
fn roundtrip_canonical(src: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(
        rendered, src,
        "canonical unparse mismatch for {src:?}: got {rendered:?}"
    );
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(second, first, "AST drift after roundtrip for {src:?}");
    assert_eq!(unparse(&second), rendered, "unparse not idempotent");
    first
}

/// 非 canonical 输入：断言 canonical 化输出文本，并验证输出文本是稳定不动点。
fn assert_canonical(src: &str, want: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(rendered, want, "canonical form for {src:?}");
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(unparse(&second), rendered, "canonical not idempotent");
    first
}

// ------------------------------------------------ CREATE FUNCTION / PROCEDURE

#[test]
fn create_function_basic_and_options() {
    let t = roundtrip_canonical("CREATE FUNCTION f() RETURNS INTEGER LANGUAGE sql AS 'SELECT 1'");
    let Node::CreateFunctionStmt(f) = stmt(&t) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(!f.is_procedure);
    assert!(!f.replace);
    assert_eq!(f.funcname, vec![Node::String("f".into())]);
    assert!(f.parameters.is_empty());
    assert!(f.return_type.is_some());
    assert_eq!(f.options.len(), 2);
    assert!(f.sql_body.is_empty());

    // 全选项矩阵 + OR REPLACE + 限定名 + 双串 func_as + SET/RESET + TRANSFORM + SUPPORT
    let t2 = roundtrip_canonical(
        "CREATE OR REPLACE FUNCTION myschema.add(a INTEGER, b INTEGER) RETURNS INTEGER LANGUAGE sql IMMUTABLE STRICT PARALLEL safe COST 10 ROWS 100 AS 'SELECT $1 + $2'",
    );
    let Node::CreateFunctionStmt(f2) = stmt(&t2) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(f2.replace);
    assert_eq!(
        f2.funcname,
        vec![Node::String("myschema".into()), Node::String("add".into())]
    );
    assert_eq!(f2.parameters.len(), 2);
    assert_eq!(f2.options.len(), 7);

    roundtrip_canonical(
        "CREATE FUNCTION c_fn(INTEGER) RETURNS INTEGER LANGUAGE c AS 'mylib', 'my_sym'",
    );
    roundtrip_canonical(
        "CREATE FUNCTION win_fn(INTEGER) RETURNS INTEGER LANGUAGE internal WINDOW LEAKPROOF SECURITY DEFINER AS 'win_impl'",
    );
    roundtrip_canonical(
        "CREATE FUNCTION opt_fn(INTEGER) RETURNS INTEGER LANGUAGE sql STABLE NOT LEAKPROOF CALLED ON NULL INPUT SECURITY INVOKER SUPPORT myschema.sup_fn TRANSFORM FOR TYPE hstore, FOR TYPE INTEGER SET search_path TO 'public' SET TIME ZONE DEFAULT RESET work_mem RESET ALL AS 'SELECT 1'",
    );
    roundtrip_canonical(
        "CREATE FUNCTION set_cur(INTEGER) RETURNS INTEGER LANGUAGE sql VOLATILE SET search_path FROM CURRENT AS 'SELECT 1'",
    );

    // PA8 讨论项 2：PL/pgSQL 美元引号体原文保留不解析，canonical 统一单引号串。
    let pl = assert_canonical(
        "CREATE FUNCTION pl_fn(x INTEGER) RETURNS INTEGER LANGUAGE plpgsql AS $$BEGIN RETURN x + 1; END;$$",
        "CREATE FUNCTION pl_fn(x INTEGER) RETURNS INTEGER LANGUAGE plpgsql AS 'BEGIN RETURN x + 1; END;'",
    );
    let Node::CreateFunctionStmt(fpl) = stmt(&pl) else {
        panic!("expected CreateFunctionStmt");
    };
    let Node::DefElem(as_opt) = &fpl.options[1] else {
        panic!("expected DefElem");
    };
    assert_eq!(as_opt.defname, "as");
    assert_eq!(
        as_opt.arg.as_ref(),
        &Node::List(vec![Node::String("BEGIN RETURN x + 1; END;".into())])
    );

    // 非 canonical 拼写归一：RETURNS NULL ON NULL INPUT → STRICT、EXTERNAL SECURITY → SECURITY
    assert_canonical(
        "CREATE FUNCTION norm_opts() RETURNS INTEGER LANGUAGE 'sql' RETURNS NULL ON NULL INPUT EXTERNAL SECURITY DEFINER AS 'SELECT 1'",
        "CREATE FUNCTION norm_opts() RETURNS INTEGER LANGUAGE sql STRICT SECURITY DEFINER AS 'SELECT 1'",
    );
    assert_canonical(
        "CREATE FUNCTION norm_inv() RETURNS INTEGER LANGUAGE sql EXTERNAL SECURITY INVOKER AS 'SELECT 1'",
        "CREATE FUNCTION norm_inv() RETURNS INTEGER LANGUAGE sql SECURITY INVOKER AS 'SELECT 1'",
    );
}

#[test]
fn create_function_params_modes_defaults_and_returns() {
    let t = roundtrip_canonical(
        "CREATE FUNCTION p_all(IN a INTEGER, OUT b TEXT, INOUT c BIGINT, VARIADIC d INTEGER[]) LANGUAGE sql AS 'SELECT 1'",
    );
    let Node::CreateFunctionStmt(f) = stmt(&t) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(f.return_type.is_none());
    let modes: Vec<FunctionParameterMode> = f
        .parameters
        .iter()
        .map(|n| match n {
            Node::FunctionParameter(fp) => fp.mode,
            other => panic!("expected FunctionParameter, got {other:?}"),
        })
        .collect();
    assert_eq!(
        modes,
        vec![
            FunctionParameterMode::In,
            FunctionParameterMode::Out,
            FunctionParameterMode::InOut,
            FunctionParameterMode::Variadic,
        ]
    );

    // 默认值（DEFAULT 与 = 同 AST）+ 无名参数 + Oracle 参数顺序（name mode type）
    roundtrip_canonical(
        "CREATE FUNCTION defs(a INTEGER DEFAULT 1, b TEXT DEFAULT 'hi') RETURNS INTEGER LANGUAGE sql AS 'SELECT 1'",
    );
    assert_canonical(
        "CREATE FUNCTION defs2(a IN INTEGER = 1, IN OUT b TEXT) RETURNS INTEGER LANGUAGE sql AS 'SELECT 1'",
        "CREATE FUNCTION defs2(IN a INTEGER DEFAULT 1, INOUT b TEXT) RETURNS INTEGER LANGUAGE sql AS 'SELECT 1'",
    );
    roundtrip_canonical(
        "CREATE FUNCTION unnamed(IN INTEGER, OUT TEXT, VARIADIC BIGINT[]) LANGUAGE sql AS 'SELECT 1'",
    );

    // RETURNS TABLE：单列推导 SETOF 该列类型，多列推导 SETOF pg_catalog.record，location 锚在 TABLE。
    let t_one = roundtrip_canonical(
        "CREATE FUNCTION tbl1(x INTEGER) RETURNS TABLE (id INTEGER) LANGUAGE sql AS 'SELECT x'",
    );
    let Node::CreateFunctionStmt(f_one) = stmt(&t_one) else {
        panic!("expected CreateFunctionStmt");
    };
    assert_eq!(f_one.parameters.len(), 2);
    let rt1 = f_one.return_type.as_ref().expect("return_type");
    assert!(rt1.setof);
    assert_eq!(rt1.name_parts(), Some(vec!["pg_catalog", "int4"]));
    assert_eq!(rt1.location, 40); // "TABLE" offset

    let t_two = roundtrip_canonical(
        "CREATE FUNCTION tbl2(x INTEGER) RETURNS TABLE (id INTEGER, label TEXT) LANGUAGE sql AS 'SELECT x, ''a'''",
    );
    let Node::CreateFunctionStmt(f_two) = stmt(&t_two) else {
        panic!("expected CreateFunctionStmt");
    };
    let rt2 = f_two.return_type.as_ref().expect("return_type");
    assert!(rt2.setof);
    assert_eq!(rt2.name_parts(), Some(vec!["pg_catalog", "record"]));
    assert_eq!(rt2.location, 40);

    // SETOF 与 %TYPE（含 func_type 审计可达桩转正）
    let t_setof = roundtrip_canonical(
        "CREATE FUNCTION s1() RETURNS SETOF INTEGER LANGUAGE sql AS 'SELECT 1'",
    );
    let Node::CreateFunctionStmt(fs1) = stmt(&t_setof) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(fs1.return_type.as_ref().unwrap().setof);

    roundtrip_canonical(
        "CREATE FUNCTION s2() RETURNS SETOF INTEGER[] LANGUAGE sql AS 'SELECT ARRAY[1]'",
    );
    assert_canonical(
        "CREATE FUNCTION s3() RETURNS SETOF INTEGER ARRAY LANGUAGE sql AS 'SELECT ARRAY[1]'",
        "CREATE FUNCTION s3() RETURNS SETOF INTEGER[] LANGUAGE sql AS 'SELECT ARRAY[1]'",
    );
    assert_canonical(
        "CREATE FUNCTION s4() RETURNS SETOF INTEGER ARRAY[3] LANGUAGE sql AS 'SELECT ARRAY[1]'",
        "CREATE FUNCTION s4() RETURNS SETOF INTEGER[3] LANGUAGE sql AS 'SELECT ARRAY[1]'",
    );

    let t_pct = roundtrip_canonical(
        "CREATE FUNCTION p1(x mytab.mycol%TYPE) RETURNS SETOF s.mytab.mycol%TYPE LANGUAGE sql AS 'SELECT x'",
    );
    let Node::CreateFunctionStmt(fp1) = stmt(&t_pct) else {
        panic!("expected CreateFunctionStmt");
    };
    let Node::FunctionParameter(arg0) = &fp1.parameters[0] else {
        panic!("expected FunctionParameter");
    };
    assert!(arg0.arg_type.pct_type);
    assert!(!arg0.arg_type.setof);
    let rt_pct = fp1.return_type.as_ref().unwrap();
    assert!(rt_pct.pct_type);
    assert!(rt_pct.setof);
    assert_eq!(rt_pct.name_parts(), Some(vec!["s", "mytab", "mycol"]));
}

#[test]
fn create_function_sql_body_and_procedures() {
    // SQL 标准体 1：RETURN a_expr 真解析为 ReturnStmt
    let t1 = roundtrip_canonical(
        "CREATE FUNCTION add_sql(a INTEGER, b INTEGER) RETURNS INTEGER RETURN a + b",
    );
    let Node::CreateFunctionStmt(f1) = stmt(&t1) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(matches!(f1.sql_body.as_ref(), Node::ReturnStmt(_)));
    if let Node::ReturnStmt(r) = f1.sql_body.as_ref() {
        assert!(matches!(r.returnval.as_ref(), Node::AExpr(_)));
    }

    roundtrip_canonical(
        "CREATE FUNCTION add_sql_opt(a INTEGER, b INTEGER) RETURNS INTEGER LANGUAGE sql IMMUTABLE RETURN a + b",
    );

    // SQL 标准体 2：BEGIN ATOMIC ... END 严格镜像上游单元素外层列表 [[stmt1, stmt2]]
    let t2 = roundtrip_canonical(
        "CREATE FUNCTION body_multi(x INTEGER) RETURNS INTEGER BEGIN ATOMIC SELECT x; RETURN x + 1; END",
    );
    let Node::CreateFunctionStmt(f2) = stmt(&t2) else {
        panic!("expected CreateFunctionStmt");
    };
    let Node::List(outer) = f2.sql_body.as_ref() else {
        panic!("expected outer List, got {:?}", f2.sql_body);
    };
    assert_eq!(outer.len(), 1);
    let Node::List(inner) = &outer[0] else {
        panic!("expected inner List");
    };
    assert_eq!(inner.len(), 2);
    assert!(matches!(inner[0], Node::SelectStmt(_)));
    assert!(matches!(inner[1], Node::ReturnStmt(_)));

    // 空语句丢弃（与 stmtmulti 一致）
    assert_canonical(
        "CREATE FUNCTION body_semi() RETURNS INTEGER BEGIN ATOMIC ; SELECT 1;; RETURN 2; END",
        "CREATE FUNCTION body_semi() RETURNS INTEGER BEGIN ATOMIC SELECT 1; RETURN 2; END",
    );

    // 空复合体 BEGIN ATOMIC END → [[ ]]，与无体 Node::Empty 区分
    let t_empty = roundtrip_canonical("CREATE PROCEDURE p_empty() BEGIN ATOMIC END");
    let Node::CreateFunctionStmt(fe) = stmt(&t_empty) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(fe.is_procedure);
    assert_eq!(fe.sql_body.as_ref(), &Node::List(vec![Node::List(vec![])]));

    // PROCEDURE 携带 DML 复合体与字符串体
    roundtrip_canonical(
        "CREATE PROCEDURE p_dml(x INTEGER) BEGIN ATOMIC INSERT INTO t VALUES (x); UPDATE t SET a = x; END",
    );
    let t_proc = roundtrip_canonical(
        "CREATE OR REPLACE PROCEDURE myschema.p_str(a INTEGER DEFAULT 0, INOUT b TEXT DEFAULT 'x') LANGUAGE plpgsql SET search_path TO 'public' AS 'BEGIN NULL; END;'",
    );
    let Node::CreateFunctionStmt(fp) = stmt(&t_proc) else {
        panic!("expected CreateFunctionStmt");
    };
    assert!(fp.is_procedure);
    assert!(fp.replace);
    assert!(fp.return_type.is_none());
}

// ------------------------------------------ ALTER / DROP FUNCTION|PROCEDURE|ROUTINE

#[test]
fn alter_and_drop_function_procedure_routine() {
    let t = roundtrip_canonical(
        "ALTER FUNCTION f(INTEGER, TEXT) IMMUTABLE STRICT PARALLEL safe COST 50",
    );
    let Node::AlterFunctionStmt(af) = stmt(&t) else {
        panic!("expected AlterFunctionStmt");
    };
    assert_eq!(af.objtype, ObjectType::Function);
    assert!(!af.func.args_unspecified);
    assert_eq!(af.func.objargs.len(), 2);
    assert_eq!(af.func.objfuncargs.len(), 2);
    assert_eq!(af.actions.len(), 4);

    // 省略参数括号形态（单名 / 限定名 / type_func_name_keyword）
    let t_unspec = roundtrip_canonical("ALTER FUNCTION myschema.f SET search_path TO 'public'");
    let Node::AlterFunctionStmt(afu) = stmt(&t_unspec) else {
        panic!("expected AlterFunctionStmt");
    };
    assert!(afu.func.args_unspecified);
    assert!(afu.func.objargs.is_empty());

    roundtrip_canonical("ALTER PROCEDURE p(INTEGER) SET work_mem TO '4MB'");
    roundtrip_canonical("ALTER ROUTINE r(INTEGER) LEAKPROOF RESET work_mem");
    // RESTRICT 噪音词 canonical 省略
    assert_canonical(
        "ALTER ROUTINE r(INTEGER) LEAKPROOF RESTRICT",
        "ALTER ROUTINE r(INTEGER) LEAKPROOF",
    );
    // type_func_name_keyword 作为无参函数名（验证 .keyword 通道）
    roundtrip_canonical("ALTER FUNCTION verbose IMMUTABLE");

    // DROP FUNCTION / PROCEDURE / ROUTINE
    let td = roundtrip_canonical("DROP FUNCTION IF EXISTS f(OUT x INTEGER, y TEXT), s.g CASCADE");
    let Node::DropStmt(ds) = stmt(&td) else {
        panic!("expected DropStmt");
    };
    assert_eq!(ds.remove_type, ObjectType::Function);
    assert!(ds.missing_ok);
    assert_eq!(ds.behavior, DropBehavior::Cascade);
    assert_eq!(ds.objects.len(), 2);
    // extractArgTypes 排除 OUT 参数：objargs 只有 TEXT，objfuncargs 保留全部 2 个
    let Node::ObjectWithArgs(owa0) = &ds.objects[0] else {
        panic!("expected ObjectWithArgs");
    };
    assert_eq!(owa0.objargs.len(), 1);
    assert_eq!(owa0.objfuncargs.len(), 2);

    roundtrip_canonical("DROP FUNCTION f()");
    roundtrip_canonical("DROP FUNCTION verbose");
    roundtrip_canonical("DROP PROCEDURE p(INTEGER)");
    roundtrip_canonical("DROP PROCEDURE IF EXISTS s.p CASCADE");
    roundtrip_canonical("DROP ROUTINE IF EXISTS r1(INTEGER), r2");
    assert_canonical("DROP FUNCTION f RESTRICT", "DROP FUNCTION f");
}

// --------------------------------------------------- CREATE / DROP AGGREGATE

#[test]
fn create_and_drop_aggregate() {
    // 新式普通聚合
    let t1 = roundtrip_canonical(
        "CREATE AGGREGATE my_sum(INTEGER) (sfunc = int4pl, stype = INTEGER, initcond = '0', parallel = safe)",
    );
    let Node::DefineStmt(d1) = stmt(&t1) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(d1.kind, ObjectType::Aggregate);
    assert!(!d1.oldstyle);
    assert!(!d1.replace);
    assert_eq!(d1.args.len(), 2);
    assert_eq!(d1.definition.len(), 4);

    // 新式零参 (*)
    let t_star = roundtrip_canonical(
        "CREATE OR REPLACE AGGREGATE my_count(*) (sfunc = int8inc, stype = BIGINT)",
    );
    let Node::DefineStmt(ds) = stmt(&t_star) else {
        panic!("expected DefineStmt");
    };
    assert!(ds.replace);
    assert_eq!(ds.args[0], Node::List(vec![]));

    // 新式 ordered-set（无 direct args / 有 direct args / 重复 VARIADIC 折叠）
    roundtrip_canonical(
        "CREATE AGGREGATE my_mode(ORDER BY anyelement) (sfunc = ordered_set_transition, stype = internal, finalfunc = mode_final, hypothetical)",
    );
    roundtrip_canonical(
        "CREATE AGGREGATE my_pct(DOUBLE PRECISION ORDER BY DOUBLE PRECISION) (sfunc = ordered_set_transition, stype = internal, finalfunc = percentile_disc_final)",
    );
    let t_var = roundtrip_canonical(
        "CREATE AGGREGATE my_rank(INTEGER, VARIADIC \"any\" ORDER BY VARIADIC \"any\") (sfunc = ordered_set_transition_multi, stype = internal, finalfunc = rank_final, hypothetical)",
    );
    let Node::DefineStmt(dv) = stmt(&t_var) else {
        panic!("expected DefineStmt");
    };
    // makeOrderedSetArgs 折叠重复 VARIADIC 后 params.len() == ndirect == 2
    let Node::List(ref params) = dv.args[0] else {
        panic!("expected List");
    };
    assert_eq!(params.len(), 2);
    assert!(matches!(&dv.args[1], Node::AConst(c) if c.ival == 2));

    // 旧式（pre-8.2）语法
    let t_old = roundtrip_canonical(
        "CREATE AGGREGATE old_agg (basetype = INTEGER, sfunc = int4pl, stype = INTEGER, sortop = <, initcond = '0')",
    );
    let Node::DefineStmt(do1) = stmt(&t_old) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(do1.kind, ObjectType::Aggregate);
    assert!(do1.oldstyle);
    assert!(do1.args.is_empty());
    assert_eq!(do1.definition.len(), 5);

    // def_arg 的 reserved_keyword（any）与 Sconst 同为 Node::String，canonical 渲染串字面量（D-42）
    assert_canonical(
        "CREATE OR REPLACE AGGREGATE s.old_agg2 (basetype = any, sfunc = f1, stype = INTEGER)",
        "CREATE OR REPLACE AGGREGATE s.old_agg2 (basetype = 'any', sfunc = f1, stype = INTEGER)",
    );
    roundtrip_canonical(
        "CREATE OR REPLACE AGGREGATE s.old_agg2 (basetype = 'any', sfunc = f1, stype = INTEGER)",
    );

    // DROP AGGREGATE
    roundtrip_canonical("DROP AGGREGATE my_sum(INTEGER)");
    roundtrip_canonical(
        "DROP AGGREGATE IF EXISTS my_count(*), s.my_pct(DOUBLE PRECISION, DOUBLE PRECISION) CASCADE",
    );
    // ordered-set 签名在 ObjectWithArgs 中不含 ndirectargs，canonical 化为逗号列表
    assert_canonical(
        "DROP AGGREGATE my_pct(DOUBLE PRECISION ORDER BY DOUBLE PRECISION)",
        "DROP AGGREGATE my_pct(DOUBLE PRECISION, DOUBLE PRECISION)",
    );
}

// ------------------------------------------- CREATE / ALTER / DROP OPERATOR

#[test]
fn create_alter_drop_operator() {
    let t1 = roundtrip_canonical(
        "CREATE OPERATOR + (leftarg = INTEGER, rightarg = INTEGER, function = int4pl, commutator = +, negator = OPERATOR (pg_catalog.<>), hashes, merges)",
    );
    let Node::DefineStmt(d1) = stmt(&t1) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(d1.kind, ObjectType::Operator);
    assert_eq!(d1.defnames, vec![Node::String("+".into())]);
    assert_eq!(d1.definition.len(), 7);

    roundtrip_canonical("CREATE OPERATOR myschema.### (rightarg = INTEGER, function = my_neg)");

    // ALTER OPERATOR（含 = NONE、左/右一元、限定名）
    let t_alt = roundtrip_canonical(
        "ALTER OPERATOR myschema.+(INTEGER, INTEGER) SET (restrict = NONE, join = eqjoinsel, commutator = +)",
    );
    let Node::AlterOperatorStmt(ao) = stmt(&t_alt) else {
        panic!("expected AlterOperatorStmt");
    };
    assert_eq!(ao.opername.objargs.len(), 2);
    assert_eq!(ao.options.len(), 3);
    let Node::DefElem(opt0) = &ao.options[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(opt0.defname, "restrict");
    assert!(opt0.arg.is_empty());

    roundtrip_canonical("ALTER OPERATOR -(NONE, INTEGER) SET (restrict = NONE)");
    roundtrip_canonical("ALTER OPERATOR !(INTEGER, NONE) SET (join = NONE)");

    // DROP OPERATOR
    roundtrip_canonical("DROP OPERATOR +(INTEGER, INTEGER)");
    roundtrip_canonical(
        "DROP OPERATOR IF EXISTS -(NONE, INTEGER), myschema.!(INTEGER, NONE) CASCADE",
    );
}

// --------------------------------------------------------- CREATE / DROP CAST

#[test]
fn create_and_drop_cast() {
    let t1 = roundtrip_canonical(
        "CREATE CAST (INTEGER AS TEXT) WITH FUNCTION int4_to_text(INTEGER)",
    );
    let Node::CreateCastStmt(c1) = stmt(&t1) else {
        panic!("expected CreateCastStmt");
    };
    assert!(c1.func.is_some());
    assert!(!c1.inout);
    assert_eq!(c1.context, CoercionContext::Explicit);

    let t2 = roundtrip_canonical(
        "CREATE CAST (INTEGER AS BIGINT) WITH FUNCTION pg_catalog.int8(INTEGER) AS IMPLICIT",
    );
    let Node::CreateCastStmt(c2) = stmt(&t2) else {
        panic!("expected CreateCastStmt");
    };
    assert_eq!(c2.context, CoercionContext::Implicit);

    let t3 = roundtrip_canonical("CREATE CAST (TEXT AS VARCHAR) WITHOUT FUNCTION AS ASSIGNMENT");
    let Node::CreateCastStmt(c3) = stmt(&t3) else {
        panic!("expected CreateCastStmt");
    };
    assert!(c3.func.is_none());
    assert!(!c3.inout);
    assert_eq!(c3.context, CoercionContext::Assignment);

    let t4 = roundtrip_canonical("CREATE CAST (TEXT AS INTEGER) WITH INOUT");
    let Node::CreateCastStmt(c4) = stmt(&t4) else {
        panic!("expected CreateCastStmt");
    };
    assert!(c4.func.is_none());
    assert!(c4.inout);
    assert_eq!(c4.context, CoercionContext::Explicit);

    roundtrip_canonical("CREATE CAST (TEXT AS INTEGER) WITH INOUT AS ASSIGNMENT");

    // DROP CAST
    roundtrip_canonical("DROP CAST (INTEGER AS TEXT)");
    roundtrip_canonical("DROP CAST IF EXISTS (INTEGER AS BIGINT) CASCADE");
}

// ---------------------------------------------------- CREATE / DROP TRANSFORM

#[test]
fn create_and_drop_transform() {
    let t1 = roundtrip_canonical(
        "CREATE TRANSFORM FOR hstore LANGUAGE plpython3u (FROM SQL WITH FUNCTION hstore_to_plpython(internal), TO SQL WITH FUNCTION plpython_to_hstore(internal))",
    );
    let Node::CreateTransformStmt(ct) = stmt(&t1) else {
        panic!("expected CreateTransformStmt");
    };
    assert!(!ct.replace);
    assert_eq!(ct.lang, "plpython3u");
    assert!(ct.fromsql.is_some());
    assert!(ct.tosql.is_some());

    roundtrip_canonical(
        "CREATE OR REPLACE TRANSFORM FOR INTEGER LANGUAGE plperl (FROM SQL WITH FUNCTION f1(internal))",
    );
    roundtrip_canonical(
        "CREATE TRANSFORM FOR INTEGER LANGUAGE plperl (TO SQL WITH FUNCTION f2(internal))",
    );
    // TO SQL 在前与 FROM SQL 在前 AST 同构，canonical 归一为 FROM SQL 在前
    assert_canonical(
        "CREATE TRANSFORM FOR INTEGER LANGUAGE plperl (TO SQL WITH FUNCTION f2(internal), FROM SQL WITH FUNCTION f1(internal))",
        "CREATE TRANSFORM FOR INTEGER LANGUAGE plperl (FROM SQL WITH FUNCTION f1(internal), TO SQL WITH FUNCTION f2(internal))",
    );

    // DROP TRANSFORM
    roundtrip_canonical("DROP TRANSFORM FOR hstore LANGUAGE plpython3u");
    roundtrip_canonical("DROP TRANSFORM IF EXISTS FOR INTEGER LANGUAGE plperl CASCADE");
}

// ------------------------------------------------ 负例与保留拒绝面（带 span）

#[test]
fn negatives_and_kept_rejects_with_spans() {
    // 1. mergeTableFuncParameters 上游同文案错误：TABLE 函数禁止 OUT / INOUT 参数
    let (msg, s, e) = syntax_error(
        "CREATE FUNCTION f(OUT a INTEGER) RETURNS TABLE (b INTEGER) LANGUAGE sql AS 'SELECT 1'",
    );
    assert_eq!(msg, "OUT and INOUT arguments aren't allowed in TABLE functions");
    assert_eq!((s, e), (17, 32));

    // 2. aggr_arg 上游同文案错误：聚合禁止输出参数
    let (msg, s, e) =
        syntax_error("CREATE AGGREGATE bad_agg(OUT x INTEGER) (sfunc = f, stype = INTEGER)");
    assert_eq!(msg, "aggregates cannot have output arguments");
    assert_eq!((s, e), (25, 39));

    // 3. makeOrderedSetArgs 上游同文案错误：VARIADIC 直接参数须配单个同类型 VARIADIC 聚合参数
    let (msg, _, _) = syntax_error(
        "CREATE AGGREGATE bad_var(VARIADIC INTEGER ORDER BY TEXT) (sfunc = f, stype = INTEGER)",
    );
    assert_eq!(
        msg,
        "an ordered-set aggregate with a VARIADIC direct argument must have one VARIADIC aggregated argument of the same data type"
    );
    let (msg, _, _) = syntax_error(
        "CREATE AGGREGATE bad_var2(VARIADIC INTEGER ORDER BY VARIADIC TEXT) (sfunc = f, stype = INTEGER)",
    );
    assert_eq!(
        msg,
        "an ordered-set aggregate with a VARIADIC direct argument must have one VARIADIC aggregated argument of the same data type"
    );

    // 4. oper_argtypes 单参数形态：上游同文案 "missing argument" 锚在 ')'
    let (msg, s, e) = syntax_error("DROP OPERATOR +(INTEGER)");
    assert_eq!(msg, "missing argument");
    assert_eq!((s, e), (23, 24));

    let (msg, s, e) = syntax_error("ALTER OPERATOR +(INTEGER) SET (restrict = NONE)");
    assert_eq!(msg, "missing argument");
    assert_eq!((s, e), (24, 25));

    // 5. check_func_name 在 function_with_argtypes 拒绝下标
    let (msg, _, _) = syntax_error("DROP FUNCTION a[1]");
    assert_eq!(msg, "syntax error");

    // 6. DefineStmt 其余变体（TYPE / COLLATION / TEXT SEARCH）仍在 stmt: 门显式拒绝
    for sql in [
        "CREATE TYPE mytype AS (a INTEGER)",
        "CREATE TYPE myenum AS ENUM ('a', 'b')",
        "CREATE TYPE myrange AS RANGE (subtype = INTEGER)",
        "CREATE TYPE myshell",
        "CREATE COLLATION c1 (locale = 'C')",
        "CREATE TEXT SEARCH PARSER p1 (start = f1)",
    ] {
        let (msg, s, e) = syntax_error(sql);
        assert_eq!(msg, "CREATE TYPE/COLLATION/TEXT SEARCH is not supported", "for {sql}");
        assert_eq!((s, e), (0, sql.len()), "span for {sql}");
    }

    // 7. 邻近未译语句仍在 stmt: 门显式拒绝
    let (msg, s, e) = syntax_error("CREATE LANGUAGE plfoo");
    assert_eq!(msg, "CREATE LANGUAGE is not supported");
    assert_eq!((s, e), (0, 21));

    // 8. BEGIN ATOMIC 内部遇到未译语句响亮拒绝（不静默吞掉）
    let (msg, _, _) = syntax_error(
        "CREATE FUNCTION bad_body() RETURNS INTEGER BEGIN ATOMIC CREATE TRIGGER t BEFORE INSERT ON u EXECUTE FUNCTION g(); END",
    );
    assert_eq!(msg, "CREATE TRIGGER is not supported");

    // 9. 残缺语法错误带准确 span
    let (msg, s, e) = syntax_error("CREATE FUNCTION f(");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (17, 18));

    let (msg, _, _) = syntax_error("ALTER FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("CREATE CAST (INTEGER AS TEXT)");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("CREATE TRANSFORM FOR INTEGER LANGUAGE plperl ()");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

#[test]
fn multi_statement_mix() {
    let sql = "CREATE FUNCTION f(a INTEGER) RETURNS INTEGER RETURN a + 1; ALTER FUNCTION f(INTEGER) IMMUTABLE; CREATE CAST (INTEGER AS TEXT) WITH INOUT; DROP FUNCTION f(INTEGER)";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 4);
}

#[test]
fn union_and_node_sizes_unchanged() {
    assert_eq!(
        std::mem::size_of::<dendro_parse::pg::ast::CoreYySType>(),
        1352,
        "CoreYySType must stay at 1,352 bytes (D-42: no new union members)"
    );
    assert_eq!(
        std::mem::size_of::<Node>(),
        216,
        "Node must stay at 216 bytes (all new AST variants boxed)"
    );
}

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|array|func PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "array" => {
            let mut s = String::from("SELECT ");
            for _ in 0..30 {
                s.push_str("ARRAY[");
            }
            s.push('1');
            for _ in 0..30 {
                s.push(']');
            }
            s
        }
        "func" => {
            let mut s = String::from("CREATE OR REPLACE FUNCTION big_fn(");
            for i in 0..20 {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&format!("p{i} INTEGER DEFAULT {i}"));
            }
            s.push_str(") RETURNS INTEGER LANGUAGE sql IMMUTABLE STRICT PARALLEL safe COST 100 SECURITY DEFINER BEGIN ATOMIC ");
            for i in 0..15 {
                s.push_str(&format!("SELECT {i} + 1; "));
            }
            s.push_str("RETURN 42; END");
            s
        }
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(&sql).expect("probe SQL should parse");
            assert_eq!(tree.stmts.len(), 1);
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}
