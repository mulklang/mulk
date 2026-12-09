// Compiled HTTP/1.1 Keep-Alive Load Generator (Closed-Loop Max RPS & Open-Loop Fixed-Rate p99)
// Usage:
//   loadgen --url=http://127.0.0.1:8080/json --mode=closed --conns=64 --duration-ms=3000
//   loadgen --url=http://127.0.0.1:8080/json --mode=open --conns=64 --rps=10000 --duration-ms=3000

use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

fn parse_url(url: &str) -> (String, u16, String) {
    let rest = url.strip_prefix("http://").unwrap_or(url);
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rfind(':') {
        Some(idx) => (
            host_port[..idx].to_string(),
            host_port[idx + 1..].parse::<u16>().unwrap_or(80),
        ),
        None => (host_port.to_string(), 80),
    };
    (host, port, path.to_string())
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

fn parse_content_length(hdrs: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(hdrs).ok()?;
    for line in s.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Content-Length") {
                return v.trim().parse::<usize>().ok();
            }
        }
    }
    None
}

fn is_chunked(hdrs: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(hdrs) else {
        return false;
    };
    for line in s.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Transfer-Encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                return true;
            }
        }
    }
    false
}

fn send_and_read_one(
    stream_opt: &mut Option<TcpStream>,
    addr: &str,
    req_bytes: &[u8],
    rx_buf: &mut Vec<u8>,
) -> Result<(u16, bool), ()> {
    if stream_opt.is_none() {
        let s = TcpStream::connect(addr).map_err(|_| ())?;
        s.set_nodelay(true).ok();
        s.set_read_timeout(Some(Duration::from_secs(3))).ok();
        s.set_write_timeout(Some(Duration::from_secs(3))).ok();
        *stream_opt = Some(s);
    }

    let s = stream_opt.as_mut().unwrap();
    if s.write_all(req_bytes).is_err() {
        *stream_opt = None;
        return Err(());
    }

    rx_buf.clear();
    let mut tmp = [0u8; 4096];
    let mut hdr_end: Option<usize> = None;
    let mut content_len: Option<usize> = None;
    let mut chunked = false;
    let mut server_close = false;

    loop {
        match s.read(&mut tmp) {
            Ok(0) => {
                *stream_opt = None;
                break;
            }
            Ok(n) => {
                rx_buf.extend_from_slice(&tmp[..n]);
                if hdr_end.is_none() {
                    if let Some(he) = find_header_end(rx_buf) {
                        hdr_end = Some(he);
                        content_len = parse_content_length(&rx_buf[..he]);
                        chunked = is_chunked(&rx_buf[..he]);
                        let htxt = std::str::from_utf8(&rx_buf[..he]).unwrap_or("");
                        server_close = htxt.to_ascii_lowercase().contains("connection: close");
                    }
                }
                if let Some(he) = hdr_end {
                    if let Some(cl) = content_len {
                        if rx_buf.len() >= he + cl {
                            break;
                        }
                    } else if chunked {
                        if rx_buf[he..].windows(5).any(|w| w == b"0\r\n\r\n") {
                            break;
                        }
                    } else if server_close {
                        continue;
                    } else {
                        break;
                    }
                }
            }
            Err(_) => {
                *stream_opt = None;
                return Err(());
            }
        }
    }

    let he = hdr_end.ok_or(())?;
    let first_line = std::str::from_utf8(&rx_buf[..he])
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("");
    let code = first_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);
    if server_close {
        *stream_opt = None;
    }
    Ok((code, rx_buf.len() > he))
}

fn percentile(sorted: &[u64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((pct / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1_000_000.0
}

fn main() {
    let mut url = String::from("http://127.0.0.1:8080/");
    let mut mode = String::from("closed");
    let mut conns: usize = 32;
    let mut target_rps: u64 = 10000;
    let mut duration_ms: u64 = 2500;
    let mut warmup_ms: u64 = 400;

    for arg in env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--url=") {
            url = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--mode=") {
            mode = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--conns=") {
            conns = v.parse().unwrap_or(32).max(1);
        } else if let Some(v) = arg.strip_prefix("--rps=") {
            target_rps = v.parse().unwrap_or(10000).max(1);
        } else if let Some(v) = arg.strip_prefix("--duration-ms=") {
            duration_ms = v.parse().unwrap_or(2500).max(100);
        } else if let Some(v) = arg.strip_prefix("--warmup-ms=") {
            warmup_ms = v.parse().unwrap_or(400);
        }
    }

    let (host, port, path) = parse_url(&url);
    let addr = format!("{host}:{port}");
    let req_bytes = Arc::new(
        format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: keep-alive\r\n\r\n")
            .into_bytes(),
    );

    let stop = Arc::new(AtomicBool::new(false));
    let record = Arc::new(AtomicBool::new(false));
    let ok_count = Arc::new(AtomicU64::new(0));
    let err_count = Arc::new(AtomicU64::new(0));

    let per_conn_rps = (target_rps as f64) / (conns as f64);
    let step_ns = if mode == "open" && per_conn_rps > 0.0 {
        (1_000_000_000.0 / per_conn_rps) as u64
    } else {
        0
    };

    let mut handles = Vec::with_capacity(conns);
    for _ in 0..conns {
        let addr_c = addr.clone();
        let req_c = req_bytes.clone();
        let stop_c = stop.clone();
        let rec_c = record.clone();
        let ok_c = ok_count.clone();
        let err_c = err_count.clone();
        let is_open = mode == "open";

        handles.push(thread::spawn(move || {
            let mut stream: Option<TcpStream> = None;
            let mut rx_buf = Vec::with_capacity(8192);
            let mut lats = Vec::with_capacity(8192);
            let mut next_tick = Instant::now();

            while !stop_c.load(Ordering::Relaxed) {
                if is_open && step_ns > 0 {
                    let now = Instant::now();
                    if now < next_tick {
                        thread::sleep(next_tick - now);
                    }
                    let sched = next_tick;
                    next_tick += Duration::from_nanos(step_ns);
                    let res = send_and_read_one(&mut stream, &addr_c, &req_c, &mut rx_buf);
                    if rec_c.load(Ordering::Relaxed) {
                        let elapsed_ns = Instant::now().saturating_duration_since(sched).as_nanos() as u64;
                        match res {
                            Ok((code, _)) if (200..300).contains(&code) => {
                                ok_c.fetch_add(1, Ordering::Relaxed);
                                lats.push(elapsed_ns);
                            }
                            _ => {
                                err_c.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                } else {
                    let t0 = Instant::now();
                    let res = send_and_read_one(&mut stream, &addr_c, &req_c, &mut rx_buf);
                    if rec_c.load(Ordering::Relaxed) {
                        let elapsed_ns = t0.elapsed().as_nanos() as u64;
                        match res {
                            Ok((code, _)) if (200..300).contains(&code) => {
                                ok_c.fetch_add(1, Ordering::Relaxed);
                                lats.push(elapsed_ns);
                            }
                            _ => {
                                err_c.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }
            }
            lats
        }));
    }

    if warmup_ms > 0 {
        thread::sleep(Duration::from_millis(warmup_ms));
    }
    let meas_start = Instant::now();
    record.store(true, Ordering::Release);
    thread::sleep(Duration::from_millis(duration_ms));
    stop.store(true, Ordering::Release);
    let actual_secs = meas_start.elapsed().as_secs_f64();

    let mut all_lats = Vec::new();
    for h in handles {
        if let Ok(mut v) = h.join() {
            all_lats.append(&mut v);
        }
    }
    all_lats.sort_unstable();

    let ok = ok_count.load(Ordering::Relaxed);
    let err = err_count.load(Ordering::Relaxed);
    let rps = (ok as f64) / actual_secs.max(1e-6);
    let min_ms = all_lats.first().copied().unwrap_or(0) as f64 / 1_000_000.0;
    let p50_ms = percentile(&all_lats, 50.0);
    let p95_ms = percentile(&all_lats, 95.0);
    let p99_ms = percentile(&all_lats, 99.0);
    let max_ms = all_lats.last().copied().unwrap_or(0) as f64 / 1_000_000.0;

    println!(
        "{{\"mode\":\"{}\",\"conns\":{},\"ok\":{},\"err\":{},\"secs\":{:.3},\"rps\":{:.1},\"min_ms\":{:.3},\"p50_ms\":{:.3},\"p95_ms\":{:.3},\"p99_ms\":{:.3},\"max_ms\":{:.3}}}",
        mode, conns, ok, err, actual_secs, rps, min_ms, p50_ms, p95_ms, p99_ms, max_ms
    );
}
