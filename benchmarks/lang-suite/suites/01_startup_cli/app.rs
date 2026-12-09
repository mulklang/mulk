use std::env;
fn main() {
    let args: Vec<String> = env::args().collect();
    let a1 = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let a2: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let v = a2 + (a1.len() as i64) + (args.len() as i64);
    println!("BENCH sum={v}");
}
