# Async functions, `await` and generators — design

Status: implemented with **real suspension** (explicit continuation frames in
the heap) in the Blood tree-walking interpreter.

## VM vs interpreter decision (measured)

Before implementing, both execution engines were compared with the existing
small tests (`blood1 test -k vm_compile` and `-k js_vm`):

- `js_vm.blood` is a 20-opcode stack VM covering numbers, strings, arrays,
  plain objects and recursive calls. Its compiler rejects `try`/`catch` and
  async/await (`vm_compile: bytecode VM rejects try/catch and async/await`),
  and it has no closures, promises/microtasks, DOM bindings, module loader or
  GC integration.
- The tree-walking interpreter already implements those, plus the live
  mark-and-sweep GC, DOM/timers/fetch and module hooks. Completing the VM would
  mean re-porting the whole runtime before async/await or modules.

Decision: **extend the tree-walking interpreter**, not the bytecode VM.
Replay with an await journal was implemented first and then rejected because
it repeated side effects before a suspended `await` (`n++`, `push`,
`appendChild`, `fetch`, `console.log`); it was replaced by explicit
continuation frames.

## Explicit-continuation engine

- `async_cont.blood` defines `AsyncCont`/`AsyncContKind`: one frame per
  statement/expression/control construct, holding AST payload, stage/index,
  temporary Values (`vals`, `pending_value`), an optional allocated object
  handle, and Interp frame ids for block/try/for scopes.
- `async_step.blood` is the driver. It runs frames until completion, or until
  an `Await`/`Yield` action saves the continuation stack in the task/generator
  heap object (`HeapObj.cont`, `HeapObj.cont_frame`) and returns to the caller.
  Async resumes are ordinary promise microtasks (`ACT_ASYNC_RESUME`); generator
  resumes come from `next`/`throw`/`return`.
- `async_expr*.blood`, `async_call.blood`, `async_stmt.blood` and
  `async_loops.blood` implement expression and statement frames. Any subtree
  without `await`/`yield` runs synchronously through the existing evaluator;
  subtrees with suspension points push frames. Every expression and statement
  is evaluated exactly once; child arguments, computed keys, loops, `for...of`,
  `switch`, `try/catch/finally` (including return/break/continue), object/array
  literals and calls keep their exact order across suspension.
- Generators use the same engine: `yield`/`yield*` suspend, `next(v)` resumes
  with the sent value, `throw(e)` raises at the yield (catchable by try/catch),
  and `return(v)` runs `finally` before completing.
- GC sees suspended tasks/generators as roots: `gc_interp.blood` marks every
  continuation frame's Values, pending value, object handle, frame ids, the
  active frame chain and the result promise.
- ES modules run their body on the same engine: top-level `await` suspends,
  importers wait on dependency evaluation promises, and an unresolved module
  is a link error rather than an empty module.
- Top-level `await` in classic scripts keeps the historical synchronous
  unwrap; modules use the suspending engine.

## Tests

- `js_async_suspend_tests.blood`: counters, array push, appendChild,
  console.log, fetch, for/while, nested calls, argument order
  (`f(a(), await b(), c())`), try/finally (including return/break/continue),
  generator side effects/return-finally, Promise.all, for-of/switch, object/
  array/call spread and optional chaining.
- `js_async_tests.blood`: microtask/timer ordering, async arrows/methods,
  rejection/finally, promise adoption.
- `js_module_tests.blood`: static imports/exports, cycles, live bindings,
  namespaces/re-exports, deferred module scripts, top-level await and missing
  module errors.

## test262 subset notes

The checked-in subset has 227 files. The 12 omissions are: 3 `module`-flagged
parse-negative tests in `language/export` (escaped `as`/`default`/`from`
keywords), 6 `async`-flagged tests in `language/expressions/optional-chaining`
(they use `asyncTest`/`$DONE` harness helpers not driven by this runner), and
3 `tail-call-optimization` tests (no TCO; deep tail recursion overflows the
native stack). Directories `async-functions`, `Promise` and `module-code` are
not present in the local `tests/test262/tree` subset, so it cannot be expanded
with them locally.
