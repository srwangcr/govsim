use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::error::{DomainError, DomainResult};
use crate::expr::Expr;
use crate::money::{Money, Rate, RoundingMode};
use crate::tax::{TaxContext, TaxSystem};
use crate::validate::{require_iso_date, require_non_empty, require_range, Validate};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyPackage {
    pub schema_version: String,
    pub id: String,
    pub version: u32,
    pub label: String,
    pub jurisdiction_id: String,
    pub axis: PolicyAxis,
    pub effective_from: String,
    pub tax_system: TaxSystem,
    pub labor: LaborPolicy,
    #[serde(default)]
    pub transfers: Vec<TransferProgram>,
    #[serde(default)]
    pub spending: Vec<SpendingLine>,
    pub fiscal_rule: FiscalRule,
    #[serde(default)]
    pub behavioral_overrides: BTreeMap<String, f64>,
    pub metadata: PolicyMetadata,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PolicyAxis {
    Left,
    CenterLeft,
    Center,
    CenterRight,
    Right,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaborPolicy {
    pub minimum_wage: Money,
    pub working_hours_per_week: f64,
    pub retirement_age: u8,
    pub collective_bargaining_coverage: Rate,
    pub payroll_tax_reduction: Rate,
    #[serde(default)]
    pub hiring_subsidy: Option<HiringSubsidy>,
    pub unemployment_benefit: UnemploymentBenefit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiringSubsidy {
    pub amount_per_worker: Money,
    pub duration_months: u8,
    pub target_group: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnemploymentBenefit {
    pub replacement_rate: Rate,
    pub duration_months: u8,
    pub eligibility: Expr,
    #[serde(default)]
    pub min_amount: Option<Money>,
    #[serde(default)]
    pub max_amount: Option<Money>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgram {
    pub id: String,
    pub label: String,
    pub eligibility: Expr,
    pub amount: TransferAmount,
    #[serde(default)]
    pub phase_out: Option<PhaseOut>,
    #[serde(default)]
    pub budget_cap: Option<Money>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TransferAmount {
    Fixed {
        amount: Money,
    },
    PerDependent {
        amount: Money,
        #[serde(default = "default_max_dependents")]
        max_dependents: u32,
    },
    Expr {
        expr: Expr,
        #[serde(default)]
        cap: Option<Money>,
    },
}

const fn default_max_dependents() -> u32 {
    10
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseOut {
    pub income_source: String,
    pub threshold: Money,
    pub rate: Rate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpendingLine {
    pub id: String,
    pub category: String,
    pub annual_amount: Money,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalRule {
    #[serde(default)]
    pub deficit_cap: Option<Rate>,
    /// Objetivo de deuda/PIB como fracción. Puede superar 1.0 (p. ej. 1.4).
    #[serde(default)]
    pub debt_target: Option<f64>,
    #[serde(default)]
    pub expenditure_growth_cap: Option<Rate>,
    #[serde(default)]
    pub stabilization_fund: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyMetadata {
    pub created_at: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub parent_version: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferComputation {
    pub program_id: String,
    pub eligible: bool,
    pub gross_amount: Money,
    pub phase_out_reduction: Money,
    pub net_amount: Money,
}

impl PolicyPackage {
    pub fn validate(&self) -> DomainResult<()> {
        require_non_empty(&self.schema_version, "policy.schemaVersion")?;
        require_non_empty(&self.id, "policy.id")?;
        require_non_empty(&self.label, "policy.label")?;
        require_non_empty(&self.jurisdiction_id, "policy.jurisdictionId")?;
        if self.version == 0 {
            return Err(DomainError::validation(
                "policy.version",
                "version must be greater than zero",
            ));
        }
        require_iso_date(&self.effective_from, "policy.effectiveFrom")?;
        require_iso_date(&self.metadata.created_at, "policy.metadata.createdAt")?;

        self.tax_system.validate()?;
        self.labor.validate()?;
        if let Some(target) = self.fiscal_rule.debt_target {
            require_range(target, 0.0, 10.0, "policy.fiscalRule.debtTarget")?;
        }

        let mut ids = BTreeSet::new();
        for (index, transfer) in self.transfers.iter().enumerate() {
            if !ids.insert(transfer.id.as_str()) {
                return Err(DomainError::validation(
                    format!("policy.transfers[{index}].id"),
                    format!("duplicate transfer id `{}`", transfer.id),
                ));
            }
            transfer.validate(&format!("policy.transfers[{}]", transfer.id))?;
        }

        for (index, line) in self.spending.iter().enumerate() {
            if !ids.insert(line.id.as_str()) {
                return Err(DomainError::validation(
                    format!("policy.spending[{index}].id"),
                    format!("duplicate spending id `{}`", line.id),
                ));
            }
            require_non_empty(
                &line.category,
                &format!("policy.spending[{index}].category"),
            )?;
            if line.annual_amount.minor() < 0 {
                return Err(DomainError::validation(
                    format!("policy.spending[{index}].annualAmount"),
                    "amount cannot be negative",
                ));
            }
        }

        for (key, value) in &self.behavioral_overrides {
            require_range(
                *value,
                -1_000_000.0,
                1_000_000.0,
                &format!("policy.behavioralOverrides.{key}"),
            )?;
        }

        Ok(())
    }
}

impl LaborPolicy {
    pub fn validate(&self) -> DomainResult<()> {
        if self.minimum_wage.minor() < 0 {
            return Err(DomainError::validation(
                "policy.labor.minimumWage",
                "minimum wage cannot be negative",
            ));
        }
        require_range(
            self.working_hours_per_week,
            1.0,
            100.0,
            "policy.labor.workingHoursPerWeek",
        )?;
        if !(15..=90).contains(&self.retirement_age) {
            return Err(DomainError::validation(
                "policy.labor.retirementAge",
                "retirement age must be within 15..=90",
            ));
        }
        if let Some(subsidy) = &self.hiring_subsidy {
            if subsidy.amount_per_worker.minor() < 0 {
                return Err(DomainError::validation(
                    "policy.labor.hiringSubsidy.amountPerWorker",
                    "amount cannot be negative",
                ));
            }
            require_non_empty(
                &subsidy.target_group,
                "policy.labor.hiringSubsidy.targetGroup",
            )?;
        }
        if self.unemployment_benefit.replacement_rate > Rate::ONE {
            return Err(DomainError::validation(
                "policy.labor.unemploymentBenefit.replacementRate",
                "replacement rate cannot exceed 100%",
            ));
        }
        Ok(())
    }
}

impl TransferProgram {
    pub fn validate(&self, path: &str) -> DomainResult<()> {
        require_non_empty(&self.label, &format!("{path}.label"))?;
        if let Some(cap) = self.budget_cap {
            if cap.minor() < 0 {
                return Err(DomainError::validation(
                    format!("{path}.budgetCap"),
                    "budget cap cannot be negative",
                ));
            }
        }
        if let Some(phase_out) = &self.phase_out {
            require_non_empty(
                &phase_out.income_source,
                &format!("{path}.phaseOut.incomeSource"),
            )?;
        }
        Ok(())
    }

    pub fn compute(&self, ctx: &TaxContext) -> DomainResult<TransferComputation> {
        let eligible = self.eligibility.eval(ctx)? != 0.0;
        if !eligible {
            return Ok(TransferComputation {
                program_id: self.id.clone(),
                eligible: false,
                gross_amount: Money::ZERO,
                phase_out_reduction: Money::ZERO,
                net_amount: Money::ZERO,
            });
        }

        let gross_amount = self.amount.compute(ctx)?;
        let phase_out_reduction = match &self.phase_out {
            Some(phase_out) => {
                let income = ctx
                    .incomes
                    .get(&phase_out.income_source)
                    .copied()
                    .unwrap_or(Money::ZERO);
                let excess = income.checked_sub(phase_out.threshold)?.max_zero();
                phase_out.rate.apply(excess, RoundingMode::Nearest)?
            }
            None => Money::ZERO,
        };

        Ok(TransferComputation {
            program_id: self.id.clone(),
            eligible: true,
            gross_amount,
            phase_out_reduction,
            net_amount: gross_amount.checked_sub(phase_out_reduction)?.max_zero(),
        })
    }
}

impl TransferAmount {
    pub fn compute(&self, ctx: &TaxContext) -> DomainResult<Money> {
        let amount = match self {
            Self::Fixed { amount } => *amount,
            Self::PerDependent {
                amount,
                max_dependents,
            } => {
                let dependents = ctx.dependents.min(*max_dependents);
                let total = i64::from(dependents)
                    .checked_mul(amount.minor())
                    .ok_or_else(|| DomainError::overflow("transfer::per_dependent"))?;
                Money(total)
            }
            Self::Expr { expr, cap } => {
                let value = expr.eval_money(ctx)?;
                cap.map_or(value, |limit| value.min(limit))
            }
        };
        Ok(amount.max_zero())
    }
}
