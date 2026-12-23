# clip: rectangular clip stack (pure geometry)

Blood 0.0.19 incubator module. It depends on nothing but the language
prelude: no `Canvas`, no engine types. It can be dropped into any package
(here `namespace cruor`).

## Files

- `clip.blood` - the module.
- `clip_tests.blood` - `test` blocks. **Not run**: this incubator directory is
  outside `package.blood`'s loaded files and the task forbids compiling.
- `NOTES.md` - this file.

## Exported symbols

- `pub struct ClipRect { pub x: i64, pub y: i64, pub w: u64, pub h: u64 }`
- `pub struct ClipStack` (opaque: one private `rects: Vec<ClipRect>`)
- `pub fn clip_new() -> ClipStack`
- `pub fn clip_intersect(a: ClipRect, b: ClipRect) -> ClipRect`
- `pub fn clip_push(mut s: ClipStack, r: ClipRect) -> ClipStack`
- `pub fn clip_pop(mut s: ClipStack) -> ClipStack`
- `pub fn clip_top(s: ClipStack) -> ClipRect`
- `pub fn clip_contains(s: ClipStack, x: i64, y: i64) -> bool`

Private helpers all carry the `clip_` prefix: `clip_empty`, `clip_full`,
`clip_rect_contains`, `clip_span_contains`, `clip_neg_mag`, `clip_remaining`.

`ClipRect` fields are `pub` so callers (and the tests, which are a separate
file) can build and inspect rects; the task sketch omitted field visibility.
`ClipStack`'s field stays private so the stack invariant cannot be broken from
outside.

## Representation

- A rect is the **half-open** span `[x, x+w) x [y, y+h)`. Left/top edges are
  inside; right/bottom edges are outside. `contains_point`-style code that
  wants the opposite convention must adjust by one.
- `w` and `h` are `u64`, so they cannot be negative. A rect is empty exactly
  when `w == 0 || h == 0`.
- Every empty result is canonicalised to `ClipRect { x: 0, y: 0, w: 0, h: 0 }`,
  which makes equality checks predictable.
- `x` and `y` are `i64` and may be negative; there is no bias to a canvas
  origin.
- The stack stores already-intersected rects: entry `i` is the intersection of
  entries `0..=i`. `clip_top` is therefore just the last element.
- `ClipStack` is not `Copy`; `clip_push`/`clip_pop` take it by value (with
  `mut`), mutate and return it, matching Blood's pass semantics.

## Empty stack

An empty stack means the whole canvas. `ClipRect` cannot represent an
unbounded rect: a `u64` width spans at most `2^64 - 1` values, while `i64`
has `2^64` values.

- `clip_top(empty)` returns the maximal sentinel
  `ClipRect { x: i64::MIN, y: i64::MIN, w: u64::MAX, h: u64::MAX }`. It covers
  every `i64` coordinate except `i64::MAX`.
- `clip_contains(empty, x, y)` returns `true` for **every** point, including
  `i64::MAX`: with no rects there is nothing to fail, so it treats the stack as
  truly unbounded. Consumers that need a concrete bound should use
  `clip_top`, which is why the sentinel is documented here.
- `clip_push` on an empty stack stores `r` unchanged instead of intersecting it
  with the sentinel, so pushing near `i64::MAX` does not truncate.
- `clip_pop` on an empty stack is a no-op.

Changing `clip_top` to return `Option<ClipRect>` would represent this exactly,
but the required signature is `-> ClipRect`, so the sentinel is the documented
alternative.

## Intersection without overflow

`x + w` (signed origin plus unsigned length) can exceed `i64`; Blood 0.0.19 has
no `i128`, so the sum is never formed.

For non-empty inputs the common start is `x = max(a.x, b.x)`. Each rect
contributes its remaining width from `x` (`clip_remaining`), and the result is
`min` of the two. `clip_remaining(origin, len, p)` computes
`len - (p - origin)` clamped to 0:

- When `p` and `origin` are on the same side of zero (both negative or both
  non-negative), `p - origin` fits `i64` and is converted to `u64` directly.
- When `origin < 0 <= p`, the direct difference can be up to `2^64 - 1` and
  does not fit `i64`. It is split at zero: `|origin|` (exact in `u64`, including
  `i64::MIN` via `clip_neg_mag`) plus `p`, with the subtraction rearranged so
  neither part overflows.

The same primitive backs `clip_contains`: a point is inside a span when
`p >= origin` and the remaining length is positive. This is exact for the
half-open convention and for every `i64`/`u64` combination.

## Assumptions and limitations

- Only axis-aligned rectangles; no rounded corners, transforms or region
  subtraction. The stack intersects, it cannot add area back except by
  popping.
- `w`/`h` are trusted to be non-negative by construction (`u64`); there is no
  validation that a caller's rect is "sane".
- The maximal sentinel covers all but one `i64` coordinate; see above.
- `ClipStack` grows by one `ClipRect` per push. Pushing thousands of nested
  clips is linear in memory; nothing coalesces equal consecutive rects.
- `clip_contains` walks the whole stack (O(depth)). Because entries are nested,
  checking only the top would be equivalent; the loop is kept as the direct
  reading of "inside every rect".
- The module was written in one batch and never compiled (no compiler allowed
  in this workspace).

## Tests (`clip_tests.blood`)

1. Overlapping intersection (both argument orders).
2. Disjoint and edge-touching rects are empty.
3. Intersecting with an empty rect is empty.
4. Contains: inside, left/top edges, last unit, right/bottom edges, outside.
5. Push intersects with the top; pop restores each previous level.
6. A push that becomes empty stays empty until popped.
7. Empty stack: maximal top, unbounded contains, pop no-op.
8. Push on an empty stack is not truncated by the sentinel.
9. Negative-coordinate intersection.
10. Extreme spans (`i64::MIN` crossed by a positive start, and `i64::MAX`)
    without overflow.
