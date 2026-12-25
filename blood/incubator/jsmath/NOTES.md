# jsmath

Exact ECMAScript numeric conversions as pure helpers, with no dependency on
`Value` or the interpreter heap. Language: Blood 0.0.19, namespace `cruor`.

## Files

- `jsmath.blood` - the module (all top-level symbols are `Jsm`/`jsm_`).
- `jsmath_tests.blood` - illustrative `test` blocks; **not run** in this
  incubator (there is no package manifest here and the port is never
  compiled).

## Exported symbols

```
pub fn jsm_to_int32(v: f64) -> i64
pub fn jsm_to_uint32(v: f64) -> u64
pub fn jsm_to_int16(v: f64) -> i64
pub fn jsm_int32_mul(a: i64, b: i64) -> i64
pub fn jsm_is_negative_zero(v: f64) -> bool
pub fn jsm_clz32(v: u64) -> u64
```

## Specifications

- ToUint32: ES2023 7.1.7
- ToInt32: ES2023 7.1.6
- ToInt16: ES2023 7.1.8
- Math.imul: ES2023 21.3.2.19
- Math.clz32: ES2023 21.3.2.11
- SameValue and the -0 case: ES2023 7.2.10

## Design

`jsm_to_uint32` decomposes the f64 into sign, biased exponent and significand
with `std.f64.to_bits`, truncates toward zero from the exponent field, and
applies the sign modulo 2^32. This is the same derivation as
`ta_to_uint32` in `incubator/typedarr`, widened to a u64 result. It is exact
for every finite f64, including magnitudes past i64 where a saturating
float-to-int cast would lose the low bits the modulo depends on. NaN, both
infinities, +0 and -0 all map to 0.

`jsm_to_int32` and `jsm_to_int16` reinterpret the u32 result as signed 32-bit
and 16-bit values, returned as i64 so no i32/u32 signedness enters the API.

`jsm_int32_mul` masks the inputs to their low 32 bits while still signed,
then multiplies as u64 (the maximum product, (2^32-1)^2, is below 2^64), masks
again and reinterprets as signed. Masking before converting avoids relying on
how a negative i64 converts to u64.

`jsm_clz32` masks to 32 bits and walks the bits from 2^31 down; the loop stops
at the first set bit, and `n == 0` returns 32 up front.

## Assumptions

- `std.f64.to_bits`, `from_bits`, `is_nan`, `is_infinite` and the bitwise
  operators on u64/i64 exist as used elsewhere in this port (typedarr,
  value.blood).
- f64 comparisons follow IEEE 754, so `NaN != 0.0` is true and `-0.0 == 0.0`
  is true; `jsm_is_negative_zero` therefore needs the sign bit to tell -0
  apart.
- Integer arithmetic in Blood is checked for overflow. The u64 product in
  `jsm_int32_mul` cannot overflow, and all i64 arithmetic stays in range
  (results are in [-2^31, 2^31)).
- `.to_u64()` is only applied to non-negative i64 values, `.to_i64()` only to
  u64 values below 2^32.
- No existing file (including `package.blood`) was edited, so this directory
  is not registered anywhere; it is an incubator module only.
- Nothing was compiled or executed, by design. The test expectations come
  from the ECMAScript definitions, not from a run.
