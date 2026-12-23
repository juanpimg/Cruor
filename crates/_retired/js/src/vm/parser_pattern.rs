//! Validation of array/object literals used as destructuring assignment
//! targets (ECMA-262 §13.15.5).

use super::ast::{AssignOp, Expr};
use super::token::VmError;

pub(super) fn validate_assign_pattern(expr: &Expr, offset: u32) -> Result<(), VmError> {
    match expr {
        Expr::Array(items) => {
            let len = items.len();
            for (index, item) in items.iter().enumerate() {
                if let Expr::Spread(inner) = item {
                    if index + 1 != len {
                        return Err(VmError::Syntax {
                            message: "rest element must be last".to_owned(),
                            offset,
                        });
                    }
                    validate_pattern_element(inner, offset)?;
                    continue;
                }
                if matches!(item, Expr::Undefined) {
                    continue;
                }
                validate_pattern_element(item, offset)?;
            }
            Ok(())
        }
        Expr::Object(entries) => {
            for (key, value) in entries {
                if key == "\u{0}spread" {
                    return Err(VmError::Syntax {
                        message: "object rest in assignment pattern is not supported".to_owned(),
                        offset,
                    });
                }
                if key == "\u{0}computed" {
                    return Err(VmError::Syntax {
                        message: "computed property in assignment pattern is not supported"
                            .to_owned(),
                        offset,
                    });
                }
                validate_pattern_element(value, offset)?;
            }
            Ok(())
        }
        _ => Err(VmError::Syntax {
            message: "invalid assignment target".to_owned(),
            offset,
        }),
    }
}

fn validate_pattern_element(expr: &Expr, offset: u32) -> Result<(), VmError> {
    match expr {
        Expr::Array(_) | Expr::Object(_) => validate_assign_pattern(expr, offset),
        Expr::Assign {
            op: AssignOp::Assign,
            ..
        } => Ok(()),
        Expr::DestructureAssign { target, .. } => validate_assign_pattern(target, offset),
        Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. } => Ok(()),
        _ => Err(VmError::Syntax {
            message: "invalid assignment target".to_owned(),
            offset,
        }),
    }
}
