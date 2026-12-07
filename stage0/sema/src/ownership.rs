use std::collections::{HashMap, HashSet};

use mulk_ast::*;

#[derive(Debug, Clone)]
struct VarState {
    mutable: bool,
    moved_at: Option<Span>,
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
                        VarState {
                            mutable,
                            moved_at: None,
                        },
                    );
                }
                let mut checker = OwnershipChecker {
                    diags,
                    func_param_modes: &func_param_modes,
                    method_param_modes: &method_param_modes,
                    loop_outer_vars: Vec::new(),
                };
                checker.visit_block(&t.body, &mut vars);
            }
            Item::Func(f) => {
                let mut vars = HashMap::new();
                for p in &f.params {
                    let mutable = matches!(p.mode, Some(OwnershipMode::Edit | OwnershipMode::Take));
                    vars.insert(
                        p.name.clone(),
                        VarState {
                            mutable,
                            moved_at: None,
                        },
                    );
                }
                let mut checker = OwnershipChecker {
                    diags,
                    func_param_modes: &func_param_modes,
                    method_param_modes: &method_param_modes,
                    loop_outer_vars: Vec::new(),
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
                            VarState {
                                mutable,
                                moved_at: None,
                            },
                        );
                    }
                    let mut checker = OwnershipChecker {
                        diags,
                        func_param_modes: &func_param_modes,
                        method_param_modes: &method_param_modes,
                        loop_outer_vars: Vec::new(),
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
}

impl<'a> OwnershipChecker<'a> {
    fn visit_block(&mut self, block: &Block, vars: &mut HashMap<String, VarState>) {
        let mut scoped = vars.clone();
        for stmt in &block.stmts {
            self.visit_stmt(stmt, &mut scoped);
        }
        // Propagate moves back to outer bindings that existed before this block
        for (name, outer_state) in vars.iter_mut() {
            if let Some(inner_state) = scoped.get(name) {
                outer_state.moved_at = inner_state.moved_at;
            }
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, vars: &mut HashMap<String, VarState>) {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                value,
                ..
            } => {
                self.visit_expr(value, vars);
                vars.insert(
                    name.clone(),
                    VarState {
                        mutable: *mutable,
                        moved_at: None,
                    },
                );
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
                }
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
                loop_vars.insert(
                    var.clone(),
                    VarState {
                        mutable: false,
                        moved_at: None,
                    },
                );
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
                // Merge moves conservatively if moved in either branch
                for (name, st) in vars.iter_mut() {
                    if let Some(m) = then_vars.get(name).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    } else if let Some(m) = else_vars.get(name).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                }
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
                then_vars.insert(
                    name.clone(),
                    VarState {
                        mutable: false,
                        moved_at: None,
                    },
                );
                self.visit_block(then_block, &mut then_vars);
                let mut else_vars = vars.clone();
                if let Some(eb) = else_block {
                    self.visit_block(eb, &mut else_vars);
                }
                for (vname, st) in vars.iter_mut() {
                    if let Some(m) = then_vars.get(vname).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    } else if let Some(m) = else_vars.get(vname).and_then(|s| s.moved_at) {
                        st.moved_at = Some(m);
                    }
                }
            }
            Stmt::Structured {
                deadline, body, ..
            } => {
                if let Some(d) = deadline {
                    self.visit_expr(d, vars);
                }
                self.visit_block(body, vars);
            }
            Stmt::Block(b) => {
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
                    if let Some(moved_span) = st.moved_at {
                        self.diags.push(
                            Diagnostic::error(
                                "E0301",
                                format!(
                                    "use of moved value `{}` (previously moved via `take` at line {})",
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
            ExprKind::Match { subject, arms } => {
                self.visit_expr(subject, vars);
                for arm in arms {
                    let mut arm_vars = vars.clone();
                    for b in &arm.bindings {
                        arm_vars.insert(
                            b.clone(),
                            VarState {
                                mutable: false,
                                moved_at: None,
                            },
                        );
                    }
                    self.visit_expr(&arm.body, &mut arm_vars);
                }
            }
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::Bool(_)
            | ExprKind::String(_)
            | ExprKind::LeadingDot(_) => {}
            ExprKind::Closure { params, body } => {
                let mut closure_vars = vars.clone();
                for p in params {
                    closure_vars.insert(
                        p.clone(),
                        VarState {
                            mutable: false,
                            moved_at: None,
                        },
                    );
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
