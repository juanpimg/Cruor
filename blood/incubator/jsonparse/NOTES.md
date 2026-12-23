# jsonparse

A JSON parser into a generic tree, independent from the JS engine
(`src/json.blood`). Written in Blood 0.0.19 for the Cruor port.

## Files

- `jsonparse.blood` - the module (391 lines, under the 400-line target and
  well under the 500-line cap).
- `jsonparse_tests.blood` - `test` blocks; not compiled or run in this task.
- `NOTES.md` - this file.

## Exported symbols

- `enum JsonVal { Null, Bool(bool), Num(f64), Str(str), Arr(Vec<JsonVal>),
  Obj(Vec<(str, JsonVal)>) }` - owns all strings and collections; the tree
  does not reference the source text.
- `json_parse(input: str) -> Option<JsonVal>` - a complete document or
  `Option.None`.
- `json_get(v: JsonVal, key: str) -> Option<JsonVal>` - object member lookup.
- `json_str(v: JsonVal) -> Option<str>` - string payload.
- `json_u64(v: JsonVal) -> Option<u64>` - exact non-negative integer payload.

Everything else is `priv` and file-local: `JsonDepthCap`, `JsonParser` and its
methods, `json_is_ws`, `json_is_digit`, `json_char_len`, `json_hex_digit`,
`json_hex4`, `json_obj_put`. Every top-level symbol starts with `Json` or
`json_`.

## Grammar and decisions (RFC 8259)

- Full grammar: objects, arrays, strings with `\" \\ \/ \b \f \n \r \t` and
  `\uXXXX`, numbers `-?(0|[1-9][0-9]*)(.[0-9]+)?([eE][+-]?[0-9]+)?`, `true`,
  `false`, `null`, and the four JSON whitespace bytes (space, tab, LF, CR).
- Any malformed input returns `Option.None`; nothing traps. Byte reads and
  slices are bounds-checked before use, the recursion is capped, and
  `std.num.parse_f64` failures are handled with `??`.
- Trailing garbage after the top-level value is rejected (`1 2`, `{}x`,
  `truefalse`).
- Depth cap: `JsonDepthCap = 512` nested containers parse; 513 return
  `Option.None`. The depth counter lives in the parser cursor and is
  restored after each container.
- Duplicate object keys: the LAST value wins, matching `JSON.parse` in
  browsers; the member keeps the position of its first occurrence. This is
  implemented at insertion (`json_obj_put`), so the tree holds one entry per
  key, and `json_get` also scans all entries and keeps the last if one ever
  appears twice.
- Strings: a high surrogate followed by a `\uXXXX` low surrogate combines
  into one scalar. A lone surrogate becomes U+FFFD (the documented limitation
  of `str`, which is UTF-8 and cannot store a surrogate). Raw control bytes
  below 0x20 are rejected.
- Numbers: the grammar is validated before conversion. Values beyond the
  f64 range become +/-infinity (ECMAScript `JSON.parse` behaviour; the sign is
  kept when `parse_f64` itself fails) and tiny values underflow to 0. `-0`
  keeps its sign.
- `json_get` only looks into objects: it returns `Option.None` for arrays,
  scalars, missing keys and non-objects (no numeric array indexing).
- `json_u64` accepts only finite, non-negative numbers that are exactly an
  integer below 2^64 (round-trip check), so `3.0 -> Some(3)`, while `-1.0`,
  `1.5`, NaN, infinity and `1e20` return `Option.None`. `-0.0` yields
  `Some(0)`.
- `json_str` returns `Option.None` for every non-string value.

## Assumptions

- `std.num.parse_f64` accepts every string matching the JSON number grammar
  and returns infinity on overflow rather than failing; the code still
  handles a failure with a sign-aware infinity fallback.
- `str` is UTF-8 and `std.text.from_scalar` accepts any scalar; surrogates
  are replaced before the call.
- `.clone()` is available structurally on `JsonVal` (its fields are `Clone`);
  the parser only clones at ownership boundaries (source text into the cursor,
  keys inserted into objects, payloads read out of a borrow).

## Tests (not run)

`jsonparse_tests.blood` covers: object members, empty containers, arrays,
nesting, every string escape, `\uXXXX`, surrogate pairs, lone surrogates,
number forms (`0`, `-0`, `1`, `-1.5`, `1e3`, `1E+2`, `2.5e-1`, `-12.75e2`),
malformed numbers, duplicate-key policy, trailing garbage, malformed
documents (including a raw control byte), the depth cap (512 vs 513),
whitespace, literals, and the `json_get` / `json_str` / `json_u64` helpers.

## Verification status

No Blood compiler, `cargo` or tests were run: the task forbids compilation.
Only existing sources under `blood/src` were read for reference. The module
and tests are therefore unverified against the compiler; the timebox was one
long batch with no retries needed.
