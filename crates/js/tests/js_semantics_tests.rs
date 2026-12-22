//! Core JS semantics regressions that real-world libraries depend on:
//! RegExp-aware replace, function arity, computed-key writes on functions,
//! string array indices and Element.toggleAttribute.

#![cfg(feature = "js")]

use megi_js::Budget;
use megi_js::runtime::JsRuntime;

fn runtime() -> JsRuntime {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime.set_budget(Budget::SMALL);
    runtime
}

#[test]
fn string_replace_supports_regexp_patterns_and_function_replacements() {
    // ECMA-262 22.1.3.15: replace(search, replacement) with a RegExp
    // search (global, captures, named groups, $&) and a callback.
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "['a1b2c3'.replace(/\\d/g, '#'), \
                  '2026-12-16'.replace(/(\\d+)-(\\d+)-(\\d+)/, '$3/$2/$1'), \
                  'abc'.replace(/b/, '[$&]'), \
                  'hello world'.replace(/o/g, function (m) { return m.toUpperCase(); }), \
                  'x=1'.replace(/(?<k>\\w)=(?<v>\\d)/, '$<v>=$<k>'), \
                  'abc'.replace('b', '$1'), \
                  'nomatch'.replace(/z/, 'y')].join('|')",
                "replace.js"
            )
            .expect("replace"),
        "a#b#c#|16/12/2026|a[b]c|hellO wOrld|1=x|a$1c|nomatch"
    );
}

#[test]
fn function_length_is_the_declared_parameter_count() {
    // ECMA-262 20.2.4.1: libraries (underscore) compute arity from fn.length.
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "[(function (a, b) {}).length, (function () {}).length, Math.max.length].join(',')",
                "flen.js"
            )
            .expect("function length"),
        "2,0,0"
    );
}

#[test]
fn typeof_does_not_treat_ordinary_proxy_named_properties_as_proxies() {
    // jQuery defines $.proxy on its function objects; a "proxy" property
    // alone must not change typeof (only real Proxy objects delegate).
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "var o = { proxy: function () {} };
                 [typeof o, typeof {}, typeof new Proxy({}, {}), typeof new Proxy(function () {}, {})].join(',')",
                "proxy-marker.js"
            )
            .expect("typeof"),
        "object,object,object,function"
    );
}

#[test]
fn toggle_attribute_flips_presence_and_honours_force() {
    // DOM 4.9: toggleAttribute flips presence (or obeys force) and returns
    // the final presence; omitted force means "flip".
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "var d = document.createElement('div');
                 [d.toggleAttribute('hidden'), d.hasAttribute('hidden'),
                  d.toggleAttribute('hidden'), d.hasAttribute('hidden'),
                  d.toggleAttribute('hidden', true), d.toggleAttribute('hidden', true),
                  d.getAttribute('hidden'),
                  d.toggleAttribute('hidden', false), d.hasAttribute('hidden')].join(',')",
                "toggle.js"
            )
            .expect("toggleAttribute"),
        "true,true,false,false,true,true,,false,false"
    );
}

#[test]
fn function_object_properties_are_writable_by_computed_key() {
    // jQuery assigns its statics through `w.extend({...})`, i.e. fn[key] = v:
    // Op::SetIndex must reach a function's props object like reads do.
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "var w = function () {}; \
                 w.extend = function () { var t, n = arguments[0] || {}; for (t in n) this[t] = n[t]; return this; }; \
                 w.extend({ each: function () { return 'ok'; } }); \
                 typeof w.each + ':' + w.each();",
                "fn-set.js"
            )
            .expect("function property set"),
        "function:ok"
    );
}

#[test]
fn for_in_array_indices_read_and_write_elements() {
    // for-in yields string keys ("0"): heap get_index/set_index must treat
    // canonical numeric strings as array indices.
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "var x = ['A', 'B']; var out = []; \
                 for (var k in x) out.push(k + '=' + x[k]); \
                 for (k in x) x[k] = x[k] + '!'; \
                 out.join(',') + '|' + x.join(',');",
                "forin-index.js"
            )
            .expect("for-in index"),
        "0=A,1=B|A!,B!"
    );
}
