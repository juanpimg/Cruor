# bigint: arbitrary-precision integers

Signed multi-precision integers for the JS BigInt work. Blood 0.0.19,
namespace `cruor`.

## Files

- `bigint.blood`: representation, magnitude helpers and the public API.
- `bigint_tests.blood`: `test` blocks covering the required cases. **Not
  run**: this task forbids compiling or running the Blood toolchain, so the
  tests are written but unverified by execution.
- `NOTES.md`: this file.

## Representation

```blood
pub struct BigInt { sign: i64, mag: Vec<u32> }
```

`mag` is little-endian base 2^32 (limb 0 is least significant) and `sign` is
-1, 0 or 1. Canonical form is an invariant:

- no high zero limbs in `mag`;
- `sign == 0` exactly when `mag` is empty;
- the zero value is `sign 0` with an empty `mag`, so **-0 does not exist**:
  parsing `"-0"`, negating zero and subtracting equal values all produce it.

A zero sign with a non-empty magnitude is unrepresentable through the public
API; `big_make` is the only constructor and it normalizes.

## Exported symbols

```blood
pub struct BigInt
pub fn big_from_str(s: str) -> Option<BigInt>
pub fn big_to_str(b: BigInt) -> str
pub fn big_add(a: BigInt, b: BigInt) -> BigInt
pub fn big_sub(a: BigInt, b: BigInt) -> BigInt
pub fn big_mul(a: BigInt, b: BigInt) -> BigInt
pub fn big_cmp(a: BigInt, b: BigInt) -> i64
pub fn big_from_u64(v: u64) -> BigInt
```

Everything else is private and prefix-named `big_`: `big_norm`, `big_make`,
`big_mag_cmp`, `big_mag_add`, `big_mag_sub`, `big_mag_mul_add_small`,
`big_mag_div_small`, `big_neg`. Test helpers are `big_test_none`.

## Semantics

- **Parsing** (`big_from_str`): an optional `-` or `+`, then one or more
  ASCII decimal digits. Anything else is `None`, including the empty string,
  a lone sign, whitespace, underscores, `0x` prefixes and embedded letters.
  Leading zeros are accepted (`"0000123"` is 123), and all-zero input
  canonicalizes to zero regardless of sign.
- **Formatting** (`big_to_str`): shortest decimal, `-` only when negative,
  `"0"` for zero.
- **Add/sub**: same signs add magnitudes; opposite signs compare magnitudes,
  subtract the smaller from the larger and keep the larger side's sign.
  `big_sub(a, b)` is `big_add(a, -b)`.
- **Multiply**: schoolbook, `res[i + j]` accumulating the cross products.
  With u64 intermediates the worst case is exactly
  `(2^32 - 1)^2 + 2 * (2^32 - 1) = 2^64 - 1`, so no intermediate overflows.
- **Compare**: signs first (-1 < 0 < 1), then magnitude for equal signs,
  reversed when both are negative.
- **from_u64**: peels 32-bit limbs; 0 becomes canonical zero.

## Complexity

`n` is the limb count. Add/sub/compare are O(n); multiplication is O(n²);
parsing is O(n²) (one mul-add by 10 per digit); formatting is O(n²) (one
division by 10 per decimal digit). That is fine for the intended sizes; fast
multiplication (Karatsuba) and full big/big division are out of scope here.

## Assumptions and decisions

- **Same namespace, no imports.** The module stands alone; the only `std`
  use is `std.text.from_scalar` to turn a digit code into text.
- **No JS interop and no limits.** This is the arithmetic core only: no
  `BigInt` JS object, no digit caps, no AsIntN/AsUintN wrapping, no bitwise
  ops. Those belong to the JS binding layer that will consume this module.
- **Owned values everywhere.** The public API takes and returns `BigInt` by
  value, matching the requested signatures; internal helpers take `[u32]`
  slice views (`view_of`) so they only borrow magnitudes.
- **Signed i64 sign field** exactly as requested, even though three states
  would fit a smaller type; arithmetic always keeps it in {-1, 0, 1}.
- **Test helper** `big_test_none` matches `Option<BigInt>` to a bool because
  `Option` equality would need `BigInt` to derive `Eq`, which the requested
  struct does not.
- **u64 literal caution in tests**: `18446744073709551615` does not fit i64,
  so the u64 maximum is reached through `std.u64.MAX`, while its decimal
  text appears only in expected strings.

## Constraints followed

- `let` is used without `mut`; no `mut` parameters are needed, so call sites
  stay plain (no `move` either: nothing is declared `move`).
- No `as` casts (`.to_u32()`/`.to_u64()` conversions), no imports, `//`
  comments only, one statement per line, no trailing `;`.
- `bigint.blood` is well under the 400-line target; no file approaches the
  500-line cap.

## Timebox

Written in one batch (attempt 1 of 3); no simplification was needed.
