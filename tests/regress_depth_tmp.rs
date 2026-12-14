use dendro_parse::pg::parse;
use serde_json::Value;
#[test]
fn single() {
    let idx: usize = std::env::var("IDX").ok().and_then(|s| s.parse().ok()).unwrap_or(1201);
    let kb: usize = std::env::var("KB").ok().and_then(|s| s.parse().ok()).unwrap_or(2048);
    let raw = std::fs::read_to_string("tests/corpus/pg_regress_sample.json").unwrap();
    let v: Value = serde_json::from_str(&raw).unwrap();
    let sql = v["statements"][idx]["sql"].as_str().unwrap_or("").to_string();
    let h = std::thread::Builder::new().stack_size(kb * 1024).spawn(move || {
        let r = parse(&sql);
        println!("result: {:?}", r.is_ok());
    }).unwrap();
    h.join().unwrap_or_else(|_| println!("OVERFLOW at {} KiB", kb));
}
