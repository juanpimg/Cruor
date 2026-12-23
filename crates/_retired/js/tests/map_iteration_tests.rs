//! Map iteration and deletion (ECMA-262 §24.1.3).

use megi_js::vm::Vm;

#[test]
fn map_exposes_keys_values_entries_iteration_and_delete() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "var m = Map([['a', 1], ['b', 2]]);\n\
             m.set('c', 3);\n\
             var keys = []; for (var k of m.keys()) keys.push(k);\n\
             var values = []; for (var v of m.values()) values.push(v);\n\
             var entries = []; for (var e of m) entries.push(e[0] + '=' + e[1]);\n\
             keys.join(',') + '|' + values.join(',') + '|' + entries.join(',') + '|' + m.delete('b') + ':' + m.has('b') + ':' + m.size();",
        )
        .expect("map iteration");
    assert_eq!(
        result.format(&vm.heap),
        "a,b,c|1,2,3|a=1,b=2,c=3|true:false:2"
    );
}
