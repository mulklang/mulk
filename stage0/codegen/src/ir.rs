use std::collections::{HashMap, HashSet};

use mulk_ast::*;

use crate::llvm::resolve_target_triple;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrType {
    I64,
    F64,
    Bool,
    Str,
    Void,
    Struct(String),
    Enum(String),
    List(Box<IrType>),
    Map(Box<IrType>, Box<IrType>),
    Set(Box<IrType>),
    TextBuf,
    Bytes,
    Lock(Box<IrType>),
    ReadWrite(Box<IrType>),
    Atomic(Box<IrType>),
    Closure(Vec<IrType>, Box<IrType>),
    Opt(Box<IrType>),
}

impl IrType {
    pub fn display_name(&self) -> String {
        match self {
            IrType::I64 => "i64".to_string(),
            IrType::F64 => "f64".to_string(),
            IrType::Bool => "bool".to_string(),
            IrType::Str => "str".to_string(),
            IrType::Void => "void".to_string(),
            IrType::Struct(n) => format!("%Rec_{}", n),
            IrType::Enum(n) => format!("%Enum_{}", n),
            IrType::List(e) => format!("%List<{}>", e.display_name()),
            IrType::Map(k, v) => format!("%Map<{}, {}>", k.display_name(), v.display_name()),
            IrType::Set(e) => format!("%Set<{}>", e.display_name()),
            IrType::TextBuf => "%TextBuf".to_string(),
            IrType::Bytes => "%Bytes".to_string(),
            IrType::Lock(t) => format!("%Lock<{}>", t.display_name()),
            IrType::ReadWrite(t) => format!("%ReadWrite<{}>", t.display_name()),
            IrType::Atomic(t) => format!("%Atomic<{}>", t.display_name()),
            IrType::Closure(ps, r) => {
                let p_s: Vec<String> = ps.iter().map(IrType::display_name).collect();
                format!("%Fn({}) -> {}", p_s.join(", "), r.display_name())
            }
            IrType::Opt(inner) => format!("{}?", inner.display_name()),
        }
    }

    pub fn is_numeric_compatible(&self, other: &IrType) -> bool {
        self == other
            || matches!(
                (self, other),
                (IrType::I64, IrType::F64)
                    | (IrType::F64, IrType::I64)
                    | (IrType::I64, IrType::Bool)
                    | (IrType::Bool, IrType::I64)
            )
    }
}

#[derive(Debug, Clone)]
pub struct IrRecordDef {
    pub name: String,
    pub fields: Vec<(String, IrType)>,
}

#[derive(Debug, Clone)]
pub struct IrEnumDef {
    pub name: String,
    pub variants: Vec<(String, Vec<IrType>)>,
}

#[derive(Debug, Clone)]
pub struct IrFunc {
    pub name: String,
    pub params: Vec<(String, IrType)>,
    pub ret: IrType,
}

#[derive(Debug, Clone)]
pub struct IrTask {
    pub name: String,
    pub period_ns: Option<u64>,
    pub no_heap: bool,
    pub locals: Vec<(String, IrType)>,
}

#[derive(Debug, Clone)]
pub struct IrModule {
    pub name: String,
    pub target_triple: String,
    pub records: HashMap<String, IrRecordDef>,
    pub enums: HashMap<String, IrEnumDef>,
    pub funcs: Vec<IrFunc>,
    pub tasks: Vec<IrTask>,
}

pub fn map_type_expr_to_ir(
    ty: &TypeExpr,
    records: &HashSet<String>,
    enums: &HashSet<String>,
) -> IrType {
    let inner = match ty.name.as_str() {
        "List" => {
            let elem = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::List(Box::new(elem))
        }
        "Set" => {
            let elem = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::Set(Box::new(elem))
        }
        "Map" => {
            let k = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::Str);
            let v = ty
                .generics
                .get(1)
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::Map(Box::new(k), Box::new(v))
        }
        "TextBuf" => IrType::TextBuf,
        "Bytes" => IrType::Bytes,
        "Lock" => {
            let v = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::Lock(Box::new(v))
        }
        "ReadWrite" => {
            let v = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::ReadWrite(Box::new(v))
        }
        "Atomic" => {
            let v = ty
                .generics
                .first()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::I64);
            IrType::Atomic(Box::new(v))
        }
        "Fn" if !ty.generics.is_empty() => {
            let n = ty.generics.len() - 1;
            let ps = ty.generics[..n]
                .iter()
                .map(|g| match g {
                    TypeArg::Type(t) => map_type_expr_to_ir(t, records, enums),
                    _ => IrType::I64,
                })
                .collect();
            let ret = ty
                .generics
                .last()
                .and_then(|g| match g {
                    TypeArg::Type(t) => Some(map_type_expr_to_ir(t, records, enums)),
                    _ => None,
                })
                .unwrap_or(IrType::Void);
            IrType::Closure(ps, Box::new(ret))
        }
        other => map_ast_type_to_ir(other, records, enums),
    };
    if ty.optional {
        IrType::Opt(Box::new(inner))
    } else {
        inner
    }
}

pub fn map_ast_type_to_ir(
    ty_name: &str,
    records: &HashSet<String>,
    enums: &HashSet<String>,
) -> IrType {
    if mulk_ast::si_unit_scale_offset(ty_name).is_some() {
        return IrType::F64;
    }
    match ty_name {
        "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters"
        | "Seconds" | "Kilograms" | "Kelvin" | "TempC" | "TempF" | "DeltaC"
        | "DeltaCelsius" => IrType::F64,
        "bool" => IrType::Bool,
        "str" | "Text" => IrType::Str,
        "Void" | "()" => IrType::Void,
        other if records.contains(other) => IrType::Struct(other.to_string()),
        other if enums.contains(other) => IrType::Enum(other.to_string()),
        _ => IrType::I64,
    }
}

pub fn lower_to_mulk_ir(
    main_module: &Module,
    imported_modules: &[Module],
    target: Option<&str>,
) -> IrModule {
    let mod_name = main_module
        .path
        .as_ref()
        .map(|p| p.path.join("."))
        .unwrap_or_else(|| "mulk_module".to_string());
    let mut rec_names = HashSet::new();
    let mut enum_names = HashSet::new();
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            match item {
                Item::Record(r) => {
                    rec_names.insert(r.name.clone());
                }
                Item::Enum(e) => {
                    enum_names.insert(e.name.clone());
                }
                _ => {}
            }
        }
    }

    let mut records = HashMap::new();
    let mut enums = HashMap::new();
    let mut funcs = Vec::new();
    let mut seen_funcs = HashSet::new();
    let mut tasks = Vec::new();

    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            match item {
                Item::Record(r) => {
                    let fields = r
                        .fields
                        .iter()
                        .map(|f| {
                            (
                                f.name.clone(),
                                map_type_expr_to_ir(&f.ty, &rec_names, &enum_names),
                            )
                        })
                        .collect();
                    records.insert(
                        r.name.clone(),
                        IrRecordDef {
                            name: r.name.clone(),
                            fields,
                        },
                    );
                }
                Item::Enum(e) => {
                    let variants = e
                        .variants
                        .iter()
                        .map(|v| {
                            let ptys = v
                                .fields
                                .iter()
                                .map(|t| map_type_expr_to_ir(t, &rec_names, &enum_names))
                                .collect();
                            (v.name.clone(), ptys)
                        })
                        .collect();
                    enums.insert(
                        e.name.clone(),
                        IrEnumDef {
                            name: e.name.clone(),
                            variants,
                        },
                    );
                }
                Item::Func(f) if seen_funcs.insert(f.name.clone()) => {
                    let params = f
                        .params
                        .iter()
                        .map(|p| {
                            (
                                p.name.clone(),
                                map_type_expr_to_ir(&p.ty, &rec_names, &enum_names),
                            )
                        })
                        .collect();
                    let ret = f
                        .return_type
                        .as_ref()
                        .map(|t| map_type_expr_to_ir(t, &rec_names, &enum_names))
                        .unwrap_or(IrType::Void);
                    funcs.push(IrFunc {
                        name: f.name.clone(),
                        params,
                        ret,
                    });
                }
                _ => {}
            }
        }
    }

    for item in &main_module.items {
        if let Item::Task(t) = item {
            let period_ns = t.every.as_ref().and_then(eval_period_ns);
            let mut locals = Vec::new();
            collect_block_ir_locals(&t.body, &rec_names, &enum_names, &mut locals);
            tasks.push(IrTask {
                name: t.name.clone(),
                period_ns,
                no_heap: t.memory.as_deref() == Some("noHeap") || period_ns.is_some(),
                locals,
            });
        }
    }

    IrModule {
        name: mod_name,
        target_triple: resolve_target_triple(target).to_string(),
        records,
        enums,
        funcs,
        tasks,
    }
}

fn collect_block_ir_locals(
    block: &Block,
    records: &HashSet<String>,
    enums: &HashSet<String>,
    out: &mut Vec<(String, IrType)>,
) {
    for st in &block.stmts {
        match st {
            Stmt::Let { name, ty: Some(te), .. } => {
                out.push((name.clone(), map_type_expr_to_ir(te, records, enums)));
            }
            Stmt::For { body, .. }
            | Stmt::ForEach { body, .. }
            | Stmt::While { body, .. }
            | Stmt::Block(body)
            | Stmt::Structured { body, .. }
            | Stmt::Cleanup { body, .. } => {
                collect_block_ir_locals(body, records, enums, out);
            }
            Stmt::If { then_block, else_block, .. }
            | Stmt::IfLet { then_block, else_block, .. } => {
                collect_block_ir_locals(then_block, records, enums, out);
                if let Some(eb) = else_block {
                    collect_block_ir_locals(eb, records, enums, out);
                }
            }
            _ => {}
        }
    }
}

fn eval_period_ns(expr: &Expr) -> Option<u64> {
    match &expr.kind {
        ExprKind::Int { raw, unit } => {
            let v: f64 = raw.replace('_', "").parse().ok()?;
            let scale = match unit.as_deref() {
                Some("ns") => 1.0,
                Some("us") => 1_000.0,
                Some("ms") => 1_000_000.0,
                Some("s") => 1_000_000_000.0,
                _ => 1_000_000.0,
            };
            Some((v * scale).max(1.0) as u64)
        }
        ExprKind::Float { raw, unit } => {
            let v: f64 = raw.replace('_', "").parse().ok()?;
            let scale = match unit.as_deref() {
                Some("ns") => 1.0,
                Some("us") => 1_000.0,
                Some("ms") => 1_000_000.0,
                Some("s") => 1_000_000_000.0,
                _ => 1_000_000.0,
            };
            Some((v * scale).max(1.0) as u64)
        }
        _ => None,
    }
}

pub fn verify_mulk_ir(
    ir: &IrModule,
    main_module: &Module,
    imported_modules: &[Module],
) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let func_map: HashMap<&str, &IrFunc> = ir.funcs.iter().map(|f| (f.name.as_str(), f)).collect();

    for (rname, rdef) in &ir.records {
        let mut seen = HashSet::new();
        for (fname, _) in &rdef.fields {
            if !seen.insert(fname.as_str()) {
                errors.push(format!(
                    "MulkIR record `{}` has duplicate field `{}`",
                    rname, fname
                ));
            }
        }
    }

    for (ename, edef) in &ir.enums {
        let mut seen = HashSet::new();
        for (vname, _) in &edef.variants {
            if !seen.insert(vname.as_str()) {
                errors.push(format!(
                    "MulkIR enum `{}` has duplicate variant `{}`",
                    ename, vname
                ));
            }
        }
    }

    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            match item {
                Item::Func(f) if f.type_params.is_empty() => {
                    let expected_ret = func_map
                        .get(f.name.as_str())
                        .map(|irf| &irf.ret)
                        .unwrap_or(&IrType::Void);
                    verify_block_ir(&f.body, &func_map, expected_ret, 0, &mut errors);
                }
                Item::Task(t) => {
                    verify_block_ir(&t.body, &func_map, &IrType::Void, 0, &mut errors);
                }
                _ => {}
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[allow(clippy::only_used_in_recursion)]
fn verify_block_ir(
    block: &Block,
    funcs: &HashMap<&str, &IrFunc>,
    expected_ret: &IrType,
    loop_depth: usize,
    errors: &mut Vec<String>,
) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Break { .. } | Stmt::Continue { .. } => {
                if loop_depth == 0 {
                    errors.push("MulkIR control-flow violation: break/continue outside loop".to_string());
                }
            }
            Stmt::Return { value, .. } => {
                if *expected_ret != IrType::Void && value.is_none() {
                    errors.push(format!(
                        "MulkIR return violation: expected `{}` value, found empty return",
                        expected_ret.display_name()
                    ));
                }
            }
            Stmt::For { body, .. } | Stmt::ForEach { body, .. } | Stmt::While { body, .. } => {
                verify_block_ir(body, funcs, expected_ret, loop_depth + 1, errors);
            }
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
                verify_block_ir(then_block, funcs, expected_ret, loop_depth, errors);
                if let Some(eb) = else_block {
                    verify_block_ir(eb, funcs, expected_ret, loop_depth, errors);
                }
            }
            Stmt::Block(b)
            | Stmt::Structured { body: b, .. }
            | Stmt::Cleanup { body: b, .. } => {
                verify_block_ir(b, funcs, expected_ret, loop_depth, errors);
            }
            _ => {}
        }
    }
}

pub fn format_mulk_ir(ir: &IrModule) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "; MulkIR v0.1 module={} target={}\n\n",
        ir.name, ir.target_triple
    ));
    let mut rec_names: Vec<&String> = ir.records.keys().collect();
    rec_names.sort();
    for rn in rec_names {
        let r = &ir.records[rn];
        let fs: Vec<String> = r
            .fields
            .iter()
            .map(|(n, t)| format!("{}: {}", n, t.display_name()))
            .collect();
        out.push_str(&format!("type %Rec_{} = {{ {} }}\n", r.name, fs.join(", ")));
    }
    let mut enum_names: Vec<&String> = ir.enums.keys().collect();
    enum_names.sort();
    for en in enum_names {
        let e = &ir.enums[en];
        let vs: Vec<String> = e
            .variants
            .iter()
            .map(|(v, pts)| {
                if pts.is_empty() {
                    v.clone()
                } else {
                    let ts: Vec<String> = pts.iter().map(IrType::display_name).collect();
                    format!("{}({})", v, ts.join(", "))
                }
            })
            .collect();
        out.push_str(&format!("enum %Enum_{} = {{ {} }}\n", e.name, vs.join(" | ")));
    }
    if !ir.records.is_empty() || !ir.enums.is_empty() {
        out.push('\n');
    }
    for f in &ir.funcs {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(n, t)| format!("%{}: {}", n, t.display_name()))
            .collect();
        out.push_str(&format!(
            "func @{}({}) -> {}\n",
            f.name,
            ps.join(", "),
            f.ret.display_name()
        ));
    }
    for t in &ir.tasks {
        out.push_str(&format!(
            "task @mulk_task_{} [period_ns={}, no_heap={}]\n",
            t.name,
            t.period_ns
                .map(|n| n.to_string())
                .unwrap_or_else(|| "oneshot".to_string()),
            t.no_heap
        ));
        for (ln, lt) in &t.locals {
            out.push_str(&format!("  local %{}: {}\n", ln, lt.display_name()));
        }
    }
    out
}
