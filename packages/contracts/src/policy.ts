import { z } from "zod";
import { ExprSchema } from "./expr.js";
import {
  IsoDateSchema,
  MoneySchema,
  PolicyAxisSchema,
  RateSchema,
} from "./primitives.js";
import { TaxSystemSchema } from "./tax.js";

export const HiringSubsidySchema = z
  .object({
    amountPerWorker: MoneySchema,
    durationMonths: z.number().int().min(1).max(120),
    targetGroup: z.string().min(1),
  })
  .strict();
export type HiringSubsidy = z.infer<typeof HiringSubsidySchema>;

export const UnemploymentBenefitSchema = z
  .object({
    replacementRate: RateSchema,
    durationMonths: z.number().int().min(0).max(120),
    eligibility: ExprSchema,
    minAmount: MoneySchema.nullable().default(null),
    maxAmount: MoneySchema.nullable().default(null),
  })
  .strict();
export type UnemploymentBenefit = z.infer<typeof UnemploymentBenefitSchema>;

export const LaborPolicySchema = z
  .object({
    minimumWage: MoneySchema,
    workingHoursPerWeek: z.number().min(1).max(100),
    retirementAge: z.number().int().min(15).max(90),
    collectiveBargainingCoverage: RateSchema,
    payrollTaxReduction: RateSchema,
    hiringSubsidy: HiringSubsidySchema.nullable().optional(),
    unemploymentBenefit: UnemploymentBenefitSchema,
  })
  .strict();
export type LaborPolicy = z.infer<typeof LaborPolicySchema>;

export const TransferAmountSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("fixed"), amount: MoneySchema }).strict(),
  z
    .object({
      type: z.literal("perDependent"),
      amount: MoneySchema,
      maxDependents: z.number().int().min(1).max(50).default(10),
    })
    .strict(),
  z
    .object({
      type: z.literal("expr"),
      expr: ExprSchema,
      cap: MoneySchema.nullable().default(null),
    })
    .strict(),
]);
export type TransferAmount = z.infer<typeof TransferAmountSchema>;

export const PhaseOutSchema = z
  .object({
    incomeSource: z.string().min(1),
    threshold: MoneySchema,
    rate: RateSchema,
  })
  .strict();
export type PhaseOut = z.infer<typeof PhaseOutSchema>;

export const TransferProgramSchema = z
  .object({
    id: z.string().min(1),
    label: z.string().min(1),
    eligibility: ExprSchema,
    amount: TransferAmountSchema,
    phaseOut: PhaseOutSchema.nullable().optional(),
    budgetCap: MoneySchema.nullable().optional(),
  })
  .strict();
export type TransferProgram = z.infer<typeof TransferProgramSchema>;

export const SpendingLineSchema = z
  .object({
    id: z.string().min(1),
    category: z.string().min(1),
    annualAmount: MoneySchema,
  })
  .strict();
export type SpendingLine = z.infer<typeof SpendingLineSchema>;

export const FiscalRuleSchema = z
  .object({
    deficitCap: RateSchema.nullable().default(null),
    /** Deuda/PIB como fracción; puede superar 1.0. */
    debtTarget: z.number().min(0).max(10).nullable().default(null),
    expenditureGrowthCap: RateSchema.nullable().default(null),
    stabilizationFund: z.boolean().default(false),
  })
  .strict();
export type FiscalRule = z.infer<typeof FiscalRuleSchema>;

export const PolicyMetadataSchema = z
  .object({
    createdAt: IsoDateSchema,
    author: z.string().min(1),
    description: z.string().default(""),
    tags: z.array(z.string()).default([]),
    parentVersion: z.number().int().positive().nullable().optional(),
  })
  .strict();
export type PolicyMetadata = z.infer<typeof PolicyMetadataSchema>;

export const PolicyPackageSchema = z
  .object({
    schemaVersion: z.string().min(1),
    id: z.string().min(1),
    version: z.number().int().positive(),
    label: z.string().min(1),
    jurisdictionId: z.string().min(1),
    axis: PolicyAxisSchema,
    effectiveFrom: IsoDateSchema,
    taxSystem: TaxSystemSchema,
    labor: LaborPolicySchema,
    transfers: z.array(TransferProgramSchema).default([]),
    spending: z.array(SpendingLineSchema).default([]),
    fiscalRule: FiscalRuleSchema,
    behavioralOverrides: z.record(z.number().finite()).default({}),
    metadata: PolicyMetadataSchema,
  })
  .strict();
export type PolicyPackage = z.infer<typeof PolicyPackageSchema>;
