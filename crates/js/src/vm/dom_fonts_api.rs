//! Font-loading hooks for the FontFaceSet surface (CSS Font Loading 4):
//! the provider's declared descriptors and per-family availability, split
//! from dom_browser_apis for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use super::dom_host_state::NativeHostState;
use super::heap::Heap;
use super::value::Value;

pub(super) fn declared_fonts(state: &Arc<Mutex<NativeHostState>>, heap: &mut Heap) -> Value {

            // FontFaceSet declared faces: the provider's descriptors in
            // document order, as plain JS objects (CSS Font Loading 4).
            let declared = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .font
                .clone()
                .map_or_else(Vec::new, |provider| (provider.declared)());
            let entries: Vec<Value> = declared
                .iter()
                .map(|descriptor| {
                    let obj = heap.alloc_object(None);
                    for (name, text) in [
                        ("family", descriptor.family.clone()),
                        ("source", descriptor.source.clone()),
                        ("weight", descriptor.weight.clone()),
                        ("style", descriptor.style.clone()),
                    ] {
                        let key = heap.intern(name);
                        let value = heap.intern(&text);
                        heap.set_prop(obj, key, Value::Str(value));
                    }
                    let ranges: Vec<Value> = descriptor
                        .unicode_ranges
                        .iter()
                        .map(|(start, end)| {
                            let pair = heap.alloc_array(vec![
                                Value::Int(*start as i32),
                                Value::Int(*end as i32),
                            ]);
                            Value::Obj(pair)
                        })
                        .collect();
                    let range_key = heap.intern("unicode_ranges");
                    let range_array = heap.alloc_array(ranges);
                    heap.set_prop(obj, range_key, Value::Obj(range_array));
                    Value::Obj(obj)
                })
                .collect();
            Value::Obj(heap.alloc_array(entries))
}

pub(super) fn font_available(
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Value {

            // Whether the engine can actually provide a family.
            let family = args.first().map_or_else(String::new, |v| v.format(heap));
            let provider = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .font
                .clone();
            Value::Bool(provider.is_some_and(|provider| (provider.available)(&family)))
        }
        441 => font_count(state),
        // CSS Font Loading §3.4: this engine loads fonts synchronously on the
        // pipeline stage, so an empty (or fully resolved) set is never pending
        // — `status` is "loaded" from construction, as is `fonts.ready`.
        444 => Value::Str(heap.intern("loaded")),
        445 => {
            let empty = heap.alloc_array(Vec::new());
            fulfilled(Value::Obj(empty), heap)
}
