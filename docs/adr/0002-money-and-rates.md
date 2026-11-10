# ADR 0002 — Dinero en unidades menores y tasas como fracciones

- Estado: aceptado
- Fecha: 2025-01-01

## Contexto

Los cálculos fiscales combinan importes grandes, tipos impositivos y redondeos. Usar `f64` para dinero introduce errores de centavos que se acumulan por cohorte y por trimestre. Usar porcentajes (`21`) en JSON obliga a recordar cuándo dividir entre 100 y multiplica los errores de frontera.

## Decisión

- `Money` es `i64` en la **unidad menor** de la moneda del país.
- El JSON de `Money` es un entero. `160000000000000` con `currencyMinorUnit: 2` son 1,6 billones de euros.
- `Rate` es una **fracción decimal** en JSON (`0.21`) y se serializa como número.
- Internamente `Rate` usa puntos básicos (`u32`, 1 bp = 0,01 %) para aplicar tramos sin error flotante.
- `Rate::apply(amount, RoundingMode)` concentra el redondeo.
- El pipeline convierte unidades mayores a menores una sola vez con `to_minor_units`.
- `currencyMinorUnit` ∈ `0..=4` y viaja en `CountryIdentity`.

## Consecuencias

**Positivas**

- Sumas y comparaciones exactas.
- El redondeo es explícito y testeable.
- Un mismo contrato sirve para EUR, CRC, JPY (0 decimales) o monedas con 3-4 decimales.
- No hay `21` vs `0.21` ambiguo: el contrato Zod y Rust rechazan porcentajes fuera de `0..1`.

**Negativas**

- Los importes son menos legibles en JSON; la UI formatea con `Intl.NumberFormat`.
- Cambiar de unidad menor a mayor requiere cuidado en integraciones externas.
- `f64` sigue presente en elasticidades, Gini y ratios, donde es aceptable.

## Invariantes

```text
Money JSON  -> entero con signo
Rate JSON   -> número finito en [0, 1] salvo campos explícitamente acotados
debtTarget  -> [0, 10] (puede superar 1.0)
outputGap   -> [-1, 1]
inflation   -> [-0.5, 10]
gini        -> [0, 1]
```

## Alternativas descartadas

- **`f64` para dinero:** error acumulado y comparaciones inestables.
- **Decimal de 128 bits:** mayor coste en Wasm y serialización más pesada; `i64` cubre el rango de deuda de cualquier país.
- **Strings monetarios:** obligan a parsear en cada operación y complican los gráficos.
