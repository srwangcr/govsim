import type { EngineStatus } from "../store/simulationStore.js";

const LABELS: Record<EngineStatus, string> = {
  booting: "Cargando motor",
  ready: "Motor listo",
  simulating: "Simulando",
  error: "Error del motor",
};

export function StatusPill({ status }: { status: EngineStatus }): JSX.Element {
  return (
    <span className={`status-pill status-${status}`}>
      <span className="status-dot" aria-hidden="true" />
      {LABELS[status]}
    </span>
  );
}
