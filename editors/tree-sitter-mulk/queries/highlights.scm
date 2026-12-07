[
  "module",
  "import",
  "table",
  "task",
  "func",
  "test",
  "route",
  "endpoint",
  "durable",
  "record",
  "enum",
  "let",
  "var",
  "read",
  "edit",
  "take",
  "every",
  "memory",
  "allow",
  "secret",
  "requires",
  "ensures",
  "expose",
  "crypto",
  "latest",
  "or",
  "send",
  "to",
  "if",
  "else",
  "match",
  "for",
  "while",
  "break",
  "continue",
  "in",
  "return",
  "trait",
  "impl",
  "throws",
  "fail",
  "parallel",
  "race",
  "within",
  "supervise",
  "encrypt",
  "with",
  "on"
] @keyword

[
  (boolean_literal)
] @constant.builtin

(attribute) @attribute
(line_comment) @comment
(block_comment) @comment
(string_literal) @string
(number_literal) @number
(type_expr (identifier) @type)
(func_decl name: (identifier) @function)
(task_decl name: (identifier) @function)
(record_decl name: (identifier) @type.definition)
(enum_decl name: (identifier) @type.definition)
