use std::fmt::Write;
use std::time::Instant;

fn main() {
    let mut s = String::with_capacity(32);
    let t0 = Instant::now();
    let mut acc: i64 = 0;
    for r in 0i64..1000 {
        s.clear();
        for i in 0i64..10000 {
            let _ = write!(&mut s, "id={},val={}\n", i, i * 7 + r);
        }
        acc += s.len() as i64;
        if s.contains("id=9999,") {
            acc += 1;
        }
    }
    let dt = t0.elapsed().as_nanos() as u64;
    let ops = 10_000_000.0 * 1e9 / (dt.max(1) as f64);
    println!("BENCH ns={dt} val={ops:.1} unit=rows/s sum={acc}");
}
