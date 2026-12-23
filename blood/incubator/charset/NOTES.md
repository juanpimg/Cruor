# charset - HTML charset detection and conversion to UTF-8

Blood 0.0.19 module for the browser engine's byte stream: decide which
encoding an HTML document uses and decode it to UTF-8 without ever trapping.

## Files

- `charset.blood` (429 lines) - the module, `namespace cruor`.
- `charset_tests.blood` (131 lines) - `test` blocks for the public API. Written
  but not executed: the brief forbids running the Blood compiler or tests in
  this workspace, so the tests are the specification of the intended
  behaviour, not a recorded green run.
- `NOTES.md` - this file.

## Public API

```blood
pub fn charset_detect(bytes: [u8]) -> str
pub fn charset_convert(bytes: [u8], label: str) -> Vec<u8>
pub fn charset_latin1_to_utf8(data: [u8]) -> Vec<u8>
```

`charset_detect` returns exactly one of `"utf-8"`, `"windows-1252"`,
`"utf-16le"`, `"utf-16be"`. `charset_convert` always returns valid UTF-8.
`charset_latin1_to_utf8` is the true ISO-8859-1 decoder; it exists because the
Encoding Standard deliberately aliases latin-1 labels to windows-1252, so
`charset_convert` cannot expose real latin-1 under those labels.

## Decisions

Sniffing order (WHATWG HTML §13.2.3.2, simplified):

1. BOM: EF BB BF -> utf-8, FF FE -> utf-16le, FE FF -> utf-16be.
2. `<meta charset=...>` or `<meta http-equiv="content-type"
   content="...charset=...">` in the first 1024 bytes.
3. windows-1252 (the HTML default).

More precisely:

- The `<meta>` prescan works on a lowercase ASCII projection of the first
  1024 bytes: non-ASCII bytes become spaces, so offsets stay aligned and the
  projection is always valid UTF-8. Only `<meta` tags before the first `>`
  are considered; attributes are walked as name/value pairs, so `charset`
  text inside another attribute value is not mistaken for an attribute.
- Labels follow the Encoding Standard's HTML mapping: `utf-8`/`utf8`/
  `unicode-1-1-utf-8` -> UTF-8; `utf-16be` -> UTF-16BE; `utf-16`/`utf-16le`/
  `ucs-2`/`unicode` -> UTF-16LE; everything else (including `iso-8859-1`,
  `latin1`, `us-ascii`) -> windows-1252. A `<meta>` that declares UTF-16 is
  treated as UTF-8, as the prescan algorithm requires.
- windows-1252 uses the full 0x80-0x9F table (0x80 = U+20AC, 0x9F = U+0178,
  ...); the five unassigned slots map to their C1 controls (U+0081, U+008D,
  U+008F, U+0090, U+009D), matching the WHATWG index. 0xA0-0xFF coincide
  with latin-1. 0xE9 therefore becomes C3 A9.
- UTF-16 handles surrogate pairs; unpaired surrogates and an odd trailing
  byte become U+FFFD.
- UTF-8 is validated (continuation bytes, overlong forms, surrogates, range
  above U+10FFFF); each maximal invalid subpart becomes one U+FFFD, per the
  Encoding Standard's UTF-8 decoder.
- A BOM is stripped by `charset_convert` only when it matches the selected
  encoding. With `label == ""` the label is sniffed first, so a BOM is always
  honoured in that mode. An explicit label wins over a conflicting BOM.
- Empty input is not special-cased: it detects as windows-1252 and converts
  to an empty vector.

## Assumptions and limitations

- Simplified prescan: comments and raw-text elements (`<script>`, `<style>`)
  are not skipped, only the `charset` and `http-equiv=content-type` forms are
  recognized, and a tag straddling the 1024-byte boundary is truncated.
- Only the four sniffable encodings are decoded. Legacy single-byte labels
  (`shift_jis`, `gbk`, ...) deliberately fall back to windows-1252 rather than
  silently producing wrong text; adding them means extending
  `charset_label_encoding` and the conversion dispatch.
- NUL bytes are preserved (the HTML tokenizer, not this module, replaces
  them).
- No `unsafe`, no `Rc`/`RefCell`, no casts, no imports; every top-level symbol
  is prefixed `Charset`/`charset_`.
