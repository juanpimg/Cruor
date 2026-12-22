//! Font-loading hooks for the FontFaceSet surface (CSS Font Loading 4):
//! the provider's declared descriptors and per-family availability, split
//! from dom_browser_apis for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use super::dom_font_parse::font_shorthand_families;
#[cfg(feature = "native-vm")]
use super::dom_font_parse::normalize_family;
use super::Vm;
use super::dom_host_state::NativeHostState;
use super::heap::Heap;
use super::value::Value;

/// VM-local dispatch for the font hooks: a nested native call made while the
/// host is taken (inside an Array.from callback) still answers.
pub(super) fn font_hook(
    id: u16,
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    vm: &mut Vm,
) -> Value {
    match id {
        1254 => declared_fonts(state, &mut vm.heap),
        _ => font_available(args, state, &mut vm.heap),
    }
}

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
                    let pair =
                        heap.alloc_array(vec![Value::Int(*start as i32), Value::Int(*end as i32)]);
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

pub(super) fn check_font(
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    heap: &Heap,
) -> Value {
    let spec = args.first().map_or_else(String::new, |v| v.format(heap));
    let families = font_shorthand_families(&spec);
    // The second argument restricts the check to the given text: a face whose
    // unicode-range does not cover it is dropped, so the fallback answers.
    let text = args.get(1).map_or_else(String::new, |v| v.format(heap));
    #[cfg(feature = "native-vm")]
    let ok = {
        // CSS Font Loading §3.4 `check()`: true when no font in the list is
        // still loading. A family that was never declared with @font-face is
        // not pending (browsers return true for unknown families); a declared
        // family that did not become available is.
        let fp = state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .font
            .clone();
        fp.is_none_or(|p| {
            let declared = (p.declared)();
            families.iter().all(|family| {
                (p.available)(family)
                    || !declared.iter().any(|d| {
                        normalize_family(&d.family).eq_ignore_ascii_case(family)
                            && (text.is_empty()
                                || d.unicode_ranges.is_empty()
                                || text.chars().any(|ch| {
                                    let code = ch as u32;
                                    d.unicode_ranges
                                        .iter()
                                        .any(|(start, end)| code >= *start && code <= *end)
                                }))
                    })
            })
        })
    };
    #[cfg(not(feature = "native-vm"))]
    let ok = {
        let _ = (state, &families);
        false
    };
    Value::Bool(ok)
}

pub(super) fn font_count(state: &Arc<Mutex<NativeHostState>>) -> Value {
    #[cfg(feature = "native-vm")]
    let count = {
        let fp = state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .font
            .clone();
        fp.map_or(0, |p| (p.declared)().len() as i32)
    };
    #[cfg(not(feature = "native-vm"))]
    let count = {
        let _ = state;
        0
    };
    Value::Int(count)
}
