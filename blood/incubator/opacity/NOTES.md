# Group opacity for a Canvas region

`opacity.blood` implements group opacity for an axis-aligned rectangle of the
software raster surface. `Canvas` and `Color` come from `src/raster.blood` in
the same `cruor` namespace, so the module has no imports.

## Exported symbols

| symbol | purpose |
| --- | --- |
| `op_save(c, x, y, w, h) -> Vec<u8>` | copy the (clipped) region out |
| `op_restore(mut c, x, y, w, h, saved, alpha)` | composite the painted region back over the saved backdrop with the group's alpha |
| `op_apply(mut c, x, y, w, h, alpha)` | multiply the region's alpha channel by `alpha` |

Private helpers: `op_clip_width`, `op_clip_height`, `op_region_copy`.

## The algorithm

Group opacity is a three-step protocol, driven by the caller:

1. `let saved = op_save(c, x, y, w, h)` before painting the children.
2. Paint the children normally (`Canvas.fill_rect`, `Canvas.set`, ...).
3. `op_restore(mut c, x, y, w, h, saved, alpha)` with the group's opacity.

`op_restore` lerps every channel between the saved backdrop `B` and the painted
result `P`:

    out = (B * (255 - alpha) + P * alpha) / 255

So `alpha == 0` keeps the saved region (the group is invisible), `alpha == 255`
keeps the painted region (a no-op, short-circuited), and any intermediate alpha
interpolates.

### Why this formula

The task text says "blend saved over current with alpha", which read literally
is `B * alpha + P * (255 - alpha)` and would make alpha 255 restore the saved
pixels. The required tests say the opposite: alpha 0 keeps the saved region and
alpha 255 leaves the painted region. That is the correct meaning of *group*
opacity, where `alpha` is the opacity of the group (the painted result), not of
the backdrop: at alpha 0 the group contributes nothing and the backdrop shows,
at alpha 255 the group is fully opaque. The tests and this module follow the
group semantics; the prose is read as "composite the group over the saved
backdrop with alpha".

### Exactness

The lerp is exact for an opaque group. If the children themselves blend with
the backdrop, exact group opacity needs the children rendered into a
transparent layer first and that layer composited once. `Canvas` is opaque
RGBA8 with no separate layer, so the lerp is the standard approximation. It is
exact whenever the group covers the region opaquely, which is the common case
for UI subtrees.

## Clipping and the saved buffer

The region is clipped to the canvas once per call. `op_save` stores only the
clipped pixels, row-major RGBA (4 bytes per pixel, no padding). `op_restore`
recomputes the same clip from the canvas dimensions, so:

- callers must pass the same `x, y, w, h` to save and restore;
- the canvas must not change size in between;
- a partially off-canvas region round-trips correctly;
- a fully off-canvas region saves an empty buffer and both restore and apply
  are no-ops;
- `op_restore` ignores a `saved` buffer whose length does not match
  `clipped_width * 4 * clipped_height` (wrong region, wrong canvas, or not a
  buffer from `op_save`).

## Implementation notes

- Only the public `Canvas` API is used (`width`, `height`, `view`, `set`):
  raster's fields are private to `raster.blood`.
- `op_region_copy` snapshots the pixels before anything is written. Writing
  through `Canvas.set` while a `Canvas.view` slice of the same canvas is alive
  would alias the buffer; the snapshot avoids that.
- Writes go through `Canvas.set`, one pixel at a time, which also clips.
- Cost: O(clipped area) time for each entry point plus one snapshot per call;
  no allocation when the region is empty.

## Assumptions

- `alpha` is the group opacity: 255 means no-op for both `op_restore` and
  `op_apply`.
- Channels are independent 8-bit values; blending truncates like the rest of
  `raster.blood` (`/ 255` integer division).
- `op_apply` multiplies the stored alpha: `a' = a * alpha / 255`, leaving RGB
  untouched. On a freshly filled canvas the alpha is 255, so it mainly
  matters for pixels stored with partial alpha via `Canvas.set`.
- No failure modes: out-of-range regions are clipped, never an error.

## Verification

`opacity_tests.blood` holds the tests (save/restore at alpha 128, 0 and 255,
off-canvas no-op, 1x1 region, wrong-length buffer, `op_apply`). This environment
has no Blood compiler, so the files were never compiled or executed; the tests
are written to run with the rest of the suite, not run here.
