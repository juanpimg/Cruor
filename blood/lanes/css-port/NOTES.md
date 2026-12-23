# css-port: Rust `cruor-css` -> Blood

Namespace: **`cruor_css`**. Lane package `cruor_css_port` (files at the lane root).

Rust oracle: `crates/css` (183 `.rs` files, ~42.9k lines including tests).
Every Rust unit test of a ported module is ported 1:1 with the same cases
and expected values, except where a documented deviation is noted.

## PORT-PLAN (module order)

1. **Foundation**: `ascii` helpers, `token`, `tokenizer` (preprocess, char
   classes, cursor, escapes, ident sequences, numeric/string/url/ident-like/
   unicode-range consumption, dispatch, `tokenize`).
2. **Syntax tree**: `component_value`, `serialize`, `rule`, `parser`
   (TokenStream, component values + nesting caps, at-rules, declarations,
   stylesheet/block/qualified rules, entry points, `@import`, `@font-face`,
   `@keyframes`).
3. **Media queries**: `media` types + evaluation + parsing.
4. **Selectors**: `selector` types, parsing, specificity, matching;
   `query` (selector API over the DOM), `state` (interaction state).
5. **Values**: `length`, `calc`, `transform`, `transform-origin`.
6. **Properties**: the `ComputedStyle` data model and value parsers.
7. **Cascade**: compiled rules, origins/layers, matching, resolution, restyle.
8. **Remaining**: `color`, `custom`, `shorthand`, `container`, `flex`, `grid`,
   `animation`, `animation_runtime`, `user_agent`, and the rest of the
   `lib/chunk*.rs` unit tests.

## Progress

Rust unit tests in `src/` total 258; **53 are ported 1:1** so far. With the
selector-focused tests of `lib/chunk2-4` (14), the tokenizer/parser tests of
`lib/chunk2` (3) and the `properties.rs`/values in-file tests (2), the lane
carries **71 Rust tests ported** (plus one port-only smoke test = 72 Blood
tests).

| Module | Rust tests | Blood tests | Status |
|---|---|---|---|
| tokenizer + token | 2 (lib/chunk2) | 2 | pass |
| parser (stream, values, decls, rules, entry) | 8 (parser/chunk3) + 1 (lib/chunk2) | 9 | pass |
| serialize | 1 | 1 | pass |
| media (types, evaluate, parse) | 8 | 8 | pass |
| calc | 9 | 9 | pass |
| length | 0 | 0 | ported (covered through calc/media) |
| transform | 3 | 3 | pass |
| transform-origin | 2 | 2 | pass |
| selector | 13 | 13 | pass |
| query | 7 | 7 | pass |
| selector tests from lib/chunk2-4 | 14 | 14 | pass (4 keep cascade assertions pending) |
| values: layout (1), parse url (1), calc four (1) | 3 | 3 | pass |
| properties values (10 files) | 0 | 0 | fully ported |
| properties parse/chunk1-5 | 0 | 0 | fully ported |
| properties computed / declarations / mask | 14 | 0 | not ported |
| cascade | 64 | 0 | not ported |
| shorthand / custom / animation / animation_runtime | 9 + 6 + 7 + 12 | 0 | not ported |
| color / container / flex / grid / user_agent | 3 + 0 + 3 + 9 + 8 | 0 | not ported |
| lib/chunk1-7 remaining | 49 | 0 | not ported |

`blood test` (final): picked=72 passed=72 failed=0 refused=0.
`blood lint`: no errors; remaining items are advice/warnings
(`clone_in_loop`, `assertless_test` on the oracle's no-panic test,
`silent_catch` where the oracle used `.ok()?`).

## Layout

| Blood file(s) | Ports |
|---|---|
| `ascii.blood` | ASCII/code-point helpers (new; Blood has no `char` methods) |
| `token.blood` | `token.rs` |
| `tokenizer.blood` | `tokenizer/chunk1.rs` (preprocess + classification) |
| `tokenizer_core.blood` | `tokenizer/chunk2.rs` (cursor, comments, escapes, ident sequence) |
| `tokenizer_consume.blood` | `tokenizer/chunk2.rs` (numeric/string/url/ident-like/unicode-range) |
| `tokenizer_next.blood` | `tokenizer/chunk2.rs` dispatch + `chunk3.rs` (`tokenize`) |
| `tokenizer_tests.blood` | `lib/chunk2.rs` tokenizer tests |
| `number_format.blood` | Rust `f64` Display for CSS serialization (new) |
| `component_value.blood` | `component_value.rs` |
| `serialize.blood` | `serialize.rs` |
| `rule.blood` | `rule.rs` |
| `parser_stream.blood` | `parser/chunk1.rs` (`TokenStream`, constants, flatten) |
| `parser_values.blood` | `parser/chunk1.rs` (component values, blocks, functions, skip) |
| `parser_decl.blood` | `parser/chunk1.rs` (at-rule, declaration) |
| `parser_rules.blood` | `parser/chunk2.rs` + `parser/rules.rs` |
| `parser_entry.blood` | `parser/chunk2.rs` (entry points, import/font-face/keyframes) |
| `parser_tests.blood` | `parser/chunk3.rs` + `lib/chunk2.rs` parser tests |
| `media.blood` | `media.rs` + `media/chunk1.rs` (types, evaluate, equality) |
| `media_parse.blood` | `media/chunk1.rs` (query list/query parsing) |
| `media_condition.blood` | `media/chunk2.rs` (conditions, features, lengths) |
| `media_tests.blood` | `media/chunk2.rs` tests |
| `calc_value.blood` | `calc.rs` (CalcContext, CalcValue, resolve) |
| `calc_parser.blood` | `calc/parser.rs` |
| `calc_entry.blood` | `calc.rs` entry points |
| `calc_tests.blood` | `calc/tests.rs` + `calc/mixed_tests.rs` |
| `length.blood` | `properties/values/length.rs` (`Length`, units) |
| `transform.blood` | `transform.rs` |
| `transform_tests.blood` | `transform.rs` tests |
| `transform_origin.blood` | `transform_origin.rs` (+ its tests) |
| `match_env.blood` | `selector/chunk1.rs` + `chunk2.rs` budget/scope/shadow/sibling state |
| `selector_types.blood` | `selector.rs` + `selector/chunk1.rs` (Specificity, An+B, PseudoClass, ...) |
| `selector_compound.blood` | `selector/chunk1.rs`-`chunk3.rs` (attr/pseudo/compound matching) |
| `selector_complex.blood` | `selector/chunk3.rs`, `chunk4.rs`, `chunk6.rs` (complex/relative/list matching) |
| `selector_tokenize.blood` | `selector/chunk4.rs` + `chunk5.rs` (parts, tokens, comma split) |
| `selector_parse.blood` | `selector/chunk4.rs` + `chunk5.rs` (complex/compound parsing) |
| `selector_helpers.blood` | `selector/chunk6.rs` (attribute parsing, :lang, :link, :defined) |
| `simple_selector.blood` | `lib/chunk1.rs` (`SimpleSelector`) |
| `selector_tests.blood`, `selector_lib_tests.blood` | selector tests (chunk6/6b + lib chunks) |
| `state.blood` | `state.rs` |
| `query.blood` | `query.rs` |
| `query_tests.blood` | `query.rs` tests |
| `equals.blood` | structural equality (Rust `derive(PartialEq)` counterparts) |
| core DOM files (`arena.blood`, `document.blood`, ...) | vendored from the completed `core-port` lane (unmodified; see below) |

## Vendored core DOM

`selector`, `query` and `state` operate over `cruor_core::Document`/`NodeId`.
The library files of the completed core port (21 `.blood` files, no tests) are
copied into this lane unmodified, under their `cruor_core` namespace, exactly
like `html-port` does. They are upstream copies, not part of this port's size
accounting; `core-port` keeps its own 120-test suite. Main-engine files
qualify them as `cruor_core.Document` etc. (Blood has no `use` imports).

## Ownership-model changes (forced by Blood)

- **No `usize`.** Every index/count is `u64`.
- **No references or lifetimes.** Structs that borrowed slices in Rust own a
  `Vec` and return owned snapshots (`TokenStream.peek`, `MediaParser.peek`).
- **No `Rc`/`RefCell`.** The selector match memo and the media color-scheme
  cell are replaced by explicit values (see below).
- **`char` becomes `u32`.** The tokenizer stores `Vec<u32>` code points.
- **`String` becomes `str`.**
- **`impl` blocks are not Blood syntax** (only trait impls are): methods are
  companion functions `fn Type.name(...)`.
- **No global or thread-local state.**
  - Media: the color-scheme override is an explicit `Option<ColorScheme>`
    parameter of `current_color_scheme`; `with_color_scheme` has no equivalent.
  - Calc/Length: the viewport is an explicit `*_with` argument; the plain
    functions use the initial 1280x720 the oracle's thread-local starts with.
  - Selector/query/state: `MatchEnv` carries the step budget, depth, pass
    depth, `:scope` root, `StateContext`, `ShadowContext` and the sibling
    cache; `state.rs` predicates take a `StateContext`; `StylePassScope` /
    `MatchScope` / `ShadowContextScope` guards become explicit
    `MatchEnv.enter_*` / `exit_*` calls.
- **No operator overloading.** `Specificity + Specificity` is
  `Specificity.add`; `+=` is an assignment of that call.
- **`Box<T>` stays** for recursive media conditions (`Box.new(x)`, `.get()`).
- **Equality is explicit.** `f64`/`f32` payloads have no `Eq`, so
  `equals.blood` and per-module helpers mirror the derived `PartialEq`.

## Module-level redesigns

- **Selector match memo dropped** (`selector/chunk1.rs` MATCH_MEMO): a pure
  performance cache; verdicts are identical without it.
- **Selector sibling cache kept** inside `MatchEnv` (a `SiblingCache` with an
  `active` flag, `Map<NodeId, SiblingTable>` and the tables-built counter so
  `nth_of_type_reuses_one_sibling_table` keeps its assertion).
- **Document identity** uses `Document.arena_id()` instead of a pointer
  address.
- **`Rule` equality** etc. are the `equals.blood` helpers.

## Name collisions resolved (Blood has one namespace per package)

| Rust modules | Blood names |
|---|---|
| `media::evaluate` / `calc::evaluate` | `evaluate_media` / `evaluate_calc` |
| `media::split_top_level_commas` / `selector::split_top_level_commas` | `split_top_level_commas` / `split_selector_top_level_commas` |

## Semantic notes / deviations

- `number_format.format_number` reproduces Rust `f64` Display for integral
  values up to 2^53 (no `.0` suffix, no exponent); beyond that and for
  subnormal magnitudes it falls back to Blood's `show`, which can differ in
  the last digits from Rust. This matters because the parser re-tokenizes
  serialized values (a `2.0px` dimension would otherwise change its
  `NumberType`).
- Parser nesting caps (`MAX_COMPONENT_NESTING = 256`, `MAX_RULE_NESTING = 32`)
  are `u64`.
- `read_identifier` accepts every non-ASCII code point as a letter instead of
  Rust's exact `char::is_alphanumeric` Unicode tables (only differs for
  non-ASCII punctuation, which CSS does not put in identifiers).
- 4 tests from `lib/chunk2-4` keep their selector assertions and note the
  cascade assertions as pending until the cascade is ported.
