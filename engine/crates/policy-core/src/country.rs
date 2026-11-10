use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::{DomainError, DomainResult};
use crate::macro_state::MacroState;
use crate::money::Rate;
use crate::policy::PolicyPackage;
use crate::validate::{require_iso_date, require_non_empty, require_range};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryProfile {
    pub schema_version: String,
    pub country: CountryIdentity,
    pub structural: StructuralParameters,
    /// Política vigente de referencia. El escenario se compara siempre contra
    /// esta línea base, no contra una foto macro opaca.
    pub baseline_policy: PolicyPackage,
    pub fiscal_anchors: FiscalAnchors,
    pub baseline: MacroState,
    #[serde(default)]
    pub data_bindings: Vec<IndicatorBinding>,
    pub version: u64,
    pub effective_from: String,
    #[serde(default)]
    pub checksum: Option<String>,
}

/// Nombres de los artefactos declarativos que el motor debe usar. Evita
/// heurísticas frágiles del tipo "el primer impuesto que parezca IRPF".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalAnchors {
    pub personal_income_labor_schedule: String,
    #[serde(default)]
    pub personal_income_capital_schedule: Option<String>,
    pub social_contributions_scheme: String,
    #[serde(default)]
    pub corporate_income_schedule: Option<String>,
    #[serde(default)]
    pub consumption_tax_fallback_rate: Rate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryIdentity {
    pub iso2: String,
    pub iso3: String,
    pub name: String,
    pub currency: String,
    /// Decimales de la moneda. Todos los `Money` del perfil están en esta unidad.
    pub currency_minor_unit: u8,
    pub locale: String,
    pub timezone: String,
    #[serde(default)]
    pub income_group: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StructuralParameters {
    pub labor_supply_elasticity: f64,
    pub capital_mobility: f64,
    pub marginal_propensity_to_consume: f64,
    pub informality_share: Rate,
    pub tax_evasion_rate: Rate,
    pub nairu: Rate,
    pub inflation_target: Rate,
    pub potential_growth: f64,
    pub fiscal_multiplier: f64,
    #[serde(default)]
    pub custom: BTreeMap<String, f64>,
}

/// Indicador canónico del dominio. Es el único vocabulario que entiende el
/// motor; el pipeline traduce desde World Bank, FMI, OCDE o fuentes nacionales.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanonicalIndicator {
    GdpNominalLocal,
    GdpRealLocal,
    GdpPerCapitaPpp,
    HouseholdConsumption,
    GovernmentConsumption,
    GrossCapitalFormation,
    Exports,
    Imports,
    CurrentAccount,
    Cpi,
    GdpDeflator,
    Population,
    WorkingAgePopulation,
    LaborForce,
    Employment,
    UnemploymentRate,
    LaborForceParticipationRate,
    AverageWage,
    MinimumWage,
    InformalityRate,
    PublicRevenue,
    PublicExpenditure,
    PublicDebt,
    Gini,
    PovertyRate,
    Remittances,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    MinorCurrency,
    MajorCurrency,
    Percent,
    Ratio,
    Count,
    Index,
    PppUsd,
    Months,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Frequency {
    Monthly,
    Quarterly,
    Annual,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DataTransform {
    #[default]
    Identity,
    /// 3.2 -> 0.032.
    PercentToRate,
    MultiplyBy {
        factor: f64,
    },
    DivideBy {
        divisor: f64,
    },
    Deflate {
        base_year: i32,
    },
    /// Convierte una serie anual en trimestral repartiendo el valor.
    AnnualToQuarterly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorBinding {
    pub canonical: CanonicalIndicator,
    pub source: String,
    pub source_indicator: String,
    pub unit: Unit,
    pub frequency: Frequency,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub transform: DataTransform,
    #[serde(default)]
    pub vintage: Option<String>,
}

const fn default_scale() -> f64 {
    1.0
}

impl CountryProfile {
    pub fn validate(&self) -> DomainResult<()> {
        require_non_empty(&self.schema_version, "countryProfile.schemaVersion")?;
        if self.version == 0 {
            return Err(DomainError::validation(
                "countryProfile.version",
                "version must be greater than zero",
            ));
        }
        require_iso_date(&self.effective_from, "countryProfile.effectiveFrom")?;

        self.country.validate()?;
        self.structural.validate()?;
        self.baseline_policy.validate()?;
        self.fiscal_anchors.validate(&self.baseline_policy)?;
        self.baseline.validate()?;

        for (index, binding) in self.data_bindings.iter().enumerate() {
            binding.validate(&format!("countryProfile.dataBindings[{index}]"))?;
        }
        Ok(())
    }
}

impl CountryIdentity {
    pub fn validate(&self) -> DomainResult<()> {
        if self.iso2.len() != 2 || !self.iso2.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(DomainError::validation(
                "countryProfile.country.iso2",
                "expected two uppercase ASCII letters",
            ));
        }
        if self.iso3.len() != 3 || !self.iso3.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(DomainError::validation(
                "countryProfile.country.iso3",
                "expected three uppercase ASCII letters",
            ));
        }
        if self.currency.len() != 3 || !self.currency.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(DomainError::validation(
                "countryProfile.country.currency",
                "expected ISO-4217 currency code",
            ));
        }
        if self.currency_minor_unit > 4 {
            return Err(DomainError::validation(
                "countryProfile.country.currencyMinorUnit",
                "minor unit must be within 0..=4",
            ));
        }
        require_non_empty(&self.name, "countryProfile.country.name")?;
        require_non_empty(&self.locale, "countryProfile.country.locale")?;
        require_non_empty(&self.timezone, "countryProfile.country.timezone")?;
        Ok(())
    }
}

impl FiscalAnchors {
    pub fn validate(&self, policy: &PolicyPackage) -> DomainResult<()> {
        require_non_empty(
            &self.personal_income_labor_schedule,
            "countryProfile.fiscalAnchors.personalIncomeLaborSchedule",
        )?;
        policy
            .tax_system
            .schedule(&self.personal_income_labor_schedule)
            .map_err(|_| {
                DomainError::validation(
                    "countryProfile.fiscalAnchors.personalIncomeLaborSchedule",
                    format!(
                        "schedule `{}` does not exist in baselinePolicy",
                        self.personal_income_labor_schedule
                    ),
                )
            })?;
        require_non_empty(
            &self.social_contributions_scheme,
            "countryProfile.fiscalAnchors.socialContributionsScheme",
        )?;
        if !policy
            .tax_system
            .contributions
            .iter()
            .any(|scheme| scheme.id == self.social_contributions_scheme)
        {
            return Err(DomainError::validation(
                "countryProfile.fiscalAnchors.socialContributionsScheme",
                format!(
                    "contribution scheme `{}` does not exist in baselinePolicy",
                    self.social_contributions_scheme
                ),
            ));
        }
        if let Some(schedule) = &self.personal_income_capital_schedule {
            policy.tax_system.schedule(schedule).map_err(|_| {
                DomainError::validation(
                    "countryProfile.fiscalAnchors.personalIncomeCapitalSchedule",
                    format!("schedule `{schedule}` does not exist in baselinePolicy"),
                )
            })?;
        }
        if let Some(schedule) = &self.corporate_income_schedule {
            policy.tax_system.schedule(schedule).map_err(|_| {
                DomainError::validation(
                    "countryProfile.fiscalAnchors.corporateIncomeSchedule",
                    format!("schedule `{schedule}` does not exist in baselinePolicy"),
                )
            })?;
        }
        Ok(())
    }
}

impl StructuralParameters {
    pub fn validate(&self) -> DomainResult<()> {
        require_range(
            self.labor_supply_elasticity,
            -5.0,
            5.0,
            "countryProfile.structural.laborSupplyElasticity",
        )?;
        require_range(
            self.capital_mobility,
            0.0,
            1.0,
            "countryProfile.structural.capitalMobility",
        )?;
        require_range(
            self.marginal_propensity_to_consume,
            0.0,
            1.0,
            "countryProfile.structural.marginalPropensityToConsume",
        )?;
        require_range(
            self.potential_growth,
            -0.2,
            0.5,
            "countryProfile.structural.potentialGrowth",
        )?;
        require_range(
            self.fiscal_multiplier,
            -5.0,
            5.0,
            "countryProfile.structural.fiscalMultiplier",
        )?;
        Ok(())
    }
}

impl IndicatorBinding {
    pub fn validate(&self, path: &str) -> DomainResult<()> {
        require_non_empty(&self.source, &format!("{path}.source"))?;
        require_non_empty(&self.source_indicator, &format!("{path}.sourceIndicator"))?;
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return Err(DomainError::validation(
                format!("{path}.scale"),
                "scale must be finite and greater than zero",
            ));
        }
        match &self.transform {
            DataTransform::MultiplyBy { factor } if !factor.is_finite() => {
                return Err(DomainError::validation(
                    format!("{path}.transform.factor"),
                    "factor must be finite",
                ));
            }
            DataTransform::DivideBy { divisor } if !divisor.is_finite() || *divisor == 0.0 => {
                return Err(DomainError::validation(
                    format!("{path}.transform.divisor"),
                    "divisor must be finite and non-zero",
                ));
            }
            _ => {}
        }
        Ok(())
    }
}
