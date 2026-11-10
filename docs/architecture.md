# Arquitectura

## Límites

| Componente | Responsabilidad | No hace |
| --- | --- | --- |
| `policy-core` | Tipos canónicos, dinero, tasas, expresiones, validación profunda | No conoce HTTP, base de datos ni país concreto |
| `fiscal-engine` | Simulación pareada, microsimulación por cohortes, proyección, calibración | No parsea JSON del mundo exterior |
| `data-pipeline` | Traduce fuentes externas al vocabulario canónico | No decide política fiscal |
| `wasm-bindings` | Frontera JSON ↔ Rust para el worker | No contiene reglas de negocio |
| `packages/contracts` | Contratos Zod y tipos TypeScript | No implementa cálculo fiscal |
| `apps/web` | Estado de UI, edición, gráficos, worker | No simula en el hilo principal |
| `apps/api` | Validación de entrada, versionado, persistencia, caché | No ejecuta el motor |
| PostgreSQL | Documentos JSONB, histórico e índices | No es la definición de campos |

La regla de dependencia es unidireccional:

```text
contracts (TS) ──► web
policy-core ◄── fiscal-engine ◄── wasm-bindings
      ▲
data-pipeline
```

`policy-core` no depende de ningún otro crate del workspace. La API .NET replica las invariantes de entrada, no las de cálculo: la fuente de verdad numérica sigue siendo Rust.

## Flujo de una simulación

1. La PWA valida el seed con `CountryProfileSchema` al cargar `apps/web/src/data/demo.ts`. Un documento inválido rompe el arranque.
2. `useSimulationEngine` crea un `Worker` de módulo y envía `init` con país y escenario.
3. El worker importa `/engine/pkg/govsim_wasm.js`, ejecuta `validate_country` y construye `WasmSimulator`.
4. Cada cambio de política incrementa `revision` en Zustand y envía `setScenario` + `simulate`.
5. El worker procesa los mensajes en una cola serie (`queue = queue.then(...)`), de modo que un `simulate` nunca pisa el estado de otro.
6. Rust valida el `PolicyPackage`, comprueba que existan los anclajes fiscales y ejecuta `ScenarioEngine::simulate`.
7. El resultado se serializa como string JSON, se valida con `SimulationResultSchema` y se publica al hilo principal.
8. Zustand descarta resultados cuya `revision` no coincide con la actual.

## Simulación pareada

`ScenarioEngine::simulate` recibe un `CountryProfile` y un `PolicyPackage` y produce dos series:

- `baseline`: política base del país.
- `scenario`: paquete propuesto.

Ambas parten del mismo `MacroState` (`baseline_override` o `country.baseline`), el mismo horizonte y el mismo seed. La calibración residual se calcula una sola vez:

```text
residual_revenue     = published_revenue     - modeled_baseline_revenue
residual_expenditure = published_expenditure - modeled_baseline_expenditure
```

Los residuales cubren tributos y gastos que el microsimulador no modela (tasas, royalties, hidrocarburos, etc.). Se aplican a ambos brazos en cada trimestre. Si el modelo supera la foto publicada, el residual se recorta a cero y se emite un warning; nunca se fuerza un resultado negativo.

La diferencia entre ambos brazos se atribuye a la política. El impulso fiscal del trimestre (`Δgasto - Δingresos`) alimenta únicamente la proyección del escenario, no la línea base.

## Microsimulación

`run_period` trabaja sobre cohortes representativas, no sobre hogares individuales:

- Aplica cotizaciones sociales, impuesto sobre la renta del trabajo y del capital, deducciones, créditos y tramos.
- Calcula IVA/consumo por categoría con `consumptionTaxFallbackRate` cuando falta una tasa explícita.
- Aplica transferencias con elegibilidad, importe fijo, por dependiente o expresión, y phase-out.
- Calcula gasto público prorrateado por trimestre.
- Produce posiciones por cohorte y un Gini ponderado.
- Suma los ingresos por fuente y los gastos por bloque para el snapshot.

El motor no busca contribuyentes por nombre de impuesto. Usa `FiscalAnchors` del perfil:

```json
{
  "personalIncomeLaborSchedule": "personal_income_labor",
  "personalIncomeCapitalSchedule": "personal_income_capital",
  "socialContributionsScheme": "social_security_general",
  "consumptionTaxFallbackRate": 0.21
}
```

Un escenario que no conserve esos identificadores falla con `not_found` antes de calcular.

## Proyección

`advance_state` actualiza el estado macro por trimestre a partir de:

- Crecimiento potencial y cierre gradual de la brecha de output.
- Inflación, NAIRU y curva de Phillips configurada.
- Multiplicador fiscal del perfil estructural aplicado al impulso del escenario.
- Regla fiscal (`deficitCap`, `debtTarget`, `expenditureGrowthCap`) declarada en la política.
- Deuda de cierre: deuda inicial + gasto - ingreso, con suelo cero.

El PIB del snapshot es trimestral. `debtToGdp` anualiza el denominador (`gdpNominal × 4`) para que el ratio sea comparable con la fuente oficial. Por eso el campo puede superar 1 sin ser inválido.

## Contrato Wasm

`WasmSimulator` mantiene el país y el escenario parseados para no deserializar en cada simulación:

```ts
new WasmSimulator(countryJson, scenarioJson)
simulate(requestJson): string
set_scenario(scenarioJson): void
scenario_id(): string
free(): void
```

Los errores se devuelven como `JsValue` que contiene un JSON serializado:

```json
{ "code": "validation_error", "message": "policy.taxSystem..." }
```

Se evita `serde-wasm-bindgen` a propósito: un único string JSON mantiene el contrato del worker estable y compatible con los esquemas Zod.

## Persistencia

```text
countries   (iso3, version)          ── perfil país inmutable
policies    (jurisdiction, policy, version) ── paquete reutilizable
scenarios   (country_iso3, created_at) ── política + resultado opcional
data_imports(source, dataset, vintage, checksum) ── trazabilidad
```

- `profile`, `policy` y `result` son `jsonb`.
- Los índices GIN con `jsonb_path_ops` permiten consultas por rutas internas.
- `checksum` es SHA-256 del JSON, calculado por `Checksum` en la API y por `pgcrypto` en el seed.
- `config_fingerprint` es FNV-1a de 64 bits de país + política, calculado por el motor.
- Las escrituras duplicadas se traducen de `23505` a `DocumentConflictException` y la API responde `409`.
- El snapshot de política se copia en `scenarios` para que el histórico no cambie si se reescribe el paquete original.

## Seguridad y errores

- La API usa `NpgsqlParameter` con tipo `Jsonb`; no interpola JSON en SQL.
- Los endpoints aceptan JSON con profundidad máxima 128 y devuelven `problem+json` con rutas y códigos.
- El pipeline corta a los 200 problemas para no amplificar documentos maliciosos.
- `Expr` es un AST cerrado: no hay `eval`, no hay acceso a sistema, no hay funciones arbitrarias.
- El worker no recibe código del usuario, solo documentos validados.
- CORS se limita a orígenes configurados (`Cors:AllowedOrigins`).
- Redis es opcional: un fallo de caché se registra y la API sigue leyendo de PostgreSQL.

## Decisiones aplazadas

- Ejecución del motor en servidor para trabajos batch, comparación masiva o verificación del `result` enviado por el cliente. Hoy la API guarda el resultado como snapshot y no lo recalcula.
- Autenticación y autorización; el scaffolding actual asume un despliegue de confianza.
- Versionado de la API por URL (`/v2`); hoy los documentos se versionan, la ruta no.
- Migraciones incrementales; `0001_init.sql` es la línea base.
- Invalidación distribuida de la caché `latest` y single-flight para evitar estampidas.
