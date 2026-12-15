//! Unified callable dispatch for JS/native/bound/WebAssembly targets.
//!
//! Split from `exec_function_native.rs` to keep that file under the
//! AGENTS.md §4 500-line cap.

use super::super::exec::Vm;
use super::super::token::VmError;
use super::super::value::Value;
use super::exec_extra_native::{
    GET_OWN_PROPERTY_DESCRIPTOR, GET_OWN_PROPERTY_NAMES, PROPERTY_IS_ENUMERABLE,
    TYPED_ARRAY_BYTE_LENGTH,
};
use super::exec_function_native::MAX_FORWARD_DEPTH;

impl Vm {
    /// Resolves `target` down to a JS function frame or a native result.
    ///
    /// `call`/`apply`/`bind` on either receiver kind rewrite the pending call,
    /// so `Function.prototype.call.bind(f)` ends up invoking `f` with the
    /// receiver supplied by the eventual call site (ECMA-262 §19.2.3.3).
    pub(crate) fn dispatch_call(
        &mut self,
        base: usize,
        dst: u16,
        mut target: Value,
        mut this_val: Value,
        mut args: Vec<Value>,
    ) -> Result<(), VmError> {
        for _ in 0..MAX_FORWARD_DEPTH {
            match target {
                Value::Func(func_id) => {
                    let Some(native_id) = self.bound_native_target(func_id) else {
                        return self.push_plain_func_frame(base, dst, func_id, this_val, &args);
                    };
                    let (bound_this, bound_args) = self
                        .heap
                        .function(func_id)
                        .map_or((None, Vec::new()), |f| (f.bound_this, f.bound_args.clone()));
                    if let Some(bound) = bound_this {
                        this_val = bound;
                    }
                    let mut forwarded = bound_args;
                    forwarded.extend_from_slice(&args);
                    args = forwarded;
                    target = Value::NativeFunc(native_id);
                }
                Value::NativeFunc(id) => match id {
                    200 => {
                        let next_this = args.first().copied().unwrap_or(Value::Undefined);
                        let forwarded = args.get(1..).unwrap_or(&[]).to_vec();
                        target = this_val;
                        this_val = next_this;
                        args = forwarded;
                    }
                    201 => {
                        let next_this = args.first().copied().unwrap_or(Value::Undefined);
                        let forwarded = match args.get(1).copied() {
                            Some(Value::Obj(array)) => self
                                .heap
                                .array_elements(array)
                                .map_or_else(Vec::new, <[Value]>::to_vec),
                            _ => Vec::new(),
                        };
                        target = this_val;
                        this_val = next_this;
                        args = forwarded;
                    }
                    202 => {
                        let this_arg = args.first().copied().unwrap_or(Value::Undefined);
                        let partial = args.get(1..).unwrap_or(&[]);
                        let bound = self.make_bound_function(this_val, this_arg, partial)?;
                        self.regs[base + dst as usize] = bound;
                        return Ok(());
                    }
                    id @ (203..=206 | 210..=218) => {
                        let begin = self.regs.len();
                        self.regs.extend_from_slice(&args);
                        let result = self.exec_native_func_method(
                            id,
                            base,
                            dst,
                            this_val,
                            begin,
                            args.len(),
                        );
                        self.regs.truncate(begin);
                        return result;
                    }
                    420 => {
                        let mut host = self.host.take();
                        let allowed = host.as_mut().is_none_or(|h| {
                            h.call(420, Value::Undefined, &[], self).to_bool(&self.heap)
                        });
                        self.host = host;
                        if !allowed {
                            super::super::dom_interfaces::throw_named(
                                self,
                                "EvalError",
                                "Content-Security-Policy: 'unsafe-eval' is required for eval/Function",
                            );
                            let error = self.last_error.take().unwrap_or(VmError::Type(
                                "Content-Security-Policy: 'unsafe-eval' is required for eval/Function"
                                    .to_owned(),
                            ));
                            return Err(error);
                        }
                        let val = if let Some(src) = args.first() {
                            let source = src.format(&self.heap);
                            self.eval_dynamic(&source)?
                        } else {
                            Value::Undefined
                        };
                        self.regs[base + dst as usize] = val;
                        self.drain_pending_callbacks();
                        return Ok(());
                    }
                    262 => {
                        return self.exec_reflect_construct_args(base, dst, &args);
                    }
                    super::super::exec_promise::PROMISE_REJECT => {
                        self.call_promise_reject_args(base, dst, &args);
                        return Ok(());
                    }
                    PROPERTY_IS_ENUMERABLE => {
                        let result = self.property_is_enumerable(this_val, &args);
                        self.regs[base + dst as usize] = result;
                        return Ok(());
                    }
                    id @ (GET_OWN_PROPERTY_DESCRIPTOR
                    | GET_OWN_PROPERTY_NAMES
                    | TYPED_ARRAY_BYTE_LENGTH) => {
                        let begin = self.regs.len();
                        self.regs.extend_from_slice(&args);
                        self.exec_extra_native(id, base, dst, this_val, begin, args.len());
                        self.regs.truncate(begin);
                        return Ok(());
                    }
                    _ => {
                        let caller_depth = self.frames.len();
                        let begin = self.regs.len();
                        self.regs.extend_from_slice(&args);
                        let result = self.call_native(id, this_val, begin, args.len());
                        self.regs.truncate(begin);
                        if self.frames.len() < caller_depth
                            || self.frames.last().map(|frame| frame.base) != Some(base)
                        {
                            return Ok(());
                        }
                        self.regs[base + dst as usize] = result;
                        self.drain_pending_callbacks();
                        return Ok(());
                    }
                },
                Value::Obj(callee_obj) => {
                    let wasm_index = self
                        .heap
                        .find_prop_name(callee_obj, "__wasmFuncIndex")
                        .map(|v| v.to_i32(&self.heap));
                    let wasm_instance = self
                        .heap
                        .find_prop_name(callee_obj, "__wasmInstance")
                        .and_then(|v| match v {
                            Value::Obj(id) => Some(id),
                            _ => None,
                        });
                    if let (Some(func_idx), Some(instance_id)) = (wasm_index, wasm_instance) {
                        let call_args: Vec<super::super::wasm_interp::WasmValue> = args
                            .iter()
                            .map(|v| super::super::wasm_interp::WasmValue::from_js(*v, &self.heap))
                            .collect();
                        let result =
                            self.call_wasm_exported(instance_id, func_idx as u32, call_args);
                        let value = result?;
                        self.regs[base + dst as usize] = value;
                        self.drain_pending_callbacks();
                        return Ok(());
                    }
                    if let Some(marker) = self.marked_constructor(Value::Obj(callee_obj)) {
                        let result = if marker == 245 {
                            let begin = self.regs.len();
                            self.regs.extend_from_slice(&args);
                            let res = self.call_native(46, Value::Undefined, begin, args.len());
                            self.regs.truncate(begin);
                            res
                        } else {
                            self.construct_builtin(marker, &args)
                        };
                        self.regs[base + dst as usize] = result;
                        self.drain_pending_callbacks();
                        return Ok(());
                    }
                    return Err(VmError::Type("object is not a function".to_owned()));
                }
                _ => return Err(VmError::Type("call target is not a function".to_owned())),
            }
        }
        Err(VmError::Type(
            "call/apply/bind chain is too deep".to_owned(),
        ))
    }
}
