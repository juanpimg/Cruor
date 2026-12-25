# Grid track resolution (Blood 0.0.19)

Pure CSS grid track sizing for the Blood port: parsing a track list and
resolving it to pixel widths. It has no `Layout` dependency, so it can be
tested without a document.

Files: `grid.blood` (implementation), `grid_tests.blood` (`test` blocks, **not
run** in this lane), `NOTES.md`.

## Exported symbols

- `GridTrack` - `{ auto: bool, size: u64, fr: u64 }`, plus
  `GridTrack.new(is_auto, size, fr)`.
- `grid_parse_tracks(s: str) -> Vec<GridTrack>`
- `grid_resolve(tracks: Vec<GridTrack>, available: u64, gap: u64) -> Vec<u64>`
- `grid_offset(widths: Vec<u64>, gap: u64, i: u64) -> u64`

Every other top-level symbol is private and prefixed `grid_`.

## Parsing (`grid_parse_tracks`)

The input is split on ASCII whitespace and each token is classified:

- `auto`, `min-content`, `max-content` (ASCII case-insensitive) -> auto track.
- `<n>px` or a bare integer -> fixed track of `n` pixels.
- `<n>fr` -> flexible track with `n` fr.
- everything else is junk and skipped: percentages, `em`/`rem`/`vw`, decimals,
  negative numbers, `minmax(...)`, `repeat(...)`, `fit-content(...)`.

The reason percentages and other units are skipped is that resolution only
knows one number (`available`); there is no containing block, font or viewport
here.

## Resolution (`grid_resolve`)

1. `gaps = gap * (n - 1)` (saturating), `content = max(0, available - gaps)`.
2. Fixed tracks get `size`; auto tracks get `size` as their content hint
   (`0` for a plain `auto`). Both count against `content`.
3. `remaining = max(0, content - used)` is split among the fr tracks:
   `base = remaining / total_fr`, then each fr track gets `base * fr`; the
   integer leftover is distributed with cumulative targets so the last fr
   track absorbs the rounding remainder. The fr widths therefore sum exactly
   to the distributed amount.

An auto track can be given a minimum by constructing
`GridTrack.new(true, min, 0)` directly; the parser never does.

## Assumptions and arithmetic safety

- Integer math only, in `u64`. Lengths are capped at 1e9 px, fr counts at 1e6
  and a track list at 1024 tracks. With those caps `total_fr <= ~1.024e9` and
  `leftover * acc < total_fr^2 < 1.06e18`, so no product can overflow `u64`.
  Hand-built track lists that bypass `grid_parse_tracks` must respect the same
  caps; `grid_resolve` does not re-clamp them.
- `available`, `gap` and widths coming from a caller are combined with
  saturating add/mul/sub, so absurd values clamp at `u64::MAX` instead of
  wrapping.
- Fixed tracks are never shrunk: when they exceed the available width the
  result overflows (the caller sees widths larger than `available`) and fr
  tracks get 0. Auto hints are kept too, like CSS minimums.
- If there are no fr tracks, leftover space stays unallocated; this module does
  not implement `justify-content`/`align-content` stretch.
- `grid_offset` returns the start of track `i` (sum of previous widths plus
  one gap per previous boundary). For `i >= len` it returns the end edge:
  all widths plus `gap * (len - 1)`, with no trailing gap.
- `fr` tracks have no automatic minimum here (CSS `minmax(auto, <fr>)`): they
  can shrink to 0 under overflow.
- Field visibility follows the existing Blood modules: fields are readable
  inside the package, which is what `grid_tests.blood` relies on.

## Testing

`grid_tests.blood` covers: parsing with junk, the empty string, fixed-only
sizing, a single fr track, 1fr/2fr = 1:2, gap accounting, auto (default and
explicit hint), fixed overflow, fr starved by overflow, integer remainder, no
fr tracks, and offsets. The brief for this module forbids running the Blood
compiler, so these tests are written but have **not** been executed.
