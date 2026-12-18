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

    #[allow(clippy::should_implement_trait)]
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

    #[allow(clippy::should_implement_trait)]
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
    Affine(Dim),
    Unknown,
    Unresolved,
}

pub fn is_affine_unit(unit: &str) -> bool {
    matches!(unit, "degC" | "degF" | "TempC" | "TempF")
}

/// Lookup `(SI_Dim, scale_to_si_base, offset_to_si_base)` for a physical unit suffix or type name.
pub fn lookup_unit_spec(unit: &str) -> Option<(Dim, f64, f64)> {
    match unit {
        // Length (base: meter)
        "m" | "Meters" => Some((Dim::new(1, 0, 0, 0, 0, 0), 1.0, 0.0)),
        "km" | "Kilometers" => Some((Dim::new(1, 0, 0, 0, 0, 0), 1000.0, 0.0)),
        "cm" => Some((Dim::new(1, 0, 0, 0, 0, 0), 0.01, 0.0)),
        "mm" | "Millimeters" => Some((Dim::new(1, 0, 0, 0, 0, 0), 0.001, 0.0)),
        // Mass (base: kilogram)
        "kg" | "Kilograms" => Some((Dim::new(0, 1, 0, 0, 0, 0), 1.0, 0.0)),
        "g" => Some((Dim::new(0, 1, 0, 0, 0, 0), 0.001, 0.0)),
        // Time (base: second)
        "s" | "Seconds" => Some((Dim::new(0, 0, 1, 0, 0, 0), 1.0, 0.0)),
        "ms" | "Milliseconds" => Some((Dim::new(0, 0, 1, 0, 0, 0), 0.001, 0.0)),
        "us" | "Microseconds" => Some((Dim::new(0, 0, 1, 0, 0, 0), 1e-6, 0.0)),
        "ns" | "Nanoseconds" => Some((Dim::new(0, 0, 1, 0, 0, 0), 1e-9, 0.0)),
        // Frequency (base: Hz)
        "Hz" | "Hertz" => Some((Dim::new(0, 0, -1, 0, 0, 0), 1.0, 0.0)),
        "kHz" => Some((Dim::new(0, 0, -1, 0, 0, 0), 1000.0, 0.0)),
        "MHz" => Some((Dim::new(0, 0, -1, 0, 0, 0), 1_000_000.0, 0.0)),
        // Electric Current (base: Ampere)
        "A" | "Amperes" => Some((Dim::new(0, 0, 0, 1, 0, 0), 1.0, 0.0)),
        "mA" => Some((Dim::new(0, 0, 0, 1, 0, 0), 0.001, 0.0)),
        // Temperature (displacement: Kelvin / DeltaC; affine point: degC / TempC, degF / TempF)
        "K" | "Kelvin" | "DeltaC" | "DeltaCelsius" => Some((Dim::new(0, 0, 0, 0, 1, 0), 1.0, 0.0)),
        "degC" | "TempC" => Some((Dim::new(0, 0, 0, 0, 1, 0), 1.0, 273.15)),
        "degF" | "TempF" => Some((
            Dim::new(0, 0, 0, 0, 1, 0),
            5.0 / 9.0,
            255.3722222222222,
        )),
        // Angle (base: radian)
        "rad" | "Radians" => Some((Dim::new(0, 0, 0, 0, 0, 1), 1.0, 0.0)),
        "deg" | "Degrees" => Some((
            Dim::new(0, 0, 0, 0, 0, 1),
            std::f64::consts::PI / 180.0,
            0.0,
        )),
        // Kinematics / Force / Torque / Energy / Power / Voltage
        "mPerS" => Some((Dim::new(1, 0, -1, 0, 0, 0), 1.0, 0.0)),
        "mPerS2" => Some((Dim::new(1, 0, -2, 0, 0, 0), 1.0, 0.0)),
        "radPerS" => Some((Dim::new(0, 0, -1, 0, 0, 1), 1.0, 0.0)),
        "N" | "Newtons" => Some((Dim::new(1, 1, -2, 0, 0, 0), 1.0, 0.0)),
        "Nm" | "NewtonMeters" => Some((Dim::new(2, 1, -2, 0, 0, 0), 1.0, 0.0)),
        "NmPerRad" => Some((Dim::new(2, 1, -2, 0, 0, -1), 1.0, 0.0)),
        "J" | "Joules" => Some((Dim::new(2, 1, -2, 0, 0, 0), 1.0, 0.0)),
        "W" | "Watts" => Some((Dim::new(2, 1, -3, 0, 0, 0), 1.0, 0.0)),
        "V" | "Volts" => Some((Dim::new(2, 1, -3, -1, 0, 0), 1.0, 0.0)),
        _ => None,
    }
}

pub fn lookup_unit_dim(unit: &str) -> Option<Dim> {
    lookup_unit_spec(unit).map(|(dim, _, _)| dim)
}

fn is_scalar_dimensionless_type(name: &str) -> bool {
    matches!(
        name,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "f16"
            | "f32"
            | "f64"
            | "Int"
            | "Float"
            | "Port"
            | "bool"
            | "Bool"
            | "str"
            | "Text"
    )
}

pub fn check_units(module: &Module, diags: &mut Vec<Diagnostic>) {
    check_units_program(module, &[], diags);
}

pub fn check_units_program(module: &Module, imported: &[Module], diags: &mut Vec<Diagnostic>) {
    check_spatial_frames(module, imported, diags);
    let mut func_rets: HashMap<String, (UnitType, String)> = HashMap::new();
    let mut func_params: HashMap<String, Vec<(UnitType, String)>> = HashMap::new();
    let mut record_fields: HashMap<String, HashMap<String, (UnitType, String)>> = HashMap::new();
    let resolve_ut = |ty: &TypeExpr| -> (UnitType, String) {
        if let Some(d) = lookup_unit_dim(&ty.name) {
            if is_affine_unit(&ty.name) {
                (UnitType::Affine(d), ty.name.clone())
            } else {
                (UnitType::Known(d), ty.name.clone())
            }
        } else if is_scalar_dimensionless_type(&ty.name) {
            (UnitType::Known(Dim::ZERO), ty.name.clone())
        } else {
            (UnitType::Unknown, ty.name.clone())
        }
    };
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    let rt = f
                        .return_type
                        .as_ref()
                        .map(&resolve_ut)
                        .unwrap_or_else(|| (UnitType::Known(Dim::ZERO), "void".to_string()));
                    func_rets.insert(f.name.clone(), rt);
                    let params: Vec<(UnitType, String)> =
                        f.params.iter().map(|p| resolve_ut(&p.ty)).collect();
                    func_params.insert(f.name.clone(), params);
                }
                Item::Record(r) => {
                    let mut flds = HashMap::new();
                    for fl in &r.fields {
                        flds.insert(fl.name.clone(), resolve_ut(&fl.ty));
                    }
                    record_fields.insert(r.name.clone(), flds);
                }
                _ => {}
            }
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                if let Some(every) = &t.every {
                    let mut env = HashMap::new();
                    let mut var_records = HashMap::new();
                    let mut checker = UnitChecker {
                        diags,
                        func_rets: &func_rets,
                        func_params: &func_params,
                        record_fields: &record_fields,
                        cur_ret: None,
                    };
                    let dim = checker.eval_expr(every, &mut env, &mut var_records);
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
                let mut var_records = HashMap::new();
                let mut checker = UnitChecker {
                    diags,
                    func_rets: &func_rets,
                    func_params: &func_params,
                    record_fields: &record_fields,
                    cur_ret: None,
                };
                checker.visit_block(&t.body, &mut env, &mut var_records);
            }
            Item::Func(f) => {
                let mut env = HashMap::new();
                let mut var_records = HashMap::new();
                for p in &f.params {
                    let (ut, _) = resolve_ut(&p.ty);
                    env.insert(p.name.clone(), ut);
                    if ut == UnitType::Unknown && record_fields.contains_key(&p.ty.name) {
                        var_records.insert(p.name.clone(), p.ty.name.clone());
                    }
                }
                let cur_ret = f.return_type.as_ref().map(&resolve_ut);
                let mut checker = UnitChecker {
                    diags,
                    func_rets: &func_rets,
                    func_params: &func_params,
                    record_fields: &record_fields,
                    cur_ret,
                };
                checker.visit_block(&f.body, &mut env, &mut var_records);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut env = HashMap::new();
                    let mut var_records = HashMap::new();
                    for p in &f.params {
                        let (ut, _) = resolve_ut(&p.ty);
                        env.insert(p.name.clone(), ut);
                        if ut == UnitType::Unknown && record_fields.contains_key(&p.ty.name) {
                            var_records.insert(p.name.clone(), p.ty.name.clone());
                        }
                    }
                    let cur_ret = f.return_type.as_ref().map(&resolve_ut);
                    let mut checker = UnitChecker {
                        diags,
                        func_rets: &func_rets,
                        func_params: &func_params,
                        record_fields: &record_fields,
                        cur_ret,
                    };
                    checker.visit_block(&f.body, &mut env, &mut var_records);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) => {}
            Item::Test(t) => {
                let mut env = HashMap::new();
                let mut var_records = HashMap::new();
                let mut checker = UnitChecker {
                    diags,
                    func_rets: &func_rets,
                    func_params: &func_params,
                    record_fields: &record_fields,
                    cur_ret: None,
                };
                checker.visit_block(&t.body, &mut env, &mut var_records);
            }
            Item::Route(rt) => {
                let mut env = HashMap::new();
                let mut var_records = HashMap::new();
                let mut checker = UnitChecker {
                    diags,
                    func_rets: &func_rets,
                    func_params: &func_params,
                    record_fields: &record_fields,
                    cur_ret: None,
                };
                checker.visit_block(&rt.body, &mut env, &mut var_records);
            }
        }
    }
}

struct UnitChecker<'a> {
    diags: &'a mut Vec<Diagnostic>,
    func_rets: &'a HashMap<String, (UnitType, String)>,
    func_params: &'a HashMap<String, Vec<(UnitType, String)>>,
    record_fields: &'a HashMap<String, HashMap<String, (UnitType, String)>>,
    cur_ret: Option<(UnitType, String)>,
}

impl<'a> UnitChecker<'a> {
    fn visit_block(
        &mut self,
        block: &Block,
        env: &mut HashMap<String, UnitType>,
        var_records: &mut HashMap<String, String>,
    ) {
        let mut scoped = env.clone();
        let mut scoped_recs = var_records.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped, &mut scoped_recs);
        }
    }

    fn visit_stmt(
        &mut self,
        stmt: &Stmt,
        env: &mut HashMap<String, UnitType>,
        var_records: &mut HashMap<String, String>,
    ) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let val_dim = self.eval_expr(value, env, var_records);
                if let ExprKind::RecordLit { name: rec_name, .. } = &value.kind {
                    var_records.insert(name.clone(), rec_name.clone());
                } else if let ExprKind::Call { callee, args } = &value.kind {
                    if let ExprKind::Ident(fn_n) = &callee.kind {
                        if matches!(fn_n.as_str(), "parse" | "tryParse" | "parseForm" | "parseEnv") {
                            if let Some(arg0) = args.first() {
                                if let ExprKind::Ident(rec_name) = &arg0.value.kind {
                                    if self.record_fields.contains_key(rec_name) {
                                        var_records.insert(name.clone(), rec_name.clone());
                                    }
                                }
                            }
                        }
                    }
                } else if let Some(t) = ty {
                    if self.record_fields.contains_key(&t.name) {
                        var_records.insert(name.clone(), t.name.clone());
                    }
                }
                let final_dim = if let Some(t) = ty {
                    if let Some(expected) = lookup_unit_dim(&t.name) {
                        let expected_ut = if is_affine_unit(&t.name) {
                            UnitType::Affine(expected)
                        } else {
                            UnitType::Known(expected)
                        };
                        match (expected_ut, val_dim) {
                            (UnitType::Affine(ed), UnitType::Affine(ad)) if ed == ad => {}
                            (UnitType::Affine(ed), UnitType::Known(ad))
                            | (UnitType::Known(ed), UnitType::Affine(ad)) if ed == ad => {
                                self.diags.push(Diagnostic::error(
                                    "E0311",
                                    format!(
                                        "affine unit mismatch in binding `{}`: cannot mix affine point and displacement `{}` without `toKelvin`/`toCelsius`",
                                        name, t.name
                                    ),
                                    value.span,
                                ));
                            }
                            (UnitType::Known(ed), UnitType::Known(ad)) if ed != ad => {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "unit mismatch in binding `{}`: expected `{}` ({}), found `{}`",
                                        name, t.name, expected, ad
                                    ),
                                    value.span,
                                ));
                            }
                            (UnitType::Affine(ed), UnitType::Affine(ad))
                            | (UnitType::Affine(ed), UnitType::Known(ad))
                            | (UnitType::Known(ed), UnitType::Affine(ad)) if ed != ad => {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "unit mismatch in binding `{}`: expected `{}` ({}), found `{}`",
                                        name, t.name, expected, ad
                                    ),
                                    value.span,
                                ));
                            }
                            _ => {}
                        }
                        expected_ut
                    } else if is_scalar_dimensionless_type(&t.name) {
                        if let UnitType::Known(actual) = val_dim {
                            if actual != Dim::ZERO {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "unit mismatch in binding `{}`: expected dimensionless `{}`, found `{}`",
                                        name, t.name, actual
                                    ),
                                    value.span,
                                ));
                            }
                        } else if let UnitType::Affine(actual) = val_dim {
                            self.diags.push(Diagnostic::error(
                                "E0311",
                                format!(
                                    "unit mismatch in binding `{}`: expected dimensionless `{}`, found affine `{}`",
                                    name, t.name, actual
                                ),
                                value.span,
                            ));
                        }
                        UnitType::Known(Dim::ZERO)
                    } else {
                        val_dim
                    }
                } else {
                    val_dim
                };
                env.insert(name.clone(), final_dim);
            }
            Stmt::Assign { target, value, .. } => {
                let val_dim = self.eval_expr(value, env, var_records);
                let target_dim = self.eval_expr(target, env, var_records);
                match (target_dim, val_dim) {
                    (UnitType::Known(td), UnitType::Known(vd)) if td != vd => {
                        self.diags.push(Diagnostic::error(
                            "E0310",
                            format!("cannot assign `{}` value to variable of dimension `{}`", vd, td),
                            value.span,
                        ));
                    }
                    (UnitType::Affine(td), UnitType::Known(vd))
                    | (UnitType::Known(td), UnitType::Affine(vd)) if td == vd => {
                        self.diags.push(Diagnostic::error(
                            "E0311",
                            "affine unit mismatch in assignment: convert via `toKelvin` or `toCelsius`",
                            value.span,
                        ));
                    }
                    (UnitType::Affine(td), UnitType::Affine(vd))
                    | (UnitType::Affine(td), UnitType::Known(vd))
                    | (UnitType::Known(td), UnitType::Affine(vd)) if td != vd => {
                        self.diags.push(Diagnostic::error(
                            "E0310",
                            format!("cannot assign `{}` value to variable of dimension `{}`", vd, td),
                            value.span,
                        ));
                    }
                    _ => {}
                }
            }
            Stmt::Send { value, target, .. } => {
                let _ = self.eval_expr(value, env, var_records);
                let _ = self.eval_expr(target, env, var_records);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    let actual_ut = self.eval_expr(v, env, var_records);
                    match (self.cur_ret.as_ref(), actual_ut) {
                        (Some((UnitType::Known(ed), ename)), UnitType::Known(ad))
                            if *ed != Dim::ZERO && ad != *ed =>
                        {
                            self.diags.push(Diagnostic::error(
                                "E0310",
                                format!(
                                    "return unit mismatch: expected `{}` ({}), found `{}`",
                                    ename, ed, ad
                                ),
                                v.span,
                            ));
                        }
                        (Some((UnitType::Affine(ed), ename)), UnitType::Known(ad))
                        | (Some((UnitType::Known(ed), ename)), UnitType::Affine(ad))
                            if ad == *ed =>
                        {
                            self.diags.push(Diagnostic::error(
                                "E0311",
                                format!(
                                    "affine return mismatch: `{}` requires explicit `toKelvin`/`toCelsius` conversion",
                                    ename
                                ),
                                v.span,
                            ));
                        }
                        (Some((UnitType::Affine(ed), ename)), UnitType::Affine(ad))
                        | (Some((UnitType::Affine(ed), ename)), UnitType::Known(ad))
                        | (Some((UnitType::Known(ed), ename)), UnitType::Affine(ad))
                            if ad != *ed =>
                        {
                            self.diags.push(Diagnostic::error(
                                "E0310",
                                format!(
                                    "return unit mismatch: expected `{}` ({}), found `{}`",
                                    ename, ed, ad
                                ),
                                v.span,
                            ));
                        }
                        _ => {}
                    }
                }
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let _ = self.eval_expr(start, env, var_records);
                let _ = self.eval_expr(end, env, var_records);
                let mut loop_env = env.clone();
                let mut loop_recs = var_records.clone();
                loop_env.insert(var.clone(), UnitType::Known(Dim::ZERO));
                self.visit_block(body, &mut loop_env, &mut loop_recs);
            }
            Stmt::ForEach {
                var, iter, body, ..
            } => {
                let _ = self.eval_expr(iter, env, var_records);
                let mut loop_env = env.clone();
                let mut loop_recs = var_records.clone();
                loop_env.insert(var.clone(), UnitType::Unknown);
                self.visit_block(body, &mut loop_env, &mut loop_recs);
            }
            Stmt::While { cond, body, .. } => {
                let _ = self.eval_expr(cond, env, var_records);
                let mut loop_env = env.clone();
                let mut loop_recs = var_records.clone();
                self.visit_block(body, &mut loop_env, &mut loop_recs);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let _ = self.eval_expr(cond, env, var_records);
                self.visit_block(then_block, env, var_records);
                if let Some(eb) = else_block {
                    self.visit_block(eb, env, var_records);
                }
            }
            Stmt::IfLet {
                expr,
                then_block,
                else_block,
                ..
            } => {
                let _ = self.eval_expr(expr, env, var_records);
                self.visit_block(then_block, env, var_records);
                if let Some(eb) = else_block {
                    self.visit_block(eb, env, var_records);
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    let _ = self.eval_expr(d, env, var_records);
                }
                self.visit_block(body, env, var_records);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                self.visit_block(b, env, var_records);
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr, env, var_records);
            }
        }
    }

    fn eval_expr(
        &mut self,
        expr: &Expr,
        env: &mut HashMap<String, UnitType>,
        var_records: &mut HashMap<String, String>,
    ) -> UnitType {
        match &expr.kind {
            ExprKind::Ident(name) => env.get(name).copied().unwrap_or(UnitType::Unresolved),
            ExprKind::Int { unit, .. } | ExprKind::Float { unit, .. } => match unit {
                Some(u) => {
                    if let Some(d) = lookup_unit_dim(u) {
                        if is_affine_unit(u) {
                            UnitType::Affine(d)
                        } else {
                            UnitType::Known(d)
                        }
                    } else {
                        self.diags.push(
                            Diagnostic::error(
                                "E0311",
                                format!("unknown physical unit suffix `{}`", u),
                                expr.span,
                            )
                            .with_hint("examples of valid SI units: `us`, `ms`, `s`, `m`, `km`, `mm`, `rad`, `Nm`, `NmPerRad`, `degC`, `degF`, `K`"),
                        );
                        UnitType::Unknown
                    }
                }
                None => UnitType::Known(Dim::ZERO),
            },
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.eval_expr(inner, env, var_records),
            ExprKind::Binary { op, left, right } => {
                let l = self.eval_expr(left, env, var_records);
                let r = self.eval_expr(right, env, var_records);
                match op {
                    BinaryOp::Add => match (l, r) {
                        (UnitType::Affine(_), UnitType::Affine(_)) => {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0311",
                                    "affine unit error in `+`: cannot add two absolute temperatures; add a temperature delta (`DeltaC` / `K`) instead",
                                    expr.span,
                                )
                                .with_hint("add a displacement such as `5.0.K` or `5.0.DeltaC` to a `degC`/`TempC` value"),
                            );
                            UnitType::Unknown
                        }
                        (UnitType::Affine(d), UnitType::Known(rd))
                        | (UnitType::Known(rd), UnitType::Affine(d)) => {
                            if d == rd {
                                UnitType::Affine(d)
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!("dimensional unit mismatch in `+`: cannot combine affine `{}` and `{}`", d, rd),
                                    expr.span,
                                ));
                                UnitType::Unknown
                            }
                        }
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
                        | (UnitType::Unknown, UnitType::Known(d)) => {
                            if d != Dim::ZERO {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "dimensional unit mismatch in `{}`: cannot combine `{}` with unknown dimension",
                                            op, d
                                        ),
                                        expr.span,
                                    )
                                    .with_hint("annotate the operand with an explicit SI unit before adding/subtracting"),
                                );
                            }
                            UnitType::Unknown
                        }
                        (UnitType::Known(_), UnitType::Unresolved)
                        | (UnitType::Unresolved, UnitType::Known(_)) => UnitType::Unresolved,
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Sub => match (l, r) {
                        (UnitType::Affine(ld), UnitType::Affine(rd)) => {
                            if ld == rd {
                                UnitType::Known(ld)
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!("dimensional unit mismatch in `-`: cannot subtract `{}` from `{}`", rd, ld),
                                    expr.span,
                                ));
                                UnitType::Unknown
                            }
                        }
                        (UnitType::Affine(ld), UnitType::Known(rd)) => {
                            if ld == rd {
                                UnitType::Affine(ld)
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!("dimensional unit mismatch in `-`: cannot subtract `{}` from affine `{}`", rd, ld),
                                    expr.span,
                                ));
                                UnitType::Unknown
                            }
                        }
                        (UnitType::Known(_), UnitType::Affine(_)) => {
                            self.diags.push(Diagnostic::error(
                                "E0311",
                                "affine unit error in `-`: cannot subtract an absolute temperature from a scalar or delta",
                                expr.span,
                            ));
                            UnitType::Unknown
                        }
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
                        | (UnitType::Unknown, UnitType::Known(d)) => {
                            if d != Dim::ZERO {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "dimensional unit mismatch in `{}`: cannot combine `{}` with unknown dimension",
                                            op, d
                                        ),
                                        expr.span,
                                    )
                                    .with_hint("annotate the operand with an explicit SI unit before adding/subtracting"),
                                );
                            }
                            UnitType::Unknown
                        }
                        (UnitType::Known(_), UnitType::Unresolved)
                        | (UnitType::Unresolved, UnitType::Known(_)) => UnitType::Unresolved,
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge => {
                        match (l, r) {
                            (UnitType::Known(ld), UnitType::Known(rd))
                            | (UnitType::Affine(ld), UnitType::Affine(rd))
                            | (UnitType::Affine(ld), UnitType::Known(rd))
                            | (UnitType::Known(ld), UnitType::Affine(rd)) if ld != rd => {
                                self.diags.push(Diagnostic::error(
                                    "E0310",
                                    format!(
                                        "dimensional unit mismatch in comparison `{}`: `{}` vs `{}`",
                                        op, ld, rd
                                    ),
                                    expr.span,
                                ));
                            }
                            _ => {}
                        }
                        UnitType::Known(Dim::ZERO)
                    }
                    BinaryOp::Mul => match (l, r) {
                        (UnitType::Affine(_), _) | (_, UnitType::Affine(_)) => {
                            self.diags.push(Diagnostic::error(
                                "E0311",
                                "affine unit error in `*`: cannot multiply an absolute temperature; convert via `toKelvin(t)` or subtract to get a delta first",
                                expr.span,
                            ));
                            UnitType::Unknown
                        }
                        (UnitType::Known(ld), UnitType::Known(rd)) => UnitType::Known(ld.mul(rd)),
                        (UnitType::Known(d), UnitType::Unknown)
                        | (UnitType::Unknown, UnitType::Known(d)) => {
                            if d != Dim::ZERO {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "dimensional unit error in `{}`: cannot multiply `{}` by unknown unit",
                                            op, d
                                        ),
                                        expr.span,
                                    ),
                                );
                            }
                            UnitType::Unknown
                        }
                        (UnitType::Known(_), UnitType::Unresolved)
                        | (UnitType::Unresolved, UnitType::Known(_)) => UnitType::Unresolved,
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Div => match (l, r) {
                        (UnitType::Affine(_), _) | (_, UnitType::Affine(_)) => {
                            self.diags.push(Diagnostic::error(
                                "E0311",
                                "affine unit error in `/`: cannot divide an absolute temperature; convert via `toKelvin(t)` or subtract to get a delta first",
                                expr.span,
                            ));
                            UnitType::Unknown
                        }
                        (UnitType::Known(ld), UnitType::Known(rd)) => UnitType::Known(ld.div(rd)),
                        (UnitType::Known(d), UnitType::Unknown)
                        | (UnitType::Unknown, UnitType::Known(d)) => {
                            if d != Dim::ZERO {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "dimensional unit error in `{}`: cannot divide `{}` with unknown unit",
                                            op, d
                                        ),
                                        expr.span,
                                    ),
                                );
                            }
                            UnitType::Unknown
                        }
                        (UnitType::Known(_), UnitType::Unresolved)
                        | (UnitType::Unresolved, UnitType::Known(_)) => UnitType::Unresolved,
                        _ => UnitType::Unknown,
                    },
                    BinaryOp::Mod | BinaryOp::And | BinaryOp::Or => UnitType::Known(Dim::ZERO),
                }
            }
            ExprKind::Call { callee, args } => {
                let _ = self.eval_expr(callee, env, var_records);
                let mut arg_dims = Vec::new();
                for arg in args {
                    arg_dims.push((
                        arg.label.as_deref(),
                        self.eval_expr(&arg.value, env, var_records),
                        arg.value.span,
                    ));
                }

                // Special-case `.limit(between: lo, and: hi)`: bounds must share identical SI dimensions
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(h) = &target.kind {
                        if h == "canBus" && member == "jointAngles" {
                            return UnitType::Known(Dim::new(0, 0, 0, 0, 0, 1));
                        }
                    }
                    if member == "limit" && arg_dims.len() == 2 {
                        let t_dim = self.eval_expr(target, env, var_records);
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
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if fn_name == "toKelvin" && arg_dims.len() == 1 {
                        return UnitType::Known(Dim::new(0, 0, 0, 0, 1, 0));
                    }
                    if fn_name == "toCelsius" && arg_dims.len() == 1 {
                        return UnitType::Known(Dim::ZERO);
                    }
                    if let Some(expected_params) = self.func_params.get(fn_name) {
                        for ((_, actual_ut, arg_span), (expected_ut, expected_name)) in
                            arg_dims.iter().zip(expected_params.iter())
                        {
                            match (*expected_ut, *actual_ut) {
                                (UnitType::Known(ed), UnitType::Known(ad))
                                    if ed != Dim::ZERO && ad != ed =>
                                {
                                    self.diags.push(Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "unit mismatch in argument to `{}`: expected `{}` ({}), found `{}`",
                                            fn_name, expected_name, ed, ad
                                        ),
                                        *arg_span,
                                    ));
                                }
                                (UnitType::Affine(ed), UnitType::Known(ad))
                                | (UnitType::Known(ed), UnitType::Affine(ad))
                                    if ed == ad =>
                                {
                                    self.diags.push(Diagnostic::error(
                                        "E0311",
                                        format!(
                                            "affine unit mismatch in argument to `{}`: expected `{}`, convert with `toKelvin`/`toCelsius`",
                                            fn_name, expected_name
                                        ),
                                        *arg_span,
                                    ));
                                }
                                (UnitType::Affine(ed), UnitType::Affine(ad))
                                | (UnitType::Affine(ed), UnitType::Known(ad))
                                | (UnitType::Known(ed), UnitType::Affine(ad))
                                    if ad != ed =>
                                {
                                    self.diags.push(Diagnostic::error(
                                        "E0310",
                                        format!(
                                            "unit mismatch in argument to `{}`: expected `{}` ({}), found `{}`",
                                            fn_name, expected_name, ed, ad
                                        ),
                                        *arg_span,
                                    ));
                                }
                                _ => {}
                            }
                        }
                    }
                    if let Some((rt, _)) = self.func_rets.get(fn_name) {
                        return *rt;
                    }
                }
                UnitType::Unknown
            }
            ExprKind::Member { target, member } => {
                let _ = self.eval_expr(target, env, var_records);
                if let ExprKind::Ident(var) = &target.kind {
                    if let Some(rec) = var_records.get(var) {
                        if let Some(flds) = self.record_fields.get(rec) {
                            if let Some((ut, _)) = flds.get(member) {
                                return *ut;
                            }
                        }
                    }
                }
                UnitType::Unknown
            }
            ExprKind::Index { target, index } => {
                let _ = self.eval_expr(target, env, var_records);
                let _ = self.eval_expr(index, env, var_records);
                UnitType::Unknown
            }
            ExprKind::List(items) => {
                for it in items {
                    let _ = self.eval_expr(it, env, var_records);
                }
                UnitType::Unknown
            }
            ExprKind::RecordLit { name, fields } => {
                let flds_opt = self.record_fields.get(name);
                for (fname, v) in fields {
                    let actual_ut = self.eval_expr(v, env, var_records);
                    if let Some(flds) = flds_opt {
                        if let Some((UnitType::Known(ed), ename)) = flds.get(fname) {
                            if *ed != Dim::ZERO {
                                if let UnitType::Known(ad) = actual_ut {
                                    if ad != *ed {
                                        self.diags.push(Diagnostic::error(
                                            "E0310",
                                            format!(
                                                "unit mismatch in field `{}.{}`: expected `{}` ({}), found `{}`",
                                                name, fname, ename, ed, ad
                                            ),
                                            v.span,
                                        ));
                                    }
                                }
                            }
                        }
                    }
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
                let p = self.eval_expr(primary, env, var_records);
                let f = self.eval_expr(fallback, env, var_records);
                match (p, f) {
                    (UnitType::Known(d), _) | (_, UnitType::Known(d)) => UnitType::Known(d),
                    _ => UnitType::Unknown,
                }
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let _ = self.eval_expr(cond, env, var_records);
                let t = self.eval_expr(then_expr, env, var_records);
                let e = self.eval_expr(else_expr, env, var_records);
                match (t, e) {
                    (UnitType::Known(d), _) | (_, UnitType::Known(d)) => UnitType::Known(d),
                    _ => UnitType::Unknown,
                }
            }
            ExprKind::Match { subject, arms } => {
                let _ = self.eval_expr(subject, env, var_records);
                for arm in arms {
                    let mut arm_env = env.clone();
                    let mut arm_recs = var_records.clone();
                    for b in &arm.bindings {
                        arm_env.insert(b.clone(), UnitType::Known(Dim::ZERO));
                    }
                    let _ = self.eval_expr(&arm.body, &mut arm_env, &mut arm_recs);
                }
                UnitType::Unknown
            }
            ExprKind::OptionalChain { target, .. } => {
                let _ = self.eval_expr(target, env, var_records);
                UnitType::Unknown
            }
            ExprKind::Closure { params, body, .. } => {
                let mut child = env.clone();
                let mut child_recs = var_records.clone();
                for p in params {
                    child.insert(p.clone(), UnitType::Unknown);
                }
                self.visit_block(body, &mut child, &mut child_recs);
                UnitType::Unknown
            }
            ExprKind::Block(body) => {
                let mut child = env.clone();
                let mut child_recs = var_records.clone();
                self.visit_block(body, &mut child, &mut child_recs);
                UnitType::Unknown
            }
            ExprKind::Bool(_) | ExprKind::String(_) | ExprKind::LeadingDot(_) => UnitType::Known(Dim::ZERO),
        }
    }
}

fn is_frame_name(name: &str) -> bool {
    name.ends_with("Frame") || name == "JointSpace"
}

fn check_spatial_frames(module: &Module, imported: &[Module], diags: &mut Vec<Diagnostic>) {
    let mut func_frames: HashMap<String, (Vec<Option<String>>, Option<String>)> = HashMap::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                let pf: Vec<Option<String>> = f
                    .params
                    .iter()
                    .map(|p| is_frame_name(&p.ty.name).then(|| p.ty.name.clone()))
                    .collect();
                let rf = f
                    .return_type
                    .as_ref()
                    .filter(|t| is_frame_name(&t.name))
                    .map(|t| t.name.clone());
                func_frames.insert(f.name.clone(), (pf, rf));
            }
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut env = HashMap::new();
                let mut fc = FrameChecker {
                    ret_frame: None,
                    func_frames: &func_frames,
                    diags,
                };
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
                let mut fc = FrameChecker {
                    ret_frame,
                    func_frames: &func_frames,
                    diags,
                };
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
                    let mut fc = FrameChecker {
                        ret_frame,
                        func_frames: &func_frames,
                        diags,
                    };
                    fc.visit_block(&f.body, &mut env);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) | Item::Route(_) => {}
        }
    }
}

struct FrameChecker<'a> {
    ret_frame: Option<String>,
    func_frames: &'a HashMap<String, (Vec<Option<String>>, Option<String>)>,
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
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                self.visit_block(b, env);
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
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if let Some((param_frames, ret_frame)) = self.func_frames.get(fn_name) {
                        for (idx, a) in args.iter().enumerate() {
                            let actual_f = self.eval_expr(&a.value, env);
                            if let (Some(Some(exp_f)), Some(act_f)) =
                                (param_frames.get(idx), actual_f)
                            {
                                if exp_f != &act_f {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0313",
                                            format!(
                                                "spatial frame mismatch in call to `{}`: expected `{}`, found `{}`",
                                                fn_name, exp_f, act_f
                                            ),
                                            a.value.span,
                                        )
                                        .with_hint(format!(
                                            "transform argument `{}` into `{}` via `transform(..., to: {})`",
                                            act_f, exp_f, exp_f
                                        )),
                                    );
                                }
                            }
                        }
                        return ret_frame.clone();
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
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let _ = self.eval_expr(cond, env);
                self.eval_expr(then_expr, env).or_else(|| self.eval_expr(else_expr, env))
            }
            _ => None,
        }
    }
}
