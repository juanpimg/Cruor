//! Core DOM node & query operations (`document.getElementById`, `querySelector`,
//! `textContent`, `innerHTML`, `outerHTML`, attributes, children/siblings) for `DomRuntime`.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, Namespace, NodeId, NodeKind};

use super::Vm;
use super::dom_host_state::{
    NativeHostState, install_accessor, node_from, query_selector, wrap_node,
};
use super::dom_interfaces::wrap_node_in;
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

/// Creates the ProcessingInstruction prototype (child of
/// CharacterData) with its `target` getter, and returns it.
pub(super) fn install_pi_proto(heap: &mut Heap, character_data: ObjId) -> ObjId {
    let pi = heap.alloc_object(Some(character_data));
    install_accessor(
        heap,
        pi,
        "target",
        Some(super::dom_interface_api::ID_PI_TARGET_GET),
        None,
    );
    pi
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
fn toggle_attribute(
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

pub(super) fn call_dom(
    id: u16,
    this_val: Value,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    vm: &mut super::Vm,
) -> Value {
    if let Some(value) =
        super::extended::call_extended(id, this_val, args, node_proto, doc_mutex, host_state, vm)
    {
        return value;
    }
    if id == 1225 {
        return toggle_attribute(this_val, args, doc_mutex, host_state, vm);
    }
    let heap = &mut vm.heap;
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    match id {
        300 => {
            let doc = lock();
            doc.body()
                .map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap))
        }
        301 => {
            let doc = lock();
            doc.head()
                .map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap))
        }
        302 | 1219 => {
            let doc = lock();
            doc.document_element()
                .map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap))
        }
        303 => {
            let title = {
                let doc = lock();
                doc.get_elements_by_tag_name("title")
                    .first()
                    .map_or_else(String::new, |&tid| doc.text_content(tid))
            };
            Value::Str(heap.intern(&title))
        }
        304 => {
            let text = args.first().map_or_else(String::new, |v| v.format(heap));
            let mut doc = lock();
            if let Some(&tid) = doc.get_elements_by_tag_name("title").first() {
                let _ = doc.set_text_content(tid, &text);
            } else if let Some(hid) = doc.head() {
                let tid = doc.create_element(Namespace::Html, "title", Vec::new());
                let _ = doc.append_child(hid, tid);
                let _ = doc.set_text_content(tid, &text);
            }
            Value::Undefined
        }
        305 => {
            let needle = args.first().map_or_else(String::new, |v| v.format(heap));
            let doc = lock();
            let found = doc.get_element_by_id(&needle);
            found.map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap))
        }
        306..=309 => query_dom(id, args, node_proto, doc_mutex, heap),
        1220 => {
            let needle = args.first().map_or_else(String::new, |v| v.format(heap));
            let doc = lock();
            let wrapped = doc
                .get_elements_by_name(&needle)
                .into_iter()
                .map(|nid| wrap_node_in(&doc, nid, node_proto, heap))
                .collect();
            Value::Obj(heap.alloc_array(wrapped))
        }
        310 | 311 => {
            let cap = host_state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .max_dom_nodes;
            let tag_is_media = id == 310
                && args.first().is_some_and(|v| {
                    let tag = v.format(heap);
                    tag.eq_ignore_ascii_case("video") || tag.eq_ignore_ascii_case("audio")
                });
            let wrapped = {
                let mut doc = lock();
                if cap.is_some_and(|limit| doc.len() >= limit) {
                    return Value::Null;
                }
                let nid = if id == 310 {
                    let text = args.first().map_or_else(String::new, |v| v.format(heap));
                    doc.create_element(Namespace::Html, &text, Vec::new())
                } else {
                    let units: Vec<u16> = match args.first() {
                        Some(Value::Str(sid)) => heap.get_units(*sid).to_vec(),
                        Some(other) => other.format_units(heap),
                        None => Vec::new(),
                    };
                    doc.create_text_node_units(&units)
                };
                wrap_node_in(&doc, nid, node_proto, heap)
            };
            // Lazy media prelude before scripts read media properties.
            if tag_is_media {
                super::dom_media_api::ensure_media_installed(vm, host_state);
            }
            wrapped
        }
        // Deprecated feature probe kept by Modernizr-style bundles.
        1229 => Value::Bool(true),
        1226 => {
            // HTML 6.3 implementation.createHTMLDocument(title): script only
            // needs a document-like object with title/body, so a detached
            // body element stands in (no browsing context is created).
            let title = args.first().map_or_else(String::new, |v| v.format(heap));
            let body_node = lock().create_element(Namespace::Html, "body", Vec::new());
            let body = {
                let doc = lock();
                wrap_node_in(&doc, body_node, node_proto, heap)
            };
            let obj = heap.alloc_object(None);
            let title_key = heap.intern("title");
            let title_val = heap.intern(&title);
            heap.set_prop(obj, title_key, Value::Str(title_val));
            let body_key = heap.intern("body");
            heap.set_prop(obj, body_key, body);
            Value::Obj(obj)
        }
        _ => call_node(id, this_val, args, node_proto, doc_mutex, host_state, heap),
    }
}

fn query_dom(
    id: u16,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    heap: &mut Heap,
) -> Value {
    let selector = args.first().map_or_else(String::new, |v| v.format(heap));
    let doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let nodes = match id {
        306 => doc.get_elements_by_tag_name(&selector),
        307 => doc.get_elements_by_class_name(&selector),
        _ => query_selector(&doc, &selector),
    };
    if id == 308 {
        return nodes
            .first()
            .copied()
            .map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap));
    }
    let wrapped = nodes
        .into_iter()
        .map(|n| wrap_node_in(&doc, n, node_proto, heap))
        .collect();
    Value::Obj(heap.alloc_array(wrapped))
}

fn call_node(
    id: u16,
    this_val: Value,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Value {
    let Some(nid) = node_from(this_val, heap) else {
        return Value::Undefined;
    };
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    match id {
        471 => {
            // Validity's control_value (script shadow wins; no attribute write).
            let wrapper = match this_val {
                Value::Obj(w) => Some(w),
                _ => None,
            };
            let guard = lock();
            let text = super::dom_validity::current_value(&guard, nid, wrapper, heap);
            Value::Str(heap.intern(&text))
        }
        472 => {
            let value = args.first().map_or_else(String::new, |v| v.format(heap));
            if let Value::Obj(w) = this_val {
                let shadow = heap.intern("__currentValue");
                let stored = heap.intern(&value);
                heap.set_prop(w, shadow, Value::Str(stored));
            }
            Value::Undefined
        }
        312 => Value::Str(heap.intern_units(&lock().text_content_units(nid))),
        313 => {
            let units: Vec<u16> = match args.first() {
                Some(Value::Str(sid)) => heap.get_units(*sid).to_vec(),
                Some(other) => other.format_units(heap),
                None => Vec::new(),
            };
            let _ = lock().set_text_content_units(nid, &units);
            Value::Undefined
        }
        314 => Value::Str(heap.intern_units(&megi_html::serialize_fragment_units(&lock(), nid))),
        315 => {
            let html = args.first().map_or_else(String::new, |v| v.format(heap));
            let mut doc = lock();
            if doc.try_node(nid).and_then(|n| n.as_element()).is_some() {
                let _ = megi_html::set_inner_html(&mut doc, nid, &html);
            } else {
                // WHATWG HTML §4.8.3: fragment innerHTML replaces its children.
                let context = doc.create_element(Namespace::Html, "div", Vec::new());
                let _ = megi_html::set_inner_html(&mut doc, context, &html);
                let parsed: Vec<NodeId> = doc.children_ids(context).collect();
                let old: Vec<NodeId> = doc.children_ids(nid).collect();
                for child in old {
                    doc.remove_subtree(child);
                }
                for child in parsed {
                    let _ = doc.append_child(nid, child);
                }
                doc.remove_subtree(context);
            }
            Value::Undefined
        }
        316 => Value::Str(heap.intern_units(&megi_html::serialize_outer_html_units(&lock(), nid))),
        317 | 319 | 334 | 336 | 1202 | 1204 | 1211 => {
            let attr = match id {
                317 => "id",
                319 => "class",
                334 => "src",
                1202 => "name",
                1204 => "content",
                1211 => "href",
                _ => "type",
            };
            let s = {
                let guard = lock();
                guard
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .and_then(|e| e.get_attribute(&guard, attr))
                    .unwrap_or_default()
            };
            Value::Str(heap.intern(&s))
        }
        318 | 320 | 335 | 337 | 1203 | 1205 | 1212 => {
            let attr = match id {
                318 => "id",
                320 => "class",
                335 => "src",
                1203 => "name",
                1205 => "content",
                1212 => "href",
                _ => "type",
            };
            let val = args.first().map_or_else(String::new, |v| v.format(heap));
            let mut guard = lock();
            let name = guard.name_pool_mut().intern(attr);
            let attribute = Attribute {
                namespace: megi_core::Namespace::None,
                prefix: None,
                local_name: name,
                value: val.encode_utf16().collect(),
            };
            guard.set_attribute(nid, attribute, true);
            Value::Undefined
        }
        321 => {
            // DOM §3.2 nodeName.
            let doc = lock();
            let name = doc.try_node(nid).map_or_else(
                || "#text".to_owned(),
                |node| match &node.kind {
                    NodeKind::Element(element) => doc.name_str(element.local_name).to_uppercase(),
                    NodeKind::Text(_) => "#text".to_owned(),
                    NodeKind::Comment(_) => "#comment".to_owned(),
                    NodeKind::Document => "#document".to_owned(),
                    NodeKind::DocumentFragment => "#document-fragment".to_owned(),
                    NodeKind::Doctype { name, .. } => name.clone(),
                    NodeKind::ProcessingInstruction { target, .. } => target.clone(),
                },
            );
            Value::Str(heap.intern(&name))
        }
        1227 => {
            let doc = lock();
            doc.children_ids(nid)
                .find(|&cid| doc.try_node(cid).and_then(|n| n.as_element()).is_some())
                .map_or(Value::Null, |cid| wrap_node_in(&doc, cid, node_proto, heap))
        }
        1228 => {
            // WHATWG DOM 4.4: bitmask of document position relative to other.
            let Some(other) = args.first().and_then(|v| node_from(*v, heap)) else {
                return Value::Int(1); // disconnected
            };
            let doc = lock();
            Value::Int(i32::from(doc.compare_document_position(nid, other)))
        }
        322 => {
            let doc = lock();
            let children: Vec<Value> = doc
                .children_ids(nid)
                .filter(|&cid| doc.try_node(cid).and_then(|n| n.as_element()).is_some())
                .map(|cid| wrap_node_in(&doc, cid, node_proto, heap))
                .collect();
            Value::Obj(heap.alloc_array(children))
        }
        323..=325 => {
            let doc = lock();
            let rel = doc.try_node(nid).and_then(|n| match id {
                323 => n.parent,
                324 => n.first_child,
                _ => n.next_sibling,
            });
            rel.map_or(Value::Null, |nid| wrap_node_in(&doc, nid, node_proto, heap))
        }
        326 => {
            let Some(attr) = args.first().map(|v| v.format(heap)) else {
                return Value::Null;
            };
            let doc = lock();
            doc.try_node(nid)
                .and_then(|n| n.as_element())
                .and_then(|e| e.get_attribute_units(&doc, &attr))
                .map_or(Value::Null, |units| Value::Str(heap.intern_units(units)))
        }
        327 => {
            if let Some(k) = args.first().map(|v| v.format(heap)) {
                let v_units: Vec<u16> = match args.get(1) {
                    Some(Value::Str(sid)) => heap.get_units(*sid).to_vec(),
                    Some(other) => other.format_units(heap),
                    None => Vec::new(),
                };
                let mut doc = lock();
                let old = doc
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .and_then(|e| e.get_attribute_units(&doc, &k).map(<[u16]>::to_vec));
                let attribute = Attribute::with_units(doc.name_pool_mut(), &k, v_units.clone());
                doc.set_attribute(nid, attribute, true);
                super::dom_upgrade::queue_attribute_changed(
                    &doc,
                    nid,
                    &k,
                    old.as_deref(),
                    Some(&v_units),
                    heap,
                    host_state,
                );
            }
            Value::Undefined
        }
        328 => {
            if let Some(k) = args.first().map(|v| v.format(heap)) {
                let mut doc = lock();
                let old = doc
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .and_then(|e| e.get_attribute_units(&doc, &k).map(<[u16]>::to_vec));
                doc.remove_attribute(nid, &k);
                super::dom_upgrade::queue_attribute_changed(
                    &doc,
                    nid,
                    &k,
                    old.as_deref(),
                    None,
                    heap,
                    host_state,
                );
            }
            Value::Undefined
        }
        329 => Value::Bool(args.first().map(|v| v.format(heap)).is_some_and(|k| {
            let doc = lock();
            doc.try_node(nid)
                .and_then(|n| n.as_element())
                .is_some_and(|e| e.get_attribute(&doc, &k).is_some())
        })),
        330 => {
            let Some(child_val) = args.first().copied() else {
                return Value::Undefined;
            };
            if let Some(cid) = node_from(child_val, heap) {
                let mut doc = lock();
                // Fragment insertions move children: capture roots first.
                let roots: Vec<NodeId> = if matches!(
                    doc.try_node(cid).map(|n| &n.kind),
                    Some(megi_core::NodeKind::DocumentFragment)
                ) {
                    doc.children_ids(cid).collect()
                } else {
                    vec![cid]
                };
                // WHATWG DOM §4.2.3: appendChild pre-inserts before null, so a
                // DocumentFragment inserts its children.
                let _ = doc.insert_node(nid, cid, None);
                // Upgrading candidates adopt their prototype on insert (§4.13.5).
                let tag = doc
                    .try_node(cid)
                    .and_then(|node| node.as_element())
                    .map(|element| doc.name_str(element.local_name).to_ascii_lowercase());
                if let Some(tag) = tag
                    && let Some(proto) =
                        super::dom_interfaces::tag_prototype(heap, node_proto, &tag)
                    && let Value::Obj(wrapper) =
                        super::dom_interfaces::wrap_node_in(&doc, cid, node_proto, heap)
                    && heap.object(wrapper).and_then(|object| object.proto) != Some(proto)
                    && let Some(object) = heap.object_mut(wrapper)
                {
                    object.proto = Some(proto);
                }
                super::dom_upgrade::queue_connected(&doc, &roots, host_state);
                #[cfg(feature = "native-vm")]
                if let Some(el) = doc.try_node(cid).and_then(|n| n.as_element())
                    && doc.name_str(el.local_name).eq_ignore_ascii_case("script")
                    && el.get_attribute(&doc, "nomodule").is_none()
                {
                    let src = el.get_attribute(&doc, "src");
                    let is_module = el
                        .get_attribute(&doc, "type")
                        .is_some_and(|t| t.eq_ignore_ascii_case("module"));
                    let integrity = el.get_attribute(&doc, "integrity");
                    let text = if src.is_none() {
                        doc.text_content(cid)
                    } else {
                        String::new()
                    };
                    drop(doc);
                    host_state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pending_scripts
                        .push(crate::host::PendingScript {
                            node: cid,
                            src,
                            text,
                            is_module,
                            integrity,
                        });
                }
            }
            #[cfg(not(feature = "native-vm"))]
            let _ = host_state;
            child_val
        }
        331 => {
            let Some(child_val) = args.first().copied() else {
                return Value::Null;
            };
            if let Some(cid) = node_from(child_val, heap) {
                let mut doc = lock();
                super::dom_upgrade::queue_disconnected(&doc, &[cid], host_state);
                let _ = doc.remove_child(nid, cid);
            }
            child_val
        }
        _ => Value::Undefined,
    }
}
