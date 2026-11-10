# ADR 0004 — Documentos JSONB versionados

- Estado: aceptado
- Fecha: 2025-01-01

## Contexto

El contrato de un perfil país cambia con frecuencia: nuevos indicadores, nuevas figuras fiscales, nuevas cohortes. Normalizar todo en tablas relacionales obliga a una migración por campo y dificulta conservar documentos históricos completos. Guardar solo JSON en un archivo o en un blob impide consultar por identidad y versión.

## Decisión

PostgreSQL 16 con JSONB como fuente de verdad:

```text
countries(iso3, version, schema_version, effective_from, checksum, profile jsonb)
policies(jurisdiction_id, policy_id, version, schema_version, effective_from, checksum, policy jsonb)
scenarios(country_iso3, policy_id, policy_version, config_fingerprint, checksum, policy jsonb, result jsonb)
data_imports(source, dataset, vintage, retrieved_at, row_count, checksum, metadata jsonb)
```

- Las columnas extraídas son índices de consulta, no la definición.
- `UNIQUE` sobre identidad + versión garantiza inmutabilidad.
- Índices GIN `jsonb_path_ops` para consultas por rutas internas.
- `checksum` SHA-256 calculado por la API al insertar o por el seed con `pgcrypto`.
- `result` es opcional: un escenario puede guardarse antes de simular.
- El snapshot de política se copia en `scenarios`.

## Consecuencias

**Positivas**

- Evolucionar el contrato no exige una migración por campo.
- El histórico conserva el documento completo y reproducible.
- Las consultas por `iso3`, versión o fingerprint siguen siendo indexadas.
- La API puede validar con estrategias sin un ORM que traduzca cada campo.

**Negativas**

- La integridad de campos la impone la aplicación, no el esquema.
- Los índices GIN ocupan espacio y tienen coste de escritura.
- Consultas analíticas complejas pueden requerir extraer columnas o vistas materializadas.
- Sin `CHECK` por campo, un documento corrupto puede entrar si se salta la API; el seed y los tests lo mitigan.

## Reglas

- Nunca `UPDATE` de un documento publicado; se inserta una versión nueva.
- Si una columna y el JSON discrepan, gana el JSON.
- Los cambios incompatibles suben `schemaVersion`; los cambios de contenido suben `version`.
- Las migraciones son aditivas y nunca reescriben una migración aplicada.

## Alternativas descartadas

- **Tablas totalmente normalizadas:** migraciones constantes y pérdida del documento histórico tal como se publicó.
- **Solo objetos S3:** sin unicidad, sin transacciones y sin consultas por identidad.
- **MongoDB:** el stack ya requiere PostgreSQL para escenarios e importaciones; añadir otra base aumenta la operación sin beneficio claro.
