//! Helpers for lexical declarations that create block or loop environments.

use super::ast::Stmt;

pub(super) fn stmt_declares_lexically(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::VarDecl {
            is_lexical: true, ..
        }
        | Stmt::ClassDecl { .. } => true,
        Stmt::DeclList(inner) => inner.iter().any(stmt_declares_lexically),
        _ => false,
    }
}

pub(super) fn collect_direct_lexical_names(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::VarDecl {
            name,
            is_lexical: true,
            ..
        }
        | Stmt::ClassDecl { name, .. } => {
            if !out.iter().any(|existing| existing == name) {
                out.push(name.clone());
            }
        }
        Stmt::DeclList(inner) => {
            for declaration in inner {
                collect_direct_lexical_names(declaration, out);
            }
        }
        _ => {}
    }
}
