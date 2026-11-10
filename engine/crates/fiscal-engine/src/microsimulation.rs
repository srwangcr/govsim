use std::collections::BTreeMap;

use policy_core::{
    CountryProfile, DomainResult, EmploymentStatus, HouseholdCohort, MacroState, Money,
    PolicyPackage, RoundingMode, TaxContext,
};

use crate::money_ops::{divide_money, sum_money, weighted_money};
use crate::simulation::{CohortFiscalPosition, ExpenditureBreakdown, RevenueBreakdown};

#[derive(Clone, Debug, PartialEq)]
pub struct PeriodFiscalResult {
    pub revenue: RevenueBreakdown,
    pub expenditure: ExpenditureBreakdown,
    pub total_revenue: Money,
    pub total_expenditure: Money,
    pub disposable_income: Money,
    pub household_consumption: Money,
    pub gini: f64,
    pub positions: Vec<CohortFiscalPosition>,
}

/// Ejecuta la microsimulación de un trimestre. Es una función pura:
/// mismas entradas => mismos outputs, sin reloj, sin red y sin estado global.
pub fn run_period(
    country: &CountryProfile,
    policy: &PolicyPackage,
    state: &MacroState,
    residual_revenue: Money,
    residual_expenditure: Money,
) -> DomainResult<PeriodFiscalResult> {
    let mut personal_income_tax = Money::ZERO;
    let mut capital_income_tax = Money::ZERO;
    let mut employee_contributions = Money::ZERO;
    let mut employer_contributions = Money::ZERO;
    let mut consumption_tax = Money::ZERO;
    let mut transfers = Money::ZERO;
    let mut disposable_income = Money::ZERO;
    let mut household_consumption = Money::ZERO;

    let mut positions = Vec::with_capacity(state.distribution.len());
    let mut gini_input = Vec::with_capacity(state.distribution.len());

    for cohort in &state.distribution {
        let position = simulate_cohort(country, policy, state, cohort)?;

        capital_income_tax =
            capital_income_tax.checked_add(weighted_money(position.capital_tax, cohort.weight)?)?;
        employee_contributions = employee_contributions.checked_add(weighted_money(
            position.employee_contributions,
            cohort.weight,
        )?)?;
        employer_contributions = employer_contributions.checked_add(weighted_money(
            position.employer_contributions,
            cohort.weight,
        )?)?;
        consumption_tax = consumption_tax
            .checked_add(weighted_money(position.consumption_tax, cohort.weight)?)?;
        transfers = transfers.checked_add(weighted_money(position.transfers, cohort.weight)?)?;
        disposable_income = disposable_income
            .checked_add(weighted_money(position.disposable_income, cohort.weight)?)?;

        let cohort_consumption = sum_money(cohort.consumption.values().copied())?;
        household_consumption = household_consumption
            .checked_add(weighted_money(cohort_consumption, cohort.weight)?)?;

        // El desglose de renta del trabajo se obtiene por diferencia para no
        // duplicar la lógica de cálculo.
        let labor_tax = position
            .direct_tax
            .checked_sub(position.capital_tax)?
            .max_zero();
        personal_income_tax =
            personal_income_tax.checked_add(weighted_money(labor_tax, cohort.weight)?)?;

        gini_input.push((position.disposable_income, cohort.weight));
        positions.push(CohortFiscalPosition {
            cohort_id: position.cohort_id,
            weight: cohort.weight,
            gross_income: position.gross_income,
            disposable_income: position.disposable_income,
            direct_tax: position.direct_tax,
            employee_contributions: position.employee_contributions,
            employer_contributions: position.employer_contributions,
            transfers: position.transfers,
            consumption_tax: position.consumption_tax,
            effective_tax_rate: position.effective_tax_rate,
        });
    }

    let public_spending = divide_money(
        sum_money(policy.spending.iter().map(|line| line.annual_amount))?,
        4,
    )?;

    let revenue = RevenueBreakdown {
        personal_income_tax,
        capital_income_tax,
        employee_social_contributions: employee_contributions,
        employer_social_contributions: employer_contributions,
        consumption_tax,
        other: residual_revenue,
    };
    let expenditure = ExpenditureBreakdown {
        transfers,
        public_spending,
        other: residual_expenditure,
    };

    Ok(PeriodFiscalResult {
        total_revenue: revenue.total(),
        total_expenditure: expenditure.total(),
        revenue,
        expenditure,
        disposable_income,
        household_consumption,
        gini: weighted_gini(&gini_input),
        positions,
    })
}

#[derive(Clone, Debug)]
struct CohortTaxPosition {
    cohort_id: String,
    gross_income: Money,
    disposable_income: Money,
    direct_tax: Money,
    capital_tax: Money,
    employee_contributions: Money,
    employer_contributions: Money,
    transfers: Money,
    consumption_tax: Money,
    effective_tax_rate: f64,
}

fn simulate_cohort(
    country: &CountryProfile,
    policy: &PolicyPackage,
    state: &MacroState,
    cohort: &HouseholdCohort,
) -> DomainResult<CohortTaxPosition> {
    let anchors = &country.fiscal_anchors;
    let mut ctx = TaxContext {
        incomes: BTreeMap::new(),
        consumption: cohort.consumption.clone(),
        variables: BTreeMap::new(),
        dependents: cohort.dependents.round().clamp(0.0, 20.0) as u32,
        household_size: cohort.members.round().clamp(1.0, 30.0) as u32,
        income_periods_per_year: 4,
    };

    ctx.incomes
        .insert("grossLaborIncome".into(), cohort.gross_labor_income);
    ctx.incomes
        .insert("capitalIncome".into(), cohort.capital_income);
    ctx.incomes
        .insert("transfersReceived".into(), cohort.transfers_received);
    ctx.incomes
        .insert("previousWage".into(), previous_wage(cohort, state));
    ctx.variables.insert(
        "isUnemployed".into(),
        bool_flag(cohort.employment_status == EmploymentStatus::Unemployed),
    );
    ctx.variables.insert(
        "isEmployed".into(),
        bool_flag(cohort.employment_status == EmploymentStatus::Employed),
    );
    ctx.variables.insert(
        "unemploymentRate".into(),
        state.labor.unemployment_rate.fraction(),
    );
    ctx.variables
        .insert("inflationRate".into(), state.prices.inflation_rate);
    ctx.variables
        .insert("outputGap".into(), state.output.output_gap);
    ctx.variables.insert(
        "minimumWage".into(),
        state.labor.minimum_wage.minor() as f64,
    );
    ctx.variables.insert(
        "averageWage".into(),
        state.labor.average_wage.minor() as f64,
    );

    let contributions = policy
        .tax_system
        .compute_contributions(&anchors.social_contributions_scheme, &ctx)?;

    // Las cotizaciones del empleado reducen la base del impuesto sobre la renta
    // si la configuración lo declara en `base.subtract`.
    ctx.incomes
        .insert("employeeSocialContributions".into(), contributions.employee);
    ctx.incomes
        .insert("employerSocialContributions".into(), contributions.employer);

    let labor_tax = policy
        .tax_system
        .compute(&anchors.personal_income_labor_schedule, &ctx)?;
    let capital_tax = match &anchors.personal_income_capital_schedule {
        Some(schedule) => policy.tax_system.compute(schedule, &ctx)?,
        None => policy_core::TaxComputation {
            schedule_id: "unconfigured".into(),
            gross_base: Money::ZERO,
            taxable_base: Money::ZERO,
            deductions: Vec::new(),
            layers: Vec::new(),
            gross_liability: Money::ZERO,
            credits: Vec::new(),
            net_liability: Money::ZERO,
        },
    };

    let mut program_transfers = Money::ZERO;
    for program in &policy.transfers {
        let result = program.compute(&ctx)?;
        program_transfers = program_transfers.checked_add(result.net_amount)?;
    }
    let unemployment_benefit = compute_unemployment_benefit(policy, cohort, state, &ctx)?;
    let total_transfers = program_transfers.checked_add(unemployment_benefit)?;

    let mut consumption_tax = Money::ZERO;
    for (category, amount) in &cohort.consumption {
        let rate = policy
            .tax_system
            .consumption_taxes
            .iter()
            .find(|entry| entry.category == *category)
            .map_or(
                country.fiscal_anchors.consumption_tax_fallback_rate,
                |entry| entry.rate,
            );
        consumption_tax =
            consumption_tax.checked_add(rate.apply(*amount, RoundingMode::Nearest)?)?;
    }

    let market_income = cohort
        .gross_labor_income
        .checked_add(cohort.capital_income)?
        .max_zero();
    let direct_tax = labor_tax
        .net_liability
        .checked_add(capital_tax.net_liability)?;
    let gross_income = market_income.checked_add(total_transfers)?.max_zero();
    let disposable_income = market_income
        .checked_add(total_transfers)?
        .checked_sub(contributions.employee)?
        .checked_sub(direct_tax)?
        .max_zero();

    let effective_tax_rate = if market_income > Money::ZERO {
        let burden = direct_tax
            .checked_add(contributions.employee)?
            .checked_add(consumption_tax)?;
        burden.minor() as f64 / market_income.minor() as f64
    } else {
        0.0
    };

    Ok(CohortTaxPosition {
        cohort_id: cohort.id.clone(),
        gross_income,
        disposable_income,
        direct_tax,
        capital_tax: capital_tax.net_liability,
        employee_contributions: contributions.employee,
        employer_contributions: contributions.employer,
        transfers: total_transfers,
        consumption_tax,
        effective_tax_rate,
    })
}

fn previous_wage(cohort: &HouseholdCohort, state: &MacroState) -> Money {
    if cohort.gross_labor_income > Money::ZERO {
        cohort.gross_labor_income
    } else {
        state.labor.average_wage
    }
}

fn compute_unemployment_benefit(
    policy: &PolicyPackage,
    cohort: &HouseholdCohort,
    state: &MacroState,
    ctx: &TaxContext,
) -> DomainResult<Money> {
    if cohort.employment_status != EmploymentStatus::Unemployed {
        return Ok(Money::ZERO);
    }
    let benefit = &policy.labor.unemployment_benefit;
    if benefit.eligibility.eval(ctx)? == 0.0 {
        return Ok(Money::ZERO);
    }
    let wage = ctx
        .incomes
        .get("previousWage")
        .copied()
        .unwrap_or(state.labor.average_wage);
    let mut amount = benefit
        .replacement_rate
        .apply(wage, RoundingMode::Nearest)?;
    if let Some(min) = benefit.min_amount {
        amount = amount.max(min);
    }
    if let Some(max) = benefit.max_amount {
        amount = amount.min(max);
    }
    Ok(amount.max_zero())
}

fn bool_flag(value: bool) -> f64 {
    if value {
        1.0
    } else {
        0.0
    }
}

/// Gini ponderado por hogares representados.
pub fn weighted_gini(values: &[(Money, f64)]) -> f64 {
    let mut rows = values
        .iter()
        .copied()
        .filter(|(_, weight)| weight.is_finite() && *weight > 0.0)
        .collect::<Vec<_>>();
    if rows.len() < 2 {
        return 0.0;
    }
    rows.sort_by_key(|(income, _)| income.minor());

    let total_weight: f64 = rows.iter().map(|(_, weight)| *weight).sum();
    let total_income: f64 = rows
        .iter()
        .map(|(income, weight)| income.minor() as f64 * *weight)
        .sum();
    if total_weight <= 0.0 || total_income <= 0.0 {
        return 0.0;
    }

    let mut cumulative_weight = 0.0;
    let mut gini = 0.0;
    for (income, weight) in rows {
        let share_weight = weight / total_weight;
        let share_income = income.minor() as f64 * weight / total_income;
        gini += share_income * (2.0 * (cumulative_weight + share_weight / 2.0) - 1.0);
        cumulative_weight += share_weight;
    }
    gini.clamp(0.0, 1.0)
}
