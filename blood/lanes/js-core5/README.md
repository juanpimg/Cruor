# Cruor JavaScript engine (`js-core5` lane)

The JavaScript engine of Cruor, written in Blood. It is a tree-walking
interpreter over a hand-written lexer and recursive-descent parser, with an
arena heap for objects and an arena of environment frames for scopes.

Run it from this directory:

```sh
blood load .
blood test
```

(On this machine `/tmp` may be full: also set `TMPDIR` to a directory on a
filesystem with space, e.g. `export TMPDIR=$HOME/.cache/blood/tmp`.)

## Language support

- **Values and operators**: numbers, strings (UTF-16 semantics over UTF-8
  storage), booleans, `null`, `undefined`, arrays, objects, functions;
  arithmetic, comparison, `===`/`==`, `&&`/`||`/`!`, `typeof`, `instanceof`,
  `in`, `delete`, ternary, comma, `++`/`--`, compound assignment.
- **Declarations and scoping**: `var` with function-scope hoisting, `let` and
  `const` with real block scoping, function-declaration hoisting, and
  per-iteration bindings for `for (let ...)` / `for (let x of ...)` (closures
  capture each iteration's value). `var` initializers do not clobber an
  existing hoisted value.
- **Modern syntax**: optional chaining (`a?.b`, `a?.[k]`, `f?.()`), nullish
  coalescing (`??`), logical assignment (`||=`, `&&=`, `??=`), spread in
  calls/arrays/objects, object rest in declarations, shorthand properties,
  getters/setters in object literals and classes, `static` class members.
- **Functions**: declarations and expressions, arrows (lexical `this`),
  closures, default and `...rest` parameters, destructured parameters,
  `arguments`.
- **Classes**: constructors, methods, inheritance via `extends`, `super(...)`
  and `super.m()`, getters/setters, static methods and accessors,
  `instanceof`.
- **Control flow**: `if`, `while`, `do/while`, `for`, `for...in`, `for...of`,
  `switch` with fallthrough, `break`, `continue`, `try/catch/finally`,
  `throw`.
- **Objects and arrays**: property get/set through the prototype chain,
  accessor properties, array `length` semantics, dense arrays.
- **Promises**: `new Promise(executor)` with synchronous resolve/reject,
  `then`/`catch`/`finally`, `Promise.resolve/reject/all/race`, and a
  microtask queue drained at the end of the script (FIFO, breadth first).
- **Templates and regex literals**.
- **Builtins**: `print`, `console.log`, `String`, `Number`, `parseInt`,
  `parseFloat`, `isNaN`, `Error`, `RegExp`, `Map`, `Set`, `Date`, `Promise`,
  `Math` (`floor`, `abs`, `round`, `max`, `min`, `pow`, `sqrt`, `trunc`,
  `sign`), `Object` (`keys`, `entries`, `values`, `assign`,
  `defineProperty`, `create`), `Array` (`isArray`, `from`), `JSON`
  (`parse`, `stringify`), string methods (`charAt`, `charCodeAt`,
  `codePointAt`, `indexOf`, `slice`, `substring`, `replace`, `match`,
  `search`, `split`, `includes`, `startsWith`, `endsWith`, `repeat`,
  `padStart`, `padEnd`, `toUpperCase`, `toLowerCase`, `trim`), array methods
  (`push`, `pop`, `join`, `slice`, `indexOf`, `reverse`, `map`, `filter`,
  `reduce`, `forEach`, `sort`, `splice`, `concat`), number `toFixed`, plus
  the DOM bindings in `js_dom*.blood`.

## Layout

The engine is split by responsibility, each file under the 500-line cap:
`lexer*.blood` (tokens), `parser*.blood` (AST), `ast.blood`, `value.blood`,
`heap.blood` (objects and properties), `interp*.blood` (scopes, statements,
expressions, calls, classes), `builtins*.blood`, `strings.blood` (UTF-16),
`json.blood`, `regex*.blood`, and `js_tests*.blood` (behaviour tests).

## Known limitations

- No temporal dead zone: reading a `let`/`const` before its declaration sees
  the hoisted slot rather than throwing. `const` is not enforced against
  reassignment (it behaves like `let` once initialized).
- No generators, `async`/`await`, modules, labeled statements, `with`,
  `new.target`, or private class fields; no timers (`setTimeout`), so promise
  callbacks only run at end of script.
- Object spread copies stored data values; it does not invoke getters on the
  source. Class fields and computed property names are not parsed.
- Sparse arrays are stored densely (a huge index is capped at
  `MAX_ARRAY_LEN`), and `Object.create(null)` objects still stringify as
  `[object Object]`.
- Positions of string methods are UTF-16 code units; lone surrogates cannot
  be stored in UTF-8 and become U+FFFD.
- `toFixed` supports up to 15 fraction digits; larger requests fall back to
  the default number rendering.
- `Promise.all` handles pending inputs through reactions, but there is no
  unhandled-rejection reporting.

## Garbage collection

Not implemented yet. The heap and the frame arena grow for the lifetime of an
interpreter. A conservative mark-and-sweep at statement boundaries was
considered and rejected for now: the interpreter keeps `Value` handles in
plain Blood locals across nested calls (loop value lists, switch subjects,
callback accumulators), and Blood exposes no stack map or shadow stack, so
those handles cannot be proven reachable. Sweeping them would free live
objects. A safe collector needs an explicit shadow stack (push every `Value`
that must survive a call) or an allocation model that never reuses handles;
until then the README of the engine keeps this limitation rather than
shipping an unsafe collector.
