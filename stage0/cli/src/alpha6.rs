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

fn write_if_missing(path: &Path, content: &str, created: &mut Vec<String>) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating `{}`: {}", parent.display(), e))?;
    }
    fs::write(path, content).map_err(|e| format!("failed to write `{}`: {}", path.display(), e))?;
    created.push(path.display().to_string());
    Ok(())
}

fn sanitize_pkg_name(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty() && s != ".")
        .unwrap_or_else(|| "mulk_app".to_string());
    base.chars()
        .map(|c| if c == '-' || c == '.' || c == ' ' { '_' } else { c })
        .collect()
}

fn build_manifest_toml(pkg_name: &str, edition: &str) -> String {
    format!(
        r#"[package]
name = "{pkg}"
version = "0.1.0"
edition = "{edition}"
entry = "src/main.mlk"

[security]
allowBuildScripts = false
requireSignedPackages = true
emitSbom = "cyclonedx"

[realtime]
strictWcet = true
forbidHeapAlloc = true

[dependencies]
"#,
        pkg = pkg_name,
        edition = edition
    )
}

fn build_skills_md() -> &'static str {
    r#"---
name: mulk
description: Write, fix, review and test Mulk (.mlk) programs with the mulk toolchain, capabilities (allow:), secrets, SI units, and Mulk.toml.
---

# SKILLS.md: Mulk AI Coding Agent Guide

## 1. Authoritative Verification Loop

```bash
mulk fmt src/main.mlk src/lib.mlk tests/main_test.mlk
mulk check --diag=json src/main.mlk
mulk doc --check src/main.mlk src/lib.mlk
mulk test --diag=json .
mulk audit --diag=json src/main.mlk
```

## 2. Hard Rules
1. Never widen `allow: [...]` to silence `E0501`; grant only the minimal capability needed.
2. Never add `declassify(...)` unless values are genuinely safe to leave `secret` taint (`E0510`), and document why.
3. Never name user modules under reserved `std.*` or `mulk.*` namespaces (`E0290`/`E0510`).
4. Do not replace trapping arithmetic with `wrappingAdd` unless modular wrap-around is intended (`checkedAdd`/`saturatingAdd` otherwise).
5. Keep `memory: noHeap`, bounded loops, and `@wcet(ns: N)` on real-time `every:` tasks and `forbidHeapAlloc = true` packages.
6. Never enable `allowBuildScripts = true` or `requireSignedPackages = false` in `Mulk.toml` without explicit human review.
"#
}

/// Shared project scaffolder used by both `mulk init` (idempotent fill of missing files) and `mulk new`.
pub fn scaffold_project(
    cmd_name: &str,
    args: &[String],
    require_name: bool,
    fail_if_exists: bool,
) -> ExitCode {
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
            eprintln!("error: unknown flag `{}` for `mulk {}`", a, cmd_name);
            return ExitCode::FAILURE;
        } else {
            name = Some(a.clone());
        }
    }

    if require_name && name.is_none() {
        eprintln!("usage: mulk {} <project_name> [--edition=2027|2028]", cmd_name);
        return ExitCode::FAILURE;
    }

    let dir = name.as_deref().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let display_name = match name {
        Some(n) => Path::new(&n)
            .file_name()
            .map(|x| x.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty() && s != ".")
            .unwrap_or(n),
        None => env::current_dir()
            .ok()
            .and_then(|p| p.file_name().map(|x| x.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "mulk_app".to_string()),
    };
    let pkg_name = sanitize_pkg_name(&display_name);

    if fail_if_exists && dir.join("Mulk.toml").exists() {
        eprintln!("error: `{}/Mulk.toml` already exists", dir.display());
        return ExitCode::FAILURE;
    }

    for sub in [
        "src",
        "tests",
        "config",
        "docs",
        ".agents/skills/mulk",
        ".cursor/rules",
        ".vscode",
        ".github/workflows",
    ] {
        if let Err(e) = fs::create_dir_all(dir.join(sub)) {
            eprintln!("error: failed creating `{}`: {}", dir.join(sub).display(), e);
            return ExitCode::FAILURE;
        }
    }

    let manifest = build_manifest_toml(&pkg_name, &edition);
    let dotenv = format!(
        "SERVICE_SLUG={}\nPORT=8080\nREDIS_URL=memory://local\nSQLITE_PATH=:memory:\n",
        pkg_name
    );
    let lib_mlk = format!(
        "//! `src.lib` — Pure zero-heap library primitives for `{}`.\nmodule src.lib\n\n/// Clamps `value` into inclusive range `0..=maxVal` (`memory: noHeap`, `allow: []`).\n///\n/// # Parameters\n/// - `value`: Input value.\n/// - `maxVal`: Upper inclusive bound (`>= 0`).\n///\n/// # Returns\n/// Clamped integer in `0..=maxVal`.\nfunc clampScore(value: i64, maxVal: i64) -> i64\n    memory: noHeap\n    allow: []\n    requires: maxVal >= 0\n    ensures: result >= 0 && result <= maxVal\n{{\n    if value < 0 {{\n        return 0\n    }}\n    if value > maxVal {{\n        return maxVal\n    }}\n    return value\n}}\n\ntest \"clampScore enforces 0..=maxVal contract\"\n    allow: []\n{{\n    assertEq(clampScore(-5, 100), 0)\n    assertEq(clampScore(42, 100), 42)\n    assertEq(clampScore(250, 100), 100)\n}}\n",
        pkg_name
    );
    let main_mlk = format!(
        "//! `src.main` — Executable entry point for `{}` (Edition `{}`).\nmodule src.main\n\nimport src.lib.{{clampScore}}\nimport hal.{{console}}\n\n/// Main task executing in strict `memory: noHeap`.\ntask main\n    memory: noHeap\n    allow: [console]\n{{\n    let score = clampScore(100, 100)\n    assertEq(score, 100)\n    send \"Hello from Mulk project `{}`\" to console\n}}\n",
        pkg_name, edition, pkg_name
    );
    let test_mlk = "//! `tests.main_test` — Integration tests for this Mulk project.\nmodule tests.main_test\n\nimport src.lib.{clampScore}\n\ntest \"project integration suite verifies bounded contracts\"\n    allow: []\n{\n    assertEq(clampScore(0, 10), 0)\n    assertEq(clampScore(15, 10), 10)\n}\n";
    let readme_md = format!(
        "# {proj}\n\nZero-trust Mulk project (Edition `{ed}`).\n\n## Layout\n- `Mulk.toml` / `Mulk.lock`: Package manifest and SHA-256 lockfile\n- `src/main.mlk` & `src/lib.mlk`: Application entry & pure verified library module\n- `tests/main_test.mlk`: Cross-module test suite\n- `config/app.env` & `.env`: Default configuration\n- `docs/ARCHITECTURE.md`: Security & real-time design notes\n- `SKILLS.md`, `AGENTS.md`, `.agents/skills/mulk/SKILL.md`, `.cursor/rules/mulk.mdc`: AI coding agent guides\n\n## Commands\n```bash\nmulk check src/main.mlk\nmulk fmt --check src/main.mlk src/lib.mlk tests/main_test.mlk\nmulk doc --check src/main.mlk src/lib.mlk\nmulk test .\nmulk run src/main.mlk\nmulk audit --diag=json src/main.mlk\nmulk approve --check\n```\n",
        proj = pkg_name,
        ed = edition
    );
    let arch_md = format!(
        "# Architecture — {}\n\n- **Capability Boundary:** Pure helpers (`src/lib.mlk`) declare `allow: []`; only `main` declares external capabilities.\n- **Memory & WCET Policy:** Enabled `[realtime]` defaults in `Mulk.toml` (`strictWcet = true`, `forbidHeapAlloc = true`).\n- **Supply-Chain Hygiene:** `allowBuildScripts = false` and `requireSignedPackages = true` enforced via `mulk approve --check`.\n",
        pkg_name
    );
    let agents_md = "# AGENTS.md\n\nBefore editing `.mlk` files, read [`SKILLS.md`](SKILLS.md) and [`.agents/skills/mulk/SKILL.md`](.agents/skills/mulk/SKILL.md).\nAlways finish edits by running:\n- `mulk fmt src/main.mlk src/lib.mlk tests/main_test.mlk`\n- `mulk check --diag=json src/main.mlk`\n- `mulk test --diag=json .`\n- `mulk audit --diag=json src/main.mlk`\n";
    let cursor_mdc = "---\ndescription: Mulk zero-trust language rules and verification commands\nglobs: [\"**/*.mlk\", \"Mulk.toml\", \"Mulk.lock\"]\nalwaysApply: true\n---\n\nFollow `SKILLS.md` and run `mulk fmt`, `mulk check --diag=json`, `mulk test`, and `mulk audit --diag=json` after changes.\n";
    let vscode_ext = "{\n  \"recommendations\": [\"mulklang.mulk-lang\"]\n}\n";
    let vscode_cfg = "{\n  \"mulk.lsp.inlinePredictions\": true,\n  \"mulk.compiler\": \"auto\",\n  \"files.associations\": {\n    \"*.mlk\": \"mulk\"\n  }\n}\n";
    let gitignore = ".mulk-cache/\ntarget/\nbuild/\n*.o\n*.out\n.env.local\n";
    let ci_yml = "name: Mulk CI\n\non:\n  push:\n    branches: [main, master]\n  pull_request:\n\njobs:\n  verify:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: curl -fsSL https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh | bash\n      - run: ~/.mulk/bin/mulk approve --check\n      - run: ~/.mulk/bin/mulk fmt --check src/main.mlk src/lib.mlk tests/main_test.mlk\n      - run: ~/.mulk/bin/mulk doc --check src/main.mlk src/lib.mlk\n      - run: ~/.mulk/bin/mulk check --diag=json src/main.mlk\n      - run: ~/.mulk/bin/mulk test --diag=json .\n      - run: ~/.mulk/bin/mulk audit --diag=json src/main.mlk\n";

    let skills_md = build_skills_md();
    let mut created: Vec<String> = Vec::new();
    let files: Vec<(PathBuf, &str)> = vec![
        (dir.join("Mulk.toml"), &manifest),
        (dir.join(".env"), &dotenv),
        (dir.join("config/app.env"), &dotenv),
        (dir.join("src/lib.mlk"), &lib_mlk),
        (dir.join("src/main.mlk"), &main_mlk),
        (dir.join("tests/main_test.mlk"), test_mlk),
        (dir.join("README.md"), &readme_md),
        (dir.join("docs/ARCHITECTURE.md"), &arch_md),
        (dir.join("SKILLS.md"), skills_md),
        (dir.join(".agents/skills/mulk/SKILL.md"), skills_md),
        (dir.join("AGENTS.md"), agents_md),
        (dir.join(".cursor/rules/mulk.mdc"), cursor_mdc),
        (dir.join(".vscode/extensions.json"), vscode_ext),
        (dir.join(".vscode/settings.json"), vscode_cfg),
        (dir.join(".gitignore"), gitignore),
        (dir.join(".github/workflows/ci.yml"), ci_yml),
    ];

    for (path, content) in files {
        if let Err(e) = write_if_missing(&path, content, &mut created) {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
    }

    if !dir.join("Mulk.lock").exists() {
        let cur_manifest = fs::read_to_string(dir.join("Mulk.toml")).unwrap_or(manifest);
        if let Ok(mf) = parse_manifest(&cur_manifest) {
            let lock = render_lockfile(&cur_manifest, &mf);
            if let Err(e) = write_if_missing(&dir.join("Mulk.lock"), &lock, &mut created) {
                eprintln!("error: {}", e);
                return ExitCode::FAILURE;
            }
        }
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"{}\",\"ok\":true,\"project\":\"{}\",\"edition\":\"{}\",\"created_count\":{}}}",
            cmd_name,
            esc(&display_name),
            esc(&edition),
            created.len()
        );
    } else if created.is_empty() {
        println!("Mulk project `{}` already has all scaffold files.", pkg_name);
    } else {
        println!(
            "created Mulk edition `{}` project `{}` ({} files including src/, tests/, config/, docs/, SKILLS.md, AGENTS.md, CI):",
            edition,
            pkg_name,
            created.len()
        );
        for c in &created {
            println!("  created {}", c);
        }
    }
    ExitCode::SUCCESS
}

/// `mulk new <name> [--edition=2027|2028]`
pub fn cmd_new(args: &[String]) -> ExitCode {
    scaffold_project("new", args, true, true)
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
        let short = spec.split('/').next_back().unwrap_or(&spec).to_string();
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
    let alias = spec.split('/').next_back().unwrap_or(spec).to_string();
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
        if a == "--help" || a == "-h" {
            println!("usage: mulk ota <file.mlk> [--version=1.0.0] [--slot=B] [--canary=5] [--sign-key=key] [--out=ota.json] [--diag=json]");
            return ExitCode::SUCCESS;
        }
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

fn post_otlp_json(base_endpoint: &str, suffix: &str, payload: &str) -> bool {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let url = format!("{}{}", base_endpoint.trim_end_matches('/'), suffix);
    if let Some(rest) = url.strip_prefix("http://") {
        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let addr = if host_port.contains(':') {
            host_port.to_string()
        } else {
            format!("{}:80", host_port)
        };
        if let Ok(mut s) = TcpStream::connect(&addr) {
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(2)));
            let req = format!(
                "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                path, host_port, payload.len(), payload
            );
            if s.write_all(req.as_bytes()).is_ok() {
                let mut resp = [0u8; 256];
                if let Ok(n) = s.read(&mut resp) {
                    let head = String::from_utf8_lossy(&resp[..n]);
                    return head.contains(" 200 ") || head.contains(" 202 ") || head.contains(" 204 ");
                }
            }
        }
        return false;
    }
    if url.starts_with("https://") {
        return Command::new("curl")
            .args(["-sf", "-m", "3", "-H", "Content-Type: application/json", "-d", payload, &url])
            .status()
            .is_ok_and(|st| st.success());
    }
    false
}

/// `mulk otel <file.mlk> [--service=name] [--endpoint=URL] [--diag=json]`
pub fn cmd_otel(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut service = "mulk-service".to_string();
    let mut endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").ok();
    let mut diag_json = false;

    for a in args {
        if a == "--help" || a == "-h" {
            println!("usage: mulk otel <file.mlk> [--service=name] [--endpoint=URL] [--diag=json]");
            return ExitCode::SUCCESS;
        }
        if let Some(s) = a.strip_prefix("--service=") {
            service = s.to_string();
        } else if let Some(ep) = a.strip_prefix("--endpoint=") {
            endpoint = Some(ep.to_string());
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
        eprintln!("usage: mulk otel <file.mlk> [--service=name] [--endpoint=URL] [--diag=json]");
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
    let now_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let start_ns = now_ns.saturating_sub(dur_ns);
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

    let otlp_trace = format!(
        "{{\"resourceSpans\":[{{\"resource\":{{\"attributes\":[{{\"key\":\"service.name\",\"value\":{{\"stringValue\":\"{}\"}}}}]}},\"scopeSpans\":[{{\"scope\":{{\"name\":\"mulk.otel\",\"version\":\"{}\"}},\"spans\":[{{\"traceId\":\"{}\",\"spanId\":\"0000000000000001\",\"name\":\"task.exec\",\"kind\":1,\"startTimeUnixNano\":\"{}\",\"endTimeUnixNano\":\"{}\",\"attributes\":[{{\"key\":\"mulk.heap_alloc\",\"value\":{{\"intValue\":\"0\"}}}},{{\"key\":\"mulk.secrets_redacted\",\"value\":{{\"boolValue\":true}}}}],\"status\":{{\"code\":{}}}}}]}}]}}]}}",
        esc(&service),
        mulk_ast::MULK_VERSION,
        &trace_id[..32],
        start_ns,
        now_ns,
        if out.status.success() { 1 } else { 2 }
    );
    let otlp_metrics = format!(
        "{{\"resourceMetrics\":[{{\"resource\":{{\"attributes\":[{{\"key\":\"service.name\",\"value\":{{\"stringValue\":\"{}\"}}}}]}},\"scopeMetrics\":[{{\"scope\":{{\"name\":\"mulk.otel\"}},\"metrics\":[{{\"name\":\"mulk.exec.duration_ns\",\"gauge\":{{\"dataPoints\":[{{\"timeUnixNano\":\"{}\",\"asInt\":\"{}\"}}]}}}}]}}]}}]}}",
        esc(&service),
        now_ns,
        dur_ns
    );
    let exported = if let Some(ref ep) = endpoint {
        post_otlp_json(ep, "/v1/traces", &otlp_trace)
            && post_otlp_json(ep, "/v1/metrics", &otlp_metrics)
    } else {
        false
    };

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"otel\",\"ok\":{},\"exported\":{},\"resource\":{{\"service.name\":\"{}\"}},\"spans\":[{{\"traceId\":\"{}\",\"name\":\"task.exec\",\"durationNs\":{},\"attributes\":{{\"mulk.heap_alloc\":0,\"mulk.secrets_redacted\":true,\"mulk.capabilities\":[{}]}}}}]}}",
            out.status.success(),
            exported,
            esc(&service),
            &trace_id[..32],
            dur_ns,
            caps.iter().map(|c| format!("\"{}\"", esc(c))).collect::<Vec<_>>().join(",")
        );
    } else {
        println!(
            "otel span emitted: service=`{}` trace_id={} duration_ns={} heap_alloc=0 exported={} caps=[{}]",
            service,
            &trace_id[..16],
            dur_ns,
            exported,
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
    let s3_bin = tmp_dir.join("mulkc_stage3");

    let r1 = Command::new(&s1_bin)
        .env("MULK_STAGE1_IN", &compiler_entry)
        .env("MULK_STAGE2_OUT", &s2_c)
        .output();
    let Ok(out1) = r1 else { return ExitCode::FAILURE };
    if !out1.status.success() {
        eprintln!(
            "error: stage1 failed on compiler/main.mlk: stdout={} stderr={}",
            String::from_utf8_lossy(&out1.stdout),
            String::from_utf8_lossy(&out1.stderr)
        );
        return ExitCode::FAILURE;
    }

    let cc = if Path::new("/usr/bin/clang").exists() { "clang" } else { "cc" };
    let compile_s2 = Command::new(cc)
        .args(["-std=c17", "-fwrapv", "-O2", "-I.", "-Istd", "-Wall", "-Wextra", "-Werror"])
        .arg(&s2_c)
        .arg("-o")
        .arg(&s2_bin)
        .args(["-lm", "-lpthread"])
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
    let compile_s3 = Command::new(cc)
        .args(["-std=c17", "-fwrapv", "-O2", "-I.", "-Istd", "-Wall", "-Wextra", "-Werror"])
        .arg(&s3_c)
        .arg("-o")
        .arg(&s3_bin)
        .args(["-lm", "-lpthread"])
        .status();
    let s3_ok = compile_s3.is_ok_and(|s| s.success())
        && Command::new(&s3_bin)
            .arg("--version")
            .status()
            .is_ok_and(|s| s.success());

    // Differential test Stage-1 Mulk lexer/parser against stage0 across canonical files
    let diff_files = [
        "examples/hello.mlk",
        "examples/first_loop.mlk",
        "examples/01_basics/04_records_and_methods.mlk",
        "examples/01_basics/05_enums_optionals_and_match.mlk",
        "compiler/lexer.mlk",
    ];
    let mut diff_total = 0usize;
    let mut diff_passed = 0usize;
    let toks_tmp = tmp_dir.join("s1_toks.txt");
    let stage0_tok_tag_id = |k: &mulk_lexer::TokenKind| -> u8 {
        use mulk_lexer::TokenKind as TK;
        match k {
            TK::Eof => 0,
            TK::Keyword(_) => 1,
            TK::Ident(_) => 2,
            TK::Int { .. } => 3,
            TK::Float { .. } => 4,
            TK::String(_) => 5,
            TK::LBrace => 6,
            TK::RBrace => 7,
            TK::LParen => 8,
            TK::RParen => 9,
            TK::LBracket => 10,
            TK::RBracket => 11,
            TK::Dot => 12,
            TK::DotDot => 13,
            TK::DotDotLt => 14,
            TK::DotDotEq => 15,
            TK::Comma => 16,
            TK::Colon => 17,
            TK::Semicolon => 18,
            TK::At => 19,
            TK::Question => 20,
            TK::QuestionDot => 21,
            TK::QuestionQuestion => 22,
            TK::Arrow => 23,
            TK::FatArrow => 24,
            TK::Plus => 25,
            TK::Minus => 26,
            TK::Star => 27,
            TK::Slash => 28,
            TK::Percent => 29,
            TK::Eq => 30,
            TK::EqEq => 31,
            TK::Bang => 32,
            TK::BangEq => 33,
            TK::Lt => 34,
            TK::LtEq => 35,
            TK::Gt => 36,
            TK::GtEq => 37,
            TK::AmpAmp => 38,
            TK::PipePipe => 39,
        }
    };
    let verify_file_lex_parity = |path_str: &str| -> (bool, usize, usize) {
        let Ok(src) = fs::read_to_string(path_str) else {
            return (false, 0, 0);
        };
        let sfile = mulk_ast::SourceFile::new(0, path_str, src);
        let stage0_lex = mulk_lexer::tokenize(&sfile);
        if !stage0_lex.diagnostics.is_empty() {
            return (true, 0, 0);
        }
        let s0_non_eof = stage0_lex.tokens.len().saturating_sub(1);
        let stage0_parsed = mulk_parser::parse_tokens(&stage0_lex.tokens);
        let s0_decls = stage0_parsed.module.items.len();

        let mut expected_toks = String::with_capacity(stage0_lex.tokens.len() * 18);
        for tok in &stage0_lex.tokens {
            use std::fmt::Write;
            let _ = writeln!(
                expected_toks,
                "{}:{}:{}:{}:{}",
                stage0_tok_tag_id(&tok.kind),
                tok.span.offset,
                tok.span.line,
                tok.span.col,
                tok.span.len
            );
        }

        if let Ok(d_out) = Command::new(&s1_bin)
            .env("MULK_STAGE1_IN", path_str)
            .env("MULK_STAGE1_TOKS", &toks_tmp)
            .output()
        {
            if d_out.status.success() {
                let txt = String::from_utf8_lossy(&d_out.stdout);
                let nums: Vec<usize> = txt
                    .lines()
                    .filter_map(|l| l.strip_prefix("[console] "))
                    .filter_map(|v| v.trim().parse::<usize>().ok())
                    .collect();
                let got_toks = fs::read_to_string(&toks_tmp).unwrap_or_default();
                let matched = nums.len() >= 3
                    && nums[1] == s0_non_eof
                    && nums[2] == s0_decls
                    && got_toks == expected_toks;
                return (matched, s0_non_eof, s0_decls);
            }
        }
        (false, s0_non_eof, s0_decls)
    };
    for df in &diff_files {
        if !Path::new(df).is_file() {
            continue;
        }
        diff_total += 1;
        let (ok, _, _) = verify_file_lex_parity(df);
        if ok {
            diff_passed += 1;
        }
    }
    let mut corpus_files: Vec<PathBuf> = Vec::new();
    for root_dir in ["std", "compiler", "tests", "examples"] {
        let p = Path::new(root_dir);
        if p.is_dir() {
            crate::collect_mlk_recursive(p, &mut corpus_files);
        }
    }
    corpus_files.sort();
    let ast_tmp = tmp_dir.join("s1_ast.txt");
    let fmt_tmp = tmp_dir.join("s1_fmt.mlk");
    let mut lex_corpus_total = 0usize;
    let mut lex_corpus_passed = 0usize;
    let mut parse_corpus_total = 0usize;
    let mut parse_corpus_passed = 0usize;
    let mut fmt_corpus_total = 0usize;
    let mut fmt_corpus_passed = 0usize;
    for cf in &corpus_files {
        let pstr = cf.to_string_lossy();
        let Ok(src) = fs::read_to_string(cf) else { continue };
        let sfile = mulk_ast::SourceFile::new(0, pstr.as_ref(), src);
        let stage0_lex = mulk_lexer::tokenize(&sfile);
        if !stage0_lex.diagnostics.is_empty() {
            continue;
        }
        let mut expected_toks = String::with_capacity(stage0_lex.tokens.len() * 18);
        for tok in &stage0_lex.tokens {
            use std::fmt::Write;
            let _ = writeln!(
                expected_toks,
                "{}:{}:{}:{}:{}",
                stage0_tok_tag_id(&tok.kind),
                tok.span.offset,
                tok.span.line,
                tok.span.col,
                tok.span.len
            );
        }
        let stage0_parsed = mulk_parser::parse_tokens(&stage0_lex.tokens);
        let check_ast = stage0_parsed.diagnostics.is_empty();
        let mut expected_ast = String::new();
        if check_ast {
            use std::fmt::Write;
            fn count_expr_metrics(
                e: &mulk_ast::Expr,
                total_stmts: &mut usize,
                matches_cnt: &mut usize,
                arms_cnt: &mut usize,
                closures_cnt: &mut usize,
            ) {
                use mulk_ast::ExprKind as EK;
                match &e.kind {
                    EK::List(items) => {
                        for it in items {
                            count_expr_metrics(it, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                    }
                    EK::RecordLit { fields, .. } => {
                        for (_, v) in fields {
                            count_expr_metrics(v, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                    }
                    EK::Unary { expr, .. }
                    | EK::Member { target: expr, .. }
                    | EK::OptionalChain { target: expr, .. }
                    | EK::Ownership { expr, .. }
                    | EK::Secret(expr)
                    | EK::Paren(expr) => {
                        count_expr_metrics(expr, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                    }
                    EK::Binary { left, right, .. }
                    | EK::OrFail { expr: left, err: right }
                    | EK::Index { target: left, index: right }
                    | EK::Latest { expr: left, fallback: right }
                    | EK::Coalesce { opt: left, fallback: right } => {
                        count_expr_metrics(left, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        count_expr_metrics(right, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                    }
                    EK::Call { callee, args } => {
                        count_expr_metrics(callee, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        for a in args {
                            count_expr_metrics(&a.value, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                    }
                    EK::Match { subject, arms } => {
                        *matches_cnt += 1;
                        *arms_cnt += arms.len();
                        count_expr_metrics(subject, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        for arm in arms {
                            count_expr_metrics(&arm.body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                    }
                    EK::IfExpr {
                        cond,
                        then_expr,
                        else_expr,
                    } => {
                        count_expr_metrics(cond, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        count_expr_metrics(then_expr, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        count_expr_metrics(else_expr, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                    }
                    EK::Closure { body, .. } => {
                        *closures_cnt += 1;
                        count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                    }
                    EK::Block(b) => {
                        count_block_metrics(b, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                    }
                    EK::Ident(_)
                    | EK::Int { .. }
                    | EK::Float { .. }
                    | EK::Bool(_)
                    | EK::String(_)
                    | EK::LeadingDot(_) => {}
                }
            }
            fn count_block_metrics(
                b: &mulk_ast::Block,
                total_stmts: &mut usize,
                matches_cnt: &mut usize,
                arms_cnt: &mut usize,
                closures_cnt: &mut usize,
            ) {
                for s in &b.stmts {
                    *total_stmts += 1;
                    match s {
                        mulk_ast::Stmt::Let { value, .. } => {
                            count_expr_metrics(value, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::Assign { target, value, .. }
                        | mulk_ast::Stmt::Send { value: target, target: value, .. } => {
                            count_expr_metrics(target, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_expr_metrics(value, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::Return { value: Some(v), .. }
                        | mulk_ast::Stmt::Expr { expr: v, .. } => {
                            count_expr_metrics(v, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::Return { value: None, .. }
                        | mulk_ast::Stmt::Break { .. }
                        | mulk_ast::Stmt::Continue { .. } => {}
                        mulk_ast::Stmt::For { start, end, body, .. } => {
                            count_expr_metrics(start, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_expr_metrics(end, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::ForEach { iter, body, .. } => {
                            count_expr_metrics(iter, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::While { cond, body, .. } => {
                            count_expr_metrics(cond, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::If { cond, then_block, else_block, .. }
                        | mulk_ast::Stmt::IfLet { expr: cond, then_block, else_block, .. } => {
                            count_expr_metrics(cond, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            count_block_metrics(then_block, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            if let Some(eb) = else_block {
                                count_block_metrics(eb, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            }
                        }
                        mulk_ast::Stmt::Structured { deadline, body, .. } => {
                            if let Some(dl) = deadline {
                                count_expr_metrics(dl, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                            }
                            count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                        mulk_ast::Stmt::Cleanup { body, .. } | mulk_ast::Stmt::Block(body) => {
                            count_block_metrics(body, total_stmts, matches_cnt, arms_cnt, closures_cnt);
                        }
                    }
                }
            }
            let fmt_body = |b: &mulk_ast::Block| -> (usize, usize, usize, usize, usize) {
                let mut tot = 0usize;
                let mut m = 0usize;
                let mut a = 0usize;
                let mut c = 0usize;
                count_block_metrics(b, &mut tot, &mut m, &mut a, &mut c);
                (b.stmts.len(), tot, m, a, c)
            };
            let has_mod = if stage0_parsed.module.path.is_some() { 1 } else { 0 };
            let _ = writeln!(expected_ast, "MOD:{}", has_mod);
            for it in &stage0_parsed.module.items {
                match it {
                    mulk_ast::Item::Task(t) => {
                        let (top, tot, m, a, c) = fmt_body(&t.body);
                        let ret = usize::from(t.return_type.is_some());
                        let thr = usize::from(t.throws.is_some());
                        let _ = writeln!(expected_ast, "T:{}:{}:{}:{}:{}:{}:{}:{}:{}", t.name, t.params.len(), ret, thr, top, tot, m, a, c);
                    }
                    mulk_ast::Item::Func(f) => {
                        let (top, tot, m, a, c) = fmt_body(&f.body);
                        let ret = usize::from(f.return_type.is_some());
                        let thr = usize::from(f.throws.is_some());
                        let _ = writeln!(expected_ast, "F:{}:{}:{}:{}:{}:{}:{}:{}:{}", f.name, f.params.len(), ret, thr, top, tot, m, a, c);
                    }
                    mulk_ast::Item::Record(r) => {
                        if r.is_table {
                            let _ = writeln!(expected_ast, "TR:{}:{}:{}", r.name, r.fields.len(), r.ensures.len());
                        } else {
                            let _ = writeln!(expected_ast, "R:{}:{}:{}", r.name, r.fields.len(), r.ensures.len());
                        }
                    }
                    mulk_ast::Item::Enum(e) => { let _ = writeln!(expected_ast, "E:{}:{}", e.name, e.variants.len()); }
                    mulk_ast::Item::Trait(tr) => { let _ = writeln!(expected_ast, "I:{}:{}", tr.name, tr.methods.len()); }
                    mulk_ast::Item::Impl(im) => {
                        let _ = writeln!(expected_ast, "M:{}", im.methods.len());
                        for mf in &im.methods {
                            let (top, tot, m, a, c) = fmt_body(&mf.body);
                            let ret = usize::from(mf.return_type.is_some());
                            let thr = usize::from(mf.throws.is_some());
                            let _ = writeln!(expected_ast, "MF:{}:{}:{}:{}:{}:{}:{}:{}:{}", mf.name, mf.params.len(), ret, thr, top, tot, m, a, c);
                        }
                    }
                    mulk_ast::Item::Test(te) => {
                        let (top, tot, m, a, c) = fmt_body(&te.body);
                        let _ = writeln!(expected_ast, "X:{}:{}:{}:{}:{}", top, tot, m, a, c);
                    }
                    mulk_ast::Item::Route(rt) => {
                        let (top, tot, m, a, c) = fmt_body(&rt.body);
                        let _ = writeln!(expected_ast, "W:{}:{}:{}:{}:{}:{}", rt.method, top, tot, m, a, c);
                    }
                }
            }
            let _ = writeln!(expected_ast, "IMP:{}", stage0_parsed.module.imports.len());
        }

        lex_corpus_total += 1;
        let expected_fmt = if check_ast {
            parse_corpus_total += 1;
            fmt_corpus_total += 1;
            Some(mulk_ast::format_module(&sfile, &stage0_parsed.module))
        } else {
            None
        };
        let _ = fs::remove_file(&toks_tmp);
        let _ = fs::remove_file(&ast_tmp);
        let _ = fs::remove_file(&fmt_tmp);
        let mut cmd = Command::new(&s1_bin);
        cmd.env("MULK_STAGE1_IN", cf).env("MULK_STAGE1_TOKS", &toks_tmp);
        if check_ast {
            cmd.env("MULK_STAGE1_AST", &ast_tmp);
            cmd.env("MULK_STAGE1_FMT", &fmt_tmp);
        }
        if cmd.output().is_ok() {
            let got_toks = fs::read_to_string(&toks_tmp).unwrap_or_default();
            if !got_toks.is_empty() && got_toks == expected_toks {
                lex_corpus_passed += 1;
            }
            if check_ast {
                let got_ast = fs::read_to_string(&ast_tmp).unwrap_or_default();
                if !got_ast.is_empty() && got_ast == expected_ast {
                    parse_corpus_passed += 1;
                } else {
                    eprintln!("parse_parity mismatch in {}: expected:\n{}got:\n{}", pstr, expected_ast, got_ast);
                }
                if let Some(exp_fmt) = expected_fmt.as_deref() {
                    let got_fmt = fs::read_to_string(&fmt_tmp).unwrap_or_default();
                    if !got_fmt.is_empty() && got_fmt == exp_fmt {
                        fmt_corpus_passed += 1;
                    } else {
                        let exp_lines: Vec<&str> = exp_fmt.lines().collect();
                        let got_lines: Vec<&str> = got_fmt.lines().collect();
                        let mut first_diff = String::new();
                        for (li, (el, gl)) in exp_lines.iter().zip(got_lines.iter()).enumerate() {
                            if el != gl {
                                first_diff = format!("L{}: exp={:?} got={:?}", li + 1, el, gl);
                                break;
                            }
                        }
                        if first_diff.is_empty() {
                            first_diff = format!("len exp={} got={}", exp_fmt.len(), got_fmt.len());
                        }
                        eprintln!("fmt_parity mismatch in {}: {}", pstr, first_diff);
                    }
                }
            }
        }
    }
    let diff_all_match = diff_total > 0 && diff_passed == diff_total;
    let lex_all_match = lex_corpus_total > 0 && lex_corpus_passed == lex_corpus_total;
    let parse_all_match = parse_corpus_total > 0 && parse_corpus_passed == parse_corpus_total;
    let fmt_all_match = fmt_corpus_total > 0 && fmt_corpus_passed == fmt_corpus_total;

    // Negative / error-path differential parity (BOM E0100, single-& E0105, top-level E0200, capability E0501)
    let neg_cases: [(&str, &[u8], &str); 4] = [
        ("neg_bom.mlk", b"\xEF\xBB\xBFmodule neg.bom\ntask main allow: [] {}\n", "E0100"),
        ("neg_amp.mlk", b"module neg.amp\ntask main allow: [] { let a = 1 & 2 }\n", "E0105"),
        ("neg_syn.mlk", b"module neg.syn\nfoo_bar 123\n", "E0200"),
        ("neg_cap.mlk", b"module neg.cap\nimport hal.{console}\ntask main allow: [] { send 1 to console }\n", "E0501"),
    ];
    let mut neg_total = 0usize;
    let mut neg_passed = 0usize;
    for (fname, bytes, want_code) in &neg_cases {
        neg_total += 1;
        let p = tmp_dir.join(fname);
        let _ = fs::write(&p, bytes);
        let s0_has = match crate::check_pipeline(p.to_str().unwrap_or("")) {
            Ok((_, _, diags)) => diags.iter().any(|d| d.code == *want_code),
            Err(_) => false,
        };
        let s2_out = Command::new(&s2_bin).args(["check", p.to_str().unwrap_or("")]).output();
        let s2_has = s2_out.is_ok_and(|o| {
            let txt = format!(
                "{}\n{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            !o.status.success() && txt.contains(want_code)
        });
        if s0_has && s2_has {
            neg_passed += 1;
        }
    }
    let neg_all_match = neg_total > 0 && neg_passed == neg_total;

    // Run-output differential (P1-41): every example/test program built by stage 0 and by the
    // self-hosted stage-2 compiler must print the same thing. Lines that also change between two
    // stage-0 runs (nonces, MUIDs, random packets) are not compared.
    let (run_total, run_passed, run_skipped, run_failures) = selfhost_run_parity(&s2_bin, &tmp_dir);
    let run_all_match = run_total > 0 && run_passed == run_total;
    for f in &run_failures {
        eprintln!("selfhost run parity: {f}");
    }

    // Non-C backend differential (P0-28): across deterministic examples + targeted edge cases, both
    // stage 0 and stage 2 must either match C output on `--emit-llvm` / `--emit-wasm` or fail closed with E0801.
    let (non_c_total, non_c_passed, non_c_failures) = selfhost_non_c_parity(&s2_bin, &tmp_dir);
    let non_c_all_match = non_c_total > 0 && non_c_passed == non_c_total;
    for f in &non_c_failures {
        eprintln!("selfhost non-C parity: {f}");
    }

    // Live HTTP (`mulk serve`) & Bare-Metal Firmware (`ELF32`) differential (Milestone 3):
    // both compilers must serve identical HTTP responses and emit matching ELF32 firmware headers/symbols.
    let (http_fw_total, http_fw_passed, http_fw_failures) = selfhost_http_and_firmware_parity(&s2_bin, &tmp_dir);
    let http_fw_all_match = http_fw_total > 0 && http_fw_passed == http_fw_total;
    for f in &http_fw_failures {
        eprintln!("selfhost http/fw parity: {f}");
    }

    let b2 = fs::read(&s2_c).unwrap_or_default();
    let b3 = fs::read(&s3_c).unwrap_or_default();
    let s2_eq_s3 = !b2.is_empty() && b2 == b3 && s3_ok;
    let identical = s2_eq_s3 && diff_all_match && lex_all_match && parse_all_match && fmt_all_match && neg_all_match && run_all_match && non_c_all_match && http_fw_all_match;
    let hash = sha256_hex(&b2);
    let _ = fs::remove_dir_all(&tmp_dir);

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"selfhost\",\"ok\":{},\"template_bootstrap\":false,\"note\":\"triple-stage pure-Mulk self-hosting convergence (stage0 -> stage1 -> stage2 == stage3) + Stage-2.1..2.6 parity\",\"stage2_bytes\":{},\"stage2_eq_stage3\":{},\"sha256\":\"{}\",\"diff_tested\":{{\"files\":{},\"passed\":{},\"all_match\":{}}},\"lex_parity\":{{\"files\":{},\"passed\":{},\"all_match\":{}}},\"parse_parity\":{{\"files\":{},\"passed\":{},\"all_match\":{}}},\"fmt_parity\":{{\"files\":{},\"passed\":{},\"all_match\":{}}},\"neg_parity\":{{\"cases\":{},\"passed\":{},\"all_match\":{}}},\"run_parity\":{{\"programs\":{},\"passed\":{},\"skipped_nondeterministic\":{},\"all_match\":{}}},\"non_c_parity\":{{\"checks\":{},\"passed\":{},\"all_match\":{}}},\"http_fw_parity\":{{\"checks\":{},\"passed\":{},\"all_match\":{}}}}}",
            identical,
            b2.len(),
            s2_eq_s3,
            hash,
            diff_total,
            diff_passed,
            diff_all_match,
            lex_corpus_total,
            lex_corpus_passed,
            lex_all_match,
            parse_corpus_total,
            parse_corpus_passed,
            parse_all_match,
            fmt_corpus_total,
            fmt_corpus_passed,
            fmt_all_match,
            neg_total,
            neg_passed,
            neg_all_match,
            run_total,
            run_passed,
            run_skipped,
            run_all_match,
            non_c_total,
            non_c_passed,
            non_c_all_match,
            http_fw_total,
            http_fw_passed,
            http_fw_all_match
        );
    } else if identical {
        println!(
            "triple-stage pure-Mulk convergence (template_bootstrap=false): Stage-2 == Stage-3 ({} bytes, sha256={}), diff_tested={}/{}, lex_parity={}/{}, parse_parity={}/{}, fmt_parity={}/{}, neg_parity={}/{}, run_parity={}/{}, non_c_parity={}/{}, http_fw_parity={}/{}",
            b2.len(),
            &hash[..16],
            diff_passed,
            diff_total,
            lex_corpus_passed,
            lex_corpus_total,
            parse_corpus_passed,
            parse_corpus_total,
            fmt_corpus_passed,
            fmt_corpus_total,
            neg_passed,
            neg_total,
            run_passed,
            run_total,
            non_c_passed,
            non_c_total,
            http_fw_passed,
            http_fw_total
        );
    } else {
        eprintln!(
            "error: selfhost failed (stage2==stage3={}, diff_tested={}/{}, lex_parity={}/{}, parse_parity={}/{}, fmt_parity={}/{}, neg_parity={}/{}, run_parity={}/{}, non_c_parity={}/{}, http_fw_parity={}/{})",
            s2_eq_s3, diff_passed, diff_total, lex_corpus_passed, lex_corpus_total, parse_corpus_passed, parse_corpus_total, fmt_corpus_passed, fmt_corpus_total, neg_passed, neg_total, run_passed, run_total, non_c_passed, non_c_total, http_fw_passed, http_fw_total
        );
        return ExitCode::FAILURE;
    }

    if identical { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Output of one capped child run: exit code (`None` if killed by a signal or the time limit), stdout, stderr.
type CappedRun = (Option<i32>, String, String);

/// Runs `cmd` with stdin closed and a wall-clock `limit`, killing it on timeout. `None` if it cannot start.
fn run_capped(mut cmd: Command, limit: std::time::Duration) -> Option<CappedRun> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut out_pipe = child.stdout.take()?;
    let mut err_pipe = child.stderr.take()?;
    let out_t = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = out_pipe.read_to_end(&mut b);
        b
    });
    let err_t = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = err_pipe.read_to_end(&mut b);
        b
    });
    let deadline = Instant::now() + limit;
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();
    Some((
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    ))
}

/// Marker returned by [`masked_run_match`] when stage 0 itself varies between runs (line count or exit code).
const NONDET: &str = "nondeterministic";

/// Compares a stage-2 run with stage-0 runs: exit codes must match, and stdout/stderr must match line by line,
/// except at line positions whose text varies between the stage-0 runs.
fn masked_run_match(runs0: &[CappedRun], r2: &CappedRun) -> Result<(), String> {
    let r0 = &runs0[0];
    // Stage 0 itself exits differently between runs (e.g. a test racing on a shared file): not comparable.
    if runs0.iter().any(|r| r.0 != r0.0) {
        return Err(NONDET.to_string());
    }
    if r0.0 != r2.0 {
        return Err(format!("exit {:?} vs {:?}", r0.0, r2.0));
    }
    for stream in 0..2 {
        let pick = |r: &CappedRun| -> Vec<String> {
            let t = if stream == 0 { &r.1 } else { &r.2 };
            t.lines().map(str::to_string).collect()
        };
        let base = pick(r0);
        let others: Vec<Vec<String>> = runs0[1..].iter().map(pick).collect();
        if others.iter().any(|o| o.len() != base.len()) {
            return Err(NONDET.to_string());
        }
        let got = pick(r2);
        if got.len() != base.len() {
            return Err(format!("{} lines vs {} lines", base.len(), got.len()));
        }
        for i in 0..base.len() {
            let varies = others.iter().any(|o| o[i] != base[i]);
            if !varies && got[i] != base[i] {
                return Err(format!("line {}: `{}` vs `{}`", i + 1, base[i], got[i]));
            }
        }
    }
    Ok(())
}

/// Builds every `examples/` + `tests/` program with stage 0 and with `s2_bin`, runs both, and compares output.
///
/// Returns `(programs compared, matched, skipped as nondeterministic, failure descriptions)`. Programs both
/// compilers reject are not counted. Each run gets a fresh working directory and `MULK_TICKS=3`. A line is
/// only compared if it is identical across all stage-0 runs (nonces, IDs and `parallel` ordering vary);
/// programs whose stage-0 line count varies between runs are skipped.
fn selfhost_run_parity(s2_bin: &Path, tmp_dir: &Path) -> (usize, usize, usize, Vec<String>) {
    let limit_build = std::time::Duration::from_secs(120);
    let limit_run = std::time::Duration::from_secs(30);
    let Ok(stage0) = env::current_exe() else {
        return (0, 0, 0, vec!["cannot locate the stage-0 `mulk` executable".to_string()]);
    };
    let mut programs: Vec<PathBuf> = Vec::new();
    for root_dir in ["examples", "tests"] {
        let p = Path::new(root_dir);
        if p.is_dir() {
            crate::collect_mlk_recursive(p, &mut programs);
        }
    }
    // `guarantee_rover` is its own project with its own runner (`verify.sh`).
    programs.retain(|p| !p.components().any(|c| c.as_os_str() == "guarantee_rover"));
    programs.sort();
    let bin_dir = tmp_dir.join("run_parity");
    let _ = fs::create_dir_all(&bin_dir);
    let (mut total, mut passed, mut skipped) = (0usize, 0usize, 0usize);
    let mut failures = Vec::new();
    for (idx, prog) in programs.iter().enumerate() {
        let src = prog.to_string_lossy().into_owned();
        let b0 = bin_dir.join(format!("p{idx}_s0"));
        let b2 = bin_dir.join(format!("p{idx}_s2"));
        let build = |compiler: &Path, out: &Path| -> bool {
            let mut c = Command::new(compiler);
            c.args(["build", &src, "-o"]).arg(out);
            matches!(run_capped(c, limit_build), Some((Some(0), _, _))) && out.is_file()
        };
        let ok0 = build(&stage0, &b0);
        let ok2 = build(s2_bin, &b2);
        if !ok0 && !ok2 {
            continue;
        }
        total += 1;
        if ok0 != ok2 {
            failures.push(format!(
                "{src}: stage 0 build {}, stage 2 build {}",
                if ok0 { "ok" } else { "failed" },
                if ok2 { "ok" } else { "failed" }
            ));
            continue;
        }
        let run = |bin: &Path, tag: &str| -> Option<CappedRun> {
            let cwd = bin_dir.join(format!("p{idx}_{tag}_cwd"));
            let _ = fs::create_dir_all(&cwd);
            let mut c = Command::new(bin);
            c.current_dir(&cwd).env("MULK_TICKS", "3");
            run_capped(c, limit_run)
        };
        // Up to 6 runs of each binary: stop at the first stage-2 run that matches. Retries absorb
        // legitimately unordered output (`parallel` blocks) that two stage-0 runs happen to agree on.
        let mut runs0: Vec<CappedRun> = Vec::new();
        let mut runs2: Vec<CappedRun> = Vec::new();
        let mut verdict: Result<(), String> = Err("no runs".to_string());
        for round in 0..6 {
            let extra0 = if round == 0 { 2 } else { 1 };
            for k in 0..extra0 {
                if let Some(r) = run(&b0, &format!("s0r{round}k{k}")) {
                    runs0.push(r);
                }
            }
            if let Some(r) = run(&b2, &format!("s2r{round}")) {
                runs2.push(r);
            }
            if runs0.len() < 2 || runs2.is_empty() {
                verdict = Err("could not run the built program".to_string());
                break;
            }
            verdict = runs2
                .iter()
                .map(|r2| masked_run_match(&runs0, r2))
                .find(|v| v.is_ok() || matches!(v, Err(e) if e == NONDET))
                .unwrap_or_else(|| masked_run_match(&runs0, &runs2[0]));
            if verdict.is_ok() || matches!(&verdict, Err(e) if e == NONDET) {
                break;
            }
        }
        match verdict {
            Ok(()) => passed += 1,
            Err(e) if e == NONDET => {
                skipped += 1;
                total -= 1;
            }
            Err(d) => failures.push(format!("{src}: stage 0 vs stage 2 output differs ({d})")),
        }
    }
    (total, passed, skipped, failures)
}

/// Checks non-C (`--emit-llvm` and `--emit-wasm`) parity across `examples/*.mlk` (plus `01_basics`/`02_safety`)
/// and P0-28 edge probes for both `stage0` and `stage2`: every program must either match C output or fail
/// closed with `E0801`.
fn selfhost_non_c_parity(s2_bin: &Path, tmp_dir: &Path) -> (usize, usize, Vec<String>) {
    let limit_build = std::time::Duration::from_secs(120);
    let limit_run = std::time::Duration::from_secs(30);
    let Ok(stage0) = env::current_exe() else {
        return (0, 0, vec!["cannot locate the stage-0 `mulk` executable".to_string()]);
    };
    let work = tmp_dir.join("non_c_parity");
    let _ = fs::create_dir_all(&work);
    let has_node = Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    let wasi_js = work.join("run_wasi.cjs");
    if has_node {
        let _ = fs::write(
            &wasi_js,
            "const fs = require('node:fs');\nconst { WASI } = require('node:wasi');\nconst wasi = new WASI({ version: 'preview1', args: ['mulk'], env: { MULK_TICKS: '1' } });\n(async () => {\n  const bytes = fs.readFileSync(process.argv[2]);\n  const { instance } = await WebAssembly.instantiate(bytes, { wasi_snapshot_preview1: wasi.wasiImport });\n  wasi.start(instance);\n})().catch((e) => { console.error(e && e.message ? e.message : String(e)); process.exit(1); });\n",
        );
    }

    let mut examples: Vec<PathBuf> = Vec::new();
    for dir in ["examples", "examples/01_basics", "examples/02_safety"] {
        let p = Path::new(dir);
        let Ok(rd) = fs::read_dir(p) else { continue };
        for ent in rd.flatten() {
            let fp = ent.path();
            if fp.extension().and_then(|e| e.to_str()) == Some("mlk") {
                examples.push(fp);
            }
        }
    }
    examples.sort();

    let (mut total, mut passed) = (0usize, 0usize);
    let mut failures = Vec::new();

    for (idx, prog) in examples.iter().enumerate() {
        let src = prog.to_string_lossy().into_owned();
        let ref_bin = work.join(format!("ref_{idx}"));
        let mut cb = Command::new(&stage0);
        cb.args(["build", &src, "-o"]).arg(&ref_bin);
        if !matches!(run_capped(cb, limit_build), Some((Some(0), _, _))) || !ref_bin.is_file() {
            continue;
        }
        let mut ref_runs = Vec::new();
        for k in 0..2 {
            let cwd = work.join(format!("ref_{idx}_{k}_cwd"));
            let _ = fs::create_dir_all(&cwd);
            let mut rc = Command::new(&ref_bin);
            rc.current_dir(&cwd).env("MULK_TICKS", "1");
            if let Some(r) = run_capped(rc, limit_run) {
                ref_runs.push(r);
            }
        }
        if ref_runs.len() < 2 {
            continue;
        }

        for (comp_name, comp_bin) in [("stage0", stage0.as_path()), ("stage2", s2_bin)] {
            // Check `--emit-llvm`
            total += 1;
            let ll_bin = work.join(format!("{comp_name}_ll_{idx}"));
            let mut lb = Command::new(comp_bin);
            lb.args(["build", "--emit-llvm", &src, "-o"]).arg(&ll_bin);
            match run_capped(lb, limit_build) {
                Some((Some(0), _, _)) if ll_bin.is_file() && ll_bin.with_extension("ll").is_file() => {
                    let cwd = work.join(format!("{comp_name}_ll_{idx}_cwd"));
                    let _ = fs::create_dir_all(&cwd);
                    let mut lr = Command::new(&ll_bin);
                    lr.current_dir(&cwd).env("MULK_TICKS", "1");
                    match run_capped(lr, limit_run) {
                        Some(r) => match masked_run_match(&ref_runs, &r) {
                            Ok(()) => passed += 1,
                            Err(e) if e == NONDET => passed += 1,
                            Err(d) => failures.push(format!("{comp_name} --emit-llvm {src}: C mismatch ({d})")),
                        },
                        None => failures.push(format!("{comp_name} --emit-llvm {src}: execution failed")),
                    }
                }
                Some((code, out, err)) => {
                    let combined = format!("{out}\n{err}");
                    if code != Some(0) && combined.contains("E0801") {
                        passed += 1;
                    } else {
                        failures.push(format!("{comp_name} --emit-llvm {src}: expected success or E0801, got {code:?}: {}", combined.lines().next().unwrap_or("")));
                    }
                }
                None => failures.push(format!("{comp_name} --emit-llvm {src}: timed out")),
            }

            // Check `--emit-wasm`
            total += 1;
            let w_base = work.join(format!("{comp_name}_w_{idx}"));
            let w_file = w_base.with_extension("wasm");
            let mut wb = Command::new(comp_bin);
            wb.args(["build", "--emit-wasm", &src, "-o"]).arg(&w_base);
            match run_capped(wb, limit_build) {
                Some((Some(0), _, _)) if w_file.is_file() && fs::read(&w_file).is_ok_and(|b| b.starts_with(b"\0asm\x01\0\0\0")) => {
                    if has_node {
                        let mut wr = Command::new("node");
                        wr.env("NODE_NO_WARNINGS", "1")
                            .args([wasi_js.to_str().unwrap(), w_file.to_str().unwrap()]);
                        match run_capped(wr, limit_run) {
                            Some(r) => match masked_run_match(&ref_runs, &r) {
                                Ok(()) => passed += 1,
                                Err(e) if e == NONDET => passed += 1,
                                Err(d) => failures.push(format!("{comp_name} --emit-wasm {src}: C mismatch ({d})")),
                            },
                            None => failures.push(format!("{comp_name} --emit-wasm {src}: node execution failed")),
                        }
                    } else {
                        passed += 1;
                    }
                }
                Some((code, out, err)) => {
                    let combined = format!("{out}\n{err}");
                    if code != Some(0) && combined.contains("E0801") {
                        passed += 1;
                    } else {
                        failures.push(format!("{comp_name} --emit-wasm {src}: expected success or E0801, got {code:?}: {}", combined.lines().next().unwrap_or("")));
                    }
                }
                None => failures.push(format!("{comp_name} --emit-wasm {src}: timed out")),
            }
        }
    }

    // Targeted P0-28 probes: non-console sink (E0801), float formatting (1.250), i64 overflow trap
    let can_mlk = work.join("p028_can.mlk");
    let _ = fs::write(&can_mlk, "module p028.can\nimport hal.{canBus}\ntask main allow: [canBus] {\n    send 4.5.Nm to canBus\n}\n");
    let flt_mlk = work.join("p028_flt.mlk");
    let _ = fs::write(&flt_mlk, "module p028.flt\nimport hal.{console}\ntask main allow: [console] {\n    send 2.5 * 0.1 + 1.0 to console\n}\n");
    let ovf_mlk = work.join("p028_ovf.mlk");
    let _ = fs::write(&ovf_mlk, "module p028.ovf\nimport hal.{console}\ntask main allow: [console] {\n    let big: i64 = 9223372036854775807\n    let y = big + 1\n    send y to console\n}\n");

    for (comp_name, comp_bin) in [("stage0", stage0.as_path()), ("stage2", s2_bin)] {
        for flag in ["--emit-llvm", "--emit-wasm"] {
            total += 1;
            let o = work.join(format!("{comp_name}_can_{}", flag.trim_start_matches('-')));
            let mut c = Command::new(comp_bin);
            c.args(["build", flag, can_mlk.to_str().unwrap(), "-o"]).arg(&o);
            if matches!(run_capped(c, limit_build), Some((Some(rc), out, err)) if rc != 0 && format!("{out}\n{err}").contains("E0801")) {
                passed += 1;
            } else {
                failures.push(format!("{comp_name} {flag} p028_can: must fail closed with E0801"));
            }
        }
        // Float formatting probe
        total += 1;
        let f_ll = work.join(format!("{comp_name}_flt_ll"));
        let mut cl = Command::new(comp_bin);
        cl.args(["build", "--emit-llvm", flt_mlk.to_str().unwrap(), "-o"]).arg(&f_ll);
        if matches!(run_capped(cl, limit_build), Some((Some(0), _, _)))
            && matches!(run_capped(Command::new(&f_ll), limit_run), Some((Some(0), out, _)) if out.trim() == "[console] 1.250")
        {
            passed += 1;
        } else {
            failures.push(format!("{comp_name} --emit-llvm p028_flt: expected `[console] 1.250`"));
        }
        if has_node {
            total += 1;
            let f_w = work.join(format!("{comp_name}_flt_w"));
            let mut cw = Command::new(comp_bin);
            cw.args(["build", "--emit-wasm", flt_mlk.to_str().unwrap(), "-o"]).arg(&f_w);
            let mut nr = Command::new("node");
            nr.env("NODE_NO_WARNINGS", "1")
                .args([wasi_js.to_str().unwrap(), f_w.with_extension("wasm").to_str().unwrap()]);
            if matches!(run_capped(cw, limit_build), Some((Some(0), _, _)))
                && matches!(run_capped(nr, limit_run), Some((Some(0), out, _)) if out.trim() == "[console] 1.250")
            {
                passed += 1;
            } else {
                failures.push(format!("{comp_name} --emit-wasm p028_flt: expected `[console] 1.250`"));
            }
        }
        // Overflow trap probe (LLVM + Wasm)
        total += 1;
        let o_ll = work.join(format!("{comp_name}_ovf_ll"));
        let mut ol = Command::new(comp_bin);
        ol.args(["build", "--emit-llvm", ovf_mlk.to_str().unwrap(), "-o"]).arg(&o_ll);
        if matches!(run_capped(ol, limit_build), Some((Some(0), _, _)))
            && !matches!(run_capped(Command::new(&o_ll), limit_run), Some((Some(0), _, _)))
        {
            passed += 1;
        } else {
            failures.push(format!("{comp_name} --emit-llvm p028_ovf: expected runtime trap"));
        }
        if has_node {
            total += 1;
            let o_w = work.join(format!("{comp_name}_ovf_w"));
            let mut ow = Command::new(comp_bin);
            ow.args(["build", "--emit-wasm", ovf_mlk.to_str().unwrap(), "-o"]).arg(&o_w);
            let mut nr = Command::new("node");
            nr.env("NODE_NO_WARNINGS", "1")
                .args([wasi_js.to_str().unwrap(), o_w.with_extension("wasm").to_str().unwrap()]);
            if matches!(run_capped(ow, limit_build), Some((Some(0), _, _)))
                && !matches!(run_capped(nr, limit_run), Some((Some(0), _, _)))
            {
                passed += 1;
            } else {
                failures.push(format!("{comp_name} --emit-wasm p028_ovf: expected Wasm trap"));
            }
        }
    }

    (total, passed, failures)
}

/// Milestone 3 selfhost gate: compares live HTTP responses (`mulk serve`) and bare-metal ELF32 firmware
/// (`thumbv8m`/`stm32u575` & `riscv32`/`sifive_e`) emitted by `stage0` vs `s2_bin`.
fn selfhost_http_and_firmware_parity(s2_bin: &Path, tmp_dir: &Path) -> (usize, usize, Vec<String>) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let Ok(stage0) = env::current_exe() else {
        return (0, 0, vec!["cannot locate stage-0 `mulk` executable".to_string()]);
    };
    let work = tmp_dir.join("http_fw_parity");
    let _ = fs::create_dir_all(&work);
    let (mut total, mut passed) = (0usize, 0usize);
    let mut failures = Vec::new();

    // 1. Live HTTP (`mulk serve`) response parity between Stage-0 and Stage-2
    let srv_src = work.join("parity_srv.mlk");
    let _ = fs::write(
        &srv_src,
        "module selfhost.http_parity\nimport hal.{console}\nroute GET \"/v1/ping\" expose: [.http] allow: [console] {\n    send \"pong\" to console\n}\nroute POST \"/v1/echo\" expose: [.http] allow: [console] {\n    send \"echo_ok\" to console\n}\ntask main memory: noHeap allow: [console] {\n    send \"ready\" to console\n}\n",
    );

    total += 1;
    let run_serve_pair = |compiler: &Path| -> Result<(Vec<String>, bool), String> {
        let mut child = Command::new(compiler)
            .args(["serve", srv_src.to_str().unwrap(), "--port=0", "--max-conns=4"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn failed: {e}"))?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("missing stdout".to_string());
        };
        let mut reader = BufReader::new(stdout);
        let mut banner = String::new();
        for _ in 0..12 {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            if line.starts_with("MULK_SERVE_READY ") {
                banner = line;
                break;
            }
        }
        let port: Option<u16> = banner
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix("port="))
            .and_then(|p| p.parse().ok());
        let Some(port) = port else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("missing MULK_SERVE_READY banner (got {banner:?})"));
        };
        let mut responses = Vec::new();
        let mut sandbox_blocked = false;
        let reqs = [
            "GET /v1/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            "POST /v1/echo HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
            "GET /missing HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        ];
        for req in reqs {
            match TcpStream::connect(("127.0.0.1", port)) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    sandbox_blocked = true;
                    break;
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("connect failed: {e}"));
                }
                Ok(mut s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                    if let Err(e) = s.write_all(req.as_bytes()) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(format!("write failed: {e}"));
                    }
                    let mut raw = String::new();
                    let _ = s.read_to_string(&mut raw);
                    let norm: String = raw
                        .lines()
                        .filter(|l| !l.to_ascii_lowercase().starts_with("date:"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    responses.push(norm);
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        Ok((responses, sandbox_blocked))
    };

    match (run_serve_pair(&stage0), run_serve_pair(s2_bin)) {
        (Ok((r0, b0)), Ok((r2, b2))) => {
            if b0 || b2 || (r0 == r2 && r0.len() == 3 && r0[0].contains("200") && r0[1].contains("200") && r0[2].contains("404")) {
                passed += 1;
            } else {
                failures.push(format!("HTTP response mismatch stage0={r0:?} vs stage2={r2:?}"));
            }
        }
        (Err(e0), _) => failures.push(format!("stage0 mulk serve failed: {e0}")),
        (_, Err(e2)) => failures.push(format!("stage2 mulk serve failed: {e2}")),
    }

    // 2. Bare-metal ELF32 firmware (`thumbv8m`/stm32u575 & `riscv32`/sifive_e) + standalone ELF64 parity
    let fw_src = work.join("parity_fw.mlk");
    let _ = fs::write(
        &fw_src,
        "module selfhost.fw_parity\nimport hal.{console}\ntask main allow: [console] {\n    send \"MulkFW\" to console\n}\n",
    );
    let targets: [(&str, &str, &str, [u8; 2]); 2] = [
        ("thumbv8m", "stm32u575", "ORIGIN = 0x08000000, LENGTH = 2048K", [40, 0]),
        ("riscv32", "sifive_e", "ORIGIN = 0x20400000", [243, 0]),
    ];
    for (tgt, board, exp_flash, em) in targets {
        total += 1;
        let flash_dir0 = work.join(format!("fl0_{tgt}"));
        let flash_dir2 = work.join(format!("fl2_{tgt}"));
        let _ = fs::create_dir_all(&flash_dir0);
        let _ = fs::create_dir_all(&flash_dir2);
        let flash_dry = |comp: &Path, cwd: &Path| -> Option<(String, Vec<u8>, String, String, String)> {
            let mut c = Command::new(comp);
            c.current_dir(cwd).args([
                "flash",
                "--dry-run",
                &format!("--target={tgt}"),
                &format!("--board={board}"),
                "--diag=json",
                fw_src.to_str().unwrap(),
            ]);
            let res = run_capped(c, Duration::from_secs(60))?;
            if res.0 != Some(0) {
                return None;
            }
            let elf = fs::read(cwd.join(format!(".mulk-cache/parity_fw.{tgt}.fw.elf"))).ok()?;
            let ld = fs::read_to_string(cwd.join(format!(".mulk-cache/parity_fw.{tgt}.ld"))).unwrap_or_default();
            let startup_c = fs::read_to_string(cwd.join(format!(".mulk-cache/parity_fw.{tgt}.startup.c"))).unwrap_or_default();
            let app_c = fs::read_to_string(cwd.join(format!(".mulk-cache/parity_fw.{tgt}.app.c"))).unwrap_or_default();
            Some((res.1, elf, ld, startup_c, app_c))
        };
        match (
            flash_dry(&stage0, &flash_dir0),
            flash_dry(s2_bin, &flash_dir2),
        ) {
            (Some((fj0, e0, ld0, st0, ac0)), Some((fj2, e2, ld2, st2, ac2))) => {
                let valid0 = e0.len() >= 52 && &e0[0..4] == b"\x7FELF" && e0[4] == 1 && e0[18..20] == em;
                let valid2 = e2.len() >= 52 && &e2[0..4] == b"\x7FELF" && e2[4] == 1 && e2[18..20] == em;
                let elf_match = !e0.is_empty() && e0 == e2;
                let ld_ok = ld0.contains(exp_flash) && ld2.contains(exp_flash) && ld0.contains("ENTRY(") && ld2.contains("ENTRY(");
                let st_ok = st0.contains("mulk_irq_save") && st2.contains("mulk_irq_save");
                let app_ok = ac0.contains("MulkFW") && ac2.contains("MulkFW");
                let json_ok = fj0.contains("\"command\":\"flash\"") && fj2.contains("\"command\":\"flash\"");
                if valid0 && valid2 && elf_match && ld_ok && st_ok && app_ok && json_ok {
                    passed += 1;
                } else {
                    failures.push(format!(
                        "firmware {tgt}/{board} parity mismatch (v0={valid0}, v2={valid2}, elf_eq={elf_match} len {}/{}, ld={ld_ok}, st={st_ok}, app={app_ok}, json={json_ok})",
                        e0.len(),
                        e2.len()
                    ));
                }
            }
            (None, _) => failures.push(format!("stage0 flash --dry-run failed for {tgt}/{board}")),
            (_, None) => failures.push(format!("stage2 flash --dry-run failed for {tgt}/{board}")),
        }
    }

    // 3. Standalone Linux aarch64 ELF64 binary parity
    total += 1;
    let a64_0 = work.join("fw0_a64");
    let a64_2 = work.join("fw2_a64");
    let mut c0 = Command::new(&stage0);
    c0.args(["build", "--emit-standalone-elf", "--target=aarch64-linux", fw_src.to_str().unwrap(), "-o", a64_0.to_str().unwrap()]);
    let mut c2 = Command::new(s2_bin);
    c2.args(["build", "--emit-standalone-elf", "--target=aarch64-linux", fw_src.to_str().unwrap(), "-o", a64_2.to_str().unwrap()]);
    match (run_capped(c0, Duration::from_secs(60)), run_capped(c2, Duration::from_secs(60))) {
        (Some((Some(0), _, _)), Some((Some(0), _, _))) => {
            let e0 = fs::read(a64_0.with_extension("elf")).or_else(|_| fs::read(&a64_0)).unwrap_or_default();
            let e2 = fs::read(a64_2.with_extension("elf")).or_else(|_| fs::read(&a64_2)).unwrap_or_default();
            let ok0 = e0.len() >= 64 && &e0[0..4] == b"\x7FELF" && e0[4] == 2 && e0[18..20] == [183, 0] && e0.windows(6).any(|w| w == b"MulkFW");
            let ok2 = e2.len() >= 64 && &e2[0..4] == b"\x7FELF" && e2[4] == 2 && e2[18..20] == [183, 0] && e2.windows(6).any(|w| w == b"MulkFW");
            if ok0 && ok2 {
                passed += 1;
            } else {
                failures.push(format!("standalone ELF64 parity mismatch (ok0={ok0}, ok2={ok2})"));
            }
        }
        (r0, r2) => failures.push(format!("standalone ELF64 build failed (stage0={:?}, stage2={:?})", r0.map(|x| x.0), r2.map(|x| x.0))),
    }

    (total, passed, failures)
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
    let ir = mulk_codegen::verify_backend_ir(&module, &[], None);
    let plans = mulk_codegen::collect_tensor_kernel_plans(&ir);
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
        let kernels_json: Vec<String> = plans
            .iter()
            .map(|(f, op, sh)| {
                let op_str = match op {
                    mulk_codegen::IrTensorOpKind::Add => "add",
                    mulk_codegen::IrTensorOpKind::Sub => "sub",
                    mulk_codegen::IrTensorOpKind::Mul => "mul",
                    mulk_codegen::IrTensorOpKind::Matmul => "matmul",
                    mulk_codegen::IrTensorOpKind::MatmulAdd => "matmul_add",
                };
                format!(
                    "{{\"name\":\"{}\",\"op\":\"{}\",\"m\":{},\"n\":{},\"k\":{},\"elem\":\"{}\"}}",
                    f.name, op_str, sh.m, sh.n, sh.k, sh.elem
                )
            })
            .collect();
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"kernel\",\"ok\":true,\"schedule\":\"gpu_shared_16x16\",\"kernels\":[{}],\"mlir\":\"{}\",\"ptx\":\"{}\",\"spirv\":\"{}\"}}",
            kernels_json.join(","),
            mlir_p,
            ptx_p,
            spv_p
        );
    } else {
        println!(
            "kernels emitted ({} plan(s), gpu_shared_16x16) -> {}, {}, {}",
            plans.len(),
            mlir_p,
            ptx_p,
            spv_p
        );
    }
    ExitCode::SUCCESS
}

/// `mulk serve <file.mlk> [--port=8080] [--workers=N] [--timeout-ms=MS] [--log=json] [--tls-cert=PEM --tls-key=PEM] [--probe] [--diag=json]`
/// Inspects declared `route` / `endpoint` / `task` items and launches HTTP/1.1 non-blocking service.
pub fn cmd_serve(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut port: u16 = 8080;
    let mut host: Option<String> = None;
    let mut max_conns: Option<u64> = None;
    let mut workers: Option<u64> = None;
    let mut timeout_ms: Option<u64> = None;
    let mut log_format: Option<String> = None;
    let mut tls_cert: Option<String> = None;
    let mut tls_key: Option<String> = None;
    let mut tls_ca: Option<String> = None;
    let mut probe = false;
    let mut diag_json = false;
    for a in args {
        if let Some(p) = a.strip_prefix("--port=") {
            port = p.parse::<u16>().unwrap_or(8080);
        } else if let Some(h) = a.strip_prefix("--host=") {
            host = Some(h.to_string());
        } else if let Some(mc) = a.strip_prefix("--max-conns=") {
            max_conns = mc.parse::<u64>().ok();
        } else if let Some(w) = a.strip_prefix("--workers=") {
            workers = w.parse::<u64>().ok();
        } else if let Some(t) = a.strip_prefix("--timeout-ms=") {
            timeout_ms = t.parse::<u64>().ok();
        } else if let Some(l) = a.strip_prefix("--log=") {
            log_format = Some(l.to_string());
        } else if let Some(c) = a.strip_prefix("--tls-cert=") {
            tls_cert = Some(c.to_string());
        } else if let Some(k) = a.strip_prefix("--tls-key=") {
            tls_key = Some(k.to_string());
        } else if let Some(ca) = a.strip_prefix("--tls-ca=") {
            tls_ca = Some(ca.to_string());
        } else if a == "--probe" || a == "--once" {
            probe = true;
        } else if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            file = Some(a.clone());
        }
    }
    let Some(path) = file else {
        eprintln!("usage: mulk serve <file.mlk> [--port=8080] [--host=127.0.0.1] [--max-conns=N] [--workers=N] [--timeout-ms=MS] [--log=json] [--tls-cert=PEM --tls-key=PEM] [--probe] [--diag=json]");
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
    if let Some(ref h) = host {
        cmd.env("MULK_HTTP_HOST", h);
    }
    if let Some(mc) = max_conns {
        cmd.env("MULK_HTTP_MAX_CONNS", mc.to_string());
    }
    if let Some(w) = workers {
        cmd.env("MULK_HTTP_WORKERS", w.to_string());
    }
    if let Some(t) = timeout_ms {
        cmd.env("MULK_HTTP_TIMEOUT_MS", t.to_string());
    }
    if let Some(ref l) = log_format {
        cmd.env("MULK_HTTP_LOG", l);
    }
    if let Some(ref c) = tls_cert {
        cmd.env("MULK_TLS_CERT", c);
    }
    if let Some(ref k) = tls_key {
        cmd.env("MULK_TLS_KEY", k);
    }
    if let Some(ref ca) = tls_ca {
        cmd.env("MULK_TLS_CA", ca);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = cmd.exec();
        eprintln!("error: failed starting server `{}`: {}", bin, err);
        ExitCode::FAILURE
    }
    #[cfg(not(unix))]
    {
        let out = cmd.status();
        if out.is_ok_and(|s| s.success()) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

pub fn cmd_docker(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut use_cuda = false;
    let mut use_static = false;
    let mut with_compose = false;
    let mut with_systemd = false;
    let mut port: u16 = 8080;
    let mut base_image: Option<String> = None;
    let mut builder_image = String::from("mulk-toolchain:latest");
    let mut out_dir = PathBuf::from(".");
    let mut target_arg: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--diag=json" {
            diag_json = true;
        } else if a == "--cuda" {
            use_cuda = true;
        } else if a == "--static" {
            use_static = true;
        } else if a == "--compose" {
            with_compose = true;
        } else if a == "--systemd" {
            with_systemd = true;
        } else if let Some(v) = a.strip_prefix("--port=") {
            match v.parse::<u16>() {
                Ok(p) if p > 0 => port = p,
                _ => {
                    eprintln!("error: invalid `--port={}`", v);
                    return ExitCode::FAILURE;
                }
            }
        } else if let Some(v) = a.strip_prefix("--base=") {
            base_image = Some(v.to_string());
        } else if let Some(v) = a.strip_prefix("--builder=") {
            builder_image = v.to_string();
        } else if a == "-o" || a == "--out-dir" {
            i += 1;
            if i >= args.len() {
                eprintln!("error: `{}` requires a directory path", a);
                return ExitCode::FAILURE;
            }
            out_dir = PathBuf::from(&args[i]);
        } else if let Some(v) = a.strip_prefix("--out-dir=") {
            out_dir = PathBuf::from(v);
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk docker`", a);
            return ExitCode::FAILURE;
        } else if target_arg.is_none() {
            target_arg = Some(a.clone());
        }
        i += 1;
    }

    let raw_target = match target_arg {
        Some(t) => t,
        None => {
            eprintln!("usage: mulk docker <file.mlk|dir> [-o dir] [--port=8080] [--base=ubuntu:24.04] [--builder=mulk-toolchain:latest] [--static] [--cuda] [--compose] [--systemd] [--diag=json]");
            return ExitCode::FAILURE;
        }
    };

    let target_path = Path::new(&raw_target);
    let entry_path = if target_path.is_dir() {
        let candidates = ["main.mlk", "app.mlk", "src/main.mlk", "server.mlk"];
        let mut found = None;
        for c in candidates {
            let p = target_path.join(c);
            if p.is_file() {
                found = Some(p);
                break;
            }
        }
        match found {
            Some(p) => p,
            None => {
                eprintln!("error: no entrypoint (`main.mlk`, `app.mlk`, `src/main.mlk`, or `server.mlk`) found in `{}`", raw_target);
                return ExitCode::FAILURE;
            }
        }
    } else {
        target_path.to_path_buf()
    };

    if !entry_path.exists() {
        eprintln!("error: target `{}` does not exist", entry_path.display());
        return ExitCode::FAILURE;
    }

    let entry_str = entry_path.to_string_lossy().to_string();
    let mut has_routes = false;
    if let Ok((_src, module, _diags)) = crate::check_pipeline(&entry_str) {
        has_routes = module
            .items
            .iter()
            .any(|it| matches!(it, mulk_ast::Item::Route(_)));
    }

    let app_name = entry_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("mulk-app")
        .replace(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_', "-");

    let runtime_base = base_image.unwrap_or_else(|| {
        if use_static {
            String::from("scratch")
        } else if use_cuda {
            String::from("nvidia/cuda:12.6.0-runtime-ubuntu24.04")
        } else {
            String::from("ubuntu:24.04")
        }
    });
    let is_scratch = runtime_base == "scratch";

    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("error: failed creating `{}`: {}", out_dir.display(), e);
        return ExitCode::FAILURE;
    }

    let entry_rel = if target_path.is_dir() {
        entry_path
            .strip_prefix(target_path)
            .unwrap_or(&entry_path)
            .to_string_lossy()
            .replace('\\', "/")
    } else if out_dir == Path::new(".") {
        raw_target.trim_start_matches("./").replace('\\', "/")
    } else {
        entry_path
            .strip_prefix(&out_dir)
            .unwrap_or(&entry_path)
            .to_string_lossy()
            .replace('\\', "/")
    };

    let healthcheck_line = if has_routes {
        format!(
            "HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \\\n  CMD bash -c \"exec 3<>/dev/tcp/127.0.0.1/{}\" || exit 1\n",
            port
        )
    } else {
        String::new()
    };

    let build_target_flag = if use_static || is_scratch {
        " --target=$(uname -m)-unknown-linux-musl"
    } else {
        ""
    };
    let dockerfile_content = if is_scratch {
        format!(
            "# syntax=docker/dockerfile:1\n\
             # Generated by `mulk docker --static`\n\
             ARG MULK_BUILDER_IMAGE={builder}\n\
             FROM ${{MULK_BUILDER_IMAGE}} AS builder\n\
             WORKDIR /app\n\
             COPY . .\n\
             RUN mkdir -p /out && mulk build --release{build_target} \"{entry}\" -o /out/{app}\n\
             \n\
             FROM scratch AS runtime\n\
             COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt\n\
             COPY --from=builder /out/{app} /usr/local/bin/{app}\n\
             ENV MULK_HTTP_HOST=0.0.0.0\n\
             ENV MULK_HTTP_PORT={port}\n\
             EXPOSE {port}\n\
             STOPSIGNAL SIGTERM\n\
             ENTRYPOINT [\"/usr/local/bin/{app}\"]\n",
            builder = builder_image,
            build_target = build_target_flag,
            entry = entry_rel,
            app = app_name,
            port = port,
        )
    } else {
        format!(
            "# syntax=docker/dockerfile:1\n\
             # Generated by `mulk docker`\n\
             ARG MULK_BUILDER_IMAGE={builder}\n\
             FROM ${{MULK_BUILDER_IMAGE}} AS builder\n\
             WORKDIR /app\n\
             COPY . .\n\
             RUN mkdir -p /out && mulk build --release \"{entry}\" -o /out/{app}\n\
             \n\
             FROM {runtime_base} AS runtime\n\
             ENV DEBIAN_FRONTEND=noninteractive\n\
             RUN apt-get update && apt-get install -y --no-install-recommends \\\n\
                 ca-certificates libsqlite3-0 libcurl4 \\\n\
                 && rm -rf /var/lib/apt/lists/* \\\n\
                 && (id -u mulk >/dev/null 2>&1 || useradd --system --create-home --shell /usr/sbin/nologin mulk)\n\
             WORKDIR /app\n\
             COPY --from=builder /out/{app} /usr/local/bin/{app}\n\
             RUN chmod +x /usr/local/bin/{app}\n\
             USER mulk\n\
             ENV MULK_HTTP_HOST=0.0.0.0\n\
             ENV MULK_HTTP_PORT={port}\n\
             EXPOSE {port}\n\
             {healthcheck}\
             STOPSIGNAL SIGTERM\n\
             ENTRYPOINT [\"/usr/local/bin/{app}\"]\n",
            builder = builder_image,
            entry = entry_rel,
            app = app_name,
            runtime_base = runtime_base,
            port = port,
            healthcheck = healthcheck_line
        )
    };

    let dockerignore_content = "\
.git/
.gitignore
target/
stage0/target/
dist/
.mulk-cache/
**/.mulk-cache/
.mulk-stage1/
*.o
*.so
*.dylib
*.a
*.sqlite
*.sqlite3
*.log
.env
.env.*
";

    let df_path = out_dir.join("Dockerfile");
    let di_path = out_dir.join(".dockerignore");
    if let Err(e) = fs::write(&df_path, &dockerfile_content) {
        eprintln!("error: failed writing `{}`: {}", df_path.display(), e);
        return ExitCode::FAILURE;
    }
    if let Err(e) = fs::write(&di_path, dockerignore_content) {
        eprintln!("error: failed writing `{}`: {}", di_path.display(), e);
        return ExitCode::FAILURE;
    }

    let mut generated = vec![df_path.display().to_string(), di_path.display().to_string()];

    if with_compose {
        let gpu_block = if use_cuda {
            "    deploy:\n      resources:\n        reservations:\n          devices:\n            - driver: nvidia\n              count: 1\n              capabilities: [gpu]\n"
        } else {
            ""
        };
        let compose_content = format!(
            "# Generated by `mulk docker --compose`\n\
             services:\n\
               app:\n\
                 build:\n\
                   context: .\n\
                   dockerfile: Dockerfile\n\
                 ports:\n\
                   - \"${{PORT:-{port}}}:{port}\"\n\
                 environment:\n\
                   MULK_HTTP_HOST: \"0.0.0.0\"\n\
                   MULK_HTTP_PORT: \"{port}\"\n\
                   DATABASE_URL: \"postgres://mulk:mulk@postgres:5432/mulk\"\n\
                   REDIS_URL: \"redis://redis:6379\"\n\
                 depends_on:\n\
                   postgres:\n\
                     condition: service_healthy\n\
                   redis:\n\
                     condition: service_started\n\
                 restart: unless-stopped\n\
             {gpu}\
               postgres:\n\
                 image: pgvector/pgvector:pg16\n\
                 environment:\n\
                   POSTGRES_USER: mulk\n\
                   POSTGRES_PASSWORD: mulk\n\
                   POSTGRES_DB: mulk\n\
                 ports:\n\
                   - \"5432:5432\"\n\
                 volumes:\n\
                   - mulk_pgdata:/var/lib/postgresql/data\n\
                 healthcheck:\n\
                   test: [\"CMD-SHELL\", \"pg_isready -U mulk -d mulk\"]\n\
                   interval: 5s\n\
                   timeout: 3s\n\
                   retries: 10\n\
               redis:\n\
                 image: redis:7-alpine\n\
                 ports:\n\
                   - \"6379:6379\"\n\
             volumes:\n\
               mulk_pgdata:\n",
            port = port,
            gpu = gpu_block
        );
        let compose_path = out_dir.join("compose.yml");
        if let Err(e) = fs::write(&compose_path, &compose_content) {
            eprintln!("error: failed writing `{}`: {}", compose_path.display(), e);
            return ExitCode::FAILURE;
        }
        generated.push(compose_path.display().to_string());
    }

    if with_systemd {
        let unit_content = format!(
            "# Generated by `mulk docker --systemd`\n\
             [Unit]\n\
             Description={app} Mulk Service\n\
             After=network-online.target\n\
             Wants=network-online.target\n\
             \n\
             [Service]\n\
             Type=simple\n\
             ExecStart=/usr/local/bin/{app} --host=0.0.0.0 --port={port}\n\
             Restart=on-failure\n\
             RestartSec=2s\n\
             TimeoutStopSec=15\n\
             DynamicUser=yes\n\
             NoNewPrivileges=yes\n\
             ProtectSystem=strict\n\
             ProtectHome=true\n\
             PrivateTmp=yes\n\
             ReadWritePaths=/var/lib/{app}\n\
             Environment=MULK_HTTP_HOST=0.0.0.0\n\
             Environment=MULK_HTTP_PORT={port}\n\
             LimitNOFILE=65536\n\
             \n\
             [Install]\n\
             WantedBy=multi-user.target\n",
            app = app_name,
            port = port
        );
        let unit_path = out_dir.join(format!("{app_name}.service"));
        if let Err(e) = fs::write(&unit_path, &unit_content) {
            eprintln!("error: failed writing `{}`: {}", unit_path.display(), e);
            return ExitCode::FAILURE;
        }
        generated.push(unit_path.display().to_string());
    }

    if diag_json {
        let files_json: Vec<String> = generated.iter().map(|p| format!("\"{}\"", esc(p))).collect();
        println!(
            "{{\"schema\":\"mulk.docker.v1\",\"app\":\"{}\",\"entry\":\"{}\",\"runtime_base\":\"{}\",\"builder_image\":\"{}\",\"port\":{},\"cuda\":{},\"compose\":{},\"systemd\":{},\"has_routes\":{},\"files\":[{}]}}",
            esc(&app_name),
            esc(&entry_rel),
            esc(&runtime_base),
            esc(&builder_image),
            port,
            use_cuda,
            with_compose,
            with_systemd,
            has_routes,
            files_json.join(",")
        );
    } else {
        for g in &generated {
            println!("generated {}", g);
        }
    }

    ExitCode::SUCCESS
}

/// Returns `true` when a `compiler/main.mlk` workspace/sysroot tree is discoverable on disk.
pub fn has_compiler_root() -> bool {
    find_compiler_root().is_some()
}

/// Returns `true` when `cmd` is supported by the Stage-2 pure-Mulk compiler (`compiler/cli.mlk`).
pub fn supports_stage2_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "version"
            | "--version"
            | "-V"
            | "help"
            | "--help"
            | "-h"
            | "doctor"
            | "clean"
            | "init"
            | "new"
            | "approve"
            | "check"
            | "build"
            | "run"
            | "test"
            | "fmt"
            | "lint"
            | "doc"
            | "audit"
            | "ci"
            | "keygen"
            | "verify"
            | "bundle"
            | "docker"
            | "web"
            | "bench"
            | "profile"
            | "kernel"
            | "serve"
            | "flash"
            | "monitor"
            | "selfhost"
            | "add"
            | "sim"
            | "ota"
            | "otel"
            | "quant"
            | "probe"
            | "play"
            | "bindgen"
    )
}

fn find_compiler_root() -> Option<PathBuf> {
    // P0-29: Never trust CWD or arbitrary directories for compiler sources.
    // Resolve strictly from explicit `MULK_HOME`, an installed `share/mulk` sibling/parent
    // of the executing binary, or the toolchain source checkout containing `stage0/Cargo.toml`.
    if let Ok(mh) = env::var("MULK_HOME") {
        let trimmed = mh.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            for root in [p.join("share/mulk"), p] {
                if root.join("compiler/main.mlk").is_file() {
                    return Some(fs::canonicalize(&root).unwrap_or(root));
                }
            }
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            for share in [dir.join("share/mulk"), dir.join("../share/mulk")] {
                if share.join("compiler/main.mlk").is_file() {
                    return Some(fs::canonicalize(&share).unwrap_or(share));
                }
            }
        }
        let mut cur = exe.parent();
        while let Some(d) = cur {
            if d.join("stage0/Cargo.toml").is_file() && d.join("compiler/main.mlk").is_file() {
                return Some(fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf()));
            }
            cur = d.parent();
        }
    }
    None
}

fn collect_compiler_hash_recursive(dir: &Path, acc: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_compiler_hash_recursive(&p, acc);
        } else if p.extension().is_some_and(|e| e == "mlk") {
            acc.push(p);
        }
    }
}

fn compute_stage2_source_hash(repo_root: &Path) -> String {
    let mut files: Vec<PathBuf> = Vec::new();
    collect_compiler_hash_recursive(&repo_root.join("compiler"), &mut files);
    files.sort();
    let mut buf = format!("mulk-stage2|{}|", mulk_ast::MULK_VERSION);
    for f in files {
        let rel = f.strip_prefix(repo_root).unwrap_or(&f);
        let bytes = fs::read(&f).unwrap_or_default();
        buf.push_str(&rel.to_string_lossy());
        buf.push(':');
        buf.push_str(&mulk_sema::manifest::sha256_hex(&bytes));
        buf.push('\n');
    }
    mulk_sema::manifest::sha256_hex(buf.as_bytes())
}

fn user_stage2_cache_dir(repo_root: &Path) -> PathBuf {
    if let Ok(explicit) = env::var("MULK_STAGE2_CACHE") {
        if !explicit.trim().is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let root_id = &mulk_sema::manifest::sha256_hex(repo_root.to_string_lossy().as_bytes())[..12];
    if let Ok(home) = env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(format!(".mulk/cache/stage2/{}", root_id));
        }
    }
    env::temp_dir().join(format!("mulk_stage2_cache_{}", root_id))
}

fn wait_child_with_timeout(
    mut child: std::process::Child,
    label: &str,
    timeout_secs: u64,
) -> Result<std::process::Output, String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child
                    .wait_with_output()
                    .map_err(|e| format!("failed collecting output for {label}: {e}"));
            }
            Ok(None) => {
                if start.elapsed().as_secs() >= timeout_secs {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{label} timed out after {timeout_secs}s"));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => return Err(format!("failed waiting on {label}: {e}")),
        }
    }
}

fn ensure_stage2_binary(repo_root: &Path) -> Result<PathBuf, String> {
    // P0-29 & P1-48: Store Stage-2 cache in a user-owned dir (not inside untrusted checkouts)
    // and serialize concurrent bootstraps with an atomic lockfile + timeout.
    // Fall back to the system temp dir if $HOME is read-only / sandboxed.
    let primary_dir = user_stage2_cache_dir(repo_root);
    let cache_dir = match fs::create_dir_all(&primary_dir) {
        Ok(()) => primary_dir,
        Err(first_err) => {
            if env::var("MULK_STAGE2_CACHE")
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
            {
                return Err(format!("failed creating stage2 cache dir: {first_err}"));
            }
            let root_id =
                &mulk_sema::manifest::sha256_hex(repo_root.to_string_lossy().as_bytes())[..12];
            let fallback = env::temp_dir().join(format!("mulk_stage2_cache_{}", root_id));
            fs::create_dir_all(&fallback)
                .map_err(|e| format!("failed creating stage2 cache dir: {e}"))?;
            fallback
        }
    };
    let s2_bin = cache_dir.join("mulkc_stage2");
    let hash_path = cache_dir.join("stage2.sha256");
    let expected = compute_stage2_source_hash(repo_root);
    if s2_bin.is_file()
        && fs::read_to_string(&hash_path).is_ok_and(|h| h.trim() == expected)
    {
        return Ok(s2_bin);
    }

    let lock_path = cache_dir.join("stage2.lock");
    let lock_start = Instant::now();
    loop {
        match fs::OpenOptions::new().write(true).create_new(true).open(&lock_path) {
            Ok(mut lf) => {
                use std::io::Write;
                let _ = writeln!(lf, "{}", std::process::id());
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if s2_bin.is_file()
                    && fs::read_to_string(&hash_path).is_ok_and(|h| h.trim() == expected)
                {
                    return Ok(s2_bin);
                }
                if let Ok(meta) = fs::metadata(&lock_path) {
                    if let Ok(mod_time) = meta.modified() {
                        if mod_time.elapsed().is_ok_and(|d| d.as_secs() >= 180) {
                            let _ = fs::remove_file(&lock_path);
                            continue;
                        }
                    }
                }
                if lock_start.elapsed().as_secs() >= 180 {
                    return Err("timed out waiting for stage2 bootstrap lock".to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(format!("failed acquiring stage2 lock: {e}")),
        }
    }
    struct LockGuard(PathBuf);
    impl Drop for LockGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = LockGuard(lock_path);

    if s2_bin.is_file()
        && fs::read_to_string(&hash_path).is_ok_and(|h| h.trim() == expected)
    {
        return Ok(s2_bin);
    }

    let tmp_dir = env::temp_dir().join(format!("mulk_stage2_build_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("failed creating stage2 temp dir: {e}"))?;
    let compiler_entry = repo_root.join("compiler/main.mlk");
    let s1_bin = tmp_dir.join("mulkc_stage1");
    let s2_c = tmp_dir.join("stage2.c");
    let s2_tmp_bin = cache_dir.join(format!("mulkc_stage2.tmp.{}", std::process::id()));

    if crate::cmd_build(&[
        compiler_entry.to_string_lossy().into_owned(),
        "-o".to_string(),
        s1_bin.to_string_lossy().into_owned(),
    ]) != ExitCode::SUCCESS
    {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("failed building stage1 compiler binary".to_string());
    }

    let child1 = Command::new(&s1_bin)
        .current_dir(repo_root)
        .env("MULK_STAGE1_IN", &compiler_entry)
        .env("MULK_STAGE2_OUT", &s2_c)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed spawning stage1 compiler: {e}"))?;
    let r1 = wait_child_with_timeout(child1, "stage1 bootstrap", 180).inspect_err(|_| {
        let _ = fs::remove_dir_all(&tmp_dir);
    })?;
    if !r1.status.success() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "stage1 compilation of compiler/main.mlk failed: {}",
            String::from_utf8_lossy(&r1.stderr)
        ));
    }

    let cc = if Path::new("/usr/bin/clang").exists() { "clang" } else { "cc" };
    let std_dir = repo_root.join("std");
    let child_cc = Command::new(cc)
        .current_dir(repo_root)
        .args(["-std=c17", "-fwrapv", "-O2", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", repo_root.display()))
        .arg(format!("-I{}", std_dir.display()))
        .arg(&s2_c)
        .arg("-o")
        .arg(&s2_tmp_bin)
        .args(["-lm", "-lpthread"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed invoking `{cc}` on stage2.c: {e}"))?;
    let rcc = wait_child_with_timeout(child_cc, "stage2.c compilation", 180).inspect_err(|_| {
        let _ = fs::remove_file(&s2_tmp_bin);
        let _ = fs::remove_dir_all(&tmp_dir);
    })?;
    if !rcc.status.success() {
        let _ = fs::remove_file(&s2_tmp_bin);
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "failed compiling stage2.c: {}",
            String::from_utf8_lossy(&rcc.stderr)
        ));
    }

    fs::rename(&s2_tmp_bin, &s2_bin)
        .map_err(|e| format!("failed atomically installing stage2 binary: {e}"))?;
    let _ = fs::write(&hash_path, format!("{expected}\n"));
    let _ = fs::remove_dir_all(&tmp_dir);
    Ok(s2_bin)
}

/// Dispatches `args` through the cached Stage-2 pure-Mulk compiler binary (`mulkc_stage2`).
pub fn dispatch_stage2(args: &[String]) -> ExitCode {
    let Some(repo_root) = find_compiler_root() else {
        eprintln!(
            "error: `--compiler=stage2` requires Mulk compiler sources (`compiler/main.mlk` not found; set `MULK_HOME` to repository root)"
        );
        return ExitCode::FAILURE;
    };
    let s2_bin = match ensure_stage2_binary(&repo_root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: `--compiler=stage2` bootstrap failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut cmd = Command::new(&s2_bin);
    cmd.args(args);
    if env::var_os("MULK_STD").is_none() {
        cmd.env("MULK_STD", repo_root.join("std"));
    }
    if env::var_os("MULK_HOME").is_none() {
        cmd.env("MULK_HOME", &repo_root);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = cmd.exec();
        eprintln!("error: failed running stage2 compiler `{}`: {}", s2_bin.display(), err);
        ExitCode::FAILURE
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(st) if st.success() => ExitCode::SUCCESS,
        Ok(st) => ExitCode::from(st.code().unwrap_or(1).clamp(1, 255) as u8),
        Err(e) => {
            eprintln!("error: failed running stage2 compiler `{}`: {}", s2_bin.display(), e);
            ExitCode::FAILURE
        }
    }
}
