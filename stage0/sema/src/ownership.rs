use std::collections::{HashMap, HashSet};

use mulk_ast::*;

#[derive(Debug, Clone)]
struct VarState {
    mutable: bool,
    moved_at: Option<Span>,
    freed: bool,
    type_name: String,
    borrowed_from: Option<String>,
    dangling: Option<(String, Span)>,
}

impl VarState {
    fn new(mutable: bool, type_name: String) -> Self {
        Self {
            mutable,
            moved_at: None,
            freed: false,
            type_name,
            borrowed_from: None,
            dangling: None,
        }
    }
}

fn type_expr_root_name(ty: Option<&TypeExpr>) -> String {
    ty.map(|t| t.name.clone()).unwrap_or_default()
}

fn infer_init_type_name(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Member { target, member } = &callee.kind {
                if member == "new" {
                    if let ExprKind::Ident(cls) = &target.kind {
                        return cls.clone();
                    }
                }
            }
            if let ExprKind::Ident(fn_name) = &callee.kind {
                if fn_name == "channel" {
                    return "Channel".to_string();
                }
            }
            String::new()
        }
        ExprKind::Paren(inner) | ExprKind::Ownership { expr: inner, .. } => infer_init_type_name(inner),
        _ => String::new(),
    }
}

fn infer_as_str_source(expr: &Expr) -> Option<String> {
    if let ExprKind::Call { callee, args } = &expr.kind {
        if args.is_empty() {
            if let ExprKind::Member { target, member } = &callee.kind {
                if member == "asStr" {
                    return extract_ownership_root_ident(target);
                }
            }
        }
    }
    None
}

fn is_sync_type_name(name: &str) -> bool {
    matches!(name, "Atomic" | "Lock" | "ReadWrite" | "Channel")
}

fn is_mutating_container_method(member: &str) -> bool {
    matches!(
        member,
        "add"
            | "set"
            | "pop"
            | "remove"
            | "clear"
            | "free"
            | "addLine"
            | "addInt"
            | "addBool"
            | "addF64"
            | "addJsonStr"
            | "addByte"
            | "addStr"
    )
}

pub fn check_ownership(module: &Module, diags: &mut Vec<Diagnostic>) {
    check_ownership_program(module, &[], diags);
}

pub fn check_ownership_program(
    module: &Module,
    imported: &[Module],
    diags: &mut Vec<Diagnostic>,
) {
    let mut func_param_modes: HashMap<String, Vec<Option<OwnershipMode>>> = HashMap::new();
    let mut method_param_modes: HashMap<(String, String), Vec<Option<OwnershipMode>>> = HashMap::new();
    for m in imported.iter().chain(std::iter::once(module)) {
        for item in &m.items {
            match item {
                Item::Func(f) => {
                    func_param_modes.insert(
                        f.name.clone(),
                        f.params.iter().map(|p| p.mode).collect(),
                    );
                }
                Item::Impl(im) => {
                    for meth in &im.methods {
                        let modes: Vec<Option<OwnershipMode>> = meth
                            .params
                            .iter()
                            .filter(|p| p.name != "self")
                            .map(|p| p.mode)
                            .collect();
                        method_param_modes.insert((im.target.name.clone(), meth.name.clone()), modes);
                    }
                }
                _ => {}
            }
        }
    }

    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut vars = HashMap::new();
                for p in &t.params {
                    let mutable = matches!(p.mode, Some(OwnershipMode::Edit | OwnershipMode::Take));
                    vars.insert(
                        p.name.clone(),
                        VarState::new(mutable, type_expr_root_name(Some(&p.ty))),
                    );
                }
                let mut checker = OwnershipChecker {
                    diags,
                    func_param_modes: &func_param_modes,
                    method_param_modes: &method_param_modes,
                    loop_outer_vars: Vec::new(),
                    cleanup_frames: Vec::new(),
                };
                checker.visit_block(&t.body, &mut vars);
            }
            Item::Func(f) => {
                let mut vars = HashMap::new();
                for p in &f.params {
                    let mutable = matches!(p.mode, Some(OwnershipMode::Edit | OwnershipMode::Take));
                    vars.insert(
                        p.name.clone(),
                        VarState::new(mutable, type_expr_root_name(Some(&p.ty))),
                    );
                }
                let mut checker = OwnershipChecker {
                    diags,
                    func_param_modes: &func_param_modes,
                    method_param_modes: &method_param_modes,
                    loop_outer_vars: Vec::new(),
                    cleanup_frames: Vec::new(),
                };
                checker.visit_block(&f.body, &mut vars);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut vars = HashMap::new();
                    for p in &f.params {
                        let mutable = matches!(p.mode, Some(OwnershipMode::Edit | OwnershipMode::Take));
                        vars.insert(
                            p.name.clone(),
                            VarState::new(mutable, type_expr_root_name(Some(&p.ty))),
                        );
                    }
                    let mut checker = OwnershipChecker {
                        diags,
                        func_param_modes: &func_param_modes,
                        method_param_modes: &method_param_modes,
                        loop_outer_vars: Vec::new(),
                        cleanup_frames: Vec::new(),
                    };
                    checker.visit_block(&f.body, &mut vars);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) => {}
            Item::Route(rt) => {
                let mut vars = HashMap::new();
                let mut checker = OwnershipChecker {
                    diags,
                    func_param_modes: &func_param_modes,
                    method_param_modes: &method_param_modes,
                    loop_outer_vars: Vec::new(),
                    cleanup_frames: Vec::new(),
                };
                checker.visit_block(&rt.body, &mut vars);
            }
        }
    }
}

struct OwnershipChecker<'a> {
    diags: &'a mut Vec<Diagnostic>,
    func_param_modes: &'a HashMap<String, Vec<Option<OwnershipMode>>>,
    method_param_modes: &'a HashMap<(String, String), Vec<Option<OwnershipMode>>>,
    loop_outer_vars: Vec<HashSet<String>>,
    cleanup_frames: Vec<Vec<(CleanupKind, Block)>>,
}

impl<'a> OwnershipChecker<'a> {
    fn mark_freed_binding(&mut self, name: &str, span: Span, vars: &mut HashMap<String, VarState>) {
        if let Some(st) = vars.get_mut(name) {
            if let Some(moved_span) = st.moved_at {
                let msg = if st.freed {
                    format!(
                        "double free or use after free of `{}` (previously freed at line {})",
                        name, moved_span.line
                    )
                } else {
                    format!(
                        "use of moved value `{}` (previously moved via `take` at line {})",
                        name, moved_span.line
                    )
                };
                self.diags.push(Diagnostic::error("E0301", msg, span));
                return;
            }
            if self.loop_outer_vars.iter().any(|outer| outer.contains(name)) {
                self.diags.push(
                    Diagnostic::error(
                        "E0301",
                        format!("cannot free/move outer binding `{}` inside a loop", name),
                        span,
                    )
                    .with_hint("allocate inside the loop or free once after the loop exits"),
                );
            }
            st.moved_at = Some(span);
            st.freed = true;
        }
        for st in vars.values_mut() {
            if st.borrowed_from.as_deref() == Some(name) && st.dangling.is_none() {
                st.dangling = Some((name.to_string(), span));
            }
        }
    }

    fn visit_block(&mut self, block: &Block, vars: &mut HashMap<String, VarState>) {
        let outer_keys: HashSet<String> = vars.keys().cloned().collect();
        let mut scoped = vars.clone();
        self.cleanup_frames.push(Vec::new());
        let mut saw_return = false;
        for (i, stmt) in block.stmts.iter().enumerate() {
            if let Stmt::Cleanup { kind, body, .. } = stmt {
                if let Some(frame) = self.cleanup_frames.last_mut() {
                    frame.push((*kind, body.clone()));
                }
            } else {
                if matches!(stmt, Stmt::Return { .. }) {
                    saw_return = true;
                }
                let exits_via_return = !self.loop_outer_vars.is_empty()
                    && !block.stmts[i..].iter().any(stmt_has_loop_jump)
                    && block.stmts[i..].iter().any(stmt_always_returns);
                if exits_via_return {
                    let saved = std::mem::take(&mut self.loop_outer_vars);
                    self.visit_stmt(stmt, &mut scoped);
                    self.loop_outer_vars = saved;
                } else {
                    self.visit_stmt(stmt, &mut scoped);
                }
            }
        }
        let cleanups = self.cleanup_frames.pop().unwrap_or_default();
        if !saw_return {
            for (kind, cbody) in cleanups.iter().rev() {
                if *kind == CleanupKind::Always {
                    self.visit_block(cbody, &mut scoped);
                }
            }
            for (kind, cbody) in cleanups.iter().rev() {
                if *kind == CleanupKind::OnFail {
                    let mut fail_scoped = scoped.clone();
                    self.visit_block(cbody, &mut fail_scoped);
                }
            }
        }
        for (name, outer_state) in vars.iter_mut() {
            if outer_keys.contains(name) {
                if let Some(inner_state) = scoped.get(name) {
                    outer_state.moved_at = inner_state.moved_at;
                    outer_state.freed = inner_state.freed;
                    outer_state.dangling = inner_state.dangling.clone();
                }
            }
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, vars: &mut HashMap<String, VarState>) {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                ty,
                value,
                ..
            } => {
                self.visit_expr(value, vars);
                let mut tname = type_expr_root_name(ty.as_ref());
                if tname.is_empty() {
                    tname = infer_init_type_name(value);
                }
                let mut st = VarState::new(*mutable, tname);
                st.borrowed_from = infer_as_str_source(value);
                vars.insert(name.clone(), st);
            }
            Stmt::Assign { target, value, .. } => {
                self.visit_expr(value, vars);
                if let Some(name) = extract_ownership_root_ident(target) {
                    if let Some(state) = vars.get_mut(&name) {
                        if let Some(moved_span) = state.moved_at {
                            if matches!(&target.kind, ExprKind::Ident(_)) {
                                if state.mutable {
                                    state.moved_at = None;
                                }
                            } else {
                                self.diags.push(Diagnostic::error(
                                    "E0301",
                                    format!(
                                        "use of moved value `{}` (previously moved via `take` at line {})",
                                        name, moved_span.line
                                    ),
                                    target.span,
                                ));
                            }
                        }
                        if !state.mutable {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0304",
                                    format!(
                                        "cannot mutate immutable `let`/`read` binding `{}`",
                                        name
                                    ),
                                    target.span,
                                )
                                .with_hint(format!(
                                    "declare `{}` with `var` or parameter mode `edit` if mutation is intended",
                                    name
                                )),
                            );
                        } else if matches!(&target.kind, ExprKind::Ident(_)) {
                            state.moved_at = None;
                        }
                    }
                }
                if !matches!(&target.kind, ExprKind::Ident(_)) {
                    self.visit_expr(target, vars);
                }
            }
            Stmt::Send { value, target, .. } => {
                self.visit_expr(value, vars);
                self.visit_expr(target, vars);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.visit_expr(v, vars);
                    if let ExprKind::Ident(rname) = &v.kind {
                        if vars.get(rname).is_some_and(|s| s.type_name == "Channel") {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0302",
                                    format!(
                                        "cannot return local `Channel` `{}` from function because it is closed when this scope exits",
                                        rname
                                    ),
                                    v.span,
                                )
                                .with_hint("create the `Channel` in the caller and pass it as a parameter"),
                            );
                        }
                        if let Some(src_tb) = vars.get(rname).and_then(|s| s.borrowed_from.clone()) {
                            let is_local_freed = vars.get(&src_tb).is_some_and(|s| s.freed)
                                || self.cleanup_frames.iter().any(|frame| {
                                    frame.iter().any(|(_, cbody)| {
                                        let mut r = HashSet::new();
                                        let mut w = HashSet::new();
                                        let outer = HashSet::from([src_tb.clone()]);
                                        let sync_v = HashSet::new();
                                        let mut locs = HashSet::new();
                                        collect_block_rw(cbody, &outer, &sync_v, &mut locs, &mut r, &mut w);
                                        w.contains(&src_tb)
                                    })
                                });
                            if is_local_freed {
                                self.diags.push(
                                    Diagnostic::error(
                                        "E0302",
                                        format!(
                                            "cannot return borrowed string view `{}` after or across `{}.free()`",
                                            rname, src_tb
                                        ),
                                        v.span,
                                    )
                                    .with_hint("copy or finish using `.asStr()` before calling `.free()`"),
                                );
                            }
                        }
                    }
                }
                let saved_loop_outer = std::mem::take(&mut self.loop_outer_vars);
                let frames = self.cleanup_frames.clone();
                let mut ret_scoped = vars.clone();
                for frame in frames.iter().rev() {
                    for (kind, cbody) in frame.iter().rev() {
                        if *kind == CleanupKind::Always {
                            self.visit_block(cbody, &mut ret_scoped);
                        }
                    }
                }
                self.loop_outer_vars = saved_loop_outer;
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                self.visit_expr(start, vars);
                self.visit_expr(end, vars);
                let outer_names: HashSet<String> = vars.keys().cloned().collect();
                let mut loop_vars = vars.clone();
                loop_vars.insert(var.clone(), VarState::new(false, String::new()));
                self.loop_outer_vars.push(outer_names);
                self.visit_block(body, &mut loop_vars);
                self.loop_outer_vars.pop();
                for (name, st) in vars.iter_mut() {
                    if let Some(m) = loop_vars.get(name).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                }
            }
            Stmt::ForEach { var, iter, body, .. } => {
                self.visit_expr(iter, vars);
                let outer_names: HashSet<String> = vars.keys().cloned().collect();
                let mut loop_vars = vars.clone();
                loop_vars.insert(var.clone(), VarState::new(false, String::new()));
                self.loop_outer_vars.push(outer_names);
                self.visit_block(body, &mut loop_vars);
                self.loop_outer_vars.pop();
                for (name, st) in vars.iter_mut() {
                    if let Some(m) = loop_vars.get(name).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                self.visit_expr(cond, vars);
                let outer_names: HashSet<String> = vars.keys().cloned().collect();
                let mut loop_vars = vars.clone();
                self.loop_outer_vars.push(outer_names);
                self.visit_block(body, &mut loop_vars);
                self.loop_outer_vars.pop();
                for (name, st) in vars.iter_mut() {
                    if let Some(m) = loop_vars.get(name).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.visit_expr(cond, vars);
                let mut then_vars = vars.clone();
                self.visit_block(then_block, &mut then_vars);
                let mut else_vars = vars.clone();
                if let Some(eb) = else_block {
                    self.visit_block(eb, &mut else_vars);
                }
                let then_div = block_always_diverges(then_block);
                let else_div = else_block.as_ref().is_some_and(block_always_diverges);
                merge_branch_var_states(
                    vars,
                    (!then_div).then_some(&then_vars),
                    (!else_div).then_some(&else_vars),
                );
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                self.visit_expr(expr, vars);
                let mut then_vars = vars.clone();
                then_vars.insert(name.clone(), VarState::new(false, String::new()));
                self.visit_block(then_block, &mut then_vars);
                let mut else_vars = vars.clone();
                if let Some(eb) = else_block {
                    self.visit_block(eb, &mut else_vars);
                }
                let then_div = block_always_diverges(then_block);
                let else_div = else_block.as_ref().is_some_and(block_always_diverges);
                merge_branch_var_states(
                    vars,
                    (!then_div).then_some(&then_vars),
                    (!else_div).then_some(&else_vars),
                );
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                span,
            } => {
                if let Some(d) = deadline {
                    self.visit_expr(d, vars);
                }
                if matches!(kind, ConcurrencyKind::Parallel | ConcurrencyKind::Race) && body.stmts.len() > 1 {
                    let outer_names: std::collections::HashSet<String> = vars.keys().cloned().collect();
                    let sync_vars: std::collections::HashSet<String> = vars
                        .iter()
                        .filter(|(_, st)| is_sync_type_name(&st.type_name))
                        .map(|(k, _)| k.clone())
                        .collect();
                    let ch_vars: std::collections::HashSet<String> = vars
                        .iter()
                        .filter(|(_, st)| st.type_name == "Channel")
                        .map(|(k, _)| k.clone())
                        .collect();
                    let mut branch_reads: Vec<std::collections::HashSet<String>> = Vec::with_capacity(body.stmts.len());
                    let mut branch_writes: Vec<std::collections::HashSet<String>> = Vec::with_capacity(body.stmts.len());
                    let mut branch_ch_sends: Vec<std::collections::HashSet<String>> = Vec::with_capacity(body.stmts.len());
                    for st in &body.stmts {
                        let mut r = std::collections::HashSet::new();
                        let mut w = std::collections::HashSet::new();
                        let mut cs = std::collections::HashSet::new();
                        let mut locals = std::collections::HashSet::new();
                        collect_stmt_rw_ch(st, &outer_names, &sync_vars, &ch_vars, &mut locals, &mut r, &mut w, &mut cs);
                        branch_reads.push(r);
                        branch_writes.push(w);
                        branch_ch_sends.push(cs);
                    }
                    let mut reported = std::collections::HashSet::new();
                    for i in 0..body.stmts.len() {
                        for j in 0..body.stmts.len() {
                            if i == j {
                                continue;
                            }
                            for c in &branch_ch_sends[i] {
                                if branch_ch_sends[j].contains(c) && reported.insert(format!("ch:{}", c)) {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0303",
                                            format!(
                                                "SPSC `Channel` `{}` cannot have multiple concurrent producer branches in `{}`",
                                                c,
                                                if *kind == ConcurrencyKind::Race { "race" } else { "parallel" }
                                            ),
                                            *span,
                                        )
                                        .with_hint("restrict sending on an SPSC `Channel` to a single producer task/branch"),
                                    );
                                }
                            }
                            for v in &branch_writes[i] {
                                if (branch_writes[j].contains(v) || branch_reads[j].contains(v))
                                    && reported.insert(v.clone())
                                {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0303",
                                            format!(
                                                "conflicting concurrent access to shared variable `{}` across `{}` branches",
                                                v,
                                                if *kind == ConcurrencyKind::Race { "race" } else { "parallel" }
                                            ),
                                            *span,
                                        )
                                        .with_hint("isolate mutations inside branch-local bindings or synchronize via a bounded `Channel` / `std.sync` ring"),
                                    );
                                }
                            }
                        }
                    }
                }
                self.visit_block(body, vars);
            }
            Stmt::Block(b) | Stmt::Cleanup { body: b, .. } => {
                self.visit_block(b, vars);
            }
            Stmt::Expr { expr, .. } => {
                self.visit_expr(expr, vars);
            }
        }
    }

    fn visit_expr(&mut self, expr: &Expr, vars: &mut HashMap<String, VarState>) {
        match &expr.kind {
            ExprKind::Ident(name) => {
                if let Some(st) = vars.get(name) {
                    if let Some((ref src_tb, freed_span)) = st.dangling {
                        self.diags.push(
                            Diagnostic::error(
                                "E0302",
                                format!(
                                    "use of dangling string view `{}` after `{}.free()` at line {}",
                                    name, src_tb, freed_span.line
                                ),
                                expr.span,
                            )
                            .with_hint("copy or consume `.asStr()` before freeing the builder"),
                        );
                    } else if let Some(moved_span) = st.moved_at {
                        self.diags.push(
                            Diagnostic::error(
                                "E0301",
                                format!(
                                    "use of moved/freed value `{}` (previously moved at line {})",
                                    name, moved_span.line
                                ),
                                expr.span,
                            )
                            .with_hint("borrow with `read` instead of `take` if you still need the binding"),
                        );
                    }
                }
            }
            ExprKind::Ownership { mode, expr: inner } => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(st) = vars.get_mut(name) {
                        if let Some(moved_span) = st.moved_at {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0301",
                                    format!(
                                        "use of moved value `{}` (previously moved via `take` at line {})",
                                        name, moved_span.line
                                    ),
                                    inner.span,
                                ),
                            );
                            return;
                        }
                        match mode {
                            OwnershipMode::Read => {}
                            OwnershipMode::Edit => {
                                if !st.mutable {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0304",
                                            format!(
                                                "cannot borrow immutable `let` binding `{}` with `edit`",
                                                name
                                            ),
                                            expr.span,
                                        )
                                        .with_hint(format!("declare `{}` with `var` to allow `edit`", name)),
                                    );
                                }
                            }
                            OwnershipMode::Take => {
                                if self.loop_outer_vars.iter().any(|outer| outer.contains(name)) {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0301",
                                            format!(
                                                "cannot move outer binding `{}` via `take` inside a loop",
                                                name
                                            ),
                                            expr.span,
                                        )
                                        .with_hint("borrow with `read` or `edit`, or move outside the loop"),
                                    );
                                }
                                st.moved_at = Some(expr.span);
                            }
                        }
                        return;
                    }
                }
                self.visit_expr(inner, vars);
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Member { target, member } = &callee.kind {
                    if matches!(&target.kind, ExprKind::Ident(cls) if cls == "Own")
                        && member == "free"
                        && args.len() == 1
                    {
                        if let Some(root) = extract_ownership_root_ident(&args[0].value) {
                            self.mark_freed_binding(&root, expr.span, vars);
                        } else {
                            self.visit_expr(&args[0].value, vars);
                        }
                        return;
                    }
                    if member == "free" && args.is_empty() {
                        if let Some(root) = extract_ownership_root_ident(target) {
                            self.mark_freed_binding(&root, expr.span, vars);
                        } else {
                            self.visit_expr(target, vars);
                        }
                        return;
                    }
                }
                self.visit_expr(callee, vars);

                let param_modes: Option<Vec<Option<OwnershipMode>>> = match &callee.kind {
                    ExprKind::Ident(fn_name) => self.func_param_modes.get(fn_name).cloned(),
                    ExprKind::Member { target, member } => {
                        if let ExprKind::Ident(type_or_var) = &target.kind {
                            self.method_param_modes
                                .get(&(type_or_var.clone(), member.clone()))
                                .cloned()
                        } else {
                            None
                        }
                    }
                    _ => None,
                };

                // Check conflicting `edit` / `read` / `take` borrows (both explicit and call-signature inferred)
                let mut read_borrowed: HashSet<String> = HashSet::new();
                let mut edit_borrowed: HashSet<String> = HashSet::new();
                for (idx, arg) in args.iter().enumerate() {
                    let sig_mode = param_modes.as_ref().and_then(|m| m.get(idx).copied()).flatten();
                    let (eff_mode, target_expr) = match &arg.value.kind {
                        ExprKind::Ownership { mode, expr: inner } => (Some(*mode), inner.as_ref()),
                        _ => (sig_mode, &arg.value),
                    };
                    if let (Some(mode), Some(name)) =
                        (eff_mode, extract_ownership_root_ident(target_expr))
                    {
                        match mode {
                            OwnershipMode::Read => {
                                if edit_borrowed.contains(&name) {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0302",
                                            format!(
                                                "cannot borrow `{}` as `read` while already borrowed as `edit` in the same call",
                                                name
                                            ),
                                            arg.value.span,
                                        ),
                                    );
                                }
                                read_borrowed.insert(name);
                            }
                            OwnershipMode::Edit => {
                                if edit_borrowed.contains(&name) || read_borrowed.contains(&name) {
                                    self.diags.push(
                                        Diagnostic::error(
                                            "E0303",
                                            format!(
                                                "cannot borrow `{}` as `edit` because it is already borrowed in the same call",
                                                name
                                            ),
                                            arg.value.span,
                                        )
                                        .with_hint("Mulk enforces exclusive `edit` aliasing (one writer, or many readers)"),
                                    );
                                }
                                edit_borrowed.insert(name.clone());
                                if !matches!(&arg.value.kind, ExprKind::Ownership { .. }) {
                                    if let Some(st) = vars.get(&name) {
                                        if let Some(moved_span) = st.moved_at {
                                            self.diags.push(Diagnostic::error(
                                                "E0301",
                                                format!(
                                                    "use of moved value `{}` (previously moved via `take` at line {})",
                                                    name, moved_span.line
                                                ),
                                                arg.value.span,
                                            ));
                                        } else if !st.mutable {
                                            self.diags.push(
                                                Diagnostic::error(
                                                    "E0304",
                                                    format!(
                                                        "cannot pass immutable `let`/`read` binding `{}` to `edit` parameter",
                                                        name
                                                    ),
                                                    arg.value.span,
                                                )
                                                .with_hint(format!(
                                                    "declare `{}` with `var` to pass as `edit`",
                                                    name
                                                )),
                                            );
                                        }
                                    }
                                }
                            }
                            OwnershipMode::Take => {
                                if !matches!(&arg.value.kind, ExprKind::Ownership { .. }) {
                                    if let Some(st) = vars.get_mut(&name) {
                                        if let Some(moved_span) = st.moved_at {
                                            self.diags.push(Diagnostic::error(
                                                "E0301",
                                                format!(
                                                    "use of moved value `{}` (previously moved via `take` at line {})",
                                                    name, moved_span.line
                                                ),
                                                arg.value.span,
                                            ));
                                        } else {
                                            if self
                                                .loop_outer_vars
                                                .iter()
                                                .any(|outer| outer.contains(&name))
                                            {
                                                self.diags.push(Diagnostic::error(
                                                    "E0301",
                                                    format!(
                                                        "cannot move outer binding `{}` into `take` parameter inside a loop",
                                                        name
                                                    ),
                                                    arg.value.span,
                                                ));
                                            }
                                            st.moved_at = Some(arg.value.span);
                                        }
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    self.visit_expr(&arg.value, vars);
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Secret(inner)
            | ExprKind::Paren(inner) => {
                self.visit_expr(inner, vars);
            }
            ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left, vars);
                self.visit_expr(right, vars);
            }
            ExprKind::Member { target, .. }
            | ExprKind::OptionalChain { target, .. } => {
                self.visit_expr(target, vars);
            }
            ExprKind::Index { target, index } => {
                self.visit_expr(target, vars);
                self.visit_expr(index, vars);
            }
            ExprKind::List(items) => {
                for it in items {
                    self.visit_expr(it, vars);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, val) in fields {
                    self.visit_expr(val, vars);
                }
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
                self.visit_expr(primary, vars);
                self.visit_expr(fallback, vars);
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.visit_expr(cond, vars);
                let mut tv = vars.clone();
                self.visit_expr(then_expr, &mut tv);
                let mut ev = vars.clone();
                self.visit_expr(else_expr, &mut ev);
                for (vname, st) in vars.iter_mut() {
                    if let Some(m) = tv.get(vname).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    } else if let Some(m) = ev.get(vname).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                    if tv.get(vname).is_some_and(|s| s.freed)
                        || ev.get(vname).is_some_and(|s| s.freed)
                    {
                        st.freed = true;
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.visit_expr(subject, vars);
                for arm in arms {
                    let mut arm_vars = vars.clone();
                    for b in &arm.bindings {
                        arm_vars.insert(b.clone(), VarState::new(false, String::new()));
                    }
                    self.visit_expr(&arm.body, &mut arm_vars);
                }
            }
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::LeadingDot(_) => {}
            ExprKind::Closure { params, body, .. } => {
                let mut closure_vars = vars.clone();
                for p in params {
                    closure_vars.insert(p.clone(), VarState::new(false, String::new()));
                }
                self.visit_block(body, &mut closure_vars);
            }
            ExprKind::Block(body) => {
                self.visit_block(body, vars);
            }
        }
    }
}

fn extract_ownership_root_ident(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(s) => Some(s.clone()),
        ExprKind::Member { target, .. }
        | ExprKind::Index { target, .. }
        | ExprKind::Paren(target)
        | ExprKind::Ownership { expr: target, .. } => extract_ownership_root_ident(target),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_stmt_rw_ch(
    stmt: &Stmt,
    outer: &std::collections::HashSet<String>,
    sync_vars: &std::collections::HashSet<String>,
    ch_vars: &std::collections::HashSet<String>,
    locals: &mut std::collections::HashSet<String>,
    reads: &mut std::collections::HashSet<String>,
    writes: &mut std::collections::HashSet<String>,
    ch_sends: &mut std::collections::HashSet<String>,
) {
    collect_stmt_rw(stmt, outer, sync_vars, locals, reads, writes);
    fn walk_stmt_ch(
        stmt: &Stmt,
        outer: &std::collections::HashSet<String>,
        ch_vars: &std::collections::HashSet<String>,
        locals: &mut std::collections::HashSet<String>,
        ch_sends: &mut std::collections::HashSet<String>,
    ) {
        fn walk_expr_ch(
            e: &Expr,
            outer: &std::collections::HashSet<String>,
            ch_vars: &std::collections::HashSet<String>,
            locals: &std::collections::HashSet<String>,
            ch_sends: &mut std::collections::HashSet<String>,
        ) {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Member { target, member } = &callee.kind {
                        if member == "send" {
                            if let Some(root) = extract_ownership_root_ident(target) {
                                if outer.contains(&root) && !locals.contains(&root) && ch_vars.contains(&root) {
                                    ch_sends.insert(root);
                                }
                            }
                        }
                    }
                    walk_expr_ch(callee, outer, ch_vars, locals, ch_sends);
                    for a in args {
                        walk_expr_ch(&a.value, outer, ch_vars, locals, ch_sends);
                    }
                }
                ExprKind::Unary { expr: i, .. } | ExprKind::Paren(i) | ExprKind::Ownership { expr: i, .. } | ExprKind::Secret(i) | ExprKind::Member { target: i, .. } | ExprKind::OptionalChain { target: i, .. } => walk_expr_ch(i, outer, ch_vars, locals, ch_sends),
                ExprKind::Binary { left, right, .. } | ExprKind::Index { target: left, index: right } | ExprKind::Latest { expr: left, fallback: right } | ExprKind::Coalesce { opt: left, fallback: right } | ExprKind::OrFail { expr: left, err: right } => {
                    walk_expr_ch(left, outer, ch_vars, locals, ch_sends);
                    walk_expr_ch(right, outer, ch_vars, locals, ch_sends);
                }
                ExprKind::IfExpr { cond, then_expr, else_expr } => {
                    walk_expr_ch(cond, outer, ch_vars, locals, ch_sends);
                    walk_expr_ch(then_expr, outer, ch_vars, locals, ch_sends);
                    walk_expr_ch(else_expr, outer, ch_vars, locals, ch_sends);
                }
                ExprKind::Match { subject, arms } => {
                    walk_expr_ch(subject, outer, ch_vars, locals, ch_sends);
                    for a in arms {
                        walk_expr_ch(&a.body, outer, ch_vars, locals, ch_sends);
                    }
                }
                ExprKind::Closure { body, .. } | ExprKind::Block(body) => {
                    let mut cl = locals.clone();
                    for s in &body.stmts {
                        walk_stmt_ch(s, outer, ch_vars, &mut cl, ch_sends);
                    }
                }
                _ => {}
            }
        }
        match stmt {
            Stmt::Let { name, value, .. } => {
                walk_expr_ch(value, outer, ch_vars, locals, ch_sends);
                locals.insert(name.clone());
            }
            Stmt::Send { value, target, .. } => {
                walk_expr_ch(value, outer, ch_vars, locals, ch_sends);
                if let Some(root) = extract_ownership_root_ident(target) {
                    if outer.contains(&root) && !locals.contains(&root) && ch_vars.contains(&root) {
                        ch_sends.insert(root);
                    }
                }
            }
            Stmt::Assign { target, value, .. } => {
                walk_expr_ch(target, outer, ch_vars, locals, ch_sends);
                walk_expr_ch(value, outer, ch_vars, locals, ch_sends);
            }
            Stmt::Return { value: Some(v), .. } | Stmt::Expr { expr: v, .. } => walk_expr_ch(v, outer, ch_vars, locals, ch_sends),
            Stmt::For { var, start, end, body, .. } => {
                walk_expr_ch(start, outer, ch_vars, locals, ch_sends);
                walk_expr_ch(end, outer, ch_vars, locals, ch_sends);
                let mut cl = locals.clone();
                cl.insert(var.clone());
                for s in &body.stmts {
                    walk_stmt_ch(s, outer, ch_vars, &mut cl, ch_sends);
                }
            }
            Stmt::ForEach { var, iter, body, .. } => {
                walk_expr_ch(iter, outer, ch_vars, locals, ch_sends);
                let mut cl = locals.clone();
                cl.insert(var.clone());
                for s in &body.stmts {
                    walk_stmt_ch(s, outer, ch_vars, &mut cl, ch_sends);
                }
            }
            Stmt::While { cond, body, .. } => {
                walk_expr_ch(cond, outer, ch_vars, locals, ch_sends);
                let mut cl = locals.clone();
                for s in &body.stmts {
                    walk_stmt_ch(s, outer, ch_vars, &mut cl, ch_sends);
                }
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                walk_expr_ch(cond, outer, ch_vars, locals, ch_sends);
                let mut tl = locals.clone();
                for s in &then_block.stmts { walk_stmt_ch(s, outer, ch_vars, &mut tl, ch_sends); }
                if let Some(eb) = else_block {
                    let mut el = locals.clone();
                    for s in &eb.stmts { walk_stmt_ch(s, outer, ch_vars, &mut el, ch_sends); }
                }
            }
            Stmt::IfLet { name, expr, then_block, else_block, .. } => {
                walk_expr_ch(expr, outer, ch_vars, locals, ch_sends);
                let mut tl = locals.clone();
                tl.insert(name.clone());
                for s in &then_block.stmts { walk_stmt_ch(s, outer, ch_vars, &mut tl, ch_sends); }
                if let Some(eb) = else_block {
                    let mut el = locals.clone();
                    for s in &eb.stmts { walk_stmt_ch(s, outer, ch_vars, &mut el, ch_sends); }
                }
            }
            Stmt::Structured { body, .. } | Stmt::Block(body) | Stmt::Cleanup { body, .. } => {
                let mut cl = locals.clone();
                for s in &body.stmts { walk_stmt_ch(s, outer, ch_vars, &mut cl, ch_sends); }
            }
            _ => {}
        }
    }
    let mut cl = locals.clone();
    walk_stmt_ch(stmt, outer, ch_vars, &mut cl, ch_sends);
}

fn collect_expr_rw(
    expr: &Expr,
    outer: &std::collections::HashSet<String>,
    sync_vars: &std::collections::HashSet<String>,
    locals: &std::collections::HashSet<String>,
    reads: &mut std::collections::HashSet<String>,
    writes: &mut std::collections::HashSet<String>,
) {
    match &expr.kind {
        ExprKind::Ident(s) => {
            if outer.contains(s) && !locals.contains(s) {
                reads.insert(s.clone());
            }
        }
        ExprKind::Ownership { mode, expr: inner } => {
            if *mode == OwnershipMode::Edit || *mode == OwnershipMode::Take {
                if let Some(root) = extract_ownership_root_ident(inner) {
                    if outer.contains(&root) && !locals.contains(&root) {
                        writes.insert(root);
                    }
                }
            }
            collect_expr_rw(inner, outer, sync_vars, locals, reads, writes);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Secret(inner)
        | ExprKind::Paren(inner)
        | ExprKind::Member { target: inner, .. }
        | ExprKind::OptionalChain { target: inner, .. } => {
            collect_expr_rw(inner, outer, sync_vars, locals, reads, writes);
        }
        ExprKind::Binary { left, right, .. }
        | ExprKind::Index { target: left, index: right }
        | ExprKind::Latest { expr: left, fallback: right }
        | ExprKind::Coalesce { opt: left, fallback: right }
        | ExprKind::OrFail { expr: left, err: right } => {
            collect_expr_rw(left, outer, sync_vars, locals, reads, writes);
            collect_expr_rw(right, outer, sync_vars, locals, reads, writes);
        }
        ExprKind::IfExpr {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_rw(cond, outer, sync_vars, locals, reads, writes);
            collect_expr_rw(then_expr, outer, sync_vars, locals, reads, writes);
            collect_expr_rw(else_expr, outer, sync_vars, locals, reads, writes);
        }
        ExprKind::Call { callee, args } => {
            if let ExprKind::Member { target, member } = &callee.kind {
                if matches!(&target.kind, ExprKind::Ident(cls) if cls == "Own")
                    && member == "free"
                    && args.len() == 1
                {
                    if let Some(root) = extract_ownership_root_ident(&args[0].value) {
                        if outer.contains(&root) && !locals.contains(&root) {
                            writes.insert(root);
                        }
                    }
                } else if is_mutating_container_method(member) {
                    if let Some(root) = extract_ownership_root_ident(target) {
                        if outer.contains(&root)
                            && !locals.contains(&root)
                            && !sync_vars.contains(&root)
                        {
                            writes.insert(root);
                        }
                    }
                }
            }
            collect_expr_rw(callee, outer, sync_vars, locals, reads, writes);
            for a in args {
                collect_expr_rw(&a.value, outer, sync_vars, locals, reads, writes);
            }
        }
        ExprKind::List(items) => {
            for it in items {
                collect_expr_rw(it, outer, sync_vars, locals, reads, writes);
            }
        }
        ExprKind::RecordLit { fields, .. } => {
            for (_, v) in fields {
                collect_expr_rw(v, outer, sync_vars, locals, reads, writes);
            }
        }
        ExprKind::Match { subject, arms } => {
            collect_expr_rw(subject, outer, sync_vars, locals, reads, writes);
            for arm in arms {
                let mut child_locals = locals.clone();
                for b in &arm.bindings {
                    child_locals.insert(b.clone());
                }
                collect_expr_rw(&arm.body, outer, sync_vars, &child_locals, reads, writes);
            }
        }
        ExprKind::Closure { params, body, .. } => {
            let mut child_locals = locals.clone();
            for p in params {
                child_locals.insert(p.clone());
            }
            collect_block_rw(body, outer, sync_vars, &mut child_locals, reads, writes);
        }
        ExprKind::Block(body) => {
            let mut child_locals = locals.clone();
            collect_block_rw(body, outer, sync_vars, &mut child_locals, reads, writes);
        }
        ExprKind::Int { .. } | ExprKind::Float { .. } | ExprKind::Bool(_) | ExprKind::String(_) | ExprKind::LeadingDot(_) => {}
    }
}

fn collect_block_rw(
    block: &Block,
    outer: &std::collections::HashSet<String>,
    sync_vars: &std::collections::HashSet<String>,
    locals: &mut std::collections::HashSet<String>,
    reads: &mut std::collections::HashSet<String>,
    writes: &mut std::collections::HashSet<String>,
) {
    for st in &block.stmts {
        collect_stmt_rw(st, outer, sync_vars, locals, reads, writes);
    }
}

fn collect_stmt_rw(
    stmt: &Stmt,
    outer: &std::collections::HashSet<String>,
    sync_vars: &std::collections::HashSet<String>,
    locals: &mut std::collections::HashSet<String>,
    reads: &mut std::collections::HashSet<String>,
    writes: &mut std::collections::HashSet<String>,
) {
    match stmt {
        Stmt::Let { name, value, .. } => {
            collect_expr_rw(value, outer, sync_vars, locals, reads, writes);
            locals.insert(name.clone());
        }
        Stmt::Assign { target, value, .. } => {
            collect_expr_rw(value, outer, sync_vars, locals, reads, writes);
            if let Some(root) = extract_ownership_root_ident(target) {
                if outer.contains(&root) && !locals.contains(&root) {
                    writes.insert(root);
                }
            }
        }
        Stmt::Send { value, target, .. } => {
            collect_expr_rw(value, outer, sync_vars, locals, reads, writes);
            collect_expr_rw(target, outer, sync_vars, locals, reads, writes);
        }
        Stmt::Return { value: Some(v), .. } => collect_expr_rw(v, outer, sync_vars, locals, reads, writes),
        Stmt::For { var, start, end, body, .. } => {
            collect_expr_rw(start, outer, sync_vars, locals, reads, writes);
            collect_expr_rw(end, outer, sync_vars, locals, reads, writes);
            let mut child_locals = locals.clone();
            child_locals.insert(var.clone());
            collect_block_rw(body, outer, sync_vars, &mut child_locals, reads, writes);
        }
        Stmt::ForEach { var, iter, body, .. } => {
            collect_expr_rw(iter, outer, sync_vars, locals, reads, writes);
            let mut child_locals = locals.clone();
            child_locals.insert(var.clone());
            collect_block_rw(body, outer, sync_vars, &mut child_locals, reads, writes);
        }
        Stmt::While { cond, body, .. } => {
            collect_expr_rw(cond, outer, sync_vars, locals, reads, writes);
            let mut child_locals = locals.clone();
            collect_block_rw(body, outer, sync_vars, &mut child_locals, reads, writes);
        }
        Stmt::If { cond, then_block, else_block, .. } => {
            collect_expr_rw(cond, outer, sync_vars, locals, reads, writes);
            let mut tl = locals.clone();
            collect_block_rw(then_block, outer, sync_vars, &mut tl, reads, writes);
            if let Some(eb) = else_block {
                let mut el = locals.clone();
                collect_block_rw(eb, outer, sync_vars, &mut el, reads, writes);
            }
        }
        Stmt::IfLet { name, expr, then_block, else_block, .. } => {
            collect_expr_rw(expr, outer, sync_vars, locals, reads, writes);
            let mut tl = locals.clone();
            tl.insert(name.clone());
            collect_block_rw(then_block, outer, sync_vars, &mut tl, reads, writes);
            if let Some(eb) = else_block {
                let mut el = locals.clone();
                collect_block_rw(eb, outer, sync_vars, &mut el, reads, writes);
            }
        }
        Stmt::Structured { deadline, body, .. } => {
            if let Some(d) = deadline {
                collect_expr_rw(d, outer, sync_vars, locals, reads, writes);
            }
            let mut cl = locals.clone();
            collect_block_rw(body, outer, sync_vars, &mut cl, reads, writes);
        }
        Stmt::Block(body) | Stmt::Cleanup { body, .. } => {
            let mut cl = locals.clone();
            collect_block_rw(body, outer, sync_vars, &mut cl, reads, writes);
        }
        Stmt::Expr { expr, .. } => collect_expr_rw(expr, outer, sync_vars, locals, reads, writes),
        Stmt::Return { value: None, .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
    }
}

/// Returns true when every control-flow path through `stmt` exits via `return`.
fn stmt_always_returns(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return { .. } => true,
        Stmt::If {
            then_block,
            else_block: Some(eb),
            ..
        }
        | Stmt::IfLet {
            then_block,
            else_block: Some(eb),
            ..
        } => block_always_returns(then_block) && block_always_returns(eb),
        Stmt::Block(b) => block_always_returns(b),
        _ => false,
    }
}

/// Returns true when every control-flow path through `block` exits via `return`.
fn block_always_returns(block: &Block) -> bool {
    block.stmts.iter().any(stmt_always_returns)
}

/// Returns true when `stmt` contains a `break` or `continue` targeting its enclosing loop.
fn stmt_has_loop_jump(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::If {
            then_block,
            else_block,
            ..
        }
        | Stmt::IfLet {
            then_block,
            else_block,
            ..
        } => {
            then_block.stmts.iter().any(stmt_has_loop_jump)
                || else_block
                    .as_ref()
                    .is_some_and(|eb| eb.stmts.iter().any(stmt_has_loop_jump))
        }
        Stmt::Block(b) => b.stmts.iter().any(stmt_has_loop_jump),
        _ => false,
    }
}

/// Returns true when every path through `stmt` exits the enclosing block (`return`, `break`, or `continue`).
fn stmt_always_diverges(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::If {
            then_block,
            else_block: Some(eb),
            ..
        }
        | Stmt::IfLet {
            then_block,
            else_block: Some(eb),
            ..
        } => block_always_diverges(then_block) && block_always_diverges(eb),
        Stmt::Block(b) => block_always_diverges(b),
        _ => false,
    }
}

/// Returns true when every path through `block` exits the block without falling through.
fn block_always_diverges(block: &Block) -> bool {
    block.stmts.iter().any(stmt_always_diverges)
}

/// Merges move/free/dangling state only from fallthrough branches of an `if`/`if let`.
fn merge_branch_var_states(
    vars: &mut HashMap<String, VarState>,
    then_vars: Option<&HashMap<String, VarState>>,
    else_vars: Option<&HashMap<String, VarState>>,
) {
    for (name, st) in vars.iter_mut() {
        for branch in [then_vars, else_vars].into_iter().flatten() {
            if let Some(bs) = branch.get(name) {
                if st.moved_at.is_none() {
                    if let Some(m) = bs.moved_at {
                        st.moved_at = Some(m);
                    }
                }
                if bs.freed {
                    st.freed = true;
                }
                if st.dangling.is_none() && bs.dangling.is_some() {
                    st.dangling = bs.dangling.clone();
                }
            }
        }
    }
}
