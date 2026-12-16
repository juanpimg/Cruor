//! Static invariants of the host-routed native id registry.
//!
//! Servo-style invariant lint: the registry must stay sorted, bounded and
//! unique, and the documented sample ids must keep resolving to their owner.
//!
//! PENDING_VERIFY: cargo test -p megi-js --test native_ids_tests

use megi_js::vm::native_ids::{NATIVE_IDS, route_owner};

/// Bounds of the host-routed id space tracked by the registry.
const FIRST_ID: u16 = 350;
const LAST_ID: u16 = 1157;

#[test]
fn routes_known_ids_to_their_owner() {
    assert_eq!(route_owner(470), Some("dom_providers"));
    assert_eq!(route_owner(1081), Some("dom_net_canvas"));
    assert_eq!(route_owner(1116), Some("dom_cssom"));
}

#[test]
fn ids_outside_the_registry_have_no_owner() {
    assert_eq!(route_owner(0), None);
    assert_eq!(route_owner(FIRST_ID - 1), None);
    assert_eq!(route_owner(LAST_ID + 1), None);
    assert_eq!(route_owner(u16::MAX), None);
}

#[test]
fn ranges_are_sorted_bounded_and_unique() {
    assert!(!NATIVE_IDS.ranges().is_empty(), "empty native id registry");
    let mut previous_last: Option<u16> = None;
    for &(first, last, owner, description) in NATIVE_IDS.ranges() {
        assert!(first <= last, "inverted range {first}..={last}");
        assert!(
            first >= FIRST_ID && last <= LAST_ID,
            "range {first}..={last} outside {FIRST_ID}..={LAST_ID}"
        );
        assert!(!owner.is_empty(), "range {first}..={last} has no owner");
        assert!(
            !description.is_empty(),
            "range {first}..={last} has no description"
        );
        if let Some(previous) = previous_last {
            assert!(
                first > previous,
                "overlapping ranges: {first} starts before {previous}"
            );
        }
        previous_last = Some(last);
    }
}

#[test]
fn every_registered_id_resolves_to_its_owner() {
    for &(first, last, owner, _) in NATIVE_IDS.ranges() {
        let middle = first + (last - first) / 2;
        for id in [first, middle, last] {
            assert_eq!(route_owner(id), Some(owner), "id {id} of {first}..={last}");
        }
    }
}
