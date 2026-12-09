use std::collections::HashMap;

fn main() {
    let n: i64 = 20000;
    let mut xs: Vec<i64> = Vec::new();
    let mut mp: HashMap<i64, i64> = HashMap::new();
    for i in 0..n {
        let k = (i * 2654435761i64) % 100000007i64;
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
    println!("BENCH sum={acc}");
}
