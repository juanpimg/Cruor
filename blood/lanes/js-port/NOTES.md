# js-port: Rust `cruor-js` front end -> Blood

Namespace: **`cruor_js`**. Lane package `cruor_js_port` (files at the lane root,
like `core-port`).

Rust oracle: `crates/js` (`src/vm/*`). This lane covers the language front end
and VM: lexer, parser, AST, bytecode instruction set, object heap, interpreter
and the language builtins. **Host bindings are out of scope**: no DOM, events,
modules, workers or fetch. The `Builtin` enum keeps only language-level tags,
and an unbound host tag behaves like a missing member.

The Blood implementation consolidates the JS engine already developed in the
`js-core` lanes into one self-contained package; the bytecode data model is
newly ported from the oracle in this lane.

## What was ported

ECMAScript source text to executed values: lexing (numbers, BigInt literals,
strings, templates, regex/division disambiguation, punctuation), recursive
descent parsing (statements, expressions, classes, destructuring, async and
optional chains), the syntax tree, the interpreter (scopes, closures, `this`,
prototypes, errors, generators, promises, microtasks), the heap object model,
string/BigInt/JSON/regex support and the standard builtins.

**489 behaviour tests** are carried over from the engine's test files and **9
port-only tests** pin the bytecode chunk: **498 Blood `test` blocks**.

| Blood file(s) | Ports |
|---|---|
| `lexer.blood`, `lexer_literals.blood`, `lexer_regex.blood` | `lexer.rs`, `lexer_helpers.rs`, `lexer_numbers.rs`, `lexer_punct.rs` |
| `ast.blood` | `ast.rs` |
| `parser.blood`, `parser_expr.blood`, `parser_literal.blood`, `parser_postfix.blood`, `parser_class.blood`, `parser_params.blood`, `parser_template.blood` | `parser.rs`, `parser_entry.rs`, `parser_expr.rs`, `parser_expr_helpers.rs`, `parser_primary.rs`, `parser_pattern.rs`, `parser_destructure.rs`, `parser_async.rs`, `parser_es6.rs` |
| `value.blood`, `values_ops.blood` | `value.rs` |
| `heap.blood`, `heap_members.blood` | `heap.rs`, `heap_alloc.rs`, `heap_bytes.rs`, `heap_shape.rs` |
| `interp.blood`, `interp_call.blood`, `interp_class.blood`, `interp_expr.blood`, `interp_flow.blood`, `interp_ops.blood`, `interp_scope.blood`, `gen.blood` | `exec.rs`, `exec_ops.rs`, `exec_op_groups.rs`, `exec_call*.rs`, `exec_closure*.rs`, `exec_construct.rs`, `exec_invoke.rs`, `exec_iter.rs`, `exec_getset.rs`, `exec_async.rs`, `exec_promise.rs`, `exec_callback.rs` |
| `builtins.blood`, `builtins_helpers.blood`, `builtins_globals.blood`, `builtins_array.blood`, `builtins_collections.blood`, `builtins_object.blood`, `builtins_string.blood`, `builtins_date.blood`, `builtins_promise.blood`, `builtins_regex.blood` | `exec_builtins.rs`, `exec_builtins/coercion.rs`, `exec_array*.rs`, `exec_collections.rs`, `exec_object.rs`, `exec_string.rs`, `exec_math.rs`, `exec_date`/`date_calc.rs`, `exec_promise.rs`, `exec_regexp*.rs` |
| `json.blood` | `exec_json.rs` |
| `regex.blood`, `regex_class.blood`, `regex_compile.blood`, `regex_match.blood` | `exec_regexp.rs`, `exec_regexp_builtin.rs`, `exec_regexp_match.rs` |
| `strings.blood` | UTF-16 helpers used by `exec_string.rs`, `value.rs` and the lexer |
| `bigint.blood`, `bigint_value.blood` | BigInt arithmetic and conversions used by `value.rs`/`exec_ops.rs` |
| `proxy.blood` | Proxy traps from the object/exec builtins |
| `bootstrap.blood` | `preludes/prelude_early.js` + `prelude_after.js` bootstrap |
| `bytecode.blood` | `bytecode.rs` (`Op`) |
| `bytecode_chunk.blood` | `bytecode_chunk.rs` (`ImmCmp`, `InlineCache`, `Chunk`) + `UNINIT_SHAPE` |
| `js_tests*.blood` (23 files), `js_regressions_tests.blood` | `tests/js_tests.rs`, `tests/native_vm_*.rs`, `tests/array_*`, `tests/object_*`, `tests/promise_*`, `tests/regexp_*`, `tests/wasm_*`-style behaviour tests |
| `bytecode_tests.blood` | Port-only (the oracle has no chunk unit tests) |

## Not ported

- **Compiler and register VM execution**: `compiler*.rs` and the `execute`
  loop over `Op`. The instruction set (`bytecode.blood`) and chunk storage
  (`bytecode_chunk.blood`) are ported as data types; this lane executes through
  the tree-walking interpreter, which is the VM here.
- **Bindings**: `dom_*`, `*_host*`, `native_host*`, `runtime_native_host`,
  `native*.rs`, modules, workers, fetch, XHR, WebSocket, storage, CSSOM.
- **Separate engines/APIs**: WebAssembly, Intl, typed arrays/DataView, text
  codecs, URI helpers, WebGPU, WebRTC, XR, canvas, Media/MSE.
- **test262 runner**: it needs the filesystem and an absolute test tree; its
  one helper used by the regression tests (`error_field`) is copied locally.

## Ownership-model changes (forced by Blood)

- **No references across calls.** The oracle threads `&mut Vm` / `&mut Heap`;
  Blood passes `mut ix: Interp` by value. The interpreter owns its heap,
  frames and microtask queue.
- **Handles instead of pointers.** Heap entries are addressed by `u64` index
  (`Value.Obj(u64)`), environments by frame index. No `Rc`, `RefCell` or
  `Weak` anywhere in the lane.
- **No `usize`.** Every index, length and count is `u64` (`u16`/`u32`/`u8`
  only where the oracle's bytecode or text units need the width).
- **Failures instead of panics.** A thrown JavaScript value travels as
  `fails { JsError }`, with `try { ... } catch { JsError.Thrown { value } => ... }`
  at the boundaries (`run` records the error in `Interp.error`).

## API-shape changes

- **Iterators become `Vec`.** Owned snapshots replace borrowing iterators
  (`keys`, `values`, `prop_order`, `children lists`, regex match arrays).
- **Borrowed returns become owned.** Property values, AST payloads and error
  fields are cloned on read (`Prop`, `Value`, `Regex`).
- **`Default::default()` becomes an inherent `.new()`** on `Chunk`,
  `InlineCache` and the interpreter.
- **`Into<String>` parameters become `str`; `String` maps to `str`.**
- **`HashSet`/`HashMap` map to `Set`/`Map`** where the engine keeps a table.

## Representation notes

- Text is UTF-8 `str`; the oracle's UTF-16 semantics are reproduced with the
  explicit helpers in `strings.blood` (`utf16_len`, `utf16_units`,
  `utf16_char_at`, `utf16_slice`, ...).
- `Value` is a high-level enum (`Undefined`, `Null`, `Bool`, `Number`, `Str`,
  `BigInt`, `Obj(u64)`, `Builtin`), not the oracle's NaN-boxed word. Object
  identity is the heap handle; primitives are inline.
- The heap entry is one flat record (`HeapObj`) so property mutation writes in
  place (`ix.heap[h].props[i].value = ...`); the oracle's shape/dictionary
  split is not modelled.
- BigInt is canonical decimal text with schoolbook arithmetic.
- Regex is a compiled node list with a backtracking matcher.
- Generators are replayed from the start on every resume (Blood has no
  continuations): each `yield` counts itself, consumed yields return the sent
  value without re-evaluating their operand, and a sentinel throw suspends the
  body. Side effects before a yield run again on each resume.
- `bytecode.blood`: interned `StrId` becomes `str`, `FuncId` becomes `u64`
  (heap handle), `ShapeId` becomes `u64`. The Rust enum is `Copy`; string
  payloads make it non-`Copy` here.
- `bytecode_chunk.blood`: `UNINIT_SHAPE` is `4294967295` (the oracle's
  `u32::MAX` shape id), `Default` is `InlineCache.new()`/`Chunk.new()`, and
  `Chunk.add_const` compares with `Value.strict_eq` because the lane's `Value`
  has no derived `PartialEq`.

## Test deviations

1. `js_tests*.blood` are behaviour tests through the public entry points
   (`run`, `eval_number`, `eval_text`, `eval_bool`), matching the oracle test
   intent rather than its internal assertions.
2. The test262 conformance runner is not carried over (filesystem + absolute
   tree); `js_regressions_tests.blood` keeps its assertions with a local
   `error_field` helper.
3. `bytecode_tests.blood` is port-only: it pins `Chunk.emit`,
   `Chunk.add_const`, `Chunk.alloc_ic` and `Chunk.patch_jump` because the
   oracle module ships no unit tests.
