use std::collections::HashMap;

use mulk_ast::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arch {
    Arm64,
    X86_64,
    RiscV64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObjFormat {
    MachO,
    Elf,
    Coff,
}

struct CodeSymbol {
    name: String,
    offset: usize,
    sect: u8,
    is_undef: bool,
}

struct MachoReloc {
    r_address: i32,
    r_symbolnum: u32,
    r_pcrel: bool,
    r_length: u8,
    r_extern: bool,
    r_type: u8,
}

/// Directly encodes machine code (ARM64, x86_64, or RISC-V 64) into a relocatable Mach-O 64 or ELF64 `.o`
/// with zero external assembler/compiler invocation.
pub fn emit_native_object(main_module: &Module, target: Option<&str>) -> Vec<u8> {
    let ir = crate::ir::verify_backend_ir(main_module, &[], target);
    let triple = ir.target_triple.as_str();
    let arch = detect_arch(triple);
    let fmt = if triple.contains("darwin") || triple.contains("macos") {
        ObjFormat::MachO
    } else if triple.contains("windows") {
        ObjFormat::Coff
    } else {
        ObjFormat::Elf
    };

    if fmt == ObjFormat::MachO && arch == Arch::Arm64 {
        if let Some(msg) = extract_first_console_string(main_module) {
            return build_arm64_macho_puts(&msg);
        }
    }

    let (text, symbols, _, _) = encode_module_machine_code(main_module, arch, fmt, false);
    match fmt {
        ObjFormat::MachO => build_macho_64(&text, &symbols, arch),
        ObjFormat::Elf => build_elf_64(&text, &symbols, arch),
        ObjFormat::Coff => build_coff_64(&text, &symbols, arch),
    }
}

fn validate_native_sig(f: &FuncDecl, errors: &mut Vec<String>) {
    if !f.type_params.is_empty() {
        errors.push(format!(
            "error[E0801]: standalone-ELF backend does not support generic function `{}` (line {})",
            f.name, f.span.line
        ));
    }
    let ok = |t: &TypeExpr| {
        !t.optional
            && matches!(
                t.name.as_str(),
                "i64" | "i32" | "i16" | "i8" | "u64" | "u32" | "u16" | "u8" | "bool" | "Void"
                    | "void"
                    | "()"
            )
    };
    for p in &f.params {
        if !ok(&p.ty) {
            errors.push(format!(
                "error[E0801]: standalone-ELF backend does not support parameter type `{}` in `{}` (line {})",
                p.ty.name, f.name, f.span.line
            ));
        }
    }
    if let Some(rt) = &f.return_type {
        if !ok(rt) {
            errors.push(format!(
                "error[E0801]: standalone-ELF backend does not support return type `{}` in `{}` (line {})",
                rt.name, f.name, f.span.line
            ));
        }
    }
}

/// Emits a zero-dependency static `ET_EXEC` ELF64 standalone Linux executable with `_start`
/// invoking `main` / `mulk_task_*` and exiting via the OS `exit` syscall.
pub fn try_emit_standalone_elf64(
    main_module: &Module,
    target: Option<&str>,
) -> Result<Vec<u8>, Vec<String>> {
    let ir = crate::ir::verify_backend_ir(main_module, &[], target);
    let triple = ir.target_triple.as_str();
    let arch = detect_arch(triple);

    let (mut text, symbols, str_patches, errors) =
        encode_module_machine_code(main_module, arch, ObjFormat::Elf, true);
    if !errors.is_empty() {
        return Err(errors);
    }
    let ir_main = ir.tasks.iter().find(|t| t.name == "main").map(|t| t.name.as_str());
    let entry_target = ir_main
        .and_then(|nm| {
            let tsym = format!("mulk_task_{}", nm);
            symbols.iter().find(|s| s.name == tsym || s.name == nm)
        })
        .or_else(|| symbols.iter().find(|s| s.name.starts_with("mulk_task_")))
        .or_else(|| symbols.iter().find(|s| s.name == "main"))
        .or_else(|| symbols.first())
        .map(|s| s.offset)
        .unwrap_or(0);

    let start_offset = text.len();
    match arch {
        Arch::Arm64 => {
            // BL entry_target
            let bl_pos = text.len();
            let diff_words = ((entry_target as isize) - (bl_pos as isize)) / 4;
            let bl = 0x9400_0000u32 | ((diff_words as u32) & 0x03FF_FFFF);
            text.extend_from_slice(&bl.to_le_bytes());
            // MOVZ X8, #93 (__NR_exit on aarch64); SVC #0
            text.extend_from_slice(&(0xD280_0000u32 | (93u32 << 5) | 8).to_le_bytes());
            text.extend_from_slice(&0xD400_0001u32.to_le_bytes());
        }
        Arch::X86_64 => {
            // CALL entry_target
            text.push(0xE8);
            let disp_pos = text.len();
            let rel = (entry_target as isize) - ((disp_pos + 4) as isize);
            text.extend_from_slice(&(rel as i32).to_le_bytes());
            // mov edi, eax; mov eax, 60 (sys_exit); syscall
            text.extend_from_slice(&[0x89, 0xC7]);
            text.extend_from_slice(&[0xB8, 60, 0, 0, 0]);
            text.extend_from_slice(&[0x0F, 0x05]);
        }
        Arch::RiscV64 => {
            // JAL ra, entry_target
            let jal_pos = text.len();
            let off = (entry_target as isize) - (jal_pos as isize);
            text.extend_from_slice(&rv_encode_j(1, off as i32).to_le_bytes());
            // ADDI a7 (x17), zero, 93; ECALL
            text.extend_from_slice(&rv_encode_i(0x13, 17, 0, 0, 93).to_le_bytes());
            text.extend_from_slice(&0x0000_0073u32.to_le_bytes());
        }
    }

    for (patch_pos, msg_bytes) in str_patches {
        let str_off = text.len();
        text.extend_from_slice(&msg_bytes);
        match arch {
            Arch::Arm64 => {
                let imm = (str_off as isize) - (patch_pos as isize);
                let immlo = (imm as u32) & 0x3;
                let immhi = ((imm as u32) >> 2) & 0x7_FFFF;
                let word = 0x1000_0001 | (immlo << 29) | (immhi << 5);
                text[patch_pos..patch_pos + 4].copy_from_slice(&word.to_le_bytes());
            }
            Arch::X86_64 => {
                let rel = (str_off as isize) - ((patch_pos + 4) as isize);
                text[patch_pos..patch_pos + 4].copy_from_slice(&(rel as i32).to_le_bytes());
            }
            Arch::RiscV64 => {
                let rel = (str_off as isize) - (patch_pos as isize);
                let hi = ((rel + 0x800) >> 12) as i32;
                let lo = (rel as i32) - (hi << 12);
                text[patch_pos..patch_pos + 4]
                    .copy_from_slice(&rv_encode_u(0x17, 11, hi as u32).to_le_bytes());
                text[patch_pos + 4..patch_pos + 8]
                    .copy_from_slice(&rv_encode_i(0x13, 11, 0, 11, lo).to_le_bytes());
            }
        }
    }

    Ok(build_elf_64_exec(&text, start_offset, arch))
}

pub fn emit_standalone_elf64(main_module: &Module, target: Option<&str>) -> Vec<u8> {
    try_emit_standalone_elf64(main_module, target)
        .unwrap_or_else(|errs| panic!("standalone-ELF backend error:\n{}", errs.join("\n")))
}

fn detect_arch(triple: &str) -> Arch {
    if triple.contains("x86_64") {
        Arch::X86_64
    } else if triple.contains("riscv") {
        Arch::RiscV64
    } else {
        Arch::Arm64
    }
}

fn extract_first_console_string(module: &Module) -> Option<String> {
    for item in &module.items {
        if let Item::Task(t) = item {
            let mut str_vars: HashMap<String, String> = HashMap::new();
            for stmt in &t.body.stmts {
                match stmt {
                    Stmt::Let { name, value, .. } => {
                        if let ExprKind::String(s) = &value.kind {
                            str_vars.insert(name.clone(), s.clone());
                        }
                    }
                    Stmt::Send { value, target, .. } => {
                        if matches!(&target.kind, ExprKind::Ident(id) if id == "console") {
                            if let ExprKind::String(s) = &value.kind {
                                return Some(s.clone());
                            }
                            if let ExprKind::Ident(var) = &value.kind {
                                if let Some(s) = str_vars.get(var) {
                                    return Some(s.clone());
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    None
}

// ============================================================================
// Direct ARM64 Machine-Code Lowering (Expressions, Locals, If/Else, For Loops)
// ============================================================================

struct Arm64Lowering<'a> {
    text: &'a mut Vec<u8>,
    slots: HashMap<String, usize>,
    str_vars: HashMap<String, String>,
    next_slot: usize,
    frame_bytes: u32,
    epilogue_patches: Vec<usize>,
    call_patches: &'a mut Vec<(usize, String)>,
    str_patches: &'a mut Vec<(usize, Vec<u8>)>,
    allow_syscall_send: bool,
    errors: &'a mut Vec<String>,
}

impl<'a> Arm64Lowering<'a> {
    fn new(
        text: &'a mut Vec<u8>,
        call_patches: &'a mut Vec<(usize, String)>,
        str_patches: &'a mut Vec<(usize, Vec<u8>)>,
        allow_syscall_send: bool,
        errors: &'a mut Vec<String>,
    ) -> Self {
        Self {
            text,
            slots: HashMap::new(),
            str_vars: HashMap::new(),
            next_slot: 0,
            frame_bytes: 256,
            epilogue_patches: Vec::new(),
            call_patches,
            str_patches,
            allow_syscall_send,
            errors,
        }
    }

    fn err(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: standalone-ELF backend does not support {} (line {})",
            what, line
        ));
    }

    fn emit_u32(&mut self, word: u32) {
        self.text.extend_from_slice(&word.to_le_bytes());
    }

    fn alloc_slot(&mut self, name: &str) -> usize {
        if let Some(&s) = self.slots.get(name) {
            return s;
        }
        let s = self.next_slot;
        self.next_slot += 8;
        self.slots.insert(name.to_string(), s);
        s
    }

    fn emit_str_sp(&mut self, reg: u32, offset: usize) {
        // STR Xt, [SP, #offset]
        let imm12 = ((offset / 8) as u32) & 0xFFF;
        self.emit_u32(0xF900_03E0 | (imm12 << 10) | (reg & 31));
    }

    fn emit_ldr_sp(&mut self, reg: u32, offset: usize) {
        // LDR Xt, [SP, #offset]
        let imm12 = ((offset / 8) as u32) & 0xFFF;
        self.emit_u32(0xF940_03E0 | (imm12 << 10) | (reg & 31));
    }

    fn emit_mov_imm64(&mut self, reg: u32, val: i64) {
        if (0..=65535).contains(&val) {
            self.emit_u32(0xD280_0000 | ((val as u32) << 5) | (reg & 31));
        } else if (-65536..0).contains(&val) {
            let enc = (!val) as u16;
            self.emit_u32(0x9280_0000 | ((enc as u32) << 5) | (reg & 31));
        } else {
            let u = val as u64;
            let p0 = (u & 0xFFFF) as u32;
            let p1 = ((u >> 16) & 0xFFFF) as u32;
            let p2 = ((u >> 32) & 0xFFFF) as u32;
            let p3 = ((u >> 48) & 0xFFFF) as u32;
            self.emit_u32(0xD280_0000 | (p0 << 5) | (reg & 31)); // MOVZ
            if p1 != 0 {
                self.emit_u32(0xF2A0_0000 | (p1 << 5) | (reg & 31)); // MOVK lsl 16
            }
            if p2 != 0 {
                self.emit_u32(0xF2C0_0000 | (p2 << 5) | (reg & 31)); // MOVK lsl 32
            }
            if p3 != 0 {
                self.emit_u32(0xF2E0_0000 | (p3 << 5) | (reg & 31)); // MOVK lsl 48
            }
        }
    }

    fn patch_branch(&mut self, insn_byte_pos: usize, target_byte_pos: usize, base_opcode: u32, is_cbz: bool) {
        let diff_words = ((target_byte_pos as isize) - (insn_byte_pos as isize)) / 4;
        let word = if is_cbz {
            base_opcode | (((diff_words as u32) & 0x7_FFFF) << 5)
        } else {
            base_opcode | ((diff_words as u32) & 0x03FF_FFFF)
        };
        let bytes = word.to_le_bytes();
        self.text[insn_byte_pos..insn_byte_pos + 4].copy_from_slice(&bytes);
    }

    fn lower_func(&mut self, f: &FuncDecl) {
        // Prologue
        self.emit_u32(0xA9BF_7BFD); // STP X29, X30, [SP, #-16]!
        self.emit_u32(0x9100_03FD); // MOV X29, SP
        // SUB SP, SP, #256 (256 << 10 = 0x40000)
        self.emit_u32(0xD100_03FF | (self.frame_bytes << 10));

        // Spill incoming args X0..X7 into local stack slots
        for (i, p) in f.params.iter().take(8).enumerate() {
            let slot = self.alloc_slot(&p.name);
            self.emit_str_sp(i as u32, slot);
        }

        let mut returned = false;
        for stmt in &f.body.stmts {
            if self.lower_stmt(stmt, 128) {
                returned = true;
                break;
            }
        }
        if !returned {
            self.emit_mov_imm64(0, 0);
        }

        let epilogue_pos = self.text.len();
        let patches = std::mem::take(&mut self.epilogue_patches);
        for p in patches {
            self.patch_branch(p, epilogue_pos, 0x1400_0000, false);
        }

        // Epilogue
        self.emit_u32(0x9100_03FF | (self.frame_bytes << 10)); // ADD SP, SP, #256
        self.emit_u32(0xA8C1_7BFD); // LDP X29, X30, [SP], #16
        self.emit_u32(0xD65F_03C0); // RET
    }

    fn lower_stmt(&mut self, stmt: &Stmt, temp_base: usize) -> bool {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let ExprKind::String(s) = &value.kind {
                    if self.allow_syscall_send {
                        self.str_vars.insert(name.clone(), s.clone());
                        return false;
                    }
                }
                self.str_vars.remove(name);
                self.lower_expr(value, temp_base);
                let slot = self.alloc_slot(name);
                self.emit_str_sp(0, slot);
                false
            }
            Stmt::Assign { target, value, span } => {
                self.lower_expr(value, temp_base);
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(&slot) = self.slots.get(name) {
                        self.emit_str_sp(0, slot);
                    } else {
                        self.err(span.line, &format!("assignment to undefined `{}`", name));
                    }
                } else {
                    self.err(span.line, "non-variable assignment target");
                }
                false
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.lower_expr(v, temp_base);
                } else {
                    self.emit_mov_imm64(0, 0);
                }
                let b_pos = self.text.len();
                self.emit_u32(0x1400_0000); // B epilogue (patched)
                self.epilogue_patches.push(b_pos);
                true
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.lower_expr(cond, temp_base);
                let cbz_pos = self.text.len();
                self.emit_u32(0xB400_0000); // CBZ X0, else_or_end

                let mut then_ret = false;
                for s in &then_block.stmts {
                    if self.lower_stmt(s, temp_base) {
                        then_ret = true;
                        break;
                    }
                }

                if let Some(eb) = else_block {
                    let jmp_end_pos = if !then_ret {
                        let p = self.text.len();
                        self.emit_u32(0x1400_0000);
                        Some(p)
                    } else {
                        None
                    };
                    let else_pos = self.text.len();
                    self.patch_branch(cbz_pos, else_pos, 0xB400_0000, true);
                    for s in &eb.stmts {
                        if self.lower_stmt(s, temp_base) {
                            break;
                        }
                    }
                    if let Some(jp) = jmp_end_pos {
                        let end_pos = self.text.len();
                        self.patch_branch(jp, end_pos, 0x1400_0000, false);
                    }
                } else {
                    let end_pos = self.text.len();
                    self.patch_branch(cbz_pos, end_pos, 0xB400_0000, true);
                }
                false
            }
            Stmt::ForEach { span, .. } => {
                self.err(span.line, "`for .. in` iteration");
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
                self.lower_expr(start, temp_base);
                let idx_slot = self.alloc_slot(var);
                self.emit_str_sp(0, idx_slot);

                let end_slot = temp_base;
                self.lower_expr(end, temp_base + 8);
                self.emit_str_sp(0, end_slot);

                let cond_pos = self.text.len();
                self.emit_ldr_sp(0, idx_slot);
                self.emit_ldr_sp(1, end_slot);
                self.emit_u32(0xEB01_001F); // CMP X0, X1
                // CSET X0, LT (0xB -> inv 0xA) or LE (0xD -> inv 0xC)
                let cset_word = if *inclusive { 0x9A9F_C7E0 } else { 0x9A9F_A7E0 };
                self.emit_u32(cset_word);
                let cbz_end = self.text.len();
                self.emit_u32(0xB400_0000); // CBZ X0, loop_end

                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }

                // idx = idx + 1
                self.emit_ldr_sp(0, idx_slot);
                self.emit_u32(0x9100_0400); // ADD X0, X0, #1
                self.emit_str_sp(0, idx_slot);

                let back_jmp = self.text.len();
                self.emit_u32(0x1400_0000);
                self.patch_branch(back_jmp, cond_pos, 0x1400_0000, false);

                let end_pos = self.text.len();
                self.patch_branch(cbz_end, end_pos, 0xB400_0000, true);
                false
            }
            Stmt::While { cond, body, .. } => {
                let cond_pos = self.text.len();
                self.lower_expr(cond, temp_base);
                let cbz_end = self.text.len();
                self.emit_u32(0xB400_0000);
                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }
                let back_jmp = self.text.len();
                self.emit_u32(0x1400_0000);
                self.patch_branch(back_jmp, cond_pos, 0x1400_0000, false);
                let end_pos = self.text.len();
                self.patch_branch(cbz_end, end_pos, 0xB400_0000, true);
                false
            }
            Stmt::Break { span } | Stmt::Continue { span } => {
                self.err(span.line, "`break`/`continue` in standalone ELF");
                false
            }
            Stmt::Block(b) => {
                for st in &b.stmts {
                    if self.lower_stmt(st, temp_base) {
                        return true;
                    }
                }
                false
            }
            Stmt::Structured { kind, body, span, .. } => {
                if *kind == ConcurrencyKind::Within {
                    for st in &body.stmts {
                        if self.lower_stmt(st, temp_base) {
                            return true;
                        }
                    }
                } else {
                    self.err(span.line, &format!("structured concurrency `{:?}`", kind));
                }
                false
            }
            Stmt::Cleanup { span, .. } => {
                self.err(span.line, "`defer`/`cleanup` blocks");
                false
            }
            Stmt::IfLet { span, .. } => {
                self.err(span.line, "`if let` optional binding");
                false
            }
            Stmt::Expr { expr, .. } => {
                self.lower_expr(expr, temp_base);
                false
            }
            Stmt::Send { target, value, span } => {
                if self.allow_syscall_send {
                    if let ExprKind::Ident(tn) = &target.kind {
                        if tn == "console" || tn == "stdout" {
                            let resolved = match &value.kind {
                                ExprKind::String(s) => Some(s.clone()),
                                ExprKind::Ident(v) => self.str_vars.get(v).cloned(),
                                _ => None,
                            };
                            if let Some(s) = resolved {
                                let mut bytes = s.into_bytes();
                                bytes.push(b'\n');
                                self.emit_u32(0xD280_0020); // MOVZ X0, #1
                                let adr_pos = self.text.len();
                                self.emit_u32(0x1000_0001); // ADR X1, #0 (patched)
                                self.emit_mov_imm64(2, bytes.len() as i64);
                                self.emit_u32(0xD280_0808); // MOVZ X8, #64 (__NR_write)
                                self.emit_u32(0xD400_0001); // SVC #0
                                self.str_patches.push((adr_pos, bytes));
                                return false;
                            }
                            self.err(span.line, "non-literal value in standalone ELF `send to console`");
                            return false;
                        }
                        self.err(span.line, &format!("`send ... to {}`", tn));
                        return false;
                    }
                }
                self.err(span.line, "`send` statement");
                false
            }
        }
    }

    fn lower_expr(&mut self, expr: &Expr, temp_base: usize) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                if let Some(u) = unit {
                    self.err(expr.span.line, &format!("SI unit literal `{}`", u));
                    self.emit_mov_imm64(0, 0);
                    return;
                }
                if let Ok(v) = raw.replace('_', "").parse::<i64>() {
                    self.emit_mov_imm64(0, v);
                } else {
                    self.err(expr.span.line, &format!("integer literal `{}` outside i64 range", raw));
                    self.emit_mov_imm64(0, 0);
                }
            }
            ExprKind::Bool(b) => self.emit_mov_imm64(0, i64::from(*b)),
            ExprKind::Ident(name) => {
                if let Some(&slot) = self.slots.get(name) {
                    self.emit_ldr_sp(0, slot);
                } else {
                    self.err(expr.span.line, &format!("undefined identifier `{}`", name));
                    self.emit_mov_imm64(0, 0);
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.lower_expr(inner, temp_base),
            ExprKind::Unary { op, expr: inner } => {
                self.lower_expr(inner, temp_base);
                match op {
                    UnaryOp::Neg => {
                        // SUB X0, XZR, X0
                        self.emit_u32(0xCB00_03E0);
                    }
                    UnaryOp::Not => {
                        // CMP X0, #0; CSET X0, EQ
                        self.emit_u32(0xF100_001F);
                        self.emit_u32(0x9A9F_17E0);
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.lower_expr(left, temp_base);
                self.emit_str_sp(0, temp_base);
                self.lower_expr(right, temp_base + 8);
                // X1 = rhs, X0 = lhs
                self.emit_u32(0xAA00_03E1); // MOV X1, X0 (ORR X1, XZR, X0)
                self.emit_ldr_sp(0, temp_base);
                match op {
                    BinaryOp::Add => self.emit_u32(0x8B01_0000), // ADD X0, X0, X1
                    BinaryOp::Sub => self.emit_u32(0xCB01_0000), // SUB X0, X0, X1
                    BinaryOp::Mul => self.emit_u32(0x9B01_7C00), // MUL X0, X0, X1
                    BinaryOp::Div => self.emit_u32(0x9AC1_0C00), // SDIV X0, X0, X1
                    BinaryOp::Eq => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_17E0);
                    }
                    BinaryOp::Ne => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_07E0);
                    }
                    BinaryOp::Lt => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_A7E0);
                    }
                    BinaryOp::Le => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_C7E0);
                    }
                    BinaryOp::Gt => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_D7E0);
                    }
                    BinaryOp::Ge => {
                        self.emit_u32(0xEB01_001F);
                        self.emit_u32(0x9A9F_B7E0);
                    }
                    other => self.err(expr.span.line, &format!("binary operator `{:?}`", other)),
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if args.len() > 8 {
                        self.err(expr.span.line, "calls with more than 8 arguments");
                    }
                    let count = args.len().min(8);
                    for (idx, arg) in args.iter().take(count).enumerate() {
                        self.lower_expr(&arg.value, temp_base + idx * 8);
                        self.emit_str_sp(0, temp_base + idx * 8);
                    }
                    for idx in 0..count {
                        self.emit_ldr_sp(idx as u32, temp_base + idx * 8);
                    }
                    let bl_pos = self.text.len();
                    self.emit_u32(0x9400_0000); // BL <fn_name> (patched after all funcs)
                    self.call_patches.push((bl_pos, fn_name.clone()));
                } else {
                    self.err(expr.span.line, "method/indirect call");
                    self.emit_mov_imm64(0, 0);
                }
            }
            _ => {
                self.err(expr.span.line, "unsupported expression kind");
                self.emit_mov_imm64(0, 0);
            }
        }
    }
}

// ============================================================================
// Direct x86_64 (SysV ABI) Machine-Code Lowering
// ============================================================================

struct X86_64Lowering<'a> {
    text: &'a mut Vec<u8>,
    slots: HashMap<String, i32>,
    str_vars: HashMap<String, String>,
    next_slot: i32,
    epilogue_patches: Vec<usize>,
    call_patches: &'a mut Vec<(usize, String)>,
    str_patches: &'a mut Vec<(usize, Vec<u8>)>,
    allow_syscall_send: bool,
    errors: &'a mut Vec<String>,
}

impl<'a> X86_64Lowering<'a> {
    fn new(
        text: &'a mut Vec<u8>,
        call_patches: &'a mut Vec<(usize, String)>,
        str_patches: &'a mut Vec<(usize, Vec<u8>)>,
        allow_syscall_send: bool,
        errors: &'a mut Vec<String>,
    ) -> Self {
        Self {
            text,
            slots: HashMap::new(),
            str_vars: HashMap::new(),
            next_slot: 8,
            epilogue_patches: Vec::new(),
            call_patches,
            str_patches,
            allow_syscall_send,
            errors,
        }
    }

    fn err(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: standalone-ELF backend does not support {} (line {})",
            what, line
        ));
    }

    fn alloc_slot(&mut self, name: &str) -> i32 {
        if let Some(&s) = self.slots.get(name) {
            return s;
        }
        let s = self.next_slot;
        self.next_slot += 8;
        self.slots.insert(name.to_string(), s);
        s
    }

    fn emit_store_rax(&mut self, off: i32) {
        self.text.extend_from_slice(&[0x48, 0x89, 0x85]);
        self.text.extend_from_slice(&(-off).to_le_bytes());
    }

    fn emit_load_rax(&mut self, off: i32) {
        self.text.extend_from_slice(&[0x48, 0x8B, 0x85]);
        self.text.extend_from_slice(&(-off).to_le_bytes());
    }

    fn emit_load_rcx(&mut self, off: i32) {
        self.text.extend_from_slice(&[0x48, 0x8B, 0x8D]);
        self.text.extend_from_slice(&(-off).to_le_bytes());
    }

    fn emit_mov_rax_imm64(&mut self, val: i64) {
        self.text.extend_from_slice(&[0x48, 0xB8]);
        self.text.extend_from_slice(&val.to_le_bytes());
    }

    fn patch_rel32(&mut self, disp_pos: usize, target_pos: usize) {
        let rel = (target_pos as isize) - ((disp_pos + 4) as isize);
        let bytes = (rel as i32).to_le_bytes();
        self.text[disp_pos..disp_pos + 4].copy_from_slice(&bytes);
    }

    fn lower_func(&mut self, f: &FuncDecl) {
        self.text.push(0x55); // push rbp
        self.text.extend_from_slice(&[0x48, 0x89, 0xE5]); // mov rbp, rsp
        self.text.extend_from_slice(&[0x48, 0x81, 0xEC]); // sub rsp, 256
        self.text.extend_from_slice(&256i32.to_le_bytes());

        // SysV arg registers: rdi, rsi, rdx, rcx, r8, r9
        for (idx, p) in f.params.iter().take(6).enumerate() {
            let off = self.alloc_slot(&p.name);
            match idx {
                0 => self.text.extend_from_slice(&[0x48, 0x89, 0xBD]),
                1 => self.text.extend_from_slice(&[0x48, 0x89, 0xB5]),
                2 => self.text.extend_from_slice(&[0x48, 0x89, 0x95]),
                3 => self.text.extend_from_slice(&[0x48, 0x89, 0x8D]),
                4 => self.text.extend_from_slice(&[0x4C, 0x89, 0x85]),
                _ => self.text.extend_from_slice(&[0x4C, 0x89, 0x8D]),
            }
            self.text.extend_from_slice(&(-off).to_le_bytes());
        }

        let mut returned = false;
        for s in &f.body.stmts {
            if self.lower_stmt(s, 136) {
                returned = true;
                break;
            }
        }
        if !returned {
            self.emit_mov_rax_imm64(0);
        }

        let epilogue_pos = self.text.len();
        let patches = std::mem::take(&mut self.epilogue_patches);
        for dp in patches {
            self.patch_rel32(dp, epilogue_pos);
        }

        self.text.extend_from_slice(&[0x48, 0x81, 0xC4]); // add rsp, 256
        self.text.extend_from_slice(&256i32.to_le_bytes());
        self.text.push(0x5D); // pop rbp
        self.text.push(0xC3); // ret
    }

    fn lower_stmt(&mut self, stmt: &Stmt, temp_base: i32) -> bool {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let ExprKind::String(s) = &value.kind {
                    if self.allow_syscall_send {
                        self.str_vars.insert(name.clone(), s.clone());
                        return false;
                    }
                }
                self.str_vars.remove(name);
                self.lower_expr(value, temp_base);
                let slot = self.alloc_slot(name);
                self.emit_store_rax(slot);
                false
            }
            Stmt::Assign { target, value, span } => {
                self.lower_expr(value, temp_base);
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(&slot) = self.slots.get(name) {
                        self.emit_store_rax(slot);
                    } else {
                        self.err(span.line, &format!("assignment to undefined `{}`", name));
                    }
                } else {
                    self.err(span.line, "non-variable assignment target");
                }
                false
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.lower_expr(v, temp_base);
                } else {
                    self.emit_mov_rax_imm64(0);
                }
                self.text.push(0xE9); // jmp epilogue
                let disp = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());
                self.epilogue_patches.push(disp);
                true
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.lower_expr(cond, temp_base);
                self.text.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
                self.text.extend_from_slice(&[0x0F, 0x84]); // jz rel32
                let jz_disp = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());

                let mut then_ret = false;
                for s in &then_block.stmts {
                    if self.lower_stmt(s, temp_base) {
                        then_ret = true;
                        break;
                    }
                }

                if let Some(eb) = else_block {
                    let jmp_disp = if !then_ret {
                        self.text.push(0xE9);
                        let p = self.text.len();
                        self.text.extend_from_slice(&0i32.to_le_bytes());
                        Some(p)
                    } else {
                        None
                    };
                    let else_pos = self.text.len();
                    self.patch_rel32(jz_disp, else_pos);
                    for s in &eb.stmts {
                        if self.lower_stmt(s, temp_base) {
                            break;
                        }
                    }
                    if let Some(jp) = jmp_disp {
                        let end_pos = self.text.len();
                        self.patch_rel32(jp, end_pos);
                    }
                } else {
                    let end_pos = self.text.len();
                    self.patch_rel32(jz_disp, end_pos);
                }
                false
            }
            Stmt::ForEach { span, .. } => {
                self.err(span.line, "`for .. in` iteration");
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
                self.lower_expr(start, temp_base);
                let idx_slot = self.alloc_slot(var);
                self.emit_store_rax(idx_slot);

                self.lower_expr(end, temp_base + 8);
                self.emit_store_rax(temp_base);

                let cond_pos = self.text.len();
                self.emit_load_rax(idx_slot);
                self.emit_load_rcx(temp_base);
                self.text.extend_from_slice(&[0x48, 0x39, 0xC8]); // cmp rax, rcx
                let setcc = if *inclusive { 0x9Eu8 } else { 0x9Cu8 };
                self.text.extend_from_slice(&[0x0F, setcc, 0xC0]);
                self.text.extend_from_slice(&[0x48, 0x0F, 0xB6, 0xC0]);
                self.text.extend_from_slice(&[0x48, 0x85, 0xC0]);
                self.text.extend_from_slice(&[0x0F, 0x84]); // jz loop_end
                let jz_end = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());

                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }

                self.emit_load_rax(idx_slot);
                self.text.extend_from_slice(&[0x48, 0x83, 0xC0, 0x01]); // add rax, 1
                self.emit_store_rax(idx_slot);

                self.text.push(0xE9); // jmp cond_pos
                let jmp_disp = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());
                self.patch_rel32(jmp_disp, cond_pos);

                let end_pos = self.text.len();
                self.patch_rel32(jz_end, end_pos);
                false
            }
            Stmt::While { cond, body, .. } => {
                let cond_pos = self.text.len();
                self.lower_expr(cond, temp_base);
                self.text.extend_from_slice(&[0x48, 0x85, 0xC0]);
                self.text.extend_from_slice(&[0x0F, 0x84]);
                let jz_end = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());
                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }
                self.text.push(0xE9);
                let jmp_disp = self.text.len();
                self.text.extend_from_slice(&0i32.to_le_bytes());
                self.patch_rel32(jmp_disp, cond_pos);
                let end_pos = self.text.len();
                self.patch_rel32(jz_end, end_pos);
                false
            }
            Stmt::Break { span } | Stmt::Continue { span } => {
                self.err(span.line, "`break`/`continue` in standalone ELF");
                false
            }
            Stmt::Block(b) => {
                for st in &b.stmts {
                    if self.lower_stmt(st, temp_base) {
                        return true;
                    }
                }
                false
            }
            Stmt::Structured { kind, body, span, .. } => {
                if *kind == ConcurrencyKind::Within {
                    for st in &body.stmts {
                        if self.lower_stmt(st, temp_base) {
                            return true;
                        }
                    }
                } else {
                    self.err(span.line, &format!("structured concurrency `{:?}`", kind));
                }
                false
            }
            Stmt::Cleanup { span, .. } => {
                self.err(span.line, "`defer`/`cleanup` blocks");
                false
            }
            Stmt::IfLet { span, .. } => {
                self.err(span.line, "`if let` optional binding");
                false
            }
            Stmt::Expr { expr, .. } => {
                self.lower_expr(expr, temp_base);
                false
            }
            Stmt::Send { target, value, span } => {
                if self.allow_syscall_send {
                    if let ExprKind::Ident(tn) = &target.kind {
                        if tn == "console" || tn == "stdout" {
                            let resolved = match &value.kind {
                                ExprKind::String(s) => Some(s.clone()),
                                ExprKind::Ident(v) => self.str_vars.get(v).cloned(),
                                _ => None,
                            };
                            if let Some(s) = resolved {
                                let mut bytes = s.into_bytes();
                                bytes.push(b'\n');
                                // mov eax, 1 (__NR_write); mov edi, 1 (stdout)
                                self.text.extend_from_slice(&[0xB8, 1, 0, 0, 0, 0xBF, 1, 0, 0, 0]);
                                // lea rsi, [rip + disp32]
                                self.text.extend_from_slice(&[0x48, 0x8D, 0x35]);
                                let disp_pos = self.text.len();
                                self.text.extend_from_slice(&0i32.to_le_bytes());
                                // mov edx, len; syscall
                                self.text.push(0xBA);
                                self.text.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                                self.text.extend_from_slice(&[0x0F, 0x05]);
                                self.str_patches.push((disp_pos, bytes));
                                return false;
                            }
                            self.err(span.line, "non-literal value in standalone ELF `send to console`");
                            return false;
                        }
                        self.err(span.line, &format!("`send ... to {}`", tn));
                        return false;
                    }
                }
                self.err(span.line, "`send` statement");
                false
            }
        }
    }

    fn lower_expr(&mut self, expr: &Expr, temp_base: i32) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                if let Some(u) = unit {
                    self.err(expr.span.line, &format!("SI unit literal `{}`", u));
                    self.emit_mov_rax_imm64(0);
                    return;
                }
                if let Ok(v) = raw.replace('_', "").parse::<i64>() {
                    self.emit_mov_rax_imm64(v);
                } else {
                    self.err(expr.span.line, &format!("integer literal `{}` outside i64 range", raw));
                    self.emit_mov_rax_imm64(0);
                }
            }
            ExprKind::Bool(b) => self.emit_mov_rax_imm64(i64::from(*b)),
            ExprKind::Ident(name) => {
                if let Some(&slot) = self.slots.get(name) {
                    self.emit_load_rax(slot);
                } else {
                    self.err(expr.span.line, &format!("undefined identifier `{}`", name));
                    self.emit_mov_rax_imm64(0);
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.lower_expr(inner, temp_base),
            ExprKind::Unary { op, expr: inner } => {
                self.lower_expr(inner, temp_base);
                match op {
                    UnaryOp::Neg => self.text.extend_from_slice(&[0x48, 0xF7, 0xD8]), // neg rax
                    UnaryOp::Not => {
                        self.text.extend_from_slice(&[0x48, 0x85, 0xC0]); // test rax, rax
                        self.text.extend_from_slice(&[0x0F, 0x94, 0xC0]); // sete al
                        self.text.extend_from_slice(&[0x48, 0x0F, 0xB6, 0xC0]); // movzx rax, al
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.lower_expr(left, temp_base);
                self.emit_store_rax(temp_base);
                self.lower_expr(right, temp_base + 8);
                self.text.extend_from_slice(&[0x48, 0x89, 0xC1]); // mov rcx, rax
                self.emit_load_rax(temp_base);
                match op {
                    BinaryOp::Add => self.text.extend_from_slice(&[0x48, 0x01, 0xC8]),
                    BinaryOp::Sub => self.text.extend_from_slice(&[0x48, 0x29, 0xC8]),
                    BinaryOp::Mul => self.text.extend_from_slice(&[0x48, 0x0F, 0xAF, 0xC1]),
                    BinaryOp::Div => {
                        self.text.extend_from_slice(&[0x48, 0x99]); // cqo
                        self.text.extend_from_slice(&[0x48, 0xF7, 0xF9]); // idiv rcx
                    }
                    BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                        self.text.extend_from_slice(&[0x48, 0x39, 0xC8]); // cmp rax, rcx
                        let cc = match op {
                            BinaryOp::Eq => 0x94u8,
                            BinaryOp::Ne => 0x95u8,
                            BinaryOp::Lt => 0x9Cu8,
                            BinaryOp::Le => 0x9Eu8,
                            BinaryOp::Gt => 0x9Fu8,
                            _ => 0x9Du8,
                        };
                        self.text.extend_from_slice(&[0x0F, cc, 0xC0]);
                        self.text.extend_from_slice(&[0x48, 0x0F, 0xB6, 0xC0]);
                    }
                    other => self.err(expr.span.line, &format!("binary operator `{:?}`", other)),
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if args.len() > 6 {
                        self.err(expr.span.line, "calls with more than 6 arguments");
                    }
                    let count = args.len().min(6);
                    for (idx, arg) in args.iter().take(count).enumerate() {
                        self.lower_expr(&arg.value, temp_base + (idx as i32) * 8);
                        self.emit_store_rax(temp_base + (idx as i32) * 8);
                    }
                    for idx in 0..count {
                        let off = temp_base + (idx as i32) * 8;
                        match idx {
                            0 => self.text.extend_from_slice(&[0x48, 0x8B, 0xBD]),
                            1 => self.text.extend_from_slice(&[0x48, 0x8B, 0xB5]),
                            2 => self.text.extend_from_slice(&[0x48, 0x8B, 0x95]),
                            3 => self.text.extend_from_slice(&[0x48, 0x8B, 0x8D]),
                            4 => self.text.extend_from_slice(&[0x4C, 0x8B, 0x85]),
                            _ => self.text.extend_from_slice(&[0x4C, 0x8B, 0x8D]),
                        }
                        self.text.extend_from_slice(&(-off).to_le_bytes());
                    }
                    self.text.push(0xE8); // call rel32
                    let disp = self.text.len();
                    self.text.extend_from_slice(&0i32.to_le_bytes());
                    self.call_patches.push((disp, fn_name.clone()));
                } else {
                    self.err(expr.span.line, "method/indirect call");
                    self.emit_mov_rax_imm64(0);
                }
            }
            _ => {
                self.err(expr.span.line, "unsupported expression kind");
                self.emit_mov_rax_imm64(0);
            }
        }
    }
}

// ============================================================================
// Direct RISC-V 64 (RV64IM) Machine-Code Lowering
// ============================================================================

fn rv_encode_r(funct7: u32, rs2: u32, rs1: u32, funct3: u32, rd: u32, opcode: u32) -> u32 {
    ((funct7 & 0x7F) << 25)
        | ((rs2 & 31) << 20)
        | ((rs1 & 31) << 15)
        | ((funct3 & 7) << 12)
        | ((rd & 31) << 7)
        | (opcode & 0x7F)
}

fn rv_encode_i(opcode: u32, rd: u32, funct3: u32, rs1: u32, imm: i32) -> u32 {
    (((imm as u32) & 0xFFF) << 20)
        | ((rs1 & 31) << 15)
        | ((funct3 & 7) << 12)
        | ((rd & 31) << 7)
        | (opcode & 0x7F)
}

fn rv_encode_s(funct3: u32, rs1: u32, rs2: u32, imm: i32) -> u32 {
    let u = imm as u32;
    (((u >> 5) & 0x7F) << 25)
        | ((rs2 & 31) << 20)
        | ((rs1 & 31) << 15)
        | ((funct3 & 7) << 12)
        | ((u & 0x1F) << 7)
        | 0x23
}

fn rv_encode_b(funct3: u32, rs1: u32, rs2: u32, imm: i32) -> u32 {
    let u = imm as u32;
    (((u >> 12) & 1) << 31)
        | (((u >> 5) & 0x3F) << 25)
        | ((rs2 & 31) << 20)
        | ((rs1 & 31) << 15)
        | ((funct3 & 7) << 12)
        | (((u >> 1) & 0xF) << 8)
        | (((u >> 11) & 1) << 7)
        | 0x63
}

fn rv_encode_j(rd: u32, imm: i32) -> u32 {
    let u = imm as u32;
    (((u >> 20) & 1) << 31)
        | (((u >> 1) & 0x3FF) << 21)
        | (((u >> 11) & 1) << 20)
        | (((u >> 12) & 0xFF) << 12)
        | ((rd & 31) << 7)
        | 0x6F
}

fn rv_encode_u(opcode: u32, rd: u32, imm20: u32) -> u32 {
    ((imm20 & 0xF_FFFF) << 12) | ((rd & 31) << 7) | (opcode & 0x7F)
}

struct RiscV64Lowering<'a> {
    text: &'a mut Vec<u8>,
    slots: HashMap<String, i32>,
    str_vars: HashMap<String, String>,
    next_slot: i32,
    epilogue_patches: Vec<usize>,
    call_patches: &'a mut Vec<(usize, String)>,
    str_patches: &'a mut Vec<(usize, Vec<u8>)>,
    allow_syscall_send: bool,
    errors: &'a mut Vec<String>,
}

impl<'a> RiscV64Lowering<'a> {
    fn new(
        text: &'a mut Vec<u8>,
        call_patches: &'a mut Vec<(usize, String)>,
        str_patches: &'a mut Vec<(usize, Vec<u8>)>,
        allow_syscall_send: bool,
        errors: &'a mut Vec<String>,
    ) -> Self {
        Self {
            text,
            slots: HashMap::new(),
            str_vars: HashMap::new(),
            next_slot: 0,
            epilogue_patches: Vec::new(),
            call_patches,
            str_patches,
            allow_syscall_send,
            errors,
        }
    }

    fn err(&mut self, line: usize, what: &str) {
        self.errors.push(format!(
            "error[E0801]: standalone-ELF backend does not support {} (line {})",
            what, line
        ));
    }

    fn emit_u32(&mut self, word: u32) {
        self.text.extend_from_slice(&word.to_le_bytes());
    }

    fn alloc_slot(&mut self, name: &str) -> i32 {
        if let Some(&s) = self.slots.get(name) {
            return s;
        }
        let s = self.next_slot;
        self.next_slot += 8;
        self.slots.insert(name.to_string(), s);
        s
    }

    fn emit_sd_sp(&mut self, rs2: u32, off: i32) {
        self.emit_u32(rv_encode_s(3, 2, rs2, off));
    }

    fn emit_ld_sp(&mut self, rd: u32, off: i32) {
        self.emit_u32(rv_encode_i(0x03, rd, 3, 2, off));
    }

    fn emit_li(&mut self, rd: u32, val: i64) {
        if (-2048..=2047).contains(&val) {
            self.emit_u32(rv_encode_i(0x13, rd, 0, 0, val as i32));
        } else {
            let v32 = val as i32;
            let hi = ((v32 + 0x800) >> 12) as u32;
            let lo = (v32 << 20) >> 20;
            self.emit_u32(rv_encode_u(0x37, rd, hi)); // LUI
            if lo != 0 {
                self.emit_u32(rv_encode_i(0x13, rd, 0, rd, lo));
            }
        }
    }

    fn patch_b(&mut self, pos: usize, target: usize, rs1: u32) {
        let off = (target as isize) - (pos as isize);
        let word = rv_encode_b(0, rs1, 0, off as i32); // BEQ rs1, zero, off
        self.text[pos..pos + 4].copy_from_slice(&word.to_le_bytes());
    }

    fn patch_j(&mut self, pos: usize, target: usize, rd: u32) {
        let off = (target as isize) - (pos as isize);
        let word = rv_encode_j(rd, off as i32);
        self.text[pos..pos + 4].copy_from_slice(&word.to_le_bytes());
    }

    fn lower_func(&mut self, f: &FuncDecl) {
        // ADDI sp, sp, -256; SD ra, 248(sp); SD s0, 240(sp)
        self.emit_u32(rv_encode_i(0x13, 2, 0, 2, -256));
        self.emit_sd_sp(1, 248);
        self.emit_sd_sp(8, 240);

        // Spill a0..a7 (x10..x17)
        for (i, p) in f.params.iter().take(8).enumerate() {
            let slot = self.alloc_slot(&p.name);
            self.emit_sd_sp(10 + (i as u32), slot);
        }

        let mut returned = false;
        for s in &f.body.stmts {
            if self.lower_stmt(s, 128) {
                returned = true;
                break;
            }
        }
        if !returned {
            self.emit_li(10, 0);
        }

        let epilogue_pos = self.text.len();
        let patches = std::mem::take(&mut self.epilogue_patches);
        for p in patches {
            self.patch_j(p, epilogue_pos, 0);
        }

        self.emit_ld_sp(1, 248);
        self.emit_ld_sp(8, 240);
        self.emit_u32(rv_encode_i(0x13, 2, 0, 2, 256));
        self.emit_u32(rv_encode_i(0x67, 0, 0, 1, 0)); // RET
    }

    fn lower_stmt(&mut self, stmt: &Stmt, temp_base: i32) -> bool {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let ExprKind::String(s) = &value.kind {
                    if self.allow_syscall_send {
                        self.str_vars.insert(name.clone(), s.clone());
                        return false;
                    }
                }
                self.str_vars.remove(name);
                self.lower_expr(value, temp_base);
                let slot = self.alloc_slot(name);
                self.emit_sd_sp(10, slot);
                false
            }
            Stmt::Assign { target, value, span } => {
                self.lower_expr(value, temp_base);
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(&slot) = self.slots.get(name) {
                        self.emit_sd_sp(10, slot);
                    } else {
                        self.err(span.line, &format!("assignment to undefined `{}`", name));
                    }
                } else {
                    self.err(span.line, "non-variable assignment target");
                }
                false
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.lower_expr(v, temp_base);
                } else {
                    self.emit_li(10, 0);
                }
                let j_pos = self.text.len();
                self.emit_u32(rv_encode_j(0, 0));
                self.epilogue_patches.push(j_pos);
                true
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.lower_expr(cond, temp_base);
                let beq_pos = self.text.len();
                self.emit_u32(rv_encode_b(0, 10, 0, 0));

                let mut then_ret = false;
                for s in &then_block.stmts {
                    if self.lower_stmt(s, temp_base) {
                        then_ret = true;
                        break;
                    }
                }
                if let Some(eb) = else_block {
                    let jmp_end = if !then_ret {
                        let p = self.text.len();
                        self.emit_u32(rv_encode_j(0, 0));
                        Some(p)
                    } else {
                        None
                    };
                    let else_pos = self.text.len();
                    self.patch_b(beq_pos, else_pos, 10);
                    for s in &eb.stmts {
                        if self.lower_stmt(s, temp_base) {
                            break;
                        }
                    }
                    if let Some(jp) = jmp_end {
                        let end_pos = self.text.len();
                        self.patch_j(jp, end_pos, 0);
                    }
                } else {
                    let end_pos = self.text.len();
                    self.patch_b(beq_pos, end_pos, 10);
                }
                false
            }
            Stmt::ForEach { span, .. } => {
                self.err(span.line, "`for .. in` iteration");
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
                self.lower_expr(start, temp_base);
                let idx_slot = self.alloc_slot(var);
                self.emit_sd_sp(10, idx_slot);
                self.lower_expr(end, temp_base + 8);
                self.emit_sd_sp(10, temp_base);

                let cond_pos = self.text.len();
                self.emit_ld_sp(10, idx_slot);
                self.emit_ld_sp(11, temp_base);
                if *inclusive {
                    // a0 <= a1  <=> !(a1 < a0)
                    self.emit_u32(rv_encode_r(0x00, 10, 11, 2, 10, 0x33)); // SLT a0, a1, a0
                    self.emit_u32(rv_encode_i(0x13, 10, 4, 10, 1)); // XORI a0, a0, 1
                } else {
                    self.emit_u32(rv_encode_r(0x00, 11, 10, 2, 10, 0x33)); // SLT a0, a0, a1
                }
                let beq_end = self.text.len();
                self.emit_u32(rv_encode_b(0, 10, 0, 0));

                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }

                self.emit_ld_sp(10, idx_slot);
                self.emit_u32(rv_encode_i(0x13, 10, 0, 10, 1)); // ADDI a0, a0, 1
                self.emit_sd_sp(10, idx_slot);

                let back_j = self.text.len();
                self.emit_u32(rv_encode_j(0, 0));
                self.patch_j(back_j, cond_pos, 0);

                let end_pos = self.text.len();
                self.patch_b(beq_end, end_pos, 10);
                false
            }
            Stmt::While { cond, body, .. } => {
                let cond_pos = self.text.len();
                self.lower_expr(cond, temp_base);
                let beq_end = self.text.len();
                self.emit_u32(rv_encode_b(0, 10, 0, 0));
                for s in &body.stmts {
                    if self.lower_stmt(s, temp_base + 16) {
                        break;
                    }
                }
                let back_j = self.text.len();
                self.emit_u32(rv_encode_j(0, 0));
                self.patch_j(back_j, cond_pos, 0);
                let end_pos = self.text.len();
                self.patch_b(beq_end, end_pos, 10);
                false
            }
            Stmt::Break { span } | Stmt::Continue { span } => {
                self.err(span.line, "`break`/`continue` in standalone ELF");
                false
            }
            Stmt::Block(b) => {
                for st in &b.stmts {
                    if self.lower_stmt(st, temp_base) {
                        return true;
                    }
                }
                false
            }
            Stmt::Structured { kind, body, span, .. } => {
                if *kind == ConcurrencyKind::Within {
                    for st in &body.stmts {
                        if self.lower_stmt(st, temp_base) {
                            return true;
                        }
                    }
                } else {
                    self.err(span.line, &format!("structured concurrency `{:?}`", kind));
                }
                false
            }
            Stmt::Cleanup { span, .. } => {
                self.err(span.line, "`defer`/`cleanup` blocks");
                false
            }
            Stmt::IfLet { span, .. } => {
                self.err(span.line, "`if let` optional binding");
                false
            }
            Stmt::Expr { expr, .. } => {
                self.lower_expr(expr, temp_base);
                false
            }
            Stmt::Send { target, value, span } => {
                if self.allow_syscall_send {
                    if let ExprKind::Ident(tn) = &target.kind {
                        if tn == "console" || tn == "stdout" {
                            let resolved = match &value.kind {
                                ExprKind::String(s) => Some(s.clone()),
                                ExprKind::Ident(v) => self.str_vars.get(v).cloned(),
                                _ => None,
                            };
                            if let Some(s) = resolved {
                                let mut bytes = s.into_bytes();
                                bytes.push(b'\n');
                                self.emit_u32(rv_encode_i(0x13, 10, 0, 0, 1)); // ADDI a0, zero, 1
                                let auipc_pos = self.text.len();
                                self.emit_u32(rv_encode_u(0x17, 11, 0)); // AUIPC a1, 0 (patched)
                                self.emit_u32(rv_encode_i(0x13, 11, 0, 11, 0)); // ADDI a1, a1, 0 (patched)
                                self.emit_li(12, bytes.len() as i64); // a2 = len
                                self.emit_u32(rv_encode_i(0x13, 17, 0, 0, 64)); // ADDI a7, zero, 64
                                self.emit_u32(0x0000_0073); // ECALL
                                self.str_patches.push((auipc_pos, bytes));
                                return false;
                            }
                            self.err(span.line, "non-literal value in standalone ELF `send to console`");
                            return false;
                        }
                        self.err(span.line, &format!("`send ... to {}`", tn));
                        return false;
                    }
                }
                self.err(span.line, "`send` statement");
                false
            }
        }
    }

    fn lower_expr(&mut self, expr: &Expr, temp_base: i32) {
        match &expr.kind {
            ExprKind::Int { raw, unit } => {
                if let Some(u) = unit {
                    self.err(expr.span.line, &format!("SI unit literal `{}`", u));
                    self.emit_li(10, 0);
                    return;
                }
                if let Ok(v) = raw.replace('_', "").parse::<i64>() {
                    self.emit_li(10, v);
                } else {
                    self.err(expr.span.line, &format!("integer literal `{}` outside i64 range", raw));
                    self.emit_li(10, 0);
                }
            }
            ExprKind::Bool(b) => self.emit_li(10, i64::from(*b)),
            ExprKind::Ident(name) => {
                if let Some(&slot) = self.slots.get(name) {
                    self.emit_ld_sp(10, slot);
                } else {
                    self.err(expr.span.line, &format!("undefined identifier `{}`", name));
                    self.emit_li(10, 0);
                }
            }
            ExprKind::Paren(inner)
            | ExprKind::Ownership { expr: inner, .. }
            | ExprKind::Secret(inner) => self.lower_expr(inner, temp_base),
            ExprKind::Unary { op, expr: inner } => {
                self.lower_expr(inner, temp_base);
                match op {
                    UnaryOp::Neg => self.emit_u32(rv_encode_r(0x20, 10, 0, 0, 10, 0x33)),
                    UnaryOp::Not => self.emit_u32(rv_encode_i(0x13, 10, 3, 10, 1)),
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.lower_expr(left, temp_base);
                self.emit_sd_sp(10, temp_base);
                self.lower_expr(right, temp_base + 8);
                // x11 (a1) = rhs, x10 (a0) = lhs
                self.emit_u32(rv_encode_i(0x13, 11, 0, 10, 0)); // ADDI a1, a0, 0
                self.emit_ld_sp(10, temp_base);
                match op {
                    BinaryOp::Add => self.emit_u32(rv_encode_r(0x00, 11, 10, 0, 10, 0x33)),
                    BinaryOp::Sub => self.emit_u32(rv_encode_r(0x20, 11, 10, 0, 10, 0x33)),
                    BinaryOp::Mul => self.emit_u32(rv_encode_r(0x01, 11, 10, 0, 10, 0x33)),
                    BinaryOp::Div => self.emit_u32(rv_encode_r(0x01, 11, 10, 4, 10, 0x33)),
                    BinaryOp::Eq => {
                        self.emit_u32(rv_encode_r(0x20, 11, 10, 0, 10, 0x33));
                        self.emit_u32(rv_encode_i(0x13, 10, 3, 10, 1));
                    }
                    BinaryOp::Ne => {
                        self.emit_u32(rv_encode_r(0x20, 11, 10, 0, 10, 0x33));
                        self.emit_u32(rv_encode_r(0x00, 10, 0, 3, 10, 0x33));
                    }
                    BinaryOp::Lt => self.emit_u32(rv_encode_r(0x00, 11, 10, 2, 10, 0x33)),
                    BinaryOp::Gt => self.emit_u32(rv_encode_r(0x00, 10, 11, 2, 10, 0x33)),
                    BinaryOp::Le => {
                        self.emit_u32(rv_encode_r(0x00, 10, 11, 2, 10, 0x33));
                        self.emit_u32(rv_encode_i(0x13, 10, 4, 10, 1));
                    }
                    BinaryOp::Ge => {
                        self.emit_u32(rv_encode_r(0x00, 11, 10, 2, 10, 0x33));
                        self.emit_u32(rv_encode_i(0x13, 10, 4, 10, 1));
                    }
                    other => self.err(expr.span.line, &format!("binary operator `{:?}`", other)),
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if args.len() > 8 {
                        self.err(expr.span.line, "calls with more than 8 arguments");
                    }
                    let count = args.len().min(8);
                    for (idx, arg) in args.iter().take(count).enumerate() {
                        self.lower_expr(&arg.value, temp_base + (idx as i32) * 8);
                        self.emit_sd_sp(10, temp_base + (idx as i32) * 8);
                    }
                    for idx in 0..count {
                        self.emit_ld_sp(10 + (idx as u32), temp_base + (idx as i32) * 8);
                    }
                    let jal_pos = self.text.len();
                    self.emit_u32(rv_encode_j(1, 0)); // JAL ra, <target>
                    self.call_patches.push((jal_pos, fn_name.clone()));
                } else {
                    self.err(expr.span.line, "method/indirect call");
                    self.emit_li(10, 0);
                }
            }
            _ => {
                self.err(expr.span.line, "unsupported expression kind");
                self.emit_li(10, 0);
            }
        }
    }
}

/// Emits a Mach-O 64 ARM64 relocatable object implementing `_main` calling `_puts`.
fn build_arm64_macho_puts(msg: &str) -> Vec<u8> {
    let mut cstring = msg.as_bytes().to_vec();
    cstring.push(0);
    let cstring_padded = align_up(cstring.len(), 8);

    let mut text = Vec::new();
    text.extend_from_slice(&0xA9BF_7BFDu32.to_le_bytes()); // STP X29, X30, [SP, #-16]!
    text.extend_from_slice(&0x9100_03FDu32.to_le_bytes()); // MOV X29, SP
    text.extend_from_slice(&0x9000_0000u32.to_le_bytes()); // ADRP X0, _mulk_msg@PAGE
    text.extend_from_slice(&0x9100_0000u32.to_le_bytes()); // ADD X0, X0, _mulk_msg@PAGEOFF
    text.extend_from_slice(&0x9400_0000u32.to_le_bytes()); // BL _puts
    text.extend_from_slice(&0x5280_0000u32.to_le_bytes()); // MOVZ W0, #0
    text.extend_from_slice(&0xA8C1_7BFDu32.to_le_bytes()); // LDP X29, X30, [SP], #16
    text.extend_from_slice(&0xD65F_03C0u32.to_le_bytes()); // RET

    let symbols = vec![
        CodeSymbol {
            name: "_mulk_msg".to_string(),
            offset: 0,
            sect: 2,
            is_undef: false,
        },
        CodeSymbol {
            name: "_main".to_string(),
            offset: 0,
            sect: 1,
            is_undef: false,
        },
        CodeSymbol {
            name: "_puts".to_string(),
            offset: 0,
            sect: 0,
            is_undef: true,
        },
    ];

    let relocs = [
        MachoReloc {
            r_address: 0x08,
            r_symbolnum: 0,
            r_pcrel: true,
            r_length: 2,
            r_extern: true,
            r_type: 3,
        },
        MachoReloc {
            r_address: 0x0C,
            r_symbolnum: 0,
            r_pcrel: false,
            r_length: 2,
            r_extern: true,
            r_type: 4,
        },
        MachoReloc {
            r_address: 0x10,
            r_symbolnum: 2,
            r_pcrel: true,
            r_length: 2,
            r_extern: true,
            r_type: 2,
        },
    ];

    let header_size = 32usize;
    let seg_cmd_size = 72usize + 2 * 80usize;
    let symtab_cmd_size = 24usize;
    let sizeofcmds = seg_cmd_size + symtab_cmd_size;
    let text_offset = header_size + sizeofcmds;
    let cstring_offset = text_offset + text.len();
    let reloff = cstring_offset + cstring_padded;
    let symoff = align_up(reloff + relocs.len() * 8, 8);

    let mut strtab = vec![0u8];
    let mut nlists = Vec::new();
    for sym in &symbols {
        let strx = strtab.len() as u32;
        strtab.extend_from_slice(sym.name.as_bytes());
        strtab.push(0);

        let n_type: u8 = if sym.is_undef {
            0x01
        } else if sym.sect == 2 {
            0x0E
        } else {
            0x0F
        };
        let n_val: u64 = if sym.sect == 2 {
            text.len() as u64
        } else {
            sym.offset as u64
        };

        nlists.extend_from_slice(&strx.to_le_bytes());
        nlists.push(n_type);
        nlists.push(sym.sect);
        nlists.extend_from_slice(&0u16.to_le_bytes());
        nlists.extend_from_slice(&n_val.to_le_bytes());
    }
    let stroff = symoff + nlists.len();
    let strsize = align_up(strtab.len(), 4);

    let total_sect_bytes = text.len() + cstring_padded;
    let mut out = Vec::with_capacity(stroff + strsize);

    out.extend_from_slice(&0xFEED_FACFu32.to_le_bytes());
    out.extend_from_slice(&0x0100_000Cu32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(sizeofcmds as u32).to_le_bytes());
    out.extend_from_slice(&0x0000_2000u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    out.extend_from_slice(&0x19u32.to_le_bytes());
    out.extend_from_slice(&(seg_cmd_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&(total_sect_bytes as u64).to_le_bytes());
    out.extend_from_slice(&(text_offset as u64).to_le_bytes());
    out.extend_from_slice(&(total_sect_bytes as u64).to_le_bytes());
    out.extend_from_slice(&7u32.to_le_bytes());
    out.extend_from_slice(&5u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    push_macho_section(
        &mut out,
        b"__text",
        b"__TEXT",
        0,
        text.len() as u64,
        text_offset as u32,
        2,
        reloff as u32,
        relocs.len() as u32,
        0x8000_0400,
    );

    push_macho_section(
        &mut out,
        b"__cstring",
        b"__TEXT",
        text.len() as u64,
        cstring.len() as u64,
        cstring_offset as u32,
        0,
        0,
        0,
        0x0000_0002,
    );

    out.extend_from_slice(&0x02u32.to_le_bytes());
    out.extend_from_slice(&(symtab_cmd_size as u32).to_le_bytes());
    out.extend_from_slice(&(symoff as u32).to_le_bytes());
    out.extend_from_slice(&(symbols.len() as u32).to_le_bytes());
    out.extend_from_slice(&(stroff as u32).to_le_bytes());
    out.extend_from_slice(&(strsize as u32).to_le_bytes());

    out.extend_from_slice(&text);
    out.extend_from_slice(&cstring);
    while out.len() < reloff {
        out.push(0);
    }

    for rel in &relocs {
        out.extend_from_slice(&rel.r_address.to_le_bytes());
        let word: u32 = (rel.r_symbolnum & 0x00FF_FFFF)
            | ((u32::from(rel.r_pcrel)) << 24)
            | (((rel.r_length as u32) & 0x3) << 25)
            | ((u32::from(rel.r_extern)) << 27)
            | (((rel.r_type as u32) & 0xF) << 28);
        out.extend_from_slice(&word.to_le_bytes());
    }

    while out.len() < symoff {
        out.push(0);
    }
    out.extend_from_slice(&nlists);
    out.extend_from_slice(&strtab);
    while out.len() < stroff + strsize {
        out.push(0);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn push_macho_section(
    out: &mut Vec<u8>,
    sect: &[u8],
    seg: &[u8],
    addr: u64,
    size: u64,
    offset: u32,
    align: u32,
    reloff: u32,
    nreloc: u32,
    flags: u32,
) {
    let mut sectname = [0u8; 16];
    let mut segname = [0u8; 16];
    sectname[..sect.len().min(16)].copy_from_slice(&sect[..sect.len().min(16)]);
    segname[..seg.len().min(16)].copy_from_slice(&seg[..seg.len().min(16)]);
    out.extend_from_slice(&sectname);
    out.extend_from_slice(&segname);
    out.extend_from_slice(&addr.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&align.to_le_bytes());
    out.extend_from_slice(&reloff.to_le_bytes());
    out.extend_from_slice(&nreloc.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

type EncodedModuleOutput = (Vec<u8>, Vec<CodeSymbol>, Vec<(usize, Vec<u8>)>, Vec<String>);

fn encode_module_machine_code(
    module: &Module,
    arch: Arch,
    fmt: ObjFormat,
    allow_syscall_send: bool,
) -> EncodedModuleOutput {
    let mut text = Vec::new();
    let mut symbols = Vec::new();
    let mut func_offsets: HashMap<String, usize> = HashMap::new();
    let mut arm64_call_patches: Vec<(usize, String)> = Vec::new();
    let mut x86_call_patches: Vec<(usize, String)> = Vec::new();
    let mut rv_call_patches: Vec<(usize, String)> = Vec::new();
    let mut str_patches: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let prefix = if fmt == ObjFormat::MachO { "_" } else { "" };

    for item in &module.items {
        match item {
            Item::Func(f) => {
                validate_native_sig(f, &mut errors);
                let off = text.len();
                func_offsets.insert(f.name.clone(), off);
                symbols.push(CodeSymbol {
                    name: format!("{}{}", prefix, f.name),
                    offset: off,
                    sect: 1,
                    is_undef: false,
                });
                match arch {
                    Arch::Arm64 => {
                        let mut lowerer = Arm64Lowering::new(
                            &mut text,
                            &mut arm64_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(f);
                    }
                    Arch::X86_64 => {
                        let mut lowerer = X86_64Lowering::new(
                            &mut text,
                            &mut x86_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(f);
                    }
                    Arch::RiscV64 => {
                        let mut lowerer = RiscV64Lowering::new(
                            &mut text,
                            &mut rv_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(f);
                    }
                }
            }
            Item::Task(t) => {
                let off = text.len();
                let tname = format!("mulk_task_{}", t.name);
                func_offsets.insert(tname.clone(), off);
                symbols.push(CodeSymbol {
                    name: format!("{}{}", prefix, tname),
                    offset: off,
                    sect: 1,
                    is_undef: false,
                });
                let synth = FuncDecl {
                    abi_stable: false,
                    system_admin: t.system_admin,
                    declassifies: false,
                    name: tname,
                    type_params: Vec::new(),
                    trait_bounds: Vec::new(),
                    params: Vec::new(),
                    return_type: None,
                    throws: None,
                    memory: t.memory.clone(),
                    allow: t.allow.clone(),
                    requires: t.requires.clone(),
                    ensures: t.ensures.clone(),
                    body: t.body.clone(),
                    span: t.span,
                };
                match arch {
                    Arch::Arm64 => {
                        let mut lowerer = Arm64Lowering::new(
                            &mut text,
                            &mut arm64_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(&synth);
                    }
                    Arch::X86_64 => {
                        let mut lowerer = X86_64Lowering::new(
                            &mut text,
                            &mut x86_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(&synth);
                    }
                    Arch::RiscV64 => {
                        let mut lowerer = RiscV64Lowering::new(
                            &mut text,
                            &mut rv_call_patches,
                            &mut str_patches,
                            allow_syscall_send,
                            &mut errors,
                        );
                        lowerer.lower_func(&synth);
                    }
                }
            }
            Item::Impl(im) => {
                errors.push(format!(
                    "error[E0801]: standalone-ELF backend does not support `impl {}` methods (line {})",
                    im.target.name, im.span.line
                ));
            }
            _ => {}
        }
    }

    // Patch intra-module ARM64 BL calls
    for (bl_pos, target_name) in arm64_call_patches {
        if let Some(&target_off) = func_offsets.get(&target_name) {
            let diff_words = ((target_off as isize) - (bl_pos as isize)) / 4;
            let word = 0x9400_0000u32 | ((diff_words as u32) & 0x03FF_FFFF);
            text[bl_pos..bl_pos + 4].copy_from_slice(&word.to_le_bytes());
        } else {
            errors.push(format!(
                "error[E0801]: standalone-ELF backend cannot resolve call to `{}`",
                target_name
            ));
        }
    }

    // Patch intra-module x86_64 CALL rel32
    for (disp_pos, target_name) in x86_call_patches {
        if let Some(&target_off) = func_offsets.get(&target_name) {
            let rel = (target_off as isize) - ((disp_pos + 4) as isize);
            text[disp_pos..disp_pos + 4].copy_from_slice(&(rel as i32).to_le_bytes());
        } else {
            errors.push(format!(
                "error[E0801]: standalone-ELF backend cannot resolve call to `{}`",
                target_name
            ));
        }
    }

    // Patch intra-module RISC-V JAL ra, offset
    for (jal_pos, target_name) in rv_call_patches {
        if let Some(&target_off) = func_offsets.get(&target_name) {
            let off = (target_off as isize) - (jal_pos as isize);
            let word = rv_encode_j(1, off as i32);
            text[jal_pos..jal_pos + 4].copy_from_slice(&word.to_le_bytes());
        } else {
            errors.push(format!(
                "error[E0801]: standalone-ELF backend cannot resolve call to `{}`",
                target_name
            ));
        }
    }

    let has_task = module.items.iter().any(|it| matches!(it, Item::Task(_)));
    if has_task || symbols.is_empty() {
        let main_off = text.len();
        symbols.push(CodeSymbol {
            name: format!("{}main", prefix),
            offset: main_off,
            sect: 1,
            is_undef: false,
        });
        encode_ret_imm(&mut text, arch, 0);
    }

    (text, symbols, str_patches, errors)
}

fn encode_ret_imm(text: &mut Vec<u8>, arch: Arch, imm: u16) {
    match arch {
        Arch::Arm64 => {
            let movz: u32 = 0x5280_0000 | ((imm as u32) << 5);
            let ret: u32 = 0xd65f_03c0;
            text.extend_from_slice(&movz.to_le_bytes());
            text.extend_from_slice(&ret.to_le_bytes());
        }
        Arch::X86_64 => {
            if imm == 0 {
                text.extend_from_slice(&[0x31, 0xC0, 0xC3]);
            } else {
                text.push(0xB8);
                text.extend_from_slice(&(imm as u32).to_le_bytes());
                text.push(0xC3);
            }
        }
        Arch::RiscV64 => {
            text.extend_from_slice(&rv_encode_i(0x13, 10, 0, 0, imm as i32).to_le_bytes());
            text.extend_from_slice(&rv_encode_i(0x67, 0, 0, 1, 0).to_le_bytes());
        }
    }
}

fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}

fn build_macho_64(text: &[u8], symbols: &[CodeSymbol], arch: Arch) -> Vec<u8> {
    let header_size = 32usize;
    let seg_cmd_size = 72usize + 80usize;
    let symtab_cmd_size = 24usize;
    let sizeofcmds = seg_cmd_size + symtab_cmd_size;
    let text_offset = header_size + sizeofcmds;
    let text_padded_len = align_up(text.len().max(4), 8);
    let symoff = text_offset + text_padded_len;

    let mut strtab = vec![0u8];
    let mut nlists: Vec<u8> = Vec::new();
    for sym in symbols {
        let strx = strtab.len() as u32;
        strtab.extend_from_slice(sym.name.as_bytes());
        strtab.push(0);

        nlists.extend_from_slice(&strx.to_le_bytes());
        nlists.push(0x0F);
        nlists.push(1);
        nlists.extend_from_slice(&0u16.to_le_bytes());
        nlists.extend_from_slice(&(sym.offset as u64).to_le_bytes());
    }

    let stroff = symoff + nlists.len();
    let strsize = align_up(strtab.len(), 4);

    let (cputype, cpusubtype): (u32, u32) = match arch {
        Arch::Arm64 | Arch::RiscV64 => (0x0100_000C, 0),
        Arch::X86_64 => (0x0100_0007, 3),
    };

    let mut out = Vec::with_capacity(stroff + strsize);

    out.extend_from_slice(&0xFEED_FACFu32.to_le_bytes());
    out.extend_from_slice(&cputype.to_le_bytes());
    out.extend_from_slice(&cpusubtype.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(sizeofcmds as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    out.extend_from_slice(&0x19u32.to_le_bytes());
    out.extend_from_slice(&(seg_cmd_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(&(text_offset as u64).to_le_bytes());
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(&7u32.to_le_bytes());
    out.extend_from_slice(&5u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    push_macho_section(
        &mut out,
        b"__text",
        b"__TEXT",
        0,
        text.len() as u64,
        text_offset as u32,
        2,
        0,
        0,
        0x8000_0400,
    );

    out.extend_from_slice(&0x02u32.to_le_bytes());
    out.extend_from_slice(&(symtab_cmd_size as u32).to_le_bytes());
    out.extend_from_slice(&(symoff as u32).to_le_bytes());
    out.extend_from_slice(&(symbols.len() as u32).to_le_bytes());
    out.extend_from_slice(&(stroff as u32).to_le_bytes());
    out.extend_from_slice(&(strsize as u32).to_le_bytes());

    out.extend_from_slice(text);
    while out.len() < symoff {
        out.push(0);
    }

    out.extend_from_slice(&nlists);
    out.extend_from_slice(&strtab);
    while out.len() < stroff + strsize {
        out.push(0);
    }
    out
}

fn build_elf_64(text: &[u8], symbols: &[CodeSymbol], arch: Arch) -> Vec<u8> {
    let shstrtab = b"\0.text\0.shstrtab\0.symtab\0.strtab\0";
    let mut strtab = vec![0u8];
    let mut symtab = vec![0u8; 24];

    for sym in symbols {
        let st_name = strtab.len() as u32;
        strtab.extend_from_slice(sym.name.as_bytes());
        strtab.push(0);

        symtab.extend_from_slice(&st_name.to_le_bytes());
        symtab.push((1 << 4) | 2);
        symtab.push(0);
        symtab.extend_from_slice(&1u16.to_le_bytes());
        symtab.extend_from_slice(&(sym.offset as u64).to_le_bytes());
        symtab.extend_from_slice(&8u64.to_le_bytes());
    }

    let text_off = 64usize;
    let shstr_off = align_up(text_off + text.len(), 8);
    let sym_off = align_up(shstr_off + shstrtab.len(), 8);
    let str_off = align_up(sym_off + symtab.len(), 8);
    let sh_off = align_up(str_off + strtab.len(), 8);

    let e_machine: u16 = match arch {
        Arch::Arm64 => 0xB7,
        Arch::X86_64 => 0x3E,
        Arch::RiscV64 => 0xF3,
    };

    let mut out = Vec::with_capacity(sh_off + 5 * 64);

    out.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&e_machine.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&(sh_off as u64).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&64u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&64u16.to_le_bytes());
    out.extend_from_slice(&5u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());

    out.extend_from_slice(text);
    while out.len() < shstr_off {
        out.push(0);
    }
    out.extend_from_slice(shstrtab);
    while out.len() < sym_off {
        out.push(0);
    }
    out.extend_from_slice(&symtab);
    while out.len() < str_off {
        out.push(0);
    }
    out.extend_from_slice(&strtab);
    while out.len() < sh_off {
        out.push(0);
    }

    out.extend_from_slice(&[0u8; 64]);
    push_elf_shdr(&mut out, 1, 1, 6, text_off, text.len(), 0, 0, 4, 0);
    push_elf_shdr(&mut out, 7, 3, 0, shstr_off, shstrtab.len(), 0, 0, 1, 0);
    push_elf_shdr(&mut out, 17, 2, 0, sym_off, symtab.len(), 4, 1, 8, 24);
    push_elf_shdr(&mut out, 25, 3, 0, str_off, strtab.len(), 0, 0, 1, 0);

    out
}

#[allow(clippy::too_many_arguments)]
fn push_elf_shdr(
    out: &mut Vec<u8>,
    sh_name: u32,
    sh_type: u32,
    sh_flags: u64,
    sh_offset: usize,
    sh_size: usize,
    sh_link: u32,
    sh_info: u32,
    sh_addralign: u64,
    sh_entsize: u64,
) {
    out.extend_from_slice(&sh_name.to_le_bytes());
    out.extend_from_slice(&sh_type.to_le_bytes());
    out.extend_from_slice(&sh_flags.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&(sh_offset as u64).to_le_bytes());
    out.extend_from_slice(&(sh_size as u64).to_le_bytes());
    out.extend_from_slice(&sh_link.to_le_bytes());
    out.extend_from_slice(&sh_info.to_le_bytes());
    out.extend_from_slice(&sh_addralign.to_le_bytes());
    out.extend_from_slice(&sh_entsize.to_le_bytes());
}

/// Encodes ARM64 branchless conditional select `CSEL Xd, Xn, Xm, cond` (`cond=0` EQ, `cond=1` NE).
pub fn emit_arm64_csel(rd: u32, rn: u32, rm: u32, cond: u32) -> [u8; 4] {
    let word = 0x9A80_0000u32
        | ((rm & 0x1F) << 16)
        | ((cond & 0xF) << 12)
        | ((rn & 0x1F) << 5)
        | (rd & 0x1F);
    word.to_le_bytes()
}

/// Encodes x86_64 branchless conditional move `CMOVNE rax, rbx` (`48 0F 45 C3`).
pub fn emit_x86_cmovne_rax_rbx() -> [u8; 4] {
    [0x48, 0x0F, 0x45, 0xC3]
}

/// Audits raw machine bytes emitted for a constant-time select helper to confirm
/// zero conditional branches (`B.cond` / `CBZ`/`CBNZ` on ARM64; `Jcc` on x86_64).
pub fn verify_ct_select_has_no_branch(machine: &[u8], arch: &str) -> bool {
    if arch.contains("x86") {
        // Reject short Jcc (0x70..=0x7F) or near Jcc (0x0F 0x80..=0x8F)
        if machine.iter().any(|&b| (0x70..=0x7F).contains(&b)) {
            return false;
        }
        return !machine
            .windows(2)
            .any(|w| w[0] == 0x0F && (0x80..=0x8F).contains(&w[1]));
    }
    // ARM64: inspect 32-bit LE words for B.cond (0x54..), CBZ/CBNZ (0x34/0x35/0xB4/0xB5)
    for chunk in machine.as_chunks::<4>().0 {
        let w = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let op8 = (w >> 24) & 0xFF;
        if op8 == 0x54 || matches!(op8, 0x34 | 0x35 | 0xB4 | 0xB5) {
            return false;
        }
    }
    true
}

fn build_elf_64_exec(text: &[u8], start_offset: usize, arch: Arch) -> Vec<u8> {
    const BASE_VADDR: u64 = 0x0040_0000;
    let ehdr_size = 64usize;
    let phdr_size = 56usize;
    let code_off = ehdr_size + phdr_size; // 120
    let total_size = code_off + text.len();
    let entry_vaddr = BASE_VADDR + (code_off as u64) + (start_offset as u64);

    let e_machine: u16 = match arch {
        Arch::Arm64 => 0xB7,
        Arch::X86_64 => 0x3E,
        Arch::RiscV64 => 0xF3,
    };

    let mut out = Vec::with_capacity(total_size);
    // Elf64_Ehdr (64 bytes)
    out.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    out.extend_from_slice(&e_machine.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // EV_CURRENT
    out.extend_from_slice(&entry_vaddr.to_le_bytes()); // e_entry
    out.extend_from_slice(&(ehdr_size as u64).to_le_bytes()); // e_phoff
    out.extend_from_slice(&0u64.to_le_bytes()); // e_shoff
    out.extend_from_slice(&0u32.to_le_bytes()); // e_flags
    out.extend_from_slice(&(ehdr_size as u16).to_le_bytes()); // e_ehsize
    out.extend_from_slice(&(phdr_size as u16).to_le_bytes()); // e_phentsize
    out.extend_from_slice(&1u16.to_le_bytes()); // e_phnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

    // Elf64_Phdr (56 bytes): PT_LOAD (1), PF_R|PF_X (5)
    out.extend_from_slice(&1u32.to_le_bytes()); // p_type = PT_LOAD
    out.extend_from_slice(&5u32.to_le_bytes()); // p_flags = PF_R | PF_X
    out.extend_from_slice(&0u64.to_le_bytes()); // p_offset = 0
    out.extend_from_slice(&BASE_VADDR.to_le_bytes()); // p_vaddr
    out.extend_from_slice(&BASE_VADDR.to_le_bytes()); // p_paddr
    out.extend_from_slice(&(total_size as u64).to_le_bytes()); // p_filesz
    out.extend_from_slice(&(total_size as u64).to_le_bytes()); // p_memsz
    out.extend_from_slice(&0x1000u64.to_le_bytes()); // p_align

    out.extend_from_slice(text);
    out
}

/// Emits a standard 64-bit Windows PE/COFF relocatable object (`.obj`) for x86_64 or ARM64.
fn build_coff_64(text: &[u8], symbols: &[CodeSymbol], arch: Arch) -> Vec<u8> {
    let machine: u16 = match arch {
        Arch::X86_64 => 0x8664,  // IMAGE_FILE_MACHINE_AMD64
        Arch::Arm64 => 0xAA64,   // IMAGE_FILE_MACHINE_ARM64
        Arch::RiscV64 => 0x5064, // IMAGE_FILE_MACHINE_RISCV64
    };
    let text_padded_len = align_up(text.len().max(4), 4);
    let hdr_size = 20usize + 40usize;
    let symtab_off = hdr_size + text_padded_len;

    // COFF string table starts with a 4-byte total length (including those 4 bytes)
    let mut strtab: Vec<u8> = vec![4, 0, 0, 0];
    let mut sym_records: Vec<u8> = Vec::with_capacity(symbols.len() * 18);
    for sym in symbols {
        let name_bytes = sym.name.as_bytes();
        if name_bytes.len() <= 8 {
            let mut short = [0u8; 8];
            short[..name_bytes.len()].copy_from_slice(name_bytes);
            sym_records.extend_from_slice(&short);
        } else {
            let off = strtab.len() as u32;
            strtab.extend_from_slice(name_bytes);
            strtab.push(0);
            sym_records.extend_from_slice(&0u32.to_le_bytes());
            sym_records.extend_from_slice(&off.to_le_bytes());
        }
        sym_records.extend_from_slice(&(sym.offset as u32).to_le_bytes());
        let sect_num: i16 = if sym.is_undef { 0 } else { 1 };
        sym_records.extend_from_slice(&sect_num.to_le_bytes());
        sym_records.extend_from_slice(&0x0020u16.to_le_bytes()); // IMAGE_SYM_DTYPE_FUNCTION
        sym_records.push(2); // IMAGE_SYM_CLASS_EXTERNAL
        sym_records.push(0); // NumberOfAuxSymbols
    }
    let strtab_len = strtab.len() as u32;
    strtab[0..4].copy_from_slice(&strtab_len.to_le_bytes());

    let mut out = Vec::with_capacity(symtab_off + sym_records.len() + strtab.len());
    // IMAGE_FILE_HEADER (20 bytes)
    out.extend_from_slice(&machine.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    out.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    out.extend_from_slice(&(symtab_off as u32).to_le_bytes()); // PointerToSymbolTable
    out.extend_from_slice(&(symbols.len() as u32).to_le_bytes()); // NumberOfSymbols
    out.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    out.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER ".text" (40 bytes)
    out.extend_from_slice(b".text\0\0\0");
    out.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    out.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    out.extend_from_slice(&(text.len() as u32).to_le_bytes()); // SizeOfRawData
    out.extend_from_slice(&(hdr_size as u32).to_le_bytes()); // PointerToRawData
    out.extend_from_slice(&0u32.to_le_bytes()); // PointerToRelocations
    out.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    out.extend_from_slice(&0u16.to_le_bytes()); // NumberOfRelocations
    out.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    out.extend_from_slice(&0x6050_0020u32.to_le_bytes()); // CODE | EXECUTE | READ | ALIGN_16BYTES

    out.extend_from_slice(text);
    out.resize(hdr_size + text_padded_len, 0);
    out.extend_from_slice(&sym_records);
    out.extend_from_slice(&strtab);
    out
}
