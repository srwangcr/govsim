using GovSim.Api.Persistence;
using GovSim.Api.Validation;

namespace GovSim.Api.Endpoints;

public static class PolicyEndpoints
{
    public static IEndpointRouteBuilder MapPolicyEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/policies").WithTags("Policies");

        group.MapPost("/validate", async (
            HttpRequest request,
            DocumentValidationPipeline pipeline,
            CancellationToken cancellationToken) =>
        {
            var policy = await CountryEndpoints.ReadJsonAsync(request, cancellationToken);
            if (policy is null)
            {
                return Results.BadRequest(new { code = "invalid_json", message = "request body must be JSON" });
            }

            var report = await pipeline.ValidateAsync(policy, DocumentKind.Policy, cancellationToken);
            return report.Ok
                ? Results.Ok(report)
                : Results.ValidationProblem(CountryEndpoints.ToProblem(report.Issues));
        });

        group.MapPost("/", async (
            HttpRequest request,
            DocumentValidationPipeline pipeline,
            PolicyRepository repository,
            Checksum checksum,
            CancellationToken cancellationToken) =>
        {
            var policy = await CountryEndpoints.ReadJsonAsync(request, cancellationToken);
            if (policy is null)
            {
                return Results.BadRequest(new { code = "invalid_json", message = "request body must be JSON" });
            }

            var report = await pipeline.ValidateAsync(policy, DocumentKind.Policy, cancellationToken);
            if (!report.Ok)
            {
                return Results.ValidationProblem(CountryEndpoints.ToProblem(report.Issues));
            }

            var document = await repository.InsertAsync(policy, checksum.Compute(policy), cancellationToken);
            return Results.Created($"/api/policies/{document.JurisdictionId}/{document.PolicyId}/{document.Version}",
                document);
        });

        group.MapGet("/{jurisdictionId}/latest", async (
            string jurisdictionId,
            PolicyRepository repository,
            CancellationToken cancellationToken) =>
        {
            var document = await repository.GetLatestAsync(jurisdictionId, cancellationToken);
            return document is null
                ? Results.NotFound(new { code = "not_found", message = $"no policies for {jurisdictionId}" })
                : Results.Ok(document);
        });

        group.MapGet("/{jurisdictionId}/{policyId}/{version:int}", async (
            string jurisdictionId,
            string policyId,
            int version,
            PolicyRepository repository,
            CancellationToken cancellationToken) =>
        {
            var document = await repository.GetVersionAsync(
                jurisdictionId, policyId, version, cancellationToken);
            return document is null
                ? Results.NotFound(new { code = "not_found", message = "policy not found" })
                : Results.Ok(document);
        });

        return app;
    }
}
