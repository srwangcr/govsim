using System.Globalization;
using System.Text.Json.Nodes;
using GovSim.Api.Validation;
using Npgsql;
using NpgsqlTypes;

namespace GovSim.Api.Persistence;

public sealed class CountryRepository(NpgsqlDataSource dataSource)
{
    private const string SelectColumns =
        "iso3, version, schema_version, effective_from, checksum, profile::text, created_at";

    public async Task<CountryDocument?> GetLatestAsync(string iso3, CancellationToken cancellationToken)
    {
        await using var command = dataSource.CreateCommand(
            $"SELECT {SelectColumns} FROM countries WHERE iso3 = @iso3 ORDER BY version DESC LIMIT 1");
        command.Parameters.AddWithValue("iso3", iso3.ToUpperInvariant());
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        return await reader.ReadAsync(cancellationToken) ? Map(reader) : null;
    }

    public async Task<CountryDocument?> GetVersionAsync(
        string iso3,
        int version,
        CancellationToken cancellationToken)
    {
        await using var command = dataSource.CreateCommand(
            $"SELECT {SelectColumns} FROM countries WHERE iso3 = @iso3 AND version = @version");
        command.Parameters.AddWithValue("iso3", iso3.ToUpperInvariant());
        command.Parameters.AddWithValue("version", version);
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        return await reader.ReadAsync(cancellationToken) ? Map(reader) : null;
    }

    public async Task<IReadOnlyList<CountrySummary>> ListLatestAsync(
        int limit,
        CancellationToken cancellationToken)
    {
        await using var command = dataSource.CreateCommand(
            """
            SELECT DISTINCT ON (iso3)
                iso3,
                profile -> 'country' ->> 'name'       AS name,
                profile -> 'country' ->> 'currency'   AS currency,
                version,
                schema_version,
                effective_from,
                created_at
            FROM countries
            ORDER BY iso3, version DESC
            LIMIT @limit
            """);
        command.Parameters.AddWithValue("limit", Math.Clamp(limit, 1, 200));

        var results = new List<CountrySummary>();
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        while (await reader.ReadAsync(cancellationToken))
        {
            results.Add(new CountrySummary(
                reader.GetString(0),
                reader.GetString(1),
                reader.GetString(2),
                reader.GetInt32(3),
                reader.GetString(4),
                reader.GetFieldValue<DateOnly>(5),
                reader.GetFieldValue<DateTimeOffset>(6)));
        }
        return results;
    }

    public async Task<CountryDocument> InsertAsync(
        JsonNode profile,
        string checksum,
        CancellationToken cancellationToken)
    {
        var iso3 = profile.StringAt("country", "iso3")
            ?? throw new ArgumentException("country.iso3 is required", nameof(profile));
        var version = profile.IntAt("version")
            ?? throw new ArgumentException("version is required", nameof(profile));
        var schemaVersion = profile.StringAt("schemaVersion")
            ?? throw new ArgumentException("schemaVersion is required", nameof(profile));
        var effectiveFrom = DateOnly.ParseExact(
            profile.StringAt("effectiveFrom") ?? string.Empty,
            "yyyy-MM-dd",
            CultureInfo.InvariantCulture);

        const string sql =
            """
            INSERT INTO countries (iso3, version, schema_version, effective_from, checksum, profile)
            VALUES (@iso3, @version, @schemaVersion, @effectiveFrom, @checksum, @profile)
            RETURNING created_at
            """;

        await using var command = dataSource.CreateCommand(sql);
        command.Parameters.AddWithValue("iso3", iso3.ToUpperInvariant());
        command.Parameters.AddWithValue("version", version);
        command.Parameters.AddWithValue("schemaVersion", schemaVersion);
        command.Parameters.AddWithValue("effectiveFrom", NpgsqlDbType.Date, effectiveFrom);
        command.Parameters.AddWithValue("checksum", checksum);
        command.Parameters.Add(new NpgsqlParameter("profile", NpgsqlDbType.Jsonb)
        {
            Value = profile.ToJsonString(),
        });

        try
        {
            var createdAt = (DateTimeOffset)(await command.ExecuteScalarAsync(cancellationToken)
                ?? throw new InvalidOperationException("insert did not return created_at"));
            return new CountryDocument(
                iso3.ToUpperInvariant(),
                version,
                schemaVersion,
                effectiveFrom,
                checksum,
                profile,
                createdAt);
        }
        catch (PostgresException exception) when (exception.SqlState == PostgresErrorCodes.UniqueViolation)
        {
            throw new DocumentConflictException(
                $"country {iso3} version {version} already exists");
        }
    }

    private static CountryDocument Map(NpgsqlDataReader reader) => new(
        reader.GetString(0),
        reader.GetInt32(1),
        reader.GetString(2),
        reader.GetFieldValue<DateOnly>(3),
        reader.IsDBNull(4) ? null : reader.GetString(4),
        JsonNode.Parse(reader.GetString(5))
            ?? throw new InvalidOperationException("stored country profile is not valid JSON"),
        reader.GetFieldValue<DateTimeOffset>(6));
}
