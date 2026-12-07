// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Numerics;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace AgentHooks.Contracts.Serialization;

internal sealed class BigIntegerJsonConverter : JsonConverter<BigInteger>
{
    public override BigInteger Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType != JsonTokenType.Number)
            throw new JsonException("Expected a JSON integer.");
        using var document = JsonDocument.ParseValue(ref reader);
        if (!BigInteger.TryParse(document.RootElement.GetRawText(), NumberStyles.Float,
            CultureInfo.InvariantCulture, out var value))
            throw new JsonException("Expected an integral JSON number.");
        return value;
    }

    public override void Write(Utf8JsonWriter writer, BigInteger value, JsonSerializerOptions options) =>
        writer.WriteRawValue(value.ToString(CultureInfo.InvariantCulture));
}

// RFC 3339 date-times: UTC values serialize with "Z" rather than "+00:00".
internal sealed class DateTimeJsonConverter : JsonConverter<DateTimeOffset>
{
    public override DateTimeOffset Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        return Parse(reader.TokenType == JsonTokenType.String ? reader.GetString() : null);
    }

    internal static DateTimeOffset Parse(string? text)
    {
        if (!DateTimeOffset.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.None, out var value))
            throw new JsonException("Expected an RFC 3339 date-time string.");
        return value;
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
    private static readonly BigIntegerJsonConverter IntegerConverter = new();

    public override bool CanConvert(Type typeToConvert) =>
        typeToConvert.IsGenericType && typeToConvert.GetGenericTypeDefinition() == typeof(Optional<>);

    public override JsonConverter CreateConverter(Type typeToConvert, JsonSerializerOptions options)
    {
        var valueType = typeToConvert.GetGenericArguments()[0];
        if (valueType == typeof(BigInteger))
            return new OptionalJsonConverter<BigInteger>(IntegerConverter);
        if (valueType == typeof(BigInteger?))
            return new OptionalJsonConverter<BigInteger?>(new NullableBigIntegerJsonConverter());
        return (JsonConverter)Activator.CreateInstance(typeof(OptionalJsonConverter<>).MakeGenericType(valueType))!;
    }

    private sealed class NullableBigIntegerJsonConverter : JsonConverter<BigInteger?>
    {
        public override BigInteger? Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options) =>
            reader.TokenType == JsonTokenType.Null ? null : IntegerConverter.Read(ref reader, typeof(BigInteger), options);

        public override void Write(Utf8JsonWriter writer, BigInteger? value, JsonSerializerOptions options)
        {
            if (value is { } integer)
                IntegerConverter.Write(writer, integer, options);
            else
                writer.WriteNullValue();
        }
    }

    private sealed class OptionalJsonConverter<T> : JsonConverter<Optional<T>>
    {
        private readonly JsonConverter<T>? _valueConverter;

        public OptionalJsonConverter() { }

        public OptionalJsonConverter(JsonConverter<T> valueConverter) => _valueConverter = valueConverter;

        public override bool HandleNull => true;

        public override Optional<T> Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options) =>
            new(_valueConverter is null
                ? JsonSerializer.Deserialize<T>(ref reader, options)!
                : _valueConverter.Read(ref reader, typeof(T), options)!);

        public override void Write(Utf8JsonWriter writer, Optional<T> value, JsonSerializerOptions options)
        {
            if (!value.IsDefined)
                throw new JsonException("An absent optional value cannot be serialized on its own.");
            if (_valueConverter is null)
                JsonSerializer.Serialize(writer, value.Value, options);
            else
                _valueConverter.Write(writer, value.Value, options);
        }
    }
}

internal delegate bool TryParseEnumWire<T>(string? wire, out T value) where T : struct, Enum;

internal abstract class StringEnumJsonConverter<T>(Func<T, string> toWire, TryParseEnumWire<T> tryParse) : JsonConverter<T>
    where T : struct, Enum
{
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

internal abstract class DiscriminatedUnionJsonConverter<T>(
    string discriminator, IReadOnlyDictionary<(JsonValueKind, string), Type> variants, Type? defaultVariant) : JsonConverter<T>
    where T : class
{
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
