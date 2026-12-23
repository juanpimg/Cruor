# httprange

HTTP byte-range handling in pure Blood (namespace `cruor`, no imports): parse a
`Range` field value, serialize a range, format `Content-Range`, and clamp a
range to a representation of known length. Reference: RFC 9110 section 14.

## Files

| File | Purpose |
| --- | --- |
| `httprange.blood` | The module: one public type, four public functions, private helpers. |
| `httprange_tests.blood` | `test` blocks and small helpers. Written, **not run**. |
| `NOTES.md` | This document. |

Every top-level symbol is `Range`/`range_`-prefixed, including the private
helpers (`RangeSpec`, `range_is_ows`, `range_trim_start`, `range_trim_end`,
`range_find_byte`, `range_eq_ci`, `range_parse_num`, `range_parse_one`).

## Public API

| Symbol | Meaning |
| --- | --- |
| `RangeSpec { start: u64, end: u64 }` | Inclusive byte interval; `start <= end` when resolved. |
| `range_parse(header: str, total: u64) -> Option<RangeSpec>` | `Range` value to the first satisfiable range. |
| `range_serialize(r: RangeSpec) -> str` | `"bytes=start-end"`; no validation. |
| `range_content_range(r: RangeSpec, total: u64) -> str` | `"bytes 0-99/1234"`, or `"bytes */1234"` when unsatisfiable. |
| `range_apply(r: RangeSpec, total: u64) -> Option<RangeSpec>` | Clamp `end` to `total-1`; `None` when nothing is selectable. |

## Grammar accepted

    Range = "bytes" "=" ( int-range / suffix-range )
    int-range    = first-pos "-" [ last-pos ]
    suffix-range = "-" suffix-length

- The unit is matched ASCII-case-insensitively (`BYTES` works); any other unit
  (`items`, `pages`, ...) is rejected.
- OWS (SP/HTAB) is trimmed around the whole value and after `=`. OWS around
  `=` (`bytes =0-1`) is rejected: the RFC grammar has none there.
- Multi-range values (`bytes=0-99,200-299`) use only the first range-spec; the
  rest, including a trailing comma, is ignored. `multipart/byteranges` is out
  of scope.
- `start-end`, `start-` and `-suffix` are the only forms. Extra `-`, empty
  numbers, or any non-digit byte make the value invalid.

## Decisions and assumptions

- **Non-empty representations only.** `total == 0` makes every range
  unsatisfiable, so `range_parse` and `range_apply` return `Option.None`.
- **`start >= total` is rejected**, not clamped to an empty range: RFC 9110
  calls it an unsatisfiable range. `range_apply` behaves the same way.
- **`last-pos` past the end is clamped** to `total-1` (RFC 9110 section
  14.1.2: a last-byte-pos greater than the length means "through the end").
  A parsed range is therefore already clamped; `range_apply` is idempotent.
- **Suffix:** `-n` selects the last `min(n, total)` bytes, so `bytes=-5000` on a
  1234-byte file is `0-1233`. `bytes=-0` is rejected (it selects no byte).
- **`start > end` is rejected** (invalid range-spec, header ignored), matching
  the RFC's rule that an invalid range set is ignored.
- **Saturating arithmetic.** Header numbers are parsed with saturating
  multiply-add at `u64.MAX`; the suffix and last-pos paths then take `min`
  with `total`. Positions are bounded by `str.len()`, so no addition can
  overflow.
- **u64 offsets.** Representation length and offsets are `u64`; converting
  from the platform's `usize` is the caller's job.
- **No validation in `range_serialize`.** It formats whatever it is given;
  pass a resolved range. `range_content_range` clamps through `range_apply`.
- **Header value only.** No field-name parsing, no `If-Range`, no
  `Accept-Ranges`, no 206 response assembly.

## Tests (written, not run)

`httprange_tests.blood` covers each form (`start-end`, `start-`, `-suffix`),
suffix larger than the file, `end` past the file, unsatisfiable start, invalid
ranges, junk headers, zero total, multi-range (first wins), OWS and unit case,
serialize output, serialize roundtrip, `Content-Range` formatting (including
`*`), `range_apply` clamping and a parse-then-apply idempotence loop over
several totals.

They were not compiled or executed: this port performs no compilation, and the
module lives in `incubator/`, outside the compiled tree.
