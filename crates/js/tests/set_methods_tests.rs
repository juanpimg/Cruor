//! Set deletion, clearing and iteration (ECMA-262 §24.2.3).

use megi_js::vm::Vm;

#[test]
fn set_exposes_delete_clear_size_and_iteration() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "var s = Set([1, 2, 2, 3]);\n\
             var deleted = s.delete(2);\n\
             var values = []; for (var v of s) values.push(v);\n\
             var size = s.size();\n\
             s.clear();\n\
             values.join(',') + '|' + deleted + '|' + s.has(2) + '|' + size + '|' + s.size();",
        )
        .expect("set methods");
    assert_eq!(result.format(&vm.heap), "1,3|true|false|2|0");
}
