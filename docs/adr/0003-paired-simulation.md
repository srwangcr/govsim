# ADR 0003 — Simulación pareada con calibración residual

- Estado: aceptado
- Fecha: 2025-01-01

## Contexto

Un microsimulador no reproduce todos los ingresos ni todos los gastos de un país. Si se compara un escenario modelado contra una foto macro publicada, la diferencia incluye tanto el efecto de la política como el error de cobertura del modelo. Presentar esa diferencia como “impacto de la reforma” es engañoso.

## Decisión

Cada `simulate` ejecuta dos brazos con el mismo estado inicial, horizonte, seed y residuales:

1. **Línea base:** `country.baselinePolicy`.
2. **Escenario:** `PolicyPackage` propuesto.

La calibración se calcula una vez:

```text
residualRevenue     = publishedRevenue     - modeledBaselineRevenue
residualExpenditure = publishedExpenditure - modeledBaselineExpenditure
```

Los residuales se aplican a ambos brazos en cada trimestre. Si el modelo supera la foto publicada, el residual se recorta a cero y se emite un warning. El impulso fiscal (`Δgasto - Δingresos`) solo se aplica a la proyección del escenario.

El resultado devuelve ambas series (`baseline`, `scenario`) y `cohortImpacts` con la posición de cada cohorte en cada brazo.

## Consecuencias

**Positivas**

- La diferencia observada se atribuye a la política, no al error de cobertura.
- Los tributos no modelados (tasas, royalties, hidrocarburos) no desaparecen: quedan en `revenueBreakdown.other`.
- Los warnings explican cuándo la calibración se recortó.
- El mismo mecanismo permite `baselineOverride` para recalibrar desde un dato trimestral reciente sin mutar el perfil.

**Negativas**

- Se paga el coste de dos simulaciones por escenario.
- El residual es constante en el horizonte; no modela cambios de composición.
- Un perfil con una foto macro incoherente produce residuales grandes y resultados poco informativos; la validación lo mitiga, no lo elimina.

## Reglas de presentación

- No mostrar solo el escenario: la UI siempre compara contra la línea base.
- Mostrar `warnings` de calibración.
- Mostrar `configFingerprint` y versiones para que el resultado sea auditable.
- No interpretar `debtToGdp` como deuda/PIB trimestral: el motor anualiza el denominador.

## Alternativas descartadas

- **Comparar contra la foto publicada sin modelo:** mezcla política y cobertura.
- **Ajustar el escenario con un factor ad hoc:** no es reproducible ni auditable.
- **Calibrar el residual por separado en cada brazo:** introduciría una diferencia artificial.
