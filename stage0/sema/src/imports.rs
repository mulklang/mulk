use std::collections::HashSet;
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

/// Finds candidate `.mlk` files for all non-virtual (`hal`/`c`/`mulk`) imports of `module`.
pub fn find_module_import_candidates(search_roots: &[PathBuf], module: &Module) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for imp in &module.imports {
        let Some(root) = imp.path.first().map(|s| s.as_str()) else {
            continue;
        };
        if root == "hal" || root == "c" {
            continue;
        }
        if root == "mulk" && imp.path.get(1).map(|s| s.as_str()) == Some("schema") {
            continue;
        }
        let mapped_path: Vec<String> = if root == "mulk" {
            let mut v = vec!["std".to_string()];
            v.extend(imp.path[1..].iter().cloned());
            v
        } else {
            imp.path.clone()
        };
        let mapped_root = mapped_path[0].as_str();
        let mut candidates: Vec<PathBuf> = Vec::new();
        for base in search_roots {
            let rel_dir = mapped_path.iter().fold(base.clone(), |acc, s| acc.join(s));
            let rel_file = rel_dir.with_extension("mlk");
            if rel_file.is_file() {
                candidates.push(rel_file);
            }
            collect_mlk_in_dir(&rel_dir, &mut candidates);
            if candidates.is_empty() && mapped_path.len() >= 2 {
                collect_mlk_in_dir(&base.join(mapped_root).join(&mapped_path[1]), &mut candidates);
            }
            if !candidates.is_empty() {
                break;
            }
        }
        out.extend(candidates);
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
        // Preprocessor line: extract `#define NAME(` function macros
        if b == b'#' {
            let line_start = i + 1;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            let line = std::str::from_utf8(&bytes[line_start..i]).unwrap_or("").trim_start();
            if let Some(rest) = line.strip_prefix("define") {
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

/// Resolves and scans all `import c "..."` headers referenced by `module` and `imported` modules.
pub fn collect_c_header_symbols_for_modules(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    imported: &[Module],
) -> Vec<String> {
    let mut symbols = Vec::new();
    let mut seen_hdrs = HashSet::new();
    let mut seen_syms = HashSet::new();
    let entry_dir = Path::new(entry_path).parent().map(Path::to_path_buf);

    for m in std::iter::once(module).chain(imported.iter()) {
        for imp in &m.imports {
            let Some(hdr) = &imp.c_header else {
                continue;
            };
            if !seen_hdrs.insert(hdr.clone()) {
                continue;
            }
            let mut found: Option<PathBuf> = None;
            let hdr_path = Path::new(hdr);
            if hdr_path.is_file() {
                found = Some(hdr_path.to_path_buf());
            } else if let Some(ed) = &entry_dir {
                let candidate = ed.join(hdr);
                if candidate.is_file() {
                    found = Some(candidate);
                }
            }
            if found.is_none() {
                for root in search_roots {
                    let c1 = root.join(hdr);
                    if c1.is_file() {
                        found = Some(c1);
                        break;
                    }
                    let c2 = root.join("std").join(hdr);
                    if c2.is_file() {
                        found = Some(c2);
                        break;
                    }
                }
            }
            if let Some(p) = found {
                if let Ok(src) = fs::read_to_string(&p) {
                    for s in extract_c_header_symbols(&src) {
                        if seen_syms.insert(s.clone()) {
                            symbols.push(s);
                        }
                    }
                }
            }
        }
    }
    symbols
}

/// Converts a `file://` LSP URI to a local filesystem path when applicable.
pub fn lsp_uri_to_path(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("file://") {
        rest.replace("%20", " ")
    } else {
        uri.to_string()
    }
}
