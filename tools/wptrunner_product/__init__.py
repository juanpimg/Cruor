"""wptrunner product module for Cruor.

`cruor.py` is a drop-in `wptrunner.browsers` product: it launches the Cruor
binary with its WebDriver port and hands wptrunner the classic HTTP/BiDi
endpoint Cruor serves on loopback (see `crates/browser/src/webdriver.rs`).

wptrunner only imports products from its own package, so expose the module by
copying (or symlinking) it into a WPT checkout:

    cp tools/wptrunner_product/cruor.py \
       "$WPT/tools/wptrunner/wptrunner/browsers/cruor.py"

Then run (the exact invocation, also printed by `tools/wpt_upstream.py
--dry-run`):

    "$WPT/wpt" run --product cruor \
        --binary target/debug/cruor-native \
        --test-types testharness \
        --metadata target/wpt-meta \
        --no-manifest-download --no-manifest-update \
        --log-wptreport target/wptreport.json \
        dom/

`cruor.py` imports `wptrunner.browsers.base` when it is available and falls
back to a tiny offline shim otherwise, so `test_cruor.py` runs without wpt:

    python3 -m unittest discover -s tools/wptrunner_product
"""
