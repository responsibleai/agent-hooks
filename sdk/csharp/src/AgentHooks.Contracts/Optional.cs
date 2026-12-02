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
public readonly struct Optional<T> : IEquatable<Optional<T>>
{
    private readonly T _value;

    /// <summary>Creates a defined optional holding <paramref name="value" />.</summary>
    /// <param name="value">The present property value, which may be <see langword="null" /> when <typeparamref name="T" /> is nullable.</param>
    public Optional(T value)
    {
        _value = value;
        IsDefined = true;
    }

    /// <summary>Gets an absent <see cref="Optional{T}" /> (<see cref="IsDefined" /> is <see langword="false" />).</summary>
    public static Optional<T> Undefined => default;

    /// <summary>Gets a value indicating whether the property was explicitly present on the wire.</summary>
    public bool IsDefined { get; }

    /// <summary>Gets the present value when <see cref="IsDefined" /> is <see langword="true" />.</summary>
    /// <exception cref="InvalidOperationException"><see cref="IsDefined" /> is <see langword="false" />.</exception>
    public T Value => IsDefined ? _value : throw new InvalidOperationException("The property is absent.");

    /// <summary>Gets the present value if <see cref="IsDefined" /> is <see langword="true" />.</summary>
    /// <param name="value">
    /// When this method returns <see langword="true" />, contains the present value (which may be <see langword="null" />
    /// when <typeparamref name="T" /> is nullable); otherwise, the default value of <typeparamref name="T" />.
    /// </param>
    /// <returns><see langword="true" /> if the property is defined; otherwise, <see langword="false" />.</returns>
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

    /// <summary>
    /// Returns the present value when <see cref="IsDefined" /> is <see langword="true" />; otherwise, returns
    /// <paramref name="defaultValue" />.
    /// </summary>
    /// <param name="defaultValue">The value to return when <see cref="IsDefined" /> is <see langword="false" />.</param>
    /// <returns>
    /// The defined value (including explicit <see langword="null" />) if <see cref="IsDefined" /> is
    /// <see langword="true" />; otherwise, <paramref name="defaultValue" />.
    /// </returns>
    public T? GetValueOrDefault(T? defaultValue = default) => IsDefined ? _value : defaultValue;

    /// <summary>Wraps <paramref name="value" /> as a defined <see cref="Optional{T}" />.</summary>
    /// <param name="value">The value to wrap as present.</param>
    /// <returns>An <see cref="Optional{T}" /> with <see cref="IsDefined" /> set to <see langword="true" />.</returns>
    public static implicit operator Optional<T>(T value) => new(value);

    /// <summary>Determines whether this instance and another <see cref="Optional{T}" /> have the same defined state and value.</summary>
    /// <param name="other">The other optional value to compare with this instance.</param>
    /// <returns>
    /// <see langword="true" /> if both instances are undefined, or both are defined and their values are equal
    /// according to <see cref="EqualityComparer{T}.Default" />; otherwise, <see langword="false" />.
    /// </returns>
    public bool Equals(Optional<T> other) =>
        IsDefined == other.IsDefined
        && (!IsDefined || EqualityComparer<T>.Default.Equals(_value, other._value));

    /// <inheritdoc />
    public override bool Equals(object? obj) => obj is Optional<T> other && Equals(other);

    /// <inheritdoc />
    public override int GetHashCode() => IsDefined ? HashCode.Combine(true, _value) : 0;

    /// <summary>Determines whether two <see cref="Optional{T}" /> values are equal.</summary>
    /// <param name="left">The first value to compare.</param>
    /// <param name="right">The second value to compare.</param>
    /// <returns><see langword="true" /> if <paramref name="left" /> and <paramref name="right" /> are equal; otherwise, <see langword="false" />.</returns>
    public static bool operator ==(Optional<T> left, Optional<T> right) => left.Equals(right);

    /// <summary>Determines whether two <see cref="Optional{T}" /> values are not equal.</summary>
    /// <param name="left">The first value to compare.</param>
    /// <param name="right">The second value to compare.</param>
    /// <returns><see langword="true" /> if <paramref name="left" /> and <paramref name="right" /> are not equal; otherwise, <see langword="false" />.</returns>
    public static bool operator !=(Optional<T> left, Optional<T> right) => !left.Equals(right);

    /// <inheritdoc />
    public override string ToString() =>
        !IsDefined ? "<undefined>" : _value is null ? "null" : _value.ToString() ?? string.Empty;
}
