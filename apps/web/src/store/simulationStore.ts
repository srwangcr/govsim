import { create } from "zustand";
import type {
  CountryProfile,
  EngineError,
  Money,
  PolicyPackage,
  Rate,
  SimulationResult,
} from "@govsim/contracts";
import { clonePolicy, createDemoScenario, demoCountry } from "../data/demo.js";

export type EngineStatus = "booting" | "ready" | "simulating" | "error";

interface SimulationState {
  country: CountryProfile;
  baseline: PolicyPackage;
  scenario: PolicyPackage;
  /** Se incrementa en cada mutación para que el worker pueda descartar runs viejos. */
  revision: number;
  horizonQuarters: number;
  selectedQuarter: number;
  status: EngineStatus;
  result: SimulationResult | null;
  error: EngineError | null;

  setStatus: (status: EngineStatus) => void;
  setResult: (result: SimulationResult, revision: number) => void;
  /**
   * `revision` permite descartar errores de ejecuciones antiguas. Sin él
   * (fallo de arranque o de protocolo) el error siempre se muestra.
   */
  setError: (error: EngineError, revision?: number) => void;
  setHorizon: (quarters: number) => void;
  selectQuarter: (index: number) => void;
  updateScenario: (recipe: (draft: PolicyPackage) => void) => void;
  resetToBaseline: () => void;
  loadPreset: (preset: "baseline" | "family" | "austerity" | "growth") => void;
}

const initialBaseline = demoCountry.baselinePolicy;

export const useSimulationStore = create<SimulationState>((set, get) => ({
  country: demoCountry,
  baseline: initialBaseline,
  scenario: createDemoScenario(initialBaseline),
  revision: 0,
  horizonQuarters: 20,
  selectedQuarter: 0,
  status: "booting",
  result: null,
  error: null,

  setStatus: (status) => set({ status }),

  setResult: (result, revision) => {
    if (revision !== get().revision) return;
    set({
      result,
      status: "ready",
      error: null,
      selectedQuarter: Math.min(get().selectedQuarter, result.scenario.length - 1),
    });
  },

  setError: (error, revision) => {
    if (revision !== undefined && revision !== get().revision) return;
    set({ error, status: "error" });
  },

  setHorizon: (quarters) =>
    set({
      horizonQuarters: Math.min(80, Math.max(1, Math.round(quarters))),
      revision: get().revision + 1,
    }),

  selectQuarter: (index) => {
    const result = get().result;
    const max = result ? result.scenario.length - 1 : 0;
    set({ selectedQuarter: Math.min(Math.max(0, index), max) });
  },

  updateScenario: (recipe) =>
    set((state) => {
      const next = clonePolicy(state.scenario);
      recipe(next);
      return { scenario: next, revision: state.revision + 1, error: null };
    }),

  resetToBaseline: () =>
    set((state) => ({
      scenario: clonePolicy(state.baseline),
      revision: state.revision + 1,
      error: null,
    })),

  loadPreset: (preset) => {
    const state = get();
    const base = state.baseline;
    const next = preset === "baseline" ? clonePolicy(base) : createDemoScenario(base);
    next.id = `${base.id}-${preset}`;
    next.version = base.version + 1;
    next.axis = "custom";

    if (preset === "austerity") {
      next.label = "Ajuste fiscal";
      next.spending = next.spending.map((line) => ({
        ...line,
        annualAmount: Math.round(line.annualAmount * 0.95) as Money,
      }));
      next.transfers = next.transfers.map((transfer) => {
        if (transfer.amount.type === "perDependent") {
          return {
            ...transfer,
            amount: { ...transfer.amount, amount: Math.round(transfer.amount.amount * 0.8) as Money },
          };
        }
        if (transfer.amount.type === "fixed") {
          return {
            ...transfer,
            amount: { ...transfer.amount, amount: Math.round(transfer.amount.amount * 0.8) as Money },
          };
        }
        return transfer;
      });
    } else if (preset === "growth") {
      next.label = "Impulso a la inversión";
      next.spending = next.spending.map((line) =>
        line.category === "other"
          ? { ...line, annualAmount: Math.round(line.annualAmount * 1.12) as Money }
          : line,
      );
      next.labor.payrollTaxReduction = Math.min(1, next.labor.payrollTaxReduction + 0.02) as Rate;
    } else if (preset === "family") {
      next.label = "Refuerzo de la red familiar";
    }

    set({ scenario: next, revision: state.revision + 1, error: null });
  },
}));
