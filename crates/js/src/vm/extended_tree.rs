//! Tree-mutation and scoped-query arms of `call_extended` (insertBefore,
//! replaceChild, cloneNode, contains, matches/closest, scoped queries)
//! plus the selector-matching helpers they use. Split from `extended`
//! for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Document, NodeId};

use super::Vm;
use super::dom_host_state::{NativeHostState, node_from, prop_by_name, wrap_node};
use super::dom_interfaces::throw_named;
use super::dom_interfaces::wrap_node_in;
use super::dom_node_misc::wrap_opt;
use super::heap::Heap;
use super::value::{ObjId, Value};

/// Full selector match used by `matches`/`closest`/`querySelector`.
/// Delegates to the `megi-css` selector engine when available (the native-vm
/// build), which handles compound selectors (`.a.b`, `div.item`), combinators
/// and pseudo-classes; without the dependency it falls back to the simple
/// tag/`#id`/`.class` matcher below.
pub(super) fn selector_matches(doc: &Document, node: NodeId, selector: &str) -> bool {
    #[cfg(feature = "native-vm")]
    {
        megi_css::query::matches(doc, node, selector)
    }
    #[cfg(not(feature = "native-vm"))]
    {
        let _ = (doc, node);
        simple_matches(doc, node, selector)
    }
}

/// Selector match for `matches`/`closest`/`querySelector` (element scope).
pub(super) fn node_matches(doc: &Document, node: NodeId, selector: &str) -> bool {
    let selector = selector.trim();
    // CSS Scoping §3.4: `::slotted(<compound>)` matches a slotable assigned to
    // a slot. An optional compound before it constrains that slot
    // (`.named::slotted(span)`).
    if let Some(open) = selector.find("::slotted(") {
        if !selector.ends_with(')') {
            return false;
        }
        let slot_selector = selector[..open].trim();
        let inner = &selector[open + "::slotted(".len()..selector.len() - 1];
        let Some(slot) = doc.assigned_slot(node) else {
            return false;
        };
        return (slot_selector.is_empty() || selector_matches(doc, slot, slot_selector))
            && selector_matches(doc, node, inner.trim());
    }
    selector_matches(doc, node, selector)
}

/// Matches a single tag, `#id` or `.class` compound. Fallback for builds
/// without the `megi-css` selector engine.
#[cfg(not(feature = "native-vm"))]
fn simple_matches(doc: &Document, node: NodeId, selector: &str) -> bool {
    let Some(element) = doc.try_node(node).and_then(|n| n.as_element()) else {
        return false;
    };
    if let Some(id) = selector.strip_prefix('#') {
        element.get_attribute("id").as_deref() == Some(id)
    } else if let Some(class) = selector.strip_prefix('.') {
        element
            .get_attribute("class")
            .is_some_and(|value| value.split_whitespace().any(|token| token == class))
    } else if let Some(inner) = selector
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        // CSS Selectors §6.3: `[attr]` and `[attr=value]`.
        match inner.split_once('=') {
            Some((name, value)) => {
                let name = name.trim();
                let value = value.trim().trim_matches('"').trim_matches('\'');
                element.get_attribute(name).as_deref() == Some(value)
            }
            None => element.get_attribute(inner.trim()).is_some(),
        }
    } else {
        doc.name_str(element.local_name)
            .eq_ignore_ascii_case(selector)
    }
}

/// The node ids an insertion of `cid` actually moves: a fragment's children,
/// otherwise the node itself.
pub(super) fn insertion_roots(doc: &Document, cid: NodeId) -> Vec<NodeId> {
    if matches!(
        doc.try_node(cid).map(|n| &n.kind),
        Some(megi_core::NodeKind::DocumentFragment)
    ) {
        doc.children_ids(cid).collect()
    } else {
        vec![cid]
    }
}

/// Handles tree/query ids 338..=349; `None` means "not mine".
#[allow(clippy::too_many_arguments)]
/// WHATWG DOM 4.2.6 cloneNode: clones the node (optionally deep) honouring
/// the embedder's DOM node budget, so a clone loop cannot double the arena.
pub(super) fn clone_node_checked(
    nid: NodeId,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    vm: &mut Vm,
) -> Value {
    let deep = args.first().is_some_and(|v| v.to_bool(&vm.heap));
    let cap = host_state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .max_dom_nodes;
    {
        let doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
        let added = if deep {
            doc.descendants(nid).count()
        } else {
            1
        };
        if cap.is_some_and(|limit| doc.len() + added > limit) {
            drop(doc);
            throw_named(vm, "Error", "DOM node budget exceeded: cloneNode");
            return Value::Undefined;
        }
    }
    let clone = {
        let mut doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
        doc.clone_node(nid, deep)
    };
    match clone {
        Some(clone) => {
            let doc = doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
            wrap_node_in(&doc, clone, node_proto, &mut vm.heap)
        }
        None => Value::Null,
    }
}

pub(super) fn call_extended_tree(
    id: u16,
    nid: NodeId,
    args: &[Value],
    node_proto: ObjId,
    doc_mutex: &Arc<Mutex<Document>>,
    host_state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Option<Value> {
    let lock = || doc_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    Some(match id {
        338 => {
            // WHATWG DOM §4.2.3: insertBefore(node, child) returns the inserted node.
            let Some(new_node) = args.first().and_then(|v| node_from(*v, heap)) else {
                return Some(Value::Undefined);
            };
            let reference = args.get(1).and_then(|v| node_from(*v, heap));
            let roots = insertion_roots(&lock(), new_node);
            // insert_node is fragment-aware (a DocumentFragment moves its
            // children in order); insert_before_child would link the fragment
            // itself and lose them.
            let inserted = lock()
                .insert_node(nid, new_node, reference)
                .ok()
                .and_then(|moved| moved.first().copied())
                .unwrap_or(new_node);
            super::dom_upgrade::queue_connected(&lock(), &roots, host_state);
            // Script insertion steps (HTML §4.12.1) apply to insertBefore too.
            #[cfg(feature = "native-vm")]
            {
                let pending = {
                    let doc = lock();
                    doc.try_node(inserted)
                        .and_then(|n| n.as_element())
                        .filter(|el| {
                            doc.name_str(el.local_name).eq_ignore_ascii_case("script")
                                && el.get_attribute(&doc, "nomodule").is_none()
                        })
                        .map(|el| {
                            let src = el.get_attribute(&doc, "src");
                            let text = if src.is_none() {
                                doc.text_content(inserted)
                            } else {
                                String::new()
                            };
                            crate::host::PendingScript {
                                node: inserted,
                                src,
                                text,
                                is_module: el
                                    .get_attribute(&doc, "type")
                                    .is_some_and(|t| t.eq_ignore_ascii_case("module")),
                                integrity: el.get_attribute(&doc, "integrity"),
                            }
                        })
                };
                if let Some(script) = pending {
                    host_state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pending_scripts
                        .push(script);
                }
            }
            wrap_node(inserted, node_proto, heap)
        }
        339 => {
            // WHATWG DOM §4.2.3: replaceChild(node, child) returns the removed child.
            let Some(new_node) = args.first().and_then(|v| node_from(*v, heap)) else {
                return Some(Value::Undefined);
            };
            let Some(old_node) = args.get(1).and_then(|v| node_from(*v, heap)) else {
                return Some(Value::Undefined);
            };
            let roots = insertion_roots(&lock(), new_node);
            {
                let doc = lock();
                super::dom_upgrade::queue_disconnected(&doc, &[old_node], host_state);
            }
            let removed = lock().replace_node(nid, new_node, old_node).ok();
            super::dom_upgrade::queue_connected(&lock(), &roots, host_state);
            wrap_opt(removed, node_proto, heap)
        }
        341 => {
            let Some(other) = args.first().and_then(|v| node_from(*v, heap)) else {
                return Some(Value::Bool(false));
            };
            Value::Bool(is_inclusive_ancestor(&lock(), nid, other))
        }
        342 => Value::Bool(lock().children(nid).next().is_some()),
        343 => {
            // WHATWG DOM §4.4.6: ChildNode.remove() detaches the node.
            let mut doc = lock();
            super::dom_upgrade::queue_disconnected(&doc, &[nid], host_state);
            doc.detach(nid);
            Value::Undefined
        }
        344 => {
            // DOM 4.4 getRootNode(options): stop at a shadow root unless
            // composed, in which case the walk crosses to its host.
            let composed = match args.first().copied() {
                Some(Value::Obj(opts)) => {
                    prop_by_name(opts, "composed", heap).is_some_and(|v| v.to_bool(heap))
                }
                _ => false,
            };
            let doc = lock();
            let mut root = nid;
            loop {
                if let Some(parent) = doc.try_node(root).and_then(|n| n.parent) {
                    root = parent;
                } else if composed && let Some(host) = doc.shadow_host(root) {
                    root = host;
                } else {
                    break;
                }
            }
            wrap_node_in(&doc, root, node_proto, heap)
        }
        345 => {
            let selector = args.first().map_or_else(String::new, |v| v.format(heap));
            let doc = lock();
            Value::Bool(node_matches(&doc, nid, &selector))
        }
        346 => {
            let selector = args.first().map_or_else(String::new, |v| v.format(heap));
            let doc = lock();
            let mut current = Some(nid);
            let mut found = None;
            while let Some(candidate) = current {
                if node_matches(&doc, candidate, &selector) {
                    found = Some(candidate);
                    break;
                }
                // `closest` stops at the tree root: it never crosses to a host.
                current = doc.try_node(candidate).and_then(|n| n.parent);
            }
            found.map_or(Value::Null, |node| {
                wrap_node_in(&doc, node, node_proto, heap)
            })
        }
        347 | 348 => {
            let selector = args.first().map_or_else(String::new, |v| v.format(heap));
            let doc = lock();
            // Scope the query to the node's own tree: a shadow root is not
            // reachable from the document root, so a document-wide query misses it.
            let nodes: Vec<NodeId> = doc
                .descendants(nid)
                .filter(|&candidate| node_matches(&doc, candidate, &selector))
                .collect();
            if id == 347 {
                return Some(nodes.first().copied().map_or(Value::Null, |node| {
                    wrap_node_in(&doc, node, node_proto, heap)
                }));
            }
            let wrapped = nodes
                .into_iter()
                .map(|node| wrap_node_in(&doc, node, node_proto, heap))
                .collect();
            Value::Obj(heap.alloc_array(wrapped))
        }
        _ => return None,
    })
}

/// True when `descendant` is `ancestor` or one of its descendants.
pub(super) fn is_inclusive_ancestor(doc: &Document, ancestor: NodeId, descendant: NodeId) -> bool {
    let mut current = Some(descendant);
    while let Some(candidate) = current {
        if candidate == ancestor {
            return true;
        }
        current = doc.try_node(candidate).and_then(|n| n.parent);
    }
    false
}
