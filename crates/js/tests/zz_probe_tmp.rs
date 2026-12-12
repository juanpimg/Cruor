use std::collections::HashMap;
use std::sync::Arc;

use megi_js::JsError;
use megi_js::runtime::{Budget, JsRuntime};

#[test]
fn probe_module_graph() {
    let resolver: HashMap<String, String> =
        HashMap::from([("./a.js".to_string(), "mem://a".to_string())]);
    let sources: HashMap<String, String> = HashMap::from([(
        "mem://a".to_string(),
        "export default 42;\nexport const named = 7;\n".to_string(),
    )]);
    let mut rt = JsRuntime::new().expect("runtime");
    rt.set_module_resolver(Arc::new(move |specifier, _base| {
        Ok(resolver.get(specifier).cloned())
    }));
    rt.set_module_loader(Arc::new(move |url| {
        sources
            .get(url)
            .cloned()
            .ok_or_else(|| JsError::ModuleNotFound(url.to_string()))
    }));
    let outcome = rt
        .eval_module(
            "import def, { named } from './a.js';\nexport const sum = def + named;\n",
            "main",
            "mem://main",
            &Budget::default(),
        )
        .expect("module");
    println!("outcome: {:?}", outcome.exports);
    let cases = [
        ("reg-default", "String(__megi_mods['mem://a']['default'])"),
        ("reg-named", "String(__megi_mods['mem://a']['named'])"),
        ("reg-sum", "String(__megi_mods['mem://main']['sum'])"),
        (
            "desc",
            "var d = Object.getOwnPropertyDescriptor(__megi_mods['mem://a'], 'named'); String(typeof (d && d.get)) + '|' + String(d && d.value)",
        ),
        (
            "get-call",
            "var m = __megi_mods['mem://a']; var d = Object.getOwnPropertyDescriptor(m, 'named'); String(d.get.call(m))",
        ),
        (
            "closure-mini",
            "var __o; try { __o = (function () { const x = 7; let o = {}; Object.defineProperty(o, 'v', { get: function () { return x; } }); return o.v; })(); } catch (e) { __o = 'ERR:' + String(e); } __o",
        ),
    ];
    for (label, src) in cases {
        match rt.eval(src, "probe.js") {
            Ok(v) => println!("{label}: {v}"),
            Err(e) => println!("{label}: ERR {e:?}"),
        }
    }
}
