# GovSim

Simulador de escenarios de política pública agnóstico del país. El motor no contiene reglas fiscales nacionales: toda la fiscalidad, la macroeconomía de partida y los anclajes de cálculo llegan en documentos JSON versionados.

El repositorio entrega el vertical completo:

- **Motor Rust** compilado a WebAssembly y ejecutado en un Web Worker.
- **Contratos TypeScript** con Zod como única definición compartida del documento país, la política y el resultado.
- **PWA React 18 + Vite + Zustand + ECharts** para editar política y comparar línea base contra escenario.
- **API .NET 8** para validar y persistir perfiles país, paquetes de política y escenarios en PostgreSQL JSONB.
- **PostgreSQL 16 + Redis 7** con migraciones, índices GIN y caché opcional.
- **Stack Docker Compose** con build del Wasm, API, base de datos, seed y Nginx.

## Principios

1. **Cero reglas nacionales en código.** El motor solo entiende `TaxSchedule`, `TaxLayer`, `Bracket`, `Deduction`, `Credit`, `ContributionScheme`, `TransferProgram`, `SpendingLine` y expresiones declarativas.
2. **El JSON es la fuente de verdad.** PostgreSQL guarda el documento completo en JSONB; las columnas extraídas (`iso3`, `version`, `checksum`, etc.) son índices de consulta, nunca la definición.
3. **Comparación pareada.** Cada simulación ejecuta línea base y escenario desde la misma foto macro, el mismo período y la misma calibración residual. La diferencia se atribuye a la política.
4. **Dinero exacto.** Todos los importes son `i64` en la unidad menor de la moneda del país (`currencyMinorUnit`). Las tasas son fracciones decimales (`0.21`, no `21`).
5. **Reproducibilidad.** Todo resultado expone `countryVersion`, `policyVersion`, `engineVersion` y `configFingerprint`.

## Arquitectura

```text
┌──────────────────────────── Navegador ────────────────────────────┐
│ React 18 + Zustand                                                │
│   │ estado de política + revisión monótona                        │
│   ▼                                                               │
│ Web Worker (cola serie)                                           │
│   │ importa /engine/pkg/govsim_wasm.js                            │
│   ▼                                                               │
│ Wasm: CountryProfile + PolicyPackage → paired simulation           │
└───────────────────────────────────────────────────────────────────┘
              │ GET/POST documentos             ▲ resultados cacheados
              ▼                                 │
┌──────────────────────────── API .NET 8 ───────┴───────────────────┐
│ Minimal API + pipeline de validación por estrategias              │
│   Schema → FiscalAnchors → RateRange → TaxBracket → Macro         │
│   │                                                               │
│   ├── PostgreSQL 16: countries / policies / scenarios / imports   │
│   └── Redis 7 (opcional): caché JSON con degradación a Postgres   │
└───────────────────────────────────────────────────────────────────┘
```

El motor corre en el cliente. La API no simula: valida, versiona y sirve documentos. Esto mantiene el coste de cálculo fuera del servidor y permite operar la PWA con el seed empaquetado cuando la API no está disponible.

## Estructura

```text
apps/
  api/GovSim.Api/          Minimal API .NET 8
  web/                     React + Vite + Wasm worker
db/
  migrations/0001_init.sql Esquema JSONB, constraints e índices GIN
  seeds/                   Perfiles completos España y Costa Rica
  seeds/seed.sql           Carga idempotente de perfiles y políticas
engine/crates/
  policy-core/             Tipos, dinero, tasas, Expr, validación
  fiscal-engine/           Simulación pareada, microsimulación, proyección
  data-pipeline/           Normalización de fuentes externas
  wasm-bindings/           Contrato Wasm
packages/contracts/        Esquemas Zod y tipos TypeScript
infra/                     Docker Compose y Nginx
docs/                      Arquitectura, pipeline, concurrencia, ADRs
```

## Requisitos

- Node.js >= 20.11 y npm >= 10, o pnpm 9.
- Rust estable >= 1.80 con el target `wasm32-unknown-unknown`.
- `wasm-bindgen-cli` 0.2.127.
- .NET SDK 8 para la API.
- PostgreSQL 16 y Redis 7, o Docker Compose.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.127 --locked
```

## Arranque local

```bash
# 1. Dependencias JavaScript (pnpm recomendado; existe pnpm-lock.yaml)
npx --yes pnpm@9.15.0 install

# 2. Motor Wasm
npx --yes pnpm@9.15.0 wasm:build
# Si wasm-bindgen no está en PATH:
#   ~/.cargo/bin/wasm-bindgen --target web \
#     --out-dir apps/web/public/engine/pkg \
#     target/wasm32-unknown-unknown/release/govsim_wasm.wasm

# 3. PWA en http://localhost:5173
npx --yes pnpm@9.15.0 dev
```

La PWA arranca con el seed de España empaquetado y ejecuta una reforma de ejemplo. El worker carga `/engine/pkg/govsim_wasm.js`; si el artefacto no existe, la UI muestra un error explícito con la instrucción de build, no falla en silencio.

En producción se registra `public/sw.js`: cachea el shell, los assets con hash, los iconos y el manifiesto. Las rutas `/api/` y `/health/` nunca se cachean; `/engine/` usa red primero y caché como fallback. El modo offline sirve el shell y el último motor descargado.

Para levantar también la API y la base de datos:

```bash
# Terminal 1: PostgreSQL + Redis
docker compose -f infra/docker-compose.yml up postgres redis -d

# Terminal 2: migración y seed
export DATABASE_URL='postgres://govsim:govsim@localhost:5432/govsim'
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/migrations/0001_init.sql
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/seeds/seed.sql

# Terminal 3: API en http://localhost:5080 (Swagger en /swagger)
npx --yes pnpm@9.15.0 api:dev
```

Vite redirige `/api` a `http://localhost:5080`.

## Stack completo con Docker

```bash
docker compose -f infra/docker-compose.yml up --build
```

| Servicio | URL / puerto | Notas |
| --- | --- | --- |
| Web | http://localhost:8088 | Nginx sirve la PWA y proxya `/api` |
| API | http://localhost:5080 | Swagger solo en Development |
| PostgreSQL | localhost:5432 | `govsim/govsim`, volumen `pgdata` |
| Redis | localhost:6379 | LRU, 256 MB, AOF |
| `db-seed` | — | Ejecuta `db/seeds/seed.sql` una vez |

El build de la imagen web compila el Wasm en una etapa Rust y copia el resultado a `apps/web/public/engine/pkg`. No se necesita Rust en la máquina anfitriona para usar Compose.

## Scripts

| Comando | Efecto |
| --- | --- |
| `pnpm dev` | Vite en modo desarrollo |
| `pnpm build` | Build de todos los paquetes con script `build` |
| `pnpm typecheck` | `tsc --noEmit` en contratos y web |
| `pnpm test` | Tests Vitest de los contratos y seeds |
| `pnpm engine:test` | `cargo test --workspace` |
| `pnpm engine:check` | `cargo check --workspace --all-targets` |
| `pnpm wasm:build` | Compila y ejecuta `wasm-bindgen` sobre el artefacto release |
| `pnpm api:dev` | `dotnet watch` de la API |
| `pnpm api:build` | Build Release de la API |
| `pnpm db:migrate` | Migración con `psql` sobre `DATABASE_URL` |
| `pnpm db:seed` | Seed idempotente con `psql` |
| `pnpm stack:up` / `stack:down` | Ciclo de vida de Docker Compose |

## API

Todas las respuestas usan `camelCase`. Los errores de validación devuelven `400` con `application/problem+json`; los conflictos de unicidad, `409`; los documentos ausentes, `404`.

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/health/live` | Liveness |
| `GET` | `/health/ready` | Comprueba PostgreSQL y Redis |
| `GET` | `/api/countries?limit=50` | Última versión por `iso3` |
| `GET` | `/api/countries/{iso3}/latest` | Perfil completo (cacheado) |
| `GET` | `/api/countries/{iso3}/versions/{version}` | Versión exacta |
| `POST` | `/api/countries` | Valida e inserta un perfil país |
| `POST` | `/api/policies/validate` | Valida un `PolicyPackage` sin persistir |
| `POST` | `/api/policies` | Valida e inserta un paquete |
| `GET` | `/api/policies/{jurisdictionId}/latest` | Última política de la jurisdicción |
| `GET` | `/api/policies/{jurisdictionId}/{policyId}/{version}` | Versión exacta |
| `GET` | `/api/countries/{iso3}/scenarios?limit=20` | Escenarios guardados |
| `POST` | `/api/countries/{iso3}/scenarios` | Guarda política y, opcionalmente, resultado y fingerprint |

Ejemplo de escenario:

```json
{
  "policy": { "schemaVersion": "1.0.0", "id": "es-reform", "version": 2, "...": "..." },
  "result": { "scenarioId": "es-reform", "...": "..." },
  "configFingerprint": "a1b2c3d4e5f60708"
}
```

## Contratos y convenciones

- **`Money`**: entero JSON en unidad menor. `160000000000000` con `currencyMinorUnit: 2` son 1,6 billones de euros.
- **`Rate`**: fracción decimal JSON. `0.21` es 21 %. El motor la convierte a puntos básicos (`u32`, 1 bp = 0,01 %) para aplicar tramos sin error flotante.
- **Períodos**: `{ "year": 2025, "quarter": 1 }`. La simulación avanza en trimestres.
- **Deuda/PIB**: la deuda es stock de cierre y el PIB del snapshot es trimestral; el ratio anualiza el denominador (`GDP × 4`).
- **`configFingerprint`**: FNV-1a de 64 bits sobre la serialización determinista de país + política. No es un hash criptográfico; sirve para detectar recomputaciones y cachear.
- **`checksum`**: SHA-256 del JSON, calculado por la API al persistir y por el seed con `pgcrypto`.

Los contratos Zod viven en `packages/contracts/src` y son la referencia de campos, enums y rangos. El motor Rust impone las invariantes profundas (tramos ordenados, expresiones seguras, anclajes existentes).

## Datos de ejemplo

| Seed | País | Moneda | Escalas |
| --- | --- | --- | --- |
| `db/seeds/spain.es.json` | España | EUR, 2 decimales | `personal_income_labor`, `personal_income_capital`, `social_security_general` |
| `db/seeds/costa-rica.cr.json` | Costa Rica | CRC, 2 decimales | `renta_trabajo`, `renta_capital`, `ccss` |

Los valores macro son ilustrativos y están documentados como tales en la UI. No reproducen la normativa vigente ni constituyen asesoramiento fiscal.

## Documentación

- [Ejecución en CachyOS](documentacion.md)
- [Arquitectura](docs/architecture.md)
- [Pipeline de datos](docs/data-pipeline.md)
- [Versionado de esquemas](docs/schema-versioning.md)
- [Concurrencia y caché](docs/concurrency.md)
- [Runbook local](docs/runbooks/local-stack.md)
- ADRs: [motor agnóstico](docs/adr/0001-country-agnostic-engine.md), [dinero y tasas](docs/adr/0002-money-and-rates.md), [simulación pareada](docs/adr/0003-paired-simulation.md), [JSONB versionado](docs/adr/0004-jsonb-documents.md), [frontera Wasm](docs/adr/0005-wasm-worker-boundary.md)

## Verificación

```bash
cargo test --workspace --offline       # unitarios + smoke España
npx --yes pnpm@9.15.0 typecheck        # contratos + web
npx --yes pnpm@9.15.0 build            # web de producción
dotnet build apps/api/GovSim.Api -c Release
```

Estado de la última pasada:

| Comprobación | Resultado |
| --- | --- |
| `cargo test --workspace --offline` | OK, 12 tests (2 con snapshots públicos verificados) |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK |
| `cargo fmt --all -- --check` | OK |
| `pnpm test` | OK, 9 tests de contratos y seeds |
| `pnpm typecheck` | OK |
| `pnpm build` | OK, 620 módulos |
| Runtime PWA (Chromium headless) | `MOTOR LISTO`, 6 KPIs, 2 gráficos, 0 errores de consola |
| Service worker | Registrado y `activated` |
| `dotnet build -c Release` | OK, 0 warnings / 0 errores |
| `dotnet format --verify-no-changes` | OK |
| `dotnet run` sin variables | OK, launch profile en `http://localhost:5080` |
| API `/health/live` y `/swagger` | OK |
| API `/health/ready` sin PostgreSQL | 503 `degraded`, esperado |
| `POST /api/policies/validate` | 200 válido, 400 con ruta de campo |
| Parseo SQL con `pglast` | OK (migración y seed) |
| Migración + `data/imports/*.sql` en PostgreSQL 16 (contenedor temporal) | OK, 4 filas en `data_imports` |
| Snapshots públicos verificados (`--check`) | OK, ESP y CRI |

Pendiente de verificar en un host con PostgreSQL/Docker: build de las imágenes, `docker compose up`, ejecución real de la migración y el seed, y pruebas de integración de la API contra la base. Consulta [docs/runbooks/local-stack.md](docs/runbooks/local-stack.md).

## Hoja de ruta de madurez tecnológica (TRL 4 -> TRL 9)

Estado actual: **TRL 6 demostrado localmente en el núcleo de ingesta/calibración** (motor Rust/Wasm, contratos Zod, API .NET 8 y PWA validados en desarrollo; snapshots públicos verificados y calibración residual reproducible). La validación integral del stack en Docker sigue pendiente; ver [docs/trl6-evidence.md](docs/trl6-evidence.md).

- [x] **TRL 4 — Validación de componentes en laboratorio:** Motor fiscal pareado en Rust (`policy-core`, `fiscal-engine`), compilación Wasm en Web Worker, contratos Zod, API .NET 8 con PostgreSQL JSONB/Redis y PWA React con gráficos ECharts.
- [ ] **TRL 5 — Validación de stack integrado en entorno relevante:** Ejecutar suite completa sobre Docker Compose (PostgreSQL 16 + Redis 7 + Nginx), validar migraciones SQL, seeds reales y pruebas de integración end-to-end de la API contra base de datos.
- [x] **TRL 6 — Demostración de prototipo con datos macro reales:** Ingesta automatizada (`data-pipeline`) de series históricas reales (BdE + Eurostat + World Bank para España; World Bank para Costa Rica) con calibración residual verificada contra presupuestos ejecutados. Evidencia: `docs/trl6-evidence.md`, `data/snapshots/`, `data/imports/` y `engine/crates/fiscal-engine/tests/real_data_calibration.rs`. La API del BCCR exige credencial de suscripción, por lo que Costa Rica usa World Bank y declara como no disponible la serie de deuda.
- [ ] **TRL 7 — Piloto en entorno operativo:** Despliegue en nube/VPS con TLS, autenticación OAuth2/OIDC multi-usuario, auditoría de escenarios y pruebas de carga concurrente con usuarios analistas o académicos.
- [ ] **TRL 8 — Sistema calificado para producción:** Auditoría de invariantes numéricas (`i64` / puntos básicos), versionado inmutable de esquemas de política, observabilidad OpenTelemetry y backups automatizados de PostgreSQL.
- [ ] **TRL 9 — Operación nominal en producción:** Plataforma operando de forma continua para evaluación de reformas fiscales y presupuestarias con paquetes país mantenidos por la comunidad o instituciones.

## Licencia

MIT. Ver [LICENSE](LICENSE).
