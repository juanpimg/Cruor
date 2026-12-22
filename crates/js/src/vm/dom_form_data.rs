//! `FormData` construction and multipart serialization for `DomRuntime`.
//! Split from `dom_net_canvas` for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::Document;

use super::dom_host_state::{node_from, prop_by_name};
use super::heap::Heap;
use super::value::{ObjId, Value};

/// Reads a FormData object's entries as (name, value) string pairs.
fn form_data_entries(obj: ObjId, heap: &Heap) -> Vec<(String, String)> {
    let Some(Value::Obj(entries)) = prop_by_name(obj, "__entries", heap) else {
        return Vec::new();
    };
    let Some(rows) = heap.array_elements(entries) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in rows {
        if let Value::Obj(row_obj) = row
            && let Some(parts) = heap.array_elements(*row_obj)
            && parts.len() >= 2
        {
            out.push((parts[0].format(heap), parts[1].format(heap)));
        }
    }
    out
}

fn store_form_data_entries(obj: ObjId, heap: &mut Heap, entries: &[(String, String)]) {
    let mut rows = Vec::with_capacity(entries.len());
    for (name, value) in entries {
        let name_id = heap.intern(name);
        let value_id = heap.intern(value);
        let row = heap.alloc_array(vec![Value::Str(name_id), Value::Str(value_id)]);
        rows.push(Value::Obj(row));
    }
    let array = heap.alloc_array(rows);
    let key = heap.intern("__entries");
    heap.set_prop(obj, key, Value::Obj(array));
}

/// Serializes entries as multipart/form-data with the historical boundary.
#[cfg_attr(not(feature = "native-vm"), allow(dead_code))]
pub(super) fn serialize_form_data(obj: ObjId, heap: &Heap) -> Vec<u8> {
    const BOUNDARY: &str = "----megiFormBoundary7f3e9a2c";
    let mut out = String::new();
    for (name, value) in form_data_entries(obj, heap) {
        out.push_str(&format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        ));
    }
    out.push_str(&format!("--{BOUNDARY}--\r\n"));
    out.into_bytes()
}

/// Ancestor chain of `nid` (parent links, cycle-guarded).
fn ancestors(doc: &Document, nid: megi_core::NodeId) -> Vec<megi_core::NodeId> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut cur = doc.try_node(nid).and_then(|n| n.parent);
    while let Some(parent) = cur {
        if !seen.insert(parent) {
            break;
        }
        out.push(parent);
        cur = doc.try_node(parent).and_then(|n| n.parent);
    }
    out
}

fn local_name(doc: &Document, nid: megi_core::NodeId) -> String {
    doc.try_node(nid)
        .and_then(|n| n.as_element())
        .map_or_else(String::new, |el| {
            doc.name_str(el.local_name).to_ascii_lowercase()
        })
}

/// Disabled-fieldset barring (HTML successful controls): a control under a
/// disabled <fieldset> is barred unless it lives in that fieldset's first
/// <legend> child. Controls under a <datalist> are likewise barred.
fn is_barred(doc: &Document, nid: megi_core::NodeId) -> bool {
    let chain = ancestors(doc, nid);
    for &anc in &chain {
        let tag = local_name(doc, anc);
        if tag == "datalist" {
            return true;
        }
        if tag != "fieldset" {
            continue;
        }
        let Some(fieldset) = doc.try_node(anc).and_then(|n| n.as_element()) else {
            continue;
        };
        if fieldset.get_attribute(doc, "disabled").is_none() {
            continue;
        }
        // First legend element child of this fieldset.
        let first_legend = doc.descendants(anc).find(|&child| {
            doc.try_node(child).and_then(|n| n.parent) == Some(anc)
                && local_name(doc, child) == "legend"
        });
        let in_first_legend =
            first_legend.is_some_and(|legend| chain.contains(&legend) || legend == nid);
        if !in_first_legend {
            return true;
        }
    }
    false
}

pub(super) fn create_form_data(
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    vm: &mut super::Vm,
) -> Value {
    let heap = &mut vm.heap;
    let obj = heap.alloc_object(None);
    let marker = heap.intern("__megiFormData");
    heap.set_prop(obj, marker, Value::Bool(true));
    for (name, id) in [
        ("append", 627_u16),
        ("set", 628),
        ("get", 629),
        ("getAll", 630),
        ("has", 631),
        ("delete", 632),
        ("entries", 1091),
        ("keys", 1092),
        ("values", 1093),
        ("forEach", 1094),
    ] {
        let key = heap.intern(name);
        heap.set_prop(obj, key, Value::NativeFunc(id));
    }
    // The iterator protocol reads the internal symbol key.
    let iter_key = heap.intern("__megiIterator");
    heap.set_prop(obj, iter_key, Value::NativeFunc(1091));
    let mut entries: Vec<(String, String)> = Vec::new();
    if let Some(first) = args.first().copied() {
        let Some(form) = node_from(first, heap) else {
            super::dom_interfaces::throw_named(
                vm,
                "TypeError",
                "Failed to construct 'FormData': parameter 1 is not of type 'HTMLFormElement'.",
            );
            return Value::Undefined;
        };
        let submitter = args.get(1).and_then(|v| node_from(*v, heap));
        let node_proto = vm
            .dom_state
            .as_ref()
            .map(|(st, _)| st.lock().unwrap_or_else(PoisonError::into_inner).node_proto);
        let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
        let is_form = guard
            .try_node(form)
            .and_then(|n| n.as_element())
            .is_some_and(|el| {
                el.namespace == megi_core::Namespace::Html
                    && guard.name_str(el.local_name).eq_ignore_ascii_case("form")
            });
        if !is_form {
            drop(guard);
            super::dom_interfaces::throw_named(
                vm,
                "TypeError",
                "Failed to construct 'FormData': parameter 1 is not of type 'HTMLFormElement'.",
            );
            return Value::Undefined;
        }
        for nid in guard.descendants(form) {
            let Some(el) = guard.try_node(nid).and_then(|n| n.as_element()) else {
                continue;
            };
            let tag = guard.name_str(el.local_name).to_ascii_lowercase();
            let is_submitter = Some(nid) == submitter;
            if is_submitter && matches!(tag.as_str(), "button" | "input") {
                if let Some(name) = el.get_attribute(&guard, "name").filter(|n| !n.is_empty()) {
                    entries.push((
                        name.to_owned(),
                        el.get_attribute(&guard, "value").unwrap_or_default(),
                    ));
                }
                continue;
            }
            if !matches!(tag.as_str(), "input" | "textarea" | "select") {
                continue;
            }
            let Some(name) = el.get_attribute(&guard, "name").filter(|n| !n.is_empty()) else {
                continue;
            };
            let name = name.to_owned();
            if el.get_attribute(&guard, "disabled").is_some() || is_barred(&guard, nid) {
                continue;
            }
            // Script-set current value/checkedness (wrapper shadows) win
            // over markup defaults during extraction.
            let wrapped_obj =
                node_proto.and_then(|proto| {
                    match super::dom_interfaces::wrap_node_in(&guard, nid, proto, heap) {
                        Value::Obj(obj) => Some(obj),
                        _ => None,
                    }
                });
            let current_value = wrapped_obj
                .and_then(|obj| prop_by_name(obj, "__currentValue", heap))
                .map(|v| v.format(heap));
            let current_checked = wrapped_obj
                .and_then(|obj| {
                    prop_by_name(obj, "__checked", heap)
                        .or_else(|| prop_by_name(obj, "checked", heap))
                })
                .map(|v| v.to_bool(heap));
            match tag.as_str() {
                "textarea" => entries.push((
                    name,
                    current_value.unwrap_or_else(|| guard.text_content(nid)),
                )),
                "select" if current_value.is_some() => {
                    entries.push((name, current_value.unwrap()));
                }
                "select" => {
                    let multiple = el.get_attribute(&guard, "multiple").is_some();
                    let options: Vec<(String, bool)> = guard
                        .descendants(nid)
                        .filter(|&child| local_name(&guard, child) == "option")
                        .map(|child| {
                            let opt = guard.try_node(child).and_then(|n| n.as_element());
                            let value = opt
                                .and_then(|o| o.get_attribute(&guard, "value"))
                                .unwrap_or_else(|| guard.text_content(child));
                            let selected =
                                opt.is_some_and(|o| o.get_attribute(&guard, "selected").is_some());
                            (value, selected)
                        })
                        .collect();
                    if multiple {
                        for (value, _) in options.into_iter().filter(|(_, s)| *s) {
                            entries.push((name.clone(), value));
                        }
                    } else if let Some((value, _)) =
                        options.iter().find(|(_, s)| *s).or_else(|| options.first())
                    {
                        entries.push((name, value.clone()));
                    }
                }
                _ => {
                    let ty = el
                        .get_attribute(&guard, "type")
                        .unwrap_or_else(|| "text".to_owned())
                        .to_ascii_lowercase();
                    match ty.as_str() {
                        "submit" | "button" | "reset" | "file" | "image" => continue,
                        "checkbox" | "radio" => {
                            let checked = current_checked
                                .unwrap_or_else(|| el.get_attribute(&guard, "checked").is_some());
                            if !checked {
                                continue;
                            }
                            entries.push((
                                name,
                                current_value.unwrap_or_else(|| {
                                    el.get_attribute(&guard, "value")
                                        .unwrap_or_else(|| "on".to_owned())
                                }),
                            ));
                        }
                        _ => entries.push((
                            name,
                            current_value.unwrap_or_else(|| {
                                el.get_attribute(&guard, "value").unwrap_or_default()
                            }),
                        )),
                    }
                }
            }
        }
    }
    store_form_data_entries(obj, heap, &entries);
    Value::Obj(obj)
}

/// Builds an iterator object over a snapshot of the entries (1095 `next`).
fn make_form_data_iterator(heap: &mut Heap, entries: &[(String, String)], kind: u16) -> ObjId {
    let mut rows = Vec::with_capacity(entries.len());
    for (name, value) in entries {
        let row = match kind {
            1092 => Value::Str(heap.intern(name)),
            1093 => Value::Str(heap.intern(value)),
            _ => {
                let name_id = heap.intern(name);
                let value_id = heap.intern(value);
                Value::Obj(heap.alloc_array(vec![Value::Str(name_id), Value::Str(value_id)]))
            }
        };
        rows.push(row);
    }
    let iter = heap.alloc_object(None);
    let rows_key = heap.intern("__iter_rows");
    let rows_obj = heap.alloc_array(rows);
    heap.set_prop(iter, rows_key, Value::Obj(rows_obj));
    let index_key = heap.intern("__iter_index");
    heap.set_prop(iter, index_key, Value::Int(0));
    let next_key = heap.intern("next");
    heap.set_prop(iter, next_key, Value::NativeFunc(1095));
    iter
}

pub(super) fn handle_form_data_method(
    id: u16,
    this_val: Value,
    args: &[Value],
    vm: &mut super::Vm,
) -> Value {
    let heap = &mut vm.heap;
    let Value::Obj(obj) = this_val else {
        return Value::Undefined;
    };
    let entries = form_data_entries(obj, heap);
    match id {
        1091..=1093 => Value::Obj(make_form_data_iterator(heap, &entries, id)),
        1095 => {
            // Iterator next(): step the snapshot rows.
            let index = prop_by_name(obj, "__iter_index", heap)
                .map_or(0, |v| v.to_i32(heap).max(0) as usize);
            let rows: Vec<Value> = match prop_by_name(obj, "__iter_rows", heap) {
                Some(Value::Obj(rows_obj)) => heap
                    .array_elements(rows_obj)
                    .map_or_else(Vec::new, <[Value]>::to_vec),
                _ => Vec::new(),
            };
            let result = heap.alloc_object(None);
            if index < rows.len() {
                let ik = heap.intern("__iter_index");
                heap.set_prop(obj, ik, Value::Int((index + 1) as i32));
                let vk = heap.intern("value");
                heap.set_prop(result, vk, rows[index]);
                let dk = heap.intern("done");
                heap.set_prop(result, dk, Value::Bool(false));
            } else {
                let vk = heap.intern("value");
                heap.set_prop(result, vk, Value::Undefined);
                let dk = heap.intern("done");
                heap.set_prop(result, dk, Value::Bool(true));
            }
            Value::Obj(result)
        }
        1094 => {
            // forEach(callback, thisArg): (value, name, fd) in entry order.
            let Some(Value::Func(func)) = args.first().copied() else {
                return Value::Undefined;
            };
            let this_arg = args.get(1).copied().unwrap_or(Value::Undefined);
            for (name, value) in entries {
                let name_id = vm.heap.intern(&name);
                let value_id = vm.heap.intern(&value);
                vm.call_callback_with_this(
                    func,
                    this_arg,
                    vec![Value::Str(value_id), Value::Str(name_id), Value::Obj(obj)],
                );
                if vm.last_error.is_some() {
                    break;
                }
            }
            Value::Undefined
        }
        627 => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let value = args.get(1).map_or_else(String::new, |v| v.format(heap));
            let mut entries = entries;
            entries.push((name, value));
            store_form_data_entries(obj, heap, &entries);
            Value::Undefined
        }
        628 => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let value = args.get(1).map_or_else(String::new, |v| v.format(heap));
            let replaced_entries: Vec<(String, String)> = {
                let mut out = Vec::with_capacity(entries.len());
                let mut replaced = false;
                for (n, v) in entries {
                    if n == name {
                        if !replaced {
                            out.push((n, value.clone()));
                            replaced = true;
                        }
                    } else {
                        out.push((n, v));
                    }
                }
                if !replaced {
                    out.push((name.clone(), value));
                }
                out
            };
            store_form_data_entries(obj, heap, &replaced_entries);
            Value::Undefined
        }
        629 => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            entries
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(Value::Null, |(_, v)| {
                    let id = heap.intern(v);
                    Value::Str(id)
                })
        }
        630 => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let values: Vec<Value> = entries
                .iter()
                .filter(|(n, _)| *n == name)
                .map(|(_, v)| {
                    let id = heap.intern(v);
                    Value::Str(id)
                })
                .collect();
            Value::Obj(heap.alloc_array(values))
        }
        631 => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            Value::Bool(entries.iter().any(|(n, _)| *n == name))
        }
        _ => {
            let name = args.first().map_or_else(String::new, |v| v.format(heap));
            let mut entries = entries;
            entries.retain(|(n, _)| *n != name);
            store_form_data_entries(obj, heap, &entries);
            Value::Undefined
        }
    }
}
