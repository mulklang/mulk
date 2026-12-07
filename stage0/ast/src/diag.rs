use crate::span::{SourceFile, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub hint: Option<String>,
}

impl Diagnostic {
    pub fn error(code: impl Into<String>, message: impl Into<String>, span: Span) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
            span,
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

pub fn format_diagnostics_human(diags: &[Diagnostic], source: &SourceFile) -> String {
    let mut out = String::new();
    for d in diags {
        out.push_str(&format!(
            "{}[{}]: {}\n",
            d.severity.as_str(),
            d.code,
            d.message
        ));
        out.push_str(&format!(
            "  --> {}:{}:{}\n",
            source.path, d.span.line, d.span.col
        ));
        if let Some(line_txt) = source.line_text(d.span.line) {
            let line_label = d.span.line.to_string();
            let pad = " ".repeat(line_label.len());
            out.push_str(&format!("   {} |\n", pad));
            out.push_str(&format!("   {} | {}\n", line_label, line_txt));
            let caret_pad = " ".repeat(d.span.col.saturating_sub(1));
            let carets = "^".repeat(d.span.len.max(1));
            out.push_str(&format!("   {} | {}{}\n", pad, caret_pad, carets));
        }
        if let Some(hint) = &d.hint {
            out.push_str(&format!("   = help: {}\n", hint));
        }
        out.push('\n');
    }
    out
}

pub fn format_diagnostics_json(diags: &[Diagnostic], source: &SourceFile) -> String {
    let ok = !diags.iter().any(|d| d.severity == Severity::Error);
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"tool\": \"mulk\",\n");
    out.push_str("  \"version\": \"0.1.0-stage0\",\n");
    out.push_str(&format!("  \"ok\": {},\n", ok));
    out.push_str(&format!("  \"file\": \"{}\",\n", json_escape(&source.path)));
    out.push_str("  \"diagnostics\": [");
    if diags.is_empty() {
        out.push_str("]\n");
    } else {
        out.push('\n');
        for (idx, d) in diags.iter().enumerate() {
            out.push_str("    {\n");
            out.push_str(&format!("      \"code\": \"{}\",\n", json_escape(&d.code)));
            out.push_str(&format!(
                "      \"severity\": \"{}\",\n",
                d.severity.as_str()
            ));
            out.push_str(&format!(
                "      \"message\": \"{}\",\n",
                json_escape(&d.message)
            ));
            out.push_str(&format!(
                "      \"file\": \"{}\",\n",
                json_escape(&source.path)
            ));
            out.push_str(&format!("      \"line\": {},\n", d.span.line));
            out.push_str(&format!("      \"col\": {},\n", d.span.col));
            out.push_str(&format!("      \"offset\": {},\n", d.span.offset));
            out.push_str(&format!("      \"len\": {},\n", d.span.len));
            match &d.hint {
                Some(h) => out.push_str(&format!("      \"hint\": \"{}\"\n", json_escape(h))),
                None => out.push_str("      \"hint\": null\n"),
            }
            if idx + 1 < diags.len() {
                out.push_str("    },\n");
            } else {
                out.push_str("    }\n");
            }
        }
        out.push_str("  ]\n");
    }
    out.push_str("}\n");
    out
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}
