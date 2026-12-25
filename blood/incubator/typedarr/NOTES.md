# typedarr - typed-array storage model

The storage model behind `ArrayBuffer` / `TypedArray` / `DataView`, written as
a standalone Blood module (namespace `cruor`) with no dependencies beyond the
Blood standard library.

## Files

| file | lines | contents |
| --- | --- | --- |
| `typedarr.blood` | 252 | `TaBuf` and the element read/write/conversion logic |
| `typedarr_tests.blood` | 87 | illustrative `test` blocks (NOT run) |
| `NOTES.md` | - | this file |

## Exported symbols

- `TaBuf` - byte buffer + element kind + element count.
- `ta_new(kind, len) -> TaBuf` - zeroed buffer.
- `ta_from_bytes(kind, bytes) -> TaBuf` - wrap existing bytes.
- `ta_get(b, i) -> f64` - numeric read, wrapping index.
- `ta_set(mut b, i, v)` - numeric write with JS truncation.
- `ta_len(b) -> u64` - element count.
- `ta_byte_len(b) -> u64` - byte count.
- `ta_byte(b, i) -> u8` - raw byte read (the `DataView.getUint8` view).

Kinds (ES2023 24.1.1.4, Table 74): `0` u8, `1` i8, `2` u16, `3` i16, `4` u32,
`5` i32, `6` f32, `7` f64.

## Assumptions and decisions

- **Little-endian.** Typed arrays are native-endian (ES2023 25.1.2.1). Every
  target Cruor supports is little-endian, so the module assumes it instead of
  carrying a swap branch. Bytes are assembled/disassembled with shifts.
- **Wrapping index.** `ta_get`/`ta_set` use `i % len`, per the task. A
  zero-length view reads `0.0` and ignores writes (JS has no zero-length
  index to wrap, so this is the documented degenerate case).
- **JS numeric conversion.** Integer writes go through an exact `ToUint32`
  computed from the f64 bits (`ta_to_uint32`), then keep the low N bits;
  signed kinds reinterpret those bits on read (`u8.to_i8()` etc.). This is
  correct for every finite f64, including values beyond `i64` where a
  saturating cast would lose the low bits the modulo needs. NaN and the
  infinities map to 0 (ES2023 7.1.7).
- **f32 rounding.** `ta_f32_bits` rounds f64 to f32 with round-to-nearest,
  ties-to-even using integer arithmetic on sign/exponent/significand
  (normals, subnormals and the carry to the smallest normal included);
  `ta_f32_to_f64` widens back exactly. The stdlib offers the simpler path
  `v.to_f32()` + `std.f32.to_bits(...)` / `std.f32.from_bits(...)`; it is not
  used so the storage model owns its conversion rather than depending on
  codegen casts. Both algorithms were validated against an independent
  Python model (thousands of random values, all f32 tie cases, 5000 random
  bit patterns) before being written in Blood; the model lives outside the
  repo and is not part of the deliverable.
- **f64** stores/loads via `std.f64.to_bits` / `from_bits` (exact bitcast).
- **Unknown kind** (`> 7`) behaves as u8 for width, read and write, so a
  corrupt kind can never run past the buffer.
- **`ta_from_bytes`** takes `len = bytes.len() / elem_size` (floor). Trailing
  bytes are kept and remain visible through `ta_byte`/`ta_byte_len`, like an
  ArrayBuffer larger than its view.
- **Mutation model.** `ta_set` takes `mut b: TaBuf`; Vec contents are
  mutated in place, so the caller observes the writes after the call.
- **Bounds.** `ta_byte` is the DataView-style checked access: an index past
  the byte buffer traps (JS throws). `ta_new` multiplies `len` by the element
  size, so an absurd `len` traps on u64 overflow (JS throws RangeError for an
  oversized ArrayBuffer).

## Verification

No compilation, no `blood test`, no `cargo` and no git operations were run
(workspace rules). The tests in `typedarr_tests.blood` are written to the
requested cases (u8 300 -> 44, i8 -1, u16 little-endian bytes, i32 negative,
f64 roundtrip, f32 approximate, wrapping index, zero length) plus
`ta_from_bytes` and NaN/infinity cases, but they have not been executed.

Timebox: one implementation attempt was enough because the bit-level
algorithms were validated before writing Blood; nothing had to be
simplified.
