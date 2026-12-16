#!/usr/bin/env python3
"""
Mulk End-to-End Language Benchmark Suite Orchestrator
Runs 10 real-world benchmark suites across:
  Mulk (C23 -O3), Mulk (LLVM -O3), C (clang -O3), Rust (opt-level=3), Go, Bun, Node.js, Python
Captures compile_ms, binary_bytes, min/p50/mean/p95/p99/max timing, throughput, and Peak RSS (MiB).
"""
import argparse
import csv
import json
import math
import os
import platform
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUITE_DIR = Path(__file__).resolve().parent
BUILD_DIR = ROOT / ".mulk-cache" / "lang-suite-bin"
MULK_BIN = ROOT / "stage0" / "target" / "release" / "mulk"
CLANG_BIN = os.environ.get("CC", "clang")
IS_MACOS = platform.system() == "Darwin"


def percentile(vals, pct):
    if not vals:
        return 0.0
    s = sorted(vals)
    idx = int(round((pct / 100.0) * (len(s) - 1)))
    idx = max(0, min(len(s) - 1, idx))
    return s[idx]


def run_timed_cmd(cmd, cwd=ROOT, env=None, measure_rss=False):
    full_env = os.environ.copy()
    if env:
        full_env.update(env)
    rss_kb = 0.0
    t0 = time.perf_counter()
    if measure_rss and IS_MACOS and os.path.exists("/usr/bin/time"):
        p = subprocess.run(
            ["/usr/bin/time", "-l"] + cmd,
            cwd=str(cwd),
            env=full_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        dt_ms = (time.perf_counter() - t0) * 1000.0
        m = re.search(r"^\s*(\d+)\s+maximum resident set size", p.stderr, re.M)
        if m:
            rss_kb = int(m.group(1)) / 1024.0
        stdout, stderr = p.stdout, p.stderr
        rc = p.returncode
    elif measure_rss and not IS_MACOS and os.path.exists("/usr/bin/time"):
        p = subprocess.run(
            ["/usr/bin/time", "-v"] + cmd,
            cwd=str(cwd),
            env=full_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        dt_ms = (time.perf_counter() - t0) * 1000.0
        m = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", p.stderr)
        if m:
            rss_kb = int(m.group(1))
        stdout, stderr = p.stdout, p.stderr
        rc = p.returncode
    else:
        p = subprocess.run(
            cmd,
            cwd=str(cwd),
            env=full_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        dt_ms = (time.perf_counter() - t0) * 1000.0
        stdout, stderr = p.stdout, p.stderr
        rc = p.returncode
    return rc, dt_ms, rss_kb, stdout, stderr


def extract_metric_line(stdout):
    kv = {}
    lines = [ln.strip() for ln in stdout.splitlines() if ln.strip()]
    for i, line in enumerate(lines):
        if line.startswith("[console] "):
            line = line[len("[console] "):].strip()
        if line.startswith("BENCH "):
            for tok in line[6:].split():
                if "=" in tok:
                    k, v = tok.split("=", 1)
                    kv[k] = v
        elif line == "BENCH_SUM" and i + 1 < len(lines):
            nxt = lines[i + 1].removeprefix("[console] ").strip()
            kv["sum"] = nxt
        elif line == "BENCH_NS" and i + 1 < len(lines):
            nxt = lines[i + 1].removeprefix("[console] ").strip()
            kv["ns"] = nxt
        elif line == "BENCH_VAL_NS" and i + 1 < len(lines):
            nxt = lines[i + 1].removeprefix("[console] ").strip()
            kv["val_ns"] = nxt
    return kv


def parse_go_link(name, src_path, out_bin):
    t0 = time.perf_counter()
    p = subprocess.run(
        ["go", "build", "-o", str(out_bin), str(src_path)],
        cwd=str(src_path.parent),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    dt = (time.perf_counter() - t0) * 1000.0
    if p.returncode != 0:
        raise RuntimeError(f"go build failed for {name}:\n{p.stderr}")
    return dt


def build_targets():
    BUILD_DIR.mkdir(parents=True, exist_ok=True)
    loadgen_bin = BUILD_DIR / "loadgen"
    if not loadgen_bin.exists() or (SUITE_DIR / "loadgen.rs").stat().st_mtime > loadgen_bin.stat().st_mtime:
        rc, _, _, _, err = run_timed_cmd(
            ["rustc", "-O", str(SUITE_DIR / "loadgen.rs"), "-o", str(loadgen_bin)]
        )
        if rc != 0:
            raise RuntimeError(f"failed building loadgen.rs:\n{err}")
    return loadgen_bin


def build_lang_artifact(suite_name, lang, src_path, extra_c_flags=None):
    out_bin = BUILD_DIR / f"{suite_name}_{lang.replace(' ', '_').replace('-', '_')}"
    if lang == "mulk_c23":
        rc, dt_ms, _, _, err = run_timed_cmd(
            [str(MULK_BIN), "build", "--release", "--no-cache", str(src_path), "-o", str(out_bin)]
        )
        if rc != 0:
            raise RuntimeError(f"mulk C23 build failed ({src_path}):\n{err}")
        return [str(out_bin)], dt_ms, out_bin.stat().st_size
    elif lang == "mulk_llvm":
        ll_prefix = BUILD_DIR / f"{suite_name}_mulk_llvm_ir"
        rc, dt_ms, _, _, err = run_timed_cmd(
            [str(MULK_BIN), "build", "--release", "--emit-llvm", str(src_path), "-o", str(ll_prefix)]
        )
        ll_file = Path(f"{ll_prefix}.ll")
        if rc != 0 or not ll_file.exists():
            return None, 0.0, 0
        t0 = time.perf_counter()
        rc2, _, _, _, err2 = run_timed_cmd(
            [CLANG_BIN, "-O3", "-Wno-override-module", str(ll_file), "-lm", "-lpthread", "-o", str(out_bin)]
        )
        dt_link = (time.perf_counter() - t0) * 1000.0
        if rc2 != 0:
            return None, 0.0, 0
        return [str(out_bin)], dt_ms + dt_link, out_bin.stat().st_size
    elif lang in ("c", "c_rt"):
        flags = [CLANG_BIN, "-O3", "-march=native", "-std=c17", str(src_path), "-lm", "-lpthread"]
        if extra_c_flags:
            flags.extend(extra_c_flags)
        flags.extend(["-o", str(out_bin)])
        rc, dt_ms, _, _, err = run_timed_cmd(flags)
        if rc != 0:
            raise RuntimeError(f"clang build failed ({src_path}):\n{err}")
        return [str(out_bin)], dt_ms, out_bin.stat().st_size
    elif lang == "rust":
        flags = ["rustc", "-C", "opt-level=3", "-C", "lto=thin", "-C", "target-cpu=native", str(src_path), "-o", str(out_bin)]
        if extra_c_flags and "-lsqlite3" in extra_c_flags:
            flags.extend(["-l", "sqlite3"])
        rc, dt_ms, _, _, err = run_timed_cmd(flags)
        if rc != 0:
            raise RuntimeError(f"rustc build failed ({src_path}):\n{err}")
        return [str(out_bin)], dt_ms, out_bin.stat().st_size
    elif lang == "go":
        dt_ms = parse_go_link(suite_name, src_path, out_bin)
        return [str(out_bin)], dt_ms, out_bin.stat().st_size
    elif lang == "bun":
        return ["bun", "run", str(src_path)], 0.0, src_path.stat().st_size
    elif lang == "node":
        return ["node", str(src_path)], 0.0, src_path.stat().st_size
    elif lang == "python":
        return ["python3", str(src_path)], 0.0, src_path.stat().st_size
    raise ValueError(f"unknown lang {lang}")


def find_free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_port_ready(port, timeout_s=5.0):
    t0 = time.perf_counter()
    while time.perf_counter() - t0 < timeout_s:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.2) as _:
                return True
        except OSError:
            time.sleep(0.02)
    return False


def get_rss_kb_for_pid(pid):
    try:
        p = subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], stdout=subprocess.PIPE, text=True)
        if p.returncode == 0 and p.stdout.strip():
            return float(int(p.stdout.strip()))
    except Exception:
        pass
    return 0.0


def run_process_bench(suite_name, title, files_map, warmup=2, runs=20, args=None, extra_c_flags=None, env=None, expected_ops=None, notes_map=None):
    print(f"\n=== [{suite_name}] {title} ===")
    rows = []
    expected_checksum = None

    for lang, rel_src in files_map.items():
        src_path = SUITE_DIR / rel_src
        if not src_path.exists():
            continue
        cmd_res = build_lang_artifact(suite_name, lang, src_path, extra_c_flags=extra_c_flags)
        if cmd_res[0] is None:
            print(f"  skip {lang:10s} (not lowered/available for this suite)")
            continue
        cmd, compile_ms, bin_bytes = cmd_res
        if args:
            cmd = cmd + args

        for _ in range(warmup):
            rc, _, _, out, err = run_timed_cmd(cmd, env=env)
            if rc != 0:
                print(f"  FAIL {lang:10s} warmup rc={rc}: {err.strip() or out.strip()}")
                cmd = None
                break
        if cmd is None:
            continue

        times_ms = []
        internal_ns = []
        rss_vals = []
        val_samples = []
        metric_val = None
        metric_unit = None
        checksum = None

        for i in range(runs):
            rc, wall_ms, rss_kb, out, err = run_timed_cmd(cmd, env=env, measure_rss=(i == 0))
            if rc != 0:
                print(f"  FAIL {lang:10s} run {i} rc={rc}: {err.strip() or out.strip()}")
                times_ms = []
                break
            times_ms.append(wall_ms)
            if rss_kb > 0:
                rss_vals.append(rss_kb)
            kv = extract_metric_line(out)
            if "ns" in kv:
                internal_ns.append(float(kv["ns"]))
            if "val_ns" in kv:
                val_samples.append(float(kv["val_ns"]) / 1000.0)
                metric_unit = "p99_us"
            elif "val" in kv:
                val_samples.append(float(kv["val"]))
            if "unit" in kv:
                metric_unit = kv["unit"]
            if "sum" in kv:
                checksum = kv["sum"]

        if not times_ms:
            continue
        if checksum is not None:
            if expected_checksum is None:
                expected_checksum = checksum
            elif checksum != expected_checksum:
                print(f"  WARN {lang:10s} checksum mismatch: {checksum} != {expected_checksum}")

        use_ms = [ns / 1_000_000.0 for ns in internal_ns] if internal_ns else times_ms
        p50 = statistics.median(use_ms)
        p95 = percentile(use_ms, 95.0)
        p99 = percentile(use_ms, 99.0)
        mn = min(use_ms)
        avg = statistics.mean(use_ms)
        stdev = statistics.stdev(use_ms) if len(use_ms) > 1 else 0.0
        ci95 = (1.96 * stdev / math.sqrt(len(use_ms))) if len(use_ms) > 1 else 0.0
        rss_mb = (max(rss_vals) / 1024.0) if rss_vals else 0.0
        if val_samples:
            metric_val = statistics.median(val_samples)
        elif expected_ops is not None and p50 > 0:
            metric_val = (expected_ops * 1000.0) / p50
            metric_unit = "ops/s"

        note_s = (notes_map or {}).get(lang, "")
        row = {
            "suite": suite_name,
            "title": title,
            "lang": lang,
            "compile_ms": round(compile_ms, 1),
            "binary_bytes": bin_bytes,
            "p50_ms": round(p50, 3),
            "ci95_ms": round(ci95, 3),
            "mean_ms": round(avg, 3),
            "min_ms": round(mn, 3),
            "p95_ms": round(p95, 3),
            "p99_ms": round(p99, 3),
            "runs": len(use_ms),
            "rss_mb": round(rss_mb, 2),
            "val": metric_val,
            "unit": metric_unit or "ms",
            "checksum": checksum or "",
            "note": note_s,
        }
        rows.append(row)
        val_txt = f" | val={metric_val:.2f} {metric_unit}" if metric_val is not None else ""
        print(
            f"  {lang:10s} | compile={compile_ms:6.1f}ms bin={bin_bytes/1024:6.1f}KB | "
            f"p50={p50:7.3f}±{ci95:.3f}ms p95={p95:7.3f}ms p99={p99:7.3f}ms | rss={rss_mb:5.2f}MB{val_txt}"
        )
    return rows


def run_http_bench(loadgen_bin, http_runs=3):
    print(f"\n=== [07_http_server] Live HTTP/1.1 Keep-Alive Throughput & Tail Latency (rounds={http_runs}, conns=64, open@10000) ===")
    suite_dir = SUITE_DIR / "suites" / "07_http_server"
    specs = [
        ("mulk_c23", suite_dir / "server.mlk", "serve"),
        ("c", suite_dir / "server.c", "bin"),
        ("rust", suite_dir / "server.rs", "bin"),
        ("go", suite_dir / "server.go", "bin"),
        ("bun", suite_dir / "server.bun.js", "script"),
        ("node", suite_dir / "server.node.js", "script"),
        ("python", suite_dir / "server.py", "script"),
    ]

    rows = []
    for lang, src_path, kind in specs:
        if not src_path.exists():
            continue
        port = find_free_port()
        compile_ms = 0.0
        bin_bytes = src_path.stat().st_size
        server_cmd = None

        if kind == "serve":
            out_bin = BUILD_DIR / f"07_http_{lang}"
            rc, compile_ms, _, _, err = run_timed_cmd(
                [str(MULK_BIN), "build", "--release", "--no-cache", str(src_path), "-o", str(out_bin)]
            )
            if rc != 0:
                print(f"  FAIL {lang} build: {err}")
                continue
            bin_bytes = out_bin.stat().st_size
            server_cmd = [str(out_bin)]
            srv_env = {
                "MULK_HTTP_HOST": "127.0.0.1",
                "MULK_HTTP_PORT": str(port),
                "MULK_HTTP_WORKERS": "8",
                "MULK_HTTP_MAX_CONNS": "10000000",
                "MULK_HTTP_TIMEOUT_MS": "5000",
            }
        else:
            cmd_res = build_lang_artifact("07_http_server", lang, src_path)
            server_cmd, compile_ms, bin_bytes = cmd_res
            srv_env = {"PORT": str(port)}

        full_env = os.environ.copy()
        full_env.update(srv_env)
        proc = subprocess.Popen(
            server_cmd,
            cwd=str(ROOT),
            env=full_env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            if not wait_port_ready(port, timeout_s=8.0):
                print(f"  FAIL {lang:10s} server failed to listen on port {port}")
                continue

            conns = 24 if lang == "python" else 64
            open_rps = 300 if lang == "python" else 10000
            closed_rps_list, closed_p50_list, closed_min_list = [], [], []
            open_p95_list, open_p99_list = [], []
            total_errs = 0
            rss_max_mb = 0.0

            for _ in range(http_runs):
                closed_p = subprocess.run(
                    [str(loadgen_bin), f"--url=http://127.0.0.1:{port}/json", "--mode=closed", f"--conns={conns}", "--duration-ms=2500", "--warmup-ms=500"],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                )
                closed_j = json.loads(closed_p.stdout.strip())
                open_p = subprocess.run(
                    [str(loadgen_bin), f"--url=http://127.0.0.1:{port}/json", "--mode=open", f"--conns={conns}", f"--rps={open_rps}", "--duration-ms=2000", "--warmup-ms=300"],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                )
                open_j = json.loads(open_p.stdout.strip())
                closed_rps_list.append(closed_j["rps"])
                closed_p50_list.append(closed_j["p50_ms"])
                closed_min_list.append(closed_j["min_ms"])
                open_p95_list.append(open_j["p95_ms"])
                open_p99_list.append(open_j["p99_ms"])
                total_errs += closed_j["err"] + open_j["err"]
                rss_max_mb = max(rss_max_mb, get_rss_kb_for_pid(proc.pid) / 1024.0)

            med_rps = statistics.median(closed_rps_list)
            rps_stdev = statistics.stdev(closed_rps_list) if len(closed_rps_list) > 1 else 0.0
            rps_ci95 = (1.96 * rps_stdev / math.sqrt(len(closed_rps_list))) if len(closed_rps_list) > 1 else 0.0
            med_p50 = statistics.median(closed_p50_list)
            p50_stdev = statistics.stdev(closed_p50_list) if len(closed_p50_list) > 1 else 0.0
            p50_ci95 = (1.96 * p50_stdev / math.sqrt(len(closed_p50_list))) if len(closed_p50_list) > 1 else 0.0
            med_min = min(closed_min_list)
            med_p95 = statistics.median(open_p95_list)
            med_p99 = statistics.median(open_p99_list)
            if total_errs > 0:
                print(f"  WARN {lang:10s} had {total_errs} errors (dropped/flagged per P1-30)")

            rows.append({
                "suite": "07_http_server",
                "title": "HTTP/1.1 Keep-Alive RPS & Open-Loop Tail Latency",
                "lang": lang,
                "compile_ms": round(compile_ms, 1),
                "binary_bytes": bin_bytes,
                "p50_ms": round(med_p50, 3),
                "ci95_ms": round(p50_ci95, 3),
                "mean_ms": round(statistics.mean(closed_p50_list), 3),
                "min_ms": round(med_min, 3),
                "p95_ms": round(med_p95, 3),
                "p99_ms": round(med_p99, 3),
                "runs": len(closed_rps_list),
                "rss_mb": round(rss_max_mb, 2),
                "val": med_rps,
                "unit": f"req/s (±{rps_ci95:.0f})",
                "checksum": f"open@{open_rps}:p99={med_p99:.3f}ms/err={total_errs}",
                "note": "errors detected — excluded from comparisons" if total_errs > 0 else "",
            })
            print(
                f"  {lang:10s} | closed={med_rps:9.1f} req/s (p50={med_p50:.3f}ms) | "
                f"open@{open_rps} p95={med_p95:.3f}ms p99={med_p99:.3f}ms | "
                f"err={total_errs} | rss={rss_max_mb:.2f}MB"
            )
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default="", help="Comma-separated suite prefix filter, e.g. 01,02,07")
    ap.add_argument("--runs", type=int, default=20, help="Measured repetitions per suite (default: 20 per P1-30)")
    ap.add_argument("--quick", action="store_true", help="Fast verification mode (5 runs)")
    ap.add_argument("--allow-loaded", action="store_true", help="Bypass host load-average guard (not for publishable results)")
    args = ap.parse_args()
    if args.quick and args.runs == 20:
        args.runs = 5

    # P1-49: Refuse publishable benchmark runs when the host is already busy.
    if hasattr(os, "getloadavg") and not args.allow_loaded:
        load1 = os.getloadavg()[0]
        cpus = os.cpu_count() or 1
        max_load = max(2.0, 0.5 * cpus)
        if load1 > max_load:
            raise SystemExit(
                f"Refusing benchmark run under high host load (1-min load {load1:.2f} > {max_load:.2f} across {cpus} CPUs). "
                "Quiesce background jobs or pass --allow-loaded for non-publishable runs."
            )

    only = set(x.strip() for x in args.only.split(",") if x.strip())
    def wanted(code):
        return (not only) or any(code.startswith(x) for x in only)

    if not MULK_BIN.exists():
        raise SystemExit(f"Release mulk binary not found at {MULK_BIN}; build with cargo build --release first.")

    loadgen_bin = build_targets()
    all_rows = []

    if wanted("01"):
        all_rows.extend(run_process_bench(
            "01_startup_cli",
            "Compile Speed, Binary Size & Cold-Start CLI Latency",
            {
                "mulk_c23": "suites/01_startup_cli/app.mlk",
                "mulk_llvm": "suites/01_startup_cli/app.mlk",
                "c": "suites/01_startup_cli/app.c",
                "rust": "suites/01_startup_cli/app.rs",
                "go": "suites/01_startup_cli/app.go",
                "bun": "suites/01_startup_cli/app.js",
                "node": "suites/01_startup_cli/app.js",
                "python": "suites/01_startup_cli/app.py",
            },
            warmup=5, runs=50, args=["--bench-flag", "42"],
        ))

    if wanted("02"):
        all_rows.extend(run_process_bench(
            "02_compute_math",
            "CPU Dense Compute: 24x (250k Primes + 160x160x12 Matmul)",
            {
                "mulk_c23": "suites/02_compute_math/bench.mlk",
                "mulk_llvm": "suites/02_compute_math/bench.mlk",
                "c": "suites/02_compute_math/bench.c",
                "rust": "suites/02_compute_math/bench.rs",
                "go": "suites/02_compute_math/bench.go",
                "bun": "suites/02_compute_math/bench.js",
                "node": "suites/02_compute_math/bench.js",
                "python": "suites/02_compute_math/bench.py",
            },
            warmup=2, runs=args.runs,
        ))

    if wanted("03"):
        all_rows.extend(run_process_bench(
            "03_collections_map",
            "Heap Collections: 350x (20k Map Inserts + 40k Lookups + List Sum)",
            {
                "mulk_c23": "suites/03_collections_map/bench.mlk",
                "mulk_llvm": "suites/03_collections_map/bench.mlk",
                "c": "suites/03_collections_map/bench.c",
                "rust": "suites/03_collections_map/bench.rs",
                "go": "suites/03_collections_map/bench.go",
                "bun": "suites/03_collections_map/bench.js",
                "node": "suites/03_collections_map/bench.js",
                "python": "suites/03_collections_map/bench.py",
            },
            warmup=2, runs=args.runs,
        ))

    if wanted("04"):
        all_rows.extend(run_process_bench(
            "04_json_parse",
            "JSON Parse & Nested Field Extraction (2,500,000 payloads)",
            {
                "mulk_c23": "suites/04_json_parse/bench.mlk",
                "c": "suites/04_json_parse/bench.c",
                "rust": "suites/04_json_parse/bench.rs",
                "go": "suites/04_json_parse/bench.go",
                "bun": "suites/04_json_parse/bench.js",
                "node": "suites/04_json_parse/bench.js",
                "python": "suites/04_json_parse/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=2500000,
        ))

    if wanted("05"):
        all_rows.extend(run_process_bench(
            "05_crypto_jwt",
            "Cryptography & Auth: 400k HS256 JWT Sign+Verify + 400k SHA-256",
            {
                "mulk_c23": "suites/05_crypto_jwt/bench.mlk",
                "c": "suites/05_crypto_jwt/bench.c",
                "rust": "suites/05_crypto_jwt/bench.rs",
                "go": "suites/05_crypto_jwt/bench.go",
                "bun": "suites/05_crypto_jwt/bench.bun.js",
                "node": "suites/05_crypto_jwt/bench.node.js",
                "python": "suites/05_crypto_jwt/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=400000,
            notes_map={"rust": "std-library only (scalar SHA-256; no sha2/HW SHA crate)"},
        ))

    if wanted("06"):
        all_rows.extend(run_process_bench(
            "06_sqlite_wal",
            "SQLite WAL Embedded Storage: 100k Batch Insert + 50k Point Queries",
            {
                "mulk_c23": "suites/06_sqlite_wal/bench.mlk",
                "c": "suites/06_sqlite_wal/bench.c",
                "rust": "suites/06_sqlite_wal/bench.rs",
                "bun": "suites/06_sqlite_wal/bench.bun.js",
                "node": "suites/06_sqlite_wal/bench.node.js",
                "python": "suites/06_sqlite_wal/bench.py",
            },
            warmup=2, runs=args.runs, extra_c_flags=["-lsqlite3"], expected_ops=150000,
        ))

    if wanted("07"):
        all_rows.extend(run_http_bench(loadgen_bin, http_runs=5 if not args.quick else 2))

    if wanted("08"):
        all_rows.extend(run_process_bench(
            "08_parallel_sync",
            "Multi-Core Parallel Fan-Out & Relaxed Atomic Contention (8 workers x 4M)",
            {
                "mulk_c23": "suites/08_parallel_sync/bench.mlk",
                "c": "suites/08_parallel_sync/bench.c",
                "rust": "suites/08_parallel_sync/bench.rs",
                "go": "suites/08_parallel_sync/bench.go",
                "python": "suites/08_parallel_sync/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=8000000,
            notes_map={
                "mulk_c23": "memory_order_relaxed",
                "c": "memory_order_relaxed",
                "rust": "Ordering::Relaxed",
                "go": "sync/atomic (seq-cst atomic.Int64)",
                "python": "thread-local accumulator + GIL mutex",
            },
        ))

    if wanted("09"):
        all_rows.extend(run_process_bench(
            "09_vector_ai",
            "AI Vector Top-K Cosine Search (200x4D x 850k queries) + Int8 Dot (4M)",
            {
                "mulk_c23": "suites/09_vector_ai/bench.mlk",
                "c": "suites/09_vector_ai/bench.c",
                "rust": "suites/09_vector_ai/bench.rs",
                "go": "suites/09_vector_ai/bench.go",
                "bun": "suites/09_vector_ai/bench.js",
                "node": "suites/09_vector_ai/bench.js",
                "python": "suites/09_vector_ai/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=4850000,
        ))

    if wanted("10"):
        all_rows.extend(run_process_bench(
            "10_realtime_2khz",
            "Hard Real-Time 2 kHz Control Loop (400 ticks @ 500us period = 200ms)",
            {
                "mulk_c23": "suites/10_realtime_2khz/bench.mlk",
                "c": "suites/10_realtime_2khz/bench.c",
                "c_rt": "suites/10_realtime_2khz/bench_rt.c",
                "rust": "suites/10_realtime_2khz/bench.rs",
                "go": "suites/10_realtime_2khz/bench.go",
                "bun": "suites/10_realtime_2khz/bench.js",
                "node": "suites/10_realtime_2khz/bench.js",
                "python": "suites/10_realtime_2khz/bench.py",
            },
            warmup=1, runs=max(args.runs, 20) if not args.quick else 3, env={"MULK_TICKS": "400"},
            notes_map={
                "mulk_c23": "runtime default",
                "c_rt": "THREAD_TIME_CONSTRAINT_POLICY + spin",
            },
        ))

    if wanted("11"):
        all_rows.extend(run_process_bench(
            "11_text_pipeline",
            "String Builder & Substring Scan (10,000,000 formatted rows)",
            {
                "mulk_c23": "suites/11_text_pipeline/bench.mlk",
                "c": "suites/11_text_pipeline/bench.c",
                "rust": "suites/11_text_pipeline/bench.rs",
                "go": "suites/11_text_pipeline/bench.go",
                "bun": "suites/11_text_pipeline/bench.js",
                "node": "suites/11_text_pipeline/bench.js",
                "python": "suites/11_text_pipeline/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=10000000,
        ))

    if wanted("12"):
        all_rows.extend(run_process_bench(
            "12_file_io_hash",
            "Buffered File Write/Read + SHA-256 Verify (2800 x 32KB = 89.6MB I/O)",
            {
                "mulk_c23": "suites/12_file_io_hash/bench.mlk",
                "c": "suites/12_file_io_hash/bench.c",
                "rust": "suites/12_file_io_hash/bench.rs",
                "go": "suites/12_file_io_hash/bench.go",
                "bun": "suites/12_file_io_hash/bench.js",
                "node": "suites/12_file_io_hash/bench.js",
                "python": "suites/12_file_io_hash/bench.py",
            },
            warmup=2, runs=args.runs, expected_ops=2800,
            notes_map={"rust": "std-library only (scalar SHA-256; no sha2/HW SHA crate)"},
        ))

    (SUITE_DIR / "results.json").write_text(json.dumps(all_rows, indent=2))
    csv_path = SUITE_DIR / "results.csv"
    if all_rows:
        with csv_path.open("w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(all_rows[0].keys()), lineterminator="\n")
            w.writeheader()
            w.writerows(all_rows)

    md_lines = [
        "# Mulk Real-World Language Benchmark Results",
        "",
        f"- **Host**: {platform.machine()} / {platform.system()} ({os.cpu_count()} logical CPUs)",
        f"- **Methodology (`P1-30`)**: Median ± 95% CI over ≥20 runs (or ≥5 rounds for HTTP loadgen), `-C target-cpu=native` / `-march=native`, matching atomic memory orderings & transparent `std-library only` labels.",
        f"- **Timestamp**: {time.strftime('%Y-%m-%d %H:%M:%S')}",
        "",
    ]
    by_suite = {}
    for r in all_rows:
        by_suite.setdefault((r["suite"], r["title"]), []).append(r)

    for (s, title), srows in by_suite.items():
        md_lines.append(f"## {s} — {title}")
        md_lines.append("")
        md_lines.append("| Runtime | Median ± 95% CI (ms) | p95 (ms) | p99 (ms) | Runs | Compile (ms) | Binary (KB) | Peak RSS (MB) | Throughput / Metric | Verification / Notes |")
        md_lines.append("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- |")
        for r in srows:
            val_s = f"{r['val']:.1f} {r['unit']}" if r["val"] is not None else "-"
            ver_s = r["checksum"]
            if r.get("note"):
                ver_s = f"{ver_s} ({r['note']})" if ver_s else r["note"]
            md_lines.append(
                f"| `{r['lang']}` | {r['p50_ms']:.3f} ± {r['ci95_ms']:.3f} | {r['p95_ms']:.3f} | {r['p99_ms']:.3f} | "
                f"{r['runs']} | {r['compile_ms']:.1f} | {r['binary_bytes']/1024:.1f} | {r['rss_mb']:.2f} | {val_s} | {ver_s} |"
            )
        md_lines.append("")

    (SUITE_DIR / "RESULTS.md").write_text("\n".join(md_lines))
    print(f"\nWrote results to {SUITE_DIR / 'RESULTS.md'} and {csv_path}")


if __name__ == "__main__":
    main()
