use fiscal_engine::{ScenarioEngine, SimulationRequest};
use policy_core::{CountryProfile, DomainError, PolicyPackage};
use wasm_bindgen::prelude::*;

/// Handle de largo plazo en el Web Worker. Mantiene el país y el escenario
/// parseados para que cada `simulate` no vuelva a deserializar el JSONB.
#[wasm_bindgen]
pub struct WasmSimulator {
    country: CountryProfile,
    scenario: PolicyPackage,
}

#[wasm_bindgen]
impl WasmSimulator {
    #[wasm_bindgen(constructor)]
    pub fn new(country_json: &str, scenario_json: &str) -> Result<WasmSimulator, JsValue> {
        let country = parse_country(country_json)?;
        let scenario = parse_scenario(scenario_json)?;
        ScenarioEngine::new(&country).map_err(to_js_error)?;
        Ok(Self { country, scenario })
    }

    /// Devuelve JSON serializado para no pagar el coste de `serde-wasm-bindgen`
    /// ni exponer tipos Rust al contrato del worker.
    pub fn simulate(&self, request_json: &str) -> Result<String, JsValue> {
        let request: SimulationRequest =
            serde_json::from_str(request_json).map_err(|error| parse_error("request", error))?;
        let engine = ScenarioEngine::new(&self.country).map_err(to_js_error)?;
        let result = engine
            .simulate(&self.scenario, &request)
            .map_err(to_js_error)?;
        serde_json::to_string(&result).map_err(|error| parse_error("result", error))
    }

    pub fn set_scenario(&mut self, scenario_json: &str) -> Result<(), JsValue> {
        let scenario = parse_scenario(scenario_json)?;
        ensure_scenario_anchors(&self.country, &scenario)?;
        self.scenario = scenario;
        Ok(())
    }

    pub fn scenario_id(&self) -> String {
        self.scenario.id.clone()
    }
}

#[wasm_bindgen]
pub fn validate_country(country_json: &str) -> Result<String, JsValue> {
    let country = parse_country(country_json)?;
    Ok(serde_json::json!({
        "ok": true,
        "iso3": country.country.iso3,
        "version": country.version,
        "schemaVersion": country.schema_version,
    })
    .to_string())
}

#[wasm_bindgen]
pub fn validate_policy(policy_json: &str) -> Result<String, JsValue> {
    let policy = parse_scenario(policy_json)?;
    Ok(serde_json::json!({
        "ok": true,
        "id": policy.id,
        "version": policy.version,
        "schemaVersion": policy.schema_version,
    })
    .to_string())
}

fn parse_country(raw: &str) -> Result<CountryProfile, JsValue> {
    let country: CountryProfile =
        serde_json::from_str(raw).map_err(|error| parse_error("country", error))?;
    country.validate().map_err(to_js_error)?;
    Ok(country)
}

fn parse_scenario(raw: &str) -> Result<PolicyPackage, JsValue> {
    let scenario: PolicyPackage =
        serde_json::from_str(raw).map_err(|error| parse_error("scenario", error))?;
    scenario.validate().map_err(to_js_error)?;
    Ok(scenario)
}

fn ensure_scenario_anchors(
    country: &CountryProfile,
    scenario: &PolicyPackage,
) -> Result<(), JsValue> {
    let anchors = &country.fiscal_anchors;
    scenario
        .tax_system
        .schedule(&anchors.personal_income_labor_schedule)
        .map_err(to_js_error)?;
    if let Some(schedule) = &anchors.personal_income_capital_schedule {
        scenario
            .tax_system
            .schedule(schedule)
            .map_err(to_js_error)?;
    }
    if !scenario
        .tax_system
        .contributions
        .iter()
        .any(|scheme| scheme.id == anchors.social_contributions_scheme)
    {
        return Err(to_js_error(DomainError::NotFound(format!(
            "contribution scheme `{}`",
            anchors.social_contributions_scheme
        ))));
    }
    Ok(())
}

fn parse_error(scope: &str, error: serde_json::Error) -> JsValue {
    let payload = serde_json::json!({
        "code": "deserialization_error",
        "scope": scope,
        "message": error.to_string(),
        "line": error.line(),
        "column": error.column(),
    });
    JsValue::from_str(&payload.to_string())
}

fn to_js_error(error: DomainError) -> JsValue {
    let code = match &error {
        DomainError::Validation { .. } => "validation_error",
        DomainError::Overflow(_) => "overflow",
        DomainError::NotFound(_) => "not_found",
        DomainError::InvalidExpression(_) => "invalid_expression",
    };
    let payload = serde_json::json!({
        "code": code,
        "message": error.to_string(),
    });
    JsValue::from_str(&payload.to_string())
}
