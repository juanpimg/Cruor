# js-core2: JavaScript subset interpreter in Blood

A tree-walking interpreter for a useful subset of JavaScript, written in
Blood as part of the Cruor-to-Blood migration. It is a library package: the
host embeds it through `run(src) -> Interp` and reads `Interp.printed` (host
output), `Interp.last` (last expression value) and `Interp.error` (uncaught
throw). Convenience entry points are `eval_value`, `eval_number`, `eval_text`
and `eval_bool`.

Run it with:

```sh
blood load .
blood test
```

## Layout

| File | Responsibility |
|---|---|
| `value.blood` | `Value` enum, primitives, number formatting, IEEE helpers |
| `heap.blood` | Object arena, property get/set, prototype chain, string helpers |
| `values_ops.blood` | Heap-aware conversions, equality, rendering |
| `ast.blood` | Syntax tree |
| `lexer.blood` | Tokens |
| `parser.blood` | Statements and declarations |
| `parser_expr.blood` | Expressions (precedence climbing) |
| `interp.blood` | Interpreter state, environments, statement execution, entry points |
| `interp_flow.blood` | `switch`, `try/catch/finally` |
| `interp_expr.blood` | Expression evaluation, calls, constructors, operators |
| `builtins.blood` | Native builtins and string/array methods |
| `builtins_globals.blood` | Global object and prototype installation |
| `js_tests*.blood` | 153 behaviour tests (the original 55 plus the new suites) |

## Semantics

- **References.** Arrays, objects and functions live in the interpreter heap
  (`Interp.heap`) and are referenced by a `u64` handle. Assignment, arguments
  and closure capture copy the handle, so all holders alias the same object:
  `let a = [1]; let b = a; b[0] = 2; a[0]` is `2`.
- **Identity.** `===` and `==` compare object handles, so two separately
  created arrays are never equal and `a === b` is true exactly when they are
  the same object. `NaN` is unequal to everything, including itself.
- **Prototypes.** Every heap entry has an optional prototype handle. Lookup
  walks the chain (depth-limited): `Object.prototype` (handle 0),
  `Array.prototype` (1, inheriting 0), `Function.prototype` (2, inheriting 0).
  Object literals inherit `Object.prototype`, arrays `Array.prototype`,
  functions `Function.prototype`. Functions get a fresh `prototype` object
  with `constructor` pointing back; `new` builds instances from it.
- **`this` and `new`.** A method call binds `this` to the receiver; `new f()`
  creates an instance, runs `f` with it as `this`, and keeps the instance
  unless the constructor returns an object.
- **Exceptions.** Throwing unwinds through Blood's `fails { JsError }`
  channel. `try/catch/finally` runs the finalizer on every path; a flow or
  throw from the finalizer overrides the pending one. Uncaught throws land in
  `Interp.error`.
- **Environments.** Frames live in an arena with parent links; closures
  capture frame ids. Frames are never reclaimed.
- **Numbers.** `f64` throughout: `NaN`, `Infinity`, `-Infinity`, division by
  zero and the sign of `%` follow JavaScript. `-0` formats as `0`.
- **Truthiness.** `undefined`, `null`, `false`, `0`, `NaN` and `""` are falsy;
  objects, arrays and functions are always truthy.

## Supported syntax

`var`/`let`/`const`, blocks, `if`/`else`, `while`, `do...while`,
`for(;;)`, `switch`/`case`/`default` with fallthrough, `break`, `continue`,
`return`, `throw`, `try`/`catch` (optional binding)/`finally`, function
declarations and expressions, closures, `this`, `new`, array/object literals,
member and bracket access, calls, `typeof`, unary `+ - !`, prefix and postfix
`++`/`--`, compound assignment (`+= -= *= /= %=`), the comma operator,
ternaries, `&& ||`, and the usual arithmetic/comparison/equality operators.

## Builtins

Globals: `print`, `console.log`, `Math.{floor,abs,round,max,min}`, `String`,
`Number`, `parseInt`, `parseFloat`, `isNaN`, `Error`, `Object.keys`,
`Array.isArray`, `NaN`, `Infinity`.

Strings: `length`, numeric indexing, `charAt`, `indexOf`, `slice`,
`toUpperCase`, `toLowerCase`, `trim`, `split`, `includes`, `toString`.

Arrays: `length` (read and write, dense), `push`, `pop`, `join`, `slice`,
`indexOf`, `reverse`, `toString`.

Objects: `hasOwnProperty`, `toString`.

## Known gaps

- **No garbage collector.** Heap entries and environment frames live for the
  whole interpreter lifetime; long-running scripts grow memory.
- **Text is UTF-8 bytes.** `length`, indices and `slice` count bytes/scalars,
  not UTF-16 code units; `charAt`/`slice` are boundary-safe but non-ASCII
  positions differ from JavaScript. Case conversion is ASCII-only.
- **Numbers.** No exponent or hex literals (`.5`, `1e3`, `0x10`); formatting
  of very large magnitudes and tiny fractions is approximate. No bitwise
  operators, shifts or unsigned conversion.
- **Arrays are dense** and capped at 1,000,000 slots; assigning a huge index
  or length is clamped. No holes, `splice`, `concat`, `map`, `filter`,
  `forEach`, `sort`, `reduce`.
- **No property descriptors** (getters/setters), no `delete`, `in`,
  `instanceof`, `void`, `arguments`, `label`/`goto`, `for...in`, `for...of`,
  `class`, arrow functions, template literals, regular expressions or
  generators.
- **Scoping is simplified.** No hoisting (a function is defined when its
  declaration executes), no block scope for `let`/`const` (catch creates a
  frame), `const` may be reassigned.
- **No automatic semicolon insertion rules**: `return` followed by a newline
  still parses the next expression as its operand.
- **Plain calls bind `this` to `undefined`**, not the global object.
- **Property order** is insertion order; `Object.keys` on functions also lists
  non-enumerable internals (`prototype`, `name`).
- **Duplicate object-literal keys** keep the first value on read.
- **`Error`** objects are plain `{ name, message }` with no stack or subclass
  behaviour; `toString` falls back to `Object.prototype`.
- No `Date`, `JSON`, `RegExp`, typed arrays, `Map`/`Set`, promises or modules.
