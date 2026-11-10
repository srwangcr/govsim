using GovSim.Api.Persistence;
using GovSim.Api.Validation;

namespace GovSim.Api.Endpoints;

public static class ScenarioEndpoints
{
    public static IEndpointRouteBuilder MapScenarioEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/countries/{iso3}/scenarios").WithTags("Scenarios");

        group.MapGet("/", async (
            string iso3,
            ScenarioRepository repository,
            int? limit,
            CancellationToken cancellationToken) =>
        {
            var scenarios = await repository.ListAsync(iso3, limit ?? 20, cancellationToken);
            return Results.Ok(scenarios);
        });

        group.MapPost("/", async (
            string iso3,
            CreateScenarioRequest request,
            DocumentValidationPipeline pipeline,
            ScenarioRepository repository,
            Checksum checksum,
            CancellationToken cancellationToken) =>
        {
            if (request.Policy is null)
            {
                return Results.BadRequest(new
                {
                    code = "invalid_json",
                    message = "policy is required",
                });
            }

            var report = await pipeline.ValidateAsync(
                request.Policy, DocumentKind.Policy, cancellationToken);
            if (!report.Ok)
            {
                return Results.ValidationProblem(CountryEndpoints.ToProblem(report.Issues));
            }

            var document = await repository.InsertAsync(
                iso3,
                request,
                checksum.Compute(request.Policy),
                cancellationToken);

            return Results.Created($"/api/countries/{iso3}/scenarios/{document.Id}", document);
        });

        return app;
    }
}
