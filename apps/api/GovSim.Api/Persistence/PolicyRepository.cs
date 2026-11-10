using System.Globalization;
using System.Text.Json.Nodes;
using GovSim.Api.Validation;
using Npgsql;
using NpgsqlTypes;

namespace GovSim.Api.Persistence;

public sealed class PolicyRepository(NpgsqlDataSource dataSource)
{
    private const string SelectColumns =
        "id, jurisdiction_id, policy_id, version, schema_version, effective_from, checksum, policy::text, created_at";

    public async Task<PolicyDocument?> GetLatestAsync(
        string jurisdictionId,
        CancellationToken cancellationToken)
    {
        await using var command = dataSource.CreateCommand(
            $"SELECT {SelectColumns} FROM policies WHERE jurisdiction_id = @jurisdiction ORDER BY version DESC LIMIT 1");
        command.Parameters.AddWithValue("jurisdiction", jurisdictionId);
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        return await reader.ReadAsync(cancellationToken) ? Map(reader) : null;
    }

    public async Task<PolicyDocument?> GetVersionAsync(
        string jurisdictionId,
        string policyId,
        int version,
        CancellationToken cancellationToken)
    {
        await using var command = dataSource.CreateCommand(
            $"""
             SELECT {SelectColumns} FROM policies
             WHERE jurisdiction_id = @jurisdiction AND policy_id = @policy AND version = @version
             """);
        command.Parameters.AddWithValue("jurisdiction", jurisdictionId);
        command.Parameters.AddWithValue("policy", policyId);
        command.Parameters.AddWithValue("version", version);
        await using var reader = await command.ExecuteReaderAsync(cancellationToken);
        return await reader.ReadAsync(cancellationToken) ? Map(reader) : null;
    }

    public async Task<PolicyDocument> InsertAsync(
        JsonNode policy,
        string checksum,
        CancellationToken cancellationToken)
    {
        var jurisdiction = policy.StringAt("jurisdictionId")
            ?? throw new ArgumentException("jurisdictionId is required", nameof(policy));
        var policyId = policy.StringAt("id")
            ?? throw new ArgumentException("id is required", nameof(policy));
        var version = policy.IntAt("version")
            ?? throw new ArgumentException("version is required", nameof(policy));
        var schemaVersion = policy.StringAt("schemaVersion")
            ?? throw new ArgumentException("schemaVersion is required", nameof(policy));
        var effectiveFrom = DateOnly.ParseExact(
            policy.StringAt("effectiveFrom") ?? string.Empty,
            "yyyy-MM-dd",
            CultureInfo.InvariantCulture);

        const string sql =
            """
            INSERT INTO policies
                (jurisdiction_id, policy_id, version, schema_version, effective_from, checksum, policy)
            VALUES
                (@jurisdiction, @policy, @version, @schemaVersion, @effectiveFrom, @checksum, @payload)
            RETURNING id, created_at
            """;

        await using var command = dataSource.CreateCommand(sql);
        command.Parameters.AddWithValue("jurisdiction", jurisdiction);
        command.Parameters.AddWithValue("policy", policyId);
        command.Parameters.AddWithValue("version", version);
        command.Parameters.AddWithValue("schemaVersion", schemaVersion);
        command.Parameters.AddWithValue("effectiveFrom", NpgsqlDbType.Date, effectiveFrom);
        command.Parameters.AddWithValue("checksum", checksum);
        command.Parameters.Add(new NpgsqlParameter("payload", NpgsqlDbType.Jsonb)
        {
            Value = policy.ToJsonString(),
        });

        try
        {
            await using var reader = await command.ExecuteReaderAsync(cancellationToken);
            if (!await reader.ReadAsync(cancellationToken))
            {
                throw new InvalidOperationException("insert did not return a policy row");
            }

            return new PolicyDocument(
                reader.GetGuid(0),
                jurisdiction,
                policyId,
                version,
                schemaVersion,
                effectiveFrom,
                checksum,
                policy,
                reader.GetFieldValue<DateTimeOffset>(1));
        }
        catch (PostgresException exception) when (exception.SqlState == PostgresErrorCodes.UniqueViolation)
        {
            throw new DocumentConflictException(
                $"policy {jurisdiction}/{policyId} version {version} already exists");
        }
    }

    private static PolicyDocument Map(NpgsqlDataReader reader) => new(
        reader.GetGuid(0),
        reader.GetString(1),
        reader.GetString(2),
        reader.GetInt32(3),
        reader.GetString(4),
        reader.GetFieldValue<DateOnly>(5),
        reader.IsDBNull(6) ? null : reader.GetString(6),
        JsonNode.Parse(reader.GetString(7))
            ?? throw new InvalidOperationException("stored policy is not valid JSON"),
        reader.GetFieldValue<DateTimeOffset>(8));
}
