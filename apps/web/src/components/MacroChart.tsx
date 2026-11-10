import { useMemo, useState } from "react";
import type { EChartsOption, LineSeriesOption } from "echarts";
import type { SimulationResult } from "@govsim/contracts";
import { EChart } from "./EChart.js";
import { formatMoney, formatPeriod } from "../lib/format.js";

type Metric = "fiscal" | "debt" | "distribution" | "activity";

interface MacroChartProps {
  result: SimulationResult;
  selectedQuarter: number;
  onSelectQuarter: (index: number) => void;
  currency: string;
  minorUnit: number;
}

const TABS: Array<{ id: Metric; label: string }> = [
  { id: "fiscal", label: "Fiscal" },
  { id: "debt", label: "Deuda" },
  { id: "distribution", label: "Distribución" },
  { id: "activity", label: "Actividad" },
];

const COLORS = {
  baseline: "#5c6f68",
  revenue: "#a3e635",
  expenditure: "#fb7185",
  debt: "#60a5fa",
  gini: "#f59e0b",
  gdp: "#22d3ee",
};

function compact(value: number): string {
  return new Intl.NumberFormat("es-ES", {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(value);
}

function line(
  name: string,
  data: number[],
  color: string,
  dashed: boolean,
  periods: string[],
  selected: number,
): LineSeriesOption {
  return {
    name,
    type: "line",
    data,
    smooth: true,
    symbol: "circle",
    symbolSize: 5,
    showSymbol: false,
    lineStyle: { width: dashed ? 1.5 : 2.5, color, type: dashed ? "dashed" : "solid" },
    itemStyle: { color },
    emphasis: { focus: "series" },
    ...(dashed
      ? {}
      : {
          markLine: {
            symbol: "none",
            silent: true,
            label: { show: false },
            lineStyle: { color: "#e2e8f0", type: "dashed" as const, opacity: 0.4 },
            data: [{ xAxis: periods[selected] ?? "" }],
          },
        }),
  };
}

export function MacroChart({
  result,
  selectedQuarter,
  onSelectQuarter,
  currency,
  minorUnit,
}: MacroChartProps): JSX.Element {
  const [metric, setMetric] = useState<Metric>("fiscal");

  const option = useMemo<EChartsOption>(() => {
    const periods = result.scenario.map((snapshot) => formatPeriod(snapshot.period));
    const base = result.baseline;
    const scen = result.scenario;
    const divisor = 10 ** minorUnit;
    const selected = Math.min(selectedQuarter, periods.length - 1);

    let series: LineSeriesOption[];
    let yFormatter: (value: number) => string;

    switch (metric) {
      case "debt":
        series = [
          line(
            "Línea base",
            base.map((snapshot) => snapshot.debtToGdp * 100),
            COLORS.baseline,
            true,
            periods,
            selected,
          ),
          line(
            "Escenario",
            scen.map((snapshot) => snapshot.debtToGdp * 100),
            COLORS.debt,
            false,
            periods,
            selected,
          ),
        ];
        yFormatter = (value) => `${compact(value)} %`;
        break;
      case "distribution":
        series = [
          line(
            "Línea base",
            base.map((snapshot) => snapshot.gini),
            COLORS.baseline,
            true,
            periods,
            selected,
          ),
          line(
            "Escenario",
            scen.map((snapshot) => snapshot.gini),
            COLORS.gini,
            false,
            periods,
            selected,
          ),
        ];
        yFormatter = (value) => value.toFixed(2);
        break;
      case "activity":
        series = [
          line(
            "PIB · línea base",
            base.map((snapshot) => snapshot.gdpNominal / divisor),
            COLORS.baseline,
            true,
            periods,
            selected,
          ),
          line(
            "PIB · escenario",
            scen.map((snapshot) => snapshot.gdpNominal / divisor),
            COLORS.gdp,
            false,
            periods,
            selected,
          ),
        ];
        yFormatter = (value) => compact(value);
        break;
      case "fiscal":
      default:
        series = [
          line(
            "Ingresos · base",
            base.map((snapshot) => snapshot.revenue / divisor),
            COLORS.baseline,
            true,
            periods,
            selected,
          ),
          line(
            "Ingresos · escenario",
            scen.map((snapshot) => snapshot.revenue / divisor),
            COLORS.revenue,
            false,
            periods,
            selected,
          ),
          line(
            "Gasto · base",
            base.map((snapshot) => snapshot.expenditure / divisor),
            COLORS.baseline,
            true,
            periods,
            selected,
          ),
          line(
            "Gasto · escenario",
            scen.map((snapshot) => snapshot.expenditure / divisor),
            COLORS.expenditure,
            false,
            periods,
            selected,
          ),
        ];
        yFormatter = (value) => compact(value);
        break;
    }

    const tooltipFormatter =
      metric === "debt"
        ? (params: unknown) => formatTooltip(params, (value) => `${value.toFixed(1)} %`)
        : metric === "distribution"
          ? (params: unknown) => formatTooltip(params, (value) => value.toFixed(3))
          : (params: unknown) =>
              formatTooltip(params, (value) =>
                formatMoney(value * divisor, currency, minorUnit, { compact: true }),
              );

    return {
      backgroundColor: "transparent",
      animationDuration: 450,
      grid: { left: 56, right: 20, top: 48, bottom: 34 },
      legend: {
        top: 0,
        left: 0,
        textStyle: { color: "#94a3b8", fontSize: 11 },
        itemWidth: 14,
        itemHeight: 8,
      },
      tooltip: {
        trigger: "axis",
        backgroundColor: "rgba(5, 15, 12, 0.94)",
        borderColor: "#1f3a31",
        textStyle: { color: "#e2e8f0", fontSize: 12 },
        formatter: tooltipFormatter,
      },
      xAxis: {
        type: "category",
        boundaryGap: false,
        data: periods,
        axisLine: { lineStyle: { color: "#1f3a31" } },
        axisLabel: { color: "#64748b", fontSize: 11 },
        axisTick: { show: false },
      },
      yAxis: {
        type: "value",
        axisLabel: { color: "#64748b", fontSize: 11, formatter: (value: number) => yFormatter(value) },
        splitLine: { lineStyle: { color: "rgba(148, 163, 184, 0.08)" } },
      },
      series,
    };
  }, [currency, metric, minorUnit, result, selectedQuarter]);

  const selectedLabel = formatPeriod(
    result.scenario[Math.min(selectedQuarter, result.scenario.length - 1)]?.period ?? {
      year: 0,
      quarter: 1,
    },
  );

  return (
    <section className="card chart-card">
      <header className="card-head">
        <div>
          <span className="eyebrow">Trayectoria trimestral</span>
          <h2>Macro</h2>
        </div>
        <div className="tab-row" role="tablist" aria-label="Métrica del gráfico">
          {TABS.map((tab) => (
            <button
              type="button"
              role="tab"
              aria-selected={metric === tab.id}
              className={metric === tab.id ? "tab active" : "tab"}
              key={tab.id}
              onClick={() => setMetric(tab.id)}
            >
              {tab.label}
            </button>
          ))}
        </div>
      </header>

      <EChart option={option} height={340} ariaLabel="Serie macroeconómica comparada" />

      <footer className="chart-footer">
        <span className="selected-period">{selectedLabel}</span>
        <input
          type="range"
          min={0}
          max={result.scenario.length - 1}
          step={1}
          value={Math.min(selectedQuarter, result.scenario.length - 1)}
          aria-label="Trimestre seleccionado"
          onChange={(event) => onSelectQuarter(Number(event.target.value))}
        />
        <span className="muted">
          {result.scenario.length} trimestres simulados
        </span>
      </footer>
    </section>
  );
}

interface TooltipParam {
  seriesName?: string;
  value?: unknown;
  marker?: string;
  axisValue?: string;
}

function formatTooltip(params: unknown, format: (value: number) => string): string {
  const rows = Array.isArray(params) ? (params as TooltipParam[]) : [params as TooltipParam];
  const first = rows[0];
  const title = first?.axisValue ?? "";
  const body = rows
    .map((row) => {
      const value = typeof row.value === "number" ? row.value : Number(row.value ?? 0);
      return `${row.marker ?? ""} ${row.seriesName ?? ""}: <strong>${format(value)}</strong>`;
    })
    .join("<br/>");
  return `<strong>${title}</strong><br/>${body}`;
}
