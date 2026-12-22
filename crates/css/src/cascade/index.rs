//! Size-keyed selector index that prunes the per-element candidate set.
//!
//! Every compiled selector is filed under a key taken from its rightmost compound (the
//! compound that must match the target element): `#id` > `.class` > `tag` > `[attr]`. Compounds
//! with none of those (universal `*`, standalone functional pseudo-classes such as `:is(...)`)
//! go to [`RuleIndex::slow`] and are evaluated for every element.
//!
//! The index is a *superset* filter — matching and cascade order are decided elsewhere — so a
//! key may only ever produce false positives, never drop a selector that would have matched.
//! That is why class keys keep their exact spelling (#682) while attribute keys are folded to
//! ASCII lowercase (attribute names match case-insensitively) and element names are looked up
//! both verbatim and folded.

#[allow(unused_imports)]
use super::*;

mod ancestor;

#[allow(unused_imports)]
pub(crate) use ancestor::{
    ancestor_element_mask, ancestor_element_mask_cached, ancestor_required_mask, class_hash_bit,
    class_units_hash_bit, id_hash_bit, id_units_hash_bit, tag_hash_bit,
};

/// Fast non-cryptographic hasher for short CSS property names in the per-element cascade map.
#[derive(Default)]
pub(crate) struct FastHasher(u64);

impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut hash = self.0;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        self.0 = hash;
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct FastBuildHasher;

impl std::hash::BuildHasher for FastBuildHasher {
    type Hasher = FastHasher;
    fn build_hasher(&self) -> FastHasher {
        FastHasher(0xcbf2_9ce4_8422_2325)
    }
}

/// Bucket key derived from the rightmost compound of a complex selector.
///
/// The rightmost compound is the one that must match the target element, so the key is a
/// safe candidate filter: any element matched by the selector is found through this bucket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RuleKey {
    /// `#id` — the most selective key (ids are unique in a document).
    Id(String),
    /// `.class` — stored verbatim: class matching is case-sensitive (#682).
    Class(String),
    /// `tag` — stored ASCII-lowercased; element lookups try the exact name first and the
    /// folded name second, keeping foreign (SVG/MathML) case-sensitive matching a superset.
    Tag(String),
    /// `[attr]` — stored ASCII-lowercased: attribute names match case-insensitively
    /// (Selectors 4 §6.1), so both sides of the comparison fold the same way.
    Attribute(String),
}

/// One indexed candidate: a specific selector inside a rule.
///
/// The index stores selectors rather than rules so grouped rules such as the UA
/// `html, body, div, p, ... { display: block }` only evaluate the selector whose key matched
/// (a rule-level index would test every alternative in the list for every candidate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Candidate {
    pub(crate) rule: u32,
    pub(crate) selector: u32,
    /// Bloom mask of the ids, classes and tag names the selector requires on *ancestor*
    /// compounds (only descendant/child combinators). A candidate whose mask is not covered
    /// by the target element's ancestor mask cannot match, so it is dropped before the
    /// (expensive) full selector match.
    pub(crate) ancestor_mask: u64,
    /// Structural inputs the selector reads beyond the subject's own state,
    /// precomputed when the index is built.
    pub(crate) risk: SharingRisk,
    /// Whether the selector reads ancestor/sibling context and therefore needs
    /// revalidation before a style-sharing record can be reused.
    pub(crate) context_dependent: bool,
    /// Whether the selector's rule belongs to a shadow tree.
    pub(crate) shadowed: bool,
}

/// One set of selector buckets keyed by the rightmost compound.
///
/// Selectors whose rightmost compound has no id/class/tag/attribute key (universal `*`,
/// standalone functional pseudo-classes such as `:is(...)`/`:not(...)`/`:has(...)`, or any
/// compound whose only simple selectors are pseudo-classes) are kept in [`Buckets::slow`] and
/// evaluated for every element: the buckets can only prune selectors, never change matching.
#[derive(Clone, Debug, Default)]
pub(crate) struct Buckets {
    pub(crate) by_id: HashMap<Vec<u16>, Vec<Candidate>, FastBuildHasher>,
    pub(crate) by_class: HashMap<Vec<u16>, Vec<Candidate>, FastBuildHasher>,
    pub(crate) by_tag: HashMap<String, Vec<Candidate>, FastBuildHasher>,
    /// Attribute-name buckets. Real-site sheets are full of `[hidden]`, `[data-*]` and
    /// `[aria-*]` selectors; keying them by the attribute they require keeps them out of the
    /// always-evaluated `slow` bucket (they used to be 45 % of all candidate matches on
    /// github.com).
    pub(crate) by_attribute: HashMap<String, Vec<Candidate>, FastBuildHasher>,
    pub(crate) slow: Vec<Candidate>,
}

/// Index of selectors by the key of their rightmost compound, split into the element cascade
/// and the pseudo-element cascade.
///
/// The split is exact, not an approximation: `CompoundSelector::matches` rejects any selector
/// whose rightmost compound names a pseudo-element (Selectors 4 §3.1 — a pseudo-element is not
/// an element), while `matches_for_pseudo` requires it. So pseudo-element selectors can never
/// contribute to the element candidates and element selectors can never style a pseudo-element;
/// keeping two bucket sets stops each pass from scanning the other's selectors.
#[derive(Clone, Debug, Default)]
pub(crate) struct RuleIndex {
    pub(crate) element: Buckets,
    pub(crate) pseudo: Buckets,
    /// Number of rules covered by the index; compared against `rules.len()` so a collection
    /// whose public `rules` vector was mutated directly falls back to the brute-force path.
    pub(crate) indexed_rules: usize,
    /// Number of `@container` rules whose selectors were recorded in `invalidation`.
    pub(crate) indexed_container_rules: usize,
    /// Number of `::backdrop` rule groups whose selectors were recorded in `invalidation`.
    pub(crate) indexed_backdrop_rules: usize,
    /// What a changed id/class/tag/attribute can restyle, recorded from every selector.
    pub(crate) invalidation: InvalidationMap,
}

impl RuleIndex {
    /// Adds the selectors of `rule` to the buckets for their rightmost-compound key.
    pub(crate) fn insert(&mut self, rule: u32, selectors: &SelectorList, shadowed: bool) {
        for (selector_index, selector) in selectors.selectors.iter().enumerate() {
            self.invalidation.record(selector);
            let candidate = Candidate {
                rule,
                selector: selector_index as u32,
                ancestor_mask: ancestor_required_mask(selector),
                risk: selector.sharing_risk(),
                context_dependent: selector.depends_on_context(),
                shadowed,
            };
            let buckets = if selector.pseudo_element().is_some() {
                &mut self.pseudo
            } else {
                &mut self.element
            };
            match selector_key(selector) {
                Some(RuleKey::Id(id)) => {
                    crate::cascade::profile::count_indexed_rule(
                        crate::cascade::profile::BucketSource::Id,
                    );
                    buckets
                        .by_id
                        .entry(id.encode_utf16().collect())
                        .or_default()
                        .push(candidate);
                }
                Some(RuleKey::Class(class)) => {
                    crate::cascade::profile::count_indexed_rule(
                        crate::cascade::profile::BucketSource::Class,
                    );
                    buckets
                        .by_class
                        .entry(class.encode_utf16().collect())
                        .or_default()
                        .push(candidate);
                }
                Some(RuleKey::Tag(tag)) => {
                    crate::cascade::profile::count_indexed_rule(
                        crate::cascade::profile::BucketSource::Tag,
                    );
                    buckets.by_tag.entry(tag).or_default().push(candidate);
                }
                Some(RuleKey::Attribute(name)) => {
                    crate::cascade::profile::count_indexed_rule(
                        crate::cascade::profile::BucketSource::Attribute,
                    );
                    buckets
                        .by_attribute
                        .entry(name)
                        .or_default()
                        .push(candidate);
                }
                // No usable key (universal or pseudo-class-only rightmost compound): the
                // selector is evaluated for every element.
                None => {
                    crate::cascade::profile::count_indexed_rule(
                        crate::cascade::profile::BucketSource::Slow,
                    );
                    buckets.slow.push(candidate);
                }
            }
        }
        self.indexed_rules += 1;
    }

    /// Selects the element candidates into `out`.
    /// Selects the element candidates that may match `node_id`, reusing the
    /// pass-wide ancestor mask cache.
    pub(crate) fn collect_candidates_cached(
        &self,
        doc: &Document,
        node_id: NodeId,
        out: &mut Vec<Candidate>,
        ancestor_masks: &mut HashMap<NodeId, u64, FastBuildHasher>,
    ) {
        self.element
            .collect_cached(doc, node_id, out, ancestor_masks);
    }

    /// Selects the pseudo-element candidates that may apply to `node_id` into `out`.
    ///
    /// One list serves both `::before` and `::after`: `matches_for_pseudo` compares the
    /// pseudo-element before anything else, so the extra pseudo-elements are a cheap rejection
    /// and the cascade is keyed by (specificity, source order), not by candidate position.
    /// Selects the pseudo-element candidates, with the pass-wide ancestor mask cache.
    pub(crate) fn collect_pseudo_candidates_cached(
        &self,
        doc: &Document,
        node_id: NodeId,
        out: &mut Vec<Candidate>,
        ancestor_masks: &mut HashMap<NodeId, u64, FastBuildHasher>,
    ) {
        self.pseudo
            .collect_cached(doc, node_id, out, ancestor_masks);
    }
}

impl Buckets {
    /// Collects and sorts the candidate selectors that may match `node_id`.
    pub(crate) fn collect_cached(
        &self,
        doc: &Document,
        node_id: NodeId,
        out: &mut Vec<Candidate>,
        ancestor_masks: &mut HashMap<NodeId, u64, FastBuildHasher>,
    ) {
        out.clear();
        out.extend_from_slice(&self.slow);
        let mut extensions = usize::from(!self.slow.is_empty());
        let trace = crate::cascade::profile::enabled();
        if trace {
            crate::cascade::profile::count_bucket(
                crate::cascade::profile::BucketSource::Slow,
                self.slow.len(),
            );
        }
        let Some(element) = doc.node(node_id).as_element() else {
            return;
        };

        // Walk the attribute list once: id, class list and attribute-name buckets all
        // read the same small set of attributes. Bucket order only matters when a single
        // extension matched (in which case it is that bucket's order); multiple extensions
        // are sorted and deduplicated below as before.
        let html = element.namespace == megi_core::Namespace::Html;
        let name_matches = |actual: &str, wanted: &str| {
            if html {
                actual.eq_ignore_ascii_case(wanted)
            } else {
                actual == wanted
            }
        };
        let lookup_attributes = !self.by_attribute.is_empty();
        let mut id_seen = false;
        let mut class_seen = false;
        for attribute in &element.attributes {
            let name = doc.name_str(attribute.local_name);
            if !id_seen && attribute.prefix.is_none() && name_matches(name, "id") {
                id_seen = true;
                if let Some(rules) = self.by_id.get(attribute.value.as_slice())
                    && !rules.is_empty()
                {
                    if trace {
                        crate::cascade::profile::count_bucket(
                            crate::cascade::profile::BucketSource::Id,
                            rules.len(),
                        );
                    }
                    out.extend_from_slice(rules);
                    extensions += 1;
                }
            }
            if !class_seen && attribute.prefix.is_none() && name_matches(name, "class") {
                class_seen = true;
                // Bucket keys keep the selector's own spelling, so the lookup is exact:
                // folding here would route `.Foo` to elements whose class is `foo` (#682).
                // The borrowed UTF-16 value avoids decoding a temporary String per element.
                let class_attribute = attribute.value.as_slice();
                let mut cursor = 0usize;
                while let Some(class) = next_class_token(class_attribute, &mut cursor) {
                    let rules = if class.iter().any(|&unit| (0xD800..=0xDFFF).contains(&unit)) {
                        let lossy: Vec<u16> =
                            String::from_utf16_lossy(class).encode_utf16().collect();
                        self.by_class.get(lossy.as_slice())
                    } else {
                        self.by_class.get(class)
                    };
                    if let Some(rules) = rules
                        && !rules.is_empty()
                    {
                        if trace {
                            crate::cascade::profile::count_bucket(
                                crate::cascade::profile::BucketSource::Class,
                                rules.len(),
                            );
                        }
                        out.extend_from_slice(rules);
                        extensions += 1;
                    }
                }
            }
            if lookup_attributes {
                // Attribute buckets are keyed by the ASCII-lowercased name the selector
                // requires; an element only carries so many attributes, so this stays a
                // handful of lookups.
                let folded;
                let key = if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
                    folded = name.to_ascii_lowercase();
                    folded.as_str()
                } else {
                    name
                };
                if let Some(rules) = self.by_attribute.get(key)
                    && !rules.is_empty()
                {
                    if trace {
                        crate::cascade::profile::count_bucket(
                            crate::cascade::profile::BucketSource::Attribute,
                            rules.len(),
                        );
                    }
                    out.extend_from_slice(rules);
                    extensions += 1;
                }
            }
        }

        if self.extend_element_name(doc, element, out, trace) {
            extensions += 1;
        }

        // Prune descendant-selector candidates whose required ancestor keys are not on
        // this element's ancestor chain (a cheap Bloom test before the full match).
        // Most elements only pick up leaf selectors with a zero required mask; skip the
        // ancestor-mask cache lookup and key hashing entirely in that common case.
        if out.iter().any(|candidate| candidate.ancestor_mask != 0) {
            let ancestor_mask = ancestor_element_mask_cached(doc, node_id, ancestor_masks);
            if ancestor_mask != 0 {
                out.retain(|candidate| candidate.ancestor_mask & !ancestor_mask == 0);
            }
        }
        // Buckets are filled in source order and a single bucket has no duplicates.
        // Only combining multiple bucket extensions (or repeating a class token) needs
        // the merge sort + dedup pass.
        if extensions > 1 {
            out.sort_unstable();
            out.dedup();
        }
    }

    /// Extends `out` with the tag bucket for `element`, trying the verbatim name first.
    fn extend_element_name(
        &self,
        doc: &Document,
        element: &megi_core::ElementData,
        out: &mut Vec<Candidate>,
        trace: bool,
    ) -> bool {
        // `by_tag` keys are ASCII-lowercased (see `selector_key`). An element name that is
        // already lowercase hits the bucket directly; otherwise fold it (allocating only
        // for the rarer uppercase-element case) so `<DIV>` still finds a `div` rule.
        let local_name = doc.name_str(element.local_name);
        let folded;
        let key = if local_name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            folded = local_name.to_ascii_lowercase();
            folded.as_str()
        } else {
            local_name
        };
        if let Some(rules) = self.by_tag.get(key)
            && !rules.is_empty()
        {
            if trace {
                crate::cascade::profile::count_bucket(
                    crate::cascade::profile::BucketSource::Tag,
                    rules.len(),
                );
            }
            out.extend_from_slice(rules);
            return true;
        }
        false
    }
}

/// Iterates ASCII-whitespace-separated tokens of a UTF-16 class attribute.
pub(crate) fn next_class_token<'a>(units: &'a [u16], cursor: &mut usize) -> Option<&'a [u16]> {
    let is_space = |unit: u16| matches!(unit, 0x09 | 0x0A | 0x0C | 0x0D | 0x20);
    while *cursor < units.len() && is_space(units[*cursor]) {
        *cursor += 1;
    }
    if *cursor >= units.len() {
        return None;
    }
    let start = *cursor;
    while *cursor < units.len() && !is_space(units[*cursor]) {
        *cursor += 1;
    }
    Some(&units[start..*cursor])
}

/// Returns the candidate key of the rightmost compound, or `None` when the compound has no
/// id/class/tag/attribute (universal or pseudo-class-only rightmost compound).
///
/// Complex selectors (descendant/child/sibling combinators) are keyed by their rightmost
/// compound only: the index never needs to understand the rest of the chain, because any
/// element the selector matches must match that compound.
pub(crate) fn selector_key(selector: &ComplexSelector) -> Option<RuleKey> {
    let (compound, _) = selector.compounds.last()?;
    if let Some(id) = &compound.id {
        return Some(RuleKey::Id(id.clone()));
    }
    // Any required class is a safe key; use the last one (typically the modifier class and
    // the most selective in author stylesheets).
    if let Some(class) = compound.classes.last() {
        return Some(RuleKey::Class(class.clone()));
    }
    if let Some(tag) = &compound.tag_name
        && tag != "*"
    {
        return Some(RuleKey::Tag(tag.to_ascii_lowercase()));
    }
    // `[attr]`, `[attr=value]`, `[attr^=...]` all require the attribute to be present.
    if let Some(attribute) = compound.attributes.last() {
        return Some(RuleKey::Attribute(attribute.name.to_ascii_lowercase()));
    }
    None
}
