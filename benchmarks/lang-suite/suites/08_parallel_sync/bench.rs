use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering},
};
use std::thread;
use std::time::Instant;

fn main() {
    let hits = Arc::new(AtomicI64::new(0));
    let t0 = Instant::now();
    let mut hs = Vec::with_capacity(8);
    for tid in 1..=8i64 {
        let h = hits.clone();
        hs.push(thread::spawn(move || {
            let mut s = tid;
            for i in 0..4_000_000i64 {
                s = s.wrapping_add((i * 17) + 31);
                if (i & 3) == 0 {
                    h.fetch_add(1, Ordering::Relaxed);
                }
            }
            s
        }));
    }
    let mut sum_s = 0i64;
    for h in hs {
        sum_s = sum_s.wrapping_add(h.join().unwrap());
    }
    let dt = t0.elapsed().as_nanos() as u64;
    let total = hits.load(Ordering::Relaxed) + (sum_s & 0);
    let ops = (total as f64) * 1e9 / (dt.max(1) as f64);
    println!("BENCH ns={dt} val={ops:.1} unit=ops/s sum={total}");
}
