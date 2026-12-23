# selector2

Functional/relational pseudo-class helpers built on top of the existing
selector engine in `src/css_selector_parse.blood` and `src/css_match.blood`.
Lives under `incubator/` and is not wired into `package.blood`; nothing here was
compiled or run (the exercise forbids invoking blood/cargo/tests).

## Files

- `selector2.blood` - the module (`namespace cruor`).
- `selector2_tests.blood` - `test` blocks, written but not executed.
- `NOTES.md` - this file.

## Exported symbols

| Symbol | Signature | Meaning |
| --- | --- | --- |
| `sel2_parse_list` | `(arg: str) -> Vec<Selector>` | Parse a comma list of selectors (empty/blank -> empty list). |
| `sel2_matches_is` | `(d: Dom, node: u64, sels: Vec<Selector>) -> bool` | `:is` / `:where`: any argument matches. Empty -> `false`. |
| `sel2_matches_not` | `(d: Dom, node: u64, sels: Vec<Selector>) -> bool` | `:not`: no argument matches. Empty -> `true`. |
| `sel2_matches_has` | `(d: Dom, node: u64, sels: Vec<Selector>) -> bool` | `:has`: any descendant matches. Empty -> `false`. |

Internal helper: `sel2_matches_any(d, node, sels)` - wraps each `Selector` in a
bare `Rule` and calls the engine matcher.

## Reused engine pieces (read, not modified)

- `parse_selector_list(text: str) -> Vec<Selector>` (`css_selector_parse.blood`,
  not `pub` but callable in-package; `css_query.blood` already does this).
- `matches(r: Rule, d: Dom, node: u64) -> bool` (`css_match.blood`, `pub`).
- `MediaQuery.any()` (`css_media.blood`, `pub`), needed to build the bare
  `Rule { selector, decls: [], order: 0, media }`.

The `Rule`-wrapping pattern is copied from `query_matches` in `css_query.blood`,
including `move sels` on the helper parameter and `for s in move sels`.

## Assumptions and documented simplifications

1. **The argument list is parsed separately.** `parse_compound` only knows
   `:not(<compound>)`; `:is`, `:where` and `:has` are unknown functional
   pseudo-classes there and become `Pseudo.Never` inside a selector. The
   intended use is therefore `sel2_matches_*(d, node, sel2_parse_list(arg))`,
   not parsing `:is(...)` as part of a larger selector text.
2. **`:has` is "any descendant".** It does not implement relative selectors
   (no `>`, `+`, `~` anchoring to the subject), and it excludes the node
   itself. Because `matches` is right-to-left over the whole tree, an argument
   like `div span` may match through the anchor's ancestors, not just inside
   the subtree; this is accepted for the helper.
3. **No infinite recursion on `:has`.** `Selector` has no `:has` variant
   (`Compound` has no field for it), so `sel2_matches_any` can never call
   `sel2_matches_has`. The descendant walk is an iterative stack over the
   acyclic arena (parent/children indices), so it terminates.
4. **`:where` = `:is` here.** This layer only answers matching; specificity is
   not adjusted (`:where` should contribute zero specificity). Callers that
   care about specificity must handle it themselves.
5. **Non-element nodes.** `matches` rejects non-elements, so `:is` is false and
   `:not` is true on text/document nodes; `:has` can still find element
   descendants below them.
6. **Allocation in `:has`.** The helper consumes its selector list, so each
   descendant check uses `sels.clone()`: O(descendants x selectors). A borrowed
   matcher would avoid this, but the language-idiomatic pattern in this repo
   passes ownership.
7. **Tests not run.** `selector2_tests.blood` uses local Dom builders
   (`sel2_add_node`, `sel2_set_attr`) because `Dom.add`/`set_attr` do not compile
   with this compiler (see `css_tests.blood`), and it was never executed.

## Size

Both `.blood` files are well under the 400-line target / 500-line cap.
