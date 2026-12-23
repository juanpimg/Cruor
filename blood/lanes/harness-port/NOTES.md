# harness-port: Rust `cruor-test-harness` -> Blood

Namespace: **`cruor_harness`** (the oracle crate is `cruor-test-harness`; the lane
package is `cruor_harness_port`). Files live at the lane root, like the other
`blood/lanes/*` packages. Nothing in this lane was compiled or run: the task
forbids invoking the Blood compiler.

## What was ported

The whole engine-independent surface of `crates/test_harness`:

- the conformance-gate constants, the documented tokenizer multiset gaps and
  the allowlist helpers (`lib.rs`);
- the JSON codec that replaces `serde`/`serde_json` (`json.blood`,
  `json_value.blood`);
- tokenizer fixture loading, `doubleEscaped` decoding, expected-token
  parsing/normalization, parse-error normalization and run planning
  (`tokenizer_harness.rs`);
- the complete `parseDat()` state machine for tree-construction fixtures,
  `.json` case loading, fragment contexts and script-mode expansion
  (`tree_harness.rs`);
- the **whole** legacy html5lib serializer pipeline: fixture parsing, token
  splitting, meta-charset injection, whitespace stripping, optional-tag
  omission and serialization (`serializer_harness/*`), which needs no engine;
- WPT CSS fixture extraction: JS string decoding (with surrogate pairing),
  `testParsing`/`testANB` call extraction, An+B canonicalization, exclusion
  policy, declaration checks and preprocessing plans (`css_harness.rs`,
  `css_harness/expanded.rs`);
- Test262 metadata/allowlist/manifest/tree/harness-include handling, outcome
  types, negative-test judging, variant policy, suite counts and gate
  decisions (`test262/*`);
- WPT manifest reading, fixture planning, inline-script and element-id
  extraction, shim result shaping/validation and gate reporting (`wpt/*`);
- CLI argument parsing and the gate's allowlist arithmetic (`main.rs`,
  `run.rs` -> `gate.blood`);
- path and error helpers shared by the above (`paths.blood`,
  `text_util.blood`, `errors.blood`).

| Blood file(s) | Ports |
|---|---|
| `lib.blood` | `lib.rs` (constants, allowlists, multiset-gap logic, path roots) |
| `json.blood`, `json_value.blood` | serde/serde_json usage (own RFC 8259 codec) |
| `tokenizer_types.blood`, `tokenizer_harness.blood` | `tokenizer_harness.rs` |
| `tree_harness.blood` | `tree_harness.rs` |
| `serializer_types.blood`, `serializer_harness.blood`, `serializer_optional.blood`, `serializer_optional_tags.blood`, `serializer_serialize.blood` | `serializer_harness/*` |
| `css_harness.blood`, `css_anb.blood` | `css_harness.rs`, `css_harness/expanded.rs` |
| `test262_frontmatter.blood` | `test262/frontmatter.rs` |
| `test262_allowlist.blood` | `test262/allowlist.rs` |
| `test262_manifest.blood` | `test262/manifest.rs` |
| `test262_tree.blood` | `test262/tree.rs` |
| `test262_harness.blood` | `test262/harness.rs` |
| `test262_result.blood` | `test262/result.rs` |
| `test262_negative.blood` | `test262/negative.rs` |
| `test262_runner.blood` | `test262/runner.rs` (policy half) |
| `test262_summary.blood` | `test262/summary.rs` (counts/gate half) |
| `test262_async.blood` | `test262/async_run.rs` (verdict half) |
| `test262_modules.blood` | `test262/modules.rs` (resolver half) |
| `wpt_manifest.blood` | `wpt/manifest.rs` |
| `wpt_runner.blood` | `wpt/runner.rs` (deterministic half) |
| `wpt_shim.blood` | `wpt/shim.rs` (constants + API check) |
| `wpt_summary.blood` | `wpt/summary.rs` (gate half) |
| `js_executor.blood` | `js_executor.rs` (contract half) |
| `gate.blood` | `run.rs`, `main.rs` (argument + gate half) |
| `paths.blood`, `text_util.blood`, `errors.blood` | `std::path`/`String` helpers, `Result<_, String>` |

**Tests: 167 Blood `test` blocks** across the lane. The oracle's unit and
integration tests that are engine-independent were ported one by one
(serializer escaping, frontmatter's 8, allowlist's 5, harness includes' 6,
manifest's 3, tree walking's 5, negative's 2, runner's 4, summary's 2, WPT
manifest's 2, WPT script extraction, dat parsing, path helpers, JSON codec).
Additional blocks cover helpers the oracle tested indirectly through the
engine.

## What is not ported (engine seams)

This lane is a standalone package, so it cannot import `cruor_html`,
`cruor_css`, `cruor_js` or `cruor_core`. The parts of the harness that call those
engines are represented by a **plan** (pure fixture work) plus an **evaluate**
function (takes the engine output), so an adapter from the corresponding Blood
lane can plug in without rewriting the harness:

- **Tokenizer execution** (`Tokenizer::new/run`, XML coercion): use
  `plan_tokenizer_runs` then `evaluate_tokenizer_run`. `normalize_engine_tokens`
  accepts a mirrored `EngineToken` stream.
- **Tree construction** (`parse_document`/`parse_fragment`,
  `serialize_dom_for_test`): use `plan_tree_suite_file` then
  `compare_tree_document`.
- **CSS replay** (`parse_stylesheet`, `preprocess_css_*`, `parse_selectors`):
  `plan_wpt_anb_parsing`, `plan_wpt_anb_serialization`,
  `plan_wpt_anb_parsing_curated`, `plan_wpt_input_preprocessing` return plans;
  `evaluate_anb_plan`, `evaluate_curated_anb`, `evaluate_preprocessing` compare.
  `declaration_trim_results` takes the already parsed declaration map.
- **Test262 execution** (`JsRuntime::eval`, modules, async pump, `$262`):
  `skip_reason`, `variants`, `fold_variants`, `check_negative`,
  `async_verdict_from_prints`, `resolve_specifier` are ported; `run_variant`
  and the microtask/timer pump belong to the JS lane.
- **WPT component execution** (`JsRuntime`, HTML parsing): `plan_wpt_fixtures`,
  `inline_scripts`, `element_ids`, `finalize_raw_results` are ported; the
  runtime loop is the seam.
- **ScriptExecutor** (`js_executor.rs`): `ExecutorState`, `ScriptExecution`,
  marker ids and `wrapped_script` are ported; the `execute` implementation and
  the JS prelude/epilogue text stay with the JS lane adapter.
- **CLI loop** (`run.rs`/`main.rs`): `parse_args`, `flag_value` and the
  `GateState` allowlist arithmetic are ported; walking suites and exiting is
  the adapter's job.
- `wpt/testharness_shim.js`: the 244-line JS shim stays in the Rust tree; the
  Blood side keeps `FLUSH`, the required-symbol list and `missing_shim_symbols`.

## serde/serde_json replacement

`json.blood` is an RFC 8259 recursive-descent parser into `JsonValue`
(`null`, `bool`, number lexeme, string, array, object as ordered pairs) with
the decisions of the project's `incubator/jsonparse`:

- depth capped at 512 containers; trailing garbage rejects the document;
- duplicate object keys keep the **last** value at the **first** position;
- `\uXXXX` pairs combine into one scalar; lone surrogates become U+FFFD
  (Blood `str` is UTF-8 and cannot hold a surrogate);
- raw control bytes below 0x20 are rejected.

One deliberate difference from the incubator: numbers keep their **source
lexeme** instead of becoming `f64`. The harness compares counts, indices and
error positions exactly and re-serializes fixtures, so `as_u64`/`as_f64`
convert on demand and `JsonValue.encode` round-trips the text without needing
a float formatter.

`serde::Deserialize` has no Blood counterpart, so every fixture struct is
built by explicit functions (`raw_tokenizer_case`, `raw_serializer_case`,
`tree_case_from_json`, `wpt_entry_from_json`, `test262_manifest_from_value`,
...). Missing fields, wrong types and unknown enum tags return the same
loud errors the `serde` derive would have produced.

## Ownership-model / API changes forced by Blood

- **`Path`/`PathBuf` -> `str`.** `paths.blood` implements join, file name,
  parent, extension, stem, normalization, relative paths and traversal checks
  as POSIX string operations (every fixture path is `/`-separated).
- **No environment access in this lane.** `workspace_root()` takes the root
  and `Test262Tree::discover` takes the already-read `CRUOR_TEST262_ROOT` as
  `from_env`; the CLI adapter reads the environment.
- **`usize` -> `u64`** everywhere (indices, counts, slots), like `core-port`.
- **`Result<_, String>` -> `fails { HarnessError, std.sys.IoError }`** (or
  `Option` for the JSON accessors). `HarnessError` has `Json`, `Fixture`,
  `Missing` and `Invalid` variants with the oracle's messages.
- **No references.** Fixture structures and tokens are passed and returned
  owned; `Option<&SerializerToken>` becomes `Option<SerializerToken>`.
- **No function values.** The oracle's `count(predicate)` and
  `sort_by(|a, b| ...)` closures become explicit loops and named comparison
  helpers; `Vec.sort_by`/`sort_by_key`/`retain` remain (they are used by the
  engine sources).
- **No iterator chains.** `.map/.filter/.collect/.and_then/.is_some_and/
  .unwrap_or` are rewritten as `match`, `while` and `for` loops.
- **HashMap -> `Map`; HashSet -> `Set`; BTreeMap<Vec<u32>, _> -> sorted
  `Vec<(Vec<u32>, _)>`** compared with `compare_code_points`.
- **`Default::default()` -> inherent `.default()`** on every struct that had
  it (`Metadata`, `AllowEntry`, `DirCount`, `SerializerFixtureOptions`, ...).
- **Keyword-driven renames:** the attribute namespace field is `r#namespace`
  (raw identifier, as in `core-port`), and `AllowEntry.test` is
  `AllowEntry.test_path` because `test` introduces a test block. The TOML/JSON
  keys stay `namespace` and `test`.
- **`println!` -> `std.sys.Stdio.eprintln`**: the engine sources only exercise
  the stderr sink, so stdout printing is mapped there (reports stay readable
  and no unverified Stdio API is invented).
- **`Path::display` -> the path string itself; `format!` -> `${...}`
  interpolation; `{}` tuple/index fields -> `.0`, `.1`.**
- **Temp directories in tests -> `std.sys.MemFs`** with `provide`.
- **`is_dir` -> a `Fs.list` probe.** The engine sources exercise no stat call,
  so `fs_is_dir` tries to list the path (`IoError` means "not a directory").
  This is exact for the files the harness walks; a regular file that listed
  successfully would be misread as a directory.
- **`panic!`/`expect` -> `fail HarnessError...`** where an error channel
  exists (the oracle's panics in the CLI loop are not ported).

## Test deviations (exact reasons)

1. `tokenizer_harness::test3_case_369_parse_errors_match_html5lib_order`
   needs the real tokenizer and the vendored `test3.test`; the pure decoding
   and comparison are covered instead.
2. Test262 execution tests (`vendored_subset_runs_real_upstream_cases`,
   `vendored_async_case_completes_through_done`, async runtime tests,
   module loader tests) need the JS runtime; the policy/verdict/resolver
   halves are covered.
3. WPT component runner tests need `cruor_html` + `cruor_js`; the extraction
   and result-shaping halves are covered.
4. Serializer fixture totals (230 cases, 5 suites) need the vendored
   `tests/html5lib-tests/serializer` files; the pipeline itself is complete
   and tested on synthetic tokens.
5. `js_executor::test_document_write_is_captured...` and friends need the
   DOM + JS engine.
6. Tests that create temp directories use `MemFs` (no process/thread id, no
   `remove_dir_all`).
7. `cfg(feature = "js")` gating disappears: this lane ports the modules
   unconditionally and documents the runtime seams.

## Size and verification status

Every `.blood` file is under the 400-line target (largest: `css_harness.blood`
at ~397 lines); the lane is ~8.1k lines including tests. No Blood compiler,
`cargo` or test run was executed (the task forbids it), so the port is
unverified against the compiler; it was written against the syntax and idioms
of the existing `blood/src` and `blood/lanes/core-port` sources.
