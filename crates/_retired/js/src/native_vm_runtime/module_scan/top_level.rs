//! Splits a comma-separated list at the top level of its source text.
//!
//! Uses the shared lexical scan so commas inside strings, templates, regexes,
//! comments and nested brackets stay part of their declarator instead of
//! producing bogus exported names (ECMA-262 §12.4, §12.9, §12.10).

use super::scan;

pub(crate) fn split_top_level_commas(source: &str) -> Vec<String> {
    let scan = scan(source);
    let mut out = Vec::new();
    let mut start = 0usize;
    for &comma in &scan.top_level_commas {
        out.push(source[start..comma].to_owned());
        start = comma + 1;
    }
    if start < source.len() && !source[start..].trim().is_empty() {
        out.push(source[start..].to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::split_top_level_commas;

    #[test]
    fn commas_inside_comments_regexes_and_templates_stay_in_their_declarator() {
        let source = "x={a:1/*}*/,b:2},y=/[;}]/.test(t)?1:2,z=`a${1,b}`;";
        assert_eq!(
            split_top_level_commas(source),
            vec!["x={a:1/*}*/,b:2}", "y=/[;}]/.test(t)?1:2", "z=`a${1,b}`;"]
        );
    }
}
