//! Minified ES namespace imports (`import*as ns from"spec"`), as emitted by
//! GitHub's rspack bundles (#2242).

use megi_js::runtime::JsRuntime;
use std::sync::{Arc, Mutex};

fn runtime_with_modules() -> (
    JsRuntime,
    Arc<Mutex<std::collections::HashMap<String, String>>>,
) {
    let mut rt = JsRuntime::new().expect("runtime");
    let modules: Arc<Mutex<std::collections::HashMap<String, String>>> = Arc::new(Mutex::new(
        [
            (
                "file:///react.js".to_owned(),
                "export const version='19';".to_owned(),
            ),
            (
                "file:///dep.js".to_owned(),
                "export const version='19';".to_owned(),
            ),
        ]
        .into_iter()
        .collect(),
    ));
    let _m_unused = Arc::clone(&modules);
    rt.set_module_resolver(Arc::new(move |spec, _base| {
        Ok(match spec {
            "react" => Some("file:///react.js".to_owned()),
            "./dep.js" => Some("file:///dep.js".to_owned()),
            _ => None,
        })
    }));
    let m = Arc::clone(&modules);
    rt.set_module_loader(Arc::new(move |url| {
        m.lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| megi_js::JsError::ModuleNotFound(url.to_owned()))
    }));
    (rt, modules)
}

#[test]
fn imported_binding_is_shadowed_by_function_parameters() {
    let (mut rt, _m) = runtime_with_modules();
    let source = "import { version as t } from './dep.js';\n\
                  const obj = { m(t) { return t + 1; } };\n\
                  function f(t) { return t * 2; }\n\
                  const arrow = (t) => t + 1;\n\
                  globalThis.__shadow = obj.m(41) + ':' + f(3) + ':' + arrow(9) + ':' + t;";
    rt.eval_module(
        source,
        "shadow.js",
        "file:///shadow.js",
        &Default::default(),
    )
    .expect("module with shadowed imports");
    assert_eq!(
        rt.eval("globalThis.__shadow", "check.js")
            .expect("read __shadow"),
        "42:6:10:19"
    );
}

#[test]
fn minified_namespace_import_parses_specifier() {
    let (mut rt, _m) = runtime_with_modules();
    // No space after `import`, no space before `from`, no space before the quote.
    let source = "import*as React from\"react\"; globalThis.__v = React.version;";
    let result = rt.eval_module(source, "app.js", "file:///app.js", &Default::default());
    if let Err(ref e) = result {
        eprintln!("ERR: {}", e);
    }
    assert!(
        result.is_ok(),
        "minified namespace import failed: {:?}",
        result.err()
    );
    let v = rt.eval("globalThis.__v", "check.js").expect("read __v");
    assert_eq!(v, "19");
}

#[test]
fn self_namespace_import_is_live_while_evaluating() {
    let mut rt = JsRuntime::new().expect("runtime");
    let source = "export const marker = 7;\n\
                  let keys = [];\n\
                  for (const k in self) keys.push(k);\n\
                  globalThis.__self_marker = self.marker;\n\
                  export const seen = keys.join(',');\n\
                  import*as self from './self.js';\n";
    rt.set_module_resolver(Arc::new(move |spec, _base| {
        Ok((spec == "./self.js").then(|| "file:///self.js".to_owned()))
    }));
    rt.set_module_loader(Arc::new(move |url| {
        if url == "file:///self.js" {
            Ok(source.to_owned())
        } else {
            Err(megi_js::JsError::ModuleNotFound(url.to_owned()))
        }
    }));
    let outcome = rt
        .eval_module(source, "self.js", "file:///self.js", &Default::default())
        .expect("self-import must not be rejected as a cycle");
    assert!(
        outcome
            .exports
            .iter()
            .any(|(name, value)| name == "seen" && value == "marker,seen"),
        "{:?}",
        outcome.exports
    );
    assert_eq!(
        rt.eval("globalThis.__self_marker", "check.js")
            .expect("read marker"),
        "7"
    );
}
