//! One-pass collection of document metadata needed before styling and scripting:
//! `<base href>`, `<meta http-equiv="Content-Security-Policy">` and media nodes.
//!
//! The scripting stage used to walk the whole DOM three times (`find_base_url`,
//! `document_csp`, `has_media_elements`), each traversal allocating a
//! `Document::descendants` snapshot. Fusing the three into one allocation-free
//! pre-order visitor keeps the exact order, warnings and fallback semantics of
//! the separate helpers while paying a single traversal.

use megi_core::{Document, Namespace, NodeId};
use megi_net::Url;
use megi_net::csp::ContentSecurityPolicy;

/// Metadata collected from the pre-script document in one DOM traversal.
pub(crate) struct DocumentMeta {
    /// Resolved first `<base href>` (invalid values fall back to the document URL).
    pub(crate) base_url: Option<Url>,
    pub(crate) base_warnings: Vec<String>,
    pub(crate) csp: Option<ContentSecurityPolicy>,
    /// `<video>`/`<audio>` nodes in document order.
    pub(crate) media_nodes: Vec<NodeId>,
}

/// Collects base URL, CSP and media nodes in pre-order.
pub(crate) fn scan_document_meta(
    document: &Document,
    document_url: &Url,
    headers: &[(String, String)],
) -> DocumentMeta {
    let mut base_url = None;
    let mut base_done = false;
    let mut base_warnings = Vec::new();
    let mut combined = ContentSecurityPolicy::from_headers(headers).unwrap_or_default();
    let mut media_nodes = Vec::new();
    crate::stylesheets::visit_nodes_in_document_order(document, |node_id| {
        let Some(element) = document.node(node_id).as_element() else {
            return true;
        };
        let name = document.name_str(element.local_name);
        // Media detection historically matches any namespace and exact lowercase
        // names; keep that predicate before the HTML-only base/CSP checks.
        if name == "video" || name == "audio" {
            media_nodes.push(node_id);
        }
        if element.namespace != Namespace::Html {
            return true;
        }
        if !base_done && name.eq_ignore_ascii_case("base") {
            if let Some(href) = element.get_attribute(document, "href") {
                base_done = true;
                if !href.trim().is_empty() {
                    base_url = Some(match document_url.join(href.trim()) {
                        Ok(base) => base,
                        Err(error) => {
                            base_warnings
                                .push(format!("ignoring invalid <base href=\"{href}\">: {error}"));
                            document_url.clone()
                        }
                    });
                }
            }
        } else if name.eq_ignore_ascii_case("meta") {
            let is_csp = element
                .get_attribute(document, "http-equiv")
                .is_some_and(|equiv| equiv.trim().eq_ignore_ascii_case("content-security-policy"));
            if is_csp && let Some(content) = element.get_attribute(document, "content") {
                let parsed = ContentSecurityPolicy::parse(&content);
                if !parsed.is_empty() {
                    combined.merge(parsed);
                }
            }
        }
        true
    });
    DocumentMeta {
        base_url,
        base_warnings,
        csp: (!combined.is_empty()).then_some(combined),
        media_nodes,
    }
}
