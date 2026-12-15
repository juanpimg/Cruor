//! `for...of` lowering over the iterator protocol (ECMA-262 §14.7.5.6).
//!
//! Split out of `compiler_stmt.rs` to respect the AGENTS.md §4 size cap.

use super::ast::{Expr, Stmt};
use super::bytecode::Op;
use super::compiler::{Compiler, LoopCtx};
use super::token::VmError;

impl<'a> Compiler<'a> {
    pub(super) fn compile_for_of(
        &mut self,
        var_name: &str,
        is_decl: bool,
        is_lexical: bool,
        iterable: &Expr,
        body: &Stmt,
        is_await: bool,
    ) -> Result<(), VmError> {
        let src_reg = self.alloc_temp();
        self.compile_expr_into(iterable, src_reg)?;
        let iter_reg = self.alloc_temp();
        self.chunk.emit(Op::GetIterator {
            dst: iter_reg,
            src: src_reg,
        });
        let val_reg = self.alloc_temp();
        let done_reg = self.alloc_temp();
        let head_pc = self.chunk.code.len() as u32;
        self.chunk.emit(Op::IteratorNext {
            value: val_reg,
            done: done_reg,
            iter: iter_reg,
        });
        let jexit = self.chunk.emit(Op::JumpIfTrue {
            cond: done_reg,
            target: 0,
        });
        if is_await && let Some(promise) = self.async_promise {
            self.chunk.emit(Op::Await {
                src: val_reg,
                dst: val_reg,
                promise,
            });
        }
        // ECMA-262 §14.7.5.6 CreatePerIterationEnvironment: when the body
        // creates closures, each iteration binds a declared loop variable in
        // a fresh environment so closures capture their own iteration. At
        // top level (never env mode) the binding is written with DefLex
        // directly into the pushed environment.
        let per_iteration = is_lexical
            && (self.uses_env
                || super::compiler_es6::stmts_have_nested_func(std::slice::from_ref(body)));
        // A `let`/`const` loop variable shadows an outer parameter/local of
        // the same name. In register mode, give it its own slot and restore
        // the outer mapping after the loop instead of overwriting it.
        let name_id = self.heap.intern(var_name);
        let local_loop_reg = if is_lexical && !self.uses_env && !self.top_level {
            let reg = self.alloc_temp();
            let previous = self.locals.insert(name_id, reg);
            Some((reg, previous))
        } else {
            None
        };
        if is_decl {
            if let Some((reg, _)) = local_loop_reg {
                self.chunk.emit(Op::Move {
                    dst: reg,
                    src: val_reg,
                });
                if per_iteration {
                    self.chunk.emit(Op::PushEnv);
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: reg,
                    });
                }
            } else if per_iteration {
                self.chunk.emit(Op::PushEnv);
                if self.uses_env {
                    self.def_ident(var_name, val_reg);
                } else {
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: val_reg,
                    });
                }
            } else {
                self.def_ident(var_name, val_reg);
            }
        } else {
            self.store_ident(var_name, val_reg);
        }
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
            is_switch: false,
        });
        self.compile_stmt(body)?;
        let ctx = self.loops.pop().expect("pushed loop");
        if let Some((_, previous)) = local_loop_reg {
            match previous {
                Some(prev) => {
                    self.locals.insert(name_id, prev);
                }
                None => {
                    self.locals.remove(&name_id);
                }
            }
        }
        // The loop body runs inside its own per-iteration environment, so
        // normal completion and `continue` pop it before the next iteration.
        let continue_pc = self.chunk.code.len() as u32;
        if per_iteration {
            self.chunk.emit(Op::PopEnv);
        }
        for cjmp in ctx.continue_jumps {
            self.chunk.patch_jump(cjmp, continue_pc);
        }
        self.chunk.emit(Op::Jump(head_pc));
        // `break` leaves the loop early, so the iterator must be closed
        // (`IteratorClose`, ECMA-262 §7.4.6) after leaving the iteration env.
        // Normal completion jumps straight past this stub.
        let break_pc = self.chunk.code.len() as u32;
        if per_iteration {
            self.chunk.emit(Op::PopEnv);
        }
        self.chunk.emit(Op::IteratorClose { iter: iter_reg });
        let end_pc = self.chunk.code.len() as u32;
        self.chunk.patch_jump(jexit, end_pc);
        for bjmp in ctx.break_jumps {
            self.chunk.patch_jump(bjmp, break_pc);
        }
        Ok(())
    }

    pub(super) fn compile_for_in(
        &mut self,
        var_name: &str,
        is_decl: bool,
        is_lexical: bool,
        object: &Expr,
        body: &Stmt,
    ) -> Result<(), VmError> {
        let obj_reg = self.alloc_temp();
        self.compile_expr_into(object, obj_reg)?;
        let list_reg = self.alloc_temp();
        self.chunk.emit(Op::Keys {
            dst: list_reg,
            obj: obj_reg,
        });
        self.compile_indexed_loop(var_name, is_decl, is_lexical, list_reg, body)
    }

    pub(super) fn compile_indexed_loop(
        &mut self,
        var_name: &str,
        is_decl: bool,
        is_lexical: bool,
        list_reg: u16,
        body: &Stmt,
    ) -> Result<(), VmError> {
        let idx_reg = self.alloc_temp();
        let len_reg = self.alloc_temp();
        let cond_reg = self.alloc_temp();
        let one_reg = self.alloc_temp();
        let val_reg = self.alloc_temp();
        self.chunk.emit(Op::LoadInt {
            dst: idx_reg,
            val: 0,
        });
        self.chunk.emit(Op::LoadInt {
            dst: one_reg,
            val: 1,
        });
        let len_key = self.heap.intern("length");
        let len_ic = self.chunk.alloc_ic();
        self.chunk.emit(Op::GetProp {
            dst: len_reg,
            obj: list_reg,
            key: len_key,
            ic: len_ic,
        });
        let head_pc = self.chunk.code.len() as u32;
        self.chunk.emit(Op::Lt {
            dst: cond_reg,
            lhs: idx_reg,
            rhs: len_reg,
        });
        let jexit = self.chunk.emit(Op::JumpIfFalse {
            cond: cond_reg,
            target: 0,
        });
        self.chunk.emit(Op::GetIndex {
            dst: val_reg,
            obj: list_reg,
            idx: idx_reg,
        });
        let per_iteration = is_lexical
            && (self.uses_env
                || super::compiler_es6::stmts_have_nested_func(std::slice::from_ref(body)));
        // A `let`/`const` loop variable shadows an outer parameter/local of
        // the same name. In register mode, give it its own slot and restore
        // the outer mapping after the loop instead of overwriting it.
        let name_id = self.heap.intern(var_name);
        let local_loop_reg = if is_lexical && !self.uses_env && !self.top_level {
            let reg = self.alloc_temp();
            let previous = self.locals.insert(name_id, reg);
            Some((reg, previous))
        } else {
            None
        };
        if is_decl {
            if let Some((reg, _)) = local_loop_reg {
                self.chunk.emit(Op::Move {
                    dst: reg,
                    src: val_reg,
                });
                if per_iteration {
                    self.chunk.emit(Op::PushEnv);
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: reg,
                    });
                }
            } else if per_iteration {
                self.chunk.emit(Op::PushEnv);
                if self.uses_env {
                    self.def_ident(var_name, val_reg);
                } else {
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: val_reg,
                    });
                }
            } else {
                self.def_ident(var_name, val_reg);
            }
        } else {
            self.store_ident(var_name, val_reg);
        }
        self.loops.push(LoopCtx {
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
            is_switch: false,
        });
        self.compile_stmt(body)?;
        let ctx = self.loops.pop().expect("pushed loop");
        if let Some((_, previous)) = local_loop_reg {
            match previous {
                Some(prev) => {
                    self.locals.insert(name_id, prev);
                }
                None => {
                    self.locals.remove(&name_id);
                }
            }
        }
        // Each iteration's shadowing environment ends before the next
        // iteration starts; `continue` and `break` must also leave it.
        let step_pc = self.chunk.code.len() as u32;
        if per_iteration {
            self.chunk.emit(Op::PopEnv);
        }
        for cjmp in ctx.continue_jumps {
            self.chunk.patch_jump(cjmp, step_pc);
        }
        self.chunk.emit(Op::Add {
            dst: idx_reg,
            lhs: idx_reg,
            rhs: one_reg,
        });
        self.chunk.emit(Op::Jump(head_pc));
        let break_pc = self.chunk.code.len() as u32;
        if per_iteration {
            self.chunk.emit(Op::PopEnv);
        }
        let end_pc = self.chunk.code.len() as u32;
        self.chunk.patch_jump(jexit, end_pc);
        for bjmp in ctx.break_jumps {
            self.chunk.patch_jump(bjmp, break_pc);
        }
        Ok(())
    }
}
