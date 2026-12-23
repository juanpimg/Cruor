# js-core3: a JavaScript subset interpreter in Blood

A tree-walking JavaScript interpreter written in Blood, part of the Cruor
engine migration. It covers the language core (expressions, statements,
functions, closures, prototypes, exceptions) plus classes, arrows, templates,
for-in/of, property accessors and JSON.

Run it:

```sh
export PATH=$HOME/.blood/bin:$PATH
BLOOD_DB=/tmp/opencode/db-js-core3 blood load .
BLOOD_DB=/tmp/opencode/db-js-core3 blood test
```

269 tests (`js_tests*.blood`), all green.

## Layout

| File | Role |
|---|---|
| `lexer.blood` | Tokens, string/template scanning, `\uXXXX`/`\xXX` escapes |
| `ast.blood` | Syntax tree (`Expr`, `Stmt`, operators, class methods) |
| `parser*.blood` | Recursive descent + precedence climbing |
| `value.blood` | `Value` enum and `Builtin` host functions |
| `heap.blood` | Object arena, property slots, prototypes, member access |
| `strings.blood` | UTF-16 code-unit views and escape cooking |
| `interp*.blood` | Environments, statements, expressions, classes |
| `builtins*.blood` | Global objects, prototype methods, JSON |
| `js_tests*.blood` | Behaviour tests, written before the implementation |

## UTF-16 string semantics

JavaScript strings are sequences of UTF-16 code units: `.length` counts
units, indices address units, and an astral character is a surrogate pair.
Blood's `str` is UTF-8, so `strings.blood` converts on demand
(`utf16_len`, `utf16_units`, `from_utf16`, `utf16_slice`, `utf16_index_of`):
length, indexing, `slice`, `substring`, `charAt`, `charCodeAt`,
`codePointAt`, `indexOf` and `padStart`/`padEnd` all count code units, and
`"\uD83D\uDE00".length === 2`.

Representation note: the interpreter stores strings as UTF-8 `str` rather
than a heap handle to `Vec<u16>`, and materializes the code-unit view at the
operation boundary. Observable behaviour matches for well-formed text; a
lone surrogate (e.g. slicing between the halves of a pair) cannot exist in
UTF-8 and becomes U+FFFD.

## Supported JavaScript

- Values: undefined, null, booleans, numbers (f64), strings, arrays, plain
  objects, functions (declarations, expressions, arrows with lexical `this`
  and `arguments`), `new`, prototypes, `instanceof`, `in`, `delete`.
- Statements: `var/let/const` (simple destructuring of identifiers),
  blocks, `if`, `while`, `do/while`, `for`, `for...in`, `for...of`,
  `switch`, `try/catch/finally`, `throw`, `return`, `break`, `continue`,
  `class` (constructor, methods, `extends`, `super(...)`, `super.m()`).
- Expressions: arithmetic, comparison, strict/loose equality, logical
  operators, ternary, comma, assignment and compound assignment,
  `++`/`--`, `typeof`, `delete`, member access, calls, template literals.
- Objects: prototype chains, `Object.keys`, `Object.create`,
  `Object.defineProperty` with `get`/`set`/`value`, getters/setters invoked
  with the receiver as `this`.
- Arrays: `push`, `pop`, `join`, `slice`, `indexOf`, `reverse`, `map`,
  `filter`, `reduce`, `forEach`, `sort` (string order by default, comparator
  callback), `splice`, `concat`, `toString`.
- Strings: `length`, indexing, `charAt`, `charCodeAt`, `codePointAt`,
  `indexOf`, `slice`, `substring`, `replace` (first match, string pattern),
  `padStart`, `padEnd`, `toUpperCase`, `toLowerCase` (ASCII), `trim`,
  `split`, `includes`.
- `JSON.parse` / `JSON.stringify` over the value subset; `Math` basics;
  `parseInt`, `parseFloat`, `isNaN`; `Error`; `print`/`console.log`.

## Remaining gaps

- Regular expressions, `Date`, `Promise`/async, generators, spread/rest,
  optional chaining, nullish coalescing, labeled statements, `with`,
  `eval`, `Symbol`, `BigInt`, `Map`/`Set` objects.
- Block scoping: `var`, `let` and `const` all bind in the current frame;
  closures capture whole frames (no per-iteration bindings).
- Destructuring only in `var/let/const` with simple identifier patterns;
  no defaults, rest, nested patterns or destructuring parameters.
- Classes: no static members, field initializers, private fields, getters
  in class bodies, or `super` property writes. Object literals support
  method shorthand but not `get`/`set` keys.
- Strings are UTF-8 internally (see above); `split('')` splits code points,
  case mapping is ASCII-only, and no `replace` callback/regex or
  `match`/`search`/`repeat`.
- Array `sort` is an insertion sort; no `find`, `every`, `some`, `flat`,
  `includes`, `keys`/`values`/`entries`.
- `for...in` enumerates own properties only; properties have no
  enumerable/writable/configurable attributes (descriptors only store
  get/set/value).
- JSON parse errors yield `undefined` instead of throwing; stringify ignores
  `toJSON`, replacers, indentation and does not call getters.
- No automatic semicolon insertion subtleties (line breaks are not
  significant in `return`), no hex/octal/binary or exponent number
  literals in source, string escapes cover `\n \t \r \uXXXX \xXX` and the
  default "copy the character" rule.

## GC design note (not implemented)

The heap is a flat arena (`Vec<HeapObj>`) addressed by `u64` handles;
nothing is ever reclaimed today, and environment frames are an arena too.
The intended collector is mark-and-sweep:

1. **Roots:** bindings of all reachable environment frames (global frame,
   the current call chain, and every frame captured by a live function),
   plus every `Value` held on the interpreter stack while a statement runs.
2. **Mark:** traverse from each root `Value.Obj(handle)`, following object
   `props` (data values, getters/setters), array `items`, `proto` links,
   and function `env` frames plus `super_val`; mark each visited handle.
3. **Sweep:** drop unmarked heap entries and compact the arena (or keep a
   free list with generation counters so stale handles are detected).

It is deferred because a tree-walking interpreter keeps intermediate
`Value`s in Blood locals and temporaries that a collector cannot see.
Freeing an object still referenced by an intermediate value would be
unsound. A safe implementation needs a shadow stack that every `eval`,
`call` and `exec` boundary registers its live values with (or conservative
stack scanning), after which marking and sweeping can run at allocation
points. Frame arenas additionally need a liveness pass over escaping
closures before they can be truncated on return.
