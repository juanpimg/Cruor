# Upstream Test262 subset

This directory holds a **pinned subset of the real [tc39/test262](https://github.com/tc39/test262)
tree**, not locally authored smoke cases.

- `tree/` mirrors an upstream checkout: `tree/test/...` are verbatim test files and
  `tree/harness/...` are the upstream harness includes (`assert.js`, `sta.js`,
  `propertyHelper.js`, `doneprintHandle.js`, ...).
- `MANIFEST.json` records the upstream commit (`revision`), the bounded directories run by
  default and the SHA-256 digest of every vendored file. `python3 tools/test262_pin.py --check`
  verifies the digest.
- `allowlist.toml` documents known failures. Every entry needs `reason`, `issue` and `spec`;
  the Rust gate that enforced it was removed.
- `LICENSE` is the upstream BSD-3-Clause license (see `NOTICE.md`).

The vendored subset is deliberately small. The runner is Blood's `blood/src/js/test262_runner_tests.blood`:

```sh
cd blood && tools/blood1 test -k test262
```

It reads `../tests/test262/tree`. To run another checkout, write its path in
`blood/test262_root.txt` (ignored by git).

## Harness behaviour

Each case runs in a fresh interpreter with `assert.js`, `sta.js` and its `includes`.
`negative` tests must throw the expected error. Module, async, raw and tail-call
tests, and unavailable includes, are skipped. The test fails if the pass count
drops below `BASELINE_PASS`.
