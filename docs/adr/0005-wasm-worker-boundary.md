# ADR 0005 — Frontera Wasm y worker con JSON serializado

- Estado: aceptado
- Fecha: 2025-01-01

## Contexto

El motor debe ejecutarse en el navegador sin bloquear la UI y sin duplicar contratos. Las opciones típicas son:

- Compilar a Wasm y usar `serde-wasm-bindgen` para devolver objetos JS.
- Devolver JSON serializado y parsearlo en el worker.
- Ejecutar el motor en el servidor.

## Decisión

1. El motor se compila a `wasm32-unknown-unknown` con `wasm-bindgen`.
2. La UI lo carga en un Web Worker de módulo.
3. `WasmSimulator` mantiene `CountryProfile` y `PolicyPackage` parseados en Rust.
4. Todos los cruces devuelven **strings JSON**, no objetos Wasm:

```ts
simulate(requestJson: string): string
validate_country(countryJson: string): string
```

5. Los errores son `JsValue` con un JSON serializado `{ code, message, ... }`.
6. El worker valida la salida con `SimulationResultSchema` antes de publicarla.

## Consecuencias

**Positivas**

- Un único contrato en la frontera: los esquemas Zod validan tanto el seed como el resultado.
- No se paga el coste de `serde-wasm-bindgen` ni se exponen tipos Rust.
- El worker puede cambiar de implementación (Wasm, API, mock) sin cambiar el contrato.
- La UI no se bloquea: el cálculo corre fuera del hilo principal.
- El handle evita deserializar el país en cada simulación.

**Negativas**

- Hay una serialización/deserialización adicional por simulación.
- Un error de parseo en Rust se convierte en string; el worker debe normalizarlo con `parseEngineError`.
- El artefacto Wasm debe construirse antes de arrancar la PWA; el fallo se muestra explícitamente.
- La cola del worker no cancela cálculos obsoletos: los termina y descarta.

## Contrato de error

```json
{
  "code": "validation_error",
  "message": "policy.taxSystem.schedules[0].layers[1].brackets[2].upTo: ...",
  "scope": "scenario",
  "line": 12,
  "column": 4
}
```

`code` ∈ `validation_error | overflow | not_found | invalid_expression | deserialization_error | engine_panic | protocol_error`.

## Alternativas descartadas

- **`serde-wasm-bindgen`:** acopla el contrato a la representación de Rust y duplica la validación.
- **Motor en servidor:** añade latencia y coste por interacción; impide el modo offline-first.
- **Wasm en el hilo principal:** bloquea la UI en horizontes largos.
- **`wasm-pack`:** el pipeline actual usa `wasm-bindgen` directamente para controlar el target y el output; no se descarta migrar si el flujo se simplifica.
