use serde::{Deserialize, Serialize};

use crate::error::{DomainError, DomainResult};
use crate::money::Money;

const MAX_DEPTH: u16 = 64;

/// AST seguro para reglas configurables. No se evalúa código arbitrario:
/// el parser del backend solo acepta este árbol cerrado y el motor Wasm
/// lo interpreta con límites de profundidad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Expr {
    Const {
        value: f64,
    },
    Var {
        name: String,
    },
    Add {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Sub {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Mul {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Div {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Min {
        args: Vec<Expr>,
    },
    Max {
        args: Vec<Expr>,
    },
    Clamp {
        value: Box<Expr>,
        min: Box<Expr>,
        max: Box<Expr>,
    },
    Gt {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Gte {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Lt {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Lte {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Eq {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        #[serde(rename = "else")]
        else_branch: Box<Expr>,
    },
}

pub trait EvalContext {
    fn resolve(&self, name: &str) -> Option<f64>;
}

impl Expr {
    pub fn eval(&self, ctx: &impl EvalContext) -> DomainResult<f64> {
        self.eval_at(ctx, 0)
    }

    pub fn eval_money(&self, ctx: &impl EvalContext) -> DomainResult<Money> {
        let value = self.eval(ctx)?;
        if !value.is_finite() {
            return Err(DomainError::invalid_expression(
                "expression produced a non-finite value",
            ));
        }
        let scaled = value.round();
        if scaled < i64::MIN as f64 || scaled > i64::MAX as f64 {
            return Err(DomainError::overflow("expression::eval_money"));
        }
        Ok(Money(scaled as i64))
    }

    fn eval_at(&self, ctx: &impl EvalContext, depth: u16) -> DomainResult<f64> {
        if depth > MAX_DEPTH {
            return Err(DomainError::invalid_expression(
                "expression exceeds maximum depth",
            ));
        }
        let next = depth + 1;

        let result = match self {
            Self::Const { value } => *value,
            Self::Var { name } => ctx.resolve(name).ok_or_else(|| {
                DomainError::invalid_expression(format!("unknown variable `{name}`"))
            })?,
            Self::Add { lhs, rhs } => lhs.eval_at(ctx, next)? + rhs.eval_at(ctx, next)?,
            Self::Sub { lhs, rhs } => lhs.eval_at(ctx, next)? - rhs.eval_at(ctx, next)?,
            Self::Mul { lhs, rhs } => lhs.eval_at(ctx, next)? * rhs.eval_at(ctx, next)?,
            Self::Div { lhs, rhs } => {
                let denominator = rhs.eval_at(ctx, next)?;
                if denominator == 0.0 {
                    return Err(DomainError::invalid_expression("division by zero"));
                }
                lhs.eval_at(ctx, next)? / denominator
            }
            Self::Min { args } => {
                if args.is_empty() {
                    return Err(DomainError::invalid_expression(
                        "min requires at least one argument",
                    ));
                }
                args.iter().try_fold(f64::INFINITY, |acc, expr| {
                    Ok::<_, DomainError>(acc.min(expr.eval_at(ctx, next)?))
                })?
            }
            Self::Max { args } => {
                if args.is_empty() {
                    return Err(DomainError::invalid_expression(
                        "max requires at least one argument",
                    ));
                }
                args.iter().try_fold(f64::NEG_INFINITY, |acc, expr| {
                    Ok::<_, DomainError>(acc.max(expr.eval_at(ctx, next)?))
                })?
            }
            Self::Clamp { value, min, max } => value
                .eval_at(ctx, next)?
                .clamp(min.eval_at(ctx, next)?, max.eval_at(ctx, next)?),
            Self::Gt { lhs, rhs } => {
                if lhs.eval_at(ctx, next)? > rhs.eval_at(ctx, next)? {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Gte { lhs, rhs } => {
                if lhs.eval_at(ctx, next)? >= rhs.eval_at(ctx, next)? {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Lt { lhs, rhs } => {
                if lhs.eval_at(ctx, next)? < rhs.eval_at(ctx, next)? {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Lte { lhs, rhs } => {
                if lhs.eval_at(ctx, next)? <= rhs.eval_at(ctx, next)? {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Eq { lhs, rhs } => {
                if (lhs.eval_at(ctx, next)? - rhs.eval_at(ctx, next)?).abs() < f64::EPSILON {
                    1.0
                } else {
                    0.0
                }
            }
            Self::If {
                cond,
                then,
                else_branch,
            } => {
                if cond.eval_at(ctx, next)? != 0.0 {
                    then.eval_at(ctx, next)?
                } else {
                    else_branch.eval_at(ctx, next)?
                }
            }
        };

        if !result.is_finite() {
            return Err(DomainError::invalid_expression(
                "expression produced a non-finite value",
            ));
        }
        Ok(result)
    }
}
