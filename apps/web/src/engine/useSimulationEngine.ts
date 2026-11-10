import { useCallback, useEffect, useRef } from "react";
import type { SimulationRequest, WorkerRequest, WorkerResponse } from "@govsim/contracts";
import { useSimulationStore } from "../store/simulationStore.js";

function revisionFromRequestId(requestId: string | undefined): number | undefined {
  if (!requestId) return undefined;
  const revision = Number.parseInt(requestId.split(":")[0] ?? "", 10);
  return Number.isFinite(revision) ? revision : undefined;
}

/**
 * Puente React ↔ Web Worker ↔ Wasm. El worker mantiene el `CountryProfile`
 * parseado y el `PolicyPackage` vigente; React solo envía deltas de política.
 */
export function useSimulationEngine(): void {
  const workerRef = useRef<Worker | null>(null);
  const readyRef = useRef(false);
  const requestSeq = useRef(0);

  const setStatus = useSimulationStore((state) => state.setStatus);
  const setResult = useSimulationStore((state) => state.setResult);
  const setError = useSimulationStore((state) => state.setError);
  const scenario = useSimulationStore((state) => state.scenario);
  const horizonQuarters = useSimulationStore((state) => state.horizonQuarters);
  const revision = useSimulationStore((state) => state.revision);

  const simulateNow = useCallback(() => {
    const worker = workerRef.current;
    if (!worker || !readyRef.current) return;

    const state = useSimulationStore.getState();
    const request: SimulationRequest = {
      scenarioId: state.scenario.id,
      horizonQuarters: state.horizonQuarters,
      seed: 0,
    };
    const requestId = `${state.revision}:${++requestSeq.current}`;
    const message: WorkerRequest = { type: "simulate", requestId, request };
    state.setStatus("simulating");
    worker.postMessage(message);
  }, []);

  useEffect(() => {
    const worker = new Worker(new URL("./simulation.worker.ts", import.meta.url), {
      type: "module",
    });
    workerRef.current = worker;
    readyRef.current = false;

    const onMessage = (event: MessageEvent<WorkerResponse>): void => {
      const message = event.data;
      switch (message.type) {
        case "ready":
          readyRef.current = true;
          setStatus("ready");
          worker.postMessage({
            type: "setScenario",
            scenario: useSimulationStore.getState().scenario,
          } satisfies WorkerRequest);
          simulateNow();
          return;
        case "result": {
          setResult(message.result, revisionFromRequestId(message.requestId) ?? -1);
          return;
        }
        case "error":
          setError(message.error, revisionFromRequestId(message.requestId));
          return;
      }
    };

    worker.onmessage = onMessage;
    worker.onerror = (event) => {
      setError({
        code: "engine_panic",
        message: event.message || "worker crashed",
      });
    };

    const state = useSimulationStore.getState();
    setStatus("booting");
    worker.postMessage({ type: "init", country: state.country, scenario: state.scenario });

    return () => {
      worker.postMessage({ type: "dispose" } satisfies WorkerRequest);
      worker.terminate();
      workerRef.current = null;
      readyRef.current = false;
    };
  }, [setError, setResult, setStatus, simulateNow]);

  useEffect(() => {
    if (!readyRef.current) return;
    const worker = workerRef.current;
    if (!worker) return;
    worker.postMessage({ type: "setScenario", scenario } satisfies WorkerRequest);
    simulateNow();
  }, [scenario, horizonQuarters, revision, simulateNow]);
}
