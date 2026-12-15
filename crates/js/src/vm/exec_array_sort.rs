//! `Array.prototype.sort` for the native VM (ECMA-262 §23.1.3.30).

use super::exec::Vm;
use super::exec_array::call_any;
use super::value::Value;

/// Splits `undefined` to the end (holes and undefined compare last), compares
/// strings by UTF-16 code units by default, or calls the comparator and
/// converts its result to a number. The merge sort is stable (ES2019).
pub(super) fn stable_sort_values(vm: &mut Vm, items: &mut Vec<Value>, comparator: Option<Value>) {
    let compare = |vm: &mut Vm, a: Value, b: Value| -> std::cmp::Ordering {
        match (a, b) {
            (Value::Undefined, Value::Undefined) => std::cmp::Ordering::Equal,
            (Value::Undefined, _) => std::cmp::Ordering::Greater,
            (_, Value::Undefined) => std::cmp::Ordering::Less,
            _ => {
                let comparator = comparator
                    .filter(|callee| matches!(callee, Value::Func(_) | Value::NativeFunc(_)));
                if let Some(callee) = comparator {
                    let order = call_any(vm, callee, Value::Undefined, vec![a, b]).to_f64(&vm.heap);
                    if order.is_nan() {
                        std::cmp::Ordering::Equal
                    } else if order < 0.0 {
                        std::cmp::Ordering::Less
                    } else if order > 0.0 {
                        std::cmp::Ordering::Greater
                    } else {
                        std::cmp::Ordering::Equal
                    }
                } else {
                    let left = a.format_units(&vm.heap);
                    let right = b.format_units(&vm.heap);
                    left.cmp(&right)
                }
            }
        }
    };
    let len = items.len();
    if len < 2 {
        return;
    }
    let mut buffer = items.clone();
    let mut width = 1_usize;
    while width < len {
        let mut left = 0_usize;
        while left < len {
            let middle = (left + width).min(len);
            let right = (middle + width).min(len);
            let mut i = left;
            let mut j = middle;
            for slot in buffer.iter_mut().take(right).skip(left) {
                let take_left = if i >= middle {
                    false
                } else if j >= right {
                    true
                } else {
                    compare(vm, items[i], items[j]) != std::cmp::Ordering::Greater
                };
                if take_left {
                    *slot = items[i];
                    i += 1;
                } else {
                    *slot = items[j];
                    j += 1;
                }
            }
            left = right;
        }
        std::mem::swap(items, &mut buffer);
        width *= 2;
    }
}
