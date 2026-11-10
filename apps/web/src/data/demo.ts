import {
  CountryProfileSchema,
  type CountryProfile,
  type Money,
  type PolicyPackage,
  type Rate,
} from "@govsim/contracts";
import spainSeed from "../../../../db/seeds/spain.es.json";

/**
 * Perfil de demostración empaquetado con la PWA. En producción el perfil llega
 * desde PostgreSQL (`GET /api/countries/:iso3/versions/:version`) y este módulo
 * solo actúa como fallback offline-first.
 *
 * La validación se ejecuta al cargar el módulo: un seed inválido rompe el build
 * o el arranque, nunca llega al motor Wasm.
 */
export const demoCountry: CountryProfile = CountryProfileSchema.parse(spainSeed);

export function clonePolicy(policy: PolicyPackage): PolicyPackage {
  return structuredClone(policy);
}

/**
 * Reforma de ejemplo para que la primera pantalla no sea una línea base contra
 * sí misma. Es deliberadamente modesta y declarativa: ningún parámetro está
 * codificado en el motor.
 */
export function createDemoScenario(base: PolicyPackage): PolicyPackage {
  const scenario = clonePolicy(base);
  scenario.id = `${base.id}-reform-demo`;
  scenario.label = "Reforma de ejemplo";
  scenario.axis = "custom";
  scenario.version = base.version + 1;
  scenario.metadata = {
    ...scenario.metadata,
    createdAt: "2025-01-01",
    author: "GovSim",
    description: "Escenario ilustrativo: refuerzo de la red familiar y del seguro de desempleo.",
    tags: ["reforma", "demo"],
    parentVersion: base.version,
  };

  scenario.labor.minimumWage = Math.round(base.labor.minimumWage * 1.03) as Money;
  scenario.labor.unemploymentBenefit.replacementRate = Math.min(
    1,
    base.labor.unemploymentBenefit.replacementRate + 0.05,
  ) as Rate;

  const family = scenario.transfers.find((transfer) => transfer.id === "child_benefit");
  if (family && family.amount.type === "perDependent") {
    family.amount.amount = Math.round(family.amount.amount * 1.5) as Money;
  }

  return scenario;
}
