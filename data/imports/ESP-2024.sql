-- Generado por govsim-ingest; no editar a mano.
INSERT INTO data_imports (source, dataset, vintage, retrieved_at, row_count, checksum, metadata)
VALUES ('worldbank', 'govsim-snapshot-ESP-2024', '2024', '2026-11-28T05:21:40+00:00', 6, '14b243006c6fb8c63286be78f99e61ecd69ddf016160d3cf369c42bfe8406f73', '{"country":"ESP","license":"https://datahelpdesk.worldbank.org/knowledgebase/articles/119890-what-is-the-license","sourceName":"World Bank Open Data","unavailable":[],"year":2024}'::jsonb)
ON CONFLICT (source, dataset, vintage, checksum) DO NOTHING;
INSERT INTO data_imports (source, dataset, vintage, retrieved_at, row_count, checksum, metadata)
VALUES ('bde', 'govsim-snapshot-ESP-2024', '2024', '2026-11-28T05:21:40+00:00', 1, '14b243006c6fb8c63286be78f99e61ecd69ddf016160d3cf369c42bfe8406f73', '{"country":"ESP","license":"https://www.bde.es/webbe/es/estadisticas/recursos/condiciones-uso.html","sourceName":"Banco de España","unavailable":[],"year":2024}'::jsonb)
ON CONFLICT (source, dataset, vintage, checksum) DO NOTHING;
INSERT INTO data_imports (source, dataset, vintage, retrieved_at, row_count, checksum, metadata)
VALUES ('eurostat', 'govsim-snapshot-ESP-2024', '2024', '2026-11-28T05:21:40+00:00', 2, '14b243006c6fb8c63286be78f99e61ecd69ddf016160d3cf369c42bfe8406f73', '{"country":"ESP","license":"https://ec.europa.eu/eurostat/about/policies/copyright","sourceName":"Eurostat","unavailable":[],"year":2024}'::jsonb)
ON CONFLICT (source, dataset, vintage, checksum) DO NOTHING;
