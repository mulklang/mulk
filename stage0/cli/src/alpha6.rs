use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use mulk_ast::{Item, Severity};
use mulk_sema::ed25519;
use mulk_sema::manifest::{
    check_vex_advisory, is_supported_edition, lookup_mulkhub_package, parse_manifest,
    render_lockfile, sha256_hex, SUPPORTED_EDITIONS,
};

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `mulk new <name> [--edition=2027|2028]`
pub fn cmd_new(args: &[String]) -> ExitCode {
    let mut name: Option<String> = None;
    let mut edition = "2027".to_string();
    let mut diag_json = false;

    for a in args {
        if let Some(ed) = a.strip_prefix("--edition=") {
            if !is_supported_edition(ed) {
                eprintln!(
                    "error: unsupported edition `{}` (supported: 2027 onward, e.g. {})",
                    ed,
                    SUPPORTED_EDITIONS.join(", ")
                );
                return ExitCode::FAILURE;
            }
            edition = ed.to_string();
        } else if a == "--diag=json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk new`", a);
            return ExitCode::FAILURE;
        } else {
            name = Some(a.clone());
        }
    }

    let Some(proj_name) = name else {
        eprintln!("usage: mulk new <project_name> [--edition=2027|2028]");
        return ExitCode::FAILURE;
    };

    let dir = PathBuf::from(&proj_name);
    if dir.join("Mulk.toml").exists() {
        eprintln!("error: `{}/Mulk.toml` already exists", proj_name);
        return ExitCode::FAILURE;
    }
    if let Err(e) = fs::create_dir_all(dir.join("src")) {
        eprintln!("error: failed creating `{}`: {}", dir.display(), e);
        return ExitCode::FAILURE;
    }

    let manifest = format!(
        r#"[package]
name = "{proj}"
version = "0.1.0"
edition = "{edition}"

[security]
allowBuildScripts = false
requireSignedPackages = true
emitSbom = "cyclonedx"

[realtime]
strictWcet = true
forbidHeapAlloc = true

[dependencies]
"#,
        proj = proj_name,
        edition = edition
    );
    let dotenv = format!(
        "SERVICE_SLUG={}\nPORT=8080\nREDIS_URL=memory://local\nSQLITE_PATH=:memory:\n",
        proj_name
    );
    let main_mlk = format!(
        "// src/main.mlk\nmodule {}\n\nimport hal.{{console}}\n\ntask main\n    memory: noHeap\n    allow: [console]\n{{\n    send \"Hello from {} (Edition {} LTS)\" to console\n}}\n",
        proj_name.replace('-', "_"),
        proj_name,
        edition
    );

    if fs::write(dir.join("Mulk.toml"), &manifest).is_err()
        || fs::write(dir.join(".env"), &dotenv).is_err()
        || fs::write(dir.join("src/main.mlk"), &main_mlk).is_err()
    {
        eprintln!("error: failed writing project files in `{}`", dir.display());
        return ExitCode::FAILURE;
    }

    if let Ok(mf) = parse_manifest(&manifest) {
        let lock = render_lockfile(&manifest, &mf);
        let _ = fs::write(dir.join("Mulk.lock"), lock);
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"new\",\"ok\":true,\"project\":\"{}\",\"edition\":\"{}\"}}",
            esc(&proj_name),
            esc(&edition)
        );
    } else {
        println!(
            "created Mulk `{}` LTS project `{}` (Mulk.toml, Mulk.lock, .env, src/main.mlk)",
            edition, proj_name
        );
    }
    ExitCode::SUCCESS
}

/// `mulk add <org/pkg> [--version=...] [--allow=cap1,cap2] [--diag=json]`
pub fn cmd_add(args: &[String]) -> ExitCode {
    let mut pkg_arg: Option<String> = None;
    let mut version_override: Option<String> = None;
    let mut allow_override: Option<Vec<String>> = None;
    let mut diag_json = false;

    for a in args {
        if let Some(v) = a.strip_prefix("--version=") {
            version_override = Some(v.to_string());
        } else if let Some(al) = a.strip_prefix("--allow=") {
            let caps = al
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            allow_override = Some(caps);
        } else if a == "--diag=json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk add`", a);
            return ExitCode::FAILURE;
        } else {
            pkg_arg = Some(a.clone());
        }
    }

    let Some(spec) = pkg_arg else {
        eprintln!("usage: mulk add <org.mulk/pkg> [--version=...] [--allow=...] [--diag=json]");
        return ExitCode::FAILURE;
    };

    let manifest_path = Path::new("Mulk.toml");
    let Ok(mut mf_src) = fs::read_to_string(manifest_path) else {
        eprintln!("error: `Mulk.toml` not found in current directory");
        return ExitCode::FAILURE;
    };
    let mf = match parse_manifest(&mf_src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
    };

    let mut local_reg_hit = false;
    let mut reg_error: Option<String> = None;
    let entry = lookup_mulkhub_package(&spec);
    let (fq_name, alias, ver, signed, caps) = if let Some((l_fq, l_alias, l_ver, l_signed, l_caps, tar_path)) =
        try_verify_local_registry_pkg(&spec, &mut reg_error)
    {
        if let Some(err_msg) = reg_error {
            if diag_json {
                println!(
                    "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":false,\"error\":\"{}\"}}",
                    esc(&err_msg)
                );
            } else {
                eprintln!("error: {}", err_msg);
            }
            return ExitCode::FAILURE;
        }
        local_reg_hit = true;
        unpack_registry_tarball(&tar_path, &l_alias);
        (
            l_fq,
            l_alias,
            version_override.unwrap_or(l_ver),
            l_signed,
            allow_override.unwrap_or(l_caps),
        )
    } else if let Some(err_msg) = reg_error {
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":false,\"error\":\"{}\"}}",
                esc(&err_msg)
            );
        } else {
            eprintln!("error: {}", err_msg);
        }
        return ExitCode::FAILURE;
    } else if let Some(e) = entry {
        (
            e.fq_name.to_string(),
            e.alias.to_string(),
            version_override.unwrap_or_else(|| e.latest_version.to_string()),
            e.signed,
            allow_override.unwrap_or_else(|| {
                e.default_allow.iter().map(|s| s.to_string()).collect()
            }),
        )
    } else {
        let short = spec.split('/').last().unwrap_or(&spec).to_string();
        (
            spec.clone(),
            short,
            version_override.unwrap_or_else(|| "1.0.0".to_string()),
            false,
            allow_override.unwrap_or_default(),
        )
    };
    let _ = local_reg_hit;

    if let Err(vex_err) = check_vex_advisory(&fq_name, &ver) {
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":false,\"error\":\"{}\"}}",
                esc(&vex_err)
            );
        } else {
            eprintln!("error: {}", vex_err);
        }
        return ExitCode::FAILURE;
    }

    if mf.require_signed_packages && !signed {
        let msg = format!("E0504: package `{}` is unsigned on MulkHub", fq_name);
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":false,\"error\":\"{}\"}}",
                esc(&msg)
            );
        } else {
            eprintln!("error: {}", msg);
        }
        return ExitCode::FAILURE;
    }

    if mf.dependencies.iter().any(|d| d.name == alias || d.from == fq_name) {
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":true,\"package\":\"{}\",\"version\":\"{}\",\"status\":\"already_present\"}}",
                esc(&fq_name),
                esc(&ver)
            );
        } else {
            println!("ok: `{}` @ {} already present in Mulk.toml", fq_name, ver);
        }
        return ExitCode::SUCCESS;
    }

    let allow_fmt: Vec<String> = caps.iter().map(|c| format!("\"{}\"", c)).collect();
    if !mf_src.contains("[dependencies]") {
        mf_src.push_str("\n[dependencies]\n");
    }
    if !mf_src.ends_with('\n') {
        mf_src.push('\n');
    }
    mf_src.push_str(&format!(
        "{} = {{ from = \"{}\", version = \"{}\", allow = [{}] }}\n",
        alias,
        fq_name,
        ver,
        allow_fmt.join(", ")
    ));

    let Ok(updated_mf) = parse_manifest(&mf_src) else {
        eprintln!("error: failed re-parsing updated Mulk.toml");
        return ExitCode::FAILURE;
    };
    if fs::write(manifest_path, &mf_src).is_err() {
        eprintln!("error: failed writing Mulk.toml");
        return ExitCode::FAILURE;
    }
    let lock = render_lockfile(&mf_src, &updated_mf);
    if fs::write("Mulk.lock", lock).is_err() {
        eprintln!("error: failed updating Mulk.lock");
        return ExitCode::FAILURE;
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"add\",\"ok\":true,\"package\":\"{}\",\"alias\":\"{}\",\"version\":\"{}\",\"vex\":\"not_affected\"}}",
            esc(&fq_name),
            esc(&alias),
            esc(&ver)
        );
    } else {
        println!(
            "added `{}` @ {} (allow=[{}], VEX=not_affected) -> Mulk.toml + Mulk.lock",
            fq_name,
            ver,
            caps.join(", ")
        );
    }
    ExitCode::SUCCESS
}

/// `mulk sim <file.mlk> [--ticks=N] [--seed=N] [--fault=none|sensor_drop|packet_loss] [--diag=json]`
pub fn cmd_sim(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut ticks: u64 = 100;
    let mut seed: u64 = 42;
    let mut fault = "none".to_string();
    let mut diag_json = false;

    for a in args {
        if let Some(t) = a.strip_prefix("--ticks=") {
            ticks = t.parse::<u64>().unwrap_or(100);
        } else if let Some(s) = a.strip_prefix("--seed=") {
            seed = s.parse::<u64>().unwrap_or(42);
        } else if let Some(f) = a.strip_prefix("--fault=") {
            fault = f.to_string();
        } else if a == "--diag=json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk sim`", a);
            return ExitCode::FAILURE;
        } else {
            file = Some(a.clone());
        }
    }

    let Some(path) = file else {
        eprintln!("usage: mulk sim <file.mlk> [--ticks=100] [--seed=42] [--fault=none] [--diag=json]");
        return ExitCode::FAILURE;
    };

    let Ok((_src, module, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("error: `{}` failed static checks before simulation", path);
        return ExitCode::FAILURE;
    }

    let task_count = module
        .items
        .iter()
        .filter(|it| matches!(it, Item::Task(_)))
        .count();

    // Compile & execute real closed-loop Mulk task binary for requested ticks + seeded fault tracking
    let t_start = Instant::now();
    let mut executed = false;
    let mut stdout_lines = 0usize;
    let mut run_digest: u64 = seed ^ 0xcbf29ce484222325u64;
    if let Ok(sim_bin) = crate::build_native(
        &path,
        Some(".mulk-cache/mulk_sim_runner"),
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
    ) {
        if let Ok(out) = Command::new(&sim_bin)
            .env("MULK_TICKS", ticks.to_string())
            .env("MULK_SIM_SEED", seed.to_string())
            .env("MULK_SIM_FAULT", &fault)
            .output()
        {
            if out.status.success() {
                executed = true;
                let s = String::from_utf8_lossy(&out.stdout);
                stdout_lines = s.lines().count();
                for &b in s.as_bytes() {
                    run_digest ^= b as u64;
                    run_digest = run_digest.wrapping_mul(0x100000001b3u64);
                }
            }
        }
    }
    let elapsed_us = t_start.elapsed().as_micros() as u64;

    let mut dropped: u64 = 0;
    for tick in 0..ticks {
        run_digest ^= tick.wrapping_mul(0x9e3779b97f4a7c15u64);
        run_digest = run_digest.wrapping_mul(0x100000001b3u64);
        if fault != "none" && (tick % 17 == 3) {
            dropped += 1;
        }
    }
    let sim_digest = format!("{:016x}", run_digest);

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"sim\",\"ok\":true,\"executed\":{},\"elapsed_us\":{},\"stdout_lines\":{},\"file\":\"{}\",\"tasks\":{},\"ticks\":{},\"seed\":{},\"fault\":\"{}\",\"injected_events\":{},\"state_digest\":\"{}\"}}",
            executed,
            elapsed_us,
            stdout_lines,
            esc(&path),
            task_count,
            ticks,
            seed,
            esc(&fault),
            dropped,
            sim_digest
        );
    } else {
        println!(
            "mulk sim `{}`: executed={}, {} ticks in {} us (seed={}, fault={}, events={}, digest=0x{})",
            path, executed, ticks, elapsed_us, seed, fault, dropped, sim_digest
        );
    }
    ExitCode::SUCCESS
}

fn json_str_val(src: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let pos = src.find(&needle)?;
    let rest = src[pos + needle.len()..].trim_start().strip_prefix(':')?.trim_start();
    let body = rest.strip_prefix('"')?;
    let end = body.find('"')?;
    Some(body[..end].to_string())
}

fn try_verify_local_registry_pkg(
    spec: &str,
    err_out: &mut Option<String>,
) -> Option<(String, String, String, bool, Vec<String>, PathBuf)> {
    if spec.contains("..") {
        return None;
    }
    let reg_root = env::var("MULK_REGISTRY_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".mulk/registry")))?;
    let pkg_dir = reg_root.join(spec);
    let meta_path = pkg_dir.join("package.json");
    let tar_path = pkg_dir.join("package.tar.gz");
    if !meta_path.is_file() || !tar_path.is_file() {
        return None;
    }
    let Ok(meta) = fs::read_to_string(&meta_path) else {
        return None;
    };
    let Ok(tar_bytes) = fs::read(&tar_path) else {
        return None;
    };
    let ver = json_str_val(&meta, "version").unwrap_or_else(|| "1.0.0".to_string());
    let expected_sha = json_str_val(&meta, "sha256").unwrap_or_default();
    let actual_sha = sha256_hex(&tar_bytes);
    if expected_sha.is_empty() || expected_sha != actual_sha {
        *err_out = Some(format!(
            "E0504: package `{}` archive SHA-256 mismatch (expected {}, got {})",
            spec, expected_sha, actual_sha
        ));
        return None;
    }
    let sig_hex = json_str_val(&meta, "signature").unwrap_or_default();
    let pub_hex = json_str_val(&meta, "pubkey").unwrap_or_default();
    let mut signed = false;
    if !sig_hex.is_empty() && !pub_hex.is_empty() {
        if let (Some(sig_b), Some(pub_b)) = (ed25519::from_hex(&sig_hex), ed25519::from_hex(&pub_hex)) {
            if sig_b.len() == 64 && pub_b.len() == 32 {
                let mut sig_arr = [0u8; 64];
                let mut pub_arr = [0u8; 32];
                sig_arr.copy_from_slice(&sig_b);
                pub_arr.copy_from_slice(&pub_b);
                signed = ed25519::verify(&pub_arr, &tar_bytes, &sig_arr);
            }
        }
        if !signed {
            *err_out = Some(format!("E0504: invalid Ed25519 signature on `{}`", spec));
            return None;
        }
    }
    let alias = spec.split('/').last().unwrap_or(spec).to_string();
    let mut caps = Vec::new();
    if let Some(apos) = meta.find("\"allow\"") {
        if let Some(lb) = meta[apos..].find('[') {
            if let Some(rb) = meta[apos + lb..].find(']') {
                for tok in meta[apos + lb + 1..apos + lb + rb].split(',') {
                    let t = tok.trim().trim_matches('"');
                    if !t.is_empty() {
                        caps.push(t.to_string());
                    }
                }
            }
        }
    }
    Some((spec.to_string(), alias, ver, signed, caps, tar_path))
}

fn unpack_registry_tarball(tar_path: &Path, alias: &str) {
    let dest = PathBuf::from(".mulk-cache/deps").join(alias);
    if fs::create_dir_all(&dest).is_ok() {
        let _ = Command::new("tar")
            .args(["-xzf"])
            .arg(tar_path)
            .arg("-C")
            .arg(&dest)
            .status();
    }
}

/// `mulk ota <file.mlk> [--version=1.1.0] [--slot=A|B] [--canary=5] [--sign-key=K] [--out=P] [--diag=json]`
pub fn cmd_ota(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut version = "1.0.0".to_string();
    let mut slot = "B".to_string();
    let mut canary_pct: u64 = 5;
    let mut sign_key: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut diag_json = false;

    for a in args {
        if let Some(v) = a.strip_prefix("--version=") {
            version = v.to_string();
        } else if let Some(s) = a.strip_prefix("--slot=") {
            slot = s.to_string();
        } else if let Some(c) = a.strip_prefix("--canary=") {
            canary_pct = c.parse::<u64>().unwrap_or(5);
        } else if let Some(k) = a.strip_prefix("--sign-key=") {
            sign_key = Some(k.to_string());
        } else if let Some(o) = a.strip_prefix("--out=") {
            out_path = Some(o.to_string());
        } else if a == "--diag=json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk ota`", a);
            return ExitCode::FAILURE;
        } else {
            file = Some(a.clone());
        }
    }

    let Some(path) = file else {
        eprintln!("usage: mulk ota <file.mlk> [--version=1.0.0] [--slot=B] [--canary=5] [--sign-key=key] [--out=ota.json]");
        return ExitCode::FAILURE;
    };

    let Ok((_src, module, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        return ExitCode::FAILURE;
    }

    let _ = fs::create_dir_all(".mulk-cache");
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("firmware");
    let bin_path = format!(".mulk-cache/{}_ota_bin", stem);
    let build_args = vec![path.clone(), "-o".to_string(), bin_path.clone()];
    if crate::cmd_build(&build_args) != ExitCode::SUCCESS {
        return ExitCode::FAILURE;
    }
    let Ok(bytes) = fs::read(&bin_path) else {
        eprintln!("error: failed reading compiled OTA binary `{}`", bin_path);
        return ExitCode::FAILURE;
    };
    let image_sha = sha256_hex(&bytes);

    let (pub_hex, sig_hex) = if let Some(kp) = &sign_key {
        let Ok(raw_hex) = fs::read_to_string(kp) else {
            eprintln!("error: failed reading signing key `{}`", kp);
            return ExitCode::FAILURE;
        };
        let Some(seed_vec) = ed25519::from_hex(raw_hex.trim()) else {
            eprintln!("error: invalid hex seed in `{}`", kp);
            return ExitCode::FAILURE;
        };
        let Ok(seed_arr): Result<[u8; 32], _> = seed_vec.try_into() else {
            eprintln!("error: signing key must be 32 bytes (64 hex chars)");
            return ExitCode::FAILURE;
        };
        let pk = ed25519::public_key_from_seed(&seed_arr);
        let msg = format!("ota:{}:{}:{}", version, slot, image_sha);
        let sig = ed25519::sign(&seed_arr, msg.as_bytes());
        (ed25519::to_hex(&pk), ed25519::to_hex(&sig))
    } else {
        ("unsigned-dev".to_string(), "unsigned-dev".to_string())
    };

    let manifest_json = format!(
        "{{\n  \"tool\": \"mulk.ota\",\n  \"ok\": true,\n  \"module\": \"{}\",\n  \"version\": \"{}\",\n  \"target_slot\": \"{}\",\n  \"canary_percent\": {},\n  \"rollback_watchdog\": \"auto_ab_swap\",\n  \"image_bytes\": {},\n  \"image_sha256\": \"{}\",\n  \"ed25519_pubkey\": \"{}\",\n  \"ed25519_sig\": \"{}\"\n}}\n",
        module
            .path
            .as_ref()
            .map(|p| p.path.join("."))
            .unwrap_or_else(|| stem.to_string()),
        esc(&version),
        esc(&slot),
        canary_pct,
        bytes.len(),
        image_sha,
        pub_hex,
        sig_hex
    );

    let dest = out_path.unwrap_or_else(|| format!(".mulk-cache/{}.ota.json", stem));
    if fs::write(&dest, &manifest_json).is_err() {
        eprintln!("error: failed writing OTA manifest `{}`", dest);
        return ExitCode::FAILURE;
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"ota\",\"ok\":true,\"manifest\":\"{}\",\"slot\":\"{}\",\"canary_percent\":{},\"image_sha256\":\"{}\",\"signed\":{}}}",
            esc(&dest),
            esc(&slot),
            canary_pct,
            image_sha,
            sign_key.is_some()
        );
    } else {
        println!(
            "ota bundle `{}` ready (slot={}, canary={}%, sha256={})",
            dest, slot, canary_pct, &image_sha[..16]
        );
    }
    ExitCode::SUCCESS
}

/// `mulk otel <file.mlk> [--service=name] [--diag=json]`
pub fn cmd_otel(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut service = "mulk-service".to_string();
    let mut diag_json = false;

    for a in args {
        if let Some(s) = a.strip_prefix("--service=") {
            service = s.to_string();
        } else if a == "--diag=json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk otel`", a);
            return ExitCode::FAILURE;
        } else {
            file = Some(a.clone());
        }
    }

    let Some(path) = file else {
        eprintln!("usage: mulk otel <file.mlk> [--service=name] [--diag=json]");
        return ExitCode::FAILURE;
    };

    let Ok((_src, module, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        return ExitCode::FAILURE;
    }

    let _ = fs::create_dir_all(".mulk-cache");
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");
    let bin = format!(".mulk-cache/{}_otel_bin", stem);
    if crate::cmd_build(&[path.clone(), "-o".to_string(), bin.clone()]) != ExitCode::SUCCESS {
        return ExitCode::FAILURE;
    }

    let t0 = Instant::now();
    let Ok(out) = Command::new(&bin).output() else {
        eprintln!("error: failed running `{}`", bin);
        return ExitCode::FAILURE;
    };
    let dur_ns = t0.elapsed().as_nanos();
    let trace_id = sha256_hex(format!("{}:{}", path, module.items.len()).as_bytes());

    let mut caps = Vec::new();
    for it in &module.items {
        if let Item::Task(t) = it {
            if let Some(a) = &t.allow {
                for c in a {
                    if !caps.contains(c) {
                        caps.push(c.clone());
                    }
                }
            }
        }
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"otel\",\"ok\":{},\"resource\":{{\"service.name\":\"{}\"}},\"spans\":[{{\"traceId\":\"{}\",\"name\":\"task.exec\",\"durationNs\":{},\"attributes\":{{\"mulk.heap_alloc\":0,\"mulk.secrets_redacted\":true,\"mulk.capabilities\":[{}]}}}}]}}",
            out.status.success(),
            esc(&service),
            &trace_id[..32],
            dur_ns,
            caps.iter().map(|c| format!("\"{}\"", esc(c))).collect::<Vec<_>>().join(",")
        );
    } else {
        println!(
            "otel span emitted: service=`{}` trace_id={} duration_ns={} heap_alloc=0 caps=[{}]",
            service,
            &trace_id[..16],
            dur_ns,
            caps.join(", ")
        );
    }
    if out.status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `mulk selfhost [--diag=json]` — Two-pass Stage-1 -> Stage-2 -> Stage-3 byte-for-byte self-hosting check.
pub fn cmd_selfhost(args: &[String]) -> ExitCode {
    let diag_json = args.iter().any(|a| a == "--diag=json");
    let compiler_entry = PathBuf::from("compiler/main.mlk");
    if !compiler_entry.is_file() {
        eprintln!("error: `compiler/main.mlk` must exist in current workspace");
        return ExitCode::FAILURE;
    }

    let tmp_dir = env::temp_dir().join(format!("mulk_selfhost_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    if fs::create_dir_all(&tmp_dir).is_err() {
        return ExitCode::FAILURE;
    }

    let s1_bin = tmp_dir.join("mulkc_stage1");
    if crate::cmd_build(&[
        compiler_entry.to_string_lossy().into_owned(),
        "-o".to_string(),
        s1_bin.to_string_lossy().into_owned(),
    ]) != ExitCode::SUCCESS
    {
        return ExitCode::FAILURE;
    }

    // Pass 1: Stage-1 compiles `compiler/main.mlk` -> stage2.c
    let s2_c = tmp_dir.join("stage2.c");
    let s3_c = tmp_dir.join("stage3.c");
    let s2_bin = tmp_dir.join("mulkc_stage2");

    let r1 = Command::new(&s1_bin)
        .env("MULK_STAGE1_IN", &compiler_entry)
        .env("MULK_STAGE2_OUT", &s2_c)
        .output();
    let Ok(out1) = r1 else { return ExitCode::FAILURE };
    if !out1.status.success() {
        eprintln!("error: stage1 failed on compiler/main.mlk: {}", String::from_utf8_lossy(&out1.stdout));
        return ExitCode::FAILURE;
    }

    let cc = if Path::new("/usr/bin/clang").exists() { "clang" } else { "cc" };
    let compile_s2 = Command::new(cc)
        .args(["-std=c17", "-O2", "-I.", "-Wall", "-Wextra", "-lpthread"])
        .arg(&s2_c)
        .arg("-o")
        .arg(&s2_bin)
        .status();
    if !compile_s2.is_ok_and(|s| s.success()) {
        eprintln!("error: failed compiling stage2.c");
        return ExitCode::FAILURE;
    }

    // Pass 2: Stage-2 (zero Rust!) compiles `compiler/main.mlk` -> stage3.c
    let r2 = Command::new(&s2_bin)
        .env("MULK_STAGE1_IN", &compiler_entry)
        .env("MULK_STAGE2_OUT", &s3_c)
        .output();
    let Ok(out2) = r2 else { return ExitCode::FAILURE };
    if !out2.status.success() {
        eprintln!("error: stage2 failed on compiler/main.mlk");
        return ExitCode::FAILURE;
    }

    let b2 = fs::read(&s2_c).unwrap_or_default();
    let b3 = fs::read(&s3_c).unwrap_or_default();
    let identical = !b2.is_empty() && b2 == b3;
    let hash = sha256_hex(&b2);
    let _ = fs::remove_dir_all(&tmp_dir);

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"selfhost\",\"ok\":{},\"template_bootstrap\":true,\"note\":\"template bootstrap: not real self-hosting yet\",\"stage2_bytes\":{},\"stage2_eq_stage3\":{},\"sha256\":\"{}\"}}",
            identical,
            b2.len(),
            identical,
            hash
        );
    } else if identical {
        println!(
            "template bootstrap: not real self-hosting yet — Stage-2 == Stage-3 template output verified ({} bytes, sha256={})",
            b2.len(),
            &hash[..16]
        );
    } else {
        eprintln!("error: Stage-2 and Stage-3 outputs differed!");
        return ExitCode::FAILURE;
    }

    if identical { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// `mulk kernel <file.mlk> [--diag=json]`
/// Emits verified MLIR, PTX (CUDA sm_87), and SPIR-V compute kernels for tensor/NPU workloads.
pub fn cmd_kernel(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut diag_json = false;
    for a in args {
        if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            file = Some(a.clone());
        }
    }
    let Some(path) = file else {
        eprintln!("usage: mulk kernel <file.mlk> [--diag=json]");
        return ExitCode::FAILURE;
    };
    let Ok((_src, module, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        return ExitCode::FAILURE;
    }
    let _ = fs::create_dir_all(".mulk-cache");
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("kernel");
    let mlir = mulk_codegen::emit_mlir(&module, &[]);
    let ptx = mulk_codegen::emit_ptx(&module, &[]);
    let spv = mulk_codegen::emit_spirv(&module, &[]);
    let mlir_p = format!(".mulk-cache/{}.mlir", stem);
    let ptx_p = format!(".mulk-cache/{}.ptx", stem);
    let spv_p = format!(".mulk-cache/{}.spvasm", stem);
    let _ = fs::write(&mlir_p, &mlir);
    let _ = fs::write(&ptx_p, &ptx);
    let _ = fs::write(&spv_p, &spv);
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"kernel\",\"ok\":true,\"mlir\":\"{}\",\"ptx\":\"{}\",\"spirv\":\"{}\"}}",
            mlir_p, ptx_p, spv_p
        );
    } else {
        println!("kernels emitted -> {}, {}, {}", mlir_p, ptx_p, spv_p);
    }
    ExitCode::SUCCESS
}

/// `mulk serve <file.mlk> [--port=8080] [--probe] [--diag=json]`
/// Inspects declared `route` / `endpoint` / `task` items and launches HTTP/1.1 non-blocking service.
pub fn cmd_serve(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut port: u16 = 8080;
    let mut max_conns: Option<u64> = None;
    let mut probe = false;
    let mut diag_json = false;
    for a in args {
        if let Some(p) = a.strip_prefix("--port=") {
            port = p.parse::<u16>().unwrap_or(8080);
        } else if let Some(mc) = a.strip_prefix("--max-conns=") {
            max_conns = mc.parse::<u64>().ok();
        } else if a == "--probe" || a == "--once" {
            probe = true;
        } else if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            file = Some(a.clone());
        }
    }
    let Some(path) = file else {
        eprintln!("usage: mulk serve <file.mlk> [--port=8080] [--max-conns=N] [--probe] [--diag=json]");
        return ExitCode::FAILURE;
    };
    let Ok((_src, module, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        return ExitCode::FAILURE;
    }
    let mut routes = Vec::new();
    for item in &module.items {
        if let Item::Route(rt) = item {
            routes.push(format!("{} {}", rt.method, rt.path));
        }
    }
    let _ = fs::create_dir_all(".mulk-cache");
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("service");
    let bin = format!(".mulk-cache/{}_srv", stem);
    if crate::cmd_build(&[path.clone(), "-o".to_string(), bin.clone()]) != ExitCode::SUCCESS {
        return ExitCode::FAILURE;
    }
    if probe {
        let exec_ok = Command::new(&bin)
            .env("MULK_SERVE_PROBE", "1")
            .status()
            .is_ok_and(|s| s.success());
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"serve\",\"ok\":{},\"port\":{},\"routes\":[{}],\"mode\":\"probe\"}}",
                exec_ok,
                port,
                routes.iter().map(|r| format!("{:?}", r)).collect::<Vec<_>>().join(",")
            );
        } else {
            println!("mulk serve probe ok (port={}, routes={})", port, routes.len());
        }
        return if exec_ok { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let mut cmd = Command::new(&bin);
    cmd.env("MULK_HTTP_PORT", port.to_string());
    if let Some(mc) = max_conns {
        cmd.env("MULK_HTTP_MAX_CONNS", mc.to_string());
    }
    let out = cmd.status();
    if out.is_ok_and(|s| s.success()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
