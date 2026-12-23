# wrap: pure line-breaking helpers

Greedy line breaking and break opportunities over plain widths and `str`
bytes. Blood 0.0.19, namespace `cruor`. No Canvas, no Dom, no imports.

## Files

- `wrap.blood`: the three public entry points.
- `wrap_tests.blood`: `test` blocks covering the required cases. **Not run**:
  the task forbids compiling or running the Blood toolchain, so the tests are
  written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn wrap_breaks(word_widths: Vec<u64>, space: u64, max_w: u64) -> Vec<u64>
pub fn wrap_opportunities(s: str) -> Vec<u64>
pub fn wrap_greedy(widths: Vec<u64>, max_w: u64) -> Vec<u64>
```

No private helpers were needed; every top-level symbol is `Wrap`/`wrap_`.

## Semantics

### `wrap_breaks(word_widths, space, max_w)`

Greedy algorithm, one pass over the widths:

- An empty line always takes the next word, even when it is wider than
  `max_w`. That guarantees progress, so a word wider than the line occupies
  its own line and the loop can never spin.
- Otherwise the word is appended when
  `line + space + word <= max_w`, else a new line starts at that word.

The result holds the index of every word that starts a line **after** the
first one. The first line starts at index 0 implicitly, so 0 is never
returned and a single line yields `[]`. Example: `[2, 5]` means lines start
at words 0, 2 and 5.

The fit test is written as subtraction guards
(`line_w <= max_w && space <= max_w - line_w && w <= max_w - line_w - space`)
rather than `line_w + space + w <= max_w`, so widths near `u64::MAX` cannot
overflow. Covered by a test with `0xFFFFFFFFFFFFFFFF`.

### `wrap_greedy(widths, max_w)`

Exactly `wrap_breaks(widths, 0, max_w)`: greedy packing with no spacing
between items, same return convention.

### `wrap_opportunities(s)`

Byte offsets just after an ASCII space (`0x20`) or hyphen (`0x2D`), e.g.
`"long-word"` -> `[5]`.

## Assumptions and decisions

- **`u64` widths.** Blood has no `usize`; lengths and indices are `u64`
  throughout the port.
- **Offsets strictly inside the string.** Only `0 < offset < s.len()` is
  returned, so a trailing separator yields no opportunity (the remainder
  would be empty). `"   "` -> `[1, 2]`.
- **Only ASCII space is a separator.** Tabs, newlines and non-breaking
  spaces are not opportunities here; the task says "spaces" and callers that
  handle other white space should normalise first.
- **No white-space collapsing.** Each separator produces its own offset
  (`"a  b"` -> `[2, 3]`); the consumer decides whether to skip breaks that
  would leave a line starting with a space.
- **UTF-8 is never split.** Both separators are ASCII, and UTF-8 continuation
  bytes are `>= 0x80`, so no offset can fall inside a multi-byte sequence.
  The function only inspects bytes; it never slices or re-encodes text.
- **Spacing is between words only.** `space` is counted once between two
  words; it is not charged after the last word of a line.
- **`max_w == 0`.** Every positive-width word gets its own line; all-zero
  widths still share one line because `0 + 0 + 0 <= 0`.

## Constraints followed

- `let` is used without `mut`; no `as` casts, no imports, `//` comments only,
  one statement per line, no trailing `;`.
- `wrap.blood` is well under the 400-line target; no file exceeds 500 lines.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
