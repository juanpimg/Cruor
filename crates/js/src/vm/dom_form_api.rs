//! HTMLFormElement reflection and submission (split from
//! `dom_validity` for the per-file size cap): action/method/enctype/
//! noValidate/elements (1096-1101), reportValidity (1102), reset
//! (1103), and requestSubmit with submitter (1080).

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId};

use super::Vm;
use super::dom_host_state::{ListenerTarget, NativeHostState, node_from};
use super::dom_interfaces::wrap_node_in;
use super::dom_validity::{
    attr, element_tag, fire_invalid, has_attr, invalid_controls, select_dom_value,
};
use super::value::{ObjId, Value};

/// Dispatches form ids 1080 (requestSubmit) and 1096..=1103 (reflections,
/// reportValidity, reset) with `nid`/`wrapper` already resolved.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_form_api(
    id: u16,
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
    wrapper: Option<ObjId>,
    nid: NodeId,
    node_proto: ObjId,
) -> Value {
    let _ = wrapper;
    match id {
        1080 => {
            // requestSubmit(submitter?): novalidate/formnovalidate bypass;
            // otherwise invalid controls block submission (spec: the
            // method itself returns undefined either way).
            let submitter = args.first().copied().unwrap_or(Value::Null);
            let submitter_nid = node_from(submitter, &vm.heap);
            let bypass = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                has_attr(&guard, nid, "novalidate")
                    || submitter_nid.is_some_and(|sn| has_attr(&guard, sn, "formnovalidate"))
            };
            if !bypass {
                let invalid = {
                    let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                    invalid_controls(&guard, nid, &mut vm.heap, node_proto)
                };
                if !invalid.is_empty() {
                    for child in invalid {
                        fire_invalid(vm, doc, state, child);
                    }
                    return Value::Undefined;
                }
            }
            let ev = vm.heap.alloc_object(None);
            for (name, value) in [
                ("type", Value::Str(vm.heap.intern("submit"))),
                ("bubbles", Value::Bool(true)),
                ("cancelable", Value::Bool(true)),
                ("__megi_event", Value::Bool(true)),
                ("defaultPrevented", Value::Bool(false)),
                ("submitter", submitter),
            ] {
                let key = vm.heap.intern(name);
                vm.heap.set_prop(ev, key, value);
            }
            let _ = super::dom_events::dispatch_existing_event(
                vm,
                doc,
                state,
                ListenerTarget::Node(nid),
                ev,
                "submit",
                true,
            );
            Value::Undefined
        }
        1096 => {
            let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            let text = attr(&guard, nid, "action").unwrap_or_default();
            Value::Str(vm.heap.intern(&text))
        }
        1097 => {
            let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            let raw = attr(&guard, nid, "method")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let text = if matches!(raw.as_str(), "get" | "post" | "dialog") {
                raw
            } else {
                "get".to_owned()
            };
            Value::Str(vm.heap.intern(&text))
        }
        1098 => {
            let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            let raw = attr(&guard, nid, "enctype")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let text = if matches!(
                raw.as_str(),
                "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain"
            ) {
                raw
            } else {
                "application/x-www-form-urlencoded".to_owned()
            };
            Value::Str(vm.heap.intern(&text))
        }
        1099 => Value::Bool({
            let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            has_attr(&guard, nid, "novalidate")
        }),
        1100 => {
            let enabled = args.first().is_some_and(|v| v.to_bool(&vm.heap));
            let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(node) = guard.node_mut(nid).as_element_mut() {
                if enabled {
                    node.set_attribute(Attribute::new("novalidate", ""), true);
                } else {
                    node.remove_attribute("novalidate");
                }
            }
            Value::Undefined
        }
        1101 => {
            let wrappers: Vec<Value> = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                guard
                    .descendants(nid)
                    .filter(|&child| {
                        matches!(
                            element_tag(&guard, child).as_str(),
                            "button"
                                | "fieldset"
                                | "input"
                                | "object"
                                | "output"
                                | "select"
                                | "textarea"
                        )
                    })
                    .map(|child| wrap_node_in(&guard, child, node_proto, &mut vm.heap))
                    .collect()
            };
            Value::Obj(vm.heap.alloc_array(wrappers))
        }
        1102 => {
            let invalid = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                invalid_controls(&guard, nid, &mut vm.heap, node_proto)
            };
            if invalid.is_empty() {
                Value::Bool(true)
            } else {
                for child in invalid {
                    fire_invalid(vm, doc, state, child);
                }
                Value::Bool(false)
            }
        }
        1103 => {
            // reset(): restore default values/checkedness, then fire reset.
            let controls: Vec<NodeId> = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                guard
                    .descendants(nid)
                    .filter(|&child| {
                        matches!(
                            element_tag(&guard, child).as_str(),
                            "input" | "select" | "textarea"
                        )
                    })
                    .collect()
            };
            for child in controls {
                let wrapped = {
                    let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                    wrap_node_in(&guard, child, node_proto, &mut vm.heap)
                };
                let Value::Obj(wobj) = wrapped else {
                    continue;
                };
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                let tag = element_tag(&guard, child);
                let default_value = match tag.as_str() {
                    "textarea" => guard.text_content(child),
                    "select" => select_dom_value(&guard, child),
                    _ => attr(&guard, child, "value").unwrap_or_default(),
                };
                let vk = vm.heap.intern("__currentValue");
                let vv = vm.heap.intern(&default_value);
                vm.heap.set_prop(wobj, vk, Value::Str(vv));
                if tag == "input" {
                    let ck = vm.heap.intern("checked");
                    let checked = has_attr(&guard, child, "checked");
                    vm.heap.set_prop(wobj, ck, Value::Bool(checked));
                }
            }
            let ev = vm.heap.alloc_object(None);
            for (name, value) in [
                ("type", Value::Str(vm.heap.intern("reset"))),
                ("bubbles", Value::Bool(false)),
                ("cancelable", Value::Bool(false)),
                ("__megi_event", Value::Bool(true)),
                ("defaultPrevented", Value::Bool(false)),
            ] {
                let key = vm.heap.intern(name);
                vm.heap.set_prop(ev, key, value);
            }
            let _ = super::dom_events::dispatch_existing_event(
                vm,
                doc,
                state,
                ListenerTarget::Node(nid),
                ev,
                "reset",
                false,
            );
            Value::Undefined
        }
        _ => Value::Undefined,
    }
}
