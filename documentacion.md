# Ejecutar GovSim en CachyOS

Guía específica para **CachyOS / Arch Linux**. El repositorio ya incluye todo lo necesario; esta guía solo cubre instalación del toolchain, arranque, datos y resolución de problemas.

Hay dos formas de ejecutarlo:

| Ruta | Cuándo usarla | Qué levanta |
| --- | --- | --- |
| **A. Docker Compose** | Quieres ver el sistema completo sin instalar Rust, .NET ni PostgreSQL | PWA + API + PostgreSQL + Redis + seed |
| **B. Desarrollo nativo** | Vas a modificar el motor, la API o la UI | PWA con Vite + API .NET; PostgreSQL/Redis pueden ser Docker o nativos |

La PWA funciona sola con el seed de España empaquetado. La API y PostgreSQL solo son necesarios para persistir y servir documentos.

---

## 0. Particularidades de CachyOS

CachyOS es Arch Linux con paquetes optimizados. Aplica lo siguiente:

- Usa `pacman` o `paru`. **No** uses instrucciones de Ubuntu/Debian (`apt`, PPAs) ni de Fedora (`dnf`).
- `redis` ya no está en `extra`: Arch lo reemplazó por **Valkey**, compatible a nivel de protocolo. El `docker-compose.yml` sigue usando la imagen `redis:7-alpine`; si instalas el servicio nativo, usa `valkey`.
- .NET se empaqueta por versión. El repo apunta a **.NET 8**, así que instala `dotnet-sdk-8.0`, no solo `dotnet-sdk`.
- Node 26 ya no trae Corepack. Usa `npx --yes pnpm@9.15.0`, que es la versión con la que se generó `pnpm-lock.yaml`.
- `rustup` de pacman entra en conflicto con el paquete `rust`. Usa **uno solo**. La ruta recomendada es `rustup`.
- `wasm-bindgen` debe ser **0.2.127**, la misma versión de `Cargo.lock`. No uses una versión arbitraria.
- No ejecutes `npm`, `pnpm`, `cargo` ni `dotnet` con `sudo`. Los artefactos quedarían con propietario `root`.

Versiones con las que se verificó este repositorio en CachyOS:

```text
Node.js        26.13.0
npm            12.2.2
rustup         1.29.2
Rust           1.101 (stable/nightly compatible)
wasm-bindgen   0.2.127
.NET SDK       8.0.427
Docker         29.x
Docker Compose 5.x / v2+
```

---

## 1. Ruta rápida: stack completo con Docker

Es la forma más corta de ver la aplicación funcionando.

### 1.1 Instalar Docker

```bash
sudo pacman -Syu --needed docker docker-compose docker-buildx
sudo systemctl enable --now docker
sudo usermod -aG docker "$USER"
```

Cierra la sesión y vuelve a entrar, o abre una terminal nueva, para que el grupo `docker` surta efecto. Después comprueba:

```bash
docker info
docker compose version
```

Si `docker info` devuelve `permission denied` sobre `/var/run/docker.sock`, el grupo no se aplicó todavía. `newgrp docker` arregla solo la terminal actual; lo correcto es volver a iniciar sesión.

### 1.2 Levantar el stack

Desde la raíz del repositorio:

```bash
cd ~/govsim
docker compose -f infra/docker-compose.yml up --build
```

La primera ejecución tarda varios minutos porque:

1. Descarga las imágenes de Rust, Node, .NET, PostgreSQL, Redis y Nginx.
2. Compila el motor Rust a WebAssembly dentro de la imagen web.
3. Compila la API .NET.
4. Inicializa PostgreSQL y ejecuta `db/seeds/seed.sql`.

Cuando termine:

| Servicio | URL |
| --- | --- |
| PWA | http://localhost:8088 |
| API | http://localhost:5080 |
| PostgreSQL | `localhost:5432` (`govsim` / `govsim`) |
| Redis | `localhost:6379` |

La API del stack corre en `Production`, por lo que **Swagger no está expuesto**. Para usar Swagger hay que ejecutar la API nativa en `Development` (ruta B).

Comprobar salud y datos:

```bash
curl -s http://localhost:5080/health/live
curl -s http://localhost:5080/health/ready
curl -s http://localhost:5080/api/countries
```

`/health/ready` debe devolver `200` con `"database":"ok"` y `"redis":"ok"`. `GET /api/countries` debe listar `ESP` y `CRI`.

Ver logs:

```bash
docker compose -f infra/docker-compose.yml ps
docker compose -f infra/docker-compose.yml logs -f api
docker compose -f infra/docker-compose.yml logs db-seed
```

Detener:

```bash
docker compose -f infra/docker-compose.yml down
```

Detener y **borrar la base de datos** (útil si el seed o la migración quedaron a medias):

```bash
docker compose -f infra/docker-compose.yml down -v
```

`down -v` elimina los volúmenes `pgdata` y `redisdata`. No lo uses si quieres conservar datos.

### 1.3 Si los puertos están ocupados

CachyOS puede tener PostgreSQL o Valkey nativos escuchando en `5432` o `6379`. El stack fallará al publicar esos puertos. Opciones:

```bash
# Ver qué ocupa los puertos
ss -ltnp | grep -E ':5432|:6379|:5080|:8088'

# Detener servicios nativos que colisionan
sudo systemctl stop postgresql valkey
```

También puedes cambiar los puertos publicados en `infra/docker-compose.yml`, pero entonces actualiza `ConnectionStrings__Postgres` y `ConnectionStrings__Redis` del servicio `api`.

---

## 2. Ruta de desarrollo nativo

Recomendada si vas a tocar el motor Rust, los contratos TypeScript o la API.

### 2.1 Instalar dependencias base

```bash
sudo pacman -Syu --needed \
  base-devel git curl \
  nodejs npm \
  rustup \
  dotnet-sdk-8.0 aspnet-runtime-8.0 aspnet-targeting-pack-8.0 \
  postgresql \
  jq
```

`aspnet-runtime-8.0` y `aspnet-targeting-pack-8.0` son necesarios para **ejecutar y compilar** una aplicación ASP.NET Core. `dotnet-sdk-8.0` solo no basta en Arch.

Si `rustup` pide reemplazar el paquete `rust`, acepta el reemplazo. No mezcles ambos.

### 2.2 Preparar Rust y Wasm

```bash
rustup default stable
rustup target add wasm32-unknown-unknown
rustup target list --installed | grep wasm32-unknown-unknown
```

Instala el binding en la versión exacta del proyecto:

```bash
cargo install wasm-bindgen-cli --version 0.2.127 --locked
```

Añade `~/.cargo/bin` al `PATH` si el comando no aparece:

```bash
# Bash
echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.bashrc
source ~/.bashrc

# Zsh (si es tu shell)
echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

Comprobar:

```bash
rustc --version
cargo --version
wasm-bindgen --version   # debe ser 0.2.127
dotnet --list-sdks       # debe incluir 8.0.x
dotnet --list-runtimes   # debe incluir Microsoft.AspNetCore.App 8.0.x
```

### 2.3 Instalar dependencias JavaScript

Desde la raíz del repo:

```bash
cd ~/govsim
npx --yes pnpm@9.15.0 install --frozen-lockfile
```

Si no quieres usar `npx`, instala pnpm con pacman, pero para respetar el lockfile es más seguro usar la versión exacta:

```bash
# Alternativa, no recomendada si tu pnpm es más nuevo que el lockfile
sudo pacman -S pnpm
pnpm install --frozen-lockfile
```

### 2.4 Compilar el motor Wasm

```bash
npx --yes pnpm@9.15.0 wasm:build
```

Debe generar:

```text
apps/web/public/engine/pkg/govsim_wasm.js
apps/web/public/engine/pkg/govsim_wasm_bg.wasm
apps/web/public/engine/pkg/govsim_wasm.d.ts
apps/web/public/engine/pkg/govsim_wasm_bg.wasm.d.ts
```

Comprobar:

```bash
ls -lh apps/web/public/engine/pkg/
```

El `.wasm` ronda los 546 KB.

### 2.5 Arrancar solo la PWA

```bash
npx --yes pnpm@9.15.0 dev
```

Abre http://localhost:5173. La cabecera debe mostrar **`MOTOR LISTO`**. La PWA usa el seed `db/seeds/spain.es.json` empaquetado y no necesita API ni base de datos para esta primera pantalla.

Si la UI muestra un error de carga del motor:

1. Verifica que exista `apps/web/public/engine/pkg/govsim_wasm.js`.
2. Ejecuta de nuevo `wasm:build`.
3. Recarga con `Ctrl+Shift+R` para evitar caché del worker.

### 2.6 Levantar PostgreSQL y Redis para la API

La forma más simple en CachyOS es dejar que Docker aporte solo la base y la caché:

```bash
docker compose -f infra/docker-compose.yml up postgres redis -d
```

En un volumen nuevo, PostgreSQL aplica `db/migrations/0001_init.sql` automáticamente al inicializarse. Después carga los seeds:

```bash
docker compose -f infra/docker-compose.yml up db-seed
```

Comprobar los datos:

```bash
docker compose -f infra/docker-compose.yml exec postgres \
  psql -U govsim -d govsim -c "select iso3, version from countries order by iso3;"
```

Debe aparecer `CRI` y `ESP`.

Si el volumen ya existía y la tabla no aparece:

```bash
docker compose -f infra/docker-compose.yml exec -T postgres \
  psql -U govsim -d govsim -v ON_ERROR_STOP=1 < db/migrations/0001_init.sql

docker compose -f infra/docker-compose.yml up db-seed
```

### 2.7 Arrancar la API

`apps/api/GovSim.Api/appsettings.json` ya apunta a `localhost:5432` y `localhost:6379`, y `Properties/launchSettings.json` fija el puerto `5080` en `Development`. Normalmente basta con:

```bash
dotnet run --project apps/api/GovSim.Api
```

Si usas otras credenciales u otro host:

```bash
export ConnectionStrings__Postgres='Host=localhost;Port=5432;Database=govsim;Username=govsim;Password=govsim'
export ConnectionStrings__Redis='localhost:6379'
dotnet run --project apps/api/GovSim.Api
```

- API: http://localhost:5080
- Swagger: http://localhost:5080/swagger
- Liveness: http://localhost:5080/health/live
- Readiness: http://localhost:5080/health/ready

También puedes usar el script del repo:

```bash
npx --yes pnpm@9.15.0 api:dev
```

Ese script usa `dotnet watch`; requiere `dotnet` en el `PATH`.

### 2.8 Ejecutar PWA + API juntas

En dos terminales:

```bash
# Terminal 1
cd ~/govsim
dotnet run --project apps/api/GovSim.Api

# Terminal 2
cd ~/govsim
npx --yes pnpm@9.15.0 dev
```

Vite redirige `/api` a `http://localhost:5080`, así que la PWA en `5173` puede leer países y políticas de la API sin configuración adicional.

---

## 3. PostgreSQL y Valkey nativos (sin Docker)

Solo si no quieres usar Docker para la base de datos. El stack probado usa PostgreSQL 16; Arch/CachyOS instala una versión más nueva, compatible con el SQL del repo, pero no es la misma imagen que usa Compose.

### 3.1 PostgreSQL

```bash
sudo pacman -S --needed postgresql
sudo -iu postgres initdb -D /var/lib/postgres/data \
  --locale=C.UTF-8 --encoding=UTF8 \
  --auth-local=peer --auth-host=scram-sha-256
sudo systemctl enable --now postgresql
```

Crear rol y base:

```bash
sudo -iu postgres psql -c "CREATE ROLE govsim LOGIN PASSWORD 'govsim';"
sudo -iu postgres createdb -O govsim govsim
```

Aplicar migración y seeds **desde la raíz del repo**:

```bash
export DATABASE_URL='postgres://govsim:govsim@localhost:5432/govsim'
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/migrations/0001_init.sql
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/seeds/seed.sql
```

`psql` viene en el paquete `postgresql`. Si `CREATE EXTENSION pgcrypto` falla por permisos, créala antes como superusuario y repite la migración:

```bash
sudo -iu postgres psql -d govsim -c "CREATE EXTENSION IF NOT EXISTS pgcrypto;"
```

El seed usa `\set ... \`cat db/seeds/...\``; por eso debe ejecutarse desde la raíz del repositorio y no con `sudo`.

Comprobar:

```bash
psql "$DATABASE_URL" -c "select iso3, version from countries order by iso3;"
```

### 3.2 Valkey como caché

Arch ya no mantiene Redis en `extra`. Valkey es compatible con el protocolo que usa la API:

```bash
sudo pacman -S --needed valkey
sudo systemctl enable --now valkey
systemctl status valkey --no-pager
```

La API sigue funcionando si no hay caché: `JsonCache` degrada a PostgreSQL y, si no configuras Redis, usa caché en memoria. Para desarrollo de una sola instancia puedes omitirlo.

---

## 4. Verificar que todo funciona

### 4.1 Motor y PWA

```bash
cd ~/govsim
npx --yes pnpm@9.15.0 wasm:build
npx --yes pnpm@9.15.0 dev
```

Abre `http://localhost:5173`:

- Cabecera: `MOTOR LISTO`.
- 6 KPIs.
- 2 gráficos ECharts.
- Tabla de cohortes.
- Al mover un control, la simulación se recalcula sin bloquear la UI.

### 4.2 API

```bash
curl -s http://localhost:5080/health/live
curl -s http://localhost:5080/health/ready
curl -s http://localhost:5080/api/countries
```

Validar la política base del seed de España:

```bash
jq '.baselinePolicy' db/seeds/spain.es.json > /tmp/policy.json
curl -s -X POST http://localhost:5080/api/policies/validate \
  -H 'content-type: application/json' \
  --data @/tmp/policy.json
```

Respuesta esperada:

```json
{"ok":true,"kind":"policy","issues":[]}
```

Probar un error de validación (elimina `upTo` del primer tramo):

```bash
jq 'del(.taxSystem.schedules[0].layers[0].brackets[0].upTo)' \
  /tmp/policy.json > /tmp/policy-bad.json

curl -s -o /tmp/response.json -w '%{http_code}\n' \
  -X POST http://localhost:5080/api/policies/validate \
  -H 'content-type: application/json' \
  --data @/tmp/policy-bad.json
```

Debe devolver `400` y una ruta como:

```text
taxSystem.schedules[0].layers[0].brackets[0].upTo
```

### 4.3 Build de producción y service worker

```bash
npx --yes pnpm@9.15.0 typecheck
npx --yes pnpm@9.15.0 test
npx --yes pnpm@9.15.0 build
npx --yes pnpm@9.15.0 --filter @govsim/web preview --port 4173
```

Abre `http://localhost:4173`. En producción se registra `sw.js`; puedes comprobarlo en DevTools → Application → Service Workers, o desde la consola:

```js
navigator.serviceWorker.getRegistration().then((r) => console.log(r?.active?.state));
```

Debe imprimir `activated`.

---

## 5. Comandos del día a día

| Comando | Efecto |
| --- | --- |
| `npx --yes pnpm@9.15.0 dev` | PWA en `:5173` |
| `npx --yes pnpm@9.15.0 wasm:build` | Recompila Rust/Wasm |
| `npx --yes pnpm@9.15.0 api:dev` | API con `dotnet watch` |
| `dotnet run --project apps/api/GovSim.Api` | API sin watch |
| `npx --yes pnpm@9.15.0 test` | Tests Vitest de contratos y seeds |
| `npx --yes pnpm@9.15.0 typecheck` | TypeScript de contratos y web |
| `npx --yes pnpm@9.15.0 build` | Build de producción de la PWA |
| `cargo test --workspace --offline` | Tests Rust |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | Lint Rust |
| `docker compose -f infra/docker-compose.yml up --build` | Stack completo |
| `docker compose -f infra/docker-compose.yml down` | Detener stack |
| `docker compose -f infra/docker-compose.yml down -v` | Detener y borrar datos |

Después de cambiar Rust:

```bash
npx --yes pnpm@9.15.0 wasm:build
```

Después de cambiar contratos TypeScript o la UI, Vite recarga solo. Después de cambiar `db/migrations` o `db/seeds`, hay que volver a aplicar el SQL o recrear el volumen.

---

## 6. Problemas comunes en CachyOS

| Síntoma | Causa | Solución |
| --- | --- | --- |
| `docker: permission denied ... /var/run/docker.sock` | Usuario fuera del grupo `docker` | `sudo usermod -aG docker "$USER"` y volver a iniciar sesión |
| `Cannot connect to the Docker daemon` | Servicio apagado | `sudo systemctl enable --now docker` |
| `docker compose` no existe | Falta el plugin | `sudo pacman -S docker-compose docker-buildx` |
| `dotnet: orden no encontrada` | SDK fuera del `PATH` o no instalado | `sudo pacman -S dotnet-sdk-8.0`; si es instalación manual, exporta `PATH="$HOME/.dotnet:$PATH"` |
| `You must install or update .NET` | Falta el runtime ASP.NET 8 | `sudo pacman -S aspnet-runtime-8.0` |
| `NETSDK1045` o errores de targeting pack | Solo hay SDK 10 y falta el 8 | `sudo pacman -S dotnet-sdk-8.0 aspnet-targeting-pack-8.0` |
| `can't find crate for core` / target Wasm ausente | Falta `wasm32-unknown-unknown` | `rustup target add wasm32-unknown-unknown` |
| `wasm-bindgen: command not found` | `~/.cargo/bin` fuera del `PATH` | `export PATH="$HOME/.cargo/bin:$PATH"` |
| Error de versión de `wasm-bindgen` | Versión distinta a `Cargo.lock` | `cargo install wasm-bindgen-cli --version 0.2.127 --locked --force` |
| `pnpm: command not found` / Corepack ausente | Node 26 sin Corepack | Usa `npx --yes pnpm@9.15.0 ...` |
| `ERR_PNPM_FETCH_404 @govsim/contracts` | Workspace no enlazado | Ejecuta `install` desde la raíz y revisa `pnpm-workspace.yaml` |
| `No se pudo cargar el motor Wasm` | Falta el artefacto en `apps/web/public/engine/pkg` | `npx --yes pnpm@9.15.0 wasm:build` |
| `relation "countries" does not exist` | Migración no aplicada | Aplica `0001_init.sql` o recrea el volumen |
| `password authentication failed for user "govsim"` | Rol/clave distintos | Ajusta `ConnectionStrings__Postgres` |
| `health/ready` 503 con `database: NpgsqlException` | PostgreSQL no accesible | Revisa servicio, puerto y credenciales |
| `health/ready` 503 con `redis: RedisConnectionException` | Valkey/Redis no accesible | Arráncalo o deja `ConnectionStrings__Redis` vacío para usar memoria |
| `port is already allocated` en Compose | PostgreSQL/Valkey nativos en `5432`/`6379` | Detén los servicios nativos o remapea puertos |
| `address already in use` en `5080` | API nativa y stack Compose a la vez | Usa solo una de las dos rutas o cambia el puerto |
| El gráfico no cambia | Simulación falló o revisión obsoleta | Mira el panel de error y la consola del worker |
| La PWA no funciona offline | El service worker solo se registra en producción | Usa `build` + `preview`, no `dev` |

---

## 7. Notas de producción

El stack Compose es para desarrollo local. Antes de desplegar:

- Cambia las credenciales de PostgreSQL y no publiques `5432`/`6379` fuera de la red interna.
- Ejecuta la API con `ASPNETCORE_ENVIRONMENT=Production` (Compose ya lo hace) y pon TLS en un proxy delante.
- Ajusta `Cors__AllowedOrigins__0` al dominio real de la PWA.
- Mantén PostgreSQL como fuente de verdad y trata las columnas extraídas como índices.
- Fija las versiones de las imágenes (`postgres:16-alpine`, `redis:7-alpine`, `nginx:1.27-alpine`, SDK 8) y no uses `latest`.
- El resultado que envía el cliente se guarda como snapshot; la API no lo recalcula. Si necesitas verificación server-side, ejecuta el motor en un job separado.
- Redis es opcional para servir peticiones, pero `/health/ready` lo reporta como degradado si está configurado y no responde.

---

## 8. Checklist mínimo

```text
[ ] docker info funciona sin sudo
[ ] npx --yes pnpm@9.15.0 install --frozen-lockfile
[ ] npx --yes pnpm@9.15.0 wasm:build
[ ] npx --yes pnpm@9.15.0 dev  -> MOTOR LISTO
[ ] dotnet --list-sdks incluye 8.0.x
[ ] docker compose ... up postgres redis -d
[ ] docker compose ... up db-seed
[ ] dotnet run --project apps/api/GovSim.Api
[ ] curl /health/ready -> 200
[ ] curl /api/countries -> ESP, CRI
[ ] npx --yes pnpm@9.15.0 test
[ ] npx --yes pnpm@9.15.0 typecheck
[ ] npx --yes pnpm@9.15.0 build
```

Si todo lo anterior pasa, GovSim está operativo en CachyOS tanto en modo local como con el stack completo.
