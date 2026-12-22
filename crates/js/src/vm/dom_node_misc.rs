//! Node helpers split from dom_node_ops for the per-file size cap:
//! character-data values, optional node wrapping and attribute toggling.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId, NodeKind};

use super::Vm;
use super::dom_host_state::{NativeHostState, node_from, prop_by_name, wrap_node};
use super::dom_interfaces::throw_named;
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

/// NamedNodeMap methods of the attributes snapshot (DOM 4.9): they run on
/// the array, not on a node, so they are dispatched before node resolution.
pub(super) fn named_node_map_method(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc_mutex: &Arc<Mutex<Document>>,
    vm: &mut super::Vm,
) -> Option<Value> {
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let heap = &mut vm.heap;
    match id {
        1259 => {
            // DOM 4.9 NamedNodeMap.removeNamedItem(name): the removed Attr.
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let attr_obj = match this_val {
                Value::Obj(obj) => obj,
                _ => return Some(Value::Null),
            };
            let owner = prop_by_name(attr_obj, "__owner", heap).and_then(|v| node_from(v, heap));
            let Some(owner) = owner else {
                return Some(Value::Null);
            };
            let mut doc = lock();
            let value = doc
                .try_node(owner)
                .and_then(|n| n.as_element())
                .and_then(|e| e.get_attribute(&doc, &name));
            let Some(value) = value else {
                drop(doc);
                throw_named(vm, "NotFoundError", "The attribute is not present");
                return Some(Value::Undefined);
            };
            doc.remove_attribute(owner, &name);
            drop(doc);
            let attr = heap.alloc_object(None);
            let name_key = heap.intern("name");
            let name_val = heap.intern(&name);
            heap.set_prop(attr, name_key, Value::Str(name_val));
            let value_key = heap.intern("value");
            let value_val = heap.intern(&value);
            heap.set_prop(attr, value_key, Value::Str(value_val));
            Some(Value::Obj(attr))
        }
        1260 => {
            // DOM 4.9 NamedNodeMap.getNamedItem(name): Attr or null.
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let attr_obj = match this_val {
                Value::Obj(obj) => obj,
                _ => return Some(Value::Null),
            };
            let Some(owner) =
                prop_by_name(attr_obj, "__owner", heap).and_then(|v| node_from(v, heap))
            else {
                return Some(Value::Null);
            };
            let value = {
                let doc = lock();
                doc.try_node(owner)
                    .and_then(|n| n.as_element())
                    .and_then(|e| e.get_attribute(&doc, &name))
            };
            let Some(value) = value else {
                return Some(Value::Null);
            };
            let attr = heap.alloc_object(None);
            let name_key = heap.intern("name");
            let name_val = heap.intern(&name);
            heap.set_prop(attr, name_key, Value::Str(name_val));
            let value_key = heap.intern("value");
            let value_val = heap.intern(&value);
            heap.set_prop(attr, value_key, Value::Str(value_val));
            Some(Value::Obj(attr))
        }
        _ => None,
    }
}

/// Merges adjacent Text children of `nid` (and recursively its subtrees),
/// removing empty Text nodes (DOM 4.4 normalize).
pub(super) fn normalize_subtree(doc: &mut Document, nid: NodeId) {
    let children: Vec<NodeId> = doc.children_ids(nid).collect();
    let mut last_text: Option<NodeId> = None;
    for child in children {
        match doc.try_node(child).map(|n| n.kind.clone()) {
            Some(NodeKind::Text(units)) => {
                if units.is_empty() {
                    let _ = doc.remove_child(nid, child);
                } else if let Some(prev) = last_text {
                    let mut merged = doc.text_content_units(prev);
                    merged.extend_from_slice(&units);
                    let _ = doc.set_text_content_units(prev, &merged);
                    let _ = doc.remove_child(nid, child);
                } else {
                    last_text = Some(child);
                }
            }
            _ => {
                last_text = None;
                normalize_subtree(doc, child);
            }
        }
    }
}
