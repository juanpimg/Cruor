# pfilter - encode-side PNG row filtering

Status: incubator module, **not compiled and not executed** (the task forbids
running `blood`, `cargo` or the test suite). The code follows the style of
`src/png_dec.blood` / `src/png.blood` and the Blood 0.0.19 rules in the brief.

## Files

- `pfilter.blood` (namespace `cruor`, 102 lines) - the module.
- `pfilter_tests.blood` - `test` blocks plus `pf_`-prefixed helpers. Not wired
  into the package and never run.
- `NOTES.md` - this file.

No `package.blood` is added: the incubator is deliberately not part of the
build, so the module stays isolated from the main package.

## Exported symbols

```
pub fn pf_filter_row(filter: u8, row: [u8], prev: [u8], bpp: u64, mut out: Vec<u8>)
pub fn pf_choose(row: [u8], prev: [u8], bpp: u64) -> u8
pub fn pf_score(filter: u8, row: [u8], prev: [u8], bpp: u64) -> u64
```

Private helpers (all `pf_`): `pf_filtered_byte`, `pf_left`, `pf_up`,
`pf_up_left`, `pf_paeth`, `pf_abs_i64`, `pf_signed_abs`.

`pf_filter_row` is the exact inverse of the `unfilter` loop in
`src/png_dec.blood`; `pf_paeth` is the same predictor as `png_dec`'s `paeth`
(ISO/IEC 15948 §9.4: `p = a + b - c`, prefer `a`, then `b`, then `c`).

## Assumptions and decisions

- **`prev` semantics**: `prev` is the previous *unfiltered* scanline. An empty
  `prev` is a zero row. `prev[i]` and `prev[i - bpp]` are read only when the
  index is `< prev.len()`; a short `prev` behaves as if padded with zeros and
  extra bytes of a long `prev` are ignored. Nothing traps when the lengths of
  `row` and `prev` differ.
- **`bpp`**: filter unit in bytes (bytes per pixel; 1 for sub-byte depths).
  `bpp == 0` is not meaningful but cannot trap: `i >= bpp` is always true, so
  the "left" byte is the current byte and the filtered byte is 0. Callers
  should pass at least 1.
- **Arithmetic**: filter math is done in `u64` and masked with `& 255` before
  `.to_u8()`, mirroring `png_dec`'s `recon`. No `u8` subtraction or addition
  can overflow-trap.
- **Unknown filter ids**: an id outside 0..4 is encoded as None (the byte is
  copied). `pf_score` scores it as None too, which keeps `pf_choose`
  consistent.
- **`out`**: `pf_filter_row` appends exactly `row.len()` bytes; it does not
  clear `out` first, so a caller can build a whole filtered image in one Vec.
- **Score heuristic**: `pf_score` is the sum of absolute values of the
  filtered bytes read as *signed* 8-bit values (`128..255` count as
  `256 - v`), the heuristic recommended by the PNG spec.
- **Tie-break**: `pf_choose` keeps the lowest filter id on equal scores
  (None, Sub, Up, Average, Paeth in that order). Consequently a pure ramp
  starting at 0 can pick Paeth, while `[10, 20, 30, 40]` picks Sub because Sub
  and Paeth tie at 40.
- **No imports**: `Vec`, `[u8]` and integer conversions are built in.

## Tests

`pfilter_tests.blood` covers: identity for filter 0; Sub/Up/Average/Paeth
known vectors (hand computed, including the `10 - 20 = 246` wrap); `bpp` 1, 3
and 4; short and long `prev`; unknown filter id; signed-magnitude scoring;
`pf_choose` on an all-zero flat row (None), a gradient (Sub), a repeated row
(Up) and with `bpp` 3/4; mismatched lengths; and a round-trip test that undoes
every filter with the `png_dec` reconstruction rule for `bpp` 1, 3 and 4.

The expected values were derived by hand; since nothing was executed, treat a
future test run as the real verification. All vectors were checked twice
during the timebox, so no attempt was dropped and no simplification was
needed.
