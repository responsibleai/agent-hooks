// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;

namespace ResponsibleAI.AgentHooks;

// RFC 3339 date-times: UTC values serialize with "Z" rather than "+00:00".
internal sealed class DateTimeJsonConverter : JsonConverter<DateTimeOffset>
{
    private static readonly Regex Rfc3339Pattern = new(
        @"^(?<year>[0-9]{4})-(?<month>[0-9]{2})-(?<day>[0-9]{2})[Tt](?<hour>[0-9]{2}):(?<minute>[0-9]{2}):(?<second>[0-9]{2})(?:\.(?<fraction>[0-9]+))?(?<zone>[Zz]|[+-][0-9]{2}:[0-9]{2})\z",
        RegexOptions.CultureInvariant);

    public override DateTimeOffset Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        return Parse(reader.TokenType == JsonTokenType.String ? reader.GetString() : null);
    }

    internal static DateTimeOffset Parse(string? text)
    {
        if (!TryParse(text, out var value))
            throw new JsonException("Expected an RFC 3339 date-time string.");
        return value;
    }

    internal static bool TryParse(string? text, out DateTimeOffset value) =>
        TryParse(text, out value, out _);

    internal static bool TryParse(string? text, out DateTimeOffset value, out bool exact)
    {
        value = default;
        exact = false;
        if (text is null) return false;
        var match = Rfc3339Pattern.Match(text);
        if (!match.Success) return false;

        int Part(string name) => int.Parse(match.Groups[name].Value, CultureInfo.InvariantCulture);

        var year = Part("year");
        var month = Part("month");
        var day = Part("day");
        var hour = Part("hour");
        var minute = Part("minute");
        var second = Part("second");
        if (year == 0 || month is < 1 or > 12 || day < 1 || day > DateTime.DaysInMonth(year, month)
            || hour > 23 || minute > 59 || second > 60)
            return false;

        if (second != 60 && DateTimeOffset.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.None, out value))
        {
            exact = true;
            return true;
        }

        var zone = match.Groups["zone"].Value;
        var offsetMinutes = 0;
        if (zone is not ("Z" or "z"))
        {
            var zoneHour = int.Parse(zone.AsSpan(1, 2), CultureInfo.InvariantCulture);
            var zoneMinute = int.Parse(zone.AsSpan(4, 2), CultureInfo.InvariantCulture);
            if (zoneHour > 23 || zoneMinute > 59) return false;
            offsetMinutes = (zoneHour * 60 + zoneMinute) * (zone[0] == '+' ? 1 : -1);
        }

        long fractionalTicks = 0;
        var fraction = match.Groups["fraction"].Value;
        for (var i = 0; i < Math.Min(fraction.Length, 7); i++)
            fractionalTicks = fractionalTicks * 10 + fraction[i] - '0';
        for (var i = fraction.Length; i < 7; i++)
            fractionalTicks *= 10;

        var local = new DateTime(year, month, day, hour, minute, Math.Min(second, 59), DateTimeKind.Unspecified)
            .AddTicks(fractionalTicks);
        var utcTicks = local.Ticks - (long)offsetMinutes * TimeSpan.TicksPerMinute;
        if (second == 60)
        {
            if (utcTicks < DateTime.MinValue.Ticks || utcTicks > DateTime.MaxValue.Ticks) return false;
            var precedingUtcSecond = new DateTime(utcTicks, DateTimeKind.Utc);
            if (precedingUtcSecond.Day != DateTime.DaysInMonth(precedingUtcSecond.Year, precedingUtcSecond.Month)
                || precedingUtcSecond.Hour != 23 || precedingUtcSecond.Minute != 59 || precedingUtcSecond.Second != 59)
                return false;
            utcTicks += TimeSpan.TicksPerSecond;
        }

        // DateTimeOffset cannot represent every RFC 3339 offset or an instant just beyond its year range.
        // Project it for typed dispatch, but let callers omit an inexact audit timestamp.
        exact = utcTicks >= DateTime.MinValue.Ticks && utcTicks <= DateTime.MaxValue.Ticks;
        utcTicks = Math.Clamp(utcTicks, DateTime.MinValue.Ticks, DateTime.MaxValue.Ticks);
        value = new DateTimeOffset(utcTicks, TimeSpan.Zero);
        return true;
    }

    public override void Write(Utf8JsonWriter writer, DateTimeOffset value, JsonSerializerOptions options) =>
        writer.WriteStringValue(Format(value));

    internal static string Format(DateTimeOffset value) =>
        value.Offset == TimeSpan.Zero
            ? value.UtcDateTime.ToString("yyyy-MM-dd'T'HH:mm:ss.FFFFFFF'Z'", CultureInfo.InvariantCulture)
            : value.ToString("yyyy-MM-dd'T'HH:mm:ss.FFFFFFFzzz", CultureInfo.InvariantCulture);
}

// §10.2 hashes the timestamp string, not its parsed instant.
[JsonConverter(typeof(WireTimestampJsonConverter))]
internal readonly record struct WireTimestamp(DateTimeOffset Value, string? Text = null);

internal sealed class WireTimestampJsonConverter : JsonConverter<WireTimestamp>
{
    public override WireTimestamp Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        var text = reader.TokenType == JsonTokenType.String ? reader.GetString() : null;
        return new WireTimestamp(DateTimeJsonConverter.Parse(text), text);
    }

    public override void Write(Utf8JsonWriter writer, WireTimestamp value, JsonSerializerOptions options) =>
        writer.WriteStringValue(value.Text ?? DateTimeJsonConverter.Format(value.Value));
}
internal sealed class OptionalJsonConverterFactory : JsonConverterFactory
{
    public override bool CanConvert(Type typeToConvert) =>
        typeToConvert.IsGenericType && typeToConvert.GetGenericTypeDefinition() == typeof(Optional<>);

    public override JsonConverter CreateConverter(Type typeToConvert, JsonSerializerOptions options)
    {
        var valueType = typeToConvert.GetGenericArguments()[0];
        return (JsonConverter)Activator.CreateInstance(typeof(OptionalJsonConverter<>).MakeGenericType(valueType))!;
    }

    private sealed class OptionalJsonConverter<T> : JsonConverter<Optional<T>>
    {
        public override bool HandleNull => true;

        public override Optional<T> Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options) =>
            new(JsonSerializer.Deserialize<T>(ref reader, options)!);

        public override void Write(Utf8JsonWriter writer, Optional<T> value, JsonSerializerOptions options)
        {
            if (!value.IsDefined)
                throw new JsonException("An absent optional value cannot be serialized on its own.");
            JsonSerializer.Serialize(writer, value.Value, options);
        }
    }
}

internal delegate bool TryParseEnumWire<T>(string? wire, out T value) where T : struct, Enum;

/// <summary>Wire-value metadata of a closed string enum, for validation without deserialization.</summary>
internal interface IWireEnumConverter
{
    bool IsWireValue(string wire);
}

/// <summary>Discriminator metadata of a discriminated union, for validation without deserialization.</summary>
internal interface IDiscriminatedUnionConverter
{
    string Discriminator { get; }

    IReadOnlyDictionary<(JsonValueKind Kind, string Value), Type> Variants { get; }

    Type? DefaultVariant { get; }
}

internal abstract class StringEnumJsonConverter<T>(Func<T, string> toWire, TryParseEnumWire<T> tryParse) : JsonConverter<T>, IWireEnumConverter
    where T : struct, Enum
{
    public bool IsWireValue(string wire) => tryParse(wire, out _);

    public override T Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType != JsonTokenType.String || !tryParse(reader.GetString(), out var value))
            throw new JsonException($"Unknown {typeof(T).Name} wire value.");
        return value;
    }

    public override void Write(Utf8JsonWriter writer, T value, JsonSerializerOptions options)
    {
        try
        {
            writer.WriteStringValue(toWire(value));
        }
        catch (ArgumentOutOfRangeException e)
        {
            throw new JsonException($"Unknown {typeof(T).Name} value.", e);
        }
    }
}

internal interface IWireStringConverter;

internal abstract class ExtensibleStringJsonConverter<T>(Func<string, T> create, Func<T, string> toWire) : JsonConverter<T>, IWireStringConverter
    where T : struct
{
    public override T Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType != JsonTokenType.String)
            throw new JsonException($"{typeof(T).Name} must be a JSON string.");
        return create(reader.GetString()!);
    }

    public override void Write(Utf8JsonWriter writer, T value, JsonSerializerOptions options)
    {
        try
        {
            writer.WriteStringValue(toWire(value));
        }
        catch (InvalidOperationException e)
        {
            throw new JsonException($"Uninitialized {typeof(T).Name} value.", e);
        }
    }
}

internal abstract class DiscriminatedUnionJsonConverter<T>(
    string discriminator, IReadOnlyDictionary<(JsonValueKind, string), Type> variants, Type? defaultVariant) : JsonConverter<T>, IDiscriminatedUnionConverter
    where T : class
{
    public string Discriminator => discriminator;

    public IReadOnlyDictionary<(JsonValueKind Kind, string Value), Type> Variants => variants;

    public Type? DefaultVariant => defaultVariant;

    public override T Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        using var document = JsonDocument.ParseValue(ref reader);
        var root = document.RootElement;
        if (root.ValueKind != JsonValueKind.Object)
            throw new JsonException($"Expected an object for {typeof(T).Name}.");
        Type? variant;
        if (root.TryGetProperty(discriminator, out var value))
        {
            var key = value.ValueKind switch
            {
                JsonValueKind.String => value.GetString(),
                JsonValueKind.True => "true",
                JsonValueKind.False => "false",
                _ => null,
            };
            if (key is null || !variants.TryGetValue((value.ValueKind, key), out variant))
                throw new JsonException($"Unknown {discriminator} for {typeof(T).Name}.");
        }
        else
        {
            variant = defaultVariant;
        }
        if (variant is null)
            throw new JsonException($"Missing {discriminator} for {typeof(T).Name}.");
        return (T)root.Deserialize(variant, options)!;
    }

    public override void Write(Utf8JsonWriter writer, T value, JsonSerializerOptions options)
    {
        if (!variants.Values.Contains(value.GetType()))
            throw new JsonException($"Unsupported variant of {typeof(T).Name}.");
        JsonSerializer.Serialize(writer, value, value.GetType(), options);
    }
}
