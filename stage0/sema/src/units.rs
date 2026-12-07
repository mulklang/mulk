use std::collections::HashMap;
use std::fmt;

use mulk_ast::*;

/// 6-component SI dimensional exponent vector: `[L, M, T, I, Θ, A]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dim {
    pub exps: [i8; 6],
}

impl Dim {
    pub const ZERO: Dim = Dim { exps: [0; 6] };

    pub const fn new(l: i8, m: i8, t: i8, i: i8, theta: i8, a: i8) -> Self {
        Self {
            exps: [l, m, t, i, theta, a],
        }
    }

    pub fn mul(self, rhs: Dim) -> Dim {
        Dim {
            exps: [
                self.exps[0] + rhs.exps[0],
                self.exps[1] + rhs.exps[1],
                self.exps[2] + rhs.exps[2],
                self.exps[3] + rhs.exps[3],
                self.exps[4] + rhs.exps[4],
                self.exps[5] + rhs.exps[5],
            ],
        }
    }

    pub fn div(self, rhs: Dim) -> Dim {
        Dim {
            exps: [
                self.exps[0] - rhs.exps[0],
                self.exps[1] - rhs.exps[1],
                self.exps[2] - rhs.exps[2],
                self.exps[3] - rhs.exps[3],
                self.exps[4] - rhs.exps[4],
                self.exps[5] - rhs.exps[5],
            ],
        }
    }
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.exps == [0; 6] {
            return f.write_str("dimensionless");
        }
        let names = ["L", "M", "T", "I", "Θ", "A"];
        let mut parts = Vec::new();
        for (idx, exp) in self.exps.iter().enumerate() {
            if *exp == 1 {
                parts.push(names[idx].to_string());
            } else if *exp != 0 {
                parts.push(format!("{}^{}", names[idx], exp));
            }
        }
        f.write_str(&parts.join("·"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitType {
    Known(Dim),
    Unknown,
}

pub fn lookup_unit_dim(unit: &str) -> Option<Dim> {
    match unit {
        // Length
        "m" | "Meters" | "mm" | "cm" | "km" => Some(Dim::new(1, 0, 0, 0, 0, 0)),
        // Mass
        "kg" | "g" | "Kilograms" => Some(Dim::new(0, 1, 0, 0, 0, 0)),
        // Time
        "s" | "ms" | "us" | "ns" | "Seconds" | "Milliseconds" | "Microseconds" => {
            Some(Dim::new(0, 0, 1, 0, 0, 0))
        }
        // Frequency
        "Hz" | "kHz" | "MHz" | "Hertz" => Some(Dim::new(0, 0, -1, 0, 0, 0)),
        // Electric Current
        "A" | "mA" | "Amperes" => Some(Dim::new(0, 0, 0, 1, 0, 0)),
        // Temperature
        "K" | "Kelvin" => Some(Dim::new(0, 0, 0, 0, 1, 0)),
        // Angle
        "rad" | "deg" | "Radians" | "Degrees" => Some(Dim::new(0, 0, 0, 0, 0, 1)),
        // Kinematics
        "mPerS" => Some(Dim::new(1, 0, -1, 0, 0, 0)),
        "mPerS2" => Some(Dim::new(1, 0, -2, 0, 0, 0)),
        "radPerS" => Some(Dim::new(0, 0, -1, 0, 0, 1)),
        // Force, Torque, Stiffness, Energy, Power, Voltage
        "N" | "Newtons" => Some(Dim::new(1, 1, -2, 0, 0, 0)),
        "Nm" | "NewtonMeters" => Some(Dim::new(2, 1, -2, 0, 0, 0)),
        "NmPerRad" => Some(Dim::new(2, 1, -2, 0, 0, -1)),
        "J" | "Joules" => Some(Dim::new(2, 1, -2, 0, 0, 0)),
        "W" | "Watts" => Some(Dim::new(2, 1, -3, 0, 0, 0)),
        "V" | "Volts" => Some(Dim::new(2, 1, -3, -1, 0, 0)),
        _ => None,
    }
}

pub fn check_units(module: &Module, diags: &mut Vec<Diagnostic>) {
    check_spatial_frames(module, diags);
    for item in &module.items {
        match item {
            Item::Task(t) => {
                if let Some(every) = &t.every {
                    let mut env = HashMap::new();
                    let mut checker = UnitChecker { diags };
                    let dim = checker.eval_expr(every, &mut env);
                    if let UnitType::Known(d) = dim {
                        if d != Dim::new(0, 0, 1, 0, 0, 0) {
                            checker.diags.push(
                                Diagnostic::error(
                                    "E0310",
                                    format!("`every:` deadline must have Time dimension, found `{}`", d),
                                    every.span,
                                )
                                .with_hint("use a time unit like `500.us` or `10.ms`"),
                            );
                        }
                    }
                }
                let mut env = HashMap::new();
                let mut checker = UnitChecker { diags };
                checker.visit_block(&t.body, &mut env);
            }
            Item::Func(f) => {
                let mut env = HashMap::new();
                for p in &f.params {
                    if let Some(d) = lookup_unit_dim(&p.ty.name) {
                        env.insert(p.name.clone(), UnitType::Known(d));
                    } else {
                        env.insert(p.name.clone(), UnitType::Unknown);
                    }
                }
                let mut checker = UnitChecker { diags };
                checker.visit_block(&f.body, &mut env);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut env = HashMap::new();
                    for p in &f.params {
                        if let Some(d) = lookup_unit_dim(&p.ty.name) {
                            env.insert(p.name.clone(), UnitType::Known(d));
                        } else {
                            env.insert(p.name.clone(), UnitType::Unknown);
                        }
                    }
                    let mut checker = UnitChecker { diags };
                    checker.visit_block(&f.body, &mut env);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) => {}
            Item::Route(rt) => {
                let mut env = HashMap::new();
                let mut checker = UnitChecker { diags };
                checker.visit_block(&rt.body, &mut env);
            }
        }
    }
}

struct UnitChecker<'a> {
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> UnitChecker<'a> {
    fn visit_block(&mut self, block: &Block, env: &mut HashMap<String, UnitType>) {
        let mut scoped = env.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, env: &mut HashMap<String, UnitType>) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let val_dim = self.eval_expr(value, env);
                let final_dim = if let Some(t) = ty {
                    if let Some(expected) = lookup_unit_dim(&t.name) {
                        if let UnitType::Known(actual) = val_dim {
                            if actual != expected {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "unit mismatch in binding `{}`: expected `{}` ({}), found `{}`",
                                            name, t.name, expected, actual
                                        ),
                                        value.span,
                                    ),
                                );
                            }
                        }
                        UnitType::Known(expected)
                    } else {
                        val_dim
                    }
                } else {
                    val_dim
                };
                env.insert(name.clone(), final_dim);
            }
            Stmt::Assign { target, value, .. } => {
                let val_dim = self.eval_expr(value, env);
                let target_dim = self.eval_expr(target, env);
                if let (UnitType::Known(td), UnitType::Known(vd)) = (target_dim, val_dim) {
                    if td != vd {
                        self.diags.push(Diagnostic::error(
                            "E0310",
                            format!("cannot assign `{}` value to variable of dimension `{}`", vd, td),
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
                    let _ = self.eval_expr(v, env);
                }
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let _ = self.eval_expr(start, env);
                let _ = self.eval_expr(end, env);
                let mut loop_env = env.clone();
                loop_env.insert(var.clone(), UnitType::Known(Dim::ZERO));
                self.visit_block(body, &mut loop_env);
            }
            Stmt::While { cond, body, .. } => {
                let _ = self.eval_expr(cond, env);
                let mut loop_env = env.clone();
                self.visit_block(body, &mut loop_env);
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
            Stmt::Block(b) => {
                self.visit_block(b, env);
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr, env);
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr, env: &mut HashMap<String, UnitType>) -> UnitType {
        match &expr.kind {
            ExprKind::Ident(name) => env.get(name).copied().unwrap_or(UnitType::Unknown),
            ExprKind::Int { unit, .. } | ExprKind::Float { unit, .. } => match unit {
                Some(u) => {
                    if let Some(d) = lookup_unit_dim(u) {
                        UnitType::Known(d)
                    } else {
                        self.diags.push(
                            Diagnostic::error(
                                "E0311",
                                format!("unknown physical unit suffix `{}`", u),
                                expr.span,
                            )
                            .with_hint("examples of valid SI units: `us`, `ms`, `s`, `m`, `rad`, `Nm`, `NmPerRad`"),
                        );
                        UnitType::Unknown
                    }
                }
                None => UnitType::Unknown,
            },
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.eval_expr(inner, env),
            ExprKind::Binary { op, left, right } => {
                let l = self.eval_expr(left, env);
                let r = self.eval_expr(right, env);
                match op {
                    BinaryOp::Add | BinaryOp::Sub => match (l, r) {
                        (UnitType::Known(ld), UnitType::Known(rd)) => {
                            if ld != rd {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "dimensional unit mismatch in `{}`: cannot combine `{}` and `{}`",
                                            op, ld, rd
                                        ),
                                        expr.span,
                                    )
                                    .with_hint("convert or transform values to matching SI units before adding/subtracting"),
                                );
                                UnitType::Unknown
                            } else {
                                UnitType::Known(ld)
                            }
                        }
                        (UnitType::Known(d), UnitType::Unknown)
                        | (UnitType::Unknown, UnitType::Known(d)) => UnitType::Known(d),
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge => {
                        if let (UnitType::Known(ld), UnitType::Known(rd)) = (l, r) {
                            if ld != rd {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "dimensional unit mismatch in comparison `{}`: `{}` vs `{}`",
                                        op, ld, rd
                                    ),
                                    expr.span,
                                ));
                            }
                        }
                        UnitType::Known(Dim::ZERO)
                    }
                    BinaryOp::Mul => match (l, r) {
                        (UnitType::Known(ld), UnitType::Known(rd)) => UnitType::Known(ld.mul(rd)),
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Div => match (l, r) {
                        (UnitType::Known(ld), UnitType::Known(rd)) => UnitType::Known(ld.div(rd)),
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Mod | BinaryOp::And | BinaryOp::Or => UnitType::Known(Dim::ZERO),
                }
            }
            ExprKind::Call { callee, args } => {
                let _ = self.eval_expr(callee, env);
                let mut arg_dims = Vec::new();
                for arg in args {
                    arg_dims.push((arg.label.as_deref(), self.eval_expr(&arg.value, env), arg.value.span));
                }

                // Special-case `.limit(between: lo, and: hi)`: bounds must share identical SI dimensions
                if let ExprKind::Member { target, member } = &callee.kind {
                    if member == "limit" && arg_dims.len() == 2 {
                        let t_dim = self.eval_expr(target, env);
                        if let (UnitType::Known(d1), UnitType::Known(d2)) = (arg_dims[0].1, arg_dims[1].1) {
                            if d1 != d2 {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "mismatched units in `limit(...)` bounds: `{}` vs `{}`",
                                        d1, d2
                                    ),
                                    arg_dims[1].2,
                                ));
                            } else if let UnitType::Known(td) = t_dim {
                                if td != d1 {
                                    self.diags.push(Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "cannot clamp `{}` value using `{}` bounds",
                                            td, d1
                                        ),
                                        expr.span,
                                    ));
                                }
                            }
                            return UnitType::Known(d1);
                        }
                    }
                }
                UnitType::Unknown
            }
            ExprKind::Member { target, .. } => {
                let _ = self.eval_expr(target, env);
                UnitType::Unknown
            }
            ExprKind::Index { target, index } => {
                let _ = self.eval_expr(target, env);
                let _ = self.eval_expr(index, env);
                UnitType::Unknown
            }
            ExprKind::List(items) => {
                for it in items {
                    let _ = self.eval_expr(it, env);
                }
                UnitType::Unknown
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    let _ = self.eval_expr(v, env);
                }
                UnitType::Unknown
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
                match (p, f) {
                    (UnitType::Known(d), _) | (_, UnitType::Known(d)) => UnitType::Known(d),
                    _ => UnitType::Unknown,
                }
            }
            ExprKind::Match { subject, arms } => {
                let _ = self.eval_expr(subject, env);
                for arm in arms {
                    let _ = self.eval_expr(&arm.body, env);
                }
                UnitType::Unknown
            }
            ExprKind::OptionalChain { target, .. } => {
                let _ = self.eval_expr(target, env);
                UnitType::Unknown
            }
            ExprKind::Closure { params, body } => {
                let mut child = env.clone();
                for p in params {
                    child.insert(p.clone(), UnitType::Unknown);
                }
                self.visit_block(body, &mut child);
                UnitType::Unknown
            }
            ExprKind::Bool(_) | ExprKind::String(_) | ExprKind::LeadingDot(_) => UnitType::Known(Dim::ZERO),
        }
    }
}

fn is_frame_name(name: &str) -> bool {
    name.ends_with("Frame") || name == "JointSpace"
}

fn check_spatial_frames(module: &Module, diags: &mut Vec<Diagnostic>) {
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut env = HashMap::new();
                let mut fc = FrameChecker { ret_frame: None, diags };
                fc.visit_block(&t.body, &mut env);
            }
            Item::Func(f) => {
                let mut env = HashMap::new();
                for p in &f.params {
                    if is_frame_name(&p.ty.name) {
                        env.insert(p.name.clone(), p.ty.name.clone());
                    }
                }
                let ret_frame = f
                    .return_type
                    .as_ref()
                    .filter(|t| is_frame_name(&t.name))
                    .map(|t| t.name.clone());
                let mut fc = FrameChecker { ret_frame, diags };
                fc.visit_block(&f.body, &mut env);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut env = HashMap::new();
                    for p in &f.params {
                        if is_frame_name(&p.ty.name) {
                            env.insert(p.name.clone(), p.ty.name.clone());
                        }
                    }
                    let ret_frame = f
                        .return_type
                        .as_ref()
                        .filter(|t| is_frame_name(&t.name))
                        .map(|t| t.name.clone());
                    let mut fc = FrameChecker { ret_frame, diags };
                    fc.visit_block(&f.body, &mut env);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) | Item::Route(_) => {}
        }
    }
}

struct FrameChecker<'a> {
    ret_frame: Option<String>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> FrameChecker<'a> {
    fn visit_block(&mut self, block: &Block, env: &mut HashMap<String, String>) {
        let mut scoped = env.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, env: &mut HashMap<String, String>) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let val_f = self.eval_expr(value, env);
                let ann_f = ty
                    .as_ref()
                    .filter(|t| is_frame_name(&t.name))
                    .map(|t| t.name.clone());
                match (ann_f, val_f) {
                    (Some(a), Some(v)) => {
                        if a != v {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0313",
                                    format!(
                                        "spatial frame mismatch in `{}`: expected `{}`, found `{}`",
                                        name, a, v
                                    ),
                                    value.span,
                                )
                                .with_hint(format!("apply `transform(..., to: {})` first", a)),
                            );
                        }
                        env.insert(name.clone(), a);
                    }
                    (Some(a), None) => {
                        env.insert(name.clone(), a);
                    }
                    (None, Some(v)) => {
                        env.insert(name.clone(), v);
                    }
                    (None, None) => {}
                }
            }
            Stmt::Assign { target, value, .. } => {
                let lf = self.eval_expr(target, env);
                let rf = self.eval_expr(value, env);
                if let (Some(l), Some(r)) = (lf, rf) {
                    if l != r {
                        self.diags.push(
                            Diagnostic::error(
                                "E0313",
                                format!("spatial frame mismatch in assignment: `{}` vs `{}`", l, r),
                                value.span,
                            )
                            .with_hint(format!("apply `transform(..., to: {})` first", l)),
                        );
                    }
                }
            }
            Stmt::Return { value: Some(v), .. } => {
                let vf = self.eval_expr(v, env);
                if let (Some(expected), Some(actual)) = (&self.ret_frame, vf) {
                    if expected != &actual {
                        self.diags.push(
                            Diagnostic::error(
                                "E0313",
                                format!(
                                    "return spatial frame mismatch: expected `{}`, found `{}`",
                                    expected, actual
                                ),
                                v.span,
                            )
                            .with_hint(format!("transform value to `{}` before returning", expected)),
                        );
                    }
                }
            }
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
            Stmt::Block(b) => {
                self.visit_block(b, env);
            }
            Stmt::For {
                start, end, body, ..
            } => {
                let _ = self.eval_expr(start, env);
                let _ = self.eval_expr(end, env);
                self.visit_block(body, env);
            }
            Stmt::While { cond, body, .. } => {
                let _ = self.eval_expr(cond, env);
                self.visit_block(body, env);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Send { value, target, .. } => {
                let _ = self.eval_expr(value, env);
                let _ = self.eval_expr(target, env);
            }
            Stmt::Return { value: None, .. } => {}
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr, env);
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr, env: &HashMap<String, String>) -> Option<String> {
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
                    (Some(lf), Some(rf)) => {
                        if lf != rf {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0313",
                                    format!(
                                        "untransformed spatial frame mismatch in `{}`: `{}` vs `{}`",
                                        op, lf, rf
                                    ),
                                    expr.span,
                                )
                                .with_hint(format!(
                                    "transform `{}` into `{}` using `transform(..., to: {})`",
                                    rf, lf, lf
                                )),
                            );
                        }
                        Some(lf)
                    }
                    (Some(f), None) | (None, Some(f)) => Some(f),
                    (None, None) => None,
                }
            }
            ExprKind::Call { callee, args } => {
                let leaf = match &callee.kind {
                    ExprKind::Ident(s) => Some(s.as_str()),
                    ExprKind::Member { member, .. } => Some(member.as_str()),
                    _ => None,
                };
                if leaf == Some("inFrame") {
                    for a in args {
                        if let ExprKind::Ident(f) = &a.value.kind {
                            if is_frame_name(f) {
                                return Some(f.clone());
                            }
                        }
                    }
                }
                if leaf == Some("transform") {
                    let mut from_f = None;
                    let mut to_f = None;
                    let src_f = match &callee.kind {
                        ExprKind::Member { target, .. } => self.eval_expr(target, env),
                        _ => args.first().and_then(|a| self.eval_expr(&a.value, env)),
                    };
                    for a in args {
                        if a.label.as_deref() == Some("from") {
                            if let ExprKind::Ident(f) = &a.value.kind {
                                from_f = Some(f.clone());
                            }
                        } else if a.label.as_deref() == Some("to") {
                            if let ExprKind::Ident(f) = &a.value.kind {
                                to_f = Some(f.clone());
                            }
                        }
                    }
                    if let (Some(sf), Some(ff)) = (&src_f, &from_f) {
                        if sf != ff {
                            self.diags.push(Diagnostic::error(
                                "E0313",
                                format!("`transform` source frame mismatch: value is in `{}`, not `{}`", sf, ff),
                                expr.span,
                            ));
                        }
                    }
                    if to_f.is_some() {
                        return to_f;
                    }
                }
                for a in args {
                    let _ = self.eval_expr(&a.value, env);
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
            } => self.eval_expr(primary, env).or_else(|| self.eval_expr(fallback, env)),
            _ => None,
        }
    }
}
