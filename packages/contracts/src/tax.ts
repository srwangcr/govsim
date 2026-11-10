import { z } from "zod";
import { ExprSchema } from "./expr.js";
import {
  MoneySchema,
  PeriodicitySchema,
  RateSchema,
  RoundingModeSchema,
  type Money,
} from "./primitives.js";

const ZERO_MONEY = 0 as Money;

export const TaxKindSchema = z.enum([
  "personalIncome",
  "corporateIncome",
  "consumption",
  "property",
  "wealth",
  "custom",
]);
export type TaxKind = z.infer<typeof TaxKindSchema>;

export const TaxBaseDefinitionSchema = z
  .object({
    source: z.string().min(1),
    subtract: z.array(z.string().min(1)).default([]),
    floor: MoneySchema.default(ZERO_MONEY),
  })
  .strict();
export type TaxBaseDefinition = z.infer<typeof TaxBaseDefinitionSchema>;

export const BracketSchema = z
  .object({
    upTo: MoneySchema.nullable(),
    rate: RateSchema,
  })
  .strict();
export type Bracket = z.infer<typeof BracketSchema>;

export const TaxLayerSchema = z
  .object({
    id: z.string().min(1),
    priority: z.number().int().min(0).max(255),
    brackets: z.array(BracketSchema).min(1),
  })
  .strict();
export type TaxLayer = z.infer<typeof TaxLayerSchema>;

export const DeductionSchema = z.discriminatedUnion("type", [
  z
    .object({
      id: z.string().min(1),
      type: z.literal("fixed"),
      amount: MoneySchema,
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("rate"),
      rate: RateSchema,
      cap: MoneySchema.nullable().default(null),
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("perDependent"),
      amount: MoneySchema,
      maxDependents: z.number().int().min(1).max(50).default(10),
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("expr"),
      expr: ExprSchema,
      cap: MoneySchema.nullable().default(null),
    })
    .strict(),
]);
export type Deduction = z.infer<typeof DeductionSchema>;

export const CreditSchema = z.discriminatedUnion("type", [
  z
    .object({
      id: z.string().min(1),
      type: z.literal("fixed"),
      amount: MoneySchema,
      refundable: z.boolean().default(false),
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("rateOfLiability"),
      rate: RateSchema,
      cap: MoneySchema.nullable().default(null),
      refundable: z.boolean().default(false),
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("perDependent"),
      amount: MoneySchema,
      maxDependents: z.number().int().min(1).max(50).default(10),
      refundable: z.boolean().default(false),
    })
    .strict(),
  z
    .object({
      id: z.string().min(1),
      type: z.literal("expr"),
      expr: ExprSchema,
      cap: MoneySchema.nullable().default(null),
      refundable: z.boolean().default(false),
    })
    .strict(),
]);
export type Credit = z.infer<typeof CreditSchema>;

export const TaxScheduleSchema = z
  .object({
    id: z.string().min(1),
    kind: TaxKindSchema,
    periodicity: PeriodicitySchema.default("annual"),
    base: TaxBaseDefinitionSchema,
    deductions: z.array(DeductionSchema).default([]),
    layers: z.array(TaxLayerSchema).min(1),
    credits: z.array(CreditSchema).default([]),
    rounding: RoundingModeSchema.default("nearest"),
  })
  .strict();
export type TaxSchedule = z.infer<typeof TaxScheduleSchema>;

export const ContributionComponentSchema = z
  .object({
    id: z.string().min(1),
    employeeRate: RateSchema,
    employerRate: RateSchema,
    employeeCap: MoneySchema.nullable().default(null),
    employerCap: MoneySchema.nullable().default(null),
  })
  .strict();
export type ContributionComponent = z.infer<typeof ContributionComponentSchema>;

export const ContributionSchemeSchema = z
  .object({
    id: z.string().min(1),
    baseSource: z.string().min(1),
    periodicity: PeriodicitySchema.default("annual"),
    floor: MoneySchema.nullable().default(null),
    ceiling: MoneySchema.nullable().default(null),
    components: z.array(ContributionComponentSchema).min(1),
  })
  .strict();
export type ContributionScheme = z.infer<typeof ContributionSchemeSchema>;

export const ConsumptionTaxRateSchema = z
  .object({
    category: z.string().min(1),
    rate: RateSchema,
  })
  .strict();
export type ConsumptionTaxRate = z.infer<typeof ConsumptionTaxRateSchema>;

export const TaxSystemSchema = z
  .object({
    schedules: z.array(TaxScheduleSchema).min(1),
    contributions: z.array(ContributionSchemeSchema).default([]),
    consumptionTaxes: z.array(ConsumptionTaxRateSchema).default([]),
  })
  .strict();
export type TaxSystem = z.infer<typeof TaxSystemSchema>;

export const TaxContextSchema = z
  .object({
    incomes: z.record(MoneySchema).default({}),
    consumption: z.record(MoneySchema).default({}),
    variables: z.record(z.number().finite()).default({}),
    dependents: z.number().int().min(0).max(50).default(0),
    householdSize: z.number().int().min(1).max(50).default(1),
    incomePeriodsPerYear: z.union([z.literal(1), z.literal(4), z.literal(12)]).default(4),
  })
  .strict();
export type TaxContext = z.infer<typeof TaxContextSchema>;
