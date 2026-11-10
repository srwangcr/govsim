using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

public sealed class RateRangeStrategy : IValidationStrategy
{
    private static readonly Func<decimal, bool> Unit = NumericRule.Between(0m, 1m);
    private static readonly Func<decimal, bool> DebtTarget = NumericRule.Between(0m, 10m);
    private static readonly Func<decimal, bool> Elasticity = NumericRule.Between(-5m, 5m);
    private static readonly Func<decimal, bool> Growth = NumericRule.Between(-0.2m, 0.5m);

    public string Name => "rate_ranges";

    public ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken)
    {
        if (context.Kind == DocumentKind.Country)
        {
            var structural = document["structural"];
            Check(context, structural, "capitalMobility", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "marginalPropensityToConsume", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "informalityShare", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "taxEvasionRate", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "nairu", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "inflationTarget", "structural", Unit, "expected fraction 0..1");
            Check(context, structural, "laborSupplyElasticity", "structural", Elasticity, "expected value within -5..5");
            Check(context, structural, "potentialGrowth", "structural", Growth, "expected value within -0.2..0.5");
            Check(context, structural, "fiscalMultiplier", "structural", Elasticity, "expected value within -5..5");
        }

        var policy = context.Kind == DocumentKind.Country ? document["baselinePolicy"] : document;
        if (policy is null) return ValueTask.CompletedTask;

        var labor = policy["labor"];
        Check(context, labor, "collectiveBargainingCoverage", "labor", Unit, "expected fraction 0..1");
        Check(context, labor, "payrollTaxReduction", "labor", Unit, "expected fraction 0..1");
        Check(context, labor?["unemploymentBenefit"], "replacementRate", "labor.unemploymentBenefit", Unit,
            "expected fraction 0..1");

        var rule = policy["fiscalRule"];
        Check(context, rule, "deficitCap", "fiscalRule", Unit, "expected fraction 0..1");
        Check(context, rule, "expenditureGrowthCap", "fiscalRule", Unit, "expected fraction 0..1");
        Check(context, rule, "debtTarget", "fiscalRule", DebtTarget, "expected debt target within 0..10");

        var taxSystem = policy["taxSystem"];
        var consumption = taxSystem?.ArrayAt("consumptionTaxes");
        if (consumption is not null)
        {
            for (var i = 0; i < consumption.Count; i++)
            {
                Check(context, consumption[i], "rate", $"taxSystem.consumptionTaxes[{i}]", Unit,
                    "expected fraction 0..1");
            }
        }

        var contributions = taxSystem?.ArrayAt("contributions");
        if (contributions is not null)
        {
            for (var i = 0; i < contributions.Count; i++)
            {
                var components = contributions[i]?.ArrayAt("components");
                if (components is null) continue;
                for (var j = 0; j < components.Count; j++)
                {
                    Check(context, components[j], "employeeRate",
                        $"taxSystem.contributions[{i}].components[{j}]", Unit, "expected fraction 0..1");
                    Check(context, components[j], "employerRate",
                        $"taxSystem.contributions[{i}].components[{j}]", Unit, "expected fraction 0..1");
                }
            }
        }

        return ValueTask.CompletedTask;
    }

    private static void Check(
        ValidationContext context,
        JsonNode? parent,
        string property,
        string path,
        Func<decimal, bool> rule,
        string message)
    {
        var value = parent?.DecimalAt(property);
        if (value is not null && !rule(value.Value))
        {
            context.Add($"{path}.{property}", "range", message);
        }
    }
}
