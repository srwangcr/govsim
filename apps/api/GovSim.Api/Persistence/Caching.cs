using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.Extensions.Caching.Distributed;

namespace GovSim.Api.Persistence;

public sealed class DocumentConflictException(string message) : Exception(message);

public sealed class DocumentNotFoundException(string message) : Exception(message);

public sealed class Checksum
{
    private static readonly JsonSerializerOptions Compact = new() { WriteIndented = false };

    public string Compute(JsonNode document)
    {
        var payload = document.ToJsonString(Compact);
        return Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(payload))).ToLowerInvariant();
    }
}

public interface IJsonCache
{
    ValueTask<T?> GetAsync<T>(string key, CancellationToken cancellationToken);
    ValueTask SetAsync<T>(string key, T value, CancellationToken cancellationToken);
    ValueTask RemoveAsync(string key, CancellationToken cancellationToken);
}

/// <summary>
/// Redis es una optimización, nunca una dependencia dura: si falla, la API
/// continúa sirviendo desde PostgreSQL y registra el fallo.
/// </summary>
public sealed class JsonCache(
    IDistributedCache cache,
    IConfiguration configuration,
    ILogger<JsonCache> logger) : IJsonCache
{
    private static readonly JsonSerializerOptions Options = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
    };

    private readonly TimeSpan _ttl = TimeSpan.FromSeconds(
        configuration.GetValue("Cache:CountryTtlSeconds", 300));

    public async ValueTask<T?> GetAsync<T>(string key, CancellationToken cancellationToken)
    {
        try
        {
            var payload = await cache.GetStringAsync(key, cancellationToken);
            return payload is null ? default : JsonSerializer.Deserialize<T>(payload, Options);
        }
        catch (Exception exception)
        {
            logger.LogWarning(exception, "cache read failed for {Key}", key);
            return default;
        }
    }

    public async ValueTask SetAsync<T>(string key, T value, CancellationToken cancellationToken)
    {
        try
        {
            var payload = JsonSerializer.Serialize(value, Options);
            await cache.SetStringAsync(
                key,
                payload,
                new DistributedCacheEntryOptions { AbsoluteExpirationRelativeToNow = _ttl },
                cancellationToken);
        }
        catch (Exception exception)
        {
            logger.LogWarning(exception, "cache write failed for {Key}", key);
        }
    }

    public async ValueTask RemoveAsync(string key, CancellationToken cancellationToken)
    {
        try
        {
            await cache.RemoveAsync(key, cancellationToken);
        }
        catch (Exception exception)
        {
            logger.LogWarning(exception, "cache eviction failed for {Key}", key);
        }
    }
}
