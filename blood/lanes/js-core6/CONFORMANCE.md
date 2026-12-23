# test262 conformance in the Blood JS engine

This lane runs the trimmed test262 tree checked into the repository at
`tests/test262/tree`. The runner is `test262_runner_tests.blood` (a Blood test),
driven by `run_test262.sh`; the fixed bugs have regression tests in
`js_regressions_tests.blood`.

## Subset

Every `.js` file under `tests/test262/tree/test` (227 files):

| directory | files |
| --- | --- |
| `language/expressions/addition` | 48 |
| `language/expressions/array` | 52 |
| `language/expressions/conditional` | 22 |
| `language/expressions/logical-and` | 18 |
| `language/expressions/optional-chaining` | 38 |
| `language/expressions/strict-equals` | 30 |
| `language/expressions/typeof` | 16 |
| `language/export` | 3 |

There is no `language/statements` in the checked-in tree, so statements are
covered only through what these expression tests use.

## How a test is run

1. Read the file and parse the `/*--- ... ---*/` metadata front matter
   (`flags`, `features`, `includes`, `negative: phase/type`).
2. `SKIP` when a flag cannot be honoured: `module`, `async`, `raw`, or when
   `features` contains `tail-call-optimization` (deep tail recursion overflows
   the native stack). A missing harness include is also a skip.
3. Build the program: `harness/assert.js`, `harness/sta.js`, each requested
   include, then the test source.
4. Negative parse tests (`negative: phase: parse`) `PASS` only when the
   engine's parser reports an error (`parse_error`, no execution).
5. Negative runtime tests `PASS` only when the engine throws an error whose
   `name` equals the expected `type` (for example `TypeError`).
6. Other tests `PASS` when nothing is thrown and `FAIL` otherwise.

Known approximation: strict-mode flags (`onlyStrict`, `noStrict`) are ignored
because the engine has no strict mode; every test runs as sloppy code. Tests
that need `Symbol` are run against the engine's object-based symbol model.

## Results

Counts over the 227 files:

| run | pass | fail | skip |
| --- | --- | --- | --- |
| baseline (before any fix) | 63 | 155 | 9 |
| final | 193 | 22 | 12 |

The 12 skips are 3 module tests, 6 async tests and 3 tail-call tests. All 926
tests of the lane (`blood test`) pass, including the conformance test, which
asserts the pass count never drops below 193.

## Remaining failures (22)

| class | count | why |
| --- | --- | --- |
| BigInt | 15 | `123n` literals, BigInt arithmetic and the BigInt/Number mixing rules are not implemented; the parser rejects the literal. |
| generators in spread | 2 | `function*() { ... }()` as a spread source needs generator syntax and the generator protocol. |
| for-in early errors | 2 | `for (a ? b : c in d; ...)`: the parser does not implement the `[NoIn]` grammar variants, so the invalid head is accepted. |
| class expressions | 1 | `(class Foo {}?.name)` needs a class-expression AST node (only declarations exist). |
| `new.target` + `Reflect.construct` | 1 | `new.target` and `Reflect.construct` are missing. |
| `Proxy` | 1 | `Proxy` is not implemented. |

These are feature gaps, not regressions: each failure is a construct the
engine does not have. The BigInt, generator, Proxy and tail-call tests are the
ones a real test262 runner would list as unsupported features.

## What was fixed (baseline 63 -> 193)

- **Missing globals and prototypes**: `Array.prototype`/`Object.prototype`
  wiring so `x instanceof Array` works; a JS bootstrap defining
  `Error`/`TypeError`/`ReferenceError`/`SyntaxError`/`RangeError`/`EvalError`/
  `URIError` with real prototype chains; `Boolean`, `Number` (with statics),
  `String`, `Function`, `Symbol`, `Reflect`, `Math.exp`, `Math.PI`, `eval`.
- **Reference semantics**: unresolved identifiers now throw `ReferenceError`
  (`typeof` still yields `"undefined"`); the global `this` object is consulted
  for global properties.
- **Errors**: engine errors are instances of their constructor
  (`Interp.make_error`), with names used by `assert.throws`.
- **Functions**: `arguments`, `apply`, `call`, `bind`, the `Function`
  constructor, named function expressions that can recurse.
- **Parsing**: comma-separated declarators (`var a = 1, b = 2`), array
  elisions, leading-dot numbers, exponents, ES white space (VT/FF/NBSP/LS/PS/
  BOM), `void`, tagged templates, and a first parse-error channel with early
  errors for optional-chain assignment/update/template-tag targets.
- **Runtime semantics**: IEEE negative zero in unary minus and division,
  `NaN` is falsy, `ToPrimitive` (valueOf/toString/`@@toPrimitive`) for `+`,
  property attributes (`enumerable`/`writable`/`configurable`) with
  `Object.getOwnPropertyDescriptor`, own-key ordering, object spread of
  getters, `Symbol.iterator` based iteration, optional-chain short-circuiting
  and `this` preservation, direct vs indirect `eval`.

## Reproducing

```sh
cd blood/lanes/js-core6
./run_test262.sh
```

For a single file, list its path (one per line) in `test262_focus.txt`; the
runner then executes only those files and prints each result in full. Delete
the file to return to the whole subset.
