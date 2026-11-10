import { z } from "zod";

/** Unidad menor de la moneda del país (céntimos, colones con 2 decimales, etc.). */
export const MoneySchema = z
  .number()
  .int()
  .min(Number.MIN_SAFE_INTEGER)
  .max(Number.MAX_SAFE_INTEGER)
  .brand<"MinorUnits">();

export type Money = z.infer<typeof MoneySchema>;

/** Fracción decimal: 0.19 = 19 %. Nunca se envía "19" ni "19%". */
export const RateSchema = z.number().min(0).max(1);
export type Rate = z.infer<typeof RateSchema>;

export const IsoDateSchema = z.string().regex(/^\d{4}-\d{2}-\d{2}$/, "expected YYYY-MM-DD");
export type IsoDate = z.infer<typeof IsoDateSchema>;

export const PeriodSchema = z
  .object({
    year: z.number().int().min(1900).max(2200),
    quarter: z.number().int().min(1).max(4),
  })
  .strict();

export type Period = z.infer<typeof PeriodSchema>;

export const PeriodicitySchema = z.enum(["annual", "quarterly", "monthly"]);
export type Periodicity = z.infer<typeof PeriodicitySchema>;

export const RoundingModeSchema = z.enum(["nearest", "floor", "ceiling"]);
export type RoundingMode = z.infer<typeof RoundingModeSchema>;

export const PolicyAxisSchema = z.enum([
  "left",
  "centerLeft",
  "center",
  "centerRight",
  "right",
  "custom",
]);
export type PolicyAxis = z.infer<typeof PolicyAxisSchema>;

export const EmploymentStatusSchema = z.enum([
  "employed",
  "unemployed",
  "inactive",
  "retired",
  "student",
]);
export type EmploymentStatus = z.infer<typeof EmploymentStatusSchema>;

export const CanonicalIndicatorSchema = z.enum([
  "gdpNominalLocal",
  "gdpRealLocal",
  "gdpPerCapitaPpp",
  "householdConsumption",
  "governmentConsumption",
  "grossCapitalFormation",
  "exports",
  "imports",
  "currentAccount",
  "cpi",
  "gdpDeflator",
  "population",
  "workingAgePopulation",
  "laborForce",
  "employment",
  "unemploymentRate",
  "laborForceParticipationRate",
  "averageWage",
  "minimumWage",
  "informalityRate",
  "publicRevenue",
  "publicExpenditure",
  "publicDebt",
  "gini",
  "povertyRate",
  "remittances",
]);
export type CanonicalIndicator = z.infer<typeof CanonicalIndicatorSchema>;

export const UnitSchema = z.enum([
  "minorCurrency",
  "majorCurrency",
  "percent",
  "ratio",
  "count",
  "index",
  "pppUsd",
  "months",
]);
export type Unit = z.infer<typeof UnitSchema>;

export const FrequencySchema = z.enum(["monthly", "quarterly", "annual"]);
export type Frequency = z.infer<typeof FrequencySchema>;
