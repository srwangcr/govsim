\set ON_ERROR_STOP on

-- Ejecutar desde la raíz del repositorio:
--   psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f db/seeds/seed.sql
-- En Docker Compose el working directory se monta como /workspace.

\set spain `cat db/seeds/spain.es.json`
\set costa_rica `cat db/seeds/costa-rica.cr.json`

-- Perfiles país completos (JSONB inmutable, versionado).
INSERT INTO countries (iso3, version, schema_version, effective_from, checksum, profile)
SELECT
    upper(profile #>> '{country,iso3}'),
    (profile ->> 'version')::integer,
    profile ->> 'schemaVersion',
    (profile ->> 'effectiveFrom')::date,
    encode(digest(profile::text, 'sha256'), 'hex'),
    profile
FROM (
    VALUES
        (:'spain'::jsonb),
        (:'costa_rica'::jsonb)
) AS seeded(profile)
ON CONFLICT (iso3, version) DO NOTHING;

-- La política base se materializa también como paquete versionado reutilizable.
INSERT INTO policies
    (jurisdiction_id, policy_id, version, schema_version, effective_from, checksum, policy)
SELECT
    p ->> 'jurisdictionId',
    p ->> 'id',
    (p ->> 'version')::integer,
    p ->> 'schemaVersion',
    (p ->> 'effectiveFrom')::date,
    encode(digest(p::text, 'sha256'), 'hex'),
    p
FROM (
    VALUES
        ((:'spain'::jsonb) -> 'baselinePolicy'),
        ((:'costa_rica'::jsonb) -> 'baselinePolicy')
) AS baseline(p)
ON CONFLICT (jurisdiction_id, policy_id, version) DO NOTHING;
