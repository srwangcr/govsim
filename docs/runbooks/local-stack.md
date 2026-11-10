# Runbook: stack local

## 1. Comprobaciones previas

```bash
node --version          # >= 20.11
npm --version           # >= 10
cargo --version         # >= 1.80
rustup target list --installed | grep wasm32-unknown-unknown
wasm-bindgen --version  # 0.2.127
dotnet --version        # 8.x
psql --version          # 16.x (opcional si usas Docker)
```

Si falta el target o el binding:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.127 --locked
```

`wasm-bindgen` se instala en `~/.cargo/bin`. Si el comando no aparece:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

## 2. Dependencias y motor

```bash
npx --yes pnpm@9.15.0 install
npx --yes pnpm@9.15.0 wasm:build
```

El script compila:

```text
target/wasm32-unknown-unknown/release/govsim_wasm.wasm
```

y genera:

```text
apps/web/public/engine/pkg/govsim_wasm.js
apps/web/public/engine/pkg/govsim_wasm_bg.wasm
```

Si la ruta de salida es `engine/target/...`, el worker no encontrará el artefacto. El `wasm:build` del `package.json` raíz ya apunta a `target/`.

## 3. PWA

```bash
npx --yes pnpm@9.15.0 dev
```

Abrir http://localhost:5173. La cabecera debe mostrar `MOTOR LISTO`. Si muestra un error de carga del motor:

1. Verificar que exista `apps/web/public/engine/pkg/govsim_wasm.js`.
2. Revisar la consola del worker.
3. Ejecutar de nuevo `wasm:build` y recargar sin caché.

La PWA usa el seed de España empaquetado. No necesita la API para arrancar.

## 4. Base de datos

### Opción A: PostgreSQL local

```bash
export DATABASE_URL='postgres://govsim:govsim@localhost:5432/govsim'
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/migrations/0001_init.sql
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/seeds/seed.sql
```

El seed usa `\set` con `cat` y requiere ejecutarse desde la raíz del repositorio. Es idempotente por `ON CONFLICT DO NOTHING`.

### Opción B: Docker

```bash
docker compose -f infra/docker-compose.yml up postgres redis -d
```

El contenedor de PostgreSQL monta `db/migrations` en `/docker-entrypoint-initdb.d`, por lo que la migración se aplica solo en un volumen vacío. Para volver a aplicarla:

```bash
docker compose -f infra/docker-compose.yml down -v
docker compose -f infra/docker-compose.yml up postgres redis -d
```

El servicio `db-seed` ejecuta el seed cuando PostgreSQL está healthy. Si falla, revisar:

```bash
docker compose -f infra/docker-compose.yml logs db-seed
```

## 5. API

```bash
npx --yes pnpm@9.15.0 api:dev
```

`appsettings.json` ya apunta a `localhost:5432` y `localhost:6379`, y el launch profile escucha en `http://localhost:5080`. Solo exporta las variables si cambias de host, puerto o credenciales:

```bash
export ConnectionStrings__Postgres='Host=localhost;Port=5432;Database=govsim;Username=govsim;Password=govsim'
export ConnectionStrings__Redis='localhost:6379'
npx --yes pnpm@9.15.0 api:dev
```

- API: http://localhost:5080
- Swagger (solo Development): http://localhost:5080/swagger
- Liveness: `GET /health/live`
- Readiness: `GET /health/ready` (503 si PostgreSQL o Redis fallan)

Vite proxya `/api` a `http://localhost:5080`.

### Smoke test de validación

```bash
python3 - <<'PY'
import json, urllib.request
policy = json.load(open("db/seeds/spain.es.json"))["baselinePolicy"]
request = urllib.request.Request(
    "http://localhost:5080/api/policies/validate",
    data=json.dumps(policy).encode(),
    headers={"Content-Type": "application/json"},
)
with urllib.request.urlopen(request) as response:
    print(response.status, response.read().decode())
PY
```

Respuesta esperada: `200 {"ok":true,"kind":"policy","issues":[]}`.

## 6. Stack completo

```bash
docker compose -f infra/docker-compose.yml up --build
```

| Servicio | URL |
| --- | --- |
| Web | http://localhost:8088 |
| API | http://localhost:5080 |
| PostgreSQL | `localhost:5432` |
| Redis | `localhost:6379` |

El build web compila el Wasm dentro de la imagen. No requiere Rust en el host. La primera construcción tarda varios minutos por `cargo install wasm-bindgen-cli`.

## 7. Troubleshooting

| Síntoma | Causa probable | Acción |
| --- | --- | --- |
| `No se pudo cargar el motor Wasm` | Falta `apps/web/public/engine/pkg/govsim_wasm.js` | `pnpm wasm:build` |
| `wasm-bindgen: command not found` | `~/.cargo/bin` fuera de `PATH` | exportar `PATH` o usar la ruta absoluta |
| `ERR_PNPM_FETCH_404 @govsim/contracts` | workspace no enlazado | comprobar `pnpm-workspace.yaml` y `.npmrc`; `pnpm install` |
| `password authentication failed` | credenciales distintas a `govsim/govsim` | ajustar `ConnectionStrings__Postgres` |
| `db-seed` falla con `relation "countries" does not exist` | migración no aplicada | aplicar `0001_init.sql` o recrear el volumen |
| `health/ready` devuelve 503 con `database: NpgsqlException` | PostgreSQL no accesible | revisar host, puerto y healthcheck |
| `health/ready` devuelve 503 con `redis: RedisConnectionException` | Redis no accesible | revisar `ConnectionStrings__Redis`; la API sigue operando contra PostgreSQL |
| `409` al insertar | ya existe esa versión | publicar una `version` nueva |
| `400` con `range: expected decimal fraction 0..1` | se envió `21` en vez de `0.21` | corregir la tasa |
| El gráfico no cambia | la simulación falló o la revisión es obsoleta | revisar el panel de error y la consola del worker |

## 8. Verificación ejecutada

Última pasada local:

```text
cargo test --workspace --offline          OK (9 tests)
cargo clippy --workspace --all-targets -- -D warnings   OK
cargo fmt --all -- --check                OK
pnpm test                                 OK (9 tests)
pnpm typecheck                            OK (contracts + web)
pnpm build                                OK (Vite, 620 módulos)
Runtime PWA (Chromium headless)           OK (`MOTOR LISTO`, 6 KPIs, 2 gráficos, 0 errores)
Service worker                            OK (registrado, `activated`)
dotnet build -c Release                   OK (0 warnings, 0 errors)
dotnet format --verify-no-changes         OK
dotnet run (launch profile)               OK, :5080 sin variables de entorno
API /health/live                          OK
API /health/ready                         503 esperado sin PostgreSQL
API /swagger/index.html                   OK
POST /api/policies/validate (válido)      200
POST /api/policies/validate (rate 1.5)    400 con ruta del campo
POST /api/policies/validate (sin upTo)    400 con ruta del campo
POST /api/countries/ESP/scenarios ({})    400 con `policy is required`
pglast parse de 0001_init.sql             OK (15 sentencias)
pglast parse de seed.sql                  OK (2 sentencias, tras sustituir variables psql)
```

No ejecutado en este entorno:

- Migración y seed contra un PostgreSQL real: no hay `psql` ni acceso al socket de Docker.
- `docker compose up`: el usuario no pertenece al grupo `docker` (`permission denied` en `/var/run/docker.sock`).
- Pruebas de integración de la API contra PostgreSQL.

Antes de desplegar, ejecutar el stack Compose en un host con Docker y comprobar `/health/ready` con ambos servicios en verde.
