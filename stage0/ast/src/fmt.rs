use crate::*;

#[derive(Debug, Clone)]
struct Comment {
    offset: usize,
    text: String,
}

/// Formats a parsed `Module` using canonical Mulk formatting rules while preserving comments.
pub fn format_module(source: &SourceFile, module: &Module) -> String {
    let comments = extract_comments(&source.src);
    let mut f = Formatter {
        comments,
        next_comment: 0,
        out: String::new(),
    };
    f.format(module);
    f.flush_remaining_comments(0);
    if !f.out.ends_with('\n') {
        f.out.push('\n');
    }
    f.out
}

fn extract_comments(src: &str) -> Vec<Comment> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut in_string = false;

    while i < bytes.len() {
        if in_string {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if bytes[i] == b'"' {
            in_string = true;
            i += 1;
            continue;
        }

        if src[i..].starts_with("//") {
            let start = i;
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(Comment {
                offset: start,
                text: src[start..i].trim_end().to_string(),
            });
            continue;
        }

        if src[i..].starts_with("/*") {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if src[i..].starts_with("/*") {
                    depth += 1;
                    i += 2;
                } else if src[i..].starts_with("*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(Comment {
                offset: start,
                text: src[start..i].to_string(),
            });
            continue;
        }

        i += 1;
    }
    out
}

struct Formatter {
    comments: Vec<Comment>,
    next_comment: usize,
    out: String,
}

impl Formatter {
    fn flush_comments_before(&mut self, offset: usize, indent_level: usize) {
        while self.next_comment < self.comments.len()
            && self.comments[self.next_comment].offset < offset
        {
            self.push_indent(indent_level);
            self.out.push_str(&self.comments[self.next_comment].text);
            self.out.push('\n');
            self.next_comment += 1;
        }
    }

    fn flush_remaining_comments(&mut self, indent_level: usize) {
        while self.next_comment < self.comments.len() {
            self.push_indent(indent_level);
            self.out.push_str(&self.comments[self.next_comment].text);
            self.out.push('\n');
            self.next_comment += 1;
        }
    }

    fn push_indent(&mut self, level: usize) {
        for _ in 0..level {
            self.out.push_str("    ");
        }
    }

    fn format(&mut self, module: &Module) {
        if let Some(m) = &module.path {
            self.flush_comments_before(m.span.offset, 0);
            self.out.push_str("module ");
            self.out.push_str(&m.path.join("."));
            self.out.push('\n');
        }

        if !module.imports.is_empty() {
            if module.path.is_some() {
                self.out.push('\n');
            }
            for imp in &module.imports {
                self.flush_comments_before(imp.span.offset, 0);
                if let Some(c_header) = &imp.c_header {
                    if let Some(ns) = imp.wcet_ns {
                        self.out.push_str(&format!("@wcet(ns: {}) ", ns));
                    }
                    self.out.push_str(&format!("import c \"{}\"\n", c_header));
                } else if imp.symbols.is_empty() {
                    self.out.push_str(&format!("import {}\n", imp.path.join(".")));
                } else {
                    self.out.push_str(&format!(
                        "import {}.{{{}}}\n",
                        imp.path.join("."),
                        imp.symbols.join(", ")
                    ));
                }
            }
        }

        for item in &module.items {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.format_item(item);
        }
    }

    fn format_item(&mut self, item: &Item) {
        match item {
            Item::Task(t) => {
                self.flush_comments_before(t.span.offset, 0);
                if t.system_admin {
                    self.out.push_str("@systemAdmin\n");
                }
                self.out.push_str(&format!("task {}\n", t.name));
                if let Some(every) = &t.every {
                    self.push_indent(1);
                    self.out.push_str("every: ");
                    self.format_expr(every);
                    self.out.push('\n');
                }
                if let Some(within) = &t.within {
                    self.push_indent(1);
                    self.out.push_str("within: ");
                    self.format_expr(within);
                    self.out.push('\n');
                }
                if let Some(mem) = &t.memory {
                    self.push_indent(1);
                    self.out.push_str(&format!("memory: {}\n", mem));
                }
                if let Some(allow) = &t.allow {
                    self.push_indent(1);
                    self.out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
                }
                for p in &t.params {
                    self.push_indent(1);
                    self.out.push_str(&format!("{}: ", p.name));
                    self.format_type_expr(&p.ty);
                    self.out.push('\n');
                }
                if let Some(ret) = &t.return_type {
                    self.push_indent(1);
                    self.out.push_str("-> ");
                    self.format_type_expr(ret);
                    if let Some(th) = &t.throws {
                        self.out.push_str(" or ");
                        self.format_type_expr(th);
                    }
                    self.out.push('\n');
                }
                for req in &t.requires {
                    self.push_indent(1);
                    self.out.push_str("requires: ");
                    self.format_expr(req);
                    self.out.push('\n');
                }
                for ens in &t.ensures {
                    self.push_indent(1);
                    self.out.push_str("ensures: ");
                    self.format_expr(ens);
                    self.out.push('\n');
                }
                self.format_block(&t.body, 0, true);
            }
            Item::Func(f) => {
                self.format_func_decl(f, 0);
            }
            Item::Record(r) => {
                self.flush_comments_before(r.span.offset, 0);
                for attr in &r.attributes {
                    self.out.push_str(attr);
                    self.out.push('\n');
                }
                if r.is_table {
                    self.out.push_str("table ");
                }
                self.out.push_str(&format!("record {}", r.name));
                if !r.type_params.is_empty() {
                    self.out.push_str(&format!("<{}>", r.type_params.join(", ")));
                }
                self.out.push_str(" {\n");
                if r.allow_unknown_fields {
                    self.push_indent(1);
                    self.out.push_str("allowUnknownFields\n");
                }
                for field in &r.fields {
                    self.flush_comments_before(field.span.offset, 1);
                    self.push_indent(1);
                    for ann in &field.annotations {
                        self.out.push_str(ann);
                        self.out.push(' ');
                    }
                    self.out.push_str(&format!("{}: ", field.name));
                    if field.is_secret {
                        self.out.push_str("secret ");
                    }
                    self.format_type_expr(&field.ty);
                    if let Some((lo, hi)) = &field.limit {
                        self.out.push_str(" limit ");
                        self.format_expr(lo);
                        self.out.push_str("..");
                        self.format_expr(hi);
                    }
                    if let Some(def) = &field.default_val {
                        self.out.push_str(" = ");
                        self.format_expr(def);
                    }
                    self.out.push('\n');
                }
                for ens in &r.ensures {
                    self.flush_comments_before(ens.span.offset, 1);
                    self.push_indent(1);
                    self.out.push_str("ensure ");
                    self.format_expr(&ens.cond);
                    if let Some(err) = &ens.error_msg {
                        self.out.push_str(&format!("\n        error: {:?}", err));
                    }
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
            Item::Enum(e) => {
                self.flush_comments_before(e.span.offset, 0);
                self.out.push_str(&format!("enum {}", e.name));
                if !e.type_params.is_empty() {
                    self.out.push_str(&format!("<{}>", e.type_params.join(", ")));
                }
                self.out.push_str(" {\n");
                for v in &e.variants {
                    self.flush_comments_before(v.span.offset, 1);
                    self.push_indent(1);
                    self.out.push_str(&v.name);
                    if !v.fields.is_empty() {
                        self.out.push('(');
                        for (i, ty) in v.fields.iter().enumerate() {
                            if i > 0 {
                                self.out.push_str(", ");
                            }
                            if let Some(Some(fname)) = v.field_names.get(i) {
                                self.out.push_str(fname);
                                self.out.push_str(": ");
                            }
                            self.format_type_expr(ty);
                        }
                        self.out.push(')');
                    }
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
            Item::Trait(tr) => {
                self.flush_comments_before(tr.span.offset, 0);
                self.out.push_str(&format!("trait {}", tr.name));
                if !tr.type_params.is_empty() {
                    self.out.push_str(&format!("<{}>", tr.type_params.join(", ")));
                }
                self.out.push_str(" {\n");
                for m in &tr.methods {
                    self.push_indent(1);
                    self.out.push_str(&format!("func {}", m.name));
                    if !m.type_params.is_empty() {
                        self.out.push_str(&format!("<{}>", m.type_params.join(", ")));
                    }
                    self.out.push('(');
                    self.format_params(&m.params);
                    self.out.push(')');
                    if let Some(ret) = &m.return_type {
                        self.out.push_str(" -> ");
                        self.format_type_expr(ret);
                    }
                    if let Some(th) = &m.throws {
                        self.out.push_str(" throws(");
                        self.format_type_expr(th);
                        self.out.push(')');
                    }
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
            Item::Impl(im) => {
                self.flush_comments_before(im.span.offset, 0);
                self.out.push_str("impl");
                if !im.type_params.is_empty() {
                    self.out.push_str(&format!("<{}>", im.type_params.join(", ")));
                }
                self.out.push(' ');
                if let Some(tr) = &im.trait_name {
                    self.out.push_str(&format!("{} for ", tr));
                }
                self.format_type_expr(&im.target);
                self.out.push_str(" {\n");
                for (i, m) in im.methods.iter().enumerate() {
                    if i > 0 {
                        self.out.push('\n');
                    }
                    self.format_func_decl(m, 1);
                }
                self.out.push_str("}\n");
            }
            Item::Test(t) => {
                self.flush_comments_before(t.span.offset, 0);
                self.out.push_str(&format!("test {:?}\n", t.name));
                if let Some(allow) = &t.allow {
                    self.push_indent(1);
                    self.out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
                }
                self.out.push_str("{\n");
                for stmt in &t.body.stmts {
                    self.format_stmt(stmt, 1);
                }
                self.out.push_str("}\n");
            }
            Item::Route(r) => {
                self.flush_comments_before(r.span.offset, 0);
                if r.idempotent {
                    self.out.push_str("@idempotent\n");
                }
                if let Some(rec) = &r.receipt {
                    self.out.push_str(&format!("@receipt({})\n", rec));
                }
                if r.durable {
                    self.out.push_str("durable endpoint ");
                } else {
                    self.out.push_str("route ");
                }
                self.out.push_str(&format!("{} {:?}\n", r.method, r.path));
                if !r.expose.is_empty() {
                    self.push_indent(1);
                    self.out.push_str(&format!("expose: [{}]\n", r.expose.join(", ")));
                }
                if let Some(cr) = &r.crypto {
                    self.push_indent(1);
                    self.out.push_str(&format!("crypto: {}\n", cr));
                }
                if let Some(allow) = &r.allow {
                    self.push_indent(1);
                    self.out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
                }
                if let Some(w) = &r.within {
                    self.push_indent(1);
                    self.out.push_str("within: ");
                    self.format_expr(w);
                    self.out.push('\n');
                }
                if let Some(ty) = &r.body_ty {
                    self.push_indent(1);
                    self.out.push_str("body: ");
                    self.format_type_expr(ty);
                    self.out.push('\n');
                }
                if let Some(ret) = &r.return_type {
                    self.push_indent(1);
                    self.out.push_str("-> ");
                    self.format_type_expr(ret);
                    self.out.push('\n');
                }
                self.out.push_str("{\n");
                for stmt in &r.body.stmts {
                    self.format_stmt(stmt, 1);
                }
                self.out.push_str("}\n");
            }
        }
    }

    fn format_params(&mut self, params: &[Param]) {
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            if let Some(mode) = p.mode {
                self.out.push_str(match mode {
                    OwnershipMode::Read => "read ",
                    OwnershipMode::Edit => "edit ",
                    OwnershipMode::Take => "take ",
                });
            }
            if p.is_secret {
                self.out.push_str("secret ");
            }
            self.out.push_str(&format!("{}: ", p.name));
            self.format_type_expr(&p.ty);
        }
    }

    fn format_func_decl(&mut self, f: &FuncDecl, base_level: usize) {
        self.flush_comments_before(f.span.offset, base_level);
        if f.abi_stable {
            self.push_indent(base_level);
            self.out.push_str("@abi(stable)\n");
        }
        if f.system_admin {
            self.push_indent(base_level);
            self.out.push_str("@systemAdmin\n");
        }
        if f.declassifies {
            self.push_indent(base_level);
            self.out.push_str("@declassifies\n");
        }
        self.push_indent(base_level);
        self.out.push_str(&format!("func {}", f.name));
        if !f.type_params.is_empty() {
            self.out.push_str(&format!("<{}>", f.type_params.join(", ")));
        }
        self.out.push('(');
        self.format_params(&f.params);
        self.out.push(')');
        if let Some(ret) = &f.return_type {
            self.out.push_str(" -> ");
            self.format_type_expr(ret);
        }
        if let Some(th) = &f.throws {
            self.out.push_str(" throws(");
            self.format_type_expr(th);
            self.out.push(')');
        }
        if !f.trait_bounds.is_empty() {
            self.out.push_str(" where ");
            for (i, (tp, tr)) in f.trait_bounds.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.out.push_str(&format!("{}: {}", tp, tr));
            }
        }
        let has_headers = f.memory.is_some()
            || f.allow.is_some()
            || !f.requires.is_empty()
            || !f.ensures.is_empty();
        if has_headers {
            self.out.push('\n');
            if let Some(mem) = &f.memory {
                self.push_indent(base_level + 1);
                self.out.push_str(&format!("memory: {}\n", mem));
            }
            if let Some(allow) = &f.allow {
                self.push_indent(base_level + 1);
                self.out.push_str(&format!("allow: [{}]\n", allow.join(", ")));
            }
            for req in &f.requires {
                self.push_indent(base_level + 1);
                self.out.push_str("requires: ");
                self.format_expr(req);
                self.out.push('\n');
            }
            for ens in &f.ensures {
                self.push_indent(base_level + 1);
                self.out.push_str("ensures: ");
                self.format_expr(ens);
                self.out.push('\n');
            }
            self.format_block(&f.body, base_level, true);
        } else {
            self.out.push(' ');
            self.format_block(&f.body, base_level, false);
        }
    }

    fn format_type_expr(&mut self, ty: &TypeExpr) {
        if ty.name == "StructRecord" {
            self.out.push_str("{ ");
            for (i, g) in ty.generics.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                if let TypeArg::Type(field_entry) = g {
                    self.out.push_str(&format!("{}: ", field_entry.name));
                    if let Some(TypeArg::Type(inner_ty)) = field_entry.generics.first() {
                        self.format_type_expr(inner_ty);
                    }
                }
            }
            self.out.push_str(" }");
            if ty.optional {
                self.out.push('?');
            }
            return;
        }
        if ty.name == "Array" && ty.generics.len() == 2 {
            self.out.push('[');
            if let TypeArg::Type(elem) = &ty.generics[0] {
                self.format_type_expr(elem);
            }
            self.out.push_str("; ");
            if let TypeArg::Dim(dim) = &ty.generics[1] {
                self.format_dim_arg(dim);
            }
            self.out.push(']');
            if ty.optional {
                self.out.push('?');
            }
            return;
        }
        if ty.name == "Fn" && !ty.generics.is_empty() {
            self.out.push_str("fn(");
            let n_params = ty.generics.len() - 1;
            for (i, g) in ty.generics[..n_params].iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                if let TypeArg::Type(t) = g {
                    self.format_type_expr(t);
                }
            }
            self.out.push(')');
            if let Some(TypeArg::Type(ret)) = ty.generics.last() {
                if ret.name != "void" {
                    self.out.push_str(" -> ");
                    self.format_type_expr(ret);
                }
            }
            if ty.optional {
                self.out.push('?');
            }
            return;
        }
        self.out.push_str(&ty.name);
        if !ty.generics.is_empty() {
            self.out.push('<');
            for (i, g) in ty.generics.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                match g {
                    TypeArg::Type(t) => self.format_type_expr(t),
                    TypeArg::Dim(d) => self.format_dim_arg(d),
                    TypeArg::Shape(dims) => {
                        self.out.push('[');
                        for (j, d) in dims.iter().enumerate() {
                            if j > 0 {
                                self.out.push_str(", ");
                            }
                            self.format_dim_arg(d);
                        }
                        self.out.push(']');
                    }
                }
            }
            self.out.push('>');
        }
        if ty.optional {
            self.out.push('?');
        }
    }

    fn format_dim_arg(&mut self, d: &DimArg) {
        match d {
            DimArg::Const(n) => self.out.push_str(&n.to_string()),
            DimArg::Named(s) => self.out.push_str(s),
        }
    }

    fn format_block(&mut self, block: &Block, level: usize, leading_brace_on_new_line: bool) {
        if leading_brace_on_new_line {
            self.push_indent(level);
        }
        self.out.push_str("{\n");
        for stmt in &block.stmts {
            self.format_stmt(stmt, level + 1);
        }
        self.flush_comments_before(block.span.offset + block.span.len, level + 1);
        self.push_indent(level);
        self.out.push_str("}\n");
    }

    fn format_stmt(&mut self, stmt: &Stmt, level: usize) {
        let offset = match stmt {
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
            | Stmt::Expr { span, .. } => span.offset,
            Stmt::Block(b) => b.span.offset,
        };
        self.flush_comments_before(offset, level);
        self.push_indent(level);

        match stmt {
            Stmt::Let {
                mutable,
                is_secret,
                name,
                ty,
                value,
                ..
            } => {
                self.out.push_str(if *mutable { "var " } else { "let " });
                if *is_secret {
                    self.out.push_str("secret ");
                }
                self.out.push_str(name);
                if let Some(t) = ty {
                    self.out.push_str(": ");
                    self.format_type_expr(t);
                }
                self.out.push_str(" = ");
                self.format_expr(value);
                self.out.push('\n');
            }
            Stmt::Assign { target, value, .. } => {
                self.format_expr(target);
                self.out.push_str(" = ");
                self.format_expr(value);
                self.out.push('\n');
            }
            Stmt::Send { value, target, .. } => {
                self.out.push_str("send ");
                self.format_expr(value);
                self.out.push_str(" to ");
                self.format_expr(target);
                self.out.push('\n');
            }
            Stmt::Return { value, .. } => {
                self.out.push_str("return");
                if let Some(v) = value {
                    self.out.push(' ');
                    self.format_expr(v);
                }
                self.out.push('\n');
            }
            Stmt::For {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                self.out.push_str(&format!("for {} in ", var));
                self.format_expr(start);
                self.out.push_str(if *inclusive { "..=" } else { "..<" });
                self.format_expr(end);
                self.out.push(' ');
                self.format_block(body, level, false);
            }
            Stmt::ForEach { var, iter, body, .. } => {
                self.out.push_str(&format!("for {} in ", var));
                self.format_expr(iter);
                self.out.push(' ');
                self.format_block(body, level, false);
            }
            Stmt::While { cond, body, .. } => {
                self.out.push_str("while ");
                self.format_expr(cond);
                self.out.push(' ');
                self.format_block(body, level, false);
            }
            Stmt::Break { .. } => {
                self.out.push_str("break\n");
            }
            Stmt::Continue { .. } => {
                self.out.push_str("continue\n");
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.out.push_str("if ");
                self.format_expr(cond);
                self.out.push(' ');
                self.push_brace_block(then_block, level);
                if let Some(eb) = else_block {
                    self.out.push_str(" else ");
                    self.format_block(eb, level, false);
                } else {
                    self.out.push('\n');
                }
            }
            Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                ..
            } => {
                self.out.push_str(&format!("if let {} = ", name));
                self.format_expr(expr);
                self.out.push(' ');
                self.push_brace_block(then_block, level);
                if let Some(eb) = else_block {
                    self.out.push_str(" else ");
                    self.format_block(eb, level, false);
                } else {
                    self.out.push('\n');
                }
            }
            Stmt::Structured {
                kind,
                deadline,
                body,
                ..
            } => {
                let kw = match kind {
                    ConcurrencyKind::Parallel => "parallel",
                    ConcurrencyKind::Race => "race",
                    ConcurrencyKind::Within => "within",
                    ConcurrencyKind::Supervise => "supervise",
                };
                self.out.push_str(kw);
                if let Some(d) = deadline {
                    self.out.push_str(": ");
                    self.format_expr(d);
                }
                self.out.push(' ');
                self.format_block(body, level, false);
            }
            Stmt::Cleanup { kind, body, .. } => {
                self.out.push_str(match kind {
                    CleanupKind::Always => "always ",
                    CleanupKind::OnFail => "onFail ",
                });
                self.format_block(body, level, false);
            }
            Stmt::Block(b) => {
                self.format_block(b, level, false);
            }
            Stmt::Expr { expr, .. } => {
                self.format_expr(expr);
                self.out.push('\n');
            }
        }
    }

    fn push_brace_block(&mut self, block: &Block, level: usize) {
        self.out.push_str("{\n");
        for stmt in &block.stmts {
            self.format_stmt(stmt, level + 1);
        }
        self.flush_comments_before(block.span.offset + block.span.len, level + 1);
        self.push_indent(level);
        self.out.push('}');
    }

    fn format_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Ident(s) => self.out.push_str(s),
            ExprKind::Int { raw, unit } | ExprKind::Float { raw, unit } => {
                self.out.push_str(raw);
                if let Some(u) = unit {
                    self.out.push('.');
                    self.out.push_str(u);
                }
            }
            ExprKind::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            ExprKind::String(s) => self.out.push_str(&format!("{:?}", s)),
            ExprKind::List(items) => {
                self.out.push('[');
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    self.format_expr(it);
                }
                self.out.push(']');
            }
            ExprKind::RecordLit { name, fields } => {
                self.out.push_str(name);
                self.out.push_str(" { ");
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    self.out.push_str(k);
                    self.out.push_str(": ");
                    self.format_expr(v);
                }
                self.out.push_str(" }");
            }
            ExprKind::Unary { op, expr } => {
                self.out.push_str(match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                });
                self.format_expr(expr);
            }
            ExprKind::Binary { op, left, right } => {
                self.format_expr(left);
                self.out.push_str(&format!(" {} ", op));
                self.format_expr(right);
            }
            ExprKind::Member { target, member } => {
                self.format_expr(target);
                self.out.push('.');
                self.out.push_str(member);
            }
            ExprKind::OptionalChain { target, member } => {
                self.format_expr(target);
                self.out.push_str("?.");
                self.out.push_str(member);
            }
            ExprKind::OrFail { expr, err } => {
                self.format_expr(expr);
                self.out.push_str(" or fail ");
                self.format_expr(err);
            }
            ExprKind::Index { target, index } => {
                self.format_expr(target);
                self.out.push('[');
                self.format_expr(index);
                self.out.push(']');
            }
            ExprKind::Call { callee, args } => {
                self.format_expr(callee);
                self.out.push('(');
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    if let Some(lbl) = &arg.label {
                        self.out.push_str(lbl);
                        self.out.push_str(": ");
                    }
                    self.format_expr(&arg.value);
                }
                self.out.push(')');
            }
            ExprKind::Ownership { mode, expr } => {
                self.out.push_str(match mode {
                    OwnershipMode::Read => "read ",
                    OwnershipMode::Edit => "edit ",
                    OwnershipMode::Take => "take ",
                });
                self.format_expr(expr);
            }
            ExprKind::Secret(inner) => {
                self.out.push_str("secret ");
                self.format_expr(inner);
            }
            ExprKind::Latest { expr, fallback } => {
                self.out.push_str("latest ");
                self.format_expr(expr);
                self.out.push_str(" or ");
                self.format_expr(fallback);
            }
            ExprKind::Coalesce { opt, fallback } => {
                self.format_expr(opt);
                self.out.push_str(" ?? ");
                self.format_expr(fallback);
            }
            ExprKind::Match { subject, arms } => {
                self.out.push_str("match ");
                self.format_expr(subject);
                self.out.push_str(" { ");
                for (i, arm) in arms.iter().enumerate() {
                    if i > 0 && !matches!(arms[i - 1].body.kind, ExprKind::Block(_)) {
                        self.out.push_str(", ");
                    } else if i > 0 {
                        self.out.push(' ');
                    }
                    if arm.bindings.is_empty() {
                        self.out.push_str(&format!("{} => ", arm.pattern));
                    } else {
                        self.out
                            .push_str(&format!("{}({}) => ", arm.pattern, arm.bindings.join(", ")));
                    }
                    self.format_expr(&arm.body);
                }
                self.out.push_str(" }");
            }
            ExprKind::IfExpr {
                cond,
                then_expr,
                else_expr,
            } => {
                self.out.push_str("if ");
                self.format_expr(cond);
                self.out.push_str(" { ");
                self.format_expr(then_expr);
                self.out.push_str(" } else ");
                if matches!(else_expr.kind, ExprKind::IfExpr { .. }) {
                    self.format_expr(else_expr);
                } else {
                    self.out.push_str("{ ");
                    self.format_expr(else_expr);
                    self.out.push_str(" }");
                }
            }
            ExprKind::LeadingDot(name) => {
                self.out.push('.');
                self.out.push_str(name);
            }
            ExprKind::Closure {
                params,
                param_types,
                return_type,
                is_fn_syntax,
                body,
            } => {
                if *is_fn_syntax {
                    self.out.push_str("fn(");
                    for (i, p) in params.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        self.out.push_str(p);
                        if let Some(Some(pty)) = param_types.get(i) {
                            self.out.push_str(": ");
                            self.format_type_expr(pty);
                        }
                    }
                    self.out.push(')');
                    if let Some(ret) = return_type {
                        self.out.push_str(" -> ");
                        self.format_type_expr(ret);
                    }
                    if body.stmts.len() == 1 {
                        if let Stmt::Expr { expr, .. } = &body.stmts[0] {
                            self.out.push_str(" => ");
                            self.format_expr(expr);
                            return;
                        }
                    }
                    self.out.push(' ');
                    self.push_brace_block(body, 1);
                    return;
                }
                self.out.push('{');
                if !params.is_empty() {
                    self.out.push(' ');
                    self.out.push_str(&params.join(", "));
                    self.out.push_str(" in");
                }
                if body.stmts.len() == 1 {
                    if let Stmt::Expr { expr, .. } = &body.stmts[0] {
                        self.out.push(' ');
                        self.format_expr(expr);
                        self.out.push_str(" }");
                        return;
                    }
                }
                self.out.push('\n');
                for stmt in &body.stmts {
                    self.format_stmt(stmt, 2);
                }
                self.out.push_str("    }");
            }
            ExprKind::Block(body) => {
                self.out.push_str("{\n");
                for stmt in &body.stmts {
                    self.format_stmt(stmt, 2);
                }
                self.out.push_str("    }");
            }
            ExprKind::Paren(inner) => {
                self.out.push('(');
                self.format_expr(inner);
                self.out.push(')');
            }
        }
    }
}
