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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrOp {
    Let {
        name: String,
        ty: IrType,
    },
    Assign {
        target: String,
    },
    Call {
        callee: String,
        arg_count: usize,
    },
    Send {
        target: String,
    },
    Return {
        has_value: bool,
    },
    Branch {
        then_ops: Vec<IrOp>,
        else_ops: Vec<IrOp>,
    },
    Loop {
        kind: &'static str,
        body_ops: Vec<IrOp>,
    },
    Structured {
        kind: String,
        deadline_ns: Option<u64>,
        body_ops: Vec<IrOp>,
    },
    Cleanup {
        kind: &'static str,
        body_ops: Vec<IrOp>,
    },
    Switch {
        arm_count: usize,
        arm_ops: Vec<Vec<IrOp>>,
    },
    Jump {
        kind: &'static str,
    },
    Arith {
        op: &'static str,
    },
    Construct {
        record: String,
    },
}

/// Static 2D Tensor kernel dimensions `(M, N, K)` and element type extracted into `MulkIR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrTensorShape {
    pub m: usize,
    pub n: usize,
    pub k: usize,
    pub elem: String,
}

#[derive(Debug, Clone)]
pub struct IrFunc {
    pub name: String,
    pub params: Vec<(String, IrType)>,
    pub ret: IrType,
    pub no_heap: bool,
    pub uses_tensor: bool,
    pub tensor_shape: Option<IrTensorShape>,
    pub allow: Vec<String>,
    pub body_ops: Vec<IrOp>,
}

/// Unified Tensor operation classification derived directly from verified `IrOp` SSA graphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrTensorOpKind {
    Add,
    Sub,
    Mul,
    Matmul,
    MatmulAdd,
}

#[derive(Default)]
struct TensorOpSummary {
    has_matmul: bool,
    has_add: bool,
    has_sub: bool,
    has_mul: bool,
}

fn scan_tensor_ops_rec(ops: &[IrOp], summary: &mut TensorOpSummary) {
    for op in ops {
        match op {
            IrOp::Call { callee, .. } if callee == "matmul" => summary.has_matmul = true,
            IrOp::Arith { op: arith_op } => match *arith_op {
                "+" | "add" => summary.has_add = true,
                "-" | "sub" => summary.has_sub = true,
                "*" | "mul" => summary.has_mul = true,
                _ => {}
            },
            IrOp::Branch { then_ops, else_ops } => {
                scan_tensor_ops_rec(then_ops, summary);
                scan_tensor_ops_rec(else_ops, summary);
            }
            IrOp::Loop { body_ops, .. }
            | IrOp::Structured { body_ops, .. }
            | IrOp::Cleanup { body_ops, .. } => {
                scan_tensor_ops_rec(body_ops, summary);
            }
            IrOp::Switch { arm_ops, .. } => {
                for arm in arm_ops {
                    scan_tensor_ops_rec(arm, summary);
                }
            }
            _ => {}
        }
    }
}

/// Inspects verified `IrOp` sequences recursively to determine the dominant Tensor kernel operation.
pub fn detect_tensor_op_in_ir_ops(ops: &[IrOp]) -> IrTensorOpKind {
    let mut summary = TensorOpSummary::default();
    scan_tensor_ops_rec(ops, &mut summary);
    if summary.has_matmul {
        if summary.has_add {
            IrTensorOpKind::MatmulAdd
        } else {
            IrTensorOpKind::Matmul
        }
    } else if summary.has_sub {
        IrTensorOpKind::Sub
    } else if summary.has_mul {
        IrTensorOpKind::Mul
    } else {
        IrTensorOpKind::Add
    }
}

/// Returns verified Tensor functions paired with their lowered `IrTensorOpKind`.
pub fn collect_tensor_ir_funcs(ir: &IrModule) -> Vec<(&IrFunc, IrTensorOpKind)> {
    ir.funcs
        .iter()
        .filter(|f| f.uses_tensor)
        .map(|f| (f, detect_tensor_op_in_ir_ops(&f.body_ops)))
        .collect()
}

/// Returns verified Tensor kernel descriptors `(IrFunc, IrTensorOpKind, IrTensorShape)` from `MulkIR`.
pub fn collect_tensor_kernel_plans(ir: &IrModule) -> Vec<(&IrFunc, IrTensorOpKind, IrTensorShape)> {
    ir.funcs
        .iter()
        .filter(|f| f.uses_tensor)
        .map(|f| {
            let op = detect_tensor_op_in_ir_ops(&f.body_ops);
            let shape = f.tensor_shape.clone().unwrap_or(IrTensorShape {
                m: 4,
                n: 4,
                k: 4,
                elem: "f32".to_string(),
            });
            (f, op, shape)
        })
        .collect()
}

fn parse_tensor_2d(ty: &TypeExpr) -> Option<(usize, usize, String)> {
    if ty.name != "Tensor" {
        return None;
    }
    let mut dims = (4usize, 4usize);
    let mut elem = "f32".to_string();
    for g in &ty.generics {
        match g {
            TypeArg::Shape(sh) if sh.len() == 2 => {
                if let (DimArg::Const(r), DimArg::Const(c)) = (&sh[0], &sh[1]) {
                    dims = (*r, *c);
                }
            }
            TypeArg::Type(t) => elem = t.name.clone(),
            _ => {}
        }
    }
    Some((dims.0, dims.1, elem))
}

fn extract_func_tensor_shape(params: &[Param], ret: Option<&TypeExpr>) -> Option<IrTensorShape> {
    let mut tensors: Vec<(usize, usize, String)> = Vec::new();
    for p in params {
        if let Some(d) = parse_tensor_2d(&p.ty) {
            tensors.push(d);
        }
    }
    if tensors.is_empty() {
        return ret.and_then(parse_tensor_2d).map(|(m, n, elem)| IrTensorShape {
            m,
            n,
            k: n,
            elem,
        });
    }
    if tensors.len() >= 2 && tensors[0].1 == tensors[1].0 && tensors[0].0 != tensors[1].1 {
        return Some(IrTensorShape {
            m: tensors[0].0,
            n: tensors[1].1,
            k: tensors[0].1,
            elem: tensors[0].2.clone(),
        });
    }
    if tensors.len() >= 2 && tensors[0].1 == tensors[1].0 {
        let out_dims = ret.and_then(parse_tensor_2d);
        if let Some((om, on, _)) = out_dims {
            if om == tensors[0].0 && on == tensors[1].1 {
                return Some(IrTensorShape {
                    m: tensors[0].0,
                    n: tensors[1].1,
                    k: tensors[0].1,
                    elem: tensors[0].2.clone(),
                });
            }
        }
    }
    Some(IrTensorShape {
        m: tensors[0].0,
        n: tensors[0].1,
        k: tensors[0].1,
        elem: tensors[0].2.clone(),
    })
}

#[derive(Debug, Clone)]
pub struct IrTask {
    pub name: String,
    pub period_ns: Option<u64>,
    pub no_heap: bool,
    pub allow: Vec<String>,
    pub locals: Vec<(String, IrType)>,
    pub body_ops: Vec<IrOp>,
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
                    let uses_tensor = f.params.iter().any(|p| p.ty.name == "Tensor")
                        || f.return_type.as_ref().is_some_and(|r| r.name == "Tensor");
                    let tensor_shape = if uses_tensor {
                        extract_func_tensor_shape(&f.params, f.return_type.as_ref())
                    } else {
                        None
                    };
                    let body_ops = lower_block_to_ir_ops(&f.body, &rec_names, &enum_names);
                    funcs.push(IrFunc {
                        name: f.name.clone(),
                        params,
                        ret,
                        no_heap: f.memory.as_deref() == Some("noHeap"),
                        uses_tensor,
                        tensor_shape,
                        allow: f.allow.clone().unwrap_or_default(),
                        body_ops,
                    });
                }
                Item::Impl(im) => {
                    for meth in &im.methods {
                        let mangled = format!("{}_{}", im.target.name, meth.name);
                        if seen_funcs.insert(mangled.clone()) {
                            let params = meth
                                .params
                                .iter()
                                .map(|p| {
                                    (
                                        p.name.clone(),
                                        map_type_expr_to_ir(&p.ty, &rec_names, &enum_names),
                                    )
                                })
                                .collect();
                            let ret = meth
                                .return_type
                                .as_ref()
                                .map(|t| map_type_expr_to_ir(t, &rec_names, &enum_names))
                                .unwrap_or(IrType::Void);
                            let uses_tensor = meth.params.iter().any(|p| p.ty.name == "Tensor")
                                || meth.return_type.as_ref().is_some_and(|r| r.name == "Tensor");
                            let tensor_shape = if uses_tensor {
                                extract_func_tensor_shape(&meth.params, meth.return_type.as_ref())
                            } else {
                                None
                            };
                            let body_ops = lower_block_to_ir_ops(&meth.body, &rec_names, &enum_names);
                            funcs.push(IrFunc {
                                name: mangled,
                                params,
                                ret,
                                no_heap: meth.memory.as_deref() == Some("noHeap"),
                                uses_tensor,
                                tensor_shape,
                                allow: meth.allow.clone().unwrap_or_default(),
                                body_ops,
                            });
                        }
                    }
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
            let body_ops = lower_block_to_ir_ops(&t.body, &rec_names, &enum_names);
            tasks.push(IrTask {
                name: t.name.clone(),
                period_ns,
                no_heap: t.memory.as_deref() == Some("noHeap") || period_ns.is_some(),
                allow: t.allow.clone().unwrap_or_default(),
                locals,
                body_ops,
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

fn expr_target_name(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Ident(s) => s.clone(),
        ExprKind::Member { target, member } => format!("{}.{}", expr_target_name(target), member),
        _ => "<expr>".to_string(),
    }
}

fn collect_expr_calls_ir(expr: &Expr, out: &mut Vec<IrOp>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            for a in args {
                collect_expr_calls_ir(&a.value, out);
            }
            out.push(IrOp::Call {
                callee: expr_target_name(callee),
                arg_count: args.len(),
            });
        }
        ExprKind::Binary { op, left, right } => {
            collect_expr_calls_ir(left, out);
            collect_expr_calls_ir(right, out);
            let op_s = match op {
                BinaryOp::Add => "add",
                BinaryOp::Sub => "sub",
                BinaryOp::Mul => "mul",
                BinaryOp::Div => "div",
                BinaryOp::Mod => "mod",
                BinaryOp::Eq => "eq",
                BinaryOp::Ne => "ne",
                BinaryOp::Lt => "lt",
                BinaryOp::Le => "le",
                BinaryOp::Gt => "gt",
                BinaryOp::Ge => "ge",
                BinaryOp::And => "and",
                BinaryOp::Or => "or",
            };
            out.push(IrOp::Arith { op: op_s });
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Paren(inner)
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Secret(inner) => collect_expr_calls_ir(inner, out),
        ExprKind::OrFail { expr: inner, err } => {
            collect_expr_calls_ir(inner, out);
            collect_expr_calls_ir(err, out);
        }
        ExprKind::Index { target, index } => {
            collect_expr_calls_ir(target, out);
            collect_expr_calls_ir(index, out);
        }
        ExprKind::Member { target, .. } | ExprKind::OptionalChain { target, .. } => {
            collect_expr_calls_ir(target, out)
        }
        ExprKind::List(items) => {
            for it in items {
                collect_expr_calls_ir(it, out);
            }
        }
        ExprKind::RecordLit { name, fields, .. } => {
            for (_, v) in fields {
                collect_expr_calls_ir(v, out);
            }
            out.push(IrOp::Construct {
                record: name.clone(),
            });
        }
        ExprKind::Match { subject, arms } => {
            collect_expr_calls_ir(subject, out);
            let mut arm_ops = Vec::with_capacity(arms.len());
            for arm in arms {
                let mut a_ops = Vec::new();
                collect_expr_calls_ir(&arm.body, &mut a_ops);
                arm_ops.push(a_ops);
            }
            out.push(IrOp::Switch {
                arm_count: arms.len(),
                arm_ops,
            });
        }
        ExprKind::Latest { expr: a, fallback: b } | ExprKind::Coalesce { opt: a, fallback: b } => {
            collect_expr_calls_ir(a, out);
            collect_expr_calls_ir(b, out);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_calls_ir(cond, out);
            collect_expr_calls_ir(then_expr, out);
            collect_expr_calls_ir(else_expr, out);
        }
        _ => {}
    }
}

fn lower_block_to_ir_ops(
    block: &Block,
    records: &HashSet<String>,
    enums: &HashSet<String>,
) -> Vec<IrOp> {
    let mut ops = Vec::new();
    for st in &block.stmts {
        match st {
            Stmt::Let { name, ty, value, .. } => {
                collect_expr_calls_ir(value, &mut ops);
                let ir_ty = ty
                    .as_ref()
                    .map(|te| map_type_expr_to_ir(te, records, enums))
                    .unwrap_or(IrType::I64);
                ops.push(IrOp::Let {
                    name: name.clone(),
                    ty: ir_ty,
                });
            }
            Stmt::Assign { target, value, .. } => {
                collect_expr_calls_ir(value, &mut ops);
                ops.push(IrOp::Assign {
                    target: expr_target_name(target),
                });
            }
            Stmt::Expr { expr, .. } => collect_expr_calls_ir(expr, &mut ops),
            Stmt::Send { target, value, .. } => {
                collect_expr_calls_ir(value, &mut ops);
                ops.push(IrOp::Send {
                    target: expr_target_name(target),
                });
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    collect_expr_calls_ir(v, &mut ops);
                }
                ops.push(IrOp::Return {
                    has_value: value.is_some(),
                });
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_calls_ir(cond, &mut ops);
                ops.push(IrOp::Branch {
                    then_ops: lower_block_to_ir_ops(then_block, records, enums),
                    else_ops: else_block
                        .as_ref()
                        .map(|eb| lower_block_to_ir_ops(eb, records, enums))
                        .unwrap_or_default(),
                });
            }
            Stmt::IfLet {
                expr,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_calls_ir(expr, &mut ops);
                ops.push(IrOp::Branch {
                    then_ops: lower_block_to_ir_ops(then_block, records, enums),
                    else_ops: else_block
                        .as_ref()
                        .map(|eb| lower_block_to_ir_ops(eb, records, enums))
                        .unwrap_or_default(),
                });
            }
            Stmt::For {
                start, end, body, ..
            } => {
                collect_expr_calls_ir(start, &mut ops);
                collect_expr_calls_ir(end, &mut ops);
                ops.push(IrOp::Loop {
                    kind: "for",
                    body_ops: lower_block_to_ir_ops(body, records, enums),
                });
            }
            Stmt::ForEach { iter, body, .. } => {
                collect_expr_calls_ir(iter, &mut ops);
                ops.push(IrOp::Loop {
                    kind: "foreach",
                    body_ops: lower_block_to_ir_ops(body, records, enums),
                });
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_calls_ir(cond, &mut ops);
                ops.push(IrOp::Loop {
                    kind: "while",
                    body_ops: lower_block_to_ir_ops(body, records, enums),
                });
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                ..
            } => {
                let kname = match kind {
                    ConcurrencyKind::Parallel => "parallel",
                    ConcurrencyKind::Race => "race",
                    ConcurrencyKind::Supervise => "supervise",
                    ConcurrencyKind::Within => "within",
                };
                let d_ns = deadline.as_ref().and_then(crate::parse_time_ns);
                ops.push(IrOp::Structured {
                    kind: kname.to_string(),
                    deadline_ns: d_ns,
                    body_ops: lower_block_to_ir_ops(body, records, enums),
                });
            }
            Stmt::Cleanup { kind, body, .. } => {
                let kname = match kind {
                    CleanupKind::Always => "always",
                    CleanupKind::OnFail => "onFail",
                };
                ops.push(IrOp::Cleanup {
                    kind: kname,
                    body_ops: lower_block_to_ir_ops(body, records, enums),
                });
            }
            Stmt::Block(b) => ops.extend(lower_block_to_ir_ops(b, records, enums)),
            Stmt::Break { .. } => ops.push(IrOp::Jump { kind: "break" }),
            Stmt::Continue { .. } => ops.push(IrOp::Jump { kind: "continue" }),
        }
    }
    ops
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

pub fn verify_backend_ir(
    main_module: &Module,
    imported_modules: &[Module],
    target: Option<&str>,
) -> IrModule {
    let ir = lower_to_mulk_ir(main_module, imported_modules, target);
    if let Err(errs) = verify_mulk_ir(&ir, main_module, imported_modules) {
        panic!("MulkIR verification failed prior to backend lowering: {}", errs.join("; "));
    }
    ir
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

    for f in &ir.funcs {
        verify_ir_ops(&f.body_ops, &func_map, &f.ret, false, &mut errors);
    }
    for t in &ir.tasks {
        verify_ir_ops(&t.body_ops, &func_map, &IrType::Void, false, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn verify_ir_ops(
    ops: &[IrOp],
    func_map: &HashMap<&str, &IrFunc>,
    expected_ret: &IrType,
    in_loop: bool,
    errors: &mut Vec<String>,
) {
    for op in ops {
        match op {
            IrOp::Return { has_value } => {
                if *expected_ret != IrType::Void && !has_value {
                    errors.push(format!(
                        "MulkIR lowered return violation: expected `{}` value",
                        expected_ret.display_name()
                    ));
                }
            }
            IrOp::Structured {
                kind,
                deadline_ns: Some(0),
                ..
            } if kind == "within" => {
                errors.push("MulkIR structured `within` requires positive deadline_ns".to_string());
            }
            IrOp::Branch {
                then_ops,
                else_ops,
            } => {
                verify_ir_ops(then_ops, func_map, expected_ret, in_loop, errors);
                verify_ir_ops(else_ops, func_map, expected_ret, in_loop, errors);
            }
            IrOp::Loop { body_ops, .. } => {
                verify_ir_ops(body_ops, func_map, expected_ret, true, errors);
            }
            IrOp::Structured { body_ops, .. }
            | IrOp::Cleanup { body_ops, .. } => {
                verify_ir_ops(body_ops, func_map, expected_ret, in_loop, errors);
            }
            IrOp::Switch { arm_ops, .. } => {
                for aops in arm_ops {
                    verify_ir_ops(aops, func_map, expected_ret, in_loop, errors);
                }
            }
            IrOp::Jump { kind } => {
                if !in_loop {
                    errors.push(format!("MulkIR lowered `{}` outside loop", kind));
                }
            }
            IrOp::Call { callee, arg_count } => {
                if !callee.contains('.') {
                    if let Some(ir_fn) = func_map.get(callee.as_str()) {
                        if *arg_count != ir_fn.params.len() {
                            errors.push(format!(
                                "MulkIR call arity mismatch for `{}`: expected {}, got {}",
                                callee,
                                ir_fn.params.len(),
                                arg_count
                            ));
                        }
                    }
                }
            }
            IrOp::Let { .. }
            | IrOp::Assign { .. }
            | IrOp::Send { .. }
            | IrOp::Arith { .. }
            | IrOp::Construct { .. } => {}
        }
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

fn format_ir_ops(ops: &[IrOp], indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    for op in ops {
        match op {
            IrOp::Let { name, ty } => {
                out.push_str(&format!("{}let %{}: {}\n", pad, name, ty.display_name()));
            }
            IrOp::Assign { target } => {
                out.push_str(&format!("{}store %{}\n", pad, target));
            }
            IrOp::Call { callee, arg_count } => {
                out.push_str(&format!("{}call @{}({} args)\n", pad, callee, arg_count));
            }
            IrOp::Send { target } => {
                out.push_str(&format!("{}send -> %{}\n", pad, target));
            }
            IrOp::Return { has_value } => {
                if *has_value {
                    out.push_str(&format!("{}ret val\n", pad));
                } else {
                    out.push_str(&format!("{}ret void\n", pad));
                }
            }
            IrOp::Branch { then_ops, else_ops } => {
                out.push_str(&format!("{}br_then {{\n", pad));
                format_ir_ops(then_ops, indent + 2, out);
                if else_ops.is_empty() {
                    out.push_str(&format!("{}}}\n", pad));
                } else {
                    out.push_str(&format!("{}}} br_else {{\n", pad));
                    format_ir_ops(else_ops, indent + 2, out);
                    out.push_str(&format!("{}}}\n", pad));
                }
            }
            IrOp::Loop { kind, body_ops } => {
                out.push_str(&format!("{}loop {} {{\n", pad, kind));
                format_ir_ops(body_ops, indent + 2, out);
                out.push_str(&format!("{}}}\n", pad));
            }
            IrOp::Structured {
                kind,
                deadline_ns,
                body_ops,
            } => {
                if let Some(d) = deadline_ns {
                    out.push_str(&format!("{}structured {} [deadline_ns={}] {{\n", pad, kind, d));
                } else {
                    out.push_str(&format!("{}structured {} {{\n", pad, kind));
                }
                format_ir_ops(body_ops, indent + 2, out);
                out.push_str(&format!("{}}}\n", pad));
            }
            IrOp::Cleanup { kind, body_ops } => {
                out.push_str(&format!("{}cleanup {} {{\n", pad, kind));
                format_ir_ops(body_ops, indent + 2, out);
                out.push_str(&format!("{}}}\n", pad));
            }
            IrOp::Switch { arm_count, arm_ops } => {
                out.push_str(&format!("{}switch ({} arms) {{\n", pad, arm_count));
                for (i, aops) in arm_ops.iter().enumerate() {
                    if !aops.is_empty() {
                        out.push_str(&format!("{}  arm {}:\n", pad, i));
                        format_ir_ops(aops, indent + 4, out);
                    }
                }
                out.push_str(&format!("{}}}\n", pad));
            }
            IrOp::Jump { kind } => {
                out.push_str(&format!("{}jump {}\n", pad, kind));
            }
            IrOp::Arith { op } => {
                out.push_str(&format!("{}arith {}\n", pad, op));
            }
            IrOp::Construct { record } => {
                out.push_str(&format!("{}construct %Rec_{}\n", pad, record));
            }
        }
    }
}

pub fn format_mulk_ir(ir: &IrModule) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "; MulkIR v0.2 module={} target={}\n\n",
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
        let allow_s = if f.allow.is_empty() {
            "none".to_string()
        } else {
            f.allow.join(",")
        };
        if f.body_ops.is_empty() {
            out.push_str(&format!(
                "func @{}({}) -> {} [no_heap={}, allow={}]\n",
                f.name,
                ps.join(", "),
                f.ret.display_name(),
                f.no_heap,
                allow_s
            ));
        } else {
            out.push_str(&format!(
                "func @{}({}) -> {} [no_heap={}, allow={}] {{\n",
                f.name,
                ps.join(", "),
                f.ret.display_name(),
                f.no_heap,
                allow_s
            ));
            format_ir_ops(&f.body_ops, 2, &mut out);
            out.push_str("}\n");
        }
    }
    for t in &ir.tasks {
        let allow_s = if t.allow.is_empty() {
            "none".to_string()
        } else {
            t.allow.join(",")
        };
        out.push_str(&format!(
            "task @mulk_task_{} [period_ns={}, no_heap={}, allow={}]\n",
            t.name,
            t.period_ns
                .map(|n| n.to_string())
                .unwrap_or_else(|| "oneshot".to_string()),
            t.no_heap,
            allow_s
        ));
        for (ln, lt) in &t.locals {
            out.push_str(&format!("  local %{}: {}\n", ln, lt.display_name()));
        }
        format_ir_ops(&t.body_ops, 2, &mut out);
    }
    out
}
