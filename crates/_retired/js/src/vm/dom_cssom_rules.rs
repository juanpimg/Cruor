//! Rule-span parsing for constructible stylesheets (split from
//! `dom_cssom` for the per-file size cap).

use super::Vm;

/// One parsed style rule: byte span in the sheet text, selector, full text.
pub(super) struct Rule {
    pub(super) start: usize,
    pub(super) selector: String,
    pub(super) text: String,
}

pub(super) fn parse_rules(css: &str) -> Vec<Rule> {
    let bytes = css.as_bytes();
    let mut rules = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        let Some(open) = css[i..].find('{') else {
            break;
        };
        let selector = css[start..start + open].trim().to_owned();
        let mut depth = 0usize;
        let mut j = start + open;
        while j < bytes.len() {
            match bytes[j] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        if j >= bytes.len() {
            break;
        }
        let end = j + 1;
        rules.push(Rule {
            start,
            selector,
            text: css[start..end].trim().to_owned(),
        });
        i = end;
    }
    rules
}

/// Validates replacement text for replaceSync/replace/insertRule.
/// `@import` is NotAllowed (constructible sheets may not import),
/// anything that is not a list of `selector { … }` rules is Syntax.
pub(super) fn validate_css(vm: &mut Vm, text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.to_ascii_lowercase().starts_with("@import") {
        super::dom_interfaces::throw_named(
            vm,
            "NotAllowedError",
            "Failed to execute 'replaceSync' on 'CSSStyleSheet': @import rules are not allowed in constructible stylesheets.",
        );
        return false;
    }
    let rules = parse_rules(text);
    // Every non-space byte must belong to a parsed rule (rejects text
    // outside any `selector { … }` block).
    let non_space = text.bytes().filter(|b| !b.is_ascii_whitespace()).count();
    let covered_non_space: usize = rules
        .iter()
        .map(|r| r.text.bytes().filter(|b| !b.is_ascii_whitespace()).count())
        .sum();
    if rules.is_empty()
        || rules.iter().any(|r| r.selector.is_empty())
        || covered_non_space != non_space
    {
        super::dom_interfaces::throw_named(
            vm,
            "SyntaxError",
            "Failed to parse the stylesheet text.",
        );
        return false;
    }
    true
}

pub(super) fn media_queries(text: &str) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    text.split(',')
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}
