use policy_core::{DomainError, DomainResult, Money};

pub fn scale_money(value: Money, factor: f64) -> DomainResult<Money> {
    if !factor.is_finite() {
        return Err(DomainError::validation(
            "money.scale",
            "factor must be finite",
        ));
    }
    let raw = value.minor() as f64 * factor;
    if !raw.is_finite() || raw < i64::MIN as f64 || raw > i64::MAX as f64 {
        return Err(DomainError::overflow("money_ops::scale_money"));
    }
    Ok(Money(raw.round() as i64))
}

/// Multiplica un importe por un peso poblacional sin introducir floats en el
/// acumulador. El peso se redondea a 1e-6 de hogar.
pub fn weighted_money(value: Money, weight: f64) -> DomainResult<Money> {
    if !weight.is_finite() || weight < 0.0 {
        return Err(DomainError::validation(
            "money.weight",
            "weight must be finite and non-negative",
        ));
    }
    let weight_micros = (weight * 1_000_000.0).round();
    if weight_micros > i128::from(i64::MAX) as f64 {
        return Err(DomainError::overflow("money_ops::weighted_money weight"));
    }
    let raw = (i128::from(value.minor()) * (weight_micros as i128)) / 1_000_000;
    let result =
        i64::try_from(raw).map_err(|_| DomainError::overflow("money_ops::weighted_money"))?;
    Ok(Money(result))
}

pub fn divide_money(value: Money, divisor: i64) -> DomainResult<Money> {
    if divisor <= 0 {
        return Err(DomainError::validation(
            "money.divisor",
            "divisor must be greater than zero",
        ));
    }
    let divisor = i128::from(divisor);
    let numerator = i128::from(value.minor());
    let half = divisor / 2;
    let rounded = if numerator >= 0 {
        (numerator + half) / divisor
    } else {
        (numerator - half) / divisor
    };
    let result =
        i64::try_from(rounded).map_err(|_| DomainError::overflow("money_ops::divide_money"))?;
    Ok(Money(result))
}

pub fn sum_money<I>(values: I) -> DomainResult<Money>
where
    I: IntoIterator<Item = Money>,
{
    values
        .into_iter()
        .try_fold(Money::ZERO, |acc, value| acc.checked_add(value))
}

pub fn clamp_fraction(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}
