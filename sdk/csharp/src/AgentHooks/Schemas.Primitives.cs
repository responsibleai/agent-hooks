// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Numerics;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace AgentHooks;

internal static partial class Schemas
{
    private static string PropertyPath(string path, string name) =>
        path + "/" + name.Replace("~", "~0", StringComparison.Ordinal).Replace("/", "~1", StringComparison.Ordinal);

    private static bool MatchesPattern(string value, string pattern) =>
        Regex.IsMatch(value, pattern, RegexOptions.ECMAScript | RegexOptions.CultureInvariant);

    private static bool IsDateTime(string value)
    {
        if (!Regex.IsMatch(value, @"^[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt][0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]+)?(?:[Zz]|[+-][0-9]{2}:[0-9]{2})\z", RegexOptions.CultureInvariant))
            return false;
        var year = int.Parse(value.AsSpan(0, 4), CultureInfo.InvariantCulture);
        var month = int.Parse(value.AsSpan(5, 2), CultureInfo.InvariantCulture);
        var day = int.Parse(value.AsSpan(8, 2), CultureInfo.InvariantCulture);
        if (month is < 1 or > 12 || day < 1 || day > DateTime.DaysInMonth(year == 0 ? 400 : year, month))
            return false;
        var hour = int.Parse(value.AsSpan(11, 2), CultureInfo.InvariantCulture);
        var minute = int.Parse(value.AsSpan(14, 2), CultureInfo.InvariantCulture);
        var second = int.Parse(value.AsSpan(17, 2), CultureInfo.InvariantCulture);
        if (hour > 23 || minute > 59 || second > 60) return false;
        var offset = 0;
        if (value[^1] is not ('Z' or 'z'))
        {
            var offsetHour = int.Parse(value.AsSpan(value.Length - 5, 2), CultureInfo.InvariantCulture);
            var offsetMinute = int.Parse(value.AsSpan(value.Length - 2, 2), CultureInfo.InvariantCulture);
            if (offsetHour > 23 || offsetMinute > 59) return false;
            offset = (offsetHour * 60 + offsetMinute) * (value[^6] == '+' ? 1 : -1);
        }
        // RFC 3339 permits leap seconds at 23:59 UTC, including offset spellings.
        return second < 60 || (hour * 60 + minute - offset + 1440) % 1440 == 1439;
    }

    private static bool IsInteger(JsonElement value) => NormalizeNumber(value).Exponent >= 0;

    private static int CompareNumber(JsonElement value, string bound)
    {
        using var document = JsonDocument.Parse(bound);
        var (left, leftExponent) = NormalizeNumber(value);
        var (right, rightExponent) = NormalizeNumber(document.RootElement);
        if (left.Sign != right.Sign) return left.Sign.CompareTo(right.Sign);
        if (left.IsZero) return 0;
        var leftDigits = BigInteger.Abs(left).ToString(CultureInfo.InvariantCulture);
        var rightDigits = BigInteger.Abs(right).ToString(CultureInfo.InvariantCulture);
        var magnitude = (leftExponent + leftDigits.Length).CompareTo(rightExponent + rightDigits.Length);
        if (magnitude != 0) return magnitude * left.Sign;
        var length = Math.Max(leftDigits.Length, rightDigits.Length);
        return string.CompareOrdinal(leftDigits.PadRight(length, '0'), rightDigits.PadRight(length, '0')) * left.Sign;
    }

    // Decimal normalization avoids rounding large JSON numbers through double, including
    // when uniqueItems compares differently spelled numeric values nested in objects.
    private static (BigInteger Significand, BigInteger Exponent) NormalizeNumber(JsonElement value)
    {
        var text = value.GetRawText();
        var exponentIndex = text.IndexOfAny(['e', 'E']);
        var exponent = exponentIndex < 0 ? BigInteger.Zero : BigInteger.Parse(text[(exponentIndex + 1)..], CultureInfo.InvariantCulture);
        var mantissa = exponentIndex < 0 ? text : text[..exponentIndex];
        var dot = mantissa.IndexOf('.');
        if (dot >= 0) exponent -= mantissa.Length - dot - 1;
        var significand = BigInteger.Parse(mantissa.Replace(".", "", StringComparison.Ordinal), CultureInfo.InvariantCulture);
        if (significand.IsZero) return (BigInteger.Zero, BigInteger.Zero);
        while (significand % 10 == 0)
        {
            significand /= 10;
            exponent++;
        }
        return (significand, exponent);
    }

    private static bool HasUniqueItems(JsonElement value)
    {
        var items = value.EnumerateArray().ToArray();
        for (var i = 0; i < items.Length; i++)
            for (var j = 0; j < i; j++)
                if (JsonEquals(items[i], items[j])) return false;
        return true;
    }

    private static bool JsonEquals(JsonElement left, JsonElement right)
    {
        if (left.ValueKind != right.ValueKind) return false;
        return left.ValueKind switch
        {
            JsonValueKind.Number => NormalizeNumber(left) == NormalizeNumber(right),
            JsonValueKind.String => left.GetString() == right.GetString(),
            JsonValueKind.Array => left.GetArrayLength() == right.GetArrayLength()
                && left.EnumerateArray().Zip(right.EnumerateArray()).All(pair => JsonEquals(pair.First, pair.Second)),
            JsonValueKind.Object => left.EnumerateObject().Count() == right.EnumerateObject().Count()
                && left.EnumerateObject().All(property => right.TryGetProperty(property.Name, out var other) && JsonEquals(property.Value, other)),
            _ => true,
        };
    }
}
