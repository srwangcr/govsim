# Versionado de esquemas y documentos

Hay cuatro versiones distintas y no son intercambiables.

| Versión | Dónde vive | Tipo | Cambia cuando |
| --- | --- | --- | --- |
| `schemaVersion` | Perfil país y `PolicyPackage` | Semver (`1.0.0`) | Cambia la forma del documento |
| `version` | Perfil país y `PolicyPackage` | Entero > 0 | Se publica una revisión del contenido |
| `effectiveFrom` | Perfil país y `PolicyPackage` | Fecha ISO (`YYYY-MM-DD`) | Entra en vigor una revisión |
| `engineVersion` | Resultado de simulación | Semver del crate | Cambia el motor |

## Invariantes

```text
(iso3, version)                         único en countries
(jurisdictionId, policyId, version)     único en policies
schemaVersion                           ^\d+\.\d+\.\d+$
version                                 entero > 0
effectiveFrom                           YYYY-MM-DD
```

- Un documento es **inmutable**: una corrección se publica como nueva `version`, no como `UPDATE`.
- `schemaVersion` describe el contrato; `version` describe el contenido. Dos documentos con el mismo `schemaVersion` pueden tener `version` distinta.
- El `checksum` SHA-256 se calcula al persistir (API) o al cargar el seed (`pgcrypto`) y permite detectar modificaciones fuera de banda.
- El `configFingerprint` FNV-1a del resultado cubre país + política y detecta recomputaciones.
- El resultado incluye `countryVersion`, `policyVersion` y `engineVersion`, de modo que cualquier gráfico se puede reproducir.

## Compatibilidad

### Cambios compatibles (misma `schemaVersion`)

- Añadir un campo opcional con `#[serde(default)]` en Rust y `.optional()`/`.default()` en Zod.
- Añadir un valor a un enum solo si el motor y los contratos lo toleran; en la práctica se considera breaking.
- Añadir un nuevo `CanonicalIndicator`, `TaxKind` o `DataTransform` si ningún documento existente depende de rechazarlo.

### Cambios incompatibles (nueva `schemaVersion`)

- Eliminar o renombrar campos.
- Cambiar unidades (`Money` de mayor a menor, `Rate` de porcentaje a fracción).
- Reinterpretar un campo existente.
- Hacer obligatorio un campo que antes era opcional.
- Cambiar la semántica de un enum o de una expresión.

En un cambio incompatible:

1. Publicar una nueva `schemaVersion` mayor.
2. Mantener el lector antiguo mientras existan documentos históricos.
3. Migrar los documentos con un script que transforme y recalcule `checksum`.
4. Rechazar documentos antiguos en escritura cuando la API solo soporte la versión nueva, o convertirlos explícitamente en la frontera.

## Validación por capas

La API aplica estrategias en orden:

```text
SchemaStrategy          schemaVersion, version, effectiveFrom, identidad, campos obligatorios
FiscalAnchorStrategy    los IDs de FiscalAnchors existen en baselinePolicy
RateRangeStrategy       fracciones 0..1, deuda/PIB 0..10, elasticidades -5..5
TaxBracketStrategy      IDs únicos, tramos crecientes, último tramo abierto, rate 0..1
MacroConsistencyStrategy laborForce = employed + unemployed, coherencia de cohortes
```

`DocumentValidationPipeline` corta a los 200 problemas. El motor Rust repite las invariantes críticas porque la API nunca es la única puerta de entrada: la PWA también ejecuta Wasm con el seed empaquetado.

## Migraciones SQL

`db/migrations/0001_init.sql` es la línea base. Las migraciones deben ser:

- **Aditivas** siempre que sea posible (`ADD COLUMN ... NULL`, nuevos índices `CONCURRENTLY` fuera de transacción).
- **Idempotentes** en lo que respecta a extensiones y objetos (`IF NOT EXISTS`).
- **Reversibles o compensadas** con un script de rollback documentado.
- **Compatibles con el orden de despliegue**: primero esquema, luego API, luego datos.

Nunca se modifica una migración ya aplicada. Un cambio se añade como `0002_...sql`.

### Columnas extraídas vs JSONB

Las columnas `iso3`, `version`, `schema_version`, `effective_from` y `checksum` existen para:

- Unicidad e integridad referencial.
- Ordenación y filtros baratos.
- Índices parciales y de cobertura.

No son la fuente de verdad. Si una columna y el JSON discrepan, gana el JSON y la columna debe regenerarse. Los `INSERT` de la API y del seed extraen ambos valores del mismo documento para evitar divergencias.

## Versionado de la API

Hoy la ruta no lleva versión (`/api/...`). La compatibilidad se gestiona por documento:

- Los clientes antiguos siguen leyendo documentos con su `schemaVersion`.
- Un cambio de contrato de transporte (nombres de campos de la envoltura, códigos de error) requiere `/api/v2`.
- `GET /api/countries/{iso3}/versions/{version}` y `GET /api/policies/{jurisdiction}/{policy}/{version}` permiten fijar una revisión exacta.

## Historial y escenarios

`scenarios` copia la política completa y, opcionalmente, el resultado. Esto tiene dos consecuencias:

- El histórico no cambia si el paquete original se reescribe.
- El resultado guardado es una foto con su `configFingerprint`; no se recalcula al leer.

Para auditar una decisión:

```sql
SELECT id, country_iso3, policy_id, policy_version, config_fingerprint, checksum, created_at
FROM scenarios
WHERE country_iso3 = 'ESP'
ORDER BY created_at DESC;
```

El `checksum` de la fila cubre la política; el `result` incluye su propio `configFingerprint` y las versiones de país, política y motor.
