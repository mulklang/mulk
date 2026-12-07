use std::collections::{HashMap, HashSet};

use mulk_ast::*;

pub fn resolve_target_triple(target: Option<&str>) -> &'static str {
    match target {
        Some("x86_64-linux") | Some("x86_64-unknown-linux-gnu") => "x86_64-unknown-linux-gnu",
        Some("aarch64-linux") | Some("aarch64-unknown-linux-gnu") => "aarch64-unknown-linux-gnu",
        Some("thumbv8m") | Some("thumbv8m.main-none-eabi") => "thumbv8m.main-none-eabi",
        Some("riscv32") | Some("riscv32-unknown-none-elf") => "riscv32-unknown-none-elf",
        Some("riscv64") | Some("riscv64-unknown-linux-gnu") => "riscv64-unknown-linux-gnu",
        Some("aarch64-macos") | Some("arm64-apple-darwin") => "arm64-apple-darwin",
        Some("x86_64-macos") | Some("x86_64-apple-darwin") => "x86_64-apple-darwin",
        _ => {
            if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                "arm64-apple-darwin"
            } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
                "x86_64-apple-darwin"
            } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LlType {
    I64,
    F64,
    I1,
    Void,
}

impl LlType {
    fn as_ll(self) -> &'static str {
        match self {
            LlType::I64 => "i64",
            LlType::F64 => "double",
            LlType::I1 => "i1",
            LlType::Void => "void",
        }
    }
}

pub fn emit_llvm_ir(
    main_module: &Module,
    imported_modules: &[Module],
    target: Option<&str>,
) -> String {
    let mut e = LlvmGen {
        out: String::new(),
        tmp: 0,
        lbl: 0,
        locals: HashMap::new(),
        fn_sigs: HashMap::new(),
    };
    e.emit(main_module, imported_modules, resolve_target_triple(target));
    e.out
}

struct LlvmGen {
    out: String,
    tmp: usize,
    lbl: usize,
    locals: HashMap<String, (String, LlType)>,
    fn_sigs: HashMap<String, LlType>,
}

impl LlvmGen {
    fn next_reg(&mut self) -> String {
        self.tmp += 1;
        format!("%r{}", self.tmp)
    }

    fn next_lbl(&mut self, prefix: &str) -> String {
        self.lbl += 1;
        format!("{}_{}", prefix, self.lbl)
    }

    fn emit(&mut self, main_module: &Module, imported_modules: &[Module], triple: &str) {
        let mod_name = main_module
            .path
            .as_ref()
            .map(|p| p.path.join("."))
            .unwrap_or_else(|| "mulk_module".to_string());

        self.out.push_str(&format!("; ModuleID = '{}'\n", mod_name));
        self.out.push_str(&format!("target triple = \"{}\"\n\n", triple));
        self.out.push_str("declare i32 @puts(ptr)\n");
        self.out.push_str("declare double @mulk_canbus_joint_angles()\n");
        self.out.push_str("declare double @mulk_aipolicy_predict(i64, double)\n");
        self.out.push_str("declare void @mulk_aead_chacha_seal()\n\n");

        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    let ret = f
                        .return_type
                        .as_ref()
                        .map(|t| map_ll_type(&t.name))
                        .unwrap_or(LlType::Void);
                    self.fn_sigs.insert(f.name.clone(), ret);
                }
            }
        }

        let mut emitted_funcs = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if emitted_funcs.insert(f.name.clone()) {
                        self.emit_func(f);
                    }
                }
            }
        }

        let mut first_task: Option<String> = None;
        for item in &main_module.items {
            if let Item::Task(t) = item {
                if first_task.is_none() || t.name == "main" {
                    first_task = Some(t.name.clone());
                }
                self.emit_task(t);
            }
        }

        self.out.push_str("define i32 @main() {\nentry:\n");
        if let Some(tname) = first_task {
            self.out.push_str(&format!("  call void @mulk_task_{}()\n", tname));
        }
        self.out.push_str("  ret i32 0\n}\n");
    }

    fn emit_func(&mut self, f: &FuncDecl) {
        self.locals.clear();
        self.tmp = 0;
        let ret = f
            .return_type
            .as_ref()
            .map(|t| map_ll_type(&t.name))
            .unwrap_or(LlType::Void);
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{} %arg_{}", map_ll_type(&p.ty.name).as_ll(), p.name))
            .collect();
        self.out.push_str(&format!(
            "define internal {} @{}({}) {{\nentry:\n",
            ret.as_ll(),
            f.name,
            params.join(", ")
        ));

        for p in &f.params {
            let ty = map_ll_type(&p.ty.name);
            let slot = format!("%slot_{}", p.name);
            self.out
                .push_str(&format!("  {} = alloca {}\n", slot, ty.as_ll()));
            self.out.push_str(&format!(
                "  store {} %arg_{}, ptr {}\n",
                ty.as_ll(),
                p.name,
                slot
            ));
            self.locals.insert(p.name.clone(), (slot, ty));
        }

        let terminated = self.emit_block(&f.body);
        if !terminated {
            match ret {
                LlType::Void => self.out.push_str("  ret void\n"),
                LlType::I64 => self.out.push_str("  ret i64 0\n"),
                LlType::F64 => self.out.push_str("  ret double 0.0\n"),
                LlType::I1 => self.out.push_str("  ret i1 false\n"),
            }
        }
        self.out.push_str("}\n\n");
    }

    fn emit_task(&mut self, t: &TaskDecl) {
        self.locals.clear();
        self.tmp = 0;
        self.out
            .push_str(&format!("define internal void @mulk_task_{}() {{\nentry:\n", t.name));
        let terminated = self.emit_block(&t.body);
        if !terminated {
            self.out.push_str("  ret void\n");
        }
        self.out.push_str("}\n\n");
    }

    fn emit_block(&mut self, block: &Block) -> bool {
        for stmt in &block.stmts {
            if self.emit_stmt(stmt) {
                return true;
            }
        }
        false
    }

    fn emit_stmt(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let (val_reg, inferred_ty) = self.emit_expr(value);
                let final_ty = ty
                    .as_ref()
                    .map(|t| map_ll_type(&t.name))
                    .unwrap_or(inferred_ty);
                let slot = self.next_reg();
                self.out
                    .push_str(&format!("  {} = alloca {}\n", slot, final_ty.as_ll()));
                let coerced = self.coerce(&val_reg, inferred_ty, final_ty);
                self.out.push_str(&format!(
                    "  store {} {}, ptr {}\n",
                    final_ty.as_ll(),
                    coerced,
                    slot
                ));
                self.locals.insert(name.clone(), (slot, final_ty));
                false
            }
            Stmt::Assign { target, value, .. } => {
                let (val_reg, val_ty) = self.emit_expr(value);
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some((slot, slot_ty)) = self.locals.get(name).cloned() {
                        let coerced = self.coerce(&val_reg, val_ty, slot_ty);
                        self.out.push_str(&format!(
                            "  store {} {}, ptr {}\n",
                            slot_ty.as_ll(),
                            coerced,
                            slot
                        ));
                    }
                }
                false
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    let (reg, ty) = self.emit_expr(v);
                    self.out.push_str(&format!("  ret {} {}\n", ty.as_ll(), reg));
                } else {
                    self.out.push_str("  ret void\n");
                }
                true
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let (creg, cty) = self.emit_expr(cond);
                let cbool = self.coerce(&creg, cty, LlType::I1);
                let then_lbl = self.next_lbl("then");
                let else_lbl = self.next_lbl("else");
                let merge_lbl = self.next_lbl("merge");

                if else_block.is_some() {
                    self.out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cbool, then_lbl, else_lbl
                    ));
                } else {
                    self.out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        cbool, then_lbl, merge_lbl
                    ));
                }

                self.out.push_str(&format!("{}:\n", then_lbl));
                let then_term = self.emit_block(then_block);
                if !then_term {
                    self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                }

                let else_term = if let Some(eb) = else_block {
                    self.out.push_str(&format!("{}:\n", else_lbl));
                    let et = self.emit_block(eb);
                    if !et {
                        self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                    }
                    et
                } else {
                    false
                };

                if then_term && else_term && else_block.is_some() {
                    return true;
                }
                self.out.push_str(&format!("{}:\n", merge_lbl));
                false
            }
            Stmt::Send { value, .. } | Stmt::Expr { expr: value, .. } => {
                let _ = self.emit_expr(value);
                false
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let (sreg, sty) = self.emit_expr(start);
                let (ereg, ety) = self.emit_expr(end);
                let s64 = self.coerce(&sreg, sty, LlType::I64);
                let e64 = self.coerce(&ereg, ety, LlType::I64);
                let idx_slot = self.next_reg();
                self.out.push_str(&format!("  {} = alloca i64\n", idx_slot));
                self.out
                    .push_str(&format!("  store i64 {}, ptr {}\n", s64, idx_slot));
                self.locals
                    .insert(var.clone(), (idx_slot.clone(), LlType::I64));

                let cond_lbl = self.next_lbl("for_cond");
                let body_lbl = self.next_lbl("for_body");
                let end_lbl = self.next_lbl("for_end");

                self.out.push_str(&format!("  br label %{}\n", cond_lbl));
                self.out.push_str(&format!("{}:\n", cond_lbl));
                let cur = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", cur, idx_slot));
                let cmp = self.next_reg();
                let pred = if *inclusive { "sle" } else { "slt" };
                self.out.push_str(&format!(
                    "  {} = icmp {} i64 {}, {}\n",
                    cmp, pred, cur, e64
                ));
                self.out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cmp, body_lbl, end_lbl
                ));
                self.out.push_str(&format!("{}:\n", body_lbl));
                if !self.emit_block(body) {
                    let cur2 = self.next_reg();
                    let next = self.next_reg();
                    self.out
                        .push_str(&format!("  {} = load i64, ptr {}\n", cur2, idx_slot));
                    self.out
                        .push_str(&format!("  {} = add i64 {}, 1\n", next, cur2));
                    self.out
                        .push_str(&format!("  store i64 {}, ptr {}\n", next, idx_slot));
                    self.out.push_str(&format!("  br label %{}\n", cond_lbl));
                }
                self.out.push_str(&format!("{}:\n", end_lbl));
                false
            }
            Stmt::While { cond, body, .. } => {
                let cond_lbl = self.next_lbl("while_cond");
                let body_lbl = self.next_lbl("while_body");
                let end_lbl = self.next_lbl("while_end");
                self.out.push_str(&format!("  br label %{}\n", cond_lbl));
                self.out.push_str(&format!("{}:\n", cond_lbl));
                let (creg, cty) = self.emit_expr(cond);
                let cbool = match cty {
                    LlType::I1 => creg,
                    _ => {
                        let cmp = self.next_reg();
                        self.out.push_str(&format!("  {} = icmp ne {} {}, 0\n", cmp, cty.as_ll(), creg));
                        cmp
                    }
                };
                self.out.push_str(&format!("  br i1 {}, label %{}, label %{}\n", cbool, body_lbl, end_lbl));
                self.out.push_str(&format!("{}:\n", body_lbl));
                if !self.emit_block(body) {
                    self.out.push_str(&format!("  br label %{}\n", cond_lbl));
                }
                self.out.push_str(&format!("{}:\n", end_lbl));
                false
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => false,
            Stmt::Block(b) | Stmt::Structured { body: b, .. } => self.emit_block(b),
            Stmt::IfLet {
                then_block,
                else_block,
                ..
            } => {
                let t = self.emit_block(then_block);
                let e = else_block.as_ref().is_some_and(|b| self.emit_block(b));
                t && e
            }
        }
    }

    fn emit_expr(&mut self, expr: &Expr) -> (String, LlType) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                let clean = raw.replace('_', "");
                if unit.is_some() {
                    (format!("{}.0", clean), LlType::F64)
                } else {
                    (clean, LlType::I64)
                }
            }
            ExprKind::Float { raw, .. } => (raw.replace('_', ""), LlType::F64),
            ExprKind::Bool(b) => (if *b { "true" } else { "false" }.to_string(), LlType::I1),
            ExprKind::Ident(name) => {
                if let Some((slot, ty)) = self.locals.get(name).cloned() {
                    let r = self.next_reg();
                    self.out
                        .push_str(&format!("  {} = load {}, ptr {}\n", r, ty.as_ll(), slot));
                    (r, ty)
                } else {
                    ("0".to_string(), LlType::I64)
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr: inner } => {
                let (r, ty) = self.emit_expr(inner);
                let out_r = self.next_reg();
                match (op, ty) {
                    (UnaryOp::Neg, LlType::F64) => {
                        self.out.push_str(&format!("  {} = fneg double {}\n", out_r, r));
                        (out_r, LlType::F64)
                    }
                    (UnaryOp::Neg, _) => {
                        let r64 = self.coerce(&r, ty, LlType::I64);
                        self.out.push_str(&format!("  {} = sub i64 0, {}\n", out_r, r64));
                        (out_r, LlType::I64)
                    }
                    (UnaryOp::Not, _) => {
                        let rb = self.coerce(&r, ty, LlType::I1);
                        self.out.push_str(&format!("  {} = xor i1 {}, true\n", out_r, rb));
                        (out_r, LlType::I1)
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                let (lr, lt) = self.emit_expr(left);
                let (rr, rt) = self.emit_expr(right);
                let is_float = lt == LlType::F64 || rt == LlType::F64;
                let out_r = self.next_reg();
                if matches!(
                    op,
                    BinaryOp::Eq
                        | BinaryOp::Ne
                        | BinaryOp::Lt
                        | BinaryOp::Le
                        | BinaryOp::Gt
                        | BinaryOp::Ge
                ) {
                    if is_float {
                        let lf = self.coerce(&lr, lt, LlType::F64);
                        let rf = self.coerce(&rr, rt, LlType::F64);
                        let pred = match op {
                            BinaryOp::Eq => "oeq",
                            BinaryOp::Ne => "one",
                            BinaryOp::Lt => "olt",
                            BinaryOp::Le => "ole",
                            BinaryOp::Gt => "ogt",
                            _ => "oge",
                        };
                        self.out.push_str(&format!(
                            "  {} = fcmp {} double {}, {}\n",
                            out_r, pred, lf, rf
                        ));
                    } else {
                        let li = self.coerce(&lr, lt, LlType::I64);
                        let ri = self.coerce(&rr, rt, LlType::I64);
                        let pred = match op {
                            BinaryOp::Eq => "eq",
                            BinaryOp::Ne => "ne",
                            BinaryOp::Lt => "slt",
                            BinaryOp::Le => "sle",
                            BinaryOp::Gt => "sgt",
                            _ => "sge",
                        };
                        self.out.push_str(&format!(
                            "  {} = icmp {} i64 {}, {}\n",
                            out_r, pred, li, ri
                        ));
                    }
                    return (out_r, LlType::I1);
                }

                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    let lb = self.coerce(&lr, lt, LlType::I1);
                    let rb = self.coerce(&rr, rt, LlType::I1);
                    let inst = if *op == BinaryOp::And { "and" } else { "or" };
                    self.out
                        .push_str(&format!("  {} = {} i1 {}, {}\n", out_r, inst, lb, rb));
                    return (out_r, LlType::I1);
                }

                if is_float {
                    let lf = self.coerce(&lr, lt, LlType::F64);
                    let rf = self.coerce(&rr, rt, LlType::F64);
                    let inst = match op {
                        BinaryOp::Add => "fadd",
                        BinaryOp::Sub => "fsub",
                        BinaryOp::Mul => "fmul",
                        BinaryOp::Div => "fdiv",
                        _ => "frem",
                    };
                    self.out.push_str(&format!(
                        "  {} = {} double {}, {}\n",
                        out_r, inst, lf, rf
                    ));
                    (out_r, LlType::F64)
                } else {
                    let li = self.coerce(&lr, lt, LlType::I64);
                    let ri = self.coerce(&rr, rt, LlType::I64);
                    let inst = match op {
                        BinaryOp::Add => "add",
                        BinaryOp::Sub => "sub",
                        BinaryOp::Mul => "mul",
                        BinaryOp::Div => "sdiv",
                        _ => "srem",
                    };
                    self.out.push_str(&format!(
                        "  {} = {} i64 {}, {}\n",
                        out_r, inst, li, ri
                    ));
                    (out_r, LlType::I64)
                }
            }
            ExprKind::Call { callee, args } => {
                let mut arg_strs = Vec::new();
                for a in args {
                    let (r, ty) = self.emit_expr(&a.value);
                    arg_strs.push(format!("{} {}", ty.as_ll(), r));
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if let Some(&ret_ty) = self.fn_sigs.get(fn_name) {
                        if ret_ty == LlType::Void {
                            self.out.push_str(&format!(
                                "  call void @{}({})\n",
                                fn_name,
                                arg_strs.join(", ")
                            ));
                            return ("0".to_string(), LlType::I64);
                        }
                        let r = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = call {} @{}({})\n",
                            r,
                            ret_ty.as_ll(),
                            fn_name,
                            arg_strs.join(", ")
                        ));
                        return (r, ret_ty);
                    }
                }
                ("0".to_string(), LlType::I64)
            }
            _ => ("0".to_string(), LlType::I64),
        }
    }

    fn coerce(&mut self, reg: &str, from: LlType, to: LlType) -> String {
        if from == to {
            return reg.to_string();
        }
        let out = self.next_reg();
        match (from, to) {
            (LlType::I64, LlType::F64) => {
                self.out
                    .push_str(&format!("  {} = sitofp i64 {} to double\n", out, reg));
                out
            }
            (LlType::F64, LlType::I64) => {
                self.out
                    .push_str(&format!("  {} = fptosi double {} to i64\n", out, reg));
                out
            }
            (LlType::I1, LlType::I64) => {
                self.out
                    .push_str(&format!("  {} = zext i1 {} to i64\n", out, reg));
                out
            }
            (LlType::I64, LlType::I1) => {
                self.out
                    .push_str(&format!("  {} = icmp ne i64 {}, 0\n", out, reg));
                out
            }
            (LlType::F64, LlType::I1) => {
                self.out
                    .push_str(&format!("  {} = fcmp one double {}, 0.0\n", out, reg));
                out
            }
            _ => reg.to_string(),
        }
    }
}

fn map_ll_type(name: &str) -> LlType {
    if mulk_ast::si_unit_scale_offset(name).is_some() {
        return LlType::F64;
    }
    match name {
        "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => LlType::F64,
        "bool" => LlType::I1,
        _ => LlType::I64,
    }
}
