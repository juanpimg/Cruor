//! Interface constructor creation (split from `dom_interfaces` for the
//! per-file size cap).

use super::heap::{FuncBody, Heap, JsFunction};
use super::value::{ObjId, Value};

/// Creates one interface constructor (`Element`, `ShadowRoot`, …).
pub(super) fn install_interface(
    heap: &mut Heap,
    global_obj: ObjId,
    name: &str,
    proto: ObjId,
    ctor: Option<(u16, Option<&str>)>,
) {
    let body = super::dom_event_ctor::interface_body(heap, ctor);
    let name_id = heap.intern(name);
    // Pass-through constructors must receive caller arguments in their frame
    // registers (the frame copier only copies up to `params.len()`), so they
    // declare two placeholder params; the precompiled body forwards them.
    let params = match ctor {
        Some((_, None)) => vec![
            heap.intern("__megi_ctor_arg0"),
            heap.intern("__megi_ctor_arg1"),
        ],
        _ => Vec::new(),
    };
    let func_id = heap.alloc_function(JsFunction {
        name: Some(name_id),
        params,
        body: FuncBody::Compiled(body, None),
        captured_env: None,
        prototype: Some(proto),
        bound_this: None,
        bound_args: Vec::new(),
        super_ctor: None,
        super_native: None,
        props: None,
    });
    heap.set_prop(global_obj, name_id, Value::Func(func_id));
    let ctor_key = heap.intern("constructor");
    heap.set_prop(proto, ctor_key, Value::Func(func_id));
    // WebIDL interface constructors: `prototype` is non-writable/non-configurable.
    heap.mark_sealed_prototype(func_id);
}
