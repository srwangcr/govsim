using System.Text.Json.Nodes;
using GovSim.Api.Validation;
using Npgsql;
using NpgsqlTypes;

namespace GovSim.Api.Persistence;

public sealed class ScenarioRepository(NpgsqlDataSource dataSource)
{
    public async Task<ScenarioDocument> InsertAsync(
        string countryIso3,
        CreateScenarioRequest request,
        string checksum,
        CancellationToken cancellationToken)
    {
        var policyId = request.Policy.StringAt("id")
            ?? throw new ArgumentException("policy.id is required", nameof(request));
        var policyVersion = request.Policy.IntAt("version")
            ?? throw new ArgumentException("policy.version is required", nameof(request));

        const string sql =
            """
            INSERT INTO scenarios
                (country_iso3, policy_id, policy_version, config_fingerprint, checksum, policy, result)
            VALUES
                (@iso3, @policyId, @policyVersion, @fingerprint, @checksum, @policy, @result)
            RETURNING id, created_at
            """;

        await using var command = dataSource.CreateCommand(sql);
        command.Parameters.AddWithValue("iso3", countryIso3.ToUpperInvariant());
        command.Parameters.AddWithValue("policyId", policyId);
        command.Parameters.AddWithValue("policyVersion", policyVersion);
        command.Parameters.AddWithValue("fingerprint",
            (object?)request.ConfigFingerprint ?? DBNull.Value);
        command.Parameters.AddWithValue("checksum", checksum);
        command.Parameters.Add(new NpgsqlParameter("policy", NpgsqlDbType.Jsonb)
        {
            Value = request.Policy.ToJsonString(),
        });
        command.Parameters.Add(new NpgsqlParameter("result", NpgsqlDbType.Jsonb)
        {
            Value = request.Result is null ? DBNull.Value : request.Result.ToJsonString(),
        });

        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        if (!await reader.ReadAsync(cancellationToken))
        {
            throw new InvalidOperationException("insert did not return a scenario row");
        }

        return new ScenarioDocument(
            reader.GetGuid(0),
            countryIso3.ToUpperInvariant(),
            policyId,
            policyVersion,
            request.ConfigFingerprint,
            checksum,
            request.Policy,
            request.Result,
            reader.GetFieldValue<DateTimeOffset>(1));
    }

    public async Task<IReadOnlyList<ScenarioDocument>> ListAsync(
        string countryIso3,
        int limit,
        CancellationToken cancellationToken)
    {
        const string sql =
            """
            SELECT id, country_iso3, policy_id, policy_version, config_fingerprint, checksum,
                   policy::text, result::text, created_at
            FROM scenarios
            WHERE country_iso3 = @iso3
            ORDER BY created_at DESC
            LIMIT @limit
            """;

        await using var command = dataSource.CreateCommand(sql);
        command.Parameters.AddWithValue("iso3", countryIso3.ToUpperInvariant());
        command.Parameters.AddWithValue("limit", Math.Clamp(limit, 1, 100));

        var scenarios = new List<ScenarioDocument>();
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        while (await reader.ReadAsync(cancellationToken))
        {
            scenarios.Add(new ScenarioDocument(
                reader.GetGuid(0),
                reader.GetString(1),
                reader.GetString(2),
                reader.GetInt32(3),
                reader.IsDBNull(4) ? null : reader.GetString(4),
                reader.IsDBNull(5) ? null : reader.GetString(5),
                JsonNode.Parse(reader.GetString(6))
                    ?? throw new InvalidOperationException("stored scenario policy is invalid"),
                reader.IsDBNull(7) ? null : JsonNode.Parse(reader.GetString(7)),
                reader.GetFieldValue<DateTimeOffset>(8)));
        }
        return scenarios;
    }
}
