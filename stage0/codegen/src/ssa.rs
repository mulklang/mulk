use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use mulk_ast::*;

use crate::ir::{IrFunc, IrModule, IrType};

/// Virtual SSA value identifier (`%r0`, `%r1`, ...).
pub type SsaReg = u32;

/// Mutable stack-slot identifier (`$0`, `$1`, ...) for parameters, `let`, and `var` bindings.
pub type SsaSlot = u32;

/// Scalar/string primitive type system inside `MulkIR v0.3` SSA CFGs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsaType {
    I64,
    F64,
    Bool,
    Str,
    Void,
}

impl SsaType {
    /// Converts a `MulkIR v0.2` type into a scalar/string `SsaType` if representable.
    pub fn from_ir(ty: &IrType) -> Option<Self> {
        match ty {
            IrType::I64 => Some(Self::I64),
            IrType::F64 => Some(Self::F64),
            IrType::Bool => Some(Self::Bool),
            IrType::Str => Some(Self::Str),
            IrType::Void => Some(Self::Void),
            _ => None,
        }
    }

    fn from_ir_with_enums(ty: &IrType, unit_enums: &HashSet<String>) -> Option<Self> {
        match ty {
            IrType::Enum(name) if unit_enums.contains(name) => Some(Self::I64),
            _ => Self::from_ir(ty),
        }
    }

    /// Formats the canonical mnemonic type name.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::I64 => "i64",
            Self::F64 => "f64",
            Self::Bool => "bool",
            Self::Str => "str",
            Self::Void => "void",
        }
    }
}

/// Binary arithmetic / comparison / logical opcode in `MulkIR v0.3` SSA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsaBinOp {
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

impl SsaBinOp {
    /// Formats the SSA instruction mnemonic.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Mod => "mod",
            Self::Eq => "cmp.eq",
            Self::Ne => "cmp.ne",
            Self::Lt => "cmp.lt",
            Self::Le => "cmp.le",
            Self::Gt => "cmp.gt",
            Self::Ge => "cmp.ge",
            Self::And => "and",
            Self::Or => "or",
        }
    }

    fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }
}

/// Unary opcode in `MulkIR v0.3` SSA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsaUnaryOp {
    Neg,
    Not,
}

/// Typed SSA instruction inside a basic block.
#[derive(Debug, Clone, PartialEq)]
pub enum SsaInstr {
    ConstInt {
        dst: SsaReg,
        val: i64,
    },
    ConstFloat {
        dst: SsaReg,
        val: f64,
    },
    ConstBool {
        dst: SsaReg,
        val: bool,
    },
    ConstStr {
        dst: SsaReg,
        val: String,
    },
    IntToFloat {
        dst: SsaReg,
        src: SsaReg,
    },
    LoadLocal {
        dst: SsaReg,
        slot: SsaSlot,
        ty: SsaType,
    },
    StoreLocal {
        slot: SsaSlot,
        val: SsaReg,
        ty: SsaType,
    },
    BinOp {
        dst: SsaReg,
        op: SsaBinOp,
        lhs: SsaReg,
        rhs: SsaReg,
        ty: SsaType,
    },
    UnaryOp {
        dst: SsaReg,
        op: SsaUnaryOp,
        src: SsaReg,
        ty: SsaType,
    },
    Call {
        dst: Option<SsaReg>,
        callee: String,
        args: Vec<SsaReg>,
        ret_ty: SsaType,
    },
    SendConsole {
        val: SsaReg,
        ty: SsaType,
    },
}

/// Basic-block CFG terminator instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SsaTerm {
    Jump {
        target: usize,
    },
    Branch {
        cond: SsaReg,
        then_bb: usize,
        else_bb: usize,
    },
    Switch {
        scrutinee: SsaReg,
        cases: Vec<(i64, usize)>,
        default_bb: usize,
    },
    Return {
        val: Option<SsaReg>,
    },
    Unreachable,
}

/// Single-entry basic block containing typed SSA instructions and a CFG terminator.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaBlock {
    pub id: usize,
    pub label: String,
    pub instrs: Vec<SsaInstr>,
    pub lines: Vec<u32>,
    pub term: SsaTerm,
}

/// Verified CFG SSA function or task lowered from Mulk AST + `MulkIR v0.2`.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaFunction {
    pub name: String,
    pub is_task: bool,
    pub params: Vec<(String, SsaType)>,
    pub locals: Vec<(String, SsaType)>,
    pub ret_ty: SsaType,
    pub blocks: Vec<SsaBlock>,
}

/// Collection of verified SSA functions and tasks for a module.
#[derive(Debug, Clone, Default)]
pub struct SsaModule {
    pub name: String,
    pub funcs: HashMap<String, SsaFunction>,
    pub tasks: HashMap<String, SsaFunction>,
}

impl SsaModule {
    /// Looks up a lowered function by canonical name.
    pub fn func(&self, name: &str) -> Option<&SsaFunction> {
        self.funcs.get(name)
    }

    /// Looks up a lowered task by task declaration name.
    pub fn task(&self, name: &str) -> Option<&SsaFunction> {
        self.tasks.get(name)
    }
}

#[derive(Clone)]
struct FnSigMeta {
    param_tys: Vec<SsaType>,
    ret_ty: SsaType,
}

/// Lowers eligible scalar/control-flow/enum/switch/call functions & tasks into verified `MulkIR v0.3` SSA CFGs.
pub fn lower_and_verify_ssa(
    main_module: &Module,
    imported_modules: &[Module],
    ir: &IrModule,
) -> Result<SsaModule, Vec<String>> {
    let (unit_enums, enum_tags) = collect_unit_enums(main_module, imported_modules);
    let sig_map = collect_eligible_fn_sigs(main_module, imported_modules, ir, &unit_enums);
    let mut ssa_mod = SsaModule {
        name: ir.name.clone(),
        funcs: HashMap::new(),
        tasks: HashMap::new(),
    };

    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                if !ssa_mod.funcs.contains_key(&f.name) && sig_map.contains_key(&f.name) {
                    if let Some(ssa_fn) = lower_func_to_ssa(f, &sig_map, &unit_enums, &enum_tags) {
                        ssa_mod.funcs.insert(f.name.clone(), ssa_fn);
                    }
                }
            }
        }
    }

    for item in &main_module.items {
        if let Item::Task(t) = item {
            if t.every.is_none()
                && t.within.is_none()
                && !ssa_mod.tasks.contains_key(&t.name)
            {
                if let Some(ssa_task) = lower_task_to_ssa(t, &sig_map, &unit_enums, &enum_tags) {
                    ssa_mod.tasks.insert(t.name.clone(), ssa_task);
                }
            }
        }
    }

    // Remove any function calling another local function that was not lifted into SsaModule
    prune_unlowered_callees(&mut ssa_mod);
    verify_ssa_module(&ssa_mod, &ir.funcs)?;
    Ok(ssa_mod)
}

fn collect_unit_enums(
    main_module: &Module,
    imported_modules: &[Module],
) -> (HashSet<String>, HashMap<(String, String), i64>) {
    let mut unit_enums = HashSet::new();
    let mut tags = HashMap::new();
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            if let Item::Enum(ed) = item {
                if ed.type_params.is_empty() && ed.variants.iter().all(|v| v.fields.is_empty()) {
                    unit_enums.insert(ed.name.clone());
                    for (idx, v) in ed.variants.iter().enumerate() {
                        tags.insert((ed.name.clone(), v.name.clone()), idx as i64);
                    }
                }
            }
        }
    }
    (unit_enums, tags)
}

fn collect_eligible_fn_sigs(
    main_module: &Module,
    imported_modules: &[Module],
    ir: &IrModule,
    unit_enums: &HashSet<String>,
) -> HashMap<String, FnSigMeta> {
    let ir_by_name: HashMap<&str, &IrFunc> = ir.funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut sigs = HashMap::new();
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                if !f.type_params.is_empty()
                    || f.params.iter().any(|p| p.mode == Some(OwnershipMode::Edit))
                {
                    continue;
                }
                if let Some(irf) = ir_by_name.get(f.name.as_str()) {
                    if irf.uses_tensor {
                        continue;
                    }
                    let mut p_tys = Vec::with_capacity(irf.params.len());
                    let mut ok = true;
                    for (_, pt) in &irf.params {
                        if let Some(st) = SsaType::from_ir_with_enums(pt, unit_enums) {
                            p_tys.push(st);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if let (true, Some(ret_ty)) =
                        (ok, SsaType::from_ir_with_enums(&irf.ret, unit_enums))
                    {
                        sigs.insert(
                            f.name.clone(),
                            FnSigMeta {
                                param_tys: p_tys,
                                ret_ty,
                            },
                        );
                    }
                }
            }
        }
    }
    sigs
}

fn prune_unlowered_callees(ssa_mod: &mut SsaModule) {
    loop {
        let valid_names: HashSet<String> = ssa_mod.funcs.keys().cloned().collect();
        let invalid_funcs: Vec<String> = ssa_mod
            .funcs
            .iter()
            .filter(|(_, f)| has_missing_callee(f, &valid_names))
            .map(|(n, _)| n.clone())
            .collect();
        if invalid_funcs.is_empty() {
            break;
        }
        for name in invalid_funcs {
            ssa_mod.funcs.remove(&name);
        }
    }
    let valid_names: HashSet<String> = ssa_mod.funcs.keys().cloned().collect();
    ssa_mod.tasks.retain(|_, t| !has_missing_callee(t, &valid_names));
}

fn has_missing_callee(func: &SsaFunction, valid_names: &HashSet<String>) -> bool {
    func.blocks.iter().any(|bb| {
        bb.instrs.iter().any(|ins| match ins {
            SsaInstr::Call { callee, .. } => !valid_names.contains(callee),
            _ => false,
        })
    })
}

struct SsaBuilder<'a> {
    sigs: &'a HashMap<String, FnSigMeta>,
    unit_enums: &'a HashSet<String>,
    enum_tags: &'a HashMap<(String, String), i64>,
    locals: Vec<(String, SsaType)>,
    slot_map: HashMap<String, (SsaSlot, SsaType)>,
    blocks: Vec<SsaBlock>,
    cur_bb: usize,
    next_reg: u32,
    loop_stack: Vec<(usize, usize)>,
    match_seq: usize,
}

impl<'a> SsaBuilder<'a> {
    fn new(
        sigs: &'a HashMap<String, FnSigMeta>,
        unit_enums: &'a HashSet<String>,
        enum_tags: &'a HashMap<(String, String), i64>,
    ) -> Self {
        let entry = SsaBlock {
            id: 0,
            label: "entry".to_string(),
            instrs: Vec::new(),
            lines: Vec::new(),
            term: SsaTerm::Unreachable,
        };
        Self {
            sigs,
            unit_enums,
            enum_tags,
            locals: Vec::new(),
            slot_map: HashMap::new(),
            blocks: vec![entry],
            cur_bb: 0,
            next_reg: 0,
            loop_stack: Vec::new(),
            match_seq: 0,
        }
    }

    fn alloc_reg(&mut self) -> SsaReg {
        let r = self.next_reg;
        self.next_reg += 1;
        r
    }

    fn new_block(&mut self, prefix: &str) -> usize {
        let id = self.blocks.len();
        self.blocks.push(SsaBlock {
            id,
            label: format!("{prefix}_{id}"),
            instrs: Vec::new(),
            lines: Vec::new(),
            term: SsaTerm::Unreachable,
        });
        id
    }

    fn alloc_slot(&mut self, name: &str, ty: SsaType) -> SsaSlot {
        if let Some((slot, _)) = self.slot_map.get(name) {
            return *slot;
        }
        let slot = self.locals.len() as SsaSlot;
        self.locals.push((name.to_string(), ty));
        self.slot_map.insert(name.to_string(), (slot, ty));
        slot
    }

    fn cur_terminated(&self) -> bool {
        !matches!(self.blocks[self.cur_bb].term, SsaTerm::Unreachable)
    }

    fn emit(&mut self, instr: SsaInstr) {
        self.emit_at(instr, 0);
    }

    fn emit_at(&mut self, instr: SsaInstr, line: u32) {
        self.blocks[self.cur_bb].instrs.push(instr);
        self.blocks[self.cur_bb].lines.push(line);
    }

    fn set_term(&mut self, term: SsaTerm) {
        if !self.cur_terminated() {
            self.blocks[self.cur_bb].term = term;
        }
    }

    fn lower_block(&mut self, block: &Block) -> Option<()> {
        for stmt in &block.stmts {
            if self.cur_terminated() {
                break;
            }
            self.lower_stmt(stmt)?;
        }
        Some(())
    }

    fn lower_stmt(&mut self, stmt: &Stmt) -> Option<()> {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let explicit = ty.as_ref().and_then(|t| type_expr_to_ssa(t, self.unit_enums));
                if ty.is_some() && explicit.is_none() {
                    return None;
                }
                let (val_reg, val_ty) = self.lower_expr(value)?;
                let final_ty = explicit.unwrap_or(val_ty);
                let val_reg = self.coerce_reg(val_reg, val_ty, final_ty)?;
                let slot = self.alloc_slot(name, final_ty);
                self.emit(SsaInstr::StoreLocal {
                    slot,
                    val: val_reg,
                    ty: final_ty,
                });
                Some(())
            }
            Stmt::Assign { target, value, .. } => {
                let ExprKind::Ident(name) = &target.kind else {
                    return None;
                };
                let (slot, target_ty) = *self.slot_map.get(name)?;
                let (val_reg, val_ty) = self.lower_expr(value)?;
                let val_reg = self.coerce_reg(val_reg, val_ty, target_ty)?;
                self.emit(SsaInstr::StoreLocal {
                    slot,
                    val: val_reg,
                    ty: target_ty,
                });
                Some(())
            }
            Stmt::Return { value, .. } => {
                let ret_reg = if let Some(v) = value {
                    Some(self.lower_expr(v)?.0)
                } else {
                    None
                };
                self.set_term(SsaTerm::Return { val: ret_reg });
                Some(())
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let (cond_r, cond_ty) = self.lower_expr(cond)?;
                if !matches!(cond_ty, SsaType::Bool | SsaType::I64) {
                    return None;
                }
                let then_bb = self.new_block("then");
                let else_bb = if else_block.is_some() {
                    self.new_block("else")
                } else {
                    0
                };
                let merge_bb = self.new_block("if_merge");
                let target_else = if else_block.is_some() {
                    else_bb
                } else {
                    merge_bb
                };
                self.set_term(SsaTerm::Branch {
                    cond: cond_r,
                    then_bb,
                    else_bb: target_else,
                });

                self.cur_bb = then_bb;
                self.lower_block(then_block)?;
                let then_falls = !self.cur_terminated();
                self.set_term(SsaTerm::Jump { target: merge_bb });

                let mut else_falls = else_block.is_none();
                if let Some(eb) = else_block {
                    self.cur_bb = else_bb;
                    self.lower_block(eb)?;
                    else_falls = !self.cur_terminated();
                    self.set_term(SsaTerm::Jump { target: merge_bb });
                }

                if then_falls || else_falls {
                    self.cur_bb = merge_bb;
                } else {
                    self.cur_bb = then_bb;
                }
                Some(())
            }
            Stmt::While { cond, body, .. } => {
                let hdr_bb = self.new_block("while_hdr");
                let body_bb = self.new_block("while_body");
                let exit_bb = self.new_block("while_exit");
                self.set_term(SsaTerm::Jump { target: hdr_bb });

                self.cur_bb = hdr_bb;
                let (cond_r, cond_ty) = self.lower_expr(cond)?;
                if !matches!(cond_ty, SsaType::Bool | SsaType::I64) {
                    return None;
                }
                self.set_term(SsaTerm::Branch {
                    cond: cond_r,
                    then_bb: body_bb,
                    else_bb: exit_bb,
                });

                self.loop_stack.push((hdr_bb, exit_bb));
                self.cur_bb = body_bb;
                self.lower_block(body)?;
                self.set_term(SsaTerm::Jump { target: hdr_bb });
                self.loop_stack.pop();

                self.cur_bb = exit_bb;
                Some(())
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let (start_r, start_ty) = self.lower_expr(start)?;
                let (end_r, end_ty) = self.lower_expr(end)?;
                if start_ty != SsaType::I64 || end_ty != SsaType::I64 {
                    return None;
                }
                let iv_slot = self.alloc_slot(var, SsaType::I64);
                self.emit(SsaInstr::StoreLocal {
                    slot: iv_slot,
                    val: start_r,
                    ty: SsaType::I64,
                });

                let hdr_bb = self.new_block("for_hdr");
                let body_bb = self.new_block("for_body");
                let step_bb = self.new_block("for_step");
                let exit_bb = self.new_block("for_exit");
                self.set_term(SsaTerm::Jump { target: hdr_bb });

                self.cur_bb = hdr_bb;
                let cur_iv = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: cur_iv,
                    slot: iv_slot,
                    ty: SsaType::I64,
                });
                let cmp_r = self.alloc_reg();
                self.emit(SsaInstr::BinOp {
                    dst: cmp_r,
                    op: if *inclusive { SsaBinOp::Le } else { SsaBinOp::Lt },
                    lhs: cur_iv,
                    rhs: end_r,
                    ty: SsaType::I64,
                });
                self.set_term(SsaTerm::Branch {
                    cond: cmp_r,
                    then_bb: body_bb,
                    else_bb: exit_bb,
                });

                self.loop_stack.push((step_bb, exit_bb));
                self.cur_bb = body_bb;
                self.lower_block(body)?;
                self.set_term(SsaTerm::Jump { target: step_bb });
                self.loop_stack.pop();

                self.cur_bb = step_bb;
                let step_iv = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: step_iv,
                    slot: iv_slot,
                    ty: SsaType::I64,
                });
                let one_r = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst: one_r, val: 1 });
                let next_iv = self.alloc_reg();
                self.emit(SsaInstr::BinOp {
                    dst: next_iv,
                    op: SsaBinOp::Add,
                    lhs: step_iv,
                    rhs: one_r,
                    ty: SsaType::I64,
                });
                self.emit(SsaInstr::StoreLocal {
                    slot: iv_slot,
                    val: next_iv,
                    ty: SsaType::I64,
                });
                self.set_term(SsaTerm::Jump { target: hdr_bb });

                self.cur_bb = exit_bb;
                Some(())
            }
            Stmt::Break { .. } => {
                let &(_, break_bb) = self.loop_stack.last()?;
                self.set_term(SsaTerm::Jump { target: break_bb });
                Some(())
            }
            Stmt::Continue { .. } => {
                let &(cont_bb, _) = self.loop_stack.last()?;
                self.set_term(SsaTerm::Jump { target: cont_bb });
                Some(())
            }
            Stmt::Send { target, value, .. } => {
                let ExprKind::Ident(tname) = &target.kind else {
                    return None;
                };
                if tname != "console" {
                    return None;
                }
                let (val_r, ty) = self.lower_expr(value)?;
                if ty == SsaType::Void {
                    return None;
                }
                self.emit(SsaInstr::SendConsole { val: val_r, ty });
                Some(())
            }
            Stmt::Expr { expr, .. } => {
                self.lower_expr(expr)?;
                Some(())
            }
            Stmt::Block(b) => self.lower_block(b),
            _ => None,
        }
    }

    fn coerce_reg(&mut self, reg: SsaReg, from: SsaType, to: SsaType) -> Option<SsaReg> {
        if from == to {
            return Some(reg);
        }
        match (from, to) {
            (SsaType::I64, SsaType::F64) => {
                let dst = self.alloc_reg();
                self.emit(SsaInstr::IntToFloat { dst, src: reg });
                Some(dst)
            }
            (SsaType::Bool, SsaType::I64) | (SsaType::I64, SsaType::Bool) => Some(reg),
            _ => None,
        }
    }

    fn lower_expr(&mut self, expr: &Expr) -> Option<(SsaReg, SsaType)> {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                let v = parse_int_literal(raw)?;
                if let Some(u) = unit {
                    if let Some((scale, off)) = mulk_ast::si_unit_scale_offset(u) {
                        let dst = self.alloc_reg();
                        self.emit(SsaInstr::ConstFloat {
                            dst,
                            val: (v as f64) * scale + off,
                        });
                        return Some((dst, SsaType::F64));
                    }
                    return None;
                }
                let dst = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst, val: v });
                Some((dst, SsaType::I64))
            }
            ExprKind::Float { raw, unit } => {
                let clean = raw.replace('_', "");
                let mut v: f64 = clean.parse().ok()?;
                if let Some(u) = unit {
                    if let Some((scale, off)) = mulk_ast::si_unit_scale_offset(u) {
                        v = v * scale + off;
                    } else {
                        return None;
                    }
                }
                let dst = self.alloc_reg();
                self.emit(SsaInstr::ConstFloat { dst, val: v });
                Some((dst, SsaType::F64))
            }
            ExprKind::Bool(b) => {
                let dst = self.alloc_reg();
                self.emit(SsaInstr::ConstBool { dst, val: *b });
                Some((dst, SsaType::Bool))
            }
            ExprKind::String(s) => {
                let dst = self.alloc_reg();
                self.emit(SsaInstr::ConstStr {
                    dst,
                    val: s.clone(),
                });
                Some((dst, SsaType::Str))
            }
            ExprKind::Ident(name) => {
                let (slot, ty) = *self.slot_map.get(name)?;
                let dst = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal { dst, slot, ty });
                Some((dst, ty))
            }
            ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } => {
                self.lower_expr(inner)
            }
            ExprKind::Unary { op, expr: inner } => {
                let (src, ty) = self.lower_expr(inner)?;
                let dst = self.alloc_reg();
                match op {
                    UnaryOp::Neg => {
                        if !matches!(ty, SsaType::I64 | SsaType::F64) {
                            return None;
                        }
                        self.emit_at(
                            SsaInstr::UnaryOp {
                                dst,
                                op: SsaUnaryOp::Neg,
                                src,
                                ty,
                            },
                            expr.span.line as u32,
                        );
                        Some((dst, ty))
                    }
                    UnaryOp::Not => {
                        if !matches!(ty, SsaType::Bool | SsaType::I64) {
                            return None;
                        }
                        self.emit(SsaInstr::UnaryOp {
                            dst,
                            op: SsaUnaryOp::Not,
                            src,
                            ty: SsaType::Bool,
                        });
                        Some((dst, SsaType::Bool))
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                let (lhs, lty) = self.lower_expr(left)?;
                let (rhs, rty) = self.lower_expr(right)?;
                let ssa_op = match op {
                    BinaryOp::Add => SsaBinOp::Add,
                    BinaryOp::Sub => SsaBinOp::Sub,
                    BinaryOp::Mul => SsaBinOp::Mul,
                    BinaryOp::Div => SsaBinOp::Div,
                    BinaryOp::Mod => SsaBinOp::Mod,
                    BinaryOp::Eq => SsaBinOp::Eq,
                    BinaryOp::Ne => SsaBinOp::Ne,
                    BinaryOp::Lt => SsaBinOp::Lt,
                    BinaryOp::Le => SsaBinOp::Le,
                    BinaryOp::Gt => SsaBinOp::Gt,
                    BinaryOp::Ge => SsaBinOp::Ge,
                    BinaryOp::And => SsaBinOp::And,
                    BinaryOp::Or => SsaBinOp::Or,
                };
                if matches!(ssa_op, SsaBinOp::And | SsaBinOp::Or) {
                    if !matches!(lty, SsaType::Bool | SsaType::I64)
                        || !matches!(rty, SsaType::Bool | SsaType::I64)
                    {
                        return None;
                    }
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::BinOp {
                        dst,
                        op: ssa_op,
                        lhs,
                        rhs,
                        ty: SsaType::Bool,
                    });
                    return Some((dst, SsaType::Bool));
                }
                let op_ty = match (lty, rty) {
                    (SsaType::F64, SsaType::F64) => SsaType::F64,
                    (SsaType::F64, SsaType::I64) | (SsaType::I64, SsaType::F64) => SsaType::F64,
                    (SsaType::I64, SsaType::I64) => SsaType::I64,
                    (SsaType::Bool, SsaType::Bool)
                        if matches!(ssa_op, SsaBinOp::Eq | SsaBinOp::Ne) =>
                    {
                        SsaType::Bool
                    }
                    _ => return None,
                };
                if ssa_op == SsaBinOp::Mod && op_ty != SsaType::I64 {
                    return None;
                }
                let lhs = self.coerce_reg(lhs, lty, op_ty)?;
                let rhs = self.coerce_reg(rhs, rty, op_ty)?;
                let dst = self.alloc_reg();
                self.emit_at(
                    SsaInstr::BinOp {
                        dst,
                        op: ssa_op,
                        lhs,
                        rhs,
                        ty: op_ty,
                    },
                    expr.span.line as u32,
                );
                let res_ty = if ssa_op.is_comparison() {
                    SsaType::Bool
                } else {
                    op_ty
                };
                Some((dst, res_ty))
            }
            ExprKind::Call { callee, args } => {
                let ExprKind::Ident(fn_name) = &callee.kind else {
                    return None;
                };
                let sig = self.sigs.get(fn_name)?;
                if args.len() != sig.param_tys.len() {
                    return None;
                }
                let mut arg_regs = Vec::with_capacity(args.len());
                for (arg, expected_ty) in args.iter().zip(&sig.param_tys) {
                    if arg.label.is_some() {
                        return None;
                    }
                    let (r, ty) = self.lower_expr(&arg.value)?;
                    let r = self.coerce_reg(r, ty, *expected_ty)?;
                    arg_regs.push(r);
                }
                if sig.ret_ty == SsaType::Void {
                    self.emit(SsaInstr::Call {
                        dst: None,
                        callee: fn_name.clone(),
                        args: arg_regs,
                        ret_ty: SsaType::Void,
                    });
                    // Void call used as expression yields dummy 0 if discarded cleanly
                    let dummy = self.alloc_reg();
                    self.emit(SsaInstr::ConstInt { dst: dummy, val: 0 });
                    Some((dummy, SsaType::Void))
                } else {
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::Call {
                        dst: Some(dst),
                        callee: fn_name.clone(),
                        args: arg_regs,
                        ret_ty: sig.ret_ty,
                    });
                    Some((dst, sig.ret_ty))
                }
            }
            ExprKind::Member { target, member } => {
                let ExprKind::Ident(en) = &target.kind else {
                    return None;
                };
                let &tag = self.enum_tags.get(&(en.clone(), member.clone()))?;
                let dst = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst, val: tag });
                Some((dst, SsaType::I64))
            }
            ExprKind::Match { subject, arms } => {
                if arms.is_empty() {
                    return None;
                }
                let (scrut_r, scrut_ty) = self.lower_expr(subject)?;
                if !matches!(scrut_ty, SsaType::I64 | SsaType::Bool) {
                    return None;
                }
                let scrut_i64 = self.coerce_reg(scrut_r, scrut_ty, SsaType::I64)?;
                let hint_enum = match &subject.kind {
                    ExprKind::Member { target, .. } => match &target.kind {
                        ExprKind::Ident(en) if self.unit_enums.contains(en) => Some(en.as_str()),
                        _ => None,
                    },
                    _ => None,
                };
                let dispatch_bb = self.cur_bb;
                let mut cases: Vec<(i64, usize)> = Vec::new();
                let mut seen_cases: HashSet<i64> = HashSet::new();
                let mut wild_bb: Option<usize> = None;
                let mut arm_bbs: Vec<usize> = Vec::with_capacity(arms.len());
                for (arm_idx, arm) in arms.iter().enumerate() {
                    if !arm.bindings.is_empty() {
                        return None;
                    }
                    let abb = self.new_block("match_arm");
                    arm_bbs.push(abb);
                    if arm.pattern == "_" {
                        if wild_bb.is_none() {
                            wild_bb = Some(abb);
                        }
                    } else {
                        let val =
                            resolve_ssa_match_pattern(&arm.pattern, hint_enum, self.enum_tags)?;
                        if seen_cases.insert(val) {
                            cases.push((val, abb));
                        }
                    }
                    let _ = arm_idx;
                }
                let default_bb = wild_bb.unwrap_or(*arm_bbs.last()?);
                if wild_bb.is_none() {
                    cases.retain(|&(_, target)| target != default_bb);
                }
                self.blocks[dispatch_bb].term = SsaTerm::Switch {
                    scrutinee: scrut_i64,
                    cases,
                    default_bb,
                };

                let mut fall_arms: Vec<(usize, SsaReg, SsaType)> = Vec::new();
                let mut common_ty: Option<SsaType> = None;
                for (arm, abb) in arms.iter().zip(arm_bbs) {
                    self.cur_bb = abb;
                    let (ar, aty) = self.lower_expr(&arm.body)?;
                    if !self.cur_terminated() {
                        if common_ty.is_none() && aty != SsaType::Void {
                            common_ty = Some(aty);
                        }
                        fall_arms.push((self.cur_bb, ar, aty));
                    }
                }
                if fall_arms.is_empty() {
                    return Some((scrut_i64, SsaType::Void));
                }
                let res_ty = common_ty.unwrap_or(SsaType::Void);
                let merge_bb = self.new_block("match_merge");
                if res_ty == SsaType::Void {
                    for (end_bb, _, _) in fall_arms {
                        self.cur_bb = end_bb;
                        self.set_term(SsaTerm::Jump { target: merge_bb });
                    }
                    self.cur_bb = merge_bb;
                    let dummy = self.alloc_reg();
                    self.emit(SsaInstr::ConstInt { dst: dummy, val: 0 });
                    Some((dummy, SsaType::Void))
                } else {
                    self.match_seq += 1;
                    let res_slot =
                        self.alloc_slot(&format!("__match_res_{}", self.match_seq), res_ty);
                    for (end_bb, ar, aty) in fall_arms {
                        self.cur_bb = end_bb;
                        let cr = self.coerce_reg(ar, aty, res_ty)?;
                        self.emit(SsaInstr::StoreLocal {
                            slot: res_slot,
                            val: cr,
                            ty: res_ty,
                        });
                        self.set_term(SsaTerm::Jump { target: merge_bb });
                    }
                    self.cur_bb = merge_bb;
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::LoadLocal {
                        dst,
                        slot: res_slot,
                        ty: res_ty,
                    });
                    Some((dst, res_ty))
                }
            }
            _ => None,
        }
    }
}

fn resolve_ssa_match_pattern(
    pat: &str,
    hint_enum: Option<&str>,
    enum_tags: &HashMap<(String, String), i64>,
) -> Option<i64> {
    if pat == "true" {
        return Some(1);
    }
    if pat == "false" {
        return Some(0);
    }
    if let Some(iv) = parse_int_literal(pat) {
        return Some(iv);
    }
    if let Some((en, vn)) = pat.split_once('.') {
        if !en.is_empty() {
            return enum_tags.get(&(en.to_string(), vn.to_string())).copied();
        }
        return resolve_variant_tag(vn, hint_enum, enum_tags);
    }
    resolve_variant_tag(pat, hint_enum, enum_tags)
}

fn resolve_variant_tag(
    vn: &str,
    hint_enum: Option<&str>,
    enum_tags: &HashMap<(String, String), i64>,
) -> Option<i64> {
    if let Some(en) = hint_enum {
        if let Some(&t) = enum_tags.get(&(en.to_string(), vn.to_string())) {
            return Some(t);
        }
    }
    let mut found: Option<i64> = None;
    for ((_, vname), &tag) in enum_tags {
        if vname == vn {
            if let Some(prev) = found {
                if prev != tag {
                    return None;
                }
            } else {
                found = Some(tag);
            }
        }
    }
    found
}

fn lower_func_to_ssa(
    f: &FuncDecl,
    sigs: &HashMap<String, FnSigMeta>,
    unit_enums: &HashSet<String>,
    enum_tags: &HashMap<(String, String), i64>,
) -> Option<SsaFunction> {
    let sig = sigs.get(&f.name)?;
    let mut b = SsaBuilder::new(sigs, unit_enums, enum_tags);
    let mut params = Vec::with_capacity(f.params.len());
    for (p, &pt) in f.params.iter().zip(&sig.param_tys) {
        b.alloc_slot(&p.name, pt);
        params.push((p.name.clone(), pt));
    }
    b.lower_block(&f.body)?;
    if !b.cur_terminated() {
        if sig.ret_ty == SsaType::Void {
            b.set_term(SsaTerm::Return { val: None });
        } else {
            return None;
        }
    }
    Some(SsaFunction {
        name: f.name.clone(),
        is_task: false,
        params,
        locals: b.locals,
        ret_ty: sig.ret_ty,
        blocks: b.blocks,
    })
}

fn lower_task_to_ssa(
    t: &TaskDecl,
    sigs: &HashMap<String, FnSigMeta>,
    unit_enums: &HashSet<String>,
    enum_tags: &HashMap<(String, String), i64>,
) -> Option<SsaFunction> {
    let mut b = SsaBuilder::new(sigs, unit_enums, enum_tags);
    b.lower_block(&t.body)?;
    if !b.cur_terminated() {
        b.set_term(SsaTerm::Return { val: None });
    }
    Some(SsaFunction {
        name: t.name.clone(),
        is_task: true,
        params: Vec::new(),
        locals: b.locals,
        ret_ty: SsaType::Void,
        blocks: b.blocks,
    })
}

fn type_expr_to_ssa(ty: &TypeExpr, unit_enums: &HashSet<String>) -> Option<SsaType> {
    if ty.optional || !ty.generics.is_empty() {
        return None;
    }
    if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
        return Some(SsaType::F64);
    }
    if unit_enums.contains(&ty.name) {
        return Some(SsaType::I64);
    }
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "Int" | "Port"
        | "Duration" => Some(SsaType::I64),
        "f16" | "bf16" | "f32" | "f64" | "Meters" | "Radians" | "Kilograms" | "Hertz"
        | "MetersPerSec" | "NewtonMeters" | "NmPerRad" | "Microseconds" => Some(SsaType::F64),
        "bool" | "Bool" => Some(SsaType::Bool),
        "str" | "Text" => Some(SsaType::Str),
        _ => None,
    }
}

fn parse_int_literal(raw: &str) -> Option<i64> {
    let clean = raw.replace('_', "");
    if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
        i64::from_str_radix(bin, 2).ok()
    } else if let Some(oct) = clean.strip_prefix("0o").or_else(|| clean.strip_prefix("0O")) {
        i64::from_str_radix(oct, 8).ok()
    } else {
        clean.parse::<i64>().ok()
    }
}

/// Formally verifies CFG targets, SSA single-assignment defs, local slots, and call arity.
pub fn verify_ssa_module(ssa: &SsaModule, ir_funcs: &[IrFunc]) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let ir_map: HashMap<&str, &IrFunc> = ir_funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    for func in ssa.funcs.values().chain(ssa.tasks.values()) {
        verify_ssa_function(func, ssa, &ir_map, &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn define_ssa_reg(
    reg_defs: &mut HashMap<SsaReg, SsaType>,
    fn_name: &str,
    dst: SsaReg,
    ty: SsaType,
    errors: &mut Vec<String>,
) {
    if reg_defs.insert(dst, ty).is_some() {
        errors.push(format!(
            "MulkIR-SSA function `{fn_name}` redefines register `%r{dst}`"
        ));
    }
}

fn verify_ssa_function(
    func: &SsaFunction,
    ssa: &SsaModule,
    ir_map: &HashMap<&str, &IrFunc>,
    errors: &mut Vec<String>,
) {
    if func.blocks.is_empty() {
        errors.push(format!("MulkIR-SSA function `{}` has no entry block", func.name));
        return;
    }
    let mut reg_defs: HashMap<SsaReg, SsaType> = HashMap::new();
    for bb in &func.blocks {
        for instr in &bb.instrs {
            match instr {
                SsaInstr::ConstInt { dst, .. } => {
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::ConstFloat { dst, .. } => {
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::F64, errors);
                }
                SsaInstr::ConstBool { dst, .. } => {
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Bool, errors);
                }
                SsaInstr::ConstStr { dst, .. } => {
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Str, errors);
                }
                SsaInstr::IntToFloat { dst, src } => {
                    if !reg_defs.contains_key(src) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` uses undefined `%r{}`",
                            func.name, src
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::F64, errors);
                }
                SsaInstr::LoadLocal { dst, slot, ty } => {
                    if (*slot as usize) >= func.locals.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` invalid local slot `${}`",
                            func.name, slot
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *ty, errors);
                }
                SsaInstr::StoreLocal { slot, val, .. } => {
                    if (*slot as usize) >= func.locals.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` invalid store slot `${}`",
                            func.name, slot
                        ));
                    }
                    if !reg_defs.contains_key(val) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` stores undefined `%r{}`",
                            func.name, val
                        ));
                    }
                }
                SsaInstr::BinOp {
                    dst, op, lhs, rhs, ty,
                } => {
                    if !reg_defs.contains_key(lhs) || !reg_defs.contains_key(rhs) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` binary `{}` uses undefined register",
                            func.name,
                            op.mnemonic()
                        ));
                    }
                    let res_ty = if op.is_comparison()
                        || matches!(op, SsaBinOp::And | SsaBinOp::Or)
                    {
                        SsaType::Bool
                    } else {
                        *ty
                    };
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, res_ty, errors);
                }
                SsaInstr::UnaryOp { dst, src, ty, .. } => {
                    if !reg_defs.contains_key(src) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unary op uses undefined `%r{}`",
                            func.name, src
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *ty, errors);
                }
                SsaInstr::Call {
                    dst,
                    callee,
                    args,
                    ret_ty,
                } => {
                    for a in args {
                        if !reg_defs.contains_key(a) {
                            errors.push(format!(
                                "MulkIR-SSA `{}` call arg `%r{}` undefined",
                                func.name, a
                            ));
                        }
                    }
                    if let Some(target_fn) = ssa.func(callee) {
                        if args.len() != target_fn.params.len() {
                            errors.push(format!(
                                "MulkIR-SSA `{}` call `{}` arity mismatch",
                                func.name, callee
                            ));
                        }
                    } else if let Some(ir_fn) = ir_map.get(callee.as_str()) {
                        if args.len() != ir_fn.params.len() {
                            errors.push(format!(
                                "MulkIR-SSA `{}` IR call `{}` arity mismatch",
                                func.name, callee
                            ));
                        }
                    }
                    if let Some(d) = dst {
                        define_ssa_reg(&mut reg_defs, &func.name, *d, *ret_ty, errors);
                    }
                }
                SsaInstr::SendConsole { val, .. } => {
                    if !reg_defs.contains_key(val) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` send uses undefined `%r{}`",
                            func.name, val
                        ));
                    }
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => {
                if *target >= func.blocks.len() {
                    errors.push(format!(
                        "MulkIR-SSA `{}` jumps out of bounds to bb{}",
                        func.name, target
                    ));
                }
            }
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                if !reg_defs.contains_key(cond) {
                    errors.push(format!(
                        "MulkIR-SSA `{}` branches on undefined `%r{}`",
                        func.name, cond
                    ));
                }
                if *then_bb >= func.blocks.len() || *else_bb >= func.blocks.len() {
                    errors.push(format!(
                        "MulkIR-SSA `{}` branch target out of bounds",
                        func.name
                    ));
                }
            }
            SsaTerm::Switch {
                scrutinee,
                cases,
                default_bb,
            } => {
                if !reg_defs.contains_key(scrutinee) {
                    errors.push(format!(
                        "MulkIR-SSA `{}` switches on undefined `%r{}`",
                        func.name, scrutinee
                    ));
                }
                if *default_bb >= func.blocks.len()
                    || cases.iter().any(|(_, t)| *t >= func.blocks.len())
                {
                    errors.push(format!(
                        "MulkIR-SSA `{}` switch target out of bounds",
                        func.name
                    ));
                }
            }
            SsaTerm::Return { val } => {
                if func.ret_ty != SsaType::Void && val.is_none() {
                    errors.push(format!(
                        "MulkIR-SSA `{}` missing return value",
                        func.name
                    ));
                }
                if let Some(v) = val {
                    if !reg_defs.contains_key(v) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` returns undefined `%r{}`",
                            func.name, v
                        ));
                    }
                }
            }
            SsaTerm::Unreachable => {}
        }
    }
}

/// Formats verified `MulkIR v0.3` SSA CFG blocks in canonical textual form.
pub fn format_ssa_module(ssa: &SsaModule) -> String {
    let mut out = format!("; MulkIR-SSA v0.3 module @{}\n", ssa.name);
    let mut fn_names: Vec<&String> = ssa.funcs.keys().collect();
    fn_names.sort();
    for name in fn_names {
        format_ssa_fn(&ssa.funcs[name], &mut out);
    }
    let mut task_names: Vec<&String> = ssa.tasks.keys().collect();
    task_names.sort();
    for name in task_names {
        format_ssa_fn(&ssa.tasks[name], &mut out);
    }
    out
}

fn format_ssa_fn(func: &SsaFunction, out: &mut String) {
    let kind = if func.is_task { "ssa.task" } else { "ssa.func" };
    let ps: Vec<String> = func
        .params
        .iter()
        .enumerate()
        .map(|(i, (n, t))| format!("${i}:{n}:{}", t.mnemonic()))
        .collect();
    let _ = writeln!(
        out,
        "{kind} @{}({}) -> {} {{",
        func.name,
        ps.join(", "),
        func.ret_ty.mnemonic()
    );
    for bb in &func.blocks {
        let _ = writeln!(out, "  bb{}_{}:", bb.id, bb.label);
        for instr in &bb.instrs {
            match instr {
                SsaInstr::ConstInt { dst, val } => {
                    let _ = writeln!(out, "    %r{dst} = const.i64 {val}");
                }
                SsaInstr::ConstFloat { dst, val } => {
                    let _ = writeln!(out, "    %r{dst} = const.f64 {val}");
                }
                SsaInstr::ConstBool { dst, val } => {
                    let _ = writeln!(out, "    %r{dst} = const.bool {val}");
                }
                SsaInstr::ConstStr { dst, val } => {
                    let _ = writeln!(out, "    %r{dst} = const.str {:?}", val);
                }
                SsaInstr::IntToFloat { dst, src } => {
                    let _ = writeln!(out, "    %r{dst} = sitofp.i64_to_f64 %r{src}");
                }
                SsaInstr::LoadLocal { dst, slot, ty } => {
                    let _ = writeln!(out, "    %r{dst} = load.{} ${slot}", ty.mnemonic());
                }
                SsaInstr::StoreLocal { slot, val, ty } => {
                    let _ = writeln!(out, "    store.{} ${slot}, %r{val}", ty.mnemonic());
                }
                SsaInstr::BinOp {
                    dst, op, lhs, rhs, ty,
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = {}.{} %r{lhs}, %r{rhs}",
                        op.mnemonic(),
                        ty.mnemonic()
                    );
                }
                SsaInstr::UnaryOp { dst, op, src, ty } => {
                    let m = match op {
                        SsaUnaryOp::Neg => "neg",
                        SsaUnaryOp::Not => "not",
                    };
                    let _ = writeln!(out, "    %r{dst} = {m}.{} %r{src}", ty.mnemonic());
                }
                SsaInstr::Call {
                    dst,
                    callee,
                    args,
                    ret_ty,
                } => {
                    let a_s: Vec<String> = args.iter().map(|r| format!("%r{r}")).collect();
                    if let Some(d) = dst {
                        let _ = writeln!(
                            out,
                            "    %r{d} = call.{} @{callee}({})",
                            ret_ty.mnemonic(),
                            a_s.join(", ")
                        );
                    } else {
                        let _ = writeln!(out, "    call.void @{callee}({})", a_s.join(", "));
                    }
                }
                SsaInstr::SendConsole { val, ty } => {
                    let _ = writeln!(out, "    send.{} console, %r{val}", ty.mnemonic());
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => {
                let _ = writeln!(out, "    br bb{target}_{}", func.blocks[*target].label);
            }
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                    let _ = writeln!(
                        out,
                        "    br.cond %r{cond}, bb{then_bb}_{}, bb{else_bb}_{}",
                        func.blocks[*then_bb].label, func.blocks[*else_bb].label
                    );
                }
                SsaTerm::Switch {
                    scrutinee,
                    cases,
                    default_bb,
                } => {
                    let c_s: Vec<String> = cases
                        .iter()
                        .map(|(v, t)| format!("i64 {v} -> bb{t}_{}", func.blocks[*t].label))
                        .collect();
                    let _ = writeln!(
                        out,
                        "    switch %r{scrutinee}, default bb{default_bb}_{}, [ {} ]",
                        func.blocks[*default_bb].label,
                        c_s.join(", ")
                    );
                }
            SsaTerm::Return { val: Some(v) } => {
                let _ = writeln!(out, "    ret %r{v}");
            }
            SsaTerm::Return { val: None } => {
                let _ = writeln!(out, "    ret void");
            }
            SsaTerm::Unreachable => {
                let _ = writeln!(out, "    unreachable");
            }
        }
    }
    out.push_str("}\n");
}

/// Scalar runtime value produced by the reference `MulkIR-SSA` evaluator.
#[derive(Debug, Clone, PartialEq)]
pub enum SsaVal {
    I64(i64),
    F64(f64),
    Bool(bool),
    Str(String),
    Void,
}

impl SsaVal {
    fn as_i64(&self) -> Result<i64, String> {
        match self {
            Self::I64(v) => Ok(*v),
            Self::Bool(b) => Ok(if *b { 1 } else { 0 }),
            other => Err(format!("expected i64 SSA value, got {other:?}")),
        }
    }

    fn as_f64(&self) -> Result<f64, String> {
        match self {
            Self::F64(v) => Ok(*v),
            Self::I64(v) => Ok(*v as f64),
            other => Err(format!("expected f64 SSA value, got {other:?}")),
        }
    }

    fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(b) => Ok(*b),
            Self::I64(v) => Ok(*v != 0),
            other => Err(format!("expected bool SSA value, got {other:?}")),
        }
    }
}

/// Executes a verified `SsaModule` entry task directly for 4-way differential oracle checks.
pub fn eval_ssa_task(ssa: &SsaModule, task_name: &str) -> Result<Vec<String>, String> {
    let task = ssa
        .task(task_name)
        .ok_or_else(|| format!("SSA task `{task_name}` not present"))?;
    let mut console = Vec::new();
    let mut depth = 0usize;
    let _ = eval_ssa_fn_rec(ssa, task, &[], &mut console, &mut depth)?;
    Ok(console)
}

fn eval_ssa_fn_rec(
    ssa: &SsaModule,
    func: &SsaFunction,
    args: &[SsaVal],
    console: &mut Vec<String>,
    depth: &mut usize,
) -> Result<SsaVal, String> {
    *depth += 1;
    if *depth > 1024 {
        return Err("MulkIR-SSA recursion limit exceeded".to_string());
    }
    let mut slots: Vec<SsaVal> = func
        .locals
        .iter()
        .map(|(_, ty)| match ty {
            SsaType::I64 => SsaVal::I64(0),
            SsaType::F64 => SsaVal::F64(0.0),
            SsaType::Bool => SsaVal::Bool(false),
            SsaType::Str => SsaVal::Str(String::new()),
            SsaType::Void => SsaVal::Void,
        })
        .collect();
    for (idx, v) in args.iter().enumerate() {
        if idx < slots.len() {
            slots[idx] = v.clone();
        }
    }
    let mut regs: HashMap<SsaReg, SsaVal> = HashMap::new();
    let mut bb_idx = 0usize;
    let mut steps = 0usize;
    loop {
        steps += 1;
        if steps > 10_000_000 {
            return Err("MulkIR-SSA evaluation step budget exceeded".to_string());
        }
        let bb = &func.blocks[bb_idx];
        for instr in &bb.instrs {
            match instr {
                SsaInstr::ConstInt { dst, val } => {
                    regs.insert(*dst, SsaVal::I64(*val));
                }
                SsaInstr::ConstFloat { dst, val } => {
                    regs.insert(*dst, SsaVal::F64(*val));
                }
                SsaInstr::ConstBool { dst, val } => {
                    regs.insert(*dst, SsaVal::Bool(*val));
                }
                SsaInstr::ConstStr { dst, val } => {
                    regs.insert(*dst, SsaVal::Str(val.clone()));
                }
                SsaInstr::IntToFloat { dst, src } => {
                    let v = regs[src].as_i64()?;
                    regs.insert(*dst, SsaVal::F64(v as f64));
                }
                SsaInstr::LoadLocal { dst, slot, .. } => {
                    regs.insert(*dst, slots[*slot as usize].clone());
                }
                SsaInstr::StoreLocal { slot, val, .. } => {
                    slots[*slot as usize] = regs[val].clone();
                }
                SsaInstr::BinOp {
                    dst,
                    op,
                    lhs,
                    rhs,
                    ty,
                } => {
                    let lv = &regs[lhs];
                    let rv = &regs[rhs];
                    let res = eval_ssa_binop(*op, lv, rv, *ty)?;
                    regs.insert(*dst, res);
                }
                SsaInstr::UnaryOp { dst, op, src, .. } => {
                    let v = match op {
                        SsaUnaryOp::Neg => match regs[src] {
                            SsaVal::I64(x) => SsaVal::I64(
                                x.checked_neg().ok_or("integer overflow in unary neg")?,
                            ),
                            SsaVal::F64(x) => SsaVal::F64(-x),
                            _ => return Err("invalid unary neg".to_string()),
                        },
                        SsaUnaryOp::Not => SsaVal::Bool(!regs[src].as_bool()?),
                    };
                    regs.insert(*dst, v);
                }
                SsaInstr::Call {
                    dst, callee, args, ..
                } => {
                    let callee_fn = ssa
                        .func(callee)
                        .ok_or_else(|| format!("undefined SSA callee `{callee}`"))?;
                    let call_args: Vec<SsaVal> = args.iter().map(|r| regs[r].clone()).collect();
                    let rv = eval_ssa_fn_rec(ssa, callee_fn, &call_args, console, depth)?;
                    if let Some(d) = dst {
                        regs.insert(*d, rv);
                    }
                }
                SsaInstr::SendConsole { val, .. } => {
                    let line = match &regs[val] {
                        SsaVal::I64(x) => format!("[console] {x}"),
                        SsaVal::F64(x) => format!("[console] {x:.3}"),
                        SsaVal::Bool(b) => format!("[console] {b}"),
                        SsaVal::Str(s) => s.clone(),
                        SsaVal::Void => "[console] ()".to_string(),
                    };
                    console.push(line);
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => bb_idx = *target,
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                bb_idx = if regs[cond].as_bool()? {
                    *then_bb
                } else {
                    *else_bb
                };
            }
            SsaTerm::Switch {
                scrutinee,
                cases,
                default_bb,
            } => {
                let sv = regs[scrutinee].as_i64()?;
                bb_idx = cases
                    .iter()
                    .find(|(v, _)| *v == sv)
                    .map(|(_, t)| *t)
                    .unwrap_or(*default_bb);
            }
            SsaTerm::Return { val } => {
                *depth -= 1;
                return Ok(val.map(|r| regs[&r].clone()).unwrap_or(SsaVal::Void));
            }
            SsaTerm::Unreachable => {
                return Err("MulkIR-SSA reached unreachable terminator".to_string());
            }
        }
    }
}

fn eval_ssa_binop(op: SsaBinOp, lv: &SsaVal, rv: &SsaVal, ty: SsaType) -> Result<SsaVal, String> {
    if matches!(op, SsaBinOp::And | SsaBinOp::Or) {
        let a = lv.as_bool()?;
        let b = rv.as_bool()?;
        return Ok(SsaVal::Bool(if op == SsaBinOp::And {
            a && b
        } else {
            a || b
        }));
    }
    if ty == SsaType::Bool && matches!(op, SsaBinOp::Eq | SsaBinOp::Ne) {
        let a = lv.as_bool()?;
        let b = rv.as_bool()?;
        return Ok(SsaVal::Bool(if op == SsaBinOp::Eq {
            a == b
        } else {
            a != b
        }));
    }
    if ty == SsaType::F64 {
        let a = lv.as_f64()?;
        let b = rv.as_f64()?;
        return Ok(match op {
            SsaBinOp::Add => SsaVal::F64(a + b),
            SsaBinOp::Sub => SsaVal::F64(a - b),
            SsaBinOp::Mul => SsaVal::F64(a * b),
            SsaBinOp::Div => SsaVal::F64(a / b),
            SsaBinOp::Eq => SsaVal::Bool(a == b),
            SsaBinOp::Ne => SsaVal::Bool(a != b),
            SsaBinOp::Lt => SsaVal::Bool(a < b),
            SsaBinOp::Le => SsaVal::Bool(a <= b),
            SsaBinOp::Gt => SsaVal::Bool(a > b),
            SsaBinOp::Ge => SsaVal::Bool(a >= b),
            _ => return Err("unsupported f64 binop".to_string()),
        });
    }
    let a = lv.as_i64()?;
    let b = rv.as_i64()?;
    Ok(match op {
        SsaBinOp::Add => SsaVal::I64(a.checked_add(b).ok_or("integer overflow in add")?),
        SsaBinOp::Sub => SsaVal::I64(a.checked_sub(b).ok_or("integer overflow in sub")?),
        SsaBinOp::Mul => SsaVal::I64(a.checked_mul(b).ok_or("integer overflow in mul")?),
        SsaBinOp::Div => {
            if b == 0 {
                return Err("division by zero trap".to_string());
            }
            SsaVal::I64(a.checked_div(b).ok_or("integer overflow in div")?)
        }
        SsaBinOp::Mod => {
            if b == 0 {
                return Err("modulo by zero trap".to_string());
            }
            SsaVal::I64(a.checked_rem(b).ok_or("integer overflow in mod")?)
        }
        SsaBinOp::Eq => SsaVal::Bool(a == b),
        SsaBinOp::Ne => SsaVal::Bool(a != b),
        SsaBinOp::Lt => SsaVal::Bool(a < b),
        SsaBinOp::Le => SsaVal::Bool(a <= b),
        SsaBinOp::Gt => SsaVal::Bool(a > b),
        SsaBinOp::Ge => SsaVal::Bool(a >= b),
        _ => return Err("unsupported i64 binop".to_string()),
    })
}
