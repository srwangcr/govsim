use std::path::PathBuf;

use fiscal_engine::{ScenarioEngine, SimulationRequest};
use policy_core::{CountryProfile, PolicyAxis, PolicyPackage, TransferAmount};

fn seed_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../db/seeds")
        .join(name)
}

fn load_country(name: &str) -> CountryProfile {
    let raw = std::fs::read_to_string(seed_path(name)).expect("read seed");
    let country: CountryProfile = serde_json::from_str(&raw).expect("parse seed");
    country.validate().expect("validate seed");
    country
}

fn reform(country: &CountryProfile) -> PolicyPackage {
    let mut scenario = country.baseline_policy.clone();
    scenario.id = "es-reform-child-benefit".into();
    scenario.version = 2;
    scenario.label = "España · reforma de ayuda por hijo".into();
    scenario.axis = PolicyAxis::CenterLeft;
    scenario.metadata.parent_version = Some(1);
    scenario.metadata.description = "Sube la ayuda por hijo un 50%.".into();

    let child_benefit = scenario
        .transfers
        .iter_mut()
        .find(|transfer| transfer.id == "child_benefit")
        .expect("child benefit");
    child_benefit.amount = TransferAmount::PerDependent {
        amount: policy_core::Money::from_minor(150_000),
        max_dependents: 4,
    };
    scenario
}

#[test]
fn spain_seed_parses_and_simulates_paired_scenario() {
    let country = load_country("spain.es.json");
    let scenario = reform(&country);
    let engine = ScenarioEngine::new(&country).expect("engine");
    let result = engine
        .simulate(
            &scenario,
            &SimulationRequest {
                scenario_id: scenario.id.clone(),
                horizon_quarters: 8,
                seed: 42,
                baseline_override: None,
            },
        )
        .expect("simulation");

    assert_eq!(result.baseline.len(), 8);
    assert_eq!(result.scenario.len(), 8);
    assert!(!result.cohort_impacts.is_empty());
    assert!(result.scenario[0].expenditure > result.baseline[0].expenditure);
    assert!(result
        .cohort_impacts
        .iter()
        .any(|impact| impact.disposable_income_delta > policy_core::Money::ZERO));
    assert!(!result.config_fingerprint.is_empty());

    println!(
        "baseline revenue={} expenditure={} gini={:.4}",
        result.baseline[0].revenue, result.baseline[0].expenditure, result.baseline[0].gini
    );
    println!(
        "scenario revenue={} expenditure={} gini={:.4}",
        result.scenario[0].revenue, result.scenario[0].expenditure, result.scenario[0].gini
    );
}

#[test]
fn costa_rica_seed_parses_and_simulates_without_country_specific_code() {
    let country = load_country("costa-rica.cr.json");
    let mut scenario = country.baseline_policy.clone();
    scenario.id = "cr-reform-family-allowance".into();
    scenario.version = 2;
    scenario.label = "Costa Rica · refuerzo de asignación familiar".into();
    scenario.axis = PolicyAxis::CenterLeft;
    scenario.metadata.parent_version = Some(1);
    let program = scenario
        .transfers
        .iter_mut()
        .find(|transfer| transfer.id == "family_allowance")
        .expect("family allowance");
    program.amount = TransferAmount::PerDependent {
        amount: policy_core::Money::from_minor(4_000_000),
        max_dependents: 4,
    };

    let engine = ScenarioEngine::new(&country).expect("engine");
    let result = engine
        .simulate(
            &scenario,
            &SimulationRequest {
                scenario_id: scenario.id.clone(),
                horizon_quarters: 4,
                seed: 7,
                baseline_override: None,
            },
        )
        .expect("simulation");

    assert_eq!(result.baseline.len(), 4);
    assert!(result.scenario[0].expenditure > result.baseline[0].expenditure);
    assert!(result.scenario[0].debt_to_gdp > 1.0);
}
