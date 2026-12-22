//! Insertion/dialog/script-text arms of `call_extended`
//! (insertAdjacentHTML, prepend/append, before/after, lang reflection,
//! HTMLScriptElement text/noModule, dialog methods, isConnected).
//! Split from `extended` for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId};

use super::Vm;
use super::dom_host_state::{NativeHostState, node_from};
use super::dom_interfaces::throw_named;
use super::extended_tree::insertion_roots;
use super::value::{ObjId, Value};

/// `Vm` handle to queue callbacks directly).
fn queue_dialog_event(host_state: &Arc<Mutex<NativeHostState>>, nid: NodeId, ty: &'static str) {
    host_state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pending_dialog_events
        .push((nid, ty));
}

/// Resolves one of the four adjacent positions (case-insensitive, no
/// trimming) to `(parent, reference child)`; beforebegin/afterend need a
/// parent. Shared by insertAdjacentHTML/Text/Element (DOM 4.2.7-4.2.9).
fn adjacent_placement(
    doc: &Document,
    nid: NodeId,
    position: &str,
) -> Option<(NodeId, Option<NodeId>)> {
    match position {
        "afterbegin" => Some((nid, doc.children_ids(nid).next())),
        "beforeend" => Some((nid, None)),
        "beforebegin" => doc
            .try_node(nid)
            .and_then(|n| n.parent)
            .map(|parent| (parent, Some(nid))),
        "afterend" => doc
            .try_node(nid)
            .and_then(|n| n.parent)
            .map(|parent| (parent, doc.try_node(nid).and_then(|n| n.next_sibling))),
        _ => None,
    }
}

/// Validates the insertAdjacent* preconditions (element only, known
/// position, parent for beforebegin/afterend). Returns true when the caller
/// must stop (an exception was raised).
fn adjacent_rejected(
    nid: NodeId,
    args: &[Value],
    doc_mutex: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> bool {
    let position = args
        .first()
        .map_or_else(String::new, |v| v.format(&vm.heap))
        .to_ascii_lowercase();
    let doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let is_element = doc.try_node(nid).is_some_and(|n| n.as_element().is_some());
    if !is_element {
        drop(doc);
        throw_named(
            vm,
            "NoModificationAllowedError",
            "The node is not an element",
        );
        return true;
    }
    if !matches!(
        position.as_str(),
        "beforebegin" | "afterbegin" | "beforeend" | "afterend"
    ) {
        drop(doc);
        throw_named(
            vm,
            "SyntaxError",
            "The position is not a valid adjacent position",
        );
        return true;
    }
    if matches!(position.as_str(), "beforebegin" | "afterend")
        && doc.try_node(nid).and_then(|n| n.parent).is_none()
    {
        drop(doc);
        throw_named(
            vm,
            "NoModificationAllowedError",
            "The element has no parent",
        );
        return true;
    }
    false
}

/// Handles insertion ids 602..=620, 633 and dialog ids 728..=731;
/// `None` means "not mine".
pub(super) fn call_extended_insert(
    id: u16,
    nid: NodeId,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    vm: &mut Vm,
) -> Option<Value> {
    if matches!(id, 602 | 1235 | 1236) && adjacent_rejected(nid, args, doc_mutex, vm) {
        return Some(Value::Undefined);
    }
    if id == 330 {
        return Some(append_child(
            nid, args, node_proto, doc_mutex, host_state, vm,
        ));
    }
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let heap = &mut vm.heap;
    Some(match id {
        602 => {
            // DOM §4.2.8 insertAdjacentHTML(position, text): parse the markup
            // in a detached context element, then move its children to the
            // requested position (the position was validated above).
            let position = args
                .first()
                .map_or_else(String::new, |v| v.format(heap))
                .to_ascii_lowercase();
            let markup = args.get(1).map_or_else(String::new, |v| v.format(heap));
            {
                let mut doc = lock();
                let context = doc.create_element(megi_core::Namespace::Html, "div", Vec::new());
                let _ = megi_html::set_inner_html(&mut doc, context, &markup);
                let children: Vec<NodeId> = doc.children_ids(context).collect();
                if let Some((parent, reference)) = adjacent_placement(&doc, nid, &position) {
                    for child in &children {
                        let _ = doc.insert_node(parent, *child, reference);
                    }
                    super::dom_upgrade::queue_connected(&doc, &children, host_state);
                }
                // The context element was only a parse container.
                doc.discard_subtree(context);
            }
            Value::Undefined
        }
        1235 => {
            // DOM 4.2.9 insertAdjacentText(position, data).
            let position = args
                .first()
                .map_or_else(String::new, |v| v.format(heap))
                .to_ascii_lowercase();
            let text: Vec<u16> = match args.get(1) {
                Some(Value::Str(sid)) => heap.get_units(*sid).to_vec(),
                Some(other) => other.format_units(heap),
                None => Vec::new(),
            };
            let mut doc = lock();
            let text_node = doc.create_text_node_units(&text);
            if let Some((parent, reference)) = adjacent_placement(&doc, nid, &position) {
                let _ = doc.insert_node(parent, text_node, reference);
                super::dom_upgrade::queue_connected(&doc, &[text_node], host_state);
            }
            Value::Undefined
        }
        1236 => {
            // DOM 4.2.7 insertAdjacentElement(position, element): returns the
            // inserted element or null; hierarchy failures propagate.
            let position = args
                .first()
                .map_or_else(String::new, |v| v.format(heap))
                .to_ascii_lowercase();
            let element = args.get(1).copied().unwrap_or(Value::Undefined);
            let Some(child) = node_from(element, heap) else {
                return Some(Value::Null);
            };
            let mut doc = lock();
            if let Some((parent, reference)) = adjacent_placement(&doc, nid, &position) {
                match doc.insert_node(parent, child, reference) {
                    Ok(_inserted) => {
                        super::dom_upgrade::queue_connected(&doc, &[child], host_state);
                        return Some(element);
                    }
                    Err(error) => {
                        drop(doc);
                        throw_named(vm, "HierarchyRequestError", &error.to_string());
                        return Some(Value::Undefined);
                    }
                }
            }
            Value::Null
        }
        603 | 604 => {
            // DOM §4.2.6 ChildNode/ParentNode variadic insertion: strings
            // become text nodes; prepend inserts before the first child.
            let mut doc = lock();
            let reference = if id == 603 {
                doc.children_ids(nid).next()
            } else {
                None
            };
            let mut roots = Vec::new();
            for arg in args {
                let child = match node_from(*arg, heap) {
                    Some(child) => {
                        roots.extend(insertion_roots(&doc, child));
                        child
                    }
                    None => doc.create_text_node(&arg.format(heap)),
                };
                let _ = doc.insert_node(nid, child, reference);
            }
            super::dom_upgrade::queue_connected(&doc, &roots, host_state);
            Value::Undefined
        }
        605 | 606 => {
            // DOM §4.2.6 ChildNode.before/after: insert siblings of this node.
            let mut doc = lock();
            let Some(parent) = doc.try_node(nid).and_then(|n| n.parent) else {
                return Some(Value::Undefined);
            };
            let reference = if id == 605 {
                Some(nid)
            } else {
                doc.try_node(nid).and_then(|n| n.next_sibling)
            };
            let mut roots = Vec::new();
            for arg in args {
                let child = match node_from(*arg, heap) {
                    Some(child) => {
                        roots.extend(insertion_roots(&doc, child));
                        child
                    }
                    None => doc.create_text_node(&arg.format(heap)),
                };
                let _ = doc.insert_node(parent, child, reference);
            }
            super::dom_upgrade::queue_connected(&doc, &roots, host_state);
            Value::Undefined
        }
        608 => {
            // HTMLElement.lang reflects the lang content attribute.
            let guard = lock();
            let value = guard
                .try_node(nid)
                .and_then(|n| n.as_element())
                .and_then(|e| e.get_attribute(&guard, "lang"))
                .unwrap_or_default()
                .to_owned();
            Value::Str(heap.intern(&value))
        }
        609 => {
            let value = args.first().map_or_else(String::new, |v| v.format(heap));
            let mut guard = lock();
            if value.is_empty() {
                guard.remove_attribute(nid, "lang");
            } else {
                let attr = Attribute::new(guard.name_pool_mut(), "lang", &value);
                guard.set_attribute(nid, attr, true);
            }
            Value::Undefined
        }
        617 => {
            // HTMLScriptElement.text: concatenated text child data.
            let text = lock().text_content(nid);
            Value::Str(heap.intern(&text))
        }
        618 => {
            // HTMLScriptElement.text setter replaces the script's children
            // with a single text node (WHATWG HTML §4.12.1).
            let value = args.first().map_or_else(String::new, |v| v.format(heap));
            let _ = lock().set_text_content(nid, &value);
            Value::Undefined
        }
        619 => Value::Bool({
            let guard = lock();
            guard
                .try_node(nid)
                .and_then(|n| n.as_element())
                .is_some_and(|e| e.get_attribute(&guard, "nomodule").is_some())
        }),
        620 => {
            let present = args.first().is_some_and(|v| v.to_bool(heap));
            let mut guard = lock();
            if present {
                let attr = Attribute::new(guard.name_pool_mut(), "nomodule", "");
                guard.set_attribute(nid, attr, true);
            } else {
                guard.remove_attribute(nid, "nomodule");
            }
            Value::Undefined
        }
        633 => Value::Bool(super::dom_upgrade::is_connected(&lock(), nid)),
        728 | 729 => {
            // HTMLDialogElement.show()/showModal() (HTML §4.14.4): reveal by
            // setting `open`; showModal additionally records modal state so
            // the render pipeline paints ::backdrop and top-layer order.
            // Showing an already-open dialog throws InvalidStateError.
            let was_open = {
                let guard = lock();
                guard
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .is_some_and(|e| e.get_attribute(&guard, "open").is_some())
            };
            if was_open {
                return Some(throw_named(
                    vm,
                    "InvalidStateError",
                    "The dialog is already open.",
                ));
            }
            {
                let mut guard = lock();
                let open = Attribute::new(guard.name_pool_mut(), "open", "");
                guard.set_attribute(nid, open, true);
                if id == 729 {
                    let modal = Attribute::new(guard.name_pool_mut(), "data-megi-modal", "");
                    guard.set_attribute(nid, modal, true);
                }
            }
            queue_dialog_event(host_state, nid, "toggle");
            Value::Undefined
        }
        730 => {
            // HTMLDialogElement.close(returnValue): closing a dialog that
            // is not open throws InvalidStateError (§4.14.4).
            let was_open = {
                let guard = lock();
                guard
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .is_some_and(|e| e.get_attribute(&guard, "open").is_some())
            };
            if !was_open {
                return Some(throw_named(
                    vm,
                    "InvalidStateError",
                    "The dialog is not open.",
                ));
            }
            let return_value = args.first().map_or_else(String::new, |v| v.format(heap));
            {
                let mut guard = lock();
                guard.remove_attribute(nid, "open");
                guard.remove_attribute(nid, "data-megi-modal");
                let attr = Attribute::new(
                    guard.name_pool_mut(),
                    "data-megi-return-value",
                    &return_value,
                );
                guard.set_attribute(nid, attr, true);
            }
            queue_dialog_event(host_state, nid, "toggle");
            queue_dialog_event(host_state, nid, "close");
            Value::Undefined
        }
        731 => {
            let guard = lock();
            let value = guard
                .try_node(nid)
                .and_then(|n| n.as_element())
                .and_then(|e| e.get_attribute(&guard, "data-megi-return-value"))
                .unwrap_or_default()
                .to_owned();
            Value::Str(heap.intern(&value))
        }
        _ => return None,
    })
}

/// WHATWG DOM 4.2.3 appendChild: pre-inserts child (a fragment moves its
/// children), upgrades the wrapper prototype and queues connected callbacks;
/// hierarchy failures are thrown instead of silently dropped.
fn append_child(
    nid: NodeId,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    vm: &mut Vm,
) -> Value {
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let heap = &mut vm.heap;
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
        // DocumentFragment inserts its children. Hierarchy failures must
        // reach the caller (a caught exception), never be dropped.
        if let Err(error) = doc.insert_node(nid, cid, None) {
            drop(doc);
            throw_named(vm, "HierarchyRequestError", &error.to_string());
            return Value::Undefined;
        }
        // Upgrading candidates adopt their prototype on insert (§4.13.5).
        let tag = doc
            .try_node(cid)
            .and_then(|node| node.as_element())
            .map(|element| doc.name_str(element.local_name).to_ascii_lowercase());
        if let Some(tag) = tag
            && let Some(proto) = super::dom_interfaces::tag_prototype(heap, node_proto, &tag)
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
