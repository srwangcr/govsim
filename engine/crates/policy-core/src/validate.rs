use crate::error::{DomainError, DomainResult};

/// Contrato de validación estructural. La API .NET lo replica con un
/// `ValidationPipeline` para rechazar configuraciones antes de persistirlas;
/// el Wasm lo ejecuta de nuevo al cargar el perfil (defensa en profundidad).
pub trait Validate {
    fn validate(&self) -> DomainResult<()>;
}

pub(crate) fn require_non_empty(value: &str, path: &str) -> DomainResult<()> {
    if value.trim().is_empty() {
        return Err(DomainError::validation(path, "value is required"));
    }
    Ok(())
}

pub(crate) fn require_range(value: f64, min: f64, max: f64, path: &str) -> DomainResult<()> {
    if !value.is_finite() || value < min || value > max {
        return Err(DomainError::validation(
            path,
            format!("value must be finite and within [{min}, {max}], got {value}"),
        ));
    }
    Ok(())
}

pub(crate) fn require_non_negative(value: i64, path: &str) -> DomainResult<()> {
    if value < 0 {
        return Err(DomainError::validation(path, "value cannot be negative"));
    }
    Ok(())
}

pub(crate) fn require_iso_date(value: &str, path: &str) -> DomainResult<()> {
    let bytes = value.as_bytes();
    let valid = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    if !valid {
        return Err(DomainError::validation(
            path,
            format!("expected ISO-8601 date (YYYY-MM-DD), got `{value}`"),
        ));
    }
    Ok(())
}
