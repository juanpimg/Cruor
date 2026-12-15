//! WeakMap/WeakSet surface (ECMA-262 §24.3) for the native VM.

use megi_js::vm::Vm;

#[test]
fn weak_collections_support_object_keys_and_delete() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let k = {}; \
             let wm = new WeakMap([[k, 3]]); \
             let initial = wm.get(k); \
             let present = wm.has(k); \
             wm.set(k, 7); \
             let removed = wm.delete(k); \
             let absent = wm.has(k); \
             let ws = new WeakSet([k]); \
             let wsPresent = ws.has(k); \
             let wsRemoved = ws.delete(k); \
             [initial, present, removed, absent, wm.get(k), wsPresent, wsRemoved, \
              typeof wm.size, typeof ws.size].join(':')",
        )
        .expect("weak collections");
    assert_eq!(
        result.format(&vm.heap),
        "3:true:true:false::true:true:undefined:undefined"
    );
}
