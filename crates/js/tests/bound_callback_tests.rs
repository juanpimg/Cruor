use megi_js::vm::{Value, Vm};

#[test]
fn bound_function_getter_keeps_its_bound_argument() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let table = { tag: 'cmap', length: 42 }; \
             let font = { \
                 _tables: {}, \
                 _getTable: function (e) { \
                     this._tables[e.tag] = e.length; \
                     return this._tables[e.tag]; \
                 }, \
             }; \
             Object.defineProperty(font, 'cmap', { \
                 get: font._getTable.bind(font, table), \
             }); \
             font.cmap;",
        )
        .expect("bound getter argument");
    assert_eq!(result, Value::Int(42));
}

#[test]
fn bound_callback_keeps_receiver_and_bound_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let base = { n: 4 }; \
             let f = function (a, b) { return this.n + a + b; }.bind(base, 5); \
             [7].map(f)[0];",
        )
        .expect("bound callback receiver and arguments");
    assert_eq!(result, Value::Int(16));
}
