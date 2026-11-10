using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

public sealed class TaxBracketStrategy : IValidationStrategy
{
    private static readonly Func<decimal, bool> Unit = NumericRule.Between(0m, 1m);

    public string Name => "tax_brackets";

    public ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken)
    {
        var taxSystem = context.Kind == DocumentKind.Country
            ? document["baselinePolicy"]?["taxSystem"]
            : document["taxSystem"];

        if (taxSystem is null) return ValueTask.CompletedTask;

        var schedules = taxSystem.ArrayAt("schedules");
        if (schedules is null || schedules.Count == 0)
        {
            context.Add("taxSystem.schedules", "required", "at least one tax schedule is required");
            return ValueTask.CompletedTask;
        }

        var scheduleIds = new HashSet<string>(StringComparer.Ordinal);
        for (var index = 0; index < schedules.Count; index++)
        {
            var schedule = schedules[index];
            if (schedule is null) continue;

            var path = $"taxSystem.schedules[{index}]";
            var id = schedule.StringAt("id");
            if (string.IsNullOrWhiteSpace(id))
            {
                context.Add($"{path}.id", "required", "schedule id is required");
            }
            else if (!scheduleIds.Add(id))
            {
                context.Add($"{path}.id", "duplicate", $"duplicate schedule id `{id}`");
            }

            if (string.IsNullOrWhiteSpace(schedule.StringAt("base", "source")))
            {
                context.Add($"{path}.base.source", "required", "base source is required");
            }

            var layers = schedule.ArrayAt("layers");
            if (layers is null || layers.Count == 0)
            {
                context.Add($"{path}.layers", "required", "at least one layer is required");
                continue;
            }

            var layerIds = new HashSet<string>(StringComparer.Ordinal);
            for (var layerIndex = 0; layerIndex < layers.Count; layerIndex++)
            {
                var layer = layers[layerIndex];
                if (layer is null) continue;
                var layerPath = $"{path}.layers[{layerIndex}]";
                var layerId = layer.StringAt("id");
                if (string.IsNullOrWhiteSpace(layerId))
                {
                    context.Add($"{layerPath}.id", "required", "layer id is required");
                }
                else if (!layerIds.Add(layerId))
                {
                    context.Add($"{layerPath}.id", "duplicate", $"duplicate layer id `{layerId}`");
                }

                ValidateBrackets(layer.ArrayAt("brackets"), context, $"{layerPath}.brackets");
            }
        }

        return ValueTask.CompletedTask;
    }

    private static void ValidateBrackets(JsonArray? brackets, ValidationContext context, string path)
    {
        if (brackets is null || brackets.Count == 0)
        {
            context.Add(path, "required", "at least one bracket is required");
            return;
        }

        decimal previous = 0m;
        for (var index = 0; index < brackets.Count; index++)
        {
            var bracket = brackets[index];
            if (bracket is null) continue;
            var bracketPath = $"{path}[{index}]";

            var rate = bracket.DecimalAt("rate");
            if (rate is null || !Unit(rate.Value))
            {
                context.Add($"{bracketPath}.rate", "range", "expected decimal fraction 0..1");
            }

            var hasUpper = false;
            JsonNode? upperNode = null;
            if (bracket is JsonObject obj)
            {
                hasUpper = obj.TryGetPropertyValue("upTo", out upperNode);
            }

            if (!hasUpper)
            {
                context.Add($"{bracketPath}.upTo", "required",
                    "upTo is required (use null for the open-ended bracket)");
            }

            var upper = bracket.DecimalAt("upTo");
            if (hasUpper && upperNode is not null && upper is null)
            {
                context.Add($"{bracketPath}.upTo", "money",
                    "upTo must be an integer in minor units or null");
            }
            if (upper is not null)
            {
                if (decimal.Truncate(upper.Value) != upper.Value)
                {
                    context.Add($"{bracketPath}.upTo", "money", "bracket bound must use integer minor units");
                }
                if (upper.Value <= previous)
                {
                    context.Add($"{bracketPath}.upTo", "order",
                        "bracket upper bounds must be strictly increasing");
                }
                previous = upper.Value;
            }

            var isLast = index == brackets.Count - 1;
            if (isLast && hasUpper && upperNode is not null)
            {
                context.Add($"{bracketPath}.upTo", "open_ended",
                    "the last bracket must be open-ended (`upTo: null`)");
            }
            if (!isLast && hasUpper && upperNode is null)
            {
                context.Add($"{bracketPath}.upTo", "open_ended",
                    "only the last bracket can be open-ended");
            }
        }
    }
}
