//! Textual `import.meta` rewrite for the native module preprocessor.
//!
//! The lexical scan marks which bytes are code, so the meta-property is rewritten
//! only in code (ECMA-262 §13.3.12), never inside strings, templates, regexes or
//! comments.

use super::{is_ident_continue, is_whitespace, scan};

/// Replaces the `import.meta` meta-property (ECMA-262 §13.3.12) — including the whitespace
/// the grammar allows around the dot — with the prelude binding that carries the host's
/// import-meta object. Text inside strings, templates, regexes and comments is left alone.
#[allow(dead_code)]
pub(crate) fn rewrite_import_meta(source: &str) -> String {
    let scan = scan(source);
    let src = source.as_bytes();
    let mut out = String::with_capacity(source.len());
    let mut emitted = 0usize;
    let mut pos = 0usize;
    while pos < src.len() {
        if !scan.is_code(pos) || !src[pos..].starts_with(b"import") {
            pos += 1;
            continue;
        }
        let previous = pos.checked_sub(1).filter(|index| scan.is_code(*index));
        if previous.is_some_and(|index| is_ident_continue(src[index]) || src[index] == b'.') {
            pos += 1;
            continue;
        }
        let Some(meta_end) = import_meta_end(src, pos + "import".len()) else {
            pos += 1;
            continue;
        };
        out.push_str(&source[emitted..pos]);
        out.push_str("__megi_import_meta");
        emitted = meta_end;
        pos = meta_end;
        continue;
    }
    out.push_str(&source[emitted..]);
    out
}

/// End offset of `import` + trivia + `.` + trivia + `meta` starting at `from`.
#[allow(dead_code)]
fn import_meta_end(src: &[u8], from: usize) -> Option<usize> {
    let mut index = from;
    while src.get(index).is_some_and(|byte| is_whitespace(*byte)) {
        index += 1;
    }
    if src.get(index) != Some(&b'.') {
        return None;
    }
    index += 1;
    while src.get(index).is_some_and(|byte| is_whitespace(*byte)) {
        index += 1;
    }
    if !src.get(index..)?.starts_with(b"meta") {
        return None;
    }
    let end = index + "meta".len();
    if src.get(end).is_some_and(|byte| is_ident_continue(*byte)) {
        return None;
    }
    Some(end)
}
