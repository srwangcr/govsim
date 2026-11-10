using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

public sealed class MacroConsistencyStrategy : IValidationStrategy
{
    private static readonly Func<decimal, bool> OutputGap = NumericRule.Between(-1m, 1m);
    private static readonly Func<decimal, bool> Inflation = NumericRule.Between(-0.5m, 10m);
    private static readonly Func<decimal, bool> DebtToGdp = NumericRule.Between(0m, 10m);

    public string Name => "macro_consistency";

    public ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken)
    {
        if (context.Kind != DocumentKind.Country) return ValueTask.CompletedTask;

        var baseline = document["baseline"];
        if (baseline is null) return ValueTask.CompletedTask;

        var laborForce = baseline.DecimalAt("labor", "laborForce");
        var employed = baseline.DecimalAt("labor", "employed");
        var unemployed = baseline.DecimalAt("labor", "unemployed");
        if (laborForce is not null && employed is not null && unemployed is not null &&
            laborForce != employed + unemployed)
        {
            context.Add("baseline.labor.laborForce", "consistency",
                "laborForce must equal employed + unemployed");
        }

        var total = baseline.DecimalAt("population", "total");
        var workingAge = baseline.DecimalAt("population", "workingAge");
        if (total is not null && workingAge is not null && workingAge > total)
        {
            context.Add("baseline.population.workingAge", "consistency",
                "workingAge cannot exceed total population");
        }

        var households = baseline.DecimalAt("population", "households");
        if (households is null or <= 0)
        {
            context.Add("baseline.population.households", "range", "households must be positive");
        }

        Check(context, baseline, "outputGap", "baseline.output", OutputGap, "expected value within -1..1");
        Check(context, baseline, "inflationRate", "baseline.prices", Inflation, "expected value within -0.5..10");
        Check(context, baseline, "coreInflation", "baseline.prices", Inflation, "expected value within -0.5..10");
        Check(context, baseline, "debtToGdp", "baseline.publicFinance", DebtToGdp, "expected value within 0..10");

        var distribution = baseline.ArrayAt("distribution");
        if (distribution is not null)
        {
            for (var index = 0; index < distribution.Count; index++)
            {
                var cohort = distribution[index];
                if (cohort is null) continue;
                var path = $"baseline.distribution[{index}]";
                if (string.IsNullOrWhiteSpace(cohort.StringAt("id")))
                {
                    context.Add($"{path}.id", "required", "cohort id is required");
                }

                var weight = cohort.DecimalAt("weight");
                if (weight is null or <= 0)
                {
                    context.Add($"{path}.weight", "range", "weight must be positive");
                }

                foreach (var field in new[] { "members", "dependents" })
                {
                    var value = cohort.DecimalAt(field);
                    if (value is < 0)
                    {
                        context.Add($"{path}.{field}", "range", "cannot be negative");
                    }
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
