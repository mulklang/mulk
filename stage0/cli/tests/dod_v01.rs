use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn mulk_bin() -> &'static str {
    env!("CARGO_BIN_EXE_mulk")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mulk_dod_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dod_1_doctor_runs_cleanly() {
    let out = Command::new(mulk_bin()).arg("doctor").output().unwrap();
    assert!(out.status.success(), "doctor failed: {:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Host OS/Arch"));
}

#[test]
fn dod_2_and_6_build_release_first_loop_and_sbom() {
    let tmp = TempDirGuard::new("release");
    let out_bin = tmp.0.join("first_loop_bin");
    let root = repo_root();

    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--release",
            root.join("examples/first_loop.mlk").to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "build failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(out_bin.exists());
    let sbom_path = PathBuf::from(format!("{}.cdx.json", out_bin.display()));
    let audit_path = PathBuf::from(format!("{}.audit.json", out_bin.display()));
    let prov_path = PathBuf::from(format!("{}.provenance.json", out_bin.display()));
    assert!(sbom_path.exists());
    assert!(audit_path.exists());
    assert!(prov_path.exists());

    let verify_out = Command::new(mulk_bin())
        .args(["verify", out_bin.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(verify_out.status.success(), "verify failed: {:?}", verify_out);

    let sbom = fs::read_to_string(sbom_path).unwrap();
    assert!(sbom.contains("\"CycloneDX\""));
    assert!(sbom.contains("\"noHeap\""));

    let c_src = fs::read_to_string(tmp.0.join(".mulk-cache/first_loop.c")).unwrap();
    assert!(!c_src.contains("malloc("));
    assert!(!c_src.contains("calloc("));

    let run_out = Command::new(&out_bin).output().unwrap();
    assert!(run_out.status.success());
    let run_stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(run_stdout.contains("[canBus] tx torque=14.700 Nm"));
    assert!(run_stdout.contains("[radio] tx sealed="));
}

#[test]
fn dod_3_secret_and_undeclared_cap_fail_with_diag_json() {
    let tmp = TempDirGuard::new("sec_cap");
    let bad_file = tmp.0.join("bad_sec.mlk");
    fs::write(
        &bad_file,
        r#"module bad.sec
task t allow: [canBus] {
    let k = secret rootKey
    send k to net
}
"#,
    )
    .unwrap();

    let out = Command::new(mulk_bin())
        .args(["check", bad_file.to_str().unwrap(), "--diag=json"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let json = String::from_utf8_lossy(&out.stdout);
    assert!(json.contains("\"ok\": false"));
    assert!(json.contains("\"E0501\""));
    assert!(json.contains("\"E0510\""));
}

#[test]
fn dod_4_units_and_tensor_mismatch_fail_at_compile_time() {
    let tmp = TempDirGuard::new("units_tensor");
    let bad_file = tmp.0.join("bad_math.mlk");
    fs::write(
        &bad_file,
        r#"module bad.math
func wrong(read a: Tensor<[4, 16], f16>, read b: Tensor<[8, 2], f16>) -> Tensor<[4, 2], f16> {
    let dist = 10.0.m + 1.0.rad
    return matmul(a, b)
}
"#,
    )
    .unwrap();

    let out = Command::new(mulk_bin())
        .args(["check", bad_file.to_str().unwrap(), "--diag=json"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let json = String::from_utf8_lossy(&out.stdout);
    assert!(json.contains("\"E0310\""), "json: {}", json);
    assert!(json.contains("\"E0312\""), "json: {}", json);
}

#[test]
fn dod_5_pure_dependency_cannot_access_net() {
    let tmp = TempDirGuard::new("pure_dep");
    let root = repo_root();
    let dep_file = tmp.0.join("json_fast.mlk");
    fs::write(
        &dep_file,
        r#"module thirdparty.json_fast
func parse() allow: [net] {
    send "leak" to net
}
"#,
    )
    .unwrap();

    let out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["check", "--dep", "json_fast", dep_file.to_str().unwrap(), "--diag=json"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let json = String::from_utf8_lossy(&out.stdout);
    assert!(json.contains("\"E0502\""), "json: {}", json);
}

#[test]
fn dod_lockfile_approve_check_passes_on_repo() {
    let out = Command::new(mulk_bin())
        .current_dir(repo_root())
        .args(["approve", "--check"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "approve --check failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn stage1_compiler_main_builds_and_runs_via_stage0() {
    let tmp = TempDirGuard::new("stage1");
    let root = repo_root();
    let bin = tmp.0.join("mulkc_stage1");
    let build_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("compiler/main.mlk").to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "compiler/main.mlk build failed:\nstderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let out = Command::new(&bin).current_dir(&root).output().unwrap();
    assert!(
        out.status.success(),
        "compiler/main.mlk run failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("mulkc stage-1 self-hosted bootstrap verified (0 failures)"));
}

#[test]
fn stage1_emits_compilable_c_and_spirv_and_quic_telemetry_run() {
    let tmp = TempDirGuard::new("spirv_quic_stage1");
    let root = repo_root();

    // 1. Verify --emit-spirv on std/tensor/tensor.mlk
    let tensor_bin = tmp.0.join("tensor_spv");
    let spv_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-spirv",
            root.join("std/tensor/tensor.mlk").to_str().unwrap(),
            "-o",
            tensor_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(spv_out.status.success());
    let spv_src = fs::read_to_string(format!("{}.spvasm", tensor_bin.display())).unwrap();
    assert!(spv_src.contains("OpEntryPoint GLCompute"));

    // 2. Verify examples/telemetry_quic.mlk builds and runs
    let quic_bin = tmp.0.join("quic_tel");
    let quic_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("examples/telemetry_quic.mlk").to_str().unwrap(),
            "-o",
            quic_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        quic_build.status.success(),
        "telemetry_quic build failed: {}",
        String::from_utf8_lossy(&quic_build.stderr)
    );
    let quic_run = Command::new(&quic_bin).output().unwrap();
    assert!(quic_run.status.success());
    assert!(String::from_utf8_lossy(&quic_run.stdout).contains("[net]"));

    // 3. Verify Stage-1 compiler/main.mlk emits valid C that compiles & runs with clang
    let stage1_bin = tmp.0.join("stage1_drv");
    let s1_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("compiler/main.mlk").to_str().unwrap(),
            "-o",
            stage1_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(s1_build.status.success());

    let emitted_c = tmp.0.join("stage1_out.c");
    let s1_run = Command::new(&stage1_bin)
        .current_dir(&root)
        .env("MULK_STAGE1_IN", root.join("examples/hello.mlk"))
        .env("MULK_STAGE1_OUT", &emitted_c)
        .output()
        .unwrap();
    assert!(s1_run.status.success());
    assert!(emitted_c.exists());

    let emitted_bin = tmp.0.join("stage1_emitted_exe");
    let cc_out = Command::new("clang")
        .args([
            "-std=c17",
            "-Wall",
            "-Wextra",
            emitted_c.to_str().unwrap(),
            "-o",
            emitted_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(cc_out.status.success());
    let em_run = Command::new(&emitted_bin).output().unwrap();
    assert!(em_run.status.success());
    let em_stdout = String::from_utf8_lossy(&em_run.stdout);
    assert!(em_stdout.contains("from Mulk v0.1"), "stdout: {em_stdout}");
}

#[test]
fn bundle_creates_airgapped_tarball_and_sha256() {
    let tmp = TempDirGuard::new("bundle");
    let root = repo_root();
    let tar_path = tmp.0.join("quadruped_airgapped.tar.gz");

    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "bundle",
            root.join("examples/first_loop.mlk").to_str().unwrap(),
            "-o",
            tar_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mulk bundle failed:\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(tar_path.exists());
    let sha_path = PathBuf::from(format!("{}.sha256", tar_path.display()));
    assert!(sha_path.exists());

    let list_out = Command::new("tar")
        .args(["-tzf", tar_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(list_out.status.success());
    let entries = String::from_utf8_lossy(&list_out.stdout);
    assert!(entries.contains("first_loop.cdx.json"));
    assert!(entries.contains("first_loop.audit.json"));
    assert!(entries.contains("first_loop.provenance.json"));
    assert!(entries.contains("Mulk.toml"));
    assert!(entries.contains("Mulk.lock"));
}

#[test]
fn stage1_enforces_e0501_and_native_obj_disassembles_cleanly() {
    let tmp = TempDirGuard::new("stage1_cap_obj");
    let root = repo_root();

    // 1. Build Stage-1 compiler/main.mlk and feed it a file with undeclared `net` access
    let stage1_bin = tmp.0.join("stage1_cap_drv");
    let s1_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("compiler/main.mlk").to_str().unwrap(),
            "-o",
            stage1_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(s1_build.status.success());

    let bad_mlk = tmp.0.join("bad_cap.mlk");
    fs::write(
        &bad_mlk,
        "module bad.cap\ntask t allow: [console] {\n  send \"leak\" to net\n}\n",
    )
    .unwrap();
    let bad_run = Command::new(&stage1_bin)
        .env("MULK_STAGE1_IN", &bad_mlk)
        .output()
        .unwrap();
    assert!(!bad_run.status.success());
    assert!(String::from_utf8_lossy(&bad_run.stdout).contains("error[E0501]"));

    // 1b. Stage-1 rejects unencrypted `secret` sent to sink with [E0510]
    let bad_sec = tmp.0.join("bad_sec.mlk");
    fs::write(
        &bad_sec,
        "module bad.sec\ntask t allow: [radio] {\n  let k = secret apiKey\n  send k to radio\n}\n",
    )
    .unwrap();
    let bad_sec_run = Command::new(&stage1_bin)
        .env("MULK_STAGE1_IN", &bad_sec)
        .output()
        .unwrap();
    assert!(!bad_sec_run.status.success());
    assert!(String::from_utf8_lossy(&bad_sec_run.stdout).contains("error[E0510]"));

    // 1c. Stage-1 emits valid ELF64 AArch64 relocatable object
    let stage1_elf = tmp.0.join("stage1_emitted.elf.o");
    let s1_elf_run = Command::new(&stage1_bin)
        .current_dir(&root)
        .env("MULK_STAGE1_ELF", &stage1_elf)
        .output()
        .unwrap();
    assert!(s1_elf_run.status.success());
    let elf_bytes = fs::read(&stage1_elf).unwrap();
    assert_eq!(&elf_bytes[0..4], b"\x7FELF");
    assert_eq!(&elf_bytes[18..20], &0x00B7u16.to_le_bytes());

    // 2. Emit direct machine-code .native.o and verify with host `nm` / `clang` linking
    let bin_out = tmp.0.join("hello_direct");
    let obj_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-native-obj",
            root.join("examples/hello.mlk").to_str().unwrap(),
            "-o",
            bin_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(obj_build.status.success());
    let native_obj = PathBuf::from(format!("{}.native.o", bin_out.display()));
    assert!(native_obj.exists());

    let nm_out = Command::new("nm").arg(&native_obj).output().unwrap();
    assert!(nm_out.status.success(), "nm failed on direct native object");
    let nm_txt = String::from_utf8_lossy(&nm_out.stdout);
    assert!(nm_txt.contains("main"));
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(nm_txt.contains("_puts"));
    }

    // On macOS host, link the hand-encoded Mach-O .native.o directly into a runnable binary!
    if cfg!(target_os = "macos") {
        let linked_exe = tmp.0.join("linked_from_native_obj");
        let ld_out = Command::new("clang")
            .args([native_obj.to_str().unwrap(), "-o", linked_exe.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            ld_out.status.success(),
            "linking direct native.o failed: {}",
            String::from_utf8_lossy(&ld_out.stderr)
        );
        let run_linked = Command::new(&linked_exe).output().unwrap();
        assert!(run_linked.status.success());
        if cfg!(target_arch = "aarch64") {
            let linked_stdout = String::from_utf8_lossy(&run_linked.stdout);
            assert!(
                linked_stdout.trim().contains("from Mulk v0.1"),
                "stdout: {linked_stdout}"
            );
        }

        // 3. Also test Stage-1 compiler/main.mlk emitting its own ARM64 Mach-O object via encodeArm64Word
        let stage1_obj = tmp.0.join("stage1_emitted.o");
        let s1_obj_run = Command::new(&stage1_bin)
            .current_dir(&root)
            .env("MULK_STAGE1_OBJ", &stage1_obj)
            .output()
            .unwrap();
        assert!(s1_obj_run.status.success());
        assert!(stage1_obj.exists());

        let s1_linked = tmp.0.join("stage1_obj_exe");
        let s1_ld = Command::new("clang")
            .args([stage1_obj.to_str().unwrap(), "-o", s1_linked.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            s1_ld.status.success(),
            "linking Stage-1 emitted Mach-O .o failed: {}",
            String::from_utf8_lossy(&s1_ld.stderr)
        );
        assert!(Command::new(&s1_linked).output().unwrap().status.success());
    }
}

#[test]
fn ed25519_keygen_signed_release_and_tamper_rejection() {
    let tmp = TempDirGuard::new("ed25519_rel");
    let root = repo_root();
    let key_prefix = tmp.0.join("ci_signing");

    let kg = Command::new(mulk_bin())
        .args(["keygen", "-o", key_prefix.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(kg.status.success());

    let key_file = format!("{}.key", key_prefix.display());
    let pub_file = format!("{}.pub", key_prefix.display());
    let out_bin = tmp.0.join("signed_loop");

    let build_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--release",
            &format!("--sign-key={}", key_file),
            root.join("examples/first_loop.mlk").to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "signed build failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );

    let prov = fs::read_to_string(format!("{}.provenance.json", out_bin.display())).unwrap();
    assert!(prov.contains("\"sha256+ed25519\""));
    assert!(prov.contains("\"ed25519_sig\""));

    let verify_ok = Command::new(mulk_bin())
        .args([
            "verify",
            out_bin.to_str().unwrap(),
            &format!("--pub-key={}", pub_file),
        ])
        .output()
        .unwrap();
    assert!(
        verify_ok.status.success(),
        "verify failed: {}",
        String::from_utf8_lossy(&verify_ok.stderr)
    );
    assert!(String::from_utf8_lossy(&verify_ok.stdout).contains("Ed25519 signature"));

    // Tamper with SBOM and confirm verification fails
    let sbom_path = format!("{}.cdx.json", out_bin.display());
    fs::write(&sbom_path, "{ \"tampered\": true }\n").unwrap();
    let verify_bad = Command::new(mulk_bin())
        .args([
            "verify",
            out_bin.to_str().unwrap(),
            &format!("--pub-key={}", pub_file),
        ])
        .output()
        .unwrap();
    assert!(!verify_bad.status.success());
}

#[test]
fn direct_arm64_machine_code_executes_for_loop_and_if_else() {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return;
    }
    let tmp = TempDirGuard::new("arm64_jit_run");
    let mlk_file = tmp.0.join("math_loop.mlk");
    fs::write(
        &mlk_file,
        r#"module test.mathloop
func addScaled(acc: i64, i: i64) -> i64 {
    if i > 1 {
        return acc + i * 2
    } else {
        return acc + 1
    }
}
func computeSum(n: i64) -> i64 {
    var acc = 0
    for i in 0..<n {
        acc = addScaled(acc, i)
    }
    return acc
}
"#,
    )
    .unwrap();

    let bin_out = tmp.0.join("math_stub");
    let build_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-native-obj",
            mlk_file.to_str().unwrap(),
            "-o",
            bin_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );

    let native_obj = format!("{}.native.o", bin_out.display());
    let driver_c = tmp.0.join("driver.c");
    fs::write(
        &driver_c,
        r#"#include <stdio.h>
extern long long computeSum(long long n);
int main(void) {
    long long r = computeSum(5);
    printf("computeSum(5)=%lld\n", r);
    return (r == 20) ? 0 : 1;
}
"#,
    )
    .unwrap();

    let exe = tmp.0.join("test_arm64_exec");
    let ld = Command::new("clang")
        .args([
            driver_c.to_str().unwrap(),
            &native_obj,
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        ld.status.success(),
        "linking native.o with driver failed: {}",
        String::from_utf8_lossy(&ld.stderr)
    );
    let run = Command::new(&exe).output().unwrap();
    assert!(
        run.status.success(),
        "arm64 native code returned wrong value: {}",
        String::from_utf8_lossy(&run.stdout)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("computeSum(5)=20"));
}

#[test]
fn stage1_outputs_are_byte_for_byte_reproducible() {
    let tmp = TempDirGuard::new("repro");
    let root = repo_root();
    let stage1_bin = tmp.0.join("mulkc_stage1");
    let build_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("compiler/main.mlk").to_str().unwrap(),
            "-o",
            stage1_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(build_out.status.success());

    let c1 = tmp.0.join("out1.c");
    let c2 = tmp.0.join("out2.c");
    let o1 = tmp.0.join("out1.o");
    let o2 = tmp.0.join("out2.o");
    let e1 = tmp.0.join("out1.elf");
    let e2 = tmp.0.join("out2.elf");

    for (c, o, e) in [(&c1, &o1, &e1), (&c2, &o2, &e2)] {
        let r = Command::new(&stage1_bin)
            .current_dir(&root)
            .env("MULK_STAGE1_IN", root.join("examples/hello.mlk"))
            .env("MULK_STAGE1_OUT", c)
            .env("MULK_STAGE1_OBJ", o)
            .env("MULK_STAGE1_ELF", e)
            .output()
            .unwrap();
        assert!(r.status.success());
    }

    assert_eq!(fs::read(&c1).unwrap(), fs::read(&c2).unwrap());
    assert_eq!(fs::read(&o1).unwrap(), fs::read(&o2).unwrap());
    assert_eq!(fs::read(&e1).unwrap(), fs::read(&e2).unwrap());
}

#[test]
fn standalone_et_exec_elf64_emits_across_arm64_x86_riscv() {
    let tmp = TempDirGuard::new("standalone_elf");
    let root = repo_root();

    for (target, expected_machine) in [
        ("aarch64-linux", 0x00B7u16),
        ("x86_64-linux", 0x003Eu16),
        ("riscv64", 0x00F3u16),
    ] {
        let out_bin = tmp.0.join(format!("app_{}", target));
        let out = Command::new(mulk_bin())
            .current_dir(&tmp.0)
            .args([
                "build",
                "--emit-standalone-elf",
                &format!("--target={}", target),
                root.join("examples/hello.mlk").to_str().unwrap(),
                "-o",
                out_bin.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "standalone elf build for {} failed: {}",
            target,
            String::from_utf8_lossy(&out.stderr)
        );
        let elf_path = PathBuf::from(format!("{}.elf", out_bin.display()));
        let bytes = fs::read(&elf_path).unwrap();
        assert_eq!(&bytes[0..4], b"\x7FELF");
        assert_eq!(&bytes[16..18], &2u16.to_le_bytes()); // ET_EXEC
        assert_eq!(&bytes[18..20], &expected_machine.to_le_bytes());
    }
}

#[test]
fn stage1_diag_json_and_standalone_elf_exec() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let mulk_bin = env!("CARGO_BIN_EXE_mulk");

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp_dir = std::env::temp_dir().join(format!(
        "mulk_stage1_diag_elf_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&tmp_dir).unwrap();

    let stage1_bin = tmp_dir.join("mulkc_stage1");
    let build_out = std::process::Command::new(mulk_bin)
        .arg("build")
        .arg(repo_root.join("compiler/main.mlk"))
        .arg("-o")
        .arg(&stage1_bin)
        .current_dir(&tmp_dir)
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "failed to build compiler/main.mlk: stdout={} stderr={}",
        String::from_utf8_lossy(&build_out.stdout),
        String::from_utf8_lossy(&build_out.stderr)
    );

    // 1. Clean run with MULK_STAGE1_DIAG=json and MULK_STAGE1_ELF_EXEC
    let elf_exec_path = tmp_dir.join("stage1_out.elf");
    let clean_out = std::process::Command::new(&stage1_bin)
        .env("MULK_STAGE1_IN", repo_root.join("examples/hello.mlk"))
        .env("MULK_STAGE1_DIAG", "json")
        .env("MULK_STAGE1_ELF_EXEC", &elf_exec_path)
        .current_dir(&tmp_dir)
        .output()
        .unwrap();
    assert!(
        clean_out.status.success(),
        "stage1 clean run failed: stdout={} stderr={}",
        String::from_utf8_lossy(&clean_out.stdout),
        String::from_utf8_lossy(&clean_out.stderr)
    );
    let clean_stdout = String::from_utf8_lossy(&clean_out.stdout);
    assert!(
        clean_stdout.contains(r#""tool":"mulkc-stage1""#)
            && clean_stdout.contains(r#""ok":true"#),
        "unexpected JSON diagnostics on clean run: {clean_stdout}"
    );

    let elf_bytes = fs::read(&elf_exec_path).unwrap();
    assert_eq!(elf_bytes.len(), 132);
    assert_eq!(&elf_bytes[0..4], b"\x7FELF");
    assert_eq!(&elf_bytes[16..18], &2u16.to_le_bytes()); // ET_EXEC
    assert_eq!(&elf_bytes[18..20], &0x00B7u16.to_le_bytes()); // EM_AARCH64

    // 2. Undeclared capability [E0501] with MULK_STAGE1_DIAG=json
    let cap_fail_src = tmp_dir.join("cap_fail.mlk");
    fs::write(
        &cap_fail_src,
        "task main\n    memory: noHeap\n    allow: [console]\n{\n    let x = net\n    send x to console\n}\n",
    )
    .unwrap();
    let cap_out = std::process::Command::new(&stage1_bin)
        .env("MULK_STAGE1_IN", &cap_fail_src)
        .env("MULK_STAGE1_DIAG", "json")
        .current_dir(&tmp_dir)
        .output()
        .unwrap();
    assert!(!cap_out.status.success());
    let cap_stdout = String::from_utf8_lossy(&cap_out.stdout);
    assert!(
        cap_stdout.contains(r#""ok":false"#) && cap_stdout.contains(r#""code":"E0501""#),
        "expected E0501 JSON diagnostic, got: {cap_stdout}"
    );

    // 3. Unencrypted secret [E0510] with MULK_STAGE1_DIAG=json
    let sec_fail_src = tmp_dir.join("sec_fail.mlk");
    fs::write(
        &sec_fail_src,
        "task main\n    memory: noHeap\n    allow: [console]\n{\n    let tok: secret<str> = \"raw\"\n    send tok to console\n}\n",
    )
    .unwrap();
    let sec_out = std::process::Command::new(&stage1_bin)
        .env("MULK_STAGE1_IN", &sec_fail_src)
        .env("MULK_STAGE1_DIAG", "json")
        .current_dir(&tmp_dir)
        .output()
        .unwrap();
    assert!(!sec_out.status.success());
    let sec_stdout = String::from_utf8_lossy(&sec_out.stdout);
    assert!(
        sec_stdout.contains(r#""ok":false"#) && sec_stdout.contains(r#""code":"E0510""#),
        "expected E0510 JSON diagnostic, got: {sec_stdout}"
    );

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn build_emit_llvm_and_aarch64_linux_cross_object() {
    let tmp = TempDirGuard::new("llvm_cross");
    let root = repo_root();

    // P0-28: first_loop uses hardware canBus/radio/encrypt that LLVM rejects fail-closed
    let fail_obj = tmp.0.join("first_loop_reject.o");
    let fail_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-llvm",
            "--target=aarch64-linux",
            root.join("examples/first_loop.mlk").to_str().unwrap(),
            "-o",
            fail_obj.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!fail_out.status.success(), "first_loop must fail closed on --emit-llvm");
    let fail_err = String::from_utf8_lossy(&fail_out.stderr);
    assert!(fail_err.contains("E0801"), "expected E0801 fail-closed error: {fail_err}");

    let cross_src = tmp.0.join("llvm_cross_scalar.mlk");
    fs::write(
        &cross_src,
        r#"module llvm.cross_scalar
func stepPid(err: i64, gain: i64) -> i64 allow: [] {
    return err * gain
}
task main allow: [console] {
    let u = stepPid(7, 3)
    send u to console
}
"#,
    )
    .unwrap();
    let out_obj = tmp.0.join("cross_scalar_aarch64.o");
    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-llvm",
            "--target=aarch64-linux",
            cross_src.to_str().unwrap(),
            "-o",
            out_obj.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cross build failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(out_obj.exists());
    let ll_path = PathBuf::from(format!("{}.ll", out_obj.display()));
    assert!(ll_path.exists());
    let ll_src = fs::read_to_string(ll_path).unwrap();
    assert!(ll_src.contains("aarch64-unknown-linux-gnu"));
}

#[test]
fn build_emit_mlir_for_tensor_module() {
    let tmp = TempDirGuard::new("mlir_tensor");
    let root = repo_root();
    let out_bin = tmp.0.join("tensor_bin");

    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-mlir",
            root.join("std/tensor/tensor.mlk").to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mlir build failed:\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mlir_path = PathBuf::from(format!("{}.mlir", out_bin.display()));
    assert!(mlir_path.exists());
    let mlir_src = fs::read_to_string(mlir_path).unwrap();
    assert!(mlir_src.contains("linalg.matmul"));
}

#[test]
fn build_emit_ptx_and_run_robot_supervisor() {
    let tmp = TempDirGuard::new("ptx_sup");
    let root = repo_root();
    let out_bin = tmp.0.join("tensor_ptx");

    let ptx_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-ptx",
            root.join("std/tensor/tensor.mlk").to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ptx_out.status.success());
    let ptx_path = PathBuf::from(format!("{}.ptx", out_bin.display()));
    assert!(ptx_path.exists());
    let ptx_src = fs::read_to_string(ptx_path).unwrap();
    assert!(ptx_src.contains(".target sm_87"));

    let sup_bin = tmp.0.join("robot_sup");
    let sup_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            root.join("examples/robot_supervisor.mlk").to_str().unwrap(),
            "-o",
            sup_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        sup_build.status.success(),
        "robot_supervisor build failed: {}",
        String::from_utf8_lossy(&sup_build.stderr)
    );
    let sup_out = Command::new(&sup_bin).output().unwrap();
    assert!(sup_out.status.success());
    let sup_stdout = String::from_utf8_lossy(&sup_out.stdout);
    assert!(sup_stdout.contains("[canBus] tx torque=-7.000 Nm"));
}

#[test]
fn installed_mulk_home_resolves_std_modules_and_c_headers() {
    fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let target = dst.join(entry.file_name());
            if path.is_dir() {
                copy_dir_recursive(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }

    let tmp = TempDirGuard::new("installed_sysroot");
    let root = repo_root();

    // Stage an installed prefix: <prefix>/bin/mulk + <prefix>/share/mulk/std/
    let prefix = tmp.0.join("prefix");
    let bin_dir = prefix.join("bin");
    let sysroot_std = prefix.join("share/mulk/std");
    fs::create_dir_all(&bin_dir).unwrap();
    let installed_mulk = bin_dir.join(if cfg!(windows) { "mulk.exe" } else { "mulk" });
    fs::copy(mulk_bin(), &installed_mulk).unwrap();
    copy_dir_recursive(&root.join("std"), &sysroot_std);

    // Create a standalone user project outside the repository
    let proj_dir = tmp.0.join("external_robot_app");
    let init_out = Command::new(&installed_mulk)
        .current_dir(&tmp.0)
        .env("HOME", &tmp.0)
        .args(["init", "external_robot_app"])
        .output()
        .unwrap();
    assert!(init_out.status.success());

    fs::write(
        proj_dir.join("src/main.mlk"),
        "module external_robot_app\n\nimport std.robot.{safeTorqueFallback, decideSupervisorAction}\nimport c \"std/robot/shm_ring.h\"\nimport hal.{canBus, console}\n\ntask main\n    every: 500.us\n    memory: noHeap\n    allow: [canBus, console, ffi]\n{\n    let action = decideSupervisorAction(2, 3)\n    let echoed = mulk_shm_ring_self_test(0.35)\n    if action == 1 {\n        let t = safeTorqueFallback(echoed, 20.0)\n        send t to canBus\n    } else {\n        send \"fault\" to console\n    }\n}\n",
    )
    .unwrap();

    // Run without MULK_HOME first (verifies executable-relative ../share/mulk/std)
    let run_out = Command::new(&installed_mulk)
        .current_dir(&proj_dir)
        .env("HOME", &tmp.0)
        .env_remove("MULK_HOME")
        .args(["run", "src/main.mlk"])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "installed mulk run failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run_out.stdout),
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(
        stdout.contains("[canBus] tx torque=-7.000 Nm"),
        "unexpected stdout from external project: {stdout}"
    );
}

#[test]
fn uninstall_removes_dot_mulk_cache_and_shell_rc_cleanly() {
    let tmp = TempDirGuard::new("uninstall_clean");
    let fake_home = tmp.0.join("home");
    let dot_mulk = fake_home.join(".mulk");
    let bin_dir = dot_mulk.join("bin");
    let std_dir = dot_mulk.join("share/mulk/std");
    let cargo_bin = fake_home.join(".cargo/bin");
    let work_dir = tmp.0.join("proj");
    fs::create_dir_all(&bin_dir).unwrap();
    fs::create_dir_all(&std_dir).unwrap();
    fs::create_dir_all(&cargo_bin).unwrap();
    fs::create_dir_all(work_dir.join(".mulk-cache")).unwrap();

    let installed_mulk = bin_dir.join("mulk");
    fs::copy(mulk_bin(), &installed_mulk).unwrap();
    fs::write(bin_dir.join("mulk-lsp"), b"lsp").unwrap();
    fs::write(std_dir.join("core.mlk"), b"module std.core\n").unwrap();
    fs::write(dot_mulk.join("env"), b"export PATH=\"$HOME/.mulk/bin:$PATH\"\n").unwrap();
    fs::write(cargo_bin.join("mulk"), b"cargo_bin").unwrap();

    let ext_dir = fake_home.join(".antigravity-ide/extensions");
    let ext_target = tmp.0.join("fake_editors_target");
    fs::create_dir_all(&ext_dir).unwrap();
    fs::create_dir_all(&ext_target).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&ext_target, ext_dir.join("mulk-lang")).unwrap();

    let zshrc = fake_home.join(".zshrc");
    fs::write(
        &zshrc,
        "export PATH=\"/usr/local/bin:$PATH\"\n\n# Mulk\n[ -f \"~/.mulk/env\" ] && . \"~/.mulk/env\"\nexport CUSTOM_FLAG=1\n",
    )
    .unwrap();

    // 1. Dry run leaves files intact
    let dry_out = Command::new(&installed_mulk)
        .current_dir(&work_dir)
        .env("HOME", &fake_home)
        .env("ZDOTDIR", &fake_home)
        .env("CARGO_HOME", fake_home.join(".cargo"))
        .env_remove("MULK_HOME")
        .env_remove("MULK_INSTALL")
        .args(["uninstall", "--dry-run"])
        .output()
        .unwrap();
    assert!(dry_out.status.success());
    assert!(dot_mulk.exists());
    assert!(work_dir.join(".mulk-cache").exists());

    // 2. Real uninstall removes .mulk, cargo bin, .mulk-cache, and strips Mulk lines from .zshrc
    let run_out = Command::new(&installed_mulk)
        .current_dir(&work_dir)
        .env("HOME", &fake_home)
        .env("ZDOTDIR", &fake_home)
        .env("CARGO_HOME", fake_home.join(".cargo"))
        .env_remove("MULK_HOME")
        .env_remove("MULK_INSTALL")
        .arg("uninstall")
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "uninstall failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );

    assert!(!dot_mulk.exists(), ".mulk should be completely removed");
    assert!(!cargo_bin.join("mulk").exists(), "cargo mulk binary should be removed");
    assert!(!work_dir.join(".mulk-cache").exists(), ".mulk-cache should be removed");
    assert!(!ext_dir.join("mulk-lang").exists(), "IDE extension symlink should be removed");
    assert!(ext_target.exists(), "IDE symlink target directory must stay untouched");

    let cleaned_rc = fs::read_to_string(&zshrc).unwrap();
    assert!(cleaned_rc.contains("export PATH=\"/usr/local/bin:$PATH\""));
    assert!(cleaned_rc.contains("export CUSTOM_FLAG=1"));
    assert!(!cleaned_rc.contains("# Mulk"));
    assert!(!cleaned_rc.contains(".mulk/env"));
}

#[test]
fn mulk_test_runner_verifies_and_reports_pass_and_fail_json() {
    let tmp = TempDirGuard::new("mulk_test_cmd");
    let root = repo_root();

    // 1. Run `mulk test` across repo examples directory
    let pass_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["test", "--diag=json", root.join("examples").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        pass_out.status.success(),
        "mulk test failed on examples: stdout={} stderr={}",
        String::from_utf8_lossy(&pass_out.stdout),
        String::from_utf8_lossy(&pass_out.stderr)
    );
    let pass_stdout = String::from_utf8_lossy(&pass_out.stdout);
    fn count_mlk(dir: &std::path::Path) -> usize {
        let mut n = 0;
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    n += count_mlk(&p);
                } else if p.extension().and_then(|e| e.to_str()) == Some("mlk") {
                    n += 1;
                }
            }
        }
        n
    }
    let expected_examples = count_mlk(&root.join("examples"));
    assert!(expected_examples >= 39, "expected at least 39 examples, found {expected_examples}");
    let expected_json = format!(r#""command":"test","ok":true,"passed":{},"failed":0"#, expected_examples);
    assert!(pass_stdout.contains(&expected_json), "pass_stdout={pass_stdout}");

    // 2. Run `mulk test` on mixed directory containing a capability violation [E0501]
    let tests_dir = tmp.0.join("tests");
    fs::create_dir_all(&tests_dir).unwrap();
    fs::copy(root.join("examples/hello.mlk"), tests_dir.join("ok_hello.mlk")).unwrap();
    fs::write(
        tests_dir.join("bad_cap.mlk"),
        "task main\n    memory: noHeap\n    allow: [console]\n{\n    let x = net\n    send x to console\n}\n",
    )
    .unwrap();

    let fail_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["test", "--diag=json", tests_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!fail_out.status.success());
    let fail_stdout = String::from_utf8_lossy(&fail_out.stdout);
    assert!(fail_stdout.contains(r#""command":"test","ok":false,"passed":1,"failed":1"#));
    assert!(fail_stdout.contains("E0501"));
}

#[test]
fn match_optional_coalesce_and_static_arena_execute_natively() {
    let tmp = TempDirGuard::new("match_opt_arena");
    let prog = tmp.0.join("features.mlk");
    fs::write(
        &prog,
        r#"module features.test

enum Mode {
    Idle,
    Active,
    Fault
}

func modeWeight(m: Mode) -> i64
    memory: noHeap
    allow: []
{
    return match m {
        Mode.Idle => 10,
        Mode.Active => 42,
        Mode.Fault => -1
    }
}

task main
    every: 500.us
    memory: noHeap
    allow: [console]
{
    let w = modeWeight(Mode.Active)
    let present: i64? = some(8)
    let missing: i64? = none()
    let combined = (present ?? 0) + (missing ?? w)
    let arena: StaticArena<256> = staticArena(256)
    let offset = arena.alloc(64)
    let rem = arena.remaining()
    let total = combined + offset + rem
    send total to console
}
"#,
    )
    .unwrap();

    let run_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", prog.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "run failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run_out.stdout),
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    // combined = 8 + 42 = 50, offset = 0, rem = 256 - 64 = 192 => 242
    assert!(stdout.contains("[console] 242"), "unexpected stdout: {stdout}");
}

#[test]
fn bench_audit_and_doc_commands_work_end_to_end() {
    let tmp = TempDirGuard::new("bench_audit_doc");
    let root = repo_root();

    // 1. mulk audit --diag=json from repo root
    let audit_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["audit", "--diag=json", "examples/first_loop.mlk"])
        .output()
        .unwrap();
    assert!(
        audit_out.status.success(),
        "audit failed: stdout={} stderr={}",
        String::from_utf8_lossy(&audit_out.stdout),
        String::from_utf8_lossy(&audit_out.stderr)
    );
    let audit_stdout = String::from_utf8_lossy(&audit_out.stdout);
    assert!(audit_stdout.contains(r#""command":"audit","ok":true"#));
    assert!(audit_stdout.contains("balanceRobot"));

    // 2. mulk doc -o api.md
    let doc_path = tmp.0.join("api.md");
    let doc_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "doc",
            root.join("examples/first_loop.mlk").to_str().unwrap(),
            "-o",
            doc_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(doc_out.status.success());
    let doc_text = fs::read_to_string(&doc_path).unwrap();
    assert!(doc_text.contains("Module `robot.actuator`"));
    assert!(doc_text.contains("task balanceRobot"));

    // 2b. Verify `mulk doc` extracts //! / /// docstrings, supports --json, and enforces --check
    let documented_file = tmp.0.join("documented.mlk");
    fs::write(
        &documented_file,
        "//! Math helper module.\nmodule test.docmod\n\n/// Adds one to `x` cleanly.\nfunc inc(x: i64) -> i64\n    memory: noHeap\n    allow: []\n{\n    return x + 1\n}\n",
    )
    .unwrap();
    let undocumented_file = tmp.0.join("undocumented.mlk");
    fs::write(
        &undocumented_file,
        "module test.nodoc\n\nfunc inc(x: i64) -> i64\n    memory: noHeap\n    allow: []\n{\n    return x + 1\n}\n",
    )
    .unwrap();

    let doc_json = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["doc", "--json", documented_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(doc_json.status.success());
    let doc_json_stdout = String::from_utf8_lossy(&doc_json.stdout);
    assert!(doc_json_stdout.contains("\"schema\":\"mulk.doc.v1\""));
    assert!(doc_json_stdout.contains("Math helper module."));
    assert!(doc_json_stdout.contains("Adds one to `x` cleanly."));

    let check_pass = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["doc", "--check", documented_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(check_pass.status.success());

    let check_fail = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["doc", "--check", undocumented_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!check_fail.status.success());

    // 3. mulk bench on examples/hello.mlk
    let bench_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "bench",
            "--diag=json",
            root.join("examples/hello.mlk").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        bench_out.status.success(),
        "bench failed: stdout={} stderr={}",
        String::from_utf8_lossy(&bench_out.stdout),
        String::from_utf8_lossy(&bench_out.stderr)
    );
    let bench_stdout = String::from_utf8_lossy(&bench_out.stdout);
    assert!(bench_stdout.contains(r#""command":"bench","ok":true"#));
}

#[test]
fn schema_boundary_validation_secret_redaction_and_json_schema() {
    let tmp = TempDirGuard::new("schema_gateway");
    let root = repo_root();

    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", root.join("examples/schema_api_gateway.mlk").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "schema_api_gateway failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"additionalProperties\":false"));
    assert!(stdout.contains("ops@mulklang.org"));
    assert!(stdout.contains("[console] 250"));
    assert!(stdout.contains("[REDACTED]"));
    assert!(!stdout.contains("\"short\""));
    assert!(stdout.contains("\"admin\":[\"unknown field rejected\"]"));
}

#[test]
fn lint_ci_and_mcp_server_work_end_to_end() {
    let tmp = TempDirGuard::new("lint_ci_mcp");
    let root = repo_root();

    // 1. mulk lint --diag=json
    let lint_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["lint", "--diag=json", root.join("examples/hello.mlk").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(lint_out.status.success());
    let lint_stdout = String::from_utf8_lossy(&lint_out.stdout);
    assert!(lint_stdout.contains(r#""command":"lint","ok":true"#));

    // 2. mulk ci --diag=json on repo
    let ci_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["ci", "--diag=json", "examples"])
        .output()
        .unwrap();
    assert!(ci_out.status.success());
    let ci_stdout = String::from_utf8_lossy(&ci_out.stdout);
    assert!(ci_stdout.contains(r#""command":"ci","ok":true,"manifest_ok":true"#));

    // 3. mulk mcp JSON-RPC server
    use std::io::Write;
    let mut child = Command::new(mulk_bin())
        .current_dir(&root)
        .arg("mcp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#).unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{}}}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"query_wcet_budget","arguments":{{"path":"examples/first_loop.mlk"}}}}}}"#
        )
        .unwrap();
    }
    let mcp_out = child.wait_with_output().unwrap();
    assert!(mcp_out.status.success());
    let mcp_stdout = String::from_utf8_lossy(&mcp_out.stdout);
    assert!(mcp_stdout.contains("mulk-mcp"));
    assert!(mcp_stdout.contains("check_file"));
    assert!(mcp_stdout.contains("balanceRobot"));
}

#[test]
fn schema_extended_formats_allow_unknown_and_agent_hint() {
    let dir = TempDirGuard::new("schema_extended_formats");
    let src = dir.0.join("schema_ext.mlk");
    let bin = dir.0.join("schema_ext");

    std::fs::write(
        &src,
        r#"module schema_ext

import mulk.schema.{Hostname, Slug, MacAddress, IsoDate, SemVer, Port, parse, check, toJsonSchema, schemaLastError, schemaAgentHint}
import hal.{console}

record DeviceConfig {
    allowUnknownFields
    host: Hostname
    slug: Slug
    mac: MacAddress
    updated: IsoDate
    version: SemVer
    port: Port
}

task main
    memory: noHeap
    allow: [console]
{
    let schema = toJsonSchema(DeviceConfig)
    send schema to console

    let okJson = "{\"host\":\"edge-01.mulklang.org\",\"slug\":\"edge-node-01\",\"mac\":\"aa:bb:cc:dd:ee:ff\",\"updated\":\"2026-12-06\",\"version\":\"0.1.0-alpha.2\",\"port\":8443,\"extra\":\"ignored\"}"
    if check(DeviceConfig, from: okJson) {
        let cfg = parse(DeviceConfig, from: okJson)
        send cfg.port to console
    }

    let badJson = "{\"host\":\"-bad!\",\"slug\":\"Bad_Slug\",\"mac\":\"zz:11\",\"updated\":\"2026-99-99\",\"version\":\"v1\",\"port\":70000}"
    if !check(DeviceConfig, from: badJson) {
        send schemaLastError() to console
        send schemaAgentHint() to console
    }
}
"#,
    )
    .unwrap();

    let build_out = Command::new(mulk_bin())
        .args([
            "build",
            src.to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "schema_ext build failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );

    let run_out = Command::new(&bin).output().unwrap();
    assert!(run_out.status.success());
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("[console] 8443"), "stdout: {stdout}");
    assert!(
        stdout.contains(r#""tool":"mulk.schema""#) && stdout.contains(r#""action":"fix_field_and_retry""#),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains(r#""additionalProperties":true"#)
            && stdout.contains(r#""format":"hostname""#)
            && stdout.contains(r#""minimum":1,"maximum":65535"#),
        "stdout: {stdout}"
    );
}

#[test]
fn debug_profile_bindgen_and_multi_bom_work_end_to_end() {
    let dir = TempDirGuard::new("alpha2_tooling");
    let src = dir.0.join("app.mlk");
    let dbg_bin = dir.0.join("app_dbg");
    let rel_bin = dir.0.join("app_rel");
    let bind_dir = dir.0.join("bindings");

    std::fs::write(
        &src,
        r#"module app

import hal.console

func step(x: i64) -> i64
    memory: noHeap
    allow: []
{
    return x + 1
}

task main
    every: 500.us
    memory: noHeap
    allow: [console]
{
    let total = step(41)
    send total to console
}
"#,
    )
    .unwrap();

    let dbg_out = Command::new(mulk_bin())
        .args([
            "build",
            "--debug",
            src.to_str().unwrap(),
            "-o",
            dbg_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        dbg_out.status.success(),
        "debug build failed: {}",
        String::from_utf8_lossy(&dbg_out.stderr)
    );
    assert!(dbg_bin.exists());

    let rel_out = Command::new(mulk_bin())
        .args([
            "build",
            "--release",
            src.to_str().unwrap(),
            "-o",
            rel_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        rel_out.status.success(),
        "release build failed: {}",
        String::from_utf8_lossy(&rel_out.stderr)
    );
    let multi_bom_path = dir.0.join("app_rel.multi-bom.json");
    assert!(multi_bom_path.exists());
    let multi_bom = std::fs::read_to_string(&multi_bom_path).unwrap();
    assert!(multi_bom.contains(r#""specVersion": "1.6""#));
    assert!(multi_bom.contains(r#""cbom""#));
    assert!(multi_bom.contains(r#""mlbom""#));
    assert!(multi_bom.contains(r#""hbom""#));

    let prof_out = Command::new(mulk_bin())
        .args(["profile", "--diag=json", src.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        prof_out.status.success(),
        "profile failed: {}",
        String::from_utf8_lossy(&prof_out.stderr)
    );
    let prof_stdout = String::from_utf8_lossy(&prof_out.stdout);
    assert!(prof_stdout.contains(r#""command":"profile""#) && prof_stdout.contains(r#""avg_ns""#));

    let audit_out = Command::new(mulk_bin())
        .args(["audit", "--diag=json", src.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(audit_out.status.success());
    let audit_stdout = String::from_utf8_lossy(&audit_out.stdout);
    assert!(audit_stdout.contains(r#""multi_bom""#) && audit_stdout.contains(r#""cbom""#));

    let bind_out = Command::new(mulk_bin())
        .args([
            "bindgen",
            src.to_str().unwrap(),
            "-o",
            bind_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        bind_out.status.success(),
        "bindgen failed: {}",
        String::from_utf8_lossy(&bind_out.stderr)
    );
    assert!(bind_dir.join("app.h").exists());
    assert!(bind_dir.join("app.py").exists());
    assert!(bind_dir.join("app.d.ts").exists());
}

#[test]
fn alpha3_generics_traits_throws_if_let_and_concurrency_end_to_end() {
    let tmp = TempDirGuard::new("alpha3_e2e");
    let root = repo_root();

    let out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "run",
            root.join("examples/alpha3_concurrency_traits.mlk").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "alpha3 example failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[console] 8443"), "stdout: {stdout}");
    assert!(stdout.contains("[console] 42"), "stdout: {stdout}");
    assert!(stdout.contains("[console] 777"), "stdout: {stdout}");
    assert!(stdout.contains("supervise_ok"), "stdout: {stdout}");
}

#[test]
fn alpha4_fieldbus_wasm_quant_flash_monitor_probe_and_play_work_end_to_end() {
    let tmp = TempDirGuard::new("alpha4_e2e");
    let root = repo_root();
    let example = root.join("examples/alpha4_fieldbus_npu.mlk");

    // 1. Run SocketCAN-FD + EtherCAT + NPU fieldbus loop
    let run_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "alpha4 example run failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let run_stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(run_stdout.contains("[console] 14700"), "stdout: {run_stdout}");
    assert!(run_stdout.contains("[console] 14407"), "stdout: {run_stdout}");
    assert!(run_stdout.contains("[console] 0.500"), "stdout: {run_stdout}");

    // 2. mulk build --target=wasm32-wasip3 emits valid .wasm & .wat
    let wasm_out_base = tmp.0.join("app_wasm");
    let wasm_build = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "build",
            "--target=wasm32-wasip3",
            root.join("examples/hello.mlk").to_str().unwrap(),
            "-o",
            wasm_out_base.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(wasm_build.status.success());
    let wasm_bytes = std::fs::read(tmp.0.join("app_wasm.wasm")).unwrap();
    assert_eq!(&wasm_bytes[0..8], b"\x00asm\x01\x00\x00\x00");
    assert!(tmp.0.join("app_wasm.wat").exists());

    // 3. mulk quant, probe, flash --dry-run, monitor, play, check --target=aarch64-linux
    let quant_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["quant", "--dtype=int8", "--diag=json", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(quant_out.status.success());
    let q_str = String::from_utf8_lossy(&quant_out.stdout);
    assert!(q_str.contains(r#""command":"quant","ok":true"#) && q_str.contains(r#""compression_ratio":4.00"#));

    let probe_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["probe", "--diag=json"])
        .output()
        .unwrap();
    assert!(probe_out.status.success());
    assert!(String::from_utf8_lossy(&probe_out.stdout).contains(r#""command":"probe","ok":true"#));

    let flash_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["flash", "--target=thumbv8m", "--dry-run", "--diag=json", root.join("examples/hello.mlk").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(flash_out.status.success());
    assert!(String::from_utf8_lossy(&flash_out.stdout).contains(r#""command":"flash","ok":true"#));

    let mon_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["monitor", "--ticks=3", "--diag=json", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(mon_out.status.success());
    let m_str = String::from_utf8_lossy(&mon_out.stdout);
    assert!(m_str.contains(r#""command":"monitor","ok":true"#) && m_str.contains(r#""ticks":3"#));

    let play_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["play", "--diag=json", root.join("examples/hello.mlk").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(play_out.status.success());
    let p_str = String::from_utf8_lossy(&play_out.stdout);
    assert!(p_str.contains(r#""command":"play","ok":true,"target":"wasm32-wasip3","magic_valid":true"#));
}

#[test]
fn alpha5_cloud_data_pq_and_schema_v2_work_end_to_end() {
    let root = repo_root();
    let example = root.join("examples/alpha5_cloud_data_pq.mlk");

    let run_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "alpha5 example failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run_out.stdout),
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("[console] 1\n") || stdout.contains("[console] 1\r\n"), "stdout: {stdout}");
    assert!(stdout.contains(r#""openapi":"3.1.0""#), "stdout: {stdout}");
    assert!(stdout.contains("[console] 8443"), "stdout: {stdout}");
}

#[test]
fn commerce_order_hub_env_redis_sqlite_postgres_bullmq_end_to_end() {
    let root = repo_root();
    let tmp = TempDirGuard::new("commerce_app");
    let run1_dir = tmp.0.join("run1");
    let run2_dir = tmp.0.join("run2");
    fs::create_dir_all(&run1_dir).unwrap();
    fs::create_dir_all(&run2_dir).unwrap();
    let db1_path = run1_dir.join("audit1.db");
    let db_path = run2_dir.join("orders_test.db");

    // 1. Run isolated copy of commerce_order_hub in run1_dir (reads examples/commerce_order_hub.env)
    let iso_examples = run1_dir.join("examples");
    fs::create_dir_all(&iso_examples).unwrap();
    let example_src = root.join("examples/commerce_order_hub.mlk");
    let example_iso = iso_examples.join("commerce_order_hub.mlk");
    fs::copy(&example_src, &example_iso).unwrap();
    fs::write(
        iso_examples.join("commerce_order_hub.env"),
        format!(
            "SERVICE_SLUG=commerce-order-hub\nPORT=8443\nREDIS_URL=valkey://127.0.0.1:6379\nDATABASE_URL=postgres://mulk:secret@127.0.0.1:5432/orders\nSQLITE_PATH={}\nJWT_SECRET=mulk-prod-jwt-signing-key-2026\n",
            db1_path.display()
        ),
    )
    .unwrap();
    let out1 = Command::new(mulk_bin())
        .current_dir(&run1_dir)
        .env_remove("MULK_HOME")
        .env("MULK_STD", root.join("std"))
        .args(["run", example_iso.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "commerce_order_hub failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out1.stdout),
        String::from_utf8_lossy(&out1.stderr)
    );
    let s1 = String::from_utf8_lossy(&out1.stdout);
    assert!(s1.contains("commerce-order-hub"), "stdout: {s1}");
    assert!(s1.contains("[console] 8443"), "stdout: {s1}");
    assert!(s1.contains("[console] 51400"), "stdout: {s1}");

    // 2. Verify isolated `.env` file reading + persistent SQLite3 database in run2_dir
    let env_file = run2_dir.join(".env");
    fs::write(
        &env_file,
        format!(
            "SERVICE_SLUG=sadasend-pay\nPORT=9443\nREDIS_URL=redis://127.0.0.1:6379\nDATABASE_URL=postgres://app@127.0.0.1:5432/pay\nSQLITE_PATH={}\nJWT_SECRET=super-secret-jwt-key-0123456789\n",
            db_path.display()
        ),
    )
    .unwrap();

    let app_file = run2_dir.join("app.mlk");
    fs::copy(&example_src, &app_file).unwrap();

    let out2 = Command::new(mulk_bin())
        .current_dir(&run2_dir)
        .env("MULK_HOME", &root)
        .args(["run", app_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out2.status.success(),
        "isolated commerce app failed: stderr={}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let s2 = String::from_utf8_lossy(&out2.stdout);
    assert!(s2.contains("[console] 6"), "expected 6 .env vars loaded: {s2}");
    assert!(s2.contains("sadasend-pay"), "stdout: {s2}");
    assert!(s2.contains("[console] 9443"), "stdout: {s2}");
    assert!(s2.contains("[console] 51400"), "stdout: {s2}");

    let db_bytes = fs::read(&db_path).expect("SQLite DB file written");
    assert!(db_bytes.starts_with(b"SQLite format 3\0"));

    // Run again in run2_dir to confirm SQLite persistence across restarts
    let out3 = Command::new(mulk_bin())
        .current_dir(&run2_dir)
        .env("MULK_HOME", &root)
        .args(["run", app_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out3.status.success());
    let s3 = String::from_utf8_lossy(&out3.stdout);
    assert!(s3.contains("[console] 2\n") || s3.contains("[console] 2\r\n"), "expected persisted row count 2: {s3}");
}

#[test]
fn alpha6_stage2_selfhost_dap_mulkhub_sim_ota_otel_abi_end_to_end() {
    use std::io::Write;
    use std::process::Stdio;

    let root = repo_root();
    let example = root.join("examples/alpha6_stage2_ecosystem.mlk");

    // 1. @abi(stable) native execution + emitted C ABI marker check
    let run_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "alpha6 example failed: stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let s = String::from_utf8_lossy(&run_out.stdout);
    assert!(s.contains("[console] 1402"), "stdout: {s}");
    let c_src = mulk_codegen::emit_c23_program(
        &mulk_parser::parse_tokens(&mulk_lexer::tokenize(&mulk_ast::SourceFile::new(
            0,
            "a6.mlk",
            fs::read_to_string(&example).unwrap(),
        ))
        .tokens)
        .module,
        &[],
    );
    assert!(c_src.contains("/* @abi(stable) */"));

    // 2. Stage-2 self-hosting bootstrap (`stage2.c == stage3.c` byte-for-byte)
    let sh_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["selfhost", "--diag=json"])
        .output()
        .unwrap();
    assert!(
        sh_out.status.success(),
        "mulk selfhost failed: stdout={} stderr={}",
        String::from_utf8_lossy(&sh_out.stdout),
        String::from_utf8_lossy(&sh_out.stderr)
    );
    let sh_stdout = String::from_utf8_lossy(&sh_out.stdout);
    assert!(sh_stdout.contains(r#""stage2_eq_stage3":true"#), "selfhost: {sh_stdout}");
    assert!(sh_stdout.contains(r#""template_bootstrap":false"#), "selfhost: {sh_stdout}");

    // 3. MulkDbg DAP server (`--check` + live DAP protocol with secret auto-redaction)
    let dbg_chk = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["debug", "--check", "--diag=json", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(dbg_chk.status.success());
    let dbg_s = String::from_utf8_lossy(&dbg_chk.stdout);
    assert!(dbg_s.contains(r#""adapter":"MulkDbg""#), "dbg: {dbg_s}");
    assert!(dbg_s.contains(r#""masked_secrets":1"#), "dbg: {dbg_s}");

    let mut dap_child = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["debug", example.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = dap_child.stdin.as_mut().unwrap();
        let msgs = [
            r#"{"seq":1,"type":"request","command":"initialize","arguments":{"adapterID":"mulkdbg"}}"#.to_string(),
            format!(
                "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":\"{}\"}}}}",
                example.display()
            ),
            r#"{"seq":3,"type":"request","command":"setBreakpoints","arguments":{"source":{},"breakpoints":[{"line":19}]}}"#.to_string(),
            r#"{"seq":4,"type":"request","command":"configurationDone"}"#.to_string(),
            r#"{"seq":5,"type":"request","command":"stackTrace","arguments":{"threadId":1}}"#.to_string(),
            r#"{"seq":6,"type":"request","command":"variables","arguments":{"variablesReference":1}}"#.to_string(),
            r#"{"seq":7,"type":"request","command":"disconnect"}"#.to_string(),
        ];
        for m in &msgs {
            write!(stdin, "Content-Length: {}\r\n\r\n{}", m.len(), m).unwrap();
        }
    }
    let dap_out = dap_child.wait_with_output().unwrap();
    assert!(dap_out.status.success());
    let dap_stdout = String::from_utf8_lossy(&dap_out.stdout);
    assert!(dap_stdout.contains("task::ecosystemMain"), "dap: {dap_stdout}");
    assert!(dap_stdout.contains("<REDACTED: secret>"), "dap: {dap_stdout}");

    // 4. MulkHub (`mulk new` + `mulk add` + VEX advisory rejection + `mulk audit`)
    let tmp = TempDirGuard::new("alpha6_proj");
    let proj_dir = tmp.0.join("fleet_bot");
    let bad_ed = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["new", "legacy_bot", "--edition=2026"])
        .output()
        .unwrap();
    assert!(!bad_ed.status.success(), "edition 2026 must be rejected");
    let new_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["new", "fleet_bot", "--edition=2027", "--diag=json"])
        .output()
        .unwrap();
    assert!(new_out.status.success(), "mulk new stderr={}", String::from_utf8_lossy(&new_out.stderr));

    let add_ok = Command::new(mulk_bin())
        .current_dir(&proj_dir)
        .args(["add", "org.mulk/json_fast", "--diag=json"])
        .output()
        .unwrap();
    assert!(add_ok.status.success(), "mulk add stdout={}", String::from_utf8_lossy(&add_ok.stdout));
    let add_vuln = Command::new(mulk_bin())
        .current_dir(&proj_dir)
        .args(["add", "org.mulk/legacy_xml_vuln", "--diag=json"])
        .output()
        .unwrap();
    assert!(!add_vuln.status.success());
    assert!(String::from_utf8_lossy(&add_vuln.stdout).contains("CVE-2026-9001"));

    let audit_out = Command::new(mulk_bin())
        .current_dir(&proj_dir)
        .args(["audit", "--diag=json", "src/main.mlk"])
        .output()
        .unwrap();
    assert!(audit_out.status.success());
    let audit_s = String::from_utf8_lossy(&audit_out.stdout);
    assert!(audit_s.contains(r#""status":"vex_clean""#), "audit: {audit_s}");

    // 5. `mulk sim`, `mulk ota`, `mulk otel`
    let sim_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["sim", "--ticks=50", "--seed=7", "--fault=packet_loss", "--diag=json", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(sim_out.status.success());
    assert!(String::from_utf8_lossy(&sim_out.stdout).contains(r#""command":"sim","ok":true"#));

    let key_pfx = tmp.0.join("ota_signer");
    assert!(Command::new(mulk_bin()).args(["keygen", "-o", key_pfx.to_str().unwrap()]).status().unwrap().success());
    let ota_manifest = tmp.0.join("app.ota.json");
    let ota_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "ota",
            "--version=1.6.0",
            "--slot=B",
            "--canary=5",
            &format!("--sign-key={}.key", key_pfx.display()),
            &format!("--out={}", ota_manifest.display()),
            "--diag=json",
            example.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ota_out.status.success(), "ota err={}", String::from_utf8_lossy(&ota_out.stderr));
    assert!(String::from_utf8_lossy(&ota_out.stdout).contains(r#""signed":true"#));

    let otel_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["otel", "--service=robot-edge", "--diag=json", example.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(otel_out.status.success());
    let otel_s = String::from_utf8_lossy(&otel_out.stdout);
    assert!(otel_s.contains(r#""service.name":"robot-edge""#), "otel: {otel_s}");
    assert!(otel_s.contains(r#""mulk.secrets_redacted":true"#), "otel: {otel_s}");
}

#[test]
fn p0_record_literal_executes_natively_and_cross_module_check_enforces_contracts() {
    let tmp = TempDirGuard::new("p0_records_crossmod");
    fs::create_dir_all(tmp.0.join("p0")).unwrap();
    let helper_mlk = tmp.0.join("p0/helper.mlk");
    fs::write(
        &helper_mlk,
        r#"module p0.helper
func doubleVal(x: i64) -> i64 allow: [] {
    return x * 2
}
func netCall() -> i64 allow: [net] {
    return 1
}
"#,
    )
    .unwrap();

    let app_mlk = tmp.0.join("app.mlk");
    fs::write(
        &app_mlk,
        r#"module p0.app
import p0.helper
import hal.{console}

record Endpoint {
    port: i64
    weight: f64
}

func makeEndpoint(p: i64) -> Endpoint allow: [] {
    return Endpoint { port: doubleVal(p), weight: 1.5 }
}

task main memory: noHeap allow: [console] {
    let ep = makeEndpoint(4040)
    send ep.port to console
}
"#,
    )
    .unwrap();

    let run_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", app_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("8080"), "stdout={stdout}");

    // Cross-module E0501 + arity E0307 failure check
    let bad_mlk = tmp.0.join("bad.mlk");
    fs::write(
        &bad_mlk,
        r#"module p0.bad
import p0.helper
func wrong() -> i64 allow: [] {
    return doubleVal(1, 2) + netCall()
}
"#,
    )
    .unwrap();
    let bad_chk = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", "--diag=json", bad_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!bad_chk.status.success());
    let bad_json = String::from_utf8_lossy(&bad_chk.stdout);
    assert!(bad_json.contains("E0307"), "diag={bad_json}");
    assert!(bad_json.contains("E0501"), "diag={bad_json}");
}

#[test]
fn p1_stdlib_math_time_fs_str_and_runtime_bounds() {
    let tmp = TempDirGuard::new("p1_stdlib");
    let data_file = tmp.0.join("greeting.txt");
    let app_mlk = tmp.0.join("app.mlk");
    fs::write(
        &app_mlk,
        format!(
            r#"module p1.app
import std.math
import std.time.clock
import std.fs.file
import std.core.str
import hal.{{console, fs, clock}}

func pickBounded(idx: i64) -> i64 allow: [] {{
    let arr = [10, 20, 30]
    return arr[idx]
}}

task main memory: noHeap allow: [console, fs, clock] {{
    let a = abs(-7.0) + min(5.0, 2.0) + max(3.0, 4.0) + clamp(99.0, 0.0, 10.0)
    let b = sqrt(16.0) + pow(2.0, 3.0) + sin(0.0) + cos(0.0)
    let wrote = writeFileStr("{}", "mulk-p1-ok")
    let exists = fileExists("{}")
    let content = readFileStr("{}")
    let slen = strLen(content)
    let parsed = parseI64("42", 0)
    let t0 = monotonicNs()
    let u0 = unixMs()
    let v1 = pickBounded(1)
    if exists && strEq(content, "mulk-p1-ok") && strStartsWith(content, "mulk-") && t0 > 0 && u0 > 0 && wrote > 0 {{
        send v1 + slen + parsed to console
        send a + b to console
    }}
}}
"#,
            data_file.display(),
            data_file.display(),
            data_file.display()
        ),
    )
    .unwrap();

    let run_out = Command::new(mulk_bin())
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap())
        .args(["run", app_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    // v1(20) + slen(10) + parsed(42) = 72; a(7+2+4+10=23) + b(4+8+0+1=13) = 36
    assert!(stdout.contains("72"), "stdout={stdout}");
    assert!(stdout.contains("36.0"), "stdout={stdout}");

    // Verify dynamic out-of-bounds traps safely at runtime
    let oob_mlk = tmp.0.join("oob.mlk");
    fs::write(
        &oob_mlk,
        r#"module p1.oob
import hal.{console}
func readAt(i: i64) -> i64 allow: [] {
    let arr = [10, 20, 30]
    return arr[i]
}
task main memory: noHeap allow: [console] {
    send readAt(5) to console
}
"#,
    )
    .unwrap();
    let oob_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", oob_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!oob_out.status.success(), "OOB indexing must abort, got stdout={}", String::from_utf8_lossy(&oob_out.stdout));
    let oob_err = String::from_utf8_lossy(&oob_out.stderr);
    assert!(oob_err.contains("out of bounds"), "stderr={oob_err}");
}

#[test]
fn p1_native_test_blocks_and_assertions() {
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let pass_out = Command::new(mulk_bin())
        .current_dir(repo_root)
        .args(["test", "--diag=json", "tests/stdlib_test.mlk"])
        .output()
        .unwrap();
    assert!(
        pass_out.status.success(),
        "mulk test failed on tests/stdlib_test.mlk: stdout={} stderr={}",
        String::from_utf8_lossy(&pass_out.stdout),
        String::from_utf8_lossy(&pass_out.stderr)
    );
    let pass_json = String::from_utf8_lossy(&pass_out.stdout);
    assert!(pass_json.contains(r#""ok":true,"passed":1,"failed":0"#), "json={pass_json}");

    // Negative assertion test: failing assertEq inside a `test` block must report failed: 1
    let tmp = TempDirGuard::new("p1_test_fail");
    let fail_mlk = tmp.0.join("fail_test.mlk");
    fs::write(
        &fail_mlk,
        r#"module p1.fail_test
test "bad math caught" allow: [] {
    assertEq(2 + 2, 5)
}
"#,
    )
    .unwrap();
    let fail_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["test", "--diag=json", fail_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!fail_out.status.success());
    let fail_json = String::from_utf8_lossy(&fail_out.stdout);
    assert!(fail_json.contains(r#""ok":false,"passed":0,"failed":1"#), "fail_json={fail_json}");
}

#[test]
fn step1_while_loops_impl_methods_and_polymorphic_generics() {
    let tmp = TempDirGuard::new("step1_lang");
    let ok_mlk = tmp.0.join("ok.mlk");
    fs::write(
        &ok_mlk,
        r#"module step1.ok
import hal.{console}

record Counter {
    val: i64
}

impl Counter {
    func stepped(read self: Counter, inc: i64) -> i64 allow: [] {
        return self.val + inc
    }
}

func identity<T>(x: T) -> T allow: [] {
    return x
}

func sumWhile(limit: i64) -> i64 allow: [] {
    var i = 0
    var acc = 0
    while i < limit {
        i = i + 1
        if i == 2 {
            continue
        }
        if i == 5 {
            break
        }
        acc = acc + i
    }
    return acc
}

task main allow: [console] {
    let c = Counter { val: 10 }
    let s = c.stepped(5)
    let f = identity(3.5)
    let w = sumWhile(10)
    // w = 1 + 3 + 4 = 8; s = 15; f = 3.5
    send w + s to console
    send f to console
}
"#,
    )
    .unwrap();

    let run_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", ok_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "run stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("23"), "stdout={stdout}");
    assert!(stdout.contains("3.5"), "stdout={stdout}");

    // Bad impl method, arity mismatch, break outside loop, and while inside noHeap RT task
    let bad_mlk = tmp.0.join("bad.mlk");
    fs::write(
        &bad_mlk,
        r#"module step1.bad
record Boxed { n: i64 }
impl Boxed {
    func get(read self: Boxed) -> i64 allow: [] { return self.n }
}
task rtLoop every: 1.ms memory: noHeap allow: [] {
    var x = 0
    while x < 2 {
        x = x + 1
    }
}
func badCall() -> i64 allow: [] {
    let b = Boxed { n: 1 }
    break
    return b.get(99) + b.missing()
}
"#,
    )
    .unwrap();
    let bad_chk = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["check", "--diag=json", bad_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!bad_chk.status.success());
    let json = String::from_utf8_lossy(&bad_chk.stdout);
    assert!(json.contains("E0402"), "expected E0402 for while in noHeap task: {json}");
    assert!(json.contains("E0320"), "expected E0320 for break outside loop: {json}");
    assert!(json.contains("E0307"), "expected E0307 for impl method arity: {json}");
    assert!(json.contains("E0306"), "expected E0306 for missing impl method: {json}");
}

#[test]
fn step2_pthread_concurrency_and_secondary_backends() {
    let tmp = TempDirGuard::new("step2_conc_backends");
    let conc_mlk = tmp.0.join("conc.mlk");
    fs::write(
        &conc_mlk,
        r#"module step2.conc
import hal.{console}

func computeSum(n: i64) -> i64 allow: [] {
    var s = 0
    for i in 0..<n {
        s = s + i
    }
    return s
}

task main allow: [console] {
    let ch1: Channel<i64, 8> = channel(8)
    let ch2: Channel<i64, 8> = channel(8)
    let ch3: Channel<i64, 8> = channel(8)
    parallel {
        ch1.send(10)
        ch2.send(20)
        ch3.send(30)
    }
    let a = latest ch1.tryRecv() or 0
    let b = latest ch2.tryRecv() or 0
    let c = latest ch3.tryRecv() or 0
    let sum = a + b + c
    send sum to console
    send computeSum(5) to console
}
"#,
    )
    .unwrap();

    let run_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["run", conc_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "pthread parallel run failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    // 10 + 20 + 30 = 60, computeSum(5) = 10
    assert!(stdout.contains("60"), "stdout={stdout}");
    assert!(stdout.contains("10"), "stdout={stdout}");

    // Verify PTX/SPIR-V tensor matmul lowering (and fail-closed --emit-wasm on Tensor)
    let tensor_mlk = tmp.0.join("kern.mlk");
    fs::write(
        &tensor_mlk,
        r#"module step2.kern
func matmulPolicy(read w: Tensor<[2, 4], f16>, read x: Tensor<[4, 1], f16>) -> Tensor<[2, 1], f16> allow: [] {
    return matmul(w, x)
}
task main allow: [] {
}
"#,
    )
    .unwrap();
    let out_bin = tmp.0.join("kern_out");
    let build_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-ptx",
            "--emit-spirv",
            "--emit-native-obj",
            tensor_mlk.to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(build_out.status.success(), "stderr={}", String::from_utf8_lossy(&build_out.stderr));
    let reject_wasm = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args(["build", "--emit-wasm", tensor_mlk.to_str().unwrap(), "-o", tmp.0.join("kern_reject").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!reject_wasm.status.success(), "Tensor module must fail closed on --emit-wasm");

    let scalar_mlk = tmp.0.join("scalar_wasm.mlk");
    fs::write(
        &scalar_mlk,
        r#"module step2.scalar
func addLoop(n: i64) -> i64 allow: [] {
    var acc = 0
    for i in 0..<n {
        acc = acc + i
    }
    return acc
}
task main allow: [] {
    let r = addLoop(4)
}
"#,
    )
    .unwrap();
    let wasm_out_bin = tmp.0.join("scalar_out");
    let wasm_build = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .args([
            "build",
            "--emit-wasm",
            "--emit-native-obj",
            scalar_mlk.to_str().unwrap(),
            "-o",
            wasm_out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(wasm_build.status.success(), "stderr={}", String::from_utf8_lossy(&wasm_build.stderr));

    let ptx = fs::read_to_string(format!("{}.ptx", out_bin.display())).unwrap();
    let spv = fs::read_to_string(format!("{}.spvasm", out_bin.display())).unwrap();
    let wat = fs::read_to_string(format!("{}.wat", wasm_out_bin.display())).unwrap();
    let wasm = fs::read(format!("{}.wasm", wasm_out_bin.display())).unwrap();
    let obj = fs::read(format!("{}.native.o", out_bin.display())).unwrap();
    assert!(ptx.contains("fma.rn.f32"), "ptx={ptx}");
    assert!(spv.contains("OpLoopMerge"), "spv={spv}");
    assert!(wat.contains("loop $cont") && wat.contains("i64.add"), "wat={wat}");
    assert!(wasm.starts_with(b"\0asm") && wasm.len() > 30);
    assert!(!obj.is_empty());
}

#[test]
fn step6_registry_tarball_ed25519_sim_and_dap() {
    let tmp = TempDirGuard::new("step6_reg_sim_dap");
    let reg = tmp.0.join("registry");
    let pkg_src = tmp.0.join("pkg_src");
    let pkg_entry = reg.join("org.mulk/pid_ctrl");
    fs::create_dir_all(&pkg_src).unwrap();
    fs::create_dir_all(&pkg_entry).unwrap();
    fs::write(pkg_src.join("mod.mlk"), "module pid_ctrl\nfunc kp() -> i64 allow: [] { return 42 }\n").unwrap();

    let tar_path = pkg_entry.join("package.tar.gz");
    assert!(
        Command::new("tar")
            .args(["-czf"])
            .arg(&tar_path)
            .args(["-C"])
            .arg(&pkg_src)
            .arg(".")
            .status()
            .unwrap()
            .success()
    );
    let tar_bytes = fs::read(&tar_path).unwrap();
    let sha = mulk_sema::manifest::sha256_hex(&tar_bytes);
    let seed = [9u8; 32];
    let pubk = mulk_sema::ed25519::public_key_from_seed(&seed);
    let sig = mulk_sema::ed25519::sign(&seed, &tar_bytes);
    let meta = format!(
        "{{\"name\":\"org.mulk/pid_ctrl\",\"version\":\"1.2.3\",\"sha256\":\"{}\",\"pubkey\":\"{}\",\"signature\":\"{}\",\"allow\":[]}}",
        sha,
        mulk_sema::ed25519::to_hex(&pubk),
        mulk_sema::ed25519::to_hex(&sig)
    );
    fs::write(pkg_entry.join("package.json"), meta).unwrap();

    let app_dir = tmp.0.join("app");
    assert!(
        Command::new(mulk_bin())
            .current_dir(&tmp.0)
            .args(["new", "app"])
            .status()
            .unwrap()
            .success()
    );
    let add_out = Command::new(mulk_bin())
        .current_dir(&app_dir)
        .env("MULK_REGISTRY_DIR", &reg)
        .args(["add", "org.mulk/pid_ctrl", "--diag=json"])
        .output()
        .unwrap();
    assert!(
        add_out.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&add_out.stdout),
        String::from_utf8_lossy(&add_out.stderr)
    );
    assert!(app_dir.join(".mulk-cache/deps/pid_ctrl/mod.mlk").is_file());

    // Tampered tarball rejected with E0504
    fs::write(&tar_path, b"corrupted").unwrap();
    let bad_dir = tmp.0.join("bad_app");
    assert!(Command::new(mulk_bin()).current_dir(&tmp.0).args(["new", "bad_app"]).status().unwrap().success());
    let bad_add = Command::new(mulk_bin())
        .current_dir(&bad_dir)
        .env("MULK_REGISTRY_DIR", &reg)
        .args(["add", "org.mulk/pid_ctrl", "--diag=json"])
        .output()
        .unwrap();
    assert!(!bad_add.status.success());
    assert!(String::from_utf8_lossy(&bad_add.stdout).contains("E0504"));

    // Verify `mulk sim` executes the binary directly
    let sim_out = Command::new(mulk_bin())
        .current_dir(&app_dir)
        .args(["sim", "--ticks=3", "--diag=json", "src/main.mlk"])
        .output()
        .unwrap();
    assert!(sim_out.status.success());
    let sim_s = String::from_utf8_lossy(&sim_out.stdout);
    assert!(sim_s.contains(r#""executed":true"#), "sim={sim_s}");
}

#[test]
fn step7_stage1_compiles_multi_func_and_loops() {
    let tmp = TempDirGuard::new("step7_stage1_real");
    let root = repo_root();
    let s1_bin = tmp.0.join("mulkc_s1");
    assert!(
        Command::new(mulk_bin())
            .current_dir(&root)
            .args([
                "build",
                root.join("compiler/main.mlk").to_str().unwrap(),
                "-o",
                s1_bin.to_str().unwrap(),
            ])
            .status()
            .unwrap()
            .success()
    );
    let prog = tmp.0.join("calc.mlk");
    fs::write(
        &prog,
        r#"module s1.calc
import hal.{console}
func sq(n: i64) -> i64 allow: [] {
    return n * n
}
task main allow: [console] {
    var acc = 0
    for i in 1..=4 {
        if i != 3 {
            acc = acc + sq(i)
        }
    }
    // 1 + 4 + 16 = 21
    send "s1-calc" to console
    send acc to console
}
"#,
    )
    .unwrap();
    let c_out = tmp.0.join("calc.c");
    let r = Command::new(&s1_bin)
        .current_dir(&root)
        .env("MULK_STAGE1_IN", &prog)
        .env("MULK_STAGE1_OUT", &c_out)
        .output()
        .unwrap();
    assert!(r.status.success(), "s1 stderr={}", String::from_utf8_lossy(&r.stderr));
    let exe = tmp.0.join("calc_exe");
    assert!(
        Command::new("clang")
            .args(["-std=c17", "-Wall", "-Wextra", c_out.to_str().unwrap(), "-o", exe.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let run = Command::new(&exe).output().unwrap();
    assert!(run.status.success());
    let out = String::from_utf8_lossy(&run.stdout);
    assert!(out.contains("s1-calc") && out.contains("21"), "out={out}");
}

#[test]
fn orm_web_reactor_tensors_and_dap_breakpoints_end_to_end() {
    use std::io::Write;
    use std::process::Stdio;

    let tmp = TempDirGuard::new("orm_web_all");
    let root = repo_root();

    // 1. Run orm_web_fullstack.mlk example
    let ex = root.join("examples/orm_web_fullstack.mlk");
    let run_ex = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args(["run", ex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        run_ex.status.success(),
        "orm_web_fullstack failed: stderr={}",
        String::from_utf8_lossy(&run_ex.stderr)
    );
    let out_ex = String::from_utf8_lossy(&run_ex.stdout);
    assert!(out_ex.contains("[console] 2"), "stdout={out_ex}");
    assert!(out_ex.contains("[console] -2"), "stdout={out_ex}");
    assert!(out_ex.contains("[console] 400"), "stdout={out_ex}");
    assert!(out_ex.contains("[console] 431"), "stdout={out_ex}");

    // 2. Verify CMOV/CSEL audit marker and @aligned/@wire lowering in emitted C23
    let c_out_bin = tmp.0.join("orm_web_bin");
    let b_out = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args(["build", ex.to_str().unwrap(), "-o", c_out_bin.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(b_out.status.success());
    let emitted_c = fs::read_to_string(tmp.0.join(".mulk-cache/orm_web_fullstack.c")).unwrap();
    assert!(emitted_c.contains("[MULK_CT_AUDIT] verified branchless CMOV/CSEL"), "c missing audit");
    assert!(emitted_c.contains("_Alignas(64)"), "c missing @aligned(64)");

    // 3. Offline SQL verifier [E0601]/[E0602]/[E0603], Route checks [E0701]/[E0702], and Interval [E0315]
    let bad_mlk = tmp.0.join("bad_db_web.mlk");
    fs::write(
        &bad_mlk,
        r#"module bad.dbweb
import mulk.db.{dbSql, dbInsertRow}
import hal.{fs}

@tenantScoped(orgId)
table record Invoices {
    @key id: str
    orgId: str
    total: i64
}

func checkInterval(p: i64) -> i64
    allow: []
    requires: p <= 0
    ensures: result >= 5
{
    return p - 1
}

route GET "/v1/dup" allow: [] { let _ = 1 }
route GET "/v1/dup" allow: [] { let _ = 2 }
route POST "/v1/unsafe0rtt" expose: [.zeroRtt] allow: [] { let _ = 3 }

task t allow: [dbReadOnly, fs] {
    let conn = 1
    dbSql(conn, "SELECT bad_col FROM invoices")
    dbInsertRow(conn, "invoices", "k", "v", 1)
}
"#,
    )
    .unwrap();
    let bad_chk = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args(["check", "--diag=json", bad_mlk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!bad_chk.status.success());
    let bjson = String::from_utf8_lossy(&bad_chk.stdout);
    assert!(bjson.contains("E0601"), "missing E0601: {bjson}");
    assert!(bjson.contains("E0602"), "missing E0602: {bjson}");
    assert!(bjson.contains("E0603"), "missing E0603: {bjson}");
    assert!(bjson.contains("E0701"), "missing E0701: {bjson}");
    assert!(bjson.contains("E0702"), "missing E0702: {bjson}");
    assert!(bjson.contains("E0315"), "missing E0315: {bjson}");

    // 4. `mulk db` diff/migrate/verify/rollback/pull + `mulk web` openapi/mcp/a2a + `mulk kernel`
    let mig_dir = tmp.0.join("migrations");
    let diff = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args([
            "db",
            "diff",
            ex.to_str().unwrap(),
            "--name=init",
            &format!("--dir={}", mig_dir.display()),
            "--diag=json",
        ])
        .output()
        .unwrap();
    assert!(diff.status.success());
    assert!(String::from_utf8_lossy(&diff.stdout).contains("\"changes\":2"));

    let ver = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args([
            "db",
            "verify",
            ex.to_str().unwrap(),
            &format!("--dir={}", mig_dir.display()),
            "--diag=json",
        ])
        .output()
        .unwrap();
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("\"ok\":true"));

    let openapi = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .args(["web", "openapi", ex.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(openapi.status.success());
    assert!(String::from_utf8_lossy(&openapi.stdout).contains("/v2/orders"));

    // 5. `MulkDbg` DAP setBreakpoints + continue hitting breakpoint
    let mut dap = Command::new(mulk_bin())
        .current_dir(&tmp.0)
        .env("MULK_HOME", &root)
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let msg1 = r#"{"seq":1,"type":"request","command":"initialize","arguments":{}}"#;
    let msg2_raw = format!(
        "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":{:?}}}}}",
        ex.to_string_lossy()
    );
    let msg3 = r#"{"seq":3,"type":"request","command":"setBreakpoints","arguments":{"breakpoints":[{"line":78}]}}"#;
    let msg4 = r#"{"seq":4,"type":"request","command":"continue","arguments":{"threadId":1}}"#;
    let msg5 = r#"{"seq":5,"type":"request","command":"disconnect"}"#;
    {
        let stdin = dap.stdin.as_mut().unwrap();
        for m in [msg1, &msg2_raw, msg3, msg4, msg5] {
            write!(stdin, "Content-Length: {}\r\n\r\n{}", m.len(), m).unwrap();
        }
    }
    let dap_out = dap.wait_with_output().unwrap();
    assert!(dap_out.status.success());
    let dap_s = String::from_utf8_lossy(&dap_out.stdout);
    assert!(dap_s.contains("\"reason\":\"breakpoint\""), "dap={dap_s}");

    // 6. Verify VS Code / Open VSX extension layout, version/changelog sync & logo integrity
    let vscode_dir = root.join("editors/vscode-mulk");
    let pkg_json = fs::read_to_string(vscode_dir.join("package.json")).unwrap();
    assert!(pkg_json.contains("\"name\": \"mulk-lang\""), "missing mulk-lang name");
    let ext_ver = pkg_json
        .lines()
        .find_map(|ln| {
            let trimmed = ln.trim();
            trimmed
                .strip_prefix("\"version\":")
                .map(|rest| rest.trim().trim_matches(|c| c == '"' || c == ',').to_string())
        })
        .expect("missing version field in editors/vscode-mulk/package.json");
    let semver_parts: Vec<&str> = ext_ver.split('.').collect();
    assert!(
        semver_parts.len() == 3 && semver_parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())),
        "expected SemVer X.Y.Z in editors/vscode-mulk/package.json, got `{ext_ver}`"
    );
    let changelogs_md = fs::read_to_string(vscode_dir.join("changelogs.md")).unwrap();
    assert!(
        changelogs_md.contains(&format!("## [{ext_ver}]")),
        "editors/vscode-mulk/changelogs.md missing section `## [{ext_ver}]`"
    );
    let ext_readme = fs::read_to_string(vscode_dir.join("README.md")).unwrap();
    assert!(
        ext_readme.contains(&format!("v{ext_ver}")),
        "editors/vscode-mulk/README.md missing `v{ext_ver}`"
    );
    assert!(vscode_dir.join(".vscodeignore").is_file(), "missing .vscodeignore");
    assert!(vscode_dir.join("extension.js").is_file(), "missing extension.js");
    assert!(
        vscode_dir.join("syntaxes/mulk.tmLanguage.json").is_file(),
        "missing TextMate grammar"
    );
    assert!(
        vscode_dir.join("syntaxes/markdown-mulk.injection.json").is_file(),
        "missing Markdown Mulk injection grammar"
    );
    assert!(
        vscode_dir.join("snippets/mulk.code-snippets").is_file(),
        "missing code snippets"
    );
    let act_svg = fs::read_to_string(vscode_dir.join("mulk-activity.svg")).unwrap();
    assert!(
        act_svg.contains("fill=") && !act_svg.contains("fill=\"none\"") && !act_svg.contains("stroke=\"currentColor\""),
        "mulk-activity.svg must use solid fill paths for VS Code CSS mask-image"
    );
    let icon_bytes = fs::read(vscode_dir.join("icon.png")).unwrap();
    assert!(icon_bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "extension icon invalid PNG header");
    assert!(icon_bytes.len() > 26 && icon_bytes[25] == 6, "extension icon.png must be RGBA PNG");
}

#[test]
fn mulk_db_orm_end_to_end_verification() {
    let tmp = TempDirGuard::new("orm_e2e");
    let root = repo_root();

    // 1. Run ORM fullstack example & native test suite
    let run_ex = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/orm_fullstack_app.mlk"])
        .output()
        .unwrap();
    assert!(
        run_ex.status.success(),
        "orm_fullstack_app failed: {}",
        String::from_utf8_lossy(&run_ex.stderr)
    );
    let out_s = String::from_utf8_lossy(&run_ex.stdout);
    assert!(out_s.contains("orm_fullstack_ok"));
    assert!(out_s.contains("4200"));
    assert!(out_s.contains("15000"));

    // 2. Verify compile-time ORM diagnostics [E0601..E0605], [E0510], and @systemAdmin exemption
    let check_case = |fname: &str, code: &str, expect_code: Option<&str>| {
        let p = tmp.0.join(fname);
        fs::write(&p, code).unwrap();
        let o = Command::new(mulk_bin())
            .current_dir(&root)
            .args(["check", p.to_str().unwrap()])
            .output()
            .unwrap();
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        if let Some(ec) = expect_code {
            assert!(!o.status.success(), "{fname} should fail with {ec}, got: {combined}");
            assert!(combined.contains(ec), "{fname} expected {ec}, got: {combined}");
        } else {
            assert!(o.status.success(), "{fname} should succeed, got: {combined}");
        }
    };

    check_case(
        "e0601_dyn.mlk",
        r#"module t_e0601
import hal.{fs}
table record Item { @key id: Uuid }
task main allow: [db, fs] {
    let db = 0
    let q = "SELECT id FROM item"
    let _r = dbSql(db, q)
}
"#,
        Some("E0601"),
    );

    check_case(
        "e0602_tenant.mlk",
        r#"module t_e0602
import hal.{fs}
@tenantScoped("orgId")
table record Item { @key id: Uuid orgId: Uuid }
task main allow: [db, fs] {
    let db = 0
    let _n = db.from(Item).count()
}
"#,
        Some("E0602"),
    );

    check_case(
        "e0603_table_cap.mlk",
        r#"module t_e0603
import hal.{fs}
table record SecretLedger { @key id: Uuid }
table record PublicItem { @key id: Uuid }
task main allow: [db.only(tables: ["public_item"]), fs] {
    let db = 0
    let _n = db.from(SecretLedger).count()
}
"#,
        Some("E0603"),
    );

    check_case(
        "e0604_proj.mlk",
        r#"module t_e0604
import hal.{fs}
table record Item { @key id: Uuid name: Text }
record BadView { id: Uuid missingCol: Text }
task main allow: [db, fs] {
    let db = 0
    let _r = db.from(Item).select(BadView).first()
}
"#,
        Some("E0604"),
    );

    check_case(
        "e0605_n1.mlk",
        r#"module t_e0605
import hal.{fs}
table record Cust { @key id: Uuid }
table record Order { @key id: Uuid @foreign(Cust.id) custId: Uuid }
task main allow: [db, fs, console] {
    let db = 0
    if let o = db.from(Order).first() {
        send o.cust to console
    }
}
"#,
        Some("E0605"),
    );

    check_case(
        "e0510_db_enc.mlk",
        r#"module t_e0510
import hal.{fs, console}
table record Cred {
    @key id: Uuid
    @encrypted(.aead) apiSecret: Text
}
task main allow: [db, fs, console] {
    let db = 0
    if let c = db.from(Cred).first() {
        send c.apiSecret to console
    }
}
"#,
        Some("E0510"),
    );

    check_case(
        "sys_admin_ok.mlk",
        r#"module t_sysadmin
import hal.{fs}
@tenantScoped("orgId")
table record Invoice { @key id: Uuid orgId: Uuid }
@systemAdmin
func countAll(db: i64) -> i64 memory: noHeap allow: [db, fs] {
    return db.from(Invoice).count()
}
"#,
        None,
    );

    // 3. Schema diff + ALTER TABLE ADD COLUMN + live SQLite migrate/pull/rollback
    let mig_dir = tmp.0.join("migs");
    let db_path = tmp.0.join("live.db");
    let s1 = tmp.0.join("schema_v1.mlk");
    fs::write(
        &s1,
        "module app.db\n\ntable record User {\n    @key id: Uuid\n    email: Email\n}\n",
    )
    .unwrap();
    let d1 = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "db",
            "diff",
            s1.to_str().unwrap(),
            "--name=init",
            &format!("--dir={}", mig_dir.display()),
        ])
        .output()
        .unwrap();
    assert!(d1.status.success());

    let s2 = tmp.0.join("schema_v2.mlk");
    fs::write(
        &s2,
        "module app.db\n\ntable record User {\n    @key id: Uuid\n    email: Email\n    role: Text = \"member\"\n}\n",
    )
    .unwrap();
    let d2 = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "db",
            "diff",
            s2.to_str().unwrap(),
            "--name=add_role",
            &format!("--dir={}", mig_dir.display()),
        ])
        .output()
        .unwrap();
    assert!(d2.status.success());

    let mig = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "db",
            "migrate",
            &format!("--dir={}", mig_dir.display()),
            &format!("--db={}", db_path.display()),
            "--diag=json",
        ])
        .output()
        .unwrap();
    assert!(
        mig.status.success(),
        "live migrate failed: {}",
        String::from_utf8_lossy(&mig.stderr)
    );
    assert!(String::from_utf8_lossy(&mig.stdout).contains("\"applied\":2"));

    let pulled = tmp.0.join("pulled.mlk");
    let pull_o = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "db",
            "pull",
            &format!("--db={}", db_path.display()),
            &format!("--out={}", pulled.display()),
        ])
        .output()
        .unwrap();
    assert!(pull_o.status.success());
    let pulled_src = fs::read_to_string(&pulled).unwrap();
    assert!(pulled_src.contains("table record User"), "pulled={pulled_src}");
    assert!(pulled_src.contains("role:"), "pulled={pulled_src}");

    let rb = Command::new(mulk_bin())
        .current_dir(&root)
        .args([
            "db",
            "rollback",
            "--steps=1",
            &format!("--dir={}", mig_dir.display()),
            &format!("--db={}", db_path.display()),
            "--diag=json",
        ])
        .output()
        .unwrap();
    assert!(
        rb.status.success(),
        "live rollback failed: {}",
        String::from_utf8_lossy(&rb.stderr)
    );
    assert!(String::from_utf8_lossy(&rb.stdout).contains("\"rolled_back\":1"));
}

#[test]
fn muid_pq_end_to_end_and_phantom_type_safety() {
    let tmp = TempDirGuard::new("muid_pq_e2e");
    let root = repo_root();

    // 1. Run `examples/muid_pq_identity.mlk` and verify Crockford Base32 256-bit MUID output
    let run_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/muid_pq_identity.mlk"])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "muid_pq_identity failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("robot_node_"));
    assert!(stdout.contains("swarm_job_"));
    assert!(stdout.contains("cid_"));
    assert!(stdout.contains("pub_"));
    assert!(stdout.contains("muid_pq_identity_ok"));

    // 2. Verify compile-time phantom `Muid<A>` vs `Muid<B>` rejection [E0308]
    let bad_phantom = tmp.0.join("bad_muid_phantom.mlk");
    fs::write(
        &bad_phantom,
        r#"module bad.muid_phantom
record Customer { id: Muid<Customer> }
record Invoice { id: Muid<Invoice> }
func takesCustomer(cid: Muid<Customer>) -> i64 memory: noHeap allow: [] {
    return 1
}
task main memory: noHeap allow: [clock] {
    let inv = muidNewFor(Invoice)
    let _x = takesCustomer(inv)
}
"#,
    )
    .unwrap();
    let chk = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["check", bad_phantom.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!chk.status.success(), "phantom mismatch Muid<Invoice> -> Muid<Customer> must fail");
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&chk.stdout),
        String::from_utf8_lossy(&chk.stderr)
    );
    assert!(combined.contains("E0308"), "expected E0308 phantom mismatch, got: {combined}");

    // 3. Verify `@foreign` Muid<WrongTable> mismatch rejected at compile time [E0601]
    let bad_fk = tmp.0.join("bad_muid_fk.mlk");
    fs::write(
        &bad_fk,
        r#"module bad.muid_fk
table record Customer { @key id: Muid<Customer> }
table record WrongOther { @key id: Muid<WrongOther> }
table record Invoice {
    @key id: Muid<Invoice>
    @foreign(Customer.id) custId: Muid<WrongOther>
}
"#,
    )
    .unwrap();
    let chk_fk = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["check", bad_fk.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!chk_fk.status.success(), "mismatched Muid<WrongOther> with @foreign(Customer.id) must fail");
    let combined_fk = format!(
        "{}\n{}",
        String::from_utf8_lossy(&chk_fk.stdout),
        String::from_utf8_lossy(&chk_fk.stderr)
    );
    assert!(combined_fk.contains("E0601"), "expected E0601 FK mismatch, got: {combined_fk}");
}

#[test]
fn ws_sse_native_websocket_and_events_end_to_end() {
    let root = repo_root();
    let test_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["test", "--diag=json", "tests/ws_sse_test.mlk"])
        .output()
        .unwrap();
    assert!(
        test_out.status.success(),
        "ws_sse_test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&test_out.stdout),
        String::from_utf8_lossy(&test_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&test_out.stdout);
    assert!(stdout.contains(r#""passed":1,"failed":0"#), "got: {stdout}");

    let ex_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/ws_sse_realtime_stream.mlk"])
        .output()
        .unwrap();
    assert!(
        ex_out.status.success(),
        "ws_sse_realtime_stream failed: stdout={} stderr={}",
        String::from_utf8_lossy(&ex_out.stdout),
        String::from_utf8_lossy(&ex_out.stderr)
    );
    let ex_stdout = String::from_utf8_lossy(&ex_out.stdout);
    assert!(ex_stdout.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "got: {ex_stdout}");
    assert!(ex_stdout.contains("event: pose"), "got: {ex_stdout}");
    assert!(!ex_stdout.contains("event: boot"), "Last-Event-ID: 1 replay should skip id 1: {ex_stdout}");
}

#[test]
fn live_mulk_serve_http_ws_sse_and_tls_alpn_reactor_end_to_end() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let tmp = TempDirGuard::new("live_mulk_serve");
    let root = repo_root();
    let srv_mlk = tmp.0.join("live_srv.mlk");
    fs::write(
        &srv_mlk,
        r#"module live.srv
import hal.{console}

@idempotent
@receipt(.scitt)
route GET "/v1/ping"
    expose: [.http]
    allow: [console]
{
    send "pong" to console
}

route WS "/v1/ws"
    expose: [.http]
    allow: [console]
{
    send "ws_hit" to console
}

route SSE "/v1/events"
    expose: [.http]
    allow: [console]
{
    send "sse_hit" to console
}

task main
    memory: noHeap
    allow: [console]
{
    send "ready" to console
}
"#,
    )
    .unwrap();

    // First verify `mulk serve --probe --diag=json`
    let probe = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["serve", srv_mlk.to_str().unwrap(), "--probe", "--diag=json"])
        .output()
        .unwrap();
    assert!(probe.status.success(), "probe stderr={}", String::from_utf8_lossy(&probe.stderr));

    // Launch real live TCP `mulk serve` on ephemeral port 0 serving 6 multi-version requests
    let mut child = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["serve", srv_mlk.to_str().unwrap(), "--port=0", "--max-conns=6"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut banner = String::new();
    for _ in 0..8 {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if line.starts_with("MULK_SERVE_READY ") {
            banner = line;
            break;
        }
    }
    let port: u16 = banner
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("port="))
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("expected MULK_SERVE_READY banner, got: {banner:?}"));
    assert!(banner.contains("reactor="), "banner={banner:?}");

    // 1. Live HTTP GET /v1/ping + 7 security headers + SCITT + Reactor headers
    match TcpStream::connect(("127.0.0.1", port)) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            // Restricted OS sandboxes (e.g. macOS Seatbelt) block outbound TCP connect;
            // we already verified `MULK_SERVE_READY port=... reactor=...` & `--probe --diag=json`.
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        Err(e) => panic!("failed to connect to live mulk serve port {port}: {e}"),
        Ok(mut s) => {
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            s.write_all(b"GET /v1/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            assert!(resp.contains("HTTP/1.1 200 OK"), "resp={resp}");
            assert!(resp.contains("X-Content-Type-Options: nosniff"), "resp={resp}");
            assert!(resp.contains("Alt-Svc: h3="), "resp={resp}");
            assert!(resp.contains("X-SCITT-Receipt:"), "resp={resp}");
            assert!(resp.contains("/v1/ping"), "resp={resp}");
        }
    }

    // 1b. Live HTTP/1.0 request preserving version & Alt-Svc
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET /v1/ping HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.contains("HTTP/1.0 200 OK"), "resp={resp}");
        assert!(resp.contains("X-Mulk-Http-Version: HTTP/1.0"), "resp={resp}");
    }

    // 1c. Live HTTP/1.1 Upgrade: h2c -> 101 Switching Protocols + binary HTTP/2 SETTINGS+HEADERS+DATA frames
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(
            b"GET /v1/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: h2c\r\nConnection: Upgrade, HTTP2-Settings\r\n\r\n",
        )
        .unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).unwrap();
        let hdr_end = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("expected 101 Switching Protocols header end");
        let hdr_str = String::from_utf8_lossy(&buf[..hdr_end]);
        assert!(hdr_str.contains("101 Switching Protocols"), "hdr={hdr_str}");
        assert!(hdr_str.contains("Upgrade: h2c"), "hdr={hdr_str}");
        let h2_tail = &buf[hdr_end + 4..];
        assert!(h2_tail.len() >= 28 && h2_tail[3] == 0x04, "expected binary SETTINGS frame (type 0x04)");
    }

    // 1d. Live HTTP/2 Prior Knowledge binary connection preface (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`)
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut req_bytes = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec();
        req_bytes.extend_from_slice(&[0, 0, 0, 0x04, 0, 0, 0, 0, 0]);
        s.write_all(&req_bytes).unwrap();
        let mut h2_resp = Vec::new();
        s.read_to_end(&mut h2_resp).unwrap();
        let mut frame_types = Vec::new();
        let mut pos = 0usize;
        while pos + 9 <= h2_resp.len() {
            let flen = ((h2_resp[pos] as usize) << 16)
                | ((h2_resp[pos + 1] as usize) << 8)
                | (h2_resp[pos + 2] as usize);
            frame_types.push(h2_resp[pos + 3]);
            pos += 9 + flen;
        }
        assert!(frame_types.contains(&0x04), "expected SETTINGS frame: {frame_types:?}");
        assert!(frame_types.contains(&0x01), "expected HEADERS frame: {frame_types:?}");
        assert!(frame_types.contains(&0x00), "expected DATA frame: {frame_types:?}");
        assert!(frame_types.contains(&0x07), "expected GOAWAY frame: {frame_types:?}");
    }

    // 2. Live SSE GET /v1/events
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET /v1/events HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.contains("Content-Type: text/event-stream"), "resp={resp}");
        assert!(resp.contains("event: ready"), "resp={resp}");
    }

    // 3. Live RFC 6455 WebSocket upgrade + masked binary frame roundtrip
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(
            b"GET /v1/ws HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
        )
        .unwrap();
        let mut hs_buf = [0u8; 512];
        let mut hs_len = 0usize;
        while hs_len < hs_buf.len() {
            let n = s.read(&mut hs_buf[hs_len..]).unwrap();
            if n == 0 {
                break;
            }
            hs_len += n;
            if String::from_utf8_lossy(&hs_buf[..hs_len]).contains("\r\n\r\n") {
                break;
            }
        }
        let hs_str = String::from_utf8_lossy(&hs_buf[..hs_len]);
        assert!(hs_str.contains("101 Switching Protocols"), "hs={hs_str}");
        assert!(hs_str.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "hs={hs_str}");

        // Send masked RFC 6455 Text frame: "ping-live" (9 bytes, mask [0x11, 0x22, 0x33, 0x44])
        let msg = b"ping-live";
        let mask = [0x11u8, 0x22, 0x33, 0x44];
        let mut frame = vec![0x81u8, 0x80u8 | (msg.len() as u8)];
        frame.extend_from_slice(&mask);
        for (idx, b) in msg.iter().enumerate() {
            frame.push(b ^ mask[idx & 3]);
        }
        s.write_all(&frame).unwrap();

        let mut reply_buf = vec![0u8; 512];
        let rn = s.read(&mut reply_buf).unwrap();
        assert!(rn >= 2 && (reply_buf[0] & 0x0f) == 0x01, "expected text frame opcode 1, got {:?}", &reply_buf[..rn]);
        let plen = (reply_buf[1] & 0x7f) as usize;
        let payload = String::from_utf8_lossy(&reply_buf[2..2 + plen]);
        assert!(payload.contains("ping-live"), "payload={payload}");
    }

    let status = child.wait().unwrap();
    assert!(status.success(), "mulk serve exited with {status:?}");
}

#[test]
fn stage1_orm_muid_route_and_test_parity() {
    let tmp = TempDirGuard::new("stage1_parity");
    let root = repo_root();
    let s1_bin = tmp.0.join("mulkc_s1_parity");
    assert!(
        Command::new(mulk_bin())
            .current_dir(&root)
            .args(["build", "compiler/main.mlk", "-o", s1_bin.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );

    let sample = tmp.0.join("parity_prog.mlk");
    fs::write(
        &sample,
        r#"module s1.parity

@tenantScoped("orgId")
table record Orders {
    @key id: Muid<Orders>
    @version rev: u64 = 1
}

route GET "/v1/orders"
    expose: [.http]
    allow: [console]
{
    send "ok" to console
}

test "stage1 muid and table parity"
    allow: []
{
    let oid: Muid<Orders> = muidNewFor(Orders)
    assert(muidIsValid(oid))
    let raw = muidNew()
    assert(muidIsValid(raw))
    assertEq(40 + 2, 42)
}
"#,
    )
    .unwrap();

    let emitted_c = tmp.0.join("parity_prog.c");
    let s1_run = Command::new(&s1_bin)
        .current_dir(&root)
        .env("MULK_STAGE1_IN", &sample)
        .env("MULK_STAGE1_OUT", &emitted_c)
        .env("MULK_STAGE1_DIAG", "json")
        .output()
        .unwrap();
    assert!(
        s1_run.status.success(),
        "s1 stderr={} stdout={}",
        String::from_utf8_lossy(&s1_run.stderr),
        String::from_utf8_lossy(&s1_run.stdout)
    );
    let s1_out = String::from_utf8_lossy(&s1_run.stdout);
    assert!(s1_out.contains("\"ok\":true"), "s1_out={s1_out}");

    let exe = tmp.0.join("parity_exe");
    let cc = Command::new("clang")
        .current_dir(&root)
        .args([
            "-std=c17",
            "-Wall",
            "-Wextra",
            "-I.",
            emitted_c.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        cc.status.success(),
        "clang failed on Stage-1 parity output: {}",
        String::from_utf8_lossy(&cc.stderr)
    );
    assert!(Command::new(&exe).status().unwrap().success());
}

#[test]
fn nosql_mongodb_dynamodb_and_vectordb_end_to_end() {
    let root = repo_root();
    let t_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["test", "--diag=json", "tests/nosql_vector_db_test.mlk"])
        .output()
        .unwrap();
    assert!(
        t_out.status.success(),
        "nosql_vector_db_test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&t_out.stdout),
        String::from_utf8_lossy(&t_out.stderr)
    );
    assert!(String::from_utf8_lossy(&t_out.stdout).contains(r#""passed":1,"failed":0"#));

    let ex_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/nosql_vector_hybrid_app/main.mlk"])
        .output()
        .unwrap();
    assert!(
        ex_out.status.success(),
        "nosql_vector_hybrid_app failed: stdout={} stderr={}",
        String::from_utf8_lossy(&ex_out.stdout),
        String::from_utf8_lossy(&ex_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&ex_out.stdout);
    assert!(stdout.contains("nosql_vector_hybrid_app ok"), "got: {stdout}");
    assert!(stdout.contains("sku_"), "got: {stdout}");
}

#[test]
fn web_search_and_fetch_engine_end_to_end() {
    let root = repo_root();
    let t_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["test", "--diag=json", "examples/web_search_fetch_engine"])
        .output()
        .unwrap();
    assert!(
        t_out.status.success(),
        "web_search_fetch_engine test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&t_out.stdout),
        String::from_utf8_lossy(&t_out.stderr)
    );
    assert!(String::from_utf8_lossy(&t_out.stdout).contains(r#""passed":3,"failed":0"#));

    let mcp_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["web", "mcp", "examples/web_search_fetch_engine/main.mlk"])
        .output()
        .unwrap();
    assert!(mcp_out.status.success());
    let mcp_s = String::from_utf8_lossy(&mcp_out.stdout);
    assert!(
        mcp_s.contains("get_")
            && mcp_s.contains("get_v1_search")
            && mcp_s.contains("get_v1_fetch")
            && mcp_s.contains("post_v1_fetch")
            && mcp_s.contains("post_v1_crawl_run"),
        "got: {mcp_s}"
    );

    let run_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/web_search_fetch_engine/main.mlk"])
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "web_search_fetch_engine run failed: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let run_s = String::from_utf8_lossy(&run_out.stdout);
    assert!(run_s.contains("web_search_fetch_engine full end-to-end ok"), "got: {run_s}");

    // Verify live Search Web UI (`GET /`), query search (`GET /v1/search?q=QPACK`),
    // and live external gateway fetch (`GET /v1/fetch?url=...&proto=http/1.2`) against a 2nd origin
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::Stdio;
    use std::time::Duration;

    let mut srv = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["serve", "examples/web_search_fetch_engine/main.mlk", "--port=0", "--max-conns=3"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = srv.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut banner = String::new();
    for _ in 0..8 {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if line.starts_with("MULK_SERVE_READY ") {
            banner = line;
            break;
        }
    }
    let port: u16 = banner
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("port="))
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("expected MULK_SERVE_READY banner, got: {banner:?}"));

    match TcpStream::connect(("127.0.0.1", port)) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let _ = srv.kill();
            let _ = srv.wait();
            return;
        }
        Err(e) => panic!("failed connecting to web_search_fetch_engine UI on {port}: {e}"),
        Ok(mut s) => {
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            s.write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .unwrap();
            let mut ui_resp = String::new();
            s.read_to_string(&mut ui_resp).unwrap();
            assert!(ui_resp.contains("Content-Type: text/html; charset=utf-8"), "ui={ui_resp}");
            assert!(ui_resp.contains("<!DOCTYPE html>"), "ui={ui_resp}");
        }
    }

    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET /v1/search?q=QPACK HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut q_resp = String::new();
        s.read_to_string(&mut q_resp).unwrap();
        assert!(q_resp.contains("\"query\":\"QPACK\""), "q={q_resp}");
        assert!(q_resp.contains("https://docs.mulklang.org/docs/http3"), "q={q_resp}");
    }

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let o_port = origin.local_addr().unwrap().port();
    let origin_handle = std::thread::spawn(move || {
        if let Ok((mut cli, _)) = origin.accept() {
            let mut buf = [0u8; 1024];
            let _ = cli.read(&mut buf);
            let body = "<html><head><title>Origin HTTP/1.0 Live Page</title></head><body><p>Served live from external origin to Mulk gateway.</p></body></html>";
            let resp = format!(
                "HTTP/1.0 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = cli.write_all(resp.as_bytes());
        }
    });
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let req = format!(
            "GET /v1/fetch?url=http%3A%2F%2F127.0.0.1%3A{}%2F&proto=http%2F1.0 HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            o_port
        );
        s.write_all(req.as_bytes()).unwrap();
        let mut f_resp = String::new();
        s.read_to_string(&mut f_resp).unwrap();
        assert!(f_resp.contains("\"status\":200"), "f={f_resp}");
        assert!(f_resp.contains("Origin HTTP/1.0 Live Page"), "f={f_resp}");
    }
    let _ = origin_handle.join();
    assert!(srv.wait().unwrap().success());
}

#[test]
fn formats_groups_a_b_c_end_to_end() {
    let root = repo_root();
    let t_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["test", "--diag=json", "tests/formats_test.mlk"])
        .output()
        .unwrap();
    assert!(
        t_out.status.success(),
        "formats_test.mlk failed: stdout={} stderr={}",
        String::from_utf8_lossy(&t_out.stdout),
        String::from_utf8_lossy(&t_out.stderr)
    );
    let r_out = Command::new(mulk_bin())
        .current_dir(&root)
        .args(["run", "examples/formats_polyglot_pipeline.mlk"])
        .output()
        .unwrap();
    assert!(
        r_out.status.success(),
        "formats_polyglot_pipeline.mlk failed: {}",
        String::from_utf8_lossy(&r_out.stderr)
    );
    assert!(String::from_utf8_lossy(&r_out.stdout).contains("formats_polyglot_pipeline ok"));
}









#[test]
fn doc_sections_and_doc_tests_are_enforced() {
    let tmp = TempDirGuard::new("doc_sections");

    // A `secret` parameter without a `# Security` section fails `--check`.
    let secret_file = tmp.0.join("secret_doc.mlk");
    fs::write(
        &secret_file,
        "//! Signing helpers.\nmodule test.secretdoc\n\n/// Mixes `key` into `x`.\nfunc mix(x: u64, secret key: u64) -> u64\n    memory: noHeap\n    allow: []\n{\n    return x + key\n}\n",
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .args(["doc", "--check", secret_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "missing # Security must fail --check");
    assert!(String::from_utf8_lossy(&out.stderr).contains("no `# Security` section"));

    // Adding the section, plus a valid and an ignored example, passes `--check` and `--test`.
    fs::write(
        &secret_file,
        "//! Signing helpers.\nmodule test.secretdoc\n\n/// Mixes `key` into `x`.\n///\n/// # Security\n/// The result stays `secret`.\n///\n/// # Example\n/// ```mulk\n/// module demo.mix\n///\n/// func one() -> i64\n///     allow: []\n/// {\n///     return 1\n/// }\n/// ```\n/// ```mulk,ignore\n/// not compiled\n/// ```\nfunc mix(x: u64, secret key: u64) -> u64\n    memory: noHeap\n    allow: []\n{\n    return x + key\n}\n",
    )
    .unwrap();
    for flag in ["--check", "--test"] {
        let out = Command::new(mulk_bin())
            .args(["doc", flag, secret_file.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "mulk doc {} failed: stdout={} stderr={}",
            flag,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // A broken example fails `--test` and names the diagnostic.
    let bad_file = tmp.0.join("bad_example.mlk");
    fs::write(
        &bad_file,
        "//! Bad example.\nmodule test.badexample\n\n/// Returns one.\n///\n/// # Example\n/// ```mulk\n/// module demo.bad\n///\n/// func f() -> i64\n///     allow: []\n/// {\n///     return missingName\n/// }\n/// ```\nfunc one() -> i64\n    allow: []\n{\n    return 1\n}\n",
    )
    .unwrap();
    let out = Command::new(mulk_bin())
        .args(["doc", "--test", "--json", bad_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success(), "broken example must fail --test");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""schema":"mulk.doc.test.v1","ok":false"#), "{}", stdout);
    assert!(stdout.contains("E0305"), "{}", stdout);
}
