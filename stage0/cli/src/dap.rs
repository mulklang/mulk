use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mulk_ast::{
    BinaryOp, CleanupKind, Expr, ExprKind, FuncDecl, Item, Module, SourceFile, Stmt, TaskDecl,
    TypeExpr, UnaryOp,
};
use mulk_lexer::tokenize;
use mulk_parser::parse_tokens;
use mulk_sema::imports::{collect_search_roots, find_module_import_candidates, find_workspace_root};

#[derive(Debug, Clone)]
struct DebugVar {
    name: String,
    is_secret: bool,
    ty: String,
}

#[derive(Debug, Clone)]
struct DebugFrameInfo {
    vars: Vec<DebugVar>,
}

#[derive(Debug, Clone)]
enum DbgVal {
    Int(i64, Option<String>),
    Float(f64, Option<String>),
    Bool(bool),
    Str(String),
    OptNone,
    OptSome(Box<DbgVal>),
    ResOk(Box<DbgVal>),
    ResErr(Box<DbgVal>),
    Record {
        name: String,
        fields: Vec<(String, DbgVal)>,
    },
    Enum {
        name: String,
        variant: String,
        args: Vec<DbgVal>,
    },
    List(Vec<DbgVal>),
    Map(Vec<(String, DbgVal)>),
    Opaque(String),
    Unit,
}

impl DbgVal {
    fn type_label(&self) -> String {
        match self {
            DbgVal::Int(_, Some(u)) => format!("i64 ({})", u),
            DbgVal::Int(_, None) => "i64".to_string(),
            DbgVal::Float(_, Some(u)) => format!("f64 ({})", u),
            DbgVal::Float(_, None) => "f64".to_string(),
            DbgVal::Bool(_) => "bool".to_string(),
            DbgVal::Str(_) => "str".to_string(),
            DbgVal::OptNone => "Option<T>".to_string(),
            DbgVal::OptSome(v) => format!("Some<{}>", v.type_label()),
            DbgVal::ResOk(v) => format!("Ok<{}>", v.type_label()),
            DbgVal::ResErr(v) => format!("Err<{}>", v.type_label()),
            DbgVal::Record { name, .. } => name.clone(),
            DbgVal::Enum { name, .. } => name.clone(),
            DbgVal::List(vs) => format!("List (len={})", vs.len()),
            DbgVal::Map(ms) => format!("Map (len={})", ms.len()),
            DbgVal::Opaque(desc) => desc.clone(),
            DbgVal::Unit => "void".to_string(),
        }
    }

    fn display(&self) -> String {
        match self {
            DbgVal::Int(n, Some(u)) => format!("{}.{}", n, u),
            DbgVal::Int(n, None) => n.to_string(),
            DbgVal::Float(f, Some(u)) => format!("{:.3}.{}", f, u),
            DbgVal::Float(f, None) => format!("{:.4}", f),
            DbgVal::Bool(b) => b.to_string(),
            DbgVal::Str(s) => format!("\"{}\"", s),
            DbgVal::OptNone => "None".to_string(),
            DbgVal::OptSome(v) => format!("Some({})", v.display()),
            DbgVal::ResOk(v) => format!("Ok({})", v.display()),
            DbgVal::ResErr(v) => format!("Err({})", v.display()),
            DbgVal::Record { name, fields } => {
                let preview: Vec<String> = fields
                    .iter()
                    .take(3)
                    .map(|(k, v)| format!("{}: {}", k, v.display()))
                    .collect();
                let ellipsis = if fields.len() > 3 { ", ..." } else { "" };
                format!("{} {{ {}{} }}", name, preview.join(", "), ellipsis)
            }
            DbgVal::Enum {
                name,
                variant,
                args,
            } => {
                if args.is_empty() {
                    format!("{}.{}", name, variant)
                } else {
                    let ps: Vec<String> = args.iter().map(|a| a.display()).collect();
                    format!("{}.{}({})", name, variant, ps.join(", "))
                }
            }
            DbgVal::List(vs) => format!("List[{} items]", vs.len()),
            DbgVal::Map(ms) => format!("Map[{} entries]", ms.len()),
            DbgVal::Opaque(s) => s.clone(),
            DbgVal::Unit => "()".to_string(),
        }
    }

    fn has_children(&self) -> bool {
        match self {
            DbgVal::Record { fields, .. } => !fields.is_empty(),
            DbgVal::List(vs) => !vs.is_empty(),
            DbgVal::Map(ms) => !ms.is_empty(),
            DbgVal::Enum { args, .. } => !args.is_empty(),
            DbgVal::OptSome(_) | DbgVal::ResOk(_) | DbgVal::ResErr(_) => true,
            _ => false,
        }
    }

    fn children(&self) -> Vec<(String, DbgVal)> {
        match self {
            DbgVal::Record { fields, .. } => fields.clone(),
            DbgVal::List(vs) => vs
                .iter()
                .enumerate()
                .map(|(i, v)| (format!("[{}]", i), v.clone()))
                .collect(),
            DbgVal::Map(ms) => ms
                .iter()
                .map(|(k, v)| (format!("\"{}\"", k), v.clone()))
                .collect(),
            DbgVal::Enum { args, .. } => args
                .iter()
                .enumerate()
                .map(|(i, v)| (format!("arg{}", i), v.clone()))
                .collect(),
            DbgVal::OptSome(v) | DbgVal::ResOk(v) | DbgVal::ResErr(v) => {
                vec![("value".to_string(), (**v).clone())]
            }
            _ => Vec::new(),
        }
    }

    fn truthy(&self) -> bool {
        match self {
            DbgVal::Bool(b) => *b,
            DbgVal::Int(n, _) => *n != 0,
            DbgVal::OptNone => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone)]
struct SourceBreakpointSpec {
    line: usize,
    condition: Option<String>,
    hit_condition: Option<String>,
    log_message: Option<String>,
    hits: u64,
}

#[derive(Debug, Clone)]
struct Binding {
    val: DbgVal,
    is_secret: bool,
}

#[derive(Debug, Clone)]
struct LoopFrame {
    var: String,
    cur_idx: usize,
    end_idx: usize,
    inclusive: bool,
    list_elems: Option<Vec<DbgVal>>,
    while_cond: Option<Expr>,
}

#[derive(Debug, Clone)]
enum CursorKind {
    Plain,
    Loop(Box<LoopFrame>),
    CleanupAlways,
}

#[derive(Debug, Clone)]
struct ExecCursor {
    stmts: Vec<Stmt>,
    pc: usize,
    kind: CursorKind,
}

#[derive(Debug, Clone)]
struct LiveFrame {
    id: usize,
    name: String,
    source_path: String,
    line: usize,
    vars: BTreeMap<String, Binding>,
    declared_vars: Vec<DebugVar>,
    memory: String,
    allow: Vec<String>,
    cursors: Vec<ExecCursor>,
    ret_val: Option<DbgVal>,
}

struct LoadedProgram {
    entry_path: String,
    frames_info: Vec<DebugFrameInfo>,
    funcs: HashMap<String, (String, FuncDecl)>,
    tasks: Vec<(String, TaskDecl)>,
    tests: Vec<(String, mulk_ast::TestDecl)>,
}

#[derive(Debug, Clone)]
enum EvalFlow {
    StepPaused,
    BreakpointHit,
    Exception(String),
    Terminated,
}

fn norm_path(p: &str) -> String {
    let pb = Path::new(p);
    fs::canonicalize(pb)
        .unwrap_or_else(|_| pb.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn format_type_expr(t: &TypeExpr) -> String {
    let mut s = t.name.clone();
    if t.optional {
        s.push('?');
    }
    s
}

fn stmt_line(st: &Stmt) -> usize {
    match st {
        Stmt::Let { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Send { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::For { span, .. }
        | Stmt::ForEach { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::If { span, .. }
        | Stmt::IfLet { span, .. }
        | Stmt::Structured { span, .. }
        | Stmt::Cleanup { span, .. }
        | Stmt::Expr { span, .. } => span.line,
        Stmt::Block(b) => b.span.line,
    }
}

fn collect_vars(stmts: &[Stmt], out: &mut Vec<DebugVar>) {
    for st in stmts {
        match st {
            Stmt::Let {
                name,
                is_secret,
                ty,
                ..
            } => out.push(DebugVar {
                name: name.clone(),
                is_secret: *is_secret,
                ty: ty.as_ref().map(format_type_expr).unwrap_or_else(|| "inferred".to_string()),
            }),
            Stmt::If {
                then_block,
                else_block,
                ..
            }
            | Stmt::IfLet {
                then_block,
                else_block,
                ..
            } => {
                collect_vars(&then_block.stmts, out);
                if let Some(eb) = else_block {
                    collect_vars(&eb.stmts, out);
                }
            }
            Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::While { body, .. }
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. }
            | Stmt::Block(body) => collect_vars(&body.stmts, out),
            _ => {}
        }
    }
}

fn load_imports_rec(
    entry_path: &str,
    search_roots: &[PathBuf],
    module: &Module,
    visited: &mut HashSet<String>,
    out: &mut Vec<(String, Module)>,
) {
    let entry_abs = fs::canonicalize(entry_path).ok();
    for cand in find_module_import_candidates(search_roots, module) {
        if let (Some(ea), Ok(ca)) = (&entry_abs, fs::canonicalize(&cand)) {
            if &ca == ea {
                continue;
            }
        }
        let key = norm_path(&cand.to_string_lossy());
        if !visited.insert(key.clone()) {
            continue;
        }
        if let Ok(src) = fs::read_to_string(&key) {
            let sf = SourceFile::new(0, &key, src);
            let parsed = parse_tokens(&tokenize(&sf).tokens);
            if parsed.diagnostics.is_empty() {
                load_imports_rec(&key, search_roots, &parsed.module, visited, out);
                out.push((key, parsed.module));
            }
        }
    }
}

fn extract_frames_from_module(module: &Module, out: &mut Vec<DebugFrameInfo>) {
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut vars = Vec::new();
                for p in &t.params {
                    vars.push(DebugVar {
                        name: p.name.clone(),
                        is_secret: p.is_secret,
                        ty: format_type_expr(&p.ty),
                    });
                }
                collect_vars(&t.body.stmts, &mut vars);
                out.push(DebugFrameInfo { vars });
            }
            Item::Func(f) => {
                let mut vars = Vec::new();
                for p in &f.params {
                    vars.push(DebugVar {
                        name: p.name.clone(),
                        is_secret: p.is_secret,
                        ty: format_type_expr(&p.ty),
                    });
                }
                collect_vars(&f.body.stmts, &mut vars);
                out.push(DebugFrameInfo { vars });
            }
            Item::Route(rt) => {
                let mut vars = Vec::new();
                collect_vars(&rt.body.stmts, &mut vars);
                out.push(DebugFrameInfo { vars });
            }
            Item::Test(t) => {
                let mut vars = Vec::new();
                collect_vars(&t.body.stmts, &mut vars);
                out.push(DebugFrameInfo { vars });
            }
            _ => {}
        }
    }
}

fn load_debug_program(file_path: &str) -> Result<(usize, LoadedProgram), String> {
    let src_text = fs::read_to_string(file_path)
        .map_err(|e| format!("failed to read `{}`: {}", file_path, e))?;
    let canon = norm_path(file_path);
    let sf = SourceFile::new(0, &canon, &src_text);
    let lex = tokenize(&sf);
    let parsed = parse_tokens(&lex.tokens);
    let (sema, _wcet, _tname, _imp, imp_diags) =
        crate::analyze_module_with_context(file_path, &parsed.module, None);
    let err_count =
        lex.diagnostics.len() + parsed.diagnostics.len() + imp_diags.len() + sema.diagnostics.len();

    let ws_root = find_workspace_root(&canon);
    let search_roots = collect_search_roots(&ws_root);
    let mut imported_modules = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(canon.clone());
    load_imports_rec(
        &canon,
        &search_roots,
        &parsed.module,
        &mut visited,
        &mut imported_modules,
    );

    let mut frames_info = Vec::new();
    extract_frames_from_module(&parsed.module, &mut frames_info);
    for (_, imp_mod) in &imported_modules {
        extract_frames_from_module(imp_mod, &mut frames_info);
    }

    let mut funcs = HashMap::new();
    let mut tasks = Vec::new();
    let mut tests = Vec::new();
    for (p, m) in std::iter::once((&canon, &parsed.module))
        .chain(imported_modules.iter().map(|(p, m)| (p, m)))
    {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    funcs.insert(f.name.clone(), (p.clone(), f.clone()));
                }
                Item::Task(t) => tasks.push((p.clone(), t.clone())),
                Item::Test(t) => tests.push((p.clone(), t.clone())),
                Item::Impl(im) => {
                    for mt in &im.methods {
                        funcs.insert(mt.name.clone(), (p.clone(), mt.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    Ok((
        err_count,
        LoadedProgram {
            entry_path: canon,
            frames_info,
            funcs,
            tasks,
            tests,
        },
    ))
}

struct VmSession {
    program: LoadedProgram,
    stack: Vec<LiveFrame>,
    next_frame_id: usize,
    breakpoints: HashMap<String, Vec<SourceBreakpointSpec>>,
    func_breakpoints: HashSet<String>,
    break_on_traps: bool,
    allow_secrets: bool,
    last_exception: Option<String>,
    steps_budget: usize,
    var_handles: HashMap<usize, (String, DbgVal, bool)>,
    next_var_handle: usize,
    pending_pause: Option<EvalFlow>,
}

impl VmSession {
    fn new(program: LoadedProgram, mode: &str, test_filter: Option<&str>, allow_secrets: bool) -> Self {
        let mut stack = Vec::new();
        let mut next_frame_id = 1usize;

        let initial_frame = if mode == "test" {
            program
                .tests
                .iter()
                .find(|(_, t)| test_filter.is_none_or(|f| t.name.contains(f)))
                .map(|(p, t)| {
                    let mut declared = Vec::new();
                    collect_vars(&t.body.stmts, &mut declared);
                    let first_line = t.body.stmts.first().map(stmt_line).unwrap_or(t.span.line);
                    LiveFrame {
                        id: 1,
                        name: format!("test::{}", t.name),
                        source_path: p.clone(),
                        line: first_line,
                        vars: BTreeMap::new(),
                        declared_vars: declared,
                        memory: "default".to_string(),
                        allow: t.allow.clone().unwrap_or_default(),
                        cursors: vec![ExecCursor {
                            stmts: t.body.stmts.clone(),
                            pc: 0,
                            kind: CursorKind::Plain,
                        }],
                        ret_val: None,
                    }
                })
        } else {
            program
                .tasks
                .iter()
                .find(|(_, t)| t.name == "main")
                .or_else(|| program.tasks.first())
                .map(|(p, t)| {
                    let mut declared = Vec::new();
                    collect_vars(&t.body.stmts, &mut declared);
                    let first_line = t.body.stmts.first().map(stmt_line).unwrap_or(t.span.line);
                    LiveFrame {
                        id: 1,
                        name: format!("task::{}", t.name),
                        source_path: p.clone(),
                        line: first_line,
                        vars: BTreeMap::new(),
                        declared_vars: declared,
                        memory: t.memory.clone().unwrap_or_else(|| "default".to_string()),
                        allow: t.allow.clone().unwrap_or_default(),
                        cursors: vec![ExecCursor {
                            stmts: t.body.stmts.clone(),
                            pc: 0,
                            kind: CursorKind::Plain,
                        }],
                        ret_val: None,
                    }
                })
        };
        if let Some(fr) = initial_frame {
            stack.push(fr);
            next_frame_id = 2;
        }
        Self {
            program,
            stack,
            next_frame_id,
            breakpoints: HashMap::new(),
            func_breakpoints: HashSet::new(),
            break_on_traps: true,
            allow_secrets,
            last_exception: None,
            steps_budget: 250_000,
            var_handles: HashMap::new(),
            next_var_handle: 10_000,
            pending_pause: None,
        }
    }

    fn clear_var_handles(&mut self) {
        self.var_handles.clear();
        self.next_var_handle = 10_000;
    }

    fn alloc_var_handle(&mut self, name: String, val: DbgVal, is_secret: bool) -> usize {
        if !val.has_children() || (is_secret && !self.allow_secrets) {
            return 0;
        }
        let id = self.next_var_handle;
        self.next_var_handle += 1;
        self.var_handles.insert(id, (name, val, is_secret));
        id
    }

    fn format_val(&self, val: &DbgVal, is_secret: bool) -> String {
        if is_secret && !self.allow_secrets {
            "<REDACTED: secret>".to_string()
        } else {
            val.display()
        }
    }

    fn eval_expr(&mut self, expr: &Expr, frame_idx: usize) -> Result<DbgVal, String> {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                let clean = raw.replace('_', "");
                let parsed = if let Some(h) = clean.strip_prefix("0x") {
                    i64::from_str_radix(h, 16)
                } else if let Some(b) = clean.strip_prefix("0b") {
                    i64::from_str_radix(b, 2)
                } else if let Some(o) = clean.strip_prefix("0o") {
                    i64::from_str_radix(o, 8)
                } else {
                    clean.parse::<i64>()
                };
                Ok(DbgVal::Int(parsed.unwrap_or(0), unit.clone()))
            }
            ExprKind::Float { raw, unit } => {
                let v = raw.replace('_', "").parse::<f64>().unwrap_or(0.0);
                Ok(DbgVal::Float(v, unit.clone()))
            }
            ExprKind::Bool(b) => Ok(DbgVal::Bool(*b)),
            ExprKind::String(s) => Ok(DbgVal::Str(s.clone())),
            ExprKind::LeadingDot(sym) => Ok(DbgVal::Enum {
                name: "Tag".to_string(),
                variant: sym.clone(),
                args: Vec::new(),
            }),
            ExprKind::Ident(name) => {
                if let Some(fr) = self.stack.get(frame_idx) {
                    if let Some(b) = fr.vars.get(name) {
                        return Ok(b.val.clone());
                    }
                }
                match name.as_str() {
                    "None" | "none" => Ok(DbgVal::OptNone),
                    _ => Ok(DbgVal::Opaque(format!("<symbol `{}`>", name))),
                }
            }
            ExprKind::Paren(inner) | ExprKind::Secret(inner) => self.eval_expr(inner, frame_idx),
            ExprKind::Ownership { expr: inner, .. } => self.eval_expr(inner, frame_idx),
            ExprKind::Unary { op, expr: inner } => {
                let v = self.eval_expr(inner, frame_idx)?;
                match (op, v) {
                    (UnaryOp::Neg, DbgVal::Int(n, u)) => n
                        .checked_neg()
                        .map(|r| DbgVal::Int(r, u))
                        .ok_or_else(|| format!("signed integer overflow in `-` at line {}", expr.span.line)),
                    (UnaryOp::Neg, DbgVal::Float(f, u)) => Ok(DbgVal::Float(-f, u)),
                    (UnaryOp::Not, v) => Ok(DbgVal::Bool(!v.truthy())),
                    (_, other) => Ok(other),
                }
            }
            ExprKind::Binary { op, left, right } => {
                let l = self.eval_expr(left, frame_idx)?;
                if matches!(op, BinaryOp::And) && !l.truthy() {
                    return Ok(DbgVal::Bool(false));
                }
                if matches!(op, BinaryOp::Or) && l.truthy() {
                    return Ok(DbgVal::Bool(true));
                }
                let r = self.eval_expr(right, frame_idx)?;
                eval_binary_val(*op, l, r, expr.span.line)
            }
            ExprKind::List(items) => {
                let mut vs = Vec::with_capacity(items.len());
                for it in items {
                    vs.push(self.eval_expr(it, frame_idx)?);
                }
                Ok(DbgVal::List(vs))
            }
            ExprKind::RecordLit { name, fields } => {
                let mut fs = Vec::with_capacity(fields.len());
                for (fnm, fv) in fields {
                    fs.push((fnm.clone(), self.eval_expr(fv, frame_idx)?));
                }
                Ok(DbgVal::Record {
                    name: name.clone(),
                    fields: fs,
                })
            }
            ExprKind::Member { target, member } | ExprKind::OptionalChain { target, member } => {
                if let ExprKind::Ident(ename) = &target.kind {
                    if ename
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_uppercase())
                    {
                        return Ok(DbgVal::Enum {
                            name: ename.clone(),
                            variant: member.clone(),
                            args: Vec::new(),
                        });
                    }
                }
                let base = self.eval_expr(target, frame_idx)?;
                match base {
                    DbgVal::Record { fields, .. } => Ok(fields
                        .into_iter()
                        .find(|(k, _)| k == member)
                        .map(|(_, v)| v)
                        .unwrap_or(DbgVal::OptNone)),
                    DbgVal::Map(ms) => Ok(ms
                        .into_iter()
                        .find(|(k, _)| k == member)
                        .map(|(_, v)| v)
                        .unwrap_or(DbgVal::OptNone)),
                    _ => Ok(DbgVal::Opaque(format!("<member .{}>", member))),
                }
            }
            ExprKind::Latest { expr: opt_e, fallback } | ExprKind::Coalesce { opt: opt_e, fallback } => {
                let v = self.eval_expr(opt_e, frame_idx)?;
                match v {
                    DbgVal::OptSome(inner) | DbgVal::ResOk(inner) => Ok(*inner),
                    DbgVal::OptNone | DbgVal::ResErr(_) | DbgVal::Opaque(_) => {
                        self.eval_expr(fallback, frame_idx)
                    }
                    other => Ok(other),
                }
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = self.eval_expr(cond, frame_idx)?;
                if c.truthy() {
                    self.eval_expr(then_expr, frame_idx)
                } else {
                    self.eval_expr(else_expr, frame_idx)
                }
            }
            ExprKind::OrFail { expr: inner, err } => {
                let v = self.eval_expr(inner, frame_idx)?;
                match v {
                    DbgVal::OptSome(x) | DbgVal::ResOk(x) => Ok(*x),
                    DbgVal::OptNone | DbgVal::ResErr(_) => {
                        let ev = self.eval_expr(err, frame_idx)?;
                        Err(format!("orFail panic: {} at line {}", ev.display(), expr.span.line))
                    }
                    other => Ok(other),
                }
            }
            ExprKind::Call { callee, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(&a.value, frame_idx)?);
                }
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(ns) = &target.kind {
                        match (ns.as_str(), member.as_str()) {
                            ("List", "new") => return Ok(DbgVal::List(Vec::new())),
                            ("Map", "new") => return Ok(DbgVal::Map(Vec::new())),
                            ("Text", "new") => return Ok(DbgVal::Str(String::new())),
                            ("Own", "new") => {
                                return Ok(evaluated.into_iter().next().unwrap_or(DbgVal::Unit));
                            }
                            ("Atomic", "new") => {
                                return Ok(evaluated.into_iter().next().unwrap_or(DbgVal::Int(0, None)));
                            }
                            _ => {}
                        }
                        if ns.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                            return Ok(DbgVal::Enum {
                                name: ns.clone(),
                                variant: member.clone(),
                                args: evaluated,
                            });
                        }
                    }
                    let recv = self.eval_expr(target, frame_idx)?;
                    return match (recv, member.as_str()) {
                        (DbgVal::List(vs), "len") => Ok(DbgVal::Int(vs.len() as i64, None)),
                        (DbgVal::List(vs), "isEmpty") => Ok(DbgVal::Bool(vs.is_empty())),
                        (DbgVal::List(vs), "get") => {
                            let idx = match evaluated.first() {
                                Some(DbgVal::Int(i, _)) => *i,
                                _ => 0,
                            };
                            if idx < 0 || (idx as usize) >= vs.len() {
                                return Err(format!(
                                    "List index {} out of bounds (len={}) at line {}",
                                    idx, vs.len(), expr.span.line
                                ));
                            }
                            Ok(vs[idx as usize].clone())
                        }
                        (DbgVal::Str(s), "len") => Ok(DbgVal::Int(s.len() as i64, None)),
                        (DbgVal::Str(s), "asStr" | "toStrOwned") => Ok(DbgVal::Str(s)),
                        _ => Ok(DbgVal::Opaque(format!("<method .{}()>", member))),
                    };
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    return self.eval_builtin_or_user_call(fn_name, evaluated, expr.span.line);
                }
                Ok(DbgVal::Opaque("<closure call>".to_string()))
            }
            _ => Ok(DbgVal::Opaque("<expr>".to_string())),
        }
    }

    fn eval_builtin_or_user_call(
        &mut self,
        fn_name: &str,
        args: Vec<DbgVal>,
        line: usize,
    ) -> Result<DbgVal, String> {
        match fn_name {
            "Some" | "some" => Ok(DbgVal::OptSome(Box::new(
                args.into_iter().next().unwrap_or(DbgVal::Unit),
            ))),
            "None" | "none" => Ok(DbgVal::OptNone),
            "Ok" => Ok(DbgVal::ResOk(Box::new(
                args.into_iter().next().unwrap_or(DbgVal::Unit),
            ))),
            "Err" => Ok(DbgVal::ResErr(Box::new(
                args.into_iter().next().unwrap_or(DbgVal::Unit),
            ))),
            "strCat" => {
                let s0 = match args.first() {
                    Some(DbgVal::Str(s)) => s.clone(),
                    Some(other) => other.display(),
                    None => String::new(),
                };
                let s1 = match args.get(1) {
                    Some(DbgVal::Str(s)) => s.clone(),
                    Some(other) => other.display(),
                    None => String::new(),
                };
                Ok(DbgVal::Str(format!("{}{}", s0, s1)))
            }
            "strLen" => match args.first() {
                Some(DbgVal::Str(s)) => Ok(DbgVal::Int(s.len() as i64, None)),
                _ => Ok(DbgVal::Int(0, None)),
            },
            "strEq" => match (args.first(), args.get(1)) {
                (Some(DbgVal::Str(a)), Some(DbgVal::Str(b))) => Ok(DbgVal::Bool(a == b)),
                _ => Ok(DbgVal::Bool(false)),
            },
            "strContains" => match (args.first(), args.get(1)) {
                (Some(DbgVal::Str(a)), Some(DbgVal::Str(b))) => Ok(DbgVal::Bool(a.contains(b.as_str()))),
                _ => Ok(DbgVal::Bool(false)),
            },
            "strStartsWith" => match (args.first(), args.get(1)) {
                (Some(DbgVal::Str(a)), Some(DbgVal::Str(b))) => Ok(DbgVal::Bool(a.starts_with(b.as_str()))),
                _ => Ok(DbgVal::Bool(false)),
            },
            "abs" => match args.first() {
                Some(DbgVal::Int(n, u)) => Ok(DbgVal::Int(n.wrapping_abs(), u.clone())),
                Some(DbgVal::Float(f, u)) => Ok(DbgVal::Float(f.abs(), u.clone())),
                _ => Ok(DbgVal::Int(0, None)),
            },
            "min" => match (args.first(), args.get(1)) {
                (Some(DbgVal::Int(a, u)), Some(DbgVal::Int(b, _))) => Ok(DbgVal::Int((*a).min(*b), u.clone())),
                (Some(DbgVal::Float(a, u)), Some(DbgVal::Float(b, _))) => Ok(DbgVal::Float(a.min(*b), u.clone())),
                _ => Ok(DbgVal::Int(0, None)),
            },
            "max" => match (args.first(), args.get(1)) {
                (Some(DbgVal::Int(a, u)), Some(DbgVal::Int(b, _))) => Ok(DbgVal::Int((*a).max(*b), u.clone())),
                (Some(DbgVal::Float(a, u)), Some(DbgVal::Float(b, _))) => Ok(DbgVal::Float(a.max(*b), u.clone())),
                _ => Ok(DbgVal::Int(0, None)),
            },
            "assert" => {
                if let Some(v) = args.first() {
                    if !v.truthy() {
                        return Err(format!("assertion failed at line {}", line));
                    }
                }
                Ok(DbgVal::Unit)
            }
            "assertEq" => {
                if let (Some(a), Some(b)) = (args.first(), args.get(1)) {
                    if a.display() != b.display() {
                        return Err(format!(
                            "assertEq failed at line {}: {} != {}",
                            line,
                            a.display(),
                            b.display()
                        ));
                    }
                }
                Ok(DbgVal::Unit)
            }
            "declassify" | "encrypt" => Ok(args.into_iter().next().unwrap_or(DbgVal::Unit)),
            "monotonicNs" => Ok(DbgVal::Int(1_000_000, None)),
            "unixMs" => Ok(DbgVal::Int(1_735_689_600_000, None)),
            _ => {
                if let Some((fpath, func)) = self.program.funcs.get(fn_name).cloned() {
                    return self.eval_user_func_inline(&fpath, &func, args);
                }
                Ok(DbgVal::Opaque(format!("<runtime `{}`()>", fn_name)))
            }
        }
    }

    fn eval_user_func_inline(
        &mut self,
        fpath: &str,
        func: &FuncDecl,
        args: Vec<DbgVal>,
    ) -> Result<DbgVal, String> {
        let mut vars = BTreeMap::new();
        for (idx, p) in func.params.iter().enumerate() {
            let val = args.get(idx).cloned().unwrap_or(DbgVal::Unit);
            vars.insert(
                p.name.clone(),
                Binding {
                    val,
                    is_secret: p.is_secret,
                },
            );
        }
        let mut declared = Vec::new();
        collect_vars(&func.body.stmts, &mut declared);
        let fid = self.next_frame_id;
        self.next_frame_id += 1;
        let first_line = func.body.stmts.first().map(stmt_line).unwrap_or(func.span.line);
        self.stack.push(LiveFrame {
            id: fid,
            name: format!("func::{}", func.name),
            source_path: fpath.to_string(),
            line: first_line,
            vars,
            declared_vars: declared,
            memory: func.memory.clone().unwrap_or_else(|| "default".to_string()),
            allow: func.allow.clone().unwrap_or_default(),
            cursors: vec![ExecCursor {
                stmts: func.body.stmts.clone(),
                pc: 0,
                kind: CursorKind::Plain,
            }],
            ret_val: None,
        });
        if self.func_breakpoints.contains(&func.name) {
            self.pending_pause = Some(EvalFlow::BreakpointHit);
            return Err("__PAUSE__".to_string());
        }
        let target_depth = self.stack.len() - 1;
        while self.stack.len() > target_depth && self.steps_budget > 0 {
            self.steps_budget -= 1;
            if let Some(top) = self.stack.last() {
                if let Some(pending_line) = top
                    .cursors
                    .last()
                    .and_then(|c| c.stmts.get(c.pc).map(stmt_line))
                {
                    let cur_path = top.source_path.clone();
                    let mut dummy_logs = Vec::new();
                    if let Ok(true) = self.check_breakpoint_hit(&cur_path, pending_line, &mut dummy_logs) {
                        if let Some(f) = self.stack.last_mut() {
                            f.line = pending_line;
                        }
                        self.pending_pause = Some(EvalFlow::BreakpointHit);
                        return Err("__PAUSE__".to_string());
                    }
                }
            }
            if let Some(res) = self.step_one_internal(&mut Vec::new())? {
                return Ok(res);
            }
        }
        Ok(DbgVal::Unit)
    }

    fn evaluate_text(&mut self, expr_src: &str, frame_id: Option<usize>) -> (String, bool, DbgVal) {
        let fidx = frame_id
            .and_then(|id| self.stack.iter().position(|f| f.id == id))
            .unwrap_or_else(|| self.stack.len().saturating_sub(1));

        // Direct variable lookup first (handles secret checks & member dotted expressions fast)
        let trim = expr_src.trim();
        if let Some(fr) = self.stack.get(fidx) {
            if let Some(b) = fr.vars.get(trim) {
                return (
                    self.format_val(&b.val, b.is_secret),
                    b.is_secret && !self.allow_secrets,
                    b.val.clone(),
                );
            }
            if let Some(dv) = fr.declared_vars.iter().find(|d| d.name == trim) {
                if dv.is_secret && !self.allow_secrets {
                    return ("<REDACTED: secret>".to_string(), true, DbgVal::Unit);
                }
                return ("<pending initialization>".to_string(), false, DbgVal::Unit);
            }
        }
        let wrap = format!("func __dbg_eval() allow: [] {{\n  return {}\n}}\n", trim);
        let sf = SourceFile::new(0, "__dbg_eval.mlk", &wrap);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        if let Some(Item::Func(f)) = parsed.module.items.first() {
            if let Some(Stmt::Return { value: Some(ex), .. }) = f.body.stmts.first() {
                if expr_references_secret(ex, self.stack.get(fidx)) && !self.allow_secrets {
                    return ("<REDACTED: secret>".to_string(), true, DbgVal::Unit);
                }
                match self.eval_expr(ex, fidx) {
                    Ok(v) => return (v.display(), false, v),
                    Err(e) => return (format!("<error: {}>", e), false, DbgVal::Unit),
                }
            }
        }
        (format!("<unresolved `{}`>", trim), false, DbgVal::Unit)
    }

    fn check_breakpoint_hit(
        &mut self,
        src_path: &str,
        line: usize,
        logs: &mut Vec<String>,
    ) -> Result<bool, String> {
        let np = norm_path(src_path);
        let entry_np = norm_path(&self.program.entry_path);
        let mut matched = None;
        for key in [np, entry_np] {
            if let Some(bps) = self.breakpoints.get_mut(&key) {
                for (idx, bp) in bps.iter_mut().enumerate() {
                    if bp.line == line {
                        bp.hits += 1;
                        matched = Some((
                            key.clone(),
                            idx,
                            bp.condition.clone(),
                            bp.hit_condition.clone(),
                            bp.log_message.clone(),
                            bp.hits,
                        ));
                        break;
                    }
                }
            }
            if matched.is_some() {
                break;
            }
        }
        let Some((_k, _i, cond, hit_cond, log_msg, hits)) = matched else {
            return Ok(false);
        };
        if let Some(hc) = hit_cond {
            if !eval_hit_condition(&hc, hits) {
                return Ok(false);
            }
        }
        if let Some(c) = cond {
            let (_, _, val) = self.evaluate_text(&c, None);
            if !val.truthy() {
                return Ok(false);
            }
        }
        if let Some(msg) = log_msg {
            let rendered = self.interpolate_logpoint(&msg);
            logs.push(rendered);
            return Ok(false);
        }
        Ok(true)
    }

    fn interpolate_logpoint(&mut self, tmpl: &str) -> String {
        let mut out = String::new();
        let mut rest = tmpl;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            if let Some(close_rel) = rest[open + 1..].find('}') {
                let expr_s = &rest[open + 1..open + 1 + close_rel];
                let (val_s, _, _) = self.evaluate_text(expr_s, None);
                out.push_str(&val_s);
                rest = &rest[open + 1 + close_rel + 1..];
            } else {
                out.push_str(&rest[open..]);
                return out;
            }
        }
        out.push_str(rest);
        out
    }

    fn advance_cursors_to_next(&mut self, fidx: usize) -> Result<Option<usize>, String> {
        loop {
            let popped_cursor = {
                let fr = &mut self.stack[fidx];
                if fr.cursors.is_empty() {
                    return Ok(None);
                }
                let top_idx = fr.cursors.len() - 1;
                let pc = fr.cursors[top_idx].pc;
                if pc < fr.cursors[top_idx].stmts.len() {
                    return Ok(Some(stmt_line(&fr.cursors[top_idx].stmts[pc])));
                }
                fr.cursors.pop()
            };
            if let Some(done_cur) = popped_cursor {
                if let CursorKind::Loop(mut lp) = done_cur.kind {
                    if let Some(elems) = &lp.list_elems {
                        lp.cur_idx += 1;
                        if lp.cur_idx < elems.len() {
                            let val = elems[lp.cur_idx].clone();
                            self.stack[fidx].vars.insert(
                                lp.var.clone(),
                                Binding {
                                    val,
                                    is_secret: false,
                                },
                            );
                            let stmts = done_cur.stmts;
                            self.stack[fidx].cursors.push(ExecCursor {
                                stmts,
                                pc: 0,
                                kind: CursorKind::Loop(lp),
                            });
                            continue;
                        }
                    } else if let Some(wcond) = &lp.while_cond {
                        let cond_val = self.eval_expr(wcond, fidx)?;
                        if cond_val.truthy() {
                            let stmts = done_cur.stmts;
                            self.stack[fidx].cursors.push(ExecCursor {
                                stmts,
                                pc: 0,
                                kind: CursorKind::Loop(lp),
                            });
                            continue;
                        }
                    } else {
                        lp.cur_idx += 1;
                        let more = if lp.inclusive {
                            lp.cur_idx <= lp.end_idx
                        } else {
                            lp.cur_idx < lp.end_idx
                        };
                        if more {
                            self.stack[fidx].vars.insert(
                                lp.var.clone(),
                                Binding {
                                    val: DbgVal::Int(lp.cur_idx as i64, None),
                                    is_secret: false,
                                },
                            );
                            let stmts = done_cur.stmts;
                            self.stack[fidx].cursors.push(ExecCursor {
                                stmts,
                                pc: 0,
                                kind: CursorKind::Loop(lp),
                            });
                            continue;
                        }
                    }
                }
            }
        }
    }

    fn step_one_internal(&mut self, logs: &mut Vec<String>) -> Result<Option<DbgVal>, String> {
        let fidx = self.stack.len().checked_sub(1).ok_or("empty call stack")?;
        let next_st = if self.advance_cursors_to_next(fidx)?.is_some() {
            let fr = &mut self.stack[fidx];
            let top_idx = fr.cursors.len() - 1;
            let pc = fr.cursors[top_idx].pc;
            let st = fr.cursors[top_idx].stmts[pc].clone();
            fr.cursors[top_idx].pc += 1;
            Some(st)
        } else {
            None
        };

        let Some(st) = next_st else {
            let ret = self.stack.pop().and_then(|f| f.ret_val).unwrap_or(DbgVal::Unit);
            return Ok(Some(ret));
        };

        self.stack[fidx].line = stmt_line(&st);
        match st {
            Stmt::Let {
                mutable: _,
                is_secret,
                name,
                value,
                ..
            } => {
                let sec = is_secret || expr_references_secret(&value, self.stack.get(fidx));
                let val = self.eval_expr(&value, fidx)?;
                self.stack[fidx].vars.insert(
                    name,
                    Binding {
                        val,
                        is_secret: sec,
                    },
                );
            }
            Stmt::Assign { target, value, .. } => {
                let sec = expr_references_secret(&value, self.stack.get(fidx));
                let val = self.eval_expr(&value, fidx)?;
                if let ExprKind::Ident(nm) = target.kind {
                    if let Some(b) = self.stack[fidx].vars.get_mut(&nm) {
                        b.val = val;
                        b.is_secret |= sec;
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                let val = self.eval_expr(&value, fidx)?;
                let is_sec = expr_references_secret(&value, self.stack.get(fidx));
                if let ExprKind::Ident(dest) = target.kind {
                    if dest == "console" {
                        let out = if is_sec && !self.allow_secrets {
                            "<REDACTED: secret>".to_string()
                        } else {
                            val.display()
                        };
                        logs.push(format!("[console] {}", out));
                    }
                }
            }
            Stmt::Return { value, .. } => {
                let rv = match value {
                    Some(ex) => self.eval_expr(&ex, fidx)?,
                    None => DbgVal::Unit,
                };
                // Run any queued always cleanup cursors before exiting frame
                let cleanups: Vec<ExecCursor> = self.stack[fidx]
                    .cursors
                    .iter()
                    .filter(|c| matches!(c.kind, CursorKind::CleanupAlways))
                    .cloned()
                    .collect();
                self.stack[fidx].ret_val = Some(rv);
                if cleanups.is_empty() {
                    let ret = self.stack.pop().and_then(|f| f.ret_val).unwrap_or(DbgVal::Unit);
                    return Ok(Some(ret));
                } else {
                    self.stack[fidx].cursors = cleanups;
                }
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                if self.eval_expr(&cond, fidx)?.truthy() {
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: then_block.stmts,
                        pc: 0,
                        kind: CursorKind::Plain,
                    });
                } else if let Some(eb) = else_block {
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: eb.stmts,
                        pc: 0,
                        kind: CursorKind::Plain,
                    });
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                let sec = expr_references_secret(&expr, self.stack.get(fidx));
                let val = self.eval_expr(&expr, fidx)?;
                if let DbgVal::OptSome(inner) | DbgVal::ResOk(inner) = val {
                    self.stack[fidx].vars.insert(
                        name,
                        Binding {
                            val: *inner,
                            is_secret: sec,
                        },
                    );
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: then_block.stmts,
                        pc: 0,
                        kind: CursorKind::Plain,
                    });
                } else if let Some(eb) = else_block {
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: eb.stmts,
                        pc: 0,
                        kind: CursorKind::Plain,
                    });
                }
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let sv = match self.eval_expr(&start, fidx)? {
                    DbgVal::Int(n, _) => n.max(0) as usize,
                    _ => 0,
                };
                let ev = match self.eval_expr(&end, fidx)? {
                    DbgVal::Int(n, _) => n.max(0) as usize,
                    _ => 0,
                };
                let more = if inclusive { sv <= ev } else { sv < ev };
                if more {
                    self.stack[fidx].vars.insert(
                        var.clone(),
                        Binding {
                            val: DbgVal::Int(sv as i64, None),
                            is_secret: false,
                        },
                    );
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: body.stmts,
                        pc: 0,
                        kind: CursorKind::Loop(Box::new(LoopFrame {
                            var,
                            cur_idx: sv,
                            end_idx: ev,
                            inclusive,
                            list_elems: None,
                            while_cond: None,
                        })),
                    });
                }
            }
            Stmt::ForEach {
                var, iter, body, ..
            } => {
                if let DbgVal::List(elems) = self.eval_expr(&iter, fidx)? {
                    if let Some(first) = elems.first() {
                        self.stack[fidx].vars.insert(
                            var.clone(),
                            Binding {
                                val: first.clone(),
                                is_secret: false,
                            },
                        );
                        self.stack[fidx].cursors.push(ExecCursor {
                            stmts: body.stmts,
                            pc: 0,
                            kind: CursorKind::Loop(Box::new(LoopFrame {
                                var,
                                cur_idx: 0,
                                end_idx: elems.len(),
                                inclusive: false,
                                list_elems: Some(elems),
                                while_cond: None,
                            })),
                        });
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                if self.eval_expr(&cond, fidx)?.truthy() {
                    self.stack[fidx].cursors.push(ExecCursor {
                        stmts: body.stmts,
                        pc: 0,
                        kind: CursorKind::Loop(Box::new(LoopFrame {
                            var: String::new(),
                            cur_idx: 0,
                            end_idx: 0,
                            inclusive: false,
                            list_elems: None,
                            while_cond: Some(cond),
                        })),
                    });
                }
            }
            Stmt::Break { .. } => {
                while let Some(c) = self.stack[fidx].cursors.pop() {
                    if matches!(c.kind, CursorKind::Loop(_)) {
                        break;
                    }
                }
            }
            Stmt::Continue { .. } => {
                while let Some(top) = self.stack[fidx].cursors.last_mut() {
                    if matches!(top.kind, CursorKind::Loop(_)) {
                        top.pc = top.stmts.len();
                        break;
                    }
                    self.stack[fidx].cursors.pop();
                }
            }
            Stmt::Cleanup { kind, body, .. } => {
                if matches!(kind, CleanupKind::Always) {
                    self.stack[fidx].cursors.insert(
                        0,
                        ExecCursor {
                            stmts: body.stmts,
                            pc: 0,
                            kind: CursorKind::CleanupAlways,
                        },
                    );
                }
            }
            Stmt::Structured { body, .. } | Stmt::Block(body) => {
                self.stack[fidx].cursors.push(ExecCursor {
                    stmts: body.stmts,
                    pc: 0,
                    kind: CursorKind::Plain,
                });
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(&expr, fidx)?;
            }
        }
        Ok(None)
    }

    fn run_command(&mut self, cmd: &str, logs: &mut Vec<String>) -> EvalFlow {
        let start_depth = self.stack.len();
        let start_line = self.stack.last().map(|f| (f.source_path.clone(), f.line));
        let mut first_iter = true;

        loop {
            if self.stack.is_empty() || self.steps_budget == 0 {
                return EvalFlow::Terminated;
            }
            self.steps_budget -= 1;

            if !first_iter {
                let top_info = self.stack.last().map(|top| {
                    let fn_short = top
                        .name
                        .split("::")
                        .nth(1)
                        .unwrap_or(&top.name)
                        .to_string();
                    (top.source_path.clone(), top.line, fn_short)
                });
                if let Some((cur_path, cur_line, fn_short)) = top_info {
                    if let Ok(true) = self.check_breakpoint_hit(&cur_path, cur_line, logs) {
                        return EvalFlow::BreakpointHit;
                    }
                    if self.func_breakpoints.contains(&fn_short)
                        && self.stack.len() > start_depth
                    {
                        return EvalFlow::BreakpointHit;
                    }
                }
            }

            if !first_iter {
                match cmd {
                    "next" => {
                        let cur_pos = self.stack.last().map(|f| (f.source_path.clone(), f.line));
                        if self.stack.len() <= start_depth && cur_pos != start_line {
                            return EvalFlow::StepPaused;
                        }
                    }
                    "stepIn" => {
                        let cur_pos = self.stack.last().map(|f| (f.source_path.clone(), f.line));
                        if cur_pos != start_line || self.stack.len() != start_depth {
                            return EvalFlow::StepPaused;
                        }
                    }
                    "stepOut" if self.stack.len() < start_depth => {
                        return EvalFlow::StepPaused;
                    }
                    _ => {}
                }
            }
            first_iter = false;

            match self.step_one_internal(logs) {
                Ok(_) => {
                    if self.stack.is_empty() {
                        return EvalFlow::Terminated;
                    }
                    let top_idx = self.stack.len() - 1;
                    match self.advance_cursors_to_next(top_idx) {
                        Ok(Some(nl)) => self.stack[top_idx].line = nl,
                        Ok(None) => {}
                        Err(trap) => {
                            self.last_exception = Some(trap.clone());
                            if self.break_on_traps {
                                return EvalFlow::Exception(trap);
                            }
                            return EvalFlow::Terminated;
                        }
                    }
                }
                Err(trap) => {
                    if let Some(pause_flow) = self.pending_pause.take() {
                        return pause_flow;
                    }
                    self.last_exception = Some(trap.clone());
                    if self.break_on_traps {
                        return EvalFlow::Exception(trap);
                    }
                    return EvalFlow::Terminated;
                }
            }
        }
    }
}

fn eval_binary_val(
    op: BinaryOp,
    l: DbgVal,
    r: DbgVal,
    line: usize,
) -> Result<DbgVal, String> {
    match (l, r) {
        (DbgVal::Int(a, u), DbgVal::Int(b, _)) => match op {
            BinaryOp::Add => a
                .checked_add(b)
                .map(|v| DbgVal::Int(v, u))
                .ok_or_else(|| format!("signed integer overflow in `+` at line {}", line)),
            BinaryOp::Sub => a
                .checked_sub(b)
                .map(|v| DbgVal::Int(v, u))
                .ok_or_else(|| format!("signed integer overflow in `-` at line {}", line)),
            BinaryOp::Mul => a
                .checked_mul(b)
                .map(|v| DbgVal::Int(v, u))
                .ok_or_else(|| format!("signed integer overflow in `*` at line {}", line)),
            BinaryOp::Div => {
                if b == 0 {
                    return Err(format!("division by zero at line {}", line));
                }
                a.checked_div(b)
                    .map(|v| DbgVal::Int(v, u))
                    .ok_or_else(|| format!("signed integer overflow in `/` at line {}", line))
            }
            BinaryOp::Mod => {
                if b == 0 {
                    return Err(format!("modulo by zero at line {}", line));
                }
                Ok(DbgVal::Int(a.wrapping_rem(b), u))
            }
            BinaryOp::Eq => Ok(DbgVal::Bool(a == b)),
            BinaryOp::Ne => Ok(DbgVal::Bool(a != b)),
            BinaryOp::Lt => Ok(DbgVal::Bool(a < b)),
            BinaryOp::Le => Ok(DbgVal::Bool(a <= b)),
            BinaryOp::Gt => Ok(DbgVal::Bool(a > b)),
            BinaryOp::Ge => Ok(DbgVal::Bool(a >= b)),
            _ => Ok(DbgVal::Bool(false)),
        },
        (DbgVal::Float(a, u), DbgVal::Float(b, _)) => match op {
            BinaryOp::Add => Ok(DbgVal::Float(a + b, u)),
            BinaryOp::Sub => Ok(DbgVal::Float(a - b, u)),
            BinaryOp::Mul => Ok(DbgVal::Float(a * b, u)),
            BinaryOp::Div => {
                if b == 0.0 {
                    return Err(format!("float division by zero at line {}", line));
                }
                Ok(DbgVal::Float(a / b, u))
            }
            BinaryOp::Eq => Ok(DbgVal::Bool((a - b).abs() < f64::EPSILON)),
            BinaryOp::Ne => Ok(DbgVal::Bool((a - b).abs() >= f64::EPSILON)),
            BinaryOp::Lt => Ok(DbgVal::Bool(a < b)),
            BinaryOp::Le => Ok(DbgVal::Bool(a <= b)),
            BinaryOp::Gt => Ok(DbgVal::Bool(a > b)),
            BinaryOp::Ge => Ok(DbgVal::Bool(a >= b)),
            _ => Ok(DbgVal::Bool(false)),
        },
        (DbgVal::Bool(a), DbgVal::Bool(b)) => match op {
            BinaryOp::And => Ok(DbgVal::Bool(a && b)),
            BinaryOp::Or => Ok(DbgVal::Bool(a || b)),
            BinaryOp::Eq => Ok(DbgVal::Bool(a == b)),
            BinaryOp::Ne => Ok(DbgVal::Bool(a != b)),
            _ => Ok(DbgVal::Bool(false)),
        },
        (DbgVal::Str(a), DbgVal::Str(b)) => match op {
            BinaryOp::Eq => Ok(DbgVal::Bool(a == b)),
            BinaryOp::Ne => Ok(DbgVal::Bool(a != b)),
            _ => Ok(DbgVal::Bool(false)),
        },
        _ => Ok(DbgVal::Opaque("<binary>".to_string())),
    }
}

fn eval_hit_condition(spec: &str, hits: u64) -> bool {
    let t = spec.trim();
    if let Some(n) = t.strip_prefix(">=").and_then(|s| s.trim().parse::<u64>().ok()) {
        hits >= n
    } else if let Some(n) = t.strip_prefix('>').and_then(|s| s.trim().parse::<u64>().ok()) {
        hits > n
    } else if let Some(n) = t.strip_prefix("==").and_then(|s| s.trim().parse::<u64>().ok()) {
        hits == n
    } else if let Some(n) = t.strip_prefix('%').and_then(|s| s.trim().parse::<u64>().ok()) {
        n > 0 && hits.is_multiple_of(n)
    } else if let Ok(n) = t.parse::<u64>() {
        hits == n
    } else {
        true
    }
}

fn expr_references_secret(expr: &Expr, frame: Option<&LiveFrame>) -> bool {
    match &expr.kind {
        ExprKind::Secret(_) => true,
        ExprKind::Ident(nm) => frame
            .and_then(|f| f.vars.get(nm))
            .is_some_and(|b| b.is_secret),
        ExprKind::Binary { left, right, .. } => {
            expr_references_secret(left, frame) || expr_references_secret(right, frame)
        }
        ExprKind::Unary { expr: i, .. }
        | ExprKind::Paren(i)
        | ExprKind::Ownership { expr: i, .. }
        | ExprKind::Member { target: i, .. }
        | ExprKind::OptionalChain { target: i, .. } => expr_references_secret(i, frame),
        ExprKind::Index { target, index } => {
            expr_references_secret(target, frame) || expr_references_secret(index, frame)
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_references_secret(cond, frame)
                || expr_references_secret(then_expr, frame)
                || expr_references_secret(else_expr, frame)
        }
        ExprKind::Latest { expr: a, fallback: b }
        | ExprKind::Coalesce { opt: a, fallback: b }
        | ExprKind::OrFail { expr: a, err: b } => {
            expr_references_secret(a, frame) || expr_references_secret(b, frame)
        }
        ExprKind::List(items) => items.iter().any(|it| expr_references_secret(it, frame)),
        ExprKind::RecordLit { fields, .. } => {
            fields.iter().any(|(_, v)| expr_references_secret(v, frame))
        }
        ExprKind::Match { subject, arms } => {
            expr_references_secret(subject, frame)
                || arms.iter().any(|a| expr_references_secret(&a.body, frame))
        }
        ExprKind::Call { callee, args } => {
            expr_references_secret(callee, frame)
                || args.iter().any(|a| expr_references_secret(&a.value, frame))
        }
        ExprKind::Block(b) | ExprKind::Closure { body: b, .. } => b.stmts.iter().any(|s| match s {
            Stmt::Let { is_secret, value, .. } => *is_secret || expr_references_secret(value, frame),
            Stmt::Assign { target, value, .. } => {
                expr_references_secret(target, frame) || expr_references_secret(value, frame)
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                expr_references_secret(v, frame)
            }
            _ => false,
        }),
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::Bool(_)
        | ExprKind::String(_)
        | ExprKind::LeadingDot(_) => false,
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
        let Ok((errs, loaded)) = load_debug_program(&path) else {
            return ExitCode::FAILURE;
        };
        let masked_secrets: usize = loaded
            .frames_info
            .iter()
            .flat_map(|f| &f.vars)
            .filter(|v| v.is_secret && !allow_secrets)
            .count();
        if diag_json {
            println!(
                "{{\"tool\":\"mulk\",\"command\":\"debug\",\"adapter\":\"MulkDbg\",\"ok\":{},\"file\":{},\"frames\":{},\"masked_secrets\":{}}}",
                errs == 0,
                serde_quote(&path),
                loaded.frames_info.len(),
                masked_secrets
            );
        } else {
            println!(
                "MulkDbg ready for `{}`: {} frame(s), {} secret variable(s) auto-masked",
                path,
                loaded.frames_info.len(),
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
    let mut launch_mode = "run".to_string();
    let mut test_filter: Option<String> = None;
    let mut stop_on_entry = true;
    let mut vm: Option<VmSession> = None;

    if let Some(p) = &program_path {
        if let Ok((_, loaded)) = load_debug_program(p) {
            vm = Some(VmSession::new(loaded, &launch_mode, test_filter.as_deref(), allow_secrets));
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
                    r#"{"supportsConfigurationDoneRequest":true,"supportsFunctionBreakpoints":true,"supportsConditionalBreakpoints":true,"supportsHitConditionalBreakpoints":true,"supportsLogPoints":true,"supportsEvaluateForHovers":true,"supportsSetVariable":true,"supportsExceptionInfoRequest":true,"supportsTerminateRequest":true,"supportsRestartRequest":true,"exceptionBreakpointFilters":[{"filter":"traps","label":"Runtime Traps (overflow, div-zero, OOB, contracts)","default":true},{"filter":"all","label":"All Errors & Panics","default":false}]}"#,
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
                if msg.contains("\"stopOnEntry\":false") {
                    stop_on_entry = false;
                } else if msg.contains("\"stopOnEntry\":true") {
                    stop_on_entry = true;
                }
                if let Some(m) = extract_json_str(&msg, "mode") {
                    launch_mode = m;
                }
                test_filter = extract_json_str(&msg, "testFilter");
                if let Some(p) = &program_path {
                    match load_debug_program(p) {
                        Ok((_, loaded)) => {
                            let existing_bps = vm.as_ref().map(|v| v.breakpoints.clone()).unwrap_or_default();
                            let existing_fbps = vm.as_ref().map(|v| v.func_breakpoints.clone()).unwrap_or_default();
                            let mut session = VmSession::new(
                                loaded,
                                &launch_mode,
                                test_filter.as_deref(),
                                allow_secrets,
                            );
                            session.breakpoints = existing_bps;
                            session.func_breakpoints = existing_fbps;
                            vm = Some(session);
                            send_dap_resp(writer, &mut seq, req_seq, "launch", true, "{}")?;
                        }
                        Err(err) => {
                            send_dap_resp(
                                writer,
                                &mut seq,
                                req_seq,
                                "launch",
                                false,
                                &format!("{{\"error\":{}}}", serde_quote(&err)),
                            )?;
                        }
                    }
                } else {
                    send_dap_resp(writer, &mut seq, req_seq, "launch", true, "{}")?;
                }
            }
            "setBreakpoints" => {
                let raw_src = extract_json_str(&msg, "path")
                    .filter(|s| !s.is_empty())
                    .or_else(|| program_path.clone())
                    .unwrap_or_else(|| "main.mlk".to_string());
                let key_path = norm_path(&raw_src);
                let specs = parse_breakpoint_specs(&msg);
                let mut verified_json = Vec::with_capacity(specs.len());
                for s in &specs {
                    verified_json.push(format!("{{\"verified\":true,\"line\":{}}}", s.line));
                }
                if let Some(session) = vm.as_mut() {
                    session.breakpoints.insert(key_path, specs);
                }
                let body = format!("{{\"breakpoints\":[{}]}}", verified_json.join(","));
                send_dap_resp(writer, &mut seq, req_seq, "setBreakpoints", true, &body)?;
            }
            "setFunctionBreakpoints" => {
                let mut fbps = HashSet::new();
                let mut ver = Vec::new();
                for part in msg.split("\"name\"") {
                    if let Some(after) = part.strip_prefix(':') {
                        if let Some(after_q) = after.trim_start().strip_prefix('"') {
                            if let Some(end) = after_q.find('"') {
                                let nm = after_q[..end].to_string();
                                fbps.insert(nm);
                                ver.push("{\"verified\":true}".to_string());
                            }
                        }
                    }
                }
                if let Some(session) = vm.as_mut() {
                    session.func_breakpoints = fbps;
                }
                send_dap_resp(
                    writer,
                    &mut seq,
                    req_seq,
                    "setFunctionBreakpoints",
                    true,
                    &format!("{{\"breakpoints\":[{}]}}", ver.join(",")),
                )?;
            }
            "setExceptionBreakpoints" => {
                if let Some(session) = vm.as_mut() {
                    session.break_on_traps =
                        msg.contains("\"traps\"") || msg.contains("\"all\"");
                }
                send_dap_resp(writer, &mut seq, req_seq, "setExceptionBreakpoints", true, "{}")?;
            }
            "configurationDone" => {
                send_dap_resp(writer, &mut seq, req_seq, "configurationDone", true, "{}")?;
                if stop_on_entry {
                    send_dap_event(
                        writer,
                        &mut seq,
                        "stopped",
                        r#"{"reason":"entry","threadId":1,"allThreadsStopped":true}"#,
                    )?;
                }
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
                let body = if let Some(session) = &vm {
                    let mut sf_json = Vec::new();
                    for fr in session.stack.iter().rev() {
                        sf_json.push(format!(
                            "{{\"id\":{},\"name\":{},\"source\":{{\"path\":{}}},\"line\":{},\"column\":1}}",
                            fr.id,
                            serde_quote(&fr.name),
                            serde_quote(&fr.source_path),
                            fr.line
                        ));
                    }
                    if sf_json.is_empty() {
                        let fallback_p = program_path.as_deref().unwrap_or("main.mlk");
                        sf_json.push(format!(
                            "{{\"id\":1,\"name\":\"task::main\",\"source\":{{\"path\":{}}},\"line\":1,\"column\":1}}",
                            serde_quote(fallback_p)
                        ));
                    }
                    format!(
                        "{{\"stackFrames\":[{}],\"totalFrames\":{}}}",
                        sf_json.join(","),
                        sf_json.len()
                    )
                } else {
                    let fallback_p = program_path.as_deref().unwrap_or("main.mlk");
                    format!(
                        "{{\"stackFrames\":[{{\"id\":1,\"name\":\"task::main\",\"source\":{{\"path\":{}}},\"line\":1,\"column\":1}}],\"totalFrames\":1}}",
                        serde_quote(fallback_p)
                    )
                };
                send_dap_resp(writer, &mut seq, req_seq, "stackTrace", true, &body)?;
            }
            "scopes" => {
                let frame_id = extract_json_num(&msg, "frameId").unwrap_or(1) as usize;
                let locals_ref = 1000 + frame_id;
                let sec_ref = 2000 + frame_id;
                let body = format!(
                    "{{\"scopes\":[{{\"name\":\"Locals\",\"variablesReference\":{},\"expensive\":false}},{{\"name\":\"Security & Capabilities\",\"variablesReference\":{},\"expensive\":false}}]}}",
                    locals_ref, sec_ref
                );
                send_dap_resp(writer, &mut seq, req_seq, "scopes", true, &body)?;
            }
            "variables" => {
                let vref = extract_json_num(&msg, "variablesReference").unwrap_or(1001) as usize;
                let mut vars_json = Vec::new();
                if let Some(session) = vm.as_mut() {
                    if vref >= 10_000 {
                        if let Some((_, val, is_sec)) = session.var_handles.get(&vref).cloned() {
                            for (ck, cv) in val.children() {
                                let child_ref = session.alloc_var_handle(ck.clone(), cv.clone(), is_sec);
                                let disp = session.format_val(&cv, is_sec);
                                let ty_lbl = if is_sec && !session.allow_secrets {
                                    "secret".to_string()
                                } else {
                                    cv.type_label()
                                };
                                vars_json.push(format!(
                                    "{{\"name\":{},\"value\":{},\"type\":{},\"variablesReference\":{}}}",
                                    serde_quote(&ck),
                                    serde_quote(&disp),
                                    serde_quote(&ty_lbl),
                                    child_ref
                                ));
                            }
                        }
                    } else if (2000..3000).contains(&vref) {
                        let fid = vref - 2000;
                        let fr_opt = session
                            .stack
                            .iter()
                            .find(|f| f.id == fid)
                            .or_else(|| session.stack.last())
                            .cloned();
                        if let Some(fr) = fr_opt {
                            vars_json.push(format!(
                                "{{\"name\":\"memory\",\"value\":{},\"type\":\"policy\",\"variablesReference\":0}}",
                                serde_quote(&fr.memory)
                            ));
                            vars_json.push(format!(
                                "{{\"name\":\"allow\",\"value\":{},\"type\":\"capabilities\",\"variablesReference\":0}}",
                                serde_quote(&format!("[{}]", fr.allow.join(", ")))
                            ));
                            vars_json.push(format!(
                                "{{\"name\":\"allowSecrets\",\"value\":{},\"type\":\"bool\",\"variablesReference\":0}}",
                                serde_quote(if session.allow_secrets { "true" } else { "false (zero-trust redacted)" })
                            ));
                        }
                    } else {
                        // Locals scope (`1000 + fid` or legacy `1`)
                        let fid = if vref >= 1000 { vref - 1000 } else { 1 };
                        let fr_opt = session
                            .stack
                            .iter()
                            .find(|f| f.id == fid)
                            .or_else(|| session.stack.last())
                            .cloned();
                        if let Some(fr) = fr_opt {
                            let mut seen = HashSet::new();
                            let entries: Vec<(String, Binding)> =
                                fr.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                            for (nm, b) in entries {
                                seen.insert(nm.clone());
                                let child_ref =
                                    session.alloc_var_handle(nm.clone(), b.val.clone(), b.is_secret);
                                let disp = session.format_val(&b.val, b.is_secret);
                                let ty_s = if b.is_secret {
                                    "secret".to_string()
                                } else {
                                    b.val.type_label()
                                };
                                vars_json.push(format!(
                                    "{{\"name\":{},\"value\":{},\"type\":{},\"variablesReference\":{}}}",
                                    serde_quote(&nm),
                                    serde_quote(&disp),
                                    serde_quote(&ty_s),
                                    child_ref
                                ));
                            }
                            for dv in &fr.declared_vars {
                                if seen.insert(dv.name.clone()) {
                                    let val_str = if dv.is_secret && !session.allow_secrets {
                                        "<REDACTED: secret>"
                                    } else {
                                        "<pending initialization>"
                                    };
                                    vars_json.push(format!(
                                        "{{\"name\":{},\"value\":{},\"type\":{},\"variablesReference\":0}}",
                                        serde_quote(&dv.name),
                                        serde_quote(val_str),
                                        serde_quote(if dv.is_secret { "secret" } else { &dv.ty })
                                    ));
                                }
                            }
                        } else {
                            for f in &session.program.frames_info {
                                for v in &f.vars {
                                    let val_str = if v.is_secret && !session.allow_secrets {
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
                        }
                    }
                }
                let body = format!("{{\"variables\":[{}]}}", vars_json.join(","));
                send_dap_resp(writer, &mut seq, req_seq, "variables", true, &body)?;
            }
            "setVariable" => {
                let vname = extract_json_str(&msg, "name").unwrap_or_default();
                let new_raw = extract_json_str(&msg, "value").unwrap_or_default();
                let mut ok = false;
                let mut resp_val = String::new();
                if let Some(session) = vm.as_mut() {
                    let (_, is_redacted, parsed_v) = session.evaluate_text(&new_raw, None);
                    if !is_redacted && !matches!(parsed_v, DbgVal::Unit) {
                        if let Some(fr) = session.stack.last_mut() {
                            if let Some(b) = fr.vars.get_mut(&vname) {
                                if !b.is_secret {
                                    b.val = parsed_v.clone();
                                    resp_val = parsed_v.display();
                                    ok = true;
                                }
                            }
                        }
                    }
                }
                let body = format!("{{\"value\":{},\"variablesReference\":0}}", serde_quote(&resp_val));
                send_dap_resp(writer, &mut seq, req_seq, "setVariable", ok, &body)?;
            }
            "evaluate" => {
                let expr_name = extract_json_str(&msg, "expression").unwrap_or_default();
                let frame_id = extract_json_num(&msg, "frameId").map(|n| n as usize);
                let body = if let Some(session) = vm.as_mut() {
                    let (res_s, redacted, val) = session.evaluate_text(&expr_name, frame_id);
                    let child_ref = if redacted {
                        0
                    } else {
                        session.alloc_var_handle(expr_name, val, false)
                    };
                    format!(
                        "{{\"result\":{},\"variablesReference\":{}}}",
                        serde_quote(&res_s),
                        child_ref
                    )
                } else {
                    format!(
                        "{{\"result\":{},\"variablesReference\":0}}",
                        serde_quote(&format!("<unresolved `{}`>", expr_name))
                    )
                };
                send_dap_resp(writer, &mut seq, req_seq, "evaluate", true, &body)?;
            }
            "exceptionInfo" => {
                let msg_s = vm
                    .as_ref()
                    .and_then(|s| s.last_exception.as_deref())
                    .unwrap_or("runtime trap");
                let body = format!(
                    "{{\"exceptionId\":\"MULK_TRAP\",\"description\":{},\"breakMode\":\"always\"}}",
                    serde_quote(msg_s)
                );
                send_dap_resp(writer, &mut seq, req_seq, "exceptionInfo", true, &body)?;
            }
            "continue" | "next" | "stepIn" | "stepOut" => {
                send_dap_resp(writer, &mut seq, req_seq, &cmd, true, "{}")?;
                if let Some(session) = vm.as_mut() {
                    session.clear_var_handles();
                    let mut logs = Vec::new();
                    let flow = session.run_command(&cmd, &mut logs);
                    for l in logs {
                        let ev_body = format!(
                            "{{\"category\":\"stdout\",\"output\":{}}}",
                            serde_quote(&format!("{}\n", l))
                        );
                        send_dap_event(writer, &mut seq, "output", &ev_body)?;
                    }
                    match flow {
                        EvalFlow::BreakpointHit => {
                            send_dap_event(
                                writer,
                                &mut seq,
                                "stopped",
                                r#"{"reason":"breakpoint","threadId":1,"allThreadsStopped":true}"#,
                            )?;
                        }
                        EvalFlow::StepPaused => {
                            send_dap_event(
                                writer,
                                &mut seq,
                                "stopped",
                                r#"{"reason":"step","threadId":1,"allThreadsStopped":true}"#,
                            )?;
                        }
                        EvalFlow::Exception(trap) => {
                            let stop_body = format!(
                                "{{\"reason\":\"exception\",\"description\":{},\"text\":{},\"threadId\":1,\"allThreadsStopped\":true}}",
                                serde_quote(&trap),
                                serde_quote(&trap)
                            );
                            send_dap_event(writer, &mut seq, "stopped", &stop_body)?;
                        }
                        EvalFlow::Terminated => {
                            if cmd == "continue" && !launch_mode.eq_ignore_ascii_case("test") {
                                if let Some(p) = &program_path {
                                    if let Ok(bin) = crate::build_native_debug(
                                        p,
                                        Some(".mulk-cache/mulk_dbg_target"),
                                    ) {
                                        if let Ok(out) = std::process::Command::new(&bin).output() {
                                            let stdout_s = String::from_utf8_lossy(&out.stdout);
                                            if !stdout_s.trim().is_empty() {
                                                let mut secret_names: Vec<&str> = Vec::new();
                                                for fr in &session.program.frames_info {
                                                    for v in &fr.vars {
                                                        if v.is_secret {
                                                            secret_names.push(v.name.as_str());
                                                        }
                                                    }
                                                }
                                                let redacted = if !allow_secrets
                                                    && !secret_names.is_empty()
                                                    && stdout_s.lines().any(|l| {
                                                        secret_names.iter().any(|s| l.contains(s))
                                                    }) {
                                                    "<REDACTED: secret output>\n".to_string()
                                                } else {
                                                    stdout_s.into_owned()
                                                };
                                                let ev_body = format!(
                                                    "{{\"category\":\"stdout\",\"output\":{}}}",
                                                    serde_quote(&redacted)
                                                );
                                                send_dap_event(writer, &mut seq, "output", &ev_body)?;
                                            }
                                        }
                                    }
                                }
                            }
                            send_dap_event(writer, &mut seq, "terminated", "{}")?;
                        }
                    }
                } else {
                    send_dap_event(writer, &mut seq, "terminated", "{}")?;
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

fn parse_breakpoint_specs(msg: &str) -> Vec<SourceBreakpointSpec> {
    let mut specs = Vec::new();
    let Some(bps_idx) = msg.find("\"breakpoints\"") else {
        return specs;
    };
    let tail = &msg[bps_idx..];
    let Some(arr_start) = tail.find('[') else {
        return specs;
    };
    let arr = &tail[arr_start + 1..];
    let mut depth = 0isize;
    let mut obj_start: Option<usize> = None;
    let mut in_str = false;
    let mut esc = false;
    for (idx, ch) in arr.char_indices() {
        if esc {
            esc = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    obj_start = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(st) = obj_start.take() {
                        let obj = &arr[st..=idx];
                        if let Some(ln) = extract_json_num(obj, "line") {
                            specs.push(SourceBreakpointSpec {
                                line: ln as usize,
                                condition: extract_json_str(obj, "condition").filter(|s| !s.is_empty()),
                                hit_condition: extract_json_str(obj, "hitCondition").filter(|s| !s.is_empty()),
                                log_message: extract_json_str(obj, "logMessage").filter(|s| !s.is_empty()),
                                hits: 0,
                            });
                        }
                    }
                }
            }
            ']' if depth == 0 => break,
            _ => {}
        }
    }
    specs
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
    let mut start = 0usize;
    while let Some(pos) = src[start..].find(&pat) {
        let after = start + pos + pat.len();
        let rest = src[after..].trim_start();
        if let Some(after_c) = rest.strip_prefix(':') {
            let val_s = after_c.trim_start();
            if let Some(after_q) = val_s.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = after_q.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => return Some(out),
                        '\\' => match chars.next()? {
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            '/' => out.push('/'),
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            other => out.push(other),
                        },
                        other => out.push(other),
                    }
                }
                return None;
            }
        }
        start = after;
    }
    None
}

fn extract_json_num(src: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\"", key);
    let mut start = 0usize;
    while let Some(pos) = src[start..].find(&pat) {
        let after = start + pos + pat.len();
        let rest = src[after..].trim_start();
        if let Some(after_c) = rest.strip_prefix(':') {
            let val_s = after_c.trim_start();
            let digits: String = val_s.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u64>() {
                return Some(n);
            }
        }
        start = after;
    }
    None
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
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn dap_msg(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
    }

    #[test]
    fn dap_real_stepping_runtime_vars_secret_redaction_and_breakpoints() {
        let dir = std::env::temp_dir().join(format!("mulk_dap_v07_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let prog = dir.join("app.mlk");
        let src = r#"module dbg.real
import hal.{console}

record Reading {
    sensorId: str
    temp: i64
}

func doubleTemp(t: i64) -> i64
    allow: []
{
    let doubled = t * 2
    return doubled
}

task main
    allow: [console]
{
    let secret apiKey = "sk-secret-999"
    let base = 21
    let r = Reading { sensorId: "S1", temp: doubleTemp(base) }
    for i in 0..<4 {
        let cur = i + 10
        send cur to console
    }
    send apiKey to console
}
"#;
        fs::write(&prog, src).unwrap();

        let init = r#"{"seq":1,"type":"request","command":"initialize","arguments":{"adapterID":"mulkdbg"}}"#;
        let launch = format!(
            "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":{}}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        // Line 23: `        let cur = i + 10` conditional bp when i == 2 + logpoint on line 24
        let set_bps = format!(
            "{{\"seq\":3,\"type\":\"request\",\"command\":\"setBreakpoints\",\"arguments\":{{\"source\":{{\"path\":{}}},\"breakpoints\":[{{\"line\":23,\"condition\":\"i == 2\"}},{{\"line\":24,\"logMessage\":\"log-cur={{cur}}\"}}]}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        let cfg_done = r#"{"seq":4,"type":"request","command":"configurationDone"}"#;
        let cont = r#"{"seq":5,"type":"request","command":"continue","arguments":{"threadId":1}}"#;
        let vars_locals = r#"{"seq":6,"type":"request","command":"variables","arguments":{"variablesReference":1001}}"#;
        let eval_r = r#"{"seq":7,"type":"request","command":"evaluate","arguments":{"expression":"r.temp","frameId":1}}"#;
        let eval_sec = r#"{"seq":8,"type":"request","command":"evaluate","arguments":{"expression":"apiKey","frameId":1}}"#;
        let next_st = r#"{"seq":9,"type":"request","command":"next","arguments":{"threadId":1}}"#;
        let disc = r#"{"seq":10,"type":"request","command":"disconnect"}"#;

        let input = [
            init, &launch, &set_bps, cfg_done, cont, vars_locals, eval_r, eval_sec, next_st, disc,
        ]
        .into_iter()
        .map(dap_msg)
        .collect::<String>();

        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_dap_server(&mut reader, &mut out, None, false).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("\"supportsConditionalBreakpoints\":true"), "resp={resp}");
        assert!(resp.contains("\"supportsLogPoints\":true"), "resp={resp}");
        assert!(resp.contains("\"reason\":\"breakpoint\""), "cond bp miss: {resp}");
        assert!(resp.contains("log-cur=10"), "logpoint miss: {resp}");
        assert!(resp.contains("\"name\":\"i\",\"value\":\"2\""), "loop var i==2 miss: {resp}");
        assert!(resp.contains("\"result\":\"42\""), "r.temp eval miss: {resp}");
        assert!(resp.contains("<REDACTED: secret>"), "secret redaction miss: {resp}");
        assert!(resp.contains("\"reason\":\"step\""), "next step miss: {resp}");
    }

    #[test]
    fn dap_catches_runtime_exception_trap_and_allow_secrets() {
        let dir = std::env::temp_dir().join(format!("mulk_dap_exc_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let prog = dir.join("trap.mlk");
        let src = r#"module dbg.trap
task main allow: [] {
    let secret tok = "top-secret-42"
    let denom = 0
    let bad = 10 / denom
}
"#;
        fs::write(&prog, src).unwrap();

        let init = r#"{"seq":1,"type":"request","command":"initialize","arguments":{}}"#;
        let launch = format!(
            "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":{},\"allowSecrets\":true}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        let exc_bp = r#"{"seq":3,"type":"request","command":"setExceptionBreakpoints","arguments":{"filters":["traps"]}}"#;
        let cont = r#"{"seq":4,"type":"request","command":"continue","arguments":{"threadId":1}}"#;
        let exc_info = r#"{"seq":5,"type":"request","command":"exceptionInfo","arguments":{"threadId":1}}"#;
        let vars = r#"{"seq":6,"type":"request","command":"variables","arguments":{"variablesReference":1001}}"#;
        let disc = r#"{"seq":7,"type":"request","command":"disconnect"}"#;

        let input = [init, &launch, exc_bp, cont, exc_info, vars, disc]
            .into_iter()
            .map(dap_msg)
            .collect::<String>();

        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_dap_server(&mut reader, &mut out, None, false).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let resp = String::from_utf8(out).unwrap();
        assert!(resp.contains("\"reason\":\"exception\""), "expected exception stop: {resp}");
        assert!(resp.contains("division by zero"), "expected div-zero exceptionInfo: {resp}");
        assert!(resp.contains("top-secret-42"), "expected allowSecrets=true to reveal value: {resp}");
    }

    #[test]
    fn dap_batch2_next_from_entry_binds_local_and_advances_line() {
        let dir = std::env::temp_dir().join(format!("mulk_dap_batch2_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let prog = dir.join("step_entry.mlk");
        let src = r#"module dbg.step_entry
task main
    allow: []
{
    let x = 10
    let y = x + 5
}
"#;
        fs::write(&prog, src).unwrap();

        let init = r#"{"seq":1,"type":"request","command":"initialize","arguments":{"adapterID":"mulkdbg"}}"#;
        let launch = format!(
            "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":{},\"stopOnEntry\":true}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        let cfg_done = r#"{"seq":3,"type":"request","command":"configurationDone"}"#;
        let next_1 = r#"{"seq":4,"type":"request","command":"next","arguments":{"threadId":1}}"#;
        let stack_1 = r#"{"seq":5,"type":"request","command":"stackTrace","arguments":{"threadId":1}}"#;
        let vars_1 = r#"{"seq":6,"type":"request","command":"variables","arguments":{"variablesReference":1001}}"#;
        let eval_x = r#"{"seq":7,"type":"request","command":"evaluate","arguments":{"expression":"x","frameId":1}}"#;
        let disc = r#"{"seq":8,"type":"request","command":"disconnect"}"#;

        let input = [init, &launch, cfg_done, next_1, stack_1, vars_1, eval_x, disc]
            .into_iter()
            .map(dap_msg)
            .collect::<String>();

        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_dap_server(&mut reader, &mut out, None, false).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let resp = String::from_utf8(out).unwrap();
        assert!(
            resp.contains("\"reason\":\"entry\""),
            "expected entry stop: {resp}"
        );
        assert!(
            resp.contains("\"reason\":\"step\""),
            "expected step stop: {resp}"
        );
        assert!(
            resp.contains("\"line\":6"),
            "expected stackTrace line to advance from line 5 to line 6 after next: {resp}"
        );
        assert!(
            resp.contains("\"name\":\"x\",\"value\":\"10\""),
            "expected x=10 live after single next from entry: {resp}"
        );
        assert!(
            resp.contains("\"result\":\"10\""),
            "expected evaluate(x) == 10: {resp}"
        );
    }

    #[test]
    fn dap_batch3_redacts_declassify_receiver_and_assign_taint() {
        let dir = std::env::temp_dir().join(format!("mulk_dap_batch3_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let prog = dir.join("secret_bypass.mlk");
        let src = r#"module dbg.secret_bypass
task main
    allow: []
{
    let secret apiKey = "super-secret-token"
    var copy = "public"
    copy = apiKey
    let plain = declassify(apiKey)
    let echoed = if true { apiKey } else { "nope" }
    let kept = plain
}
"#;
        fs::write(&prog, src).unwrap();

        let init = r#"{"seq":1,"type":"request","command":"initialize","arguments":{"adapterID":"mulkdbg"}}"#;
        let launch = format!(
            "{{\"seq\":2,\"type\":\"request\",\"command\":\"launch\",\"arguments\":{{\"program\":{},\"stopOnEntry\":true}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        let cfg_done = r#"{"seq":3,"type":"request","command":"configurationDone"}"#;
        let bp = format!(
            "{{\"seq\":4,\"type\":\"request\",\"command\":\"setBreakpoints\",\"arguments\":{{\"source\":{{\"path\":{}}},\"breakpoints\":[{{\"line\":10}}]}}}}",
            serde_quote(&prog.to_string_lossy())
        );
        let cont = r#"{"seq":5,"type":"request","command":"continue","arguments":{"threadId":1}}"#;
        let vars = r#"{"seq":6,"type":"request","command":"variables","arguments":{"variablesReference":1001}}"#;
        let eval_dec = r#"{"seq":7,"type":"request","command":"evaluate","arguments":{"expression":"declassify(apiKey)","frameId":1}}"#;
        let eval_recv = r#"{"seq":8,"type":"request","command":"evaluate","arguments":{"expression":"apiKey.asStr()","frameId":1}}"#;
        let disc = r#"{"seq":9,"type":"request","command":"disconnect"}"#;

        let input = [init, &launch, cfg_done, &bp, cont, vars, eval_dec, eval_recv, disc]
            .into_iter()
            .map(dap_msg)
            .collect::<String>();

        let mut reader = Cursor::new(input.into_bytes());
        let mut out = Vec::new();
        run_dap_server(&mut reader, &mut out, None, false).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let resp = String::from_utf8(out).unwrap();
        assert!(
            !resp.contains("super-secret-token"),
            "secret leaked in DAP output: {resp}"
        );
        assert!(
            resp.contains("<REDACTED: secret>"),
            "expected redacted placeholder in DAP output: {resp}"
        );
    }
}
