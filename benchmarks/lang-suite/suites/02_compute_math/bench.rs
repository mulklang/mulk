fn count_primes(limit: i64) -> i64 {
    let mut count = 0;
    for n in 2..=limit {
        let mut is_p = 1;
        let mut d = 2;
        while d * d <= n {
            if n % d == 0 {
                is_p = 0;
                break;
            }
            d += 1;
        }
        count += is_p;
    }
    count
}

fn matmul_trace(n: usize) -> f64 {
    let size = n * n;
    let mut a = Vec::with_capacity(size);
    let mut b = Vec::with_capacity(size);
    let mut va = 0.01f64;
    let mut vb = 0.02f64;
    for _ in 0..size {
        a.push(va);
        b.push(vb);
        va += 0.013;
        if va > 0.97 { va -= 0.97; }
        vb += 0.017;
        if vb > 0.89 { vb -= 0.89; }
    }
    let mut diag_sum = 0.0f64;
    for i in 0..n {
        let mut acc = 0.0f64;
        let row_off = i * n;
        for k in 0..n {
            acc += a[row_off + k] * b[k * n + i];
        }
        diag_sum += acc;
    }
    diag_sum
}

fn main() {
    let mut primes = 0i64;
    let mut mat_acc = 0.0f64;
    for round in 0..24i64 {
        primes += count_primes(250000 + round);
        for _ in 0..12 {
            mat_acc += matmul_trace(160);
        }
    }
    let check = primes + if mat_acc > 1000.0 { 1 } else { 0 };
    println!("BENCH sum={check}");
}
