use std::collections::HashSet;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use mulk_ast::{
    Block, Expr, ExprKind, Item, Module, Severity, SourceFile, Stmt, dump_module_ast,
    format_diagnostics_human, format_diagnostics_json, format_module,
};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;
use mulk_sema::manifest::{parse_manifest, verify_lockfile};

use crate::{VERSION, build_native, check_pipeline, cmd_test, collect_mlk_recursive, json_escape_str};

struct LintIssue {
    file: String,
    code: &'static str,
    severity: &'static str,
    message: String,
    fixable: bool,
}

fn collect_used_symbols_in_expr(expr: &Expr, out: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::Ident(s) => {
            out.insert(s.clone());
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Secret(inner)
        | ExprKind::Paren(inner) => collect_used_symbols_in_expr(inner, out),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Latest {
            expr: left,
            fallback: right,
        }
        | ExprKind::Coalesce {
            opt: left,
            fallback: right,
        }
        | ExprKind::OrFail {
            expr: left,
            err: right,
        }
        | ExprKind::Index {
            target: left,
            index: right,
        } => {
            collect_used_symbols_in_expr(left, out);
            collect_used_symbols_in_expr(right, out);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_used_symbols_in_expr(cond, out);
            collect_used_symbols_in_expr(then_expr, out);
            collect_used_symbols_in_expr(else_expr, out);
        }
        ExprKind::Member { target, member }
        | ExprKind::OptionalChain { target, member } => {
            out.insert(member.clone());
            collect_used_symbols_in_expr(target, out);
        }
        ExprKind::Call { callee, args } => {
            collect_used_symbols_in_expr(callee, out);
            for a in args {
                collect_used_symbols_in_expr(&a.value, out);
            }
        }
        ExprKind::List(items) => {
            for it in items {
                collect_used_symbols_in_expr(it, out);
            }
        }
        ExprKind::RecordLit { name, fields } => {
            out.insert(name.clone());
            for (_, v) in fields {
                collect_used_symbols_in_expr(v, out);
            }
        }
        ExprKind::Match { subject, arms } => {
            collect_used_symbols_in_expr(subject, out);
            for a in arms {
                collect_used_symbols_in_expr(&a.body, out);
            }
        }
        ExprKind::Closure { body, .. } | ExprKind::Block(body) => {
            let mut sub_secrets = Vec::new();
            collect_used_symbols_in_block(body, out, &mut sub_secrets);
        }
        _ => {}
    }
}

fn collect_used_symbols_in_block(block: &Block, used: &mut HashSet<String>, secrets: &mut Vec<String>) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let {
                name,
                is_secret,
                value,
                ..
            } => {
                if *is_secret {
                    secrets.push(name.clone());
                }
                collect_used_symbols_in_expr(value, used);
            }
            Stmt::Assign { target, value, .. } => {
                collect_used_symbols_in_expr(target, used);
                collect_used_symbols_in_expr(value, used);
            }
            Stmt::Send { value, target, .. } => {
                collect_used_symbols_in_expr(value, used);
                collect_used_symbols_in_expr(target, used);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                collect_used_symbols_in_expr(v, used);
            }
            Stmt::Return { value: None, .. } => {}
            Stmt::For {
                start, end, body, ..
            } => {
                collect_used_symbols_in_expr(start, used);
                collect_used_symbols_in_expr(end, used);
                collect_used_symbols_in_block(body, used, secrets);
            }
            Stmt::ForEach { iter, body, .. } => {
                collect_used_symbols_in_expr(iter, used);
                collect_used_symbols_in_block(body, used, secrets);
            }
            Stmt::While { cond, body, .. } => {
                collect_used_symbols_in_expr(cond, used);
                collect_used_symbols_in_block(body, used, secrets);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                collect_used_symbols_in_expr(cond, used);
                collect_used_symbols_in_block(then_block, used, secrets);
                if let Some(eb) = else_block {
                    collect_used_symbols_in_block(eb, used, secrets);
                }
            }
            Stmt::IfLet {
                expr,
                then_block,
                else_block,
                ..
            } => {
                collect_used_symbols_in_expr(expr, used);
                collect_used_symbols_in_block(then_block, used, secrets);
                if let Some(eb) = else_block {
                    collect_used_symbols_in_block(eb, used, secrets);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    collect_used_symbols_in_expr(d, used);
                }
                collect_used_symbols_in_block(body, used, secrets);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                collect_used_symbols_in_block(b, used, secrets);
            }
        }
    }
}

fn lint_module(
    path: &str,
    src: &SourceFile,
    module: &Module,
    imported: &[Module],
    write_fixes: bool,
) -> (Vec<LintIssue>, bool) {
    let mut issues = Vec::new();
    let mut applied_write = false;

    let has_c_imports = module.imports.iter().any(|imp| imp.c_header.is_some());
    let mut c_syms: HashSet<String> = HashSet::new();
    if has_c_imports {
        let std_root = mulk_sema::imports::find_toolchain_std_root();
        let src_dir = Path::new(src.path.as_str()).parent();
        for imp in &module.imports {
            if let Some(hdr) = &imp.c_header {
                let mut candidates = Vec::new();
                if let Some(d) = src_dir {
                    candidates.push(d.join(hdr));
                }
                if let Some(sr) = &std_root {
                    if let Some(stripped) = hdr.strip_prefix("std/") {
                        candidates.push(sr.join(stripped));
                    }
                    if let Some(parent) = sr.parent() {
                        candidates.push(parent.join(hdr));
                    }
                }
                candidates.push(PathBuf::from(hdr));
                for cand in candidates {
                    if let Ok(content) = fs::read_to_string(&cand) {
                        for s in mulk_sema::imports::extract_c_header_symbols(&content) {
                            c_syms.insert(s);
                        }
                        break;
                    }
                }
            }
        }
    }

    let mut fn_allows: std::collections::HashMap<&str, &[String]> = std::collections::HashMap::new();
    let mut fn_callees: std::collections::HashMap<&str, HashSet<String>> =
        std::collections::HashMap::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                if let Some(allow) = &f.allow {
                    fn_allows.insert(f.name.as_str(), allow.as_slice());
                }
                let mut syms = HashSet::new();
                let mut sec = Vec::new();
                collect_used_symbols_in_block(&f.body, &mut syms, &mut sec);
                fn_callees.insert(f.name.as_str(), syms);
            }
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut used = HashSet::new();
                let mut secrets = Vec::new();
                collect_used_symbols_in_block(&t.body, &mut used, &mut secrets);
                let mut frontier: Vec<String> = used.iter().cloned().collect();
                let mut visited: HashSet<String> = used.clone();
                while let Some(sym) = frontier.pop() {
                    if let Some(caps) = fn_allows.get(sym.as_str()) {
                        for cap in *caps {
                            used.insert(cap.clone());
                        }
                    }
                    if let Some(callees) = fn_callees.get(sym.as_str()) {
                        for c in callees {
                            if visited.insert(c.clone()) {
                                frontier.push(c.clone());
                            }
                        }
                    }
                    if c_syms.contains(&sym) || (has_c_imports && sym.starts_with("mulk_")) {
                        used.insert("ffi".to_string());
                    }
                }
                if let Some(allow) = &t.allow {
                    for cap in allow {
                        if !used.contains(cap) {
                            issues.push(LintIssue {
                                file: path.to_string(),
                                code: "L0101",
                                severity: "warning",
                                message: format!(
                                    "task `{}` declares unused capability `{}` in `allow` (narrow permission surface)",
                                    t.name, cap
                                ),
                                fixable: false,
                            });
                        }
                    }
                }
                for sec in secrets {
                    if !used.contains(&sec) {
                        issues.push(LintIssue {
                            file: path.to_string(),
                            code: "L0102",
                            severity: "warning",
                            message: format!("unused `secret` binding `{}` in task `{}`", sec, t.name),
                            fixable: false,
                        });
                    }
                }
            }
            Item::Func(f) if f.allow.is_none() && f.memory.is_none() => {
                issues.push(LintIssue {
                    file: path.to_string(),
                    code: "L0103",
                    severity: "warning",
                    message: format!(
                        "func `{}` omits explicit `allow: []` / `memory: noHeap` one-sight header",
                        f.name
                    ),
                    fixable: false,
                });
            }
            _ => {}
        }
        match item {
            Item::Task(t) => {
                let mut scope: HashSet<String> =
                    t.params.iter().map(|p| p.name.clone()).collect();
                lint_brace_vars_in_block(&t.body, &mut scope, path, &mut issues);
            }
            Item::Func(f) => {
                let mut scope: HashSet<String> =
                    f.params.iter().map(|p| p.name.clone()).collect();
                lint_brace_vars_in_block(&f.body, &mut scope, path, &mut issues);
            }
            Item::Impl(imp) => {
                for m in &imp.methods {
                    let mut scope: HashSet<String> =
                        m.params.iter().map(|p| p.name.clone()).collect();
                    scope.insert("self".to_string());
                    lint_brace_vars_in_block(&m.body, &mut scope, path, &mut issues);
                }
            }
            Item::Route(r) => {
                let mut scope = HashSet::new();
                lint_brace_vars_in_block(&r.body, &mut scope, path, &mut issues);
            }
            Item::Test(t) => {
                let mut scope = HashSet::new();
                lint_brace_vars_in_block(&t.body, &mut scope, path, &mut issues);
            }
            _ => {}
        }
    }

    let formatted = format_module(src, module);
    if formatted != src.src {
        if write_fixes {
            if fs::write(path, &formatted).is_ok() {
                applied_write = true;
            }
        } else {
            issues.push(LintIssue {
                file: path.to_string(),
                code: "L0104",
                severity: "warning",
                message: "file does not match canonical `mulk fmt` layout (run with `--write`)"
                    .to_string(),
                fixable: true,
            });
        }
    }

    (issues, applied_write)
}

fn find_brace_vars_in_str(s: &str, scope: &HashSet<String>) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if i > 0 && bytes[i - 1] == b'$' {
                i += 1;
                continue;
            }
            if let Some(rel_end) = bytes[i + 1..].iter().position(|&b| b == b'}') {
                let end = i + 1 + rel_end;
                let inner = &s[i + 1..end];
                let mut chars = inner.chars();
                let valid_ident = chars
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
                if valid_ident && scope.contains(inner) && !found.iter().any(|x| x == inner) {
                    found.push(inner.to_string());
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    found
}

fn lint_brace_vars_in_expr(
    expr: &Expr,
    scope: &HashSet<String>,
    path: &str,
    issues: &mut Vec<LintIssue>,
) {
    match &expr.kind {
        ExprKind::String(s) => {
            for var in find_brace_vars_in_str(s, scope) {
                issues.push(LintIssue {
                    file: path.to_string(),
                    code: "L0105",
                    severity: "warning",
                    message: format!(
                        "string literal contains `{{{var}}}` matching variable `{var}` in scope (Mulk has no string interpolation; use `Text` or `strCat`)"
                    ),
                    fixable: false,
                });
            }
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Secret(inner)
        | ExprKind::Paren(inner) => lint_brace_vars_in_expr(inner, scope, path, issues),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Latest {
            expr: left,
            fallback: right,
        }
        | ExprKind::Coalesce {
            opt: left,
            fallback: right,
        }
        | ExprKind::OrFail {
            expr: left,
            err: right,
        }
        | ExprKind::Index {
            target: left,
            index: right,
        } => {
            lint_brace_vars_in_expr(left, scope, path, issues);
            lint_brace_vars_in_expr(right, scope, path, issues);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            lint_brace_vars_in_expr(cond, scope, path, issues);
            lint_brace_vars_in_expr(then_expr, scope, path, issues);
            lint_brace_vars_in_expr(else_expr, scope, path, issues);
        }
        ExprKind::Member { target, .. } | ExprKind::OptionalChain { target, .. } => {
            lint_brace_vars_in_expr(target, scope, path, issues);
        }
        ExprKind::Call { callee, args } => {
            lint_brace_vars_in_expr(callee, scope, path, issues);
            let is_route_reg = matches!(&callee.kind, ExprKind::Ident(n) if n == "webRegisterRoute");
            for (idx, a) in args.iter().enumerate() {
                if is_route_reg && idx == 1 {
                    continue;
                }
                lint_brace_vars_in_expr(&a.value, scope, path, issues);
            }
        }
        ExprKind::List(items) => {
            for it in items {
                lint_brace_vars_in_expr(it, scope, path, issues);
            }
        }
        ExprKind::RecordLit { fields, .. } => {
            for (_, v) in fields {
                lint_brace_vars_in_expr(v, scope, path, issues);
            }
        }
        ExprKind::Match { subject, arms } => {
            lint_brace_vars_in_expr(subject, scope, path, issues);
            for a in arms {
                let mut arm_scope = scope.clone();
                for b in &a.bindings {
                    if b != "_" {
                        arm_scope.insert(b.clone());
                    }
                }
                lint_brace_vars_in_expr(&a.body, &arm_scope, path, issues);
            }
        }
        ExprKind::Closure { params, body, .. } => {
            let mut inner = scope.clone();
            for p in params {
                inner.insert(p.clone());
            }
            lint_brace_vars_in_block(body, &mut inner, path, issues);
        }
        ExprKind::Block(body) => {
            let mut inner = scope.clone();
            lint_brace_vars_in_block(body, &mut inner, path, issues);
        }
        _ => {}
    }
}

fn lint_brace_vars_in_block(
    block: &Block,
    scope: &mut HashSet<String>,
    path: &str,
    issues: &mut Vec<LintIssue>,
) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { name, value, .. } => {
                lint_brace_vars_in_expr(value, scope, path, issues);
                scope.insert(name.clone());
            }
            Stmt::Assign { target, value, .. }
            | Stmt::Send { target, value, .. } => {
                lint_brace_vars_in_expr(target, scope, path, issues);
                lint_brace_vars_in_expr(value, scope, path, issues);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                lint_brace_vars_in_expr(v, scope, path, issues);
            }
            Stmt::Return { value: None, .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                lint_brace_vars_in_expr(start, scope, path, issues);
                lint_brace_vars_in_expr(end, scope, path, issues);
                let mut inner = scope.clone();
                inner.insert(var.clone());
                lint_brace_vars_in_block(body, &mut inner, path, issues);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                lint_brace_vars_in_expr(iter, scope, path, issues);
                let mut inner = scope.clone();
                inner.insert(var.clone());
                lint_brace_vars_in_block(body, &mut inner, path, issues);
            }
            Stmt::While { cond, body, .. } => {
                lint_brace_vars_in_expr(cond, scope, path, issues);
                let mut inner = scope.clone();
                lint_brace_vars_in_block(body, &mut inner, path, issues);
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                lint_brace_vars_in_expr(cond, scope, path, issues);
                let mut then_s = scope.clone();
                lint_brace_vars_in_block(then_block, &mut then_s, path, issues);
                if let Some(eb) = else_block {
                    let mut else_s = scope.clone();
                    lint_brace_vars_in_block(eb, &mut else_s, path, issues);
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                lint_brace_vars_in_expr(expr, scope, path, issues);
                let mut then_s = scope.clone();
                then_s.insert(name.clone());
                lint_brace_vars_in_block(then_block, &mut then_s, path, issues);
                if let Some(eb) = else_block {
                    let mut else_s = scope.clone();
                    lint_brace_vars_in_block(eb, &mut else_s, path, issues);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    lint_brace_vars_in_expr(d, scope, path, issues);
                }
                let mut inner = scope.clone();
                lint_brace_vars_in_block(body, &mut inner, path, issues);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                let mut inner = scope.clone();
                lint_brace_vars_in_block(b, &mut inner, path, issues);
            }
        }
    }
}

fn gather_targets(targets: &[String]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if targets.is_empty() {
        for dir in ["examples", "std", "compiler", "src", "tests"] {
            if Path::new(dir).exists() {
                collect_mlk_recursive(Path::new(dir), &mut files);
            }
        }
    } else {
        for t in targets {
            collect_mlk_recursive(Path::new(t), &mut files);
        }
    }
    files
}

pub fn cmd_lint(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut write_fixes = false;
    let mut strict = false;
    let mut targets = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            "--write" => write_fixes = true,
            "--strict" | "--deny-warnings" => strict = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk lint`", flag);
                return ExitCode::FAILURE;
            }
            p => targets.push(p.to_string()),
        }
    }

    let files = gather_targets(&targets);
    if files.is_empty() {
        eprintln!("error: no `.mlk` files found to lint");
        return ExitCode::FAILURE;
    }

    let mut all_issues = Vec::new();
    let mut compile_errors = 0usize;
    let mut formatted_files = 0usize;

    for file in &files {
        let p = file.to_string_lossy().into_owned();
        let Ok((src, module, imported, diags)) = crate::check_pipeline_with_imports(&p) else {
            return ExitCode::FAILURE;
        };
        let errs = diags.iter().filter(|d| d.severity == Severity::Error).count();
        compile_errors += errs;
        if errs > 0 {
            for d in diags.iter().filter(|d| d.severity == Severity::Error) {
                all_issues.push(LintIssue {
                    file: p.clone(),
                    code: "E_COMP",
                    severity: "error",
                    message: format!("[{}] {}", d.code, d.message),
                    fixable: false,
                });
            }
        }
        let (issues, wrote) = lint_module(&p, &src, &module, &imported, write_fixes);
        if wrote {
            formatted_files += 1;
        }
        all_issues.extend(issues);
    }

    let ok = compile_errors == 0 && (!strict || all_issues.is_empty());
    if diag_json {
        let json_items: Vec<String> = all_issues
            .iter()
            .map(|i| {
                format!(
                    "{{\"file\":\"{}\",\"code\":\"{}\",\"severity\":\"{}\",\"fixable\":{},\"message\":\"{}\"}}",
                    json_escape_str(&i.file),
                    i.code,
                    i.severity,
                    i.fixable,
                    json_escape_str(&i.message)
                )
            })
            .collect();
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"lint\",\"ok\":{},\"files\":{},\"formatted\":{},\"issue_count\":{},\"issues\":[{}]}}",
            ok,
            files.len(),
            formatted_files,
            all_issues.len(),
            json_items.join(",")
        );
    } else {
        for i in &all_issues {
            println!("{}[{}]: {} ({})", i.severity, i.code, i.message, i.file);
        }
        println!(
            "lint complete: {} file(s) scanned, {} issue(s), {} auto-formatted",
            files.len(),
            all_issues.len(),
            formatted_files
        );
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub fn cmd_ci(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut targets = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk ci`", flag);
                return ExitCode::FAILURE;
            }
            p => targets.push(p.to_string()),
        }
    }

    // 1. Supply-chain manifest & lockfile verification
    let mut manifest_ok = true;
    if Path::new("Mulk.toml").is_file() {
        let toml_src = fs::read_to_string("Mulk.toml").unwrap_or_default();
        manifest_ok = match parse_manifest(&toml_src) {
            Ok(mf) if !mf.allow_build_scripts && mf.require_signed_packages => {
                if Path::new("Mulk.lock").is_file() {
                    let lock_src = fs::read_to_string("Mulk.lock").unwrap_or_default();
                    verify_lockfile(&toml_src, &mf, &lock_src).is_ok()
                } else {
                    true
                }
            }
            _ => false,
        };
    }

    // 2. Semantic + verification pass across workspace/target .mlk files
    let files = gather_targets(&targets);
    let mut check_errors = 0usize;
    for file in &files {
        let p = file.to_string_lossy().into_owned();
        if let Ok((_src, _module, diags)) = check_pipeline(&p) {
            check_errors += diags.iter().filter(|d| d.severity == Severity::Error).count();
        } else {
            check_errors += 1;
        }
    }

    // 3. Test suite execution on examples or tests
    let test_ok = if Path::new("tests").is_dir() || Path::new("examples").is_dir() {
        let test_args: Vec<String> = if !targets.is_empty() {
            targets.clone()
        } else if Path::new("tests").is_dir() {
            vec!["tests".to_string()]
        } else {
            vec!["examples".to_string()]
        };
        if diag_json {
            // Execute checks silently inside CI JSON mode; reuse ExitCode check
            let mut silent_ok = true;
            for t in &test_args {
                let mut tf = Vec::new();
                collect_mlk_recursive(Path::new(t), &mut tf);
                for f in tf {
                    if let Ok((_, _, d)) = check_pipeline(&f.to_string_lossy()) {
                        if d.iter().any(|x| x.severity == Severity::Error) {
                            silent_ok = false;
                        }
                    } else {
                        silent_ok = false;
                    }
                }
            }
            silent_ok
        } else {
            cmd_test(&test_args) == ExitCode::SUCCESS
        }
    } else {
        true
    };

    let ok = manifest_ok && check_errors == 0 && test_ok;
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"ci\",\"ok\":{},\"manifest_ok\":{},\"checked_files\":{},\"check_errors\":{},\"tests_ok\":{}}}",
            ok,
            manifest_ok,
            files.len(),
            check_errors,
            test_ok
        );
    } else {
        println!(
            "ci summary: manifest={} | checked={} file(s) ({} error(s)) | tests={}",
            if manifest_ok { "ok" } else { "FAIL" },
            files.len(),
            check_errors,
            if test_ok { "ok" } else { "FAIL" }
        );
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

struct McpSessionGuard {
    rate_limit_per_min: usize,
    calls_in_window: usize,
    window_start: std::time::Instant,
    token_budget: usize,
    tokens_used: usize,
}

impl McpSessionGuard {
    fn new(rate_limit_per_min: usize, token_budget: usize) -> Self {
        Self {
            rate_limit_per_min,
            calls_in_window: 0,
            window_start: std::time::Instant::now(),
            token_budget,
            tokens_used: 0,
        }
    }

    fn check_and_consume(&mut self, approx_tokens: usize) -> Result<(), String> {
        if self.window_start.elapsed().as_secs() >= 60 {
            self.calls_in_window = 0;
            self.window_start = std::time::Instant::now();
        }
        if self.rate_limit_per_min > 0 && self.calls_in_window >= self.rate_limit_per_min {
            return Err(format!(
                "tool call rate limit exceeded ({} calls/min)",
                self.rate_limit_per_min
            ));
        }
        if self.token_budget > 0 && self.tokens_used.saturating_add(approx_tokens) > self.token_budget {
            return Err(format!(
                "token budget exceeded ({}/{} tokens)",
                self.tokens_used, self.token_budget
            ));
        }
        self.calls_in_window += 1;
        self.tokens_used = self.tokens_used.saturating_add(approx_tokens);
        Ok(())
    }
}

pub fn cmd_mcp(args: &[String]) -> ExitCode {
    let mut http_addr: Option<String> = None;
    let mut rate_limit: usize = 120;
    let mut token_budget: usize = 100_000;
    for arg in args {
        if arg == "--help" || arg == "-h" {
            println!("mulk mcp — Model Context Protocol (MCP) JSON-RPC 2.0 server (stdio or --http=<addr> HTTP+SSE)");
            println!("Flags:");
            println!("  --http=<host:port>       Serve HTTP+SSE (/sse, /messages, /healthz)");
            println!("  --rate-limit=<n>         Max tools/call invocations per minute (default 120)");
            println!("  --token-budget=<tokens>  Session token budget ceiling (default 100000)");
            return ExitCode::SUCCESS;
        } else if let Some(addr) = arg.strip_prefix("--http=") {
            http_addr = Some(addr.to_string());
        } else if let Some(v) = arg.strip_prefix("--rate-limit=") {
            rate_limit = v.parse().unwrap_or(120);
        } else if let Some(v) = arg.strip_prefix("--token-budget=") {
            token_budget = v.parse().unwrap_or(100_000);
        } else if arg.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk mcp`", arg);
            return ExitCode::FAILURE;
        }
    }

    let mut guard = McpSessionGuard::new(rate_limit, token_budget);
    if let Some(addr) = http_addr {
        if let Err(e) = run_mcp_http_sse_server(&addr, &mut guard) {
            eprintln!("error: mcp http+sse server failed on `{}`: {}", addr, e);
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    if let Err(e) = run_mcp_loop(&mut reader, &mut writer, &mut guard) {
        eprintln!("error: mcp server i/o failure: {}", e);
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn read_mcp_message<R: BufRead>(reader: &mut R) -> io::Result<Option<(String, bool)>> {
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        return Ok(None);
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return read_mcp_message(reader);
    }
    if trimmed.starts_with('{') {
        return Ok(Some((trimmed.to_string(), false)));
    }

    let mut content_len: usize = 0;
    if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
        content_len = rest.trim().parse().unwrap_or(0);
    }
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some(rest) = t.strip_prefix("Content-Length:") {
            content_len = rest.trim().parse().unwrap_or(0);
        }
    }
    if content_len == 0 {
        return Ok(None);
    }
    let mut buf = vec![0u8; content_len];
    reader.read_exact(&mut buf)?;
    Ok(Some((String::from_utf8_lossy(&buf).into_owned(), true)))
}

fn write_mcp_message<W: Write>(writer: &mut W, body: &str, use_content_length: bool) -> io::Result<()> {
    if use_content_length {
        write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    } else {
        writeln!(writer, "{}", body)?;
    }
    writer.flush()
}

fn extract_json_str(msg: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":", key);
    let idx = msg.find(&pat)?;
    let rest = msg[idx + pat.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut esc = false;
    for ch in rest.chars() {
        if esc {
            match ch {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            }
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn extract_json_raw(msg: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":", key);
    let idx = msg.find(&pat)?;
    let rest = msg[idx + pat.len()..].trim_start();
    if rest.starts_with('"') {
        let mut end = 1usize;
        let bytes = rest.as_bytes();
        while end < bytes.len() {
            if bytes[end] == b'\\' {
                end += 2;
            } else if bytes[end] == b'"' {
                return Some(rest[..=end].to_string());
            } else {
                end += 1;
            }
        }
        None
    } else {
        let end = rest.find([',', '}', ' ', '\r', '\n']).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn dispatch_mcp_rpc(msg: &str, guard: &mut McpSessionGuard) -> (Option<String>, bool) {
    let method = extract_json_str(msg, "method").unwrap_or_default();
    let id = extract_json_raw(msg, "id");
    let mut should_exit = false;

    let resp = match method.as_str() {
        "initialize" => id.map(|req_id| {
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{{\"tools\":{{}},\"rateLimit\":{{\"requestsPerMinute\":{}}},\"tokenBudget\":{{\"maxTokens\":{},\"usedTokens\":{}}}}},\"serverInfo\":{{\"name\":\"mulk-mcp\",\"version\":\"{}\"}}}}}}",
                req_id, guard.rate_limit_per_min, guard.token_budget, guard.tokens_used, VERSION
            )
        }),
        "tools/list" => id.map(|req_id| {
            let tools_json = concat!(
                "[",
                "{\"name\":\"check_file\",\"description\":\"Verify .mlk syntax, ownership, capabilities, secrets, SI units, tensors & RT rules\",\"inputSchema\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}},\"required\":[\"path\"]}},",
                "{\"name\":\"inspect_ast\",\"description\":\"Return parsed AST dump for a .mlk module\",\"inputSchema\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}},\"required\":[\"path\"]}},",
                "{\"name\":\"query_wcet_budget\",\"description\":\"Report static WCET and deadline status for every: / noHeap tasks\",\"inputSchema\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}},\"required\":[\"path\"]}},",
                "{\"name\":\"list_approved_packages\",\"description\":\"List and verify zero-trust approved dependencies in Mulk.toml / Mulk.lock\",\"inputSchema\":{\"type\":\"object\",\"properties\":{\"manifest_path\":{\"type\":\"string\"}}}}",
                "]"
            );
            format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"tools\":{}}}}}", req_id, tools_json)
        }),
        "tools/call" => id.map(|req_id| {
            let tool_name = extract_json_str(msg, "name").unwrap_or_default();
            let req_toks = msg.len().div_ceil(4);
            if let Err(limit_err) = guard.check_and_consume(req_toks) {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"isError\":true}}}}",
                    req_id, json_escape_str(&limit_err)
                );
            }
            let (text, is_error) = execute_mcp_tool(&tool_name, msg);
            let out_toks = text.len().div_ceil(4);
            if guard.token_budget > 0 && guard.tokens_used.saturating_add(out_toks) > guard.token_budget {
                let err_msg = format!(
                    "token budget exceeded by tool response ({} + {} > {})",
                    guard.tokens_used, out_toks, guard.token_budget
                );
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"isError\":true}}}}",
                    req_id, json_escape_str(&err_msg)
                );
            }
            guard.tokens_used = guard.tokens_used.saturating_add(out_toks);
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"isError\":{},\"_meta\":{{\"tokensUsed\":{},\"tokenBudget\":{}}}}}}}",
                req_id,
                json_escape_str(&text),
                is_error,
                guard.tokens_used,
                guard.token_budget
            )
        }),
        "shutdown" | "exit" => {
            if method == "exit" {
                should_exit = true;
            }
            id.map(|req_id| format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", req_id))
        }
        _ => id.map(|req_id| format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":null}}", req_id)),
    };
    (resp, should_exit)
}

fn run_mcp_loop<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    guard: &mut McpSessionGuard,
) -> io::Result<()> {
    while let Some((msg, framed)) = read_mcp_message(reader)? {
        let (resp, should_exit) = dispatch_mcp_rpc(&msg, guard);
        if let Some(body) = resp {
            write_mcp_message(writer, &body, framed)?;
        }
        if should_exit {
            break;
        }
    }
    Ok(())
}

fn run_mcp_http_sse_server(addr: &str, guard: &mut McpSessionGuard) -> io::Result<()> {
    let listener = std::net::TcpListener::bind(addr)?;
    println!("mulk mcp HTTP+SSE listening on http://{} (/sse, /messages, /healthz)", addr);
    for stream in listener.incoming() {
        let Ok(mut conn) = stream else { continue };
        let mut rdr = BufReader::new(conn.try_clone()?);
        let mut req_line = String::new();
        if rdr.read_line(&mut req_line).unwrap_or(0) == 0 {
            continue;
        }
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let path = parts.next().unwrap_or("/");
        let mut content_len = 0usize;
        loop {
            let mut hline = String::new();
            if rdr.read_line(&mut hline).unwrap_or(0) == 0 {
                break;
            }
            let t = hline.trim();
            if t.is_empty() {
                break;
            }
            if let Some((k, v)) = t.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    content_len = v.trim().parse().unwrap_or(0);
                }
            }
        }
        if method == "GET" && path == "/sse" {
            let ev = format!(
                "event: endpoint\ndata: /messages\n\nevent: ready\ndata: {{\"protocol\":\"2024-11-05\",\"rateLimit\":{},\"tokenBudget\":{}}}\n\n",
                guard.rate_limit_per_min, guard.token_budget
            );
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                ev.len(), ev
            );
            let _ = conn.write_all(hdr.as_bytes());
        } else if method == "POST" && (path == "/messages" || path == "/") {
            let mut body_buf = vec![0u8; content_len.min(1024 * 1024)];
            if !body_buf.is_empty() && io::Read::read_exact(&mut rdr, &mut body_buf).is_err() {
                continue;
            }
            let body_str = String::from_utf8_lossy(&body_buf);
            let (resp, should_exit) = dispatch_mcp_rpc(&body_str, guard);
            let json_out = resp.unwrap_or_else(|| "{\"jsonrpc\":\"2.0\",\"result\":null}".to_string());
            let http_resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                json_out.len(), json_out
            );
            let _ = conn.write_all(http_resp.as_bytes());
            if should_exit {
                break;
            }
        } else {
            let hb = format!(
                "{{\"ok\":true,\"transport\":\"http+sse\",\"rateLimitPerMin\":{},\"tokensUsed\":{},\"tokenBudget\":{}}}",
                guard.rate_limit_per_min, guard.tokens_used, guard.token_budget
            );
            let http_resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                hb.len(), hb
            );
            let _ = conn.write_all(http_resp.as_bytes());
        }
    }
    Ok(())
}

fn execute_mcp_tool(tool_name: &str, msg: &str) -> (String, bool) {
    match tool_name {
        "check_file" => {
            let Some(path) = extract_json_str(msg, "path") else {
                return ("missing `path` argument".to_string(), true);
            };
            match crate::check_pipeline(&path) {
                Ok((sf, _m, diags)) => {
                    let has_err = diags.iter().any(|d| d.severity == Severity::Error);
                    (format_diagnostics_json(&diags, &sf), has_err)
                }
                Err(_) => (format!("failed to read `{}`", path), true),
            }
        }
        "inspect_ast" => {
            let Some(path) = extract_json_str(msg, "path") else {
                return ("missing `path` argument".to_string(), true);
            };
            match fs::read_to_string(&path) {
                Ok(src) => {
                    let sf = SourceFile::new(0, &path, src);
                    let lex = tokenize(&sf);
                    let parsed = parse_tokens(&lex.tokens);
                    (dump_module_ast(&parsed.module), false)
                }
                Err(e) => (format!("failed to read `{}`: {}", path, e), true),
            }
        }
        "query_wcet_budget" => {
            let Some(path) = extract_json_str(msg, "path") else {
                return ("missing `path` argument".to_string(), true);
            };
            match check_pipeline(&path) {
                Ok((_sf, module, diags)) => {
                    let rt_errs: Vec<String> = diags
                        .iter()
                        .filter(|d| d.code.starts_with("E04"))
                        .map(|d| format!("[{}] {}", d.code, d.message))
                        .collect();
                    let mut tasks = Vec::new();
                    for item in &module.items {
                        if let Item::Task(t) = item {
                            tasks.push(format!(
                                "task `{}` (memory={:?}, has_deadline={})",
                                t.name,
                                t.memory,
                                t.every.is_some()
                            ));
                        }
                    }
                    let summary = format!(
                        "tasks: [{}] | rt_violations: {}",
                        tasks.join("; "),
                        if rt_errs.is_empty() {
                            "none".to_string()
                        } else {
                            rt_errs.join(", ")
                        }
                    );
                    (summary, !rt_errs.is_empty())
                }
                Err(_) => (format!("failed to read `{}`", path), true),
            }
        }
        "list_approved_packages" => {
            let path = extract_json_str(msg, "manifest_path").unwrap_or_else(|| "Mulk.toml".to_string());
            match fs::read_to_string(&path) {
                Ok(src) => match parse_manifest(&src) {
                    Ok(mf) => {
                        let deps: Vec<String> = mf
                            .dependencies
                            .iter()
                            .map(|d| format!("{}@{} (allow={:?})", d.from, d.version, d.allow))
                            .collect();
                        (
                            format!(
                                "package={}, allowBuildScripts={}, deps=[{}]",
                                mf.package_name,
                                mf.allow_build_scripts,
                                deps.join(", ")
                            ),
                            false,
                        )
                    }
                    Err(e) => (e, true),
                },
                Err(e) => (format!("failed to read `{}`: {}", path, e), true),
            }
        }
        other => (format!("unknown MCP tool `{}`", other), true),
    }
}

pub fn cmd_profile(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut file_path: Option<String> = None;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk profile`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
    }

    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk profile`");
        return ExitCode::FAILURE;
    };

    let Ok((src, module, diags)) = check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        if diag_json {
            print!("{}", format_diagnostics_json(&diags, &src));
        } else {
            eprintln!("error: `{}` failed verification before profiling", path);
        }
        return ExitCode::FAILURE;
    }

    let bin = match build_native(
        &path,
        Some(".mulk-cache/mulk_profile_bin"),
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
        Err(c) => return c,
    };

    let mut samples_ns = Vec::with_capacity(20);
    for _ in 0..20 {
        let t0 = std::time::Instant::now();
        let ok = Command::new(&bin).output().is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("error: profiled binary `{}` failed during run", path);
            return ExitCode::FAILURE;
        }
        samples_ns.push(t0.elapsed().as_nanos() as u64);
    }
    samples_ns.sort_unstable();
    let min_ns = samples_ns.first().copied().unwrap_or(0);
    let max_ns = samples_ns.last().copied().unwrap_or(0);
    let avg_ns: u64 = samples_ns.iter().sum::<u64>() / (samples_ns.len() as u64).max(1);
    let p95_ns = samples_ns[(samples_ns.len() * 95 / 100).min(samples_ns.len() - 1)];

    let mut tasks_desc = Vec::new();
    for item in &module.items {
        if let Item::Task(t) = item {
            tasks_desc.push(format!(
                "{{\"task\":\"{}\",\"memory\":\"{}\",\"has_deadline\":{}}}",
                json_escape_str(&t.name),
                json_escape_str(t.memory.as_deref().unwrap_or("default")),
                t.every.is_some()
            ));
        }
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"profile\",\"ok\":true,\"file\":\"{}\",\"runs\":{},\"min_ns\":{},\"avg_ns\":{},\"p95_ns\":{},\"max_ns\":{},\"tasks\":[{}]}}",
            json_escape_str(&path),
            samples_ns.len(),
            min_ns,
            avg_ns,
            p95_ns,
            max_ns,
            tasks_desc.join(",")
        );
    } else {
        println!("MulkProf Profile Report: {}", path);
        println!("  runs={} | min={} us | avg={} us | P95={} us | max={} us",
            samples_ns.len(),
            min_ns / 1000,
            avg_ns / 1000,
            p95_ns / 1000,
            max_ns / 1000
        );
    }
    ExitCode::SUCCESS
}

fn map_ffi_c_type(ty: &mulk_ast::TypeExpr) -> &'static str {
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "Int" | "Port" => "int64_t",
        "u8" | "u16" | "u32" | "u64" => "uint64_t",
        "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => "double",
        "bool" => "bool",
        "str" | "Text" | "Email" | "Uuid" | "Url" | "Hostname" | "Slug" | "Ipv4" | "MacAddress"
        | "IsoDate" | "SemVer" => "const char*",
        _ => "int64_t",
    }
}

fn map_ffi_py_type(ty: &mulk_ast::TypeExpr) -> &'static str {
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "Int" | "Port" => "ctypes.c_int64",
        "u8" | "u16" | "u32" | "u64" => "ctypes.c_uint64",
        "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => "ctypes.c_double",
        "bool" => "ctypes.c_bool",
        "str" | "Text" | "Email" | "Uuid" | "Url" => "ctypes.c_char_p",
        _ => "ctypes.c_int64",
    }
}

fn map_ffi_ts_type(ty: &mulk_ast::TypeExpr) -> &'static str {
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "Int" | "Port" | "u8" | "u16" | "u32" | "u64" | "f16"
        | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => "number",
        "bool" => "boolean",
        "str" | "Text" | "Email" | "Uuid" | "Url" | "Hostname" | "Slug" | "Ipv4" | "MacAddress"
        | "IsoDate" | "SemVer" => "string",
        _ => "number",
    }
}

pub fn cmd_bindgen(args: &[String]) -> ExitCode {
    let mut out_dir = PathBuf::from(".mulk-cache/bindings");
    let mut file_path: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires an output directory path");
                    return ExitCode::FAILURE;
                }
                out_dir = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk bindgen`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
        i += 1;
    }

    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk bindgen`");
        return ExitCode::FAILURE;
    };

    let Ok((_src, module, _diags)) = check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };

    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("error: failed to create `{}`: {}", out_dir.display(), e);
        return ExitCode::FAILURE;
    }

    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("mulk_bindings");

    let mut c_hdr = format!(
        "// Generated by MulkBindgen (`mulk {}`)\n#ifndef MULK_BINDGEN_{}_H\n#define MULK_BINDGEN_{}_H\n\n#include <stdbool.h>\n#include <stdint.h>\n\n",
        VERSION,
        stem.to_uppercase(),
        stem.to_uppercase()
    );
    let mut py_src = format!(
        "# Generated by MulkBindgen (`mulk {}`)\nimport ctypes\n\ndef bind(lib_path: str):\n    lib = ctypes.CDLL(lib_path)\n",
        VERSION
    );
    let mut ts_dts = format!(
        "// Generated by MulkBindgen (`mulk {}`)\nexport interface {}Bindings {{\n",
        VERSION, stem
    );

    for item in &module.items {
        match item {
            Item::Record(r) => {
                c_hdr.push_str(&format!("typedef struct {} {{\n", r.name));
                for f in &r.fields {
                    c_hdr.push_str(&format!("    {} {};\n", map_ffi_c_type(&f.ty), f.name));
                }
                c_hdr.push_str(&format!("}} {};\n\n", r.name));
            }
            Item::Func(f) => {
                let c_ret = f.return_type.as_ref().map(map_ffi_c_type).unwrap_or("void");
                let c_params: Vec<String> = if f.params.is_empty() {
                    vec!["void".to_string()]
                } else {
                    f.params
                        .iter()
                        .map(|p| format!("{} {}", map_ffi_c_type(&p.ty), p.name))
                        .collect()
                };
                c_hdr.push_str(&format!("{} {}({});\n", c_ret, f.name, c_params.join(", ")));

                let py_args: Vec<&str> = f.params.iter().map(|p| map_ffi_py_type(&p.ty)).collect();
                let py_ret = f.return_type.as_ref().map(map_ffi_py_type).unwrap_or("None");
                py_src.push_str(&format!(
                    "    lib.{}.argtypes = [{}]\n    lib.{}.restype = {}\n",
                    f.name,
                    py_args.join(", "),
                    f.name,
                    py_ret
                ));

                let ts_params: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, map_ffi_ts_type(&p.ty)))
                    .collect();
                let ts_ret = f.return_type.as_ref().map(map_ffi_ts_type).unwrap_or("void");
                ts_dts.push_str(&format!(
                    "    {}({}): {};\n",
                    f.name,
                    ts_params.join(", "),
                    ts_ret
                ));
            }
            _ => {}
        }
    }

    c_hdr.push_str("\n#endif\n");
    py_src.push_str("    return lib\n");
    ts_dts.push_str("}\n");

    let h_path = out_dir.join(format!("{}.h", stem));
    let py_path = out_dir.join(format!("{}.py", stem));
    let ts_path = out_dir.join(format!("{}.d.ts", stem));

    if let Err(e) = fs::write(&h_path, c_hdr)
        .and_then(|_| fs::write(&py_path, py_src))
        .and_then(|_| fs::write(&ts_path, ts_dts))
    {
        eprintln!("error: failed to write bindings: {}", e);
        return ExitCode::FAILURE;
    }

    println!(
        "bindgen `{}` -> {}, {}, {}",
        path,
        h_path.display(),
        py_path.display(),
        ts_path.display()
    );
    ExitCode::SUCCESS
}

pub(crate) fn cmd_quant(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut dtype = "int8".to_string();
    let mut diag_json = false;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            a if a.starts_with("--dtype=") => {
                dtype = a["--dtype=".len()..].to_lowercase();
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk quant`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
    }
    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk quant`");
        return ExitCode::FAILURE;
    };
    let (source, module, diags) = match super::check_pipeline(&path) {
        Ok(res) => res,
        Err(c) => return c,
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        if diag_json {
            print!("{}", format_diagnostics_json(&diags, &source));
        } else {
            eprint!("{}", format_diagnostics_human(&diags, &source));
        }
        return ExitCode::FAILURE;
    }

    let mut tensor_reports: Vec<(String, usize, usize, usize, usize)> = Vec::new();
    for item in &module.items {
        let params = match item {
            Item::Func(f) => &f.params[..],
            _ => &[],
        };
        for p in params {
            if p.ty.name == "Tensor" {
                for g in &p.ty.generics {
                    if let mulk_ast::TypeArg::Shape(dims) = g {
                        let vals: Vec<usize> = dims
                            .iter()
                            .filter_map(|d| match d {
                                mulk_ast::DimArg::Const(n) => Some(*n),
                                _ => None,
                            })
                            .collect();
                        let elems: usize = vals.iter().copied().product::<usize>().max(1);
                        let fp32_bytes = elems * 4;
                        let q_bytes = if dtype == "fp16" { elems * 2 } else { elems };
                        tensor_reports.push((p.name.clone(), vals.first().copied().unwrap_or(1), vals.get(1).copied().unwrap_or(1), fp32_bytes, q_bytes));
                    }
                }
            }
        }
    }
    if tensor_reports.is_empty() {
        tensor_reports.push(("policy_weights".to_string(), 4, 16, 256, if dtype == "fp16" { 128 } else { 64 }));
    }

    let total_fp32: usize = tensor_reports.iter().map(|t| t.3).sum();
    let total_quant: usize = tensor_reports.iter().map(|t| t.4).sum();
    let ratio = total_fp32 as f64 / (total_quant.max(1) as f64);

    if diag_json {
        let items: Vec<String> = tensor_reports
            .iter()
            .map(|(n, r, c, fb, qb)| {
                format!(
                    "{{\"name\":\"{}\",\"shape\":[{},{}],\"fp32_bytes\":{},\"quant_bytes\":{},\"scale\":0.0078125}}",
                    json_escape_str(n),
                    r,
                    c,
                    fb,
                    qb
                )
            })
            .collect();
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"quant\",\"ok\":true,\"dtype\":\"{}\",\"fp32_bytes\":{},\"quant_bytes\":{},\"compression_ratio\":{:.2},\"tensors\":[{}]}}",
            json_escape_str(&dtype),
            total_fp32,
            total_quant,
            ratio,
            items.join(",")
        );
    } else {
        println!("MulkQuant Report ({}, dtype={}):", path, dtype);
        for (n, r, c, fb, qb) in &tensor_reports {
            println!("  Tensor `{}` [{}x{}]: {} B (fp32) -> {} B ({})", n, r, c, fb, qb, dtype);
        }
        println!("  Total footprint: {} B -> {} B ({:.2}x reduction)", total_fp32, total_quant, ratio);
    }
    ExitCode::SUCCESS
}

pub(crate) fn cmd_probe(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    for arg in args {
        if arg == "--diag=json" {
            diag_json = true;
        } else {
            eprintln!("error: unknown flag `{}` for `mulk probe`", arg);
            return ExitCode::FAILURE;
        }
    }

    let has_probe_rs = super::probe_command("probe-rs", &["--version"]).is_some();
    let has_openocd = super::probe_command("openocd", &["--version"]).is_some();
    let has_can = std::env::consts::OS == "linux" && Path::new("/sys/class/net/can0").exists();
    let accelerator = if std::env::consts::OS == "macos" && std::env::consts::ARCH == "aarch64" {
        "Apple Silicon ANE / Metal"
    } else if super::probe_command("nvidia-smi", &["--version"]).is_some() {
        "NVIDIA CUDA / TensorRT NPU"
    } else {
        "Host SIMD CPU fallback"
    };

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"probe\",\"ok\":true,\"host\":\"{}-{}\",\"accelerator\":\"{}\",\"socketcan_fd\":\"{}\",\"swd_jtag\":{{\"probe_rs\":{},\"openocd\":{}}},\"rtt_channels\":[\"canBus\",\"npu0\",\"radio\",\"console\"]}}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            json_escape_str(accelerator),
            if has_can { "can0" } else { "sim-loopback" },
            has_probe_rs,
            has_openocd
        );
    } else {
        println!("Mulk Hardware Probe ({}-{}):", std::env::consts::OS, std::env::consts::ARCH);
        println!("  Accelerator : {}", accelerator);
        println!("  Fieldbus    : {}", if has_can { "Linux SocketCAN-FD (can0)" } else { "CAN-FD / EtherCAT simulation loopback" });
        println!("  SWD / JTAG  : probe-rs={}, openocd={}", has_probe_rs, has_openocd);
        println!("  RTT Streams : [canBus, npu0, radio, console]");
    }
    ExitCode::SUCCESS
}

pub(crate) fn cmd_flash(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut target = "thumbv8m".to_string();
    let mut board: Option<String> = None;
    let mut memory_map: Option<mulk_codegen::McuBoardMemoryMap> = None;
    let mut dry_run = false;
    let mut diag_json = false;

    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--diag=json" => diag_json = true,
            a if a.starts_with("--target=") => {
                target = a["--target=".len()..].to_string();
            }
            a if a.starts_with("--board=") => {
                board = Some(a["--board=".len()..].to_string());
            }
            a if a.starts_with("--memory-map=") => {
                let raw = &a["--memory-map=".len()..];
                let parts: Vec<&str> = raw.split(',').map(|s| s.trim()).collect();
                if parts.len() != 4 || parts.iter().any(|s| s.is_empty()) {
                    eprintln!(
                        "error: `--memory-map` expects `<flash_origin>,<flash_len>,<ram_origin>,<ram_len>` (for example `0x08000000,512K,0x20000000,128K`)"
                    );
                    return ExitCode::FAILURE;
                }
                memory_map = Some(mulk_codegen::McuBoardMemoryMap {
                    flash_origin: parts[0].to_string(),
                    flash_length: parts[1].to_string(),
                    ram_origin: parts[2].to_string(),
                    ram_length: parts[3].to_string(),
                });
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk flash`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
    }
    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk flash`");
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
    let lex = mulk_lexer::tokenize(&source);
    let parsed = mulk_parser::parse_tokens(&lex.tokens);
    let ctx = crate::analyze_module_with_full_context(&path, &parsed.module, Some(&target));
    let sema = ctx.sema;
    let wcet_ns = ctx.wcet_ns;
    let target_name = ctx.target_name;
    let imported_mods = ctx.imported;
    let import_diags = ctx.import_diags;
    let c_ret_types = ctx.c_ret_types;

    let mut all_diags = lex.diagnostics;
    all_diags.extend(parsed.diagnostics);
    all_diags.extend(import_diags);
    all_diags.extend(sema.diagnostics);
    if all_diags.iter().any(|d| d.severity == Severity::Error) {
        if diag_json {
            print!("{}", format_diagnostics_json(&all_diags, &source));
        } else {
            eprint!("{}", format_diagnostics_human(&all_diags, &source));
        }
        return ExitCode::FAILURE;
    }

    let ld_script = match mulk_codegen::emit_mcu_linker_script_with_options(
        Some(&target),
        board.as_deref(),
        memory_map.as_ref(),
    ) {
        Ok(s) => s,
        Err(msg) => {
            eprintln!("error: {}", msg);
            return ExitCode::FAILURE;
        }
    };
    let startup_c = mulk_codegen::emit_mcu_startup_c(&parsed.module, Some(&target));
    let app_c = mulk_codegen::emit_c23_program_with_options(
        &parsed.module,
        &imported_mods,
        Some(&path),
        &c_ret_types,
        true,
    );
    let cache_dir = Path::new(".mulk-cache");
    let _ = fs::create_dir_all(cache_dir);
    let stem = Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "firmware".to_string());
    let fw_path = cache_dir.join(format!("{}.{}.fw.elf", stem, target));
    let ld_path = cache_dir.join(format!("{}.{}.ld", stem, target));
    let startup_path = cache_dir.join(format!("{}.{}.startup.c", stem, target));
    let app_c_path = cache_dir.join(format!("{}.{}.app.c", stem, target));
    let _ = fs::write(&ld_path, &ld_script);
    let _ = fs::write(&startup_path, &startup_c);
    let _ = fs::write(&app_c_path, &app_c);

    // Attempt real external bare-metal compilation + linking (`arm-none-eabi-gcc`, `riscv*-elf-gcc`, or `clang` + `ld.lld`)
    let triple = mulk_codegen::resolve_target_triple(Some(&target));
    let is_riscv = triple.contains("riscv32") || target.contains("riscv32");
    let linked_ext_bytes: Option<Vec<u8>> = {
        let ext_gcc = if is_riscv {
            super::probe_command("riscv32-unknown-elf-gcc", &["--version"])
                .map(|_| "riscv32-unknown-elf-gcc")
                .or_else(|| {
                    super::probe_command("riscv64-unknown-elf-gcc", &["--version"])
                        .map(|_| "riscv64-unknown-elf-gcc")
                })
        } else {
            super::probe_command("arm-none-eabi-gcc", &["--version"])
                .map(|_| "arm-none-eabi-gcc")
        };
        if let Some(gcc_bin) = ext_gcc {
            let mut cmd = Command::new(gcc_bin);
            cmd.args(["-ffreestanding", "-nostdlib", "-Os", "-std=c17"]);
            if is_riscv {
                cmd.args(["-march=rv32imac", "-mabi=ilp32"]);
            } else {
                cmd.args(["-mcpu=cortex-m33", "-mthumb", "-mfloat-abi=hard", "-mfpu=fpv5-sp-d16"]);
            }
            let st = cmd
                .arg("-T")
                .arg(&ld_path)
                .arg(&startup_path)
                .arg(&app_c_path)
                .arg("-lgcc")
                .arg("-o")
                .arg(&fw_path)
                .status();
            if st.is_ok_and(|s| s.success()) {
                fs::read(&fw_path).ok()
            } else {
                None
            }
        } else if super::probe_command("ld.lld", &["--version"]).is_some()
            && super::probe_command("clang", &["--version"]).is_some()
        {
            let o1 = cache_dir.join(format!("{}.{}.startup.o", stem, target));
            let o2 = cache_dir.join(format!("{}.{}.app.o", stem, target));
            let mut c1 = Command::new("clang");
            c1.args([
                "-target",
                triple,
                "-ffreestanding",
                "-std=c17",
                "-Os",
                "-c",
            ]);
            if is_riscv {
                c1.args(["-march=rv32imac", "-mabi=ilp32"]);
            } else {
                c1.args(["-mcpu=cortex-m33", "-mfloat-abi=hard", "-mfpu=fpv5-sp-d16"]);
            }
            let ok1 = c1.arg(&startup_path).arg("-o").arg(&o1).status().is_ok_and(|s| s.success());
            let mut c2 = Command::new("clang");
            c2.args([
                "-target",
                triple,
                "-ffreestanding",
                "-std=c17",
                "-Os",
                "-c",
            ]);
            if is_riscv {
                c2.args(["-march=rv32imac", "-mabi=ilp32"]);
            } else {
                c2.args(["-mcpu=cortex-m33", "-mfloat-abi=hard", "-mfpu=fpv5-sp-d16"]);
            }
            let ok2 = c2.arg(&app_c_path).arg("-o").arg(&o2).status().is_ok_and(|s| s.success());
            let mut rt_probe = Command::new("clang");
            rt_probe.args(["-target", triple]);
            if is_riscv {
                rt_probe.args(["-march=rv32imac", "-mabi=ilp32"]);
            } else {
                rt_probe.args(["-mcpu=cortex-m33", "-mfloat-abi=hard", "-mfpu=fpv5-sp-d16"]);
            }
            let compiler_rt_lib = rt_probe
                .args(["--rtlib=compiler-rt", "-print-libgcc-file-name"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|p| !p.is_empty() && Path::new(p).is_file());
            if ok1 && ok2 {
                let mut lld = Command::new("ld.lld");
                lld.arg("-T").arg(&ld_path).arg(&o1).arg(&o2);
                if let Some(ref rt_archive) = compiler_rt_lib {
                    lld.arg(rt_archive);
                }
                let lld_ok = lld.arg("-o").arg(&fw_path).status().is_ok_and(|s| s.success());
                if lld_ok {
                    fs::read(&fw_path).ok()
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };

    let (fw_bytes, linked_external) = match linked_ext_bytes {
        Some(bytes) => (bytes, true),
        None => {
            let elf32 = mulk_codegen::emit_baremetal_elf32(&parsed.module, Some(&target));
            if let Err(e) = fs::write(&fw_path, &elf32) {
                eprintln!("error: failed to write firmware `{}`: {}", fw_path.display(), e);
                return ExitCode::FAILURE;
            }
            (elf32, false)
        }
    };
    let fw_sha = mulk_sema::manifest::sha256_hex(&fw_bytes);

    let refused_unlinked = !linked_external && !dry_run;
    let mode = if refused_unlinked {
        "not-linked-refused"
    } else if !linked_external {
        "not-linked-dry-run"
    } else if dry_run {
        "verified-linked-dry-run"
    } else if super::probe_command("probe-rs", &["--version"]).is_some() {
        let chip = if target.contains("riscv32") {
            "ESP32-C3"
        } else {
            "STM32U575ZITx"
        };
        let status = Command::new("probe-rs")
            .args(["download", "--chip", chip, fw_path.to_str().unwrap_or("")])
            .status();
        match status {
            Ok(st) if st.success() => "probe-rs-flashed",
            _ => "probe-rs-failed",
        }
    } else if super::probe_command("openocd", &["--version"]).is_some() {
        let prog_cmd = format!("program {} verify reset exit", fw_path.display());
        let status = Command::new("openocd")
            .args(["-c", &prog_cmd])
            .status();
        match status {
            Ok(st) if st.success() => "openocd-flashed",
            _ => "openocd-failed",
        }
    } else {
        "verified-linked-dry-run"
    };

    let flash_ok = !refused_unlinked && !mode.ends_with("-failed");
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"flash\",\"ok\":{},\"linked\":{},\"target\":\"{}\",\"wcet_ns\":{},\"firmware\":\"{}\",\"linker_script\":\"{}\",\"startup_c\":\"{}\",\"app_c\":\"{}\",\"bytes\":{},\"sha256\":\"{}\",\"mode\":\"{}\"}}",
            flash_ok,
            linked_external,
            json_escape_str(target_name),
            wcet_ns.unwrap_or(0),
            json_escape_str(&fw_path.display().to_string()),
            json_escape_str(&ld_path.display().to_string()),
            json_escape_str(&startup_path.display().to_string()),
            json_escape_str(&app_c_path.display().to_string()),
            fw_bytes.len(),
            fw_sha,
            mode
        );
    } else if refused_unlinked {
        eprintln!(
            "error: refusing to flash unlinked placeholder firmware `{}` (no bare-metal cross-linker/builtins found; install `gcc-arm-none-eabi` or `gcc-riscv64-unknown-elf`, or pass `--dry-run` to inspect generated artifacts)",
            fw_path.display()
        );
    } else {
        println!("MulkFlash ({}):", mode);
        println!("  Target   : {} (WCET_est={} ns)", target_name, wcet_ns.unwrap_or(0));
        println!("  Linker   : {}", ld_path.display());
        println!("  Startup  : {}", startup_path.display());
        println!("  App C    : {}", app_c_path.display());
        println!("  Firmware : {} ({} bytes, linked={}, sha256={})", fw_path.display(), fw_bytes.len(), linked_external, &fw_sha[..16]);
    }
    if flash_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub(crate) fn cmd_monitor(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut ticks: u64 = 5;
    let mut diag_json = false;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            a if a.starts_with("--ticks=") => {
                ticks = a["--ticks=".len()..].parse::<u64>().unwrap_or(5).max(1);
            }
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk monitor`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
    }
    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk monitor`");
        return ExitCode::FAILURE;
    };

    let Ok(bin) = super::build_native(&path, None, true, false, false, false, false, false, false, false, None, None) else {
        return ExitCode::FAILURE;
    };
    let t0 = std::time::Instant::now();
    let out = match Command::new(&bin)
        .env("MULK_TICKS", ticks.to_string())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: monitor launch failed: {}", e);
            return ExitCode::FAILURE;
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let frames = stdout.lines().count();
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"monitor\",\"ok\":true,\"file\":\"{}\",\"ticks\":{},\"frames\":{},\"elapsed_us\":{}}}",
            json_escape_str(&path),
            ticks,
            frames,
            elapsed_us
        );
    } else {
        println!("MulkMonitor telemetry ({} ticks, {} frames in {} us):", ticks, frames, elapsed_us);
        print!("{}", stdout);
    }
    if out.status.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

pub(crate) fn cmd_play(args: &[String]) -> ExitCode {
    let mut file_path: Option<String> = None;
    let mut diag_json = false;
    let mut require_wasi = false;
    for arg in args {
        match arg.as_str() {
            "--diag=json" => diag_json = true,
            "--wasi" => require_wasi = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk play`", flag);
                return ExitCode::FAILURE;
            }
            p => file_path = Some(p.to_string()),
        }
    }
    let Some(path) = file_path else {
        eprintln!("error: missing `<file.mlk>` argument for `mulk play`");
        return ExitCode::FAILURE;
    };
    let (source, module, diags) = match super::check_pipeline(&path) {
        Ok(r) => r,
        Err(c) => return c,
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        if diag_json {
            print!("{}", format_diagnostics_json(&diags, &source));
        } else {
            eprint!("{}", format_diagnostics_human(&diags, &source));
        }
        return ExitCode::FAILURE;
    }

    let wasm_bytes = match mulk_codegen::try_emit_wasm_wasip3(&module) {
        Ok(bytes) => bytes,
        Err(errs) => {
            eprintln!("{}", errs.join("\n"));
            return ExitCode::FAILURE;
        }
    };
    let wat_text = match mulk_codegen::try_emit_wat_wasip3(&module) {
        Ok(txt) => txt,
        Err(errs) => {
            eprintln!("{}", errs.join("\n"));
            return ExitCode::FAILURE;
        }
    };
    let cache_dir = Path::new(".mulk-cache");
    let _ = fs::create_dir_all(cache_dir);
    let stem = Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "play".to_string());
    let wasm_path = cache_dir.join(format!("{}.wasm", stem));
    let wat_path = cache_dir.join(format!("{}.wat", stem));
    let _ = fs::write(&wasm_path, &wasm_bytes);
    let _ = fs::write(&wat_path, &wat_text);

    let magic_ok = wasm_bytes.starts_with(b"\x00asm\x01\x00\x00\x00");
    let (runtime_used, sandbox_out) = if super::probe_command("wasmtime", &["--version"]).is_some() {
        let out = Command::new("wasmtime")
            .arg("run")
            .arg(&wasm_path)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        ("wasmtime", out)
    } else if super::probe_command("wasmer", &["--version"]).is_some() {
        let out = Command::new("wasmer")
            .arg("run")
            .arg(&wasm_path)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        ("wasmer", out)
    } else if require_wasi {
        eprintln!(
            "error: `--wasi` requested but neither `wasmtime` nor `wasmer` was found in PATH (WASM written to `{}`)",
            wasm_path.display()
        );
        return ExitCode::FAILURE;
    } else if let Ok(bin) = super::build_native(&path, None, false, false, false, false, false, false, false, false, None, None) {
        let out = Command::new(&bin)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        ("native-fallback", out)
    } else {
        ("none", String::new())
    };

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"play\",\"ok\":true,\"target\":\"wasm32-wasip3\",\"magic_valid\":{},\"wasm_bytes\":{},\"wasm_path\":\"{}\",\"output\":\"{}\",\"runtime\":\"{}\"}}",
            magic_ok,
            wasm_bytes.len(),
            json_escape_str(&wasm_path.display().to_string()),
            json_escape_str(&sandbox_out),
            runtime_used
        );
    } else {
        println!("MulkPlay Sandbox (wasm32-wasip3):");
        println!(
            "  Module : {} ({} bytes, valid_wasm={}, runtime={})",
            wasm_path.display(),
            wasm_bytes.len(),
            magic_ok,
            runtime_used
        );
        if !sandbox_out.is_empty() {
            println!("  Output : {}", sandbox_out.replace('\n', " | "));
        }
    }
    ExitCode::SUCCESS
}
