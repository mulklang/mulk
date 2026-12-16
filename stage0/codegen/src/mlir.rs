use std::collections::{HashMap, HashSet};

use mulk_ast::*;

use crate::ssa::{
    lower_and_verify_ssa, SsaBinOp, SsaFunction, SsaInstr, SsaModule, SsaReg, SsaTerm, SsaType,
    SsaUnaryOp,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum MlirType {
    Tensor(usize, usize, String),
    F64,
    I64,
    Bool,
}

impl MlirType {
    fn as_mlir(&self) -> String {
        match self {
            MlirType::Tensor(r, c, elem) => format!("tensor<{}x{}x{}>", r, c, elem),
            MlirType::F64 => "f64".to_string(),
            MlirType::I64 => "i64".to_string(),
            MlirType::Bool => "i1".to_string(),
        }
    }
}

pub fn emit_mlir(main_module: &Module, imported_modules: &[Module]) -> String {
    let ir = crate::ir::verify_backend_ir(main_module, imported_modules, None);
    let ssa = lower_and_verify_ssa(main_module, imported_modules, &ir).unwrap_or_default();
    let mut g = MlirGen {
        out: String::new(),
        reg: 0,
        env: HashMap::new(),
        ir_fn_names: ir.funcs.iter().map(|f| f.name.clone()).collect(),
        ir_ret_tys: ir.funcs.iter().map(|f| (f.name.clone(), f.ret.clone())).collect(),
        ir_fn_sigs: HashMap::new(),
        ssa,
    };
    g.emit(main_module, imported_modules, &ir);
    g.out
}

struct MlirGen {
    out: String,
    reg: usize,
    env: HashMap<String, (String, MlirType)>,
    ir_fn_names: HashSet<String>,
    ir_ret_tys: HashMap<String, crate::ir::IrType>,
    ir_fn_sigs: HashMap<String, (Vec<MlirType>, Option<MlirType>)>,
    ssa: SsaModule,
}

impl MlirGen {
    fn next_ssa(&mut self) -> String {
        self.reg += 1;
        format!("%{}", self.reg)
    }

    fn emit(&mut self, main_module: &Module, imported_modules: &[Module], ir: &crate::ir::IrModule) {
        self.out.push_str("#map_id = affine_map<(d0, d1) -> (d0, d1)>\n");
        self.out.push_str(&format!(
            "module @{} attributes {{mulk.target = \"{}\", mulk.schedule = \"gpu_shared_16x16\"}} {{\n",
            ir.name.replace('.', "_"),
            ir.target_triple
        ));

        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if self.ir_fn_names.contains(&f.name) {
                        let p_tys = f.params.iter().map(|p| map_mlir_type(&p.ty)).collect();
                        let r_ty = f.return_type.as_ref().map(map_mlir_type);
                        self.ir_fn_sigs.insert(f.name.clone(), (p_tys, r_ty));
                    }
                }
            }
        }

        let mut emitted = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if self.ir_fn_names.contains(&f.name) && emitted.insert(f.name.clone()) {
                        self.emit_func(f);
                    }
                }
            }
        }
        for item in &main_module.items {
            if let Item::Task(t) = item {
                self.emit_task(t, ir);
            }
        }
        let mut cls_names: Vec<String> = self
            .ssa
            .funcs
            .iter()
            .filter(|(_, f)| f.is_closure)
            .map(|(n, _)| n.clone())
            .collect();
        cls_names.sort();
        for cname in cls_names {
            if let Some(sfn) = self.ssa.func(&cname).cloned() {
                if Self::ssa_mlir_eligible(&sfn) {
                    self.emit_ssa_func(&sfn);
                }
            }
        }
        self.out.push_str("}\n");
    }

    fn ssa_mlir_ty(&self, ty: SsaType) -> String {
        match ty {
            SsaType::I64 => "i64".to_string(),
            SsaType::F64 => "f64".to_string(),
            SsaType::Bool => "i1".to_string(),
            SsaType::Str | SsaType::Array(_) => "!llvm.ptr".to_string(),
            SsaType::Void => "none".to_string(),
            SsaType::Record(id) => {
                if let Some(rec) = self.ssa.records.get(id as usize) {
                    if rec.fields.is_empty() {
                        "!llvm.struct<(i8)>".to_string()
                    } else {
                        let fs: Vec<String> =
                            rec.fields.iter().map(|(_, ft)| self.ssa_mlir_ty(*ft)).collect();
                        format!("!llvm.struct<({})>", fs.join(", "))
                    }
                } else {
                    "!llvm.struct<(i64)>".to_string()
                }
            }
            SsaType::Enum(_) => "!llvm.struct<(i64, !llvm.ptr)>".to_string(),
            SsaType::Fn(_) => "!llvm.struct<(!llvm.ptr, !llvm.ptr)>".to_string(),
            SsaType::Opt(id) => {
                let inner = self.ssa.opts.get(id as usize).copied().unwrap_or(SsaType::I64);
                format!("!llvm.struct<(i1, {})>", self.ssa_mlir_ty(inner))
            }
            SsaType::Bytes | SsaType::AtomicI64 => "!llvm.ptr".to_string(),
        }
    }

    fn ssa_mlir_eligible(func: &SsaFunction) -> bool {
        let ok_ty = |t: SsaType| {
            matches!(
                t,
                SsaType::I64 | SsaType::F64 | SsaType::Bool | SsaType::Void | SsaType::Str
            )
        };
        ok_ty(func.ret_ty)
            && func.params.iter().all(|(_, t)| ok_ty(*t))
            && func.locals.iter().all(|(_, t)| ok_ty(*t))
            && !func.blocks.iter().any(|bb| {
                bb.instrs.iter().any(|i| {
                    matches!(
                        i,
                        SsaInstr::ConstStr { .. }
                            | SsaInstr::RecordLit { .. }
                            | SsaInstr::FieldGet { .. }
                            | SsaInstr::FieldSet { .. }
                            | SsaInstr::EnumConstruct { .. }
                            | SsaInstr::EnumTag { .. }
                            | SsaInstr::EnumFieldGet { .. }
                            | SsaInstr::ArrayLit { .. }
                            | SsaInstr::ListNew { .. }
                            | SsaInstr::ArrayLen { .. }
                            | SsaInstr::ArrayGet { .. }
                            | SsaInstr::ArraySet { .. }
                            | SsaInstr::ListPush { .. }
                            | SsaInstr::ClosureMake { .. }
                            | SsaInstr::ClosureCall { .. }
                            | SsaInstr::OptNone { .. }
                            | SsaInstr::OptSome { .. }
                            | SsaInstr::OptIsSome { .. }
                            | SsaInstr::OptUnwrap { .. }
                            | SsaInstr::BytesNew { .. }
                            | SsaInstr::BytesPush { .. }
                            | SsaInstr::BytesLen { .. }
                            | SsaInstr::BytesGet { .. }
                            | SsaInstr::BytesSet { .. }
                            | SsaInstr::AtomicNew { .. }
                            | SsaInstr::AtomicLoad { .. }
                            | SsaInstr::AtomicStore { .. }
                            | SsaInstr::AtomicAdd { .. }
                    )
                })
            })
    }

    fn emit_ssa_func(&mut self, func: &SsaFunction) {
        self.reg = 0;
        let ps: Vec<String> = func
            .params
            .iter()
            .enumerate()
            .map(|(i, (_, t))| format!("%arg_{i}: {}", self.ssa_mlir_ty(*t)))
            .collect();
        let ret_str = if func.ret_ty == SsaType::Void {
            String::new()
        } else {
            format!(" -> {}", self.ssa_mlir_ty(func.ret_ty))
        };
        let fname = if func.is_task {
            format!("mulk_task_{}", func.name)
        } else {
            func.name.clone()
        };
        self.out.push_str(&format!(
            "  // MulkIR-SSA v0.3 lowered CFG\n  func.func @{fname}({}){} {{\n",
            ps.join(", "),
            ret_str
        ));
        let mut reg_tys: HashMap<SsaReg, SsaType> = HashMap::new();
        for (bi, bb) in func.blocks.iter().enumerate() {
            if bi == 0 {
                self.out.push_str("  ^entry:\n");
                for (slot, (_, sty)) in func.locals.iter().enumerate() {
                    let mt = self.ssa_mlir_ty(*sty);
                    self.out.push_str(&format!(
                        "    %slot_{slot} = memref.alloca() : memref<{mt}>\n"
                    ));
                    if slot < func.params.len() {
                        self.out.push_str(&format!(
                            "    memref.store %arg_{slot}, %slot_{slot}[] : memref<{mt}>\n"
                        ));
                    }
                }
            } else {
                self.out
                    .push_str(&format!("  ^bb_{}_{}:\n", bb.id, bb.label));
            }
            for instr in &bb.instrs {
                match instr {
                    SsaInstr::ConstInt { dst, val } => {
                        self.out
                            .push_str(&format!("    %r{dst} = arith.constant {val} : i64\n"));
                        reg_tys.insert(*dst, SsaType::I64);
                    }
                    SsaInstr::ConstFloat { dst, val } => {
                        self.out.push_str(&format!(
                            "    %r{dst} = arith.constant {val:.12e} : f64\n"
                        ));
                        reg_tys.insert(*dst, SsaType::F64);
                    }
                    SsaInstr::ConstBool { dst, val } => {
                        self.out.push_str(&format!(
                            "    %r{dst} = arith.constant {} : i1\n",
                            if *val { "true" } else { "false" }
                        ));
                        reg_tys.insert(*dst, SsaType::Bool);
                    }
                    SsaInstr::IntToFloat { dst, src } => {
                        self.out
                            .push_str(&format!("    %r{dst} = arith.sitofp %r{src} : i64 to f64\n"));
                        reg_tys.insert(*dst, SsaType::F64);
                    }
                    SsaInstr::LoadLocal { dst, slot, ty } => {
                        let mt = self.ssa_mlir_ty(*ty);
                        self.out.push_str(&format!(
                            "    %r{dst} = memref.load %slot_{slot}[] : memref<{mt}>\n"
                        ));
                        reg_tys.insert(*dst, *ty);
                    }
                    SsaInstr::StoreLocal { slot, val, ty } => {
                        let mt = self.ssa_mlir_ty(*ty);
                        self.out.push_str(&format!(
                            "    memref.store %r{val}, %slot_{slot}[] : memref<{mt}>\n"
                        ));
                    }
                    SsaInstr::BinOp {
                        dst,
                        op,
                        lhs,
                        rhs,
                        ty,
                    } => {
                        let is_flt = *ty == SsaType::F64;
                        let mop = match (op, is_flt) {
                            (SsaBinOp::Add, false) => "arith.addi",
                            (SsaBinOp::Sub, false) => "arith.subi",
                            (SsaBinOp::Mul, false) => "arith.muli",
                            (SsaBinOp::Div, false) => "arith.divsi",
                            (SsaBinOp::Mod, false) => "arith.remsi",
                            (SsaBinOp::Add, true) => "arith.addf",
                            (SsaBinOp::Sub, true) => "arith.subf",
                            (SsaBinOp::Mul, true) => "arith.mulf",
                            (SsaBinOp::Div, true) => "arith.divf",
                            (SsaBinOp::Eq, false) => "arith.cmpi eq,",
                            (SsaBinOp::Ne, false) => "arith.cmpi ne,",
                            (SsaBinOp::Lt, false) => "arith.cmpi slt,",
                            (SsaBinOp::Le, false) => "arith.cmpi sle,",
                            (SsaBinOp::Gt, false) => "arith.cmpi sgt,",
                            (SsaBinOp::Ge, false) => "arith.cmpi sge,",
                            (SsaBinOp::Eq, true) => "arith.cmpf oeq,",
                            (SsaBinOp::Ne, true) => "arith.cmpf one,",
                            (SsaBinOp::Lt, true) => "arith.cmpf olt,",
                            (SsaBinOp::Le, true) => "arith.cmpf ole,",
                            (SsaBinOp::Gt, true) => "arith.cmpf ogt,",
                            (SsaBinOp::Ge, true) => "arith.cmpf oge,",
                            (SsaBinOp::And, _) => "arith.andi",
                            (SsaBinOp::Or, _) => "arith.ori",
                            _ => "arith.addi",
                        };
                        let mt = self.ssa_mlir_ty(*ty);
                        self.out
                            .push_str(&format!("    %r{dst} = {mop} %r{lhs}, %r{rhs} : {mt}\n"));
                        let out_ty = if matches!(
                            op,
                            SsaBinOp::Eq
                                | SsaBinOp::Ne
                                | SsaBinOp::Lt
                                | SsaBinOp::Le
                                | SsaBinOp::Gt
                                | SsaBinOp::Ge
                                | SsaBinOp::And
                                | SsaBinOp::Or
                        ) {
                            SsaType::Bool
                        } else {
                            *ty
                        };
                        reg_tys.insert(*dst, out_ty);
                    }
                    SsaInstr::UnaryOp { dst, op, src, ty } => {
                        match op {
                            SsaUnaryOp::Neg if *ty == SsaType::F64 => {
                                self.out
                                    .push_str(&format!("    %r{dst} = arith.negf %r{src} : f64\n"));
                            }
                            SsaUnaryOp::Neg => {
                                let z = self.next_ssa();
                                self.out.push_str(&format!(
                                    "    {z} = arith.constant 0 : i64\n    %r{dst} = arith.subi {z}, %r{src} : i64\n"
                                ));
                            }
                            SsaUnaryOp::Not => {
                                let t = self.next_ssa();
                                self.out.push_str(&format!(
                                    "    {t} = arith.constant true : i1\n    %r{dst} = arith.xori %r{src}, {t} : i1\n"
                                ));
                            }
                        }
                        reg_tys.insert(*dst, *ty);
                    }
                    SsaInstr::Call {
                        dst,
                        callee,
                        args,
                        ret_ty,
                    } => {
                        let a_s: Vec<String> = args.iter().map(|r| format!("%r{r}")).collect();
                        let a_tys: Vec<String> = args
                            .iter()
                            .map(|r| self.ssa_mlir_ty(reg_tys.get(r).copied().unwrap_or(SsaType::I64)))
                            .collect();
                        let r_mt = self.ssa_mlir_ty(*ret_ty);
                        if let Some(d) = dst {
                            self.out.push_str(&format!(
                                "    %r{d} = func.call @{callee}({}) : ({}) -> {r_mt}\n",
                                a_s.join(", "),
                                a_tys.join(", ")
                            ));
                            reg_tys.insert(*d, *ret_ty);
                        } else {
                            self.out.push_str(&format!(
                                "    func.call @{callee}({}) : ({}) -> ()\n",
                                a_s.join(", "),
                                a_tys.join(", ")
                            ));
                        }
                    }
                    _ => {}
                }
            }
            let bb_lbl = |id: usize| -> String {
                if id == 0 {
                    "^entry".to_string()
                } else {
                    format!("^bb_{}_{}", func.blocks[id].id, func.blocks[id].label)
                }
            };
            match &bb.term {
                SsaTerm::Jump { target } => {
                    self.out
                        .push_str(&format!("    cf.br {}\n", bb_lbl(*target)));
                }
                SsaTerm::Branch {
                    cond,
                    then_bb,
                    else_bb,
                } => {
                    self.out.push_str(&format!(
                        "    cf.cond_br %r{cond}, {}, {}\n",
                        bb_lbl(*then_bb),
                        bb_lbl(*else_bb)
                    ));
                }
                SsaTerm::Switch {
                    scrutinee,
                    cases,
                    default_bb,
                } => {
                    let cs: Vec<String> = cases
                        .iter()
                        .map(|(v, t)| format!("{v}: {}", bb_lbl(*t)))
                        .collect();
                    self.out.push_str(&format!(
                        "    cf.switch %r{scrutinee} : i64, [\n      default: {}{}\n    ]\n",
                        bb_lbl(*default_bb),
                        if cs.is_empty() {
                            String::new()
                        } else {
                            format!(",\n      {}", cs.join(",\n      "))
                        }
                    ));
                }
                SsaTerm::Return { val: Some(r) } => {
                    let rt = self.ssa_mlir_ty(func.ret_ty);
                    self.out
                        .push_str(&format!("    return %r{r} : {rt}\n"));
                }
                SsaTerm::Return { val: None } | SsaTerm::Unreachable => {
                    self.out.push_str("    return\n");
                }
            }
        }
        self.out.push_str("  }\n");
    }

    fn emit_func(&mut self, f: &FuncDecl) {
        if !block_has_for_or_if(&f.body) {
            if let Some(sfn) = self.ssa.func(&f.name).cloned() {
                if Self::ssa_mlir_eligible(&sfn) {
                    self.emit_ssa_func(&sfn);
                    return;
                }
            }
        }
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

    fn emit_task(&mut self, t: &TaskDecl, ir: &crate::ir::IrModule) {
        if !block_has_for_or_if(&t.body) {
            if let Some(sfn) = self.ssa.task(&t.name).cloned() {
                if Self::ssa_mlir_eligible(&sfn) {
                    self.emit_ssa_func(&sfn);
                    return;
                }
            }
        }
        self.env.clear();
        self.reg = 0;
        let ir_task = ir.tasks.iter().find(|it| it.name == t.name);
        let accel = t
            .allow
            .as_ref()
            .and_then(|a| a.iter().find(|c| c.starts_with("npu") || c.starts_with("gpu")))
            .cloned()
            .unwrap_or_else(|| "cpu".to_string());
        let mem = if ir_task.is_some_and(|it| it.no_heap) {
            "noHeap"
        } else {
            t.memory.as_deref().unwrap_or("default")
        };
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
                Stmt::Assign { target, value, .. } => {
                    let (ssa, inf) = self.emit_expr(value);
                    if let ExprKind::Ident(n) = &target.kind {
                        let cur_ty = self.env.get(n).map(|p| p.1.clone()).unwrap_or(inf);
                        self.env.insert(n.clone(), (ssa, cur_ty));
                    }
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    let (cs, _) = self.emit_expr(cond);
                    let c_zero = self.next_ssa();
                    let c_bool = self.next_ssa();
                    self.out.push_str(&format!("    {} = arith.constant 0 : i64\n", c_zero));
                    self.out.push_str(&format!("    {} = arith.cmpi ne, {}, {} : i64\n", c_bool, cs, c_zero));
                    self.out.push_str(&format!("    scf.if {} {{\n", c_bool));
                    let _ = self.emit_block(then_block);
                    if let Some(eb) = else_block {
                        self.out.push_str("    } else {\n");
                        let _ = self.emit_block(eb);
                    }
                    self.out.push_str("    }\n");
                }
                Stmt::For { var, start, end, body, .. } => {
                    let (s_ssa, _) = self.emit_expr(start);
                    let (e_ssa, _) = self.emit_expr(end);
                    let s_idx = self.next_ssa();
                    let e_idx = self.next_ssa();
                    let step = self.next_ssa();
                    self.out.push_str(&format!("    {} = arith.index_cast {} : i64 to index\n", s_idx, s_ssa));
                    self.out.push_str(&format!("    {} = arith.index_cast {} : i64 to index\n", e_idx, e_ssa));
                    self.out.push_str(&format!("    {} = arith.constant 1 : index\n", step));
                    self.out.push_str(&format!("    scf.for %iv_{} = {} to {} step {} {{\n", var, s_idx, e_idx, step));
                    let iv_i64 = self.next_ssa();
                    self.out.push_str(&format!("      {} = arith.index_cast %iv_{} : index to i64\n", iv_i64, var));
                    self.env.insert(var.clone(), (iv_i64, MlirType::I64));
                    let _ = self.emit_block(body);
                    self.out.push_str("    }\n");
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
                Stmt::While { cond, body, .. } => {
                    self.out.push_str("    scf.while : () -> () {\n");
                    let (cs, ct) = self.emit_expr(cond);
                    let cb = if ct == MlirType::Bool {
                        cs
                    } else {
                        let cz = self.next_ssa();
                        let b = self.next_ssa();
                        self.out.push_str(&format!("      {cz} = arith.constant 0 : i64\n      {b} = arith.cmpi ne, {cs}, {cz} : i64\n"));
                        b
                    };
                    self.out.push_str(&format!("      scf.condition({cb})\n    }} do {{\n"));
                    let _ = self.emit_block(body);
                    self.out.push_str("      scf.yield\n    }\n");
                }
                Stmt::Block(b) => {
                    let _ = self.emit_block(b);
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
                if (leaf == Some("tensorZeros") || leaf == Some("tensorOnes")) && args.len() == 1 {
                    let (r, c) = extract_shape_pair(&args[0].value).unwrap_or((4, 4));
                    let fill_val = if leaf == Some("tensorOnes") { "1.0" } else { "0.0" };
                    let out_ty = MlirType::Tensor(r, c, "f16".to_string());
                    let init = self.next_ssa();
                    let val_c = self.next_ssa();
                    let filled = self.next_ssa();
                    self.out.push_str(&format!(
                        "    {} = tensor.empty() : {}\n",
                        init,
                        out_ty.as_mlir()
                    ));
                    self.out.push_str(&format!(
                        "    {} = arith.constant {} : f16\n",
                        val_c, fill_val
                    ));
                    self.out.push_str(&format!(
                        "    {} = linalg.fill ins({} : f16) outs({} : {}) -> {}\n",
                        filled,
                        val_c,
                        init,
                        out_ty.as_mlir(),
                        out_ty.as_mlir()
                    ));
                    return (filled, out_ty);
                }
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
                            "    {} = linalg.matmul {{mulk.tile_sizes = [16, 16, 16], mulk.shared_memory = true}} ins({}, {} : {}, {}) outs({} : {}) -> {}\n",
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
                if let Some(ln) = leaf {
                    if let Some((_, ret_opt)) = self.ir_fn_sigs.get(ln).cloned() {
                        let mut arg_ssas = Vec::new();
                        let mut arg_tys = Vec::new();
                        for a in args {
                            let (as_ssa, aty) = self.emit_expr(&a.value);
                            arg_ssas.push(as_ssa);
                            arg_tys.push(aty.as_mlir());
                        }
                        if let Some(r_ty) = ret_opt {
                            let res = self.next_ssa();
                            self.out.push_str(&format!(
                                "    {} = func.call @{}({}) : ({}) -> {}\n",
                                res,
                                ln,
                                arg_ssas.join(", "),
                                arg_tys.join(", "),
                                r_ty.as_mlir()
                            ));
                            return (res, r_ty);
                        } else {
                            self.out.push_str(&format!(
                                "    func.call @{}({}) : ({}) -> ()\n",
                                ln,
                                arg_ssas.join(", "),
                                arg_tys.join(", ")
                            ));
                            let c = self.next_ssa();
                            self.out.push_str(&format!("    {} = arith.constant 0 : i64\n", c));
                            return (c, MlirType::I64);
                        }
                    }
                }
                let ret_mlir = leaf
                    .and_then(|ln| self.ir_ret_tys.get(ln))
                    .map(|it| match it {
                        crate::ir::IrType::F64 => MlirType::F64,
                        _ => MlirType::I64,
                    })
                    .unwrap_or(MlirType::F64);
                let c = self.next_ssa();
                if ret_mlir == MlirType::I64 {
                    self.out.push_str(&format!("    {} = arith.constant 0 : i64\n", c));
                } else {
                    self.out.push_str(&format!("    {} = arith.constant 0.0 : f64\n", c));
                }
                (c, ret_mlir)
            }
            ExprKind::Binary { op, left, right } => {
                let (ls, lt) = self.emit_expr(left);
                let (rs, rt) = self.emit_expr(right);
                if let MlirType::Tensor(_, _, ref elem) = lt {
                    let elem_ty = elem.clone();
                    let out_ty = lt.clone();
                    let init = self.next_ssa();
                    let res = self.next_ssa();
                    let in0 = self.next_ssa();
                    let in1 = self.next_ssa();
                    let bo = self.next_ssa();
                    let scalar_res = self.next_ssa();
                    let is_int_elem = matches!(elem_ty.as_str(), "i64" | "int8" | "int4" | "i32");
                    let arith_op = if is_int_elem {
                        match op {
                            BinaryOp::Add => "arith.addi",
                            BinaryOp::Sub => "arith.subi",
                            BinaryOp::Mul => "arith.muli",
                            BinaryOp::Div => "arith.divsi",
                            _ => "arith.addi",
                        }
                    } else {
                        match op {
                            BinaryOp::Add => "arith.addf",
                            BinaryOp::Sub => "arith.subf",
                            BinaryOp::Mul => "arith.mulf",
                            BinaryOp::Div => "arith.divf",
                            _ => "arith.addf",
                        }
                    };
                    self.out.push_str(&format!(
                        "    {} = tensor.empty() : {}\n",
                        init,
                        out_ty.as_mlir()
                    ));
                    self.out.push_str(&format!(
                        "    {} = linalg.generic {{indexing_maps = [#map_id, #map_id, #map_id], iterator_types = [\"parallel\", \"parallel\"]}} ins({}, {} : {}, {}) outs({} : {}) {{\n",
                        res,
                        ls,
                        rs,
                        lt.as_mlir(),
                        rt.as_mlir(),
                        init,
                        out_ty.as_mlir()
                    ));
                    self.out.push_str(&format!(
                        "    ^bb0({}: {}, {}: {}, {}: {}):\n",
                        in0, elem_ty, in1, elem_ty, bo, elem_ty
                    ));
                    self.out.push_str(&format!(
                        "      {} = {} {}, {} : {}\n",
                        scalar_res, arith_op, in0, in1, elem_ty
                    ));
                    self.out.push_str(&format!(
                        "      linalg.yield {} : {}\n",
                        scalar_res, elem_ty
                    ));
                    self.out.push_str(&format!("    }} -> {}\n", out_ty.as_mlir()));
                    return (res, out_ty);
                }
                let out = self.next_ssa();
                let is_int = lt == MlirType::I64;
                let op_name = if is_int {
                    match op {
                        BinaryOp::Add => "arith.addi",
                        BinaryOp::Sub => "arith.subi",
                        BinaryOp::Mul => "arith.muli",
                        BinaryOp::Div => "arith.divsi",
                        BinaryOp::Mod => "arith.remsi",
                        _ => "arith.addi",
                    }
                } else {
                    match op {
                        BinaryOp::Add => "arith.addf",
                        BinaryOp::Sub => "arith.subf",
                        BinaryOp::Mul => "arith.mulf",
                        BinaryOp::Div => "arith.divf",
                        _ => "arith.addf",
                    }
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
            ExprKind::Bool(b) => {
                let r = self.next_ssa();
                self.out.push_str(&format!(
                    "    {} = arith.constant {} : i1\n",
                    r,
                    if *b { "true" } else { "false" }
                ));
                (r, MlirType::Bool)
            }
            ExprKind::Unary { op, expr: inner } => {
                let (sr, sty) = self.emit_expr(inner);
                let dst = self.next_ssa();
                match op {
                    UnaryOp::Neg if sty == MlirType::F64 => {
                        self.out.push_str(&format!("    {dst} = arith.negf {sr} : f64\n"));
                        (dst, MlirType::F64)
                    }
                    UnaryOp::Neg => {
                        let z = self.next_ssa();
                        self.out.push_str(&format!(
                            "    {z} = arith.constant 0 : i64\n    {dst} = arith.subi {z}, {sr} : i64\n"
                        ));
                        (dst, MlirType::I64)
                    }
                    UnaryOp::Not => {
                        let t = self.next_ssa();
                        self.out.push_str(&format!(
                            "    {t} = arith.constant true : i1\n    {dst} = arith.xori {sr}, {t} : i1\n"
                        ));
                        (dst, MlirType::Bool)
                    }
                }
            }
            _ => {
                let r = self.next_ssa();
                self.out.push_str(&format!("    {} = arith.constant 0 : i64\n", r));
                (r, MlirType::I64)
            }
        }
    }
}

fn block_has_for_or_if(block: &Block) -> bool {
    block.stmts.iter().any(|s| match s {
        Stmt::For { .. } | Stmt::If { .. } => true,
        Stmt::While { body, .. } | Stmt::ForEach { body, .. } | Stmt::Block(body) => {
            block_has_for_or_if(body)
        }
        Stmt::Structured { body, .. } | Stmt::Cleanup { body, .. } => block_has_for_or_if(body),
        _ => false,
    })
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

fn extract_shape_pair(expr: &Expr) -> Option<(usize, usize)> {
    if let ExprKind::List(items) = &expr.kind {
        if items.len() == 2 {
            if let (ExprKind::Int { raw: r_raw, .. }, ExprKind::Int { raw: c_raw, .. }) =
                (&items[0].kind, &items[1].kind)
            {
                if let (Ok(r), Ok(c)) = (r_raw.replace('_', "").parse::<usize>(), c_raw.replace('_', "").parse::<usize>()) {
                    if r > 0 && c > 0 {
                        return Some((r, c));
                    }
                }
            }
        }
    }
    None
}
