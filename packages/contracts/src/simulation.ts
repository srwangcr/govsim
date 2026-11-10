import { z } from "zod";
import { MacroStateSchema } from "./macro.js";
import { MoneySchema, PeriodSchema, RateSchema } from "./primitives.js";

export const SimulationRequestSchema = z
  .object({
    scenarioId: z.string().min(1),
    horizonQuarters: z.number().int().min(1).max(80).default(20),
    seed: z.number().int().min(0).default(0),
    /**
     * Permite arrancar desde una foto macro recalibrada (p. ej. último dato
     * trimestral del Banco Mundial/BCE) sin mutar el perfil país.
     */
    baselineOverride: MacroStateSchema.nullable().optional(),
  })
  .strict();
export type SimulationRequest = z.output<typeof SimulationRequestSchema>;

export const RevenueBreakdownSchema = z
  .object({
    personalIncomeTax: MoneySchema,
    capitalIncomeTax: MoneySchema,
    employeeSocialContributions: MoneySchema,
    employerSocialContributions: MoneySchema,
    consumptionTax: MoneySchema,
    /**
     * Recaudación no modelada por el microsimulador (tasas, royalties,
     * hidrocarburos, etc.) calibrada contra la foto macro de referencia.
     */
    other: MoneySchema,
  })
  .strict();
export type RevenueBreakdown = z.output<typeof RevenueBreakdownSchema>;

export const ExpenditureBreakdownSchema = z
  .object({
    transfers: MoneySchema,
    publicSpending: MoneySchema,
    other: MoneySchema,
  })
  .strict();
export type ExpenditureBreakdown = z.output<typeof ExpenditureBreakdownSchema>;

export const MacroSnapshotSchema = z
  .object({
    period: PeriodSchema,
    gdpNominal: MoneySchema,
    gdpReal: MoneySchema,
    potentialGdp: MoneySchema,
    outputGap: z.number().min(-1).max(1),
    revenue: MoneySchema,
    expenditure: MoneySchema,
    /** Positivo = superávit; negativo = déficit. */
    deficit: MoneySchema,
    /** Deuda al cierre del trimestre. */
    debt: MoneySchema,
    /** Puede superar 1.0 y crecer fuera de rango en escenarios sin consolidar. */
    debtToGdp: z.number().min(0).finite(),
    inflationRate: z.number().min(-0.5).max(10),
    unemploymentRate: RateSchema,
    householdConsumption: MoneySchema,
    disposableIncome: MoneySchema,
    gini: z.number().min(0).max(1),
    revenueBreakdown: RevenueBreakdownSchema,
    expenditureBreakdown: ExpenditureBreakdownSchema,
  })
  .strict();
export type MacroSnapshot = z.output<typeof MacroSnapshotSchema>;

export const CohortFiscalPositionSchema = z
  .object({
    cohortId: z.string().min(1),
    weight: z.number().finite().positive(),
    grossIncome: MoneySchema,
    disposableIncome: MoneySchema,
    directTax: MoneySchema,
    employeeContributions: MoneySchema,
    employerContributions: MoneySchema,
    transfers: MoneySchema,
    consumptionTax: MoneySchema,
    /**
     * (impuesto directo + cotizaciones + IVA) / renta bruta de mercado.
     * Puede superar 1.0 cuando la carga fija excede una renta baja.
     */
    effectiveTaxRate: z.number().min(0).finite(),
  })
  .strict();
export type CohortFiscalPosition = z.output<typeof CohortFiscalPositionSchema>;

export const CohortImpactSchema = z
  .object({
    cohortId: z.string().min(1),
    weight: z.number().finite().positive(),
    baseline: CohortFiscalPositionSchema,
    scenario: CohortFiscalPositionSchema,
    disposableIncomeDelta: MoneySchema,
  })
  .strict();
export type CohortImpact = z.output<typeof CohortImpactSchema>;

export const SimulationResultSchema = z
  .object({
    scenarioId: z.string().min(1),
    engineVersion: z.string().min(1),
    countryVersion: z.number().int().positive(),
    policyVersion: z.number().int().positive(),
    seed: z.number().int().min(0),
    configFingerprint: z.string().regex(/^[0-9a-f]{16}$/),
    baseline: z.array(MacroSnapshotSchema),
    scenario: z.array(MacroSnapshotSchema),
    cohortImpacts: z.array(CohortImpactSchema),
    warnings: z.array(z.string()),
  })
  .strict()
  .superRefine((result, ctx) => {
    if (result.baseline.length !== result.scenario.length) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["scenario"],
        message: "baseline and scenario series must have the same length",
      });
    }
  });
export type SimulationResult = z.output<typeof SimulationResultSchema>;
