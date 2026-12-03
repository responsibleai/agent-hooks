// Copyright (c) Microsoft. All rights reserved.

using System.Diagnostics.CodeAnalysis;
using System.Text.Json.Serialization;
using AgentHooks.Contracts.Serialization;

namespace AgentHooks.Contracts;

/// <summary>
/// Distinguishes an omitted JSON property from a present value, including explicit <see langword="null" />.
/// </summary>
/// <typeparam name="T">The property value type when the property is present on the wire.</typeparam>
/// <remarks>
/// The default value (<see cref="IsDefined" /> is <see langword="false" />) represents an absent property and is
/// omitted during JSON serialization. A constructed value (<see cref="IsDefined" /> is <see langword="true" />),
/// including <c>new Optional&lt;T?&gt;(null)</c>, represents a property that was explicitly present on the wire
/// (for example, distinguishing an omitted timeout that inherits a default from an explicit <c>null</c> timeout
/// meaning unbounded).
/// </remarks>
[JsonConverter(typeof(OptionalJsonConverterFactory))]
public readonly record struct Optional<T>
{
    private readonly T _value;

    /// <summary>Creates a defined optional holding <paramref name="value" />.</summary>
    /// <param name="value">The present property value, which may be <see langword="null" /> when <typeparamref name="T" /> is nullable.</param>
    public Optional(T value)
    {
        _value = value;
        IsDefined = true;
    }

    /// <summary>Gets a value indicating whether the property was explicitly present on the wire.</summary>
    public bool IsDefined { get; }

    /// <summary>Gets the present value when <see cref="IsDefined" /> is <see langword="true" />.</summary>
    /// <exception cref="InvalidOperationException"><see cref="IsDefined" /> is <see langword="false" />.</exception>
    public T Value => IsDefined ? _value : throw new InvalidOperationException("The property is absent.");

    /// <summary>Attempts to read the present value.</summary>
    /// <param name="value">The present value when defined; otherwise, <see langword="default" />.</param>
    /// <returns><see langword="true" /> if defined; otherwise, <see langword="false" />.</returns>
    public bool TryGetValue([MaybeNullWhen(false)] out T value)
    {
        if (IsDefined)
        {
            value = _value;
            return true;
        }

        value = default;
        return false;
    }

    /// <summary>Returns the present value when defined; otherwise, <paramref name="defaultValue" />.</summary>
    /// <param name="defaultValue">Fallback value used when <see cref="IsDefined" /> is <see langword="false" />.</param>
    /// <returns>The present value (including explicit <see langword="null" />) if defined; otherwise, <paramref name="defaultValue" />.</returns>
    public T? GetValueOrDefault(T? defaultValue = default) => IsDefined ? _value : defaultValue;

    /// <summary>Wraps <paramref name="value" /> as a defined <see cref="Optional{T}" />.</summary>
    /// <param name="value">The value to wrap as present.</param>
    /// <returns>An <see cref="Optional{T}" /> with <see cref="IsDefined" /> set to <see langword="true" />.</returns>
    public static implicit operator Optional<T>(T value) => new(value);

    /// <inheritdoc />
    public override string ToString() => IsDefined ? _value?.ToString() ?? "null" : "<undefined>";
}
