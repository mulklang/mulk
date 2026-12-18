use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use mulk_ast::{Severity, SourceFile};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;
use mulk_sema::db::{DbTableMeta, collect_table_metadata};
use mulk_sema::manifest::sha256_hex;

pub fn cmd_db(args: &[String]) -> ExitCode {
    if args.is_empty() {
        print_db_help();
        return ExitCode::FAILURE;
    }
    match args[0].as_str() {
        "diff" => cmd_db_diff(&args[1..]),
        "migrate" => cmd_db_migrate(&args[1..]),
        "rollback" => cmd_db_rollback(&args[1..]),
        "verify" => cmd_db_verify(&args[1..]),
        "pull" => cmd_db_pull(&args[1..]),
        "seed" => cmd_db_seed(&args[1..]),
        "help" | "--help" | "-h" => {
            print_db_help();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown `mulk db` subcommand `{}`", other);
            print_db_help();
            ExitCode::FAILURE
        }
    }
}

fn print_db_help() {
    println!(
        "\
Mulk Relational Layer CLI (`mulk db`)

USAGE:
    mulk db <SUBCOMMAND> [OPTIONS]

SUBCOMMANDS:
    diff <schema.mlk...> [--name=init] [--dir=migrations] [--allow-destructive] [--diag=json]
    migrate [--dir=migrations] [--db=app.db] [--diag=json]
    rollback [--steps=1] [--dir=migrations] [--db=app.db] [--diag=json]
    verify <schema.mlk...> [--dir=migrations] [--allow-destructive] [--diag=json]
    pull [<ddl.sql>] [--db=app.db] [--out=schema.mlk] [--diag=json]
    seed <seed.mlk> [--diag=json]"
    );
}

fn parse_tables_from_files(files: &[String]) -> Result<Vec<DbTableMeta>, ExitCode> {
    let mut modules = Vec::new();
    for path in files {
        let Ok(src) = fs::read_to_string(path) else {
            eprintln!("error: cannot read schema file `{}`", path);
            return Err(ExitCode::FAILURE);
        };
        let sf = SourceFile::new(0, path, src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        if !lex.diagnostics.is_empty() || !parsed.diagnostics.is_empty() {
            return Err(ExitCode::FAILURE);
        }
        modules.push(parsed.module);
    }
    let map = collect_table_metadata(modules.iter());
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for meta in map.into_values() {
        if seen.insert(meta.sql_name.clone()) {
            out.push(meta);
        }
    }
    out.sort_by(|a, b| a.sql_name.cmp(&b.sql_name));
    Ok(out)
}

fn format_column_def(col: &mulk_sema::db::DbColumnMeta, skip_inline_pk: bool) -> String {
    let sql_ty = if col.sql_type == "VECTOR" {
        "TEXT"
    } else {
        col.sql_type
    };
    let mut line = format!("{} {}", col.sql_name, sql_ty);
    if col.is_key && !skip_inline_pk {
        line.push_str(" PRIMARY KEY");
    } else if !col.nullable {
        line.push_str(" NOT NULL");
    }
    if col.is_unique {
        line.push_str(" UNIQUE");
    }
    if let Some(def) = &col.default_sql {
        line.push_str(&format!(" DEFAULT {}", def));
    }
    if let Some(chk) = &col.check_sql {
        line.push_str(&format!(" {}", chk));
    }
    if let Some((ref_t, ref_c, on_del)) = &col.foreign_ref {
        line.push_str(&format!(" REFERENCES {}({})", ref_t, ref_c));
        if let Some(act) = on_del {
            let sql_act = match act.as_str() {
                "cascade" => "CASCADE",
                "setNull" => "SET NULL",
                _ => "RESTRICT",
            };
            line.push_str(&format!(" ON DELETE {}", sql_act));
        }
    }
    line
}

fn render_table_indexes(t: &DbTableMeta) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for col in &t.columns {
        if col.is_index && !t.indexes.iter().any(|ix| ix.columns == vec![col.sql_name.clone()]) {
            let name = format!("idx_{}_{}", t.sql_name, col.sql_name);
            let sql = format!(
                "CREATE INDEX CONCURRENTLY IF NOT EXISTS {} ON {} ({});",
                name, t.sql_name, col.sql_name
            );
            out.push((name, sql));
        }
    }
    for ix in &t.indexes {
        let mut s = String::new();
        if let Some(using_k) = &ix.using_kind {
            s.push_str(&format!("-- pg: USING {} ", using_k));
            if let Some(w) = &ix.where_clause {
                s.push_str(&format!("WHERE {} ", w));
            }
            s.push('\n');
        }
        let where_sql = ix
            .where_clause
            .as_ref()
            .map(|w| format!(" WHERE {}", w))
            .unwrap_or_default();
        s.push_str(&format!(
            "CREATE INDEX CONCURRENTLY IF NOT EXISTS {} ON {} ({}){};",
            ix.name,
            t.sql_name,
            ix.columns.join(", "),
            where_sql
        ));
        out.push((ix.name.clone(), s));
    }
    out
}

fn render_create_table_sql(t: &DbTableMeta) -> (String, String) {
    let skip_inline_pk = !t.composite_pk.is_empty();
    let mut col_lines: Vec<String> = t
        .columns
        .iter()
        .map(|col| format!("    {}", format_column_def(col, skip_inline_pk)))
        .collect();
    if !t.composite_pk.is_empty() {
        col_lines.push(format!("    PRIMARY KEY ({})", t.composite_pk.join(", ")));
    }
    let mut up = format!(
        "CREATE TABLE IF NOT EXISTS {} (\n{}\n);",
        t.sql_name,
        col_lines.join(",\n")
    );
    for (_, idx_sql) in render_table_indexes(t) {
        up.push('\n');
        up.push_str(&idx_sql);
    }
    if t.has_outbox {
        up.push_str(
            "\nCREATE TABLE IF NOT EXISTS _mulk_outbox (key TEXT, value TEXT, amount INT);",
        );
    }
    let down = format!("DROP TABLE IF EXISTS {};", t.sql_name);
    (up, down)
}

#[derive(Debug, Clone)]
struct SnapCol {
    sql_type: String,
    nullable: bool,
    default_sql: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct SnapTable {
    cols: BTreeMap<String, SnapCol>,
    indexes: HashSet<String>,
}

#[derive(Debug, Clone, Default)]
struct SchemaSnapshot {
    tables: BTreeMap<String, SnapTable>,
}

fn snapshot_path(dir: &Path) -> PathBuf {
    dir.join(".mulk_schema_snapshot.json")
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn serialize_snapshot(tables: &[DbTableMeta]) -> String {
    let mut out = String::from("{\n  \"schema_version\": 1,\n  \"tables\": {\n");
    for (ti, t) in tables.iter().enumerate() {
        out.push_str(&format!("    \"{}\": {{\n      \"columns\": {{\n", json_escape(&t.sql_name)));
        for (ci, c) in t.columns.iter().enumerate() {
            let def_json = match &c.default_sql {
                Some(d) => format!("\"{}\"", json_escape(d)),
                None => "null".to_string(),
            };
            let comma = if ci + 1 < t.columns.len() { "," } else { "" };
            out.push_str(&format!(
                "        \"{}\": {{ \"type\": \"{}\", \"nullable\": {}, \"default\": {} }}{}\n",
                json_escape(&c.sql_name),
                json_escape(c.sql_type),
                c.nullable,
                def_json,
                comma
            ));
        }
        let idxs: Vec<String> = render_table_indexes(t)
            .into_iter()
            .map(|(n, _)| format!("\"{}\"", json_escape(&n)))
            .collect();
        let tcomma = if ti + 1 < tables.len() { "," } else { "" };
        out.push_str(&format!(
            "      }},\n      \"indexes\": [{}]\n    }}{}\n",
            idxs.join(", "),
            tcomma
        ));
    }
    out.push_str("  }\n}\n");
    out
}

fn load_snapshot(dir: &Path) -> Option<SchemaSnapshot> {
    let raw = fs::read_to_string(snapshot_path(dir)).ok()?;
    let mut snap = SchemaSnapshot::default();
    let mut cur_table: Option<String> = None;
    let mut in_cols = false;
    for line in raw.lines() {
        let tr = line.trim();
        if tr.ends_with(": {") && !tr.starts_with("\"tables\"") && !tr.starts_with("\"columns\"") && !in_cols {
            let name = tr.trim_end_matches(": {").trim().trim_matches('"').to_string();
            cur_table = Some(name.clone());
            snap.tables.entry(name).or_default();
        } else if tr == "\"columns\": {" {
            in_cols = true;
        } else if in_cols && (tr == "}," || tr == "}") {
            in_cols = false;
        } else if in_cols {
            if let Some(tbl) = &cur_table {
                if let Some((k_part, v_part)) = tr.split_once(": {") {
                    let cname = k_part.trim().trim_matches('"').to_string();
                    let nullable = v_part.contains("\"nullable\": true");
                    let sql_type = extract_json_str(v_part, "type").unwrap_or_else(|| "TEXT".to_string());
                    let default_sql = extract_json_str(v_part, "default");
                    snap.tables.entry(tbl.clone()).or_default().cols.insert(
                        cname,
                        SnapCol {
                            sql_type,
                            nullable,
                            default_sql,
                        },
                    );
                }
            }
        } else if tr.starts_with("\"indexes\":") {
            if let Some(tbl) = &cur_table {
                let inner = tr.split('[').nth(1).unwrap_or("").split(']').next().unwrap_or("");
                for part in inner.split(',') {
                    let ix = part.trim().trim_matches('"').trim();
                    if !ix.is_empty() {
                        snap.tables.entry(tbl.clone()).or_default().indexes.insert(ix.to_string());
                    }
                }
            }
        }
    }
    Some(snap)
}

fn extract_json_str(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\": \"", key);
    let pos = line.find(&needle)?;
    let rest = &line[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn collect_migration_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("sql") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn cmd_db_diff(args: &[String]) -> ExitCode {
    let mut files = Vec::new();
    let mut name = "init".to_string();
    let mut dir = PathBuf::from("migrations");
    let mut allow_destructive = false;
    let mut diag_json = false;
    for a in args {
        if let Some(n) = a.strip_prefix("--name=") {
            name = n.to_string();
        } else if let Some(d) = a.strip_prefix("--dir=") {
            dir = PathBuf::from(d);
        } else if a == "--allow-destructive" {
            allow_destructive = true;
        } else if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            files.push(a.clone());
        }
    }
    if files.is_empty() {
        eprintln!("usage: mulk db diff <schema.mlk...> [--name=init] [--dir=migrations]");
        return ExitCode::FAILURE;
    }
    let Ok(tables) = parse_tables_from_files(&files) else {
        return ExitCode::FAILURE;
    };
    let existing = collect_migration_files(&dir);
    let snap_opt = load_snapshot(&dir);
    let mut existing_sql = String::new();
    if snap_opt.is_none() {
        for f in &existing {
            if let Ok(s) = fs::read_to_string(f) {
                existing_sql.push_str(&s);
            }
        }
    }

    let mut ups = Vec::new();
    let mut downs = Vec::new();

    if let Some(snap) = &snap_opt {
        let cur_tbl_names: HashSet<&str> = tables.iter().map(|t| t.sql_name.as_str()).collect();
        for t in &tables {
            match snap.tables.get(&t.sql_name) {
                None => {
                    let (u, d) = render_create_table_sql(t);
                    ups.push(u);
                    downs.push(d);
                }
                Some(prev_t) => {
                    for col in &t.columns {
                        match prev_t.cols.get(&col.sql_name) {
                            None => {
                                if !col.nullable && col.default_sql.is_none() && !allow_destructive {
                                    eprintln!(
                                        "error [DB01]: adding non-null column `{}.{}` without a `DEFAULT` rejects existing rows (provide `= defaultVal` or `--allow-destructive`)",
                                        t.sql_name, col.sql_name
                                    );
                                    return ExitCode::FAILURE;
                                }
                                let def = format_column_def(col, true);
                                ups.push(format!("ALTER TABLE {} ADD COLUMN {};", t.sql_name, def));
                                downs.push(format!("ALTER TABLE {} DROP COLUMN {};", t.sql_name, col.sql_name));
                            }
                            Some(prev_c) => {
                                if prev_c.sql_type != col.sql_type
                                    || prev_c.nullable != col.nullable
                                    || prev_c.default_sql != col.default_sql
                                {
                                    ups.push(format!(
                                        "-- column altered: {}.{} ({} -> {}, nullable {} -> {})",
                                        t.sql_name,
                                        col.sql_name,
                                        prev_c.sql_type,
                                        col.sql_type,
                                        prev_c.nullable,
                                        col.nullable
                                    ));
                                }
                            }
                        }
                    }
                    for prev_col in prev_t.cols.keys() {
                        if !t.columns.iter().any(|c| &c.sql_name == prev_col) {
                            if allow_destructive {
                                ups.push(format!("ALTER TABLE {} DROP COLUMN {};", t.sql_name, prev_col));
                            } else {
                                eprintln!(
                                    "warning [DB01]: column `{}.{}` removed in `.mlk` schema; pass `--allow-destructive` to emit DROP COLUMN",
                                    t.sql_name, prev_col
                                );
                            }
                        }
                    }
                    for (ix_name, ix_sql) in render_table_indexes(t) {
                        if !prev_t.indexes.contains(&ix_name) {
                            ups.push(ix_sql);
                            downs.push(format!("DROP INDEX IF EXISTS {};", ix_name));
                        }
                    }
                }
            }
        }
        for prev_tbl in snap.tables.keys() {
            if !cur_tbl_names.contains(prev_tbl.as_str()) && allow_destructive {
                ups.push(format!("DROP TABLE IF EXISTS {};", prev_tbl));
            }
        }
    } else {
        for t in &tables {
            let marker = format!("CREATE TABLE IF NOT EXISTS {}", t.sql_name);
            if !existing_sql.contains(&marker) {
                let (u, d) = render_create_table_sql(t);
                ups.push(u);
                downs.push(d);
            }
        }
    }
    downs.reverse();

    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(snapshot_path(&dir), serialize_snapshot(&tables));

    if ups.is_empty() {
        if diag_json {
            println!("{{\"tool\":\"mulk\",\"command\":\"db diff\",\"ok\":true,\"changes\":0}}");
        } else {
            println!("mulk db diff: schema is up to date (0 pending changes)");
        }
        return ExitCode::SUCCESS;
    }

    let seq = existing.len() + 1;
    let file_name = format!("{:04}_{}.sql", seq, name);
    let out_path = dir.join(file_name);
    let content = format!(
        "-- +mulk Up\n{}\n\n-- +mulk Down\n{}\n",
        ups.join("\n\n"),
        downs.join("\n")
    );
    if let Err(e) = fs::write(&out_path, &content) {
        eprintln!("error: failed writing `{}`: {}", out_path.display(), e);
        return ExitCode::FAILURE;
    }
    let digest = sha256_hex(content.as_bytes());
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"db diff\",\"ok\":true,\"changes\":{},\"file\":\"{}\",\"sha256\":\"{}\"}}",
            ups.len(),
            out_path.display(),
            digest
        );
    } else {
        println!("generated migration `{}` (sha256={})", out_path.display(), &digest[..12]);
    }
    ExitCode::SUCCESS
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join(".mulk_db_applied.txt")
}

fn read_applied(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(raw) = fs::read_to_string(state_path(dir)) {
        for line in raw.lines() {
            if let Some((f, h)) = line.split_once('=') {
                out.push((f.trim().to_string(), h.trim().to_string()));
            }
        }
    }
    out
}

fn write_applied(dir: &Path, items: &[(String, String)]) {
    let body: String = items
        .iter()
        .map(|(f, h)| format!("{}={}\n", f, h))
        .collect();
    let _ = fs::write(state_path(dir), body);
}

fn sqlite_compatible_sql(raw: &str) -> String {
    let mut out = String::new();
    for line in raw.lines() {
        let tr = line.trim();
        if tr.starts_with("--") {
            continue;
        }
        let cleaned = line
            .replace("CREATE INDEX CONCURRENTLY ", "CREATE INDEX ")
            .replace("CREATE UNIQUE INDEX CONCURRENTLY ", "CREATE UNIQUE INDEX ");
        out.push_str(&cleaned);
        out.push('\n');
    }
    out
}

fn exec_sqlite_cli(db_path: &str, sql_script: &str) -> Result<(), String> {
    let mut full = String::from("PRAGMA foreign_keys = ON;\n");
    full.push_str("CREATE TABLE IF NOT EXISTS _mulk_migrations (name TEXT PRIMARY KEY, sha256 TEXT);\n");
    full.push_str(&sqlite_compatible_sql(sql_script));
    let out = Command::new("sqlite3")
        .arg(db_path)
        .arg(&full)
        .output()
        .map_err(|e| format!("failed to run `sqlite3`: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

fn cmd_db_migrate(args: &[String]) -> ExitCode {
    let mut dir = PathBuf::from("migrations");
    let mut db_path: Option<String> = None;
    let mut diag_json = false;
    for a in args {
        if let Some(d) = a.strip_prefix("--dir=") {
            dir = PathBuf::from(d);
        } else if let Some(db) = a.strip_prefix("--db=") {
            db_path = Some(db.to_string());
        } else if a == "--diag=json" {
            diag_json = true;
        }
    }
    let files = collect_migration_files(&dir);
    let mut applied = read_applied(&dir);
    let mut newly_applied = 0usize;

    for f in &files {
        let fname = f.file_name().unwrap().to_string_lossy().to_string();
        let content = fs::read(f).unwrap_or_default();
        let digest = sha256_hex(&content);
        if let Some((_, prev_hash)) = applied.iter().find(|(n, _)| n == &fname) {
            if prev_hash != &digest {
                eprintln!(
                    "error: migration checksum mismatch on `{}` (expected {}, found {})",
                    fname, prev_hash, digest
                );
                return ExitCode::FAILURE;
            }
        } else {
            if let Some(db) = &db_path {
                let txt = String::from_utf8_lossy(&content);
                let up_part = txt.split("-- +mulk Down").next().unwrap_or(&txt);
                let record_sql = format!(
                    "{}\nINSERT OR REPLACE INTO _mulk_migrations (name, sha256) VALUES ('{}', '{}');",
                    up_part,
                    fname.replace('\'', "''"),
                    digest
                );
                if let Err(err) = exec_sqlite_cli(db, &record_sql) {
                    eprintln!("error: failed applying `{}` to `{}`: {}", fname, db, err);
                    return ExitCode::FAILURE;
                }
            }
            applied.push((fname, digest));
            newly_applied += 1;
        }
    }
    let _ = fs::create_dir_all(&dir);
    write_applied(&dir, &applied);
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"db migrate\",\"ok\":true,\"applied\":{},\"total_applied\":{}}}",
            newly_applied,
            applied.len()
        );
    } else {
        println!("mulk db migrate: applied {} migration(s) ({} total)", newly_applied, applied.len());
    }
    ExitCode::SUCCESS
}

fn cmd_db_rollback(args: &[String]) -> ExitCode {
    let mut dir = PathBuf::from("migrations");
    let mut db_path: Option<String> = None;
    let mut steps: usize = 1;
    let mut diag_json = false;
    for a in args {
        if let Some(d) = a.strip_prefix("--dir=") {
            dir = PathBuf::from(d);
        } else if let Some(db) = a.strip_prefix("--db=") {
            db_path = Some(db.to_string());
        } else if let Some(s) = a.strip_prefix("--steps=") {
            steps = s.parse::<usize>().unwrap_or(1);
        } else if a == "--diag=json" {
            diag_json = true;
        }
    }
    let mut applied = read_applied(&dir);
    let mut rolled = 0usize;
    while rolled < steps && !applied.is_empty() {
        let (fname, _) = applied.pop().unwrap();
        if let Some(db) = &db_path {
            let mpath = dir.join(&fname);
            if let Ok(txt) = fs::read_to_string(&mpath) {
                if let Some((_, down_part)) = txt.split_once("-- +mulk Down") {
                    let sql = format!(
                        "{}\nDELETE FROM _mulk_migrations WHERE name = '{}';",
                        down_part,
                        fname.replace('\'', "''")
                    );
                    if let Err(err) = exec_sqlite_cli(db, &sql) {
                        eprintln!("error: failed rolling back `{}` on `{}`: {}", fname, db, err);
                        return ExitCode::FAILURE;
                    }
                }
            }
        }
        rolled += 1;
    }
    write_applied(&dir, &applied);
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"db rollback\",\"ok\":true,\"rolled_back\":{},\"remaining\":{}}}",
            rolled,
            applied.len()
        );
    } else {
        println!("mulk db rollback: rolled back {} migration(s)", rolled);
    }
    ExitCode::SUCCESS
}

fn check_migration_guardrails(up_part: &str, mf_name: &str, allow_destructive: bool) -> Result<(), String> {
    for raw_line in up_part.lines() {
        let up = raw_line.trim().to_ascii_uppercase();
        if up.starts_with("--") || up.is_empty() {
            continue;
        }
        if !allow_destructive && (up.contains("DROP TABLE") || up.contains("DROP COLUMN")) {
            return Err(format!(
                "destructive DDL found in Up section of `{}` without `--allow-destructive`",
                mf_name
            ));
        }
        if !allow_destructive && up.contains("ADD COLUMN") && up.contains("NOT NULL") && !up.contains("DEFAULT") {
            return Err(format!(
                "[DB01] unsafe `ADD COLUMN ... NOT NULL` without `DEFAULT` in `{}` (add a default value or pass `--allow-destructive`)",
                mf_name
            ));
        }
        if !allow_destructive
            && (up.starts_with("CREATE INDEX ") || up.starts_with("CREATE UNIQUE INDEX "))
            && !up.contains("CONCURRENTLY")
        {
            return Err(format!(
                "[DB02] non-concurrent `CREATE INDEX` in `{}` locks writes; use `CREATE INDEX CONCURRENTLY` or pass `--allow-destructive`",
                mf_name
            ));
        }
    }
    Ok(())
}

fn cmd_db_verify(args: &[String]) -> ExitCode {
    let mut files = Vec::new();
    let mut dir = PathBuf::from("migrations");
    let mut allow_destructive = false;
    let mut diag_json = false;
    for a in args {
        if let Some(d) = a.strip_prefix("--dir=") {
            dir = PathBuf::from(d);
        } else if a == "--allow-destructive" {
            allow_destructive = true;
        } else if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            files.push(a.clone());
        }
    }
    for f in &files {
        let (src, _, diags) = match crate::check_pipeline(f) {
            Ok(res) => res,
            Err(code) => {
                if diag_json {
                    println!(
                        "{{\"tool\":\"mulk\",\"command\":\"db verify\",\"ok\":false,\"error\":{:?}}}",
                        format!("failed checking `{}`", f)
                    );
                } else {
                    eprintln!("error: `mulk db verify` failed checking `{}`", f);
                }
                return code;
            }
        };
        if diags.iter().any(|d| d.severity == Severity::Error) {
            if diag_json {
                let first_msg = diags
                    .iter()
                    .find(|d| d.severity == Severity::Error)
                    .map(|d| format!("[{}] {} ({}:{})", d.code, d.message, d.span.line, d.span.col))
                    .unwrap_or_else(|| "verification error".to_string());
                println!(
                    "{{\"tool\":\"mulk\",\"command\":\"db verify\",\"ok\":false,\"error\":{:?}}}",
                    first_msg
                );
            } else {
                for d in &diags {
                    if d.severity == Severity::Error {
                        let line_txt = src.src.lines().nth(d.span.line.saturating_sub(1)).unwrap_or("");
                        eprintln!(
                            "error[{}]: {} ({}:{}:{})\n  {}\n",
                            d.code, d.message, f, d.span.line, d.span.col, line_txt
                        );
                    }
                }
            }
            return ExitCode::FAILURE;
        }
    }
    let tables = parse_tables_from_files(&files).unwrap_or_default();
    let mig_files = collect_migration_files(&dir);
    let mut mig_sql = String::new();
    for mf in &mig_files {
        if let Ok(s) = fs::read_to_string(mf) {
            let up_part = s.split("-- +mulk Down").next().unwrap_or(&s);
            if let Err(msg) = check_migration_guardrails(up_part, &mf.display().to_string(), allow_destructive) {
                if diag_json {
                    println!(
                        "{{\"tool\":\"mulk\",\"command\":\"db verify\",\"ok\":false,\"error\":{:?}}}",
                        msg
                    );
                } else {
                    eprintln!("error: {}", msg);
                }
                return ExitCode::FAILURE;
            }
            mig_sql.push_str(up_part);
        }
    }
    let missing_tables: Vec<&str> = tables
        .iter()
        .filter(|t| !mig_sql.contains(&format!("CREATE TABLE IF NOT EXISTS {}", t.sql_name)))
        .map(|t| t.sql_name.as_str())
        .collect();
    let ok = missing_tables.is_empty();
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"db verify\",\"ok\":{},\"tables\":{},\"migrations\":{},\"missing\":[{}]}}",
            ok,
            tables.len(),
            mig_files.len(),
            missing_tables.iter().map(|t| format!("{:?}", t)).collect::<Vec<_>>().join(",")
        );
    } else if ok {
        println!("mulk db verify: {} table(s) synced across {} migration(s)", tables.len(), mig_files.len());
    } else {
        eprintln!("error: tables missing migrations: {}", missing_tables.join(", "));
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn introspect_ddl_to_mulk(sql: &str) -> (String, usize) {
    let mut out = String::from("module pulled.data\n\nimport mulk.db\n\n");
    let mut table_count = 0usize;
    let sql_map: HashMap<String, String> = HashMap::new();
    let _ = sql_map;
    for stmt in sql.split(';') {
        let up = stmt.to_ascii_uppercase();
        if let Some(pos) = up.find("CREATE TABLE") {
            let after = stmt[pos + 12..].trim_start();
            let after = after.strip_prefix("IF NOT EXISTS").unwrap_or(after).trim_start();
            if let Some(paren) = after.find('(') {
                let raw_name = after[..paren].trim().trim_matches('"').trim_matches('`');
                if raw_name.starts_with("sqlite_") || raw_name.starts_with("_mulk_") {
                    continue;
                }
                let rec_name = pascal_from_snake(raw_name);
                let body_end = after.rfind(')').unwrap_or(after.len());
                let cols_raw = &after[paren + 1..body_end];
                out.push_str(&format!("table record {} {{\n", rec_name));
                for line in split_top_level_commas(cols_raw) {
                    let tr = line.trim();
                    let tr_up = tr.to_ascii_uppercase();
                    if tr.is_empty()
                        || tr_up.starts_with("PRIMARY KEY")
                        || tr_up.starts_with("FOREIGN KEY")
                        || tr_up.starts_with("CONSTRAINT")
                        || tr_up.starts_with("UNIQUE")
                        || tr_up.starts_with("CHECK")
                    {
                        continue;
                    }
                    let parts: Vec<&str> = tr.split_whitespace().collect();
                    if parts.len() >= 2 {
                        let col_name = parts[0].trim_matches('"').trim_matches('`');
                        let sql_ty = parts[1].to_ascii_uppercase();
                        let base_ty = if sql_ty.contains("INT") {
                            "i64"
                        } else if sql_ty.contains("DOUBLE") || sql_ty.contains("FLOAT") || sql_ty.contains("REAL") {
                            "f64"
                        } else if sql_ty.contains("BOOL") {
                            "bool"
                        } else {
                            "Text"
                        };
                        let nullable = if !tr_up.contains("NOT NULL") && !tr_up.contains("PRIMARY KEY") {
                            "?"
                        } else {
                            ""
                        };
                        let key_ann = if tr_up.contains("PRIMARY KEY") {
                            "@key "
                        } else if tr_up.contains("UNIQUE") {
                            "@unique "
                        } else {
                            ""
                        };
                        out.push_str(&format!("    {}{}: {}{}\n", key_ann, camel_from_snake(col_name), base_ty, nullable));
                    }
                }
                out.push_str("}\n\n");
                table_count += 1;
            }
        }
    }
    (out, table_count)
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut res = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                res.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start <= s.len() {
        res.push(&s[start..]);
    }
    res
}

fn pascal_from_snake(s: &str) -> String {
    let mut out = String::new();
    for part in s.split('_') {
        let mut cs = part.chars();
        if let Some(c0) = cs.next() {
            out.push(c0.to_ascii_uppercase());
            out.extend(cs);
        }
    }
    out
}

fn camel_from_snake(s: &str) -> String {
    let mut out = String::new();
    for (i, part) in s.split('_').enumerate() {
        if i == 0 {
            out.push_str(part);
        } else {
            out.push_str(&pascal_from_snake(part));
        }
    }
    out
}

fn cmd_db_pull(args: &[String]) -> ExitCode {
    let mut ddl_file: Option<String> = None;
    let mut db_path: Option<String> = None;
    let mut out_file: Option<String> = None;
    let mut diag_json = false;
    for a in args {
        if let Some(o) = a.strip_prefix("--out=") {
            out_file = Some(o.to_string());
        } else if let Some(db) = a.strip_prefix("--db=") {
            db_path = Some(db.to_string());
        } else if a == "--diag=json" {
            diag_json = true;
        } else if !a.starts_with('-') {
            if a.ends_with(".db") || a.ends_with(".sqlite") {
                db_path = Some(a.clone());
            } else {
                ddl_file = Some(a.clone());
            }
        }
    }

    let sql = if let Some(db) = &db_path {
        let Ok(out) = Command::new("sqlite3")
            .arg(db)
            .arg("SELECT sql || ';' FROM sqlite_master WHERE type='table' AND sql IS NOT NULL;")
            .output()
        else {
            eprintln!("error: failed running `sqlite3` to introspect `{}`", db);
            return ExitCode::FAILURE;
        };
        if !out.status.success() {
            eprintln!("error: sqlite3 failed inspecting `{}`", db);
            return ExitCode::FAILURE;
        }
        String::from_utf8_lossy(&out.stdout).to_string()
    } else if let Some(path) = ddl_file {
        let Ok(raw) = fs::read_to_string(&path) else {
            eprintln!("error: cannot read DDL `{}`", path);
            return ExitCode::FAILURE;
        };
        raw
    } else {
        eprintln!("usage: mulk db pull [<schema.sql>] [--db=app.db] [--out=schema.mlk]");
        return ExitCode::FAILURE;
    };

    let (out, table_count) = introspect_ddl_to_mulk(&sql);
    if let Some(op) = &out_file {
        let _ = fs::write(op, &out);
    }
    if diag_json {
        println!(
            "{{\"tool\":\"mulk\",\"command\":\"db pull\",\"ok\":true,\"tables\":{},\"out\":{:?}}}",
            table_count,
            out_file.as_deref().unwrap_or("")
        );
    } else if out_file.is_none() {
        print!("{}", out);
    } else {
        println!("pulled {} table(s) -> {}", table_count, out_file.unwrap());
    }
    ExitCode::SUCCESS
}

fn cmd_db_seed(args: &[String]) -> ExitCode {
    let Some(seed_file) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("usage: mulk db seed <seed.mlk>");
        return ExitCode::FAILURE;
    };
    crate::cmd_run(std::slice::from_ref(seed_file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardrails_reject_db01_and_db02_without_override() {
        let err_db01 = check_migration_guardrails(
            "ALTER TABLE orders ADD COLUMN sku TEXT NOT NULL;",
            "0002_add.sql",
            false,
        );
        assert!(err_db01.is_err());
        assert!(err_db01.unwrap_err().contains("DB01"));

        let ok_default = check_migration_guardrails(
            "ALTER TABLE orders ADD COLUMN sku TEXT NOT NULL DEFAULT 'pending';",
            "0002_add.sql",
            false,
        );
        assert!(ok_default.is_ok());

        let err_db02 = check_migration_guardrails(
            "CREATE INDEX idx_org ON orders (org_id);",
            "0002_idx.sql",
            false,
        );
        assert!(err_db02.is_err());
        assert!(err_db02.unwrap_err().contains("DB02"));

        let ok_conc = check_migration_guardrails(
            "CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_org ON orders (org_id);",
            "0002_idx.sql",
            false,
        );
        assert!(ok_conc.is_ok());
    }

    #[test]
    fn snapshot_diff_emits_alter_table_add_column() {
        let dir = std::env::temp_dir().join("mulk_db_cli_snap_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let s1 = dir.join("s1.mlk");
        fs::write(
            &s1,
            "module s\ntable record Item {\n    @key id: Uuid\n}\n",
        )
        .unwrap();
        let mdir = dir.join("migs");
        assert_eq!(
            cmd_db_diff(&[
                s1.to_string_lossy().to_string(),
                "--name=init".to_string(),
                format!("--dir={}", mdir.display())
            ]),
            ExitCode::SUCCESS
        );
        let s2 = dir.join("s2.mlk");
        fs::write(
            &s2,
            "module s\ntable record Item {\n    @key id: Uuid\n    note: Text = \"ok\"\n}\n",
        )
        .unwrap();
        assert_eq!(
            cmd_db_diff(&[
                s2.to_string_lossy().to_string(),
                "--name=add_note".to_string(),
                format!("--dir={}", mdir.display())
            ]),
            ExitCode::SUCCESS
        );
        let mig2 = fs::read_to_string(mdir.join("0002_add_note.sql")).unwrap();
        assert!(mig2.contains("ALTER TABLE item ADD COLUMN note TEXT NOT NULL DEFAULT 'ok';"));
        assert!(mig2.contains("ALTER TABLE item DROP COLUMN note;"));
        let _ = fs::remove_dir_all(&dir);
    }
}
