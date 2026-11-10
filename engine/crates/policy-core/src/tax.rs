use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::error::{DomainError, DomainResult};
use crate::expr::{EvalContext, Expr};
use crate::money::{Money, Rate, RoundingMode};
use crate::validate::Validate;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxSystem {
    pub schedules: Vec<TaxSchedule>,
    pub contributions: Vec<ContributionScheme>,
    #[serde(default)]
    pub consumption_taxes: Vec<ConsumptionTaxRate>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxSchedule {
    pub id: String,
    pub kind: TaxKind,
    pub base: TaxBaseDefinition,
    /// Periodicidad de tramos, deducciones y créditos. Por defecto anual:
    /// una base trimestral se anualiza antes de aplicar la escala y el
    /// resultado se devuelve a la periodicidad del contexto.
    #[serde(default)]
    pub periodicity: Periodicity,
    #[serde(default)]
    pub deductions: Vec<Deduction>,
    pub layers: Vec<TaxLayer>,
    #[serde(default)]
    pub credits: Vec<Credit>,
    #[serde(default)]
    pub rounding: RoundingMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Periodicity {
    #[default]
    Annual,
    Quarterly,
    Monthly,
}

impl Periodicity {
    pub const fn periods_per_year(self) -> u32 {
        match self {
            Self::Annual => 1,
            Self::Quarterly => 4,
            Self::Monthly => 12,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaxKind {
    PersonalIncome,
    CorporateIncome,
    Consumption,
    Property,
    Wealth,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxBaseDefinition {
    /// Nombre de la variable de ingreso sobre la que se aplica el impuesto.
    /// Ej.: `grossLaborIncome`, `capitalIncome`, `corporateProfit`.
    pub source: String,
    /// Variables que reducen la base antes de aplicar deducciones.
    /// Ej.: `employeeSocialContributions`.
    #[serde(default)]
    pub subtract: Vec<String>,
    #[serde(default)]
    pub floor: Money,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxLayer {
    /// Identifica la capa normativa: `central`, `regional:MD`, `municipal`, etc.
    pub id: String,
    /// Las capas se suman. El orden solo se usa para auditoría/render.
    pub priority: u8,
    pub brackets: Vec<Bracket>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bracket {
    /// Límite superior acumulado de la base. `null` en el último tramo.
    pub up_to: Option<Money>,
    pub rate: Rate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deduction {
    pub id: String,
    #[serde(flatten)]
    pub rule: DeductionRule,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DeductionRule {
    Fixed {
        amount: Money,
    },
    Rate {
        rate: Rate,
        #[serde(default)]
        cap: Option<Money>,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credit {
    pub id: String,
    #[serde(flatten)]
    pub rule: CreditRule,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CreditRule {
    Fixed {
        amount: Money,
        #[serde(default)]
        refundable: bool,
    },
    RateOfLiability {
        rate: Rate,
        #[serde(default)]
        cap: Option<Money>,
        #[serde(default)]
        refundable: bool,
    },
    PerDependent {
        amount: Money,
        #[serde(default = "default_max_dependents")]
        max_dependents: u32,
        #[serde(default)]
        refundable: bool,
    },
    Expr {
        expr: Expr,
        #[serde(default)]
        cap: Option<Money>,
        #[serde(default)]
        refundable: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionScheme {
    pub id: String,
    pub base_source: String,
    #[serde(default)]
    pub periodicity: Periodicity,
    #[serde(default)]
    pub floor: Option<Money>,
    #[serde(default)]
    pub ceiling: Option<Money>,
    pub components: Vec<ContributionComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionComponent {
    pub id: String,
    pub employee_rate: Rate,
    pub employer_rate: Rate,
    #[serde(default)]
    pub employee_cap: Option<Money>,
    #[serde(default)]
    pub employer_cap: Option<Money>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumptionTaxRate {
    pub category: String,
    pub rate: Rate,
}

#[derive(Clone, Debug)]
pub struct TaxContext {
    pub incomes: BTreeMap<String, Money>,
    pub consumption: BTreeMap<String, Money>,
    pub variables: BTreeMap<String, f64>,
    pub dependents: u32,
    pub household_size: u32,
    /// Número de períodos de renta por año (4 = trimestral).
    pub income_periods_per_year: u32,
}

impl Default for TaxContext {
    fn default() -> Self {
        Self {
            incomes: BTreeMap::new(),
            consumption: BTreeMap::new(),
            variables: BTreeMap::new(),
            dependents: 0,
            household_size: 1,
            income_periods_per_year: 4,
        }
    }
}

impl TaxContext {
    pub fn with_income(mut self, name: impl Into<String>, amount: Money) -> Self {
        self.incomes.insert(name.into(), amount);
        self
    }

    pub fn with_consumption(mut self, category: impl Into<String>, amount: Money) -> Self {
        self.consumption.insert(category.into(), amount);
        self
    }

    pub fn with_variable(mut self, name: impl Into<String>, value: f64) -> Self {
        self.variables.insert(name.into(), value);
        self
    }
}

impl EvalContext for TaxContext {
    fn resolve(&self, name: &str) -> Option<f64> {
        match name {
            "dependents" => return Some(f64::from(self.dependents)),
            "householdSize" => return Some(f64::from(self.household_size)),
            _ => {}
        }
        self.variables
            .get(name)
            .copied()
            .or_else(|| self.incomes.get(name).map(|m| m.minor() as f64))
            .or_else(|| self.consumption.get(name).map(|m| m.minor() as f64))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxComputation {
    pub schedule_id: String,
    pub gross_base: Money,
    pub taxable_base: Money,
    pub deductions: Vec<DeductionAmount>,
    pub layers: Vec<LayerAmount>,
    pub gross_liability: Money,
    pub credits: Vec<CreditAmount>,
    pub net_liability: Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeductionAmount {
    pub id: String,
    pub amount: Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerAmount {
    pub layer_id: String,
    pub taxable_base: Money,
    pub tax: Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditAmount {
    pub id: String,
    pub amount: Money,
    pub applied: Money,
    pub refundable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionComputation {
    pub scheme_id: String,
    pub base: Money,
    pub employee: Money,
    pub employer: Money,
    pub components: Vec<ContributionComponentAmount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionComponentAmount {
    pub id: String,
    pub employee: Money,
    pub employer: Money,
}

impl TaxSystem {
    pub fn schedule(&self, id: &str) -> DomainResult<&TaxSchedule> {
        self.schedules
            .iter()
            .find(|schedule| schedule.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("tax schedule `{id}`")))
    }

    pub fn schedule_mut(&mut self, id: &str) -> DomainResult<&mut TaxSchedule> {
        self.schedules
            .iter_mut()
            .find(|schedule| schedule.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("tax schedule `{id}`")))
    }

    pub fn compute(&self, schedule_id: &str, ctx: &TaxContext) -> DomainResult<TaxComputation> {
        self.schedule(schedule_id)?.compute(ctx)
    }

    pub fn compute_contributions(
        &self,
        scheme_id: &str,
        ctx: &TaxContext,
    ) -> DomainResult<ContributionComputation> {
        self.contributions
            .iter()
            .find(|scheme| scheme.id == scheme_id)
            .ok_or_else(|| DomainError::NotFound(format!("contribution scheme `{scheme_id}`")))?
            .compute(ctx)
    }
}

impl TaxSchedule {
    /// Hot path. El `TaxSystem` debe validarse una sola vez al cargar la
    /// configuración; este método no repite validación estructural.
    pub fn compute(&self, ctx: &TaxContext) -> DomainResult<TaxComputation> {
        let income_periods = i64::from(ctx.income_periods_per_year.max(1));
        let schedule_periods = i64::from(self.periodicity.periods_per_year());
        let to_schedule = |amount: Money| amount.mul_div(income_periods, schedule_periods);
        let to_income = |amount: Money| amount.mul_div(schedule_periods, income_periods);

        // La base se expresa en la periodicidad de la escala (p. ej. anual).
        let gross_base = to_schedule(self.base.evaluate_raw(ctx)?)?.max(self.base.floor);

        let mut taxable_base = gross_base;
        let mut deductions = Vec::with_capacity(self.deductions.len());
        for deduction in &self.deductions {
            let amount = deduction.rule.amount(ctx, gross_base)?;
            let applied = amount.min(taxable_base).max_zero();
            taxable_base = taxable_base.saturating_sub_zero(applied);
            deductions.push(DeductionAmount {
                id: deduction.id.clone(),
                amount: applied,
            });
        }

        let mut ordered_layers = self.layers.iter().collect::<Vec<_>>();
        ordered_layers.sort_by_key(|layer| layer.priority);

        let mut layers = Vec::with_capacity(ordered_layers.len());
        let mut gross_liability = Money::ZERO;
        for layer in ordered_layers {
            let tax = layer.compute(taxable_base, self.rounding)?;
            gross_liability = gross_liability.checked_add(tax)?;
            layers.push(LayerAmount {
                layer_id: layer.id.clone(),
                taxable_base,
                tax,
            });
        }

        let mut credits = Vec::with_capacity(self.credits.len());
        let mut non_refundable_applied = Money::ZERO;
        let mut refundable_applied = Money::ZERO;

        for credit in &self.credits {
            let amount = credit
                .rule
                .amount(ctx, gross_base, gross_liability, self.rounding)?;
            let (applied, refundable) = if credit.rule.refundable() {
                refundable_applied = refundable_applied.checked_add(amount)?;
                (amount, true)
            } else {
                let remaining = gross_liability
                    .checked_sub(non_refundable_applied)?
                    .max_zero();
                let applied = amount.min(remaining);
                non_refundable_applied = non_refundable_applied.checked_add(applied)?;
                (applied, false)
            };
            credits.push(CreditAmount {
                id: credit.id.clone(),
                amount,
                applied,
                refundable,
            });
        }

        let total_credits = non_refundable_applied.checked_add(refundable_applied)?;
        let net_liability = gross_liability.checked_sub(total_credits)?;

        // Se devuelve todo en la periodicidad del contexto (p. ej. trimestral)
        // para que los agregados macro no mezclen unidades temporales.
        Ok(TaxComputation {
            schedule_id: self.id.clone(),
            gross_base: to_income(gross_base)?,
            taxable_base: to_income(taxable_base)?,
            deductions: deductions
                .into_iter()
                .map(|item| {
                    Ok(DeductionAmount {
                        id: item.id,
                        amount: to_income(item.amount)?,
                    })
                })
                .collect::<DomainResult<_>>()?,
            layers: layers
                .into_iter()
                .map(|item| {
                    Ok(LayerAmount {
                        layer_id: item.layer_id,
                        taxable_base: to_income(item.taxable_base)?,
                        tax: to_income(item.tax)?,
                    })
                })
                .collect::<DomainResult<_>>()?,
            gross_liability: to_income(gross_liability)?,
            credits: credits
                .into_iter()
                .map(|item| {
                    Ok(CreditAmount {
                        id: item.id,
                        amount: to_income(item.amount)?,
                        applied: to_income(item.applied)?,
                        refundable: item.refundable,
                    })
                })
                .collect::<DomainResult<_>>()?,
            net_liability: to_income(net_liability)?,
        })
    }
}

impl TaxBaseDefinition {
    /// Base en la periodicidad del contexto, sin aplicar el suelo (que está
    /// expresado en la periodicidad de la escala fiscal).
    pub fn evaluate_raw(&self, ctx: &TaxContext) -> DomainResult<Money> {
        let source = ctx
            .incomes
            .get(&self.source)
            .copied()
            .unwrap_or(Money::ZERO);
        let mut base = source;
        for name in &self.subtract {
            let amount = ctx.incomes.get(name).copied().unwrap_or(Money::ZERO);
            base = base.checked_sub(amount)?;
        }
        Ok(base)
    }

    pub fn evaluate(&self, ctx: &TaxContext) -> DomainResult<Money> {
        Ok(self.evaluate_raw(ctx)?.max(self.floor))
    }
}

impl DeductionRule {
    pub fn amount(&self, ctx: &TaxContext, base: Money) -> DomainResult<Money> {
        let amount = match self {
            Self::Fixed { amount } => *amount,
            Self::Rate { rate, cap } => {
                let value = rate.apply(base, RoundingMode::Nearest)?;
                cap.map_or(value, |limit| value.min(limit))
            }
            Self::PerDependent {
                amount,
                max_dependents,
            } => {
                let dependents = ctx.dependents.min(*max_dependents);
                let total = i64::from(dependents)
                    .checked_mul(amount.minor())
                    .ok_or_else(|| DomainError::overflow("deduction::per_dependent"))?;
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

impl CreditRule {
    pub fn refundable(&self) -> bool {
        match self {
            Self::Fixed { refundable, .. }
            | Self::RateOfLiability { refundable, .. }
            | Self::PerDependent { refundable, .. }
            | Self::Expr { refundable, .. } => *refundable,
        }
    }

    pub fn amount(
        &self,
        ctx: &TaxContext,
        base: Money,
        gross_liability: Money,
        rounding: RoundingMode,
    ) -> DomainResult<Money> {
        let amount = match self {
            Self::Fixed { amount, .. } => *amount,
            Self::RateOfLiability { rate, cap, .. } => {
                let value = rate.apply(gross_liability, rounding)?;
                cap.map_or(value, |limit| value.min(limit))
            }
            Self::PerDependent {
                amount,
                max_dependents,
                ..
            } => {
                let dependents = ctx.dependents.min(*max_dependents);
                let total = i64::from(dependents)
                    .checked_mul(amount.minor())
                    .ok_or_else(|| DomainError::overflow("credit::per_dependent"))?;
                Money(total)
            }
            Self::Expr { expr, cap, .. } => {
                let _ = base;
                let value = expr.eval_money(ctx)?;
                cap.map_or(value, |limit| value.min(limit))
            }
        };
        Ok(amount.max_zero())
    }
}

impl TaxLayer {
    pub fn compute(&self, base: Money, rounding: RoundingMode) -> DomainResult<Money> {
        progressive_tax(base, &self.brackets, rounding)
    }
}

pub fn progressive_tax(
    base: Money,
    brackets: &[Bracket],
    rounding: RoundingMode,
) -> DomainResult<Money> {
    if base <= Money::ZERO {
        return Ok(Money::ZERO);
    }
    if brackets.is_empty() {
        return Err(DomainError::validation(
            "brackets",
            "at least one bracket is required",
        ));
    }

    let mut total = Money::ZERO;
    let mut lower = Money::ZERO;

    for (index, bracket) in brackets.iter().enumerate() {
        let upper = bracket.up_to.unwrap_or(base);
        if upper <= lower {
            return Err(DomainError::validation(
                format!("brackets[{index}]"),
                "upper bound must be greater than the previous bound",
            ));
        }
        let taxable = base.min(upper).checked_sub(lower)?.max_zero();
        if taxable > Money::ZERO {
            total = total.checked_add(bracket.rate.apply(taxable, rounding)?)?;
        }
        if base <= upper {
            break;
        }
        lower = upper;
    }

    Ok(total)
}

impl ContributionScheme {
    pub fn compute(&self, ctx: &TaxContext) -> DomainResult<ContributionComputation> {
        let income_periods = i64::from(ctx.income_periods_per_year.max(1));
        let schedule_periods = i64::from(self.periodicity.periods_per_year());
        let to_schedule = |amount: Money| amount.mul_div(income_periods, schedule_periods);
        let to_income = |amount: Money| amount.mul_div(schedule_periods, income_periods);

        let raw_base = ctx
            .incomes
            .get(&self.base_source)
            .copied()
            .unwrap_or(Money::ZERO);
        let mut base = to_schedule(raw_base)?;
        if let Some(floor) = self.floor {
            base = base.max(floor);
        }
        if let Some(ceiling) = self.ceiling {
            base = base.min(ceiling);
        }
        base = base.max_zero();

        let mut employee = Money::ZERO;
        let mut employer = Money::ZERO;
        let mut components = Vec::with_capacity(self.components.len());

        for component in &self.components {
            let employee_amount = component.employee_rate.apply(base, RoundingMode::Nearest)?;
            let employee_amount = component
                .employee_cap
                .map_or(employee_amount, |cap| employee_amount.min(cap));
            let employer_amount = component.employer_rate.apply(base, RoundingMode::Nearest)?;
            let employer_amount = component
                .employer_cap
                .map_or(employer_amount, |cap| employer_amount.min(cap));

            employee = employee.checked_add(employee_amount)?;
            employer = employer.checked_add(employer_amount)?;
            components.push(ContributionComponentAmount {
                id: component.id.clone(),
                employee: employee_amount,
                employer: employer_amount,
            });
        }

        Ok(ContributionComputation {
            scheme_id: self.id.clone(),
            base: to_income(base)?,
            employee: to_income(employee)?,
            employer: to_income(employer)?,
            components: components
                .into_iter()
                .map(|item| {
                    Ok(ContributionComponentAmount {
                        id: item.id,
                        employee: to_income(item.employee)?,
                        employer: to_income(item.employer)?,
                    })
                })
                .collect::<DomainResult<_>>()?,
        })
    }
}

impl Validate for TaxSystem {
    fn validate(&self) -> DomainResult<()> {
        let mut schedule_ids = BTreeSet::new();
        for (index, schedule) in self.schedules.iter().enumerate() {
            schedule_ids
                .insert(schedule.id.as_str())
                .then_some(())
                .ok_or_else(|| {
                    DomainError::validation(
                        format!("schedules[{index}].id"),
                        format!("duplicate schedule id `{}`", schedule.id),
                    )
                })?;
            schedule.validate()?;
        }

        let mut contribution_ids = BTreeSet::new();
        for (index, scheme) in self.contributions.iter().enumerate() {
            contribution_ids
                .insert(scheme.id.as_str())
                .then_some(())
                .ok_or_else(|| {
                    DomainError::validation(
                        format!("contributions[{index}].id"),
                        format!("duplicate contribution id `{}`", scheme.id),
                    )
                })?;
            scheme.validate()?;
        }
        Ok(())
    }
}

impl Validate for TaxSchedule {
    fn validate(&self) -> DomainResult<()> {
        let path = format!("taxSchedule[{}]", self.id);
        if self.id.trim().is_empty() {
            return Err(DomainError::validation(
                format!("{path}.id"),
                "id is required",
            ));
        }
        if self.base.source.trim().is_empty() {
            return Err(DomainError::validation(
                format!("{path}.base.source"),
                "base source is required",
            ));
        }
        if self.layers.is_empty() {
            return Err(DomainError::validation(
                format!("{path}.layers"),
                "at least one layer is required",
            ));
        }

        let mut layer_ids = BTreeSet::new();
        for (index, layer) in self.layers.iter().enumerate() {
            if !layer_ids.insert(layer.id.as_str()) {
                return Err(DomainError::validation(
                    format!("{path}.layers[{index}].id"),
                    format!("duplicate layer id `{}`", layer.id),
                ));
            }
            validate_brackets(
                &layer.brackets,
                &format!("{path}.layers[{}].brackets", layer.id),
            )?;
        }

        let mut deduction_ids = BTreeSet::new();
        for (index, deduction) in self.deductions.iter().enumerate() {
            if !deduction_ids.insert(deduction.id.as_str()) {
                return Err(DomainError::validation(
                    format!("{path}.deductions[{index}].id"),
                    format!("duplicate deduction id `{}`", deduction.id),
                ));
            }
            deduction
                .rule
                .validate(&format!("{path}.deductions[{}]", deduction.id))?;
        }

        let mut credit_ids = BTreeSet::new();
        for (index, credit) in self.credits.iter().enumerate() {
            if !credit_ids.insert(credit.id.as_str()) {
                return Err(DomainError::validation(
                    format!("{path}.credits[{index}].id"),
                    format!("duplicate credit id `{}`", credit.id),
                ));
            }
            credit
                .rule
                .validate(&format!("{path}.credits[{}]", credit.id))?;
        }
        Ok(())
    }
}

impl DeductionRule {
    fn validate(&self, path: &str) -> DomainResult<()> {
        match self {
            Self::Fixed { amount } | Self::PerDependent { amount, .. } => {
                if amount.minor() < 0 {
                    return Err(DomainError::validation(path, "amount cannot be negative"));
                }
            }
            Self::Rate { .. } | Self::Expr { .. } => {}
        }
        Ok(())
    }
}

impl CreditRule {
    fn validate(&self, path: &str) -> DomainResult<()> {
        match self {
            Self::Fixed { amount, .. } | Self::PerDependent { amount, .. } => {
                if amount.minor() < 0 {
                    return Err(DomainError::validation(path, "amount cannot be negative"));
                }
            }
            Self::RateOfLiability { .. } | Self::Expr { .. } => {}
        }
        Ok(())
    }
}

impl Validate for ContributionScheme {
    fn validate(&self) -> DomainResult<()> {
        let path = format!("contributionScheme[{}]", self.id);
        if self.id.trim().is_empty() {
            return Err(DomainError::validation(
                format!("{path}.id"),
                "id is required",
            ));
        }
        if self.base_source.trim().is_empty() {
            return Err(DomainError::validation(
                format!("{path}.baseSource"),
                "base source is required",
            ));
        }
        if self.components.is_empty() {
            return Err(DomainError::validation(
                format!("{path}.components"),
                "at least one component is required",
            ));
        }
        if let (Some(floor), Some(ceiling)) = (self.floor, self.ceiling) {
            if floor > ceiling {
                return Err(DomainError::validation(path, "floor cannot exceed ceiling"));
            }
        }
        let mut ids = BTreeSet::new();
        for (index, component) in self.components.iter().enumerate() {
            if !ids.insert(component.id.as_str()) {
                return Err(DomainError::validation(
                    format!("{path}.components[{index}].id"),
                    format!("duplicate component id `{}`", component.id),
                ));
            }
        }
        Ok(())
    }
}

pub fn validate_brackets(brackets: &[Bracket], path: &str) -> DomainResult<()> {
    if brackets.is_empty() {
        return Err(DomainError::validation(
            path,
            "at least one bracket is required",
        ));
    }
    let last = brackets.len() - 1;
    if brackets[last].up_to.is_some() {
        return Err(DomainError::validation(
            format!("{path}[{last}].upTo"),
            "the last bracket must be open-ended (`upTo: null`)",
        ));
    }

    let mut previous = 0_i64;
    for (index, bracket) in brackets.iter().enumerate() {
        if let Some(up_to) = bracket.up_to {
            if up_to.minor() <= previous {
                return Err(DomainError::validation(
                    format!("{path}[{index}].upTo"),
                    "bracket upper bounds must be strictly increasing",
                ));
            }
            previous = up_to.minor();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_bracket_schedule() -> TaxSchedule {
        TaxSchedule {
            id: "personal_income_labor".into(),
            kind: TaxKind::PersonalIncome,
            periodicity: Periodicity::Quarterly,
            base: TaxBaseDefinition {
                source: "grossLaborIncome".into(),
                subtract: vec!["employeeSocialContributions".into()],
                floor: Money::ZERO,
            },
            deductions: vec![Deduction {
                id: "work_expenses".into(),
                rule: DeductionRule::Rate {
                    rate: Rate::from_percent(5.0).unwrap(),
                    cap: Some(Money::from_minor(200_000)),
                },
            }],
            layers: vec![TaxLayer {
                id: "central".into(),
                priority: 0,
                brackets: vec![
                    Bracket {
                        up_to: Some(Money::from_minor(1_000_000)),
                        rate: Rate::from_percent(10.0).unwrap(),
                    },
                    Bracket {
                        up_to: None,
                        rate: Rate::from_percent(20.0).unwrap(),
                    },
                ],
            }],
            credits: vec![Credit {
                id: "personal".into(),
                rule: CreditRule::Fixed {
                    amount: Money::from_minor(100_000),
                    refundable: false,
                },
            }],
            rounding: RoundingMode::Nearest,
        }
    }

    #[test]
    fn computes_progressive_liability_and_non_refundable_credit() {
        let schedule = two_bracket_schedule();
        schedule.validate().unwrap();

        let ctx = TaxContext::default()
            .with_income("grossLaborIncome", Money::from_minor(2_000_000))
            .with_income("employeeSocialContributions", Money::from_minor(100_000));

        let result = schedule.compute(&ctx).unwrap();
        // Base 1.900.000; deducción 5% = 95.000; base 1.805.000.
        // 10% de 1.000.000 + 20% de 805.000 = 261.000; crédito 100.000 => 161.000.
        assert_eq!(result.taxable_base, Money::from_minor(1_805_000));
        assert_eq!(result.gross_liability, Money::from_minor(261_000));
        assert_eq!(result.net_liability, Money::from_minor(161_000));
    }

    #[test]
    fn rejects_open_ended_bracket_in_the_middle() {
        let brackets = vec![
            Bracket {
                up_to: None,
                rate: Rate::from_percent(10.0).unwrap(),
            },
            Bracket {
                up_to: Some(Money::from_minor(100)),
                rate: Rate::from_percent(20.0).unwrap(),
            },
        ];
        assert!(validate_brackets(&brackets, "test").is_err());
    }
}
