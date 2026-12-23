# ser: Dom to HTML

Serializer for the arena `Dom` of `src/dom.blood`.

## Files

- `ser.blood` - the module (namespace `cruor`).
- `ser_tests.blood` - `test` blocks; not run in this batch.
- `NOTES.md` - this file.

## Exported symbols

- `ser_html(d: Dom, root: u64) -> str`
- `ser_escape_text(s: str) -> str` - escapes `&`, `<`, `>`.
- `ser_escape_attr(s: str) -> str` - escapes `&`, `"`, `<`, `>`.

Private helpers (all `ser_`-prefixed): `ser_is_void`, `ser_escape`,
`ser_node`, `ser_children`, `ser_element`.

## Behaviour

- `Document` root: emits its children (no wrapper of its own).
- `Element`: `<tag attr="value" ...>` with attributes in insertion order,
  then children, then `</tag>`. Void elements (WHATWG HTML §13.1.2) get no end
  tag and no children.
- `Text`: escaped character data; an empty text node emits nothing.
- There are only these three `NodeKind` variants in this Dom, so nothing is
  skipped. Comments and doctypes do not exist here.

## Assumptions

- `root` is a valid node id; like the rest of the arena API, no bounds check.
- Attribute order: `dom.blood` exposes no ordered attribute accessor
  (`Dom.attr` is by name), so `ser_element` reads `d.nodes[id].attrs`
  directly. The fields are `(pkg, ns)`-private and this module shares package
  and namespace with `dom.blood`, exactly as `dom_extra.blood` documents.
  No existing file was edited.
- Escaping follows the task contract, not the older `dom_js.blood`
  `innerHTML` helper: attribute values here also escape `<` and `>`.

## Known limitations

- No rawtext/RCDATA exception: `script`/`style` text is escaped like any text,
  so a parse of that output keeps the text but the original raw characters
  are not reproduced verbatim. `dom_js.blood` has the rawtext version.
- Recursive descent: very deep trees can exhaust the stack (the existing
  parser has the same shape).
- No output-size limit or truncation (unlike `serializer_fragment.blood`).
