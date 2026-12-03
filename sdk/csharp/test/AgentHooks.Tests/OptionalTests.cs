// Copyright (c) Microsoft. All rights reserved.

using AgentHooks.Contracts;
using Xunit;

namespace AgentHooks.Tests;

public sealed class OptionalTests
{
    [Fact]
    public void AccessorsDistinguishAbsentFromDefinedNullAndValue()
    {
        Optional<string?> absent = default;
        Assert.False(absent.IsDefined);
        Assert.Throws<InvalidOperationException>(() => absent.Value);
        Assert.False(absent.TryGetValue(out var absentValue));
        Assert.Null(absentValue);
        Assert.Equal("fallback", absent.GetValueOrDefault("fallback"));

        var definedNull = new Optional<string?>(null);
        Assert.True(definedNull.IsDefined);
        Assert.Null(definedNull.Value);
        Assert.True(definedNull.TryGetValue(out var nullValue));
        Assert.Null(nullValue);
        Assert.Null(definedNull.GetValueOrDefault("fallback"));

        Optional<int> definedZero = 0;
        Assert.True(definedZero.TryGetValue(out var intValue));
        Assert.Equal(0, intValue);
        Assert.Equal(0, definedZero.GetValueOrDefault(7));
        Assert.Equal(7, default(Optional<int>).GetValueOrDefault(7));
    }

    [Fact]
    public void EqualityDistinguishesAbsentDefinedNullAndDefinedValues()
    {
        Optional<string?> absent = default;
        var definedNull = new Optional<string?>(null);
        var definedA = new Optional<string?>("a");

        Assert.Equal(default(Optional<string?>), absent);
        Assert.Equal(default(Optional<string?>).GetHashCode(), absent.GetHashCode());
        Assert.Equal(new Optional<string?>(null), definedNull);
        Assert.Equal(new Optional<string?>(null).GetHashCode(), definedNull.GetHashCode());
        Assert.Equal(new Optional<string?>("a"), definedA);
        Assert.Equal(new Optional<string?>("a").GetHashCode(), definedA.GetHashCode());

        Assert.NotEqual(absent, definedNull);
        Assert.NotEqual(absent, definedA);
        Assert.NotEqual(definedNull, definedA);
        Assert.NotEqual(definedA, new Optional<string?>("b"));
        Assert.True(default(Optional<int>) != new Optional<int>(0));
    }

    [Fact]
    public void ToStringFormatsAllStatesWithoutThrowingOnDefault()
    {
        Assert.Equal("<undefined>", default(Optional<string?>).ToString());
        Assert.Equal("<undefined>", default(Optional<int>).ToString());
        Assert.Equal("null", new Optional<string?>(null).ToString());
        Assert.Equal("hello", new Optional<string?>("hello").ToString());
        Assert.Equal("42", new Optional<int>(42).ToString());
    }
}
