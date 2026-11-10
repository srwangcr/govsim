using Microsoft.Extensions.Caching.Distributed;
using Npgsql;

namespace GovSim.Api.Endpoints;

public static class HealthEndpoints
{
    public static IEndpointRouteBuilder MapHealthEndpoints(this IEndpointRouteBuilder app)
    {
        app.MapGet("/health/live", () => Results.Ok(new { status = "ok" }));

        app.MapGet("/health/ready", async (
            NpgsqlDataSource dataSource,
            IDistributedCache cache,
            CancellationToken cancellationToken) =>
        {
            var database = "ok";
            var redis = "ok";

            try
            {
                await using var connection = await dataSource.OpenConnectionAsync(cancellationToken);
                await using var command = new NpgsqlCommand("SELECT 1", connection);
                await command.ExecuteScalarAsync(cancellationToken);
            }
            catch (Exception exception)
            {
                database = exception.GetType().Name;
            }

            try
            {
                await cache.SetStringAsync(
                    "health:ping",
                    DateTimeOffset.UtcNow.ToUnixTimeMilliseconds().ToString(),
                    new DistributedCacheEntryOptions
                    {
                        AbsoluteExpirationRelativeToNow = TimeSpan.FromSeconds(15),
                    },
                    cancellationToken);
            }
            catch (Exception exception)
            {
                redis = exception.GetType().Name;
            }

            var healthy = database == "ok" && redis == "ok";
            var payload = new { status = healthy ? "ready" : "degraded", database, redis };
            return healthy ? Results.Ok(payload) : Results.Json(payload, statusCode: 503);
        });

        return app;
    }
}
