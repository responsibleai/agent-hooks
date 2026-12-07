// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks.Contracts;
using Xunit;
using Draft = AgentHooks.Contracts.Draft;

namespace AgentHooks.Tests;

public sealed class JcsTests
{
    [Theory]
    [InlineData("-0.0", "0")]
    [InlineData("0.9999999999999999", "0.9999999999999999")]
    [InlineData("1e21", "1e+21")]
    [InlineData("1e20", "100000000000000000000")]
    [InlineData("1e-7", "1e-7")]
    [InlineData("5e-324", "5e-324")]
    [InlineData("9007199254740993.0", "9007199254740992")]
    [InlineData("9.999999999999997e22", "9.999999999999997e+22")]
    public void NumbersUseEcmaScriptFormatting(string json, string expected) =>
        Assert.Equal(expected, Jcs.Canonicalize(JsonNode.Parse(json)));

    [Theory]
    [InlineData("9007199254740992")]
    [InlineData("-18446744073709551616")]
    public void IntegersOutsideTheSafeDomainFailClosed(string json)
    {
        var error = Assert.Throws<HookException>(() => Jcs.Canonicalize(JsonNode.Parse(json)));
        Assert.Equal(HostErrors.ContextInvalid, error.Reason);
        Assert.DoesNotContain(json, error.Detail);
    }

    [Fact]
    [Trait("Category", "draft")]
    public void DistinctCloseDecimalsProduceDistinctIdentities()
    {
        static Draft.PreToolCallRequest Make(double n) => new()
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            ToolCall = new Draft.ToolCall
            {
                Id = "tc",
                Name = "t",
                Args = new JsonObject { ["n"] = n },
            },
        };

        Assert.NotEqual(
            Jcs.ContextIdentity(ContractSerializer.Serialize(Make(0.9999999999999999))),
            Jcs.ContextIdentity(ContractSerializer.Serialize(Make(1.0))));
    }

    [Theory]
    [Trait("Category", "draft")]
    [InlineData("2026-01-01T00:00:00.000Z")]
    [InlineData("2026-01-01T00:00:00.000+00:00")]
    [InlineData("2026-01-01T05:30:00.000+05:30")]
    public void TypedRoundTripPreservesTimestampIdentityUntilReassigned(string timestamp)
    {
        var raw = new JsonObject
        {
            ["spec"] = "agent-hooks/draft",
            ["interception_point"] = "agent_startup",
            ["timestamp"] = timestamp,
            ["agent_init"] = new JsonObject { ["tools_registered"] = new JsonArray() },
        };
        var request = ContractSerializer.Deserialize<Draft.AgentStartupRequest>(raw);
        var wire = ContractSerializer.Serialize(request);
        Assert.True(JsonNode.DeepEquals(raw, wire));
        Assert.Equal(Jcs.ContextIdentity(raw), Jcs.ContextIdentity(wire));

        var instant = request.Timestamp;
        request.Timestamp = instant;
        var fresh = new Draft.AgentStartupRequest { Timestamp = instant, AgentInit = request.AgentInit };
        Assert.True(JsonNode.DeepEquals(ContractSerializer.Serialize(fresh), ContractSerializer.Serialize(request)));
        Assert.NotEqual(Jcs.ContextIdentity(raw), Jcs.ContextIdentity(ContractSerializer.Serialize(fresh)));
    }

    [Fact]
    public void DuplicateMembersInParsedJsonNodeFailClosed()
    {
        var duplicate = JsonNode.Parse("{\"x\":1,\"x\":2}");
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(duplicate)).Reason);

        var nested = JsonNode.Parse("{\"a\":{\"x\":1,\"x\":2}}");
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(nested)).Reason);
    }

    [Theory]
    [InlineData("\"\\uD800\"")]
    [InlineData("{\"\\uD800\":1}")]
    [InlineData("{\"x\":1,\"x\":2}")]
    [InlineData("1e309")]
    public void ParseRejectsInvalidJsonText(string json) =>
        Assert.Throws<JsonException>(() => Jcs.Parse(json));

    [Fact]
    public void ParseValidatesArguments()
    {
        Assert.Throws<ArgumentNullException>(() => Jcs.Parse(null!));
        Assert.Throws<ArgumentOutOfRangeException>(() => Jcs.Parse("{}", 0));
    }

    [Fact]
    public void DepthLimitIsConsistentAcrossParseAndCanonicalize()
    {
        static string Nest(int depth) => new string('[', depth) + "0" + new string(']', depth);

        var atLimit = Jcs.Parse(Nest(128));
        Assert.Equal(Nest(128), Jcs.Canonicalize(atLimit));

        Assert.ThrowsAny<JsonException>(() => Jcs.Parse(Nest(129)));
        var tooDeep = JsonNode.Parse(Nest(129), documentOptions: new() { MaxDepth = 256 });
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(tooDeep)).Reason);

        JsonNode deepInMemory = JsonValue.Create(0)!;
        for (var i = 0; i < 2000; i++) deepInMemory = new JsonArray(deepInMemory);
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(deepInMemory)).Reason);
    }

    [Fact]
    public void ContractHandlesDateTimeLeavesAndRejectsInvalidInputs()
    {
        var withDates = new JsonObject
        {
            ["dt"] = JsonValue.Create(new DateTime(2026, 1, 1, 0, 0, 0, DateTimeKind.Utc)),
            ["dto"] = JsonValue.Create(new DateTimeOffset(2026, 1, 1, 0, 0, 0, TimeSpan.Zero)),
        };
        Assert.Equal("{\"dt\":\"2026-01-01T00:00:00Z\",\"dto\":\"2026-01-01T00:00:00+00:00\"}", Jcs.Canonicalize(withDates));

        Assert.Throws<JsonException>(() => ContractSerializer.Serialize("not-an-object"));
        Assert.Throws<ArgumentOutOfRangeException>(() => Points.RequestSchema((Draft.InterceptionPoint)99));
        Assert.Throws<ArgumentOutOfRangeException>(() => Points.ResponseSchema((Draft.InterceptionPoint)99));
    }

    [Fact]
    public void LoneSurrogatesFailClosedBeforeSerialization()
    {
        var typed = new Draft.PreToolCallRequest
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            Trace = new Draft.ContextMetadataTrace { TraceId = "\uD800" },
            ToolCall = new Draft.ToolCall { Id = "tc", Name = "t", Args = new JsonObject() },
        };
        Assert.Throws<JsonException>(() => ContractSerializer.Serialize(typed));

        var badKey = new Draft.PreToolCallRequest
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            ToolCall = new Draft.ToolCall { Id = "tc", Name = "t", Args = new JsonObject() },
            Extensions = new Draft.Extensions { ["\uD800"] = JsonSerializer.SerializeToElement(1) },
        };
        Assert.Throws<JsonException>(() => ContractSerializer.Serialize(badKey));

        var badExtensionData = new Draft.PreToolCallRequest
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            ToolCall = new Draft.ToolCall { Id = "tc", Name = "t", Args = new JsonObject() },
            AdditionalProperties = new Dictionary<string, JsonElement> { ["\uDC00"] = JsonSerializer.SerializeToElement(1) },
        };
        Assert.Throws<JsonException>(() => ContractSerializer.Serialize(badExtensionData));

        var badOptional = new Draft.ApprovalConfig { Resolver = new Optional<string?>("\uD800") };
        Assert.Throws<JsonException>(() => ContractSerializer.Serialize(badOptional));

        var badNodeValue = new JsonObject { ["k"] = "\uD800" };
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(badNodeValue)).Reason);

        var badNodeKey = new JsonObject { ["\uD800"] = 1 };
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(badNodeKey)).Reason);

        var badCharValue = JsonValue.Create('\uD800');
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.Canonicalize(badCharValue)).Reason);

        var badFromJson = new JsonObject { ["trace_id"] = "\uD800" };
        Assert.Throws<JsonException>(() => ContractSerializer.Deserialize<Draft.ContextMetadataTrace>(badFromJson));
    }

    [Fact]
    [Trait("Category", "draft")]
    public void InvalidEnvelopesFailClosedInContextIdentity()
    {
        static JsonObject ValidBase() => ContractSerializer.Serialize(new Draft.PreToolCallRequest
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            ToolCall = new Draft.ToolCall { Id = "tc", Name = "t", Args = new JsonObject() },
        });

        var missingPoint = ValidBase();
        missingPoint.Remove("interception_point");
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.ContextIdentity(missingPoint)).Reason);

        var unknownPoint = ValidBase();
        unknownPoint["interception_point"] = "not_a_point";
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.ContextIdentity(unknownPoint)).Reason);

        var nonObjectTrace = ValidBase();
        nonObjectTrace["trace"] = "x";
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.ContextIdentity(nonObjectTrace)).Reason);

        var missingToolCall = ValidBase();
        missingToolCall.Remove("tool_call");
        Assert.Equal(HostErrors.ContextInvalid, Assert.Throws<HookException>(() => Jcs.ContextIdentity(missingToolCall)).Reason);
    }

    [Fact]
    public void TruncateReservesEllipsisBytesWithinLimit()
    {
        var exact = new string('a', 256);
        Assert.Equal(exact, Jcs.Truncate(exact));

        var ascii = Jcs.Truncate(new string('a', 300))!;
        Assert.EndsWith("\u2026", ascii, StringComparison.Ordinal);
        Assert.Equal(256, Encoding.UTF8.GetByteCount(ascii));

        var multibyte = Jcs.Truncate(new string('\u00E9', 150))!;
        Assert.EndsWith("\u2026", multibyte, StringComparison.Ordinal);
        Assert.True(Encoding.UTF8.GetByteCount(multibyte) <= 256);

        var emoji = Jcs.Truncate(string.Concat(Enumerable.Repeat("🌍", 100)))!;
        Assert.EndsWith("\u2026", emoji, StringComparison.Ordinal);
        Assert.True(Encoding.UTF8.GetByteCount(emoji) <= 256);

        Assert.Equal("ab", Jcs.Truncate("abcd", 2));
        Assert.Equal("\u2026", Jcs.Truncate("abcd", 3));
    }

    [Fact]
    [Trait("Category", "draft")]
    public void IdentityBindsOnlyTheRequiredProjection()
    {
        var request = new Draft.PreToolCallRequest
        {
            Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
            Trace = new Draft.ContextMetadataTrace { TraceId = "ignored" },
            ToolCall = new Draft.ToolCall
            {
                Id = "tc",
                Name = "t",
                Args = new JsonObject { ["x"] = 1 },
                ContentHash = "sha256:" + new string('0', 64),
            },
            Extensions = new Draft.Extensions { ["host"] = JsonSerializer.SerializeToElement(new { big = 18446744073709551616m }) },
        };

        // An independently computed SHA-256 over the §10.1 required-member preimage.
        var withoutAgent = ContractSerializer.Serialize(request);
        var legacyAgent = (JsonObject)withoutAgent.DeepClone();
        legacyAgent["agent"] = new JsonObject { ["framework"] = "legacy", ["version"] = "1.0" };

        Assert.Equal(
            "sha256:e74bf9336de0ea7cda02f755f5530f5a461a1aa98a3a94052f7f41aa001a6c7a",
            Jcs.ContextIdentity(withoutAgent));
        Assert.Equal(Jcs.ContextIdentity(withoutAgent), Jcs.ContextIdentity(legacyAgent));
    }

    private static readonly JsonArray Golden = LoadGolden();

    public static TheoryData<string> GoldenFixtures() => new(Golden.Where(f => f!["expect"]!["canonical_json"] is not null).Select(f => (string)f!["id"]!));

    /// <summary>Cross-SDK canonical JSON fixtures; their identities are 0.1-shaped (they bind <c>target</c>) and are not asserted.</summary>
    [Theory]
    [MemberData(nameof(GoldenFixtures))]
    public void GoldenCanonicalJson(string id)
    {
        var fixture = Golden.Single(f => (string)f!["id"]! == id)!;
        var expected = (string)fixture["expect"]!["canonical_json"]!;
        if (id == "G-15-rfc8785-numbers")
        {
            // conformance/golden/identity.json was generated by Rust serde_json without float_roundtrip,
            // which mis-rounds 9.999999999999997e+22 to 9.999999999999996e+22; reconcile separately.
            expected = expected.Replace("9.999999999999996e+22", "9.999999999999997e+22", StringComparison.Ordinal);
        }
        Assert.Equal(expected, Jcs.Canonicalize(fixture["ctx"]));
    }

    private static JsonArray LoadGolden([CallerFilePath] string source = "") =>
        JsonNode.Parse(File.ReadAllText(Path.Combine(Path.GetDirectoryName(source)!, "../../../../conformance/golden/identity.json")))!["fixtures"]!.AsArray();
}
