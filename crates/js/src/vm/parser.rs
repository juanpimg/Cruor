//! Recursive-descent statement parser with lazy function-body skipping.

use super::ast::{FunctionAst, FunctionBody, Program, Stmt, SwitchCase};
use super::lexer::Lexer;
use super::token::{Span, Token, TokenKind, VmError};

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

#[derive(Clone)]
pub(super) struct Parser<'a> {
    pub(super) source: &'a str,
    pub(super) lexer: Lexer<'a>,
    pub(super) cur: Token,
    pub(super) lazy: bool,
    /// ECMA-262 §13.7.1: `in` is not allowed unparenthesised in a for header.
    pub(super) no_in: bool,
    /// Inside an async function body, where `await` is an operator (§12.9).
    pub(super) in_async: bool,
    /// Counter for synthesized destructuring temporaries (§13.3.3).
    pub(super) destr_seq: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, offset: usize, lazy: bool) -> Result<Self, VmError> {
        let mut lexer = Lexer::at_offset(source, offset);
        let cur = lexer.next_token()?;
        Ok(Self {
            source,
            lexer,
            cur,
            lazy,
            no_in: false,
            in_async: false,
            destr_seq: 0,
        })
    }

    pub(super) fn slice(&self, span: Span) -> &'a str {
        self.source
            .get(span.start as usize..span.end as usize)
            .unwrap_or("")
    }

    pub(super) fn advance(&mut self) -> Result<Token, VmError> {
        let prev = self.cur;
        self.cur = self.lexer.next_token()?;
        Ok(prev)
    }

    pub(super) fn eat(&mut self, kind: TokenKind) -> Result<bool, VmError> {
        if self.cur.kind == kind {
            self.advance()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(super) fn expect(&mut self, kind: TokenKind) -> Result<Token, VmError> {
        if self.cur.kind == kind {
            self.advance()
        } else {
            Err(VmError::Syntax {
                message: format!("expected {kind:?}, got {:?}", self.cur.kind),
                offset: self.cur.span.start,
            })
        }
    }

    pub(super) fn eat_semi(&mut self) -> Result<(), VmError> {
        if self.cur.kind == TokenKind::Semi {
            self.advance()?;
            Ok(())
        } else if self.cur.line_before
            || matches!(self.cur.kind, TokenKind::RBrace | TokenKind::Eof)
        {
            Ok(())
        } else {
            Err(VmError::Syntax {
                message: format!("expected ';' before {:?}", self.cur.kind),
                offset: self.cur.span.start,
            })
        }
    }

    pub(super) fn parse_stmt(&mut self) -> Result<Stmt, VmError> {
        if self.at_async_function()? {
            return Ok(Stmt::FuncDecl(self.parse_async_function(false)?));
        }
        if self.cur.kind == TokenKind::Ident {
            let mut lookahead = self.lexer.clone();
            if lookahead.next_token()?.kind == TokenKind::Colon {
                let label = self.slice(self.cur.span).to_owned();
                self.advance()?;
                self.expect(TokenKind::Colon)?;
                let body = self.parse_stmt()?;
                return Ok(Stmt::Labeled {
                    label,
                    body: Box::new(body),
                });
            }
        }
        match self.cur.kind {
            TokenKind::Semi => {
                self.advance()?;
                Ok(Stmt::Empty)
            }
            TokenKind::LBrace => Ok(Stmt::Block(self.parse_block_stmts()?)),
            TokenKind::Var | TokenKind::Let | TokenKind::Const => {
                let s = self.parse_var_decl()?;
                self.eat_semi()?;
                Ok(s)
            }
            TokenKind::Function => Ok(Stmt::FuncDecl(self.parse_function(false)?)),
            TokenKind::Class => self.parse_class(),
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::Do => self.parse_do_while(),
            TokenKind::Switch => self.parse_switch(),
            TokenKind::For => self.parse_for(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                self.advance()?;
                let label = if self.cur.kind == TokenKind::Ident && !self.cur.line_before {
                    let tok = self.advance()?;
                    Some(self.slice(tok.span).to_owned())
                } else {
                    None
                };
                self.eat_semi()?;
                Ok(Stmt::Break(label))
            }
            TokenKind::Continue => {
                self.advance()?;
                let label = if self.cur.kind == TokenKind::Ident && !self.cur.line_before {
                    let tok = self.advance()?;
                    Some(self.slice(tok.span).to_owned())
                } else {
                    None
                };
                self.eat_semi()?;
                Ok(Stmt::Continue(label))
            }
            TokenKind::Throw => {
                self.advance()?;
                let expr = self.parse_comma_expr()?;
                self.eat_semi()?;
                Ok(Stmt::Throw(expr))
            }
            TokenKind::Try => self.parse_try(),
            _ => {
                let expr = self.parse_comma_expr()?;
                self.eat_semi()?;
                Ok(Stmt::Expr(expr))
            }
        }
    }

    pub(super) fn parse_block_stmts(&mut self) -> Result<Vec<Stmt>, VmError> {
        self.expect(TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        while self.cur.kind != TokenKind::RBrace && self.cur.kind != TokenKind::Eof {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(TokenKind::RBrace)?;
        Ok(stmts)
    }

    fn parse_var_decl(&mut self) -> Result<Stmt, VmError> {
        let is_lexical = matches!(self.cur.kind, TokenKind::Let | TokenKind::Const);
        self.advance()?;
        let mut decls = Vec::new();
        loop {
            if matches!(self.cur.kind, TokenKind::LBrace | TokenKind::LBracket) {
                self.parse_destructuring_decl(&mut decls, is_lexical)?;
            } else {
                let name_tok = self.expect(TokenKind::Ident)?;
                let name = self.slice(name_tok.span).to_owned();
                let init = if self.eat(TokenKind::Eq)? {
                    Some(self.parse_expr(1)?)
                } else {
                    None
                };
                decls.push(Stmt::VarDecl {
                    name,
                    init,
                    is_lexical,
                });
            }
            if !self.eat(TokenKind::Comma)? {
                break;
            }
        }
        if decls.len() == 1 {
            Ok(decls.pop().expect("len == 1"))
        } else {
            Ok(Stmt::DeclList(decls))
        }
    }

    pub(super) fn parse_function(&mut self, optional_name: bool) -> Result<FunctionAst, VmError> {
        self.parse_function_inner(optional_name, false)
    }

    pub(super) fn parse_func_body(&mut self) -> Result<FunctionBody, VmError> {
        if self.lazy {
            if self.cur.kind != TokenKind::LBrace {
                return Err(VmError::Syntax {
                    message: "expected '{' before function body".to_owned(),
                    offset: self.cur.span.start,
                });
            }
            let mut body_lexer = Lexer::at_offset(self.source, self.cur.span.start as usize);
            let span = body_lexer.skip_braced_body()?;
            self.lexer = body_lexer;
            self.cur = self.lexer.next_token()?;
            Ok(FunctionBody::Lazy(span))
        } else {
            Ok(FunctionBody::Eager(self.parse_block_stmts()?))
        }
    }

    fn parse_if(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_comma_expr()?;
        self.expect(TokenKind::RParen)?;
        let then_branch = Box::new(self.parse_stmt()?);
        let else_branch = if self.eat(TokenKind::Else)? {
            Some(Box::new(self.parse_stmt()?))
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then_branch,
            else_branch,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_comma_expr()?;
        self.expect(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::While { cond, body })
    }

    fn parse_do_while(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        let body = Box::new(self.parse_stmt()?);
        self.expect(TokenKind::While)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_comma_expr()?;
        self.expect(TokenKind::RParen)?;
        if self.cur.kind == TokenKind::Semi {
            self.advance()?;
        }
        Ok(Stmt::DoWhile { body, cond })
    }

    fn parse_switch(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        self.expect(TokenKind::LParen)?;
        let disc = self.parse_comma_expr()?;
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::LBrace)?;
        let mut cases = Vec::new();
        while self.cur.kind != TokenKind::RBrace && self.cur.kind != TokenKind::Eof {
            let test = if self.eat(TokenKind::Case)? {
                let expr = self.parse_comma_expr()?;
                self.expect(TokenKind::Colon)?;
                Some(expr)
            } else {
                self.expect(TokenKind::Default)?;
                self.expect(TokenKind::Colon)?;
                None
            };
            let mut body = Vec::new();
            while !matches!(
                self.cur.kind,
                TokenKind::Case | TokenKind::Default | TokenKind::RBrace | TokenKind::Eof
            ) {
                body.push(self.parse_stmt()?);
            }
            cases.push(SwitchCase { test, body });
        }
        self.expect(TokenKind::RBrace)?;
        Ok(Stmt::Switch { disc, cases })
    }

    fn parse_for(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        let next_non_space = self.source[self.cur.span.end as usize..]
            .bytes()
            .find(|byte| !byte.is_ascii_whitespace());
        let is_await = self.cur.kind == TokenKind::Ident
            && self.slice(self.cur.span) == "await"
            && next_non_space == Some(b'(');
        if is_await {
            self.advance()?;
        }
        self.expect(TokenKind::LParen)?;
        if let Some(stmt) = self.try_parse_for_in_of(is_await)? {
            return Ok(stmt);
        }
        self.no_in = true;
        let init = if self.eat(TokenKind::Semi)? {
            None
        } else if matches!(
            self.cur.kind,
            TokenKind::Var | TokenKind::Let | TokenKind::Const
        ) {
            let decl = self.parse_var_decl()?;
            self.expect(TokenKind::Semi)?;
            Some(Box::new(decl))
        } else {
            let expr = self.parse_comma_expr()?;
            if self.cur.kind == TokenKind::In {
                return Err(VmError::Syntax {
                    message: "unparenthesised 'in' in for header".to_owned(),
                    offset: self.cur.span.start,
                });
            }
            self.expect(TokenKind::Semi)?;
            Some(Box::new(Stmt::Expr(expr)))
        };
        let cond = if self.eat(TokenKind::Semi)? {
            None
        } else {
            let expr = self.parse_comma_expr()?;
            if self.cur.kind == TokenKind::In {
                return Err(VmError::Syntax {
                    message: "unparenthesised 'in' in for header".to_owned(),
                    offset: self.cur.span.start,
                });
            }
            self.expect(TokenKind::Semi)?;
            Some(expr)
        };
        let update = if self.cur.kind == TokenKind::RParen {
            None
        } else {
            let expr = self.parse_comma_expr()?;
            if self.cur.kind == TokenKind::In {
                return Err(VmError::Syntax {
                    message: "unparenthesised 'in' in for header".to_owned(),
                    offset: self.cur.span.start,
                });
            }
            Some(expr)
        };
        self.no_in = false;
        self.expect(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::For {
            init,
            cond,
            update,
            body,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        if self.cur.line_before
            || matches!(
                self.cur.kind,
                TokenKind::Semi | TokenKind::RBrace | TokenKind::Eof
            )
        {
            self.eat(TokenKind::Semi)?;
            return Ok(Stmt::Return(None));
        }
        let expr = self.parse_comma_expr()?;
        self.eat_semi()?;
        Ok(Stmt::Return(Some(expr)))
    }

    fn parse_try(&mut self) -> Result<Stmt, VmError> {
        self.advance()?;
        let body = self.parse_block_stmts()?;
        let (catch_param, catch_body) = if self.eat(TokenKind::Catch)? {
            let param = if self.eat(TokenKind::LParen)? {
                let tok = self.expect(TokenKind::Ident)?;
                self.expect(TokenKind::RParen)?;
                Some(self.slice(tok.span).to_owned())
            } else {
                None
            };
            (param, Some(self.parse_block_stmts()?))
        } else {
            (None, None)
        };
        let finally_body = if self.eat(TokenKind::Finally)? {
            Some(self.parse_block_stmts()?)
        } else {
            None
        };
        Ok(Stmt::Try {
            body,
            catch_param,
            catch_body,
            finally_body,
        })
    }

    fn try_parse_for_in_of(&mut self, is_await: bool) -> Result<Option<Stmt>, VmError> {
        let saved = self.clone();
        let is_lexical = matches!(self.cur.kind, TokenKind::Let | TokenKind::Const);
        let is_decl = is_lexical || self.cur.kind == TokenKind::Var;
        if is_decl {
            self.advance()?;
        }
        let (var_name, mut prologue) =
            if matches!(self.cur.kind, TokenKind::LBrace | TokenKind::LBracket) {
                if !is_decl {
                    *self = saved;
                    return Ok(None);
                }
                self.parse_for_binding_pattern()?
            } else if self.cur.kind == TokenKind::Ident {
                let var_tok = self.advance()?;
                (self.slice(var_tok.span).to_owned(), Vec::new())
            } else {
                *self = saved;
                return Ok(None);
            };
        if self.eat(TokenKind::In)? {
            let object = self.parse_comma_expr()?;
            self.expect(TokenKind::RParen)?;
            let body_stmt = self.parse_stmt()?;
            let body = if prologue.is_empty() {
                Box::new(body_stmt)
            } else {
                prologue.push(body_stmt);
                Box::new(Stmt::DeclList(prologue))
            };
            return Ok(Some(Stmt::ForIn {
                var_name,
                is_decl,
                is_lexical,
                object,
                body,
            }));
        }
        if self.cur.kind == TokenKind::Ident && self.slice(self.cur.span) == "of" {
            self.advance()?;
            let iterable = self.parse_expr(0)?;
            self.expect(TokenKind::RParen)?;
            let body_stmt = self.parse_stmt()?;
            let body = if prologue.is_empty() {
                Box::new(body_stmt)
            } else {
                prologue.push(body_stmt);
                Box::new(Stmt::DeclList(prologue))
            };
            return Ok(Some(Stmt::ForOf {
                var_name,
                is_decl,
                is_lexical,
                iterable,
                body,
                is_await,
            }));
        }
        *self = saved;
        Ok(None)
    }
}
