//! C-style `for` lowering; keeps a lexical declaration in the head in its own
//! loop scope instead of overwriting an outer binding (ECMA-262 §14.7.4.3).

use super::ast::{Expr, Stmt};
use super::bytecode::Op;
use super::compiler::{Compiler, LoopCtx};
use super::compiler_scope::collect_direct_lexical_names;
use super::token::VmError;

impl Compiler<'_> {
    pub(super) fn compile_for(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        update: Option<&Expr>,
        body: &Stmt,
    ) -> Result<(), VmError> {
        let mut lexical_names = Vec::new();
        if let Some(init_stmt) = init {
            collect_direct_lexical_names(init_stmt, &mut lexical_names);
        }
        let register_scope = !lexical_names.is_empty() && !self.uses_env && !self.top_level;
        let env_scope = !lexical_names.is_empty() && self.uses_env;
        let mut saved_locals = Vec::new();
        if register_scope {
            saved_locals.reserve(lexical_names.len());
            for name in &lexical_names {
                let sid = self.heap.intern(name);
                let reg = self.alloc_temp();
                let previous = self.locals.insert(sid, reg);
                saved_locals.push((sid, previous));
            }
        } else if env_scope {
            self.chunk.emit(Op::PushBlockEnv);
        }
        if let Some(init_stmt) = init {
            self.compile_stmt(init_stmt)?;
        }
        let head_pc = self.chunk.code.len() as u32;
        let mut jexit = None;
        if let Some(c) = cond {
            jexit = Some(if let Some(pc) = self.compile_loop_condition(c)? {
                pc
            } else {
                let cond_reg = self.alloc_temp();
                self.compile_expr_into(c, cond_reg)?;
                let pc = self.chunk.emit(Op::JumpIfFalse {
                    cond: cond_reg,
                    target: 0,
                });
                self.next_temp = cond_reg;
                pc
            });
        }
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
            is_switch: false,
            label: self.pending_loop_label.take(),
            is_labeled_block: false,
        });
        self.compile_stmt(body)?;
        let ctx = self.loops.pop().expect("pushed loop");
        let cont_pc = self.chunk.code.len() as u32;
        for cjmp in ctx.continue_jumps {
            self.chunk.patch_jump(cjmp, cont_pc);
        }
        if let Some(upd) = update {
            let tmp = self.alloc_temp();
            self.compile_expr_into(upd, tmp)?;
            self.next_temp = tmp;
        }
        self.chunk.emit(Op::Jump(head_pc));
        let end_pc = self.chunk.code.len() as u32;
        if let Some(je) = jexit {
            self.chunk.patch_jump(je, end_pc);
        }
        for bjmp in ctx.break_jumps {
            self.chunk.patch_jump(bjmp, end_pc);
        }
        if env_scope {
            self.chunk.emit(Op::PopEnv);
        }
        for (sid, previous) in saved_locals {
            if let Some(reg) = previous {
                self.locals.insert(sid, reg);
            } else {
                self.locals.remove(&sid);
            }
        }
        Ok(())
    }
}
