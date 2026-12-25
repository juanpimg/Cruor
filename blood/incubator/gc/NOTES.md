# gc - mark-and-sweep over an explicit object graph

Design note for the JS engine's collector before it has a shadow stack: the
collector sees a graph of object handles plus a root list, not interpreter
values. All traversals are iterative.

## Files

- `gc.blood` - the module (namespace `cruor`).
- `gc_tests.blood` - `test` blocks (not run; see "Verification").
- `NOTES.md` - this note.

## Exported symbols

- `GcHeap` - `{ edges: Vec<Vec<u64>>, finalizable: Vec<bool> }`.
- `GcHeap.new(edges, finalizable)` - constructor.
- `GcHeap.len(heap)` - object count (`edges.len()`).
- `gc_mark(heap, roots) -> Vec<bool>` - reachability bitmap.
- `gc_sweep(mark) -> Vec<u64>` - indices to free, ascending.
- `gc_finalize(heap, mark) -> Vec<u64>` - unmarked finalizable indices,
  ascending (extra helper: it is the only consumer of `finalizable`).
- `gc_cycle_check(heap, start) -> bool` - directed cycle reachable from
  `start`.

Private helper: `gc_false_vec(n)`.

Every top-level symbol starts with `Gc`/`gc_`.

## Semantics and assumptions

- **Handle = index.** `edges[i]` lists the objects object `i` references. The
  edge table is the source of truth for the heap size; `finalizable` is
  auxiliary metadata and may be shorter than `edges` (a missing entry means
  "not finalizable").
- **Out-of-range handles are ignored**, never trapped. This covers roots,
  edge targets and `start`; a heap may be partially built or hold stale
  handles while collection is in progress. `gc_cycle_check` returns `false`
  for an out-of-range `start`.
- **Duplicates are harmless.** A node is marked the first time it is reached,
  so repeated edges only cost one scan.
- **`gc_mark` returns one entry per object** (`mark.len() == edges.len()`),
  so the bitmap indexes line up with the heap.
- **Sweep reads the bitmap only.** It returns every unmarked index in
  ascending order. Finalization must run before the sweep: a finalizer can
  resurrect an object, and the caller decides which swept indices are really
  freed after that.
- **`gc_cycle_check` detects a cycle anywhere in the subgraph reachable from
  `start`**, not only one that passes through `start`; a self-loop counts.
  It is an iterative DFS with three colours (0 unseen, 1 on path, 2 finished)
  and a per-stack-frame edge cursor (`next`), so a grey target is a back edge
  into the current path - exactly a directed cycle. Cross edges to finished
  nodes are not cycles.
- **No recursion anywhere.** `gc_mark` uses a LIFO worklist; the cycle check
  uses explicit `stack`/`next` vectors. Depth is bounded by heap size, not
  graph shape; the 10k chain is covered.

## Blood 0.0.19 choices

- `let` is already mutable; no `let mut`.
- No imports, no `as` casts, `//` comments only, one statement per line, no
  trailing `;`.
- `move` appears only on the constructor parameters that are stored into the
  struct; call sites do not repeat it.
- Only `[]` is used as an array-literal-to-`Vec` argument: non-empty array
  literal coercion is not demonstrated in `src/`, so tests build vectors by
  pushing. For the same reason test rows are built as separate `Vec`s and
  pushed into the outer table instead of `edges[i].push(..)`, which has no
  precedent in `src/` (it is probably legal, but this module cannot be
  compiled here to prove it).
- Nested reads `heap.edges[current][j]` are used in the module.

## Verification

Not compiled and not run: the task forbids running `blood`/`cargo`/tests, and
the incubator directory has no package manifest. `gc_tests.blood` documents
expected behaviour and is ready for `tools/blood1 test` once the module is
integrated. Sizes: `gc.blood` 173 lines, `gc_tests.blood` 180 lines (target
400, cap 500).

## Timebox

Done in one batch; no attempt limit was hit and no scope had to be
simplified.
