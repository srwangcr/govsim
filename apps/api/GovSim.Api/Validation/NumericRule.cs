using System.Linq.Expressions;
using System.Text.Json.Nodes;

namespace GovSim.Api.Validation;

/// <summary>
/// Reglas numéricas compiladas con Expression Trees. La misma regla se usa en
/// validación de entrada y puede reutilizarse para filtros de consulta sin
/// duplicar la semántica.
/// </summary>
public static class NumericRule
{
    public static Func<decimal, bool> Between(decimal minimum, decimal maximum)
    {
        var value = Expression.Parameter(typeof(decimal), "value");
        var body = Expression.AndAlso(
            Expression.GreaterThanOrEqual(value, Expression.Constant(minimum)),
            Expression.LessThanOrEqual(value, Expression.Constant(maximum)));
        return Expression.Lambda<Func<decimal, bool>>(body, value).Compile();
    }
}

public static class JsonAccess
{
    public static JsonNode? At(this JsonNode? node, params string[] path)
    {
        var current = node;
        foreach (var segment in path)
        {
            if (current is not JsonObject obj) return null;
            current = obj[segment];
        }
        return current;
    }

    public static JsonArray? ArrayAt(this JsonNode? node, params string[] path) =>
        node.At(path) as JsonArray;

    public static string? StringAt(this JsonNode? node, params string[] path)
    {
        var target = node.At(path);
        return target is JsonValue value && value.TryGetValue<string>(out var text) ? text : null;
    }

    public static decimal? DecimalAt(this JsonNode? node, params string[] path)
    {
        var target = node.At(path);
        return target is JsonValue value && value.TryGetValue<decimal>(out var number) ? number : null;
    }

    public static int? IntAt(this JsonNode? node, params string[] path)
    {
        var target = node.At(path);
        return target is JsonValue value && value.TryGetValue<int>(out var number) ? number : null;
    }

    public static bool? BoolAt(this JsonNode? node, params string[] path)
    {
        var target = node.At(path);
        return target is JsonValue value && value.TryGetValue<bool>(out var flag) ? flag : null;
    }

    public static IEnumerable<JsonObject> Objects(this JsonArray? array) =>
        array?.OfType<JsonObject>() ?? [];
}
