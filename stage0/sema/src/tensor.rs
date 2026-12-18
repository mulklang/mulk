use std::collections::HashMap;
use std::fmt;

use mulk_ast::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeDim {
    Const(usize),
    Named(String),
}

impl fmt::Display for ShapeDim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShapeDim::Const(n) => write!(f, "{}", n),
            ShapeDim::Named(s) => f.write_str(s),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TensorShape(pub Vec<ShapeDim>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TensorDtype {
    F16,
    BF16,
    F32,
    F64,
    I8,
    I4,
    U8,
    Unknown,
}

impl TensorDtype {
    pub fn from_type_arg(ty: &TypeExpr) -> Self {
        match ty.name.as_str() {
            "f16" => Self::F16,
            "bf16" | "bfloat16" => Self::BF16,
            "f32" => Self::F32,
            "f64" => Self::F64,
            "i8" | "int8" => Self::I8,
            "i4" | "int4" => Self::I4,
            "u8" | "uint8" => Self::U8,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::F16 => "f16",
            Self::BF16 => "bf16",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::I8 => "int8",
            Self::I4 => "int4",
            Self::U8 => "u8",
            Self::Unknown => "unknown",
        }
    }
}

pub fn extract_tensor_dtype(ty: &TypeExpr) -> TensorDtype {
    if ty.name != "Tensor" {
        return TensorDtype::Unknown;
    }
    for arg in &ty.generics {
        if let TypeArg::Type(inner) = arg {
            return TensorDtype::from_type_arg(inner);
        }
    }
    TensorDtype::Unknown
}

impl fmt::Display for TensorShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(|d| d.to_string()).collect();
        write!(f, "[{}]", parts.join(", "))
    }
}

pub fn extract_tensor_shape(ty: &TypeExpr) -> Option<TensorShape> {
    if ty.name != "Tensor" {
        return None;
    }
    for arg in &ty.generics {
        if let TypeArg::Shape(dims) = arg {
            let mapped = dims
                .iter()
                .map(|d| match d {
                    DimArg::Const(n) => ShapeDim::Const(*n),
                    DimArg::Named(s) => ShapeDim::Named(s.clone()),
                })
                .collect();
            return Some(TensorShape(mapped));
        }
    }
    None
}

pub fn check_tensors(module: &Module, diags: &mut Vec<Diagnostic>) {
    let mut fn_ret_shapes: HashMap<String, Option<TensorShape>> = HashMap::new();
    for item in &module.items {
        if let Item::Func(f) = item {
            let ret = f.return_type.as_ref().and_then(extract_tensor_shape);
            fn_ret_shapes.insert(f.name.clone(), ret);
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut env = HashMap::new();
                let mut checker = TensorChecker {
                    ret_shape: None,
                    fn_ret_shapes: &fn_ret_shapes,
                    diags,
                };
                checker.visit_block(&t.body, &mut env);
            }
            Item::Func(f) => {
                let mut env = HashMap::new();
                for p in &f.params {
                    if let Some(shape) = extract_tensor_shape(&p.ty) {
                        env.insert(p.name.clone(), shape);
                    }
                }
                let ret_shape = f.return_type.as_ref().and_then(extract_tensor_shape);
                let mut checker = TensorChecker {
                    ret_shape,
                    fn_ret_shapes: &fn_ret_shapes,
                    diags,
                };
                checker.visit_block(&f.body, &mut env);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut env = HashMap::new();
                    for p in &f.params {
                        if let Some(shape) = extract_tensor_shape(&p.ty) {
                            env.insert(p.name.clone(), shape);
                        }
                    }
                    let ret_shape = f.return_type.as_ref().and_then(extract_tensor_shape);
                    let mut checker = TensorChecker {
                        ret_shape,
                        fn_ret_shapes: &fn_ret_shapes,
                        diags,
                    };
                    checker.visit_block(&f.body, &mut env);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) | Item::Route(_) => {}
        }
    }
}

struct TensorChecker<'a> {
    ret_shape: Option<TensorShape>,
    fn_ret_shapes: &'a HashMap<String, Option<TensorShape>>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> TensorChecker<'a> {
    fn visit_block(&mut self, block: &Block, env: &mut HashMap<String, TensorShape>) {
        let mut scoped = env.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, env: &mut HashMap<String, TensorShape>) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let inferred = self.eval_expr(value, env);
                let annotated = ty.as_ref().and_then(extract_tensor_shape);
                match (annotated, inferred) {
                    (Some(ann), Some(inf)) => {
                        if ann != inf {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0312",
                                    format!(
                                        "tensor shape mismatch in `{}`: expected `Tensor<{}>`, found `Tensor<{}>`",
                                        name, ann, inf
                                    ),
                                    value.span,
                                ),
                            );
                        }
                        env.insert(name.clone(), ann);
                    }
                    (Some(ann), None) => {
                        env.insert(name.clone(), ann);
                    }
                    (None, Some(inf)) => {
                        env.insert(name.clone(), inf);
                    }
                    (None, None) => {}
                }
            }
            Stmt::Assign { target, value, .. } => {
                let lhs = self.eval_expr(target, env);
                let rhs = self.eval_expr(value, env);
                if let (Some(l), Some(r)) = (lhs, rhs) {
                    if l != r {
                        self.diags.push(Diagnostic::error(
                            "E0312",
                            format!("cannot assign `Tensor<{}>` to `Tensor<{}>`", r, l),
                            value.span,
                        ));
                    }
                }
            }
            Stmt::Send { value, target, .. } => {
                let _ = self.eval_expr(value, env);
                let _ = self.eval_expr(target, env);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    let actual = self.eval_expr(v, env);
                    if let (Some(expected), Some(act)) = (&self.ret_shape, actual) {
                        if expected != &act {
                            self.diags.push(Diagnostic::error(
                                "E0312",
                                format!(
                                    "return tensor shape mismatch: expected `Tensor<{}>`, found `Tensor<{}>`",
                                    expected, act
                                ),
                                v.span,
                            ));
                        }
                    }
                }
            }
            Stmt::For {
                start, end, body, ..
            } => {
                let _ = self.eval_expr(start, env);
                let _ = self.eval_expr(end, env);
                self.visit_block(body, env);
            }
            Stmt::ForEach { iter, body, .. } => {
                let _ = self.eval_expr(iter, env);
                self.visit_block(body, env);
            }
            Stmt::While { cond, body, .. } => {
                let _ = self.eval_expr(cond, env);
                self.visit_block(body, env);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let _ = self.eval_expr(cond, env);
                self.visit_block(then_block, env);
                if let Some(eb) = else_block {
                    self.visit_block(eb, env);
                }
            }
            Stmt::IfLet {
                expr,
                then_block,
                else_block,
                ..
            } => {
                let _ = self.eval_expr(expr, env);
                self.visit_block(then_block, env);
                if let Some(eb) = else_block {
                    self.visit_block(eb, env);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    let _ = self.eval_expr(d, env);
                }
                self.visit_block(body, env);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                self.visit_block(b, env);
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr, env);
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr, env: &HashMap<String, TensorShape>) -> Option<TensorShape> {
        match &expr.kind {
            ExprKind::Ident(s) => env.get(s).cloned(),
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.eval_expr(inner, env),
            ExprKind::Binary { op, left, right } => {
                let l = self.eval_expr(left, env);
                let r = self.eval_expr(right, env);
                match (l, r) {
                    (Some(ls), Some(rs)) => {
                        if matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul) && ls != rs {
                            self.diags.push(Diagnostic::error(
                                "E0312",
                                format!(
                                    "incompatible tensor shapes in elementwise `{}`: `{}` vs `{}`",
                                    op, ls, rs
                                ),
                                expr.span,
                            ));
                        }
                        Some(ls)
                    }
                    (Some(s), None) | (None, Some(s)) => Some(s),
                    (None, None) => None,
                }
            }
            ExprKind::Call { callee, args } => {
                let leaf = match &callee.kind {
                    ExprKind::Ident(s) => Some(s.as_str()),
                    ExprKind::Member { member, .. } => Some(member.as_str()),
                    _ => None,
                };

                if matches!(leaf, Some("tensorZeros") | Some("tensorOnes") | Some("zeros") | Some("ones")) {
                    if let Some(arg0) = args.first() {
                        if let Some(shape) = parse_shape_expr(&arg0.value) {
                            return Some(shape);
                        }
                    }
                }

                if leaf == Some("matmul") {
                    let (lhs_shape, rhs_shape) = match &callee.kind {
                        ExprKind::Ident(_) if args.len() == 2 => (
                            self.eval_expr(&args[0].value, env),
                            self.eval_expr(&args[1].value, env),
                        ),
                        ExprKind::Member { target, .. } if args.len() == 1 => (
                            self.eval_expr(target, env),
                            self.eval_expr(&args[0].value, env),
                        ),
                        _ => (None, None),
                    };

                    if let (Some(a), Some(b)) = (lhs_shape, rhs_shape) {
                        if a.0.len() != 2 || b.0.len() != 2 {
                            self.diags.push(Diagnostic::error(
                                "E0312",
                                format!("`matmul` requires 2D tensors, got `{}` and `{}`", a, b),
                                expr.span,
                            ));
                            return None;
                        }
                        if a.0[1] != b.0[0] {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0312",
                                    format!(
                                        "`matmul` inner dimension mismatch: `{}` columns ({}) != `{}` rows ({})",
                                        a, a.0[1], b, b.0[0]
                                    ),
                                    expr.span,
                                )
                                .with_hint(format!("expected right-hand tensor with {} rows", a.0[1])),
                            );
                            return None;
                        }
                        return Some(TensorShape(vec![a.0[0].clone(), b.0[1].clone()]));
                    }
                }

                for arg in args {
                    let _ = self.eval_expr(&arg.value, env);
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    return self.fn_ret_shapes.get(fn_name).and_then(|o| o.clone());
                }
                None
            }
            ExprKind::Latest {
                expr: primary,
                fallback,
            }
            | ExprKind::Coalesce {
                opt: primary,
                fallback,
            }
            | ExprKind::OrFail {
                expr: primary,
                err: fallback,
            } => {
                let p = self.eval_expr(primary, env);
                let f = self.eval_expr(fallback, env);
                p.or(f)
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let _ = self.eval_expr(cond, env);
                let t = self.eval_expr(then_expr, env);
                let e = self.eval_expr(else_expr, env);
                t.or(e)
            }
            _ => None,
        }
    }
}

fn parse_shape_expr(expr: &Expr) -> Option<TensorShape> {
    if let ExprKind::List(items) = &expr.kind {
        let mut dims = Vec::new();
        for it in items {
            match &it.kind {
                ExprKind::Int { raw, unit: None } => {
                    let n = raw.replace('_', "").parse::<usize>().ok()?;
                    dims.push(ShapeDim::Const(n));
                }
                ExprKind::Ident(s) => dims.push(ShapeDim::Named(s.clone())),
                _ => return None,
            }
        }
        return Some(TensorShape(dims));
    }
    None
}
