import { z } from "zod";
import {
  EmploymentStatusSchema,
  MoneySchema,
  PeriodSchema,
  RateSchema,
} from "./primitives.js";

/**
 * Foto macroeconómica inmutable. El motor nunca muta la entrada: produce una
 * secuencia de estos objetos. Todos los `Money` están en la unidad menor de la
 * moneda del país (ver `CountryIdentity.currencyMinorUnit`).
 */
export const MacroStateSchema = z
  .object({
    period: PeriodSchema,
    population: z
      .object({
        total: z.number().int().min(0),
        workingAge: z.number().int().min(0),
        households: z.number().int().positive(),
      })
      .strict(),
    labor: z
      .object({
        laborForce: z.number().int().min(0),
        employed: z.number().int().min(0),
        unemployed: z.number().int().min(0),
        inactive: z.number().int().min(0),
        unemploymentRate: RateSchema,
        participationRate: RateSchema,
        averageWage: MoneySchema,
        minimumWage: MoneySchema,
        informalShare: RateSchema,
      })
      .strict(),
    output: z
      .object({
        gdpNominal: MoneySchema,
        gdpReal: MoneySchema,
        potentialGdp: MoneySchema,
        /** Fracción del PIB potencial. Puede ser negativa. */
        outputGap: z.number().min(-1).max(1),
        householdConsumption: MoneySchema,
        governmentConsumption: MoneySchema,
        investment: MoneySchema,
        exports: MoneySchema,
        imports: MoneySchema,
      })
      .strict(),
    prices: z
      .object({
        cpiIndex: z.number().finite(),
        /** Variación interanual como fracción (0.032 = 3,2 %). */
        inflationRate: z.number().min(-0.5).max(10),
        coreInflation: z.number().min(-0.5).max(10),
        gdpDeflator: z.number().finite(),
      })
      .strict(),
    publicFinance: z
      .object({
        revenue: MoneySchema,
        expenditure: MoneySchema,
        /** Positivo = superávit; negativo = déficit. */
        deficit: MoneySchema,
        debt: MoneySchema,
        /** Deuda / PIB como fracción. Puede superar 1.0. */
        debtToGdp: z.number().min(0).max(10),
        revenueBySource: z.record(MoneySchema).default({}),
        expenditureByFunction: z.record(MoneySchema).default({}),
      })
      .strict(),
    external: z
      .object({
        currentAccount: MoneySchema,
        tradeBalance: MoneySchema,
        exports: MoneySchema,
        imports: MoneySchema,
        /** Unidades de moneda local por USD. */
        exchangeRateUsd: z.number().min(0).max(1_000_000),
        reserves: MoneySchema,
      })
      .strict(),
    distribution: z.array(z.lazy(() => HouseholdCohortSchema)).default([]),
    provenance: z.array(z.lazy(() => DataProvenanceSchema)).default([]),
  })
  .strict()
  .superRefine((state, ctx) => {
    if (state.labor.employed + state.labor.unemployed !== state.labor.laborForce) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["labor", "laborForce"],
        message: "laborForce must equal employed + unemployed",
      });
    }
    if (state.population.workingAge > state.population.total) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["population", "workingAge"],
        message: "workingAge cannot exceed total population",
      });
    }
  });
export type MacroState = z.output<typeof MacroStateSchema>;

/**
 * Cohorte representativa, no un hogar individual. Permite microsimulación
 * distributiva con millones de hogares sin materializar cada registro.
 */
export const HouseholdCohortSchema = z
  .object({
    id: z.string().min(1),
    /** Hogares representados por esta cohorte. */
    weight: z.number().finite().positive(),
    members: z.number().min(0),
    dependents: z.number().min(0),
    grossLaborIncome: MoneySchema,
    capitalIncome: MoneySchema,
    transfersReceived: MoneySchema,
    consumption: z.record(MoneySchema).default({}),
    employmentStatus: EmploymentStatusSchema,
    informal: z.boolean().default(false),
    region: z.string().min(1).nullable().optional(),
  })
  .strict();
export type HouseholdCohort = z.output<typeof HouseholdCohortSchema>;

export const DataProvenanceSchema = z
  .object({
    source: z.string().min(1),
    indicator: z.string().min(1),
    vintage: z.string().min(1),
    retrievedAt: z.string().min(1),
    method: z.string().min(1),
    url: z.string().url().nullable().optional(),
  })
  .strict();
export type DataProvenance = z.output<typeof DataProvenanceSchema>;

export const SectorStateSchema = z
  .object({
    id: z.string().min(1),
    grossValueAdded: MoneySchema,
    employment: z.number().int().min(0),
    productivityIndex: z.number().finite(),
  })
  .strict();
export type SectorState = z.output<typeof SectorStateSchema>;
