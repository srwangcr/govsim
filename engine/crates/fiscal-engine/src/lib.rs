//! Motor de simulación determinista. No conoce países ni figuras fiscales:
//! recibe un `CountryProfile` validado y un `PolicyPackage` versionado.

pub mod microsimulation;
pub mod money_ops;
pub mod projection;
pub mod simulation;

use std::collections::BTreeMap;

use policy_core::{
    fnv1a64, CountryProfile, DomainError, DomainResult, MacroState, Money, PolicyPackage, Validate,
};

pub use microsimulation::{run_period, weighted_gini, PeriodFiscalResult};
pub use projection::advance_state;
pub use simulation::{
    CohortFiscalPosition, CohortImpact, ExpenditureBreakdown, MacroSnapshot, RevenueBreakdown,
    SimulationRequest, SimulationResult,
};

pub struct ScenarioEngine<'a> {
    country: &'a CountryProfile,
}

impl<'a> ScenarioEngine<'a> {
    pub fn new(country: &'a CountryProfile) -> DomainResult<Self> {
        country.validate()?;
        Ok(Self { country })
    }

    pub fn country(&self) -> &CountryProfile {
        self.country
    }

    /// Simula línea base y escenario con el mismo estado inicial, el mismo
    /// período y la misma calibración residual. La comparación es pareada:
    /// cualquier diferencia se atribuye al paquete de política.
    pub fn simulate(
        &self,
        scenario: &PolicyPackage,
        request: &SimulationRequest,
    ) -> DomainResult<SimulationResult> {
        scenario.validate()?;
        request.validate()?;
        ensure_policy_anchors(self.country, scenario)?;

        let mut warnings = Vec::new();
        let baseline_policy = &self.country.baseline_policy;
        let initial_state = request
            .baseline_override
            .clone()
            .unwrap_or_else(|| self.country.baseline.clone());
        initial_state.validate()?;

        if initial_state.distribution.is_empty() {
            warnings
                .push("distribution is empty: revenue and Gini are not microsimulated".to_string());
        }
        warn_missing_consumption_categories(self.country, scenario, &initial_state, &mut warnings);

        // Calibración residual: el microsimulador no cubre todos los tributos
        // ni todo el gasto. Se ancla la línea base a la foto macro publicada.
        let baseline_modeled = run_period(
            self.country,
            baseline_policy,
            &initial_state,
            Money::ZERO,
            Money::ZERO,
        )?;
        let mut residual_revenue = self
            .country
            .baseline
            .public_finance
            .revenue
            .checked_sub(baseline_modeled.total_revenue)?;
        let mut residual_expenditure = self
            .country
            .baseline
            .public_finance
            .expenditure
            .checked_sub(baseline_modeled.total_expenditure)?;

        if residual_revenue < Money::ZERO {
            warnings.push(
                "baseline modeled revenue exceeds published revenue; residual clamped to zero"
                    .to_string(),
            );
            residual_revenue = Money::ZERO;
        }
        if residual_expenditure < Money::ZERO {
            warnings.push(
                "baseline modeled expenditure exceeds published expenditure; residual clamped to zero"
                    .to_string(),
            );
            residual_expenditure = Money::ZERO;
        }

        let mut baseline_state = initial_state.clone();
        let mut scenario_state = initial_state;
        let capacity = usize::from(request.horizon_quarters);
        let mut baseline_series = Vec::with_capacity(capacity);
        let mut scenario_series = Vec::with_capacity(capacity);
        let mut baseline_positions = Vec::new();
        let mut scenario_positions = Vec::new();

        for quarter in 0..request.horizon_quarters {
            let baseline_period = run_period(
                self.country,
                baseline_policy,
                &baseline_state,
                residual_revenue,
                residual_expenditure,
            )?;
            let scenario_period = run_period(
                self.country,
                scenario,
                &scenario_state,
                residual_revenue,
                residual_expenditure,
            )?;

            let baseline_snapshot = build_snapshot(&baseline_state, &baseline_period)?;
            let scenario_snapshot = build_snapshot(&scenario_state, &scenario_period)?;

            if quarter == 0 {
                baseline_positions = baseline_period.positions.clone();
                scenario_positions = scenario_period.positions.clone();
            }

            // Impulso fiscal del trimestre: gasto extra menos ingresos extra.
            // El modelo macro lo absorbe con el multiplicador configurado.
            let expenditure_impulse = scenario_period
                .total_expenditure
                .checked_sub(baseline_period.total_expenditure)?;
            let revenue_impulse = scenario_period
                .total_revenue
                .checked_sub(baseline_period.total_revenue)?;
            let fiscal_impulse = expenditure_impulse.checked_sub(revenue_impulse)?;

            baseline_series.push(baseline_snapshot.clone());
            scenario_series.push(scenario_snapshot.clone());

            baseline_state = advance_state(
                &baseline_state,
                &baseline_snapshot,
                baseline_policy,
                &self.country.structural,
                Money::ZERO,
            )?;
            scenario_state = advance_state(
                &scenario_state,
                &scenario_snapshot,
                scenario,
                &self.country.structural,
                fiscal_impulse,
            )?;
        }

        let cohort_impacts = build_cohort_impacts(&baseline_positions, &scenario_positions)?;

        Ok(SimulationResult {
            scenario_id: request.scenario_id.clone(),
            engine_version: env!("CARGO_PKG_VERSION").to_string(),
            country_version: self.country.version,
            policy_version: scenario.version,
            seed: request.seed,
            config_fingerprint: fingerprint(self.country, scenario)?,
            baseline: baseline_series,
            scenario: scenario_series,
            cohort_impacts,
            warnings,
        })
    }
}

fn build_snapshot(state: &MacroState, fiscal: &PeriodFiscalResult) -> DomainResult<MacroSnapshot> {
    let deficit = fiscal.total_revenue.checked_sub(fiscal.total_expenditure)?;
    let debt = state
        .public_finance
        .debt
        .checked_add(fiscal.total_expenditure)?
        .checked_sub(fiscal.total_revenue)?
        .max_zero();
    // La deuda es un stock y el PIB del snapshot es trimestral: se anualiza
    // el denominador para que el ratio sea comparable con la fuente oficial.
    let annual_gdp = state.output.gdp_nominal.mul_div(4, 1)?;
    let debt_to_gdp = if annual_gdp.minor() > 0 {
        debt.minor() as f64 / annual_gdp.minor() as f64
    } else {
        0.0
    };

    Ok(MacroSnapshot {
        period: state.period,
        gdp_nominal: state.output.gdp_nominal,
        gdp_real: state.output.gdp_real,
        potential_gdp: state.output.potential_gdp,
        output_gap: state.output.output_gap,
        revenue: fiscal.total_revenue,
        expenditure: fiscal.total_expenditure,
        deficit,
        debt,
        debt_to_gdp,
        inflation_rate: state.prices.inflation_rate,
        unemployment_rate: state.labor.unemployment_rate,
        household_consumption: fiscal.household_consumption,
        disposable_income: fiscal.disposable_income,
        gini: fiscal.gini,
        revenue_breakdown: fiscal.revenue.clone(),
        expenditure_breakdown: fiscal.expenditure.clone(),
    })
}

fn build_cohort_impacts(
    baseline: &[CohortFiscalPosition],
    scenario: &[CohortFiscalPosition],
) -> DomainResult<Vec<CohortImpact>> {
    let baseline_by_id: BTreeMap<&str, &CohortFiscalPosition> = baseline
        .iter()
        .map(|position| (position.cohort_id.as_str(), position))
        .collect();

    let mut impacts = Vec::with_capacity(scenario.len());
    for position in scenario {
        let Some(base) = baseline_by_id.get(position.cohort_id.as_str()) else {
            continue;
        };
        impacts.push(CohortImpact {
            cohort_id: position.cohort_id.clone(),
            weight: position.weight,
            baseline: (*base).clone(),
            scenario: position.clone(),
            disposable_income_delta: position
                .disposable_income
                .checked_sub(base.disposable_income)?,
        });
    }
    Ok(impacts)
}

fn fingerprint(country: &CountryProfile, scenario: &PolicyPackage) -> DomainResult<String> {
    let mut bytes = serde_json::to_vec(country)
        .map_err(|error| DomainError::validation("config", error.to_string()))?;
    bytes.extend(
        serde_json::to_vec(scenario)
            .map_err(|error| DomainError::validation("scenario", error.to_string()))?,
    );
    Ok(format!("{:016x}", fnv1a64(&bytes)))
}

fn ensure_policy_anchors(country: &CountryProfile, policy: &PolicyPackage) -> DomainResult<()> {
    let anchors = &country.fiscal_anchors;
    policy
        .tax_system
        .schedule(&anchors.personal_income_labor_schedule)?;
    if let Some(schedule) = &anchors.personal_income_capital_schedule {
        policy.tax_system.schedule(schedule)?;
    }
    if let Some(schedule) = &anchors.corporate_income_schedule {
        policy.tax_system.schedule(schedule)?;
    }
    if !policy
        .tax_system
        .contributions
        .iter()
        .any(|scheme| scheme.id == anchors.social_contributions_scheme)
    {
        return Err(DomainError::NotFound(format!(
            "contribution scheme `{}` in scenario policy",
            anchors.social_contributions_scheme
        )));
    }
    Ok(())
}

fn warn_missing_consumption_categories(
    country: &CountryProfile,
    policy: &PolicyPackage,
    state: &MacroState,
    warnings: &mut Vec<String>,
) {
    if country.fiscal_anchors.consumption_tax_fallback_rate > policy_core::Rate::ZERO {
        return;
    }
    let configured = policy
        .tax_system
        .consumption_taxes
        .iter()
        .map(|entry| entry.category.as_str())
        .collect::<std::collections::BTreeSet<_>>();

    for cohort in &state.distribution {
        for category in cohort.consumption.keys() {
            if !configured.contains(category.as_str()) {
                warnings.push(format!(
                    "consumption category `{category}` has no rate and fallback is zero"
                ));
                return;
            }
        }
    }
}
