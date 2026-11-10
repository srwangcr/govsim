import {
  SimulationResultSchema,
  parseEngineError,
  type SimulationRequest,
  type WorkerRequest,
  type WorkerResponse,
} from "@govsim/contracts";

interface WasmSimulatorHandle {
  simulate(requestJson: string): string;
  set_scenario(scenarioJson: string): void;
  scenario_id(): string;
  free(): void;
}

interface WasmModule {
  default: (input?: unknown) => Promise<unknown>;
  WasmSimulator: new (countryJson: string, scenarioJson: string) => WasmSimulatorHandle;
  validate_country(countryJson: string): string;
}

const scope = self as unknown as DedicatedWorkerGlobalScope;

let engine: WasmSimulatorHandle | null = null;
let queue: Promise<void> = Promise.resolve();

function post(message: WorkerResponse): void {
  scope.postMessage(message);
}

async function loadWasm(): Promise<WasmModule> {
  const url = new URL("/engine/pkg/govsim_wasm.js", scope.location.origin).href;
  try {
    const module = (await import(/* @vite-ignore */ url)) as WasmModule;
    await module.default();
    return module;
  } catch (error) {
    throw {
      code: "engine_panic",
      message:
        "No se pudo cargar el motor Wasm. Ejecuta `pnpm wasm:build` y recarga la aplicación.",
      cause: error instanceof Error ? error.message : String(error),
    } satisfies Record<string, unknown>;
  }
}

async function handleInit(country: WorkerRequest & { type: "init" }): Promise<void> {
  if (engine) {
    engine.free();
    engine = null;
  }

  const module = await loadWasm();
  const countryJson = JSON.stringify(country.country);
  const scenarioJson = JSON.stringify(country.scenario);

  // El binding valida el perfil y devuelve un informe; si el seed es inválido
  // el error llega antes de construir el simulador.
  module.validate_country(countryJson);
  engine = new module.WasmSimulator(countryJson, scenarioJson);

  post({
    type: "ready",
    countryVersion: country.country.version,
    scenarioId: engine.scenario_id(),
  });
}

async function handleSetScenario(scenario: PolicyPackageJson): Promise<void> {
  if (!engine) throw { code: "protocol_error", message: "worker not initialized" };
  engine.set_scenario(JSON.stringify(scenario));
}

type PolicyPackageJson = Extract<WorkerRequest, { type: "setScenario" }>["scenario"];

async function handleSimulate(
  requestId: string,
  request: SimulationRequest,
): Promise<void> {
  if (!engine) throw { code: "protocol_error", message: "worker not initialized" };
  const raw = engine.simulate(JSON.stringify(request));
  const result = SimulationResultSchema.parse(JSON.parse(raw));
  post({ type: "result", requestId, result });
}

async function dispatch(message: WorkerRequest): Promise<void> {
  switch (message.type) {
    case "init":
      await handleInit(message);
      return;
    case "setScenario":
      await handleSetScenario(message.scenario);
      return;
    case "simulate":
      await handleSimulate(message.requestId, message.request);
      return;
    case "dispose":
      engine?.free();
      engine = null;
      scope.close();
      return;
  }
}

scope.onmessage = (event: MessageEvent<WorkerRequest>) => {
  const message = event.data;
  queue = queue
    .then(() => dispatch(message))
    .catch((error: unknown) => {
      const requestId = message.type === "simulate" ? message.requestId : undefined;
      post({
        type: "error",
        ...(requestId ? { requestId } : {}),
        error: parseEngineError(error),
      });
    });
};
