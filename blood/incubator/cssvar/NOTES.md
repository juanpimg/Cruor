# cssvar: CSS custom properties and `var()` substitution

Environment and substitution for CSS custom properties over plain `str`
values (CSS Variables, css-variables-1 §2-3). Blood 0.0.19, namespace `cruor`.
No imports, no DOM, no Canvas.

## Files

- `cssvar.blood`: the public API (`VarEnv`, `var_env_*`, `var_substitute`,
  `var_collect`) plus private byte helpers.
- `cssvar_tests.blood`: `test` blocks for the required cases. **Not run**: the
  task forbids compiling or running the Blood toolchain, so the tests are
  written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub struct VarEnv { names: Vec<str>, values: Vec<str> }
pub fn var_env_new() -> VarEnv
pub fn var_env_set(mut env: VarEnv, name: str, value: str)
pub fn var_env_get(env: VarEnv, name: str) -> Option<str>
pub fn var_substitute(value: str, env: VarEnv, depth: u64) -> str
pub fn var_collect(decls: Vec<Decl>, mut env: VarEnv) -> VarEnv
```

Everything else is private: `var_is_space`, `var_lower_byte`, `var_is_var_at`,
`var_matching_paren`, `var_skip_space`, `var_name_end`, `var_resolve`.

## Semantics

### The environment

`VarEnv` keeps names and values in two parallel vectors. Lookup is
byte-for-byte: custom property names are case-sensitive in CSS, so `--X` and
`--x` are different properties. `var_env_set` replaces an existing name's
value instead of appending, so the last write wins. `var_env_get` returns an
owned copy (`.Some(value)`) or `.None`.

`var_collect` walks declarations in order and stores only names starting with
`--`; anything else (`color`, `margin`, ...) is ignored. Values are stored
verbatim (the declaration parser already trims them). Because it takes
`mut env`, the caller's environment is updated in place and the same value is
returned.

### Substitution

`var_substitute` scans left to right and copies everything that is not a
`var()` function:

- `var(` is recognized ASCII case-insensitively (CSS function names are), and
  its body ends at the matching `)`. Quotes and backslash escapes inside the
  body are respected, so `var(--x, "a)b")` balances.
- The name runs from the first non-space byte to the first space, `,` or `)`.
- The first top-level `,` splits name from fallback. The fallback is
  everything after it (commas included), trimmed of surrounding whitespace.
- If the property is defined, its value is substituted recursively -- even
  when it is the empty string, which suppresses the fallback, as the spec
  requires.
- If it is undefined, the fallback (if any) is substituted recursively;
  without a fallback the result is the empty string.
- Strings (`'...'`, `"..."`) and escapes are copied verbatim, so
  `content: "var(--x)"` is left alone.

### Depth cap

`depth` is the **remaining expansion budget**, not the current nesting
level. Every expansion -- a resolved property value or a chosen fallback --
spends one level, and at `depth == 0` a `var()` expands to the empty string.
A cycle (`--a: var(--b); --b: var(--a)`) therefore terminates after `depth`
hops. Callers should pass a small cap (8..32): the implementation recurses,
so a huge budget would bound the recursion only by stack size.

### Malformed input

Nothing traps:

- `var()` / `var(  )` / `var(foo)`: no `--` name, no fallback -> empty.
- `var(--x` (unterminated): the body is the rest of the value; it resolves
  like `var(--x)` and consumes the rest.
- Stray `)` outside a `var(`: copied as an ordinary byte.
- Invalid UTF-8 cannot occur in `str`; the byte-by-byte copy preserves any
  multi-byte sequence exactly.

## Assumptions and limitations

- `Decl` comes from the surrounding crate (`css.blood`:
  `pub struct Decl { name: str, value: str }`); this module assumes `src/`
  layout where all files share one namespace.
- Blood call semantics: non-`mut` parameters are shared borrows, `mut`
  parameters are inout (hence the `mut` at call sites and the `-> VarEnv`
  return of `var_collect`).
- This is not a full CSS tokenizer. Comments are not stripped here (values
  are expected pre-stripped), `url(...)` bodies are treated like any other
  bytes except for quote handling, and CSS escapes in names are not decoded
  (`--a\ b` would not match `--a b`).
- The fallback is trimmed; the CSS spec keeps the token stream verbatim.
  Trimming avoids stray leading/trailing spaces in substituted values and
  matches how a declaration value would look after parsing.
- `VarEnv` stores owned strings and `var_env_get` clones them; there is no
  view-based API, so lookups during substitution copy small strings.
