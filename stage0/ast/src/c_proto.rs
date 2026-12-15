#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CProtoRetType {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    Str,
    Void,
    Sealed,
}

fn is_c_stmt_or_attr_kw(s: &str) -> bool {
    matches!(
        s,
        "if" | "for"
            | "while"
            | "switch"
            | "return"
            | "sizeof"
            | "typeof"
            | "__typeof__"
            | "defined"
            | "_Static_assert"
            | "__attribute__"
            | "__declspec"
            | "__asm__"
            | "_Alignas"
            | "static"
            | "inline"
            | "__inline"
            | "__inline__"
            | "__forceinline"
            | "extern"
            | "const"
            | "volatile"
            | "restrict"
            | "__restrict"
            | "__restrict__"
            | "struct"
            | "enum"
            | "union"
            | "typedef"
    )
}

fn is_attr_with_parens(s: &str) -> bool {
    matches!(
        s,
        "__attribute__" | "__declspec" | "__typeof__" | "typeof" | "_Alignas" | "__asm__"
    )
}

fn is_c_qualifier_or_linkage(s: &str) -> bool {
    matches!(
        s,
        "static"
            | "inline"
            | "__inline"
            | "__inline__"
            | "__forceinline"
            | "extern"
            | "const"
            | "volatile"
            | "restrict"
            | "__restrict"
            | "__restrict__"
            | "__extension__"
    ) || (s.len() >= 2
        && s.starts_with("MULK_")
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
}

fn classify_c_return_tokens_with_typedefs(
    tokens: &[String],
    typedefs: &std::collections::HashMap<String, CProtoRetType>,
) -> Option<CProtoRetType> {
    if tokens.is_empty() || tokens.iter().any(|t| t == "typedef") {
        return None;
    }
    let filtered: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|t| !is_c_qualifier_or_linkage(t))
        .collect();
    if filtered.is_empty() {
        return None;
    }
    if filtered.contains(&"*") {
        let non_ptr: Vec<&str> = filtered.iter().copied().filter(|t| *t != "*").collect();
        let star_count = filtered.iter().filter(|t| **t == "*").count();
        if star_count == 1 && non_ptr == ["char"] {
            return Some(CProtoRetType::Str);
        }
        return None;
    }
    match filtered.as_slice() {
        ["bool"] | ["_Bool"] => Some(CProtoRetType::Bool),
        ["double"] | ["long", "double"] => Some(CProtoRetType::F64),
        ["float"] => Some(CProtoRetType::F32),
        ["void"] => Some(CProtoRetType::Void),
        ["MulkSealed"] => Some(CProtoRetType::Sealed),
        ["enum", _] => Some(CProtoRetType::I32),
        ["int64_t"] | ["int_least64_t"] | ["int_fast64_t"] | ["ssize_t"] | ["ptrdiff_t"]
        | ["intptr_t"] | ["intmax_t"] | ["long"] | ["long", "int"] | ["signed", "long"]
        | ["signed", "long", "int"] | ["long", "long"] | ["long", "long", "int"]
        | ["signed", "long", "long"] | ["signed", "long", "long", "int"] => Some(CProtoRetType::I64),
        ["uint64_t"] | ["uint_least64_t"] | ["uint_fast64_t"] | ["size_t"] | ["uintptr_t"]
        | ["uintmax_t"] | ["unsigned", "long"] | ["unsigned", "long", "int"]
        | ["unsigned", "long", "long"] | ["unsigned", "long", "long", "int"] => {
            Some(CProtoRetType::U64)
        }
        ["int32_t"] | ["int_least32_t"] | ["int_fast32_t"] | ["int"] | ["signed"]
        | ["signed", "int"] => Some(CProtoRetType::I32),
        ["uint32_t"] | ["uint_least32_t"] | ["uint_fast32_t"] | ["unsigned"]
        | ["unsigned", "int"] => Some(CProtoRetType::U32),
        ["int16_t"] | ["int_least16_t"] | ["int_fast16_t"] | ["short"] | ["short", "int"]
        | ["signed", "short"] | ["signed", "short", "int"] => Some(CProtoRetType::I16),
        ["uint16_t"] | ["uint_least16_t"] | ["uint_fast16_t"] | ["unsigned", "short"]
        | ["unsigned", "short", "int"] => Some(CProtoRetType::U16),
        ["int8_t"] | ["int_least8_t"] | ["int_fast8_t"] | ["signed", "char"] => {
            Some(CProtoRetType::I8)
        }
        ["uint8_t"] | ["uint_least8_t"] | ["uint_fast8_t"] | ["unsigned", "char"] => {
            Some(CProtoRetType::U8)
        }
        [alias] => typedefs.get(*alias).copied(),
        _ => None,
    }
}

/// Extracts C function and function-like macro declarations along with parsed scalar/`const char*`/`void` return types.
pub fn extract_c_header_prototypes(header_src: &str) -> Vec<(String, Option<CProtoRetType>)> {
    let mut typedefs = std::collections::HashMap::new();
    extract_c_header_prototypes_with_typedefs(header_src, &mut typedefs)
}

/// Extracts C prototypes while sharing discovered scalar/`enum`/`char*` `typedef` aliases across included headers.
pub fn extract_c_header_prototypes_with_typedefs(
    header_src: &str,
    typedefs: &mut std::collections::HashMap<String, CProtoRetType>,
) -> Vec<(String, Option<CProtoRetType>)> {
    let mut protos: Vec<(String, Option<CProtoRetType>)> = Vec::new();
    let mut seen_idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let bytes = header_src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut cond_stack: Vec<(usize, usize)> = Vec::new();
    let mut decl_tokens: Vec<String> = Vec::new();
    let mut pending_enum_typedef = false;

    while i < n {
        let b = bytes[i];
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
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
            decl_tokens.clear();
            continue;
        }
        if b == b'#' {
            let line_start = i + 1;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            let line = std::str::from_utf8(&bytes[line_start..i]).unwrap_or("").trim_start();
            if line.starts_with("ifdef")
                || line.starts_with("ifndef")
                || (line.starts_with("if")
                    && line[2..].starts_with(|c: char| c.is_ascii_whitespace() || c == '('))
            {
                cond_stack.push((brace_depth, paren_depth));
            } else if line.starts_with("elif")
                || line == "else"
                || (line.starts_with("else")
                    && line[4..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/'))
            {
                if let Some(&(saved_b, saved_p)) = cond_stack.last() {
                    brace_depth = saved_b;
                    paren_depth = saved_p;
                }
            } else if line == "endif"
                || (line.starts_with("endif")
                    && line[5..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/'))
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
                        if rest[name_end..].starts_with('(') && !seen_idx.contains_key(name) {
                            seen_idx.insert(name.to_string(), protos.len());
                            protos.push((name.to_string(), None));
                        }
                    }
                }
            }
            decl_tokens.clear();
            continue;
        }

        if b == b'{' {
            if brace_depth == 0
                && paren_depth == 0
                && decl_tokens.iter().any(|t| t == "typedef")
                && decl_tokens.iter().any(|t| t == "enum")
            {
                pending_enum_typedef = true;
            }
            brace_depth += 1;
            decl_tokens.clear();
            i += 1;
            continue;
        }
        if b == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            decl_tokens.clear();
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
                if is_attr_with_parens(ident) {
                    while i < n && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < n && bytes[i] == b'(' {
                        let mut depth = 0usize;
                        while i < n {
                            if bytes[i] == b'(' {
                                depth += 1;
                            } else if bytes[i] == b')' {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    i += 1;
                                    break;
                                }
                            }
                            i += 1;
                        }
                    }
                    continue;
                }
                decl_tokens.push(ident.to_string());
            }
            continue;
        }

        if brace_depth == 0 && paren_depth == 0 && b == b'*' {
            decl_tokens.push("*".to_string());
            i += 1;
            continue;
        }

        if b == b'(' {
            if brace_depth == 0 && paren_depth == 0 {
                let is_typedef = decl_tokens.iter().any(|t| t == "typedef");
                if !is_typedef {
                    if let Some(name) = decl_tokens.last().cloned() {
                        if !is_c_stmt_or_attr_kw(&name) && name != "*" && !name.starts_with("MULK_") {
                            let ret_ty = classify_c_return_tokens_with_typedefs(
                                &decl_tokens[..decl_tokens.len() - 1],
                                typedefs,
                            );
                            if let Some(&idx) = seen_idx.get(&name) {
                                if protos[idx].1.is_none() && ret_ty.is_some() {
                                    protos[idx].1 = ret_ty;
                                }
                            } else {
                                seen_idx.insert(name.clone(), protos.len());
                                protos.push((name, ret_ty));
                            }
                        }
                    }
                }
                pending_enum_typedef = false;
                decl_tokens.clear();
            }
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            decl_tokens.clear();
            i += 1;
            continue;
        }

        if b == b';' {
            if brace_depth == 0 && paren_depth == 0 {
                if pending_enum_typedef {
                    if let Some(alias) = decl_tokens.last() {
                        if alias != "*"
                            && !decl_tokens.contains(&"*".to_string())
                            && !is_c_stmt_or_attr_kw(alias)
                        {
                            typedefs.insert(alias.clone(), CProtoRetType::I32);
                        }
                    }
                    pending_enum_typedef = false;
                } else if decl_tokens.len() >= 3 && decl_tokens[0] == "typedef" {
                    let alias = decl_tokens.last().unwrap().clone();
                    if alias != "*" && !is_c_stmt_or_attr_kw(&alias) {
                        if let Some(rt) = classify_c_return_tokens_with_typedefs(
                            &decl_tokens[1..decl_tokens.len() - 1],
                            typedefs,
                        ) {
                            typedefs.insert(alias, rt);
                        }
                    }
                }
                decl_tokens.clear();
            }
        } else if (b == b',' || b == b'=') && brace_depth == 0 && paren_depth == 0 {
            decl_tokens.clear();
        } else if !b.is_ascii_whitespace() && brace_depth == 0 && paren_depth == 0 {
            pending_enum_typedef = false;
            decl_tokens.clear();
        }
        i += 1;
    }

    protos
}

/// Extracts quoted `#include "..."` paths from a C header source string.
pub fn extract_local_c_includes(header_src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in header_src.lines() {
        let t = line.trim_start();
        if let Some(after) = t.strip_prefix('#') {
            let after = after.trim_start();
            if let Some(rest) = after.strip_prefix("include") {
                let rest = rest.trim_start();
                if let Some(inner) = rest.strip_prefix('"') {
                    if let Some(end) = inner.find('"') {
                        out.push(inner[..end].to_string());
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_c_scalar_and_string_return_types() {
        let hdr = r#"
typedef struct { int x; } OpaqueThing;
MULK_STR_UNUSED static inline int64_t mulk_str_len(const char* s) { return 0; }
static inline uint64_t mulk_hw_timestamp_ns(void) { return 0; }
static inline int hw_step(int x) { return x + 1; }
static inline double gain_val(double x) { return x; }
static inline const char* greet_c(void) { return "hi"; }
static inline bool is_ready(void) { return true; }
static inline void ping_c(void) {}
static inline OpaqueThing* make_opaque(void) { return 0; }
#define BAD_MACRO(x) ((x) + 1)
"#;
        let map: std::collections::HashMap<_, _> =
            extract_c_header_prototypes(hdr).into_iter().collect();
        assert_eq!(map.get("mulk_str_len"), Some(&Some(CProtoRetType::I64)));
        assert_eq!(map.get("mulk_hw_timestamp_ns"), Some(&Some(CProtoRetType::U64)));
        assert_eq!(map.get("hw_step"), Some(&Some(CProtoRetType::I32)));
        assert_eq!(map.get("gain_val"), Some(&Some(CProtoRetType::F64)));
        assert_eq!(map.get("greet_c"), Some(&Some(CProtoRetType::Str)));
        assert_eq!(map.get("is_ready"), Some(&Some(CProtoRetType::Bool)));
        assert_eq!(map.get("ping_c"), Some(&Some(CProtoRetType::Void)));
        assert_eq!(map.get("make_opaque"), Some(&None));
        assert_eq!(map.get("BAD_MACRO"), Some(&None));
    }

    #[test]
    fn resolves_typedef_and_enum_return_types() {
        let hdr = r#"
typedef uint64_t hal_tick_t;
typedef hal_tick_t board_tick_t;
typedef const char* hal_name_t;
typedef void* hal_opaque_t;
typedef struct OpaqueRec { int x; } OpaqueRec;
typedef enum { HAL_OK = 0, HAL_ERR = 1 } hal_status_t;
enum hal_mode { MODE_IDLE = 0 };

static inline board_tick_t read_board_ticks(void) { return 9007199254740993ULL; }
static inline hal_status_t poll_hal_status(void) { return HAL_OK; }
static inline enum hal_mode current_mode(void) { return MODE_IDLE; }
static inline hal_name_t board_name(void) { return "orb"; }
static inline hal_opaque_t get_handle(void) { return 0; }
static inline OpaqueRec make_rec(void) { OpaqueRec r = {0}; return r; }
"#;
        let map: std::collections::HashMap<_, _> =
            extract_c_header_prototypes(hdr).into_iter().collect();
        assert_eq!(map.get("read_board_ticks"), Some(&Some(CProtoRetType::U64)));
        assert_eq!(map.get("poll_hal_status"), Some(&Some(CProtoRetType::I32)));
        assert_eq!(map.get("current_mode"), Some(&Some(CProtoRetType::I32)));
        assert_eq!(map.get("board_name"), Some(&Some(CProtoRetType::Str)));
        assert_eq!(map.get("get_handle"), Some(&None));
        assert_eq!(map.get("make_rec"), Some(&None));
    }
}
