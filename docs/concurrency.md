# Concurrencia, caché y consistencia

## Cliente: un solo escritor, muchas revisiones

Zustand es el único estado de la política. Cada mutación (`updateScenario`, `loadPreset`, `resetToBaseline`, `setHorizon`) incrementa `revision`:

```ts
set((state) => ({ scenario: next, revision: state.revision + 1 }));
```

`useSimulationEngine` genera un `requestId` con la forma:

```text
<revision>:<secuencia>
```

El worker responde con el mismo `requestId`. Al recibir un resultado, el store compara la revisión:

```ts
setResult: (result, revision) => {
  if (revision !== get().revision) return; // run obsoleto
  ...
}
```

Los errores siguen la misma regla cuando traen `requestId`; un fallo de arranque sin revisión siempre se muestra. Esto evita que un error de una política antigua tape un resultado nuevo.

## Worker: cola serie

El worker no ejecuta simulaciones en paralelo. Encadena los mensajes:

```ts
queue = queue
  .then(() => dispatch(message))
  .catch((error) => post({ type: "error", ... }));
```

Consecuencias:

- `setScenario` siempre se aplica antes del `simulate` que le sigue en la cola.
- Nunca hay dos `ScenarioEngine` mutando el mismo `WasmSimulator`.
- Una simulación lenta no se cancela: se termina y su resultado se descarta si la revisión ya cambió.
- El horizonte está limitado a 80 trimestres (`SimulationRequest::validate`) para acotar el trabajo por mensaje.

Si en el futuro se necesita cancelación real, la vía es crear un segundo worker y terminarlo, no interrumpir Wasm a mitad de cálculo. La cola actual prioriza determinismo y simplicidad.

## Arranque y fallo

1. `init` carga el módulo Wasm y construye `WasmSimulator`.
2. `ready` dispara `setScenario` y la primera simulación.
3. Si el artefacto no existe, el worker devuelve `engine_panic` con la instrucción `pnpm wasm:build`.
4. Si Rust rechaza el documento, devuelve `validation_error` con la ruta del campo.
5. La UI conserva el último resultado válido y muestra el panel de error; no borra los gráficos.

## API: procesos sin estado

Cada réplica de la API es stateless. La concurrencia se resuelve en PostgreSQL:

- `UNIQUE (iso3, version)` y `UNIQUE (jurisdiction_id, policy_id, version)` convierten una escritura duplicada en `23505`.
- El repositorio traduce `23505` a `DocumentConflictException`; el middleware responde `409`.
- Los documentos son inmutables: no hay `UPDATE` que pueda perder una escritura concurrente.
- `NpgsqlDataSource` es singleton y usa el pool de conexiones de Npgsql.
- `checksum` y `config_fingerprint` permiten comparar documentos sin leer todo el historial.

No hay bloqueo optimista por `ETag` porque no hay actualizaciones parciales. Si se añade edición in-place, debe venir con `If-Match` y una columna de revisión.

## Caché Redis

`JsonCache` implementa cache-aside:

```text
GET country:{ISO3}:latest
  hit  -> devolver
  miss -> leer PostgreSQL -> SET con TTL -> devolver
```

- La clave se normaliza a mayúsculas.
- El TTL se configura con `Cache:CountryTtlSeconds` (300 s por defecto).
- Redis se configura con `--maxmemory 256mb --maxmemory-policy allkeys-lru`.
- Cualquier excepción de lectura o escritura se registra como warning y la petición continúa contra PostgreSQL.
- Si `ConnectionStrings:Redis` está vacío, se usa `AddDistributedMemoryCache()`; útil para desarrollo de una sola instancia.

Limitaciones conocidas:

- No hay single-flight: N peticiones simultáneas con la misma clave pueden generar N lecturas a PostgreSQL.
- No hay invalidación distribuida al insertar una versión nueva; la clave `latest` caduca por TTL. Una inserción actualiza la entrada con el nuevo documento, pero otra réplica puede servir la anterior hasta que expire.
- Para consistencia fuerte, leer siempre la versión exacta (`/versions/{version}`), que no usa caché.

## PostgreSQL

Índices relevantes:

```sql
CREATE UNIQUE INDEX ... ON countries (iso3, version);
CREATE INDEX countries_latest_idx ON countries (iso3, version DESC);
CREATE INDEX countries_profile_gin ON countries USING gin (profile jsonb_path_ops);
CREATE INDEX policies_jurisdiction_idx ON policies (jurisdiction_id, version DESC);
CREATE INDEX scenarios_country_idx ON scenarios (country_iso3, created_at DESC);
CREATE INDEX scenarios_fingerprint_idx ON scenarios (config_fingerprint)
    WHERE config_fingerprint IS NOT NULL;
```

`DISTINCT ON (iso3)` con `ORDER BY iso3, version DESC` resuelve la última versión por país usando `countries_latest_idx`.

Los límites de listado se recortan en servidor:

| Endpoint | Límite |
| --- | --- |
| `GET /api/countries?limit=` | 1..200 |
| `GET /api/countries/{iso3}/scenarios?limit=` | 1..100 |

## Consistencia del resultado

Un resultado es reproducible si coinciden:

- `countryVersion`
- `policyVersion`
- `engineVersion`
- `seed`
- `configFingerprint`

El fingerprint se calcula serializando `CountryProfile` y `PolicyPackage` con `serde_json` y aplicando FNV-1a de 64 bits. No es criptográfico; para integridad se usa el `checksum` SHA-256 de la API.

## Límites de recursos

- `SimulationRequest.horizonQuarters` ∈ `1..=80`.
- `ValidationContext` corta a 200 problemas.
- JSON de entrada con `MaxDepth = 128`.
- Redis con LRU y 256 MB.
- Wasm release con `opt-level = "z"`, LTO y `panic = "abort"`; el artefacto ronda los 546 KB.
- El worker mantiene un único `CountryProfile` y un único `PolicyPackage` parseados; no hay caché de resultados por escenario en el cliente.
