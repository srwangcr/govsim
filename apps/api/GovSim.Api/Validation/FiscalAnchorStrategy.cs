using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

/// <summary>
/// Los anclajes fiscales son el contrato entre el perfil país y el motor:
/// eliminan heurísticas del tipo "el primer impuesto que parezca IRPF".
/// </summary>
public sealed class FiscalAnchorStrategy : IValidationStrategy
{
    public string Name => "fiscal_anchors";

    public ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken)
    {
        if (context.Kind != DocumentKind.Country) return ValueTask.CompletedTask;

        var policy = document["baselinePolicy"];
        var taxSystem = policy?["taxSystem"];
        if (taxSystem is null)
        {
            context.Add("baselinePolicy.taxSystem", "required", "baselinePolicy.taxSystem is required");
            return ValueTask.CompletedTask;
        }

        var scheduleIds = taxSystem.ArrayAt("schedules").Objects()
            .Select(schedule => schedule.StringAt("id"))
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .ToHashSet(StringComparer.Ordinal);
        var contributionIds = taxSystem.ArrayAt("contributions").Objects()
            .Select(scheme => scheme.StringAt("id"))
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .ToHashSet(StringComparer.Ordinal);

        var anchors = document["fiscalAnchors"];
        if (anchors is null)
        {
            context.Add("fiscalAnchors", "required", "fiscalAnchors is required");
            return ValueTask.CompletedTask;
        }

        var labor = anchors.StringAt("personalIncomeLaborSchedule");
        if (string.IsNullOrWhiteSpace(labor) || !scheduleIds.Contains(labor))
        {
            context.Add("fiscalAnchors.personalIncomeLaborSchedule", "not_found",
                $"schedule `{labor}` does not exist in baselinePolicy");
        }

        var capital = anchors.StringAt("personalIncomeCapitalSchedule");
        if (!string.IsNullOrWhiteSpace(capital) && !scheduleIds.Contains(capital))
        {
            context.Add("fiscalAnchors.personalIncomeCapitalSchedule", "not_found",
                $"schedule `{capital}` does not exist in baselinePolicy");
        }

        var corporate = anchors.StringAt("corporateIncomeSchedule");
        if (!string.IsNullOrWhiteSpace(corporate) && !scheduleIds.Contains(corporate))
        {
            context.Add("fiscalAnchors.corporateIncomeSchedule", "not_found",
                $"schedule `{corporate}` does not exist in baselinePolicy");
        }

        var contributions = anchors.StringAt("socialContributionsScheme");
        if (string.IsNullOrWhiteSpace(contributions) || !contributionIds.Contains(contributions))
        {
            context.Add("fiscalAnchors.socialContributionsScheme", "not_found",
                $"contribution scheme `{contributions}` does not exist in baselinePolicy");
        }

        var fallback = anchors.DecimalAt("consumptionTaxFallbackRate");
        if (fallback is not null && (fallback < 0m || fallback > 1m))
        {
            context.Add("fiscalAnchors.consumptionTaxFallbackRate", "range",
                "fallback rate must be a decimal fraction between 0 and 1");
        }

        return ValueTask.CompletedTask;
    }
}
