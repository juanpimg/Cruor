# Web Platform Tests

`tests/wpt/` es un subconjunto real de
[web-platform-tests](https://github.com/web-platform-tests/wpt) (BSD-3-Clause),
fijado en `WPT-REVISION.json` y verificado por `tools/check_wpt_manifest_files.py`:
CSS Syntax, DOM eventos y nodos, shadow DOM, custom elements, URL, atob y canvas.

**Hoy Blood no los ejecuta.** El runner Rust se retiró. Falta:

1. Vendorizar `resources/testharness.js` y `testharnessreport.js` (no están) en el
   mismo commit fijado y añadirlos al manifiesto.
2. Un `blood/src/wpt_runner_tests.blood` que cargue cada HTML, resuelva
   `/resources/`, `/common/` e `/images/` contra `tests/wpt/`, ejecute el event loop
   hasta completar y recoja el resultado por subtest.
3. Envolver `*.any.js` y `*.window.js` en una página HTML.
4. Revisar `allowlist.toml`, `baseline.json` y los `kind: skip` del manifiesto:
   describen el motor Rust.

El port inicial del runner está en la etiqueta `archive/lanes-incubator`
(`blood/lanes/harness-port`).
