//! `location` object: live URL component views over the host state URL
//! (HTML 7.1.4), kept in their own module for the per-file size cap.

use std::sync::{Arc, Mutex, PoisonError};

use super::dom_host_state::NativeHostState;
use super::heap::Heap;
use super::value::ObjId;
use super::value::Value;

type UrlParts = (String, String, String, String, String, String, String);

/// Splits a URL into (protocol, host, hostname, pathname, search, hash, origin).
pub(super) fn url_parts(url: &str) -> UrlParts {
    let (protocol, after_scheme) = url
        .split_once("://")
        .map_or(("", url), |(p, rest)| (p, rest));
    let proto_str = if protocol.is_empty() {
        String::new()
    } else {
        format!("{protocol}:")
    };
    let (host, rest) = after_scheme
        .split_once('/')
        .map_or((after_scheme, ""), |(h, r)| (h, r));
    let path_full = if protocol.is_empty() {
        url.to_owned()
    } else {
        format!("/{rest}")
    };
    let (path_no_hash, hash) = path_full
        .split_once('#')
        .map_or((path_full.as_str(), String::new()), |(a, b)| {
            (a, format!("#{b}"))
        });
    let (pathname, search) = path_no_hash
        .split_once('?')
        .map_or((path_no_hash, String::new()), |(a, b)| (a, format!("?{b}")));
    let origin = if protocol.is_empty() || host.is_empty() {
        "null".to_owned()
    } else {
        format!("{protocol}://{host}")
    };
    (
        proto_str,
        host.to_owned(),
        host.split(':').next().unwrap_or(host).to_owned(),
        pathname.to_owned(),
        search,
        hash,
        origin,
    )
}

/// Installs the `location` global: every component is an accessor over the
/// live host URL, so navigation (assign/replace/reload) is visible at once.
pub(super) fn install_location(heap: &mut Heap, global_obj: ObjId, url: &str) {
    let loc = heap.alloc_object(None);
    // href is live too (getter 470 reads the host URL).
    let href = heap.intern("href");
    let href_aid = heap.alloc_accessor(super::value::Accessor {
        get: Some(Value::NativeFunc(470)),
        set: None,
    });
    heap.set_prop(loc, href, Value::Accessor(href_aid));
    let _ = url;
    for (name, id) in [
        ("protocol", 1245_u16),
        ("host", 1246),
        ("hostname", 1247),
        ("origin", 1248),
        ("pathname", 1249),
        ("search", 1250),
        ("hash", 1251),
    ] {
        let key = heap.intern(name);
        let aid = heap.alloc_accessor(super::value::Accessor {
            get: Some(Value::NativeFunc(id)),
            set: None,
        });
        heap.set_prop(loc, key, Value::Accessor(aid));
    }
    // HTML 7.1.4: String(location) is its href (sites do `new URL(location)`).
    for name in ["toString", "valueOf"] {
        let key = heap.intern(name);
        heap.set_prop(loc, key, Value::NativeFunc(470));
    }
    let k = heap.intern("location");
    heap.set_prop(global_obj, k, Value::Obj(loc));
}

/// Reads one component of the current URL (ids 1245..=1251).
pub(super) fn handle_location_component(
    id: u16,
    state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Value {
    let url = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .url
        .clone();
    let (protocol, host, hostname, pathname, search, hash, origin) = url_parts(&url);
    let text = match id {
        1245 => protocol,
        1246 => host,
        1247 => hostname,
        1248 => origin,
        1249 => pathname,
        1250 => search,
        _ => hash,
    };
    Value::Str(heap.intern(&text))
}
