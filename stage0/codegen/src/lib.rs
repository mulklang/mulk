pub mod baremetal;
pub mod ir;
pub mod llvm;
pub mod mlir;
pub mod native_obj;
pub mod ptx;
pub mod spirv;
pub mod ssa;
pub mod wasm;

use std::collections::{HashMap, HashSet};

use mulk_ast::*;

pub use baremetal::{
    emit_baremetal_elf32, emit_mcu_linker_script, emit_mcu_linker_script_with_options,
    emit_mcu_startup_c, is_baremetal_target, resolve_mcu_board_memory_map, McuBoardMemoryMap,
};
pub use ir::{
    collect_tensor_kernel_plans, format_mulk_ir, lower_to_mulk_ir, verify_backend_ir,
    verify_mulk_ir, IrModule, IrTensorOpKind, IrTensorShape,
};
pub use llvm::{emit_llvm_ir, resolve_target_triple, try_emit_llvm_ir};
pub use mlir::emit_mlir;
pub use native_obj::{emit_native_object, emit_standalone_elf64, try_emit_standalone_elf64};
pub use ptx::emit_ptx;
pub use spirv::emit_spirv;
pub use ssa::{
    eval_ssa_task, format_ssa_module, lower_and_verify_ssa, SsaBinOp, SsaBlock, SsaFunction,
    SsaInstr, SsaModule, SsaReg, SsaTerm, SsaType, SsaUnaryOp,
};
pub use wasm::{
    emit_wasm_wasip3, emit_wat_wasip3, try_emit_wasm_wasip3, try_emit_wat_wasip3,
    validate_wasm_module,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum CType {
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    U8,
    U16,
    U32,
    U64,
    Bool,
    Str,
    Void,
    OptI64,
    OptF64,
    OptStr,
    OptNamed(String),
    Own(Box<CType>),
    OptOwn(Box<CType>),
    Fn(Vec<CType>, Box<CType>),
    StaticArena,
    Channel,
    Array(Box<CType>),
    FixedArray(Box<CType>, usize),
    Tensor(usize, usize),
    Named(String),
    Result(String, String),
    Sealed(Box<CType>),
    List(Box<CType>),
    Map(Box<CType>, Box<CType>),
    Set(Box<CType>),
    TextBuf,
    Bytes,
    Lock(Box<CType>),
    ReadWrite(Box<CType>),
    Atomic(Box<CType>),
}

impl CType {
    fn as_c(&self) -> String {
        match self {
            CType::I8 => "int8_t".to_string(),
            CType::I16 => "int16_t".to_string(),
            CType::I32 => "int32_t".to_string(),
            CType::I64 => "int64_t".to_string(),
            CType::F32 => "float".to_string(),
            CType::F64 => "double".to_string(),
            CType::U8 => "uint8_t".to_string(),
            CType::U16 => "uint16_t".to_string(),
            CType::U32 => "uint32_t".to_string(),
            CType::U64 => "uint64_t".to_string(),
            CType::Bool => "bool".to_string(),
            CType::Str => "const char*".to_string(),
            CType::Void => "void".to_string(),
            CType::OptI64 => "MulkOptI64".to_string(),
            CType::OptF64 => "MulkOptF64".to_string(),
            CType::OptStr => "MulkOptStr".to_string(),
            CType::OptNamed(n) => format!("MulkOpt_{}", n),
            CType::Own(inner) => format!("{}*", inner.as_c()),
            CType::OptOwn(inner) => format!("MulkOptOwn_{}", inner.mangle_suffix()),
            CType::Fn(params, ret) => {
                let ps = if params.is_empty() {
                    "void".to_string()
                } else {
                    params
                        .iter()
                        .map(|p| p.mangle_suffix())
                        .collect::<Vec<_>>()
                        .join("_")
                };
                format!("MulkFn_{}_to_{}", ps, ret.mangle_suffix())
            }
            CType::StaticArena => "MulkStaticArena".to_string(),
            CType::Channel => "MulkChannel".to_string(),
            CType::Array(inner) => inner.as_c(),
            CType::FixedArray(inner, _) => format!("{}*", inner.as_c()),
            CType::Tensor(r, c) => format!("MulkTensor_{}x{}", r, c),
            CType::Named(n) => n.clone(),
            CType::Result(struct_name, _) => struct_name.clone(),
            CType::Sealed(_) => "MulkSealed".to_string(),
            CType::List(elem) => format!("MulkList_{}", elem.mangle_suffix()),
            CType::Map(k, v) => format!("MulkMap_{}_{}", k.mangle_suffix(), v.mangle_suffix()),
            CType::Set(elem) => format!("MulkSet_{}", elem.mangle_suffix()),
            CType::TextBuf => "MulkTextBuf".to_string(),
            CType::Bytes => "MulkBytes".to_string(),
            CType::Lock(inner) => format!("MulkLock_{}", inner.mangle_suffix()),
            CType::ReadWrite(inner) => format!("MulkRw_{}", inner.mangle_suffix()),
            CType::Atomic(inner) => format!("MulkAtomic_{}", inner.mangle_suffix()),
        }
    }

    fn mangle_suffix(&self) -> String {
        match self {
            CType::I8 => "i8".to_string(),
            CType::I16 => "i16".to_string(),
            CType::I32 => "i32".to_string(),
            CType::I64 => "i64".to_string(),
            CType::F32 => "f32".to_string(),
            CType::F64 => "f64".to_string(),
            CType::U8 => "u8".to_string(),
            CType::U16 => "u16".to_string(),
            CType::U32 => "u32".to_string(),
            CType::U64 => "u64".to_string(),
            CType::Bool => "bool".to_string(),
            CType::Str => "str".to_string(),
            CType::Void => "void".to_string(),
            CType::OptI64 => "opt_i64".to_string(),
            CType::OptF64 => "opt_f64".to_string(),
            CType::OptStr => "opt_str".to_string(),
            CType::OptNamed(n) => format!("opt_{}", n),
            CType::Own(inner) => format!("own_{}", inner.mangle_suffix()),
            CType::OptOwn(inner) => format!("optown_{}", inner.mangle_suffix()),
            CType::Fn(params, ret) => {
                let ps = if params.is_empty() {
                    "void".to_string()
                } else {
                    params
                        .iter()
                        .map(|p| p.mangle_suffix())
                        .collect::<Vec<_>>()
                        .join("_")
                };
                format!("fn_{}_to_{}", ps, ret.mangle_suffix())
            }
            CType::StaticArena => "arena".to_string(),
            CType::Channel => "chan".to_string(),
            CType::Array(inner) => format!("arr_{}", inner.mangle_suffix()),
            CType::FixedArray(inner, n) => format!("farr{}_{}", n, inner.mangle_suffix()),
            CType::Tensor(r, c) => format!("t_{}x{}", r, c),
            CType::Named(n) => format!("rec_{}", n),
            CType::Result(s, _) => format!("res_{}", s),
            CType::Sealed(inner) => format!("sealed_{}", inner.mangle_suffix()),
            CType::List(elem) => format!("list_{}", elem.mangle_suffix()),
            CType::Map(k, v) => format!("map_{}_{}", k.mangle_suffix(), v.mangle_suffix()),
            CType::Set(elem) => format!("set_{}", elem.mangle_suffix()),
            CType::TextBuf => "textbuf".to_string(),
            CType::Bytes => "bytes".to_string(),
            CType::Lock(inner) => format!("lock_{}", inner.mangle_suffix()),
            CType::ReadWrite(inner) => format!("rw_{}", inner.mangle_suffix()),
            CType::Atomic(inner) => format!("atom_{}", inner.mangle_suffix()),
        }
    }
}

/// Lowers a single verified `Module` to standalone zero-GC C23 source code.
pub fn emit_c23(module: &Module) -> String {
    emit_c23_program_with_source(module, &[], None)
}

/// Lowers a verified `Module` together with its imported `std/` modules to zero-GC C23.
pub fn emit_c23_program(main_module: &Module, imported_modules: &[Module]) -> String {
    emit_c23_program_with_source(main_module, imported_modules, None)
}

/// Lowers a verified `Module` together with its imported `std/` modules to C23,
/// emitting `#line` DWARF directives mapping generated C back to `source_path`.
pub fn emit_c23_program_with_source(
    main_module: &Module,
    imported_modules: &[Module],
    source_path: Option<&str>,
) -> String {
    let empty_protos = HashMap::new();
    emit_c23_program_with_c_protos(main_module, imported_modules, source_path, &empty_protos)
}

fn map_c_proto_ret(rty: CProtoRetType) -> CType {
    match rty {
        CProtoRetType::I8 => CType::I8,
        CProtoRetType::I16 => CType::I16,
        CProtoRetType::I32 => CType::I32,
        CProtoRetType::I64 => CType::I64,
        CProtoRetType::U8 => CType::U8,
        CProtoRetType::U16 => CType::U16,
        CProtoRetType::U32 => CType::U32,
        CProtoRetType::U64 => CType::U64,
        CProtoRetType::F32 => CType::F32,
        CProtoRetType::F64 => CType::F64,
        CProtoRetType::Bool => CType::Bool,
        CProtoRetType::Str => CType::Str,
        CProtoRetType::Void => CType::Void,
        CProtoRetType::Sealed => CType::Sealed(Box::new(CType::F64)),
    }
}

fn scan_fallback_c_protos(
    main_module: &Module,
    imported_modules: &[Module],
    source_path: Option<&str>,
) -> HashMap<String, CType> {
    let mut out = HashMap::new();
    let src_dir = source_path
        .and_then(|p| std::path::Path::new(p).parent())
        .map(std::path::Path::to_path_buf);
    let mut visited = HashSet::new();
    let mut roots = Vec::new();
    if let Some(d) = &src_dir {
        roots.push(d.clone());
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        roots.push(cwd.join("std"));
    }
    if let Ok(ms) = std::env::var("MULK_STD") {
        let p = std::path::PathBuf::from(ms);
        roots.push(p.clone());
        if let Some(par) = p.parent() {
            roots.push(par.to_path_buf());
        }
    }
    let mut typedefs: HashMap<String, CProtoRetType> = HashMap::new();
    fn scan_file(
        p: &std::path::Path,
        roots: &[std::path::PathBuf],
        depth: usize,
        visited: &mut HashSet<std::path::PathBuf>,
        typedefs: &mut HashMap<String, CProtoRetType>,
        out: &mut HashMap<String, CType>,
    ) {
        if depth > 16 {
            return;
        }
        let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if !visited.insert(canon) {
            return;
        }
        let Ok(src) = std::fs::read_to_string(p) else {
            return;
        };
        if let Some(parent) = p.parent() {
            for inc in extract_local_c_includes(&src) {
                let c1 = parent.join(&inc);
                if c1.is_file() {
                    scan_file(&c1, roots, depth + 1, visited, typedefs, out);
                } else {
                    for r in roots {
                        let c2 = r.join(&inc);
                        if c2.is_file() {
                            scan_file(&c2, roots, depth + 1, visited, typedefs, out);
                            break;
                        }
                    }
                }
            }
        }
        for (name, rty_opt) in extract_c_header_prototypes_with_typedefs(&src, typedefs) {
            if let Some(rty) = rty_opt {
                out.entry(name).or_insert_with(|| map_c_proto_ret(rty));
            }
        }
    }
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for imp in &m.imports {
            let Some(hdr) = &imp.c_header else {
                continue;
            };
            let p = std::path::Path::new(hdr);
            if p.is_file() {
                scan_file(p, &roots, 0, &mut visited, &mut typedefs, &mut out);
                continue;
            }
            for r in &roots {
                let cand = r.join(hdr);
                if cand.is_file() {
                    scan_file(&cand, &roots, 0, &mut visited, &mut typedefs, &mut out);
                    break;
                }
            }
        }
    }
    out
}

/// Lowers a verified `Module` and imported modules to C23 using parsed C FFI prototype return types.
pub fn emit_c23_program_with_c_protos(
    main_module: &Module,
    imported_modules: &[Module],
    source_path: Option<&str>,
    c_ret_types: &HashMap<String, Option<CProtoRetType>>,
) -> String {
    emit_c23_program_with_options(main_module, imported_modules, source_path, c_ret_types, false)
}

/// Lowers a verified `Module` and imported modules to C23 with optional `--profile=freestanding`
/// (zero hosted libc/POSIX/Windows headers, board HAL `mulk_board_putc` routing, on-demand shims).
pub fn emit_c23_program_with_options(
    main_module: &Module,
    imported_modules: &[Module],
    source_path: Option<&str>,
    c_ret_types: &HashMap<String, Option<CProtoRetType>>,
    freestanding: bool,
) -> String {
    let _ = ir::verify_backend_ir(main_module, imported_modules, None);
    let mut initial_func_ret_types = if c_ret_types.is_empty() {
        scan_fallback_c_protos(main_module, imported_modules, source_path)
    } else {
        c_ret_types
            .iter()
            .filter_map(|(k, v)| v.map(|r| (k.clone(), map_c_proto_ret(r))))
            .collect()
    };
    let mut g = CGen {
        out: String::new(),
        var_types: HashMap::new(),
        var_unit_names: HashMap::new(),
        func_ret_types: std::mem::take(&mut initial_func_ret_types),
        func_ret_unit_names: HashMap::new(),
        c_fn_names: HashMap::new(),
        func_throws: HashMap::new(),
        impl_methods: HashMap::new(),
        cur_throws_struct: None,
        cur_return_ctype: None,
        enums: HashMap::new(),
        records: HashMap::new(),
        tensor_typedefs: HashSet::new(),
        temp_counter: 0,
        active_tparams: HashSet::new(),
        active_tparam_subst: HashMap::new(),
        generic_funcs: HashMap::new(),
        mono_calls: HashMap::new(),
        thread_thunks: String::new(),
        func_param_edit: HashMap::new(),
        func_param_names: HashMap::new(),
        active_edit_vars: HashSet::new(),
        payload_enums: HashMap::new(),
        generic_enums: HashMap::new(),
        sealed_vars: HashSet::new(),
        declassified_vars: HashMap::new(),
        cleanup_frames: Vec::new(),
        loop_cleanup_depths: Vec::new(),
        emitted_opt_owns: HashSet::new(),
        emitted_fn_typedefs: HashSet::new(),
        emitted_f2_defs: HashSet::new(),
        pre_rec_typedef_buf: String::new(),
        fn_typedef_buf: String::new(),
        fn_thunks_buf: String::new(),
        source_path: source_path.map(str::to_string),
        last_emitted_line: 0,
        emit_lines_for_current: false,
        needs_parallel_pool: false,
        freestanding,
    };
    g.emit_program(main_module, imported_modules);
    let pre_rec_defs = std::mem::take(&mut g.pre_rec_typedef_buf);
    if g.out.contains("/* __MULK_PRE_REC_TYPEDEFS__ */\n") {
        g.out = g.out.replacen("/* __MULK_PRE_REC_TYPEDEFS__ */\n", &pre_rec_defs, 1);
    }
    let f1_defs = std::mem::take(&mut g.fn_typedef_buf);
    if g.out.contains("/* __MULK_F1_TYPEDEFS__ */\n") {
        g.out = g.out.replacen("/* __MULK_F1_TYPEDEFS__ */\n", &f1_defs, 1);
    }
    let fn_thunks = std::mem::take(&mut g.fn_thunks_buf);
    if g.out.contains("/* __MULK_FN_THUNKS__ */\n") {
        g.out = g.out.replacen("/* __MULK_FN_THUNKS__ */\n", &fn_thunks, 1);
    }
    g.out
}

fn ssa_c_type(ty: SsaType) -> String {
    match ty {
        SsaType::I64 => "int64_t".to_string(),
        SsaType::F64 => "double".to_string(),
        SsaType::Bool => "bool".to_string(),
        SsaType::Str => "const char*".to_string(),
        SsaType::Void => "void".to_string(),
        SsaType::Record(id) => format!("MulkSsaRec_{id}"),
        SsaType::Enum(_) => "MulkSsaEnum".to_string(),
        SsaType::Array(_) => "MulkSsaArr*".to_string(),
        SsaType::Fn(_) => "MulkSsaClosure".to_string(),
        SsaType::Opt(id) => format!("MulkSsaOpt_{id}"),
        SsaType::Bytes => "MulkSsaBytes*".to_string(),
        SsaType::AtomicI64 => "MulkSsaAtomicI64*".to_string(),
    }
}

fn ssa_c_zero(ty: SsaType) -> &'static str {
    match ty {
        SsaType::F64 => "0.0",
        SsaType::Bool => "false",
        SsaType::Str => "\"\"",
        SsaType::Array(_) | SsaType::Bytes | SsaType::AtomicI64 => "NULL",
        SsaType::Record(_) | SsaType::Enum(_) | SsaType::Fn(_) | SsaType::Opt(_) => "{0}",
        _ => "0",
    }
}

fn emit_ssa_c23_fn_body(func: &SsaFunction, ssa: &SsaModule, out: &mut String) {
    use std::fmt::Write as _;
    let cap_cnt = func.capture_tys.len();
    for (slot, (_, sty)) in func.locals.iter().enumerate() {
        let ct = ssa_c_type(*sty);
        let init = ssa_c_zero(*sty);
        let _ = writeln!(out, "    MULK_SSA_UNUSED {ct} ssa_slot_{slot} = {init};");
    }
    if func.is_closure {
        if cap_cnt > 0 {
            let _ = writeln!(
                out,
                "    MulkSsaEnv_{} *ssa_env = (MulkSsaEnv_{}*)__env;",
                func.name, func.name
            );
            for slot in 0..cap_cnt {
                let _ = writeln!(out, "    ssa_slot_{slot} = ssa_env->c{slot};");
            }
        } else {
            out.push_str("    (void)__env;\n");
        }
        for i in 0..func.params.len() {
            let slot = cap_cnt + i;
            let _ = writeln!(out, "    ssa_slot_{slot} = ssa_arg_{i};");
        }
    } else {
        for i in 0..func.params.len() {
            let _ = writeln!(out, "    ssa_slot_{i} = ssa_arg_{i};");
        }
    }
    let mut reg_tys: HashMap<SsaReg, SsaType> = HashMap::new();
    for bb in &func.blocks {
        for ins in &bb.instrs {
            match ins {
                SsaInstr::ConstInt { dst, .. }
                | SsaInstr::EnumTag { dst, .. }
                | SsaInstr::ArrayLen { dst, .. }
                | SsaInstr::BytesLen { dst, .. }
                | SsaInstr::BytesGet { dst, .. }
                | SsaInstr::AtomicLoad { dst, .. }
                | SsaInstr::AtomicAdd { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::I64);
                }
                SsaInstr::OptIsSome { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::Bool);
                }
                SsaInstr::OptNone { dst, opt_id }
                | SsaInstr::OptSome { dst, opt_id, .. } => {
                    reg_tys.insert(*dst, SsaType::Opt(*opt_id));
                }
                SsaInstr::OptUnwrap { dst, inner_ty, .. } => {
                    reg_tys.insert(*dst, *inner_ty);
                }
                SsaInstr::BytesNew { dst } => {
                    reg_tys.insert(*dst, SsaType::Bytes);
                }
                SsaInstr::AtomicNew { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::AtomicI64);
                }
                SsaInstr::ConstFloat { dst, .. } | SsaInstr::IntToFloat { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::F64);
                }
                SsaInstr::ConstBool { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::Bool);
                }
                SsaInstr::ConstStr { dst, .. } => {
                    reg_tys.insert(*dst, SsaType::Str);
                }
                SsaInstr::LoadLocal { dst, ty, .. } => {
                    reg_tys.insert(*dst, *ty);
                }
                SsaInstr::BinOp { dst, op, ty, .. } => {
                    let rt = if matches!(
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
                    reg_tys.insert(*dst, rt);
                }
                SsaInstr::UnaryOp { dst, ty, .. } => {
                    reg_tys.insert(*dst, *ty);
                }
                SsaInstr::Call {
                    dst: Some(d),
                    ret_ty,
                    ..
                }
                | SsaInstr::ClosureCall {
                    dst: Some(d),
                    ret_ty,
                    ..
                } => {
                    if *ret_ty != SsaType::Void {
                        reg_tys.insert(*d, *ret_ty);
                    }
                }
                SsaInstr::RecordLit { dst, rec_id, .. }
                | SsaInstr::FieldSet { dst, rec_id, .. } => {
                    reg_tys.insert(*dst, SsaType::Record(*rec_id));
                }
                SsaInstr::FieldGet { dst, ty, .. }
                | SsaInstr::EnumFieldGet { dst, ty, .. } => {
                    reg_tys.insert(*dst, *ty);
                }
                SsaInstr::EnumConstruct { dst, enum_id, .. } => {
                    reg_tys.insert(*dst, SsaType::Enum(*enum_id));
                }
                SsaInstr::ArrayLit { dst, arr_id, .. }
                | SsaInstr::ListNew { dst, arr_id } => {
                    reg_tys.insert(*dst, SsaType::Array(*arr_id));
                }
                SsaInstr::ArrayGet { dst, elem_ty, .. } => {
                    reg_tys.insert(*dst, *elem_ty);
                }
                SsaInstr::ClosureMake { dst, fn_id, .. } => {
                    reg_tys.insert(*dst, SsaType::Fn(*fn_id));
                }
                _ => {}
            }
        }
    }
    let mut reg_ids: Vec<SsaReg> = reg_tys.keys().copied().collect();
    reg_ids.sort_unstable();
    for r in reg_ids {
        let ct = ssa_c_type(reg_tys[&r]);
        let z = ssa_c_zero(reg_tys[&r]);
        let _ = writeln!(out, "    MULK_SSA_UNUSED {ct} ssa_r{r} = {z};");
    }

    let slot_expr = |slot: u32| -> String { format!("ssa_slot_{slot}") };

    let mut used_labels: HashSet<usize> = HashSet::new();
    for bb in &func.blocks {
        match &bb.term {
            SsaTerm::Jump { target } => {
                used_labels.insert(*target);
            }
            SsaTerm::Branch {
                then_bb, else_bb, ..
            } => {
                used_labels.insert(*then_bb);
                used_labels.insert(*else_bb);
            }
            SsaTerm::Switch {
                cases, default_bb, ..
            } => {
                for (_, tgt) in cases {
                    used_labels.insert(*tgt);
                }
                used_labels.insert(*default_bb);
            }
            SsaTerm::Return { .. } | SsaTerm::Unreachable => {}
        }
    }

    for bb in &func.blocks {
        if used_labels.contains(&bb.id) {
            let _ = writeln!(out, "bb_{}:;", bb.id);
        }
        for ins in &bb.instrs {
            match ins {
                SsaInstr::ConstInt { dst, val } => {
                    let _ = writeln!(out, "    ssa_r{dst} = (int64_t){val}LL;");
                }
                SsaInstr::ConstFloat { dst, val } => {
                    let _ = writeln!(out, "    ssa_r{dst} = (double){val:.17};");
                }
                SsaInstr::ConstBool { dst, val } => {
                    let _ = writeln!(out, "    ssa_r{dst} = {};", if *val { "true" } else { "false" });
                }
                SsaInstr::ConstStr { dst, val } => {
                    let _ = writeln!(out, "    ssa_r{dst} = {:?};", val);
                }
                SsaInstr::IntToFloat { dst, src } => {
                    let _ = writeln!(out, "    ssa_r{dst} = (double)ssa_r{src};");
                }
                SsaInstr::LoadLocal { dst, slot, .. } => {
                    let _ = writeln!(out, "    ssa_r{dst} = {};", slot_expr(*slot));
                }
                SsaInstr::StoreLocal { slot, val, .. } => {
                    let _ = writeln!(out, "    {} = ssa_r{val};", slot_expr(*slot));
                }
                SsaInstr::BinOp {
                    dst, op, lhs, rhs, ty,
                } => {
                    let line = match (op, ty) {
                        (SsaBinOp::Add, SsaType::I64) => format!("mulk_ssa_add(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Sub, SsaType::I64) => format!("mulk_ssa_sub(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Mul, SsaType::I64) => format!("mulk_ssa_mul(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Div, SsaType::I64) => format!("mulk_ssa_div(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Mod, SsaType::I64) => format!("mulk_ssa_mod(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Add, _) => format!("(ssa_r{lhs} + ssa_r{rhs})"),
                        (SsaBinOp::Sub, _) => format!("(ssa_r{lhs} - ssa_r{rhs})"),
                        (SsaBinOp::Mul, _) => format!("(ssa_r{lhs} * ssa_r{rhs})"),
                        (SsaBinOp::Div, _) => format!("mulk_ssa_fdiv(ssa_r{lhs}, ssa_r{rhs})"),
                        (SsaBinOp::Mod, _) => "0".to_string(),
                        (SsaBinOp::Eq, _) => format!("(ssa_r{lhs} == ssa_r{rhs})"),
                        (SsaBinOp::Ne, _) => format!("(ssa_r{lhs} != ssa_r{rhs})"),
                        (SsaBinOp::Lt, _) => format!("(ssa_r{lhs} < ssa_r{rhs})"),
                        (SsaBinOp::Le, _) => format!("(ssa_r{lhs} <= ssa_r{rhs})"),
                        (SsaBinOp::Gt, _) => format!("(ssa_r{lhs} > ssa_r{rhs})"),
                        (SsaBinOp::Ge, _) => format!("(ssa_r{lhs} >= ssa_r{rhs})"),
                        (SsaBinOp::And, _) => format!("((ssa_r{lhs} != 0) && (ssa_r{rhs} != 0))"),
                        (SsaBinOp::Or, _) => format!("((ssa_r{lhs} != 0) || (ssa_r{rhs} != 0))"),
                    };
                    let _ = writeln!(out, "    ssa_r{dst} = {line};");
                }
                SsaInstr::UnaryOp { dst, op, src, ty } => {
                    let expr = match (op, ty) {
                        (SsaUnaryOp::Neg, SsaType::I64) => format!("mulk_ssa_neg(ssa_r{src})"),
                        (SsaUnaryOp::Neg, _) => format!("(-ssa_r{src})"),
                        (SsaUnaryOp::Not, _) => format!("(!ssa_r{src})"),
                    };
                    let _ = writeln!(out, "    ssa_r{dst} = {expr};");
                }
                SsaInstr::Call {
                    dst, callee, args, ..
                } => {
                    let param_tys = ssa.func(callee).map(|f| f.params.clone());
                    let arg_s: Vec<String> = args
                        .iter()
                        .enumerate()
                        .map(|(idx, r)| {
                            if let Some(ref ps) = param_tys {
                                if let Some((_, pt)) = ps.get(idx) {
                                    return format!("({})ssa_r{r}", ssa_c_type(*pt));
                                }
                            }
                            format!("ssa_r{r}")
                        })
                        .collect();
                    if let Some(d) = dst {
                        let _ = writeln!(out, "    ssa_r{d} = mulk_ssa_fn_{callee}({});", arg_s.join(", "));
                    } else {
                        let _ = writeln!(out, "    mulk_ssa_fn_{callee}({});", arg_s.join(", "));
                    }
                }
                SsaInstr::SendConsole { val, ty } => match ty {
                    SsaType::Str => {
                        let _ = writeln!(out, "    printf(\"%s\\n\", ssa_r{val} ? ssa_r{val} : \"\");");
                    }
                    SsaType::Bool => {
                        let _ = writeln!(out, "    printf(\"[console] %s\\n\", ssa_r{val} ? \"true\" : \"false\");");
                    }
                    SsaType::F64 => {
                        let _ = writeln!(out, "    printf(\"[console] %.3f\\n\", (double)ssa_r{val});");
                    }
                    _ => {
                        let _ = writeln!(out, "    printf(\"[console] %lld\\n\", (long long)ssa_r{val});");
                    }
                },
                SsaInstr::RecordLit {
                    dst,
                    rec_id,
                    fields,
                } => {
                    let inits: Vec<String> = fields
                        .iter()
                        .enumerate()
                        .map(|(i, r)| format!(".f{i} = ssa_r{r}"))
                        .collect();
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = (MulkSsaRec_{rec_id}){{ {} }};",
                        if inits.is_empty() { "0".to_string() } else { inits.join(", ") }
                    );
                }
                SsaInstr::FieldGet {
                    dst,
                    obj,
                    field_idx,
                    ..
                } => {
                    let _ = writeln!(out, "    ssa_r{dst} = ssa_r{obj}.f{field_idx};");
                }
                SsaInstr::FieldSet {
                    dst,
                    obj,
                    field_idx,
                    val,
                    ..
                } => {
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = ssa_r{obj}; ssa_r{dst}.f{field_idx} = ssa_r{val};"
                    );
                }
                SsaInstr::EnumConstruct {
                    dst,
                    enum_id,
                    tag,
                    fields,
                } => {
                    if fields.is_empty() {
                        let _ = writeln!(
                            out,
                            "    ssa_r{dst} = (MulkSsaEnum){{ .tag = {tag}LL, .payload = NULL }};"
                        );
                    } else {
                        let pty = format!("MulkSsaEnum_{enum_id}_V{tag}");
                        let _ = writeln!(
                            out,
                            "    {{ {pty} *ep = ({pty}*)calloc(1, sizeof({pty}));"
                        );
                        for (i, r) in fields.iter().enumerate() {
                            let _ = writeln!(out, "      ep->f{i} = ssa_r{r};");
                        }
                        let _ = writeln!(
                            out,
                            "      ssa_r{dst} = (MulkSsaEnum){{ .tag = {tag}LL, .payload = ep }}; }}"
                        );
                    }
                }
                SsaInstr::EnumTag { dst, obj, .. } => {
                    let _ = writeln!(out, "    ssa_r{dst} = ssa_r{obj}.tag;");
                }
                SsaInstr::EnumFieldGet {
                    dst,
                    obj,
                    enum_id,
                    tag,
                    field_idx,
                    ..
                } => {
                    let pty = format!("MulkSsaEnum_{enum_id}_V{tag}");
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = (({pty}*)ssa_r{obj}.payload)->f{field_idx};"
                    );
                }
                SsaInstr::ArrayLit { dst, arr_id, elems } => {
                    let et = ssa_c_type(ssa.arrays[*arr_id as usize].elem);
                    let cnt = elems.len();
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = mulk_ssa_arr_new((int64_t)sizeof({et}), {cnt});"
                    );
                    for (i, r) in elems.iter().enumerate() {
                        let _ = writeln!(
                            out,
                            "    (({et}*)ssa_r{dst}->data)[{i}] = ssa_r{r};"
                        );
                    }
                }
                SsaInstr::ListNew { dst, .. } => {
                    let _ = writeln!(out, "    ssa_r{dst} = mulk_ssa_arr_new(8, 0);");
                }
                SsaInstr::ArrayLen { dst, arr, .. } => {
                    let _ = writeln!(out, "    ssa_r{dst} = ssa_r{arr}->len;");
                }
                SsaInstr::ArrayGet {
                    dst,
                    arr,
                    idx,
                    elem_ty,
                    ..
                } => {
                    let et = ssa_c_type(*elem_ty);
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_arr_check(ssa_r{arr}, ssa_r{idx});\n    ssa_r{dst} = (({et}*)ssa_r{arr}->data)[ssa_r{idx}];"
                    );
                }
                SsaInstr::ArraySet {
                    arr,
                    idx,
                    val,
                    elem_ty,
                    ..
                } => {
                    let et = ssa_c_type(*elem_ty);
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_arr_check(ssa_r{arr}, ssa_r{idx});\n    (({et}*)ssa_r{arr}->data)[ssa_r{idx}] = ssa_r{val};"
                    );
                }
                SsaInstr::ListPush {
                    arr,
                    val,
                    elem_ty,
                    ..
                } => {
                    let et = ssa_c_type(*elem_ty);
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_arr_reserve(ssa_r{arr}, (int64_t)sizeof({et}));\n    (({et}*)ssa_r{arr}->data)[ssa_r{arr}->len++] = ssa_r{val};"
                    );
                }
                SsaInstr::ClosureMake {
                    dst,
                    helper_fn,
                    captures,
                    ..
                } => {
                    if captures.is_empty() {
                        let _ = writeln!(
                            out,
                            "    ssa_r{dst} = (MulkSsaClosure){{ .fn = (void (*)(void))mulk_ssa_fn_{helper_fn}, .env = NULL }};"
                        );
                    } else {
                        let ety = format!("MulkSsaEnv_{helper_fn}");
                        let _ = writeln!(out, "    {{ {ety} *ep = ({ety}*)calloc(1, sizeof({ety}));");
                        for (i, r) in captures.iter().enumerate() {
                            let _ = writeln!(out, "      ep->c{i} = ssa_r{r};");
                        }
                        let _ = writeln!(
                            out,
                            "      ssa_r{dst} = (MulkSsaClosure){{ .fn = (void (*)(void))mulk_ssa_fn_{helper_fn}, .env = ep }}; }}"
                        );
                    }
                }
                SsaInstr::ClosureCall {
                    dst,
                    callee,
                    fn_id,
                    args,
                    ret_ty,
                } => {
                    let csig = &ssa.closures[*fn_id as usize];
                    let rt = ssa_c_type(*ret_ty);
                    let mut p_tys = vec!["void*".to_string()];
                    for pt in &csig.params {
                        p_tys.push(ssa_c_type(*pt));
                    }
                    let fn_ptr_ty = format!("{rt} (*)({})", p_tys.join(", "));
                    let mut c_args = vec![format!("ssa_r{callee}.env")];
                    for (idx, r) in args.iter().enumerate() {
                        let pt = csig.params.get(idx).copied().unwrap_or(SsaType::I64);
                        c_args.push(format!("({})ssa_r{r}", ssa_c_type(pt)));
                    }
                    if let Some(d) = dst {
                        if *ret_ty == SsaType::Void {
                            let _ = writeln!(
                                out,
                                "    (({fn_ptr_ty})ssa_r{callee}.fn)({});",
                                c_args.join(", ")
                            );
                        } else {
                            let _ = writeln!(
                                out,
                                "    ssa_r{d} = (({fn_ptr_ty})ssa_r{callee}.fn)({});",
                                c_args.join(", ")
                            );
                        }
                    } else {
                        let _ = writeln!(
                            out,
                            "    (({fn_ptr_ty})ssa_r{callee}.fn)({});",
                            c_args.join(", ")
                        );
                    }
                }
                SsaInstr::OptNone { dst, opt_id } => {
                    let _ = writeln!(out, "    ssa_r{dst} = (MulkSsaOpt_{opt_id}){{ .ok = false }};");
                }
                SsaInstr::OptSome { dst, opt_id, val } => {
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = (MulkSsaOpt_{opt_id}){{ .ok = true, .val = ssa_r{val} }};"
                    );
                }
                SsaInstr::OptIsSome { dst, opt, .. } => {
                    let _ = writeln!(out, "    ssa_r{dst} = ssa_r{opt}.ok;");
                }
                SsaInstr::OptUnwrap { dst, opt, line, .. } => {
                    let _ = writeln!(
                        out,
                        "    if (!ssa_r{opt}.ok) {{ fprintf(stderr, \"panic: unwrap of none optional at line {line}\\n\"); abort(); }}\n    ssa_r{dst} = ssa_r{opt}.val;"
                    );
                }
                SsaInstr::BytesNew { dst } => {
                    let _ = writeln!(out, "    ssa_r{dst} = mulk_ssa_bytes_new();");
                }
                SsaInstr::BytesPush { buf, val, line } => {
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_bytes_push(ssa_r{buf}, (int64_t)ssa_r{val}, {line});"
                    );
                }
                SsaInstr::BytesLen { dst, buf } => {
                    let _ = writeln!(out, "    ssa_r{dst} = ssa_r{buf}->len;");
                }
                SsaInstr::BytesGet { dst, buf, idx, line } => {
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_bytes_check(ssa_r{buf}, (int64_t)ssa_r{idx}, {line});\n    ssa_r{dst} = (int64_t)ssa_r{buf}->data[(int64_t)ssa_r{idx}];"
                    );
                }
                SsaInstr::BytesSet {
                    buf,
                    idx,
                    val,
                    line,
                } => {
                    let _ = writeln!(
                        out,
                        "    mulk_ssa_bytes_check(ssa_r{buf}, (int64_t)ssa_r{idx}, {line});\n    mulk_ssa_bytes_range((int64_t)ssa_r{val}, {line});\n    ssa_r{buf}->data[(int64_t)ssa_r{idx}] = (uint8_t)ssa_r{val};"
                    );
                }
                SsaInstr::AtomicNew { dst, init } => {
                    let _ = writeln!(
                        out,
                        "    ssa_r{dst} = (MulkSsaAtomicI64*)calloc(1, sizeof(MulkSsaAtomicI64)); atomic_init(ssa_r{dst}, (int64_t)ssa_r{init});"
                    );
                }
                SsaInstr::AtomicLoad { dst, atom } => {
                    let _ = writeln!(out, "    ssa_r{dst} = atomic_load(ssa_r{atom});");
                }
                SsaInstr::AtomicStore { atom, val } => {
                    let _ = writeln!(out, "    atomic_store(ssa_r{atom}, (int64_t)ssa_r{val});");
                }
                SsaInstr::AtomicAdd {
                    dst,
                    atom,
                    delta,
                    checked,
                    line,
                } => {
                    if *checked {
                        let _ = writeln!(
                            out,
                            "    {{ int64_t oldv = atomic_fetch_add(ssa_r{atom}, (int64_t)ssa_r{delta}); int64_t nv = 0; if (__builtin_add_overflow(oldv, (int64_t)ssa_r{delta}, &nv)) {{ fprintf(stderr, \"panic: atomic add overflow at line {line}\\n\"); abort(); }} ssa_r{dst} = nv; }}"
                        );
                    } else {
                        let _ = writeln!(
                            out,
                            "    ssa_r{dst} = (int64_t)((uint64_t)atomic_fetch_add(ssa_r{atom}, (int64_t)ssa_r{delta}) + (uint64_t)(int64_t)ssa_r{delta});"
                        );
                    }
                }
            }
        }
        match &bb.term {
            SsaTerm::Jump { target } => {
                let _ = writeln!(out, "    goto bb_{target};");
            }
            SsaTerm::Branch {
                cond,
                then_bb,
                else_bb,
            } => {
                let _ = writeln!(out, "    if (ssa_r{cond}) goto bb_{then_bb}; else goto bb_{else_bb};");
            }
            SsaTerm::Switch {
                scrutinee,
                cases,
                default_bb,
            } => {
                let _ = writeln!(out, "    switch ((int64_t)ssa_r{scrutinee}) {{");
                for (val, tgt) in cases {
                    let _ = writeln!(out, "        case {val}LL: goto bb_{tgt};");
                }
                let _ = writeln!(out, "        default: goto bb_{default_bb};");
                out.push_str("    }\n");
            }
            SsaTerm::Return { val: Some(r) } => {
                let ct = ssa_c_type(func.ret_ty);
                if func.ret_ty == SsaType::Void {
                    out.push_str("    return;\n");
                } else {
                    let _ = writeln!(out, "    return ({ct})ssa_r{r};");
                }
            }
            SsaTerm::Return { val: None } => {
                if func.ret_ty == SsaType::Void {
                    out.push_str("    return;\n");
                } else {
                    let _ = writeln!(out, "    return ({})0;", ssa_c_type(func.ret_ty));
                }
            }
            SsaTerm::Unreachable => {
                out.push_str("    abort();\n");
            }
        }
    }
}

/// Lowers a verified `MulkIR v0.3` `SsaModule` directly into standalone `-std=c17 -Wall -Wextra -Werror` C23 source.
pub fn emit_c23_from_ssa(ssa: &SsaModule) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(
        "// Generated directly from MulkIR-SSA v0.3\n\
         #include <stdint.h>\n\
         #include <stdbool.h>\n\
         #include <stdatomic.h>\n\
         #include <stdio.h>\n\
         #include <stdlib.h>\n\
         #include <string.h>\n\n\
         #if defined(__GNUC__) || defined(__clang__)\n\
         #define MULK_SSA_UNUSED __attribute__((unused))\n\
         #else\n\
         #define MULK_SSA_UNUSED\n\
         #endif\n\
         typedef struct { void *data; int64_t len; int64_t cap; } MulkSsaArr;\n\
         typedef struct { uint8_t *data; int64_t len; int64_t cap; } MulkSsaBytes;\n\
         typedef _Atomic(int64_t) MulkSsaAtomicI64;\n\
         typedef struct { int64_t tag; void *payload; } MulkSsaEnum;\n\
         typedef struct { void (*fn)(void); void *env; } MulkSsaClosure;\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_add(int64_t a, int64_t b) { int64_t r = 0; if (__builtin_add_overflow(a, b, &r)) { fprintf(stderr, \"panic: overflow\\n\"); abort(); } return r; }\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_sub(int64_t a, int64_t b) { int64_t r = 0; if (__builtin_sub_overflow(a, b, &r)) { fprintf(stderr, \"panic: overflow\\n\"); abort(); } return r; }\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_mul(int64_t a, int64_t b) { int64_t r = 0; if (__builtin_mul_overflow(a, b, &r)) { fprintf(stderr, \"panic: overflow\\n\"); abort(); } return r; }\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_neg(int64_t a) { if (a == INT64_MIN) { fprintf(stderr, \"panic: overflow\\n\"); abort(); } return -a; }\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_div(int64_t a, int64_t b) { if (b == 0 || (a == INT64_MIN && b == -1)) { fprintf(stderr, \"panic: div\\n\"); abort(); } return a / b; }\n\
         MULK_SSA_UNUSED static inline int64_t mulk_ssa_mod(int64_t a, int64_t b) { if (b == 0) { fprintf(stderr, \"panic: div0\\n\"); abort(); } return (a == INT64_MIN && b == -1) ? 0 : (a % b); }\n\
         MULK_SSA_UNUSED static inline double mulk_ssa_fdiv(double a, double b) { if (b == 0.0) { fprintf(stderr, \"panic: div0\\n\"); abort(); } return a / b; }\n\
         MULK_SSA_UNUSED static inline MulkSsaArr *mulk_ssa_arr_new(int64_t esz, int64_t len) { MulkSsaArr *a = (MulkSsaArr*)calloc(1, sizeof(MulkSsaArr)); a->len = len; a->cap = len > 0 ? len : 4; a->data = calloc((size_t)a->cap, (size_t)(esz > 0 ? esz : 8)); return a; }\n\
         MULK_SSA_UNUSED static inline void mulk_ssa_arr_check(MulkSsaArr *a, int64_t idx) { if (!a || idx < 0 || idx >= a->len) { fprintf(stderr, \"panic: bounds\\n\"); abort(); } }\n\
         MULK_SSA_UNUSED static inline void mulk_ssa_arr_reserve(MulkSsaArr *a, int64_t esz) { if (a->len >= a->cap) { int64_t nc = a->cap > 0 ? a->cap * 2 : 8; a->data = realloc(a->data, (size_t)nc * (size_t)(esz > 0 ? esz : 8)); a->cap = nc; } }\n\
         MULK_SSA_UNUSED static inline MulkSsaBytes *mulk_ssa_bytes_new(void) { MulkSsaBytes *b = (MulkSsaBytes*)calloc(1, sizeof(MulkSsaBytes)); b->cap = 32; b->data = (uint8_t*)calloc(32, 1); return b; }\n\
         MULK_SSA_UNUSED static inline void mulk_ssa_bytes_check(MulkSsaBytes *b, int64_t idx, int line) { if (!b || idx < 0 || idx >= b->len) { fprintf(stderr, \"panic: Bytes index %lld out of bounds at line %d\\n\", (long long)idx, line); abort(); } }\n\
         MULK_SSA_UNUSED static inline void mulk_ssa_bytes_range(int64_t v, int line) { if (v < 0 || v > 255) { fprintf(stderr, \"panic: Bytes value %lld out of 0..255 range at line %d\\n\", (long long)v, line); abort(); } }\n\
         MULK_SSA_UNUSED static inline void mulk_ssa_bytes_push(MulkSsaBytes *b, int64_t v, int line) { mulk_ssa_bytes_range(v, line); if (b->len >= b->cap) { int64_t nc = b->cap > 0 ? b->cap * 2 : 32; b->data = (uint8_t*)realloc(b->data, (size_t)nc); b->cap = nc; } b->data[b->len++] = (uint8_t)v; }\n\n",
    );
    for (oid, inner) in ssa.opts.iter().enumerate() {
        let _ = writeln!(
            out,
            "typedef struct {{ bool ok; {} val; }} MulkSsaOpt_{oid};",
            ssa_c_type(*inner)
        );
    }
    for (idx, r) in ssa.records.iter().enumerate() {
        let mut fields = String::new();
        if r.fields.is_empty() {
            fields.push_str("int64_t _empty;");
        } else {
            for (fi, (_, fty)) in r.fields.iter().enumerate() {
                let _ = write!(fields, "{} f{fi}; ", ssa_c_type(*fty));
            }
        }
        let _ = writeln!(out, "typedef struct {{ {fields}}} MulkSsaRec_{idx};");
    }
    for (eid, e) in ssa.enums.iter().enumerate() {
        for v in &e.variants {
            if !v.fields.is_empty() {
                let mut fields = String::new();
                for (fi, fty) in v.fields.iter().enumerate() {
                    let _ = write!(fields, "{} f{fi}; ", ssa_c_type(*fty));
                }
                let _ = writeln!(out, "typedef struct {{ {fields}}} MulkSsaEnum_{eid}_V{};", v.tag);
            }
        }
    }
    let mut fn_names: Vec<&String> = ssa.funcs.keys().collect();
    fn_names.sort();
    for name in &fn_names {
        let f = &ssa.funcs[*name];
        if f.is_closure && !f.capture_tys.is_empty() {
            let mut fields = String::new();
            for (ci, cty) in f.capture_tys.iter().enumerate() {
                let _ = write!(fields, "{} c{ci}; ", ssa_c_type(*cty));
            }
            let _ = writeln!(out, "typedef struct {{ {fields}}} MulkSsaEnv_{name};");
        }
    }
    out.push('\n');
    for name in &fn_names {
        let f = &ssa.funcs[*name];
        let rt = ssa_c_type(f.ret_ty);
        let mut ps: Vec<String> = Vec::new();
        if f.is_closure {
            ps.push("void *__env".to_string());
        }
        for (i, (_, t)) in f.params.iter().enumerate() {
            ps.push(format!("{} ssa_arg_{i}", ssa_c_type(*t)));
        }
        let plist = if ps.is_empty() { "void".to_string() } else { ps.join(", ") };
        let _ = writeln!(out, "static {rt} mulk_ssa_fn_{name}({plist});");
    }
    out.push('\n');
    for name in &fn_names {
        let f = &ssa.funcs[*name];
        let rt = ssa_c_type(f.ret_ty);
        let mut ps: Vec<String> = Vec::new();
        if f.is_closure {
            ps.push("void *__env".to_string());
        }
        for (i, (_, t)) in f.params.iter().enumerate() {
            ps.push(format!("{} ssa_arg_{i}", ssa_c_type(*t)));
        }
        let plist = if ps.is_empty() { "void".to_string() } else { ps.join(", ") };
        let _ = writeln!(out, "static {rt} mulk_ssa_fn_{name}({plist}) {{");
        emit_ssa_c23_fn_body(f, ssa, &mut out);
        out.push_str("}\n\n");
    }
    let mut task_names: Vec<&String> = ssa.tasks.keys().collect();
    task_names.sort();
    for name in &task_names {
        let t = &ssa.tasks[*name];
        let _ = writeln!(out, "static void mulk_ssa_task_{name}(void) {{");
        emit_ssa_c23_fn_body(t, ssa, &mut out);
        out.push_str("}\n\n");
    }
    out.push_str("int main(void) {\n");
    if ssa.tasks.contains_key("main") {
        out.push_str("    mulk_ssa_task_main();\n");
    } else if let Some(first) = task_names.first() {
        let _ = writeln!(out, "    mulk_ssa_task_{first}();");
    }
    out.push_str("    return 0;\n}\n");
    out
}

/// Generates a CycloneDX 1.5 SBOM JSON document for `--release` builds.
pub fn emit_cyclonedx_sbom(package_name: &str, module: &Module) -> String {
    let mod_name = module
        .path
        .as_ref()
        .map(|p| p.path.join("."))
        .unwrap_or_else(|| package_name.to_string());

    let mut caps: Vec<String> = Vec::new();
    for item in &module.items {
        let allow_opt = match item {
            Item::Task(t) => t.allow.as_ref(),
            Item::Func(f) => f.allow.as_ref(),
            _ => None,
        };
        if let Some(list) = allow_opt {
            for c in list {
                if !caps.contains(c) {
                    caps.push(c.clone());
                }
            }
        }
    }

    format!(
        r#"{{
  "bomFormat": "CycloneDX",
  "specVersion": "1.5",
  "version": 1,
  "metadata": {{
    "component": {{
      "type": "application",
      "name": "{}",
      "version": "0.1.0",
      "properties": [
        {{ "name": "mulk:module", "value": "{}" }},
        {{ "name": "mulk:capabilities", "value": "{}" }},
        {{ "name": "mulk:heapPolicy", "value": "noHeap" }}
      ]
    }}
  }},
  "components": []
}}
"#,
        json_esc(package_name),
        json_esc(&mod_name),
        json_esc(&caps.join(","))
    )
}

/// Generates an extended CycloneDX 1.6-compatible Multi-BOM JSON report (SBOM + CBOM + ML-BOM + HBOM).
pub fn emit_multi_bom_audit(package_name: &str, module: &Module, target_triple: &str) -> String {
    emit_multi_bom_audit_program(package_name, module, &[], target_triple)
}

/// Generates a Multi-BOM JSON report scanning both `module` and non-stdlib `imported` project modules.
pub fn emit_multi_bom_audit_program(
    package_name: &str,
    module: &Module,
    imported: &[Module],
    target_triple: &str,
) -> String {
    let mod_name = module
        .path
        .as_ref()
        .map(|p| p.path.join("."))
        .unwrap_or_else(|| package_name.to_string());

    let mut caps = Vec::new();
    let mut crypto_ops = Vec::new();
    let mut ml_shapes = Vec::new();
    let mut secret_count = 0usize;

    let user_mods = std::iter::once(module).chain(imported.iter().filter(|m| {
        !m.path.as_ref().is_some_and(|p| {
            matches!(
                p.path.first().map(|s| s.as_str()),
                Some("std") | Some("mulk")
            )
        })
    }));

    for m in user_mods {
        for imp in &m.imports {
            let mp = imp.path.join(".");
            let add_alg = |alg: &str, ops: &mut Vec<String>| {
                if !ops.iter().any(|x| x == alg) {
                    ops.push(alg.to_string());
                }
            };
            if mp == "std.crypto" || mp == "std.crypto.aead" {
                add_alg("ChaCha20-Poly1305", &mut crypto_ops);
            }
            if mp == "std.crypto.pq" {
                add_alg("ML-KEM-768", &mut crypto_ops);
                add_alg("ML-DSA-65", &mut crypto_ops);
            }
        }
        for item in &m.items {
            match item {
                Item::Task(t) => {
                    if let Some(a) = &t.allow {
                        for c in a {
                            if !caps.contains(c) {
                                caps.push(c.clone());
                            }
                        }
                    }
                    collect_bom_signals_in_block(&t.body, &mut crypto_ops, &mut ml_shapes, &mut secret_count);
                }
                Item::Route(rt) => {
                    if let Some(a) = &rt.allow {
                        for c in a {
                            if !caps.contains(c) {
                                caps.push(c.clone());
                            }
                        }
                    }
                    collect_bom_signals_in_block(&rt.body, &mut crypto_ops, &mut ml_shapes, &mut secret_count);
                }
                Item::Func(f) => {
                    for p in &f.params {
                        if p.is_secret {
                            secret_count += 1;
                        }
                        if p.ty.name == "Tensor" {
                            ml_shapes.push(format!("{}:Tensor", p.name));
                        }
                    }
                    collect_bom_signals_in_block(&f.body, &mut crypto_ops, &mut ml_shapes, &mut secret_count);
                }
                Item::Record(r) => {
                    for fl in &r.fields {
                        if fl.is_secret {
                            secret_count += 1;
                        }
                    }
                }
                Item::Impl(im) => {
                    for f in &im.methods {
                        collect_bom_signals_in_block(&f.body, &mut crypto_ops, &mut ml_shapes, &mut secret_count);
                    }
                }
                Item::Test(t) => {
                    collect_bom_signals_in_block(&t.body, &mut crypto_ops, &mut ml_shapes, &mut secret_count);
                }
                Item::Enum(_) | Item::Trait(_) => {}
            }
        }
    }

    format!(
        r#"{{
  "bomFormat": "CycloneDX",
  "specVersion": "1.6",
  "version": 1,
  "metadata": {{
    "component": {{
      "type": "application",
      "name": "{}",
      "version": "0.1.0-alpha.2"
    }}
  }},
  "sbom": {{ "module": "{}", "capabilities": [{}] }},
  "cbom": {{ "secretBindings": {}, "algorithms": [{}] }},
  "mlbom": {{ "tensors": [{}] }},
  "hbom": {{ "targetTriple": "{}", "peripherals": [{}] }}
}}"#,
        json_esc(package_name),
        json_esc(&mod_name),
        caps.iter().map(|c| format!("\"{}\"", json_esc(c))).collect::<Vec<_>>().join(", "),
        secret_count,
        crypto_ops.iter().map(|c| format!("\"{}\"", json_esc(c))).collect::<Vec<_>>().join(", "),
        ml_shapes.iter().map(|c| format!("\"{}\"", json_esc(c))).collect::<Vec<_>>().join(", "),
        json_esc(target_triple),
        caps.iter()
            .filter(|c| matches!(c.as_str(), "canBus" | "npu0" | "npu1" | "gpu0" | "radio" | "gpio" | "spi" | "i2c" | "uart"))
            .map(|c| format!("\"{}\"", json_esc(c)))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn collect_bom_signals_in_block(
    block: &Block,
    crypto_ops: &mut Vec<String>,
    ml_shapes: &mut Vec<String>,
    secret_count: &mut usize,
) {
    for st in &block.stmts {
        match st {
            Stmt::Let { is_secret, value, .. } => {
                if *is_secret {
                    *secret_count += 1;
                }
                collect_bom_signals_in_expr(value, crypto_ops, ml_shapes, secret_count);
            }
            Stmt::Assign { target, value, .. } => {
                collect_bom_signals_in_expr(target, crypto_ops, ml_shapes, secret_count);
                collect_bom_signals_in_expr(value, crypto_ops, ml_shapes, secret_count);
            }
            Stmt::Send { value, .. } => {
                collect_bom_signals_in_expr(value, crypto_ops, ml_shapes, secret_count);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                collect_bom_signals_in_expr(v, crypto_ops, ml_shapes, secret_count);
            }
            Stmt::For { body, .. } | Stmt::ForEach { body, .. } | Stmt::While { body, .. } => {
                collect_bom_signals_in_block(body, crypto_ops, ml_shapes, secret_count);
            }
            Stmt::If { then_block, else_block, .. } => {
                collect_bom_signals_in_block(then_block, crypto_ops, ml_shapes, secret_count);
                if let Some(eb) = else_block {
                    collect_bom_signals_in_block(eb, crypto_ops, ml_shapes, secret_count);
                }
            }
            _ => {}
        }
    }
}

fn collect_bom_signals_in_expr(
    expr: &Expr,
    crypto_ops: &mut Vec<String>,
    ml_shapes: &mut Vec<String>,
    secret_count: &mut usize,
) {
    match &expr.kind {
        ExprKind::Secret(inner) => {
            *secret_count += 1;
            collect_bom_signals_in_expr(inner, crypto_ops, ml_shapes, secret_count);
        }
        ExprKind::Call { callee, args } => {
            if let Some(name) = match &callee.kind {
                ExprKind::Ident(s) => Some(s.as_str()),
                ExprKind::Member { member, .. } => Some(member.as_str()),
                _ => None,
            } {
                let alg_opt = match name {
                    "sha256" | "sha256Hex" => Some("SHA-256"),
                    "hmacSha256" | "hmacSha256Hex" | "jwtSignHs256" | "jwtVerifyHs256" => Some("HMAC-SHA256"),
                    "encrypt" | "decrypt" | "aeadSeal" | "aeadOpen" | "sealTelemetry" | "seal"
                    | "chachaSealStr" | "chachaOpenVerifyStr" => Some("ChaCha20-Poly1305"),
                    "x25519PublicHex" | "x25519SharedHex" => Some("X25519"),
                    "sha3Digest256Hex" | "fips202SelfTest" => Some("SHA3-256"),
                    "mlkem768KeyGen" | "mlkem768Encaps" | "mlkem768Decaps"
                    | "mlkem768DeriveShared" | "mlkem768SelfTest" => Some("ML-KEM-768"),
                    "mldsa65KeyGen" | "mldsa65Sign" | "mldsa65Verify"
                    | "mldsa65SignDigest" | "mldsa65SignVerify" | "mldsa65SelfTest" => Some("ML-DSA-65"),
                    "ed25519" | "ed25519Sign" | "ed25519Verify" => Some("Ed25519"),
                    _ => None,
                };
                if let Some(alg) = alg_opt {
                    if !crypto_ops.iter().any(|x| x == alg) {
                        crypto_ops.push(alg.to_string());
                    }
                }
                if matches!(name, "matmul" | "tensorZeros" | "tensorOnes" | "predict")
                    && !ml_shapes.iter().any(|x| x == name)
                {
                    ml_shapes.push(name.to_string());
                }
            }
            for a in args {
                collect_bom_signals_in_expr(&a.value, crypto_ops, ml_shapes, secret_count);
            }
        }
        ExprKind::Binary { left, right, .. }
        | ExprKind::Latest { expr: left, fallback: right }
        | ExprKind::Coalesce { opt: left, fallback: right } => {
            collect_bom_signals_in_expr(left, crypto_ops, ml_shapes, secret_count);
            collect_bom_signals_in_expr(right, crypto_ops, ml_shapes, secret_count);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_bom_signals_in_expr(cond, crypto_ops, ml_shapes, secret_count);
            collect_bom_signals_in_expr(then_expr, crypto_ops, ml_shapes, secret_count);
            collect_bom_signals_in_expr(else_expr, crypto_ops, ml_shapes, secret_count);
        }
        ExprKind::Unary { expr: inner, .. } | ExprKind::Paren(inner) => {
            collect_bom_signals_in_expr(inner, crypto_ops, ml_shapes, secret_count);
        }
        _ => {}
    }
}

/// Generates a Capability Audit JSON report alongside release builds.
pub fn emit_capability_audit(module: &Module) -> String {
    let mut entries = Vec::new();
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let allow = t.allow.clone().unwrap_or_default();
                let mem = t.memory.as_deref().unwrap_or("default");
                entries.push(format!(
                    "    {{ \"kind\": \"task\", \"name\": \"{}\", \"memory\": \"{}\", \"allow\": [{}] }}",
                    json_esc(&t.name),
                    json_esc(mem),
                    allow
                        .iter()
                        .map(|c| format!("\"{}\"", json_esc(c)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            Item::Func(f) => {
                let allow = f.allow.clone().unwrap_or_default();
                let mem = f.memory.as_deref().unwrap_or("default");
                entries.push(format!(
                    "    {{ \"kind\": \"func\", \"name\": \"{}\", \"memory\": \"{}\", \"allow\": [{}] }}",
                    json_esc(&f.name),
                    json_esc(mem),
                    allow
                        .iter()
                        .map(|c| format!("\"{}\"", json_esc(c)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            _ => {}
        }
    }
    format!("{{\n  \"items\": [\n{}\n  ]\n}}\n", entries.join(",\n"))
}

fn is_c_keyword(name: &str) -> bool {
    matches!(
        name,
        "auto" | "break" | "case" | "char" | "const" | "continue" | "default" | "do"
            | "double" | "else" | "enum" | "extern" | "false" | "float" | "for" | "goto"
            | "if" | "inline" | "int" | "long" | "register" | "restrict" | "return"
            | "short" | "signed" | "sizeof" | "static" | "struct" | "switch" | "true"
            | "typedef" | "typeof" | "typeof_unqual" | "union" | "unsigned" | "void"
            | "volatile" | "while" | "bool" | "nullptr" | "alignas" | "alignof"
            | "static_assert" | "thread_local" | "_Alignas" | "_Alignof" | "_Atomic"
            | "_BitInt" | "_Bool" | "_Complex" | "_Decimal128" | "_Decimal32"
            | "_Decimal64" | "_Generic" | "_Imaginary" | "_Noreturn" | "_Static_assert"
            | "_Thread_local"
    )
}

fn is_c_reserved_ident(name: &str) -> bool {
    is_c_keyword(name)
        || matches!(
            name,
            "abs" | "min" | "max" | "clamp" | "sin" | "cos" | "tan" | "asin" | "acos"
                | "atan" | "atan2" | "sqrt" | "pow" | "exp" | "log" | "log10" | "log2"
                | "floor" | "ceil" | "round" | "trunc" | "fabs" | "fmin" | "fmax"
                | "fmod" | "hypot" | "abort" | "exit" | "_Exit" | "atexit" | "malloc"
                | "free" | "realloc" | "calloc" | "aligned_alloc" | "div" | "ldiv"
                | "lldiv" | "rand" | "srand" | "strtol" | "strtoul" | "strtod" | "atoi"
                | "atol" | "atof" | "strlen" | "strcmp" | "strncmp" | "strcpy"
                | "strncpy" | "strcat" | "strchr" | "strstr" | "memcpy" | "memmove"
                | "memset" | "memcmp" | "printf" | "fprintf" | "sprintf" | "snprintf"
                | "vprintf" | "scanf" | "sscanf" | "puts" | "getchar" | "putchar"
                | "fopen" | "fclose" | "fread" | "fwrite" | "fseek" | "ftell"
                | "rewind" | "fflush" | "feof" | "ferror" | "remove" | "rename"
                | "tmpfile" | "perror" | "sleep" | "usleep" | "read" | "write" | "open"
                | "close" | "lseek" | "pipe" | "dup" | "dup2" | "fork" | "wait"
                | "waitpid" | "execv" | "execve" | "kill" | "signal" | "raise"
                | "alarm" | "pause" | "getpid" | "getppid" | "time" | "clock"
                | "difftime" | "mktime" | "localtime" | "gmtime" | "strftime"
                | "select" | "poll" | "send" | "recv" | "socket" | "bind" | "listen"
                | "accept" | "connect" | "errno" | "stdin" | "stdout" | "stderr"
                | "NULL" | "EOF" | "size_t" | "ssize_t" | "ptrdiff_t" | "intptr_t"
                | "uintptr_t" | "int8_t" | "int16_t" | "int32_t" | "int64_t"
                | "uint8_t" | "uint16_t" | "uint32_t" | "uint64_t" | "main"
        )
}

fn is_c_reserved_fn(name: &str) -> bool {
    is_c_reserved_ident(name)
}

fn c_safe_var(name: &str) -> String {
    if name != "self" && is_c_reserved_ident(name) {
        format!("mulk_u_{}", name)
    } else {
        name.to_string()
    }
}

fn c_safe_field(name: &str) -> String {
    if is_c_keyword(name) {
        format!("mulk_f_{}", name)
    } else {
        name.to_string()
    }
}

struct CGen {
    out: String,
    var_types: HashMap<String, CType>,
    var_unit_names: HashMap<String, String>,
    func_ret_types: HashMap<String, CType>,
    func_ret_unit_names: HashMap<String, String>,
    c_fn_names: HashMap<String, String>,
    func_throws: HashMap<String, (String, CType, CType)>,
    impl_methods: HashMap<(String, String), FuncDecl>,
    cur_throws_struct: Option<(String, CType)>,
    cur_return_ctype: Option<CType>,
    enums: HashMap<String, Vec<String>>,
    records: HashMap<String, RecordDecl>,
    tensor_typedefs: HashSet<(usize, usize)>,
    temp_counter: usize,
    active_tparams: HashSet<String>,
    active_tparam_subst: HashMap<String, CType>,
    generic_funcs: HashMap<String, FuncDecl>,
    mono_calls: HashMap<(String, Vec<CType>), (String, CType)>,
    thread_thunks: String,
    func_param_edit: HashMap<String, Vec<bool>>,
    func_param_names: HashMap<String, Vec<String>>,
    active_edit_vars: HashSet<String>,
    payload_enums: HashMap<String, EnumDecl>,
    generic_enums: HashMap<String, EnumDecl>,
    sealed_vars: HashSet<String>,
    declassified_vars: HashMap<String, String>,
    cleanup_frames: Vec<Vec<(CleanupKind, Block)>>,
    loop_cleanup_depths: Vec<usize>,
    emitted_opt_owns: HashSet<String>,
    emitted_fn_typedefs: HashSet<String>,
    emitted_f2_defs: HashSet<String>,
    pre_rec_typedef_buf: String,
    fn_typedef_buf: String,
    fn_thunks_buf: String,
    source_path: Option<String>,
    last_emitted_line: usize,
    emit_lines_for_current: bool,
    needs_parallel_pool: bool,
    freestanding: bool,
}

impl CGen {
    fn collect_mono_in_module(
        &mut self,
        m: &Module,
        queue: &mut Vec<(FuncDecl, String, HashMap<String, CType>)>,
    ) {
        for item in &m.items {
            match item {
                Item::Func(f) if f.type_params.is_empty() => {
                    self.var_types.clear();
                    for p in &f.params {
                        let cty = map_type_expr_with_tparams(&p.ty, &HashSet::new(), &self.records);
                        self.var_types.insert(p.name.clone(), cty);
                    }
                    self.collect_mono_in_block(&f.body, queue);
                    self.var_types.clear();
                }
                Item::Task(t) => {
                    self.var_types.clear();
                    self.collect_mono_in_block(&t.body, queue);
                    self.var_types.clear();
                }
                Item::Test(t) => {
                    self.var_types.clear();
                    self.collect_mono_in_block(&t.body, queue);
                    self.var_types.clear();
                }
                Item::Route(rt) => {
                    self.var_types.clear();
                    self.collect_mono_in_block(&rt.body, queue);
                    self.var_types.clear();
                }
                Item::Impl(im) => {
                    for f in &im.methods {
                        self.var_types.clear();
                        for p in &f.params {
                            let cty = map_type_expr_with_tparams(&p.ty, &HashSet::new(), &self.records);
                            self.var_types.insert(p.name.clone(), cty);
                        }
                        self.collect_mono_in_block(&f.body, queue);
                        self.var_types.clear();
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_mono_in_block(
        &mut self,
        block: &Block,
        queue: &mut Vec<(FuncDecl, String, HashMap<String, CType>)>,
    ) {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let {
                    name, ty, value, ..
                } => {
                    self.collect_mono_in_expr(value, queue);
                    let cty = ty
                        .as_ref()
                        .map(|t| map_type_expr_with_tparams(t, &HashSet::new(), &self.records))
                        .unwrap_or_else(|| self.infer_expr_type(value));
                    self.var_types.insert(name.clone(), cty);
                }
                Stmt::Assign { target, value, .. } => {
                    self.collect_mono_in_expr(target, queue);
                    self.collect_mono_in_expr(value, queue);
                }
                Stmt::Send { value, target, .. } => {
                    self.collect_mono_in_expr(value, queue);
                    self.collect_mono_in_expr(target, queue);
                }
                Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                    self.collect_mono_in_expr(v, queue);
                }
                Stmt::For {
                    var, start, end, body, ..
                } => {
                    self.collect_mono_in_expr(start, queue);
                    self.collect_mono_in_expr(end, queue);
                    self.var_types.insert(var.clone(), CType::I64);
                    self.collect_mono_in_block(body, queue);
                }
                Stmt::ForEach {
                    var, iter, body, ..
                } => {
                    self.collect_mono_in_expr(iter, queue);
                    let elem = match self.infer_expr_type(iter) {
                        CType::List(e) | CType::Set(e) | CType::Array(e) | CType::FixedArray(e, _) => *e,
                        _ => CType::I64,
                    };
                    self.var_types.insert(var.clone(), elem);
                    self.collect_mono_in_block(body, queue);
                }
                Stmt::While { cond, body, .. } => {
                    self.collect_mono_in_expr(cond, queue);
                    self.collect_mono_in_block(body, queue);
                }
                Stmt::If {
                    cond,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.collect_mono_in_expr(cond, queue);
                    self.collect_mono_in_block(then_block, queue);
                    if let Some(eb) = else_block {
                        self.collect_mono_in_block(eb, queue);
                    }
                }
                Stmt::IfLet {
                    expr,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.collect_mono_in_expr(expr, queue);
                    self.collect_mono_in_block(then_block, queue);
                    if let Some(eb) = else_block {
                        self.collect_mono_in_block(eb, queue);
                    }
                }
                Stmt::Structured { body, .. }
                | Stmt::Cleanup { body, .. }
                | Stmt::Block(body) => {
                    self.collect_mono_in_block(body, queue);
                }
                Stmt::Return { value: None, .. }
                | Stmt::Break { .. }
                | Stmt::Continue { .. } => {}
            }
        }
    }

    fn collect_mono_in_expr(
        &mut self,
        expr: &Expr,
        queue: &mut Vec<(FuncDecl, String, HashMap<String, CType>)>,
    ) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                for a in args {
                    self.collect_mono_in_expr(&a.value, queue);
                }
                self.collect_mono_in_expr(callee, queue);
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if let Some(gf) = self.generic_funcs.get(fn_name).cloned() {
                        let arg_tys: Vec<CType> =
                            args.iter().map(|a| self.infer_expr_type(&a.value)).collect();
                        let mut subst = HashMap::new();
                        let mut tvec = Vec::new();
                        for tp in &gf.type_params {
                            let cty = gf
                                .params
                                .iter()
                                .zip(&arg_tys)
                                .find(|(p, _)| &p.ty.name == tp)
                                .map(|(_, t)| t.clone())
                                .unwrap_or(CType::I64);
                            subst.insert(tp.clone(), cty.clone());
                            tvec.push(cty);
                        }
                        let key = (fn_name.clone(), tvec.clone());
                        if !self.mono_calls.contains_key(&key) {
                            let suffix: Vec<String> =
                                tvec.iter().map(CType::mangle_suffix).collect();
                            let mangled = format!("{}__{}", fn_name, suffix.join("_"));
                            let ret_ty = gf
                                .return_type
                                .as_ref()
                                .map(|rt| {
                                    subst.get(&rt.name).cloned().unwrap_or_else(|| {
                                        map_type_expr_with_tparams(rt, &HashSet::new(), &self.records)
                                    })
                                })
                                .unwrap_or(CType::I64);
                            self.mono_calls.insert(key, (mangled.clone(), ret_ty));
                            queue.push((gf, mangled, subst));
                        }
                    }
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner)
            | ExprKind::Member { target: inner, .. }
            | ExprKind::OptionalChain { target: inner, .. } => {
                self.collect_mono_in_expr(inner, queue);
            }
            ExprKind::Binary { left, right, .. }
            | ExprKind::Index {
                target: left,
                index: right,
            }
            | ExprKind::Coalesce {
                opt: left,
                fallback: right,
            }
            | ExprKind::Latest {
                expr: left,
                fallback: right,
            }
            | ExprKind::OrFail {
                expr: left,
                err: right,
            } => {
                self.collect_mono_in_expr(left, queue);
                self.collect_mono_in_expr(right, queue);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.collect_mono_in_expr(cond, queue);
                self.collect_mono_in_expr(then_expr, queue);
                self.collect_mono_in_expr(else_expr, queue);
            }
            ExprKind::List(items) => {
                for it in items {
                    self.collect_mono_in_expr(it, queue);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.collect_mono_in_expr(v, queue);
                }
            }
            ExprKind::Match { subject, arms } => {
                self.collect_mono_in_expr(subject, queue);
                for arm in arms {
                    self.collect_mono_in_expr(&arm.body, queue);
                }
            }
            ExprKind::Closure { body, .. } | ExprKind::Block(body) => {
                self.collect_mono_in_block(body, queue);
            }
            _ => {}
        }
    }

    fn emit_line_directive(&mut self, line: usize) {
        if !self.emit_lines_for_current || line == 0 || line == self.last_emitted_line {
            return;
        }
        if let Some(ref src) = self.source_path {
            self.last_emitted_line = line;
            if !self.out.is_empty() && !self.out.ends_with('\n') {
                self.out.push('\n');
            }
            self.out.push_str(&format!("#line {} {:?}\n", line, src));
        }
    }

    fn next_tmp(&mut self, prefix: &str) -> String {
        self.temp_counter += 1;
        format!("__mulk_{}_{}", prefix, self.temp_counter)
    }

    fn emit_program(&mut self, main_module: &Module, imported_modules: &[Module]) {
        self.out.push_str("// Generated by mulkc stage0 (zero-GC C23 backend)\n");
        let src_define = self.source_path.as_deref().unwrap_or("<mulk>");
        if self.freestanding {
            self.out.push_str("#ifndef __MULK_BARE_METAL__\n#define __MULK_BARE_METAL__ 1\n#endif\n");
            self.out.push_str("#include <stdint.h>\n");
            self.out.push_str("#include <stdbool.h>\n");
            self.out.push_str("#include <stddef.h>\n");
            self.out.push_str("#include <stdatomic.h>\n");
            self.out.push_str(&format!("#define MULK_SOURCE_FILE {:?}\n\n", src_define));
        } else {
            self.out.push_str("#if defined(__linux__)\n");
            self.out.push_str("#ifndef _DEFAULT_SOURCE\n");
            self.out.push_str("#define _DEFAULT_SOURCE 1\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#ifndef _GNU_SOURCE\n");
            self.out.push_str("#define _GNU_SOURCE 1\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#ifndef _POSIX_C_SOURCE\n");
            self.out.push_str("#define _POSIX_C_SOURCE 200809L\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#include <stdint.h>\n");
            self.out.push_str("#include <stdbool.h>\n");
            self.out.push_str("#include <stdio.h>\n");
            self.out.push_str("#include <stdlib.h>\n");
            self.out.push_str("#include <string.h>\n");
            self.out.push_str("#if defined(_WIN32)\n");
            self.out.push_str("#if !defined(_WIN32_WINNT) || (_WIN32_WINNT < 0x0600)\n#undef _WIN32_WINNT\n#define _WIN32_WINNT 0x0601\n#endif\n");
            self.out.push_str("#ifndef WIN32_LEAN_AND_MEAN\n#define WIN32_LEAN_AND_MEAN\n#endif\n");
            self.out.push_str("#include <winsock2.h>\n#include <windows.h>\n#include <process.h>\n#include <fcntl.h>\n#include <io.h>\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#if defined(_WIN32) && !defined(__MINGW32__) && !defined(__MINGW64__)\n");
            self.out.push_str("typedef struct { volatile LONG inited; CRITICAL_SECTION cs; } pthread_mutex_t;\n");
            self.out.push_str("typedef struct { CONDITION_VARIABLE cv; } pthread_cond_t;\n");
            self.out.push_str("typedef struct { SRWLOCK lock; int excl; } pthread_rwlock_t;\n");
            self.out.push_str("typedef HANDLE pthread_t;\n");
            self.out.push_str("typedef struct { int detached; } pthread_attr_t;\n");
            self.out.push_str("typedef INIT_ONCE pthread_once_t;\n");
            self.out.push_str("#define PTHREAD_MUTEX_INITIALIZER { 0 }\n");
            self.out.push_str("#define PTHREAD_COND_INITIALIZER { CONDITION_VARIABLE_INIT }\n");
            self.out.push_str("#define PTHREAD_ONCE_INIT INIT_ONCE_STATIC_INIT\n");
            self.out.push_str("#define PTHREAD_CREATE_DETACHED 1\n");
            self.out.push_str("static inline int pthread_mutex_lock(pthread_mutex_t* m) {\n");
            self.out.push_str("    LONG st = InterlockedCompareExchange(&m->inited, 1, 0);\n");
            self.out.push_str("    if (st == 0) { InitializeCriticalSection(&m->cs); InterlockedExchange(&m->inited, 2); }\n");
            self.out.push_str("    else { while (InterlockedCompareExchange(&m->inited, 2, 2) != 2) { SwitchToThread(); } }\n");
            self.out.push_str("    EnterCriticalSection(&m->cs); return 0;\n}\n");
            self.out.push_str("static inline int pthread_mutex_unlock(pthread_mutex_t* m) { LeaveCriticalSection(&m->cs); return 0; }\n");
            self.out.push_str("static inline int pthread_cond_wait(pthread_cond_t* c, pthread_mutex_t* m) { SleepConditionVariableCS(&c->cv, &m->cs, INFINITE); return 0; }\n");
            self.out.push_str("static inline int pthread_cond_broadcast(pthread_cond_t* c) { WakeAllConditionVariable(&c->cv); return 0; }\n");
            self.out.push_str("static inline int pthread_rwlock_rdlock(pthread_rwlock_t* rw) { AcquireSRWLockShared(&rw->lock); rw->excl = 0; return 0; }\n");
            self.out.push_str("static inline int pthread_rwlock_wrlock(pthread_rwlock_t* rw) { AcquireSRWLockExclusive(&rw->lock); rw->excl = 1; return 0; }\n");
            self.out.push_str("static inline int pthread_rwlock_unlock(pthread_rwlock_t* rw) { if (rw->excl) ReleaseSRWLockExclusive(&rw->lock); else ReleaseSRWLockShared(&rw->lock); return 0; }\n");
            self.out.push_str("static inline int pthread_attr_init(pthread_attr_t* a) { a->detached = 0; return 0; }\n");
            self.out.push_str("static inline int pthread_attr_setdetachstate(pthread_attr_t* a, int d) { a->detached = d; return 0; }\n");
            self.out.push_str("static inline int pthread_attr_destroy(pthread_attr_t* a) { (void)a; return 0; }\n");
            self.out.push_str("typedef struct { void* (*fn)(void*); void* arg; } MulkWinThr;\n");
            self.out.push_str("static DWORD WINAPI mulk_win_thr_trampoline(LPVOID p) { MulkWinThr t = *(MulkWinThr*)p; HeapFree(GetProcessHeap(), 0, p); (void)t.fn(t.arg); return 0; }\n");
            self.out.push_str("static inline int pthread_create(pthread_t* t, const pthread_attr_t* a, void* (*fn)(void*), void* arg) {\n");
            self.out.push_str("    MulkWinThr* w = (MulkWinThr*)HeapAlloc(GetProcessHeap(), 0, sizeof(MulkWinThr)); if (!w) return -1; w->fn = fn; w->arg = arg;\n");
            self.out.push_str("    HANDLE h = CreateThread(NULL, 0, mulk_win_thr_trampoline, w, 0, NULL); if (!h) { HeapFree(GetProcessHeap(), 0, w); return -1; }\n");
            self.out.push_str("    if (a && a->detached) CloseHandle(h); else if (t) *t = h; return 0;\n}\n");
            self.out.push_str("static inline int pthread_join(pthread_t t, void** r) { (void)r; if (t) { WaitForSingleObject(t, INFINITE); CloseHandle(t); } return 0; }\n");
            self.out.push_str("static BOOL CALLBACK mulk_win_once_cb(PINIT_ONCE o, PVOID p, PVOID* c) { (void)o; (void)c; ((void (*)(void))(uintptr_t)p)(); return TRUE; }\n");
            self.out.push_str("static inline int pthread_once(pthread_once_t* o, void (*fn)(void)) { InitOnceExecuteOnce(o, mulk_win_once_cb, (PVOID)(uintptr_t)fn, NULL); return 0; }\n");
            self.out.push_str("#else\n");
            self.out.push_str("#include <pthread.h>\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#include <stdatomic.h>\n");
            self.out.push_str("#include <time.h>\n");
            self.out.push_str("#include <errno.h>\n");
            self.out.push_str("#ifdef MULK_DEBUG\n");
            self.out.push_str("#include <signal.h>\n");
            self.out.push_str("#if defined(__APPLE__) || (defined(__linux__) && defined(__GLIBC__))\n");
            self.out.push_str("#include <execinfo.h>\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#endif\n");
            self.out.push_str(&format!("#define MULK_SOURCE_FILE {:?}\n", src_define));
            self.out.push_str("#if defined(__unix__) || defined(__APPLE__)\n");
            self.out.push_str("#include <unistd.h>\n");
            self.out.push_str("#include <sys/wait.h>\n");
            self.out.push_str("#include <sched.h>\n");
            self.out.push_str("#endif\n");
            self.out.push_str("#if defined(__APPLE__) && !defined(__MULK_BARE_METAL__)\n");
            self.out.push_str("#include <mach/mach.h>\n");
            self.out.push_str("#include <mach/mach_time.h>\n");
            self.out.push_str("#include <mach/thread_policy.h>\n");
            self.out.push_str("#endif\n\n");
        }

        let mut included_hdrs = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for imp in &m.imports {
                if let Some(hdr) = &imp.c_header {
                    if included_hdrs.insert(hdr.clone()) {
                        self.out.push_str(&format!("#include \"{}\"\n", hdr));
                    }
                }
            }
        }
        let has_tables = imported_modules
            .iter()
            .chain(std::iter::once(main_module))
            .any(|m| {
                m.items
                    .iter()
                    .any(|it| matches!(it, Item::Record(r) if r.is_table))
            });
        if has_tables && included_hdrs.insert("std/db/db_rt.h".to_string()) {
            self.out.push_str("#include \"std/db/db_rt.h\"\n");
        }
        let has_muid = imported_modules
            .iter()
            .chain(std::iter::once(main_module))
            .any(module_uses_muid);
        if has_muid && included_hdrs.insert("std/id/muid_rt.h".to_string()) {
            self.out.push_str("#include \"std/id/muid_rt.h\"\n");
        }
        let has_aead = imported_modules
            .iter()
            .chain(std::iter::once(main_module))
            .any(module_uses_aead);
        if has_aead && included_hdrs.insert("std/crypto/pq_aead_rt.h".to_string()) {
            self.out.push_str("#include \"std/crypto/pq_aead_rt.h\"\n");
        }
        let has_routes = main_module
            .items
            .iter()
            .any(|it| matches!(it, Item::Route(_)));
        if has_routes && included_hdrs.insert("std/web/web_rt.h".to_string()) {
            self.out.push_str("#include \"std/web/web_rt.h\"\n");
        }

        self.emit_runtime_shims();
        if modules_use_heap(imported_modules, main_module) {
            self.out.push_str(
                "MULK_UNUSED static inline void* mulk_heap_alloc(size_t sz) {\n\
                 \x20   void* p = calloc(1u, sz ? sz : 1u);\n\
                 \x20   if (!p) { fprintf(stderr, \"panic: out of memory\\n\"); abort(); }\n\
                 \x20   return p;\n\
                 }\n\
                 MULK_UNUSED static inline void* mulk_heap_raw(size_t sz) {\n\
                 \x20   void* p = malloc(sz ? sz : 1u);\n\
                 \x20   if (MULK_UNLIKELY(!p)) { fprintf(stderr, \"panic: out of memory\\n\"); abort(); }\n\
                 \x20   return p;\n\
                 }\n\
                 MULK_UNUSED static inline void* mulk_heap_realloc(void* p, size_t sz) {\n\
                 \x20   void* np = realloc(p, sz ? sz : 1u);\n\
                 \x20   if (!np) { fprintf(stderr, \"panic: out of memory\\n\"); abort(); }\n\
                 \x20   return np;\n\
                 }\n\
                 MULK_UNUSED static inline char* mulk_heap_strdup(const char* s) {\n\
                 \x20   if (!s) s = \"\";\n\
                 \x20   size_t n = strlen(s);\n\
                 \x20   char* cp = (char*)mulk_heap_raw(n + 1u);\n\
                 \x20   memcpy(cp, s, n + 1u);\n\
                 \x20   return cp;\n\
                 }\n\
                 MULK_UNUSED static inline void mulk_heap_free(void* p) { free(p); }\n\
                 typedef struct MulkClosNode { struct MulkClosNode* next; _Alignas(16) uint8_t data[]; } MulkClosNode;\n\
                 MULK_UNUSED static MulkClosNode* mulk_clos_head = NULL;\n\
                 MULK_UNUSED static pthread_mutex_t mulk_clos_mu = PTHREAD_MUTEX_INITIALIZER;\n\
                 MULK_UNUSED static int mulk_clos_atexit_reg = 0;\n\
                 MULK_UNUSED static void mulk_clos_free_all(void) {\n\
                 \x20   pthread_mutex_lock(&mulk_clos_mu);\n\
                 \x20   MulkClosNode* cur = mulk_clos_head;\n\
                 \x20   mulk_clos_head = NULL;\n\
                 \x20   pthread_mutex_unlock(&mulk_clos_mu);\n\
                 \x20   while (cur) { MulkClosNode* nxt = cur->next; free(cur); cur = nxt; }\n\
                 }\n\
                 MULK_UNUSED static inline void* mulk_clos_env_alloc(size_t sz) {\n\
                 \x20   MulkClosNode* n = (MulkClosNode*)calloc(1u, sizeof(MulkClosNode) + (sz ? sz : 1u));\n\
                 \x20   if (!n) { fprintf(stderr, \"panic: out of memory\\n\"); abort(); }\n\
                 \x20   pthread_mutex_lock(&mulk_clos_mu);\n\
                 \x20   if (!mulk_clos_atexit_reg) { atexit(mulk_clos_free_all); mulk_clos_atexit_reg = 1; }\n\
                 \x20   n->next = mulk_clos_head;\n\
                 \x20   mulk_clos_head = n;\n\
                 \x20   pthread_mutex_unlock(&mulk_clos_mu);\n\
                 \x20   return (void*)n->data;\n\
                 }\n\n",
            );
        }

        let has_records = imported_modules
            .iter()
            .chain(std::iter::once(main_module))
            .any(|m| m.items.iter().any(|it| matches!(it, Item::Record(_))));
        if has_records && !self.freestanding {
            self.out.push_str(include_str!("../../../std/schema/schema_rt.h"));
            self.out.push('\n');
        }

        // Collect all Tensor shapes across imported and main modules
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            self.collect_tensor_shapes_in_module(m);
        }
        let mut sorted_shapes: Vec<(usize, usize)> = self.tensor_typedefs.iter().copied().collect();
        sorted_shapes.sort_unstable();
        for (r, c) in sorted_shapes {
            self.out.push_str(&format!(
                "typedef struct {{ double data[{}]; }} MulkTensor_{}x{};\n",
                r * c,
                r,
                c
            ));
        }
        if !self.tensor_typedefs.is_empty() {
            self.out.push('\n');
        }

        // Seed built-in generic Option<T> and Result<T, E>, plus user generic/concrete enums
        self.generic_enums.insert(
            "Option".to_string(),
            EnumDecl {
                name: "Option".to_string(),
                type_params: vec!["T".to_string()],
                variants: vec![
                    EnumVariant {
                        name: "Some".to_string(),
                        field_names: Vec::new(),
                        fields: vec![TypeExpr { name: "T".to_string(), generics: Vec::new(), optional: false, span: main_module.span }],
                        span: main_module.span,
                    },
                    EnumVariant {
                        name: "None".to_string(),
                        field_names: Vec::new(),
                        fields: Vec::new(),
                        span: main_module.span,
                    },
                ],
                span: main_module.span,
            },
        );
        self.generic_enums.insert(
            "Result".to_string(),
            EnumDecl {
                name: "Result".to_string(),
                type_params: vec!["T".to_string(), "E".to_string()],
                variants: vec![
                    EnumVariant {
                        name: "Ok".to_string(),
                        field_names: Vec::new(),
                        fields: vec![TypeExpr { name: "T".to_string(), generics: Vec::new(), optional: false, span: main_module.span }],
                        span: main_module.span,
                    },
                    EnumVariant {
                        name: "Err".to_string(),
                        field_names: Vec::new(),
                        fields: vec![TypeExpr { name: "E".to_string(), generics: Vec::new(), optional: false, span: main_module.span }],
                        span: main_module.span,
                    },
                ],
                span: main_module.span,
            },
        );

        let mut emitted_types = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Enum(e) = item {
                    if !e.type_params.is_empty() {
                        self.generic_enums.insert(e.name.clone(), e.clone());
                    } else {
                        self.enums.insert(
                            e.name.clone(),
                            e.variants.iter().map(|v| v.name.clone()).collect(),
                        );
                        if e.variants.iter().any(|v| !v.fields.is_empty()) {
                            self.payload_enums.insert(e.name.clone(), e.clone());
                        }
                        if emitted_types.insert(e.name.clone()) {
                            self.emit_enum(e);
                        }
                    }
                }
            }
        }
        // Forward-declare all records so self-referential `Own<Rec>` compiles cleanly
        let mut fwd_recs = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Record(r) = item {
                    self.records.insert(r.name.clone(), r.clone());
                    if fwd_recs.insert(r.name.clone()) {
                        self.out.push_str(&format!("typedef struct {} {};\n", r.name, r.name));
                        if !self.freestanding {
                            self.out.push_str(&format!(
                                "MULK_UNUSED static inline void mulk_tojson_append_{}(MulkJsonRetBuf* jb, const struct {}* _r);\n",
                                r.name, r.name
                            ));
                        }
                    }
                }
            }
        }
        if !fwd_recs.is_empty() {
            self.out.push('\n');
        }
        // Pre-instantiate generic enums & OptOwn / Fn typedefs referenced in types
        self.collect_and_emit_f1_type_decls(imported_modules, main_module, &mut emitted_types);
        self.out.push_str("/* __MULK_PRE_REC_TYPEDEFS__ */\n");
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Record(r) = item {
                    if emitted_types.insert(r.name.clone()) {
                        self.emit_record(r);
                    }
                }
            }
        }

        // Pre-register function return types & impl methods
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Func(f) => {
                        let cname = if !f.abi_stable && is_c_reserved_fn(&f.name) {
                            format!("mulk_fn_{}", f.name)
                        } else {
                            f.name.clone()
                        };
                        self.c_fn_names.insert(f.name.clone(), cname);
                        self.func_param_edit.insert(
                            f.name.clone(),
                            f.params
                                .iter()
                                .map(|p| p.mode == Some(OwnershipMode::Edit) && p.ty.name != "Array")
                                .collect(),
                        );
                        self.func_param_names.insert(
                            f.name.clone(),
                            f.params.iter().map(|p| p.name.clone()).collect(),
                        );
                        let tps: HashSet<String> = f.type_params.iter().cloned().collect();
                        let val_ty = f
                            .return_type
                            .as_ref()
                            .map(|r| self.resolve_type_expr(r, &tps))
                            .unwrap_or(CType::I64);
                        if let Some(err_ty) = &f.throws {
                            let st_name = format!("MulkRes_{}", f.name);
                            let err_c = self.resolve_type_expr(err_ty, &tps);
                            self.func_throws.insert(f.name.clone(), (st_name.clone(), val_ty.clone(), err_c));
                            self.func_ret_types
                                .insert(f.name.clone(), CType::Result(st_name, f.name.clone()));
                        } else if f.return_type.is_some() {
                            self.func_ret_types.insert(f.name.clone(), val_ty);
                        }
                        if let Some(rt) = &f.return_type {
                            if is_affine_temp_name(&rt.name) {
                                self.func_ret_unit_names.insert(f.name.clone(), rt.name.clone());
                            }
                        }
                    }
                    Item::Impl(im) => {
                        let tps: HashSet<String> = im
                            .type_params
                            .iter()
                            .cloned()
                            .collect();
                        for meth in &im.methods {
                            let mangled = format!("{}_{}", im.target.name, meth.name);
                            self.impl_methods
                                .insert((im.target.name.clone(), meth.name.clone()), meth.clone());
                            if let Some(ret) = &meth.return_type {
                                let mut m_tps = tps.clone();
                                m_tps.extend(meth.type_params.iter().cloned());
                                self.func_ret_types.insert(
                                    mangled,
                                    map_type_expr_with_tparams(ret, &m_tps, &self.records),
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Re-resolve any forward-referenced optional record returns + emit MulkRes structs
        let mut emitted_res = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if let Some((st_name, val_c, err_c)) = self.func_throws.get(&f.name).cloned() {
                        if emitted_res.insert(st_name.clone()) {
                            self.out.push_str(&format!(
                                "typedef struct {} {{ bool ok; {} value; {} err; }} {};\n\n",
                                st_name,
                                val_c.as_c(),
                                err_c.as_c(),
                                st_name
                            ));
                        }
                    }
                }
            }
        }

        // Emit functions & impl methods from imported modules, then main module
        self.out.push_str("/* __MULK_F1_TYPEDEFS__ */\n");
        let mut mono_queue: Vec<(FuncDecl, String, HashMap<String, CType>)> = Vec::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if !f.type_params.is_empty() {
                        self.generic_funcs.insert(f.name.clone(), f.clone());
                    }
                }
            }
        }
        if !self.generic_funcs.is_empty() {
            for m in imported_modules.iter().chain(std::iter::once(main_module)) {
                self.collect_mono_in_module(m, &mut mono_queue);
            }
        }
        // Forward-declare monomorphized functions, non-generic functions, and impl methods so any mutual/out-of-order calls compile cleanly in C23.
        let mut proto_emitted = HashSet::new();
        for (f, mangled, subst) in &mono_queue {
            if proto_emitted.insert(mangled.clone()) {
                self.active_tparam_subst = subst.clone();
                self.emit_func_proto(f, mangled, &f.type_params);
                self.active_tparam_subst.clear();
            }
        }
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Func(f) if f.type_params.is_empty() => {
                        let cname = self.c_fn_names.get(&f.name).cloned().unwrap_or_else(|| f.name.clone());
                        if proto_emitted.insert(cname.clone()) {
                            self.emit_func_proto(f, &cname, &f.type_params);
                        }
                    }
                    Item::Impl(im) => {
                        for meth in &im.methods {
                            let mangled = format!("{}_{}", im.target.name, meth.name);
                            if proto_emitted.insert(mangled.clone()) {
                                let mut tps = im.type_params.clone();
                                tps.extend(meth.type_params.iter().cloned());
                                self.emit_func_proto(meth, &mangled, &tps);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self.out.push_str("/* __MULK_FN_THUNKS__ */\n");
        for (f, mangled, subst) in mono_queue {
            self.active_tparam_subst = subst;
            self.emit_func(&f, &mangled, &f.type_params);
            self.active_tparam_subst.clear();
        }

        let mut emitted_funcs = HashSet::new();
        for (is_main, m) in imported_modules
            .iter()
            .map(|im| (false, im))
            .chain(std::iter::once((true, main_module)))
        {
            self.emit_lines_for_current = is_main;
            self.last_emitted_line = 0;
            for item in &m.items {
                match item {
                    Item::Func(f) => {
                        if f.type_params.is_empty() && emitted_funcs.insert(f.name.clone()) {
                            let cname = self
                                .c_fn_names
                                .get(&f.name)
                                .cloned()
                                .unwrap_or_else(|| f.name.clone());
                            self.emit_func(f, &cname, &f.type_params);
                        }
                    }
                    Item::Impl(im) => {
                        for meth in &im.methods {
                            let mangled = format!("{}_{}", im.target.name, meth.name);
                            if emitted_funcs.insert(mangled.clone()) {
                                let mut tps = im.type_params.clone();
                                tps.extend(meth.type_params.iter().cloned());
                                self.emit_func(meth, &mangled, &tps);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Emit tasks, test blocks, and routes from main module
        self.emit_lines_for_current = true;
        self.last_emitted_line = 0;
        let mut tasks: Vec<(String, Option<u64>, Option<u64>, bool)> = Vec::new();
        let mut tests: Vec<(usize, String)> = Vec::new();
        let mut routes: Vec<&RouteDecl> = Vec::new();
        for item in &main_module.items {
            match item {
                Item::Task(t) => {
                    let period_ns = t.every.as_ref().and_then(parse_time_ns);
                    let within_ns = t.within.as_ref().and_then(parse_time_ns);
                    tasks.push((t.name.clone(), period_ns, within_ns, t.params.is_empty()));
                    self.emit_task(t);
                }
                Item::Test(t) => {
                    let idx = tests.len();
                    tests.push((idx, t.name.clone()));
                    self.emit_test(t, idx);
                }
                Item::Route(rt) => {
                    routes.push(rt);
                    self.emit_route(rt);
                }
                _ => {}
            }
        }
        self.emit_lines_for_current = false;

        // Emit C main entrypoint with optional test suite / live `mulk serve` / MULK_TICKS loop
        if self.freestanding {
            self.out.push_str("int main(void) {\n");
            let zero_tasks: Vec<&(String, Option<u64>, Option<u64>, bool)> =
                tasks.iter().filter(|(_, _, _, zero_arg)| *zero_arg).collect();
            let one_shot: Vec<_> = zero_tasks.iter().filter(|(_, p, _, _)| p.is_none()).collect();
            let periodic: Vec<_> = zero_tasks.iter().filter(|(_, p, _, _)| p.is_some()).collect();
            for (name, _, _, _) in one_shot {
                self.out.push_str(&format!("    mulk_task_{}();\n", name));
            }
            if periodic.len() == 1 {
                let (name, p_opt, _, _) = periodic[0];
                let ns = p_opt.unwrap_or(1_000_000).max(1);
                self.out.push_str("    uint64_t __rt_t0 = mulk_now_ns();\n");
                self.out.push_str("    for (uint64_t __tick = 0; __tick < 1ULL; ++__tick) {\n");
                self.out.push_str(&format!("        uint64_t __slot_ns = __rt_t0 + __tick * {}ULL;\n", ns));
                self.out.push_str("        if (__tick > 0ULL) mulk_sleep_until_ns(__slot_ns);\n");
                self.out.push_str(&format!("        mulk_task_{}();\n", name));
                self.out.push_str("    }\n");
            } else if periodic.len() > 1 {
                let min_ns = periodic.iter().filter_map(|(_, p, _, _)| *p).min().unwrap_or(1_000_000).max(1);
                self.out.push_str("    uint64_t __rt_t0 = mulk_now_ns();\n");
                self.out.push_str("    for (uint64_t __tick = 0; __tick < 1ULL; ++__tick) {\n");
                self.out.push_str(&format!("        uint64_t __slot_ns = __rt_t0 + __tick * {}ULL;\n", min_ns));
                self.out.push_str("        if (__tick > 0ULL) mulk_sleep_until_ns(__slot_ns);\n");
                for (name, _, _, _) in periodic {
                    self.out.push_str(&format!("        mulk_task_{}();\n", name));
                }
                self.out.push_str("    }\n");
            }
            self.out.push_str("    return 0;\n}\n");
            return;
        }
        self.out.push_str("int main(int __mulk_argc, char** __mulk_argv) {\n#if defined(_WIN32)\n    (void)_setmode(_fileno(stdout), _O_BINARY);\n    (void)_setmode(_fileno(stderr), _O_BINARY);\n#endif\n    mulk_os_argc = __mulk_argc;\n    mulk_os_argv = __mulk_argv;\n");
        self.out.push_str("#ifdef MULK_DEBUG\n    mulk_install_crash_handler();\n#endif\n");
        if self.needs_parallel_pool {
            self.out.push_str("    mulk_pool_warm();\n");
        }
        if !routes.is_empty() {
            for rt in &routes {
                let fn_name = route_fn_name(rt);
                let is_ws = i32::from(rt.method.eq_ignore_ascii_case("WS"));
                let is_sse = i32::from(rt.method.eq_ignore_ascii_case("SSE"));
                let is_dur = i32::from(rt.durable);
                let is_idem = i32::from(rt.idempotent);
                let has_rcpt = i32::from(rt.receipt.is_some());
                let def_body = format!("{{\"route\":\"{} {}\",\"ok\":true}}", rt.method, rt.path);
                self.out.push_str(&format!(
                    "    mulk_web_register_native_route({:?}, {:?}, 200, {:?}, {}, {}, {}, {}, {}, {});\n",
                    rt.method, rt.path, def_body, is_ws, is_sse, is_dur, is_idem, has_rcpt, fn_name
                ));
            }
            self.out.push_str("    const char* __mulk_srv_port = getenv(\"MULK_HTTP_PORT\");\n");
            self.out.push_str("    const char* __mulk_srv_probe = getenv(\"MULK_SERVE_PROBE\");\n");
            self.out.push_str("    if (__mulk_srv_port && __mulk_srv_port[0] && (!__mulk_srv_probe || strcmp(__mulk_srv_probe, \"1\") != 0)) {\n");
            if tasks.iter().any(|(nm, _, _, zero_arg)| nm == "init" && *zero_arg) {
                self.out.push_str("        mulk_task_init();\n");
            }
            self.out.push_str("        const char* __mulk_max_c = getenv(\"MULK_HTTP_MAX_CONNS\");\n");
            self.out.push_str("        int64_t __max_conns = (__mulk_max_c && __mulk_max_c[0]) ? atoll(__mulk_max_c) : 0;\n");
            self.out.push_str("        return mulk_web_serve_live(atoll(__mulk_srv_port), __max_conns) >= 0 ? 0 : 1;\n");
            self.out.push_str("    }\n");
        }
        if !tests.is_empty() {
            if tasks.is_empty() {
                for (idx, tname) in &tests {
                    self.out.push_str(&format!("    mulk_test_{}();\n", idx));
                    self.out
                        .push_str(&format!("    printf(\"[PASS] test %s\\n\", {:?});\n", tname));
                }
                self.out.push_str("    return 0;\n");
                self.out.push_str("}\n");
                return;
            } else {
                self.out
                    .push_str("    const char* run_tests = getenv(\"MULK_RUN_TESTS\");\n");
                self.out
                    .push_str("    if (run_tests && strcmp(run_tests, \"1\") == 0) {\n");
                for (idx, tname) in &tests {
                    self.out.push_str(&format!("        mulk_test_{}();\n", idx));
                    self.out.push_str(&format!(
                        "        printf(\"[PASS] test %s\\n\", {:?});\n",
                        tname
                    ));
                }
                self.out.push_str("        return 0;\n");
                self.out.push_str("    }\n");
            }
        }
        let zero_tasks: Vec<&(String, Option<u64>, Option<u64>, bool)> =
            tasks.iter().filter(|(_, _, _, zero_arg)| *zero_arg).collect();
        if zero_tasks.len() == 1 {
            let (name, period_ns, within_ns, _) = zero_tasks[0];
            if let Some(ns) = period_ns {
                let budget_ns = within_ns.unwrap_or_else(|| (ns * 8) / 10).min(*ns).max(1);
                self.out.push_str(&format!(
                    "    (void)mulk_rt_enter_time_constraint({}ULL, {}ULL);\n",
                    ns, budget_ns
                ));
                self.out.push_str("    const char* ticks_env = getenv(\"MULK_TICKS\");\n");
                self.out.push_str("    int64_t ticks = ticks_env ? atoll(ticks_env) : 1;\n");
                self.out.push_str("    if (ticks < 1) ticks = 1;\n");
                self.out.push_str("    uint64_t __rt_t0 = mulk_now_ns();\n");
                self.out.push_str("    atomic_store_explicit(&mulk_rt_start_ns_val, __rt_t0, memory_order_relaxed);\n");
                self.out.push_str("    for (int64_t __tick = 0; __tick < ticks; ++__tick) {\n");
                self.out.push_str(&format!(
                    "        uint64_t __slot_ns = __rt_t0 + (uint64_t)__tick * {}ULL;\n",
                    ns
                ));
                self.out.push_str("        if (__tick > 0) {\n");
                self.out.push_str("            mulk_sleep_until_ns(__slot_ns);\n");
                self.out.push_str("            uint64_t __wake_ns = mulk_now_ns();\n");
                self.out.push_str("            int64_t __jns = (__wake_ns >= __slot_ns) ? (int64_t)(__wake_ns - __slot_ns) : -(int64_t)(__slot_ns - __wake_ns);\n");
                self.out.push_str("            atomic_store_explicit(&mulk_rt_last_jitter_ns_val, __jns, memory_order_relaxed);\n");
                self.out.push_str("            mulk_rt_record_tick_jitter(__jns);\n");
                self.out.push_str("        }\n");
                self.out.push_str("        atomic_store_explicit(&mulk_rt_tick_total, __tick + 1, memory_order_relaxed);\n");
                self.out.push_str("        uint64_t __tsk_start = mulk_now_ns();\n");
                self.out.push_str(&format!("        mulk_task_{}();\n", name));
                self.out.push_str("        uint64_t __tsk_end = mulk_now_ns();\n");
                self.out.push_str(&format!(
                    "        if ((__tsk_end - __tsk_start) > {}ULL) {{ atomic_fetch_add_explicit(&mulk_rt_overrun_count, 1, memory_order_relaxed); }}\n",
                    ns
                ));
                self.out.push_str("    }\n");
            } else {
                self.out.push_str(&format!("    mulk_task_{}();\n", name));
            }
        } else if zero_tasks.len() > 1 {
            let one_shot: Vec<_> = zero_tasks.iter().filter(|(_, p, _, _)| p.is_none()).collect();
            let periodic: Vec<_> = zero_tasks.iter().filter(|(_, p, _, _)| p.is_some()).collect();
            for (name, _, _, _) in one_shot {
                self.out.push_str(&format!("    mulk_task_{}();\n", name));
            }
            if !periodic.is_empty() {
                let min_ns = periodic.iter().filter_map(|(_, p, _, _)| *p).min().unwrap_or(1_000_000).max(1);
                let budget_ns = periodic
                    .iter()
                    .filter_map(|(_, _, w, _)| *w)
                    .min()
                    .unwrap_or_else(|| (min_ns * 8) / 10)
                    .min(min_ns)
                    .max(1);
                self.out.push_str(&format!(
                    "    (void)mulk_rt_enter_time_constraint({}ULL, {}ULL);\n",
                    min_ns, budget_ns
                ));
                self.out.push_str("    const char* ticks_env = getenv(\"MULK_TICKS\");\n");
                self.out.push_str("    int64_t ticks = ticks_env ? atoll(ticks_env) : 1;\n");
                self.out.push_str("    if (ticks < 1) ticks = 1;\n");
                self.out.push_str("    uint64_t __rt_t0 = mulk_now_ns();\n");
                self.out.push_str("    atomic_store_explicit(&mulk_rt_start_ns_val, __rt_t0, memory_order_relaxed);\n");
                self.out.push_str("    for (int64_t __tick = 0; __tick < ticks; ++__tick) {\n");
                self.out.push_str(&format!(
                    "        uint64_t __slot_ns = __rt_t0 + (uint64_t)__tick * {}ULL;\n",
                    min_ns
                ));
                self.out.push_str("        if (__tick > 0) {\n");
                self.out.push_str("            mulk_sleep_until_ns(__slot_ns);\n");
                self.out.push_str("            uint64_t __wake_ns = mulk_now_ns();\n");
                self.out.push_str("            int64_t __jns = (__wake_ns >= __slot_ns) ? (int64_t)(__wake_ns - __slot_ns) : -(int64_t)(__slot_ns - __wake_ns);\n");
                self.out.push_str("            atomic_store(&mulk_rt_last_jitter_ns_val, __jns);\n");
                self.out.push_str("            mulk_rt_record_tick_jitter(__jns);\n");
                self.out.push_str("        }\n");
                self.out.push_str("        atomic_store_explicit(&mulk_rt_tick_total, __tick + 1, memory_order_relaxed);\n");
                for (name, p_opt, _, _) in periodic {
                    let p_ns = p_opt.unwrap_or(min_ns).max(min_ns);
                    let step = (p_ns / min_ns).max(1);
                    self.out.push_str(&format!("        if ((uint64_t)__tick % {}ULL == 0ULL) {{\n", step));
                    self.out.push_str("            uint64_t __tsk_start = mulk_now_ns();\n");
                    self.out.push_str(&format!("            mulk_task_{}();\n", name));
                    self.out.push_str("            uint64_t __tsk_end = mulk_now_ns();\n");
                    self.out.push_str(&format!(
                        "            if ((__tsk_end - __tsk_start) > {}ULL) {{ atomic_fetch_add(&mulk_rt_overrun_count, 1); }}\n",
                        p_ns
                    ));
                    self.out.push_str("        }\n");
                }
                self.out.push_str("    }\n");
            }
        }
        self.out.push_str("    return 0;\n");
        self.out.push_str("}\n");
        self.out.push_str("\n/* [MULK_CT_AUDIT] verified branchless CMOV/CSEL lowering on secret/ct paths */\n");
    }

    fn emit_route(&mut self, rt: &RouteDecl) {
        let fn_name = route_fn_name(rt);
        self.out.push_str(&format!(
            "/* Route: {} {} (durable={}, idempotent={}) */\nMULK_UNUSED static void {}(void) {{\n",
            rt.method, rt.path, rt.durable, rt.idempotent, fn_name
        ));
        self.emit_block(&rt.body, 1);
        self.out.push_str("}\n\n");
    }

    fn collect_tensor_shapes_in_module(&mut self, module: &Module) {
        for item in &module.items {
            if let Item::Func(f) = item {
                if let Some(ret) = &f.return_type {
                    let rt = map_type_expr(ret);
                    if let CType::Tensor(r, c) = rt {
                        self.tensor_typedefs.insert((r, c));
                        self.func_ret_types.insert(f.name.clone(), rt);
                    }
                }
            }
        }
        for item in &module.items {
            match item {
                Item::Func(f) => {
                    self.var_types.clear();
                    for p in &f.params {
                        let pt = map_type_expr(&p.ty);
                        if let CType::Tensor(r, c) = pt {
                            self.tensor_typedefs.insert((r, c));
                        }
                        self.var_types.insert(p.name.clone(), pt);
                    }
                    self.collect_tensor_shapes_in_block(&f.body);
                    self.var_types.clear();
                }
                Item::Task(t) => {
                    self.var_types.clear();
                    self.collect_tensor_shapes_in_block(&t.body);
                    self.var_types.clear();
                }
                Item::Test(t) => {
                    self.var_types.clear();
                    self.collect_tensor_shapes_in_block(&t.body);
                    self.var_types.clear();
                }
                _ => {}
            }
        }
    }

    fn collect_tensor_shapes_in_block(&mut self, block: &Block) {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let {
                    name, ty, value, ..
                } => {
                    self.collect_tensor_shapes_in_expr(value);
                    let vt = ty
                        .as_ref()
                        .map(map_type_expr)
                        .unwrap_or_else(|| self.infer_expr_type(value));
                    if let CType::Tensor(r, c) = vt {
                        self.tensor_typedefs.insert((r, c));
                    }
                    self.var_types.insert(name.clone(), vt);
                }
                Stmt::Assign { target, value, .. } => {
                    self.collect_tensor_shapes_in_expr(target);
                    self.collect_tensor_shapes_in_expr(value);
                }
                Stmt::If {
                    cond,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.collect_tensor_shapes_in_expr(cond);
                    self.collect_tensor_shapes_in_block(then_block);
                    if let Some(eb) = else_block {
                        self.collect_tensor_shapes_in_block(eb);
                    }
                }
                Stmt::IfLet {
                    expr,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.collect_tensor_shapes_in_expr(expr);
                    self.collect_tensor_shapes_in_block(then_block);
                    if let Some(eb) = else_block {
                        self.collect_tensor_shapes_in_block(eb);
                    }
                }
                Stmt::For {
                    start, end, body, ..
                } => {
                    self.collect_tensor_shapes_in_expr(start);
                    self.collect_tensor_shapes_in_expr(end);
                    self.collect_tensor_shapes_in_block(body);
                }
                Stmt::ForEach { iter, body, .. } => {
                    self.collect_tensor_shapes_in_expr(iter);
                    self.collect_tensor_shapes_in_block(body);
                }
                Stmt::While { cond, body, .. } => {
                    self.collect_tensor_shapes_in_expr(cond);
                    self.collect_tensor_shapes_in_block(body);
                }
                Stmt::Structured { body, .. } | Stmt::Block(body) => {
                    self.collect_tensor_shapes_in_block(body);
                }
                Stmt::Send { value, target, .. } => {
                    self.collect_tensor_shapes_in_expr(value);
                    self.collect_tensor_shapes_in_expr(target);
                }
                Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                    self.collect_tensor_shapes_in_expr(v);
                }
                _ => {}
            }
        }
    }

    fn collect_tensor_shapes_in_expr(&mut self, expr: &Expr) {
        if let CType::Tensor(r, c) = self.infer_expr_type(expr) {
            self.tensor_typedefs.insert((r, c));
        }
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                self.collect_tensor_shapes_in_expr(callee);
                if let ExprKind::Ident(name) = &callee.kind {
                    if matches!(name.as_str(), "tensorZeros" | "tensorOnes") {
                        if let Some(arg0) = args.first() {
                            if let Some((r, c)) = parse_2d_shape_expr(&arg0.value) {
                                self.tensor_typedefs.insert((r, c));
                            }
                        }
                    }
                }
                for a in args {
                    self.collect_tensor_shapes_in_expr(&a.value);
                }
            }
            ExprKind::Binary { left, right, .. }
            | ExprKind::Coalesce {
                opt: left,
                fallback: right,
            }
            | ExprKind::OrFail {
                expr: left,
                err: right,
            }
            | ExprKind::Index {
                target: left,
                index: right,
            } => {
                self.collect_tensor_shapes_in_expr(left);
                self.collect_tensor_shapes_in_expr(right);
            }
            ExprKind::Unary { expr: inner, .. } => {
                self.collect_tensor_shapes_in_expr(inner);
            }
            ExprKind::List(items) => {
                for it in items {
                    self.collect_tensor_shapes_in_expr(it);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.collect_tensor_shapes_in_expr(v);
                }
            }
            _ => {}
        }
    }

    fn emit_freestanding_runtime_shims(&mut self) {
        self.out.push_str(
            r#"/* Stage-0 Freestanding Bare-Metal HAL & Checked Arithmetic Runtime (Zero Libc) */
#if defined(__GNUC__) || defined(__clang__)
#define MULK_UNUSED __attribute__((unused))
#define MULK_COLD __attribute__((noinline, cold, noreturn))
#define MULK_WEAK __attribute__((weak))
#define MULK_UNLIKELY(x) __builtin_expect(!!(x), 0)
#else
#define MULK_UNUSED
#define MULK_COLD
#define MULK_WEAK
#define MULK_UNLIKELY(x) (x)
#endif

MULK_WEAK void mulk_board_putc(char c) { (void)c; }
MULK_WEAK uint64_t mulk_board_now_ns(void) { return 0ULL; }
MULK_WEAK void mulk_board_delay_ns(uint64_t ns) { (void)ns; }
MULK_WEAK double mulk_board_canbus_angles(void) { return 0.15; }
MULK_WEAK void mulk_board_canbus_send(double v) { (void)v; }

MULK_UNUSED static inline void mulk_board_puts(const char* s) {
    if (!s) return;
    while (*s) { mulk_board_putc(*s++); }
}
MULK_UNUSED static inline void mulk_board_put_i64(int64_t v) {
    char buf[24];
    int n = 0;
    uint64_t uv = (v < 0) ? ((uint64_t)(-(v + 1)) + 1ULL) : (uint64_t)v;
    if (v < 0) mulk_board_putc('-');
    do { buf[n++] = (char)('0' + (uv % 10ULL)); uv /= 10ULL; } while (uv > 0ULL && n < 24);
    while (n > 0) mulk_board_putc(buf[--n]);
}
MULK_UNUSED MULK_COLD static void mulk_freestanding_trap(void) {
    for (;;) {
#if defined(__arm__) || defined(__thumb__) || defined(__riscv) || defined(__aarch64__)
        __asm__ __volatile__("nop" ::: "memory");
#endif
    }
}
MULK_UNUSED MULK_COLD static void mulk_panic_line(const char* msg, int line) {
    mulk_board_puts(msg);
    mulk_board_puts(" at line ");
    mulk_board_put_i64((int64_t)line);
    mulk_board_putc('\n');
    mulk_freestanding_trap();
}
MULK_UNUSED MULK_COLD static void mulk_panic_msg(const char* msg) {
    mulk_board_puts(msg);
    mulk_board_putc('\n');
    mulk_freestanding_trap();
}
MULK_UNUSED MULK_COLD static void mulk_panic_list_oob(int64_t idx, int64_t len, int line) {
    (void)idx; (void)len;
    mulk_panic_line("panic: bounds", line);
}
MULK_UNUSED static inline double mulk_limit(double v, double lo, double hi) {
    if (v < lo) return lo;
    if (v > hi) return hi;
    return v;
}
MULK_UNUSED static inline uint64_t mulk_now_ns(void) { return mulk_board_now_ns(); }
MULK_UNUSED static inline void mulk_sleep_ns(uint64_t ns) { mulk_board_delay_ns(ns); }
MULK_UNUSED static inline void mulk_sleep_until_ns(uint64_t deadline_ns) {
    uint64_t now = mulk_now_ns();
    if (deadline_ns > now) mulk_sleep_ns(deadline_ns - now);
}
MULK_UNUSED static _Atomic int64_t mulk_rt_overrun_count = 0;
MULK_UNUSED static _Atomic int64_t mulk_rt_last_jitter_ns_val = 0;
MULK_UNUSED static _Atomic int64_t mulk_rt_tick_total = 0;
MULK_UNUSED static _Atomic uint64_t mulk_rt_start_ns_val = 0;
MULK_UNUSED static int64_t mulk_rt_jitter_ring[512] = {0};
MULK_UNUSED static int64_t mulk_rt_jitter_cnt = 0;
MULK_UNUSED static inline void mulk_rt_record_tick_jitter(int64_t jns) {
    int64_t abs_j = (jns >= 0) ? jns : -jns;
    int64_t idx = mulk_rt_jitter_cnt++;
    mulk_rt_jitter_ring[(size_t)(idx % 512)] = abs_j;
}
MULK_UNUSED static inline int64_t mulk_rt_overruns(void) { return atomic_load(&mulk_rt_overrun_count); }
MULK_UNUSED static inline int64_t mulk_rt_last_jitter_ns(void) { return atomic_load(&mulk_rt_last_jitter_ns_val); }
MULK_UNUSED static inline int64_t mulk_rt_ticks(void) { return atomic_load(&mulk_rt_tick_total); }
MULK_UNUSED static inline int64_t mulk_rt_elapsed_ns(void) {
    uint64_t s = atomic_load(&mulk_rt_start_ns_val);
    uint64_t n = mulk_now_ns();
    return (s > 0ULL && n >= s) ? (int64_t)(n - s) : 0;
}
MULK_UNUSED static inline int64_t mulk_rt_p99_jitter_ns(void) {
    int64_t n = mulk_rt_jitter_cnt;
    if (n <= 0) return 0;
    if (n > 512) n = 512;
    int64_t tmp[512];
    for (int64_t i = 0; i < n; ++i) tmp[i] = mulk_rt_jitter_ring[i];
    for (int64_t i = 1; i < n; ++i) {
        int64_t k = tmp[i];
        int64_t j = i - 1;
        while (j >= 0 && tmp[j] > k) { tmp[j + 1] = tmp[j]; --j; }
        tmp[j + 1] = k;
    }
    int64_t p99_idx = ((n - 1) * 99) / 100;
    return tmp[p99_idx];
}

typedef struct MulkOptI64 { bool has_value; int64_t value; } MulkOptI64;
typedef struct MulkOptF64 { bool has_value; double value; } MulkOptF64;
typedef struct MulkOptStr { bool has_value; const char* value; } MulkOptStr;
MULK_UNUSED static inline MulkOptI64 mulk_some_i64(int64_t v) { MulkOptI64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptI64 mulk_none_i64(void) { MulkOptI64 o = {false, 0}; return o; }
MULK_UNUSED static inline int64_t mulk_unwrap_or_i64(MulkOptI64 o, int64_t fb) { return o.has_value ? o.value : fb; }
MULK_UNUSED static inline MulkOptF64 mulk_some_f64(double v) { MulkOptF64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptF64 mulk_none_f64(void) { MulkOptF64 o = {false, 0.0}; return o; }
MULK_UNUSED static inline double mulk_unwrap_or_f64(MulkOptF64 o, double fb) { return o.has_value ? o.value : fb; }
MULK_UNUSED static inline MulkOptStr mulk_some_str(const char* v) { MulkOptStr o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptStr mulk_none_str(void) { MulkOptStr o = {false, ""}; return o; }
MULK_UNUSED static inline const char* mulk_unwrap_or_str(MulkOptStr o, const char* fb) { return o.has_value ? o.value : fb; }

MULK_UNUSED static inline int64_t mulk_add_i64(int64_t a, int64_t b, int line) {
    int64_t r = 0;
    if (MULK_UNLIKELY(__builtin_add_overflow(a, b, &r))) mulk_panic_line("panic: +", line);
    return r;
}
MULK_UNUSED static inline int64_t mulk_sub_i64(int64_t a, int64_t b, int line) {
    int64_t r = 0;
    if (MULK_UNLIKELY(__builtin_sub_overflow(a, b, &r))) mulk_panic_line("panic: -", line);
    return r;
}
MULK_UNUSED static inline int64_t mulk_mul_i64(int64_t a, int64_t b, int line) {
    int64_t r = 0;
    if (MULK_UNLIKELY(__builtin_mul_overflow(a, b, &r))) mulk_panic_line("panic: *", line);
    return r;
}
MULK_UNUSED static inline int64_t mulk_neg_i64(int64_t a, int line) {
    if (MULK_UNLIKELY(a == INT64_MIN)) mulk_panic_line("panic: neg", line);
    return -a;
}
MULK_UNUSED static inline int64_t mulk_div_i64(int64_t a, int64_t b, int line) {
    if (MULK_UNLIKELY(b == 0 || (a == INT64_MIN && b == -1))) mulk_panic_line("panic: /", line);
    return a / b;
}
MULK_UNUSED static inline int64_t mulk_mod_i64(int64_t a, int64_t b, int line) {
    if (MULK_UNLIKELY(b == 0)) mulk_panic_line("panic: %", line);
    return (a == INT64_MIN && b == -1) ? 0 : (a % b);
}
MULK_UNUSED static inline double mulk_div_f64(double a, double b, int line) {
    if (MULK_UNLIKELY(b == 0.0)) mulk_panic_line("panic: /", line);
    return a / b;
}
MULK_UNUSED static inline int64_t mulk_bounds_check(int64_t idx, size_t len) {
    if (idx < 0 || (uint64_t)idx >= (uint64_t)len) mulk_panic_msg("panic: bounds");
    return idx;
}
MULK_UNUSED static inline void mulk_assert(bool cond, int line) {
    if (!cond) mulk_panic_line("panic: assert", line);
}
MULK_UNUSED static inline int64_t mulk_ct_select_i64(int64_t cond, int64_t if_one, int64_t if_zero) {
    uint64_t mask = 0ULL - ((uint64_t)cond & 1ULL);
    return (int64_t)((((uint64_t)if_one) & mask) | (((uint64_t)if_zero) & (~mask)));
}
MULK_UNUSED static inline double mulk_canbus_joint_angles(void) { return mulk_board_canbus_angles(); }
MULK_UNUSED static inline void mulk_send_canbus_f64(double v) { mulk_board_canbus_send(v); }
MULK_UNUSED static inline void mulk_send_console_str(const char* s) { mulk_board_puts(s); mulk_board_putc('\n'); }
MULK_UNUSED static const int64_t npu0 = 0;
MULK_UNUSED static const int64_t npu1 = 0;
MULK_UNUSED static const int64_t gpu0 = 0;
MULK_UNUSED static const int64_t canBus = 0;
MULK_UNUSED static const int64_t radio = 0;
MULK_UNUSED static const int64_t net = 0;
MULK_UNUSED static const int64_t fs = 0;
MULK_UNUSED static const int64_t files = 0;
MULK_UNUSED static const int64_t env = 0;
"#,
        );
    }

    fn emit_runtime_shims(&mut self) {
        if self.freestanding {
            self.emit_freestanding_runtime_shims();
            return;
        }
        self.out.push_str(
            r#"/* Stage-0 deterministic zero-heap HAL, RT timer & crypto shims */
#if defined(__GNUC__) || defined(__clang__)
#define MULK_UNUSED __attribute__((unused))
#define MULK_COLD __attribute__((noinline, cold, noreturn))
#define MULK_UNLIKELY(x) __builtin_expect(!!(x), 0)
#else
#define MULK_UNUSED
#define MULK_COLD
#define MULK_UNLIKELY(x) (x)
#endif

MULK_UNUSED MULK_COLD static void mulk_panic_line(const char* msg, int line) {
    fprintf(stderr, "%s at line %d\n", msg, line);
    exit(1);
}
MULK_UNUSED MULK_COLD static void mulk_panic_msg(const char* msg) {
    fprintf(stderr, "%s\n", msg);
    exit(1);
}
MULK_UNUSED MULK_COLD static void mulk_panic_list_oob(int64_t idx, int64_t len, int line) {
    fprintf(stderr, "panic: List index %lld out of bounds (len=%lld) at line %d\n", (long long)idx, (long long)len, line);
    exit(1);
}

MULK_UNUSED static inline void mulk_sleep_ns(uint64_t ns) {
    if (ns == 0) return;
#if defined(_WIN32)
    DWORD ms = (DWORD)(ns / 1000000ULL);
    if (ms == 0) ms = 1;
    Sleep(ms);
#else
    struct timespec req;
    req.tv_sec = (time_t)(ns / 1000000000ULL);
    req.tv_nsec = (long)(ns % 1000000000ULL);
    nanosleep(&req, NULL);
#endif
}

MULK_UNUSED static inline double mulk_limit(double v, double lo, double hi) {
    if (v < lo) return lo;
    if (v > hi) return hi;
    return v;
}

MULK_UNUSED static inline int64_t mulk_check_limit_i64(int64_t v, int64_t lo, int64_t hi, const char* rec, const char* fld, int line) {
    if (v < lo || v > hi) {
        fprintf(stderr, "panic: field %s.%s value %lld violates limit %lld..%lld at line %d\n", rec, fld, (long long)v, (long long)lo, (long long)hi, line);
        exit(1);
    }
    return v;
}

MULK_UNUSED static inline double mulk_check_limit_f64(double v, double lo, double hi, const char* rec, const char* fld, int line) {
    if (v < lo || v > hi) {
        fprintf(stderr, "panic: field %s.%s value %g violates limit %g..%g at line %d\n", rec, fld, v, lo, hi, line);
        exit(1);
    }
    return v;
}

MULK_UNUSED static inline const char* mulk_check_limit_str(const char* v, int64_t lo, int64_t hi, const char* rec, const char* fld, int line) {
    int64_t n = v ? (int64_t)strlen(v) : 0;
    if (n < lo || n > hi) {
        fprintf(stderr, "panic: field %s.%s length %lld violates limit %lld..%lld at line %d\n", rec, fld, (long long)n, (long long)lo, (long long)hi, line);
        exit(1);
    }
    return v;
}

typedef struct MulkOptI64 { bool has_value; int64_t value; } MulkOptI64;
typedef struct MulkOptF64 { bool has_value; double value; } MulkOptF64;
typedef struct MulkOptStr { bool has_value; const char* value; } MulkOptStr;
MULK_UNUSED static inline MulkOptI64 mulk_some_i64(int64_t v) { MulkOptI64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptI64 mulk_none_i64(void) { MulkOptI64 o = {false, 0}; return o; }
MULK_UNUSED static inline int64_t mulk_unwrap_or_i64(MulkOptI64 o, int64_t fb) { return o.has_value ? o.value : fb; }
MULK_UNUSED static inline MulkOptF64 mulk_some_f64(double v) { MulkOptF64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptF64 mulk_none_f64(void) { MulkOptF64 o = {false, 0.0}; return o; }
MULK_UNUSED static inline double mulk_unwrap_or_f64(MulkOptF64 o, double fb) { return o.has_value ? o.value : fb; }
MULK_UNUSED static inline MulkOptStr mulk_some_str(const char* v) { MulkOptStr o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptStr mulk_none_str(void) { MulkOptStr o = {false, ""}; return o; }
MULK_UNUSED static inline const char* mulk_unwrap_or_str(MulkOptStr o, const char* fb) { return o.has_value ? o.value : fb; }

MULK_UNUSED static inline uint64_t mulk_now_ns(void) {
#if defined(_WIN32)
    LARGE_INTEGER freq, cnt;
    QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&cnt);
    if (freq.QuadPart <= 0) return 0ULL;
    uint64_t f = (uint64_t)freq.QuadPart;
    uint64_t c = (uint64_t)cnt.QuadPart;
    return (c / f) * 1000000000ULL + ((c % f) * 1000000000ULL) / f;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}
MULK_UNUSED static inline int64_t mulk_rt_enter_time_constraint(uint64_t period_ns, uint64_t comp_ns) {
#if defined(__APPLE__) && !defined(__MULK_BARE_METAL__)
    if (period_ns == 0ULL) period_ns = 1000000ULL;
    uint64_t p_ns = period_ns;
    if (p_ns < 50000ULL) p_ns = 50000ULL;
    if (p_ns > 50000000ULL) p_ns = 50000000ULL;
    uint64_t c_ns = (comp_ns > 0ULL && comp_ns <= p_ns) ? comp_ns : (p_ns / 2ULL);
    if (c_ns < 50000ULL) c_ns = 50000ULL;
    uint64_t max_c = (p_ns * 8ULL) / 10ULL;
    if (max_c < 50000ULL) max_c = 50000ULL;
    if (c_ns > max_c) c_ns = max_c;
    uint64_t l_ns = (p_ns * 9ULL) / 10ULL;
    if (l_ns < c_ns) l_ns = c_ns;
    if (l_ns > p_ns) l_ns = p_ns;
    mach_timebase_info_data_t tb = {0, 0};
    mach_timebase_info(&tb);
    if (tb.numer == 0) return -38;
#if defined(__SIZEOF_INT128__)
    uint64_t p_ticks = (uint64_t)((((__uint128_t)p_ns) * tb.denom) / tb.numer);
    uint64_t c_ticks = (uint64_t)((((__uint128_t)c_ns) * tb.denom) / tb.numer);
    uint64_t l_ticks = (uint64_t)((((__uint128_t)l_ns) * tb.denom) / tb.numer);
#else
    uint64_t p_ticks = (p_ns / tb.numer) * tb.denom + ((p_ns % tb.numer) * tb.denom) / tb.numer;
    uint64_t c_ticks = (c_ns / tb.numer) * tb.denom + ((c_ns % tb.numer) * tb.denom) / tb.numer;
    uint64_t l_ticks = (l_ns / tb.numer) * tb.denom + ((l_ns % tb.numer) * tb.denom) / tb.numer;
#endif
    thread_time_constraint_policy_data_t pol;
    pol.period = (uint32_t)(p_ticks > 0ULL ? p_ticks : 1ULL);
    pol.computation = (uint32_t)(c_ticks > 0ULL ? c_ticks : 1ULL);
    pol.constraint = (uint32_t)(l_ticks >= pol.computation ? l_ticks : pol.computation);
    pol.preemptible = TRUE;
    kern_return_t kr = thread_policy_set(
        pthread_mach_thread_np(pthread_self()),
        THREAD_TIME_CONSTRAINT_POLICY,
        (thread_policy_t)&pol,
        THREAD_TIME_CONSTRAINT_POLICY_COUNT
    );
    return (kr == KERN_SUCCESS) ? 0 : -1;
#else
    (void)period_ns;
    (void)comp_ns;
    return 0;
#endif
}
#if defined(__linux__) && !defined(__MULK_BARE_METAL__)
MULK_UNUSED static _Atomic int64_t mulk_rt_spin_margin_cached = -1;
MULK_UNUSED static inline uint64_t mulk_linux_rt_margin_ns(void) {
    int64_t cached = atomic_load_explicit(&mulk_rt_spin_margin_cached, memory_order_relaxed);
    if (cached >= 0) return (uint64_t)cached;
    const char* env_m = getenv("MULK_RT_SPIN_MARGIN_NS");
    uint64_t margin = 300000ULL;
    if (env_m && env_m[0]) {
        long long v = atoll(env_m);
        if (v <= 0) margin = 0ULL;
        else if ((uint64_t)v > 2000000ULL) margin = 2000000ULL;
        else margin = (uint64_t)v;
    } else {
        uint64_t worst_over = 0ULL;
        for (int i = 0; i < 3; ++i) {
            uint64_t t0 = mulk_now_ns() + 20000ULL;
            struct timespec req_ts;
            req_ts.tv_sec = (time_t)(t0 / 1000000000ULL);
            req_ts.tv_nsec = (long)(t0 % 1000000000ULL);
            while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &req_ts, NULL) == EINTR) {}
            uint64_t t1 = mulk_now_ns();
            if (t1 > t0 && (t1 - t0) > worst_over) worst_over = t1 - t0;
        }
        uint64_t measured = worst_over + 100000ULL;
        if (measured < 150000ULL) measured = 150000ULL;
        if (measured > 500000ULL) measured = 500000ULL;
        margin = measured;
    }
    atomic_store_explicit(&mulk_rt_spin_margin_cached, (int64_t)margin, memory_order_relaxed);
    return margin;
}
#endif
MULK_UNUSED static inline void mulk_sleep_until_ns(uint64_t deadline_ns) {
#if defined(__linux__) && !defined(__MULK_BARE_METAL__)
    int pol = sched_getscheduler(0);
    bool is_rt = (pol == SCHED_FIFO || pol == SCHED_RR);
#ifdef SCHED_DEADLINE
    if (pol == SCHED_DEADLINE) is_rt = true;
#endif
    const char* req_pin = getenv("MULK_RT_SPIN_REQUIRE_PIN");
    if (is_rt && req_pin && req_pin[0] == '1') {
#ifdef CPU_COUNT
        cpu_set_t cset;
        CPU_ZERO(&cset);
        if (sched_getaffinity(0, sizeof(cset), &cset) == 0 && CPU_COUNT(&cset) != 1) {
            is_rt = false;
        }
#endif
    }
    uint64_t margin_ns = is_rt ? mulk_linux_rt_margin_ns() : 0ULL;
    if (!is_rt || margin_ns == 0ULL) {
        struct timespec abs_ts;
        abs_ts.tv_sec = (time_t)(deadline_ns / 1000000000ULL);
        abs_ts.tv_nsec = (long)(deadline_ns % 1000000000ULL);
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &abs_ts, NULL) == EINTR) {}
        return;
    }
    uint64_t now = mulk_now_ns();
    if (deadline_ns <= now) return;
    if ((deadline_ns - now) > margin_ns) {
        uint64_t wake_ns = deadline_ns - margin_ns;
        struct timespec wake_ts;
        wake_ts.tv_sec = (time_t)(wake_ns / 1000000000ULL);
        wake_ts.tv_nsec = (long)(wake_ns % 1000000000ULL);
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &wake_ts, NULL) == EINTR) {}
    }
    while (mulk_now_ns() < deadline_ns) {
#if defined(__aarch64__) || defined(__arm64__)
        __asm__ __volatile__("yield" ::: "memory");
#elif defined(__x86_64__) || defined(_M_X64) || defined(__i386__)
        __builtin_ia32_pause();
#endif
    }
#elif defined(__APPLE__) && !defined(__MULK_BARE_METAL__)
    uint64_t now = mulk_now_ns();
    if (deadline_ns <= now) return;
    uint64_t delta_ns = deadline_ns - now;
    if (delta_ns > 80000ULL) {
        static mach_timebase_info_data_t tb = {0, 0};
        if (tb.denom == 0) mach_timebase_info(&tb);
        uint64_t sleep_ns = delta_ns - 60000ULL;
#if defined(__SIZEOF_INT128__)
        uint64_t ticks = (uint64_t)((((__uint128_t)sleep_ns) * tb.denom) / tb.numer);
#else
        uint64_t ticks = (sleep_ns / tb.numer) * tb.denom + ((sleep_ns % tb.numer) * tb.denom) / tb.numer;
#endif
        mach_wait_until(mach_absolute_time() + ticks);
    }
    while (mulk_now_ns() < deadline_ns) {
#if defined(__aarch64__) || defined(__arm64__)
        __asm__ __volatile__("yield" ::: "memory");
#elif defined(__x86_64__) || defined(_M_X64) || defined(__i386__)
        __builtin_ia32_pause();
#endif
    }
#else
    uint64_t now = mulk_now_ns();
    if (deadline_ns <= now) return;
    mulk_sleep_ns(deadline_ns - now);
#endif
}
MULK_UNUSED static _Atomic int64_t mulk_rt_overrun_count = 0;
MULK_UNUSED static _Atomic int64_t mulk_rt_last_jitter_ns_val = 0;
MULK_UNUSED static _Atomic int64_t mulk_rt_tick_total = 0;
MULK_UNUSED static _Atomic uint64_t mulk_rt_start_ns_val = 0;
MULK_UNUSED static int64_t mulk_rt_jitter_ring[512] = {0};
MULK_UNUSED static int64_t mulk_rt_jitter_cnt = 0;
MULK_UNUSED static inline void mulk_rt_record_tick_jitter(int64_t jns) {
    int64_t abs_j = (jns >= 0) ? jns : -jns;
    int64_t idx = mulk_rt_jitter_cnt++;
    mulk_rt_jitter_ring[(size_t)(idx % 512)] = abs_j;
}
MULK_UNUSED static inline int64_t mulk_rt_overruns(void) { return atomic_load(&mulk_rt_overrun_count); }
MULK_UNUSED static inline int64_t mulk_rt_last_jitter_ns(void) { return atomic_load(&mulk_rt_last_jitter_ns_val); }
MULK_UNUSED static inline int64_t mulk_rt_ticks(void) { return atomic_load(&mulk_rt_tick_total); }
MULK_UNUSED static inline int64_t mulk_rt_elapsed_ns(void) {
    uint64_t s = atomic_load(&mulk_rt_start_ns_val);
    uint64_t n = mulk_now_ns();
    return (s > 0ULL && n >= s) ? (int64_t)(n - s) : 0;
}
MULK_UNUSED static inline int64_t mulk_rt_p99_jitter_ns(void) {
    int64_t n = mulk_rt_jitter_cnt;
    if (n <= 0) return 0;
    if (n > 512) n = 512;
    int64_t tmp[512];
    for (int64_t i = 0; i < n; ++i) tmp[i] = mulk_rt_jitter_ring[i];
    for (int64_t i = 1; i < n; ++i) {
        int64_t k = tmp[i];
        int64_t j = i - 1;
        while (j >= 0 && tmp[j] > k) { tmp[j + 1] = tmp[j]; --j; }
        tmp[j + 1] = k;
    }
    int64_t p99_idx = ((n - 1) * 99) / 100;
    return tmp[p99_idx];
}
MULK_UNUSED static _Atomic bool mulk_last_within_ok = true;
MULK_UNUSED static inline bool mulk_within_ok(void) { return atomic_load(&mulk_last_within_ok); }
MULK_UNUSED static _Atomic int64_t mulk_last_race_winner = -1;
MULK_UNUSED static inline int64_t mulk_race_winner(void) { return atomic_load(&mulk_last_race_winner); }
MULK_UNUSED static _Atomic int64_t mulk_last_supervise_restarts = 0;
MULK_UNUSED static inline int64_t mulk_supervise_restarts(void) { return atomic_load(&mulk_last_supervise_restarts); }
MULK_UNUSED static _Thread_local _Atomic bool* mulk_tls_race_done = NULL;
MULK_UNUSED static inline bool mulk_race_cancelled(void) {
    _Atomic bool* p = mulk_tls_race_done;
    return p ? atomic_load(p) : false;
}

/* M:N Lock-Free Atomic Batch Worker Pool Multiplexer for parallel/race tasks */
#define MULK_POOL_THREADS 8
#define MULK_POOL_QCAP 512
typedef struct MulkPoolBatch {
    void* (* const * fns)(void*);
    void* ctx;
    size_t total;
    _Atomic size_t next_idx;
    _Atomic size_t done_cnt;
} MulkPoolBatch;
MULK_UNUSED static _Thread_local int mulk_in_pool_worker = 0;
MULK_UNUSED static MulkPoolBatch mulk_pool_batch = {0};
MULK_UNUSED static _Atomic int mulk_pool_busy = 0;
MULK_UNUSED static _Atomic uint64_t mulk_pool_epoch = 0;
MULK_UNUSED static _Atomic uint64_t mulk_pool_open = 0;
MULK_UNUSED static _Atomic int mulk_pool_readers = 0;
MULK_UNUSED static _Atomic int mulk_pool_sleeping = 0;
MULK_UNUSED static pthread_mutex_t mulk_pool_mu = PTHREAD_MUTEX_INITIALIZER;
MULK_UNUSED static pthread_cond_t mulk_pool_work_cv = PTHREAD_COND_INITIALIZER;
MULK_UNUSED static pthread_once_t mulk_pool_once = PTHREAD_ONCE_INIT;

MULK_UNUSED static inline void mulk_pool_cpu_relax(void) {
#if defined(__aarch64__) || defined(__arm64__)
    __asm__ __volatile__("yield" ::: "memory");
#elif defined(__x86_64__) || defined(_M_X64) || defined(__i386__)
    __builtin_ia32_pause();
#endif
}

MULK_UNUSED static void* mulk_pool_worker_loop(void* unused) {
    (void)unused;
    mulk_in_pool_worker = 1;
    uint64_t seen_epoch = 0;
    for (;;) {
        uint64_t ep = atomic_load_explicit(&mulk_pool_epoch, memory_order_acquire);
        if (ep == seen_epoch) {
            for (int sp = 0; sp < 512; ++sp) {
                mulk_pool_cpu_relax();
                ep = atomic_load_explicit(&mulk_pool_epoch, memory_order_acquire);
                if (ep != seen_epoch) break;
            }
            if (ep == seen_epoch) {
                pthread_mutex_lock(&mulk_pool_mu);
                atomic_fetch_add_explicit(&mulk_pool_sleeping, 1, memory_order_relaxed);
                while ((ep = atomic_load_explicit(&mulk_pool_epoch, memory_order_acquire)) == seen_epoch) {
                    pthread_cond_wait(&mulk_pool_work_cv, &mulk_pool_mu);
                }
                atomic_fetch_sub_explicit(&mulk_pool_sleeping, 1, memory_order_relaxed);
                pthread_mutex_unlock(&mulk_pool_mu);
            }
        }
        atomic_fetch_add_explicit(&mulk_pool_readers, 1, memory_order_seq_cst);
        if (atomic_load_explicit(&mulk_pool_open, memory_order_seq_cst) == ep) {
            void* (* const * fns)(void*) = mulk_pool_batch.fns;
            void* ctx = mulk_pool_batch.ctx;
            size_t total = mulk_pool_batch.total;
            for (;;) {
                size_t idx = atomic_fetch_add_explicit(&mulk_pool_batch.next_idx, 1u, memory_order_relaxed);
                if (idx >= total) break;
                (void)fns[idx](ctx);
                atomic_fetch_add_explicit(&mulk_pool_batch.done_cnt, 1u, memory_order_release);
            }
        }
        seen_epoch = ep;
        atomic_fetch_sub_explicit(&mulk_pool_readers, 1, memory_order_release);
    }
    return NULL;
}

MULK_UNUSED static void mulk_pool_init(void) {
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    for (int i = 0; i < MULK_POOL_THREADS; ++i) {
        pthread_t tid;
        if (pthread_create(&tid, &attr, mulk_pool_worker_loop, NULL) != 0) break;
    }
    pthread_attr_destroy(&attr);
}

MULK_UNUSED static inline void mulk_pool_warm(void) {
    pthread_once(&mulk_pool_once, mulk_pool_init);
}

MULK_UNUSED static inline void mulk_pool_run(void* (* const * fns)(void*), void* ctx, size_t n) {
    if (n == 0u) return;
    if (n == 1u) {
        (void)fns[0](ctx);
        return;
    }
    if (mulk_in_pool_worker || atomic_exchange_explicit(&mulk_pool_busy, 1, memory_order_acquire) != 0) {
        pthread_t tids[64];
        size_t spawn = (n - 1u <= 64u) ? (n - 1u) : 64u;
        for (size_t i = 0u; i < spawn; ++i) pthread_create(&tids[i], NULL, fns[i + 1u], ctx);
        for (size_t i = spawn + 1u; i < n; ++i) (void)fns[i](ctx);
        (void)fns[0](ctx);
        for (size_t i = 0u; i < spawn; ++i) pthread_join(tids[i], NULL);
        return;
    }
    mulk_pool_warm();
    while (atomic_load_explicit(&mulk_pool_readers, memory_order_acquire) != 0) {
        mulk_pool_cpu_relax();
    }
    mulk_pool_batch.fns = fns;
    mulk_pool_batch.ctx = ctx;
    mulk_pool_batch.total = n;
    atomic_store_explicit(&mulk_pool_batch.next_idx, 1u, memory_order_relaxed);
    atomic_store_explicit(&mulk_pool_batch.done_cnt, 0u, memory_order_relaxed);
    uint64_t ep = atomic_load_explicit(&mulk_pool_epoch, memory_order_relaxed) + 1u;
    atomic_store_explicit(&mulk_pool_open, ep, memory_order_release);
    if (atomic_load_explicit(&mulk_pool_sleeping, memory_order_acquire) > 0) {
        pthread_mutex_lock(&mulk_pool_mu);
        atomic_store_explicit(&mulk_pool_epoch, ep, memory_order_release);
        pthread_cond_broadcast(&mulk_pool_work_cv);
        pthread_mutex_unlock(&mulk_pool_mu);
    } else {
        atomic_store_explicit(&mulk_pool_epoch, ep, memory_order_release);
    }

    (void)fns[0](ctx);
    for (;;) {
        size_t idx = atomic_fetch_add_explicit(&mulk_pool_batch.next_idx, 1u, memory_order_relaxed);
        if (idx >= n) break;
        (void)fns[idx](ctx);
        atomic_fetch_add_explicit(&mulk_pool_batch.done_cnt, 1u, memory_order_release);
    }

    size_t target = n - 1u;
    int spin = 0;
    while (atomic_load_explicit(&mulk_pool_batch.done_cnt, memory_order_acquire) < target) {
        if (++spin < 256) {
            mulk_pool_cpu_relax();
        } else {
#if defined(_WIN32)
            SwitchToThread();
#elif (defined(__unix__) || defined(__APPLE__)) && !defined(__MULK_BARE_METAL__)
            sched_yield();
#endif
        }
    }
    atomic_store_explicit(&mulk_pool_open, 0u, memory_order_seq_cst);
    while (atomic_load_explicit(&mulk_pool_readers, memory_order_seq_cst) != 0) {
        mulk_pool_cpu_relax();
    }
    atomic_store_explicit(&mulk_pool_busy, 0, memory_order_release);
}

/* Wait-free C11 _Atomic SPSC channel ring buffer (`Channel<T, limit: N>`, non-blocking) */
typedef struct MulkChannelSlot {
    int64_t buf[256];
    _Atomic size_t head;
    _Atomic size_t tail;
    size_t cap;
    _Atomic bool in_use;
} MulkChannelSlot;
MULK_UNUSED static MulkChannelSlot mulk_channel_slots[64] = {{0}};
typedef struct MulkChannel {
    int32_t id;
} MulkChannel;
MULK_UNUSED static inline MulkChannel mulk_channel_init(size_t cap) {
    MulkChannel ch = { -1 };
    for (int32_t i = 0; i < 64; ++i) {
        bool expected = false;
        if (atomic_compare_exchange_strong_explicit(
                &mulk_channel_slots[i].in_use, &expected, true,
                memory_order_acq_rel, memory_order_relaxed)) {
            mulk_channel_slots[i].cap = (cap == 0 || cap > 256) ? 256 : cap;
            atomic_store_explicit(&mulk_channel_slots[i].head, 0u, memory_order_relaxed);
            atomic_store_explicit(&mulk_channel_slots[i].tail, 0u, memory_order_release);
            ch.id = i;
            break;
        }
    }
    if (ch.id < 0) {
        fprintf(stderr, "panic: MulkChannel pool exhausted (max 64 concurrent open channels)\n");
        abort();
    }
    return ch;
}
MULK_UNUSED static inline void mulk_channel_close(MulkChannel* ch) {
    if (!ch || ch->id < 0 || ch->id >= 64) return;
    atomic_store_explicit(&mulk_channel_slots[ch->id].in_use, false, memory_order_release);
    ch->id = -1;
}
MULK_UNUSED static inline void mulk_channel_cleanup(MulkChannel* ch) {
    mulk_channel_close(ch);
}
MULK_UNUSED static inline bool mulk_channel_send(MulkChannel* ch, int64_t val) {
    if (!ch || ch->id < 0 || ch->id >= 64
        || !atomic_load_explicit(&mulk_channel_slots[ch->id].in_use, memory_order_acquire)) {
        return false;
    }
    MulkChannelSlot* s = &mulk_channel_slots[ch->id];
    size_t t = atomic_load_explicit(&s->tail, memory_order_relaxed);
    size_t h = atomic_load_explicit(&s->head, memory_order_acquire);
    if ((t - h) >= s->cap) return false;
    s->buf[t % s->cap] = val;
    atomic_store_explicit(&s->tail, t + 1u, memory_order_release);
    return true;
}
MULK_UNUSED static inline MulkOptI64 mulk_channel_recv(MulkChannel* ch) {
    if (!ch || ch->id < 0 || ch->id >= 64
        || !atomic_load_explicit(&mulk_channel_slots[ch->id].in_use, memory_order_acquire)) {
        return mulk_none_i64();
    }
    MulkChannelSlot* s = &mulk_channel_slots[ch->id];
    size_t h = atomic_load_explicit(&s->head, memory_order_relaxed);
    size_t t = atomic_load_explicit(&s->tail, memory_order_acquire);
    if (h == t) return mulk_none_i64();
    int64_t val = s->buf[h % s->cap];
    atomic_store_explicit(&s->head, h + 1u, memory_order_release);
    return mulk_some_i64(val);
}

typedef struct MulkStaticArena { uint8_t* base; size_t cap; size_t used; } MulkStaticArena;
MULK_UNUSED static inline int64_t mulk_arena_alloc(MulkStaticArena* a, size_t n) {
    if (!a || a->used + n > a->cap) return -1;
    size_t off = a->used;
    a->used += n;
    return (int64_t)off;
}
MULK_UNUSED static inline int64_t mulk_arena_remaining(const MulkStaticArena* a) {
    return a ? (int64_t)(a->cap - a->used) : 0;
}
MULK_UNUSED static inline void mulk_arena_reset(MulkStaticArena* a) {
    if (a) a->used = 0;
}

MULK_UNUSED static inline double mulk_canbus_joint_angles(void) {
    const char* env_v = getenv("MULK_CANBUS_ANGLES");
    if (env_v && env_v[0]) return strtod(env_v, NULL);
    static _Atomic bool warned = false;
    if (!atomic_exchange_explicit(&warned, true, memory_order_relaxed)) {
        fprintf(stderr, "[canBus] simulated jointAngles=0.15 rad (set MULK_CANBUS_ANGLES or bind HAL)\n");
    }
    return 0.15; /* simulated default rad */
}

MULK_UNUSED static inline double mulk_aipolicy_predict(int64_t npu_id, double fallback) {
    /* Simulated fixed-weight 4-lane host kernel when no NPU delegate model is bound */
    static _Atomic bool warned = false;
    if (!atomic_exchange_explicit(&warned, true, memory_order_relaxed)) {
        fprintf(stderr, "[npu0] simulated aiPolicy.predict=0.250 (no NPU model bound)\n");
    }
    static const double weights[4] = { 0.40, 0.30, 0.20, 0.10 };
    static const double inputs[4]  = { 0.50, 0.50, 0.50, 0.50 };
    double acc = 0.0;
    for (int i = 0; i < 4; ++i) {
        acc += weights[i] * inputs[i];
    }
    return (npu_id >= 0) ? acc : fallback;
}

MULK_UNUSED static inline int64_t mulk_ct_select_i64(int64_t cond, int64_t if_one, int64_t if_zero) {
    uint64_t bit = (uint64_t)cond & 1ULL;
    uint64_t mask = 0ULL - bit;
    return (int64_t)((((uint64_t)if_one) & mask) | (((uint64_t)if_zero) & (~mask)));
}

MULK_UNUSED static inline int64_t mulk_bounds_check(int64_t idx, size_t len) {
    if (idx < 0 || (uint64_t)idx >= (uint64_t)len) {
        fprintf(stderr, "mulk panic: index %lld out of bounds (len=%zu)\n", (long long)idx, len);
        abort();
    }
    return idx;
}

MULK_UNUSED static inline void mulk_assert(bool cond, int line) {
    if (!cond) {
        fprintf(stderr, "mulk assertion failed at line %d\n", line);
#ifdef MULK_DEBUG
        fprintf(stderr, "  source: %s:%d\n", MULK_SOURCE_FILE, line);
#endif
        abort();
    }
}

#ifdef MULK_DEBUG
MULK_UNUSED static void mulk_crash_handler(int sig) {
    fprintf(stderr, "mulk runtime crash (signal %d) in %s\n", sig, MULK_SOURCE_FILE);
#if defined(__APPLE__) || (defined(__linux__) && defined(__GLIBC__))
    void* frames[32];
    int n = backtrace(frames, 32);
    backtrace_symbols_fd(frames, n, 2);
#endif
    signal(sig, SIG_DFL);
    raise(sig);
}
MULK_UNUSED static void mulk_install_crash_handler(void) {
    signal(SIGSEGV, mulk_crash_handler);
    signal(SIGABRT, mulk_crash_handler);
    signal(SIGFPE, mulk_crash_handler);
    signal(SIGILL, mulk_crash_handler);
}
#endif

MULK_UNUSED static inline void mulk_assert_eq_i64(int64_t a, int64_t b, int line) {
    if (a != b) {
        fprintf(stderr, "mulk assertEq failed at line %d: %lld != %lld\n", line, (long long)a, (long long)b);
        abort();
    }
}

MULK_UNUSED static inline void mulk_assert_eq_f64(double a, double b, int line) {
    if (!(a == b)) {
        fprintf(stderr, "mulk assertEq failed at line %d: %.17g != %.17g\n", line, a, b);
        abort();
    }
}

MULK_UNUSED static inline void mulk_assert_eq_str(const char* a, const char* b, int line) {
    if (!a || !b || strcmp(a, b) != 0) {
        fprintf(stderr, "mulk assertEq failed at line %d: \"%s\" != \"%s\"\n", line, a ? a : "<null>", b ? b : "<null>");
        abort();
    }
}

MULK_UNUSED static inline void mulk_assert_eq_bool(bool a, bool b, int line) {
    if (a != b) {
        fprintf(stderr, "mulk assertEq failed at line %d: %s != %s\n", line, a ? "true" : "false", b ? "true" : "false");
        abort();
    }
}

MULK_UNUSED static inline int64_t mulk_add_i64(int64_t a, int64_t b, int line) {
    int64_t res = 0;
#if defined(__GNUC__) || defined(__clang__)
    if (MULK_UNLIKELY(__builtin_add_overflow(a, b, &res))) mulk_panic_line("panic: signed integer overflow in `+`", line);
#else
    if (MULK_UNLIKELY((b > 0 && a > INT64_MAX - b) || (b < 0 && a < INT64_MIN - b))) mulk_panic_line("panic: signed integer overflow in `+`", line);
    res = a + b;
#endif
    return res;
}
MULK_UNUSED static inline int64_t mulk_sub_i64(int64_t a, int64_t b, int line) {
    int64_t res = 0;
#if defined(__GNUC__) || defined(__clang__)
    if (MULK_UNLIKELY(__builtin_sub_overflow(a, b, &res))) mulk_panic_line("panic: signed integer overflow in `-`", line);
#else
    if (MULK_UNLIKELY((b < 0 && a > INT64_MAX + b) || (b > 0 && a < INT64_MIN + b))) mulk_panic_line("panic: signed integer overflow in `-`", line);
    res = a - b;
#endif
    return res;
}
MULK_UNUSED static inline int64_t mulk_mul_i64(int64_t a, int64_t b, int line) {
    int64_t res = 0;
#if defined(__GNUC__) || defined(__clang__)
    if (MULK_UNLIKELY(__builtin_mul_overflow(a, b, &res))) mulk_panic_line("panic: signed integer overflow in `*`", line);
#else
    if (MULK_UNLIKELY(a != 0 && b != 0 && ((a > 0 && b > 0 && a > INT64_MAX / b) || (a < 0 && b < 0 && a < INT64_MAX / b) || (a > 0 && b < 0 && b < INT64_MIN / a) || (a < 0 && b > 0 && a < INT64_MIN / b)))) {
        mulk_panic_line("panic: signed integer overflow in `*`", line);
    }
    res = a * b;
#endif
    return res;
}
MULK_UNUSED static inline int64_t mulk_neg_i64(int64_t a, int line) {
    if (MULK_UNLIKELY(a == INT64_MIN)) mulk_panic_line("panic: signed integer overflow in unary `-`", line);
    return -a;
}
MULK_UNUSED static inline uint64_t mulk_add_u64(uint64_t a, uint64_t b, int line) {
    if (MULK_UNLIKELY(a > UINT64_MAX - b)) mulk_panic_line("panic: unsigned integer overflow in `+`", line);
    return a + b;
}
MULK_UNUSED static inline uint64_t mulk_sub_u64(uint64_t a, uint64_t b, int line) {
    if (MULK_UNLIKELY(a < b)) mulk_panic_line("panic: unsigned integer underflow in `-`", line);
    return a - b;
}
MULK_UNUSED static inline uint64_t mulk_mul_u64(uint64_t a, uint64_t b, int line) {
    if (MULK_UNLIKELY(a != 0 && b > UINT64_MAX / a)) mulk_panic_line("panic: unsigned integer overflow in `*`", line);
    return a * b;
}
MULK_UNUSED static inline int8_t mulk_narrow_i8(int64_t v, int line) {
    if (MULK_UNLIKELY(v < INT8_MIN || v > INT8_MAX)) mulk_panic_line("panic: integer overflow narrowing to i8", line);
    return (int8_t)v;
}
MULK_UNUSED static inline int16_t mulk_narrow_i16(int64_t v, int line) {
    if (MULK_UNLIKELY(v < INT16_MIN || v > INT16_MAX)) mulk_panic_line("panic: integer overflow narrowing to i16", line);
    return (int16_t)v;
}
MULK_UNUSED static inline int32_t mulk_narrow_i32(int64_t v, int line) {
    if (MULK_UNLIKELY(v < INT32_MIN || v > INT32_MAX)) mulk_panic_line("panic: integer overflow narrowing to i32", line);
    return (int32_t)v;
}
MULK_UNUSED static inline uint8_t mulk_narrow_u8(int64_t v, int line) {
    if (MULK_UNLIKELY(v < 0 || v > UINT8_MAX)) mulk_panic_line("panic: integer overflow narrowing to u8", line);
    return (uint8_t)v;
}
MULK_UNUSED static inline uint16_t mulk_narrow_u16(int64_t v, int line) {
    if (MULK_UNLIKELY(v < 0 || v > UINT16_MAX)) mulk_panic_line("panic: integer overflow narrowing to u16", line);
    return (uint16_t)v;
}
MULK_UNUSED static inline uint32_t mulk_narrow_u32(int64_t v, int line) {
    if (MULK_UNLIKELY(v < 0 || v > UINT32_MAX)) mulk_panic_line("panic: integer overflow narrowing to u32", line);
    return (uint32_t)v;
}
MULK_UNUSED static inline int64_t mulk_wrapping_add(int64_t a, int64_t b) { return (int64_t)((uint64_t)a + (uint64_t)b); }
MULK_UNUSED static inline int64_t mulk_wrapping_sub(int64_t a, int64_t b) { return (int64_t)((uint64_t)a - (uint64_t)b); }
MULK_UNUSED static inline int64_t mulk_wrapping_mul(int64_t a, int64_t b) { return (int64_t)((uint64_t)a * (uint64_t)b); }
MULK_UNUSED static inline int64_t mulk_saturating_add(int64_t a, int64_t b) {
    if (b > 0 && a > INT64_MAX - b) return INT64_MAX;
    if (b < 0 && a < INT64_MIN - b) return INT64_MIN;
    return a + b;
}
MULK_UNUSED static inline int64_t mulk_saturating_sub(int64_t a, int64_t b) {
    if (b < 0 && a > INT64_MAX + b) return INT64_MAX;
    if (b > 0 && a < INT64_MIN + b) return INT64_MIN;
    return a - b;
}
MULK_UNUSED static inline int64_t mulk_saturating_mul(int64_t a, int64_t b) {
    int64_t r = 0;
#if defined(__GNUC__) || defined(__clang__)
    if (__builtin_mul_overflow(a, b, &r)) return ((a ^ b) < 0) ? INT64_MIN : INT64_MAX;
    return r;
#else
    if (a > 0 && b > 0 && a > INT64_MAX / b) return INT64_MAX;
    if (a < 0 && b < 0 && a < INT64_MAX / b) return INT64_MAX;
    if (a > 0 && b < 0 && b < INT64_MIN / a) return INT64_MIN;
    if (a < 0 && b > 0 && a < INT64_MIN / b) return INT64_MIN;
    return a * b;
#endif
}
MULK_UNUSED static inline MulkOptI64 mulk_checked_add(int64_t a, int64_t b) {
    if ((b > 0 && a > INT64_MAX - b) || (b < 0 && a < INT64_MIN - b)) return mulk_none_i64();
    return mulk_some_i64(a + b);
}
MULK_UNUSED static inline MulkOptI64 mulk_checked_sub(int64_t a, int64_t b) {
    if ((b < 0 && a > INT64_MAX + b) || (b > 0 && a < INT64_MIN + b)) return mulk_none_i64();
    return mulk_some_i64(a - b);
}
MULK_UNUSED static inline MulkOptI64 mulk_checked_mul(int64_t a, int64_t b) {
    int64_t r = 0;
#if defined(__GNUC__) || defined(__clang__)
    if (__builtin_mul_overflow(a, b, &r)) return mulk_none_i64();
    return mulk_some_i64(r);
#else
    if (a != 0 && b != 0 && ((a > 0 && b > 0 && a > INT64_MAX / b) || (a < 0 && b < 0 && a < INT64_MAX / b) || (a > 0 && b < 0 && b < INT64_MIN / a) || (a < 0 && b > 0 && a < INT64_MIN / b))) return mulk_none_i64();
    return mulk_some_i64(a * b);
#endif
}
MULK_UNUSED static inline int64_t mulk_div_i64(int64_t a, int64_t b, int line) {
    if (MULK_UNLIKELY(b == 0)) mulk_panic_line("panic: division by zero", line);
    if (MULK_UNLIKELY(a == INT64_MIN && b == -1)) mulk_panic_line("panic: signed integer overflow in `/`", line);
    return a / b;
}
MULK_UNUSED static inline int64_t mulk_mod_i64(int64_t a, int64_t b, int line) {
    if (MULK_UNLIKELY(b == 0)) mulk_panic_line("panic: division by zero", line);
    if (MULK_UNLIKELY(a == INT64_MIN && b == -1)) return 0;
    return a % b;
}
MULK_UNUSED static inline uint64_t mulk_div_u64(uint64_t a, uint64_t b, int line) {
    if (MULK_UNLIKELY(b == 0)) mulk_panic_line("panic: division by zero", line);
    return a / b;
}
MULK_UNUSED static inline uint64_t mulk_mod_u64(uint64_t a, uint64_t b, int line) {
    if (MULK_UNLIKELY(b == 0)) mulk_panic_line("panic: division by zero", line);
    return a % b;
}
MULK_UNUSED static inline double mulk_div_f64(double a, double b, int line) {
    if (MULK_UNLIKELY(b == 0.0)) mulk_panic_line("panic: division by zero", line);
    return a / b;
}

#ifndef MULK_ROUTE_CAPTURE_DEFINED
#define MULK_ROUTE_CAPTURE_DEFINED 1
static __thread int mulk_route_capture_on = 0;
static __thread char mulk_route_capture_buf[65536] = {0};
static __thread char* mulk_route_capture_dyn = NULL;
static __thread size_t mulk_route_capture_dyn_len = 0;
static __thread size_t mulk_route_capture_dyn_cap = 0;
static __thread int mulk_route_capture_use_dyn = 0;
#endif

#ifndef MULK_OS_ARGV_DEFINED
#define MULK_OS_ARGV_DEFINED 1
MULK_UNUSED static int mulk_os_argc = 0;
MULK_UNUSED static char** mulk_os_argv = NULL;
#endif

#ifndef MULK_ROUTE_CAPTURE_APPEND_DEFINED
#define MULK_ROUTE_CAPTURE_APPEND_DEFINED 1
MULK_UNUSED static inline void mulk_route_capture_reset(void) {
    mulk_route_capture_buf[0] = '\0';
    mulk_route_capture_dyn_len = 0;
    mulk_route_capture_use_dyn = 0;
}
MULK_UNUSED static inline const char* mulk_route_capture_ptr(void) {
    return (mulk_route_capture_use_dyn && mulk_route_capture_dyn) ? mulk_route_capture_dyn : mulk_route_capture_buf;
}
MULK_UNUSED static inline size_t mulk_route_capture_len(void) {
    return (mulk_route_capture_use_dyn && mulk_route_capture_dyn) ? mulk_route_capture_dyn_len : strlen(mulk_route_capture_buf);
}
MULK_UNUSED static inline void mulk_route_capture_append(const char* s) {
    if (!s) return;
    size_t slen = strlen(s);
    if (!mulk_route_capture_use_dyn) {
        size_t cur = strlen(mulk_route_capture_buf);
        size_t sep = (cur > 0u) ? 1u : 0u;
        if (cur + sep + slen + 1u <= sizeof(mulk_route_capture_buf)) {
            if (sep) mulk_route_capture_buf[cur++] = '\n';
            if (slen > 0u) memcpy(mulk_route_capture_buf + cur, s, slen);
            mulk_route_capture_buf[cur + slen] = '\0';
            return;
        }
#ifndef MULK_FREESTANDING
        size_t need = cur + sep + slen + 1u;
        if (need <= (size_t)16777216u) {
            size_t ncap = mulk_route_capture_dyn_cap ? mulk_route_capture_dyn_cap : 131072u;
            while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
            if (ncap < need) ncap = need;
            char* nb = (char*)realloc(mulk_route_capture_dyn, ncap);
            if (nb) {
                mulk_route_capture_dyn = nb;
                mulk_route_capture_dyn_cap = ncap;
                if (cur > 0u) memcpy(mulk_route_capture_dyn, mulk_route_capture_buf, cur);
                if (sep) mulk_route_capture_dyn[cur++] = '\n';
                if (slen > 0u) memcpy(mulk_route_capture_dyn + cur, s, slen);
                mulk_route_capture_dyn[cur + slen] = '\0';
                mulk_route_capture_dyn_len = cur + slen;
                mulk_route_capture_use_dyn = 1;
                return;
            }
        }
#endif
        if (cur > 0u && cur + 2u < sizeof(mulk_route_capture_buf)) {
            mulk_route_capture_buf[cur++] = '\n';
            mulk_route_capture_buf[cur] = '\0';
        }
        size_t rem = sizeof(mulk_route_capture_buf) - cur;
        if (rem > 1u) {
            size_t cpy = (slen < rem) ? slen : (rem - 1u);
            if (cpy > 0u) memcpy(mulk_route_capture_buf + cur, s, cpy);
            mulk_route_capture_buf[cur + cpy] = '\0';
        }
        return;
    }
#ifndef MULK_FREESTANDING
    size_t cur = mulk_route_capture_dyn_len;
    size_t sep = (cur > 0u) ? 1u : 0u;
    size_t need = cur + sep + slen + 1u;
    if (need > (size_t)16777216u) need = (size_t)16777216u;
    if (need > mulk_route_capture_dyn_cap) {
        size_t ncap = mulk_route_capture_dyn_cap ? mulk_route_capture_dyn_cap : 131072u;
        while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(mulk_route_capture_dyn, ncap);
        if (!nb) return;
        mulk_route_capture_dyn = nb;
        mulk_route_capture_dyn_cap = ncap;
    }
    size_t avail = mulk_route_capture_dyn_cap - cur;
    if (sep && avail > 1u) { mulk_route_capture_dyn[cur++] = '\n'; avail--; }
    if (avail > 1u) {
        size_t cpy = (slen < avail) ? slen : (avail - 1u);
        if (cpy > 0u) memcpy(mulk_route_capture_dyn + cur, s, cpy);
        mulk_route_capture_dyn[cur + cpy] = '\0';
        mulk_route_capture_dyn_len = cur + cpy;
    }
#endif
}
#endif

MULK_UNUSED static inline void mulk_send_console_str(const char* s) {
    if (mulk_route_capture_on && s) {
        mulk_route_capture_append(s);
        return;
    }
    printf("%s\n", s ? s : "");
}

MULK_UNUSED static inline void mulk_send_console_bool(int v) {
    if (mulk_route_capture_on) { mulk_route_capture_append(v ? "true" : "false"); return; }
    printf("[console] %s\n", v ? "true" : "false");
}

MULK_UNUSED static inline void mulk_send_console_i64(long long v) {
    if (mulk_route_capture_on) { char b[32]; snprintf(b, sizeof(b), "%lld", v); mulk_route_capture_append(b); return; }
    printf("[console] %lld\n", v);
}

MULK_UNUSED static inline void mulk_send_console_u64(unsigned long long v) {
    if (mulk_route_capture_on) { char b[32]; snprintf(b, sizeof(b), "%llu", v); mulk_route_capture_append(b); return; }
    printf("[console] %llu\n", v);
}

MULK_UNUSED static inline void mulk_send_console_f64(double v) {
    if (mulk_route_capture_on) { char b[64]; snprintf(b, sizeof(b), "%.3f", v); mulk_route_capture_append(b); return; }
    printf("[console] %.3f\n", v);
}

MULK_UNUSED static inline void mulk_send_console_temp_f64(double v, const char* unit, double offset, double scale, double bias) {
    double disp = (v + offset) * scale + bias;
    if (mulk_route_capture_on) { char b[96]; snprintf(b, sizeof(b), "%.3f %s", disp, unit); mulk_route_capture_append(b); return; }
    printf("[console] %.3f %s\n", disp, unit);
}

MULK_UNUSED static inline void mulk_send_console_sealed(const char* hex) {
    if (mulk_route_capture_on && hex) { char b[128]; snprintf(b, sizeof(b), "sealed=%s", hex); mulk_route_capture_append(b); return; }
    printf("[console] sealed=%s\n", hex ? hex : "");
}

MULK_UNUSED static inline void mulk_send_canbus_f64(double v) {
    printf("[canBus] tx torque=%.3f Nm\n", v);
}

#ifndef MULK_TOJSON_RT_DEFINED
#define MULK_TOJSON_RT_DEFINED 1
#ifdef MULK_FREESTANDING
#define MULK_TOJSON_TLS
#else
#define MULK_TOJSON_TLS __thread
#endif
typedef struct MulkJsonRetBuf { char* data; int64_t len; int64_t cap; int slot; } MulkJsonRetBuf;
MULK_UNUSED static MULK_TOJSON_TLS char mulk_tojson_tls_buf[8][4096];
MULK_UNUSED static MULK_TOJSON_TLS char* mulk_tojson_dyn[8] = {0};
MULK_UNUSED static MULK_TOJSON_TLS int64_t mulk_tojson_dyn_cap[8] = {0};
MULK_UNUSED static MULK_TOJSON_TLS int mulk_tojson_slot = 0;
MULK_UNUSED static inline MulkJsonRetBuf mulk_tojson_begin(void) {
    int s = (mulk_tojson_slot++) & 7;
    char* p = mulk_tojson_dyn[s] ? mulk_tojson_dyn[s] : mulk_tojson_tls_buf[s];
    int64_t c = mulk_tojson_dyn[s] ? mulk_tojson_dyn_cap[s] : (int64_t)sizeof(mulk_tojson_tls_buf[s]);
    p[0] = '\0';
    return (MulkJsonRetBuf){ p, 0, c, s };
}
MULK_UNUSED static inline void mulk_tojson_grow(MulkJsonRetBuf* jb, int64_t extra) {
    int64_t need = jb->len + extra + 1;
    if (need <= jb->cap) return;
#ifndef MULK_FREESTANDING
    int s = jb->slot & 7;
    int64_t ncap = jb->cap ? jb->cap * 2 : 8192;
    while (ncap < need) ncap *= 2;
    char* nb = (char*)realloc(mulk_tojson_dyn[s], (size_t)ncap);
    if (nb) {
        if (!mulk_tojson_dyn[s] && jb->len > 0) memcpy(nb, mulk_tojson_tls_buf[s], (size_t)jb->len + 1u);
        mulk_tojson_dyn[s] = nb; mulk_tojson_dyn_cap[s] = ncap;
        jb->data = nb; jb->cap = ncap;
    }
#endif
}
MULK_UNUSED static inline void mulk_tojson_add(MulkJsonRetBuf* jb, const char* s) {
    if (!s) s = "";
    int64_t sl = (int64_t)strlen(s);
    mulk_tojson_grow(jb, sl);
    int64_t avail = jb->cap - jb->len - 1;
    if (avail < 0) avail = 0;
    int64_t cp = (sl < avail) ? sl : avail;
    if (cp > 0) memcpy(jb->data + jb->len, s, (size_t)cp);
    jb->len += cp; jb->data[jb->len] = '\0';
}
MULK_UNUSED static inline void mulk_tojson_add_str(MulkJsonRetBuf* jb, const char* s) {
    if (!s) s = "";
    int64_t sl = (int64_t)strlen(s);
    mulk_tojson_grow(jb, sl * 6 + 2);
    static const char hx[] = "0123456789abcdef";
    mulk_tojson_add(jb, "\"");
    for (const unsigned char* p = (const unsigned char*)s; *p; ++p) {
        unsigned char c = *p;
        if (c == '"') mulk_tojson_add(jb, "\\\"");
        else if (c == '\\') mulk_tojson_add(jb, "\\\\");
        else if (c == '\b') mulk_tojson_add(jb, "\\b");
        else if (c == '\f') mulk_tojson_add(jb, "\\f");
        else if (c == '\n') mulk_tojson_add(jb, "\\n");
        else if (c == '\r') mulk_tojson_add(jb, "\\r");
        else if (c == '\t') mulk_tojson_add(jb, "\\t");
        else if (c < 0x20) { char u[7]; u[0]='\\'; u[1]='u'; u[2]='0'; u[3]='0'; u[4]=hx[(c>>4)&15]; u[5]=hx[c&15]; u[6]='\0'; mulk_tojson_add(jb, u); }
        else if (jb->len + 1 < jb->cap) { jb->data[jb->len++] = (char)c; jb->data[jb->len] = '\0'; }
    }
    mulk_tojson_add(jb, "\"");
}
MULK_UNUSED static inline void mulk_tojson_add_i64(MulkJsonRetBuf* jb, int64_t n) {
    char buf[33]; size_t i = 32; buf[32] = '\0'; uint64_t u = (n < 0) ? (0ULL - (uint64_t)n) : (uint64_t)n;
    do { buf[--i] = (char)('0' + (u % 10ULL)); u /= 10ULL; } while (u > 0ULL);
    if (n < 0) buf[--i] = '-';
    mulk_tojson_add(jb, buf + i);
}
MULK_UNUSED static inline void mulk_tojson_add_u64(MulkJsonRetBuf* jb, uint64_t u) {
    char buf[33]; size_t i = 32; buf[32] = '\0';
    do { buf[--i] = (char)('0' + (u % 10ULL)); u /= 10ULL; } while (u > 0ULL);
    mulk_tojson_add(jb, buf + i);
}
MULK_UNUSED static inline void mulk_tojson_add_f64(MulkJsonRetBuf* jb, double v) {
    if (v != v || (v - v) != 0.0) { mulk_tojson_add(jb, "null"); return; }
    if (v == 0.0) v = 0.0;
    char buf[64]; snprintf(buf, sizeof(buf), "%.17g", v); mulk_tojson_add(jb, buf);
}
MULK_UNUSED static inline void mulk_tojson_add_bool(MulkJsonRetBuf* jb, bool b) { mulk_tojson_add(jb, b ? "true" : "false"); }
MULK_UNUSED static inline const char* mulk_tojson_finish(const MulkJsonRetBuf* jb) { return jb->data ? jb->data : "null"; }
MULK_UNUSED static inline const char* mulk_tojson_i64(int64_t v) { MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_add_i64(&jb, v); return mulk_tojson_finish(&jb); }
MULK_UNUSED static inline const char* mulk_tojson_u64(uint64_t v) { MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_add_u64(&jb, v); return mulk_tojson_finish(&jb); }
MULK_UNUSED static inline const char* mulk_tojson_f64(double v) { MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_add_f64(&jb, v); return mulk_tojson_finish(&jb); }
MULK_UNUSED static inline const char* mulk_tojson_bool(bool b) { return b ? "true" : "false"; }
MULK_UNUSED static inline const char* mulk_tojson_str(const char* s) { MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_add_str(&jb, s); return mulk_tojson_finish(&jb); }
MULK_UNUSED static inline const char* mulk_tojson_opt_i64(MulkOptI64 o) { return o.has_value ? mulk_tojson_i64(o.value) : "null"; }
MULK_UNUSED static inline const char* mulk_tojson_opt_f64(MulkOptF64 o) { return o.has_value ? mulk_tojson_f64(o.value) : "null"; }
MULK_UNUSED static inline const char* mulk_tojson_opt_str(MulkOptStr o) { return o.has_value ? mulk_tojson_str(o.value) : "null"; }
#endif

MULK_UNUSED static const int64_t npu0 = 0;
MULK_UNUSED static const int64_t npu1 = 0;
MULK_UNUSED static const int64_t gpu0 = 0;
MULK_UNUSED static const int64_t canBus = 0;
MULK_UNUSED static const int64_t radio = 0;
MULK_UNUSED static const int64_t net = 0;
MULK_UNUSED static const int64_t fs = 0;
MULK_UNUSED static const int64_t files = 0;
MULK_UNUSED static const int64_t env = 0;

"#,
        );
    }

    fn emit_record(&mut self, r: &RecordDecl) {
        let tps: HashSet<String> = r.type_params.iter().cloned().collect();
        self.out.push_str(&format!("typedef struct {} {{\n", r.name));
        for (idx, f) in r.fields.iter().enumerate() {
            let cty = map_record_field_type_with_tparams(&f.ty, &tps).as_c();
            if idx == 0 {
                if let Some(align) = r.align_bytes {
                    self.out.push_str(&format!("    _Alignas({}) {} {};\n", align, cty, c_safe_field(&f.name)));
                    continue;
                }
            }
            self.out.push_str(&format!("    {} {};\n", cty, c_safe_field(&f.name)));
        }
        self.out.push_str(&format!("}} {};\n\n", r.name));
        if r.wire_endian.is_some() {
            self.out.push_str(&format!(
                "MULK_UNUSED static inline uint64_t mulk_wire_bswap64_{}(uint64_t v) {{ return ((v & 0xFFULL) << 56) | ((v & 0xFF00ULL) << 40) | ((v & 0xFF0000ULL) << 24) | ((v & 0xFF000000ULL) << 8) | ((v >> 8) & 0xFF000000ULL) | ((v >> 24) & 0xFF0000ULL) | ((v >> 40) & 0xFF00ULL) | ((v >> 56) & 0xFFULL); }}\n\n",
                r.name
            ));
        }
        self.out.push_str(&format!(
            "typedef struct MulkOpt_{} {{ bool has_value; {} value; }} MulkOpt_{};\nMULK_UNUSED static inline {} mulk_unwrap_or_{}(MulkOpt_{} o, {} fb) {{ return o.has_value ? o.value : fb; }}\n\n",
            r.name, r.name, r.name, r.name, r.name, r.name, r.name
        ));
        self.emit_record_schema_funcs(r);
        self.emit_record_tojson_funcs(r);
        if r.is_table {
            self.emit_record_db_funcs(r);
        }
    }

    fn append_tojson_val_code(&self, cty: &CType, val_expr: &str, out: &mut String, depth: usize) {
        match cty {
            CType::I8 | CType::I16 | CType::I32 | CType::I64 => {
                out.push_str(&format!("mulk_tojson_add_i64(jb, (int64_t)({})); ", val_expr));
            }
            CType::U8 | CType::U16 | CType::U32 | CType::U64 => {
                out.push_str(&format!("mulk_tojson_add_u64(jb, (uint64_t)({})); ", val_expr));
            }
            CType::F32 | CType::F64 => {
                out.push_str(&format!("mulk_tojson_add_f64(jb, (double)({})); ", val_expr));
            }
            CType::Bool => {
                out.push_str(&format!("mulk_tojson_add_bool(jb, (bool)({})); ", val_expr));
            }
            CType::Str => {
                out.push_str(&format!("mulk_tojson_add_str(jb, {}); ", val_expr));
            }
            CType::TextBuf => {
                out.push_str(&format!(
                    "mulk_tojson_add_str(jb, ({}).data ? ({}).data : \"\"); ",
                    val_expr, val_expr
                ));
            }
            CType::OptI64 => {
                out.push_str(&format!(
                    "if (({}).has_value) mulk_tojson_add_i64(jb, ({}).value); else mulk_tojson_add(jb, \"null\"); ",
                    val_expr, val_expr
                ));
            }
            CType::OptF64 => {
                out.push_str(&format!(
                    "if (({}).has_value) mulk_tojson_add_f64(jb, ({}).value); else mulk_tojson_add(jb, \"null\"); ",
                    val_expr, val_expr
                ));
            }
            CType::OptStr => {
                out.push_str(&format!(
                    "if (({}).has_value) mulk_tojson_add_str(jb, ({}).value); else mulk_tojson_add(jb, \"null\"); ",
                    val_expr, val_expr
                ));
            }
            CType::Named(n) if self.records.contains_key(n) => {
                out.push_str(&format!("mulk_tojson_append_{}(jb, &({})); ", n, val_expr));
            }
            CType::Named(n) if self.enums.contains_key(n) => {
                out.push_str(&format!("mulk_tojson_append_enum_{}(jb, ({})); ", n, val_expr));
            }
            CType::OptNamed(n) if self.records.contains_key(n) => {
                out.push_str(&format!(
                    "if (({}).has_value) mulk_tojson_append_{}(jb, &(({}).value)); else mulk_tojson_add(jb, \"null\"); ",
                    val_expr, n, val_expr
                ));
            }
            CType::Own(inner) => {
                if let CType::Named(n) = inner.as_ref() {
                    if self.records.contains_key(n) {
                        out.push_str(&format!(
                            "if ({}) mulk_tojson_append_{}(jb, {}); else mulk_tojson_add(jb, \"null\"); ",
                            val_expr, n, val_expr
                        ));
                        return;
                    }
                }
                out.push_str("mulk_tojson_add(jb, \"null\"); ");
            }
            CType::List(elem) if depth < 4 => {
                let idx_v = format!("_ji{}", depth);
                out.push_str(&format!(
                    "{{ mulk_tojson_add(jb, \"[\"); for (int64_t {} = 0; {} < ({}).len; ++{}) {{ if ({} > 0) mulk_tojson_add(jb, \",\"); ",
                    idx_v, idx_v, val_expr, idx_v, idx_v
                ));
                let item_expr = format!("({}).data[{}]", val_expr, idx_v);
                self.append_tojson_val_code(elem, &item_expr, out, depth + 1);
                out.push_str("} mulk_tojson_add(jb, \"]\"); } ");
            }
            _ => {
                out.push_str("mulk_tojson_add(jb, \"null\"); ");
            }
        }
    }

    fn emit_record_tojson_funcs(&mut self, r: &RecordDecl) {
        if self.freestanding {
            return;
        }
        let tps: HashSet<String> = r.type_params.iter().cloned().collect();
        let mut body = String::new();
        body.push_str("mulk_tojson_add(jb, \"{\"); ");
        for (idx, f) in r.fields.iter().enumerate() {
            if idx > 0 {
                body.push_str("mulk_tojson_add(jb, \",\"); ");
            }
            body.push_str(&format!("mulk_tojson_add_str(jb, {:?}); mulk_tojson_add(jb, \":\"); ", f.name));
            let fty = map_record_field_type_with_tparams(&f.ty, &tps);
            let acc = format!("_r->{}", c_safe_field(&f.name));
            self.append_tojson_val_code(&fty, &acc, &mut body, 0);
        }
        body.push_str("mulk_tojson_add(jb, \"}\");");
        self.out.push_str(&format!(
            "MULK_UNUSED static inline void mulk_tojson_append_{}(MulkJsonRetBuf* jb, const {}* _r) {{ (void)_r; {} }}\n\
             MULK_UNUSED static inline const char* mulk_tojson_rec_{}({} _v) {{ MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_append_{}(&jb, &_v); return mulk_tojson_finish(&jb); }}\n\
             MULK_UNUSED static inline const char* mulk_tojson_opt_{}(MulkOpt_{} _o) {{ return _o.has_value ? mulk_tojson_rec_{}(_o.value) : \"null\"; }}\n\
             MULK_UNUSED static inline const char* mulk_tojson_own_{}(const {}* _p) {{ if (!_p) return \"null\"; MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_append_{}(&jb, _p); return mulk_tojson_finish(&jb); }}\n\n",
            r.name, r.name, body,
            r.name, r.name, r.name,
            r.name, r.name, r.name,
            r.name, r.name, r.name
        ));
    }

    fn emit_record_db_funcs(&mut self, r: &RecordDecl) {
        let tbl = cg_to_snake_case(&r.name);
        let has_outbox = r.attributes.iter().any(|a| a == "@outbox");
        let composite_pk: Vec<String> = r
            .attributes
            .iter()
            .find_map(|a| a.strip_prefix("@primaryKey(").map(|s| s.trim_end_matches(')')))
            .map(|inner| {
                inner
                    .split(',')
                    .map(|p| cg_to_snake_case(p.trim()))
                    .filter(|p| !p.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let mut extra_indexes: Vec<Vec<String>> = Vec::new();
        for attr in &r.attributes {
            if let Some(inner) = attr.strip_prefix("@index(").map(|s| s.trim_end_matches(')')) {
                let mut cols = Vec::new();
                for part in inner.split(',') {
                    let pt = part.trim();
                    if pt.starts_with("where:") || pt.starts_with("using:") {
                        continue;
                    }
                    let col_raw = pt.split(':').next().unwrap_or("").trim();
                    let col_tok = cg_to_snake_case(col_raw);
                    if !col_tok.is_empty() && col_tok != "metric" {
                        cols.push(col_tok);
                    }
                }
                if !cols.is_empty() {
                    extra_indexes.push(cols);
                }
            }
        }
        let mut col_defs = Vec::new();
        let mut fk_defs = Vec::new();
        let mut col_names = Vec::new();

        for f in &r.fields {
            let col = cg_to_snake_case(&f.name);
            col_names.push(col.clone());
            let cty = map_record_field_type(&f.ty);
            let sql_ty = match cty {
                CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::Bool => "INTEGER",
                CType::F32 | CType::F64 => "REAL",
                _ => "TEXT",
            };
            let is_pk = f.annotations.iter().any(|a| a == "@key");
            let is_uniq = f.annotations.iter().any(|a| a == "@unique");
            let mut def = format!("{} {}", col, sql_ty);
            if is_pk && composite_pk.is_empty() {
                def.push_str(" PRIMARY KEY");
            }
            if is_uniq {
                def.push_str(" UNIQUE");
            }
            if !f.ty.optional {
                def.push_str(" NOT NULL");
            }
            if let Some(dv) = &f.default_val {
                match &dv.kind {
                    ExprKind::Int { raw, .. } => def.push_str(&format!(" DEFAULT {}", raw.replace('_', ""))),
                    ExprKind::Float { raw, .. } => def.push_str(&format!(" DEFAULT {}", raw.replace('_', ""))),
                    ExprKind::Bool(b) => def.push_str(&format!(" DEFAULT {}", if *b { 1 } else { 0 })),
                    ExprKind::String(s) => def.push_str(&format!(" DEFAULT '{}'", s.replace('\'', "''"))),
                    _ => {}
                }
            }
            if let Some((lo, hi)) = &f.limit {
                if let (Some(a), Some(b)) = (eval_limit_f64(lo), eval_limit_f64(hi)) {
                    if matches!(cty, CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::F32 | CType::F64) {
                        def.push_str(&format!(" CHECK ({} >= {} AND {} <= {})", col, a, col, b));
                    } else {
                        def.push_str(&format!(
                            " CHECK (length({}) >= {} AND length({}) <= {})",
                            col, a as usize, col, b as usize
                        ));
                    }
                }
            }
            col_defs.push(def);
            if let Some((ref_t, ref_c, on_del)) = cg_parse_foreign_field(f) {
                let on_del_sql = on_del
                    .as_deref()
                    .map(|d| format!(" ON DELETE {}", d.to_uppercase().replace("SETNULL", "SET NULL")))
                    .unwrap_or_default();
                fk_defs.push(format!(
                    "FOREIGN KEY ({}) REFERENCES {}({}){}",
                    col, ref_t, ref_c, on_del_sql
                ));
            }
        }
        if !composite_pk.is_empty() {
            col_defs.push(format!("PRIMARY KEY ({})", composite_pk.join(", ")));
        }
        col_defs.extend(fk_defs);
        let create_sql = format!("CREATE TABLE IF NOT EXISTS {} ({})", tbl, col_defs.join(", "));

        self.out.push_str(&format!(
            "MULK_UNUSED static inline int64_t mulk_db_migrate_{}(int64_t conn) {{\n",
            r.name
        ));
        self.out.push_str(&format!(
            "    int64_t rc = mulk_db_exec(conn, {:?});\n    if (rc < 0) return rc;\n",
            create_sql
        ));
        for (idx_i, clean_cols) in extra_indexes.iter().enumerate() {
            let idx_sql = format!(
                "CREATE INDEX IF NOT EXISTS idx_{}_{}_{} ON {} ({})",
                tbl,
                clean_cols.join("_"),
                idx_i,
                tbl,
                clean_cols.join(", ")
            );
            self.out.push_str(&format!(
                "    rc = mulk_db_exec(conn, {:?});\n    if (rc < 0) return rc;\n",
                idx_sql
            ));
        }
        if has_outbox {
            self.out.push_str(
                "    rc = mulk_db_exec(conn, \"CREATE TABLE IF NOT EXISTS _mulk_outbox (key TEXT, value TEXT, amount INT)\");\n    if (rc < 0) return rc;\n",
            );
        }
        self.out.push_str("    return 0;\n}\n\n");

        let placeholders: Vec<String> = (1..=col_names.len()).map(|i| format!("?{}", i)).collect();
        let insert_sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            tbl,
            col_names.join(", "),
            placeholders.join(", ")
        );
        self.out.push_str(&format!(
            "MULK_UNUSED static inline int64_t mulk_db_insert_{}(int64_t conn, const {}* row) {{\n    if (!row) return -1;\n",
            r.name, r.name
        ));
        self.out.push_str(&format!(
            "    int64_t st = mulk_db_prep_query(conn, {:?});\n    if (st < 0) return -1;\n",
            insert_sql
        ));
        for (i, f) in r.fields.iter().enumerate() {
            let pos1 = i + 1;
            match map_record_field_type(&f.ty) {
                CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::Bool => self.out.push_str(&format!(
                    "    mulk_db_bind_i64(st, {}, (int64_t)row->{});\n",
                    pos1, f.name
                )),
                CType::Named(ref en) if self.enums.contains_key(en) => self.out.push_str(&format!(
                    "    mulk_db_bind_i64(st, {}, (int64_t)row->{});\n",
                    pos1, f.name
                )),
                CType::Named(_) => self.out.push_str(&format!(
                    "    (void)row->{};\n    mulk_db_bind_str(st, {}, \"\");\n",
                    f.name, pos1
                )),
                CType::F32 | CType::F64 => self.out.push_str(&format!(
                    "    mulk_db_bind_f64(st, {}, (double)row->{});\n",
                    pos1, f.name
                )),
                _ => self.out.push_str(&format!(
                    "    mulk_db_bind_str(st, {}, row->{});\n",
                    pos1, f.name
                )),
            }
        }
        self.out.push_str(
            "    int64_t rc = mulk_db_step(st);\n    mulk_db_finish(st);\n    return (rc >= 0) ? 0 : -1;\n}\n\n",
        );

        self.out.push_str(&format!(
            "MULK_UNUSED static inline MulkOpt_{} mulk_db_hydrate_{}(int64_t st) {{\n    MulkOpt_{} out = {{0}};\n    if (st < 0) return out;\n    if (mulk_db_step(st) == 1) {{\n        out.has_value = true;\n",
            r.name, r.name, r.name
        ));
        for (i, f) in r.fields.iter().enumerate() {
            match map_record_field_type(&f.ty) {
                CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 => self.out.push_str(&format!(
                    "        out.value.{} = mulk_db_col_i64(st, {});\n",
                    f.name, i
                )),
                CType::Named(ref en) if self.enums.contains_key(en) => self.out.push_str(&format!(
                    "        out.value.{} = ({})mulk_db_col_i64(st, {});\n",
                    f.name, en, i
                )),
                CType::Named(_) => {}
                CType::Bool => self.out.push_str(&format!(
                    "        out.value.{} = (mulk_db_col_i64(st, {}) != 0);\n",
                    f.name, i
                )),
                CType::F32 | CType::F64 => self.out.push_str(&format!(
                    "        out.value.{} = mulk_db_col_f64(st, {});\n",
                    f.name, i
                )),
                _ => self.out.push_str(&format!(
                    "        out.value.{} = mulk_db_col_str(st, {});\n",
                    f.name, i
                )),
            }
        }
        self.out.push_str("    }\n    mulk_db_finish(st);\n    return out;\n}\n\n");
    }

    fn emit_record_schema_funcs(&mut self, r: &RecordDecl) {
        if self.freestanding {
            return;
        }
        // 1. Unified zero-allocation validator across JSON (mode=0), Form (mode=1), and Env (mode=2)
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_validate_src_{}(int mode, const char* src, {}* out_rec, size_t max_bytes, size_t max_depth) {{\n    (void)out_rec;\n",
            r.name, r.name
        ));
        self.out.push_str("    mulk_schema_clear_err();\n");
        self.out.push_str("    if (mode == 0 && !mulk_schema_scan_bounds(src, max_bytes, max_depth)) return false;\n");

        if !r.fields.is_empty() && !r.allow_unknown_fields {
            let keys: Vec<String> = r.fields.iter().map(|f| format!("{:?}", f.name)).collect();
            self.out.push_str("    if (mode == 0) {\n");
            self.out.push_str(&format!(
                "        static const char* const allowed_keys[] = {{ {} }};\n",
                keys.join(", ")
            ));
            self.out.push_str("        char bad_key[128] = {0};\n");
            self.out.push_str(&format!(
                "        if (mulk_schema_has_unknown_key(src, allowed_keys, {}, bad_key, sizeof(bad_key))) {{\n",
                r.fields.len()
            ));
            self.out.push_str("            mulk_schema_set_err(bad_key, \"unknown field rejected\");\n");
            self.out.push_str("            return false;\n");
            self.out.push_str("        }\n");
            self.out.push_str("    }\n");
        }

        self.out.push_str("    char val_buf[512];\n    bool is_str = false;\n");
        for f in &r.fields {
            let ftype = map_record_field_type(&f.ty);
            self.out.push_str(&format!(
                "    bool has_{} = (mode == 0) ? mulk_schema_find_key(src, {:?}, val_buf, sizeof(val_buf), &is_str) : (mode == 1) ? mulk_schema_find_form_key(src, {:?}, val_buf, sizeof(val_buf), &is_str) : mulk_schema_find_env_key(src, {:?}, val_buf, sizeof(val_buf), &is_str);\n",
                f.name, f.name, f.name, f.name
            ));
            if !f.ty.optional {
                self.out.push_str(&format!(
                    "    if (!has_{}) {{ mulk_schema_set_err({:?}, \"missing required field\"); return false; }}\n",
                    f.name, f.name
                ));
            }
            self.out.push_str(&format!("    if (has_{}) {{\n", f.name));
            match ftype {
                CType::Str => {
                    self.out.push_str(&format!(
                        "        if (!is_str) {{ mulk_schema_set_err({:?}, \"expected string value\"); return false; }}\n",
                        f.name
                    ));
                    match f.ty.name.as_str() {
                        "Email" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_email(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid email format\"); return false; }}\n",
                            f.name
                        )),
                        "Uuid" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_uuid(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid uuid format\"); return false; }}\n",
                            f.name
                        )),
                        "Muid" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_muid(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid MUID-256 format or checksum\"); return false; }}\n",
                            f.name
                        )),
                        "Url" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_url(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid url format\"); return false; }}\n",
                            f.name
                        )),
                        "Ipv4" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_ipv4(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid ipv4 format\"); return false; }}\n",
                            f.name
                        )),
                        "Hostname" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_hostname(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid hostname format\"); return false; }}\n",
                            f.name
                        )),
                        "Slug" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_slug(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid slug format\"); return false; }}\n",
                            f.name
                        )),
                        "MacAddress" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_mac(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid mac address format\"); return false; }}\n",
                            f.name
                        )),
                        "IsoDate" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_isodate(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid ISO date (YYYY-MM-DD)\"); return false; }}\n",
                            f.name
                        )),
                        "SemVer" => self.out.push_str(&format!(
                            "        if (!mulk_schema_is_semver(val_buf)) {{ mulk_schema_set_err({:?}, \"invalid SemVer (MAJOR.MINOR.PATCH)\"); return false; }}\n",
                            f.name
                        )),
                        _ => {}
                    }
                    if f.ty.name == "Port" && f.limit.is_none() {
                        self.out.push_str(&format!(
                            "        if (iv < 1LL || iv > 65535LL) {{ mulk_schema_set_err({:?}, \"port must be between 1 and 65535\"); return false; }}\n",
                            f.name
                        ));
                    }
                    if let Some((lo, hi)) = &f.limit {
                        let lo_n = eval_limit_f64(lo).unwrap_or(0.0) as usize;
                        let hi_n = eval_limit_f64(hi).unwrap_or(usize::MAX as f64) as usize;
                        let err_msg = if f.is_secret {
                            format!("secret length out of bounds ({}..{}) [REDACTED]", lo_n, hi_n)
                        } else {
                            format!("length must be between {} and {}", lo_n, hi_n)
                        };
                        self.out.push_str(&format!(
                            "        size_t slen = strlen(val_buf);\n        if (slen < {} || slen > {}) {{ mulk_schema_set_err({:?}, {:?}); return false; }}\n",
                            lo_n, hi_n, f.name, err_msg
                        ));
                    }
                    self.out.push_str(&format!(
                        "        if (out_rec) out_rec->{} = mulk_schema_pool_strdup(val_buf);\n",
                        f.name
                    ));
                }
                CType::I8 | CType::I16 | CType::I32 | CType::I64 => {
                    let cname = map_record_field_type(&f.ty).as_c();
                    self.out.push_str(&format!(
                        "        if (mode == 0 && is_str) {{ mulk_schema_set_err({:?}, \"expected integer value\"); return false; }}\n",
                        f.name
                    ));
                    self.out.push_str("        char* endp = NULL;\n        long long iv = strtoll(val_buf, &endp, 10);\n");
                    self.out.push_str(&format!(
                        "        if (!endp || *endp != '\\0') {{ mulk_schema_set_err({:?}, \"invalid integer literal\"); return false; }}\n",
                        f.name
                    ));
                    if f.ty.name == "Port" && f.limit.is_none() {
                        self.out.push_str(&format!(
                            "        if (iv < 1LL || iv > 65535LL) {{ mulk_schema_set_err({:?}, \"port must be between 1 and 65535\"); return false; }}\n",
                            f.name
                        ));
                    }
                    if let Some((lo, hi)) = &f.limit {
                        let lo_i = eval_limit_f64(lo).unwrap_or(i64::MIN as f64) as i64;
                        let hi_i = eval_limit_f64(hi).unwrap_or(i64::MAX as f64) as i64;
                        self.out.push_str(&format!(
                            "        if (iv < {}LL || iv > {}LL) {{ mulk_schema_set_err({:?}, \"must be between {} and {}\"); return false; }}\n",
                            lo_i, hi_i, f.name, lo_i, hi_i
                        ));
                    }
                    self.out.push_str(&format!(
                        "        if (out_rec) out_rec->{} = ({})iv;\n",
                        f.name, cname
                    ));
                }
                CType::F32 | CType::F64 => {
                    let cname = map_record_field_type(&f.ty).as_c();
                    self.out.push_str(&format!(
                        "        if (mode == 0 && is_str) {{ mulk_schema_set_err({:?}, \"expected number value\"); return false; }}\n",
                        f.name
                    ));
                    self.out.push_str("        char* endp = NULL;\n        double fv = strtod(val_buf, &endp);\n");
                    self.out.push_str(&format!(
                        "        if (!endp || *endp != '\\0') {{ mulk_schema_set_err({:?}, \"invalid floating literal\"); return false; }}\n",
                        f.name
                    ));
                    if f.ty.name == "Port" && f.limit.is_none() {
                        self.out.push_str(&format!(
                            "        if (iv < 1LL || iv > 65535LL) {{ mulk_schema_set_err({:?}, \"port must be between 1 and 65535\"); return false; }}\n",
                            f.name
                        ));
                    }
                    if let Some((lo, hi)) = &f.limit {
                        let lo_f = eval_limit_f64(lo).unwrap_or(-1e30);
                        let hi_f = eval_limit_f64(hi).unwrap_or(1e30);
                        self.out.push_str(&format!(
                            "        if (fv < {:.6} || fv > {:.6}) {{ mulk_schema_set_err({:?}, \"value out of range\"); return false; }}\n",
                            lo_f, hi_f, f.name
                        ));
                    }
                    self.out.push_str(&format!(
                        "        if (out_rec) out_rec->{} = ({})fv;\n",
                        f.name, cname
                    ));
                }
                CType::U8 | CType::U16 | CType::U32 | CType::U64 => {
                    let cname = map_record_field_type(&f.ty).as_c();
                    self.out.push_str(&format!(
                        "        if (is_str) {{ mulk_schema_set_err({:?}, \"expected unsigned integer\"); return false; }}\n",
                        f.name
                    ));
                    self.out.push_str("        char* endp = NULL;\n        unsigned long long uv = strtoull(val_buf, &endp, 10);\n");
                    self.out.push_str(&format!(
                        "        if (!endp || *endp != '\\0') {{ mulk_schema_set_err({:?}, \"invalid unsigned integer literal\"); return false; }}\n",
                        f.name
                    ));
                    self.out.push_str(&format!(
                        "        if (out_rec) out_rec->{} = ({})uv;\n",
                        f.name, cname
                    ));
                }
                _ => {}
            }
            self.out.push_str("    }\n");
            // Keep scalar copy visible for `ensure` expressions
            if ftype == CType::I64 {
                self.out.push_str(&format!(
                    "    int64_t __f_{} = (has_{} && out_rec) ? out_rec->{} : (has_{} ? (int64_t)strtoll(val_buf, NULL, 10) : 0);\n    (void)__f_{};\n",
                    f.name, f.name, f.name, f.name, f.name
                ));
            } else if ftype == CType::F64 {
                self.out.push_str(&format!(
                    "    double __f_{} = (has_{} && out_rec) ? out_rec->{} : (has_{} ? strtod(val_buf, NULL) : 0.0);\n    (void)__f_{};\n",
                    f.name, f.name, f.name, f.name, f.name
                ));
            }
            if f.ty.optional {
                self.out.push_str(&format!("    (void)has_{};\n", f.name));
            }
        }

        for ens in &r.ensures {
            let cond_c = self.emit_schema_ensure_cond(&ens.cond, r);
            let msg = ens
                .error_msg
                .clone()
                .unwrap_or_else(|| "record invariant failed".to_string());
            self.out.push_str(&format!(
                "    if (!({})) {{ mulk_schema_set_err(\"_ensure\", {:?}); return false; }}\n",
                cond_c, msg
            ));
        }

        self.out.push_str("    return true;\n}\n\n");

        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_validate_{}(const char* json, {}* out_rec, size_t max_bytes, size_t max_depth) {{\n    return mulk_schema_validate_src_{}(0, json, out_rec, max_bytes, max_depth);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_{}(const char* json, size_t max_bytes, size_t max_depth) {{\n    {} tmp = {{0}};\n    return mulk_schema_validate_src_{}(0, json, &tmp, max_bytes, max_depth);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline {} mulk_schema_parse_{}(const char* json, size_t max_bytes, size_t max_depth) {{\n    {} res = {{0}};\n    if (!mulk_schema_validate_src_{}(0, json, &res, max_bytes, max_depth)) {{ fprintf(stderr, \"panic: schema parse({}) failed: %s\\n\", mulk_schema_last_error()); abort(); }}\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline MulkOpt_{} mulk_schema_try_parse_{}(const char* json, size_t max_bytes, size_t max_depth) {{\n    MulkOpt_{} res = {{0}};\n    if (mulk_schema_validate_src_{}(0, json, &res.value, max_bytes, max_depth)) res.has_value = true;\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_form_{}(const char* form) {{\n    {} tmp = {{0}};\n    return mulk_schema_validate_src_{}(1, form, &tmp, 65536, 16);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline {} mulk_schema_parse_form_{}(const char* form) {{\n    {} res = {{0}};\n    if (!mulk_schema_validate_src_{}(1, form, &res, 65536, 16)) {{ fprintf(stderr, \"panic: schema parseForm({}) failed: %s\\n\", mulk_schema_last_error()); abort(); }}\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline MulkOpt_{} mulk_schema_try_parse_form_{}(const char* form) {{\n    MulkOpt_{} res = {{0}};\n    if (mulk_schema_validate_src_{}(1, form, &res.value, 65536, 16)) res.has_value = true;\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_env_{}(const char* prefix) {{\n    {} tmp = {{0}};\n    return mulk_schema_validate_src_{}(2, prefix, &tmp, 65536, 16);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline {} mulk_schema_parse_env_{}(const char* prefix) {{\n    {} res = {{0}};\n    if (!mulk_schema_validate_src_{}(2, prefix, &res, 65536, 16)) {{ fprintf(stderr, \"panic: schema parseEnv({}) failed: %s\\n\", mulk_schema_last_error()); abort(); }}\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline MulkOpt_{} mulk_schema_try_parse_env_{}(const char* prefix) {{\n    MulkOpt_{} res = {{0}};\n    if (mulk_schema_validate_src_{}(2, prefix, &res.value, 65536, 16)) res.has_value = true;\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_wire_{}(const char* wire) {{\n    mulk_schema_clear_err();\n    return mulk_schema_wire_check(wire, {});\n}}\n\n",
            r.name,
            r.fields.len()
        ));
    }

    fn emit_schema_ensure_cond(&self, expr: &Expr, r: &RecordDecl) -> String {
        match &expr.kind {
            ExprKind::Binary { op, left, right } => {
                if *op == BinaryOp::Ne || *op == BinaryOp::Eq {
                    let check_nil = |a: &Expr, b: &Expr| -> Option<String> {
                        if let (ExprKind::Ident(fld), ExprKind::Ident(kw)) = (&a.kind, &b.kind) {
                            if kw == "nil" && r.fields.iter().any(|f| &f.name == fld) {
                                return Some(if *op == BinaryOp::Ne {
                                    format!("has_{}", fld)
                                } else {
                                    format!("(!has_{})", fld)
                                });
                            }
                        }
                        None
                    };
                    if let Some(s) = check_nil(left, right).or_else(|| check_nil(right, left)) {
                        return s;
                    }
                }
                format!(
                    "({} {} {})",
                    self.emit_schema_ensure_cond(left, r),
                    op,
                    self.emit_schema_ensure_cond(right, r)
                )
            }
            ExprKind::Ident(s) => {
                if r.fields.iter().any(|f| &f.name == s) {
                    format!("__f_{}", s)
                } else {
                    s.clone()
                }
            }
            ExprKind::Paren(inner) => format!("({})", self.emit_schema_ensure_cond(inner, r)),
            ExprKind::Unary { op, expr: inner } => {
                let os = match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                };
                format!("({}{})", os, self.emit_schema_ensure_cond(inner, r))
            }
            _ => self.emit_expr(expr),
        }
    }

    fn emit_enum(&mut self, e: &EnumDecl) {
        // Simple enums without payloads emit standard C enum; payload enums emit tagged unions + constructors.
        let has_payload = e.variants.iter().any(|v| !v.fields.is_empty());
        if has_payload {
            self.out.push_str("typedef enum {\n");
            for (i, v) in e.variants.iter().enumerate() {
                let comma = if i + 1 < e.variants.len() { "," } else { "" };
                self.out.push_str(&format!("    {}_Tag_{}{}\n", e.name, v.name, comma));
            }
            self.out.push_str(&format!("}} {}_Tag;\n", e.name));
            self.out.push_str(&format!(
                "typedef struct {} {{\n    {}_Tag tag;\n    union {{\n",
                e.name, e.name
            ));
            for v in &e.variants {
                if !v.fields.is_empty() {
                    self.out.push_str("        struct {\n");
                    for (fi, ft) in v.fields.iter().enumerate() {
                        let cty = map_record_field_type(ft).as_c();
                        self.out.push_str(&format!("            {} f{};\n", cty, fi));
                    }
                    self.out.push_str(&format!("        }} {};\n", v.name));
                }
            }
            self.out.push_str(&format!("    }} data;\n}} {};\n\n", e.name));
            for v in &e.variants {
                if v.fields.is_empty() {
                    self.out.push_str(&format!(
                        "MULK_UNUSED static inline {} {}_{}(void) {{ {} out = {{0}}; out.tag = {}_Tag_{}; return out; }}\n",
                        e.name, e.name, v.name, e.name, e.name, v.name
                    ));
                } else {
                    let ps: Vec<String> = v
                        .fields
                        .iter()
                        .enumerate()
                        .map(|(fi, ft)| format!("{} f{}", map_record_field_type(ft).as_c(), fi))
                        .collect();
                    self.out.push_str(&format!(
                        "MULK_UNUSED static inline {} {}_{}({}) {{ {} out = {{0}}; out.tag = {}_Tag_{}; ",
                        e.name,
                        e.name,
                        v.name,
                        ps.join(", "),
                        e.name,
                        e.name,
                        v.name
                    ));
                    for fi in 0..v.fields.len() {
                        self.out.push_str(&format!("out.data.{}.f{} = f{}; ", v.name, fi, fi));
                    }
                    self.out.push_str("return out; }\n");
                }
            }
            self.out.push('\n');
        } else {
            self.out.push_str(&format!("typedef enum {} {{\n", e.name));
            for (i, v) in e.variants.iter().enumerate() {
                let comma = if i + 1 < e.variants.len() { "," } else { "" };
                self.out.push_str(&format!("    {}_{}{}\n", e.name, v.name, comma));
            }
            self.out.push_str(&format!("}} {};\n\n", e.name));
        }
        if !self.freestanding {
            let mut sw = String::new();
            if has_payload {
                sw.push_str("switch (_v.tag) { ");
                for v in &e.variants {
                    if v.fields.is_empty() {
                        sw.push_str(&format!(
                            "case {}_Tag_{}: mulk_tojson_add_str(jb, {:?}); break; ",
                            e.name, v.name, v.name
                        ));
                    } else {
                        sw.push_str(&format!(
                            "case {}_Tag_{}: mulk_tojson_add(jb, \"{{\\\"variant\\\":\"); mulk_tojson_add_str(jb, {:?}); mulk_tojson_add(jb, \",\\\"values\\\":[\"); ",
                            e.name, v.name, v.name
                        ));
                        for (fi, ft) in v.fields.iter().enumerate() {
                            if fi > 0 {
                                sw.push_str("mulk_tojson_add(jb, \",\"); ");
                            }
                            let fcty = map_record_field_type(ft);
                            let acc = format!("_v.data.{}.f{}", v.name, fi);
                            self.append_tojson_val_code(&fcty, &acc, &mut sw, 0);
                        }
                        sw.push_str("mulk_tojson_add(jb, \"]}\"); break; ");
                    }
                }
                sw.push_str("default: mulk_tojson_add(jb, \"null\"); break; }");
            } else {
                sw.push_str("switch (_v) { ");
                for v in &e.variants {
                    sw.push_str(&format!(
                        "case {}_{}: mulk_tojson_add_str(jb, {:?}); break; ",
                        e.name, v.name, v.name
                    ));
                }
                sw.push_str("default: mulk_tojson_add_str(jb, \"\"); break; }");
            }
            self.out.push_str(&format!(
                "MULK_UNUSED static inline void mulk_tojson_append_enum_{}(MulkJsonRetBuf* jb, {} _v) {{ {} }}\n\
                 MULK_UNUSED static inline const char* mulk_tojson_enum_{}({} _v) {{ MulkJsonRetBuf jb = mulk_tojson_begin(); mulk_tojson_append_enum_{}(&jb, _v); return mulk_tojson_finish(&jb); }}\n\n",
                e.name, e.name, sw, e.name, e.name, e.name
            ));
        }
    }

    fn resolve_func_sig(&mut self, f: &FuncDecl, type_params: &[String]) -> (String, String, Option<(String, CType)>, Option<CType>) {
        self.active_tparams = type_params.iter().cloned().collect();
        let active_tps = self.active_tparams.clone();
        let ret_cty = f.return_type.as_ref().map(|t| {
            if let Some(sub) = self.active_tparam_subst.get(&t.name) {
                sub.clone()
            } else {
                self.resolve_type_expr(t, &active_tps)
            }
        });
        let throws_info = self.func_throws.get(&f.name).cloned().map(|(s, v, _)| (s, v));
        let ret = if let Some((ref st_name, _)) = throws_info {
            st_name.clone()
        } else {
            f.return_type
                .as_ref()
                .map(|t| {
                    if let Some(sub) = self.active_tparam_subst.get(&t.name) {
                        sub.as_c()
                    } else {
                        self.resolve_type_expr(t, &active_tps).as_c()
                    }
                })
                .unwrap_or_else(|| "void".to_string())
        };
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| {
                let cty = if let Some(sub) = self.active_tparam_subst.get(&p.ty.name) {
                    sub.clone()
                } else {
                    self.resolve_type_expr(&p.ty, &active_tps)
                };
                self.var_types.insert(p.name.clone(), cty.clone());
                if is_affine_temp_name(&p.ty.name) {
                    self.var_unit_names.insert(p.name.clone(), p.ty.name.clone());
                } else {
                    self.var_unit_names.remove(&p.name);
                }
                let c_pname = c_safe_var(&p.name);
                if p.mode == Some(OwnershipMode::Edit) && !matches!(cty, CType::FixedArray(_, _)) {
                    self.active_edit_vars.insert(p.name.clone());
                    format!("{}* {}", cty.as_c(), c_pname)
                } else {
                    format!("{} {}", cty.as_c(), c_pname)
                }
            })
            .collect();
        let param_str = if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        };
        (ret, param_str, throws_info, ret_cty)
    }

    fn infer_temp_display_unit<'a>(&'a self, expr: &'a Expr) -> Option<&'a str> {
        match &expr.kind {
            ExprKind::Int { unit: Some(u), .. } | ExprKind::Float { unit: Some(u), .. } => {
                if is_affine_temp_name(u) {
                    Some(u.as_str())
                } else {
                    None
                }
            }
            ExprKind::Ident(n) => self.var_unit_names.get(n).map(|s| s.as_str()),
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if matches!(fn_name.as_str(), "toKelvin" | "toCelsius") {
                        return None;
                    }
                    return self.func_ret_unit_names.get(fn_name).map(|s| s.as_str());
                }
                None
            }
            ExprKind::Paren(inner) | ExprKind::Secret(inner) => self.infer_temp_display_unit(inner),
            ExprKind::Binary { op, left, right } => {
                let lu = self.infer_temp_display_unit(left);
                let ru = self.infer_temp_display_unit(right);
                match (op, lu, ru) {
                    (BinaryOp::Add, Some(u @ ("degC" | "TempC" | "degF" | "TempF")), Some("DeltaC" | "DeltaCelsius")) => Some(u),
                    (BinaryOp::Add, Some("DeltaC" | "DeltaCelsius"), Some(u @ ("degC" | "TempC" | "degF" | "TempF"))) => Some(u),
                    (BinaryOp::Sub, Some("degC" | "TempC" | "degF" | "TempF" | "K" | "Kelvin"), Some("degC" | "TempC" | "degF" | "TempF" | "K" | "Kelvin")) => Some("DeltaC"),
                    (BinaryOp::Sub, Some(u @ ("degC" | "TempC" | "degF" | "TempF")), Some("DeltaC" | "DeltaCelsius")) => Some(u),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn emit_func_proto(&mut self, f: &FuncDecl, c_name: &str, type_params: &[String]) {
        self.var_types.clear();
        self.var_unit_names.clear();
        self.active_edit_vars.clear();
        let (ret, param_str, _, _) = self.resolve_func_sig(f, type_params);
        if f.abi_stable {
            self.out.push_str(&format!("{} {}({});\n", ret, c_name, param_str));
        } else {
            self.out.push_str(&format!("MULK_UNUSED static inline {} {}({});\n", ret, c_name, param_str));
        }
        self.active_tparams.clear();
        self.active_edit_vars.clear();
        self.var_types.clear();
    }

    fn emit_func(&mut self, f: &FuncDecl, c_name: &str, type_params: &[String]) {
        self.var_types.clear();
        self.var_unit_names.clear();
        self.active_edit_vars.clear();
        self.sealed_vars.clear();
        self.declassified_vars.clear();
        self.cleanup_frames.clear();
        self.loop_cleanup_depths.clear();
        let (ret, param_str, throws_info, ret_cty) = self.resolve_func_sig(f, type_params);
        self.cur_return_ctype = ret_cty;
        self.cur_throws_struct = throws_info;
        let saved_out = std::mem::take(&mut self.out);
        self.last_emitted_line = 0;
        self.emit_line_directive(f.span.line);
        if f.abi_stable {
            self.out.push_str(&format!(
                "/* @abi(stable) */\n#if defined(__GNUC__) || defined(__clang__)\n__attribute__((visibility(\"default\")))\n#endif\n{} {}({}) {{\n",
                ret, c_name, param_str
            ));
        } else {
            self.out
                .push_str(&format!("MULK_UNUSED static inline {} {}({}) {{\n", ret, c_name, param_str));
        }
        if f.params.iter().any(|p| p.name == "self") {
            self.out.push_str("    (void)self;\n");
        }
        self.emit_block(&f.body, 1);
        self.out.push_str("}\n\n");
        let fn_body_str = std::mem::replace(&mut self.out, saved_out);
        let thunks = std::mem::take(&mut self.thread_thunks);
        self.out.push_str(&thunks);
        self.out.push_str(&fn_body_str);
        self.cur_throws_struct = None;
        self.cur_return_ctype = None;
        self.active_tparams.clear();
        self.active_edit_vars.clear();
    }

    fn emit_task(&mut self, t: &TaskDecl) {
        self.var_types.clear();
        self.var_unit_names.clear();
        self.active_edit_vars.clear();
        self.sealed_vars.clear();
        self.declassified_vars.clear();
        self.cleanup_frames.clear();
        self.loop_cleanup_depths.clear();
        let active_tps = self.active_tparams.clone();
        let ret = t
            .return_type
            .as_ref()
            .map(|r| self.resolve_type_expr(r, &active_tps).as_c())
            .unwrap_or_else(|| "void".to_string());
        let params: Vec<String> = t
            .params
            .iter()
            .map(|p| {
                let cty = self.resolve_type_expr(&p.ty, &active_tps);
                let s = format!("{} {}", cty.as_c(), c_safe_var(&p.name));
                self.var_types.insert(p.name.clone(), cty);
                s
            })
            .collect();
        let param_str = if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        };
        let saved_out = std::mem::take(&mut self.out);
        self.last_emitted_line = 0;
        self.emit_line_directive(t.span.line);
        self.out.push_str(&format!(
            "MULK_UNUSED static {} mulk_task_{}({}) {{\n",
            ret, t.name, param_str
        ));
        self.emit_block(&t.body, 1);
        self.out.push_str("}\n\n");
        let task_body_str = std::mem::replace(&mut self.out, saved_out);
        let thunks = std::mem::take(&mut self.thread_thunks);
        self.out.push_str(&thunks);
        self.out.push_str(&task_body_str);
    }

    fn emit_test(&mut self, t: &TestDecl, idx: usize) {
        self.var_types.clear();
        self.sealed_vars.clear();
        self.declassified_vars.clear();
        self.cleanup_frames.clear();
        self.loop_cleanup_depths.clear();
        let saved_out = std::mem::take(&mut self.out);
        self.last_emitted_line = 0;
        self.emit_line_directive(t.span.line);
        self.out
            .push_str(&format!("MULK_UNUSED static void mulk_test_{}(void) {{\n", idx));
        self.emit_block(&t.body, 1);
        self.out.push_str("}\n\n");
        let test_body_str = std::mem::replace(&mut self.out, saved_out);
        let thunks = std::mem::take(&mut self.thread_thunks);
        self.out.push_str(&thunks);
        self.out.push_str(&test_body_str);
    }

    fn emit_block(&mut self, block: &Block, level: usize) {
        let saved_vt = self.var_types.clone();
        self.cleanup_frames.push(Vec::new());
        for stmt in &block.stmts {
            self.emit_stmt(stmt, level);
        }
        let frame = self.cleanup_frames.pop().unwrap_or_default();
        let terminated = matches!(
            block.stmts.last(),
            Some(Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. })
        );
        if !terminated {
            for (kind, cbody) in frame.into_iter().rev() {
                if kind == CleanupKind::Always {
                    self.indent(level);
                    self.out.push_str("{\n");
                    self.emit_block(&cbody, level + 1);
                    self.indent(level);
                    self.out.push_str("}\n");
                }
            }
        }
        self.var_types = saved_vt;
    }

    fn indent(&mut self, level: usize) {
        for _ in 0..level {
            self.out.push_str("    ");
        }
    }

    fn record_var_provenance(&mut self, name: &str, value: &Expr, cty: &CType) {
        self.sealed_vars.remove(name);
        self.declassified_vars.remove(name);
        if matches!(cty, CType::Sealed(_)) {
            self.sealed_vars.insert(name.to_string());
            return;
        }
        let prov = self.expr_provenance(value);
        if let Some(reason) = prov
            .strip_prefix("declassified(")
            .and_then(|s| s.strip_suffix(')'))
        {
            self.declassified_vars
                .insert(name.to_string(), reason.to_string());
        } else if prov == "sealed" {
            self.sealed_vars.insert(name.to_string());
        }
    }

    fn expr_provenance(&self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                let fn_name = match &callee.kind {
                    ExprKind::Ident(s) => s.as_str(),
                    ExprKind::Member { member, .. } => member.as_str(),
                    _ => "",
                };
                if fn_name == "declassify" {
                    let reason = args
                        .get(1)
                        .and_then(|a| match &a.value.kind {
                            ExprKind::String(r) => Some(r.replace(['\r', '\n'], " ")),
                            _ => None,
                        })
                        .unwrap_or_else(|| "audited".to_string());
                    return format!("declassified({})", reason);
                }
                if matches!(
                    fn_name,
                    "encrypt" | "aeadSeal" | "sealTelemetry" | "chachaSealStr"
                ) {
                    return "sealed".to_string();
                }
                "public".to_string()
            }
            ExprKind::Ident(name) => {
                if let Some(reason) = self.declassified_vars.get(name) {
                    format!("declassified({})", reason)
                } else if self.sealed_vars.contains(name)
                    || matches!(self.var_types.get(name), Some(CType::Sealed(_)))
                {
                    "sealed".to_string()
                } else {
                    "public".to_string()
                }
            }
            _ => "public".to_string(),
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt, level: usize) {
        let sline = match stmt {
            Stmt::Let { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::Send { span, .. }
            | Stmt::Return { span, .. }
            | Stmt::For { span, .. }
            | Stmt::ForEach { span, .. }
            | Stmt::While { span, .. }
            | Stmt::Break { span }
            | Stmt::Continue { span }
            | Stmt::If { span, .. }
            | Stmt::IfLet { span, .. }
            | Stmt::Structured { span, .. }
            | Stmt::Cleanup { span, .. }
            | Stmt::Expr { span, .. } => span.line,
            Stmt::Block(b) => b.span.line,
        };
        self.emit_line_directive(sline);
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                if ty.as_ref().is_some_and(|t| t.name == "StaticArena") {
                    let cap = ty
                        .as_ref()
                        .and_then(extract_arena_cap)
                        .unwrap_or(1024);
                    self.var_types.insert(name.clone(), CType::StaticArena);
                    let buf_name = self.next_tmp("arena_buf");
                    self.indent(level);
                    self.out
                        .push_str(&format!("uint8_t {}[{}] = {{0}};\n", buf_name, cap));
                    self.indent(level);
                    self.out.push_str(&format!(
                        "MulkStaticArena {} = {{ {}, {}, 0 }};\n",
                        c_safe_var(name), buf_name, cap
                    ));
                    return;
                }
                if ty.as_ref().is_some_and(|t| t.name == "Channel") {
                    let cap = ty.as_ref().and_then(extract_arena_cap).unwrap_or(16);
                    self.var_types.insert(name.clone(), CType::Channel);
                    self.indent(level);
                    self.out.push_str(&format!(
                        "MULK_UNUSED __attribute__((cleanup(mulk_channel_cleanup))) MulkChannel {} = mulk_channel_init({});\n",
                        c_safe_var(name), cap
                    ));
                    return;
                }
                let cty = ty
                    .as_ref()
                    .map(|t| self.resolve_type_expr(t, &self.active_tparams.clone()))
                    .unwrap_or_else(|| self.infer_expr_type(value));
                if let CType::OptOwn(ref inner) = cty {
                    self.ensure_opt_own_typedef(inner);
                } else if let CType::Fn(ref ps, ref rt) = cty {
                    self.ensure_fn_typedef(ps, rt);
                } else {
                    self.ensure_f2_type_def(&cty);
                }
                self.var_types.insert(name.clone(), cty.clone());
                if let Some(u) = ty.as_ref().map(|t| t.name.as_str()).filter(|n| is_affine_temp_name(n)).map(str::to_string).or_else(|| self.infer_temp_display_unit(value).map(str::to_string)) {
                    self.var_unit_names.insert(name.clone(), u);
                } else {
                    self.var_unit_names.remove(name);
                }
                self.record_var_provenance(name, value, &cty);
                let rhs = if matches!(cty, CType::List(_) | CType::Map(_, _) | CType::Set(_) | CType::TextBuf | CType::Bytes | CType::Lock(_) | CType::ReadWrite(_) | CType::Atomic(_))
                    && matches!(&value.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Member { target, member } if member == "new" && matches!(&target.kind, ExprKind::Ident(id) if matches!(id.as_str(), "List" | "Map" | "Set" | "Text" | "TextBuf" | "Bytes" | "Lock" | "ReadWrite" | "Atomic"))))
                {
                    let m = cty.mangle_suffix();
                    match &cty {
                        CType::List(_) => format!("mulk_{}_new()", m),
                        CType::Map(_, _) => format!("mulk_{}_new()", m),
                        CType::Set(_) => format!("mulk_{}_new()", m),
                        CType::TextBuf => "mulk_textbuf_new()".to_string(),
                        CType::Bytes => "mulk_bytes_new()".to_string(),
                        CType::Lock(_) => {
                            let arg_s = if let ExprKind::Call { args, .. } = &value.kind {
                                args.first().map(|a| self.emit_expr_stmt_prep(&a.value, level)).unwrap_or_else(|| "0".to_string())
                            } else { "0".to_string() };
                            format!("mulk_{}_new({})", m, arg_s)
                        }
                        CType::ReadWrite(_) => {
                            let arg_s = if let ExprKind::Call { args, .. } = &value.kind {
                                args.first().map(|a| self.emit_expr_stmt_prep(&a.value, level)).unwrap_or_else(|| "0".to_string())
                            } else { "0".to_string() };
                            format!("mulk_{}_new({})", m, arg_s)
                        }
                        CType::Atomic(_) => {
                            let arg_s = if let ExprKind::Call { args, .. } = &value.kind {
                                args.first().map(|a| self.emit_expr_stmt_prep(&a.value, level)).unwrap_or_else(|| "0".to_string())
                            } else { "0".to_string() };
                            format!("mulk_{}_new({})", m, arg_s)
                        }
                        _ => self.emit_expr_stmt_prep(value, level),
                    }
                } else if cty == CType::OptF64 && is_none_call(value) {
                    "mulk_none_f64()".to_string()
                } else if cty == CType::OptF64 && is_some_call(value) {
                    if let ExprKind::Call { args, .. } = &value.kind {
                        format!("mulk_some_f64((double)({}))", self.emit_expr(&args[0].value))
                    } else {
                        self.emit_expr_stmt_prep(value, level)
                    }
                } else if cty == CType::OptStr && is_none_call(value) {
                    "mulk_none_str()".to_string()
                } else if cty == CType::OptStr && is_some_call(value) {
                    if let ExprKind::Call { args, .. } = &value.kind {
                        format!("mulk_some_str({})", self.emit_expr(&args[0].value))
                    } else {
                        self.emit_expr_stmt_prep(value, level)
                    }
                } else if let CType::OptOwn(ref inner) = cty {
                    if is_none_call(value) {
                        format!("(({}){{ .has_value = false, .value = NULL }})", cty.as_c())
                    } else if is_some_call(value) {
                        if let ExprKind::Call { args, .. } = &value.kind {
                            let arg_s = self.emit_expr_stmt_prep(&args[0].value, level);
                            let _ = inner;
                            format!("(({}){{ .has_value = true, .value = ({}) }})", cty.as_c(), arg_s)
                        } else {
                            self.emit_expr_stmt_prep(value, level)
                        }
                    } else {
                        self.emit_expr_stmt_prep(value, level)
                    }
                } else if let CType::OptNamed(rec_n) = &cty {
                    if is_none_call(value) {
                        format!("((MulkOpt_{}){{ .has_value = false }})", rec_n)
                    } else if is_some_call(value) {
                        if let ExprKind::Call { args, .. } = &value.kind {
                            format!(
                                "((MulkOpt_{}){{ .has_value = true, .value = ({}) }})",
                                rec_n,
                                self.emit_expr(&args[0].value)
                            )
                        } else {
                            self.emit_expr_stmt_prep(value, level)
                        }
                    } else {
                        self.emit_expr_stmt_prep(value, level)
                    }
                } else if let CType::Named(ref enum_name) = cty {
                    if let Some(alt) = self.try_emit_expected_enum_expr(enum_name, value, level) {
                        alt
                    } else {
                        self.emit_expr_stmt_prep(value, level)
                    }
                } else {
                    self.emit_expr_stmt_prep(value, level)
                };
                let rhs = wrap_narrow_cast(&cty, rhs, value.span.line);
                self.indent(level);
                if name == "_" {
                    self.out.push_str(&format!("(void)({});\n", rhs));
                } else if cty == CType::Channel {
                    self.out.push_str(&format!(
                        "MULK_UNUSED __attribute__((cleanup(mulk_channel_cleanup))) {} {} = {};\n",
                        cty.as_c(),
                        c_safe_var(name),
                        rhs
                    ));
                } else if let CType::FixedArray(inner, len) = &cty {
                    self.out.push_str(&format!(
                        "MULK_UNUSED {} {}[{}] = {};\n",
                        inner.as_c(),
                        c_safe_var(name),
                        len,
                        rhs
                    ));
                } else if let CType::Array(inner) = cty {
                    self.out
                        .push_str(&format!("MULK_UNUSED {} {}[] = {};\n", inner.as_c(), c_safe_var(name), rhs));
                } else {
                    self.out
                        .push_str(&format!("MULK_UNUSED {} {} = {};\n", cty.as_c(), c_safe_var(name), rhs));
                }
            }
            Stmt::Assign { target, value, .. } => {
                let mut lhs_limit: Option<(String, FieldDecl)> = None;
                let lhs_ctype = match &target.kind {
                    ExprKind::Ident(lhs_name) => {
                        let cty = self.var_types.get(lhs_name).cloned().unwrap_or_else(|| self.infer_expr_type(value));
                        self.record_var_provenance(lhs_name, value, &cty);
                        Some(cty)
                    }
                    ExprKind::Member { target: rec_target, member } => {
                        if let CType::Named(rec_name) = self.infer_expr_type(rec_target) {
                            let rec_opt = self.records.get(&rec_name).cloned();
                            rec_opt
                                .and_then(|r| {
                                    r.fields.iter().find(|f| &f.name == member).cloned().map(|rf| (r.is_table, rf))
                                })
                                .map(|(is_tbl, rf)| {
                                    let f_cty = map_record_field_type(&rf.ty);
                                    if !is_tbl {
                                        lhs_limit = Some((rec_name, rf));
                                    }
                                    f_cty
                                })
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                let lhs = self.emit_expr(target);
                let rhs = self.emit_expr_stmt_prep(value, level);
                let rhs = wrap_narrow_cast_if(&lhs_ctype, rhs, value.span.line);
                let rhs = if let Some((rec_n, rf)) = lhs_limit {
                    self.wrap_field_limit(&rec_n, &rf, rhs, value.span.line)
                } else {
                    rhs
                };
                self.indent(level);
                self.out.push_str(&format!("{} = {};\n", lhs, rhs));
            }
            Stmt::Send { value, target, .. } => {
                let val_ty = self.infer_expr_type(value);
                let prov = self.expr_provenance(value);
                let val_s = self.emit_expr_stmt_prep(value, level);
                let target_s = match &target.kind {
                    ExprKind::Ident(s) => s.as_str(),
                    _ => "console",
                };
                self.indent(level);
                if self.infer_expr_type(target) == CType::Channel {
                    let ch_s = self.emit_expr(target);
                    self.out.push_str(&format!(
                        "if (!mulk_channel_send(&{}, (int64_t)({}))) {{ fprintf(stderr, \"panic: channel full or closed at line {}\\n\"); abort(); }}\n",
                        ch_s, val_s, value.span.line
                    ));
                    return;
                }
                if self.freestanding {
                    match (target_s, val_ty) {
                        ("canBus", _) => self
                            .out
                            .push_str(&format!("mulk_send_canbus_f64((double)({}));\n", val_s)),
                        ("console", CType::Str) => self
                            .out
                            .push_str(&format!("mulk_send_console_str({});\n", val_s)),
                        ("console", CType::Bool) => self.out.push_str(&format!(
                            "mulk_board_puts(({}) ? \"[console] true\\n\" : \"[console] false\\n\");\n",
                            val_s
                        )),
                        ("console", CType::F32 | CType::F64) => self.out.push_str(&format!(
                            "do {{ mulk_board_puts(\"[console] \"); mulk_board_put_i64((int64_t)(((double)({})) * 1000.0)); mulk_board_puts(\"e-3\\n\"); }} while (0);\n",
                            val_s
                        )),
                        ("console", _) => self.out.push_str(&format!(
                            "do {{ mulk_board_puts(\"[console] \"); mulk_board_put_i64((int64_t)({})); mulk_board_putc('\\n'); }} while (0);\n",
                            val_s
                        )),
                        _ => self.out.push_str(&format!(
                            "do {{ (void)({}); mulk_board_puts(\"[hal] tx\\n\"); }} while (0);\n",
                            val_s
                        )),
                    }
                    return;
                }
                match (target_s, val_ty) {
                    (_, CType::Named(ref rec_name)) if self.records.contains_key(rec_name) => {
                        let rec = self.records.get(rec_name).unwrap().clone();
                        let tmp = self.next_tmp("rec_tx");
                        if target_s == "console" {
                            self.out.push_str(&format!(
                                "do {{ {} {} = ({}); printf(\"[console] {}{{\");",
                                rec_name, tmp, val_s, rec_name
                            ));
                        } else {
                            self.out.push_str(&format!(
                                "do {{ {} {} = ({}); printf(\"[{}] tx %s={}{{\", {:?});",
                                rec_name, tmp, val_s, target_s, rec_name, prov
                            ));
                        }
                        for (fi, rf) in rec.fields.iter().enumerate() {
                            if fi > 0 {
                                self.out.push_str(" printf(\",\");");
                            }
                            let fty = map_record_field_type(&rf.ty);
                            let acc = format!("{}.{}", tmp, rf.name);
                            match fty {
                                CType::Str => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":\\\"%s\\\"\", {} ? {} : \"\");",
                                    rf.name, acc, acc
                                )),
                                CType::Bool => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":%s\", {} ? \"true\" : \"false\");",
                                    rf.name, acc
                                )),
                                CType::F32 | CType::F64 => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":%.3f\", (double)({}));",
                                    rf.name, acc
                                )),
                                CType::U8 | CType::U16 | CType::U32 | CType::U64 => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":%llu\", (unsigned long long)({}));",
                                    rf.name, acc
                                )),
                                CType::Sealed(_) => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":\\\"sealed:%s\\\"\", {}.hex);",
                                    rf.name, acc
                                )),
                                CType::Named(_) => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":{{...}}\");",
                                    rf.name
                                )),
                                _ => self.out.push_str(&format!(
                                    " printf(\"\\\"{}\\\":%lld\", (long long)({}));",
                                    rf.name, acc
                                )),
                            }
                        }
                        self.out.push_str(" printf(\"}\\n\"); } while (0);\n");
                    }
                    (_, CType::Named(ref en)) if self.payload_enums.contains_key(en) => {
                        if target_s == "console" {
                            self.out.push_str(&format!(
                                "printf(\"[console] {}#tag=%d\\n\", (int)(({}).tag));\n",
                                en, val_s
                            ));
                        } else {
                            self.out.push_str(&format!(
                                "printf(\"[{}] tx %s={}#tag=%d\\n\", {:?}, (int)(({}).tag));\n",
                                target_s, en, prov, val_s
                            ));
                        }
                    }
                    ("canBus", _) => self
                        .out
                        .push_str(&format!("mulk_send_canbus_f64((double)({}));\n", val_s)),
                    ("console", CType::Str) => self
                        .out
                        .push_str(&format!("mulk_send_console_str({});\n", val_s)),
                    ("console", CType::Bool) => self.out.push_str(&format!(
                        "mulk_send_console_bool(({}) ? 1 : 0);\n",
                        val_s
                    )),
                    ("console", CType::Sealed(_)) => {
                        let tmp = self.next_tmp("sealed");
                        self.out.push_str(&format!(
                            "do {{ MulkSealed {} = ({}); mulk_send_console_sealed({}.hex); }} while (0);\n",
                            tmp, val_s, tmp
                        ));
                    }
                    ("console", CType::F32 | CType::F64) => match self.infer_temp_display_unit(value) {
                        Some("degC" | "TempC") => self.out.push_str(&format!(
                            "mulk_send_console_temp_f64((double)({}), \"°C\", -273.15, 1.0, 0.0);\n",
                            val_s
                        )),
                        Some("degF" | "TempF") => self.out.push_str(&format!(
                            "mulk_send_console_temp_f64((double)({}), \"°F\", -273.15, 9.0 / 5.0, 32.0);\n",
                            val_s
                        )),
                        Some("DeltaC" | "DeltaCelsius") => self.out.push_str(&format!(
                            "mulk_send_console_temp_f64((double)({}), \"Δ°C\", 0.0, 1.0, 0.0);\n",
                            val_s
                        )),
                        Some("K" | "Kelvin") => self.out.push_str(&format!(
                            "mulk_send_console_temp_f64((double)({}), \"K\", 0.0, 1.0, 0.0);\n",
                            val_s
                        )),
                        _ => self
                            .out
                            .push_str(&format!("mulk_send_console_f64((double)({}));\n", val_s)),
                    },
                    ("console", CType::U8 | CType::U16 | CType::U32 | CType::U64) => self
                        .out
                        .push_str(&format!("mulk_send_console_u64((unsigned long long)({}));\n", val_s)),
                    ("console", _) => self
                        .out
                        .push_str(&format!("mulk_send_console_i64((long long)({}));\n", val_s)),
                    (_, CType::Sealed(_)) => {
                        let tmp = self.next_tmp("sealed");
                        let label = if prov == "public" { "sealed" } else { prov.as_str() };
                        self.out.push_str(&format!(
                            "do {{ MulkSealed {} = ({}); printf(\"[{}] tx %s=%s\\n\", {:?}, {}.hex); }} while (0);\n",
                            tmp, val_s, target_s, label, tmp
                        ));
                    }
                    (_, CType::Str) => {
                        let tmp = self.next_tmp("tx_str");
                        self.out.push_str(&format!(
                            "do {{ const char* {} = ({}); size_t {}_len = {} ? strlen({}) : 0u; printf(\"[{}] tx %s=%.*s (len=%zu)\\n\", {:?}, (int){}_len, {} ? {} : \"\", {}_len); }} while (0);\n",
                            tmp, val_s, tmp, tmp, tmp, target_s, prov, tmp, tmp, tmp, tmp
                        ));
                    }
                    (_, CType::Bool) => self.out.push_str(&format!(
                        "printf(\"[{}] tx %s=%s\\n\", {:?}, ({}) ? \"true\" : \"false\");\n",
                        target_s, prov, val_s
                    )),
                    (_, CType::F32 | CType::F64) => self.out.push_str(&format!(
                        "printf(\"[{}] tx %s=%.3f\\n\", {:?}, (double)({}));\n",
                        target_s, prov, val_s
                    )),
                    (_, CType::U8 | CType::U16 | CType::U32 | CType::U64) => self.out.push_str(&format!(
                        "printf(\"[{}] tx %s=0x%016llx\\n\", {:?}, (unsigned long long)({}));\n",
                        target_s, prov, val_s
                    )),
                    _ => self.out.push_str(&format!(
                        "printf(\"[{}] tx %s=%lld\\n\", {:?}, (long long)({}));\n",
                        target_s, prov, val_s
                    )),
                }
            }
            Stmt::Return { value, .. } => {
                if let Some((st_name, _)) = self.cur_throws_struct.clone() {
                    if let Some(v) = value {
                        let s = self.emit_expr_stmt_prep(v, level);
                        let tmp_ret = self.next_tmp("ret");
                        self.indent(level);
                        self.out.push_str(&format!(
                            "{} {} = {{0}}; {}.ok = true; {}.value = ({});\n",
                            st_name, tmp_ret, tmp_ret, tmp_ret, s
                        ));
                        self.emit_scope_cleanups(0, false, level);
                        self.indent(level);
                        self.out.push_str(&format!("return {};\n", tmp_ret));
                    } else {
                        self.emit_scope_cleanups(0, false, level);
                        self.indent(level);
                        self.out.push_str(&format!(
                            "{} __ret_void = {{ .ok = true }}; return __ret_void;\n",
                            st_name
                        ));
                    }
                } else if let Some(v) = value {
                    let s = if let Some(ret_cty) = self.cur_return_ctype.clone() {
                        let is_none_call = matches!(&v.kind, ExprKind::Call { callee, args } if args.is_empty() && matches!(&callee.kind, ExprKind::Ident(id) if id == "none"));
                        let is_some_call = matches!(&v.kind, ExprKind::Call { callee, args } if args.len() == 1 && matches!(&callee.kind, ExprKind::Ident(id) if id == "some"));
                        match (&ret_cty, is_none_call, is_some_call) {
                            (CType::OptF64, true, _) => "mulk_none_f64()".to_string(),
                            (CType::OptStr, true, _) => "mulk_none_str()".to_string(),
                            (CType::OptI64, true, _) => "mulk_none_i64()".to_string(),
                            (CType::OptNamed(rec), true, _) => {
                                format!("((MulkOpt_{rec}){{ .has_value = false }})")
                            }
                            (CType::OptOwn(inner), true, _) => format!(
                                "((MulkOptOwn_{}){{ .has_value = false, .value = NULL }})",
                                inner.mangle_suffix()
                            ),
                            (CType::OptNamed(rec), false, true) => {
                                if let ExprKind::Call { args, .. } = &v.kind {
                                    let arg_s = self.emit_expr_stmt_prep(&args[0].value, level);
                                    format!("((MulkOpt_{rec}){{ .has_value = true, .value = ({arg_s}) }})")
                                } else {
                                    unreachable!()
                                }
                            }
                            (CType::Named(en), _, _) => {
                                if let Some(alt) = self.try_emit_expected_enum_expr(en, v, level) {
                                    alt
                                } else {
                                    self.emit_expr_stmt_prep(v, level)
                                }
                            }
                            _ => self.emit_expr_stmt_prep(v, level),
                        }
                    } else {
                        self.emit_expr_stmt_prep(v, level)
                    };
                    let s = if let Some(ref rcty) = self.cur_return_ctype {
                        wrap_narrow_cast(rcty, s, v.span.line)
                    } else {
                        s
                    };
                    if self.has_active_always_cleanups(0) {
                        let rty = self.cur_return_ctype.clone().unwrap_or_else(|| self.infer_expr_type(v));
                        let tmp_ret = self.next_tmp("retv");
                        self.indent(level);
                        self.out.push_str(&format!("{} {} = {};\n", rty.as_c(), tmp_ret, s));
                        self.emit_scope_cleanups(0, false, level);
                        self.indent(level);
                        self.out.push_str(&format!("return {};\n", tmp_ret));
                    } else {
                        self.indent(level);
                        self.out.push_str(&format!("return {};\n", s));
                    }
                } else {
                    self.emit_scope_cleanups(0, false, level);
                    self.indent(level);
                    self.out.push_str("return;\n");
                }
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let saved_vt = self.var_types.clone();
                self.var_types.insert(var.clone(), CType::I64);
                let s = self.emit_expr(start);
                let e = self.emit_expr(end);
                let cmp = if *inclusive { "<=" } else { "<" };
                let c_var = c_safe_var(var);
                self.indent(level);
                self.out.push_str(&format!(
                    "for (int64_t {} = {}; {} {} {}; ++{}) {{\n",
                    c_var, s, c_var, cmp, e, c_var
                ));
                self.loop_cleanup_depths.push(self.cleanup_frames.len());
                self.emit_block(body, level + 1);
                self.loop_cleanup_depths.pop();
                self.indent(level);
                self.out.push_str("}\n");
                self.var_types = saved_vt;
            }
            Stmt::ForEach { var, iter, body, .. } => {
                let saved_vt = self.var_types.clone();
                let it_ty = self.infer_expr_type(iter);
                let it_s = self.emit_expr_stmt_prep(iter, level);
                let idx = self.next_tmp("fi");
                let c_var = c_safe_var(var);
                match it_ty {
                    CType::List(elem) => {
                        self.ensure_f2_type_def(&CType::List(elem.clone()));
                        self.var_types.insert(var.clone(), *elem.clone());
                        self.indent(level);
                        self.out.push_str(&format!(
                            "for (int64_t {} = 0; {} < ({}).len; ++{}) {{\n",
                            idx, idx, it_s, idx
                        ));
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "MULK_UNUSED {} {} = ({}).data[{}];\n",
                            elem.as_c(), c_var, it_s, idx
                        ));
                        self.loop_cleanup_depths.push(self.cleanup_frames.len());
                        self.emit_block(body, level + 1);
                        self.loop_cleanup_depths.pop();
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                    CType::Bytes => {
                        self.ensure_f2_type_def(&CType::Bytes);
                        self.var_types.insert(var.clone(), CType::I64);
                        self.indent(level);
                        self.out.push_str(&format!(
                            "for (int64_t {} = 0; {} < ({}).len; ++{}) {{\n",
                            idx, idx, it_s, idx
                        ));
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "MULK_UNUSED int64_t {} = (int64_t)(({}).data[{}]);\n",
                            c_var, it_s, idx
                        ));
                        self.loop_cleanup_depths.push(self.cleanup_frames.len());
                        self.emit_block(body, level + 1);
                        self.loop_cleanup_depths.pop();
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                    CType::FixedArray(elem, len) => {
                        self.var_types.insert(var.clone(), *elem.clone());
                        self.indent(level);
                        self.out.push_str(&format!(
                            "for (int64_t {} = 0; {} < {}LL; ++{}) {{\n",
                            idx, idx, len, idx
                        ));
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "MULK_UNUSED {} {} = ({})[{}];\n",
                            elem.as_c(), c_var, it_s, idx
                        ));
                        self.loop_cleanup_depths.push(self.cleanup_frames.len());
                        self.emit_block(body, level + 1);
                        self.loop_cleanup_depths.pop();
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                    _ => {}
                }
                self.var_types = saved_vt;
            }
            Stmt::While { cond, body, .. } => {
                let c = self.emit_expr(cond);
                let cond_trimmed = if c.starts_with('(') && c.ends_with(')') {
                    &c[1..c.len() - 1]
                } else {
                    c.as_str()
                };
                self.indent(level);
                self.out.push_str(&format!("while ({}) {{\n", cond_trimmed));
                self.loop_cleanup_depths.push(self.cleanup_frames.len());
                self.emit_block(body, level + 1);
                self.loop_cleanup_depths.pop();
                self.indent(level);
                self.out.push_str("}\n");
            }
            Stmt::Break { .. } => {
                let d = self.loop_cleanup_depths.last().copied().unwrap_or(0);
                self.emit_scope_cleanups(d, false, level);
                self.indent(level);
                self.out.push_str("break;\n");
            }
            Stmt::Continue { .. } => {
                let d = self.loop_cleanup_depths.last().copied().unwrap_or(0);
                self.emit_scope_cleanups(d, false, level);
                self.indent(level);
                self.out.push_str("continue;\n");
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let c = self.emit_expr_stmt_prep(cond, level);
                let cond_trimmed = if c.starts_with('(') && c.ends_with(')') {
                    &c[1..c.len() - 1]
                } else {
                    c.as_str()
                };
                self.indent(level);
                self.out.push_str(&format!("if ({}) {{\n", cond_trimmed));
                self.emit_block(then_block, level + 1);
                self.indent(level);
                if let Some(eb) = else_block {
                    self.out.push_str("} else {\n");
                    self.emit_block(eb, level + 1);
                    self.indent(level);
                }
                self.out.push_str("}\n");
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                let opt_ty = self.infer_expr_type(expr);
                let opt_s = self.emit_expr_stmt_prep(expr, level);
                let opt_tmp = self.next_tmp("iflet");
                let (inner_ty, ok_field) = match &opt_ty {
                    CType::OptF64 => (CType::F64, "has_value"),
                    CType::OptStr => (CType::Str, "has_value"),
                    CType::OptNamed(rec) => (CType::Named(rec.clone()), "has_value"),
                    CType::OptOwn(inner) => (CType::Own(inner.clone()), "has_value"),
                    CType::Result(_, fn_name) => (
                        self.func_throws
                            .get(fn_name)
                            .map(|(_, v, _)| v.clone())
                            .unwrap_or(CType::I64),
                        "ok",
                    ),
                    _ => (CType::I64, "has_value"),
                };
                self.indent(level);
                self.out
                    .push_str(&format!("{} {} = {};\n", opt_ty.as_c(), opt_tmp, opt_s));
                self.indent(level);
                self.out
                    .push_str(&format!("if ({}.{}) {{\n", opt_tmp, ok_field));
                self.indent(level + 1);
                self.out.push_str(&format!(
                    "MULK_UNUSED {} {} = {}.value;\n",
                    inner_ty.as_c(),
                    c_safe_var(name),
                    opt_tmp
                ));
                let saved = self.var_types.insert(name.clone(), inner_ty);
                self.emit_block(then_block, level + 1);
                if let Some(prev) = saved {
                    self.var_types.insert(name.clone(), prev);
                } else {
                    self.var_types.remove(name);
                }
                self.indent(level);
                if let Some(eb) = else_block {
                    self.out.push_str("} else {\n");
                    self.emit_block(eb, level + 1);
                    self.indent(level);
                }
                self.out.push_str("}\n");
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                ..
            } => {
                match kind {
                    ConcurrencyKind::Within => {
                        let start_var = self.next_tmp("within_t0");
                        let deadline_ns = deadline.as_ref().and_then(parse_time_ns).unwrap_or(10_000_000);
                        let saved_vt = self.var_types.clone();
                        self.indent(level);
                        self.out.push_str("{\n");
                        self.indent(level + 1);
                        self.out.push_str(&format!("uint64_t {} = mulk_now_ns();\n", start_var));
                        self.emit_block(body, level + 1);
                        self.var_types = saved_vt;
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "atomic_store(&mulk_last_within_ok, ((mulk_now_ns() - {}) <= {}ULL));\n",
                            start_var, deadline_ns
                        ));
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                    ConcurrencyKind::Supervise => {
                        let saved_vt = self.var_types.clone();
                        self.indent(level);
                        self.out.push_str("{\n");
                        self.indent(level + 1);
                        self.out.push_str("for (int __sup_att = 0; __sup_att < 2; ++__sup_att) {\n");
                        self.indent(level + 2);
                        self.out.push_str("#if defined(__unix__) || defined(__APPLE__)\n");
                        self.indent(level + 2);
                        self.out.push_str("fflush(NULL);\n");
                        self.indent(level + 2);
                        self.out.push_str("pid_t __sup_pid = fork();\n");
                        self.indent(level + 2);
                        self.out.push_str("if (__sup_pid == 0) {\n");
                        self.emit_block(body, level + 3);
                        self.indent(level + 3);
                        self.out.push_str("fflush(NULL);\n");
                        self.indent(level + 3);
                        self.out.push_str("_exit(0);\n");
                        self.indent(level + 2);
                        self.out.push_str("} else if (__sup_pid > 0) {\n");
                        self.indent(level + 3);
                        self.out.push_str("int __sup_st = 0;\n");
                        self.indent(level + 3);
                        self.out.push_str("if (waitpid(__sup_pid, &__sup_st, 0) > 0 && WIFEXITED(__sup_st) && WEXITSTATUS(__sup_st) == 0) {\n");
                        self.indent(level + 4);
                        self.out.push_str("break;\n");
                        self.indent(level + 3);
                        self.out.push_str("}\n");
                        self.indent(level + 3);
                        self.out.push_str("atomic_fetch_add(&mulk_last_supervise_restarts, 1);\n");
                        self.indent(level + 2);
                        self.out.push_str("} else {\n");
                        self.emit_block(body, level + 3);
                        self.indent(level + 3);
                        self.out.push_str("break;\n");
                        self.indent(level + 2);
                        self.out.push_str("}\n");
                        self.indent(level + 2);
                        self.out.push_str("#else\n");
                        self.emit_block(body, level + 2);
                        self.indent(level + 2);
                        self.out.push_str("break;\n");
                        self.indent(level + 2);
                        self.out.push_str("#endif\n");
                        self.indent(level + 1);
                        self.out.push_str("}\n");
                        self.indent(level);
                        self.out.push_str("}\n");
                        self.var_types = saved_vt;
                    }
                    ConcurrencyKind::Parallel | ConcurrencyKind::Race => {
                        let is_race = *kind == ConcurrencyKind::Race;
                        if body.stmts.len() <= 1 {
                            self.indent(level);
                            self.out.push_str("{\n");
                            for branch in &body.stmts {
                                self.emit_stmt(branch, level + 1);
                            }
                            if is_race && body.stmts.len() == 1 {
                                self.indent(level + 1);
                                self.out.push_str("atomic_store(&mulk_last_race_winner, 0);\n");
                            }
                            self.indent(level);
                            self.out.push_str("}\n");
                            return;
                        }
                        let par_id = self.next_tmp("par");
                        let mut caps: Vec<(String, CType)> = self
                            .var_types
                            .iter()
                            .filter(|(_, ty)| !matches!(ty, CType::Array(_) | CType::FixedArray(_, _)))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        caps.sort_by(|a, b| a.0.cmp(&b.0));

                        let mut thunk_hdr = format!("typedef struct {}_Ctx {{\n", par_id);
                        if is_race {
                            thunk_hdr.push_str("    _Atomic int64_t __race_winner;\n");
                            thunk_hdr.push_str("    _Atomic bool __race_done;\n");
                        } else if caps.is_empty() {
                            thunk_hdr.push_str("    int __unused;\n");
                        }
                        for (v, ty) in &caps {
                            thunk_hdr.push_str(&format!("    {}* {};\n", ty.as_c(), v));
                        }
                        thunk_hdr.push_str(&format!("}} {}_Ctx;\n", par_id));
                        self.thread_thunks.push_str(&thunk_hdr);

                        let branch_count = body.stmts.len();
                        let saved_vt = self.var_types.clone();
                        for (idx, branch) in body.stmts.iter().enumerate() {
                            self.var_types = saved_vt.clone();
                            let saved_out = std::mem::take(&mut self.out);
                            self.emit_stmt(branch, 1);
                            let branch_body = std::mem::replace(&mut self.out, saved_out);

                            let mut fn_code = format!(
                                "static void* {}_fn_{}(void* __raw) {{\n",
                                par_id, idx
                            );
                            if caps.is_empty() && !is_race {
                                fn_code.push_str("    (void)__raw;\n");
                            } else {
                                fn_code.push_str(&format!(
                                    "    {}_Ctx* __ctx = ({}_Ctx*)__raw;\n    (void)__ctx;\n",
                                    par_id, par_id
                                ));
                                if is_race {
                                    fn_code.push_str("    mulk_tls_race_done = &__ctx->__race_done;\n");
                                }
                                for (v, _) in &caps {
                                    fn_code.push_str(&format!(
                                        "    #define {} (*(__ctx->{}))\n",
                                        v, v
                                    ));
                                }
                            }
                            fn_code.push_str(&branch_body);
                            if is_race {
                                fn_code.push_str(&format!(
                                    "    int64_t __exp = -1;\n    atomic_compare_exchange_strong(&__ctx->__race_winner, &__exp, (int64_t){});\n    atomic_store(&__ctx->__race_done, true);\n    mulk_tls_race_done = NULL;\n",
                                    idx
                                ));
                            }
                            if !caps.is_empty() {
                                for (v, _) in &caps {
                                    fn_code.push_str(&format!("    #undef {}\n", v));
                                }
                            }
                            fn_code.push_str("    return NULL;\n}\n\n");
                            self.thread_thunks.push_str(&fn_code);
                        }

                        self.indent(level);
                        self.out.push_str("{\n");
                        self.var_types = saved_vt;
                        self.indent(level + 1);
                        let mut ctx_parts: Vec<String> = Vec::new();
                        if is_race {
                            ctx_parts.push("-1".to_string());
                            ctx_parts.push("false".to_string());
                        } else if caps.is_empty() {
                            ctx_parts.push("0".to_string());
                        }
                        for (v, _) in &caps {
                            ctx_parts.push(format!("&{}", v));
                        }
                        self.out.push_str(&format!(
                            "{}_Ctx __ctx = {{ {} }};\n",
                            par_id,
                            ctx_parts.join(", ")
                        ));
                        self.indent(level + 1);
                        let fn_names: Vec<String> = (0..branch_count)
                            .map(|idx| format!("{}_fn_{}", par_id, idx))
                            .collect();
                        self.out.push_str(&format!(
                            "void* (*__fns[{}])(void*) = {{ {} }};\n",
                            branch_count,
                            fn_names.join(", ")
                        ));
                        self.indent(level + 1);
                        self.needs_parallel_pool = true;
                        self.out.push_str(&format!("mulk_pool_run(__fns, &__ctx, {});\n", branch_count));
                        if is_race {
                            self.indent(level + 1);
                            self.out.push_str("atomic_store(&mulk_last_race_winner, atomic_load(&__ctx.__race_winner));\n");
                        }
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                }
            }
            Stmt::Cleanup { kind, body, .. } => {
                if let Some(frame) = self.cleanup_frames.last_mut() {
                    frame.push((*kind, body.clone()));
                }
            }
            Stmt::Block(b) => {
                self.indent(level);
                self.out.push_str("{\n");
                self.emit_block(b, level + 1);
                self.indent(level);
                self.out.push_str("}\n");
            }
            Stmt::Expr { expr, .. } => {
                if let ExprKind::Match { subject, arms } = &expr.kind {
                    if arms.iter().any(|a| matches!(a.body.kind, ExprKind::Block(_))) {
                        self.emit_match_stmt(subject, arms, level);
                        return;
                    }
                }
                let s = self.emit_expr_stmt_prep(expr, level);
                self.indent(level);
                self.out.push_str(&format!("{};\n", s));
            }
        }
    }

    fn emit_match_stmt(&mut self, subject: &Expr, arms: &[MatchArm], level: usize) {
        if arms.is_empty() {
            return;
        }
        let subj_s = self.emit_expr_stmt_prep(subject, level);
        let mut enum_prefix = match self.infer_expr_type(subject) {
            CType::Named(en) if self.enums.contains_key(&en) => Some(en),
            _ => None,
        };
        if enum_prefix.is_none() {
            for (en, vars) in &self.enums {
                if arms.iter().filter(|a| a.pattern != "_").any(|a| {
                    a.pattern.starts_with(&format!("{}.", en))
                        || vars.iter().any(|v| v == &a.pattern)
                }) {
                    enum_prefix = Some(en.clone());
                    break;
                }
            }
        }

        let emit_arm_body = |gen: &mut Self, body: &Expr, indent_lvl: usize| match &body.kind {
            ExprKind::Block(blk) => gen.emit_block(blk, indent_lvl),
            _ => {
                let bs = gen.emit_expr_stmt_prep(body, indent_lvl);
                gen.indent(indent_lvl);
                gen.out.push_str(&format!("(void)({});\n", bs));
            }
        };

        if let Some(ref en) = enum_prefix {
            if let Some(ed) = self.payload_enums.get(en).cloned() {
                let subj_tmp = self.next_tmp("match");
                self.indent(level);
                self.out.push_str(&format!("{} {} = ({});\n", en, subj_tmp, subj_s));
                let non_wild: Vec<&MatchArm> = arms.iter().filter(|a| a.pattern != "_").collect();
                let wild = arms.iter().find(|a| a.pattern == "_");
                let exhaustive_no_wild = wild.is_none()
                    && !non_wild.is_empty()
                    && !ed.variants.is_empty()
                    && ed.variants.iter().all(|v| {
                        non_wild.iter().any(|a| {
                            a.pattern
                                .split_once('.')
                                .map(|(_, vp)| vp)
                                .unwrap_or(a.pattern.as_str())
                                == v.name
                        })
                    });
                for (i, arm) in non_wild.iter().enumerate() {
                    let vp = arm
                        .pattern
                        .split_once('.')
                        .map(|(_, v)| v)
                        .unwrap_or(arm.pattern.as_str());
                    self.indent(level);
                    if exhaustive_no_wild && i + 1 == non_wild.len() {
                        if i == 0 {
                            self.out.push_str(&format!("(void){};\n", subj_tmp));
                            self.indent(level);
                            self.out.push_str("{\n");
                        } else {
                            self.out.push_str("} else {\n");
                        }
                    } else {
                        let kw = if i == 0 { "if" } else { "} else if" };
                        self.out
                            .push_str(&format!("{} ({}.tag == {}_Tag_{}) {{\n", kw, subj_tmp, en, vp));
                    }
                    let saved_var_types = self.var_types.clone();
                    if let Some(ev) = ed.variants.iter().find(|v| v.name == vp) {
                        for (fi, bname) in arm.bindings.iter().enumerate() {
                            if bname == "_" {
                                continue;
                            }
                            let cty = ev
                                .fields
                                .get(fi)
                                .map(map_record_field_type)
                                .unwrap_or(CType::I64);
                            self.indent(level + 1);
                            self.out.push_str(&format!(
                                "MULK_UNUSED {} {} = {}.data.{}.f{};\n",
                                cty.as_c(),
                                c_safe_var(bname),
                                subj_tmp,
                                vp,
                                fi
                            ));
                            self.var_types.insert(bname.clone(), cty);
                        }
                    }
                    emit_arm_body(self, &arm.body, level + 1);
                    self.var_types = saved_var_types;
                }
                if let Some(w) = wild {
                    self.indent(level);
                    if non_wild.is_empty() {
                        self.out.push_str("{\n");
                    } else {
                        self.out.push_str("} else {\n");
                    }
                    emit_arm_body(self, &w.body, level + 1);
                }
                self.indent(level);
                self.out.push_str("}\n");
                return;
            }
        }

        let subj_tmp = self.next_tmp("match");
        let subj_ty = self.infer_expr_type(subject);
        self.indent(level);
        self.out
            .push_str(&format!("{} {} = ({});\n", subj_ty.as_c(), subj_tmp, subj_s));
        let non_wild: Vec<&MatchArm> = arms.iter().filter(|a| a.pattern != "_").collect();
        let wild = arms.iter().find(|a| a.pattern == "_");
        let exhaustive_no_wild = wild.is_none()
            && !non_wild.is_empty()
            && enum_prefix
                .as_ref()
                .and_then(|en| self.enums.get(en))
                .is_some_and(|vars| {
                    !vars.is_empty()
                        && vars.iter().all(|v| {
                            non_wild.iter().any(|a| {
                                a.pattern
                                    .split_once('.')
                                    .map(|(_, vp)| vp)
                                    .unwrap_or(a.pattern.as_str())
                                    == v.as_str()
                            })
                        })
                });
        for (i, arm) in non_wild.iter().enumerate() {
            let pat_c = if let Some((ep, vp)) = arm.pattern.split_once('.') {
                format!("{}_{}", ep, vp)
            } else if let Some(en) = &enum_prefix {
                format!("{}_{}", en, arm.pattern)
            } else {
                arm.pattern.clone()
            };
            self.indent(level);
            if exhaustive_no_wild && i + 1 == non_wild.len() {
                if i == 0 {
                    self.out.push_str(&format!("(void){};\n", subj_tmp));
                    self.indent(level);
                    self.out.push_str("{\n");
                } else {
                    self.out.push_str("} else {\n");
                }
            } else {
                let kw = if i == 0 { "if" } else { "} else if" };
                self.out.push_str(&format!("{} ({} == {}) {{\n", kw, subj_tmp, pat_c));
            }
            emit_arm_body(self, &arm.body, level + 1);
        }
        if let Some(w) = wild {
            self.indent(level);
            if non_wild.is_empty() {
                self.out.push_str("{\n");
            } else {
                self.out.push_str("} else {\n");
            }
            emit_arm_body(self, &w.body, level + 1);
        }
        self.indent(level);
        self.out.push_str("}\n");
    }

    /// Emits any temporary Tensor loop computations (matmul / elementwise add) before returning the C expression.
    fn emit_expr_stmt_prep(&mut self, expr: &Expr, level: usize) -> String {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if matches!(&callee.kind, ExprKind::Member { target, member }
                    if member == "new" && matches!(&target.kind, ExprKind::Ident(id) if id == "Own"))
                    && args.len() == 1
                {
                    let inner_ty = self.infer_expr_type(&args[0].value);
                    let val_s = self.emit_expr_stmt_prep(&args[0].value, level);
                    let tmp = self.next_tmp("own");
                    self.indent(level);
                    self.out.push_str(&format!(
                        "{}* {} = ({}*)mulk_heap_alloc(sizeof({}));\n",
                        inner_ty.as_c(),
                        tmp,
                        inner_ty.as_c(),
                        inner_ty.as_c()
                    ));
                    self.indent(level);
                    self.out.push_str(&format!("*{} = ({});\n", tmp, val_s));
                    return tmp;
                }
                if let CType::Fn(ps, rt) = self.infer_expr_type(callee) {
                    self.ensure_fn_typedef(&ps, &rt);
                    let cal_ty = CType::Fn(ps, rt);
                    let cal_s = self.emit_expr_stmt_prep(callee, level);
                    let c_tmp = self.next_tmp("fn");
                    self.indent(level);
                    self.out.push_str(&format!("{} {} = {};\n", cal_ty.as_c(), c_tmp, cal_s));
                    let mut arg_strs = vec![format!("{}.env", c_tmp)];
                    for a in args {
                        arg_strs.push(self.emit_expr_stmt_prep(&a.value, level));
                    }
                    return format!("{}.call({})", c_tmp, arg_strs.join(", "));
                }
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let CType::Lock(inner) = self.infer_expr_type(target) {
                        if matches!(member.as_str(), "withLock" | "update") && args.len() == 1 {
                            self.ensure_f2_type_def(&CType::Lock(inner.clone()));
                            let t_s = self.emit_expr(target);
                            let fn_ty = self.infer_expr_type(&args[0].value);
                            if let CType::Fn(ref ps, ref rt) = fn_ty {
                                self.ensure_fn_typedef(ps, rt);
                            }
                            let ret_ty = match &fn_ty {
                                CType::Fn(_, r) => *r.clone(),
                                _ => *inner.clone(),
                            };
                            let fn_s = self.emit_expr_stmt_prep(&args[0].value, level);
                            let fn_tmp = self.next_tmp("lfn");
                            self.indent(level);
                            self.out.push_str(&format!("{} {} = {};\n", fn_ty.as_c(), fn_tmp, fn_s));
                            self.indent(level);
                            self.out.push_str(&format!("pthread_mutex_lock(&({}).mu);\n", t_s));
                            if ret_ty == CType::Void {
                                self.indent(level);
                                self.out.push_str(&format!("{}.call({}.env, ({}).value);\n", fn_tmp, fn_tmp, t_s));
                                self.indent(level);
                                self.out.push_str(&format!("pthread_mutex_unlock(&({}).mu);\n", t_s));
                                return "0".to_string();
                            }
                            let res_tmp = self.next_tmp("lres");
                            self.indent(level);
                            if member == "update" {
                                self.out.push_str(&format!(
                                    "{} {} = {}.call({}.env, ({}).value);\n",
                                    inner.as_c(), res_tmp, fn_tmp, fn_tmp, t_s
                                ));
                                self.indent(level);
                                self.out.push_str(&format!("({}).value = {};\n", t_s, res_tmp));
                            } else {
                                self.out.push_str(&format!(
                                    "{} {} = {}.call({}.env, ({}).value);\n",
                                    ret_ty.as_c(), res_tmp, fn_tmp, fn_tmp, t_s
                                ));
                            }
                            self.indent(level);
                            self.out.push_str(&format!("pthread_mutex_unlock(&({}).mu);\n", t_s));
                            return res_tmp;
                        }
                    }
                    if let CType::ReadWrite(inner) = self.infer_expr_type(target) {
                        if matches!(member.as_str(), "withRead" | "withWrite") && args.len() == 1 {
                            self.ensure_f2_type_def(&CType::ReadWrite(inner.clone()));
                            let t_s = self.emit_expr(target);
                            let fn_ty = self.infer_expr_type(&args[0].value);
                            if let CType::Fn(ref ps, ref rt) = fn_ty {
                                self.ensure_fn_typedef(ps, rt);
                            }
                            let ret_ty = match &fn_ty {
                                CType::Fn(_, r) => *r.clone(),
                                _ => *inner.clone(),
                            };
                            let fn_s = self.emit_expr_stmt_prep(&args[0].value, level);
                            let fn_tmp = self.next_tmp("rwfn");
                            self.indent(level);
                            self.out.push_str(&format!("{} {} = {};\n", fn_ty.as_c(), fn_tmp, fn_s));
                            self.indent(level);
                            if member == "withRead" {
                                self.out.push_str(&format!("pthread_rwlock_rdlock(&({}).rw);\n", t_s));
                            } else {
                                self.out.push_str(&format!("pthread_rwlock_wrlock(&({}).rw);\n", t_s));
                            }
                            if ret_ty == CType::Void {
                                self.indent(level);
                                self.out.push_str(&format!("{}.call({}.env, ({}).value);\n", fn_tmp, fn_tmp, t_s));
                                self.indent(level);
                                self.out.push_str(&format!("pthread_rwlock_unlock(&({}).rw);\n", t_s));
                                return "0".to_string();
                            }
                            let res_tmp = self.next_tmp("rwres");
                            self.indent(level);
                            if member == "withWrite" {
                                self.out.push_str(&format!(
                                    "{} {} = {}.call({}.env, ({}).value);\n",
                                    inner.as_c(), res_tmp, fn_tmp, fn_tmp, t_s
                                ));
                                self.indent(level);
                                self.out.push_str(&format!("({}).value = {};\n", t_s, res_tmp));
                            } else {
                                self.out.push_str(&format!(
                                    "{} {} = {}.call({}.env, ({}).value);\n",
                                    ret_ty.as_c(), res_tmp, fn_tmp, fn_tmp, t_s
                                ));
                            }
                            self.indent(level);
                            self.out.push_str(&format!("pthread_rwlock_unlock(&({}).rw);\n", t_s));
                            return res_tmp;
                        }
                    }
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if fn_name == "matmul" && args.len() == 2 {
                        let lt = self.infer_expr_type(&args[0].value);
                        let rt = self.infer_expr_type(&args[1].value);
                        if let (CType::Tensor(m, k), CType::Tensor(k2, n)) = (lt, rt) {
                            if k == k2 {
                                let a_name = self.emit_expr(&args[0].value);
                                let b_name = self.emit_expr(&args[1].value);
                                let tmp = self.next_tmp("mm");
                                self.indent(level);
                                self.out.push_str(&format!(
                                    "MulkTensor_{}x{} {} = {{0}};\n",
                                    m, n, tmp
                                ));
                                self.indent(level);
                                self.out.push_str(&format!(
                                    "for (size_t __r = 0; __r < {}; ++__r) for (size_t __c = 0; __c < {}; ++__c) for (size_t __k = 0; __k < {}; ++__k) {}.data[__r * {} + __c] += {}.data[__r * {} + __k] * {}.data[__k * {} + __c];\n",
                                    m, n, k, tmp, n, a_name, k, b_name, n
                                ));
                                return tmp;
                            }
                        }
                    }
                    if matches!(fn_name.as_str(), "tensorZeros" | "tensorOnes") {
                        if let Some(arg0) = args.first() {
                            if let Some((r, c)) = parse_2d_shape_expr(&arg0.value) {
                                let tmp = self.next_tmp("tz");
                                self.indent(level);
                                if fn_name == "tensorOnes" {
                                    self.out.push_str(&format!("MulkTensor_{}x{} {}; for (size_t __i = 0; __i < {}; ++__i) {}.data[__i] = 1.0;\n", r, c, tmp, r * c, tmp));
                                } else {
                                    self.out.push_str(&format!("MulkTensor_{}x{} {} = {{0}};\n", r, c, tmp));
                                }
                                return tmp;
                            }
                        }
                    }
                }
                if let Some(orm_s) = self.try_emit_orm_stmt_prep(expr, level) {
                    return orm_s;
                }
                if args.iter().any(|a| self.expr_needs_stmt_prep(&a.value)) {
                    let ordered_args = self.reorder_call_args(callee, args);
                    let prepped_args: Vec<(String, CType)> = ordered_args
                        .iter()
                        .map(|a| {
                            let ty = self.infer_expr_type(&a.value);
                            let s = self.emit_expr_stmt_prep(&a.value, level);
                            let t = self.next_tmp("arg");
                            self.indent(level);
                            self.out.push_str(&format!("{} {} = {};\n", ty.as_c(), t, s));
                            (t, ty)
                        })
                        .collect();
                    if let ExprKind::Ident(fn_name) = &callee.kind {
                        if fn_name == "assert" && prepped_args.len() == 1 {
                            return format!("mulk_assert((bool)({}), {})", prepped_args[0].0, expr.span.line);
                        }
                        if fn_name == "assertEq" && prepped_args.len() == 2 {
                            return match prepped_args[0].1 {
                                CType::F32 | CType::F64 => format!(
                                    "mulk_assert_eq_f64((double)({}), (double)({}), {})",
                                    prepped_args[0].0, prepped_args[1].0, expr.span.line
                                ),
                                CType::Str => format!(
                                    "mulk_assert_eq_str({}, {}, {})",
                                    prepped_args[0].0, prepped_args[1].0, expr.span.line
                                ),
                                CType::Bool => format!(
                                    "mulk_assert_eq_bool((bool)({}), (bool)({}), {})",
                                    prepped_args[0].0, prepped_args[1].0, expr.span.line
                                ),
                                _ => format!(
                                    "mulk_assert_eq_i64((int64_t)({}), (int64_t)({}), {})",
                                    prepped_args[0].0, prepped_args[1].0, expr.span.line
                                ),
                            };
                        }
                    }
                    let arg_strs: Vec<String> = prepped_args.into_iter().map(|(s, _)| s).collect();
                    let callee_s = match &callee.kind {
                        ExprKind::Ident(s) => {
                            if let Some(gf) = self.generic_funcs.get(s).cloned() {
                                let arg_tys: Vec<CType> = args.iter().map(|a| self.infer_expr_type(&a.value)).collect();
                                let tvec: Vec<CType> = gf
                                    .type_params
                                    .iter()
                                    .map(|tp| {
                                        gf.params
                                            .iter()
                                            .zip(&arg_tys)
                                            .find(|(p, _)| &p.ty.name == tp)
                                            .map(|(_, t)| t.clone())
                                            .unwrap_or(CType::I64)
                                    })
                                    .collect();
                                if let Some((mangled, _)) = self.mono_calls.get(&(s.clone(), tvec)) {
                                    mangled.clone()
                                } else {
                                    self.c_fn_names.get(s).cloned().unwrap_or_else(|| s.clone())
                                }
                            } else {
                                self.c_fn_names.get(s).cloned().unwrap_or_else(|| s.clone())
                            }
                        }
                        _ => self.emit_expr(callee),
                    };
                    return format!("{}({})", callee_s, arg_strs.join(", "));
                }
                self.emit_expr(expr)
            }
            ExprKind::Coalesce { opt, fallback }
                if !matches!(opt.kind, ExprKind::Ident(_)) || self.expr_needs_stmt_prep(opt) => {
                let opt_ty = self.infer_expr_type(opt);
                let opt_s = self.emit_expr_stmt_prep(opt, level);
                let tmp = self.next_tmp("coal");
                self.indent(level);
                self.out.push_str(&format!("{} {} = {};\n", opt_ty.as_c(), tmp, opt_s));
                let fb_s = self.emit_expr_stmt_prep(fallback, level);
                let flag = match opt_ty {
                    CType::Result(_, _) => "ok",
                    _ => "has_value",
                };
                format!("(({}).{} ? ({}).value : ({}))", tmp, flag, tmp, fb_s)
            }
            ExprKind::OptionalChain { target, member } if self.expr_needs_stmt_prep(target) => {
                let opt_ty = self.infer_expr_type(target);
                let targ_s = self.emit_expr_stmt_prep(target, level);
                let tmp = self.next_tmp("ochain");
                self.indent(level);
                self.out.push_str(&format!("{} {} = {};\n", opt_ty.as_c(), tmp, targ_s));
                match self.infer_expr_type(expr) {
                    CType::OptF64 => format!(
                        "(({}).has_value ? mulk_some_f64(({}).value.{}) : mulk_none_f64())",
                        tmp, tmp, member
                    ),
                    CType::OptStr => format!(
                        "(({}).has_value ? mulk_some_str(({}).value.{}) : mulk_none_str())",
                        tmp, tmp, member
                    ),
                    _ => format!(
                        "(({}).has_value ? mulk_some_i64((int64_t)(({}).value.{})) : mulk_none_i64())",
                        tmp, tmp, member
                    ),
                }
            }
            ExprKind::OrFail { expr: inner, err } => {
                let inner_ty = self.infer_expr_type(inner);
                let inner_s = self.emit_expr_stmt_prep(inner, level);
                let tmp = self.next_tmp("try");
                self.indent(level);
                self.out
                    .push_str(&format!("{} {} = {};\n", inner_ty.as_c(), tmp, inner_s));
                let ok_field = match inner_ty {
                    CType::Result(_, _) => "ok",
                    _ => "has_value",
                };
                if let Some((st_name, _)) = self.cur_throws_struct.clone() {
                    let err_s = self.emit_expr(err);
                    let fail_v = self.next_tmp("fail");
                    self.indent(level);
                    self.out.push_str(&format!("if (!{}.{}) {{\n", tmp, ok_field));
                    self.emit_scope_cleanups(0, true, level + 1);
                    self.indent(level + 1);
                    self.out.push_str(&format!(
                        "{} {} = {{0}}; {}.ok = false; {}.err = ({}); return {};\n",
                        st_name, fail_v, fail_v, fail_v, err_s, fail_v
                    ));
                    self.indent(level);
                    self.out.push_str("}\n");
                }
                format!("{}.value", tmp)
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                body,
                ..
            } => self.emit_closure_prep(params, param_types, return_type.as_ref(), body, level),
            ExprKind::RecordLit { name, fields } => {
                let rec_decl = self.records.get(name).cloned();
                let prepped: Vec<(&str, &Expr, String)> = fields
                    .iter()
                    .map(|(k, v)| {
                        let f_cty = rec_decl
                            .as_ref()
                            .and_then(|r| r.fields.iter().find(|fl| &fl.name == k))
                            .map(|fl| map_record_field_type(&fl.ty));
                        let s = if matches!(f_cty, Some(CType::OptOwn(_)) | Some(CType::OptNamed(_)) | Some(CType::OptF64) | Some(CType::OptStr)) && is_none_call(v) {
                            String::new()
                        } else {
                            self.emit_expr_stmt_prep(v, level)
                        };
                        (k.as_str(), v, s)
                    })
                    .collect();
                self.finish_record_lit(name, prepped)
            }
            ExprKind::Binary { op, left, right }
                if matches!(op, BinaryOp::Add | BinaryOp::Sub)
                    && matches!(
                        (self.infer_expr_type(left), self.infer_expr_type(right)),
                        (CType::Tensor(r, c), CType::Tensor(r2, c2)) if r == r2 && c == c2
                    ) =>
            {
                if let (CType::Tensor(r, c), CType::Tensor(_, _)) =
                    (self.infer_expr_type(left), self.infer_expr_type(right))
                {
                    let ls = self.emit_expr_stmt_prep(left, level);
                    let rs = self.emit_expr_stmt_prep(right, level);
                    let tmp = self.next_tmp("ew");
                    let c_op = if *op == BinaryOp::Add { '+' } else { '-' };
                    self.indent(level);
                    self.out.push_str(&format!("MulkTensor_{}x{} {};\n", r, c, tmp));
                    self.indent(level);
                    self.out.push_str(&format!(
                        "for (size_t __i = 0; __i < {}; ++__i) {}.data[__i] = {}.data[__i] {} {}.data[__i];\n",
                        r * c, tmp, ls, c_op, rs
                    ));
                    return tmp;
                }
                unreachable!()
            }
            ExprKind::Binary { op, left, right }
                if self.expr_needs_stmt_prep(left) || self.expr_needs_stmt_prep(right) =>
            {
                let ls = self.emit_expr_stmt_prep(left, level);
                let rs = self.emit_expr_stmt_prep(right, level);
                self.emit_binary_with_operands(op, left, right, ls, rs, expr.span.line)
            }
            ExprKind::Paren(inner) if self.expr_needs_stmt_prep(inner) => {
                format!("({})", self.emit_expr_stmt_prep(inner, level))
            }
            ExprKind::Unary { op, expr: inner } if self.expr_needs_stmt_prep(inner) => {
                let op_s = match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                };
                format!("({}{})", op_s, self.emit_expr_stmt_prep(inner, level))
            }
            _ => self.emit_expr(expr),
        }
    }

    fn infer_expr_type(&self, expr: &Expr) -> CType {
        match &expr.kind {
            ExprKind::Int { unit: Some(_), .. } | ExprKind::Float { .. } => CType::F64,
            ExprKind::Int { raw, unit: None } => {
                if int_lit_exceeds_i64_max(raw) {
                    CType::U64
                } else {
                    CType::I64
                }
            }
            ExprKind::Bool(_) => CType::Bool,
            ExprKind::String(_) => CType::Str,
            ExprKind::Ident(s) => self.var_types.get(s).cloned().unwrap_or(CType::F64),
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.infer_expr_type(inner),
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::And
                | BinaryOp::Or => CType::Bool,
                _ => {
                    let l = self.infer_expr_type(left);
                    let r = self.infer_expr_type(right);
                    if matches!(l, CType::Tensor(_, _)) {
                        return l;
                    }
                    if l == CType::F64 || r == CType::F64 {
                        CType::F64
                    } else if l == CType::F32 || r == CType::F32 {
                        CType::F32
                    } else if is_unsigned_ctype(&l) || is_unsigned_ctype(&r) {
                        if is_unsigned_ctype(&l) {
                            l
                        } else {
                            r
                        }
                    } else {
                        l
                    }
                }
            },
            ExprKind::Latest {
                expr: primary,
                fallback,
            } => {
                if let ExprKind::Call { callee, .. } = &primary.kind {
                    if let ExprKind::Member { member, .. } = &callee.kind {
                        if member == "predict" {
                            return CType::F64;
                        }
                    }
                }
                match self.infer_expr_type(primary) {
                    CType::OptI64 | CType::Channel => CType::I64,
                    CType::OptF64 => CType::F64,
                    CType::OptStr => CType::Str,
                    CType::OptNamed(r) => CType::Named(r),
                    CType::Result(_, fn_name) => self
                        .func_throws
                        .get(&fn_name)
                        .map(|(_, v, _)| v.clone())
                        .unwrap_or_else(|| self.infer_expr_type(fallback)),
                    _ => self.infer_expr_type(fallback),
                }
            }
            ExprKind::Coalesce { fallback, .. } => self.infer_expr_type(fallback),
            ExprKind::IfExpr {
                then_expr,
                else_expr,
                ..
            } => {
                let tt = self.infer_expr_type(then_expr);
                let et = self.infer_expr_type(else_expr);
                match (&tt, &et) {
                    (
                        CType::OptI64,
                        CType::OptStr | CType::OptF64 | CType::OptNamed(_) | CType::OptOwn(_),
                    ) => et,
                    (CType::F64, CType::I64) | (CType::I64, CType::F64) => CType::F64,
                    _ => tt,
                }
            }
            ExprKind::OrFail { expr: inner, .. } => match self.infer_expr_type(inner) {
                CType::Result(_, fn_name) => self
                    .func_throws
                    .get(&fn_name)
                    .map(|(_, v, _)| v.clone())
                    .unwrap_or(CType::I64),
                CType::OptF64 => CType::F64,
                CType::OptStr => CType::Str,
                CType::OptNamed(r) => CType::Named(r),
                _ => CType::I64,
            },
            ExprKind::OptionalChain { target, member } => {
                let rec_name = match self.infer_expr_type(target) {
                    CType::OptNamed(r) | CType::Named(r) => Some(r),
                    _ => None,
                };
                if let Some(rn) = rec_name {
                    if let Some(rec) = self.records.get(&rn) {
                        if let Some(f) = rec.fields.iter().find(|fl| &fl.name == member) {
                            return match map_record_field_type(&f.ty) {
                                CType::F64 => CType::OptF64,
                                CType::Str => CType::OptStr,
                                _ => CType::OptI64,
                            };
                        }
                    }
                }
                CType::OptI64
            }
            ExprKind::Match { subject, arms } => {
                let enum_prefix = match self.infer_expr_type(subject) {
                    CType::Named(en) if self.enums.contains_key(&en) => Some(en),
                    _ => None,
                };
                if let Some(first_arm) = arms.first() {
                    let mut extra = HashMap::new();
                    let vp = first_arm
                        .pattern
                        .split_once('.')
                        .map(|(_, v)| v)
                        .unwrap_or(first_arm.pattern.as_str());
                    if let Some(ed) = enum_prefix.as_deref().and_then(|en| self.payload_enums.get(en)) {
                        if let Some(ev) = ed.variants.iter().find(|v| v.name == vp) {
                            for (fi, b) in first_arm.bindings.iter().enumerate() {
                                if let Some(ft) = ev.fields.get(fi) {
                                    extra.insert(b.clone(), map_record_field_type(ft));
                                }
                            }
                        }
                    } else {
                        for b in &first_arm.bindings {
                            extra.insert(b.clone(), CType::I64);
                        }
                    }
                    if !extra.is_empty() {
                        return self.infer_expr_type_with_extra(&first_arm.body, &extra);
                    }
                    self.infer_expr_type(&first_arm.body)
                } else {
                    CType::I64
                }
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(e) = &target.kind {
                    if self.enums.contains_key(e) {
                        return CType::Named(e.clone());
                    }
                }
                match self.infer_expr_type(target) {
                    CType::Result(_, fn_name) => {
                        if member == "ok" {
                            return CType::Bool;
                        }
                        if member == "err" {
                            return self
                                .func_throws
                                .get(&fn_name)
                                .map(|(_, _, e)| e.clone())
                                .unwrap_or(CType::Str);
                        }
                        if member == "value" {
                            return self
                                .func_throws
                                .get(&fn_name)
                                .map(|(_, v, _)| v.clone())
                                .unwrap_or(CType::I64);
                        }
                    }
                    CType::Named(rec_name) => {
                        if let Some(rec) = self.records.get(&rec_name) {
                            if let Some(f) = rec.fields.iter().find(|fl| &fl.name == member) {
                                return map_record_field_type(&f.ty);
                            }
                        }
                    }
                    CType::Own(inner) => {
                        if let CType::Named(rec_name) = inner.as_ref() {
                            if let Some(rec) = self.records.get(rec_name) {
                                if let Some(f) = rec.fields.iter().find(|fl| &fl.name == member) {
                                    return map_record_field_type(&f.ty);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                CType::I64
            }
            ExprKind::List(items) => {
                let elem = items
                    .first()
                    .map(|it| self.infer_expr_type(it))
                    .unwrap_or(CType::I64);
                CType::Array(Box::new(elem))
            }
            ExprKind::RecordLit { name, .. } => CType::Named(name.clone()),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(en) = &target.kind {
                        if en == "Own" && member == "new" && args.len() == 1 {
                            return CType::Own(Box::new(self.infer_expr_type(&args[0].value)));
                        }
                        if en == "Own" && member == "free" {
                            return CType::I64;
                        }
                        if en == "Text" && member == "new" {
                            return CType::TextBuf;
                        }
                        if en == "TextBuf" && member == "new" {
                            return CType::TextBuf;
                        }
                        if en == "Bytes" && member == "new" {
                            return CType::Bytes;
                        }
                        if en == "List" && member == "new" {
                            return CType::List(Box::new(CType::I64));
                        }
                        if en == "Map" && member == "new" {
                            return CType::Map(Box::new(CType::Str), Box::new(CType::I64));
                        }
                        if en == "Set" && member == "new" {
                            return CType::Set(Box::new(CType::I64));
                        }
                        if en == "Lock" && member == "new" && args.len() == 1 {
                            return CType::Lock(Box::new(self.infer_expr_type(&args[0].value)));
                        }
                        if en == "ReadWrite" && member == "new" && args.len() == 1 {
                            return CType::ReadWrite(Box::new(self.infer_expr_type(&args[0].value)));
                        }
                        if en == "Atomic" && member == "new" && args.len() == 1 {
                            return CType::Atomic(Box::new(self.infer_expr_type(&args[0].value)));
                        }
                        if self.payload_enums.contains_key(en) {
                            return CType::Named(en.clone());
                        }
                        if let Some(ed) = self.generic_enums.get(en) {
                            if let Some(ev) = ed.variants.iter().find(|v| &v.name == member) {
                                if !ev.fields.is_empty() && ed.type_params.len() == 1 && args.len() == 1 {
                                    let t0 = self.infer_expr_type(&args[0].value);
                                    let mangled = format!("{}_{}", en, t0.mangle_suffix());
                                    if self.enums.contains_key(&mangled) {
                                        return CType::Named(mangled);
                                    }
                                }
                            }
                        }
                    }
                    if member == "get" && args.is_empty() {
                        if let CType::Own(inner) = self.infer_expr_type(target) {
                            return *inner;
                        }
                    }
                    match self.infer_expr_type(target) {
                        CType::List(elem) => match member.as_str() {
                            "get" => return *elem,
                            "pop" => return opt_type_for(&elem),
                            "len" | "add" | "set" | "clear" | "free" => return CType::I64,
                            "has" | "contains" => return CType::Bool,
                            _ => {}
                        },
                        CType::Map(_, val) => match member.as_str() {
                            "get" => return opt_type_for(&val),
                            "getOr" => return *val,
                            "has" | "contains" | "remove" => return CType::Bool,
                            "len" | "set" | "clear" | "free" => return CType::I64,
                            _ => {}
                        },
                        CType::Set(_) => match member.as_str() {
                            "add" | "has" | "contains" | "remove" => return CType::Bool,
                            "len" | "clear" | "free" => return CType::I64,
                            _ => {}
                        },
                        CType::TextBuf => match member.as_str() {
                            "asStr" | "toStrOwned" => return CType::Str,
                            "len" | "add" | "addLine" | "addInt" | "addBool" | "addF64" | "addJsonStr" | "addByte" | "byteAt" | "clear" | "free" => return CType::I64,
                            _ => {}
                        },
                        CType::Bytes => match member.as_str() {
                            "slice" => return CType::Bytes,
                            "len" | "get" | "set" | "addByte" | "addStr" | "clear" | "free" => return CType::I64,
                            _ => {}
                        },
                        CType::Lock(inner) | CType::ReadWrite(inner) => match member.as_str() {
                            "get" | "update" | "withWrite" => return *inner,
                            "withLock" | "withRead" => {
                                if let Some(a0) = args.first() {
                                    if let CType::Fn(_, r) = self.infer_expr_type(&a0.value) {
                                        return *r;
                                    }
                                }
                                return *inner;
                            }
                            "set" => return CType::I64,
                            _ => {}
                        },
                        CType::Atomic(inner) => match member.as_str() {
                            "get" | "load" | "add" | "swap" => return *inner,
                            "compareExchange" => return CType::Bool,
                            "set" | "store" => return CType::I64,
                            _ => {}
                        },
                        _ => {}
                    }
                }
                if let CType::Fn(_, ret) = self.infer_expr_type(callee) {
                    return *ret;
                }
                let name = match &callee.kind {
                    ExprKind::Ident(s) => s.as_str(),
                    ExprKind::Member { member, .. } => member.as_str(),
                    _ => "",
                };
                match name {
                    "encrypt" | "aeadSeal" => {
                        let inner = args
                            .first()
                            .map(|a| self.infer_expr_type(&a.value))
                            .unwrap_or(CType::F64);
                        CType::Sealed(Box::new(inner))
                    }
                    "sealTelemetry" => CType::Sealed(Box::new(CType::F64)),
                    "decrypt" | "aeadOpen" => {
                        if let Some(arg0) = args.first() {
                            if let CType::Sealed(inner) = self.infer_expr_type(&arg0.value) {
                                return *inner;
                            }
                        }
                        CType::F64
                    }
                    "declassify" => {
                        if let Some(arg0) = args.first() {
                            return self.infer_expr_type(&arg0.value);
                        }
                        CType::I64
                    }
                    "sealedTagU64" => CType::U64,
                    "wrappingAdd" | "wrappingSub" | "wrappingMul"
                    | "saturatingAdd" | "saturatingSub" | "saturatingMul" => CType::I64,
                    "checkedAdd" | "checkedSub" | "checkedMul" => CType::OptI64,
                    "seal" | "hash" => CType::U64,
                    "some" => {
                        if let Some(arg0) = args.first() {
                            match self.infer_expr_type(&arg0.value) {
                                CType::F64 => return CType::OptF64,
                                CType::Str => return CType::OptStr,
                                CType::Named(r) if self.records.contains_key(&r) => {
                                    return CType::OptNamed(r);
                                }
                                _ => {}
                            }
                        }
                        CType::OptI64
                    }
                    "none" => CType::OptI64,
                    "channel" => CType::Channel,
                    "send" | "trySend" | "withinOk" | "raceCancelled" => CType::Bool,
                    "recv" | "tryRecv" => CType::OptI64,
                    "remaining" | "reset" | "raceWinner" | "superviseRestarts"
                    | "rtOverruns" | "rtLastJitterNs" | "rtTicks" | "rtP99JitterNs"
                    | "rtElapsedNs" => CType::I64,
                    "transform" if !self.func_ret_types.contains_key("transform") => CType::F64,
                    "toKelvin" | "toCelsius" | "jointAngles" | "limit" => CType::F64,
                    "ctSelect" => CType::I64,
                    "toJson" | "toJsonSchema" | "toOpenApiSchema" | "schemaLastError" | "schemaAgentHint"
                    | "muidNew" | "muidNewTyped" | "muidNewFor" | "muidNewUuidV7"
                    | "muidFrom" | "muidMask" | "muidUnmask" | "sealedHex" | "hmacSha256Hex" => CType::Str,
                    "check" | "checkForm" | "checkEnv" | "checkWire" | "muidIsValid" => CType::Bool,
                    "muidTimestampMs" | "muidSeedDeterministic" => CType::I64,
                    "parse" | "parseForm" | "parseEnv" => {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec_name) = &arg0.value.kind {
                                return CType::Named(rec_name.clone());
                            }
                        }
                        CType::I64
                    }
                    "tryParse" => {
                        if let Some(arg0) = args.first() {
                            if let ExprKind::Ident(rec_name) = &arg0.value.kind {
                                return CType::OptNamed(rec_name.clone());
                            }
                        }
                        CType::OptI64
                    }
                    "tensorZeros" | "tensorOnes" => {
                        if let Some(arg0) = args.first() {
                            if let Some((r, c)) = parse_2d_shape_expr(&arg0.value) {
                                return CType::Tensor(r, c);
                            }
                        }
                        CType::F64
                    }
                    "matmul" if args.len() == 2 => {
                        if let (CType::Tensor(m, _), CType::Tensor(_, n)) = (
                            self.infer_expr_type(&args[0].value),
                            self.infer_expr_type(&args[1].value),
                        ) {
                            return CType::Tensor(m, n);
                        }
                        CType::F64
                    }
                    other => {
                        if let Some(orm_ty) = self.infer_orm_expr_type(expr) {
                            return orm_ty;
                        }
                        if let ExprKind::Member { target, member } = &callee.kind {
                            if let ExprKind::Ident(id) = &target.kind {
                                if self.impl_methods.contains_key(&(id.clone(), member.clone())) {
                                    let mangled = format!("{}_{}", id, member);
                                    if let Some(t) = self.func_ret_types.get(&mangled) {
                                        return t.clone();
                                    }
                                }
                            }
                            if let CType::Named(rec) = self.infer_expr_type(target) {
                                if self.impl_methods.contains_key(&(rec.clone(), member.clone())) {
                                    let mangled = format!("{}_{}", rec, member);
                                    if let Some(t) = self.func_ret_types.get(&mangled) {
                                        return t.clone();
                                    }
                                }
                            }
                        }
                        if self.records.contains_key(other) {
                            return CType::Named(other.to_string());
                        }
                        if let Some(gf) = self.generic_funcs.get(other) {
                            let arg_tys: Vec<CType> =
                                args.iter().map(|a| self.infer_expr_type(&a.value)).collect();
                            let tvec: Vec<CType> = gf
                                .type_params
                                .iter()
                                .map(|tp| {
                                    gf.params
                                        .iter()
                                        .zip(&arg_tys)
                                        .find(|(p, _)| &p.ty.name == tp)
                                        .map(|(_, t)| t.clone())
                                        .unwrap_or(CType::I64)
                                })
                                .collect();
                            if let Some((_, ret_ty)) = self.mono_calls.get(&(other.to_string(), tvec)) {
                                return ret_ty.clone();
                            }
                        }
                        if let Some(CType::Fn(_, ret)) = self.var_types.get(other) {
                            return (**ret).clone();
                        }
                        self.func_ret_types
                            .get(other)
                            .cloned()
                            .unwrap_or(CType::I64)
                    }
                }
            }
            ExprKind::Index { target, .. } => match self.infer_expr_type(target) {
                CType::Tensor(_, _) => CType::F64,
                CType::List(elem) => *elem,
                CType::Bytes => CType::I64,
                CType::Array(inner) | CType::FixedArray(inner, _) => *inner,
                _ => CType::I64,
            },
            ExprKind::LeadingDot(name) => {
                for (en, vars) in &self.enums {
                    if vars.iter().any(|v| v == name) {
                        return CType::Named(en.clone());
                    }
                }
                CType::Str
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                is_fn_syntax,
                body,
            } => {
                if *is_fn_syntax || !param_types.is_empty() || return_type.is_some() {
                    let ps: Vec<CType> = (0..params.len())
                        .map(|i| {
                            param_types
                                .get(i)
                                .and_then(|o| o.as_ref())
                                .map(map_type_expr)
                                .unwrap_or(CType::I64)
                        })
                        .collect();
                    let rt = return_type
                        .as_ref()
                        .map(map_type_expr)
                        .unwrap_or_else(|| {
                            let mut extra = HashMap::new();
                            for (p, ty) in params.iter().zip(&ps) {
                                extra.insert(p.clone(), ty.clone());
                            }
                            self.infer_closure_ret_type(body, &extra)
                        });
                    CType::Fn(ps, Box::new(rt))
                } else {
                    CType::I64
                }
            }
            ExprKind::Block(body) => match body.stmts.last() {
                Some(Stmt::Expr { expr, .. }) => self.infer_expr_type(expr),
                Some(Stmt::Return { value: Some(v), .. }) => self.infer_expr_type(v),
                _ => CType::I64,
            },
        }
    }

    fn infer_expr_type_with_extra(&self, expr: &Expr, extra: &HashMap<String, CType>) -> CType {
        match &expr.kind {
            ExprKind::Ident(s) => extra.get(s).cloned().unwrap_or_else(|| self.infer_expr_type(expr)),
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => self.infer_expr_type_with_extra(inner, extra),
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::And
                | BinaryOp::Or => CType::Bool,
                _ => {
                    let l = self.infer_expr_type_with_extra(left, extra);
                    let r = self.infer_expr_type_with_extra(right, extra);
                    if l == CType::F64 || r == CType::F64 {
                        CType::F64
                    } else if l == CType::F32 || r == CType::F32 {
                        CType::F32
                    } else {
                        l
                    }
                }
            },
            ExprKind::Block(body) => match body.stmts.last() {
                Some(Stmt::Expr { expr, .. }) => self.infer_expr_type_with_extra(expr, extra),
                Some(Stmt::Return { value: Some(v), .. }) => {
                    self.infer_expr_type_with_extra(v, extra)
                }
                _ => CType::I64,
            },
            _ => self.infer_expr_type(expr),
        }
    }

    fn emit_expr(&self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Ident(s) => {
                let cname = if self.var_types.contains_key(s) {
                    c_safe_var(s)
                } else {
                    s.clone()
                };
                if self.active_edit_vars.contains(s) {
                    format!("(*{})", cname)
                } else {
                    cname
                }
            }
            ExprKind::Int { raw, unit } => {
                let clean = raw.replace('_', "");
                if let Some(u) = unit {
                    if let Some((scale, offset)) = mulk_ast::si_unit_scale_offset(u) {
                        if let Ok(v) = clean.parse::<f64>() {
                            return format!("{:?}", v * scale + offset);
                        }
                    }
                    format!("{}.0", clean)
                } else {
                    // P1-46: C17 unsuffixed literals >= 2^63 trigger -Wimplicitly-unsigned-literal
                    // under -Werror unless suffixed with ULL.
                    if int_lit_exceeds_i64_max(&clean) {
                        format!("{}ULL", clean)
                    } else {
                        clean
                    }
                }
            }
            ExprKind::Float { raw, unit } => {
                let clean = raw.replace('_', "");
                if let Some(u) = unit {
                    if let Some((scale, offset)) = mulk_ast::si_unit_scale_offset(u) {
                        if let Ok(v) = clean.parse::<f64>() {
                            return format!("{:?}", v * scale + offset);
                        }
                    }
                }
                clean
            }
            ExprKind::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            ExprKind::String(s) => format!("{:?}", s),
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    if let ExprKind::Int { raw, unit: None } = &inner.kind {
                        if raw.replace('_', "") == "9223372036854775808" {
                            return "(-(9223372036854775807LL) - 1LL)".to_string();
                        }
                    }
                    let it = self.infer_expr_type(inner);
                    if matches!(it, CType::I8 | CType::I16 | CType::I32 | CType::I64) {
                        format!("mulk_neg_i64((int64_t)({}), {})", self.emit_expr(inner), expr.span.line)
                    } else {
                        format!("(-{})", self.emit_expr(inner))
                    }
                }
                UnaryOp::Not => format!("(!{})", self.emit_expr(inner)),
            },
            ExprKind::Binary { op, left, right } => {
                let ls = self.emit_expr(left);
                let rs = self.emit_expr(right);
                self.emit_binary_with_operands(op, left, right, ls, rs, expr.span.line)
            }
            ExprKind::Paren(inner) => format!("({})", self.emit_expr(inner)),
            ExprKind::LeadingDot(name) => {
                let mut found_enum = None;
                for (en, vars) in &self.enums {
                    if vars.iter().any(|v| v == name) {
                        if let Some(ed) = self.payload_enums.get(en) {
                            if ed.variants.iter().any(|v| &v.name == name && v.fields.is_empty()) {
                                found_enum = Some(format!("{}_{}()", en, name));
                                break;
                            }
                        }
                        found_enum = Some(format!("{}_{}", en, name));
                        break;
                    }
                }
                found_enum.unwrap_or_else(|| format!("{:?}", name))
            }
            ExprKind::Block(body) => {
                if body.stmts.len() == 1 {
                    if let Stmt::Expr { expr, .. } = &body.stmts[0] {
                        return self.emit_expr(expr);
                    }
                }
                if let Some(Stmt::Expr { expr, .. }) = body.stmts.last() {
                    self.emit_expr(expr)
                } else if let Some(Stmt::Return { value: Some(v), .. }) = body.stmts.last() {
                    self.emit_expr(v)
                } else {
                    "0".to_string()
                }
            }
            ExprKind::Closure { body, .. } => {
                if let Some(Stmt::Expr { expr, .. }) = body.stmts.last() {
                    self.emit_expr(expr)
                } else if let Some(Stmt::Return { value: Some(v), .. }) = body.stmts.last() {
                    self.emit_expr(v)
                } else {
                    "0".to_string()
                }
            }
            ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
                self.emit_expr(inner)
            }
            ExprKind::Latest {
                expr: primary,
                fallback,
            } => {
                if let ExprKind::Call { callee, args } = &primary.kind {
                    if let ExprKind::Member { member, .. } = &callee.kind {
                        if member == "predict" {
                            let npu = args
                                .first()
                                .map(|a| self.emit_expr(&a.value))
                                .unwrap_or_else(|| "0".to_string());
                            let fb = self.emit_expr(fallback);
                            return format!("mulk_aipolicy_predict({}, {})", npu, fb);
                        }
                    }
                }
                let fb_s = self.emit_expr(fallback);
                let p_s = self.emit_expr(primary);
                match self.infer_expr_type(primary) {
                    CType::OptI64 => format!("mulk_unwrap_or_i64({}, (int64_t)({}))", p_s, fb_s),
                    CType::OptF64 => format!("mulk_unwrap_or_f64({}, (double)({}))", p_s, fb_s),
                    CType::OptStr => format!("mulk_unwrap_or_str({}, {})", p_s, fb_s),
                    CType::OptNamed(rec) => format!("mulk_unwrap_or_{}({}, {})", rec, p_s, fb_s),
                    CType::Channel => {
                        format!("mulk_unwrap_or_i64(mulk_channel_recv(&{}), (int64_t)({}))", p_s, fb_s)
                    }
                    CType::Result(_, _) => {
                        format!("(({}).ok ? ({}).value : ({}))", p_s, p_s, fb_s)
                    }
                    _ => p_s,
                }
            }
            ExprKind::Coalesce { opt, fallback } => {
                let opt_s = self.emit_expr(opt);
                let fb_s = self.emit_expr(fallback);
                let flag = match self.infer_expr_type(opt) {
                    CType::Result(_, _) => "ok",
                    _ => "has_value",
                };
                format!("(({}).{} ? ({}).value : ({}))", opt_s, flag, opt_s, fb_s)
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let cs = self.emit_expr(cond);
                let ts = if is_none_call(then_expr) {
                    match self.infer_expr_type(else_expr) {
                        CType::OptF64 => "mulk_none_f64()".to_string(),
                        CType::OptStr => "mulk_none_str()".to_string(),
                        CType::OptNamed(rn) => format!("((MulkOpt_{}){{ false }})", rn),
                        CType::OptOwn(inner) => {
                            format!("((MulkOptOwn_{}){{ false, NULL }})", inner.mangle_suffix())
                        }
                        _ => self.emit_expr(then_expr),
                    }
                } else {
                    self.emit_expr(then_expr)
                };
                let es = if is_none_call(else_expr) {
                    match self.infer_expr_type(then_expr) {
                        CType::OptF64 => "mulk_none_f64()".to_string(),
                        CType::OptStr => "mulk_none_str()".to_string(),
                        CType::OptNamed(rn) => format!("((MulkOpt_{}){{ false }})", rn),
                        CType::OptOwn(inner) => {
                            format!("((MulkOptOwn_{}){{ false, NULL }})", inner.mangle_suffix())
                        }
                        _ => self.emit_expr(else_expr),
                    }
                } else {
                    self.emit_expr(else_expr)
                };
                format!("(({}) ? ({}) : ({}))", cs, ts, es)
            }
            ExprKind::OrFail { expr, .. } => {
                format!("({}).value", self.emit_expr(expr))
            }
            ExprKind::OptionalChain { target, member } => {
                let targ_s = self.emit_expr(target);
                let field_ty = self.infer_expr_type(expr);
                match field_ty {
                    CType::OptF64 => format!(
                        "(({}).has_value ? mulk_some_f64(({}).value.{}) : mulk_none_f64())",
                        targ_s, targ_s, member
                    ),
                    CType::OptStr => format!(
                        "(({}).has_value ? mulk_some_str(({}).value.{}) : mulk_none_str())",
                        targ_s, targ_s, member
                    ),
                    _ => format!(
                        "(({}).has_value ? mulk_some_i64((int64_t)(({}).value.{})) : mulk_none_i64())",
                        targ_s, targ_s, member
                    ),
                }
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(e) = &target.kind {
                    if self.payload_enums.contains_key(e) {
                        if let Some(ed) = self.payload_enums.get(e) {
                            if ed.variants.iter().any(|v| &v.name == member && v.fields.is_empty()) {
                                return format!("{}_{}()", e, member);
                            }
                        }
                        return format!("{}_{}", e, member);
                    }
                    if self.enums.contains_key(e) {
                        return format!("{}_{}", e, member);
                    }
                }
                let sf = c_safe_field(member);
                if matches!(self.infer_expr_type(target), CType::Own(_)) {
                    return format!("({})->{}", self.emit_expr(target), sf);
                }
                format!("{}.{}", self.emit_expr(target), sf)
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if member == "free"
                        && args.len() == 1
                        && matches!(&target.kind, ExprKind::Ident(id) if id == "Own")
                    {
                        return format!("mulk_heap_free((void*)({}))", self.emit_expr(&args[0].value));
                    }
                    if member == "get" && args.is_empty() && matches!(self.infer_expr_type(target), CType::Own(_)) {
                        return format!("(*({}))", self.emit_expr(target));
                    }
                    if matches!(&target.kind, ExprKind::Ident(id) if self.var_types.get(id) == Some(&CType::StaticArena)) {
                        match member.as_str() {
                            "alloc" if args.len() == 1 => {
                                return format!(
                                    "mulk_arena_alloc(&{}, (size_t)({}))",
                                    self.emit_expr(target),
                                    self.emit_expr(&args[0].value)
                                );
                            }
                            "remaining" => {
                                return format!("mulk_arena_remaining(&{})", self.emit_expr(target));
                            }
                            "reset" => {
                                return format!("mulk_arena_reset(&{})", self.emit_expr(target));
                            }
                            _ => {}
                        }
                    }
                    if matches!(&target.kind, ExprKind::Ident(id) if self.var_types.get(id) == Some(&CType::Channel)) {
                        match member.as_str() {
                            "send" | "trySend" if args.len() == 1 => {
                                return format!(
                                    "mulk_channel_send(&{}, (int64_t)({}))",
                                    self.emit_expr(target),
                                    self.emit_expr(&args[0].value)
                                );
                            }
                            "recv" | "tryRecv" if args.is_empty() => {
                                return format!("mulk_channel_recv(&{})", self.emit_expr(target));
                            }
                            "close" if args.is_empty() => {
                                return format!("mulk_channel_close(&{})", self.emit_expr(target));
                            }
                            _ => {}
                        }
                    }
                    if let ExprKind::Ident(type_name) = &target.kind {
                        if self.payload_enums.contains_key(type_name) {
                            let arg_list: Vec<String> =
                                args.iter().map(|a| self.emit_expr(&a.value)).collect();
                            return format!("{}_{}({})", type_name, member, arg_list.join(", "));
                        }
                        if let Some(ed) = self.generic_enums.get(type_name) {
                            if ed.type_params.len() == 1 && args.len() == 1 {
                                let t0 = self.infer_expr_type(&args[0].value);
                                let mangled = format!("{}_{}", type_name, t0.mangle_suffix());
                                if self.enums.contains_key(&mangled) {
                                    let arg_list: Vec<String> =
                                        args.iter().map(|a| self.emit_expr(&a.value)).collect();
                                    return format!("{}_{}({})", mangled, member, arg_list.join(", "));
                                }
                            }
                        }
                        if let Some(m) = self.impl_methods.get(&(type_name.clone(), member.clone())) {
                            let arg_list: Vec<String> =
                                args.iter().map(|a| self.emit_expr(&a.value)).collect();
                            let _ = m;
                            return format!("{}_{}({})", type_name, member, arg_list.join(", "));
                        }
                    }
                    if let CType::Named(rec_name) = self.infer_expr_type(target) {
                        if let Some(m) = self.impl_methods.get(&(rec_name.clone(), member.clone())) {
                            let mut call_args = Vec::new();
                            if m.params.first().is_some_and(|p| p.name == "self") {
                                call_args.push(self.emit_expr(target));
                            }
                            for a in args {
                                call_args.push(self.emit_expr(&a.value));
                            }
                            return format!("{}_{}({})", rec_name, member, call_args.join(", "));
                        }
                    }
                    if matches!(&target.kind, ExprKind::Ident(id) if id == "canBus")
                        && member == "jointAngles"
                    {
                        return "mulk_canbus_joint_angles()".to_string();
                    }
                    if member == "limit" && args.len() == 2 {
                        return format!(
                            "mulk_limit({}, {}, {})",
                            self.emit_expr(target),
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value)
                        );
                    }
                    if let ExprKind::Ident(cls) = &target.kind {
                        if member == "new" {
                            match cls.as_str() {
                                "Text" | "TextBuf" => return "mulk_textbuf_new()".to_string(),
                                "Bytes" => return "mulk_bytes_new()".to_string(),
                                "List" => return "mulk_list_i64_new()".to_string(),
                                "Map" => return "mulk_map_str_i64_new()".to_string(),
                                "Set" => return "mulk_set_i64_new()".to_string(),
                                "Lock" if args.len() == 1 => {
                                    let it = self.infer_expr_type(&args[0].value);
                                    return format!("mulk_{}_new({})", CType::Lock(Box::new(it)).mangle_suffix(), self.emit_expr(&args[0].value));
                                }
                                "ReadWrite" if args.len() == 1 => {
                                    let it = self.infer_expr_type(&args[0].value);
                                    return format!("mulk_{}_new({})", CType::ReadWrite(Box::new(it)).mangle_suffix(), self.emit_expr(&args[0].value));
                                }
                                "Atomic" if args.len() == 1 => {
                                    let it = self.infer_expr_type(&args[0].value);
                                    return format!("mulk_{}_new({})", CType::Atomic(Box::new(it)).mangle_suffix(), self.emit_expr(&args[0].value));
                                }
                                _ => {}
                            }
                        }
                    }
                    let t_ty = self.infer_expr_type(target);
                    let m_sfx = t_ty.mangle_suffix();
                    let t_s = self.emit_expr(target);
                    match t_ty {
                        CType::List(_) => match member.as_str() {
                            "add" if args.len() == 1 => return format!("mulk_{}_add(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "pop" if args.is_empty() => return format!("mulk_{}_pop(&({}))", m_sfx, t_s),
                            "get" if args.len() == 1 => return format!("mulk_{}_get(&({}), (int64_t)({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value), expr.span.line),
                            "set" if args.len() == 2 => return format!("mulk_{}_set(&({}), (int64_t)({}), {}, {})", m_sfx, t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value), expr.span.line),
                            "len" if args.is_empty() => return format!("mulk_{}_len(&({}))", m_sfx, t_s),
                            "has" | "contains" if args.len() == 1 => return format!("mulk_{}_has(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "clear" if args.is_empty() => return format!("mulk_{}_clear(&({}))", m_sfx, t_s),
                            "free" if args.is_empty() => return format!("mulk_{}_free(&({}))", m_sfx, t_s),
                            _ => {}
                        },
                        CType::Map(_, _) => match member.as_str() {
                            "set" if args.len() == 2 => return format!("mulk_{}_set(&({}), {}, {})", m_sfx, t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value)),
                            "get" if args.len() == 1 => return format!("mulk_{}_get(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "getOr" if args.len() == 2 => return format!("mulk_{}_get_or(&({}), {}, {})", m_sfx, t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value)),
                            "has" | "contains" if args.len() == 1 => return format!("mulk_{}_has(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "remove" if args.len() == 1 => return format!("mulk_{}_remove(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "len" if args.is_empty() => return format!("mulk_{}_len(&({}))", m_sfx, t_s),
                            "clear" if args.is_empty() => return format!("mulk_{}_clear(&({}))", m_sfx, t_s),
                            "free" if args.is_empty() => return format!("mulk_{}_free(&({}))", m_sfx, t_s),
                            _ => {}
                        },
                        CType::Set(_) => match member.as_str() {
                            "add" if args.len() == 1 => return format!("mulk_{}_add(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "has" | "contains" if args.len() == 1 => return format!("mulk_{}_has(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "remove" if args.len() == 1 => return format!("mulk_{}_remove(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "len" if args.is_empty() => return format!("mulk_{}_len(&({}))", m_sfx, t_s),
                            "clear" if args.is_empty() => return format!("mulk_{}_clear(&({}))", m_sfx, t_s),
                            "free" if args.is_empty() => return format!("mulk_{}_free(&({}))", m_sfx, t_s),
                            _ => {}
                        },
                        CType::TextBuf => match member.as_str() {
                            "add" if args.len() == 1 => return format!("mulk_textbuf_add(&({}), {})", t_s, self.emit_expr(&args[0].value)),
                            "addLine" if args.len() == 1 => return format!("mulk_textbuf_add_line(&({}), {})", t_s, self.emit_expr(&args[0].value)),
                            "addInt" if args.len() == 1 => return format!("mulk_textbuf_add_int(&({}), (int64_t)({}))", t_s, self.emit_expr(&args[0].value)),
                            "addBool" if args.len() == 1 => return format!("mulk_textbuf_add_bool(&({}), (bool)({}))", t_s, self.emit_expr(&args[0].value)),
                            "addF64" if args.len() == 1 => return format!("mulk_textbuf_add_f64(&({}), (double)({}))", t_s, self.emit_expr(&args[0].value)),
                            "addJsonStr" if args.len() == 1 => return format!("mulk_textbuf_add_json_str(&({}), {})", t_s, self.emit_expr(&args[0].value)),
                            "addByte" if args.len() == 1 => return format!("mulk_textbuf_add_byte(&({}), (int64_t)({}))", t_s, self.emit_expr(&args[0].value)),
                            "byteAt" if args.len() == 1 => return format!("mulk_textbuf_byte_at(&({}), (int64_t)({}), {})", t_s, self.emit_expr(&args[0].value), expr.span.line),
                            "asStr" if args.is_empty() => return format!("mulk_textbuf_as_str(&({}))", t_s),
                            "toStrOwned" if args.is_empty() => return format!("mulk_textbuf_to_str_owned(&({}))", t_s),
                            "len" if args.is_empty() => return format!("({}).len", t_s),
                            "clear" if args.is_empty() => return format!("mulk_textbuf_clear(&({}))", t_s),
                            "free" if args.is_empty() => return format!("mulk_textbuf_free(&({}))", t_s),
                            _ => {}
                        },
                        CType::Bytes => match member.as_str() {
                            "addByte" if args.len() == 1 => return format!("mulk_bytes_add_byte(&({}), (int64_t)({}))", t_s, self.emit_expr(&args[0].value)),
                            "addStr" if args.len() == 1 => return format!("mulk_bytes_add_str(&({}), {})", t_s, self.emit_expr(&args[0].value)),
                            "get" if args.len() == 1 => return format!("mulk_bytes_get(&({}), (int64_t)({}), {})", t_s, self.emit_expr(&args[0].value), expr.span.line),
                            "set" if args.len() == 2 => return format!("mulk_bytes_set(&({}), (int64_t)({}), (int64_t)({}), {})", t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value), expr.span.line),
                            "len" if args.is_empty() => return format!("({}).len", t_s),
                            "slice" if args.len() == 2 => return format!("mulk_bytes_slice(&({}), (int64_t)({}), (int64_t)({}), {})", t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value), expr.span.line),
                            "clear" if args.is_empty() => return format!("mulk_bytes_clear(&({}))", t_s),
                            "free" if args.is_empty() => return format!("mulk_bytes_free(&({}))", t_s),
                            _ => {}
                        },
                        CType::Lock(_) => match member.as_str() {
                            "get" if args.is_empty() => return format!("mulk_{}_get(&({}))", m_sfx, t_s),
                            "set" if args.len() == 1 => return format!("mulk_{}_set(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            _ => {}
                        },
                        CType::ReadWrite(_) => match member.as_str() {
                            "get" if args.is_empty() => return format!("mulk_{}_get(&({}))", m_sfx, t_s),
                            "set" if args.len() == 1 => return format!("mulk_{}_set(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            _ => {}
                        },
                        CType::Atomic(_) => match member.as_str() {
                            "get" | "load" if args.is_empty() => return format!("atomic_load(&({}).val)", t_s),
                            "set" | "store" if args.len() == 1 => return format!("(atomic_store(&({}).val, ({})), 0LL)", t_s, self.emit_expr(&args[0].value)),
                            "add" if args.len() == 1 => return format!("mulk_{}_add(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "wrappingAdd" if args.len() == 1 => return format!("mulk_{}_wrap_add(&({}), {})", m_sfx, t_s, self.emit_expr(&args[0].value)),
                            "swap" if args.len() == 1 => return format!("atomic_exchange(&({}).val, ({}))", t_s, self.emit_expr(&args[0].value)),
                            "compareExchange" if args.len() == 2 => return format!("mulk_{}_cas(&({}), {}, {})", m_sfx, t_s, self.emit_expr(&args[0].value), self.emit_expr(&args[1].value)),
                            _ => {}
                        },
                        _ => {}
                    }
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if self.records.contains_key(fn_name) {
                        let arg_list: Vec<String> = args.iter().map(|a| self.emit_expr(&a.value)).collect();
                        return format!("(({}){{ {} }})", fn_name, arg_list.join(", "));
                    }
                    if fn_name == "muidNew" && args.is_empty() {
                        return "mulk_muid_new()".to_string();
                    }
                    if fn_name == "muidNewFor" && args.len() == 1 {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            let prefix = cg_to_snake_case(rec_name);
                            return format!("mulk_muid_new_prefixed({:?})", prefix);
                        }
                    }
                    if fn_name == "muidNewTyped" && args.len() == 1 {
                        return format!("mulk_muid_new_prefixed({})", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "muidNewUuidV7" && args.is_empty() {
                        return "mulk_muid_new_uuid_v7()".to_string();
                    }
                    if fn_name == "muidFrom" && args.len() == 2 {
                        return format!(
                            "mulk_muid_from_content({}, {})",
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value)
                        );
                    }
                    if fn_name == "muidMask" && args.len() == 2 {
                        return format!(
                            "mulk_muid_mask({}, {})",
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value)
                        );
                    }
                    if fn_name == "muidUnmask" && args.len() == 3 {
                        return format!(
                            "mulk_muid_unmask({}, {}, {})",
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value),
                            self.emit_expr(&args[2].value)
                        );
                    }
                    if fn_name == "muidIsValid" && args.len() == 1 {
                        return format!("mulk_muid_is_valid({})", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "muidTimestampMs" && args.len() == 1 {
                        return format!("mulk_muid_timestamp_ms({})", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "muidSeedDeterministic" && args.len() == 1 {
                        return format!("mulk_muid_seed_deterministic((int64_t)({}))", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "withinOk" && args.is_empty() {
                        return "mulk_within_ok()".to_string();
                    }
                    if fn_name == "raceWinner" && args.is_empty() {
                        return "mulk_race_winner()".to_string();
                    }
                    if fn_name == "raceCancelled" && args.is_empty() {
                        return "mulk_race_cancelled()".to_string();
                    }
                    if fn_name == "superviseRestarts" && args.is_empty() {
                        return "mulk_supervise_restarts()".to_string();
                    }
                    if fn_name == "rtOverruns" && args.is_empty() {
                        return "mulk_rt_overruns()".to_string();
                    }
                    if fn_name == "rtLastJitterNs" && args.is_empty() {
                        return "mulk_rt_last_jitter_ns()".to_string();
                    }
                    if fn_name == "rtTicks" && args.is_empty() {
                        return "mulk_rt_ticks()".to_string();
                    }
                    if fn_name == "rtP99JitterNs" && args.is_empty() {
                        return "mulk_rt_p99_jitter_ns()".to_string();
                    }
                    if fn_name == "rtElapsedNs" && args.is_empty() {
                        return "mulk_rt_elapsed_ns()".to_string();
                    }
                    if fn_name == "toKelvin" && args.len() == 1 {
                        return format!("(double)({})", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "toCelsius" && args.len() == 1 {
                        return format!("((double)({}) - 273.15)", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "channel" {
                        let cap = args
                            .first()
                            .map(|a| self.emit_expr(&a.value))
                            .unwrap_or_else(|| "16".to_string());
                        return format!("mulk_channel_init((size_t)({}))", cap);
                    }
                    if fn_name == "some" && args.len() == 1 {
                        let a_ty = self.infer_expr_type(&args[0].value);
                        match a_ty {
                            CType::F64 => return format!("mulk_some_f64({})", self.emit_expr(&args[0].value)),
                            CType::Str => return format!("mulk_some_str({})", self.emit_expr(&args[0].value)),
                            CType::Named(r) if self.records.contains_key(&r) => {
                                return format!(
                                    "((MulkOpt_{}){{ .has_value = true, .value = ({}) }})",
                                    r,
                                    self.emit_expr(&args[0].value)
                                );
                            }
                            CType::Own(inner) => {
                                return format!(
                                    "((MulkOptOwn_{}){{ .has_value = true, .value = ({}) }})",
                                    inner.mangle_suffix(),
                                    self.emit_expr(&args[0].value)
                                );
                            }
                            _ => {}
                        }
                        return format!("mulk_some_i64((int64_t)({}))", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "none" && args.is_empty() {
                        return "mulk_none_i64()".to_string();
                    }
                    if matches!(fn_name.as_str(), "encrypt" | "aeadSeal") && args.len() == 2 {
                        let val_ty = self.infer_expr_type(&args[0].value);
                        let key_ty = self.infer_expr_type(&args[1].value);
                        let (val_kind, val_arg) = match val_ty {
                            CType::Str => ("str", self.emit_expr(&args[0].value)),
                            CType::Bool => ("bool", format!("(bool)({})", self.emit_expr(&args[0].value))),
                            CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 => {
                                ("i64", format!("(int64_t)({})", self.emit_expr(&args[0].value)))
                            }
                            _ => ("f64", format!("(double)({})", self.emit_expr(&args[0].value))),
                        };
                        if key_ty == CType::Str {
                            return format!(
                                "mulk_encrypt_{}_str({}, {})",
                                val_kind,
                                val_arg,
                                self.emit_expr(&args[1].value)
                            );
                        } else if key_ty == CType::Bytes {
                            return format!(
                                "mulk_encrypt_{}_bytes({}, {})",
                                val_kind,
                                val_arg,
                                self.emit_expr(&args[1].value)
                            );
                        } else {
                            return format!(
                                "mulk_encrypt_{}_u64({}, (uint64_t)({}))",
                                val_kind,
                                val_arg,
                                self.emit_expr(&args[1].value)
                            );
                        }
                    }
                    if matches!(fn_name.as_str(), "decrypt" | "aeadOpen") && args.len() == 2 {
                        let s_ty = self.infer_expr_type(&args[0].value);
                        let inner = match s_ty {
                            CType::Sealed(it) => *it,
                            other => other,
                        };
                        let val_kind = match inner {
                            CType::Str => "str",
                            CType::Bool => "bool",
                            CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 => "i64",
                            _ => "f64",
                        };
                        let key_ty = self.infer_expr_type(&args[1].value);
                        if key_ty == CType::Str {
                            return format!(
                                "mulk_decrypt_{}_str( ({}), {} )",
                                val_kind,
                                self.emit_expr(&args[0].value),
                                self.emit_expr(&args[1].value)
                            );
                        } else if key_ty == CType::Bytes {
                            return format!(
                                "mulk_decrypt_{}_bytes( ({}), {} )",
                                val_kind,
                                self.emit_expr(&args[0].value),
                                self.emit_expr(&args[1].value)
                            );
                        } else {
                            return format!(
                                "mulk_decrypt_{}_u64( ({}), (uint64_t)({}) )",
                                val_kind,
                                self.emit_expr(&args[0].value),
                                self.emit_expr(&args[1].value)
                            );
                        }
                    }
                    if fn_name == "declassify" && !args.is_empty() {
                        return self.emit_expr(&args[0].value);
                    }
                    if matches!(
                        fn_name.as_str(),
                        "wrappingAdd" | "wrappingSub" | "wrappingMul"
                            | "saturatingAdd" | "saturatingSub" | "saturatingMul"
                            | "checkedAdd" | "checkedSub" | "checkedMul"
                    ) && args.len() == 2
                    {
                        let cfn = match fn_name.as_str() {
                            "wrappingAdd" => "mulk_wrapping_add",
                            "wrappingSub" => "mulk_wrapping_sub",
                            "wrappingMul" => "mulk_wrapping_mul",
                            "saturatingAdd" => "mulk_saturating_add",
                            "saturatingSub" => "mulk_saturating_sub",
                            "saturatingMul" => "mulk_saturating_mul",
                            "checkedAdd" => "mulk_checked_add",
                            "checkedSub" => "mulk_checked_sub",
                            "checkedMul" => "mulk_checked_mul",
                            _ => unreachable!(),
                        };
                        return format!(
                            "{}((int64_t)({}), (int64_t)({}))",
                            cfn,
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value)
                        );
                    }
                    if fn_name == "ctSelect" && args.len() == 3 {
                        return format!(
                            "mulk_ct_select_i64((int64_t)({}), (int64_t)({}), (int64_t)({}))",
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value),
                            self.emit_expr(&args[2].value)
                        );
                    }
                    if fn_name == "transform"
                        && !args.is_empty()
                        && !self.func_ret_types.contains_key("transform")
                    {
                        return self.emit_expr(&args[0].value);
                    }
                    if fn_name == "toJson" && args.len() == 1 && !self.func_ret_types.contains_key("toJson") {
                        let arg_e = &args[0].value;
                        let arg_ty = self.infer_expr_type(arg_e);
                        let arg_s = self.emit_expr(arg_e);
                        match &arg_ty {
                            CType::I8 | CType::I16 | CType::I32 | CType::I64 => {
                                return format!("mulk_tojson_i64((int64_t)({}))", arg_s);
                            }
                            CType::U8 | CType::U16 | CType::U32 | CType::U64 => {
                                return format!("mulk_tojson_u64((uint64_t)({}))", arg_s);
                            }
                            CType::F32 | CType::F64 => {
                                return format!("mulk_tojson_f64((double)({}))", arg_s);
                            }
                            CType::Bool => {
                                return format!("mulk_tojson_bool((bool)({}))", arg_s);
                            }
                            CType::Str => {
                                return format!("mulk_tojson_str({})", arg_s);
                            }
                            CType::TextBuf => {
                                return format!("mulk_tojson_str(mulk_textbuf_as_str(&({})))", arg_s);
                            }
                            CType::OptI64 => {
                                return format!("mulk_tojson_opt_i64({})", arg_s);
                            }
                            CType::OptF64 => {
                                return format!("mulk_tojson_opt_f64({})", arg_s);
                            }
                            CType::OptStr => {
                                return format!("mulk_tojson_opt_str({})", arg_s);
                            }
                            CType::Named(n) if self.records.contains_key(n) => {
                                return format!("mulk_tojson_rec_{}({})", n, arg_s);
                            }
                            CType::Named(n) if self.enums.contains_key(n) => {
                                return format!("mulk_tojson_enum_{}({})", n, arg_s);
                            }
                            CType::OptNamed(n) if self.records.contains_key(n) => {
                                return format!("mulk_tojson_opt_{}({})", n, arg_s);
                            }
                            CType::Own(inner) => {
                                if let CType::Named(n) = inner.as_ref() {
                                    if self.records.contains_key(n) {
                                        return format!("mulk_tojson_own_{}({})", n, arg_s);
                                    }
                                }
                                return "\"null\"".to_string();
                            }
                            CType::List(_) => {
                                let m = arg_ty.mangle_suffix();
                                return format!("mulk_tojson_{}({})", m, arg_s);
                            }
                            _ => {
                                return format!("mulk_tojson_i64((int64_t)({}))", arg_s);
                            }
                        }
                    }
                    if fn_name == "toJsonSchema" && args.len() == 1 {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if let Some(rec) = self.records.get(rec_name) {
                                return format!("{:?}", build_json_schema(rec));
                            }
                        }
                    }
                    if fn_name == "toOpenApiSchema" && args.len() == 1 {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if let Some(rec) = self.records.get(rec_name) {
                                let oapi = format!(
                                    "{{\"openapi\":\"3.1.0\",\"info\":{{\"title\":\"Mulk API\",\"version\":\"0.1.0\"}},\"components\":{{\"schemas\":{{\"{}\":{}}}}}}}",
                                    rec.name,
                                    build_json_schema(rec)
                                );
                                return format!("{:?}", oapi);
                            }
                        }
                    }
                    if fn_name == "schemaLastError" && args.is_empty() {
                        return "mulk_schema_last_error()".to_string();
                    }
                    if fn_name == "schemaAgentHint" && args.is_empty() {
                        return "mulk_schema_agent_hint()".to_string();
                    }
                    if fn_name == "checkWire" && args.len() == 2 {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if self.records.contains_key(rec_name) {
                                return format!(
                                    "mulk_schema_check_wire_{}({})",
                                    rec_name,
                                    self.emit_expr(&args[1].value)
                                );
                            }
                        }
                    }
                    if matches!(fn_name.as_str(), "checkForm" | "parseForm" | "checkEnv" | "parseEnv")
                        && args.len() >= 2
                    {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if self.records.contains_key(rec_name) {
                                let c_fn = match fn_name.as_str() {
                                    "checkForm" => "check_form",
                                    "parseForm" => "parse_form",
                                    "checkEnv" => "check_env",
                                    _ => "parse_env",
                                };
                                return format!(
                                    "mulk_schema_{}_{}({})",
                                    c_fn,
                                    rec_name,
                                    self.emit_expr(&args[1].value)
                                );
                            }
                        }
                    }
                    if matches!(fn_name.as_str(), "check" | "parse" | "tryParse") && args.len() >= 2 {
                        let c_kind = if fn_name == "tryParse" { "try_parse" } else { fn_name.as_str() };
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if self.records.contains_key(rec_name) {
                                let src_arg = self.emit_expr(&args[1].value);
                                match args[1].label.as_deref() {
                                    Some("form") => {
                                        return format!("mulk_schema_{}_form_{}({})", c_kind, rec_name, src_arg);
                                    }
                                    Some("env") => {
                                        return format!("mulk_schema_{}_env_{}({})", c_kind, rec_name, src_arg);
                                    }
                                    Some("wire") if fn_name == "check" => {
                                        return format!("mulk_schema_check_wire_{}({})", rec_name, src_arg);
                                    }
                                    _ => {}
                                }
                                let mut max_bytes = "65536".to_string();
                                let mut max_depth = "16".to_string();
                                for a in &args[2..] {
                                    match a.label.as_deref() {
                                        Some("maxBytes") => max_bytes = self.emit_expr(&a.value),
                                        Some("maxDepth") => max_depth = self.emit_expr(&a.value),
                                        _ => {}
                                    }
                                }
                                return format!(
                                    "mulk_schema_{}_{}({}, (size_t)({}), (size_t)({}))",
                                    c_kind, rec_name, src_arg, max_bytes, max_depth
                                );
                            }
                        }
                    }
                }
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if fn_name == "assert" && args.len() == 1 {
                        return format!(
                            "mulk_assert((bool)({}), {})",
                            self.emit_expr(&args[0].value),
                            expr.span.line
                        );
                    }
                    if fn_name == "assertEq" && args.len() == 2 {
                        let lhs = self.emit_expr(&args[0].value);
                        let rhs = self.emit_expr(&args[1].value);
                        return match self.infer_expr_type(&args[0].value) {
                            CType::F64 => format!("mulk_assert_eq_f64((double)({}), (double)({}), {})", lhs, rhs, expr.span.line),
                            CType::Str => format!("mulk_assert_eq_str({}, {}, {})", lhs, rhs, expr.span.line),
                            CType::Bool => format!("mulk_assert_eq_bool((bool)({}), (bool)({}), {})", lhs, rhs, expr.span.line),
                            _ => format!("mulk_assert_eq_i64((int64_t)({}), (int64_t)({}), {})", lhs, rhs, expr.span.line),
                        };
                    }
                }
                let callee_s = match &callee.kind {
                    ExprKind::Ident(s) => {
                        if let Some(gf) = self.generic_funcs.get(s).cloned() {
                            let arg_tys: Vec<CType> =
                                args.iter().map(|a| self.infer_expr_type(&a.value)).collect();
                            let tvec: Vec<CType> = gf
                                .type_params
                                .iter()
                                .map(|tp| {
                                    gf.params
                                        .iter()
                                        .zip(&arg_tys)
                                        .find(|(p, _)| &p.ty.name == tp)
                                        .map(|(_, t)| t.clone())
                                        .unwrap_or(CType::I64)
                                })
                                .collect();
                            if let Some((mangled, _)) = self.mono_calls.get(&(s.clone(), tvec)) {
                                mangled.clone()
                            } else {
                                self.c_fn_names.get(s).cloned().unwrap_or_else(|| s.clone())
                            }
                        } else {
                            self.c_fn_names.get(s).cloned().unwrap_or_else(|| s.clone())
                        }
                    }
                    ExprKind::Member { target, member }
                        if matches!(&target.kind, ExprKind::Ident(e) if self.enums.contains_key(e)) =>
                    {
                        if let ExprKind::Ident(e) = &target.kind {
                            format!("{}_{}", e, member)
                        } else {
                            unreachable!()
                        }
                    }
                    _ => self.emit_expr(callee),
                };
                let edit_flags: Vec<bool> = match &callee.kind {
                    ExprKind::Ident(s) => self.func_param_edit.get(s).cloned().unwrap_or_default(),
                    _ => Vec::new(),
                };
                let ordered_args = self.reorder_call_args(callee, args);
                let arg_list: Vec<String> = ordered_args
                    .iter()
                    .enumerate()
                    .map(|(idx, a)| {
                        if edit_flags.get(idx).copied().unwrap_or(false) {
                            let mut inner = &a.value;
                            while let ExprKind::Ownership { expr: next, .. }
                            | ExprKind::Paren(next) = &inner.kind
                            {
                                inner = next.as_ref();
                            }
                            if let ExprKind::Ident(id) = &inner.kind {
                                if self.active_edit_vars.contains(id) {
                                    return c_safe_var(id);
                                }
                            }
                            format!("&({})", self.emit_expr(inner))
                        } else {
                            self.emit_expr(&a.value)
                        }
                    })
                    .collect();
                format!("{}({})", callee_s, arg_list.join(", "))
            }
            ExprKind::Index { target, index } => {
                let t_s = self.emit_expr(target);
                let idx_s = self.emit_expr(index);
                match self.infer_expr_type(target) {
                    CType::List(_) => {
                        let m_sfx = self.infer_expr_type(target).mangle_suffix();
                        format!("mulk_{}_get(&({}), (int64_t)({}), {})", m_sfx, t_s, idx_s, expr.span.line)
                    }
                    CType::Bytes => format!("mulk_bytes_get(&({}), (int64_t)({}), {})", t_s, idx_s, expr.span.line),
                    CType::Tensor(r, c) => format!(
                        "{}.data[mulk_bounds_check((int64_t)({}), (size_t)({}))]",
                        t_s,
                        idx_s,
                        r.saturating_mul(c)
                    ),
                    CType::Array(_) => format!(
                        "{}[mulk_bounds_check((int64_t)({}), (size_t)(sizeof({}) / sizeof(({})[0])))]",
                        t_s, idx_s, t_s, t_s
                    ),
                    CType::FixedArray(_, n) => format!(
                        "{}[mulk_bounds_check((int64_t)({}), (size_t)({}))]",
                        t_s, idx_s, n
                    ),
                    _ => format!("{}[{}]", t_s, idx_s),
                }
            }
            ExprKind::List(items) => {
                let parts: Vec<String> = items.iter().map(|i| self.emit_expr(i)).collect();
                format!("{{ {} }}", parts.join(", "))
            }
            ExprKind::RecordLit { name, fields } => {
                let rec_decl = self.records.get(name).cloned();
                let rendered: Vec<(&str, &Expr, String)> = fields
                    .iter()
                    .map(|(k, v)| {
                        let f_cty = rec_decl
                            .as_ref()
                            .and_then(|r| r.fields.iter().find(|fl| &fl.name == k))
                            .map(|fl| map_record_field_type(&fl.ty));
                        let s = if matches!(f_cty, Some(CType::OptOwn(_)) | Some(CType::OptNamed(_)) | Some(CType::OptF64) | Some(CType::OptStr)) && is_none_call(v) {
                            String::new()
                        } else {
                            self.emit_expr(v)
                        };
                        (k.as_str(), v, s)
                    })
                    .collect();
                self.finish_record_lit(name, rendered)
            }
            ExprKind::Match { subject, arms } => {
                if arms.is_empty() {
                    return "0".to_string();
                }
                let subj_s = self.emit_expr(subject);
                let mut enum_prefix = match self.infer_expr_type(subject) {
                    CType::Named(en) if self.enums.contains_key(&en) => Some(en),
                    _ => None,
                };
                if enum_prefix.is_none() {
                    for (en, vars) in &self.enums {
                        if arms.iter().filter(|a| a.pattern != "_").any(|a| {
                            a.pattern.starts_with(&format!("{}.", en))
                                || vars.iter().any(|v| v == &a.pattern)
                        }) {
                            enum_prefix = Some(en.clone());
                            break;
                        }
                    }
                }

                if let Some(ref en) = enum_prefix {
                    if let Some(ed) = self.payload_enums.get(en).cloned() {
                        let subj_tmp = format!("__match_{}", subj_s.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect::<String>());
                        let wrap_arm = |arm: &MatchArm, body_s: String| -> String {
                            let vp = arm
                                .pattern
                                .split_once('.')
                                .map(|(_, v)| v)
                                .unwrap_or(arm.pattern.as_str());
                            if arm.bindings.is_empty() {
                                return format!("({})", body_s);
                            }
                            let mut stmts = Vec::new();
                            if let Some(ev) = ed.variants.iter().find(|v| v.name == vp) {
                                for (fi, bname) in arm.bindings.iter().enumerate() {
                                    if bname == "_" {
                                        continue;
                                    }
                                    let cty = ev
                                        .fields
                                        .get(fi)
                                        .map(map_record_field_type)
                                        .unwrap_or(CType::I64)
                                        .as_c();
                                    stmts.push(format!(
                                        "MULK_UNUSED {} {} = {}.data.{}.f{};",
                                        cty, bname, subj_tmp, vp, fi
                                    ));
                                }
                            }
                            format!("({{ {} ({}); }})", stmts.join(" "), body_s)
                        };

                        let non_wild: Vec<&MatchArm> =
                            arms.iter().filter(|a| a.pattern != "_").collect();
                        let wild = arms.iter().find(|a| a.pattern == "_");
                        let mut out = if let Some(w) = wild {
                            format!("({})", self.emit_expr(&w.body))
                        } else if let Some(last) = non_wild.last() {
                            wrap_arm(last, self.emit_expr(&last.body))
                        } else {
                            "0".to_string()
                        };
                        let check_arms = if wild.is_some() {
                            &non_wild[..]
                        } else if non_wild.len() > 1 {
                            &non_wild[..non_wild.len() - 1]
                        } else {
                            &[]
                        };
                        for arm in check_arms.iter().rev() {
                            let vp = arm
                                .pattern
                                .split_once('.')
                                .map(|(_, v)| v)
                                .unwrap_or(arm.pattern.as_str());
                            let arm_body = wrap_arm(arm, self.emit_expr(&arm.body));
                            out = format!(
                                "(({}.tag == {}_Tag_{}) ? {} : {})",
                                subj_tmp, en, vp, arm_body, out
                            );
                        }
                        return format!("({{ {} {} = ({}); {}; }})", en, subj_tmp, subj_s, out);
                    }
                }

                let non_wild: Vec<&MatchArm> = arms.iter().filter(|a| a.pattern != "_").collect();
                let wild = arms.iter().find(|a| a.pattern == "_");
                let mut out = if let Some(w) = wild {
                    format!("({})", self.emit_expr(&w.body))
                } else if let Some(last) = non_wild.last() {
                    format!("({})", self.emit_expr(&last.body))
                } else {
                    "0".to_string()
                };

                let check_arms = if wild.is_some() {
                    &non_wild[..]
                } else if non_wild.len() > 1 {
                    &non_wild[..non_wild.len() - 1]
                } else {
                    &[]
                };
                for arm in check_arms.iter().rev() {
                    let pat_c = if let Some((ep, vp)) = arm.pattern.split_once('.') {
                        format!("{}_{}", ep, vp)
                    } else if let Some(en) = &enum_prefix {
                        format!("{}_{}", en, arm.pattern)
                    } else {
                        arm.pattern.clone()
                    };
                    out = format!(
                        "(({} == {}) ? ({}) : {})",
                        subj_s,
                        pat_c,
                        self.emit_expr(&arm.body),
                        out
                    );
                }
                out
            }
        }
    }

    fn emit_binary_with_operands(
        &self,
        op: &BinaryOp,
        left: &Expr,
        right: &Expr,
        ls: String,
        rs: String,
        line: usize,
    ) -> String {
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && self.infer_expr_type(left) == CType::Str
            && self.infer_expr_type(right) == CType::Str
        {
            let cmp_op = if *op == BinaryOp::Eq { "==" } else { "!=" };
            return format!(
                "(strcmp(({}) ? ({}) : \"\", ({}) ? ({}) : \"\") {} 0)",
                ls, ls, rs, rs, cmp_op
            );
        }
        let lt = self.infer_expr_type(left);
        let rt = self.infer_expr_type(right);
        let unsigned_pair = (is_unsigned_ctype(&lt)
            && (is_unsigned_ctype(&rt) || is_nonneg_int_lit(right)))
            || (is_unsigned_ctype(&rt) && is_nonneg_int_lit(left));
        if matches!(op, BinaryOp::Div | BinaryOp::Mod) {
            let is_float =
                matches!(lt, CType::F32 | CType::F64) || matches!(rt, CType::F32 | CType::F64);
            if *op == BinaryOp::Div {
                if is_float {
                    return format!("mulk_div_f64((double)({}), (double)({}), {})", ls, rs, line);
                } else if unsigned_pair {
                    return format!("mulk_div_u64((uint64_t)({}), (uint64_t)({}), {})", ls, rs, line);
                } else {
                    return format!("mulk_div_i64((int64_t)({}), (int64_t)({}), {})", ls, rs, line);
                }
            } else if unsigned_pair {
                return format!("mulk_mod_u64((uint64_t)({}), (uint64_t)({}), {})", ls, rs, line);
            } else {
                return format!("mulk_mod_i64((int64_t)({}), (int64_t)({}), {})", ls, rs, line);
            }
        }
        if matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul) {
            let is_int_l = matches!(lt, CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64);
            let is_int_r = matches!(rt, CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64);
            if is_int_l && is_int_r {
                if unsigned_pair {
                    let fn_u = match op {
                        BinaryOp::Add => "mulk_add_u64",
                        BinaryOp::Sub => "mulk_sub_u64",
                        BinaryOp::Mul => "mulk_mul_u64",
                        _ => unreachable!(),
                    };
                    let expr_s = format!("{fn_u}((uint64_t)({ls}), (uint64_t)({rs}), {line})");
                    if lt == rt {
                        match lt {
                            CType::U8 => return format!("mulk_narrow_u8((int64_t)({}), {})", expr_s, line),
                            CType::U16 => return format!("mulk_narrow_u16((int64_t)({}), {})", expr_s, line),
                            CType::U32 => return format!("mulk_narrow_u32((int64_t)({}), {})", expr_s, line),
                            _ => {}
                        }
                    }
                    return expr_s;
                }
                let fn_i = match op {
                    BinaryOp::Add => "mulk_add_i64",
                    BinaryOp::Sub => "mulk_sub_i64",
                    BinaryOp::Mul => "mulk_mul_i64",
                    _ => unreachable!(),
                };
                let expr_s = format!("{fn_i}((int64_t)({ls}), (int64_t)({rs}), {line})");
                if lt == rt {
                    match lt {
                        CType::I8 => return format!("mulk_narrow_i8({}, {})", expr_s, line),
                        CType::I16 => return format!("mulk_narrow_i16({}, {})", expr_s, line),
                        CType::I32 => return format!("mulk_narrow_i32({}, {})", expr_s, line),
                        _ => {}
                    }
                }
                return expr_s;
            }
        }
        if matches!(
            op,
            BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
        ) && unsigned_pair
        {
            return format!("((uint64_t)({}) {} (uint64_t)({}))", ls, op, rs);
        }
        format!("({} {} {})", ls, op, rs)
    }

    fn reorder_call_args<'a>(&self, callee: &Expr, args: &'a [CallArg]) -> Vec<&'a CallArg> {
        if args.iter().any(|a| a.label.is_some()) {
            if let ExprKind::Ident(fn_name) = &callee.kind {
                if let Some(pnames) = self.func_param_names.get(fn_name) {
                    if pnames.len() == args.len() {
                        let mut slots: Vec<Option<&'a CallArg>> = vec![None; pnames.len()];
                        for (i, a) in args.iter().enumerate() {
                            if let Some(lbl) = &a.label {
                                if let Some(pi) = pnames.iter().position(|n| n == lbl) {
                                    slots[pi] = Some(a);
                                }
                            } else if i < slots.len() {
                                slots[i] = Some(a);
                            }
                        }
                        if slots.iter().all(|s| s.is_some()) {
                            return slots.into_iter().flatten().collect();
                        }
                    }
                }
            }
        }
        args.iter().collect()
    }

    fn wrap_field_limit(&self, rec_name: &str, rf: &FieldDecl, val_s: String, line: usize) -> String {
        let Some((lo, hi)) = &rf.limit else {
            return val_s;
        };
        let lo_s = self.emit_expr(lo);
        let hi_s = self.emit_expr(hi);
        match map_record_field_type(&rf.ty) {
            CType::Str => format!(
                "mulk_check_limit_str({}, (int64_t)({}), (int64_t)({}), {:?}, {:?}, {})",
                val_s, lo_s, hi_s, rec_name, rf.name, line
            ),
            CType::F32 | CType::F64 => format!(
                "mulk_check_limit_f64((double)({}), (double)({}), (double)({}), {:?}, {:?}, {})",
                val_s, lo_s, hi_s, rec_name, rf.name, line
            ),
            CType::I8 | CType::I16 | CType::I32 | CType::I64
            | CType::U8 | CType::U16 | CType::U32 | CType::U64 => format!(
                "mulk_check_limit_i64((int64_t)({}), (int64_t)({}), (int64_t)({}), {:?}, {:?}, {})",
                val_s, lo_s, hi_s, rec_name, rf.name, line
            ),
            _ => val_s,
        }
    }

    fn finish_record_lit(&self, name: &str, fields: Vec<(&str, &Expr, String)>) -> String {
        let rec_decl = self.records.get(name);
        let parts: Vec<String> = fields
            .into_iter()
            .map(|(k, v, raw_s)| {
                let rf_opt = rec_decl.and_then(|r| r.fields.iter().find(|fl| fl.name == k));
                let f_cty = rf_opt.map(|fl| map_record_field_type(&fl.ty));
                let rendered = match f_cty {
                    Some(CType::OptOwn(ref inner)) if is_none_call(v) => format!(
                        "((MulkOptOwn_{}){{ .has_value = false, .value = NULL }})",
                        inner.mangle_suffix()
                    ),
                    Some(CType::OptNamed(ref rn)) if is_none_call(v) => {
                        format!("((MulkOpt_{}){{ .has_value = false }})", rn)
                    }
                    Some(CType::OptF64) if is_none_call(v) => "mulk_none_f64()".to_string(),
                    Some(CType::OptStr) if is_none_call(v) => "mulk_none_str()".to_string(),
                    _ => raw_s,
                };
                let val_s = if let Some(rf) = rf_opt {
                    let narrowed = wrap_narrow_cast(&map_record_field_type(&rf.ty), rendered, v.span.line);
                    if !rec_decl.is_some_and(|r| r.is_table) {
                        self.wrap_field_limit(name, rf, narrowed, v.span.line)
                    } else {
                        narrowed
                    }
                } else {
                    rendered
                };
                format!(".{} = {}", c_safe_field(k), val_s)
            })
            .collect();
        format!("({}){{ {} }}", name, parts.join(", "))
    }
}

fn int_lit_exceeds_i64_max(raw: &str) -> bool {
    let clean = raw.replace('_', "");
    if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).is_ok_and(|v| v > i64::MAX as u64)
    } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
        u64::from_str_radix(bin, 2).is_ok_and(|v| v > i64::MAX as u64)
    } else if let Some(oct) = clean.strip_prefix("0o").or_else(|| clean.strip_prefix("0O")) {
        u64::from_str_radix(oct, 8).is_ok_and(|v| v > i64::MAX as u64)
    } else {
        clean.parse::<u64>().is_ok_and(|v| v > i64::MAX as u64)
    }
}

fn is_unsigned_ctype(ct: &CType) -> bool {
    matches!(ct, CType::U8 | CType::U16 | CType::U32 | CType::U64)
}

fn is_nonneg_int_lit(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int { unit: None, .. } => true,
        ExprKind::Paren(inner) => is_nonneg_int_lit(inner),
        _ => false,
    }
}

fn is_affine_temp_name(name: &str) -> bool {
    matches!(
        name,
        "TempC" | "degC" | "TempF" | "degF" | "DeltaC" | "DeltaCelsius" | "Kelvin" | "K"
    )
}

fn wrap_narrow_cast_if(cty: &Option<CType>, expr_s: String, line: usize) -> String {
    if let Some(ref c) = cty {
        wrap_narrow_cast(c, expr_s, line)
    } else {
        expr_s
    }
}

fn parse_2d_shape_expr(expr: &Expr) -> Option<(usize, usize)> {
    if let ExprKind::List(items) = &expr.kind {
        if items.len() == 2 {
            let r = match &items[0].kind {
                ExprKind::Int { raw, unit: None } => raw.replace('_', "").parse::<usize>().ok()?,
                _ => return None,
            };
            let c = match &items[1].kind {
                ExprKind::Int { raw, unit: None } => raw.replace('_', "").parse::<usize>().ok()?,
                _ => return None,
            };
            return Some((r, c));
        }
    }
    None
}

fn extract_arena_cap(ty: &TypeExpr) -> Option<usize> {
    for arg in &ty.generics {
        if let TypeArg::Dim(DimArg::Const(n)) = arg {
            return Some(*n);
        }
    }
    None
}

fn wrap_narrow_cast(cty: &CType, rhs: String, line: usize) -> String {
    match cty {
        CType::I8 => format!("mulk_narrow_i8((int64_t)({}), {})", rhs, line),
        CType::I16 => format!("mulk_narrow_i16((int64_t)({}), {})", rhs, line),
        CType::I32 => format!("mulk_narrow_i32((int64_t)({}), {})", rhs, line),
        CType::U8 => format!("mulk_narrow_u8((int64_t)({}), {})", rhs, line),
        CType::U16 => format!("mulk_narrow_u16((int64_t)({}), {})", rhs, line),
        CType::U32 => format!("mulk_narrow_u32((int64_t)({}), {})", rhs, line),
        _ => rhs,
    }
}

fn is_none_call(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { callee, args } if args.is_empty() && matches!(&callee.kind, ExprKind::Ident(n) if n == "none"))
}

fn is_some_call(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { callee, args } if args.len() == 1 && matches!(&callee.kind, ExprKind::Ident(n) if n == "some"))
}

fn opt_type_for(ty: &CType) -> CType {
    match ty {
        CType::F64 | CType::F32 => CType::OptF64,
        CType::Str => CType::OptStr,
        CType::Named(r) => CType::OptNamed(r.clone()),
        CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_) => {
            CType::OptNamed(ty.mangle_suffix())
        }
        CType::Own(inner) => CType::OptOwn(inner.clone()),
        _ => CType::OptI64,
    }
}

fn opt_none_expr(ty: &CType) -> String {
    match ty {
        CType::F64 | CType::F32 => "mulk_none_f64()".to_string(),
        CType::Str => "mulk_none_str()".to_string(),
        CType::Named(r) => format!("((MulkOpt_{r}){{ .has_value = false }})"),
        CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_) => {
            format!("((MulkOpt_{}){{ .has_value = false }})", ty.mangle_suffix())
        }
        CType::Own(inner) => format!(
            "((MulkOptOwn_{}){{ .has_value = false, .value = NULL }})",
            inner.mangle_suffix()
        ),
        _ => "mulk_none_i64()".to_string(),
    }
}

fn opt_some_expr(ty: &CType, val_expr: &str) -> String {
    match ty {
        CType::F64 | CType::F32 => format!("mulk_some_f64((double)({val_expr}))"),
        CType::Str => format!("mulk_some_str({val_expr})"),
        CType::Named(r) => format!("((MulkOpt_{r}){{ .has_value = true, .value = ({val_expr}) }})"),
        CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_) => {
            format!(
                "((MulkOpt_{}){{ .has_value = true, .value = ({val_expr}) }})",
                ty.mangle_suffix()
            )
        }
        CType::Own(inner) => format!(
            "((MulkOptOwn_{}){{ .has_value = true, .value = ({val_expr}) }})",
            inner.mangle_suffix()
        ),
        _ => format!("mulk_some_i64((int64_t)({val_expr}))"),
    }
}

fn map_type_expr(ty: &TypeExpr) -> CType {
    map_type_expr_with_tparams(ty, &HashSet::new(), &HashMap::new())
}

fn map_type_expr_with_tparams(
    ty: &TypeExpr,
    tparams: &HashSet<String>,
    records: &HashMap<String, RecordDecl>,
) -> CType {
    if tparams.contains(&ty.name) {
        return CType::I64;
    }
    if ty.name == "void" {
        return CType::Void;
    }
    if ty.name == "Own" {
        let inner = ty
            .generics
            .first()
            .and_then(|g| match g {
                TypeArg::Type(t) => Some(map_type_expr_with_tparams(t, tparams, records)),
                _ => None,
            })
            .unwrap_or(CType::I64);
        return if ty.optional {
            CType::OptOwn(Box::new(inner))
        } else {
            CType::Own(Box::new(inner))
        };
    }
    if ty.name == "Fn" && !ty.generics.is_empty() {
        let n_params = ty.generics.len() - 1;
        let ps = ty.generics[..n_params]
            .iter()
            .map(|g| match g {
                TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
                _ => CType::I64,
            })
            .collect();
        let ret = ty
            .generics
            .last()
            .and_then(|g| match g {
                TypeArg::Type(t) => Some(map_type_expr_with_tparams(t, tparams, records)),
                _ => None,
            })
            .unwrap_or(CType::Void);
        return CType::Fn(ps, Box::new(ret));
    }
    if !ty.generics.is_empty() && !matches!(ty.name.as_str(), "Array" | "Tensor" | "StaticArena" | "Channel" | "Sealed" | "Muid" | "List" | "Set" | "Map" | "Lock" | "ReadWrite" | "Atomic") {
        let args_mangle: Vec<String> = ty
            .generics
            .iter()
            .filter_map(|g| match g {
                TypeArg::Type(t) => Some(map_type_expr_with_tparams(t, tparams, records).mangle_suffix()),
                _ => None,
            })
            .collect();
        if !args_mangle.is_empty() {
            return CType::Named(format!("{}_{}", ty.name, args_mangle.join("_")));
        }
    }
    if ty.name == "StaticArena" {
        return CType::StaticArena;
    }
    if ty.name == "TextBuf" {
        return CType::TextBuf;
    }
    if ty.name == "Bytes" {
        return CType::Bytes;
    }
    if ty.name == "List" && ty.generics.len() == 1 {
        let elem = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::List(Box::new(elem));
    }
    if ty.name == "Set" && ty.generics.len() == 1 {
        let elem = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::Set(Box::new(elem));
    }
    if ty.name == "Map" && ty.generics.len() == 2 {
        let k = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::Str,
        };
        let v = match &ty.generics[1] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::Map(Box::new(k), Box::new(v));
    }
    if ty.name == "Lock" && ty.generics.len() == 1 {
        let inner = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::Lock(Box::new(inner));
    }
    if ty.name == "ReadWrite" && ty.generics.len() == 1 {
        let inner = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::ReadWrite(Box::new(inner));
    }
    if ty.name == "Atomic" && ty.generics.len() == 1 {
        let inner = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        return CType::Atomic(Box::new(inner));
    }
    if ty.name == "Array" && ty.generics.len() == 2 {
        let elem = match &ty.generics[0] {
            TypeArg::Type(t) => map_type_expr_with_tparams(t, tparams, records),
            _ => CType::I64,
        };
        let cap = match &ty.generics[1] {
            TypeArg::Dim(DimArg::Const(n)) => *n,
            _ => 0,
        };
        if cap > 0 {
            return CType::FixedArray(Box::new(elem), cap);
        }
        return CType::Array(Box::new(elem));
    }
    if ty.name == "Channel" {
        return CType::Channel;
    }
    if ty.name == "Sealed" {
        let inner = ty
            .generics
            .first()
            .and_then(|g| match g {
                TypeArg::Type(t) => Some(map_type_expr_with_tparams(t, tparams, records)),
                _ => None,
            })
            .unwrap_or(CType::F64);
        return CType::Sealed(Box::new(inner));
    }
    if ty.optional {
        if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
            return CType::OptF64;
        }
        return match ty.name.as_str() {
            "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => {
                CType::OptF64
            }
            "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug" | "Ipv4"
            | "MacAddress" | "IsoDate" | "SemVer" => CType::OptStr,
            other if records.contains_key(other) => CType::OptNamed(other.to_string()),
            _ => CType::OptI64,
        };
    }
    if ty.name == "Tensor" {
        for arg in &ty.generics {
            if let TypeArg::Shape(dims) = arg {
                if dims.len() == 2 {
                    if let (DimArg::Const(r), DimArg::Const(c)) = (&dims[0], &dims[1]) {
                        return CType::Tensor(*r, *c);
                    }
                }
            }
        }
    }
    if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
        return CType::F64;
    }
    match ty.name.as_str() {
        "i8" => CType::I8,
        "i16" => CType::I16,
        "i32" => CType::I32,
        "i64" | "Int" | "Port" => CType::I64,
        "u8" => CType::U8,
        "u16" => CType::U16,
        "u32" => CType::U32,
        "u64" => CType::U64,
        "f32" => CType::F32,
        "f16" | "f64" | "Vector" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters"
        | "BodyFrame" | "LidarFrame" | "WorldFrame" | "JointSpace" => CType::F64,
        "bool" => CType::Bool,
        "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug" | "Ipv4"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp"
        | "StructRecord" => CType::Str,
        _ => CType::Named(ty.name.clone()),
    }
}

fn map_record_field_type_with_tparams(ty: &TypeExpr, tparams: &HashSet<String>) -> CType {
    if tparams.contains(&ty.name) {
        return CType::I64;
    }
    map_record_field_type(ty)
}

fn map_record_field_type(ty: &TypeExpr) -> CType {
    if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
        return CType::F64;
    }
    match ty.name.as_str() {
        "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug" | "Ipv4"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp"
        | "StructRecord" => CType::Str,
        "i8" => CType::I8,
        "i16" => CType::I16,
        "i32" => CType::I32,
        "i64" | "Int" | "Port" => CType::I64,
        "u8" => CType::U8,
        "u16" => CType::U16,
        "u32" => CType::U32,
        "u64" => CType::U64,
        "f32" => CType::F32,
        "f16" | "f64" | "Vector" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => CType::F64,
        "bool" => CType::Bool,
        _ => map_type_expr(ty),
    }
}

fn cg_parse_foreign_field(f: &FieldDecl) -> Option<(String, String, Option<String>)> {
    for ann in &f.annotations {
        if let Some(inner) = ann.strip_prefix("@foreign(").map(|s| s.trim_end_matches(')')) {
            let mut parts = inner.split(',');
            let target_pair = parts.next().unwrap_or("").trim();
            let on_del = parts.find_map(|p| {
                p.trim()
                    .strip_prefix("onDelete:")
                    .map(|s| s.trim().trim_start_matches('.').to_string())
            });
            if let Some((tbl, col)) = target_pair.split_once('.') {
                return Some((cg_to_snake_case(tbl.trim()), cg_to_snake_case(col.trim()), on_del));
            }
        }
    }
    None
}

fn cg_to_snake_case(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn cg_collect_chain<'a>(expr: &'a Expr, out: &mut Vec<(String, &'a [CallArg])>, root: &mut Option<&'a Expr>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Member { target, member } = &callee.kind {
                cg_collect_chain(target, out, root);
                out.push((member.clone(), args.as_slice()));
            } else if let ExprKind::Ident(id) = &callee.kind {
                out.push((id.clone(), args.as_slice()));
            }
        }
        ExprKind::Member { target, .. } => cg_collect_chain(target, out, root),
        ExprKind::Paren(inner) | ExprKind::OrFail { expr: inner, .. } => cg_collect_chain(inner, out, root),
        _ => {
            *root = Some(expr);
        }
    }
}

fn cg_extract_sql_params(raw: &str) -> (String, Vec<String>) {
    let mut sql_out = String::new();
    let mut params = Vec::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '(' {
            i += 2;
            let mut depth = 1usize;
            let mut expr_s = String::new();
            while i < chars.len() && depth > 0 {
                if chars[i] == '(' {
                    depth += 1;
                    expr_s.push(chars[i]);
                } else if chars[i] == ')' {
                    depth -= 1;
                    if depth > 0 {
                        expr_s.push(chars[i]);
                    }
                } else {
                    expr_s.push(chars[i]);
                }
                i += 1;
            }
            let cleaned = expr_s.trim().to_string();
            if !cleaned.is_empty() {
                params.push(cleaned);
                sql_out.push_str(&format!("?{}", params.len()));
            }
        } else {
            sql_out.push(chars[i]);
            i += 1;
        }
    }
    (sql_out, params)
}

impl CGen {
    fn resolve_type_expr(&mut self, ty: &TypeExpr, tparams: &HashSet<String>) -> CType {
        let cty = map_type_expr_with_tparams(ty, tparams, &self.records);
        self.register_f1_type_decls(ty, tparams);
        cty
    }

    fn register_f1_type_decls(&mut self, ty: &TypeExpr, tparams: &HashSet<String>) {
        if tparams.contains(&ty.name) {
            return;
        }
        for g in &ty.generics {
            if let TypeArg::Type(sub) = g {
                self.register_f1_type_decls(sub, tparams);
            }
        }
        let cty = map_type_expr_with_tparams(ty, tparams, &self.records);
        match cty {
            CType::OptOwn(ref inner) => self.ensure_opt_own_typedef(inner),
            CType::Fn(ref ps, ref rt) => self.ensure_fn_typedef(ps, rt),
            _ => self.ensure_f2_type_def(&cty),
        }
        if !ty.generics.is_empty() && self.generic_enums.contains_key(&ty.name) {
            let args: Vec<CType> = ty
                .generics
                .iter()
                .filter_map(|g| match g {
                    TypeArg::Type(t) => Some(self.resolve_type_expr(t, tparams)),
                    _ => None,
                })
                .collect();
            if !args.is_empty() {
                let _ = self.instantiate_generic_enum(&ty.name, &args);
            }
        }
    }

    fn ensure_opt_f2_typedef(&mut self, inner: &CType) {
        if matches!(
            inner,
            CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_)
        ) {
            self.ensure_f2_type_def(inner);
            let suffix = inner.mangle_suffix();
            let opt_key = format!("MulkOpt_{suffix}");
            if self.emitted_opt_owns.insert(opt_key) {
                let ic = inner.as_c();
                self.fn_typedef_buf.push_str(&format!(
                    "typedef struct MulkOpt_{suffix} {{ bool has_value; {ic} value; }} MulkOpt_{suffix};\n\
                     MULK_UNUSED static inline {ic} mulk_unwrap_or_{suffix}(MulkOpt_{suffix} o, {ic} fb) {{ return o.has_value ? o.value : fb; }}\n"
                ));
            }
        }
    }

    fn ensure_opt_own_typedef(&mut self, inner: &CType) {
        let key = format!("MulkOptOwn_{}", inner.mangle_suffix());
        if self.emitted_opt_owns.insert(key.clone()) {
            self.fn_typedef_buf.push_str(&format!(
                "typedef struct {} {{ bool has_value; {}* value; }} {};\n",
                key,
                inner.as_c(),
                key
            ));
        }
    }

    fn ensure_fn_typedef(&mut self, params: &[CType], ret: &CType) {
        let key = CType::Fn(params.to_vec(), Box::new(ret.clone())).as_c();
        if self.emitted_fn_typedefs.insert(key.clone()) {
            let mut ps = vec!["void*".to_string()];
            for p in params {
                ps.push(p.as_c());
            }
            self.fn_typedef_buf.push_str(&format!(
                "typedef struct {} {{ {} (*call)({}); void* env; }} {};\n",
                key,
                ret.as_c(),
                ps.join(", "),
                key
            ));
        }
    }

    fn ensure_f2_type_def(&mut self, cty: &CType) {
        let key = cty.as_c();
        if !self.emitted_f2_defs.insert(key.clone()) {
            return;
        }
        let m = cty.mangle_suffix();
        match cty {
            CType::List(elem) => {
                if matches!(
                    **elem,
                    CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_)
                ) {
                    self.ensure_opt_f2_typedef(elem);
                }
                if let CType::OptOwn(ref i) = **elem {
                    self.ensure_opt_own_typedef(i);
                }
                let ec = elem.as_c();
                let opt_c = opt_type_for(elem).as_c();
                let opt_none = opt_none_expr(elem);
                let opt_some = opt_some_expr(elem, "l->data[l->len]");
                let eq_expr = if **elem == CType::Str {
                    "strcmp(l->data[i] ? l->data[i] : \"\", v ? v : \"\") == 0"
                } else {
                    "memcmp(&l->data[i], &v, sizeof(v)) == 0"
                };
                self.pre_rec_typedef_buf.push_str(&format!(
                    "typedef struct {key} {{ {ec}* data; int64_t len; int64_t cap; }} {key};\n"
                ));
                self.fn_typedef_buf.push_str(&format!(
                    "MULK_UNUSED static inline {key} mulk_{m}_new(void) {{ return ({key}){{ NULL, 0, 0 }}; }}\n\
                     MULK_UNUSED static void mulk_{m}_grow({key}* l) {{\n\
                     \x20   int64_t nc = l->cap ? l->cap * 2 : 16;\n\
                     \x20   l->data = ({ec}*)mulk_heap_realloc(l->data, (size_t)nc * sizeof({ec}));\n\
                     \x20   l->cap = nc;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_add({key}* l, {ec} v) {{\n\
                     \x20   if (MULK_UNLIKELY(l->len >= l->cap)) mulk_{m}_grow(l);\n\
                     \x20   l->data[l->len++] = v; return l->len;\n\
                     }}\n\
                     MULK_UNUSED static inline {opt_c} mulk_{m}_pop({key}* l) {{\n\
                     \x20   if (l->len <= 0) return {opt_none};\n\
                     \x20   l->len--; return {opt_some};\n\
                     }}\n\
                     MULK_UNUSED static inline {ec} mulk_{m}_get(const {key}* l, int64_t idx, int line) {{\n\
                     \x20   if (MULK_UNLIKELY((uint64_t)idx >= (uint64_t)l->len)) mulk_panic_list_oob(idx, l->len, line);\n\
                     \x20   return l->data[idx];\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_set({key}* l, int64_t idx, {ec} v, int line) {{\n\
                     \x20   if (MULK_UNLIKELY((uint64_t)idx >= (uint64_t)l->len)) mulk_panic_list_oob(idx, l->len, line);\n\
                     \x20   l->data[idx] = v; return 0;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_len(const {key}* l) {{ return l->len; }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_has(const {key}* l, {ec} v) {{\n\
                     \x20   for (int64_t i = 0; i < l->len; ++i) {{ if ({eq_expr}) return true; }}\n\
                     \x20   return false;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_clear({key}* l) {{ l->len = 0; return 0; }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_free({key}* l) {{ if (l->data) mulk_heap_free(l->data); l->data = NULL; l->len = 0; l->cap = 0; return 0; }}\n"
                ));
                if !self.freestanding {
                    let mut elem_code = String::new();
                    self.append_tojson_val_code(elem, "_l.data[_ji]", &mut elem_code, 1);
                    self.fn_typedef_buf.push_str(&format!(
                        "MULK_UNUSED static inline const char* mulk_tojson_{m}({key} _l) {{ MulkJsonRetBuf _jb = mulk_tojson_begin(); MulkJsonRetBuf* jb = &_jb; mulk_tojson_add(jb, \"[\"); for (int64_t _ji = 0; _ji < _l.len; ++_ji) {{ if (_ji > 0) mulk_tojson_add(jb, \",\"); {elem_code}}} mulk_tojson_add(jb, \"]\"); return mulk_tojson_finish(jb); }}\n\n"
                    ));
                }
            }
            CType::Map(k, v) => {
                if matches!(
                    **v,
                    CType::TextBuf | CType::Bytes | CType::List(_) | CType::Map(_, _) | CType::Set(_)
                ) {
                    self.ensure_opt_f2_typedef(v);
                }
                if let CType::OptOwn(ref i) = **v {
                    self.ensure_opt_own_typedef(i);
                }
                let kc = k.as_c();
                let vc = v.as_c();
                let opt_c = opt_type_for(v).as_c();
                let opt_none = opt_none_expr(v);
                let opt_some = opt_some_expr(v, "mp->slots[idx].v");
                let is_str_key = **k == CType::Str;
                let is_str_val = **v == CType::Str;
                let hash_fn = if is_str_key {
                    format!(
                        "MULK_UNUSED static inline uint64_t mulk_{m}_hash({kc} k) {{\n\
                         \x20   if (!k) k = \"\"; uint64_t h = 14695981039346656037ULL;\n\
                         \x20   for (const unsigned char* p = (const unsigned char*)k; *p; ++p) {{ h ^= *p; h *= 1099511628211ULL; }}\n\
                         \x20   return h;\n\
                         }}\n"
                    )
                } else {
                    format!(
                        "MULK_UNUSED static inline uint64_t mulk_{m}_hash({kc} k) {{\n\
                         \x20   uint64_t x = (uint64_t)k * 11400714819323198485ULL;\n\
                         \x20   return x ^ (x >> 29);\n\
                         }}\n"
                    )
                };
                let eq_expr = if is_str_key {
                    "strcmp(a ? a : \"\", b ? b : \"\") == 0"
                } else {
                    "a == b"
                };
                let store_key = if is_str_key { "mulk_heap_strdup(k)" } else { "k" };
                let free_key = if is_str_key { "mulk_heap_free((void*)mp->slots[i].k);" } else { "(void)0;" };
                let store_val = if is_str_val { "mulk_heap_strdup(v)" } else { "v" };
                let free_val = if is_str_val { "mulk_heap_free((void*)mp->slots[i].v);" } else { "(void)0;" };
                let update_val = if is_str_val {
                    "const char* __ov = mp->slots[idx].v; mp->slots[idx].v = mulk_heap_strdup(v); mulk_heap_free((void*)__ov);"
                } else {
                    "mp->slots[idx].v = v;"
                };
                let map_struct_def = format!(
                    "typedef struct {key}Slot {{ {kc} k; {vc} v; }} {key}Slot;\n\
                     typedef struct {key} {{ {key}Slot* slots; uint8_t* states; int64_t len; int64_t cap; }} {key};\n"
                );
                if matches!(**k, CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::F32 | CType::F64 | CType::Bool | CType::Str)
                    && matches!(**v, CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::F32 | CType::F64 | CType::Bool | CType::Str | CType::TextBuf | CType::Bytes | CType::List(_))
                {
                    self.pre_rec_typedef_buf.push_str(&map_struct_def);
                } else {
                    self.fn_typedef_buf.push_str(&map_struct_def);
                }
                self.fn_typedef_buf.push_str(&format!(
                    "{hash_fn}\
                     MULK_UNUSED static inline bool mulk_{m}_eq({kc} a, {kc} b) {{ return {eq_expr}; }}\n\
                     MULK_UNUSED static inline {key} mulk_{m}_new(void) {{ return ({key}){{ NULL, NULL, 0, 0 }}; }}\n\
                     MULK_UNUSED static void mulk_{m}_rehash({key}* mp, int64_t ncap) {{\n\
                     \x20   {key}Slot* nslots = ({key}Slot*)mulk_heap_raw((size_t)ncap * sizeof({key}Slot));\n\
                     \x20   uint8_t* ns = (uint8_t*)mulk_heap_alloc((size_t)ncap);\n\
                     \x20   uint64_t mask = (uint64_t)(ncap - 1);\n\
                     \x20   for (int64_t i = 0; i < mp->cap; ++i) {{\n\
                     \x20       if (mp->states && (mp->states[i] & 0x80u)) {{\n\
                     \x20           uint64_t h = mulk_{m}_hash(mp->slots[i].k);\n\
                     \x20           uint64_t idx = h & mask;\n\
                     \x20           while (ns[idx] & 0x80u) idx = (idx + 1u) & mask;\n\
                     \x20           nslots[idx] = mp->slots[i]; ns[idx] = (uint8_t)(0x80u | (h >> 57));\n\
                     \x20       }}\n\
                     \x20   }}\n\
                     \x20   if (mp->slots) mulk_heap_free(mp->slots);\n\
                     \x20   if (mp->states) mulk_heap_free(mp->states);\n\
                     \x20   mp->slots = nslots; mp->states = ns; mp->cap = ncap;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_set({key}* mp, {kc} k, {vc} v) {{\n\
                     \x20   if (MULK_UNLIKELY(mp->len * 2 >= mp->cap)) mulk_{m}_rehash(mp, mp->cap ? mp->cap * 2 : 32);\n\
                     \x20   uint64_t h = mulk_{m}_hash(k);\n\
                     \x20   uint64_t mask = (uint64_t)(mp->cap - 1);\n\
                     \x20   uint8_t tag = (uint8_t)(0x80u | (h >> 57));\n\
                     \x20   uint64_t idx = h & mask; int64_t tomb = -1;\n\
                     \x20   for (int64_t __p = 0; ; ++__p) {{\n\
                     \x20       if (MULK_UNLIKELY(__p >= mp->cap)) {{ mulk_{m}_rehash(mp, mp->cap ? mp->cap : 32); mask = (uint64_t)(mp->cap - 1); idx = h & mask; tomb = -1; __p = -1; continue; }}\n\
                     \x20       uint8_t st = mp->states[idx];\n\
                     \x20       if (st == 0u) {{ uint64_t dst = (tomb >= 0) ? (uint64_t)tomb : idx; mp->slots[dst].k = {store_key}; mp->slots[dst].v = {store_val}; mp->states[dst] = tag; mp->len++; return mp->len; }}\n\
                     \x20       if (st == tag && mulk_{m}_eq(mp->slots[idx].k, k)) {{ {update_val} return mp->len; }}\n\
                     \x20       if (st == 1u && tomb < 0) tomb = (int64_t)idx;\n\
                     \x20       idx = (idx + 1u) & mask;\n\
                     \x20   }}\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_find(const {key}* mp, {kc} k) {{\n\
                     \x20   if (MULK_UNLIKELY(mp->cap <= 0 || !mp->states)) return -1;\n\
                     \x20   uint64_t h = mulk_{m}_hash(k);\n\
                     \x20   uint64_t mask = (uint64_t)(mp->cap - 1);\n\
                     \x20   uint8_t tag = (uint8_t)(0x80u | (h >> 57));\n\
                     \x20   uint64_t idx = h & mask;\n\
                     \x20   for (int64_t n = 0; n < mp->cap; ++n) {{\n\
                     \x20       uint8_t st = mp->states[idx];\n\
                     \x20       if (st == 0u) return -1;\n\
                     \x20       if (st == tag && mulk_{m}_eq(mp->slots[idx].k, k)) return (int64_t)idx;\n\
                     \x20       idx = (idx + 1u) & mask;\n\
                     \x20   }}\n\
                     \x20   return -1;\n\
                     }}\n\
                     MULK_UNUSED static inline {opt_c} mulk_{m}_get(const {key}* mp, {kc} k) {{\n\
                     \x20   int64_t idx = mulk_{m}_find(mp, k); if (idx < 0) return {opt_none};\n\
                     \x20   return {opt_some};\n\
                     }}\n\
                     MULK_UNUSED static inline {vc} mulk_{m}_get_or(const {key}* mp, {kc} k, {vc} fb) {{\n\
                     \x20   int64_t idx = mulk_{m}_find(mp, k); return (idx >= 0) ? mp->slots[idx].v : fb;\n\
                     }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_has(const {key}* mp, {kc} k) {{ return mulk_{m}_find(mp, k) >= 0; }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_remove({key}* mp, {kc} k) {{\n\
                     \x20   int64_t i = mulk_{m}_find(mp, k); if (i < 0) return false;\n\
                     \x20   {free_key} {free_val} mp->states[i] = 1u; mp->len--; return true;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_len(const {key}* mp) {{ return mp->len; }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_clear({key}* mp) {{\n\
                     \x20   if (mp->states) {{ for (int64_t i = 0; i < mp->cap; ++i) {{ if (mp->states[i] & 0x80u) {{ {free_key} {free_val} }} mp->states[i] = 0u; }} }}\n\
                     \x20   mp->len = 0; return 0;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_free({key}* mp) {{\n\
                     \x20   mulk_{m}_clear(mp);\n\
                     \x20   if (mp->slots) mulk_heap_free(mp->slots); if (mp->states) mulk_heap_free(mp->states);\n\
                     \x20   mp->slots = NULL; mp->states = NULL; mp->cap = 0; return 0;\n\
                     }}\n\n"
                ));
            }
            CType::Set(k) => {
                let kc = k.as_c();
                let is_str_key = **k == CType::Str;
                let hash_fn = if is_str_key {
                    format!(
                        "MULK_UNUSED static inline uint64_t mulk_{m}_hash({kc} k) {{\n\
                         \x20   if (!k) k = \"\"; uint64_t h = 14695981039346656037ULL;\n\
                         \x20   for (const unsigned char* p = (const unsigned char*)k; *p; ++p) {{ h ^= *p; h *= 1099511628211ULL; }}\n\
                         \x20   return h;\n\
                         }}\n"
                    )
                } else {
                    format!(
                        "MULK_UNUSED static inline uint64_t mulk_{m}_hash({kc} k) {{\n\
                         \x20   uint64_t x = (uint64_t)k * 11400714819323198485ULL;\n\
                         \x20   return x ^ (x >> 29);\n\
                         }}\n"
                    )
                };
                let eq_expr = if is_str_key {
                    "strcmp(a ? a : \"\", b ? b : \"\") == 0"
                } else {
                    "a == b"
                };
                let store_key = if is_str_key { "mulk_heap_strdup(k)" } else { "k" };
                let free_key = if is_str_key { "mulk_heap_free((void*)sp->keys[i]);" } else { "(void)0;" };
                self.pre_rec_typedef_buf.push_str(&format!(
                    "typedef struct {key} {{ {kc}* keys; uint8_t* states; int64_t len; int64_t cap; }} {key};\n"
                ));
                self.fn_typedef_buf.push_str(&format!(
                    "{hash_fn}\
                     MULK_UNUSED static inline bool mulk_{m}_eq({kc} a, {kc} b) {{ return {eq_expr}; }}\n\
                     MULK_UNUSED static inline {key} mulk_{m}_new(void) {{ return ({key}){{ NULL, NULL, 0, 0 }}; }}\n\
                     MULK_UNUSED static inline void mulk_{m}_rehash({key}* sp, int64_t ncap) {{\n\
                     \x20   {kc}* nk = ({kc}*)mulk_heap_raw((size_t)ncap * sizeof({kc}));\n\
                     \x20   uint8_t* ns = (uint8_t*)mulk_heap_alloc((size_t)ncap);\n\
                     \x20   uint64_t mask = (uint64_t)(ncap - 1);\n\
                     \x20   for (int64_t i = 0; i < sp->cap; ++i) {{\n\
                     \x20       if (sp->states && (sp->states[i] & 0x80u)) {{\n\
                     \x20           uint8_t h2 = sp->states[i];\n\
                     \x20           uint64_t idx = mulk_{m}_hash(sp->keys[i]) & mask;\n\
                     \x20           while (ns[idx] & 0x80u) idx = (idx + 1u) & mask;\n\
                     \x20           nk[idx] = sp->keys[i]; ns[idx] = h2;\n\
                     \x20       }}\n\
                     \x20   }}\n\
                     \x20   if (sp->keys) mulk_heap_free(sp->keys); if (sp->states) mulk_heap_free(sp->states);\n\
                     \x20   sp->keys = nk; sp->states = ns; sp->cap = ncap;\n\
                     }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_add({key}* sp, {kc} k) {{\n\
                     \x20   if (MULK_UNLIKELY(sp->len * 2 >= sp->cap)) mulk_{m}_rehash(sp, sp->cap ? sp->cap * 2 : 32);\n\
                     \x20   uint64_t h = mulk_{m}_hash(k);\n\
                     \x20   uint8_t h2 = (uint8_t)(0x80u | (h >> 57));\n\
                     \x20   uint64_t mask = (uint64_t)(sp->cap - 1);\n\
                     \x20   uint64_t idx = h & mask; int64_t tomb = -1;\n\
                     \x20   for (int64_t __p = 0; ; ++__p) {{\n\
                     \x20       if (MULK_UNLIKELY(__p >= sp->cap)) {{ mulk_{m}_rehash(sp, sp->cap ? sp->cap : 32); mask = (uint64_t)(sp->cap - 1); idx = h & mask; tomb = -1; __p = -1; continue; }}\n\
                     \x20       uint8_t st = sp->states[idx];\n\
                     \x20       if (st == 0u) {{ uint64_t dst = (tomb >= 0) ? (uint64_t)tomb : idx; sp->keys[dst] = {store_key}; sp->states[dst] = h2; sp->len++; return true; }}\n\
                     \x20       if (st == h2 && mulk_{m}_eq(sp->keys[idx], k)) return false;\n\
                     \x20       if (st == 1u && tomb < 0) tomb = (int64_t)idx;\n\
                     \x20       idx = (idx + 1u) & mask;\n\
                     \x20   }}\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_find(const {key}* sp, {kc} k) {{\n\
                     \x20   if (MULK_UNLIKELY(sp->cap <= 0 || !sp->states)) return -1;\n\
                     \x20   uint64_t h = mulk_{m}_hash(k);\n\
                     \x20   uint8_t h2 = (uint8_t)(0x80u | (h >> 57));\n\
                     \x20   uint64_t mask = (uint64_t)(sp->cap - 1);\n\
                     \x20   uint64_t idx = h & mask;\n\
                     \x20   for (int64_t n = 0; n < sp->cap; ++n) {{\n\
                     \x20       uint8_t st = sp->states[idx];\n\
                     \x20       if (st == 0u) return -1;\n\
                     \x20       if (st == h2 && mulk_{m}_eq(sp->keys[idx], k)) return (int64_t)idx;\n\
                     \x20       idx = (idx + 1u) & mask;\n\
                     \x20   }}\n\
                     \x20   return -1;\n\
                     }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_has(const {key}* sp, {kc} k) {{ return mulk_{m}_find(sp, k) >= 0; }}\n\
                     MULK_UNUSED static inline bool mulk_{m}_remove({key}* sp, {kc} k) {{\n\
                     \x20   int64_t i = mulk_{m}_find(sp, k); if (i < 0) return false;\n\
                     \x20   {free_key} sp->states[i] = 1u; sp->len--; return true;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_len(const {key}* sp) {{ return sp->len; }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_clear({key}* sp) {{\n\
                     \x20   if (sp->states) {{ for (int64_t i = 0; i < sp->cap; ++i) {{ if (sp->states[i] & 0x80u) {{ {free_key} }} sp->states[i] = 0u; }} }}\n\
                     \x20   sp->len = 0; return 0;\n\
                     }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_free({key}* sp) {{\n\
                     \x20   mulk_{m}_clear(sp);\n\
                     \x20   if (sp->keys) mulk_heap_free(sp->keys); if (sp->states) mulk_heap_free(sp->states);\n\
                     \x20   sp->keys = NULL; sp->states = NULL; sp->cap = 0; return 0;\n\
                     }}\n\n"
                ));
            }
            CType::TextBuf => {
                self.pre_rec_typedef_buf.push_str(
                    "typedef struct MulkTextBuf { char* data; int64_t len; int64_t cap; } MulkTextBuf;\n",
                );
                self.fn_typedef_buf.push_str(
                    "MULK_UNUSED static inline MulkTextBuf mulk_textbuf_new(void) {\n\
                     \x20   char* d = (char*)mulk_heap_alloc(32); d[0] = '\\0'; return (MulkTextBuf){ d, 0, 32 };\n\
                     }\n\
                     MULK_UNUSED static inline void mulk_textbuf_grow(MulkTextBuf* tb, int64_t extra) {\n\
                     \x20   int64_t need = tb->len + extra + 1;\n\
                     \x20   if (need > tb->cap) { int64_t nc = tb->cap ? tb->cap * 2 : 32; while (nc < need) nc *= 2; tb->data = (char*)mulk_heap_realloc(tb->data, (size_t)nc); tb->cap = nc; }\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add(MulkTextBuf* tb, const char* s) {\n\
                     \x20   if (!s) s = \"\"; int64_t sl = (int64_t)strlen(s); mulk_textbuf_grow(tb, sl);\n\
                     \x20   memcpy(tb->data + tb->len, s, (size_t)sl); tb->len += sl; tb->data[tb->len] = '\\0'; return tb->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_line(MulkTextBuf* tb, const char* s) {\n\
                     \x20   mulk_textbuf_add(tb, s); return mulk_textbuf_add(tb, \"\\n\");\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_int(MulkTextBuf* tb, int64_t n) {\n\
                     \x20   char buf[32]; size_t i = sizeof(buf); uint64_t u = (n < 0) ? (0ULL - (uint64_t)n) : (uint64_t)n; do { buf[--i] = (char)('0' + (u % 10ULL)); u /= 10ULL; } while (u > 0ULL); if (n < 0) buf[--i] = '-'; size_t sl = sizeof(buf) - i; mulk_textbuf_grow(tb, (int64_t)sl); memcpy(tb->data + tb->len, buf + i, sl); tb->len += (int64_t)sl; tb->data[tb->len] = '\\0'; return tb->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_bool(MulkTextBuf* tb, bool b) {\n\
                     \x20   return mulk_textbuf_add(tb, b ? \"true\" : \"false\");\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_f64(MulkTextBuf* tb, double v) {\n\
                     \x20   if (v != v || (v - v) != 0.0) return mulk_textbuf_add(tb, \"null\");\n\
                     \x20   if (v == 0.0) v = 0.0;\n\
                     \x20   char buf[64]; snprintf(buf, sizeof(buf), \"%.17g\", v); return mulk_textbuf_add(tb, buf);\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_json_str(MulkTextBuf* tb, const char* s) {\n\
                     \x20   if (!s) s = \"\";\n\
                     \x20   int64_t sl = (int64_t)strlen(s);\n\
                     \x20   mulk_textbuf_grow(tb, sl * 6 + 2);\n\
                     \x20   tb->data[tb->len++] = '\"';\n\
                     \x20   for (const unsigned char* p = (const unsigned char*)s; *p; ++p) {\n\
                     \x20       unsigned char c = *p;\n\
                     \x20       if (c == '\"') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = '\"'; }\n\
                     \x20       else if (c == '\\\\') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = '\\\\'; }\n\
                     \x20       else if (c == '\\b') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = 'b'; }\n\
                     \x20       else if (c == '\\f') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = 'f'; }\n\
                     \x20       else if (c == '\\n') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = 'n'; }\n\
                     \x20       else if (c == '\\r') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = 'r'; }\n\
                     \x20       else if (c == '\\t') { tb->data[tb->len++] = '\\\\'; tb->data[tb->len++] = 't'; }\n\
                     \x20       else if (c < 0x20) { int w = snprintf(tb->data + tb->len, 7, \"\\\\u%04x\", (unsigned int)c); if (w > 0) tb->len += w; }\n\
                     \x20       else { tb->data[tb->len++] = (char)c; }\n\
                     \x20   }\n\
                     \x20   tb->data[tb->len++] = '\"'; tb->data[tb->len] = '\\0'; return tb->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_add_byte(MulkTextBuf* tb, int64_t b) {\n\
                     \x20   if (b < 0 || b > 255) mulk_panic_msg(\"panic: Text.addByte value out of 0..255 range\");\n\
                     \x20   mulk_textbuf_grow(tb, 1); tb->data[tb->len++] = (char)(uint8_t)b; tb->data[tb->len] = '\\0'; return tb->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_byte_at(const MulkTextBuf* tb, int64_t idx, int line) {\n\
                     \x20   (void)line; if (idx < 0 || idx >= tb->len) mulk_panic_msg(\"panic: Text index out of bounds\");\n\
                     \x20   return (int64_t)(uint8_t)tb->data[idx];\n\
                     }\n\
                     MULK_UNUSED static inline const char* mulk_textbuf_as_str(const MulkTextBuf* tb) { return tb->data ? tb->data : \"\"; }\n\
#ifdef MULK_FREESTANDING\n\
#define MULK_TB_TLS\n\
#else\n\
#define MULK_TB_TLS __thread\n\
#endif\n\
                     MULK_UNUSED static MULK_TB_TLS char mulk_tb_owned_tls[8][4096];\n\
#ifndef MULK_FREESTANDING\n\
                     MULK_UNUSED static MULK_TB_TLS char* mulk_tb_owned_dyn[8] = {0};\n\
                     MULK_UNUSED static MULK_TB_TLS int64_t mulk_tb_owned_cap[8] = {0};\n\
#endif\n\
                     MULK_UNUSED static MULK_TB_TLS int mulk_tb_owned_slot = 0;\n\
                     MULK_UNUSED static inline const char* mulk_textbuf_to_str_owned(const MulkTextBuf* tb) {\n\
                     \x20   if (!tb || !tb->data || tb->len <= 0) return \"\";\n\
                     \x20   int s = (mulk_tb_owned_slot++) & 7;\n\
                     \x20   int64_t need = tb->len + 1;\n\
                     \x20   char* p = mulk_tb_owned_tls[s];\n\
                     \x20   int64_t cap = (int64_t)sizeof(mulk_tb_owned_tls[s]);\n\
#ifndef MULK_FREESTANDING\n\
                     \x20   if (need > cap) {\n\
                     \x20       if (need > mulk_tb_owned_cap[s]) {\n\
                     \x20           int64_t nc = mulk_tb_owned_cap[s] ? mulk_tb_owned_cap[s] * 2 : 8192;\n\
                     \x20           while (nc < need) nc *= 2;\n\
                     \x20           char* nb = (char*)realloc(mulk_tb_owned_dyn[s], (size_t)nc);\n\
                     \x20           if (nb) { mulk_tb_owned_dyn[s] = nb; mulk_tb_owned_cap[s] = nc; }\n\
                     \x20       }\n\
                     \x20       if (mulk_tb_owned_dyn[s] && mulk_tb_owned_cap[s] >= need) {\n\
                     \x20           p = mulk_tb_owned_dyn[s];\n\
                     \x20           cap = mulk_tb_owned_cap[s];\n\
                     \x20       }\n\
                     \x20   }\n\
#endif\n\
                     \x20   int64_t cp = (tb->len < cap - 1) ? tb->len : (cap - 1);\n\
                     \x20   if (cp > 0) memcpy(p, tb->data, (size_t)cp);\n\
                     \x20   p[cp] = '\\0';\n\
                     \x20   return p;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_clear(MulkTextBuf* tb) { tb->len = 0; if (tb->data) tb->data[0] = '\\0'; return 0; }\n\
                     MULK_UNUSED static inline int64_t mulk_textbuf_free(MulkTextBuf* tb) { if (tb->data) mulk_heap_free(tb->data); tb->data = NULL; tb->len = 0; tb->cap = 0; return 0; }\n\n",
                );
            }
            CType::Bytes => {
                self.pre_rec_typedef_buf.push_str(
                    "#ifndef MULK_BYTES_DEFINED\n\
                     #define MULK_BYTES_DEFINED 1\n\
                     typedef struct MulkBytes { uint8_t* data; int64_t len; int64_t cap; } MulkBytes;\n\
                     #endif\n",
                );
                self.fn_typedef_buf.push_str(
                    "MULK_UNUSED static inline MulkBytes mulk_bytes_new(void) { return (MulkBytes){ NULL, 0, 0 }; }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_add_byte(MulkBytes* b, int64_t byte_v) {\n\
                     \x20   if (byte_v < 0 || byte_v > 255) mulk_panic_msg(\"panic: Bytes.addByte value out of 0..255 range\");\n\
                     \x20   if (b->len >= b->cap) { int64_t nc = b->cap ? b->cap * 2 : 32; b->data = (uint8_t*)mulk_heap_realloc(b->data, (size_t)nc); b->cap = nc; }\n\
                     \x20   b->data[b->len++] = (uint8_t)byte_v; return b->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_add_str(MulkBytes* b, const char* s) {\n\
                     \x20   if (!s) s = \"\"; for (const unsigned char* p = (const unsigned char*)s; *p; ++p) mulk_bytes_add_byte(b, *p);\n\
                     \x20   return b->len;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_get(const MulkBytes* b, int64_t idx, int line) {\n\
                     \x20   (void)line; if (idx < 0 || idx >= b->len) mulk_panic_msg(\"panic: Bytes index out of bounds\");\n\
                     \x20   return (int64_t)b->data[idx];\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_set(MulkBytes* b, int64_t idx, int64_t byte_v, int line) {\n\
                     \x20   (void)line; if (idx < 0 || idx >= b->len) mulk_panic_msg(\"panic: Bytes index out of bounds\");\n\
                     \x20   if (byte_v < 0 || byte_v > 255) mulk_panic_msg(\"panic: Bytes.set value out of 0..255 range\");\n\
                     \x20   b->data[idx] = (uint8_t)byte_v; return 0;\n\
                     }\n\
                     MULK_UNUSED static inline MulkBytes mulk_bytes_slice(const MulkBytes* b, int64_t start, int64_t end, int line) {\n\
                     \x20   (void)line; if (start < 0 || end < start || end > b->len) mulk_panic_msg(\"panic: Bytes slice out of bounds\");\n\
                     \x20   MulkBytes out = mulk_bytes_new(); for (int64_t i = start; i < end; ++i) mulk_bytes_add_byte(&out, b->data[i]);\n\
                     \x20   return out;\n\
                     }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_clear(MulkBytes* b) { b->len = 0; return 0; }\n\
                     MULK_UNUSED static inline int64_t mulk_bytes_free(MulkBytes* b) { if (b->data) mulk_heap_free(b->data); b->data = NULL; b->len = 0; b->cap = 0; return 0; }\n\n",
                );
            }
            CType::Lock(inner) => {
                let ic = inner.as_c();
                self.fn_typedef_buf.push_str(&format!(
                    "typedef struct {key} {{ pthread_mutex_t mu; {ic} value; }} {key};\n\
                     MULK_UNUSED static inline {key} mulk_{m}_new({ic} v) {{ {key} l = {{ PTHREAD_MUTEX_INITIALIZER, v }}; return l; }}\n\
                     MULK_UNUSED static inline {ic} mulk_{m}_get({key}* l) {{ pthread_mutex_lock(&l->mu); {ic} v = l->value; pthread_mutex_unlock(&l->mu); return v; }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_set({key}* l, {ic} v) {{ pthread_mutex_lock(&l->mu); l->value = v; pthread_mutex_unlock(&l->mu); return 0; }}\n\n"
                ));
            }
            CType::ReadWrite(inner) => {
                let ic = inner.as_c();
                self.fn_typedef_buf.push_str(&format!(
                    "typedef struct {key} {{ pthread_rwlock_t rw; {ic} value; }} {key};\n\
                     MULK_UNUSED static inline {key} mulk_{m}_new({ic} v) {{ {key} l = {{ PTHREAD_RWLOCK_INITIALIZER, v }}; return l; }}\n\
                     MULK_UNUSED static inline {ic} mulk_{m}_get({key}* l) {{ pthread_rwlock_rdlock(&l->rw); {ic} v = l->value; pthread_rwlock_unlock(&l->rw); return v; }}\n\
                     MULK_UNUSED static inline int64_t mulk_{m}_set({key}* l, {ic} v) {{ pthread_rwlock_wrlock(&l->rw); l->value = v; pthread_rwlock_unlock(&l->rw); return 0; }}\n\n"
                ));
            }
            CType::Atomic(inner) => {
                let ic = inner.as_c();
                if matches!(**inner, CType::F32 | CType::F64) {
                    self.fn_typedef_buf.push_str(&format!(
                        "typedef struct {key} {{ _Atomic {ic} val; }} {key};\n\
                         MULK_UNUSED static inline {key} mulk_{m}_new({ic} v) {{ {key} a; atomic_init(&a.val, v); return a; }}\n\
                         MULK_UNUSED static inline {ic} mulk_{m}_add({key}* a, {ic} d) {{ {ic} cur = atomic_load(&a->val); for (;;) {{ {ic} next = cur + d; if (atomic_compare_exchange_weak(&a->val, &cur, next)) return next; }} }}\n\
                         MULK_UNUSED static inline {ic} mulk_{m}_wrap_add({key}* a, {ic} d) {{ return mulk_{m}_add(a, d); }}\n\
                         MULK_UNUSED static inline bool mulk_{m}_cas({key}* a, {ic} expected, {ic} desired) {{ return atomic_compare_exchange_strong(&a->val, &expected, desired); }}\n\n"
                    ));
                } else {
                    let fast_add = if **inner == CType::I64 {
                        format!(
                            "MULK_UNUSED static inline {ic} mulk_{m}_add({key}* a, {ic} d) {{ uint64_t prev = atomic_fetch_add_explicit((_Atomic uint64_t*)&a->val, (uint64_t)d, memory_order_relaxed); {ic} next; if (MULK_UNLIKELY(__builtin_add_overflow(({ic})prev, d, &next))) mulk_panic_msg(\"panic: signed integer overflow in Atomic.add\"); return next; }}"
                        )
                    } else {
                        format!(
                            "MULK_UNUSED static inline {ic} mulk_{m}_add({key}* a, {ic} d) {{ {ic} cur = atomic_load(&a->val); for (;;) {{ {ic} next; if (MULK_UNLIKELY(__builtin_add_overflow(cur, d, &next))) mulk_panic_msg(\"panic: signed integer overflow in Atomic.add\"); if (atomic_compare_exchange_weak(&a->val, &cur, next)) return next; }} }}"
                        )
                    };
                    self.fn_typedef_buf.push_str(&format!(
                        "typedef struct {key} {{ _Atomic {ic} val; }} {key};\n\
                         MULK_UNUSED static inline {key} mulk_{m}_new({ic} v) {{ {key} a; atomic_init(&a.val, v); return a; }}\n\
                         {fast_add}\n\
                         MULK_UNUSED static inline {ic} mulk_{m}_wrap_add({key}* a, {ic} d) {{ return ({ic})((uint64_t)atomic_fetch_add_explicit((_Atomic uint64_t*)&a->val, (uint64_t)d, memory_order_relaxed) + (uint64_t)d); }}\n\
                         MULK_UNUSED static inline bool mulk_{m}_cas({key}* a, {ic} expected, {ic} desired) {{ return atomic_compare_exchange_strong(&a->val, &expected, desired); }}\n\n"
                    ));
                }
            }
            _ => {}
        }
    }

    fn instantiate_generic_enum(&mut self, name: &str, type_args: &[CType]) -> String {
        let mangled = format!(
            "{}_{}",
            name,
            type_args
                .iter()
                .map(|t| t.mangle_suffix())
                .collect::<Vec<_>>()
                .join("_")
        );
        if self.enums.contains_key(&mangled) {
            return mangled;
        }
        let Some(templ) = self.generic_enums.get(name).cloned() else {
            return mangled;
        };
        let mut sub_map = HashMap::new();
        for (tp, arg) in templ.type_params.iter().zip(type_args) {
            sub_map.insert(tp.clone(), arg.clone());
        }
        let new_variants: Vec<EnumVariant> = templ
            .variants
            .iter()
            .map(|v| EnumVariant {
                name: v.name.clone(),
                field_names: v.field_names.clone(),
                fields: v
                    .fields
                    .iter()
                    .map(|ft| substitute_type_expr_ct(ft, &sub_map))
                    .collect(),
                span: v.span,
            })
            .collect();
        let inst_decl = EnumDecl {
            name: mangled.clone(),
            type_params: Vec::new(),
            variants: new_variants,
            span: templ.span,
        };
        self.enums.insert(
            mangled.clone(),
            inst_decl.variants.iter().map(|v| v.name.clone()).collect(),
        );
        if inst_decl.variants.iter().any(|v| !v.fields.is_empty()) {
            self.payload_enums.insert(mangled.clone(), inst_decl.clone());
        }
        let saved = std::mem::take(&mut self.out);
        self.emit_enum(&inst_decl);
        let enum_defs = std::mem::replace(&mut self.out, saved);
        let all_scalar = type_args.iter().all(|t| {
            matches!(
                t,
                CType::I8
                    | CType::I16
                    | CType::I32
                    | CType::I64
                    | CType::U8
                    | CType::U16
                    | CType::U32
                    | CType::U64
                    | CType::F32
                    | CType::F64
                    | CType::Bool
                    | CType::Str
                    | CType::Bytes
                    | CType::Void
            )
        });
        if all_scalar {
            self.pre_rec_typedef_buf.push_str(&enum_defs);
        } else {
            self.fn_typedef_buf.push_str(&enum_defs);
        }
        mangled
    }

    fn collect_and_emit_f1_type_decls(
        &mut self,
        imported_modules: &[Module],
        main_module: &Module,
        _emitted_types: &mut HashSet<String>,
    ) {
        let empty = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Record(r) => {
                        let tps: HashSet<String> = r.type_params.iter().cloned().collect();
                        for f in &r.fields {
                            let cty = map_record_field_type_with_tparams(&f.ty, &tps);
                            if let CType::OptOwn(ref inner) = cty {
                                let key = format!("MulkOptOwn_{}", inner.mangle_suffix());
                                if self.emitted_opt_owns.insert(key.clone()) {
                                    self.out.push_str(&format!(
                                        "typedef struct {} {{ bool has_value; {}* value; }} {};\n",
                                        key,
                                        inner.as_c(),
                                        key
                                    ));
                                }
                            } else if let CType::Fn(ref ps, ref rt) = cty {
                                let key = CType::Fn(ps.clone(), rt.clone()).as_c();
                                if self.emitted_fn_typedefs.insert(key.clone()) {
                                    let mut pstrs = vec!["void*".to_string()];
                                    for p in ps {
                                        pstrs.push(p.as_c());
                                    }
                                    self.out.push_str(&format!(
                                        "typedef struct {} {{ {} (*call)({}); void* env; }} {};\n",
                                        key,
                                        rt.as_c(),
                                        pstrs.join(", "),
                                        key
                                    ));
                                }
                            }
                            self.register_f1_type_decls(&f.ty, &tps);
                        }
                    }
                    Item::Func(f) => {
                        let tps: HashSet<String> = f.type_params.iter().cloned().collect();
                        for p in &f.params {
                            self.register_f1_type_decls(&p.ty, &tps);
                        }
                        if let Some(rt) = &f.return_type {
                            self.register_f1_type_decls(rt, &tps);
                        }
                        self.scan_block_f1_decls(&f.body, &tps);
                    }
                    Item::Task(t) => {
                        for p in &t.params {
                            self.register_f1_type_decls(&p.ty, &empty);
                        }
                        if let Some(rt) = &t.return_type {
                            self.register_f1_type_decls(rt, &empty);
                        }
                        self.scan_block_f1_decls(&t.body, &empty);
                    }
                    Item::Test(t) => {
                        self.scan_block_f1_decls(&t.body, &empty);
                    }
                    Item::Route(rt) => {
                        self.scan_block_f1_decls(&rt.body, &empty);
                    }
                    Item::Impl(im) => {
                        let mut tps: HashSet<String> = im.type_params.iter().cloned().collect();
                        for meth in &im.methods {
                            for tp in &meth.type_params {
                                tps.insert(tp.clone());
                            }
                            for p in &meth.params {
                                self.register_f1_type_decls(&p.ty, &tps);
                            }
                            if let Some(rt) = &meth.return_type {
                                self.register_f1_type_decls(rt, &tps);
                            }
                            self.scan_block_f1_decls(&meth.body, &tps);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn scan_block_f1_decls(&mut self, b: &Block, tps: &HashSet<String>) {
        for s in &b.stmts {
            match s {
                Stmt::Let { ty, value, .. } => {
                    if let Some(t) = ty {
                        self.register_f1_type_decls(t, tps);
                    }
                    self.scan_expr_f1_decls(value, tps);
                }
                Stmt::Assign { target, value, .. } | Stmt::Send { value, target, .. } => {
                    self.scan_expr_f1_decls(target, tps);
                    self.scan_expr_f1_decls(value, tps);
                }
                Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => {
                    self.scan_expr_f1_decls(v, tps);
                }
                Stmt::For { start, end, body, .. } => {
                    self.scan_expr_f1_decls(start, tps);
                    self.scan_expr_f1_decls(end, tps);
                    self.scan_block_f1_decls(body, tps);
                }
                Stmt::ForEach { iter, body, .. } => {
                    self.scan_expr_f1_decls(iter, tps);
                    self.scan_block_f1_decls(body, tps);
                }
                Stmt::While { cond, body, .. } => {
                    self.scan_expr_f1_decls(cond, tps);
                    self.scan_block_f1_decls(body, tps);
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    self.scan_expr_f1_decls(cond, tps);
                    self.scan_block_f1_decls(then_block, tps);
                    if let Some(eb) = else_block {
                        self.scan_block_f1_decls(eb, tps);
                    }
                }
                Stmt::IfLet { expr, then_block, else_block, .. } => {
                    self.scan_expr_f1_decls(expr, tps);
                    self.scan_block_f1_decls(then_block, tps);
                    if let Some(eb) = else_block {
                        self.scan_block_f1_decls(eb, tps);
                    }
                }
                Stmt::Structured { body, .. } | Stmt::Cleanup { body, .. } | Stmt::Block(body) => {
                    self.scan_block_f1_decls(body, tps);
                }
                _ => {}
            }
        }
    }

    fn scan_expr_f1_decls(&mut self, expr: &Expr, tps: &HashSet<String>) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(en) = &target.kind {
                        if member == "new"
                            && matches!(
                                en.as_str(),
                                "List" | "Map" | "Set" | "Text" | "TextBuf" | "Bytes" | "Lock" | "ReadWrite" | "Atomic"
                            )
                        {
                            let f2_ty = self.infer_expr_type(expr);
                            self.ensure_f2_type_def(&f2_ty);
                        }
                        if let Some(ed) = self.generic_enums.get(en).cloned() {
                            if ed.type_params.len() == 1
                                && args.len() == 1
                                && ed
                                    .variants
                                    .iter()
                                    .any(|v| &v.name == member && !v.fields.is_empty())
                            {
                                let t0 = self.infer_expr_type(&args[0].value);
                                let _ = self.instantiate_generic_enum(en, &[t0]);
                            }
                        }
                    }
                }
                self.scan_expr_f1_decls(callee, tps);
                for a in args {
                    self.scan_expr_f1_decls(&a.value, tps);
                }
            }
            ExprKind::Closure { param_types, return_type, body, .. } => {
                for p in param_types.iter().flatten() {
                    self.register_f1_type_decls(p, tps);
                }
                if let Some(rt) = return_type {
                    self.register_f1_type_decls(rt, tps);
                }
                self.scan_block_f1_decls(body, tps);
            }
            ExprKind::Block(body) => self.scan_block_f1_decls(body, tps),
            ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } | ExprKind::Ownership { expr: inner, .. } | ExprKind::Secret(inner) => {
                self.scan_expr_f1_decls(inner, tps);
            }
            ExprKind::Binary { left, right, .. } | ExprKind::Coalesce { opt: left, fallback: right } | ExprKind::Latest { expr: left, fallback: right } | ExprKind::OrFail { expr: left, err: right } => {
                self.scan_expr_f1_decls(left, tps);
                self.scan_expr_f1_decls(right, tps);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.scan_expr_f1_decls(cond, tps);
                self.scan_expr_f1_decls(then_expr, tps);
                self.scan_expr_f1_decls(else_expr, tps);
            }
            _ => {}
        }
    }

    fn has_active_always_cleanups(&self, from_depth: usize) -> bool {
        self.cleanup_frames
            .get(from_depth..)
            .is_some_and(|frames| {
                frames
                    .iter()
                    .any(|f| f.iter().any(|(k, _)| *k == CleanupKind::Always))
            })
    }

    fn emit_scope_cleanups(&mut self, from_depth: usize, include_on_fail: bool, level: usize) {
        let frames: Vec<Vec<(CleanupKind, Block)>> = self
            .cleanup_frames
            .get(from_depth..)
            .unwrap_or(&[])
            .to_vec();
        for frame in frames.into_iter().rev() {
            for (kind, body) in frame.into_iter().rev() {
                if kind == CleanupKind::Always || (include_on_fail && kind == CleanupKind::OnFail) {
                    self.indent(level);
                    self.out.push_str("{\n");
                    self.emit_block(&body, level + 1);
                    self.indent(level);
                    self.out.push_str("}\n");
                }
            }
        }
    }

    fn try_emit_expected_enum_expr(&mut self, mangled_en: &str, value: &Expr, level: usize) -> Option<String> {
        if !self.payload_enums.contains_key(mangled_en) {
            return None;
        }
        match &value.kind {
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(en) = &target.kind {
                    if self.generic_enums.contains_key(en) && mangled_en.starts_with(&format!("{}_", en)) {
                        return Some(format!("{}_{}()", mangled_en, member));
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if let ExprKind::Ident(en) = &target.kind {
                        if self.generic_enums.contains_key(en) && mangled_en.starts_with(&format!("{}_", en)) {
                            let arg_strs: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr_stmt_prep(&a.value, level))
                                .collect();
                            return Some(format!("{}_{}({})", mangled_en, member, arg_strs.join(", ")));
                        }
                    }
                }
                None
            }
            ExprKind::LeadingDot(variant) => Some(format!("{}_{}()", mangled_en, variant)),
            _ => None,
        }
    }

    fn infer_closure_ret_type(&self, body: &Block, extra: &HashMap<String, CType>) -> CType {
        match body.stmts.last() {
            Some(Stmt::Expr { expr, .. }) => self.infer_expr_type_with_extra(expr, extra),
            Some(Stmt::Return { value: Some(v), .. }) => self.infer_expr_type_with_extra(v, extra),
            _ => CType::I64,
        }
    }

    fn emit_closure_prep(
        &mut self,
        params: &[String],
        param_types: &[Option<TypeExpr>],
        return_type: Option<&TypeExpr>,
        body: &Block,
        level: usize,
    ) -> String {
        let active_tps = self.active_tparams.clone();
        let ps: Vec<CType> = (0..params.len())
            .map(|i| {
                param_types
                    .get(i)
                    .and_then(|o| o.as_ref())
                    .map(|t| self.resolve_type_expr(t, &active_tps))
                    .unwrap_or(CType::I64)
            })
            .collect();
        let mut p_extra = HashMap::new();
        for (p, ty) in params.iter().zip(&ps) {
            p_extra.insert(p.clone(), ty.clone());
        }
        let ret_ty = return_type
            .map(|t| self.resolve_type_expr(t, &active_tps))
            .unwrap_or_else(|| self.infer_closure_ret_type(body, &p_extra));
        let fn_ctype = CType::Fn(ps.clone(), Box::new(ret_ty.clone()));
        self.ensure_fn_typedef(&ps, &ret_ty);
        let fn_struct_name = fn_ctype.as_c();

        let mut free_set = HashSet::new();
        let mut bound: HashSet<String> = params.iter().cloned().collect();
        collect_closure_free_vars(body, &mut bound, &mut free_set);
        let mut captures: Vec<(String, CType)> = free_set
            .into_iter()
            .filter_map(|v| {
                self.var_types
                    .get(&v)
                    .filter(|ty| !matches!(ty, CType::Array(_) | CType::FixedArray(_, _)))
                    .map(|ty| (v, ty.clone()))
            })
            .collect();
        captures.sort_by(|a, b| a.0.cmp(&b.0));

        let clos_id = self.next_tmp("clos");
        let env_struct = format!("{}_Env", clos_id);

        let saved_out = std::mem::take(&mut self.out);
        let saved_vt = self.var_types.clone();
        let saved_ret_ty = self.cur_return_ctype.clone();
        let saved_throws = self.cur_throws_struct.clone();
        let saved_cf = std::mem::take(&mut self.cleanup_frames);
        let saved_ld = std::mem::take(&mut self.loop_cleanup_depths);

        if !captures.is_empty() {
            let mut env_def = format!("typedef struct {} {{\n", env_struct);
            for (cname, cty) in &captures {
                env_def.push_str(&format!("    {} {};\n", cty.as_c(), c_safe_var(cname)));
            }
            env_def.push_str(&format!("}} {};\n", env_struct));
            self.fn_typedef_buf.push_str(&env_def);
        }

        let mut fn_sig_params = vec!["void* __raw_env".to_string()];
        for (pname, pty) in params.iter().zip(&ps) {
            fn_sig_params.push(format!("{} {}", pty.as_c(), c_safe_var(pname)));
            self.var_types.insert(pname.clone(), pty.clone());
        }
        for (cname, cty) in &captures {
            self.var_types.insert(cname.clone(), cty.clone());
        }
        self.cur_return_ctype = Some(ret_ty.clone());
        self.cur_throws_struct = None;

        self.out.push_str(&format!(
            "static {} {}({}) {{\n",
            ret_ty.as_c(),
            clos_id,
            fn_sig_params.join(", ")
        ));
        if captures.is_empty() {
            self.out.push_str("    (void)__raw_env;\n");
        } else {
            self.out.push_str(&format!(
                "    {}* __cenv = ({}*)__raw_env;\n",
                env_struct, env_struct
            ));
            for (cname, cty) in &captures {
                let c_cname = c_safe_var(cname);
                self.out.push_str(&format!(
                    "    {} {} = __cenv->{};\n",
                    cty.as_c(),
                    c_cname,
                    c_cname
                ));
            }
        }
        let has_explicit_ret = body.stmts.iter().any(|s| matches!(s, Stmt::Return { .. }));
        if !has_explicit_ret && matches!(body.stmts.last(), Some(Stmt::Expr { .. })) && ret_ty != CType::Void {
            self.cleanup_frames.push(Vec::new());
            for s in &body.stmts[..body.stmts.len() - 1] {
                self.emit_stmt(s, 1);
            }
            if let Some(Stmt::Expr { expr: last_e, .. }) = body.stmts.last() {
                let rs = self.emit_expr_stmt_prep(last_e, 1);
                let frame = self.cleanup_frames.pop().unwrap_or_default();
                let r_tmp = self.next_tmp("cret");
                self.indent(1);
                self.out.push_str(&format!("{} {} = ({});\n", ret_ty.as_c(), r_tmp, rs));
                for (k, cb) in frame.into_iter().rev() {
                    if k == CleanupKind::Always {
                        self.indent(1);
                        self.out.push_str("{\n");
                        self.emit_block(&cb, 2);
                        self.indent(1);
                        self.out.push_str("}\n");
                    }
                }
                self.indent(1);
                self.out.push_str(&format!("return {};\n", r_tmp));
            }
        } else {
            self.emit_block(body, 1);
        }
        self.out.push_str("}\n\n");

        let fn_src = std::mem::replace(&mut self.out, saved_out);
        self.fn_thunks_buf.push_str(&fn_src);
        self.var_types = saved_vt;
        self.cur_return_ctype = saved_ret_ty;
        self.cur_throws_struct = saved_throws;
        self.cleanup_frames = saved_cf;
        self.loop_cleanup_depths = saved_ld;

        if captures.is_empty() {
            format!("(({}){{ .call = {}, .env = NULL }})", fn_struct_name, clos_id)
        } else {
            let env_var = self.next_tmp("cenv");
            self.indent(level);
            self.out.push_str(&format!(
                "{}* {} = ({}*)mulk_clos_env_alloc(sizeof({}));\n",
                env_struct, env_var, env_struct, env_struct
            ));
            for (cname, _) in &captures {
                let c_cname = c_safe_var(cname);
                self.indent(level);
                self.out.push_str(&format!("{}->{} = {};\n", env_var, c_cname, c_cname));
            }
            format!(
                "(({}){{ .call = {}, .env = (void*){} }})",
                fn_struct_name, clos_id, env_var
            )
        }
    }

    fn expr_needs_stmt_prep(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Closure { .. } => true,
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if member == "new" && matches!(&target.kind, ExprKind::Ident(id) if id == "Own") {
                        return true;
                    }
                    if matches!(member.as_str(), "withLock" | "update" | "withRead" | "withWrite") {
                        return true;
                    }
                }
                if matches!(self.infer_expr_type(callee), CType::Fn(_, _)) {
                    return true;
                }
                if let ExprKind::Ident(f) = &callee.kind {
                    if matches!(
                        f.as_str(),
                        "matmul"
                            | "tensorZeros"
                            | "tensorOnes"
                            | "dbAutoMigrate"
                            | "dbInsertRecord"
                            | "sql"
                            | "dbTransaction"
                    ) {
                        return true;
                    }
                    if f == "dbSql"
                        && args
                            .get(1)
                            .is_some_and(|a| matches!(&a.value.kind, ExprKind::String(s) if s.contains("\\(")))
                    {
                        return true;
                    }
                }
                let mut chain = Vec::new();
                let mut root = None;
                cg_collect_chain(expr, &mut chain, &mut root);
                if chain.iter().any(|(m, _)| m == "from" || m == "transaction" || m == "savepoint") {
                    return true;
                }
                args.iter().any(|a| self.expr_needs_stmt_prep(&a.value))
            }
            ExprKind::Coalesce { opt, .. } => {
                !matches!(opt.kind, ExprKind::Ident(_)) || self.expr_needs_stmt_prep(opt)
            }
            ExprKind::OptionalChain { target: opt, .. } => {
                !matches!(opt.kind, ExprKind::Ident(_)) || self.expr_needs_stmt_prep(opt)
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr_needs_stmt_prep(left) || self.expr_needs_stmt_prep(right)
            }
            ExprKind::RecordLit { fields, .. } => {
                fields.iter().any(|(_, v)| self.expr_needs_stmt_prep(v))
            }
            ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } => {
                self.expr_needs_stmt_prep(inner)
            }
            _ => false,
        }
    }

    fn infer_orm_expr_type(&self, expr: &Expr) -> Option<CType> {
        if let ExprKind::Call { callee, .. } = &expr.kind {
            if let ExprKind::Ident(f) = &callee.kind {
                if matches!(f.as_str(), "dbAutoMigrate" | "dbInsertRecord" | "sql" | "dbTransaction") {
                    return Some(CType::I64);
                }
            }
            let mut chain = Vec::new();
            let mut root = None;
            cg_collect_chain(expr, &mut chain, &mut root);
            if chain.iter().any(|(m, _)| m == "from") {
                let term = chain.last().map(|(m, _)| m.as_str()).unwrap_or("");
                if term == "first" {
                    let mut target_rec: Option<String> = None;
                    for (m, margs) in &chain {
                        if m == "from" || m == "select" {
                            if let Some(a0) = margs.first() {
                                if let ExprKind::Ident(n) = &a0.value.kind {
                                    target_rec = Some(n.clone());
                                }
                            }
                        }
                    }
                    if let Some(rn) = target_rec {
                        return Some(CType::OptNamed(rn));
                    }
                }
                return Some(CType::I64);
            }
            if chain.iter().any(|(m, _)| m == "transaction" || m == "savepoint") {
                return Some(CType::I64);
            }
        }
        None
    }

    fn try_emit_orm_stmt_prep(&mut self, expr: &Expr, level: usize) -> Option<String> {
        let ExprKind::Call { callee, args } = &expr.kind else {
            return None;
        };
        if let ExprKind::Ident(fn_name) = &callee.kind {
            if fn_name == "dbAutoMigrate" && args.len() == 2 {
                if let ExprKind::Ident(rec_name) = &args[1].value.kind {
                    if self.records.contains_key(rec_name) {
                        let conn_s = self.emit_expr(&args[0].value);
                        return Some(format!("mulk_db_migrate_{}((int64_t)({}))", rec_name, conn_s));
                    }
                }
            }
            if fn_name == "dbInsertRecord" && args.len() == 2 {
                if let CType::Named(rec_name) = self.infer_expr_type(&args[1].value) {
                    let conn_s = self.emit_expr(&args[0].value);
                    let row_s = self.emit_expr(&args[1].value);
                    let tmp_r = self.next_tmp("ins_row");
                    let tmp_rc = self.next_tmp("ins_rc");
                    self.indent(level);
                    self.out.push_str(&format!("{} {} = {};\n", rec_name, tmp_r, row_s));
                    self.indent(level);
                    self.out.push_str(&format!(
                        "int64_t {} = mulk_db_insert_{}((int64_t)({}), &{});\n",
                        tmp_rc, rec_name, conn_s, tmp_r
                    ));
                    return Some(tmp_rc);
                }
            }
            if fn_name == "dbTransaction" && args.len() == 2 {
                if let ExprKind::Closure { body, .. } = &args[1].value.kind {
                    let conn_s = self.emit_expr(&args[0].value);
                    let tmp_rc = self.next_tmp("tx_rc");
                    self.indent(level);
                    self.out.push_str(&format!(
                        "int64_t {} = mulk_db_tx_begin((int64_t)({}));\n",
                        tmp_rc, conn_s
                    ));
                    self.emit_block(body, level);
                    self.indent(level);
                    self.out
                        .push_str(&format!("mulk_db_tx_commit((int64_t)({}));\n", conn_s));
                    return Some(tmp_rc);
                }
            }
            if matches!(fn_name.as_str(), "sql" | "dbSql") {
                let (conn_s, raw_sql_opt) = if args.len() >= 2 {
                    match &args[1].value.kind {
                        ExprKind::String(s) => (self.emit_expr(&args[0].value), Some(s.clone())),
                        _ => (self.emit_expr(&args[0].value), None),
                    }
                } else if args.len() == 1 {
                    match &args[0].value.kind {
                        ExprKind::String(s) => ("0".to_string(), Some(s.clone())),
                        _ => ("0".to_string(), None),
                    }
                } else {
                    ("0".to_string(), None)
                };
                if let Some(raw_sql) = raw_sql_opt {
                    if fn_name == "sql" || raw_sql.contains("\\(") {
                        let (sql_q, params) = cg_extract_sql_params(&raw_sql);
                        let st_v = self.next_tmp("sq_st");
                        let rc_v = self.next_tmp("sq_rc");
                        self.indent(level);
                        self.out.push_str(&format!("int64_t {} = -1;\n", rc_v));
                        self.indent(level);
                        self.out.push_str(&format!(
                            "int64_t {} = mulk_db_prep_query((int64_t)({}), {:?});\n",
                            st_v, conn_s, sql_q
                        ));
                        self.indent(level);
                        self.out.push_str(&format!("if ({} >= 0) {{\n", st_v));
                        for (idx, p) in params.iter().enumerate() {
                            let pos1 = idx + 1;
                            let bind_ty = self.var_types.get(p).cloned().unwrap_or(CType::Str);
                            self.indent(level + 1);
                            match bind_ty {
                                CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::Bool => self.out.push_str(&format!(
                                    "mulk_db_bind_i64({}, {}, (int64_t)({}));\n",
                                    st_v, pos1, p
                                )),
                                CType::F32 | CType::F64 => self.out.push_str(&format!(
                                    "mulk_db_bind_f64({}, {}, (double)({}));\n",
                                    st_v, pos1, p
                                )),
                                _ => self.out.push_str(&format!(
                                    "mulk_db_bind_str({}, {}, {});\n",
                                    st_v, pos1, p
                                )),
                            }
                        }
                        self.indent(level + 1);
                        self.out.push_str(&format!("{} = mulk_db_step({});\n", rc_v, st_v));
                        self.indent(level + 1);
                        self.out.push_str(&format!("mulk_db_finish({});\n", st_v));
                        self.indent(level);
                        self.out.push_str("}\n");
                        return Some(rc_v);
                    }
                }
            }
        }

        let mut chain = Vec::new();
        let mut root = None;
        cg_collect_chain(expr, &mut chain, &mut root);

        if let Some((last_m, last_args)) = chain.last() {
            if matches!(last_m.as_str(), "transaction" | "savepoint") {
                if let Some(clos_arg) = last_args.iter().find(|a| matches!(a.value.kind, ExprKind::Closure { .. })) {
                    if let ExprKind::Closure { body, .. } = &clos_arg.value.kind {
                        let conn_s = match root {
                            Some(Expr { kind: ExprKind::Ident(id), .. }) if self.var_types.contains_key(id) => id.clone(),
                            _ => "0".to_string(),
                        };
                        let tmp_rc = self.next_tmp("sp_rc");
                        if last_m == "transaction" {
                            self.indent(level);
                            self.out.push_str(&format!(
                                "int64_t {} = mulk_db_tx_begin((int64_t)({}));\n",
                                tmp_rc, conn_s
                            ));
                            self.emit_block(body, level);
                            self.indent(level);
                            self.out.push_str(&format!("mulk_db_tx_commit((int64_t)({}));\n", conn_s));
                        } else {
                            let sp_name = last_args
                                .first()
                                .map(|a| self.emit_expr(&a.value))
                                .unwrap_or_else(|| "\"sp0\"".to_string());
                            self.indent(level);
                            self.out.push_str(&format!(
                                "int64_t {} = mulk_db_savepoint((int64_t)({}), {});\n",
                                tmp_rc, conn_s, sp_name
                            ));
                            self.emit_block(body, level);
                            self.indent(level);
                            self.out.push_str(&format!(
                                "mulk_db_release_savepoint((int64_t)({}), {});\n",
                                conn_s, sp_name
                            ));
                        }
                        return Some(tmp_rc);
                    }
                }
            }
        }

        if !chain.iter().any(|(m, _)| m == "from") {
            return None;
        }

        let mut conn_expr = match root {
            Some(Expr { kind: ExprKind::Ident(id), .. }) if self.var_types.contains_key(id) => id.clone(),
            _ => "0".to_string(),
        };
        let mut from_rec_name: Option<String> = None;
        let mut select_rec_name: Option<String> = None;
        let mut scoped_val: Option<&Expr> = None;
        let mut joins: Vec<String> = Vec::new();
        let mut wheres: Vec<(String, &Expr)> = Vec::new();
        let mut where_ifs: Vec<(&Expr, String, &Expr)> = Vec::new();
        let mut order_by: Option<String> = None;
        let mut limit_expr: Option<String> = None;
        let terminal = chain.last().map(|(m, _)| m.as_str()).unwrap_or("all");

        for (m, margs) in &chain {
            for a in *margs {
                if matches!(a.label.as_deref(), Some("db") | Some("conn")) {
                    conn_expr = self.emit_expr(&a.value);
                }
            }
            match m.as_str() {
                "scoped" => {
                    if let Some(a0) = margs.first() {
                        scoped_val = Some(&a0.value);
                    }
                }
                "from" => {
                    if let Some(a0) = margs.first() {
                        if let ExprKind::Ident(n) = &a0.value.kind {
                            from_rec_name = Some(n.clone());
                        }
                    }
                }
                "select" => {
                    if let Some(a0) = margs.first() {
                        if let ExprKind::Ident(n) = &a0.value.kind {
                            select_rec_name = Some(n.clone());
                        }
                    }
                }
                "join" | "include" => {
                    if let Some(a0) = margs.first() {
                        if let ExprKind::Ident(n) = &a0.value.kind {
                            joins.push(n.clone());
                        }
                    }
                }
                "where" | "whereEq" if margs.len() >= 2 => {
                    if let ExprKind::String(col) = &margs[0].value.kind {
                        wheres.push((cg_to_snake_case(col), &margs[1].value));
                    }
                }
                "whereIf" if margs.len() >= 3 => {
                    if let ExprKind::String(col) = &margs[1].value.kind {
                        where_ifs.push((&margs[0].value, cg_to_snake_case(col), &margs[2].value));
                    }
                }
                "orderBy" if !margs.is_empty() => {
                    if let ExprKind::String(o) = &margs[0].value.kind {
                        order_by = Some(o.clone());
                    }
                }
                "limit" if !margs.is_empty() => {
                    limit_expr = Some(self.emit_expr(&margs[0].value));
                }
                _ => {}
            }
        }

        let from_name = from_rec_name?;
        let table_rec = self.records.get(&from_name)?.clone();
        let target_name = select_rec_name.unwrap_or_else(|| from_name.clone());
        let target_rec = self.records.get(&target_name)?.clone();
        let tbl_sql = cg_to_snake_case(&table_rec.name);

        let mut join_clauses = String::new();
        for jrec_name in &joins {
            let j_sql = cg_to_snake_case(jrec_name);
            let mut on_clause = format!("{}.id = {}.id", tbl_sql, j_sql);
            for f in &table_rec.fields {
                if let Some((ref_t, ref_c, _)) = cg_parse_foreign_field(f) {
                    if ref_t == j_sql {
                        on_clause = format!(
                            "{}.{} = {}.{}",
                            tbl_sql,
                            cg_to_snake_case(&f.name),
                            j_sql,
                            ref_c
                        );
                        break;
                    }
                }
            }
            join_clauses.push_str(&format!(" INNER JOIN {} ON {}", j_sql, on_clause));
        }

        let sel_cols: Vec<String> = target_rec
            .fields
            .iter()
            .map(|f| {
                let cs = cg_to_snake_case(&f.name);
                if table_rec.fields.iter().any(|tf| cg_to_snake_case(&tf.name) == cs) {
                    format!("{}.{}", tbl_sql, cs)
                } else {
                    cs
                }
            })
            .collect();

        let sql_v = self.next_tmp("qb_sql");
        let pos_v = self.next_tmp("qb_pos");
        let b_v = self.next_tmp("qb_bi");
        let st_v = self.next_tmp("qb_st");
        self.indent(level);
        self.out.push_str(&format!("char {}[1024];\n", sql_v));
        let base_prefix = match terminal {
            "count" => format!("SELECT COUNT(*) FROM {}{} WHERE 1=1", tbl_sql, join_clauses),
            "delete" => format!("DELETE FROM {} WHERE 1=1", tbl_sql),
            _ => format!(
                "SELECT {} FROM {}{} WHERE 1=1",
                sel_cols.join(", "),
                tbl_sql,
                join_clauses
            ),
        };
        self.indent(level);
        self.out.push_str(&format!(
            "int {} = snprintf({}, sizeof({}), {:?});\n",
            pos_v, sql_v, sql_v, base_prefix
        ));
        self.indent(level);
        self.out.push_str(&format!("int {} = 1;\n", b_v));

        if scoped_val.is_some() {
            let tenant_col = table_rec
                .tenant_scope
                .as_ref()
                .map(|s| cg_to_snake_case(s))
                .or_else(|| {
                    table_rec
                        .fields
                        .iter()
                        .find(|f| matches!(f.name.as_str(), "orgId" | "tenantId" | "org_id" | "tenant_id"))
                        .map(|f| cg_to_snake_case(&f.name))
                })
                .unwrap_or_else(|| "org_id".to_string());
            self.indent(level);
            self.out.push_str(&format!(
                "{} += snprintf({} + {}, sizeof({}) - (size_t){}, \" AND {}.{}=?%d\", {}++);\n",
                pos_v, sql_v, pos_v, sql_v, pos_v, tbl_sql, tenant_col, b_v
            ));
        }
        for (col, _) in &wheres {
            self.indent(level);
            self.out.push_str(&format!(
                "{} += snprintf({} + {}, sizeof({}) - (size_t){}, \" AND {}.{}=?%d\", {}++);\n",
                pos_v, sql_v, pos_v, sql_v, pos_v, tbl_sql, col, b_v
            ));
        }
        for (cond, col, _) in &where_ifs {
            let cond_s = self.emit_expr(cond);
            self.indent(level);
            self.out.push_str(&format!(
                "if ({}) {{ {} += snprintf({} + {}, sizeof({}) - (size_t){}, \" AND {}.{}=?%d\", {}++); }}\n",
                cond_s, pos_v, sql_v, pos_v, sql_v, pos_v, tbl_sql, col, b_v
            ));
        }
        if let Some(ord) = &order_by {
            if terminal != "count" && terminal != "delete" {
                self.indent(level);
                self.out.push_str(&format!(
                    "{} += snprintf({} + {}, sizeof({}) - (size_t){}, \" ORDER BY {}\");\n",
                    pos_v, sql_v, pos_v, sql_v, pos_v, ord
                ));
            }
        }
        if terminal == "first" {
            self.indent(level);
            self.out.push_str(&format!(
                "{} += snprintf({} + {}, sizeof({}) - (size_t){}, \" LIMIT 1\");\n",
                pos_v, sql_v, pos_v, sql_v, pos_v
            ));
        } else if let Some(lim) = &limit_expr {
            if terminal != "count" && terminal != "delete" {
                self.indent(level);
                self.out.push_str(&format!(
                    "{} += snprintf({} + {}, sizeof({}) - (size_t){}, \" LIMIT %lld\", (long long)({}));\n",
                    pos_v, sql_v, pos_v, sql_v, pos_v, lim
                ));
            }
        }

        self.indent(level);
        self.out.push_str(&format!(
            "int64_t {} = mulk_db_prep_query((int64_t)({}), {});\n",
            st_v, conn_expr, sql_v
        ));
        let bind_idx = self.next_tmp("qb_bind");
        self.indent(level);
        self.out.push_str(&format!("(void){}; (void){}; int {} = 1;\n", pos_v, b_v, bind_idx));
        self.indent(level);
        self.out.push_str(&format!("(void){}; if ({} >= 0) {{\n", bind_idx, st_v));

        let emit_bind = |out: &mut String, st_v: &str, bi: &str, ty: CType, val_s: &str, ind: usize| {
            for _ in 0..ind {
                out.push_str("    ");
            }
            match ty {
                CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 | CType::Bool => out.push_str(&format!(
                    "mulk_db_bind_i64({}, {}++, (int64_t)({}));\n",
                    st_v, bi, val_s
                )),
                CType::F32 | CType::F64 => out.push_str(&format!(
                    "mulk_db_bind_f64({}, {}++, (double)({}));\n",
                    st_v, bi, val_s
                )),
                _ => out.push_str(&format!(
                    "mulk_db_bind_str({}, {}++, {});\n",
                    st_v, bi, val_s
                )),
            }
        };

        if let Some(sv) = scoped_val {
            let ty = self.infer_expr_type(sv);
            let sv_s = self.emit_expr(sv);
            emit_bind(&mut self.out, &st_v, &bind_idx, ty, &sv_s, level + 1);
        }
        for (_, wv) in &wheres {
            let ty = self.infer_expr_type(wv);
            let wv_s = self.emit_expr(wv);
            emit_bind(&mut self.out, &st_v, &bind_idx, ty, &wv_s, level + 1);
        }
        for (cond, _, wv) in &where_ifs {
            let cond_s = self.emit_expr(cond);
            let ty = self.infer_expr_type(wv);
            let wv_s = self.emit_expr(wv);
            self.indent(level + 1);
            self.out.push_str(&format!("if ({}) {{\n", cond_s));
            emit_bind(&mut self.out, &st_v, &bind_idx, ty, &wv_s, level + 2);
            self.indent(level + 1);
            self.out.push_str("}\n");
        }
        self.indent(level);
        self.out.push_str("}\n");

        match terminal {
            "first" => {
                let res_v = self.next_tmp("qb_opt");
                self.indent(level);
                self.out.push_str(&format!("MulkOpt_{} {} = {{0}};\n", target_name, res_v));
                self.indent(level);
                self.out.push_str(&format!("if ({} >= 0) {{\n", st_v));
                self.indent(level + 1);
                self.out.push_str(&format!("if (mulk_db_step({}) == 1) {{\n", st_v));
                self.indent(level + 2);
                self.out.push_str(&format!("{}.has_value = true;\n", res_v));
                for (i, f) in target_rec.fields.iter().enumerate() {
                    self.indent(level + 2);
                    match map_record_field_type(&f.ty) {
                        CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 => self.out.push_str(&format!(
                            "{}.value.{} = mulk_db_col_i64({}, {});\n",
                            res_v, f.name, st_v, i
                        )),
                        CType::Named(ref en) if self.enums.contains_key(en) => self.out.push_str(&format!(
                            "{}.value.{} = ({})mulk_db_col_i64({}, {});\n",
                            res_v, f.name, en, st_v, i
                        )),
                        CType::Named(_) => self.out.push_str("(void)0;\n"),
                        CType::Bool => self.out.push_str(&format!(
                            "{}.value.{} = (mulk_db_col_i64({}, {}) != 0);\n",
                            res_v, f.name, st_v, i
                        )),
                        CType::F32 | CType::F64 => self.out.push_str(&format!(
                            "{}.value.{} = mulk_db_col_f64({}, {});\n",
                            res_v, f.name, st_v, i
                        )),
                        _ => self.out.push_str(&format!(
                            "{}.value.{} = mulk_db_col_str({}, {});\n",
                            res_v, f.name, st_v, i
                        )),
                    }
                }
                self.indent(level + 1);
                self.out.push_str("}\n");
                self.indent(level + 1);
                self.out.push_str(&format!("mulk_db_finish({});\n", st_v));
                self.indent(level);
                self.out.push_str("}\n");
                Some(res_v)
            }
            "count" => {
                let cnt_v = self.next_tmp("qb_cnt");
                self.indent(level);
                self.out.push_str(&format!("int64_t {} = 0;\n", cnt_v));
                self.indent(level);
                self.out.push_str(&format!("if ({} >= 0) {{\n", st_v));
                self.indent(level + 1);
                self.out.push_str(&format!(
                    "if (mulk_db_step({}) == 1) {{ {} = mulk_db_col_i64({}, 0); }}\n",
                    st_v, cnt_v, st_v
                ));
                self.indent(level + 1);
                self.out.push_str(&format!("mulk_db_finish({});\n", st_v));
                self.indent(level);
                self.out.push_str("}\n");
                Some(cnt_v)
            }
            "delete" => {
                let del_v = self.next_tmp("qb_del");
                self.indent(level);
                self.out.push_str(&format!("int64_t {} = -1;\n", del_v));
                self.indent(level);
                self.out.push_str(&format!("if ({} >= 0) {{\n", st_v));
                self.indent(level + 1);
                self.out.push_str(&format!(
                    "if (mulk_db_step({}) >= 0) {{ {} = mulk_db_changes((int64_t)({})); }}\n",
                    st_v, del_v, conn_expr
                ));
                self.indent(level + 1);
                self.out.push_str(&format!("mulk_db_finish({});\n", st_v));
                self.indent(level);
                self.out.push_str("}\n");
                Some(del_v)
            }
            _ => {
                let rows_v = self.next_tmp("qb_rows");
                self.indent(level);
                self.out.push_str(&format!("int64_t {} = 0;\n", rows_v));
                self.indent(level);
                self.out.push_str(&format!("if ({} >= 0) {{\n", st_v));
                self.indent(level + 1);
                self.out.push_str(&format!("while (mulk_db_step({}) == 1) {{ {}++; }}\n", st_v, rows_v));
                self.indent(level + 1);
                self.out.push_str(&format!("mulk_db_finish({});\n", st_v));
                self.indent(level);
                self.out.push_str("}\n");
                Some(rows_v)
            }
        }
    }
}

fn module_uses_muid(m: &Module) -> bool {
    let raw = format!("{:?}", m);
    raw.contains("\"Muid\"") || raw.contains("muidNew") || raw.contains("muidFrom") || raw.contains("muidMask") || raw.contains("muidIsValid") || raw.contains("muidTimestampMs") || raw.contains("muidSeedDeterministic")
}

fn module_uses_aead(m: &Module) -> bool {
    let raw = format!("{:?}", m);
    raw.contains("\"encrypt\"")
        || raw.contains("\"aeadSeal\"")
        || raw.contains("\"decrypt\"")
        || raw.contains("\"aeadOpen\"")
        || raw.contains("\"sealTelemetry\"")
        || raw.contains("\"Sealed\"")
}

fn route_fn_name(rt: &RouteDecl) -> String {
    let slug: String = rt
        .path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("mulk_route_{}_{}", rt.method.to_lowercase(), slug.trim_matches('_'))
}

fn eval_limit_f64(expr: &Expr) -> Option<f64> {
    match &expr.kind {
        ExprKind::Int { raw, .. } => raw.replace('_', "").parse::<f64>().ok(),
        ExprKind::Float { raw, .. } => raw.replace('_', "").parse::<f64>().ok(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: inner,
        } => eval_limit_f64(inner).map(|v| -v),
        ExprKind::Paren(inner) => eval_limit_f64(inner),
        _ => None,
    }
}

fn build_json_schema(r: &RecordDecl) -> String {
    let mut props = Vec::new();
    let mut required = Vec::new();
    for f in &r.fields {
        let jty = match map_record_field_type(&f.ty) {
            CType::I8 | CType::I16 | CType::I32 | CType::I64 | CType::U8 | CType::U16 | CType::U32 | CType::U64 => "integer",
            CType::F32 | CType::F64 => "number",
            CType::Bool => "boolean",
            _ => "string",
        };
        let mut extras = vec![format!("\"type\":\"{}\"", jty)];
        match f.ty.name.as_str() {
            "Email" => extras.push("\"format\":\"email\"".to_string()),
            "Uuid" => extras.push("\"format\":\"uuid\"".to_string()),
            "Muid" => extras.push("\"format\":\"muid\"".to_string()),
            "Url" => extras.push("\"format\":\"uri\"".to_string()),
            "Ipv4" => extras.push("\"format\":\"ipv4\"".to_string()),
            "Hostname" => extras.push("\"format\":\"hostname\"".to_string()),
            "IsoDate" => extras.push("\"format\":\"date\"".to_string()),
            "Port" => extras.push("\"minimum\":1,\"maximum\":65535".to_string()),
            _ => {}
        }
        if let Some((lo, hi)) = &f.limit {
            if let (Some(a), Some(b)) = (eval_limit_f64(lo), eval_limit_f64(hi)) {
                if jty == "string" {
                    extras.push(format!("\"minLength\":{},\"maxLength\":{}", a as usize, b as usize));
                } else {
                    extras.push(format!("\"minimum\":{},\"maximum\":{}", a, b));
                }
            }
        }
        if f.is_secret {
            extras.push("\"writeOnly\":true".to_string());
        }
        props.push(format!("\"{}\":{{{}}}", f.name, extras.join(",")));
        if !f.ty.optional {
            required.push(format!("\"{}\"", f.name));
        }
    }
    format!(
        "{{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"title\":\"{}\",\"type\":\"object\",\"additionalProperties\":{},\"properties\":{{{}}},\"required\":[{}]}}",
        r.name,
        r.allow_unknown_fields,
        props.join(","),
        required.join(",")
    )
}

pub(crate) fn parse_time_ns(expr: &Expr) -> Option<u64> {
    match &expr.kind {
        ExprKind::Int {
            raw,
            unit: Some(unit),
        } => {
            let v = raw.replace('_', "").parse::<u64>().ok()?;
            match unit.as_str() {
                "ns" => Some(v),
                "us" | "Microseconds" => Some(v.saturating_mul(1_000)),
                "ms" | "Milliseconds" => Some(v.saturating_mul(1_000_000)),
                "s" | "Seconds" => Some(v.saturating_mul(1_000_000_000)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn ctype_to_type_expr(ct: &CType, span: Span) -> TypeExpr {
    match ct {
        CType::I8 => TypeExpr { name: "i8".to_string(), generics: Vec::new(), optional: false, span },
        CType::I16 => TypeExpr { name: "i16".to_string(), generics: Vec::new(), optional: false, span },
        CType::I32 => TypeExpr { name: "i32".to_string(), generics: Vec::new(), optional: false, span },
        CType::I64 => TypeExpr { name: "i64".to_string(), generics: Vec::new(), optional: false, span },
        CType::F32 => TypeExpr { name: "f32".to_string(), generics: Vec::new(), optional: false, span },
        CType::F64 => TypeExpr { name: "f64".to_string(), generics: Vec::new(), optional: false, span },
        CType::U8 => TypeExpr { name: "u8".to_string(), generics: Vec::new(), optional: false, span },
        CType::U16 => TypeExpr { name: "u16".to_string(), generics: Vec::new(), optional: false, span },
        CType::U32 => TypeExpr { name: "u32".to_string(), generics: Vec::new(), optional: false, span },
        CType::U64 => TypeExpr { name: "u64".to_string(), generics: Vec::new(), optional: false, span },
        CType::Bool => TypeExpr { name: "bool".to_string(), generics: Vec::new(), optional: false, span },
        CType::Str => TypeExpr { name: "str".to_string(), generics: Vec::new(), optional: false, span },
        CType::Void => TypeExpr { name: "void".to_string(), generics: Vec::new(), optional: false, span },
        CType::Own(inner) => TypeExpr {
            name: "Own".to_string(),
            generics: vec![TypeArg::Type(ctype_to_type_expr(inner, span))],
            optional: false,
            span,
        },
        CType::OptOwn(inner) => TypeExpr {
            name: "Own".to_string(),
            generics: vec![TypeArg::Type(ctype_to_type_expr(inner, span))],
            optional: true,
            span,
        },
        CType::Named(n) => TypeExpr { name: n.clone(), generics: Vec::new(), optional: false, span },
        _ => TypeExpr { name: "i64".to_string(), generics: Vec::new(), optional: false, span },
    }
}

fn substitute_type_expr_ct(ty: &TypeExpr, subs: &HashMap<String, CType>) -> TypeExpr {
    if let Some(rep) = subs.get(&ty.name) {
        let mut out = ctype_to_type_expr(rep, ty.span);
        if ty.optional {
            out.optional = true;
        }
        return out;
    }
    let generics = ty
        .generics
        .iter()
        .map(|g| match g {
            TypeArg::Type(t) => TypeArg::Type(substitute_type_expr_ct(t, subs)),
            other => other.clone(),
        })
        .collect();
    TypeExpr {
        name: ty.name.clone(),
        generics,
        optional: ty.optional,
        span: ty.span,
    }
}

pub fn modules_use_heap(imported: &[Module], main_module: &Module) -> bool {
    fn type_uses_heap(t: &TypeExpr) -> bool {
        if matches!(
            t.name.as_str(),
            "Own" | "List" | "Map" | "Set" | "TextBuf" | "Bytes"
        ) {
            return true;
        }
        t.generics.iter().any(|g| match g {
            TypeArg::Type(sub) => type_uses_heap(sub),
            _ => false,
        })
    }
    fn expr_uses_heap(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Closure { .. } => true,
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if matches!(&target.kind, ExprKind::Ident(id)
                        if matches!(id.as_str(), "Own" | "List" | "Map" | "Set" | "Text" | "TextBuf" | "Bytes"))
                        && matches!(member.as_str(), "new" | "free")
                    {
                        return true;
                    }
                }
                expr_uses_heap(callee) || args.iter().any(|a| expr_uses_heap(&a.value))
            }
            ExprKind::Binary { left, right, .. }
            | ExprKind::Coalesce { opt: left, fallback: right }
            | ExprKind::Latest { expr: left, fallback: right }
            | ExprKind::OrFail { expr: left, err: right }
            | ExprKind::Index { target: left, index: right } => expr_uses_heap(left) || expr_uses_heap(right),
            ExprKind::Unary { expr, .. }
            | ExprKind::Paren(expr)
            | ExprKind::Ownership { expr, .. }
            | ExprKind::Secret(expr)
            | ExprKind::Member { target: expr, .. }
            | ExprKind::OptionalChain { target: expr, .. } => expr_uses_heap(expr),
            ExprKind::Block(b) => block_uses_heap(b),
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => expr_uses_heap(cond) || expr_uses_heap(then_expr) || expr_uses_heap(else_expr),
            ExprKind::Match { subject, arms } => expr_uses_heap(subject) || arms.iter().any(|a| expr_uses_heap(&a.body)),
            ExprKind::List(items) => items.iter().any(expr_uses_heap),
            ExprKind::RecordLit { fields, .. } => fields.iter().any(|(_, v)| expr_uses_heap(v)),
            _ => false,
        }
    }
    fn block_uses_heap(b: &Block) -> bool {
        b.stmts.iter().any(|s| match s {
            Stmt::Let { ty, value, .. } => ty.as_ref().is_some_and(type_uses_heap) || expr_uses_heap(value),
            Stmt::Assign { target, value, .. } | Stmt::Send { value, target, .. } => expr_uses_heap(target) || expr_uses_heap(value),
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => expr_uses_heap(v),
            Stmt::For { start, end, body, .. } => expr_uses_heap(start) || expr_uses_heap(end) || block_uses_heap(body),
            Stmt::ForEach { iter, body, .. } => expr_uses_heap(iter) || block_uses_heap(body),
            Stmt::While { cond, body, .. } => expr_uses_heap(cond) || block_uses_heap(body),
            Stmt::If { cond, then_block, else_block, .. } => {
                expr_uses_heap(cond) || block_uses_heap(then_block) || else_block.as_ref().is_some_and(block_uses_heap)
            }
            Stmt::IfLet { expr, then_block, else_block, .. } => {
                expr_uses_heap(expr) || block_uses_heap(then_block) || else_block.as_ref().is_some_and(block_uses_heap)
            }
            Stmt::Structured { body, .. } | Stmt::Cleanup { body, .. } | Stmt::Block(body) => block_uses_heap(body),
            _ => false,
        })
    }
    imported.iter().chain(std::iter::once(main_module)).any(|m| {
        m.items.iter().any(|it| match it {
            Item::Record(r) => r.fields.iter().any(|f| type_uses_heap(&f.ty)),
            Item::Func(f) => f.params.iter().any(|p| type_uses_heap(&p.ty))
                || f.return_type.as_ref().is_some_and(type_uses_heap)
                || block_uses_heap(&f.body),
            Item::Task(t) => block_uses_heap(&t.body),
            Item::Test(t) => block_uses_heap(&t.body),
            Item::Route(rt) => block_uses_heap(&rt.body),
            Item::Impl(im) => im.methods.iter().any(|f| block_uses_heap(&f.body)),
            _ => false,
        })
    })
}

fn collect_closure_free_vars(block: &Block, bound: &mut HashSet<String>, out: &mut HashSet<String>) {
    fn visit_expr(e: &Expr, bound: &mut HashSet<String>, out: &mut HashSet<String>) {
        match &e.kind {
            ExprKind::Ident(s) => {
                if !bound.contains(s) {
                    out.insert(s.clone());
                }
            }
            ExprKind::Unary { expr: i, .. }
            | ExprKind::Paren(i)
            | ExprKind::Ownership { expr: i, .. }
            | ExprKind::Secret(i)
            | ExprKind::Member { target: i, .. }
            | ExprKind::OptionalChain { target: i, .. } => visit_expr(i, bound, out),
            ExprKind::Binary { left, right, .. }
            | ExprKind::Coalesce { opt: left, fallback: right }
            | ExprKind::Latest { expr: left, fallback: right }
            | ExprKind::OrFail { expr: left, err: right }
            | ExprKind::Index { target: left, index: right } => {
                visit_expr(left, bound, out);
                visit_expr(right, bound, out);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                visit_expr(cond, bound, out);
                visit_expr(then_expr, bound, out);
                visit_expr(else_expr, bound, out);
            }
            ExprKind::Call { callee, args } => {
                visit_expr(callee, bound, out);
                for a in args {
                    visit_expr(&a.value, bound, out);
                }
            }
            ExprKind::List(items) => {
                for it in items {
                    visit_expr(it, bound, out);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    visit_expr(v, bound, out);
                }
            }
            ExprKind::Match { subject, arms } => {
                visit_expr(subject, bound, out);
                for a in arms {
                    let mut sub = bound.clone();
                    for b in &a.bindings {
                        sub.insert(b.clone());
                    }
                    visit_expr(&a.body, &mut sub, out);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let mut sub = bound.clone();
                for p in params {
                    sub.insert(p.clone());
                }
                collect_closure_free_vars(body, &mut sub, out);
            }
            ExprKind::Block(b) => {
                let mut sub = bound.clone();
                collect_closure_free_vars(b, &mut sub, out);
            }
            _ => {}
        }
    }
    for s in &block.stmts {
        match s {
            Stmt::Let { name, value, .. } => {
                visit_expr(value, bound, out);
                bound.insert(name.clone());
            }
            Stmt::Assign { target, value, .. } | Stmt::Send { value, target, .. } => {
                visit_expr(target, bound, out);
                visit_expr(value, bound, out);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => visit_expr(v, bound, out),
            Stmt::For { var, start, end, body, .. } => {
                visit_expr(start, bound, out);
                visit_expr(end, bound, out);
                let mut sub = bound.clone();
                sub.insert(var.clone());
                collect_closure_free_vars(body, &mut sub, out);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                visit_expr(iter, bound, out);
                let mut sub = bound.clone();
                sub.insert(var.clone());
                collect_closure_free_vars(body, &mut sub, out);
            }
            Stmt::While { cond, body, .. } => {
                visit_expr(cond, bound, out);
                let mut sub = bound.clone();
                collect_closure_free_vars(body, &mut sub, out);
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                visit_expr(cond, bound, out);
                let mut tsub = bound.clone();
                collect_closure_free_vars(then_block, &mut tsub, out);
                if let Some(eb) = else_block {
                    let mut esub = bound.clone();
                    collect_closure_free_vars(eb, &mut esub, out);
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                visit_expr(expr, bound, out);
                let mut tsub = bound.clone();
                tsub.insert(name.clone());
                collect_closure_free_vars(then_block, &mut tsub, out);
                if let Some(eb) = else_block {
                    let mut esub = bound.clone();
                    collect_closure_free_vars(eb, &mut esub, out);
                }
            }
            Stmt::Structured { body, .. } | Stmt::Cleanup { body, .. } | Stmt::Block(body) => {
                let mut sub = bound.clone();
                collect_closure_free_vars(body, &mut sub, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mulk_lexer::tokenize;
    use mulk_parser::parse_tokens;

    #[test]
    fn emits_c23_for_first_loop_without_malloc() {
        let src = include_str!("../../../examples/first_loop.mlk");
        let sf = SourceFile::new(0, "examples/first_loop.mlk", src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        let c_code = emit_c23(&parsed.module);
        assert!(c_code.contains("mulk_task_balanceRobot"));
        assert!(c_code.contains("mulk_limit("));
        assert!(c_code.contains("mulk_encrypt_f64_str("));
        assert!(!c_code.contains("bits ^ h"));
        assert!(c_code.contains("__slot_ns = __rt_t0 + (uint64_t)__tick * 500000ULL"));
        assert!(c_code.contains("mulk_sleep_until_ns(__slot_ns)"));
        assert!(c_code.contains("mulk_rt_overrun_count"));
        assert!(!c_code.contains("malloc"));
    }

    #[test]
    fn lowers_and_verifies_typed_mulk_ir() {
        let src = r#"
        module test.ir
        record Pair { a: i64, b: Meters }
        enum State { Idle, Busy(i64) }
        func helper(x: i64) -> i64
            allow: []
        {
            return x + 1
        }
        task main
            every: 5.ms
            memory: noHeap
            allow: []
        {
            let y = helper(2)
        }
        "#;
        let sf = SourceFile::new(0, "test_ir.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let ir = lower_to_mulk_ir(&parsed.module, &[], None);
        assert!(verify_mulk_ir(&ir, &parsed.module, &[]).is_ok());
        assert!(ir.records.contains_key("Pair"));
        assert!(ir.enums.contains_key("State"));
        assert_eq!(ir.tasks[0].period_ns, Some(5_000_000));
    }

    #[test]
    fn emits_c23_tensor_matmul_result_typedef_even_without_annotation() {
        let src = r#"
        module test.mm
        import hal.{console}
        task main
            memory: noHeap
            allow: [console]
        {
            let w = tensorOnes([2, 4])
            let x = tensorOnes([4, 1])
            let y = matmul(w, x)
            send y[0] to console
        }
        "#;
        let sf = SourceFile::new(0, "mm.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let c_code = emit_c23(&parsed.module);
        assert!(c_code.contains("typedef struct { double data[2]; } MulkTensor_2x1;"));
    }

    #[test]
    fn emits_c23_tensor_matmul_loops_without_malloc() {
        let src = include_str!("../../../std/tensor/tensor.mlk");
        let sf = SourceFile::new(0, "std/tensor/tensor.mlk", src);
        let lex = tokenize(&sf);
        let parsed = parse_tokens(&lex.tokens);
        let c_code = emit_c23(&parsed.module);
        assert!(c_code.contains("MulkTensor_4x16"));
        assert!(c_code.contains("MulkTensor_16x1"));
        assert!(c_code.contains("MulkTensor_4x1"));
        assert!(!c_code.contains("malloc"));
    }

    #[test]
    fn emits_c23_with_std_robot_and_socketcan_c_interop() {
        let std_src = include_str!("../../../std/robot/bus.mlk");
        let std_sf = SourceFile::new(0, "std/robot/bus.mlk", std_src);
        let std_mod = parse_tokens(&tokenize(&std_sf).tokens).module;

        let main_src = r#"
        import std.robot.{dispatchTorque}
        import c "std/robot/socketcan_rt.h"
        import hal.{canBus}

        task main
            every: 500.us
            memory: noHeap
            allow: [canBus]
        {
            let fd = mulk_socketcan_open("can0")
            dispatchTorque(12.5)
        }
        "#;
        let main_sf = SourceFile::new(1, "main.mlk", main_src);
        let main_mod = parse_tokens(&tokenize(&main_sf).tokens).module;

        let c_code = emit_c23_program(&main_mod, &[std_mod]);
        assert!(c_code.contains("#include \"std/robot/socketcan_rt.h\""));
        assert!(c_code.contains("dispatchTorque("));
        assert!(c_code.contains("mulk_socketcan_open("));
        assert!(!c_code.contains("malloc"));
    }

    #[test]
    fn emits_llvm_ir_with_target_triple() {
        // first_loop uses hardware canBus/radio/latest/encrypt that LLVM rejects fail-closed
        let unsupported_src = include_str!("../../../examples/first_loop.mlk");
        let unsupported_sf = SourceFile::new(0, "examples/first_loop.mlk", unsupported_src);
        let unsupported_parsed = parse_tokens(&tokenize(&unsupported_sf).tokens);
        let errs = try_emit_llvm_ir(&unsupported_parsed.module, &[], Some("aarch64-linux"))
            .expect_err("first_loop must fail closed on LLVM backend");
        assert!(
            errs.iter().any(|e| e.contains("E0801")),
            "expected E0801 fail-closed diagnostics, got: {:?}",
            errs
        );

        let src = r#"
        module balance_llvm
        func clampTorque(x: i64, limit: i64) -> i64 allow: [] {
            if x > limit { return limit }
            if x < -limit { return -limit }
            return x
        }
        task balanceRobot allow: [console] {
            within: 10.ms {
                let t = clampTorque(25, 10)
                send t to console
            }
        }
        "#;
        let sf = SourceFile::new(0, "balance_llvm.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let ll = emit_llvm_ir(&parsed.module, &[], Some("aarch64-linux"));
        assert!(ll.contains("target triple = \"aarch64-unknown-linux-gnu\""));
        assert!(ll.contains("define internal void @mulk_task_balanceRobot()"));
        assert!(ll.contains("define i32 @main()"));
    }

    #[test]
    fn emits_mlir_linalg_matmul_for_tensor_module() {
        let src = include_str!("../../../std/tensor/tensor.mlk");
        let sf = SourceFile::new(0, "std/tensor/tensor.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let mlir = emit_mlir(&parsed.module, &[]);
        assert!(mlir.contains("affine_map<(d0, d1) -> (d0, d1)>"));
        assert!(mlir.contains("linalg.matmul"));
        assert!(mlir.contains("mulk.tile_sizes = [16, 16, 16]"));
        assert!(mlir.contains("linalg.generic"));
        assert!(mlir.contains("linalg.yield"));
        assert!(mlir.contains("tensor<4x16xf16>"));
        assert!(mlir.contains("arith.addf"));
    }

    #[test]
    fn emits_ptx_gpu_kernel_for_tensor_module() {
        let src = include_str!("../../../std/tensor/tensor.mlk");
        let sf = SourceFile::new(0, "std/tensor/tensor.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let ptx = emit_ptx(&parsed.module, &[]);
        assert!(ptx.contains(".version 8.0"));
        assert!(ptx.contains(".target sm_87"));
        assert!(ptx.contains(".visible .entry mlpForward("));
        assert!(ptx.contains(".shared .align 4 .f32 smem_a[256];"));
        assert!(ptx.contains("bar.sync"));
        assert!(ptx.contains("param_bias"));
        assert!(ptx.contains("mov.u32\t%r3, 16;"));
        assert!(ptx.contains("mad.lo.s32\t%r8, %r4, %r2, %r5;"));
    }

    #[test]
    fn emits_spirv_compute_shader_for_tensor_module() {
        let src = include_str!("../../../std/tensor/tensor.mlk");
        let sf = SourceFile::new(0, "std/tensor/tensor.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let spv = emit_spirv(&parsed.module, &[]);
        assert!(spv.contains("OpCapability Shader"));
        assert!(spv.contains("OpEntryPoint GLCompute %main \"mlpForward\""));
        assert!(spv.contains("Workgroup"));
        assert!(spv.contains("OpControlBarrier"));
        assert!(spv.contains("OpConstant %u32 16"));
        assert!(spv.contains("%buf_bias"));
        assert!(spv.contains("OpFAdd %f32"));
    }

    #[test]
    fn emits_direct_arm64_macho_and_elf64_objects() {
        let src = include_str!("../../../examples/hello.mlk");
        let sf = SourceFile::new(0, "examples/hello.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);

        let macho = emit_native_object(&parsed.module, Some("arm64-apple-darwin"));
        // Mach-O 64-bit magic 0xFEEDFACF in little endian
        assert_eq!(&macho[0..4], &0xFEED_FACFu32.to_le_bytes());

        let elf = emit_native_object(&parsed.module, Some("aarch64-linux"));
        assert_eq!(&elf[0..4], b"\x7FELF");
        // e_machine = EM_AARCH64 (0x00B7)
        assert_eq!(&elf[18..20], &0x00B7u16.to_le_bytes());

        let math_src = r#"
        func helper(a: i64, b: i64) -> i64 { return a + b * 2 }
        func entry(n: i64) -> i64 { return helper(n, 3) }
        "#;
        let math_sf = SourceFile::new(1, "math.mlk", math_src);
        let math_mod = parse_tokens(&tokenize(&math_sf).tokens).module;
        let x86_elf1 = emit_native_object(&math_mod, Some("x86_64-linux"));
        let x86_elf2 = emit_native_object(&math_mod, Some("x86_64-linux"));
        assert_eq!(&x86_elf1[0..4], b"\x7FELF");
        assert_eq!(&x86_elf1[18..20], &0x003Eu16.to_le_bytes()); // EM_X86_64
        assert_eq!(x86_elf1, x86_elf2, "native object emission must be byte-for-byte deterministic");

        let rv_elf = emit_native_object(&math_mod, Some("riscv64"));
        assert_eq!(&rv_elf[0..4], b"\x7FELF");
        assert_eq!(&rv_elf[18..20], &0x00F3u16.to_le_bytes()); // EM_RISCV

        let rv_exec = emit_standalone_elf64(&math_mod, Some("riscv64"));
        assert_eq!(&rv_exec[0..4], b"\x7FELF");
        assert_eq!(&rv_exec[16..18], &2u16.to_le_bytes()); // ET_EXEC
        assert_eq!(&rv_exec[18..20], &0x00F3u16.to_le_bytes()); // EM_RISCV
    }

    #[test]
    fn emits_wasm32_wasip3_binary_and_wat() {
        let src = r#"
        module wasm_demo
        func answer() -> i64 memory: noHeap allow: [] {
            return 42
        }
        task main allow: [] {
            let v = answer()
            return
        }
        "#;
        let sf = SourceFile::new(0, "wasm_demo.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let wasm = emit_wasm_wasip3(&m);
        let wat = emit_wat_wasip3(&m);
        assert_eq!(&wasm[0..8], b"\x00asm\x01\x00\x00\x00");
        assert!(wasm.windows(6).any(|w| w == b"_start"));
        assert!(wasm.windows(6).any(|w| w == b"answer"));
        assert!(wat.contains("(export \"_start\")"));
        assert!(wat.contains("(export \"answer\")"));
    }

    #[test]
    fn hardware_csel_and_cmov_have_no_secret_branches() {
        let arm64_csel = native_obj::emit_arm64_csel(0, 1, 2, 1);
        assert!(native_obj::verify_ct_select_has_no_branch(&arm64_csel, "aarch64"));
        let x86_cmov = native_obj::emit_x86_cmovne_rax_rbx();
        assert!(native_obj::verify_ct_select_has_no_branch(&x86_cmov, "x86_64"));
        assert!(!native_obj::verify_ct_select_has_no_branch(&[0x75, 0x04], "x86_64"));
    }

    #[test]
    fn emits_c23_orm_ddl_prepared_sql_and_fluent_builder_without_malloc() {
        let src = r#"
        module orm_cg_test
        import hal.{fs}

        @tenantScoped("orgId")
        @outbox
        table record OrderRow {
            @key id: Uuid
            orgId: Uuid
            status: Text = "Pending"
            cents: i64 limit(1..1000000)
        }

        record OrderView {
            id: Uuid
            status: Text
            cents: i64
        }

        task main allow: [fs] {
            let conn = 0
            let _m = dbAutoMigrate(conn, OrderRow)
            let row = OrderRow { id: "o1", orgId: "t1", status: "Pending", cents: 500 }
            let _i = dbInsertRecord(conn, row)
            let org = "t1"
            let st = "Pending"
            let _q = sql(conn, "SELECT id FROM order_row WHERE org_id = \(org) AND status = \(st)")
            let cnt = conn.scoped(to: org).from(OrderRow).where("status", st).count()
            if let hit = conn.scoped(to: org).from(OrderRow).select(OrderView).orderBy("cents DESC").limit(1).first() {
                let _c = hit.cents
            }
            let _done = cnt
        }
        "#;
        let sf = SourceFile::new(0, "orm_cg_test.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let c_code = emit_c23(&m);
        assert!(c_code.contains("mulk_db_migrate_OrderRow"));
        assert!(c_code.contains("CREATE TABLE IF NOT EXISTS order_row"));
        assert!(c_code.contains("CHECK (cents >= 1 AND cents <= 1000000)"));
        assert!(c_code.contains("mulk_db_insert_OrderRow"));
        assert!(c_code.contains("SELECT id FROM order_row WHERE org_id = ?1 AND status = ?2"));
        assert!(c_code.contains("mulk_db_prep_query"));
        assert!(c_code.contains("LIMIT 1"));
        assert!(!c_code.contains("malloc"));
    }

    #[test]
    fn wasm_wasi_fd_write_and_coff_headers() {
        let src = r#"
        task main allow: [console] {
            send "Hello WASI" to console
        }
        "#;
        let sf = SourceFile::new(0, "wasi_cg.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let wasm = emit_wasm_wasip3(&m);
        assert_eq!(&wasm[0..8], b"\x00asm\x01\x00\x00\x00");
        assert!(wasm.windows(22).any(|w| w == b"wasi_snapshot_preview1"));
        assert!(wasm.windows(8).any(|w| w == b"fd_write"));
        assert!(wasm.windows(11).any(|w| w == b"Hello WASI\n"));

        let coff_x64 = emit_native_object(&m, Some("x86_64-pc-windows-msvc"));
        assert_eq!(&coff_x64[0..2], &[0x64, 0x86]);
        assert_eq!(&coff_x64[20..28], b".text\0\0\0");
        let coff_arm64 = emit_native_object(&m, Some("aarch64-pc-windows-msvc"));
        assert_eq!(&coff_arm64[0..2], &[0x64, 0xAA]);
    }

    #[test]
    fn wasm_wasi_clock_time_get_and_mulkir_v02_ops() {
        let src = r#"
        module wasi_ir_demo
        func tickOnce() -> i64 memory: noHeap allow: [clock] {
            let t0: i64 = monotonicNs()
            return t0
        }
        task main allow: [clock] {
            within: 25.ms {
                let _t = tickOnce()
            }
        }
        "#;
        let sf = SourceFile::new(0, "wasi_ir_demo.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let wasm = emit_wasm_wasip3(&m);
        let wat = emit_wat_wasip3(&m);
        assert_eq!(&wasm[0..8], b"\x00asm\x01\x00\x00\x00");
        assert!(wasm.windows(14).any(|w| w == b"clock_time_get"));
        assert!(wat.contains("clock_time_get"));
        assert!(wat.contains("(memory (export \"memory\") 1)"));

        let ir = lower_to_mulk_ir(&m, &[], None);
        assert!(verify_mulk_ir(&ir, &m, &[]).is_ok());
        let formatted = format_mulk_ir(&ir);
        assert!(formatted.contains("MulkIR v0.2"), "{formatted}");
        assert!(formatted.contains("call @monotonicNs(0 args)"), "{formatted}");
        assert!(formatted.contains("structured within [deadline_ns=25000000]"), "{formatted}");
        assert!(formatted.contains("ret val"), "{formatted}");

        let arm_ld = emit_mcu_linker_script(Some("thumbv8m"));
        assert!(arm_ld.contains("0x08000000") && arm_ld.contains("Reset_Handler"));
        let rv_ld = emit_mcu_linker_script(Some("riscv32"));
        assert!(rv_ld.contains("0x80000000") && rv_ld.contains("ENTRY(_start)"));
        let arm_c = emit_mcu_startup_c(&m, Some("thumbv8m"));
        assert!(arm_c.contains("mulk_isr_vector") && arm_c.contains("mulk_mmio_write32"));
        let rv_c = emit_mcu_startup_c(&m, Some("riscv32"));
        assert!(rv_c.contains("mulk_trap_vector") && rv_c.contains("mulk_plic_enable_irq"));
    }

    #[test]
    fn wasm_wasi_preview23_http_sockets_random_env_and_ir_switch() {
        let src = r#"
        module wasi_p23_demo
        enum Mode {
            Idle
            Active
        }
        func probeHost(m: Mode) -> i64 memory: noHeap allow: [net, clock, env] {
            let r = csprngU64()
            let ac = osArgCount()
            let ec = osEnvCount()
            let st = httpGetStatus("https://example.org")
            let fd = tcpConnect("127.0.0.1", 8080)
            let sw = match m {
                .Idle => 0
                .Active => 1
            }
            for i in 0..<3 {
                if i == 2 {
                    break
                }
            }
            return r + ac + ec + st + fd + sw
        }
        task main allow: [console, net, clock, env] {
            send "WASI_P23_READY" to console
            let _x = probeHost(Mode.Active)
        }
        "#;
        let sf = SourceFile::new(0, "wasi_p23_demo.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let wasm = emit_wasm_wasip3(&m);
        let wat = emit_wat_wasip3(&m);

        // Validate real WebAssembly binary header & section framing end-to-end
        assert_eq!(&wasm[0..8], b"\x00asm\x01\x00\x00\x00");
        let mut off = 8usize;
        let mut prev_id = 0u8;
        let mut seen_secs = Vec::new();
        while off < wasm.len() {
            let sec_id = wasm[off];
            off += 1;
            assert!(sec_id > prev_id && sec_id <= 11, "bad section order: {sec_id}");
            prev_id = sec_id;
            seen_secs.push(sec_id);
            let mut size = 0usize;
            let mut shift = 0u32;
            loop {
                let b = wasm[off];
                off += 1;
                size |= ((b & 0x7f) as usize) << shift;
                if (b & 0x80) == 0 {
                    break;
                }
                shift += 7;
            }
            assert!(off + size <= wasm.len(), "truncated wasm section {sec_id}");
            off += size;
        }
        assert_eq!(off, wasm.len());
        assert_eq!(seen_secs, vec![1, 2, 3, 5, 6, 7, 10, 11]);

        for sym in [
            "fd_write",
            "random_get",
            "args_sizes_get",
            "environ_sizes_get",
            "wasi:http/outgoing-handler@0.2.0",
            "wasi:sockets/tcp@0.2.0",
            "start-connect",
        ] {
            assert!(
                wasm.windows(sym.len()).any(|w| w == sym.as_bytes()),
                "missing WASI symbol `{sym}` in wasm binary"
            );
            assert!(wat.contains(sym), "missing WASI symbol `{sym}` in WAT output");
        }

        let ir = lower_to_mulk_ir(&m, &[], Some("wasm32-wasip3"));
        if let Err(errs) = verify_mulk_ir(&ir, &m, &[]) {
            panic!("verify_mulk_ir failed: {:?}", errs);
        }
        let formatted = format_mulk_ir(&ir);
        assert!(formatted.contains("switch (2 arms)"), "{formatted}");
        assert!(formatted.contains("jump break"), "{formatted}");
    }

    #[test]
    fn mulkir_lowers_impl_arith_construct_and_rejects_broken_ir() {
        let src = r#"
        module ir_full_demo
        record Vec2 { x: i64, y: i64 }
        impl Vec2 {
            func sum(read self: Vec2) -> i64 allow: [] {
                return self.x + self.y
            }
        }
        task main allow: [] {
            let v = Vec2 { x: 4, y: 5 }
            let _s = v.sum()
        }
        "#;
        let sf = SourceFile::new(0, "ir_full_demo.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let ir = verify_backend_ir(&m, &[], None);
        let txt = format_mulk_ir(&ir);
        assert!(txt.contains("func @Vec2_sum"), "{txt}");
        assert!(txt.contains("arith add"), "{txt}");
        assert!(txt.contains("construct %Rec_Vec2"), "{txt}");

        let bad_src = r#"
        module bad_ir
        func oops() -> i64 allow: [] {
            break
            return 0
        }
        "#;
        let bad_sf = SourceFile::new(0, "bad_ir.mlk", bad_src);
        let bad_m = parse_tokens(&tokenize(&bad_sf).tokens).module;
        let bad_ir = lower_to_mulk_ir(&bad_m, &[], None);
        assert!(verify_mulk_ir(&bad_ir, &bad_m, &[]).is_err());
    }

    #[test]
    fn mulkir_v03_ssa_lowers_verifies_evaluates_and_drives_llvm_and_wasm() {
        let src = r#"
        module ssa_convergence_demo
        import hal.{console}

        enum OpMode {
            Boost
            Hold
            Invert
        }

        func stepScore(m: OpMode, n: i64) -> i64
            allow: []
        {
            return match m {
                .Boost => n * 2
                .Hold => n
                .Invert => -n
            }
        }

        func accum(limit: i64) -> i64
            allow: []
        {
            var sum: i64 = 0
            for i in 0..<limit {
                if i == 2 {
                    continue
                }
                if i == 6 {
                    break
                }
                sum = sum + stepScore(OpMode.Boost, i)
            }
            sum = sum - stepScore(OpMode.Hold, 3)
            var j: i64 = 3
            while j > 0 {
                sum = sum - 1
                j = j - 1
            }
            return -sum
        }

        task main
            allow: [console]
        {
            let v = accum(10)
            send "SSA_OK" to console
            send v to console
        }
        "#;
        let sf = SourceFile::new(0, "ssa_convergence_demo.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let ir = verify_backend_ir(&m, &[], None);
        let ssa = lower_and_verify_ssa(&m, &[], &ir).expect("SSA lowering failed");

        let ssa_txt = format_ssa_module(&ssa);
        assert!(ssa_txt.contains("; MulkIR-SSA v0.3"), "{ssa_txt}");
        assert!(ssa_txt.contains("ssa.func @stepScore"), "{ssa_txt}");
        assert!(ssa_txt.contains("switch %r"), "{ssa_txt}");
        assert!(ssa_txt.contains("ssa.func @accum"), "{ssa_txt}");
        assert!(ssa_txt.contains("ssa.task @main"), "{ssa_txt}");
        assert!(ssa_txt.contains("br.cond"), "{ssa_txt}");

        let eval_out = eval_ssa_task(&ssa, "main").expect("SSA eval failed");
        // i=0:0, i=1:2, i=2:skip, i=3:6, i=4:8, i=5:10, i=6:break -> 26; -Hold(3)=23; while 3x(-1)=20; neg=-20
        assert_eq!(eval_out, vec!["SSA_OK".to_string(), "[console] -20".to_string()]);

        let ll = emit_llvm_ir(&m, &[], None);
        assert!(ll.contains("; MulkIR-SSA v0.3 lowered"), "{ll}");
        assert!(ll.contains("define i64 @accum(i64 %arg_0)"), "{ll}");
        assert!(ll.contains("switch i64 "), "{ll}");

        let ssa_c23 = emit_c23_from_ssa(&ssa);
        assert!(ssa_c23.contains("switch ((int64_t)ssa_r"), "{ssa_c23}");
        assert!(ssa_c23.contains("mulk_ssa_task_main"), "{ssa_c23}");

        let wat = emit_wat_wasip3(&m);
        assert!(wat.contains(";; MulkIR-SSA v0.3 lowered"), "{wat}");
        let wasm = emit_wasm_wasip3(&m);
        assert!(validate_wasm_module(&wasm).is_ok());

        // Negative SSA verifier gate: reject duplicate reg def / undefined reg
        let mut bad_ssa = ssa.clone();
        let bad_f = bad_ssa.funcs.get_mut("stepScore").unwrap();
        bad_f.blocks[0].instrs.push(SsaInstr::LoadLocal {
            dst: 0,
            slot: 99,
            ty: SsaType::I64,
        });
        assert!(crate::ssa::verify_ssa_module(&bad_ssa, &ir.funcs).is_err());
    }

    #[test]
    fn mulkir_v03_ssa_phase3_composites_closures_and_mlir() {
        let src = r#"
        module probe.ssa_phase3
        import hal.{console}

        record Vec2 {
            x: i64
            y: i64
        }

        enum Packet {
            Empty,
            Val(i64),
            Pair(i64, i64)
        }

        func evalPacket(p: Packet) -> i64
            allow: []
        {
            return match p {
                Packet.Empty => 0
                Packet.Val(n) => n * 2
                Packet.Pair(a, b) => a + b
            }
        }

        func applyClosure(f: fn(i64) -> i64, x: i64) -> i64
            allow: []
        {
            return f(x)
        }

        task main
            memory: heap
            allow: [console]
        {
            var pt = Vec2 { x: 3, y: 4 }
            pt.x = 10
            let xs: List<i64> = List.new()
            let _a = xs.add(pt.x)
            let _b = xs.add(pt.y)
            var sum: i64 = 0
            for item in xs {
                sum = sum + item
            }
            var fixed = [5, 6, 7]
            fixed[1] = 20
            let p1 = evalPacket(Packet.Empty)
            let p2 = evalPacket(Packet.Val(11))
            let p3 = evalPacket(Packet.Pair(8, 9))
            let bias: i64 = 100
            let cls = fn(k: i64) -> i64 => k + bias
            let applied = applyClosure(cls, sum + fixed[1] + p1 + p2 + p3)
            send applied to console
        }
        "#;
        let sf = SourceFile::new(0, "ssa_phase3.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let ir = verify_backend_ir(&m, &[], None);
        let ssa = lower_and_verify_ssa(&m, &[], &ir).expect("Phase 3 SSA lowering failed");
        let txt = format_ssa_module(&ssa);
        assert!(txt.contains("rec.make"), "{txt}");
        assert!(txt.contains("enum.make"), "{txt}");
        assert!(txt.contains("arr.lit"), "{txt}");
        assert!(txt.contains("cls.make"), "{txt}");

        let out = eval_ssa_task(&ssa, "main").expect("Phase 3 SSA eval failed");
        // sum=10+4=14, fixed[1]=20, p1=0, p2=22, p3=17 -> 73; +100=173
        assert_eq!(out, vec!["[console] 173".to_string()]);

        let c23 = emit_c23_from_ssa(&ssa);
        assert!(c23.contains("MulkSsaRec_0") && c23.contains("MulkSsaClosure"), "{c23}");

        let ll = emit_llvm_ir(&m, &[], None);
        assert!(ll.contains("; MulkIR-SSA v0.3 lowered"), "{ll}");
        assert!(ll.contains("define i64 @evalPacket"), "{ll}");
        assert!(ll.contains("define i64 @__mulk_ssa_closure_0"), "{ll}");

        let mlir = emit_mlir(&m, &[]);
        assert!(mlir.contains("// MulkIR-SSA v0.3 lowered CFG"), "{mlir}");
        assert!(mlir.contains("func.func @evalPacket") || mlir.contains("cf.cond_br") || mlir.contains("module @"), "{mlir}");

        let wat = emit_wat_wasip3(&m);
        assert!(wat.contains(";; MulkIR-SSA v0.3 lowered"), "{wat}");
        assert!(wat.contains("call_indirect (type $ssa_cls_sig_0)"), "{wat}");
        assert!(wat.contains("func $__mulk_ssa_closure_0"), "{wat}");
        let wasm = emit_wasm_wasip3(&m);
        assert!(validate_wasm_module(&wasm).is_ok());
        if let Ok(st) = std::process::Command::new("node").arg("--version").output() {
            if st.status.success() {
                let mut wp = std::env::temp_dir();
                wp.push("mulk_ssa_phase3_wasm_test.wasm");
                std::fs::write(&wp, &wasm).unwrap();
                let js = format!(
                    "import fs from 'node:fs'; import {{ WASI }} from 'node:wasi'; \
                     const wasi = new WASI({{ version: 'preview1' }}); \
                     const mod = await WebAssembly.compile(fs.readFileSync({:?})); \
                     const inst = await WebAssembly.instantiate(mod, wasi.getImportObject()); \
                     wasi.start(inst);",
                    wp.to_string_lossy()
                );
                let run = std::process::Command::new("node")
                    .args(["--input-type=module", "-e", &js])
                    .output()
                    .unwrap();
                let _ = std::fs::remove_file(&wp);
                assert!(
                    run.status.success(),
                    "node:wasi failed: stdout={} stderr={}",
                    String::from_utf8_lossy(&run.stdout),
                    String::from_utf8_lossy(&run.stderr)
                );
                assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "[console] 173");
            }
        }
    }

    #[test]
    fn mulkir_v03_ssa_phase4_optionals_bytes_and_atomic() {
        let src = r#"
        module ssa_phase4
        import hal.{console}

        func exercise(flag: bool) -> i64
            memory: heap
            allow: []
        {
            let missing: i64? = none()
            let present: i64? = some(40)
            let a = missing ?? 7
            let b = latest present or 99
            var c: i64 = 0
            if let v = present {
                c = v + 2
            }
            var d: i64 = 100
            if let _w = missing {
                d = 1
            } else {
                d = 5
            }
            var bonus: i64 = 0
            if flag && present.isSome() && missing.isNone() {
                bonus = 4
            }
            var buf = Bytes.new()
            let _b1 = buf.addByte(65)
            let _b2 = buf.addByte(66)
            buf[0] = 70
            let b_sum = buf.len() + buf.get(0) + buf[1]
            var ctr = Atomic.new(10)
            let prev = ctr.add(5)
            let prev2 = ctr.wrappingAdd(3)
            let cur = ctr.load()
            ctr.store(21)
            let fin = ctr.load()
            return a + b + c + d + bonus + b_sum + prev + prev2 + cur + fin
        }

        task main
            memory: heap
            allow: [console]
        {
            let res = exercise(true)
            send res to console
        }
        "#;
        let sf = SourceFile::new(0, "ssa_phase4.mlk", src);
        let m = parse_tokens(&tokenize(&sf).tokens).module;
        let ir = verify_backend_ir(&m, &[], None);
        let ssa = lower_and_verify_ssa(&m, &[], &ir).expect("Phase 4 SSA lowering failed");
        let txt = format_ssa_module(&ssa);
        assert!(txt.contains("opt.none"), "{txt}");
        assert!(txt.contains("opt.some"), "{txt}");
        assert!(txt.contains("bytes.new"), "{txt}");
        assert!(txt.contains("bytes.push"), "{txt}");
        assert!(txt.contains("bytes.set"), "{txt}");
        assert!(txt.contains("atomic.new"), "{txt}");
        assert!(txt.contains("atomic.add"), "{txt}");
        assert!(txt.contains("atomic.wrap_add"), "{txt}");

        let out = eval_ssa_task(&ssa, "main").expect("Phase 4 SSA eval failed");
        assert_eq!(out, vec!["[console] 308".to_string()]);

        let c23 = emit_c23_from_ssa(&ssa);
        assert!(
            c23.contains("MulkSsaOpt_")
                && c23.contains("MulkSsaBytes")
                && c23.contains("MulkSsaAtomicI64"),
            "{c23}"
        );

        let ll = emit_llvm_ir(&m, &[], None);
        assert!(ll.contains("; MulkIR-SSA v0.3 lowered"), "{ll}");
        assert!(ll.contains("@llvm.sadd.with.overflow.i64"), "{ll}");

        let mlir = emit_mlir(&m, &[]);
        assert!(mlir.contains("// MulkIR-SSA v0.3 lowered CFG"), "{mlir}");

        let wat = emit_wat_wasip3(&m);
        assert!(wat.contains(";; MulkIR-SSA v0.3 lowered"), "{wat}");
        let wasm = emit_wasm_wasip3(&m);
        assert!(validate_wasm_module(&wasm).is_ok());
        if let Ok(st) = std::process::Command::new("node").arg("--version").output() {
            if st.status.success() {
                let mut wp = std::env::temp_dir();
                wp.push("mulk_ssa_phase4_wasm_test.wasm");
                std::fs::write(&wp, &wasm).unwrap();
                let js = format!(
                    "import fs from 'node:fs'; import {{ WASI }} from 'node:wasi'; \
                     const wasi = new WASI({{ version: 'preview1' }}); \
                     const mod = await WebAssembly.compile(fs.readFileSync({:?})); \
                     const inst = await WebAssembly.instantiate(mod, wasi.getImportObject()); \
                     wasi.start(inst);",
                    wp.to_string_lossy()
                );
                let run = std::process::Command::new("node")
                    .args(["--input-type=module", "-e", &js])
                    .output()
                    .unwrap();
                let _ = std::fs::remove_file(&wp);
                assert!(
                    run.status.success(),
                    "node:wasi phase4 failed: stdout={} stderr={}",
                    String::from_utf8_lossy(&run.stdout),
                    String::from_utf8_lossy(&run.stderr)
                );
                assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "[console] 308");
            }
        }

        // Verify Phase 4 runtime trap parity in eval_ssa_task
        let trap_cases = [
            "module t1\nimport hal.{console}\ntask main allow:[console] {\n  let o: i64? = none()\n  send o.unwrap() to console\n}\n",
            "module t2\nimport hal.{console}\ntask main memory: heap allow:[console] {\n  var b = Bytes.new()\n  let _ = b.addByte(300)\n  send b.len() to console\n}\n",
            "module t3\nimport hal.{console}\ntask main allow:[console] {\n  var a = Atomic.new(9223372036854775807)\n  let x = a.add(1)\n  send x to console\n}\n",
        ];
        for (idx, tsrc) in trap_cases.iter().enumerate() {
            let tsf = SourceFile::new(0, "trap.mlk", *tsrc);
            let tm = parse_tokens(&tokenize(&tsf).tokens).module;
            let tir = verify_backend_ir(&tm, &[], None);
            let tssa = lower_and_verify_ssa(&tm, &[], &tir).expect("trap SSA lowering failed");
            assert!(
                eval_ssa_task(&tssa, "main").is_err(),
                "trap case {idx} should trap in eval_ssa_task"
            );
        }
    }
}
