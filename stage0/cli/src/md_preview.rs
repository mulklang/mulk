use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone)]
pub struct MdHeading {
    pub level: usize,
    pub text: String,
    pub slug: String,
}

#[derive(Debug, Clone)]
pub struct MdCodeBlock {
    pub lang: String,
    pub code: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct MdAnalysis {
    pub headings: Vec<MdHeading>,
    pub code_blocks: Vec<MdCodeBlock>,
    pub words: usize,
    pub unclosed_fence_line: Option<usize>,
    pub broken_links: Vec<(usize, String)>,
}

pub fn cmd_md(args: &[String]) -> ExitCode {
    if args.is_empty() {
        print_md_help();
        return ExitCode::FAILURE;
    }
    match args[0].as_str() {
        "--help" | "-h" | "help" => {
            print_md_help();
            ExitCode::SUCCESS
        }
        "render" => cmd_md_render(&args[1..]),
        "check" => cmd_md_check(&args[1..]),
        "preview" => cmd_md_preview(&args[1..]),
        other if other.ends_with(".md") => cmd_md_preview(args),
        other => {
            eprintln!("error: unknown `mulk md` subcommand `{}`", other);
            print_md_help();
            ExitCode::FAILURE
        }
    }
}

pub fn cmd_preview(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) == Some("--help")
        || args.first().map(String::as_str) == Some("-h")
    {
        print_md_help();
        return ExitCode::SUCCESS;
    }
    cmd_md_preview(args)
}

fn print_md_help() {
    println!(
        "\
Mulk Native Markdown & Preview (`mulk md` / `mulk preview`)

USAGE:
    mulk md render <file.md> [-o out.html] [--fragment] [--json]
    mulk md check <file.md> [--verify-snippets] [--diag=json]
    mulk md preview <file.md> [--port=4321] [--open] [--once] [--diag=json]
    mulk preview <file.md> [--port=4321] [--open] [--once]"
    );
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == ' ' || ch == '-' || ch == '_') && !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

fn is_safe_url(raw: &str) -> bool {
    let t = raw.trim().to_ascii_lowercase();
    if t.is_empty() {
        return false;
    }
    !(t.starts_with("javascript:") || t.starts_with("vbscript:") || t.starts_with("data:"))
}

fn highlight_mulk_code(code: &str) -> String {
    const KWS: &[&str] = &[
        "module", "import", "task", "func", "fn", "record", "table", "enum", "trait", "impl",
        "test", "route", "endpoint", "durable", "let", "var", "read", "edit", "take", "secret",
        "every", "memory", "noHeap", "heap", "arena", "allow", "requires", "ensures", "throws",
        "latest", "or", "orFail", "fail", "always", "onFail", "where", "if", "else", "match",
        "for", "while", "break", "continue", "in", "return", "send", "to", "parallel", "race",
        "within", "supervise", "encrypt", "with", "using", "on", "true", "false",
    ];
    const TYPES: &[&str] = &[
        "i64", "i32", "u64", "u32", "u8", "f64", "f32", "f16", "bf16", "int8", "int4", "bool",
        "str", "Text", "TextBuf", "Bytes", "Own", "List", "Map", "Set", "Lock", "ReadWrite",
        "Atomic", "Option", "Result", "Some", "None", "Ok", "Err", "Muid", "Uuid", "Sealed",
        "TempC", "TempF", "DeltaC", "Kelvin", "Meters", "Radians", "NewtonMeters", "Duration",
        "Tensor", "StaticArena", "Channel", "Port", "Url", "Email",
    ];
    let kw_set: HashSet<&str> = KWS.iter().copied().collect();
    let ty_set: HashSet<&str> = TYPES.iter().copied().collect();

    let mut out = String::with_capacity(code.len() * 2);
    for (li, line) in code.lines().enumerate() {
        if li > 0 {
            out.push('\n');
        }
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                out.push_str("<span class=\"mk-cmt\">");
                out.push_str(&html_escape(&line[i..]));
                out.push_str("</span>");
                i = bytes.len();
                continue;
            }
            if bytes[i] == b'"' {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                out.push_str("<span class=\"mk-str\">");
                out.push_str(&html_escape(&line[start..i]));
                out.push_str("</span>");
                continue;
            }
            if bytes[i] == b'@' {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                out.push_str("<span class=\"mk-attr\">");
                out.push_str(&html_escape(&line[start..i]));
                out.push_str("</span>");
                continue;
            }
            if bytes[i].is_ascii_digit() {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
                out.push_str("<span class=\"mk-num\">");
                out.push_str(&html_escape(&line[start..i]));
                out.push_str("</span>");
                continue;
            }
            if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                if kw_set.contains(word) {
                    out.push_str("<span class=\"mk-kw\">");
                    out.push_str(word);
                    out.push_str("</span>");
                } else if ty_set.contains(word) {
                    out.push_str("<span class=\"mk-ty\">");
                    out.push_str(word);
                    out.push_str("</span>");
                } else {
                    out.push_str(&html_escape(word));
                }
                continue;
            }
            let ch = line[i..].chars().next().unwrap_or(' ');
            out.push_str(&html_escape(&ch.to_string()));
            i += ch.len_utf8();
        }
    }
    out
}

fn render_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        if chars[i] == '`' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '`') {
                let end = i + 1 + rel_end;
                let inner: String = chars[i + 1..end].iter().collect();
                out.push_str("<code>");
                out.push_str(&html_escape(&inner));
                out.push_str("</code>");
                i = end + 1;
                continue;
            }
        }
        if chars[i] == '!' && i + 1 < n && chars[i + 1] == '[' {
            if let Some(rb_rel) = chars[i + 2..].iter().position(|&c| c == ']') {
                let rb = i + 2 + rb_rel;
                if rb + 1 < n && chars[rb + 1] == '(' {
                    if let Some(rp_rel) = chars[rb + 2..].iter().position(|&c| c == ')') {
                        let rp = rb + 2 + rp_rel;
                        let alt: String = chars[i + 2..rb].iter().collect();
                        let url: String = chars[rb + 2..rp].iter().collect();
                        if is_safe_url(&url) {
                            out.push_str("<img src=\"");
                            out.push_str(&html_escape(url.trim()));
                            out.push_str("\" alt=\"");
                            out.push_str(&html_escape(&alt));
                            out.push_str("\" />");
                        }
                        i = rp + 1;
                        continue;
                    }
                }
            }
        }
        if chars[i] == '[' {
            if let Some(rb_rel) = chars[i + 1..].iter().position(|&c| c == ']') {
                let rb = i + 1 + rb_rel;
                if rb + 1 < n && chars[rb + 1] == '(' {
                    if let Some(rp_rel) = chars[rb + 2..].iter().position(|&c| c == ')') {
                        let rp = rb + 2 + rp_rel;
                        let txt: String = chars[i + 1..rb].iter().collect();
                        let url: String = chars[rb + 2..rp].iter().collect();
                        if is_safe_url(&url) {
                            out.push_str("<a href=\"");
                            out.push_str(&html_escape(url.trim()));
                            out.push_str("\">");
                            out.push_str(&render_inline(&txt));
                            out.push_str("</a>");
                        } else {
                            out.push_str(&html_escape(&txt));
                        }
                        i = rp + 1;
                        continue;
                    }
                }
            }
        }
        if i + 1 < n
            && ((chars[i] == '*' && chars[i + 1] == '*') || (chars[i] == '_' && chars[i + 1] == '_'))
        {
            let m = chars[i];
            if let Some(end_rel) = (i + 2..n.saturating_sub(1))
                .find(|&k| chars[k] == m && chars[k + 1] == m)
            {
                let inner: String = chars[i + 2..end_rel].iter().collect();
                out.push_str("<strong>");
                out.push_str(&render_inline(&inner));
                out.push_str("</strong>");
                i = end_rel + 2;
                continue;
            }
        }
        if i + 1 < n && chars[i] == '~' && chars[i + 1] == '~' {
            if let Some(end_rel) =
                (i + 2..n.saturating_sub(1)).find(|&k| chars[k] == '~' && chars[k + 1] == '~')
            {
                let inner: String = chars[i + 2..end_rel].iter().collect();
                out.push_str("<del>");
                out.push_str(&render_inline(&inner));
                out.push_str("</del>");
                i = end_rel + 2;
                continue;
            }
        }
        if (chars[i] == '*' || chars[i] == '_') && i + 1 < n && chars[i + 1] != ' ' {
            let m = chars[i];
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == m) {
                let end = i + 1 + rel_end;
                if end > i + 1 {
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push_str("<em>");
                    out.push_str(&render_inline(&inner));
                    out.push_str("</em>");
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push_str(&html_escape(&chars[i].to_string()));
        i += 1;
    }
    out
}

pub fn analyze_markdown(md: &str, base_dir: Option<&Path>) -> MdAnalysis {
    let mut headings = Vec::new();
    let mut code_blocks = Vec::new();
    let mut words = 0usize;
    let mut unclosed_fence_line = None;
    let mut broken_links = Vec::new();

    let mut in_fence = false;
    let mut fence_lang = String::new();
    let mut fence_start_line = 0usize;
    let mut fence_buf = String::new();

    for (idx, raw_line) in md.lines().enumerate() {
        let ln = idx + 1;
        let t = raw_line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            if !in_fence {
                in_fence = true;
                fence_lang = t.trim_start_matches('`').trim_start_matches('~').trim().to_string();
                fence_start_line = ln;
                fence_buf.clear();
            } else {
                in_fence = false;
                code_blocks.push(MdCodeBlock {
                    lang: fence_lang.clone(),
                    code: fence_buf.clone(),
                    line: fence_start_line,
                });
            }
            continue;
        }
        if in_fence {
            fence_buf.push_str(raw_line);
            fence_buf.push('\n');
            continue;
        }
        let hashes = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && t.chars().nth(hashes) == Some(' ') {
            let htxt = t[hashes + 1..].trim().to_string();
            headings.push(MdHeading {
                level: hashes,
                slug: slugify(&htxt),
                text: htxt,
            });
        }
        words += t.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric())).count();

        if let Some(dir) = base_dir {
            let mut rest = t;
            while let Some(lb) = rest.find("](") {
                let after = &rest[lb + 2..];
                if let Some(rp) = after.find(')') {
                    let target = after[..rp].trim();
                    let rel = target.split('#').next().unwrap_or("").trim();
                    if !rel.is_empty()
                        && !rel.contains(':')
                        && !rel.starts_with("//")
                        && !dir.join(rel).exists()
                    {
                        broken_links.push((ln, target.to_string()));
                    }
                    rest = &after[rp + 1..];
                } else {
                    break;
                }
            }
        }
    }
    if in_fence {
        unclosed_fence_line = Some(fence_start_line);
    }
    MdAnalysis {
        headings,
        code_blocks,
        words,
        unclosed_fence_line,
        broken_links,
    }
}

pub fn render_markdown_fragment(md: &str) -> String {
    let mut out = String::with_capacity(md.len() * 2);
    let mut in_fence = false;
    let mut fence_lang = String::new();
    let mut fence_buf = String::new();
    let mut in_ul = false;
    let mut in_ol = false;
    let mut in_quote = false;
    let mut in_table = false;

    let close_lists = |out: &mut String, ul: &mut bool, ol: &mut bool, q: &mut bool, tbl: &mut bool| {
        if *ul {
            out.push_str("</ul>\n");
            *ul = false;
        }
        if *ol {
            out.push_str("</ol>\n");
            *ol = false;
        }
        if *q {
            out.push_str("</blockquote>\n");
            *q = false;
        }
        if *tbl {
            out.push_str("</tbody></table>\n");
            *tbl = false;
        }
    };

    for raw_line in md.lines() {
        let t = raw_line.trim_end();
        let trimmed = t.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if !in_fence {
                close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
                in_fence = true;
                fence_lang = trimmed
                    .trim_start_matches('`')
                    .trim_start_matches('~')
                    .trim()
                    .to_string();
                fence_buf.clear();
            } else {
                in_fence = false;
                let lower = fence_lang.to_ascii_lowercase();
                let highlighted = if lower == "mulk" || lower == "mlk" {
                    highlight_mulk_code(&fence_buf)
                } else {
                    html_escape(&fence_buf)
                };
                out.push_str(&format!(
                    "<div class=\"code-wrap\"><div class=\"code-bar\"><span>{}</span><button class=\"copy-btn\" onclick=\"copyCode(this)\">Copy</button></div><pre><code class=\"language-{}\">{}</code></pre></div>\n",
                    if fence_lang.is_empty() { "text" } else { &fence_lang },
                    html_escape(&fence_lang),
                    highlighted
                ));
            }
            continue;
        }
        if in_fence {
            fence_buf.push_str(t);
            fence_buf.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            continue;
        }
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && trimmed.chars().nth(hashes) == Some(' ') {
            close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            let txt = trimmed[hashes + 1..].trim();
            let slug = slugify(txt);
            out.push_str(&format!(
                "<h{0} id=\"{1}\">{2}</h{0}>\n",
                hashes,
                html_escape(&slug),
                render_inline(txt)
            ));
            continue;
        }
        if trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-' || c == ' ')
                || trimmed.chars().all(|c| c == '*' || c == ' ')
                || trimmed.chars().all(|c| c == '_' || c == ' '))
        {
            close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            out.push_str("<hr />\n");
            continue;
        }
        if let Some(qrest) = trimmed.strip_prefix('>') {
            if in_ul || in_ol || in_table {
                close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            }
            if !in_quote {
                out.push_str("<blockquote>\n");
                in_quote = true;
            }
            out.push_str(&format!("<p>{}</p>\n", render_inline(qrest.trim_start())));
            continue;
        }
        if in_quote {
            out.push_str("</blockquote>\n");
            in_quote = false;
        }
        if (trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ "))
            && trimmed.len() >= 2
        {
            if in_ol || in_table {
                close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            }
            if !in_ul {
                out.push_str("<ul>\n");
                in_ul = true;
            }
            let item = &trimmed[2..];
            if let Some(rest) = item.strip_prefix("[x] ").or_else(|| item.strip_prefix("[X] ")) {
                out.push_str(&format!(
                    "<li><input type=\"checkbox\" checked disabled /> {}</li>\n",
                    render_inline(rest)
                ));
            } else if let Some(rest) = item.strip_prefix("[ ] ") {
                out.push_str(&format!(
                    "<li><input type=\"checkbox\" disabled /> {}</li>\n",
                    render_inline(rest)
                ));
            } else {
                out.push_str(&format!("<li>{}</li>\n", render_inline(item)));
            }
            continue;
        }
        if let Some((num_part, rest)) = trimmed.split_once(". ") {
            if !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit()) {
                if in_ul || in_table {
                    close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
                }
                if !in_ol {
                    out.push_str("<ol>\n");
                    in_ol = true;
                }
                out.push_str(&format!("<li>{}</li>\n", render_inline(rest)));
                continue;
            }
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            if trimmed
                .chars()
                .all(|c| c == '|' || c == '-' || c == ':' || c == ' ')
            {
                continue;
            }
            if in_ul || in_ol {
                close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
            }
            let cells: Vec<&str> = trimmed[1..trimmed.len() - 1].split('|').map(|c| c.trim()).collect();
            if !in_table {
                out.push_str("<table><thead><tr>");
                for c in &cells {
                    out.push_str(&format!("<th>{}</th>", render_inline(c)));
                }
                out.push_str("</tr></thead><tbody>\n");
                in_table = true;
            } else {
                out.push_str("<tr>");
                for c in &cells {
                    out.push_str(&format!("<td>{}</td>", render_inline(c)));
                }
                out.push_str("</tr>\n");
            }
            continue;
        }
        close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
        out.push_str(&format!("<p>{}</p>\n", render_inline(trimmed)));
    }
    if in_fence {
        out.push_str(&format!("<pre><code>{}</code></pre>\n", html_escape(&fence_buf)));
    }
    close_lists(&mut out, &mut in_ul, &mut in_ol, &mut in_quote, &mut in_table);
    out
}

pub fn render_markdown_document(title: &str, md: &str, live_reload_sse: bool) -> String {
    let analysis = analyze_markdown(md, None);
    let body = render_markdown_fragment(md);
    let mut toc = String::new();
    for h in &analysis.headings {
        let indent = (h.level.saturating_sub(1)) * 12;
        toc.push_str(&format!(
            "<a style=\"padding-left:{}px\" href=\"#{}\">{}</a>\n",
            indent,
            html_escape(&h.slug),
            html_escape(&h.text)
        ));
    }
    let live_script = if live_reload_sse {
        "if (window.EventSource) { const es = new EventSource('/events'); es.onmessage = (e) => { if (e.data === 'reload') location.reload(); }; }"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"/>\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"/>\
<title>{title}</title>\
<style>\
:root{{--bg:#ffffff;--fg:#1f2328;--muted:#57606a;--border:#d0d7de;--code-bg:#f6f8fa;--link:#0969da;--kw:#cf222e;--ty:#8250df;--str:#0a3069;--num:#0550ae;--attr:#953800;}}\
@media(prefers-color-scheme:dark){{:root{{--bg:#0d1117;--fg:#e6edf3;--muted:#8b949e;--border:#30363d;--code-bg:#161b22;--link:#58a6ff;--kw:#ff7b72;--ty:#d2a8ff;--str:#a5d6ff;--num:#79c0ff;--attr:#ffa657;}}}}\
*{{box-sizing:border-box;}}body{{margin:0;background:var(--bg);color:var(--fg);font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;line-height:1.65;display:flex;min-height:100vh;}}\
aside{{width:260px;flex-shrink:0;border-right:1px solid var(--border);padding:20px 14px;position:sticky;top:0;height:100vh;overflow:auto;}}\
aside h4{{margin:0 0 10px;font-size:12px;text-transform:uppercase;letter-spacing:0.06em;color:var(--muted);}}\
aside a{{display:block;color:var(--muted);text-decoration:none;font-size:13px;padding:3px 6px;border-radius:6px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}}\
aside a:hover{{color:var(--fg);background:var(--code-bg);}}\
main{{flex:1;max-width:920px;padding:32px 40px;margin:0 auto;overflow-wrap:anywhere;}}\
@media(max-width:860px){{aside{{display:none;}}main{{padding:20px;}}}}\
h1,h2,h3{{border-bottom:1px solid var(--border);padding-bottom:6px;margin-top:24px;}}a{{color:var(--link);}}\
.code-wrap{{margin:14px 0;border:1px solid var(--border);border-radius:8px;overflow:hidden;background:var(--code-bg);}}\
.code-bar{{display:flex;justify-content:space-between;align-items:center;padding:4px 12px;border-bottom:1px solid var(--border);font-size:12px;color:var(--muted);}}\
.copy-btn{{background:transparent;border:1px solid var(--border);color:var(--fg);border-radius:4px;padding:2px 8px;cursor:pointer;font-size:11px;}}\
pre{{margin:0;padding:14px 16px;overflow:auto;}}code{{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:0.9em;}}\
:not(pre)>code{{background:var(--code-bg);padding:2px 5px;border-radius:4px;}}\
.mk-kw{{color:var(--kw);font-weight:600;}}.mk-ty{{color:var(--ty);}}.mk-str{{color:var(--str);}}.mk-num{{color:var(--num);}}.mk-attr{{color:var(--attr);}}.mk-cmt{{color:var(--muted);font-style:italic;}}\
blockquote{{margin:12px 0;padding:4px 16px;border-left:4px solid var(--border);color:var(--muted);}}\
table{{border-collapse:collapse;width:100%;margin:12px 0;}}th,td{{border:1px solid var(--border);padding:7px 12px;text-align:left;}}th{{background:var(--code-bg);}}\
</style></head><body>\
<aside><h4>Mulk Native Preview</h4><div style=\"font-size:12px;color:var(--muted);margin-bottom:12px;\">{words} words · {blocks} code blocks</div>{toc}</aside>\
<main>{body}</main>\
<script>function copyCode(btn){{const code=btn.parentElement.nextElementSibling.innerText;navigator.clipboard&&navigator.clipboard.writeText(code);btn.innerText='Copied';setTimeout(()=>btn.innerText='Copy',1200);}}{live_script}</script>\
</body></html>\n",
        title = html_escape(title),
        words = analysis.words,
        blocks = analysis.code_blocks.len(),
        toc = toc,
        body = body,
        live_script = live_script
    )
}

fn cmd_md_render(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut fragment = false;
    let mut json_mode = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: `-o` requires output path");
                    return ExitCode::FAILURE;
                }
                out_path = Some(args[i + 1].clone());
                i += 1;
            }
            "--fragment" => fragment = true,
            "--json" | "--diag=json" => json_mode = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk md render`", flag);
                return ExitCode::FAILURE;
            }
            p => file = Some(p.to_string()),
        }
        i += 1;
    }
    let Some(path) = file else {
        eprintln!("error: missing `<file.md>` argument for `mulk md render`");
        return ExitCode::FAILURE;
    };
    let Ok(src) = fs::read_to_string(&path) else {
        eprintln!("error: failed to read `{}`", path);
        return ExitCode::FAILURE;
    };
    let analysis = analyze_markdown(&src, Path::new(&path).parent());
    if json_mode {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"md.render\",\"file\":\"{}\",\"headings\":{},\"code_blocks\":{},\"words\":{}}}",
            crate::json_escape_str(&path),
            analysis.headings.len(),
            analysis.code_blocks.len(),
            analysis.words
        );
        return ExitCode::SUCCESS;
    }
    let title = Path::new(&path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Mulk Markdown Preview");
    let rendered = if fragment {
        render_markdown_fragment(&src)
    } else {
        render_markdown_document(title, &src, false)
    };
    if let Some(op) = out_path {
        if let Err(e) = fs::write(&op, &rendered) {
            eprintln!("error: failed to write `{}`: {}", op, e);
            return ExitCode::FAILURE;
        }
        println!("rendered `{}` -> `{}` ({} bytes)", path, op, rendered.len());
    } else {
        print!("{}", rendered);
    }
    ExitCode::SUCCESS
}

fn cmd_md_check(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut verify_snippets = false;
    let mut diag_json = false;
    for a in args {
        match a.as_str() {
            "--verify-snippets" => verify_snippets = true,
            "--diag=json" | "--json" => diag_json = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk md check`", flag);
                return ExitCode::FAILURE;
            }
            p => file = Some(p.to_string()),
        }
    }
    let Some(path) = file else {
        eprintln!("error: missing `<file.md>` argument for `mulk md check`");
        return ExitCode::FAILURE;
    };
    let Ok(src) = fs::read_to_string(&path) else {
        eprintln!("error: failed to read `{}`", path);
        return ExitCode::FAILURE;
    };
    let base_dir = Path::new(&path).parent();
    let analysis = analyze_markdown(&src, base_dir);
    let mut errors = Vec::new();
    if let Some(line) = analysis.unclosed_fence_line {
        errors.push(format!("{}:{}: unclosed Markdown code fence", path, line));
    }
    for (ln, target) in &analysis.broken_links {
        errors.push(format!("{}:{}: broken relative link `{}`", path, ln, target));
    }
    let mut checked_snippets = 0usize;
    if verify_snippets {
        let tmp_dir = std::env::temp_dir().join(format!("mulk_md_chk_{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp_dir);
        for blk in &analysis.code_blocks {
            let lg = blk.lang.to_ascii_lowercase();
            if (lg == "mulk" || lg == "mlk")
                && (blk.code.contains("task ")
                    || blk.code.contains("func ")
                    || blk.code.contains("test "))
            {
                checked_snippets += 1;
                let snip_path = tmp_dir.join(format!("snip_{}.mlk", checked_snippets));
                let _ = fs::write(&snip_path, &blk.code);
                match crate::check_pipeline(&snip_path.to_string_lossy()) {
                    Ok((_, _, diags)) => {
                        for d in diags.iter().filter(|d| d.severity == mulk_ast::Severity::Error) {
                            errors.push(format!(
                                "{}:{}: snippet [{}] {}",
                                path, blk.line, d.code, d.message
                            ));
                        }
                    }
                    Err(_) => errors.push(format!("{}:{}: failed parsing Mulk snippet", path, blk.line)),
                }
            }
        }
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"md.check\",\"ok\":{},\"file\":\"{}\",\"headings\":{},\"code_blocks\":{},\"checked_snippets\":{},\"errors\":{}}}",
            errors.is_empty(),
            crate::json_escape_str(&path),
            analysis.headings.len(),
            analysis.code_blocks.len(),
            checked_snippets,
            errors.len()
        );
    } else if errors.is_empty() {
        println!(
            "mulk md check: ok `{}` ({} headings, {} code blocks, {} verified snippets)",
            path,
            analysis.headings.len(),
            analysis.code_blocks.len(),
            checked_snippets
        );
    } else {
        for e in &errors {
            eprintln!("error: {}", e);
        }
    }
    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub fn serve_markdown_preview_loop(
    title: &str,
    source_path: Option<&Path>,
    static_md: Option<&str>,
    port: u16,
    open_browser: bool,
    once: bool,
    diag_json: bool,
) -> ExitCode {
    let bind_addr = format!("127.0.0.1:{}", port);
    let listener = match TcpListener::bind(&bind_addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: failed to bind Markdown preview server on `{}`: {}", bind_addr, e);
            return ExitCode::FAILURE;
        }
    };
    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    let url = format!("http://127.0.0.1:{}/", actual_port);
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"md.preview\",\"ok\":true,\"url\":\"{}\",\"port\":{},\"live_reload\":true}}",
            url, actual_port
        );
    } else {
        println!("Mulk Native Markdown Preview running at {} (Ctrl+C to stop)", url);
    }
    let _ = std::io::stdout().flush();

    if open_browser {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd").args(["/C", "start", &url]).spawn();
    }

    if once {
        let md_text = source_path
            .and_then(|p| fs::read_to_string(p).ok())
            .or_else(|| static_md.map(str::to_string))
            .unwrap_or_default();
        let html = render_markdown_document(title, &md_text, true);
        let _ = listener.set_nonblocking(true);
        let deadline = std::time::Instant::now() + Duration::from_millis(250);
        while std::time::Instant::now() < deadline {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = String::new();
                let mut reader = BufReader::new(&stream);
                let _ = reader.read_line(&mut req_buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        return ExitCode::SUCCESS;
    }

    for stream in listener.incoming().flatten() {
        let mut reader = BufReader::new(&stream);
        let mut req_line = String::new();
        if reader.read_line(&mut req_line).is_err() {
            continue;
        }
        let path_part = req_line.split_whitespace().nth(1).unwrap_or("/");
        if path_part == "/events" {
            let mut st = stream;
            let _ = st.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n: connected\n\n",
            );
            let _ = st.flush();
            let mut last_mtime: Option<SystemTime> = source_path
                .and_then(|p| fs::metadata(p).ok())
                .and_then(|m| m.modified().ok());
            loop {
                std::thread::sleep(Duration::from_millis(400));
                let cur_mtime = source_path
                    .and_then(|p| fs::metadata(p).ok())
                    .and_then(|m| m.modified().ok());
                if cur_mtime != last_mtime {
                    last_mtime = cur_mtime;
                    if st.write_all(b"data: reload\n\n").is_err() || st.flush().is_err() {
                        break;
                    }
                } else if st.write_all(b": keepalive\n\n").is_err() || st.flush().is_err() {
                    break;
                }
            }
        } else if path_part == "/raw" {
            let md_text = source_path
                .and_then(|p| fs::read_to_string(p).ok())
                .or_else(|| static_md.map(str::to_string))
                .unwrap_or_default();
            let mut st = stream;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/markdown; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                md_text.len(),
                md_text
            );
            let _ = st.write_all(resp.as_bytes());
        } else {
            let md_text = source_path
                .and_then(|p| fs::read_to_string(p).ok())
                .or_else(|| static_md.map(str::to_string))
                .unwrap_or_default();
            let html = render_markdown_document(title, &md_text, true);
            let mut st = stream;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = st.write_all(resp.as_bytes());
        }
    }
    ExitCode::SUCCESS
}

fn cmd_md_preview(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut port: u16 = 4321;
    let mut open_browser = false;
    let mut once = false;
    let mut diag_json = false;
    for a in args {
        if let Some(p) = a.strip_prefix("--port=") {
            port = p.parse::<u16>().unwrap_or(4321);
        } else if a == "--open" {
            open_browser = true;
        } else if a == "--once" {
            once = true;
        } else if a == "--diag=json" || a == "--json" {
            diag_json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown flag `{}` for `mulk md preview`", a);
            return ExitCode::FAILURE;
        } else {
            file = Some(a.clone());
        }
    }
    let Some(path) = file else {
        eprintln!("error: missing `<file.md>` argument for `mulk preview`");
        return ExitCode::FAILURE;
    };
    if !Path::new(&path).is_file() {
        eprintln!("error: Markdown file `{}` not found", path);
        return ExitCode::FAILURE;
    }
    let title = Path::new(&path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Mulk Markdown Preview");
    serve_markdown_preview_loop(
        title,
        Some(Path::new(&path)),
        None,
        port,
        open_browser,
        once,
        diag_json,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md_renders_safe_html_highlights_mulk_and_checks_links() {
        let md = "\
# Nexus Architecture
- [x] Zero-heap parser
- [Bad XSS](javascript:alert(1))
- [Safe Guide](README.md)

| Metric | Value |
| --- | --- |
| Throughput | 1M frames / 53ms |

```mulk
@tenantScoped(\"orgId\")
func check() -> bool allow: [db] {
    return true
}
```
";
        let html = render_markdown_document("Nexus", md, true);
        assert!(html.contains("<h1 id=\"nexus-architecture\">Nexus Architecture</h1>"));
        assert!(html.contains("checked disabled"));
        assert!(!html.contains("javascript:alert"));
        assert!(html.contains("<span class=\"mk-kw\">func</span>"));
        assert!(html.contains("<span class=\"mk-attr\">@tenantScoped</span>"));
        assert!(html.contains("EventSource('/events')"));
        assert!(html.contains("<th>Throughput</th>") || html.contains("<td>Throughput</td>"));

        let dir = std::env::temp_dir().join(format!("mulk_md_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let md_path = dir.join("doc.md");
        fs::write(&md_path, md).unwrap();
        let analysis = analyze_markdown(md, Some(&dir));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(analysis.headings.len(), 1);
        assert_eq!(analysis.code_blocks.len(), 1);
        assert_eq!(analysis.broken_links.len(), 1);
        assert_eq!(analysis.broken_links[0].1, "README.md");
    }
}
