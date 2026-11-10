import { useMemo } from "react";
import type { EChartsOption } from "echarts";
import type { CountryProfile, SimulationResult } from "@govsim/contracts";
import { EChart } from "./EChart.js";
import { formatMoney } from "../lib/format.js";

interface CohortPanelProps {
  result: SimulationResult;
  country: CountryProfile;
}

function prettify(id: string): string {
  return id
    .replaceAll("_", " ")
    .replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function CohortChart({ result, country }: CohortPanelProps): JSX.Element {
  const option = useMemo<EChartsOption>(() => {
    const divisor = 10 ** country.country.currencyMinorUnit;
    const labels = result.cohortImpacts.map((impact) => {
      const cohort = country.baseline.distribution.find((item) => item.id === impact.cohortId);
      return cohort ? prettify(cohort.id) : prettify(impact.cohortId);
    });
    const values = result.cohortImpacts.map(
      (impact) => impact.disposableIncomeDelta / divisor,
    );

    return {
      backgroundColor: "transparent",
      grid: { left: 150, right: 30, top: 16, bottom: 30 },
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
        backgroundColor: "rgba(5, 15, 12, 0.94)",
        borderColor: "#1f3a31",
        textStyle: { color: "#e2e8f0", fontSize: 12 },
        valueFormatter: (value) =>
          formatMoney(
            Math.round(Number(value) * divisor),
            country.country.currency,
            country.country.currencyMinorUnit,
            { compact: true, sign: true },
          ),
      },
      xAxis: {
        type: "value",
        axisLabel: {
          color: "#64748b",
          fontSize: 11,
          formatter: (value: number) =>
            new Intl.NumberFormat("es-ES", { notation: "compact" }).format(value),
        },
        splitLine: { lineStyle: { color: "rgba(148, 163, 184, 0.08)" } },
      },
      yAxis: {
        type: "category",
        data: labels,
        axisLine: { show: false },
        axisTick: { show: false },
        axisLabel: { color: "#94a3b8", fontSize: 11 },
      },
      series: [
        {
          type: "bar",
          name: "Δ renta disponible",
          data: values.map((value) => ({
            value,
            itemStyle: { color: value >= 0 ? "#a3e635" : "#fb7185", borderRadius: 3 },
          })),
          barWidth: 14,
        },
      ],
    };
  }, [country, result]);

  return (
    <section className="card">
      <header className="card-head">
        <div>
          <span className="eyebrow">Microsimulación</span>
          <h2>Impacto por cohorte</h2>
        </div>
        <span className="muted">Δ renta disponible por hogar y trimestre</span>
      </header>
      <EChart option={option} height={300} ariaLabel="Impacto distributivo por cohorte" />
    </section>
  );
}

export function CohortTable({ result, country }: CohortPanelProps): JSX.Element {
  const { currency, currencyMinorUnit } = country.country;

  return (
    <section className="card">
      <header className="card-head">
        <div>
          <span className="eyebrow">Detalle</span>
          <h2>Posición fiscal</h2>
        </div>
      </header>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Cohorte</th>
              <th>Renta disp. base</th>
              <th>Renta disp. escenario</th>
              <th>Tipo efectivo</th>
              <th>Δ</th>
            </tr>
          </thead>
          <tbody>
            {result.cohortImpacts.map((impact) => (
              <tr key={impact.cohortId}>
                <td>{prettify(impact.cohortId)}</td>
                <td>
                  {formatMoney(impact.baseline.disposableIncome, currency, currencyMinorUnit, {
                    compact: true,
                  })}
                </td>
                <td>
                  {formatMoney(impact.scenario.disposableIncome, currency, currencyMinorUnit, {
                    compact: true,
                  })}
                </td>
                <td>{(impact.scenario.effectiveTaxRate * 100).toFixed(1)} %</td>
                <td className={impact.disposableIncomeDelta >= 0 ? "good-text" : "bad-text"}>
                  {formatMoney(impact.disposableIncomeDelta, currency, currencyMinorUnit, {
                    compact: true,
                    sign: true,
                  })}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
