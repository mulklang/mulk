use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use mulk_ast::*;

use crate::ir::{IrFunc, IrModule, IrType};

/// Virtual SSA value identifier (`%r0`, `%r1`, ...).
pub type SsaReg = u32;

/// Mutable stack-slot identifier (`$0`, `$1`, ...) for parameters, `let`, and `var` bindings.
pub type SsaSlot = u32;

/// Type system inside `MulkIR v0.3` SSA CFGs (scalars + composite table IDs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SsaType {
    I64,
    F64,
    Bool,
    Str,
    Void,
    Record(u32),
    Enum(u32),
    Array(u32),
    Fn(u32),
    Opt(u32),
    Bytes,
    AtomicI64,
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

    /// Formats the canonical base mnemonic type name.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::I64 => "i64",
            Self::F64 => "f64",
            Self::Bool => "bool",
            Self::Str => "str",
            Self::Void => "void",
            Self::Record(_) => "rec",
            Self::Enum(_) => "enum",
            Self::Array(_) => "arr",
            Self::Fn(_) => "fn",
            Self::Opt(_) => "opt",
            Self::Bytes => "bytes",
            Self::AtomicI64 => "atomic.i64",
        }
    }

    /// Formats the type including composite descriptor index when applicable.
    pub fn fmt_name(self, ssa: &SsaModule) -> String {
        match self {
            Self::Record(id) => ssa
                .records
                .get(id as usize)
                .map(|r| format!("rec.{}", r.name))
                .unwrap_or_else(|| format!("rec.{id}")),
            Self::Enum(id) => ssa
                .enums
                .get(id as usize)
                .map(|e| format!("enum.{}", e.name))
                .unwrap_or_else(|| format!("enum.{id}")),
            Self::Array(id) => ssa
                .arrays
                .get(id as usize)
                .map(|a| match a.fixed_len {
                    Some(n) => format!("arr[{};{}]", a.elem.fmt_name(ssa), n),
                    None => format!("list<{}>", a.elem.fmt_name(ssa)),
                })
                .unwrap_or_else(|| format!("arr.{id}")),
            Self::Fn(id) => format!("fn.{id}"),
            Self::Opt(id) => ssa
                .opts
                .get(id as usize)
                .map(|t| format!("opt<{}>", t.fmt_name(ssa)))
                .unwrap_or_else(|| format!("opt.{id}")),
            _ => self.mnemonic().to_string(),
        }
    }
}

/// SSA record type definition stored on `SsaModule`.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaRecordDef {
    pub name: String,
    pub fields: Vec<(String, SsaType)>,
}

/// SSA payload enum variant definition.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaEnumVariantDef {
    pub name: String,
    pub tag: i64,
    pub fields: Vec<SsaType>,
}

/// SSA payload enum type definition stored on `SsaModule`.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaEnumDef {
    pub name: String,
    pub variants: Vec<SsaEnumVariantDef>,
}

/// SSA array / list element descriptor stored on `SsaModule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SsaArrayDef {
    pub elem: SsaType,
    pub fixed_len: Option<usize>,
}

/// SSA closure signature stored on `SsaModule`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SsaClosureSig {
    pub params: Vec<SsaType>,
    pub ret_ty: SsaType,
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
    RecordLit {
        dst: SsaReg,
        rec_id: u32,
        fields: Vec<SsaReg>,
    },
    FieldGet {
        dst: SsaReg,
        obj: SsaReg,
        rec_id: u32,
        field_idx: u32,
        ty: SsaType,
    },
    FieldSet {
        dst: SsaReg,
        obj: SsaReg,
        rec_id: u32,
        field_idx: u32,
        val: SsaReg,
    },
    EnumConstruct {
        dst: SsaReg,
        enum_id: u32,
        tag: i64,
        fields: Vec<SsaReg>,
    },
    EnumTag {
        dst: SsaReg,
        obj: SsaReg,
        enum_id: u32,
    },
    EnumFieldGet {
        dst: SsaReg,
        obj: SsaReg,
        enum_id: u32,
        tag: i64,
        field_idx: u32,
        ty: SsaType,
    },
    ArrayLit {
        dst: SsaReg,
        arr_id: u32,
        elems: Vec<SsaReg>,
    },
    ListNew {
        dst: SsaReg,
        arr_id: u32,
    },
    ArrayLen {
        dst: SsaReg,
        arr: SsaReg,
        arr_id: u32,
    },
    ArrayGet {
        dst: SsaReg,
        arr: SsaReg,
        idx: SsaReg,
        arr_id: u32,
        elem_ty: SsaType,
    },
    ArraySet {
        arr: SsaReg,
        idx: SsaReg,
        val: SsaReg,
        arr_id: u32,
        elem_ty: SsaType,
    },
    ListPush {
        arr: SsaReg,
        val: SsaReg,
        arr_id: u32,
        elem_ty: SsaType,
    },
    ClosureMake {
        dst: SsaReg,
        fn_id: u32,
        helper_fn: String,
        captures: Vec<SsaReg>,
    },
    ClosureCall {
        dst: Option<SsaReg>,
        callee: SsaReg,
        fn_id: u32,
        args: Vec<SsaReg>,
        ret_ty: SsaType,
    },
    OptNone {
        dst: SsaReg,
        opt_id: u32,
    },
    OptSome {
        dst: SsaReg,
        opt_id: u32,
        val: SsaReg,
    },
    OptIsSome {
        dst: SsaReg,
        opt: SsaReg,
        opt_id: u32,
    },
    OptUnwrap {
        dst: SsaReg,
        opt: SsaReg,
        opt_id: u32,
        inner_ty: SsaType,
        line: usize,
    },
    BytesNew {
        dst: SsaReg,
    },
    BytesPush {
        buf: SsaReg,
        val: SsaReg,
        line: usize,
    },
    BytesLen {
        dst: SsaReg,
        buf: SsaReg,
    },
    BytesGet {
        dst: SsaReg,
        buf: SsaReg,
        idx: SsaReg,
        line: usize,
    },
    BytesSet {
        buf: SsaReg,
        idx: SsaReg,
        val: SsaReg,
        line: usize,
    },
    AtomicNew {
        dst: SsaReg,
        init: SsaReg,
    },
    AtomicLoad {
        dst: SsaReg,
        atom: SsaReg,
    },
    AtomicStore {
        atom: SsaReg,
        val: SsaReg,
    },
    AtomicAdd {
        dst: SsaReg,
        atom: SsaReg,
        delta: SsaReg,
        checked: bool,
        line: usize,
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

/// Verified CFG SSA function, closure helper, or task lowered from Mulk AST + `MulkIR v0.2`.
#[derive(Debug, Clone, PartialEq)]
pub struct SsaFunction {
    pub name: String,
    pub is_task: bool,
    pub is_closure: bool,
    pub capture_tys: Vec<SsaType>,
    pub params: Vec<(String, SsaType)>,
    pub locals: Vec<(String, SsaType)>,
    pub ret_ty: SsaType,
    pub blocks: Vec<SsaBlock>,
}

/// Collection of verified SSA functions, tasks, and composite type definitions for a module.
#[derive(Debug, Clone, Default)]
pub struct SsaModule {
    pub name: String,
    pub funcs: HashMap<String, SsaFunction>,
    pub tasks: HashMap<String, SsaFunction>,
    pub records: Vec<SsaRecordDef>,
    pub enums: Vec<SsaEnumDef>,
    pub arrays: Vec<SsaArrayDef>,
    pub closures: Vec<SsaClosureSig>,
    pub opts: Vec<SsaType>,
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

struct SsaTypeRegistry {
    unit_enums: HashSet<String>,
    unit_enum_tags: HashMap<(String, String), i64>,
    records: Vec<SsaRecordDef>,
    rec_by_name: HashMap<String, u32>,
    enums: Vec<SsaEnumDef>,
    enum_by_name: HashMap<String, u32>,
    arrays: Vec<SsaArrayDef>,
    arr_cache: HashMap<SsaArrayDef, u32>,
    closures: Vec<SsaClosureSig>,
    cls_cache: HashMap<SsaClosureSig, u32>,
    opts: Vec<SsaType>,
    opt_cache: HashMap<SsaType, u32>,
}

impl SsaTypeRegistry {
    fn build(main_module: &Module, imported_modules: &[Module]) -> Self {
        let mut reg = Self {
            unit_enums: HashSet::new(),
            unit_enum_tags: HashMap::new(),
            records: Vec::new(),
            rec_by_name: HashMap::new(),
            enums: Vec::new(),
            enum_by_name: HashMap::new(),
            arrays: Vec::new(),
            arr_cache: HashMap::new(),
            closures: Vec::new(),
            cls_cache: HashMap::new(),
            opts: Vec::new(),
            opt_cache: HashMap::new(),
        };
        let mut rec_decls: Vec<&RecordDecl> = Vec::new();
        let mut enum_decls: Vec<&EnumDecl> = Vec::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Enum(ed) if ed.type_params.is_empty() => {
                        if ed.variants.iter().all(|v| v.fields.is_empty()) {
                            reg.unit_enums.insert(ed.name.clone());
                            for (idx, v) in ed.variants.iter().enumerate() {
                                reg.unit_enum_tags
                                    .insert((ed.name.clone(), v.name.clone()), idx as i64);
                            }
                        } else {
                            enum_decls.push(ed);
                        }
                    }
                    Item::Record(rd) if !rd.is_table && rd.type_params.is_empty() => {
                        rec_decls.push(rd);
                    }
                    _ => {}
                }
            }
        }
        // Fixpoint pass resolving records and payload enums whose fields use SSA-supported types
        let mut resolved_recs: HashSet<String> = HashSet::new();
        let mut resolved_enums: HashSet<String> = HashSet::new();
        loop {
            let mut progress = false;
            for rd in &rec_decls {
                if resolved_recs.contains(&rd.name) {
                    continue;
                }
                let mut fields = Vec::with_capacity(rd.fields.len());
                let mut ok = true;
                for fl in &rd.fields {
                    if let Some(st) = reg.resolve_type_expr(&fl.ty) {
                        fields.push((fl.name.clone(), st));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let id = reg.records.len() as u32;
                    reg.records.push(SsaRecordDef {
                        name: rd.name.clone(),
                        fields,
                    });
                    reg.rec_by_name.insert(rd.name.clone(), id);
                    resolved_recs.insert(rd.name.clone());
                    progress = true;
                }
            }
            for ed in &enum_decls {
                if resolved_enums.contains(&ed.name) {
                    continue;
                }
                let mut variants = Vec::with_capacity(ed.variants.len());
                let mut ok = true;
                for (idx, v) in ed.variants.iter().enumerate() {
                    let mut vfields = Vec::with_capacity(v.fields.len());
                    for ft in &v.fields {
                        if let Some(st) = reg.resolve_type_expr(ft) {
                            vfields.push(st);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                    variants.push(SsaEnumVariantDef {
                        name: v.name.clone(),
                        tag: idx as i64,
                        fields: vfields,
                    });
                }
                if ok {
                    let id = reg.enums.len() as u32;
                    reg.enums.push(SsaEnumDef {
                        name: ed.name.clone(),
                        variants,
                    });
                    reg.enum_by_name.insert(ed.name.clone(), id);
                    resolved_enums.insert(ed.name.clone());
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        reg
    }

    fn intern_array(&mut self, elem: SsaType, fixed_len: Option<usize>) -> SsaType {
        let def = SsaArrayDef { elem, fixed_len };
        if let Some(&id) = self.arr_cache.get(&def) {
            return SsaType::Array(id);
        }
        let id = self.arrays.len() as u32;
        self.arrays.push(def);
        self.arr_cache.insert(def, id);
        SsaType::Array(id)
    }

    fn intern_closure(&mut self, params: Vec<SsaType>, ret_ty: SsaType) -> SsaType {
        let sig = SsaClosureSig { params, ret_ty };
        if let Some(&id) = self.cls_cache.get(&sig) {
            return SsaType::Fn(id);
        }
        let id = self.closures.len() as u32;
        self.closures.push(sig.clone());
        self.cls_cache.insert(sig, id);
        SsaType::Fn(id)
    }

    fn intern_opt(&mut self, inner: SsaType) -> SsaType {
        if let Some(&id) = self.opt_cache.get(&inner) {
            return SsaType::Opt(id);
        }
        let id = self.opts.len() as u32;
        self.opts.push(inner);
        self.opt_cache.insert(inner, id);
        SsaType::Opt(id)
    }

    fn resolve_type_expr(&mut self, ty: &TypeExpr) -> Option<SsaType> {
        if ty.optional {
            let mut inner_ty = ty.clone();
            inner_ty.optional = false;
            let inner = self.resolve_type_expr(&inner_ty)?;
            return Some(self.intern_opt(inner));
        }
        if ty.name == "Option" && ty.generics.len() == 1 {
            let inner = match &ty.generics[0] {
                TypeArg::Type(t) => self.resolve_type_expr(t)?,
                _ => return None,
            };
            return Some(self.intern_opt(inner));
        }
        if ty.name == "Atomic" && ty.generics.len() == 1 {
            let inner = match &ty.generics[0] {
                TypeArg::Type(t) => self.resolve_type_expr(t)?,
                _ => return None,
            };
            if inner == SsaType::I64 {
                return Some(SsaType::AtomicI64);
            }
            return None;
        }
        if ty.name == "Bytes" && ty.generics.is_empty() {
            return Some(SsaType::Bytes);
        }
        if ty.name == "Atomic" && ty.generics.is_empty() {
            return Some(SsaType::AtomicI64);
        }
        if ty.name == "Array" && ty.generics.len() == 2 {
            let elem = match &ty.generics[0] {
                TypeArg::Type(t) => self.resolve_type_expr(t)?,
                _ => return None,
            };
            let len = match &ty.generics[1] {
                TypeArg::Dim(DimArg::Const(n)) if *n > 0 => *n,
                _ => return None,
            };
            return Some(self.intern_array(elem, Some(len)));
        }
        if ty.name == "List" && ty.generics.len() == 1 {
            let elem = match &ty.generics[0] {
                TypeArg::Type(t) => self.resolve_type_expr(t)?,
                _ => return None,
            };
            return Some(self.intern_array(elem, None));
        }
        if ty.name == "Fn" && !ty.generics.is_empty() {
            let n_params = ty.generics.len() - 1;
            let mut ps = Vec::with_capacity(n_params);
            for g in &ty.generics[..n_params] {
                match g {
                    TypeArg::Type(t) => ps.push(self.resolve_type_expr(t)?),
                    _ => return None,
                }
            }
            let ret = match ty.generics.last()? {
                TypeArg::Type(t) => {
                    if t.name == "void" || t.name == "Void" {
                        SsaType::Void
                    } else {
                        self.resolve_type_expr(t)?
                    }
                }
                _ => return None,
            };
            return Some(self.intern_closure(ps, ret));
        }
        if !ty.generics.is_empty() {
            return None;
        }
        if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
            return Some(SsaType::F64);
        }
        if self.unit_enums.contains(&ty.name) {
            return Some(SsaType::I64);
        }
        if let Some(&id) = self.rec_by_name.get(&ty.name) {
            return Some(SsaType::Record(id));
        }
        if let Some(&id) = self.enum_by_name.get(&ty.name) {
            return Some(SsaType::Enum(id));
        }
        match ty.name.as_str() {
            "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "Int" | "Port"
            | "Duration" => Some(SsaType::I64),
            "f16" | "bf16" | "f32" | "f64" | "Meters" | "Radians" | "Kilograms" | "Hertz"
            | "MetersPerSec" | "NewtonMeters" | "NmPerRad" | "Microseconds" => Some(SsaType::F64),
            "bool" | "Bool" => Some(SsaType::Bool),
            "str" | "Text" => Some(SsaType::Str),
            "void" | "Void" => Some(SsaType::Void),
            _ => None,
        }
    }
}

/// Lowers eligible functions & tasks (including records, payload enums, arrays/lists & closures) into verified `MulkIR v0.3` SSA CFGs.
pub fn lower_and_verify_ssa(
    main_module: &Module,
    imported_modules: &[Module],
    ir: &IrModule,
) -> Result<SsaModule, Vec<String>> {
    let mut reg = SsaTypeRegistry::build(main_module, imported_modules);
    let sig_map = collect_eligible_fn_sigs(main_module, imported_modules, ir, &mut reg);
    let mut ssa_mod = SsaModule {
        name: ir.name.clone(),
        funcs: HashMap::new(),
        tasks: HashMap::new(),
        ..Default::default()
    };
    let mut closure_seq: usize = 0;

    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                if !ssa_mod.funcs.contains_key(&f.name) && sig_map.contains_key(&f.name) {
                    let mut extra_closures = Vec::new();
                    if let Some(ssa_fn) =
                        lower_func_to_ssa(f, &sig_map, &mut reg, &mut closure_seq, &mut extra_closures)
                    {
                        ssa_mod.funcs.insert(f.name.clone(), ssa_fn);
                        for cls in extra_closures {
                            ssa_mod.funcs.insert(cls.name.clone(), cls);
                        }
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
                let mut extra_closures = Vec::new();
                if let Some(ssa_task) =
                    lower_task_to_ssa(t, &sig_map, &mut reg, &mut closure_seq, &mut extra_closures)
                {
                    ssa_mod.tasks.insert(t.name.clone(), ssa_task);
                    for cls in extra_closures {
                        ssa_mod.funcs.insert(cls.name.clone(), cls);
                    }
                }
            }
        }
    }

    ssa_mod.records = reg.records;
    ssa_mod.enums = reg.enums;
    ssa_mod.arrays = reg.arrays;
    ssa_mod.closures = reg.closures;
    ssa_mod.opts = reg.opts;

    // Remove any function calling another local function that was not lifted into SsaModule,
    // and ensure non-scalar SSA functions called by un-lowered AST callers keep AST ABI.
    loop {
        prune_unlowered_callees(&mut ssa_mod);
        let ast_callees = collect_unlowered_ast_callees(main_module, imported_modules, &ssa_mod);
        let mismatched: Vec<String> = ssa_mod
            .funcs
            .iter()
            .filter(|(name, f)| !f.is_closure && ast_callees.contains(*name) && func_has_composite_abi(f))
            .map(|(n, _)| n.clone())
            .collect();
        if mismatched.is_empty() {
            break;
        }
        for m in mismatched {
            ssa_mod.funcs.remove(&m);
        }
    }
    verify_ssa_module(&ssa_mod, &ir.funcs)?;
    Ok(ssa_mod)
}

fn func_has_composite_abi(f: &SsaFunction) -> bool {
    let is_comp = |t: SsaType| {
        matches!(
            t,
            SsaType::Record(_)
                | SsaType::Enum(_)
                | SsaType::Array(_)
                | SsaType::Fn(_)
                | SsaType::Opt(_)
                | SsaType::Bytes
                | SsaType::AtomicI64
        )
    };
    is_comp(f.ret_ty) || f.params.iter().any(|(_, t)| is_comp(*t))
}

fn collect_unlowered_ast_callees(
    main_module: &Module,
    imported_modules: &[Module],
    ssa_mod: &SsaModule,
) -> HashSet<String> {
    let mut out = HashSet::new();
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            match item {
                Item::Func(f) if !ssa_mod.funcs.contains_key(&f.name) => {
                    collect_block_callees(&f.body, &mut out);
                }
                Item::Task(t) if !ssa_mod.tasks.contains_key(&t.name) => {
                    collect_block_callees(&t.body, &mut out);
                }
                _ => {}
            }
        }
    }
    out
}

fn collect_block_callees(blk: &Block, out: &mut HashSet<String>) {
    for st in &blk.stmts {
        match st {
            Stmt::Let { value, .. } => collect_expr_callees(value, out),
            Stmt::Assign { target, value, .. } => {
                collect_expr_callees(target, out);
                collect_expr_callees(value, out);
            }
            Stmt::Send { value, .. } => collect_expr_callees(value, out),
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                collect_expr_callees(v, out);
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_callees(cond, out);
                collect_block_callees(then_block, out);
                if let Some(eb) = else_block {
                    collect_block_callees(eb, out);
                }
            }
            Stmt::IfLet {
                expr: opt,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_callees(opt, out);
                collect_block_callees(then_block, out);
                if let Some(eb) = else_block {
                    collect_block_callees(eb, out);
                }
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_callees(cond, out);
                collect_block_callees(body, out);
            }
            Stmt::For {
                start, end, body, ..
            } => {
                collect_expr_callees(start, out);
                collect_expr_callees(end, out);
                collect_block_callees(body, out);
            }
            Stmt::ForEach { iter, body, .. } => {
                collect_expr_callees(iter, out);
                collect_block_callees(body, out);
            }
            Stmt::Block(b) | Stmt::Structured { body: b, .. } | Stmt::Cleanup { body: b, .. } => {
                collect_block_callees(b, out);
            }
            _ => {}
        }
    }
}

fn collect_expr_callees(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Ident(n) = &callee.kind {
                out.insert(n.clone());
            }
            collect_expr_callees(callee, out);
            for a in args {
                collect_expr_callees(&a.value, out);
            }
        }
        ExprKind::Paren(inner)
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Unary { expr: inner, .. }
        | ExprKind::Secret(inner) => collect_expr_callees(inner, out),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Coalesce { opt: left, fallback: right }
        | ExprKind::Latest { expr: left, fallback: right }
        | ExprKind::OrFail { expr: left, err: right } => {
            collect_expr_callees(left, out);
            collect_expr_callees(right, out);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_callees(cond, out);
            collect_expr_callees(then_expr, out);
            collect_expr_callees(else_expr, out);
        }
        ExprKind::Member { target, .. } | ExprKind::OptionalChain { target, .. } => {
            collect_expr_callees(target, out);
        }
        ExprKind::Index { target, index } => {
            collect_expr_callees(target, out);
            collect_expr_callees(index, out);
        }
        ExprKind::List(items) => {
            for it in items {
                collect_expr_callees(it, out);
            }
        }
        ExprKind::RecordLit { fields, .. } => {
            for (_, v) in fields {
                collect_expr_callees(v, out);
            }
        }
        ExprKind::Match { subject, arms } => {
            collect_expr_callees(subject, out);
            for arm in arms {
                collect_expr_callees(&arm.body, out);
            }
        }
        ExprKind::Block(b) | ExprKind::Closure { body: b, .. } => collect_block_callees(b, out),
        _ => {}
    }
}

fn collect_eligible_fn_sigs(
    main_module: &Module,
    imported_modules: &[Module],
    ir: &IrModule,
    reg: &mut SsaTypeRegistry,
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
                    let mut p_tys = Vec::with_capacity(f.params.len());
                    let mut ok = true;
                    for p in &f.params {
                        if let Some(st) = reg.resolve_type_expr(&p.ty) {
                            p_tys.push(st);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    let ret_ty = match &f.return_type {
                        None => Some(SsaType::Void),
                        Some(rt) => reg.resolve_type_expr(rt),
                    };
                    if let (true, Some(ret_ty)) = (ok, ret_ty) {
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
            SsaInstr::ClosureMake { helper_fn, .. } => !valid_names.contains(helper_fn),
            _ => false,
        })
    })
}

struct SsaBuilder<'a> {
    sigs: &'a HashMap<String, FnSigMeta>,
    reg: &'a mut SsaTypeRegistry,
    closure_seq: &'a mut usize,
    extra_closures: &'a mut Vec<SsaFunction>,
    locals: Vec<(String, SsaType)>,
    slot_map: HashMap<String, (SsaSlot, SsaType)>,
    blocks: Vec<SsaBlock>,
    cur_bb: usize,
    next_reg: u32,
    loop_stack: Vec<(usize, usize)>,
    match_seq: usize,
    ret_ty_hint: Option<SsaType>,
}

impl<'a> SsaBuilder<'a> {
    fn new(
        sigs: &'a HashMap<String, FnSigMeta>,
        reg: &'a mut SsaTypeRegistry,
        closure_seq: &'a mut usize,
        extra_closures: &'a mut Vec<SsaFunction>,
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
            reg,
            closure_seq,
            extra_closures,
            locals: Vec::new(),
            slot_map: HashMap::new(),
            blocks: vec![entry],
            cur_bb: 0,
            next_reg: 0,
            loop_stack: Vec::new(),
            match_seq: 0,
            ret_ty_hint: None,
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

    fn push_scoped_slot(&mut self, name: &str, ty: SsaType) -> (SsaSlot, Option<(SsaSlot, SsaType)>) {
        let prev = self.slot_map.get(name).copied();
        let slot = self.locals.len() as SsaSlot;
        self.locals.push((name.to_string(), ty));
        self.slot_map.insert(name.to_string(), (slot, ty));
        (slot, prev)
    }

    fn restore_scoped_slot(&mut self, name: &str, prev: Option<(SsaSlot, SsaType)>) {
        if let Some(p) = prev {
            self.slot_map.insert(name.to_string(), p);
        } else {
            self.slot_map.remove(name);
        }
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
                let explicit = match ty {
                    Some(t) => Some(self.reg.resolve_type_expr(t)?),
                    None => None,
                };
                let (val_reg, val_ty) = self.lower_expr_hint(value, explicit)?;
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
            Stmt::Assign { target, value, .. } => match &target.kind {
                ExprKind::Ident(name) => {
                    let (slot, target_ty) = *self.slot_map.get(name)?;
                    let (val_reg, val_ty) = self.lower_expr_hint(value, Some(target_ty))?;
                    let val_reg = self.coerce_reg(val_reg, val_ty, target_ty)?;
                    self.emit(SsaInstr::StoreLocal {
                        slot,
                        val: val_reg,
                        ty: target_ty,
                    });
                    Some(())
                }
                ExprKind::Member { target: inner, member } => {
                    let ExprKind::Ident(var_name) = &inner.kind else {
                        return None;
                    };
                    let (slot, target_ty) = *self.slot_map.get(var_name)?;
                    let SsaType::Record(rec_id) = target_ty else {
                        return None;
                    };
                    let (field_idx, field_ty) = self.reg.records.get(rec_id as usize)?.fields
                        .iter()
                        .enumerate()
                        .find(|(_, (fnm, _))| fnm == member)
                        .map(|(idx, (_, ft))| (idx as u32, *ft))?;
                    let cur_obj = self.alloc_reg();
                    self.emit(SsaInstr::LoadLocal {
                        dst: cur_obj,
                        slot,
                        ty: target_ty,
                    });
                    let (val_reg, val_ty) = self.lower_expr_hint(value, Some(field_ty))?;
                    let val_reg = self.coerce_reg(val_reg, val_ty, field_ty)?;
                    let updated = self.alloc_reg();
                    self.emit(SsaInstr::FieldSet {
                        dst: updated,
                        obj: cur_obj,
                        rec_id,
                        field_idx,
                        val: val_reg,
                    });
                    self.emit(SsaInstr::StoreLocal {
                        slot,
                        val: updated,
                        ty: target_ty,
                    });
                    Some(())
                }
                ExprKind::Index { target: arr_e, index } => {
                    let (arr_r, arr_ty) = self.lower_expr(arr_e)?;
                    let (idx_r, idx_ty) = self.lower_expr(index)?;
                    if idx_ty != SsaType::I64 {
                        return None;
                    }
                    if arr_ty == SsaType::Bytes {
                        let (val_r, val_ty) = self.lower_expr_hint(value, Some(SsaType::I64))?;
                        let val_r = self.coerce_reg(val_r, val_ty, SsaType::I64)?;
                        self.emit_at(
                            SsaInstr::BytesSet {
                                buf: arr_r,
                                idx: idx_r,
                                val: val_r,
                                line: target.span.line,
                            },
                            target.span.line as u32,
                        );
                        return Some(());
                    }
                    let SsaType::Array(arr_id) = arr_ty else {
                        return None;
                    };
                    let elem_ty = self.reg.arrays.get(arr_id as usize)?.elem;
                    let (val_r, val_ty) = self.lower_expr_hint(value, Some(elem_ty))?;
                    let val_r = self.coerce_reg(val_r, val_ty, elem_ty)?;
                    self.emit_at(
                        SsaInstr::ArraySet {
                            arr: arr_r,
                            idx: idx_r,
                            val: val_r,
                            arr_id,
                            elem_ty,
                        },
                        target.span.line as u32,
                    );
                    Some(())
                }
                _ => None,
            },
            Stmt::Return { value, .. } => {
                let hint = self.ret_ty_hint;
                let ret_reg = if let Some(v) = value {
                    let (rr, rty) = self.lower_expr_hint(v, hint)?;
                    if let Some(ht) = hint {
                        if ht != SsaType::Void {
                            Some(self.coerce_reg(rr, rty, ht)?)
                        } else {
                            Some(rr)
                        }
                    } else {
                        Some(rr)
                    }
                } else {
                    None
                };
                self.set_term(SsaTerm::Return { val: ret_reg });
                Some(())
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                span,
            } => {
                let (opt_r, opt_ty) = self.lower_expr(expr)?;
                let SsaType::Opt(opt_id) = opt_ty else {
                    return None;
                };
                let inner_ty = *self.reg.opts.get(opt_id as usize)?;
                let is_some_r = self.alloc_reg();
                self.emit(SsaInstr::OptIsSome {
                    dst: is_some_r,
                    opt: opt_r,
                    opt_id,
                });
                let then_bb = self.new_block("iflet_then");
                let else_bb = if else_block.is_some() {
                    self.new_block("iflet_else")
                } else {
                    0
                };
                let merge_bb = self.new_block("iflet_merge");
                let target_else = if else_block.is_some() {
                    else_bb
                } else {
                    merge_bb
                };
                self.set_term(SsaTerm::Branch {
                    cond: is_some_r,
                    then_bb,
                    else_bb: target_else,
                });

                self.cur_bb = then_bb;
                let un_r = self.alloc_reg();
                self.emit_at(
                    SsaInstr::OptUnwrap {
                        dst: un_r,
                        opt: opt_r,
                        opt_id,
                        inner_ty,
                        line: span.line,
                    },
                    span.line as u32,
                );
                let (slot, prev) = self.push_scoped_slot(name, inner_ty);
                self.emit(SsaInstr::StoreLocal {
                    slot,
                    val: un_r,
                    ty: inner_ty,
                });
                self.lower_block(then_block)?;
                self.restore_scoped_slot(name, prev);
                let then_falls = !self.cur_terminated();
                self.set_term(SsaTerm::Jump { target: merge_bb });

                let mut else_falls = else_block.is_none();
                if let Some(eb) = else_block {
                    self.cur_bb = else_bb;
                    self.lower_block(eb)?;
                    else_falls = !self.cur_terminated();
                    self.set_term(SsaTerm::Jump { target: merge_bb });
                }
                self.cur_bb = if then_falls || else_falls {
                    merge_bb
                } else {
                    then_bb
                };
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
            Stmt::ForEach {
                var, iter, body, ..
            } => {
                let (arr_r, arr_ty) = self.lower_expr(iter)?;
                let SsaType::Array(arr_id) = arr_ty else {
                    return None;
                };
                let elem_ty = self.reg.arrays.get(arr_id as usize)?.elem;
                let arr_slot = self.alloc_slot(&format!("__fe_arr_{}", self.locals.len()), arr_ty);
                self.emit(SsaInstr::StoreLocal {
                    slot: arr_slot,
                    val: arr_r,
                    ty: arr_ty,
                });
                let iv_slot = self.alloc_slot(&format!("__fe_idx_{}", self.locals.len()), SsaType::I64);
                let zero_r = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst: zero_r, val: 0 });
                self.emit(SsaInstr::StoreLocal {
                    slot: iv_slot,
                    val: zero_r,
                    ty: SsaType::I64,
                });

                let hdr_bb = self.new_block("foreach_hdr");
                let body_bb = self.new_block("foreach_body");
                let step_bb = self.new_block("foreach_step");
                let exit_bb = self.new_block("foreach_exit");
                self.set_term(SsaTerm::Jump { target: hdr_bb });

                self.cur_bb = hdr_bb;
                let cur_arr = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: cur_arr,
                    slot: arr_slot,
                    ty: arr_ty,
                });
                let len_r = self.alloc_reg();
                self.emit(SsaInstr::ArrayLen {
                    dst: len_r,
                    arr: cur_arr,
                    arr_id,
                });
                let cur_iv = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: cur_iv,
                    slot: iv_slot,
                    ty: SsaType::I64,
                });
                let cmp_r = self.alloc_reg();
                self.emit(SsaInstr::BinOp {
                    dst: cmp_r,
                    op: SsaBinOp::Lt,
                    lhs: cur_iv,
                    rhs: len_r,
                    ty: SsaType::I64,
                });
                self.set_term(SsaTerm::Branch {
                    cond: cmp_r,
                    then_bb: body_bb,
                    else_bb: exit_bb,
                });

                self.loop_stack.push((step_bb, exit_bb));
                self.cur_bb = body_bb;
                let b_arr = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: b_arr,
                    slot: arr_slot,
                    ty: arr_ty,
                });
                let b_iv = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: b_iv,
                    slot: iv_slot,
                    ty: SsaType::I64,
                });
                let elem_r = self.alloc_reg();
                self.emit(SsaInstr::ArrayGet {
                    dst: elem_r,
                    arr: b_arr,
                    idx: b_iv,
                    arr_id,
                    elem_ty,
                });
                let (v_slot, prev) = self.push_scoped_slot(var, elem_ty);
                self.emit(SsaInstr::StoreLocal {
                    slot: v_slot,
                    val: elem_r,
                    ty: elem_ty,
                });
                self.lower_block(body)?;
                self.restore_scoped_slot(var, prev);
                self.set_term(SsaTerm::Jump { target: step_bb });
                self.loop_stack.pop();

                self.cur_bb = step_bb;
                let s_iv = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst: s_iv,
                    slot: iv_slot,
                    ty: SsaType::I64,
                });
                let one_r = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst: one_r, val: 1 });
                let next_iv = self.alloc_reg();
                self.emit(SsaInstr::BinOp {
                    dst: next_iv,
                    op: SsaBinOp::Add,
                    lhs: s_iv,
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
        self.lower_expr_hint(expr, None)
    }

    fn lower_expr_hint(
        &mut self,
        expr: &Expr,
        hint: Option<SsaType>,
    ) -> Option<(SsaReg, SsaType)> {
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
                // 1. Static constructor calls: List.new(), Bytes.new(), Atomic.new(v), Enum.Variant(...)
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(cls_name) = &target.kind {
                        if cls_name == "List" && member == "new" && args.is_empty() {
                            let arr_ty = match hint {
                                Some(SsaType::Array(aid)) => SsaType::Array(aid),
                                _ => self.reg.intern_array(SsaType::I64, None),
                            };
                            let SsaType::Array(arr_id) = arr_ty else {
                                return None;
                            };
                            let dst = self.alloc_reg();
                            self.emit(SsaInstr::ListNew { dst, arr_id });
                            return Some((dst, arr_ty));
                        }
                        if cls_name == "Bytes" && member == "new" && args.is_empty() {
                            let dst = self.alloc_reg();
                            self.emit(SsaInstr::BytesNew { dst });
                            return Some((dst, SsaType::Bytes));
                        }
                        if cls_name == "Atomic"
                            && member == "new"
                            && args.len() == 1
                            && args[0].label.is_none()
                        {
                            let (iv, it) =
                                self.lower_expr_hint(&args[0].value, Some(SsaType::I64))?;
                            let iv = self.coerce_reg(iv, it, SsaType::I64)?;
                            let dst = self.alloc_reg();
                            self.emit(SsaInstr::AtomicNew { dst, init: iv });
                            return Some((dst, SsaType::AtomicI64));
                        }
                        // Payload enum constructor Enum.Variant(arg0, ...)
                        if let Some(&enum_id) = self.reg.enum_by_name.get(cls_name) {
                            let vdef = self.reg.enums[enum_id as usize]
                                .variants
                                .iter()
                                .find(|v| &v.name == member)?
                                .clone();
                            if args.len() != vdef.fields.len() {
                                return None;
                            }
                            let mut fregs = Vec::with_capacity(args.len());
                            for (a, fty) in args.iter().zip(&vdef.fields) {
                                if a.label.is_some() {
                                    return None;
                                }
                                let (ar, aty) = self.lower_expr_hint(&a.value, Some(*fty))?;
                                fregs.push(self.coerce_reg(ar, aty, *fty)?);
                            }
                            let dst = self.alloc_reg();
                            self.emit(SsaInstr::EnumConstruct {
                                dst,
                                enum_id,
                                tag: vdef.tag,
                                fields: fregs,
                            });
                            return Some((dst, SsaType::Enum(enum_id)));
                        }
                    }
                    // Method calls on Opt<T>, Bytes, Atomic<i64>, List / Array
                    let (recv_r, recv_ty) = self.lower_expr(target)?;
                    match recv_ty {
                        SsaType::Opt(opt_id) => {
                            let inner_ty = *self.reg.opts.get(opt_id as usize)?;
                            match member.as_str() {
                                "isSome" if args.is_empty() => {
                                    let dst = self.alloc_reg();
                                    self.emit(SsaInstr::OptIsSome {
                                        dst,
                                        opt: recv_r,
                                        opt_id,
                                    });
                                    return Some((dst, SsaType::Bool));
                                }
                                "isNone" if args.is_empty() => {
                                    let has = self.alloc_reg();
                                    self.emit(SsaInstr::OptIsSome {
                                        dst: has,
                                        opt: recv_r,
                                        opt_id,
                                    });
                                    let dst = self.alloc_reg();
                                    self.emit(SsaInstr::UnaryOp {
                                        dst,
                                        op: SsaUnaryOp::Not,
                                        src: has,
                                        ty: SsaType::Bool,
                                    });
                                    return Some((dst, SsaType::Bool));
                                }
                                "unwrap" if args.is_empty() => {
                                    let dst = self.alloc_reg();
                                    self.emit_at(
                                        SsaInstr::OptUnwrap {
                                            dst,
                                            opt: recv_r,
                                            opt_id,
                                            inner_ty,
                                            line: expr.span.line,
                                        },
                                        expr.span.line as u32,
                                    );
                                    return Some((dst, inner_ty));
                                }
                                _ => return None,
                            }
                        }
                        SsaType::Bytes => match member.as_str() {
                            "len" if args.is_empty() => {
                                let dst = self.alloc_reg();
                                self.emit(SsaInstr::BytesLen { dst, buf: recv_r });
                                return Some((dst, SsaType::I64));
                            }
                            "addByte" if args.len() == 1 && args[0].label.is_none() => {
                                let (vr, vt) =
                                    self.lower_expr_hint(&args[0].value, Some(SsaType::I64))?;
                                let vr = self.coerce_reg(vr, vt, SsaType::I64)?;
                                self.emit_at(
                                    SsaInstr::BytesPush {
                                        buf: recv_r,
                                        val: vr,
                                        line: expr.span.line,
                                    },
                                    expr.span.line as u32,
                                );
                                let ok = self.alloc_reg();
                                self.emit(SsaInstr::ConstInt { dst: ok, val: 1 });
                                return Some((ok, SsaType::I64));
                            }
                            "get" if args.len() == 1 && args[0].label.is_none() => {
                                let (ir, it) = self.lower_expr(&args[0].value)?;
                                if it != SsaType::I64 {
                                    return None;
                                }
                                let dst = self.alloc_reg();
                                self.emit_at(
                                    SsaInstr::BytesGet {
                                        dst,
                                        buf: recv_r,
                                        idx: ir,
                                        line: expr.span.line,
                                    },
                                    expr.span.line as u32,
                                );
                                return Some((dst, SsaType::I64));
                            }
                            "set" if args.len() == 2 && args.iter().all(|a| a.label.is_none()) => {
                                let (ir, it) = self.lower_expr(&args[0].value)?;
                                if it != SsaType::I64 {
                                    return None;
                                }
                                let (vr, vt) =
                                    self.lower_expr_hint(&args[1].value, Some(SsaType::I64))?;
                                let vr = self.coerce_reg(vr, vt, SsaType::I64)?;
                                self.emit_at(
                                    SsaInstr::BytesSet {
                                        buf: recv_r,
                                        idx: ir,
                                        val: vr,
                                        line: expr.span.line,
                                    },
                                    expr.span.line as u32,
                                );
                                let ok = self.alloc_reg();
                                self.emit(SsaInstr::ConstInt { dst: ok, val: 0 });
                                return Some((ok, SsaType::I64));
                            }
                            "free" if args.is_empty() => {
                                let ok = self.alloc_reg();
                                self.emit(SsaInstr::ConstInt { dst: ok, val: 0 });
                                return Some((ok, SsaType::I64));
                            }
                            _ => return None,
                        },
                        SsaType::AtomicI64 => match member.as_str() {
                            "load" if args.is_empty() => {
                                let dst = self.alloc_reg();
                                self.emit(SsaInstr::AtomicLoad { dst, atom: recv_r });
                                return Some((dst, SsaType::I64));
                            }
                            "store" if args.len() == 1 && args[0].label.is_none() => {
                                let (vr, vt) =
                                    self.lower_expr_hint(&args[0].value, Some(SsaType::I64))?;
                                let vr = self.coerce_reg(vr, vt, SsaType::I64)?;
                                self.emit(SsaInstr::AtomicStore {
                                    atom: recv_r,
                                    val: vr,
                                });
                                let ok = self.alloc_reg();
                                self.emit(SsaInstr::ConstInt { dst: ok, val: 0 });
                                return Some((ok, SsaType::Void));
                            }
                            "add" | "wrappingAdd"
                                if args.len() == 1 && args[0].label.is_none() =>
                            {
                                let (dr, dt) =
                                    self.lower_expr_hint(&args[0].value, Some(SsaType::I64))?;
                                let dr = self.coerce_reg(dr, dt, SsaType::I64)?;
                                let dst = self.alloc_reg();
                                self.emit_at(
                                    SsaInstr::AtomicAdd {
                                        dst,
                                        atom: recv_r,
                                        delta: dr,
                                        checked: member == "add",
                                        line: expr.span.line,
                                    },
                                    expr.span.line as u32,
                                );
                                return Some((dst, SsaType::I64));
                            }
                            _ => return None,
                        },
                        SsaType::Array(arr_id) => {
                            let elem_ty = self.reg.arrays[arr_id as usize].elem;
                            match member.as_str() {
                                "len" if args.is_empty() => {
                                    let dst = self.alloc_reg();
                                    self.emit(SsaInstr::ArrayLen {
                                        dst,
                                        arr: recv_r,
                                        arr_id,
                                    });
                                    return Some((dst, SsaType::I64));
                                }
                                "get" if args.len() == 1 && args[0].label.is_none() => {
                                    let (idx_r, idx_ty) = self.lower_expr(&args[0].value)?;
                                    if idx_ty != SsaType::I64 {
                                        return None;
                                    }
                                    let dst = self.alloc_reg();
                                    self.emit_at(
                                        SsaInstr::ArrayGet {
                                            dst,
                                            arr: recv_r,
                                            idx: idx_r,
                                            arr_id,
                                            elem_ty,
                                        },
                                        expr.span.line as u32,
                                    );
                                    return Some((dst, elem_ty));
                                }
                                "set"
                                    if args.len() == 2
                                        && args.iter().all(|a| a.label.is_none()) =>
                                {
                                    let (idx_r, idx_ty) = self.lower_expr(&args[0].value)?;
                                    if idx_ty != SsaType::I64 {
                                        return None;
                                    }
                                    let (val_r, val_ty) =
                                        self.lower_expr_hint(&args[1].value, Some(elem_ty))?;
                                    let val_r = self.coerce_reg(val_r, val_ty, elem_ty)?;
                                    self.emit_at(
                                        SsaInstr::ArraySet {
                                            arr: recv_r,
                                            idx: idx_r,
                                            val: val_r,
                                            arr_id,
                                            elem_ty,
                                        },
                                        expr.span.line as u32,
                                    );
                                    let ok = self.alloc_reg();
                                    self.emit(SsaInstr::ConstInt { dst: ok, val: 1 });
                                    return Some((ok, SsaType::I64));
                                }
                                "add" if args.len() == 1 && args[0].label.is_none() => {
                                    if self.reg.arrays[arr_id as usize].fixed_len.is_some() {
                                        return None;
                                    }
                                    let (val_r, val_ty) =
                                        self.lower_expr_hint(&args[0].value, Some(elem_ty))?;
                                    let val_r = self.coerce_reg(val_r, val_ty, elem_ty)?;
                                    self.emit(SsaInstr::ListPush {
                                        arr: recv_r,
                                        val: val_r,
                                        arr_id,
                                        elem_ty,
                                    });
                                    let ok = self.alloc_reg();
                                    self.emit(SsaInstr::ConstInt { dst: ok, val: 1 });
                                    return Some((ok, SsaType::I64));
                                }
                                "free" if args.is_empty() => {
                                    let ok = self.alloc_reg();
                                    self.emit(SsaInstr::ConstInt { dst: ok, val: 0 });
                                    return Some((ok, SsaType::I64));
                                }
                                _ => return None,
                            }
                        }
                        _ => return None,
                    }
                }
                // 2. Builtin `some(x)` / `none()`, direct fn call, OR closure-variable indirect call
                let ExprKind::Ident(fn_name) = &callee.kind else {
                    return None;
                };
                if fn_name == "none" && args.is_empty() {
                    let SsaType::Opt(opt_id) = (match hint {
                        Some(SsaType::Opt(oid)) => SsaType::Opt(oid),
                        _ => self.reg.intern_opt(SsaType::I64),
                    }) else {
                        return None;
                    };
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::OptNone { dst, opt_id });
                    return Some((dst, SsaType::Opt(opt_id)));
                }
                if fn_name == "some" && args.len() == 1 && args[0].label.is_none() {
                    let hint_inner = match hint {
                        Some(SsaType::Opt(oid)) => self.reg.opts.get(oid as usize).copied(),
                        _ => None,
                    };
                    let (vr, vt) = self.lower_expr_hint(&args[0].value, hint_inner)?;
                    let inner_ty = hint_inner.unwrap_or(vt);
                    let vr = self.coerce_reg(vr, vt, inner_ty)?;
                    let SsaType::Opt(opt_id) = self.reg.intern_opt(inner_ty) else {
                        return None;
                    };
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::OptSome {
                        dst,
                        opt_id,
                        val: vr,
                    });
                    return Some((dst, SsaType::Opt(opt_id)));
                }
                if let Some(&(slot, SsaType::Fn(fn_id))) = self.slot_map.get(fn_name) {
                    let cls_sig = self.reg.closures[fn_id as usize].clone();
                    if args.len() != cls_sig.params.len() {
                        return None;
                    }
                    let cls_r = self.alloc_reg();
                    self.emit(SsaInstr::LoadLocal {
                        dst: cls_r,
                        slot,
                        ty: SsaType::Fn(fn_id),
                    });
                    let mut arg_regs = Vec::with_capacity(args.len());
                    for (arg, expected_ty) in args.iter().zip(&cls_sig.params) {
                        if arg.label.is_some() {
                            return None;
                        }
                        let (r, ty) = self.lower_expr_hint(&arg.value, Some(*expected_ty))?;
                        arg_regs.push(self.coerce_reg(r, ty, *expected_ty)?);
                    }
                    if cls_sig.ret_ty == SsaType::Void {
                        self.emit(SsaInstr::ClosureCall {
                            dst: None,
                            callee: cls_r,
                            fn_id,
                            args: arg_regs,
                            ret_ty: SsaType::Void,
                        });
                        let dummy = self.alloc_reg();
                        self.emit(SsaInstr::ConstInt { dst: dummy, val: 0 });
                        return Some((dummy, SsaType::Void));
                    }
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::ClosureCall {
                        dst: Some(dst),
                        callee: cls_r,
                        fn_id,
                        args: arg_regs,
                        ret_ty: cls_sig.ret_ty,
                    });
                    return Some((dst, cls_sig.ret_ty));
                }
                let sig = self.sigs.get(fn_name)?;
                if args.len() != sig.param_tys.len() {
                    return None;
                }
                let mut arg_regs = Vec::with_capacity(args.len());
                for (arg, expected_ty) in args.iter().zip(&sig.param_tys) {
                    if arg.label.is_some() {
                        return None;
                    }
                    let (r, ty) = self.lower_expr_hint(&arg.value, Some(*expected_ty))?;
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
            ExprKind::RecordLit { name, fields } => {
                let &rec_id = self.reg.rec_by_name.get(name)?;
                let rec_def = self.reg.records[rec_id as usize].clone();
                if fields.len() != rec_def.fields.len() {
                    return None;
                }
                let named_map: HashMap<&str, &Expr> = if fields.iter().all(|(k, _)| !k.is_empty()) {
                    fields.iter().map(|(k, e)| (k.as_str(), e)).collect()
                } else {
                    HashMap::new()
                };
                let mut fregs = Vec::with_capacity(rec_def.fields.len());
                for (idx, (fname, fty)) in rec_def.fields.iter().enumerate() {
                    let val_expr = if !named_map.is_empty() {
                        *named_map.get(fname.as_str())?
                    } else {
                        &fields[idx].1
                    };
                    let (fr, f_got) = self.lower_expr_hint(val_expr, Some(*fty))?;
                    fregs.push(self.coerce_reg(fr, f_got, *fty)?);
                }
                let dst = self.alloc_reg();
                self.emit(SsaInstr::RecordLit {
                    dst,
                    rec_id,
                    fields: fregs,
                });
                Some((dst, SsaType::Record(rec_id)))
            }
            ExprKind::List(items) => {
                let (hint_elem, hint_fixed) = match hint {
                    Some(SsaType::Array(aid)) => {
                        let d = self.reg.arrays[aid as usize];
                        (Some(d.elem), d.fixed_len)
                    }
                    _ => (None, Some(items.len())),
                };
                let mut elem_regs = Vec::with_capacity(items.len());
                let mut elem_ty_opt = hint_elem;
                for it in items {
                    let (er, ety) = self.lower_expr_hint(it, elem_ty_opt)?;
                    if elem_ty_opt.is_none() {
                        elem_ty_opt = Some(ety);
                    }
                    let expected = elem_ty_opt.unwrap();
                    elem_regs.push(self.coerce_reg(er, ety, expected)?);
                }
                let elem_ty = elem_ty_opt.unwrap_or(SsaType::I64);
                let arr_ty = match hint {
                    Some(SsaType::Array(aid)) => SsaType::Array(aid),
                    _ => self.reg.intern_array(elem_ty, hint_fixed),
                };
                let SsaType::Array(arr_id) = arr_ty else {
                    return None;
                };
                let dst = self.alloc_reg();
                if items.is_empty() && hint_fixed.is_none() {
                    self.emit(SsaInstr::ListNew { dst, arr_id });
                } else {
                    self.emit(SsaInstr::ArrayLit {
                        dst,
                        arr_id,
                        elems: elem_regs,
                    });
                }
                Some((dst, arr_ty))
            }
            ExprKind::Index { target, index } => {
                let (arr_r, arr_ty) = self.lower_expr(target)?;
                let (idx_r, idx_ty) = self.lower_expr(index)?;
                if idx_ty != SsaType::I64 {
                    return None;
                }
                if arr_ty == SsaType::Bytes {
                    let dst = self.alloc_reg();
                    self.emit_at(
                        SsaInstr::BytesGet {
                            dst,
                            buf: arr_r,
                            idx: idx_r,
                            line: expr.span.line,
                        },
                        expr.span.line as u32,
                    );
                    return Some((dst, SsaType::I64));
                }
                let SsaType::Array(arr_id) = arr_ty else {
                    return None;
                };
                let elem_ty = self.reg.arrays[arr_id as usize].elem;
                let dst = self.alloc_reg();
                self.emit_at(
                    SsaInstr::ArrayGet {
                        dst,
                        arr: arr_r,
                        idx: idx_r,
                        arr_id,
                        elem_ty,
                    },
                    expr.span.line as u32,
                );
                Some((dst, elem_ty))
            }
            ExprKind::Coalesce { opt, fallback }
            | ExprKind::Latest {
                expr: opt,
                fallback,
            } => {
                let opt_hint = hint.map(|h| self.reg.intern_opt(h));
                let (opt_r, opt_ty) = self.lower_expr_hint(opt, opt_hint)?;
                let SsaType::Opt(opt_id) = opt_ty else {
                    return None;
                };
                let inner_ty = *self.reg.opts.get(opt_id as usize)?;
                let is_some_r = self.alloc_reg();
                self.emit(SsaInstr::OptIsSome {
                    dst: is_some_r,
                    opt: opt_r,
                    opt_id,
                });
                self.match_seq += 1;
                let res_slot =
                    self.alloc_slot(&format!("__coal_res_{}", self.match_seq), inner_ty);
                let some_bb = self.new_block("coal_some");
                let none_bb = self.new_block("coal_none");
                let join_bb = self.new_block("coal_join");
                self.set_term(SsaTerm::Branch {
                    cond: is_some_r,
                    then_bb: some_bb,
                    else_bb: none_bb,
                });

                self.cur_bb = some_bb;
                let un_r = self.alloc_reg();
                self.emit_at(
                    SsaInstr::OptUnwrap {
                        dst: un_r,
                        opt: opt_r,
                        opt_id,
                        inner_ty,
                        line: expr.span.line,
                    },
                    expr.span.line as u32,
                );
                self.emit(SsaInstr::StoreLocal {
                    slot: res_slot,
                    val: un_r,
                    ty: inner_ty,
                });
                self.set_term(SsaTerm::Jump { target: join_bb });

                self.cur_bb = none_bb;
                let (fb_r, fb_ty) = self.lower_expr_hint(fallback, Some(inner_ty))?;
                let fb_r = self.coerce_reg(fb_r, fb_ty, inner_ty)?;
                self.emit(SsaInstr::StoreLocal {
                    slot: res_slot,
                    val: fb_r,
                    ty: inner_ty,
                });
                self.set_term(SsaTerm::Jump { target: join_bb });

                self.cur_bb = join_bb;
                let dst = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst,
                    slot: res_slot,
                    ty: inner_ty,
                });
                Some((dst, inner_ty))
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let (cr, ct) = self.lower_expr(cond)?;
                let c_bool = self.coerce_reg(cr, ct, SsaType::Bool)?;
                self.match_seq += 1;
                let seq = self.match_seq;
                let then_bb = self.new_block("if_then");
                let else_bb = self.new_block("if_else");
                let join_bb = self.new_block("if_join");
                self.set_term(SsaTerm::Branch {
                    cond: c_bool,
                    then_bb,
                    else_bb,
                });
                self.cur_bb = then_bb;
                let (tr, tty) = self.lower_expr_hint(then_expr, hint)?;
                let merged_ty = if let Some(h) = hint {
                    h
                } else {
                    tty
                };
                let tr = self.coerce_reg(tr, tty, merged_ty)?;
                let res_slot = self.alloc_slot(&format!("__if_res_{}", seq), merged_ty);
                self.emit(SsaInstr::StoreLocal {
                    slot: res_slot,
                    val: tr,
                    ty: merged_ty,
                });
                self.set_term(SsaTerm::Jump { target: join_bb });

                self.cur_bb = else_bb;
                let (er, ety) = self.lower_expr_hint(else_expr, Some(merged_ty))?;
                let er = self.coerce_reg(er, ety, merged_ty)?;
                self.emit(SsaInstr::StoreLocal {
                    slot: res_slot,
                    val: er,
                    ty: merged_ty,
                });
                self.set_term(SsaTerm::Jump { target: join_bb });

                self.cur_bb = join_bb;
                let dst = self.alloc_reg();
                self.emit(SsaInstr::LoadLocal {
                    dst,
                    slot: res_slot,
                    ty: merged_ty,
                });
                Some((dst, merged_ty))
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(en) = &target.kind {
                    if let Some(&tag) = self.reg.unit_enum_tags.get(&(en.clone(), member.clone())) {
                        let dst = self.alloc_reg();
                        self.emit(SsaInstr::ConstInt { dst, val: tag });
                        return Some((dst, SsaType::I64));
                    }
                    if let Some(&enum_id) = self.reg.enum_by_name.get(en) {
                        let vdef = self.reg.enums[enum_id as usize]
                            .variants
                            .iter()
                            .find(|v| &v.name == member && v.fields.is_empty())?
                            .clone();
                        let dst = self.alloc_reg();
                        self.emit(SsaInstr::EnumConstruct {
                            dst,
                            enum_id,
                            tag: vdef.tag,
                            fields: Vec::new(),
                        });
                        return Some((dst, SsaType::Enum(enum_id)));
                    }
                }
                let (obj_r, obj_ty) = self.lower_expr(target)?;
                if let SsaType::Record(rec_id) = obj_ty {
                    let (field_idx, field_ty) = self.reg.records[rec_id as usize]
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, (fnm, _))| fnm == member)
                        .map(|(i, (_, t))| (i as u32, *t))?;
                    let dst = self.alloc_reg();
                    self.emit(SsaInstr::FieldGet {
                        dst,
                        obj: obj_r,
                        rec_id,
                        field_idx,
                        ty: field_ty,
                    });
                    return Some((dst, field_ty));
                }
                None
            }
            ExprKind::Block(blk) => {
                for (i, st) in blk.stmts.iter().enumerate() {
                    if self.cur_terminated() {
                        break;
                    }
                    if i + 1 == blk.stmts.len() {
                        if let Stmt::Expr { expr: tail, .. } = st {
                            return self.lower_expr_hint(tail, hint);
                        }
                    }
                    self.lower_stmt(st)?;
                }
                let dummy = self.alloc_reg();
                self.emit(SsaInstr::ConstInt { dst: dummy, val: 0 });
                Some((dummy, SsaType::Void))
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                body,
                ..
            } => {
                let hint_sig = match hint {
                    Some(SsaType::Fn(fid)) => self.reg.closures.get(fid as usize).cloned(),
                    _ => None,
                };
                let mut p_tys = Vec::with_capacity(params.len());
                for (i, _) in params.iter().enumerate() {
                    let pt = if let Some(Some(t)) = param_types.get(i) {
                        self.reg.resolve_type_expr(t)?
                    } else if let Some(ref hs) = hint_sig {
                        *hs.params.get(i)?
                    } else {
                        SsaType::I64
                    };
                    p_tys.push(pt);
                }
                let ret_ty = if let Some(rt) = return_type {
                    if rt.name == "void" || rt.name == "Void" {
                        SsaType::Void
                    } else {
                        self.reg.resolve_type_expr(rt)?
                    }
                } else if let Some(ref hs) = hint_sig {
                    hs.ret_ty
                } else {
                    infer_closure_ret_ty(body, params, &p_tys, &self.slot_map, self.sigs, self.reg)
                        .unwrap_or(SsaType::Void)
                };
                let SsaType::Fn(fn_id) = self.reg.intern_closure(p_tys.clone(), ret_ty) else {
                    return None;
                };
                let mut bound: HashSet<String> = params.iter().cloned().collect();
                let mut free_vars: Vec<String> = Vec::new();
                collect_block_free_vars(body, &mut bound, &self.slot_map, &mut free_vars);

                let mut cap_regs = Vec::with_capacity(free_vars.len());
                let mut cap_tys = Vec::with_capacity(free_vars.len());
                for cv in &free_vars {
                    let (slot, cty) = *self.slot_map.get(cv)?;
                    let r = self.alloc_reg();
                    self.emit(SsaInstr::LoadLocal {
                        dst: r,
                        slot,
                        ty: cty,
                    });
                    cap_regs.push(r);
                    cap_tys.push(cty);
                }

                let cid = *self.closure_seq;
                *self.closure_seq += 1;
                let helper_fn = format!("__mulk_ssa_closure_{cid}");
                let mut sub = SsaBuilder::new(self.sigs, self.reg, self.closure_seq, self.extra_closures);
                for (cv, cty) in free_vars.iter().zip(&cap_tys) {
                    sub.alloc_slot(cv, *cty);
                }
                let mut param_pairs = Vec::with_capacity(params.len());
                for (pn, &pt) in params.iter().zip(&p_tys) {
                    sub.alloc_slot(pn, pt);
                    param_pairs.push((pn.clone(), pt));
                }
                if body.stmts.len() > 1 {
                    for st in &body.stmts[..body.stmts.len() - 1] {
                        if sub.cur_terminated() {
                            break;
                        }
                        sub.lower_stmt(st)?;
                    }
                }
                if !sub.cur_terminated() {
                    if let Some(last_st) = body.stmts.last() {
                        match last_st {
                            Stmt::Expr { expr: tail, .. } if ret_ty != SsaType::Void => {
                                let (tr, tty) = sub.lower_expr_hint(tail, Some(ret_ty))?;
                                let cr = sub.coerce_reg(tr, tty, ret_ty)?;
                                sub.set_term(SsaTerm::Return { val: Some(cr) });
                            }
                            other => sub.lower_stmt(other)?,
                        }
                    }
                }
                if !sub.cur_terminated() {
                    if ret_ty == SsaType::Void {
                        sub.set_term(SsaTerm::Return { val: None });
                    } else {
                        return None;
                    }
                }
                let cls_ssa_fn = SsaFunction {
                    name: helper_fn.clone(),
                    is_task: false,
                    is_closure: true,
                    capture_tys: cap_tys,
                    params: param_pairs,
                    locals: sub.locals,
                    ret_ty,
                    blocks: sub.blocks,
                };
                self.extra_closures.push(cls_ssa_fn);

                let dst = self.alloc_reg();
                self.emit(SsaInstr::ClosureMake {
                    dst,
                    fn_id,
                    helper_fn,
                    captures: cap_regs,
                });
                Some((dst, SsaType::Fn(fn_id)))
            }
            ExprKind::Match { subject, arms } => {
                if arms.is_empty() {
                    return None;
                }
                let (scrut_r, scrut_ty) = self.lower_expr(subject)?;
                let payload_enum_id = match scrut_ty {
                    SsaType::Enum(eid) => Some(eid),
                    SsaType::I64 | SsaType::Bool => None,
                    _ => return None,
                };
                let scrut_tag = if let Some(eid) = payload_enum_id {
                    let tr = self.alloc_reg();
                    self.emit(SsaInstr::EnumTag {
                        dst: tr,
                        obj: scrut_r,
                        enum_id: eid,
                    });
                    tr
                } else {
                    self.coerce_reg(scrut_r, scrut_ty, SsaType::I64)?
                };
                let hint_enum = match &subject.kind {
                    ExprKind::Member { target, .. } => match &target.kind {
                        ExprKind::Ident(en) if self.reg.unit_enums.contains(en) => Some(en.as_str()),
                        _ => None,
                    },
                    _ => None,
                };
                let dispatch_bb = self.cur_bb;
                let mut cases: Vec<(i64, usize)> = Vec::new();
                let mut seen_cases: HashSet<i64> = HashSet::new();
                let mut wild_bb: Option<usize> = None;
                let mut arm_bbs: Vec<usize> = Vec::with_capacity(arms.len());
                let mut arm_variants: Vec<Option<(i64, Vec<SsaType>)>> =
                    Vec::with_capacity(arms.len());

                for arm in arms {
                    let abb = self.new_block("match_arm");
                    arm_bbs.push(abb);
                    if arm.pattern == "_" {
                        if !arm.bindings.is_empty() {
                            return None;
                        }
                        if wild_bb.is_none() {
                            wild_bb = Some(abb);
                        }
                        arm_variants.push(None);
                    } else if let Some(eid) = payload_enum_id {
                        let vname = arm
                            .pattern
                            .split_once('.')
                            .map(|(_, v)| v)
                            .unwrap_or(arm.pattern.as_str());
                        let vdef = self.reg.enums[eid as usize]
                            .variants
                            .iter()
                            .find(|v| v.name == vname)?
                            .clone();
                        if arm.bindings.len() > vdef.fields.len() {
                            return None;
                        }
                        if seen_cases.insert(vdef.tag) {
                            cases.push((vdef.tag, abb));
                        }
                        arm_variants.push(Some((vdef.tag, vdef.fields)));
                    } else {
                        if !arm.bindings.is_empty() {
                            return None;
                        }
                        let val = resolve_ssa_match_pattern(
                            &arm.pattern,
                            hint_enum,
                            &self.reg.unit_enum_tags,
                        )?;
                        if seen_cases.insert(val) {
                            cases.push((val, abb));
                        }
                        arm_variants.push(None);
                    }
                }
                let default_bb = wild_bb.unwrap_or(*arm_bbs.last()?);
                if wild_bb.is_none() {
                    cases.retain(|&(_, target)| target != default_bb);
                }
                self.blocks[dispatch_bb].term = SsaTerm::Switch {
                    scrutinee: scrut_tag,
                    cases,
                    default_bb,
                };

                let mut fall_arms: Vec<(usize, SsaReg, SsaType)> = Vec::new();
                let mut common_ty: Option<SsaType> = None;
                for ((arm, abb), var_meta) in arms.iter().zip(arm_bbs).zip(arm_variants) {
                    self.cur_bb = abb;
                    let mut saved_bindings = Vec::new();
                    if let (Some(eid), Some((tag, f_tys))) = (payload_enum_id, var_meta) {
                        for (fi, bname) in arm.bindings.iter().enumerate() {
                            let fty = f_tys[fi];
                            let extracted = self.alloc_reg();
                            self.emit(SsaInstr::EnumFieldGet {
                                dst: extracted,
                                obj: scrut_r,
                                enum_id: eid,
                                tag,
                                field_idx: fi as u32,
                                ty: fty,
                            });
                            if bname != "_" {
                                let (slot, prev) = self.push_scoped_slot(bname, fty);
                                self.emit(SsaInstr::StoreLocal {
                                    slot,
                                    val: extracted,
                                    ty: fty,
                                });
                                saved_bindings.push((bname.as_str(), prev));
                            }
                        }
                    }
                    let (ar, aty) = self.lower_expr_hint(&arm.body, hint)?;
                    for (bname, prev) in saved_bindings {
                        self.restore_scoped_slot(bname, prev);
                    }
                    if !self.cur_terminated() {
                        if common_ty.is_none() && aty != SsaType::Void {
                            common_ty = Some(aty);
                        }
                        fall_arms.push((self.cur_bb, ar, aty));
                    }
                }
                if fall_arms.is_empty() {
                    return Some((scrut_tag, SsaType::Void));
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

fn infer_closure_ret_ty(
    body: &Block,
    params: &[String],
    param_tys: &[SsaType],
    outer_slots: &HashMap<String, (SsaSlot, SsaType)>,
    sigs: &HashMap<String, FnSigMeta>,
    reg: &SsaTypeRegistry,
) -> Option<SsaType> {
    let mut env: HashMap<String, SsaType> = outer_slots
        .iter()
        .map(|(k, (_, t))| (k.clone(), *t))
        .collect();
    for (p, t) in params.iter().zip(param_tys) {
        env.insert(p.clone(), *t);
    }
    for st in &body.stmts {
        match st {
            Stmt::Let { name, ty: Some(t), .. } => {
                let mut tmp = SsaTypeRegistry {
                    unit_enums: reg.unit_enums.clone(),
                    unit_enum_tags: reg.unit_enum_tags.clone(),
                    records: reg.records.clone(),
                    rec_by_name: reg.rec_by_name.clone(),
                    enums: reg.enums.clone(),
                    enum_by_name: reg.enum_by_name.clone(),
                    arrays: reg.arrays.clone(),
                    arr_cache: reg.arr_cache.clone(),
                    closures: reg.closures.clone(),
                    cls_cache: reg.cls_cache.clone(),
                    opts: reg.opts.clone(),
                    opt_cache: reg.opt_cache.clone(),
                };
                if let Some(st) = tmp.resolve_type_expr(t) {
                    env.insert(name.clone(), st);
                }
            }
            Stmt::Return { value: Some(v), .. } => {
                return quick_infer_expr_ssa_ty(v, &env, sigs, reg);
            }
            Stmt::Return { value: None, .. } => return Some(SsaType::Void),
            Stmt::Expr { expr: v, .. } if body.stmts.len() == 1 => {
                return quick_infer_expr_ssa_ty(v, &env, sigs, reg);
            }
            _ => {}
        }
    }
    Some(SsaType::Void)
}

fn quick_infer_expr_ssa_ty(
    e: &Expr,
    env: &HashMap<String, SsaType>,
    sigs: &HashMap<String, FnSigMeta>,
    reg: &SsaTypeRegistry,
) -> Option<SsaType> {
    match &e.kind {
        ExprKind::Int { unit: Some(_), .. } | ExprKind::Float { .. } => Some(SsaType::F64),
        ExprKind::Int { unit: None, .. } => Some(SsaType::I64),
        ExprKind::Bool(_) => Some(SsaType::Bool),
        ExprKind::String(_) => Some(SsaType::Str),
        ExprKind::Ident(s) => env.get(s).copied(),
        ExprKind::RecordLit { name, .. } => reg.rec_by_name.get(name).map(|&id| SsaType::Record(id)),
        ExprKind::Binary { op, left, right } => {
            if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::And
                    | BinaryOp::Or
            ) {
                Some(SsaType::Bool)
            } else {
                let lt = quick_infer_expr_ssa_ty(left, env, sigs, reg)?;
                let rt = quick_infer_expr_ssa_ty(right, env, sigs, reg)?;
                if lt == SsaType::F64 || rt == SsaType::F64 {
                    Some(SsaType::F64)
                } else {
                    Some(lt)
                }
            }
        }
        ExprKind::Unary { op, expr } => match op {
            UnaryOp::Not => Some(SsaType::Bool),
            UnaryOp::Neg => quick_infer_expr_ssa_ty(expr, env, sigs, reg),
        },
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Ident(n) => sigs.get(n).map(|s| s.ret_ty).or_else(|| {
                if let Some(SsaType::Fn(fid)) = env.get(n) {
                    reg.closures.get(*fid as usize).map(|c| c.ret_ty)
                } else {
                    None
                }
            }),
            _ => None,
        },
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } => {
            quick_infer_expr_ssa_ty(inner, env, sigs, reg)
        }
        _ => None,
    }
}

fn collect_block_free_vars(
    blk: &Block,
    bound: &mut HashSet<String>,
    outer_slots: &HashMap<String, (SsaSlot, SsaType)>,
    out: &mut Vec<String>,
) {
    let saved = bound.clone();
    for st in &blk.stmts {
        match st {
            Stmt::Let { name, value, .. } => {
                collect_expr_free_vars(value, bound, outer_slots, out);
                bound.insert(name.clone());
            }
            Stmt::Assign { target, value, .. } => {
                collect_expr_free_vars(target, bound, outer_slots, out);
                collect_expr_free_vars(value, bound, outer_slots, out);
            }
            Stmt::Send { value, .. } => collect_expr_free_vars(value, bound, outer_slots, out),
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                collect_expr_free_vars(v, bound, outer_slots, out);
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_free_vars(cond, bound, outer_slots, out);
                collect_block_free_vars(then_block, bound, outer_slots, out);
                if let Some(eb) = else_block {
                    collect_block_free_vars(eb, bound, outer_slots, out);
                }
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_free_vars(cond, bound, outer_slots, out);
                collect_block_free_vars(body, bound, outer_slots, out);
            }
            Stmt::For {
                var, start, end, body, ..
            } => {
                collect_expr_free_vars(start, bound, outer_slots, out);
                collect_expr_free_vars(end, bound, outer_slots, out);
                let prev = bound.clone();
                bound.insert(var.clone());
                collect_block_free_vars(body, bound, outer_slots, out);
                *bound = prev;
            }
            Stmt::ForEach { var, iter, body, .. } => {
                collect_expr_free_vars(iter, bound, outer_slots, out);
                let prev = bound.clone();
                bound.insert(var.clone());
                collect_block_free_vars(body, bound, outer_slots, out);
                *bound = prev;
            }
            Stmt::Block(b) => collect_block_free_vars(b, bound, outer_slots, out),
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                collect_expr_free_vars(expr, bound, outer_slots, out);
                let prev = bound.clone();
                bound.insert(name.clone());
                collect_block_free_vars(then_block, bound, outer_slots, out);
                *bound = prev;
                if let Some(eb) = else_block {
                    collect_block_free_vars(eb, bound, outer_slots, out);
                }
            }
            _ => {}
        }
    }
    *bound = saved;
}

fn collect_expr_free_vars(
    e: &Expr,
    bound: &HashSet<String>,
    outer_slots: &HashMap<String, (SsaSlot, SsaType)>,
    out: &mut Vec<String>,
) {
    match &e.kind {
        ExprKind::Ident(s) => {
            if !bound.contains(s) && outer_slots.contains_key(s) && !out.contains(s) {
                out.push(s.clone());
            }
        }
        ExprKind::Paren(inner)
        | ExprKind::Ownership { expr: inner, .. }
        | ExprKind::Unary { expr: inner, .. } => collect_expr_free_vars(inner, bound, outer_slots, out),
        ExprKind::Coalesce { opt, fallback }
        | ExprKind::Latest {
            expr: opt,
            fallback,
        } => {
            collect_expr_free_vars(opt, bound, outer_slots, out);
            collect_expr_free_vars(fallback, bound, outer_slots, out);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_free_vars(cond, bound, outer_slots, out);
            collect_expr_free_vars(then_expr, bound, outer_slots, out);
            collect_expr_free_vars(else_expr, bound, outer_slots, out);
        }
        ExprKind::Binary { left, right, .. } => {
            collect_expr_free_vars(left, bound, outer_slots, out);
            collect_expr_free_vars(right, bound, outer_slots, out);
        }
        ExprKind::Member { target, .. } => collect_expr_free_vars(target, bound, outer_slots, out),
        ExprKind::Index { target, index } => {
            collect_expr_free_vars(target, bound, outer_slots, out);
            collect_expr_free_vars(index, bound, outer_slots, out);
        }
        ExprKind::List(items) => {
            for it in items {
                collect_expr_free_vars(it, bound, outer_slots, out);
            }
        }
        ExprKind::RecordLit { fields, .. } => {
            for (_, v) in fields {
                collect_expr_free_vars(v, bound, outer_slots, out);
            }
        }
        ExprKind::Call { callee, args } => {
            collect_expr_free_vars(callee, bound, outer_slots, out);
            for a in args {
                collect_expr_free_vars(&a.value, bound, outer_slots, out);
            }
        }
        ExprKind::Match { subject, arms } => {
            collect_expr_free_vars(subject, bound, outer_slots, out);
            for arm in arms {
                let mut b2 = bound.clone();
                for bd in &arm.bindings {
                    b2.insert(bd.clone());
                }
                collect_expr_free_vars(&arm.body, &b2, outer_slots, out);
            }
        }
        ExprKind::Block(blk) => {
            let mut b2 = bound.clone();
            collect_block_free_vars(blk, &mut b2, outer_slots, out);
        }
        ExprKind::Closure { params, body, .. } => {
            let mut b2 = bound.clone();
            for p in params {
                b2.insert(p.clone());
            }
            collect_block_free_vars(body, &mut b2, outer_slots, out);
        }
        _ => {}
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
    reg: &mut SsaTypeRegistry,
    closure_seq: &mut usize,
    extra_closures: &mut Vec<SsaFunction>,
) -> Option<SsaFunction> {
    let sig = sigs.get(&f.name)?;
    let mut b = SsaBuilder::new(sigs, reg, closure_seq, extra_closures);
    b.ret_ty_hint = Some(sig.ret_ty);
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
        is_closure: false,
        capture_tys: Vec::new(),
        params,
        locals: b.locals,
        ret_ty: sig.ret_ty,
        blocks: b.blocks,
    })
}

fn lower_task_to_ssa(
    t: &TaskDecl,
    sigs: &HashMap<String, FnSigMeta>,
    reg: &mut SsaTypeRegistry,
    closure_seq: &mut usize,
    extra_closures: &mut Vec<SsaFunction>,
) -> Option<SsaFunction> {
    let mut b = SsaBuilder::new(sigs, reg, closure_seq, extra_closures);
    b.lower_block(&t.body)?;
    if !b.cur_terminated() {
        b.set_term(SsaTerm::Return { val: None });
    }
    Some(SsaFunction {
        name: t.name.clone(),
        is_task: true,
        is_closure: false,
        capture_tys: Vec::new(),
        params: Vec::new(),
        locals: b.locals,
        ret_ty: SsaType::Void,
        blocks: b.blocks,
    })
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
                SsaInstr::RecordLit {
                    dst,
                    rec_id,
                    fields,
                } => {
                    for f in fields {
                        if !reg_defs.contains_key(f) {
                            errors.push(format!(
                                "MulkIR-SSA `{}` rec lit uses undefined `%r{}`",
                                func.name, f
                            ));
                        }
                    }
                    if (*rec_id as usize) >= ssa.records.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown record id {rec_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Record(*rec_id), errors);
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    ty,
                } => {
                    if !reg_defs.contains_key(obj) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` field.get uses undefined `%r{}`",
                            func.name, obj
                        ));
                    }
                    if ssa
                        .records
                        .get(*rec_id as usize)
                        .is_none_or(|r| (*field_idx as usize) >= r.fields.len())
                    {
                        errors.push(format!(
                            "MulkIR-SSA `{}` invalid field {rec_id}.{field_idx}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *ty, errors);
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    val,
                } => {
                    if !reg_defs.contains_key(obj) || !reg_defs.contains_key(val) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` field.set uses undefined register",
                            func.name
                        ));
                    }
                    if ssa
                        .records
                        .get(*rec_id as usize)
                        .is_none_or(|r| (*field_idx as usize) >= r.fields.len())
                    {
                        errors.push(format!(
                            "MulkIR-SSA `{}` invalid field.set {rec_id}.{field_idx}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Record(*rec_id), errors);
                }
                SsaInstr::EnumConstruct {
                    dst,
                    enum_id,
                    fields,
                    ..
                } => {
                    for f in fields {
                        if !reg_defs.contains_key(f) {
                            errors.push(format!(
                                "MulkIR-SSA `{}` enum.make uses undefined `%r{}`",
                                func.name, f
                            ));
                        }
                    }
                    if (*enum_id as usize) >= ssa.enums.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown enum id {enum_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Enum(*enum_id), errors);
                }
                SsaInstr::EnumTag { dst, obj, enum_id } => {
                    if !reg_defs.contains_key(obj) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` enum.tag uses undefined `%r{}`",
                            func.name, obj
                        ));
                    }
                    if (*enum_id as usize) >= ssa.enums.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown enum id {enum_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::EnumFieldGet {
                    dst, obj, enum_id, ty, ..
                } => {
                    if !reg_defs.contains_key(obj) {
                        errors.push(format!(
                            "MulkIR-SSA `{}` enum.payload uses undefined `%r{}`",
                            func.name, obj
                        ));
                    }
                    if (*enum_id as usize) >= ssa.enums.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown enum id {enum_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *ty, errors);
                }
                SsaInstr::ArrayLit { dst, arr_id, elems } => {
                    for e in elems {
                        if !reg_defs.contains_key(e) {
                            errors.push(format!(
                                "MulkIR-SSA `{}` arr.lit uses undefined `%r{}`",
                                func.name, e
                            ));
                        }
                    }
                    if (*arr_id as usize) >= ssa.arrays.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown array id {arr_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Array(*arr_id), errors);
                }
                SsaInstr::ListNew { dst, arr_id } => {
                    if (*arr_id as usize) >= ssa.arrays.len() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` unknown list id {arr_id}",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Array(*arr_id), errors);
                }
                SsaInstr::ArrayLen { dst, arr, arr_id } => {
                    if !reg_defs.contains_key(arr) || (*arr_id as usize) >= ssa.arrays.len() {
                        errors.push(format!("MulkIR-SSA `{}` invalid arr.len", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::ArrayGet {
                    dst,
                    arr,
                    idx,
                    arr_id,
                    elem_ty,
                } => {
                    if !reg_defs.contains_key(arr)
                        || !reg_defs.contains_key(idx)
                        || (*arr_id as usize) >= ssa.arrays.len()
                    {
                        errors.push(format!("MulkIR-SSA `{}` invalid arr.get", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *elem_ty, errors);
                }
                SsaInstr::ArraySet {
                    arr,
                    idx,
                    val,
                    arr_id,
                    ..
                } => {
                    if !reg_defs.contains_key(arr)
                        || !reg_defs.contains_key(idx)
                        || !reg_defs.contains_key(val)
                        || (*arr_id as usize) >= ssa.arrays.len()
                    {
                        errors.push(format!("MulkIR-SSA `{}` invalid arr.set", func.name));
                    }
                }
                SsaInstr::ListPush {
                    arr, val, arr_id, ..
                } => {
                    if !reg_defs.contains_key(arr)
                        || !reg_defs.contains_key(val)
                        || (*arr_id as usize) >= ssa.arrays.len()
                    {
                        errors.push(format!("MulkIR-SSA `{}` invalid list.push", func.name));
                    }
                }
                SsaInstr::ClosureMake {
                    dst,
                    fn_id,
                    helper_fn,
                    captures,
                } => {
                    for c in captures {
                        if !reg_defs.contains_key(c) {
                            errors.push(format!(
                                "MulkIR-SSA `{}` cls.make uses undefined `%r{}`",
                                func.name, c
                            ));
                        }
                    }
                    if (*fn_id as usize) >= ssa.closures.len() || ssa.func(helper_fn).is_none() {
                        errors.push(format!(
                            "MulkIR-SSA `{}` invalid closure helper `{helper_fn}`",
                            func.name
                        ));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Fn(*fn_id), errors);
                }
                SsaInstr::ClosureCall {
                    dst,
                    callee,
                    fn_id,
                    args,
                    ret_ty,
                } => {
                    if !reg_defs.contains_key(callee) || args.iter().any(|a| !reg_defs.contains_key(a))
                    {
                        errors.push(format!("MulkIR-SSA `{}` invalid cls.call", func.name));
                    }
                    if let Some(sig) = ssa.closures.get(*fn_id as usize) {
                        if args.len() != sig.params.len() {
                            errors.push(format!(
                                "MulkIR-SSA `{}` cls.call arity mismatch",
                                func.name
                            ));
                        }
                    } else {
                        errors.push(format!("MulkIR-SSA `{}` unknown fn_id {fn_id}", func.name));
                    }
                    if let Some(d) = dst {
                        define_ssa_reg(&mut reg_defs, &func.name, *d, *ret_ty, errors);
                    }
                }
                SsaInstr::OptNone { dst, opt_id } => {
                    if (*opt_id as usize) >= ssa.opts.len() {
                        errors.push(format!("MulkIR-SSA `{}` unknown opt id {opt_id}", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Opt(*opt_id), errors);
                }
                SsaInstr::OptSome { dst, opt_id, val } => {
                    if !reg_defs.contains_key(val) || (*opt_id as usize) >= ssa.opts.len() {
                        errors.push(format!("MulkIR-SSA `{}` invalid opt.some", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Opt(*opt_id), errors);
                }
                SsaInstr::OptIsSome { dst, opt, opt_id } => {
                    if !reg_defs.contains_key(opt) || (*opt_id as usize) >= ssa.opts.len() {
                        errors.push(format!("MulkIR-SSA `{}` invalid opt.is_some", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Bool, errors);
                }
                SsaInstr::OptUnwrap {
                    dst,
                    opt,
                    opt_id,
                    inner_ty,
                    ..
                } => {
                    if !reg_defs.contains_key(opt) || (*opt_id as usize) >= ssa.opts.len() {
                        errors.push(format!("MulkIR-SSA `{}` invalid opt.unwrap", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, *inner_ty, errors);
                }
                SsaInstr::BytesNew { dst } => {
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::Bytes, errors);
                }
                SsaInstr::BytesPush { buf, val, .. } => {
                    if !reg_defs.contains_key(buf) || !reg_defs.contains_key(val) {
                        errors.push(format!("MulkIR-SSA `{}` invalid bytes.push", func.name));
                    }
                }
                SsaInstr::BytesLen { dst, buf } => {
                    if !reg_defs.contains_key(buf) {
                        errors.push(format!("MulkIR-SSA `{}` invalid bytes.len", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::BytesGet { dst, buf, idx, .. } => {
                    if !reg_defs.contains_key(buf) || !reg_defs.contains_key(idx) {
                        errors.push(format!("MulkIR-SSA `{}` invalid bytes.get", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::BytesSet { buf, idx, val, .. } => {
                    if !reg_defs.contains_key(buf)
                        || !reg_defs.contains_key(idx)
                        || !reg_defs.contains_key(val)
                    {
                        errors.push(format!("MulkIR-SSA `{}` invalid bytes.set", func.name));
                    }
                }
                SsaInstr::AtomicNew { dst, init } => {
                    if !reg_defs.contains_key(init) {
                        errors.push(format!("MulkIR-SSA `{}` invalid atomic.new", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::AtomicI64, errors);
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    if !reg_defs.contains_key(atom) {
                        errors.push(format!("MulkIR-SSA `{}` invalid atomic.load", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
                }
                SsaInstr::AtomicStore { atom, val } => {
                    if !reg_defs.contains_key(atom) || !reg_defs.contains_key(val) {
                        errors.push(format!("MulkIR-SSA `{}` invalid atomic.store", func.name));
                    }
                }
                SsaInstr::AtomicAdd {
                    dst, atom, delta, ..
                } => {
                    if !reg_defs.contains_key(atom) || !reg_defs.contains_key(delta) {
                        errors.push(format!("MulkIR-SSA `{}` invalid atomic.add", func.name));
                    }
                    define_ssa_reg(&mut reg_defs, &func.name, *dst, SsaType::I64, errors);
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
    for (idx, r) in ssa.records.iter().enumerate() {
        let fs: Vec<String> = r
            .fields
            .iter()
            .map(|(n, t)| format!("{n}: {}", t.fmt_name(ssa)))
            .collect();
        let _ = writeln!(out, "type %rec.{idx} = record {} {{ {} }}", r.name, fs.join(", "));
    }
    for (idx, e) in ssa.enums.iter().enumerate() {
        let vs: Vec<String> = e
            .variants
            .iter()
            .map(|v| {
                let ps: Vec<String> = v.fields.iter().map(|t| t.fmt_name(ssa)).collect();
                format!("{}({})", v.name, ps.join(", "))
            })
            .collect();
        let _ = writeln!(out, "type %enum.{idx} = enum {} {{ {} }}", e.name, vs.join(" | "));
    }
    let mut fn_names: Vec<&String> = ssa.funcs.keys().collect();
    fn_names.sort();
    for name in fn_names {
        format_ssa_fn(&ssa.funcs[name], ssa, &mut out);
    }
    let mut task_names: Vec<&String> = ssa.tasks.keys().collect();
    task_names.sort();
    for name in task_names {
        format_ssa_fn(&ssa.tasks[name], ssa, &mut out);
    }
    out
}

fn format_ssa_fn(func: &SsaFunction, ssa: &SsaModule, out: &mut String) {
    let kind = if func.is_task {
        "ssa.task"
    } else if func.is_closure {
        "ssa.closure"
    } else {
        "ssa.func"
    };
    let ps: Vec<String> = func
        .params
        .iter()
        .enumerate()
        .map(|(i, (n, t))| format!("${i}:{n}:{}", t.fmt_name(ssa)))
        .collect();
    let _ = writeln!(
        out,
        "{kind} @{}({}) -> {} {{",
        func.name,
        ps.join(", "),
        func.ret_ty.fmt_name(ssa)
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
                    let _ = writeln!(out, "    %r{dst} = load.{} ${slot}", ty.fmt_name(ssa));
                }
                SsaInstr::StoreLocal { slot, val, ty } => {
                    let _ = writeln!(out, "    store.{} ${slot}, %r{val}", ty.fmt_name(ssa));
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
                            ret_ty.fmt_name(ssa),
                            a_s.join(", ")
                        );
                    } else {
                        let _ = writeln!(out, "    call.void @{callee}({})", a_s.join(", "));
                    }
                }
                SsaInstr::SendConsole { val, ty } => {
                    let _ = writeln!(out, "    send.{} console, %r{val}", ty.fmt_name(ssa));
                }
                SsaInstr::RecordLit {
                    dst,
                    rec_id,
                    fields,
                } => {
                    let fs: Vec<String> = fields.iter().map(|r| format!("%r{r}")).collect();
                    let _ = writeln!(out, "    %r{dst} = rec.make %rec.{rec_id}({})", fs.join(", "));
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    ty,
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = rec.get.{} %rec.{rec_id} %r{obj}[{field_idx}]",
                        ty.fmt_name(ssa)
                    );
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    rec_id,
                    field_idx,
                    val,
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = rec.set %rec.{rec_id} %r{obj}[{field_idx}], %r{val}"
                    );
                }
                SsaInstr::EnumConstruct {
                    dst,
                    enum_id,
                    tag,
                    fields,
                } => {
                    let fs: Vec<String> = fields.iter().map(|r| format!("%r{r}")).collect();
                    let _ = writeln!(
                        out,
                        "    %r{dst} = enum.make %enum.{enum_id} tag={tag}({})",
                        fs.join(", ")
                    );
                }
                SsaInstr::EnumTag { dst, obj, enum_id } => {
                    let _ = writeln!(out, "    %r{dst} = enum.tag %enum.{enum_id} %r{obj}");
                }
                SsaInstr::EnumFieldGet {
                    dst,
                    obj,
                    enum_id,
                    tag,
                    field_idx,
                    ty,
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = enum.payload.{} %enum.{enum_id} tag={tag} %r{obj}[{field_idx}]",
                        ty.fmt_name(ssa)
                    );
                }
                SsaInstr::ArrayLit { dst, arr_id, elems } => {
                    let es: Vec<String> = elems.iter().map(|r| format!("%r{r}")).collect();
                    let _ = writeln!(out, "    %r{dst} = arr.lit %arr.{arr_id} [{}]", es.join(", "));
                }
                SsaInstr::ListNew { dst, arr_id } => {
                    let _ = writeln!(out, "    %r{dst} = list.new %arr.{arr_id}");
                }
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    let _ = writeln!(out, "    %r{dst} = arr.len %r{arr}");
                }
                SsaInstr::ArrayGet {
                    dst,
                    arr,
                    idx,
                    elem_ty,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = arr.get.{} %r{arr}[%r{idx}]",
                        elem_ty.fmt_name(ssa)
                    );
                }
                SsaInstr::ArraySet { arr, idx, val, .. } => {
                    let _ = writeln!(out, "    arr.set %r{arr}[%r{idx}], %r{val}");
                }
                SsaInstr::ListPush { arr, val, .. } => {
                    let _ = writeln!(out, "    list.push %r{arr}, %r{val}");
                }
                SsaInstr::ClosureMake {
                    dst,
                    fn_id,
                    helper_fn,
                    captures,
                } => {
                    let cs: Vec<String> = captures.iter().map(|r| format!("%r{r}")).collect();
                    let _ = writeln!(
                        out,
                        "    %r{dst} = cls.make fn.{fn_id} @{helper_fn}({})",
                        cs.join(", ")
                    );
                }
                SsaInstr::ClosureCall {
                    dst,
                    callee,
                    args,
                    ret_ty,
                    ..
                } => {
                    let a_s: Vec<String> = args.iter().map(|r| format!("%r{r}")).collect();
                    if let Some(d) = dst {
                        let _ = writeln!(
                            out,
                            "    %r{d} = cls.call.{} %r{callee}({})",
                            ret_ty.fmt_name(ssa),
                            a_s.join(", ")
                        );
                    } else {
                        let _ = writeln!(out, "    cls.call.void %r{callee}({})", a_s.join(", "));
                    }
                }
                SsaInstr::OptNone { dst, opt_id } => {
                    let _ = writeln!(out, "    %r{dst} = opt.none opt.{opt_id}");
                }
                SsaInstr::OptSome { dst, opt_id, val } => {
                    let _ = writeln!(out, "    %r{dst} = opt.some opt.{opt_id} %r{val}");
                }
                SsaInstr::OptIsSome { dst, opt, .. } => {
                    let _ = writeln!(out, "    %r{dst} = opt.is_some %r{opt}");
                }
                SsaInstr::OptUnwrap {
                    dst,
                    opt,
                    inner_ty,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "    %r{dst} = opt.unwrap.{} %r{opt}",
                        inner_ty.fmt_name(ssa)
                    );
                }
                SsaInstr::BytesNew { dst } => {
                    let _ = writeln!(out, "    %r{dst} = bytes.new");
                }
                SsaInstr::BytesPush { buf, val, .. } => {
                    let _ = writeln!(out, "    bytes.push %r{buf}, %r{val}");
                }
                SsaInstr::BytesLen { dst, buf } => {
                    let _ = writeln!(out, "    %r{dst} = bytes.len %r{buf}");
                }
                SsaInstr::BytesGet { dst, buf, idx, .. } => {
                    let _ = writeln!(out, "    %r{dst} = bytes.get %r{buf}[%r{idx}]");
                }
                SsaInstr::BytesSet { buf, idx, val, .. } => {
                    let _ = writeln!(out, "    bytes.set %r{buf}[%r{idx}], %r{val}");
                }
                SsaInstr::AtomicNew { dst, init } => {
                    let _ = writeln!(out, "    %r{dst} = atomic.new %r{init}");
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    let _ = writeln!(out, "    %r{dst} = atomic.load %r{atom}");
                }
                SsaInstr::AtomicStore { atom, val } => {
                    let _ = writeln!(out, "    atomic.store %r{atom}, %r{val}");
                }
                SsaInstr::AtomicAdd {
                    dst,
                    atom,
                    delta,
                    checked,
                    ..
                } => {
                    let m = if *checked { "atomic.add" } else { "atomic.wrap_add" };
                    let _ = writeln!(out, "    %r{dst} = {m} %r{atom}, %r{delta}");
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

/// Runtime value produced by the reference `MulkIR-SSA` evaluator.
#[derive(Debug, Clone)]
pub enum SsaVal {
    I64(i64),
    F64(f64),
    Bool(bool),
    Str(String),
    Void,
    Record(Vec<SsaVal>),
    Enum { tag: i64, fields: Vec<SsaVal> },
    Array(std::rc::Rc<std::cell::RefCell<Vec<SsaVal>>>),
    Closure { helper_fn: String, captures: Vec<SsaVal> },
    Opt(Option<Box<SsaVal>>),
    Bytes(std::rc::Rc<std::cell::RefCell<Vec<u8>>>),
    Atomic(std::rc::Rc<std::cell::Cell<i64>>),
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

/// Executes a verified `SsaModule` entry task directly for differential oracle checks.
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
            _ => SsaVal::Void,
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
                        _ => "[console] ()".to_string(),
                    };
                    console.push(line);
                }
                SsaInstr::RecordLit { dst, fields, .. } => {
                    let vals = fields.iter().map(|r| regs[r].clone()).collect();
                    regs.insert(*dst, SsaVal::Record(vals));
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    let SsaVal::Record(ref fs) = regs[obj] else {
                        return Err("FieldGet on non-record".to_string());
                    };
                    regs.insert(*dst, fs[*field_idx as usize].clone());
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    field_idx,
                    val,
                    ..
                } => {
                    let SsaVal::Record(mut fs) = regs[obj].clone() else {
                        return Err("FieldSet on non-record".to_string());
                    };
                    fs[*field_idx as usize] = regs[val].clone();
                    regs.insert(*dst, SsaVal::Record(fs));
                }
                SsaInstr::EnumConstruct {
                    dst, tag, fields, ..
                } => {
                    let vals = fields.iter().map(|r| regs[r].clone()).collect();
                    regs.insert(
                        *dst,
                        SsaVal::Enum {
                            tag: *tag,
                            fields: vals,
                        },
                    );
                }
                SsaInstr::EnumTag { dst, obj, .. } => {
                    let SsaVal::Enum { tag, .. } = regs[obj] else {
                        return Err("EnumTag on non-enum".to_string());
                    };
                    regs.insert(*dst, SsaVal::I64(tag));
                }
                SsaInstr::EnumFieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    let SsaVal::Enum { ref fields, .. } = regs[obj] else {
                        return Err("EnumFieldGet on non-enum".to_string());
                    };
                    regs.insert(*dst, fields[*field_idx as usize].clone());
                }
                SsaInstr::ArrayLit { dst, elems, .. } => {
                    let vs = elems.iter().map(|r| regs[r].clone()).collect();
                    regs.insert(*dst, SsaVal::Array(std::rc::Rc::new(std::cell::RefCell::new(vs))));
                }
                SsaInstr::ListNew { dst, .. } => {
                    regs.insert(
                        *dst,
                        SsaVal::Array(std::rc::Rc::new(std::cell::RefCell::new(Vec::new()))),
                    );
                }
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    let SsaVal::Array(ref rc) = regs[arr] else {
                        return Err("ArrayLen on non-array".to_string());
                    };
                    let n = rc.borrow().len() as i64;
                    regs.insert(*dst, SsaVal::I64(n));
                }
                SsaInstr::ArrayGet { dst, arr, idx, .. } => {
                    let SsaVal::Array(ref rc) = regs[arr] else {
                        return Err("ArrayGet on non-array".to_string());
                    };
                    let i = regs[idx].as_i64()?;
                    let elem_v = {
                        let borrow = rc.borrow();
                        if i < 0 || (i as usize) >= borrow.len() {
                            return Err(format!("array index {i} out of bounds"));
                        }
                        borrow[i as usize].clone()
                    };
                    regs.insert(*dst, elem_v);
                }
                SsaInstr::ArraySet { arr, idx, val, .. } => {
                    let SsaVal::Array(ref rc) = regs[arr] else {
                        return Err("ArraySet on non-array".to_string());
                    };
                    let i = regs[idx].as_i64()?;
                    let mut borrow = rc.borrow_mut();
                    if i < 0 || (i as usize) >= borrow.len() {
                        return Err(format!("array index {i} out of bounds"));
                    }
                    borrow[i as usize] = regs[val].clone();
                }
                SsaInstr::ListPush { arr, val, .. } => {
                    let SsaVal::Array(ref rc) = regs[arr] else {
                        return Err("ListPush on non-array".to_string());
                    };
                    rc.borrow_mut().push(regs[val].clone());
                }
                SsaInstr::ClosureMake {
                    dst,
                    helper_fn,
                    captures,
                    ..
                } => {
                    let cap_vals = captures.iter().map(|r| regs[r].clone()).collect();
                    regs.insert(
                        *dst,
                        SsaVal::Closure {
                            helper_fn: helper_fn.clone(),
                            captures: cap_vals,
                        },
                    );
                }
                SsaInstr::ClosureCall {
                    dst, callee, args, ..
                } => {
                    let SsaVal::Closure {
                        ref helper_fn,
                        ref captures,
                    } = regs[callee].clone()
                    else {
                        return Err("ClosureCall on non-closure".to_string());
                    };
                    let callee_fn = ssa
                        .func(helper_fn)
                        .ok_or_else(|| format!("undefined SSA closure `{helper_fn}`"))?;
                    let mut call_args = captures.clone();
                    call_args.extend(args.iter().map(|r| regs[r].clone()));
                    let rv = eval_ssa_fn_rec(ssa, callee_fn, &call_args, console, depth)?;
                    if let Some(d) = dst {
                        regs.insert(*d, rv);
                    }
                }
                SsaInstr::OptNone { dst, .. } => {
                    regs.insert(*dst, SsaVal::Opt(None));
                }
                SsaInstr::OptSome { dst, val, .. } => {
                    regs.insert(*dst, SsaVal::Opt(Some(Box::new(regs[val].clone()))));
                }
                SsaInstr::OptIsSome { dst, opt, .. } => {
                    let SsaVal::Opt(ref inner) = regs[opt] else {
                        return Err("OptIsSome on non-opt".to_string());
                    };
                    regs.insert(*dst, SsaVal::Bool(inner.is_some()));
                }
                SsaInstr::OptUnwrap { dst, opt, line, .. } => {
                    let SsaVal::Opt(ref inner) = regs[opt] else {
                        return Err("OptUnwrap on non-opt".to_string());
                    };
                    let Some(v) = inner else {
                        return Err(format!("panic: unwrap of none optional at line {line}"));
                    };
                    regs.insert(*dst, (**v).clone());
                }
                SsaInstr::BytesNew { dst } => {
                    regs.insert(
                        *dst,
                        SsaVal::Bytes(std::rc::Rc::new(std::cell::RefCell::new(Vec::new()))),
                    );
                }
                SsaInstr::BytesPush { buf, val, line } => {
                    let v = regs[val].as_i64()?;
                    if !(0..=255).contains(&v) {
                        return Err(format!(
                            "panic: Bytes.addByte value {v} out of 0..255 range at line {line}"
                        ));
                    }
                    let SsaVal::Bytes(ref rc) = regs[buf] else {
                        return Err("BytesPush on non-bytes".to_string());
                    };
                    rc.borrow_mut().push(v as u8);
                }
                SsaInstr::BytesLen { dst, buf } => {
                    let SsaVal::Bytes(ref rc) = regs[buf] else {
                        return Err("BytesLen on non-bytes".to_string());
                    };
                    let n = rc.borrow().len() as i64;
                    regs.insert(*dst, SsaVal::I64(n));
                }
                SsaInstr::BytesGet { dst, buf, idx, line } => {
                    let i = regs[idx].as_i64()?;
                    let bv = {
                        let SsaVal::Bytes(ref rc) = regs[buf] else {
                            return Err("BytesGet on non-bytes".to_string());
                        };
                        let b = rc.borrow();
                        if i < 0 || (i as usize) >= b.len() {
                            return Err(format!("panic: bytes index {i} out of bounds at line {line}"));
                        }
                        b[i as usize] as i64
                    };
                    regs.insert(*dst, SsaVal::I64(bv));
                }
                SsaInstr::BytesSet { buf, idx, val, line } => {
                    let SsaVal::Bytes(ref rc) = regs[buf] else {
                        return Err("BytesSet on non-bytes".to_string());
                    };
                    let i = regs[idx].as_i64()?;
                    let v = regs[val].as_i64()?;
                    if !(0..=255).contains(&v) {
                        return Err(format!(
                            "panic: Bytes.set value {v} out of 0..255 range at line {line}"
                        ));
                    }
                    let mut b = rc.borrow_mut();
                    if i < 0 || (i as usize) >= b.len() {
                        return Err(format!("panic: bytes index {i} out of bounds at line {line}"));
                    }
                    b[i as usize] = v as u8;
                }
                SsaInstr::AtomicNew { dst, init } => {
                    let v = regs[init].as_i64()?;
                    regs.insert(
                        *dst,
                        SsaVal::Atomic(std::rc::Rc::new(std::cell::Cell::new(v))),
                    );
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    let SsaVal::Atomic(ref c) = regs[atom] else {
                        return Err("AtomicLoad on non-atomic".to_string());
                    };
                    let av = c.get();
                    regs.insert(*dst, SsaVal::I64(av));
                }
                SsaInstr::AtomicStore { atom, val } => {
                    let v = regs[val].as_i64()?;
                    let SsaVal::Atomic(ref c) = regs[atom] else {
                        return Err("AtomicStore on non-atomic".to_string());
                    };
                    c.set(v);
                }
                SsaInstr::AtomicAdd {
                    dst,
                    atom,
                    delta,
                    checked,
                    line,
                } => {
                    let d = regs[delta].as_i64()?;
                    let SsaVal::Atomic(ref c) = regs[atom] else {
                        return Err("AtomicAdd on non-atomic".to_string());
                    };
                    let old = c.get();
                    let new_v = if *checked {
                        old.checked_add(d).ok_or_else(|| {
                            format!("panic: atomic add overflow at line {line}")
                        })?
                    } else {
                        old.wrapping_add(d)
                    };
                    c.set(new_v);
                    regs.insert(*dst, SsaVal::I64(new_v));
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
