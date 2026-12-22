//! Style sharing: reuse an already computed style record for elements whose
//! matching, cascade and compute inputs are provably equal.
//!
//! Reference design (audit of Ladybird/Servo/Gecko):
//! - Servo/Gecko `style/sharing` keeps a small per-depth LRU of candidate elements
//!   and shares only when the parent style, local name/namespace, id absence,
//!   class list, style attribute, presentational hints and revalidation-selector
//!   results agree.
//! - Ladybird keeps a document-wide matched-declarations cache: identical records
//!   share one installed slot and recurring matched lists reuse their groups.
//!
//! Megi starts strict and relaxes only with proof. Same-parent siblings share
//! after their context-dependent selectors are revalidated on both elements.
//! Different parents may share only when their computed-style keys are equal
//! (so inheritance matches) and the **union** of both candidate lists revalidates
//! identically; the union catches selectors pruned from one side by the ancestor
//! Bloom filter. `@container` rules disable sharing entirely because their
//! selectors are evaluated outside the candidate list revalidated here. Shadow
//! trees also stay same-parent. When in doubt, the element is not shared.

use super::*;

mod key;
mod lookup;
mod revalidate;
mod subject;

pub(crate) use key::ContextProjection;
use lookup::{Lookup, can_share};
use revalidate::build_context;
use subject::{state_mask, subject_key};

/// Maximum number of sharing candidates kept in one resolution scratch.
///
/// Servo bounds its per-depth candidate list to ~32; Megi keeps one document-wide
/// move-to-front list because the subject hash rejects unrelated candidates in a
/// single comparison. 64 entries cover wide sibling groups while keeping the
/// linear scan trivial; the least recently used entry is dropped when full.
pub(crate) const MAX_SHARING_CANDIDATES: usize = 64;

/// One context-dependent selector result: `(rule, selector, matched)`.
type ContextMatch = (u32, u32, bool, SharingRisk);

/// Context-dependent selector results for one element.
type ContextResults = Box<[ContextMatch]>;

/// One element whose computed record can be reused, with the inputs that make
/// cross-parent reuse checkable.
struct SharingEntry {
    node: NodeId,
    /// Computed style payload of `node` (shared handle; cloning is a refcount bump).
    /// Stored on the entry so a reuse hit does not have to look the source style up
    /// in the per-pass `styles` map again before installing it for the new node.
    style: crate::properties::ComputedStyle,
    /// Declaration-set cache key of `style`, reused as the new node's key.
    style_key: u128,
    /// 64-bit bucket hash of the subject inputs compared for sharing: namespace,
    /// local name, every attribute and the interaction-state mask.
    subject: u64,
    /// Interaction state (hover/focus/...) used for the exact comparison.
    state: u8,
    /// Ancestor-chain key used to skip context-selector evaluation: equal keys
    /// mean every safe selector reads the same ancestor inputs. Computed on the
    /// first cross-parent comparison so documents that only share siblings pay
    /// nothing for it.
    context_key: Option<u128>,
    /// Computed-style cache key of the element's parent, when it has one. Equal
    /// keys mean equal inherited styles, so children of different parents can
    /// share only when these keys agree.
    parent_key: Option<u128>,
    /// This element's candidate list, kept so the context results below can
    /// be built lazily on the first cross-parent probe instead of eagerly
    /// for every recorded element (same-parent sharing never reads them).
    candidates: Box<[Candidate]>,
    /// Whether any of this element's candidates depends on context (ancestor,
    /// sibling or structural state). When both sides are false, revalidation is
    /// a no-op and `can_share` can return before computing ancestor keys.
    has_context: bool,
    /// Context-dependent candidates of this element and their match results,
    /// built on first cross-parent use. Cross-parent revalidation must
    /// compare the union of both candidate lists, because an ancestor key
    /// can be pruned on one side of the comparison.
    context: Option<ContextResults>,
    /// A shadow-tree rule was part of the candidate list; cross-parent matching
    /// would evaluate it outside its origin, so such elements stay same-parent.
    shadowed: bool,
}

/// A proven style-sharing hit: the source node plus the style payload and
/// declaration key to install for the node being resolved.
pub(crate) struct SharedRecord {
    pub(crate) node: NodeId,
    pub(crate) style: crate::properties::ComputedStyle,
    pub(crate) style_key: u128,
}

/// Move-to-front cache of elements whose computed record can be reused,
/// bucketed by the `(subject, state)` key `can_share` gates on first.
///
/// Entries live in reusable slots rather than a `HashMap<NodeId, _>`: a sharing
/// hit only replaces the slot's node and moves it to the front of the recency
/// list. The bucket key (subject/state) is unchanged by definition, so no map
/// removal/insertion, bucket rebuild or entry allocation happens on the hot
/// reuse path (26k of 28k elements on large tables).
pub(crate) struct SharingCache {
    slots: Vec<Option<SharingEntry>>,
    free_slots: Vec<usize>,
    /// Slot ids per `(subject, state)` bucket, most recently used first.
    buckets: HashMap<(u64, u8), Vec<usize>, FastBuildHasher>,
    /// Global recency order (front = most recent) for bounded eviction.
    recency: Vec<usize>,
    /// Subject/state computed by the most recent `lookup`, reused by the
    /// `record` call that immediately follows it for the same node in
    /// `resolve_single_element` (hashing every attribute twice per element
    /// measurably costs several ms on large documents).
    last_subject: Option<(NodeId, u64, u8)>,
    /// Revalidation results for context-only selectors, keyed by rule/selector and
    /// parent. Siblings with equal attributes share the ancestor context; only
    /// selectors with sibling combinators or positional subject pseudos opt out.
    context_matches: std::collections::HashSet<(u32, u32, NodeId), FastBuildHasher>,
}

impl SharingCache {
    pub(crate) fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_slots: Vec::new(),
            buckets: HashMap::default(),
            recency: Vec::new(),
            last_subject: None,
            context_matches: std::collections::HashSet::with_hasher(FastBuildHasher),
        }
    }

    /// Returns an already resolved element provably interchangeable with `node`.
    ///
    /// `candidates` is the selector list the rule index produced for `node`;
    /// `parent_key` is the parent's computed-style cache key, which extends
    /// sharing to equal siblings under different but identically styled parents
    /// (table cells in different rows).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lookup(
        &mut self,
        doc: &Document,
        collection: &StyleCollection,
        node: NodeId,
        parent_key: Option<u128>,
        projection: &ContextProjection,
        candidates: &[Candidate],
        context_cache: &mut HashMap<NodeId, u128, FastBuildHasher>,
        ancestor_position_cache: &mut HashMap<NodeId, u128, FastBuildHasher>,
        position_cache: &mut HashMap<NodeId, Option<u128>, FastBuildHasher>,
    ) -> Option<SharedRecord> {
        let state = state_mask(doc, node);
        let subject = subject_key(doc, node, state);
        self.last_subject = Some((node, subject, state));
        let mut lookup = Lookup::new(
            node,
            subject,
            state,
            parent_key,
            projection,
            context_cache,
            ancestor_position_cache,
            position_cache,
        );
        // Probe only the equal-(subject, state) bucket: `can_share`'s first
        // gate rejects every other entry, so the first match found here is
        // the same entry the previous whole-list scan returned.
        let found_slot = {
            let SharingCache {
                slots,
                buckets,
                context_matches,
                ..
            } = self;
            let mut found_slot = None;
            if let Some(bucket) = buckets.get(&(subject, state)) {
                for &slot in bucket.iter() {
                    let Some(entry) = slots.get_mut(slot).and_then(|slot| slot.as_mut()) else {
                        continue;
                    };
                    if can_share(
                        doc,
                        collection,
                        entry,
                        &mut lookup,
                        candidates,
                        context_matches,
                    ) {
                        found_slot = Some(slot);
                        break;
                    }
                }
            }
            found_slot
        };
        let slot = found_slot?;
        let hit = self.slots.get(slot)?.as_ref()?.node;
        #[cfg(test)]
        SHARING_HITS.with(|hits| hits.set(hits.get() + 1));
        // The shared node replaces the source entry: it is provably equivalent
        // and, being the latest sibling, is the cheapest candidate for the next
        // element in the same parent. Its context results follow from the proven
        // equivalence: overlapping selectors keep the source result and selectors
        // that only appear in the node's list were proven non-matching above.
        let has_context = candidates
            .iter()
            .any(|candidate| candidate.context_dependent);
        let (style, style_key) = {
            let entry = self.slots.get(slot)?.as_ref()?;
            (entry.style.clone(), entry.style_key)
        };
        let context_key = lookup.context;
        if !has_context {
            // No context selectors: revalidation is skipped by `can_share`, so the
            // candidate list is never needed for this entry. Mutate the slot in place
            // instead of moving the whole entry out and back in.
            let entry = self.slots.get_mut(slot)?.as_mut()?;
            entry.node = node;
            entry.subject = subject;
            entry.state = state;
            entry.context_key = context_key;
            entry.parent_key = parent_key;
            entry.candidates = Box::default();
            entry.has_context = false;
            entry.context = None;
            entry.shadowed = is_shadowed(candidates);
        } else {
            let same_candidates = self
                .slots
                .get(slot)
                .and_then(|slot| slot.as_ref())
                .is_some_and(|entry| entry.candidates.as_ref() == candidates);
            if same_candidates {
                let entry = self.slots.get_mut(slot)?.as_mut()?;
                entry.node = node;
                entry.subject = subject;
                entry.state = state;
                entry.context_key = context_key;
                entry.parent_key = parent_key;
            } else {
                let build_started =
                    crate::cascade::profile::enabled().then(std::time::Instant::now);
                let mut entry = self.slots[slot].take()?;
                let source_context = entry.context.take();
                let Some((built, shadowed)) =
                    build_context(doc, collection, node, candidates, source_context.as_deref())
                else {
                    // Keep the cache consistent with the old early return: the
                    // source entry is not reinserted when context construction hits
                    // the match budget.
                    self.recency.retain(|&candidate| candidate != slot);
                    let key = (subject, state);
                    let mut empty = false;
                    if let Some(bucket) = self.buckets.get_mut(&key) {
                        bucket.retain(|&candidate| candidate != slot);
                        empty = bucket.is_empty();
                    }
                    if empty {
                        self.buckets.remove(&key);
                    }
                    self.free_slots.push(slot);
                    return Some(SharedRecord {
                        node: hit,
                        style,
                        style_key,
                    });
                };
                if let Some(started) = build_started {
                    crate::cascade::profile::add(
                        &crate::cascade::profile::SHARE_BUILD_NS,
                        started.elapsed(),
                    );
                }
                self.slots[slot] = Some(SharingEntry {
                    node,
                    style: entry.style,
                    style_key: entry.style_key,
                    subject,
                    state,
                    context_key,
                    parent_key,
                    candidates: candidates.to_vec().into_boxed_slice(),
                    has_context: true,
                    context: Some(built),
                    shadowed,
                });
            }
        }
        self.touch_slot(slot);
        Some(SharedRecord {
            node: hit,
            style,
            style_key,
        })
    }

    /// Records a cold-resolved `node` as a candidate for later elements.
    pub(crate) fn record(
        &mut self,
        doc: &Document,
        node: NodeId,
        parent_key: Option<u128>,
        candidates: &[Candidate],
        style: crate::properties::ComputedStyle,
        style_key: u128,
    ) {
        if !is_shareable(doc, node) {
            return;
        }
        // Reuse the subject/state `lookup` just computed for this node
        // when present (the resolve loop always pairs the two calls).
        let (subject, state) = match self.last_subject {
            Some((n, subject, state)) if n == node => (subject, state),
            _ => {
                let state = state_mask(doc, node);
                (subject_key(doc, node, state), state)
            }
        };
        // Replacing a prior entry for the same node (tests / rare re-record)
        // keeps the old contract without hashing every lookup hit.
        if let Some(slot) = self
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|entry| entry.node == node))
        {
            self.recency.retain(|&candidate| candidate != slot);
            self.clear_slot(slot);
        }
        // The shadow flag is a cheap scan over the entry's rules, so it is
        // computed now; the context-dependent selector results are built
        // lazily on the first cross-parent probe (see `can_share`).
        let has_context = candidates
            .iter()
            .any(|candidate| candidate.context_dependent);
        let shadowed = is_shadowed(candidates);
        let stored_candidates = if has_context {
            candidates.to_vec().into_boxed_slice()
        } else {
            Box::default()
        };
        let slot = match self.free_slots.pop() {
            Some(slot) => slot,
            None => {
                self.slots.push(None);
                self.slots.len() - 1
            }
        };
        self.slots[slot] = Some(SharingEntry {
            node,
            style,
            style_key,
            subject,
            state,
            context_key: None,
            parent_key,
            candidates: stored_candidates,
            has_context,
            context: None,
            shadowed,
        });
        self.buckets
            .entry((subject, state))
            .or_default()
            .insert(0, slot);
        self.recency.insert(0, slot);
        while self.recency.len() > MAX_SHARING_CANDIDATES {
            let evicted = self.recency.pop().expect("recency non-empty");
            self.clear_slot(evicted);
        }
    }

    /// Moves `slot` to the front of the recency list without touching the map.
    fn touch_slot(&mut self, slot: usize) {
        if self.recency.first() == Some(&slot) {
            return;
        }
        if let Some(pos) = self.recency.iter().position(|&candidate| candidate == slot) {
            self.recency.remove(pos);
            self.recency.insert(0, slot);
        }
    }

    /// Clears a slot and its bucket membership, returning it to the free list.
    fn clear_slot(&mut self, slot: usize) {
        let Some(entry) = self.slots[slot].take() else {
            return;
        };
        let key = (entry.subject, entry.state);
        let mut empty = false;
        if let Some(bucket) = self.buckets.get_mut(&key) {
            bucket.retain(|&candidate| candidate != slot);
            empty = bucket.is_empty();
        }
        if empty {
            self.buckets.remove(&key);
        }
        self.free_slots.push(slot);
    }
}

/// Whether `node` may ever be reused.
///
/// Elements with an id are unique match targets, `<template>` owns a separate
/// contents fragment and modal `<dialog>`s compute a backdrop colour outside the
/// shared record, so all three stay on the full path.
fn is_shareable(doc: &Document, node: NodeId) -> bool {
    let Some(element) = doc.node(node).as_element() else {
        return false;
    };
    element.get_attribute(doc, "id").is_none()
        && element.template_contents.is_none()
        && !crate::state::is_modal(doc, node)
}

/// Whether any candidate belongs to a shadow-tree rule.
fn is_shadowed(candidates: &[Candidate]) -> bool {
    candidates.iter().any(|candidate| candidate.shadowed)
}

#[cfg(test)]
thread_local! {
    /// Test-only count of records reused through [`SharingCache`].
    static SHARING_HITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_sharing_hits() {
    SHARING_HITS.with(|hits| hits.set(0));
}

#[cfg(test)]
pub(crate) fn sharing_hits() -> usize {
    SHARING_HITS.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use megi_core::{Attribute, Namespace};

    #[test]
    fn sharing_candidates_are_bounded_and_most_recent_first() {
        let mut doc = Document::new();
        let body = doc.create_element(Namespace::Html, "body", vec![]);
        doc.append_child(doc.root(), body);
        let mut ids = Vec::new();
        for _ in 0..(MAX_SHARING_CANDIDATES + 10) {
            let class_x = Attribute::new(doc.name_pool_mut(), "class", "x");
            let span = doc.create_element(Namespace::Html, "span", vec![class_x]);
            doc.append_child(body, span);
            ids.push(span);
        }

        let mut cache = SharingCache::new();
        for &id in &ids {
            cache.record(
                &doc,
                id,
                None,
                &[],
                crate::properties::ComputedStyle::initial(),
                0,
            );
        }

        assert_eq!(cache.recency.len(), MAX_SHARING_CANDIDATES);
        let recent: Vec<NodeId> = cache
            .recency
            .iter()
            .filter_map(|&slot| {
                cache
                    .slots
                    .get(slot)
                    .and_then(|slot| slot.as_ref())
                    .map(|entry| entry.node)
            })
            .collect();
        assert_eq!(recent.len(), MAX_SHARING_CANDIDATES);
        assert_eq!(recent[0], *ids.last().expect("last span"));
        assert!(!recent.contains(&ids[0]), "the oldest candidate is evicted");
    }
}
