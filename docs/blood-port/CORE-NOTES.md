# core-port: Rust `cruor-core` -> Blood

Namespace: **`cruor_core`** (the oracle crate is `cruor-core`; the lane package is
`cruor_core_port`). Files live at the lane root, like the other `blood/lanes/*`
packages.

## What was ported

The whole `crates/core` surface: the generation-checked arena `Document`
(slot allocation/freeing, stale and foreign handle rejection, free-list reuse),
`NodeId` packing, DOM payload types (`Node`, `NodeKind`, `ElementData`,
`Attribute`, `Namespace`, `QuirksMode`), the O(1) tree mutations, browser-style
query/mutation helpers, text content, normalization, cross-arena cloning,
subtree cloning/removal, invariant validation, traversals, shadow DOM
(roots, slots, retargeting / composed tree), adopted style sheets, custom
element definitions, geometry contracts and terminal-text sanitizing.

**Tests: 120 Rust `#[test]` functions -> 120 Blood `test` blocks** (95 from
`src/` unit tests, 25 from `tests/`). Every Rust test has a Blood counterpart
with the same case and expected values, except for the documented deviations
below.

| Blood file | Ports |
|---|---|
| `geometry.blood` | `geometry.rs` |
| `text_units.blood` | UTF-16/ASCII helpers (new; Blood needs them) |
| `namespace.blood` | `node.rs` (`Namespace`, `QuirksMode`) |
| `dom_error.blood` | `node.rs` (`DomError`) |
| `attribute.blood` | `node.rs` (`Attribute`) |
| `element.blood` | `node.rs` (`ElementData`, attribute caps) |
| `node.blood` | `node.rs` (`NodeKind`, `Node`) |
| `node_id.blood` | `lib.rs` (`NodeId`, slot constants) |
| `document.blood` | `lib.rs` + `document.rs` (struct, accessors, `AdoptedStyleSheet`) |
| `arena.blood` | `document.rs` (slot bookkeeping, allocation, node access) |
| `iter.blood` | `iter.rs` (cycle-bounded walks) |
| `traversal.blood` | `validation.rs` (`children`, `descendants`, `ancestors`) |
| `mutation.blood` | `mutation.rs` |
| `clone.blood` | `clone.rs` |
| `validation.blood` | `validation.rs` (`validate_invariants`) |
| `query_lookup.blood` | `query/lookup.rs` |
| `query_mutation.blood` | `query/mutation.rs` |
| `query_text.blood` | `query/text.rs` |
| `query_clone.blood` | `query/clone.rs` |
| `shadow.blood` | `document/shadow.rs` |
| `terminal_text.blood` | `terminal_text.rs` |
| `arena_core_tests.blood`, `arena_core2_tests.blood` | `unit_tests/arena_core.rs` |
| `arena_mutations_tests.blood`, `arena_mutations2_tests.blood` | `unit_tests/arena_mutations.rs` |
| `arena_traversal_tests.blood`, `arena_traversal2_tests.blood` | `unit_tests/arena_traversal.rs` |
| `attribute_limits_tests.blood` | `unit_tests/attribute_limits.rs` |
| `document_insert_tests.blood` | `unit_tests/document_insert.rs` |
| `fragment_insertion_tests.blood` | `unit_tests/fragment_insertion.rs` |
| `shadow_root_tests.blood` | `unit_tests/shadow_root.rs` |
| `template_child_edges_tests.blood` | `unit_tests/template_child_edges.rs` |
| `validate_perf_tests.blood` | `unit_tests/validate_perf.rs` |
| `iter_tests.blood` | `iter.rs` `mod owned_tests` |
| `clone_tests.blood` | `clone.rs` `mod tests` |
| `terminal_text_tests.blood` | `terminal_text.rs` `mod tests` |
| `adopted_style_sheets_tests.blood` | `tests/adopted_style_sheets.rs` |
| `conformance_r226_tests.blood` | `tests/conformance_r226.rs` |
| `conformance_r233_tests.blood` | `tests/conformance_r233.rs` |
| `custom_element_definitions_tests.blood` | `tests/custom_element_definitions.rs` |
| `gap_api_tests.blood` | `tests/gap_api.rs` |
| `namespaced_attributes_tests.blood` | `tests/namespaced_attributes.rs` |

## Ownership-model changes (forced by Blood)

- **No `&Node` / `&mut Node`.** Blood has no references crossing call
  boundaries and no mutable views. `Document.node`/`try_node` return **owned
  clones**; `node_mut` and `Node::as_element_mut` are replaced by `Document`
  helpers: `set_template_contents`, `set_attribute_on`,
  `remove_attribute_from`, plus read-only link accessors (`parent_of`,
  `first_child_of`, `last_child_of`, `prev_sibling_of`, `next_sibling_of`,
  `kind_of`) that clone nothing.
- **No interior mutability anywhere.** Nothing needed `Rc`/`RefCell` in the
  oracle either: the arena already was the shared owner, so `mut d: Document`
  parameters carry all mutation. `Vec`/`Map`/`Set` replace the exact
  `HashMap`/`BTreeSet` uses.
- **No `usize`.** Every `usize` index/count becomes `u64` (`MAX_SLOTS`,
  `MAX_CLONE_NODES`, slot indices, cap arithmetic, `NodeId::index`).
- **`NodeId` has no niche.** Rust packs the handle into `NonZeroU32` so
  `Option<NodeId>` is 4 bytes; Blood `Option` has no niche optimisation, so
  `Option<NodeId>` measures 8 bytes. The Rust test asserting 4 is kept with the
  measured Blood value (8) and a comment.
- **No process-wide mutable statics.** Rust seeds arena identity from a global
  `AtomicU64`. Blood has no global mutable state, so `Document.with_arena_id`
  takes the id explicitly (`Document.new()` uses 0) and tests that need two
  documents to reject each other's handles pass distinct ids
  (`with_arena_id(1)`, `(2)`). The seed mixing, `owns`, `generation` and stale
  checking are unchanged.
- **No catchable panics.** `Document.node` on an invalid handle traps via
  `assert false` (Blood traps end the test/process). The oracle's panic message
  is kept as `Document.explain_invalid_handle`; the `catch_unwind` half of
  `test_cross_document_handle_is_rejected` (checking the panic text) cannot be
  expressed and is documented there.

## API-shape changes

- **Iterators become `Vec`.** `ChildrenIter`, `AncestorsIter` and
  `DescendantsIter` are dropped; `children`, `children_ids`, `descendants`,
  `descendants_inclusive` and `ancestors` return `Vec<NodeId>` (already the
  oracle's owned-snapshot semantics, #1820). `defined_custom_element_names`
  returns the sorted `Vec<str>` (BTreeSet order preserved).
- **Borrowed returns become owned.** `get_attribute_units` ->
  `Option<Vec<u16>>`, `manual_slot_nodes` -> `Vec<NodeId>`, and
  `Node::as_element`/`as_text_units` return owned payloads.
- **`Default::default()` becomes inherent `.default()`** on `Document`,
  `Rect`, `EdgeSizes`, `Dimensions`, `Namespace`, `QuirksMode`,
  `AdoptedStyleSheet`.
- **`impl Into<String>` parameters become `str`.**
- **`fmt::Display` for `DomError` becomes `DomError.describe` plus an
  `impl std.Show`**; `std::error::Error` has no Blood counterpart and is
  omitted. `fmt::Debug` for `NodeId` becomes `NodeId.display`.
- **`panic!`/`expect`/`unwrap` become `assert false` plus a fallback value**
  (or `??` where the oracle used `unwrap_or`).

## Representation notes

- Text payloads stay `Vec<u16>` (WTF-16) exactly like the oracle, so lone
  surrogates survive. `from_utf16_lossy`/`utf16_units` are local helpers
  (`std.text` has no UTF-16 conversions).
- `Attribute.value_str` uses the same lossy decode.
- `ElementData.attribute_position` returns `Option<u64>`.
- `str` has no observable capacity: `Document::estimate_bytes` and
  `AdoptedStyleSheet::estimate_bytes` use lengths where the oracle used
  `String::capacity` (still a rough anti-DoS estimate, and the tests only
  assert monotonic relationships).
- `std::mem::replace` in `free_slot` becomes a direct assignment (the old
  payload is dropped immediately either way).
- `HashSet<(NodeId, NodeId)>` in `validate_invariants` maps to
  `Set<(NodeId, NodeId)>`; `HashSet<NodeId>` to `Set<NodeId>`.

## Test deviations (exact reasons)

1. `node id handle is 4 bytes`: asserts `Option<NodeId>` is 8 bytes, not 4
   (no niche optimisation in Blood).
2. `cross document handle is rejected`: arena ids are explicit (no global
   counter); the panic-message assertion is omitted (traps are not catchable).
3. `clone node into another document`: source/target use distinct arena ids so
   `!source.owns(imported_contents)` stays meaningful (equal seeds would make
   the handle alias).
4. `compare document position is linear on deep branches`: the wall-clock
   assertion (elapsed < 500 ms) is omitted; it needs a clock capability and is
   environment-dependent. The 20k-deep worst case still runs.
5. Iterator-returning calls compare the returned `Vec` directly instead of
   `.collect()`.
