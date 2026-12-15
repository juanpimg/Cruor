//! Parser entry points for programs, lazy function bodies, and expressions.

use super::ast::{Expr, Program, Stmt};
use super::parser::Parser;
use super::token::{Span, TokenKind, VmError};

/// Parses a full top-level JavaScript program. When `lazy` is `true`, function
/// bodies remain unparsed `Span`s until first invocation.
pub fn parse_program(source: &str, lazy: bool) -> Result<Program, VmError> {
    let mut parser = Parser::new(source, 0, lazy)?;
    let mut stmts = Vec::new();
    while parser.cur.kind != TokenKind::Eof {
        stmts.push(parser.parse_stmt()?);
    }
    Ok(Program { stmts })
}

/// Parses the body inside `{ ... }` (inclusive `Span` returned by lazy parsing).
pub fn parse_function_body(
    source: &str,
    body_span: Span,
    lazy: bool,
) -> Result<Vec<Stmt>, VmError> {
    let mut parser = Parser::new(source, body_span.start as usize, lazy)?;
    parser.expect(TokenKind::LBrace)?;
    let mut stmts = Vec::new();
    while parser.cur.kind != TokenKind::RBrace && parser.cur.kind != TokenKind::Eof {
        stmts.push(parser.parse_stmt()?);
    }
    parser.expect(TokenKind::RBrace)?;
    Ok(stmts)
}

/// Parses a standalone expression (used for deferred parameter defaults).
pub(super) fn parse_expression_source(source: &str) -> Result<Expr, VmError> {
    let mut parser = Parser::new(source, 0, false)?;
    let expr = parser.parse_expr(0)?;
    if parser.cur.kind != TokenKind::Eof {
        return Err(VmError::Syntax {
            message: format!("unexpected {:?} after expression", parser.cur.kind),
            offset: parser.cur.span.start,
        });
    }
    Ok(expr)
}
