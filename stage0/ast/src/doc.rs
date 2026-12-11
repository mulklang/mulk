use std::collections::HashMap;

use crate::{DimArg, Item, Module, TypeArg, TypeExpr};

/// Extracted Markdown docstrings (`//!` module header and `///` declarations) for a parsed module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleDocs {
    pub module_doc: Option<String>,
    pub item_docs: Vec<Option<String>>,
    pub field_docs: HashMap<(String, String), String>,
    pub variant_docs: HashMap<(String, String), String>,
    pub method_docs: HashMap<(String, String), String>,
}

impl ModuleDocs {
    /// Looks up the docstring for a top-level item by kind/name if present.
    pub fn doc_for_item<'a>(&'a self, module: &Module, index: usize) -> Option<&'a str> {
        let _ = module;
        self.item_docs.get(index).and_then(|d| d.as_deref())
    }

    /// Looks up the docstring for a top-level declaration matching `name` (`func`, `task`, `record`, `enum`, `trait`).
    pub fn doc_for_named_item<'a>(&'a self, module: &Module, name: &str) -> Option<&'a str> {
        for (idx, item) in module.items.iter().enumerate() {
            let item_name = match item {
                Item::Func(f) => Some(f.name.as_str()),
                Item::Task(t) => Some(t.name.as_str()),
                Item::Record(r) => Some(r.name.as_str()),
                Item::Enum(e) => Some(e.name.as_str()),
                Item::Trait(tr) => Some(tr.name.as_str()),
                Item::Test(t) => Some(t.name.as_str()),
                Item::Impl(_) | Item::Route(_) => None,
            };
            if item_name == Some(name) {
                if let Some(d) = self.doc_for_item(module, idx) {
                    return Some(d);
                }
            }
        }
        None
    }
}

/// Extracts `//!` module docstrings and `///` declaration/field/variant/method docstrings from source text.
pub fn extract_module_docs(src: &str, module: &Module) -> ModuleDocs {
    let mut docs = ModuleDocs {
        module_doc: extract_module_header_doc(src, module),
        item_docs: Vec::with_capacity(module.items.len()),
        ..ModuleDocs::default()
    };

    for item in &module.items {
        let span = item_span(item);
        docs.item_docs.push(extract_leading_doc(src, span.offset));

        match item {
            Item::Record(r) => {
                for field in &r.fields {
                    if let Some(fd) = extract_leading_doc(src, field.span.offset) {
                        docs.field_docs
                            .insert((r.name.clone(), field.name.clone()), fd);
                    }
                }
            }
            Item::Enum(e) => {
                for v in &e.variants {
                    if let Some(vd) = extract_leading_doc(src, v.span.offset) {
                        docs.variant_docs
                            .insert((e.name.clone(), v.name.clone()), vd);
                    }
                }
            }
            Item::Trait(tr) => {
                for m in &tr.methods {
                    if let Some(md) = extract_leading_doc(src, m.span.offset) {
                        docs.method_docs
                            .insert((tr.name.clone(), m.name.clone()), md);
                    }
                }
            }
            Item::Impl(im) => {
                let target_name = im
                    .trait_name
                    .clone()
                    .unwrap_or_else(|| im.target.name.clone());
                for m in &im.methods {
                    if let Some(md) = extract_leading_doc(src, m.span.offset) {
                        docs.method_docs
                            .insert((target_name.clone(), m.name.clone()), md);
                    }
                }
            }
            _ => {}
        }
    }

    docs
}

/// Standard doc comment section headings, in their recommended order.
///
/// Capabilities, memory policy and timing budgets are not documented in prose: `mulk doc`
/// renders them from the signature, so they can never drift from the code.
pub const DOC_SECTIONS: &[&str] = &["Parameters", "Returns", "Errors", "Traps", "Security", "Example"];

/// Splits a docstring into its summary text and its `# Heading` sections.
///
/// Returns `(heading, body)` pairs; the summary before the first heading has an empty heading.
/// Lines inside fenced code blocks are never treated as headings.
pub fn doc_sections(doc: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
    let mut in_fence = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            if let Some(h) = line.strip_prefix("# ") {
                out.push((h.trim().to_string(), String::new()));
                continue;
            }
        }
        let body = &mut out.last_mut().expect("at least one section").1;
        body.push_str(line);
        body.push('\n');
    }
    out
}

/// Returns true when the docstring has a `# <heading>` section (case-insensitive; `Examples` matches `Example`).
pub fn has_doc_section(doc: &str, heading: &str) -> bool {
    doc_sections(doc).iter().any(|(h, _)| section_matches(h, heading))
}

fn section_matches(found: &str, wanted: &str) -> bool {
    let f = found.to_ascii_lowercase();
    let w = wanted.to_ascii_lowercase();
    f == w || f == format!("{}s", w)
}

/// Returns the runnable code blocks from a docstring's `# Example` section.
///
/// Blocks fenced with ` ```mulk `, ` ```mlk ` or a bare ` ``` ` are returned; blocks tagged
/// ` ```mulk,ignore `, ` ```text ` or any other language are skipped.
pub fn doc_example_blocks(doc: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    for (heading, body) in doc_sections(doc) {
        if !section_matches(&heading, "Example") {
            continue;
        }
        let mut current: Option<String> = None;
        let mut runnable = false;
        for line in body.lines() {
            let t = line.trim_start();
            if let Some(info) = t.strip_prefix("```") {
                match current.take() {
                    Some(code) => {
                        if runnable {
                            blocks.push(code);
                        }
                    }
                    None => {
                        let info = info.trim();
                        runnable = info.is_empty() || info == "mulk" || info == "mlk";
                        current = Some(String::new());
                    }
                }
                continue;
            }
            if let Some(code) = current.as_mut() {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    blocks
}

/// Returns the first paragraph (trimmed) of a Markdown docstring for compact listings.
pub fn first_summary_line(doc: &str) -> String {
    doc.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("")
        .to_string()
}

/// Formats a `TypeExpr` including generic parameters, dimensions, tensor shapes, and `?`.
pub fn format_type_expr(t: &TypeExpr) -> String {
    let mut s = t.name.clone();
    if !t.generics.is_empty() {
        let gs: Vec<String> = t
            .generics
            .iter()
            .map(|g| match g {
                TypeArg::Type(sub) => format_type_expr(sub),
                TypeArg::Dim(d) => format_dim_arg(d),
                TypeArg::Shape(ds) => format!(
                    "[{}]",
                    ds.iter().map(format_dim_arg).collect::<Vec<_>>().join(", ")
                ),
            })
            .collect();
        s.push('<');
        s.push_str(&gs.join(", "));
        s.push('>');
    }
    if t.optional {
        s.push('?');
    }
    s
}

fn format_dim_arg(d: &DimArg) -> String {
    match d {
        DimArg::Const(n) => n.to_string(),
        DimArg::Named(s) => s.clone(),
    }
}

fn item_span(item: &Item) -> crate::Span {
    match item {
        Item::Task(t) => t.span,
        Item::Func(f) => f.span,
        Item::Record(r) => r.span,
        Item::Enum(e) => e.span,
        Item::Trait(tr) => tr.span,
        Item::Impl(im) => im.span,
        Item::Test(t) => t.span,
        Item::Route(rt) => rt.span,
    }
}

fn strip_doc_prefix<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let rest = line.trim_start().strip_prefix(marker)?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

fn extract_module_header_doc(src: &str, module: &Module) -> Option<String> {
    let stop_offset = module
        .items
        .first()
        .map(|i| item_span(i).offset)
        .or_else(|| module.imports.first().map(|i| i.span.offset))
        .unwrap_or(src.len())
        .min(src.len());
    let header_slice = &src[..stop_offset];
    let mut lines = Vec::new();
    for raw_line in header_slice.lines() {
        let clean = raw_line.trim_end_matches('\r');
        let trimmed = clean.trim_start();
        if let Some(content) = strip_doc_prefix(trimmed, "//!") {
            lines.push(content.to_string());
        } else if !lines.is_empty() && !trimmed.is_empty() && !trimmed.starts_with("//") {
            // Stop collecting once code (`module ...`) starts after `//!` block unless more `//!` immediately follow `module`
            if !trimmed.starts_with("module ") {
                break;
            }
        }
    }
    normalize_doc_lines(lines)
}

fn extract_leading_doc(src: &str, byte_offset: usize) -> Option<String> {
    if src.is_empty() || byte_offset > src.len() {
        return None;
    }
    // Find start of line containing `byte_offset`.
    let line_start = src[..byte_offset]
        .rfind('\n')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let before = &src[..line_start];
    let mut collected = Vec::new();
    let mut in_attr_zone = true;

    for raw_line in before.lines().rev() {
        let clean = raw_line.trim_end_matches('\r');
        let trimmed = clean.trim_start();

        if let Some(content) = strip_doc_prefix(trimmed, "///") {
            in_attr_zone = false;
            collected.push(content.to_string());
            continue;
        }
        // Allow `@attribute(...)` lines cleanly between `///` and the declaration.
        if in_attr_zone && trimmed.starts_with('@') {
            continue;
        }
        break;
    }

    collected.reverse();
    normalize_doc_lines(collected)
}

fn normalize_doc_lines(mut lines: Vec<String>) -> Option<String> {
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, FieldDecl, FuncDecl, ModuleDecl, Param, RecordDecl, Span, TypeExpr};

    #[test]
    fn extracts_module_item_field_and_attributed_docstrings() {
        let src = "//! Module overview line 1.\n//! Module overview line 2.\nmodule demo.docs\n\n/// Config schema.\n/// Validates limits.\n@wire(little)\nrecord Config {\n    /// Port number.\n    port: i64\n}\n\n/// Compute step.\n/// - `x`: input value\n@abi(stable)\nfunc compute(x: i64) -> i64\n    allow: []\n{\n    return x\n}\n";
        let cfg_off = src.find("record Config").unwrap();
        let port_off = src.find("port: i64").unwrap();
        let fn_off = src.find("@abi(stable)").unwrap();
        let m = Module {
            path: Some(ModuleDecl {
                path: vec!["demo".into(), "docs".into()],
                span: Span::dummy(),
            }),
            imports: vec![],
            items: vec![
                Item::Record(RecordDecl {
                    name: "Config".into(),
                    type_params: vec![],
                    is_table: false,
                    wire_endian: Some("little".into()),
                    tenant_scope: None,
                    align_bytes: None,
                    attributes: vec!["@wire(little)".into()],
                    fields: vec![FieldDecl {
                        name: "port".into(),
                        is_secret: false,
                        ty: TypeExpr {
                            name: "i64".into(),
                            generics: vec![],
                            optional: false,
                            span: Span::dummy(),
                        },
                        limit: None,
                        default_val: None,
                        annotations: vec![],
                        span: Span {
                            file_id: 0,
                            line: 10,
                            col: 5,
                            offset: port_off,
                            len: 4,
                        },
                    }],
                    ensures: vec![],
                    allow_unknown_fields: false,
                    span: Span {
                        file_id: 0,
                        line: 8,
                        col: 1,
                        offset: cfg_off,
                        len: 6,
                    },
                }),
                Item::Func(FuncDecl {
                    name: "compute".into(),
                    type_params: vec![],
                    trait_bounds: vec![],
                    params: vec![Param {
                        mode: None,
                        is_secret: false,
                        name: "x".into(),
                        ty: TypeExpr {
                            name: "i64".into(),
                            generics: vec![],
                            optional: false,
                            span: Span::dummy(),
                        },
                        span: Span::dummy(),
                    }],
                    return_type: None,
                    throws: None,
                    allow: Some(vec![]),
                    memory: None,
                    abi_stable: true,
                    system_admin: false,
                    declassifies: false,
                    requires: vec![],
                    ensures: vec![],
                    body: Block {
                        stmts: vec![],
                        span: Span::dummy(),
                    },
                    span: Span {
                        file_id: 0,
                        line: 15,
                        col: 1,
                        offset: fn_off,
                        len: 4,
                    },
                }),
            ],
            span: Span::dummy(),
            source_file: None,
        };

        let docs = extract_module_docs(src, &m);
        assert_eq!(
            docs.module_doc.as_deref(),
            Some("Module overview line 1.\nModule overview line 2.")
        );
        assert_eq!(
            docs.item_docs[0].as_deref(),
            Some("Config schema.\nValidates limits.")
        );
        assert_eq!(
            docs.field_docs.get(&("Config".into(), "port".into())).map(String::as_str),
            Some("Port number.")
        );
        assert_eq!(
            docs.item_docs[1].as_deref(),
            Some("Compute step.\n- `x`: input value")
        );
        assert_eq!(
            first_summary_line(docs.item_docs[1].as_deref().unwrap()),
            "Compute step."
        );
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;

    const DOC: &str = "Signs a token.\n\n# Security\nKeep `key` secret.\n\n# Example\n```mulk\nmodule demo\n# not a heading\n```\n```mulk,ignore\nskipped\n```\n";

    #[test]
    fn sections_split_on_headings_outside_fences() {
        let s = doc_sections(DOC);
        let heads: Vec<&str> = s.iter().map(|(h, _)| h.as_str()).collect();
        assert_eq!(heads, vec!["", "Security", "Example"]);
        assert!(has_doc_section(DOC, "security"));
        assert!(!has_doc_section(DOC, "Errors"));
    }

    #[test]
    fn example_blocks_skip_ignored_fences() {
        let b = doc_example_blocks(DOC);
        assert_eq!(b, vec!["module demo\n# not a heading\n".to_string()]);
        let mlk = "Does a thing.\n\n# Example\n```mlk\nmodule demo2\n```\n";
        assert_eq!(doc_example_blocks(mlk), vec!["module demo2\n".to_string()]);
    }
}
