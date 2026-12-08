// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using Json.Schema;

namespace AgentHooks;

/// <summary>Validates wire JSON against the embedded schemas generated from the draft TypeSpec.</summary>
internal static class Schemas
{
    private const string Prefix = "AgentHooks.Schemas.";
    private static readonly EvaluationOptions Flag = new() { RequireFormatValidation = true };
    private static readonly EvaluationOptions List = new() { RequireFormatValidation = true, OutputFormat = OutputFormat.List };

    // Built together against a private registry so cross-document $refs resolve without mutating SchemaRegistry.Global.
    private static readonly Lazy<IReadOnlyDictionary<string, JsonSchema>> All = new(() =>
    {
        var options = new BuildOptions { SchemaRegistry = new SchemaRegistry() };
        return typeof(Schemas).Assembly.GetManifestResourceNames()
            .Where(n => n.StartsWith(Prefix, StringComparison.Ordinal))
            .Select(n => n[Prefix.Length..^".json".Length])
            .ToDictionary(n => n, n => JsonSchema.FromText(ReadText(n), options), StringComparer.Ordinal);
    });

    private static readonly Lazy<IReadOnlyDictionary<string, JsonObject>> Documents = new(() =>
        typeof(Schemas).Assembly.GetManifestResourceNames()
            .Where(n => n.StartsWith(Prefix, StringComparison.Ordinal))
            .Select(n => n[Prefix.Length..^".json".Length])
            .ToDictionary(n => n, n => JsonNode.Parse(ReadText(n))!.AsObject(), StringComparer.Ordinal));

    /// <summary>True when <paramref name="value"/> satisfies the schema generated for the TypeSpec model <paramref name="schema"/>.</summary>
    internal static bool IsValid(JsonNode? value, string schema) => IsValid(HookSerializer.Element(value), schema);

    /// <summary>True when <paramref name="value"/> satisfies the schema generated for the TypeSpec model <paramref name="schema"/>.</summary>
    internal static bool IsValid(JsonElement value, string schema) =>
        Load(schema).Evaluate(value, Flag).IsValid;

    /// <summary>The failing instance locations and messages of <paramref name="value"/>.</summary>
    internal static IReadOnlyList<(string Pointer, string Message)> Errors(JsonNode? value, string schema) =>
        Errors(HookSerializer.Element(value), schema);

    /// <summary>The failing instance locations and messages of <paramref name="value"/>.</summary>
    internal static IReadOnlyList<(string Pointer, string Message)> Errors(JsonElement value, string schema) =>
        DetailedErrors(value, schema).Select(e => (e.Pointer, e.Message)).Distinct().ToList();

    /// <summary>The failing instance locations, schema keywords, and messages of <paramref name="value"/>.</summary>
    internal static IReadOnlyList<(string Pointer, string Keyword, string Message)> DetailedErrors(JsonNode? value, string schema) =>
        DetailedErrors(HookSerializer.Element(value), schema);

    /// <summary>The failing instance locations, schema keywords, and messages of <paramref name="value"/>.</summary>
    internal static IReadOnlyList<(string Pointer, string Keyword, string Message)> DetailedErrors(JsonElement value, string schema)
    {
        var result = Load(schema).Evaluate(value, List);
        if (result.IsValid) return [];
        return (result.Details ?? [])
            .Where(d => d.Errors is { Count: > 0 })
            .SelectMany(d => d.Errors!.Select(kvp => (d.InstanceLocation.ToString(), kvp.Key, kvp.Value)))
            .Distinct()
            .ToList();
    }

    /// <summary>
    /// Restricts a JSON Pointer to schema-declared property names and numeric array indices, stopping at the nearest
    /// trusted container so request-controlled keys never appear in payload-free diagnostics.
    /// </summary>
    internal static string SanitizePointer(string pointer, string schema)
    {
        if (string.IsNullOrEmpty(pointer) || !Documents.Value.TryGetValue(schema, out var root))
            return "";
        var current = Expand(root, [root]);
        var trusted = new List<string>();
        foreach (var rawSegment in pointer.TrimStart('/').Split('/', StringSplitOptions.RemoveEmptyEntries))
        {
            var segment = rawSegment.Replace("~1", "/", StringComparison.Ordinal).Replace("~0", "~", StringComparison.Ordinal);
            var next = new List<JsonObject>();
            foreach (var node in current)
            {
                if (node["properties"] is JsonObject properties &&
                    properties.TryGetPropertyValue(segment, out var propNode) &&
                    propNode is JsonObject propSchema)
                {
                    next.Add(propSchema);
                }
            }
            if (next.Count > 0)
            {
                trusted.Add(segment);
                current = Expand(root, next);
                continue;
            }
            if (segment.Length > 0 && segment.All(char.IsAsciiDigit))
            {
                foreach (var node in current)
                {
                    if (node["items"] is JsonObject itemSchema)
                        next.Add(itemSchema);
                }
                if (next.Count > 0)
                {
                    trusted.Add(segment);
                    current = Expand(root, next);
                    continue;
                }
            }
            break;
        }
        return trusted.Count == 0 ? "" : "/" + string.Join('/', trusted);

        static List<JsonObject> Expand(JsonObject rootDoc, IEnumerable<JsonObject> seeds)
        {
            var expanded = new List<JsonObject>();
            var visited = new HashSet<JsonObject>(ReferenceEqualityComparer.Instance);
            var stack = new Stack<JsonObject>(seeds);
            while (stack.TryPop(out var node))
            {
                if (!visited.Add(node)) continue;
                expanded.Add(node);
                if (node["$ref"] is JsonValue r && r.TryGetValue(out string? reference) &&
                    reference.StartsWith("#/$defs/", StringComparison.Ordinal) &&
                    rootDoc["$defs"]?[reference["#/$defs/".Length..]] is JsonObject target)
                {
                    stack.Push(target);
                }
                foreach (var applicator in new[] { "allOf", "anyOf", "oneOf" })
                {
                    if (node[applicator] is JsonArray branches)
                    {
                        foreach (var branch in branches.OfType<JsonObject>())
                            stack.Push(branch);
                    }
                }
            }
            return expanded;
        }
    }

    /// <summary>The raw schema document, for structural walks.</summary>
    internal static JsonObject Document(string name) => JsonNode.Parse(ReadText(name))!.AsObject();

    internal static HashSet<string> EmbeddedNames() => typeof(Schemas).Assembly.GetManifestResourceNames()
        .Where(n => n.StartsWith(Prefix, StringComparison.Ordinal) && n.EndsWith(".json", StringComparison.Ordinal))
        .Select(n => n[Prefix.Length..^".json".Length])
        .ToHashSet(StringComparer.Ordinal);

    internal static string ReadRawText(string name) => ReadText(name);

    internal static void VerifyLoaded(string schema) => _ = Load(schema);

    private static string ReadText(string name)
    {
        using var stream = typeof(Schemas).Assembly.GetManifestResourceStream($"{Prefix}{name}.json")
            ?? throw new InvalidOperationException($"Missing generated schema: {name}.");
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }

    private static JsonSchema Load(string schema) =>
        All.Value.TryGetValue(schema, out var loaded) ? loaded : throw new InvalidOperationException($"Missing generated schema: {schema}.");
}
