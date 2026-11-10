import type { MacroSnapshot, Money, SimulationResult } from "@govsim/contracts";
import { formatDeltaMoney, formatMoney, formatPp, formatRate } from "../lib/format.js";

interface KpiStripProps {
  result: SimulationResult | null;
  index: number;
  currency: string;
  minorUnit: number;
}

function deltaClass(value: number, invert = false): string {
  if (value === 0) return "delta flat";
  const positive = invert ? value < 0 : value > 0;
  return positive ? "delta good" : "delta bad";
}

function ratio(deficit: Money, gdp: Money): number {
  return gdp === 0 ? 0 : (deficit / gdp) * 4;
}

export function KpiStrip({ result, index, currency, minorUnit }: KpiStripProps): JSX.Element {
  if (!result) {
    return (
      <div className="kpi-strip" aria-busy="true">
        {Array.from({ length: 6 }, (_, i) => (
          <div className="kpi skeleton" key={i}>
            <span />
            <span />
          </div>
        ))}
      </div>
    );
  }

  const scenario: MacroSnapshot = result.scenario[index] ?? result.scenario[result.scenario.length - 1]!;
  const baseline: MacroSnapshot = result.baseline[index] ?? result.baseline[result.baseline.length - 1]!;

  const gdpDelta = (scenario.gdpNominal - baseline.gdpNominal) / Math.max(1, baseline.gdpNominal);
  const revenueDelta = scenario.revenue - baseline.revenue;
  const expenditureDelta = scenario.expenditure - baseline.expenditure;
  const deficitRatio = ratio(scenario.deficit, scenario.gdpNominal);
  const baselineDeficitRatio = ratio(baseline.deficit, baseline.gdpNominal);
  const debtDelta = scenario.debtToGdp - baseline.debtToGdp;
  const giniDelta = scenario.gini - baseline.gini;

  return (
    <div className="kpi-strip">
      <div className="kpi">
        <span className="kpi-label">PIB nominal trimestral</span>
        <strong>{formatMoney(scenario.gdpNominal, currency, minorUnit, { compact: true })}</strong>
        <span className={deltaClass(gdpDelta)}>
          {gdpDelta >= 0 ? "+" : ""}
          {formatRate(gdpDelta, 2)} vs. línea base
        </span>
      </div>

      <div className="kpi">
        <span className="kpi-label">Ingresos públicos</span>
        <strong>{formatMoney(scenario.revenue, currency, minorUnit, { compact: true })}</strong>
        <span className={deltaClass(revenueDelta)}>
          {formatDeltaMoney(revenueDelta, currency, minorUnit)} vs. línea base
        </span>
      </div>

      <div className="kpi">
        <span className="kpi-label">Gasto público</span>
        <strong>{formatMoney(scenario.expenditure, currency, minorUnit, { compact: true })}</strong>
        <span className={deltaClass(expenditureDelta, true)}>
          {formatDeltaMoney(expenditureDelta, currency, minorUnit)} vs. línea base
        </span>
      </div>

      <div className="kpi">
        <span className="kpi-label">Déficit / PIB anualizado</span>
        <strong>{formatRate(-deficitRatio, 2)}</strong>
        <span className={deltaClass(deficitRatio - baselineDeficitRatio)}>
          {formatPp(deficitRatio - baselineDeficitRatio, 2)} vs. línea base
        </span>
      </div>

      <div className="kpi">
        <span className="kpi-label">Deuda / PIB</span>
        <strong>{formatRate(scenario.debtToGdp, 1)}</strong>
        <span className={deltaClass(debtDelta, true)}>
          {formatPp(debtDelta, 1)} vs. línea base
        </span>
      </div>

      <div className="kpi">
        <span className="kpi-label">Gini · renta disponible</span>
        <strong>{scenario.gini.toFixed(3)}</strong>
        <span className={deltaClass(giniDelta, true)}>
          {giniDelta >= 0 ? "+" : ""}
          {giniDelta.toFixed(3)} vs. línea base
        </span>
      </div>
    </div>
  );
}
