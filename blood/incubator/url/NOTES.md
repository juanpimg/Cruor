# URL subset (`url.blood`)

A practical WHATWG URL subset in Blood 0.0.19, namespace `cruor`: parse,
resolve and serialise `file:`, `http:`, `https:`, `data:` and other opaque
schemes. No imports; only `str`, `Option`, `Vec`-free string building and
`std.text` helpers from the standard library.

## Files

- `url.blood`: the `UrlParts` value and the three public entry points.
- `url_tests.blood`: `test` blocks for the required cases. **Not run**: the
  task forbids compiling or running the Blood toolchain in this session, so
  the tests are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub struct UrlParts { scheme: str, host: str, port: u64, path: str, query: str, fragment: str }

pub fn url_parse(input: str) -> Option<UrlParts>
pub fn url_resolve(base: UrlParts, reference: str) -> Option<UrlParts>
pub fn url_to_str(u: UrlParts) -> str
```

Everything else is private and also carries the prefix: `url_is_alpha`,
`url_is_scheme_char`, `url_char_len`, `url_lower`, `url_split_fragment`,
`url_split_query`, `url_last_at`, `url_host_port`, `url_parse_port`,
`url_default_port`, `url_pop_segment`, `url_remove_dot_segments`,
`url_merge_paths`.

## Semantics

### Parsing

`url_parse` follows the shape of the WHATWG basic URL parser:

1. Trim the input; empty input fails.
2. Read the scheme up to the first `:` and validate it as
   `ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )` (RFC 3986 §3.1). The scheme is
   lower-cased.
3. Split the fragment at the first `#`, then the query at the first `?`.
4. `//authority` is split into host and port. Userinfo up to the last `@` is
   discarded; a bracketed `[...]` host may contain `:` without starting a
   port. The host is lower-cased.
5. `http`/`https` require a non-empty host; a missing port becomes the
   default (80/443). `file` never keeps a port and always serialises a rooted
   path. A `data:`/opaque URL keeps its path verbatim (no dot-segment
   removal).

Dot-segment removal is RFC 3986 §5.2.4, so `/a/../b` becomes `/b` and
`/a/b/..` becomes `/a/`.

### Resolving

`url_resolve` is RFC 3986 §5.2.2 with the special-scheme rules above:

- A reference with a scheme (`:` before any `/`) is parsed absolutely.
- `//host:port/path` keeps the base scheme and replaces the authority.
- `/path` replaces the path and query.
- An empty path keeps the base path; the query is replaced only when the
  reference contains `?`.
- A relative path is merged with the base path (base minus its last segment)
  and then dot-normalised.
- An empty reference returns the base without its fragment.

### Serialising

`url_to_str` emits `scheme:`, then `//host[:port]` for `file:` or when a host
is present, then the path, `?query` and `#fragment`. A port equal to the
scheme default (or 0) is omitted.

## Assumptions and decisions

- **Absent vs empty query/fragment.** `UrlParts` has plain `str` fields, so
  `?` and `#` with empty payloads serialise as if they were absent. A richer
  type would need an `Option<str>` per component; the task's struct fixes the
  shape.
- **Percent-encoding is preserved verbatim.** No decoding, no re-encoding, no
  normalisation of escapes or case.
- **Host validation is minimal.** The host grammar (IDNA, forbidden code
  points, IPv4 canonicalisation, IPv6 validation) is not implemented; the
  host is only split, bracket-aware, and lower-cased. An empty host is
  rejected for `http`/`https` and accepted for `file` (the `file:///path`
  form).
- **Backslashes are ordinary bytes.** WHATWG treats `\` as `/` for special
  schemes; this subset does not.
- **`http:foo` is invalid.** The WHATWG parser would recover it as
  `http://foo/`; requiring the `//` authority keeps the subset predictable.
- **Port 0 is "no port".** Valid URLs rarely use port 0, and the struct has
  no separate presence flag; a parsed `:0` serialises without the port.
- **Other schemes are opaque** unless they use `//authority`. `mailto:`,
  `urn:` and `data:` keep their payload as the path, still splitting `?` and
  `#` (as the WHATWG opaque-path state does).
- **Resolution against an opaque base is permissive.** RFC 3986 merging is
  applied even when the base path is opaque (`data:...`); WHATWG would reject
  most non-fragment references there. Empty and fragment-only references
  behave correctly, and nothing traps.
- **Never traps.** Every failure path returns `Option.None`: missing scheme,
  bad port, empty special-scheme host, oversized port. All slicing happens at
  ASCII delimiters or UTF-8 boundaries (`url_char_len`), and the port
  accumulator is range-checked before it can overflow.
- **Case.** Schemes and hosts are lower-cased; paths, queries and fragments
  keep their case.

## Constraints followed

- `let` without `mut`; no `as` casts, no imports, `//` comments only, one
  statement per line, no trailing `;`.
- Every top-level symbol starts with `Url`/`url_`.
- `url.blood` is under the 400-line target and no file exceeds 500.
- Nothing outside `incubator/url/` was touched; no compilation, no tests, no
  commits.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
