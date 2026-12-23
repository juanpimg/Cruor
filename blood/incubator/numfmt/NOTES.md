# numfmt: JavaScript Number-to-String and toFixed

One self-contained Blood module for ECMA-262 `Number::toString` (radix 10) and
`Number.prototype.toFixed`, plus a test file.

## Files

- `numfmt.blood` - the module (`namespace cruor`).
- `numfmt_tests.blood` - `test` blocks; written but **not run** (this task
  forbids compilation).
- `NOTES.md` - this document.

## Public symbols

- `numfmt_to_str(v: f64) -> str` - ECMA-262 `Number::toString`, radix 10.
- `numfmt_to_fixed(v: f64, digits: u64) -> str` - `Number.prototype.toFixed`.

Everything else is private and prefixed `numfmt_`; the only type is
`NumFmtDecimal` (exact decimal expansion: significant `digits` and `point`,
where `value = digits * 10^(point - digits.len())`).

## How it works

1. **Exact expansion.** A finite positive binary64 is `m * 2^e` with `m < 2^53`,
   read with `std.f64.to_bits` (sign, 11-bit exponent field, 52-bit fraction;
   subnormals use `e = -1074`).
   - `e >= 0`: the value is the integer `m * 2^e`.
   - `e < 0`: the value is `m * 5^-e / 10^-e`.
   The numerator is accumulated in a big integer stored as `Vec<u32>` limbs in
   base 10^9 (multiplication by the small constant 2 or 5). Every decimal digit
   is therefore exact; no floating-point error is involved.
2. **Shortest digits.** For lengths 1..17, the floor (truncation) and the
   ceiling (floor + 1) of the exact digits are rendered as plain decimals and
   parsed back with `std.num.parse_f64`; the first candidate that parses to the
   original `f64` is the shortest round-tripping representation. 17 significant
   digits always suffice for binary64, so the search is bounded. Trailing zeros
   are trimmed and a carry that lengthens the digit string bumps `point`.
3. **Layout.** The shortest digits plus `point` are laid out exactly as the
   spec prescribes: plain integer up to 21 digits, `0.` form down to 1e-6, and
   exponential (`1e+21`, `1.5e-7`) outside that range.
4. **toFixed** rounds the same exact expansion at `point + digits` significant
   digits, half away from zero (the spec's "if two, pick the larger n"), then
   pads to exactly `digits` fraction digits. Values at or above 1e21 fall back
   to `numfmt_to_str`, as the spec requires.

`-0` prints as `0`; `NaN` and `±Infinity` print their JavaScript names.

## Assumptions

- `std.f64.to_bits` exposes the IEEE-754 bit pattern and `std.text.push_u64` /
  `push_i64` / `from_scalar` behave as used elsewhere in `blood/src`.
- `std.num.parse_f64` is correctly rounded and accepts long plain decimal
  strings (no exponent). It is used only to select the shortest candidate, and
  it is already the parser behind the engine's own number conversion.
- `Vec<u32>` supports indexing, index assignment and `push`; `str` slicing
  returns a view, so every helper that appends starts from a fresh string.
- The language has no `u128`, hence the base-10^9 limb vector instead of a
  single wide integer.

## Limitations

- Radix is 10 only.
- `toFixed` clamps `digits` to 100; the real spec throws a `RangeError` above
  100, but the signature has no failure channel.
- If `parse_f64` ever disagreed with the engine's rounding, the search falls
  back to a 17-digit truncation (documented in the code); it would still be a
  valid decimal near the value, just not provably the shortest.
- The tests were not executed, per the task constraints.
