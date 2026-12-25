# html-port: Rust `cruor-html` -> Blood

Namespace: **`cruor_html`**. Lane package `cruor_html_port` (files at the lane root,
like the other `blood/lanes/*` packages).

Rust oracle: `crates/html` (62 `.rs` files, ~17k lines including tests).
Ported: input stream, entities, full tokenizer, full tree builder (all 21
insertion modes, adoption agency, foreign content, fragment parsing),
serializer (fragment + canonical tree dump), browser mutation API, preload
scanner and the parser-inserted-script hook.

## Layout

| Blood file(s) | Ports |
|---|---|
| `input_stream.blood` | `input_stream.rs` (preprocessing, positions, errors) |
| `entities.blood`, `entities_a..e.blood` | `entities.rs` + `entities/part_*.rs` (2,231 named references) |
| `tokenizer.blood` | `tokenizer.rs` (struct, states dispatch, run) |
| `tokenizer_types.blood` | `tokenizer/types.rs` |
| `tokenizer_error.blood` | `tokenizer/error.rs` (52 error codes, XML coercion) |
| `tokenizer_helpers.blood`, `tokenizer_insert_input.blood` | `tokenizer/helpers.rs`, `insert_input` |
| `tokenizer_core.blood` | `tokenizer/core.rs` |
| `tokenizer_tag.blood` | `tokenizer/tag.rs` |
| `tokenizer_attributes.blood` | `tokenizer/attributes.rs` |
| `tokenizer_comment.blood` | `tokenizer/comment.rs` |
| `tokenizer_doctype.blood` | `tokenizer/doctype.rs` |
| `tokenizer_doctype_end.blood` | `tokenizer/doctype_end.rs` |
| `tokenizer_markup.blood` | `tokenizer/markup.rs` (CDATA + PI) |
| `tokenizer_rawtext.blood` | `tokenizer/rawtext.rs` |
| `tokenizer_char_refs.blood` | `tokenizer/char_refs.rs` |
| `tb.blood` | `tree_builder/types.rs` (`TreeBuilder` + accessors) |
| `tb_types.blood` | `tree_builder/types.rs` (modes, options, outcome) |
| `tb_builder.blood` | `tree_builder/builder.rs`, `open_stack.rs` |
| `tb_scope.blood` | `tree_builder/scope.rs` |
| `tb_quirks.blood` | `tree_builder/quirks.rs` |
| `tb_tables.blood` | `tree_builder/tables.rs` (static tables) |
| `tb_insertion.blood` | `tree_builder/insertion.rs` |
| `tb_dispatch.blood` | `tree_builder/dispatch.rs` |
| `tb_dispatch_tail.blood` | `tree_builder/dispatch_tail.rs` |
| `tb_head.blood` | `tree_builder/head.rs` |
| `tb_body.blood` | `tree_builder/body.rs` |
| `tb_body_tail.blood` | `tree_builder/body_tail.rs` |
| `tb_adoption.blood` | `tree_builder/adoption.rs` |
| `tb_formatting.blood` | `tree_builder/formatting.rs` |
| `tb_foreign.blood` | `tree_builder/foreign.rs` |
| `tb_table.blood` | `tree_builder/table.rs` |
| `tb_table_inner.blood` | `tree_builder/table_inner.rs` |
| `tb_text.blood` | `tree_builder/text.rs` |
| `tb_select.blood` | `tree_builder/select.rs` |
| `tb_fragment.blood` | `tree_builder/fragment.rs` (fragment core + driver) |
| `tb_document.blood` | `tree_builder/document.rs` (public entry points) |
| `serializer_fragment.blood` | `serializer/fragment.rs` |
| `serializer_tree_dump.blood` | `serializer/tree_dump.rs` |
| `browser.blood` | `browser.rs` |
| `preload.blood` | `preload.rs` |
| `scripting.blood` | `scripting.rs` |
| `tests_*.blood`, `html5lib_*.blood` | ported test suites + conformance runner |

## Why the core port is vendored here

`package.blood` path dependencies must resolve to a workspace member, and the
lane root is not part of a workspace containing `../core-port`. Rather than
create workspace files outside the lane, the library files of the completed
core port (22 `.blood` files, no tests) are copied into this lane and compiled
in the same package under their original `cruor_core` namespace. They are
upstream copies, not part of this port's own size accounting; the core lane
keeps its own 120-test suite.

## Ownership-model changes (forced by Blood)

- **No `usize`.** Every index/count is `u64`.
- **No references or lifetimes.** Public functions take owned values or
  `mut`/`move` parameters; the tree builder owns its `cruor_core.Document` and
  `doc.node(id)` returns owned clones. Slice returns become `Vec`.
- **No `Rc`/`RefCell`.** The arena `Document` is the single owner; mutation is
  threaded through `mut` parameters exactly like the oracle's `&mut Document`.
- **No interior mutability of `Option` fields.** `pending_tag:
  Option<PendingTag>` and `pending_doctype: Option<PendingDoctype>` become
  structs with an `active` flag, so the state machine can mutate fields in
  place (`Option` fields cannot be mutably viewed in Blood).
- **No global caches.** The oracle builds a `OnceLock<HashMap>` of entity
  names; Blood has no process-wide mutable state, so `find_entity` binary
  searches the sorted const table (longest-prefix matching is unchanged).
- **No trait objects.** `Box<dyn ScriptExecutor>` becomes a configurable
  `ScriptExecutor` struct (`kind` selects the behaviour each oracle test
  executor implemented with a trait impl). `ParseOutcome.script_log` is a
  Blood-only field that replaces the mpsc channel the oracle tests use to
  observe executed scripts.
- **No catchable panics.** `parse_fragment_into` cannot use `catch_unwind`;
  it parses in a fresh arena and imports only on success, rolling back
  imported roots on failure, which preserves the "caller DOM survives"
  contract. The panic-message assertions of the oracle tests are not
  expressible and are replaced by the post-condition they checked.
- **Iterators become `Vec`/explicit methods.** `PreloadScanner` exposes
  `next_resource`/`collect_all` instead of `Iterator`; document traversals
  already return `Vec` from the core port.
- **No threads or stack-size control.** Deep-tree tests run directly on the
  test thread; the implementation is iterative by construction, which is the
  property those tests guard.
- **No wall clock in plain tests.** The perf suite keeps every oracle
  workload and asserts completion; the budget arithmetic
  (`parse_budget_scale`) is ported and tested exactly. The robustness budget
  assertions are omitted for the same reason.
- **No proptest package.** The 10 property tests run 128 seeded pseudo-random
  cases each (the oracle's `with_cases(128)`) with the same assertions.
- **`String` -> `str`; WTF-16 DOM payloads stay `Vec<u16>`** through the core
  port's `utf16_units`/`from_utf16_lossy`. `char` becomes `u32` with explicit
  scalar validation.

## Dropped optimizations (observable output unchanged)

- `tokenizer/fast_paths.rs`: bulk ASCII runs. The per-code-point state machine
  produces identical tokens, errors and positions.
- `fast_hash.rs`: a faster hasher for internal maps. `Map`/`Set` replace
  `FastMap`/`FastSet`; equality still resolves collisions.
- `open_stack.rs` dense hot-tag counters and byte-flag membership set:
  replaced by `Map<str, u64>` and `Set<NodeId>` with the same counts.
- `wide_prefix`/`line_starts` incremental merge: `insert_input` rebuilds the
  UTF-16 prefix table when astral code points exist (same result, simpler).

## Tests

139 Rust `#[test]` functions (62 in `src/`, 77 in `tests/`).

- **137 ported** to Blood 1:1 (same cases/expected values, same grouping).
- **2 not ported**: `fast_hash::mixed_seed_is_never_zero` and
  `fast_hash::fast_hasher_distinguishes_distinct_inputs`; the module is a
  performance-only hasher with no Blood counterpart.
- Plus 1 port-only smoke test (`core dependency is reachable`).
- Plus the html5lib conformance suite below.

Documented deviations inside otherwise 1:1 tests: `parse_fragment_into`
tests assert the surviving caller document instead of catching a panic;
timing assertions are omitted; the proptest generators are seeded loops;
`Option<NodeId>` niche/size and channel-based script observations follow the
core port's notes.

## html5lib-tests conformance subset

Generated from the read-only corpus
`tests/html5lib-tests/tree-construction/*.dat` (583 cases from 14 files:
`tests1`, `tests2`, `tests4`, `tables01`, `adoption01`, `svg`, `template`,
`entities01`, `comments01`, `doctype01`, `foreign-fragment`, `inbody01`,
`ruby`, `math`). Each case parses and compares the canonical tree dump against
the expected `#document` block (`#document-fragment` contexts use
`parse_fragment`; `#script-on` sets the scripting flag).

**Result: 583/583 pass** (`blood test -k html5lib`).

## Commands

    cd blood/lanes/html-port
    BLOOD_DB=/home/jp/.cache/blood/db-html-port BLOOD_JOBS=1 blood load .
    BLOOD_DB=/home/jp/.cache/blood/db-html-port BLOOD_JOBS=1 blood test

`db-html` was already bound to `../core-port`'s workspace by an earlier
invocation, so this lane uses `db-html-port` in the same approved cache
location to avoid cross-workspace cache confusion (never `/tmp`).

Final `blood test`: `picked=159 passed=159 failed=0 skipped=0 refused=0`
(the `executed` count varies with the cache: 143 on the last run).

`blood lint` reports no errors; the remaining items are advice
(`needless_clone` where the clone states an ownership copy the oracle did
implicitly) and `empty_catch_swallow` in tests that deliberately capture an
expected failure to assert its variant.
