# transform incubator

Integer-only 2D CSS transform parsing and application for a browser engine,
written in Blood 0.0.19. `transform.blood` is the module, `transform_tests.blood`
holds `test` blocks. The directory sits outside `src/`, so the gate does not
compile or run it.

## Representation

Everything is fixed point, so the module needs no floating point and no libm:

- point coordinates: whole pixels, `i64` (`TfPoint`);
- scale, skew and matrix factors: thousandths, `1.0 == 1000`;
- angles: whole degrees;
- one `Tf` stores a `TfKind` plus two `i64` payloads `a` and `b`:
  - `Translate`: `a = tx px`, `b = ty px`;
  - `Scale`: `a = sx`, `b = sy` (thousandths);
  - `Rotate`, `SkewX`, `SkewY`: `a = degrees`, `b = 0`;
  - `Matrix`: `a = pack(m11, m12, m21)`, `b = pack(m22, m31, m32)`, every entry
    in thousandths. CSS `matrix(a,b,c,d,e,f)` maps to `m11=a m12=b m21=c
    m22=d m31=e m32=f`, so `(x, y)` becomes
    `((m11*x + m21*y + m31)/1000, (m12*x + m22*y + m32)/1000)`.

## Rotation approximation

`Tf_SIN` is a 91-entry table of `sin(0..90 degrees) * 1000`, rounded to the
nearest integer. Any angle is reduced modulo 360 and folded into that quarter:

- `0..90`: `sin(d)`;
- `91..180`: `sin(180 - d)`;
- `181..270`: `-sin(d - 180)`;
- `271..359`: `-sin(360 - d)`.

`cos(d)` is `sin(d + 90)`. Rotation is
`((x*cos - y*sin)/1000, (x*sin + y*cos)/1000)`. Each table entry is off by at
most 0.5/1000, so a rotated coordinate is off by roughly
`(|x| + |y|) / 2000` pixels; for a 100 px offset that is under 0.1 px. Exact
cardinal angles are exact: 0, 90, 180 and 270 degrees use table values 0/1000,
so `rotate(90deg)` maps `(x, y)` exactly to `(-y, x)`.

`tan(d)` is `sin(d)*1000/cos(d)`. At 90 and 270 degrees, where it is undefined,
it returns 0, so `skewx(90deg)` and `skewy(90deg)` are treated as identity.

## Parsing

`tf_parse` scans for `name(...)` groups. Function names are ASCII
case-insensitive; `bogus(1)`, a bare word, or a function with an unknown name is
skipped. Arguments are split on commas and spaces, trimmed, and empty pieces are
dropped, so `translate(10px, 5px)` and `translate(10px 5px)` are equivalent.
Numbers accept a sign, digits and an optional decimal part; the unit suffix
(`px`, `deg`, ...) is ignored. Fractional pixels in `translate` and fractional
degrees in `rotate`/`skew` are truncated toward zero. `scale()` with no argument
and `matrix()` with fewer than six are skipped; `translate()` and `rotate()`
with no argument act as identity. `px` is the only length unit considered;
percentages and `em` are read as raw numbers (documented limitation).

## Composition order

`tf_apply` walks the list left to right: the first entry is applied to the
point, its result feeds the second entry, and so on. An empty list is the
identity. This is the literal reading of "composed left to right", and it is
deliberately simpler than full CSS: CSS multiplies matrices as
`M = M1 * M2 * ...` and applies the rightmost function first. For
`translate(10px) scale(2)` on `(1, 0)` this module gives `22`; CSS gives `12`.
The two orders differ for every non-commuting pair, which the tests assert.

## Limits

- Matrix entries are packed in three 21-bit lanes per `i64` (thousandths), so a
  single matrix entry must be within `[-1048.576, 1048.575]`; values outside
  wrap modulo `2^21`. This is plenty for typical scales, but large translations
  in a raw `matrix()` need a different encoding.
- Arithmetic is `i64`: extremely large coordinates times a factor can overflow.
- Only 2D transforms are modelled; there is no `perspective` or 3D.
- No compilation or test run was possible in this task (no Blood toolchain
  allowed), so the module is syntax-reviewed by hand only.
