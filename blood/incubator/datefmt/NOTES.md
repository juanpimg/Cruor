# datefmt

Proleptic Gregorian date math over milliseconds since the Unix epoch, in UTC.
Pure Blood, no imports, namespace `cruor`. Intended as a reusable engine
utility (Date builtins, HTTP dates, logs, parsers).

## Files

| File | Purpose |
| --- | --- |
| `datefmt.blood` | The module: four public functions plus private helpers. |
| `datefmt_tests.blood` | `test` blocks and small helpers. Written, **not run**. |
| `NOTES.md` | This document. |

## Public API

| Function | Meaning |
| --- | --- |
| `datefmt_civil_from_days(days: i64) -> (i64, i64, i64)` | Day count since 1970-01-01 to `(year, month 1..12, day)`. |
| `datefmt_days_from_civil(y: i64, m: i64, d: i64) -> i64` | Inverse: civil date to day count. |
| `datefmt_iso(ms: i64) -> str` | `"YYYY-MM-DDTHH:MM:SS.mmmZ"`. |
| `datefmt_parse_iso(s: str) -> Option<i64>` | Parses `"YYYY-MM-DD"` and `"YYYY-MM-DDTHH:MM:SS[.mmm]Z"`. |

All helpers are `datefmt_`-prefixed as the port rules require
(`datefmt_floor_div`, `datefmt_is_leap`, `datefmt_days_in_month`,
`datefmt_digits_at`, `datefmt_pad_into`, `datefmt_pad_year`).

## Algorithm

Howard Hinnant's era-based civil calendar algorithms
(<https://howardhinnant.github.io/date_algorithms.html>), the same ones the
`js` Date builtins use:

- days to civil: shift by 719468, split into 400-year eras (146097 days),
  recover the day-of-era, then month via `(5 * doy + 2) / 153`.
- civil to days: mirror, with March-based months so the leap day is last.

Negative instants use **floor** division, not Blood's truncating `/`
(1970-01-01 is not the zero of the era grid, so truncation would put pre-epoch
times one day late). `datefmt_iso(-1)` is `1969-12-31T23:59:59.999Z`.

## Assumptions and decisions

- **UTC only.** No time zone database, no offsets, no local time.
- **Proleptic Gregorian everywhere**, including before 1582 and for year 0 and
  negative years.
- **No leap seconds.** Every day is 86400000 ms; second 60 is rejected.
- **i64 milliseconds.** The full range is accepted by `datefmt_iso`; `days`
  stays far inside i64 for any i64 ms.
- **Year formatting**: at least four digits, sign only when negative
  (`-0001`, `0000`, `2026`, `10000`). `datefmt_parse_iso` accepts exactly four
  unsigned year digits, so it never produces negative years.
- **Strict parsing**: only the two shapes above. When a time is present the
  `Z` suffix is required; millis, if present, are exactly three digits.
  Separators are fixed (`-`, `-`, `T`, `:`, `:`, `.`, `Z`).
- **Field validation**: month 1..12, day 1..days-in-month (so 2000-02-30 and
  1900-02-29 are `None`), hour 0..23, minute 0..59, second 0..59.
- The `Option.None` sentinel `1` in `datefmt_test_parse_ms` only matters if a
  test input stops parsing; all such inputs must parse.

## Testing

`datefmt_tests.blood` covers: epoch = day 0; 2000-02-29; 1969-12-31 =
-86400000 and -1 ms; a sampled roundtrip over two 400-year cycles; year 0 and
year -1 formatting; date-only and full ISO parsing; and a list of invalid
strings. Per the task constraints (no compilation), the tests were not run;
they are reviewed by hand only.

## Port rules followed

`let` is treated as already mutable (no `let mut`), no `as` casts (`.to_u64()`,
`.to_i64()`), no imports, `mut` repeated at free-function call sites, `//`
comments only, one statement per line, no trailing `;`. The module is well
under the 400-line target.
