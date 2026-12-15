//! Array literal lowering, shared by ordinary array literals and spread calls.

use super::ast::Expr;
use super::bytecode::Op;
use super::compiler::Compiler;
use super::token::VmError;

impl Compiler<'_> {
    pub(super) fn compile_array_literal(
        &mut self,
        items: &[Expr],
        dst: u16,
    ) -> Result<(), VmError> {
        // ES2020 §12.2.1: elements are evaluated in source order, with
        // each spread expanded where it appears.
        let mut segment: Vec<&Expr> = Vec::new();
        let mut started = false;
        for item in items {
            if let Expr::Spread(inner) = item {
                if !segment.is_empty() {
                    let count = segment.len() as u16;
                    let first = self.alloc_consecutive(count);
                    for (index, element) in segment.drain(..).enumerate() {
                        self.compile_expr_into(element, first + index as u16)?;
                    }
                    if started {
                        let temp = self.alloc_temp();
                        self.chunk.emit(Op::NewArray {
                            dst: temp,
                            start: first,
                            count,
                        });
                        self.chunk.emit(Op::AppendArray { dst, src: temp });
                    } else {
                        self.chunk.emit(Op::NewArray {
                            dst,
                            start: first,
                            count,
                        });
                        started = true;
                    }
                }
                let source = self.alloc_temp();
                self.compile_strict_ref(inner, source)?;
                if !started {
                    self.chunk.emit(Op::NewArray {
                        dst,
                        start: source,
                        count: 0,
                    });
                    started = true;
                }
                self.chunk.emit(Op::SpreadIter { dst, src: source });
            } else {
                segment.push(item);
            }
        }
        if !segment.is_empty() {
            let count = segment.len() as u16;
            let first = self.alloc_consecutive(count);
            for (index, element) in segment.drain(..).enumerate() {
                self.compile_expr_into(element, first + index as u16)?;
            }
            if started {
                let temp = self.alloc_temp();
                self.chunk.emit(Op::NewArray {
                    dst: temp,
                    start: first,
                    count,
                });
                self.chunk.emit(Op::AppendArray { dst, src: temp });
            } else {
                self.chunk.emit(Op::NewArray {
                    dst,
                    start: first,
                    count,
                });
                started = true;
            }
        }
        if !started {
            self.chunk.emit(Op::NewArray {
                dst,
                start: 0,
                count: 0,
            });
        }
        Ok(())
    }
}
