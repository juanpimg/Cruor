use megi_js::vm::{Value, Vm};

#[test]
fn data_view_reads_and_writes_integers_big_endian() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let b = new ArrayBuffer(8); let d = new DataView(b); \
             d.setUint16(0, 0x1234); d.getUint16(0).toString(16);",
        )
        .expect("DataView big-endian uint16");
    assert_eq!(result, Value::Str(vm.heap.intern("1234")));
}

#[test]
fn data_view_honours_little_endian_argument() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let b = new ArrayBuffer(8); let d = new DataView(b); \
             d.setUint16(0, 0x1234, true); d.getUint8(0) + ':' + d.getUint8(1);",
        )
        .expect("DataView little-endian bytes");
    assert_eq!(result, Value::Str(vm.heap.intern("52:18")));
}

#[test]
fn data_view_supports_float_and_offsets() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let b = new ArrayBuffer(16); let d = new DataView(b, 4, 8); \
             d.setFloat64(0, 1.5, true); d.byteLength + ':' + d.getFloat64(0, true);",
        )
        .expect("DataView float64 and view offset");
    assert_eq!(result, Value::Str(vm.heap.intern("8:1.5")));
}

#[test]
fn data_view_prototype_exposes_own_get_and_set_methods() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let names = Object.getOwnPropertyNames(DataView.prototype); \
             let methods = 0; \
             for (let i = 0; i < names.length; i++) { \
                 let n = names[i]; \
                 if (n.slice(0, 3) === 'get' || n.slice(0, 3) === 'set') methods++; \
             } \
             let b = new ArrayBuffer(4); let d = new DataView(b); \
             let get = DataView.prototype.getUint16; \
             d.setUint16(0, 0x1234); \
             methods + ':' + typeof get + ':' + get.call(d, 0).toString(16);",
        )
        .expect("DataView.prototype own methods");
    assert_eq!(result, Value::Str(vm.heap.intern("16:function:1234")));
}

#[test]
fn data_view_instances_inherit_from_their_prototype() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let d = new DataView(new ArrayBuffer(4)); \
             (Object.getPrototypeOf(d) === DataView.prototype) + ':' + \
             (d instanceof DataView);",
        )
        .expect("DataView prototype chain");
    assert_eq!(result, Value::Str(vm.heap.intern("true:true")));
}
