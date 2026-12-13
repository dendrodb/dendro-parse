//! 解析基准与资源上限（TODO PP8 / ARCH PA5 验收）。
//!
//! 运行：`cargo test -p dendro-parse --release --test parse_bench -- --ignored --nocapture`
//! 用 `--release`；debug 构建的绝对值无意义。输出 ns/stmt 供人工对比；
//! 上限防线（长度/深度）见 `src/limits.rs`——本基准同时验证「接近上限的
//! 合法输入」能在线性时间完成、无病态膨胀。

use dendro_parse::dialect::my::bison_glue::parse as my_parse;
use dendro_parse::dialect::pg::bison_glue::parse as pg_parse;
use dendro_parse::dialect::slt;
use std::time::Instant;

fn bench(name: &str, rounds: u32, f: impl Fn() -> bool) {
    let t0 = Instant::now();
    for _ in 0..rounds {
        assert!(f(), "{name}: 解析/roundtrip 失败");
    }
    let dt = t0.elapsed();
    println!("{name}: {rounds} 轮, {:?} 总计, {:?}/轮", dt, dt / rounds);
}

#[test]
#[ignore = "基准：cargo test --release --test parse_bench -- --ignored --nocapture"]
fn bench_baseline_statements() {
    bench("pg: select-join-agg", 200, || {
        pg_parse(
            "SELECT c.count(*), o.id FROM ord o JOIN cus c ON o.cid = c.id \
             WHERE o.ts > 100 GROUP BY o.id HAVING count(*) > 1 ORDER BY o.id LIMIT 10",
        )
        .is_ok()
    });
    bench("my: select-join-agg", 200, || {
        my_parse(
            "SELECT c.id, count(*) FROM ord o JOIN cus c ON o.cid = c.id \
             WHERE o.ts > 100 GROUP BY o.id HAVING count(*) > 1 ORDER BY o.id LIMIT 10",
        )
        .is_ok()
    });
    bench("slt: select-join-agg", 200, || {
        slt::parse(
            "SELECT c.id, count(*) FROM ord o JOIN cus c ON o.cid = c.id \
             WHERE o.ts > 100 GROUP BY o.id HAVING count(*) > 1 ORDER BY o.id LIMIT 10;",
        )
        .is_ok()
    });
}

#[test]
#[ignore = "基准：接近上限的深嵌套（999 层，< limits::MAX_NEST_DEPTH）"]
fn bench_deep_nesting() {
    let n = 999;
    let sql = format!("SELECT {}1{};", "(".repeat(n), ")".repeat(n));
    bench("slt: nested-999", 20, || slt::parse(&sql).is_ok());
    bench("pg: nested-999", 20, || {
        pg_parse(&format!("SELECT {}1{} ", "(".repeat(n), ")".repeat(n))).is_ok()
    });
}

#[test]
#[ignore = "基准：大 IN 列表（1000 项）"]
fn bench_large_in_list() {
    let items: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
    let list = items.join(", ");
    bench("pg: in-1000", 50, || {
        pg_parse(&format!("SELECT 1 FROM t WHERE a IN ({list})")).is_ok()
    });
    bench("my: in-1000", 50, || {
        my_parse(&format!("SELECT 1 FROM t WHERE a IN ({list})")).is_ok()
    });
    bench("slt: in-1000", 50, || {
        slt::parse(&format!("SELECT 1 FROM t WHERE a IN ({list});")).is_ok()
    });
}

#[test]
#[ignore = "基准：长表达式（500 项加法链）"]
fn bench_long_expression() {
    let terms: Vec<String> = (0..500).map(|i| i.to_string()).collect();
    let expr = terms.join(" + ");
    bench("pg: add-chain-500", 50, || {
        pg_parse(&format!("SELECT {expr} FROM t")).is_ok()
    });
    bench("my: add-chain-500", 50, || {
        my_parse(&format!("SELECT {expr} FROM t")).is_ok()
    });
    bench("slt: add-chain-500", 50, || {
        slt::parse(&format!("SELECT {expr} FROM t;")).is_ok()
    });
}
