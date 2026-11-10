import { CohortChart, CohortTable } from "./components/CohortPanel.js";
import { ErrorPanel } from "./components/ErrorPanel.js";
import { KpiStrip } from "./components/KpiStrip.js";
import { MacroChart } from "./components/MacroChart.js";
import { PolicyPanel } from "./components/PolicyPanel.js";
import { StatusPill } from "./components/StatusPill.js";
import { formatPp } from "./lib/format.js";
import { useSimulationEngine } from "./engine/useSimulationEngine.js";
import { useSimulationStore } from "./store/simulationStore.js";

export function App(): JSX.Element {
  useSimulationEngine();

  const country = useSimulationStore((state) => state.country);
  const scenario = useSimulationStore((state) => state.scenario);
  const status = useSimulationStore((state) => state.status);
  const result = useSimulationStore((state) => state.result);
  const error = useSimulationStore((state) => state.error);
  const selectedQuarter = useSimulationStore((state) => state.selectedQuarter);
  const selectQuarter = useSimulationStore((state) => state.selectQuarter);

  const { currency, currencyMinorUnit } = country.country;

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            ◮
          </span>
          <div className="brand-copy">
            <strong>GovSim</strong>
            <span>Simulador de escenarios públicos</span>
          </div>
        </div>

        <div className="country-block">
          <span className="country-name">{country.country.name}</span>
          <span className="muted">
            {country.country.iso3} · {currency} · perfil v{country.version}
          </span>
        </div>

        <StatusPill status={status} />
      </header>

      <main className="layout">
        <aside className="sidebar">
          <PolicyPanel />
          <p className="legal">
            Modelo ilustrativo. No reproduce la normativa vigente ni constituye asesoramiento
            fiscal. Los resultados dependen del perfil JSONB cargado y de sus supuestos
            estructurales.
          </p>
        </aside>

        <section className="workspace">
          {status === "error" && error ? <ErrorPanel error={error} /> : null}

          <KpiStrip
            result={result}
            index={selectedQuarter}
            currency={currency}
            minorUnit={currencyMinorUnit}
          />

          {result ? (
            <>
              <MacroChart
                result={result}
                selectedQuarter={selectedQuarter}
                onSelectQuarter={selectQuarter}
                currency={currency}
                minorUnit={currencyMinorUnit}
              />

              <div className="content-grid">
                <CohortChart result={result} country={country} />
                <CohortTable result={result} country={country} />
              </div>

              <section className="card scenario-card">
                <header className="card-head">
                  <div>
                    <span className="eyebrow">Trazabilidad</span>
                    <h2>Escenario activo</h2>
                  </div>
                  <span className="fingerprint">#{result.configFingerprint}</span>
                </header>
                <dl className="scenario-meta">
                  <div>
                    <dt>Paquete</dt>
                    <dd>{scenario.label}</dd>
                  </div>
                  <div>
                    <dt>Versión de política</dt>
                    <dd>{result.policyVersion}</dd>
                  </div>
                  <div>
                    <dt>Versión del país</dt>
                    <dd>{result.countryVersion}</dd>
                  </div>
                  <div>
                    <dt>Motor</dt>
                    <dd>{result.engineVersion}</dd>
                  </div>
                  <div>
                    <dt>Horizonte</dt>
                    <dd>{result.scenario.length} trimestres</dd>
                  </div>
                  <div>
                    <dt>Gini final</dt>
                    <dd>
                      {(result.scenario[result.scenario.length - 1]?.gini ?? 0).toFixed(3)} (
                      {formatPp(
                        (result.scenario[result.scenario.length - 1]?.gini ?? 0) -
                          (result.baseline[result.baseline.length - 1]?.gini ?? 0),
                        3,
                      )}
                      )
                    </dd>
                  </div>
                </dl>

                {result.warnings.length > 0 ? (
                  <div className="warnings">
                    <span className="eyebrow">Advertencias de calibración</span>
                    <ul>
                      {result.warnings.map((warning) => (
                        <li key={warning}>{warning}</li>
                      ))}
                    </ul>
                  </div>
                ) : null}
              </section>
            </>
          ) : (
            <div className="loading-card">
              <span className="loading-ring" aria-hidden="true" />
              <p>
                {status === "error"
                  ? "El motor no pudo arrancar. Revisa el panel de error."
                  : "Compilando el perfil país y ejecutando la línea base…"}
              </p>
            </div>
          )}
        </section>
      </main>
    </div>
  );
}
