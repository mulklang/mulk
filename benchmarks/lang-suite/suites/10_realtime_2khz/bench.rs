use std::thread;
use std::time::{Duration, Instant};

fn main() {
    const N: usize = 400;
    let period = Duration::from_micros(500);
    let t0 = Instant::now();
    let mut next = t0 + period;
    let mut jit_ns = Vec::with_capacity(N);
    for _ in 0..N {
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        }
        let actual = Instant::now();
        let diff = if actual >= next {
            actual.duration_since(next).as_nanos() as i64
        } else {
            next.duration_since(actual).as_nanos() as i64
        };
        jit_ns.push(diff);
        next += period;
    }
    let dt = t0.elapsed().as_nanos() as u64;
    jit_ns.sort_unstable();
    let p99_us = jit_ns[((N - 1) as f64 * 0.99) as usize] as f64 / 1000.0;
    println!("BENCH ns={dt} val={p99_us:.1} unit=p99_us sum={N}");
}
