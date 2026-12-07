# `01` — Lexical Structure & One-Sight Syntax (`v0.1`)

## 1. Source Encoding & Comments

- All `.mlk` source files must be valid UTF-8.
- Line comments start with `//` and run to `\n`.
- Block comments start with `/*` and end with `*/`, and **nest arbitrarily** (`/* outer /* inner */ outer */`). Unterminated block comments report `[E0101]`.

## 2. Identifiers & Keywords

- Identifiers start with `_` or a Unicode alphabetic character, followed by `_` or Unicode alphanumeric characters.
- The 29 core keywords defined in `spec/00-constitutional-laws.md` are reserved in declaration and statement position.
- Member names after `.` and named argument labels (`label: expr`) may reuse keyword spellings (e.g. `between: -40.0.Nm, and: 40.0.Nm`).

## 3. Literals & Unit Suffixes

- **Integers:** Decimal (`500`, `1_000`), hex (`0xFF_00`), binary (`0b1010`), octal (`0o755`).
- **Floats:** Decimal with fractional part (`42.0`) and optional scientific exponent (`1.5e-3`).
- **Unit-Suffixed Literals:** Any numeric literal immediately followed by `.` and an ASCII alphabetic unit identifier attaches a compile-time dimensional unit (`500.us`, `42.0.NmPerRad`, `-40.0.Nm`). Range operators (`0..<N`, `1..=10`) are never lexed as unit suffixes.
- **Strings:** Double-quoted UTF-8 strings supporting `\n`, `\r`, `\t`, `\0`, `\\`, `\"`.

## 4. EBNF Grammar (`v0.1` Core)

```ebnf
Module      := ModuleDecl? ImportDecl* TopItem* ;
ModuleDecl  := "module" DotPath ;
ImportDecl  := "import" ( "c" StringLit | DotPath ( "." "{" IdentList "}" )? ) ;
DotPath     := Ident ( "." Ident )* ;

TopItem     := TaskDecl | FuncDecl | RecordDecl | EnumDecl ;

TaskDecl    := "task" Ident TaskHeader* Block ;
TaskHeader  := "every" ":" Expr
             | "memory" ":" Ident
             | "allow" ":" "[" IdentList? "]"
             | "requires" ":"? Expr
             | "ensures" ":"? Expr ;

FuncDecl    := "func" Ident "(" ParamList? ")" ( "->" TypeExpr )? FuncHeader* Block ;
Param       := ( "read" | "edit" | "take" )? "secret"? Ident ":" TypeExpr ;

RecordDecl  := "record" Ident "{" ( Ident ":" TypeExpr ","? )* "}" ;
EnumDecl    := "enum" Ident "{" ( Ident ( "(" TypeExprList ")" )? ","? )* "}" ;

Block       := "{" Stmt* "}" ;
Stmt        := ( "let" | "var" ) "secret"? Ident ( ":" TypeExpr )? "=" Expr
             | "send" Expr "to" Expr
             | "return" Expr?
             | "for" Ident "in" Expr ( "..<" | "..=" ) Expr Block
             | "if" Expr Block ( "else" ( IfStmt | Block ) )?
             | Expr ( "=" Expr )? ;
```

## 5. Operator Precedence (Lowest to Highest)

1. `||` (logical OR)
2. `&&` (logical AND)
3. `==`, `!=`, `<`, `<=`, `>`, `>=` (comparisons)
4. `+`, `-` (additive)
5. `*`, `/`, `%` (multiplicative)
6. Prefix: `-`, `!`, `read`, `edit`, `take`, `secret`, `latest ... or ...`
7. Postfix: `.member`, `(args...)`, `[index]`
