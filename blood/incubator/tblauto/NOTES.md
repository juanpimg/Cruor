# tblauto — CSS 2.1 automatic table layout, pure width helpers

Incubator module for the automatic table layout (CSS 2.1 §17.5.2.2) width
distribution. It is deliberately pure: no DOM, no style resolution, no `imports`,
so it can be unit-tested in isolation and later adopted by `layout_table.blood`
(`table_column_widths` currently does its own ad-hoc split).

Language: Blood 0.0.19. `let` is already mutable, so no `let mut`; no `as`
casts; `//` comments only; one statement per line; no trailing `;`.

## Exported symbols

- `tbl_distribute(min_w: Vec<u64>, max_w: Vec<u64>, available: u64) -> Vec<u64>`
- `tbl_caption_height(captions: Vec<u64>, available: u64) -> u64`

Everything else is a private `tbl_*` helper (naming rule).

## Distribution algorithm

Given per-column minimum (min-content) and maximum (max-content) widths:

1. Normalise: `n = min_w.len()`; a missing `max_w[k]` falls back to `min_w[k]`;
   a `max_w[k]` below `min_w[k]` is raised to it. Extra `max_w` entries are
   ignored. So `max >= min` always holds.
2. If `available >= sum(max)`: start from `max` and share the surplus
   proportionally to `max`. With `sum(max) == 0` the width is spread evenly
   (`available / n` each, the first `available % n` columns get one extra).
3. Else if `available >= sum(min)`: start from `min` and share
   `available - sum(min)` proportionally to `(max - min)`.
4. Else: shrink `min` proportionally, i.e. `available * min[k] / sum(min)`.

Integer division loses a fraction per column. The remainder (always smaller
than the number of eligible columns) is handed out in column order:
uncapped over positive-`max` columns in case 2, capped at `max` in case 3, and
capped at `min` in case 4. This is the documented tie-break; there is no
largest-remainder comparison because that would need a 128-bit product.

## No overflow, determinism

- All sums use a saturating add against `std.u64.MAX`; a naive `sum += w` would
  wrap on inputs such as `[u64::MAX, u64::MAX]`.
- If `sum(min)` or `sum(max)` would overflow, both vectors are first shifted
  right by the same amount (`tbl_fit_shift`, at most 63) until both sums fit.
  Proportions are preserved approximately and the output is in reduced units;
  the total still tracks `available`.
- Proportional shares use `tbl_mul_div` (`floor(a * b / d)`): split
  `a = whole * d + rest` and compute `floor(rest * b / d)` by binary long
  division that keeps the remainder below `d`. No product ever exceeds `u64`,
  so no overflow trap.

## Caption height

`tbl_caption_height` returns the height reserved for the captions: they are
content sized, never stretched, and clipped by the available height, so the
answer is `min(sum(captions), available)` with a saturating sum. Only the total
is returned, so a per-caption proportional shrink would not be observable;
the clamp is the honest summary. A single caption (the common case) is just
its content height clamped by `available`.

## Assumptions

- Widths are already resolved content-box sizes in layout units; borders,
  padding and border-spacing are the caller's business.
- `available` is the table's content width.
- Zero-width columns are legal; a zero `max` column only receives width from
  the even split when every column has zero `max`.
- The output sums to exactly `available` whenever the guarded sums do not
  saturate; under saturation it stays deterministic and never traps.

## Tests

`tblauto_tests.blood` holds `test` blocks (not run in this task): exact fit,
above max with surplus and zero columns, between min and max with remainder,
below min (shrink), single column, empty input, missing/clamped max, u64-scale
inputs, and caption clamping. Per the task rules no Blood compiler, cargo or
test runner was invoked, so the tests are unverified by execution.
