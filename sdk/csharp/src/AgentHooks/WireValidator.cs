// Copyright (c) Microsoft. All rights reserved.

using System.Collections.Concurrent;
using System.Globalization;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;
namespace ResponsibleAI.AgentHooks;

/// <summary>
/// Validates wire JSON against the generated draft contracts: member names, requiredness, value types, enums,
/// and unions come from the C# declarations; the remaining TypeSpec constraints come from the
/// <c>Wire*</c> attributes the emitter places on them. Walks the <see cref="JsonElement"/> directly so every
/// violation is reported and no contract instance is allocated.
/// </summary>
internal static class WireValidator
{
    internal readonly record struct Error(string Pointer, string Keyword, string Message);

    private enum Kind { Any, Object, String, Integer, Number, Boolean, Timestamp, Array, Enum, Union, Model, Map }

    private sealed record Shape(Kind Kind, Type Type, Shape? Element = null, object? Converter = null);

    private sealed record Member(
        string Name, Shape Shape, bool Required, bool Nullable, object? Const,
        WireLengthAttribute? Length, Regex? Pattern, WireRangeAttribute? Range, WireItemsAttribute? Items);

    private sealed record Contract(IReadOnlyList<Member> Members, string? ForbiddenMember, Regex? KeyPattern, Shape? Values);

    private static readonly ConcurrentDictionary<Type, Contract> Contracts = new();
    private static readonly ConcurrentDictionary<string, Regex> Patterns = new(StringComparer.Ordinal);
    private static readonly Regex DateTimeSyntax = new(
        @"^[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt][0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]+)?(?:[Zz]|[+-][0-9]{2}:[0-9]{2})\z",
        RegexOptions.CultureInvariant);

    internal static void Validate(JsonElement value, Type type, List<Error> errors) =>
        Check(value, ShapeOf(type), "", errors);

    private static void Check(JsonElement value, Shape shape, string path, List<Error> errors)
    {
        switch (shape.Kind)
        {
            case Kind.Any:
                return;
            case Kind.Object when value.ValueKind != JsonValueKind.Object:
            case Kind.Model when value.ValueKind != JsonValueKind.Object:
            case Kind.Map when value.ValueKind != JsonValueKind.Object:
            case Kind.Union when value.ValueKind != JsonValueKind.Object:
                errors.Add(new(path, "type", "Expected object."));
                return;
            case Kind.String or Kind.Timestamp or Kind.Enum when value.ValueKind != JsonValueKind.String:
                errors.Add(new(path, "type", "Expected string."));
                return;
            case Kind.Integer or Kind.Number when value.ValueKind != JsonValueKind.Number:
                errors.Add(new(path, "type", shape.Kind == Kind.Integer ? "Expected integer." : "Expected number."));
                return;
            case Kind.Integer when Normalize(value.GetRawText()).Exponent < 0:
                errors.Add(new(path, "type", "Expected integer."));
                return;
            case Kind.Boolean when value.ValueKind is not (JsonValueKind.True or JsonValueKind.False):
                errors.Add(new(path, "type", "Expected boolean."));
                return;
            case Kind.Array when value.ValueKind != JsonValueKind.Array:
                errors.Add(new(path, "type", "Expected array."));
                return;
            case Kind.Timestamp when !IsDateTime(value.GetString()!):
                errors.Add(new(path, "format", "Expected an RFC 3339 date-time."));
                return;
            case Kind.Enum when !((IWireEnumConverter)shape.Converter!).IsWireValue(value.GetString()!):
                errors.Add(new(path, "enum", "Value is not a permitted enum member."));
                return;
            case Kind.Array:
                var index = 0;
                foreach (var item in value.EnumerateArray())
                    Check(item, shape.Element!, $"{path}/{index++}", errors);
                return;
            case Kind.Union:
                CheckUnion(value, (IDiscriminatedUnionConverter)shape.Converter!, path, errors);
                return;
            case Kind.Model or Kind.Map:
                CheckObject(value, shape.Type, path, errors);
                return;
        }
    }

    private static void CheckUnion(JsonElement value, IDiscriminatedUnionConverter union, string path, List<Error> errors)
    {
        Type? variant;
        if (!value.TryGetProperty(union.Discriminator, out var discriminator))
        {
            variant = union.DefaultVariant;
            if (variant is null)
            {
                errors.Add(new(path, "required", $"Required properties missing: {union.Discriminator}"));
                return;
            }
        }
        else
        {
            var key = discriminator.ValueKind == JsonValueKind.String ? discriminator.GetString()! : discriminator.GetRawText();
            if (!union.Variants.TryGetValue((discriminator.ValueKind, key), out variant))
            {
                errors.Add(new(Child(path, union.Discriminator), "const", "Value is not a permitted variant discriminator."));
                return;
            }
        }
        CheckObject(value, variant, path, errors);
    }

    private static void CheckObject(JsonElement value, Type type, string path, List<Error> errors)
    {
        var contract = Contracts.GetOrAdd(type, Describe);
        if (contract.Values is { } values)
        {
            var badKey = false;
            foreach (var property in value.EnumerateObject())
            {
                badKey |= contract.KeyPattern is { } keys && !keys.IsMatch(property.Name);
                Check(property.Value, values, Child(path, property.Name), errors);
            }
            // Never echo the key: extension names are request-controlled.
            if (badKey) errors.Add(new(path, "propertyNames", "Property name does not match the required pattern."));
            return;
        }

        var missing = contract.Members.Where(m => m.Required && !value.TryGetProperty(m.Name, out _)).Select(m => m.Name).ToList();
        if (missing.Count > 0) errors.Add(new(path, "required", "Required properties missing: " + string.Join(", ", missing)));
        foreach (var member in contract.Members)
        {
            if (value.TryGetProperty(member.Name, out var memberValue))
                CheckMember(memberValue, member, Child(path, member.Name), errors);
        }
        if (contract.ForbiddenMember is { } forbidden && value.TryGetProperty(forbidden, out _))
            errors.Add(new(Child(path, forbidden), "not", "Unexpected property."));
        if (type == typeof(InterceptionRecord)) CheckRecordRules(value, path, errors);
    }

    private static void CheckMember(JsonElement value, Member member, string path, List<Error> errors)
    {
        if (value.ValueKind == JsonValueKind.Null && (member.Nullable || member.Shape.Kind == Kind.Any)) return;
        if (member.Const is { } constant)
        {
            var matches = constant is bool flag
                ? value.ValueKind == (flag ? JsonValueKind.True : JsonValueKind.False)
                : value.ValueKind == JsonValueKind.String && value.GetString() == (string)constant;
            if (!matches) errors.Add(new(path, "const", "Value does not match the required literal."));
            return;
        }
        var before = errors.Count;
        Check(value, member.Shape, path, errors);
        var valid = errors.Count == before;
        switch (value.ValueKind)
        {
            case JsonValueKind.String when valid:
                var text = value.GetString()!;
                var length = text.EnumerateRunes().Count();
                if (member.Length is { Min: >= 0 } && length < member.Length.Min)
                    errors.Add(new(path, "minLength", $"String violates minLength {member.Length.Min}."));
                if (member.Length is { Max: >= 0 } && length > member.Length.Max)
                    errors.Add(new(path, "maxLength", $"String violates maxLength {member.Length.Max}."));
                if (member.Pattern is { } pattern && !pattern.IsMatch(text))
                    errors.Add(new(path, "pattern", "String does not match the required pattern."));
                break;
            case JsonValueKind.Number when valid && member.Range is { } range:
                if (!double.IsNaN(range.Min) && Compare(value.GetRawText(), range.Min) < 0)
                    errors.Add(new(path, "minimum", $"Number should be at least {range.Min.ToString("R", CultureInfo.InvariantCulture)}."));
                if (!double.IsNaN(range.Max) && Compare(value.GetRawText(), range.Max) > 0)
                    errors.Add(new(path, "maximum", $"Number should be at most {range.Max.ToString("R", CultureInfo.InvariantCulture)}."));
                break;
            case JsonValueKind.Array when member.Items is { } items:
                var count = value.GetArrayLength();
                if (items.Min >= 0 && count < items.Min)
                    errors.Add(new(path, "minItems", $"Array violates minItems {items.Min}."));
                if (items.Max >= 0 && count > items.Max)
                    errors.Add(new(path, "maxItems", $"Array violates maxItems {items.Max}."));
                // Unique arrays are string or enum arrays (enforced by the emitter), so ordinal equality is exact
                // once every item is a string.
                if (items.Unique && valid && value.EnumerateArray().Select(e => e.GetString()).Distinct(StringComparer.Ordinal).Count() != count)
                    errors.Add(new(path, "uniqueItems", "Array items must be unique."));
                break;
        }
    }

    // The two InterceptionRecord rules the TypeSpec writes as a raw JSON Schema allOf (§7.4, §10.3), with the
    // same vacuous-if semantics: an absent member satisfies its condition.
    private static void CheckRecordRules(JsonElement record, string path, List<Error> errors)
    {
        var multiVerdict = !record.TryGetProperty("composition", out var composition)
            || composition.ValueKind == JsonValueKind.Object
                && (!composition.TryGetProperty("profile", out var profile)
                    || profile.ValueKind == JsonValueKind.String
                        && profile.GetString() is "sequential/run_all" or "parallel/strictest" or "parallel/unanimous");
        if (multiVerdict && !record.TryGetProperty("verdicts", out _))
            errors.Add(new(path, "required", "Required properties missing: verdicts"));

        if (record.TryGetProperty("identity_provider", out var provider) && provider.ValueKind != JsonValueKind.Null) return;
        foreach (var name in new[] { "input_identity", "enforced_identity" })
        {
            if (record.TryGetProperty(name, out var identity) && identity.ValueKind != JsonValueKind.Null)
                errors.Add(new(Child(path, name), "const", "Value must be null when identity_provider is null."));
        }
    }

    private static Contract Describe(Type type)
    {
        var keyPattern = type.GetCustomAttribute<WireKeyPatternAttribute>() is { } key ? Pattern(key.Pattern) : null;
        for (var current = type; current is not null; current = current.BaseType)
        {
            if (current.IsGenericType && current.GetGenericTypeDefinition() == typeof(Dictionary<,>))
                return new([], null, keyPattern, ShapeOf(current.GetGenericArguments()[1]));
        }
        var members = type.GetProperties(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)
            .Where(p => p.GetCustomAttribute<JsonPropertyNameAttribute>() is not null
                && (p.GetMethod?.IsPublic == true || p.GetCustomAttribute<JsonIncludeAttribute>() is not null)
                && p.GetCustomAttribute<JsonIgnoreAttribute>() is not { Condition: JsonIgnoreCondition.Always })
            .Select(p => new Member(
                p.GetCustomAttribute<JsonPropertyNameAttribute>()!.Name,
                ShapeOf(p.PropertyType, p.IsDefined(typeof(WireOpenStringAttribute))),
                p.GetCustomAttribute<RequiredMemberAttribute>() is not null || p.GetCustomAttribute<JsonRequiredAttribute>() is not null,
                p.GetCustomAttribute<WireNullableAttribute>() is not null,
                p.GetCustomAttribute<WireConstAttribute>()?.Value,
                p.GetCustomAttribute<WireLengthAttribute>(),
                p.GetCustomAttribute<WirePatternAttribute>() is { } pattern ? Pattern(pattern.Pattern) : null,
                p.GetCustomAttribute<WireRangeAttribute>(),
                p.GetCustomAttribute<WireItemsAttribute>()))
            .ToList();
        return new(members, type.GetCustomAttribute<WireForbiddenMemberAttribute>()?.Name, keyPattern, null);
    }

    private static Shape ShapeOf(Type type, bool openString = false)
    {
        type = Nullable.GetUnderlyingType(type) ?? type;
        if (type.IsGenericType && type.GetGenericTypeDefinition() == typeof(Optional<>))
            return ShapeOf(type.GetGenericArguments()[0], openString);
        if (type.IsArray) return new(Kind.Array, type, ShapeOf(type.GetElementType()!, openString));
        if (openString || type == typeof(string)) return new(Kind.String, type);
        if (type == typeof(JsonElement) || type == typeof(object)) return new(Kind.Any, type);
        if (type == typeof(JsonObject)) return new(Kind.Object, type);
        if (type == typeof(long) || type == typeof(int)) return new(Kind.Integer, type);
        if (type == typeof(double)) return new(Kind.Number, type);
        if (type == typeof(bool)) return new(Kind.Boolean, type);
        if (type == typeof(DateTimeOffset) || type == typeof(WireTimestamp)) return new(Kind.Timestamp, type);
        var converter = type.GetCustomAttribute<JsonConverterAttribute>()?.ConverterType is { } converterType
            ? Activator.CreateInstance(converterType)
            : null;
        return converter switch
        {
            IWireEnumConverter => new(Kind.Enum, type, Converter: converter),
            IWireStringConverter => new(Kind.String, type),
            IDiscriminatedUnionConverter => new(Kind.Union, type, Converter: converter),
            _ when type.IsClass && !type.IsAbstract => new(typeof(System.Collections.IDictionary).IsAssignableFrom(type) ? Kind.Map : Kind.Model, type),
            _ => throw new InvalidOperationException($"No wire shape for {type}."),
        };
    }

    private static string Child(string path, string name) =>
        path + "/" + name.Replace("~", "~0", StringComparison.Ordinal).Replace("/", "~1", StringComparison.Ordinal);

    private static Regex Pattern(string pattern) => Patterns.GetOrAdd(pattern, static ecma =>
    {
        // ECMA-262 "$" only matches at the very end and "." excludes all line terminators; .NET differs on both.
        var translated = new StringBuilder();
        var inClass = false;
        for (var i = 0; i < ecma.Length; i++)
        {
            var c = ecma[i];
            if (c == '\\' && i + 1 < ecma.Length) translated.Append(c).Append(ecma[++i]);
            else if (c == '[') { inClass = true; translated.Append(c); }
            else if (c == ']') { inClass = false; translated.Append(c); }
            else if (!inClass && c == '$') translated.Append(@"\z");
            else if (!inClass && c == '.') translated.Append(@"[^\r\n\u2028\u2029]");
            else translated.Append(c);
        }
        return new Regex(translated.ToString(), RegexOptions.ECMAScript | RegexOptions.CultureInvariant, TimeSpan.FromSeconds(1));
    });

    // Validate with the same parser used by typed dispatch, including RFC 3339 offsets and valid leap seconds.
    private static bool IsDateTime(string value) =>
        DateTimeSyntax.IsMatch(value) && DateTimeJsonConverter.TryParse(value, out _);

    // Exact comparison of a JSON number's text with an integral bound: no rounding through double or decimal.
    private static int Compare(string number, double bound)
    {
        var left = Normalize(number);
        var right = Normalize(bound.ToString("R", CultureInfo.InvariantCulture));
        if (left.Sign != right.Sign) return left.Sign.CompareTo(right.Sign);
        if (left.Sign == 0) return 0;
        var magnitude = Add(left.Exponent, left.Digits.Length).CompareTo(Add(right.Exponent, right.Digits.Length));
        if (magnitude != 0) return magnitude * left.Sign;
        for (var i = 0; i < Math.Max(left.Digits.Length, right.Digits.Length); i++)
        {
            var leftDigit = i < left.Digits.Length ? left.Digits[i] : '0';
            var rightDigit = i < right.Digits.Length ? right.Digits[i] : '0';
            if (leftDigit != rightDigit) return (leftDigit < rightDigit ? -1 : 1) * left.Sign;
        }
        return 0;
    }

    private static (int Sign, string Digits, long Exponent) Normalize(string text)
    {
        var exponentIndex = text.IndexOfAny(['e', 'E']);
        var exponent = exponentIndex < 0 ? 0L : ParseExponent(text.AsSpan(exponentIndex + 1));
        var mantissa = exponentIndex < 0 ? text : text[..exponentIndex];
        var dot = mantissa.IndexOf('.');
        var sign = mantissa[0] == '-' ? -1 : 1;
        var digits = mantissa[(sign < 0 ? 1 : 0)..].Replace(".", "", StringComparison.Ordinal);
        if (dot >= 0) exponent = Add(exponent, -(mantissa.Length - dot - 1));
        var nonzero = digits.TrimStart('0');
        if (nonzero.Length == 0) return (0, "", 0);
        var trimmed = nonzero.TrimEnd('0');
        exponent = Add(exponent, nonzero.Length - trimmed.Length);
        return (sign, trimmed, exponent);
    }

    private static long ParseExponent(ReadOnlySpan<char> text)
    {
        if (long.TryParse(text, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var value)) return value;
        return text.Length > 0 && text[0] == '-' ? long.MinValue : long.MaxValue;
    }

    private static long Add(long left, long right)
    {
        if (right > 0 && left > long.MaxValue - right) return long.MaxValue;
        if (right < 0 && left < long.MinValue - right) return long.MinValue;
        return left + right;
    }
}
