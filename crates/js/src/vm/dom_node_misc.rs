//! Node helpers split from dom_node_ops for the per-file size cap:
//! character-data values, optional node wrapping and attribute toggling.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId, NodeKind};

use super::Vm;
use super::dom_host_state::{NativeHostState, node_from, wrap_node};
use super::heap::Heap;
use super::value::{ObjId, Value};

/// CharacterData (`data`/`nodeValue`) content in WTF-16 units.
pub(super) fn character_data_units(doc: &Document, nid: NodeId) -> Option<Vec<u16>> {
    doc.try_node(nid).and_then(|node| match &node.kind {
        NodeKind::Text(units) => Some(units.clone()),
        NodeKind::Comment(units) => Some(units.clone()),
        NodeKind::ProcessingInstruction { data: d, .. } => Some(d.clone()),
        _ => None,
    })
}

/// `CharacterData.data`/`Node.nodeValue` getter value.
pub(super) fn character_data_value(
    id: u16,
    this_val: Value,
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    let value = node_from(this_val, &vm.heap).and_then(|nid| {
        let doc = doc.lock().unwrap_or_else(PoisonError::into_inner);
        character_data_units(&doc, nid)
    });
    match (id, value) {
        (_, Some(units)) => Value::Str(vm.heap.intern_units(&units)),
        (super::dom_interface_api::ID_NODE_VALUE_GET, None) => Value::Null,
        _ => Value::Str(vm.heap.intern("")),
    }
}

pub(super) fn wrap_opt(id: Option<NodeId>, node_proto: ObjId, heap: &mut Heap) -> Value {
    id.map_or(Value::Null, |nid| wrap_node(nid, node_proto, heap))
}

/// DOM §4.9 `Element.toggleAttribute(name, force?)`: flips presence (or
/// obeys `force`) and returns the final presence, queuing the custom
/// element reaction like the set/remove attribute paths.
pub(super) fn toggle_attribute(
    this_val: Value,
    args: &[Value],
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    vm: &mut Vm,
) -> Value {
    let Some(nid) = node_from(this_val, &vm.heap) else {
        return Value::Undefined;
    };
    let Some(name) = args.first().map(|v| v.format(&vm.heap)) else {
        return Value::Undefined;
    };
    if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c == '>') {
        super::dom_interfaces::throw_named(
            vm,
            "InvalidCharacterError",
            "The attribute name is invalid.",
        );
        return Value::Undefined;
    }
    let force = args.get(1).map(|v| v.to_bool(&vm.heap));
    let mut doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let old = doc
        .try_node(nid)
        .and_then(|n| n.as_element())
        .and_then(|e| e.get_attribute_units(&doc, &name).map(<[u16]>::to_vec));
    let present = old.is_some();
    let target = force.unwrap_or(!present);
    if target && !present {
        let attribute = Attribute::new(doc.name_pool_mut(), &name, "");
        doc.set_attribute(nid, attribute, true);
        super::dom_upgrade::queue_attribute_changed(
            &doc,
            nid,
            &name,
            None,
            Some(&[]),
            &mut vm.heap,
            host_state,
        );
    } else if !target && present {
        doc.remove_attribute(nid, &name);
        super::dom_upgrade::queue_attribute_changed(
            &doc,
            nid,
            &name,
            old.as_deref(),
            None,
            &mut vm.heap,
            host_state,
        );
    }
    Value::Bool(target)
}

/// `ProcessingInstruction.target` getter value (DOM §4.5).
pub(super) fn pi_target(this_val: Value, doc: &Arc<Mutex<Document>>, vm: &mut Vm) -> Value {
    let target = node_from(this_val, &vm.heap).and_then(|nid| {
        let doc = doc.lock().unwrap_or_else(PoisonError::into_inner);
        doc.try_node(nid).and_then(|node| match &node.kind {
            NodeKind::ProcessingInstruction { target, .. } => Some(target.clone()),
            _ => None,
        })
    });
    match target {
        Some(target) => Value::Str(vm.heap.intern(&target)),
        None => Value::Str(vm.heap.intern("")),
    }
}
