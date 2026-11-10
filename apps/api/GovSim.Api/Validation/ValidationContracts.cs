using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

public enum DocumentKind
{
    Auto,
    Country,
    Policy,
}

public sealed record ValidationIssue(string Path, string Code, string Message);

public sealed record ValidationReport(bool Ok, string Kind, IReadOnlyList<ValidationIssue> Issues);

public sealed class ValidationContext(DocumentKind kind)
{
    public DocumentKind Kind { get; } = kind;
    public List<ValidationIssue> Issues { get; } = [];

    public void Add(string path, string code, string message) =>
        Issues.Add(new ValidationIssue(path, code, message));
}

public interface IValidationStrategy
{
    string Name { get; }
    ValueTask ValidateAsync(JsonNode document, ValidationContext context, CancellationToken cancellationToken);
}

public sealed class DocumentValidationPipeline(IEnumerable<IValidationStrategy> strategies)
{
    private readonly IReadOnlyList<IValidationStrategy> _strategies = strategies.ToArray();

    public async ValueTask<ValidationReport> ValidateAsync(
        JsonNode document,
        DocumentKind requested,
        CancellationToken cancellationToken)
    {
        var kind = requested == DocumentKind.Auto ? Detect(document) : requested;
        var context = new ValidationContext(kind);

        foreach (var strategy in _strategies)
        {
            await strategy.ValidateAsync(document, context, cancellationToken);
            if (context.Issues.Count >= 200)
            {
                context.Add("$", "too_many_issues", "validation stopped after 200 issues");
                break;
            }
        }

        return new ValidationReport(
            context.Issues.Count == 0,
            kind.ToString().ToLowerInvariant(),
            context.Issues);
    }

    private static DocumentKind Detect(JsonNode document) =>
        document["baselinePolicy"] is not null ? DocumentKind.Country
        : document["taxSystem"] is not null ? DocumentKind.Policy
        : DocumentKind.Auto;
}
