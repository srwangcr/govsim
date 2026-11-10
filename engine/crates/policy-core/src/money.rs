use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

use crate::error::{DomainError, DomainResult};

/// Importe monetario en la unidad menor de la moneda configurada.
/// Para EUR/CRC: 1 unidad = 1 céntimo. Nunca se usa `f64` para acumular dinero.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Self = Self(0);

    pub const fn from_minor(value: i64) -> Self {
        Self(value)
    }

    pub const fn minor(self) -> i64 {
        self.0
    }

    pub fn from_major(value: f64) -> DomainResult<Self> {
        if !value.is_finite() {
            return Err(DomainError::validation("money", "value must be finite"));
        }
        let scaled = (value * 100.0).round();
        if scaled < i64::MIN as f64 || scaled > i64::MAX as f64 {
            return Err(DomainError::overflow("money::from_major"));
        }
        Ok(Self(scaled as i64))
    }

    pub fn major(self) -> f64 {
        self.0 as f64 / 100.0
    }

    pub fn checked_add(self, other: Self) -> DomainResult<Self> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or_else(|| DomainError::overflow("money::checked_add"))
    }

    pub fn checked_sub(self, other: Self) -> DomainResult<Self> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or_else(|| DomainError::overflow("money::checked_sub"))
    }

    pub fn saturating_sub_zero(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0).max(0))
    }

    pub fn max_zero(self) -> Self {
        Self(self.0.max(0))
    }

    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    /// Multiplica por una fracción racional exacta y redondea half-away-from-zero.
    /// Se usa para anualizar una base trimestral sin pasar por `f64`.
    pub fn mul_div(self, numerator: i64, denominator: i64) -> DomainResult<Self> {
        if denominator <= 0 {
            return Err(DomainError::validation(
                "money.mul_div",
                "denominator must be greater than zero",
            ));
        }
        let numerator_i128 = i128::from(self.0) * i128::from(numerator);
        let denominator_i128 = i128::from(denominator);
        let half = denominator_i128 / 2;
        let rounded = if numerator_i128 >= 0 {
            (numerator_i128 + half) / denominator_i128
        } else {
            (numerator_i128 - half) / denominator_i128
        };
        let result = i64::try_from(rounded).map_err(|_| DomainError::overflow("money::mul_div"))?;
        Ok(Self(result))
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Tipo de interés expresado en puntos básicos (1 bp = 0,01 %).
/// El JSON viaja como fracción decimal (`0.19` = 19 %) y se convierte
/// a entero en el borde, evitando drift en cálculos sucesivos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rate {
    bp: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoundingMode {
    #[default]
    Nearest,
    Floor,
    Ceiling,
}

impl Rate {
    pub const ZERO: Self = Self { bp: 0 };
    pub const ONE: Self = Self { bp: 10_000 };

    pub fn from_bp(bp: u32) -> DomainResult<Self> {
        if bp > 10_000 {
            return Err(DomainError::validation(
                "rate",
                format!("basis points must be within 0..=10000, got {bp}"),
            ));
        }
        Ok(Self { bp })
    }

    pub fn from_fraction(fraction: f64) -> DomainResult<Self> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(DomainError::validation(
                "rate",
                format!("rate must be within 0..=1, got {fraction}"),
            ));
        }
        Ok(Self {
            bp: (fraction * 10_000.0).round() as u32,
        })
    }

    pub fn from_percent(percent: f64) -> DomainResult<Self> {
        Self::from_fraction(percent / 100.0)
    }

    pub const fn bp(self) -> u32 {
        self.bp
    }

    pub fn fraction(self) -> f64 {
        f64::from(self.bp) / 10_000.0
    }

    pub fn percent(self) -> f64 {
        self.fraction() * 100.0
    }

    /// Multiplica un importe por el tipo y redondea a la unidad menor.
    pub fn apply(self, amount: Money, rounding: RoundingMode) -> DomainResult<Money> {
        let numerator = i128::from(amount.0) * i128::from(self.bp);
        let denominator = 10_000_i128;
        let rounded = match rounding {
            RoundingMode::Nearest => {
                // Redondeo half-away-from-zero, simétrico para negativos.
                let half = denominator / 2;
                if numerator >= 0 {
                    (numerator + half) / denominator
                } else {
                    (numerator - half) / denominator
                }
            }
            RoundingMode::Floor => numerator.div_euclid(denominator),
            RoundingMode::Ceiling => -((-numerator).div_euclid(denominator)),
        };
        let value = i64::try_from(rounded)
            .map_err(|_| DomainError::overflow("rate::apply result does not fit in i64"))?;
        Ok(Money(value))
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}%", self.percent())
    }
}

impl Serialize for Rate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.fraction())
    }
}

struct RateVisitor;

impl Visitor<'_> for RateVisitor {
    type Value = Rate;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a decimal fraction between 0 and 1, or a numeric string")
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
        Rate::from_fraction(value).map_err(E::custom)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
        self.visit_f64(value as f64)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
        self.visit_f64(value as f64)
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        let parsed = value
            .parse::<f64>()
            .map_err(|_| E::custom(format!("invalid rate string `{value}`")))?;
        self.visit_f64(parsed)
    }
}

impl<'de> Deserialize<'de> for Rate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(RateVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_nearest_half_away_from_zero() {
        let rate = Rate::from_percent(19.0).unwrap();
        assert_eq!(
            rate.apply(Money(10_000), RoundingMode::Nearest).unwrap().0,
            1_900
        );
        assert_eq!(
            rate.apply(Money(-10_000), RoundingMode::Nearest).unwrap().0,
            -1_900
        );
    }

    #[test]
    fn rejects_out_of_range_rates() {
        assert!(Rate::from_fraction(1.01).is_err());
        assert!(Rate::from_fraction(-0.01).is_err());
        assert!(Rate::from_fraction(f64::NAN).is_err());
    }
}
