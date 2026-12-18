pub mod c_proto;
pub mod diag;
pub mod doc;
pub mod fmt;
pub mod span;

use std::fmt as std_fmt;

pub use c_proto::{
    extract_c_header_prototypes, extract_c_header_prototypes_with_typedefs,
    extract_local_c_includes, CProtoRetType,
};
pub use diag::{Diagnostic, Severity, format_diagnostics_human, format_diagnostics_json};
pub use doc::{
    doc_example_blocks, doc_sections, extract_module_docs, first_summary_line, format_type_expr,
    has_doc_section, ModuleDocs, DOC_SECTIONS,
};
pub use fmt::format_module;
pub use span::{SourceFile, Span};

pub const MULK_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub path: Option<ModuleDecl>,
    pub imports: Vec<ImportDecl>,
    pub items: Vec<Item>,
    pub span: Span,
    pub source_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDecl {
    pub path: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    pub path: Vec<String>,
    pub symbols: Vec<String>,
    pub c_header: Option<String>,
    pub wcet_ns: Option<u64>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Task(TaskDecl),
    Func(FuncDecl),
    Record(RecordDecl),
    Enum(EnumDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
    Test(TestDecl),
    Route(RouteDecl),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteDecl {
    pub method: String,
    pub path: String,
    pub durable: bool,
    pub idempotent: bool,
    pub receipt: Option<String>,
    pub expose: Vec<String>,
    pub crypto: Option<String>,
    pub allow: Option<Vec<String>>,
    pub within: Option<Expr>,
    pub auth: Option<Expr>,
    pub body_ty: Option<TypeExpr>,
    pub body_limit_bytes: Option<usize>,
    pub return_type: Option<TypeExpr>,
    pub throws: Option<TypeExpr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestDecl {
    pub name: String,
    pub allow: Option<Vec<String>>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub methods: Vec<TraitMethodSig>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitMethodSig {
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub throws: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImplDecl {
    pub trait_name: Option<String>,
    pub type_params: Vec<String>,
    pub target: TypeExpr,
    pub methods: Vec<FuncDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskDecl {
    pub name: String,
    pub every: Option<Expr>,
    pub within: Option<Expr>,
    pub memory: Option<String>,
    pub allow: Option<Vec<String>>,
    pub system_admin: bool,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub throws: Option<TypeExpr>,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuncDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub trait_bounds: Vec<(String, String)>,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub throws: Option<TypeExpr>,
    pub allow: Option<Vec<String>>,
    pub memory: Option<String>,
    pub abi_stable: bool,
    pub system_admin: bool,
    pub declassifies: bool,
    pub requires: Vec<Expr>,
    pub ensures: Vec<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub mode: Option<OwnershipMode>,
    pub is_secret: bool,
    pub name: String,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipMode {
    Read,
    Edit,
    Take,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub is_table: bool,
    pub wire_endian: Option<String>,
    pub tenant_scope: Option<String>,
    pub align_bytes: Option<usize>,
    pub attributes: Vec<String>,
    pub fields: Vec<FieldDecl>,
    pub ensures: Vec<RecordEnsure>,
    pub allow_unknown_fields: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordEnsure {
    pub cond: Expr,
    pub error_msg: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDecl {
    pub name: String,
    pub is_secret: bool,
    pub ty: TypeExpr,
    pub limit: Option<(Expr, Expr)>,
    pub default_val: Option<Expr>,
    pub annotations: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub field_names: Vec<Option<String>>,
    pub fields: Vec<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DimArg {
    Const(usize),
    Named(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeArg {
    Type(TypeExpr),
    Dim(DimArg),
    Shape(Vec<DimArg>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub name: String,
    pub generics: Vec<TypeArg>,
    pub optional: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcurrencyKind {
    Parallel,
    Race,
    Within,
    Supervise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupKind {
    Always,
    OnFail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let {
        mutable: bool,
        is_secret: bool,
        name: String,
        ty: Option<TypeExpr>,
        value: Expr,
        span: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Send {
        value: Expr,
        target: Expr,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        inclusive: bool,
        body: Block,
        span: Span,
    },
    ForEach {
        var: String,
        iter: Expr,
        body: Block,
        span: Span,
    },
    While {
        cond: Expr,
        body: Block,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    If {
        cond: Expr,
        then_block: Block,
        else_block: Option<Block>,
        span: Span,
    },
    IfLet {
        name: String,
        expr: Expr,
        then_block: Block,
        else_block: Option<Block>,
        span: Span,
    },
    Structured {
        kind: ConcurrencyKind,
        deadline: Option<Expr>,
        body: Block,
        span: Span,
    },
    Cleanup {
        kind: CleanupKind,
        body: Block,
        span: Span,
    },
    Block(Block),
    Expr {
        expr: Expr,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Ident(String),
    Int {
        raw: String,
        unit: Option<String>,
    },
    Float {
        raw: String,
        unit: Option<String>,
    },
    Bool(bool),
    String(String),
    List(Vec<Expr>),
    RecordLit {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Member {
        target: Box<Expr>,
        member: String,
    },
    OptionalChain {
        target: Box<Expr>,
        member: String,
    },
    OrFail {
        expr: Box<Expr>,
        err: Box<Expr>,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
    },
    Ownership {
        mode: OwnershipMode,
        expr: Box<Expr>,
    },
    Secret(Box<Expr>),
    Latest {
        expr: Box<Expr>,
        fallback: Box<Expr>,
    },
    Coalesce {
        opt: Box<Expr>,
        fallback: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    IfExpr {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    LeadingDot(String),
    Closure {
        params: Vec<String>,
        param_types: Vec<Option<TypeExpr>>,
        return_type: Option<TypeExpr>,
        is_fn_syntax: bool,
        body: Box<Block>,
    },
    Block(Box<Block>),
    Paren(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CallArg {
    pub label: Option<String>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: String,
    pub bindings: Vec<String>,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl std_fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut std_fmt::Formatter<'_>) -> std_fmt::Result {
        let s = match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "%",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
        };
        f.write_str(s)
    }
}

pub fn dump_module_ast(module: &Module) -> String {
    let mut out = String::new();
    out.push_str("Module\n");
    if let Some(m) = &module.path {
        out.push_str(&format!("  module: {}\n", m.path.join(".")));
    }
    for imp in &module.imports {
        if let Some(c_header) = &imp.c_header {
            out.push_str(&format!("  import c \"{}\"\n", c_header));
        } else if imp.symbols.is_empty() {
            out.push_str(&format!("  import {}\n", imp.path.join(".")));
        } else {
            out.push_str(&format!(
                "  import {}.{{{}}}\n",
                imp.path.join("."),
                imp.symbols.join(", ")
            ));
        }
    }
    for item in &module.items {
        dump_item(item, 1, &mut out);
    }
    out
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn dump_item(item: &Item, level: usize, out: &mut String) {
    match item {
        Item::Task(t) => {
            indent(level, out);
            out.push_str(&format!("TaskDecl `{}`\n", t.name));
            if let Some(every) = &t.every {
                indent(level + 1, out);
                out.push_str("every: ");
                dump_expr_inline(every, out);
                out.push('\n');
            }
            if let Some(mem) = &t.memory {
                indent(level + 1, out);
                out.push_str(&format!("memory: {}\n", mem));
            }
            if let Some(allow) = &t.allow {
                indent(level + 1, out);
                out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
            }
            dump_block(&t.body, level + 1, out);
        }
        Item::Func(f) => {
            indent(level, out);
            out.push_str(&format!("FuncDecl `{}`\n", f.name));
            if let Some(allow) = &f.allow {
                indent(level + 1, out);
                out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
            }
            dump_block(&f.body, level + 1, out);
        }
        Item::Record(r) => {
            indent(level, out);
            out.push_str(&format!("RecordDecl `{}` ({} fields)\n", r.name, r.fields.len()));
        }
        Item::Enum(e) => {
            indent(level, out);
            if e.type_params.is_empty() {
                out.push_str(&format!("EnumDecl `{}` ({} variants)\n", e.name, e.variants.len()));
            } else {
                out.push_str(&format!(
                    "EnumDecl `{}<{}>` ({} variants)\n",
                    e.name,
                    e.type_params.join(", "),
                    e.variants.len()
                ));
            }
        }
        Item::Trait(tr) => {
            indent(level, out);
            out.push_str(&format!("TraitDecl `{}` ({} methods)\n", tr.name, tr.methods.len()));
        }
        Item::Impl(im) => {
            indent(level, out);
            out.push_str(&format!(
                "ImplDecl `{}` ({} methods)\n",
                im.target.name,
                im.methods.len()
            ));
        }
        Item::Test(t) => {
            indent(level, out);
            out.push_str(&format!("TestDecl {:?}\n", t.name));
            dump_block(&t.body, level + 1, out);
        }
        Item::Route(r) => {
            indent(level, out);
            out.push_str(&format!(
                "RouteDecl {}{} `{}`\n",
                if r.durable { "durable " } else { "" },
                r.method,
                r.path
            ));
            dump_block(&r.body, level + 1, out);
        }
    }
}

fn dump_block(block: &Block, level: usize, out: &mut String) {
    indent(level, out);
    out.push_str("Block\n");
    for stmt in &block.stmts {
        dump_stmt(stmt, level + 1, out);
    }
}

fn dump_stmt(stmt: &Stmt, level: usize, out: &mut String) {
    indent(level, out);
    match stmt {
        Stmt::Let {
            mutable,
            is_secret,
            name,
            value,
            ..
        } => {
            let kw = if *mutable { "var" } else { "let" };
            let sec = if *is_secret { "secret " } else { "" };
            out.push_str(&format!("{} {}{} = ", kw, sec, name));
            dump_expr_inline(value, out);
            out.push('\n');
        }
        Stmt::Assign { target, value, .. } => {
            out.push_str("Assign ");
            dump_expr_inline(target, out);
            out.push_str(" = ");
            dump_expr_inline(value, out);
            out.push('\n');
        }
        Stmt::Send { value, target, .. } => {
            out.push_str("Send ");
            dump_expr_inline(value, out);
            out.push_str(" to ");
            dump_expr_inline(target, out);
            out.push('\n');
        }
        Stmt::Return { value, .. } => {
            out.push_str("Return ");
            if let Some(v) = value {
                dump_expr_inline(v, out);
            }
            out.push('\n');
        }
        Stmt::For {
            var,
            start,
            end,
            inclusive,
            body,
            ..
        } => {
            let range_op = if *inclusive { "..=" } else { "..<" };
            out.push_str(&format!("For {} in ", var));
            dump_expr_inline(start, out);
            out.push_str(range_op);
            dump_expr_inline(end, out);
            out.push('\n');
            dump_block(body, level + 1, out);
        }
        Stmt::ForEach { var, iter, body, .. } => {
            out.push_str(&format!("ForEach {} in ", var));
            dump_expr_inline(iter, out);
            out.push('\n');
            dump_block(body, level + 1, out);
        }
        Stmt::While { cond, body, .. } => {
            out.push_str("While ");
            dump_expr_inline(cond, out);
            out.push('\n');
            dump_block(body, level + 1, out);
        }
        Stmt::Break { .. } => {
            out.push_str("Break\n");
        }
        Stmt::Continue { .. } => {
            out.push_str("Continue\n");
        }
        Stmt::If {
            cond,
            then_block,
            else_block,
            ..
        } => {
            out.push_str("If ");
            dump_expr_inline(cond, out);
            out.push('\n');
            dump_block(then_block, level + 1, out);
            if let Some(eb) = else_block {
                indent(level, out);
                out.push_str("Else\n");
                dump_block(eb, level + 1, out);
            }
        }
        Stmt::IfLet {
            name,
            expr,
            then_block,
            else_block,
            ..
        } => {
            out.push_str(&format!("IfLet {} = ", name));
            dump_expr_inline(expr, out);
            out.push('\n');
            dump_block(then_block, level + 1, out);
            if let Some(eb) = else_block {
                indent(level, out);
                out.push_str("Else\n");
                dump_block(eb, level + 1, out);
            }
        }
        Stmt::Structured {
            kind,
            deadline,
            body,
            ..
        } => {
            let label = match kind {
                ConcurrencyKind::Parallel => "Parallel",
                ConcurrencyKind::Race => "Race",
                ConcurrencyKind::Within => "Within",
                ConcurrencyKind::Supervise => "Supervise",
            };
            out.push_str(label);
            if let Some(d) = deadline {
                out.push_str(": ");
                dump_expr_inline(d, out);
            }
            out.push('\n');
            dump_block(body, level + 1, out);
        }
        Stmt::Cleanup { kind, body, .. } => {
            out.push_str(match kind {
                CleanupKind::Always => "Always\n",
                CleanupKind::OnFail => "OnFail\n",
            });
            dump_block(body, level + 1, out);
        }
        Stmt::Block(b) => {
            out.push_str("BlockStmt\n");
            dump_block(b, level + 1, out);
        }
        Stmt::Expr { expr, .. } => {
            out.push_str("ExprStmt ");
            dump_expr_inline(expr, out);
            out.push('\n');
        }
    }
}

fn dump_expr_inline(expr: &Expr, out: &mut String) {
    match &expr.kind {
        ExprKind::Ident(s) => out.push_str(s),
        ExprKind::Int { raw, unit } | ExprKind::Float { raw, unit } => {
            out.push_str(raw);
            if let Some(u) = unit {
                out.push('.');
                out.push_str(u);
            }
        }
        ExprKind::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        ExprKind::String(s) => out.push_str(&format!("{:?}", s)),
        ExprKind::List(items) => {
            out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_expr_inline(it, out);
            }
            out.push(']');
        }
        ExprKind::RecordLit { name, fields } => {
            out.push_str(name);
            out.push_str(" { ");
            for (i, (k, v)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(k);
                out.push_str(": ");
                dump_expr_inline(v, out);
            }
            out.push_str(" }");
        }
        ExprKind::Unary { op, expr } => {
            out.push_str(match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            });
            dump_expr_inline(expr, out);
        }
        ExprKind::Binary { op, left, right } => {
            out.push('(');
            dump_expr_inline(left, out);
            out.push_str(&format!(" {} ", op));
            dump_expr_inline(right, out);
            out.push(')');
        }
        ExprKind::Member { target, member } => {
            dump_expr_inline(target, out);
            out.push('.');
            out.push_str(member);
        }
        ExprKind::OptionalChain { target, member } => {
            dump_expr_inline(target, out);
            out.push_str("?.");
            out.push_str(member);
        }
        ExprKind::OrFail { expr, err } => {
            out.push('(');
            dump_expr_inline(expr, out);
            out.push_str(" or fail ");
            dump_expr_inline(err, out);
            out.push(')');
        }
        ExprKind::Index { target, index } => {
            dump_expr_inline(target, out);
            out.push('[');
            dump_expr_inline(index, out);
            out.push(']');
        }
        ExprKind::Call { callee, args } => {
            dump_expr_inline(callee, out);
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let Some(lbl) = &arg.label {
                    out.push_str(lbl);
                    out.push_str(": ");
                }
                dump_expr_inline(&arg.value, out);
            }
            out.push(')');
        }
        ExprKind::Ownership { mode, expr } => {
            let kw = match mode {
                OwnershipMode::Read => "read",
                OwnershipMode::Edit => "edit",
                OwnershipMode::Take => "take",
            };
            out.push_str(kw);
            out.push(' ');
            dump_expr_inline(expr, out);
        }
        ExprKind::Secret(inner) => {
            out.push_str("secret ");
            dump_expr_inline(inner, out);
        }
        ExprKind::Latest { expr, fallback } => {
            out.push_str("latest ");
            dump_expr_inline(expr, out);
            out.push_str(" or ");
            dump_expr_inline(fallback, out);
        }
        ExprKind::Coalesce { opt, fallback } => {
            out.push('(');
            dump_expr_inline(opt, out);
            out.push_str(" ?? ");
            dump_expr_inline(fallback, out);
            out.push(')');
        }
        ExprKind::Match { subject, arms } => {
            out.push_str("match ");
            dump_expr_inline(subject, out);
            out.push_str(&format!(" ({} arms)", arms.len()));
        }
        ExprKind::IfExpr { cond, then_expr, else_expr } => {
            out.push_str("if ");
            dump_expr_inline(cond, out);
            out.push_str(" { ");
            dump_expr_inline(then_expr, out);
            out.push_str(" } else ");
            if matches!(else_expr.kind, ExprKind::IfExpr { .. }) {
                dump_expr_inline(else_expr, out);
            } else {
                out.push_str("{ ");
                dump_expr_inline(else_expr, out);
                out.push_str(" }");
            }
        }
        ExprKind::LeadingDot(name) => {
            out.push('.');
            out.push_str(name);
        }
        ExprKind::Closure { params, .. } => {
            if params.is_empty() {
                out.push_str("{ ... }");
            } else {
                out.push_str(&format!("{{ {} in ... }}", params.join(", ")));
            }
        }
        ExprKind::Block(_) => out.push_str("{ ... }"),
        ExprKind::Paren(inner) => {
            out.push('(');
            dump_expr_inline(inner, out);
            out.push(')');
        }
    }
}

/// Returns `(scale_to_si_base, offset_to_si_base)` for a recognized physical unit suffix.
pub fn si_unit_scale_offset(unit: &str) -> Option<(f64, f64)> {
    match unit {
        "m" | "Meters" => Some((1.0, 0.0)),
        "km" | "Kilometers" => Some((1000.0, 0.0)),
        "cm" => Some((0.01, 0.0)),
        "mm" | "Millimeters" => Some((0.001, 0.0)),
        "kg" | "Kilograms" => Some((1.0, 0.0)),
        "g" => Some((0.001, 0.0)),
        "s" | "Seconds" => Some((1.0, 0.0)),
        "ms" | "Milliseconds" => Some((0.001, 0.0)),
        "us" | "Microseconds" => Some((1e-6, 0.0)),
        "ns" | "Nanoseconds" => Some((1e-9, 0.0)),
        "Hz" | "Hertz" => Some((1.0, 0.0)),
        "kHz" => Some((1000.0, 0.0)),
        "MHz" => Some((1_000_000.0, 0.0)),
        "A" | "Amperes" => Some((1.0, 0.0)),
        "mA" => Some((0.001, 0.0)),
        "K" | "Kelvin" | "DeltaC" | "DeltaCelsius" => Some((1.0, 0.0)),
        "degC" | "TempC" => Some((1.0, 273.15)),
        "degF" | "TempF" => Some((5.0 / 9.0, 255.3722222222222)),
        "rad" | "Radians" => Some((1.0, 0.0)),
        "deg" | "Degrees" => Some((std::f64::consts::PI / 180.0, 0.0)),
        "mPerS" | "mPerS2" | "radPerS" | "N" | "Newtons" | "Nm" | "NewtonMeters" | "NmPerRad"
        | "J" | "Joules" | "W" | "Watts" | "V" | "Volts" => Some((1.0, 0.0)),
        _ => None,
    }
}
