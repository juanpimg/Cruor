# SVG path data (`svgpath.blood`)

SVG path data (`d` attribute) parser and flattener in Blood 0.0.19, namespace
`cruor`: it turns a path string into a flat list of line segments. No imports;
only `str`, `Vec`, the built-in integer types and `std`-free constructs.

## Files

- `svgpath.blood`: `SvgSeg` and the two public entry points.
- `svgpath_tests.blood`: `test` blocks for the required cases. **Not run**: the
  task forbids compiling or running the Blood toolchain in this session, so
  the tests are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub struct SvgSeg { x0: i64, y0: i64, x1: i64, y1: i64 }

pub fn svgpath_parse(d: str) -> Vec<SvgSeg>
pub fn svgpath_commands(d: str) -> u64
```

`SvgSeg` is one flattened line segment in user units and derives `Copy`. Its
fields are not marked `pub`; `svgpath_tests.blood` shares the `cruor` namespace,
so it can read them, while other namespaces only get the two functions.

Everything else is private and also carries the prefix: `SvgPath_*` constants,
`SvgPathArg`, `SvgPathParser`, and the helpers `svgpath_is_digit`,
`svgpath_abs`, `svgpath_clamp`, `svgpath_isqrt`, `svgpath_round`,
`svgpath_normalize`, `svgpath_arc_mid` plus the `SvgPathParser.*` methods
(`skip_sep`, `read_number`, `read_xy`, `read_flag`, `emit`, `line_to`,
`flatten_quad`, `flatten_cubic`, `arc_to`, `arc_piece`, `arc_cubic`, `arc_map`,
`group`, `cmd_close`, `run`).

## Semantics

### Commands

Every command of SVG 1.1 §8.3 is accepted, absolute and relative:
`M m L l H h V v C c S s Q q T t A a Z z`.

- `M` starts a subpath; extra coordinate pairs after it are implicit `L`
  (the parser rewrites the command to `L` after the first group).
- All other argument-taking commands repeat implicitly while numbers follow.
- `Z` closes the subpath: it emits the closing edge and leaves the current
  point at the subpath start, so a following relative `m` counts from there.
- `S`/`T` reflect the previous control point around the current point when the
  previous command was a matching curve (`C`/`S` for `S`, `Q`/`T` for `T`);
  otherwise the first control point is the current point.
- A path that does not start with `M` begins at `(0, 0)` (SVG behaviour).

### Numbers

The SVG number grammar is accepted: optional sign, digits, an optional
fraction (`.5`, `5.`, `1.5`), and an optional exponent (`1e3`, `2E-1`).
Compact forms work because a sign or a dot always starts a new number
(`10-5` is `10, -5`; `.5.5` is `0.5, 0.5`). A lone `.` or `-` is junk and is
not consumed; `1e` reads as `1` and leaves the `e` as junk. Flags for `A` are
read as single digits, so `A5 5 0 0110 10` gives flags `0`, `1` and endpoint
`(10, 10)`.

### Curves and arcs

- Quadratic and cubic curves are flattened with 16 steps each using exact
  integer Bernstein polynomials (denominator 256, resp. 4096).
- Arcs follow SVG 1.1 F.6 (endpoint to centre parameterisation, radii grown
  when the chord does not fit) and are split into 8 cubic pieces by vector
  bisection: a large arc is cut at the antipode of its start, and each piece
  is bisected until there are 8. Each cubic uses the standard `4/3 tan(θ/4)`
  control offset derived from dot/cross products, then 16-step flattening.
  No trigonometry is used anywhere.

### Junk and errors

Parsing never traps. Bytes that are not command letters or numbers are
skipped. A command whose arguments are incomplete stops repeating, and the
segments drawn before it are kept (SVG's "render up to the error"). Empty
input returns an empty list. Unknown command letters reset the smooth-curve
state and are not counted by `svgpath_commands`.

## Assumptions and decisions

- **Integer fixed point.** Coordinates are kept in 1/256 user units and only
  rounded when a segment is emitted, so a straight line stays exact and
  curve chains never drift apart. Rounding is half away from zero
  (`.5 -> 1`, `-.5 -> -1`).
- **Bounded input.** Numbers saturate at ±1,000,000 user units (`i64` overflow
  is impossible in the curve and arc polynomials after that clamp); the
  final coordinates are therefore approximate for absurd values, never wrong
  in a trapping way.
- **Rotation ignored.** `x-axis-rotation` is consumed but not applied. The
  ellipse is axis aligned in the bounding box used by the arc tests.
- **Zero-length segments are dropped**, matching the rasteriser's path
  builder: they contribute no geometry.
- **`svgpath_commands` counts explicit command letters**, not implicit
  repeated argument groups: `"M0 0 10 10"` is 1 command, `"M0 0 L10 10 Z"` is
  3. Unknown letters are not commands.
- **`i64` segments.** Fractional coordinates are rounded per segment, so very
  short segments (under half a unit in both axes) disappear. A fixed-point
  segment type would be the next step if sub-unit precision is needed.
- **No `NOTES.md`-style external dependency**: the module is self-contained
  and does not reuse the rasteriser's `RasterPath`, to stay independent of
  `Canvas`/`Color`.
