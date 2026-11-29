# Pipeline de datos

El motor nunca ve códigos del Banco Mundial, del FMI ni de la OCDE. Solo consume `CanonicalIndicator`. El crate `data-pipeline` traduce observaciones externas a ese vocabulario y conserva la trazabilidad de cada transformación.

## Tipos

```rust
pub struct RawObservation {
    pub source: String,          // "worldbank", "imf", "oecd", "national"
    pub indicator: String,       // código de la fuente, p. ej. "SL.UEM.TOTL.ZS"
    pub country_iso3: String,
    pub period: String,          // "2023", "2023-Q2", "2023-07"
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub obs_status: Option<String>,
    pub vintage: Option<String>,
}

pub struct IndicatorBinding {
    pub canonical: CanonicalIndicator,
    pub source: String,
    pub source_indicator: String,
    pub unit: Unit,
    pub frequency: Frequency,
    pub scale: f64,              // por defecto 1.0
    pub transform: DataTransform,
    pub vintage: Option<String>,
}

pub struct NormalizedObservation {
    pub canonical: CanonicalIndicator,
    pub country_iso3: String,
    pub period: Period,          // año + trimestre
    pub value: f64,
    pub unit: Unit,
    pub source: String,
    pub source_indicator: String,
    pub vintage: String,
    pub method: Vec<String>,     // auditoría de transformaciones
}
```

`CanonicalIndicator` incluye PIB nominal/real, consumo, inversión, exportaciones, importaciones, cuenta corriente, CPI, deflactor, población, población en edad de trabajar, fuerza laboral, empleo, desempleo, participación, salario medio, salario mínimo, informalidad, ingresos, gasto, deuda, Gini, pobreza y remesas.

## Uso

```rust
use data_pipeline::{IngestionPipeline, RawObservation};

let pipeline = IngestionPipeline::new(country.data_bindings)?;

let raw = RawObservation {
    source: "worldbank".into(),
    indicator: "SL.UEM.TOTL.ZS".into(),
    country_iso3: "ESP".into(),
    period: "2023".into(),
    value: Some(12.1),
    unit: Some("%".into()),
    obs_status: None,
    vintage: None,
};

let normalized = pipeline.normalize(CanonicalIndicator::UnemploymentRate, &raw)?;
assert!((normalized.value - 0.121).abs() < 1e-12);
assert_eq!(normalized.period.year, 2023);
```

## Ingesta reproducible (CLI)

El pipeline sí se expone como binario `govsim-ingest`. La descarga y la normalización están separadas deliberadamente:

1. `tools/fetch_indicators.py` consulta fuentes públicas sin credenciales y escribe `data/snapshots/<ISO3>-<AÑO>.json`. Cada snapshot contiene `source`, `url` implícita por fuente, licencia, `retrievedAt`, observaciones y un `checksum` SHA-256 canónico. Las series no disponibles se declaran en `unavailable`; nunca se inventa un valor.
2. `govsim-ingest` trabaja **offline**: verifica el checksum, aplica los bindings de `data/ingest/manifest.json`, emite un informe JSON y sentencias `INSERT` para `data_imports`.

```bash
python3 tools/fetch_indicators.py                    # solo red: descarga y sella
python3 tools/fetch_indicators.py --check            # sin red: verifica SHA-256
cargo run -p data-pipeline --bin govsim-ingest -- \
  --snapshot data/snapshots/ESP-2024.json \
  --manifest data/ingest/manifest.json \
  --minor-unit 2 \
  --report data/imports/ESP-2024.report.json \
  --sql data/imports/ESP-2024.sql
```

Fuentes actuales: Banco de España (`D_UNFKA020`, PIB nominal trimestral), Eurostat (`gov_10a_main`, ingresos y gastos ejecutados de las AAPP) y World Bank Open Data (macro agregados de España y Costa Rica). `data/ingest/manifest.json` declara qué serie ancla cada magnitud, su escala de unidades y si es flujo anual que debe repartirse en cuatro trimestres.

El informe distingue `bindings` (series canónicas), `calibration` (anclajes ya ejecutados) y `unavailable`. Solo las magnitudes marcadas como `monetary` se convierten a unidades menores; una razón deuda/PIB se conserva como fracción.

## Transformaciones

| `type` | Efecto | Método registrado |
| --- | --- | --- |
| `identity` | Sin cambios | — |
| `percentToRate` | `3.2 → 0.032` | `percent_to_rate` |
| `multiplyBy` | Multiplica por `factor` finito | `multiply_by:<factor>` |
| `divideBy` | Divide por `divisor` finito y no cero | `divide_by:<divisor>` |
| `deflate` | Solo válido si el período ya es el año base; para series completas se necesita la serie deflactora | — |
| `annualToQuarterly` | Marca la observación para expansión posterior | `annual_to_quarterly:requires_series_expansion` |

`scale` se aplica después del transform. El resultado debe ser finito; si no, se devuelve `overflow`.

### Expansión anual → trimestral

`expand_annual(observation, is_flow)` exige que la observación tenga `period.quarter == 4` (el ancla anual se representa como Q4). Después:

- **Flujo** (`is_flow = true`): divide el valor entre 4. Un PIB anual no se repite como si fuera trimestral.
- **Stock** (`is_flow = false`): repite el valor. Una deuda o una población no se divide.

La decisión es explícita para evitar el error clásico de interpretar un PIB anual como trimestral.

### Períodos

| Frecuencia | Entrada | Resultado |
| --- | --- | --- |
| `annual` | `"2023"` | `{ year: 2023, quarter: 4 }` |
| `quarterly` | `"2023-Q2"` | `{ year: 2023, quarter: 2 }` |
| `monthly` | `"2023-07"` | `{ year: 2023, quarter: 3 }` |

Los meses se agrupan en el trimestre correspondiente: `(month - 1) / 3 + 1`.

## Unidad monetaria

`to_minor_units(value, currency_minor_unit)` convierte unidades mayores a la unidad menor exacta:

```rust
let cents = to_minor_units(1_600_000_000_000.0, 2)?; // 160_000_000_000_000
```

Reglas:

- `value` debe ser finito.
- `currencyMinorUnit` debe estar en `0..=4`.
- El escalado debe caber en `i64`.
- Se redondea al entero más cercano.

Nunca se introduce un `f64` monetario en `Money`. El pipeline convierte una sola vez, en la frontera.

## Validación de bindings

`IngestionPipeline::new` valida cada binding y rechaza:

- `canonical` duplicado.
- Indicador de origen vacío.
- `scale` no finito o no positivo.
- Transformaciones con parámetros no finitos o divisores cero.

Además, `normalize` comprueba que el `indicator` de la observación coincida con `source_indicator`; un binding nunca “adivina” por prefijo.

## Procedencia

Cada `NormalizedObservation` conserva:

- `source` y `source_indicator` originales.
- `vintage` explícito o el del binding, con fallback `"current"`.
- `method`: lista ordenada de transformaciones aplicadas.

La tabla `data_imports` registra `source`, `dataset`, `vintage`, `retrieved_at`, `row_count`, `checksum` y `metadata` JSONB. Está pensada para que una importación sea reproducible y auditable. El código de importación por lotes queda como siguiente integración; el esquema ya existe.

## Ejemplo de binding en un perfil país

```json
{
  "canonical": "unemploymentRate",
  "source": "worldbank",
  "sourceIndicator": "SL.UEM.TOTL.ZS",
  "unit": "ratio",
  "frequency": "annual",
  "scale": 1.0,
  "transform": { "type": "percentToRate" },
  "vintage": "2024"
}
```

El perfil declara los bindings en `dataBindings`; el motor los ignora para el cálculo, pero son la receta reproducible para recalibrar `baseline` desde la fuente.
