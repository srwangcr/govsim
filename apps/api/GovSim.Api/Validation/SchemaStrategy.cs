using System.Globalization;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace GovSim.Api.Validation;

public sealed partial class SchemaStrategy : IValidationStrategy
{
    public string Name => "schema";

    public ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken)
    {
        ValidateCommon(document, context, "$");

        if (context.Kind == DocumentKind.Country)
        {
            ValidateIdentity(document, context);
            var policy = document["baselinePolicy"];
            if (policy is null)
            {
                context.Add("baselinePolicy", "required", "baselinePolicy is required");
            }
            else
            {
                ValidatePolicy(policy, context, "baselinePolicy");
            }

            var baseline = document["baseline"];
            if (baseline is null)
            {
                context.Add("baseline", "required", "baseline macro state is required");
            }
            else if (baseline["period"] is null || baseline["labor"] is null || baseline["output"] is null)
            {
                context.Add("baseline", "incomplete", "baseline requires period, labor, output, prices, publicFinance and external");
            }
        }
        else if (context.Kind == DocumentKind.Policy)
        {
            ValidatePolicy(document, context, "$");
        }
        else
        {
            context.Add("$", "unknown_document", "cannot infer document kind (country or policy)");
        }

        return ValueTask.CompletedTask;
    }

    private static void ValidateCommon(JsonNode document, ValidationContext context, string root)
    {
        var schemaVersion = document.StringAt("schemaVersion");
        if (string.IsNullOrWhiteSpace(schemaVersion))
        {
            context.Add($"{root}.schemaVersion", "required", "schemaVersion is required");
        }
        else if (!SchemaVersionRegex().IsMatch(schemaVersion))
        {
            context.Add($"{root}.schemaVersion", "format", "expected semantic version, e.g. 1.0.0");
        }

        var version = document.IntAt("version");
        if (version is null or <= 0)
        {
            context.Add($"{root}.version", "range", "version must be greater than zero");
        }

        var effectiveFrom = document.StringAt("effectiveFrom");
        if (string.IsNullOrWhiteSpace(effectiveFrom) ||
            !DateTime.TryParseExact(effectiveFrom, "yyyy-MM-dd", CultureInfo.InvariantCulture,
                DateTimeStyles.None, out _))
        {
            context.Add($"{root}.effectiveFrom", "format", "expected ISO date YYYY-MM-DD");
        }
    }

    private static void ValidatePolicy(JsonNode policy, ValidationContext context, string root)
    {
        foreach (var field in new[] { "id", "label", "jurisdictionId" })
        {
            if (string.IsNullOrWhiteSpace(policy.StringAt(field)))
            {
                context.Add($"{root}.{field}", "required", $"{field} is required");
            }
        }

        if (policy["taxSystem"] is null)
        {
            context.Add($"{root}.taxSystem", "required", "taxSystem is required");
        }

        var createdAt = policy.StringAt("metadata", "createdAt");
        if (string.IsNullOrWhiteSpace(createdAt) ||
            !DateTime.TryParseExact(createdAt, "yyyy-MM-dd", CultureInfo.InvariantCulture,
                DateTimeStyles.None, out _))
        {
            context.Add($"{root}.metadata.createdAt", "format", "expected ISO date YYYY-MM-DD");
        }
    }

    private static void ValidateIdentity(JsonNode document, ValidationContext context)
    {
        var iso2 = document.StringAt("country", "iso2");
        var iso3 = document.StringAt("country", "iso3");
        var currency = document.StringAt("country", "currency");
        var minorUnit = document.IntAt("country", "currencyMinorUnit");

        if (iso2 is null || !Iso2Regex().IsMatch(iso2))
        {
            context.Add("country.iso2", "format", "expected two uppercase ASCII letters");
        }
        if (iso3 is null || !Iso3Regex().IsMatch(iso3))
        {
            context.Add("country.iso3", "format", "expected three uppercase ASCII letters");
        }
        if (currency is null || !CurrencyRegex().IsMatch(currency))
        {
            context.Add("country.currency", "format", "expected ISO-4217 code");
        }
        if (minorUnit is null or < 0 or > 4)
        {
            context.Add("country.currencyMinorUnit", "range", "minor unit must be within 0..=4");
        }

        foreach (var field in new[] { "name", "locale", "timezone" })
        {
            if (string.IsNullOrWhiteSpace(document.StringAt("country", field)))
            {
                context.Add($"country.{field}", "required", $"{field} is required");
            }
        }
    }

    [GeneratedRegex(@"^\d+\.\d+\.\d+$")]
    private static partial Regex SchemaVersionRegex();

    [GeneratedRegex("^[A-Z]{2}$")]
    private static partial Regex Iso2Regex();

    [GeneratedRegex("^[A-Z]{3}$")]
    private static partial Regex Iso3Regex();

    [GeneratedRegex("^[A-Z]{3}$")]
    private static partial Regex CurrencyRegex();
}
