use megi_js::vm::{Value, Vm};

#[test]
fn text_encoder_encodes_utf8_bytes() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const e = new TextEncoder(); const b = e.encode('hé'); b[0] + ',' + b[1] + ',' + b[2];")
        .expect("TextEncoder.encode utf-8");
    assert_eq!(result, Value::Str(vm.heap.intern("104,195,169")));
}

#[test]
fn text_decoder_decodes_utf8_and_utf16be() {
    let mut vm = Vm::new();
    let utf8 = vm
        .eval("new TextDecoder().decode(new Uint8Array([104, 195, 169]));")
        .expect("TextDecoder utf-8");
    assert_eq!(utf8, Value::Str(vm.heap.intern("hé")));
    let utf16 = vm
        .eval("new TextDecoder('utf-16be').decode(new Uint8Array([0, 104, 0, 105]));")
        .expect("TextDecoder utf-16be");
    assert_eq!(utf16, Value::Str(vm.heap.intern("hi")));
}

#[test]
fn text_decoder_decodes_typed_array_view_window() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "const b = new ArrayBuffer(4); const all = new Uint8Array(b); \
             all[1] = 65; all[2] = 66; \
             new TextDecoder().decode(new Uint8Array(b, 1, 2));",
        )
        .expect("TextDecoder typed array window");
    assert_eq!(result, Value::Str(vm.heap.intern("AB")));
}
