# httpdate

HTTP-date handling over Unix milliseconds, UTC, in pure Blood (namespace
`cruor`, no imports). It parses the three date formats RFC 9110 section 5.6.7
requires a recipient to accept and always formats as IMF-fixdate.

## Files

| File | Purpose |
| --- | --- |
| `httpdate.blood` | The module: four public functions plus private helpers. |
| `httpdate_tests.blood` | `test` blocks and two small helpers. Written, **not run**. |
| `NOTES.md` | This document. |

## Public API

| Function | Meaning |
| --- | --- |
| `httpdate_parse(s: str) -> Option<i64>` | Any of the three HTTP-date formats to Unix ms. |
| `httpdate_format(ms: i64) -> str` | Unix ms to IMF-fixdate, truncated to a whole second. |
| `httpdate_days_from_civil(y, m, d) -> i64` | Civil date to days since 1970-01-01. |
| `httpdate_civil_from_days(days) -> (i64, i64, i64)` | Inverse: `(year, month 1..12, day)`. |

Every top-level symbol is `httpdate_`-prefixed, including the private helpers
(`httpdate_floor_div`, `httpdate_is_leap`, `httpdate_days_in_month`,
`httpdate_digits_at`, `httpdate_eq_ci`, `httpdate_month_from_name`,
`httpdate_short_weekday`, `httpdate_long_weekday`, `httpdate_parse_time`,
`httpdate_ms_from_parts`, `httpdate_parse_imf`, `httpdate_parse_rfc850`,
`httpdate_parse_asctime`, `httpdate_pad_into`, `httpdate_pad_year`,
`httpdate_month_name`, `httpdate_weekday_index`, `httpdate_weekday_name`).

## Formats

    IMF-fixdate   Sun, 06 Nov 1994 08:49:37 GMT    (fixed 29 bytes)
    RFC 850       Sunday, 06-Nov-94 08:49:37 GMT   (weekday 6..9 letters)
    asctime       Sun Nov  6 08:49:37 1994         (fixed 24 bytes, day space-padded)

The parser dispatches by trying IMF, then RFC 850, then asctime. Each shape is
checked position by position (separators, field widths, `GMT`), so junk of the
wrong length fails on the length check alone.

## Algorithm

Howard Hinnant's era-based civil calendar algorithms
(<https://howardhinnant.github.io/date_algorithms.html>): shift by 719468
days, split into 400-year eras of 146097 days, recover the day-of-era, then the
month with `(5 * doy + 2) / 153`. The inverse mirrors it with March-based
months so the leap day falls last.

Negative instants use **floor** division, not Blood's truncating `/`: 1970-01-01
is not the zero of the era grid, so truncation would put pre-epoch times one
day late. `httpdate_format(-1)` is `Wed, 31 Dec 1969 23:59:59 GMT`.

Weekdays come from the day count: 1970-01-01 (day 0) was a Thursday, index 4
in a Sunday-first week, so `floor_mod(days + 4, 7)`.

## Assumptions and decisions

- **UTC only.** No time zone database, no offsets, no local time.
- **Proleptic Gregorian everywhere**, including before 1582 and for year 0 and
  negative years.
- **i64 milliseconds.** Every public function accepts the full i64 range
  without trapping.
- **No leap seconds.** Every day is 86400000 ms; second 60 is rejected.
- **Field validation.** Month 1..12, day 1..days-in-month (1900-02-29 and
  1994-02-31 are `None`), hour 0..23, minute 0..59, second 0..59.
- **Two-digit year pivot** (RFC 850), per the task statement: `> 50` means
  19xx, otherwise 20xx (94 -> 1994, 50 -> 2050, 51 -> 1951).
- **Weekday names are validated but not cross-checked** against the date: a
  well-formed name is accepted even if it names the wrong day, matching
  browser practice (the date fields are authoritative).
- **Names are matched ASCII-case-insensitively** (`sun, 06 nov ... gmt`
  parses). RFC 9110 fixes the spelling; leniency only recovers dates from
  sloppy servers.
- **Formatting truncates toward the past**: a non-whole-second instant is
  rounded down to the second, so parsing the result loses the sub-second part.
- **Year rendering**: at least four digits, a sign only for negative years
  (`-0001`, `0000`, `1970`, `10000`). Dates outside 0..=9999 cannot be
  produced by the parser (IMF/asctime carry four digits, RFC 850 maps to
  1951..2050), and a formatted year outside that range is not a valid
  IMF-fixdate, but it still renders without trapping.

## Testing

`httpdate_tests.blood` covers: the 1970 epoch in all three formats; one
instant (1994-11-06T08:49:37Z = 784111777000) parsed from each format and
formatted back; the leap day 2000-02-29 and the rejection of 1900-02-29;
pre-epoch instants (-1, -1000, -1001 ms) exercising floor division; the
two-digit year pivot (50/51/94); invalid month and day names; invalid fields
(hour 24, minute 60, second 60, day 0, Feb 31, wrong zone, truncated and
overlong strings); case-insensitive names; a sampled days/civil roundtrip over
two 400-year cycles; a format/parse roundtrip over 400 instants; and extreme
i64 inputs. Per the task constraints (no compilation) the tests were **not**
run; they are reviewed by hand only.

## Port rules followed

`let` treated as already mutable (no `let mut`), no `as` casts (`.to_u64()`,
`.to_i64()`), no imports, `mut` repeated at free-function call sites, `//`
comments only, one statement per line, no trailing `;`. `httpdate.blood` is
406 lines: under the 500-line hard cap, essentially at the 400-line target.
