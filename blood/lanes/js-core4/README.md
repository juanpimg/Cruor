# js-core4: the JavaScript subset interpreter in Blood

The fourth slice of the JavaScript engine written in Blood. It starts from
the js-core3 interpreter and adds the pieces a script-heavy page needs next:

- a **regular expression engine** (backtracking, with a step budget) plus
  `RegExp`, regex literals, `test`/`exec`, and String `match`/`search`/
  `replace` with regexes;
- **function features**: default parameters, rest parameters, spread in calls
  and array literals, and destructuring in parameters;
- **builtins**: `Map`, `Set` (reference semantics through the heap) and a UTC
  `Date` with a host-fixed clock;
- **Promise plumbing**: a microtask queue drained at the end of the script,
  with `Promise.resolve`/`reject`/`then`/`catch`.

## Run it

```sh
export PATH=$HOME/.blood/bin:$PATH
BLOOD_DB=/tmp/opencode/db-js-core4 BLOOD_JOBS=1 blood load .
BLOOD_DB=/tmp/opencode/db-js-core4 BLOOD_JOBS=1 blood test
```

368 tests, all green (99 of them added by this lane).

## Layout

| File | Role |
|---|---|
| `value.blood`, `heap.blood`, `values_ops.blood` | Runtime values, the heap arena (arrays, objects, functions, regex, Map/Set/Date/Promise state), conversions |
| `ast.blood`, `lexer*.blood`, `parser*.blood` | Syntax tree, lexer (incl. regex literals), recursive-descent parser (incl. parameter lists) |
| `interp.blood`, `interp_expr.blood`, `interp_flow.blood`, `interp_class.blood` | Environments, statements, expressions, control flow, classes |
| `regex.blood`, `regex_class.blood`, `regex_compile.blood`, `regex_match.blood` | Pattern AST and parser, class ranges, backtracking program compiler, matcher |
| `builtins*.blood` | Native methods and globals: strings, arrays, objects, regex, collections, date, promise, JSON |
| `strings.blood` | UTF-16 code-unit helpers over Blood's UTF-8 strings |
| `json.blood` | JSON.parse / JSON.stringify |
| `js_tests*.blood` | Behaviour tests, written before the implementation |
| `dom.blood`, `dom_shim.blood` | Lane scaffolding: the shared DOM type and a no-op DOM-builtin hook (the real bridge lives in the js-dom lane) |

## Supported

- **Regex**: literals `/p/flags`, `new RegExp(p, f)`, `test`, `exec`
  (groups, `index`, `input`, `lastIndex` for `g`), `source`, `flags`,
  String `match`, `search`, `replace` (string and function replacements).
  Syntax: literals, `.`, classes `[...]`/`[^...]`, `\d \D \w \W \s \S \b \B`,
  escapes (`\n \r \t \f \v \0 \xHH \uHHHH`), groups `( )` and `(?: )`,
  alternation, greedy and lazy `* + ? {n} {n,} {n,m}`, anchors `^ $`, flags
  `g`, `i`, `m`. Matching is over UTF-16 code units with a 200k-step budget.
- **Functions**: `f(a, b = 1, ...rest)`, defaults evaluated in the callee
  scope in order, spread in calls (`f(...xs)`) and array literals
  (`[...xs]`), parameter destructuring (`function f({a, b})`,
  `([x, y]) => ...`) with defaults on the whole pattern.
- **Map/Set**: `new Map()`, `new Map([[k, v], ...])`, `get/set/has/delete/
  clear/keys/values/entries/forEach/size`; `new Set([...])`,
  `add/has/delete/clear/values/forEach/size`; `for...of` iterates Map
  entries and Set values; keys compare with strict equality (objects by
  heap identity).
- **Date**: `new Date()`, `new Date(ms)`, `new Date(isoText)`,
  `new Date(y, m, d[, h, mi, s, ms])`, `Date.now()` (the interpreter clock),
  `getTime`, `valueOf`, `getFullYear`, `getMonth`, `getDate`, `getDay`,
  `getHours`, `getMinutes`, `getSeconds`, `getMilliseconds`, `toISOString`,
  `toString`, `getTimezoneOffset` (always 0). Fields are UTC.
- **Promise**: `Promise.resolve(v)` (returns `v` itself for promises),
  `Promise.reject(v)`, `p.then(onOk, onErr)`, `p.catch(onErr)`, chaining,
  adoption of returned promises, and throws turning into rejections.
- The existing subset: values and reference semantics, prototypes, classes
  with `extends`/`super`, closures, exceptions, JSON, UTF-16 string
  semantics, template literals, arrow functions, `for...in`/`for...of`.

## Remaining gaps

- **Regex**: lookahead `(?=...)`/`(?!...)` is parsed but matched as
  `(?:...)`; no backreferences, named groups, `s`/`y`/`u` flags, or Unicode
  case folding (`i` folds ASCII only); `\b` uses ASCII word characters;
  `String.split` does not take a regex; an exhausted step budget reports "no
  match".
- **Functions**: patterns accept simple names only (no `{a: renamed}`,
  defaults inside patterns, or holes); no object rest/spread; spread expands
  arrays, strings, Map and Set only; no `f.length`/`f.name` metadata.
- **Map/Set**: iteration methods return arrays, not iterator objects; no
  `WeakMap`/`WeakSet`; `entries()` on Set is missing.
- **Date**: UTC only (no local zone), no setters, parsing accepts only the
  ISO subset `YYYY-MM-DD[THH:MM[:SS]]`, no `toJSON`/locale formats. The clock
  is fixed by the host: `run_at(source, ms)`; plain `run` starts at 0.
- **Promise**: no executor constructor (`new Promise(...)`), no timers, no
  `all`/`race`/`finally`/`allSettled`; callbacks run when the script ends, in
  FIFO order, never between statements.
- **Symbol** is not implemented.
- No garbage collector: heap objects and frames live for the interpreter's
  lifetime.
- The DOM bridge is not part of this lane; `dom.blood`/`dom_shim.blood` keep
  the interpreter's `cruor.Dom` field compiling until integration.
