BEGIN;

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- Perfiles país versionados e inmutables. El JSON completo vive en JSONB; las
-- columnas extraídas son solo índices de consulta y nunca la fuente de verdad.
CREATE TABLE countries (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    iso3            char(3) NOT NULL CHECK (iso3 ~ '^[A-Z]{3}$'),
    version         integer NOT NULL CHECK (version > 0),
    schema_version  text NOT NULL,
    effective_from  date NOT NULL,
    checksum        text,
    profile         jsonb NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT countries_iso3_version_key UNIQUE (iso3, version),
    CONSTRAINT countries_profile_object CHECK (jsonb_typeof(profile) = 'object')
);

CREATE INDEX countries_profile_gin ON countries USING gin (profile jsonb_path_ops);
CREATE INDEX countries_latest_idx ON countries (iso3, version DESC);

-- Paquetes de política reutilizables entre países y escenarios.
CREATE TABLE policies (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    jurisdiction_id text NOT NULL,
    policy_id       text NOT NULL,
    version         integer NOT NULL CHECK (version > 0),
    schema_version  text NOT NULL,
    effective_from  date NOT NULL,
    checksum        text,
    policy          jsonb NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT policies_identity_key UNIQUE (jurisdiction_id, policy_id, version),
    CONSTRAINT policies_policy_object CHECK (jsonb_typeof(policy) = 'object')
);

CREATE INDEX policies_jurisdiction_idx ON policies (jurisdiction_id, version DESC);
CREATE INDEX policies_policy_gin ON policies USING gin (policy jsonb_path_ops);

-- Escenarios ejecutados o guardados. El snapshot de política se copia para que
-- el histórico no cambie si el paquete original se reescribe.
CREATE TABLE scenarios (
    id                 uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    country_iso3       char(3) NOT NULL CHECK (country_iso3 ~ '^[A-Z]{3}$'),
    policy_id          text NOT NULL,
    policy_version     integer NOT NULL CHECK (policy_version > 0),
    config_fingerprint text,
    checksum           text,
    policy             jsonb NOT NULL,
    result             jsonb,
    created_at         timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT scenarios_policy_object CHECK (jsonb_typeof(policy) = 'object'),
    CONSTRAINT scenarios_result_object
        CHECK (result IS NULL OR jsonb_typeof(result) = 'object')
);

CREATE INDEX scenarios_country_idx ON scenarios (country_iso3, created_at DESC);
CREATE INDEX scenarios_fingerprint_idx ON scenarios (config_fingerprint)
    WHERE config_fingerprint IS NOT NULL;
CREATE INDEX scenarios_result_gin ON scenarios USING gin (result jsonb_path_ops);

-- Trazabilidad de importaciones del pipeline de datos (Banco Mundial, FMI, OCDE).
CREATE TABLE data_imports (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    source         text NOT NULL,
    dataset        text NOT NULL,
    vintage        text NOT NULL,
    retrieved_at   timestamptz NOT NULL,
    row_count      integer NOT NULL CHECK (row_count >= 0),
    checksum       text NOT NULL,
    metadata       jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT data_imports_unique UNIQUE (source, dataset, vintage, checksum)
);

CREATE INDEX data_imports_metadata_gin ON data_imports USING gin (metadata jsonb_path_ops);

COMMIT;
