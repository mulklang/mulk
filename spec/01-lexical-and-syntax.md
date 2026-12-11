# `01` — Lexical Structure & One-Sight Syntax (`v0.1`)

> **Status:** Normative (`0.1.0-alpha-4`) · **Related:** [RFC 0001](rfcs/0001-match-and-enum-syntax.md) · [spec/05](05-arithmetic-and-overflow.md)

---

## 1. Source Encoding, Comments & Lexical Errors

| Construct | Rule | Diagnostic on Violation |
|---|---|---|
| **Encoding** | All `.mlk` files must be valid UTF-8 | `E0100` |
| **Line comments** | `//` through end of line `\n` | — |
| **Module docstrings** | `//!` at module top (documents module purpose, guarantees, capabilities, usage) | — |
| **Item docstrings** | `///` directly above `func`, `task`, `record`, `table record`, `enum`, `trait`, `impl`, fields, or variants (may precede `@` attributes) | — |
| **Block comments** | `/* ... */` **nest arbitrarily** (`/* outer /* inner */ outer */`) | `E0101` (unterminated) |
| **Strings** | Double-quoted UTF-8; valid escapes: `\n`, `\r`, `\t`, `\0`, `\\`, `\"` | `E0102` (unterminated), `E0103` (bad escape) |
| **Single `&`** | Logical AND must be `&&` | `E0105` |

### 1.1 Doc Comment Standard

Doc comments are Markdown. `mulk doc` renders them, `mulk-lsp` shows them on hover, and CI enforces the rules below on `std/` and `compiler/`.

1. **Every `.mlk` file starts with a `//!` header** naming the module and saying what it is for in one line, for example ``//! `std.net.auth` — HS256 and RS256 JWT signing and verification.``
2. **Every public item has a `///` summary**: one sentence, present tense, ending with a period (`Signs a token.`, not `This function signs`).
3. **Optional sections follow the summary**, each a level-1 heading inside the comment, in this order:

| Section | Write it when | `mulk doc --check` |
|---|---|---|
| `# Parameters` | A parameter's meaning or valid range is not obvious from its name and type | — |
| `# Returns` | The result encodes status (`1`/`0`, `-1` on failure) or has a format | — |
| `# Errors` | The function is `throws(...)`: list each failure and when it happens | **Required** for `throws` functions |
| `# Traps` | A runtime trap is possible (overflow, out-of-bounds, failed `requires:`) | — |
| `# Security` | Any parameter is `secret`, or the item is `@declassifies`: say what stays secret and what becomes public | **Required** for `secret` parameters |
| `# Example` | Almost always: a complete program in a ` ```mulk ` block | Checked by `mulk doc --test` |

4. **Do not repeat the signature in prose.** Capabilities (`allow:`), memory policy, timing budgets and `secret` markers are rendered from the code by `mulk doc`, so they can never drift.
5. **Examples are complete modules** (`module demo.x`, imports, then `func` or `test` items). `mulk doc --test` type-checks every ` ```mulk `, ` ```mlk ` and bare ` ``` ` block in an `# Example` section. Tag a block ` ```mulk,ignore ` or ` ```text ` to skip it.

## 2. Identifiers, Keywords & Literals

- **Identifiers:** Start with `_` or a Unicode alphabetic character, followed by `_` or Unicode alphanumeric characters.
- **Keywords:** The core keywords defined in `spec/00-constitutional-laws.md` are reserved in declaration and statement positions. Member names after `.` and named argument labels (`label: expr`) may reuse keyword spellings (e.g., `using: key`, `from: FrameA`, `to: FrameB`).
- **Numeric literals:** Decimal (`500`, `1_000`), hex (`0xFF_00`), binary (`0b1010`), octal (`0o755`), and decimal floats with optional scientific exponent (`1.5e-3`). Malformed base-N literals report `[E0104]`. Typed literal out-of-range checks report `[E0308]` ([spec/05](05-arithmetic-and-overflow.md)).
- **Unit suffixes:** Numeric literals immediately followed by `.` + unit suffix attach compile-time dimensional or affine units (`500.us`, `42.0.NmPerRad`, `25.0.degC`). Range operators (`0..<N`, `0..=N`) are never lexed as unit suffixes.

## 3. Core Grammar (`v0.1`, Multi-Error Recovery `[E0200]`–`[E0210]`)

```ebnf
Module      := ModuleDecl? ImportDecl* TopItem* ;
ModuleDecl  := "module" DotPath ;
ImportDecl  := ( "@wcet" "(" "ns" ":" IntLit ")" )?
               "import" ( "c" StringLit | DotPath ( "." "{" IdentList "}" )? ) ;
DotPath     := Ident ( "." Ident )* ;

TopItem     := TaskDecl | FuncDecl | RecordDecl | TableDecl | EnumDecl
             | TraitDecl | ImplDecl | TestDecl ;

TaskDecl    := "task" Ident TaskHeader* Block ;
TaskHeader  := "every" ":" Expr
             | "memory" ":" Ident
             | "allow" ":" "[" IdentList? "]"
             | "requires" ":"? Expr
             | "ensures" ":"? Expr ;

FuncDecl    := "func" Ident "(" ParamList? ")" ( "->" TypeExpr ( "throws" "(" TypeExpr ")" )? )?
               FuncHeader* Block ;
Param       := ( "read" | "edit" | "take" )? "secret"? Ident ":" TypeExpr ;

RecordDecl  := ( "@" Ident ( "(" ArgList ")" )? )* "record" Ident "{" FieldDecl* "}" ;
EnumDecl    := "enum" Ident "{" ( Ident ( "(" TypeExprList ")" )? ","? )* "}" ;

Block       := "{" Stmt* "}" ;
Stmt        := ( "let" | "var" ) "secret"? Ident ( ":" TypeExpr )? "=" Expr
             | "send" Expr "to" Expr
             | "return" Expr?
             | "for" Ident "in" Expr ( "..<" | "..=" ) Expr Block
             | "while" Expr Block
             | "break" | "continue"
             | "if" "let" Ident "=" Expr Block ( "else" Block )?
             | "if" Expr Block ( "else" ( IfStmt | Block ) )?
             | ( "parallel" | "race" | "supervise" ) Block
             | "within" ":" Expr Block
             | Expr ( "=" Expr )? ;
```

## 4. Operator Precedence (Lowest to Highest)

1. `||` (logical OR) · `or fail` error propagation (`[E0319]` outside `throws`)
2. `&&` (logical AND)
3. `==`, `!=`, `<`, `<=`, `>`, `>=` (comparisons; require identical types & dimensions)
4. `+`, `-` (checked additive arithmetic; `[E0310]`/`[E0311]` on unit mismatch)
5. `*`, `/`, `%` (checked multiplicative arithmetic; trap on `/ 0` and `INT64_MIN / -1`)
6. Prefix: `-`, `!`, `read`, `edit`, `take`, `secret`, `latest ... or ...`, `match ... { ... }`
7. Postfix: `.member`, `(args...)`, `[index]`

## 5. Canonical Formatting (`mulk fmt`)

- Every source file has a single canonical AST-driven formatting emitted by `mulk fmt` and checked in CI via `mulk fmt --check`.
- `match` arms follow [RFC 0001](rfcs/0001-match-and-enum-syntax.md) (newline or comma arms in source, canonical formatting on `mulk fmt`).
