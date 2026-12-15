//! PG 生成解析器的动作辅助（第二十片起）。
//!
//! 背景：fork bison 的 `$N` 展开是整 union 的 `mem::take`
//! （`rust.m4` 的 `b4_rhs_data`：`::std::mem::take(&mut yyframe[(N) - 1])`），
//! 在 dev（-O0）下每次引用都会在 `yyparse` 帧里留下一个 `core_YYSType`
//! 大小的 sret 暂存槽，且各动作臂的槽位互不复用——动作臂越多、`$N` 引用越
//! 密，`yyparse` 栈帧越大（PP10b 第十七/十八片曾靠 union 瘦身把帧从
//! ~2.05 MiB 压回 ~1.45 MiB）。
//!
//! 本片动作臂约 +210 条，若继续内联会把帧推过 2 MiB（libtest 线程栈上限）。
//! 因此把带构造的动作体挪到本模块：动作只写一行
//! `$$ = crate::dialect::pg::actions::xxx(&mut yyframe, …)`，
//! 槽位抽取在辅助函数内部做**字段级** take（`frame[i-1].node` 等），
//! 辅助帧在所有臂之间复用（取 max 不取 sum）。
//!
//! 约定：`frame` 的下标与 `yyframe` 一致（1 起算的 `$N` → `frame[N-1]`）；
//! 需要 `YYERROR` 的防御分支返回 `None`，由动作侧 `yyerror + YYERROR`。
use super::ast::{self, CoreYySType, Node};

type Frame = [CoreYySType];

// ---- 槽位抽取（字段级 take：暂存槽只有字段本身大小）-------------------

fn node_at(frame: &mut Frame, slot: usize) -> Node {
    ::std::mem::take(&mut frame[slot - 1].node)
}

fn list_at(frame: &mut Frame, slot: usize) -> Vec<Node> {
    ::std::mem::take(&mut frame[slot - 1].list)
}

fn str_at(frame: &mut Frame, slot: usize) -> String {
    ::std::mem::take(&mut frame[slot - 1].str)
}

fn bool_at(frame: &Frame, slot: usize) -> bool {
    frame[slot - 1].boolean
}

fn ival_at(frame: &Frame, slot: usize) -> i64 {
    frame[slot - 1].ival
}

/// 片 29.5：`<range>` 通道堆承载，槽位抽取返回 `Box<RangeVar>`。
fn range_at(frame: &mut Frame, slot: usize) -> Box<ast::RangeVar> {
    ::std::mem::take(&mut frame[slot - 1].range)
}

/// 片 29.5：`<typnam>` 通道堆承载，槽位抽取返回 `Box<TypeName>`。
fn typnam_at(frame: &mut Frame, slot: usize) -> Box<ast::TypeName> {
    ::std::mem::take(&mut frame[slot - 1].typnam)
}

// ---- 事务 ------------------------------------------------------------

/// `TransactionStmt`（12 个产生式形态共用；`None` 槽位 = 该形态无该字段）。
pub fn transaction_stmt(
    frame: &mut Frame,
    kind: ast::TransactionStmtKind,
    options_slot: Option<usize>,
    chain_slot: Option<usize>,
    savepoint_slot: Option<usize>,
    gid_slot: Option<usize>,
) -> Node {
    let mut n = ast::TransactionStmt::default();
    n.kind = kind;
    if let Some(s) = options_slot {
        n.options = list_at(frame, s);
    }
    if let Some(s) = chain_slot {
        n.chain = bool_at(frame, s);
    }
    if let Some(s) = savepoint_slot {
        n.savepoint_name = Some(str_at(frame, s));
    }
    if let Some(s) = gid_slot {
        n.gid = Some(str_at(frame, s));
    }
    Node::TransactionStmt(Box::new(n))
}

/// `transaction_mode_item`：ISOLATION LEVEL（`iso_level` 走 `<str>` 槽）。
pub fn mode_isolation(frame: &mut Frame, loc_item: i32, loc_level: i32) -> Node {
    let level = str_at(frame, 3);
    ast::transaction_cmd(
        "transaction_isolation",
        ast::make_string_const(&level, loc_level),
        loc_item,
    )
}

/// `transaction_mode_item`：READ ONLY / READ WRITE / [NOT] DEFERRABLE
/// （上游 `makeIntConst(true/false, @1)`，true=1 / false=0）。
pub fn mode_flag(defname: &str, positive: bool, loc_item: i32) -> Node {
    ast::transaction_cmd(
        defname,
        ast::make_int_const(i32::from(positive) as i64, loc_item),
        loc_item,
    )
}

// ---- SET / RESET / SHOW ----------------------------------------------

/// `VariableSetStmt: SET [SESSION|LOCAL] set_rest`：设置 `is_local`。
/// 非 `VariableSetStmt` 节点（不可能由语法产生）返回 `None` 供动作侧拒绝。
pub fn vset_with_local(frame: &mut Frame, is_local: bool, slot: usize) -> Option<Node> {
    let mut node = node_at(frame, slot);
    match node {
        Node::VariableSetStmt(ref mut n) => {
            n.is_local = is_local;
            Some(node)
        }
        _ => None,
    }
}

/// `set_rest`：`TRANSACTION modes` / `SESSION CHARACTERISTICS AS TRANSACTION
/// modes`（VAR_SET_MULTI；args 取自 `<list>` 槽）。
pub fn vset_multi(frame: &mut Frame, name: &str, args_slot: usize) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetMulti;
    n.name = Some(name.to_string());
    n.args = list_at(frame, args_slot);
    Node::VariableSetStmt(Box::new(n))
}

/// `TRANSACTION SNAPSHOT 'id'`（VAR_SET_MULTI，args = [StringConst]）。
pub fn vset_multi_snapshot(frame: &mut Frame, id_slot: usize, loc: i32) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetMulti;
    n.name = Some("TRANSACTION SNAPSHOT".to_string());
    let id = str_at(frame, id_slot);
    n.args = vec![ast::make_string_const(&id, loc)];
    Node::VariableSetStmt(Box::new(n))
}

/// `generic_set`：`var_name (TO|=) var_list`。
pub fn vset_value(frame: &mut Frame, name_slot: usize, args_slot: usize) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetValue;
    n.name = Some(str_at(frame, name_slot));
    n.args = list_at(frame, args_slot);
    Node::VariableSetStmt(Box::new(n))
}

/// `generic_set`：`var_name (TO|=) DEFAULT`。
pub fn vset_default(frame: &mut Frame, name_slot: usize) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetDefault;
    n.name = Some(str_at(frame, name_slot));
    Node::VariableSetStmt(Box::new(n))
}

/// `var_name FROM CURRENT`。
pub fn vset_current(frame: &mut Frame, name_slot: usize) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetCurrent;
    n.name = Some(str_at(frame, name_slot));
    Node::VariableSetStmt(Box::new(n))
}

/// `TIME ZONE zone_value`：值空（DEFAULT/LOCAL）即 VAR_SET_DEFAULT。
pub fn vset_timezone(frame: &mut Frame, value_slot: usize) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.name = Some("timezone".to_string());
    let zv = node_at(frame, value_slot);
    if zv.is_empty() {
        n.kind = ast::VariableSetKind::SetDefault;
    } else {
        n.kind = ast::VariableSetKind::SetValue;
        n.args = vec![zv];
    }
    Node::VariableSetStmt(Box::new(n))
}

/// `SCHEMA Sconst` → `search_path`；`NAMES opt_encoding` →
/// `client_encoding`（空 = DEFAULT）。
pub fn vset_named(frame: &mut Frame, name: &str, value_slot: usize, loc_value: i32) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.name = Some(name.to_string());
    let v = str_at(frame, value_slot);
    if v.is_empty() {
        n.kind = ast::VariableSetKind::SetDefault;
    } else {
        n.kind = ast::VariableSetKind::SetValue;
        n.args = vec![ast::make_string_const(&v, loc_value)];
    }
    Node::VariableSetStmt(Box::new(n))
}

/// `ROLE x` / `SESSION AUTHORIZATION x`（值必为字符串）。
pub fn vset_named_value(frame: &mut Frame, name: &str, value_slot: usize, loc_value: i32) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetValue;
    n.name = Some(name.to_string());
    let v = str_at(frame, value_slot);
    n.args = vec![ast::make_string_const(&v, loc_value)];
    Node::VariableSetStmt(Box::new(n))
}

/// `SESSION AUTHORIZATION DEFAULT`。
pub fn vset_session_auth_default() -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetDefault;
    n.name = Some("session_authorization".to_string());
    Node::VariableSetStmt(Box::new(n))
}

/// `XML OPTION DOCUMENT|CONTENT`（`document_or_content` 走 `<ival>`：
/// 0 = DOCUMENT，1 = CONTENT，与上游 `XMLOPTION_*` 一致）。
pub fn vset_xmloption(frame: &Frame, form_slot: usize, loc: i32) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::SetValue;
    n.name = Some("xmloption".to_string());
    let form = if ival_at(frame, form_slot) == 0 {
        "DOCUMENT"
    } else {
        "CONTENT"
    };
    n.args = vec![ast::make_string_const(form, loc)];
    Node::VariableSetStmt(Box::new(n))
}

/// `RESET var_name` / `RESET TIME ZONE` / `RESET TRANSACTION ISOLATION LEVEL` /
/// `RESET SESSION AUTHORIZATION`。
pub fn reset_named(name: &str) -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::Reset;
    n.name = Some(name.to_string());
    Node::VariableSetStmt(Box::new(n))
}

/// `generic_reset: var_name`。
pub fn reset_var(frame: &mut Frame, name_slot: usize) -> Node {
    let name = str_at(frame, name_slot);
    reset_named(&name)
}

/// `RESET ALL`。
pub fn reset_all() -> Node {
    let mut n = ast::VariableSetStmt::default();
    n.kind = ast::VariableSetKind::ResetAll;
    Node::VariableSetStmt(Box::new(n))
}

/// `VariableShowStmt`。
pub fn show(name: &str) -> Node {
    let mut n = ast::VariableShowStmt::default();
    n.name = name.to_string();
    Node::VariableShowStmt(Box::new(n))
}

pub fn show_name(frame: &mut Frame, name_slot: usize) -> Node {
    let name = str_at(frame, name_slot);
    show(&name)
}

// ---- FETCH / CLOSE / DECLARE ------------------------------------------

/// `FetchStmt: FETCH|MOVE fetch_args`（解包 `fetch_args` 产出的节点）。
pub fn fetch_stmt(frame: &mut Frame, ismove: bool, slot: usize) -> Option<Node> {
    let mut n = match node_at(frame, slot) {
        Node::FetchStmt(b) => *b,
        _ => return None,
    };
    n.ismove = ismove;
    Some(Node::FetchStmt(Box::new(n)))
}

/// `fetch_args`：方向 + 行数（常量形态：1 / -1 / [`ast::FETCH_ALL`]）。
pub fn fetch(
    frame: &mut Frame,
    portal_slot: usize,
    direction: ast::FetchDirection,
    how_many: i64,
) -> Node {
    fetch_counted(frame, portal_slot, direction, None, how_many)
}

/// `fetch_args`：行数来自 `<ival>` 槽（`FETCH n` / `FORWARD n` / `ABSOLUTE n`…）。
pub fn fetch_counted(
    frame: &mut Frame,
    portal_slot: usize,
    direction: ast::FetchDirection,
    count_slot: Option<usize>,
    const_how_many: i64,
) -> Node {
    let mut n = ast::FetchStmt::default();
    n.portalname = str_at(frame, portal_slot);
    n.direction = direction;
    n.how_many = match count_slot {
        Some(s) => ival_at(frame, s),
        None => const_how_many,
    };
    Node::FetchStmt(Box::new(n))
}

/// `ClosePortalStmt`（`None` = CLOSE ALL）。
pub fn close_portal(frame: &mut Frame, portal_slot: Option<usize>) -> Node {
    let mut n = ast::ClosePortalStmt::default();
    if let Some(s) = portal_slot {
        n.portalname = Some(str_at(frame, s));
    }
    Node::ClosePortalStmt(Box::new(n))
}

/// `DeclareCursorStmt`：上游恒附加 `CURSOR_OPT_FAST_PLAN`。
pub fn declare_cursor(
    frame: &mut Frame,
    portal_slot: usize,
    opts_slot: usize,
    hold_slot: usize,
    query_slot: usize,
) -> Node {
    let mut n = ast::DeclareCursorStmt::default();
    n.portalname = str_at(frame, portal_slot);
    n.options = (ival_at(frame, opts_slot) | ival_at(frame, hold_slot) | ast::CURSOR_OPT_FAST_PLAN)
        as i32;
    n.query = Box::new(node_at(frame, query_slot));
    Node::DeclareCursorStmt(Box::new(n))
}

/// `cursor_options` / `opt_hold`：按位累积。
pub fn cursor_opt(frame: &Frame, base_slot: Option<usize>, bit: i64) -> i64 {
    match base_slot {
        Some(s) => ival_at(frame, s) | bit,
        None => bit,
    }
}

// ---- VACUUM / ANALYZE / EXPLAIN ---------------------------------------

/// legacy 旗标形态的选项构造（`makeDefElem(name, NULL, @loc)`）。
fn flag_option(name: &str, loc: i32) -> Node {
    ast::make_def_elem(name, Node::Empty, loc)
}

/// `VacuumStmt: VACUUM opt_full opt_freeze opt_verbose opt_analyze rels`。
pub fn vacuum_legacy(
    frame: &mut Frame,
    loc_full: i32,
    loc_freeze: i32,
    loc_verbose: i32,
    loc_analyze: i32,
    rels_slot: usize,
) -> Node {
    let mut n = ast::VacuumStmt::default();
    let mut options: Vec<Node> = Vec::new();
    if bool_at(frame, 2) {
        options.push(flag_option("full", loc_full));
    }
    if bool_at(frame, 3) {
        options.push(flag_option("freeze", loc_freeze));
    }
    if bool_at(frame, 4) {
        options.push(flag_option("verbose", loc_verbose));
    }
    if bool_at(frame, 5) {
        options.push(flag_option("analyze", loc_analyze));
    }
    n.options = options;
    n.rels = list_at(frame, rels_slot);
    n.is_vacuumcmd = true;
    Node::VacuumStmt(Box::new(n))
}

/// `AnalyzeStmt: analyze_keyword opt_verbose rels`。
pub fn analyze_legacy(frame: &mut Frame, loc_verbose: i32, rels_slot: usize) -> Node {
    let mut n = ast::VacuumStmt::default();
    let mut options: Vec<Node> = Vec::new();
    if bool_at(frame, 2) {
        options.push(flag_option("verbose", loc_verbose));
    }
    n.options = options;
    n.rels = list_at(frame, rels_slot);
    n.is_vacuumcmd = false;
    Node::VacuumStmt(Box::new(n))
}

/// `VACUUM/ANALYZE '(' utility_option_list ')' rels` 括号形态。
pub fn vacuum_options(frame: &mut Frame, options_slot: usize, rels_slot: usize, is_vacuum: bool) -> Node {
    let mut n = ast::VacuumStmt::default();
    n.options = list_at(frame, options_slot);
    n.rels = list_at(frame, rels_slot);
    n.is_vacuumcmd = is_vacuum;
    Node::VacuumStmt(Box::new(n))
}

/// `vacuum_relation: qualified_name opt_name_list`。
pub fn vacuum_relation(frame: &mut Frame, rel_slot: usize, cols_slot: usize) -> Node {
    let rel = range_at(frame, rel_slot);
    let cols = list_at(frame, cols_slot);
    ast::make_vacuum_relation(*rel, cols)
}

/// `ExplainStmt`：`query` 必须是已直译的可解释形态，否则 `None` 供动作侧
/// `yyerror + YYERROR`（上游 ExplainableStmt 其余形态本片未译，桩为空）。
pub fn explain(frame: &mut Frame, query_slot: usize) -> Option<Node> {
    let query = node_at(frame, query_slot);
    if !matches!(
        query,
        Node::SelectStmt(_)
            | Node::InsertStmt(_)
            | Node::UpdateStmt(_)
            | Node::DeleteStmt(_)
            | Node::DeclareCursorStmt(_)
            | Node::ExecuteStmt(_)
    ) {
        return None;
    }
    let mut n = ast::ExplainStmt::default();
    n.query = Box::new(query);
    Some(Node::ExplainStmt(Box::new(n)))
}

/// legacy `EXPLAIN ANALYZE [VERBOSE]`（verbose 取 `<boolean>` 槽）。
pub fn explain_analyze_verbose(
    frame: &mut Frame,
    loc_analyze: i32,
    verbose_slot: Option<usize>,
    loc_verbose: i32,
    query_slot: usize,
) -> Option<Node> {
    explain(frame, query_slot).map(|mut node| {
        if let Node::ExplainStmt(ref mut n) = node {
            n.options.push(flag_option("analyze", loc_analyze));
            if let Some(s) = verbose_slot {
                if bool_at(frame, s) {
                    n.options.push(flag_option("verbose", loc_verbose));
                }
            }
        }
        node
    })
}

/// legacy `EXPLAIN VERBOSE`（仅 verbose，@2）。
pub fn explain_verbose_only(frame: &mut Frame, loc_verbose: i32, query_slot: usize) -> Option<Node> {
    explain(frame, query_slot).map(|mut node| {
        if let Node::ExplainStmt(ref mut n) = node {
            n.options.push(flag_option("verbose", loc_verbose));
        }
        node
    })
}

/// `EXPLAIN '(' options ')'`。
pub fn explain_options(frame: &mut Frame, options_slot: usize, query_slot: usize) -> Option<Node> {
    let options = list_at(frame, options_slot);
    explain(frame, query_slot).map(|mut node| {
        if let Node::ExplainStmt(ref mut n) = node {
            n.options = options;
        }
        node
    })
}

// ---- PREPARE / EXECUTE / DEALLOCATE ------------------------------------

/// `PrepareStmt`；`query` 非 PreparableStmt 已译形态时 `None`。
pub fn prepare(frame: &mut Frame, name_slot: usize, types_slot: usize, query_slot: usize) -> Option<Node> {
    let query = node_at(frame, query_slot);
    if !matches!(
        query,
        Node::SelectStmt(_) | Node::InsertStmt(_) | Node::UpdateStmt(_) | Node::DeleteStmt(_)
    ) {
        return None;
    }
    let mut n = ast::PrepareStmt::default();
    n.name = str_at(frame, name_slot);
    n.argtypes = list_at(frame, types_slot);
    n.query = Box::new(query);
    Some(Node::PrepareStmt(Box::new(n)))
}

/// `ExecuteStmt: EXECUTE name params`。
pub fn execute(frame: &mut Frame, name_slot: usize, params_slot: usize) -> Node {
    let mut n = ast::ExecuteStmt::default();
    n.name = str_at(frame, name_slot);
    n.params = list_at(frame, params_slot);
    Node::ExecuteStmt(Box::new(n))
}

/// `ExecuteStmt` 的 `CREATE [OptTemp] TABLE [IF NOT EXISTS] target AS
/// EXECUTE name params opt_with_data` 形态（上游 cram 进 `CreateTableAsStmt`）。
/// 失败返回 `(消息, 槽位)`，动作侧 `yyerror + YYERROR`。
#[allow(clippy::too_many_arguments)]
pub fn execute_ctas(
    frame: &mut Frame,
    temp_slot: usize,
    target_slot: usize,
    name_slot: usize,
    params_slot: usize,
    with_data_slot: usize,
    if_not_exists: bool,
) -> Result<Node, (&'static str, usize)> {
    // `create_as_target` 走 `<into>` 通道（Option<Box<Node>>）。
    let into = match frame[target_slot - 1].into.take() {
        Some(node) => match *node {
            Node::IntoClause(b) => *b,
            _ => return Err(("CREATE TABLE AS target is not supported", target_slot)),
        },
        None => return Err(("CREATE TABLE AS target is not supported", target_slot)),
    };
    let mut ex = ast::ExecuteStmt::default();
    ex.name = str_at(frame, name_slot);
    ex.params = list_at(frame, params_slot);
    let mut into = into;
    into.rel.relpersistence = ival_at(frame, temp_slot) as u8 as char;
    into.skip_data = !bool_at(frame, with_data_slot);
    let mut n = ast::CreateTableAsStmt::default();
    n.query = Box::new(Node::ExecuteStmt(Box::new(ex)));
    n.into = Box::new(Node::IntoClause(Box::new(into)));
    n.objtype = ast::ObjectType::Table;
    n.is_select_into = false;
    n.if_not_exists = if_not_exists;
    Ok(Node::CreateTableAsStmt(Box::new(n)))
}

/// `CreateAsStmt`（`CREATE OptTemp TABLE [IF NOT EXISTS] create_as_target
/// AS SelectStmt opt_with_data`）两臂共用：`into.rel.relpersistence` 取
/// `OptTemp`（`'p'/'t'/'u'`，TEMP/UNLOGGED 直译），`skip_data = !opt_with_data`。
/// 目标非法返回 `(消息, 槽位)` 供动作侧 `yyerror + YYERROR`。
pub fn create_table_as(
    frame: &mut Frame,
    persistence_slot: usize,
    target_slot: usize,
    query_slot: usize,
    with_data_slot: usize,
    if_not_exists: bool,
) -> Result<Node, (&'static str, usize)> {
    let persistence = ival_at(frame, persistence_slot) as u8 as char;
    let into = match frame[target_slot - 1].into.take() {
        Some(node) => match *node {
            Node::IntoClause(b) => *b,
            _ => return Err(("CREATE TABLE AS target is not supported", target_slot)),
        },
        None => return Err(("CREATE TABLE AS target is not supported", target_slot)),
    };
    let mut into = into;
    into.rel.relpersistence = persistence;
    into.skip_data = !bool_at(frame, with_data_slot);
    let mut n = ast::CreateTableAsStmt::default();
    n.query = Box::new(node_at(frame, query_slot));
    n.into = Box::new(Node::IntoClause(Box::new(into)));
    n.objtype = ast::ObjectType::Table;
    n.is_select_into = false;
    n.if_not_exists = if_not_exists;
    Ok(Node::CreateTableAsStmt(Box::new(n)))
}

/// `DeallocateStmt`（`None` = DEALLOCATE ALL）。
pub fn deallocate(frame: &mut Frame, name_slot: Option<usize>) -> Node {
    let mut n = ast::DeallocateStmt::default();
    if let Some(s) = name_slot {
        n.name = Some(str_at(frame, s));
    }
    Node::DeallocateStmt(Box::new(n))
}

// ---- LISTEN / NOTIFY / UNLISTEN / DISCARD --------------------------------

pub fn listen(frame: &mut Frame, name_slot: usize) -> Node {
    let mut n = ast::ListenStmt::default();
    n.conditionname = str_at(frame, name_slot);
    Node::ListenStmt(Box::new(n))
}

pub fn notify(frame: &mut Frame, name_slot: usize, payload_slot: usize) -> Node {
    let mut n = ast::NotifyStmt::default();
    n.conditionname = str_at(frame, name_slot);
    let payload = str_at(frame, payload_slot);
    if !payload.is_empty() {
        n.payload = Some(payload);
    }
    Node::NotifyStmt(Box::new(n))
}

pub fn unlisten(frame: &mut Frame, name_slot: Option<usize>) -> Node {
    let mut n = ast::UnlistenStmt::default();
    if let Some(s) = name_slot {
        n.conditionname = Some(str_at(frame, s));
    }
    Node::UnlistenStmt(Box::new(n))
}

pub fn discard(target: ast::DiscardMode) -> Node {
    let mut n = ast::DiscardStmt::default();
    n.target = target;
    Node::DiscardStmt(Box::new(n))
}

// ---- LOCK -----------------------------------------------------------------

pub fn lock(frame: &mut Frame, rels_slot: usize, mode_slot: usize, nowait_slot: usize) -> Node {
    let mut n = ast::LockStmt::default();
    n.relations = list_at(frame, rels_slot);
    n.mode = ival_at(frame, mode_slot) as i32;
    n.nowait = bool_at(frame, nowait_slot);
    Node::LockStmt(Box::new(n))
}

/// `relation_expr_list`（`RangeVar` 列表）。
pub fn range_list(frame: &mut Frame, first_slot: usize, rest_slot: Option<usize>, rest_item_slot: Option<usize>) -> Vec<Node> {
    let first = range_at(frame, first_slot);
    let mut list = vec![Node::RangeVar(*first)];
    if let (Some(s), Some(item)) = (rest_slot, rest_item_slot) {
        list = list_at(frame, s);
        let rv = range_at(frame, item);
        list.push(Node::RangeVar(*rv));
    }
    list
}

// ---- SEQUENCE ----------------------------------------------------------------

pub fn create_seq(frame: &mut Frame, persistence_slot: usize, seq_slot: usize, options_slot: usize, if_not_exists: bool) -> Node {
    let persistence = ival_at(frame, persistence_slot);
    let mut seq = range_at(frame, seq_slot);
    seq.relpersistence = persistence as u8 as char;
    let mut n = ast::CreateSeqStmt::default();
    n.sequence = *seq;
    n.options = list_at(frame, options_slot);
    n.owner_id = 0;
    n.if_not_exists = if_not_exists;
    Node::CreateSeqStmt(Box::new(n))
}

pub fn alter_seq(frame: &mut Frame, seq_slot: usize, options_slot: usize, missing_ok: bool) -> Node {
    let mut n = ast::AlterSeqStmt::default();
    n.sequence = *range_at(frame, seq_slot);
    n.options = list_at(frame, options_slot);
    n.missing_ok = missing_ok;
    Node::AlterSeqStmt(Box::new(n))
}

/// `SeqOptElem`（`makeDefElem` 镜像；无值选项 arg = `Node::Empty`）。
pub fn seq_opt_elem(name: &str, arg: Node, loc: i32) -> Node {
    ast::make_def_elem(name, arg, loc)
}

pub fn seq_opt_elem_node(frame: &mut Frame, name: &str, arg_slot: usize, loc: i32) -> Node {
    let arg = node_at(frame, arg_slot);
    ast::make_def_elem(name, arg, loc)
}

pub fn seq_opt_elem_typnam(frame: &mut Frame, name: &str, arg_slot: usize, loc: i32) -> Node {
    let tn = typnam_at(frame, arg_slot);
    ast::make_def_elem(name, Node::TypeName(tn), loc)
}

pub fn seq_opt_elem_list(frame: &mut Frame, name: &str, arg_slot: usize, loc: i32) -> Node {
    let parts = list_at(frame, arg_slot);
    ast::make_def_elem(name, Node::List(parts), loc)
}

pub fn seq_opt_cycle(frame: &mut Frame, positive: bool, loc: i32) -> Node {
    ast::make_def_elem("cycle", ast::make_boolean(positive), loc)
}

/// `NumericOnly` 的 FCONST 形态（槽位版）。
pub fn numeric_float_at(frame: &mut Frame, s_slot: usize, negate: bool, loc: i32) -> Node {
    let s = str_at(frame, s_slot);
    numeric_float(s, negate, loc)
}

/// `NumericOnly` 的 SignedIconst 形态（`makeInteger`，槽位版）。
pub fn numeric_int_at(frame: &Frame, v_slot: usize, loc: i32) -> Node {
    ast::make_int_const(ival_at(frame, v_slot), loc)
}

/// `NumericOnly` 的 FCONST 形态（保留原文；带符号按上游 `doNegateFloat`）。
pub fn numeric_float(mut s: String, negate: bool, loc: i32) -> Node {
    if negate {
        if s.starts_with('+') {
            s = s[1..].to_string();
        }
        if s.starts_with('-') {
            s = s[1..].to_string();
        } else {
            s = format!("-{s}");
        }
    }
    let mut c = ast::AConst::default();
    c.fval = Some(s);
    c.location = loc;
    Node::AConst(c)
}

// ---- CREATE SCHEMA / RoleSpec --------------------------------------------------

pub fn create_schema(
    frame: &mut Frame,
    name_slot: usize,
    auth_slot: Option<usize>,
    elts_slot: usize,
    if_not_exists: bool,
) -> Option<Node> {
    let elts = list_at(frame, elts_slot);
    // 本镜像不含内嵌子语句形态：非空元素表一律 None（上游仅对 IF NOT EXISTS
    // 形态有专属报错，动作侧按位置区分文案）。
    let sname = str_at(frame, name_slot);
    let mut n = ast::CreateSchemaStmt::default();
    n.schemaname = if sname.is_empty() { None } else { Some(sname) };
    if let Some(s) = auth_slot {
        n.authrole = Box::new(node_at(frame, s));
    }
    if !elts.is_empty() {
        return None;
    }
    n.schema_elts = elts;
    n.if_not_exists = if_not_exists;
    Some(Node::CreateSchemaStmt(Box::new(n)))
}

/// `RoleSpec: NonReservedWord`（"public" 特判；"none" 上游保留名报错 →
/// 返回 `None`，动作侧同文案拒绝）。
pub fn role_spec_word(frame: &mut Frame, name_slot: usize, loc: i32) -> Option<Node> {
    let name = name_from(frame, name_slot);
    if name == "public" {
        Some(Node::RoleSpec(ast::RoleSpec {
            roletype: ast::RoleSpecType::Public,
            rolename: None,
            location: loc,
        }))
    } else if name == "none" {
        None
    } else {
        Some(Node::RoleSpec(ast::RoleSpec {
            roletype: ast::RoleSpecType::Cstring,
            rolename: Some(name),
            location: loc,
        }))
    }
}

pub fn role_spec(kind: ast::RoleSpecType, loc: i32) -> Node {
    Node::RoleSpec(ast::RoleSpec {
        roletype: kind,
        rolename: None,
        location: loc,
    })
}

pub fn auth_ident(frame: &mut Frame, from_slot: Option<usize>, loc: i32) -> Node {
    match from_slot {
        Some(s) => node_at(frame, s),
        None => role_spec(ast::RoleSpecType::CurrentUser, loc),
    }
}

// ---- 通用列表/包装 -----------------------------------------------------------------

pub fn list1_node(frame: &mut Frame, slot: usize) -> Vec<Node> {
    vec![node_at(frame, slot)]
}

pub fn list_push(frame: &mut Frame, list_slot: usize, item_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    let item = node_at(frame, item_slot);
    list.push(item);
    list
}

pub fn list1_str(frame: &mut Frame, slot: usize) -> Vec<Node> {
    let s = str_at(frame, slot);
    vec![Node::String(s)]
}

pub fn list_push_str(frame: &mut Frame, list_slot: usize, item_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    let s = str_at(frame, item_slot);
    list.push(Node::String(s));
    list
}

pub fn list1_typnam(frame: &mut Frame, slot: usize) -> Vec<Node> {
    let tn = typnam_at(frame, slot);
    vec![Node::TypeName(tn)]
}

pub fn list_push_typnam(frame: &mut Frame, list_slot: usize, item_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    let tn = typnam_at(frame, item_slot);
    list.push(Node::TypeName(tn));
    list
}

// ---- 第三十六片：函数调用扩展 / 约束选项 / COLLATE -------------------------

/// `func_application: func_name '(' VARIADIC func_arg_expr opt_sort_clause ')'`
/// （上游 `list_make1($4)` + `func_variadic = true` + `agg_order = $5`）。
pub fn func_call_variadic_first(
    frame: &mut Frame,
    name_slot: usize,
    arg_slot: usize,
    order_slot: usize,
    loc: i32,
) -> Node {
    let name = list_at(frame, name_slot);
    let arg = node_at(frame, arg_slot);
    let order = list_at(frame, order_slot);
    let mut call =
        ast::make_func_call(name, vec![arg], ast::CoercionForm::ExplicitCall, loc);
    call.func_variadic = true;
    call.agg_order = order;
    Node::FuncCall(call)
}

/// `func_application: func_name '(' func_arg_list ',' VARIADIC func_arg_expr
/// opt_sort_clause ')'`（上游 `lappend($3, $6)` + `func_variadic = true`
/// + `agg_order = $7`）。
pub fn func_call_variadic_rest(
    frame: &mut Frame,
    name_slot: usize,
    list_slot: usize,
    arg_slot: usize,
    order_slot: usize,
    loc: i32,
) -> Node {
    let name = list_at(frame, name_slot);
    let mut args = list_at(frame, list_slot);
    args.push(node_at(frame, arg_slot));
    let order = list_at(frame, order_slot);
    let mut call = ast::make_func_call(name, args, ast::CoercionForm::ExplicitCall, loc);
    call.func_variadic = true;
    call.agg_order = order;
    Node::FuncCall(call)
}

/// `func_arg_expr: param_name COLON_EQUALS a_expr | param_name EQUALS_GREATER
/// a_expr`（上游 `NamedArgExpr`：`argnumber = -1`、`location = @1`）。
pub fn named_arg_expr(
    frame: &mut Frame,
    name_slot: usize,
    arg_slot: usize,
    loc: i32,
) -> Node {
    let name = str_at(frame, name_slot);
    let arg = node_at(frame, arg_slot);
    let mut na = ast::NamedArgExpr::default();
    na.arg = Box::new(arg);
    na.name = name;
    na.argnumber = -1;
    na.location = loc;
    Node::NamedArgExpr(Box::new(na))
}

/// `opt_collate_clause: COLLATE any_name`（上游 `CollateClause{arg = NULL,
/// collname = $2, location = @1}`；`arg` 用 `Node::Empty` 承载 NULL）。
pub fn collate_clause(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let collname = list_at(frame, name_slot);
    let mut n = ast::CollateClause::default();
    n.arg = Box::new(Node::Empty);
    n.collname = collname;
    n.location = loc;
    Node::CollateClause(Box::new(n))
}

/// `ColConstraintElem: UNIQUE opt_unique_null_treatment opt_definition
/// OptConsTableSpace` / `PRIMARY KEY opt_definition OptConsTableSpace`
/// （列级约束；`keys = NIL`，options/indexspace 直落字段）。
pub fn column_constraint_unique_pk(
    frame: &mut Frame,
    is_pk: bool,
    nulls_distinct: bool,
    opts_slot: usize,
    indexspace_slot: usize,
    loc: i32,
) -> Node {
    let opts = list_at(frame, opts_slot);
    let space = str_at(frame, indexspace_slot);
    let mut c = ast::Constraint::default();
    c.contype = if is_pk {
        ast::ConstrType::Primary
    } else {
        ast::ConstrType::Unique
    };
    c.location = loc;
    c.nulls_not_distinct = !is_pk && !nulls_distinct;
    c.keys = Vec::new();
    c.options = opts;
    c.indexname = None;
    c.indexspace = if space.is_empty() { None } else { Some(space) };
    Node::Constraint(Box::new(c))
}

/// `ColConstraintElem: GENERATED generated_when AS IDENTITY_P
/// OptParenthesizedSeqOptList`（`options` = 序列选项 `DefElem` 列表）。
pub fn identity_constraint(
    frame: &mut Frame,
    when_slot: usize,
    opts_slot: usize,
    loc: i32,
) -> Node {
    let when_code = ival_at(frame, when_slot);
    let options = list_at(frame, opts_slot);
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Identity;
    c.generated_when = char::from_u32(when_code as u32).unwrap_or('\0');
    c.options = options;
    c.location = loc;
    Node::Constraint(Box::new(c))
}

pub fn range_list1(frame: &mut Frame, slot: usize) -> Vec<Node> {
    let rv = range_at(frame, slot);
    vec![Node::RangeVar(*rv)]
}

/// `NumericOnly` 的 SignedIconst 形态（`makeInteger`）。
pub fn numeric_int(v: i64, loc: i32) -> Node {
    ast::make_int_const(v, loc)
}

/// `zone_value` / `var_value` 的字符串常量形态（`makeStringConst`）。
pub fn string_const(frame: &mut Frame, slot: usize, loc: i32) -> Node {
    let s = str_at(frame, slot);
    ast::make_string_const(&s, loc)
}

/// `zone_value: ConstInterval Sconst opt_interval`（`makeStringConstCast`；
/// typmods 取 `<list>` 槽——字段限定形态已在 `opt_interval` 内显式拒绝，
/// 非空只可能是后续新形态，原样携带）。
pub fn interval_string_const(frame: &mut Frame, tn_slot: usize, s_slot: usize, typmods_slot: usize, loc: i32) -> Node {
    let mut tn = typnam_at(frame, tn_slot);
    tn.typmods = list_at(frame, typmods_slot);
    let s = str_at(frame, s_slot);
    ast::make_string_const_cast(s, loc, *tn)
}

/// `utility_option_arg`：`opt_boolean_or_string` → `makeString`。
pub fn string_node(frame: &mut Frame, slot: usize) -> Node {
    let s = str_at(frame, slot);
    Node::String(s)
}

/// `utility_option_elem`：`makeDefElem(name, arg, @1)`。
pub fn utility_option_elem(frame: &mut Frame, name_slot: usize, arg_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let arg = node_at(frame, arg_slot);
    ast::make_def_elem(&name, arg, loc)
}

/// `var_name '.' ColId`。
pub fn dotted_name(frame: &mut Frame, a_slot: usize, b_slot: usize) -> String {
    let a = str_at(frame, a_slot);
    let b = str_at(frame, b_slot);
    format!("{a}.{b}")
}

/// `NonReservedWord` 族（IDENT/关键字类别 → 字符串）。
///
/// `$1` 可能是 IDENT token（载荷在 `<str>` 槽）或 unreserved/col_name/
/// type_func_name 关键字 token（载荷在 `<keyword>` 槽——上游 `pstrdup($1)`
/// 由 bison 按 %type 做通道转换；本辅助手动做同样的事：`.str` 为空即取
/// `.keyword`。合法标识符非空，空 `.str` 只可能是关键字 token）。
pub fn name_from(frame: &mut Frame, slot: usize) -> String {
    if frame[slot - 1].str.is_empty() {
        ::std::mem::take(&mut frame[slot - 1].keyword)
    } else {
        ::std::mem::take(&mut frame[slot - 1].str)
    }
}

/// `SET a = 1, b = 'x'` 里 `var_value` 的数值形态（`makeAConst`）。
pub fn value_node(frame: &mut Frame, slot: usize) -> Node {
    node_at(frame, slot)
}

// ---- 第二十一片：剩余 DDL（分区 / INHERITS / 临时表 / TABLESPACE /
// ---- 约束属性 / EXCLUDE / USING INDEX / ALTER TABLE 子命令）---------------

/// `CreateStmt` 基础形态（`CREATE [OptTemp] TABLE [IF NOT EXISTS] qname '('
/// OptTableElementList ')'` 之后到 `OptTableSpace` 的全部可选子句）。
#[allow(clippy::too_many_arguments)]
pub fn create_table(
    frame: &mut Frame,
    persistence_slot: usize,
    rel_slot: usize,
    elts_slot: usize,
    inh_slot: usize,
    partspec_slot: usize,
    am_slot: usize,
    opts_slot: usize,
    oncommit_slot: usize,
    tsp_slot: usize,
    if_not_exists: bool,
) -> Node {
    let mut relation = range_at(frame, rel_slot);
    relation.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    relation.inh = true;
    let am = str_at(frame, am_slot);
    let tsp = str_at(frame, tsp_slot);
    let partspec = frame[partspec_slot - 1].partspec.take();
    let mut n = ast::CreateStmt::default();
    n.relation = *relation;
    n.table_elts = list_at(frame, elts_slot);
    n.inh_relations = list_at(frame, inh_slot);
    n.part_spec = partspec.unwrap_or_else(|| Box::new(ast::Node::Empty));
    n.of_typename = None;
    n.constraints = Vec::new();
    n.access_method = if am.is_empty() { None } else { Some(am) };
    n.options = list_at(frame, opts_slot);
    n.oncommit = frame[oncommit_slot - 1].oncommit;
    n.tablespacename = if tsp.is_empty() { None } else { Some(tsp) };
    n.if_not_exists = if_not_exists;
    Node::CreateStmt(Box::new(n))
}

/// `CreateStmt` 的 `PARTITION OF parent` 形态（上游
/// `inhRelations = list_make1($parent)`、`partbound = $bound`）。
#[allow(clippy::too_many_arguments)]
pub fn create_table_partition_of(
    frame: &mut Frame,
    persistence_slot: usize,
    rel_slot: usize,
    parent_slot: usize,
    elts_slot: usize,
    bound_slot: usize,
    partspec_slot: usize,
    am_slot: usize,
    opts_slot: usize,
    oncommit_slot: usize,
    tsp_slot: usize,
    if_not_exists: bool,
) -> Node {
    let mut relation = range_at(frame, rel_slot);
    relation.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    relation.inh = true;
    let mut parent = range_at(frame, parent_slot);
    parent.inh = true;
    let am = str_at(frame, am_slot);
    let tsp = str_at(frame, tsp_slot);
    let partspec = frame[partspec_slot - 1].partspec.take();
    let mut n = ast::CreateStmt::default();
    n.relation = *relation;
    n.table_elts = list_at(frame, elts_slot);
    n.inh_relations = vec![ast::Node::RangeVar(*parent)];
    n.partbound = Box::new(node_at(frame, bound_slot));
    n.part_spec = partspec.unwrap_or_else(|| Box::new(ast::Node::Empty));
    n.of_typename = None;
    n.constraints = Vec::new();
    n.access_method = if am.is_empty() { None } else { Some(am) };
    n.options = list_at(frame, opts_slot);
    n.oncommit = frame[oncommit_slot - 1].oncommit;
    n.tablespacename = if tsp.is_empty() { None } else { Some(tsp) };
    n.if_not_exists = if_not_exists;
    Node::CreateStmt(Box::new(n))
}

/// `PartitionSpec`（strategy 字符串经 `parsePartitionStrategy` 镜像；
/// 非法策略返回完整错误文案供动作侧 `yyerror + YYERROR`）。
pub fn partition_spec(
    frame: &mut Frame,
    strategy_slot: usize,
    params_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let name = str_at(frame, strategy_slot);
    let strategy = if name.eq_ignore_ascii_case("list") {
        ast::PARTITION_STRATEGY_LIST
    } else if name.eq_ignore_ascii_case("range") {
        ast::PARTITION_STRATEGY_RANGE
    } else if name.eq_ignore_ascii_case("hash") {
        ast::PARTITION_STRATEGY_HASH
    } else {
        return Err(format!("unrecognized partitioning strategy \"{name}\""));
    };
    let mut n = ast::PartitionSpec::default();
    n.strategy = strategy;
    n.part_params = list_at(frame, params_slot);
    n.location = loc;
    Ok(Node::PartitionSpec(Box::new(n)))
}

/// `part_elem: ColId opt_collate opt_qualified_name`。
pub fn part_elem_col(
    frame: &mut Frame,
    name_slot: usize,
    coll_slot: usize,
    opclass_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::PartitionElem::default();
    n.name = Some(str_at(frame, name_slot));
    n.expr = Box::new(ast::Node::Empty);
    n.collation = list_at(frame, coll_slot);
    n.opclass = list_at(frame, opclass_slot);
    n.location = loc;
    Node::PartitionElem(Box::new(n))
}

/// `part_elem: func_expr_windowless|'(' a_expr ')' opt_collate
/// opt_qualified_name`。
pub fn part_elem_expr(
    frame: &mut Frame,
    expr_slot: usize,
    coll_slot: usize,
    opclass_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::PartitionElem::default();
    n.expr = Box::new(node_at(frame, expr_slot));
    n.collation = list_at(frame, coll_slot);
    n.opclass = list_at(frame, opclass_slot);
    n.location = loc;
    Node::PartitionElem(Box::new(n))
}

/// `PartitionBoundSpec` 的 LIST 形态（`FOR VALUES IN (expr_list)`）。
pub fn partition_bound_list(frame: &mut Frame, datums_slot: usize, loc: i32) -> Node {
    let mut n = ast::PartitionBoundSpec::default();
    n.strategy = ast::PARTITION_STRATEGY_LIST;
    n.modulus = -1;
    n.remainder = -1;
    n.listdatums = list_at(frame, datums_slot);
    n.location = loc;
    Node::PartitionBoundSpec(Box::new(n))
}

/// `PartitionBoundSpec` 的 RANGE 形态
/// （`FOR VALUES FROM (expr_list) TO (expr_list)`）。
pub fn partition_bound_range(
    frame: &mut Frame,
    lower_slot: usize,
    upper_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::PartitionBoundSpec::default();
    n.strategy = ast::PARTITION_STRATEGY_RANGE;
    n.modulus = -1;
    n.remainder = -1;
    n.lowerdatums = list_at(frame, lower_slot);
    n.upperdatums = list_at(frame, upper_slot);
    n.location = loc;
    Node::PartitionBoundSpec(Box::new(n))
}

/// `PartitionBoundSpec` 的 DEFAULT 形态。
pub fn partition_bound_default(loc: i32) -> Node {
    let mut n = ast::PartitionBoundSpec::default();
    n.is_default = true;
    n.modulus = -1;
    n.remainder = -1;
    n.location = loc;
    Node::PartitionBoundSpec(Box::new(n))
}

/// `PartitionBoundSpec` 的 HASH 形态（`FOR VALUES WITH (hash_partbound)`）：
/// 上游 foreach 折叠 `modulus`/`remainder` 两个 `DefElem`（重复/未知/缺失
/// 的上游同文案错误以 `Err(消息)` 返回，动作侧 `yyerror + YYERROR`；位置
/// 统一为 `WITH` token——上游指向具体选项，受控偏差）。
pub fn partition_bound_hash(frame: &mut Frame, opts_slot: usize, loc: i32) -> Result<Node, String> {
    let opts = list_at(frame, opts_slot);
    let mut modulus = -1i32;
    let mut remainder = -1i32;
    for opt in &opts {
        let Node::DefElem(d) = opt else {
            return Err(format!(
                "unrecognized hash partition bound specification \"{}\"",
                node_kind_name(opt)
            ));
        };
        match d.defname.as_str() {
            "modulus" => {
                if modulus != -1 {
                    return Err("modulus for hash partition provided more than once".to_string());
                }
                modulus = def_get_int32(&d.arg);
            }
            "remainder" => {
                if remainder != -1 {
                    return Err("remainder for hash partition provided more than once".to_string());
                }
                remainder = def_get_int32(&d.arg);
            }
            other => {
                return Err(format!(
                    "unrecognized hash partition bound specification \"{other}\""
                ));
            }
        }
    }
    if modulus == -1 {
        return Err("modulus for hash partition must be specified".to_string());
    }
    if remainder == -1 {
        return Err("remainder for hash partition must be specified".to_string());
    }
    let mut n = ast::PartitionBoundSpec::default();
    n.strategy = ast::PARTITION_STRATEGY_HASH;
    n.modulus = modulus;
    n.remainder = remainder;
    n.location = loc;
    Ok(Node::PartitionBoundSpec(Box::new(n)))
}

/// `hash_partbound_elem: NonReservedWord Iconst`（`makeDefElem(name,
/// makeInteger)`）。
pub fn hash_partbound_elem(frame: &mut Frame, name_slot: usize, val_slot: usize, loc: i32) -> Node {
    let name = name_from(frame, name_slot);
    let v = ival_at(frame, val_slot);
    ast::make_def_elem(&name, ast::make_int_const(v, loc), loc)
}

/// 上游 `defGetInt32`（`makeInteger` 产物 → i32）。
fn def_get_int32(arg: &Node) -> i32 {
    match arg {
        Node::AConst(c) => c.ival as i32,
        _ => 0,
    }
}

fn node_kind_name(node: &Node) -> &'static str {
    match node {
        Node::DefElem(_) => "DefElem",
        Node::String(_) => "String",
        _ => "Node",
    }
}

/// 上游 `processCASbits`（`parse_utilcmd.c`）的镜像。`allow_deferrable` /
/// `allow_not_valid` / `allow_no_inherit` 对应上游对应形参是否为非 NULL；
/// 失败返回上游同文案（`{constrType} constraints cannot be marked …`），
/// 动作侧 `yyerror + YYERROR`（位置用 `ConstraintAttributeSpec` 的 `@n`）。
pub fn process_cas_bits(
    cas: i64,
    constr_type: &str,
    allow_deferrable: bool,
    allow_not_valid: bool,
    allow_no_inherit: bool,
) -> Result<(bool, bool, bool, bool), String> {
    let deferrable_bit = cas & ast::CAS_DEFERRABLE != 0;
    let initdeferred_bit = cas & ast::CAS_INITIALLY_DEFERRED != 0;
    if (deferrable_bit || initdeferred_bit) && !allow_deferrable {
        return Err(format!("{constr_type} constraints cannot be marked DEFERRABLE"));
    }
    if initdeferred_bit && !allow_deferrable {
        return Err(format!("{constr_type} constraints cannot be marked DEFERRABLE"));
    }
    if cas & ast::CAS_NOT_VALID != 0 && !allow_not_valid {
        return Err(format!("{constr_type} constraints cannot be marked NOT VALID"));
    }
    if cas & ast::CAS_NO_INHERIT != 0 && !allow_no_inherit {
        return Err(format!("{constr_type} constraints cannot be marked NO INHERIT"));
    }
    Ok((
        deferrable_bit,
        initdeferred_bit,
        cas & ast::CAS_NOT_VALID != 0,
        cas & ast::CAS_NO_INHERIT != 0,
    ))
}

/// `ConstraintElem: CHECK '(' a_expr ')' ConstraintAttributeSpec`。
pub fn constraint_check(
    frame: &mut Frame,
    expr_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (_, _, not_valid, no_inherit) = process_cas_bits(cas, "CHECK", false, true, true)?;
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Check;
    c.location = loc;
    c.raw_expr = Box::new(node_at(frame, expr_slot));
    c.cooked_expr = Box::new(ast::Node::Empty);
    c.skip_validation = not_valid;
    c.is_no_inherit = no_inherit;
    c.initially_valid = !not_valid;
    Ok(Node::Constraint(Box::new(c)))
}

/// `ConstraintElem` 的 `UNIQUE (cols) …` / `PRIMARY KEY (cols) …` 形态。
#[allow(clippy::too_many_arguments)]
pub fn constraint_unique_pk(
    frame: &mut Frame,
    is_pk: bool,
    nulls_distinct: bool,
    keys_slot: usize,
    including_slot: usize,
    options_slot: usize,
    indexspace_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, _, _) =
        process_cas_bits(cas, if is_pk { "PRIMARY KEY" } else { "UNIQUE" }, true, false, false)?;
    let space = str_at(frame, indexspace_slot);
    let mut c = ast::Constraint::default();
    c.contype = if is_pk {
        ast::ConstrType::Primary
    } else {
        ast::ConstrType::Unique
    };
    c.location = loc;
    c.nulls_not_distinct = !is_pk && !nulls_distinct;
    c.keys = list_at(frame, keys_slot);
    c.including = list_at(frame, including_slot);
    c.options = list_at(frame, options_slot);
    c.indexname = None;
    c.indexspace = if space.is_empty() { None } else { Some(space) };
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    Ok(Node::Constraint(Box::new(c)))
}

/// `ConstraintElem` 的 `UNIQUE|PRIMARY KEY ExistingIndex ConstraintAttributeSpec`
/// 形态（`Constraint.indexname`）。
pub fn constraint_using_index(
    frame: &mut Frame,
    is_pk: bool,
    indexname_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, _, _) =
        process_cas_bits(cas, if is_pk { "PRIMARY KEY" } else { "UNIQUE" }, true, false, false)?;
    let mut c = ast::Constraint::default();
    c.contype = if is_pk {
        ast::ConstrType::Primary
    } else {
        ast::ConstrType::Unique
    };
    c.location = loc;
    c.indexname = Some(str_at(frame, indexname_slot));
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    Ok(Node::Constraint(Box::new(c)))
}

/// `ConstraintElem: FOREIGN KEY … REFERENCES … ConstraintAttributeSpec`
/// （第二十一片起按 `processCASbits` 处理 `NOT VALID`（`skip_validation`）
/// 与 `NO INHERIT` 拒绝）。
#[allow(clippy::too_many_arguments)]
pub fn constraint_foreign_key(
    frame: &mut Frame,
    pktable_slot: usize,
    fk_attrs_slot: usize,
    pk_attrs_slot: usize,
    match_slot: usize,
    actions_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, not_valid, _) =
        process_cas_bits(cas, "FOREIGN KEY", true, true, false)?;
    let pktable = *range_at(frame, pktable_slot);
    let match_code = ival_at(frame, match_slot);
    // 片 29.5：`<keyactions>` 通道堆承载——take 出 Box 后移出堆上值。
    let actions = *::std::mem::take(&mut frame[actions_slot - 1].keyactions);
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Foreign;
    c.location = loc;
    c.pktable = Some(pktable);
    c.fk_attrs = list_at(frame, fk_attrs_slot);
    c.pk_attrs = list_at(frame, pk_attrs_slot);
    c.fk_matchtype = char::from_u32(match_code as u32).unwrap_or(ast::FKCONSTR_MATCH_SIMPLE);
    c.fk_upd_action = actions.update_action.action;
    c.fk_del_action = actions.delete_action.action;
    c.fk_del_set_cols = actions.delete_action.cols;
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    c.skip_validation = not_valid;
    c.initially_valid = !not_valid;
    Ok(Node::Constraint(Box::new(c)))
}

/// `ConstraintElem` 的 `EXCLUDE …` 形态（全字段直译）。
#[allow(clippy::too_many_arguments)]
pub fn constraint_exclude(
    frame: &mut Frame,
    am_slot: usize,
    exclusions_slot: usize,
    including_slot: usize,
    options_slot: usize,
    indexspace_slot: usize,
    where_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, _, _) = process_cas_bits(cas, "EXCLUDE", true, false, false)?;
    let am = str_at(frame, am_slot);
    let space = str_at(frame, indexspace_slot);
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Exclusion;
    c.location = loc;
    c.access_method = Some(am);
    c.exclusions = list_at(frame, exclusions_slot);
    c.including = list_at(frame, including_slot);
    c.options = list_at(frame, options_slot);
    c.indexname = None;
    c.indexspace = if space.is_empty() { None } else { Some(space) };
    c.where_clause = Box::new(node_at(frame, where_slot));
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    Ok(Node::Constraint(Box::new(c)))
}

/// `ExclusionConstraintElem`：上游 `list_make2(index_elem, any_operator)`
/// 的形态——单元素 `Node::List`（内容 `[Node::IndexElem, Node::List(opnames)]`），
/// 作为 `Constraint.exclusions` 的元素。
pub fn exclusion_elem(frame: &mut Frame, ielem_slot: usize, ops_slot: usize) -> Vec<Node> {
    // 片 29.5：`<ielem>` 通道堆承载，槽位取出的已是 `Box<IndexElem>`。
    let e = ::std::mem::take(&mut frame[ielem_slot - 1].ielem);
    let ops = list_at(frame, ops_slot);
    vec![Node::List(vec![Node::IndexElem(e), Node::List(ops)])]
}

/// `columnOptions`（`CREATE TABLE … PARTITION OF|OF type` 的列名形态）：
/// `ColumnDef{typeName: NULL, is_local: true}` + `SplitColQualList` 镜像；
/// 多 COLLATE 由动作侧按上游同文案拒绝（返回 `Err(())`）。
pub fn column_options(
    frame: &mut Frame,
    name_slot: usize,
    quals_slot: usize,
    loc: i32,
) -> Result<Node, ()> {
    let quals = list_at(frame, quals_slot);
    let mut constraints: Vec<Node> = Vec::new();
    let mut coll_clause = Box::new(Node::Empty);
    for q in quals {
        match q {
            Node::CollateClause(c) => {
                if !coll_clause.is_empty() {
                    return Err(());
                }
                coll_clause = Box::new(Node::CollateClause(c));
            }
            other => constraints.push(other),
        }
    }
    let mut n = ast::ColumnDef::default();
    n.colname = str_at(frame, name_slot);
    n.type_name = None;
    n.storage_name = None;
    n.compression = None;
    n.inhcount = 0;
    n.is_local = true;
    n.is_not_null = false;
    n.is_from_type = false;
    n.storage = 0;
    n.raw_default = Box::new(Node::Empty);
    n.cooked_default = Box::new(Node::Empty);
    n.coll_clause = coll_clause;
    n.constraints = constraints;
    n.fdwoptions = Vec::new();
    n.location = loc;
    Ok(Node::ColumnDef(Box::new(n)))
}

/// `index_elem_options: opt_collate any_name reloptions opt_asc_desc
/// opt_nulls_order`（opclass 参数形态；`opclassopts` 直译）。
pub fn index_elem_options_with_opts(
    frame: &mut Frame,
    coll_slot: usize,
    opclass_slot: usize,
    opts_slot: usize,
    order_slot: usize,
    nulls_slot: usize,
) -> Box<ast::IndexElem> {
    let ordering_code = ival_at(frame, order_slot);
    let nulls_code = ival_at(frame, nulls_slot);
    let mut e = ast::IndexElem::default();
    e.collation = list_at(frame, coll_slot);
    e.opclass = list_at(frame, opclass_slot);
    e.opclassopts = list_at(frame, opts_slot);
    e.ordering = ast::SortByDir::from_code(ordering_code);
    e.nulls_ordering = ast::SortByNulls::from_code(nulls_code);
    Box::new(e)
}

/// `reloption_elem`：`ColLabel [= def_arg]`（`makeDefElem`）。
pub fn reloption_elem(
    frame: &mut Frame,
    name_slot: usize,
    arg_slot: Option<usize>,
    loc: i32,
) -> Node {
    let name = str_at(frame, name_slot);
    let arg = match arg_slot {
        Some(s) => node_at(frame, s),
        None => Node::Empty,
    };
    ast::make_def_elem(&name, arg, loc)
}

/// `reloption_elem`：`ColLabel '.' ColLabel [= def_arg]`
/// （`makeDefElemExtended(ns, name, arg, DEFELEM_UNSPEC, @1)`）。
pub fn reloption_elem_ext(
    frame: &mut Frame,
    ns_slot: usize,
    name_slot: usize,
    arg_slot: Option<usize>,
    loc: i32,
) -> Node {
    let ns = str_at(frame, ns_slot);
    let name = str_at(frame, name_slot);
    let arg = match arg_slot {
        Some(s) => node_at(frame, s),
        None => Node::Empty,
    };
    let mut d = ast::DefElem::default();
    d.defnamespace = Some(ns);
    d.defname = name;
    d.arg = Box::new(arg);
    d.defaction = ast::DefElemAction::Unspec;
    d.location = loc;
    Node::DefElem(Box::new(d))
}

/// `def_arg` 的非表达式形态：`reserved_keyword` / `Sconst` / `NONE`
/// → `makeString`（NONE 走 `.keyword` 通道，见 [`name_from`] 注记）。
pub fn def_arg_string(frame: &mut Frame, slot: usize, from_keyword: bool) -> Node {
    let s = if from_keyword {
        ::std::mem::take(&mut frame[slot - 1].keyword)
    } else {
        str_at(frame, slot)
    };
    Node::String(s)
}

/// `def_arg: qual_all_Op`（运算符名列表 → `Node::List`）。
pub fn def_arg_opnames(frame: &mut Frame, slot: usize) -> Node {
    Node::List(list_at(frame, slot))
}

/// `AlterTableStmt`（relation 来自 qualified_name（INDEX/SEQUENCE/VIEW/
/// MATVIEW 族）或 relation_expr（TABLE 族），objtype 由调用方给定）。
pub fn alter_table(
    frame: &mut Frame,
    rel_slot: usize,
    cmds_slot: usize,
    objtype: ast::ObjectType,
    missing_ok: bool,
) -> Node {
    let mut n = ast::AlterTableStmt::default();
    n.relation = *range_at(frame, rel_slot);
    n.cmds = list_at(frame, cmds_slot);
    n.objtype = objtype;
    n.missing_ok = missing_ok;
    Node::AlterTableStmt(Box::new(n))
}

/// `AlterTableStmt` 的单命令形态（`cmds = list_make1($cmd)`；
/// `ALTER TABLE relation_expr partition_cmd` 族）。
pub fn alter_table_partition(
    frame: &mut Frame,
    rel_slot: usize,
    cmd_slot: usize,
    objtype: ast::ObjectType,
    missing_ok: bool,
) -> Node {
    let cmd = node_at(frame, cmd_slot);
    let mut n = ast::AlterTableStmt::default();
    n.relation = *range_at(frame, rel_slot);
    n.cmds = vec![cmd];
    n.objtype = objtype;
    n.missing_ok = missing_ok;
    Node::AlterTableStmt(Box::new(n))
}

/// `partition_cmd` / `index_partition_cmd` →
/// `AlterTableCmd{subtype, def: PartitionCmd}`。
pub fn partition_cmd(
    frame: &mut Frame,
    subtype: ast::AlterTableType,
    name_slot: usize,
    bound_slot: Option<usize>,
    concurrent: bool,
) -> Node {
    let mut cmd = ast::PartitionCmd::default();
    cmd.name = *range_at(frame, name_slot);
    cmd.bound = match bound_slot {
        Some(s) => Box::new(node_at(frame, s)),
        None => Box::new(ast::Node::Empty),
    };
    cmd.concurrent = concurrent;
    let mut n = ast::AlterTableCmd::default();
    n.subtype = subtype;
    n.def = Box::new(Node::PartitionCmd(Box::new(cmd)));
    Node::AlterTableCmd(Box::new(n))
}

/// `replica_identity`（`ReplicaIdentityStmt`）。
pub fn replica_identity(frame: &mut Frame, kind: char, name_slot: Option<usize>) -> Node {
    let mut n = ast::ReplicaIdentityStmt::default();
    n.identity_type = kind;
    n.name = name_slot.map(|s| str_at(frame, s));
    Node::ReplicaIdentityStmt(Box::new(n))
}

// ---- 第二十二片：表达式级补充（Bit / ARRAY / 下标间接 / qual_Op /
// ---- JSON 构造器族 / IS JSON）-------------------------------------------

/// `BitWithLength: BIT opt_varying '(' expr_list ')'`
/// （`SystemTypeName("varbit"|"bit") + typmods`，`location = @1`）。
pub fn bit_with_length(frame: &mut Frame, varying: bool, typmods_slot: usize, loc: i32) -> Box<ast::TypeName> {
    let name = if varying { "varbit" } else { "bit" };
    let mut t = ast::system_type_name(name, loc);
    t.typmods = list_at(frame, typmods_slot);
    Box::new(t)
}

/// `BitWithoutLength: BIT opt_varying`（bit 缺省 `bit(1)` →
/// `typmods = [makeIntConst(1, -1)]` 哨兵；varbit 无 typmods）。
pub fn bit_without_length(varying: bool, loc: i32) -> Box<ast::TypeName> {
    let name = if varying { "varbit" } else { "bit" };
    let mut t = ast::system_type_name(name, loc);
    if !varying {
        t.typmods = vec![ast::make_int_const(1, -1)];
    }
    Box::new(t)
}

/// `ConstBit: BitWithoutLength`（`$$->typmods = NIL`：BIT 缺省为未知长度，
/// 与 `Bit` 的 `bit(1)` 缺省不同——typed-literal / ConstTypename 语境）。
pub fn const_bit_without_length(frame: &mut Frame) -> Box<ast::TypeName> {
    let mut t = typnam_at(frame, 1);
    t.typmods = Vec::new();
    t
}

/// `array_expr: '[' expr_list|array_expr_list ']'`（`makeAArrayExpr`）。
pub fn array_expr(frame: &mut Frame, elements_slot: usize, loc: i32) -> Node {
    let mut n = ast::AArrayExpr::default();
    n.elements = list_at(frame, elements_slot);
    n.location = loc;
    Node::AArrayExpr(Box::new(n))
}

/// `c_expr: ARRAY array_expr`（上游 `castNode(A_ArrayExpr, $2)` 后把
/// `location` 改指 `ARRAY` 关键字；非 `A_ArrayExpr` 产物返回 `None`）。
pub fn array_expr_outer(frame: &mut Frame, inner_slot: usize, loc: i32) -> Option<Node> {
    let mut node = node_at(frame, inner_slot);
    match node {
        Node::AArrayExpr(ref mut n) => {
            n.location = loc;
            Some(node)
        }
        _ => None,
    }
}

/// `indirection_el: '[' a_expr ']'`（`A_Indices{is_slice: false,
/// lidx: NULL, uidx: $2}`）。
pub fn ind_el_subscript(frame: &mut Frame, expr_slot: usize) -> Node {
    let mut ai = ast::AIndices::default();
    ai.is_slice = false;
    ai.lidx = Box::new(Node::Empty);
    ai.uidx = Box::new(node_at(frame, expr_slot));
    Node::AIndices(Box::new(ai))
}

/// `indirection_el: '[' opt_slice_bound ':' opt_slice_bound ']'`
/// （`A_Indices{is_slice: true, lidx: $2, uidx: $4}`）。
pub fn ind_el_slice(frame: &mut Frame, lidx_slot: usize, uidx_slot: usize) -> Node {
    let mut ai = ast::AIndices::default();
    ai.is_slice = true;
    ai.lidx = Box::new(node_at(frame, lidx_slot));
    ai.uidx = Box::new(node_at(frame, uidx_slot));
    Node::AIndices(Box::new(ai))
}

/// 上游 `check_indirection`：`*` 只能出现在列表末尾，否则
/// `parser_yyerror("improper use of \"*\"")`（返回 Err 供动作侧
/// `yyerror + YYERROR`）。
fn check_indirection(indirection: &[Node]) -> Result<(), &'static str> {
    for (i, el) in indirection.iter().enumerate() {
        if matches!(el, Node::AStar) && i + 1 != indirection.len() {
            return Err("improper use of \"*\"");
        }
    }
    Ok(())
}

/// 上游 `makeColumnRef(colname, indirection, location)`（`ColId indirection`
/// 形态）：无下标时全部并入 `ColumnRef.fields`；出现 `A_Indices` 时按
/// `nfields` 切分——前段字段进 `ColumnRef.fields`，尾段（含首个下标）进
/// `A_Indirection.indirection`。`*` 不在末尾报上游同文案。
pub fn make_column_ref(
    frame: &mut Frame,
    name_slot: usize,
    indirection_slot: usize,
    loc: i32,
) -> Result<Node, &'static str> {
    let name = str_at(frame, name_slot);
    let indirection = list_at(frame, indirection_slot);
    let mut nfields = 0usize;
    for el in &indirection {
        if matches!(el, Node::AIndices(_)) {
            let mut c = ast::ColumnRef::default();
            c.location = loc;
            let tail: Vec<Node>;
            if nfields == 0 {
                // 易形态：全部 indirection 进 A_Indirection。
                tail = indirection.clone();
                check_indirection(&tail)?;
                c.fields = vec![Node::String(name)];
            } else {
                // 切成两段：前 nfields 段进 fields，尾段进 indirection。
                tail = indirection[nfields..].to_vec();
                check_indirection(&tail)?;
                c.fields.push(Node::String(name));
                c.fields.extend(indirection[..nfields].iter().cloned());
            }
            let mut i = ast::AIndirection::default();
            i.arg = Box::new(Node::ColumnRef(c));
            i.indirection = tail;
            return Ok(Node::AIndirection(Box::new(i)));
        }
        if matches!(el, Node::AStar) && nfields + 1 != indirection.len() {
            return Err("improper use of \"*\"");
        }
        nfields += 1;
    }
    // 无下标：全部 indirection 并入字段列表（`lcons(colname, indirection)`）。
    check_indirection(&indirection)?;
    let mut c = ast::ColumnRef::default();
    c.fields.push(Node::String(name));
    c.fields.extend(indirection);
    c.location = loc;
    Ok(Node::ColumnRef(c))
}

/// `a_expr: DEFAULT`（上游 `makeNode(SetToDefault); n->location = @1`）。
pub fn set_to_default(location: i32) -> Node {
    Node::SetToDefault(Box::new(ast::SetToDefault { location }))
}

/// `insert_column_item: ColId opt_indirection` /
/// `set_target: ColId opt_indirection` 共用：构造带 indirection 的
/// `ResTarget`（上游同形；`check_indirection` 校验 `*` 只能在链尾）。
pub fn res_target_column(
    frame: &mut Frame,
    name_slot: usize,
    indirection_slot: usize,
    location: i32,
) -> Result<Box<ast::ResTarget>, &'static str> {
    let name = str_at(frame, name_slot);
    let indirection = list_at(frame, indirection_slot);
    check_indirection(&indirection)?;
    let mut t = Box::<ast::ResTarget>::default();
    t.name = Some(name);
    t.indirection = indirection;
    t.val = Box::new(Node::Empty);
    t.location = location;
    Ok(t)
}

/// `c_expr: '(' a_expr ')' opt_indirection` 与
/// `c_expr: select_with_parens indirection` 共用的包装：indirection 非空时
/// 构造 `A_Indirection{arg, check_indirection(ind)}`，空时原样返回。
pub fn expr_with_indirection(
    arg: Node,
    indirection: Vec<Node>,
) -> Result<Node, &'static str> {
    if indirection.is_empty() {
        return Ok(arg);
    }
    check_indirection(&indirection)?;
    let mut n = ast::AIndirection::default();
    n.arg = Box::new(arg);
    n.indirection = indirection;
    Ok(Node::AIndirection(Box::new(n)))
}

/// `c_expr: select_with_parens indirection`（子查询带下标装饰）：先构造
/// `SubLink{EXPR_SUBLINK, @1}` 再包 `A_Indirection`。
pub fn sub_link_indirection(
    frame: &mut Frame,
    subselect_slot: usize,
    indirection_slot: usize,
    loc: i32,
) -> Result<Node, &'static str> {
    let subselect = node_at(frame, subselect_slot);
    let indirection = list_at(frame, indirection_slot);
    let mut n = ast::SubLink::default();
    n.sub_link_type = ast::SubLinkType::Expr;
    n.sub_link_id = 0;
    n.testexpr = Box::new(Node::Empty);
    n.oper_name = Vec::new();
    n.subselect = Box::new(subselect);
    n.location = loc;
    expr_with_indirection(Node::SubLink(Box::new(n)), indirection)
}

/// `json_value_expr: a_expr json_format_clause_opt`
/// （`makeJsonValueExpr($1, NULL, castNode(JsonFormat, $2))`）。
pub fn json_value_expr(frame: &mut Frame, expr_slot: usize, format_slot: usize) -> Node {
    let expr = node_at(frame, expr_slot);
    let format = node_at(frame, format_slot);
    ast::make_json_value_expr(expr, format)
}

/// `json_format_clause_opt: FORMAT_LA JSON json_encoding_clause_opt`
/// （`makeJsonFormat(JS_FORMAT_JSON, $3, @1)`）。
pub fn json_format_clause(enc: ast::JsonEncoding, loc: i32) -> Node {
    ast::make_json_format(ast::JsonFormatType::Json, enc, loc)
}

/// `json_output_clause_opt: RETURNING Typename json_format_clause_opt`
/// （`JsonOutput{typeName, returning: JsonReturning{format}}`）。
pub fn json_output(frame: &mut Frame, typnam_slot: usize, format_slot: usize) -> Node {
    let type_name = typnam_at(frame, typnam_slot);
    let format = node_at(frame, format_slot);
    let mut ret = ast::JsonReturning::default();
    ret.format = Box::new(format);
    let mut n = ast::JsonOutput::default();
    n.type_name = *type_name;
    n.returning = Box::new(Node::JsonReturning(Box::new(ret)));
    Node::JsonOutput(Box::new(n))
}

/// `opt` 载荷槽位取值：空规则产物（`Node::Empty` = 上游 NULL）→ `None`。
fn node_opt_at(frame: &mut Frame, slot: usize) -> Option<Box<Node>> {
    let n = node_at(frame, slot);
    if n.is_empty() {
        None
    } else {
        Some(Box::new(n))
    }
}

/// `func_expr: JSON_OBJECT '(' [kv-list] null-clause unique-clause output ')'`
/// （`JsonObjectConstructor`；`exprs_slot = None` 即 `JSON_OBJECT
/// (RETURNING …)` 空对形态，`exprs = NULL`；`output` 槽为 `Node::Empty`
/// 即未书写 RETURNING）。
pub fn json_object_constructor(
    frame: &mut Frame,
    exprs_slot: Option<usize>,
    absent_on_null: bool,
    unique: bool,
    output_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::JsonObjectConstructor::default();
    if let Some(s) = exprs_slot {
        n.exprs = list_at(frame, s);
    }
    n.output = node_opt_at(frame, output_slot);
    n.absent_on_null = absent_on_null;
    n.unique = unique;
    n.location = loc;
    Node::JsonObjectConstructor(Box::new(n))
}

/// `func_expr: JSON_ARRAY '(' [values|EMPTY] null-clause output ')'`
/// （`JsonArrayConstructor`；`exprs_slot = None` 即 `JSON_ARRAY()`）。
pub fn json_array_constructor(
    frame: &mut Frame,
    exprs_slot: Option<usize>,
    absent_on_null: bool,
    output_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::JsonArrayConstructor::default();
    if let Some(s) = exprs_slot {
        n.exprs = list_at(frame, s);
    }
    n.output = node_opt_at(frame, output_slot);
    n.absent_on_null = absent_on_null;
    n.location = loc;
    Node::JsonArrayConstructor(Box::new(n))
}

/// `func_expr: JSON_ARRAY '(' select_no_parens format output ')'`
/// （`JsonArrayQueryConstructor`；上游 `absent_on_null = true /* XXX */`；
/// `json_format_clause_opt` 空形态是 `makeJsonFormat(DEFAULT, …, -1)`
/// 哨兵节点，恒非 NULL）。
pub fn json_array_query_constructor(
    frame: &mut Frame,
    query_slot: usize,
    format_slot: usize,
    output_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::JsonArrayQueryConstructor::default();
    n.query = Box::new(node_at(frame, query_slot));
    n.output = node_opt_at(frame, output_slot);
    n.format = node_opt_at(frame, format_slot);
    n.absent_on_null = true;
    n.location = loc;
    Node::JsonArrayQueryConstructor(Box::new(n))
}

/// `json_aggregate_func: JSON_OBJECTAGG '(' kv null-clause unique-clause
/// output ')'`（`JsonObjectAgg` + `JsonAggConstructor{output, agg_order:
/// NULL, location}`）。
pub fn json_object_agg(
    frame: &mut Frame,
    kv_slot: usize,
    absent_on_null: bool,
    unique: bool,
    output_slot: usize,
    loc: i32,
) -> Node {
    let mut c = ast::JsonAggConstructor::default();
    c.output = node_opt_at(frame, output_slot);
    c.agg_order = Vec::new();
    c.location = loc;
    let mut n = ast::JsonObjectAgg::default();
    n.constructor = Box::new(Node::JsonAggConstructor(Box::new(c)));
    n.arg = Box::new(node_at(frame, kv_slot));
    n.absent_on_null = absent_on_null;
    n.unique = unique;
    Node::JsonObjectAgg(Box::new(n))
}

/// `json_aggregate_func: JSON_ARRAYAGG '(' value order-by null-clause
/// output ')'`（`JsonArrayAgg` + `JsonAggConstructor{agg_order, output,
/// location}`；`order_slot` 为 `<list>` 槽，空形态 = 空列表 = 上游 NIL）。
pub fn json_array_agg(
    frame: &mut Frame,
    value_slot: usize,
    order_slot: usize,
    absent_on_null: bool,
    output_slot: usize,
    loc: i32,
) -> Node {
    let mut c = ast::JsonAggConstructor::default();
    c.output = node_opt_at(frame, output_slot);
    c.agg_order = list_at(frame, order_slot);
    c.location = loc;
    let mut n = ast::JsonArrayAgg::default();
    n.constructor = Box::new(Node::JsonAggConstructor(Box::new(c)));
    n.arg = Box::new(node_at(frame, value_slot));
    n.absent_on_null = absent_on_null;
    Node::JsonArrayAgg(Box::new(n))
}

/// `func_expr: json_aggregate_func filter_clause over_clause`：把
/// FILTER/OVER 写进 `JsonAggConstructor`（非 JSON 聚合产物返回 `None`）。
pub fn json_agg_filter_over(
    frame: &mut Frame,
    agg_slot: usize,
    filter_slot: usize,
    over_slot: Option<usize>,
) -> Option<Node> {
    let filter = node_at(frame, filter_slot);
    // 片 29.5：`<windef>` 通道堆承载，落 `JsonAggConstructor.over`（值字段）时移出堆。
    let over = over_slot.and_then(|s| frame[s - 1].windef.take()).map(|b| *b);
    let mut node = node_at(frame, agg_slot);
    let constructor: &mut ast::JsonAggConstructor = match node {
        Node::JsonObjectAgg(ref mut b) => match b.constructor.as_mut() {
            Node::JsonAggConstructor(c) => c,
            _ => return None,
        },
        Node::JsonArrayAgg(ref mut b) => match b.constructor.as_mut() {
            Node::JsonAggConstructor(c) => c,
            _ => return None,
        },
        _ => return None,
    };
    constructor.agg_filter = Box::new(filter);
    constructor.over = over;
    Some(node)
}

/// `a_expr IS [NOT] json_predicate_type_constraint
/// json_key_uniqueness_constraint_opt`（`makeJsonIsPredicate($1,
/// makeJsonFormat(DEFAULT, DEFAULT, -1), …, @1)`）。
pub fn json_is_predicate(
    frame: &mut Frame,
    expr_slot: usize,
    item_type: ast::JsonValueType,
    unique_keys: bool,
    loc: i32,
) -> Node {
    let expr = node_at(frame, expr_slot);
    let format = ast::make_json_format(ast::JsonFormatType::Default, ast::JsonEncoding::Default, -1);
    ast::make_json_is_predicate(expr, format, item_type, unique_keys, loc)
}

// ---- 第二十三片：DML/utility 补充（MERGE / TRUNCATE / COPY / CALL / DO /
// ---- 物化视图 / RECURSIVE VIEW / OF type / LIKE / SET CONSTRAINTS）------

/// `MergeStmt: opt_with_clause MERGE INTO relation_expr_opt_alias USING
/// table_ref ON a_expr merge_when_list`。
pub fn merge_stmt(
    frame: &mut Frame,
    with_slot: usize,
    rel_slot: usize,
    source_slot: usize,
    cond_slot: usize,
    whens_slot: usize,
) -> Node {
    let mut n = ast::MergeStmt::default();
    n.with_clause = match frame[with_slot - 1].with.take() {
        Some(node) => node,
        None => Box::new(ast::Node::Empty),
    };
    n.relation = *range_at(frame, rel_slot);
    n.source = Box::new(node_at(frame, source_slot));
    n.join_condition = Box::new(node_at(frame, cond_slot));
    n.merge_when_list = list_at(frame, whens_slot);
    Node::MergeStmt(Box::new(n))
}

/// `merge_when_clause` 的 UPDATE/DELETE/INSERT 形态：命令分支已由
/// `merge_update`/`merge_when_command`/`merge_insert` 构造，本步补
/// `matched`/`condition`（上游 `$n->matched = …; $n->condition = $m;`）。
/// 非 `MergeWhenClause` 产物返回 `None` 供动作侧拒绝。
pub fn merge_when_matched(
    frame: &mut Frame,
    matched: bool,
    cmd_slot: usize,
    cond_slot: usize,
) -> Option<Node> {
    let mut node = node_at(frame, cmd_slot);
    match node {
        Node::MergeWhenClause(ref mut n) => {
            n.matched = matched;
            n.condition = Box::new(node_at(frame, cond_slot));
            Some(node)
        }
        _ => None,
    }
}

/// `merge_when_clause` 的 `DO NOTHING` 形态（上游现造 `MergeWhenClause`）。
pub fn merge_when_nothing(frame: &mut Frame, matched: bool, cond_slot: usize) -> Node {
    let mut n = ast::MergeWhenClause::default();
    n.matched = matched;
    n.command_type = ast::CmdType::Nothing;
    n.condition = Box::new(node_at(frame, cond_slot));
    Node::MergeWhenClause(Box::new(n))
}

/// `merge_delete: DELETE_P` 与 `merge_insert: INSERT DEFAULT VALUES`
/// 共用的无载荷命令分支（`targetList = NIL; values = NIL`）。
pub fn merge_when_command(command_type: ast::CmdType) -> Node {
    let mut n = ast::MergeWhenClause::default();
    n.command_type = command_type;
    Node::MergeWhenClause(Box::new(n))
}

/// `merge_update: UPDATE SET set_clause_list`。
pub fn merge_update(frame: &mut Frame, set_slot: usize) -> Node {
    let mut n = ast::MergeWhenClause::default();
    n.command_type = ast::CmdType::Update;
    n.target_list = list_at(frame, set_slot);
    Node::MergeWhenClause(Box::new(n))
}

/// `merge_insert` 的四个 VALUES 形态 + `INSERT DEFAULT VALUES` 之外的
/// 载荷组合（`None` 槽位 = 该形态无该字段）。
pub fn merge_insert(
    frame: &mut Frame,
    override_slot: Option<usize>,
    cols_slot: Option<usize>,
    values_slot: Option<usize>,
) -> Node {
    let mut n = ast::MergeWhenClause::default();
    n.command_type = ast::CmdType::Insert;
    if let Some(s) = override_slot {
        n.r#override = ast::OverridingKind::from_code(ival_at(frame, s));
    }
    if let Some(s) = cols_slot {
        n.target_list = list_at(frame, s);
    }
    if let Some(s) = values_slot {
        n.values = list_at(frame, s);
    }
    Node::MergeWhenClause(Box::new(n))
}

/// `TruncateStmt: TRUNCATE opt_table relation_expr_list opt_restart_seqs
/// opt_drop_behavior`。
pub fn truncate_stmt(
    frame: &mut Frame,
    rels_slot: usize,
    restart_slot: usize,
    behavior_slot: usize,
) -> Node {
    let mut n = ast::TruncateStmt::default();
    n.relations = list_at(frame, rels_slot);
    n.restart_seqs = bool_at(frame, restart_slot);
    n.behavior = frame[behavior_slot - 1].dbehavior;
    Node::TruncateStmt(Box::new(n))
}

/// `CopyStmt` 表形态（`COPY [BINARY] rel [(cols)] FROM|TO … [WHERE …]`）：
/// 三个选项来源按上游顺序拼接（`opt_binary` → `copy_delimiter` →
/// `copy_options`）。
#[allow(clippy::too_many_arguments)]
pub fn copy_stmt_table(
    frame: &mut Frame,
    rel_slot: usize,
    cols_slot: usize,
    from_slot: usize,
    prog_slot: usize,
    file_slot: usize,
    delim_slot: usize,
    where_slot: usize,
    binary_slot: usize,
    options_slot: usize,
) -> Result<Node, (&'static str, usize)> {
    let mut n = ast::CopyStmt::default();
    let mut rel = range_at(frame, rel_slot);
    rel.inh = true;
    n.relation = Some(rel);
    n.attlist = list_at(frame, cols_slot);
    n.is_from = bool_at(frame, from_slot);
    n.is_program = bool_at(frame, prog_slot);
    let file = str_at(frame, file_slot);
    if !file.is_empty() {
        n.filename = Some(file);
    }
    if n.is_program && n.filename.is_none() {
        return Err(("STDIN/STDOUT not allowed with PROGRAM", file_slot));
    }
    let where_clause = node_at(frame, where_slot);
    if !n.is_from && !where_clause.is_empty() {
        return Err(("WHERE clause not allowed with COPY TO", where_slot));
    }
    n.where_clause = Box::new(where_clause);
    let mut options = Vec::new();
    let binary = node_at(frame, binary_slot);
    if !binary.is_empty() {
        options.push(binary);
    }
    let delim = node_at(frame, delim_slot);
    if !delim.is_empty() {
        options.push(delim);
    }
    options.extend(list_at(frame, options_slot));
    n.options = options;
    Ok(Node::CopyStmt(Box::new(n)))
}

/// `CopyStmt` 子查询形态（`COPY (query) TO …`）。
pub fn copy_stmt_query(
    frame: &mut Frame,
    query_slot: usize,
    prog_slot: usize,
    file_slot: usize,
    options_slot: usize,
) -> Result<Node, (&'static str, usize)> {
    let mut n = ast::CopyStmt::default();
    n.query = Box::new(node_at(frame, query_slot));
    n.is_from = false;
    n.is_program = bool_at(frame, prog_slot);
    let file = str_at(frame, file_slot);
    if !file.is_empty() {
        n.filename = Some(file);
    }
    if n.is_program && n.filename.is_none() {
        return Err(("STDIN/STDOUT not allowed with PROGRAM", file_slot));
    }
    n.options = list_at(frame, options_slot);
    Ok(Node::CopyStmt(Box::new(n)))
}

/// `makeDefElem(name, makeString(value), @loc)`（COPY 旧式字符串选项）。
pub fn copy_flag_option(name: &str, value: &str, loc: i32) -> Node {
    ast::make_def_elem(name, Node::String(value.to_string()), loc)
}

/// `makeDefElem(name, makeBoolean(v), @loc)`（FREEZE / HEADER）。
pub fn copy_bool_option(name: &str, v: bool, loc: i32) -> Node {
    ast::make_def_elem(name, ast::make_boolean(v), loc)
}

/// `makeDefElem(name, makeString($s), @loc)`（槽位版：DELIMITER/NULL/QUOTE/
/// ESCAPE/ENCODING 与 DO 的 as/language 共用）。
pub fn copy_str_option(frame: &mut Frame, slot: usize, name: &str, loc: i32) -> Node {
    let s = str_at(frame, slot);
    ast::make_def_elem(name, Node::String(s), loc)
}

/// `makeDefElem(name, (Node *) $list, @loc)`（FORCE QUOTE/NOT NULL/NULL 的
/// 列名列表形态）。
pub fn copy_list_option_at(frame: &mut Frame, name: &str, slot: usize, loc: i32) -> Node {
    let items = list_at(frame, slot);
    ast::make_def_elem(name, Node::List(items), loc)
}

/// `makeDefElem(name, makeNode(A_Star), @loc)`（`FORCE QUOTE *`）。
pub fn copy_star_option(name: &str, loc: i32) -> Node {
    ast::make_def_elem(name, Node::AStar, loc)
}

/// `copy_generic_opt_elem: ColLabel copy_generic_opt_arg`
/// （`makeDefElem($1, $2, @1)`）。
pub fn copy_generic_opt_elem(frame: &mut Frame, name_slot: usize, arg_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let arg = node_at(frame, arg_slot);
    ast::make_def_elem(&name, arg, loc)
}

/// `ConstraintsSetStmt: SET CONSTRAINTS constraints_set_list
/// constraints_set_mode`（`ALL` 的空列表 = 上游 NIL）。
pub fn constraints_set(frame: &mut Frame, list_slot: usize, mode_slot: usize) -> Node {
    let mut n = ast::ConstraintsSetStmt::default();
    n.constraints = list_at(frame, list_slot);
    n.deferred = bool_at(frame, mode_slot);
    Node::ConstraintsSetStmt(Box::new(n))
}

/// `CallStmt: CALL func_application`。
pub fn call_stmt(frame: &mut Frame, func_slot: usize) -> Node {
    let mut n = ast::CallStmt::default();
    n.func_call = Box::new(node_at(frame, func_slot));
    Node::CallStmt(Box::new(n))
}

/// `DoStmt: DO dostmt_opt_list`。
pub fn do_stmt(frame: &mut Frame, args_slot: usize) -> Node {
    let mut n = ast::DoStmt::default();
    n.args = list_at(frame, args_slot);
    Node::DoStmt(Box::new(n))
}

/// `create_mv_target: qualified_name opt_column_list
/// table_access_method_clause opt_reloptions OptTableSpace`（`IntoClause`，
/// `viewQuery = NULL` / `skipData = false` / `onCommit = NOOP`）。
pub fn create_mv_target(
    frame: &mut Frame,
    rel_slot: usize,
    cols_slot: usize,
    am_slot: usize,
    opts_slot: usize,
    tsp_slot: usize,
) -> Option<Box<Node>> {
    let mut rel = range_at(frame, rel_slot);
    rel.inh = true;
    let am = str_at(frame, am_slot);
    let tsp = str_at(frame, tsp_slot);
    let mut into = ast::IntoClause::default();
    into.rel = *rel;
    into.col_names = list_at(frame, cols_slot);
    into.access_method = if am.is_empty() { None } else { Some(am) };
    into.options = list_at(frame, opts_slot);
    into.on_commit = ast::OnCommitAction::Noop;
    into.table_space_name = if tsp.is_empty() { None } else { Some(tsp) };
    into.view_query = Box::new(ast::Node::Empty);
    into.skip_data = false;
    Some(Box::new(Node::IntoClause(Box::new(into))))
}

/// `CreateMatViewStmt`（上游 cram 进 `CreateTableAsStmt`：
/// `objtype = OBJECT_MATVIEW`，`relpersistence`/`skipData` 塞进 IntoClause）。
/// `into` 槽非 `IntoClause` 时返回错误供动作侧拒绝（语法上不可达）。
pub fn create_matview(
    frame: &mut Frame,
    persistence_slot: usize,
    into_slot: usize,
    query_slot: usize,
    with_data_slot: usize,
    if_not_exists: bool,
) -> Result<Node, &'static str> {
    let into = match frame[into_slot - 1].into.take() {
        Some(node) => match *node {
            ast::Node::IntoClause(b) => *b,
            _ => return Err("CREATE MATERIALIZED VIEW target is not supported"),
        },
        None => return Err("CREATE MATERIALIZED VIEW target is not supported"),
    };
    let mut into = into;
    into.rel.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    into.skip_data = !bool_at(frame, with_data_slot);
    let mut n = ast::CreateTableAsStmt::default();
    n.query = Box::new(node_at(frame, query_slot));
    n.into = Box::new(ast::Node::IntoClause(Box::new(into)));
    n.objtype = ast::ObjectType::MatView;
    n.is_select_into = false;
    n.if_not_exists = if_not_exists;
    Ok(Node::CreateTableAsStmt(Box::new(n)))
}

/// `RefreshMatViewStmt: REFRESH MATERIALIZED VIEW opt_concurrently
/// qualified_name opt_with_data`。
pub fn refresh_matview(
    frame: &mut Frame,
    concurrent_slot: usize,
    rel_slot: usize,
    with_data_slot: usize,
) -> Node {
    let mut rel = range_at(frame, rel_slot);
    rel.inh = true;
    let mut n = ast::RefreshMatViewStmt::default();
    n.concurrent = bool_at(frame, concurrent_slot);
    n.relation = *rel;
    n.skip_data = !bool_at(frame, with_data_slot);
    Node::RefreshMatViewStmt(Box::new(n))
}

/// 上游 `makeRecursiveViewSelect(relname, aliases, query)`（gram.y）：
/// `WITH RECURSIVE relname (aliases) AS query SELECT alias, … FROM relname`。
/// 全部合成位置为 `-1`（上游 `makeColumnRef(…, NIL, -1, 0)` 等）。
fn recursive_view_select(relname: &str, aliases: &[Node], query: Node) -> Node {
    let mut cte = ast::CommonTableExpr::default();
    cte.ctename = relname.to_string();
    cte.aliascolnames = aliases.to_vec();
    cte.ctematerialized = ast::CTEMaterialize::Default;
    cte.ctequery = Box::new(query);
    cte.location = -1;
    let mut w = ast::WithClause::default();
    w.recursive = true;
    w.ctes = vec![ast::Node::CommonTableExpr(Box::new(cte))];
    w.location = -1;
    let mut tl = Vec::with_capacity(aliases.len());
    for a in aliases {
        let Node::String(col) = a else {
            continue;
        };
        let mut cr = ast::ColumnRef::default();
        cr.fields = vec![Node::String(col.clone())];
        cr.location = -1;
        let mut rt = ast::ResTarget::default();
        rt.val = Box::new(Node::ColumnRef(cr));
        rt.location = -1;
        tl.push(ast::Node::ResTarget(rt));
    }
    let mut rv = ast::RangeVar::default();
    rv.relname = relname.to_string();
    rv.inh = true;
    rv.location = -1;
    let mut s = ast::SelectStmt::default();
    s.with_clause = Box::new(ast::Node::WithClause(Box::new(w)));
    s.target_list = tl;
    s.from_clause = vec![ast::Node::RangeVar(rv)];
    Node::SelectStmt(Box::new(s))
}

/// `CREATE [OR REPLACE] [OptTemp] VIEW qname opt_column_list opt_reloptions
/// AS SelectStmt opt_check_option`（普通视图形态；`view.relpersistence`
/// 取 `OptTemp`：`'p'/'t'/'u'`；`options`/`withCheckOption` 直落字段）。
#[allow(clippy::too_many_arguments)]
pub fn view_stmt(
    frame: &mut Frame,
    persistence_slot: usize,
    name_slot: usize,
    aliases_slot: usize,
    opts_slot: usize,
    query_slot: usize,
    check_slot: usize,
    replace: bool,
) -> Node {
    let mut view = range_at(frame, name_slot);
    view.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    let aliases = list_at(frame, aliases_slot);
    let query = node_at(frame, query_slot);
    let mut n = ast::ViewStmt::default();
    n.view = *view;
    n.aliases = aliases;
    n.query = Box::new(query);
    n.replace = replace;
    n.options = list_at(frame, opts_slot);
    n.with_check_option = ival_at(frame, check_slot) as i32;
    Node::ViewStmt(Box::new(n))
}

/// `CREATE [OR REPLACE] [OptTemp] RECURSIVE VIEW qname '(' columnList ')'
/// opt_reloptions AS SelectStmt opt_check_option`（`makeRecursiveViewSelect`
/// 改写 + 本镜像的 `ViewStmt.recursive` 标记，见 DEVIATIONS D-43）。
/// 上游语义层对 recursive 视图的 `WITH CHECK OPTION` 给出专属文案，
/// 本镜像在该动作内同样拒绝（错误位置由动作侧使用 `@opt_check_option`）。
#[allow(clippy::too_many_arguments)]
pub fn recursive_view_stmt(
    frame: &mut Frame,
    persistence_slot: usize,
    name_slot: usize,
    cols_slot: usize,
    opts_slot: usize,
    query_slot: usize,
    check_slot: usize,
    replace: bool,
) -> Result<Node, &'static str> {
    let mut view = range_at(frame, name_slot);
    view.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    let aliases = list_at(frame, cols_slot);
    let relname = view.relname.clone();
    let query = node_at(frame, query_slot);
    let with_check_option = ival_at(frame, check_slot) as i32;
    if with_check_option != ast::NO_CHECK_OPTION {
        return Err("WITH CHECK OPTION not supported on recursive views");
    }
    let mut n = ast::ViewStmt::default();
    n.view = *view;
    n.aliases = aliases.clone();
    n.query = Box::new(recursive_view_select(&relname, &aliases, query));
    n.replace = replace;
    n.options = list_at(frame, opts_slot);
    n.with_check_option = with_check_option;
    n.recursive = true;
    Ok(Node::ViewStmt(Box::new(n)))
}

/// `CreateStmt` 的 `OF any_name` 形态（`ofTypename =
/// makeTypeNameFromNameList($names)`——`names` 折叠为单个点分字符串，
/// `location` 指向类型名）。
#[allow(clippy::too_many_arguments)]
pub fn create_table_of_type(
    frame: &mut Frame,
    persistence_slot: usize,
    rel_slot: usize,
    names_slot: usize,
    elts_slot: usize,
    partspec_slot: usize,
    am_slot: usize,
    opts_slot: usize,
    oncommit_slot: usize,
    tsp_slot: usize,
    if_not_exists: bool,
    names_loc: i32,
) -> Node {
    let mut relation = range_at(frame, rel_slot);
    relation.relpersistence = ival_at(frame, persistence_slot) as u8 as char;
    relation.inh = true;
    let am = str_at(frame, am_slot);
    let tsp = str_at(frame, tsp_slot);
    let partspec = frame[partspec_slot - 1].partspec.take();
    // 上游 NameListToString：点分连接（元素已是 Node::String）。
    let parts = list_at(frame, names_slot);
    let joined = parts
        .iter()
        .map(|p| match p {
            Node::String(s) => s.clone(),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join(".");
    let mut of_typename = ast::TypeName::default();
    of_typename.names = vec![Node::String(joined)];
    of_typename.location = names_loc;
    let mut n = ast::CreateStmt::default();
    n.relation = *relation;
    n.table_elts = list_at(frame, elts_slot);
    n.inh_relations = Vec::new();
    n.part_spec = partspec.unwrap_or_else(|| Box::new(ast::Node::Empty));
    n.of_typename = Some(of_typename);
    n.constraints = Vec::new();
    n.access_method = if am.is_empty() { None } else { Some(am) };
    n.options = list_at(frame, opts_slot);
    n.oncommit = frame[oncommit_slot - 1].oncommit;
    n.tablespacename = if tsp.is_empty() { None } else { Some(tsp) };
    n.if_not_exists = if_not_exists;
    Node::CreateStmt(Box::new(n))
}

/// `TableLikeClause: LIKE qualified_name TableLikeOptionList`
/// （`options` 为位掩码；`relationOid` 恒 `InvalidOid` = 0）。
pub fn table_like_clause(frame: &mut Frame, rel_slot: usize, opts_slot: usize) -> Node {
    let mut rel = range_at(frame, rel_slot);
    rel.inh = true;
    let mut n = ast::TableLikeClause::default();
    n.relation = *rel;
    n.options = ival_at(frame, opts_slot);
    Node::TableLikeClause(Box::new(n))
}

// ---- 第二十四片：函数 / 过程 / 聚合 / 操作符 / CAST / TRANSFORM --------

/// 透传帧槽的 `<node>`（避免 `$$ = $N` 在 `yyparse` 帧生成整 union sret 槽）。
pub fn take_node(frame: &mut Frame, slot: usize) -> Node {
    node_at(frame, slot)
}

/// 透传帧槽的 `<list>`（同上）。
pub fn take_list(frame: &mut Frame, slot: usize) -> Vec<Node> {
    list_at(frame, slot)
}

/// 透传帧槽的 `<typnam>`（同上；片 29.5 返回 `Box<TypeName>`）。
pub fn take_typnam(frame: &mut Frame, slot: usize) -> Box<ast::TypeName> {
    typnam_at(frame, slot)
}

/// 透传帧槽的 `<str>`（第二十六片）。
pub fn take_str(frame: &mut Frame, slot: usize) -> String {
    str_at(frame, slot)
}

/// 透传帧槽的 `<boolean>`（第二十六片）。
pub fn take_bool(frame: &mut Frame, slot: usize) -> bool {
    bool_at(frame, slot)
}

/// 透传帧槽的 `<range>`（第二十六片；片 29.5 返回 `Box<RangeVar>`）。
pub fn take_range(frame: &mut Frame, slot: usize) -> Box<ast::RangeVar> {
    range_at(frame, slot)
}

/// `def_arg` / `operator_def_arg`: `func_type` → `Node::TypeName`。
pub fn def_arg_typename(frame: &mut Frame, slot: usize) -> Node {
    Node::TypeName(typnam_at(frame, slot))
}

/// `Typename: SETOF SimpleTypename opt_array_bounds`。
pub fn typename_setof_bounds(
    frame: &mut Frame,
    tn_slot: usize,
    bounds_slot: usize,
) -> Box<ast::TypeName> {
    let mut t = typnam_at(frame, tn_slot);
    t.array_bounds = list_at(frame, bounds_slot);
    t.setof = true;
    t
}

/// `Typename: SETOF SimpleTypename ARRAY '[' Iconst ']'`。
pub fn typename_setof_array_n(
    frame: &mut Frame,
    tn_slot: usize,
    len_slot: usize,
) -> Box<ast::TypeName> {
    let mut t = typnam_at(frame, tn_slot);
    let n = ival_at(frame, len_slot);
    t.array_bounds = vec![ast::make_int_const(n, -1)];
    t.setof = true;
    t
}

/// `Typename: SETOF SimpleTypename ARRAY`。
pub fn typename_setof_array(frame: &mut Frame, tn_slot: usize) -> Box<ast::TypeName> {
    let mut t = typnam_at(frame, tn_slot);
    t.array_bounds = vec![ast::make_int_const(-1, -1)];
    t.setof = true;
    t
}

/// `func_type: [SETOF] type_function_name attrs '%' TYPE_P`。
pub fn func_type_pct(
    frame: &mut Frame,
    head_slot: usize,
    attrs_slot: usize,
    setof: bool,
    loc: i32,
) -> Box<ast::TypeName> {
    let head = str_at(frame, head_slot);
    let attrs = list_at(frame, attrs_slot);
    let mut names = Vec::with_capacity(attrs.len() + 1);
    names.push(Node::String(head));
    names.extend(attrs);
    let mut t = ast::type_name_from_names(names, loc);
    t.pct_type = true;
    t.setof = setof;
    Box::new(t)
}

/// `func_arg` 五形态统一构造 `FunctionParameter`。
pub fn func_arg(
    frame: &mut Frame,
    mode_slot: Option<usize>,
    name_slot: Option<usize>,
    type_slot: usize,
) -> Node {
    let mode = mode_slot
        .map(|s| ast::FunctionParameterMode::from_code(ival_at(frame, s)))
        .unwrap_or(ast::FunctionParameterMode::Default);
    let name = name_slot.map(|s| str_at(frame, s));
    let arg_type = *typnam_at(frame, type_slot);
    Node::FunctionParameter(Box::new(ast::FunctionParameter {
        name,
        arg_type,
        mode,
        defexpr: Box::new(Node::Empty),
    }))
}

/// `func_arg_with_default`: `func_arg (DEFAULT|'=') a_expr`。
pub fn func_arg_with_default(frame: &mut Frame, arg_slot: usize, def_slot: usize) -> Node {
    let mut arg = node_at(frame, arg_slot);
    let defexpr = node_at(frame, def_slot);
    if let Node::FunctionParameter(ref mut fp) = arg {
        fp.defexpr = Box::new(defexpr);
    }
    arg
}

/// `table_func_column: param_name func_type`。
pub fn table_func_column(frame: &mut Frame, name_slot: usize, type_slot: usize) -> Node {
    let name = str_at(frame, name_slot);
    let arg_type = *typnam_at(frame, type_slot);
    Node::FunctionParameter(Box::new(ast::FunctionParameter {
        name: Some(name),
        arg_type,
        mode: ast::FunctionParameterMode::Table,
        defexpr: Box::new(Node::Empty),
    }))
}

/// `aggr_arg: func_arg`（上游校验：聚合不允许 OUT/INOUT 参数）。
pub fn aggr_arg(frame: &mut Frame, arg_slot: usize) -> Result<Node, &'static str> {
    let arg = node_at(frame, arg_slot);
    let mode = match &arg {
        Node::FunctionParameter(fp) => fp.mode,
        _ => return Err("aggregates cannot have output arguments"),
    };
    if !matches!(
        mode,
        ast::FunctionParameterMode::Default
            | ast::FunctionParameterMode::In
            | ast::FunctionParameterMode::Variadic
    ) {
        return Err("aggregates cannot have output arguments");
    }
    Ok(arg)
}

/// 上游 `extractArgTypes(parameters)`：从 `FunctionParameter` 列表提取非 OUT/TABLE
/// 参数的类型名列表（`Node::TypeName`）。
fn extract_arg_types(params: &[Node]) -> Vec<Node> {
    let mut result = Vec::new();
    for p in params {
        if let Node::FunctionParameter(fp) = p {
            if fp.mode != ast::FunctionParameterMode::Out
                && fp.mode != ast::FunctionParameterMode::Table
            {
                result.push(Node::TypeName(Box::new(fp.arg_type.clone())));
            }
        }
    }
    result
}

/// 镜像上游 `equal()` 对 `TypeName` 的比较（忽略 `location` 字节偏移）。
fn node_equal_ignoring_loc(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::AConst(ca), Node::AConst(cb)) => {
            ca.ival == cb.ival
                && ca.fval == cb.fval
                && ca.sval == cb.sval
                && ca.bool == cb.bool
                && ca.bsval == cb.bsval
                && ca.isnull == cb.isnull
        }
        (Node::TypeName(ta), Node::TypeName(tb)) => type_name_equal_ignoring_loc(ta, tb),
        (Node::List(la), Node::List(lb)) => {
            la.len() == lb.len()
                && la
                    .iter()
                    .zip(lb.iter())
                    .all(|(x, y)| node_equal_ignoring_loc(x, y))
        }
        _ => a == b,
    }
}

fn type_name_equal_ignoring_loc(a: &ast::TypeName, b: &ast::TypeName) -> bool {
    a.names == b.names
        && a.type_oid == b.type_oid
        && a.setof == b.setof
        && a.pct_type == b.pct_type
        && a.typemod == b.typemod
        && a.typmods.len() == b.typmods.len()
        && a.typmods
            .iter()
            .zip(b.typmods.iter())
            .all(|(x, y)| node_equal_ignoring_loc(x, y))
        && a.array_bounds.len() == b.array_bounds.len()
        && a.array_bounds
            .iter()
            .zip(b.array_bounds.iter())
            .all(|(x, y)| node_equal_ignoring_loc(x, y))
}

/// `aggr_args: '(' '*' ')'` → `[List([]), Integer(-1)]`。
pub fn aggr_args_star() -> Vec<Node> {
    vec![Node::List(Vec::new()), ast::make_int_const(-1, -1)]
}

/// `aggr_args: '(' aggr_args_list ')'` → `[List(args), Integer(-1)]`。
pub fn aggr_args_plain(frame: &mut Frame, list_slot: usize) -> Vec<Node> {
    let args = list_at(frame, list_slot);
    vec![Node::List(args), ast::make_int_const(-1, -1)]
}

/// `aggr_args: '(' ORDER BY aggr_args_list ')'` → `[List(args), Integer(0)]`。
pub fn aggr_args_ordered_only(frame: &mut Frame, list_slot: usize) -> Vec<Node> {
    let args = list_at(frame, list_slot);
    vec![Node::List(args), ast::make_int_const(0, -1)]
}

/// 上游 `makeOrderedSetArgs(directargs, orderedargs)` 镜像。
pub fn make_ordered_set_args(
    frame: &mut Frame,
    direct_slot: usize,
    ordered_slot: usize,
) -> Result<Vec<Node>, &'static str> {
    let mut direct = list_at(frame, direct_slot);
    let mut ordered = list_at(frame, ordered_slot);
    if let Some(Node::FunctionParameter(lastd)) = direct.last() {
        if lastd.mode == ast::FunctionParameterMode::Variadic {
            let valid = if ordered.len() == 1 {
                match &ordered[0] {
                    Node::FunctionParameter(firsto) => {
                        firsto.mode == ast::FunctionParameterMode::Variadic
                            && type_name_equal_ignoring_loc(&lastd.arg_type, &firsto.arg_type)
                    }
                    _ => false,
                }
            } else {
                false
            };
            if !valid {
                return Err(
                    "an ordered-set aggregate with a VARIADIC direct argument must have one VARIADIC aggregated argument of the same data type",
                );
            }
            ordered.clear();
        }
    }
    let ndirect = direct.len() as i64;
    direct.extend(ordered);
    Ok(vec![Node::List(direct), ast::make_int_const(ndirect, -1)])
}

/// `function_with_argtypes: func_name func_args`。
pub fn func_with_argtypes(frame: &mut Frame, name_slot: usize, args_slot: usize) -> Node {
    let objname = list_at(frame, name_slot);
    let objfuncargs = list_at(frame, args_slot);
    let objargs = extract_arg_types(&objfuncargs);
    Node::ObjectWithArgs(Box::new(ast::ObjectWithArgs {
        objname,
        objargs,
        objfuncargs,
        args_unspecified: false,
    }))
}

/// `function_with_argtypes: type_func_name_keyword | ColId`（省略参数括号形态；
/// `from_keyword` 为 true 时读 `.keyword` 通道，遵循 D-41 纪律）。
pub fn func_with_argtypes_name(frame: &mut Frame, slot: usize, from_keyword: bool) -> Node {
    let name = if from_keyword {
        ::std::mem::take(&mut frame[slot - 1].keyword)
    } else {
        str_at(frame, slot)
    };
    Node::ObjectWithArgs(Box::new(ast::ObjectWithArgs {
        objname: vec![Node::String(name)],
        objargs: Vec::new(),
        objfuncargs: Vec::new(),
        args_unspecified: true,
    }))
}

/// `function_with_argtypes: ColId indirection`（上游 `check_func_name` 校验）。
pub fn func_with_argtypes_ind(
    frame: &mut Frame,
    head_slot: usize,
    ind_slot: usize,
) -> Result<Node, &'static str> {
    let head = str_at(frame, head_slot);
    let ind = list_at(frame, ind_slot);
    if !ind.iter().all(|part| matches!(part, Node::String(_))) {
        return Err("syntax error");
    }
    let mut objname = Vec::with_capacity(ind.len() + 1);
    objname.push(Node::String(head));
    objname.extend(ind);
    Ok(Node::ObjectWithArgs(Box::new(ast::ObjectWithArgs {
        objname,
        objargs: Vec::new(),
        objfuncargs: Vec::new(),
        args_unspecified: true,
    })))
}

/// `aggregate_with_argtypes: func_name aggr_args`。
pub fn aggr_with_argtypes(frame: &mut Frame, name_slot: usize, aggr_args_slot: usize) -> Node {
    let objname = list_at(frame, name_slot);
    let mut aggr_args = list_at(frame, aggr_args_slot);
    let objfuncargs = match aggr_args.first_mut() {
        Some(Node::List(items)) => ::std::mem::take(items),
        _ => Vec::new(),
    };
    let objargs = extract_arg_types(&objfuncargs);
    Node::ObjectWithArgs(Box::new(ast::ObjectWithArgs {
        objname,
        objargs,
        objfuncargs,
        args_unspecified: false,
    }))
}

/// `oper_argtypes` 三有效形态：`None` 槽位对应 `NONE`（上游 `NULL` = `Node::Empty`）。
pub fn oper_argtypes(
    frame: &mut Frame,
    left_slot: Option<usize>,
    right_slot: Option<usize>,
) -> Vec<Node> {
    let left = match left_slot {
        Some(s) => Node::TypeName(typnam_at(frame, s)),
        None => Node::Empty,
    };
    let right = match right_slot {
        Some(s) => Node::TypeName(typnam_at(frame, s)),
        None => Node::Empty,
    };
    vec![left, right]
}

/// `operator_with_argtypes: any_operator oper_argtypes`。
pub fn oper_with_argtypes(frame: &mut Frame, name_slot: usize, args_slot: usize) -> Node {
    let objname = list_at(frame, name_slot);
    let objargs = list_at(frame, args_slot);
    Node::ObjectWithArgs(Box::new(ast::ObjectWithArgs {
        objname,
        objargs,
        objfuncargs: Vec::new(),
        args_unspecified: false,
    }))
}

/// `CreateFunctionStmt` 普通/无 RETURNS/PROCEDURE 三形态。
#[allow(clippy::too_many_arguments)]
pub fn create_function(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    params_slot: usize,
    ret_slot: Option<usize>,
    opts_slot: usize,
    body_slot: usize,
    is_procedure: bool,
) -> Node {
    let mut n = ast::CreateFunctionStmt::default();
    n.is_procedure = is_procedure;
    n.replace = bool_at(frame, replace_slot);
    n.funcname = list_at(frame, name_slot);
    n.parameters = list_at(frame, params_slot);
    n.return_type = ret_slot.map(|s| *typnam_at(frame, s));
    n.options = list_at(frame, opts_slot);
    n.sql_body = Box::new(node_at(frame, body_slot));
    Node::CreateFunctionStmt(Box::new(n))
}

/// `CreateFunctionStmt` 的 `RETURNS TABLE '(' table_func_column_list ')'` 形态
/// （镜像上游 `mergeTableFuncParameters` 与 `TableFuncTypeName`）。
#[allow(clippy::too_many_arguments)]
pub fn create_table_function(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    params_slot: usize,
    cols_slot: usize,
    opts_slot: usize,
    body_slot: usize,
    table_loc: i32,
) -> Result<Node, &'static str> {
    let mut params = list_at(frame, params_slot);
    let cols = list_at(frame, cols_slot);
    // mergeTableFuncParameters：显式 OUT / INOUT 不允许出现在 TABLE 函数中。
    for p in &params {
        if let Node::FunctionParameter(fp) = p {
            if !matches!(
                fp.mode,
                ast::FunctionParameterMode::Default
                    | ast::FunctionParameterMode::In
                    | ast::FunctionParameterMode::Variadic
            ) {
                return Err("OUT and INOUT arguments aren't allowed in TABLE functions");
            }
        }
    }
    // TableFuncTypeName：单列返回 SETOF 该列类型，多列返回 SETOF pg_catalog.record。
    let mut ret_type = if cols.len() == 1 {
        match &cols[0] {
            Node::FunctionParameter(fp) => fp.arg_type.clone(),
            _ => ast::system_type_name("record", table_loc),
        }
    } else {
        ast::system_type_name("record", table_loc)
    };
    ret_type.setof = true;
    ret_type.location = table_loc;
    params.extend(cols);

    let mut n = ast::CreateFunctionStmt::default();
    n.is_procedure = false;
    n.replace = bool_at(frame, replace_slot);
    n.funcname = list_at(frame, name_slot);
    n.parameters = params;
    n.return_type = Some(ret_type);
    n.options = list_at(frame, opts_slot);
    n.sql_body = Box::new(node_at(frame, body_slot));
    Ok(Node::CreateFunctionStmt(Box::new(n)))
}

/// `func_as: Sconst` → `[Node::String(s)]`。
pub fn func_as_1(frame: &mut Frame, s_slot: usize) -> Vec<Node> {
    vec![Node::String(str_at(frame, s_slot))]
}

/// `func_as: Sconst ',' Sconst` → `[Node::String(s1), Node::String(s2)]`。
pub fn func_as_2(frame: &mut Frame, s1_slot: usize, s2_slot: usize) -> Vec<Node> {
    vec![
        Node::String(str_at(frame, s1_slot)),
        Node::String(str_at(frame, s2_slot)),
    ]
}

/// `ReturnStmt: RETURN a_expr`。
pub fn return_stmt(frame: &mut Frame, expr_slot: usize) -> Node {
    Node::ReturnStmt(Box::new(ast::ReturnStmt {
        returnval: Box::new(node_at(frame, expr_slot)),
    }))
}

/// `opt_routine_body: BEGIN_P ATOMIC routine_body_stmt_list END_P`
/// （上游以单元素外层列表 `list_make1($3)` 区分空复合体与无体）。
pub fn routine_body_compound(frame: &mut Frame, list_slot: usize) -> Node {
    Node::List(vec![Node::List(list_at(frame, list_slot))])
}

/// `routine_body_stmt_list: routine_body_stmt_list routine_body_stmt ';'`
/// （与 `stmtmulti` 一致，丢弃空语句）。
pub fn routine_body_push(frame: &mut Frame, list_slot: usize, stmt_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    let stmt = node_at(frame, stmt_slot);
    if !stmt.is_empty() {
        list.push(stmt);
    }
    list
}

/// `AlterFunctionStmt` 三形态（FUNCTION / PROCEDURE / ROUTINE）。
pub fn alter_function(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    func_slot: usize,
    actions_slot: usize,
) -> Node {
    let func = match node_at(frame, func_slot) {
        Node::ObjectWithArgs(b) => *b,
        _ => ast::ObjectWithArgs::default(),
    };
    Node::AlterFunctionStmt(Box::new(ast::AlterFunctionStmt {
        objtype,
        func,
        actions: list_at(frame, actions_slot),
    }))
}

/// `DefineStmt: CREATE [OR REPLACE] AGGREGATE func_name aggr_args definition`。
pub fn define_aggregate(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    args_slot: usize,
    def_slot: usize,
) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Aggregate,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: list_at(frame, args_slot),
        definition: list_at(frame, def_slot),
        if_not_exists: false,
        replace: bool_at(frame, replace_slot),
    }))
}

/// `DefineStmt: CREATE [OR REPLACE] AGGREGATE func_name old_aggr_definition`。
pub fn define_old_aggregate(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    def_slot: usize,
) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Aggregate,
        oldstyle: true,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: list_at(frame, def_slot),
        if_not_exists: false,
        replace: bool_at(frame, replace_slot),
    }))
}

/// `DefineStmt: CREATE OPERATOR any_operator definition`。
pub fn define_operator(frame: &mut Frame, name_slot: usize, def_slot: usize) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Operator,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: list_at(frame, def_slot),
        if_not_exists: false,
        replace: false,
    }))
}

/// `AlterOperatorStmt: ALTER OPERATOR operator_with_argtypes SET '(' operator_def_list ')'`。
pub fn alter_operator(frame: &mut Frame, oper_slot: usize, opts_slot: usize) -> Node {
    let opername = match node_at(frame, oper_slot) {
        Node::ObjectWithArgs(b) => *b,
        _ => ast::ObjectWithArgs::default(),
    };
    Node::AlterOperatorStmt(Box::new(ast::AlterOperatorStmt {
        opername,
        options: list_at(frame, opts_slot),
    }))
}

/// `RemoveFuncStmt` / `RemoveAggrStmt` / `RemoveOperStmt` → `DropStmt`。
pub fn drop_objwithargs(
    frame: &mut Frame,
    remove_type: ast::ObjectType,
    objs_slot: usize,
    beh_slot: usize,
    missing_ok: bool,
) -> Node {
    Node::DropStmt(Box::new(ast::DropStmt {
        remove_type,
        objects: list_at(frame, objs_slot),
        behavior: frame[beh_slot - 1].dbehavior,
        missing_ok,
        concurrent: false,
    }))
}

/// `CreateCastStmt` 三形态（WITH FUNCTION / WITHOUT FUNCTION / WITH INOUT）。
pub fn create_cast(
    frame: &mut Frame,
    src_slot: usize,
    tgt_slot: usize,
    func_slot: Option<usize>,
    ctx_slot: usize,
    inout: bool,
) -> Node {
    let sourcetype = *typnam_at(frame, src_slot);
    let targettype = *typnam_at(frame, tgt_slot);
    let func = func_slot.and_then(|s| match node_at(frame, s) {
        Node::ObjectWithArgs(b) => Some(*b),
        _ => None,
    });
    let context = ast::CoercionContext::from_code(ival_at(frame, ctx_slot));
    Node::CreateCastStmt(Box::new(ast::CreateCastStmt {
        sourcetype,
        targettype,
        func,
        context,
        inout,
    }))
}

/// `DropCastStmt` → `DropStmt { removeType = OBJECT_CAST, objects = [[src, tgt]] }`。
pub fn drop_cast(
    frame: &mut Frame,
    if_exists_slot: usize,
    src_slot: usize,
    tgt_slot: usize,
    beh_slot: usize,
) -> Node {
    let missing_ok = bool_at(frame, if_exists_slot);
    let src = Node::TypeName(typnam_at(frame, src_slot));
    let tgt = Node::TypeName(typnam_at(frame, tgt_slot));
    Node::DropStmt(Box::new(ast::DropStmt {
        remove_type: ast::ObjectType::Cast,
        objects: vec![Node::List(vec![src, tgt])],
        behavior: frame[beh_slot - 1].dbehavior,
        missing_ok,
        concurrent: false,
    }))
}

/// `transform_element_list` 四形态 → 二元列表 `[fromsql_or_Empty, tosql_or_Empty]`。
pub fn transform_elements(
    frame: &mut Frame,
    from_slot: Option<usize>,
    to_slot: Option<usize>,
) -> Vec<Node> {
    let from = from_slot.map(|s| node_at(frame, s)).unwrap_or(Node::Empty);
    let to = to_slot.map(|s| node_at(frame, s)).unwrap_or(Node::Empty);
    vec![from, to]
}

/// `CreateTransformStmt`。
pub fn create_transform(
    frame: &mut Frame,
    replace_slot: usize,
    tn_slot: usize,
    lang_slot: usize,
    elems_slot: usize,
) -> Node {
    let replace = bool_at(frame, replace_slot);
    let type_name = *typnam_at(frame, tn_slot);
    let lang = str_at(frame, lang_slot);
    let mut elems = list_at(frame, elems_slot);
    let fromsql = elems
        .get_mut(0)
        .and_then(|n| match ::std::mem::take(n) {
            Node::ObjectWithArgs(b) => Some(*b),
            _ => None,
        });
    let tosql = elems
        .get_mut(1)
        .and_then(|n| match ::std::mem::take(n) {
            Node::ObjectWithArgs(b) => Some(*b),
            _ => None,
        });
    Node::CreateTransformStmt(Box::new(ast::CreateTransformStmt {
        replace,
        type_name,
        lang,
        fromsql,
        tosql,
    }))
}

/// `DropTransformStmt` → `DropStmt { removeType = OBJECT_TRANSFORM, objects = [[type, lang]] }`。
pub fn drop_transform(
    frame: &mut Frame,
    if_exists_slot: usize,
    tn_slot: usize,
    lang_slot: usize,
    beh_slot: usize,
) -> Node {
    let missing_ok = bool_at(frame, if_exists_slot);
    let tn = Node::TypeName(typnam_at(frame, tn_slot));
    let lang = Node::String(str_at(frame, lang_slot));
    Node::DropStmt(Box::new(ast::DropStmt {
        remove_type: ast::ObjectType::Transform,
        objects: vec![Node::List(vec![tn, lang])],
        behavior: frame[beh_slot - 1].dbehavior,
        missing_ok,
        concurrent: false,
    }))
}

// ---- 第二十五片：类型 / 枚举 / 范围 / 壳类型 / COLLATION / TEXT SEARCH /
// ---- ACCESS METHOD / OpClass / OpFamily -------------------------------

/// 上游 `makeRangeVarFromAnyName(names, position, yyscanner)`：`any_name`
/// （`Node::String` 列表）→ `RangeVar`。1-3 段合法；>3 段报上游同文案
/// `improper qualified name (too many dotted names): …`（span 由动作侧定）。
/// 注意上游用 `makeNode(RangeVar)` 零初始化，`inh` 保持 `false`（与
/// `makeRangeVar` 置 `true` 不同）；canonical unparse 对本入口不渲染 `ONLY`。
pub fn range_var_from_any_name(names: Vec<Node>, loc: i32) -> Result<ast::RangeVar, String> {
    let mut parts = Vec::with_capacity(names.len());
    for n in &names {
        match n {
            Node::String(s) => parts.push(s.clone()),
            _ => return Err("syntax error".to_string()),
        }
    }
    let mut r = ast::RangeVar::default();
    r.location = loc;
    match parts.len() {
        1 => {
            r.relname = parts[0].clone();
        }
        2 => {
            r.schemaname = Some(parts[0].clone());
            r.relname = parts[1].clone();
        }
        3 => {
            r.catalogname = Some(parts[0].clone());
            r.schemaname = Some(parts[1].clone());
            r.relname = parts[2].clone();
        }
        _ => {
            return Err(format!(
                "improper qualified name (too many dotted names): {}",
                parts.join(".")
            ))
        }
    }
    Ok(r)
}

/// `DefineStmt: CREATE TYPE_P any_name [definition]`（`definition` 缺省 =
/// 壳类型，上游同置 `NIL`；kind = OBJECT_TYPE）。
pub fn define_type(frame: &mut Frame, name_slot: usize, def_slot: Option<usize>) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Type,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: def_slot.map(|s| list_at(frame, s)).unwrap_or_default(),
        if_not_exists: false,
        replace: false,
    }))
}

/// `DefineStmt: CREATE TEXT_P SEARCH {PARSER|DICTIONARY|TEMPLATE|CONFIGURATION}
/// any_name definition`（kind 由调用方给）。
pub fn define_ts(frame: &mut Frame, kind: ast::ObjectType, name_slot: usize, def_slot: usize) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: list_at(frame, def_slot),
        if_not_exists: false,
        replace: false,
    }))
}

/// `DefineStmt: CREATE COLLATION any_name definition` / `… IF NOT EXISTS …
/// definition`（`if_not_exists` 形态名字在槽 6、definition 在槽 7）。
pub fn define_collation(
    frame: &mut Frame,
    name_slot: usize,
    def_slot: usize,
    if_not_exists: bool,
) -> Node {
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Collation,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: list_at(frame, def_slot),
        if_not_exists,
        replace: false,
    }))
}

/// `DefineStmt: CREATE COLLATION [IF NOT EXISTS] any_name FROM any_name`
/// （上游 `definition = list_make1(makeDefElem("from", …, @from))`）。
pub fn define_collation_from(
    frame: &mut Frame,
    name_slot: usize,
    from_slot: usize,
    if_not_exists: bool,
    loc_from: i32,
) -> Node {
    let from = list_at(frame, from_slot);
    Node::DefineStmt(Box::new(ast::DefineStmt {
        kind: ast::ObjectType::Collation,
        oldstyle: false,
        defnames: list_at(frame, name_slot),
        args: Vec::new(),
        definition: vec![ast::make_def_elem("from", Node::List(from), loc_from)],
        if_not_exists,
        replace: false,
    }))
}

/// `CompositeTypeStmt: CREATE TYPE_P any_name AS '(' OptTableFuncElementList ')'`。
pub fn composite_type(frame: &mut Frame, name_slot: usize, cols_slot: usize, loc: i32) -> Result<Node, String> {
    let names = list_at(frame, name_slot);
    let typevar = range_var_from_any_name(names, loc)?;
    let coldeflist = list_at(frame, cols_slot);
    Ok(Node::CompositeTypeStmt(Box::new(ast::CompositeTypeStmt {
        typevar,
        coldeflist,
    })))
}

/// `CreateEnumStmt: CREATE TYPE_P any_name AS ENUM_P '(' opt_enum_val_list ')'`。
pub fn create_enum(frame: &mut Frame, name_slot: usize, vals_slot: usize) -> Node {
    Node::CreateEnumStmt(Box::new(ast::CreateEnumStmt {
        type_name: list_at(frame, name_slot),
        vals: list_at(frame, vals_slot),
    }))
}

/// `CreateRangeStmt: CREATE TYPE_P any_name AS RANGE definition`。
pub fn create_range(frame: &mut Frame, name_slot: usize, def_slot: usize) -> Node {
    Node::CreateRangeStmt(Box::new(ast::CreateRangeStmt {
        type_name: list_at(frame, name_slot),
        params: list_at(frame, def_slot),
    }))
}

/// `AlterEnumStmt` 四形态（`old`/`neighbor` 槽位缺省 = `None`；`is_after`
/// 缺省 ADD VALUE 为 `true`、RENAME 为 `false`）。
pub fn alter_enum(
    frame: &mut Frame,
    name_slot: usize,
    old_slot: Option<usize>,
    new_slot: usize,
    neighbor_slot: Option<usize>,
    is_after: bool,
    ifne_slot: Option<usize>,
) -> Node {
    Node::AlterEnumStmt(Box::new(ast::AlterEnumStmt {
        type_name: list_at(frame, name_slot),
        old_val: old_slot.map(|s| str_at(frame, s)),
        new_val: str_at(frame, new_slot),
        new_val_neighbor: neighbor_slot.map(|s| str_at(frame, s)),
        new_val_is_after: is_after,
        skip_if_new_val_exists: ifne_slot.is_some_and(|s| bool_at(frame, s)),
    }))
}

/// `AlterCompositeTypeStmt: ALTER TYPE_P any_name alter_type_cmds` →
/// `AlterTableStmt { objtype = OBJECT_TYPE }`。
pub fn alter_composite_type(frame: &mut Frame, name_slot: usize, cmds_slot: usize, loc: i32) -> Result<Node, String> {
    let names = list_at(frame, name_slot);
    let relation = range_var_from_any_name(names, loc)?;
    let cmds = list_at(frame, cmds_slot);
    Ok(Node::AlterTableStmt(Box::new(ast::AlterTableStmt {
        relation,
        cmds,
        objtype: ast::ObjectType::Type,
        missing_ok: false,
    })))
}

/// `alter_type_cmd: ADD ATTRIBUTE TableFuncElement opt_drop_behavior`。
pub fn alter_type_add_attr(frame: &mut Frame, def_slot: usize, beh_slot: usize) -> Node {
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::AddColumn,
        def: Box::new(node_at(frame, def_slot)),
        behavior: frame[beh_slot - 1].dbehavior,
        ..Default::default()
    }))
}

/// `alter_type_cmd: DROP ATTRIBUTE [IF EXISTS] ColId opt_drop_behavior`。
pub fn alter_type_drop_attr(
    frame: &mut Frame,
    name_slot: usize,
    beh_slot: usize,
    missing_ok: bool,
) -> Node {
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::DropColumn,
        name: Some(str_at(frame, name_slot)),
        behavior: frame[beh_slot - 1].dbehavior,
        missing_ok,
        ..Default::default()
    }))
}

/// `alter_type_cmd: ALTER ATTRIBUTE ColId [SET DATA] TYPE_P Typename
/// opt_collate_clause opt_drop_behavior`（`ColumnDef` 只填 typeName /
/// collClause / raw_default / location，上游同口径）。
pub fn alter_type_alter_attr(
    frame: &mut Frame,
    name_slot: usize,
    tn_slot: usize,
    coll_slot: usize,
    beh_slot: usize,
    loc: i32,
) -> Node {
    let mut def = ast::ColumnDef::default();
    def.type_name = Some(*typnam_at(frame, tn_slot));
    def.coll_clause = Box::new(node_at(frame, coll_slot));
    def.raw_default = Box::new(Node::Empty);
    def.location = loc;
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::AlterColumnType,
        name: Some(str_at(frame, name_slot)),
        def: Box::new(Node::ColumnDef(Box::new(def))),
        behavior: frame[beh_slot - 1].dbehavior,
        ..Default::default()
    }))
}

/// `alter_table_cmd: ALTER opt_column ColId alter_identity_column_option_list`
/// （`AT_SetIdentity`，`def` = `DefElem` 选项列表）。
pub fn set_identity(frame: &mut Frame, name_slot: usize, opts_slot: usize) -> Node {
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::SetIdentity,
        name: Some(str_at(frame, name_slot)),
        def: Box::new(Node::List(list_at(frame, opts_slot))),
        ..Default::default()
    }))
}

/// `alter_identity_column_option: RESTART [opt_with NumericOnly]`。
pub fn identity_restart(frame: &mut Frame, val_slot: Option<usize>, loc: i32) -> Node {
    let arg = val_slot.map(|s| node_at(frame, s)).unwrap_or(Node::Empty);
    ast::make_def_elem("restart", arg, loc)
}

/// `alter_identity_column_option: SET SeqOptElem`（上游拒绝
/// `as` / `restart` / `owned_by` 三个 defname，文案
/// `sequence option "%s" not supported here`，span 锚在 SeqOptElem）。
pub fn identity_set_seqopt(frame: &mut Frame, opt_slot: usize) -> Result<Node, String> {
    let node = node_at(frame, opt_slot);
    let defname = match &node {
        Node::DefElem(d) => d.defname.clone(),
        _ => String::new(),
    };
    if defname == "as" || defname == "restart" || defname == "owned_by" {
        return Err(format!(
            "sequence option \"{defname}\" not supported here"
        ));
    }
    Ok(node)
}

/// `alter_identity_column_option: SET GENERATED generated_when`。
pub fn identity_set_generated(frame: &mut Frame, when_slot: usize, loc: i32) -> Node {
    let when = ival_at(frame, when_slot);
    ast::make_def_elem("generated", ast::make_int_const(when, -1), loc)
}

/// `CreateAmStmt: CREATE ACCESS METHOD name TYPE_P am_type HANDLER handler_name`。
pub fn create_am(frame: &mut Frame, name_slot: usize, amtype_slot: usize, handler_slot: usize) -> Node {
    Node::CreateAmStmt(Box::new(ast::CreateAmStmt {
        amname: str_at(frame, name_slot),
        handler_name: list_at(frame, handler_slot),
        amtype: ast::AmType::from_code(ival_at(frame, amtype_slot)),
    }))
}

/// `handler_name: name [attrs]`（`lcons(makeString($1), $2)`）。
pub fn handler_name(frame: &mut Frame, head_slot: usize, attrs_slot: Option<usize>) -> Vec<Node> {
    let mut out = Vec::new();
    out.push(Node::String(str_at(frame, head_slot)));
    if let Some(s) = attrs_slot {
        out.extend(list_at(frame, s));
    }
    out
}

/// `opclass_item: OPERATOR Iconst any_operator opclass_purpose opt_recheck`
/// （无参形态：`owa.objargs = NIL`）。
pub fn opclass_item_op_bare(
    frame: &mut Frame,
    num_slot: usize,
    op_slot: usize,
    purpose_slot: usize,
) -> Node {
    let opname = list_at(frame, op_slot);
    let order_family = list_at(frame, purpose_slot);
    Node::CreateOpClassItem(Box::new(ast::CreateOpClassItem {
        itemtype: ast::OpClassItemKind::Operator,
        name: Some(ast::ObjectWithArgs {
            objname: opname,
            objargs: Vec::new(),
            objfuncargs: Vec::new(),
            args_unspecified: false,
        }),
        number: ival_at(frame, num_slot),
        order_family,
        class_args: Vec::new(),
        storedtype: None,
    }))
}

/// `opclass_item: OPERATOR Iconst operator_with_argtypes opclass_purpose opt_recheck`。
pub fn opclass_item_op_owa(
    frame: &mut Frame,
    num_slot: usize,
    owa_slot: usize,
    purpose_slot: usize,
) -> Node {
    let name = match node_at(frame, owa_slot) {
        Node::ObjectWithArgs(b) => Some(*b),
        _ => None,
    };
    let order_family = list_at(frame, purpose_slot);
    Node::CreateOpClassItem(Box::new(ast::CreateOpClassItem {
        itemtype: ast::OpClassItemKind::Operator,
        name,
        number: ival_at(frame, num_slot),
        order_family,
        class_args: Vec::new(),
        storedtype: None,
    }))
}

/// `opclass_item: FUNCTION Iconst function_with_argtypes` 与
/// `FUNCTION Iconst '(' type_list ')' function_with_argtypes`。
pub fn opclass_item_func(
    frame: &mut Frame,
    num_slot: usize,
    fwa_slot: usize,
    args_slot: Option<usize>,
) -> Node {
    let name = match node_at(frame, fwa_slot) {
        Node::ObjectWithArgs(b) => Some(*b),
        _ => None,
    };
    let class_args = args_slot.map(|s| list_at(frame, s)).unwrap_or_default();
    Node::CreateOpClassItem(Box::new(ast::CreateOpClassItem {
        itemtype: ast::OpClassItemKind::Function,
        name,
        number: ival_at(frame, num_slot),
        order_family: Vec::new(),
        class_args,
        storedtype: None,
    }))
}

/// `opclass_item: STORAGE Typename`。
pub fn opclass_item_storage(frame: &mut Frame, tn_slot: usize) -> Node {
    Node::CreateOpClassItem(Box::new(ast::CreateOpClassItem {
        itemtype: ast::OpClassItemKind::StorageType,
        name: None,
        number: 0,
        order_family: Vec::new(),
        class_args: Vec::new(),
        storedtype: Some(*typnam_at(frame, tn_slot)),
    }))
}

/// `CreateOpClassStmt: CREATE OPERATOR CLASS any_name opt_default FOR TYPE_P
/// Typename USING name opt_opfamily AS opclass_item_list`。
pub fn create_opclass(
    frame: &mut Frame,
    name_slot: usize,
    default_slot: usize,
    tn_slot: usize,
    am_slot: usize,
    family_slot: usize,
    items_slot: usize,
) -> Node {
    Node::CreateOpClassStmt(Box::new(ast::CreateOpClassStmt {
        opclass_name: list_at(frame, name_slot),
        is_default: bool_at(frame, default_slot),
        datatype: *typnam_at(frame, tn_slot),
        amname: str_at(frame, am_slot),
        opfamily_name: list_at(frame, family_slot),
        items: list_at(frame, items_slot),
    }))
}

/// `CreateOpFamilyStmt: CREATE OPERATOR FAMILY any_name USING name`。
pub fn create_opfamily(frame: &mut Frame, name_slot: usize, am_slot: usize) -> Node {
    Node::CreateOpFamilyStmt(Box::new(ast::CreateOpFamilyStmt {
        opfamily_name: list_at(frame, name_slot),
        amname: str_at(frame, am_slot),
    }))
}

/// `AlterOpFamilyStmt: ALTER OPERATOR FAMILY any_name USING name ADD|DROP …`。
pub fn alter_opfamily(
    frame: &mut Frame,
    name_slot: usize,
    am_slot: usize,
    is_drop: bool,
    items_slot: usize,
) -> Node {
    Node::AlterOpFamilyStmt(Box::new(ast::AlterOpFamilyStmt {
        opfamily_name: list_at(frame, name_slot),
        amname: str_at(frame, am_slot),
        is_drop,
        items: list_at(frame, items_slot),
    }))
}

/// `opclass_drop: OPERATOR|FUNCTION Iconst '(' type_list ')'`。
pub fn opclass_drop(frame: &mut Frame, num_slot: usize, args_slot: usize, is_operator: bool) -> Node {
    Node::CreateOpClassItem(Box::new(ast::CreateOpClassItem {
        itemtype: if is_operator {
            ast::OpClassItemKind::Operator
        } else {
            ast::OpClassItemKind::Function
        },
        name: None,
        number: ival_at(frame, num_slot),
        order_family: Vec::new(),
        class_args: list_at(frame, args_slot),
        storedtype: None,
    }))
}

/// `DropOpClassStmt` / `DropOpFamilyStmt` → `DropStmt`，objects =
/// `lcons(makeString(amname), any_name)`（amname 在首位、限定名随后）。
pub fn drop_opclass_or_family(
    frame: &mut Frame,
    remove_type: ast::ObjectType,
    name_slot: usize,
    am_slot: usize,
    beh_slot: usize,
    missing_ok: bool,
) -> Node {
    let mut obj = Vec::new();
    obj.push(Node::String(str_at(frame, am_slot)));
    obj.extend(list_at(frame, name_slot));
    Node::DropStmt(Box::new(ast::DropStmt {
        remove_type,
        objects: vec![Node::List(obj)],
        behavior: frame[beh_slot - 1].dbehavior,
        missing_ok,
        concurrent: false,
    }))
}

/// `AlterTSDictionaryStmt: ALTER TEXT_P SEARCH DICTIONARY any_name definition`。
pub fn alter_ts_dictionary(frame: &mut Frame, name_slot: usize, opts_slot: usize) -> Node {
    Node::AlterTSDictionaryStmt(Box::new(ast::AlterTSDictionaryStmt {
        dictname: list_at(frame, name_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `AlterTSConfigurationStmt` 四形态：ADD/ALTER(FOR) MAPPING、DROP MAPPING
/// （`tokentype`/`dicts` 槽位缺省 = `NIL`；槽位抽取在本辅助帧内完成）。
pub fn alter_ts_configuration(
    frame: &mut Frame,
    kind: ast::AlterTsConfigKind,
    cfg_slot: usize,
    tokentype_slot: Option<usize>,
    dicts_slot: Option<usize>,
    override_: bool,
    replace: bool,
    missing_ok: bool,
) -> Node {
    Node::AlterTSConfigurationStmt(Box::new(ast::AlterTSConfigurationStmt {
        kind,
        cfgname: list_at(frame, cfg_slot),
        tokentype: tokentype_slot.map(|s| list_at(frame, s)).unwrap_or_default(),
        dicts: dicts_slot.map(|s| list_at(frame, s)).unwrap_or_default(),
        override_,
        replace,
        missing_ok,
    }))
}

/// `AlterTSConfigurationStmt` REPLACE 两形态：`dicts = list_make2(old, new)`
/// （两个 any_name 槽位折成 `[Node::List, Node::List]`，与上游 List 嵌套
/// 同构；折叠在本辅助帧内做，避免 `yyparse` 帧留 Vec 暂存槽）。
pub fn alter_ts_configuration_replace(
    frame: &mut Frame,
    kind: ast::AlterTsConfigKind,
    cfg_slot: usize,
    tokentype_slot: Option<usize>,
    old_slot: usize,
    new_slot: usize,
    missing_ok: bool,
) -> Node {
    let dicts = vec![
        Node::List(list_at(frame, old_slot)),
        Node::List(list_at(frame, new_slot)),
    ];
    Node::AlterTSConfigurationStmt(Box::new(ast::AlterTSConfigurationStmt {
        kind,
        cfgname: list_at(frame, cfg_slot),
        tokentype: tokentype_slot.map(|s| list_at(frame, s)).unwrap_or_default(),
        dicts,
        override_: false,
        replace: true,
        missing_ok,
    }))
}

/// `AlterCollationStmt: ALTER COLLATION any_name REFRESH VERSION_P`。
pub fn alter_collation(frame: &mut Frame, name_slot: usize) -> Node {
    Node::AlterCollationStmt(Box::new(ast::AlterCollationStmt {
        collname: list_at(frame, name_slot),
    }))
}

// ---- 第二十六片：触发器 / 规则 / 事件触发器 ------------------------------

/// `TriggerFuncArg: Iconst` → `makeString(psprintf("%d", $1))`（十进制串）。
pub fn trigger_func_arg_int(frame: &Frame, slot: usize) -> Node {
    Node::String(ival_at(frame, slot).to_string())
}

/// `TriggerOneEvent` 五形态统一：`list_make2(makeInteger(bit), columns|NIL)`。
/// `columns` 槽位缺省 = `NIL`（`Node::List` 空表，与上游 NULL List 同构）。
pub fn trigger_one_event(
    frame: &mut Frame,
    bit: i32,
    columns_slot: Option<usize>,
) -> Vec<Node> {
    let columns = columns_slot
        .map(|s| list_at(frame, s))
        .unwrap_or_default();
    vec![
        ast::make_int_const(bit as i64, 0),
        Node::List(columns),
    ]
}

/// `TriggerEvents OR TriggerOneEvent`：位或合并 + 上游同文案重复事件拒绝
/// （`duplicate trigger events specified`，`parser_yyerror` 无位置）。
pub fn trigger_events_or(frame: &mut Frame, l_slot: usize, r_slot: usize) -> Result<Vec<Node>, String> {
    let pair1 = list_at(frame, l_slot);
    let pair2 = list_at(frame, r_slot);
    let events1 = int_of(&pair1[0]);
    let events2 = int_of(&pair2[0]);
    if events1 & events2 != 0 {
        return Err("duplicate trigger events specified".to_string());
    }
    // concat'ing the columns lists loses information about which columns
    // went with which event, but so long as only UPDATE carries columns and
    // we disallow multiple UPDATE items, it doesn't matter.（上游注释照录）
    let Node::List(mut cols1) = pair1.into_iter().nth(1).unwrap() else {
        return Err("internal: TriggerEvents columns".to_string());
    };
    if let Node::List(cols2) = pair2.into_iter().nth(1).unwrap() {
        cols1.extend(cols2);
    }
    Ok(vec![
        ast::make_int_const((events1 | events2) as i64, 0),
        Node::List(cols1),
    ])
}

/// `list_make2` 的首元素（makeInteger）取整。
fn int_of(node: &Node) -> i32 {
    match node {
        Node::AConst(c) => c.ival as i32,
        _ => 0,
    }
}

/// `TriggerEvents` 两臂的解包：`[makeInteger(events), List(columns)]` →
/// `(events, columns)`（供 CreateTrigStmt 消费）。
pub fn trigger_events_split(list: &[Node]) -> (i32, Vec<Node>) {
    match list {
        [Node::AConst(c), Node::List(cols)] => (c.ival as i32, cols.clone()),
        _ => (0, Vec::new()),
    }
}

/// `CreateTrigStmt`（普通触发器形态，上游 `n->events = intVal(linitial($6));`
/// `n->columns = lsecond($6)` 的协议展开在辅助帧内完成）。
#[allow(clippy::too_many_arguments)]
pub fn create_trigger(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    timing_slot: usize,
    events_slot: usize,
    rel_slot: usize,
    referencing_slot: usize,
    for_spec_slot: usize,
    when_slot: usize,
    func_slot: usize,
    args_slot: usize,
) -> Node {
    let events_pair = list_at(frame, events_slot);
    let (events, columns) = trigger_events_split(&events_pair);
    let mut n = ast::CreateTrigStmt::default();
    n.replace = bool_at(frame, replace_slot);
    n.isconstraint = false;
    n.trigname = str_at(frame, name_slot);
    n.relation = *range_at(frame, rel_slot);
    n.funcname = list_at(frame, func_slot);
    n.args = list_at(frame, args_slot);
    n.row = bool_at(frame, for_spec_slot);
    n.timing = ival_at(frame, timing_slot) as i32;
    n.events = events;
    n.columns = columns;
    n.when_clause = Box::new(node_at(frame, when_slot));
    n.transition_rels = list_at(frame, referencing_slot);
    n.deferrable = false;
    n.initdeferred = false;
    n.constrrel = Box::new(Node::Empty);
    Node::CreateTrigStmt(Box::new(n))
}

/// `CreateTrigStmt`（约束触发器形态：`AFTER` 恒定、`row` 恒 true、
/// `transitionRels` 恒 NIL、`processCASbits` 镜像 + `constrrel`）。
///
/// `processCASbits(bits, @bits, "TRIGGER", &deferrable, &initdeferred,
/// NULL, NULL, …)`：DEFERRABLE 族放行；NOT VALID / NO INHERIT 上游传
/// `valid = NULL` / `no_inherit = NULL` 静默忽略，本镜像沿用
/// `process_cas_bits` 的显式拒绝口径（DEVIATIONS D-42 占位符同形）。
pub fn create_constraint_trigger(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    events_slot: usize,
    rel_slot: usize,
    constrrel_slot: usize,
    cas_slot: usize,
    when_slot: usize,
    func_slot: usize,
    args_slot: usize,
) -> Result<Node, String> {
    let events_pair = list_at(frame, events_slot);
    let (events, columns) = trigger_events_split(&events_pair);
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, _, _) =
        process_cas_bits(cas, "TRIGGER", true, false, false)?;
    let constrrel = range_at(frame, constrrel_slot);
    let mut n = ast::CreateTrigStmt::default();
    n.replace = bool_at(frame, replace_slot);
    n.isconstraint = true;
    n.trigname = str_at(frame, name_slot);
    n.relation = *range_at(frame, rel_slot);
    n.funcname = list_at(frame, func_slot);
    n.args = list_at(frame, args_slot);
    n.row = true;
    n.timing = ast::TRIGGER_TYPE_AFTER;
    n.events = events;
    n.columns = columns;
    n.when_clause = Box::new(node_at(frame, when_slot));
    n.transition_rels = Vec::new();
    n.deferrable = deferrable;
    n.initdeferred = initdeferred;
    // OptConstrFromTable EMPTY 形态在 `<range>` 通道为零值哨兵（relname 空）。
    n.constrrel = if constrrel.relname.is_empty() {
        Box::new(Node::Empty)
    } else {
        Box::new(Node::RangeVar(*constrrel))
    };
    Ok(Node::CreateTrigStmt(Box::new(n)))
}

/// `TriggerTransition: TransitionOldOrNew TransitionRowOrTable opt_as
/// TransitionRelName`。
pub fn trigger_transition(
    frame: &mut Frame,
    old_new_slot: usize,
    row_table_slot: usize,
    name_slot: usize,
) -> Node {
    let mut n = ast::TriggerTransition::default();
    n.name = str_at(frame, name_slot);
    n.is_new = bool_at(frame, old_new_slot);
    n.is_table = bool_at(frame, row_table_slot);
    Node::TriggerTransition(Box::new(n))
}

/// `RuleStmt: CREATE [OR REPLACE] RULE name AS ON event TO qualified_name
/// where_clause DO opt_instead RuleActionList`（上游 `event` 经 `<ival>`
/// 通道按 CMD_* 判别值映射；多语句动作列表在此帧内过滤空语句）。
#[allow(clippy::too_many_arguments)]
pub fn rule_stmt(
    frame: &mut Frame,
    replace_slot: usize,
    name_slot: usize,
    event_slot: usize,
    rel_slot: usize,
    where_slot: usize,
    instead_slot: usize,
    actions_slot: usize,
) -> Node {
    let mut n = ast::RuleStmt::default();
    n.replace = bool_at(frame, replace_slot);
    n.relation = *range_at(frame, rel_slot);
    n.rulename = str_at(frame, name_slot);
    n.event = cmd_type_of(ival_at(frame, event_slot));
    n.instead = bool_at(frame, instead_slot);
    n.where_clause = Box::new(node_at(frame, where_slot));
    n.actions = list_at(frame, actions_slot);
    Node::RuleStmt(Box::new(n))
}

/// 上游 `CMD_*` 判别值 → [`ast::CmdType`]（`nodes.h`：SELECT=1/UPDATE=2/
/// INSERT=3/DELETE=4；其余值语法不可达）。
pub fn cmd_type_of(event: i64) -> ast::CmdType {
    match event {
        1 => ast::CmdType::Select,
        2 => ast::CmdType::Update,
        3 => ast::CmdType::Insert,
        4 => ast::CmdType::Delete,
        _ => ast::CmdType::Unknown,
    }
}

/// `RuleActionMulti` 追加臂：`if ($3 != NULL) lappend … else $$ = $1`
/// （空语句按上游丢弃）。
pub fn rule_action_multi_push(frame: &mut Frame, list_slot: usize, item_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    let item = node_at(frame, item_slot);
    if !item.is_empty() {
        list.push(item);
    }
    list
}

/// `RuleActionMulti` 首臂：`if ($1 != NULL) list_make1 … else NIL`。
pub fn rule_action_multi_first(frame: &mut Frame, item_slot: usize) -> Vec<Node> {
    let item = node_at(frame, item_slot);
    if item.is_empty() {
        Vec::new()
    } else {
        vec![item]
    }
}

/// `CreateEventTrigStmt` 两形态（`when_slot` 缺省 = 无 WHEN，`whenclause = NIL`）。
pub fn create_event_trigger(
    frame: &mut Frame,
    name_slot: usize,
    eventname_slot: usize,
    when_slot: Option<usize>,
    func_slot: usize,
) -> Node {
    Node::CreateEventTrigStmt(Box::new(ast::CreateEventTrigStmt {
        trigname: str_at(frame, name_slot),
        eventname: str_at(frame, eventname_slot),
        whenclause: when_slot.map(|s| list_at(frame, s)).unwrap_or_default(),
        funcname: list_at(frame, func_slot),
    }))
}

/// `event_trigger_when_item: ColId IN_P '(' event_trigger_value_list ')'`
/// → `makeDefElem($1, (Node *) $4, @1)`。
pub fn event_trigger_when_item(
    frame: &mut Frame,
    name_slot: usize,
    values_slot: usize,
    loc: i32,
) -> Node {
    ast::make_def_elem(&str_at(frame, name_slot), Node::List(list_at(frame, values_slot)), loc)
}

/// `AlterEventTrigStmt: ALTER EVENT TRIGGER name enable_trigger`。
pub fn alter_event_trigger(frame: &mut Frame, name_slot: usize, tgenabled_slot: usize) -> Node {
    Node::AlterEventTrigStmt(Box::new(ast::AlterEventTrigStmt {
        trigname: str_at(frame, name_slot),
        tgenabled: ival_at(frame, tgenabled_slot),
    }))
}

/// `ALTER TRIGGER name ON qualified_name opt_no DEPENDS ON EXTENSION name`
/// （`object = list_make1(makeString($3))`；本片唯一翻译的
/// `AlterObjectDependsStmt` 形态）。
pub fn alter_trigger_depends(
    frame: &mut Frame,
    name_slot: usize,
    rel_slot: usize,
    opt_no_slot: usize,
    ext_slot: usize,
) -> Node {
    Node::AlterObjectDependsStmt(Box::new(ast::AlterObjectDependsStmt {
        object_type: ast::ObjectType::Trigger,
        relation: Box::new(Node::RangeVar(*range_at(frame, rel_slot))),
        object: Box::new(Node::List(vec![Node::String(str_at(frame, name_slot))])),
        extname: str_at(frame, ext_slot),
        remove: bool_at(frame, opt_no_slot),
    }))
}

/// `ALTER TRIGGER name ON qualified_name RENAME TO name`（`RenameStmt
/// { renameType = OBJECT_TRIGGER, relation, subname, newname }`）。
pub fn trigger_rename(
    frame: &mut Frame,
    name_slot: usize,
    rel_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = ast::ObjectType::Trigger;
    n.relation = *range_at(frame, rel_slot);
    n.subname = Some(str_at(frame, name_slot));
    n.newname = str_at(frame, newname_slot);
    n.missing_ok = false;
    Node::RenameStmt(Box::new(n))
}

/// `opt_drop_behavior` 的帧槽读取（`<dbehavior>` 通道）。
fn drop_behavior_at(frame: &Frame, slot: usize) -> ast::DropBehavior {
    frame[slot - 1].dbehavior
}

// ---- 第二十七片：角色 / 权限 / 安全族 -------------------------------------

/// 透传帧槽的 `<keyword>`（关键字 token 的 kwlist 规范小写拼写）。
fn keyword_at(frame: &mut Frame, slot: usize) -> String {
    ::std::mem::take(&mut frame[slot - 1].keyword)
}

/// `<str>` 槽 → `Node::String`（`opt_provider` / `security_label` 的
/// NULL-判别承载：`Node::Empty` = 上游 NULL）。
pub fn str_node(frame: &mut Frame, slot: usize) -> Node {
    Node::String(str_at(frame, slot))
}

/// `RoleId`：`RoleSpec` → 角色名。保留值同上游文案拒绝（`role name
/// "public" is reserved` / `role name "none" is reserved` /
/// `%s cannot be used as a role name here`）。
pub fn role_id(frame: &mut Frame, slot: usize) -> Result<String, String> {
    let spec = match node_at(frame, slot) {
        Node::RoleSpec(spec) => spec,
        _ => return Err("internal: RoleId RoleSpec".to_string()),
    };
    match spec.roletype {
        ast::RoleSpecType::Cstring => Ok(spec.rolename.unwrap_or_default()),
        ast::RoleSpecType::Public => Err("role name \"public\" is reserved".to_string()),
        ast::RoleSpecType::SessionUser => {
            Err("SESSION_USER cannot be used as a role name here".to_string())
        }
        ast::RoleSpecType::CurrentUser => {
            Err("CURRENT_USER cannot be used as a role name here".to_string())
        }
        ast::RoleSpecType::CurrentRole => {
            Err("CURRENT_ROLE cannot be used as a role name here".to_string())
        }
    }
}

/// `role_list` 首臂（`list_make1($1)`）。
pub fn role_list1(frame: &mut Frame, slot: usize) -> Vec<Node> {
    vec![node_at(frame, slot)]
}

/// `role_list` 追加臂（`lappend($1, $3)`）。
pub fn role_list_push(frame: &mut Frame, list_slot: usize, spec_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    list.push(node_at(frame, spec_slot));
    list
}

/// 布尔常量选项 `DefElem`（superuser 族 / inherit；上游 `makeBoolean`
/// 实参 location = -1）。
pub fn def_elem_bool(defname: &str, v: bool, loc: i32) -> Node {
    ast::make_def_elem(defname, ast::make_boolean(v), loc)
}

/// 字符串槽选项 `DefElem`（password / validUntil；上游 `makeString`
/// 实参 location = -1）。
pub fn def_elem_str(frame: &mut Frame, defname: &str, s_slot: usize, loc: i32) -> Node {
    let s = str_at(frame, s_slot);
    ast::make_def_elem(defname, ast::make_string_const(&s, -1), loc)
}

/// 整数槽选项 `DefElem`（connectionlimit / sysid；上游 `makeInteger`
/// 实参 location = -1）。
pub fn def_elem_int(frame: &mut Frame, defname: &str, v_slot: usize, loc: i32) -> Node {
    let v = ival_at(frame, v_slot);
    ast::make_def_elem(defname, ast::make_int_const(v, -1), loc)
}

/// 列表槽选项 `DefElem`（rolemembers / addroleto / adminmembers /
/// schemas / roles；上游 `(Node *) $n` 直传 List）。
pub fn def_elem_list(frame: &mut Frame, defname: &str, list_slot: usize, loc: i32) -> Node {
    let l = list_at(frame, list_slot);
    ast::make_def_elem(defname, Node::List(l), loc)
}

/// `PASSWORD NULL_P` / `DefACLOption` 空 arg 形态：`makeDefElem(name, NULL, @1)`。
pub fn def_elem_null(defname: &str, loc: i32) -> Node {
    ast::make_def_elem(defname, Node::Empty, loc)
}

/// `AlterOptRoleElem: IDENT`——上游 13 路分发（12 个合法布尔选项 +
/// `NOINHERIT` 特例 + `unrecognized role option "%s"` 拒绝）。
pub fn role_option_ident(frame: &mut Frame, s_slot: usize, loc: i32) -> Result<Node, String> {
    let s = str_at(frame, s_slot);
    let flag = match s.as_str() {
        "superuser" => Some(("superuser", true)),
        "nosuperuser" => Some(("superuser", false)),
        "createrole" => Some(("createrole", true)),
        "nocreaterole" => Some(("createrole", false)),
        "replication" => Some(("isreplication", true)),
        "noreplication" => Some(("isreplication", false)),
        "createdb" => Some(("createdb", true)),
        "nocreatedb" => Some(("createdb", false)),
        "login" => Some(("canlogin", true)),
        "nologin" => Some(("canlogin", false)),
        "bypassrls" => Some(("bypassrls", true)),
        "nobypassrls" => Some(("bypassrls", false)),
        _ => None,
    };
    if let Some((defname, v)) = flag {
        return Ok(def_elem_bool(defname, v, loc));
    }
    if s == "noinherit" {
        // INHERIT 是关键字（主语法臂），NOINHERIT 走本臂（上游注释照录）。
        return Ok(def_elem_bool("inherit", false, loc));
    }
    Err(format!("unrecognized role option \"{}\"", s))
}

/// `CreateRoleStmt` 三形态（`CREATE ROLE|USER|GROUP RoleId opt_with
/// OptRoleList`）共用。
pub fn create_role(
    frame: &mut Frame,
    stmt_type: ast::RoleStmtType,
    role_slot: usize,
    options_slot: usize,
) -> Node {
    Node::CreateRoleStmt(Box::new(ast::CreateRoleStmt {
        stmt_type,
        role: str_at(frame, role_slot),
        options: list_at(frame, options_slot),
    }))
}

/// `AlterRoleStmt` 两形态（`ALTER ROLE|USER RoleSpec opt_with
/// AlterOptRoleList`；上游 `action = +1`）。
pub fn alter_role(frame: &mut Frame, role_slot: usize, options_slot: usize) -> Node {
    let mut n = ast::AlterRoleStmt::default();
    if let Node::RoleSpec(spec) = node_at(frame, role_slot) {
        n.role = spec;
    }
    n.action = 1;
    n.options = list_at(frame, options_slot);
    Node::AlterRoleStmt(Box::new(n))
}

/// `AlterRoleSetStmt` 四形态（`ALTER ROLE|USER RoleSpec|ALL opt_in_database
/// SetResetClause`）。`IN DATABASE ''` 不可能（name 为 ColId），空串承载
/// 上游 NULL。
pub fn alter_role_set(
    frame: &mut Frame,
    role_spec_slot: Option<usize>,
    database_slot: usize,
    setstmt_slot: usize,
) -> Node {
    let database = str_at(frame, database_slot);
    let mut n = ast::AlterRoleSetStmt::default();
    n.database = if database.is_empty() { None } else { Some(database) };
    n.setstmt = Box::new(node_at(frame, setstmt_slot));
    if let Some(s) = role_spec_slot {
        if let Node::RoleSpec(spec) = node_at(frame, s) {
            n.role = Some(Box::new(spec));
        }
    }
    Node::AlterRoleSetStmt(Box::new(n))
}

/// `ALTER ROLE|USER|GROUP RoleId RENAME TO RoleId` 三臂共用
/// （`RenameStmt { renameType = OBJECT_ROLE, subname, newname }`）。
pub fn role_rename(frame: &mut Frame, old_slot: usize, new_slot: usize) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = ast::ObjectType::Role;
    n.subname = Some(str_at(frame, old_slot));
    n.newname = str_at(frame, new_slot);
    n.missing_ok = false;
    Node::RenameStmt(Box::new(n))
}

/// `privilege` 具名臂（SELECT/REFERENCES/CREATE 关键字与 ColId 共用）：
/// `AccessPriv { priv_name, cols }`。
pub fn privilege(
    frame: &mut Frame,
    name_slot: usize,
    from_keyword: bool,
    cols_slot: Option<usize>,
) -> Node {
    let name = if from_keyword {
        keyword_at(frame, name_slot)
    } else {
        str_at(frame, name_slot)
    };
    let cols = cols_slot.map(|s| list_at(frame, s)).unwrap_or_default();
    Node::AccessPriv(Box::new(ast::AccessPriv {
        priv_name: Some(name),
        cols,
    }))
}

/// `privilege: ALTER SYSTEM_P`（上游特名 `"alter system"`，无列清单）。
pub fn privilege_alter_system() -> Node {
    Node::AccessPriv(Box::new(ast::AccessPriv {
        priv_name: Some("alter system".to_string()),
        cols: Vec::new(),
    }))
}

/// `privileges: ALL '(' columnList ')'` 两臂（`ALL [PRIVILEGES] (cols)`，
/// `priv_name = NULL`）。
pub fn privilege_all_cols(frame: &mut Frame, cols_slot: usize) -> Node {
    Node::AccessPriv(Box::new(ast::AccessPriv {
        priv_name: None,
        cols: list_at(frame, cols_slot),
    }))
}

/// `privilege_target` 21 臂共用：`PrivTarget { targtype, objtype, objs }`
/// （`objs_slot` 缺省 = 无对象列表的臂——本族无此形态，留作对称）。
pub fn priv_target(
    frame: &mut Frame,
    targtype: ast::GrantTargetType,
    objtype: ast::ObjectType,
    objs_slot: Option<usize>,
) -> Node {
    let objs = objs_slot.map(|s| list_at(frame, s)).unwrap_or_default();
    Node::PrivTarget(Box::new(ast::PrivTarget {
        targtype,
        objtype,
        objs,
    }))
}

/// `GrantStmt`（`GRANT` 一臂 / `REVOKE` 两臂）与 `DefACLAction` 三臂共用。
/// `grant_option`：无槽位臂的硬编码值（`REVOKE` 缺省 false / `REVOKE GRANT
/// OPTION FOR` 硬编码 true）；`grant_option_slot` = `opt_grant_grant_option`
/// 槽（`<boolean>` 通道），二者取其一。`defaults = true` 时强制
/// `targtype = ACL_TARGET_DEFAULTS`、`objects = NIL`（上游 DefACLAction
/// 直接写死，不取 PrivTarget 的 targtype）。
#[allow(clippy::too_many_arguments)]
pub fn grant_stmt(
    frame: &mut Frame,
    is_grant: bool,
    grant_option: bool,
    grant_option_slot: Option<usize>,
    priv_slot: usize,
    target_slot: usize,
    grantee_slot: usize,
    granted_by_slot: Option<usize>,
    behavior_slot: Option<usize>,
    defaults: bool,
) -> Node {
    let mut n = ast::GrantStmt::default();
    n.is_grant = is_grant;
    n.grant_option = grant_option_slot
        .map(|s| bool_at(frame, s))
        .unwrap_or(grant_option);
    n.privileges = list_at(frame, priv_slot);
    if defaults {
        // DefACLAction：`ON <defacl_privilege_target>` 是 `<objtype>` 通道
        // （非 PrivTarget 节点），objects 恒 NIL。
        n.targtype = ast::GrantTargetType::Defaults;
        n.objtype = frame[target_slot - 1].objtype;
        n.objects = Vec::new();
    } else if let Node::PrivTarget(t) = node_at(frame, target_slot) {
        n.targtype = t.targtype;
        n.objtype = t.objtype;
        n.objects = t.objs;
    }
    n.grantees = list_at(frame, grantee_slot);
    if let Some(s) = granted_by_slot {
        n.grantor = Box::new(node_at(frame, s));
    }
    if let Some(s) = behavior_slot {
        n.behavior = drop_behavior_at(frame, s);
    }
    Node::GrantStmt(Box::new(n))
}

/// `objtype` 槽的只读透传（`ObjectType` 为 Copy，不产生暂存槽）。
pub fn objtype_at(frame: &Frame, slot: usize) -> ast::ObjectType {
    frame[slot - 1].objtype
}

/// `SecLabelStmt` 的 object 槽通道（上游各臂的 `object` 形状不同：
/// any_name → List、裸名 → String、TYPE/DOMAIN → TypeName、
/// 函数族 / LARGE OBJECT → node）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SecLabelObject {
    /// `<node>` 槽（函数族 / LARGE OBJECT）。
    Node,
    /// `<list>` 槽（any_name → `Node::List`）。
    List,
    /// `<str>` 槽（裸 `name` → `Node::String`）。
    Str,
    /// `<typnam>` 槽（`Typename` → `Node::TypeName`）。
    Typnam,
}

/// `SecLabelStmt` 10 形态共用。白名单覆盖 PG 16 `SecLabelStmt` 语法可达的
/// 全部对象类型（object_type_any_name ×13 / object_type_name ×12 / COLUMN /
/// TYPE / DOMAIN / 函数族 / LARGE OBJECT；第三十六片补齐 FOREIGN TABLE /
/// CONVERSION / STATISTICS / EXTENSION / PUBLICATION / SUBSCRIPTION）。
/// 未知对象类型（语法不可达，防御分支）返回 `None` 供动作侧拒绝。
#[allow(clippy::too_many_arguments)]
pub fn sec_label(
    frame: &mut Frame,
    provider_slot: usize,
    objtype: ast::ObjectType,
    object_slot: usize,
    object_kind: SecLabelObject,
    label_slot: usize,
) -> Option<Node> {
    let supported = matches!(
        objtype,
        ast::ObjectType::Table
            | ast::ObjectType::Sequence
            | ast::ObjectType::View
            | ast::ObjectType::MatView
            | ast::ObjectType::Index
            | ast::ObjectType::ForeignTable
            | ast::ObjectType::Collation
            | ast::ObjectType::Conversion
            | ast::ObjectType::StatisticExt
            | ast::ObjectType::TsParser
            | ast::ObjectType::TsDictionary
            | ast::ObjectType::TsTemplate
            | ast::ObjectType::TsConfiguration
            | ast::ObjectType::Column
            | ast::ObjectType::AccessMethod
            | ast::ObjectType::EventTrigger
            | ast::ObjectType::Schema
            | ast::ObjectType::Database
            | ast::ObjectType::Role
            | ast::ObjectType::Tablespace
            | ast::ObjectType::Fdw
            | ast::ObjectType::ForeignServer
            | ast::ObjectType::Language
            | ast::ObjectType::Extension
            | ast::ObjectType::Publication
            | ast::ObjectType::Subscription
            | ast::ObjectType::Type
            | ast::ObjectType::Domain
            | ast::ObjectType::Aggregate
            | ast::ObjectType::Function
            | ast::ObjectType::Procedure
            | ast::ObjectType::Routine
            | ast::ObjectType::LargeObject
    );
    if !supported {
        return None;
    }
    // `opt_provider` / `security_label` 经 `Node::String` / `Node::Empty`
    // 承载（`Node::Empty` = 上游 NULL）。
    let provider = match node_at(frame, provider_slot) {
        Node::String(s) => Some(s),
        _ => None,
    };
    let label = match node_at(frame, label_slot) {
        Node::String(s) => Some(s),
        _ => None,
    };
    let object = match object_kind {
        SecLabelObject::Node => node_at(frame, object_slot),
        SecLabelObject::List => Node::List(list_at(frame, object_slot)),
        SecLabelObject::Str => Node::String(str_at(frame, object_slot)),
        SecLabelObject::Typnam => Node::TypeName(typnam_at(frame, object_slot)),
    };
    Some(Node::SecLabelStmt(Box::new(ast::SecLabelStmt {
        provider,
        objtype,
        object: Box::new(object),
        label,
    })))
}

/// `grantee_list` 首臂。
pub fn grantee_list1(frame: &mut Frame, slot: usize) -> Vec<Node> {
    vec![node_at(frame, slot)]
}

/// `grantee_list` 追加臂。
pub fn grantee_list_push(frame: &mut Frame, list_slot: usize, grantee_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    list.push(node_at(frame, grantee_slot));
    list
}

/// `GrantRoleStmt`/`RevokeRoleStmt` 四臂共用。`opt_list_slot` = `WITH
/// grant_role_opt_list`（GRANT）；`revocation_slot` = `REVOKE <ColId>
/// OPTION FOR` 的 ColId（值恒 false，`makeDefElem(name, false, @2)`）。
#[allow(clippy::too_many_arguments)]
pub fn grant_role_stmt(
    frame: &mut Frame,
    is_grant: bool,
    granted_slot: usize,
    grantee_slot: usize,
    opt_list_slot: Option<usize>,
    revocation_slot: Option<usize>,
    revocation_loc: i32,
    granted_by_slot: Option<usize>,
    behavior_slot: Option<usize>,
) -> Node {
    let mut n = ast::GrantRoleStmt::default();
    n.is_grant = is_grant;
    n.granted_roles = list_at(frame, granted_slot);
    n.grantee_roles = list_at(frame, grantee_slot);
    if let Some(s) = opt_list_slot {
        n.opt = list_at(frame, s);
    }
    if let Some(s) = revocation_slot {
        let name = str_at(frame, s);
        n.opt = vec![ast::make_def_elem(&name, ast::make_boolean(false), revocation_loc)];
    }
    if let Some(s) = granted_by_slot {
        n.grantor = Box::new(node_at(frame, s));
    }
    if let Some(s) = behavior_slot {
        n.behavior = drop_behavior_at(frame, s);
    }
    Node::GrantRoleStmt(Box::new(n))
}

/// `grant_role_opt: ColLabel grant_role_opt_value` →
/// `makeDefElem($1, $2, @1)`。
pub fn grant_role_opt(frame: &mut Frame, name_slot: usize, value_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let value = node_at(frame, value_slot);
    ast::make_def_elem(&name, value, loc)
}

/// `AlterDefaultPrivilegesStmt`（`options` = DefACLOptionList，
/// `action` = DefACLAction 产物 `GrantStmt`）。
pub fn alter_default_privileges(
    frame: &mut Frame,
    options_slot: usize,
    action_slot: usize,
) -> Node {
    Node::AlterDefaultPrivilegesStmt(Box::new(ast::AlterDefaultPrivilegesStmt {
        options: list_at(frame, options_slot),
        action: Box::new(node_at(frame, action_slot)),
    }))
}

/// `CreatePolicyStmt`（缺省 roles 哨兵由 `RowSecurityDefaultToRole` EMPTY 臂
/// 注入 `[RoleSpec{PUBLIC, -1}]`）。
#[allow(clippy::too_many_arguments)]
pub fn create_policy(
    frame: &mut Frame,
    name_slot: usize,
    rel_slot: usize,
    permissive_slot: usize,
    cmd_slot: usize,
    roles_slot: usize,
    qual_slot: usize,
    with_check_slot: usize,
) -> Node {
    let mut n = ast::CreatePolicyStmt::default();
    n.policy_name = str_at(frame, name_slot);
    n.table = *range_at(frame, rel_slot);
    n.permissive = bool_at(frame, permissive_slot);
    n.cmd_name = str_at(frame, cmd_slot);
    n.roles = list_at(frame, roles_slot);
    n.qual = Box::new(node_at(frame, qual_slot));
    n.with_check = Box::new(node_at(frame, with_check_slot));
    Node::CreatePolicyStmt(Box::new(n))
}

/// `AlterPolicyStmt`。
pub fn alter_policy(
    frame: &mut Frame,
    name_slot: usize,
    rel_slot: usize,
    roles_slot: usize,
    qual_slot: usize,
    with_check_slot: usize,
) -> Node {
    let mut n = ast::AlterPolicyStmt::default();
    n.policy_name = str_at(frame, name_slot);
    n.table = *range_at(frame, rel_slot);
    n.roles = list_at(frame, roles_slot);
    n.qual = Box::new(node_at(frame, qual_slot));
    n.with_check = Box::new(node_at(frame, with_check_slot));
    Node::AlterPolicyStmt(Box::new(n))
}

/// `RowSecurityDefaultPermissive: AS IDENT`——上游二选一 +
/// `unrecognized row security option "%s"` 拒绝。
pub fn row_security_permissive(frame: &mut Frame, s_slot: usize) -> Result<bool, String> {
    let s = str_at(frame, s_slot);
    match s.as_str() {
        "permissive" => Ok(true),
        "restrictive" => Ok(false),
        _ => Err(format!("unrecognized row security option \"{}\"", s)),
    }
}

/// `DropStmt` 多形态共用构造（对象列表来自 `<list>` 槽：`DROP TYPE`/
/// `DROP DOMAIN` 为 `type_name_list` 的 `TypeName` 列表；`any_name_list`/
/// `name_list` 形态元素为 `Node::List` / `Node::String`）。
pub fn drop_stmt(
    frame: &mut Frame,
    remove_type: ast::ObjectType,
    objects_slot: usize,
    behavior_slot: usize,
    missing_ok: bool,
    concurrent: bool,
) -> Node {
    let mut n = ast::DropStmt::default();
    n.remove_type = remove_type;
    n.objects = list_at(frame, objects_slot);
    n.behavior = drop_behavior_at(frame, behavior_slot);
    n.missing_ok = missing_ok;
    n.concurrent = concurrent;
    Node::DropStmt(Box::new(n))
}

/// `DROP object_type_name_on_any_name name ON any_name`（TRIGGER / POLICY /
/// RULE 三臂共用；objects = `list_make1(lappend(any_name, makeString(name)))`
/// ——表名段在前、对象名在最后一位）。
pub fn drop_on_any_name(
    frame: &mut Frame,
    obj_type: ast::ObjectType,
    name_slot: usize,
    any_name_slot: usize,
    missing_ok: bool,
    behavior_slot: usize,
) -> Node {
    let mut n = ast::DropStmt::default();
    n.remove_type = obj_type;
    let mut parts = list_at(frame, any_name_slot);
    parts.push(Node::String(str_at(frame, name_slot)));
    n.objects = vec![Node::List(parts)];
    n.behavior = drop_behavior_at(frame, behavior_slot);
    n.missing_ok = missing_ok;
    n.concurrent = false;
    Node::DropStmt(Box::new(n))
}

/// `parameter_name: parameter_name '.' ColId` 的 `psprintf("%s.%s")`。
pub fn parameter_name_qual(frame: &mut Frame, l_slot: usize, r_slot: usize) -> String {
    format!("{}.{}", str_at(frame, l_slot), str_at(frame, r_slot))
}

// ---- 第二十八片：数据库 / 表空间 / 统计 / 维护族 -----------------------------

/// `createdb_opt_item` 的 `opt_boolean_or_string` 臂
/// （`makeDefElem($1, (Node *) makeString($3), @1)`——上游 `makeString`
/// 产物为裸 `Node::String`，非 `AConst`；名字槽为 `createdb_opt_name`
/// 的 `<str>`）。
pub fn createdb_opt_str(frame: &mut Frame, name_slot: usize, s_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let v = str_at(frame, s_slot);
    ast::make_def_elem(&name, Node::String(v), loc)
}

/// `createdb_opt_item` 数值臂（`makeDefElem($1, $3, @1)`——`NumericOnly`
/// 产物 `Node::AConst` 直传）。
pub fn createdb_opt_numeric(frame: &mut Frame, name_slot: usize, val_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let arg = node_at(frame, val_slot);
    ast::make_def_elem(&name, arg, loc)
}

/// `createdb_opt_item` DEFAULT 臂（`makeDefElem($1, NULL, @1)`）。
pub fn createdb_opt_default(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    ast::make_def_elem(&name, Node::Empty, loc)
}

/// `CreatedbStmt`（`CREATE DATABASE name opt_with createdb_opt_list`）。
pub fn createdb(frame: &mut Frame, name_slot: usize, options_slot: usize) -> Node {
    Node::CreatedbStmt(Box::new(ast::CreatedbStmt {
        dbname: str_at(frame, name_slot),
        options: list_at(frame, options_slot),
    }))
}

/// `AlterDatabaseStmt` 两 options 形态（`ALTER DATABASE name [WITH]
/// createdb_opt_list`）。
pub fn alter_database(frame: &mut Frame, name_slot: usize, options_slot: usize) -> Node {
    Node::AlterDatabaseStmt(Box::new(ast::AlterDatabaseStmt {
        dbname: str_at(frame, name_slot),
        options: list_at(frame, options_slot),
    }))
}

/// `ALTER DATABASE name SET TABLESPACE name`——options =
/// `list_make1(makeDefElem("tablespace", makeString($6), @6))`
/// （上游 `makeString` 产物为裸 `Node::String`）。
pub fn alter_database_set_tablespace(
    frame: &mut Frame,
    name_slot: usize,
    tbl_slot: usize,
    loc: i32,
) -> Node {
    let ts = str_at(frame, tbl_slot);
    Node::AlterDatabaseStmt(Box::new(ast::AlterDatabaseStmt {
        dbname: str_at(frame, name_slot),
        options: vec![ast::make_def_elem("tablespace", Node::String(ts), loc)],
    }))
}

/// `ALTER DATABASE name REFRESH COLLATION VERSION`（独立节点
/// `AlterDatabaseRefreshCollStmt`，上游同）。
pub fn alter_database_refresh_coll(frame: &mut Frame, name_slot: usize) -> Node {
    Node::AlterDatabaseRefreshCollStmt(Box::new(ast::AlterDatabaseRefreshCollStmt {
        dbname: str_at(frame, name_slot),
    }))
}

/// `AlterDatabaseSetStmt`（`ALTER DATABASE name SetResetClause`）。
pub fn alter_database_set(frame: &mut Frame, name_slot: usize, setstmt_slot: usize) -> Node {
    Node::AlterDatabaseSetStmt(Box::new(ast::AlterDatabaseSetStmt {
        dbname: str_at(frame, name_slot),
        setstmt: Box::new(node_at(frame, setstmt_slot)),
    }))
}

/// `DropdbStmt` 四形态（`DROP DATABASE [IF EXISTS] name [opt_with '('
/// drop_option_list ')']`；无选项形态 options 恒空列表 = 上游 NULL）。
pub fn drop_db(
    frame: &mut Frame,
    name_slot: usize,
    missing_ok: bool,
    options_slot: Option<usize>,
) -> Node {
    Node::DropdbStmt(Box::new(ast::DropdbStmt {
        dbname: str_at(frame, name_slot),
        missing_ok,
        options: match options_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
    }))
}

/// `drop_option: FORCE`（`makeDefElem("force", NULL, @1)`）。
pub fn drop_option_force(loc: i32) -> Node {
    ast::make_def_elem("force", Node::Empty, loc)
}

/// `CreateTableSpaceStmt`（`OptTableSpaceOwner` 经 `<node>` 通道：
/// `Node::RoleSpec` / `Node::Empty` = 上游 NULL）。
pub fn create_tablespace(
    frame: &mut Frame,
    name_slot: usize,
    owner_slot: usize,
    loc_slot: usize,
    options_slot: usize,
) -> Node {
    let owner = match node_at(frame, owner_slot) {
        Node::RoleSpec(spec) => Some(Box::new(spec)),
        _ => None,
    };
    Node::CreateTableSpaceStmt(Box::new(ast::CreateTableSpaceStmt {
        tablespacename: str_at(frame, name_slot),
        owner,
        location: str_at(frame, loc_slot),
        options: list_at(frame, options_slot),
    }))
}

/// `AlterTableSpaceOptionsStmt` 两形态（`ALTER TABLESPACE name
/// SET|RESET reloptions`）。
pub fn alter_tablespace_options(
    frame: &mut Frame,
    name_slot: usize,
    options_slot: usize,
    is_reset: bool,
) -> Node {
    Node::AlterTableSpaceOptionsStmt(Box::new(ast::AlterTableSpaceOptionsStmt {
        tablespacename: str_at(frame, name_slot),
        options: list_at(frame, options_slot),
        is_reset,
    }))
}

/// `DropTableSpaceStmt` 两形态。
pub fn drop_tablespace(frame: &mut Frame, name_slot: usize, missing_ok: bool) -> Node {
    Node::DropTableSpaceStmt(Box::new(ast::DropTableSpaceStmt {
        tablespacename: str_at(frame, name_slot),
        missing_ok,
    }))
}

/// `CreateStatsStmt` 两形态（`stxcomment` 语法无来源恒 NULL）。
pub fn create_stats(
    frame: &mut Frame,
    defnames_slot: usize,
    stat_types_slot: usize,
    exprs_slot: usize,
    relations_slot: usize,
    if_not_exists: bool,
) -> Node {
    Node::CreateStatsStmt(Box::new(ast::CreateStatsStmt {
        defnames: list_at(frame, defnames_slot),
        stat_types: list_at(frame, stat_types_slot),
        exprs: list_at(frame, exprs_slot),
        relations: list_at(frame, relations_slot),
        stxcomment: None,
        if_not_exists,
    }))
}

/// `stats_param: ColId`（`StatsElem { name, expr = NULL }`）。
pub fn stats_param_name(frame: &mut Frame, name_slot: usize) -> Node {
    Node::StatsElem(Box::new(ast::StatsElem {
        name: Some(str_at(frame, name_slot)),
        expr: Box::new(Node::Empty),
    }))
}

/// `stats_param` 表达式两臂（`StatsElem { name = NULL, expr }`）。
pub fn stats_param_expr(frame: &mut Frame, expr_slot: usize) -> Node {
    Node::StatsElem(Box::new(ast::StatsElem {
        name: None,
        expr: Box::new(node_at(frame, expr_slot)),
    }))
}

/// `AlterStatsStmt` 两形态。
pub fn alter_stats(
    frame: &mut Frame,
    defnames_slot: usize,
    missing_ok: bool,
    target_slot: usize,
) -> Node {
    Node::AlterStatsStmt(Box::new(ast::AlterStatsStmt {
        defnames: list_at(frame, defnames_slot),
        missing_ok,
        stxstattarget: ival_at(frame, target_slot),
    }))
}

/// `ClusterStmt` 三组形态共用（`relation`/`indexname` 缺省为 `None` =
/// 上游 NULL；`params` 由调用方给出 verbose/选项列表）。
pub fn cluster(
    frame: &mut Frame,
    verbose_params: Vec<Node>,
    rel_slot: Option<usize>,
    index_slot: Option<usize>,
) -> Node {
    Node::ClusterStmt(Box::new(ast::ClusterStmt {
        relation: match rel_slot {
            Some(s) => Some(range_at(frame, s)),
            None => None,
        },
        indexname: match index_slot {
            Some(s) => {
                let n = str_at(frame, s);
                if n.is_empty() {
                    None // opt_single_name 空串占位（pre-8.3 臂不用该通道）
                } else {
                    Some(n)
                }
            }
            None => None,
        },
        params: verbose_params,
    }))
}

/// `CLUSTER [opt_verbose]` 的 `params`（`verbose` 开关时
/// `lappend(NIL, makeDefElem("verbose", NULL, @2))`）。
pub fn cluster_verbose_params(frame: &Frame, verbose_slot: usize, loc: i32) -> Vec<Node> {
    if bool_at(frame, verbose_slot) {
        vec![ast::make_def_elem("verbose", Node::Empty, loc)]
    } else {
        Vec::new()
    }
}

/// `ReindexStmt` 三形态共用（`relation` 槽省略 = 该形态无该字段；
/// `name` 为 SCHEMA/all 形态的 `<str>`——`opt_single_name` 空串承载
/// 上游 NULL）。
pub fn reindex(
    frame: &mut Frame,
    kind_slot: usize,
    relation_slot: Option<usize>,
    name_slot: Option<usize>,
    params: Vec<Node>,
) -> Node {
    let name = match name_slot {
        Some(s) => {
            let n = str_at(frame, s);
            if n.is_empty() {
                None
            } else {
                Some(n)
            }
        }
        None => None,
    };
    Node::ReindexStmt(Box::new(ast::ReindexStmt {
        kind: ast::ReindexObjectType::from_code(ival_at(frame, kind_slot)),
        relation: match relation_slot {
            Some(s) => Some(range_at(frame, s)),
            None => None,
        },
        name,
        params,
    }))
}

/// `REINDEX opt_reindex_option_list SCHEMA opt_concurrently name`——该臂
/// `kind` 是语法常量（`REINDEX_OBJECT_SCHEMA`），不经 `<ival>` 槽。
pub fn reindex_schema(frame: &mut Frame, name_slot: usize, params: Vec<Node>) -> Node {
    Node::ReindexStmt(Box::new(ast::ReindexStmt {
        kind: ast::ReindexObjectType::Schema,
        relation: None,
        name: {
            let n = str_at(frame, name_slot);
            if n.is_empty() {
                None
            } else {
                Some(n)
            }
        },
        params,
    }))
}

/// `REINDEX` 的 `params`（`opt_reindex_option_list` + `CONCURRENTLY` 时
/// `lappend(params, makeDefElem("concurrently", NULL, @4))`）。
pub fn reindex_params(
    frame: &mut Frame,
    opts_slot: usize,
    concurrently_slot: usize,
    loc: i32,
) -> Vec<Node> {
    let mut params = list_at(frame, opts_slot);
    if bool_at(frame, concurrently_slot) {
        params.push(ast::make_def_elem("concurrently", Node::Empty, loc));
    }
    params
}

/// `CheckPointStmt`（上游叶节点，无字段）。
pub fn check_point() -> Node {
    Node::CheckPointStmt
}

/// `LoadStmt`（`LOAD file_name`）。
pub fn load(frame: &mut Frame, file_slot: usize) -> Node {
    Node::LoadStmt(Box::new(ast::LoadStmt {
        filename: str_at(frame, file_slot),
    }))
}

/// `AlterSystemStmt`（`ALTER SYSTEM SET|RESET …`）。
pub fn alter_system(frame: &mut Frame, setstmt_slot: usize) -> Node {
    Node::AlterSystemStmt(Box::new(ast::AlterSystemStmt {
        setstmt: Box::new(node_at(frame, setstmt_slot)),
    }))
}

// ---- 第二十九片：FDW / SERVER / USER MAPPING / IMPORT FOREIGN SCHEMA ----

/// `generic_option_elem`（`makeDefElem($1, $2, @1)`；选项名来自 `<str>` 槽）。
pub fn generic_option_elem(frame: &mut Frame, name_slot: usize, arg_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    let arg = node_at(frame, arg_slot);
    ast::make_def_elem(&name, arg, loc)
}

/// `alter_generic_option_elem` 的 `SET generic_option_elem` /
/// `ADD generic_option_elem` 臂（`$$ = $2; $$->defaction = DEFELEM_SET|ADD;`）。
pub fn generic_option_action(frame: &mut Frame, elem_slot: usize, action: ast::DefElemAction) -> Node {
    let mut node = node_at(frame, elem_slot);
    if let Node::DefElem(d) = &mut node {
        d.defaction = action;
    }
    node
}

/// `alter_generic_option_elem` 的 `DROP generic_option_name` 臂
/// （`makeDefElemExtended(NULL, $2, NULL, DEFELEM_DROP, @2)`）。
pub fn generic_option_drop(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    ast::make_def_elem_extended(&name, Node::Empty, ast::DefElemAction::Drop, loc)
}

/// `fdw_option`（`HANDLER|VALIDATOR handler_name` / `NO HANDLER|VALIDATOR`；
/// `makeDefElem("handler"|"validator", $2|NULL, @1)`）。
pub fn fdw_option(frame: &mut Frame, defname: &str, arg_slot: Option<usize>, loc: i32) -> Node {
    // handler_name 走既有 <list> 通道——arg = `Node::List(handler_name)`。
    let arg = match arg_slot {
        Some(s) => Node::List(list_at(frame, s)),
        None => Node::Empty,
    };
    ast::make_def_elem(defname, arg, loc)
}

/// `CreateFdwStmt`（`fdwname` + `opt_fdw_options` + `create_generic_options`）。
pub fn create_fdw(frame: &mut Frame, name_slot: usize, func_opts_slot: usize, opts_slot: usize) -> Node {
    Node::CreateFdwStmt(Box::new(ast::CreateFdwStmt {
        fdwname: str_at(frame, name_slot),
        func_options: list_at(frame, func_opts_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `AlterFdwStmt`（两形态：有/无 `alter_generic_options`；无 OPTIONS 形态
/// options = NIL = 空列表，上游同）。
pub fn alter_fdw(
    frame: &mut Frame,
    name_slot: usize,
    func_opts_slot: usize,
    opts_slot: Option<usize>,
) -> Node {
    Node::AlterFdwStmt(Box::new(ast::AlterFdwStmt {
        fdwname: str_at(frame, name_slot),
        func_options: list_at(frame, func_opts_slot),
        options: match opts_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
    }))
}

/// `opt_type` / `foreign_server_version` / `opt_foreign_server_version` 的
/// 空串 → `None` 归一（`<str>` 空串占位承载上游 NULL）。
fn opt_str(v: String) -> Option<String> {
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

/// `CreateForeignServerStmt`（两形态：有/无 `IF NOT EXISTS`）。
pub fn create_server(
    frame: &mut Frame,
    name_slot: usize,
    type_slot: usize,
    version_slot: usize,
    fdw_slot: usize,
    opts_slot: usize,
    if_not_exists: bool,
) -> Node {
    let servertype = opt_str(str_at(frame, type_slot));
    let version = opt_str(str_at(frame, version_slot));
    Node::CreateForeignServerStmt(Box::new(ast::CreateForeignServerStmt {
        servername: str_at(frame, name_slot),
        servertype,
        version,
        fdwname: str_at(frame, fdw_slot),
        options: list_at(frame, opts_slot),
        if_not_exists,
    }))
}

/// `AlterForeignServerStmt`（三形态：VERSION+OPTIONS / VERSION / OPTIONS；
/// `has_version` 记录 `VERSION` 子句的书写痕迹）。
pub fn alter_server(
    frame: &mut Frame,
    name_slot: usize,
    version_slot: Option<usize>,
    opts_slot: Option<usize>,
    has_version: bool,
) -> Node {
    Node::AlterForeignServerStmt(Box::new(ast::AlterForeignServerStmt {
        servername: str_at(frame, name_slot),
        version: version_slot.map(|s| opt_str(str_at(frame, s))).flatten(),
        has_version,
        options: match opts_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
    }))
}

/// `CreateUserMappingStmt`（两形态：有/无 `IF NOT EXISTS`）。
pub fn create_user_mapping(
    frame: &mut Frame,
    user_slot: usize,
    server_slot: usize,
    opts_slot: usize,
    if_not_exists: bool,
) -> Node {
    Node::CreateUserMappingStmt(Box::new(ast::CreateUserMappingStmt {
        user: Box::new(match node_at(frame, user_slot) {
            Node::RoleSpec(r) => r,
            _ => ast::RoleSpec::default(),
        }),
        servername: str_at(frame, server_slot),
        options: list_at(frame, opts_slot),
        if_not_exists,
    }))
}

/// `DropUserMappingStmt`（两形态：有/无 `IF EXISTS`）。
pub fn drop_user_mapping(frame: &mut Frame, user_slot: usize, server_slot: usize, missing_ok: bool) -> Node {
    Node::DropUserMappingStmt(Box::new(ast::DropUserMappingStmt {
        user: Box::new(match node_at(frame, user_slot) {
            Node::RoleSpec(r) => r,
            _ => ast::RoleSpec::default(),
        }),
        servername: str_at(frame, server_slot),
        missing_ok,
    }))
}

/// `AlterUserMappingStmt`。
pub fn alter_user_mapping(frame: &mut Frame, user_slot: usize, server_slot: usize, opts_slot: usize) -> Node {
    Node::AlterUserMappingStmt(Box::new(ast::AlterUserMappingStmt {
        user: Box::new(match node_at(frame, user_slot) {
            Node::RoleSpec(r) => r,
            _ => ast::RoleSpec::default(),
        }),
        servername: str_at(frame, server_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `import_qualification_type`（`LIMIT TO` = 1 / `EXCEPT` = 2，
/// 上游 `FDW_IMPORT_SCHEMA_*` 判别值经 `<ival>` 通道，D-42 口径）。
pub fn import_qualification_type(code: i64) -> i64 {
    code
}

/// `import_qualification`（限定形态 / ALL 空形态——上游 `ImportQual`
/// 容器镜像为 `Node::ImportQual`）。
pub fn import_qual(frame: &mut Frame, type_code: i64, list_slot: Option<usize>) -> Node {
    Node::ImportQual(Box::new(ast::ImportQual {
        list_type: ast::ImportForeignSchemaType::from_code(type_code),
        table_names: match list_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
    }))
}

/// `ImportForeignSchemaStmt`（拆 `ImportQual` 中间容器 → `list_type` +
/// `table_list`，上游同形）。
pub fn import_foreign_schema(
    frame: &mut Frame,
    remote_slot: usize,
    qual_slot: usize,
    server_slot: usize,
    local_slot: usize,
    opts_slot: usize,
) -> Node {
    let qual = match node_at(frame, qual_slot) {
        Node::ImportQual(q) => *q,
        _ => ast::ImportQual::default(),
    };
    Node::ImportForeignSchemaStmt(Box::new(ast::ImportForeignSchemaStmt {
        server_name: str_at(frame, server_slot),
        remote_schema: str_at(frame, remote_slot),
        local_schema: str_at(frame, local_slot),
        list_type: qual.list_type,
        table_list: qual.table_names,
        options: list_at(frame, opts_slot),
    }))
}

// ---- 第二十九片：PUBLICATION 族 ---------------------------------------------

/// `preprocess_pubobj_list` 镜像（上游 gram.y 静态函数，REL_16_16 全语义）：
/// 续接对象按前驱类型改写；TABLE 形态裸名转 `PublicationTable`
/// （`makeRangeVar(NULL, name, loc)`，inh = true）；schema 形态按
/// name/pubtable 有无精化；错误文案照录上游 errmsg。
pub fn preprocess_pubobj_list(objs: Vec<Node>) -> Result<Vec<Node>, (&'static str, i32)> {
    let mut prev_type = ast::PublicationObjSpecType::Continuation;
    let mut out = Vec::with_capacity(objs.len());
    for node in objs {
        let mut obj = match node {
            Node::PublicationObjSpec(p) => *p,
            // 语法保证元素形状；防御分支同文案拒绝。
            _ => return Err(("invalid publication object list", 0)),
        };
        if obj.pubobjtype == ast::PublicationObjSpecType::Continuation && prev_type == ast::PublicationObjSpecType::Continuation {
            // 首元素（或双续接）= 上游 ereport "invalid publication object list"。
            return Err(("invalid publication object list", obj.location));
        }
        if obj.pubobjtype == ast::PublicationObjSpecType::Continuation {
            obj.pubobjtype = prev_type;
        }
        match obj.pubobjtype {
            ast::PublicationObjSpecType::Table => {
                if obj.name.is_none() && obj.pubtable.is_none() {
                    return Err(("invalid table name", obj.location));
                }
                if let Some(name) = obj.name.take() {
                    // 裸名转 PublicationTable（makeRangeVar：inh = true）。
                    let mut rv = ast::RangeVar::default();
                    rv.relname = name;
                    rv.inh = true;
                    rv.location = obj.location;
                    obj.pubtable = Some(Box::new(ast::PublicationTable {
                        relation: rv,
                        columns: Vec::new(),
                        where_clause: Box::new(Node::Empty),
                    }));
                }
            }
            ast::PublicationObjSpecType::TablesInSchema | ast::PublicationObjSpecType::TablesInCurSchema => {
                if let Some(pt) = &obj.pubtable {
                    if !pt.where_clause.is_empty() {
                        return Err(("WHERE clause not allowed for schema", obj.location));
                    }
                    if !pt.columns.is_empty() {
                        return Err(("column specification not allowed for schema", obj.location));
                    }
                }
                // 按 name/pubtable 有无精化 schema 形态（上游注释照录）。
                if obj.name.is_some() {
                    obj.pubobjtype = ast::PublicationObjSpecType::TablesInSchema;
                } else if obj.pubtable.is_none() {
                    obj.pubobjtype = ast::PublicationObjSpecType::TablesInCurSchema;
                } else {
                    return Err(("invalid schema name", obj.location));
                }
            }
            ast::PublicationObjSpecType::Continuation => unreachable!("continuation already resolved"),
        }
        prev_type = obj.pubobjtype;
        out.push(Node::PublicationObjSpec(Box::new(obj)));
    }
    Ok(out)
}

/// `PublicationObjSpec: TABLE relation_expr opt_column_list OptWhereClause`
/// （pubobjtype = TABLE，location 不设置 = 0——canonical unparse 依此还原
/// `TABLE` 前缀）。
pub fn pub_obj_table(frame: &mut Frame, rel_slot: usize, cols_slot: usize, where_slot: usize) -> Node {
    let relation = range_at(frame, rel_slot);
    let columns = list_at(frame, cols_slot);
    let where_clause = node_at(frame, where_slot);
    Node::PublicationObjSpec(Box::new(ast::PublicationObjSpec {
        pubobjtype: ast::PublicationObjSpecType::Table,
        name: None,
        pubtable: Some(Box::new(ast::PublicationTable {
            relation: *relation,
            columns,
            where_clause: Box::new(where_clause),
        })),
        location: 0,
    }))
}

/// `PublicationObjSpec: TABLES IN SCHEMA ColId`。
pub fn pub_obj_tables_in_schema(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let name = str_at(frame, name_slot);
    Node::PublicationObjSpec(Box::new(ast::PublicationObjSpec {
        pubobjtype: ast::PublicationObjSpecType::TablesInSchema,
        name: Some(name),
        pubtable: None,
        location: loc,
    }))
}

/// `PublicationObjSpec: ColId [indirection] opt_column_list OptWhereClause`
/// 续接臂——有列清单/条件或带 indirection 时建 `PublicationTable`
/// （`makeRangeVar` / `makeRangeVarFromQualifiedName` 镜像），否则只留名。
pub fn pub_obj_continuation(
    frame: &mut Frame,
    name_slot: usize,
    ind_slot: Option<usize>,
    cols_slot: usize,
    where_slot: usize,
    loc: i32,
) -> Result<Node, (&'static str, i32)> {
    let name = str_at(frame, name_slot);
    let columns = list_at(frame, cols_slot);
    let where_clause = node_at(frame, where_slot);
    let has_decor = !columns.is_empty() || !where_clause.is_empty() || ind_slot.is_some();
    let mut obj = ast::PublicationObjSpec {
        pubobjtype: ast::PublicationObjSpecType::Continuation,
        name: None,
        pubtable: None,
        location: loc,
    };
    if has_decor {
        let relation = match ind_slot {
            None => {
                let mut rv = ast::RangeVar::default();
                rv.relname = name;
                rv.inh = true;
                rv.location = loc;
                rv
            }
            Some(slot) => {
                // makeRangeVarFromQualifiedName 镜像（check_qualified_name：
                // 下标/'*' 一律 syntax error；长度 1..=3 分派）。
                let indirection = list_at(frame, slot);
                let mut parts = vec![name];
                for f in &indirection {
                    match f {
                        Node::String(s) => parts.push(s.clone()),
                        // '[' a_expr ']' / '*' 等非 String 元素：上游
                        // check_qualified_name 直接 parser_yyerror("syntax error")。
                        _ => return Err(("syntax error", loc)),
                    }
                }
                let mut rv = ast::RangeVar::default();
                rv.location = loc;
                match parts.len() {
                    1 => rv.relname = parts.pop().unwrap_or_default(),
                    2 => {
                        rv.relname = parts.pop().unwrap_or_default();
                        rv.schemaname = Some(parts.pop().unwrap_or_default());
                    }
                    3 => {
                        rv.relname = parts.pop().unwrap_or_default();
                        rv.schemaname = Some(parts.pop().unwrap_or_default());
                        rv.catalogname = Some(parts.pop().unwrap_or_default());
                    }
                    _ => {
                        // 上游：“improper qualified name (too many dotted names)”。
                        return Err(("improper qualified name (too many dotted names)", loc));
                    }
                }
                rv
            }
        };
        obj.pubtable = Some(Box::new(ast::PublicationTable {
            relation,
            columns,
            where_clause: Box::new(where_clause),
        }));
    } else {
        obj.name = Some(name);
    }
    Ok(Node::PublicationObjSpec(Box::new(obj)))
}

/// `PublicationObjSpec: extended_relation_expr opt_column_list OptWhereClause`
/// 续接臂（`tbl *` / `ONLY tbl` / `ONLY (tbl)`；location 不设置 = 0）。
pub fn pub_obj_continuation_extended(frame: &mut Frame, rel_slot: usize, cols_slot: usize, where_slot: usize) -> Node {
    let relation = range_at(frame, rel_slot);
    let columns = list_at(frame, cols_slot);
    let where_clause = node_at(frame, where_slot);
    Node::PublicationObjSpec(Box::new(ast::PublicationObjSpec {
        pubobjtype: ast::PublicationObjSpecType::Continuation,
        name: None,
        pubtable: Some(Box::new(ast::PublicationTable {
            relation: *relation,
            columns,
            where_clause: Box::new(where_clause),
        })),
        location: 0,
    }))
}

/// `PublicationObjSpec: CURRENT_SCHEMA` / `TABLES IN SCHEMA CURRENT_SCHEMA`
/// 续接/关键字臂共用。
pub fn pub_obj_current_schema(in_schema: bool, loc: i32) -> Node {
    Node::PublicationObjSpec(Box::new(ast::PublicationObjSpec {
        pubobjtype: if in_schema {
            ast::PublicationObjSpecType::TablesInCurSchema
        } else {
            ast::PublicationObjSpecType::Continuation
        },
        name: None,
        pubtable: None,
        location: loc,
    }))
}

/// `CreatePublicationStmt`（三形态：无 FOR / FOR ALL TABLES / FOR
/// pub_obj_list；后两者经 `preprocess_pubobj_list` 镜像改写）。
pub fn create_publication(
    frame: &mut Frame,
    name_slot: usize,
    obj_slot: Option<usize>,
    opts_slot: usize,
    for_all_tables: bool,
) -> Result<Node, (&'static str, i32)> {
    let pubobjects = match obj_slot {
        Some(s) => preprocess_pubobj_list(list_at(frame, s))?,
        None => Vec::new(),
    };
    Ok(Node::CreatePublicationStmt(Box::new(
        ast::CreatePublicationStmt {
            pubname: str_at(frame, name_slot),
            options: list_at(frame, opts_slot),
            pubobjects,
            for_all_tables,
        },
    )))
}

/// `AlterPublicationStmt`（SET definition / ADD|SET|DROP pub_obj_list；
/// 对象族形态经 `preprocess_pubobj_list` 镜像改写）。
pub fn alter_publication(
    frame: &mut Frame,
    name_slot: usize,
    action: Option<ast::AlterPublicationAction>,
    opts_slot: Option<usize>,
    obj_slot: Option<usize>,
) -> Result<Node, (&'static str, i32)> {
    let pubobjects = match obj_slot {
        Some(s) => preprocess_pubobj_list(list_at(frame, s))?,
        None => Vec::new(),
    };
    Ok(Node::AlterPublicationStmt(Box::new(
        ast::AlterPublicationStmt {
            pubname: str_at(frame, name_slot),
            action,
            options: match opts_slot {
                Some(s) => list_at(frame, s),
                None => Vec::new(),
            },
            pubobjects,
        },
    )))
}

// ---- 第二十九片：SUBSCRIPTION 族 --------------------------------------------

/// `CreateSubscriptionStmt`。
pub fn create_subscription(
    frame: &mut Frame,
    name_slot: usize,
    conn_slot: usize,
    pub_slot: usize,
    opts_slot: usize,
) -> Node {
    Node::CreateSubscriptionStmt(Box::new(ast::CreateSubscriptionStmt {
        subname: str_at(frame, name_slot),
        conninfo: str_at(frame, conn_slot),
        publication: list_at(frame, pub_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `AlterSubscriptionStmt` 八形态（ENABLE/DISABLE 走专用辅助）。
#[allow(clippy::too_many_arguments)]
pub fn alter_subscription(
    frame: &mut Frame,
    kind: ast::AlterSubscriptionType,
    name_slot: usize,
    conn_slot: Option<usize>,
    pub_slot: Option<usize>,
    opts_slot: Option<usize>,
) -> Node {
    Node::AlterSubscriptionStmt(Box::new(ast::AlterSubscriptionStmt {
        kind,
        subname: str_at(frame, name_slot),
        conninfo: conn_slot.map(|s| str_at(frame, s)),
        publication: match pub_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
        options: match opts_slot {
            Some(s) => list_at(frame, s),
            None => Vec::new(),
        },
    }))
}

/// `ALTER SUBSCRIPTION name ENABLE|DISABLE`（options =
/// `[DefElem("enabled", makeBoolean(v), @1)]`——上游同）。
pub fn subscription_enabled(frame: &mut Frame, name_slot: usize, enabled: bool, loc: i32) -> Node {
    Node::AlterSubscriptionStmt(Box::new(ast::AlterSubscriptionStmt {
        kind: ast::AlterSubscriptionType::Enabled,
        subname: str_at(frame, name_slot),
        conninfo: None,
        publication: Vec::new(),
        options: vec![ast::make_def_elem(
            "enabled",
            ast::make_boolean(enabled),
            loc,
        )],
    }))
}

/// `DropSubscriptionStmt`（两形态：有/无 `IF EXISTS`）。
pub fn drop_subscription(frame: &mut Frame, name_slot: usize, behavior_slot: usize, missing_ok: bool) -> Node {
    Node::DropSubscriptionStmt(Box::new(ast::DropSubscriptionStmt {
        subname: str_at(frame, name_slot),
        missing_ok,
        behavior: frame[behavior_slot - 1].dbehavior,
    }))
}

// ---- 第二十九片：ALTER EXTENSION 族 / DROP OWNED / REASSIGN OWNED ----

/// `AlterExtensionStmt`（`UPDATE [alter_extension_opt_list]`）。
pub fn alter_extension(frame: &mut Frame, name_slot: usize, opts_slot: usize) -> Node {
    Node::AlterExtensionStmt(Box::new(ast::AlterExtensionStmt {
        extname: str_at(frame, name_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `alter_extension_opt_item`（`makeDefElem("new_version", makeString($2), @1)`
/// ——值是裸 `Node::String`，非 A_Const）。
pub fn alter_extension_opt_item(frame: &mut Frame, v_slot: usize, loc: i32) -> Node {
    let v = str_at(frame, v_slot);
    ast::make_def_elem("new_version", Node::String(v), loc)
}

/// `AlterExtensionContentsStmt` 十三形态的公共构造（`action` 取 `<ival>`
/// +1/-1 通道；`object` 由各槽位辅助按上游形状构造）。
fn alter_extension_contents_build(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype: ast::ObjectType,
    object: Node,
) -> Result<Node, &'static str> {
    let action = if frame[action_slot - 1].ival < 0 {
        ast::AlterExtensionAction::Drop
    } else {
        ast::AlterExtensionAction::Add
    };
    if matches!(objtype, ast::ObjectType::Unknown) {
        // 未知对象类型（语法不可达，防御分支）保持精确拒绝。
        return Err("ALTER EXTENSION ADD/DROP object type is not supported");
    }
    Ok(Node::AlterExtensionContentsStmt(Box::new(
        ast::AlterExtensionContentsStmt {
            extname: str_at(frame, name_slot),
            action,
            objtype,
            object: Box::new(object),
        },
    )))
}

/// 臂 1：`object_type_name name`（objtype 取 `<objtype>` 槽、裸名取 `<str>` 槽
/// ——字段级 take，臂内不留 `core_YYSType` 暂存槽）。
pub fn alter_extension_contents_named(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype_slot: usize,
    obj_name_slot: usize,
) -> Result<Node, &'static str> {
    let objtype = frame[objtype_slot - 1].objtype;
    let name = str_at(frame, obj_name_slot);
    alter_extension_contents_build(frame, name_slot, action_slot, objtype, Node::String(name))
}

/// 臂 2：`object_type_any_name any_name`（any_name 取 `<list>` 槽）。
pub fn alter_extension_contents_any_name(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype_slot: usize,
    any_name_slot: usize,
) -> Result<Node, &'static str> {
    let objtype = frame[objtype_slot - 1].objtype;
    let any_name = list_at(frame, any_name_slot);
    alter_extension_contents_build(frame, name_slot, action_slot, objtype, Node::List(any_name))
}

/// 臂 3/6/7/10/11：AGGREGATE/FUNCTION/OPERATOR/PROCEDURE/ROUTINE
/// （对象恒 `ObjectWithArgs`，走既有 `<node>` 槽）。
pub fn alter_extension_contents_node(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype: ast::ObjectType,
    object_slot: usize,
) -> Result<Node, &'static str> {
    let object = node_at(frame, object_slot);
    alter_extension_contents_build(frame, name_slot, action_slot, objtype, object)
}

/// 臂 5/13：DOMAIN/TYPE（对象为 `TypeName`，走既有 `<typnam>` 槽）。
pub fn alter_extension_contents_typnam(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype: ast::ObjectType,
    typnam_slot: usize,
) -> Result<Node, &'static str> {
    let tn = typnam_at(frame, typnam_slot);
    alter_extension_contents_build(frame, name_slot, action_slot, objtype, Node::TypeName(tn))
}

/// 臂 4：CAST（`list_make2($7, $9)`，两 `<typnam>` 槽）。
pub fn alter_extension_contents_cast(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    src_slot: usize,
    tgt_slot: usize,
) -> Result<Node, &'static str> {
    let src = typnam_at(frame, src_slot);
    let tgt = typnam_at(frame, tgt_slot);
    alter_extension_contents_build(
        frame,
        name_slot,
        action_slot,
        ast::ObjectType::Cast,
        Node::List(vec![Node::TypeName(src), Node::TypeName(tgt)]),
    )
}

/// 臂 12：TRANSFORM FOR Typename LANGUAGE name（`list_make2($7, makeString($9))`）。
pub fn alter_extension_contents_transform(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    ty_slot: usize,
    lang_slot: usize,
) -> Result<Node, &'static str> {
    let tn = typnam_at(frame, ty_slot);
    let lang = str_at(frame, lang_slot);
    alter_extension_contents_build(
        frame,
        name_slot,
        action_slot,
        ast::ObjectType::Transform,
        Node::List(vec![Node::TypeName(tn), Node::String(lang)]),
    )
}

/// 臂 8/9：OPERATOR CLASS|FAMILY any_name USING name
/// （`lcons(makeString($9), $7)`——am 名前插 any_name 列表）。
pub fn alter_extension_contents_am_list(
    frame: &mut Frame,
    name_slot: usize,
    action_slot: usize,
    objtype: ast::ObjectType,
    any_name_slot: usize,
    am_slot: usize,
) -> Result<Node, &'static str> {
    let mut lcons_obj = list_at(frame, any_name_slot);
    let am = str_at(frame, am_slot);
    lcons_obj.insert(0, Node::String(am));
    alter_extension_contents_build(frame, name_slot, action_slot, objtype, Node::List(lcons_obj))
}

/// `DropOwnedStmt`（`DROP OWNED BY role_list [opt_drop_behavior]`）。
pub fn drop_owned(frame: &mut Frame, roles_slot: usize, behavior_slot: usize) -> Node {
    Node::DropOwnedStmt(Box::new(ast::DropOwnedStmt {
        roles: list_at(frame, roles_slot),
        behavior: frame[behavior_slot - 1].dbehavior,
    }))
}

/// `ReassignOwnedStmt`（`REASSIGN OWNED BY role_list TO RoleSpec`）。
pub fn reassign_owned(frame: &mut Frame, roles_slot: usize, newrole_slot: usize) -> Node {
    Node::ReassignOwnedStmt(Box::new(ast::ReassignOwnedStmt {
        roles: list_at(frame, roles_slot),
        newrole: Box::new(match node_at(frame, newrole_slot) {
            Node::RoleSpec(r) => r,
            _ => ast::RoleSpec::default(),
        }),
    }))
}

// ---- 第三十片：ALTER RENAME / SET SCHEMA / OWNER 全对象族 ------------------
//
// 三条语句族的字段分工与上游一致：关系类对象（TABLE/VIEW/INDEX/SEQUENCE/
// MATVIEW/FOREIGN TABLE）走 `relation`（`<range>` 通道），列/约束/触发器/
// RULE/POLICY 走 `relation` + `subname`（宿主表 + 子对象名），非关系对象
// 走 `object`（`makeString` 单名 / any_name 列表 / lcons 形态 /
// ObjectWithArgs 签名），DATABASE/SCHEMA/TABLESPACE/ROLE 走 `subname`。
// 帮助函数按对象名承载形态分族（帧槽字段级 take，D-41/D-42 口径）。

/// `RenameStmt` 关系形态（`ALTER {TABLE|VIEW|INDEX|SEQUENCE|MATERIALIZED
/// VIEW|FOREIGN TABLE} [IF EXISTS] rel RENAME TO name`；片 21/已译臂同形，
/// 本片 FOREIGN TABLE 两臂并入）。
pub fn rename_relation(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    rel_slot: usize,
    newname_slot: usize,
    missing_ok: bool,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.relation_type = object_type;
    n.relation = *range_at(frame, rel_slot);
    n.subname = None;
    n.newname = str_at(frame, newname_slot);
    n.missing_ok = missing_ok;
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` 列形态（`ALTER {VIEW|MATERIALIZED VIEW|FOREIGN TABLE}
/// [IF EXISTS] rel RENAME [COLUMN] old TO new`；TABLE 两臂已译同形）。
pub fn rename_column(
    frame: &mut Frame,
    relation_type: ast::ObjectType,
    rel_slot: usize,
    subname_slot: usize,
    newname_slot: usize,
    missing_ok: bool,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = ast::ObjectType::Column;
    n.relation_type = relation_type;
    n.relation = *range_at(frame, rel_slot);
    n.subname = Some(str_at(frame, subname_slot));
    n.newname = str_at(frame, newname_slot);
    n.missing_ok = missing_ok;
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` 签名形态（AGGREGATE/FUNCTION/PROCEDURE/ROUTINE/OPERATOR，
/// `object = $n` 的 `ObjectWithArgs`）。
pub fn rename_object_args(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    args_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.object = Box::new(node_at(frame, args_slot));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` any_name 形态（COLLATION/CONVERSION/DOMAIN/STATISTICS/
/// TEXT SEARCH ×4/TYPE，`object = $n` 的限定名列表）。
pub fn rename_object_any_name(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.object = Box::new(Node::List(list_at(frame, name_slot)));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` 单名字符串形态（上游 `object = makeString($n)`：FDW/
/// LANGUAGE/PUBLICATION/SERVER/SUBSCRIPTION/EVENT TRIGGER）。
pub fn rename_object_string(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.object = Box::new(Node::String(str_at(frame, name_slot)));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` lcons 形态（OPCLASS/OPFAMILY，上游
/// `object = lcons(makeString(am), any_name)`——access method 名前插）。
pub fn rename_object_lcons(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    am_slot: usize,
    name_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    let mut parts = vec![Node::String(str_at(frame, am_slot))];
    parts.extend(list_at(frame, name_slot));
    n.object = Box::new(Node::List(parts));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` 裸名形态（DATABASE/SCHEMA/TABLESPACE，上游 `subname = $n`）。
pub fn rename_subname(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    subname_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.subname = Some(str_at(frame, subname_slot));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `RenameStmt` 宿主对象形态（POLICY/RULE，上游 `relation + subname`；
/// IF EXISTS 形态置 `missing_ok`）。
pub fn rename_rel_subname(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    subname_slot: usize,
    rel_slot: usize,
    newname_slot: usize,
    missing_ok: bool,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = object_type;
    n.relation = *range_at(frame, rel_slot);
    n.subname = Some(str_at(frame, subname_slot));
    n.newname = str_at(frame, newname_slot);
    n.missing_ok = missing_ok;
    Node::RenameStmt(Box::new(n))
}

/// `ALTER DOMAIN any_name RENAME CONSTRAINT name TO name`
/// （`RenameStmt { renameType = OBJECT_DOMCONSTRAINT, object, subname }`）。
pub fn rename_dom_constraint(
    frame: &mut Frame,
    name_slot: usize,
    subname_slot: usize,
    newname_slot: usize,
) -> Node {
    let mut n = ast::RenameStmt::default();
    n.rename_type = ast::ObjectType::DomConstraint;
    n.object = Box::new(Node::List(list_at(frame, name_slot)));
    n.subname = Some(str_at(frame, subname_slot));
    n.newname = str_at(frame, newname_slot);
    Node::RenameStmt(Box::new(n))
}

/// `ALTER TYPE any_name RENAME ATTRIBUTE name TO name [opt_drop_behavior]`
/// （`RenameStmt { renameType = OBJECT_ATTRIBUTE, relationType = OBJECT_TYPE,
/// relation = makeRangeVarFromAnyName(...) }`）。
pub fn rename_attribute(
    frame: &mut Frame,
    name_slot: usize,
    loc: i32,
    subname_slot: usize,
    newname_slot: usize,
    beh_slot: usize,
) -> Result<Node, String> {
    let names = list_at(frame, name_slot);
    let mut n = ast::RenameStmt::default();
    n.rename_type = ast::ObjectType::Attribute;
    n.relation_type = ast::ObjectType::Type;
    n.relation = range_var_from_any_name(names, loc)?;
    n.subname = Some(str_at(frame, subname_slot));
    n.newname = str_at(frame, newname_slot);
    n.behavior = drop_behavior_at(frame, beh_slot);
    Ok(Node::RenameStmt(Box::new(n)))
}

/// `AlterObjectSchemaStmt` 关系形态（`ALTER {TABLE|SEQUENCE|VIEW|MATERIALIZED
/// VIEW|FOREIGN TABLE} [IF EXISTS] rel SET SCHEMA name`）。
pub fn alter_obj_schema_relation(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    rel_slot: usize,
    newschema_slot: usize,
    missing_ok: bool,
) -> Node {
    Node::AlterObjectSchemaStmt(Box::new(ast::AlterObjectSchemaStmt {
        object_type,
        relation: *range_at(frame, rel_slot),
        object: Box::new(Node::Empty),
        newschema: str_at(frame, newschema_slot),
        missing_ok,
    }))
}

/// `AlterObjectSchemaStmt` 签名形态（AGGREGATE/FUNCTION/OPERATOR/PROCEDURE/
/// ROUTINE，`object = $n` 的 `ObjectWithArgs`）。
pub fn alter_obj_schema_args(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    args_slot: usize,
    newschema_slot: usize,
) -> Node {
    Node::AlterObjectSchemaStmt(Box::new(ast::AlterObjectSchemaStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(node_at(frame, args_slot)),
        newschema: str_at(frame, newschema_slot),
        missing_ok: false,
    }))
}

/// `AlterObjectSchemaStmt` any_name 形态（COLLATION/CONVERSION/DOMAIN/
/// STATISTICS/TEXT SEARCH ×4/TYPE）。
pub fn alter_obj_schema_any_name(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newschema_slot: usize,
) -> Node {
    Node::AlterObjectSchemaStmt(Box::new(ast::AlterObjectSchemaStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::List(list_at(frame, name_slot))),
        newschema: str_at(frame, newschema_slot),
        missing_ok: false,
    }))
}

/// `AlterObjectSchemaStmt` 单名字符串形态（EXTENSION，上游
/// `object = makeString($3)`）。
pub fn alter_obj_schema_string(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newschema_slot: usize,
) -> Node {
    Node::AlterObjectSchemaStmt(Box::new(ast::AlterObjectSchemaStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::String(str_at(frame, name_slot))),
        newschema: str_at(frame, newschema_slot),
        missing_ok: false,
    }))
}

/// `AlterObjectSchemaStmt` lcons 形态（OPCLASS/OPFAMILY，上游
/// `object = lcons(makeString(am), any_name)`）。
pub fn alter_obj_schema_lcons(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    am_slot: usize,
    name_slot: usize,
    newschema_slot: usize,
) -> Node {
    let mut parts = vec![Node::String(str_at(frame, am_slot))];
    parts.extend(list_at(frame, name_slot));
    Node::AlterObjectSchemaStmt(Box::new(ast::AlterObjectSchemaStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::List(parts)),
        newschema: str_at(frame, newschema_slot),
        missing_ok: false,
    }))
}

/// `AlterOwnerStmt` 签名/大对象号形态（`object = $n` 的 `<node>` 槽直取：
/// AGGREGATE/FUNCTION/PROCEDURE/ROUTINE/OPERATOR 的 `ObjectWithArgs` 与
/// LARGE OBJECT 的 `NumericOnly`）。
pub fn alter_owner_node(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    obj_slot: usize,
    newowner_slot: usize,
) -> Node {
    Node::AlterOwnerStmt(Box::new(ast::AlterOwnerStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(node_at(frame, obj_slot)),
        newowner: role_spec_at(frame, newowner_slot),
    }))
}

/// `AlterOwnerStmt` any_name 形态（COLLATION/CONVERSION/DOMAIN/STATISTICS/
/// TEXT SEARCH DICTIONARY|CONFIGURATION/TYPE，`object = $n` 的限定名列表）。
pub fn alter_owner_any_name(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newowner_slot: usize,
) -> Node {
    Node::AlterOwnerStmt(Box::new(ast::AlterOwnerStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::List(list_at(frame, name_slot))),
        newowner: role_spec_at(frame, newowner_slot),
    }))
}

/// `AlterOwnerStmt` 单名字符串形态（DATABASE/LANGUAGE/PUBLICATION/SCHEMA/
/// SERVER/SUBSCRIPTION/TABLESPACE/EVENT TRIGGER/FOREIGN DATA WRAPPER，
/// 上游 `object = makeString($n)`）。
pub fn alter_owner_string(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    name_slot: usize,
    newowner_slot: usize,
) -> Node {
    Node::AlterOwnerStmt(Box::new(ast::AlterOwnerStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::String(str_at(frame, name_slot))),
        newowner: role_spec_at(frame, newowner_slot),
    }))
}

/// `AlterOwnerStmt` lcons 形态（OPCLASS/OPFAMILY，上游
/// `object = lcons(makeString(am), any_name)`）。
pub fn alter_owner_lcons(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    am_slot: usize,
    name_slot: usize,
    newowner_slot: usize,
) -> Node {
    let mut parts = vec![Node::String(str_at(frame, am_slot))];
    parts.extend(list_at(frame, name_slot));
    Node::AlterOwnerStmt(Box::new(ast::AlterOwnerStmt {
        object_type,
        relation: ast::RangeVar::default(),
        object: Box::new(Node::List(parts)),
        newowner: role_spec_at(frame, newowner_slot),
    }))
}

/// `<node>` 槽 → `RoleSpec`（`OWNER TO RoleSpec` / `TO` 目标；非 RoleSpec
/// 槽位回退默认值——`RoleSpec` 通道恒定，防御分支）。
fn role_spec_at(frame: &mut Frame, slot: usize) -> ast::RoleSpec {
    match node_at(frame, slot) {
        Node::RoleSpec(r) => r,
        _ => ast::RoleSpec::default(),
    }
}

// ---- 第三十一片：对象管理收尾（COMMENT / ROLE / DOMAIN / LANGUAGE /
// EXTENSION / FOREIGN TABLE / ASSERTION / ALTER TYPE SET / DEPENDS /
// TABLESAMPLE）-------------------------------------------------------------

/// `comment_text` 的 `<node>` 载荷归一：`Node::String` → `Some`，
/// `Node::Empty` → `None`（`IS NULL`）。
fn comment_text_value(frame: &mut Frame, slot: usize) -> Option<String> {
    match node_at(frame, slot) {
        Node::String(s) => Some(s),
        _ => None,
    }
}

fn comment_build(frame: &mut Frame, objtype: ast::ObjectType, object: Node, comment_slot: usize) -> Node {
    let comment = comment_text_value(frame, comment_slot);
    Node::CommentStmt(Box::new(ast::CommentStmt {
        objtype,
        object: Box::new(object),
        comment,
    }))
}

/// `COMMENT ON object_type_any_name any_name IS comment_text` 与
/// `COMMENT ON COLUMN any_name IS comment_text`（object = any_name 列表）。
pub fn comment_any_name(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    name_slot: usize,
    comment_slot: usize,
) -> Node {
    let object = Node::List(list_at(frame, name_slot));
    comment_build(frame, objtype, object, comment_slot)
}

/// `COMMENT ON object_type_name name IS comment_text`（object = makeString）。
pub fn comment_name(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    name_slot: usize,
    comment_slot: usize,
) -> Node {
    let object = Node::String(str_at(frame, name_slot));
    comment_build(frame, objtype, object, comment_slot)
}

/// `COMMENT ON TYPE|DOMAIN Typename IS comment_text`（object = TypeName）。
pub fn comment_typnam(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    type_slot: usize,
    comment_slot: usize,
) -> Node {
    let object = Node::TypeName(typnam_at(frame, type_slot));
    comment_build(frame, objtype, object, comment_slot)
}

/// `COMMENT ON AGGREGATE|FUNCTION|OPERATOR|PROCEDURE|ROUTINE … IS` 与
/// `COMMENT ON LARGE OBJECT n IS`（object = 既有 `<node>` 槽）。
pub fn comment_node(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    object_slot: usize,
    comment_slot: usize,
) -> Node {
    let object = node_at(frame, object_slot);
    comment_build(frame, objtype, object, comment_slot)
}

/// `COMMENT ON CONSTRAINT name ON any_name` /
/// `COMMENT ON object_type_name_on_any_name name ON any_name`：
/// `lappend(any_name, makeString(name))`（表名段在前、子对象名收尾）。
pub fn comment_rel_subname(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    subname_slot: usize,
    any_name_slot: usize,
    comment_slot: usize,
) -> Node {
    let subname = str_at(frame, subname_slot);
    let mut parts = list_at(frame, any_name_slot);
    parts.push(Node::String(subname));
    comment_build(frame, objtype, Node::List(parts), comment_slot)
}

/// `COMMENT ON CONSTRAINT name ON DOMAIN any_name`：
/// `list_make2(makeTypeNameFromNameList($7), makeString($4))`。
pub fn comment_dom_constraint(
    frame: &mut Frame,
    cname_slot: usize,
    name_slot: usize,
    comment_slot: usize,
) -> Node {
    let cname = str_at(frame, cname_slot);
    let names = list_at(frame, name_slot);
    let tn = ast::type_name_from_names(names, -1);
    let object = Node::List(vec![
        Node::TypeName(Box::new(tn)),
        Node::String(cname),
    ]);
    comment_build(frame, ast::ObjectType::DomConstraint, object, comment_slot)
}

/// `COMMENT ON TRANSFORM FOR Typename LANGUAGE name`：
/// `list_make2($5, makeString($7))`。
pub fn comment_transform(
    frame: &mut Frame,
    type_slot: usize,
    lang_slot: usize,
    comment_slot: usize,
) -> Node {
    let tn = typnam_at(frame, type_slot);
    let lang = str_at(frame, lang_slot);
    let object = Node::List(vec![Node::TypeName(tn), Node::String(lang)]);
    comment_build(frame, ast::ObjectType::Transform, object, comment_slot)
}

/// `COMMENT ON OPERATOR CLASS|FAMILY any_name USING name`：
/// `lcons(makeString(am), any_name)`。
pub fn comment_lcons(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    am_slot: usize,
    name_slot: usize,
    comment_slot: usize,
) -> Node {
    let am = str_at(frame, am_slot);
    let mut parts = vec![Node::String(am)];
    parts.extend(list_at(frame, name_slot));
    comment_build(frame, objtype, Node::List(parts), comment_slot)
}

/// `COMMENT ON CAST '(' Typename AS Typename ')'`：
/// `list_make2($5, $7)`。
pub fn comment_cast(
    frame: &mut Frame,
    src_slot: usize,
    tgt_slot: usize,
    comment_slot: usize,
) -> Node {
    let src = typnam_at(frame, src_slot);
    let tgt = typnam_at(frame, tgt_slot);
    let object = Node::List(vec![Node::TypeName(src), Node::TypeName(tgt)]);
    comment_build(frame, ast::ObjectType::Cast, object, comment_slot)
}

/// `DropRoleStmt`（`DROP ROLE|USER|GROUP [IF EXISTS] role_list` 六臂共用）。
pub fn drop_role(frame: &mut Frame, roles_slot: usize, missing_ok: bool) -> Node {
    Node::DropRoleStmt(Box::new(ast::DropRoleStmt {
        roles: list_at(frame, roles_slot),
        missing_ok,
    }))
}

/// `AlterGroupStmt: ALTER GROUP RoleSpec add_drop USER role_list`
/// （上游产出 `AlterRoleStmt{role, action = ±1, options =
/// [DefElem("rolemembers", List(role_list), @6)]}`）。
pub fn alter_group(
    frame: &mut Frame,
    role_slot: usize,
    action_slot: usize,
    roles_slot: usize,
    loc: i32,
) -> Node {
    let mut n = ast::AlterRoleStmt::default();
    if let Node::RoleSpec(spec) = node_at(frame, role_slot) {
        n.role = spec;
    }
    n.action = ival_at(frame, action_slot) as i32;
    let roles = list_at(frame, roles_slot);
    n.options = vec![ast::make_def_elem(
        "rolemembers",
        Node::List(roles),
        loc,
    )];
    Node::AlterRoleStmt(Box::new(n))
}

/// `CreateDomainStmt: CREATE DOMAIN any_name opt_as Typename ColQualList`
/// （`SplitColQualList` 镜像：CollateClause 拆到 `coll_clause`，重复
/// COLLATE 返回 `Err(())` 由动作侧以上游同文案拒绝）。
pub fn create_domain(
    frame: &mut Frame,
    name_slot: usize,
    type_slot: usize,
    quals_slot: usize,
) -> Result<Node, ()> {
    let domainname = list_at(frame, name_slot);
    let type_name = *typnam_at(frame, type_slot);
    let quals = list_at(frame, quals_slot);
    let mut constraints: Vec<Node> = Vec::new();
    let mut coll_clause: Box<Node> = Box::new(Node::Empty);
    for q in quals {
        match q {
            Node::CollateClause(c) => {
                if !coll_clause.is_empty() {
                    return Err(());
                }
                coll_clause = Box::new(Node::CollateClause(c));
            }
            other => constraints.push(other),
        }
    }
    Ok(Node::CreateDomainStmt(Box::new(ast::CreateDomainStmt {
        domainname,
        type_name,
        constraints,
        coll_clause,
    })))
}

/// `AlterDomainStmt: ALTER DOMAIN any_name alter_column_default`
///（subtype `'T'`；`def` = 表达式或 `Node::Empty`（DROP DEFAULT））。
pub fn alter_domain_default(frame: &mut Frame, name_slot: usize, def_slot: usize) -> Node {
    let type_name = list_at(frame, name_slot);
    let def = node_at(frame, def_slot);
    Node::AlterDomainStmt(Box::new(ast::AlterDomainStmt {
        subtype: 'T',
        type_name,
        name: None,
        def: Box::new(def),
        behavior: ast::DropBehavior::Restrict,
        missing_ok: false,
    }))
}

/// `ALTER DOMAIN any_name {DROP|SET} NOT NULL`（subtype `'N'`/`'O'`）。
pub fn alter_domain_flag(frame: &mut Frame, subtype: char, name_slot: usize) -> Node {
    let type_name = list_at(frame, name_slot);
    Node::AlterDomainStmt(Box::new(ast::AlterDomainStmt {
        subtype,
        type_name,
        name: None,
        def: Box::new(Node::Empty),
        behavior: ast::DropBehavior::Restrict,
        missing_ok: false,
    }))
}

/// `ALTER DOMAIN any_name ADD TableConstraint`（subtype `'C'`）。
pub fn alter_domain_add_constraint(
    frame: &mut Frame,
    name_slot: usize,
    def_slot: usize,
) -> Node {
    let type_name = list_at(frame, name_slot);
    let def = node_at(frame, def_slot);
    Node::AlterDomainStmt(Box::new(ast::AlterDomainStmt {
        subtype: 'C',
        type_name,
        name: None,
        def: Box::new(def),
        behavior: ast::DropBehavior::Restrict,
        missing_ok: false,
    }))
}

/// `ALTER DOMAIN any_name DROP|VALIDATE CONSTRAINT name`（subtype `'X'`/`'V'`）。
pub fn alter_domain_constraint(
    frame: &mut Frame,
    subtype: char,
    name_slot: usize,
    cname_slot: usize,
    behavior_slot: Option<usize>,
    missing_ok: bool,
) -> Node {
    let type_name = list_at(frame, name_slot);
    let name = str_at(frame, cname_slot);
    let behavior = match behavior_slot {
        Some(s) => drop_behavior_at(frame, s),
        None => ast::DropBehavior::Restrict,
    };
    Node::AlterDomainStmt(Box::new(ast::AlterDomainStmt {
        subtype,
        type_name,
        name: Some(name),
        def: Box::new(Node::Empty),
        behavior,
        missing_ok,
    }))
}

/// `CreatePLangStmt` 参数缺失形态（上游转义为 `CreateExtensionStmt`：
/// `if_not_exists = opt_or_replace`、options = NIL）。
pub fn create_plang_ext(
    frame: &mut Frame,
    if_not_exists_slot: usize,
    name_slot: usize,
) -> Node {
    let if_not_exists = bool_at(frame, if_not_exists_slot);
    Node::CreateExtensionStmt(Box::new(ast::CreateExtensionStmt {
        extname: str_at(frame, name_slot),
        if_not_exists,
        options: Vec::new(),
    }))
}

/// `CreatePLangStmt` HANDLER 形态（`replace`/`pltrusted`/`plname`/
/// `plhandler`/`plinline`/`plvalidator` 全字段镜像）。
pub fn create_plang(
    frame: &mut Frame,
    replace_slot: usize,
    trusted_slot: usize,
    name_slot: usize,
    handler_slot: usize,
    inline_slot: usize,
    validator_slot: usize,
) -> Node {
    let replace = bool_at(frame, replace_slot);
    let pltrusted = bool_at(frame, trusted_slot);
    Node::CreatePLangStmt(Box::new(ast::CreatePLangStmt {
        replace,
        plname: str_at(frame, name_slot),
        plhandler: list_at(frame, handler_slot),
        plinline: list_at(frame, inline_slot),
        plvalidator: list_at(frame, validator_slot),
        pltrusted,
    }))
}

/// `CreateExtensionStmt`（两形态：有无 `IF NOT EXISTS`）。
pub fn create_extension_stmt(
    frame: &mut Frame,
    name_slot: usize,
    opts_slot: usize,
    if_not_exists: bool,
) -> Node {
    Node::CreateExtensionStmt(Box::new(ast::CreateExtensionStmt {
        extname: str_at(frame, name_slot),
        if_not_exists,
        options: list_at(frame, opts_slot),
    }))
}

/// `create_extension_opt_item: SCHEMA name` / `VERSION NonReservedWord_or_Sconst`
///（`makeDefElem("schema"|"new_version", makeString($2), @1)`——值是裸
/// `Node::String`，非 A_Const）。
pub fn create_extension_opt_str(
    frame: &mut Frame,
    defname: &str,
    value_slot: usize,
    loc: i32,
) -> Node {
    let v = str_at(frame, value_slot);
    ast::make_def_elem(defname, Node::String(v), loc)
}

/// `create_extension_opt_item: CASCADE`（`makeDefElem("cascade",
/// makeBoolean(true), @1)`）。
pub fn create_extension_opt_cascade(loc: i32) -> Node {
    ast::make_def_elem("cascade", ast::make_boolean(true), loc)
}

/// `CreateForeignTableStmt` 普通形态（`relkind = RELKIND_FOREIGN_TABLE`）。
pub fn create_foreign_table(
    frame: &mut Frame,
    rel_slot: usize,
    elts_slot: usize,
    inh_slot: usize,
    server_slot: usize,
    opts_slot: usize,
    if_not_exists: bool,
) -> Node {
    let mut relation = range_at(frame, rel_slot);
    relation.relpersistence = 'p';
    relation.inh = true;
    let mut base = ast::CreateStmt::default();
    base.relation = *relation;
    base.table_elts = list_at(frame, elts_slot);
    base.inh_relations = list_at(frame, inh_slot);
    base.of_typename = None;
    base.constraints = Vec::new();
    base.options = Vec::new();
    base.oncommit = ast::OnCommitAction::Noop;
    base.tablespacename = None;
    base.if_not_exists = if_not_exists;
    base.relkind = ast::RELKIND_FOREIGN_TABLE;
    Node::CreateForeignTableStmt(Box::new(ast::CreateForeignTableStmt {
        base,
        servername: str_at(frame, server_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `CreateForeignTableStmt` 的 `PARTITION OF` 形态（`inhRelations =
/// list_make1(parent)`、`partbound = $bound`、`relkind = 'f'`）。
pub fn create_foreign_table_partition_of(
    frame: &mut Frame,
    rel_slot: usize,
    parent_slot: usize,
    elts_slot: usize,
    bound_slot: usize,
    server_slot: usize,
    opts_slot: usize,
    if_not_exists: bool,
) -> Node {
    let mut relation = range_at(frame, rel_slot);
    relation.relpersistence = 'p';
    relation.inh = true;
    let mut parent = range_at(frame, parent_slot);
    parent.inh = true;
    let mut base = ast::CreateStmt::default();
    base.relation = *relation;
    base.table_elts = list_at(frame, elts_slot);
    base.inh_relations = vec![Node::RangeVar(*parent)];
    base.partbound = Box::new(node_at(frame, bound_slot));
    base.of_typename = None;
    base.constraints = Vec::new();
    base.options = Vec::new();
    base.oncommit = ast::OnCommitAction::Noop;
    base.tablespacename = None;
    base.if_not_exists = if_not_exists;
    base.relkind = ast::RELKIND_FOREIGN_TABLE;
    Node::CreateForeignTableStmt(Box::new(ast::CreateForeignTableStmt {
        base,
        servername: str_at(frame, server_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `CreateAssertionStmt: CREATE ASSERTION any_name CHECK '(' a_expr ')'
/// ConstraintAttributeSpec`（`constraint{contype = Assertion}`：断言名
/// 落 `conname`（any_name 点分连接）、表达式落 `raw_expr`、属性位落
/// Constraint 布尔旗标）。
pub fn create_assertion(
    frame: &mut Frame,
    name_slot: usize,
    expr_slot: usize,
    cas_slot: usize,
    loc: i32,
) -> Node {
    let names = list_at(frame, name_slot);
    let parts: Vec<String> = names
        .iter()
        .map(|n| match n {
            Node::String(s) => s.clone(),
            _ => String::new(),
        })
        .collect();
    let name = parts.join(".");
    let expr = node_at(frame, expr_slot);
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, not_valid, no_inherit) =
        process_cas_bits(cas, "ASSERTION", true, true, true).unwrap_or((false, false, false, false));
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Assertion;
    c.conname = if name.is_empty() { None } else { Some(name) };
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    c.skip_validation = not_valid;
    c.is_no_inherit = no_inherit;
    c.initially_valid = !not_valid;
    c.raw_expr = Box::new(expr);
    c.cooked_expr = Box::new(Node::Empty);
    c.location = loc;
    Node::CreateAssertionStmt(Box::new(ast::CreateAssertionStmt { constraint: c }))
}

/// `AlterTypeStmt: ALTER TYPE any_name SET '(' operator_def_list ')'`。
pub fn alter_type_stmt(frame: &mut Frame, name_slot: usize, opts_slot: usize) -> Node {
    Node::AlterTypeStmt(Box::new(ast::AlterTypeStmt {
        type_name: list_at(frame, name_slot),
        options: list_at(frame, opts_slot),
    }))
}

/// `AlterObjectDependsStmt` 函数族形态（FUNCTION/PROCEDURE/ROUTINE：
/// `object = ObjectWithArgs`，`relation` 留空）。
pub fn alter_object_depends_args(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    object_slot: usize,
    no_slot: usize,
    ext_slot: usize,
) -> Node {
    let remove = bool_at(frame, no_slot);
    let extname = str_at(frame, ext_slot);
    let object = node_at(frame, object_slot);
    Node::AlterObjectDependsStmt(Box::new(ast::AlterObjectDependsStmt {
        object_type,
        relation: Box::new(Node::Empty),
        object: Box::new(object),
        extname,
        remove,
    }))
}

/// `AlterObjectDependsStmt` 关系形态（MATERIALIZED VIEW/INDEX：
/// `relation = RangeVar`，`object` 留空）。
pub fn alter_object_depends_rel(
    frame: &mut Frame,
    object_type: ast::ObjectType,
    rel_slot: usize,
    no_slot: usize,
    ext_slot: usize,
) -> Node {
    let remove = bool_at(frame, no_slot);
    let extname = str_at(frame, ext_slot);
    let relation = range_at(frame, rel_slot);
    Node::AlterObjectDependsStmt(Box::new(ast::AlterObjectDependsStmt {
        object_type,
        relation: Box::new(Node::RangeVar(*relation)),
        object: Box::new(Node::Empty),
        extname,
        remove,
    }))
}

/// `tablesample_clause: TABLESAMPLE func_name '(' expr_list ')'
/// opt_repeatable_clause`（`relation` 由外层 `table_ref` 填充）。
pub fn tablesample_clause(
    frame: &mut Frame,
    method_slot: usize,
    args_slot: usize,
    repeatable_slot: usize,
    loc: i32,
) -> Node {
    let method = list_at(frame, method_slot);
    let args = list_at(frame, args_slot);
    let repeatable = node_at(frame, repeatable_slot);
    Node::RangeTableSample(Box::new(ast::RangeTableSample {
        relation: Box::new(Node::Empty),
        method,
        args,
        repeatable: Box::new(repeatable),
        location: loc,
    }))
}

/// `table_ref: relation_expr opt_alias_clause tablesample_clause`
/// （把带别名的关系塞进 RangeTableSample.relation）。
pub fn range_table_sample(
    frame: &mut Frame,
    rel_slot: usize,
    alias_slot: usize,
    sample_slot: usize,
) -> Node {
    let mut rel = range_at(frame, rel_slot);
    rel.alias = frame[alias_slot - 1].alias.take().map(|a| *a);
    let mut ts = match node_at(frame, sample_slot) {
        Node::RangeTableSample(ts) => ts,
        _ => return Node::Empty,
    };
    ts.relation = Box::new(Node::RangeVar(*rel));
    Node::RangeTableSample(ts)
}

// ---- 第三十二片：XMLTABLE / CREATE CONVERSION / ALTER TABLE 收尾 ----

fn target_at(frame: &mut Frame, slot: usize) -> Box<ast::ResTarget> {
    ::std::mem::take(&mut frame[slot - 1].target)
}

/// `xmltable_column_el: ColId Typename`（无列选项）。
pub fn xmltable_column_basic(frame: &mut Frame, name_slot: usize, tn_slot: usize, loc: i32) -> Node {
    let colname = str_at(frame, name_slot);
    let type_name = *typnam_at(frame, tn_slot);
    Node::RangeTableFuncCol(Box::new(ast::RangeTableFuncCol {
        colname,
        type_name: Some(type_name),
        is_for_ordinality: false,
        colexpr: Box::new(Node::Empty),
        coldefexpr: Box::new(Node::Empty),
        is_not_null: false,
        location: loc,
    }))
}

/// `xmltable_column_el: ColId FOR ORDINALITY`。
pub fn xmltable_column_ordinality(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let colname = str_at(frame, name_slot);
    Node::RangeTableFuncCol(Box::new(ast::RangeTableFuncCol {
        colname,
        type_name: None,
        is_for_ordinality: true,
        colexpr: Box::new(Node::Empty),
        coldefexpr: Box::new(Node::Empty),
        is_not_null: false,
        location: loc,
    }))
}

/// `xmltable_column_el: ColId Typename xmltable_column_option_list`
/// （逐项校验 `default`/`path`/`__pg__is_not_null`，错误位置为
/// `DefElem.location`；其它选项名按上游同文案拒绝）。
pub fn xmltable_column_options(
    frame: &mut Frame,
    name_slot: usize,
    tn_slot: usize,
    opts_slot: usize,
    loc: i32,
) -> Result<Node, (String, i32)> {
    let colname = str_at(frame, name_slot);
    let type_name = *typnam_at(frame, tn_slot);
    let options = list_at(frame, opts_slot);
    let mut colexpr = Node::Empty;
    let mut coldefexpr = Node::Empty;
    let mut colexpr_seen = false;
    let mut coldefexpr_seen = false;
    let mut is_not_null = false;
    let mut nullability_seen = false;
    for option in options {
        let Node::DefElem(d) = option else {
            return Err(("syntax error".to_string(), loc));
        };
        let defname = d.defname.clone();
        let dloc = d.location;
        let arg = *d.arg;
        match defname.as_str() {
            "default" => {
                if coldefexpr_seen {
                    return Err(("only one DEFAULT value is allowed".to_string(), dloc));
                }
                coldefexpr = arg;
                coldefexpr_seen = true;
            }
            "path" => {
                if colexpr_seen {
                    return Err((
                        "only one PATH value per column is allowed".to_string(),
                        dloc,
                    ));
                }
                colexpr = arg;
                colexpr_seen = true;
            }
            "__pg__is_not_null" => {
                if nullability_seen {
                    return Err((
                        format!(
                            "conflicting or redundant NULL / NOT NULL declarations for column \"{colname}\""
                        ),
                        dloc,
                    ));
                }
                is_not_null = matches!(&arg, Node::AConst(c) if c.bool == Some(true));
                nullability_seen = true;
            }
            _ => {
                return Err((
                    format!("unrecognized column option \"{defname}\""),
                    dloc,
                ));
            }
        }
    }
    Ok(Node::RangeTableFuncCol(Box::new(ast::RangeTableFuncCol {
        colname,
        type_name: Some(type_name),
        is_for_ordinality: false,
        colexpr: Box::new(colexpr),
        coldefexpr: Box::new(coldefexpr),
        is_not_null,
        location: loc,
    })))
}

/// `xmltable_column_option_el: IDENT b_expr`
/// （保留名 `__pg__is_not_null` 上游同文案拒绝）。
pub fn xmltable_column_option_ident(
    frame: &mut Frame,
    name_slot: usize,
    expr_slot: usize,
    loc: i32,
) -> Result<Node, String> {
    let name = str_at(frame, name_slot);
    if name == "__pg__is_not_null" {
        return Err(format!(
            "option name \"{name}\" cannot be used in XMLTABLE"
        ));
    }
    let expr = node_at(frame, expr_slot);
    Ok(ast::make_def_elem(&name, expr, loc))
}

/// `xmltable_column_option_el: DEFAULT b_expr` / `NOT NULL` / `NULL`
/// （带表达式的选项臂；无表达式臂见 [`xmltable_option_bool`]）。
pub fn xmltable_option_expr(frame: &mut Frame, defname: &str, expr_slot: usize, loc: i32) -> Node {
    let expr = node_at(frame, expr_slot);
    ast::make_def_elem(defname, expr, loc)
}

/// `xmltable_column_option_el: NOT NULL_P` / `NULL_P`。
pub fn xmltable_option_bool(defname: &str, value: bool, loc: i32) -> Node {
    ast::make_def_elem(defname, ast::make_boolean(value), loc)
}

/// `xmltable: XMLTABLE '(' c_expr xmlexists_argument COLUMNS
/// xmltable_column_list ')'` 两形态（有/无 `XMLNAMESPACES`）。
pub fn xmltable(
    frame: &mut Frame,
    row_slot: usize,
    doc_slot: usize,
    columns_slot: usize,
    ns_slot: Option<usize>,
    loc: i32,
) -> Node {
    let rowexpr = node_at(frame, row_slot);
    let docexpr = node_at(frame, doc_slot);
    let columns = list_at(frame, columns_slot);
    let namespaces = ns_slot.map(|s| list_at(frame, s)).unwrap_or_default();
    Node::RangeTableFunc(Box::new(ast::RangeTableFunc {
        lateral: false,
        docexpr: Box::new(docexpr),
        rowexpr: Box::new(rowexpr),
        namespaces,
        alias: None,
        columns,
        location: loc,
    }))
}

/// `table_ref: [LATERAL] xmltable opt_alias_clause`
/// （装配 lateral 与 FROM 别名）。
pub fn range_table_func(
    frame: &mut Frame,
    func_slot: usize,
    alias_slot: usize,
    lateral: bool,
) -> Node {
    let mut node = node_at(frame, func_slot);
    let alias = frame[alias_slot - 1].alias.take().map(|a| *a);
    match &mut node {
        Node::RangeTableFunc(rt) => {
            rt.lateral = lateral;
            rt.alias = alias;
            node
        }
        _ => Node::Empty,
    }
}

/// `xml_namespace_el: b_expr AS ColLabel`（`ResTarget`，name = ColLabel）。
pub fn xml_namespace_named(
    frame: &mut Frame,
    expr_slot: usize,
    name_slot: usize,
    loc: i32,
) -> Box<ast::ResTarget> {
    let expr = node_at(frame, expr_slot);
    let name = str_at(frame, name_slot);
    let mut rt = Box::<ast::ResTarget>::default();
    rt.name = Some(name);
    rt.indirection = Vec::new();
    rt.val = Box::new(expr);
    rt.location = loc;
    rt
}

/// `xml_namespace_el: DEFAULT b_expr`（`ResTarget`，name = NULL）。
pub fn xml_namespace_default(frame: &mut Frame, expr_slot: usize, loc: i32) -> Box<ast::ResTarget> {
    let expr = node_at(frame, expr_slot);
    let mut rt = Box::<ast::ResTarget>::default();
    rt.name = None;
    rt.indirection = Vec::new();
    rt.val = Box::new(expr);
    rt.location = loc;
    rt
}

/// `xml_namespace_list: xml_namespace_el`（`<target>` 通道 → `<list>`）。
pub fn xml_namespace_list1(frame: &mut Frame, slot: usize) -> Vec<Node> {
    vec![Node::ResTarget(*target_at(frame, slot))]
}

/// `xml_namespace_list: xml_namespace_list ',' xml_namespace_el`。
pub fn xml_namespace_list_push(frame: &mut Frame, list_slot: usize, item_slot: usize) -> Vec<Node> {
    let mut list = list_at(frame, list_slot);
    list.push(Node::ResTarget(*target_at(frame, item_slot)));
    list
}

/// `CreateConversionStmt: CREATE opt_default CONVERSION_P any_name FOR Sconst
/// TO Sconst FROM any_name`。
pub fn create_conversion(
    frame: &mut Frame,
    def_slot: usize,
    name_slot: usize,
    for_slot: usize,
    to_slot: usize,
    func_slot: usize,
) -> Node {
    let def = bool_at(frame, def_slot);
    let conversion_name = list_at(frame, name_slot);
    let for_encoding_name = str_at(frame, for_slot);
    let to_encoding_name = str_at(frame, to_slot);
    let func_name = list_at(frame, func_slot);
    Node::CreateConversionStmt(Box::new(ast::CreateConversionStmt {
        conversion_name,
        for_encoding_name,
        to_encoding_name,
        func_name,
        def,
    }))
}

// ---- ALTER TABLE 剩余子命令（25 臂）与 ALL IN TABLESPACE ----

/// 无载荷子命令（SET WITHOUT OIDS / SET WITHOUT CLUSTER / SET LOGGED /
/// SET UNLOGGED / NOT OF 等）。
pub fn alter_table_cmd_plain(subtype: ast::AlterTableType) -> Node {
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype,
        ..Default::default()
    }))
}

/// 仅带 `name`（可选 `IF EXISTS`）的子命令（CLUSTER ON / SET ACCESS METHOD /
/// SET TABLESPACE / DROP IDENTITY）。
pub fn alter_table_cmd_name(
    frame: &mut Frame,
    subtype: ast::AlterTableType,
    name_slot: usize,
    missing_ok: bool,
) -> Node {
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype,
        name: Some(str_at(frame, name_slot)),
        missing_ok,
        ..Default::default()
    }))
}

/// `ALTER opt_column ColId SET STATISTICS SignedIconst`。
pub fn alter_table_cmd_set_statistics(frame: &mut Frame, name_slot: usize, val_slot: usize) -> Node {
    let val = ival_at(frame, val_slot);
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::SetStatistics,
        name: Some(str_at(frame, name_slot)),
        def: Box::new(ast::make_int_const(val, -1)),
        ..Default::default()
    }))
}

/// `ALTER opt_column Iconst SET STATISTICS SignedIconst`（列号范围校验与
/// 上游同文案；span 由动作侧锚在 Iconst 槽）。
pub fn alter_table_cmd_set_statistics_num(
    frame: &mut Frame,
    num_slot: usize,
    val_slot: usize,
) -> Result<Node, String> {
    let num = ival_at(frame, num_slot);
    if num <= 0 || num > i16::MAX as i64 {
        return Err(format!(
            "column number must be in range from 1 to {}",
            i16::MAX
        ));
    }
    let val = ival_at(frame, val_slot);
    Ok(Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::SetStatistics,
        num: num as i16,
        def: Box::new(ast::make_int_const(val, -1)),
        ..Default::default()
    })))
}

/// `SET|RESET reloptions` / `ALTER COLUMN … SET|RESET reloptions` /
/// `ALTER COLUMN … alter_generic_options` / `alter_generic_options`
/// （`def = List(DefElem)`）。
pub fn alter_table_cmd_list(
    frame: &mut Frame,
    subtype: ast::AlterTableType,
    name_slot: Option<usize>,
    list_slot: usize,
) -> Node {
    let name = name_slot.map(|s| str_at(frame, s));
    let def = Node::List(list_at(frame, list_slot));
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype,
        name,
        def: Box::new(def),
        ..Default::default()
    }))
}

/// `ALTER opt_column ColId SET column_compression`（`def = makeString($5)`）。
pub fn alter_table_cmd_string(
    frame: &mut Frame,
    subtype: ast::AlterTableType,
    name_slot: usize,
    str_slot: usize,
) -> Node {
    let name = str_at(frame, name_slot);
    let value = str_at(frame, str_slot);
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype,
        name: Some(name),
        def: Box::new(Node::String(value)),
        ..Default::default()
    }))
}

/// `ALTER opt_column ColId ADD_P GENERATED generated_when AS IDENTITY_P
/// OptParenthesizedSeqOptList`。
pub fn alter_table_cmd_add_identity(
    frame: &mut Frame,
    name_slot: usize,
    when_slot: usize,
    opts_slot: usize,
    loc: i32,
) -> Node {
    let when = ival_at(frame, when_slot) as u8 as char;
    let options = list_at(frame, opts_slot);
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Identity;
    c.generated_when = when;
    c.options = options;
    c.location = loc;
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::AddIdentity,
        name: Some(str_at(frame, name_slot)),
        def: Box::new(Node::Constraint(Box::new(c))),
        ..Default::default()
    }))
}

/// `ALTER opt_column ColId DROP IDENTITY_P [IF EXISTS]`。
pub fn alter_table_cmd_drop_identity(
    frame: &mut Frame,
    name_slot: usize,
    missing_ok: bool,
) -> Node {
    alter_table_cmd_name(
        frame,
        ast::AlterTableType::DropIdentity,
        name_slot,
        missing_ok,
    )
}

/// `ALTER CONSTRAINT name ConstraintAttributeSpec`（`CONSTR_FOREIGN` +
/// `processCASbits`；NOT VALID / NO INHERIT 按上游同文案拒绝）。
pub fn alter_table_cmd_alter_constraint(
    frame: &mut Frame,
    name_slot: usize,
    cas_slot: usize,
) -> Result<Node, String> {
    let cas = ival_at(frame, cas_slot);
    let (deferrable, initdeferred, _, _) =
        process_cas_bits(cas, "FOREIGN KEY", true, false, false)?;
    let mut c = ast::Constraint::default();
    c.contype = ast::ConstrType::Foreign;
    c.conname = Some(str_at(frame, name_slot));
    c.deferrable = deferrable;
    c.initdeferred = initdeferred;
    Ok(Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::AlterConstraint,
        def: Box::new(Node::Constraint(Box::new(c))),
        ..Default::default()
    })))
}

/// `INHERIT qualified_name` / `NO INHERIT qualified_name`
/// （`def = RangeVar`）。
pub fn alter_table_cmd_def_range(
    frame: &mut Frame,
    subtype: ast::AlterTableType,
    range_slot: usize,
) -> Node {
    let rv = *range_at(frame, range_slot);
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype,
        def: Box::new(Node::RangeVar(rv)),
        ..Default::default()
    }))
}

/// `OF any_name`（`def = makeTypeNameFromNameList($2)`，location = @2）。
pub fn alter_table_cmd_add_of(frame: &mut Frame, name_slot: usize, loc: i32) -> Node {
    let names = list_at(frame, name_slot);
    let tn = ast::type_name_from_names(names, loc);
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::AddOf,
        def: Box::new(Node::TypeName(Box::new(tn))),
        ..Default::default()
    }))
}

/// `OWNER TO RoleSpec`（`newowner = RoleSpec`）。
pub fn alter_table_cmd_change_owner(frame: &mut Frame, role_slot: usize) -> Node {
    let role = node_at(frame, role_slot);
    Node::AlterTableCmd(Box::new(ast::AlterTableCmd {
        subtype: ast::AlterTableType::ChangeOwner,
        newowner: Box::new(role),
        ..Default::default()
    }))
}

/// `ALTER {TABLE|INDEX|MATERIALIZED VIEW} ALL IN TABLESPACE name
/// [OWNED BY role_list] SET TABLESPACE name opt_nowait`。
pub fn alter_table_move_all(
    frame: &mut Frame,
    objtype: ast::ObjectType,
    orig_slot: usize,
    roles_slot: Option<usize>,
    new_slot: usize,
    nowait_slot: usize,
) -> Node {
    let orig_tablespacename = str_at(frame, orig_slot);
    let new_tablespacename = str_at(frame, new_slot);
    let roles = roles_slot.map(|s| list_at(frame, s)).unwrap_or_default();
    let nowait = bool_at(frame, nowait_slot);
    Node::AlterTableMoveAllStmt(Box::new(ast::AlterTableMoveAllStmt {
        orig_tablespacename,
        objtype,
        roles,
        new_tablespacename,
        nowait,
    }))
}
