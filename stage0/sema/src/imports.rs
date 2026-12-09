use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use mulk_ast::Module;

/// Locates workspace root by walking upward from `entry_path` for `Mulk.toml`, `.git`, or `std/`.
pub fn find_workspace_root(entry_path: &str) -> PathBuf {
    let p = Path::new(entry_path);
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else if let Ok(cwd) = env::current_dir() {
        cwd.join(p)
    } else {
        p.to_path_buf()
    };
    let start = if abs.is_file() {
        abs.parent().unwrap_or(&abs).to_path_buf()
    } else {
        abs.clone()
    };
    let mut cur = Some(start.as_path());
    while let Some(dir) = cur {
        if dir.join("Mulk.toml").is_file() || dir.join(".git").exists() || dir.join("std").is_dir() {
            return dir.to_path_buf();
        }
        cur = dir.parent();
    }
    start
}

fn try_canonical_dir(p: &Path) -> Option<PathBuf> {
    if p.is_dir() {
        fs::canonicalize(p).ok().or_else(|| Some(p.to_path_buf()))
    } else {
        None
    }
}

/// Locates the toolchain's own canonical `std/` root directory (never arbitrary user/project `std/` folders).
/// Priority:
/// 1. Explicit `MULK_STD` environment variable.
/// 2. Executable-relative sysroot (`<prefix>/share/mulk/std` or source-tree ancestor `<repo>/std`) so builds
///    inside a source tree (`target/debug/mulk`) never get shadowed by an older `MULK_HOME` / `~/.mulk`.
/// 3. `MULK_HOME` (`<MULK_HOME>/share/mulk/std` or `<MULK_HOME>/std`).
/// 4. `~/.mulk/share/mulk/std` or `~/.mulk/std`.
pub fn find_toolchain_std_root() -> Option<PathBuf> {
    if let Ok(mulk_std) = env::var("MULK_STD") {
        if let Some(d) = try_canonical_dir(Path::new(&mulk_std)) {
            return Some(d);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            if let Some(prefix_dir) = bin_dir.parent() {
                if let Some(d) = try_canonical_dir(&prefix_dir.join("share/mulk/std")) {
                    return Some(d);
                }
                if let Some(d) = try_canonical_dir(&prefix_dir.join("std")) {
                    return Some(d);
                }
            }
            let mut cur: Option<&Path> = Some(bin_dir);
            while let Some(dir) = cur {
                let cand = dir.join("std");
                if cand.join("crypto").is_dir() && cand.join("core").is_dir() {
                    if let Some(d) = try_canonical_dir(&cand) {
                        return Some(d);
                    }
                }
                cur = dir.parent();
            }
        }
    }
    if let Ok(mulk_home) = env::var("MULK_HOME") {
        let hp = PathBuf::from(mulk_home);
        if let Some(d) = try_canonical_dir(&hp.join("share/mulk/std")) {
            return Some(d);
        }
        if let Some(d) = try_canonical_dir(&hp.join("std")) {
            return Some(d);
        }
    }
    if let Ok(home) = env::var("HOME") {
        let dot_mulk = PathBuf::from(home).join(".mulk");
        if let Some(d) = try_canonical_dir(&dot_mulk.join("share/mulk/std")) {
            return Some(d);
        }
        if let Some(d) = try_canonical_dir(&dot_mulk.join("std")) {
            return Some(d);
        }
    }
    None
}

/// Returns `true` iff `source_file` canonicalizes inside the toolchain's own canonical `std/` root.
pub fn is_path_in_toolchain_std(source_file: &str, std_root: Option<&Path>) -> bool {
    let Some(root) = std_root else {
        return false;
    };
    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let Ok(canon_file) = fs::canonicalize(source_file) else {
        return false;
    };
    canon_file.starts_with(&canon_root)
}

/// Collects ordered search roots (workspace, `MULK_HOME`, executable sysroot, `~/.mulk`).
pub fn collect_search_roots(workspace_root: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if p.exists() && !roots.contains(&p) {
            roots.push(p);
        }
    };

    push_unique(workspace_root.to_path_buf());

    if let Ok(cwd) = env::current_dir() {
        if cwd.join("std").is_dir() || cwd.join("Mulk.toml").is_file() {
            push_unique(cwd);
        }
    }

    if let Ok(mulk_home) = env::var("MULK_HOME") {
        let home_path = PathBuf::from(mulk_home);
        push_unique(home_path.join("share/mulk"));
        push_unique(home_path);
    }

    if let Ok(exe) = env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            if let Some(prefix_dir) = bin_dir.parent() {
                push_unique(prefix_dir.join("share/mulk"));
                push_unique(prefix_dir.to_path_buf());
            }
            push_unique(bin_dir.to_path_buf());
        }
    }

    if let Ok(home) = env::var("HOME") {
        let dot_mulk = PathBuf::from(home).join(".mulk");
        push_unique(dot_mulk.join("share/mulk"));
        push_unique(dot_mulk);
    }

    roots
}

fn collect_mlk_in_dir(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("mlk"))
            .collect();
        paths.sort();
        out.extend(paths);
    }
}

/// Resolves candidate `.mlk` paths for a single `ImportDecl`.
/// Returns `None` for virtual/C-header imports (`hal.*`, `c "..."`, `mulk.schema`).
pub fn find_single_import_candidates(
    search_roots: &[PathBuf],
    imp: &mulk_ast::ImportDecl,
) -> Option<Vec<PathBuf>> {
    if imp.c_header.is_some() {
        return None;
    }
    let root = imp.path.first().map(|s| s.as_str())?;
    if root == "hal" || root == "c" {
        return None;
    }
    if root == "mulk" && imp.path.get(1).map(|s| s.as_str()) == Some("schema") {
        return None;
    }
    let is_std_import = root == "std" || root == "mulk";
    let mapped_path: Vec<String> = if root == "mulk" {
        let mut v = vec!["std".to_string()];
        v.extend(imp.path[1..].iter().cloned());
        v
    } else {
        imp.path.clone()
    };
    let mapped_root = mapped_path[0].as_str();
    let std_roots: Vec<PathBuf> = if is_std_import {
        find_toolchain_std_root()
            .and_then(|r| r.parent().map(|p| p.to_path_buf()))
            .into_iter()
            .collect()
    } else {
        Vec::new()
    };
    let effective_roots: &[PathBuf] = if is_std_import {
        &std_roots
    } else {
        search_roots
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in effective_roots {
        let rel_dir = mapped_path.iter().fold(base.clone(), |acc, s| acc.join(s));
        let rel_file = rel_dir.with_extension("mlk");
        if rel_file.is_file() {
            candidates.push(rel_file);
        }
        collect_mlk_in_dir(&rel_dir, &mut candidates);
        if candidates.is_empty() && mapped_path.len() == 2 {
            // 2-segment import whose exact directory did not exist already yields empty `candidates`.
            let _ = mapped_root;
        }
        if !is_std_import && candidates.is_empty() {
            let deps_dir = base.join(".mulk-cache/deps").join(&mapped_path[0]);
            if deps_dir.join("mod.mlk").is_file() {
                candidates.push(deps_dir.join("mod.mlk"));
            } else if deps_dir.join("src/main.mlk").is_file() {
                candidates.push(deps_dir.join("src/main.mlk"));
            }
            collect_mlk_in_dir(&deps_dir, &mut candidates);
        }
        if !candidates.is_empty() {
            break;
        }
    }
    Some(candidates)
}

/// Extracts declared public item names (functions, records, enums, traits) exported by `module`.
pub fn collect_declared_module_symbols(module: &Module) -> HashSet<String> {
    let mut syms = HashSet::new();
    for item in &module.items {
        match item {
            mulk_ast::Item::Func(f) => {
                syms.insert(f.name.clone());
            }
            mulk_ast::Item::Record(r) => {
                syms.insert(r.name.clone());
            }
            mulk_ast::Item::Enum(e) => {
                syms.insert(e.name.clone());
            }
            mulk_ast::Item::Trait(t) => {
                syms.insert(t.name.clone());
            }
            mulk_ast::Item::Task(_)
            | mulk_ast::Item::Impl(_)
            | mulk_ast::Item::Route(_)
            | mulk_ast::Item::Test(_) => {}
        }
    }
    syms
}

/// Virtual compiler-provided type names exposed by built-in `std.*` modules such as `std.units`.
pub fn is_virtual_std_symbol(import_path: &[String], sym: &str) -> bool {
    if import_path == ["std", "units"] {
        return matches!(
            sym,
            "Meters"
                | "Kilometers"
                | "Millimeters"
                | "Kilograms"
                | "Grams"
                | "Seconds"
                | "Milliseconds"
                | "Microseconds"
                | "Nanoseconds"
                | "Hertz"
                | "Radians"
                | "Degrees"
                | "NewtonMeters"
                | "NmPerRad"
                | "Newtons"
                | "Watts"
                | "Amperes"
                | "Volts"
                | "MetersPerSec"
                | "RadiansPerSec"
                | "BodyFrame"
                | "WorldFrame"
                | "LidarFrame"
                | "JointSpace"
        );
    }
    if import_path.first().map(|s| s.as_str()) == Some("std")
        && import_path.get(1).map(|s| s.as_str()) == Some("crypto")
        && sym == "Sealed"
    {
        return true;
    }
    if import_path == ["std", "id"] && matches!(sym, "Muid" | "muidNewFor") {
        return true;
    }
    false
}

/// Finds candidate `.mlk` files for all non-virtual (`hal`/`c`/`mulk`) imports of `module`.
pub fn find_module_import_candidates(search_roots: &[PathBuf], module: &Module) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for imp in &module.imports {
        if let Some(cands) = find_single_import_candidates(search_roots, imp) {
            out.extend(cands);
        }
    }
    out
}

/// Extracts declared C function and function-like macro names from a C header source string.
pub fn extract_c_header_symbols(header_src: &str) -> Vec<String> {
    let mut symbols = Vec::new();
    let mut seen = HashSet::new();
    let bytes = header_src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut cond_stack: Vec<(usize, usize)> = Vec::new();
    let mut last_ident: Option<String> = None;

    let is_c_kw = |s: &str| {
        matches!(
            s,
            "if" | "for"
                | "while"
                | "switch"
                | "return"
                | "sizeof"
                | "typeof"
                | "defined"
                | "_Static_assert"
                | "__attribute__"
                | "static"
                | "inline"
                | "extern"
                | "const"
                | "volatile"
                | "struct"
                | "enum"
                | "union"
                | "typedef"
        )
    };

    while i < n {
        let b = bytes[i];
        // Line comment
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        // String or char literal
        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            last_ident = None;
            continue;
        }
        // Preprocessor line: track conditional brace scopes and extract `#define NAME(` macros
        if b == b'#' {
            let line_start = i + 1;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            let line = std::str::from_utf8(&bytes[line_start..i]).unwrap_or("").trim_start();
            if line.starts_with("ifdef")
                || line.starts_with("ifndef")
                || line.starts_with("if")
                    && line[2..].starts_with(|c: char| c.is_ascii_whitespace() || c == '(')
            {
                cond_stack.push((brace_depth, paren_depth));
            } else if line.starts_with("elif")
                || line == "else"
                || line.starts_with("else")
                    && line[4..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/')
            {
                if let Some(&(saved_b, saved_p)) = cond_stack.last() {
                    brace_depth = saved_b;
                    paren_depth = saved_p;
                }
            } else if line == "endif"
                || line.starts_with("endif")
                    && line[5..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/')
            {
                let _ = cond_stack.pop();
            } else if let Some(rest) = line.strip_prefix("define") {
                if rest.starts_with(|c: char| c.is_ascii_whitespace()) {
                    let rest = rest.trim_start();
                    let name_end = rest
                        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .unwrap_or(rest.len());
                    if name_end > 0 {
                        let name = &rest[..name_end];
                        if rest[name_end..].starts_with('(') && seen.insert(name.to_string()) {
                            symbols.push(name.to_string());
                        }
                    }
                }
            }
            last_ident = None;
            continue;
        }

        if b == b'{' {
            brace_depth += 1;
            last_ident = None;
            i += 1;
            continue;
        }
        if b == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            last_ident = None;
            i += 1;
            continue;
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = std::str::from_utf8(&bytes[start..i]).unwrap_or("");
            if brace_depth == 0 && paren_depth == 0 {
                last_ident = Some(ident.to_string());
            }
            continue;
        }

        if b == b'(' {
            if brace_depth == 0 && paren_depth == 0 {
                if let Some(name) = last_ident.take() {
                    if !is_c_kw(&name) && !name.starts_with("MULK_") && seen.insert(name.clone()) {
                        symbols.push(name);
                    }
                }
            }
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            last_ident = None;
            i += 1;
            continue;
        }

        if !b.is_ascii_whitespace() {
            last_ident = None;
        }
        i += 1;
    }

    symbols
}

fn extract_c_header_wcet_ns(header_src: &str) -> Option<u64> {
    for line in header_src.lines().take(24) {
        if let Some(pos) = line.find("@mulk-wcet-ns:") {
            let rest = line[pos + "@mulk-wcet-ns:".len()..].trim();
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '_').collect();
            if let Ok(v) = digits.replace('_', "").parse::<u64>() {
                return Some(v);
            }
        }
    }
    None
}

fn resolve_c_header_path(
    entry_dir: Option<&PathBuf>,
    search_roots: &[PathBuf],
    hdr: &str,
) -> Option<(PathBuf, bool)> {
    let std_root = find_toolchain_std_root();
    let hdr_norm = hdr.replace('\\', "/");
    if hdr_norm.starts_with("std/") {
        if let Some(std_parent) = std_root.as_ref().and_then(|r| r.parent().map(Path::to_path_buf)) {
            let cand = std_parent.join(hdr);
            if cand.is_file() {
                let trusted = is_path_in_toolchain_std(&cand.to_string_lossy(), std_root.as_deref());
                return Some((cand, trusted));
            }
        }
    }
    let hdr_path = Path::new(hdr);
    if hdr_path.is_file() {
        let trusted = is_path_in_toolchain_std(&hdr_path.to_string_lossy(), std_root.as_deref());
        return Some((hdr_path.to_path_buf(), trusted));
    }
    if let Some(ed) = entry_dir {
        let candidate = ed.join(hdr);
        if candidate.is_file() {
            let trusted = is_path_in_toolchain_std(&candidate.to_string_lossy(), std_root.as_deref());
            return Some((candidate, trusted));
        }
    }
    for root in search_roots {
        let c1 = root.join(hdr);
        if c1.is_file() {
            let trusted = is_path_in_toolchain_std(&c1.to_string_lossy(), std_root.as_deref());
            return Some((c1, trusted));
        }
        let c2 = root.join("std").join(hdr);
        if c2.is_file() {
            let trusted = is_path_in_toolchain_std(&c2.to_string_lossy(), std_root.as_deref());
            return Some((c2, trusted));
        }
    }
    None
}

/// Scans `import c "..."` headers and returns both declared C symbols and explicit/trusted `@wcet(ns: N)` bounds.
pub fn collect_c_header_symbols_and_wcets_for_modules(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    imported: &[Module],
) -> (Vec<String>, HashMap<String, u64>) {
    let mut symbols = Vec::new();
    let mut wcets = HashMap::new();
    let mut seen_hdrs = HashSet::new();
    let mut seen_syms = HashSet::new();
    let entry_dir = Path::new(entry_path).parent().map(Path::to_path_buf);

    for m in std::iter::once(module).chain(imported.iter()) {
        for imp in &m.imports {
            let Some(hdr) = &imp.c_header else {
                continue;
            };
            let hdr_key = format!("{}:{:?}", hdr, imp.wcet_ns);
            if !seen_hdrs.insert(hdr_key) {
                continue;
            }
            if let Some((p, is_trusted_std)) =
                resolve_c_header_path(entry_dir.as_ref(), search_roots, hdr)
            {
                if let Ok(src) = fs::read_to_string(&p) {
                    let hdr_wcet = if is_trusted_std {
                        match (imp.wcet_ns, extract_c_header_wcet_ns(&src)) {
                            (Some(u), Some(t)) => Some(u.max(t)),
                            (Some(u), None) => Some(u),
                            (None, Some(t)) => Some(t),
                            (None, None) => None,
                        }
                    } else {
                        imp.wcet_ns
                    };
                    for s in extract_c_header_symbols(&src) {
                        if let Some(w) = hdr_wcet {
                            wcets
                                .entry(s.clone())
                                .and_modify(|prev: &mut u64| *prev = (*prev).max(w))
                                .or_insert(w);
                        }
                        if seen_syms.insert(s.clone()) {
                            symbols.push(s);
                        }
                    }
                }
            }
        }
    }
    (symbols, wcets)
}

/// Resolves and scans all `import c "..."` headers referenced by `module` and `imported` modules.
pub fn collect_c_header_symbols_for_modules(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    imported: &[Module],
) -> Vec<String> {
    collect_c_header_symbols_and_wcets_for_modules(entry_path, search_roots, module, imported).0
}

/// Converts a `file://` LSP URI to a local filesystem path when applicable.
pub fn lsp_uri_to_path(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("file://") {
        rest.replace("%20", " ")
    } else {
        uri.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_c_symbols_handles_conditional_braces() {
        let hdr = r#"
static inline int helper_before(void) {
#if defined(_WIN32)
    for (int i = 0; i < 1; ++i) {
#else
    for (int i = 0; i < 2; ++i) {
#endif
        return i;
    }
}
static inline int mulk_after_cond(int x) { return x + 1; }
"#;
        let syms = extract_c_header_symbols(hdr);
        assert!(syms.contains(&"helper_before".to_string()));
        assert!(syms.contains(&"mulk_after_cond".to_string()));
    }
}
