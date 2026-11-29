//! Evidencia ejecutable de TRL 6: la simulación arranca de cifras ejecutadas
//! descargadas de fuentes públicas, no de la foto ilustrativa del seed.
//!
//! El snapshot se verifica por SHA-256 antes de usarse. El test comprueba que
//! el residual calibrado reproduce exactamente el ingreso y el gasto publicados
//! en el primer trimestre y que el PIB anclado coincide con el Banco de España.

use std::path::PathBuf;

use data_pipeline::snapshot::{build_import_report, BindingResult, IngestManifest, Snapshot};
use fiscal_engine::{microsimulation::run_period, ScenarioEngine, SimulationRequest};
use policy_core::{
    CanonicalIndicator, CountryProfile, DataProvenance, Money, Period, PolicyAxis, Rate,
    TransferAmount,
};

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../")
        .join(relative)
}

fn read_json<T: serde::de::DeserializeOwned>(relative: &str) -> T {
    let path = repo_path(relative);
    let raw =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("leer {path:?}: {error}"));
    serde_json::from_str(&raw).unwrap_or_else(|error| panic!("parsear {path:?}: {error}"))
}

fn binding(bindings: &[BindingResult], canonical: CanonicalIndicator) -> &BindingResult {
    bindings
        .iter()
        .find(|item| item.canonical == canonical)
        .unwrap_or_else(|| panic!("falta binding canónico {canonical:?}"))
}

fn spain_public_sources() -> (Snapshot, IngestManifest) {
    let snapshot: Snapshot = read_json("data/snapshots/ESP-2024.json");
    let manifest: IngestManifest = read_json("data/ingest/manifest.json");
    snapshot.verify().expect("checksum del snapshot de España");
    (snapshot, manifest)
}

fn calibrated_country() -> CountryProfile {
    let (snapshot, manifest) = spain_public_sources();
    let mut country: CountryProfile = read_json("db/seeds/spain.es.json");
    let report = build_import_report(&snapshot, &manifest, country.country.currency_minor_unit)
        .expect("informe de importación");

    let gdp = report.calibration["gdpNominal"]
        .minor_units
        .expect("PIB monetario");
    let revenue = report.calibration["publicRevenue"]
        .minor_units
        .expect("ingresos monetarios");
    let expenditure = report.calibration["publicExpenditure"]
        .minor_units
        .expect("gastos monetarios");
    let debt_ratio = report.calibration["publicDebtRatio"].value;

    let mut state = country.baseline.clone();
    state.period = Period::new(report.year, 4).expect("período");
    state.output.gdp_nominal = Money::from_minor(gdp);
    state.output.gdp_real = Money::from_minor(gdp);
    state.output.potential_gdp = Money::from_minor(gdp);
    state.public_finance.revenue = Money::from_minor(revenue);
    state.public_finance.expenditure = Money::from_minor(expenditure);
    state.public_finance.deficit = Money::from_minor(revenue)
        .checked_sub(Money::from_minor(expenditure))
        .expect("déficit");
    state.public_finance.debt_to_gdp = debt_ratio;
    // El ratio oficial se refiere al PIB anual; el estado guarda PIB trimestral.
    state.public_finance.debt = Money::from_minor((debt_ratio * gdp as f64 * 4.0).round() as i64);
    state.population.total = binding(&report.bindings, CanonicalIndicator::Population).value as u64;
    state.labor.unemployment_rate =
        Rate::from_fraction(binding(&report.bindings, CanonicalIndicator::UnemploymentRate).value)
            .expect("tasa de desempleo");
    state.prices.cpi_index = binding(&report.bindings, CanonicalIndicator::Cpi).value;
    state.provenance = report
        .sources
        .iter()
        .map(|source| DataProvenance {
            source: source.id.clone(),
            indicator: format!("snapshot:{}:{}", report.country, report.year),
            vintage: report.retrieved_at.clone(),
            retrieved_at: report.retrieved_at.clone(),
            method: format!("sha256:{}", report.snapshot_checksum),
            url: Some(source.license.clone()),
        })
        .collect();
    state.validate().expect("estado recalibrado");

    country.baseline = state;
    country.version += 1;
    country.checksum = Some(report.snapshot_checksum);
    country.validate().expect("perfil recalibrado");
    country
}

fn child_benefit_reform(country: &CountryProfile) -> policy_core::PolicyPackage {
    let mut scenario = country.baseline_policy.clone();
    scenario.id = "es-trl6-child-benefit".into();
    scenario.version = 2;
    scenario.label = "España · reforma anclada a datos ejecutados".into();
    scenario.axis = PolicyAxis::CenterLeft;
    scenario.metadata.parent_version = Some(1);
    let benefit = scenario
        .transfers
        .iter_mut()
        .find(|transfer| transfer.id == "child_benefit")
        .expect("child benefit");
    benefit.amount = TransferAmount::PerDependent {
        amount: Money::from_minor(150_000),
        max_dependents: 4,
    };
    scenario
}

#[test]
fn published_fiscal_flows_are_reproduced_by_residual_calibration() {
    let country = calibrated_country();
    let (snapshot, manifest) = spain_public_sources();
    let report = build_import_report(&snapshot, &manifest, country.country.currency_minor_unit)
        .expect("informe");
    let published_revenue = Money::from_minor(
        report.calibration["publicRevenue"]
            .minor_units
            .expect("ingresos"),
    );
    let published_expenditure = Money::from_minor(
        report.calibration["publicExpenditure"]
            .minor_units
            .expect("gastos"),
    );
    let published_gdp =
        Money::from_minor(report.calibration["gdpNominal"].minor_units.expect("pib"));

    // Modelo puro, sin residual: demuestra que el anclaje no es trivial.
    let modeled = run_period(
        &country,
        &country.baseline_policy,
        &country.baseline,
        Money::ZERO,
        Money::ZERO,
    )
    .expect("modelo sin residual");
    let expected_residual_revenue = published_revenue
        .checked_sub(modeled.total_revenue)
        .expect("residual de ingresos");
    let expected_residual_expenditure = published_expenditure
        .checked_sub(modeled.total_expenditure)
        .expect("residual de gastos");
    assert!(
        expected_residual_revenue > Money::ZERO && expected_residual_expenditure > Money::ZERO,
        "el microsimulador no debe superar las cifras ejecutadas"
    );

    let scenario = child_benefit_reform(&country);
    let result = ScenarioEngine::new(&country)
        .expect("motor")
        .simulate(
            &scenario,
            &SimulationRequest {
                scenario_id: scenario.id.clone(),
                horizon_quarters: 4,
                seed: 42,
                baseline_override: Some(country.baseline.clone()),
            },
        )
        .expect("simulación");

    assert_eq!(result.baseline[0].period, country.baseline.period);
    assert_eq!(result.baseline[0].revenue, published_revenue);
    assert_eq!(result.baseline[0].expenditure, published_expenditure);
    assert_eq!(result.baseline[0].gdp_nominal, published_gdp);
    assert_eq!(
        result.baseline[0].revenue,
        modeled
            .total_revenue
            .checked_add(expected_residual_revenue)
            .expect("suma")
    );
    assert!(!result
        .warnings
        .iter()
        .any(|warning| warning.contains("clamped")));
    assert!(result.scenario[0].expenditure > result.baseline[0].expenditure);
}

#[test]
fn costa_rica_snapshot_declares_missing_debt_instead_of_inventing_it() {
    let snapshot: Snapshot = read_json("data/snapshots/CRI-2024.json");
    let manifest: IngestManifest = read_json("data/ingest/manifest.json");
    snapshot.verify().expect("checksum de Costa Rica");
    assert!(snapshot
        .unavailable
        .iter()
        .any(|item| item.indicator == "GC.DOD.TOTL.GD.ZS"));

    let report = build_import_report(&snapshot, &manifest, 2).expect("informe CRI");
    assert!(!report
        .bindings
        .iter()
        .any(|item| item.source_indicator == "GC.DOD.TOTL.GD.ZS"));
    assert!(report
        .calibration
        .keys()
        .all(|key| key != "publicDebtRatio"));
}
