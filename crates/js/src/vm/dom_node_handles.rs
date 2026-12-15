//! Per-realm DOM node wrapper handles (`__megiNodeWrappers` identity registry).

use megi_core::NodeId;

use super::dom_host_state::prop_by_name;
use super::heap::Heap;
use super::value::{ObjId, Value};

pub(super) fn wrap_node(id: NodeId, node_proto: ObjId, heap: &mut Heap) -> Value {
    wrap_node_with_proto(id, node_proto, node_proto, heap)
}

/// Like [`wrap_node`], but a fresh wrapper gets `proto` (the most specific DOM
/// interface); the per-node identity registry still lives on `node_proto`.
pub(super) fn wrap_node_with_proto(
    id: NodeId,
    proto: ObjId,
    node_proto: ObjId,
    heap: &mut Heap,
) -> Value {
    // WHATWG DOM §4.5: a node has exactly one wrapper object per realm, so
    // `document.querySelector('p') === paragraph` holds. The registry lives on
    // the node prototype (a heap object) to keep `wrap_node` free of host locks.
    let registry_key = heap.intern("__megiNodeWrappers");
    let registry = match heap.get_prop(node_proto, registry_key) {
        Some((Value::Obj(registry), _)) => Some(registry),
        _ => None,
    };
    // NodeId carries its slot generation, so a reused slot is a new key.
    let id_key = heap.intern(&id.get().to_string());
    if let Some(registry) = registry
        && let Some((Value::Obj(wrapper), _)) = heap.get_prop(registry, id_key)
    {
        return Value::Obj(wrapper);
    }
    let obj = heap.alloc_object(Some(proto));
    let key = heap.intern("__node");
    heap.set_prop(obj, key, Value::from_f64(f64::from(id.get())));
    let registry = match registry {
        Some(registry) => registry,
        None => {
            let registry = heap.alloc_object(None);
            heap.set_prop(node_proto, registry_key, Value::Obj(registry));
            registry
        }
    };
    heap.set_prop(registry, id_key, Value::Obj(obj));
    Value::Obj(obj)
}

pub(super) fn node_from(value: Value, heap: &Heap) -> Option<NodeId> {
    let Value::Obj(obj) = value else {
        return None;
    };
    let key = prop_by_name(obj, "__node", heap)?;
    // The packed handle carries a 12-bit generation above bit 20, so it can
    // exceed i32::MAX; round-trip through f64 (which represents every u32
    // exactly) instead of the lossy ToInt32 conversion.
    let raw = key.to_f64(heap);
    if !raw.is_finite() || raw < 0.0 || raw > f64::from(u32::MAX) {
        return None;
    }
    NodeId::from_raw(raw as u32)
}
