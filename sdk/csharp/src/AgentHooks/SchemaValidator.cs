// Copyright (c) Microsoft. All rights reserved.

using System.Collections.Concurrent;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace AgentHooks;

/// <summary>
/// Minimal JSON Schema 2020-12 validator covering exactly the keywords the generated draft schemas use.
/// Loading fails on any other assertion or applicator keyword so a schema change cannot silently skip validation.
/// Error messages never echo instance values: only schema-declared names and constraints.
/// </summary>
internal sealed class SchemaValidator
{
    private static readonly HashSet<string> Supported = new(StringComparer.Ordinal)
    {
        // Identifiers and annotations.
        "$schema", "$id", "$defs", "$comment", "title", "description", "default", "examples", "deprecated", "readOnly", "writeOnly",
        // Applicators.
        "$ref", "allOf", "anyOf", "oneOf", "not", "if", "then", "else",
        "properties", "additionalProperties", "propertyNames", "unevaluatedProperties", "items",
        // Assertions.
        "type", "const", "enum", "format", "pattern", "minLength", "maxLength",
        "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "minItems", "maxItems", "uniqueItems", "required",
    };

    private static readonly Regex DateTime = new(
        @"^([0-9]{4})-([0-9]{2})-([0-9]{2})[Tt]([0-9]{2}):([0-9]{2}):([0-9]{2})(\.[0-9]+)?([Zz]|[+-]([0-9]{2}):([0-9]{2}))$",
        RegexOptions.CultureInvariant);

    private readonly Dictionary<string, JsonObject> _byId = new(StringComparer.Ordinal);
    private readonly ConcurrentDictionary<string, Regex> _patterns = new(StringComparer.Ordinal);

    internal SchemaValidator(IEnumerable<JsonObject> documents)
    {
        foreach (var document in documents)
        {
            CheckKeywords(document, "#");
            if (document["$id"] is JsonValue id && id.TryGetValue(out string? uri))
                _byId[uri] = document;
        }
    }

    /// <summary>Forces lazy <see cref="JsonNode"/> initialization so the shared documents are safe for concurrent reads.</summary>
    internal static T Materialize<T>(T node) where T : JsonNode
    {
        switch (node)
        {
            case JsonObject obj:
                foreach (var (_, child) in obj) if (child is not null) Materialize(child);
                break;
            case JsonArray array:
                foreach (var child in array) if (child is not null) Materialize(child);
                break;
        }
        return node;
    }

    internal readonly record struct Error(string Pointer, string Keyword, string Message);

    /// <summary>Validates <paramref name="instance"/> against the root of <paramref name="document"/>; collects errors when a list is given.</summary>
    internal bool Validate(JsonElement instance, JsonObject document, List<Error>? errors) =>
        Eval(instance, document, document, "", errors, null);

    private bool Eval(JsonElement instance, JsonNode? schemaNode, JsonObject doc, string pointer, List<Error>? errors, HashSet<string>? evaluated)
    {
        if (schemaNode is JsonValue boolean && boolean.TryGetValue(out bool allowed))
        {
            if (!allowed) errors?.Add(new(pointer, "false", "All values fail against the false schema"));
            return allowed;
        }
        if (schemaNode is not JsonObject schema)
            throw new InvalidOperationException("Malformed generated schema: expected an object or boolean schema.");

        var valid = true;
        var isObject = instance.ValueKind == JsonValueKind.Object;
        var local = isObject ? new HashSet<string>(StringComparer.Ordinal) : null;

        void Fail(string keyword, string message, string? at = null)
        {
            valid = false;
            errors?.Add(new(at ?? pointer, keyword, message));
        }

        // In-place applicators first: their annotations feed unevaluatedProperties.
        if (schema["$ref"] is JsonValue refValue && refValue.TryGetValue(out string? reference))
        {
            var (target, targetDoc) = Resolve(reference, doc);
            if (!Eval(instance, target, targetDoc, pointer, errors, local)) valid = false;
            if (!valid && errors is null) return false;
        }

        if (schema["allOf"] is JsonArray allOf)
        {
            foreach (var branch in allOf)
            {
                if (!Eval(instance, branch, doc, pointer, errors, local)) valid = false;
                if (!valid && errors is null) return false;
            }
        }

        if (schema["anyOf"] is JsonArray anyOf)
        {
            var branchErrors = errors is null ? null : new List<Error>();
            var passed = 0;
            foreach (var branch in anyOf)
            {
                var branchEvaluated = local is null ? null : new HashSet<string>(StringComparer.Ordinal);
                if (Eval(instance, branch, doc, pointer, branchErrors, branchEvaluated))
                {
                    passed++;
                    if (branchEvaluated is not null) local!.UnionWith(branchEvaluated);
                }
            }
            if (passed == 0)
            {
                if (branchErrors is not null) errors!.AddRange(branchErrors);
                Fail("anyOf", "No subschema in anyOf matched");
                if (errors is null) return false;
            }
        }

        if (schema["oneOf"] is JsonArray oneOf)
        {
            var branchErrors = errors is null ? null : new List<Error>();
            var passed = 0;
            foreach (var branch in oneOf)
            {
                var branchEvaluated = local is null ? null : new HashSet<string>(StringComparer.Ordinal);
                if (Eval(instance, branch, doc, pointer, branchErrors, branchEvaluated))
                {
                    passed++;
                    if (branchEvaluated is not null) local!.UnionWith(branchEvaluated);
                }
            }
            if (passed != 1)
            {
                if (passed == 0 && branchErrors is not null) errors!.AddRange(branchErrors);
                Fail("oneOf", $"Expected exactly one subschema in oneOf to match, but {passed} matched");
                if (errors is null) return false;
            }
        }

        if (schema.TryGetPropertyValue("not", out var notSchema) && Eval(instance, notSchema, doc, pointer, null, null))
        {
            Fail("not", "Value must not match the schema in not");
            if (errors is null) return false;
        }

        if (schema.TryGetPropertyValue("if", out var ifSchema))
        {
            var conditionEvaluated = local is null ? null : new HashSet<string>(StringComparer.Ordinal);
            var matched = Eval(instance, ifSchema, doc, pointer, null, conditionEvaluated);
            if (matched && conditionEvaluated is not null) local!.UnionWith(conditionEvaluated);
            var branch = matched ? "then" : "else";
            if (schema.TryGetPropertyValue(branch, out var branchSchema) &&
                !Eval(instance, branchSchema, doc, pointer, errors, local))
            {
                valid = false;
                if (errors is null) return false;
            }
        }

        if (schema["type"] is { } type && !MatchesType(instance, type))
        {
            Fail("type", $"Value is \"{TypeName(instance)}\" but should be {Describe(type)}");
            if (errors is null) return false;
        }

        if (schema.TryGetPropertyValue("const", out var constant) && !JsonEquals(instance, constant))
        {
            Fail("const", $"Expected {Describe(constant)}");
            if (errors is null) return false;
        }

        if (schema["enum"] is JsonArray choices && !choices.Any(c => JsonEquals(instance, c)))
        {
            Fail("enum", $"Value should match one of the values specified by the enum {Describe(choices)}");
            if (errors is null) return false;
        }

        if (instance.ValueKind == JsonValueKind.String)
        {
            var text = instance.GetString()!;
            if (schema["format"] is JsonValue format && format.TryGetValue(out string? formatName) && !MatchesFormat(text, formatName))
            {
                Fail("format", $"Value does not match format \"{formatName}\"");
                if (errors is null) return false;
            }
            if (schema["pattern"] is JsonValue pattern && pattern.TryGetValue(out string? regex) && !Pattern(regex).IsMatch(text))
            {
                Fail("pattern", $"The string value does not match the pattern {Describe(pattern)}");
                if (errors is null) return false;
            }
            if (schema["minLength"] is JsonValue || schema["maxLength"] is JsonValue)
            {
                var length = CodePoints(text);
                if (schema["minLength"] is JsonValue minLength && length < minLength.GetValue<long>())
                    Fail("minLength", $"Value should be at least {minLength.GetValue<long>()} characters");
                if (schema["maxLength"] is JsonValue maxLength && length > maxLength.GetValue<long>())
                    Fail("maxLength", $"Value should be at most {maxLength.GetValue<long>()} characters");
                if (!valid && errors is null) return false;
            }
        }

        if (instance.ValueKind == JsonValueKind.Number)
        {
            var number = Number(instance);
            if (schema["minimum"] is JsonValue minimum && number < Number(minimum))
                Fail("minimum", $"Value should be greater than or equal to {Number(minimum).ToString(CultureInfo.InvariantCulture)}");
            if (schema["maximum"] is JsonValue maximum && number > Number(maximum))
                Fail("maximum", $"Value should be less than or equal to {Number(maximum).ToString(CultureInfo.InvariantCulture)}");
            if (schema["exclusiveMinimum"] is JsonValue exclusiveMinimum && number <= Number(exclusiveMinimum))
                Fail("exclusiveMinimum", $"Value should be greater than {Number(exclusiveMinimum).ToString(CultureInfo.InvariantCulture)}");
            if (schema["exclusiveMaximum"] is JsonValue exclusiveMaximum && number >= Number(exclusiveMaximum))
                Fail("exclusiveMaximum", $"Value should be less than {Number(exclusiveMaximum).ToString(CultureInfo.InvariantCulture)}");
            if (!valid && errors is null) return false;
        }

        if (instance.ValueKind == JsonValueKind.Array)
        {
            var count = instance.GetArrayLength();
            if (schema["minItems"] is JsonValue minItems && count < minItems.GetValue<long>())
                Fail("minItems", $"Value should have at least {minItems.GetValue<long>()} items");
            if (schema["maxItems"] is JsonValue maxItems && count > maxItems.GetValue<long>())
                Fail("maxItems", $"Value should have at most {maxItems.GetValue<long>()} items");
            if (schema["uniqueItems"] is JsonValue unique && unique.GetValue<bool>() && HasDuplicate(instance))
                Fail("uniqueItems", "Found duplicate items");
            if (!valid && errors is null) return false;

            if (schema.TryGetPropertyValue("items", out var items))
            {
                var index = 0;
                foreach (var item in instance.EnumerateArray())
                {
                    if (!Eval(item, items, doc, $"{pointer}/{index}", errors, null))
                    {
                        valid = false;
                        if (errors is null) return false;
                    }
                    index++;
                }
            }
        }

        if (isObject)
        {
            if (schema["required"] is JsonArray required)
            {
                var missing = required.Select(r => r!.GetValue<string>()).Where(r => !instance.TryGetProperty(r, out _)).ToList();
                if (missing.Count > 0)
                {
                    Fail("required", $"Required properties [{string.Join(", ", missing.Select(m => $"\"{m}\""))}] are not present");
                    if (errors is null) return false;
                }
            }

            var properties = schema["properties"] as JsonObject;
            foreach (var property in instance.EnumerateObject())
            {
                var childPointer = $"{pointer}/{Escape(property.Name)}";
                if (properties is not null && properties.TryGetPropertyValue(property.Name, out var propertySchema))
                {
                    local!.Add(property.Name);
                    if (!Eval(property.Value, propertySchema, doc, childPointer, errors, null)) valid = false;
                }
                else if (schema.TryGetPropertyValue("additionalProperties", out var additional))
                {
                    local!.Add(property.Name);
                    if (!Eval(property.Value, additional, doc, childPointer, errors, null)) valid = false;
                }
                if (!valid && errors is null) return false;

                if (schema.TryGetPropertyValue("propertyNames", out var names) &&
                    !Eval(JsonSerializer.SerializeToElement(property.Name), names, doc, pointer, null, null))
                {
                    Fail("propertyNames", "Property name does not satisfy propertyNames");
                    if (errors is null) return false;
                }
            }

            // Last: sees every property claimed by this schema object and its passing in-place subschemas.
            if (schema.TryGetPropertyValue("unevaluatedProperties", out var unevaluated))
            {
                foreach (var property in instance.EnumerateObject())
                {
                    if (local!.Contains(property.Name)) continue;
                    if (!Eval(property.Value, unevaluated, doc, $"{pointer}/{Escape(property.Name)}", errors, null))
                    {
                        valid = false;
                        if (errors is null) return false;
                    }
                }
                foreach (var property in instance.EnumerateObject())
                    local!.Add(property.Name);
            }

            if (valid && evaluated is not null) evaluated.UnionWith(local!);
        }

        return valid;
    }

    private (JsonNode Schema, JsonObject Document) Resolve(string reference, JsonObject doc)
    {
        var hash = reference.IndexOf('#', StringComparison.Ordinal);
        var resource = hash < 0 ? reference : reference[..hash];
        var fragment = hash < 0 ? "" : reference[(hash + 1)..];
        var target = doc;
        if (resource.Length > 0)
        {
            var baseUri = doc["$id"] is JsonValue id && id.TryGetValue(out string? docId) ? new Uri(docId) : null;
            var absolute = baseUri is null ? resource : new Uri(baseUri, resource).ToString();
            if (!_byId.TryGetValue(absolute, out target!))
                throw new InvalidOperationException($"Unresolvable generated schema reference: {reference}.");
        }
        JsonNode? node = target;
        foreach (var segment in Uri.UnescapeDataString(fragment).Split('/', StringSplitOptions.RemoveEmptyEntries))
        {
            var key = segment.Replace("~1", "/", StringComparison.Ordinal).Replace("~0", "~", StringComparison.Ordinal);
            node = node is JsonObject obj && obj.TryGetPropertyValue(key, out var child)
                ? child
                : throw new InvalidOperationException($"Unresolvable generated schema reference: {reference}.");
        }
        return (node!, target);
    }

    private static void CheckKeywords(JsonNode? node, string path)
    {
        if (node is not JsonObject schema) return;
        foreach (var (keyword, value) in schema)
        {
            if (!Supported.Contains(keyword))
                throw new NotSupportedException($"Generated schema keyword \"{keyword}\" at {path} is not supported by the SDK validator.");
            switch (keyword)
            {
                case "$defs" or "properties":
                    foreach (var (name, child) in value!.AsObject()) CheckKeywords(child, $"{path}/{keyword}/{name}");
                    break;
                case "allOf" or "anyOf" or "oneOf":
                    var i = 0;
                    foreach (var child in value!.AsArray()) CheckKeywords(child, $"{path}/{keyword}/{i++}");
                    break;
                case "not" or "if" or "then" or "else" or "items" or "additionalProperties" or "propertyNames" or "unevaluatedProperties":
                    CheckKeywords(value, $"{path}/{keyword}");
                    break;
                case "format" when value!.GetValue<string>() != "date-time":
                    throw new NotSupportedException($"Generated schema format \"{value}\" at {path} is not supported by the SDK validator.");
            }
        }
    }

    private static bool MatchesType(JsonElement instance, JsonNode type) =>
        type is JsonArray types ? types.Any(t => MatchesType(instance, t!.GetValue<string>())) : MatchesType(instance, type.GetValue<string>());

    private static bool MatchesType(JsonElement instance, string type) => type switch
    {
        "object" => instance.ValueKind == JsonValueKind.Object,
        "array" => instance.ValueKind == JsonValueKind.Array,
        "string" => instance.ValueKind == JsonValueKind.String,
        "boolean" => instance.ValueKind is JsonValueKind.True or JsonValueKind.False,
        "null" => instance.ValueKind == JsonValueKind.Null,
        "number" => instance.ValueKind == JsonValueKind.Number,
        "integer" => instance.ValueKind == JsonValueKind.Number && IsInteger(instance),
        _ => throw new NotSupportedException($"Generated schema type \"{type}\" is not supported by the SDK validator."),
    };

    private static bool IsInteger(JsonElement number) =>
        number.TryGetDecimal(out var d) ? decimal.Truncate(d) == d : Math.Floor(number.GetDouble()) == number.GetDouble();

    private static string TypeName(JsonElement instance) => instance.ValueKind switch
    {
        JsonValueKind.Object => "object",
        JsonValueKind.Array => "array",
        JsonValueKind.String => "string",
        JsonValueKind.Number => IsInteger(instance) ? "integer" : "number",
        JsonValueKind.True or JsonValueKind.False => "boolean",
        _ => "null",
    };

    private static bool MatchesFormat(string text, string format)
    {
        if (format != "date-time") return true;
        var m = DateTime.Match(text);
        if (!m.Success) return false;
        int Part(int group) => int.Parse(m.Groups[group].ValueSpan, CultureInfo.InvariantCulture);
        var (year, month, day) = (Part(1), Part(2), Part(3));
        if (year < 1 || month is < 1 or > 12 || day < 1 || day > System.DateTime.DaysInMonth(year, month)) return false;
        if (Part(4) > 23 || Part(5) > 59 || Part(6) > 59) return false;
        return !m.Groups[9].Success || (Part(9) <= 23 && Part(10) <= 59);
    }

    private Regex Pattern(string pattern) =>
        _patterns.GetOrAdd(pattern, p => new Regex(ToDotNetPattern(p), RegexOptions.CultureInvariant, TimeSpan.FromSeconds(1)));

    // ECMA-262 '$' (no multiline) matches only at the very end; .NET's also matches before a trailing '\n'.
    private static string ToDotNetPattern(string pattern)
    {
        var builder = new StringBuilder(pattern.Length + 4);
        var inClass = false;
        for (var i = 0; i < pattern.Length; i++)
        {
            var c = pattern[i];
            if (c == '\\' && i + 1 < pattern.Length)
            {
                builder.Append(c).Append(pattern[++i]);
                continue;
            }
            if (c == '[') inClass = true;
            else if (c == ']') inClass = false;
            builder.Append(c == '$' && !inClass ? @"\z" : c.ToString());
        }
        return builder.ToString();
    }

    private static int CodePoints(string text)
    {
        var count = 0;
        for (var i = 0; i < text.Length; i++, count++)
        {
            if (char.IsHighSurrogate(text[i]) && i + 1 < text.Length && char.IsLowSurrogate(text[i + 1])) i++;
        }
        return count;
    }

    private static decimal Number(JsonElement number) =>
        number.TryGetDecimal(out var d) ? d : number.GetDouble() switch
        {
            > (double)decimal.MaxValue => decimal.MaxValue,
            < (double)decimal.MinValue => decimal.MinValue,
            var v => (decimal)v,
        };

    private static decimal Number(JsonValue number) => Number(Element(number));

    private static bool HasDuplicate(JsonElement array)
    {
        var items = array.EnumerateArray().ToList();
        for (var i = 0; i < items.Count; i++)
        {
            for (var j = i + 1; j < items.Count; j++)
            {
                if (JsonEquals(items[i], items[j])) return true;
            }
        }
        return false;
    }

    private static bool JsonEquals(JsonElement instance, JsonNode? schemaValue) => JsonEquals(instance, Element(schemaValue));

    private static bool JsonEquals(JsonElement a, JsonElement b)
    {
        if (a.ValueKind != b.ValueKind) return false;
        switch (a.ValueKind)
        {
            case JsonValueKind.String:
                return a.GetString() == b.GetString();
            case JsonValueKind.Number:
                return a.TryGetDecimal(out var x) && b.TryGetDecimal(out var y) ? x == y : a.GetDouble() == b.GetDouble();
            case JsonValueKind.Array:
                if (a.GetArrayLength() != b.GetArrayLength()) return false;
                return a.EnumerateArray().Zip(b.EnumerateArray()).All(p => JsonEquals(p.First, p.Second));
            case JsonValueKind.Object:
                var left = a.EnumerateObject().ToList();
                if (left.Count != b.EnumerateObject().Count()) return false;
                return left.All(p => b.TryGetProperty(p.Name, out var other) && JsonEquals(p.Value, other));
            default:
                return true;
        }
    }

    private static JsonElement Element(JsonNode? node) =>
        node is JsonValue value && value.TryGetValue(out JsonElement element) ? element : JsonSerializer.SerializeToElement(node);

    private static string Describe(JsonNode? node) => node?.ToJsonString() ?? "null";

    private static string Escape(string name) =>
        name.Replace("~", "~0", StringComparison.Ordinal).Replace("/", "~1", StringComparison.Ordinal);
}
