//! Normalización de fuentes externas al vocabulario canónico del motor.
//! El motor nunca ve `NY.GDP.MKTP.CN` ni campos específicos del Banco Mundial.

pub mod snapshot;

use std::collections::BTreeMap;

use policy_core::{
    CanonicalIndicator, DataTransform, DomainError, DomainResult, Frequency, IndicatorBinding,
    Period, Unit,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawObservation {
    pub source: String,
    pub indicator: String,
    pub country_iso3: String,
    pub period: String,
    pub value: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub obs_status: Option<String>,
    #[serde(default)]
    pub vintage: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedObservation {
    pub canonical: CanonicalIndicator,
    pub country_iso3: String,
    pub period: Period,
    pub value: f64,
    pub unit: Unit,
    pub source: String,
    pub source_indicator: String,
    pub vintage: String,
    pub method: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBankRow {
    pub indicator: WorldBankCode,
    pub country: WorldBankCode,
    #[serde(rename = "countryiso3code")]
    pub country_iso3: String,
    pub date: String,
    pub value: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub obs_status: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBankCode {
    pub id: String,
    pub value: String,
}

impl WorldBankRow {
    pub fn into_raw(self) -> RawObservation {
        RawObservation {
            source: "worldbank".to_string(),
            indicator: self.indicator.id,
            country_iso3: self.country_iso3,
            period: self.date,
            value: self.value,
            unit: self.unit,
            obs_status: self.obs_status,
            vintage: None,
        }
    }
}

pub struct IngestionPipeline {
    bindings: BTreeMap<CanonicalIndicator, IndicatorBinding>,
}

impl IngestionPipeline {
    pub fn new(bindings: Vec<IndicatorBinding>) -> DomainResult<Self> {
        let mut indexed = BTreeMap::new();
        for (index, binding) in bindings.into_iter().enumerate() {
            binding.validate(&format!("bindings[{index}]"))?;
            if indexed.insert(binding.canonical, binding).is_some() {
                return Err(DomainError::validation(
                    format!("bindings[{index}].canonical"),
                    "duplicate canonical indicator binding",
                ));
            }
        }
        Ok(Self { bindings: indexed })
    }

    pub fn normalize(
        &self,
        canonical: CanonicalIndicator,
        raw: &RawObservation,
    ) -> DomainResult<NormalizedObservation> {
        let binding = self
            .bindings
            .get(&canonical)
            .ok_or_else(|| DomainError::NotFound(format!("binding for {canonical:?}")))?;
        normalize(binding, raw)
    }
}

pub fn normalize(
    binding: &IndicatorBinding,
    raw: &RawObservation,
) -> DomainResult<NormalizedObservation> {
    if binding.source_indicator != raw.indicator {
        return Err(DomainError::validation(
            "observation.indicator",
            format!(
                "binding expects `{}`, got `{}`",
                binding.source_indicator, raw.indicator
            ),
        ));
    }
    let value = raw.value.ok_or_else(|| {
        DomainError::NotFound(format!(
            "observation value for {} {}",
            raw.country_iso3, raw.period
        ))
    })?;
    if !value.is_finite() {
        return Err(DomainError::validation(
            "observation.value",
            "value must be finite",
        ));
    }

    let mut method = Vec::new();
    let transformed = apply_transform(&binding.transform, value, &raw.period, &mut method)?;
    let scaled = binding.scale * transformed;
    if !scaled.is_finite() {
        return Err(DomainError::overflow("normalize::scale"));
    }

    Ok(NormalizedObservation {
        canonical: binding.canonical,
        country_iso3: raw.country_iso3.clone(),
        period: parse_period(&raw.period, binding.frequency)?,
        value: scaled,
        unit: binding.unit,
        source: raw.source.clone(),
        source_indicator: raw.indicator.clone(),
        vintage: raw
            .vintage
            .clone()
            .or_else(|| binding.vintage.clone())
            .unwrap_or_else(|| "current".to_string()),
        method,
    })
}

fn apply_transform(
    transform: &DataTransform,
    value: f64,
    period: &str,
    method: &mut Vec<String>,
) -> DomainResult<f64> {
    match transform {
        DataTransform::Identity => Ok(value),
        DataTransform::PercentToRate => {
            method.push("percent_to_rate".to_string());
            Ok(value / 100.0)
        }
        DataTransform::MultiplyBy { factor } => {
            if !factor.is_finite() {
                return Err(DomainError::validation(
                    "transform.factor",
                    "factor must be finite",
                ));
            }
            method.push(format!("multiply_by:{factor}"));
            Ok(value * factor)
        }
        DataTransform::DivideBy { divisor } => {
            if !divisor.is_finite() || *divisor == 0.0 {
                return Err(DomainError::validation(
                    "transform.divisor",
                    "divisor must be finite and non-zero",
                ));
            }
            method.push(format!("divide_by:{divisor}"));
            Ok(value / divisor)
        }
        DataTransform::Deflate { base_year } => {
            let year = parse_period(period, Frequency::Annual)?.year;
            if year == *base_year {
                return Ok(value);
            }
            Err(DomainError::validation(
                "transform.deflate",
                "deflate requires the deflator series; use `deflate_with`",
            ))
        }
        DataTransform::AnnualToQuarterly => {
            method.push("annual_to_quarterly:requires_series_expansion".to_string());
            Ok(value)
        }
    }
}

/// Expande una observación anual a cuatro trimestres. Para flujos, divide
/// el valor entre 4; para stocks, lo repite. La decisión es explícita para
/// evitar que un PIB anual se interprete como PIB trimestral.
pub fn expand_annual(
    observation: &NormalizedObservation,
    is_flow: bool,
) -> DomainResult<Vec<NormalizedObservation>> {
    if observation.period.quarter != 4 {
        return Err(DomainError::validation(
            "observation.period",
            "annual expansion expects a Q4/annual anchor",
        ));
    }
    let quarterly_value = if is_flow {
        observation.value / 4.0
    } else {
        observation.value
    };
    let mut output = Vec::with_capacity(4);
    for quarter in 1..=4_u8 {
        let mut item = observation.clone();
        item.period = Period::new(observation.period.year, quarter)?;
        item.value = quarterly_value;
        item.method.push(format!(
            "expand_annual:{}",
            if is_flow { "flow" } else { "stock" }
        ));
        output.push(item);
    }
    Ok(output)
}

pub fn parse_period(raw: &str, frequency: Frequency) -> DomainResult<Period> {
    match frequency {
        Frequency::Annual => {
            let year = raw
                .parse::<i32>()
                .map_err(|_| DomainError::validation("period", format!("invalid year `{raw}`")))?;
            Period::new(year, 4)
        }
        Frequency::Quarterly => {
            let (year, quarter) = raw.split_once("-Q").ok_or_else(|| {
                DomainError::validation("period", format!("expected YYYY-Qn, got `{raw}`"))
            })?;
            let year = year
                .parse::<i32>()
                .map_err(|_| DomainError::validation("period", format!("invalid year `{year}`")))?;
            let quarter = quarter.parse::<u8>().map_err(|_| {
                DomainError::validation("period", format!("invalid quarter `{quarter}`"))
            })?;
            Period::new(year, quarter)
        }
        Frequency::Monthly => {
            let (year, month) = raw.split_once('-').ok_or_else(|| {
                DomainError::validation("period", format!("expected YYYY-MM, got `{raw}`"))
            })?;
            let year = year
                .parse::<i32>()
                .map_err(|_| DomainError::validation("period", format!("invalid year `{year}`")))?;
            let month = month.parse::<u8>().map_err(|_| {
                DomainError::validation("period", format!("invalid month `{month}`"))
            })?;
            if !(1..=12).contains(&month) {
                return Err(DomainError::validation(
                    "period",
                    "month must be within 1..=12",
                ));
            }
            Period::new(year, (month - 1) / 3 + 1)
        }
    }
}

/// Convierte un valor canónico en unidades mayores a la unidad menor exacta
/// de la moneda configurada por el país.
pub fn to_minor_units(value: f64, minor_unit: u8) -> DomainResult<i64> {
    if !value.is_finite() {
        return Err(DomainError::validation(
            "money.value",
            "value must be finite",
        ));
    }
    if minor_unit > 4 {
        return Err(DomainError::validation(
            "money.minorUnit",
            "minor unit must be within 0..=4",
        ));
    }
    let factor = 10_f64.powi(i32::from(minor_unit));
    let scaled = value * factor;
    if !scaled.is_finite() || scaled < i64::MIN as f64 || scaled > i64::MAX as f64 {
        return Err(DomainError::overflow("to_minor_units"));
    }
    Ok(scaled.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use policy_core::DataTransform;

    fn binding() -> IndicatorBinding {
        IndicatorBinding {
            canonical: CanonicalIndicator::UnemploymentRate,
            source: "worldbank".into(),
            source_indicator: "SL.UEM.TOTL.ZS".into(),
            unit: Unit::Ratio,
            frequency: Frequency::Annual,
            scale: 1.0,
            transform: DataTransform::PercentToRate,
            vintage: Some("2024".into()),
        }
    }

    #[test]
    fn normalizes_world_bank_percent_to_rate() {
        let raw = RawObservation {
            source: "worldbank".into(),
            indicator: "SL.UEM.TOTL.ZS".into(),
            country_iso3: "ESP".into(),
            period: "2023".into(),
            value: Some(12.1),
            unit: Some("%".into()),
            obs_status: None,
            vintage: None,
        };
        let result = normalize(&binding(), &raw).unwrap();
        assert!((result.value - 0.121).abs() < 1e-12);
        assert_eq!(result.period, Period::new(2023, 4).unwrap());
        assert_eq!(result.vintage, "2024");
    }

    #[test]
    fn rejects_wrong_indicator() {
        let mut raw = RawObservation {
            source: "worldbank".into(),
            indicator: "NY.GDP.MKTP.CN".into(),
            country_iso3: "ESP".into(),
            period: "2023".into(),
            value: Some(1.0),
            unit: None,
            obs_status: None,
            vintage: None,
        };
        assert!(normalize(&binding(), &raw).is_err());
        raw.indicator = "SL.UEM.TOTL.ZS".into();
        assert!(normalize(&binding(), &raw).is_ok());
    }
}
