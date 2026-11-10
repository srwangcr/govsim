using System.Text.Json.Nodes;

namespace GovSim.Api.Persistence;

public sealed record CountryDocument(
    string Iso3,
    int Version,
    string SchemaVersion,
    DateOnly EffectiveFrom,
    string? Checksum,
    JsonNode Profile,
    DateTimeOffset CreatedAt);

public sealed record CountrySummary(
    string Iso3,
    string Name,
    string Currency,
    int Version,
    string SchemaVersion,
    DateOnly EffectiveFrom,
    DateTimeOffset CreatedAt);

public sealed record PolicyDocument(
    Guid Id,
    string JurisdictionId,
    string PolicyId,
    int Version,
    string SchemaVersion,
    DateOnly EffectiveFrom,
    string? Checksum,
    JsonNode Policy,
    DateTimeOffset CreatedAt);

public sealed record ScenarioDocument(
    Guid Id,
    string CountryIso3,
    string PolicyId,
    int PolicyVersion,
    string? ConfigFingerprint,
    string? Checksum,
    JsonNode Policy,
    JsonNode? Result,
    DateTimeOffset CreatedAt);

public sealed record CreateScenarioRequest(
    JsonNode Policy,
    JsonNode? Result,
    string? ConfigFingerprint);
