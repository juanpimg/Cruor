//! Document-level attribute operations.
//!
//! Attribute names are interned [`NameId`](crate::NameId)s, so name-based
//! matching needs the owning document's name pool. These helpers keep the
//! pool borrow and the node borrow sequential (read to resolve, then mutate),
//! which the two-borrow `ElementData` methods cannot do through
//! `Document::node_mut`.

use crate::{Attribute, Document, MAX_ATTRIBUTE_VALUE_BYTES, MAX_ATTRIBUTES_PER_ELEMENT, NodeId};

impl Document {
    /// Looks up an attribute value by qualified name (DOM `getAttribute`).
    pub fn get_attribute(&self, node: NodeId, name: &str) -> Option<String> {
        self.node(node).as_element()?.get_attribute(self, name)
    }

    /// Whether `node` carries an attribute with qualified name `name`.
    pub fn has_attribute(&self, node: NodeId, name: &str) -> bool {
        self.node(node)
            .as_element()
            .is_some_and(|element| element.has_attribute(self, name))
    }

    /// Sets an attribute on `node` (HTML duplicate rules; `overwrite` updates
    /// an existing slot). Returns `true` when a new attribute was inserted.
    ///
    /// Applies the same anti-DoS caps as the parser:
    /// [`MAX_ATTRIBUTES_PER_ELEMENT`] and [`MAX_ATTRIBUTE_VALUE_BYTES`].
    pub fn set_attribute(&mut self, node: NodeId, attr: Attribute, overwrite: bool) -> bool {
        let position = self
            .node(node)
            .as_element()
            .and_then(|element| element.attribute_match_position(self, &attr));
        match position {
            Some(position) => {
                if overwrite {
                    if attr.value_str().len() > MAX_ATTRIBUTE_VALUE_BYTES {
                        return false;
                    }
                    if let Some(element) = self.node_mut(node).as_element_mut() {
                        element.attributes[position].value = attr.value;
                    }
                }
                false
            }
            None => {
                if attr.value_str().len() > MAX_ATTRIBUTE_VALUE_BYTES {
                    return false;
                }
                let Some(element) = self.node_mut(node).as_element_mut() else {
                    return false;
                };
                if element.attributes.len() >= MAX_ATTRIBUTES_PER_ELEMENT {
                    return false;
                }
                element.attributes.push(attr);
                true
            }
        }
    }

    /// Removes the attribute with qualified name `name`, returning its
    /// previous value (DOM `removeAttribute`).
    pub fn remove_attribute(&mut self, node: NodeId, name: &str) -> Option<String> {
        let position = self
            .node(node)
            .as_element()?
            .attribute_position(self, name)?;
        let element = self.node_mut(node).as_element_mut()?;
        Some(element.attributes.remove(position).value_str())
    }
}
