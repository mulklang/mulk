use std::collections::HashMap;

fn run_round(r: i64) -> i64 {
    let n: i64 = 20000;
    let mut xs: Vec<i64> = Vec::new();
    let mut mp: HashMap<i64, i64> = HashMap::new();
    for i in 0..n {
        let k = (i * 2654435761i64 + r) % 100000007i64;
        xs.push(k);
        mp.insert(k, (i * 3) + 7);
    }
    let mut acc: i64 = 0;
    for q in 0..40000i64 {
        let probe = xs[(q % n) as usize];
        acc += mp.get(&probe).copied().unwrap_or(0);
    }
    for &v in &xs {
        acc += v % 97;
    }
    acc
}

fn main() {
    let mut total: i64 = 0;
    for r in 0..350i64 {
        total += run_round(r);
    }
    println!("BENCH sum={total}");
}
