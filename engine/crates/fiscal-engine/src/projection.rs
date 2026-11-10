use policy_core::{
    DomainResult, MacroState, Money, PolicyPackage, PriceState, Rate, StructuralParameters,
};

use crate::money_ops::{clamp_fraction, scale_money};
use crate::simulation::MacroSnapshot;

/// Avanza el estado un trimestre con un modelo reducido y determinista.
/// La estrutura es deliberadamente reemplazable: `advance_state` es el único
/// punto que conoce la dinámica macro; un modelo SVAR/DSGE puede sustituirlo
/// sin tocar microsimulación, contratos ni UI.
pub fn advance_state(
    state: &MacroState,
    snapshot: &MacroSnapshot,
    policy: &PolicyPackage,
    structural: &StructuralParameters,
    fiscal_impulse: Money,
) -> DomainResult<MacroState> {
    let period = state.period.next()?;
    let quarterly_growth = structural.potential_growth / 4.0;
    let trend = 1.0 + quarterly_growth;

    let impulse_effect = scale_money(fiscal_impulse, structural.fiscal_multiplier / 4.0)?;
    let gdp_nominal = scale_money(state.output.gdp_nominal, trend)?.checked_add(impulse_effect)?;
    let real_effect = scale_money(
        fiscal_impulse,
        structural.fiscal_multiplier / 4.0 / (1.0 + snapshot.inflation_rate).max(0.1),
    )?;
    let gdp_real = scale_money(state.output.gdp_real, trend)?.checked_add(real_effect)?;
    let potential_gdp = scale_money(state.output.potential_gdp, trend)?;
    let output_gap = if potential_gdp.minor() > 0 {
        (gdp_nominal.minor() - potential_gdp.minor()) as f64 / potential_gdp.minor() as f64
    } else {
        0.0
    };
    let output_gap = clamp_fraction(output_gap, -0.5, 0.5);

    // Curva de Phillips reducida + expectativas adaptativas.
    let inflation_rate = clamp_fraction(
        0.6 * state.prices.inflation_rate
            + 0.4 * (structural.inflation_target.fraction() + 0.5 * output_gap),
        -0.2,
        1.0,
    );
    let cpi_index = (state.prices.cpi_index * (1.0 + inflation_rate / 4.0)).max(0.01);
    let core_inflation = 0.7 * state.prices.core_inflation + 0.3 * inflation_rate;
    let gdp_deflator = state.prices.gdp_deflator * (1.0 + inflation_rate / 4.0);

    let unemployment_fraction =
        clamp_fraction(structural.nairu.fraction() - 0.5 * output_gap, 0.0, 0.5);
    let unemployment_rate = Rate::from_fraction(unemployment_fraction)?;
    let employed = (state.labor.labor_force as f64 * (1.0 - unemployment_fraction)).round() as u64;
    let employed = employed.min(state.labor.labor_force);
    let unemployed = state.labor.labor_force.saturating_sub(employed);

    let minimum_wage = scale_money(state.labor.minimum_wage, trend)?.max(policy.labor.minimum_wage);

    let mut distribution = Vec::with_capacity(state.distribution.len());
    for cohort in &state.distribution {
        let mut next = cohort.clone();
        next.gross_labor_income = scale_money(cohort.gross_labor_income, trend)?;
        next.capital_income = scale_money(cohort.capital_income, trend)?;
        next.transfers_received = scale_money(cohort.transfers_received, trend)?;
        next.consumption = cohort
            .consumption
            .iter()
            .map(|(category, amount)| {
                Ok((
                    category.clone(),
                    scale_money(*amount, 1.0 + inflation_rate / 4.0)?,
                ))
            })
            .collect::<DomainResult<_>>()?;
        distribution.push(next);
    }

    let debt = snapshot.debt;
    let annual_gdp = gdp_nominal.mul_div(4, 1)?;
    let debt_to_gdp = if annual_gdp.minor() > 0 {
        debt.minor() as f64 / annual_gdp.minor() as f64
    } else {
        0.0
    };

    Ok(MacroState {
        period,
        population: state.population.clone(),
        labor: policy_core::LaborState {
            labor_force: state.labor.labor_force,
            employed,
            unemployed,
            inactive: state.labor.inactive,
            unemployment_rate,
            participation_rate: state.labor.participation_rate,
            average_wage: scale_money(state.labor.average_wage, trend)?,
            minimum_wage,
            informal_share: state.labor.informal_share,
        },
        output: policy_core::OutputState {
            gdp_nominal,
            gdp_real,
            potential_gdp,
            output_gap,
            household_consumption: scale_money(state.output.household_consumption, trend)?,
            government_consumption: scale_money(state.output.government_consumption, trend)?,
            investment: scale_money(state.output.investment, trend)?,
            exports: scale_money(state.output.exports, trend)?,
            imports: scale_money(state.output.imports, trend)?,
        },
        prices: PriceState {
            cpi_index,
            inflation_rate,
            core_inflation,
            gdp_deflator,
        },
        public_finance: policy_core::PublicFinanceState {
            revenue: snapshot.revenue,
            expenditure: snapshot.expenditure,
            deficit: snapshot.deficit,
            debt,
            debt_to_gdp,
            revenue_by_source: state.public_finance.revenue_by_source.clone(),
            expenditure_by_function: state.public_finance.expenditure_by_function.clone(),
        },
        external: policy_core::ExternalState {
            current_account: scale_money(state.external.current_account, trend)?,
            trade_balance: scale_money(state.external.trade_balance, trend)?,
            exports: scale_money(state.external.exports, trend)?,
            imports: scale_money(state.external.imports, trend)?,
            exchange_rate_usd: state.external.exchange_rate_usd,
            reserves: scale_money(state.external.reserves, trend)?,
        },
        distribution,
        provenance: state.provenance.clone(),
    })
}
