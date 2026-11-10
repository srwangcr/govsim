import { describe, expect, it } from "vitest";

import costaRica from "../../../db/seeds/costa-rica.cr.json";
import spain from "../../../db/seeds/spain.es.json";
import {
  CountryProfileSchema,
  MoneySchema,
  PolicyPackageSchema,
  RateSchema,
  SimulationRequestSchema,
} from "./index.js";

describe("seed contracts", () => {
  it.each([
    ["España", spain, "ESP"],
    ["Costa Rica", costaRica, "CRI"],
  ])("parsea el perfil de %s", (_name, seed, iso3) => {
    const parsed = CountryProfileSchema.parse(seed);
    expect(parsed.country.iso3).toBe(iso3);
    expect(parsed.version).toBeGreaterThan(0);
    expect(parsed.baselinePolicy.id).not.toHaveLength(0);
  });

  it("acepta el paquete de política base como documento independiente", () => {
    const policy = PolicyPackageSchema.parse(spain.baselinePolicy);
    expect(policy.jurisdictionId).toBe("ESP");
    expect(policy.taxSystem.schedules.length).toBeGreaterThan(0);
  });

  it("rechaza un anclaje fiscal que no existe en la política base", () => {
    const broken = structuredClone(spain);
    broken.fiscalAnchors.personalIncomeLaborSchedule = "missing_schedule";

    const result = CountryProfileSchema.safeParse(broken);
    expect(result.success).toBe(false);
    if (result.success) return;

    expect(result.error.issues).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          path: ["fiscalAnchors", "personalIncomeLaborSchedule"],
          message: expect.stringContaining("missing_schedule"),
        }),
      ]),
    );
  });

  it("rechaza campos desconocidos en el perfil", () => {
    const result = CountryProfileSchema.safeParse({
      ...spain,
      unexpected: true,
    });
    expect(result.success).toBe(false);
  });
});

describe("primitivas monetarias", () => {
  it("acepta una tasa como fracción y rechaza un porcentaje", () => {
    expect(RateSchema.parse(0.21)).toBe(0.21);
    expect(RateSchema.safeParse(21).success).toBe(false);
    expect(RateSchema.safeParse(-0.01).success).toBe(false);
  });

  it("solo acepta importes enteros en unidad menor", () => {
    expect(MoneySchema.parse(160_000_000_000_000)).toBe(160_000_000_000_000);
    expect(MoneySchema.safeParse(1.5).success).toBe(false);
    expect(MoneySchema.safeParse("100").success).toBe(false);
  });
});

describe("solicitud de simulación", () => {
  it("aplica horizonte y seed por defecto", () => {
    const request = SimulationRequestSchema.parse({ scenarioId: "es-reform" });
    expect(request.horizonQuarters).toBe(20);
    expect(request.seed).toBe(0);
  });

  it("rechaza horizontes fuera de rango", () => {
    expect(
      SimulationRequestSchema.safeParse({ scenarioId: "x", horizonQuarters: 0 }).success,
    ).toBe(false);
    expect(
      SimulationRequestSchema.safeParse({ scenarioId: "x", horizonQuarters: 81 }).success,
    ).toBe(false);
  });
});
