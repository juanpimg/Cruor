//! Bound-function helpers and marker closures for `Function.prototype.bind`.
//!
//! A native function is a `Value::NativeFunc(id)` with no `JsFunction`
//! descriptor, so binding one allocates a marker closure: its `props` object
//! records the native target id while `bound_this`/`bound_args` hold the
//! receiver and partial arguments (ECMA-262 §10.3.3 `BoundFunctionCreate`).
//! [`Vm::dispatch_call`] in `exec_function_native` recognises the marker and
//! forwards to the native target.
//!
//! [`Vm::dispatch_call`]: super::exec_function_native::Vm::dispatch_call

use super::super::exec::Vm;
use super::super::heap::{FuncBody, JsFunction};
use super::super::token::VmError;
use super::super::value::{ChunkId, FuncId, Value};

/// Property on a marker closure's `props` object holding the bound native id.
const BOUND_NATIVE_KEY: &str = "__megiBoundNative";

/// Sentinel body for marker closures: never compiled or executed because
/// `dispatch_call` intercepts the marker first.
const MARKER_CHUNK: ChunkId = ChunkId(u32::MAX);

impl Vm {
    /// Native id bound into a marker closure, if `func_id` is one.
    #[must_use]
    pub(crate) fn bound_native_target(&self, func_id: FuncId) -> Option<u16> {
        let function = self.heap.function(func_id)?;
        if !matches!(function.body, FuncBody::Compiled(MARKER_CHUNK, _)) {
            return None;
        }
        let marker = function.props?;
        match self.heap.find_prop_name(marker, BOUND_NATIVE_KEY)? {
            Value::NativeFunc(id) => Some(id),
            _ => None,
        }
    }

    /// Builds a bound function for `target` (§10.3.3), flattening an existing
    /// bound receiver/argument list as the spec requires.
    pub(super) fn make_bound_function(
        &mut self,
        target: Value,
        this_arg: Value,
        partial: &[Value],
    ) -> Result<Value, VmError> {
        match target {
            Value::Func(func_id) => {
                let Some(template) = self.heap.function(func_id).cloned() else {
                    return Ok(Value::Undefined);
                };
                let bound_this = template.bound_this.or(Some(this_arg));
                let mut bound_args = template.bound_args;
                bound_args.extend_from_slice(partial);
                let bound_id = self.heap.alloc_function(JsFunction {
                    prototype: None,
                    bound_this,
                    bound_args,
                    ..template
                });
                Ok(Value::Func(bound_id))
            }
            Value::NativeFunc(native_id) => {
                let marker = self.heap.alloc_object(None);
                let key = self.heap.intern(BOUND_NATIVE_KEY);
                self.heap
                    .set_prop(marker, key, Value::NativeFunc(native_id));
                let marker_id = self.heap.alloc_function(JsFunction {
                    name: None,
                    params: Vec::new(),
                    body: FuncBody::Compiled(MARKER_CHUNK, None),
                    captured_env: None,
                    prototype: None,
                    bound_this: Some(this_arg),
                    bound_args: partial.to_vec(),
                    super_ctor: None,
                    super_native: None,
                    props: Some(marker),
                });
                Ok(Value::Func(marker_id))
            }
            _ => Err(VmError::Type("bind target is not a function".to_owned())),
        }
    }

    /// Wraps a native id as a callable marker closure with bound args,
    /// for host-side callbacks that arrive as `Value::NativeFunc`
    /// (promise resolve/reject, timer callbacks). Dispatch goes through
    /// `bound_native_target` like `Function.prototype.bind` results.
    pub(crate) fn wrap_native_bound(
        &mut self,
        native_id: u16,
        bound_this: Option<Value>,
        bound_args: Vec<Value>,
    ) -> Value {
        let marker = self.heap.alloc_object(None);
        let key = self.heap.intern(BOUND_NATIVE_KEY);
        self.heap
            .set_prop(marker, key, Value::NativeFunc(native_id));
        let marker_id = self.heap.alloc_function(JsFunction {
            name: None,
            params: Vec::new(),
            body: FuncBody::Compiled(MARKER_CHUNK, None),
            captured_env: None,
            prototype: None,
            bound_this,
            bound_args,
            super_ctor: None,
            super_native: None,
            props: Some(marker),
        });
        Value::Func(marker_id)
    }
}
