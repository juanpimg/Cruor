# calc: CSS `calc()` evaluator

Recursive-descent evaluator for CSS `calc()` length expressions over plain
`str` bytes and integer unit contexts. Blood 0.0.19, namespace `cruor`. No
imports, no Canvas, no Dom.

## Files

- `calc.blood`: the public entry point, the `CalcParser` state and the
  saturating arithmetic helpers.
- `calc_tests.blood`: `test` blocks covering the required cases. **Not run**:
  the task forbids compiling or running the Blood toolchain, so the tests are
  written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn calc_eval(expr: str, base: u64, font: u64) -> u64
```

Everything else is private to the module: `CalcParser` (plus its methods
`new`, `at_end`, `peek`, `skip_ws`, `sum`, `product`, `term`,
`number_with_unit`, `apply_unit`), the `CALC_*` byte/bound constants and the
`calc_*` helpers (`calc_is_space`, `calc_is_digit`, `calc_is_unit_letter`,
`calc_has_calc_prefix`, `calc_u64_to_i64`, `calc_sat_add`, `calc_sat_sub`,
`calc_abs_u64`, `calc_sat_mul_u64`, `calc_sat_mul`, `calc_sat_div`,
`calc_scale_base`).

## Semantics

### Grammar

```
sum     := product (('+' | '-') product)*
product := term (('*' | '/') term)*
term    := 'calc(' sum ')' | '(' sum ')' | number unit?
number  := ('+' | '-')? digit+
unit    := '%' | 'px' | 'em' | 'rem' | 'vw' | 'vh'
```

White space is skipped at every point where a token may start, so `12px+4px`,
`12px + 4px` and `  12px  +  4px  ` all parse. `calc(...)` is accepted where a
term is, so the wrapper may be omitted, nested (`calc(calc(10px))`) or mixed
with other terms (`calc(10px) + 2px`).

### Units

| unit | value |
|------|-------|
| none | the number itself (px-equivalent) |
| `px` | number |
| `em` | number × `font` |
| `rem` | number × 16 (fixed root font size) |
| `%`  | number × `base` / 100 |
| `vw` | number × `base` / 100 (approximation) |
| `vh` | number × `base` / 100 (approximation) |

`base` is the percentage basis (containing-block width) and `font` the em
basis. `rem` ignores `font` because the root font size is not part of the
signature; 16 is the initial root font size.

### Failure and saturation

- Unparseable input, trailing junk, an unbalanced parenthesis, an unknown
  unit or a division by zero makes the whole expression evaluate to `0`.
- Intermediates are signed i64 saturated to `[-i64::MAX, i64::MAX]` (the
  minimum is never produced, so every negation is overflow-free). The final
  value is clamped to `0` because a used length cannot be negative: `-10px +
  20px` is 10, `12px - 20px` is 0.
- Digit accumulation saturates at `i64::MAX`, unit scaling saturates through
  `calc_sat_mul` / `calc_sat_mul_u64`, so no input can overflow or trap.
- Nesting is capped at 64 levels (`CALC_MAX_DEPTH`); deeper input is treated
  as unparseable instead of risking stack exhaustion.

## Assumptions and decisions

- **Integer math only.** There is no decimal support: `1.5em` hits the `.`
  as trailing junk and evaluates to 0. Fractional lengths would need a
  numerator/denominator value type.
- **`vw`/`vh` are approximated.** The signature has no viewport, so both use
  `base/100` exactly like `%`. A real viewport would be a follow-up parameter.
- **`rem` is 16.** The root font size is not passed in; 16 matches the initial
  value used elsewhere in the port.
- **Unknown units are invalid.** Unlike `parse_len_ctx`, which treats them as
  px, a calc expression with `10foo` returns 0: silently guessing a unit hides
  authoring errors.
- **Lowercase units and `calc(` only.** Unit names and the function name are
  matched case-sensitively; CSS is case-insensitive there, but the port keeps
  the simple form for now.
- **Signed intermediates, unsigned result.** The u64 return type cannot
  express a negative length, so negatives clamp at the end rather than being
  rejected earlier.
- **Division truncates toward zero** (i64 semantics): `-7px / 2` is -3.
- **`calc_sat_div` by zero returns 0**, but the parser marks the expression
  invalid first, so `calc_eval` still yields 0.

## Constraints followed

- `let` is used without `mut`; no `as` casts, no imports, `//` comments only,
  one statement per line, no trailing `;`.
- Every top-level symbol carries the `Calc`/`calc_` prefix; `CALC_*`
  constants use the uppercase form of the same prefix.
- `calc.blood` is 322 lines, under the 400-line target; no file exceeds 500.
- Nothing outside `incubator/calc/` was touched; no compilation, no tests, no
  commits.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
