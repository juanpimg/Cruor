//! Constructible stylesheets (CSSOM section 3) and `adoptedStyleSheets`
//! on Document/ShadowRoot (section 3.1) for the native VM.
//!
//! Sheets are plain objects chained to a shared `__MegiSheetProto`
//! carrying their text/media/disabled state in hidden props; adopted
//! lists are cached per owner wrapper for identity and synced to the
//! core `Document` snapshot the cascade consumes.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{AdoptedStyleSheet, Document};

use super::Vm;
use super::dom_host_state::{install_accessor, prop_by_name};
use super::heap::Heap;
use super::value::{ObjId, Value};

fn prop_str(obj: ObjId, name: &str, heap: &Heap) -> String {
    prop_by_name(obj, name, heap).map_or_else(String::new, |v| v.format(heap))
}

fn set_str(obj: ObjId, name: &str, text: &str, heap: &mut Heap) {
    let key = heap.intern(name);
    let value = heap.intern(text);
    heap.set_prop(obj, key, Value::Str(value));
}

fn set_val(obj: ObjId, name: &str, value: Value, heap: &mut Heap) {
    let key = heap.intern(name);
    heap.set_prop(obj, key, value);
}

/// Installs the `CSSStyleSheet` constructor, sheet/MediaList prototypes,
/// and the `adoptedStyleSheets` accessors on the document/shadow-root
/// prototypes. Called once per realm from `install_web_apis`.
pub(super) fn install_cssom(heap: &mut Heap, global_obj: ObjId, node_proto: ObjId) {
    let ctor_key = heap.intern("CSSStyleSheet");
    heap.set_prop(global_obj, ctor_key, Value::NativeFunc(1116));
    sheet_proto(heap, global_obj);
    media_list_proto(heap, global_obj);
    if let Some(doc_proto) =
        super::dom_interfaces::proto_on(heap, node_proto, "__megiProtoDocument")
    {
        install_accessor(
            heap,
            doc_proto,
            "adoptedStyleSheets",
            Some(1112),
            Some(1113),
        );
    }
    if let Some(shadow_proto) =
        super::dom_interfaces::proto_on(heap, node_proto, "__megiProtoShadowRoot")
    {
        install_accessor(
            heap,
            shadow_proto,
            "adoptedStyleSheets",
            Some(1114),
            Some(1115),
        );
    }
}

pub(super) fn sheet_proto(heap: &mut Heap, global_obj: ObjId) -> ObjId {
    let key = heap.intern("__MegiSheetProto");
    if let Some((Value::Obj(proto), _)) = heap.get_prop(global_obj, key) {
        return proto;
    }
    let proto = heap.alloc_object(None);
    for (name, fid) in [
        ("replaceSync", 1117_u16),
        ("replace", 1118),
        ("insertRule", 1119),
        ("deleteRule", 1120),
    ] {
        let pk = heap.intern(name);
        heap.set_prop(proto, pk, Value::NativeFunc(fid));
    }
    install_accessor(heap, proto, "cssRules", Some(1121), None);
    install_accessor(heap, proto, "disabled", Some(1122), Some(1123));
    install_accessor(heap, proto, "media", Some(1124), None);
    for (name, value) in [("type", "text/css"), ("title", "")] {
        let pk = heap.intern(name);
        let pv = heap.intern(value);
        heap.set_prop(proto, pk, Value::Str(pv));
    }
    for name in ["ownerNode", "parentStyleSheet", "href"] {
        let pk = heap.intern(name);
        heap.set_prop(proto, pk, Value::Null);
    }
    heap.set_prop(global_obj, key, Value::Obj(proto));
    proto
}

pub(super) fn media_list_proto(heap: &mut Heap, global_obj: ObjId) -> ObjId {
    let key = heap.intern("__MegiMediaListProto");
    if let Some((Value::Obj(proto), _)) = heap.get_prop(global_obj, key) {
        return proto;
    }
    let proto = heap.alloc_object(None);
    install_accessor(heap, proto, "mediaText", Some(1125), Some(1126));
    install_accessor(heap, proto, "length", Some(1127), None);
    for (name, fid) in [("item", 1128_u16), ("toString", 1129)] {
        let pk = heap.intern(name);
        heap.set_prop(proto, pk, Value::NativeFunc(fid));
    }
    heap.set_prop(global_obj, key, Value::Obj(proto));
    proto
}

/// `new CSSStyleSheet()` (1116).
pub(super) fn create_sheet(vm: &mut Vm) -> Value {
    let proto = sheet_proto(&mut vm.heap, vm.global_obj);
    let obj = vm.heap.alloc_object(Some(proto));
    set_val(obj, "__constructibleSheet", Value::Bool(true), &mut vm.heap);
    set_str(obj, "__sheetCss", "", &mut vm.heap);
    set_str(obj, "__sheetMedia", "", &mut vm.heap);
    set_val(obj, "__sheetDisabled", Value::Bool(false), &mut vm.heap);
    Value::Obj(obj)
}

/// The sheet's cached MediaList object (stable identity per sheet).
fn sheet_media_obj(vm: &mut Vm, sheet: ObjId) -> Value {
    if let Some(Value::Obj(media)) = prop_by_name(sheet, "__mediaObj", &vm.heap) {
        return Value::Obj(media);
    }
    let proto = media_list_proto(&mut vm.heap, vm.global_obj);
    let media = vm.heap.alloc_object(Some(proto));
    set_val(media, "__sheet", Value::Obj(sheet), &mut vm.heap);
    set_val(sheet, "__mediaObj", Value::Obj(media), &mut vm.heap);
    Value::Obj(media)
}

/// Rebuilds the core adopted snapshot from the document wrapper's cache.
fn sync_document_sheets(doc: &Arc<Mutex<Document>>, vm: &mut Vm) {
    let Some(Value::Obj(doc_obj)) = prop_by_name(vm.global_obj, "document", &vm.heap) else {
        return;
    };
    let Some(Value::Obj(cache)) = prop_by_name(doc_obj, "__adoptedSheets", &vm.heap) else {
        return;
    };
    let Some(elements) = vm.heap.array_elements(cache).map(<[Value]>::to_vec) else {
        return;
    };
    let mut sheets = Vec::new();
    for element in elements {
        let Value::Obj(sheet) = element else {
            continue;
        };
        sheets.push(AdoptedStyleSheet::new(
            prop_str(sheet, "__sheetCss", &vm.heap),
            prop_str(sheet, "__sheetMedia", &vm.heap),
            matches!(
                prop_by_name(sheet, "__sheetDisabled", &vm.heap),
                Some(Value::Bool(true))
            ),
        ));
    }
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    guard.set_adopted_style_sheets(sheets);
}

/// The owner wrapper's adopted-sheets cache array (created on demand).
fn adopted_cache(owner: ObjId, heap: &mut Heap) -> ObjId {
    if let Some(Value::Obj(cache)) = prop_by_name(owner, "__adoptedSheets", heap) {
        return cache;
    }
    let cache = heap.alloc_array(Vec::new());
    set_val(owner, "__adoptedSheets", Value::Obj(cache), heap);
    cache
}

fn set_owner_sheets(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    let Value::Obj(owner) = this_val else {
        return Value::Undefined;
    };
    let Some(Value::Obj(list)) = args.first().copied() else {
        super::dom_interfaces::throw_named(
            vm,
            "NotAllowedError",
            "Failed to set the 'adoptedStyleSheets' property: only constructible stylesheets can be adopted.",
        );
        return Value::Undefined;
    };
    let Some(elements) = vm.heap.array_elements(list).map(<[Value]>::to_vec) else {
        super::dom_interfaces::throw_named(
            vm,
            "NotAllowedError",
            "Failed to set the 'adoptedStyleSheets' property: only constructible stylesheets can be adopted.",
        );
        return Value::Undefined;
    };
    for element in &elements {
        let valid = matches!(
            element,
            Value::Obj(obj)
                if matches!(prop_by_name(*obj, "__constructibleSheet", &vm.heap), Some(Value::Bool(true)))
        );
        if !valid {
            super::dom_interfaces::throw_named(
                vm,
                "NotAllowedError",
                "Failed to set the 'adoptedStyleSheets' property: only constructible stylesheets can be adopted.",
            );
            return Value::Undefined;
        }
    }
    let cache = vm.heap.alloc_array(elements);
    set_val(owner, "__adoptedSheets", Value::Obj(cache), &mut vm.heap);
    if id == 1113 {
        sync_document_sheets(doc, vm);
    }
    Value::Undefined
}

/// Dispatches sheet ids 1116..=1123 and MediaList ids 1125..=1129.
pub(super) fn handle_sheet_api(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    match id {
        1116 => create_sheet(vm),
        1121 => {
            let Value::Obj(sheet) = this_val else {
                return Value::Obj(vm.heap.alloc_array(Vec::new()));
            };
            let css = prop_str(sheet, "__sheetCss", &vm.heap);
            let mut rules = Vec::new();
            for rule in super::dom_cssom_rules::parse_rules(&css) {
                let obj = vm.heap.alloc_object(None);
                set_str(obj, "selectorText", &rule.selector, &mut vm.heap);
                set_str(obj, "cssText", &rule.text, &mut vm.heap);
                rules.push(Value::Obj(obj));
            }
            Value::Obj(vm.heap.alloc_array(rules))
        }
        1117 | 1118 => {
            let Value::Obj(sheet) = this_val else {
                return Value::Undefined;
            };
            let text = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            if !super::dom_cssom_rules::validate_css(vm, &text) {
                return Value::Undefined;
            }
            set_str(sheet, "__sheetCss", &text, &mut vm.heap);
            sync_document_sheets(doc, vm);
            if id == 1118 {
                super::dom_fetch::fulfilled_promise(Value::Obj(sheet), &mut vm.heap)
            } else {
                Value::Undefined
            }
        }
        1119 => {
            let Value::Obj(sheet) = this_val else {
                return Value::Undefined;
            };
            let rule_text = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let css = prop_str(sheet, "__sheetCss", &vm.heap);
            let rules = super::dom_cssom_rules::parse_rules(&css);
            let index = args.get(1).map_or(0, |v| v.to_i32(&vm.heap)).max(0) as usize;
            if index > rules.len() {
                super::dom_interfaces::throw_named(
                    vm,
                    "IndexSizeError",
                    &format!(
                        "Failed to execute 'insertRule' on 'CSSStyleSheet': The index provided ({index}) is larger than the maximum index ({}).",
                        rules.len()
                    ),
                );
                return Value::Undefined;
            }
            if !super::dom_cssom_rules::validate_css(vm, &rule_text) {
                return Value::Undefined;
            }
            let new_css = if rules.is_empty() {
                rule_text.trim().to_owned()
            } else if index == rules.len() {
                format!("{}\n{}", css.trim_end(), rule_text.trim())
            } else {
                let at = rules[index].start;
                format!("{}{}\n{}", &css[..at], rule_text.trim(), &css[at..])
            };
            set_str(sheet, "__sheetCss", &new_css, &mut vm.heap);
            sync_document_sheets(doc, vm);
            Value::Int(index as i32)
        }
        1120 => {
            let Value::Obj(sheet) = this_val else {
                return Value::Undefined;
            };
            let css = prop_str(sheet, "__sheetCss", &vm.heap);
            let rules = super::dom_cssom_rules::parse_rules(&css);
            let index = args.first().map_or(0, |v| v.to_i32(&vm.heap)).max(0) as usize;
            if index >= rules.len() {
                super::dom_interfaces::throw_named(
                    vm,
                    "IndexSizeError",
                    &format!(
                        "Failed to execute 'deleteRule' on 'CSSStyleSheet': The index provided ({index}) is out of bounds."
                    ),
                );
                return Value::Undefined;
            }
            let remaining: Vec<String> = rules
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, r)| r.text.clone())
                .collect();
            set_str(sheet, "__sheetCss", &remaining.join("\n"), &mut vm.heap);
            sync_document_sheets(doc, vm);
            Value::Undefined
        }
        1122 => match this_val {
            Value::Obj(sheet) => {
                prop_by_name(sheet, "__sheetDisabled", &vm.heap).unwrap_or(Value::Bool(false))
            }
            _ => Value::Undefined,
        },
        1123 => {
            let Value::Obj(sheet) = this_val else {
                return Value::Undefined;
            };
            let disabled = args.first().is_some_and(|v| v.to_bool(&vm.heap));
            set_val(
                sheet,
                "__sheetDisabled",
                Value::Bool(disabled),
                &mut vm.heap,
            );
            sync_document_sheets(doc, vm);
            Value::Undefined
        }
        1124 => match this_val {
            Value::Obj(sheet) => sheet_media_obj(vm, sheet),
            _ => Value::Undefined,
        },
        1125 | 1129 => {
            let Value::Obj(media) = this_val else {
                return Value::Str(vm.heap.intern(""));
            };
            let text = match prop_by_name(media, "__sheet", &vm.heap) {
                Some(Value::Obj(sheet)) => prop_str(sheet, "__sheetMedia", &vm.heap),
                _ => String::new(),
            };
            Value::Str(vm.heap.intern(&text))
        }
        1126 => {
            let Value::Obj(media) = this_val else {
                return Value::Undefined;
            };
            let Some(Value::Obj(sheet)) = prop_by_name(media, "__sheet", &vm.heap) else {
                return Value::Undefined;
            };
            let text = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            set_str(sheet, "__sheetMedia", &text, &mut vm.heap);
            sync_document_sheets(doc, vm);
            Value::Undefined
        }
        1127 | 1128 => {
            let Value::Obj(media) = this_val else {
                return if id == 1127 {
                    Value::Int(0)
                } else {
                    Value::Null
                };
            };
            let text = match prop_by_name(media, "__sheet", &vm.heap) {
                Some(Value::Obj(sheet)) => prop_str(sheet, "__sheetMedia", &vm.heap),
                _ => String::new(),
            };
            let queries = super::dom_cssom_rules::media_queries(&text);
            if id == 1127 {
                Value::Int(queries.len() as i32)
            } else {
                let index = args.first().map_or(0, |v| v.to_i32(&vm.heap)).max(0) as usize;
                match queries.get(index) {
                    Some(query) => Value::Str(vm.heap.intern(query)),
                    None => Value::Null,
                }
            }
        }
        _ => Value::Undefined,
    }
}

/// Dispatches `adoptedStyleSheets` accessors: document (1112/1113) and
/// shadow root (1114/1115).
pub(super) fn handle_adopted_api(
    id: u16,
    this_val: Value,
    args: &[Value],
    doc: &Arc<Mutex<Document>>,
    vm: &mut Vm,
) -> Value {
    if matches!(id, 1113 | 1115) {
        return set_owner_sheets(id, this_val, args, doc, vm);
    }
    let Value::Obj(owner) = this_val else {
        return Value::Undefined;
    };
    Value::Obj(adopted_cache(owner, &mut vm.heap))
}
