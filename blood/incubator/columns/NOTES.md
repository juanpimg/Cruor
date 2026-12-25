# columns: pure multi-column balancing

Column fragmentation and balancing over a list of item heights (for example
the content heights of blocks flowing into CSS multi-column boxes). Blood
0.0.19, namespace `cruor`. No Canvas, no Dom, no imports.

## Files

- `columns.blood`: the three public entry points and three private helpers.
- `columns_tests.blood`: `test` blocks covering the requested cases. **Not
  run**: this lane forbids compiling or running the Blood toolchain, so the
  tests are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn cols_target(heights: Vec<u64>, count: u64, column_h: u64) -> u64
pub fn cols_breaks(heights: Vec<u64>, count: u64, column_h: u64) -> Vec<u64>
pub fn cols_balance(heights: Vec<u64>, count: u64) -> Vec<u64>
```

Private helpers, all `cols_`-prefixed: `cols_sat_add`, `cols_walk`,
`cols_balanced_target`.

## Shared model

`heights` are unbreakable item heights in document order. Items are placed in
consecutive columns without reordering or splitting. A column accepts items
while their saturating sum stays `<= target`; the **first item of a column is
always accepted**, so an item taller than the target occupies a column alone
(and overflows it). Once a column is overfull, the next item starts a new
column even when it has height 0.

All arithmetic is saturating `u64` addition: absurd inputs clamp at
`std.u64.MAX` instead of wrapping. `count` and `column_h` are `u64`; there is
no `usize` in Blood.

## Semantics

### `cols_breaks(heights, count, column_h)`

Greedy fragmentation at the fixed height `column_h`:

- Returns the start index of each column, **including 0** for the first
  column. It is `[]` for empty input or `count == 0`.
- At most `count` columns are produced. When the content needs more, the last
  returned column absorbs every remaining item and may therefore be taller
  than `column_h`. No item is dropped.
- `column_h == 0`: all leading zero-height items share a column, every
  positive item gets its own column, and a zero-height item after a positive
  one starts a new column (the previous column is already overfull).

This is the literal "greedy fill up to `column_h`, capped at `count`"
operation; it does not consult the balanced height.

### `cols_target(heights, count, column_h)`

The height a balanced layout would aim for inside an available height:

`min(column_h, balanced)`, where `balanced` is the minimal target height
`>= max(heights)` that packs the items into at most `count` columns. It is 0
for empty input or `count == 0`. Ties (`balanced == column_h`) return
`column_h`, which is the same number either way.

`column_h` is treated as an **available height**, not a fixed used height:
when the content can be balanced shorter than the available space, the
balanced height wins (CSS multi-column balancing under an auto/available
height). Callers that want a strictly fixed height use `cols_breaks`
directly.

### `cols_balance(heights, count)`

Balanced partition: binary-searches the minimal target height
`T` in `[max(heights), total]` whose greedy fill needs at most `count`
columns, then returns the content height of each column of that fill, in
order.

- `[]` for empty input or `count == 0`.
- The result has one entry per used column, at most `count`.
- The entries' saturating sum is the total height.
- Columns are as equal as greedy packing allows: e.g. `[7, 3, 6, 4]` with 2
  columns gives `[10, 10]`; `[5, 5, 5]` gives `[10, 5]` because an item is
  never split.
- The search is lower-bounded by the tallest item. Allowing a smaller target
  would be degenerate: every item could sit alone and the reported height
  would be below the columns that actually contain tall items. It is
  upper-bounded by the total (everything in one column), so the predicate is
  always true at the top and the search terminates.

## Monotonicity (why the binary search is exact)

For a larger target the greedy fill from the same start reaches at least as
far, so by induction the start of column `k` is never earlier and the number
of columns needed to reach the end is non-increasing. "Fits in `count`
columns" is therefore monotone in the target, and the binary search returns
the smallest fitting height.

## Assumptions and decisions

- **Items are atoms.** No item is split across columns; a block taller than
  the column overflows alone. Splitting is the caller's job (it would feed
  smaller heights).
- **No gaps, margins or borders.** `heights` are complete outer heights; the
  caller adds any column gap to `column_h` beforehand.
- **Order is preserved.** This is document-order flow, not an optimisation
  that may reorder items.
- **Count is a maximum, not a goal.** Fewer columns are used when greedy
  packing fits. `count == 0` means "no columns" and yields empty results.
- **Saturation edge.** At `u64::MAX` every sum saturates, so a saturated
  target packs everything into a single column. This only affects inputs
  whose heights are already near `u64::MAX`; it is documented rather than
  special-cased.
- **Complexity.** `cols_breaks` is O(n). `cols_target` and `cols_balance` run
  O(log(total)) greedy passes, each O(n), i.e. O(n log total) worst case.
  `Vec` is moved by default in Blood, so `cols_balance` clones the heights
  once to run the search before the fill.

## Constraints followed

- `let` without `mut`; no `as` casts, no imports, `//` comments only, one
  statement per line, no trailing `;`.
- Every top-level symbol starts with `Cols`/`cols_`.
- `columns.blood` is well under the 400-line target; no file exceeds 500
  lines.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
