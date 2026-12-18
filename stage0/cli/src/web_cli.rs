use std::fs;
use std::process::ExitCode;

use mulk_ast::{Item, Severity, SourceFile};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;

pub fn cmd_web(args: &[String]) -> ExitCode {
    if args.is_empty() {
        print_web_help();
        return ExitCode::FAILURE;
    }
    match args[0].as_str() {
        "openapi" => cmd_web_project(&args[1..], "openapi"),
        "mcp" => cmd_web_project(&args[1..], "mcp"),
        "a2a" => cmd_web_project(&args[1..], "a2a"),
        "help" | "--help" | "-h" => {
            print_web_help();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown `mulk web` subcommand `{}`", other);
            print_web_help();
            ExitCode::FAILURE
        }
    }
}

fn print_web_help() {
    println!(
        "\
Mulk Web Projections CLI (`mulk web`)

USAGE:
    mulk web <openapi|mcp|a2a> <file.mlk> [-o out.json]"
    );
}

fn cmd_web_project(args: &[String], mode: &str) -> ExitCode {
    let mut file: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            out_path = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if !args[i].starts_with('-') {
            file = Some(args[i].clone());
        }
        i += 1;
    }
    let Some(path) = file else {
        eprintln!("usage: mulk web {} <file.mlk> [-o out.json]", mode);
        return ExitCode::FAILURE;
    };
    let Ok((_src, _mod_ast, diags)) = crate::check_pipeline(&path) else {
        return ExitCode::FAILURE;
    };
    if diags.iter().any(|d| d.severity == Severity::Error) {
        return ExitCode::FAILURE;
    }
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let sf = SourceFile::new(0, &path, raw);
    let lex = tokenize(&sf);
    let parsed = parse_tokens(&lex.tokens);

    let mut routes = Vec::new();
    for item in &parsed.module.items {
        if let Item::Route(rt) = item {
            routes.push(rt);
        }
    }

    let json = match mode {
        "openapi" => {
            let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
            for r in &routes {
                let op_json = format!(
                    "{:?}:{{\"{}\":{{\"summary\":\"Mulk {} route\",\"x-durable\":{},\"x-idempotent\":{},\"responses\":{{\"200\":{{\"description\":\"OK\"}}}}}}}}",
                    "", // unused
                    r.method.to_lowercase(),
                    r.method,
                    r.durable,
                    r.idempotent
                );
                let _ = op_json;
                let meth_entry = format!(
                    "{:?}:{{\"summary\":\"Mulk {} route\",\"x-durable\":{},\"x-idempotent\":{},\"responses\":{{\"200\":{{\"description\":\"OK\"}}}}}}",
                    r.method.to_lowercase(),
                    r.method,
                    r.durable,
                    r.idempotent
                );
                if let Some((_, ops)) = grouped.iter_mut().find(|(p, _)| p == &r.path) {
                    ops.push(meth_entry);
                } else {
                    grouped.push((r.path.clone(), vec![meth_entry]));
                }
            }
            let paths_json: Vec<String> = grouped
                .into_iter()
                .map(|(path_k, ops)| format!("{:?}:{{{}}}", path_k, ops.join(",")))
                .collect();
            format!(
                "{{\"openapi\":\"3.1.0\",\"info\":{{\"title\":\"{}\",\"version\":\"0.1.0\"}},\"paths\":{{{}}}}}",
                path,
                paths_json.join(",")
            )
        }
        "mcp" => {
            let tools_json: Vec<String> = routes
                .iter()
                .map(|r| {
                    let tname = format!(
                        "{}_{}",
                        r.method.to_lowercase(),
                        r.path.trim_matches('/').replace('/', "_")
                    );
                    format!(
                        "{{\"name\":{:?},\"description\":\"Mulk {} endpoint `{}`\",\"durable\":{},\"rateLimit\":{{\"requestsPerMinute\":120}},\"tokenBudget\":{{\"maxTokens\":100000}}}}",
                        tname, r.method, r.path, r.durable
                    )
                })
                .collect();
            format!(
                "{{\"transports\":[\"stdio\",\"http+sse\"],\"endpoints\":{{\"sse\":\"/sse\",\"messages\":\"/messages\"}},\"tools\":[{}]}}",
                tools_json.join(",")
            )
        }
        _ => {
            let skills_json: Vec<String> = routes
                .iter()
                .map(|r| {
                    format!(
                        "{{\"id\":{:?},\"method\":{:?},\"path\":{:?},\"receipt\":{:?}}}",
                        r.path,
                        r.method,
                        r.path,
                        r.receipt.as_deref().unwrap_or("none")
                    )
                })
                .collect();
            format!(
                "{{\"name\":\"mulk-agent\",\"version\":\"0.1.0\",\"protocol\":\"A2A/1.0\",\"transports\":[\"http+sse\"],\"capabilities\":{{\"scitt\":true,\"rfc9421\":true,\"streaming\":true,\"rateLimitPerMin\":120,\"tokenBudget\":100000}},\"skills\":[{}]}}",
                skills_json.join(",")
            )
        }
    };

    if let Some(op) = out_path {
        let _ = fs::write(&op, &json);
        println!("wrote {} -> {}", mode, op);
    } else {
        println!("{}", json);
    }
    ExitCode::SUCCESS
}
