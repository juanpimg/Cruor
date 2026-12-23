# Tolerant XML subset (`xml.blood`)

A small, forgiving XML parser in Blood 0.0.19, namespace `cruor`, that builds
the engine Dom from `src/dom.blood` (`Dom.new`, `Dom.add`, `Dom.add_text`,
`Dom.set_attr`). No imports; only `str`, `Vec`, `Option`, `Dom` and
`std.text.from_scalar` from the standard library.

## Files

- `xml.blood`: the parser and the public entry point `xml_parse`.
- `xml_tests.blood`: `test` blocks for the required cases. **Not run**: the
  task forbids compiling or running the Blood toolchain in this session, so the
  tests are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn xml_parse(input: str) -> Dom
```

Everything else is private and also carries the prefix: `XmlParser` with
`new`, `at_end`, `peek`, `peek_at`, `starts_at`, `skip_ws`, `current`, `close`,
`read_name`, `skip_until_byte`, `skip_comment`, `skip_pi`, `parse_text`,
`parse_cdata`, `parse_attrs`, `read_attr_value`, `parse_start_tag`,
`parse_end_tag`, `at_raw_end`, `parse_raw`, `parse_node`; and the free helpers
`xml_is_space`, `xml_lower_byte`, `xml_is_name_byte`, `xml_name_is`,
`xml_digit`, `xml_find_semi`, `xml_parse_radix`, `xml_entity`,
`xml_decode_entities`.

## Semantics

`xml_parse` creates a Document node (index 0, `NO_PARENT`) and a parser cursor
over the input. The cursor keeps parallel stacks of open element ids and tag
names; index 0 is the Document, so it can never be closed. The loop consumes
one construct at a time until end of input:

1. **Text**: everything up to the next `<`, entity-decoded, as a Text child of
   the current element (empty runs are dropped; whitespace is preserved).
2. **Comment** `<!-- ... -->`: skipped; an unterminated comment runs to EOF.
3. **CDATA** `<![CDATA[ ... ]]>`: the content is added verbatim as text.
4. **Declaration** `<!DOCTYPE ...>` and friends: skipped to the first `>`.
5. **Processing instruction** `<? ... ?>`: skipped.
6. **End tag** `</name>`: the nearest open element with that exact name is
   closed together with everything above it; a stray end tag is ignored.
7. **Start tag**: name, attributes, then either `/>` (element closed at once)
   or `>` (element pushed and becomes the current parent). `<script>` and
   `<style>` then switch to raw-text mode: everything up to their end tag is a
   single undecoded text node.

Attribute names stop at white space, `/`, `>`, `=`, `<`, `!`, `?`, quotes,
`&` and `;`; any other byte, including all non-ASCII bytes, is part of the
name. Values may be single-quoted, double-quoted or unquoted, are
entity-decoded, and are stored with `Dom.set_attr`. A missing `=` gives an
empty value (boolean attribute). Stray bytes inside a tag are skipped.

Entity decoding handles the five predefined entities (`amp`, `lt`, `gt`,
`quot`, `apos`) and numeric references `&#N;` / `&#xN;` / `&#XN;`. A numeric
reference is only decoded when it is a valid Unicode scalar value (non-zero,
at most U+10FFFF, not a surrogate); otherwise the reference text is kept.

## Assumptions and decisions

- **Always succeeds.** There is no error type: malformed input simply yields
  fewer nodes. The return value is always a Document root, even for empty
  input (one node, no children).
- **Several roots are kept.** XML allows one root element; this parser
  attaches every top-level element and text run to the Document, so
  fragments and sloppy documents survive.
- **No namespaces.** Names are kept verbatim (`p:x` stays `p:x`) and end-tag
  matching is case-sensitive, as XML requires.
- **Mismatched end tags are recoverable.** The nearest matching open element
  is closed; unmatched end tags are ignored; unclosed elements stay nested in
  their parent at EOF.
- **Text nodes are not merged.** Adjacent runs (text, CDATA, stray `<`) become
  separate Text children; concatenating children reproduces the content.
- **Comments, processing instructions and the doctype are dropped.** The Dom
  has only Document, Element and Text kinds, so there is nowhere to keep them.
- **CDATA is text.** No distinct node kind exists in the Dom.
- **Raw `<script>`/`<style>` is an HTML convenience**, not XML: XML has no raw
  text elements. The end tag is matched case-insensitively and needs white
  space, `>` or `/` after the name.
- **Unquoted attributes and `<` as text are tolerated** (XML would reject
  both). A `<` that starts no name is emitted as text.
- **Duplicate attributes are all stored**; `Dom.attr` returns the first one.
- **Declarations stop at the first `>`**, so a doctype with an internal subset
  containing `>` is cut short (documented limitation, not a trap).
- **Encoding is whatever `str` is** (UTF-8). No BOM handling, no encoding
  declaration.
- **Never traps.** All scans are bounded by `len()`, the numeric accumulator is
  capped by digit count, and slices are only cut at ASCII delimiters or at
  positions that are UTF-8 boundaries by construction.

## Constraints followed

- `let` without `mut` (bindings are mutable anyway); no `as` casts, no imports,
  `//` comments only, one statement per line, no trailing `;`.
- Every top-level symbol starts with `Xml`/`xml_`.
- `xml.blood` is exactly 400 lines (the target); nothing exceeds the 500 cap.
- Nothing outside `incubator/xml/` was touched; no compilation, no tests, no
  commits.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
