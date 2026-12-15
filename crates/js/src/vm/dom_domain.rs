//! `document.domain` (HTML §4.2.4): effective-domain getter and suffix setter.

use super::dom_web_apis::WebApiState;
use super::exec::Vm;
use super::value::Value;

/// Returns the effective domain of an HTTP(S) URL (host lowercased, port and
/// credentials removed); opaque schemes have an empty domain.
pub(super) fn effective_domain(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return String::new();
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return String::new();
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.is_empty() {
        return String::new();
    }
    let host = host_port.split(':').next().unwrap_or(host_port);
    host.to_ascii_lowercase()
}

/// Dispatches the native ids for the `document.domain` accessor.
pub(super) fn handle_domain_api(
    id: u16,
    state: &mut WebApiState,
    args: &[Value],
    vm: &mut Vm,
) -> Value {
    match id {
        1214 => Value::Str(vm.heap.intern(&state.domain)),
        1215 => {
            let requested = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let current = state.domain.clone();
            let allowed = !current.is_empty()
                && (requested == current || current.ends_with(&format!(".{requested}")));
            if allowed {
                state.domain = requested;
            } else {
                super::dom_interfaces::throw_named(
                    vm,
                    "SecurityError",
                    "Failed to set the 'domain' property on 'Document': The provided value is not a suffix of the current domain.",
                );
            }
            Value::Undefined
        }
        _ => Value::Undefined,
    }
}
