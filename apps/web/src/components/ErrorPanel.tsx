import type { EngineError } from "@govsim/contracts";

export function ErrorPanel({ error }: { error: EngineError }): JSX.Element {
  return (
    <div className="error-panel" role="alert">
      <span className="eyebrow">Motor detenido</span>
      <h2>{error.code}</h2>
      <p>{error.message}</p>
      {error.scope ? <p className="muted">Ámbito: {error.scope}</p> : null}
      <pre>pnpm wasm:build</pre>
      <button type="button" onClick={() => window.location.reload()}>
        Reintentar
      </button>
    </div>
  );
}
