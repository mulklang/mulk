mod alpha6;
mod dap;
mod db_cli;
mod md_preview;
mod tools;
mod web_cli;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use mulk_ast::{
    Diagnostic, Item, Module, OwnershipMode, Severity, SourceFile, dump_module_ast,
    format_diagnostics_human, format_diagnostics_json, format_module,
};
use mulk_codegen::{
    emit_c23_program_with_options, emit_capability_audit, emit_cyclonedx_sbom,
    emit_mlir, emit_multi_bom_audit, emit_multi_bom_audit_program, emit_native_object, emit_ptx, emit_spirv,
    format_mulk_ir, is_baremetal_target, lower_to_mulk_ir, resolve_target_triple,
    try_emit_llvm_ir, try_emit_standalone_elf64, try_emit_wasm_wasip3, try_emit_wat_wasip3,
    validate_wasm_module, verify_mulk_ir,
};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;
use mulk_sema::imports::{
    collect_c_header_info_for_modules, collect_c_header_symbols_and_wcets_for_modules,
    collect_search_roots as sema_collect_search_roots, find_workspace_root,
};
use mulk_sema::analyze_program_for_target_with_c_info;
use mulk_sema::ed25519;
use mulk_sema::manifest::{
    check_dependency_policy, check_vex_advisory, emit_cyclonedx_vex, parse_manifest,
    render_lockfile, render_signed_release_provenance, sha256_hex, verify_lockfile,
    verify_release_provenance_with_key,
};

pub(crate) const VERSION: &str = mulk_ast::MULK_VERSION;

fn main() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let mut cli_compiler: Option<String> = None;
    let mut args: Vec<String> = Vec::with_capacity(raw_args.len());
    for a in raw_args {
        if let Some(val) = a.strip_prefix("--compiler=") {
            cli_compiler = Some(val.to_string());
        } else {
            args.push(a);
        }
    }
    let compiler_explicit = cli_compiler.is_some();
    let compiler_mode = cli_compiler
        .or_else(|| env::var("MULK_COMPILER").ok())
        .unwrap_or_else(|| "stage2".to_string());
    match compiler_mode.as_str() {
        "stage0" | "" => {}
        "stage2" => {
            if let Some(first) = args.first() {
                let force_stage0_diff = !compiler_explicit
                    && (!alpha6::has_compiler_root()
                        || first == "selfhost"
                        || (first == "build"
                            && args.iter().any(|a| {
                                a == "--emit-llvm"
                                    || a == "--emit-wasm"
                                    || a == "--emit-wat"
                                    || a.contains("wasm32")
                                    || a.contains("freebsd")
                            }))
                        || (first == "build"
                            && args.iter().any(|a| a == "--emit-native-obj")
                            && args.iter().any(|a| a.contains("windows"))));
                if !force_stage0_diff && alpha6::supports_stage2_cmd(first) {
                    return alpha6::dispatch_stage2(&args);
                }
                if compiler_explicit {
                    eprintln!(
                        "error: subcommand `{}` is not yet supported by `--compiler=stage2`",
                        first
                    );
                    return ExitCode::FAILURE;
                }
            }
        }
        other => {
            eprintln!(
                "error: unknown `--compiler` backend `{}` (expected `stage0` or `stage2`)",
                other
            );
            return ExitCode::FAILURE;
        }
    }
    if args.is_empty() {
        print_help();
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "help" | "--help" | "-h" => {
            print_help();
            ExitCode::SUCCESS
        }
        "version" | "--version" | "-V" => {
            println!("mulk {}", VERSION);
            ExitCode::SUCCESS
        }
        "init" => cmd_init(&args[1..]),
        "new" => alpha6::cmd_new(&args[1..]),
        "add" => alpha6::cmd_add(&args[1..]),
        "clean" => cmd_clean(),
        "uninstall" => cmd_uninstall(&args[1..]),
        "doctor" => cmd_doctor(),
        "check" => cmd_check(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "test" => cmd_test(&args[1..]),
        "bench" => cmd_bench(&args[1..]),
        "profile" => tools::cmd_profile(&args[1..]),
        "debug" | "dap" => dap::cmd_debug(&args[1..]),
        "sim" => alpha6::cmd_sim(&args[1..]),
        "db" => db_cli::cmd_db(&args[1..]),
        "web" => web_cli::cmd_web(&args[1..]),
        "kernel" => alpha6::cmd_kernel(&args[1..]),
        "serve" => alpha6::cmd_serve(&args[1..]),
        "ota" => alpha6::cmd_ota(&args[1..]),
        "otel" => alpha6::cmd_otel(&args[1..]),
        "selfhost" => alpha6::cmd_selfhost(&args[1..]),
        "bindgen" => tools::cmd_bindgen(&args[1..]),
        "audit" => cmd_audit(&args[1..]),
        "doc" => cmd_doc(&args[1..]),
        "md" => md_preview::cmd_md(&args[1..]),
        "preview" => md_preview::cmd_preview(&args[1..]),
        "lint" => tools::cmd_lint(&args[1..]),
        "ci" => tools::cmd_ci(&args[1..]),
        "mcp" => tools::cmd_mcp(&args[1..]),
        "quant" => tools::cmd_quant(&args[1..]),
        "probe" => tools::cmd_probe(&args[1..]),
        "flash" => tools::cmd_flash(&args[1..]),
        "monitor" => tools::cmd_monitor(&args[1..]),
        "play" => tools::cmd_play(&args[1..]),
        "approve" => cmd_approve(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "bundle" => cmd_bundle(&args[1..]),
        "keygen" => cmd_keygen(&args[1..]),
        "docker" => alpha6::cmd_docker(&args[1..]),
        other => {
            eprintln!("error: unknown command `{}`\n", other);
            print_help();
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "\
Mulk Unified CLI (`mulk {}`)

USAGE:
    mulk <COMMAND> [OPTIONS]

COMMANDS:
    init [name]                 Initialize a new Mulk project (`Mulk.toml` + `src/main.mlk`)
    new <name> [--edition=2027] Create a new Mulk project (`Mulk.toml`, `Mulk.lock`, `.env`, `src/main.mlk`)
    add <org/pkg> [options]     Add a verified MulkHub package & check CycloneDX VEX advisories
    check <file.mlk> [options]  Lex, parse, and verify capabilities, secrets, units & RT
    fmt <file.mlk...> [options] Format `.mlk` source files canonically
    build <file.mlk> [options]  Verify and compile `.mlk` to a standalone native binary
    run <file.mlk>              Verify, compile, and execute a `.mlk` program
    test [path...] [--diag=json] Verify, compile, and execute `.mlk` test targets
    bench [--diag=json]         Run synthetic C loop harness or benchmark <file.mlk>
    profile <file.mlk> [opt]    Profile WCET contracts and measure execution latency
    debug <file.mlk> [opt]      [preview] Start `MulkDbg` DAP server (`--check`, `--allow-secrets`)
    sim <file.mlk> [options]    [preview] Run tick simulation harness (`--ticks=N`, `--fault=`)
    db <subcmd> [options]       Relational migrations & schema CLI (`diff`, `migrate`, `rollback`, `verify`, `pull`, `seed`)
    web <subcmd> <file.mlk>     Emit static OpenAPI 3.1, MCP tool schemas, and A2A Agent Cards
    ota <file.mlk> [options]    Build signed atomic A/B OTA firmware bundle (`--slot=A|B`, `--canary=`)
    otel <file.mlk> [options]   Emit OpenTelemetry OTLP trace spans & WCET metrics
    selfhost [--diag=json]      Verify self-hosting: stage2 == stage3 fixed point, plus lex/parse/fmt/run-output parity with stage 0
    bindgen <file.mlk> [-o dir] Export C (.h), Python (.py), and TypeScript (.d.ts) FFI bindings
    audit [file.mlk] [--diag=json] Audit manifest lockfile, capabilities, and Multi-BOM (SBOM/CBOM/ML-BOM/HBOM)
    doc <path...> [options]     Generate Markdown/HTML/preview API docs, verify docstrings or check examples (`-o`, `--html`, `--preview`, `--json`, `--check`, `--test`)
    md <render|check|preview> <file.md> Native GFM Markdown renderer, snippet/link checker & live SSE browser preview
    preview <file.md> [opts]    Start native live-reload HTTP/SSE preview server for a `.md` file (`--port=4321`, `--open`)
    lint [path...] [options]    Lint `.mlk` capability hygiene, secrets & fmt (`--write`, `--diag=json`)
    ci [path...] [--diag=json]  Run single-pass zero-trust CI gate (manifest, check, test)
    mcp                         Start Model Context Protocol (MCP) JSON-RPC server on stdio
    quant <file.mlk> [options]  Quantize `Tensor` shapes (`--dtype=int8|fp16`) & report footprint
    kernel <file.mlk> [--diag=json] Emit & verify GPU/NPU compute kernels (MLIR/PTX/SPIR-V)
    serve <file.mlk> [--port=8080] [--host=0.0.0.0] Compile and serve declared HTTP/web routes
    docker <file.mlk|dir> [opts] Generate multi-stage Ubuntu Dockerfile, .dockerignore & compose.yml
    probe [--diag=json]         Probe host GPU/NPU, SocketCAN-FD, JTAG/SWD (`probe-rs`) & RTT
    flash <file.mlk> [options]  [preview] Verify WCET & flash/dry-run bare-metal image (`--target=`, `--dry-run`)
    monitor <file.mlk> [opt]    Monitor real-time fieldbus/RTT frames (`--ticks=N`, `--diag=json`)
    play <file.mlk> [--diag=json] [preview] Run host program & emit `wasm32-wasip3` build (`MulkPlay`)
    clean                       Remove build artifacts (`target/`, `.mulk-cache/`)
    uninstall [options]         Remove installed `~/.mulk`, binaries, cache & shell PATH entries
    doctor                      Check host OS/CPU, C/LLVM, GPU/NPU, and CAN/JTAG tools
    approve [--lock|--check]    Audit `Mulk.toml` zero-trust policies and `Mulk.lock`
    verify <binary> [--pub-key=] Verify release binary, SBOM, audit & Ed25519 signature
    bundle <file.mlk> [-o path] Create air-gapped enterprise release tarball (`.tar.gz`)
    keygen [-o prefix]          Generate an Ed25519 release signing keypair (`.key`/`.pub`)
    version                     Print CLI version

CHECK / BUILD / FMT OPTIONS:
    --dump-ast                  Print parsed AST to stdout
    --dump-tokens               Print lexed tokens to stdout
    --diag=json                 Emit structured JSON diagnostics for AI agents
    --release                   Emit optimized binary + CycloneDX SBOM, Multi-BOM, audit & provenance
    --debug                     Emit DWARF debug information (`-g`) for LLDB/GDB/DAP
    --sign-key=<file.key>       Sign `--release` provenance with an Ed25519 key
    --emit-ir                   Verify and emit typed MulkIR (`.mulkir`) alongside build
    --emit-llvm                 Emit LLVM IR (`.ll`) alongside native build
    --emit-mlir                 Emit MLIR `linalg`/`tensor` IR (`.mlir`) alongside build
    --emit-ptx                  Emit NVIDIA PTX GPU kernel assembly (`.ptx`) alongside build
    --emit-spirv                Emit open SPIR-V compute assembly (`.spvasm`) alongside build
    --emit-wasm                 Emit `wasm32-wasip3` binary & WAT (`.wasm` / `.wat`) alongside build
    --emit-native-obj           Emit direct ARM64/x86_64/RISC-V Mach-O/ELF `.o` without clang
    --emit-standalone-elf       Emit zero-linker static ET_EXEC ELF64 Linux binary (`.elf`)
    --target=<triple>           Target triple (`x86_64-linux`, `aarch64-linux`, `x86_64-macos`, `aarch64-macos`, `thumbv8m`, `riscv64`, `wasm32-wasip3`)
    --compiler=<stage0|stage2>  Select compiler driver (`stage2` default pure-Mulk self-hosted CLI; `stage0` bootstrap driver; env `MULK_COMPILER`)
    --profile=<name>            Build profile (`freestanding` omits libc/OS headers and routes HAL via board hooks)
    --linker=<tool>             Cross-compiler driver or linker (`aarch64-linux-gnu-gcc`, `zig`, `ld.lld`, etc.; env `MULK_LINKER`)
    --sysroot=<dir>             Target sysroot directory for cross-linking (env `MULK_SYSROOT`)
    -o <path>                   Output binary path for `mulk build`
    --check                     Verify formatting without modifying files (`mulk fmt`)
    --stdout                    Print formatted output to stdout (`mulk fmt`)",
        VERSION
    );
}

fn cmd_init(args: &[String]) -> ExitCode {
    alpha6::scaffold_project("init", args, false, false)
}

fn cmd_clean() -> ExitCode {
    let dirs = [".mulk-cache", "target"];
    let mut removed = 0usize;
    for dir in dirs {
        let p = Path::new(dir);
        if p.exists() {
            match fs::remove_dir_all(p) {
                Ok(()) => {
                    println!("removed {}", p.display());
                    removed += 1;
                }
                Err(e) => {
                    eprintln!("error: failed to remove `{}`: {}", p.display(), e);
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    if removed == 0 {
        println!("clean: no build artifacts found");
    }
    ExitCode::SUCCESS
}

fn cmd_uninstall(args: &[String]) -> ExitCode {
    let mut dry_run = false;
    let mut explicit_prefix: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => {}
            "--prefix" => {
                if i + 1 >= args.len() {
                    eprintln!("error: missing directory after `--prefix`");
                    return ExitCode::FAILURE;
                }
                explicit_prefix = Some(args[i + 1].clone());
                i += 1;
            }
            a if a.starts_with("--prefix=") => {
                explicit_prefix = Some(a["--prefix=".len()..].to_string());
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk uninstall`", flag);
                return ExitCode::FAILURE;
            }
            other => {
                eprintln!("error: unexpected argument `{}` for `mulk uninstall`", other);
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let prefixes = collect_uninstall_prefixes(explicit_prefix.as_deref());
    let mut removed_count = 0usize;

    for prefix in &prefixes {
        match clean_install_prefix(prefix, dry_run, &mut removed_count) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("error: {}", e);
                return ExitCode::FAILURE;
            }
        }
    }

    if explicit_prefix.is_none() {
        if let Err(e) = clean_cargo_bins(dry_run, &mut removed_count) {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
        if let Err(e) = clean_editor_extensions(dry_run, &mut removed_count) {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
    }

    let local_cache = Path::new(".mulk-cache");
    if local_cache.exists() {
        if dry_run {
            println!("[dry-run] would remove {}", local_cache.display());
        } else if let Err(e) = fs::remove_dir_all(local_cache) {
            eprintln!("error: failed to remove `{}`: {}", local_cache.display(), e);
            return ExitCode::FAILURE;
        } else {
            println!("removed {}", local_cache.display());
        }
        removed_count += 1;
    }

    match clean_shell_profiles(&prefixes, dry_run, &mut removed_count) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
    }

    if removed_count == 0 {
        println!("uninstall: no installed Mulk files or shell entries found");
    } else if dry_run {
        println!("dry-run complete ({} item(s) matched)", removed_count);
    } else {
        println!("Mulk uninstalled cleanly ({} item(s) removed/updated).", removed_count);
    }
    ExitCode::SUCCESS
}

fn collect_uninstall_prefixes(explicit: Option<&str>) -> Vec<PathBuf> {
    let mut prefixes = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !prefixes.contains(&p) {
            prefixes.push(p);
        }
    };

    if let Some(p) = explicit {
        push_unique(PathBuf::from(p));
        return prefixes;
    }

    for var in ["MULK_INSTALL", "MULK_HOME"] {
        if let Ok(val) = env::var(var) {
            if !val.is_empty() {
                push_unique(PathBuf::from(val));
            }
        }
    }

    if let Ok(exe) = env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            if bin_dir.file_name().and_then(|s| s.to_str()) == Some("bin") {
                if let Some(prefix) = bin_dir.parent() {
                    let is_mulk_prefix = prefix.file_name().and_then(|s| s.to_str()) == Some(".mulk")
                        || prefix.join("share/mulk").exists()
                        || prefix.join("env").is_file();
                    if is_mulk_prefix {
                        push_unique(prefix.to_path_buf());
                    }
                }
            }
        }
    }

    if let Ok(home) = env::var("HOME") {
        push_unique(PathBuf::from(home).join(".mulk"));
    }

    prefixes
}

fn remove_path_item(path: &Path, dry_run: bool, count: &mut usize) -> Result<(), String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if dry_run {
        println!("[dry-run] would remove {}", path.display());
    } else if meta.file_type().is_symlink() || !meta.is_dir() {
        fs::remove_file(path)
            .map_err(|e| format!("failed to remove `{}`: {}", path.display(), e))?;
        println!("removed {}", path.display());
    } else {
        fs::remove_dir_all(path)
            .map_err(|e| format!("failed to remove `{}`: {}", path.display(), e))?;
        println!("removed {}", path.display());
    }
    *count += 1;
    Ok(())
}

fn clean_install_prefix(prefix: &Path, dry_run: bool, count: &mut usize) -> Result<(), String> {
    if !prefix.exists() {
        return Ok(());
    }
    let is_dedicated_dot_mulk = prefix.file_name().and_then(|s| s.to_str()) == Some(".mulk");
    if is_dedicated_dot_mulk {
        return remove_path_item(prefix, dry_run, count);
    }

    for rel in [
        "bin/mulk",
        "bin/mulk.exe",
        "bin/mulk-lsp",
        "bin/mulk-lsp.exe",
        "share/mulk",
        "env",
    ] {
        remove_path_item(&prefix.join(rel), dry_run, count)?;
    }
    Ok(())
}

fn clean_cargo_bins(dry_run: bool, count: &mut usize) -> Result<(), String> {
    let cargo_bin = env::var("CARGO_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".cargo")))
        .map(|d| d.join("bin"));

    if let Some(bin_dir) = cargo_bin {
        for name in ["mulk", "mulk.exe", "mulk-lsp", "mulk-lsp.exe"] {
            remove_path_item(&bin_dir.join(name), dry_run, count)?;
        }
    }
    Ok(())
}

fn clean_editor_extensions(dry_run: bool, count: &mut usize) -> Result<(), String> {
    if let Ok(home) = env::var("HOME") {
        let h = PathBuf::from(home);
        for rel in [
            ".antigravity-ide/extensions/mulk-lang",
            ".vscode/extensions/mulk-lang",
            ".cursor/extensions/mulk-lang",
        ] {
            remove_path_item(&h.join(rel), dry_run, count)?;
        }
    }
    Ok(())
}

fn is_mulk_profile_line(line: &str, prefixes: &[PathBuf]) -> bool {
    let trimmed = line.trim();
    if trimmed == "# Mulk" || trimmed == "# MulkLang" || trimmed == "# Mulk environment setup" {
        return true;
    }
    if trimmed.contains("MULK_HOME=")
        || trimmed.contains("/.mulk/env")
        || trimmed.contains("/.mulk/bin")
    {
        return true;
    }
    for prefix in prefixes {
        let env_str = prefix.join("env").to_string_lossy().into_owned();
        let bin_str = prefix.join("bin").to_string_lossy().into_owned();
        if trimmed.contains(&env_str) || trimmed.contains(&bin_str) {
            return true;
        }
    }
    false
}

fn strip_mulk_rc_lines(content: &str, prefixes: &[PathBuf]) -> (String, bool) {
    let lines: Vec<&str> = content.lines().collect();
    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());
    let mut changed = false;

    for line in &lines {
        if is_mulk_profile_line(line, prefixes) {
            if matches!(line.trim(), "# Mulk" | "# MulkLang")
                && kept.last().is_some_and(|prev| prev.trim().is_empty())
            {
                kept.pop();
            }
            changed = true;
        } else {
            kept.push(line);
        }
    }

    if !changed {
        return (content.to_string(), false);
    }

    let mut out = kept.join("\n");
    if content.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    (out, true)
}

fn clean_shell_profiles(prefixes: &[PathBuf], dry_run: bool, count: &mut usize) -> Result<(), String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(zdotdir) = env::var("ZDOTDIR") {
        if !zdotdir.is_empty() {
            candidates.push(PathBuf::from(&zdotdir).join(".zshrc"));
            candidates.push(PathBuf::from(&zdotdir).join(".zshenv"));
            candidates.push(PathBuf::from(&zdotdir).join(".zprofile"));
        }
    }
    if let Ok(home) = env::var("HOME") {
        let h = PathBuf::from(&home);
        for rel in [
            ".zshrc",
            ".zshenv",
            ".zprofile",
            ".bashrc",
            ".bash_profile",
            ".profile",
        ] {
            candidates.push(h.join(rel));
        }
        let xdg = env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| h.join(".config"));
        candidates.push(xdg.join("fish/config.fish"));
    }

    let mut seen = std::collections::HashSet::new();
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen.insert(canon) {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let (updated, changed) = strip_mulk_rc_lines(&content, prefixes);
        if changed {
            if dry_run {
                println!("[dry-run] would clean Mulk PATH entries from {}", path.display());
            } else {
                fs::write(&path, updated)
                    .map_err(|e| format!("failed to update `{}`: {}", path.display(), e))?;
                println!("cleaned shell profile {}", path.display());
            }
            *count += 1;
        }
    }
    Ok(())
}

fn cmd_doctor() -> ExitCode {
    println!("Mulk Toolchain Doctor (mulk {})", VERSION);
    println!("==========================================");

    let cpus = std::thread::available_parallelism()
        .map(|n| n.get().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    println!(
        "[ok] Host OS/Arch       : {}-{} ({} logical cores)",
        env::consts::OS,
        env::consts::ARCH,
        cpus
    );

    report_tool("C compiler (clang)", "clang", &["--version"]);
    report_tool("C compiler (gcc)", "gcc", &["--version"]);
    report_tool("Stage-0 Rust", "rustc", &["--version"]);
    report_tool("LLVM (llc)", "llc", &["--version"]);

    // GPU / NPU checks
    if env::consts::OS == "macos" && env::consts::ARCH == "aarch64" {
        println!("[ok] Accelerator        : Apple Silicon unified memory (Metal / ANE host)");
    } else if probe_command("nvidia-smi", &["--query-gpu=name", "--format=csv,noheader"])
        .is_some()
    {
        let name = probe_command("nvidia-smi", &["--query-gpu=name", "--format=csv,noheader"])
            .unwrap_or_default();
        println!("[ok] Accelerator        : NVIDIA GPU ({})", name.trim());
    } else {
        println!("[info] Accelerator      : No CUDA/NPU CLI detected (CPU fallback active)");
    }

    // SocketCAN / JTAG checks
    if env::consts::OS == "linux" {
        let can_present = Path::new("/sys/class/net/can0").exists();
        if can_present {
            println!("[ok] SocketCAN          : can0 interface detected");
        } else {
            println!("[info] SocketCAN        : no can0 interface active (use vcan0 for simulation)");
        }
    } else {
        println!("[info] SocketCAN        : Linux-only kernel subsystem (simulation mode on {})", env::consts::OS);
    }

    report_tool_optional("JTAG / SWD (probe-rs)", "probe-rs", &["--version"]);
    report_tool_optional("JTAG / SWD (openocd)", "openocd", &["--version"]);

    if let Some(active_std) = mulk_sema::imports::find_toolchain_std_root() {
        println!("[ok] Mulk trusted std   : {}", active_std.display());
        let mut alt_roots: Vec<PathBuf> = Vec::new();
        if let Ok(mh) = env::var("MULK_HOME") {
            let p1 = PathBuf::from(&mh).join("share/mulk/std");
            let p2 = PathBuf::from(&mh).join("std");
            for p in [p1, p2] {
                if p.is_dir() {
                    if let Ok(cp) = fs::canonicalize(&p) {
                        if cp != active_std && !alt_roots.contains(&cp) {
                            alt_roots.push(cp);
                        }
                    }
                }
            }
        }
        if let Ok(home) = env::var("HOME") {
            let dp = PathBuf::from(home).join(".mulk/share/mulk/std");
            if dp.is_dir() {
                if let Ok(cp) = fs::canonicalize(&dp) {
                    if cp != active_std && !alt_roots.contains(&cp) {
                        alt_roots.push(cp);
                    }
                }
            }
        }
        for alt in alt_roots {
            println!(
                "[warn] Alternate std    : {} (inactive; active std root is {})",
                alt.display(),
                active_std.display()
            );
        }
    } else if let Some(sysroot) = find_std_sysroot(Path::new(".")) {
        println!("[ok] Mulk sysroot (std) : {}", sysroot.display());
    } else {
        println!("[info] Mulk sysroot     : no bundled `std/` found (set MULK_STD or install full archive)");
    }

    ExitCode::SUCCESS
}

fn report_tool(label: &str, bin: &str, args: &[&str]) {
    if let Some(first_line) = probe_command(bin, args) {
        println!("[ok] {:<19}: {}", label, first_line.trim());
    } else {
        println!("[warn] {:<17}: `{}` not found in PATH", label, bin);
    }
}

fn report_tool_optional(label: &str, bin: &str, args: &[&str]) {
    if let Some(first_line) = probe_command(bin, args) {
        println!("[ok] {:<19}: {}", label, first_line.trim());
    } else {
        println!("[info] {:<17}: `{}` not installed (optional)", label, bin);
    }
}

fn probe_command(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next().unwrap_or("").to_string();
    if first.is_empty() {
        let err_text = String::from_utf8_lossy(&out.stderr);
        Some(err_text.lines().next().unwrap_or("available").to_string())
    } else {
        Some(first)
    }
}

fn cmd_approve(args: &[String]) -> ExitCode {
    let mut write_lock = false;
    let mut check_lock = false;
    for arg in args {
        match arg.as_str() {
            "--lock" | "--force" => write_lock = true,
            "--check" => check_lock = true,
            "--help" | "-h" => {
                println!("USAGE:\n    mulk approve [--lock | --force | --check]\n\nVerifies `Mulk.toml` security policy and `Mulk.lock` (use `--lock` or `--force` to regenerate `Mulk.lock`).");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown flag `{}` for `mulk approve`", other);
                return ExitCode::FAILURE;
            }
        }
    }

    let manifest_path = Path::new("Mulk.toml");
    if !manifest_path.exists() {
        eprintln!("error: `Mulk.toml` not found in current directory");
        return ExitCode::FAILURE;
    }
    let content = match fs::read_to_string(manifest_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: failed to read `Mulk.toml`: {}", e);
            return ExitCode::FAILURE;
        }
    };

    let mf = match parse_manifest(&content) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::FAILURE;
        }
    };

    if mf.allow_build_scripts {
        eprintln!("error[E0502]: `Mulk.toml` must set `allowBuildScripts = false` under [security]");
        return ExitCode::FAILURE;
    }

    let lock_path = Path::new("Mulk.lock");
    if write_lock {
        let lock_text = render_lockfile(&content, &mf);
        if let Err(e) = fs::write(lock_path, lock_text) {
            eprintln!("error: failed to write `Mulk.lock`: {}", e);
            return ExitCode::FAILURE;
        }
        println!("wrote `Mulk.lock` (SHA-256 policy digest locked)");
    } else if check_lock || lock_path.exists() {
        let lock_src = match fs::read_to_string(lock_path) {
            Ok(s) => s,
            Err(_) => {
                eprintln!("error[E0503]: `Mulk.lock` missing; run `mulk approve --lock`");
                return ExitCode::FAILURE;
            }
        };
        if let Err(msg) = verify_lockfile(&content, &mf, &lock_src) {
            if let Some((code, rest)) = msg.split_once(": ") {
                if code.starts_with('E') {
                    eprintln!("error[{}]: {}", code, rest);
                    return ExitCode::FAILURE;
                }
            }
            eprintln!("error[{}]", msg);
            return ExitCode::FAILURE;
        }
    }

    if !mf.require_signed_packages {
        eprintln!(
            "warning: `requireSignedPackages = false` disables signature verification; release builds require `requireSignedPackages = true`"
        );
    }

    println!(
        "ok: package `{}` zero-trust policy verified (allowBuildScripts = false, requireSignedPackages = {})",
        mf.package_name, mf.require_signed_packages
    );
    for dep in &mf.dependencies {
        let caps = if dep.allow.is_empty() {
            "pure (allow = [])".to_string()
        } else {
            format!("allow = [{}]", dep.allow.join(", "))
        };
        println!(
            "  approved dep `{}` ({} @ {}): {}",
            dep.name, dep.from, dep.version, caps
        );
    }
    ExitCode::SUCCESS
}

fn cmd_check(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut dep_name: Option<String> = None;
    let mut target: Option<String> = None;
    let mut dump_ast = false;
    let mut dump_tokens = false;
    let mut diag_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dump-ast" => dump_ast = true,
            "--dump-tokens" => dump_tokens = true,
            "--diag=json" => diag_json = true,
            arg if arg.starts_with("--target=") => {
                target = Some(arg["--target=".len()..].to_string());
            }
            "--dep" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `--dep` requires a dependency name");
                    return ExitCode::FAILURE;
                }
                dep_name = Some(args[i + 1].clone());
                i += 1;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}`", flag);
                return ExitCode::FAILURE;
            }
            path => {
                if file_path.is_some() {
                    eprintln!("error: multiple input files specified (`{}`)", path);
                    return ExitCode::FAILURE;
                }
                file_path = Some(path.to_string());
            }
        }
        i += 1;
    }

    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk check`");
        return ExitCode::FAILURE;
    };

    let src = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to read `{}`: {}", path, e);
            return ExitCode::FAILURE;
        }
    };

    let source = SourceFile::new(0, &path, src);
    let lex = tokenize(&source);

    if dump_tokens {
        for tok in &lex.tokens {
            println!(
                "{}:{}:{} {:?} ({:?})",
                source.path, tok.span.line, tok.span.col, tok.kind, tok.lexeme
            );
        }
    }

    let parsed = parse_tokens(&lex.tokens);
    if dump_ast {
        print!("{}", dump_module_ast(&parsed.module));
    }

    let (sema, wcet_ns, target_name, _imported, import_diags) =
        analyze_module_with_context(&path, &parsed.module, target.as_deref());

    let mut all_diags: Vec<Diagnostic> = Vec::new();
    all_diags.extend(lex.diagnostics);
    all_diags.extend(parsed.diagnostics);
    all_diags.extend(import_diags);
    all_diags.extend(sema.diagnostics);

    if let Some(dep_key) = dep_name {
        if let Ok(toml_src) = fs::read_to_string("Mulk.toml") {
            match parse_manifest(&toml_src) {
                Ok(mf) => {
                    if let Some(dep) = mf.dependencies.iter().find(|d| d.name == dep_key) {
                        check_dependency_policy(dep, &parsed.module, &mut all_diags);
                    } else {
                        eprintln!("error: dependency `{}` not declared in `Mulk.toml`", dep_key);
                        return ExitCode::FAILURE;
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    return ExitCode::FAILURE;
                }
            }
        } else {
            eprintln!("error: `Mulk.toml` not found for `--dep` check");
            return ExitCode::FAILURE;
        }
    }

    let has_errors = all_diags.iter().any(|d| d.severity == Severity::Error);

    if diag_json {
        print!("{}", format_diagnostics_json(&all_diags, &source));
    } else if !all_diags.is_empty() {
        eprint!("{}", format_diagnostics_human(&all_diags, &source));
    } else if !dump_ast && !dump_tokens {
        if let Some(ns) = wcet_ns {
            println!(
                "ok: `{}` verified (0 errors, {} top-level items, target: `{}`, WCET_est: {} ns)",
                source.path,
                parsed.module.items.len(),
                target_name,
                ns
            );
        } else {
            println!(
                "ok: `{}` verified (0 errors, {} top-level items)",
                source.path,
                parsed.module.items.len()
            );
        }
        for (fn_name, origin) in &sema.trusted_declassifiers {
            println!("  trusted declassifier: {} <- {}", fn_name, origin);
        }
    }

    if has_errors {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

pub(crate) fn check_pipeline_with_imports(
    path: &str,
) -> Result<(SourceFile, Module, Vec<Module>, Vec<Diagnostic>), ExitCode> {
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to read `{}`: {}", path, e);
            return Err(ExitCode::FAILURE);
        }
    };
    let source = SourceFile::new(0, path, src);
    let lex = tokenize(&source);
    let parsed = parse_tokens(&lex.tokens);
    let (sema, _wcet, _target, imported, import_diags) =
        analyze_module_with_context(path, &parsed.module, None);

    let mut all_diags = Vec::new();
    all_diags.extend(lex.diagnostics);
    all_diags.extend(parsed.diagnostics);
    all_diags.extend(import_diags);
    all_diags.extend(sema.diagnostics);

    Ok((source, parsed.module, imported, all_diags))
}

pub(crate) fn check_pipeline(path: &str) -> Result<(SourceFile, Module, Vec<Diagnostic>), ExitCode> {
    let (source, module, _imported, diags) = check_pipeline_with_imports(path)?;
    Ok((source, module, diags))
}

pub(crate) fn analyze_module_with_context(
    entry_path: &str,
    module: &Module,
    target: Option<&str>,
) -> (mulk_sema::SemaResult, Option<u64>, &'static str, Vec<Module>, Vec<Diagnostic>) {
    let entry_owned: Option<Module>;
    let entry_mod = if module.source_file.is_some() {
        module
    } else {
        let mut cloned = module.clone();
        cloned.source_file = Some(entry_path.to_string());
        entry_owned = Some(cloned);
        entry_owned.as_ref().unwrap()
    };
    let workspace_root = find_workspace_root(entry_path);
    let search_roots = sema_collect_search_roots(&workspace_root);
    let (imported, import_diags) = resolve_module_imports_checked(entry_path, &search_roots, entry_mod);
    let (c_symbols, c_wcets, c_ret_types) =
        collect_c_header_info_for_modules(entry_path, &search_roots, entry_mod, &imported);
    let (sema, wcet_ns, tname) = analyze_program_for_target_with_c_info(
        entry_mod,
        &imported,
        target,
        &c_symbols,
        &c_wcets,
        &c_ret_types,
    );
    (sema, wcet_ns, tname, imported, import_diags)
}

pub(crate) struct FullAnalysisContext {
    pub sema: mulk_sema::SemaResult,
    pub wcet_ns: Option<u64>,
    pub target_name: &'static str,
    pub imported: Vec<Module>,
    pub import_diags: Vec<Diagnostic>,
    pub c_ret_types: std::collections::HashMap<String, Option<mulk_ast::CProtoRetType>>,
}

pub(crate) fn analyze_module_with_full_context(
    entry_path: &str,
    module: &Module,
    target: Option<&str>,
) -> FullAnalysisContext {
    let entry_owned: Option<Module>;
    let entry_mod = if module.source_file.is_some() {
        module
    } else {
        let mut cloned = module.clone();
        cloned.source_file = Some(entry_path.to_string());
        entry_owned = Some(cloned);
        entry_owned.as_ref().unwrap()
    };
    let workspace_root = find_workspace_root(entry_path);
    let search_roots = sema_collect_search_roots(&workspace_root);
    let (imported, import_diags) = resolve_module_imports_checked(entry_path, &search_roots, entry_mod);
    let (c_symbols, c_wcets, c_ret_types) =
        collect_c_header_info_for_modules(entry_path, &search_roots, entry_mod, &imported);
    let (sema, wcet_ns, target_name) = analyze_program_for_target_with_c_info(
        entry_mod,
        &imported,
        target,
        &c_symbols,
        &c_wcets,
        &c_ret_types,
    );
    FullAnalysisContext {
        sema,
        wcet_ns,
        target_name,
        imported,
        import_diags,
        c_ret_types,
    }
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    let mut check_only = false;
    let mut to_stdout = false;
    let mut files = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--check" => check_only = true,
            "--stdout" => to_stdout = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk fmt`", flag);
                return ExitCode::FAILURE;
            }
            path => files.push(path.to_string()),
        }
    }

    if files.is_empty() {
        eprintln!("error: missing `<file.mlk>` argument for `mulk fmt`");
        return ExitCode::FAILURE;
    }

    let mut unformatted_count = 0usize;
    for path in &files {
        let src = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: failed to read `{}`: {}", path, e);
                return ExitCode::FAILURE;
            }
        };
        let source = SourceFile::new(0, path, src.clone());
        let lex = tokenize(&source);
        let parsed = parse_tokens(&lex.tokens);
        if !lex.diagnostics.is_empty() || !parsed.diagnostics.is_empty() {
            let mut diags = lex.diagnostics;
            diags.extend(parsed.diagnostics);
            eprint!("{}", format_diagnostics_human(&diags, &source));
            return ExitCode::FAILURE;
        }
        let formatted = format_module(&source, &parsed.module);
        if to_stdout {
            print!("{}", formatted);
        } else if check_only {
            if formatted != src {
                eprintln!("fmt check failed: `{}` is not canonically formatted", path);
                unformatted_count += 1;
            }
        } else if formatted != src {
            if let Err(e) = fs::write(path, &formatted) {
                eprintln!("error: failed to write `{}`: {}", path, e);
                return ExitCode::FAILURE;
            }
            println!("formatted {}", path);
        }
    }

    if check_only && unformatted_count > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_native(
    path: &str,
    out_path: Option<&str>,
    release: bool,
    diag_json: bool,
    emit_llvm: bool,
    emit_mlir_flag: bool,
    emit_ptx_flag: bool,
    emit_spirv_flag: bool,
    emit_native_obj_flag: bool,
    emit_standalone_elf_flag: bool,
    sign_key_path: Option<&str>,
    target: Option<&str>,
) -> Result<PathBuf, ExitCode> {
    build_native_inner(
        path,
        out_path,
        release,
        false,
        false,
        diag_json,
        false,
        emit_llvm,
        emit_mlir_flag,
        emit_ptx_flag,
        emit_spirv_flag,
        false,
        emit_native_obj_flag,
        emit_standalone_elf_flag,
        sign_key_path,
        target,
        None,
        None,
        false,
    )
}

pub(crate) fn build_native_debug(path: &str, out_path: Option<&str>) -> Result<PathBuf, ExitCode> {
    build_native_inner(
        path,
        out_path,
        false,
        true,
        false,
        false,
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
        None,
        None,
        false,
    )
}

#[derive(Debug, Clone)]
enum CrossLinkerSpec {
    ClangTarget { bin: String, use_lld: bool },
    TargetGcc { bin: String },
    ZigCc { bin: String, zig_target: String },
    RawLinker { bin: String },
}

fn triple_to_zig_target(triple: &str) -> Option<&'static str> {
    match triple {
        "x86_64-unknown-linux-gnu" => Some("x86_64-linux-gnu"),
        "aarch64-unknown-linux-gnu" => Some("aarch64-linux-gnu"),
        "x86_64-unknown-linux-musl" => Some("x86_64-linux-musl"),
        "aarch64-unknown-linux-musl" => Some("aarch64-linux-musl"),
        "x86_64-unknown-freebsd" => Some("x86_64-freebsd"),
        "aarch64-unknown-freebsd" => Some("aarch64-freebsd"),
        "x86_64-pc-windows-msvc" => Some("x86_64-windows-msvc"),
        "x86_64-pc-windows-gnu" => Some("x86_64-windows-gnu"),
        "aarch64-pc-windows-msvc" => Some("aarch64-windows-msvc"),
        "aarch64-pc-windows-gnu" => Some("aarch64-windows-gnu"),
        "riscv64-unknown-linux-gnu" => Some("riscv64-linux-gnu"),
        "thumbv8m.main-none-eabi" => Some("thumb-freestanding-eabi"),
        "riscv32-unknown-none-elf" => Some("riscv32-freestanding-none"),
        "x86_64-apple-darwin" => Some("x86_64-macos-none"),
        "arm64-apple-darwin" => Some("aarch64-macos-none"),
        _ => None,
    }
}

fn triple_gcc_candidates(triple: &str) -> &'static [&'static str] {
    match triple {
        "x86_64-unknown-linux-gnu" => &["x86_64-linux-gnu-gcc", "x86_64-unknown-linux-gnu-gcc"],
        "aarch64-unknown-linux-gnu" => &["aarch64-linux-gnu-gcc", "aarch64-unknown-linux-gnu-gcc"],
        "x86_64-unknown-linux-musl" => &["x86_64-linux-musl-gcc", "musl-gcc"],
        "aarch64-unknown-linux-musl" => &["aarch64-linux-musl-gcc"],
        "x86_64-unknown-freebsd" => &["x86_64-unknown-freebsd-gcc", "x86_64-freebsd-gcc"],
        "aarch64-unknown-freebsd" => &["aarch64-unknown-freebsd-gcc", "aarch64-freebsd-gcc"],
        "x86_64-pc-windows-gnu" => &["x86_64-w64-mingw32-gcc"],
        "aarch64-pc-windows-gnu" => &["aarch64-w64-mingw32-gcc"],
        "riscv64-unknown-linux-gnu" => &["riscv64-linux-gnu-gcc", "riscv64-unknown-linux-gnu-gcc"],
        "thumbv8m.main-none-eabi" => &["arm-none-eabi-gcc"],
        "riscv32-unknown-none-elf" => &["riscv32-unknown-elf-gcc", "riscv64-unknown-elf-gcc"],
        _ => &[],
    }
}

fn append_target_link_libs(cmd: &mut Command, triple: &str) {
    if triple.contains("-none-") {
        return;
    }
    if triple.contains("windows") {
        if triple.contains("-gnu") {
            cmd.arg("-lm").arg("-lpthread");
        }
        cmd.arg("-lws2_32").arg("-ladvapi32").arg("-lkernel32");
        return;
    }
    cmd.arg("-lm").arg("-lpthread");
    if triple.contains("linux") && !triple.contains("musl") {
        cmd.arg("-ldl");
    }
}

fn resolve_cross_linker(
    triple: &str,
    host_triple: &str,
    cc: &str,
    explicit_linker: Option<&str>,
    sysroot: Option<&str>,
) -> Option<CrossLinkerSpec> {
    if let Some(explicit) = explicit_linker.filter(|s| !s.is_empty()) {
        let base = Path::new(explicit)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(explicit)
            .to_ascii_lowercase();
        if base == "zig" || base.starts_with("zig-") {
            let zt = triple_to_zig_target(triple).unwrap_or(triple).to_string();
            return Some(CrossLinkerSpec::ZigCc {
                bin: explicit.to_string(),
                zig_target: zt,
            });
        }
        if base.contains("clang") {
            let use_lld = !triple.contains("apple-darwin")
                && sysroot.is_some()
                && probe_command("ld.lld", &["--version"]).is_some();
            return Some(CrossLinkerSpec::ClangTarget {
                bin: explicit.to_string(),
                use_lld,
            });
        }
        if base == "ld" || base == "lld" || base == "ld.lld" || base == "ld64.lld" || base.ends_with("-ld") {
            return Some(CrossLinkerSpec::RawLinker {
                bin: explicit.to_string(),
            });
        }
        return Some(CrossLinkerSpec::TargetGcc {
            bin: explicit.to_string(),
        });
    }

    // Same-OS Apple Darwin cross-arch (e.g., arm64-apple-darwin <-> x86_64-apple-darwin)
    if triple.contains("apple-darwin") && host_triple.contains("apple-darwin") {
        return Some(CrossLinkerSpec::ClangTarget {
            bin: cc.to_string(),
            use_lld: false,
        });
    }

    // Target-prefixed GCC cross-compilers
    for &cand in triple_gcc_candidates(triple) {
        if probe_command(cand, &["--version"]).is_some() {
            return Some(CrossLinkerSpec::TargetGcc {
                bin: cand.to_string(),
            });
        }
    }

    // Zig cross C compiler/linker (`zig cc -target ...`)
    if probe_command("zig", &["version"]).is_some() {
        if let Some(zt) = triple_to_zig_target(triple) {
            return Some(CrossLinkerSpec::ZigCc {
                bin: "zig".to_string(),
                zig_target: zt.to_string(),
            });
        }
    }

    // Clang + lld + explicit sysroot
    if sysroot.is_some() && probe_command("ld.lld", &["--version"]).is_some() {
        return Some(CrossLinkerSpec::ClangTarget {
            bin: cc.to_string(),
            use_lld: true,
        });
    }

    None
}

fn normalize_c_include_dir(p: &Path) -> String {
    let s = p.display().to_string();
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    if cfg!(windows) {
        stripped.replace('\\', "/")
    } else {
        stripped.to_string()
    }
}

fn detect_effective_c_host_triple(cc: &str, host_triple: &'static str) -> &'static str {
    if !cfg!(target_os = "windows") {
        return host_triple;
    }
    static WIN_CC_TRIPLE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    WIN_CC_TRIPLE.get_or_init(|| {
        if let Some(out) = probe_command(cc, &["-dumpmachine"]) {
            let lower = out.to_ascii_lowercase();
            if lower.contains("mingw") || lower.contains("gnu") {
                return if cfg!(target_arch = "aarch64") {
                    "aarch64-pc-windows-gnu"
                } else {
                    "x86_64-pc-windows-gnu"
                };
            }
        }
        host_triple
    })
}

fn configure_common_c_flags(
    cmd: &mut Command,
    opt_flag: &str,
    debug_info: bool,
    search_roots: &[PathBuf],
) {
    cmd.arg("-std=c17").arg("-fwrapv").arg(opt_flag);
    if debug_info {
        cmd.arg("-g").arg("-DMULK_DEBUG=1");
    }
    if let Some(std_parent) = mulk_sema::imports::find_toolchain_std_root()
        .and_then(|r| r.parent().map(|p| p.to_path_buf()))
    {
        cmd.arg(format!("-I{}", normalize_c_include_dir(&std_parent)));
    }
    for root in search_roots {
        cmd.arg(format!("-I{}", normalize_c_include_dir(root)));
    }
    cmd.arg("-I.");
}

fn resolve_quote_include(
    hdr: &str,
    from_dir: Option<&Path>,
    std_parent: Option<&Path>,
    search_roots: &[PathBuf],
) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = from_dir {
        candidates.push(dir.join(hdr));
    }
    if let Some(sp) = std_parent {
        candidates.push(sp.join(hdr));
    }
    for root in search_roots {
        candidates.push(root.join(hdr));
    }
    candidates.push(PathBuf::from(hdr));
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| fs::canonicalize(&p).unwrap_or(p))
}

fn parse_quote_include_line(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let after_hash = trimmed.strip_prefix('#')?.trim_start();
    let after_inc = after_hash.strip_prefix("include")?.trim_start();
    let rest = after_inc.strip_prefix('"')?;
    rest.split('"').next()
}

fn collect_transitive_include_hashes(
    c_src: &str,
    from_dir: Option<&Path>,
    std_parent: Option<&Path>,
    search_roots: &[PathBuf],
    visited: &mut std::collections::HashSet<PathBuf>,
    out: &mut Vec<(String, String)>,
) {
    if visited.len() >= 512 {
        return;
    }
    for line in c_src.lines() {
        let Some(hdr) = parse_quote_include_line(line) else {
            continue;
        };
        let Some(canon) = resolve_quote_include(hdr, from_dir, std_parent, search_roots) else {
            continue;
        };
        if !visited.insert(canon.clone()) {
            continue;
        }
        if let Ok(bytes) = fs::read(&canon) {
            let digest = sha256_hex(&bytes);
            out.push((canon.to_string_lossy().into_owned(), digest));
            let text = String::from_utf8_lossy(&bytes);
            collect_transitive_include_hashes(
                &text,
                canon.parent(),
                std_parent,
                search_roots,
                visited,
                out,
            );
        }
    }
}

fn compute_c_cache_key(
    c_code: &str,
    cc: &str,
    opt_flag: &str,
    debug_info: bool,
    host_triple: &str,
    effective_sysroot: Option<&str>,
    search_roots: &[PathBuf],
) -> String {
    let std_parent = mulk_sema::imports::find_toolchain_std_root()
        .and_then(|r| r.parent().map(|p| p.to_path_buf()));
    let mut key_buf = format!(
        "MULK_OBJ_CACHE_V2|{}|{}|{}|{}|{}|{}|{}",
        env!("CARGO_PKG_VERSION"),
        cc,
        opt_flag,
        debug_info,
        host_triple,
        effective_sysroot.unwrap_or(""),
        std::env::var_os("MULK_C_NO_WERROR").is_some(),
    );
    let mut visited = std::collections::HashSet::new();
    let mut hdr_hashes = Vec::new();
    collect_transitive_include_hashes(
        c_code,
        None,
        std_parent.as_deref(),
        search_roots,
        &mut visited,
        &mut hdr_hashes,
    );
    hdr_hashes.sort();
    for (hdr_path, digest) in hdr_hashes {
        key_buf.push_str(&format!("|{}={}", hdr_path, digest));
    }
    key_buf.push('\n');
    key_buf.push_str(c_code);
    sha256_hex(key_buf.as_bytes())
}

fn parse_makefile_deps(dep_text: &str, exclude_c_file: &Path) -> Vec<PathBuf> {
    let unfolded = dep_text.replace("\\\r\n", " ").replace("\\\n", " ");
    let exclude_canon = fs::canonicalize(exclude_c_file).ok();
    let exclude_norm = exclude_c_file.to_string_lossy().replace('\\', "/");
    let mut deps = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for rule in unfolded.lines() {
        let trimmed = rule.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Skip target up to the Makefile `:` separator (ignoring Windows drive prefixes `C:/` or `C:\`).
        let mut prereq_start = None;
        let bytes = trimmed.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b':' {
                let next_is_sep = bytes
                    .get(i + 1)
                    .is_none_or(|b| matches!(b, b' ' | b'\t'));
                if next_is_sep {
                    prereq_start = Some(i + 1);
                    break;
                }
            }
        }
        let Some(start) = prereq_start else {
            continue;
        };
        let prereqs = &trimmed[start..];
        let mut chars = prereqs.chars().peekable();
        while let Some(&ch) = chars.peek() {
            if ch.is_ascii_whitespace() {
                chars.next();
                continue;
            }
            let mut tok = String::new();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(&next_c) = chars.peek() {
                        if matches!(next_c, ' ' | '#' | '$') {
                            tok.push(next_c);
                            chars.next();
                            continue;
                        }
                    }
                    tok.push('\\');
                } else if c.is_ascii_whitespace() {
                    break;
                } else {
                    tok.push(c);
                }
            }
            if tok.is_empty() {
                continue;
            }
            let tok_norm = tok.replace('\\', "/");
            if tok_norm == exclude_norm {
                continue;
            }
            let p = PathBuf::from(&tok);
            let canon = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if let Some(ref ec) = exclude_canon {
                if &canon == ec {
                    continue;
                }
            }
            if canon.is_file() && seen.insert(canon.clone()) {
                deps.push(canon);
            }
        }
    }
    deps.sort();
    deps
}

fn write_cached_deps_manifest(
    dep_manifest: &Path,
    cache_key: &str,
    deps: &[PathBuf],
) {
    let mut buf = format!("KEY {}\n", cache_key);
    for dep in deps {
        if let Ok(bytes) = fs::read(dep) {
            let digest = sha256_hex(&bytes);
            buf.push_str(&format!("DEP {} {}\n", digest, dep.to_string_lossy()));
        }
    }
    let tmp = dep_manifest.with_extension(format!("deps.tmp.{}", std::process::id()));
    if fs::write(&tmp, buf).is_ok() {
        let _ = fs::rename(&tmp, dep_manifest);
    }
}

fn cached_deps_valid(dep_manifest: &Path, expected_key: &str) -> bool {
    let Ok(raw) = fs::read_to_string(dep_manifest) else {
        return false;
    };
    let mut lines = raw.lines();
    let Some(first) = lines.next() else {
        return false;
    };
    if first.strip_prefix("KEY ") != Some(expected_key) {
        return false;
    }
    for line in lines {
        let Some(rest) = line.strip_prefix("DEP ") else {
            return false;
        };
        let mut parts = rest.splitn(2, ' ');
        let (Some(expected_hash), Some(path_str)) = (parts.next(), parts.next()) else {
            return false;
        };
        let Ok(bytes) = fs::read(path_str) else {
            return false;
        };
        if sha256_hex(&bytes) != expected_hash {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn write_cached_module_meta(
    mod_dir: &Path,
    imported_modules: &[Module],
    main_module: &Module,
    stem: &str,
    source_path: &str,
    cache_key: &str,
    cached_obj: &Path,
    opt_flag: &str,
    debug_info: bool,
    host_triple: &str,
) {
    let pid = std::process::id();
    for (idx, m) in imported_modules
        .iter()
        .chain(std::iter::once(main_module))
        .enumerate()
    {
        let mod_name = m
            .path
            .as_ref()
            .map(|p| p.path.join("."))
            .unwrap_or_else(|| format!("{}_{}", stem, idx));
        let safe_name = mod_name.replace(['/', '\\', ':', ' '], "_");
        let meta_path = mod_dir.join(format!("{}.meta.json", safe_name));
        let tmp_meta = mod_dir.join(format!("{}.{}.meta.tmp", safe_name, pid));
        let meta_json = format!(
            "{{\"module\":\"{}\",\"source\":\"{}\",\"cache_key\":\"{}\",\"object\":\"{}\",\"opt\":\"{}\",\"debug\":{},\"target\":\"{}\"}}\n",
            mod_name.replace('"', "\\\""),
            source_path.replace('"', "\\\""),
            cache_key,
            cached_obj.display().to_string().replace('"', "\\\""),
            opt_flag,
            debug_info,
            host_triple,
        );
        if fs::write(&tmp_meta, meta_json).is_ok() {
            let _ = fs::rename(&tmp_meta, &meta_path);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_native_inner(
    path: &str,
    out_path: Option<&str>,
    release: bool,
    debug_info: bool,
    no_cache: bool,
    diag_json: bool,
    emit_ir: bool,
    emit_llvm: bool,
    emit_mlir_flag: bool,
    emit_ptx_flag: bool,
    emit_spirv_flag: bool,
    emit_wasm_flag: bool,
    emit_native_obj_flag: bool,
    emit_standalone_elf_flag: bool,
    sign_key_path: Option<&str>,
    target: Option<&str>,
    linker_opt: Option<&str>,
    sysroot_opt: Option<&str>,
    freestanding_profile: bool,
) -> Result<PathBuf, ExitCode> {
    let (source, module, diags) = check_pipeline(path)?;
    let has_errors = diags.iter().any(|d| d.severity == Severity::Error);
    if has_errors {
        if diag_json {
            print!("{}", format_diagnostics_json(&diags, &source));
        } else {
            eprint!("{}", format_diagnostics_human(&diags, &source));
        }
        return Err(ExitCode::FAILURE);
    }

    let stem = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mulk_out".to_string());

    let cache_dir = Path::new(".mulk-cache");
    if let Err(e) = fs::create_dir_all(cache_dir) {
        eprintln!("error: failed to create `.mulk-cache`: {}", e);
        return Err(ExitCode::FAILURE);
    }

    let workspace_root = find_workspace_root(path);
    let search_roots = collect_search_roots(&workspace_root);
    let imported_modules = resolve_module_imports(path, &search_roots, &module);

    let bin_path = match out_path {
        Some(o) => PathBuf::from(o),
        None => cache_dir.join(&stem),
    };

    let mulk_ir = lower_to_mulk_ir(&module, &imported_modules, target);
    if let Err(ir_errs) = verify_mulk_ir(&mulk_ir, &module, &imported_modules) {
        eprintln!(
            "error[E9000]: MulkIR pre-backend verifier failed for `{}`:\n  {}",
            path,
            ir_errs.join("\n  ")
        );
        return Err(ExitCode::FAILURE);
    }
    if emit_ir {
        let ir_path = PathBuf::from(format!("{}.mulkir", bin_path.display()));
        if let Err(e) = fs::write(&ir_path, format_mulk_ir(&mulk_ir)) {
            eprintln!("error: failed to write `{}`: {}", ir_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    let cc = if probe_command("clang", &["--version"]).is_some() {
        "clang"
    } else {
        "cc"
    };
    let host_triple = resolve_target_triple(None);
    let llvm_target = target.or_else(|| {
        if cfg!(target_os = "windows") {
            Some(detect_effective_c_host_triple(cc, host_triple))
        } else {
            None
        }
    });

    if emit_llvm {
        let ll_path = PathBuf::from(format!("{}.ll", bin_path.display()));
        let ll_code = match try_emit_llvm_ir(&module, &imported_modules, llvm_target) {
            Ok(code) => code,
            Err(errs) => {
                eprintln!("{}", errs.join("\n"));
                return Err(ExitCode::FAILURE);
            }
        };
        if let Err(e) = fs::write(&ll_path, ll_code) {
            eprintln!("error: failed to write `{}`: {}", ll_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    if emit_mlir_flag {
        let mlir_path = PathBuf::from(format!("{}.mlir", bin_path.display()));
        let mlir_code = emit_mlir(&module, &imported_modules);
        if let Err(e) = fs::write(&mlir_path, mlir_code) {
            eprintln!("error: failed to write `{}`: {}", mlir_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    if emit_ptx_flag {
        let ptx_path = PathBuf::from(format!("{}.ptx", bin_path.display()));
        let ptx_code = emit_ptx(&module, &imported_modules);
        if let Err(e) = fs::write(&ptx_path, ptx_code) {
            eprintln!("error: failed to write `{}`: {}", ptx_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    if emit_spirv_flag {
        let spv_path = PathBuf::from(format!("{}.spvasm", bin_path.display()));
        let spv_code = emit_spirv(&module, &imported_modules);
        if let Err(e) = fs::write(&spv_path, spv_code) {
            eprintln!("error: failed to write `{}`: {}", spv_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    if emit_wasm_flag || target.is_some_and(|t| t.contains("wasm")) {
        let wasm_path = if bin_path.extension().and_then(|e| e.to_str()) == Some("wasm") {
            bin_path.clone()
        } else {
            PathBuf::from(format!("{}.wasm", bin_path.display()))
        };
        let wat_path = wasm_path.with_extension("wat");
        let wasm_bytes = match try_emit_wasm_wasip3(&module) {
            Ok(bytes) => bytes,
            Err(errs) => {
                eprintln!("{}", errs.join("\n"));
                return Err(ExitCode::FAILURE);
            }
        };
        if let Err(verr) = validate_wasm_module(&wasm_bytes) {
            eprintln!("error[E9000]: WebAssembly module validation failed: {}", verr);
            return Err(ExitCode::FAILURE);
        }
        let wat_text = match try_emit_wat_wasip3(&module) {
            Ok(txt) => txt,
            Err(errs) => {
                eprintln!("{}", errs.join("\n"));
                return Err(ExitCode::FAILURE);
            }
        };
        if let Err(e) = fs::write(&wasm_path, &wasm_bytes).and_then(|_| fs::write(&wat_path, &wat_text))
        {
            eprintln!("error: failed to write WASM artifacts: {}", e);
            return Err(ExitCode::FAILURE);
        }
        if probe_command("wasm-tools", &["--version"]).is_some() {
            let vst = Command::new("wasm-tools").args(["validate"]).arg(&wasm_path).output();
            if let Ok(vo) = vst {
                if !vo.status.success() {
                    eprintln!(
                        "error[E9000]: `wasm-tools validate` rejected `{}`:\n{}",
                        wasm_path.display(),
                        String::from_utf8_lossy(&vo.stderr)
                    );
                    return Err(ExitCode::FAILURE);
                }
            }
        } else if probe_command("node", &["--version"]).is_some() {
            let nv = Command::new("node")
                .args([
                    "--input-type=module",
                    "-e",
                    "import fs from 'node:fs'; if (!WebAssembly.validate(fs.readFileSync(process.argv[1]))) process.exit(2);",
                ])
                .arg(&wasm_path)
                .output();
            if let Ok(vo) = nv {
                if !vo.status.success() {
                    eprintln!(
                        "error[E9000]: WebAssembly.validate rejected `{}`:\n{}",
                        wasm_path.display(),
                        String::from_utf8_lossy(&vo.stderr)
                    );
                    return Err(ExitCode::FAILURE);
                }
            }
        }
        if target.is_some_and(|t| t.contains("wasm")) && !emit_llvm && !emit_native_obj_flag {
            return Ok(wasm_path);
        }
    }

    if emit_native_obj_flag {
        let obj_path = PathBuf::from(format!("{}.native.o", bin_path.display()));
        let obj_bytes = emit_native_object(&module, target);
        if let Err(e) = fs::write(&obj_path, obj_bytes) {
            eprintln!("error: failed to write `{}`: {}", obj_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
    }

    if emit_standalone_elf_flag {
        let elf_path = PathBuf::from(format!("{}.elf", bin_path.display()));
        let elf_bytes = match try_emit_standalone_elf64(&module, target) {
            Ok(bytes) => bytes,
            Err(errs) => {
                eprintln!("{}", errs.join("\n"));
                return Err(ExitCode::FAILURE);
            }
        };
        if let Err(e) = fs::write(&elf_path, elf_bytes) {
            eprintln!("error: failed to write `{}`: {}", elf_path.display(), e);
            return Err(ExitCode::FAILURE);
        }
        if !release && !emit_llvm && !emit_native_obj_flag {
            return Ok(bin_path);
        }
    }

    let (_, _, c_ret_types) =
        collect_c_header_info_for_modules(path, &search_roots, &module, &imported_modules);
    let use_freestanding = freestanding_profile || is_baremetal_target(target);
    if use_freestanding && mulk_codegen::modules_use_heap(&imported_modules, &module) {
        eprintln!(
            "error[E0401]: heap allocation (List/Map/Set/Text/Bytes/Own/closure) is forbidden under --profile=freestanding"
        );
        return Err(ExitCode::FAILURE);
    }
    let c_path = cache_dir.join(format!("{}.c", stem));
    let c_compile_path = cache_dir.join(format!("{}.{}.c", stem, std::process::id()));
    let c_code = emit_c23_program_with_options(
        &module,
        &imported_modules,
        Some(path),
        &c_ret_types,
        use_freestanding,
    );
    if let Err(e) = fs::write(&c_path, &c_code).and_then(|_| fs::write(&c_compile_path, &c_code)) {
        let _ = fs::remove_file(&c_compile_path);
        eprintln!("error: failed to write `{}`: {}", c_path.display(), e);
        return Err(ExitCode::FAILURE);
    }

    let cc = if probe_command("clang", &["--version"]).is_some() {
        "clang"
    } else {
        "cc"
    };
    let opt_flag = if release { "-O3" } else { "-O1" };
    let host_triple = resolve_target_triple(None);
    let requested_triple = target.map(|t| resolve_target_triple(Some(t)));
    let env_linker = std::env::var("MULK_LINKER").ok();
    let effective_linker = linker_opt.or(env_linker.as_deref()).filter(|s| !s.is_empty());
    let env_sysroot = std::env::var("MULK_SYSROOT").ok();
    let effective_sysroot = sysroot_opt.or(env_sysroot.as_deref()).filter(|s| !s.is_empty());
    let is_cross = requested_triple.is_some_and(|t| t != host_triple) || effective_linker.is_some();

    let mut compiler_label = cc.to_string();
    let status = if requested_triple == Some("universal-apple-darwin") {
        let has_lipo = Command::new("lipo")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok();
        if !host_triple.contains("apple-darwin") || !has_lipo {
            eprintln!(
                "error: target `universal-apple-darwin` requires a macOS host with Xcode `lipo` (host is `{}`)",
                host_triple
            );
            return Err(ExitCode::FAILURE);
        }
        let wants_obj_only = emit_llvm
            || bin_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "o" || e == "obj");
        let arm_out = cache_dir.join(format!("{}.arm64.slice", stem));
        let x86_out = cache_dir.join(format!("{}.x86_64.slice", stem));
        let build_slice = |slice_triple: &str, out_path: &Path| -> std::io::Result<std::process::ExitStatus> {
            let mut cmd = Command::new(cc);
            configure_common_c_flags(&mut cmd, opt_flag, debug_info, &search_roots);
            cmd.arg(format!("--target={}", slice_triple));
            if let Some(sr) = effective_sysroot {
                cmd.arg(format!("--sysroot={}", sr));
            }
            if wants_obj_only {
                cmd.arg("-c");
            } else {
                append_target_link_libs(&mut cmd, slice_triple);
            }
            cmd.arg(&c_compile_path).arg("-o").arg(out_path).status()
        };
        let s_arm = build_slice("arm64-apple-darwin", &arm_out);
        let s_x86 = match s_arm {
            Ok(st) if st.success() => build_slice("x86_64-apple-darwin", &x86_out),
            other => other,
        };
        let res = match s_x86 {
            Ok(st) if st.success() => Command::new("lipo")
                .arg("-create")
                .arg(&arm_out)
                .arg(&x86_out)
                .arg("-output")
                .arg(&bin_path)
                .status(),
            other => other,
        };
        let _ = fs::remove_file(&arm_out);
        let _ = fs::remove_file(&x86_out);
        res
    } else if is_cross {
        let triple = requested_triple.unwrap_or(host_triple);
        let wants_obj_only = emit_llvm
            || bin_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "o" || e == "obj");
        if wants_obj_only {
            if use_freestanding && !emit_llvm {
                Command::new(cc)
                    .arg("-std=c17")
                    .arg("-fwrapv")
                    .arg("-Wall")
                    .arg("-Wextra")
                    .arg("-Werror")
                    .arg("-ffreestanding")
                    .arg(opt_flag)
                    .arg(format!("--target={}", triple))
                    .arg("-c")
                    .arg(&c_compile_path)
                    .arg("-o")
                    .arg(&bin_path)
                    .status()
            } else {
                let ll_path = cache_dir.join(format!("{}.ll", stem));
                let ll_code = match try_emit_llvm_ir(&module, &imported_modules, target) {
                    Ok(code) => code,
                    Err(errs) => {
                        eprintln!("{}", errs.join("\n"));
                        return Err(ExitCode::FAILURE);
                    }
                };
                if let Err(e) = fs::write(&ll_path, ll_code) {
                    eprintln!("error: failed to write `{}`: {}", ll_path.display(), e);
                    return Err(ExitCode::FAILURE);
                }
                Command::new(cc)
                    .arg("-x")
                    .arg("ir")
                    .arg(opt_flag)
                    .arg("--target=".to_string() + triple)
                    .arg("-c")
                    .arg(&ll_path)
                    .arg("-o")
                    .arg(&bin_path)
                    .status()
            }
        } else if let Some(spec) = resolve_cross_linker(
            triple,
            host_triple,
            cc,
            effective_linker,
            effective_sysroot,
        ) {
            match spec {
                CrossLinkerSpec::ClangTarget { bin, use_lld } => {
                    compiler_label = bin.clone();
                    let mut cmd = Command::new(&bin);
                    configure_common_c_flags(&mut cmd, opt_flag, debug_info, &search_roots);
                    cmd.arg(format!("--target={}", triple));
                    let is_musl = triple.contains("musl");
                    if is_musl {
                        cmd.arg("-static");
                    }
                    if let Some(sr) = effective_sysroot {
                        cmd.arg(format!("--sysroot={}", sr));
                        if triple.contains("linux") && !triple.contains("-none-") && !is_musl {
                            cmd.arg(format!("-Wl,-rpath,{}/usr/lib", sr))
                                .arg(format!("-Wl,-rpath,{}/lib", sr));
                        }
                    }
                    if use_lld {
                        cmd.arg("-fuse-ld=lld");
                    }
                    append_target_link_libs(&mut cmd, triple);
                    cmd.arg(&c_compile_path).arg("-o").arg(&bin_path).status()
                }
                CrossLinkerSpec::TargetGcc { bin } => {
                    compiler_label = bin.clone();
                    let mut cmd = Command::new(&bin);
                    configure_common_c_flags(&mut cmd, opt_flag, debug_info, &search_roots);
                    let is_musl = triple.contains("musl");
                    if is_musl {
                        cmd.arg("-static");
                    }
                    if let Some(sr) = effective_sysroot {
                        cmd.arg(format!("--sysroot={}", sr));
                        if triple.contains("linux") && !triple.contains("-none-") && !is_musl {
                            cmd.arg(format!("-Wl,-rpath,{}/usr/lib", sr))
                                .arg(format!("-Wl,-rpath,{}/lib", sr));
                        }
                    }
                    if !triple.contains("-none-") {
                        append_target_link_libs(&mut cmd, triple);
                    } else if effective_sysroot.is_none() {
                        cmd.arg("-nostdlib");
                    }
                    cmd.arg(&c_compile_path).arg("-o").arg(&bin_path).status()
                }
                CrossLinkerSpec::ZigCc { bin, zig_target } => {
                    compiler_label = format!("{} cc", bin);
                    let mut cmd = Command::new(&bin);
                    cmd.arg("cc").arg("-target").arg(&zig_target);
                    configure_common_c_flags(&mut cmd, opt_flag, debug_info, &search_roots);
                    let is_musl = triple.contains("musl");
                    if is_musl {
                        cmd.arg("-static");
                    }
                    if let Some(sr) = effective_sysroot {
                        cmd.arg(format!("--sysroot={}", sr));
                    }
                    append_target_link_libs(&mut cmd, triple);
                    cmd.arg(&c_compile_path).arg("-o").arg(&bin_path).status()
                }
                CrossLinkerSpec::RawLinker { bin } => {
                    let cross_obj = cache_dir.join(format!("{}.{}.o", stem, triple));
                    let mut cobj = Command::new(cc);
                    configure_common_c_flags(&mut cobj, opt_flag, debug_info, &search_roots);
                    cobj.arg(format!("--target={}", triple))
                        .arg("-c")
                        .arg(&c_compile_path)
                        .arg("-o")
                        .arg(&cross_obj);
                    match cobj.status() {
                        Ok(s) if s.success() => {}
                        Ok(s) => {
                            eprintln!(
                                "error[E9000]: failed to compile cross object `{}` (`{}` exited with {})",
                                cross_obj.display(),
                                cc,
                                s
                            );
                            return Err(ExitCode::FAILURE);
                        }
                        Err(e) => {
                            eprintln!("error: failed to invoke `{}`: {}", cc, e);
                            return Err(ExitCode::FAILURE);
                        }
                    }
                    compiler_label = bin.clone();
                    let mut lcmd = Command::new(&bin);
                    if let Some(sr) = effective_sysroot {
                        lcmd.arg(format!("--sysroot={}", sr));
                    }
                    lcmd.arg(&cross_obj).arg("-o").arg(&bin_path).status()
                }
            }
        } else {
            eprintln!(
                "error: cross-target executable linking for `{}` requires a target linker/sysroot (`--linker=<tool>`, `--sysroot=<dir>`, `<arch>-gcc`, or `zig`); host `{}` can emit relocatable objects (`-o <name>.o`) or `--emit-standalone-elf`",
                triple, host_triple
            );
            return Err(ExitCode::FAILURE);
        }
    } else {
        let obj_dir = cache_dir.join("objects");
        let mod_dir = cache_dir.join("mods");
        let _ = fs::create_dir_all(&obj_dir);
        let _ = fs::create_dir_all(&mod_dir);
        let cache_key = compute_c_cache_key(
            &c_code,
            cc,
            opt_flag,
            debug_info,
            host_triple,
            effective_sysroot,
            &search_roots,
        );
        let key16 = &cache_key[..16];
        let cached_obj = obj_dir.join(format!("{}.{}.o", stem, key16));
        let deps_manifest = obj_dir.join(format!("{}.{}.deps", stem, key16));
        let use_cache = !no_cache && std::env::var_os("MULK_NO_CACHE").is_none();

        let obj_ready = if use_cache && cached_obj.exists() && cached_deps_valid(&deps_manifest, &cache_key) {
            Ok(())
        } else {
            let tmp_obj = obj_dir.join(format!("{}.{}.tmp.{}.o", stem, key16, std::process::id()));
            let tmp_dep = obj_dir.join(format!("{}.{}.tmp.{}.d", stem, key16, std::process::id()));
            let mut c_obj_cmd = Command::new(cc);
            configure_common_c_flags(&mut c_obj_cmd, opt_flag, debug_info, &search_roots);
            if let Some(sr) = effective_sysroot {
                c_obj_cmd.arg(format!("--sysroot={}", sr));
            }
            c_obj_cmd.arg("-Wall").arg("-Wextra");
            if std::env::var_os("MULK_C_NO_WERROR").is_none() {
                c_obj_cmd.arg("-Werror");
            }
            c_obj_cmd
                .arg("-MD")
                .arg("-MF")
                .arg(&tmp_dep)
                .arg("-c")
                .arg(&c_compile_path)
                .arg("-o")
                .arg(&tmp_obj);
            match c_obj_cmd.status() {
                Ok(st) if st.success() => {
                    let parsed_deps = fs::read_to_string(&tmp_dep)
                        .map(|raw| parse_makefile_deps(&raw, &c_compile_path))
                        .unwrap_or_default();
                    let _ = fs::remove_file(&tmp_dep);
                    write_cached_deps_manifest(&deps_manifest, &cache_key, &parsed_deps);
                    let _ = fs::rename(&tmp_obj, &cached_obj);
                    write_cached_module_meta(
                        &mod_dir,
                        &imported_modules,
                        &module,
                        &stem,
                        path,
                        &cache_key,
                        &cached_obj,
                        opt_flag,
                        debug_info,
                        host_triple,
                    );
                    Ok(())
                }
                other => {
                    let _ = fs::remove_file(&tmp_dep);
                    other.map(|_| ())
                }
            }
        };

        match obj_ready {
            Ok(()) if cached_obj.exists() => {
                let mut link_cmd = Command::new(cc);
                link_cmd.arg(opt_flag);
                if debug_info {
                    link_cmd.arg("-g");
                }
                if let Some(sr) = effective_sysroot {
                    link_cmd.arg(format!("--sysroot={}", sr));
                    if cfg!(target_os = "linux") {
                        link_cmd
                            .arg(format!("-Wl,-rpath,{}/usr/lib", sr))
                            .arg(format!("-Wl,-rpath,{}/lib", sr));
                    }
                }
                link_cmd.arg(&cached_obj);
                let link_triple = detect_effective_c_host_triple(cc, host_triple);
                append_target_link_libs(&mut link_cmd, link_triple);
                link_cmd.arg("-o").arg(&bin_path).status()
            }
            Ok(()) => {
                let mut cc_cmd = Command::new(cc);
                configure_common_c_flags(&mut cc_cmd, opt_flag, debug_info, &search_roots);
                if let Some(sr) = effective_sysroot {
                    cc_cmd.arg(format!("--sysroot={}", sr));
                    if cfg!(target_os = "linux") {
                        cc_cmd
                            .arg(format!("-Wl,-rpath,{}/usr/lib", sr))
                            .arg(format!("-Wl,-rpath,{}/lib", sr));
                    }
                }
                cc_cmd.arg("-Wall").arg("-Wextra");
                if std::env::var_os("MULK_C_NO_WERROR").is_none() {
                    cc_cmd.arg("-Werror");
                }
                cc_cmd.arg(&c_compile_path);
                let link_triple = detect_effective_c_host_triple(cc, host_triple);
                append_target_link_libs(&mut cc_cmd, link_triple);
                cc_cmd.arg("-o").arg(&bin_path).status()
            }
            Err(e) => Err(e),
        }
    };
    let _ = fs::remove_file(&c_compile_path);

    match status {
        Ok(st) if st.success() => {
            if release {
                let signing_seed = if let Some(kp) = sign_key_path {
                    match read_hex_32(kp) {
                        Ok(s) => Some(s),
                        Err(e) => {
                            eprintln!("error: {}", e);
                            return Err(ExitCode::FAILURE);
                        }
                    }
                } else {
                    None
                };

                let sbom_path = PathBuf::from(format!("{}.cdx.json", bin_path.display()));
                let audit_path = PathBuf::from(format!("{}.audit.json", bin_path.display()));
                let multibom_path = PathBuf::from(format!("{}.multi-bom.json", bin_path.display()));
                let prov_path = PathBuf::from(format!("{}.provenance.json", bin_path.display()));
                let sbom_str = emit_cyclonedx_sbom(&stem, &module);
                let audit_str = emit_capability_audit(&module);
                let multibom_str = emit_multi_bom_audit(
                    &stem,
                    &module,
                    resolve_target_triple(target),
                );
                let _ = fs::write(&sbom_path, &sbom_str);
                let _ = fs::write(&audit_path, &audit_str);
                let _ = fs::write(&multibom_path, &multibom_str);
                if let Ok(bin_bytes) = fs::read(&bin_path) {
                    let prov_str = render_signed_release_provenance(
                        &bin_bytes,
                        sbom_str.as_bytes(),
                        audit_str.as_bytes(),
                        signing_seed.as_ref(),
                    );
                    let _ = fs::write(&prov_path, prov_str);
                }
            }
            Ok(bin_path)
        }
        Ok(st) => {
            eprintln!(
                "error[E9000]: internal compiler error: C backend failed to compile `{}` (`{}` exited with status {}) — please file a compiler bug report",
                c_path.display(),
                compiler_label,
                st
            );
            Err(ExitCode::FAILURE)
        }
        Err(e) => {
            eprintln!("error: failed to invoke `{}`: {}", compiler_label, e);
            Err(ExitCode::FAILURE)
        }
    }
}

pub(crate) fn cmd_build(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut release = false;
    let mut debug_info = false;
    let mut no_cache = false;
    let mut diag_json = false;
    let mut emit_ir = false;
    let mut emit_llvm = false;
    let mut emit_mlir_flag = false;
    let mut emit_ptx_flag = false;
    let mut emit_spirv_flag = false;
    let mut emit_wasm_flag = false;
    let mut emit_native_obj_flag = false;
    let mut emit_standalone_elf_flag = false;
    let mut sign_key: Option<String> = None;
    let mut target: Option<String> = None;
    let mut linker: Option<String> = None;
    let mut sysroot: Option<String> = None;
    let mut freestanding_profile = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--release" => release = true,
            "--debug" | "-g" => debug_info = true,
            "--no-cache" => no_cache = true,
            "--diag=json" => diag_json = true,
            "--emit-ir" => emit_ir = true,
            "--emit-llvm" => emit_llvm = true,
            "--emit-mlir" => emit_mlir_flag = true,
            "--emit-ptx" => emit_ptx_flag = true,
            "--emit-spirv" => emit_spirv_flag = true,
            "--emit-wasm" => emit_wasm_flag = true,
            "--emit-native-obj" => emit_native_obj_flag = true,
            "--emit-standalone-elf" => emit_standalone_elf_flag = true,
            "--help" | "-h" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            arg if arg.starts_with("--profile=") => {
                let p = &arg["--profile=".len()..];
                if p == "freestanding" {
                    freestanding_profile = true;
                } else {
                    eprintln!("error: unknown `--profile={}` (expected `freestanding`)", p);
                    return ExitCode::FAILURE;
                }
            }
            arg if arg.starts_with("--sign-key=") => {
                sign_key = Some(arg["--sign-key=".len()..].to_string());
            }
            arg if arg.starts_with("--target=") => {
                target = Some(arg["--target=".len()..].to_string());
            }
            arg if arg.starts_with("--linker=") => {
                linker = Some(arg["--linker=".len()..].to_string());
            }
            arg if arg.starts_with("--sysroot=") => {
                sysroot = Some(arg["--sysroot=".len()..].to_string());
            }
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires an output path");
                    return ExitCode::FAILURE;
                }
                out_path = Some(args[i + 1].clone());
                i += 1;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk build`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
        i += 1;
    }

    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk build`");
        return ExitCode::FAILURE;
    };

    match build_native_inner(
        &path,
        out_path.as_deref(),
        release,
        debug_info,
        no_cache,
        diag_json,
        emit_ir,
        emit_llvm,
        emit_mlir_flag,
        emit_ptx_flag,
        emit_spirv_flag,
        emit_wasm_flag,
        emit_native_obj_flag,
        emit_standalone_elf_flag,
        sign_key.as_deref(),
        target.as_deref(),
        linker.as_deref(),
        sysroot.as_deref(),
        freestanding_profile,
    ) {
        Ok(bin) => {
            let mut extras = Vec::new();
            if release {
                extras.push(format!("{}.cdx.json", bin.display()));
                extras.push(format!("{}.audit.json", bin.display()));
                extras.push(format!("{}.multi-bom.json", bin.display()));
                extras.push(format!("{}.provenance.json", bin.display()));
            }
            if emit_ir {
                extras.push(format!("{}.mulkir", bin.display()));
            }
            if emit_llvm {
                extras.push(format!("{}.ll", bin.display()));
            }
            if emit_mlir_flag {
                extras.push(format!("{}.mlir", bin.display()));
            }
            if emit_ptx_flag {
                extras.push(format!("{}.ptx", bin.display()));
            }
            if emit_spirv_flag {
                extras.push(format!("{}.spvasm", bin.display()));
            }
            if emit_wasm_flag || target.as_deref().is_some_and(|t| t.contains("wasm")) {
                let wasm_out = if bin.extension().and_then(|e| e.to_str()) == Some("wasm") {
                    bin.clone()
                } else {
                    PathBuf::from(format!("{}.wasm", bin.display()))
                };
                let wat_out = wasm_out.with_extension("wat");
                if wasm_out != bin {
                    extras.push(wasm_out.display().to_string());
                }
                extras.push(wat_out.display().to_string());
            }
            if emit_native_obj_flag {
                extras.push(format!("{}.native.o", bin.display()));
            }
            if emit_standalone_elf_flag {
                extras.push(format!("{}.elf", bin.display()));
            }
            if extras.is_empty() {
                println!("built `{}`", bin.display());
            } else {
                println!("built `{}` (+ {})", bin.display(), extras.join(", "));
            }
            ExitCode::SUCCESS
        }
        Err(code) => code,
    }
}

fn cmd_verify(args: &[String]) -> ExitCode {
    let mut bin_path_opt: Option<String> = None;
    let mut pub_key_path: Option<String> = None;
    for arg in args {
        if let Some(p) = arg.strip_prefix("--pub-key=") {
            pub_key_path = Some(p.to_string());
        } else if arg.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk verify`", arg);
            return ExitCode::FAILURE;
        } else {
            bin_path_opt = Some(arg.clone());
        }
    }

    let Some(bin_path) = bin_path_opt else {
        eprintln!("error: missing `<binary>` argument for `mulk verify`");
        return ExitCode::FAILURE;
    };

    let expected_pk = if let Some(pkp) = pub_key_path {
        match read_hex_32(&pkp) {
            Ok(pk) => Some(pk),
            Err(e) => {
                eprintln!("error: {}", e);
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    let sbom_path = format!("{}.cdx.json", bin_path);
    let audit_path = format!("{}.audit.json", bin_path);
    let prov_path = format!("{}.provenance.json", bin_path);

    let Ok(bin_bytes) = fs::read(&bin_path) else {
        eprintln!("error: failed to read `{}`", bin_path);
        return ExitCode::FAILURE;
    };
    let Ok(sbom_bytes) = fs::read(&sbom_path) else {
        eprintln!("error: missing SBOM `{}`", sbom_path);
        return ExitCode::FAILURE;
    };
    let Ok(audit_bytes) = fs::read(&audit_path) else {
        eprintln!("error: missing capability audit `{}`", audit_path);
        return ExitCode::FAILURE;
    };
    let Ok(prov_src) = fs::read_to_string(&prov_path) else {
        eprintln!("error: missing provenance `{}`", prov_path);
        return ExitCode::FAILURE;
    };

    match verify_release_provenance_with_key(
        &bin_bytes,
        &sbom_bytes,
        &audit_bytes,
        &prov_src,
        expected_pk.as_ref(),
    ) {
        Ok(()) => {
            let sig_note = if prov_src.contains("ed25519_sig") {
                " + Ed25519 signature"
            } else {
                ""
            };
            println!(
                "ok: verified `{}` (binary + CycloneDX SBOM + audit SHA-256{} match)",
                bin_path, sig_note
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error[{}]", e);
            ExitCode::FAILURE
        }
    }
}

fn read_hex_32(path: &str) -> Result<[u8; 32], String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read key `{}`: {}", path, e))?;
    let bytes = ed25519::from_hex(&text)
        .ok_or_else(|| format!("malformed hex in key `{}`", path))?;
    bytes
        .try_into()
        .map_err(|_| format!("key `{}` must be exactly 32 bytes", path))
}

fn cmd_keygen(args: &[String]) -> ExitCode {
    let mut prefix = "mulk_release".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires a keypair prefix");
                    return ExitCode::FAILURE;
                }
                prefix = args[i + 1].clone();
                i += 1;
            }
            other => {
                eprintln!("error: unknown argument `{}` for `mulk keygen`", other);
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let mut seed = [0u8; 32];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        use std::io::Read;
        if f.read_exact(&mut seed).is_err() {
            eprintln!("error: failed to read random seed from /dev/urandom");
            return ExitCode::FAILURE;
        }
    } else {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1);
        seed = ed25519::sha512(&nanos.to_le_bytes())[0..32].try_into().unwrap();
    }

    let pk = ed25519::public_key_from_seed(&seed);
    let key_path = format!("{}.key", prefix);
    let pub_path = format!("{}.pub", prefix);
    if let Err(e) = fs::write(&key_path, format!("{}\n", ed25519::to_hex(&seed))) {
        eprintln!("error: failed to write `{}`: {}", key_path, e);
        return ExitCode::FAILURE;
    }
    if let Err(e) = fs::write(&pub_path, format!("{}\n", ed25519::to_hex(&pk))) {
        eprintln!("error: failed to write `{}`: {}", pub_path, e);
        return ExitCode::FAILURE;
    }
    println!("generated Ed25519 keypair: `{}` / `{}`", key_path, pub_path);
    ExitCode::SUCCESS
}

fn cmd_bundle(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut out_tar: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires an output tarball path");
                    return ExitCode::FAILURE;
                }
                out_tar = Some(args[i + 1].clone());
                i += 1;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk bundle`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
        i += 1;
    }

    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk bundle`");
        return ExitCode::FAILURE;
    };

    let stem = Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mulk_app".to_string());
    let bundle_dir = PathBuf::from(".mulk-cache").join(format!("bundle_{}", stem));
    let _ = fs::remove_dir_all(&bundle_dir);
    if let Err(e) = fs::create_dir_all(&bundle_dir) {
        eprintln!("error: failed to create bundle staging dir: {}", e);
        return ExitCode::FAILURE;
    }

    let bin_out = bundle_dir.join(&stem);
    let built_bin = match build_native(
        &path,
        Some(bin_out.to_str().unwrap()),
        true,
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
        Ok(b) => b,
        Err(code) => return code,
    };

    // Copy Mulk.toml / Mulk.lock if present in workspace root
    let ws_root = find_workspace_root(&path);
    for meta in ["Mulk.toml", "Mulk.lock"] {
        let src = ws_root.join(meta);
        if src.is_file() {
            let _ = fs::copy(src, bundle_dir.join(meta));
        }
    }

    let tar_path = PathBuf::from(out_tar.unwrap_or_else(|| format!("{}.tar.gz", stem)));
    if let Some(parent) = tar_path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    let tar_status = Command::new("tar")
        .arg("-czf")
        .arg(&tar_path)
        .arg("-C")
        .arg(&bundle_dir)
        .arg(".")
        .status();

    match tar_status {
        Ok(st) if st.success() => {
            if let Ok(tar_bytes) = fs::read(&tar_path) {
                let digest = sha256_hex(&tar_bytes);
                let sha_path = PathBuf::from(format!("{}.sha256", tar_path.display()));
                let _ = fs::write(&sha_path, format!("{}  {}\n", digest, tar_path.display()));
                println!(
                    "bundled `{}` (sha256: {}, binary: `{}`)",
                    tar_path.display(),
                    digest,
                    built_bin.file_name().unwrap().to_string_lossy()
                );
            }
            ExitCode::SUCCESS
        }
        Ok(st) => {
            eprintln!("error: `tar` exited with status {}", st);
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: failed to run `tar`: {}", e);
            ExitCode::FAILURE
        }
    }
}

fn cmd_run(args: &[String]) -> ExitCode {
    let mut debug_info = false;
    let mut release = false;
    let mut no_cache = false;
    let mut file_path: Option<String> = None;
    let mut app_args: Vec<String> = Vec::new();
    let mut seen_dash_dash = false;
    for a in args {
        if seen_dash_dash {
            app_args.push(a.clone());
            continue;
        }
        match a.as_str() {
            "--" => seen_dash_dash = true,
            "--help" | "-h" => {
                println!("USAGE:\n    mulk run <file.mlk> [--release] [--debug|-g] [--no-cache] [-- <app-args...>]");
                return ExitCode::SUCCESS;
            }
            "--debug" | "-g" => debug_info = true,
            "--release" => release = true,
            "--no-cache" => no_cache = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk run`", flag);
                return ExitCode::FAILURE;
            }
            p => {
                if file_path.is_none() {
                    file_path = Some(p.to_string());
                } else {
                    app_args.push(p.to_string());
                }
            }
        }
    }
    let Some(path) = file_path.as_deref() else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk run`");
        return ExitCode::FAILURE;
    };
    let stem = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mulk_run".to_string());
    let run_out = format!(".mulk-cache/{}_run_{}", stem, std::process::id());
    let bin = match build_native_inner(
        path,
        Some(&run_out),
        release,
        debug_info,
        no_cache,
        false,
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
        None,
        None,
        false,
    ) {
        Ok(b) => b,
        Err(code) => return code,
    };
    let run_res = match Command::new(&bin).args(&app_args).status() {
        Ok(st) if st.success() => ExitCode::SUCCESS,
        Ok(st) => {
            eprintln!("program `{}` exited with {}", bin.display(), st);
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: failed to run `{}`: {}", bin.display(), e);
            ExitCode::FAILURE
        }
    };
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(format!("{}.c", bin.display()));
    run_res
}

pub(crate) fn collect_mlk_recursive(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().and_then(|s| s.to_str()) == Some("mlk") {
            out.push(path.to_path_buf());
        }
        return;
    }
    if !path.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(path) {
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for child in children {
            collect_mlk_recursive(&child, out);
        }
    }
}

pub(crate) fn json_escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn cmd_test(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut targets: Vec<String> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk test`", flag);
                return ExitCode::FAILURE;
            }
            p => targets.push(p.to_string()),
        }
    }

    let mut files: Vec<PathBuf> = Vec::new();
    if targets.is_empty() {
        for default_dir in ["tests", "examples"] {
            if Path::new(default_dir).exists() {
                collect_mlk_recursive(Path::new(default_dir), &mut files);
            }
        }
        if files.is_empty() && Path::new("src").exists() {
            collect_mlk_recursive(Path::new("src"), &mut files);
        }
    } else {
        for t in &targets {
            collect_mlk_recursive(Path::new(t), &mut files);
        }
    }

    if files.is_empty() {
        eprintln!("error: no `.mlk` files found to test");
        return ExitCode::FAILURE;
    }

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut results: Vec<(String, bool, String)> = Vec::new();

    for (idx, file) in files.iter().enumerate() {
        let file_str = file.to_string_lossy().into_owned();
        let cache_bin = format!(".mulk-cache/mulk_test_{}_{}", std::process::id(), idx);
        match check_pipeline(&file_str) {
            Ok((source, _module, diags)) => {
                let err_diags: Vec<&Diagnostic> = diags
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                    .collect();
                if !err_diags.is_empty() {
                    failed += 1;
                    let msg = err_diags
                        .first()
                        .map(|d| format!("[{}] {}", d.code, d.message))
                        .unwrap_or_else(|| "verification failed".to_string());
                    if !diag_json {
                        eprint!("{}", format_diagnostics_human(&diags, &source));
                        println!("FAIL {}", file_str);
                    }
                    results.push((file_str, false, msg));
                    continue;
                }
            }
            Err(_) => {
                failed += 1;
                if !diag_json {
                    println!("FAIL {} (read error)", file_str);
                }
                results.push((file_str, false, "failed to read file".to_string()));
                continue;
            }
        }

        match build_native(
            &file_str,
            Some(&cache_bin),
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
            Ok(bin) => match Command::new(&bin).env("MULK_RUN_TESTS", "1").output() {
                Ok(out) if out.status.success() => {
                    passed += 1;
                    if !diag_json {
                        println!("ok   {}", file_str);
                    }
                    results.push((file_str, true, "passed".to_string()));
                }
                Ok(out) => {
                    failed += 1;
                    let msg = format!("exited with {}", out.status);
                    if !diag_json {
                        println!("FAIL {} ({})", file_str, msg);
                    }
                    results.push((file_str, false, msg));
                }
                Err(e) => {
                    failed += 1;
                    let msg = format!("failed to execute: {}", e);
                    if !diag_json {
                        println!("FAIL {} ({})", file_str, msg);
                    }
                    results.push((file_str, false, msg));
                }
            },
            Err(_) => {
                failed += 1;
                if !diag_json {
                    println!("FAIL {} (compile error)", file_str);
                }
                results.push((file_str, false, "native build failed".to_string()));
            }
        }
    }

    if diag_json {
        let cases_json: Vec<String> = results
            .iter()
            .map(|(f, ok, msg)| {
                format!(
                    "{{\"file\":\"{}\",\"ok\":{},\"detail\":\"{}\"}}",
                    json_escape_str(f),
                    ok,
                    json_escape_str(msg)
                )
            })
            .collect();
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"test\",\"ok\":{},\"passed\":{},\"failed\":{},\"cases\":[{}]}}",
            failed == 0,
            passed,
            failed,
            cases_json.join(",")
        );
    } else {
        println!(
            "\ntest result: {}. {} passed; {} failed",
            if failed == 0 { "ok" } else { "FAILED" },
            passed,
            failed
        );
    }

    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_bench(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut custom_mlk: Option<String> = None;
    let mut target: Option<String> = None;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            a if a.starts_with("--target=") => {
                target = Some(a["--target=".len()..].to_string());
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk bench`", flag);
                return ExitCode::FAILURE;
            }
            p => custom_mlk = Some(p.to_string()),
        }
    }

    if let Some(file_path) = custom_mlk {
        let mut target_wcet_info = String::new();
        if let Ok(src) = fs::read_to_string(&file_path) {
            let sf = SourceFile::new(0, &file_path, src);
            let parsed = parse_tokens(&tokenize(&sf).tokens);
            let (_, wcet_ns, tname, _, _) =
                analyze_module_with_context(&file_path, &parsed.module, target.as_deref());
            if let Some(ns) = wcet_ns {
                target_wcet_info = format!(",\"wcet_target\":\"{}\",\"wcet_ns\":{}", json_escape_str(tname), ns);
            }
        }
        let cache_bin = ".mulk-cache/mulk_bench_target";
        let bin = match build_native(
            &file_path,
            Some(cache_bin),
            true,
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
            Ok(b) => b,
            Err(code) => return code,
        };
        let iters = 20u32;
        let t0 = std::time::Instant::now();
        for _ in 0..iters {
            match Command::new(&bin).output() {
                Ok(o) if o.status.success() => {}
                Ok(o) => {
                    eprintln!("error: benchmark `{}` failed with {}", file_path, o.status);
                    return ExitCode::FAILURE;
                }
                Err(e) => {
                    eprintln!("error: failed to run `{}`: {}", bin.display(), e);
                    return ExitCode::FAILURE;
                }
            }
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let avg_ms = elapsed_ms / iters as f64;
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"bench\",\"ok\":true,\"target\":\"{}\",\"iterations\":{},\"avg_ms\":{:.3}{}}}",
                json_escape_str(&file_path),
                iters,
                avg_ms,
                target_wcet_info
            );
        } else {
            println!(
                "bench `{}`: {} iterations in {:.2} ms (avg {:.3} ms/run{})",
                file_path,
                iters,
                elapsed_ms,
                avg_ms,
                if target.is_some() {
                    format!(", target={}", target.as_deref().unwrap_or("host"))
                } else {
                    String::new()
                }
            );
        }
        return ExitCode::SUCCESS;
    }

    let bench_mlk = Path::new("benchmarks/ros2-vs-mulk/mulk_2khz_loop.mlk");
    let bench_c = Path::new("benchmarks/ros2-vs-mulk/harness.c");
    if !bench_mlk.is_file() || !bench_c.is_file() {
        eprintln!("error: `benchmarks/ros2-vs-mulk/` not found; pass `<file.mlk>` to benchmark a custom module");
        return ExitCode::FAILURE;
    }

    if build_native(
        bench_mlk.to_str().unwrap(),
        Some(".mulk-cache/mulk_2khz_loop"),
        true,
        false,
        false,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
    )
    .is_err()
    {
        return ExitCode::FAILURE;
    }

    let cc = if probe_command("clang", &["--version"]).is_some() {
        "clang"
    } else {
        "cc"
    };
    let harness_bin = Path::new(".mulk-cache/bench_harness");
    let cc_st = Command::new(cc)
        .args([
            "-O3",
            "-std=c17",
            "-fwrapv",
            "-pthread",
            bench_c.to_str().unwrap(),
            "-lm",
            "-o",
            harness_bin.to_str().unwrap(),
        ])
        .status();
    match cc_st {
        Ok(st) if st.success() => {}
        _ => {
            eprintln!("error: failed to compile benchmark harness `{}`", bench_c.display());
            return ExitCode::FAILURE;
        }
    }

    let out = match Command::new(harness_bin).output() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: failed to run benchmark harness: {}", e);
            return ExitCode::FAILURE;
        }
    };
    if !out.status.success() {
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
        return ExitCode::FAILURE;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"bench\",\"ok\":true,\"harness\":\"ros2-vs-mulk\",\"output\":\"{}\"}}",
            json_escape_str(stdout.trim())
        );
    } else {
        print!("{}", stdout);
    }
    ExitCode::SUCCESS
}

fn cmd_audit(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut target_file: Option<String> = None;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk audit`", flag);
                return ExitCode::FAILURE;
            }
            p => target_file = Some(p.to_string()),
        }
    }

    let mut manifest_ok = true;
    let mut manifest_note = "no Mulk.toml in current directory".to_string();
    let mut vex_json = "{\"bomFormat\":\"CycloneDX\",\"specVersion\":\"1.6\",\"vulnerabilities\":[],\"status\":\"vex_clean\"}".to_string();
    let manifest_path = Path::new("Mulk.toml");
    if manifest_path.is_file() {
        match fs::read_to_string(manifest_path).and_then(|src| {
            parse_manifest(&src).map(|mf| (src, mf)).map_err(std::io::Error::other)
        }) {
            Ok((toml_src, mf)) => {
                vex_json = emit_cyclonedx_vex(&mf);
                for dep in &mf.dependencies {
                    if let Err(vex_err) = check_vex_advisory(&dep.from, &dep.version) {
                        manifest_ok = false;
                        manifest_note = vex_err;
                        break;
                    }
                }
                if !manifest_ok {
                    // keep VEX failure message
                } else if mf.allow_build_scripts || !mf.require_signed_packages {
                    manifest_ok = false;
                    manifest_note = "zero-trust manifest policy violated (`allowBuildScripts = false` & `requireSignedPackages = true` required)".to_string();
                } else if Path::new("Mulk.lock").is_file() {
                    let lock_src = fs::read_to_string("Mulk.lock").unwrap_or_default();
                    match verify_lockfile(&toml_src, &mf, &lock_src) {
                        Ok(()) => {
                            manifest_note = format!(
                                "package `{}` verified ({} pure dep(s))",
                                mf.package_name,
                                mf.dependencies.len()
                            );
                        }
                        Err(e) => {
                            manifest_ok = false;
                            manifest_note = format!("lockfile verification failed: {}", e);
                        }
                    }
                } else {
                    manifest_note = format!("package `{}` policy ok (no Mulk.lock)", mf.package_name);
                }
            }
            Err(e) => {
                manifest_ok = false;
                manifest_note = format!("invalid Mulk.toml: {}", e);
            }
        }
    }

    let scan_path = target_file
        .or_else(|| {
            ["examples/first_loop.mlk", "src/main.mlk"]
                .into_iter()
                .find(|p| Path::new(p).is_file())
                .map(str::to_string)
        });

    let mut audit_json = "{}".to_string();
    let mut multi_bom_json = "{}".to_string();
    let mut declassify_sites_json = "[]".to_string();
    let mut ffi_calls_json = "[]".to_string();
    let mut trusted_declassifiers_json = "[]".to_string();
    let mut errors_found = 0usize;
    if let Some(ref p) = scan_path {
        match check_pipeline(p) {
            Ok((source, module, diags)) => {
                errors_found = diags.iter().filter(|d| d.severity == Severity::Error).count();
                if errors_found > 0 && !diag_json {
                    eprint!("{}", format_diagnostics_human(&diags, &source));
                }
                let ws_root = find_workspace_root(p);
                let s_roots = collect_search_roots(&ws_root);
                let imported = resolve_module_imports(p, &s_roots, &module);
                let (d_json, f_json, td_json) =
                    collect_security_audit_details(p, &s_roots, &module, &imported);
                declassify_sites_json = d_json;
                ffi_calls_json = f_json;
                trusted_declassifiers_json = td_json;
                audit_json = emit_capability_audit(&module);
                multi_bom_json = emit_multi_bom_audit_program(
                    Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or("mulk_app"),
                    &module,
                    &imported,
                    resolve_target_triple(None),
                );
            }
            Err(c) => return c,
        }
    }

    let ok = manifest_ok && errors_found == 0;
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"audit\",\"ok\":{},\"manifest_ok\":{},\"manifest_note\":\"{}\",\"errors\":{},\"capability_audit\":{},\"declassify_sites\":{},\"ffi_calls\":{},\"trusted_declassifiers\":{},\"multi_bom\":{},\"vex\":{}}}",
            ok,
            manifest_ok,
            json_escape_str(&manifest_note),
            errors_found,
            audit_json.trim(),
            declassify_sites_json,
            ffi_calls_json,
            trusted_declassifiers_json,
            multi_bom_json.trim(),
            vex_json.trim()
        );
    } else {
        println!(
            "Audit manifest : [{}] {}",
            if manifest_ok { "ok" } else { "FAIL" },
            manifest_note
        );
        if let Some(ref p) = scan_path {
            println!("Audit module   : {} ({} error(s))", p, errors_found);
            println!("{}", audit_json.trim());
            println!("Declassify     : {}", declassify_sites_json);
            println!("FFI calls      : {}", ffi_calls_json);
            println!("Std declass.   : {}", trusted_declassifiers_json);
            println!("Multi-BOM (CycloneDX 1.6 SBOM/CBOM/ML-BOM/HBOM):\n{}", multi_bom_json.trim());
        }
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect_audit_from_block(
    block: &mulk_ast::Block,
    file_path: &str,
    caller: &str,
    c_wcets: &std::collections::HashMap<String, u64>,
    c_syms: &std::collections::HashSet<String>,
    declassify_out: &mut Vec<String>,
    ffi_out: &mut Vec<String>,
) {
    fn walk_expr(
        expr: &mulk_ast::Expr,
        file_path: &str,
        caller: &str,
        c_wcets: &std::collections::HashMap<String, u64>,
        c_syms: &std::collections::HashSet<String>,
        declassify_out: &mut Vec<String>,
        ffi_out: &mut Vec<String>,
    ) {
        use mulk_ast::ExprKind;
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if name == "declassify" {
                        let reason = args
                            .get(1)
                            .and_then(|a| match &a.value.kind {
                                ExprKind::String(s) => Some(s.as_str()),
                                _ => None,
                            })
                            .unwrap_or("");
                        declassify_out.push(format!(
                            "{{\"file\":\"{}\",\"line\":{},\"col\":{},\"caller\":\"{}\",\"reason\":\"{}\"}}",
                            json_escape_str(file_path),
                            expr.span.line,
                            expr.span.col,
                            json_escape_str(caller),
                            json_escape_str(reason)
                        ));
                    } else if c_syms.contains(name) {
                        let wcet_ns = c_wcets.get(name).copied().unwrap_or(0);
                        ffi_out.push(format!(
                            "{{\"symbol\":\"{}\",\"caller\":\"{}\",\"capability\":\"ffi\",\"wcet_ns\":{},\"file\":\"{}\",\"line\":{}}}",
                            json_escape_str(name),
                            json_escape_str(caller),
                            wcet_ns,
                            json_escape_str(file_path),
                            expr.span.line
                        ));
                    }
                }
                walk_expr(callee, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                for a in args {
                    walk_expr(&a.value, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                walk_expr(left, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(right, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => {
                walk_expr(inner, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::Member { target, .. } | ExprKind::OptionalChain { target, .. } => {
                walk_expr(target, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::Index { target, index } => {
                walk_expr(target, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(index, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::Match { subject, arms } => {
                walk_expr(subject, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                for arm in arms {
                    walk_expr(&arm.body, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            ExprKind::Latest { expr, fallback } => {
                walk_expr(expr, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(fallback, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                walk_expr(cond, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(then_expr, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(else_expr, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::Coalesce { opt, fallback } => {
                walk_expr(opt, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(fallback, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, fex) in fields {
                    walk_expr(fex, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            ExprKind::List(elems) => {
                for el in elems {
                    walk_expr(el, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            ExprKind::Block(b) | ExprKind::Closure { body: b, .. } => {
                collect_audit_from_block(b, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            _ => {}
        }
    }

    for stmt in &block.stmts {
        use mulk_ast::Stmt;
        match stmt {
            Stmt::Let { value, .. } | Stmt::Expr { expr: value, .. } => {
                walk_expr(value, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::Assign { target, value, .. } => {
                walk_expr(target, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(value, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::Send { value, target, .. } => {
                walk_expr(value, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(target, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::Return { value: Some(v), .. } => {
                walk_expr(v, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::For { start, end, body, .. } => {
                walk_expr(start, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                walk_expr(end, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                collect_audit_from_block(body, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::ForEach { iter, body, .. } => {
                walk_expr(iter, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                collect_audit_from_block(body, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::While { cond, body, .. } => {
                walk_expr(cond, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                collect_audit_from_block(body, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                walk_expr(cond, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                collect_audit_from_block(then_block, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                if let Some(eb) = else_block {
                    collect_audit_from_block(eb, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            Stmt::IfLet { expr: e, then_block, else_block, .. } => {
                walk_expr(e, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                collect_audit_from_block(then_block, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                if let Some(eb) = else_block {
                    collect_audit_from_block(eb, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
                }
            }
            Stmt::Block(b)
            | Stmt::Structured { body: b, .. }
            | Stmt::Cleanup { body: b, .. } => {
                collect_audit_from_block(b, file_path, caller, c_wcets, c_syms, declassify_out, ffi_out);
            }
            _ => {}
        }
    }
}

fn collect_std_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_dir() {
                collect_std_files(&p, out);
            } else if p.extension().and_then(|s| s.to_str()) == Some("mlk") {
                out.push(p);
            }
        }
    }
}

fn collect_security_audit_details(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    imported: &[Module],
) -> (String, String, String) {
    let (syms_vec, c_wcets) =
        collect_c_header_symbols_and_wcets_for_modules(entry_path, search_roots, module, imported);
    let c_syms: std::collections::HashSet<String> = syms_vec.into_iter().collect();
    let mut declassify_items = Vec::new();
    let mut ffi_items = Vec::new();

    for m in std::iter::once(module).chain(imported.iter()) {
        let mod_file = m
            .source_file
            .clone()
            .unwrap_or_else(|| entry_path.to_string());
        for item in &m.items {
            match item {
                Item::Func(f) => collect_audit_from_block(
                    &f.body,
                    &mod_file,
                    &f.name,
                    &c_wcets,
                    &c_syms,
                    &mut declassify_items,
                    &mut ffi_items,
                ),
                Item::Task(t) => collect_audit_from_block(
                    &t.body,
                    &mod_file,
                    &format!("task {}", t.name),
                    &c_wcets,
                    &c_syms,
                    &mut declassify_items,
                    &mut ffi_items,
                ),
                Item::Test(t) => collect_audit_from_block(
                    &t.body,
                    &mod_file,
                    &format!("test \"{}\"", t.name),
                    &c_wcets,
                    &c_syms,
                    &mut declassify_items,
                    &mut ffi_items,
                ),
                Item::Route(r) => collect_audit_from_block(
                    &r.body,
                    &mod_file,
                    &format!("{} {}", r.method, r.path),
                    &c_wcets,
                    &c_syms,
                    &mut declassify_items,
                    &mut ffi_items,
                ),
                _ => {}
            }
        }
    }

    let mut trusted_items = Vec::new();
    if let Some(std_root) = mulk_sema::imports::find_toolchain_std_root() {
        let mut std_files = Vec::new();
        collect_std_files(&std_root, &mut std_files);
        std_files.sort();
        for sf in std_files {
            if let Ok(src) = fs::read_to_string(&sf) {
                if !src.contains("@declassifies") {
                    continue;
                }
                let fhash = sha256_hex(src.as_bytes());
                let sfile = SourceFile::new(0, sf.to_string_lossy().as_ref(), src);
                let parsed = parse_tokens(&tokenize(&sfile).tokens);
                let mname = parsed
                    .module
                    .path
                    .as_ref()
                    .map(|p| p.path.join("."))
                    .unwrap_or_default();
                for item in &parsed.module.items {
                    if let Item::Func(f) = item {
                        if f.declassifies {
                            trusted_items.push(format!(
                                "{{\"module\":\"{}\",\"func\":\"{}\",\"file\":\"{}\",\"sha256\":\"{}\"}}",
                                json_escape_str(&mname),
                                json_escape_str(&f.name),
                                json_escape_str(sf.to_string_lossy().as_ref()),
                                fhash
                            ));
                        }
                    }
                }
            }
        }
    }

    (
        format!("[{}]", declassify_items.join(",")),
        format!("[{}]", ffi_items.join(",")),
        format!("[{}]", trusted_items.join(",")),
    )
}

/// Short `kind name` label for an item, used in `mulk doc --test` reports.
fn doc_item_label(item: &Item) -> String {
    match item {
        Item::Func(f) => format!("func {}", f.name),
        Item::Task(t) => format!("task {}", t.name),
        Item::Record(r) => format!("record {}", r.name),
        Item::Enum(e) => format!("enum {}", e.name),
        Item::Trait(t) => format!("trait {}", t.name),
        Item::Test(t) => format!("test {:?}", t.name),
        Item::Impl(im) => format!("impl {}", im.target.name),
        Item::Route(r) => format!("route {} {}", r.method, r.path),
    }
}

/// Type-checks every `# Example` block collected by `mulk doc --test`.
fn run_doc_examples(examples: &[(String, String)], json_mode: bool) -> ExitCode {
    let dir = env::temp_dir().join(format!("mulk_doctest_{}", std::process::id()));
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("error: cannot create `{}`: {}", dir.display(), e);
        return ExitCode::FAILURE;
    }
    let mut failures: Vec<String> = Vec::new();
    for (n, (label, code)) in examples.iter().enumerate() {
        let file = dir.join(format!("doc_example_{}.mlk", n + 1));
        if let Err(e) = fs::write(&file, code) {
            failures.push(format!("{}: cannot write example: {}", label, e));
            continue;
        }
        let file_str = file.to_string_lossy().replace('\\', "/");
        match check_pipeline(&file_str) {
            Ok((_, _, diags)) => {
                let errs: Vec<String> = diags
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                    .map(|d| format!("{}:{}: [{}] {}", d.span.line, d.span.col, d.code, d.message))
                    .collect();
                if !errs.is_empty() {
                    failures.push(format!("{}: {}", label, errs.join("; ")));
                }
            }
            Err(_) => failures.push(format!("{}: failed to parse", label)),
        }
    }
    let _ = fs::remove_dir_all(&dir);

    if json_mode {
        let errs: Vec<String> = failures.iter().map(|m| format!("\"{}\"", json_escape_str(m))).collect();
        println!(
            "{{\"schema\":\"mulk.doc.test.v1\",\"ok\":{},\"examples\":{},\"failed_count\":{},\"failed\":[{}]}}",
            failures.is_empty(),
            examples.len(),
            failures.len(),
            errs.join(",")
        );
    } else {
        for f in &failures {
            eprintln!("doc-test: FAIL {}", f);
        }
        if failures.is_empty() {
            println!("mulk doc --test: ok ({} example(s) checked)", examples.len());
        } else {
            eprintln!("mulk doc --test: {} of {} example(s) failed", failures.len(), examples.len());
        }
    }
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_doc(args: &[String]) -> ExitCode {
    use mulk_ast::{
        doc_example_blocks, extract_module_docs, first_summary_line, format_type_expr,
        has_doc_section,
    };

    let mut out_path: Option<String> = None;
    let mut json_mode = false;
    let mut check_mode = false;
    let mut test_mode = false;
    let mut html_mode = false;
    let mut preview_mode = false;
    let mut examples: Vec<(String, String)> = Vec::new();
    let mut targets: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires an output file path");
                    return ExitCode::FAILURE;
                }
                out_path = Some(args[i + 1].clone());
                i += 1;
            }
            "--json" | "--diag=json" => json_mode = true,
            "--check" => check_mode = true,
            "--test" => test_mode = true,
            "--html" => html_mode = true,
            "--preview" => preview_mode = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk doc`", flag);
                return ExitCode::FAILURE;
            }
            p => targets.push(p.to_string()),
        }
        i += 1;
    }

    if targets.is_empty() {
        eprintln!("error: missing `<file.mlk|dir>` argument for `mulk doc`");
        return ExitCode::FAILURE;
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for target in &targets {
        collect_mlk_recursive(Path::new(target), &mut files);
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        eprintln!("error: no `.mlk` files found in target path(s)");
        return ExitCode::FAILURE;
    }

    let mut missing_docs: Vec<String> = Vec::new();
    let mut json_modules: Vec<String> = Vec::new();
    let mut md = String::from("# Mulk API & Capability Reference\n\n");

    for path_buf in &files {
        let path = path_buf.to_string_lossy().replace('\\', "/");
        let Ok((src, module, diags)) = check_pipeline(&path) else {
            return ExitCode::FAILURE;
        };
        if check_mode && diags.iter().any(|d| d.severity == Severity::Error) {
            for d in diags.iter().filter(|d| d.severity == Severity::Error) {
                eprintln!("{}:{}:{}: [{}] {}", path, d.span.line, d.span.col, d.code, d.message);
            }
            return ExitCode::FAILURE;
        }
        let docs = extract_module_docs(&src.src, &module);
        let mod_name = module
            .path
            .as_ref()
            .map(|p| p.path.join("."))
            .unwrap_or_else(|| path.clone());

        if check_mode && docs.module_doc.is_none() {
            missing_docs.push(format!("{}: missing module `//!` docstring", path));
        }
        if test_mode {
            if let Some(mdoc) = &docs.module_doc {
                for (k, block) in doc_example_blocks(mdoc).into_iter().enumerate() {
                    examples.push((format!("{}: module `{}` example {}", path, mod_name, k + 1), block));
                }
            }
        }

        md.push_str(&format!("## Module `{}` (`{}`)\n\n", mod_name, path));
        if let Some(mdoc) = &docs.module_doc {
            md.push_str(mdoc);
            md.push_str("\n\n");
        }

        if !module.imports.is_empty() {
            md.push_str("**Imports:**\n");
            for imp in &module.imports {
                if let Some(c_hdr) = &imp.c_header {
                    md.push_str(&format!("- `import c \"{}\"`\n", c_hdr));
                } else if imp.symbols.is_empty() {
                    md.push_str(&format!("- `import {}`\n", imp.path.join(".")));
                } else {
                    md.push_str(&format!(
                        "- `import {}.{{{}}}`\n",
                        imp.path.join("."),
                        imp.symbols.join(", ")
                    ));
                }
            }
            md.push('\n');
        }

        let mut json_items: Vec<String> = Vec::new();
        for (idx, item) in module.items.iter().enumerate() {
            let item_doc = docs.doc_for_item(&module, idx);
            if test_mode {
                if let Some(d) = item_doc {
                    for (k, block) in doc_example_blocks(d).into_iter().enumerate() {
                        examples.push((format!("{}: `{}` example {}", path, doc_item_label(item), k + 1), block));
                    }
                }
            }
            let push_md_doc = |buf: &mut String, text: Option<&str>| {
                if let Some(d) = text {
                    let mut in_fence = false;
                    for line in d.lines() {
                        if line.trim_start().starts_with("```") {
                            in_fence = !in_fence;
                        }
                        if line.is_empty() {
                            buf.push_str("  >\n");
                        } else if let (false, Some(heading)) = (in_fence, line.strip_prefix("# ")) {
                            // Doc sections (`# Parameters`, `# Security`, ...) render as bold labels.
                            buf.push_str(&format!("  > **{}**\n", heading.trim()));
                        } else {
                            buf.push_str(&format!("  > {}\n", line));
                        }
                    }
                }
            };

            match item {
                Item::Task(t) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `task {}` missing `///` docstring", path, t.span.line, t.name));
                    }
                    let allow = t
                        .allow
                        .as_ref()
                        .map(|a| a.join(", "))
                        .unwrap_or_else(|| "none".to_string());
                    let mem = t.memory.as_deref().unwrap_or("default");
                    md.push_str(&format!(
                        "- **`task {}`** — `memory: {}`, `allow: [{}]`\n",
                        t.name, mem, allow
                    ));
                    push_md_doc(&mut md, item_doc);
                    json_items.push(format!(
                        "{{\"kind\":\"task\",\"name\":\"{}\",\"memory\":\"{}\",\"allow\":\"{}\",\"doc\":\"{}\"}}",
                        json_escape_str(&t.name),
                        json_escape_str(mem),
                        json_escape_str(&allow),
                        json_escape_str(item_doc.unwrap_or(""))
                    ));
                }
                Item::Func(f) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `func {}` missing `///` docstring", path, f.span.line, f.name));
                    }
                    if let (true, Some(d)) = (check_mode, item_doc) {
                        if f.throws.is_some() && !has_doc_section(d, "Errors") {
                            missing_docs.push(format!("{}:{}: `func {}` throws but its docstring has no `# Errors` section", path, f.span.line, f.name));
                        }
                        if f.params.iter().any(|p| p.is_secret) && !has_doc_section(d, "Security") {
                            missing_docs.push(format!("{}:{}: `func {}` takes a `secret` parameter but its docstring has no `# Security` section", path, f.span.line, f.name));
                        }
                    }
                    let params: Vec<String> = f
                        .params
                        .iter()
                        .map(|p| {
                            let mode = match p.mode {
                                Some(OwnershipMode::Read) => "read ",
                                Some(OwnershipMode::Edit) => "edit ",
                                Some(OwnershipMode::Take) => "take ",
                                None => "",
                            };
                            let sec = if p.is_secret { "secret " } else { "" };
                            format!("{}{}{}: {}", mode, sec, p.name, format_type_expr(&p.ty))
                        })
                        .collect();
                    let ret = f
                        .return_type
                        .as_ref()
                        .map(|r| format!(" -> {}", format_type_expr(r)))
                        .unwrap_or_default();
                    let throws = f
                        .throws
                        .as_ref()
                        .map(|th| format!(" throws({})", format_type_expr(th)))
                        .unwrap_or_default();
                    let allow = f
                        .allow
                        .as_ref()
                        .map(|a| a.join(", "))
                        .unwrap_or_else(|| "".to_string());
                    let sig = format!("func {}({}){}{}", f.name, params.join(", "), ret, throws);
                    md.push_str(&format!(
                        "- **`{}`** — `allow: [{}]`\n",
                        sig, allow
                    ));
                    push_md_doc(&mut md, item_doc);
                    json_items.push(format!(
                        "{{\"kind\":\"func\",\"name\":\"{}\",\"signature\":\"{}\",\"allow\":\"{}\",\"doc\":\"{}\"}}",
                        json_escape_str(&f.name),
                        json_escape_str(&sig),
                        json_escape_str(&allow),
                        json_escape_str(item_doc.unwrap_or(""))
                    ));
                }
                Item::Record(r) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `record {}` missing `///` docstring", path, r.span.line, r.name));
                    }
                    let kw = if r.is_table { "table record" } else { "record" };
                    let fields: Vec<String> = r
                        .fields
                        .iter()
                        .map(|fl| format!("{}: {}", fl.name, format_type_expr(&fl.ty)))
                        .collect();
                    md.push_str(&format!(
                        "- **`{} {}`** — `{{ {} }}`\n",
                        kw,
                        r.name,
                        fields.join(", ")
                    ));
                    push_md_doc(&mut md, item_doc);
                    for fl in &r.fields {
                        if let Some(fd) = docs.field_docs.get(&(r.name.clone(), fl.name.clone())) {
                            md.push_str(&format!(
                                "  - `{}: {}` — {}\n",
                                fl.name,
                                format_type_expr(&fl.ty),
                                first_summary_line(fd)
                            ));
                        }
                    }
                    json_items.push(format!(
                        "{{\"kind\":\"{}\",\"name\":\"{}\",\"doc\":\"{}\"}}",
                        kw,
                        json_escape_str(&r.name),
                        json_escape_str(item_doc.unwrap_or(""))
                    ));
                }
                Item::Enum(e) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `enum {}` missing `///` docstring", path, e.span.line, e.name));
                    }
                    let vars: Vec<String> = e.variants.iter().map(|v| v.name.clone()).collect();
                    md.push_str(&format!(
                        "- **`enum {}`** — `{{ {} }}`\n",
                        e.name,
                        vars.join(" | ")
                    ));
                    push_md_doc(&mut md, item_doc);
                    for v in &e.variants {
                        if let Some(vd) = docs.variant_docs.get(&(e.name.clone(), v.name.clone())) {
                            md.push_str(&format!(
                                "  - `{}` — {}\n",
                                v.name,
                                first_summary_line(vd)
                            ));
                        }
                    }
                    json_items.push(format!(
                        "{{\"kind\":\"enum\",\"name\":\"{}\",\"doc\":\"{}\"}}",
                        json_escape_str(&e.name),
                        json_escape_str(item_doc.unwrap_or(""))
                    ));
                }
                Item::Trait(tr) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `trait {}` missing `///` docstring", path, tr.span.line, tr.name));
                    }
                    let meths: Vec<String> = tr.methods.iter().map(|m| m.name.clone()).collect();
                    md.push_str(&format!(
                        "- **`trait {}`** — `{{ {} }}`\n",
                        tr.name,
                        meths.join(", ")
                    ));
                    push_md_doc(&mut md, item_doc);
                    for m in &tr.methods {
                        if let Some(m_doc) = docs.method_docs.get(&(tr.name.clone(), m.name.clone())) {
                            md.push_str(&format!("  - `func {}` — {}\n", m.name, first_summary_line(m_doc)));
                        }
                    }
                    json_items.push(format!(
                        "{{\"kind\":\"trait\",\"name\":\"{}\",\"doc\":\"{}\"}}",
                        json_escape_str(&tr.name),
                        json_escape_str(item_doc.unwrap_or(""))
                    ));
                }
                Item::Impl(im) => {
                    let hdr = match &im.trait_name {
                        Some(tn) => format!("{} for {}", tn, format_type_expr(&im.target)),
                        None => format_type_expr(&im.target),
                    };
                    let key_owner = im
                        .trait_name
                        .clone()
                        .unwrap_or_else(|| im.target.name.clone());
                    let meths: Vec<String> = im.methods.iter().map(|m| m.name.clone()).collect();
                    md.push_str(&format!(
                        "- **`impl {}`** — `{{ {} }}`\n",
                        hdr,
                        meths.join(", ")
                    ));
                    push_md_doc(&mut md, item_doc);
                    for m in &im.methods {
                        if let Some(m_doc) = docs.method_docs.get(&(key_owner.clone(), m.name.clone())) {
                            md.push_str(&format!("  - `func {}` — {}\n", m.name, first_summary_line(m_doc)));
                        }
                    }
                }
                Item::Test(t) => {
                    md.push_str(&format!("- **`test {:?}`**\n", t.name));
                }
                Item::Route(rt) => {
                    if check_mode && item_doc.is_none() {
                        missing_docs.push(format!("{}:{}: `route {} {}` missing `///` docstring", path, rt.span.line, rt.method, rt.path));
                    }
                    md.push_str(&format!(
                        "- **`{}{} {}`** — allow: `[{}]`\n",
                        if rt.durable { "durable " } else { "" },
                        rt.method,
                        rt.path,
                        rt.allow.as_deref().unwrap_or(&[]).join(", ")
                    ));
                    push_md_doc(&mut md, item_doc);
                }
            }
        }
        md.push('\n');
        json_modules.push(format!(
            "{{\"module\":\"{}\",\"path\":\"{}\",\"doc\":\"{}\",\"items\":[{}]}}",
            json_escape_str(&mod_name),
            json_escape_str(&path),
            json_escape_str(docs.module_doc.as_deref().unwrap_or("")),
            json_items.join(",")
        ));
    }

    if test_mode {
        return run_doc_examples(&examples, json_mode);
    }

    if check_mode {
        if json_mode {
            let errs: Vec<String> = missing_docs
                .iter()
                .map(|m| format!("\"{}\"", json_escape_str(m)))
                .collect();
            println!(
                "{{\"schema\":\"mulk.doc.check.v1\",\"ok\":{},\"checked_files\":{},\"missing_count\":{},\"missing\":[{}]}}",
                missing_docs.is_empty(),
                files.len(),
                missing_docs.len(),
                errs.join(",")
            );
        } else if !missing_docs.is_empty() {
            for m in &missing_docs {
                eprintln!("doc-check: {}", m);
            }
            eprintln!("mulk doc --check: {} missing docstring(s) across {} file(s)", missing_docs.len(), files.len());
        } else {
            println!("mulk doc --check: ok ({} file(s) documented)", files.len());
        }
        return if missing_docs.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    if preview_mode {
        return md_preview::serve_markdown_preview_loop(
            "Mulk API Reference",
            None,
            Some(&md),
            4321,
            true,
            false,
            json_mode,
        );
    }

    let rendered = if json_mode {
        format!(
            "{{\"schema\":\"mulk.doc.v1\",\"module_count\":{},\"modules\":[{}]}}\n",
            json_modules.len(),
            json_modules.join(",")
        )
    } else if html_mode {
        md_preview::render_markdown_document("Mulk API Reference", &md, false)
    } else {
        md
    };

    if let Some(out_file) = out_path {
        if let Err(e) = fs::write(&out_file, &rendered) {
            eprintln!("error: failed to write `{}`: {}", out_file, e);
            return ExitCode::FAILURE;
        }
        println!("generated docs -> {}", out_file);
    } else {
        print!("{}", rendered);
    }
    ExitCode::SUCCESS
}

pub(crate) fn collect_search_roots(workspace_root: &Path) -> Vec<PathBuf> {
    sema_collect_search_roots(workspace_root)
}

fn find_std_sysroot(workspace_root: &Path) -> Option<PathBuf> {
    collect_search_roots(workspace_root)
        .into_iter()
        .find(|r| r.join("std").is_dir())
        .map(|r| r.join("std"))
}

fn resolve_module_imports_rec(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    visited: &mut std::collections::HashSet<String>,
    exports_by_path: &mut std::collections::HashMap<String, std::collections::HashSet<String>>,
    loaded: &mut Vec<Module>,
    diags: &mut Vec<Diagnostic>,
) {
    let entry_abs = fs::canonicalize(entry_path).ok();
    let std_root_str = mulk_sema::imports::find_toolchain_std_root()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unset>".to_string());

    for imp in &module.imports {
        let Some(candidates) = mulk_sema::imports::find_single_import_candidates(search_roots, imp) else {
            continue;
        };
        if candidates.is_empty() {
            let is_std = imp
                .path
                .first()
                .is_some_and(|r| r == "std" || r == "mulk");
            let msg = if is_std {
                format!(
                    "imported std module `{}` not found in toolchain std root `{}`",
                    imp.path.join("."),
                    std_root_str
                )
            } else {
                format!("imported module `{}` not found", imp.path.join("."))
            };
            diags.push(
                Diagnostic::error("E0290", msg, imp.span).with_file(entry_path.to_string()),
            );
            continue;
        }

        let mut imp_exports: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut loaded_any = false;

        for p in &candidates {
            if let (Some(eabs), Ok(pabs)) = (&entry_abs, fs::canonicalize(p)) {
                if &pabs == eabs {
                    continue;
                }
            }
            let key = fs::canonicalize(p)
                .unwrap_or_else(|_| p.clone())
                .to_string_lossy()
                .into_owned();
            if let Some(cached) = exports_by_path.get(&key) {
                imp_exports.extend(cached.iter().cloned());
                loaded_any = true;
            }
            if !visited.insert(key.clone()) {
                continue;
            }
            match fs::read_to_string(&key) {
                Err(e) => {
                    diags.push(
                        Diagnostic::error(
                            "E0290",
                            format!("failed to read imported module `{}`: {}", key, e),
                            imp.span,
                        )
                        .with_file(key.clone()),
                    );
                }
                Ok(src) => {
                    let sf = SourceFile::new(0, &key, src);
                    let lex = tokenize(&sf);
                    let parsed = parse_tokens(&lex.tokens);
                    let has_syntax_err = lex.diagnostics.iter().any(|d| d.severity == Severity::Error)
                        || parsed.diagnostics.iter().any(|d| d.severity == Severity::Error);
                    for d in lex.diagnostics.into_iter().chain(parsed.diagnostics) {
                        let d_with_file = if d.file.is_some() { d } else { d.with_file(key.clone()) };
                        diags.push(d_with_file);
                    }
                    let mut loaded_mod = parsed.module;
                    loaded_mod.source_file = Some(key.clone());
                    let syms = mulk_sema::imports::collect_declared_module_symbols(&loaded_mod);
                    imp_exports.extend(syms.iter().cloned());
                    exports_by_path.insert(key.clone(), syms);
                    loaded_any = true;
                    if !has_syntax_err {
                        resolve_module_imports_rec(
                            &key,
                            search_roots,
                            &loaded_mod,
                            visited,
                            exports_by_path,
                            loaded,
                            diags,
                        );
                        loaded.push(loaded_mod);
                    }
                }
            }
        }

        if loaded_any && !imp.symbols.is_empty() {
            for sym in &imp.symbols {
                if !imp_exports.contains(sym)
                    && !mulk_sema::imports::is_virtual_std_symbol(&imp.path, sym)
                {
                    diags.push(
                        Diagnostic::error(
                            "E0306",
                            format!(
                                "imported symbol `{}` is not exported by `{}`",
                                sym,
                                imp.path.join(".")
                            ),
                            imp.span,
                        )
                        .with_file(entry_path.to_string())
                        .with_hint(format!(
                            "check exported declarations in `{}` or remove `{}` from brace import",
                            imp.path.join("."),
                            sym
                        )),
                    );
                }
            }
        }
    }
}

pub(crate) fn resolve_module_imports_checked(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
) -> (Vec<Module>, Vec<Diagnostic>) {
    let mut loaded = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut exports_by_path = std::collections::HashMap::new();
    let mut diags = Vec::new();
    resolve_module_imports_rec(
        entry_path,
        search_roots,
        module,
        &mut visited,
        &mut exports_by_path,
        &mut loaded,
        &mut diags,
    );
    (loaded, diags)
}

pub(crate) fn resolve_module_imports(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
) -> Vec<Module> {
    resolve_module_imports_checked(entry_path, search_roots, module).0
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn makefile_deps_parser_handles_continuations_and_spaces() {
        let dir = std::env::temp_dir().join(format!("mulk_dep_parse_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let c_file = dir.join("app.1.c");
        let h1 = dir.join("top.h");
        let space_dir = dir.join("with space");
        let _ = fs::create_dir_all(&space_dir);
        let h2 = space_dir.join("nested.h");
        fs::write(&c_file, "int main(void){return 0;}\n").unwrap();
        fs::write(&h1, "#include \"with space/nested.h\"\n").unwrap();
        fs::write(&h2, "static inline int f(void){return 7;}\n").unwrap();

        let dep_txt = format!(
            "obj/app.o: \\\n  {} \\\n  {} \\\n  {}\n",
            c_file.to_string_lossy().replace(' ', "\\ "),
            h1.to_string_lossy().replace(' ', "\\ "),
            h2.to_string_lossy().replace(' ', "\\ "),
        );
        let parsed = parse_makefile_deps(&dep_txt, &c_file);
        assert_eq!(parsed.len(), 2, "parsed={parsed:?}");
        assert!(parsed.iter().any(|p| p.ends_with("top.h")));
        assert!(parsed.iter().any(|p| p.ends_with("nested.h")));
        let _ = fs::remove_dir_all(&dir);
    }
}
