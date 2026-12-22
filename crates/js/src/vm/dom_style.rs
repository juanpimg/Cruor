//! `CSSStyleDeclaration` reflection for `element.style` (CSSOM section 6):
//! get/set/removeProperty plus the camelCase accessor surface serialized
//! back into the `style` content attribute. Split from `dom_web_apis`.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::{Attribute, Document, NodeId};

use super::dom_host_state::node_from;
use super::heap::Heap;
use super::value::Value;

/// Camel-case CSS properties reflected onto the style object beyond the six
/// legacy accessors (ids 501..=512). Getter id = 800 + index, setter =
/// [`STYLE_SET_BASE`] + index (960..=989 is the interface-constructor range,
/// so setters cannot live at 900 + index for a 62-entry table); `handle_style`
/// reads the dashed name from the canonical metadata table.
#[cfg_attr(not(feature = "native-vm"), allow(dead_code))]
pub(super) const STYLE_SET_BASE: u16 = 1000;

/// Native accessors cover the prefix of the canonical table in `megi-css`
/// (Servo Book: style/properties keeps one metadata list per property):
/// index `i` is getter `800 + i` and setter [`STYLE_SET_BASE`] + `i`.
#[cfg(feature = "native-vm")]
const NATIVE_ACCESSORS: usize = megi_css::properties::NATIVE_STYLE_PROPERTY_COUNT;

#[cfg(feature = "native-vm")]
const fn native_js_names() -> [&'static str; NATIVE_ACCESSORS] {
    let mut names = [""; NATIVE_ACCESSORS];
    let mut index = 0;
    while index < NATIVE_ACCESSORS {
        names[index] = megi_css::properties::STYLE_PROPERTIES[index].js_name;
        index += 1;
    }
    names
}

#[cfg(feature = "native-vm")]
const NATIVE_NAMES: [&str; NATIVE_ACCESSORS] = native_js_names();

/// JS names of the id-addressed accessors, in id order; `dom_web_apis`
/// installs them by index. Without the native engine the style surface is
/// driven by the dynamic path (`__megiStyleDecl` plus [`style_name_to_dashed`]),
/// so no accessors are installed and `megi-css` is not a dependency.
#[cfg(feature = "native-vm")]
pub(super) const STYLE_PROPS: &[&str] = &NATIVE_NAMES;
#[cfg(not(feature = "native-vm"))]
pub(super) const STYLE_PROPS: &[&str] = &[];

// Getter range 800..=861 and setter range 1000..=1061 must cover the table.
#[cfg(feature = "native-vm")]
const _: () = assert!(NATIVE_ACCESSORS <= 62);
#[cfg(feature = "native-vm")]
const _: () = assert!(megi_css::properties::STYLE_PROPERTIES.len() >= NATIVE_ACCESSORS);

/// Dashed CSS name of a native accessor id (`800..=861` reads,
/// `1000..=1061` writes).
fn native_property(id: u16) -> &'static str {
    #[cfg(feature = "native-vm")]
    {
        let index = if id >= STYLE_SET_BASE {
            (id - STYLE_SET_BASE) as usize
        } else {
            (id - 800) as usize
        };
        megi_css::properties::STYLE_PROPERTIES[index].dashed_name
    }
    #[cfg(not(feature = "native-vm"))]
    {
        let _ = id;
        ""
    }
}

/// One parsed declaration: dashed name, value (priority stripped), flag.
type Decl = (String, String, bool);

fn style_prop_kebab(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    for ch in camel.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// JS property name to dashed CSS name (CSSOM section 6.5): the canonical
/// metadata table resolves known names (`cssFloat` -> `float`,
/// `webkitMaskImage` -> `-webkit-mask-image`), vendor prefixes gain a leading
/// dash, already-dashed names are lowercased and custom (`--x`) names pass
/// through unchanged (custom names keep their case).
pub(super) fn style_name_to_dashed(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_owned();
    }
    #[cfg(feature = "native-vm")]
    {
        if let Some(dashed) = megi_css::properties::style_property_for(name) {
            return dashed.to_owned();
        }
    }
    if name == "cssFloat" {
        return "float".to_owned();
    }
    if name.contains('-') {
        return name.to_ascii_lowercase();
    }
    let kebab = style_prop_kebab(name);
    for prefix in ["webkit", "moz", "ms", "o"] {
        if let Some(rest) = name.strip_prefix(prefix)
            && rest.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        {
            return format!("-{kebab}");
        }
    }
    kebab
}

/// Normalizes a dashed property name for storage: standard names are
/// ASCII-lowercased; custom properties (`--x`) are case-sensitive.
fn normalize_dashed(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.starts_with("--") {
        trimmed.to_owned()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

/// Whether a declaration value may be stored (CSSOM section 6.3.2: values
/// containing `;`, `{` or `}` would corrupt the serialized attribute).
fn valid_value(value: &str) -> bool {
    !value.contains([';', '{', '}'])
}

/// Splits a trailing `!important` (any case, optional inner space) off a
/// declaration value, returning (value, important).
fn split_priority(value: &str) -> (String, bool) {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_suffix("!important") {
        let cut = stripped.len();
        return (trimmed[..cut].trim_end().to_owned(), true);
    }
    (trimmed.to_owned(), false)
}

fn parse_decls(raw: &str) -> Vec<Decl> {
    raw.split(';')
        .filter_map(|part| {
            let (k, v) = part.split_once(':')?;
            let k = normalize_dashed(k);
            if k.is_empty() {
                return None;
            }
            let (v, important) = split_priority(v);
            Some((k, v, important))
        })
        .collect()
}

/// Serializes declarations with trailing semicolons (the form
/// `getAttribute('style')` shows after style-object writes).
fn serialize_decls(decls: &[Decl]) -> String {
    if decls.is_empty() {
        return String::new();
    }
    let mut css = decls
        .iter()
        .map(|(k, v, important)| {
            if *important {
                format!("{k}: {v} !important")
            } else {
                format!("{k}: {v}")
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    css.push(';');
    css
}

fn read_decls(doc: &mut Document, nid: NodeId) -> Vec<Decl> {
    let raw = {
        let element = doc.try_node(nid).and_then(|n| n.as_element());
        element
            .and_then(|e| e.get_attribute(doc, "style"))
            .unwrap_or_default()
    };
    parse_decls(&raw)
}

fn write_decls(doc: &mut Document, nid: NodeId, decls: &[Decl]) {
    let css = serialize_decls(decls);
    set_attr(doc, nid, "style", &css);
}

/// Sets one declaration by dashed name; empty values remove it, invalid
/// values (containing `;`/`{`/`}`) leave the declaration list untouched
/// so the serialized attribute is not rewritten. Returns whether the
/// list changed (callers skip the attribute write otherwise).
fn set_decl(decls: &mut Vec<Decl>, property: &str, raw_value: &str, priority_arg: bool) -> bool {
    let (value, parsed_important) = split_priority(raw_value);
    if !value.is_empty() && !valid_value(&value) {
        return false;
    }
    let existed = decls.iter().any(|(k, _, _)| k == property);
    decls.retain(|(k, _, _)| k != property);
    if value.is_empty() {
        return existed;
    }
    decls.push((property.to_owned(), value, parsed_important || priority_arg));
    true
}

fn find_decl<'a>(decls: &'a [Decl], property: &str) -> Option<&'a Decl> {
    decls.iter().rev().find(|(k, _, _)| k == property)
}

pub(super) fn handle_style(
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
    let mut decls = read_decls(&mut guard, nid);
    match id {
        613 => Value::Int(decls.len() as i32),
        1111 => {
            // CSSOM 6.6.1 item(index): null outside [0, length).
            let raw = args.first().map_or(0, |v| v.to_i32(heap));
            if raw < 0 {
                return Value::Null;
            }
            match decls.get(raw as usize) {
                Some((k, _, _)) => Value::Str(heap.intern(k)),
                None => Value::Null,
            }
        }
        800..=861 => {
            let property = native_property(id);
            let found = find_decl(&decls, property).map_or("", |(_, v, _)| v.as_str());
            Value::Str(heap.intern(found))
        }
        1000..=1061 => {
            let property = native_property(id);
            let value = args.first().map_or_else(String::new, |v| v.format(heap));
            if set_decl(&mut decls, property, &value, false) {
                write_decls(&mut guard, nid, &decls);
            }
            Value::Undefined
        }
        501 | 503 | 505 | 507 | 509 | 511 => {
            let property = match id {
                501 => "background-color",
                503 => "color",
                505 => "width",
                507 => "height",
                509 => "display",
                _ => "opacity",
            };
            let found = find_decl(&decls, property).map_or("", |(_, v, _)| v.as_str());
            Value::Str(heap.intern(found))
        }
        502 | 504 | 506 | 508 | 510 | 512 => {
            let property = match id {
                502 => "background-color",
                504 => "color",
                506 => "width",
                508 => "height",
                510 => "display",
                _ => "opacity",
            };
            let value = args.first().map_or_else(String::new, |v| v.format(heap));
            if set_decl(&mut decls, property, &value, false) {
                write_decls(&mut guard, nid, &decls);
            }
            Value::Undefined
        }
        371 => {
            let prop = normalize_dashed(&args.first().map_or_else(String::new, |v| v.format(heap)));
            let found = find_decl(&decls, &prop).map_or("", |(_, v, _)| v.as_str());
            Value::Str(heap.intern(found))
        }
        1110 => {
            let prop = normalize_dashed(&args.first().map_or_else(String::new, |v| v.format(heap)));
            let priority = find_decl(&decls, &prop).is_some_and(|(_, _, important)| *important);
            Value::Str(heap.intern(if priority { "important" } else { "" }))
        }
        372 => {
            let prop = normalize_dashed(&args.first().map_or_else(String::new, |v| v.format(heap)));
            let val = args.get(1).map_or_else(String::new, |v| v.format(heap));
            let priority = args
                .get(2)
                .is_some_and(|v| v.format(heap).trim().eq_ignore_ascii_case("important"));
            if !prop.is_empty() && set_decl(&mut decls, &prop, &val, priority) {
                write_decls(&mut guard, nid, &decls);
            }
            Value::Undefined
        }
        373 => {
            let prop = normalize_dashed(&args.first().map_or_else(String::new, |v| v.format(heap)));
            let old = find_decl(&decls, &prop).map_or_else(String::new, |(_, v, _)| v.clone());
            decls.retain(|(k, _, _)| k != &prop);
            write_decls(&mut guard, nid, &decls);
            Value::Str(heap.intern(&old))
        }
        374 => Value::Str(heap.intern(&serialize_decls(&decls))),
        375 => {
            let css = args.first().map_or_else(String::new, |v| v.format(heap));
            let parsed = parse_decls(&css);
            let css = serialize_decls(&parsed);
            set_attr(&mut guard, nid, "style", &css);
            Value::Undefined
        }
        _ => Value::Undefined,
    }
}

/// Dynamic read for arbitrary style property names (dashed, camelCase,
/// vendor-prefixed, custom, or numeric index). Returns `None` when the
/// name cannot be a style property (caller falls back to undefined).
pub(super) fn style_dynamic_get(
    doc: &Arc<Mutex<Document>>,
    heap: &mut Heap,
    nid: NodeId,
    name: &str,
) -> Option<Value> {
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    let decls = read_decls(&mut guard, nid);
    if let Ok(index) = name.parse::<usize>()
        && name == index.to_string()
    {
        let found = decls.get(index).map_or("", |(k, _, _)| k.as_str());
        return Some(Value::Str(heap.intern(found)));
    }
    let dashed = style_name_to_dashed(name);
    let found = find_decl(&decls, &dashed).map_or("", |(_, v, _)| v.as_str());
    Some(Value::Str(heap.intern(found)))
}

/// Dynamic write for arbitrary style property names. Returns false when
/// the name/value cannot be a declaration (caller writes a plain prop).
pub(super) fn style_dynamic_set(
    doc: &Arc<Mutex<Document>>,
    nid: NodeId,
    name: &str,
    value: &str,
) -> bool {
    if name.parse::<usize>().is_ok_and(|i| name == i.to_string()) {
        return false;
    }
    let dashed = style_name_to_dashed(name);
    let (value_trimmed, _) = split_priority(value);
    if !value_trimmed.is_empty() && !valid_value(&value_trimmed) {
        return false;
    }
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    let mut decls = read_decls(&mut guard, nid);
    if set_decl(&mut decls, &dashed, value, false) {
        write_decls(&mut guard, nid, &decls);
    }
    true
}

pub(super) fn set_attr(doc: &mut Document, nid: NodeId, name: &str, value: &str) {
    let attr = Attribute::new(doc.name_pool_mut(), name, value);
    doc.set_attribute(nid, attr, true);
}

/// HTML §3.2.6.6: DOMStringMap property names use camelCase over `data-*`
/// attributes; this converts a JS property name to its attribute name.
fn dataset_attr_name(name: &str) -> String {
    let mut attr = String::with_capacity(name.len() + 5);
    attr.push_str("data-");
    for ch in name.chars() {
        if ch.is_ascii_uppercase() {
            attr.push('-');
            attr.push(ch.to_ascii_lowercase());
        } else {
            attr.push(ch);
        }
    }
    attr
}

/// HTML §3.2.6.6: converts a `data-*` attribute name to its DOMStringMap
/// camelCase property name.
fn dataset_property_name(attr: &str) -> Option<String> {
    let rest = attr.strip_prefix("data-")?;
    let mut name = String::with_capacity(rest.len());
    let mut chars = rest.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '-'
            && let Some(&next) = chars.peek()
            && next.is_ascii_lowercase()
        {
            name.push(next.to_ascii_uppercase());
            chars.next();
            continue;
        }
        name.push(ch);
    }
    Some(name)
}

pub(super) fn dataset_snapshot(heap: &mut Heap, doc: &Arc<Mutex<Document>>, nid: NodeId) -> Value {
    let entries: Vec<(String, String)> = {
        let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(el) = guard.try_node(nid).and_then(|node| node.as_element()) else {
            return Value::Undefined;
        };
        el.attribute_names(&guard)
            .into_iter()
            .filter_map(|attr| {
                let name = dataset_property_name(&attr)?;
                let value = el.get_attribute(&guard, &attr)?;
                Some((name, value))
            })
            .collect()
    };
    let obj = heap.alloc_object(None);
    let node_key = heap.intern("__node");
    heap.set_prop(obj, node_key, Value::from_f64(f64::from(nid.get())));
    heap.set_enumerable(obj, node_key, false);
    let marker_key = heap.intern("__megiDataset");
    heap.set_prop(obj, marker_key, Value::Bool(true));
    heap.set_enumerable(obj, marker_key, false);
    for (name, value) in entries {
        let key = heap.intern(&name);
        let value = Value::Str(heap.intern(&value));
        heap.set_prop(obj, key, value);
    }
    Value::Obj(obj)
}

pub(super) fn dataset_dynamic_get(
    doc: &Arc<Mutex<Document>>,
    heap: &mut Heap,
    nid: NodeId,
    name: &str,
) -> Option<Value> {
    let attr = dataset_attr_name(name);
    let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    let el = guard.try_node(nid).and_then(|node| node.as_element())?;
    el.get_attribute(&guard, &attr)
        .map(|value| Value::Str(heap.intern(&value)))
}

/// Removes the data-* attribute behind a delete on the dataset map.
pub(super) fn dataset_dynamic_delete(
    doc: &Arc<Mutex<Document>>,
    nid: NodeId,
    name: &str,
) -> bool {
    let attr = dataset_attr_name(name);
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    guard.remove_attribute(nid, &attr);
    true
}

pub(super) fn dataset_dynamic_set(
    doc: &Arc<Mutex<Document>>,
    nid: NodeId,
    name: &str,
    value: &str,
) -> bool {
    let attr = dataset_attr_name(name);
    let mut guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
    if guard
        .try_node(nid)
        .and_then(|node| node.as_element())
        .is_none()
    {
        return false;
    }
    set_attr(&mut guard, nid, &attr, value);
    true
}
