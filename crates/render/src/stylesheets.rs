//! HTML DOM traversal helpers for the render pipeline: `<base href>` and stylesheet
//! collection (`<style>` elements and `<link rel="stylesheet">`).
//!
//! ## Scope
//!
//! - Only the **first** `<base href>` in document order is honored (WHATWG HTML
//!   §4.2.3), resolved against the document URL.
//! - `<style>` text content is collected in document order together with its `media`
//!   attribute.
//! - `<link>` is collected only when `rel` contains the `stylesheet` keyword (alternate
//!   style sheets are ignored); `media` is evaluated against the real viewport with
//!   [`megi_css::parse_media_query_list`] + [`megi_css::evaluate_media`] and non-matching sheets are
//!   skipped (counted as media-skipped, not as external sheets).
//! - `@import` inside author CSS is handled by `crate::lib`'s style collection (this
//!   module only returns the top-level sources).
//! - `style=""` attributes are handled later by the CSS cascade, not here.

use megi_core::Document;
use megi_css::{MediaContext, evaluate_media, parse_media_query_list};
use megi_net::Url;

use crate::error::RenderError;

#[path = "stylesheets_helpers.rs"]
mod helpers;
pub(crate) use helpers::visit_nodes_in_document_order;
use helpers::{attr, html_element, text_content};

/// Maximum number of stylesheet sources collected from one document (#1214).
const MAX_STYLESHEET_SOURCES: usize = 1024;

/// One author stylesheet source in document order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CssSource {
    /// Inline `<style>` element contents, its `media` attribute value (empty = all),
    /// and its optional `nonce` attribute (CSP `style-src 'nonce-…'`).
    Inline {
        text: String,
        media: String,
        nonce: Option<String>,
        /// Shadow tree origin when the `<style>` lives inside a shadow root.
        shadow: Option<megi_css::ShadowContext>,
    },
    /// External `<link rel="stylesheet">` URL (resolved against `<base>`), its `media`
    /// attribute value (empty = all), whether `crossorigin` was specified (no-cors mode),
    /// and its optional Subresource Integrity attribute (#1527).
    External {
        url: Url,
        media: String,
        crossorigin: bool,
        integrity: Option<String>,
        /// Shadow tree origin when the `<link>` lives inside a shadow root.
        shadow: Option<megi_css::ShadowContext>,
    },
}

/// Stylesheets collected from a document, plus non-fatal warnings.
#[derive(Clone, Debug, Default)]
pub struct CollectedStyles {
    /// Sources in document order (cascade order).
    pub sources: Vec<CssSource>,
    /// Non-fatal problems (invalid `<base>`/`href`, skipped media, ...).
    pub warnings: Vec<String>,
    /// Number of `<style>`/`<link media>` sources skipped because their media list does
    /// not match the render viewport.
    pub media_skipped: usize,
}

impl CollectedStyles {
    /// Number of external `<link rel="stylesheet">` sources (media-matched).
    pub fn external_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|source| matches!(source, CssSource::External { .. }))
            .count()
    }
}

/// Resolves the document base URL: the URL used for every relative resource.
///
/// The first `<base href>` in document order wins and is resolved against
/// `document_url`; an unparsable/empty `href` is reported as a warning and ignored.
pub fn find_base_url(doc: &Document, document_url: &Url) -> (Url, Vec<String>) {
    let mut warnings = Vec::new();
    let mut resolved = None;
    visit_nodes_in_document_order(doc, |node_id| {
        let Some(element) = html_element(doc, node_id) else {
            return true;
        };
        if !doc
            .name_str(element.local_name)
            .eq_ignore_ascii_case("base")
        {
            return true;
        }
        let Some(href) = attr(doc, element, "href") else {
            return true;
        };
        if href.trim().is_empty() {
            return false;
        }
        resolved = Some(match document_url.join(href.trim()) {
            Ok(base) => base,
            Err(error) => {
                warnings.push(format!("ignoring invalid <base href=\"{href}\">: {error}"));
                document_url.clone()
            }
        });
        false
    });
    (resolved.unwrap_or_else(|| document_url.clone()), warnings)
}

/// Evaluates a `media` attribute against the render viewport.
///
/// An absent/empty value matches everything; otherwise the full media query list is
/// parsed and evaluated (`screen` + viewport width/height/orientation). Features the CSS
/// engine does not model (`resolution`, `prefers-*`, `hover`, ...) evaluate to `false`
/// and are documented in [`crate::RenderOptions`].
pub fn media_matches(media: &str, context: &MediaContext) -> bool {
    if media.trim().is_empty() {
        return true;
    }
    let query_list = parse_media_query_list(media);
    evaluate_media(&query_list, context)
}

/// Collects inline and external stylesheets in document order, evaluating each source's
/// `media` attribute against `media` (the render viewport).
pub fn collect_stylesheets(
    doc: &Document,
    base_url: &Url,
    media: &MediaContext,
) -> CollectedStyles {
    let mut collected = CollectedStyles::default();
    let mut seen_external = std::collections::HashSet::new();

    let mut limit_warned = false;
    visit_nodes_in_document_order(doc, |node_id| {
        let Some(element) = html_element(doc, node_id) else {
            return true;
        };
        let name = doc.name_str(element.local_name);
        let is_style = name.eq_ignore_ascii_case("style");
        let is_link = !is_style && name.eq_ignore_ascii_case("link");
        // Bound collected sources (not the DOM walk) and report truncation (#1214).
        if collected.sources.len() >= MAX_STYLESHEET_SOURCES {
            if !limit_warned {
                collected.warnings.push(format!(
                    "stylesheet source limit of {MAX_STYLESHEET_SOURCES} exceeded; later sources ignored"
                ));
                limit_warned = true;
            }
            return true;
        }
        // Only stylesheet sources carry a meaningful `media` attribute: evaluating
        // it on every element would wrongly skip (and warn about) unrelated
        // elements such as `<meta media=...>` or `<source media=...>`.
        if !is_style && !is_link {
            return true;
        }
        let media_attr = attr(doc, element, "media").unwrap_or_default();
        if !media_matches(&media_attr, media) {
            // Counted, not warned: not applying a sheet whose media query excludes this
            // viewport is the outcome the author asked for (CSS Media Queries §3), and a
            // routine `media="print"` sheet would otherwise flag every page as degraded in
            // the real-site check, which treats any warning as a failure signal.
            collected.media_skipped += 1;
            return true;
        }
        if is_style {
            let nonce = attr(doc, element, "nonce");
            collected.sources.push(CssSource::Inline {
                text: text_content(doc, node_id),
                media: media_attr,
                nonce,
                shadow: None,
            });
        } else if is_link {
            let rel = attr(doc, element, "rel")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let relations: Vec<&str> = rel.split_ascii_whitespace().collect();
            if !relations.contains(&"stylesheet") || relations.contains(&"alternate") {
                return true;
            }
            let Some(href) = attr(doc, element, "href") else {
                return true;
            };
            if href.trim().is_empty() {
                return true;
            }
            match base_url.join(href.trim()) {
                Ok(url) => {
                    if seen_external.insert(url.cache_key()) {
                        collected.sources.push(CssSource::External {
                            url,
                            media: media_attr,
                            crossorigin: attr(doc, element, "crossorigin").is_some(),
                            integrity: attr(doc, element, "integrity"),
                            shadow: None,
                        });
                    }
                }
                Err(error) => collected.warnings.push(format!(
                    "ignoring invalid stylesheet href \"{href}\": {error}"
                )),
            }
        }
        true
    });
    // CSS Scoping Level 1 §3: a shadow tree's own stylesheets are scoped to it.
    // Shadow trees are not descendants of the document root, so they are walked
    // separately and tagged with their host.
    for (host, root) in doc.shadow_root_entries() {
        let shadow = megi_css::ShadowContext {
            host: Some(host),
            slot: None,
        };
        for node_id in doc.descendants(root) {
            let Some(element) = html_element(doc, node_id) else {
                continue;
            };
            if !doc
                .name_str(element.local_name)
                .eq_ignore_ascii_case("style")
            {
                continue;
            }
            if collected.sources.len() >= MAX_STYLESHEET_SOURCES {
                if !limit_warned {
                    collected.warnings.push(format!(
                        "stylesheet source limit of {MAX_STYLESHEET_SOURCES} exceeded; later sources ignored"
                    ));
                    limit_warned = true;
                }
                continue;
            }
            let media_attr = attr(doc, element, "media").unwrap_or_default();
            if !media_matches(&media_attr, media) {
                collected.media_skipped += 1;
                continue;
            }
            collected.sources.push(CssSource::Inline {
                text: text_content(doc, node_id),
                media: media_attr,
                nonce: attr(doc, element, "nonce"),
                shadow: Some(shadow),
            });
        }
    }
    // CSSOM §3.1: adopted sheets are author-origin sources appended after the
    // document's own `<style>`/`<link>` sources, in adoption order.
    for sheet in doc.adopted_style_sheets() {
        if sheet.disabled() {
            continue;
        }
        if collected.sources.len() >= MAX_STYLESHEET_SOURCES {
            if !limit_warned {
                collected.warnings.push(format!(
                    "stylesheet source limit of {MAX_STYLESHEET_SOURCES} exceeded; later sources ignored"
                ));
            }
            break;
        }
        if !media_matches(sheet.media(), media) {
            // See the `<link media>` case above: counted via `media_skipped`, not warned.
            collected.media_skipped += 1;
            continue;
        }
        collected.sources.push(CssSource::Inline {
            text: sheet.css_text().to_string(),
            media: sheet.media().to_string(),
            nonce: None,
            shadow: None,
        });
    }
    collected
}

/// Validates that a URL scheme is fetchable by the render pipeline.
pub fn ensure_supported_scheme(url: &Url) -> Result<(), RenderError> {
    match url.scheme() {
        megi_net::Scheme::Http
        | megi_net::Scheme::Https
        | megi_net::Scheme::File
        | megi_net::Scheme::Data => Ok(()),
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    use megi_core::Namespace;

    fn screen(width: f32, height: f32) -> MediaContext {
        MediaContext::with_viewport(width, height)
    }

    #[test]
    fn media_screen_filter_uses_real_queries() {
        let context = screen(800.0, 600.0);
        assert!(media_matches("", &context));
        assert!(media_matches("screen", &context));
        assert!(media_matches("all", &context));
        assert!(media_matches("screen and (min-width: 600px)", &context));
        assert!(!media_matches("print", &context));
        assert!(!media_matches("print, speech", &context));
        assert!(!media_matches("(min-width: 1200px)", &context));
        assert!(media_matches("(max-width: 1200px)", &context));
        assert!(media_matches("not print", &context));
    }

    #[test]
    fn collects_shadow_tree_styles_with_their_origin() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let body = doc.create_element(Namespace::Html, "body", vec![]);
        doc.append_child(doc.root(), html);
        doc.append_child(html, body);
        let host = doc.create_element(Namespace::Html, "div", vec![]);
        doc.append_child(body, host);
        let root = doc
            .attach_shadow(host, megi_core::ShadowRootMode::Open)
            .unwrap();
        let style = doc.create_element(Namespace::Html, "style", vec![]);
        doc.append_child(root, style);
        doc.append_text(style, ":host { color: red }");

        let document_url = Url::parse("http://example.test/page.html").expect("url");
        let (base_url, warnings) = find_base_url(&doc, &document_url);
        assert!(warnings.is_empty());
        let collected = collect_stylesheets(&doc, &base_url, &screen(800.0, 600.0));
        let origins: Vec<_> = collected
            .sources
            .iter()
            .filter_map(|source| match source {
                CssSource::Inline { text, shadow, .. } if text.contains(":host") => Some(*shadow),
                _ => None,
            })
            .collect();
        assert_eq!(
            origins,
            vec![Some(megi_css::ShadowContext {
                host: Some(host),
                slot: None
            })]
        );
    }

    #[test]
    fn collects_base_and_stylesheets_in_order() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let head = doc.create_element(Namespace::Html, "head", vec![]);
        let hoisted_attr_1 = megi_core::Attribute::new(doc.name_pool_mut(), "href", "/assets/");
        let base = doc.create_element(Namespace::Html, "base", vec![hoisted_attr_1]);
        let style = doc.create_element(Namespace::Html, "style", vec![]);
        let hoisted_attr_2 = megi_core::Attribute::new(doc.name_pool_mut(), "rel", "stylesheet");
        let hoisted_attr_3 = megi_core::Attribute::new(doc.name_pool_mut(), "href", "theme.css");
        let link = doc.create_element(
            Namespace::Html,
            "link",
            vec![hoisted_attr_2, hoisted_attr_3],
        );
        let hoisted_attr_4 = megi_core::Attribute::new(doc.name_pool_mut(), "rel", "stylesheet");
        let hoisted_attr_5 = megi_core::Attribute::new(doc.name_pool_mut(), "href", "print.css");
        let hoisted_attr_6 = megi_core::Attribute::new(doc.name_pool_mut(), "media", "print");
        let print_link = doc.create_element(
            Namespace::Html,
            "link",
            vec![hoisted_attr_4, hoisted_attr_5, hoisted_attr_6],
        );
        doc.append_child(doc.root(), html);
        doc.append_child(html, head);
        doc.append_child(head, base);
        doc.append_child(head, style);
        doc.append_text(style, "p { color: red }");
        doc.append_child(head, link);
        doc.append_child(head, print_link);

        let document_url = Url::parse("http://example.test/page.html").expect("url");
        let (base_url, warnings) = find_base_url(&doc, &document_url);
        assert!(warnings.is_empty());
        assert_eq!(base_url.as_str(), "http://example.test/assets/");

        let collected = collect_stylesheets(&doc, &base_url, &screen(800.0, 600.0));
        assert_eq!(collected.sources.len(), 2);
        assert_eq!(collected.media_skipped, 1);
        assert!(matches!(
            &collected.sources[0],
            CssSource::Inline { text, .. } if text.contains("red")
        ));
        match &collected.sources[1] {
            CssSource::External { url, .. } => {
                assert_eq!(url.as_str(), "http://example.test/assets/theme.css")
            }
            other => panic!("expected external stylesheet, got {other:?}"),
        }
    }

    #[test]
    fn narrow_viewport_skips_min_width_link() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let head = doc.create_element(Namespace::Html, "head", vec![]);
        let hoisted_attr_7 = megi_core::Attribute::new(doc.name_pool_mut(), "rel", "stylesheet");
        let hoisted_attr_8 = megi_core::Attribute::new(doc.name_pool_mut(), "href", "wide.css");
        let hoisted_attr_9 =
            megi_core::Attribute::new(doc.name_pool_mut(), "media", "(min-width: 900px)");
        let link = doc.create_element(
            Namespace::Html,
            "link",
            vec![hoisted_attr_7, hoisted_attr_8, hoisted_attr_9],
        );
        doc.append_child(doc.root(), html);
        doc.append_child(html, head);
        doc.append_child(head, link);

        let document_url = Url::parse("http://example.test/page.html").expect("url");
        let wide = collect_stylesheets(&doc, &document_url, &screen(1024.0, 768.0));
        assert_eq!(wide.sources.len(), 1);
        let narrow = collect_stylesheets(&doc, &document_url, &screen(600.0, 800.0));
        assert_eq!(narrow.sources.len(), 0);
        assert_eq!(narrow.media_skipped, 1);
    }

    #[test]
    fn adopted_sheets_follow_document_sources_in_adoption_order() {
        use megi_core::AdoptedStyleSheet;

        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let head = doc.create_element(Namespace::Html, "head", vec![]);
        let style = doc.create_element(Namespace::Html, "style", vec![]);
        doc.append_child(doc.root(), html);
        doc.append_child(html, head);
        doc.append_child(head, style);
        doc.append_text(style, "p { color: red }");
        doc.set_adopted_style_sheets(vec![
            AdoptedStyleSheet::new("body { color: blue }".to_string(), String::new(), false),
            AdoptedStyleSheet::new("body { color: black }".to_string(), String::new(), true),
        ]);

        let base = Url::parse("http://example.test/page.html").expect("url");
        let collected = collect_stylesheets(&doc, &base, &screen(800.0, 600.0));
        assert_eq!(collected.sources.len(), 2);
        assert!(matches!(
            &collected.sources[0],
            CssSource::Inline { text, .. } if text.contains("red")
        ));
        assert!(
            matches!(
                &collected.sources[1],
                CssSource::Inline { text, .. } if text.contains("blue")
            ),
            "adopted sheets are author sources after the document's own stylesheets"
        );
    }
}

#[cfg(test)]
mod stylesheet_discovery_tests {
    use super::*;

    use megi_core::Namespace;

    #[test]
    fn stylesheet_after_1024_nodes_is_still_collected() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        doc.append_child(doc.root(), html);
        for _ in 0..1100 {
            let div = doc.create_element(Namespace::Html, "div", vec![]);
            doc.append_child(html, div);
        }
        let style = doc.create_element(Namespace::Html, "style", vec![]);
        doc.append_text(style, "body{background:red}");
        doc.append_child(html, style);

        let base = Url::parse("file:///tmp/page.html").expect("url");
        let collected = collect_stylesheets(&doc, &base, &MediaContext::default());
        assert!(
            collected
                .sources
                .iter()
                .any(|source| matches!(source, CssSource::Inline { text, .. } if text.contains("background:red"))),
            "a <style> past the old 1024-node walk cap must be discovered (#1214)"
        );
    }
}
