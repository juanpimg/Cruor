//! Scope checks and implied end tags (§13.2.4.2).

use crate::fast_hash::FastMap;
use megi_core::{Namespace, NodeId};

use super::*;

impl TreeBuilder {
    /// Checks whether an HTML element with `target_name` is in the specific scope defined
    /// by `scope_list` and optional `extra_html_tags` (§13.2.4.2).
    pub fn has_element_in_specific_scope(
        &self,
        target_name: &str,
        scope_list: &[(&str, Namespace)],
        extra_html_tags: &[&str],
    ) -> bool {
        // Anti-quadratic fast path (audit finding F2): if no element with this tag name is
        // open at all, no scan can find one. This is the common case for `close_p_element`
        // checks, `</p>`, `</div>`-style end tags, etc.; it keeps per-token cost O(1)
        // instead of O(stack depth).
        if self.open_html_count(target_name) == 0 {
            return false;
        }
        for &node_id in self.open_elements.iter().rev() {
            let Some(el) = self.doc.node(node_id).as_element() else {
                continue;
            };
            if el.namespace == Namespace::Html && el.local_name == target_name {
                return true;
            }
            if scope_list
                .iter()
                .any(|&(s_name, s_ns)| el.namespace == s_ns && el.local_name == s_name)
            {
                return false;
            }
            if el.namespace == Namespace::Html && extra_html_tags.contains(&el.local_name.as_str())
            {
                return false;
            }
        }
        false
    }

    pub(super) fn has_html_element_in_scope_extra(
        &self,
        target_name: &str,
        extra_html_tags: &[&str],
    ) -> bool {
        if self.open_html_count(target_name) == 0 {
            return false;
        }
        for &node_id in self.open_elements.iter().rev() {
            let Some(el) = self.doc.node(node_id).as_element() else {
                continue;
            };
            if el.namespace == Namespace::Html && el.local_name == target_name {
                return true;
            }
            if is_default_scope_boundary(el.namespace, &el.local_name) {
                return false;
            }
            if el.namespace == Namespace::Html && extra_html_tags.contains(&el.local_name.as_str())
            {
                return false;
            }
        }
        false
    }

    pub fn has_element_in_scope(&self, target_name: &str) -> bool {
        self.has_html_element_in_scope_extra(target_name, &[])
    }

    pub fn has_node_in_scope(&self, target_node: NodeId) -> bool {
        // Fast path: a node that is not on the stack cannot be in scope.
        if !self.open_ids.contains(&target_node) {
            return false;
        }
        for &node_id in self.open_elements.iter().rev() {
            if node_id == target_node {
                return true;
            }
            if let Some(el) = self.doc.node(node_id).as_element()
                && is_default_scope_boundary(el.namespace, &el.local_name)
            {
                return false;
            }
        }
        false
    }

    pub fn has_element_in_button_scope(&self, target_name: &str) -> bool {
        self.has_html_element_in_scope_extra(target_name, &["button"])
    }

    pub fn has_element_in_list_item_scope(&self, target_name: &str) -> bool {
        self.has_html_element_in_scope_extra(target_name, &["ol", "ul"])
    }

    pub fn has_element_in_table_scope(&self, target_name: &str) -> bool {
        if self.open_html_count(target_name) == 0 {
            return false;
        }
        for &node_id in self.open_elements.iter().rev() {
            let Some(el) = self.doc.node(node_id).as_element() else {
                continue;
            };
            if el.namespace == Namespace::Html && el.local_name == target_name {
                return true;
            }
            if el.namespace == Namespace::Html
                && matches!(el.local_name.as_str(), "html" | "table" | "template")
            {
                return false;
            }
        }
        false
    }

    pub fn has_table_body_in_table_scope(&self) -> bool {
        self.has_element_in_table_scope("tbody")
            || self.has_element_in_table_scope("thead")
            || self.has_element_in_table_scope("tfoot")
    }

    pub fn generate_implied_end_tags(&mut self, except: Option<&str>) {
        while let Some(curr) = self.current_node() {
            let should_pop = self.doc.node(curr).as_element().is_some_and(|el| {
                el.namespace == Namespace::Html
                    && is_implied_end_tag_element(&el.local_name)
                    && Some(el.local_name.as_str()) != except
            });
            if should_pop {
                self.pop_open_element();
            } else {
                break;
            }
        }
    }

    pub fn close_p_element(&mut self) {
        self.generate_implied_end_tags(Some("p"));
        while let Some(node_id) = self.pop_open_element() {
            if self.node_in_html(node_id, "p") {
                break;
            }
        }
    }
}

/// O(1) membership set for the stack of open elements. Node arena slots are
/// dense and bounded, so a byte flag per slot avoids hashing a NodeId on every
/// open/close tag while keeping the same API as the previous `FastSet`.
#[derive(Default)]
pub(crate) struct OpenNodeSet {
    flags: Vec<u8>,
    slot_zero: bool,
    count: usize,
}

impl OpenNodeSet {
    #[inline]
    fn slot(id: NodeId) -> Option<usize> {
        let index = id.index();
        (index != usize::MAX).then_some(index)
    }

    #[inline]
    pub(crate) fn insert(&mut self, id: NodeId) -> bool {
        let Some(index) = Self::slot(id) else {
            let inserted = !self.slot_zero;
            if inserted {
                self.slot_zero = true;
                self.count += 1;
            }
            return inserted;
        };
        if index >= self.flags.len() {
            self.flags.resize(index + 1, 0);
        }
        if self.flags[index] == 0 {
            self.flags[index] = 1;
            self.count += 1;
            true
        } else {
            false
        }
    }

    #[inline]
    pub(crate) fn remove(&mut self, id: &NodeId) -> bool {
        let Some(index) = Self::slot(*id) else {
            let removed = self.slot_zero;
            if removed {
                self.slot_zero = false;
                self.count -= 1;
            }
            return removed;
        };
        if index < self.flags.len() && self.flags[index] != 0 {
            self.flags[index] = 0;
            self.count -= 1;
            true
        } else {
            false
        }
    }

    #[inline]
    pub(crate) fn contains(&self, id: &NodeId) -> bool {
        match Self::slot(*id) {
            Some(index) => self.flags.get(index).is_some_and(|&flag| flag != 0),
            None => self.slot_zero,
        }
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.count
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub(crate) fn clear(&mut self) {
        if self.count != 0 {
            self.flags.fill(0);
            self.slot_zero = false;
            self.count = 0;
        }
    }
}

const HOT_HTML_TAG_COUNT: usize = 64;

/// Compiles the hot HTML tag names to dense counter slots; all other names use
/// the fallback map, so arbitrary/custom elements keep exact counts.
fn hot_html_tag_index(name: &str) -> Option<usize> {
    Some(match name {
        "html" => 0,
        "head" => 1,
        "body" => 2,
        "div" => 3,
        "span" => 4,
        "a" => 5,
        "p" => 6,
        "img" => 7,
        "table" => 8,
        "tbody" => 9,
        "thead" => 10,
        "tfoot" => 11,
        "tr" => 12,
        "td" => 13,
        "th" => 14,
        "script" => 15,
        "style" => 16,
        "link" => 17,
        "meta" => 18,
        "input" => 19,
        "button" => 20,
        "form" => 21,
        "label" => 22,
        "select" => 23,
        "option" => 24,
        "li" => 25,
        "ul" => 26,
        "ol" => 27,
        "br" => 28,
        "hr" => 29,
        "h1" => 30,
        "h2" => 31,
        "h3" => 32,
        "h4" => 33,
        "h5" => 34,
        "h6" => 35,
        "b" => 36,
        "i" => 37,
        "em" => 38,
        "strong" => 39,
        "small" => 40,
        "code" => 41,
        "pre" => 42,
        "nav" => 43,
        "header" => 44,
        "footer" => 45,
        "section" => 46,
        "article" => 47,
        "main" => 48,
        "aside" => 49,
        "title" => 50,
        "textarea" => 51,
        "template" => 52,
        "iframe" => 53,
        "canvas" => 54,
        "video" => 55,
        "audio" => 56,
        "source" => 57,
        "col" => 58,
        "colgroup" => 59,
        "caption" => 60,
        "dl" => 61,
        "dt" => 62,
        "dd" => 63,
        _ => return None,
    })
}

/// Open HTML-namespace element counts: dense array for the hot tags, map
/// fallback for any other local name (custom elements, rare tags).
pub(crate) struct OpenHtmlCounts {
    hot: [u32; HOT_HTML_TAG_COUNT],
    other: FastMap<String, u32>,
}

impl Default for OpenHtmlCounts {
    fn default() -> Self {
        Self {
            hot: [0; HOT_HTML_TAG_COUNT],
            other: FastMap::default(),
        }
    }
}

#[cfg(test)]
const HOT_HTML_TAGS: [&str; HOT_HTML_TAG_COUNT] = [
    "html", "head", "body", "div", "span", "a", "p", "img", "table", "tbody", "thead", "tfoot",
    "tr", "td", "th", "script", "style", "link", "meta", "input", "button", "form", "label",
    "select", "option", "li", "ul", "ol", "br", "hr", "h1", "h2", "h3", "h4", "h5", "h6", "b", "i",
    "em", "strong", "small", "code", "pre", "nav", "header", "footer", "section", "article",
    "main", "aside", "title", "textarea", "template", "iframe", "canvas", "video", "audio",
    "source", "col", "colgroup", "caption", "dl", "dt", "dd",
];

impl OpenHtmlCounts {
    #[inline]
    pub(crate) fn get(&self, name: &str) -> u32 {
        match hot_html_tag_index(name) {
            Some(index) => self.hot[index],
            None => self.other.get(name).copied().unwrap_or(0),
        }
    }

    #[inline]
    pub(crate) fn increment(&mut self, name: &str) {
        match hot_html_tag_index(name) {
            Some(index) => self.hot[index] += 1,
            None => *self.other.entry(name.to_owned()).or_insert(0) += 1,
        }
    }

    #[inline]
    pub(crate) fn decrement(&mut self, name: &str) {
        match hot_html_tag_index(name) {
            Some(index) => self.hot[index] = self.hot[index].saturating_sub(1),
            None => {
                if let Some(count) = self.other.get_mut(name) {
                    *count = count.saturating_sub(1);
                }
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.hot = [0; HOT_HTML_TAG_COUNT];
        self.other.clear();
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.hot.iter().all(|&count| count == 0) && self.other.values().all(|&count| count == 0)
    }

    #[cfg(test)]
    pub(crate) fn active_counts(&self) -> std::collections::HashMap<String, u32> {
        let mut active = std::collections::HashMap::new();
        for (index, &name) in HOT_HTML_TAGS.iter().enumerate() {
            let count = self.hot[index];
            if count > 0 {
                active.insert(name.to_owned(), count);
            }
        }
        for (name, &count) in &self.other {
            if count > 0 {
                active.insert(name.clone(), count);
            }
        }
        active
    }
}
