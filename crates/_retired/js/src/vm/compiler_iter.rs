//! `for...of` lowering over the iterator protocol (ECMA-262 §14.7.5.6).
//!
//! Split out of `compiler_stmt.rs` to respect the AGENTS.md §4 size cap.

use super::ast::{AssignOp, Expr, Stmt};
use super::bytecode::Op;
use super::compiler::{Compiler, LoopCtx};
use super::token::VmError;
use super::value::StrId;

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
                    self.chunk.emit(Op::PushBlockEnv);
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: reg,
                    });
                }
            } else if per_iteration {
                self.chunk.emit(Op::PushBlockEnv);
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
            label: self.pending_loop_label.take(),
            is_labeled_block: false,
        });
        let previous_loop_env = self.loop_lexical_env;
        self.loop_lexical_env = previous_loop_env || per_iteration;
        let saved_body_bindings = self.enter_register_lexical_slots(body, is_lexical);
        let body_result = self.compile_stmt(body);
        self.leave_register_lexical_slots(saved_body_bindings);
        self.loop_lexical_env = previous_loop_env;
        body_result?;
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
                    self.chunk.emit(Op::PushBlockEnv);
                    self.chunk.emit(Op::DefLex {
                        name: name_id,
                        src: reg,
                    });
                }
            } else if per_iteration {
                self.chunk.emit(Op::PushBlockEnv);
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
            label: self.pending_loop_label.take(),
            is_labeled_block: false,
        });
        let previous_loop_env = self.loop_lexical_env;
        self.loop_lexical_env = previous_loop_env || per_iteration;
        let saved_body_bindings = self.enter_register_lexical_slots(body, is_lexical);
        let body_result = self.compile_stmt(body);
        self.leave_register_lexical_slots(saved_body_bindings);
        self.loop_lexical_env = previous_loop_env;
        body_result?;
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

    fn enter_register_lexical_slots(
        &mut self,
        body: &Stmt,
        is_lexical: bool,
    ) -> Vec<(StrId, Option<u16>)> {
        if !is_lexical || self.uses_env || self.top_level {
            return Vec::new();
        }
        let Stmt::DeclList(prologue) = body else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for declaration in prologue {
            super::compiler_scope::collect_direct_lexical_names(declaration, &mut names);
        }
        let mut saved = Vec::with_capacity(names.len());
        for name in names {
            let sid = self.heap.intern(&name);
            let reg = self.alloc_temp();
            let previous = self.locals.insert(sid, reg);
            saved.push((sid, previous));
        }
        saved
    }

    fn leave_register_lexical_slots(&mut self, saved: Vec<(StrId, Option<u16>)>) {
        for (sid, previous) in saved {
            if let Some(reg) = previous {
                self.locals.insert(sid, reg);
            } else {
                self.locals.remove(&sid);
            }
        }
    }

    pub(super) fn compile_destructure_assign(
        &mut self,
        target: &Expr,
        value: &Expr,
        dst: u16,
    ) -> Result<(), VmError> {
        let src = self.alloc_temp();
        self.compile_expr_into(value, src)?;
        if dst != src {
            self.chunk.emit(Op::Move { dst, src });
        }
        self.compile_pattern_binding(target, src)
    }

    fn compile_pattern_binding(&mut self, pattern: &Expr, src: u16) -> Result<(), VmError> {
        match pattern {
            Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. } => {
                self.assign_expression_target_from(pattern, src)
            }
            Expr::Assign {
                target,
                op: AssignOp::Assign,
                value,
            } => {
                let chosen = self.compile_pattern_default(src, value)?;
                self.assign_target_from(target, chosen)
            }
            Expr::DestructureAssign { target, value } => {
                let chosen = self.compile_pattern_default(src, value)?;
                self.compile_pattern_binding(target, chosen)
            }
            Expr::Array(items) => {
                let index = self.alloc_temp();
                let one = self.alloc_temp();
                self.chunk.emit(Op::LoadInt { dst: index, val: 0 });
                self.chunk.emit(Op::LoadInt { dst: one, val: 1 });
                for item in items {
                    if let Expr::Spread(inner) = item {
                        let rest = self.compile_array_slice(src, index);
                        self.compile_pattern_binding(inner, rest)?;
                        continue;
                    }
                    if !matches!(item, Expr::Undefined) {
                        let value = self.alloc_temp();
                        self.chunk.emit(Op::GetIndex {
                            dst: value,
                            obj: src,
                            idx: index,
                        });
                        self.compile_pattern_binding(item, value)?;
                    }
                    self.chunk.emit(Op::Add {
                        dst: index,
                        lhs: index,
                        rhs: one,
                    });
                }
                Ok(())
            }
            Expr::Object(entries) => {
                for (key, pattern) in entries {
                    if key == "\u{0}spread" {
                        return Err(VmError::Type(
                            "object rest in assignment pattern is not supported".to_owned(),
                        ));
                    }
                    if key == "\u{0}computed" {
                        return Err(VmError::Type(
                            "computed property in assignment pattern is not supported".to_owned(),
                        ));
                    }
                    let value = self.alloc_temp();
                    let prop = self.heap.intern(key);
                    let ic = self.chunk.alloc_ic();
                    self.chunk.emit(Op::GetProp {
                        dst: value,
                        obj: src,
                        key: prop,
                        ic,
                    });
                    self.compile_pattern_binding(pattern, value)?;
                }
                Ok(())
            }
            _ => Err(VmError::Syntax {
                message: "invalid assignment target".to_owned(),
                offset: 0,
            }),
        }
    }

    fn compile_pattern_default(&mut self, src: u16, default: &Expr) -> Result<u16, VmError> {
        let undefined = self.alloc_temp();
        self.chunk.emit(Op::LoadUndef(undefined));
        let is_undefined = self.alloc_temp();
        self.chunk.emit(Op::StrictEq {
            dst: is_undefined,
            lhs: src,
            rhs: undefined,
        });
        let defined_jump = self.chunk.emit(Op::JumpIfFalse {
            cond: is_undefined,
            target: 0,
        });
        let chosen = self.alloc_temp();
        self.compile_expr_into(default, chosen)?;
        let end_jump = self.chunk.emit(Op::Jump(0));
        let defined_pc = self.chunk.code.len() as u32;
        self.chunk.patch_jump(defined_jump, defined_pc);
        self.chunk.emit(Op::Move { dst: chosen, src });
        let end_pc = self.chunk.code.len() as u32;
        self.chunk.patch_jump(end_jump, end_pc);
        Ok(chosen)
    }

    fn compile_array_slice(&mut self, src: u16, index: u16) -> u16 {
        let callee = self.alloc_temp();
        let key = self.heap.intern("slice");
        let ic = self.chunk.alloc_ic();
        self.chunk.emit(Op::GetProp {
            dst: callee,
            obj: src,
            key,
            ic,
        });
        let arg_start = self.alloc_temp();
        self.chunk.emit(Op::Move {
            dst: arg_start,
            src: index,
        });
        let dst = self.alloc_temp();
        self.chunk.emit(Op::Call {
            dst,
            callee,
            this_reg: src,
            arg_start,
            arg_count: 1,
        });
        dst
    }
}
