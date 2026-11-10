import { z } from "zod";
import { MacroStateSchema } from "./macro.js";
import { PolicyPackageSchema } from "./policy.js";
import {
  CanonicalIndicatorSchema,
  FrequencySchema,
  IsoDateSchema,
  RateSchema,
  UnitSchema,
  type Rate,
} from "./primitives.js";

/**
 * Nombres de los artefactos declarativos que el motor debe usar. Evita
 * heurísticas frágiles del tipo "el primer impuesto que parezca IRPF".
 */
export const FiscalAnchorsSchema = z
  .object({
    personalIncomeLaborSchedule: z.string().min(1),
    personalIncomeCapitalSchedule: z.string().min(1).nullable().optional(),
    socialContributionsScheme: z.string().min(1),
    corporateIncomeSchedule: z.string().min(1).nullable().optional(),
    consumptionTaxFallbackRate: RateSchema.default(0 as Rate),
  })
  .strict();
export type FiscalAnchors = z.output<typeof FiscalAnchorsSchema>;

export const CountryIdentitySchema = z
  .object({
    iso2: z.string().regex(/^[A-Z]{2}$/, "expected two uppercase ASCII letters"),
    iso3: z.string().regex(/^[A-Z]{3}$/, "expected three uppercase ASCII letters"),
    name: z.string().min(1),
    currency: z.string().regex(/^[A-Z]{3}$/, "expected ISO-4217 currency code"),
    /** Decimales de la moneda. Todos los `Money` del perfil están en esta unidad. */
    currencyMinorUnit: z.number().int().min(0).max(4),
    locale: z.string().min(1),
    timezone: z.string().min(1),
    incomeGroup: z.string().min(1).nullable().optional(),
  })
  .strict();
export type CountryIdentity = z.output<typeof CountryIdentitySchema>;

export const StructuralParametersSchema = z
  .object({
    laborSupplyElasticity: z.number().min(-5).max(5),
    capitalMobility: z.number().min(0).max(1),
    marginalPropensityToConsume: z.number().min(0).max(1),
    informalityShare: RateSchema,
    taxEvasionRate: RateSchema,
    nairu: RateSchema,
    inflationTarget: RateSchema,
    potentialGrowth: z.number().min(-0.2).max(0.5),
    fiscalMultiplier: z.number().min(-5).max(5),
    custom: z.record(z.number().finite()).default({}),
  })
  .strict();
export type StructuralParameters = z.output<typeof StructuralParametersSchema>;

export const DataTransformSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("identity") }).strict(),
  /** 3.2 -> 0.032. */
  z.object({ type: z.literal("percentToRate") }).strict(),
  z.object({ type: z.literal("multiplyBy"), factor: z.number().finite() }).strict(),
  z
    .object({
      type: z.literal("divideBy"),
      divisor: z.number().finite().refine((value) => value !== 0, "divisor must be non-zero"),
    })
    .strict(),
  z.object({ type: z.literal("deflate"), baseYear: z.number().int().min(1900).max(2200) }).strict(),
  /** Convierte una serie anual en trimestral repartiendo el valor. */
  z.object({ type: z.literal("annualToQuarterly") }).strict(),
]);
export type DataTransform = z.output<typeof DataTransformSchema>;

export const IndicatorBindingSchema = z
  .object({
    canonical: CanonicalIndicatorSchema,
    source: z.string().min(1),
    sourceIndicator: z.string().min(1),
    unit: UnitSchema,
    frequency: FrequencySchema,
    scale: z.number().finite().positive().default(1),
    transform: DataTransformSchema.default({ type: "identity" }),
    vintage: z.string().min(1).nullable().optional(),
  })
  .strict();
export type IndicatorBinding = z.output<typeof IndicatorBindingSchema>;

export const CountryProfileSchema = z
  .object({
    schemaVersion: z.string().min(1),
    country: CountryIdentitySchema,
    structural: StructuralParametersSchema,
    /**
     * Política vigente de referencia. El escenario se compara siempre contra
     * esta línea base, no contra una foto macro opaca.
     */
    baselinePolicy: PolicyPackageSchema,
    fiscalAnchors: FiscalAnchorsSchema,
    baseline: MacroStateSchema,
    dataBindings: z.array(IndicatorBindingSchema).default([]),
    version: z.number().int().positive(),
    effectiveFrom: IsoDateSchema,
    checksum: z.string().min(1).nullable().optional(),
  })
  .strict()
  .superRefine((country, ctx) => {
    const policy = country.baselinePolicy;
    const scheduleIds = new Set(policy.taxSystem.schedules.map((schedule) => schedule.id));
    const contributionIds = new Set(
      policy.taxSystem.contributions.map((scheme) => scheme.id),
    );

    const anchors = country.fiscalAnchors;
    if (!scheduleIds.has(anchors.personalIncomeLaborSchedule)) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["fiscalAnchors", "personalIncomeLaborSchedule"],
        message: `schedule \`${anchors.personalIncomeLaborSchedule}\` does not exist in baselinePolicy`,
      });
    }
    if (
      anchors.personalIncomeCapitalSchedule !== undefined &&
      anchors.personalIncomeCapitalSchedule !== null &&
      !scheduleIds.has(anchors.personalIncomeCapitalSchedule)
    ) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["fiscalAnchors", "personalIncomeCapitalSchedule"],
        message: `schedule \`${anchors.personalIncomeCapitalSchedule}\` does not exist in baselinePolicy`,
      });
    }
    if (
      anchors.corporateIncomeSchedule !== undefined &&
      anchors.corporateIncomeSchedule !== null &&
      !scheduleIds.has(anchors.corporateIncomeSchedule)
    ) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["fiscalAnchors", "corporateIncomeSchedule"],
        message: `schedule \`${anchors.corporateIncomeSchedule}\` does not exist in baselinePolicy`,
      });
    }
    if (!contributionIds.has(anchors.socialContributionsScheme)) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["fiscalAnchors", "socialContributionsScheme"],
        message: `contribution scheme \`${anchors.socialContributionsScheme}\` does not exist in baselinePolicy`,
      });
    }
  });
export type CountryProfile = z.output<typeof CountryProfileSchema>;
