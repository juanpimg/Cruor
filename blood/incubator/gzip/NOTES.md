# Gzip container reader (incubator)

One-shot gzip member decoding (RFC 1952) for the Blood engine, written in
Blood 0.0.19. The DEFLATE payload is delegated to Blood's own
`std.compress.deflate.inflate_raw`; only the gzip container and the IEEE
CRC-32 are implemented here. No imports, namespace `cruor`, every top-level
symbol prefixed `gzip_`.

## Files

| File | Lines | Contents |
| --- | --- | --- |
| `gzip.blood` | 117 | The container reader, namespace `cruor`. |
| `gzip_tests.blood` | 149 | `test` blocks with handcrafted hex fixtures. |
| `NOTES.md` | this file | Decisions and assumptions. |

## Exported symbols

- `pub fn gzip_is_gzip(bytes: [u8]) -> bool` - the two magic bytes `1f 8b`.
- `pub fn gzip_header_len(bytes: [u8]) -> Option<u64>` - header length, or
  `Option.None` when truncated / invalid.
- `pub fn gzip_inflate(bytes: [u8]) -> Vec<u8> fails { Bad }` - header + raw
  DEFLATE; the trailer is ignored.
- `pub fn gzip_crc(bytes: [u8]) -> u32` - CRC-32 IEEE of the given bytes, the
  value the gzip trailer stores little-endian.

Private helpers are `gzip_zero_at` (NUL search for FNAME/FCOMMENT) and, in
the test file, `gzip_hex_nibble`, `gzip_hex_bytes` and `gzip_expect_bytes`.
Constants are lower-case `gzip_*` (e.g. `gzip_magic0`, `gzip_header_min`,
`gzip_max_out`, `gzip_crc_poly`) to honour the mandated prefix; the rest of
the repo writes constants in SCREAMING_SNAKE.

## Format coverage

- Header: magic `1f 8b`, CM = 8 (deflate), FLG, MTIME, XFL, OS (10 bytes).
- Optional fields, in RFC order: FEXTRA (little-endian XLEN + data), FNAME
  and FCOMMENT (zero-terminated), FHCRC (two bytes).
- FTEXT (0x01) is ignored: it is a hint and adds no bytes.
- Reserved flag bits 0xE0 make the header invalid, per RFC 1952.
- Payload: raw DEFLATE via `std.compress.deflate.inflate_raw(payload, max_out)`.
- Trailer: 8 bytes (CRC-32 LE, ISIZE LE) are skipped, never verified.

## Validation and limits

- Inputs shorter than 10 bytes, wrong magic, CM != 8 or reserved flag bits
  return `Option.None` from `gzip_header_len`; every field read is guarded by
  a length check, so nothing traps.
- `gzip_inflate` fails with `Bad { at: 0 }` for a bad header and with
  `Bad { at: start }` (the payload offset) when `inflate_raw` fails
  (malformed/truncated DEFLATE or output over the cap).
- Output is capped at `gzip_max_out` = 67 108 864 bytes (64 MiB), the same
  ceiling as `std.compress.gzip.DEFAULT_MAX_OUT`, to refuse decompression
  bombs. Raise it when the module is used for large bodies.
- The CRC is bitwise (no 256-entry table): slower than `png.blood`'s table
  version but allocation-free and enough for trailer verification of small
  documents. Swap in a table if it shows up in a profile.

## Assumptions

- `std.compress.deflate.inflate_raw(input: [u8], max_out: u64) -> Vec<u8>
  fails { Error }` (from `blood guide std`), and `?? fail Bad { .. }` maps a
  failure to another error, as `derive_query.blood` does with
  `?? fail QueryError.MissingField { .. }`.
- `inflate_raw` stops at the final DEFLATE block. `gzip_inflate` strips the
  8-byte trailer before calling it, so the common case does not depend on
  that; bytes after the first member (concatenated gzip members) are not
  decoded.
- Passing a `Vec<u8>` where `[u8]` is expected is a view, as in the other
  incubator modules.
- `gzip_crc` computes the CRC of whatever slice it is given; it is not a
  trailer reader. Callers compare it with the little-endian trailer field
  (see the test that extracts it from the fixture).

## Tests

`gzip_tests.blood` covers the magic sniff, base/FNAME/FEXTRA+FCOMMENT+FHCRC
header lengths, FTEXT, invalid headers (bad magic, CM, reserved bit,
truncation in every optional field), CRC of known strings (`hello`, `abc`,
empty), inflation of a full "hello" member (plain, with FNAME, and with
extra+comment+header CRC), the trailer CRC/ISIZE fields, and `Bad` for bad
magic, a truncated header, a header without payload and a corrupt DEFLATE
stream.

They were **not run**: this task forbids compiling or running Blood, so the
test file is unverified by the toolchain. Fixtures for the full members were
generated offline with Python (`gzip.compress(b"hello")` and
`zlib.compressobj(6, zlib.DEFLATED, -15)`), so their DEFLATE payload and
trailer are real; the expected CRC values come from `zlib.crc32`.

## Integration (not done here)

A content-encoding hook would sniff `gzip_is_gzip`, inflate with
`gzip_inflate`, and optionally verify the trailer with `gzip_crc`. This task
forbids editing existing files, so no integration was made.
