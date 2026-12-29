# Async functions and `await` — design

Status: implemented in the tree-walking interpreter (interp_async.blood).
Target: ES2017 async functions in the Blood tree-walking interpreter.

## VM vs interpreter decision (measured)

Before implementing, both execution engines were compared with the existing
small tests (`blood1 test -k vm_compile` and `-k js_vm`):

- `js_vm.blood` (490 lines) is a 20-opcode stack VM covering numbers, strings,
  arrays, plain objects and recursive calls. Its compiler rejects `try`/`catch`
  and async/await (`vm_compile: bytecode VM rejects try/catch and async/await`),
  and it has no closures, promises/microtasks, DOM bindings, module loader or
  GC integration.
- The tree-walking interpreter already implements all of those, plus the live
  mark-and-sweep GC, DOM/timers/fetch and module hooks. Completing the VM would
  mean re-porting the whole runtime before even starting async/await or ES
  modules, with a much larger regression surface.

Decision: **extend the tree-walking interpreter** (replay with an await journal
below), not the bytecode VM. This keeps the four work items (heap limit, GC,
await ordering, ES modules) on one runtime and leaves `js_vm*.blood` as the
isolated prototype it is.

## Current state (before this work)

- `parser*.blood` parses `async function` / async arrows as ordinary
  functions; `await` is a unary operator (`Expr.Unary(.Await, _)`).
- `interp_async.blood::eval_await` drains microtasks and returns the settled
  value, or `undefined` when pending. It cannot suspend, and async calls
  return raw values, not promises.
- Generators (`gen.blood`) already suspend without continuations by replaying
  the body with a yield journal and a private sentinel thrown past `try`/`catch`.

## Chosen approach: replay with an await journal

Mirror the generator replay model; do not rewrite the tree-walker into a VM.

1. **Parse and mark.** Record `async` on function declarations, expressions,
   arrows and methods (new `HeapObj.async` flag beside `generator`). Track
   `in_async` in the parser; keep top-level `await` accepted by treating
   scripts/modules as async.
2. **Call contract.** Calling an async function allocates a promise and starts
   the body synchronously. Normal `return v` resolves it via `promise_resolve`
   (so promise adoption works); a thrown value rejects it.
3. **Suspension.** `eval_await(v)`: non-promise or settled fulfilled -> value;
   settled rejected -> throw the reason; pending promise -> record the await
   index and throw a private suspend sentinel carrying the promise.
   `try`/`catch`/`finally` rethrow the sentinel untouched (like `gen_marker`).
4. **Resume.** The async driver catches the sentinel, marks the awaited promise
   handled, and attaches `then(on_ok, on_err)` callbacks that enqueue a promise
   microtask. Each resume replays the body from the start with an await journal
   (values/errors for completed awaits): awaits before the cursor return
   journaled values without re-evaluating operands; the cursor await returns
   the settled value or throws the rejection there; later awaits run normally.
   The body runs until it returns, throws, or suspends again on a new pending
   await. The returned promise settles exactly once.
5. **Ordering and limits.** Resumes are ordinary promise jobs (FIFO,
   `PROMISE_MAX_JOBS`). Awaiting an already-settled promise still queues one
   microtask per ECMA-262 §27.7.5.3. Step budgets reset per resume.

## Files touched

- `ast.blood`, `parser.blood`, `parser_expr.blood`, `parser_literal.blood`,
  `parser_module.blood`: async flag, `in_async`, async methods/arrows.
- `heap.blood`, `value.blood`: `async` function flag and suspend-sentinel
  plumbing if it cannot reuse an existing hidden field.
- `interp_call.blood`: async call wrapper returning a promise, resume driver.
- `interp_async.blood`: journaled `eval_await`, suspend signal, resume helper.
- `interp_expr.blood`, `interp_flow.blood`: pass the sentinel through
  try/catch/finally without swallowing it.
- `builtins_promise.blood`: only if helper hooks are needed (keep under cap).
- `js_async_module_tests.blood` (and a focused test file if needed).

## Risks and limitations

- Replay repeats side effects before a suspended `await` on every resume (the
  documented generator limitation); O(n^2) for long bodies with many pending
  awaits. Later mitigation: explicit resume frames/continuations.
- Suspend sentinel must not be catchable by user `try`/`catch` or overridden by
  `finally` returns; needs dedicated tests.
- Each pending await adds one resume job; must respect the 4096-job cap and
  unhandled-rejection tracking.
- Parser must reject `await` outside async functions unless top-level await is
  intended; existing tests expect top-level await to keep working.

## Tests

1. Async function returns a Promise; return/throw/sync-throw settle it.
2. `await` on non-promise and fulfilled/rejected promises keeps current behavior.
3. `await` on a pending promise suspends; pre-await code runs, body resumes in
   microtask order after resolution, returned promise settles.
4. Rejection at `await` is catchable inside async `try`/`catch`; uncaught
   rejection reports one unhandled rejection on the returned promise.
5. Sequential awaits, awaiting the same promise, nested async calls, async
   arrows/methods preserve order and values.
6. `return Promise` adopts the inner promise; `finally` runs on both paths.
7. User `try`/`catch`/`finally` does not swallow the suspend signal.
8. Replay-limitation test documenting side effects before a pending await.
