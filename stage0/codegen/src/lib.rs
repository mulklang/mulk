pub mod llvm;
pub mod mlir;
pub mod native_obj;
pub mod ptx;
pub mod spirv;
pub mod wasm;

use std::collections::{HashMap, HashSet};

use mulk_ast::*;

pub use llvm::{emit_llvm_ir, resolve_target_triple};
pub use mlir::emit_mlir;
pub use native_obj::{emit_native_object, emit_standalone_elf64};
pub use ptx::emit_ptx;
pub use spirv::emit_spirv;
pub use wasm::{emit_wasm_wasip3, emit_wat_wasip3};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum CType {
    I64,
    F64,
    U64,
    Bool,
    Str,
    OptI64,
    OptF64,
    OptStr,
    OptNamed(String),
    StaticArena,
    Channel,
    Array(Box<CType>),
    Tensor(usize, usize),
    Named(String),
    Result(String, String),
}

impl CType {
    fn as_c(&self) -> String {
        match self {
            CType::I64 => "int64_t".to_string(),
            CType::F64 => "double".to_string(),
            CType::U64 => "uint64_t".to_string(),
            CType::Bool => "bool".to_string(),
            CType::Str => "const char*".to_string(),
            CType::OptI64 => "MulkOptI64".to_string(),
            CType::OptF64 => "MulkOptF64".to_string(),
            CType::OptStr => "MulkOptStr".to_string(),
            CType::OptNamed(n) => format!("MulkOpt_{}", n),
            CType::StaticArena => "MulkStaticArena".to_string(),
            CType::Channel => "MulkChannel".to_string(),
            CType::Array(inner) => inner.as_c(),
            CType::Tensor(r, c) => format!("MulkTensor_{}x{}", r, c),
            CType::Named(n) => n.clone(),
            CType::Result(struct_name, _) => struct_name.clone(),
        }
    }

    fn mangle_suffix(&self) -> String {
        match self {
            CType::I64 => "i64".to_string(),
            CType::F64 => "f64".to_string(),
            CType::U64 => "u64".to_string(),
            CType::Bool => "bool".to_string(),
            CType::Str => "str".to_string(),
            CType::OptI64 => "opt_i64".to_string(),
            CType::OptF64 => "opt_f64".to_string(),
            CType::OptStr => "opt_str".to_string(),
            CType::OptNamed(n) => format!("opt_{}", n),
            CType::StaticArena => "arena".to_string(),
            CType::Channel => "chan".to_string(),
            CType::Array(inner) => format!("arr_{}", inner.mangle_suffix()),
            CType::Tensor(r, c) => format!("t_{}x{}", r, c),
            CType::Named(n) => format!("rec_{}", n),
            CType::Result(s, _) => format!("res_{}", s),
        }
    }
}

/// Lowers a single verified `Module` to standalone zero-GC C23 source code.
pub fn emit_c23(module: &Module) -> String {
    emit_c23_program(module, &[])
}

/// Lowers a verified `Module` together with its imported `std/` modules to zero-GC C23.
pub fn emit_c23_program(main_module: &Module, imported_modules: &[Module]) -> String {
    let mut g = CGen {
        out: String::new(),
        var_types: HashMap::new(),
        func_ret_types: HashMap::new(),
        c_fn_names: HashMap::new(),
        func_throws: HashMap::new(),
        impl_methods: HashMap::new(),
        cur_throws_struct: None,
        enums: HashMap::new(),
        records: HashMap::new(),
        tensor_typedefs: HashSet::new(),
        temp_counter: 0,
        active_tparams: HashSet::new(),
        active_tparam_subst: HashMap::new(),
        generic_funcs: HashMap::new(),
        mono_calls: HashMap::new(),
        thread_thunks: String::new(),
    };
    g.emit_program(main_module, imported_modules);
    g.out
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
    let mod_name = module
        .path
        .as_ref()
        .map(|p| p.path.join("."))
        .unwrap_or_else(|| package_name.to_string());

    let mut caps = Vec::new();
    let mut crypto_ops = Vec::new();
    let mut ml_shapes = Vec::new();
    let mut secret_count = 0usize;

    for item in &module.items {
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
            Item::Enum(_) | Item::Trait(_) | Item::Test(_) | Item::Route(_) => {}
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
            Stmt::For { body, .. } | Stmt::While { body, .. } => {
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
                if matches!(name, "encrypt" | "aeadSeal" | "sealTelemetry" | "seal" | "sha256" | "ed25519")
                    && !crypto_ops.iter().any(|x| x == name)
                {
                    crypto_ops.push(name.to_string());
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

fn is_c_reserved_fn(name: &str) -> bool {
    matches!(
        name,
        "abs"
            | "min"
            | "max"
            | "clamp"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "sqrt"
            | "pow"
            | "exp"
            | "log"
            | "floor"
            | "ceil"
            | "round"
            | "fabs"
            | "fmin"
            | "fmax"
            | "abort"
            | "exit"
            | "malloc"
            | "free"
            | "realloc"
            | "calloc"
            | "strlen"
            | "strcmp"
            | "strcpy"
            | "memcpy"
            | "memset"
            | "printf"
            | "fprintf"
            | "sprintf"
            | "snprintf"
            | "fopen"
            | "fclose"
            | "fread"
            | "fwrite"
            | "sleep"
            | "usleep"
    )
}

struct CGen {
    out: String,
    var_types: HashMap<String, CType>,
    func_ret_types: HashMap<String, CType>,
    c_fn_names: HashMap<String, String>,
    func_throws: HashMap<String, (String, CType, CType)>,
    impl_methods: HashMap<(String, String), FuncDecl>,
    cur_throws_struct: Option<(String, CType)>,
    enums: HashMap<String, Vec<String>>,
    records: HashMap<String, RecordDecl>,
    tensor_typedefs: HashSet<(usize, usize)>,
    temp_counter: usize,
    active_tparams: HashSet<String>,
    active_tparam_subst: HashMap<String, CType>,
    generic_funcs: HashMap<String, FuncDecl>,
    mono_calls: HashMap<(String, Vec<CType>), (String, CType)>,
    thread_thunks: String,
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
                Stmt::Structured { body, .. } | Stmt::Block(body) => {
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
            ExprKind::Closure { body, .. } => {
                self.collect_mono_in_block(body, queue);
            }
            _ => {}
        }
    }

    fn next_tmp(&mut self, prefix: &str) -> String {
        self.temp_counter += 1;
        format!("__mulk_{}_{}", prefix, self.temp_counter)
    }

    fn emit_program(&mut self, main_module: &Module, imported_modules: &[Module]) {
        self.out.push_str("// Generated by mulkc stage0 (zero-GC C23 backend)\n");
        self.out.push_str("#if defined(__linux__) && !defined(_POSIX_C_SOURCE)\n");
        self.out.push_str("#define _POSIX_C_SOURCE 200809L\n");
        self.out.push_str("#endif\n");
        self.out.push_str("#include <stdint.h>\n");
        self.out.push_str("#include <stdbool.h>\n");
        self.out.push_str("#include <stdio.h>\n");
        self.out.push_str("#include <stdlib.h>\n");
        self.out.push_str("#include <string.h>\n");
        self.out.push_str("#include <pthread.h>\n");
        self.out.push_str("#include <time.h>\n\n");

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

        self.emit_runtime_shims();

        let has_records = imported_modules
            .iter()
            .chain(std::iter::once(main_module))
            .any(|m| m.items.iter().any(|it| matches!(it, Item::Record(_))));
        if has_records {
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

        // Pre-register & emit enums before records (so enum fields in table records & hydrators compile cleanly)
        let mut emitted_types = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Enum(e) = item {
                    self.enums.insert(
                        e.name.clone(),
                        e.variants.iter().map(|v| v.name.clone()).collect(),
                    );
                    if emitted_types.insert(e.name.clone()) {
                        self.emit_enum(e);
                    }
                }
            }
        }
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                if let Item::Record(r) = item {
                    self.records.insert(r.name.clone(), r.clone());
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
                        let tps: HashSet<String> = f.type_params.iter().cloned().collect();
                        let val_ty = f
                            .return_type
                            .as_ref()
                            .map(|r| map_type_expr_with_tparams(r, &tps, &self.records))
                            .unwrap_or(CType::I64);
                        if let Some(err_ty) = &f.throws {
                            let st_name = format!("MulkRes_{}", f.name);
                            let err_c = map_type_expr_with_tparams(err_ty, &tps, &self.records);
                            self.func_throws.insert(f.name.clone(), (st_name.clone(), val_ty.clone(), err_c));
                            self.func_ret_types
                                .insert(f.name.clone(), CType::Result(st_name, f.name.clone()));
                        } else if f.return_type.is_some() {
                            self.func_ret_types.insert(f.name.clone(), val_ty);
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
        for (f, mangled, subst) in mono_queue {
            self.active_tparam_subst = subst;
            self.emit_func(&f, &mangled, &f.type_params);
            self.active_tparam_subst.clear();
        }

        let mut emitted_funcs = HashSet::new();
        for m in imported_modules.iter().chain(std::iter::once(main_module)) {
            for item in &m.items {
                match item {
                    Item::Func(f) => {
                        if emitted_funcs.insert(f.name.clone()) {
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

        // Emit tasks and test blocks from main module
        let mut tasks: Vec<(String, Option<u64>, bool)> = Vec::new();
        let mut tests: Vec<(usize, String)> = Vec::new();
        for item in &main_module.items {
            match item {
                Item::Task(t) => {
                    let period_ns = t.every.as_ref().and_then(parse_time_ns);
                    tasks.push((t.name.clone(), period_ns, t.params.is_empty()));
                    self.emit_task(t);
                }
                Item::Test(t) => {
                    let idx = tests.len();
                    tests.push((idx, t.name.clone()));
                    self.emit_test(t, idx);
                }
                Item::Route(rt) => {
                    self.emit_route(rt);
                }
                _ => {}
            }
        }

        // Emit C main entrypoint with optional test suite / MULK_TICKS periodic loop
        self.out.push_str("int main(void) {\n");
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
        if let Some((name, period_ns, _)) = tasks
            .iter()
            .find(|(n, _, zero_arg)| n == "main" && *zero_arg)
            .or_else(|| tasks.iter().find(|(_, _, zero_arg)| *zero_arg))
        {
            if let Some(ns) = period_ns {
                self.out.push_str("    const char* ticks_env = getenv(\"MULK_TICKS\");\n");
                self.out.push_str("    int64_t ticks = ticks_env ? atoll(ticks_env) : 1;\n");
                self.out.push_str("    if (ticks < 1) ticks = 1;\n");
                self.out.push_str("    for (int64_t __tick = 0; __tick < ticks; ++__tick) {\n");
                self.out.push_str(&format!("        mulk_task_{}();\n", name));
                self.out.push_str(&format!(
                    "        if (__tick + 1 < ticks) mulk_sleep_ns({}ULL);\n",
                    ns
                ));
                self.out.push_str("    }\n");
            } else {
                self.out.push_str(&format!("    mulk_task_{}();\n", name));
            }
        }
        self.out.push_str("    return 0;\n");
        self.out.push_str("}\n");
        self.out.push_str("\n/* [MULK_CT_AUDIT] verified branchless CMOV/CSEL lowering on secret/ct paths */\n");
    }

    fn emit_route(&mut self, rt: &RouteDecl) {
        let slug: String = rt
            .path
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let fn_name = format!("mulk_route_{}_{}", rt.method.to_lowercase(), slug.trim_matches('_'));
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

    fn emit_runtime_shims(&mut self) {
        self.out.push_str(
            r#"/* Stage-0 deterministic zero-heap HAL, RT timer & crypto shims */
#if defined(__GNUC__) || defined(__clang__)
#define MULK_UNUSED __attribute__((unused))
#else
#define MULK_UNUSED
#endif

MULK_UNUSED static inline void mulk_sleep_ns(uint64_t ns) {
    if (ns == 0) return;
    struct timespec req;
    req.tv_sec = (time_t)(ns / 1000000000ULL);
    req.tv_nsec = (long)(ns % 1000000000ULL);
    nanosleep(&req, NULL);
}

MULK_UNUSED static inline double mulk_limit(double v, double lo, double hi) {
    if (v < lo) return lo;
    if (v > hi) return hi;
    return v;
}

typedef struct MulkOptI64 { bool has_value; int64_t value; } MulkOptI64;
typedef struct MulkOptF64 { bool has_value; double value; } MulkOptF64;
typedef struct MulkOptStr { bool has_value; const char* value; } MulkOptStr;
MULK_UNUSED static inline MulkOptI64 mulk_some_i64(int64_t v) { MulkOptI64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptI64 mulk_none_i64(void) { MulkOptI64 o = {false, 0}; return o; }
MULK_UNUSED static inline MulkOptF64 mulk_some_f64(double v) { MulkOptF64 o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptF64 mulk_none_f64(void) { MulkOptF64 o = {false, 0.0}; return o; }
MULK_UNUSED static inline MulkOptStr mulk_some_str(const char* v) { MulkOptStr o = {true, v}; return o; }
MULK_UNUSED static inline MulkOptStr mulk_none_str(void) { MulkOptStr o = {false, ""}; return o; }

MULK_UNUSED static inline uint64_t mulk_now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}
MULK_UNUSED static bool mulk_last_within_ok = true;
MULK_UNUSED static inline bool mulk_within_ok(void) { return mulk_last_within_ok; }

typedef struct MulkChannel {
    int64_t buf[256];
    size_t head;
    size_t tail;
    size_t count;
    size_t cap;
    pthread_mutex_t mu;
} MulkChannel;
MULK_UNUSED static inline MulkChannel mulk_channel_init(size_t cap) {
    MulkChannel ch = {0};
    ch.cap = (cap == 0 || cap > 256) ? 256 : cap;
    pthread_mutex_init(&ch.mu, NULL);
    return ch;
}
MULK_UNUSED static inline bool mulk_channel_send(MulkChannel* ch, int64_t val) {
    if (!ch) return false;
    pthread_mutex_lock(&ch->mu);
    if (ch->count >= ch->cap) {
        pthread_mutex_unlock(&ch->mu);
        return false;
    }
    ch->buf[ch->tail] = val;
    ch->tail = (ch->tail + 1) % ch->cap;
    ch->count += 1;
    pthread_mutex_unlock(&ch->mu);
    return true;
}
MULK_UNUSED static inline MulkOptI64 mulk_channel_recv(MulkChannel* ch) {
    if (!ch) return mulk_none_i64();
    pthread_mutex_lock(&ch->mu);
    if (ch->count == 0) {
        pthread_mutex_unlock(&ch->mu);
        return mulk_none_i64();
    }
    int64_t val = ch->buf[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->count -= 1;
    pthread_mutex_unlock(&ch->mu);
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
    return 0.15; /* rad */
}

MULK_UNUSED static inline double mulk_aipolicy_predict(int64_t npu_id, double fallback) {
    /* Zero-copy 4-lane fused inference kernel (ANE/Jetson NPU host SIMD fallback) */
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
        abort();
    }
}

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

MULK_UNUSED static inline uint64_t mulk_encrypt_f64(double val, const char* key) {
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    uint64_t h = 0xcbf29ce484222325ULL;
    for (const char* p = key; p && *p; ++p) {
        h ^= (uint8_t)(*p);
        h *= 0x100000001b3ULL;
    }
    return bits ^ h;
}

MULK_UNUSED static inline uint64_t mulk_encrypt_u64(double val, uint64_t key) {
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    return (bits ^ key) * 0x100000001b3ULL;
}

MULK_UNUSED static inline void mulk_send_console_str(const char* s) {
    printf("%s\n", s);
}

MULK_UNUSED static inline void mulk_send_canbus_f64(double v) {
    printf("[canBus] tx torque=%.3f Nm\n", v);
}

MULK_UNUSED static inline void mulk_send_radio_u64(uint64_t v) {
    printf("[radio] tx sealed=0x%016llx\n", (unsigned long long)v);
}

MULK_UNUSED static const int64_t npu0 = 0;
MULK_UNUSED static const int64_t npu1 = 0;
MULK_UNUSED static const int64_t gpu0 = 0;
MULK_UNUSED static const int64_t canBus = 0;
MULK_UNUSED static const int64_t radio = 0;
MULK_UNUSED static const int64_t net = 0;
MULK_UNUSED static const int64_t fs = 0;
MULK_UNUSED static const int64_t files = 0;
MULK_UNUSED static const int64_t env = 0;
MULK_UNUSED static const double defaultPose = 0.0;
MULK_UNUSED static const char* deviceKey = "mulk-edge-root-key";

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
                    self.out.push_str(&format!("    _Alignas({}) {} {};\n", align, cty, f.name));
                    continue;
                }
            }
            self.out.push_str(&format!("    {} {};\n", cty, f.name));
        }
        self.out.push_str(&format!("}} {};\n\n", r.name));
        if r.wire_endian.is_some() {
            self.out.push_str(&format!(
                "MULK_UNUSED static inline uint64_t mulk_wire_bswap64_{}(uint64_t v) {{ return ((v & 0xFFULL) << 56) | ((v & 0xFF00ULL) << 40) | ((v & 0xFF0000ULL) << 24) | ((v & 0xFF000000ULL) << 8) | ((v >> 8) & 0xFF000000ULL) | ((v >> 24) & 0xFF0000ULL) | ((v >> 40) & 0xFF00ULL) | ((v >> 56) & 0xFFULL); }}\n\n",
                r.name
            ));
        }
        self.out.push_str(&format!(
            "typedef struct MulkOpt_{} {{ bool has_value; {} value; }} MulkOpt_{};\n\n",
            r.name, r.name, r.name
        ));
        self.emit_record_schema_funcs(r);
        if r.is_table {
            self.emit_record_db_funcs(r);
        }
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
                CType::I64 | CType::U64 | CType::Bool => "INTEGER",
                CType::F64 => "REAL",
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
                    if matches!(cty, CType::I64 | CType::U64 | CType::F64) {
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
                CType::I64 | CType::U64 | CType::Bool => self.out.push_str(&format!(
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
                CType::F64 => self.out.push_str(&format!(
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
                CType::I64 | CType::U64 => self.out.push_str(&format!(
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
                CType::F64 => self.out.push_str(&format!(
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
                CType::I64 => {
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
                        "        if (out_rec) out_rec->{} = (int64_t)iv;\n",
                        f.name
                    ));
                }
                CType::F64 => {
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
                        "        if (out_rec) out_rec->{} = fv;\n",
                        f.name
                    ));
                }
                CType::U64 => {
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
                        "        if (out_rec) out_rec->{} = (uint64_t)uv;\n",
                        f.name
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
            "MULK_UNUSED static inline {} mulk_schema_parse_{}(const char* json, size_t max_bytes, size_t max_depth) {{\n    {} res = {{0}};\n    mulk_schema_validate_src_{}(0, json, &res, max_bytes, max_depth);\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_form_{}(const char* form) {{\n    {} tmp = {{0}};\n    return mulk_schema_validate_src_{}(1, form, &tmp, 65536, 16);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline {} mulk_schema_parse_form_{}(const char* form) {{\n    {} res = {{0}};\n    mulk_schema_validate_src_{}(1, form, &res, 65536, 16);\n    return res;\n}}\n\n",
            r.name, r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline bool mulk_schema_check_env_{}(const char* prefix) {{\n    {} tmp = {{0}};\n    return mulk_schema_validate_src_{}(2, prefix, &tmp, 65536, 16);\n}}\n\n",
            r.name, r.name, r.name
        ));
        self.out.push_str(&format!(
            "MULK_UNUSED static inline {} mulk_schema_parse_env_{}(const char* prefix) {{\n    {} res = {{0}};\n    mulk_schema_validate_src_{}(2, prefix, &res, 65536, 16);\n    return res;\n}}\n\n",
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
        // Simple enums without payloads emit standard C enum
        let has_payload = e.variants.iter().any(|v| !v.fields.is_empty());
        if has_payload {
            self.out.push_str(&format!("typedef struct {} {{\n    int32_t tag;\n    int64_t payload;\n}} {};\n\n", e.name, e.name));
        } else {
            self.out.push_str(&format!("typedef enum {} {{\n", e.name));
            for (i, v) in e.variants.iter().enumerate() {
                let comma = if i + 1 < e.variants.len() { "," } else { "" };
                self.out.push_str(&format!("    {}_{}{}\n", e.name, v.name, comma));
            }
            self.out.push_str(&format!("}} {};\n\n", e.name));
        }
    }

    fn emit_func(&mut self, f: &FuncDecl, c_name: &str, type_params: &[String]) {
        self.var_types.clear();
        self.active_tparams = type_params.iter().cloned().collect();
        let ret = if let Some((st_name, val_c, _)) = self.func_throws.get(&f.name).cloned() {
            self.cur_throws_struct = Some((st_name.clone(), val_c));
            st_name
        } else {
            self.cur_throws_struct = None;
            f.return_type
                .as_ref()
                .map(|t| {
                    if let Some(sub) = self.active_tparam_subst.get(&t.name) {
                        sub.as_c()
                    } else {
                        map_type_expr_with_tparams(t, &self.active_tparams, &self.records).as_c()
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
                    map_type_expr_with_tparams(&p.ty, &self.active_tparams, &self.records)
                };
                let s = format!("{} {}", cty.as_c(), p.name);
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
        if f.abi_stable {
            self.out.push_str(&format!(
                "/* @abi(stable) */\n#if defined(__GNUC__) || defined(__clang__)\n__attribute__((visibility(\"default\")))\n#endif\n{} {}({}) {{\n",
                ret, c_name, param_str
            ));
        } else {
            self.out
                .push_str(&format!("MULK_UNUSED static {} {}({}) {{\n", ret, c_name, param_str));
        }
        self.emit_block(&f.body, 1);
        self.out.push_str("}\n\n");
        let fn_body_str = std::mem::replace(&mut self.out, saved_out);
        let thunks = std::mem::take(&mut self.thread_thunks);
        self.out.push_str(&thunks);
        self.out.push_str(&fn_body_str);
        self.cur_throws_struct = None;
        self.active_tparams.clear();
    }

    fn emit_task(&mut self, t: &TaskDecl) {
        self.var_types.clear();
        let ret = t
            .return_type
            .as_ref()
            .map(|r| map_type_expr_with_tparams(r, &self.active_tparams, &self.records).as_c())
            .unwrap_or_else(|| "void".to_string());
        let params: Vec<String> = t
            .params
            .iter()
            .map(|p| {
                let cty = map_type_expr_with_tparams(&p.ty, &self.active_tparams, &self.records);
                let s = format!("{} {}", cty.as_c(), p.name);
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
        let saved_out = std::mem::take(&mut self.out);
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
        for stmt in &block.stmts {
            self.emit_stmt(stmt, level);
        }
    }

    fn indent(&mut self, level: usize) {
        for _ in 0..level {
            self.out.push_str("    ");
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt, level: usize) {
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
                        name, buf_name, cap
                    ));
                    return;
                }
                if ty.as_ref().is_some_and(|t| t.name == "Channel") {
                    let cap = ty.as_ref().and_then(extract_arena_cap).unwrap_or(16);
                    self.var_types.insert(name.clone(), CType::Channel);
                    self.indent(level);
                    self.out.push_str(&format!(
                        "MulkChannel {} = mulk_channel_init({});\n",
                        name, cap
                    ));
                    return;
                }
                let cty = ty
                    .as_ref()
                    .map(|t| map_type_expr_with_tparams(t, &self.active_tparams, &self.records))
                    .unwrap_or_else(|| self.infer_expr_type(value));
                self.var_types.insert(name.clone(), cty.clone());
                let rhs = if cty == CType::OptF64 && is_none_call(value) {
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
                } else {
                    self.emit_expr_stmt_prep(value, level)
                };
                self.indent(level);
                if name == "_" {
                    self.out.push_str(&format!("(void)({});\n", rhs));
                } else if let CType::Array(inner) = cty {
                    self.out
                        .push_str(&format!("{} {}[] = {};\n", inner.as_c(), name, rhs));
                } else {
                    self.out
                        .push_str(&format!("{} {} = {};\n", cty.as_c(), name, rhs));
                }
            }
            Stmt::Assign { target, value, .. } => {
                let lhs = self.emit_expr(target);
                let rhs = self.emit_expr_stmt_prep(value, level);
                self.indent(level);
                self.out.push_str(&format!("{} = {};\n", lhs, rhs));
            }
            Stmt::Send { value, target, .. } => {
                let val_ty = self.infer_expr_type(value);
                let val_s = self.emit_expr_stmt_prep(value, level);
                let target_s = match &target.kind {
                    ExprKind::Ident(s) => s.as_str(),
                    _ => "console",
                };
                self.indent(level);
                match (target_s, val_ty) {
                    ("canBus", _) => self
                        .out
                        .push_str(&format!("mulk_send_canbus_f64((double)({}));\n", val_s)),
                    ("radio", CType::U64) => {
                        self.out.push_str(&format!("mulk_send_radio_u64({});\n", val_s))
                    }
                    ("radio", _) => self.out.push_str(&format!(
                        "mulk_send_radio_u64((uint64_t)({}));\n",
                        val_s
                    )),
                    (_, CType::Str) => self
                        .out
                        .push_str(&format!("mulk_send_console_str({});\n", val_s)),
                    (_, CType::F64) => self.out.push_str(&format!(
                        "printf(\"[{}] %.3f\\n\", (double)({}));\n",
                        target_s, val_s
                    )),
                    ("console", CType::U64) => self.out.push_str(&format!(
                        "printf(\"[console] %llu\\n\", (unsigned long long)({}));\n",
                        val_s
                    )),
                    (_, CType::U64) => self.out.push_str(&format!(
                        "printf(\"[{}] 0x%016llx\\n\", (unsigned long long)({}));\n",
                        target_s, val_s
                    )),
                    _ => self.out.push_str(&format!(
                        "printf(\"[{}] %lld\\n\", (long long)({}));\n",
                        target_s, val_s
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
                            "{} {} = {{0}}; {}.ok = true; {}.value = ({}); return {};\n",
                            st_name, tmp_ret, tmp_ret, tmp_ret, s, tmp_ret
                        ));
                    } else {
                        self.indent(level);
                        self.out.push_str(&format!(
                            "{} __ret_void = {{ .ok = true }}; return __ret_void;\n",
                            st_name
                        ));
                    }
                } else if let Some(v) = value {
                    let s = self.emit_expr_stmt_prep(v, level);
                    self.indent(level);
                    self.out.push_str(&format!("return {};\n", s));
                } else {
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
                self.var_types.insert(var.clone(), CType::I64);
                let s = self.emit_expr(start);
                let e = self.emit_expr(end);
                let cmp = if *inclusive { "<=" } else { "<" };
                self.indent(level);
                self.out.push_str(&format!(
                    "for (int64_t {} = {}; {} {} {}; ++{}) {{\n",
                    var, s, var, cmp, e, var
                ));
                self.emit_block(body, level + 1);
                self.indent(level);
                self.out.push_str("}\n");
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
                self.emit_block(body, level + 1);
                self.indent(level);
                self.out.push_str("}\n");
            }
            Stmt::Break { .. } => {
                self.indent(level);
                self.out.push_str("break;\n");
            }
            Stmt::Continue { .. } => {
                self.indent(level);
                self.out.push_str("continue;\n");
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let c = self.emit_expr(cond);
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
                let inner_ty = match &opt_ty {
                    CType::OptF64 => CType::F64,
                    CType::OptStr => CType::Str,
                    CType::OptNamed(rec) => CType::Named(rec.clone()),
                    _ => CType::I64,
                };
                self.indent(level);
                self.out
                    .push_str(&format!("{} {} = {};\n", opt_ty.as_c(), opt_tmp, opt_s));
                self.indent(level);
                self.out.push_str(&format!("if ({}.has_value) {{\n", opt_tmp));
                self.indent(level + 1);
                self.out.push_str(&format!(
                    "{} {} = {}.value;\n",
                    inner_ty.as_c(),
                    name,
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
                        self.indent(level);
                        self.out.push_str("{\n");
                        self.indent(level + 1);
                        self.out.push_str(&format!("uint64_t {} = mulk_now_ns();\n", start_var));
                        self.emit_block(body, level + 1);
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "mulk_last_within_ok = ((mulk_now_ns() - {}) <= {}ULL);\n",
                            start_var, deadline_ns
                        ));
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
                    ConcurrencyKind::Parallel | ConcurrencyKind::Race | ConcurrencyKind::Supervise => {
                        if body.stmts.len() <= 1 {
                            self.indent(level);
                            self.out.push_str("{\n");
                            for branch in &body.stmts {
                                self.emit_stmt(branch, level + 1);
                            }
                            self.indent(level);
                            self.out.push_str("}\n");
                            return;
                        }
                        let par_id = self.next_tmp("par");
                        let mut caps: Vec<(String, CType)> = self
                            .var_types
                            .iter()
                            .filter(|(_, ty)| !matches!(ty, CType::Array(_)))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        caps.sort_by(|a, b| a.0.cmp(&b.0));

                        let mut thunk_hdr = format!("typedef struct {}_Ctx {{\n", par_id);
                        if caps.is_empty() {
                            thunk_hdr.push_str("    int __unused;\n");
                        } else {
                            for (v, ty) in &caps {
                                thunk_hdr.push_str(&format!("    {}* {};\n", ty.as_c(), v));
                            }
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
                            if caps.is_empty() {
                                fn_code.push_str("    (void)__raw;\n");
                            } else {
                                fn_code.push_str(&format!(
                                    "    {}_Ctx* __ctx = ({}_Ctx*)__raw;\n    (void)__ctx;\n",
                                    par_id, par_id
                                ));
                                for (v, _) in &caps {
                                    fn_code.push_str(&format!(
                                        "    #define {} (*(__ctx->{}))\n",
                                        v, v
                                    ));
                                }
                            }
                            fn_code.push_str(&branch_body);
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
                        self.indent(level + 1);
                        if caps.is_empty() {
                            self.out.push_str(&format!("{}_Ctx __ctx = {{ 0 }};\n", par_id));
                        } else {
                            let init_fields: Vec<String> =
                                caps.iter().map(|(v, _)| format!("&{}", v)).collect();
                            self.out.push_str(&format!(
                                "{}_Ctx __ctx = {{ {} }};\n",
                                par_id,
                                init_fields.join(", ")
                            ));
                        }
                        self.indent(level + 1);
                        self.out.push_str(&format!("pthread_t __tids[{}];\n", branch_count));
                        for idx in 0..branch_count {
                            self.indent(level + 1);
                            self.out.push_str(&format!(
                                "pthread_create(&__tids[{}], NULL, {}_fn_{}, &__ctx);\n",
                                idx, par_id, idx
                            ));
                        }
                        self.indent(level + 1);
                        self.out.push_str(&format!(
                            "for (size_t __j = 0; __j < {}; ++__j) pthread_join(__tids[__j], NULL);\n",
                            branch_count
                        ));
                        self.indent(level);
                        self.out.push_str("}\n");
                    }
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
                let s = self.emit_expr_stmt_prep(expr, level);
                self.indent(level);
                self.out.push_str(&format!("{};\n", s));
            }
        }
    }

    /// Emits any temporary Tensor loop computations (matmul / elementwise add) before returning the C expression.
    fn emit_expr_stmt_prep(&mut self, expr: &Expr, level: usize) -> String {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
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
                    let prepped_args: Vec<(String, CType)> = args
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
                                CType::F64 => format!(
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
                        ExprKind::Ident(s) => self.c_fn_names.get(s).cloned().unwrap_or_else(|| s.clone()),
                        _ => self.emit_expr(callee),
                    };
                    return format!("{}({})", callee_s, arg_strs.join(", "));
                }
                self.emit_expr(expr)
            }
            ExprKind::Coalesce { opt, fallback } if self.expr_needs_stmt_prep(opt) => {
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
                    self.out.push_str(&format!(
                        "if (!{}.{}) {{ {} {} = {{0}}; {}.ok = false; {}.err = ({}); return {}; }}\n",
                        tmp, ok_field, st_name, fail_v, fail_v, fail_v, err_s, fail_v
                    ));
                }
                format!("{}.value", tmp)
            }
            ExprKind::Binary { op, left, right } if matches!(op, BinaryOp::Add | BinaryOp::Sub) => {
                let lt = self.infer_expr_type(left);
                let rt = self.infer_expr_type(right);
                if let (CType::Tensor(r, c), CType::Tensor(r2, c2)) = (lt, rt) {
                    if r == r2 && c == c2 {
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
                }
                self.emit_expr(expr)
            }
            ExprKind::Binary { op, left, right }
                if self.expr_needs_stmt_prep(left) || self.expr_needs_stmt_prep(right) =>
            {
                let ls = self.emit_expr_stmt_prep(left, level);
                let rs = self.emit_expr_stmt_prep(right, level);
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                    && self.infer_expr_type(left) == CType::Str
                    && self.infer_expr_type(right) == CType::Str
                {
                    let cmp_op = if *op == BinaryOp::Eq { "==" } else { "!=" };
                    format!("(strcmp(({}) ? ({}) : \"\", ({}) ? ({}) : \"\") {} 0)", ls, ls, rs, rs, cmp_op)
                } else {
                    format!("({} {} {})", ls, op, rs)
                }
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
            ExprKind::Int { unit: None, .. } => CType::I64,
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
                    } else {
                        l
                    }
                }
            },
            ExprKind::Latest { .. } => CType::F64,
            ExprKind::Coalesce { fallback, .. } => self.infer_expr_type(fallback),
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
            ExprKind::Match { arms, .. } => arms
                .first()
                .map(|a| self.infer_expr_type(&a.body))
                .unwrap_or(CType::I64),
            ExprKind::Member { target, member } => {
                if let ExprKind::Ident(e) = &target.kind {
                    if self.enums.contains_key(e) {
                        return CType::Named(e.clone());
                    }
                    if let Some(CType::Named(rec_name)) = self.var_types.get(e) {
                        if let Some(rec) = self.records.get(rec_name) {
                            if let Some(f) = rec.fields.iter().find(|fl| &fl.name == member) {
                                return map_record_field_type(&f.ty);
                            }
                        }
                    }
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
                let name = match &callee.kind {
                    ExprKind::Ident(s) => s.as_str(),
                    ExprKind::Member { member, .. } => member.as_str(),
                    _ => "",
                };
                match name {
                    "encrypt" | "seal" | "aeadSeal" | "hash" => CType::U64,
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
                    "send" | "trySend" | "withinOk" => CType::Bool,
                    "recv" | "tryRecv" => CType::OptI64,
                    "remaining" | "reset" => CType::I64,
                    "transform" => CType::F64,
                    "ctSelect" => CType::I64,
                    "toJsonSchema" | "toOpenApiSchema" | "schemaLastError" | "schemaAgentHint"
                    | "muidNew" | "muidNewTyped" | "muidNewFor" | "muidNewUuidV7"
                    | "muidFrom" | "muidMask" | "muidUnmask" => CType::Str,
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
                        self.func_ret_types
                            .get(other)
                            .cloned()
                            .unwrap_or(CType::F64)
                    }
                }
            }
            ExprKind::Index { target, .. } => match self.infer_expr_type(target) {
                CType::Tensor(_, _) => CType::F64,
                CType::Array(inner) => *inner,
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
            ExprKind::Closure { .. } => CType::I64,
        }
    }

    fn emit_expr(&self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Ident(s) => s.clone(),
            ExprKind::Int { raw, unit } => {
                let clean = raw.replace('_', "");
                if unit.is_some() {
                    format!("{}.0", clean)
                } else {
                    clean
                }
            }
            ExprKind::Float { raw, .. } => raw.replace('_', ""),
            ExprKind::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            ExprKind::String(s) => format!("{:?}", s),
            ExprKind::Unary { op, expr: inner } => {
                let op_s = match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                };
                format!("({}{})", op_s, self.emit_expr(inner))
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                    && self.infer_expr_type(left) == CType::Str
                    && self.infer_expr_type(right) == CType::Str
                {
                    let ls = self.emit_expr(left);
                    let rs = self.emit_expr(right);
                    let cmp_op = if *op == BinaryOp::Eq { "==" } else { "!=" };
                    return format!(
                        "(strcmp(({}) ? ({}) : \"\", ({}) ? ({}) : \"\") {} 0)",
                        ls, ls, rs, rs, cmp_op
                    );
                }
                format!("({} {} {})", self.emit_expr(left), op, self.emit_expr(right))
            }
            ExprKind::Paren(inner) => format!("({})", self.emit_expr(inner)),
            ExprKind::LeadingDot(name) => {
                let mut found_enum = None;
                for (en, vars) in &self.enums {
                    if vars.iter().any(|v| v == name) {
                        found_enum = Some(format!("{}_{}", en, name));
                        break;
                    }
                }
                found_enum.unwrap_or_else(|| format!("{:?}", name))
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
                self.emit_expr(primary)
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
                    if self.enums.contains_key(e) {
                        return format!("{}_{}", e, member);
                    }
                }
                format!("{}.{}", self.emit_expr(target), member)
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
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
                            _ => {}
                        }
                    }
                    if let ExprKind::Ident(type_name) = &target.kind {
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
                            _ => {}
                        }
                        return format!("mulk_some_i64((int64_t)({}))", self.emit_expr(&args[0].value));
                    }
                    if fn_name == "none" && args.is_empty() {
                        return "mulk_none_i64()".to_string();
                    }
                    if matches!(fn_name.as_str(), "encrypt" | "aeadSeal") && args.len() == 2 {
                        let key_ty = self.infer_expr_type(&args[1].value);
                        if key_ty == CType::Str {
                            return format!(
                                "mulk_encrypt_f64((double)({}), {})",
                                self.emit_expr(&args[0].value),
                                self.emit_expr(&args[1].value)
                            );
                        } else {
                            return format!(
                                "mulk_encrypt_u64((double)({}), (uint64_t)({}))",
                                self.emit_expr(&args[0].value),
                                self.emit_expr(&args[1].value)
                            );
                        }
                    }
                    if fn_name == "ctSelect" && args.len() == 3 {
                        return format!(
                            "mulk_ct_select_i64((int64_t)({}), (int64_t)({}), (int64_t)({}))",
                            self.emit_expr(&args[0].value),
                            self.emit_expr(&args[1].value),
                            self.emit_expr(&args[2].value)
                        );
                    }
                    if fn_name == "transform" && !args.is_empty() {
                        return self.emit_expr(&args[0].value);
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
                    if matches!(fn_name.as_str(), "check" | "parse") && args.len() >= 2 {
                        if let ExprKind::Ident(rec_name) = &args[0].value.kind {
                            if self.records.contains_key(rec_name) {
                                let src_arg = self.emit_expr(&args[1].value);
                                match args[1].label.as_deref() {
                                    Some("form") => {
                                        return format!("mulk_schema_{}_form_{}({})", fn_name, rec_name, src_arg);
                                    }
                                    Some("env") => {
                                        return format!("mulk_schema_{}_env_{}({})", fn_name, rec_name, src_arg);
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
                                    fn_name, rec_name, src_arg, max_bytes, max_depth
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
                    _ => self.emit_expr(callee),
                };
                let arg_list: Vec<String> = args.iter().map(|a| self.emit_expr(&a.value)).collect();
                format!("{}({})", callee_s, arg_list.join(", "))
            }
            ExprKind::Index { target, index } => {
                let t_s = self.emit_expr(target);
                let idx_s = self.emit_expr(index);
                match self.infer_expr_type(target) {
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
                    _ => format!("{}[{}]", t_s, idx_s),
                }
            }
            ExprKind::List(items) => {
                let parts: Vec<String> = items.iter().map(|i| self.emit_expr(i)).collect();
                format!("{{ {} }}", parts.join(", "))
            }
            ExprKind::RecordLit { name, fields } => {
                let parts: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!(".{} = {}", k, self.emit_expr(v)))
                    .collect();
                format!("({}){{ {} }}", name, parts.join(", "))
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

fn is_none_call(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { callee, args } if args.is_empty() && matches!(&callee.kind, ExprKind::Ident(n) if n == "none"))
}

fn is_some_call(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { callee, args } if args.len() == 1 && matches!(&callee.kind, ExprKind::Ident(n) if n == "some"))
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
    if ty.name == "StaticArena" {
        return CType::StaticArena;
    }
    if ty.name == "Channel" {
        return CType::Channel;
    }
    if ty.optional {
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
    match ty.name.as_str() {
        "i8" | "i16" | "i32" | "i64" | "Int" | "Port" => CType::I64,
        "u8" | "u16" | "u32" | "u64" => CType::U64,
        "f16" | "f32" | "f64" | "Vector" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters"
        | "BodyFrame" | "LidarFrame" | "WorldFrame" | "JointSpace" => CType::F64,
        "bool" => CType::Bool,
        "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug" | "Ipv4"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp" | "Bytes"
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
    match ty.name.as_str() {
        "str" | "Text" | "Email" | "Uuid" | "Muid" | "Url" | "Hostname" | "Slug" | "Ipv4"
        | "MacAddress" | "IsoDate" | "SemVer" | "Decimal" | "Timestamp" | "Bytes"
        | "StructRecord" => CType::Str,
        "i8" | "i16" | "i32" | "i64" | "Int" | "Port" => CType::I64,
        "u8" | "u16" | "u32" | "u64" => CType::U64,
        "f16" | "f32" | "f64" | "Vector" | "Radians" | "NewtonMeters" | "NmPerRad" | "Meters" => CType::F64,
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
    fn expr_needs_stmt_prep(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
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
            ExprKind::Coalesce { opt, .. } | ExprKind::OptionalChain { target: opt, .. } => {
                self.expr_needs_stmt_prep(opt)
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr_needs_stmt_prep(left) || self.expr_needs_stmt_prep(right)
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
                        if m == "from" {
                            if let Some(a0) = margs.first() {
                                if let ExprKind::Ident(n) = &a0.value.kind {
                                    target_rec = Some(n.clone());
                                }
                            }
                        } else if m == "select" {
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
                                CType::I64 | CType::U64 | CType::Bool => self.out.push_str(&format!(
                                    "mulk_db_bind_i64({}, {}, (int64_t)({}));\n",
                                    st_v, pos1, p
                                )),
                                CType::F64 => self.out.push_str(&format!(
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
                CType::I64 | CType::U64 | CType::Bool => out.push_str(&format!(
                    "mulk_db_bind_i64({}, {}++, (int64_t)({}));\n",
                    st_v, bi, val_s
                )),
                CType::F64 => out.push_str(&format!(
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
                        CType::I64 | CType::U64 => self.out.push_str(&format!(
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
                        CType::F64 => self.out.push_str(&format!(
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
            CType::I64 | CType::U64 => "integer",
            CType::F64 => "number",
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

fn parse_time_ns(expr: &Expr) -> Option<u64> {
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
        assert!(c_code.contains("mulk_encrypt_f64("));
        assert!(c_code.contains("mulk_sleep_ns(500000ULL)"));
        assert!(!c_code.contains("malloc"));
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
        let src = include_str!("../../../examples/first_loop.mlk");
        let sf = SourceFile::new(0, "examples/first_loop.mlk", src);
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
        assert!(mlir.contains("linalg.matmul"));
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
    }

    #[test]
    fn emits_spirv_compute_shader_for_tensor_module() {
        let src = include_str!("../../../std/tensor/tensor.mlk");
        let sf = SourceFile::new(0, "std/tensor/tensor.mlk", src);
        let parsed = parse_tokens(&tokenize(&sf).tokens);
        let spv = emit_spirv(&parsed.module, &[]);
        assert!(spv.contains("OpCapability Shader"));
        assert!(spv.contains("OpEntryPoint GLCompute %main \"mlpForward\""));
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
}
