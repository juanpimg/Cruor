//! Property lookup and assignment for function values, including `__proto__`
//! and the builtin `prototype`/`name`/`call`/`apply`/`bind` properties.

use super::exec::Vm;
use super::value::{FuncId, StrId, Value};

impl Vm {
    pub(super) fn exec_get_func_prop(&mut self, func_id: FuncId, key: StrId) -> Value {
        // Name dispatch without allocating the decoded key string.
        if self.heap.str_eq_ascii(key, "__proto__") {
            if let Some(super_id) = self.heap.function(func_id).and_then(|f| f.super_ctor) {
                return Value::Func(super_id);
            }
            return self
                .heap
                .function_proto
                .map_or(Value::Undefined, Value::Obj);
        }
        if self.heap.str_eq_ascii(key, "prototype") {
            return Value::Obj(self.heap.ensure_function_prototype(func_id));
        }
        if self.heap.str_eq_ascii(key, "name") {
            return self
                .heap
                .function(func_id)
                .and_then(|func| func.name)
                .map_or(Value::Undefined, Value::Str);
        }
        if self.heap.str_eq_ascii(key, "call") {
            return Value::NativeFunc(200);
        }
        if self.heap.str_eq_ascii(key, "apply") {
            return Value::NativeFunc(201);
        }
        if self.heap.str_eq_ascii(key, "bind") {
            return Value::NativeFunc(202);
        }
        let mut cur = Some(func_id);
        while let Some(fid) = cur {
            let Some(f) = self.heap.function(fid) else {
                break;
            };
            if let Some(props) = f.props
                && let Some((val, _)) = self.heap.get_prop(props, key)
            {
                return val;
            }
            cur = f.super_ctor;
        }
        if self.heap.str_eq_ascii(key, "toString") {
            Value::NativeFunc(523)
        } else {
            Value::Undefined
        }
    }

    pub(super) fn exec_set_func_prop(&mut self, func_id: FuncId, key: StrId, val: Value) {
        if self.heap.str_eq_ascii(key, "__proto__") {
            match val {
                Value::Func(super_id) => {
                    if let Some(func) = self.heap.function_mut(func_id) {
                        func.super_ctor = Some(super_id);
                    }
                }
                Value::Null => {
                    if let Some(func) = self.heap.function_mut(func_id) {
                        func.super_ctor = None;
                    }
                }
                _ => {}
            }
            return;
        }
        if self.heap.str_eq_ascii(key, "prototype") {
            if let Value::Obj(oid) = val
                && let Some(func) = self.heap.function_mut(func_id)
            {
                func.prototype = Some(oid);
            }
            return;
        }
        let existing = self.heap.function(func_id).and_then(|f| f.props);
        let props = match existing {
            Some(oid) => oid,
            None => {
                let oid = self.heap.alloc_object(None);
                if let Some(func) = self.heap.function_mut(func_id) {
                    func.props = Some(oid);
                }
                oid
            }
        };
        self.heap.set_prop(props, key, val);
    }
}
