//! Page-side half of the worker DOM proxy (HTML 10.2): a worker has no
//! direct DOM, so its `document`/`element` proxies post JSON requests on
//! the deterministic message channel and this module applies them to the
//! owning document, replying on the worker inbox. DOM events dispatched
//! on subscribed nodes are forwarded back the same way.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId};

use super::dom_host_state::{NativeHostState, prop_by_name};
use super::value::Value;
use super::{DomRuntime, Vm};

/// Cap of pending messages (user + protocol + forwarded events) per worker
/// inbox (HTML 10.2 message queue).
pub(crate) const MAX_WORKER_MESSAGES: usize = 256;

fn args_of(vm: &Vm, req: super::value::ObjId) -> Vec<Value> {
    match prop_by_name(req, "args", &vm.heap) {
        Some(Value::Obj(array)) => vm
            .heap
            .array_elements(array)
            .map_or_else(Vec::new, <[Value]>::to_vec),
        _ => Vec::new(),
    }
}

fn text_of(vm: &Vm, value: Value) -> String {
    value.format(&vm.heap)
}

fn token_value(nid: NodeId) -> Value {
    Value::from_f64(f64::from(nid.get()))
}

fn token_node(vm: &Vm, value: Value) -> Option<NodeId> {
    let raw = value.to_f64(&vm.heap);
    if !(raw.is_finite() && raw >= 0.0 && raw <= f64::from(u32::MAX)) {
        return None;
    }
    NodeId::from_raw(raw as u32)
}

/// Parsed declarations of an inline `style` attribute, in order.
fn inline_declarations(doc: &Document, nid: NodeId) -> Vec<(String, String)> {
    doc.try_node(nid)
        .and_then(|n| n.as_element())
        .and_then(|e| e.get_attribute(doc, "style"))
        .unwrap_or_default()
        .split(';')
        .filter_map(|decl| decl.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect()
}

fn class_tokens(doc: &Document, nid: NodeId) -> Vec<String> {
    doc.try_node(nid)
        .and_then(|n| n.as_element())
        .and_then(|e| e.get_attribute(doc, "class"))
        .map_or_else(Vec::new, |text| {
            text.split_whitespace().map(str::to_owned).collect()
        })
}

fn set_class_tokens(doc: &mut Document, nid: NodeId, tokens: &[String]) {
    let attribute = Attribute::new(doc.name_pool_mut(), "class", tokens.join(" "));
    doc.set_attribute(nid, attribute, true);
}

/// Applies one worker DOM request (`{"__megi_dom":{id,op,args}}`) and
/// returns the reply JSON, or `None` when the text is not a request.
pub(crate) fn handle_dom_request(main_rt: &mut DomRuntime, wid: u32, msg: &str) -> Option<String> {
    let text = Value::Str(main_rt.vm.heap.intern(msg));
    let parsed = crate::vm::exec_json::json_builtin(37, &[text], &mut main_rt.vm.heap);
    let Value::Obj(root) = parsed else {
        return None;
    };
    let Some(Value::Obj(req)) = prop_by_name(root, "__megi_dom", &main_rt.vm.heap) else {
        return None;
    };
    let id = prop_by_name(req, "id", &main_rt.vm.heap).map_or(0, |v| v.to_i32(&main_rt.vm.heap));
    let op = prop_by_name(req, "op", &main_rt.vm.heap)
        .map_or_else(String::new, |v| v.format(&main_rt.vm.heap));
    let args = args_of(&main_rt.vm, req);
    let arg = |vm: &Vm, index: usize| -> String {
        args.get(index)
            .map_or_else(String::new, |v| text_of(vm, *v))
    };
    let mut value = Value::Undefined;
    match op.as_str() {
        "getById" => {
            let name = arg(&main_rt.vm, 0);
            let found = main_rt.document_guard().get_element_by_id(&name);
            value = found.map_or(Value::Null, token_value);
        }
        "getByTag" => {
            let tag = arg(&main_rt.vm, 0);
            let found = main_rt.document_guard().get_elements_by_tag_name(&tag);
            let tokens: Vec<Value> = found.into_iter().map(token_value).collect();
            value = Value::Obj(main_rt.vm.heap.alloc_array(tokens));
        }
        "text" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            if let Some(nid) = nid {
                let text = main_rt.document_guard().text_content(nid);
                let sid = main_rt.vm.heap.intern(&text);
                value = Value::Str(sid);
            }
        }
        "setText" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let text = arg(&main_rt.vm, 1);
            if let Some(nid) = nid {
                let _ = main_rt.document_guard().set_text_content(nid, &text);
            }
        }
        "setAttr" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let name = arg(&main_rt.vm, 1);
            let attr_value = arg(&main_rt.vm, 2);
            if let Some(nid) = nid {
                let mut doc = main_rt.document_guard();
                let attribute = Attribute::new(doc.name_pool_mut(), &name, &attr_value);
                doc.set_attribute(nid, attribute, true);
            }
        }
        "getAttr" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let name = arg(&main_rt.vm, 1);
            let found = nid.and_then(|nid| {
                let doc = main_rt.document_guard();
                doc.try_node(nid)
                    .and_then(|n| n.as_element())
                    .and_then(|e| e.get_attribute(&doc, &name))
            });
            value = found.map_or(Value::Null, |text| {
                let sid = main_rt.vm.heap.intern(&text);
                Value::Str(sid)
            });
        }
        "computed" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let wanted = arg(&main_rt.vm, 1).to_ascii_lowercase();
            let found = nid.map_or_else(String::new, |nid| {
                let doc = main_rt.document_guard();
                inline_declarations(&doc, nid)
                    .into_iter()
                    .rev()
                    .find(|(name, _)| *name == wanted)
                    .map_or_else(String::new, |(_, value)| value)
            });
            let sid = main_rt.vm.heap.intern(&found);
            value = Value::Str(sid);
        }
        "classContains" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let wanted = arg(&main_rt.vm, 1);
            if let Some(nid) = nid {
                let doc = main_rt.document_guard();
                value = Value::Bool(class_tokens(&doc, nid).contains(&wanted));
            }
        }
        "classAdd" | "classRemove" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let wanted = arg(&main_rt.vm, 1);
            if let Some(nid) = nid {
                let mut doc = main_rt.document_guard();
                let mut tokens = class_tokens(&doc, nid);
                if op == "classAdd" {
                    if !wanted.is_empty() && !tokens.contains(&wanted) {
                        tokens.push(wanted);
                    }
                } else {
                    tokens.retain(|t| *t != wanted);
                }
                set_class_tokens(&mut doc, nid, &tokens);
            }
        }
        "listen" => {
            let nid = token_node(
                &main_rt.vm,
                args.first().copied().unwrap_or(Value::Undefined),
            );
            let event_type = arg(&main_rt.vm, 1);
            let sub = args.get(2).map_or(0, |v| v.to_i32(&main_rt.vm.heap));
            if let Some(nid) = nid {
                let state = main_rt.host_state();
                let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
                st.worker_dom_subscriptions
                    .push((wid, nid, event_type, sub));
            }
        }
        _ => {}
    }
    let heap = &mut main_rt.vm.heap;
    let reply = heap.alloc_object(None);
    let id_key = heap.intern("id");
    heap.set_prop(reply, id_key, Value::Int(id));
    let ok_key = heap.intern("ok");
    heap.set_prop(reply, ok_key, Value::Bool(true));
    let value_key = heap.intern("value");
    heap.set_prop(reply, value_key, value);
    let root = heap.alloc_object(None);
    let marker = heap.intern("__megi_dom_reply");
    heap.set_prop(root, marker, Value::Obj(reply));
    match crate::vm::exec_json::json_builtin(38, &[Value::Obj(root)], heap) {
        Value::Str(sid) => Some(heap.get_str(sid)),
        _ => None,
    }
}

/// Forwards a dispatched DOM event to every worker subscribed to
/// (`nid`, `event_type`), respecting the per-worker inbox cap.
pub(crate) fn forward_dom_event(
    vm: &mut Vm,
    state: &Arc<Mutex<NativeHostState>>,
    nid: NodeId,
    event_type: &str,
) {
    let subscriptions: Vec<(u32, i32)> = {
        let st = state.lock().unwrap_or_else(PoisonError::into_inner);
        st.worker_dom_subscriptions
            .iter()
            .filter(|(_, sub_nid, ty, _)| *sub_nid == nid && ty == event_type)
            .map(|(wid, _, _, sub)| (*wid, *sub))
            .collect()
    };
    for (wid, sub) in subscriptions {
        let heap = &mut vm.heap;
        let forwarded = heap.alloc_object(None);
        let sub_key = heap.intern("sub");
        heap.set_prop(forwarded, sub_key, Value::Int(sub));
        let type_key = heap.intern("type");
        let type_id = heap.intern(event_type);
        heap.set_prop(forwarded, type_key, Value::Str(type_id));
        let root = heap.alloc_object(None);
        let marker = heap.intern("__megi_dom_event");
        heap.set_prop(root, marker, Value::Obj(forwarded));
        let Value::Str(sid) = crate::vm::exec_json::json_builtin(38, &[Value::Obj(root)], heap)
        else {
            continue;
        };
        let text = heap.get_str(sid);
        let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
        let inbox = st.worker_inboxes.entry(wid).or_default();
        if inbox.len() < MAX_WORKER_MESSAGES {
            inbox.push(text);
        }
    }
}
