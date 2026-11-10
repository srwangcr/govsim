import { z } from "zod";
import type { CountryProfile } from "./country.js";
import type { PolicyPackage } from "./policy.js";
import type { SimulationRequest, SimulationResult } from "./simulation.js";

/**
 * Los bindings Wasm devuelven el error como un string JSON en `JsValue`.
 * Este esquema es el único contrato que cruza esa frontera.
 */
export const EngineErrorSchema = z
  .object({
    code: z.enum([
      "validation_error",
      "overflow",
      "not_found",
      "invalid_expression",
      "deserialization_error",
      "engine_panic",
      "protocol_error",
    ]),
    message: z.string(),
    scope: z.string().optional(),
    line: z.number().int().optional(),
    column: z.number().int().optional(),
  })
  .passthrough();
export type EngineError = z.output<typeof EngineErrorSchema>;

export const ValidationReportSchema = z
  .object({
    ok: z.literal(true),
    iso3: z.string().length(3).optional(),
    id: z.string().optional(),
    version: z.number().int().optional(),
    schemaVersion: z.string().optional(),
  })
  .passthrough();
export type ValidationReport = z.output<typeof ValidationReportSchema>;

export function parseEngineError(raw: unknown): EngineError {
  if (raw instanceof Error) {
    return { code: "engine_panic", message: raw.message };
  }
  if (typeof raw === "string") {
    try {
      const parsed = EngineErrorSchema.safeParse(JSON.parse(raw));
      if (parsed.success) return parsed.data;
    } catch {
      // El binding puede lanzar un string plano cuando el Wasm no arrancó.
    }
    return { code: "engine_panic", message: raw };
  }
  const parsed = EngineErrorSchema.safeParse(raw);
  if (parsed.success) return parsed.data;
  return { code: "protocol_error", message: "unrecognized engine error payload" };
}

export type WorkerRequest =
  | {
      type: "init";
      country: CountryProfile;
      scenario: PolicyPackage;
    }
  | {
      type: "setScenario";
      scenario: PolicyPackage;
    }
  | {
      type: "simulate";
      requestId: string;
      request: SimulationRequest;
    }
  | {
      type: "dispose";
    };

export type WorkerResponse =
  | {
      type: "ready";
      countryVersion: number;
      scenarioId: string;
    }
  | {
      type: "result";
      requestId: string;
      result: SimulationResult;
    }
  | {
      type: "error";
      requestId?: string;
      error: EngineError;
    };
