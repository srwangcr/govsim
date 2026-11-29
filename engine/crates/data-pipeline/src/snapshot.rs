//! Snapshot verificable de fuentes públicas y su normalización al dominio.
//!
//! Un snapshot es evidencia: guarda la URL y licencia de cada fuente, la fecha
//! de descarga y un SHA-256 de las observaciones. El CLI `govsim-ingest` lo
//! convierte en un informe de importación; el test de calibración usa el mismo
//! informe para anclar la simulación a cifras ejecutadas, no ilustrativas.

use std::collections::BTreeMap;

use policy_core::{
    CanonicalIndicator, DataTransform, DomainError, DomainResult, IndicatorBinding, Period, Unit,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{to_minor_units, IngestionPipeline, RawObservation};

/// El orden de los campos es significativo: `checksum` se calcula sobre esta
/// serialización y debe coincidir con la del script `tools/fetch_indicators.py`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotObservation {
    pub description: String,
    pub indicator: String,
    pub period: String,
    pub source: String,
    pub unit: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMeta {
    pub id: String,
    pub license: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnavailableSeries {
    pub indicator: String,
    pub reason: String,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub checksum: String,
    pub country: String,
    pub retrieved_at: String,
    pub schema_version: String,
    pub series: Vec<SnapshotObservation>,
    pub sources: Vec<SourceMeta>,
    #[serde(default)]
    pub unavailable: Vec<UnavailableSeries>,
    pub year: i32,
}

impl Snapshot {
    /// Recalcula el SHA-256 canónico y lo compara con el declarado.
    pub fn verify(&self) -> DomainResult<()> {
        let canonical = serde_json::to_vec(&self.series)
            .map_err(|error| DomainError::validation("snapshot.series", error.to_string()))?;
        let expected = hex::encode(Sha256::digest(canonical));
        if expected != self.checksum {
            return Err(DomainError::validation(
                "snapshot.checksum",
                format!("expected {}, computed {expected}", self.checksum),
            ));
        }
        Ok(())
    }

    pub fn observation(&self, source: &str, indicator: &str) -> DomainResult<&SnapshotObservation> {
        self.series
            .iter()
            .filter(|item| item.source == source && item.indicator == indicator)
            .max_by(|left, right| left.period.cmp(&right.period))
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "snapshot observation {source}:{indicator} for {}",
                    self.country
                ))
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationRule {
    pub description: String,
    pub indicator: String,
    /// Solo las magnitudes monetarias se convierten a unidades menores.
    #[serde(default)]
    pub monetary: bool,
    #[serde(default)]
    pub percent_to_rate: bool,
    pub source: String,
    #[serde(default)]
    pub to_quarterly: bool,
    pub unit_scale: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryIngest {
    /// Reglas canónicas adoptadas por `IngestionPipeline`.
    pub bindings: Vec<IndicatorBinding>,
    /// Serie de anclaje para la calibración residual (ya ejecutada).
    pub calibration: BTreeMap<String, CalibrationRule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestManifest {
    pub countries: BTreeMap<String, CountryIngest>,
    pub schema_version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingResult {
    pub canonical: CanonicalIndicator,
    pub method: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minor_units: Option<i64>,
    pub period: Period,
    pub source: String,
    pub source_indicator: String,
    pub unit: Unit,
    pub value: f64,
    pub vintage: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationValue {
    pub description: String,
    pub method: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minor_units: Option<i64>,
    pub period: String,
    pub source: String,
    pub source_indicator: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub bindings: Vec<BindingResult>,
    pub calibration: BTreeMap<String, CalibrationValue>,
    pub country: String,
    pub retrieved_at: String,
    pub schema_version: String,
    pub snapshot_checksum: String,
    pub sources: Vec<SourceMeta>,
    #[serde(default)]
    pub unavailable: Vec<UnavailableSeries>,
    pub year: i32,
}

/// Normaliza un snapshot ya verificado. No descarga nada: la red queda fuera
/// del motor y del CLI para que una importación sea reproducible offline.
pub fn build_import_report(
    snapshot: &Snapshot,
    manifest: &IngestManifest,
    minor_unit: u8,
) -> DomainResult<ImportReport> {
    snapshot.verify()?;
    let config = manifest
        .countries
        .get(&snapshot.country)
        .ok_or_else(|| DomainError::NotFound(format!("manifest for {}", snapshot.country)))?;

    let pipeline = IngestionPipeline::new(config.bindings.clone())?;
    let mut bindings = Vec::new();
    for binding in &config.bindings {
        let Ok(observation) = snapshot.observation(&binding.source, &binding.source_indicator)
        else {
            // Una serie declarada puede no existir en una fuente concreta
            // (p. ej. deuda de Costa Rica en World Bank). Se conserva en
            // `unavailable` del snapshot; nunca se inventa el valor.
            continue;
        };
        let raw = RawObservation {
            source: observation.source.clone(),
            indicator: observation.indicator.clone(),
            country_iso3: snapshot.country.clone(),
            period: observation.period.clone(),
            value: Some(observation.value),
            unit: Some(observation.unit.clone()),
            obs_status: None,
            vintage: Some(snapshot.retrieved_at.clone()),
        };
        let normalized = pipeline.normalize(binding.canonical, &raw)?;
        let minor_units = matches!(binding.unit, Unit::MajorCurrency | Unit::MinorCurrency)
            .then(|| to_minor_units(normalized.value, minor_unit))
            .transpose()?;
        bindings.push(BindingResult {
            canonical: normalized.canonical,
            method: normalized.method,
            minor_units,
            period: normalized.period,
            source: normalized.source,
            source_indicator: normalized.source_indicator,
            unit: normalized.unit,
            value: normalized.value,
            vintage: normalized.vintage,
        });
    }

    let mut calibration = BTreeMap::new();
    for (name, rule) in &config.calibration {
        let observation = snapshot.observation(&rule.source, &rule.indicator)?;
        let mut value = observation.value * rule.unit_scale;
        let mut method = vec![format!("unit_scale:{}", rule.unit_scale)];
        if rule.percent_to_rate {
            value /= 100.0;
            method.push("percent_to_rate".to_string());
        }
        if rule.to_quarterly {
            if observation.period.contains("-Q") {
                method.push("quarterly_source".to_string());
            } else {
                value /= 4.0;
                method.push("annual_to_quarterly:flow".to_string());
            }
        }
        if !value.is_finite() {
            return Err(DomainError::overflow(format!("calibration.{name}")));
        }
        let minor_units = if rule.monetary {
            Some(to_minor_units(value, minor_unit)?)
        } else {
            None
        };
        calibration.insert(
            name.clone(),
            CalibrationValue {
                description: rule.description.clone(),
                method,
                minor_units,
                period: observation.period.clone(),
                source: rule.source.clone(),
                source_indicator: rule.indicator.clone(),
                value,
            },
        );
    }

    Ok(ImportReport {
        bindings,
        calibration,
        country: snapshot.country.clone(),
        retrieved_at: snapshot.retrieved_at.clone(),
        schema_version: snapshot.schema_version.clone(),
        snapshot_checksum: snapshot.checksum.clone(),
        sources: snapshot.sources.clone(),
        unavailable: snapshot.unavailable.clone(),
        year: snapshot.year,
    })
}

/// Transformaciones admitidas por el manifiesto. Se reexporta para que los
/// tests comprueben que el contrato JSON no acepta transformaciones inventadas.
pub fn supported_transform_names() -> &'static [&'static str] {
    &[
        "identity",
        "percentToRate",
        "multiplyBy",
        "divideBy",
        "deflate",
        "annualToQuarterly",
    ]
}

#[allow(dead_code)]
fn assert_transform_contract() -> DataTransform {
    DataTransform::Identity
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> Snapshot {
        Snapshot {
            checksum: String::new(),
            country: "ESP".into(),
            retrieved_at: "2026-11-27T00:00:00+00:00".into(),
            schema_version: "1.0.0".into(),
            series: vec![SnapshotObservation {
                description: "PIB nominal España".into(),
                indicator: "NY.GDP.MKTP.CN".into(),
                period: "2024".into(),
                source: "worldbank".into(),
                unit: "major currency units".into(),
                value: 1_594_330_000_000.0,
            }],
            sources: vec![],
            unavailable: vec![],
            year: 2024,
        }
    }

    #[test]
    fn checksum_is_stable_and_rejects_tampering() {
        let mut snapshot = sample_snapshot();
        let canonical = serde_json::to_vec(&snapshot.series).unwrap();
        snapshot.checksum = hex::encode(Sha256::digest(canonical));
        snapshot.verify().expect("valid snapshot");
        snapshot.series[0].value += 1.0;
        assert!(snapshot.verify().is_err());
    }
}
