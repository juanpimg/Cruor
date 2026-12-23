# shorthand: CSS shorthand expansion over Decl

Incubator module that turns CSS shorthand declarations into their longhands,
working on the engine `Decl { name, value }` defined by `src/css.blood`.

## Files

- `shorthand.blood`: the module (`namespace cruor`).
- `shorthand_tests.blood`: `test` blocks covering the required cases. **Not
  run**: this incubator directory has no `package.blood`, and the task forbids
  compiling or running the Blood toolchain.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn sh_expand(decls: Vec<Decl>) -> Vec<Decl>
pub fn sh_split_values(value: str) -> Vec<str>
```

Everything else is private and prefixed `sh_`.

## Assumption: where Decl comes from

`Decl` is the frozen engine type from `src/css.blood`:

```blood
pub struct Decl { name: str, value: str }
```

The module therefore expects to live in the same `cruor` package as
`css.blood` when integrated; it does not redefine `Decl`. In the isolated
incubator directory there is no package file, so the module is intentionally
not self-contained.

## Semantics

`sh_expand` walks the declarations in order. Each shorthand is replaced, in
place, by its longhands; every other declaration is pushed through unchanged
(same name, same value). Order is preserved, so the cascade sees the same
sequence with the shorthand replaced.

- `margin`, `padding`, `inset`: 1/2/3/4 values expand to
  `-top`, `-right`, `-bottom`, `-left` (`inset` uses bare `top`/`right`/...).
- `border-width`, `border-color`, `border-style`: same 1/2/3/4 fallback, with
  longhands named `border-<side>-<width|color|style>`.
- `gap`: `row-gap` then `column-gap`; one value sets both.
- `overflow`: `overflow-x` then `overflow-y`; one value sets both.
- `background`: tokens are classified and kept as `background-color`,
  `background-image`, `background-repeat` and `background-position`.
  Repeat keywords (`repeat`, `repeat-x`, `repeat-y`, `no-repeat`, `space`,
  `round`), position tokens (side/centre keywords, `auto` and lengths), image
  tokens (`url(...)`, `none`, `*gradient(...)`) and the first remaining token
  as the colour. `scroll`/`fixed`/`local`/`cover`/`contain`/`/` are consumed
  and dropped.
- `font`: `[style] [variant] [weight] [stretch] size[/line-height] family`
  becomes `font-style`, `font-weight`, `font-size`, `line-height` (only when a
  `/` is present) and `font-family`.
- `list-style`: `list-style-type`, `list-style-position`, `list-style-image`.
- `flex`: `flex-grow`, `flex-shrink`, `flex-basis` (`none`, `auto` and
  `initial` are special-cased; omitted parts default to shrink 1 and basis
  `0%`).
- `flex-flow`: `flex-direction` and/or `flex-wrap`.
- `text-decoration`: `text-decoration-line`, `text-decoration-style`,
  `text-decoration-color`.
- `transition`: `transition-property`, `transition-duration`,
  `transition-timing-function`, `transition-delay`.
- `animation`: `animation-name`, `animation-duration`,
  `animation-timing-function`, `animation-delay`,
  `animation-iteration-count`, `animation-direction`, `animation-fill-mode`,
  `animation-play-state`.

## Value splitting

`sh_split_values` splits on ASCII whitespace (`space`, `\t`, `\n`, `\r`) but
stays inside single or double quotes (a backslash escapes the next byte) and
inside parentheses. So `url("a b.png")`, `calc(1px + 2px)` and
`'Times New Roman'` are single values. An unbalanced quote or parenthesis
simply consumes the rest of the string; it never traps. Empty input returns an
empty list and repeated whitespace never produces empty values.

## Pass-through and failure

There are no traps and no panics. A shorthand is expanded only when it has a
well-formed value; otherwise the original declaration is returned unchanged:

- more than four edge values, more than two `gap`/`overflow` values;
- a `font` with no size token or no family;
- a `background`, `list-style`, `flex-flow`, `transition` or `animation` whose
  tokens cannot be classified, or with duplicate slots;
- empty values (the declaration is kept as-is).

CSS-wide keywords (`inherit`, `initial`, `unset`, `revert`) are kept whole for
every shorthand: a partial expansion would apply them to only some longhands.

`transition` and `animation` lists containing a comma are not expanded: each
longhand would need its own comma-separated list. They pass through unchanged.

## Limitations (documented, not hidden)

- `background` drops background size, attachment, origin and clip; extra
  image tokens overwrite the first, and position tokens are joined without
  validation (three lengths are kept as-is).
- `font` drops `variant` and `stretch` (no longhands in this scope). `normal`
  is read as `font-style` before `font-weight`, so `font: normal 12px serif`
  emits only `font-style: normal`.
- `animation: none` is read as `animation-name: none` (the fill-mode `none`
  is unreachable through the shorthand); `normal` is read as direction.
- The `transition`/`animation` comma check is textual, so a comma inside a
  timing function (`steps(2, end)`, `cubic-bezier(...)`) also makes the value
  pass through unexpanded.
- `list-style: none` sets both `list-style-type: none` and
  `list-style-image: none`.
- Lengths and keywords are never validated: `margin: banana` expands to four
  `banana` longhands and the layout lane decides what to do with them.
- No `!important` handling: `css_decl.blood` already strips it before Decl is
  built.
- Custom properties (`--x`) are never shorthands and pass through.

## Constraints followed

- `let` is used without `mut`; no `as` casts, no imports, `//` comments only,
  one statement per line, no trailing `;`.
- Every top-level symbol starts with `Sh`/`sh_` (`sh_` functions here).
- Nothing outside `incubator/shorthand/` was touched; no compilation, no
  tests, no commits.

## Size

`shorthand.blood` is 497 lines: under the 500-line hard cap, over the
400-line target. The eleven shorthand families, the quote/paren splitter and
the dispatcher do not fit in 400 lines without dropping required behaviour,
and the task asks for ONE module, so splitting into a second file was not an
option. `shorthand_tests.blood` is 140 lines.

## Timebox

Three layout passes (initial draft, expression-style rewrite, compaction to
the final form); no feature was cut for the timebox.
