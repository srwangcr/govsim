# Evidencia TRL 6 — prototipo con datos macro/fiscales reales

Estado: **TRL 6 demostrado localmente para el núcleo de ingesta y calibración**. TRL 7/8 siguen bloqueados porque no existe VPS ni entorno operativo (ver [§ Límites](#límites-y-trl-7--8)).

Este documento es la prueba ejecutable de la frase de la hoja de ruta: *ingesta automatizada de series históricas reales con calibración residual verificada contra presupuestos ejecutados*.

## Matriz de trazabilidad

| Requisito TRL 6 | Artefacto | Evidencia |
| --- | --- | --- |
| Descarga automática de fuentes públicas | `tools/fetch_indicators.py` | Sin credenciales; Banco de España, Eurostat y World Bank. Ejecutado el 2026-11-28 UTC. |
| Snapshot inmutable y con procedencia | `data/snapshots/ESP-2024.json`, `data/snapshots/CRI-2024.json` | `retrievedAt`, licencia por fuente, observaciones y SHA-256. `python3 tools/fetch_indicators.py --check` verifica el hash sin red. |
| Normalización al vocabulario canónico | `engine/crates/data-pipeline/src/snapshot.rs` | `build_import_report` aplica los bindings declarados en `data/ingest/manifest.json` y registra `method` por observación. |
| CLI de ingesta | `engine/crates/data-pipeline/src/bin/govsim-ingest.rs` | `--check`, `--report`, `--sql`. Funciona offline; la red queda fuera del motor. |
| Persistencia de la importación | `data/imports/ESP-2024.sql`, `data/imports/CRI-2024.sql` | `INSERT ... ON CONFLICT` en `data_imports` con `checksum`, `row_count`, `vintage` y metadatos de licencia. Ejecutados sobre PostgreSQL 16: 4 filas. |
| Calibración contra ejecución real | `engine/crates/fiscal-engine/tests/real_data_calibration.rs` | El Q1 de la simulación reproduce exactamente ingresos, gastos y PIB publicados; se comprueba que el residual es positivo (no trivial). |
|series no disponibles se declaran | `data/snapshots/CRI-2024.json` → `unavailable` | Deuda de Costa Rica ausente en World Bank: se reporta, no se rellena. |
| Repetibilidad en CI | `.github/workflows/ci.yml` | Jobs `engine`, `ingestion`, `web`, `api`, `infra`. El job `ingestion` regenera los informes y los compara con los versionados. |

## Fuentes y series utilizadas

| Fuente | Serie | Significado | Unidad publicada | Uso |
| --- | --- | --- | --- | --- |
| [Banco de España](https://app.bde.es/bierest/resources/srdatosapp/listaSeries?idioma=es&series=D_UNFKA020&rango=2024) | `D_UNFKA020` | PIB nominal trimestral de España, CVEC | miles de millones EUR | Ancla `gdpNominal` (Q4 2024) |
| [Eurostat `gov_10a_main`](https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/gov_10a_main?lang=en&unit=MIO_EUR&sector=S13&na_item=TR&geo=ES&time=2024) | `TR` | Ingresos totales ejecutados de las AAPP | millones EUR | Ancla `publicRevenue` |
| [Eurostat `gov_10a_main`](https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/gov_10a_main?lang=en&unit=MIO_EUR&sector=S13&na_item=TE&geo=ES&time=2024) | `TE` | Gastos totales ejecutados de las AAPP | millones EUR | Ancla `publicExpenditure` |
| [World Bank Open Data](https://api.worldbank.org/v2/country/ESP/indicator/GC.DOD.TOTL.GD.ZS?format=json&date=2024:2024) | `GC.DOD.TOTL.GD.ZS` | Deuda pública / PIB | % | Ancla `publicDebtRatio` |
| World Bank Open Data | `NY.GDP.MKTP.CN`, `SL.UEM.TOTL.ZS`, `SP.POP.TOTL`, `FP.CPI.TOTL` | PIB nominal, desempleo, población, IPC | unidad monetaria local, %, cuenta, índice | Bindings canónicos de ESP y CRI |

Licencias registradas en cada snapshot: [BdE](https://www.bde.es/webbe/es/estadisticas/recursos/condiciones-uso.html), [Eurostat](https://ec.europa.eu/eurostat/about/policies/copyright), [World Bank](https://datahelpdesk.worldbank.org/knowledgebase/articles/119890-what-is-the-license).

## Cifras ancladas (vintage 2024, descargadas 2026-11-28T05:21:40Z)

| Magnitud | Valor publicado | Transformación declarada | Valor en unidades menores (céntimos) |
| --- | --- | --- | --- |
| PIB nominal España 2024-Q4 | 409,061 millones EUR | `unit_scale:1e9`, `quarterly_source` | 40.906.100.000.000 |
| Ingresos AAPP España 2024 | 674.315 millones EUR | `unit_scale:1e6`, `annual_to_quarterly:flow` | 16.857.875.000.000 |
| Gastos AAPP España 2024 | 725.122 millones EUR | `unit_scale:1e6`, `annual_to_quarterly:flow` | 18.128.050.000.000 |
| Deuda / PIB España 2024 | 105,639074777338 % | `percent_to_rate` | n/a (razón, no dinero) |

Checksums: `ESP-2024` = `14b243006c6fb8c63286be78f99e61ecd69ddf016160d3cf369c42bfe8406f73` (11 observaciones); `CRI-2024` = `bf066546b38b94caba4f9ee7b0163192676245d81dab585790624d6b62db8416` (4 observaciones).

La calibración residual es `publicado − modelo`: el microsimulador calcula una parte de los ingresos y gastos y el motor añade la diferencia como `other`. El test comprueba que ese residual es positivo y que `baseline[0].revenue == publicRevenue` y `baseline[0].expenditure == publicExpenditure` con igualdad exacta en `i64`.

## Comandos ejecutados y resultados

```text
python3 tools/fetch_indicators.py
  ESP-2024.json: 11 observaciones, sha256 14b243006c6fb8c6
  CRI-2024.json:  4 observaciones, sha256 bf066546b38b94ca
python3 tools/fetch_indicators.py --check  → OK en ambos snapshots

cargo run -p data-pipeline --bin govsim-ingest -- --snapshot ... --report ... --sql ...
  → data/imports/ESP-2024.report.json, ESP-2024.sql
  → data/imports/CRI-2024.report.json, CRI-2024.sql

cargo test --offline --workspace        → 12 tests, 0 fallos
cargo fmt --all -- --check              → OK
cargo clippy --workspace --all-targets -- -D warnings → OK
npx --yes pnpm@9.15.0 typecheck         → OK (2 paquetes)
npx --yes pnpm@9.15.0 test              → OK, 9 tests de contratos
npx --yes pnpm@9.15.0 build             → OK, 620 módulos
dotnet build apps/api/GovSim.Api -c Release → OK, 0 warnings / 0 errores
docker compose -f infra/docker-compose.yml config --quiet → OK

# Contenedor desechable postgres:16-alpine, sin el stack completo
psql -v ON_ERROR_STOP=1 -f db/migrations/0001_init.sql
psql -v ON_ERROR_STOP=1 -f data/imports/ESP-2024.sql
psql -v ON_ERROR_STOP=1 -f data/imports/CRI-2024.sql
SELECT count(*) FROM data_imports → 4
```

El job `ingestion` de CI regenera `data/imports/*.report.json` en un directorio temporal y lo compara con el versionado (salida byte-idéntica), y aplica la migración más los cuatro `INSERT` contra un servicio PostgreSQL 16 efímero.

Esto verifica la capa de datos, pero **no** sustituye la validación TRL 5 del stack completo (API + Redis + Nginx + arranque end-to-end).

Los dos tests nuevos son:

- `published_fiscal_flows_are_reproduced_by_residual_calibration`: verifica hash, recalibra el `CountryProfile` de España con los anclajes, simula 4 trimestres y exige igualdad exacta contra las cifras ejecutadas, residual positivo y sin avisos de `clamped`.
- `costa_rica_snapshot_declares_missing_debt_instead_of_inventing_it`: verifica hash, exige que la deuda ausente aparezca en `unavailable` y que ningún binding calcule un valor para esa serie.

## Límites y TRL 7–8

- **Sin servidor:** no hay despliegue en VPS, por lo que no se reclama TRL 7 (TLS, OIDC, auditoría multiusuario, carga concurrente) ni TRL 8 (OpenTelemetry, backups, calificación operativa).
- **TRL 5 incompleto:** `docker compose up`, la migración real y las pruebas de integración de la API contra PostgreSQL siguen pendientes en un host con Docker. El bloque TRL 6 se ejecuta en el entorno relevante local del motor, no en producción.
- **API sin recálculo server-side:** hoy la API valida y persiste resultados enviados por el cliente. Es aceptable para la demostración TRL 6 del motor, pero es bloqueante para TRL 7.
- **Fuentes:** Costa Rica usa World Bank porque el SDDE del BCCR requiere credencial de suscripción; no se han usado datos propios ni estimaciones para rellenar huecos. La serie de deuda de CRI queda declarada como no disponible.
- **Integridad del snapshot:** el SHA-256 garantiza que el archivo versionado no cambió, no que el proveedor no revise sus datos. Para detectar revisiones hay que volver a descargar y comparar.
- **Parámetros estructurales:** elasticidades, multiplicador y cohortes siguen siendo los del seed ilustrativo. TRL 6 valida los anclajes macro/fiscales externos; la estimación de parámetros estructurales con microdatos queda fuera de este bloque.
- **Cobertura temporal:** el snapshot sellado cubre 2024. La descarga admite `--year` para ampliar la serie histórica; ampliar los vintages es trabajo posterior.
