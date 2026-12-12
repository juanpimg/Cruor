//! Destructuring declaration parsing (split from `parser` for the
//! per-file size cap): flat object/array patterns desugared to a
//! synthesized temporary plus per-binding declarations (section 13.3.3).

use super::ast::{Expr, Stmt};
use super::parser::Parser;
use super::token::{TokenKind, VmError};

impl Parser<'_> {
    /// Flat object/array destructuring declaration (ECMA-262 §13.3.3),
    /// desugared to a synthesized temporary plus one declaration per
    /// binding: `const {x: c} = e, [a] = arr;` becomes
    /// `const __megi_destr_0 = e, c = __megi_destr_0.x, …`. Nested
    /// patterns and defaults remain syntax errors (expected Ident).
    pub(super) fn parse_destructuring_decl(
        &mut self,
        decls: &mut Vec<Stmt>,
    ) -> Result<(), VmError> {
        let temp = format!("__megi_destr_{}", self.destr_seq);
        self.destr_seq += 1;
        enum Access {
            Key(String),
            Index(usize),
        }
        let mut binds: Vec<(Access, String)> = Vec::new();
        if self.eat(TokenKind::LBrace)? {
            loop {
                if self.eat(TokenKind::RBrace)? {
                    break;
                }
                let (key, ident_key) = match self.cur.kind {
                    TokenKind::Ident => {
                        let tok = self.advance()?;
                        let name = self.slice(tok.span).to_owned();
                        (name.clone(), Some(name))
                    }
                    TokenKind::String => {
                        let tok = self.advance()?;
                        let raw = self.slice(tok.span);
                        (raw.trim_matches(['"', '\'']).to_owned(), None)
                    }
                    kind => {
                        return Err(VmError::Syntax {
                            message: format!("expected Ident, got {kind:?}"),
                            offset: self.cur.span.start,
                        });
                    }
                };
                let local = if self.eat(TokenKind::Colon)? {
                    let tok = self.expect(TokenKind::Ident)?;
                    self.slice(tok.span).to_owned()
                } else {
                    ident_key.ok_or_else(|| VmError::Syntax {
                        message: "expected ':' after string key in destructuring".to_owned(),
                        offset: self.cur.span.start,
                    })?
                };
                binds.push((Access::Key(key), local));
                if !self.eat(TokenKind::Comma)? {
                    self.expect(TokenKind::RBrace)?;
                    break;
                }
            }
        } else {
            self.expect(TokenKind::LBracket)?;
            let mut index = 0usize;
            loop {
                if self.eat(TokenKind::RBracket)? {
                    break;
                }
                if self.eat(TokenKind::Comma)? {
                    index += 1;
                    continue;
                }
                let tok = self.expect(TokenKind::Ident)?;
                binds.push((Access::Index(index), self.slice(tok.span).to_owned()));
                index += 1;
                if !self.eat(TokenKind::Comma)? {
                    self.expect(TokenKind::RBracket)?;
                    break;
                }
            }
        }
        self.expect(TokenKind::Eq)?;
        let init = self.parse_expr(1)?;
        decls.push(Stmt::VarDecl {
            name: temp.clone(),
            init: Some(init),
        });
        for (access, local) in binds {
            let base = Expr::Ident(temp.clone());
            let access_expr = match access {
                Access::Key(key) => Expr::Member {
                    object: Box::new(base),
                    prop: key,
                },
                Access::Index(i) => Expr::Index {
                    object: Box::new(base),
                    index: Box::new(Expr::Number(i as f64)),
                },
            };
            decls.push(Stmt::VarDecl {
                name: local,
                init: Some(access_expr),
            });
        }
        Ok(())
    }
}
