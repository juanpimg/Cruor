# js-dom2: the JavaScript DOM bridge in Blood

The JS interpreter (from the js-core lanes) plus the bridge to the engine's
DOM, HTML parser and CSS selector matcher. Scripts run against a `cruor.Dom`
arena through `run_scripts`, and the DOM globals are installed on the
interpreter as `document` and per-node wrapper objects.

Run it:

```sh
export PATH=$HOME/.blood/bin:$PATH
BLOOD_DB=/tmp/opencode/db-js-dom2 BLOOD_JOBS=1 blood load .
BLOOD_DB=/tmp/opencode/db-js-dom2 BLOOD_JOBS=1 blood test
```

319 tests (`js_tests*.blood`, `js_dom_tests*.blood`), all green.

## Layout

| File | Role |
|---|---|
| `dom.blood`, `dom_extra.blood`, `dom_ops.blood` | Arena DOM: nodes by index, parent/children, attributes, reparenting |
| `html*.blood` | Tolerant WHATWG-style HTML parser (`cruor.parse`) |
| `css*.blood`, `css_query.blood` | Selector/declaration parser, specificity and matching (`cruor.matches`) |
| `js_dom.blood` | Host bridge: `run_scripts`, `install_dom`, script ordering |
| `js_dom_nodes.blood` | Wrapper objects (one per arena node) and element accessors |
| `js_dom_query.blood` | `querySelector(All)`, `getElementsByTagName`, `getElementById`, `document.body`/`documentElement`, NodeList collections |
| `js_dom_html.blood` | `innerHTML` (get/set through the HTML parser) and `document.write` |
| `js_dom_events.blood` | `addEventListener`/`removeEventListener`/`dispatchEvent`/`click()` with bubbling |
| `js_dom_style.blood` | `style` object serialized to the `style` attribute |
| `dom_js.blood` | DOM helpers the bridge needs: fragment import, innerHTML serialization |
| `js_dom_tests*.blood` | Bridge behaviour tests, written before the implementation |

## DOM surface

- `document`: `getElementById`, `getElementsByTagName`, `querySelector`,
  `querySelectorAll`, `createElement`, `createTextNode`, `write`, `writeln`,
  `body`, `documentElement`.
- Elements: `getAttribute`/`setAttribute`, `appendChild`/`removeChild`,
  `querySelector(All)`, `getElementsByTagName`, `addEventListener`/
  `removeEventListener`/`dispatchEvent`/`click`, and the accessors `tagName`,
  `id`, `className`, `textContent`, `innerHTML`, `children`, `length`
  (element children) and `style`.
- Style: `color`, `width`, `height`, `display`, `fontSize`, `margin`,
  `padding`, `backgroundColor`, `textAlign`; writes update the CSS
  declarations in the element's `style` attribute (which is what the engine's
  style module reads), reads parse it back.
- Collections: `querySelectorAll`/`getElementsByTagName` return dense arrays
  (length, numeric indexing) with a NodeList-style `item(i)`. They reflect the
  document at call time; they are snapshots, not live lists.
- Events: event objects are plain objects with `type`, `target`,
  `currentTarget`, `defaultPrevented`, `stopPropagation()` and
  `preventDefault()`; dispatch bubbles from the target through its ancestors.
  There is no real input - only explicit `dispatchEvent` and `click()`.

## Selector support

`querySelector(All)` compiles the selector text with the engine's CSS selector
parser and matches with `cruor.matches`, so comma lists, descendant/child/
adjacent/sibling combinators, tag/id/class, attribute selectors and structural
pseudo-classes (`:first-child`, `:nth-child(An+B)`, `:not(...)`, ...) work.
Dynamic pseudo-classes (`:hover`, `:focus`, ...) never match in a static
document, as in the CSS engine.

## Limitations

- `document.write` appends to `<body>` (or the document root) rather than at
  the parser's current position; scripts it writes do run, because
  `run_scripts` rescans the tree after every script.
- `innerHTML` fragments are parsed inside a synthetic `<div>`, so table
  fragments are not given table context; serialization escapes text and
  attributes but does not normalize whitespace.
- `style` is a string-backed CSSOM-lite: only simple `prop: value`
  declarations, no shorthand expansion or computed styles.
- Event dispatch is single-phase (capture is not modelled), listeners are not
  deduplicated, and listener arrays/objects are never garbage collected.
- No `getElementsByClassName`, `classList`, `dataset`, `insertBefore`,
  `cloneNode`, `ownerDocument`, or layout/geometry properties.
