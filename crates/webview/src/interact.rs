//! DOM/form/JS interaction helpers for [`crate::WebView`].
//!
//! Translates host pointer clicks and keyboard input into DOM mutations
//! (focus, text editing, checkbox/radio/select state, form submission) and
//! structured [`HostDomEvent`]s dispatched through `megi-render`
//! (WHATWG HTML §4.10.5, §4.10.21, §4.10.22).

use megi_core::{Attribute, Document, NodeId};
use megi_css::Position;
use megi_layout::LayoutBox;

/// Cursor shape requested for a point over the rendered document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorKind {
    #[default]
    Default,
    Pointer,
    Text,
}

/// Result of dispatching a primary click at `(x, y)` in CSS pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClickOutcome {
    /// No document loaded or nothing changed.
    None,
    /// The DOM/frame updated in place (e.g. checkbox toggled, JS click ran).
    Updated,
    /// A text input or `<textarea>` now holds focus and accepts keyboard input.
    FocusedInput,
    /// User clicked an `<a href>`; the host decides whether to navigate here or in a new tab.
    NavigateLink(String),
    /// A form submission or JS `location` redirect navigated the WebView to this URL.
    Navigated(String),
}

/// Result of dispatching a key press to a focused page control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    /// No editable control was focused or the key was not handled.
    Ignored,
    /// The focused control's value or focus state changed and the frame re-rendered.
    Updated,
    /// Pressing `Enter` submitted a `<form>` or JS redirected the WebView.
    Navigated(String),
}

const FOCUS_ATTR: &str = "data-megi-focused";

/// Computes the scrollable overflow height of a laid-out document in CSS pixels.
pub(crate) fn scrollable_content_height(root: &LayoutBox) -> f32 {
    let mut max_bottom = 0.0f32;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.position, Position::Fixed) {
            continue;
        }
        let rect = node.dimensions.margin_box();
        max_bottom = max_bottom.max(rect.y + rect.height);
        for child in &node.children {
            stack.push(child);
        }
    }
    max_bottom.max(0.0)
}

/// Iterates all element `NodeId`s in document order without recursion.
pub(crate) fn all_elements(doc: &Document) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![doc.root()];
    while let Some(id) = stack.pop() {
        if doc.node(id).as_element().is_some() {
            out.push(id);
        }
        let children: Vec<NodeId> = doc.children_ids(id).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    out
}

pub(crate) fn is_text_input(doc: &Document, id: NodeId) -> bool {
    let Some(el) = doc.node(id).as_element() else {
        return false;
    };
    if doc.name_str(el.local_name) == "textarea" {
        return true;
    }
    if doc.name_str(el.local_name) != "input" {
        return false;
    }
    let ty = el
        .get_attribute(doc, "type")
        .unwrap_or_else(|| "text".to_owned())
        .trim()
        .to_ascii_lowercase();
    !matches!(
        ty.as_str(),
        "checkbox"
            | "radio"
            | "button"
            | "submit"
            | "reset"
            | "image"
            | "hidden"
            | "range"
            | "color"
            | "file"
    )
}

pub(crate) fn input_type(doc: &Document, id: NodeId) -> String {
    doc.node(id)
        .as_element()
        .and_then(|el| el.get_attribute(doc, "type"))
        .unwrap_or_else(|| "text".to_owned())
        .trim()
        .to_ascii_lowercase()
}

pub(crate) fn cursor_for_node(doc: &Document, start: NodeId) -> CursorKind {
    let mut cur = Some(start);
    while let Some(id) = cur {
        if let Some(el) = doc.node(id).as_element() {
            if is_text_input(doc, id) {
                return CursorKind::Text;
            }
            if matches!(
                doc.name_str(el.local_name),
                "a" | "button" | "select" | "input" | "label"
            ) || el.get_attribute(doc, "onclick").is_some()
                || el.get_attribute(doc, "role").as_deref() == Some("button")
            {
                return CursorKind::Pointer;
            }
        }
        cur = doc.node(id).parent;
    }
    CursorKind::Default
}

pub(crate) fn find_ancestor_tag(doc: &Document, start: NodeId, tags: &[&str]) -> Option<NodeId> {
    let mut cur = Some(start);
    while let Some(id) = cur {
        if let Some(el) = doc.node(id).as_element()
            && tags.contains(&doc.name_str(el.local_name))
        {
            return Some(id);
        }
        cur = doc.node(id).parent;
    }
    None
}

pub(crate) fn resolve_label_control(doc: &Document, label_id: NodeId) -> Option<NodeId> {
    if let Some(for_id) = doc
        .node(label_id)
        .as_element()
        .and_then(|el| el.get_attribute(doc, "for"))
        && !for_id.is_empty()
    {
        return doc.get_element_by_id(&for_id);
    }
    let mut stack: Vec<NodeId> = doc.children_ids(label_id).collect();
    while let Some(id) = stack.pop() {
        if let Some(el) = doc.node(id).as_element()
            && matches!(
                doc.name_str(el.local_name),
                "input" | "textarea" | "select" | "button"
            )
        {
            return Some(id);
        }
        let children: Vec<NodeId> = doc.children_ids(id).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    None
}

pub(crate) fn find_focused(doc: &Document) -> Option<NodeId> {
    all_elements(doc).into_iter().find(|&id| {
        doc.node(id)
            .as_element()
            .is_some_and(|el| el.get_attribute(doc, FOCUS_ATTR).is_some())
    })
}

pub(crate) fn set_focus_marker(doc: &mut Document, target: Option<NodeId>) {
    for id in all_elements(doc) {
        doc.remove_attribute(id, FOCUS_ATTR);
    }
    if let Some(id) = target {
        let attr = Attribute::new(doc.name_pool_mut(), FOCUS_ATTR, "true");
        doc.set_attribute(id, attr, true);
    }
}

pub(crate) fn toggle_checkbox(doc: &mut Document, id: NodeId) {
    if doc.has_attribute(id, "checked") {
        doc.remove_attribute(id, "checked");
    } else {
        let attr = Attribute::new(doc.name_pool_mut(), "checked", "");
        doc.set_attribute(id, attr, true);
    }
}

pub(crate) fn select_radio(doc: &mut Document, target: NodeId) {
    let name = doc
        .node(target)
        .as_element()
        .and_then(|el| el.get_attribute(doc, "name"));
    if let Some(group) = name
        && !group.is_empty()
    {
        let form = find_ancestor_tag(doc, target, &["form"]);
        for id in all_elements(doc) {
            let same_group = doc.node(id).as_element().is_some_and(|el| {
                doc.name_str(el.local_name) == "input"
                    && input_type(doc, id) == "radio"
                    && el.get_attribute(doc, "name").as_deref() == Some(group.as_str())
            });
            if same_group && find_ancestor_tag(doc, id, &["form"]) == form {
                doc.remove_attribute(id, "checked");
            }
        }
    }
    let checked = Attribute::new(doc.name_pool_mut(), "checked", "");
    doc.set_attribute(target, checked, true);
}

pub(crate) fn cycle_select(doc: &mut Document, select_id: NodeId) -> bool {
    let mut options = Vec::new();
    let mut stack: Vec<NodeId> = doc.children_ids(select_id).collect();
    stack.reverse();
    while let Some(id) = stack.pop() {
        if doc
            .node(id)
            .as_element()
            .is_some_and(|el| doc.name_str(el.local_name) == "option")
        {
            options.push(id);
        } else {
            let children: Vec<NodeId> = doc.children_ids(id).collect();
            for child in children.into_iter().rev() {
                stack.push(child);
            }
        }
    }
    if options.is_empty() {
        return false;
    }
    let current = options
        .iter()
        .position(|&id| {
            doc.node(id)
                .as_element()
                .is_some_and(|el| el.get_attribute(doc, "selected").is_some())
        })
        .unwrap_or(0);
    let next = (current + 1) % options.len();
    for (idx, &opt_id) in options.iter().enumerate() {
        if idx == next {
            let selected = Attribute::new(doc.name_pool_mut(), "selected", "");
            doc.set_attribute(opt_id, selected, true);
        } else {
            doc.remove_attribute(opt_id, "selected");
        }
    }
    true
}

pub(crate) fn append_text(doc: &mut Document, id: NodeId, text: &str) -> bool {
    let Some(tag) = doc.node(id).as_element().map(|el| el.local_name) else {
        return false;
    };
    if doc.name_str(tag) == "input" {
        let mut val = doc
            .node(id)
            .as_element()
            .and_then(|el| el.get_attribute(doc, "value"))
            .unwrap_or_default();
        val.push_str(text);
        let value = Attribute::new(doc.name_pool_mut(), "value", val);
        doc.set_attribute(id, value, true);
        return true;
    } else if doc.name_str(tag) == "textarea" {
        let mut current = doc.text_content(id);
        current.push_str(text);
        replace_element_text(doc, id, &current);
        return true;
    }
    false
}

pub(crate) fn backspace_text(doc: &mut Document, id: NodeId) -> bool {
    let Some(tag) = doc.node(id).as_element().map(|el| el.local_name) else {
        return false;
    };
    if doc.name_str(tag) == "input" {
        let mut val = doc
            .node(id)
            .as_element()
            .and_then(|el| el.get_attribute(doc, "value"))
            .unwrap_or_default();
        if val.pop().is_none() {
            return false;
        }
        let value = Attribute::new(doc.name_pool_mut(), "value", val);
        doc.set_attribute(id, value, true);
        return true;
    } else if doc.name_str(tag) == "textarea" {
        let mut current = doc.text_content(id);
        if current.pop().is_none() {
            return false;
        }
        replace_element_text(doc, id, &current);
        return true;
    }
    false
}

fn replace_element_text(doc: &mut Document, parent: NodeId, value: &str) {
    let children: Vec<NodeId> = doc.children_ids(parent).collect();
    for child in children {
        doc.remove_node(child);
    }
    let text_id = doc.create_text_node(value);
    doc.append_child(parent, text_id);
}

pub(crate) fn reset_form(doc: &mut Document, form_id: NodeId) {
    for id in all_elements(doc) {
        if find_ancestor_tag(doc, id, &["form"]) != Some(form_id) {
            continue;
        }
        if is_text_input(doc, id) {
            let tag = doc.node(id).as_element().map(|el| el.local_name);
            if tag.is_some_and(|t| doc.name_str(t) == "input") {
                let value = Attribute::new(doc.name_pool_mut(), "value", "");
                doc.set_attribute(id, value, true);
            } else if tag.is_some_and(|t| doc.name_str(t) == "textarea") {
                replace_element_text(doc, id, "");
            }
        } else if matches!(input_type(doc, id).as_str(), "checkbox" | "radio") {
            doc.remove_attribute(id, "checked");
        }
    }
}
