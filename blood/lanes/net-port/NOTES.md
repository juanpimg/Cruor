# net-port: Rust `cruor-net` -> Blood

Namespace: **`cruor_net`** (the oracle crate is `cruor-net`; the lane package is
`cruor_net_port`). Files live at the lane root, like the other `blood/lanes/*`
packages. Nothing here was compiled or run: the instructions for this batch
forbid invoking the Blood toolchain.

## Scope

The non-TLS surface of `crates/net` named in the task: URL, HTTP/1.1, HPACK +
h2 framing, cache, cookies, referrer, range, proxies, PAC and SOCKS5. TLS,
certificate validation and every crypto primitive are **blocked** and were not
ported. The transport (TCP/TLS sockets) is also not ported, so the HTTP/h2 code
operates on in-memory byte buffers and the SOCKS handshake is expressed as
request/reply byte codecs.

Every ported file keeps the oracle's public behaviour for the pure logic and
documents the shape changes below. Tests mirror the Rust test cases (same
inputs and expected values) with the same names.

| Blood file | Ports |
|---|---|
| `url.blood` | `src/url.rs` (Scheme, Url, parse/join/accessors/serializer) |
| `url_parsing.blood` | `src/url/parsing.rs` (authority/host/splitting) |
| `url_path.blood` | `src/url/parsing.rs` (dot segments, path normalization, IPv4 helpers) |
| `url_encoding.blood` | `src/url/encoding.rs` (+ percent_decode) |
| `url_tests.blood` | `src/url/tests.rs`, `tests/url_tests.rs` |
| `http_date.blood` | IMF-fixdate half of `src/cache.rs` (`parse_http_date`) |
| `http.blood` | `src/http.rs`, `http/headers.rs`, `http/response.rs` (head/metadata), `http/redirect.rs` |
| `http_chunked.blood` | `src/http/chunked.rs` (buffered reader + request framing) |
| `http_response.blood` | `src/http/response.rs` body framing over a buffer, response accessors |
| `http_pool.blood` | `src/http/pool.rs` (`H1Pool` bookkeeping with opaque connection ids) |
| `auth.blood` | `src/auth.rs` (challenge parsing, Basic value, credential store) |
| `auth_tests.blood` | `src/auth.rs` unit tests |
| `http_tests.blood` | HTTP unit/integration vectors |
| `hpack.blood` | `src/h2/hpack.rs`, `h2/hpack/codec.rs` |
| `hpack_huffman.blood` | `src/h2/hpack/huffman.rs` |
| `hpack_tests.blood` | `src/h2/hpack/tests.rs` (RFC 7541 Appendix C) |
| `h2_frame.blood` | `src/h2/frame.rs`, `h2/frame/codec.rs` (types/constructors) |
| `h2_frame_parse.blood` | `h2/frame/codec.rs` (parsers), `h2/frame/reader.rs` (validation, assembler, stream state) |
| `h2_frame_tests.blood` | `src/h2/frame/tests.rs` |
| `cache.blood` | `src/cache.rs` (CachePolicy, Vary, parse_cache_policy) |
| `cache_tests.blood` | `src/cache.rs` unit tests |
| `cookies.blood` | `src/cookies.rs`, `cookies/types.rs`, `cookies/parse.rs` |
| `cookies_jar.blood` | `src/cookies/jar.rs` |
| `cookies_tests.blood` | `src/cookies/tests.rs`, `tests/browser_features_tests/cookies.rs` |
| `psl.blood` | `src/psl.rs` (algorithm; see data note) |
| `psl_tests.blood` | `src/psl.rs` unit tests |
| `referrer.blood` | `src/referrer.rs` |
| `referrer_tests.blood` | `tests/browser_features_tests/referrer.rs` |
| `range.blood` | `src/range.rs` |
| `range_tests.blood` | `tests/browser_features_tests/range.rs` (pure cases) |
| `proxy.blood` | `src/proxy.rs` |
| `proxy_tests.blood` | `src/proxy.rs` unit tests |
| `pac.blood` | `src/pac.rs` (directive parsing, cache; evaluation injected) |
| `pac_tests.blood` | `src/pac.rs` unit tests |
| `socks_url.blood` | `src/socks.rs` (SOCKS4/4a/5 URL parsing) |
| `socks_handshake.blood` | `src/socks.rs` (greeting/auth/CONNECT codecs, reply parsing) |
| `socks_tests.blood` | `src/socks.rs` unit tests + RFC byte layouts |
| `error.blood` | `FetchError` variants used by the ported modules |

## What is not ported (and why)

- **TLS / crypto**: blocked by the task (`http/tls.rs`, rustls, webpki-roots,
  HSTS, certificate code). `https:` URLs still parse; fetching them is absent.
- **Sockets and the HTTP/2 client session** (`h2/client*`): they are a state
  machine over a real stream. HPACK and framing (the protocol logic) are
  ported in full; the session/transport layer would wrap them once a Blood
  socket capability is in the lane.
- **Compression** (`compression/*`): requires the shared inflate codec.
  `Content-Encoding`/transfer codings are parsed and surfaced; decoding fails
  with `NetError.Unsupported` instead of silently returning encoded bytes.
- **Loader, disk cache, WebSocket, STUN/RTC, CORS, CSP, HSTS, MIME sniffing,
  data:/file: URLs, YouTube, h3/QUIC**: outside the named scope. `mime.blood`
  and `httpdate.blood` already exist in `blood/src/` from earlier lanes.
- **PAC script evaluation**: needs the JS runtime (`PacEvaluator`). Directive
  parsing, JS-string escaping and the bounded cache are ported.

## Ownership-model changes (forced by Blood)

- **No references.** Accessors return owned values (`str` clones, `Vec`
  snapshots). `Frame` payload getters return owned `Vec<u8>` instead of `&[u8]`;
  the cookie jar returns `Vec<Cookie>` instead of `Vec<&Cookie>`.
- **No `usize`.** Every index/count is `u64` (`u32` remains only where the
  oracle uses it for bit fields and status bytes).
- **No `SystemTime`/`Instant`.** Time is Unix seconds (`i64`) or milliseconds
  for the PAC cache; the caller passes `now` into every API. No wall clock is
  read here.
- **No process-wide mutable state.** The PAC cache is a `PacCache` value owned
  by the caller (Rust: `OnceLock<Mutex<HashMap>>`); callers can keep one per
  session. The HPACK Huffman trie is rebuilt per decode instead of cached in a
  `OnceLock`.
- **No interior mutability.** The cookie jar takes `mut jar` explicitly; the
  Rust `Arc<Mutex<CookieJar>>` lives at the fetch-options layer, which is not
  ported.
- **No `VecDeque`.** The HPACK dynamic table is a `Vec` with the newest entry
  at index 0 (`insert(0, ..)`/`pop()` reproduce `push_front`/`pop_back`).
- **No `Read`/`Write`.** `FrameCursor` and `HttpChunkedReader` consume a
  `Vec<u8>`; `HttpChunkedReader.position` replaces the reader's buffer cursor.
- **No `Ipv6Addr` parser.** Bracketed IPv6 hosts are structurally validated
  (group count, `::`, hex digits, IPv4 tail) but not re-serialized in canonical
  compressed form; `[0:0::1]` stays `[0:0::1]` (the Rust oracle canonicalizes
  to `[::1]`, #2350). SOCKS5 IPv6 targets are decoded to their 16 bytes.

## Data and representation notes

- **PSL**: the Rust crate embeds the full vendored Public Suffix List (MPL-2.0
  data, ~200 KB). The lane embeds a representative subset of normal, wildcard
  and exception rules so the matching algorithm is fully ported; the complete
  list is data, not code. Update both together when the full list is wanted.
- **HPACK static table** is two parallel `[str; 61]` arrays instead of an
  array of tuples. The Huffman table is `[u32; 257]` codes plus `[u8; 257]`
  bit lengths.
- **HTTP header values** use the oracle's ISO-8859-1 octet-to-code-point
  mapping, never lossy UTF-8 (`http_decode_header_text`).
- **`Headers`** stays `Vec<(str, str)>` because Blood has no type alias here.

## Test deviations (exact reasons)

1. Tests that need a live loopback server, TLS, a clock, or the JS runtime are
   not ported (transport, TLS, PAC evaluation); their pure half is kept.
2. `Url::parse` errors are matched by variant tag in tests instead of
   `assert_eq!(Err(UrlError::...))`; the variants themselves are unchanged.
3. IPv6 canonicalization cases assert structural acceptance/rejection only
   (see above), not the compressed serialization.
4. `huffman_tree_is_built_once`-style assertions are omitted: the trie is
   rebuilt per decode by design.
