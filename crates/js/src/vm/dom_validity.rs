//! Constraint validation and form reflection for the native VM
//! (HTML 4.10.21): `validity`/`checkValidity`/`setCustomValidity`/
//! `requestSubmit`/`reportValidity`/`reset` and the `HTMLFormElement`
//! reflected properties (split from `dom_media_api` for the size cap).

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Document, NodeId};

use super::Vm;
use super::dom_host_state::{ListenerTarget, NativeHostState, node_from, prop_by_name};
use super::dom_interfaces::wrap_node_in;
use super::heap::Heap;
use super::value::{ObjId, Value};

#[derive(Clone, Copy, Default)]
struct ValidityFlags {
    value_missing: bool,
    custom_error: bool,
    bad_input: bool,
    pattern_mismatch: bool,
    range_overflow: bool,
    range_underflow: bool,
    step_mismatch: bool,
    too_long: bool,
    too_short: bool,
    type_mismatch: bool,
}

impl ValidityFlags {
    fn valid(self) -> bool {
        !self.value_missing
            && !self.custom_error
            && !self.bad_input
            && !self.pattern_mismatch
            && !self.range_overflow
            && !self.range_underflow
            && !self.step_mismatch
            && !self.too_long
            && !self.too_short
            && !self.type_mismatch
    }
}

/// Own data property of a wrapper, ignoring prototype accessors.
fn own_prop(heap: &mut Heap, obj: ObjId, name: &str) -> Option<Value> {
    let key = heap.intern(name);
    let object = heap.object(obj)?;
    let slot = heap.shape(object.shape).slot_of(key)?;
    object.slots.get(slot as usize).copied()
}

pub(super) fn attr(doc: &Document, nid: NodeId, name: &str) -> Option<String> {
    doc.try_node(nid)
        .and_then(|n| n.as_element())
        .and_then(|el| el.get_attribute(doc, name))
}

pub(super) fn has_attr(doc: &Document, nid: NodeId, name: &str) -> bool {
    attr(doc, nid, name).is_some()
}

pub(super) fn element_tag(doc: &Document, nid: NodeId) -> String {
    doc.try_node(nid)
        .and_then(|n| n.as_element())
        .map_or_else(String::new, |el| {
            doc.name_str(el.local_name).to_ascii_lowercase()
        })
}

fn input_type(doc: &Document, nid: NodeId) -> String {
    attr(doc, nid, "type")
        .unwrap_or_else(|| "text".to_owned())
        .to_ascii_lowercase()
}

/// Script-visible checkedness: an own `checked` property wins over the
/// content attribute (script assignment does not reflect to attributes).
fn checked_state(doc: &Document, nid: NodeId, wrapper: Option<ObjId>, heap: &mut Heap) -> bool {
    if let Some(obj) = wrapper
        && let Some(value) =
            own_prop(heap, obj, "__checked").or_else(|| own_prop(heap, obj, "checked"))
    {
        return value.to_bool(heap);
    }
    has_attr(doc, nid, "checked")
}

pub(super) fn select_dom_value(doc: &Document, nid: NodeId) -> String {
    let mut first: Option<String> = None;
    for child in doc.descendants(nid) {
        if element_tag(doc, child) != "option" {
            continue;
        }
        let value = attr(doc, child, "value").unwrap_or_else(|| doc.text_content(child));
        if has_attr(doc, child, "selected") {
            return value;
        }
        if first.is_none() {
            first = Some(value);
        }
    }
    first.unwrap_or_default()
}

/// Script-visible control value: own `value` property wins, then the
/// tag-specific default (attribute / textarea text / selected option).
/// Current script-visible value (the `value` IDL getter, id 471).
pub(super) fn current_value(
    doc: &Document,
    nid: NodeId,
    wrapper: Option<ObjId>,
    heap: &mut Heap,
) -> String {
    control_value(doc, nid, wrapper, heap)
}

fn control_value(doc: &Document, nid: NodeId, wrapper: Option<ObjId>, heap: &mut Heap) -> String {
    if let Some(obj) = wrapper {
        if let Some(value) = own_prop(heap, obj, "__currentValue") {
            return value.format(heap);
        }
        if let Some(value) = own_prop(heap, obj, "value") {
            return value.format(heap);
        }
    }
    match element_tag(doc, nid).as_str() {
        "select" => select_dom_value(doc, nid),
        "textarea" => doc.text_content(nid),
        _ => attr(doc, nid, "value").unwrap_or_default(),
    }
}

fn custom_error(wrapper: Option<ObjId>, heap: &Heap) -> bool {
    wrapper.is_some_and(|obj| {
        matches!(
            prop_by_name(obj, "__megi_custom_validity", heap),
            Some(Value::Str(sid)) if !heap.get_units(sid).is_empty()
        )
    })
}

/// Barred from constraint validation (HTML 4.10.21.2): disabled controls
/// and button-like/hidden inputs never validate.
fn barred_from_validation(doc: &Document, nid: NodeId, tag: &str) -> bool {
    if has_attr(doc, nid, "disabled") {
        return true;
    }
    tag == "input"
        && matches!(
            input_type(doc, nid).as_str(),
            "hidden" | "submit" | "button" | "reset" | "image"
        )
}

fn radio_group_checked(
    doc: &Document,
    nid: NodeId,
    wrapper: Option<ObjId>,
    heap: &mut Heap,
    node_proto: ObjId,
) -> bool {
    if checked_state(doc, nid, wrapper, heap) {
        return true;
    }
    let Some(name) = attr(doc, nid, "name").filter(|n| !n.is_empty()) else {
        return false;
    };
    doc.descendants(doc.root()).any(|other| {
        other != nid
            && element_tag(doc, other) == "input"
            && input_type(doc, other) == "radio"
            && attr(doc, other, "name").is_some_and(|n| n == name)
            && {
                let wrapped = wrap_node_in(doc, other, node_proto, heap);
                let wobj = match wrapped {
                    Value::Obj(obj) => Some(obj),
                    _ => None,
                };
                checked_state(doc, other, wobj, heap)
            }
    })
}

fn pattern_matches(pattern: &str, value: &str) -> bool {
    // HTML compiles the pattern anchored as ^(?:pattern)$ (no multiline).
    let mut wrapped: Vec<u16> = "^(?:".encode_utf16().collect();
    wrapped.extend(pattern.encode_utf16());
    wrapped.extend(")$".encode_utf16());
    let subject: Vec<u16> = value.encode_utf16().collect();
    super::exec_regexp::find(&wrapped, "", &subject, 0, false).is_some()
}

fn valid_email(value: &str) -> bool {
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !value.chars().any(|c| c.is_whitespace())
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn valid_absolute_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !rest.is_empty()
        && !value.chars().any(|c| c.is_whitespace())
}

fn compute_validity(
    doc: &Document,
    nid: NodeId,
    wrapper: Option<ObjId>,
    heap: &mut Heap,
    node_proto: ObjId,
) -> ValidityFlags {
    let mut flags = ValidityFlags {
        custom_error: custom_error(wrapper, heap),
        ..Default::default()
    };
    let tag = element_tag(doc, nid);
    if tag.is_empty() {
        return flags;
    }
    if barred_from_validation(doc, nid, &tag) {
        // Barred controls report valid (except a custom message).
        return ValidityFlags {
            custom_error: flags.custom_error,
            ..Default::default()
        };
    }
    let required = has_attr(doc, nid, "required");
    let value = control_value(doc, nid, wrapper, heap);
    let ty = if tag == "input" {
        input_type(doc, nid)
    } else {
        tag.clone()
    };
    // valueMissing (HTML 4.10.21.3)
    flags.value_missing = required
        && match ty.as_str() {
            "checkbox" => !checked_state(doc, nid, wrapper, heap),
            "radio" => !radio_group_checked(doc, nid, wrapper, heap, node_proto),
            _ => value.is_empty(),
        };
    if value.is_empty() {
        return flags;
    }
    // typeMismatch / badInput
    flags.type_mismatch = match ty.as_str() {
        "email" => !valid_email(&value),
        "url" => !valid_absolute_url(&value),
        _ => false,
    };
    let numeric = matches!(ty.as_str(), "number" | "range");
    let parsed: Option<f64> = if numeric {
        value.trim().parse::<f64>().ok().filter(|v| v.is_finite())
    } else {
        None
    };
    if numeric && parsed.is_none() {
        flags.bad_input = true;
    }
    // patternMismatch (text-like inputs only)
    if tag == "input"
        && matches!(
            ty.as_str(),
            "text" | "search" | "tel" | "url" | "email" | "password"
        )
        && let Some(pattern) = attr(doc, nid, "pattern")
    {
        flags.pattern_mismatch = !pattern_matches(&pattern, &value);
    }
    // tooShort / tooLong (code-point lengths)
    let length = value.chars().count();
    let length_applies = tag == "textarea"
        || (tag == "input"
            && !matches!(
                ty.as_str(),
                "number" | "range" | "checkbox" | "radio" | "file" | "hidden"
            ));
    if length_applies {
        if let Some(min) = attr(doc, nid, "minlength").and_then(|v| v.trim().parse::<usize>().ok())
        {
            flags.too_short = length < min;
        }
        if let Some(max) = attr(doc, nid, "maxlength").and_then(|v| v.trim().parse::<usize>().ok())
        {
            flags.too_long = length > max;
        }
    }
    // rangeUnderflow / rangeOverflow / stepMismatch (numeric inputs)
    if let Some(number) = parsed {
        let min = attr(doc, nid, "min").and_then(|v| v.trim().parse::<f64>().ok());
        let max = attr(doc, nid, "max").and_then(|v| v.trim().parse::<f64>().ok());
        flags.range_underflow = min.is_some_and(|m| number < m);
        flags.range_overflow = max.is_some_and(|m| number > m);
        let step = attr(doc, nid, "step")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        let base = min.unwrap_or(0.0);
        let quotient = (number - base) / step;
        flags.step_mismatch = (quotient - quotient.round()).abs() > 1e-9;
    }
    flags
}

pub(super) fn fire_invalid(
    vm: &mut Vm,
    doc: &Arc<Mutex<Document>>,
    state: &Arc<Mutex<NativeHostState>>,
    nid: NodeId,
) {
    let ev = vm.heap.alloc_object(None);
    for (name, value) in [
        ("type", Value::Str(vm.heap.intern("invalid"))),
        ("bubbles", Value::Bool(false)),
        ("cancelable", Value::Bool(true)),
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
        "invalid",
        false,
    );
}

/// Descendant controls (input/select/textarea) that currently fail
/// validation, in tree order (shared by submit/report paths).
pub(super) fn invalid_controls(
    doc: &Document,
    root: NodeId,
    heap: &mut Heap,
    node_proto: ObjId,
) -> Vec<NodeId> {
    doc.descendants(root)
        .filter(|&child| {
            let tag = element_tag(doc, child);
            matches!(tag.as_str(), "input" | "select" | "textarea")
                && !barred_from_validation(doc, child, &tag)
        })
        .filter(|&child| {
            let wrapped = wrap_node_in(doc, child, node_proto, heap);
            let wobj = match wrapped {
                Value::Obj(obj) => Some(obj),
                _ => None,
            };
            !compute_validity(doc, child, wobj, heap, node_proto).valid()
        })
        .collect()
}

/// `validity` getter (1077), `checkValidity` (1078), `setCustomValidity`
/// (1079), form `requestSubmit` (1080), form reflections (1096-1103).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_validity(
    id: u16,
    this_val: Value,
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    let wrapper = match this_val {
        Value::Obj(obj) => Some(obj),
        _ => None,
    };
    let Some(nid) = wrapper.and_then(|obj| node_from(Value::Obj(obj), &vm.heap)) else {
        return if id == 1078 {
            Value::Bool(true)
        } else {
            Value::Undefined
        };
    };
    let node_proto = {
        let st = state.lock().unwrap_or_else(PoisonError::into_inner);
        st.node_proto
    };
    match id {
        1077 => {
            let flags = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                compute_validity(&guard, nid, wrapper, &mut vm.heap, node_proto)
            };
            let obj = vm.heap.alloc_object(None);
            for (name, value) in [
                ("valueMissing", flags.value_missing),
                ("customError", flags.custom_error),
                ("badInput", flags.bad_input),
                ("patternMismatch", flags.pattern_mismatch),
                ("rangeOverflow", flags.range_overflow),
                ("rangeUnderflow", flags.range_underflow),
                ("stepMismatch", flags.step_mismatch),
                ("tooLong", flags.too_long),
                ("tooShort", flags.too_short),
                ("typeMismatch", flags.type_mismatch),
                ("valid", flags.valid()),
            ] {
                let key = vm.heap.intern(name);
                vm.heap.set_prop(obj, key, Value::Bool(value));
            }
            Value::Obj(obj)
        }
        1078 => {
            let valid = {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                compute_validity(&guard, nid, wrapper, &mut vm.heap, node_proto).valid()
            };
            if !valid {
                fire_invalid(vm, doc, state, nid);
            }
            Value::Bool(valid)
        }
        1079 => {
            if let Some(obj) = wrapper {
                let units: Vec<u16> = match args.first() {
                    Some(Value::Str(sid)) => vm.heap.get_units(*sid).to_vec(),
                    Some(other) => other.format_units(&vm.heap),
                    None => Vec::new(),
                };
                let key = vm.heap.intern("__megi_custom_validity");
                let val = vm.heap.intern_units(&units);
                vm.heap.set_prop(obj, key, Value::Str(val));
            }
            Value::Undefined
        }
        1080 | 1096..=1103 => {
            super::dom_form_api::handle_form_api(id, args, state, doc, vm, wrapper, nid, node_proto)
        }
        _ => Value::Undefined,
    }
}
