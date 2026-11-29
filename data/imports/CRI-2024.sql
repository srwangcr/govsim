-- Generado por govsim-ingest; no editar a mano.
INSERT INTO data_imports (source, dataset, vintage, retrieved_at, row_count, checksum, metadata)
VALUES ('worldbank', 'govsim-snapshot-CRI-2024', '2024', '2026-11-28T05:21:40+00:00', 5, 'bf066546b38b94caba4f9ee7b0163192676245d81dab585790624d6b62db8416', '{"country":"CRI","license":"https://datahelpdesk.worldbank.org/knowledgebase/articles/119890-what-is-the-license","sourceName":"World Bank Open Data","unavailable":[{"indicator":"GC.DOD.TOTL.GD.ZS","reason":"sin observaciones en la ventana consultada","source":"worldbank"}],"year":2024}'::jsonb)
ON CONFLICT (source, dataset, vintage, checksum) DO NOTHING;
