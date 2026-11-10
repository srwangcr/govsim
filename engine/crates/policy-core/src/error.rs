use std::fmt;

/// Error de dominio. No contiene detalles de transporte ni de infraestructura:
/// el motor Wasm y la API traducen estos errores a sus respectivos contratos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    Validation { path: String, message: String },
    Overflow(String),
    NotFound(String),
    InvalidExpression(String),
}

impl DomainError {
    pub fn validation(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn overflow(context: impl Into<String>) -> Self {
        Self::Overflow(context.into())
    }

    pub fn invalid_expression(message: impl Into<String>) -> Self {
        Self::InvalidExpression(message.into())
    }
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation { path, message } => {
                write!(f, "validation error at `{path}`: {message}")
            }
            Self::Overflow(context) => write!(f, "numeric overflow: {context}"),
            Self::NotFound(what) => write!(f, "not found: {what}"),
            Self::InvalidExpression(message) => write!(f, "invalid expression: {message}"),
        }
    }
}

impl std::error::Error for DomainError {}

pub type DomainResult<T> = Result<T, DomainError>;
