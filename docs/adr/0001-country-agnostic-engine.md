# ADR 0001 — Motor agnóstico del país

- Estado: aceptado
- Fecha: 2025-01-01

## Contexto

Un simulador fiscal suele codificar reglas nacionales (tramos de IRPF, cotizaciones, IVA, prestaciones) en el motor. Eso hace que cada país requiera una bifurcación, un `switch` o una versión distinta del binario. También impide comparar reformas entre jurisdicciones y contamina los tests con supuestos locales.

## Decisión

El motor solo consume tipos declarativos:

- `CountryProfile` con `structural`, `baselinePolicy`, `fiscalAnchors`, `baseline` y `dataBindings`.
- `PolicyPackage` con `TaxSystem`, `LaborPolicy`, transferencias, gasto y regla fiscal.
- `TaxSystem` como `TaxSchedule` → `TaxLayer` → `Bracket`, más deducciones, créditos, cotizaciones e IVA por categoría.
- `Expr` como AST cerrado para elegibilidad, deducciones y transferencias.

Los identificadores concretos se resuelven por `FiscalAnchors`:

```json
{
  "personalIncomeLaborSchedule": "personal_income_labor",
  "personalIncomeCapitalSchedule": "personal_income_capital",
  "socialContributionsScheme": "social_security_general"
}
```

No se busca “el primer impuesto que parezca IRPF”. Si el ancla no existe en el escenario, el motor falla antes de calcular.

## Consecuencias

**Positivas**

- Añadir un país es añadir un JSON validado, no recompilar reglas.
- Los tests del motor usan fixtures, no conocimiento fiscal local.
- España y Costa Rica comparten binario y contrato.
- Las reformas son datos versionados y auditables.

**Negativas**

- Los documentos son más verbosos que un `if` nacional.
- Los anclajes añaden un paso de validación que debe mantenerse.
- Ciertas figuras muy específicas pueden requerir nuevas primitivas declarativas.

## Alternativas descartadas

- **Módulos por país compilados:** duplica el motor y rompe el contrato único.
- **DSL de texto evaluado en runtime:** riesgo de seguridad y difícil de validar; se prefirió un AST tipado.
- **Heurísticas por nombre de impuesto:** frágiles ante traducciones y cambios de nomenclatura.
