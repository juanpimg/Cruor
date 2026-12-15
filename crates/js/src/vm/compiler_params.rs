//! Function parameter prologue lowering (defaults, rest, `arguments`) for
//! register bytecode chunks. Split from `compiler.rs` for the size cap.

use std::collections::HashSet;

use super::ast::Stmt;
use super::bytecode::Op;
use super::compiler::Compiler;
use super::token::VmError;
use super::value::StrId;

/// Binds parameters into the function's registers/environment and installs
/// the implicit `arguments` object (ECMA-262 §10.2.11).
pub(super) fn setup_function_parameters(
    compiler: &mut Compiler<'_>,
    params: &[StrId],
    stmts: &[Stmt],
    uses_env: bool,
) -> Result<(), VmError> {
    // A user-declared `var arguments` (or a parameter of that name) rebinds
    // the implicit arguments object: in env mode the binding lives in the
    // environment, seeded with the implicit object so reads before the
    // initializer still observe it.
    {
        let mut declared = HashSet::new();
        collect_local_names(stmts, &mut declared);
        let param_named = params.iter().any(|param| {
            let raw = compiler.heap.get_str(*param);
            param_binding_name(&raw) == "arguments"
        });
        compiler.arguments_rebound = param_named || declared.contains("arguments");
    }
    let mut defaults: Vec<(u16, f64)> = Vec::new();
    let mut rest_params: Vec<(u16, StrId)> = Vec::new();
    for (idx, &param) in params.iter().enumerate() {
        let name = compiler.heap.get_str(param);
        if let Some(rest_name) = name.strip_prefix("\u{0}rest:") {
            let name_id = compiler.heap.intern(rest_name);
            compiler.locals.insert(name_id, idx as u16);
            rest_params.push((idx as u16, name_id));
        } else if let Some((plain, default)) = name.split_once('\u{0}') {
            let plain_id = compiler.heap.intern(plain);
            compiler.locals.insert(plain_id, idx as u16);
            if let Ok(value) = default.trim_start_matches('=').parse::<f64>() {
                defaults.push((idx as u16, value));
            }
        } else {
            compiler.locals.insert(param, idx as u16);
        }
    }
    compiler.next_temp = params.len() as u16 + 1;
    compiler.max_regs = compiler.next_temp;
    for (register, value) in defaults {
        let undef = compiler.alloc_temp();
        let cond = compiler.alloc_temp();
        compiler.chunk.emit(Op::LoadUndef(undef));
        compiler.chunk.emit(Op::Eq {
            dst: cond,
            lhs: register,
            rhs: undef,
        });
        let skip = compiler.chunk.emit(Op::JumpIfFalse { cond, target: 0 });
        let idx = compiler
            .chunk
            .add_const(super::value::Value::from_f64(value));
        compiler.chunk.emit(Op::LoadConst { dst: register, idx });
        let end = compiler.chunk.code.len() as u32;
        compiler.chunk.patch_jump(skip, end);
    }
    compiler.local_count = params.len() as u16;
    let arguments_key = compiler.heap.intern("arguments");
    let arguments_reg = compiler.local_count;
    compiler.local_count += 1;
    compiler.locals.insert(arguments_key, arguments_reg);
    if uses_env {
        compiler.chunk.emit(Op::PushEnv);
        compiler
            .chunk
            .emit(Op::LoadFrameArguments { dst: arguments_reg });
        if compiler.arguments_rebound {
            compiler.chunk.emit(Op::DefLex {
                name: arguments_key,
                src: arguments_reg,
            });
        }
    } else {
        let mut seen = HashSet::new();
        collect_local_names(stmts, &mut seen);
        for name in seen {
            let sid = compiler.heap.intern(&name);
            compiler.locals.entry(sid).or_insert_with(|| {
                let r = compiler.local_count;
                compiler.local_count += 1;
                r
            });
        }
    }
    compiler
        .chunk
        .emit(Op::LoadFrameArguments { dst: arguments_reg });
    for (register, name) in rest_params {
        compiler.chunk.emit(Op::LoadRestArguments {
            dst: register,
            start: register,
        });
        if uses_env {
            compiler.chunk.emit(Op::DefLex {
                name,
                src: register,
            });
        }
    }
    compiler.next_temp = compiler.next_temp.max(compiler.local_count);
    compiler.max_regs = compiler.max_regs.max(compiler.local_count);
    Ok(())
}

/// Extracts the source binding name from an encoded parameter entry.
fn param_binding_name(raw: &str) -> &str {
    raw.strip_prefix("\u{0}rest:")
        .unwrap_or_else(|| raw.split('\u{0}').next().unwrap_or(raw))
}

fn collect_local_names(stmts: &[Stmt], out: &mut HashSet<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::VarDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::FuncDecl(f) => {
                if let Some(name) = &f.name {
                    out.insert(name.clone());
                }
            }
            Stmt::Block(inner) => collect_local_names(inner, out),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_local_names(std::slice::from_ref(then_branch), out);
                if let Some(eb) = else_branch {
                    collect_local_names(std::slice::from_ref(eb), out);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => {
                collect_local_names(std::slice::from_ref(body), out);
            }
            Stmt::Switch { cases, .. } => {
                for c in cases {
                    collect_local_names(&c.body, out);
                }
            }
            Stmt::ForIn {
                var_name,
                is_decl,
                body,
                ..
            }
            | Stmt::ForOf {
                var_name,
                is_decl,
                body,
                ..
            } => {
                if *is_decl {
                    out.insert(var_name.clone());
                }
                collect_local_names(std::slice::from_ref(body), out);
            }
            Stmt::For { init, body, .. } => {
                if let Some(Stmt::VarDecl { name, .. }) = init.as_deref() {
                    out.insert(name.clone());
                }
                collect_local_names(std::slice::from_ref(body), out);
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
            } => {
                collect_local_names(body, out);
                if let Some(p) = catch_param {
                    out.insert(p.clone());
                }
                if let Some(cb) = catch_body {
                    collect_local_names(cb, out);
                }
                if let Some(fb) = finally_body {
                    collect_local_names(fb, out);
                }
            }
            Stmt::Empty
            | Stmt::Return(_)
            | Stmt::Break
            | Stmt::Continue
            | Stmt::Throw(_)
            | Stmt::Expr(_) => {}
        }
    }
}
