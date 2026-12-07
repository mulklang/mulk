module.exports = grammar({
  name: 'mulk',

  extras: $ => [
    /\s/,
    $.line_comment,
    $.block_comment,
  ],

  word: $ => $.identifier,

  rules: {
    source_file: $ => seq(
      optional($.module_decl),
      repeat($.import_decl),
      repeat($._top_item),
    ),

    module_decl: $ => seq('module', $.dot_path),

    import_decl: $ => seq(
      'import',
      choice(
        seq('c', $.string_literal),
        seq($.dot_path, optional(seq('.', '{', sep1($.identifier, ','), optional(','), '}'))),
      ),
    ),

    _top_item: $ => choice(
      $.task_decl,
      $.func_decl,
      $.record_decl,
      $.enum_decl,
      $.test_decl,
      $.route_decl,
    ),

    attribute: $ => seq(
      '@',
      $.identifier,
      optional(seq('(', optional(sep1(choice($.dot_path, $.string_literal, $.identifier, $.number_literal), ',')), ')')),
    ),

    task_decl: $ => seq(
      repeat($.attribute),
      'task',
      field('name', $.identifier),
      optional(seq('(', optional(sep1($.parameter, ',')), ')')),
      optional(seq('->', $.type_expr)),
      repeat($.header_clause),
      $.block,
    ),

    func_decl: $ => seq(
      repeat($.attribute),
      'func',
      field('name', $.identifier),
      '(',
      optional(sep1($.parameter, ',')),
      ')',
      optional(seq('->', $.type_expr, optional(seq(choice('throws', 'or'), $.type_expr)))),
      repeat($.header_clause),
      $.block,
    ),

    test_decl: $ => seq(
      'test',
      field('name', $.string_literal),
      repeat($.header_clause),
      $.block,
    ),

    route_decl: $ => seq(
      repeat($.attribute),
      choice('route', 'endpoint', seq('durable', 'endpoint')),
      $.identifier,
      $.string_literal,
      repeat($.header_clause),
      $.block,
    ),

    parameter: $ => seq(
      optional(choice('read', 'edit', 'take')),
      optional('secret'),
      field('name', $.identifier),
      ':',
      $.type_expr,
    ),

    header_clause: $ => choice(
      seq('every', ':', $._expression),
      seq('within', ':', $._expression),
      seq('memory', ':', $.identifier),
      seq('allow', ':', '[', optional(sep1($._expression, ',')), ']'),
      seq('expose', ':', '[', optional(sep1($._expression, ',')), ']'),
      seq('crypto', ':', $._expression),
      seq('requires', optional(':'), $._expression),
      seq('ensures', optional(':'), $._expression),
    ),

    record_decl: $ => seq(
      repeat($.attribute),
      optional('table'),
      'record',
      field('name', $.identifier),
      '{',
      repeat(choice($.record_ensure, $.record_field)),
      '}',
    ),

    record_field: $ => seq(
      repeat($.attribute),
      field('name', $.identifier),
      ':',
      optional('secret'),
      $.type_expr,
      optional(seq('limit', $._expression, choice('..', '..='), $._expression)),
      optional(seq('=', $._expression)),
      optional(','),
    ),

    record_ensure: $ => seq(
      'ensure',
      $._expression,
      optional(seq('error', ':', $.string_literal)),
      optional(','),
    ),

    enum_decl: $ => seq(
      'enum',
      field('name', $.identifier),
      '{',
      repeat(seq($.identifier, optional(seq('(', sep1($.type_expr, ','), ')')), optional(','))),
      '}',
    ),

    type_expr: $ => seq(
      $.identifier,
      optional(seq('<', sep1($._type_arg, ','), '>')),
      optional('?'),
    ),

    _type_arg: $ => choice(
      $.type_expr,
      $.number_literal,
      seq('[', sep1(choice($.number_literal, $.identifier), ','), ']'),
    ),

    block: $ => seq('{', repeat($._statement), '}'),

    _statement: $ => choice(
      $.let_stmt,
      $.send_stmt,
      $.return_stmt,
      $.for_stmt,
      $.while_stmt,
      $.if_stmt,
      'break',
      'continue',
      $._expression,
    ),

    while_stmt: $ => seq('while', $._expression, $.block),

    let_stmt: $ => seq(
      choice('let', 'var'),
      optional('secret'),
      field('name', $.identifier),
      optional(seq(':', $.type_expr)),
      '=',
      $._expression,
    ),

    send_stmt: $ => seq('send', $._expression, 'to', $._expression),
    return_stmt: $ => prec.right(seq('return', optional($._expression))),

    for_stmt: $ => seq(
      'for',
      $.identifier,
      'in',
      $._expression,
      choice('..<', '..='),
      $._expression,
      $.block,
    ),

    if_stmt: $ => seq(
      'if',
      $._expression,
      $.block,
      optional(seq('else', choice($.if_stmt, $.block))),
    ),

    _expression: $ => choice(
      $.binary_expr,
      $.unary_expr,
      $.latest_expr,
      $.match_expr,
      $.call_expr,
      $.member_expr,
      $.index_expr,
      $.list_expr,
      $.paren_expr,
      $.identifier,
      $.number_literal,
      $.string_literal,
      $.boolean_literal,
    ),

    binary_expr: $ => choice(
      prec.left(1, seq($._expression, choice('??', '||', 'or'), $._expression)),
      prec.left(2, seq($._expression, '&&', $._expression)),
      prec.left(3, seq($._expression, choice('==', '!=', '<', '<=', '>', '>='), $._expression)),
      prec.left(4, seq($._expression, choice('+', '-'), $._expression)),
      prec.left(5, seq($._expression, choice('*', '/', '%'), $._expression)),
    ),

    unary_expr: $ => prec(6, seq(choice('-', '!', 'read', 'edit', 'take', 'secret'), $._expression)),
    latest_expr: $ => prec.right(1, seq('latest', $._expression, 'or', $._expression)),

    match_expr: $ => seq(
      'match',
      $._expression,
      '{',
      repeat(seq($.dot_path, '=>', $._expression, optional(','))),
      '}',
    ),

    call_expr: $ => prec(7, seq($._expression, '(', optional(sep1($.call_arg, ',')), ')')),
    call_arg: $ => choice(seq($.identifier, ':', $._expression), $._expression),
    member_expr: $ => prec(7, seq($._expression, '.', $.identifier)),
    index_expr: $ => prec(7, seq($._expression, '[', $._expression, ']')),
    list_expr: $ => seq('[', optional(sep1($._expression, ',')), ']'),
    paren_expr: $ => seq('(', $._expression, ')'),

    dot_path: $ => sep1($.identifier, '.'),
    identifier: $ => /[\p{XID_Start}_][\p{XID_Continue}]*/,
    boolean_literal: $ => choice('true', 'false'),

    number_literal: $ => token(seq(
      choice(
        /0x[0-9a-fA-F_]+/,
        /0b[01_]+/,
        /0o[0-7_]+/,
        /[0-9][0-9_]*(\.[0-9_]+)?([eE][+-]?[0-9_]+)?/,
      ),
      optional(/\.[A-Za-z][A-Za-z0-9_]*/),
    )),

    string_literal: $ => token(seq('"', repeat(choice(/[^"\\]/, /\\./)), '"')),
    line_comment: $ => token(seq('//', /.*/)),
    block_comment: $ => token(seq('/*', /[^*]*\*+([^/*][^*]*\*+)*/, '/')),
  },
});

function sep1(rule, separator) {
  return seq(rule, repeat(seq(separator, rule)));
}
