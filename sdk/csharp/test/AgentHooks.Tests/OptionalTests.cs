// Copyright (c) Microsoft. All rights reserved.

using AgentHooks.Contracts;
using Xunit;

namespace AgentHooks.Tests;

public sealed class OptionalTests
{
    [Fact]
    public void UndefinedRepresentsAbsentState()
    {
        var undefined = Optional<string?>.Undefined;

        Assert.False(undefined.IsDefined);
        Assert.Throws<InvalidOperationException>(() => undefined.Value);
        Assert.Equal(default(Optional<string?>), undefined);
    }

    [Fact]
    public void TryGetValueDistinguishesAbsentFromPresentAndNull()
    {
        Assert.False(Optional<string?>.Undefined.TryGetValue(out var absent));
        Assert.Null(absent);

        var presentNull = new Optional<string?>(null);
        Assert.True(presentNull.TryGetValue(out var nullValue));
        Assert.Null(nullValue);

        Optional<int> presentInt = 42;
        Assert.True(presentInt.TryGetValue(out var intValue));
        Assert.Equal(42, intValue);
    }

    [Fact]
    public void GetValueOrDefaultFallsBackOnlyWhenUndefined()
    {
        Assert.Null(Optional<string?>.Undefined.GetValueOrDefault());
        Assert.Equal("fallback", Optional<string?>.Undefined.GetValueOrDefault("fallback"));

        // Explicit null is defined and must not be replaced by the fallback.
        var definedNull = new Optional<string?>(null);
        Assert.Null(definedNull.GetValueOrDefault("fallback"));

        Optional<int> undefinedInt = Optional<int>.Undefined;
        Assert.Equal(0, undefinedInt.GetValueOrDefault());
        Assert.Equal(7, undefinedInt.GetValueOrDefault(7));

        Optional<int> definedZero = 0;
        Assert.Equal(0, definedZero.GetValueOrDefault(7));
    }

    [Fact]
    public void EqualityDistinguishesUndefinedDefinedNullAndDefinedValue()
    {
        var undefined = Optional<string?>.Undefined;
        var defaultUndefined = default(Optional<string?>);
        var definedNull = new Optional<string?>(null);
        var otherDefinedNull = new Optional<string?>(null);
        var definedA = new Optional<string?>("a");
        var otherDefinedA = new Optional<string?>("a");
        var definedB = new Optional<string?>("b");

        // Same-state equality, operators, object.Equals, and hash code consistency.
        Assert.True(undefined.Equals(defaultUndefined));
        Assert.True(undefined == defaultUndefined);
        Assert.False(undefined != defaultUndefined);
        Assert.True(undefined.Equals((object)defaultUndefined));
        Assert.Equal(undefined.GetHashCode(), defaultUndefined.GetHashCode());

        Assert.True(definedNull.Equals(otherDefinedNull));
        Assert.True(definedNull == otherDefinedNull);
        Assert.False(definedNull != otherDefinedNull);
        Assert.True(definedNull.Equals((object)otherDefinedNull));
        Assert.Equal(definedNull.GetHashCode(), otherDefinedNull.GetHashCode());

        Assert.True(definedA.Equals(otherDefinedA));
        Assert.True(definedA == otherDefinedA);
        Assert.False(definedA != otherDefinedA);
        Assert.True(definedA.Equals((object)otherDefinedA));
        Assert.Equal(definedA.GetHashCode(), otherDefinedA.GetHashCode());

        // Cross-state inequality (including undefined vs explicit null and undefined vs default(int)).
        Assert.False(undefined == definedNull);
        Assert.True(undefined != definedNull);
        Assert.False(undefined == definedA);
        Assert.False(definedNull == definedA);
        Assert.False(definedA == definedB);
        Assert.True(definedA != definedB);

        Assert.False(Optional<int>.Undefined == new Optional<int>(0));
        Assert.True(Optional<int>.Undefined != new Optional<int>(0));

        // Non-Optional objects and boxed null are never equal via Equals(object?).
        Assert.False(definedNull.Equals((object?)null));
        Assert.False(undefined.Equals((object?)null));
        Assert.False(definedA.Equals((object)"a"));
        Assert.False(undefined.Equals((object)Optional<int>.Undefined));
    }

    [Fact]
    public void ToStringFormatsUndefinedNullAndDefinedValues()
    {
        Assert.Equal("<undefined>", Optional<string?>.Undefined.ToString());
        Assert.Equal("<undefined>", Optional<int>.Undefined.ToString());
        Assert.Equal("null", new Optional<string?>(null).ToString());
        Assert.Equal("null", new Optional<int?>(null).ToString());
        Assert.Equal("hello", new Optional<string?>("hello").ToString());
        Assert.Equal("42", new Optional<int>(42).ToString());
    }
}
