//! `String.prototype.replace` for string and RegExp patterns
//! (ECMA-262 section 22.1.3.15), including GetSubstitution and
//! function replacements. Split from `exec_string` for the size cap.

use super::Vm;
use super::exec_regexp::{RegexMatch, find};
use super::exec_string::arg_units;
use super::value::Value;

/// `(pattern units, flags text)` when `value` is one of our RegExp objects
/// (carrying `__pattern`/`__flags`), else `None`.
fn regexp_parts(vm: &Vm, value: Value) -> Option<(Vec<u16>, String)> {
    let Value::Obj(obj) = value else {
        return None;
    };
    let pattern = match vm.heap.find_prop_name(obj, "__pattern")? {
        Value::Str(id) => vm.heap.get_units(id).to_vec(),
        other => other.format(&vm.heap).encode_utf16().collect(),
    };
    let flags = vm
        .heap
        .find_prop_name(obj, "__flags")
        .map_or_else(String::new, |v| v.format(&vm.heap));
    Some((pattern, flags))
}

/// ECMA-262 22.1.3.15.1 GetSubstitution: expands `$$`, `$&`, `$``, `$'`,
/// `$n`/`$nn` and `$<name>`. Unknown references stay literal, matching
/// the spec's "replacement is the dollar followed by the digits" rule.
fn substitute(replacement: &[u16], subject: &[u16], matched: &RegexMatch) -> Vec<u16> {
    const DOLLAR: u16 = b'$' as u16;
    let captures = matched.groups.len().saturating_sub(1);
    let has_named = matched.names.iter().skip(1).any(Option::is_some);
    let mut out: Vec<u16> = Vec::with_capacity(replacement.len());
    let mut i = 0usize;
    while i < replacement.len() {
        if replacement[i] != DOLLAR || i + 1 >= replacement.len() {
            out.push(replacement[i]);
            i += 1;
            continue;
        }
        match replacement[i + 1] {
            c if c == b'$' as u16 => {
                out.push(DOLLAR);
                i += 2;
            }
            c if c == b'&' as u16 => {
                out.extend_from_slice(&subject[matched.start..matched.end]);
                i += 2;
            }
            c if c == b'`' as u16 => {
                out.extend_from_slice(&subject[..matched.start]);
                i += 2;
            }
            c if c == b'\'' as u16 => {
                out.extend_from_slice(&subject[matched.end..]);
                i += 2;
            }
            c if c == b'<' as u16 => {
                let rest = &replacement[i + 2..];
                let Some(close) = rest.iter().position(|&u| u == b'>' as u16) else {
                    out.push(DOLLAR);
                    i += 1;
                    continue;
                };
                if has_named {
                    let name = String::from_utf16_lossy(&rest[..close]);
                    if let Some((index, _)) = matched
                        .names
                        .iter()
                        .enumerate()
                        .skip(1)
                        .find(|(_, n)| n.as_deref() == Some(name.as_str()))
                        && let Some(Some((s, e))) = matched.groups.get(index).copied()
                    {
                        out.extend_from_slice(&subject[s..e]);
                    }
                    i += 2 + close + 1;
                } else {
                    out.push(DOLLAR);
                    i += 1;
                }
            }
            c if (b'1' as u16..=b'9' as u16).contains(&c) => {
                let d1 = (c - b'0' as u16) as usize;
                let two = replacement.get(i + 2).copied();
                let two_digit = two
                    .filter(|d| (b'0' as u16..=b'9' as u16).contains(d))
                    .map(|d| d1 * 10 + (d - b'0' as u16) as usize);
                let (index, len) = match two_digit {
                    Some(index) if index <= captures => (index, 3),
                    _ if d1 <= captures => (d1, 2),
                    _ => {
                        out.push(DOLLAR);
                        i += 1;
                        continue;
                    }
                };
                if let Some(Some((s, e))) = matched.groups.get(index).copied() {
                    out.extend_from_slice(&subject[s..e]);
                }
                i += len;
            }
            _ => {
                out.push(DOLLAR);
                i += 1;
            }
        }
    }
    out
}

/// Replacement text for one match: a function receives
/// `(match, ...captures, offset, string)` (this = undefined); any other value
/// goes through GetSubstitution of its string form.
fn replacement_piece(
    vm: &mut Vm,
    replacement: Value,
    subject: &[u16],
    matched: &RegexMatch,
) -> Vec<u16> {
    match replacement {
        Value::Func(func) => {
            let whole = vm.heap.intern_units(&subject[matched.start..matched.end]);
            let mut callback_args = vec![Value::Str(whole)];
            for group in matched.groups.iter().skip(1) {
                callback_args.push(match group {
                    Some((s, e)) => Value::Str(vm.heap.intern_units(&subject[*s..*e])),
                    None => Value::Undefined,
                });
            }
            callback_args.push(Value::Int(matched.start as i32));
            let input = vm.heap.intern_units(subject);
            callback_args.push(Value::Str(input));
            let result = vm.call_callback_with_this(func, Value::Undefined, callback_args);
            match result {
                Value::Str(id) => vm.heap.get_units(id).to_vec(),
                other => other.format(&vm.heap).encode_utf16().collect(),
            }
        }
        other => {
            let text = arg_units(&vm.heap, &other);
            substitute(&text, subject, matched)
        }
    }
}

/// `String.prototype.replace(search, replacement)`. Our engine has no
/// `Symbol.replace`, so RegExp detection goes through `__pattern`; string
/// patterns replace only their first occurrence.
pub(super) fn string_replace(this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    let Value::Str(sid) = this_val else {
        return Value::Undefined;
    };
    let subject = vm.heap.get_units(sid).to_vec();
    let search = args.first().copied().unwrap_or(Value::Undefined);
    let replacement = args.get(1).copied().unwrap_or(Value::Undefined);
    let mut out: Vec<u16> = Vec::with_capacity(subject.len());
    let mut last_end = 0usize;
    let mut matched_any = false;
    if let Some((pattern, flags)) = regexp_parts(vm, search) {
        let global = flags.contains('g');
        let mut pos = 0usize;
        while let Some(matched) = find(&pattern, &flags, &subject, pos, flags.contains('y')) {
            matched_any = true;
            out.extend_from_slice(&subject[last_end..matched.start]);
            let piece = replacement_piece(vm, replacement, &subject, &matched);
            out.extend_from_slice(&piece);
            last_end = matched.end;
            if !global {
                break;
            }
            // Empty matches advance one unit so a global loop terminates
            // (surrogate-pair aware advancement is a documented subset gap).
            pos = if matched.end > matched.start {
                matched.end
            } else {
                matched.end + 1
            };
            if pos > subject.len() {
                break;
            }
        }
    } else {
        let needle = arg_units(&vm.heap, &search);
        if let Some(at) = subject
            .windows(needle.len().max(1))
            .position(|window| needle.is_empty() || window == needle.as_slice())
        {
            matched_any = true;
            let matched = RegexMatch {
                start: at,
                end: at + needle.len(),
                groups: vec![Some((at, at + needle.len()))],
                names: vec![None],
            };
            out.extend_from_slice(&subject[..at]);
            let piece = replacement_piece(vm, replacement, &subject, &matched);
            out.extend_from_slice(&piece);
            last_end = matched.end;
        }
    }
    if !matched_any {
        return Value::Str(sid);
    }
    out.extend_from_slice(&subject[last_end..]);
    Value::Str(vm.heap.intern_units(&out))
}
