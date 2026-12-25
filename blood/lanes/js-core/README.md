# js-core lane

A small JavaScript-subset interpreter written in Blood, as the starting point
of the Cruor JavaScript engine. Package `cruor_js_core`, namespace `js`.

## Modules

| File | Responsibility |
|---|---|
| `value.blood` | `Value` enum, truthiness, conversions, display/number formatting, member get/set, equality |
| `ast.blood` | Syntax tree (`Expr`, `Stmt`, operators), `FuncValue` closure record |
| `lexer.blood` | Hand-written lexer: tokens, strings with escapes, comments, multi-char operators |
| `parser.blood` | Statements, declarations, blocks, functions |
| `parser_expr.blood` | Precedence-climbing expression parser, literals, calls, member access |
| `interp.blood` | Tree-walking interpreter: frame arena, statements, expressions, calls |
| `builtins.blood` | Global environment and host builtins (`print`, `console.log`, `Math`, `String`, `Number`) |
| `js_tests.blood` | Behaviour tests (written first) |

Public surface: `run(src) -> Interp` (with `printed` output), `eval_value`,
`eval_number`, `eval_text`, `eval_bool`.

## Supported subset

- Values: `undefined`, `null`, booleans, numbers (`f64`), strings, arrays,
  plain objects, functions.
- Statements: `var`/`let`/`const`, expression statements, `if`/`else`,
  `while`, `for (init; cond; step)` (any part may be empty), `return`,
  blocks, `break`, `continue`, function declarations.
- Expressions: literals, identifiers, `+ - * / %`, `< <= > >=`,
  `== != === !==`, `&& || !`, unary `-`/`+`, ternary, assignment
  (`x = ...`, `o.x = ...`, `a[i] = ...`), member access `a.b` / `a[b]`,
  calls, function expressions.
- Closures: a closure captures its defining frame; counters share state.
- Globals: `print`/`console.log` (host callback collecting into
  `Interp.printed`), `Math.floor`, `Math.abs`, `String(x)`, `Number(x)`.

## Semantics notes and limitations

- `==` is approximate: it follows JS for numbers, strings, booleans and
  null/undefined, but arrays and objects always compare unequal (they have no
  identity in this model).
- Arrays and objects are **value types** (deep-copied on assignment), not
  references. `var b = a` gives `b` its own copy.
- Environments are an arena of frames that are never reclaimed (no GC).
- Block scoping is not distinguished from function scoping; `const` is not
  enforced. Function declarations are not hoisted.
- Not implemented: `this`, `new`, prototypes, exceptions, `switch`,
  `do/while`, `++`/`--`, compound assignment (`+=`), comma operator, array
  methods (`push`, `map`, ...), string methods/indexing, `typeof`, regexps,
  and dates. `for...in`/`for...of` are absent.
- Numbers are `f64`; `NaN`/`Infinity` formatting and very large integers are
  approximations. Division by zero is not JS-correct.
- Assignment to a deep member path (`o.inner.n = 4`) is accepted by the
  parser but only writes through a single identifier root.

## Running

From this directory:

```sh
export PATH=$HOME/.blood/bin:$PATH
BLOOD_DB=/tmp/opencode/db-js-core BLOOD_JOBS=1 blood load .
BLOOD_DB=/tmp/opencode/db-js-core BLOOD_JOBS=1 blood test
```

Status: 55 tests passing, `blood lint` clean. Files stay under 400 lines.
Integration into `blood/src/` is a follow-up for the owning lane.
