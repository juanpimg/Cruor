//! Assignment reference lowering shared by simple and logical assignments.
//!
//! ECMA-262 §13.15.2 requires the left-hand reference to be evaluated once,
//! before the right-hand side, for every assignment form.

use super::ast::{AssignOp, AssignTarget, Expr};
use super::bytecode::Op;
use super::compiler::Compiler;
use super::token::VmError;
use super::value::StrId;

/// An evaluated assignment reference held across RHS evaluation.
pub(super) enum TargetRef {
    Ident(String),
    Member { obj: u16, key: StrId, ic: u16 },
    Index { obj: u16, idx: u16 },
}

impl Compiler<'_> {
    pub(super) fn compile_logical_assign(
        &mut self,
        target: &AssignTarget,
        op: AssignOp,
        value: &Expr,
        dst: u16,
    ) -> Result<(), VmError> {
        // ECMA-262 §13.15.2: logical assignment evaluates the LHS reference
        // once, reads the current value and only evaluates and writes the RHS
        // when the short-circuit test fails.
        let reference = self.eval_target_ref(target)?;
        let cur = self.alloc_temp();
        self.read_ref(&reference, cur)?;
        self.chunk.emit(Op::Move { dst, src: cur });
        match op {
            AssignOp::AndAssign => {
                let skip = self.chunk.emit(Op::JumpIfFalse {
                    cond: cur,
                    target: 0,
                });
                self.compile_expr_into(value, dst)?;
                self.write_ref(&reference, dst)?;
                let end = self.chunk.code.len() as u32;
                self.chunk.patch_jump(skip, end);
            }
            AssignOp::OrAssign => {
                let skip = self.chunk.emit(Op::JumpIfTrue {
                    cond: cur,
                    target: 0,
                });
                self.compile_expr_into(value, dst)?;
                self.write_ref(&reference, dst)?;
                let end = self.chunk.code.len() as u32;
                self.chunk.patch_jump(skip, end);
            }
            AssignOp::NullishAssign => {
                let rhs = self.chunk.emit(Op::JumpIfNullish {
                    cond: cur,
                    target: 0,
                });
                let skip = self.chunk.emit(Op::Jump(0));
                let rhs_pc = self.chunk.code.len() as u32;
                self.chunk.patch_jump(rhs, rhs_pc);
                self.compile_expr_into(value, dst)?;
                self.write_ref(&reference, dst)?;
                let end = self.chunk.code.len() as u32;
                self.chunk.patch_jump(skip, end);
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    /// An evaluated assignment target reference: base (and key/index)
    /// compiled once into temps, reused for the read and the write
    /// (ECMA-262 §13.15.2 evaluation order, single evaluation).
    pub(super) fn eval_target_ref(&mut self, target: &AssignTarget) -> Result<TargetRef, VmError> {
        match target {
            AssignTarget::Ident(name) => Ok(TargetRef::Ident(name.clone())),
            AssignTarget::Member { object, prop } => {
                let obj = self.alloc_temp();
                self.compile_expr_into(object, obj)?;
                let key = self.heap.intern(prop);
                let ic = self.chunk.alloc_ic();
                Ok(TargetRef::Member { obj, key, ic })
            }
            AssignTarget::Index { object, index } => {
                let obj = self.alloc_temp();
                let idx = self.alloc_temp();
                self.compile_expr_into(object, obj)?;
                self.compile_expr_into(index, idx)?;
                Ok(TargetRef::Index { obj, idx })
            }
        }
    }

    pub(super) fn read_ref(&mut self, reference: &TargetRef, dst: u16) -> Result<(), VmError> {
        match reference {
            TargetRef::Ident(name) => {
                self.load_ident_into(name, dst);
                Ok(())
            }
            TargetRef::Member { obj, key, ic } => {
                self.chunk.emit(Op::GetProp {
                    dst,
                    obj: *obj,
                    key: *key,
                    ic: *ic,
                });
                Ok(())
            }
            TargetRef::Index { obj, idx } => {
                self.chunk.emit(Op::GetIndex {
                    dst,
                    obj: *obj,
                    idx: *idx,
                });
                Ok(())
            }
        }
    }

    pub(super) fn write_ref(&mut self, reference: &TargetRef, src: u16) -> Result<(), VmError> {
        match reference {
            TargetRef::Ident(name) => {
                self.store_ident(name, src);
                Ok(())
            }
            TargetRef::Member { obj, key, ic } => {
                self.chunk.emit(Op::SetProp {
                    obj: *obj,
                    key: *key,
                    val: src,
                    ic: *ic,
                });
                Ok(())
            }
            TargetRef::Index { obj, idx } => {
                self.chunk.emit(Op::SetIndex {
                    obj: *obj,
                    idx: *idx,
                    val: src,
                });
                Ok(())
            }
        }
    }
}
