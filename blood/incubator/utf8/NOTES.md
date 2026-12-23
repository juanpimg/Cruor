# utf8 - UTF-8 conversion with maximal-subpart replacement

Blood 0.0.19 module for the browser engine's text layer: decode bytes to code
points, encode code points back to bytes, and validate without ever trapping.

## Files

- `utf8.blood` (183 lines) - the module, `namespace cruor`.
- `utf8_tests.blood` (170 lines, 19 `test` blocks) - tests for the public API.
  Written but not executed: the brief forbids running the Blood compiler or
  tests in this workspace, so the tests are the specification of the intended
  behaviour, not a recorded green run.
- `NOTES.md` - this file.

## Public API

```blood
pub fn utf8_next(bytes: [u8], at: u64) -> (u32, u64)
pub fn utf8_decode(bytes: [u8]) -> Vec<u32>
pub fn utf8_encode(cps: Vec<u32>) -> Vec<u8>
pub fn utf8_valid(bytes: [u8]) -> bool
```

`utf8_next` returns one code point and the offset just past it. `utf8_decode`
returns every code point of the slice. `utf8_encode` returns shortest-form
UTF-8. `utf8_valid` reports whether the slice is well-formed UTF-8.

## Decisions

Decoding follows the WHATWG Encoding Standard's UTF-8 decoder (section 4.2),
which is the maximal-subpart rule:

- A lead byte fixes the expected length: `C2-DF` -> 2, `E0-EF` -> 3,
  `F0-F4` -> 4. `C0`, `C1` and `F5-FF` never start a sequence and each become
  one U+FFFD.
- The second byte is range-checked with the boundary guards: `E0` requires
  `A0+` (no overlong 3-byte form), `ED` allows at most `9F` (surrogates are not
  scalar values), `F0` requires `90+` (no overlong 4-byte form), `F4` allows at
  most `8F` (nothing above U+10FFFF). Later bytes must be `80-BF`.
- When a byte fails, only the bytes before it are consumed and one U+FFFD is
  emitted; the failing byte is reprocessed by the next step. This is why
  `ED A0 80` yields three replacements while `E2 82` (truncated) yields one.
- A truncated tail consumes every remaining byte of the sequence and yields
  one U+FFFD. Nothing indexes past the end, so no input traps.
- `utf8_next` past the end returns `(U+FFFD, at)`: it never advances, and
  callers loop `while at < bytes.len()`.
- `utf8_valid` checks the per-step validity flag, not the presence of U+FFFD,
  so a canonically encoded U+FFFD (`EF BF BD`) is valid.
- Encoding writes the shortest form. Surrogates (`D800-DFFF`) and values above
  `10FFFF` are not scalar values and are encoded as U+FFFD, so the output of
  `utf8_encode` is always valid UTF-8.
- `utf8_encode(utf8_decode(bytes))` equals `bytes` for valid input and the
  replacement-normalized form for invalid input.

## Assumptions and limitations

- Byte-oriented only: input is `[u8]`, not `str`, so no prior UTF-8 validity is
  assumed and no string type is involved.
- No streaming state: `utf8_next` is stateless, so a caller decoding a stream
  must keep a truncated tail across chunks itself.
- No BOM handling: `EF BB BF` is decoded as U+FEFF, not stripped. Charset
  conversion (`charset_convert`) owns BOM policy.
- NUL bytes are preserved as U+0000.
- No `unsafe`, no `Rc`/`RefCell`, no casts, no imports; every top-level symbol
  is prefixed `Utf8`/`utf8_`.
