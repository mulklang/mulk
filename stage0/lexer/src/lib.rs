use mulk_ast::{Diagnostic, SourceFile, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Module,
    Import,
    Task,
    Func,
    Record,
    Enum,
    Let,
    Var,
    Read,
    Edit,
    Take,
    Every,
    Memory,
    Allow,
    Secret,
    Requires,
    Ensures,
    Latest,
    Or,
    Send,
    To,
    If,
    Else,
    Match,
    For,
    In,
    Return,
    True,
    False,
}

impl Keyword {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "module" => Some(Self::Module),
            "import" => Some(Self::Import),
            "task" => Some(Self::Task),
            "func" => Some(Self::Func),
            "record" => Some(Self::Record),
            "enum" => Some(Self::Enum),
            "let" => Some(Self::Let),
            "var" => Some(Self::Var),
            "read" => Some(Self::Read),
            "edit" => Some(Self::Edit),
            "take" => Some(Self::Take),
            "every" => Some(Self::Every),
            "memory" => Some(Self::Memory),
            "allow" => Some(Self::Allow),
            "secret" => Some(Self::Secret),
            "requires" => Some(Self::Requires),
            "ensures" => Some(Self::Ensures),
            "latest" => Some(Self::Latest),
            "or" => Some(Self::Or),
            "send" => Some(Self::Send),
            "to" => Some(Self::To),
            "if" => Some(Self::If),
            "else" => Some(Self::Else),
            "match" => Some(Self::Match),
            "for" => Some(Self::For),
            "in" => Some(Self::In),
            "return" => Some(Self::Return),
            "true" => Some(Self::True),
            "false" => Some(Self::False),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Import => "import",
            Self::Task => "task",
            Self::Func => "func",
            Self::Record => "record",
            Self::Enum => "enum",
            Self::Let => "let",
            Self::Var => "var",
            Self::Read => "read",
            Self::Edit => "edit",
            Self::Take => "take",
            Self::Every => "every",
            Self::Memory => "memory",
            Self::Allow => "allow",
            Self::Secret => "secret",
            Self::Requires => "requires",
            Self::Ensures => "ensures",
            Self::Latest => "latest",
            Self::Or => "or",
            Self::Send => "send",
            Self::To => "to",
            Self::If => "if",
            Self::Else => "else",
            Self::Match => "match",
            Self::For => "for",
            Self::In => "in",
            Self::Return => "return",
            Self::True => "true",
            Self::False => "false",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Keyword(Keyword),
    Ident(String),
    Int { raw: String, unit: Option<String> },
    Float { raw: String, unit: Option<String> },
    String(String),

    // Delimiters
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,

    // Punctuation & Ranges
    Dot,
    DotDot,
    DotDotLt,
    DotDotEq,
    Comma,
    Colon,
    Semicolon,
    At,
    Question,
    QuestionDot,
    QuestionQuestion,
    Arrow,
    FatArrow,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    Bang,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AmpAmp,
    PipePipe,

    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: Span,
}

pub struct LexResult {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn tokenize(source: &SourceFile) -> LexResult {
    let mut lexer = Lexer::new(source.id, &source.src);
    lexer.lex_all();
    LexResult {
        tokens: lexer.tokens,
        diagnostics: lexer.diagnostics,
    }
}

struct Lexer<'a> {
    file_id: u32,
    src: &'a str,
    pos: usize,
    line: usize,
    col: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn new(file_id: u32, src: &'a str) -> Self {
        Self {
            file_id,
            src,
            pos: 0,
            line: 1,
            col: 1,
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        let mut chars = self.src[self.pos..].chars();
        chars.next()?;
        chars.next()
    }

    fn peek_at_bytes(&self, offset_from_pos: usize) -> Option<char> {
        self.src.get(self.pos + offset_from_pos..)?.chars().next()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn make_span(&self, start_pos: usize, start_line: usize, start_col: usize) -> Span {
        Span::new(
            self.file_id,
            start_pos,
            start_line,
            start_col,
            self.pos.saturating_sub(start_pos),
        )
    }

    fn push_token(
        &mut self,
        kind: TokenKind,
        start_pos: usize,
        start_line: usize,
        start_col: usize,
    ) {
        let lexeme = self.src[start_pos..self.pos].to_string();
        let span = self.make_span(start_pos, start_line, start_col);
        self.tokens.push(Token { kind, lexeme, span });
    }

    fn lex_all(&mut self) {
        while !self.is_eof() {
            self.skip_whitespace_and_comments();
            if self.is_eof() {
                break;
            }

            let start_pos = self.pos;
            let start_line = self.line;
            let start_col = self.col;
            let ch = self.peek().unwrap();

            if is_ident_start(ch) {
                self.lex_ident_or_keyword(start_pos, start_line, start_col);
            } else if ch.is_ascii_digit() {
                self.lex_number(start_pos, start_line, start_col);
            } else if ch == '"' {
                self.lex_string(start_pos, start_line, start_col);
            } else {
                self.lex_punct_or_op(start_pos, start_line, start_col);
            }
        }

        let eof_span = Span::new(self.file_id, self.pos, self.line, self.col, 0);
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            lexeme: String::new(),
            span: eof_span,
        });
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            while let Some(c) = self.peek() {
                if c.is_whitespace() {
                    self.advance();
                } else {
                    break;
                }
            }

            if self.src[self.pos..].starts_with("//") {
                self.advance();
                self.advance();
                while let Some(c) = self.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            if self.src[self.pos..].starts_with("/*") {
                let start_pos = self.pos;
                let start_line = self.line;
                let start_col = self.col;
                self.advance();
                self.advance();
                let mut depth = 1usize;

                while depth > 0 && !self.is_eof() {
                    if self.src[self.pos..].starts_with("/*") {
                        depth += 1;
                        self.advance();
                        self.advance();
                    } else if self.src[self.pos..].starts_with("*/") {
                        depth -= 1;
                        self.advance();
                        self.advance();
                    } else {
                        self.advance();
                    }
                }

                if depth > 0 {
                    let span = Span::new(self.file_id, start_pos, start_line, start_col, 2);
                    self.diagnostics.push(
                        Diagnostic::error("E0101", "unterminated block comment `/*`", span)
                            .with_hint("add a matching `*/` to close the comment"),
                    );
                }
                continue;
            }

            break;
        }
    }

    fn lex_ident_or_keyword(&mut self, start_pos: usize, start_line: usize, start_col: usize) {
        self.advance();
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                self.advance();
            } else {
                break;
            }
        }
        let text = &self.src[start_pos..self.pos];
        let kind = match Keyword::from_str(text) {
            Some(kw) => TokenKind::Keyword(kw),
            None => TokenKind::Ident(text.to_string()),
        };
        self.push_token(kind, start_pos, start_line, start_col);
    }

    fn lex_number(&mut self, start_pos: usize, start_line: usize, start_col: usize) {
        // Check radix prefix: 0x, 0b, 0o
        if self.peek() == Some('0') {
            if let Some(prefix) = self.peek_next() {
                if matches!(prefix, 'x' | 'X' | 'b' | 'B' | 'o' | 'O') {
                    self.advance(); // '0'
                    self.advance(); // prefix
                    let radix = match prefix {
                        'x' | 'X' => 16,
                        'b' | 'B' => 2,
                        _ => 8,
                    };
                    let digits_start = self.pos;
                    let mut digit_count = 0usize;
                    while let Some(c) = self.peek() {
                        if c == '_' {
                            self.advance();
                        } else if c.is_digit(radix) {
                            digit_count += 1;
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    if digit_count == 0 {
                        // Consume trailing bad ident chars for clean span
                        while let Some(c) = self.peek() {
                            if is_ident_continue(c) {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        let span = self.make_span(start_pos, start_line, start_col);
                        self.diagnostics.push(
                            Diagnostic::error(
                                "E0104",
                                format!("malformed base-{} integer literal `{}`", radix, &self.src[start_pos..self.pos]),
                                span,
                            )
                            .with_hint("add at least one valid digit after the prefix"),
                        );
                        return;
                    }
                    if let Some(c) = self.peek() {
                        if is_ident_continue(c) {
                            while let Some(bad) = self.peek() {
                                if is_ident_continue(bad) {
                                    self.advance();
                                } else {
                                    break;
                                }
                            }
                            let span = self.make_span(start_pos, start_line, start_col);
                            self.diagnostics.push(
                                Diagnostic::error(
                                    "E0104",
                                    format!("invalid digit in base-{} literal `{}`", radix, &self.src[start_pos..self.pos]),
                                    span,
                                ),
                            );
                            return;
                        }
                    }
                    let _ = digits_start;
                    let raw = self.src[start_pos..self.pos].to_string();
                    let unit = self.try_lex_unit_suffix();
                    self.push_token(TokenKind::Int { raw, unit }, start_pos, start_line, start_col);
                    return;
                }
            }
        }

        // Decimal integer or float
        self.consume_decimal_digits();
        let mut is_float = false;

        // Fractional part: `.` followed immediately by ASCII digit (never `..`)
        if self.peek() == Some('.') {
            if let Some(next) = self.peek_next() {
                if next.is_ascii_digit() {
                    is_float = true;
                    self.advance(); // '.'
                    self.consume_decimal_digits();
                }
            }
        }

        // Exponent part: e/E
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.advance();
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.advance();
            }
            let exp_digits = self.consume_decimal_digits();
            if exp_digits == 0 {
                let span = self.make_span(start_pos, start_line, start_col);
                self.diagnostics.push(
                    Diagnostic::error(
                        "E0104",
                        format!("malformed float exponent in `{}`", &self.src[start_pos..self.pos]),
                        span,
                    )
                    .with_hint("expected one or more digits after exponent `e`"),
                );
                return;
            }
        }

        // Reject stray identifier characters immediately glued to digits without `.`
        if let Some(c) = self.peek() {
            if is_ident_continue(c) {
                while let Some(bad) = self.peek() {
                    if is_ident_continue(bad) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                let span = self.make_span(start_pos, start_line, start_col);
                self.diagnostics.push(
                    Diagnostic::error(
                        "E0104",
                        format!("invalid suffix on numeric literal `{}`", &self.src[start_pos..self.pos]),
                        span,
                    )
                    .with_hint("use a dot before unit suffixes, e.g. `500.us` or `42.0.NmPerRad`"),
                );
                return;
            }
        }

        let raw = self.src[start_pos..self.pos].to_string();
        let unit = self.try_lex_unit_suffix();

        let kind = if is_float {
            TokenKind::Float { raw, unit }
        } else {
            TokenKind::Int { raw, unit }
        };
        self.push_token(kind, start_pos, start_line, start_col);
    }

    fn consume_decimal_digits(&mut self) -> usize {
        let mut count = 0usize;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                count += 1;
                self.advance();
            } else if c == '_' {
                self.advance();
            } else {
                break;
            }
        }
        count
    }

    /// Consumes `.UnitName` when immediately followed by `.` + ASCII alphabetic letter.
    /// Does not consume `..` or `.<non-letter>`.
    fn try_lex_unit_suffix(&mut self) -> Option<String> {
        if self.peek() != Some('.') {
            return None;
        }
        let next = self.peek_at_bytes(1)?;
        if !next.is_ascii_alphabetic() {
            return None;
        }
        self.advance(); // '.'
        let unit_start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.advance();
            } else {
                break;
            }
        }
        Some(self.src[unit_start..self.pos].to_string())
    }

    fn lex_string(&mut self, start_pos: usize, start_line: usize, start_col: usize) {
        if self.src[self.pos..].starts_with("\"\"\"") {
            self.advance();
            self.advance();
            self.advance();
            if self.peek() == Some('\r') {
                self.advance();
            }
            if self.peek() == Some('\n') {
                self.advance();
            }
            let mut raw_body = String::new();
            let mut terminated = false;
            while let Some(c) = self.peek() {
                if self.src[self.pos..].starts_with("\"\"\"") {
                    self.advance();
                    self.advance();
                    self.advance();
                    terminated = true;
                    break;
                }
                raw_body.push(c);
                self.advance();
            }
            if !terminated {
                let span = self.make_span(start_pos, start_line, start_col);
                self.diagnostics.push(
                    Diagnostic::error("E0102", "unterminated multiline string literal", span)
                        .with_hint("add a closing `\"\"\"` delimiter"),
                );
                return;
            }
            // Dedent shared leading indentation cleanly
            let lines: Vec<&str> = raw_body.lines().collect();
            let min_indent = lines
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.len() - l.trim_start().len())
                .min()
                .unwrap_or(0);
            let value = lines
                .iter()
                .map(|l| {
                    if l.len() >= min_indent {
                        &l[min_indent..]
                    } else {
                        l.trim_start()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            self.push_token(TokenKind::String(value), start_pos, start_line, start_col);
            return;
        }
        self.advance(); // opening '"'
        let mut value = String::new();
        let mut terminated = false;

        while let Some(c) = self.peek() {
            if c == '"' {
                self.advance();
                terminated = true;
                break;
            } else if c == '\\' {
                let esc_pos = self.pos;
                let esc_line = self.line;
                let esc_col = self.col;
                self.advance();
                match self.advance() {
                    Some('n') => value.push('\n'),
                    Some('r') => value.push('\r'),
                    Some('t') => value.push('\t'),
                    Some('0') => value.push('\0'),
                    Some('\\') => value.push('\\'),
                    Some('"') => value.push('"'),
                    Some('(') => {
                        value.push('\\');
                        value.push('(');
                    }
                    Some(other) => {
                        let span = self.make_span(esc_pos, esc_line, esc_col);
                        self.diagnostics.push(
                            Diagnostic::error(
                                "E0103",
                                format!("unknown string escape sequence `\\{}`", other),
                                span,
                            )
                            .with_hint("supported escapes: \\n, \\r, \\t, \\0, \\\\, \\\""),
                        );
                    }
                    None => break,
                }
            } else if c == '\n' {
                break;
            } else {
                value.push(c);
                self.advance();
            }
        }

        if !terminated {
            let span = self.make_span(start_pos, start_line, start_col);
            self.diagnostics.push(
                Diagnostic::error("E0102", "unterminated string literal", span)
                    .with_hint("add a closing `\"` on the same line"),
            );
            return;
        }

        self.push_token(TokenKind::String(value), start_pos, start_line, start_col);
    }

    fn lex_punct_or_op(&mut self, start_pos: usize, start_line: usize, start_col: usize) {
        let ch = self.advance().unwrap();
        let kind = match ch {
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            '@' => TokenKind::At,
            '?' => {
                if self.peek() == Some('?') {
                    self.advance();
                    TokenKind::QuestionQuestion
                } else if self.peek() == Some('.') {
                    self.advance();
                    TokenKind::QuestionDot
                } else {
                    TokenKind::Question
                }
            }
            '+' => TokenKind::Plus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '-' => {
                if self.peek() == Some('>') {
                    self.advance();
                    TokenKind::Arrow
                } else {
                    TokenKind::Minus
                }
            }
            '=' => {
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::EqEq
                } else if self.peek() == Some('>') {
                    self.advance();
                    TokenKind::FatArrow
                } else {
                    TokenKind::Eq
                }
            }
            '!' => {
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::BangEq
                } else {
                    TokenKind::Bang
                }
            }
            '<' => {
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::LtEq
                } else {
                    TokenKind::Lt
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::GtEq
                } else {
                    TokenKind::Gt
                }
            }
            '&' => {
                if self.peek() == Some('&') {
                    self.advance();
                    TokenKind::AmpAmp
                } else {
                    let span = self.make_span(start_pos, start_line, start_col);
                    self.diagnostics.push(
                        Diagnostic::error("E0105", "unexpected single `&`; use `&&` for logical AND", span)
                            .with_hint("Mulk uses `read` / `edit` / `take` instead of `&` references"),
                    );
                    return;
                }
            }
            '|' => {
                if self.peek() == Some('|') {
                    self.advance();
                    TokenKind::PipePipe
                } else {
                    let span = self.make_span(start_pos, start_line, start_col);
                    self.diagnostics.push(
                        Diagnostic::error("E0105", "unexpected single `|`; use `||` for logical OR", span),
                    );
                    return;
                }
            }
            '.' => {
                if self.peek() == Some('.') {
                    self.advance();
                    if self.peek() == Some('<') {
                        self.advance();
                        TokenKind::DotDotLt
                    } else if self.peek() == Some('=') {
                        self.advance();
                        TokenKind::DotDotEq
                    } else {
                        TokenKind::DotDot
                    }
                } else {
                    TokenKind::Dot
                }
            }
            other => {
                let span = self.make_span(start_pos, start_line, start_col);
                self.diagnostics.push(Diagnostic::error(
                    "E0100",
                    format!("unexpected character `{}`", other),
                    span,
                ));
                return;
            }
        };

        self.push_token(kind, start_pos, start_line, start_col);
    }
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(src: &str) -> LexResult {
        let sf = SourceFile::new(0, "test.mlk", src);
        tokenize(&sf)
    }

    fn kinds(src: &str) -> Vec<TokenKind> {
        let res = lex(src);
        assert!(res.diagnostics.is_empty(), "unexpected diagnostics: {:?}", res.diagnostics);
        res.tokens
            .into_iter()
            .filter(|t| t.kind != TokenKind::Eof)
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn t01_empty_input() {
        let res = lex("");
        assert!(res.diagnostics.is_empty());
        assert_eq!(res.tokens.len(), 1);
        assert_eq!(res.tokens[0].kind, TokenKind::Eof);
    }

    #[test]
    fn t02_whitespace_only() {
        assert_eq!(kinds("   \n\t\r\n  "), vec![]);
    }

    #[test]
    fn t03_line_comment_skipped() {
        assert_eq!(kinds("// hello world\nlet x = 1"), vec![
            TokenKind::Keyword(Keyword::Let),
            TokenKind::Ident("x".into()),
            TokenKind::Eq,
            TokenKind::Int { raw: "1".into(), unit: None },
        ]);
    }

    #[test]
    fn t04_block_comment_skipped() {
        assert_eq!(kinds("let /* comment */ x = 2"), vec![
            TokenKind::Keyword(Keyword::Let),
            TokenKind::Ident("x".into()),
            TokenKind::Eq,
            TokenKind::Int { raw: "2".into(), unit: None },
        ]);
    }

    #[test]
    fn t05_nested_block_comments() {
        assert_eq!(kinds("/* outer /* inner */ still outer */ 42"), vec![
            TokenKind::Int { raw: "42".into(), unit: None },
        ]);
    }

    #[test]
    fn t06_deeply_nested_block_comments() {
        assert_eq!(kinds("/* 1 /* 2 /* 3 */ 2 */ 1 */ ok"), vec![
            TokenKind::Ident("ok".into()),
        ]);
    }

    #[test]
    fn t07_unterminated_block_comment_error() {
        let res = lex("/* never closed /* nested */");
        assert_eq!(res.diagnostics.len(), 1);
        assert_eq!(res.diagnostics[0].code, "E0101");
    }

    #[test]
    fn t08_keyword_module_import() {
        assert_eq!(kinds("module import"), vec![
            TokenKind::Keyword(Keyword::Module),
            TokenKind::Keyword(Keyword::Import),
        ]);
    }

    #[test]
    fn t09_keyword_declarations() {
        assert_eq!(kinds("task func record enum"), vec![
            TokenKind::Keyword(Keyword::Task),
            TokenKind::Keyword(Keyword::Func),
            TokenKind::Keyword(Keyword::Record),
            TokenKind::Keyword(Keyword::Enum),
        ]);
    }

    #[test]
    fn t10_keyword_ownership() {
        assert_eq!(kinds("let var read edit take"), vec![
            TokenKind::Keyword(Keyword::Let),
            TokenKind::Keyword(Keyword::Var),
            TokenKind::Keyword(Keyword::Read),
            TokenKind::Keyword(Keyword::Edit),
            TokenKind::Keyword(Keyword::Take),
        ]);
    }

    #[test]
    fn t11_keyword_contracts_security() {
        assert_eq!(kinds("every memory allow secret requires ensures"), vec![
            TokenKind::Keyword(Keyword::Every),
            TokenKind::Keyword(Keyword::Memory),
            TokenKind::Keyword(Keyword::Allow),
            TokenKind::Keyword(Keyword::Secret),
            TokenKind::Keyword(Keyword::Requires),
            TokenKind::Keyword(Keyword::Ensures),
        ]);
    }

    #[test]
    fn t12_keyword_control_flow() {
        assert_eq!(kinds("latest or send to if else match for in return"), vec![
            TokenKind::Keyword(Keyword::Latest),
            TokenKind::Keyword(Keyword::Or),
            TokenKind::Keyword(Keyword::Send),
            TokenKind::Keyword(Keyword::To),
            TokenKind::Keyword(Keyword::If),
            TokenKind::Keyword(Keyword::Else),
            TokenKind::Keyword(Keyword::Match),
            TokenKind::Keyword(Keyword::For),
            TokenKind::Keyword(Keyword::In),
            TokenKind::Keyword(Keyword::Return),
        ]);
    }

    #[test]
    fn t13_keyword_bool_literals() {
        assert_eq!(kinds("true false"), vec![
            TokenKind::Keyword(Keyword::True),
            TokenKind::Keyword(Keyword::False),
        ]);
    }

    #[test]
    fn t14_ident_not_keyword_prefix() {
        assert_eq!(kinds("task_id letter orchard allowAll"), vec![
            TokenKind::Ident("task_id".into()),
            TokenKind::Ident("letter".into()),
            TokenKind::Ident("orchard".into()),
            TokenKind::Ident("allowAll".into()),
        ]);
    }

    #[test]
    fn t15_utf8_identifiers() {
        assert_eq!(kinds("θ угол Δt"), vec![
            TokenKind::Ident("θ".into()),
            TokenKind::Ident("угол".into()),
            TokenKind::Ident("Δt".into()),
        ]);
    }

    #[test]
    fn t16_dot_path_tokens() {
        assert_eq!(kinds("std.units.Radians"), vec![
            TokenKind::Ident("std".into()),
            TokenKind::Dot,
            TokenKind::Ident("units".into()),
            TokenKind::Dot,
            TokenKind::Ident("Radians".into()),
        ]);
    }

    #[test]
    fn t17_import_brace_list() {
        assert_eq!(kinds("import hal.{canBus, npu0, radio}"), vec![
            TokenKind::Keyword(Keyword::Import),
            TokenKind::Ident("hal".into()),
            TokenKind::Dot,
            TokenKind::LBrace,
            TokenKind::Ident("canBus".into()),
            TokenKind::Comma,
            TokenKind::Ident("npu0".into()),
            TokenKind::Comma,
            TokenKind::Ident("radio".into()),
            TokenKind::RBrace,
        ]);
    }

    #[test]
    fn t18_plain_int() {
        assert_eq!(kinds("0 42 1_000_000"), vec![
            TokenKind::Int { raw: "0".into(), unit: None },
            TokenKind::Int { raw: "42".into(), unit: None },
            TokenKind::Int { raw: "1_000_000".into(), unit: None },
        ]);
    }

    #[test]
    fn t19_hex_bin_oct_ints() {
        assert_eq!(kinds("0xFF_00 0b1010_0101 0o755"), vec![
            TokenKind::Int { raw: "0xFF_00".into(), unit: None },
            TokenKind::Int { raw: "0b1010_0101".into(), unit: None },
            TokenKind::Int { raw: "0o755".into(), unit: None },
        ]);
    }

    #[test]
    fn t20_int_with_unit_suffix() {
        assert_eq!(kinds("500.us 10.ms 2000.Hz"), vec![
            TokenKind::Int { raw: "500".into(), unit: Some("us".into()) },
            TokenKind::Int { raw: "10".into(), unit: Some("ms".into()) },
            TokenKind::Int { raw: "2000".into(), unit: Some("Hz".into()) },
        ]);
    }

    #[test]
    fn t21_float_plain_and_exponent() {
        assert_eq!(kinds("42.0 3.14159 1.5e-3 2.0E+6"), vec![
            TokenKind::Float { raw: "42.0".into(), unit: None },
            TokenKind::Float { raw: "3.14159".into(), unit: None },
            TokenKind::Float { raw: "1.5e-3".into(), unit: None },
            TokenKind::Float { raw: "2.0E+6".into(), unit: None },
        ]);
    }

    #[test]
    fn t22_float_with_unit_suffix() {
        assert_eq!(kinds("42.0.NmPerRad 40.0.Nm 1.5.Radians"), vec![
            TokenKind::Float { raw: "42.0".into(), unit: Some("NmPerRad".into()) },
            TokenKind::Float { raw: "40.0".into(), unit: Some("Nm".into()) },
            TokenKind::Float { raw: "1.5".into(), unit: Some("Radians".into()) },
        ]);
    }

    #[test]
    fn t23_negative_unit_literal() {
        assert_eq!(kinds("-40.0.Nm"), vec![
            TokenKind::Minus,
            TokenKind::Float { raw: "40.0".into(), unit: Some("Nm".into()) },
        ]);
    }

    #[test]
    fn t24_range_does_not_get_eaten_as_float_or_unit() {
        assert_eq!(kinds("0..<N 1..=10 0..5"), vec![
            TokenKind::Int { raw: "0".into(), unit: None },
            TokenKind::DotDotLt,
            TokenKind::Ident("N".into()),
            TokenKind::Int { raw: "1".into(), unit: None },
            TokenKind::DotDotEq,
            TokenKind::Int { raw: "10".into(), unit: None },
            TokenKind::Int { raw: "0".into(), unit: None },
            TokenKind::DotDot,
            TokenKind::Int { raw: "5".into(), unit: None },
        ]);
    }

    #[test]
    fn t25_malformed_hex_no_digits() {
        let res = lex("0x");
        assert_eq!(res.diagnostics[0].code, "E0104");
    }

    #[test]
    fn t26_malformed_binary_invalid_digit() {
        let res = lex("0b102");
        assert_eq!(res.diagnostics[0].code, "E0104");
    }

    #[test]
    fn t27_malformed_octal_invalid_digit() {
        let res = lex("0o78");
        assert_eq!(res.diagnostics[0].code, "E0104");
    }

    #[test]
    fn t28_malformed_exponent_missing_digits() {
        let res = lex("1.0e");
        assert_eq!(res.diagnostics[0].code, "E0104");
    }

    #[test]
    fn t29_malformed_glued_unit_without_dot() {
        let res = lex("500us");
        assert_eq!(res.diagnostics[0].code, "E0104");
    }

    #[test]
    fn t30_string_basic() {
        assert_eq!(kinds("\"hello mulk\""), vec![
            TokenKind::String("hello mulk".into()),
        ]);
    }

    #[test]
    fn t31_string_escapes() {
        assert_eq!(kinds("\"a\\nb\\tc\\\\\\\"\\r\\0\""), vec![
            TokenKind::String("a\nb\tc\\\"\r\0".into()),
        ]);
    }

    #[test]
    fn t32_string_utf8_content() {
        assert_eq!(kinds("\"🤖 Mulk Δ\""), vec![
            TokenKind::String("🤖 Mulk Δ".into()),
        ]);
    }

    #[test]
    fn t33_unterminated_string_eof() {
        let res = lex("\"abc");
        assert_eq!(res.diagnostics[0].code, "E0102");
    }

    #[test]
    fn t34_unterminated_string_newline() {
        let res = lex("\"abc\ndef\"");
        assert_eq!(res.diagnostics[0].code, "E0102");
    }

    #[test]
    fn t35_invalid_string_escape() {
        let res = lex("\"bad\\q\"");
        assert_eq!(res.diagnostics[0].code, "E0103");
    }

    #[test]
    fn t36_delimiters() {
        assert_eq!(kinds("{ } ( ) [ ]"), vec![
            TokenKind::LBrace,
            TokenKind::RBrace,
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBracket,
            TokenKind::RBracket,
        ]);
    }

    #[test]
    fn t37_punctuation_arrows() {
        assert_eq!(kinds(", : ; ? -> =>"), vec![
            TokenKind::Comma,
            TokenKind::Colon,
            TokenKind::Semicolon,
            TokenKind::Question,
            TokenKind::Arrow,
            TokenKind::FatArrow,
        ]);
    }

    #[test]
    fn t38_arithmetic_operators() {
        assert_eq!(kinds("+ - * / %"), vec![
            TokenKind::Plus,
            TokenKind::Minus,
            TokenKind::Star,
            TokenKind::Slash,
            TokenKind::Percent,
        ]);
    }

    #[test]
    fn t39_comparison_and_logic_operators() {
        assert_eq!(kinds("= == ! != < <= > >= && ||"), vec![
            TokenKind::Eq,
            TokenKind::EqEq,
            TokenKind::Bang,
            TokenKind::BangEq,
            TokenKind::Lt,
            TokenKind::LtEq,
            TokenKind::Gt,
            TokenKind::GtEq,
            TokenKind::AmpAmp,
            TokenKind::PipePipe,
        ]);
    }

    #[test]
    fn t40_single_ampersand_rejected() {
        let res = lex("&x");
        assert_eq!(res.diagnostics[0].code, "E0105");
    }

    #[test]
    fn t41_single_pipe_rejected() {
        let res = lex("a | b");
        assert_eq!(res.diagnostics[0].code, "E0105");
    }

    #[test]
    fn t42_unexpected_character() {
        let res = lex("~");
        assert_eq!(res.diagnostics[0].code, "E0100");
    }

    #[test]
    fn t54_alpha6_at_abi_token() {
        assert_eq!(kinds("@abi(stable)"), vec![
            TokenKind::At,
            TokenKind::Ident("abi".into()),
            TokenKind::LParen,
            TokenKind::Ident("stable".into()),
            TokenKind::RParen,
        ]);
    }

    #[test]
    fn t43_exact_byte_offset_spans_ascii() {
        let res = lex("let x = 500.us");
        assert_eq!(res.tokens[0].span, Span::new(0, 0, 1, 1, 3));
        assert_eq!(res.tokens[1].span, Span::new(0, 4, 1, 5, 1));
        assert_eq!(res.tokens[2].span, Span::new(0, 6, 1, 7, 1));
        assert_eq!(res.tokens[3].span, Span::new(0, 8, 1, 9, 6));
    }

    #[test]
    fn t44_exact_multiline_spans() {
        let res = lex("task a\n  every: 500.us");
        assert_eq!(res.tokens[0].span, Span::new(0, 0, 1, 1, 4));
        assert_eq!(res.tokens[1].span, Span::new(0, 5, 1, 6, 1));
        assert_eq!(res.tokens[2].span, Span::new(0, 9, 2, 3, 5)); // every
        assert_eq!(res.tokens[3].span, Span::new(0, 14, 2, 8, 1)); // :
        assert_eq!(res.tokens[4].span, Span::new(0, 16, 2, 10, 6)); // 500.us
    }

    #[test]
    fn t45_utf8_byte_offset_vs_char_col() {
        // "θ" is 2 UTF-8 bytes
        let res = lex("θ x");
        assert_eq!(res.tokens[0].span, Span::new(0, 0, 1, 1, 2));
        assert_eq!(res.tokens[1].span, Span::new(0, 3, 1, 3, 1));
    }

    #[test]
    fn t46_file_id_preserved_in_spans() {
        let sf = SourceFile::new(7, "robot.mlk", "let a = 1");
        let res = tokenize(&sf);
        assert!(res.tokens.iter().all(|t| t.span.file_id == 7));
    }

    #[test]
    fn t47_comment_inside_line_preserves_col() {
        let res = lex("/* hi */ let");
        assert_eq!(res.tokens[0].span.line, 1);
        assert_eq!(res.tokens[0].span.col, 10);
        assert_eq!(res.tokens[0].span.offset, 9);
    }

    #[test]
    fn t48_multiline_comment_updates_line() {
        let res = lex("/* line1\nline2 */ ok");
        assert_eq!(res.tokens[0].span.line, 2);
        assert_eq!(res.tokens[0].span.col, 10);
    }

    #[test]
    fn t49_named_argument_tokens() {
        assert_eq!(kinds("limit(between: -40.0.Nm, and: 40.0.Nm)"), vec![
            TokenKind::Ident("limit".into()),
            TokenKind::LParen,
            TokenKind::Ident("between".into()),
            TokenKind::Colon,
            TokenKind::Minus,
            TokenKind::Float { raw: "40.0".into(), unit: Some("Nm".into()) },
            TokenKind::Comma,
            TokenKind::Ident("and".into()),
            TokenKind::Colon,
            TokenKind::Float { raw: "40.0".into(), unit: Some("Nm".into()) },
            TokenKind::RParen,
        ]);
    }

    #[test]
    fn t50_encrypt_secret_tokens() {
        assert_eq!(kinds("encrypt(safeForce, using: secret deviceKey)"), vec![
            TokenKind::Ident("encrypt".into()),
            TokenKind::LParen,
            TokenKind::Ident("safeForce".into()),
            TokenKind::Comma,
            TokenKind::Ident("using".into()),
            TokenKind::Colon,
            TokenKind::Keyword(Keyword::Secret),
            TokenKind::Ident("deviceKey".into()),
            TokenKind::RParen,
        ]);
    }

    #[test]
    fn t51_first_loop_full_file_lexes_cleanly() {
        let src = include_str!("../../../examples/first_loop.mlk");
        let sf = SourceFile::new(1, "examples/first_loop.mlk", src);
        let res = tokenize(&sf);
        assert!(res.diagnostics.is_empty(), "diagnostics: {:?}", res.diagnostics);
        assert!(res.tokens.len() > 60);
    }

    #[test]
    fn t52_hello_full_file_lexes_cleanly() {
        let src = include_str!("../../../examples/hello.mlk");
        let sf = SourceFile::new(2, "examples/hello.mlk", src);
        let res = tokenize(&sf);
        assert!(res.diagnostics.is_empty(), "diagnostics: {:?}", res.diagnostics);
    }

    #[test]
    fn t53_alpha3_question_dot_token() {
        assert_eq!(
            kinds("cfg?.port ?? 8080"),
            vec![
                TokenKind::Ident("cfg".into()),
                TokenKind::QuestionDot,
                TokenKind::Ident("port".into()),
                TokenKind::QuestionQuestion,
                TokenKind::Int { raw: "8080".into(), unit: None },
            ]
        );
    }
}
