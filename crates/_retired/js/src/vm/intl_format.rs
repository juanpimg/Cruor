//! Native `toLocaleString`/`toLocaleDateString`/`toLocaleTimeString`
//! formatting for Number and Date values (ECMA-402 subset): the VM has no
//! reachable `Number.prototype`/`Date.prototype` objects, so the prelude
//! patches cannot attach there; these handlers mirror the prelude Intl
//! tables (group/decimal separators and locale date order).

use super::Vm;
use super::dom_host_state::prop_by_name;
use super::value::Value;

fn locale_arg(args: &[Value], heap: &super::heap::Heap) -> String {
    match args.first() {
        Some(v @ (Value::Str(_) | Value::Obj(_))) => {
            let text = v.format(heap);
            if text.is_empty() {
                "en-US".to_owned()
            } else {
                text
            }
        }
        _ => "en-US".to_owned(),
    }
}

fn separators(locale: &str) -> (&'static str, &'static str) {
    let key = locale.to_ascii_lowercase();
    let lang = key.split('-').next().unwrap_or("en");
    match lang {
        "es" | "de" | "pt" => (".", ","),
        "fr" => ("\u{202f}", ","),
        _ => (",", "."),
    }
}

fn date_order(locale: &str) -> [&'static str; 3] {
    let key = locale.to_ascii_lowercase();
    if key == "en-gb" {
        ["d", "m", "y"]
    } else if key.split('-').next() == Some("en") {
        ["m", "d", "y"]
    } else {
        ["d", "m", "y"]
    }
}

fn option_obj(args: &[Value], index: usize) -> Option<super::value::ObjId> {
    match args.get(index) {
        Some(Value::Obj(obj)) => Some(*obj),
        _ => None,
    }
}

fn option_i32(
    obj: Option<super::value::ObjId>,
    name: &str,
    heap: &super::heap::Heap,
) -> Option<i32> {
    obj.and_then(|o| prop_by_name(o, name, heap))
        .map(|v| v.to_i32(heap))
}

/// `Number.prototype.toLocaleString(locale, options)` (id 1104).
pub(super) fn number_to_locale(this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    let heap = &mut vm.heap;
    let n = match this_val {
        Value::Int(i) => f64::from(i),
        Value::Num(x) => x,
        Value::Obj(obj) => prop_by_name(obj, "value", heap).map_or(0.0, |v| v.to_f64(heap)),
        other => other.to_f64(heap),
    };
    if !n.is_finite() {
        let text = if n.is_nan() {
            "NaN"
        } else if n > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        };
        return Value::Str(heap.intern(text));
    }
    let locale = locale_arg(args, heap);
    let (group, decimal) = separators(&locale);
    let opts = option_obj(args, 1);
    let min_frac =
        option_i32(opts, "minimumFractionDigits", heap).map_or(0, |v| v.clamp(0, 20)) as usize;
    let max_frac = option_i32(opts, "maximumFractionDigits", heap)
        .map_or_else(|| min_frac.max(3), |v| (v as usize).clamp(min_frac, 20));
    let grouping = !matches!(
        opts.and_then(|o| prop_by_name(o, "useGrouping", heap)),
        Some(Value::Bool(false))
    );
    let fixed = format!("{:.*}", max_frac, n.abs());
    let (mut integer, mut frac) = match fixed.split_once('.') {
        Some((i, f)) => (i.to_owned(), f.to_owned()),
        None => (fixed, String::new()),
    };
    while frac.len() > min_frac && frac.ends_with('0') {
        frac.pop();
    }
    if grouping {
        let mut grouped = String::new();
        let bytes = integer.as_bytes();
        let mut end = bytes.len();
        while end > 0 {
            let start = end.saturating_sub(3);
            if !grouped.is_empty() {
                grouped.insert_str(0, group);
            }
            grouped.insert_str(0, &integer[start..end]);
            end = start;
        }
        integer = grouped;
    }
    let mut out = String::new();
    if n < 0.0 {
        out.push('-');
    }
    out.push_str(&integer);
    if !frac.is_empty() {
        out.push_str(decimal);
        out.push_str(&frac);
    }
    Value::Str(heap.intern(&out))
}

/// Date locale formatting (ids 1105 toLocaleString, 1106
/// toLocaleDateString, 1107 toLocaleTimeString).
pub(super) fn date_to_locale(id: u16, this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    let heap = &mut vm.heap;
    let ms = match this_val {
        Value::Obj(obj) => prop_by_name(obj, "__dateMs", heap).map_or(f64::NAN, |v| v.to_f64(heap)),
        _ => f64::NAN,
    };
    if !ms.is_finite() {
        return Value::Str(heap.intern("Invalid Date"));
    }
    let locale = locale_arg(args, heap);
    let lang = locale
        .split('-')
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase();
    let order = date_order(&locale);
    let opts = option_obj(args, 1);
    let has_field = |names: &[&str]| {
        opts.is_some_and(|o| names.iter().any(|n| prop_by_name(o, n, heap).is_some()))
    };
    let has_date_field = has_field(&["year", "month", "day", "dateStyle"]);
    let has_time_field = has_field(&["hour", "minute", "second", "timeStyle"]);
    let (want_date, want_time) = match id {
        1106 => (true, has_date_field && has_time_field),
        1107 => (has_time_field && has_date_field, true),
        _ => {
            if has_date_field || has_time_field {
                (has_date_field, has_time_field)
            } else {
                (true, true)
            }
        }
    };
    let (year, month, day, hour, minute, second, _, _) = super::date_calc::fields_from_epoch_ms(ms);
    let parts = [
        ("y", year.to_string()),
        ("m", format!("{:02}", month + 1)),
        ("d", format!("{:02}", day)),
    ];
    let date_part = order
        .iter()
        .map(|key| {
            parts
                .iter()
                .find(|(k, _)| k == key)
                .map_or("", |(_, v)| v.as_str())
        })
        .collect::<Vec<_>>()
        .join("/");
    let time_part = format!("{hour:02}:{minute:02}:{second:02}");
    let text = match (want_date, want_time) {
        (true, true) => format!(
            "{date_part}{}{time_part}",
            if lang == "en" { ", " } else { " " }
        ),
        (true, false) => date_part,
        _ => time_part,
    };
    Value::Str(heap.intern(&text))
}
