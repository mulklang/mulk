use std::collections::{HashMap, HashSet};

use mulk_ast::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum MlirType {
    Tensor(usize, usize, String),
    F64,
    I64,
}

impl MlirType {
    fn as_mlir(&self) -> String {
        match self {
            MlirType::Tensor(r, c, elem) => format!("tensor<{}x{}x{}>", r, c, elem),
            MlirType::F64 => "f64".to_string(),
            MlirType::I64 => "i64".to_string(),
        }
    }
}

pub fn emit_mlir(main_module: &Module, imported_modules: &[Module]) -> String {
    let mut g = MlirGen {
        out: String::new(),
        reg: 0,
        env: HashMap::new(),
    };
    g.emit(main_module, imported_modules);
    g.out
}

struct MlirGen {
    out: String,
    reg: usize,
    env: HashMap<String, (String, MlirType)>,
}

impl MlirGen {
    fn next_ssa(&mut self) -> String {
        self.reg += 1;
        format!("%{}", self.reg)
    }

    fn emit(&mut self, main_module: &Module, imported_modules: &[Module]) {
        let mod_name = main_module
            .path
            .as_ref()
            .map(|p| p.path.join("."))
            .unwrap_or_else(|| "mulk".to_string());
        self.out.push_str(&format!("module @{} {{\n", mod_name.replace('.', "_")));

        let mut emitted = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if emitted.insert(f.name.clone()) {
                        self.emit_func(f);
                    }
                }
            }
        }
        for item in &main_module.items {
            if let Item::Task(t) = item {
                self.emit_task(t);
            }
        }
        self.out.push_str("}\n");
    }

    fn emit_func(&mut self, f: &FuncDecl) {
        self.env.clear();
        self.reg = 0;
        let mut params = Vec::new();
        for p in &f.params {
            let ty = map_mlir_type(&p.ty);
            let ssa = format!("%arg_{}", p.name);
            params.push(format!("{}: {}", ssa, ty.as_mlir()));
            self.env.insert(p.name.clone(), (ssa, ty));
        }
        let ret_str = f
            .return_type
            .as_ref()
            .map(|t| format!(" -> {}", map_mlir_type(t).as_mlir()))
            .unwrap_or_default();
        self.out.push_str(&format!(
            "  func.func @{}({}){} {{\n",
            f.name,
            params.join(", "),
            ret_str
        ));
        let returned = self.emit_block(&f.body);
        if !returned && f.return_type.is_none() {
            self.out.push_str("    return\n");
        }
        self.out.push_str("  }\n");
    }

    fn emit_task(&mut self, t: &TaskDecl) {
        self.env.clear();
        self.reg = 0;
        let accel = t
            .allow
            .as_ref()
            .and_then(|a| a.iter().find(|c| c.starts_with("npu") || c.starts_with("gpu")))
            .cloned()
            .unwrap_or_else(|| "cpu".to_string());
        let mem = t.memory.as_deref().unwrap_or("default");
        self.out.push_str(&format!(
            "  func.func @mulk_task_{}() attributes {{mulk.accelerator = \"{}\", mulk.memory = \"{}\"}} {{\n",
            t.name, accel, mem
        ));
        if !self.emit_block(&t.body) {
            self.out.push_str("    return\n");
        }
        self.out.push_str("  }\n");
    }

    fn emit_block(&mut self, block: &Block) -> bool {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let { name, ty, value, .. } => {
                    let (ssa, inf) = self.emit_expr(value);
                    let final_ty = ty.as_ref().map(map_mlir_type).unwrap_or(inf);
                    self.env.insert(name.clone(), (ssa, final_ty));
                }
                Stmt::Return { value: Some(v), .. } => {
                    let (ssa, ty) = self.emit_expr(v);
                    self.out.push_str(&format!("    return {} : {}\n", ssa, ty.as_mlir()));
                    return true;
                }
                Stmt::Return { value: None, .. } => {
                    self.out.push_str("    return\n");
                    return true;
                }
                Stmt::Expr { expr, .. } | Stmt::Send { value: expr, .. } => {
                    let _ = self.emit_expr(expr);
                }
                _ => {}
            }
        }
        false
    }

    fn emit_expr(&mut self, expr: &Expr) -> (String, MlirType) {
        match &expr.kind {
            ExprKind::Ident(s) => self
                .env
                .get(s)
                .cloned()
                .unwrap_or_else(|| ("%c0".to_string(), MlirType::I64)),
            ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.emit_expr(inner),
            ExprKind::Call { callee, args } => {
                let leaf = match &callee.kind {
                    ExprKind::Ident(s) => Some(s.as_str()),
                    ExprKind::Member { member, .. } => Some(member.as_str()),
                    _ => None,
                };
                if leaf == Some("matmul") && args.len() == 2 {
                    let (a_ssa, a_ty) = self.emit_expr(&args[0].value);
                    let (b_ssa, b_ty) = self.emit_expr(&args[1].value);
                    if let (MlirType::Tensor(m, _, elem), MlirType::Tensor(_, n, _)) = (&a_ty, &b_ty) {
                        let out_ty = MlirType::Tensor(*m, *n, elem.clone());
                        let init = self.next_ssa();
                        let zero_c = self.next_ssa();
                        let filled = self.next_ssa();
                        let res = self.next_ssa();
                        self.out.push_str(&format!(
                            "    {} = tensor.empty() : {}\n",
                            init,
                            out_ty.as_mlir()
                        ));
                        self.out.push_str(&format!(
                            "    {} = arith.constant 0.0 : {}\n",
                            zero_c, elem
                        ));
                        self.out.push_str(&format!(
                            "    {} = linalg.fill ins({} : {}) outs({} : {}) -> {}\n",
                            filled,
                            zero_c,
                            elem,
                            init,
                            out_ty.as_mlir(),
                            out_ty.as_mlir()
                        ));
                        self.out.push_str(&format!(
                            "    {} = linalg.matmul ins({}, {} : {}, {}) outs({} : {}) -> {}\n",
                            res,
                            a_ssa,
                            b_ssa,
                            a_ty.as_mlir(),
                            b_ty.as_mlir(),
                            filled,
                            out_ty.as_mlir(),
                            out_ty.as_mlir()
                        ));
                        return (res, out_ty);
                    }
                }
                let c = self.next_ssa();
                self.out.push_str(&format!("    {} = arith.constant 0.0 : f64\n", c));
                (c, MlirType::F64)
            }
            ExprKind::Binary { op, left, right } => {
                let (ls, lt) = self.emit_expr(left);
                let (rs, _rt) = self.emit_expr(right);
                let out = self.next_ssa();
                let op_name = match op {
                    BinaryOp::Add => "arith.addf",
                    BinaryOp::Sub => "arith.subf",
                    BinaryOp::Mul => "arith.mulf",
                    BinaryOp::Div => "arith.divf",
                    _ => "arith.addf",
                };
                self.out.push_str(&format!(
                    "    {} = {} {}, {} : {}\n",
                    out,
                    op_name,
                    ls,
                    rs,
                    lt.as_mlir()
                ));
                (out, lt)
            }
            ExprKind::Int { raw, .. } => {
                let r = self.next_ssa();
                self.out
                    .push_str(&format!("    {} = arith.constant {} : i64\n", r, raw));
                (r, MlirType::I64)
            }
            ExprKind::Float { raw, .. } => {
                let r = self.next_ssa();
                self.out
                    .push_str(&format!("    {} = arith.constant {} : f64\n", r, raw));
                (r, MlirType::F64)
            }
            _ => {
                let r = self.next_ssa();
                self.out.push_str(&format!("    {} = arith.constant 0 : i64\n", r));
                (r, MlirType::I64)
            }
        }
    }
}

fn map_mlir_type(ty: &TypeExpr) -> MlirType {
    if ty.name == "Tensor" {
        let mut shape = (1usize, 1usize);
        let mut elem = "f16".to_string();
        for g in &ty.generics {
            match g {
                TypeArg::Shape(dims) if dims.len() == 2 => {
                    if let (DimArg::Const(r), DimArg::Const(c)) = (&dims[0], &dims[1]) {
                        shape = (*r, *c);
                    }
                }
                TypeArg::Type(t) => elem = t.name.clone(),
                _ => {}
            }
        }
        return MlirType::Tensor(shape.0, shape.1, elem);
    }
    if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
        return MlirType::F64;
    }
    match ty.name.as_str() {
        "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" => MlirType::F64,
        _ => MlirType::I64,
    }
}
