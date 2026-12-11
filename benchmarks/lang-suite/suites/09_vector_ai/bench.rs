use std::time::Instant;

struct VecPt {
    id: &'static str,
    tag: &'static str,
    v: [f32; 4],
    norm: f32,
}

#[inline(always)]
fn int8_dot4(a0: i64, a1: i64, a2: i64, a3: i64, b0: i64, b1: i64, b2: i64, b3: i64) -> i64 {
    (a0 as i8 as i64) * (b0 as i8 as i64)
        + (a1 as i8 as i64) * (b1 as i8 as i64)
        + (a2 as i8 as i64) * (b2 as i8 as i64)
        + (a3 as i8 as i64) * (b3 as i8 as i64)
}

fn main() {
    let mut pts = Vec::with_capacity(200);
    for i in 0..200usize {
        let (id, v) = if i == 17 {
            ("vec_best", [0.99f32, 0.10, 0.05, 0.0])
        } else {
            (
                "vec_other",
                [
                    0.90 - ((i % 10) as f32) * 0.05,
                    0.10 + ((i % 7) as f32) * 0.08,
                    0.05 + ((i % 5) as f32) * 0.04,
                    0.02,
                ],
            )
        };
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3]).sqrt();
        pts.push(VecPt { id, tag: "ai", v, norm });
    }
    let qv = [0.99f32, 0.10, 0.05, 0.0];
    let qn = (qv[0] * qv[0] + qv[1] * qv[1] + qv[2] * qv[2] + qv[3] * qv[3]).sqrt();

    let t0 = Instant::now();
    let mut hits = 0i64;
    for _ in 0..850_000 {
        let mut best_s = -1e9f32;
        let mut best_id = "";
        for p in &pts {
            if p.tag != "ai" { continue; }
            let dot = p.v[0] * qv[0] + p.v[1] * qv[1] + p.v[2] * qv[2] + p.v[3] * qv[3];
            let cos_s = dot / (p.norm * qn);
            if cos_s > best_s {
                best_s = cos_s;
                best_id = p.id;
            }
        }
        if best_id == "vec_best" {
            hits += 1;
        }
    }
    let mut dot_acc = 0i64;
    for k in 0..4_000_000i64 {
        let a = (k % 7) - 3;
        let b = (k % 5) - 2;
        dot_acc = dot_acc.wrapping_add(int8_dot4(a, 2, b, 1, 3, -1, 4, 2));
    }
    let dt = t0.elapsed().as_nanos() as u64;
    let total = hits + dot_acc;
    let ops = (4_850_000.0f64) * 1e9 / (dt.max(1) as f64);
    println!("BENCH ns={dt} val={ops:.1} unit=ops/s sum={total}");
}
