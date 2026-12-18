use mulk_ast::*;
use mulk_lexer::{Keyword, Token, TokenKind};

pub struct ParseResult {
    pub module: Module,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse_tokens(tokens: &[Token]) -> ParseResult {
    let mut parser = Parser::new(tokens);
    let module = parser.parse_module();
    ParseResult {
        module,
        diagnostics: parser.diagnostics,
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    in_latest_primary: bool,
    no_trailing_closure: bool,
    in_match_arm_expr: bool,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            pos: 0,
            in_latest_primary: false,
            no_trailing_closure: false,
            in_match_arm_expr: false,
            diagnostics: Vec::new(),
        }
    }

    fn is_dot_match_arm_ahead(&self) -> bool {
        if !self.check(&TokenKind::Dot) {
            return false;
        }
        let Some(name_tok) = self.peek_next() else {
            return false;
        };
        if !matches!(name_tok.kind, TokenKind::Ident(_) | TokenKind::Keyword(_)) {
            return false;
        }
        let Some(after_name) = self.peek_n(2) else {
            return false;
        };
        if after_name.kind == TokenKind::FatArrow {
            return true;
        }
        if after_name.kind == TokenKind::LParen {
            let mut off = 3usize;
            let mut depth = 1usize;
            while let Some(t) = self.peek_n(off) {
                match t.kind {
                    TokenKind::LParen => depth += 1,
                    TokenKind::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            return self
                                .peek_n(off + 1)
                                .is_some_and(|nx| nx.kind == TokenKind::FatArrow);
                        }
                    }
                    TokenKind::Eof | TokenKind::LBrace | TokenKind::RBrace => return false,
                    _ => {}
                }
                off += 1;
            }
        }
        false
    }

    fn parse_header_expr(&mut self) -> Option<Expr> {
        let prev = self.no_trailing_closure;
        self.no_trailing_closure = true;
        let res = self.parse_expr();
        self.no_trailing_closure = prev;
        res
    }

    fn current(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("tokens must end with Eof"))
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn peek_n(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn is_eof(&self) -> bool {
        self.current().kind == TokenKind::Eof
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if !self.is_eof() {
            self.pos += 1;
        }
        &self.tokens[idx.min(self.tokens.len().saturating_sub(1))]
    }

    fn check(&self, kind: &TokenKind) -> bool {
        &self.current().kind == kind
    }

    fn check_kw(&self, kw: Keyword) -> bool {
        self.current().kind == TokenKind::Keyword(kw)
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: Keyword) -> bool {
        if self.check_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, msg: &str) -> Option<Span> {
        if self.check(kind) {
            Some(self.advance().span)
        } else {
            let tok = self.current();
            self.diagnostics.push(Diagnostic::error(
                "E0201",
                format!("{}, found `{}`", msg, tok_desc(tok)),
                tok.span,
            ));
            None
        }
    }

    fn expect_ident(&mut self, msg: &str) -> Option<(String, Span)> {
        match &self.current().kind {
            TokenKind::Ident(name) => {
                let name = name.clone();
                let span = self.advance().span;
                Some((name, span))
            }
            _ => {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0202",
                    format!("{}, found `{}`", msg, tok_desc(tok)),
                    tok.span,
                ));
                None
            }
        }
    }

    /// Accepts an identifier or any keyword as a member/label name (e.g. `and:`, `limit`, `allow`).
    fn eat_name_or_kw(&mut self) -> Option<(String, Span)> {
        match &self.current().kind {
            TokenKind::Ident(s) => {
                let s = s.clone();
                let span = self.advance().span;
                Some((s, span))
            }
            TokenKind::Keyword(kw) => {
                let s = kw.as_str().to_string();
                let span = self.advance().span;
                Some((s, span))
            }
            _ => None,
        }
    }

    fn synchronize_top_level(&mut self) {
        while !self.is_eof() {
            if matches!(
                &self.current().kind,
                TokenKind::Keyword(Keyword::Module)
                    | TokenKind::Keyword(Keyword::Import)
                    | TokenKind::Keyword(Keyword::Task)
                    | TokenKind::Keyword(Keyword::Func)
                    | TokenKind::Keyword(Keyword::Record)
                    | TokenKind::Keyword(Keyword::Enum)
            ) || self.check(&TokenKind::At)
              || matches!(&self.current().kind, TokenKind::Ident(s) if matches!(s.as_str(), "trait" | "impl" | "test" | "table" | "route" | "endpoint" | "durable"))
            {
                break;
            }
            self.advance();
        }
    }

    fn synchronize_stmt(&mut self) {
        while !self.is_eof() {
            if self.check(&TokenKind::RBrace) {
                break;
            }
            if self.eat(&TokenKind::Semicolon) {
                break;
            }
            if matches!(
                self.current().kind,
                TokenKind::Keyword(Keyword::Let)
                    | TokenKind::Keyword(Keyword::Var)
                    | TokenKind::Keyword(Keyword::Send)
                    | TokenKind::Keyword(Keyword::Return)
                    | TokenKind::Keyword(Keyword::For)
                    | TokenKind::Keyword(Keyword::If)
                    | TokenKind::Keyword(Keyword::Task)
                    | TokenKind::Keyword(Keyword::Func)
            ) || matches!(&self.current().kind, TokenKind::Ident(s) if s == "while" || s == "break" || s == "continue") {
                break;
            }
            self.advance();
        }
    }

    fn parse_module(&mut self) -> Module {
        let start = self.current().span;
        let path = if self.check_kw(Keyword::Module) {
            self.parse_module_decl()
        } else {
            None
        };

        let mut imports = Vec::new();
        while self.check_kw(Keyword::Import)
            || (self.check(&TokenKind::At) && self.peek_attr_before_import())
        {
            let wcet_ns = if self.check(&TokenKind::At) {
                self.parse_import_wcet_attr()
            } else {
                None
            };
            if self.check_kw(Keyword::Import) {
                if let Some(mut imp) = self.parse_import_decl() {
                    imp.wcet_ns = wcet_ns;
                    imports.push(imp);
                } else {
                    self.synchronize_top_level();
                }
            } else {
                self.synchronize_top_level();
            }
        }

        let mut items = Vec::new();
        while !self.is_eof() {
            let before = self.pos;
            match self.current().kind {
                TokenKind::Keyword(Keyword::Task) => {
                    if let Some(t) = self.parse_task_decl() {
                        items.push(Item::Task(t));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::At => {
                    if let Some(item) = self.parse_annotated_item() {
                        items.push(item);
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Keyword(Keyword::Func) => {
                    if let Some(f) = self.parse_func_decl() {
                        items.push(Item::Func(f));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Ident(ref s) if s == "table" => {
                    if matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::Keyword(Keyword::Record))) {
                        self.advance();
                        if let Some(mut r) = self.parse_record_decl() {
                            r.is_table = true;
                            items.push(Item::Record(r));
                        } else {
                            self.synchronize_top_level();
                        }
                    } else {
                        let tok = self.current().clone();
                        self.diagnostics.push(Diagnostic::error(
                            "E0200",
                            format!("expected `record` after `table`, found `{}`", tok_desc(&tok)),
                            tok.span,
                        ));
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Ident(ref s) if matches!(s.as_str(), "route" | "endpoint" | "durable") => {
                    if let Some(rt) = self.parse_route_decl(false, None) {
                        items.push(Item::Route(rt));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Keyword(Keyword::Record) => {
                    if let Some(r) = self.parse_record_decl() {
                        items.push(Item::Record(r));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Keyword(Keyword::Enum) => {
                    if let Some(e) = self.parse_enum_decl() {
                        items.push(Item::Enum(e));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Keyword(Keyword::Import) => {
                    if let Some(imp) = self.parse_import_decl() {
                        imports.push(imp);
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Ident(ref s) if s == "trait" => {
                    if let Some(tr) = self.parse_trait_decl() {
                        items.push(Item::Trait(tr));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Ident(ref s) if s == "impl" => {
                    if let Some(im) = self.parse_impl_decl() {
                        items.push(Item::Impl(im));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                TokenKind::Ident(ref s) if s == "test" => {
                    if let Some(td) = self.parse_test_decl() {
                        items.push(Item::Test(td));
                    } else {
                        self.synchronize_top_level();
                    }
                }
                _ => {
                    let tok = self.current();
                    self.diagnostics.push(
                        Diagnostic::error(
                            "E0200",
                            format!("expected top-level declaration (`task`, `func`, `record`, `enum`), found `{}`", tok_desc(tok)),
                            tok.span,
                        )
                        .with_hint("top-level code in Mulk must live inside a `task` or `func`"),
                    );
                    self.advance();
                    self.synchronize_top_level();
                }
            }
            if self.pos == before && !self.is_eof() {
                self.advance();
            }
        }

        let end = self.current().span;
        Module {
            path,
            imports,
            items,
            span: start.merge(end),
            source_file: None,
        }
    }

    fn parse_module_decl(&mut self) -> Option<ModuleDecl> {
        let start = self.advance().span; // `module`
        let (path, end) = self.parse_dot_path()?;
        Some(ModuleDecl {
            path,
            span: start.merge(end),
        })
    }

    fn parse_import_decl(&mut self) -> Option<ImportDecl> {
        let start = self.advance().span; // `import`

        // `import c "header.h"`
        if matches!(&self.current().kind, TokenKind::Ident(s) if s == "c")
            && matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::String(_))) {
                self.advance(); // `c`
                if let TokenKind::String(header) = &self.current().kind {
                    let header = header.clone();
                    let end = self.advance().span;
                    return Some(ImportDecl {
                        path: vec!["c".to_string()],
                        symbols: Vec::new(),
                        c_header: Some(header),
                        wcet_ns: None,
                        span: start.merge(end),
                    });
                }
            }

        let mut path = Vec::new();
        let (first, mut end) = self.expect_ident("expected module path after `import`")?;
        path.push(first);
        let mut symbols = Vec::new();

        while self.eat(&TokenKind::Dot) {
            if self.eat(&TokenKind::LBrace) {
                while !self.check(&TokenKind::RBrace) && !self.is_eof() {
                    if let Some((sym, sym_span)) = self.eat_name_or_kw() {
                        symbols.push(sym);
                        end = sym_span;
                    } else {
                        let tok = self.current();
                        self.diagnostics.push(Diagnostic::error(
                            "E0203",
                            format!("expected imported symbol name, found `{}`", tok_desc(tok)),
                            tok.span,
                        ));
                        break;
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                if let Some(rb) = self.expect(&TokenKind::RBrace, "expected `}` after import list") {
                    end = rb;
                }
                break;
            } else {
                let (seg, seg_span) = self.expect_ident("expected identifier after `.` in import path")?;
                path.push(seg);
                end = seg_span;
            }
        }

        Some(ImportDecl {
            path,
            symbols,
            c_header: None,
            wcet_ns: None,
            span: start.merge(end),
        })
    }

    fn peek_attr_before_import(&self) -> bool {
        if !self.check(&TokenKind::At) {
            return false;
        }
        let mut off = 1usize;
        if let Some(t) = self.peek_n(off) {
            if matches!(t.kind, TokenKind::Ident(_) | TokenKind::Keyword(_)) {
                off += 1;
            } else {
                return false;
            }
        }
        if matches!(self.peek_n(off).map(|t| &t.kind), Some(TokenKind::LParen)) {
            off += 1;
            let mut depth = 1usize;
            while let Some(t) = self.peek_n(off) {
                match t.kind {
                    TokenKind::LParen => depth += 1,
                    TokenKind::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            off += 1;
                            break;
                        }
                    }
                    TokenKind::Eof => return false,
                    _ => {}
                }
                off += 1;
            }
        }
        matches!(self.peek_n(off).map(|t| &t.kind), Some(TokenKind::Keyword(Keyword::Import)))
    }

    fn parse_import_wcet_attr(&mut self) -> Option<u64> {
        self.advance(); // `@`
        let (attr_name, _) = self.eat_name_or_kw()?;
        let mut ns_val: Option<u64> = None;
        if self.eat(&TokenKind::LParen) {
            while !self.check(&TokenKind::RParen) && !self.is_eof() {
                if let Some((lbl, _)) = self.eat_name_or_kw() {
                    if lbl == "ns" && self.eat(&TokenKind::Colon) {
                        if let TokenKind::Int { raw, .. } = &self.current().kind {
                            if let Ok(v) = raw.replace('_', "").parse::<u64>() {
                                ns_val = Some(v);
                            }
                            self.advance();
                            continue;
                        }
                    }
                }
                if !self.check(&TokenKind::RParen) {
                    self.advance();
                }
            }
            let _ = self.eat(&TokenKind::RParen);
        }
        if attr_name == "wcet" {
            ns_val
        } else {
            None
        }
    }

    fn parse_dot_path(&mut self) -> Option<(Vec<String>, Span)> {
        let mut parts = Vec::new();
        let (first, mut end) = self.expect_ident("expected identifier in path")?;
        parts.push(first);
        while self.eat(&TokenKind::Dot) {
            let (seg, seg_span) = self.expect_ident("expected identifier after `.`")?;
            parts.push(seg);
            end = seg_span;
        }
        Some((parts, end))
    }

    fn parse_task_decl(&mut self) -> Option<TaskDecl> {
        let start = self.advance().span; // `task`
        let (name, _) = self.expect_ident("expected task name")?;

        let mut every = None;
        let mut within = None;
        let mut memory = None;
        let mut allow = None;
        let mut params = Vec::new();
        let mut return_type = None;
        let mut throws = None;
        let mut requires = Vec::new();
        let mut ensures = Vec::new();

        while !self.check(&TokenKind::LBrace) && !self.is_eof() {
            if self.eat_kw(Keyword::Every) {
                self.expect(&TokenKind::Colon, "expected `:` after `every`")?;
                every = Some(self.parse_header_expr()?);
            } else if matches!(&self.current().kind, TokenKind::Ident(s) if s == "within") {
                self.advance();
                self.expect(&TokenKind::Colon, "expected `:` after `within`")?;
                within = Some(self.parse_header_expr()?);
            } else if self.eat_kw(Keyword::Memory) {
                self.expect(&TokenKind::Colon, "expected `:` after `memory`")?;
                let (mem, _) = self.expect_ident("expected memory policy (e.g. `noHeap`)")?;
                memory = Some(mem);
            } else if self.eat_kw(Keyword::Allow) {
                self.expect(&TokenKind::Colon, "expected `:` after `allow`")?;
                allow = Some(self.parse_allow_list()?);
            } else if self.eat_kw(Keyword::Requires) {
                self.eat(&TokenKind::Colon);
                requires.push(self.parse_header_expr()?);
            } else if self.eat_kw(Keyword::Ensures) {
                self.eat(&TokenKind::Colon);
                ensures.push(self.parse_header_expr()?);
            } else if self.eat(&TokenKind::Arrow) {
                return_type = Some(self.parse_type_expr()?);
                if self.check_kw(Keyword::Or) {
                    self.advance();
                    throws = Some(self.parse_type_expr()?);
                }
            } else if matches!(
                (&self.current().kind, self.peek_next().map(|t| &t.kind)),
                (TokenKind::Ident(_), Some(TokenKind::Colon))
            ) {
                let p_start = self.current().span;
                let (p_name, _) = self.expect_ident("expected task parameter name")?;
                self.advance(); // ':'
                let ty = self.parse_type_expr()?;
                let p_span = p_start.merge(ty.span);
                params.push(Param {
                    mode: None,
                    is_secret: false,
                    name: p_name,
                    ty,
                    span: p_span,
                });
            } else {
                let tok = self.current();
                self.diagnostics.push(
                    Diagnostic::error(
                        "E0204",
                        format!("unexpected token `{}` in `task` header", tok_desc(tok)),
                        tok.span,
                    )
                    .with_hint("expected `every:`, `within:`, `memory:`, `allow:`, `param: Type`, `-> Ret`, or `{`"),
                );
                break;
            }
        }

        let body = self.parse_block()?;
        let end = body.span;
        Some(TaskDecl {
            name,
            every,
            within,
            memory,
            allow,
            system_admin: false,
            params,
            return_type,
            throws,
            requires,
            ensures,
            body,
            span: start.merge(end),
        })
    }

    fn parse_type_params(&mut self) -> Option<Vec<String>> {
        let mut tparams = Vec::new();
        if self.eat(&TokenKind::Lt) {
            while !self.check(&TokenKind::Gt) && !self.is_eof() {
                let (tp, _) = self.expect_ident("expected generic type parameter name")?;
                tparams.push(tp);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "expected `>` closing generic type parameters")?;
        }
        Some(tparams)
    }

    fn parse_at_attribute_raw(&mut self) -> Option<(String, String, Span)> {
        let start = self.advance().span; // `@`
        let (attr_name, mut end) = self.expect_ident("expected attribute name after `@`")?;
        let mut text = format!("@{}", attr_name);
        if self.eat(&TokenKind::LParen) {
            text.push('(');
            let mut depth = 1usize;
            let mut first = true;
            while !self.is_eof() && depth > 0 {
                let tok = self.advance().clone();
                end = tok.span;
                match tok.kind {
                    TokenKind::LParen => {
                        depth += 1;
                        text.push('(');
                    }
                    TokenKind::RParen => {
                        depth -= 1;
                        text.push(')');
                    }
                    TokenKind::Comma => {
                        text.push_str(", ");
                        first = true;
                    }
                    TokenKind::Colon => text.push_str(": "),
                    TokenKind::Dot => text.push('.'),
                    _ => {
                        if !first && !text.ends_with('(') && !text.ends_with('.') && !text.ends_with(' ') {
                            text.push(' ');
                        }
                        text.push_str(&tok.lexeme);
                        first = false;
                    }
                }
            }
        }
        Some((attr_name, text, start.merge(end)))
    }

    fn parse_annotated_item(&mut self) -> Option<Item> {
        let mut first_span: Option<Span> = None;
        let mut abi_stable = false;
        let mut system_admin = false;
        let mut declassifies = false;
        let mut idempotent = false;
        let mut receipt: Option<String> = None;
        let mut wire_endian: Option<String> = None;
        let mut tenant_scope: Option<String> = None;
        let mut align_bytes: Option<usize> = None;
        let mut attributes: Vec<String> = Vec::new();

        while self.check(&TokenKind::At) {
            let (name, raw, span) = self.parse_at_attribute_raw()?;
            if first_span.is_none() {
                first_span = Some(span);
            }
            if name == "abi" && raw.contains("stable") {
                abi_stable = true;
            } else if name == "systemAdmin" {
                system_admin = true;
            } else if name == "declassifies" {
                declassifies = true;
            } else if name == "idempotent" {
                idempotent = true;
            } else if name == "receipt" {
                let inner = raw
                    .trim_start_matches("@receipt")
                    .trim_matches(|c| c == '(' || c == ')')
                    .to_string();
                receipt = Some(if inner.is_empty() { ".scitt".to_string() } else { inner });
            } else if name == "wire" {
                let endian = if raw.contains(".big") || raw.contains("big") {
                    "big"
                } else {
                    "little"
                };
                wire_endian = Some(endian.to_string());
                attributes.push(raw);
            } else if name == "tenantScoped" {
                let col = raw
                    .trim_start_matches("@tenantScoped")
                    .trim()
                    .trim_matches(|c| c == '(' || c == ')')
                    .trim()
                    .trim_matches('"')
                    .to_string();
                tenant_scope = Some(if col.is_empty() { "orgId".to_string() } else { col });
                attributes.push(raw);
            } else if name == "aligned" {
                let inner = raw
                    .trim_start_matches("@aligned")
                    .trim_matches(|c| c == '(' || c == ')')
                    .trim()
                    .parse::<usize>()
                    .unwrap_or(64);
                align_bytes = Some(inner);
                attributes.push(raw);
            } else {
                attributes.push(raw);
            }
        }

        let attr_start = first_span.unwrap_or_else(|| self.current().span);
        if self.eat_kw(Keyword::Func) {
            let mut f = self.parse_func_decl_after_kw(attr_start)?;
            f.abi_stable = abi_stable;
            f.system_admin = system_admin;
            f.declassifies = declassifies;
            return Some(Item::Func(f));
        }
        if self.check_kw(Keyword::Task) {
            let mut t = self.parse_task_decl()?;
            t.system_admin = system_admin;
            return Some(Item::Task(t));
        }
        if matches!(&self.current().kind, TokenKind::Ident(s) if s == "table") {
            self.advance();
            if self.check_kw(Keyword::Record) {
                let mut r = self.parse_record_decl()?;
                r.is_table = true;
                r.wire_endian = wire_endian;
                r.tenant_scope = tenant_scope;
                r.align_bytes = align_bytes;
                r.attributes = attributes;
                return Some(Item::Record(r));
            }
        }
        if self.check_kw(Keyword::Record) {
            let mut r = self.parse_record_decl()?;
            r.wire_endian = wire_endian;
            r.tenant_scope = tenant_scope;
            r.align_bytes = align_bytes;
            r.attributes = attributes;
            return Some(Item::Record(r));
        }
        if matches!(&self.current().kind, TokenKind::Ident(s) if matches!(s.as_str(), "route" | "endpoint" | "durable")) {
            let rt = self.parse_route_decl(idempotent, receipt)?;
            return Some(Item::Route(rt));
        }

        let tok = self.current().clone();
        self.diagnostics.push(Diagnostic::error(
            "E0200",
            format!("expected declaration (`func`, `record`, `table record`, `route`, `endpoint`) after attribute, found `{}`", tok_desc(&tok)),
            tok.span,
        ));
        None
    }

    fn parse_route_decl(&mut self, idempotent: bool, receipt: Option<String>) -> Option<RouteDecl> {
        let start = self.current().span;
        let mut durable = false;
        if matches!(&self.current().kind, TokenKind::Ident(s) if s == "durable") {
            self.advance();
            durable = true;
        }
        if matches!(&self.current().kind, TokenKind::Ident(s) if s == "route" || s == "endpoint") {
            self.advance();
        }
        let (method, _) = self.expect_ident("expected HTTP method (GET, POST, PUT, DELETE, PATCH)")?;
        let path = match &self.current().kind {
            TokenKind::String(p) => {
                let s = p.clone();
                self.advance();
                s
            }
            _ => {
                let tok = self.current().clone();
                self.diagnostics.push(Diagnostic::error(
                    "E0201",
                    format!("expected route path string, found `{}`", tok_desc(&tok)),
                    tok.span,
                ));
                return None;
            }
        };

        let mut expose = Vec::new();
        let mut crypto = None;
        let mut allow = None;
        let mut within = None;
        let mut auth = None;
        let mut body_ty = None;
        let mut body_limit_bytes = None;
        let mut return_type = None;
        let mut throws = None;

        while !self.check(&TokenKind::LBrace) && !self.is_eof() {
            if self.eat(&TokenKind::Arrow) {
                return_type = Some(self.parse_type_expr()?);
                if self.check_kw(Keyword::Or) {
                    self.advance();
                    throws = Some(self.parse_type_expr()?);
                }
                continue;
            }
            if self.eat_kw(Keyword::Allow) {
                self.expect(&TokenKind::Colon, "expected `:` after `allow`")?;
                allow = Some(self.parse_allow_list()?);
                continue;
            }
            if let Some((hdr, _)) = self.eat_name_or_kw() {
                match hdr.as_str() {
                    "expose" => {
                        self.expect(&TokenKind::Colon, "expected `:` after `expose`")?;
                        self.expect(&TokenKind::LBracket, "expected `[` after `expose:`")?;
                        while !self.check(&TokenKind::RBracket) && !self.is_eof() {
                            let e = self.parse_expr()?;
                            if let ExprKind::LeadingDot(s) = e.kind {
                                expose.push(format!(".{}", s));
                            } else if let ExprKind::Ident(s) = e.kind {
                                expose.push(s);
                            }
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect(&TokenKind::RBracket, "expected `]`")?;
                    }
                    "crypto" => {
                        self.expect(&TokenKind::Colon, "expected `:` after `crypto`")?;
                        let e = self.parse_header_expr()?;
                        if let ExprKind::LeadingDot(s) = e.kind {
                            crypto = Some(format!(".{}", s));
                        } else if let ExprKind::Ident(s) = e.kind {
                            crypto = Some(s);
                        }
                    }
                    "within" => {
                        self.expect(&TokenKind::Colon, "expected `:` after `within`")?;
                        within = Some(self.parse_header_expr()?);
                    }
                    "auth" => {
                        self.expect(&TokenKind::Colon, "expected `:` after `auth`")?;
                        auth = Some(self.parse_header_expr()?);
                    }
                    "body" => {
                        self.expect(&TokenKind::Colon, "expected `:` after `body`")?;
                        body_ty = Some(self.parse_type_expr()?);
                        if self.eat(&TokenKind::LParen) {
                            while !self.check(&TokenKind::RParen) && !self.is_eof() {
                                let _ = self.eat_name_or_kw();
                                if self.eat(&TokenKind::Colon) {
                                    if let Some(e) = self.parse_header_expr() {
                                        if let ExprKind::Int { raw, unit } = e.kind {
                                            let base = raw.replace('_', "").parse::<usize>().unwrap_or(65536);
                                            body_limit_bytes = Some(match unit.as_deref() {
                                                Some("KiB") | Some("KB") => base * 1024,
                                                Some("MiB") | Some("MB") => base * 1024 * 1024,
                                                _ => base,
                                            });
                                        }
                                    }
                                }
                                if !self.eat(&TokenKind::Comma) {
                                    break;
                                }
                            }
                            self.expect(&TokenKind::RParen, "expected `)`")?;
                        }
                    }
                    _ => {
                        if self.eat(&TokenKind::Colon) {
                            let _ = self.parse_header_expr();
                        }
                    }
                }
            } else {
                break;
            }
        }

        let body = self.parse_block()?;
        let end = body.span;
        Some(RouteDecl {
            method,
            path,
            durable,
            idempotent,
            receipt,
            expose,
            crypto,
            allow,
            within,
            auth,
            body_ty,
            body_limit_bytes,
            return_type,
            throws,
            body,
            span: start.merge(end),
        })
    }

    fn parse_func_decl(&mut self) -> Option<FuncDecl> {
        let start = self.advance().span; // `func`
        self.parse_func_decl_after_kw(start)
    }

    fn parse_func_decl_after_kw(&mut self, start: Span) -> Option<FuncDecl> {
        let (name, _) = self.expect_ident("expected function name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::LParen, "expected `(` after function name")?;

        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.is_eof() {
            let p_start = self.current().span;
            let mode = if self.eat_kw(Keyword::Read) {
                Some(OwnershipMode::Read)
            } else if self.eat_kw(Keyword::Edit) {
                Some(OwnershipMode::Edit)
            } else if self.eat_kw(Keyword::Take) {
                Some(OwnershipMode::Take)
            } else {
                None
            };
            let is_secret = self.eat_kw(Keyword::Secret);
            let (p_name, _) = self.expect_ident("expected parameter name")?;
            self.expect(&TokenKind::Colon, "expected `:` after parameter name")?;
            let ty = self.parse_type_expr()?;
            let p_span = p_start.merge(ty.span);
            params.push(Param {
                mode,
                is_secret,
                name: p_name,
                ty,
                span: p_span,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "expected `)` after parameter list")?;

        let return_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };

        let throws = if matches!(&self.current().kind, TokenKind::Ident(s) if s == "throws") {
            self.advance();
            self.expect(&TokenKind::LParen, "expected `(` after `throws`")?;
            let err_ty = self.parse_type_expr()?;
            self.expect(&TokenKind::RParen, "expected `)` closing `throws` error type")?;
            Some(err_ty)
        } else {
            None
        };

        let mut allow = None;
        let mut memory = None;
        let mut trait_bounds = Vec::new();
        let mut requires = Vec::new();
        let mut ensures = Vec::new();

        while !self.check(&TokenKind::LBrace) && !self.is_eof() {
            if matches!(&self.current().kind, TokenKind::Ident(s) if s == "where") {
                self.advance();
                while !self.check(&TokenKind::LBrace) && !self.is_eof() {
                    let (tp, _) = self.expect_ident("expected type parameter name after `where`")?;
                    self.expect(&TokenKind::Colon, "expected `:` after type parameter in `where` rule")?;
                    let (tr, _) = self.expect_ident("expected trait name after `:` in `where` rule")?;
                    trait_bounds.push((tp, tr));
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
            } else if self.eat_kw(Keyword::Allow) {
                self.expect(&TokenKind::Colon, "expected `:` after `allow`")?;
                allow = Some(self.parse_allow_list()?);
            } else if self.eat_kw(Keyword::Memory) {
                self.expect(&TokenKind::Colon, "expected `:` after `memory`")?;
                let (mem, _) = self.expect_ident("expected memory policy")?;
                memory = Some(mem);
            } else if self.eat_kw(Keyword::Requires) {
                self.eat(&TokenKind::Colon);
                requires.push(self.parse_expr()?);
            } else if self.eat_kw(Keyword::Ensures) {
                self.eat(&TokenKind::Colon);
                ensures.push(self.parse_expr()?);
            } else {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0204",
                    format!("unexpected token `{}` in `func` header", tok_desc(tok)),
                    tok.span,
                ));
                break;
            }
        }

        let body = self.parse_block()?;
        let end = body.span;
        Some(FuncDecl {
            name,
            type_params,
            trait_bounds,
            params,
            return_type,
            throws,
            allow,
            memory,
            abi_stable: false,
            system_admin: false,
            declassifies: false,
            requires,
            ensures,
            body,
            span: start.merge(end),
        })
    }

    fn parse_trait_decl(&mut self) -> Option<TraitDecl> {
        let start = self.advance().span; // `trait`
        let (name, _) = self.expect_ident("expected trait name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::LBrace, "expected `{` after trait name")?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            let m_start = self.expect(&TokenKind::Keyword(Keyword::Func), "expected `func` in trait declaration")?;
            let (m_name, _) = self.expect_ident("expected trait method name")?;
            let m_type_params = self.parse_type_params()?;
            self.expect(&TokenKind::LParen, "expected `(` after trait method name")?;
            let mut params = Vec::new();
            while !self.check(&TokenKind::RParen) && !self.is_eof() {
                let p_start = self.current().span;
                let mode = if self.eat_kw(Keyword::Read) {
                    Some(OwnershipMode::Read)
                } else if self.eat_kw(Keyword::Edit) {
                    Some(OwnershipMode::Edit)
                } else if self.eat_kw(Keyword::Take) {
                    Some(OwnershipMode::Take)
                } else {
                    None
                };
                let is_secret = self.eat_kw(Keyword::Secret);
                let (p_name, _) = self.expect_ident("expected parameter name")?;
                self.expect(&TokenKind::Colon, "expected `:` after parameter name")?;
                let ty = self.parse_type_expr()?;
                let p_span = p_start.merge(ty.span);
                params.push(Param {
                    mode,
                    is_secret,
                    name: p_name,
                    ty,
                    span: p_span,
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let mut m_end = self.expect(&TokenKind::RParen, "expected `)` after parameter list")?;
            let return_type = if self.eat(&TokenKind::Arrow) {
                let ty = self.parse_type_expr()?;
                m_end = ty.span;
                Some(ty)
            } else {
                None
            };
            let throws = if matches!(&self.current().kind, TokenKind::Ident(s) if s == "throws") {
                self.advance();
                self.expect(&TokenKind::LParen, "expected `(` after `throws`")?;
                let err_ty = self.parse_type_expr()?;
                m_end = self.expect(&TokenKind::RParen, "expected `)` closing `throws`")?;
                Some(err_ty)
            } else {
                None
            };
            methods.push(TraitMethodSig {
                name: m_name,
                type_params: m_type_params,
                params,
                return_type,
                throws,
                span: m_start.merge(m_end),
            });
            self.eat(&TokenKind::Semicolon);
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` closing trait")?;
        Some(TraitDecl {
            name,
            type_params,
            methods,
            span: start.merge(end),
        })
    }

    fn parse_impl_decl(&mut self) -> Option<ImplDecl> {
        let start = self.advance().span; // `impl`
        let type_params = self.parse_type_params()?;
        let first_ty = self.parse_type_expr()?;
        let (trait_name, target) = if matches!(&self.current().kind, TokenKind::Keyword(Keyword::For)) {
            self.advance();
            let target_ty = self.parse_type_expr()?;
            (Some(first_ty.name), target_ty)
        } else {
            (None, first_ty)
        };
        self.expect(&TokenKind::LBrace, "expected `{` in `impl` block")?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            if self.check_kw(Keyword::Func) {
                if let Some(m) = self.parse_func_decl() {
                    methods.push(m);
                } else {
                    self.synchronize_stmt();
                }
            } else {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0200",
                    format!("expected `func` inside `impl` block, found `{}`", tok_desc(tok)),
                    tok.span,
                ));
                self.advance();
            }
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` closing `impl`")?;
        Some(ImplDecl {
            trait_name,
            type_params,
            target,
            methods,
            span: start.merge(end),
        })
    }

    fn parse_record_decl(&mut self) -> Option<RecordDecl> {
        let start = self.advance().span; // `record`
        let (name, _) = self.expect_ident("expected record name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::LBrace, "expected `{` after record name")?;
        let mut fields = Vec::new();
        let mut ensures = Vec::new();
        let mut allow_unknown_fields = false;
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            if matches!(&self.current().kind, TokenKind::Ident(s) if s == "allowUnknownFields") {
                self.advance();
                allow_unknown_fields = true;
                self.eat(&TokenKind::Comma);
                continue;
            }
            if matches!(&self.current().kind, TokenKind::Ident(s) if s == "ensure") {
                let e_start = self.advance().span;
                let cond = self.parse_expr()?;
                let mut e_end = cond.span;
                let mut error_msg = None;
                if matches!(&self.current().kind, TokenKind::Ident(s) if s == "error") {
                    self.advance();
                    self.expect(&TokenKind::Colon, "expected `:` after `error`")?;
                    if let TokenKind::String(msg) = &self.current().kind {
                        error_msg = Some(msg.clone());
                        e_end = self.advance().span;
                    }
                }
                ensures.push(RecordEnsure {
                    cond,
                    error_msg,
                    span: e_start.merge(e_end),
                });
                self.eat(&TokenKind::Comma);
                continue;
            }
            let mut annotations = Vec::new();
            while self.check(&TokenKind::At) {
                let (_, ann, _) = self.parse_at_attribute_raw()?;
                annotations.push(ann);
            }
            let (f_name, f_start) = self.expect_ident("expected field name")?;
            self.expect(&TokenKind::Colon, "expected `:` after field name")?;
            let is_secret = self.eat_kw(Keyword::Secret);
            let ty = self.parse_type_expr()?;
            let mut f_end = ty.span;
            while self.check(&TokenKind::At) && self.current().span.line == ty.span.line {
                let (_, ann, ann_span) = self.parse_at_attribute_raw()?;
                annotations.push(ann);
                f_end = ann_span;
            }
            let mut limit = None;
            if matches!(&self.current().kind, TokenKind::Ident(s) if s == "limit") {
                self.advance();
                let had_paren = self.eat(&TokenKind::LParen);
                let lo = self.parse_pratt(2)?;
                if !self.eat(&TokenKind::DotDot) && !self.eat(&TokenKind::DotDotEq) {
                    let tok = self.current().clone();
                    self.diagnostics.push(Diagnostic::error(
                        "E0210",
                        format!("expected `..` or `..=` in field limit range, found `{}`", tok_desc(&tok)),
                        tok.span,
                    ));
                    return None;
                }
                let hi = self.parse_expr()?;
                f_end = if had_paren {
                    self.expect(&TokenKind::RParen, "expected `)` after limit range")?
                } else {
                    hi.span
                };
                limit = Some((lo, hi));
            }
            let default_val = if self.eat(&TokenKind::Eq) {
                let dv = self.parse_expr()?;
                f_end = dv.span;
                Some(dv)
            } else {
                None
            };
            fields.push(FieldDecl {
                name: f_name,
                is_secret,
                ty,
                limit,
                default_val,
                annotations,
                span: f_start.merge(f_end),
            });
            self.eat(&TokenKind::Comma);
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` after record fields")?;
        Some(RecordDecl {
            name,
            type_params,
            is_table: false,
            wire_endian: None,
            tenant_scope: None,
            align_bytes: None,
            attributes: Vec::new(),
            fields,
            ensures,
            allow_unknown_fields,
            span: start.merge(end),
        })
    }

    fn parse_enum_decl(&mut self) -> Option<EnumDecl> {
        let start = self.advance().span; // `enum`
        let (name, _) = self.expect_ident("expected enum name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::LBrace, "expected `{` after enum name")?;
        let mut variants = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            let (v_name, v_start) = self.expect_ident("expected enum variant name")?;
            let mut v_end = v_start;
            let mut fields = Vec::new();
            let mut field_names = Vec::new();
            if self.eat(&TokenKind::LParen) {
                while !self.check(&TokenKind::RParen) && !self.is_eof() {
                    let fname = if let TokenKind::Ident(lbl) = &self.current().kind {
                        if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokenKind::Colon)) {
                            let lbl = lbl.clone();
                            self.advance();
                            self.advance();
                            Some(lbl)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    field_names.push(fname);
                    fields.push(self.parse_type_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                v_end = self.expect(&TokenKind::RParen, "expected `)` after variant payload")?;
            }
            variants.push(EnumVariant {
                name: v_name,
                field_names,
                fields,
                span: v_start.merge(v_end),
            });
            self.eat(&TokenKind::Comma);
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` after enum variants")?;
        Some(EnumDecl {
            name,
            type_params,
            variants,
            span: start.merge(end),
        })
    }

    fn parse_test_decl(&mut self) -> Option<TestDecl> {
        let start = self.advance().span; // `test`
        let name = match &self.current().kind {
            TokenKind::String(s) => {
                let n = s.clone();
                self.advance();
                n
            }
            TokenKind::Ident(s) => {
                let n = s.clone();
                self.advance();
                n
            }
            _ => {
                let tok = self.current();
                self.diagnostics.push(
                    Diagnostic::error(
                        "E0204",
                        format!("expected test name string after `test`, found `{}`", tok_desc(tok)),
                        tok.span,
                    )
                    .with_hint("write `test \"my test name\" { ... }`"),
                );
                return None;
            }
        };
        let mut allow: Option<Vec<String>> = None;
        if self.check_kw(Keyword::Allow) {
            self.advance();
            self.expect(&TokenKind::Colon, "expected `:` after `allow`")?;
            allow = self.parse_allow_list();
        }
        let body = self.parse_block()?;
        let end = body.span;
        Some(TestDecl {
            name,
            allow,
            body,
            span: start.merge(end),
        })
    }

    fn parse_allow_list(&mut self) -> Option<Vec<String>> {
        self.expect(&TokenKind::LBracket, "expected `[` after `allow:`")?;
        let mut caps = Vec::new();
        while !self.check(&TokenKind::RBracket) && !self.is_eof() {
            let (base, _) = self.eat_name_or_kw().or_else(|| {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0205",
                    format!("expected capability identifier in `allow`, found `{}`", tok_desc(tok)),
                    tok.span,
                ));
                None
            })?;
            let mut spec = base;
            while self.eat(&TokenKind::Dot) {
                if let Some((seg, _)) = self.eat_name_or_kw() {
                    spec.push('.');
                    spec.push_str(&seg);
                }
            }
            if self.eat(&TokenKind::LParen) {
                spec.push('(');
                let mut depth = 1usize;
                while !self.is_eof() && depth > 0 {
                    let tok = self.advance().clone();
                    match tok.kind {
                        TokenKind::LParen => {
                            depth += 1;
                            spec.push('(');
                        }
                        TokenKind::RParen => {
                            depth -= 1;
                            spec.push(')');
                        }
                        TokenKind::String(s) => {
                            spec.push('"');
                            spec.push_str(&s);
                            spec.push('"');
                        }
                        _ => spec.push_str(&tok.lexeme),
                    }
                }
            }
            caps.push(spec);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBracket, "expected `]` after `allow` capability list")?;
        Some(caps)
    }

    fn parse_type_expr(&mut self) -> Option<TypeExpr> {
        if self.eat(&TokenKind::LBrace) {
            let start = self.tokens[self.pos.saturating_sub(1)].span;
            let mut entries = Vec::new();
            while !self.check(&TokenKind::RBrace) && !self.is_eof() {
                let (fname, fsp) = self.expect_ident("expected structural record field name")?;
                self.expect(&TokenKind::Colon, "expected `:` after structural field name")?;
                let fty = self.parse_type_expr()?;
                entries.push(TypeArg::Type(TypeExpr {
                    name: fname,
                    generics: vec![TypeArg::Type(fty)],
                    optional: false,
                    span: fsp,
                }));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let mut end = self.expect(&TokenKind::RBrace, "expected `}` closing structural type")?;
            let optional = if self.eat(&TokenKind::Question) {
                end = self.tokens[self.pos.saturating_sub(1)].span;
                true
            } else {
                false
            };
            return Some(TypeExpr {
                name: "StructRecord".to_string(),
                generics: entries,
                optional,
                span: start.merge(end),
            });
        }
        if self.eat(&TokenKind::LBracket) {
            let start = self.tokens[self.pos.saturating_sub(1)].span;
            let elem_ty = self.parse_type_expr()?;
            self.expect(
                &TokenKind::Semicolon,
                "expected `;` separating element type and length in fixed array type `[T; N]`",
            )?;
            let len_arg = self.parse_type_arg()?;
            let mut end = self.expect(
                &TokenKind::RBracket,
                "expected `]` closing fixed array type `[T; N]`",
            )?;
            let optional = if self.eat(&TokenKind::Question) {
                end = self.tokens[self.pos.saturating_sub(1)].span;
                true
            } else {
                false
            };
            return Some(TypeExpr {
                name: "Array".to_string(),
                generics: vec![TypeArg::Type(elem_ty), len_arg],
                optional,
                span: start.merge(end),
            });
        }
        let (name, start) = self.expect_ident("expected type name")?;
        if name == "fn" && self.eat(&TokenKind::LParen) {
            let mut fn_args = Vec::new();
            while !self.check(&TokenKind::RParen) && !self.is_eof() {
                fn_args.push(TypeArg::Type(self.parse_type_expr()?));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let mut end = self.expect(&TokenKind::RParen, "expected `)` closing function type parameters")?;
            let ret_ty = if self.eat(&TokenKind::Arrow) {
                let r = self.parse_type_expr()?;
                end = r.span;
                r
            } else {
                TypeExpr {
                    name: "void".to_string(),
                    generics: Vec::new(),
                    optional: false,
                    span: end,
                }
            };
            fn_args.push(TypeArg::Type(ret_ty));
            let optional = if self.eat(&TokenKind::Question) {
                end = self.tokens[self.pos.saturating_sub(1)].span;
                true
            } else {
                false
            };
            return Some(TypeExpr {
                name: "Fn".to_string(),
                generics: fn_args,
                optional,
                span: start.merge(end),
            });
        }
        let mut end = start;
        let mut generics = Vec::new();
        if self.eat(&TokenKind::Lt) {
            while !self.check(&TokenKind::Gt) && !self.is_eof() {
                generics.push(self.parse_type_arg()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            end = self.expect(&TokenKind::Gt, "expected `>` closing generic type arguments")?;
        }
        let optional = if self.eat(&TokenKind::Question) {
            end = self.tokens[self.pos.saturating_sub(1)].span;
            true
        } else {
            false
        };
        Some(TypeExpr {
            name,
            generics,
            optional,
            span: start.merge(end),
        })
    }

    fn parse_type_arg(&mut self) -> Option<TypeArg> {
        if matches!(&self.current().kind, TokenKind::Ident(s) if s == "limit")
            && matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance(); // `limit`
            self.advance(); // `:`
        }
        if self.eat(&TokenKind::LBracket) {
            let mut dims = Vec::new();
            while !self.check(&TokenKind::RBracket) && !self.is_eof() {
                dims.push(self.parse_dim_arg()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBracket, "expected `]` closing tensor shape")?;
            return Some(TypeArg::Shape(dims));
        }
        if let TokenKind::Int { raw, unit: None } = &self.current().kind {
            let val = raw.replace('_', "").parse::<usize>().ok();
            let span = self.advance().span;
            return match val {
                Some(n) => Some(TypeArg::Dim(DimArg::Const(n))),
                None => {
                    self.diagnostics.push(Diagnostic::error(
                        "E0210",
                        "invalid dimension integer in type argument",
                        span,
                    ));
                    None
                }
            };
        }
        Some(TypeArg::Type(self.parse_type_expr()?))
    }

    fn parse_dim_arg(&mut self) -> Option<DimArg> {
        match &self.current().kind {
            TokenKind::Int { raw, unit: None } => {
                let val = raw.replace('_', "").parse::<usize>().ok();
                let span = self.advance().span;
                match val {
                    Some(n) => Some(DimArg::Const(n)),
                    None => {
                        self.diagnostics.push(Diagnostic::error(
                            "E0210",
                            "invalid integer dimension",
                            span,
                        ));
                        None
                    }
                }
            }
            TokenKind::Ident(s) => {
                let s = s.clone();
                self.advance();
                Some(DimArg::Named(s))
            }
            _ => {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0210",
                    format!("expected dimension size or identifier, found `{}`", tok_desc(tok)),
                    tok.span,
                ));
                None
            }
        }
    }

    fn parse_block(&mut self) -> Option<Block> {
        let start = self.expect(&TokenKind::LBrace, "expected `{`")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            let before = self.pos;
            if let Some(stmt) = self.parse_stmt() {
                stmts.push(stmt);
            } else {
                self.synchronize_stmt();
            }
            self.eat(&TokenKind::Semicolon);
            if self.pos == before && !self.check(&TokenKind::RBrace) && !self.is_eof() {
                self.advance();
            }
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}`")?;
        Some(Block {
            stmts,
            span: start.merge(end),
        })
    }

    fn parse_stmt(&mut self) -> Option<Stmt> {
        if self.check_kw(Keyword::Let) || self.check_kw(Keyword::Var) {
            return self.parse_let_stmt();
        }
        if self.check_kw(Keyword::Send) {
            return self.parse_send_stmt();
        }
        if self.check_kw(Keyword::Return) {
            return self.parse_return_stmt();
        }
        if self.check_kw(Keyword::For) {
            return self.parse_for_stmt();
        }
        if self.check_kw(Keyword::If) {
            return self.parse_if_stmt();
        }
        if self.check(&TokenKind::LBrace) {
            return Some(Stmt::Block(self.parse_block()?));
        }
        if let TokenKind::Ident(s) = &self.current().kind {
            if s == "while" {
                let start = self.advance().span;
                let cond = self.parse_header_expr()?;
                let body = self.parse_block()?;
                let span = start.merge(body.span);
                return Some(Stmt::While { cond, body, span });
            }
            if s == "break"
                && !matches!(
                    self.peek_next().map(|t| &t.kind),
                    Some(TokenKind::Eq | TokenKind::LParen | TokenKind::Dot)
                )
            {
                let span = self.advance().span;
                return Some(Stmt::Break { span });
            }
            if s == "continue"
                && !matches!(
                    self.peek_next().map(|t| &t.kind),
                    Some(TokenKind::Eq | TokenKind::LParen | TokenKind::Dot)
                )
            {
                let span = self.advance().span;
                return Some(Stmt::Continue { span });
            }
            let kind = match s.as_str() {
                "parallel" => Some(ConcurrencyKind::Parallel),
                "race" => Some(ConcurrencyKind::Race),
                "within" => Some(ConcurrencyKind::Within),
                "supervise" => Some(ConcurrencyKind::Supervise),
                _ => None,
            };
            if let Some(ck) = kind {
                if self.peek_next().map(|t| &t.kind) == Some(&TokenKind::LBrace)
                    || (ck == ConcurrencyKind::Within
                        && self.peek_next().map(|t| &t.kind) == Some(&TokenKind::Colon))
                {
                    let start = self.advance().span;
                    let deadline = if ck == ConcurrencyKind::Within && self.eat(&TokenKind::Colon) {
                        Some(self.parse_header_expr()?)
                    } else {
                        None
                    };
                    let body = self.parse_block()?;
                    let span = start.merge(body.span);
                    return Some(Stmt::Structured {
                        kind: ck,
                        deadline,
                        body,
                        span,
                    });
                }
            }
            let cleanup_kind = match s.as_str() {
                "always" => Some(CleanupKind::Always),
                "onFail" => Some(CleanupKind::OnFail),
                _ => None,
            };
            if let Some(ck) = cleanup_kind {
                if self.peek_next().map(|t| &t.kind) == Some(&TokenKind::LBrace) {
                    let start = self.advance().span;
                    let body = self.parse_block()?;
                    let span = start.merge(body.span);
                    return Some(Stmt::Cleanup { kind: ck, body, span });
                }
            }
        }

        let expr = self.parse_expr()?;
        if self.eat(&TokenKind::Eq) {
            let value = self.parse_expr()?;
            let span = expr.span.merge(value.span);
            Some(Stmt::Assign {
                target: expr,
                value,
                span,
            })
        } else {
            let span = expr.span;
            Some(Stmt::Expr { expr, span })
        }
    }

    fn parse_let_stmt(&mut self) -> Option<Stmt> {
        let start = self.current().span;
        let mutable = self.eat_kw(Keyword::Var);
        if !mutable {
            self.eat_kw(Keyword::Let);
        }
        let is_secret = self.eat_kw(Keyword::Secret);
        let (name, _) = self.expect_ident("expected variable name")?;
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "expected `=` in variable binding")?;
        let value = self.parse_expr()?;
        let span = start.merge(value.span);
        Some(Stmt::Let {
            mutable,
            is_secret,
            name,
            ty,
            value,
            span,
        })
    }

    fn parse_send_stmt(&mut self) -> Option<Stmt> {
        let start = self.advance().span; // `send`
        let value = self.parse_expr()?;
        self.expect(
            &TokenKind::Keyword(Keyword::To),
            "expected `to` in `send` statement",
        )?;
        let target = self.parse_expr()?;
        let span = start.merge(target.span);
        Some(Stmt::Send {
            value,
            target,
            span,
        })
    }

    fn parse_return_stmt(&mut self) -> Option<Stmt> {
        let start = self.advance().span; // `return`
        if self.check(&TokenKind::RBrace) || self.check(&TokenKind::Semicolon) {
            return Some(Stmt::Return {
                value: None,
                span: start,
            });
        }
        let value = self.parse_expr()?;
        let span = start.merge(value.span);
        Some(Stmt::Return {
            value: Some(value),
            span,
        })
    }

    fn parse_for_stmt(&mut self) -> Option<Stmt> {
        let start = self.advance().span; // `for`
        let (var, _) = self.expect_ident("expected loop variable name after `for`")?;
        self.expect(
            &TokenKind::Keyword(Keyword::In),
            "expected `in` after loop variable",
        )?;
        let range_start = self.parse_header_expr()?;
        if self.check(&TokenKind::LBrace) {
            let body = self.parse_block()?;
            let span = start.merge(body.span);
            return Some(Stmt::ForEach {
                var,
                iter: range_start,
                body,
                span,
            });
        }
        let inclusive = if self.eat(&TokenKind::DotDotLt) {
            false
        } else if self.eat(&TokenKind::DotDotEq) {
            true
        } else {
            let tok = self.current();
            self.diagnostics.push(
                Diagnostic::error(
                    "E0206",
                    format!("expected bounded range `..<` or `..=`, found `{}`", tok_desc(tok)),
                    tok.span,
                )
                .with_hint("Mulk `for` loops require explicit static bounds like `0..<N`"),
            );
            return None;
        };
        let range_end = self.parse_header_expr()?;
        let body = self.parse_block()?;
        let span = start.merge(body.span);
        Some(Stmt::For {
            var,
            start: range_start,
            end: range_end,
            inclusive,
            body,
            span,
        })
    }

    fn parse_if_stmt(&mut self) -> Option<Stmt> {
        let start = self.advance().span; // `if`
        if self.eat_kw(Keyword::Let) {
            let (name, _) = self.expect_ident("expected binding name in `if let`")?;
            self.expect(&TokenKind::Eq, "expected `=` in `if let`")?;
            let expr = self.parse_header_expr()?;
            let then_block = self.parse_block()?;
            let mut end = then_block.span;
            let else_block = if self.eat_kw(Keyword::Else) {
                if self.check_kw(Keyword::If) {
                    let nested = self.parse_if_stmt()?;
                    let n_span = nested.span();
                    end = n_span;
                    Some(Block {
                        stmts: vec![nested],
                        span: n_span,
                    })
                } else {
                    let eb = self.parse_block()?;
                    end = eb.span;
                    Some(eb)
                }
            } else {
                None
            };
            return Some(Stmt::IfLet {
                name,
                expr,
                then_block,
                else_block,
                span: start.merge(end),
            });
        }
        let cond = self.parse_header_expr()?;
        let then_block = self.parse_block()?;
        let mut end = then_block.span;
        let else_block = if self.eat_kw(Keyword::Else) {
            if self.check_kw(Keyword::If) {
                let nested = self.parse_if_stmt()?;
                let n_span = nested.span();
                end = n_span;
                Some(Block {
                    stmts: vec![nested],
                    span: n_span,
                })
            } else {
                let eb = self.parse_block()?;
                end = eb.span;
                Some(eb)
            }
        } else {
            None
        };
        Some(Stmt::If {
            cond,
            then_block,
            else_block,
            span: start.merge(end),
        })
    }

    fn parse_expr(&mut self) -> Option<Expr> {
        self.parse_pratt(1)
    }

    fn parse_pratt(&mut self, min_bp: u8) -> Option<Expr> {
        let mut lhs = self.parse_prefix()?;

        loop {
            // Postfix operations
            if self.in_match_arm_expr && self.is_dot_match_arm_ahead() {
                break;
            }
            if self.check(&TokenKind::Dot) {
                self.advance();
                let (member, m_span) = self.eat_name_or_kw().or_else(|| {
                    let tok = self.current();
                    self.diagnostics.push(Diagnostic::error(
                        "E0207",
                        format!("expected member name after `.`, found `{}`", tok_desc(tok)),
                        tok.span,
                    ));
                    None
                })?;
                let span = lhs.span.merge(m_span);
                lhs = Expr {
                    kind: ExprKind::Member {
                        target: Box::new(lhs),
                        member,
                    },
                    span,
                };
                continue;
            }

            if self.check(&TokenKind::QuestionDot) {
                self.advance();
                let (member, m_span) = self.eat_name_or_kw().or_else(|| {
                    let tok = self.current();
                    self.diagnostics.push(Diagnostic::error(
                        "E0207",
                        format!("expected member name after `?.`, found `{}`", tok_desc(tok)),
                        tok.span,
                    ));
                    None
                })?;
                let span = lhs.span.merge(m_span);
                lhs = Expr {
                    kind: ExprKind::OptionalChain {
                        target: Box::new(lhs),
                        member,
                    },
                    span,
                };
                continue;
            }

            if self.check(&TokenKind::LParen) {
                self.advance();
                let mut args = Vec::new();
                while !self.check(&TokenKind::RParen) && !self.is_eof() {
                    let arg_start = self.current().span;
                    // Check for named argument: `label: value`
                    let is_named = matches!(
                        (&self.current().kind, self.peek_next().map(|t| &t.kind)),
                        (
                            TokenKind::Ident(_) | TokenKind::Keyword(_),
                            Some(TokenKind::Colon)
                        )
                    );
                    let label = if is_named {
                        let (lbl, _) = self.eat_name_or_kw().unwrap();
                        self.advance(); // ':'
                        Some(lbl)
                    } else {
                        None
                    };
                    let val = self.parse_expr()?;
                    let arg_span = arg_start.merge(val.span);
                    args.push(CallArg {
                        label,
                        value: val,
                        span: arg_span,
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen, "expected `)` after arguments")?;
                let span = lhs.span.merge(end);
                lhs = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(lhs),
                        args,
                    },
                    span,
                };
                continue;
            }

            if self.check(&TokenKind::LBrace)
                && !self.no_trailing_closure
                && matches!(
                    &lhs.kind,
                    ExprKind::Call { .. } | ExprKind::Member { .. } | ExprKind::Ident(_)
                )
            {
                let has_param_header = self.peek_has_closure_params();
                let is_call_or_member = matches!(
                    &lhs.kind,
                    ExprKind::Call { .. } | ExprKind::Member { .. }
                );
                if has_param_header || is_call_or_member {
                    let closure = self.parse_trailing_closure()?;
                    let end_span = closure.span;
                    let arg = CallArg {
                        label: None,
                        value: closure,
                        span: end_span,
                    };
                    lhs = match lhs.kind {
                        ExprKind::Call { callee, mut args } => {
                            let sp = lhs.span.merge(end_span);
                            args.push(arg);
                            Expr {
                                kind: ExprKind::Call { callee, args },
                                span: sp,
                            }
                        }
                        _ => {
                            let sp = lhs.span.merge(end_span);
                            Expr {
                                kind: ExprKind::Call {
                                    callee: Box::new(lhs),
                                    args: vec![arg],
                                },
                                span: sp,
                            }
                        }
                    };
                    continue;
                }
            }

            if self.check(&TokenKind::LBracket) {
                self.advance();
                let index = self.parse_expr()?;
                let end = self.expect(&TokenKind::RBracket, "expected `]` after index")?;
                let span = lhs.span.merge(end);
                lhs = Expr {
                    kind: ExprKind::Index {
                        target: Box::new(lhs),
                        index: Box::new(index),
                    },
                    span,
                };
                continue;
            }

            // Optional nil-coalescing operator `??` or `or fail <err>`
            if min_bp <= 1 && self.eat(&TokenKind::QuestionQuestion) {
                let rhs = self.parse_pratt(1)?;
                let span = lhs.span.merge(rhs.span);
                lhs = Expr {
                    kind: ExprKind::Coalesce {
                        opt: Box::new(lhs),
                        fallback: Box::new(rhs),
                    },
                    span,
                };
                continue;
            }
            if min_bp <= 1
                && self.check_kw(Keyword::Or)
                && !self.in_latest_primary
                && matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::Ident(s)) if s == "fail")
            {
                self.advance(); // `or`
                self.advance(); // `fail`
                let err = self.parse_pratt(1)?;
                let span = lhs.span.merge(err.span);
                lhs = Expr {
                    kind: ExprKind::OrFail {
                        expr: Box::new(lhs),
                        err: Box::new(err),
                    },
                    span,
                };
                continue;
            }

            // Infix binary operators
            let Some((op, l_bp, r_bp)) = (match &self.current().kind {
                TokenKind::Keyword(Keyword::Or) if !self.in_latest_primary => Some((BinaryOp::Or, 1, 2)),
                other => infix_binding_power(other),
            }) else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            self.advance();
            let rhs = self.parse_pratt(r_bp)?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
                span,
            };
        }

        Some(lhs)
    }

    fn parse_prefix(&mut self) -> Option<Expr> {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Minus => {
                self.advance();
                let inner = self.parse_pratt(9)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Bang => {
                self.advance();
                let inner = self.parse_pratt(9)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Not,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Read) => {
                self.advance();
                let inner = self.parse_pratt(8)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Ownership {
                        mode: OwnershipMode::Read,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Edit) => {
                self.advance();
                let inner = self.parse_pratt(8)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Ownership {
                        mode: OwnershipMode::Edit,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Take) => {
                self.advance();
                let inner = self.parse_pratt(8)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Ownership {
                        mode: OwnershipMode::Take,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Secret) => {
                self.advance();
                let inner = self.parse_pratt(8)?;
                let span = tok.span.merge(inner.span);
                Some(Expr {
                    kind: ExprKind::Secret(Box::new(inner)),
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Latest) => {
                self.advance();
                let prev = self.in_latest_primary;
                self.in_latest_primary = true;
                let primary = self.parse_pratt(1);
                self.in_latest_primary = prev;
                let primary = primary?;
                self.expect(&TokenKind::Keyword(Keyword::Or), "expected `or` fallback after `latest` expression")?;
                let fallback = self.parse_pratt(1)?;
                let span = tok.span.merge(fallback.span);
                Some(Expr {
                    kind: ExprKind::Latest {
                        expr: Box::new(primary),
                        fallback: Box::new(fallback),
                    },
                    span,
                })
            }
            TokenKind::Keyword(Keyword::Match) => self.parse_match_expr(),
            TokenKind::Keyword(Keyword::If) => self.parse_if_expr(),
            TokenKind::Ident(name) => {
                if name == "fn" && self.peek_next().map(|t| &t.kind) == Some(&TokenKind::LParen) {
                    return self.parse_fn_closure();
                }
                self.advance();
                let is_record_lit = name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    && self.check(&TokenKind::LBrace)
                    && matches!(
                        (self.peek_n(1).map(|t| &t.kind), self.peek_n(2).map(|t| &t.kind)),
                        (Some(TokenKind::RBrace), _) | (Some(TokenKind::Ident(_)), Some(TokenKind::Colon))
                    );
                if is_record_lit {
                    self.advance(); // `{`
                    let mut fields = Vec::new();
                    while !self.check(&TokenKind::RBrace) && !self.is_eof() {
                        let (fname, _) = self.expect_ident("expected field name in record literal")?;
                        self.expect(&TokenKind::Colon, "expected `:` after field name")?;
                        let val = self.parse_expr()?;
                        fields.push((fname, val));
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(&TokenKind::RBrace, "expected `}` closing record literal")?;
                    Some(Expr {
                        kind: ExprKind::RecordLit { name, fields },
                        span: tok.span.merge(end),
                    })
                } else {
                    Some(Expr {
                        kind: ExprKind::Ident(name),
                        span: tok.span,
                    })
                }
            }
            TokenKind::Int { raw, unit } => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Int { raw, unit },
                    span: tok.span,
                })
            }
            TokenKind::Float { raw, unit } => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Float { raw, unit },
                    span: tok.span,
                })
            }
            TokenKind::String(s) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::String(s),
                    span: tok.span,
                })
            }
            TokenKind::Keyword(Keyword::True) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(true),
                    span: tok.span,
                })
            }
            TokenKind::Keyword(Keyword::False) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(false),
                    span: tok.span,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                let end = self.expect(&TokenKind::RParen, "expected `)`")?;
                Some(Expr {
                    kind: ExprKind::Paren(Box::new(inner)),
                    span: tok.span.merge(end),
                })
            }
            TokenKind::Dot => {
                let dot_span = self.advance().span;
                let (name, n_span) = self.eat_name_or_kw().or_else(|| {
                    let tok = self.current();
                    self.diagnostics.push(Diagnostic::error(
                        "E0208",
                        format!("expected enum/variant name after `.`, found `{}`", tok_desc(tok)),
                        tok.span,
                    ));
                    None
                })?;
                Some(Expr {
                    kind: ExprKind::LeadingDot(name),
                    span: dot_span.merge(n_span),
                })
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                while !self.check(&TokenKind::RBracket) && !self.is_eof() {
                    items.push(self.parse_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RBracket, "expected `]`")?;
                Some(Expr {
                    kind: ExprKind::List(items),
                    span: tok.span.merge(end),
                })
            }
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    "E0208",
                    format!("expected expression, found `{}`", tok_desc(&tok)),
                    tok.span,
                ));
                None
            }
        }
    }

    fn peek_has_closure_params(&self) -> bool {
        if !self.check(&TokenKind::LBrace) {
            return false;
        }
        let mut offset = 1usize;
        while let Some(t) = self.peek_n(offset) {
            match &t.kind {
                TokenKind::Keyword(Keyword::In) => return true,
                TokenKind::Ident(_) | TokenKind::Comma => offset += 1,
                _ => return false,
            }
            if offset > 12 {
                return false;
            }
        }
        false
    }

    fn parse_trailing_closure(&mut self) -> Option<Expr> {
        let start = self.expect(&TokenKind::LBrace, "expected `{`")?;
        let mut params = Vec::new();
        if self.peek_has_closure_params() {
            while !self.check_kw(Keyword::In) && !self.is_eof() {
                if let Some((p, _)) = self.eat_name_or_kw() {
                    if p != "_" {
                        params.push(p);
                    } else {
                        params.push("_".to_string());
                    }
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Keyword(Keyword::In), "expected `in` after closure parameters")?;
        }
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            let before = self.pos;
            if let Some(stmt) = self.parse_stmt() {
                stmts.push(stmt);
            } else {
                self.synchronize_stmt();
            }
            self.eat(&TokenKind::Semicolon);
            if self.pos == before && !self.check(&TokenKind::RBrace) && !self.is_eof() {
                self.advance();
            }
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` closing closure")?;
        let sp = start.merge(end);
        Some(Expr {
            kind: ExprKind::Closure {
                params,
                param_types: Vec::new(),
                return_type: None,
                is_fn_syntax: false,
                body: Box::new(Block { stmts, span: sp }),
            },
            span: sp,
        })
    }

    fn parse_fn_closure(&mut self) -> Option<Expr> {
        let start = self.advance().span; // `fn`
        self.expect(&TokenKind::LParen, "expected `(` after `fn`")?;
        let mut params = Vec::new();
        let mut param_types = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.is_eof() {
            if self.eat_kw(Keyword::Edit) || self.eat_kw(Keyword::Read) || self.eat_kw(Keyword::Take) {
                // optional ownership mode
            }
            let (pname, _) = self.expect_ident("expected closure parameter name")?;
            let pty = if self.eat(&TokenKind::Colon) {
                Some(self.parse_type_expr()?)
            } else {
                None
            };
            params.push(pname);
            param_types.push(pty);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "expected `)` closing closure parameters")?;
        let return_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };
        let (body, end) = if self.eat(&TokenKind::FatArrow) {
            let expr = self.parse_expr()?;
            let sp = expr.span;
            (
                Block {
                    stmts: vec![Stmt::Expr { expr, span: sp }],
                    span: sp,
                },
                sp,
            )
        } else {
            let blk = self.parse_block()?;
            let sp = blk.span;
            (blk, sp)
        };
        let sp = start.merge(end);
        Some(Expr {
            kind: ExprKind::Closure {
                params,
                param_types,
                return_type,
                is_fn_syntax: true,
                body: Box::new(body),
            },
            span: sp,
        })
    }

    fn parse_match_expr(&mut self) -> Option<Expr> {
        let start = self.advance().span; // `match`
        let subject = self.parse_header_expr()?;
        self.expect(&TokenKind::LBrace, "expected `{` after `match` subject")?;
        let mut arms = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_eof() {
            let leading_dot = self.eat(&TokenKind::Dot);
            let (mut pattern, p_start) = self.eat_name_or_kw().or_else(|| {
                let tok = self.current();
                self.diagnostics.push(Diagnostic::error(
                    "E0209",
                    format!("expected match pattern, found `{}`", tok_desc(tok)),
                    tok.span,
                ));
                None
            })?;
            let _ = leading_dot;
            while self.eat(&TokenKind::Dot) {
                let (seg, _) = self.eat_name_or_kw().or_else(|| {
                    let tok = self.current();
                    self.diagnostics.push(Diagnostic::error(
                        "E0209",
                        format!("expected enum variant after `.`, found `{}`", tok_desc(tok)),
                        tok.span,
                    ));
                    None
                })?;
                pattern.push('.');
                pattern.push_str(&seg);
            }
            let mut bindings = Vec::new();
            if self.eat(&TokenKind::LParen) {
                while !self.check(&TokenKind::RParen) && !self.is_eof() {
                    let (bname, _) = self.expect_ident("expected pattern binding variable")?;
                    bindings.push(bname);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen, "expected `)` after pattern bindings")?;
            }
            self.expect(&TokenKind::FatArrow, "expected `=>` in match arm")?;
            let body = if self.check(&TokenKind::LBrace) {
                let blk = self.parse_block()?;
                let sp = blk.span;
                Expr {
                    kind: ExprKind::Block(Box::new(blk)),
                    span: sp,
                }
            } else {
                let prev_arm = self.in_match_arm_expr;
                self.in_match_arm_expr = true;
                let expr_res = self.parse_expr();
                self.in_match_arm_expr = prev_arm;
                expr_res?
            };
            let arm_span = p_start.merge(body.span);
            arms.push(MatchArm {
                pattern,
                bindings,
                body,
                span: arm_span,
            });
            self.eat(&TokenKind::Comma);
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` closing `match`")?;
        Some(Expr {
            kind: ExprKind::Match {
                subject: Box::new(subject),
                arms,
            },
            span: start.merge(end),
        })
    }

    fn parse_if_expr(&mut self) -> Option<Expr> {
        let start = self.advance().span; // `if`
        let cond = self.parse_header_expr()?;
        self.expect(
            &TokenKind::LBrace,
            "expected `{` after `if` expression condition",
        )?;
        let then_expr = self.parse_expr()?;
        self.expect(
            &TokenKind::RBrace,
            "expected `}` closing `if` expression branch",
        )?;
        self.expect(
            &TokenKind::Keyword(Keyword::Else),
            "expected `else` in value-returning `if` expression",
        )?;
        let else_expr = if self.check_kw(Keyword::If) {
            self.parse_if_expr()?
        } else {
            self.expect(
                &TokenKind::LBrace,
                "expected `{` after `else` in `if` expression",
            )?;
            let e = self.parse_expr()?;
            self.expect(
                &TokenKind::RBrace,
                "expected `}` closing `else` expression branch",
            )?;
            e
        };
        let span = start.merge(else_expr.span);
        Some(Expr {
            kind: ExprKind::IfExpr {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            },
            span,
        })
    }
}

trait StmtSpan {
    fn span(&self) -> Span;
}

impl StmtSpan for Stmt {
    fn span(&self) -> Span {
        match self {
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
            | Stmt::Expr { span, .. } => *span,
            Stmt::Block(b) => b.span,
        }
    }
}

fn infix_binding_power(kind: &TokenKind) -> Option<(BinaryOp, u8, u8)> {
    match kind {
        TokenKind::PipePipe => Some((BinaryOp::Or, 1, 2)),
        TokenKind::AmpAmp => Some((BinaryOp::And, 2, 3)),
        TokenKind::EqEq => Some((BinaryOp::Eq, 3, 4)),
        TokenKind::BangEq => Some((BinaryOp::Ne, 3, 4)),
        TokenKind::Lt => Some((BinaryOp::Lt, 3, 4)),
        TokenKind::LtEq => Some((BinaryOp::Le, 3, 4)),
        TokenKind::Gt => Some((BinaryOp::Gt, 3, 4)),
        TokenKind::GtEq => Some((BinaryOp::Ge, 3, 4)),
        TokenKind::Plus => Some((BinaryOp::Add, 4, 5)),
        TokenKind::Minus => Some((BinaryOp::Sub, 4, 5)),
        TokenKind::Star => Some((BinaryOp::Mul, 5, 6)),
        TokenKind::Slash => Some((BinaryOp::Div, 5, 6)),
        TokenKind::Percent => Some((BinaryOp::Mod, 5, 6)),
        _ => None,
    }
}

fn tok_desc(tok: &Token) -> String {
    match &tok.kind {
        TokenKind::Eof => "<eof>".to_string(),
        _ => tok.lexeme.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mulk_lexer::tokenize;

    fn parse_src(src: &str) -> ParseResult {
        let sf = SourceFile::new(0, "test.mlk", src);
        let lex = tokenize(&sf);
        assert!(lex.diagnostics.is_empty(), "lex errors: {:?}", lex.diagnostics);
        parse_tokens(&lex.tokens)
    }

    #[test]
    fn parse_first_loop_succeeds() {
        let src = include_str!("../../../examples/first_loop.mlk");
        let res = parse_src(src);
        assert!(res.diagnostics.is_empty(), "parse errors: {:?}", res.diagnostics);
        let module = &res.module;
        assert_eq!(module.path.as_ref().unwrap().path, vec!["robot", "actuator"]);
        assert_eq!(module.imports.len(), 2);
        assert_eq!(module.items.len(), 1);
        match &module.items[0] {
            Item::Task(t) => {
                assert_eq!(t.name, "balanceRobot");
                assert!(t.every.is_some());
                assert_eq!(t.memory.as_deref(), Some("noHeap"));
                assert_eq!(t.allow.as_deref(), Some(&["canBus".into(), "npu0".into(), "radio".into()][..]));
                assert_eq!(t.body.stmts.len(), 9);
            }
            other => panic!("expected Task, got {:?}", other),
        }
    }

    #[test]
    fn parse_hello_succeeds() {
        let src = include_str!("../../../examples/hello.mlk");
        let res = parse_src(src);
        assert!(res.diagnostics.is_empty(), "parse errors: {:?}", res.diagnostics);
    }

    #[test]
    fn pratt_precedence_mul_over_sub() {
        let res = parse_src("func f() { let x = a - b * c }");
        assert!(res.diagnostics.is_empty(), "diags: {:?}", res.diagnostics);
        let dump = dump_module_ast(&res.module);
        assert!(dump.contains("(a - (b * c))"), "dump:\n{}", dump);
    }

    #[test]
    fn error_recovery_reports_multiple_errors_in_one_pass() {
        let src = "task t {\n  let = 1\n  let = 2\n}";
        let res = parse_src(src);
        assert!(res.diagnostics.len() >= 2, "expected >=2 errors, got {:?}", res.diagnostics);
    }

    #[test]
    fn parse_for_bounded_range_and_if_else() {
        let src = r#"
        func step(read x: i32) -> i32 {
            for i in 0..<4 {
                if i == 2 {
                    return x
                } else {
                    return 0
                }
            }
            return x
        }
        "#;
        let res = parse_src(src);
        assert!(res.diagnostics.is_empty(), "diags: {:?}", res.diagnostics);
    }

    #[test]
    fn parse_tensor_and_static_arena_types() {
        let src = r#"
        func infer(read w: Tensor<[4, 16], f16>, edit arena: StaticArena<4096>) -> Tensor<[4, 8], f16>? {
            let x: Tensor<[16, 8], f16> = tensorZeros([16, 8])
            return matmul(w, x)
        }
        "#;
        let res = parse_src(src);
        assert!(res.diagnostics.is_empty(), "diags: {:?}", res.diagnostics);
    }

    #[test]
    fn parse_alpha3_traits_throws_if_let_and_structured_concurrency() {
        let src = r#"
        trait Sensor {
            func sample() -> i64
        }
        record Boxed<T> {
            value: T
        }
        impl Sensor for Boxed {
            func sample() -> i64 memory: noHeap allow: [] {
                return 42
            }
        }
        func checkPort(p: i64) -> i64 throws(Text) allow: [] {
            return p
        }
        func runPipeline(opt: Boxed?, rawPort: i64) -> i64 throws(Text) allow: [console] {
            let port = checkPort(rawPort) or fail "bad_port"
            let x = opt?.value ?? port
            let ch: Channel<i64, limit: 8> = channel(8)
            ch.send(x)
            if let v = ch.recv() {
                within: 10.ms {
                    parallel {
                        { send v to console }
                        { send port to console }
                    }
                }
            }
            supervise {
                race {
                    send x to console
                }
            }
            return x
        }
        "#;
        let res = parse_src(src);
        assert!(res.diagnostics.is_empty(), "diags: {:?}", res.diagnostics);
        let dump = dump_module_ast(&res.module);
        assert!(dump.contains("TraitDecl `Sensor`"));
        assert!(dump.contains("ImplDecl `Boxed`"));
        assert!(dump.contains("or fail"));
        assert!(dump.contains("IfLet v"));
        assert!(dump.contains("Parallel"));
        assert!(dump.contains("Within"));
        assert!(dump.contains("Supervise"));
        assert!(dump.contains("Race"));
    }
}
