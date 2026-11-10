use serde::{Deserialize, Serialize};

use policy_core::{DomainError, DomainResult, MacroState, Money, Period, Rate, Validate};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationRequest {
    pub scenario_id: String,
    #[serde(default = "default_horizon")]
    pub horizon_quarters: u16,
    #[serde(default)]
    pub seed: u64,
    /// Permite arrancar desde una foto macro recalibrada (p. ej. último dato
    /// trimestral del Banco Mundial/BCE) sin mutar el perfil país.
    #[serde(default)]
    pub baseline_override: Option<MacroState>,
}

const fn default_horizon() -> u16 {
    20
}

impl Validate for SimulationRequest {
    fn validate(&self) -> DomainResult<()> {
        if self.scenario_id.trim().is_empty() {
            return Err(DomainError::validation(
                "request.scenarioId",
                "scenario id is required",
            ));
        }
        if self.horizon_quarters == 0 || self.horizon_quarters > 80 {
            return Err(DomainError::validation(
                "request.horizonQuarters",
                "horizon must be within 1..=80 quarters",
            ));
        }
        if let Some(baseline) = &self.baseline_override {
            baseline.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationResult {
    pub scenario_id: String,
    pub engine_version: String,
    pub country_version: u64,
    pub policy_version: u32,
    pub seed: u64,
    pub config_fingerprint: String,
    pub baseline: Vec<MacroSnapshot>,
    pub scenario: Vec<MacroSnapshot>,
    pub cohort_impacts: Vec<CohortImpact>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroSnapshot {
    pub period: Period,
    pub gdp_nominal: Money,
    pub gdp_real: Money,
    pub potential_gdp: Money,
    pub output_gap: f64,
    pub revenue: Money,
    pub expenditure: Money,
    /// Positivo = superávit; negativo = déficit.
    pub deficit: Money,
    /// Deuda al cierre del trimestre.
    pub debt: Money,
    pub debt_to_gdp: f64,
    pub inflation_rate: f64,
    pub unemployment_rate: Rate,
    pub household_consumption: Money,
    pub disposable_income: Money,
    pub gini: f64,
    pub revenue_breakdown: RevenueBreakdown,
    pub expenditure_breakdown: ExpenditureBreakdown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevenueBreakdown {
    pub personal_income_tax: Money,
    pub capital_income_tax: Money,
    pub employee_social_contributions: Money,
    pub employer_social_contributions: Money,
    pub consumption_tax: Money,
    /// Recaudación no modelada por el microsimulador (tasas, royalties,
    /// hidrocarburos, etc.) calibrada contra la foto macro de referencia.
    pub other: Money,
}

impl RevenueBreakdown {
    pub fn total(&self) -> Money {
        Money(
            self.personal_income_tax
                .minor()
                .saturating_add(self.capital_income_tax.minor())
                .saturating_add(self.employee_social_contributions.minor())
                .saturating_add(self.employer_social_contributions.minor())
                .saturating_add(self.consumption_tax.minor())
                .saturating_add(self.other.minor()),
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenditureBreakdown {
    pub transfers: Money,
    pub public_spending: Money,
    pub other: Money,
}

impl ExpenditureBreakdown {
    pub fn total(&self) -> Money {
        Money(
            self.transfers
                .minor()
                .saturating_add(self.public_spending.minor())
                .saturating_add(self.other.minor()),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CohortFiscalPosition {
    pub cohort_id: String,
    pub weight: f64,
    pub gross_income: Money,
    pub disposable_income: Money,
    pub direct_tax: Money,
    pub employee_contributions: Money,
    pub employer_contributions: Money,
    pub transfers: Money,
    pub consumption_tax: Money,
    /// (impuesto directo + cotizaciones + IVA) / renta bruta de mercado.
    pub effective_tax_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CohortImpact {
    pub cohort_id: String,
    pub weight: f64,
    pub baseline: CohortFiscalPosition,
    pub scenario: CohortFiscalPosition,
    pub disposable_income_delta: Money,
}
