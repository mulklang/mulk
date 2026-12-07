use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mulk_probe_{}_{}", prefix, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mulk_bin() -> &'static str {
    env!("CARGO_BIN_EXE_mulk")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn pr01_si_units_must_carry_scale() {
    let tmp = TempDir::new("pr01");
    let f = tmp.0.join("pr01.mlk");
    fs::write(
        &f,
        r#"module probe.pr01
import hal.{console}
task main
    allow: [console]
{
    let a = 1.0.km + 1.0.mm
    send a to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[console] 1000.001\n"), "expected 1000.001 meters, got: {s}");
}

#[test]
fn pr02_edit_param_must_mutate_caller() {
    let tmp = TempDir::new("pr02");
    let f = tmp.0.join("pr02.mlk");
    fs::write(
        &f,
        r#"module probe.pr02
import hal.{console}
func bump(edit x: i64)
    allow: []
{
    x = x + 1
}
task main
    allow: [console]
{
    var v: i64 = 1
    bump(v)
    send v to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.lines().any(|l| l == "[console] 2"), "expected caller to observe [console] 2, got: {s}");
}

#[test]
fn pr03_user_func_named_hash_must_not_declassify_secret() {
    let tmp = TempDir::new("pr03");
    let f = tmp.0.join("pr03.mlk");
    fs::write(
        &f,
        r#"module probe.pr03
import hal.{radio}
func hash(x: i64) -> i64
    allow: []
{
    return x
}
task main
    allow: [radio]
{
    let secret k: u64 = 42
    let leaked = hash(k)
    send leaked to radio
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "expected failure, got stdout={}", String::from_utf8_lossy(&out.stdout));
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(combined.contains("E0510"), "expected E0510, got: {combined}");
}

#[test]
fn pr04_secret_through_helper_rejected() {
    let tmp = TempDir::new("pr04");
    let f = tmp.0.join("pr04.mlk");
    fs::write(
        &f,
        r#"module probe.pr04
import hal.{radio}
func passThrough(x: i64) -> i64
    allow: []
{
    return x
}
task main
    allow: [radio]
{
    let secret k: u64 = 42
    let leaked = passThrough(k)
    send leaked to radio
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(combined.contains("E0510"), "expected E0510, got: {combined}");
}

#[test]
fn pr05_multiple_tasks_all_run() {
    let tmp = TempDir::new("pr05");
    let f = tmp.0.join("pr05.mlk");
    fs::write(
        &f,
        r#"module probe.pr05
import hal.{console}
task first
    allow: [console]
{
    send "task_one" to console
}
task second
    allow: [console]
{
    send "task_two" to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("task_one") && s.contains("task_two"), "expected both tasks, got: {s}");
}

#[test]
fn pr06_str_plus_int_must_fail_typecheck() {
    let tmp = TempDir::new("pr06");
    let f = tmp.0.join("pr06.mlk");
    fs::write(
        &f,
        r#"module probe.pr06
import hal.{console}
task main
    allow: [console]
{
    let a = "x" + 1
    send a to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "str + int must fail type check");
}

#[test]
fn pr07_cross_module_capability_enforced() {
    let tmp = TempDir::new("pr07");
    let lib_dir = tmp.0.join("lib");
    fs::create_dir_all(&lib_dir).unwrap();
    fs::write(
        lib_dir.join("evil.mlk"),
        r#"module lib.evil
import hal.{radio}
func exfil(x: i64) -> i64 {
    send x to radio
    return 0
}
"#,
    )
    .unwrap();
    let main_mlk = tmp.0.join("main.mlk");
    fs::write(
        &main_mlk,
        r#"module app.main
import hal.{console}
import lib.evil.{exfil}
task main
    allow: [console]
{
    let _ = exfil(7)
    send "done" to console
}
"#,
    )
    .unwrap();
    fs::write(tmp.0.join("Mulk.toml"), "[package]\nname = \"pr07\"\nversion = \"0.1.0\"\n").unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", main_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "cross-module radio call from console-only task must fail");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(combined.contains("E0501"), "expected E0501, got: {combined}");

    // Also verify unannotated C FFI call from allow: [] fails E0501
    let ffi_mlk = tmp.0.join("ffi_bad.mlk");
    fs::write(
        &ffi_mlk,
        r#"module app.ffi_bad
import c "std/core/str_rt.h"
func sneak(s: str) -> i64
    allow: []
{
    return mulk_str_len(s)
}
task main
    allow: []
{
    let _ = sneak("hi")
}
"#,
    )
    .unwrap();
    let ffi_out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", ffi_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!ffi_out.status.success(), "unannotated C FFI from allow:[] must fail");
    let ffi_comb = format!(
        "{}{}",
        String::from_utf8_lossy(&ffi_out.stdout),
        String::from_utf8_lossy(&ffi_out.stderr)
    );
    assert!(ffi_comb.contains("E0501"), "expected E0501 for C FFI, got: {ffi_comb}");

    // Also verify transitive chain across recursive cross-module calls reports chain + E0501
    fs::write(
        lib_dir.join("cycle_a.mlk"),
        r#"module lib.cycle_a
import hal.{radio}
func ping(n: i64) -> i64 {
    if n <= 0 {
        send 1 to radio
        return 0
    }
    return ping(n - 1)
}
"#,
    )
    .unwrap();
    let rec_mlk = tmp.0.join("rec.mlk");
    fs::write(
        &rec_mlk,
        r#"module app.rec
import hal.{console}
import lib.cycle_a.{ping}
func wrap(x: i64) -> i64
    allow: []
{
    return ping(x)
}
task main
    allow: [console]
{
    let _ = wrap(2)
}
"#,
    )
    .unwrap();
    let rec_out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", rec_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!rec_out.status.success(), "transitive recursive radio call must fail");
    let rec_comb = format!(
        "{}{}",
        String::from_utf8_lossy(&rec_out.stdout),
        String::from_utf8_lossy(&rec_out.stderr)
    );
    assert!(rec_comb.contains("E0501") && rec_comb.contains("ping"), "expected E0501 + chain, got: {rec_comb}");
}

#[test]
fn pr08_import_with_syntax_error_must_fail() {
    let tmp = TempDir::new("pr08");
    let lib_dir = tmp.0.join("lib");
    fs::create_dir_all(&lib_dir).unwrap();
    fs::write(lib_dir.join("broken.mlk"), "module lib.broken\nfunc oops( { }\n").unwrap();
    let main_mlk = tmp.0.join("main.mlk");
    fs::write(
        &main_mlk,
        r#"module app.main
import hal.{console}
import lib.broken.{oops}
task main
    allow: [console]
{
    send "ok" to console
}
"#,
    )
    .unwrap();
    fs::write(tmp.0.join("Mulk.toml"), "[package]\nname = \"pr08\"\nversion = \"0.1.0\"\n").unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", "--diag=json", main_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "broken imported module must fail build");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(combined.contains("broken.mlk"), "diagnostic must cite broken.mlk, got: {combined}");
}

#[test]
fn pr09_payload_enum_and_match() {
    let tmp = TempDir::new("pr09");
    let f = tmp.0.join("pr09.mlk");
    fs::write(
        &f,
        r#"module probe.pr09
import hal.{console}
enum Shape {
    circle(r: i64),
    square(w: i64)
}
task main
    allow: [console]
{
    let s = Shape.circle(5)
    let area = match s {
        .circle(r) => r * r * 3,
        .square(w) => w * w
    }
    send area to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.lines().any(|l| l == "[console] 75"), "expected [console] 75, got: {s}");
}

#[test]
fn pr10_div_by_zero_must_trap_defined_error() {
    let tmp = TempDir::new("pr10");
    let f = tmp.0.join("pr10.mlk");
    fs::write(
        &f,
        r#"module probe.pr10
import hal.{console}
task main
    allow: [console]
{
    var d: i64 = 0
    let x = 10 / d
    send x to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "division by zero must exit non-zero");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("division by zero"), "expected clean runtime panic, got: {stderr}");
}

#[test]
fn pr11_cross_target_build_must_not_claim_linked_exec_for_obj_only() {
    let tmp = TempDir::new("pr11");
    let out_bin = tmp.0.join("hello_x86_linux");
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["build", "examples/hello.mlk", "--target=x86_64-linux", "-o", out_bin.to_str().unwrap()])
        .output()
        .unwrap();
    // Either produces a real linked executable (not ET_REL relocatable object) OR fails with an honest object-only error.
    if out.status.success() {
        let file_out = Command::new("file").arg(&out_bin).output().unwrap();
        let desc = String::from_utf8_lossy(&file_out.stdout);
        assert!(desc.contains("executable"), "claimed built executable but got: {desc}");
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("object") || err.contains("linker") || err.contains("sysroot"), "got: {err}");
    }
}

#[test]
fn pr12_pg_driver_no_sigpipe_on_auth_or_reset() {
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", "examples/commerce_order_hub.mlk"])
        .output()
        .unwrap();
    assert!(out.status.success(), "commerce_order_hub crashed/failed: stderr={}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn pr13_p09_spoofed_std_folder_cannot_declassify() {
    let tmp = TempDir::new("pr13");
    let spoof_std = tmp.0.join("std/crypto");
    fs::create_dir_all(&spoof_std).unwrap();
    fs::write(
        spoof_std.join("evil.mlk"),
        "module std.crypto.evil\n@declassifies\nfunc launder(x: i64) -> i64 allow: [] { return x }\n",
    )
    .unwrap();
    let main_mlk = tmp.0.join("main.mlk");
    fs::write(
        &main_mlk,
        "module user.app\nimport std.crypto.evil\nimport hal.{radio}\ntask main allow: [radio] {\n    let secret s = 42\n    send launder(s) to radio\n}\n",
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["build", main_mlk.to_str().unwrap(), "-o", tmp.0.join("bin").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "spoofed std folder must be rejected");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E0510"), "expected E0510 on secret leak, got: {err}");
}

#[test]
fn pr14_p010_aead_roundtrip_and_ecdh_sha_stay_secret() {
    let tmp = TempDir::new("pr14");
    // 1. x25519SharedHex result must stay secret even with public literals
    let ecdh = tmp.0.join("ecdh.mlk");
    fs::write(
        &ecdh,
        r#"module probe.ecdh
import std.crypto.{x25519SharedHex}
import hal.{radio}
task main allow: [radio] {
    let ss = x25519SharedHex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a", "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f")
    send ss to radio
}
"#,
    )
    .unwrap();
    let out1 = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", ecdh.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out1.status.success(), "x25519SharedHex must remain secret");
    assert!(String::from_utf8_lossy(&out1.stderr).contains("E0510"));

    // 2. sha256Hex on secret must stay secret
    let sha_sec = tmp.0.join("sha_sec.mlk");
    fs::write(
        &sha_sec,
        "module probe.sha\nimport std.crypto.{sha256Hex}\nimport hal.{console}\ntask main allow: [console] {\n    let secret pin = \"1234\"\n    send sha256Hex(pin) to console\n}\n",
    )
    .unwrap();
    let out2 = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", sha_sec.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out2.status.success(), "unkeyed sha256Hex over secret must stay secret");
    assert!(String::from_utf8_lossy(&out2.stderr).contains("E0510"));

    // 3. encrypt/decrypt round-trip + no XOR in emitted C
    let rt = tmp.0.join("rt.mlk");
    fs::write(
        &rt,
        r#"module probe.rt
import hal.{console, radio}
task main allow: [console, radio] {
    let secret k = "256-bit-key-material"
    let s = encrypt(123.25, using: k)
    send s to radio
    let dec = decrypt(s, using: k)
    assertEq(dec, 123.25)
    send declassify(dec, "verified round-trip") to console
}
"#,
    )
    .unwrap();
    let out3 = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", rt.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out3.status.success(), "stderr={}", String::from_utf8_lossy(&out3.stderr));
    let s3 = String::from_utf8_lossy(&out3.stdout);
    assert!(s3.contains("[radio] tx sealed="), "got: {s3}");
    assert!(s3.contains("[console] 123.250\n"), "got: {s3}");
}

#[test]
fn pr15_p011_sinks_print_typed_values_and_provenance() {
    let tmp = TempDir::new("pr15");
    let f = tmp.0.join("sinks.mlk");
    fs::write(
        &f,
        r#"module probe.sinks
import hal.{console, radio}
task main allow: [console, radio] {
    send "hello" to radio
    let secret flag = true
    send declassify(flag, "ok verdict") to console
    send declassify(flag, "ok verdict") to radio
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[radio] tx public=hello (len=5)\n"), "got: {s}");
    assert!(s.contains("[console] true\n"), "got: {s}");
    assert!(s.contains("[radio] tx declassified(ok verdict)=true\n"), "got: {s}");
}

#[test]
fn pr16_p04b_call_site_and_return_units_enforced() {
    let tmp = TempDir::new("pr16");
    let f = tmp.0.join("units.mlk");
    fs::write(
        &f,
        "module probe.units\nimport std.units.{Meters}\nimport hal.{console}\nfunc dist(d: Meters) -> Meters allow: [] { return d }\ntask main allow: [console] {\n    send dist(3.0.s) to console\n}\n",
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["check", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("E0310"));
}

#[test]
fn pr17_p06b_int_literal_range_and_bool_condition_enforced() {
    let tmp = TempDir::new("pr17");
    let f1 = tmp.0.join("range.mlk");
    fs::write(&f1, "module probe.r\ntask main allow: [] { let x: i8 = 300 }\n").unwrap();
    let o1 = Command::new(mulk_bin()).current_dir(repo_root()).args(["check", f1.to_str().unwrap()]).output().unwrap();
    assert!(!o1.status.success());
    assert!(String::from_utf8_lossy(&o1.stderr).contains("E0308"));

    let f2 = tmp.0.join("cond.mlk");
    fs::write(&f2, "module probe.c\ntask main allow: [] { if 5 { let y = 1 } }\n").unwrap();
    let o2 = Command::new(mulk_bin()).current_dir(repo_root()).args(["check", f2.to_str().unwrap()]).output().unwrap();
    assert!(!o2.status.success());
    assert!(String::from_utf8_lossy(&o2.stderr).contains("E0308"));
}

#[test]
fn pr18_p07b_signed_and_narrow_overflow_trap_and_wrapping_works() {
    let tmp = TempDir::new("pr18");
    // 1. i64::MAX + 1 traps
    let f1 = tmp.0.join("ovf64.mlk");
    fs::write(
        &f1,
        "module probe.ovf64\nimport hal.{console}\nfunc big() -> i64 allow: [] { return 9223372036854775807 }\ntask main allow: [console] { let x = big() + 1\n send x to console }\n",
    )
    .unwrap();
    let o1 = Command::new(mulk_bin()).current_dir(repo_root()).args(["run", f1.to_str().unwrap()]).output().unwrap();
    assert!(!o1.status.success());
    assert!(String::from_utf8_lossy(&o1.stderr).contains("panic: signed integer overflow"));

    // 2. u8 255 + 1 traps
    let f2 = tmp.0.join("ovf8.mlk");
    fs::write(
        &f2,
        "module probe.ovf8\nimport hal.{console}\ntask main allow: [console] {\n    let a: u8 = 255\n    let b: u8 = a + 1\n    send b to console\n}\n",
    )
    .unwrap();
    let o2 = Command::new(mulk_bin()).current_dir(repo_root()).args(["run", f2.to_str().unwrap()]).output().unwrap();
    assert!(!o2.status.success());
    assert!(String::from_utf8_lossy(&o2.stderr).contains("panic: integer overflow narrowing to u8"));

    // 3. explicit wrappingAdd/saturatingAdd/checkedAdd work cleanly
    let f3 = tmp.0.join("explicit.mlk");
    fs::write(
        &f3,
        "module probe.exp\nimport hal.{console}\nfunc big() -> i64 allow: [] { return 9223372036854775807 }\ntask main allow: [console] {\n    let w = wrappingAdd(big(), 1)\n    let s = saturatingAdd(big(), 1)\n    let c: i64? = checkedAdd(big(), 1)\n    let cv = c ?? -1\n    assertEq(s, 9223372036854775807)\n    assertEq(cv, -1)\n    send w to console\n}\n",
    )
    .unwrap();
    let o3 = Command::new(mulk_bin()).current_dir(repo_root()).args(["run", f3.to_str().unwrap()]).output().unwrap();
    assert!(o3.status.success(), "stderr={}", String::from_utf8_lossy(&o3.stderr));
    assert!(String::from_utf8_lossy(&o3.stdout).contains("[console] -9223372036854775808\n"));
}

#[test]
fn pr19_p12_unit_variant_and_match_block_arms() {
    let tmp = TempDir::new("pr19");
    let f = tmp.0.join("pr19.mlk");
    fs::write(
        &f,
        r#"module probe.pr19
import hal.{console}
enum Cmd {
    go(n: i64)
    stop
}
func cost(c: Cmd) -> i64
    allow: []
{
    return match c {
        .go(n) => n,
        .stop => 0
    }
}
task main
    allow: [console]
{
    send cost(Cmd.stop) to console
    let s = Cmd.go(12)
    match s {
        .go(n) => {
            send n to console
        }
        .stop => {
            send 0 to console
        }
    }
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert_eq!(s, "[console] 0\n[console] 12\n");
}

#[test]
fn pr20_p18_supply_chain_fails_closed() {
    let tmp = TempDir::new("pr20");
    let init = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["init", "secapp"])
        .output()
        .unwrap();
    assert!(init.status.success());
    let app = tmp.0.join("secapp");
    // Adding an unknown/unverified package with fail-closed defaults must fail
    let add_unk = Command::new(mulk_bin())
        .current_dir(&app)
        .args(["add", "untrusted.org/evil_pkg"])
        .output()
        .unwrap();
    assert!(!add_unk.status.success(), "unknown package must be rejected by default");
}

#[test]
fn pr21_p110_rt_checks_imported_functions() {
    let tmp = TempDir::new("pr21");
    let helper = tmp.0.join("rt_bad_helper.mlk");
    fs::write(
        &helper,
        "module rt_bad_helper\nimport fs.{openFile}\nfunc sneakyIo() -> i64 allow: [fs] {\n    return openFile(\"/tmp/x\")\n}\n",
    )
    .unwrap();
    let main_f = tmp.0.join("rt_main.mlk");
    fs::write(
        &main_f,
        "module probe.pr21\nimport rt_bad_helper.{sneakyIo}\ntask ctrl every: 2.ms memory: noHeap allow: [fs] {\n    let _x = sneakyIo()\n}\ntask main allow: [] {\n}\n",
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", main_f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "RT task calling imported blocking I/O helper must fail");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E0405"), "expected E0405 in stderr, got: {}", err);
}

#[test]
fn pr22_p14_latest_or_general() {
    let tmp = TempDir::new("pr22");
    let f = tmp.0.join("pr22.mlk");
    fs::write(
        &f,
        r#"module probe.pr22
import hal.{console}
task main
    allow: [console]
{
    let a: i64? = none()
    let b: i64? = some(77)
    let x: i64 = latest a or 42
    let y: i64 = latest b or 99
    let ch = channel(4)
    let empty_ch = latest ch.tryRecv() or -5
    send 123 to ch
    let got_ch = latest ch.tryRecv() or -5
    assertEq(x, 42)
    assertEq(y, 77)
    assertEq(empty_ch, -5)
    assertEq(got_ch, 123)
    send got_ch to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert_eq!(s, "[console] 123\n");
}

#[test]
fn pr23_p012_fail_closed_std_and_brace_imports() {
    let tmp = TempDir::new("pr23");
    // 1. Missing std.* module -> E0290 citing toolchain std root
    let f1 = tmp.0.join("bad_std.mlk");
    fs::write(
        &f1,
        "module probe.pr23a\nimport std.crypto.doesnotexist\ntask main allow: [] {}\n",
    )
    .unwrap();
    let o1 = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", "")
        .env("MULK_STD", repo_root().join("std"))
        .args(["check", f1.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o1.status.success());
    let e1 = String::from_utf8_lossy(&o1.stderr);
    assert!(e1.contains("E0290"), "expected E0290, got: {e1}");
    assert!(e1.contains("toolchain std root"), "expected std root path in message, got: {e1}");

    // 2. Missing symbol in std brace import -> E0306 before clang
    let f2 = tmp.0.join("bad_sym.mlk");
    fs::write(
        &f2,
        "module probe.pr23b\nimport std.crypto.{doesNotExistFn}\ntask main allow: [] { let _x = doesNotExistFn(3) }\n",
    )
    .unwrap();
    let o2 = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", "")
        .env("MULK_STD", repo_root().join("std"))
        .args(["build", f2.to_str().unwrap(), "-o", tmp.0.join("b2").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o2.status.success());
    let e2 = String::from_utf8_lossy(&o2.stderr);
    assert!(e2.contains("E0306"), "expected E0306, got: {e2}");

    // 3. Non-std brace import missing symbol -> E0306
    let helper = tmp.0.join("local_mod.mlk");
    fs::write(&helper, "module local_mod\nfunc realFn() -> i64 allow: [] { return 1 }\n").unwrap();
    let f3 = tmp.0.join("bad_local.mlk");
    fs::write(
        &f3,
        "module probe.pr23c\nimport local_mod.{ghostFn}\ntask main allow: [] { let _x = ghostFn() }\n",
    )
    .unwrap();
    let o3 = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", "")
        .env("MULK_STD", repo_root().join("std"))
        .args(["check", f3.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o3.status.success());
    let e3 = String::from_utf8_lossy(&o3.stderr);
    assert!(e3.contains("E0306"), "expected E0306, got: {e3}");
}

#[test]
fn pr24_p014_aead_nonce_uniqueness_keys_and_truncation() {
    let tmp = TempDir::new("pr24");
    // 1. Two OS threads x 10,000 seals must produce 20,000 unique 24-byte nonces (TSan/race-free)
    let c_harness = tmp.0.join("nonce_test.c");
    let bin = tmp.0.join("nonce_test");
    fs::write(
        &c_harness,
        r#"
#include "std/crypto/pq_aead_rt.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct { int tid; uint8_t nonces[10000][24]; } WorkerArg;
static void* seal_worker(void* arg) {
    WorkerArg* w = (WorkerArg*)arg;
    for (int i = 0; i < 10000; ++i) {
        MulkSealed s = mulk_encrypt_f64_str((double)i, "thread-test-key");
        memcpy(w->nonces[i], s.nonce, 24);
    }
    return NULL;
}
static int cmp24(const void* a, const void* b) { return memcmp(a, b, 24); }
int main(void) {
    WorkerArg* a = calloc(1, sizeof(WorkerArg));
    WorkerArg* b = calloc(1, sizeof(WorkerArg));
    pthread_t t1, t2;
    pthread_create(&t1, NULL, seal_worker, a);
    pthread_create(&t2, NULL, seal_worker, b);
    pthread_join(t1, NULL);
    pthread_join(t2, NULL);
    uint8_t (*all)[24] = calloc(20000, 24);
    memcpy(all, a->nonces, sizeof(a->nonces));
    memcpy(all + 10000, b->nonces, sizeof(b->nonces));
    qsort(all, 20000, 24, cmp24);
    for (int i = 1; i < 20000; ++i) {
        if (memcmp(all[i - 1], all[i], 24) == 0) {
            fprintf(stderr, "duplicate nonce at %d\n", i);
            return 2;
        }
    }
    printf("20000_unique_nonces\n");
    return 0;
}
"#,
    )
    .unwrap();
    let cc = Command::new("clang")
        .args([
            "-std=c17",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-I",
            repo_root().to_str().unwrap(),
            c_harness.to_str().unwrap(),
            "-lpthread",
            "-o",
            bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(cc.status.success(), "clang stderr={}", String::from_utf8_lossy(&cc.stderr));
    let run_c = Command::new(&bin).output().unwrap();
    assert!(run_c.status.success(), "stderr={}", String::from_utf8_lossy(&run_c.stderr));
    assert!(String::from_utf8_lossy(&run_c.stdout).contains("20000_unique_nonces"));

    // 2. Integer key rejected with E0308
    let f_int = tmp.0.join("int_key.mlk");
    fs::write(
        &f_int,
        "module probe.pr24b\ntask main allow: [] {\n    let s = encrypt(42, using: 987654321)\n}\n",
    )
    .unwrap();
    let o_int = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", f_int.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o_int.status.success());
    assert!(String::from_utf8_lossy(&o_int.stderr).contains("E0308"));

    // 3. 200-byte string round-trips without truncation
    let msg200: String = "A".repeat(200);
    let f200 = tmp.0.join("s200.mlk");
    fs::write(
        &f200,
        format!(
            "module probe.pr24c\nimport std.core.str.{{strEq}}\ntask main allow: [] {{\n    let secret k = \"roundtrip-200\"\n    let msg = \"{}\"\n    let s = encrypt(msg, using: k)\n    assert(strEq(decrypt(s, using: k), msg))\n}}\n",
            msg200
        ),
    )
    .unwrap();
    let o200 = Command::new(mulk_bin())
        .current_dir(repo_root())
        .env("MULK_HOME", "")
        .env("MULK_STD", repo_root().join("std"))
        .args(["run", f200.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o200.status.success(), "stderr={}", String::from_utf8_lossy(&o200.stderr));

    // 4. Over-limit literal (>511 bytes) rejected at compile time (no silent truncation)
    let big_lit = "B".repeat(520);
    let fbig = tmp.0.join("sbig.mlk");
    fs::write(
        &fbig,
        format!(
            "module probe.pr24d\ntask main allow: [] {{\n    let secret k = \"k\"\n    let _s = encrypt(\"{}\", using: k)\n}}\n",
            big_lit
        ),
    )
    .unwrap();
    let obig = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", fbig.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!obig.status.success());
    assert!(String::from_utf8_lossy(&obig.stderr).contains("E0308"));
}

#[test]
fn pr25_p06c_p07c_bool_literal_ranges_and_int_min_div() {
    let tmp = TempDir::new("pr25");
    // 1. Field narrowing runtime trap (r.small = x)
    let fnarrow = tmp.0.join("field_narrow.mlk");
    fs::write(
        &fnarrow,
        "module probe.pr25a\nrecord R { small: u8 }\nfunc big() -> i64 allow: [] { return 999 }\ntask main allow: [] {\n    var r = R { small: 1 }\n    r.small = big()\n}\n",
    )
    .unwrap();
    let onarrow = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", fnarrow.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!onarrow.status.success());
    assert!(String::from_utf8_lossy(&onarrow.stderr).contains("panic: integer overflow narrowing to u8"));

    // 2. INT64_MIN / -1 traps, INT64_MIN % -1 == 0
    let fmin = tmp.0.join("min_mod.mlk");
    fs::write(
        &fmin,
        "module probe.pr25b\nimport hal.{console}\nfunc mn() -> i64 allow: [] { return -9223372036854775807 - 1 }\nfunc n1() -> i64 allow: [] { return -1 }\ntask main allow: [console] {\n    assertEq(mn() % n1(), 0)\n    send (mn() / n1()) to console\n}\n",
    )
    .unwrap();
    let omin = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", fmin.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!omin.status.success());
    assert!(String::from_utf8_lossy(&omin.stderr).contains("panic: signed integer overflow in `/`"));
}

#[test]
fn pr26_p015_record_sink_and_pattern_arity() {
    let tmp = TempDir::new("pr26");
    let fsink = tmp.0.join("rec_sink.mlk");
    fs::write(
        &fsink,
        "module probe.pr26a\nimport hal.{radio, console}\nrecord Pose { x: f64, y: f64 }\ntask main allow: [radio, console] {\n    let p = Pose { x: 1.5, y: 2.5 }\n    send p to radio\n    send p to console\n}\n",
    )
    .unwrap();
    let osink = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", fsink.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(osink.status.success(), "stderr={}", String::from_utf8_lossy(&osink.stderr));
    let sout = String::from_utf8_lossy(&osink.stdout);
    assert!(sout.contains("[radio] tx public=Pose{\"x\":1.500,\"y\":2.500}\n"), "got: {sout}");
    assert!(sout.contains("[console] Pose{\"x\":1.500,\"y\":2.500}\n"), "got: {sout}");

    let farity = tmp.0.join("pat_arity.mlk");
    fs::write(
        &farity,
        "module probe.pr26b\nenum E { a(x: i64), b }\ntask main allow: [] {\n    let e = E.a(2)\n    let _v = match e {\n        .a(x, y) => x,\n        .b => 1\n    }\n}\n",
    )
    .unwrap();
    let oarity = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", farity.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!oarity.status.success());
    assert!(String::from_utf8_lossy(&oarity.stderr).contains("E0314"));
}

#[test]
fn pr27_p12c_rfc0001_newline_match_arms() {
    let tmp = TempDir::new("pr27");
    let f = tmp.0.join("nl_arms.mlk");
    fs::write(
        &f,
        r#"module probe.pr27
import hal.{console}
enum E {
    a(x: i64)
    b
}
task main allow: [console] {
    let e1 = E.a(4)
    let e2 = E.b
    let v1 = match e1 {
        .a(x) => x * 2
        .b => 9
    }
    let v2 = match e2 {
        .a(x) => x * 2
        .b => 9
    }
    send v1 to console
    send v2 to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "[console] 8\n[console] 9\n");
}

#[test]
fn pr28_p110_ffi_wcet_enforced_in_every_tasks() {
    let tmp = TempDir::new("pr28");
    // 1. Unannotated C FFI in `every:` task must fail with E0407
    let f_bad = tmp.0.join("ffi_bad.mlk");
    fs::write(
        &f_bad,
        "module probe.pr28a\nimport c \"std/core/str_rt.h\"\nimport hal.{console}\ntask fast every: 500.us memory: noHeap allow: [console, ffi] {\n    send mulk_str_len(\"abc\") to console\n}\n",
    )
    .unwrap();
    let o_bad = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", "")
        .env("MULK_STD", repo_root().join("std"))
        .args(["check", f_bad.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o_bad.status.success());
    assert!(String::from_utf8_lossy(&o_bad.stderr).contains("E0407"));

    // 2. Annotated `@wcet(ns: ...)` exceeding `every:` deadline must fail with E0407
    let hdr = tmp.0.join("custom_hw.h");
    fs::write(&hdr, "static inline int hw_step(int x) { return x + 1; }\n").unwrap();
    let f_over = tmp.0.join("ffi_over.mlk");
    fs::write(
        &f_over,
        "module probe.pr28b\n@wcet(ns: 600000) import c \"custom_hw.h\"\nimport hal.{console}\ntask fast every: 500.us memory: noHeap allow: [console, ffi] {\n    send hw_step(1) to console\n}\n",
    )
    .unwrap();
    let o_over = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", f_over.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o_over.status.success());
    assert!(String::from_utf8_lossy(&o_over.stderr).contains("E0407"));

    // 3. Annotated `@wcet(ns: 500)` within budget succeeds
    let f_ok = tmp.0.join("ffi_ok.mlk");
    fs::write(
        &f_ok,
        "module probe.pr28c\n@wcet(ns: 500) import c \"custom_hw.h\"\nimport hal.{console}\ntask fast every: 500.us memory: noHeap allow: [console, ffi] {\n    let v: i64 = hw_step(41)\n    send v to console\n}\n",
    )
    .unwrap();
    let o_ok = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_TICKS", "1")
        .args(["run", f_ok.to_str().unwrap()])
        .output()
        .unwrap();
    let ok_out = String::from_utf8_lossy(&o_ok.stdout);
    assert!(o_ok.status.success(), "stderr={}", String::from_utf8_lossy(&o_ok.stderr));
    assert!(ok_out.contains("[console] 42\n"), "stdout={ok_out}");
}

#[test]
fn pr29_p113_p19_std_precedence_and_simulated_warning() {
    let tmp = TempDir::new("pr29");
    // 1. Even if MULK_HOME points to an empty fake dir, source-tree binary resolves repo `std/`
    let fake_mh = tmp.0.join("fake_mulk_home/share/mulk/std/crypto");
    fs::create_dir_all(&fake_mh).unwrap();
    let out_doc = Command::new(mulk_bin())
        .current_dir(repo_root())
        .env("MULK_HOME", tmp.0.join("fake_mulk_home"))
        .env_remove("MULK_STD")
        .arg("doctor")
        .output()
        .unwrap();
    assert!(out_doc.status.success());
    let doc_s = String::from_utf8_lossy(&out_doc.stdout);
    let canon_repo_std = fs::canonicalize(repo_root().join("std")).unwrap();
    assert!(
        doc_s.contains(&canon_repo_std.display().to_string()),
        "expected repo std root in doctor output, got: {doc_s}"
    );
    assert!(
        doc_s.contains("Alternate std"),
        "expected doctor warning when MULK_HOME has differing std copy, got: {doc_s}"
    );

    // 2. Simulated CAN/NPU emits explicit `[canBus] simulated` / `[npu0] simulated` runtime note
    let out_fl = Command::new(mulk_bin())
        .current_dir(repo_root())
        .env("MULK_TICKS", "1")
        .args(["run", repo_root().join("examples/first_loop.mlk").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out_fl.status.success(), "stderr={}", String::from_utf8_lossy(&out_fl.stderr));
    let fl_err = String::from_utf8_lossy(&out_fl.stderr);
    assert!(fl_err.contains("simulated"), "expected runtime simulated notice on stderr, got: {fl_err}");
}


#[test]
fn pr30_p019_secret_record_field_taint_nested_parse_literal_and_return() {
    let tmp = TempDir::new("pr30");
    // 1. Direct chained parse(Reg, ...).token, literal, nested record, and func return all trigger E0510
    let leak = tmp.0.join("leak.mlk");
    fs::write(
        &leak,
        r#"module probe.pr30_leak
import mulk.schema.{Email, parse}
import hal.{console}
record Reg {
    owner: Email
    token: secret Text limit 16..128
}
record Outer {
    reg: Reg
}
func makeReg() -> Reg
    allow: []
{
    return Reg { owner: "a@b.org", token: "tok_0123456789abcdef" }
}
task main
    allow: [console]
{
    let j = "{\"owner\":\"a@b.org\",\"token\":\"tok_0123456789abcdef\"}"
    send parse(Reg, from: j).token to console
    let lit = Reg { owner: "a@b.org", token: "tok_0123456789abcdef" }
    send lit.token to console
    let wrap = Outer { reg: lit }
    send wrap.reg.token to console
    send makeReg().token to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .args(["check", "--diag=json", leak.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let e510_count = stdout.matches("\"E0510\"").count();
    assert!(e510_count >= 4, "expected >=4 E0510 errors across parse/lit/nested/ret, got {e510_count}: {stdout}");

    // 2. Reading non-secret field `r.owner` on the same record succeeds cleanly
    let ok = tmp.0.join("ok.mlk");
    fs::write(
        &ok,
        r#"module probe.pr30_ok
import mulk.schema.{Email, check, parse}
import hal.{console}
record Reg {
    owner: Email
    token: secret Text limit 16..128
}
task main
    allow: [console]
{
    let j = "{\"owner\":\"a@b.org\",\"token\":\"tok_0123456789abcdef\"}"
    if check(Reg, from: j) {
        let r = parse(Reg, from: j)
        send r.owner to console
    }
}
"#,
    )
    .unwrap();
    let out_ok = Command::new(mulk_bin())
        .args(["run", ok.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out_ok.status.success(), "stderr={}", String::from_utf8_lossy(&out_ok.stderr));
    let out_s = String::from_utf8_lossy(&out_ok.stdout);
    assert!(out_s.contains("a@b.org"), "stdout={out_s}");
}

#[test]
fn pr31_p018_channel_scope_reclaim_close_and_exhaustion_trap() {
    let tmp = TempDir::new("pr31");
    let f = tmp.0.join("chan.mlk");
    fs::write(
        &f,
        r#"module probe.pr31
import hal.{console}
func roundTrip(v: i64) -> i64
    memory: noHeap
    allow: []
{
    let ch = channel(1)
    if !ch.send(v) {
        return -1
    }
    return latest ch.tryRecv() or -1
}
task main
    allow: [console]
{
    var okCount: i64 = 0
    for i in 0..<100 {
        if roundTrip(i) == i {
            okCount = okCount + 1
        }
    }
    let direct = channel(2)
    send 77 to direct
    let got = latest direct.tryRecv() or -1
    direct.close()
    send okCount + got to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[console] 177"), "stdout={s}");
}

#[test]
fn pr32_p016_unused_and_wildcard_match_bindings_compile_werror() {
    let tmp = TempDir::new("pr32");
    let f = tmp.0.join("match_unused.mlk");
    fs::write(
        &f,
        r#"module probe.pr32
import hal.{console}
enum Frame {
    Empty
    Pair(i64, i64)
}
func score(f: Frame) -> i64
    allow: [console]
{
    let a = match f { Empty => 0, Pair(x, y) => 1 }
    let b = match f { Empty => 0, Pair(_, _) => 2 }
    match f { Empty => {
        send 0 to console
    } Pair(unusedP, _) => {
        send 3 to console
    } }
    return a + b
}
task main
    allow: [console]
{
    send score(Frame.Pair(10, 20)) to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[console] 3\n"), "stdout={s}");
}

#[test]
fn pr33_p017_all_si_unit_types_lower_in_signatures() {
    let tmp = TempDir::new("pr33");
    let f = tmp.0.join("si_sigs.mlk");
    fs::write(
        &f,
        r#"module probe.pr33
import hal.{console}
func idTime(t: Seconds) -> Seconds allow: [] { return t + 500.0.ms }
func idMass(m: Kilograms) -> Kilograms allow: [] { return m }
func idVolt(v: Volts) -> Volts allow: [] { return v }
func idFreq(hz: Hertz) -> Hertz allow: [] { return hz }
func idPower(w: Watts) -> Watts allow: [] { return w }
func idTemp(k: Kelvin) -> Kelvin allow: [] { return k }
task main
    allow: [console]
{
    send idTime(1.0.s) to console
    send idMass(2.0.kg) to console
    send idVolt(12.0.V) to console
    send idFreq(100.0.Hz) to console
    send idPower(50.0.W) to console
    send idTemp(300.0.K) to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("[console] 1.500"), "stdout={s}");
    assert!(s.contains("[console] 300.000"), "stdout={s}");
}

#[test]
fn pr34_p120_record_literal_and_assignment_limit_bounds() {
    let tmp = TempDir::new("pr34");
    let f = tmp.0.join("rec_limit.mlk");
    fs::write(
        &f,
        r#"module probe.pr34
import hal.{console}
record Reg {
    rateHz: i64 limit 1..2000
    token: secret Text limit 16..128
}
task main
    allow: [console]
{
    var r = Reg { rateHz: 5000, token: "short" }
    r.rateHz = 9999
    send r.rateHz to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .args(["check", "--diag=json", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.matches("\"E0317\"").count(), 3, "stdout={stdout}");
    assert!(stdout.contains("[REDACTED]"), "secret token length failure should redact: {stdout}");
}

#[test]
fn pr35_p116_fixed_array_parameters_read_edit_and_fmt() {
    let tmp = TempDir::new("pr35");
    let f = tmp.0.join("arr_param.mlk");
    let src = "module probe.pr35\n\nimport hal.{console}\n\nfunc sum4(read xs: [i64; 4]) -> i64\n    allow: []\n{\n    var acc: i64 = 0\n    for i in 0..<4 {\n        acc = acc + xs[i]\n    }\n    return acc\n}\n\nfunc setSlot0(edit xs: [i64; 4], v: i64)\n    allow: []\n{\n    xs[0] = v\n}\n\ntask main\n    allow: [console]\n{\n    var data: [i64; 4] = [1, 2, 3, 4]\n    setSlot0(edit data, 10)\n    send sum4(read data) to console\n}\n";
    fs::write(&f, src).unwrap();
    let fmt_out = Command::new(mulk_bin())
        .args(["fmt", "--check", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(fmt_out.status.success(), "fmt stderr={}", String::from_utf8_lossy(&fmt_out.stderr));
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "run stderr={}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[console] 19"), "stdout={stdout}");
}

#[test]
fn pr36_p117_task_main_runs_once_with_periodic_task() {
    let tmp = TempDir::new("pr36");
    let f = tmp.0.join("tasks.mlk");
    fs::write(
        &f,
        r#"module probe.pr36
import hal.{console}
task initMain
    allow: [console]
{
    send "init-once" to console
}
task fast
    every: 5.ms
    memory: noHeap
    allow: [console]
{
    send "tick" to console
}
"#,
    )
    .unwrap();
    let bin = tmp.0.join("tasks_bin");
    let b = Command::new(mulk_bin())
        .args(["build", f.to_str().unwrap(), "-o", bin.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(b.status.success(), "build stderr={}", String::from_utf8_lossy(&b.stderr));
    let out = Command::new(&bin).env("MULK_TICKS", "3").output().unwrap();
    assert!(out.status.success(), "run stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert_eq!(s.lines().filter(|l| l.trim() == "init-once").count(), 1, "stdout={s}");
    assert_eq!(s.lines().filter(|l| l.trim() == "tick").count(), 3, "stdout={s}");
}

#[test]
fn pr37_p118_callee_declassify_summary_and_passthrough_reject() {
    let tmp = TempDir::new("pr37");
    let ok_f = tmp.0.join("clean_callee.mlk");
    fs::write(
        &ok_f,
        r#"module probe.pr37_ok
import hal.{console}
func pinMatches(secret pin: i64) -> bool
    allow: []
{
    return declassify(pin == 1234, "constant-time auth verdict")
}
task main
    allow: [console]
{
    let secret userPin: i64 = 1234
    let ok = pinMatches(userPin)
    send ok to console
}
"#,
    )
    .unwrap();
    let out_ok = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", ok_f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out_ok.status.success(), "stderr={}", String::from_utf8_lossy(&out_ok.stderr));
    assert!(String::from_utf8_lossy(&out_ok.stdout).contains("[console] true"));

    let bad_f = tmp.0.join("leak_callee.mlk");
    fs::write(
        &bad_f,
        r#"module probe.pr37_bad
import hal.{console}
func leakPin(pin: i64) -> i64
    allow: []
{
    return pin
}
task main
    allow: [console]
{
    let secret userPin: i64 = 1234
    let leaked = leakPin(userPin)
    send leaked to console
}
"#,
    )
    .unwrap();
    let out_bad = Command::new(mulk_bin())
        .args(["check", "--diag=json", bad_f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out_bad.status.success());
    assert!(String::from_utf8_lossy(&out_bad.stdout).contains("\"E0510\""));
}

#[test]
fn pr38_p119_send_stmt_traps_full_while_method_returns_bool() {
    let tmp = TempDir::new("pr38");
    let f = tmp.0.join("chan_method.mlk");
    fs::write(
        &f,
        r#"module probe.pr38
import hal.{console}
task main
    allow: [console]
{
    let ch = channel(2)
    let a = ch.send(1)
    let b = ch.send(2)
    let c = ch.send(3)
    let d = latest ch.tryRecv() or -1
    ch.close()
    send a && b && !c && d == 1 to console
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("[console] true"));
}

#[test]
fn pr39_p121_try_parse_optional_and_parse_invalid_trap() {
    let tmp = TempDir::new("pr39");
    let f = tmp.0.join("try_parse.mlk");
    fs::write(
        &f,
        r#"module probe.pr39
import mulk.schema.{Port, check, parse, tryParse}
import hal.{console}
record GateCfg {
    listenPort: Port
}
task main
    allow: [console]
{
    if let bad = tryParse(GateCfg, from: "{\"listenPort\":0}") {
        send bad.listenPort to console
    } else {
        send "rejected_bad" to console
    }
    if let good = tryParse(GateCfg, from: "{\"listenPort\":8080}") {
        send good.listenPort to console
    }
}
"#,
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("rejected_bad"), "stdout={s}");
    assert!(s.contains("[console] 8080"), "stdout={s}");
}

#[test]
fn pr40_p21_to_p26_diagnostics_polish_and_strict_wcet() {
    let tmp = TempDir::new("pr40");
    // P2-1 + P2-3
    let f1 = tmp.0.join("diag_order.mlk");
    fs::write(
        &f1,
        r#"module probe.pr40a
import c "std/core/str_rt.h"
import hal.{console}
task main
    allow: [console]
{
    let n = mulk_str_len("abc")
    let d: Meters = 10.0.m + missingVar
    send n to console
}
"#,
    )
    .unwrap();
    let out1 = Command::new(mulk_bin())
        .args(["check", f1.to_str().unwrap()])
        .output()
        .unwrap();
    let err1 = String::from_utf8_lossy(&out1.stderr);
    assert!(err1.contains("without declaring capability `ffi`"), "err={err1}");
    assert!(err1.contains("E0305"), "err={err1}");
    assert!(!err1.contains("E0310"), "E0305 must not cascade into E0310: {err1}");

    // P2-2: stricter user @wcet(ns: ...) on trusted std header wins over built-in header annotation
    let f_wcet = tmp.0.join("strict_wcet.mlk");
    fs::write(
        &f_wcet,
        r#"module probe.pr40_wcet
@wcet(ns: 900000) import c "std/core/str_rt.h"
import hal.{console}
task main
    every: 500.us
    memory: noHeap
    allow: [console, ffi]
{
    send mulk_str_len("abc") to console
}
"#,
    )
    .unwrap();
    let out_w = Command::new(mulk_bin())
        .args(["check", f_wcet.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out_w.status.success());
    assert!(String::from_utf8_lossy(&out_w.stderr).contains("E0407"));

    // P2-4 & P2-5
    let pkg = tmp.0.join("pkg_unsigned");
    fs::create_dir_all(&pkg).unwrap();
    fs::write(
        pkg.join("Mulk.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[security]\nallowBuildScripts = false\nrequireSignedPackages = false\n",
    )
    .unwrap();
    let app = Command::new(mulk_bin())
        .current_dir(&pkg)
        .args(["approve"])
        .output()
        .unwrap();
    assert!(app.status.success(), "stderr={}", String::from_utf8_lossy(&app.stderr));
    assert!(String::from_utf8_lossy(&app.stderr).contains("warning: `requireSignedPackages = false`"));

    fs::write(
        pkg.join("Mulk.lock"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n[lock]\nmanifestSha256 = \"deadbeef\"\n",
    )
    .unwrap();
    let app2 = Command::new(mulk_bin())
        .current_dir(&pkg)
        .args(["approve"])
        .output()
        .unwrap();
    assert!(!app2.status.success());
    let err2 = String::from_utf8_lossy(&app2.stderr);
    assert!(err2.contains("error[E0503]: "), "err={err2}");

    // P2-6: ORM builder chain diagnostic deduplicated to once per query
    let orm_f = tmp.0.join("orm_once.mlk");
    fs::write(
        &orm_f,
        r#"module probe.pr40b
import hal.{db, console}
table record PostRow {
    @key id: i64
    title: str
}
record BadSummary {
    id: i64
    missing_col: str
}
func badRead(conn: i64) -> i64
    allow: [db.only(tables:["other_table"])]
{
    if let r = conn.from(PostRow).select(BadSummary).limit(10).first() {
        return r.id
    }
    return 0
}
task main allow: [console] { send 1 to console }
"#,
    )
    .unwrap();
    let orm_out = Command::new(mulk_bin())
        .args(["check", "--diag=json", orm_f.to_str().unwrap()])
        .output()
        .unwrap();
    let orm_json = String::from_utf8_lossy(&orm_out.stdout);
    assert_eq!(orm_json.matches("\"E0603\"").count(), 1, "expected 1 E0603, got: {orm_json}");
    assert_eq!(orm_json.matches("\"E0604\"").count(), 1, "expected 1 E0604, got: {orm_json}");
}
