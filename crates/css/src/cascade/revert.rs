//! CSS-wide `revert` and `revert-layer` resolution (split from `chunk3` for the
//! per-file size cap).

#[allow(unused_imports)]
use super::*;

pub(crate) fn is_revert_layer(declaration: &Declaration) -> bool {
    declaration
        .raw_value
        .trim()
        .eq_ignore_ascii_case("revert-layer")
}

pub(crate) fn is_revert(declaration: &Declaration) -> bool {
    declaration.raw_value.trim().eq_ignore_ascii_case("revert")
}

fn origin_of(origin_importance: CascadeOriginImportance) -> Origin {
    match origin_importance {
        // Presentational hints sit just above the UA sheet for `revert` purposes.
        CascadeOriginImportance::PresentationalHint
        | CascadeOriginImportance::UserAgentNormal
        | CascadeOriginImportance::UserAgentImportant => Origin::UserAgent,
        CascadeOriginImportance::UserNormal | CascadeOriginImportance::UserImportant => {
            Origin::User
        }
        CascadeOriginImportance::AuthorNormal | CascadeOriginImportance::AuthorImportant => {
            Origin::Author
        }
    }
}

pub(crate) fn is_important(origin_importance: CascadeOriginImportance) -> bool {
    matches!(
        origin_importance,
        CascadeOriginImportance::AuthorImportant
            | CascadeOriginImportance::UserImportant
            | CascadeOriginImportance::UserAgentImportant
    )
}

/// Applies `revert-layer`: the winner rolls back to the previous cascade layer (not the UA
/// origin). Candidates from the same layer are skipped; a missing previous layer removes the
/// property (initial/inherited value).
pub(crate) fn apply_revert_layer_for<'a>(
    doc: &Document,
    node_id: NodeId,
    pseudo: Option<PseudoElement>,
    collection: &'a StyleCollection,
    candidates: &[Candidate],
    best: &mut HashMap<&'a str, MatchedDeclaration<'a>, FastBuildHasher>,
) {
    // `revert-layer` is rare: without any such declaration the per-element scan (which
    // allocates a Vec and string-compares every winning declaration) is pure overhead.
    // The flag is only trusted when the index is in sync; a `rules` vector mutated
    // directly (documented fallback path) keeps the slow, always-correct scan.
    if !collection.has_revert_layer && collection.index.indexed_rules == collection.rules.len() {
        return;
    }
    if !best
        .values()
        .any(|matched| is_revert_layer(matched.declaration))
    {
        return;
    }
    let losers: Vec<&'a str> = best
        .iter()
        .filter(|(_, matched)| is_revert_layer(matched.declaration))
        .map(|(name, _)| *name)
        .collect();
    for property in losers {
        let Some(winner) = best.get(property).cloned() else {
            continue;
        };
        let important = is_important(winner.origin_importance);
        let mut matched: Vec<MatchedDeclaration<'a>> = Vec::new();
        // Re-evaluate only the index's candidates (a superset of the matching selectors)
        // instead of scanning every rule × selector of the collection: `revert-layer` used
        // to disable the rule index for each affected property.
        for candidate in candidates {
            let Some(rule) = collection.rules.get(candidate.rule as usize) else {
                continue;
            };
            let Some(selector) = rule.selectors.selectors.get(candidate.selector as usize) else {
                continue;
            };
            if !rule.matches_selector(candidate.selector as usize, doc, node_id, pseudo) {
                continue;
            }
            let specificity = selector.specificity();
            for (declaration_order, declaration) in rule.declarations.iter().enumerate() {
                if declaration.name != property {
                    continue;
                }
                let origin_importance =
                    CascadeOriginImportance::new(rule.origin, declaration.important);
                if origin_importance != winner.origin_importance {
                    continue;
                }
                matched.push(MatchedDeclaration {
                    declaration,
                    origin_importance,
                    layer_rank: rule.layer_rank,
                    specificity,
                    source_order: rule.source_order,
                    declaration_order: declaration_order as u32,
                });
            }
        }
        for container_rule in &collection.container_rules {
            let rule = &container_rule.rule;
            let Some((size, container_style)) =
                crate::container::matching_size(doc, node_id, &container_rule.query, collection)
            else {
                continue;
            };
            if !crate::container::evaluate(&container_rule.query, &size, &container_style) {
                continue;
            }
            for (index, selector) in rule.selectors.selectors.iter().enumerate() {
                if !rule.matches_selector(index, doc, node_id, pseudo) {
                    continue;
                }
                let specificity = selector.specificity();
                for (declaration_order, declaration) in rule.declarations.iter().enumerate() {
                    if declaration.name != property {
                        continue;
                    }
                    let origin_importance =
                        CascadeOriginImportance::new(rule.origin, declaration.important);
                    if origin_importance != winner.origin_importance {
                        continue;
                    }
                    matched.push(MatchedDeclaration {
                        declaration,
                        origin_importance,
                        layer_rank: rule.layer_rank,
                        specificity,
                        source_order: rule.source_order,
                        declaration_order: declaration_order as u32,
                    });
                }
            }
        }
        matched.sort_by(|a, b| b.cmp(a));
        let mut replacement = None;
        for candidate in matched {
            if candidate.layer_rank == winner.layer_rank {
                continue;
            }
            let lower_priority = if important {
                candidate.layer_rank > winner.layer_rank
            } else {
                candidate.layer_rank < winner.layer_rank
            };
            if lower_priority {
                replacement = Some(candidate);
                break;
            }
        }
        match replacement {
            Some(candidate) if !is_revert_layer(candidate.declaration) => {
                best.insert(property, candidate);
            }
            _ => {
                best.remove(property);
            }
        }
    }
}

/// Applies CSS-wide `revert` (CSS Cascade 4 §7.3.4): a winning declaration from one origin
/// rolls back to the value that origin would have had if the containing origin had declared
/// nothing. Author `revert` therefore falls back to user/UA styles for that property.
pub(crate) fn apply_revert_for<'a>(
    doc: &Document,
    node_id: NodeId,
    pseudo: Option<PseudoElement>,
    collection: &'a StyleCollection,
    candidates: &[Candidate],
    best: &mut HashMap<&'a str, MatchedDeclaration<'a>, FastBuildHasher>,
) {
    // `revert` is rare: without any such declaration skip the per-element Vec
    // allocation and string comparison over every winning declaration. A
    // directly-mutated public `rules` vector keeps the always-correct scan.
    if (!collection.has_revert && collection.index.indexed_rules == collection.rules.len())
        || !best.values().any(|matched| is_revert(matched.declaration))
    {
        return;
    }
    let losers: Vec<&'a str> = best
        .iter()
        .filter(|(_, matched)| is_revert(matched.declaration))
        .map(|(name, _)| *name)
        .collect();
    for property in losers {
        let Some(winner) = best.get(property).cloned() else {
            continue;
        };
        let reverted_origin = origin_of(winner.origin_importance);
        let important = is_important(winner.origin_importance);
        let mut matched: Vec<MatchedDeclaration<'a>> = Vec::new();
        for candidate in candidates {
            let Some(rule) = collection.rules.get(candidate.rule as usize) else {
                continue;
            };
            let Some(selector) = rule.selectors.selectors.get(candidate.selector as usize) else {
                continue;
            };
            if !rule.matches_selector(candidate.selector as usize, doc, node_id, pseudo) {
                continue;
            }
            for (declaration_order, declaration) in rule.declarations.iter().enumerate() {
                if declaration.name != property || is_revert(declaration) {
                    continue;
                }
                let origin_importance =
                    CascadeOriginImportance::new(rule.origin, declaration.important);
                if origin_of(origin_importance) == reverted_origin
                    || is_important(origin_importance) != important
                {
                    continue;
                }
                matched.push(MatchedDeclaration {
                    declaration,
                    origin_importance,
                    layer_rank: rule.layer_rank,
                    specificity: selector.specificity(),
                    source_order: rule.source_order,
                    declaration_order: declaration_order as u32,
                });
            }
        }
        matched.sort_by(|a, b| b.cmp(a));
        match matched.into_iter().next() {
            Some(candidate) => {
                best.insert(property, candidate);
            }
            None => {
                best.remove(property);
            }
        }
    }
}
