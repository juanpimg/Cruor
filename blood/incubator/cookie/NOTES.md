# cookie: RFC 6265 cookies

Cookie parsing, matching, jar lookup and serialization for the Blood engine.
Pure string/integer code: no clock, no network, no Dom.

## Files

- `cookie.blood` - the module (namespace `cruor`).
- `cookie_tests.blood` - `test` blocks; not run in this batch.
- `NOTES.md` - this file.

## Exported symbols

- `Cookie` - `{ name, value, domain, path, secure, http_only, max_age }`.
- `Cookie.SESSION_MAX_AGE: i64` - the "no Max-Age" sentinel (i64::MAX).
- `cookie_parse_set_cookie(s: str, origin_host: str) -> Option<Cookie>`
- `cookie_parse_header(s: str) -> Vec<Cookie>` - request `Cookie` header.
- `cookie_serialize(c: Cookie) -> str` - Set-Cookie syntax.
- `cookie_domain_match(host: str, domain: str) -> bool` - RFC 6265 §5.1.3.
- `cookie_path_match(req_path: str, cookie_path: str) -> bool` - §5.1.4.
- `cookie_default_path(uri_path: str) -> str` - §5.1.4 default-path.
- `cookie_jar_get(jar: Vec<Cookie>, host: str, path: str, secure: bool) -> Vec<Cookie>`
- `cookie_is_expired(c: Cookie) -> bool` - `max_age <= 0`.
- `cookie_is_session(c: Cookie) -> bool` - `max_age == Cookie.SESSION_MAX_AGE`.

Private helpers (all `cookie_`-prefixed): `cookie_insert_by_path`,
`cookie_ascii_lower`, `cookie_canonical_host`, `cookie_canonical_domain`,
`cookie_is_ip`, `cookie_parse_max_age`.

## Behaviour

- **Set-Cookie (§5.2/§5.3).** Splits the name-value pair from the
  attributes; rejects the string when the pair has no `=`, when the name is
  empty, or when a `Domain` attribute does not domain-match `origin_host`.
  Attribute names are ASCII case-insensitive. `Secure` and `HttpOnly` set
  their flags, `Path` is accepted only when non-empty and starting with `/`,
  `Max-Age` is parsed per the RFC grammar (optional `-`, digits only).
- **Domain.** A leading dot is ignored; canonicalization lowercases and
  strips one trailing dot. Suffix matching requires a `.` separator and is
  refused for IP hosts.
- **Path.** Exact match, or prefix where the next request character (or the
  end of the cookie path) is `/`. An empty cookie path matches any absolute
  request path.
- **Jar.** Keeps non-expired cookies whose domain (or empty domain) and path
  match, and drops `Secure` cookies on insecure requests. Order is path
  length descending (RFC 6265 §5.4 step 2), stable for equal lengths.
- **Serialization (§4.1.1).** `name=value`, then `Max-Age` (omitted for the
  session sentinel), `Domain`, `Path`, `Secure`, `HttpOnly`; the domain has no
  leading dot.

## Expiry handling

`Cookie` has a single lifetime field, `max_age` (seconds):

- `Cookie.SESSION_MAX_AGE` (i64::MAX): no `Max-Age` attribute - a session
  cookie that lives as long as the session.
- `max_age <= 0`: expired. RFC 6265 deletes a cookie exactly this way
  (`Max-Age=0`), and `cookie_jar_get` drops it (see `cookie_is_expired`).
- `max_age > 0`: relative lifetime. There is no clock in this module, so the
  jar does not age cookies; the caller subtracts elapsed time or rewrites the
  value.

`Expires` is deliberately ignored: the struct has no expires field and the
API takes no "now". When both attributes are present the RFC lets Max-Age win
(§5.3), which is the rule kept here. Values beyond i64::MAX clamp to the
sentinel instead of overflowing.

## Assumptions

- `cookie_parse_set_cookie` receives only the origin host, not the request
  path, so the default path is `/` (the empty-path branch of §5.1.4).
  `cookie_default_path` implements the full algorithm for callers that do
  have the request path.
- Host-only vs domain cookies are not distinguished in `Cookie`: a host-only
  cookie serializes with `Domain=<host>` and re-parses as a domain cookie for
  the same host.
- Hosts are compared byte-wise after ASCII lowercase; no IDNA/punycode.
- IP detection is a heuristic: `:` means IPv6, digits-and-dots with three
  dots means IPv4.
- `.trim()` is used for whitespace, which is broader than the RFC's WSP but
  harmless for header values.
- Cookie values are not validated against the `cookie-octet` grammar; any
  bytes except the `;` separator are accepted, and serialization does not
  quote or escape.

## Known limitations

- No Public Suffix List check (RFC 6265 §5.3 step 5): a server could set a
  cookie for a parent domain such as `com`. Domain-match still prevents
  foreign hosts from receiving it through a normal jar.
- No clock and no `Expires` date parsing (documented above).
- Jar ordering has no creation-time tie-breaker; equal path lengths keep jar
  order.
- `Cookie` header parsing keeps quoted values verbatim (no unquoting).
