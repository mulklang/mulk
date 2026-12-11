use std::time::Instant;

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn skip_str(b: &[u8], mut i: usize) -> Option<usize> {
    if b.get(i).copied() != Some(b'"') {
        return None;
    }
    i += 1;
    while i < b.len() {
        if b[i] == b'\\' {
            i += 2;
        } else if b[i] == b'"' {
            return Some(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

fn skip_val(b: &[u8], mut i: usize) -> Option<usize> {
    i = skip_ws(b, i);
    match *b.get(i)? {
        b'"' => skip_str(b, i),
        b'{' => {
            i = skip_ws(b, i + 1);
            if b.get(i).copied() == Some(b'}') {
                return Some(i + 1);
            }
            loop {
                i = skip_str(b, skip_ws(b, i))?;
                i = skip_ws(b, i);
                if b.get(i).copied() != Some(b':') {
                    return None;
                }
                i = skip_val(b, i + 1)?;
                i = skip_ws(b, i);
                match b.get(i).copied() {
                    Some(b',') => i += 1,
                    Some(b'}') => return Some(i + 1),
                    _ => return None,
                }
            }
        }
        b'[' => {
            i = skip_ws(b, i + 1);
            if b.get(i).copied() == Some(b']') {
                return Some(i + 1);
            }
            loop {
                i = skip_val(b, i)?;
                i = skip_ws(b, i);
                match b.get(i).copied() {
                    Some(b',') => i += 1,
                    Some(b']') => return Some(i + 1),
                    _ => return None,
                }
            }
        }
        b't' if b[i..].starts_with(b"true") => Some(i + 4),
        b'f' if b[i..].starts_with(b"false") => Some(i + 5),
        b'n' if b[i..].starts_with(b"null") => Some(i + 4),
        b'-' | b'0'..=b'9' => {
            if b[i] == b'-' {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            Some(i)
        }
        _ => None,
    }
}

fn parse_i64(b: &[u8], mut i: usize) -> (i64, usize) {
    let mut v = 0i64;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        i += 1;
    }
    (v, i)
}

fn parse_payload(b: &[u8]) -> Option<(i64, usize, i64, i64)> {
    let mut i = skip_ws(b, 0);
    if b.get(i).copied() != Some(b'{') {
        return None;
    }
    i = skip_ws(b, i + 1);
    let (mut uid, mut role_len, mut active, mut retries) = (0, 0, 0, 0);
    while i < b.len() && b[i] != b'}' {
        let ke = skip_str(b, i)?;
        let k = &b[i + 1..ke - 1];
        i = skip_ws(b, ke);
        if b.get(i).copied() != Some(b':') {
            return None;
        }
        i = skip_ws(b, i + 1);
        if k == b"user" && b.get(i).copied() == Some(b'{') {
            i = skip_ws(b, i + 1);
            while i < b.len() && b[i] != b'}' {
                let ske = skip_str(b, i)?;
                let sk = &b[i + 1..ske - 1];
                i = skip_ws(b, ske);
                i = skip_ws(b, i + 1);
                if sk == b"id" {
                    let (v, ni) = parse_i64(b, i);
                    uid = v;
                    i = ni;
                } else if sk == b"role" && b.get(i).copied() == Some(b'"') {
                    let ve = skip_str(b, i)?;
                    role_len = ve - 1 - (i + 1);
                    i = ve;
                } else if sk == b"active" {
                    active = if b[i..].starts_with(b"true") { 1 } else { 0 };
                    i = skip_val(b, i)?;
                } else {
                    i = skip_val(b, i)?;
                }
                i = skip_ws(b, i);
                if b.get(i).copied() == Some(b',') {
                    i = skip_ws(b, i + 1);
                }
            }
            if b.get(i).copied() == Some(b'}') {
                i += 1;
            }
        } else if k == b"meta" && b.get(i).copied() == Some(b'{') {
            i = skip_ws(b, i + 1);
            while i < b.len() && b[i] != b'}' {
                let ske = skip_str(b, i)?;
                let sk = &b[i + 1..ske - 1];
                i = skip_ws(b, ske);
                i = skip_ws(b, i + 1);
                if sk == b"retries" {
                    let (v, ni) = parse_i64(b, i);
                    retries = v;
                    i = ni;
                } else {
                    i = skip_val(b, i)?;
                }
                i = skip_ws(b, i);
                if b.get(i).copied() == Some(b',') {
                    i = skip_ws(b, i + 1);
                }
            }
            if b.get(i).copied() == Some(b'}') {
                i += 1;
            }
        } else {
            i = skip_val(b, i)?;
        }
        i = skip_ws(b, i);
        if b.get(i).copied() == Some(b',') {
            i = skip_ws(b, i + 1);
        }
    }
    Some((uid, role_len, active, retries))
}

fn main() {
    let payload = br#"{"user":{"id":42,"role":"admin","active":true,"tier":"enterprise"},"meta":{"region":"us-east-1","retries":3},"tags":["prod","mlk"]}"#;
    let iters = 2500000usize;
    let t0 = Instant::now();
    let mut acc = 0i64;
    for _ in 0..iters {
        if let Some((uid, rlen, active, retries)) = parse_payload(std::hint::black_box(payload)) {
            acc += uid + retries + active + rlen as i64;
        }
    }
    let dt = t0.elapsed().as_nanos() as u64;
    let ops = (iters as f64) * 1e9 / (dt.max(1) as f64);
    println!("BENCH ns={dt} val={ops:.1} unit=ops/s sum={acc}");
}
