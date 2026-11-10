using System.Text.Json.Nodes;
using GovSim.Api.Persistence;
using GovSim.Api.Validation;

namespace GovSim.Api.Endpoints;

public static class CountryEndpoints
{
    public static IEndpointRouteBuilder MapCountryEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/countries").WithTags("Countries");

        group.MapGet("/", async (
            CountryRepository repository,
            int? limit,
            CancellationToken cancellationToken) =>
        {
            var countries = await repository.ListLatestAsync(limit ?? 50, cancellationToken);
            return Results.Ok(countries);
        });

        group.MapGet("/{iso3}/latest", async (
            string iso3,
            CountryRepository repository,
            IJsonCache cache,
            CancellationToken cancellationToken) =>
        {
            var key = CacheKey(iso3);
            var cached = await cache.GetAsync<CountryDocument>(key, cancellationToken);
            if (cached is not null) return Results.Ok(cached);

            var document = await repository.GetLatestAsync(iso3, cancellationToken);
            if (document is null)
            {
                return Results.NotFound(new { code = "not_found", message = $"country {iso3} not found" });
            }

            await cache.SetAsync(key, document, cancellationToken);
            return Results.Ok(document);
        });

        group.MapGet("/{iso3}/versions/{version:int}", async (
            string iso3,
            int version,
            CountryRepository repository,
            CancellationToken cancellationToken) =>
        {
            var document = await repository.GetVersionAsync(iso3, version, cancellationToken);
            return document is null
                ? Results.NotFound(new { code = "not_found", message = $"country {iso3} v{version} not found" })
                : Results.Ok(document);
        }).WithName("GetCountryVersion");

        group.MapPost("/", async (
            HttpRequest request,
            DocumentValidationPipeline pipeline,
            CountryRepository repository,
            IJsonCache cache,
            Checksum checksum,
            CancellationToken cancellationToken) =>
        {
            var profile = await ReadJsonAsync(request, cancellationToken);
            if (profile is null)
            {
                return Results.BadRequest(new { code = "invalid_json", message = "request body must be JSON" });
            }

            var report = await pipeline.ValidateAsync(profile, DocumentKind.Country, cancellationToken);
            if (!report.Ok)
            {
                return Results.ValidationProblem(ToProblem(report.Issues));
            }

            var digest = checksum.Compute(profile);
            var document = await repository.InsertAsync(profile, digest, cancellationToken);
            await cache.SetAsync(CacheKey(document.Iso3), document, cancellationToken);

            return Results.CreatedAtRoute(
                "GetCountryVersion",
                new { iso3 = document.Iso3, version = document.Version },
                document);
        }).WithName("CreateCountry");

        return app;
    }

    private static string CacheKey(string iso3) => $"country:{iso3.ToUpperInvariant()}:latest";

    internal static async Task<JsonNode?> ReadJsonAsync(HttpRequest request, CancellationToken cancellationToken)
    {
        if (!request.HasJsonContentType()) return null;
        try
        {
            return await JsonNode.ParseAsync(request.Body, cancellationToken: cancellationToken);
        }
        catch (System.Text.Json.JsonException)
        {
            return null;
        }
    }

    internal static Dictionary<string, string[]> ToProblem(IReadOnlyList<ValidationIssue> issues) =>
        issues
            .GroupBy(issue => issue.Path)
            .ToDictionary(
                group => group.Key,
                group => group.Select(issue => $"{issue.Code}: {issue.Message}").ToArray());
}
