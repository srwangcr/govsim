import type { Money, PolicyPackage, Rate } from "@govsim/contracts";
import { formatMoney, formatRate, fromMajor, toMajor } from "../lib/format.js";
import { useSimulationStore } from "../store/simulationStore.js";

interface RangeFieldProps {
  label: string;
  value: string;
  min: number;
  max: number;
  step: number;
  numeric: number;
  onChange: (value: number) => void;
  hint?: string;
}

function RangeField({
  label,
  value,
  min,
  max,
  step,
  numeric,
  onChange,
  hint,
}: RangeFieldProps): JSX.Element {
  return (
    <label className="field">
      <span className="field-head">
        <span>{label}</span>
        <strong>{value}</strong>
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={numeric}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      {hint ? <small>{hint}</small> : null}
    </label>
  );
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function topLaborBracket(policy: PolicyPackage, scheduleId: string) {
  const schedule = policy.taxSystem.schedules.find((item) => item.id === scheduleId);
  const layer = schedule?.layers.find((item) => item.id === "central") ?? schedule?.layers[0];
  if (!layer) return null;
  const bracket = layer.brackets[layer.brackets.length - 1];
  return bracket ?? null;
}

export function PolicyPanel(): JSX.Element {
  const country = useSimulationStore((state) => state.country);
  const baseline = useSimulationStore((state) => state.baseline);
  const scenario = useSimulationStore((state) => state.scenario);
  const updateScenario = useSimulationStore((state) => state.updateScenario);
  const resetToBaseline = useSimulationStore((state) => state.resetToBaseline);
  const loadPreset = useSimulationStore((state) => state.loadPreset);

  const { currency, currencyMinorUnit } = country.country;
  const scheduleId = country.fiscalAnchors.personalIncomeLaborSchedule;
  const topBracket = topLaborBracket(scenario, scheduleId);
  const baselineTopBracket = topLaborBracket(baseline, scheduleId);
  const topRate = topBracket?.rate ?? 0;

  const childProgram = scenario.transfers.find(
    (transfer) => transfer.amount.type === "perDependent",
  );
  const childAmount =
    childProgram && childProgram.amount.type === "perDependent"
      ? childProgram.amount.amount
      : (0 as Money);

  const baselineSpending = baseline.spending.reduce((total, line) => total + line.annualAmount, 0);
  const scenarioSpending = scenario.spending.reduce((total, line) => total + line.annualAmount, 0);
  const spendingScale = baselineSpending === 0 ? 1 : scenarioSpending / baselineSpending;

  const minimumWageMajor = toMajor(scenario.labor.minimumWage, currencyMinorUnit);
  const baselineMinimumWageMajor = toMajor(baseline.labor.minimumWage, currencyMinorUnit);

  const setTopRate = (value: number): void => {
    updateScenario((draft) => {
      const bracket = topLaborBracket(draft, scheduleId);
      if (bracket) bracket.rate = clamp(value, 0, 0.8) as Rate;
    });
  };

  const setChildAmount = (valueMajor: number): void => {
    updateScenario((draft) => {
      const program = draft.transfers.find((transfer) => transfer.amount.type === "perDependent");
      if (program && program.amount.type === "perDependent") {
        program.amount.amount = fromMajor(valueMajor, currencyMinorUnit);
      }
    });
  };

  const setSpendingScale = (scale: number): void => {
    updateScenario((draft) => {
      const baselineById = new Map(baseline.spending.map((line) => [line.id, line.annualAmount]));
      draft.spending = draft.spending.map((line) => {
        const original = baselineById.get(line.id) ?? line.annualAmount;
        return { ...line, annualAmount: Math.round(original * scale) as Money };
      });
    });
  };

  return (
    <div className="policy-panel">
      <div className="panel-heading">
        <div>
          <span className="eyebrow">Escenario</span>
          <input
            className="scenario-title"
            value={scenario.label}
            aria-label="Nombre del escenario"
            onChange={(event) =>
              updateScenario((draft) => {
                draft.label = event.target.value;
              })
            }
          />
        </div>
        <span className="version-tag">v{scenario.version}</span>
      </div>

      <div className="preset-row">
        <button type="button" onClick={() => loadPreset("baseline")}>
          Línea base
        </button>
        <button type="button" onClick={() => loadPreset("family")}>
          Familia
        </button>
        <button type="button" onClick={() => loadPreset("austerity")}>
          Ajuste
        </button>
        <button type="button" onClick={() => loadPreset("growth")}>
          Inversión
        </button>
      </div>

      <div className="policy-group">
        <span className="group-title">Mercado de trabajo</span>
        <RangeField
          label="Salario mínimo"
          value={formatMoney(scenario.labor.minimumWage, currency, currencyMinorUnit, {
            compact: true,
          })}
          min={Math.round(baselineMinimumWageMajor * 0.7)}
          max={Math.round(baselineMinimumWageMajor * 1.6)}
          step={Math.max(1, Math.round(10 ** (currencyMinorUnit - 1)))}
          numeric={minimumWageMajor}
          onChange={(value) =>
            updateScenario((draft) => {
              draft.labor.minimumWage = fromMajor(value, currencyMinorUnit);
            })
          }
          hint={`Línea base: ${formatMoney(baseline.labor.minimumWage, currency, currencyMinorUnit, {
            compact: true,
          })}`}
        />
        <RangeField
          label="Reducción de cuotas patronales"
          value={formatRate(scenario.labor.payrollTaxReduction)}
          min={0}
          max={0.1}
          step={0.005}
          numeric={scenario.labor.payrollTaxReduction}
          onChange={(value) =>
            updateScenario((draft) => {
              draft.labor.payrollTaxReduction = value as Rate;
            })
          }
        />
        <RangeField
          label="Tasa de sustitución del desempleo"
          value={formatRate(scenario.labor.unemploymentBenefit.replacementRate)}
          min={0.3}
          max={0.95}
          step={0.01}
          numeric={scenario.labor.unemploymentBenefit.replacementRate}
          onChange={(value) =>
            updateScenario((draft) => {
              draft.labor.unemploymentBenefit.replacementRate = value as Rate;
            })
          }
        />
      </div>

      <div className="policy-group">
        <span className="group-title">Impuestos</span>
        <RangeField
          label="Tipo marginal superior"
          value={formatRate(topRate)}
          min={0.2}
          max={0.65}
          step={0.01}
          numeric={topRate}
          onChange={setTopRate}
          hint={`Línea base: ${formatRate(baselineTopBracket?.rate ?? 0)}`}
        />
      </div>

      <div className="policy-group">
        <span className="group-title">Transferencias y gasto</span>
        <RangeField
          label={childProgram?.label ?? "Ayuda por dependiente"}
          value={formatMoney(childAmount, currency, currencyMinorUnit)}
          min={0}
          max={Math.round(4000)}
          step={Math.max(1, Math.round(10 ** (currencyMinorUnit - 1)) * 10)}
          numeric={toMajor(childAmount, currencyMinorUnit)}
          onChange={setChildAmount}
        />
        <RangeField
          label="Gasto público total"
          value={formatRate(spendingScale, 1)}
          min={0.85}
          max={1.15}
          step={0.005}
          numeric={spendingScale}
          onChange={setSpendingScale}
          hint="Índice respecto de la línea base; no se acumula."
        />
      </div>

      <div className="panel-actions">
        <button type="button" className="ghost" onClick={resetToBaseline}>
          Restaurar línea base
        </button>
        <span className="scenario-id">{scenario.id}</span>
      </div>
    </div>
  );
}
