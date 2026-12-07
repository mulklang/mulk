use std::collections::HashSet;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;

use mulk_ast::{Item, SourceFile, Stmt};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;

#[derive(Debug, Clone)]
struct DebugVar {
    name: String,
    is_secret: bool,
}

#[derive(Debug, Clone)]
struct DebugFrame {
    name: String,
    line: usize,
    stmt_lines: Vec<usize>,
    vars: Vec<DebugVar>,
}

fn stmt_line(st: &Stmt) -> usize {
    match st {
        Stmt::Let { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Send { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::For { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::If { span, .. }
        | Stmt::IfLet { span, .. }
        | Stmt::Structured { span, .. }
        | Stmt::Expr { span, .. } => span.line,
        Stmt::Block(b) => b.span.line,
    }
}

fn collect_stmt_lines(stmts: &[Stmt], out: &mut Vec<usize>) {
    for st in stmts {
        out.push(stmt_line(st));
        match st {
            Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                collect_stmt_lines(&then_block.stmts, out);
                if let Some(eb) = else_block {
                    collect_stmt_lines(&eb.stmts, out);
                }
            }
            Stmt::For { body, .. } | Stmt::While { body, .. } | Stmt::Structured { body, .. } | Stmt::Block(body) => {
                collect_stmt_lines(&body.stmts, out);
            }
            _ => {}
        }
    }
}

fn inspect_program_frames(file_path: &str) -> Result<(usize, Vec<DebugFrame>), String> {
    let src_text = fs::read_to_string(file_path)
        .map_err(|e| format!("failed to read `{}`: {}", file_path, e))?;
    let sf = SourceFile::new(0, file_path, &src_text);
    let lex = tokenize(&sf);
    let parsed = parse_tokens(&lex.tokens);
    let (sema, _wcet, _tname, _imp, imp_diags) =
        crate::analyze_module_with_context(file_path, &parsed.module, None);
    let err_count = lex.diagnostics.len() + parsed.diagnostics.len() + imp_diags.len() + sema.diagnostics.len();

    let mut frames = Vec::new();
    for item in &parsed.module.items {
        match item {
            Item::Task(t) => {
                let mut vars = Vec::new();
                collect_vars(&t.body.stmts, &mut vars);
                let mut stmt_lines = vec![t.span.line];
                collect_stmt_lines(&t.body.stmts, &mut stmt_lines);
                frames.push(DebugFrame {
                    name: format!("task::{}", t.name),
                    line: stmt_lines.first().copied().unwrap_or(t.span.line),
                    stmt_lines,
                    vars,
                });
            }
            Item::Func(f) => {
                let mut vars = Vec::new();
                for p in &f.params {
                    vars.push(DebugVar {
                        name: p.name.clone(),
                        is_secret: p.is_secret,
                    });
                }
                collect_vars(&f.body.stmts, &mut vars);
                let mut stmt_lines = vec![f.span.line];
                collect_stmt_lines(&f.body.stmts, &mut stmt_lines);
                frames.push(DebugFrame {
                    name: format!("func::{}", f.name),
                    line: stmt_lines.first().copied().unwrap_or(f.span.line),
                    stmt_lines,
                    vars,
                });
            }
            Item::Route(rt) => {
                let mut vars = Vec::new();
                collect_vars(&rt.body.stmts, &mut vars);
                let mut stmt_lines = vec![rt.span.line];
                collect_stmt_lines(&rt.body.stmts, &mut stmt_lines);
                frames.push(DebugFrame {
                    name: format!("route::{} {}", rt.method, rt.path),
                    line: stmt_lines.first().copied().unwrap_or(rt.span.line),
                    stmt_lines,
                    vars,
                });
            }
            _ => {}
        }
    }
    frames.sort_by_key(|f| if f.name.starts_with("task::") { 0 } else { 1 });
    Ok((err_count, frames))
}

fn collect_vars(stmts: &[Stmt], out: &mut Vec<DebugVar>) {
    for st in stmts {
        match st {
            Stmt::Let {
                name,
                is_secret,
                ..
            } => out.push(DebugVar {
                name: name.clone(),
                is_secret: *is_secret,
            }),
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                collect_vars(&then_block.stmts, out);
                if let Some(eb) = else_block {
                    collect_vars(&eb.stmts, out);
                }
            }
            Stmt::IfLet {
                then_block,
                else_block,
                ..
            } => {
                collect_vars(&then_block.stmts, out);
                if let Some(eb) = else_block {
                    collect_vars(&eb.stmts, out);
                }
            }
            Stmt::For { body, .. } | Stmt::While { body, .. } | Stmt::Structured { body, .. } | Stmt::Block(body) => {
                collect_vars(&body.stmts, out);
            }
            _ => {}
        }
    }
}

pub fn cmd_debug(args: &[String]) -> ExitCode {
    let mut diag_json = false;
    let mut check_only = false;
    let mut allow_secrets = false;
    let mut file: Option<String> = None;

    for a in args {
        match a.as_str() {
            "--diag=json" => diag_json = true,
            "--check" => check_only = true,
            "--allow-secrets" => allow_secrets = true,
            flag if flag.starts_with('-') => {
                eprintln!("error: unknown flag `{}` for `mulk debug`", flag);
                return ExitCode::FAILURE;
            }
            p => file = Some(p.to_string()),
        }
    }

    if check_only {
        let Some(path) = file else {
            eprintln!("usage: mulk debug --check <file.mlk> [--diag=json]");
            return ExitCode::FAILURE;
        };
        let Ok((errs, frames)) = inspect_program_frames(&path) else {
            return ExitCode::FAILURE;
        };
        let masked_secrets: usize = frames
            .iter()
            .flat_map(|f| &f.vars)
            .filter(|v| v.is_secret && !allow_secrets)
            .count();
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"debug\",\"adapter\":\"MulkDbg\",\"ok\":{},\"file\":{},\"frames\":{},\"masked_secrets\":{}}}",
                errs == 0,
                serde_quote(&path),
                frames.len(),
                masked_secrets
            );
        } else {
            println!(
                "MulkDbg ready for `{}`: {} frame(s), {} secret variable(s) auto-masked",
                path,
                frames.len(),
                masked_secrets
            );
        }
        return if errs == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    match run_dap_server(&mut reader, &mut writer, file.as_deref(), allow_secrets) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: MulkDbg DAP error: {}", e);
            ExitCode::FAILURE
        }
    }
}

pub fn run_dap_server<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    default_program: Option<&str>,
    default_allow_secrets: bool,
) -> io::Result<()> {
    let mut seq: u64 = 1;
    let mut program_path = default_program.map(|s| s.to_string());
    let mut allow_secrets = default_allow_secrets;
    let mut breakpoints: HashSet<usize> = HashSet::new();
    let mut frames: Vec<DebugFrame> = Vec::new();
    if let Some(p) = &program_path {
        if let Ok((_, fs_list)) = inspect_program_frames(p) {
            frames = fs_list;
        }
    }

    while let Some(msg) = read_dap_frame(reader)? {
        let cmd = extract_json_str(&msg, "command").unwrap_or_default();
        let req_seq = extract_json_num(&msg, "seq").unwrap_or(0);

        match cmd.as_str() {
            "initialize" => {
                send_dap_resp(
                    writer,
                    &mut seq,
                    req_seq,
                    "initialize",
                    true,
                    r#"{"supportsConfigurationDoneRequest":true,"supportsFunctionBreakpoints":true,"supportsStepBack":false,"supportsTerminateRequest":true}"#,
                )?;
                send_dap_event(writer, &mut seq, "initialized", "{}")?;
            }
            "launch" => {
                if let Some(p) = extract_json_str(&msg, "program") {
                    program_path = Some(p);
                }
                if msg.contains("\"allowSecrets\":true") {
                    allow_secrets = true;
                }
                if let Some(p) = &program_path {
                    if let Ok((_, loaded)) = inspect_program_frames(p) {
                        frames = loaded;
                    }
                }
                send_dap_resp(writer, &mut seq, req_seq, "launch", true, "{}")?;
            }
            "setBreakpoints" => {
                breakpoints.clear();
                let mut verified_bps = Vec::new();
                for part in msg.split("\"line\"") {
                    if let Some(after) = part.strip_prefix(':') {
                        let digits: String = after
                            .trim_start()
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        if let Ok(ln) = digits.parse::<usize>() {
                            breakpoints.insert(ln);
                            verified_bps.push(format!("{{\"verified\":true,\"line\":{}}}", ln));
                        }
                    }
                }
                let body = format!("{{\"breakpoints\":[{}]}}", verified_bps.join(","));
                send_dap_resp(writer, &mut seq, req_seq, "setBreakpoints", true, &body)?;
            }
            "configurationDone" => {
                send_dap_resp(writer, &mut seq, req_seq, "configurationDone", true, "{}")?;
                send_dap_event(
                    writer,
                    &mut seq,
                    "stopped",
                    r#"{"reason":"entry","threadId":1,"allThreadsStopped":true}"#,
                )?;
            }
            "threads" => {
                send_dap_resp(
                    writer,
                    &mut seq,
                    req_seq,
                    "threads",
                    true,
                    r#"{"threads":[{"id":1,"name":"mulk-rt-main"}]}"#,
                )?;
            }
            "stackTrace" => {
                let src_path = program_path.as_deref().unwrap_or("main.mlk");
                let mut sf_json = Vec::new();
                for (i, fr) in frames.iter().enumerate() {
                    sf_json.push(format!(
                        "{{\"id\":{},\"name\":{},\"source\":{{\"path\":{}}},\"line\":{},\"column\":1}}",
                        i + 1,
                        serde_quote(&fr.name),
                        serde_quote(src_path),
                        fr.line
                    ));
                }
                if sf_json.is_empty() {
                    sf_json.push(format!(
                        "{{\"id\":1,\"name\":\"task::main\",\"source\":{{\"path\":{}}},\"line\":1,\"column\":1}}",
                        serde_quote(src_path)
                    ));
                }
                let body = format!(
                    "{{\"stackFrames\":[{}],\"totalFrames\":{}}}",
                    sf_json.join(","),
                    sf_json.len()
                );
                send_dap_resp(writer, &mut seq, req_seq, "stackTrace", true, &body)?;
            }
            "scopes" => {
                send_dap_resp(
                    writer,
                    &mut seq,
                    req_seq,
                    "scopes",
                    true,
                    r#"{"scopes":[{"name":"Locals","variablesReference":1,"expensive":false}]}"#,
                )?;
            }
            "variables" => {
                let mut vars_json = Vec::new();
                for fr in &frames {
                    for v in &fr.vars {
                        let val_str = if v.is_secret && !allow_secrets {
                            "<REDACTED: secret>"
                        } else {
                            "<bound stack value>"
                        };
                        vars_json.push(format!(
                            "{{\"name\":{},\"value\":{},\"type\":{},\"variablesReference\":0}}",
                            serde_quote(&v.name),
                            serde_quote(val_str),
                            serde_quote(if v.is_secret { "secret" } else { "stack" })
                        ));
                    }
                }
                let body = format!("{{\"variables\":[{}]}}", vars_json.join(","));
                send_dap_resp(writer, &mut seq, req_seq, "variables", true, &body)?;
            }
            "evaluate" => {
                let expr_name = extract_json_str(&msg, "expression").unwrap_or_default();
                let mut val = format!("<unresolved `{}`>", expr_name);
                for fr in &frames {
                    if let Some(v) = fr.vars.iter().find(|v| v.name == expr_name) {
                        val = if v.is_secret && !allow_secrets {
                            "<REDACTED: secret>".to_string()
                        } else {
                            "<bound stack value>".to_string()
                        };
                        break;
                    }
                }
                let body = format!("{{\"result\":{},\"variablesReference\":0}}", serde_quote(&val));
                send_dap_resp(writer, &mut seq, req_seq, "evaluate", true, &body)?;
            }
            "continue" | "next" | "stepIn" | "stepOut" => {
                send_dap_resp(writer, &mut seq, req_seq, &cmd, true, "{}")?;
                if cmd == "continue" {
                    let mut next_bp: Option<(usize, usize)> = None;
                    for (fi, f) in frames.iter().enumerate() {
                        for &sl in &f.stmt_lines {
                            if sl > f.line && breakpoints.contains(&sl) {
                                next_bp = Some((fi, sl));
                                break;
                            }
                        }
                        if next_bp.is_some() {
                            break;
                        }
                    }
                    if let Some((fi, bp_line)) = next_bp {
                        frames[fi].line = bp_line;
                        send_dap_event(
                            writer,
                            &mut seq,
                            "stopped",
                            r#"{"reason":"breakpoint","threadId":1,"allThreadsStopped":true}"#,
                        )?;
                        continue;
                    }
                    if let Some(p) = &program_path {
                        if let Ok(bin) = crate::build_native(
                            p,
                            Some(".mulk-cache/mulk_dbg_target"),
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
                            if let Ok(out) = std::process::Command::new(&bin).output() {
                                let stdout_s = String::from_utf8_lossy(&out.stdout);
                                let mut secret_names: Vec<&str> = Vec::new();
                                for fr in &frames {
                                    for v in &fr.vars {
                                        if v.is_secret {
                                            secret_names.push(v.name.as_str());
                                        }
                                    }
                                }
                                let redacted_out = if !allow_secrets && !secret_names.is_empty() && stdout_s.lines().any(|l| secret_names.iter().any(|s| l.contains(s))) {
                                    "<REDACTED: secret output>\n".to_string()
                                } else {
                                    stdout_s.into_owned()
                                };
                                let ev_body = format!("{{\"category\":\"stdout\",\"output\":{}}}", serde_quote(&redacted_out));
                                send_dap_event(writer, &mut seq, "output", &ev_body)?;
                            }
                        }
                    }
                    send_dap_event(writer, &mut seq, "terminated", "{}")?;
                } else {
                    if let Some(f) = frames.first_mut() {
                        if let Some(&next_line) = f.stmt_lines.iter().find(|&&sl| sl > f.line) {
                            f.line = next_line;
                        }
                    }
                    send_dap_event(
                        writer,
                        &mut seq,
                        "stopped",
                        r#"{"reason":"step","threadId":1,"allThreadsStopped":true}"#,
                    )?;
                }
            }
            "disconnect" | "terminate" => {
                send_dap_resp(writer, &mut seq, req_seq, &cmd, true, "{}")?;
                break;
            }
            _ => {
                send_dap_resp(writer, &mut seq, req_seq, &cmd, true, "{}")?;
            }
        }
    }
    Ok(())
}

fn read_dap_frame<R: BufRead>(reader: &mut R) -> io::Result<Option<String>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None);
        }
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some(rest) = t.strip_prefix("Content-Length:") {
            len = rest.trim().parse::<usize>().ok();
        }
    }
    let Some(sz) = len else {
        return Ok(None);
    };
    let mut buf = vec![0u8; sz];
    reader.read_exact(&mut buf)?;
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn send_dap_resp<W: Write>(
    writer: &mut W,
    seq: &mut u64,
    req_seq: u64,
    command: &str,
    success: bool,
    body_json: &str,
) -> io::Result<()> {
    let cur = *seq;
    *seq += 1;
    let payload = format!(
        "{{\"seq\":{},\"type\":\"response\",\"request_seq\":{},\"success\":{},\"command\":{},\"body\":{}}}",
        cur,
        req_seq,
        success,
        serde_quote(command),
        body_json
    );
    write!(writer, "Content-Length: {}\r\n\r\n{}", payload.len(), payload)?;
    writer.flush()
}

fn send_dap_event<W: Write>(
    writer: &mut W,
    seq: &mut u64,
    event: &str,
    body_json: &str,
) -> io::Result<()> {
    let cur = *seq;
    *seq += 1;
    let payload = format!(
        "{{\"seq\":{},\"type\":\"event\",\"event\":{},\"body\":{}}}",
        cur,
        serde_quote(event),
        body_json
    );
    write!(writer, "Content-Length: {}\r\n\r\n{}", payload.len(), payload)?;
    writer.flush()
}

fn extract_json_str(src: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let pos = src.find(&pat)?;
    let rest = src[pos + pat.len()..].trim_start().strip_prefix(':')?.trim_start();
    let after_q = rest.strip_prefix('"')?;
    let end = after_q.find('"')?;
    Some(after_q[..end].to_string())
}

fn extract_json_num(src: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\"", key);
    let pos = src.find(&pat)?;
    let rest = src[pos + pat.len()..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn serde_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}
