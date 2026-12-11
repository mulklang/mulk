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
  "always",
  "onFail",
  "where",
  "fn",
  "parallel",
  "race",
  "within",
  "supervise",
  "encrypt",
  "with",
  "using",
  "on"
] @keyword

[
  (boolean_literal)
] @constant.builtin

(attribute) @attribute
((line_comment) @comment.documentation
 (#match? @comment.documentation "^///|^//!"))
(line_comment) @comment
(block_comment) @comment
(string_literal) @string
(number_literal) @number
(leading_dot) @constant.builtin
(type_expr (identifier) @type)
(func_decl name: (identifier) @function)
(task_decl name: (identifier) @function)
(trait_decl name: (identifier) @type.definition)
(record_decl name: (identifier) @type.definition)
(enum_decl name: (identifier) @type.definition)
(record_lit type: (identifier) @type)
(cleanup_stmt) @keyword
(type_params (identifier) @type)
(where_clause (identifier) @type)

((identifier) @type.builtin
 (#match? @type.builtin "^(Own|List|Map|Set|TextBuf|Bytes|Lock|ReadWrite|Atomic|Option|Result|TempC|TempF|DeltaC|Kelvin|Muid|Uuid|StaticArena|Channel|Tensor)$"))

((identifier) @function.builtin
 (#match? @function.builtin "^(rtTicks|rtP99JitterNs|rtElapsedNs|rtOverruns|rtLastJitterNs|withinOk|raceWinner|raceCancelled|superviseRestarts|lockMemory|unlockMemory|setFifoPriority|pinCpu|sha3Digest256Hex|fips202SelfTest|mlkem768SelfTest|mlkem768DeriveShared|mldsa65SelfTest|mldsa65SignVerify|mldsa65SignDigest|ctSelect|aeadSeal|declassify)$"))
