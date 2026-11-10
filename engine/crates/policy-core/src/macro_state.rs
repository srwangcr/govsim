use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::{DomainError, DomainResult};
use crate::money::{Money, Rate};
use crate::validate::{require_non_negative, require_range, Validate};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub year: i32,
    pub quarter: u8,
}

impl Period {
    pub fn new(year: i32, quarter: u8) -> DomainResult<Self> {
        if !(1..=4).contains(&quarter) {
            return Err(DomainError::validation(
                "period.quarter",
                "quarter must be within 1..=4",
            ));
        }
        if !(1900..=2200).contains(&year) {
            return Err(DomainError::validation(
                "period.year",
                "year is out of supported range",
            ));
        }
        Ok(Self { year, quarter })
    }

    pub fn next(self) -> DomainResult<Self> {
        if self.quarter == 4 {
            Self::new(self.year + 1, 1)
        } else {
            Self::new(self.year, self.quarter + 1)
        }
    }
}

/// Estado macroeconómico en un instante. Es una foto inmutable: el motor
/// produce una secuencia de snapshots, nunca muta el estado de entrada.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroState {
    pub period: Period,
    pub population: PopulationState,
    pub labor: LaborState,
    pub output: OutputState,
    pub prices: PriceState,
    pub public_finance: PublicFinanceState,
    pub external: ExternalState,
    #[serde(default)]
    pub distribution: Vec<HouseholdCohort>,
    #[serde(default)]
    pub provenance: Vec<DataProvenance>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PopulationState {
    pub total: u64,
    pub working_age: u64,
    pub households: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaborState {
    pub labor_force: u64,
    pub employed: u64,
    pub unemployed: u64,
    pub inactive: u64,
    pub unemployment_rate: Rate,
    pub participation_rate: Rate,
    pub average_wage: Money,
    pub minimum_wage: Money,
    pub informal_share: Rate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputState {
    pub gdp_nominal: Money,
    pub gdp_real: Money,
    pub potential_gdp: Money,
    /// Fracción del PIB potencial. Puede ser negativa.
    pub output_gap: f64,
    pub household_consumption: Money,
    pub government_consumption: Money,
    pub investment: Money,
    pub exports: Money,
    pub imports: Money,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceState {
    pub cpi_index: f64,
    /// Variación interanual como fracción (0.032 = 3,2 %). Puede ser negativa.
    pub inflation_rate: f64,
    pub core_inflation: f64,
    pub gdp_deflator: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicFinanceState {
    pub revenue: Money,
    pub expenditure: Money,
    /// Positivo = superávit; negativo = déficit.
    pub deficit: Money,
    pub debt: Money,
    /// Deuda / PIB como fracción.
    pub debt_to_gdp: f64,
    #[serde(default)]
    pub revenue_by_source: BTreeMap<String, Money>,
    #[serde(default)]
    pub expenditure_by_function: BTreeMap<String, Money>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalState {
    pub current_account: Money,
    pub trade_balance: Money,
    pub exports: Money,
    pub imports: Money,
    /// Unidades de moneda local por USD.
    pub exchange_rate_usd: f64,
    pub reserves: Money,
}

/// Cohorte representativa, no un hogar individual. Permite microsimulación
/// distributiva con millones de hogares sin materializar cada registro.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdCohort {
    pub id: String,
    /// Hogares representados por esta cohorte.
    pub weight: f64,
    pub members: f64,
    pub dependents: f64,
    pub gross_labor_income: Money,
    pub capital_income: Money,
    pub transfers_received: Money,
    #[serde(default)]
    pub consumption: BTreeMap<String, Money>,
    pub employment_status: EmploymentStatus,
    #[serde(default)]
    pub informal: bool,
    #[serde(default)]
    pub region: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmploymentStatus {
    Employed,
    Unemployed,
    Inactive,
    Retired,
    Student,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectorState {
    pub id: String,
    pub gross_value_added: Money,
    pub employment: u64,
    pub productivity_index: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataProvenance {
    pub source: String,
    pub indicator: String,
    pub vintage: String,
    pub retrieved_at: String,
    pub method: String,
    #[serde(default)]
    pub url: Option<String>,
}

impl MacroState {
    pub fn validate(&self) -> DomainResult<()> {
        self.period
            .validate()
            .map_err(|error| DomainError::validation("macroState.period", error.to_string()))?;

        if self.labor.labor_force != self.labor.employed.saturating_add(self.labor.unemployed) {
            return Err(DomainError::validation(
                "macroState.labor",
                "laborForce must equal employed + unemployed",
            ));
        }
        if self.population.working_age > self.population.total {
            return Err(DomainError::validation(
                "macroState.population.workingAge",
                "workingAge cannot exceed total population",
            ));
        }
        if self.population.households == 0 {
            return Err(DomainError::validation(
                "macroState.population.households",
                "households must be positive",
            ));
        }

        for (index, cohort) in self.distribution.iter().enumerate() {
            if !cohort.weight.is_finite() || cohort.weight <= 0.0 {
                return Err(DomainError::validation(
                    format!("macroState.distribution[{index}].weight"),
                    "weight must be finite and positive",
                ));
            }
            if cohort.members < 0.0 || cohort.dependents < 0.0 {
                return Err(DomainError::validation(
                    format!("macroState.distribution[{index}]"),
                    "members and dependents cannot be negative",
                ));
            }
        }

        require_range(
            self.output.output_gap,
            -1.0,
            1.0,
            "macroState.output.outputGap",
        )?;
        require_range(
            self.prices.inflation_rate,
            -0.5,
            10.0,
            "macroState.prices.inflationRate",
        )?;
        require_range(
            self.prices.core_inflation,
            -0.5,
            10.0,
            "macroState.prices.coreInflation",
        )?;
        require_range(
            self.public_finance.debt_to_gdp,
            0.0,
            10.0,
            "macroState.publicFinance.debtToGdp",
        )?;
        require_non_negative(
            self.public_finance.debt.minor(),
            "macroState.publicFinance.debt",
        )?;
        require_non_negative(
            self.public_finance.revenue.minor(),
            "macroState.publicFinance.revenue",
        )?;
        require_non_negative(
            self.public_finance.expenditure.minor(),
            "macroState.publicFinance.expenditure",
        )?;
        require_range(
            self.external.exchange_rate_usd,
            0.0,
            1_000_000.0,
            "macroState.external.exchangeRateUsd",
        )?;

        Ok(())
    }
}

impl Validate for Period {
    fn validate(&self) -> DomainResult<()> {
        Self::new(self.year, self.quarter).map(|_| ())
    }
}
