# bidi: simplified Unicode Bidirectional Algorithm

One-paragraph bidirectional resolution for text runs, after UAX #9. Blood
0.0.19, namespace `cruor`.

## Files

- `bidi.blood`: classification, W/N/I rules, L1 (trailing whitespace) and L2.
- `bidi_tests.blood`: `test` blocks for the required cases. **Not run**: this
  task forbids compiling or running the Blood toolchain, so the tests are
  written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn bidi_class(cp: u32) -> u8
pub fn bidi_levels(classes: Vec<u8>, base: u8) -> Vec<u8>
pub fn bidi_reorder(levels: Vec<u8>) -> Vec<u64>
```

Everything else is private and prefix-named (`Bidi_L` .. `Bidi_WS`,
`bidi_para_level`, `bidi_sos`, `bidi_is_strong`, `bidi_is_neutral`,
`bidi_n1_dir`, `bidi_copy`, `bidi_w1` .. `bidi_w7`, `bidi_resolve_weak`,
`bidi_resolve_neutrals`, `bidi_implicit_level`, `bidi_implicit_levels`,
`bidi_reset_levels`, `bidi_max_level`, `bidi_min_odd_level`,
`bidi_reverse_range`, `bidi_reverse_level_runs`).

## Class encoding

The codes are this module's own compact encoding, **not** the numeric values
of the Unicode `Bidi_Class` property: `L=0 R=1 AL=2 EN=3 AN=4 ES=5 ET=6 CS=7
NSM=8 BN=9 ON=10 WS=11`. `bidi_levels` normalises any code above 11 to `ON`.

## API contract

- `base` is the base direction: even values (0) mean LTR, odd (1) mean RTL.
  Only the low bit is used (`bidi_para_level`), so any `u8` is accepted.
- `bidi_levels` returns one embedding level per input class, in logical order.
  Levels stay small (0..3 in this simplified model) because only the
  paragraph level and one implicit increment are used.
- `bidi_reorder` returns logical indices in visual left-to-right order. It
  is the L2 pass alone, so it can be applied to levels from anywhere.

## What is implemented

- Paragraph level from the base direction (P2/P3 replaced by the explicit
  base).
- W1 (NSM), W2 (EN after AL), W3 (AL to R), W4 (ES/CS between numbers),
  W5 (ET next to EN), W6 (leftover separators to ON), W7 (EN after L).
- N1/N2 (neutral runs; EN and AN count as R for N1).
- I1/I2 (implicit levels; numbers get +2 in LTR and +1 in RTL).
- L1 only for the trailing whitespace run.
- L2 (reverse runs from the highest level down to the lowest odd level).

## Simplifications (documented deviations)

- **No X rules.** Explicit embeddings, overrides and isolates
  (LRE/RLE/LRO/RLO/PDF/LRI/RLI/FSI/PDI) are not modelled; their code points
  fall through to the default class.
- **No N0.** Bracket pairs are not matched; brackets are plain `ON`.
- **No L4.** Characters are never mirrored for display.
- **BN is not removed.** It stays in the stream and is treated as neutral;
  UAX #9 removes it before the W rules. An NSM after BN therefore copies BN
  instead of the last visible type.
- **W rules are sequential**, not run-synchronous: a W4 resolution can feed
  the next position. The result is the same for the simple alternations this
  module classifies.
- **W2 is unobservable here.** After W2 both EN and AN resolve to the same
  levels under N1, I1 and I2, so the rule is implemented for fidelity but no
  test can distinguish it.
- **B and S are folded into WS.** The class set has no separate boundary or
  segment types. Since the input is a single paragraph, L1 only resets the
  trailing whitespace run; interior whitespace keeps its N1/N2 level, which
  matches UAX #9 L1 for interior whitespace.
- **Classification is a subset.** ASCII letters are L; ASCII digits EN;
  Hebrew 0x0590-0x05FF R; Arabic 0x0600-0x06FF and 0x0750-0x077F AL; the
  Arabic-Indic digit ranges 0x0660-0x0669 and 0x06F0-0x06F9 AN (tested before
  the blocks that contain them); combining marks 0x0300-0x036F NSM; space
  and the C0 whitespace controls WS; `+ -` ES; `$ % #` ET; `, . / :` CS;
  remaining C0 controls and DEL BN; other ASCII punctuation ON. Everything
  else is ON by default, including non-ASCII letters outside these blocks
  (Greek, Cyrillic, Latin-1 letters) and all emoji.
- **No line breaking.** The whole input is one paragraph; callers must split
  on paragraph separators first.

## Assumptions

- The module is compiled inside the `cruor` namespace next to the rest of the
  engine; it has no imports and needs no `std` types.
- Input classes come from `bidi_class` or any other source using the same
  encoding; unknown codes are treated as ON rather than trapping.
- `bidi_reorder` assumes the levels fit in a `u8`; logical indices are
  returned as `u64` because `Vec` lengths are `u64`.

## Constraints followed

- `let` is used without `mut`; `mut` is repeated at free-function call sites.
- No `as` casts, no imports, `//` comments only, one statement per line, no
  trailing `;`.
- `bidi.blood` is 388 lines (target 400, cap 500); no file exceeds the cap.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was forced by
the timebox.
