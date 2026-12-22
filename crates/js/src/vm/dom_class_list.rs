//! DOMTokenList (classList) operations, split from dom_web_apis for the
//! per-file size cap. Tokens are validated at the boundary (DOM 7.1).

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::Document;

use super::Vm;
use super::dom_host_state::node_from;
use super::dom_style::set_attr;
use super::heap::Heap;
use super::value::Value;

/// `add`/`remove`/`toggle` validate their tokens first (DOM 7.1): an
/// empty token is a SyntaxError, ASCII whitespace an InvalidCharacterError.
pub(super) fn handle_class_list_checked(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    for arg in args {
        let token = arg.format(&vm.heap);
        if token.is_empty() {
            super::dom_interfaces::throw_named(
                vm,
                "SyntaxError",
                "The token provided must not be empty.",
            );
            return Value::Undefined;
        }
        if token.chars().any(char::is_whitespace) {
            super::dom_interfaces::throw_named(
                vm,
                "InvalidCharacterError",
                "The token provided contains ASCII whitespace.",
            );
            return Value::Undefined;
        }
    }
    handle_class_list(id, this_val, args, doc, &mut vm.heap)
}

pub(super) fn handle_class_list(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    heap: &mut Heap,
) -> Value {
    let Some(nid) = node_from(this_val, heap) else {
        return Value::Undefined;
    };
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    let mut classes: Vec<String> = guard
        .try_node(nid)
        .and_then(|n| n.as_element())
        .and_then(|e| e.get_attribute(&guard, "class"))
        .map_or_else(Vec::new, |s| {
            s.split_whitespace().map(str::to_owned).collect()
        });
    let arg_names: Vec<String> = args.iter().map(|v| v.format(heap)).collect();
    match id {
        // DOM 7.1 DOMTokenList.item(index): token or null.
        1232 => {
            let index = args.first().map_or(0, |v| v.to_i32(heap)).max(0) as usize;
            classes.get(index).map_or(Value::Null, |token| {
                let interned = heap.intern(token);
                Value::Str(interned)
            })
        }
        366 => {
            for c in arg_names {
                if !c.is_empty() && !classes.contains(&c) {
                    classes.push(c);
                }
            }
            set_attr(&mut guard, nid, "class", &classes.join(" "));
            Value::Undefined
        }
        367 => {
            classes.retain(|c| !arg_names.contains(c));
            set_attr(&mut guard, nid, "class", &classes.join(" "));
            Value::Undefined
        }
        368 => Value::Bool(
            arg_names
                .first()
                .is_some_and(|c| classes.iter().any(|x| x == c)),
        ),
        369 => {
            let Some(name) = arg_names.first() else {
                return Value::Bool(false);
            };
            let present = classes.iter().any(|x| x == name);
            // DOM 7.1 toggle(token, force): force wins when given.
            let target = args.get(1).map_or(!present, |force| force.to_bool(heap));
            if target && !present {
                classes.push(name.clone());
            } else if !target && present {
                classes.retain(|x| x != name);
            }
            set_attr(&mut guard, nid, "class", &classes.join(" "));
            Value::Bool(target)
        }
        370 => Value::Int(classes.len() as i32),
        _ => Value::Undefined,
    }
}
