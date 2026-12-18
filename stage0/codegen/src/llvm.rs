use std::collections::{HashMap, HashSet};

use mulk_ast::*;

use crate::ir::{verify_backend_ir, IrModule, IrType};
use crate::ssa::{
    lower_and_verify_ssa, SsaBinOp, SsaFunction, SsaInstr, SsaModule, SsaReg, SsaTerm, SsaType,
    SsaUnaryOp,
};

pub fn resolve_target_triple(target: Option<&str>) -> &'static str {
    match target {
        Some("x86_64-linux") | Some("x86_64-unknown-linux-gnu") => "x86_64-unknown-linux-gnu",
        Some("aarch64-linux") | Some("aarch64-unknown-linux-gnu") => "aarch64-unknown-linux-gnu",
        Some("x86_64-linux-musl") | Some("x86_64-unknown-linux-musl") => "x86_64-unknown-linux-musl",
        Some("aarch64-linux-musl") | Some("aarch64-unknown-linux-musl") => "aarch64-unknown-linux-musl",
        Some("x86_64-freebsd") | Some("x86_64-unknown-freebsd") => "x86_64-unknown-freebsd",
        Some("aarch64-freebsd") | Some("aarch64-unknown-freebsd") => "aarch64-unknown-freebsd",
        Some("x86_64-windows") | Some("x86_64-pc-windows-msvc") => "x86_64-pc-windows-msvc",
        Some("x86_64-windows-gnu") | Some("x86_64-pc-windows-gnu") => "x86_64-pc-windows-gnu",
        Some("aarch64-windows") | Some("aarch64-pc-windows-msvc") => "aarch64-pc-windows-msvc",
        Some("aarch64-windows-gnu") | Some("aarch64-pc-windows-gnu") => "aarch64-pc-windows-gnu",
        Some("thumbv8m") | Some("thumbv8m.main-none-eabi") => "thumbv8m.main-none-eabi",
        Some("riscv32") | Some("riscv32-unknown-none-elf") => "riscv32-unknown-none-elf",
        Some("riscv64") | Some("riscv64-unknown-linux-gnu") => "riscv64-unknown-linux-gnu",
        Some("wasm32") | Some("wasm32-wasi") | Some("wasm32-wasip1") | Some("wasm32-wasip2") | Some("wasm32-wasip3") => "wasm32-wasip3",
        Some("aarch64-macos") | Some("arm64-apple-darwin") => "arm64-apple-darwin",
        Some("x86_64-macos") | Some("x86_64-apple-darwin") => "x86_64-apple-darwin",
        Some("universal-macos") | Some("universal-apple-darwin") => "universal-apple-darwin",
        _ => {
            if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                "arm64-apple-darwin"
            } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
                "x86_64-apple-darwin"
            } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
                "aarch64-pc-windows-msvc"
            } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
                "x86_64-pc-windows-msvc"
            } else if cfg!(all(target_os = "freebsd", target_arch = "aarch64")) {
                "aarch64-unknown-freebsd"
            } else if cfg!(all(target_os = "freebsd", target_arch = "x86_64")) {
                "x86_64-unknown-freebsd"
            } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LlType {
    I64,
    F64,
    I1,
    Ptr,
    Own(Box<LlType>),
    Opt(Box<LlType>),
    Fn(Vec<LlType>, Box<LlType>),
    Struct(String),
    Enum(String),
    List(Box<LlType>),
    Map(Box<LlType>, Box<LlType>),
    Set(Box<LlType>),
    TextBuf,
    Bytes,
    Lock(Box<LlType>),
    ReadWrite(Box<LlType>),
    Atomic(Box<LlType>),
    Void,
}

impl LlType {
    fn as_ll(&self) -> String {
        match self {
            LlType::I64 => "i64".to_string(),
            LlType::F64 => "double".to_string(),
            LlType::I1 => "i1".to_string(),
            LlType::Ptr
            | LlType::Own(_)
            | LlType::List(_)
            | LlType::Map(_, _)
            | LlType::Set(_)
            | LlType::TextBuf
            | LlType::Bytes
            | LlType::Lock(_)
            | LlType::ReadWrite(_)
            | LlType::Atomic(_) => "ptr".to_string(),
            LlType::Opt(_) => "%MulkOpt".to_string(),
            LlType::Fn(_, _) => "%MulkFn".to_string(),
            LlType::Struct(n) => format!("%Rec_{}", n),
            LlType::Enum(n) => format!("%Enum_{}", n),
            LlType::Void => "void".to_string(),
        }
    }

    fn zero_lit(&self) -> &'static str {
        match self {
            LlType::I64 => "0",
            LlType::F64 => "0.0",
            LlType::I1 => "false",
            LlType::Ptr
            | LlType::Own(_)
            | LlType::List(_)
            | LlType::Map(_, _)
            | LlType::Set(_)
            | LlType::TextBuf
            | LlType::Bytes
            | LlType::Lock(_)
            | LlType::ReadWrite(_)
            | LlType::Atomic(_) => "null",
            LlType::Opt(_) | LlType::Fn(_, _) | LlType::Struct(_) | LlType::Enum(_) => {
                "zeroinitializer"
            }
            LlType::Void => "",
        }
    }

    fn mangle_suffix(&self) -> String {
        match self {
            LlType::I64 => "i64".to_string(),
            LlType::F64 => "f64".to_string(),
            LlType::I1 => "bool".to_string(),
            LlType::Ptr => "str".to_string(),
            LlType::Own(inner) => format!("own_{}", inner.mangle_suffix()),
            LlType::Opt(inner) => format!("opt_{}", inner.mangle_suffix()),
            LlType::Fn(_, r) => format!("fn_{}", r.mangle_suffix()),
            LlType::Struct(n) | LlType::Enum(n) => n.clone(),
            LlType::List(e) => format!("list_{}", e.mangle_suffix()),
            LlType::Map(k, v) => format!("map_{}_{}", k.mangle_suffix(), v.mangle_suffix()),
            LlType::Set(e) => format!("set_{}", e.mangle_suffix()),
            LlType::TextBuf => "textbuf".to_string(),
            LlType::Bytes => "bytes".to_string(),
            LlType::Lock(v) => format!("lock_{}", v.mangle_suffix()),
            LlType::ReadWrite(v) => format!("rw_{}", v.mangle_suffix()),
            LlType::Atomic(v) => format!("atom_{}", v.mangle_suffix()),
            LlType::Void => "void".to_string(),
        }
    }
}

fn from_ir_type(t: &IrType) -> LlType {
    match t {
        IrType::I64 => LlType::I64,
        IrType::F64 => LlType::F64,
        IrType::Bool => LlType::I1,
        IrType::Str => LlType::Ptr,
        IrType::Void => LlType::Void,
        IrType::Struct(n) => LlType::Struct(n.clone()),
        IrType::Enum(n) => LlType::Enum(n.clone()),
        IrType::List(e) => LlType::List(Box::new(from_ir_type(e))),
        IrType::Map(k, v) => LlType::Map(Box::new(from_ir_type(k)), Box::new(from_ir_type(v))),
        IrType::Set(e) => LlType::Set(Box::new(from_ir_type(e))),
        IrType::TextBuf => LlType::TextBuf,
        IrType::Bytes => LlType::Bytes,
        IrType::Lock(v) => LlType::Lock(Box::new(from_ir_type(v))),
        IrType::ReadWrite(v) => LlType::ReadWrite(Box::new(from_ir_type(v))),
        IrType::Atomic(v) => LlType::Atomic(Box::new(from_ir_type(v))),
        IrType::Closure(ps, r) => LlType::Fn(
            ps.iter().map(from_ir_type).collect(),
            Box::new(from_ir_type(r)),
        ),
        IrType::Opt(inner) => LlType::Opt(Box::new(from_ir_type(inner))),
    }
}

pub fn try_emit_llvm_ir(
    main_module: &Module,
    imported_modules: &[Module],
    target: Option<&str>,
) -> Result<String, Vec<String>> {
    let ir = verify_backend_ir(main_module, imported_modules, target);
    let ssa = lower_and_verify_ssa(main_module, imported_modules, &ir)?;
    let mut e = LlvmGen {
        out: String::new(),
        globals: String::new(),
        extra_defs: String::new(),
        extra_fns: String::new(),
        tmp: 0,
        lbl: 0,
        clo_id: 0,
        par_id: 0,
        locals: HashMap::new(),
        fn_sigs: HashMap::new(),
        fn_params: HashMap::new(),
        fn_edit_flags: HashMap::new(),
        records: HashMap::new(),
        enums: HashMap::new(),
        generic_enums: HashMap::new(),
        enum_variants: HashMap::new(),
        enum_variant_field_tys: HashMap::new(),
        generic_funcs: HashMap::new(),
        impl_methods: HashMap::new(),
        mono_emitted: HashSet::new(),
        active_tparam_subst: HashMap::new(),
        expected_enum_name: None,
        loop_stack: Vec::new(),
        cleanup_frames: Vec::new(),
        loop_cleanup_depths: Vec::new(),
        current_ret_ty: LlType::Void,
        needs_alloc: false,
        needs_arith_rt: false,
        needs_str_rt: false,
        needs_list_rt: false,
        needs_map_rt: false,
        needs_set_rt: false,
        needs_textbuf_rt: false,
        needs_lock_rt: false,
        needs_rw_rt: false,
        needs_atom_rt: false,
        needs_pthread: false,
        needs_within_rt: false,
        needs_race_rt: false,
        target_clock_id: 1,
        is_windows: false,
        ssa,
        errors: Vec::new(),
    };
    e.emit(&ir, main_module, imported_modules);
    if e.errors.is_empty() {
        Ok(e.out)
    } else {
        Err(e.errors)
    }
}

pub fn emit_llvm_ir(
    main_module: &Module,
    imported_modules: &[Module],
    target: Option<&str>,
) -> String {
    try_emit_llvm_ir(main_module, imported_modules, target)
        .unwrap_or_else(|errs| panic!("LLVM backend error:\n{}", errs.join("\n")))
}

struct LlvmGen {
    out: String,
    globals: String,
    extra_defs: String,
    extra_fns: String,
    tmp: usize,
    lbl: usize,
    clo_id: usize,
    par_id: usize,
    locals: HashMap<String, (String, LlType)>,
    fn_sigs: HashMap<String, LlType>,
    fn_params: HashMap<String, Vec<LlType>>,
    fn_edit_flags: HashMap<String, Vec<bool>>,
    records: HashMap<String, Vec<(String, LlType)>>,
    enums: HashMap<String, Vec<String>>,
    generic_enums: HashMap<String, EnumDecl>,
    enum_variants: HashMap<String, (String, usize, bool)>,
    enum_variant_field_tys: HashMap<(String, usize), Vec<LlType>>,
    generic_funcs: HashMap<String, FuncDecl>,
    impl_methods: HashMap<(String, String), FuncDecl>,
    mono_emitted: HashSet<String>,
    active_tparam_subst: HashMap<String, LlType>,
    expected_enum_name: Option<String>,
    loop_stack: Vec<(String, String)>,
    cleanup_frames: Vec<Vec<(CleanupKind, Block)>>,
    loop_cleanup_depths: Vec<usize>,
    current_ret_ty: LlType,
    needs_alloc: bool,
    needs_arith_rt: bool,
    needs_str_rt: bool,
    needs_list_rt: bool,
    needs_map_rt: bool,
    needs_set_rt: bool,
    needs_textbuf_rt: bool,
    needs_lock_rt: bool,
    needs_rw_rt: bool,
    needs_atom_rt: bool,
    needs_pthread: bool,
    needs_within_rt: bool,
    needs_race_rt: bool,
    target_clock_id: i32,
    is_windows: bool,
    ssa: SsaModule,
    errors: Vec<String>,
}

impl LlvmGen {
    fn unsupported(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: LLVM backend does not support {} (line {})",
            what, line
        ));
    }

    fn unsupported_expr(&mut self, line: usize, what: &str) -> (String, LlType) {
        self.unsupported(line, what);
        ("0".to_string(), LlType::I64)
    }

    fn next_reg(&mut self) -> String {
        self.tmp += 1;
        format!("%r{}", self.tmp)
    }

    fn next_lbl(&mut self, prefix: &str) -> String {
        self.lbl += 1;
        format!("{}_{}", prefix, self.lbl)
    }

    fn emit_stderr_trap(&mut self, fmt_sym: &str, args_ir: &str) -> String {
        if self.is_windows {
            let buf = self.next_reg();
            let len = self.next_reg();
            let w = self.next_reg();
            format!(
                "  {buf} = alloca [256 x i8]\n  {len} = call i32 (ptr, i64, ptr, ...) @snprintf(ptr {buf}, i64 256, ptr {fmt_sym}, {args_ir})\n  {w} = call i32 @_write(i32 2, ptr {buf}, i32 {len})\n  call void @exit(i32 1)\n  unreachable\n"
            )
        } else {
            format!(
                "  call i32 (i32, ptr, ...) @dprintf(i32 2, ptr {fmt_sym}, {args_ir})\n  call void @exit(i32 1)\n  unreachable\n"
            )
        }
    }

    fn emit(&mut self, ir: &IrModule, main_module: &Module, imported_modules: &[Module]) {
        self.is_windows = ir.target_triple.contains("windows");
        self.target_clock_id = if ir.target_triple.contains("apple") {
            6
        } else if ir.target_triple.contains("freebsd") {
            4
        } else {
            1
        };
        self.out.push_str(&format!("; ModuleID = '{}'\n", ir.name));
        self.out
            .push_str(&format!("target triple = \"{}\"\n\n", ir.target_triple));

        // Common MulkIR structural types in LLVM IR
        self.out.push_str("%MulkOpt = type { i1, i64 }\n");
        self.out.push_str("%MulkFn = type { ptr, ptr }\n");
        self.out.push_str("%MulkList = type { ptr, i64, i64 }\n");
        self.out
            .push_str("%MulkMap = type { ptr, ptr, i64, i64, ptr }\n");
        self.out.push_str("%MulkSet = type { ptr, i64, i64 }\n");

        // Emit MulkIR record struct and enum tagged-union types
        let mut rec_names: Vec<&String> = ir.records.keys().collect();
        rec_names.sort();
        for rn in rec_names {
            let rdef = &ir.records[rn];
            let fields_ll: Vec<(String, LlType)> = rdef
                .fields
                .iter()
                .map(|(fnm, fty)| (fnm.clone(), from_ir_type(fty)))
                .collect();
            let ft_strs: Vec<String> = fields_ll.iter().map(|(_, t)| t.as_ll()).collect();
            self.out
                .push_str(&format!("%Rec_{} = type {{ {} }}\n", rn, ft_strs.join(", ")));
            self.records.insert(rn.clone(), fields_ll);
        }

        // Pre-seed generic & concrete enums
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

        let mut enum_names: Vec<&String> = ir.enums.keys().collect();
        enum_names.sort();
        for en in enum_names {
            let edef = &ir.enums[en];
            self.out
                .push_str(&format!("%Enum_{} = type {{ i64, i64 }}\n", en));
            let mut vnames = Vec::new();
            for (idx, (vn, pts)) in edef.variants.iter().enumerate() {
                vnames.push(vn.clone());
                self.enum_variants
                    .insert(format!("{}.{}", en, vn), (en.clone(), idx, !pts.is_empty()));
                self.enum_variants
                    .insert(vn.clone(), (en.clone(), idx, !pts.is_empty()));
                self.enum_variant_field_tys.insert(
                    (en.clone(), idx),
                    pts.iter().map(from_ir_type).collect(),
                );
            }
            self.enums.insert(en.clone(), vnames);
        }
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Record(r) => {
                        let f_ll: Vec<(String, LlType)> = r
                            .fields
                            .iter()
                            .map(|f| (f.name.clone(), self.map_type_expr(&f.ty)))
                            .collect();
                        self.records.insert(r.name.clone(), f_ll);
                    }
                    Item::Enum(e) if !e.type_params.is_empty() => {
                        self.generic_enums.insert(e.name.clone(), e.clone());
                    }
                    Item::Enum(e) => {
                        for (idx, v) in e.variants.iter().enumerate() {
                            let ftys: Vec<LlType> = v.fields.iter().map(|ft| self.map_type_expr(ft)).collect();
                            self.enum_variant_field_tys.insert((e.name.clone(), idx), ftys);
                        }
                    }
                    Item::Func(f) if !f.type_params.is_empty() => {
                        self.generic_funcs.insert(f.name.clone(), f.clone());
                    }
                    Item::Impl(im) => {
                        for meth in &im.methods {
                            self.impl_methods
                                .insert((im.target.name.clone(), meth.name.clone()), meth.clone());
                            let m_name = format!("{}_{}", im.target.name, meth.name);
                            let pts: Vec<LlType> =
                                meth.params.iter().map(|p| self.map_type_expr(&p.ty)).collect();
                            let edits: Vec<bool> = meth
                                .params
                                .iter()
                                .map(|p| p.mode == Some(OwnershipMode::Edit))
                                .collect();
                            let ret = meth
                                .return_type
                                .as_ref()
                                .map(|t| self.map_type_expr(t))
                                .unwrap_or(LlType::Void);
                            self.fn_sigs.insert(m_name.clone(), ret);
                            self.fn_params.insert(m_name.clone(), pts);
                            self.fn_edit_flags.insert(m_name, edits);
                        }
                    }
                    _ => {}
                }
            }
        }
        let type_defs_insert_pos = self.out.len();
        self.out.push('\n');

        self.out.push_str("declare i32 @puts(ptr)\n");
        self.out.push_str("declare i32 @printf(ptr, ...)\n");
        self.out.push_str("declare void @abort() noreturn\n");
        self.out.push_str("declare double @mulk_canbus_joint_angles()\n");
        self.out.push_str("declare double @mulk_aipolicy_predict(i64, double)\n");
        self.out.push_str("declare void @mulk_aead_chacha_seal()\n");
        let decls_insert_pos = self.out.len();

        self.globals.push_str(
            "@.console_pfx = private unnamed_addr constant [11 x i8] c\"[console] \\00\"\n",
        );
        self.globals.push_str(
            "@.fmt_i64 = private unnamed_addr constant [16 x i8] c\"[console] %lld\\0A\\00\"\n",
        );
        self.globals.push_str(
            "@.fmt_f64 = private unnamed_addr constant [16 x i8] c\"[console] %.3f\\0A\\00\"\n",
        );
        self.globals.push_str(
            "@.str_true = private unnamed_addr constant [15 x i8] c\"[console] true\\00\"\n",
        );
        self.globals.push_str(
            "@.str_false = private unnamed_addr constant [16 x i8] c\"[console] false\\00\"\n",
        );

        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Func(f) = item {
                    if f.type_params.is_empty() {
                        let pts: Vec<LlType> =
                            f.params.iter().map(|p| self.map_type_expr(&p.ty)).collect();
                        let edits: Vec<bool> = f
                            .params
                            .iter()
                            .map(|p| p.mode == Some(OwnershipMode::Edit))
                            .collect();
                        let ret = f
                            .return_type
                            .as_ref()
                            .map(|t| self.map_type_expr(t))
                            .unwrap_or(LlType::Void);
                        self.fn_sigs.insert(f.name.clone(), ret);
                        self.fn_params.insert(f.name.clone(), pts);
                        self.fn_edit_flags.insert(f.name.clone(), edits);
                    }
                }
            }
        }

        let bodies_start = self.out.len();
        let mut emitted_funcs = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Func(f) if f.type_params.is_empty() && emitted_funcs.insert(f.name.clone()) => {
                        let cname = f.name.clone();
                        self.emit_func(f, &cname);
                    }
                    Item::Impl(im) => {
                        for meth in &im.methods {
                            let mangled = format!("{}_{}", im.target.name, meth.name);
                            if meth.type_params.is_empty() && emitted_funcs.insert(mangled.clone()) {
                                self.emit_func(meth, &mangled);
                            }
                        }
                    }
                    _ => {}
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

        let mut cls_names: Vec<String> = self
            .ssa
            .funcs
            .iter()
            .filter(|(_, f)| f.is_closure)
            .map(|(n, _)| n.clone())
            .collect();
        cls_names.sort();
        for cname in cls_names {
            if let Some(ssa_fn) = self.ssa.func(&cname).cloned() {
                self.emit_ssa_function(&ssa_fn);
            }
        }

        self.out.push_str("define i32 @main() {\nentry:\n");
        if let Some(tname) = first_task {
            self.out
                .push_str(&format!("  call void @mulk_task_{}()\n", tname));
        }
        self.out.push_str("  ret i32 0\n}\n");

        // Append extra closure/monomorphized/parallel/container helpers cleanly
        let rt_helpers = self.build_runtime_helpers();
        self.out.push_str(&self.extra_fns);
        self.out.push_str(&rt_helpers);

        let rt_decls = self.build_runtime_decls();
        let extra_defs = std::mem::take(&mut self.extra_defs);
        let mut header_patch = String::new();
        if !self.globals.is_empty() {
            header_patch.push('\n');
            header_patch.push_str(&self.globals);
            header_patch.push('\n');
        }
        self.out
            .insert_str(bodies_start, &format!("{}{}", rt_decls, header_patch));
        let _ = decls_insert_pos;
        if !extra_defs.is_empty() {
            self.out.insert_str(type_defs_insert_pos, &extra_defs);
        }
    }

    fn build_runtime_decls(&self) -> String {
        let mut d = String::new();
        if self.needs_alloc
            || self.needs_list_rt
            || self.needs_map_rt
            || self.needs_set_rt
            || self.needs_textbuf_rt
            || self.needs_lock_rt
            || self.needs_rw_rt
            || self.needs_atom_rt
        {
            d.push_str("declare ptr @calloc(i64, i64)\n");
            d.push_str("declare ptr @realloc(ptr, i64)\n");
            d.push_str("declare void @free(ptr)\n");
        }
        let needs_str_helpers = self.needs_str_rt
            || self.needs_list_rt
            || self.needs_map_rt
            || self.needs_set_rt
            || self.needs_textbuf_rt;
        if needs_str_helpers {
            d.push_str("declare i32 @strcmp(ptr, ptr)\n");
            d.push_str("declare i64 @strlen(ptr)\n");
            d.push_str("declare ptr @memcpy(ptr, ptr, i64)\n");
            d.push_str("declare i32 @snprintf(ptr, i64, ptr, ...)\n");
        }
        if self.needs_arith_rt {
            if self.is_windows {
                if !needs_str_helpers {
                    d.push_str("declare i32 @snprintf(ptr, i64, ptr, ...)\n");
                }
                d.push_str("declare i32 @_write(i32, ptr, i32)\n");
            } else {
                d.push_str("declare i32 @dprintf(i32, ptr, ...)\n");
            }
            d.push_str("declare void @exit(i32) noreturn\n");
            d.push_str("declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)\n");
            d.push_str("declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)\n");
            d.push_str("declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)\n");
        }
        if self.needs_pthread || self.needs_lock_rt || self.needs_rw_rt {
            d.push_str("declare i32 @pthread_create(ptr, ptr, ptr, ptr)\n");
            d.push_str("declare i32 @pthread_join(ptr, ptr)\n");
            d.push_str("declare i32 @pthread_mutex_init(ptr, ptr)\n");
            d.push_str("declare i32 @pthread_mutex_lock(ptr)\n");
            d.push_str("declare i32 @pthread_mutex_unlock(ptr)\n");
            d.push_str("declare i32 @pthread_rwlock_init(ptr, ptr)\n");
            d.push_str("declare i32 @pthread_rwlock_rdlock(ptr)\n");
            d.push_str("declare i32 @pthread_rwlock_wrlock(ptr)\n");
            d.push_str("declare i32 @pthread_rwlock_unlock(ptr)\n");
        }
        if self.needs_within_rt {
            if self.is_windows {
                d.push_str("declare i64 @GetTickCount64()\n");
            } else {
                d.push_str("declare i32 @clock_gettime(i32, ptr)\n");
            }
        }
        d
    }

    fn build_runtime_helpers(&self) -> String {
        let mut h = String::new();
        if self.needs_within_rt {
            h.push_str("@mulk_last_within_ok = internal global i8 1, align 1\n");
            if self.is_windows {
                h.push_str(
                    r#"
define internal i64 @__mulk_now_ns() {
entry:
  %ms = call i64 @GetTickCount64()
  %ns = mul i64 %ms, 1000000
  ret i64 %ns
}
"#,
                );
            } else {
                h.push_str(&format!(
                    r#"
define internal i64 @__mulk_now_ns() {{
entry:
  %ts = alloca {{ i64, i64 }}
  call i32 @clock_gettime(i32 {}, ptr %ts)
  %sp = getelementptr inbounds {{ i64, i64 }}, ptr %ts, i32 0, i32 0
  %np = getelementptr inbounds {{ i64, i64 }}, ptr %ts, i32 0, i32 1
  %s = load i64, ptr %sp
  %n = load i64, ptr %np
  %sn = mul i64 %s, 1000000000
  %tot = add i64 %sn, %n
  ret i64 %tot
}}
"#,
                    self.target_clock_id
                ));
            }
        }
        if self.needs_race_rt {
            h.push_str("@mulk_last_race_winner = internal global i64 -1, align 8\n");
            h.push_str("@mulk_race_done_flag = internal global i8 0, align 1\n");
        }
        if self.needs_arith_rt {
            h.push_str(
                r#"
@.mulk_ovf_fmt = private unnamed_addr constant [51 x i8] c"panic: signed integer overflow in `%s` at line %d\0A\00"
@.mulk_neg_fmt = private unnamed_addr constant [56 x i8] c"panic: signed integer overflow in unary `-` at line %d\0A\00"
@.mulk_div_fmt = private unnamed_addr constant [44 x i8] c"panic: integer division by zero at line %d\0A\00"
@.mulk_op_add = private unnamed_addr constant [2 x i8] c"+\00"
@.mulk_op_sub = private unnamed_addr constant [2 x i8] c"-\00"
@.mulk_op_mul = private unnamed_addr constant [2 x i8] c"*\00"
@.mulk_op_div = private unnamed_addr constant [2 x i8] c"/\00"
"#,
            );
        }
        let need_eq = self.needs_list_rt || self.needs_map_rt || self.needs_set_rt;
        if need_eq {
            h.push_str(
                r#"
define internal i1 @__mulk_eq(i64 %a, i64 %b, i1 %is_str) {
entry:
  br i1 %is_str, label %s, label %n
s:
  %pa = inttoptr i64 %a to ptr
  %pb = inttoptr i64 %b to ptr
  %cmp = call i32 @strcmp(ptr %pa, ptr %pb)
  %sr = icmp eq i32 %cmp, 0
  ret i1 %sr
n:
  %ir = icmp eq i64 %a, %b
  ret i1 %ir
}
"#,
            );
        }
        if self.needs_list_rt {
            h.push_str(
                r#"
define internal ptr @__mulk_list_new() {
entry:
  %p = call ptr @calloc(i64 1, i64 24)
  ret ptr %p
}

define internal void @__mulk_list_add(ptr %l, i64 %v) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %cap_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 2
  %len = load i64, ptr %len_p
  %cap = load i64, ptr %cap_p
  %full = icmp sge i64 %len, %cap
  br i1 %full, label %grow, label %write
grow:
  %is0 = icmp eq i64 %cap, 0
  %dcap = mul i64 %cap, 2
  %ncap = select i1 %is0, i64 8, i64 %dcap
  %data_p0 = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %old = load ptr, ptr %data_p0
  %bytes = mul i64 %ncap, 8
  %ndata = call ptr @realloc(ptr %old, i64 %bytes)
  store ptr %ndata, ptr %data_p0
  store i64 %ncap, ptr %cap_p
  br label %write
write:
  %data_p1 = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p1
  %slot = getelementptr inbounds i64, ptr %data, i64 %len
  store i64 %v, ptr %slot
  %nlen = add i64 %len, 1
  store i64 %nlen, ptr %len_p
  ret void
}

define internal i64 @__mulk_list_get(ptr %l, i64 %idx) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %len = load i64, ptr %len_p
  %neg = icmp slt i64 %idx, 0
  %oob = icmp sge i64 %idx, %len
  %bad = or i1 %neg, %oob
  br i1 %bad, label %trap, label %ok
trap:
  call void @abort()
  unreachable
ok:
  %data_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p
  %slot = getelementptr inbounds i64, ptr %data, i64 %idx
  %val = load i64, ptr %slot
  ret i64 %val
}

define internal void @__mulk_list_set(ptr %l, i64 %idx, i64 %v) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %len = load i64, ptr %len_p
  %neg = icmp slt i64 %idx, 0
  %oob = icmp sge i64 %idx, %len
  %bad = or i1 %neg, %oob
  br i1 %bad, label %trap, label %ok
trap:
  call void @abort()
  unreachable
ok:
  %data_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p
  %slot = getelementptr inbounds i64, ptr %data, i64 %idx
  store i64 %v, ptr %slot
  ret void
}

define internal %MulkOpt @__mulk_list_pop(ptr %l) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %len = load i64, ptr %len_p
  %empty = icmp sle i64 %len, 0
  br i1 %empty, label %none_bb, label %some_bb
none_bb:
  ret %MulkOpt zeroinitializer
some_bb:
  %nlen = sub i64 %len, 1
  store i64 %nlen, ptr %len_p
  %data_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p
  %slot = getelementptr inbounds i64, ptr %data, i64 %nlen
  %val = load i64, ptr %slot
  %o1 = insertvalue %MulkOpt zeroinitializer, i1 true, 0
  %o2 = insertvalue %MulkOpt %o1, i64 %val, 1
  ret %MulkOpt %o2
}

define internal i1 @__mulk_list_has(ptr %l, i64 %v, i1 %is_str) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %len = load i64, ptr %len_p
  %data_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p
  %ip = alloca i64
  store i64 0, ptr %ip
  br label %loop
loop:
  %i = load i64, ptr %ip
  %cond = icmp slt i64 %i, %len
  br i1 %cond, label %body, label %miss
body:
  %slot = getelementptr inbounds i64, ptr %data, i64 %i
  %elem = load i64, ptr %slot
  %eq = call i1 @__mulk_eq(i64 %elem, i64 %v, i1 %is_str)
  br i1 %eq, label %hit, label %next
hit:
  ret i1 true
next:
  %ni = add i64 %i, 1
  store i64 %ni, ptr %ip
  br label %loop
miss:
  ret i1 false
}

define internal i64 @__mulk_list_len(ptr %l) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  %len = load i64, ptr %len_p
  ret i64 %len
}

define internal void @__mulk_list_clear(ptr %l) {
entry:
  %len_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 1
  store i64 0, ptr %len_p
  ret void
}

define internal void @__mulk_list_free(ptr %l) {
entry:
  %data_p = getelementptr inbounds %MulkList, ptr %l, i32 0, i32 0
  %data = load ptr, ptr %data_p
  call void @free(ptr %data)
  call void @free(ptr %l)
  ret void
}
"#,
            );
        }
        if self.needs_map_rt {
            h.push_str(
                r#"
define internal i64 @__mulk_map_hash(i64 %k, i1 %is_str) alwaysinline {
entry:
  br i1 %is_str, label %str_h, label %int_h
str_h:
  %sp = inttoptr i64 %k to ptr
  %hp = alloca i64
  store i64 -3750763034362895579, ptr %hp
  %ip = alloca i64
  store i64 0, ptr %ip
  br label %sloop
sloop:
  %si = load i64, ptr %ip
  %cp = getelementptr inbounds i8, ptr %sp, i64 %si
  %cb = load i8, ptr %cp
  %z = icmp eq i8 %cb, 0
  br i1 %z, label %sdone, label %sstep
sstep:
  %ch = load i64, ptr %hp
  %cb64 = zext i8 %cb to i64
  %xh = xor i64 %ch, %cb64
  %nh = mul i64 %xh, 1099511628211
  store i64 %nh, ptr %hp
  %nsi = add i64 %si, 1
  store i64 %nsi, ptr %ip
  br label %sloop
sdone:
  %fh = load i64, ptr %hp
  ret i64 %fh
int_h:
  %s1 = lshr i64 %k, 30
  %x1 = xor i64 %k, %s1
  %m1 = mul i64 %x1, -4658895280553007687
  %s2 = lshr i64 %m1, 27
  %x2 = xor i64 %m1, %s2
  ret i64 %x2
}

define internal ptr @__mulk_map_new() {
entry:
  %p = call ptr @calloc(i64 1, i64 40)
  ret ptr %p
}

define internal void @__mulk_map_rehash(ptr %m, i64 %ncap, i1 %is_str) {
entry:
  %nk = call ptr @calloc(i64 %ncap, i64 8)
  %nv = call ptr @calloc(i64 %ncap, i64 8)
  %ns = call ptr @calloc(i64 %ncap, i64 1)
  %kp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 0
  %vp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 1
  %cap_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 3
  %sp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 4
  %ok = load ptr, ptr %kp_p
  %ov = load ptr, ptr %vp_p
  %ocap = load i64, ptr %cap_p
  %os = load ptr, ptr %sp_p
  %mask = sub i64 %ncap, 1
  %ip = alloca i64
  store i64 0, ptr %ip
  br label %rloop
rloop:
  %i = load i64, ptr %ip
  %cond = icmp slt i64 %i, %ocap
  br i1 %cond, label %rbody, label %rdone
rbody:
  %osp = getelementptr inbounds i8, ptr %os, i64 %i
  %ost = load i8, ptr %osp
  %occ = icmp eq i8 %ost, 1
  br i1 %occ, label %rmove, label %rnext
rmove:
  %okp = getelementptr inbounds i64, ptr %ok, i64 %i
  %ovp = getelementptr inbounds i64, ptr %ov, i64 %i
  %mk = load i64, ptr %okp
  %mv = load i64, ptr %ovp
  %h0 = call i64 @__mulk_map_hash(i64 %mk, i1 %is_str)
  %idxp = alloca i64
  %idx0 = and i64 %h0, %mask
  store i64 %idx0, ptr %idxp
  br label %ploop
ploop:
  %pidx = load i64, ptr %idxp
  %nsp = getelementptr inbounds i8, ptr %ns, i64 %pidx
  %nst = load i8, ptr %nsp
  %nocc = icmp eq i8 %nst, 1
  br i1 %nocc, label %pnext, label %pwrite
pnext:
  %p1 = add i64 %pidx, 1
  %p2 = and i64 %p1, %mask
  store i64 %p2, ptr %idxp
  br label %ploop
pwrite:
  %nkp = getelementptr inbounds i64, ptr %nk, i64 %pidx
  %nvp = getelementptr inbounds i64, ptr %nv, i64 %pidx
  store i64 %mk, ptr %nkp
  store i64 %mv, ptr %nvp
  store i8 1, ptr %nsp
  br label %rnext
rnext:
  %ni = add i64 %i, 1
  store i64 %ni, ptr %ip
  br label %rloop
rdone:
  call void @free(ptr %ok)
  call void @free(ptr %ov)
  call void @free(ptr %os)
  store ptr %nk, ptr %kp_p
  store ptr %nv, ptr %vp_p
  store ptr %ns, ptr %sp_p
  store i64 %ncap, ptr %cap_p
  ret void
}

define internal i64 @__mulk_map_find(ptr %m, i64 %k, i1 %is_str) {
entry:
  %cap_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 3
  %cap = load i64, ptr %cap_p
  %empty_m = icmp sle i64 %cap, 0
  br i1 %empty_m, label %miss, label %start
start:
  %kp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 0
  %sp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 4
  %keys = load ptr, ptr %kp_p
  %states = load ptr, ptr %sp_p
  %mask = sub i64 %cap, 1
  %h = call i64 @__mulk_map_hash(i64 %k, i1 %is_str)
  %idx0 = and i64 %h, %mask
  %idxp = alloca i64
  %cntp = alloca i64
  store i64 %idx0, ptr %idxp
  store i64 0, ptr %cntp
  br label %loop
loop:
  %cnt = load i64, ptr %cntp
  %cond = icmp slt i64 %cnt, %cap
  br i1 %cond, label %body, label %miss
body:
  %idx = load i64, ptr %idxp
  %st_p = getelementptr inbounds i8, ptr %states, i64 %idx
  %st = load i8, ptr %st_p
  %is0 = icmp eq i8 %st, 0
  br i1 %is0, label %miss, label %chk
chk:
  %is1 = icmp eq i8 %st, 1
  br i1 %is1, label %cmpk, label %next
cmpk:
  %slot = getelementptr inbounds i64, ptr %keys, i64 %idx
  %ck = load i64, ptr %slot
  %eq = call i1 @__mulk_eq(i64 %ck, i64 %k, i1 %is_str)
  br i1 %eq, label %hit, label %next
hit:
  ret i64 %idx
next:
  %nidx = add i64 %idx, 1
  %midx = and i64 %nidx, %mask
  store i64 %midx, ptr %idxp
  %ncnt = add i64 %cnt, 1
  store i64 %ncnt, ptr %cntp
  br label %loop
miss:
  ret i64 -1
}

define internal void @__mulk_map_set(ptr %m, i64 %k, i64 %v, i1 %is_str) {
entry:
  %len_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 2
  %cap_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 3
  %len0 = load i64, ptr %len_p
  %cap0 = load i64, ptr %cap_p
  %l2 = mul i64 %len0, 2
  %full = icmp sge i64 %l2, %cap0
  br i1 %full, label %grow, label %probe_init
grow:
  %is0 = icmp eq i64 %cap0, 0
  %dcap = mul i64 %cap0, 2
  %ncap = select i1 %is0, i64 16, i64 %dcap
  call void @__mulk_map_rehash(ptr %m, i64 %ncap, i1 %is_str)
  br label %probe_init
probe_init:
  %cap = load i64, ptr %cap_p
  %mask = sub i64 %cap, 1
  %kp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 0
  %vp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 1
  %sp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 4
  %keys = load ptr, ptr %kp_p
  %vals = load ptr, ptr %vp_p
  %states = load ptr, ptr %sp_p
  %h = call i64 @__mulk_map_hash(i64 %k, i1 %is_str)
  %idx0 = and i64 %h, %mask
  %idxp = alloca i64
  %tombp = alloca i64
  store i64 %idx0, ptr %idxp
  store i64 -1, ptr %tombp
  br label %loop
loop:
  %idx = load i64, ptr %idxp
  %stp = getelementptr inbounds i8, ptr %states, i64 %idx
  %st = load i8, ptr %stp
  %eqz = icmp eq i8 %st, 0
  br i1 %eqz, label %ins, label %chk_tomb
chk_tomb:
  %eq2 = icmp eq i8 %st, 2
  br i1 %eq2, label %rec_tomb, label %chk_eq
rec_tomb:
  %ct = load i64, ptr %tombp
  %has_t = icmp sge i64 %ct, 0
  br i1 %has_t, label %step, label %set_t
set_t:
  store i64 %idx, ptr %tombp
  br label %step
chk_eq:
  %kslot = getelementptr inbounds i64, ptr %keys, i64 %idx
  %ck = load i64, ptr %kslot
  %same = call i1 @__mulk_eq(i64 %ck, i64 %k, i1 %is_str)
  br i1 %same, label %upd, label %step
upd:
  %vslot0 = getelementptr inbounds i64, ptr %vals, i64 %idx
  store i64 %v, ptr %vslot0
  ret void
step:
  %nidx = add i64 %idx, 1
  %midx = and i64 %nidx, %mask
  store i64 %midx, ptr %idxp
  br label %loop
ins:
  %ft = load i64, ptr %tombp
  %use_t = icmp sge i64 %ft, 0
  %dst = select i1 %use_t, i64 %ft, i64 %idx
  %dkp = getelementptr inbounds i64, ptr %keys, i64 %dst
  %dvp = getelementptr inbounds i64, ptr %vals, i64 %dst
  %dsp = getelementptr inbounds i8, ptr %states, i64 %dst
  store i64 %k, ptr %dkp
  store i64 %v, ptr %dvp
  store i8 1, ptr %dsp
  %cur_len = load i64, ptr %len_p
  %nlen = add i64 %cur_len, 1
  store i64 %nlen, ptr %len_p
  ret void
}

define internal %MulkOpt @__mulk_map_get(ptr %m, i64 %k, i1 %is_str) {
entry:
  %idx = call i64 @__mulk_map_find(ptr %m, i64 %k, i1 %is_str)
  %miss = icmp slt i64 %idx, 0
  br i1 %miss, label %none_bb, label %some_bb
none_bb:
  ret %MulkOpt zeroinitializer
some_bb:
  %vp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 1
  %vals = load ptr, ptr %vp_p
  %vs = getelementptr inbounds i64, ptr %vals, i64 %idx
  %val = load i64, ptr %vs
  %o1 = insertvalue %MulkOpt zeroinitializer, i1 true, 0
  %o2 = insertvalue %MulkOpt %o1, i64 %val, 1
  ret %MulkOpt %o2
}

define internal i64 @__mulk_map_get_or(ptr %m, i64 %k, i64 %fb, i1 %is_str) {
entry:
  %idx = call i64 @__mulk_map_find(ptr %m, i64 %k, i1 %is_str)
  %miss = icmp slt i64 %idx, 0
  br i1 %miss, label %miss_bb, label %hit_bb
miss_bb:
  ret i64 %fb
hit_bb:
  %vp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 1
  %vals = load ptr, ptr %vp_p
  %vs = getelementptr inbounds i64, ptr %vals, i64 %idx
  %val = load i64, ptr %vs
  ret i64 %val
}

define internal i1 @__mulk_map_has(ptr %m, i64 %k, i1 %is_str) {
entry:
  %idx = call i64 @__mulk_map_find(ptr %m, i64 %k, i1 %is_str)
  %r = icmp sge i64 %idx, 0
  ret i1 %r
}

define internal i1 @__mulk_map_remove(ptr %m, i64 %k, i1 %is_str) {
entry:
  %idx = call i64 @__mulk_map_find(ptr %m, i64 %k, i1 %is_str)
  %miss = icmp slt i64 %idx, 0
  br i1 %miss, label %no, label %yes
no:
  ret i1 false
yes:
  %sp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 4
  %states = load ptr, ptr %sp_p
  %stp = getelementptr inbounds i8, ptr %states, i64 %idx
  store i8 2, ptr %stp
  %len_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 2
  %len = load i64, ptr %len_p
  %nlen = sub i64 %len, 1
  store i64 %nlen, ptr %len_p
  ret i1 true
}

define internal i64 @__mulk_map_len(ptr %m) {
entry:
  %len_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 2
  %len = load i64, ptr %len_p
  ret i64 %len
}

define internal void @__mulk_map_free(ptr %m) {
entry:
  %kp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 0
  %vp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 1
  %sp_p = getelementptr inbounds %MulkMap, ptr %m, i32 0, i32 4
  %keys = load ptr, ptr %kp_p
  %vals = load ptr, ptr %vp_p
  %states = load ptr, ptr %sp_p
  call void @free(ptr %keys)
  call void @free(ptr %vals)
  call void @free(ptr %states)
  call void @free(ptr %m)
  ret void
}
"#,
            );
        }
        if self.needs_set_rt {
            h.push_str(
                r#"
define internal i1 @__mulk_set_add(ptr %s, i64 %v, i1 %is_str) {
entry:
  %has = call i1 @__mulk_list_has(ptr %s, i64 %v, i1 %is_str)
  br i1 %has, label %dup, label %add_bb
dup:
  ret i1 false
add_bb:
  call void @__mulk_list_add(ptr %s, i64 %v)
  ret i1 true
}
"#,
            );
        }
        if self.needs_lock_rt {
            h.push_str(
                r#"
define internal ptr @__mulk_lock_new(i64 %init) {
entry:
  %p = call ptr @calloc(i64 1, i64 72)
  call i32 @pthread_mutex_init(ptr %p, ptr null)
  %vp = getelementptr inbounds i8, ptr %p, i64 64
  store i64 %init, ptr %vp
  ret ptr %p
}

define internal i64 @__mulk_lock_get(ptr %p) {
entry:
  call i32 @pthread_mutex_lock(ptr %p)
  %vp = getelementptr inbounds i8, ptr %p, i64 64
  %v = load i64, ptr %vp
  call i32 @pthread_mutex_unlock(ptr %p)
  ret i64 %v
}

define internal void @__mulk_lock_set(ptr %p, i64 %v) {
entry:
  call i32 @pthread_mutex_lock(ptr %p)
  %vp = getelementptr inbounds i8, ptr %p, i64 64
  store i64 %v, ptr %vp
  call i32 @pthread_mutex_unlock(ptr %p)
  ret void
}
"#,
            );
        }
        if self.needs_atom_rt {
            h.push_str(
                r#"
define internal ptr @__mulk_atom_new(i64 %init) {
entry:
  %p = call ptr @calloc(i64 1, i64 8)
  store atomic i64 %init, ptr %p seq_cst, align 8
  ret ptr %p
}
"#,
            );
        }
        h
    }

    fn ensure_enum_instantiation(&mut self, base: &str, args_ty: &[LlType]) -> LlType {
        if base == "Option" {
            let inner = args_ty.first().cloned().unwrap_or(LlType::I64);
            return LlType::Opt(Box::new(inner));
        }
        let sfx: Vec<String> = args_ty.iter().map(LlType::mangle_suffix).collect();
        let mangled = if sfx.is_empty() {
            base.to_string()
        } else {
            format!("{}_{}", base, sfx.join("_"))
        };
        if !self.enums.contains_key(&mangled) {
            if let Some(ed) = self.generic_enums.get(base).cloned() {
                self.extra_defs
                    .push_str(&format!("%Enum_{} = type {{ i64, i64 }}\n", mangled));
                let mut vnames = Vec::new();
                let tp_map: HashMap<String, LlType> = ed
                    .type_params
                    .iter()
                    .zip(args_ty.iter())
                    .map(|(tp, ty)| (tp.clone(), ty.clone()))
                    .collect();
                for (idx, v) in ed.variants.iter().enumerate() {
                    vnames.push(v.name.clone());
                    self.enum_variants.insert(
                        format!("{}.{}", mangled, v.name),
                        (mangled.clone(), idx, !v.fields.is_empty()),
                    );
                    self.enum_variants.insert(
                        v.name.clone(),
                        (mangled.clone(), idx, !v.fields.is_empty()),
                    );
                    let ftys: Vec<LlType> = v
                        .fields
                        .iter()
                        .map(|ft| {
                            if let Some(sub) = tp_map.get(&ft.name) {
                                sub.clone()
                            } else {
                                self.map_type_expr(ft)
                            }
                        })
                        .collect();
                    self.enum_variant_field_tys.insert((mangled.clone(), idx), ftys);
                }
                self.enums.insert(mangled.clone(), vnames);
            }
        }
        LlType::Enum(mangled)
    }

    fn map_type_expr(&mut self, ty: &TypeExpr) -> LlType {
        if let Some(sub) = self.active_tparam_subst.get(&ty.name) {
            return sub.clone();
        }
        if mulk_ast::si_unit_scale_offset(&ty.name).is_some() {
            return LlType::F64;
        }
        let base = match ty.name.as_str() {
            "List" => {
                self.needs_list_rt = true;
                self.needs_alloc = true;
                let elem = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::List(Box::new(elem))
            }
            "Map" => {
                self.needs_map_rt = true;
                self.needs_alloc = true;
                let k = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::Ptr);
                let v = ty
                    .generics
                    .get(1)
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::Map(Box::new(k), Box::new(v))
            }
            "Set" => {
                self.needs_set_rt = true;
                self.needs_list_rt = true;
                self.needs_alloc = true;
                let elem = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::Set(Box::new(elem))
            }
            "TextBuf" => LlType::TextBuf,
            "Bytes" => LlType::Bytes,
            "Lock" => {
                self.needs_lock_rt = true;
                let inner = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::Lock(Box::new(inner))
            }
            "ReadWrite" => {
                self.needs_rw_rt = true;
                let inner = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::ReadWrite(Box::new(inner))
            }
            "Atomic" => {
                self.needs_atom_rt = true;
                let inner = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::Atomic(Box::new(inner))
            }
            "Fn" if !ty.generics.is_empty() => {
                let n = ty.generics.len() - 1;
                let ps = ty.generics[..n]
                    .iter()
                    .map(|g| match g {
                        TypeArg::Type(t) => self.map_type_expr(t),
                        _ => LlType::I64,
                    })
                    .collect();
                let ret = ty
                    .generics
                    .last()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::Void);
                LlType::Fn(ps, Box::new(ret))
            }
            "Option" => {
                let inner = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                return LlType::Opt(Box::new(inner));
            }
            "Own" => {
                let inner = ty
                    .generics
                    .first()
                    .and_then(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .unwrap_or(LlType::I64);
                LlType::Own(Box::new(inner))
            }
            n if self.generic_enums.contains_key(n) => {
                let args: Vec<LlType> = ty
                    .generics
                    .iter()
                    .filter_map(|g| match g {
                        TypeArg::Type(t) => Some(self.map_type_expr(t)),
                        _ => None,
                    })
                    .collect();
                self.ensure_enum_instantiation(n, &args)
            }
            n if self.records.contains_key(n) => LlType::Struct(n.to_string()),
            n if self.enums.contains_key(n) => LlType::Enum(n.to_string()),
            "f16" | "f32" | "f64" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters"
            | "Seconds" | "Kilograms" | "Kelvin" | "TempC" | "TempF" | "DeltaC"
            | "DeltaCelsius" => LlType::F64,
            "bool" => LlType::I1,
            "str" | "Text" => LlType::Ptr,
            "Void" | "()" | "void" => LlType::Void,
            _ => LlType::I64,
        };
        if ty.optional {
            LlType::Opt(Box::new(base))
        } else {
            base
        }
    }

    fn emit_func(&mut self, f: &FuncDecl, c_name: &str) {
        if let Some(ssa_fn) = self.ssa.func(c_name).cloned() {
            self.emit_ssa_function(&ssa_fn);
            return;
        }
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_tmp = self.tmp;
        let saved_ret = self.current_ret_ty.clone();
        self.tmp = 0;
        let ret = f
            .return_type
            .as_ref()
            .map(|t| self.map_type_expr(t))
            .unwrap_or(LlType::Void);
        self.current_ret_ty = ret.clone();
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| {
                if p.mode == Some(OwnershipMode::Edit) {
                    format!("ptr %arg_{}", p.name)
                } else {
                    format!("{} %arg_{}", self.map_type_expr(&p.ty).as_ll(), p.name)
                }
            })
            .collect();
        self.out.push_str(&format!(
            "define internal {} @{}({}) {{\nentry:\n",
            ret.as_ll(),
            c_name,
            params.join(", ")
        ));

        for p in &f.params {
            let ty = self.map_type_expr(&p.ty);
            if p.mode == Some(OwnershipMode::Edit) {
                // `edit` parameters already receive a pointer to caller storage
                self.locals.insert(p.name.clone(), (format!("%arg_{}", p.name), ty));
            } else {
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
        }

        let terminated = self.emit_block(&f.body);
        if !terminated {
            if ret == LlType::Void {
                self.out.push_str("  ret void\n");
            } else {
                self.out
                    .push_str(&format!("  ret {} {}\n", ret.as_ll(), ret.zero_lit()));
            }
        }
        self.out.push_str("}\n\n");
        self.locals = saved_locals;
        self.tmp = saved_tmp;
        self.current_ret_ty = saved_ret;
    }

    fn emit_task(&mut self, t: &TaskDecl) {
        if let Some(ssa_fn) = self.ssa.task(&t.name).cloned() {
            self.emit_ssa_function(&ssa_fn);
            return;
        }
        self.locals.clear();
        self.tmp = 0;
        self.cleanup_frames.clear();
        self.loop_cleanup_depths.clear();
        self.current_ret_ty = LlType::Void;
        self.out
            .push_str(&format!("define internal void @mulk_task_{}() {{\nentry:\n", t.name));
        let terminated = self.emit_block(&t.body);
        if !terminated {
            self.out.push_str("  ret void\n");
        }
        self.out.push_str("}\n\n");
    }

    fn emit_cleanup_frames(&mut self, from_depth: usize) {
        let frames: Vec<Vec<(CleanupKind, Block)>> = self
            .cleanup_frames
            .get(from_depth..)
            .unwrap_or(&[])
            .to_vec();
        for frame in frames.into_iter().rev() {
            for (kind, cbody) in frame.into_iter().rev() {
                if kind == CleanupKind::Always {
                    let _ = self.emit_block(&cbody);
                }
            }
        }
    }

    fn emit_block(&mut self, block: &Block) -> bool {
        let saved_locals = self.locals.clone();
        self.cleanup_frames.push(Vec::new());
        let mut terminated = false;
        for stmt in &block.stmts {
            if let Stmt::Cleanup { kind, body, .. } = stmt {
                if let Some(frame) = self.cleanup_frames.last_mut() {
                    frame.push((*kind, body.clone()));
                }
            } else if self.emit_stmt(stmt) {
                terminated = true;
                break;
            }
        }
        let frame = self.cleanup_frames.pop().unwrap_or_default();
        if !terminated {
            for (kind, cbody) in frame.into_iter().rev() {
                if kind == CleanupKind::Always {
                    let _ = self.emit_block(&cbody);
                }
            }
        }
        self.locals = saved_locals;
        terminated
    }

    fn pack_i64(&mut self, reg: &str, ty: &LlType) -> String {
        match ty {
            LlType::I64 => reg.to_string(),
            LlType::F64 => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = bitcast double {} to i64\n", r, reg));
                r
            }
            LlType::I1 => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = zext i1 {} to i64\n", r, reg));
                r
            }
            LlType::Ptr
            | LlType::Own(_)
            | LlType::List(_)
            | LlType::Map(_, _)
            | LlType::Set(_)
            | LlType::TextBuf
            | LlType::Bytes
            | LlType::Lock(_)
            | LlType::ReadWrite(_)
            | LlType::Atomic(_) => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = ptrtoint ptr {} to i64\n", r, reg));
                r
            }
            LlType::Struct(_) | LlType::Enum(_) => {
                self.needs_alloc = true;
                let ll_ty = ty.as_ll();
                let gep = self.next_reg();
                let sz = self.next_reg();
                let mem = self.next_reg();
                let i64v = self.next_reg();
                self.out.push_str(&format!(
                    "  {gep} = getelementptr {ll_ty}, ptr null, i32 1\n  {sz} = ptrtoint ptr {gep} to i64\n  {mem} = call ptr @calloc(i64 1, i64 {sz})\n  store {ll_ty} {reg}, ptr {mem}\n  {i64v} = ptrtoint ptr {mem} to i64\n"
                ));
                i64v
            }
            _ => {
                self.errors.push(format!(
                    "error[E0801]: LLVM backend cannot box type {:?} into i64",
                    ty
                ));
                "0".to_string()
            }
        }
    }

    fn unpack_i64(&mut self, reg: &str, to: &LlType) -> String {
        match to {
            LlType::I64 => reg.to_string(),
            LlType::F64 => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = bitcast i64 {} to double\n", r, reg));
                r
            }
            LlType::I1 => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = trunc i64 {} to i1\n", r, reg));
                r
            }
            LlType::Ptr
            | LlType::Own(_)
            | LlType::List(_)
            | LlType::Map(_, _)
            | LlType::Set(_)
            | LlType::TextBuf
            | LlType::Bytes
            | LlType::Lock(_)
            | LlType::ReadWrite(_)
            | LlType::Atomic(_) => {
                let r = self.next_reg();
                self.out.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", r, reg));
                r
            }
            LlType::Struct(_) | LlType::Enum(_) => {
                let ll_ty = to.as_ll();
                let p = self.next_reg();
                let val = self.next_reg();
                self.out.push_str(&format!(
                    "  {p} = inttoptr i64 {reg} to ptr\n  {val} = load {ll_ty}, ptr {p}\n"
                ));
                val
            }
            _ => reg.to_string(),
        }
    }

    fn emit_assert_fail_check(&mut self, cond_reg: &str) {
        let ok_lbl = self.next_lbl("assert_ok");
        let fail_lbl = self.next_lbl("assert_fail");
        self.out.push_str(&format!(
            "  br i1 {}, label %{}, label %{}\n{}:\n  call void @abort()\n  unreachable\n{}:\n",
            cond_reg, ok_lbl, fail_lbl, fail_lbl, ok_lbl
        ));
    }

    fn emit_parallel_block(&mut self, body: &Block, is_race: bool) {
        self.needs_pthread = true;
        if is_race {
            self.needs_race_rt = true;
            self.out.push_str(
                "  store atomic i64 -1, ptr @mulk_last_race_winner seq_cst, align 8\n  store atomic i8 0, ptr @mulk_race_done_flag seq_cst, align 1\n",
            );
        }
        let id = self.par_id;
        self.par_id += 1;
        let mut caps: Vec<(String, LlType)> = self
            .locals
            .iter()
            .map(|(k, (_, t))| (k.clone(), t.clone()))
            .collect();
        caps.sort_by(|a, b| a.0.cmp(&b.0));

        let ctx_ty = format!("%ParCtx_{}", id);
        if caps.is_empty() {
            self.extra_defs.push_str(&format!("{} = type {{ i64 }}\n", ctx_ty));
        } else {
            let fs = vec!["ptr"; caps.len()];
            self.extra_defs
                .push_str(&format!("{} = type {{ {} }}\n", ctx_ty, fs.join(", ")));
        }

        let ctx_slot = self.next_reg();
        self.out.push_str(&format!("  {} = alloca {}\n", ctx_slot, ctx_ty));
        for (idx, (vn, _)) in caps.iter().enumerate() {
            let slot_ptr = self.locals[vn].0.clone();
            let fp = self.next_reg();
            self.out.push_str(&format!(
                "  {} = getelementptr inbounds {}, ptr {}, i32 0, i32 {}\n",
                fp, ctx_ty, ctx_slot, idx
            ));
            self.out.push_str(&format!("  store ptr {}, ptr {}\n", slot_ptr, fp));
        }

        let branch_count = body.stmts.len();
        let saved_locals = self.locals.clone();
        let saved_tmp = self.tmp;
        let saved_ret = self.current_ret_ty.clone();
        let saved_out = std::mem::take(&mut self.out);

        for (bidx, branch) in body.stmts.iter().enumerate() {
            self.out.clear();
            self.locals.clear();
            self.tmp = 0;
            self.current_ret_ty = LlType::Void;
            self.out.push_str(&format!(
                "define internal ptr @__mulk_par_{}_{}(ptr %__raw) {{\nentry:\n",
                id, bidx
            ));
            for (ci, (vn, ty)) in caps.iter().enumerate() {
                let fp = self.next_reg();
                let ptr_reg = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, ptr %__raw, i32 0, i32 {}\n",
                    fp, ctx_ty, ci
                ));
                self.out
                    .push_str(&format!("  {} = load ptr, ptr {}\n", ptr_reg, fp));
                self.locals.insert(vn.clone(), (ptr_reg, ty.clone()));
            }
            let term = self.emit_stmt(branch);
            if !term {
                if is_race {
                    let _ = self.next_reg();
                    self.out.push_str(&format!(
                        "  cmpxchg ptr @mulk_last_race_winner, i64 -1, i64 {} seq_cst monotonic, align 8\n  store atomic i8 1, ptr @mulk_race_done_flag seq_cst, align 1\n",
                        bidx
                    ));
                }
                self.out.push_str("  ret ptr null\n");
            }
            self.out.push_str("}\n\n");
            let bcode = std::mem::take(&mut self.out);
            self.extra_fns.push_str(&bcode);
        }

        self.out = saved_out;
        self.locals = saved_locals;
        self.tmp = saved_tmp;
        self.current_ret_ty = saved_ret;

        let tids_slot = self.next_reg();
        self.out
            .push_str(&format!("  {} = alloca [{} x ptr]\n", tids_slot, branch_count));
        for bidx in 0..branch_count {
            let tid_p = self.next_reg();
            self.out.push_str(&format!(
                "  {} = getelementptr inbounds [{} x ptr], ptr {}, i32 0, i32 {}\n",
                tid_p, branch_count, tids_slot, bidx
            ));
            let _ = self.next_reg();
            self.out.push_str(&format!(
                "  call i32 @pthread_create(ptr {}, ptr null, ptr @__mulk_par_{}_{}, ptr {})\n",
                tid_p, id, bidx, ctx_slot
            ));
        }
        for bidx in 0..branch_count {
            let tid_p = self.next_reg();
            let tid_v = self.next_reg();
            self.out.push_str(&format!(
                "  {} = getelementptr inbounds [{} x ptr], ptr {}, i32 0, i32 {}\n",
                tid_p, branch_count, tids_slot, bidx
            ));
            self.out
                .push_str(&format!("  {} = load ptr, ptr {}\n", tid_v, tid_p));
            let _ = self.next_reg();
            self.out
                .push_str(&format!("  call i32 @pthread_join(ptr {}, ptr null)\n", tid_v));
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let expected_ty_hint = ty.as_ref().map(|t| self.map_type_expr(t));
                let prev_exp = self.expected_enum_name.take();
                if let Some(LlType::Enum(ref en)) = expected_ty_hint {
                    self.expected_enum_name = Some(en.clone());
                }
                let (val_reg, inferred_ty) = self.emit_expr(value);
                self.expected_enum_name = prev_exp;
                let final_ty = expected_ty_hint.unwrap_or(inferred_ty.clone());
                let slot = self.next_reg();
                self.out
                    .push_str(&format!("  {} = alloca {}\n", slot, final_ty.as_ll()));
                let coerced = self.coerce(&val_reg, &inferred_ty, &final_ty);
                self.out.push_str(&format!(
                    "  store {} {}, ptr {}\n",
                    final_ty.as_ll(),
                    coerced,
                    slot
                ));
                self.locals.insert(name.clone(), (slot, final_ty));
                false
            }
            Stmt::Assign { target, value, span } => {
                let (val_reg, val_ty) = self.emit_expr(value);
                match &target.kind {
                    ExprKind::Ident(name) => {
                        if let Some((slot, slot_ty)) = self.locals.get(name).cloned() {
                            let coerced = self.coerce(&val_reg, &val_ty, &slot_ty);
                            self.out.push_str(&format!(
                                "  store {} {}, ptr {}\n",
                                slot_ty.as_ll(),
                                coerced,
                                slot
                            ));
                        } else {
                            self.unsupported(span.line, &format!("assignment to undefined identifier `{}`", name));
                        }
                    }
                    ExprKind::Member {
                        target: obj,
                        member,
                    } => {
                        if let ExprKind::Ident(var_name) = &obj.kind {
                            if let Some((slot, LlType::Struct(rec_name))) =
                                self.locals.get(var_name).cloned()
                            {
                                if let Some(fields) = self.records.get(&rec_name).cloned() {
                                    if let Some((fidx, (_, fty))) = fields
                                        .iter()
                                        .enumerate()
                                        .find(|(_, (fnm, _))| fnm == member)
                                    {
                                        let fptr = self.next_reg();
                                        self.out.push_str(&format!(
                                            "  {} = getelementptr inbounds %Rec_{}, ptr {}, i32 0, i32 {}\n",
                                            fptr, rec_name, slot, fidx
                                        ));
                                        let coerced = self.coerce(&val_reg, &val_ty, fty);
                                        self.out.push_str(&format!(
                                            "  store {} {}, ptr {}\n",
                                            fty.as_ll(),
                                            coerced,
                                            fptr
                                        ));
                                    } else {
                                        self.unsupported(span.line, &format!("assignment to unknown field `{}.{}`", rec_name, member));
                                    }
                                } else {
                                    self.unsupported(span.line, &format!("assignment to unknown record `{}`", rec_name));
                                }
                            } else {
                                self.unsupported(span.line, &format!("field assignment on non-record `{}`", var_name));
                            }
                        } else {
                            self.unsupported(span.line, "nested member assignment");
                        }
                    }
                    _ => {
                        self.unsupported(span.line, "assignment target form");
                    }
                }
                false
            }
            Stmt::Return { value, .. } => {
                if self.current_ret_ty == LlType::Void {
                    if let Some(v) = value {
                        let _ = self.emit_expr(v);
                    }
                    self.emit_cleanup_frames(0);
                    self.out.push_str("  ret void\n");
                } else if let Some(v) = value {
                    let prev_exp = self.expected_enum_name.take();
                    if let LlType::Enum(ref en) = self.current_ret_ty {
                        self.expected_enum_name = Some(en.clone());
                    }
                    let (reg, ty) = self.emit_expr(v);
                    self.expected_enum_name = prev_exp;
                    let target_ty = self.current_ret_ty.clone();
                    let coerced = self.coerce(&reg, &ty, &target_ty);
                    self.emit_cleanup_frames(0);
                    self.out.push_str(&format!(
                        "  ret {} {}\n",
                        target_ty.as_ll(),
                        coerced
                    ));
                } else {
                    self.emit_cleanup_frames(0);
                    self.out.push_str(&format!(
                        "  ret {} {}\n",
                        self.current_ret_ty.as_ll(),
                        self.current_ret_ty.zero_lit()
                    ));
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
                let cbool = self.coerce(&creg, &cty, &LlType::I1);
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
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                let (oreg, oty) = self.emit_expr(expr);
                let inner_ty = match &oty {
                    LlType::Opt(inner) => *inner.clone(),
                    _ => LlType::I64,
                };
                let hv = self.next_reg();
                let raw_v = self.next_reg();
                let opt_val = if oreg == "0" { "zeroinitializer" } else { oreg.as_str() };
                self.out
                    .push_str(&format!("  {} = extractvalue %MulkOpt {}, 0\n", hv, opt_val));
                self.out
                    .push_str(&format!("  {} = extractvalue %MulkOpt {}, 1\n", raw_v, opt_val));
                let then_lbl = self.next_lbl("iflet_then");
                let else_lbl = self.next_lbl("iflet_else");
                let merge_lbl = self.next_lbl("iflet_end");
                if else_block.is_some() {
                    self.out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        hv, then_lbl, else_lbl
                    ));
                } else {
                    self.out.push_str(&format!(
                        "  br i1 {}, label %{}, label %{}\n",
                        hv, then_lbl, merge_lbl
                    ));
                }
                self.out.push_str(&format!("{}:\n", then_lbl));
                let unp = self.unpack_i64(&raw_v, &inner_ty);
                let bslot = self.next_reg();
                self.out
                    .push_str(&format!("  {} = alloca {}\n", bslot, inner_ty.as_ll()));
                self.out.push_str(&format!(
                    "  store {} {}, ptr {}\n",
                    inner_ty.as_ll(),
                    unp,
                    bslot
                ));
                let saved_locals = self.locals.clone();
                self.locals.insert(name.clone(), (bslot, inner_ty));
                let t_term = self.emit_block(then_block);
                self.locals = saved_locals;
                if !t_term {
                    self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                }
                let e_term = if let Some(eb) = else_block {
                    self.out.push_str(&format!("{}:\n", else_lbl));
                    let et = self.emit_block(eb);
                    if !et {
                        self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                    }
                    et
                } else {
                    false
                };
                if t_term && e_term && else_block.is_some() {
                    return true;
                }
                self.out.push_str(&format!("{}:\n", merge_lbl));
                false
            }
            Stmt::Send { value, target, span } => {
                if let ExprKind::Ident(tname) = &target.kind {
                    if tname == "console" || tname == "stdout" {
                        let (r, ty) = self.emit_expr(value);
                        match ty {
                            LlType::Ptr => {
                                let _ = self.next_reg();
                                self.out.push_str(&format!("  call i32 @puts(ptr {})\n", r));
                            }
                            LlType::I64 => {
                                let gep = self.next_reg();
                                self.out.push_str(&format!(
                                    "  {} = getelementptr inbounds [16 x i8], ptr @.fmt_i64, i64 0, i64 0\n",
                                    gep
                                ));
                                let _ = self.next_reg();
                                self.out.push_str(&format!(
                                    "  call i32 (ptr, ...) @printf(ptr {}, i64 {})\n",
                                    gep, r
                                ));
                            }
                            LlType::F64 => {
                                let gep = self.next_reg();
                                self.out.push_str(&format!(
                                    "  {} = getelementptr inbounds [16 x i8], ptr @.fmt_f64, i64 0, i64 0\n",
                                    gep
                                ));
                                let _ = self.next_reg();
                                self.out.push_str(&format!(
                                    "  call i32 (ptr, ...) @printf(ptr {}, double {})\n",
                                    gep, r
                                ));
                            }
                            LlType::I1 => {
                                let t_ptr = self.next_reg();
                                let f_ptr = self.next_reg();
                                let sel = self.next_reg();
                                self.out.push_str(&format!(
                                    "  {} = getelementptr inbounds [15 x i8], ptr @.str_true, i64 0, i64 0\n",
                                    t_ptr
                                ));
                                self.out.push_str(&format!(
                                    "  {} = getelementptr inbounds [16 x i8], ptr @.str_false, i64 0, i64 0\n",
                                    f_ptr
                                ));
                                self.out.push_str(&format!(
                                    "  {} = select i1 {}, ptr {}, ptr {}\n",
                                    sel, r, t_ptr, f_ptr
                                ));
                                let _ = self.next_reg();
                                self.out
                                    .push_str(&format!("  call i32 @puts(ptr {})\n", sel));
                            }
                            _ => {
                                self.unsupported(
                                    span.line,
                                    &format!("sending {:?} value to `{}`", ty, tname),
                                );
                            }
                        }
                        return false;
                    }
                    self.unsupported(span.line, &format!("`send ... to {}`", tname));
                } else {
                    self.unsupported(span.line, "`send` to non-console target");
                }
                let _ = self.emit_expr(value);
                false
            }
            Stmt::Expr { expr: value, .. } => {
                let _ = self.emit_expr(value);
                false
            }
            Stmt::ForEach {
                var, iter, body, span
            } => {
                let (it_reg, it_ty) = self.emit_expr(iter);
                let elem_ty = match it_ty {
                    LlType::List(e) | LlType::Set(e) => *e,
                    other => {
                        self.unsupported(
                            span.line,
                            &format!("`for .. in` over `{:?}` (only List/Set supported)", other),
                        );
                        return false;
                    }
                };
                self.needs_list_rt = true;
                self.needs_alloc = true;
                let len_reg = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = call i64 @__mulk_list_len(ptr {})\n",
                    len_reg, it_reg
                ));
                let idx_slot = self.next_reg();
                self.out.push_str(&format!("  {} = alloca i64\n", idx_slot));
                self.out.push_str(&format!("  store i64 0, ptr {}\n", idx_slot));

                let cond_lbl = self.next_lbl("fe_cond");
                let body_lbl = self.next_lbl("fe_body");
                let step_lbl = self.next_lbl("fe_step");
                let end_lbl = self.next_lbl("fe_end");

                self.out.push_str(&format!("  br label %{}\n{}:\n", cond_lbl, cond_lbl));
                let cur_i = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", cur_i, idx_slot));
                let cmp = self.next_reg();
                self.out
                    .push_str(&format!("  {} = icmp slt i64 {}, {}\n", cmp, cur_i, len_reg));
                self.out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n{}:\n",
                    cmp, body_lbl, end_lbl, body_lbl
                ));

                let raw_el = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = call i64 @__mulk_list_get(ptr {}, i64 {})\n",
                    raw_el, it_reg, cur_i
                ));
                let unp = self.unpack_i64(&raw_el, &elem_ty);
                let vslot = self.next_reg();
                self.out
                    .push_str(&format!("  {} = alloca {}\n", vslot, elem_ty.as_ll()));
                self.out.push_str(&format!(
                    "  store {} {}, ptr {}\n",
                    elem_ty.as_ll(),
                    unp,
                    vslot
                ));
                let saved_locals = self.locals.clone();
                self.locals.insert(var.clone(), (vslot, elem_ty));
                self.loop_stack.push((step_lbl.clone(), end_lbl.clone()));
                let bterm = self.emit_block(body);
                self.loop_stack.pop();
                self.locals = saved_locals;
                if !bterm {
                    self.out.push_str(&format!("  br label %{}\n", step_lbl));
                }
                self.out.push_str(&format!("{}:\n", step_lbl));
                let ci2 = self.next_reg();
                let ni = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", ci2, idx_slot));
                self.out
                    .push_str(&format!("  {} = add i64 {}, 1\n", ni, ci2));
                self.out
                    .push_str(&format!("  store i64 {}, ptr {}\n  br label %{}\n{}:\n", ni, idx_slot, cond_lbl, end_lbl));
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
                let s64 = self.coerce(&sreg, &sty, &LlType::I64);
                let e64 = self.coerce(&ereg, &ety, &LlType::I64);
                let idx_slot = self.next_reg();
                self.out.push_str(&format!("  {} = alloca i64\n", idx_slot));
                self.out
                    .push_str(&format!("  store i64 {}, ptr {}\n", s64, idx_slot));
                let saved_locals = self.locals.clone();
                self.locals
                    .insert(var.clone(), (idx_slot.clone(), LlType::I64));

                let cond_lbl = self.next_lbl("for_cond");
                let body_lbl = self.next_lbl("for_body");
                let step_lbl = self.next_lbl("for_step");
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
                self.loop_stack
                    .push((step_lbl.clone(), end_lbl.clone()));
                let body_term = self.emit_block(body);
                self.loop_stack.pop();
                self.locals = saved_locals;
                if !body_term {
                    self.out.push_str(&format!("  br label %{}\n", step_lbl));
                }
                self.out.push_str(&format!("{}:\n", step_lbl));
                let cur2 = self.next_reg();
                let next = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", cur2, idx_slot));
                self.out
                    .push_str(&format!("  {} = add i64 {}, 1\n", next, cur2));
                self.out
                    .push_str(&format!("  store i64 {}, ptr {}\n", next, idx_slot));
                self.out.push_str(&format!("  br label %{}\n", cond_lbl));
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
                let cbool = self.coerce(&creg, &cty, &LlType::I1);
                self.out.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cbool, body_lbl, end_lbl
                ));
                self.out.push_str(&format!("{}:\n", body_lbl));
                self.loop_stack
                    .push((cond_lbl.clone(), end_lbl.clone()));
                let body_term = self.emit_block(body);
                self.loop_stack.pop();
                if !body_term {
                    self.out.push_str(&format!("  br label %{}\n", cond_lbl));
                }
                self.out.push_str(&format!("{}:\n", end_lbl));
                false
            }
            Stmt::Break { .. } => {
                if let Some((_, break_lbl)) = self.loop_stack.last().cloned() {
                    let d = self.loop_cleanup_depths.last().copied().unwrap_or(0);
                    self.emit_cleanup_frames(d);
                    self.out.push_str(&format!("  br label %{}\n", break_lbl));
                    return true;
                }
                false
            }
            Stmt::Continue { .. } => {
                if let Some((cont_lbl, _)) = self.loop_stack.last().cloned() {
                    let d = self.loop_cleanup_depths.last().copied().unwrap_or(0);
                    self.emit_cleanup_frames(d);
                    self.out.push_str(&format!("  br label %{}\n", cont_lbl));
                    return true;
                }
                false
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                span,
            } => match kind {
                ConcurrencyKind::Within => {
                    self.needs_within_rt = true;
                    let deadline_ns = deadline
                        .as_ref()
                        .and_then(crate::parse_time_ns)
                        .unwrap_or(10_000_000);
                    let t0 = self.next_reg();
                    self.out.push_str(&format!("  {} = call i64 @__mulk_now_ns()\n", t0));
                    let term = self.emit_block(body);
                    if !term {
                        let t1 = self.next_reg();
                        let elapsed = self.next_reg();
                        let ok1 = self.next_reg();
                        let ok8 = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = call i64 @__mulk_now_ns()\n  {} = sub i64 {}, {}\n  {} = icmp ule i64 {}, {}\n  {} = zext i1 {} to i8\n  store atomic i8 {}, ptr @mulk_last_within_ok seq_cst, align 1\n",
                            t1, elapsed, t1, t0, ok1, elapsed, deadline_ns, ok8, ok1, ok8
                        ));
                    }
                    term
                }
                ConcurrencyKind::Parallel | ConcurrencyKind::Race if body.stmts.len() > 1 => {
                    let is_race = matches!(kind, ConcurrencyKind::Race);
                    self.emit_parallel_block(body, is_race);
                    false
                }
                ConcurrencyKind::Race => {
                    self.needs_race_rt = true;
                    self.out.push_str(
                        "  store atomic i64 -1, ptr @mulk_last_race_winner seq_cst, align 8\n  store atomic i8 0, ptr @mulk_race_done_flag seq_cst, align 1\n",
                    );
                    let term = self.emit_block(body);
                    if !term {
                        self.out.push_str(
                            "  store atomic i64 0, ptr @mulk_last_race_winner seq_cst, align 8\n  store atomic i8 1, ptr @mulk_race_done_flag seq_cst, align 1\n",
                        );
                    }
                    term
                }
                _ => {
                    self.unsupported(span.line, &format!("structured concurrency `{:?}`", kind));
                    false
                }
            },
            Stmt::Block(b) => self.emit_block(b),
            Stmt::Cleanup { kind, body, .. } => {
                if let Some(frame) = self.cleanup_frames.last_mut() {
                    frame.push((*kind, body.clone()));
                }
                false
            }
        }
    }

    fn resolve_enum_variant(&self, pat: &str) -> Option<(String, usize, bool)> {
        let leaf = pat.rsplit('.').next().unwrap_or(pat);
        if let Some((en, idx, has_pay)) = self.enum_variants.get(pat) {
            return Some((en.clone(), *idx, *has_pay));
        }
        if let Some((en, idx, has_pay)) = self.enum_variants.get(leaf) {
            return Some((en.clone(), *idx, *has_pay));
        }
        None
    }

    fn emit_closure(&mut self, params: &[String], param_types: &[Option<TypeExpr>], return_type: &Option<TypeExpr>, body: &Block) -> (String, LlType) {
        self.needs_alloc = true;
        let id = self.clo_id;
        self.clo_id += 1;
        let ps: Vec<LlType> = params
            .iter()
            .enumerate()
            .map(|(i, _)| {
                param_types
                    .get(i)
                    .and_then(|o| o.as_ref())
                    .map(|t| self.map_type_expr(t))
                    .unwrap_or(LlType::I64)
            })
            .collect();
        let ret = return_type
            .as_ref()
            .map(|t| self.map_type_expr(t))
            .unwrap_or(LlType::I64);

        // Capture outer locals
        let mut caps: Vec<(String, LlType)> = self
            .locals
            .iter()
            .filter(|(k, _)| !params.contains(k))
            .map(|(k, (_, t))| (k.clone(), t.clone()))
            .collect();
        caps.sort_by(|a, b| a.0.cmp(&b.0));

        let env_ty = format!("%CloEnv_{}", id);
        let env_ptr = if caps.is_empty() {
            "null".to_string()
        } else {
            let fts: Vec<String> = caps.iter().map(|(_, t)| t.as_ll()).collect();
            self.extra_defs
                .push_str(&format!("{} = type {{ {} }}\n", env_ty, fts.join(", ")));
            let sz_ptr = self.next_reg();
            let sz_i64 = self.next_reg();
            let ep = self.next_reg();
            self.out.push_str(&format!(
                "  {} = getelementptr {}, ptr null, i32 1\n  {} = ptrtoint ptr {} to i64\n  {} = call ptr @calloc(i64 1, i64 {})\n",
                sz_ptr, env_ty, sz_i64, sz_ptr, ep, sz_i64
            ));
            for (ci, (vn, vty)) in caps.iter().enumerate() {
                let (vslot, _) = self.locals[vn].clone();
                let loaded = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = load {}, ptr {}\n",
                    loaded,
                    vty.as_ll(),
                    vslot
                ));
                let gp = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = getelementptr inbounds {}, ptr {}, i32 0, i32 {}\n  store {} {}, ptr {}\n",
                    gp, env_ty, ep, ci, vty.as_ll(), loaded, gp
                ));
            }
            ep
        };

        let saved_locals = std::mem::take(&mut self.locals);
        let saved_tmp = self.tmp;
        let saved_ret = self.current_ret_ty.clone();
        let saved_out = std::mem::take(&mut self.out);
        self.tmp = 0;
        self.current_ret_ty = ret.clone();

        let mut p_sig = vec!["ptr %__env".to_string()];
        for (pn, pt) in params.iter().zip(&ps) {
            p_sig.push(format!("{} %arg_{}", pt.as_ll(), pn));
        }
        self.out.push_str(&format!(
            "define internal {} @__mulk_clo_{}({}) {{\nentry:\n",
            ret.as_ll(),
            id,
            p_sig.join(", ")
        ));
        for (ci, (vn, vty)) in caps.iter().enumerate() {
            let gp = self.next_reg();
            self.out.push_str(&format!(
                "  {} = getelementptr inbounds {}, ptr %__env, i32 0, i32 {}\n",
                gp, env_ty, ci
            ));
            self.locals.insert(vn.clone(), (gp, vty.clone()));
        }
        for (pn, pt) in params.iter().zip(&ps) {
            let slot = format!("%slot_{}", pn);
            self.out.push_str(&format!(
                "  {} = alloca {}\n  store {} %arg_{}, ptr {}\n",
                slot,
                pt.as_ll(),
                pt.as_ll(),
                pn,
                slot
            ));
            self.locals.insert(pn.clone(), (slot, pt.clone()));
        }
        let mut term = false;
        if ret != LlType::Void && body.stmts.len() == 1 {
            if let Some(Stmt::Expr { expr: e, .. }) = body.stmts.last() {
                let (rv, rt) = self.emit_expr(e);
                let rc = self.coerce(&rv, &rt, &ret);
                self.out
                    .push_str(&format!("  ret {} {}\n", ret.as_ll(), rc));
                term = true;
            }
        }
        if !term {
            term = self.emit_block(body);
        }
        if !term {
            if ret == LlType::Void {
                self.out.push_str("  ret void\n");
            } else {
                self.out
                    .push_str(&format!("  ret {} {}\n", ret.as_ll(), ret.zero_lit()));
            }
        }
        self.out.push_str("}\n\n");
        let fn_txt = std::mem::take(&mut self.out);
        self.extra_fns.push_str(&fn_txt);

        self.out = saved_out;
        self.locals = saved_locals;
        self.tmp = saved_tmp;
        self.current_ret_ty = saved_ret;

        let t1 = self.next_reg();
        let t2 = self.next_reg();
        self.out.push_str(&format!(
            "  {} = insertvalue %MulkFn zeroinitializer, ptr @__mulk_clo_{}, 0\n  {} = insertvalue %MulkFn {}, ptr {}, 1\n",
            t1, id, t2, t1, env_ptr
        ));
        (t2, LlType::Fn(ps, Box::new(ret)))
    }

    fn emit_expr(&mut self, expr: &Expr) -> (String, LlType) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                let clean = raw.replace('_', "");
                if let Some(u) = unit {
                    let v: f64 = clean.parse().unwrap_or(0.0);
                    let (scale, off) = mulk_ast::si_unit_scale_offset(u).unwrap_or((1.0, 0.0));
                    (format!("{:.15e}", v * scale + off), LlType::F64)
                } else {
                    (clean, LlType::I64)
                }
            }
            ExprKind::Float { raw, unit } => {
                let clean = raw.replace('_', "");
                if let Some(u) = unit {
                    let v: f64 = clean.parse().unwrap_or(0.0);
                    let (scale, off) = mulk_ast::si_unit_scale_offset(u).unwrap_or((1.0, 0.0));
                    (format!("{:.15e}", v * scale + off), LlType::F64)
                } else {
                    (clean, LlType::F64)
                }
            }
            ExprKind::Bool(b) => (if *b { "true" } else { "false" }.to_string(), LlType::I1),
            ExprKind::String(s) => {
                let (sym, byte_len) = self.add_c_string(s);
                let gep = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = getelementptr inbounds [{} x i8], ptr {}, i64 0, i64 0\n",
                    gep, byte_len, sym
                ));
                (gep, LlType::Ptr)
            }
            ExprKind::Ident(name) => {
                if let Some((slot, ty)) = self.locals.get(name).cloned() {
                    let r = self.next_reg();
                    self.out
                        .push_str(&format!("  {} = load {}, ptr {}\n", r, ty.as_ll(), slot));
                    (r, ty)
                } else {
                    self.unsupported_expr(expr.span.line, &format!("undefined identifier `{}`", name))
                }
            }
            ExprKind::LeadingDot(vname) => {
                if let Some((en, idx, _)) = self.resolve_enum_variant(vname) {
                    let t1 = self.next_reg();
                    self.out.push_str(&format!(
                        "  {} = insertvalue %Enum_{} zeroinitializer, i64 {}, 0\n",
                        t1, en, idx
                    ));
                    (t1, LlType::Enum(en))
                } else {
                    self.unsupported_expr(expr.span.line, &format!("unresolved enum variant `.{}`", vname))
                }
            }
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(en) = &target.kind {
                    if en == "Option" && member == "None" {
                        return ("zeroinitializer".to_string(), LlType::Opt(Box::new(LlType::I64)));
                    }
                    if let Some(vlist) = self.enums.get(en) {
                        if let Some(idx) = vlist.iter().position(|v| v == member) {
                            let t1 = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = insertvalue %Enum_{} zeroinitializer, i64 {}, 0\n",
                                t1, en, idx
                            ));
                            return (t1, LlType::Enum(en.clone()));
                        }
                    }
                }
                let (mut obj_reg, mut obj_ty) = self.emit_expr(target);
                if let LlType::Own(inner) = obj_ty {
                    let loaded = self.next_reg();
                    self.out.push_str(&format!(
                        "  {} = load {}, ptr {}\n",
                        loaded, inner.as_ll(), obj_reg
                    ));
                    obj_reg = loaded;
                    obj_ty = *inner;
                }
                if let LlType::Struct(ref rec_name) = obj_ty {
                    if let Some(fields) = self.records.get(rec_name).cloned() {
                        if let Some((idx, (_, fty))) = fields
                            .iter()
                            .enumerate()
                            .find(|(_, (fnm, _))| fnm == member)
                        {
                            let r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = extractvalue %Rec_{} {}, {}\n",
                                r, rec_name, obj_reg, idx
                            ));
                            return (r, fty.clone());
                        }
                    }
                }
                self.unsupported_expr(
                    expr.span.line,
                    &format!("member access `.{}` on `{:?}`", member, obj_ty),
                )
            }
            ExprKind::Index { target, index } => {
                let (tr, tt) = self.emit_expr(target);
                let (ir, it) = self.emit_expr(index);
                let i64_r = self.coerce(&ir, &it, &LlType::I64);
                if let LlType::List(elem) = tt {
                    self.needs_list_rt = true;
                    self.needs_alloc = true;
                    let raw = self.next_reg();
                    self.out.push_str(&format!(
                        "  {} = call i64 @__mulk_list_get(ptr {}, i64 {})\n",
                        raw, tr, i64_r
                    ));
                    let v = self.unpack_i64(&raw, &elem);
                    return (v, *elem);
                }
                self.unsupported_expr(
                    expr.span.line,
                    &format!("indexing `{:?}` (only `List` indexing supported)", tt),
                )
            }
            ExprKind::Coalesce { opt, fallback } => {
                let (or, ot) = self.emit_expr(opt);
                let (fr, ft) = self.emit_expr(fallback);
                let elem_ty = match ot {
                    LlType::Opt(inner) => *inner,
                    _ => ft.clone(),
                };
                let hv = self.next_reg();
                let ov_raw = self.next_reg();
                self.out
                    .push_str(&format!("  {} = extractvalue %MulkOpt {}, 0\n", hv, or));
                self.out
                    .push_str(&format!("  {} = extractvalue %MulkOpt {}, 1\n", ov_raw, or));
                let ov = self.unpack_i64(&ov_raw, &elem_ty);
                let fc = self.coerce(&fr, &ft, &elem_ty);
                let res = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = select i1 {}, {} {}, {} {}\n",
                    res,
                    hv,
                    elem_ty.as_ll(),
                    ov,
                    elem_ty.as_ll(),
                    fc
                ));
                (res, elem_ty)
            }
            ExprKind::RecordLit { name, fields } => {
                if let Some(def_fields) = self.records.get(name).cloned() {
                    let mut cur = "zeroinitializer".to_string();
                    for (fname, fexpr) in fields {
                        let (fr, fty) = self.emit_expr(fexpr);
                        if let Some((idx, (_, target_fty))) = def_fields
                            .iter()
                            .enumerate()
                            .find(|(_, (dfn, _))| dfn == fname)
                        {
                            let coerced = self.coerce(&fr, &fty, target_fty);
                            let next = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = insertvalue %Rec_{} {}, {} {}, {}\n",
                                next,
                                name,
                                cur,
                                target_fty.as_ll(),
                                coerced,
                                idx
                            ));
                            cur = next;
                        } else {
                            self.unsupported(
                                expr.span.line,
                                &format!("unknown field `{}.{}` in record literal", name, fname),
                            );
                        }
                    }
                    (cur, LlType::Struct(name.clone()))
                } else {
                    self.unsupported_expr(expr.span.line, &format!("unknown record `{}`", name))
                }
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                body,
                ..
            } => self.emit_closure(params, param_types, return_type, body),
            ExprKind::Block(_) => {
                self.unsupported_expr(expr.span.line, "value-yielding block expressions")
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr: inner } => {
                let (r, ty) = self.emit_expr(inner);
                let out_r = self.next_reg();
                match (op, &ty) {
                    (UnaryOp::Neg, LlType::F64) => {
                        self.out
                            .push_str(&format!("  {} = fneg double {}\n", out_r, r));
                        (out_r, LlType::F64)
                    }
                    (UnaryOp::Neg, _) => {
                        let r64 = self.coerce(&r, &ty, &LlType::I64);
                        self.needs_arith_rt = true;
                        let is_min = self.next_reg();
                        let trap_lbl = self.next_lbl("neg_trap");
                        let ok_lbl = self.next_lbl("neg_ok");
                        let trap_ir = self.emit_stderr_trap("@.mulk_neg_fmt", &format!("i32 {}", expr.span.line));
                        self.out.push_str(&format!(
                            "  {} = icmp eq i64 {}, -9223372036854775808\n  br i1 {}, label %{}, label %{}\n{}:\n{}{}:\n",
                            is_min, r64, is_min, trap_lbl, ok_lbl, trap_lbl, trap_ir, ok_lbl
                        ));
                        self.out
                            .push_str(&format!("  {} = sub i64 0, {}\n", out_r, r64));
                        (out_r, LlType::I64)
                    }
                    (UnaryOp::Not, _) => {
                        let rb = self.coerce(&r, &ty, &LlType::I1);
                        self.out
                            .push_str(&format!("  {} = xor i1 {}, true\n", out_r, rb));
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
                    if lt == LlType::Ptr && rt == LlType::Ptr && matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                        self.needs_str_rt = true;
                        let cmp = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = call i32 @strcmp(ptr {}, ptr {})\n",
                            cmp, lr, rr
                        ));
                        let pred = if *op == BinaryOp::Eq { "eq" } else { "ne" };
                        self.out.push_str(&format!(
                            "  {} = icmp {} i32 {}, 0\n",
                            out_r, pred, cmp
                        ));
                        return (out_r, LlType::I1);
                    }
                    if is_float {
                        let lf = self.coerce(&lr, &lt, &LlType::F64);
                        let rf = self.coerce(&rr, &rt, &LlType::F64);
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
                        let li = self.coerce(&lr, &lt, &LlType::I64);
                        let ri = self.coerce(&rr, &rt, &LlType::I64);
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
                    let lb = self.coerce(&lr, &lt, &LlType::I1);
                    let rb = self.coerce(&rr, &rt, &LlType::I1);
                    let inst = if *op == BinaryOp::And { "and" } else { "or" };
                    self.out
                        .push_str(&format!("  {} = {} i1 {}, {}\n", out_r, inst, lb, rb));
                    return (out_r, LlType::I1);
                }

                if is_float {
                    let lf = self.coerce(&lr, &lt, &LlType::F64);
                    let rf = self.coerce(&rr, &rt, &LlType::F64);
                    if *op == BinaryOp::Div {
                        let zero_cmp = self.next_reg();
                        let trap_lbl = self.next_lbl("fdiv_trap");
                        let ok_lbl = self.next_lbl("fdiv_ok");
                        self.out
                            .push_str(&format!("  {} = fcmp oeq double {}, 0.0\n", zero_cmp, rf));
                        self.out.push_str(&format!(
                            "  br i1 {}, label %{}, label %{}\n{}:\n  call void @abort()\n  unreachable\n{}:\n",
                            zero_cmp, trap_lbl, ok_lbl, trap_lbl, ok_lbl
                        ));
                    }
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
                    let li = self.coerce(&lr, &lt, &LlType::I64);
                    let ri = self.coerce(&rr, &rt, &LlType::I64);
                    if matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul) {
                        self.needs_arith_rt = true;
                        let (intrinsic, op_sym) = match op {
                            BinaryOp::Add => ("llvm.sadd.with.overflow.i64", "@.mulk_op_add"),
                            BinaryOp::Sub => ("llvm.ssub.with.overflow.i64", "@.mulk_op_sub"),
                            BinaryOp::Mul => ("llvm.smul.with.overflow.i64", "@.mulk_op_mul"),
                            _ => unreachable!(),
                        };
                        let pair_r = self.next_reg();
                        let obit = self.next_reg();
                        let trap_lbl = self.next_lbl("ovf_trap");
                        let ok_lbl = self.next_lbl("ovf_ok");
                        let trap_ir = self.emit_stderr_trap(
                            "@.mulk_ovf_fmt",
                            &format!("ptr {}, i32 {}", op_sym, expr.span.line),
                        );
                        self.out.push_str(&format!(
                            "  {} = call {{ i64, i1 }} @{}(i64 {}, i64 {})\n\
                             \x20 {} = extractvalue {{ i64, i1 }} {}, 0\n\
                             \x20 {} = extractvalue {{ i64, i1 }} {}, 1\n\
                             \x20 br i1 {}, label %{}, label %{}\n\
                             {}:\n\
                             {}\
                             {}:\n",
                            pair_r, intrinsic, li, ri,
                            out_r, pair_r,
                            obit, pair_r,
                            obit, trap_lbl, ok_lbl,
                            trap_lbl,
                            trap_ir,
                            ok_lbl
                        ));
                        return (out_r, LlType::I64);
                    }
                    if matches!(op, BinaryOp::Div | BinaryOp::Mod) {
                        self.needs_arith_rt = true;
                        let zero_cmp = self.next_reg();
                        let trap_lbl = self.next_lbl("idiv_trap");
                        let ok_lbl = self.next_lbl("idiv_ok");
                        self.out
                            .push_str(&format!("  {} = icmp eq i64 {}, 0\n", zero_cmp, ri));
                        let trap_ir = self.emit_stderr_trap("@.mulk_div_fmt", &format!("i32 {}", expr.span.line));
                        self.out.push_str(&format!(
                            "  br i1 {}, label %{}, label %{}\n{}:\n{}{}:\n",
                            zero_cmp, trap_lbl, ok_lbl, trap_lbl, trap_ir, ok_lbl
                        ));
                        if *op == BinaryOp::Div {
                            let is_min = self.next_reg();
                            let is_neg1 = self.next_reg();
                            let both = self.next_reg();
                            let ov_trap = self.next_lbl("div_ovf_trap");
                            let ov_ok = self.next_lbl("div_ovf_ok");
                            let ov_trap_ir = self.emit_stderr_trap(
                                "@.mulk_ovf_fmt",
                                &format!("ptr @.mulk_op_div, i32 {}", expr.span.line),
                            );
                            self.out.push_str(&format!(
                                "  {} = icmp eq i64 {}, -9223372036854775808\n  {} = icmp eq i64 {}, -1\n  {} = and i1 {}, {}\n  br i1 {}, label %{}, label %{}\n{}:\n{}{}:\n",
                                is_min, li, is_neg1, ri, both, is_min, is_neg1, both, ov_trap, ov_ok, ov_trap, ov_trap_ir, ov_ok
                            ));
                        }
                    }
                    let inst = if *op == BinaryOp::Div { "sdiv" } else { "srem" };
                    self.out.push_str(&format!(
                        "  {} = {} i64 {}, {}\n",
                        out_r, inst, li, ri
                    ));
                    (out_r, LlType::I64)
                }
            }
            ExprKind::Match { subject, arms } => {
                let (sub_reg, sub_ty) = self.emit_expr(subject);
                let sub_enum_name = match &sub_ty {
                    LlType::Enum(en) => Some(en.clone()),
                    _ => None,
                };
                let opt_inner_ty = match &sub_ty {
                    LlType::Opt(inner) => Some(*inner.clone()),
                    _ => None,
                };
                let (tag_reg, payload_reg) = match &sub_ty {
                    LlType::Enum(en) => {
                        let tr = self.next_reg();
                        let pr = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = extractvalue %Enum_{} {}, 0\n  {} = extractvalue %Enum_{} {}, 1\n",
                            tr, en, sub_reg, pr, en, sub_reg
                        ));
                        (tr, pr)
                    }
                    LlType::Opt(_) => {
                        let hv = self.next_reg();
                        let pr = self.next_reg();
                        let t64 = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = extractvalue %MulkOpt {}, 0\n  {} = extractvalue %MulkOpt {}, 1\n  {} = select i1 {}, i64 0, i64 1\n",
                            hv, sub_reg, pr, sub_reg, t64, hv
                        ));
                        (t64, pr)
                    }
                    _ => {
                        self.unsupported(
                            subject.span.line,
                            &format!("`match` on subject type `{:?}`", sub_ty),
                        );
                        ("0".to_string(), "0".to_string())
                    }
                };

                let merge_lbl = self.next_lbl("match_end");
                let res_slot = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = alloca i64\n  store i64 0, ptr {}\n",
                    res_slot, res_slot
                ));

                let mut arm_lbls = Vec::with_capacity(arms.len());
                let mut switch_cases = Vec::new();
                let mut default_lbl = merge_lbl.clone();
                let mut arm_var_idxs: Vec<Option<usize>> = Vec::with_capacity(arms.len());

                for (i, arm) in arms.iter().enumerate() {
                    let lbl = self.next_lbl(&format!("arm{}", i));
                    let mut v_idx_opt = None;
                    let leaf = arm.pattern.rsplit('.').next().unwrap_or(arm.pattern.as_str());
                    if arm.pattern == "_" {
                        default_lbl = lbl.clone();
                    } else if let Some(ref en) = sub_enum_name {
                        if let Some((_, idx, _)) = self.enum_variants.get(&format!("{}.{}", en, leaf)).cloned().or_else(|| self.resolve_enum_variant(&arm.pattern)) {
                            switch_cases.push(format!("    i64 {}, label %{}", idx, lbl));
                            v_idx_opt = Some(idx);
                        } else {
                            self.unsupported(
                                expr.span.line,
                                &format!("match arm pattern `{}` for enum `{}`", arm.pattern, en),
                            );
                        }
                    } else if let Some((_, idx, _)) = self.resolve_enum_variant(&arm.pattern) {
                        switch_cases.push(format!("    i64 {}, label %{}", idx, lbl));
                        v_idx_opt = Some(idx);
                    } else if arm.pattern == "Some" || arm.pattern.ends_with(".Some") {
                        switch_cases.push(format!("    i64 0, label %{}", lbl));
                        v_idx_opt = Some(0);
                    } else if arm.pattern == "None" || arm.pattern.ends_with(".None") {
                        switch_cases.push(format!("    i64 1, label %{}", lbl));
                        v_idx_opt = Some(1);
                    } else {
                        self.unsupported(
                            expr.span.line,
                            &format!("match arm pattern `{}`", arm.pattern),
                        );
                    }
                    arm_var_idxs.push(v_idx_opt);
                    arm_lbls.push(lbl);
                }

                self.out.push_str(&format!(
                    "  switch i64 {}, label %{} [\n{}\n  ]\n",
                    tag_reg,
                    default_lbl,
                    switch_cases.join("\n")
                ));

                let saved_locals = self.locals.clone();
                let mut arm_ty = LlType::I64;
                for (i, arm) in arms.iter().enumerate() {
                    self.locals = saved_locals.clone();
                    self.out.push_str(&format!("{}:\n", arm_lbls[i]));
                    if let Some(bname) = arm.bindings.first() {
                        let bind_ty = if let (Some(ref en), Some(vidx)) = (&sub_enum_name, arm_var_idxs[i]) {
                            self.enum_variant_field_tys
                                .get(&(en.clone(), vidx))
                                .and_then(|fs| fs.first())
                                .cloned()
                                .unwrap_or(LlType::I64)
                        } else if let Some(ref ot) = opt_inner_ty {
                            ot.clone()
                        } else {
                            LlType::I64
                        };
                        let unp = self.unpack_i64(&payload_reg, &bind_ty);
                        let bslot = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = alloca {}\n  store {} {}, ptr {}\n",
                            bslot, bind_ty.as_ll(), bind_ty.as_ll(), unp, bslot
                        ));
                        self.locals.insert(bname.clone(), (bslot, bind_ty));
                    }
                    match &arm.body.kind {
                        ExprKind::Block(b) => {
                            let term = self.emit_block(b);
                            if !term {
                                self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                            }
                        }
                        _ => {
                            let (vr, vt) = self.emit_expr(&arm.body);
                            arm_ty = vt.clone();
                            let v64 = self.pack_i64(&vr, &vt);
                            self.out
                                .push_str(&format!("  store i64 {}, ptr {}\n", v64, res_slot));
                            self.out.push_str(&format!("  br label %{}\n", merge_lbl));
                        }
                    }
                }
                self.locals = saved_locals;

                self.out.push_str(&format!("{}:\n", merge_lbl));
                let out_val = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", out_val, res_slot));
                if arm_ty == LlType::I64 {
                    (out_val, LlType::I64)
                } else {
                    let unp = self.unpack_i64(&out_val, &arm_ty);
                    (unp, arm_ty)
                }
            }
            ExprKind::Call { callee, args } => self.emit_call(callee, args),
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                let (creg, cty) = self.emit_expr(cond);
                let cbool = self.coerce(&creg, &cty, &LlType::I1);
                let then_lbl = self.next_lbl("if_expr_then");
                let else_lbl = self.next_lbl("if_expr_else");
                let merge_lbl = self.next_lbl("if_expr_end");
                let res_slot = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = alloca i64\n  store i64 0, ptr {}\n  br i1 {}, label %{}, label %{}\n{}:\n",
                    res_slot, res_slot, cbool, then_lbl, else_lbl, then_lbl
                ));
                let (tr, tt) = self.emit_expr(then_expr);
                let t64 = self.pack_i64(&tr, &tt);
                self.out.push_str(&format!(
                    "  store i64 {}, ptr {}\n  br label %{}\n{}:\n",
                    t64, res_slot, merge_lbl, else_lbl
                ));
                let (er, et) = self.emit_expr(else_expr);
                let target_ty = tt;
                let er_coerced = self.coerce(&er, &et, &target_ty);
                let e64 = self.pack_i64(&er_coerced, &target_ty);
                self.out.push_str(&format!(
                    "  store i64 {}, ptr {}\n  br label %{}\n{}:\n",
                    e64, res_slot, merge_lbl, merge_lbl
                ));
                let out_val = self.next_reg();
                self.out
                    .push_str(&format!("  {} = load i64, ptr {}\n", out_val, res_slot));
                if target_ty == LlType::I64 {
                    (out_val, LlType::I64)
                } else {
                    let unp = self.unpack_i64(&out_val, &target_ty);
                    (unp, target_ty)
                }
            }
            other => {
                let kind_name = match other {
                    ExprKind::List(_) => "list/array literal",
                    ExprKind::OptionalChain { .. } => "optional chaining (`?.`)",
                    ExprKind::OrFail { .. } => "`orFail` expression",
                    ExprKind::Latest { .. } => "`latest ... or` expression",
                    _ => "expression kind",
                };
                self.unsupported_expr(expr.span.line, kind_name)
            }
        }
    }

    fn emit_call(&mut self, callee: &Expr, args: &[CallArg]) -> (String, LlType) {
        // Qualified constructors & member calls
        if let ExprKind::Member { target, member } = &callee.kind {
            if let ExprKind::Ident(cls) = &target.kind {
                if cls == "Own" {
                    if member == "new" && args.len() == 1 {
                        self.needs_alloc = true;
                        let (vr, vt) = self.emit_expr(&args[0].value);
                        let ll_ty = vt.as_ll();
                        let gep = self.next_reg();
                        let sz = self.next_reg();
                        let mem = self.next_reg();
                        self.out.push_str(&format!(
                            "  {gep} = getelementptr {ll_ty}, ptr null, i32 1\n  {sz} = ptrtoint ptr {gep} to i64\n  {mem} = call ptr @calloc(i64 1, i64 {sz})\n  store {ll_ty} {vr}, ptr {mem}\n"
                        ));
                        return (mem, LlType::Own(Box::new(vt)));
                    }
                    if member == "free" && args.len() == 1 {
                        self.needs_alloc = true;
                        let (pr, _) = self.emit_expr(&args[0].value);
                        self.out.push_str(&format!("  call void @free(ptr {})\n", pr));
                        return ("0".to_string(), LlType::Void);
                    }
                }
                if member == "new" {
                    match cls.as_str() {
                        "List" => {
                            self.needs_list_rt = true;
                            self.needs_alloc = true;
                            let r = self.next_reg();
                            self.out.push_str(&format!("  {} = call ptr @__mulk_list_new()\n", r));
                            return (r, LlType::List(Box::new(LlType::I64)));
                        }
                        "Map" => {
                            self.needs_map_rt = true;
                            self.needs_alloc = true;
                            let r = self.next_reg();
                            self.out.push_str(&format!("  {} = call ptr @__mulk_map_new()\n", r));
                            return (r, LlType::Map(Box::new(LlType::Ptr), Box::new(LlType::I64)));
                        }
                        "Set" => {
                            self.needs_set_rt = true;
                            self.needs_list_rt = true;
                            self.needs_alloc = true;
                            let r = self.next_reg();
                            self.out.push_str(&format!("  {} = call ptr @__mulk_list_new()\n", r));
                            return (r, LlType::Set(Box::new(LlType::I64)));
                        }
                        "Lock" if args.len() == 1 => {
                            self.needs_lock_rt = true;
                            self.needs_alloc = true;
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call ptr @__mulk_lock_new(i64 {})\n",
                                r, p64
                            ));
                            return (r, LlType::Lock(Box::new(vt)));
                        }
                        "Atomic" if args.len() == 1 => {
                            self.needs_atom_rt = true;
                            self.needs_alloc = true;
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let v64 = self.coerce(&vr, &vt, &LlType::I64);
                            let r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call ptr @__mulk_atom_new(i64 {})\n",
                                r, v64
                            ));
                            return (r, LlType::Atomic(Box::new(vt)));
                        }
                        _ => {
                            return self.unsupported_expr(
                                callee.span.line,
                                &format!("{}.{}({} args)", cls, member, args.len()),
                            );
                        }
                    }
                }
                if self.generic_enums.contains_key(cls) {
                    if cls == "Option" {
                        if member == "Some" && args.len() == 1 {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let t1 = self.next_reg();
                            let t2 = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = insertvalue %MulkOpt zeroinitializer, i1 true, 0\n  {} = insertvalue %MulkOpt {}, i64 {}, 1\n",
                                t1, t2, t1, p64
                            ));
                            return (t2, LlType::Opt(Box::new(vt)));
                        }
                        return ("zeroinitializer".to_string(), LlType::Opt(Box::new(LlType::I64)));
                    }
                    let hint_mangled = self
                        .expected_enum_name
                        .as_ref()
                        .filter(|en| en.starts_with(&format!("{}_", cls)))
                        .cloned();
                    let resolved_mangled = if let Some(hm) = hint_mangled {
                        hm
                    } else {
                        let arg_tys: Vec<LlType> = if let Some(a0) = args.first() {
                            let (_r, t) = self.emit_expr(&a0.value);
                            vec![t]
                        } else {
                            vec![LlType::I64]
                        };
                        match self.ensure_enum_instantiation(cls, &arg_tys) {
                            LlType::Enum(m) => m,
                            _ => cls.clone(),
                        }
                    };
                    if let Some(vlist) = self.enums.get(&resolved_mangled).cloned() {
                        if let Some(idx) = vlist.iter().position(|v| v == member) {
                            let payload = if let Some(a0) = args.first() {
                                let (pr, pt) = self.emit_expr(&a0.value);
                                self.pack_i64(&pr, &pt)
                            } else {
                                "0".to_string()
                            };
                            let t1 = self.next_reg();
                            let t2 = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = insertvalue %Enum_{} zeroinitializer, i64 {}, 0\n  {} = insertvalue %Enum_{} {}, i64 {}, 1\n",
                                t1, resolved_mangled, idx, t2, resolved_mangled, t1, payload
                            ));
                            return (t2, LlType::Enum(resolved_mangled));
                        }
                    }
                }
                if let Some(vlist) = self.enums.get(cls).cloned() {
                    if let Some(idx) = vlist.iter().position(|v| v == member) {
                        let payload = if let Some(a0) = args.first() {
                            let (pr, pt) = self.emit_expr(&a0.value);
                            self.pack_i64(&pr, &pt)
                        } else {
                            "0".to_string()
                        };
                        let t1 = self.next_reg();
                        let t2 = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = insertvalue %Enum_{} zeroinitializer, i64 {}, 0\n  {} = insertvalue %Enum_{} {}, i64 {}, 1\n",
                            t1, cls, idx, t2, cls, t1, payload
                        ));
                        return (t2, LlType::Enum(cls.clone()));
                    }
                }
                // Static impl method e.g. `MotorDriver.maxErrorBudget()`
                let impl_cname = format!("{}_{}", cls, member);
                if let Some(ret_ty) = self.fn_sigs.get(&impl_cname).cloned() {
                    return self.emit_direct_call(&impl_cname, ret_ty, args, None);
                }
            }

            // Instance method calls on containers / sync / records
            let (t_reg, t_ty) = self.emit_expr(target);
            match t_ty {
                LlType::Own(inner) if member == "get" && args.is_empty() => {
                    let r = self.next_reg();
                    self.out.push_str(&format!("  {} = load {}, ptr {}\n", r, inner.as_ll(), t_reg));
                    return (r, *inner);
                }
                LlType::Struct(ref rec_name) => {
                    let impl_cname = format!("{}_{}", rec_name, member);
                    if let Some(ret_ty) = self.fn_sigs.get(&impl_cname).cloned() {
                        let has_self = self
                            .impl_methods
                            .get(&(rec_name.clone(), member.clone()))
                            .is_some_and(|m| m.params.first().is_some_and(|p| p.name == "self"));
                        let self_arg = if has_self {
                            Some((t_reg, LlType::Struct(rec_name.clone())))
                        } else {
                            None
                        };
                        return self.emit_direct_call(&impl_cname, ret_ty, args, self_arg);
                    }
                }
                LlType::List(elem) => {
                    self.needs_list_rt = true;
                    self.needs_alloc = true;
                    let is_str = if *elem == LlType::Ptr { "true" } else { "false" };
                    match member.as_str() {
                        "add" if args.len() == 1 => {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_list_add(ptr {}, i64 {})\n",
                                t_reg, p64
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        "get" if args.len() == 1 => {
                            let (ir, it) = self.emit_expr(&args[0].value);
                            let i64_r = self.coerce(&ir, &it, &LlType::I64);
                            let raw = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_list_get(ptr {}, i64 {})\n",
                                raw, t_reg, i64_r
                            ));
                            let u = self.unpack_i64(&raw, &elem);
                            return (u, *elem);
                        }
                        "set" if args.len() == 2 => {
                            let (ir, it) = self.emit_expr(&args[0].value);
                            let i64_r = self.coerce(&ir, &it, &LlType::I64);
                            let (vr, vt) = self.emit_expr(&args[1].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_list_set(ptr {}, i64 {}, i64 {})\n",
                                t_reg, i64_r, p64
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        "pop" if args.is_empty() => {
                            let opt_r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call %MulkOpt @__mulk_list_pop(ptr {})\n",
                                opt_r, t_reg
                            ));
                            return (opt_r, LlType::Opt(elem));
                        }
                        "has" | "contains" if args.len() == 1 => {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let b = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i1 @__mulk_list_has(ptr {}, i64 {}, i1 {})\n",
                                b, t_reg, p64, is_str
                            ));
                            return (b, LlType::I1);
                        }
                        "len" if args.is_empty() => {
                            let l = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_list_len(ptr {})\n",
                                l, t_reg
                            ));
                            return (l, LlType::I64);
                        }
                        "clear" if args.is_empty() => {
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_list_clear(ptr {})\n",
                                t_reg
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        "free" if args.is_empty() => {
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_list_free(ptr {})\n",
                                t_reg
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        _ => {
                            return self.unsupported_expr(
                                callee.span.line,
                                &format!("List.{}({} args)", member, args.len()),
                            );
                        }
                    }
                }
                LlType::Map(kt, vt) => {
                    self.needs_map_rt = true;
                    self.needs_alloc = true;
                    let is_str = if *kt == LlType::Ptr { "true" } else { "false" };
                    match member.as_str() {
                        "set" if args.len() == 2 => {
                            let (kr, kty) = self.emit_expr(&args[0].value);
                            let (vr, vty) = self.emit_expr(&args[1].value);
                            let k64 = self.pack_i64(&kr, &kty);
                            let v64 = self.pack_i64(&vr, &vty);
                            let ks = if kty == LlType::Ptr { "true" } else { is_str };
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_map_set(ptr {}, i64 {}, i64 {}, i1 {})\n",
                                t_reg, k64, v64, ks
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        "get" if args.len() == 1 => {
                            let (kr, kty) = self.emit_expr(&args[0].value);
                            let k64 = self.pack_i64(&kr, &kty);
                            let ks = if kty == LlType::Ptr { "true" } else { is_str };
                            let opt_r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call %MulkOpt @__mulk_map_get(ptr {}, i64 {}, i1 {})\n",
                                opt_r, t_reg, k64, ks
                            ));
                            return (opt_r, LlType::Opt(vt));
                        }
                        "getOr" if args.len() == 2 => {
                            let (kr, kty) = self.emit_expr(&args[0].value);
                            let (fr, fty) = self.emit_expr(&args[1].value);
                            let k64 = self.pack_i64(&kr, &kty);
                            let f64 = self.pack_i64(&fr, &fty);
                            let ks = if kty == LlType::Ptr { "true" } else { is_str };
                            let raw = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_map_get_or(ptr {}, i64 {}, i64 {}, i1 {})\n",
                                raw, t_reg, k64, f64, ks
                            ));
                            let u = self.unpack_i64(&raw, &vt);
                            return (u, *vt);
                        }
                        "has" | "contains" if args.len() == 1 => {
                            let (kr, kty) = self.emit_expr(&args[0].value);
                            let k64 = self.pack_i64(&kr, &kty);
                            let ks = if kty == LlType::Ptr { "true" } else { is_str };
                            let b = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i1 @__mulk_map_has(ptr {}, i64 {}, i1 {})\n",
                                b, t_reg, k64, ks
                            ));
                            return (b, LlType::I1);
                        }
                        "remove" if args.len() == 1 => {
                            let (kr, kty) = self.emit_expr(&args[0].value);
                            let k64 = self.pack_i64(&kr, &kty);
                            let ks = if kty == LlType::Ptr { "true" } else { is_str };
                            let b = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i1 @__mulk_map_remove(ptr {}, i64 {}, i1 {})\n",
                                b, t_reg, k64, ks
                            ));
                            return (b, LlType::I1);
                        }
                        "len" if args.is_empty() => {
                            let l = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_map_len(ptr {})\n",
                                l, t_reg
                            ));
                            return (l, LlType::I64);
                        }
                        "free" if args.is_empty() => {
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_map_free(ptr {})\n",
                                t_reg
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        _ => {
                            return self.unsupported_expr(
                                callee.span.line,
                                &format!("Map.{}({} args)", member, args.len()),
                            );
                        }
                    }
                }
                LlType::Set(elem) => {
                    self.needs_set_rt = true;
                    self.needs_list_rt = true;
                    self.needs_alloc = true;
                    let is_str = if *elem == LlType::Ptr { "true" } else { "false" };
                    match member.as_str() {
                        "add" if args.len() == 1 => {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let sflag = if vt == LlType::Ptr { "true" } else { is_str };
                            let b = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i1 @__mulk_set_add(ptr {}, i64 {}, i1 {})\n",
                                b, t_reg, p64, sflag
                            ));
                            return (b, LlType::I1);
                        }
                        "has" | "contains" if args.len() == 1 => {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let sflag = if vt == LlType::Ptr { "true" } else { is_str };
                            let b = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i1 @__mulk_list_has(ptr {}, i64 {}, i1 {})\n",
                                b, t_reg, p64, sflag
                            ));
                            return (b, LlType::I1);
                        }
                        "len" if args.is_empty() => {
                            let l = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_list_len(ptr {})\n",
                                l, t_reg
                            ));
                            return (l, LlType::I64);
                        }
                        "free" if args.is_empty() => {
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_list_free(ptr {})\n",
                                t_reg
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        _ => {
                            return self.unsupported_expr(
                                callee.span.line,
                                &format!("Set.{}({} args)", member, args.len()),
                            );
                        }
                    }
                }
                LlType::Lock(inner) => {
                    self.needs_lock_rt = true;
                    self.needs_alloc = true;
                    match member.as_str() {
                        "get" if args.is_empty() => {
                            let r = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = call i64 @__mulk_lock_get(ptr {})\n",
                                r, t_reg
                            ));
                            let u = self.unpack_i64(&r, &inner);
                            return (u, *inner);
                        }
                        "set" if args.len() == 1 => {
                            let (vr, vt) = self.emit_expr(&args[0].value);
                            let p64 = self.pack_i64(&vr, &vt);
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call void @__mulk_lock_set(ptr {}, i64 {})\n",
                                t_reg, p64
                            ));
                            return ("0".to_string(), LlType::Void);
                        }
                        "withLock" | "update" if args.len() == 1 => {
                            let (fn_val, fn_ty) = self.emit_expr(&args[0].value);
                            let ret_ty = match &fn_ty {
                                LlType::Fn(_, r) => *r.clone(),
                                _ => *inner.clone(),
                            };
                            let fn_p = self.next_reg();
                            let env_p = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = extractvalue %MulkFn {}, 0\n  {} = extractvalue %MulkFn {}, 1\n",
                                fn_p, fn_val, env_p, fn_val
                            ));
                            let _ = self.next_reg();
                            self.out
                                .push_str(&format!("  call i32 @pthread_mutex_lock(ptr {})\n", t_reg));
                            let vp = self.next_reg();
                            let cur_i64 = self.next_reg();
                            self.out.push_str(&format!(
                                "  {} = getelementptr inbounds i8, ptr {}, i64 64\n  {} = load i64, ptr {}\n",
                                vp, t_reg, cur_i64, vp
                            ));
                            let cur = self.unpack_i64(&cur_i64, &inner);
                            let call_res = if ret_ty == LlType::Void {
                                self.out.push_str(&format!(
                                    "  call void {}(ptr {}, {} {})\n",
                                    fn_p, env_p, inner.as_ll(), cur
                                ));
                                "0".to_string()
                            } else {
                                let rr = self.next_reg();
                                self.out.push_str(&format!(
                                    "  {} = call {} {}(ptr {}, {} {})\n",
                                    rr, ret_ty.as_ll(), fn_p, env_p, inner.as_ll(), cur
                                ));
                                if member == "update" {
                                    let p64 = self.pack_i64(&rr, &ret_ty);
                                    self.out.push_str(&format!("  store i64 {}, ptr {}\n", p64, vp));
                                }
                                rr
                            };
                            let _ = self.next_reg();
                            self.out.push_str(&format!(
                                "  call i32 @pthread_mutex_unlock(ptr {})\n",
                                t_reg
                            ));
                            return (call_res, ret_ty);
                        }
                        _ => {
                            return self.unsupported_expr(
                                callee.span.line,
                                &format!("Lock.{}({} args)", member, args.len()),
                            );
                        }
                    }
                }
                LlType::Atomic(_) => match member.as_str() {
                    "get" | "load" if args.is_empty() => {
                        let r = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = load atomic i64, ptr {} seq_cst, align 8\n",
                            r, t_reg
                        ));
                        return (r, LlType::I64);
                    }
                    "set" | "store" if args.len() == 1 => {
                        let (vr, vt) = self.emit_expr(&args[0].value);
                        let v64 = self.coerce(&vr, &vt, &LlType::I64);
                        self.out.push_str(&format!(
                            "  store atomic i64 {}, ptr {} seq_cst, align 8\n",
                            v64, t_reg
                        ));
                        return ("0".to_string(), LlType::Void);
                    }
                    "add" if args.len() == 1 => {
                        let (vr, vt) = self.emit_expr(&args[0].value);
                        let v64 = self.coerce(&vr, &vt, &LlType::I64);
                        let r = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = atomicrmw add ptr {}, i64 {} seq_cst\n",
                            r, t_reg, v64
                        ));
                        return (r, LlType::I64);
                    }
                    "swap" if args.len() == 1 => {
                        let (vr, vt) = self.emit_expr(&args[0].value);
                        let v64 = self.coerce(&vr, &vt, &LlType::I64);
                        let r = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = atomicrmw xchg ptr {}, i64 {} seq_cst\n",
                            r, t_reg, v64
                        ));
                        return (r, LlType::I64);
                    }
                    "compareExchange" if args.len() == 2 => {
                        let (er, et) = self.emit_expr(&args[0].value);
                        let (dr, dt) = self.emit_expr(&args[1].value);
                        let e64 = self.coerce(&er, &et, &LlType::I64);
                        let d64 = self.coerce(&dr, &dt, &LlType::I64);
                        let res = self.next_reg();
                        let ok = self.next_reg();
                        self.out.push_str(&format!(
                            "  {} = cmpxchg ptr {}, i64 {}, i64 {} seq_cst seq_cst\n  {} = extractvalue {{ i64, i1 }} {}, 1\n",
                            res, t_reg, e64, d64, ok, res
                        ));
                        return (ok, LlType::I1);
                    }
                    _ => {
                        return self.unsupported_expr(
                            callee.span.line,
                            &format!("Atomic.{}({} args)", member, args.len()),
                        );
                    }
                },
                other => {
                    return self.unsupported_expr(
                        callee.span.line,
                        &format!("method `.{}` on `{:?}`", member, other),
                    );
                }
            }
        }

        // Calling a closure variable e.g. `f(x)`
        if let ExprKind::Ident(fn_name) = &callee.kind {
            if let Some((slot, LlType::Fn(ps, rt))) = self.locals.get(fn_name).cloned() {
                let fn_val = self.next_reg();
                let fn_p = self.next_reg();
                let env_p = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = load %MulkFn, ptr {}\n  {} = extractvalue %MulkFn {}, 0\n  {} = extractvalue %MulkFn {}, 1\n",
                    fn_val, slot, fn_p, fn_val, env_p, fn_val
                ));
                let mut call_args = vec![format!("ptr {}", env_p)];
                for (idx, a) in args.iter().enumerate() {
                    let (ar, at) = self.emit_expr(&a.value);
                    if let Some(target_ty) = ps.get(idx) {
                        let cr = self.coerce(&ar, &at, target_ty);
                        call_args.push(format!("{} {}", target_ty.as_ll(), cr));
                    } else {
                        call_args.push(format!("{} {}", at.as_ll(), ar));
                    }
                }
                if *rt == LlType::Void {
                    self.out
                        .push_str(&format!("  call void {}({})\n", fn_p, call_args.join(", ")));
                    return ("0".to_string(), LlType::Void);
                }
                let r = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = call {} {}({})\n",
                    r,
                    rt.as_ll(),
                    fn_p,
                    call_args.join(", ")
                ));
                return (r, *rt);
            }

            // Built-ins
            if fn_name == "some" && args.len() == 1 {
                let (vr, vt) = self.emit_expr(&args[0].value);
                let p64 = self.pack_i64(&vr, &vt);
                let t1 = self.next_reg();
                let t2 = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = insertvalue %MulkOpt zeroinitializer, i1 true, 0\n  {} = insertvalue %MulkOpt {}, i64 {}, 1\n",
                    t1, t2, t1, p64
                ));
                return (t2, LlType::Opt(Box::new(vt)));
            }
            if fn_name == "none" && args.is_empty() {
                return ("zeroinitializer".to_string(), LlType::Opt(Box::new(LlType::I64)));
            }
            if fn_name == "withinOk" && args.is_empty() {
                self.needs_within_rt = true;
                let r8 = self.next_reg();
                let r1 = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = load atomic i8, ptr @mulk_last_within_ok seq_cst, align 1\n  {} = trunc i8 {} to i1\n",
                    r8, r1, r8
                ));
                return (r1, LlType::I1);
            }
            if fn_name == "raceWinner" && args.is_empty() {
                self.needs_race_rt = true;
                let r = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = load atomic i64, ptr @mulk_last_race_winner seq_cst, align 8\n",
                    r
                ));
                return (r, LlType::I64);
            }
            if fn_name == "raceCancelled" && args.is_empty() {
                self.needs_race_rt = true;
                let r8 = self.next_reg();
                let r1 = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = load atomic i8, ptr @mulk_race_done_flag seq_cst, align 1\n  {} = trunc i8 {} to i1\n",
                    r8, r1, r8
                ));
                return (r1, LlType::I1);
            }
            if fn_name == "superviseRestarts" && args.is_empty() {
                return self.unsupported_expr(callee.span.line, "`superviseRestarts()`");
            }
            if fn_name == "assert" && args.len() == 1 {
                let (cr, ct) = self.emit_expr(&args[0].value);
                let cbool = self.coerce(&cr, &ct, &LlType::I1);
                self.emit_assert_fail_check(&cbool);
                return ("0".to_string(), LlType::Void);
            }
            if fn_name == "assertEq" && args.len() == 2 {
                let (ar, at) = self.emit_expr(&args[0].value);
                let (br, bt) = self.emit_expr(&args[1].value);
                let cmp = self.next_reg();
                if at == LlType::Ptr && bt == LlType::Ptr {
                    self.needs_str_rt = true;
                    let c = self.next_reg();
                    self.out
                        .push_str(&format!("  {} = call i32 @strcmp(ptr {}, ptr {})\n  {} = icmp eq i32 {}, 0\n", c, ar, br, cmp, c));
                } else if at == LlType::F64 || bt == LlType::F64 {
                    let af = self.coerce(&ar, &at, &LlType::F64);
                    let bf = self.coerce(&br, &bt, &LlType::F64);
                    self.out
                        .push_str(&format!("  {} = fcmp oeq double {}, {}\n", cmp, af, bf));
                } else {
                    let ai = self.coerce(&ar, &at, &LlType::I64);
                    let bi = self.coerce(&br, &bt, &LlType::I64);
                    self.out
                        .push_str(&format!("  {} = icmp eq i64 {}, {}\n", cmp, ai, bi));
                }
                self.emit_assert_fail_check(&cmp);
                return ("0".to_string(), LlType::Void);
            }

            // Polymorphic generic function instantiation on demand
            if let Some(gf) = self.generic_funcs.get(fn_name).cloned() {
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.emit_expr(&a.value));
                }
                let mut subst = HashMap::new();
                let mut sfx = Vec::new();
                for tp in &gf.type_params {
                    let cty = gf
                        .params
                        .iter()
                        .zip(&evaluated)
                        .find(|(p, _)| &p.ty.name == tp)
                        .map(|(_, (_, t))| t.clone())
                        .unwrap_or(LlType::I64);
                    sfx.push(cty.mangle_suffix());
                    subst.insert(tp.clone(), cty);
                }
                let mangled = format!("{}_mono_{}", fn_name, sfx.join("_"));
                let prev_subst = std::mem::replace(&mut self.active_tparam_subst, subst);
                let ret_ty = gf
                    .return_type
                    .as_ref()
                    .map(|t| self.map_type_expr(t))
                    .unwrap_or(LlType::Void);
                let expected: Vec<LlType> =
                    gf.params.iter().map(|p| self.map_type_expr(&p.ty)).collect();
                if self.mono_emitted.insert(mangled.clone()) {
                    let saved_out = std::mem::take(&mut self.out);
                    self.emit_func(&gf, &mangled);
                    let mono_code = std::mem::replace(&mut self.out, saved_out);
                    self.extra_fns.push_str(&mono_code);
                }
                self.active_tparam_subst = prev_subst;

                let mut arg_strs = Vec::with_capacity(evaluated.len());
                for (idx, (r, ty)) in evaluated.into_iter().enumerate() {
                    if let Some(target_ty) = expected.get(idx) {
                        let cr = self.coerce(&r, &ty, target_ty);
                        arg_strs.push(format!("{} {}", target_ty.as_ll(), cr));
                    } else {
                        arg_strs.push(format!("{} {}", ty.as_ll(), r));
                    }
                }
                if ret_ty == LlType::Void {
                    self.out.push_str(&format!(
                        "  call void @{}({})\n",
                        mangled,
                        arg_strs.join(", ")
                    ));
                    return ("0".to_string(), LlType::Void);
                }
                let r = self.next_reg();
                self.out.push_str(&format!(
                    "  {} = call {} @{}({})\n",
                    r,
                    ret_ty.as_ll(),
                    mangled,
                    arg_strs.join(", ")
                ));
                return (r, ret_ty);
            }

            if let Some(ret_ty) = self.fn_sigs.get(fn_name).cloned() {
                return self.emit_direct_call(fn_name, ret_ty, args, None);
            }
            return self.unsupported_expr(callee.span.line, &format!("call to `{}`", fn_name));
        }
        self.unsupported_expr(callee.span.line, "indirect/unsupported call target")
    }

    fn emit_direct_call(
        &mut self,
        fn_name: &str,
        ret_ty: LlType,
        args: &[CallArg],
        self_arg: Option<(String, LlType)>,
    ) -> (String, LlType) {
        let expected = self.fn_params.get(fn_name).cloned().unwrap_or_default();
        let edit_flags = self.fn_edit_flags.get(fn_name).cloned().unwrap_or_default();
        let mut arg_strs = Vec::with_capacity(args.len() + usize::from(self_arg.is_some()));
        let mut param_offset = 0usize;
        if let Some((sr, st)) = self_arg {
            arg_strs.push(format!("{} {}", st.as_ll(), sr));
            param_offset = 1;
        }
        for (idx, a) in args.iter().enumerate() {
            let p_idx = idx + param_offset;
            let is_edit = matches!(&a.value.kind, ExprKind::Ownership { mode: OwnershipMode::Edit, .. })
                || edit_flags.get(p_idx).copied().unwrap_or(false);
            if is_edit {
                let inner_expr = match &a.value.kind {
                    ExprKind::Ownership { expr, .. } => expr.as_ref(),
                    _ => &a.value,
                };
                if let ExprKind::Ident(vn) = &inner_expr.kind {
                    if let Some((slot, _)) = self.locals.get(vn).cloned() {
                        arg_strs.push(format!("ptr {}", slot));
                        continue;
                    }
                }
            }
            let (r, ty) = self.emit_expr(&a.value);
            if let Some(target_ty) = expected.get(p_idx) {
                let cr = self.coerce(&r, &ty, target_ty);
                arg_strs.push(format!("{} {}", target_ty.as_ll(), cr));
            } else {
                arg_strs.push(format!("{} {}", ty.as_ll(), r));
            }
        }
        if ret_ty == LlType::Void {
            self.out.push_str(&format!(
                "  call void @{}({})\n",
                fn_name,
                arg_strs.join(", ")
            ));
            return ("0".to_string(), LlType::Void);
        }
        let r = self.next_reg();
        self.out.push_str(&format!(
            "  {} = call {} @{}({})\n",
            r,
            ret_ty.as_ll(),
            fn_name,
            arg_strs.join(", ")
        ));
        (r, ret_ty)
    }

    fn ssa_ll_type_in(&self, ty: SsaType) -> String {
        match ty {
            SsaType::I64 => "i64".to_string(),
            SsaType::F64 => "double".to_string(),
            SsaType::Bool => "i1".to_string(),
            SsaType::Str | SsaType::Array(_) => "ptr".to_string(),
            SsaType::Void => "void".to_string(),
            SsaType::Record(id) => {
                if let Some(rec) = self.ssa.records.get(id as usize) {
                    if rec.fields.is_empty() {
                        "{ i8 }".to_string()
                    } else {
                        let fs: Vec<String> = rec
                            .fields
                            .iter()
                            .map(|(_, ft)| self.ssa_ll_type_in(*ft))
                            .collect();
                        format!("{{ {} }}", fs.join(", "))
                    }
                } else {
                    "{ i64 }".to_string()
                }
            }
            SsaType::Enum(_) => "{ i64, ptr }".to_string(),
            SsaType::Fn(_) => "{ ptr, ptr }".to_string(),
            SsaType::Opt(id) => {
                let inner = self.ssa.opts.get(id as usize).copied().unwrap_or(SsaType::I64);
                format!("{{ i1, {} }}", self.ssa_ll_type_in(inner))
            }
            SsaType::Bytes | SsaType::AtomicI64 => "ptr".to_string(),
        }
    }

    fn ssa_ll_sizeof(&mut self, ll_ty: &str) -> String {
        let gep = self.next_reg();
        let sz = self.next_reg();
        self.out.push_str(&format!(
            "  {gep} = getelementptr {ll_ty}, ptr null, i32 1\n  {sz} = ptrtoint ptr {gep} to i64\n"
        ));
        sz
    }

    fn emit_ssa_function(&mut self, func: &SsaFunction) {
        self.tmp = 0;
        let ret_ty = self.ssa_ll_type_in(func.ret_ty);
        if func.is_task {
            self.out.push_str(&format!(
                "; MulkIR-SSA v0.3 lowered\ndefine internal void @mulk_task_{}() {{\n",
                func.name
            ));
        } else {
            let mut p_sig: Vec<String> = Vec::new();
            if func.is_closure {
                p_sig.push("ptr %__env".to_string());
            }
            for (i, (_, t)) in func.params.iter().enumerate() {
                p_sig.push(format!("{} %arg_{}", self.ssa_ll_type_in(*t), i));
            }
            self.out.push_str(&format!(
                "; MulkIR-SSA v0.3 lowered\ndefine {ret_ty} @{}({}) {{\n",
                func.name,
                p_sig.join(", ")
            ));
        }

        let mut reg_tys: HashMap<SsaReg, SsaType> = HashMap::new();
        let cap_cnt = func.capture_tys.len();
        for (idx, bb) in func.blocks.iter().enumerate() {
            if idx == 0 {
                self.out.push_str("entry:\n");
                for (slot, (_, sty)) in func.locals.iter().enumerate() {
                    let lt = self.ssa_ll_type_in(*sty);
                    self.out
                        .push_str(&format!("  %slot_{slot} = alloca {lt}\n"));
                }
                if func.is_closure && cap_cnt > 0 {
                    let cap_fields: Vec<String> = func
                        .capture_tys
                        .iter()
                        .map(|t| self.ssa_ll_type_in(*t))
                        .collect();
                    let env_ll = format!("{{ {} }}", cap_fields.join(", "));
                    for (ci, cty) in func.capture_tys.iter().enumerate() {
                        let clt = self.ssa_ll_type_in(*cty);
                        let ep = self.next_reg();
                        let cv = self.next_reg();
                        self.out.push_str(&format!(
                            "  {ep} = getelementptr inbounds {env_ll}, ptr %__env, i32 0, i32 {ci}\n  {cv} = load {clt}, ptr {ep}\n  store {clt} {cv}, ptr %slot_{ci}\n"
                        ));
                    }
                }
                for (pi, (_, pty)) in func.params.iter().enumerate() {
                    let slot = cap_cnt + pi;
                    let lt = self.ssa_ll_type_in(*pty);
                    self.out.push_str(&format!(
                        "  store {lt} %arg_{pi}, ptr %slot_{slot}\n"
                    ));
                }
            } else {
                self.out.push_str(&format!("bb_{}_{}:\n", bb.id, bb.label));
            }
            for (idx, instr) in bb.instrs.iter().enumerate() {
                let line = bb.lines.get(idx).copied().unwrap_or(0);
                self.emit_ssa_instr(instr, line, func, &mut reg_tys);
            }
            match &bb.term {
                SsaTerm::Jump { target } => {
                    let t_bb = &func.blocks[*target];
                    let lbl = if *target == 0 {
                        "entry".to_string()
                    } else {
                        format!("bb_{}_{}", t_bb.id, t_bb.label)
                    };
                    self.out.push_str(&format!("  br label %{lbl}\n"));
                }
                SsaTerm::Branch {
                    cond,
                    then_bb,
                    else_bb,
                } => {
                    let cond_ll = if reg_tys.get(cond) == Some(&SsaType::I64) {
                        let tmp = self.next_reg();
                        self.out
                            .push_str(&format!("  {tmp} = icmp ne i64 %s{cond}, 0\n"));
                        tmp
                    } else {
                        format!("%s{cond}")
                    };
                    let tb = &func.blocks[*then_bb];
                    let eb = &func.blocks[*else_bb];
                    self.out.push_str(&format!(
                        "  br i1 {cond_ll}, label %bb_{}_{}, label %bb_{}_{}\n",
                        tb.id, tb.label, eb.id, eb.label
                    ));
                }
                SsaTerm::Switch {
                    scrutinee,
                    cases,
                    default_bb,
                } => {
                    let scr_ll = if reg_tys.get(scrutinee) == Some(&SsaType::Bool) {
                        let tmp = self.next_reg();
                        self.out
                            .push_str(&format!("  {tmp} = zext i1 %s{scrutinee} to i64\n"));
                        tmp
                    } else {
                        format!("%s{scrutinee}")
                    };
                    let def_b = &func.blocks[*default_bb];
                    let def_lbl = if *default_bb == 0 {
                        "entry".to_string()
                    } else {
                        format!("bb_{}_{}", def_b.id, def_b.label)
                    };
                    self.out.push_str(&format!(
                        "  switch i64 {scr_ll}, label %{def_lbl} [\n"
                    ));
                    for (val, tgt) in cases {
                        let tb = &func.blocks[*tgt];
                        let t_lbl = if *tgt == 0 {
                            "entry".to_string()
                        } else {
                            format!("bb_{}_{}", tb.id, tb.label)
                        };
                        self.out
                            .push_str(&format!("    i64 {val}, label %{t_lbl}\n"));
                    }
                    self.out.push_str("  ]\n");
                }
                SsaTerm::Return { val: Some(r) } => {
                    let rty = reg_tys.get(r).copied().unwrap_or(func.ret_ty);
                    let r_val = self.coerce_ssa_reg(*r, rty, func.ret_ty);
                    self.out.push_str(&format!("  ret {ret_ty} {r_val}\n"));
                }
                SsaTerm::Return { val: None } => {
                    if func.ret_ty == SsaType::Void {
                        self.out.push_str("  ret void\n");
                    } else {
                        self.out.push_str(&format!("  ret {ret_ty} zeroinitializer\n"));
                    }
                }
                SsaTerm::Unreachable => {
                    self.out.push_str("  unreachable\n");
                }
            }
        }
        self.out.push_str("}\n\n");
    }

    fn coerce_ssa_reg(&mut self, reg: SsaReg, from: SsaType, to: SsaType) -> String {
        if from == to {
            return format!("%s{reg}");
        }
        let tmp = self.next_reg();
        match (from, to) {
            (SsaType::I64, SsaType::F64) => {
                self.out
                    .push_str(&format!("  {tmp} = sitofp i64 %s{reg} to double\n"));
                tmp
            }
            (SsaType::Bool, SsaType::I64) => {
                self.out
                    .push_str(&format!("  {tmp} = zext i1 %s{reg} to i64\n"));
                tmp
            }
            (SsaType::I64, SsaType::Bool) => {
                self.out
                    .push_str(&format!("  {tmp} = icmp ne i64 %s{reg}, 0\n"));
                tmp
            }
            _ => format!("%s{reg}"),
        }
    }

    fn emit_ssa_instr(
        &mut self,
        instr: &SsaInstr,
        line: u32,
        func: &SsaFunction,
        reg_tys: &mut HashMap<SsaReg, SsaType>,
    ) {
        match instr {
            SsaInstr::ConstInt { dst, val } => {
                self.out
                    .push_str(&format!("  %s{dst} = add i64 0, {val}\n"));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::ConstFloat { dst, val } => {
                self.out
                    .push_str(&format!("  %s{dst} = fadd double 0.0, {val:.17e}\n"));
                reg_tys.insert(*dst, SsaType::F64);
            }
            SsaInstr::ConstBool { dst, val } => {
                let b = if *val { "true" } else { "false" };
                self.out.push_str(&format!("  %s{dst} = or i1 false, {b}\n"));
                reg_tys.insert(*dst, SsaType::Bool);
            }
            SsaInstr::ConstStr { dst, val } => {
                let (sym, byte_len) = self.add_c_string(val);
                self.out.push_str(&format!(
                    "  %s{dst} = getelementptr inbounds [{byte_len} x i8], ptr {sym}, i64 0, i64 0\n"
                ));
                reg_tys.insert(*dst, SsaType::Str);
            }
            SsaInstr::IntToFloat { dst, src } => {
                self.out
                    .push_str(&format!("  %s{dst} = sitofp i64 %s{src} to double\n"));
                reg_tys.insert(*dst, SsaType::F64);
            }
            SsaInstr::LoadLocal { dst, slot, ty } => {
                let lt = self.ssa_ll_type_in(*ty);
                self.out
                    .push_str(&format!("  %s{dst} = load {lt}, ptr %slot_{slot}\n"));
                reg_tys.insert(*dst, *ty);
            }
            SsaInstr::StoreLocal { slot, val, ty } => {
                let lt = self.ssa_ll_type_in(*ty);
                let from = reg_tys.get(val).copied().unwrap_or(*ty);
                let r_val = self.coerce_ssa_reg(*val, from, *ty);
                self.out
                    .push_str(&format!("  store {lt} {r_val}, ptr %slot_{slot}\n"));
            }
            SsaInstr::BinOp {
                dst,
                op,
                lhs,
                rhs,
                ty,
            } => {
                if matches!(op, SsaBinOp::And | SsaBinOp::Or) {
                    let lf = reg_tys.get(lhs).copied().unwrap_or(SsaType::Bool);
                    let rf = reg_tys.get(rhs).copied().unwrap_or(SsaType::Bool);
                    let l_ir = self.coerce_ssa_reg(*lhs, lf, SsaType::Bool);
                    let r_ir = self.coerce_ssa_reg(*rhs, rf, SsaType::Bool);
                    let mop = if *op == SsaBinOp::And { "and" } else { "or" };
                    self.out
                        .push_str(&format!("  %s{dst} = {mop} i1 {l_ir}, {r_ir}\n"));
                    reg_tys.insert(*dst, SsaType::Bool);
                    return;
                }
                if *ty == SsaType::Bool && matches!(op, SsaBinOp::Eq | SsaBinOp::Ne) {
                    let icmp = if *op == SsaBinOp::Eq { "eq" } else { "ne" };
                    self.out.push_str(&format!(
                        "  %s{dst} = icmp {icmp} i1 %s{lhs}, %s{rhs}\n"
                    ));
                    reg_tys.insert(*dst, SsaType::Bool);
                    return;
                }
                if *ty == SsaType::F64 {
                    self.emit_ssa_f64_binop(*dst, *op, *lhs, *rhs, reg_tys);
                } else {
                    self.emit_ssa_i64_binop(*dst, *op, *lhs, *rhs, line, reg_tys);
                }
            }
            SsaInstr::UnaryOp { dst, op, src, ty } => match op {
                SsaUnaryOp::Neg if *ty == SsaType::F64 => {
                    self.out
                        .push_str(&format!("  %s{dst} = fneg double %s{src}\n"));
                    reg_tys.insert(*dst, SsaType::F64);
                }
                SsaUnaryOp::Neg => {
                    self.needs_arith_rt = true;
                    let is_min = self.next_reg();
                    let trap_lbl = self.next_lbl("ssa_neg_trap");
                    let ok_lbl = self.next_lbl("ssa_neg_ok");
                    let trap_ir = self.emit_stderr_trap("@.mulk_neg_fmt", &format!("i32 {line}"));
                    self.out.push_str(&format!(
                        "  {is_min} = icmp eq i64 %s{src}, -9223372036854775808\n\
                         \x20 br i1 {is_min}, label %{trap_lbl}, label %{ok_lbl}\n\
                         {trap_lbl}:\n{trap_ir}{ok_lbl}:\n\
                         \x20 %s{dst} = sub i64 0, %s{src}\n"
                    ));
                    reg_tys.insert(*dst, SsaType::I64);
                }
                SsaUnaryOp::Not => {
                    let from = reg_tys.get(src).copied().unwrap_or(SsaType::Bool);
                    let src_b = self.coerce_ssa_reg(*src, from, SsaType::Bool);
                    self.out
                        .push_str(&format!("  %s{dst} = xor i1 {src_b}, true\n"));
                    reg_tys.insert(*dst, SsaType::Bool);
                }
            },
            SsaInstr::Call {
                dst,
                callee,
                args,
                ret_ty,
            } => {
                let param_tys = self.ssa.func(callee).map(|f| f.params.clone());
                let mut a_ir = Vec::with_capacity(args.len());
                for (i, &areg) in args.iter().enumerate() {
                    let expected = param_tys
                        .as_ref()
                        .and_then(|ps| ps.get(i))
                        .map(|(_, t)| *t)
                        .or_else(|| reg_tys.get(&areg).copied())
                        .unwrap_or(SsaType::I64);
                    let from = reg_tys.get(&areg).copied().unwrap_or(expected);
                    let rv = self.coerce_ssa_reg(areg, from, expected);
                    a_ir.push(format!("{} {rv}", self.ssa_ll_type_in(expected)));
                }
                let r_ll = self.ssa_ll_type_in(*ret_ty);
                if let Some(d) = dst {
                    self.out.push_str(&format!(
                        "  %s{d} = call {r_ll} @{callee}({})\n",
                        a_ir.join(", ")
                    ));
                    reg_tys.insert(*d, *ret_ty);
                } else {
                    let _ = func;
                    self.out.push_str(&format!(
                        "  call {r_ll} @{callee}({})\n",
                        a_ir.join(", ")
                    ));
                }
            }
            SsaInstr::SendConsole { val, ty } => {
                self.emit_ssa_send_console(*val, *ty, reg_tys);
            }
            SsaInstr::RecordLit {
                dst,
                rec_id,
                fields,
            } => {
                let r_ll = self.ssa_ll_type_in(SsaType::Record(*rec_id));
                let rdef = self.ssa.records[*rec_id as usize].clone();
                let mut cur = "undef".to_string();
                for (i, &fr) in fields.iter().enumerate() {
                    let fty = rdef.fields[i].1;
                    let ft_ll = self.ssa_ll_type_in(fty);
                    let f_from = reg_tys.get(&fr).copied().unwrap_or(fty);
                    let fv = self.coerce_ssa_reg(fr, f_from, fty);
                    let next = if i + 1 == fields.len() {
                        format!("%s{dst}")
                    } else {
                        self.next_reg()
                    };
                    self.out.push_str(&format!(
                        "  {next} = insertvalue {r_ll} {cur}, {ft_ll} {fv}, {i}\n"
                    ));
                    cur = next;
                }
                if fields.is_empty() {
                    self.out.push_str(&format!("  %s{dst} = insertvalue {r_ll} undef, i8 0, 0\n"));
                }
                reg_tys.insert(*dst, SsaType::Record(*rec_id));
            }
            SsaInstr::FieldGet {
                dst,
                obj,
                rec_id,
                field_idx,
                ty,
            } => {
                let r_ll = self.ssa_ll_type_in(SsaType::Record(*rec_id));
                self.out.push_str(&format!(
                    "  %s{dst} = extractvalue {r_ll} %s{obj}, {field_idx}\n"
                ));
                reg_tys.insert(*dst, *ty);
            }
            SsaInstr::FieldSet {
                dst,
                obj,
                rec_id,
                field_idx,
                val,
            } => {
                let r_ll = self.ssa_ll_type_in(SsaType::Record(*rec_id));
                let fty = self.ssa.records[*rec_id as usize].fields[*field_idx as usize].1;
                let ft_ll = self.ssa_ll_type_in(fty);
                let from = reg_tys.get(val).copied().unwrap_or(fty);
                let vv = self.coerce_ssa_reg(*val, from, fty);
                self.out.push_str(&format!(
                    "  %s{dst} = insertvalue {r_ll} %s{obj}, {ft_ll} {vv}, {field_idx}\n"
                ));
                reg_tys.insert(*dst, SsaType::Record(*rec_id));
            }
            SsaInstr::EnumConstruct {
                dst,
                enum_id,
                tag,
                fields,
            } => {
                let mut payload_ptr = "null".to_string();
                if !fields.is_empty() {
                    self.needs_alloc = true;
                    let vdef = self.ssa.enums[*enum_id as usize]
                        .variants
                        .iter()
                        .find(|v| v.tag == *tag)
                        .expect("verified enum variant")
                        .clone();
                    let ft_strs: Vec<String> = vdef
                        .fields
                        .iter()
                        .map(|ft| self.ssa_ll_type_in(*ft))
                        .collect();
                    let v_ll = format!("{{ {} }}", ft_strs.join(", "));
                    let sz = self.ssa_ll_sizeof(&v_ll);
                    let p = self.next_reg();
                    self.out.push_str(&format!("  {p} = call ptr @calloc(i64 1, i64 {sz})\n"));
                    for (fi, &fr) in fields.iter().enumerate() {
                        let fty = vdef.fields[fi];
                        let ft_ll = self.ssa_ll_type_in(fty);
                        let from = reg_tys.get(&fr).copied().unwrap_or(fty);
                        let fv = self.coerce_ssa_reg(fr, from, fty);
                        let gp = self.next_reg();
                        self.out.push_str(&format!(
                            "  {gp} = getelementptr inbounds {v_ll}, ptr {p}, i32 0, i32 {fi}\n  store {ft_ll} {fv}, ptr {gp}\n"
                        ));
                    }
                    payload_ptr = p;
                }
                let t0 = self.next_reg();
                self.out.push_str(&format!(
                    "  {t0} = insertvalue {{ i64, ptr }} undef, i64 {tag}, 0\n  %s{dst} = insertvalue {{ i64, ptr }} {t0}, ptr {payload_ptr}, 1\n"
                ));
                reg_tys.insert(*dst, SsaType::Enum(*enum_id));
            }
            SsaInstr::EnumTag { dst, obj, .. } => {
                self.out.push_str(&format!(
                    "  %s{dst} = extractvalue {{ i64, ptr }} %s{obj}, 0\n"
                ));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::EnumFieldGet {
                dst,
                obj,
                enum_id,
                tag,
                field_idx,
                ty,
            } => {
                let vdef = self.ssa.enums[*enum_id as usize]
                    .variants
                    .iter()
                    .find(|v| v.tag == *tag)
                    .expect("verified enum variant")
                    .clone();
                let ft_strs: Vec<String> = vdef
                    .fields
                    .iter()
                    .map(|ft| self.ssa_ll_type_in(*ft))
                    .collect();
                let v_ll = format!("{{ {} }}", ft_strs.join(", "));
                let f_ll = self.ssa_ll_type_in(*ty);
                let pl = self.next_reg();
                let gp = self.next_reg();
                self.out.push_str(&format!(
                    "  {pl} = extractvalue {{ i64, ptr }} %s{obj}, 1\n  {gp} = getelementptr inbounds {v_ll}, ptr {pl}, i32 0, i32 {field_idx}\n  %s{dst} = load {f_ll}, ptr {gp}\n"
                ));
                reg_tys.insert(*dst, *ty);
            }
            SsaInstr::ArrayLit { dst, arr_id, elems } => {
                self.needs_alloc = true;
                let elem_ty = self.ssa.arrays[*arr_id as usize].elem;
                let e_ll = self.ssa_ll_type_in(elem_ty);
                let esz = self.ssa_ll_sizeof(&e_ll);
                let len = elems.len() as i64;
                let cap = if len > 0 { len } else { 4 };
                let hdr = format!("%s{dst}");
                let buf = self.next_reg();
                let dp = self.next_reg();
                let lp = self.next_reg();
                let cp = self.next_reg();
                self.out.push_str(&format!(
                    "  {hdr} = call ptr @calloc(i64 1, i64 24)\n\
                     \x20 {buf} = call ptr @calloc(i64 {cap}, i64 {esz})\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {hdr}, i32 0, i32 0\n\
                     \x20 store ptr {buf}, ptr {dp}\n\
                     \x20 {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {hdr}, i32 0, i32 1\n\
                     \x20 store i64 {len}, ptr {lp}\n\
                     \x20 {cp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {hdr}, i32 0, i32 2\n\
                     \x20 store i64 {cap}, ptr {cp}\n"
                ));
                for (i, &er) in elems.iter().enumerate() {
                    let from = reg_tys.get(&er).copied().unwrap_or(elem_ty);
                    let ev = self.coerce_ssa_reg(er, from, elem_ty);
                    let gp = self.next_reg();
                    self.out.push_str(&format!(
                        "  {gp} = getelementptr inbounds {e_ll}, ptr {buf}, i64 {i}\n  store {e_ll} {ev}, ptr {gp}\n"
                    ));
                }
                reg_tys.insert(*dst, SsaType::Array(*arr_id));
            }
            SsaInstr::ListNew { dst, arr_id } => {
                self.needs_alloc = true;
                let elem_ty = self.ssa.arrays[*arr_id as usize].elem;
                let e_ll = self.ssa_ll_type_in(elem_ty);
                let esz = self.ssa_ll_sizeof(&e_ll);
                let hdr = format!("%s{dst}");
                let buf = self.next_reg();
                let dp = self.next_reg();
                let cp = self.next_reg();
                self.out.push_str(&format!(
                    "  {hdr} = call ptr @calloc(i64 1, i64 24)\n\
                     \x20 {buf} = call ptr @calloc(i64 8, i64 {esz})\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {hdr}, i32 0, i32 0\n\
                     \x20 store ptr {buf}, ptr {dp}\n\
                     \x20 {cp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {hdr}, i32 0, i32 2\n\
                     \x20 store i64 8, ptr {cp}\n"
                ));
                reg_tys.insert(*dst, SsaType::Array(*arr_id));
            }
            SsaInstr::ArrayLen { dst, arr, .. } => {
                let lp = self.next_reg();
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 1\n  %s{dst} = load i64, ptr {lp}\n"
                ));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::ArrayGet {
                dst,
                arr,
                idx,
                elem_ty,
                ..
            } => {
                self.needs_arith_rt = true;
                let e_ll = self.ssa_ll_type_in(*elem_ty);
                let lp = self.next_reg();
                let len = self.next_reg();
                let neg = self.next_reg();
                let ge = self.next_reg();
                let bad = self.next_reg();
                let trap_lbl = self.next_lbl("ssa_oob_trap");
                let ok_lbl = self.next_lbl("ssa_oob_ok");
                let (oob_sym, oob_len) = self.add_c_string("panic: array index %lld out of bounds at line %d\n");
                let oob_gep = self.next_reg();
                let fmt_arg = format!("i64 %s{idx}, i32 {line}");
                let trap_ir = self.emit_stderr_trap(&oob_gep, &fmt_arg);
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {neg} = icmp slt i64 %s{idx}, 0\n\
                     \x20 {ge} = icmp sge i64 %s{idx}, {len}\n\
                     \x20 {bad} = or i1 {neg}, {ge}\n\
                     \x20 br i1 {bad}, label %{trap_lbl}, label %{ok_lbl}\n\
                     {trap_lbl}:\n\
                     \x20 {oob_gep} = getelementptr inbounds [{oob_len} x i8], ptr {oob_sym}, i64 0, i64 0\n\
                     {trap_ir}{ok_lbl}:\n"
                ));
                let dp = self.next_reg();
                let buf = self.next_reg();
                let ep = self.next_reg();
                self.out.push_str(&format!(
                    "  {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 0\n\
                     \x20 {buf} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds {e_ll}, ptr {buf}, i64 %s{idx}\n\
                     \x20 %s{dst} = load {e_ll}, ptr {ep}\n"
                ));
                reg_tys.insert(*dst, *elem_ty);
            }
            SsaInstr::ArraySet {
                arr,
                idx,
                val,
                elem_ty,
                ..
            } => {
                self.needs_arith_rt = true;
                let e_ll = self.ssa_ll_type_in(*elem_ty);
                let lp = self.next_reg();
                let len = self.next_reg();
                let neg = self.next_reg();
                let ge = self.next_reg();
                let bad = self.next_reg();
                let trap_lbl = self.next_lbl("ssa_oob_trap");
                let ok_lbl = self.next_lbl("ssa_oob_ok");
                let (oob_sym, oob_len) = self.add_c_string("panic: array index %lld out of bounds at line %d\n");
                let oob_gep = self.next_reg();
                let fmt_arg = format!("i64 %s{idx}, i32 {line}");
                let trap_ir = self.emit_stderr_trap(&oob_gep, &fmt_arg);
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {neg} = icmp slt i64 %s{idx}, 0\n\
                     \x20 {ge} = icmp sge i64 %s{idx}, {len}\n\
                     \x20 {bad} = or i1 {neg}, {ge}\n\
                     \x20 br i1 {bad}, label %{trap_lbl}, label %{ok_lbl}\n\
                     {trap_lbl}:\n\
                     \x20 {oob_gep} = getelementptr inbounds [{oob_len} x i8], ptr {oob_sym}, i64 0, i64 0\n\
                     {trap_ir}{ok_lbl}:\n"
                ));
                let dp = self.next_reg();
                let buf = self.next_reg();
                let ep = self.next_reg();
                let from = reg_tys.get(val).copied().unwrap_or(*elem_ty);
                let vv = self.coerce_ssa_reg(*val, from, *elem_ty);
                self.out.push_str(&format!(
                    "  {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 0\n\
                     \x20 {buf} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds {e_ll}, ptr {buf}, i64 %s{idx}\n\
                     \x20 store {e_ll} {vv}, ptr {ep}\n"
                ));
            }
            SsaInstr::ListPush {
                arr, val, elem_ty, ..
            } => {
                self.needs_alloc = true;
                let e_ll = self.ssa_ll_type_in(*elem_ty);
                let esz = self.ssa_ll_sizeof(&e_ll);
                let lp = self.next_reg();
                let len = self.next_reg();
                let cp = self.next_reg();
                let cap = self.next_reg();
                let full = self.next_reg();
                let grow_lbl = self.next_lbl("ssa_push_grow");
                let ok_lbl = self.next_lbl("ssa_push_ok");
                let dp_g = self.next_reg();
                let old_buf = self.next_reg();
                let new_cap = self.next_reg();
                let new_bytes = self.next_reg();
                let new_buf = self.next_reg();
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {cp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 2\n\
                     \x20 {cap} = load i64, ptr {cp}\n\
                     \x20 {full} = icmp sge i64 {len}, {cap}\n\
                     \x20 br i1 {full}, label %{grow_lbl}, label %{ok_lbl}\n\
                     {grow_lbl}:\n\
                     \x20 {dp_g} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 0\n\
                     \x20 {old_buf} = load ptr, ptr {dp_g}\n\
                     \x20 {new_cap} = mul i64 {cap}, 2\n\
                     \x20 {new_bytes} = mul i64 {new_cap}, {esz}\n\
                     \x20 {new_buf} = call ptr @realloc(ptr {old_buf}, i64 {new_bytes})\n\
                     \x20 store ptr {new_buf}, ptr {dp_g}\n\
                     \x20 store i64 {new_cap}, ptr {cp}\n\
                     \x20 br label %{ok_lbl}\n\
                     {ok_lbl}:\n"
                ));
                let dp = self.next_reg();
                let buf = self.next_reg();
                let ep = self.next_reg();
                let nlen = self.next_reg();
                let from = reg_tys.get(val).copied().unwrap_or(*elem_ty);
                let vv = self.coerce_ssa_reg(*val, from, *elem_ty);
                self.out.push_str(&format!(
                    "  {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{arr}, i32 0, i32 0\n\
                     \x20 {buf} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds {e_ll}, ptr {buf}, i64 {len}\n\
                     \x20 store {e_ll} {vv}, ptr {ep}\n\
                     \x20 {nlen} = add i64 {len}, 1\n\
                     \x20 store i64 {nlen}, ptr {lp}\n"
                ));
            }
            SsaInstr::ClosureMake {
                dst,
                fn_id,
                helper_fn,
                captures,
            } => {
                let mut env_ptr = "null".to_string();
                if !captures.is_empty() {
                    self.needs_alloc = true;
                    let cap_tys: Vec<SsaType> = captures
                        .iter()
                        .map(|r| reg_tys.get(r).copied().unwrap_or(SsaType::I64))
                        .collect();
                    let ft_strs: Vec<String> =
                        cap_tys.iter().map(|t| self.ssa_ll_type_in(*t)).collect();
                    let env_ll = format!("{{ {} }}", ft_strs.join(", "));
                    let sz = self.ssa_ll_sizeof(&env_ll);
                    let ep = self.next_reg();
                    self.out
                        .push_str(&format!("  {ep} = call ptr @calloc(i64 1, i64 {sz})\n"));
                    for (ci, (&cr, &cty)) in captures.iter().zip(&cap_tys).enumerate() {
                        let clt = self.ssa_ll_type_in(cty);
                        let gp = self.next_reg();
                        self.out.push_str(&format!(
                            "  {gp} = getelementptr inbounds {env_ll}, ptr {ep}, i32 0, i32 {ci}\n  store {clt} %s{cr}, ptr {gp}\n"
                        ));
                    }
                    env_ptr = ep;
                }
                let t0 = self.next_reg();
                self.out.push_str(&format!(
                    "  {t0} = insertvalue {{ ptr, ptr }} undef, ptr @{helper_fn}, 0\n  %s{dst} = insertvalue {{ ptr, ptr }} {t0}, ptr {env_ptr}, 1\n"
                ));
                reg_tys.insert(*dst, SsaType::Fn(*fn_id));
            }
            SsaInstr::ClosureCall {
                dst,
                callee,
                fn_id,
                args,
                ret_ty,
            } => {
                let fptr = self.next_reg();
                let eptr = self.next_reg();
                self.out.push_str(&format!(
                    "  {fptr} = extractvalue {{ ptr, ptr }} %s{callee}, 0\n  {eptr} = extractvalue {{ ptr, ptr }} %s{callee}, 1\n"
                ));
                let param_tys = self.ssa.closures[*fn_id as usize].params.clone();
                let mut a_ir = vec![format!("ptr {eptr}")];
                for (i, &areg) in args.iter().enumerate() {
                    let expected = param_tys.get(i).copied().unwrap_or(SsaType::I64);
                    let from = reg_tys.get(&areg).copied().unwrap_or(expected);
                    let rv = self.coerce_ssa_reg(areg, from, expected);
                    a_ir.push(format!("{} {rv}", self.ssa_ll_type_in(expected)));
                }
                let r_ll = self.ssa_ll_type_in(*ret_ty);
                if let Some(d) = dst {
                    self.out.push_str(&format!(
                        "  %s{d} = call {r_ll} {fptr}({})\n",
                        a_ir.join(", ")
                    ));
                    reg_tys.insert(*d, *ret_ty);
                } else {
                    self.out.push_str(&format!(
                        "  call {r_ll} {fptr}({})\n",
                        a_ir.join(", ")
                    ));
                }
            }
            SsaInstr::OptNone { dst, opt_id } => {
                let o_ll = self.ssa_ll_type_in(SsaType::Opt(*opt_id));
                let inner = self.ssa.opts[*opt_id as usize];
                let i_ll = self.ssa_ll_type_in(inner);
                let z = match inner {
                    SsaType::F64 => "0.0",
                    SsaType::Bool | SsaType::I64 => "0",
                    SsaType::Str | SsaType::Array(_) | SsaType::Bytes | SsaType::AtomicI64 => "null",
                    _ => "zeroinitializer",
                };
                let t0 = self.next_reg();
                self.out.push_str(&format!(
                    "  {t0} = insertvalue {o_ll} undef, i1 0, 0\n  %s{dst} = insertvalue {o_ll} {t0}, {i_ll} {z}, 1\n"
                ));
                reg_tys.insert(*dst, SsaType::Opt(*opt_id));
            }
            SsaInstr::OptSome { dst, opt_id, val } => {
                let o_ll = self.ssa_ll_type_in(SsaType::Opt(*opt_id));
                let inner = self.ssa.opts[*opt_id as usize];
                let i_ll = self.ssa_ll_type_in(inner);
                let from = reg_tys.get(val).copied().unwrap_or(inner);
                let vv = self.coerce_ssa_reg(*val, from, inner);
                let t0 = self.next_reg();
                self.out.push_str(&format!(
                    "  {t0} = insertvalue {o_ll} undef, i1 1, 0\n  %s{dst} = insertvalue {o_ll} {t0}, {i_ll} {vv}, 1\n"
                ));
                reg_tys.insert(*dst, SsaType::Opt(*opt_id));
            }
            SsaInstr::OptIsSome { dst, opt, opt_id } => {
                let o_ll = self.ssa_ll_type_in(SsaType::Opt(*opt_id));
                self.out.push_str(&format!("  %s{dst} = extractvalue {o_ll} %s{opt}, 0\n"));
                reg_tys.insert(*dst, SsaType::Bool);
            }
            SsaInstr::OptUnwrap {
                dst,
                opt,
                opt_id,
                inner_ty,
                line: uline,
            } => {
                self.needs_arith_rt = true;
                let o_ll = self.ssa_ll_type_in(SsaType::Opt(*opt_id));
                let ok_r = self.next_reg();
                let ok_lbl = self.next_lbl("ssa_opt_ok");
                let trap_lbl = self.next_lbl("ssa_opt_trap");
                let (sym, slen) = self.add_c_string("panic: unwrap of none optional at line %d\n");
                let gep = self.next_reg();
                let trap_ir = self.emit_stderr_trap(&gep, &format!("i32 {uline}"));
                self.out.push_str(&format!(
                    "  {ok_r} = extractvalue {o_ll} %s{opt}, 0\n\
                     \x20 br i1 {ok_r}, label %{ok_lbl}, label %{trap_lbl}\n\
                     {trap_lbl}:\n\
                     \x20 {gep} = getelementptr inbounds [{slen} x i8], ptr {sym}, i64 0, i64 0\n\
                     {trap_ir}{ok_lbl}:\n\
                     \x20 %s{dst} = extractvalue {o_ll} %s{opt}, 1\n"
                ));
                reg_tys.insert(*dst, *inner_ty);
            }
            SsaInstr::BytesNew { dst } => {
                self.needs_alloc = true;
                let buf = self.next_reg();
                let dp = self.next_reg();
                let cp = self.next_reg();
                self.out.push_str(&format!(
                    "  %s{dst} = call ptr @calloc(i64 1, i64 24)\n\
                     \x20 {buf} = call ptr @calloc(i64 32, i64 1)\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{dst}, i32 0, i32 0\n\
                     \x20 store ptr {buf}, ptr {dp}\n\
                     \x20 {cp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{dst}, i32 0, i32 2\n\
                     \x20 store i64 32, ptr {cp}\n"
                ));
                reg_tys.insert(*dst, SsaType::Bytes);
            }
            SsaInstr::BytesPush { buf, val, line: bline } => {
                self.needs_alloc = true;
                self.needs_arith_rt = true;
                let neg = self.next_reg();
                let hi = self.next_reg();
                let bad = self.next_reg();
                let r_trap = self.next_lbl("ssa_brange_trap");
                let r_ok = self.next_lbl("ssa_brange_ok");
                let (sym, slen) = self.add_c_string("panic: Bytes.addByte value %lld out of 0..255 range at line %d\n");
                let gep = self.next_reg();
                let trap_ir = self.emit_stderr_trap(&gep, &format!("i64 %s{val}, i32 {bline}"));
                let lp = self.next_reg();
                let len = self.next_reg();
                let cp = self.next_reg();
                let cap = self.next_reg();
                let full = self.next_reg();
                let g_lbl = self.next_lbl("ssa_bpush_grow");
                let o_lbl = self.next_lbl("ssa_bpush_ok");
                let dp_g = self.next_reg();
                let old_d = self.next_reg();
                let nc = self.next_reg();
                let nd = self.next_reg();
                let dp = self.next_reg();
                let dptr = self.next_reg();
                let ep = self.next_reg();
                let bv = self.next_reg();
                let nlen = self.next_reg();
                self.out.push_str(&format!(
                    "  {neg} = icmp slt i64 %s{val}, 0\n\
                     \x20 {hi} = icmp sgt i64 %s{val}, 255\n\
                     \x20 {bad} = or i1 {neg}, {hi}\n\
                     \x20 br i1 {bad}, label %{r_trap}, label %{r_ok}\n\
                     {r_trap}:\n\
                     \x20 {gep} = getelementptr inbounds [{slen} x i8], ptr {sym}, i64 0, i64 0\n\
                     {trap_ir}{r_ok}:\n\
                     \x20 {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {cp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 2\n\
                     \x20 {cap} = load i64, ptr {cp}\n\
                     \x20 {full} = icmp sge i64 {len}, {cap}\n\
                     \x20 br i1 {full}, label %{g_lbl}, label %{o_lbl}\n\
                     {g_lbl}:\n\
                     \x20 {dp_g} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 0\n\
                     \x20 {old_d} = load ptr, ptr {dp_g}\n\
                     \x20 {nc} = mul i64 {cap}, 2\n\
                     \x20 {nd} = call ptr @realloc(ptr {old_d}, i64 {nc})\n\
                     \x20 store ptr {nd}, ptr {dp_g}\n\
                     \x20 store i64 {nc}, ptr {cp}\n\
                     \x20 br label %{o_lbl}\n\
                     {o_lbl}:\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 0\n\
                     \x20 {dptr} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds i8, ptr {dptr}, i64 {len}\n\
                     \x20 {bv} = trunc i64 %s{val} to i8\n\
                     \x20 store i8 {bv}, ptr {ep}\n\
                     \x20 {nlen} = add i64 {len}, 1\n\
                     \x20 store i64 {nlen}, ptr {lp}\n"
                ));
            }
            SsaInstr::BytesLen { dst, buf } => {
                let lp = self.next_reg();
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 1\n  %s{dst} = load i64, ptr {lp}\n"
                ));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::BytesGet { dst, buf, idx, line: bline } => {
                self.needs_arith_rt = true;
                let lp = self.next_reg();
                let len = self.next_reg();
                let neg = self.next_reg();
                let ge = self.next_reg();
                let bad = self.next_reg();
                let t_lbl = self.next_lbl("ssa_boob_trap");
                let o_lbl = self.next_lbl("ssa_boob_ok");
                let (sym, slen) = self.add_c_string("panic: bytes index %lld out of bounds at line %d\n");
                let gep = self.next_reg();
                let trap_ir = self.emit_stderr_trap(&gep, &format!("i64 %s{idx}, i32 {bline}"));
                let dp = self.next_reg();
                let dptr = self.next_reg();
                let ep = self.next_reg();
                let b8 = self.next_reg();
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {neg} = icmp slt i64 %s{idx}, 0\n\
                     \x20 {ge} = icmp sge i64 %s{idx}, {len}\n\
                     \x20 {bad} = or i1 {neg}, {ge}\n\
                     \x20 br i1 {bad}, label %{t_lbl}, label %{o_lbl}\n\
                     {t_lbl}:\n\
                     \x20 {gep} = getelementptr inbounds [{slen} x i8], ptr {sym}, i64 0, i64 0\n\
                     {trap_ir}{o_lbl}:\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 0\n\
                     \x20 {dptr} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds i8, ptr {dptr}, i64 %s{idx}\n\
                     \x20 {b8} = load i8, ptr {ep}\n\
                     \x20 %s{dst} = zext i8 {b8} to i64\n"
                ));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::BytesSet { buf, idx, val, line: bline } => {
                self.needs_arith_rt = true;
                let lp = self.next_reg();
                let len = self.next_reg();
                let neg = self.next_reg();
                let ge = self.next_reg();
                let boob = self.next_reg();
                let bneg = self.next_reg();
                let bhi = self.next_reg();
                let bad = self.next_reg();
                let t_lbl = self.next_lbl("ssa_bset_trap");
                let o_lbl = self.next_lbl("ssa_bset_ok");
                let (sym, slen) = self.add_c_string("panic: Bytes.set index/value %lld/%lld out of bounds at line %d\n");
                let gep = self.next_reg();
                let trap_ir = self.emit_stderr_trap(&gep, &format!("i64 %s{idx}, i64 %s{val}, i32 {bline}"));
                let dp = self.next_reg();
                let dptr = self.next_reg();
                let ep = self.next_reg();
                let bv = self.next_reg();
                self.out.push_str(&format!(
                    "  {lp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 1\n\
                     \x20 {len} = load i64, ptr {lp}\n\
                     \x20 {neg} = icmp slt i64 %s{idx}, 0\n\
                     \x20 {ge} = icmp sge i64 %s{idx}, {len}\n\
                     \x20 {boob} = or i1 {neg}, {ge}\n\
                     \x20 {bneg} = icmp slt i64 %s{val}, 0\n\
                     \x20 {bhi} = icmp sgt i64 %s{val}, 255\n\
                     \x20 {bad} = or i1 {boob}, {bneg}\n"
                ));
                let bad2 = self.next_reg();
                self.out.push_str(&format!(
                    "  {bad2} = or i1 {bad}, {bhi}\n\
                     \x20 br i1 {bad2}, label %{t_lbl}, label %{o_lbl}\n\
                     {t_lbl}:\n\
                     \x20 {gep} = getelementptr inbounds [{slen} x i8], ptr {sym}, i64 0, i64 0\n\
                     {trap_ir}{o_lbl}:\n\
                     \x20 {dp} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr %s{buf}, i32 0, i32 0\n\
                     \x20 {dptr} = load ptr, ptr {dp}\n\
                     \x20 {ep} = getelementptr inbounds i8, ptr {dptr}, i64 %s{idx}\n\
                     \x20 {bv} = trunc i64 %s{val} to i8\n\
                     \x20 store i8 {bv}, ptr {ep}\n"
                ));
            }
            SsaInstr::AtomicNew { dst, init } => {
                self.needs_alloc = true;
                self.out.push_str(&format!(
                    "  %s{dst} = call ptr @calloc(i64 1, i64 8)\n  store atomic i64 %s{init}, ptr %s{dst} seq_cst, align 8\n"
                ));
                reg_tys.insert(*dst, SsaType::AtomicI64);
            }
            SsaInstr::AtomicLoad { dst, atom } => {
                self.out.push_str(&format!(
                    "  %s{dst} = load atomic i64, ptr %s{atom} seq_cst, align 8\n"
                ));
                reg_tys.insert(*dst, SsaType::I64);
            }
            SsaInstr::AtomicStore { atom, val } => {
                self.out.push_str(&format!(
                    "  store atomic i64 %s{val}, ptr %s{atom} seq_cst, align 8\n"
                ));
            }
            SsaInstr::AtomicAdd {
                dst,
                atom,
                delta,
                checked,
                line: aline,
            } => {
                let old = self.next_reg();
                if *checked {
                    self.needs_arith_rt = true;
                    let pair = self.next_reg();
                    let ovf = self.next_reg();
                    let t_lbl = self.next_lbl("ssa_aadd_trap");
                    let o_lbl = self.next_lbl("ssa_aadd_ok");
                    let (sym, slen) = self.add_c_string("panic: atomic add overflow at line %d\n");
                    let gep = self.next_reg();
                    let trap_ir = self.emit_stderr_trap(&gep, &format!("i32 {aline}"));
                    self.out.push_str(&format!(
                        "  {old} = atomicrmw add ptr %s{atom}, i64 %s{delta} seq_cst, align 8\n\
                         \x20 {pair} = call {{ i64, i1 }} @llvm.sadd.with.overflow.i64(i64 {old}, i64 %s{delta})\n\
                         \x20 {ovf} = extractvalue {{ i64, i1 }} {pair}, 1\n\
                         \x20 br i1 {ovf}, label %{t_lbl}, label %{o_lbl}\n\
                         {t_lbl}:\n\
                         \x20 {gep} = getelementptr inbounds [{slen} x i8], ptr {sym}, i64 0, i64 0\n\
                         {trap_ir}{o_lbl}:\n\
                         \x20 %s{dst} = extractvalue {{ i64, i1 }} {pair}, 0\n"
                    ));
                } else {
                    self.out.push_str(&format!(
                        "  {old} = atomicrmw add ptr %s{atom}, i64 %s{delta} seq_cst, align 8\n\
                         \x20 %s{dst} = add i64 {old}, %s{delta}\n"
                    ));
                }
                reg_tys.insert(*dst, SsaType::I64);
            }
        }
    }

    fn emit_ssa_i64_binop(
        &mut self,
        dst: SsaReg,
        op: SsaBinOp,
        lhs: SsaReg,
        rhs: SsaReg,
        line: u32,
        reg_tys: &mut HashMap<SsaReg, SsaType>,
    ) {
        let icmp = match op {
            SsaBinOp::Eq => Some("eq"),
            SsaBinOp::Ne => Some("ne"),
            SsaBinOp::Lt => Some("slt"),
            SsaBinOp::Le => Some("sle"),
            SsaBinOp::Gt => Some("sgt"),
            SsaBinOp::Ge => Some("sge"),
            _ => None,
        };
        if let Some(pred) = icmp {
            self.out.push_str(&format!(
                "  %s{dst} = icmp {pred} i64 %s{lhs}, %s{rhs}\n"
            ));
            reg_tys.insert(dst, SsaType::Bool);
            return;
        }
        self.needs_arith_rt = true;
        if let Some((intr, op_sym)) = match op {
            SsaBinOp::Add => Some(("llvm.sadd.with.overflow.i64", "@.mulk_op_add")),
            SsaBinOp::Sub => Some(("llvm.ssub.with.overflow.i64", "@.mulk_op_sub")),
            SsaBinOp::Mul => Some(("llvm.smul.with.overflow.i64", "@.mulk_op_mul")),
            _ => None,
        } {
            let pair = self.next_reg();
            let flag = self.next_reg();
            let trap_lbl = self.next_lbl("ssa_ovf_trap");
            let ok_lbl = self.next_lbl("ssa_ovf_ok");
            let trap_ir = self.emit_stderr_trap("@.mulk_ovf_fmt", &format!("ptr {op_sym}, i32 {line}"));
            self.out.push_str(&format!(
                "  {pair} = call {{ i64, i1 }} @{intr}(i64 %s{lhs}, i64 %s{rhs})\n\
                 \x20 {flag} = extractvalue {{ i64, i1 }} {pair}, 1\n\
                 \x20 br i1 {flag}, label %{trap_lbl}, label %{ok_lbl}\n\
                 {trap_lbl}:\n{trap_ir}{ok_lbl}:\n\
                 \x20 %s{dst} = extractvalue {{ i64, i1 }} {pair}, 0\n"
            ));
            reg_tys.insert(dst, SsaType::I64);
            return;
        }
        let ll_op = if op == SsaBinOp::Div { "sdiv" } else { "srem" };
        let zcmp = self.next_reg();
        let trap_lbl = self.next_lbl("ssa_div_trap");
        let ok_lbl = self.next_lbl("ssa_div_ok");
        let trap_ir = self.emit_stderr_trap("@.mulk_div_fmt", &format!("i32 {line}"));
        self.out.push_str(&format!(
            "  {zcmp} = icmp eq i64 %s{rhs}, 0\n\
             \x20 br i1 {zcmp}, label %{trap_lbl}, label %{ok_lbl}\n\
             {trap_lbl}:\n{trap_ir}{ok_lbl}:\n"
        ));
        if op == SsaBinOp::Div {
            let is_min = self.next_reg();
            let is_neg1 = self.next_reg();
            let both = self.next_reg();
            let ov_trap = self.next_lbl("ssa_div_ovf_trap");
            let ov_ok = self.next_lbl("ssa_div_ovf_ok");
            let ov_ir = self.emit_stderr_trap(
                "@.mulk_ovf_fmt",
                &format!("ptr @.mulk_op_div, i32 {line}"),
            );
            self.out.push_str(&format!(
                "  {is_min} = icmp eq i64 %s{lhs}, -9223372036854775808\n\
                 \x20 {is_neg1} = icmp eq i64 %s{rhs}, -1\n\
                 \x20 {both} = and i1 {is_min}, {is_neg1}\n\
                 \x20 br i1 {both}, label %{ov_trap}, label %{ov_ok}\n\
                 {ov_trap}:\n{ov_ir}{ov_ok}:\n"
            ));
        }
        self.out.push_str(&format!(
            "  %s{dst} = {ll_op} i64 %s{lhs}, %s{rhs}\n"
        ));
        reg_tys.insert(dst, SsaType::I64);
    }

    fn emit_ssa_f64_binop(
        &mut self,
        dst: SsaReg,
        op: SsaBinOp,
        lhs: SsaReg,
        rhs: SsaReg,
        reg_tys: &mut HashMap<SsaReg, SsaType>,
    ) {
        let fcmp = match op {
            SsaBinOp::Eq => Some("oeq"),
            SsaBinOp::Ne => Some("one"),
            SsaBinOp::Lt => Some("olt"),
            SsaBinOp::Le => Some("ole"),
            SsaBinOp::Gt => Some("ogt"),
            SsaBinOp::Ge => Some("oge"),
            _ => None,
        };
        if let Some(pred) = fcmp {
            self.out.push_str(&format!(
                "  %s{dst} = fcmp {pred} double %s{lhs}, %s{rhs}\n"
            ));
            reg_tys.insert(dst, SsaType::Bool);
            return;
        }
        let fop = match op {
            SsaBinOp::Add => "fadd",
            SsaBinOp::Sub => "fsub",
            SsaBinOp::Mul => "fmul",
            SsaBinOp::Div => "fdiv",
            SsaBinOp::Mod => "frem",
            _ => {
                self.unsupported(0, &format!("floating-point SSA op `{:?}`", op));
                "fadd"
            }
        };
        self.out.push_str(&format!(
            "  %s{dst} = {fop} double %s{lhs}, %s{rhs}\n"
        ));
        reg_tys.insert(dst, SsaType::F64);
    }

    fn emit_ssa_send_console(
        &mut self,
        val: SsaReg,
        ty: SsaType,
        reg_tys: &HashMap<SsaReg, SsaType>,
    ) {
        let actual_ty = reg_tys.get(&val).copied().unwrap_or(ty);
        match actual_ty {
            SsaType::Str => {
                self.out.push_str(&format!("  call i32 @puts(ptr %s{val})\n"));
            }
            SsaType::I64 => {
                let gep = self.next_reg();
                self.out.push_str(&format!(
                    "  {gep} = getelementptr inbounds [16 x i8], ptr @.fmt_i64, i64 0, i64 0\n\
                     \x20 call i32 (ptr, ...) @printf(ptr {gep}, i64 %s{val})\n"
                ));
            }
            SsaType::F64 => {
                let gep = self.next_reg();
                self.out.push_str(&format!(
                    "  {gep} = getelementptr inbounds [16 x i8], ptr @.fmt_f64, i64 0, i64 0\n\
                     \x20 call i32 (ptr, ...) @printf(ptr {gep}, double %s{val})\n"
                ));
            }
            SsaType::Bool => {
                let tp = self.next_reg();
                let fp = self.next_reg();
                let sel = self.next_reg();
                self.out.push_str(&format!(
                    "  {tp} = getelementptr inbounds [15 x i8], ptr @.str_true, i64 0, i64 0\n\
                     \x20 {fp} = getelementptr inbounds [16 x i8], ptr @.str_false, i64 0, i64 0\n\
                     \x20 {sel} = select i1 %s{val}, ptr {tp}, ptr {fp}\n\
                     \x20 call i32 @puts(ptr {sel})\n"
                ));
            }
            SsaType::Void
            | SsaType::Record(_)
            | SsaType::Enum(_)
            | SsaType::Array(_)
            | SsaType::Fn(_)
            | SsaType::Opt(_)
            | SsaType::Bytes
            | SsaType::AtomicI64 => {}
        }
    }

    fn add_c_string(&mut self, s: &str) -> (String, usize) {
        let lbl = self.next_lbl("str");
        let sym = format!("@.{}", lbl);
        let mut esc = String::new();
        let bytes = s.as_bytes();
        for &b in bytes {
            if b == b'\\' {
                esc.push_str("\\5C");
            } else if b == b'"' {
                esc.push_str("\\22");
            } else if b.is_ascii_graphic() || b == b' ' {
                esc.push(b as char);
            } else {
                esc.push_str(&format!("\\{:02X}", b));
            }
        }
        esc.push_str("\\00");
        let n = bytes.len() + 1;
        self.globals.push_str(&format!(
            "{} = private unnamed_addr constant [{} x i8] c\"{}\"\n",
            sym, n, esc
        ));
        (sym, n)
    }

    fn coerce(&mut self, reg: &str, from: &LlType, to: &LlType) -> String {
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
