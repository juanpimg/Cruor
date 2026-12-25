# mime - MIME sniffing and helpers

Blood 0.0.19 module (`namespace cruor`) for the browser engine: identify a
resource's media type from its leading bytes or its file extension, and read
the `charset` parameter of a media type. Pure functions over `[u8]`/`str`; no
imports, no state, no traps on short input.

## Files

- `mime.blood` (337 lines) - the module.
- `mime_tests.blood` (243 lines) - `test` blocks for the whole public API.
  Written but **not executed**: this workspace forbids running the Blood
  compiler or the tests, so they are the specification of the intended
  behaviour, not a recorded green run.
- `NOTES.md` - this file.

## Public API

```blood
pub fn mime_sniff(bytes: [u8]) -> str
pub fn mime_from_ext(ext: str) -> str
pub fn mime_is_image(m: str) -> bool
pub fn mime_charset(m: str) -> Option<str>
```

- `mime_sniff` returns a media type for the byte stream, or
  `"application/octet-stream"` when nothing matches.
- `mime_from_ext` returns a media type for an extension, or
  `"application/octet-stream"` for unknown/empty input.
- `mime_is_image` is true for any `image/*` essence.
- `mime_charset` returns the `charset` parameter value with quotes and
  surrounding whitespace removed, or `Option.None`.

## Decisions

### Magic bytes (mime_sniff)

Checked in this order; the first match wins:

| Bytes | Result |
| --- | --- |
| `89 50 4E 47 0D 0A 1A 0A` | `image/png` |
| `FF D8 FF` | `image/jpeg` |
| `GIF87a` / `GIF89a` | `image/gif` |
| `RIFF` + 4 size bytes + `WEBP` at offset 8 | `image/webp` |
| `BM` | `image/bmp` |
| `00 00 01 00` | `image/x-icon` (ICO, not CUR) |
| `wOFF` | `font/woff` |
| `wOF2` | `font/woff2` |
| `1F 8B` | `application/gzip` |
| `28 B5 2F FD` | `application/zstd` |
| `%PDF-` | `application/pdf` |

Every comparison is bounds-checked, so an empty or one-byte input simply
matches nothing.

### Text sniffing

- **HTML**: after an optional UTF-8 BOM and ASCII whitespace, `<!doctype
  html` or `<html` (case-insensitive) followed by whitespace, `>` or end of
  input. This is the WHATWG HTML sniff reduced to the two prefixes the brief
  names; `<head`, `<body`, `<script`, ... are not recognized.
- **SVG** (local heuristic, documented at `mime_sniff_svg`): the input starts
  with `<svg`, or it starts with an XML declaration (`<?xml`) and `<svg`
  occurs within the first 1024 bytes. It is not an XML parser: `<svg` inside a
  comment or attribute value can fool it, and an SVG whose root appears after
  the window is missed. Generic XML is not classified and falls to
  `application/octet-stream`.

### Extensions (mime_from_ext)

Input is trimmed, leading dots are stripped and ASCII letters are lowercased,
so `"css"`, `".PNG"`, `" HTML "` and `"..JpEg"` all work. Only *leading* dots
are removed: `"tar.gz"` is not the `gz` entry.

| Extensions | Result |
| --- | --- |
| `html`, `htm` | `text/html` |
| `css` | `text/css` |
| `js`, `mjs` | `text/javascript` |
| `json` | `application/json` |
| `xml` | `application/xml` |
| `svg` | `image/svg+xml` |
| `txt`, `md`, `log` | `text/plain` |
| `png` | `image/png` |
| `jpg`, `jpeg` | `image/jpeg` |
| `gif` | `image/gif` |
| `webp` | `image/webp` |
| `bmp` | `image/bmp` |
| `ico` | `image/x-icon` |
| `woff` | `font/woff` |
| `woff2` | `font/woff2` |
| `pdf` | `application/pdf` |
| `gz` | `application/gzip` |
| `zst` | `application/zstd` |
| `wasm` | `application/wasm` |

### Image detection (mime_is_image)

The media type essence (text before the first `;`, trimmed, lowercased) must
start with `image/`. This covers `image/svg+xml` and `image/x-icon` as well as
the raster types, and ignores parameters such as `; q=1`.

### Charset extraction (mime_charset)

Scans for the parameter name `charset` case-insensitively. It must be a
parameter name (start of string or preceded by `;`, allowing whitespace
around `=`), so `notcharset=` and `charset` inside another parameter's quoted
value are not matched. The value may be quoted with `"` or `'` or unquoted; an
unquoted value ends at `;` or whitespace. The value keeps its original case
(`charset="UTF-8"` returns `"UTF-8"`); an empty value counts as absent and
scanning continues.

## Assumptions and limitations

- Not the full WHATWG MIME Sniffing algorithm: no `text/plain` / binary
  fallback, no JSON/CSS/audio/video/font signature table beyond the formats
  listed, no `Content-Type` header handling, no UTF-16 sniffing.
- Two-byte signatures (`BM`, `1F 8B`) can match non-image/non-gzip data;
  richer header validation is the decoders' job.
- `00 00 01 00` is ICO only. CUR files (`00 00 02 00`) return the default.
- HTML detection accepts only `<!doctype html` and `<html`; other HTML tag
  prefixes from the standard are deliberately out of scope.
- Charset parameter scanning does not track quoting of *other* parameters, so
  `foo="a;charset=x"` would be read as a charset. Real media types rarely
  contain a semicolon inside another quoted value.
- Extension lookup is a fixed table, not the IANA registry.
- No `unsafe`, no `Rc`/`RefCell`, no casts, no imports; every top-level symbol
  is prefixed `Mime`/`mime_`.
