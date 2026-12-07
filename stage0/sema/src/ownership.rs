use std::collections::{HashMap, HashSet};

use mulk_ast::*;

#[derive(Debug, Clone)]
struct VarState {
    mutable: bool,
    moved_at: Option<Span>,
}

pub fn check_ownership(module: &Module, diags: &mut Vec<Diagnostic>) {
    for item in &module.items {
        match item {
            Item::Task(t) => {
                let mut vars = HashMap::new();
                let mut checker = OwnershipChecker { diags };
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
                let mut checker = OwnershipChecker { diags };
                checker.visit_block(&f.body, &mut vars);
            }
            Item::Impl(im) => {
                for f in &im.methods {
                    let mut vars = HashMap::new();
                    for p in &f.params {
                        let mutable = p.mode == Some(OwnershipMode::Edit);
                        vars.insert(
                            p.name.clone(),
                            VarState {
                                mutable,
                                moved_at: None,
                            },
                        );
                    }
                    let mut checker = OwnershipChecker { diags };
                    checker.visit_block(&f.body, &mut vars);
                }
            }
            Item::Record(_) | Item::Enum(_) | Item::Trait(_) | Item::Test(_) => {}
            Item::Route(rt) => {
                let mut vars = HashMap::new();
                let mut checker = OwnershipChecker { diags };
                checker.visit_block(&rt.body, &mut vars);
            }
        }
    }
}

struct OwnershipChecker<'a> {
    diags: &'a mut Vec<Diagnostic>,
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
                if let ExprKind::Ident(name) = &target.kind {
                    if let Some(state) = vars.get_mut(name) {
                        if !state.mutable {
                            self.diags.push(
                                Diagnostic::error(
                                    "E0304",
                                    format!("cannot reassign immutable `let` binding `{}`", name),
                                    target.span,
                                )
                                .with_hint(format!("declare `{}` with `var` if mutation is intended", name)),
                            );
                        } else {
                            state.moved_at = None;
                        }
                    }
                } else {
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
                let mut loop_vars = vars.clone();
                loop_vars.insert(
                    var.clone(),
                    VarState {
                        mutable: false,
                        moved_at: None,
                    },
                );
                self.visit_block(body, &mut loop_vars);
            }
            Stmt::While { cond, body, .. } => {
                self.visit_expr(cond, vars);
                let mut loop_vars = vars.clone();
                self.visit_block(body, &mut loop_vars);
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

                // Check conflicting `edit` / `read` / `take` borrows in the same call expression
                let mut read_borrowed: HashSet<String> = HashSet::new();
                let mut edit_borrowed: HashSet<String> = HashSet::new();
                for arg in args {
                    if let ExprKind::Ownership { mode, expr: inner } = &arg.value.kind {
                        if let ExprKind::Ident(name) = &inner.kind {
                            match mode {
                                OwnershipMode::Read => {
                                    if edit_borrowed.contains(name) {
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
                                    read_borrowed.insert(name.clone());
                                }
                                OwnershipMode::Edit => {
                                    if edit_borrowed.contains(name) || read_borrowed.contains(name) {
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
                                }
                                OwnershipMode::Take => {}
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
                    self.visit_expr(&arm.body, vars);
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
        }
    }
}
