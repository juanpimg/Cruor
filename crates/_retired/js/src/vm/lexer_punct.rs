//! Punctuator token scanner for the byte-oriented JavaScript lexer.

use super::lexer::Lexer;
use super::token::{TokenKind, VmError};

impl<'a> Lexer<'a> {
    pub(super) fn scan_punct(&mut self, b: u8) -> Result<TokenKind, VmError> {
        let b1 = self.src.get(self.pos + 1).copied().unwrap_or(0);
        let b2 = self.src.get(self.pos + 2).copied().unwrap_or(0);
        let b3 = self.src.get(self.pos + 3).copied().unwrap_or(0);
        let (kind, len) = match (b, b1, b2) {
            (b'=', b'=', b'=') => (TokenKind::EqEqEq, 3),
            (b'!', b'=', b'=') => (TokenKind::BangEqEq, 3),
            (b'&', b'&', b'=') => (TokenKind::AmpAmpEq, 3),
            (b'|', b'|', b'=') => (TokenKind::PipePipeEq, 3),
            (b'?', b'?', b'=') => (TokenKind::QuestionQuestionEq, 3),
            (b'>', b'>', b'>') => {
                if b3 == b'=' {
                    (TokenKind::UshrEq, 4)
                } else {
                    (TokenKind::Ushr, 3)
                }
            }
            (b'<', b'<', b'=') => (TokenKind::ShlEq, 3),
            (b'>', b'>', b'=') => (TokenKind::ShrEq, 3),
            (b'*', b'*', b'=') => (TokenKind::StarStarEq, 3),
            (b'=', b'=', _) => (TokenKind::EqEq, 2),
            (b'=', b'>', _) => (TokenKind::Arrow, 2),
            (b'!', b'=', _) => (TokenKind::BangEq, 2),
            (b'<', b'=', _) => (TokenKind::Le, 2),
            (b'>', b'=', _) => (TokenKind::Ge, 2),
            (b'<', b'<', _) => (TokenKind::Shl, 2),
            (b'>', b'>', _) => (TokenKind::Shr, 2),
            (b'&', b'&', _) => (TokenKind::AmpAmp, 2),
            (b'|', b'|', _) => (TokenKind::PipePipe, 2),
            (b'?', b'?', _) => (TokenKind::QuestionQuestion, 2),
            (b'*', b'*', _) => (TokenKind::StarStar, 2),
            (b'+', b'+', _) => (TokenKind::PlusPlus, 2),
            (b'-', b'-', _) => (TokenKind::MinusMinus, 2),
            (b'+', b'=', _) => (TokenKind::PlusEq, 2),
            (b'-', b'=', _) => (TokenKind::MinusEq, 2),
            (b'*', b'=', _) => (TokenKind::StarEq, 2),
            (b'/', b'=', _) => (TokenKind::SlashEq, 2),
            (b'%', b'=', _) => (TokenKind::PercentEq, 2),
            (b'|', b'=', _) => (TokenKind::PipeEq, 2),
            (b'&', b'=', _) => (TokenKind::AmpEq, 2),
            (b'^', b'=', _) => (TokenKind::CaretEq, 2),
            (b'(', _, _) => (TokenKind::LParen, 1),
            (b')', _, _) => (TokenKind::RParen, 1),
            (b'{', _, _) => (TokenKind::LBrace, 1),
            (b'}', _, _) => (TokenKind::RBrace, 1),
            (b'[', _, _) => (TokenKind::LBracket, 1),
            (b']', _, _) => (TokenKind::RBracket, 1),
            (b';', _, _) => (TokenKind::Semi, 1),
            (b',', _, _) => (TokenKind::Comma, 1),
            (b'.', _, _) => (TokenKind::Dot, 1),
            (b':', _, _) => (TokenKind::Colon, 1),
            (b'?', _, _) => (TokenKind::Question, 1),
            (b'+', _, _) => (TokenKind::Plus, 1),
            (b'-', _, _) => (TokenKind::Minus, 1),
            (b'*', _, _) => (TokenKind::Star, 1),
            (b'/', _, _) => (TokenKind::Slash, 1),
            (b'%', _, _) => (TokenKind::Percent, 1),
            (b'=', _, _) => (TokenKind::Eq, 1),
            (b'!', _, _) => (TokenKind::Bang, 1),
            (b'<', _, _) => (TokenKind::Lt, 1),
            (b'>', _, _) => (TokenKind::Gt, 1),
            (b'&', _, _) => (TokenKind::Amp, 1),
            (b'|', _, _) => (TokenKind::Pipe, 1),
            (b'^', _, _) => (TokenKind::Caret, 1),
            (b'~', _, _) => (TokenKind::Tilde, 1),
            _ => {
                return Err(VmError::Syntax {
                    message: format!("unexpected byte 0x{b:02x}"),
                    offset: self.pos as u32,
                });
            }
        };
        self.pos += len;
        Ok(kind)
    }
}
