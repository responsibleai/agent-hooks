// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;

namespace ResponsibleAI.AgentHooks;

[Trait("Category", "draft")]
public sealed class SchemasTests
{
    private static JsonObject ValidPreToolCallRequest() => HookSerializer.Serialize(new PreToolCallRequest
    {
        Timestamp = DateTimeOffset.Parse("2026-01-01T00:00:00Z", CultureInfo.InvariantCulture),
        ToolCall = new ToolCall
        {
            Id = "tc-1",
            Name = "search",
            Args = new JsonObject { ["q"] = "hello" },
        },
    });

    [Fact]
    public void ValidDraftRequestAndResponsePass()
    {
        var request = ValidPreToolCallRequest();
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        Assert.Empty(Schemas.Errors(request, nameof(PreToolCallRequest)));

        var response = HookSerializer.Serialize(new PreToolHookResponse
        {
            Verdict = new AllowVerdict { Reason = "ok" },
        });
        Assert.True(Schemas.IsValid(response, nameof(PreToolHookResponse)));
        Assert.Empty(Schemas.Errors(response, nameof(PreToolHookResponse)));
    }

    [Fact]
    public void RemovedAgentMetadataIsUnconstrainedOnOpenRequests()
    {
        var request = ValidPreToolCallRequest();
        Assert.False(request.ContainsKey("agent"));
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));

        request["agent"] = new JsonObject { ["version"] = 1 };
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        var typed = HookSerializer.Deserialize<PreToolCallRequest>(request);
        Assert.Equal(1, typed.AdditionalProperties["agent"].GetProperty("version").GetInt32());
        Assert.True(JsonNode.DeepEquals(request, HookSerializer.Serialize(typed)));

        request["agent"] = "legacy";
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));
    }

    [Fact]
    public void MissingRequiredMembersReportRootError()
    {
        var request = ValidPreToolCallRequest();
        request.Remove("tool_call");
        Assert.False(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        var requestErrors = Schemas.Errors(request, nameof(PreToolCallRequest));
        Assert.Contains(requestErrors, e => e.Pointer == "" && e.Message.Contains("tool_call", StringComparison.Ordinal));

        var response = new JsonObject();
        Assert.False(Schemas.IsValid(response, nameof(PreToolHookResponse)));
        var responseErrors = Schemas.Errors(response, nameof(PreToolHookResponse));
        Assert.Contains(responseErrors, e => e.Pointer == "" && e.Message.Contains("verdict", StringComparison.Ordinal));
    }

    [Fact]
    public void UnknownMembersAreAcceptedButKnownMembersStayTyped()
    {
        var request = ValidPreToolCallRequest();
        request["tool_call"]!.AsObject()["unexpected"] = true;
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));

        var response = new JsonObject
        {
            ["verdict"] = new JsonObject { ["decision"] = "allow", ["unexpected"] = "x" },
            ["unexpected"] = 1,
        };
        Assert.True(Schemas.IsValid(response, nameof(PreToolHookResponse)));

        request["tool_call"]!.AsObject()["name"] = 7;
        Assert.False(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        Assert.Contains(Schemas.Errors(request, nameof(PreToolCallRequest)), e => e.Pointer == "/tool_call/name");
    }

    [Fact]
    public void UnresolvedResolutionRejectsAnExplicitNullVerdict()
    {
        var resolution = JsonNode.Parse(File.ReadAllText(HookEmitterTests.Example("ApprovalResolution/unresolved.json")))!.AsObject();
        Assert.True(Schemas.IsValid(resolution, "ApprovalResolution"));

        resolution["verdict"] = null;
        Assert.Contains(Schemas.DetailedErrors(resolution, "ApprovalResolution"),
            e => e.Pointer == "/verdict" && e.Keyword == "not");
    }

    [Fact]
    public void InvalidDateTimeFormatReportsTimestampPointer()
    {
        var request = ValidPreToolCallRequest();
        request["timestamp"] = "not-a-timestamp";
        Assert.False(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        Assert.Contains(Schemas.Errors(request, nameof(PreToolCallRequest)), e => e.Pointer == "/timestamp");
    }

    [Fact]
    public void CrossDocumentRefResolvesValidAndInvalidInstances()
    {
        var valid = new JsonObject
        {
            ["context_identity"] = "sha256:" + new string('a', 64),
            ["interception_point"] = "pre_tool_call",
            ["verdict"] = new JsonObject { ["decision"] = "deny" },
            ["context"] = ValidPreToolCallRequest(),
        };
        Assert.True(Schemas.IsValid(valid, nameof(ApprovalRequest)));
        Assert.Empty(Schemas.Errors(valid, nameof(ApprovalRequest)));

        var invalidPoint = (JsonObject)valid.DeepClone();
        invalidPoint["interception_point"] = 7;
        Assert.False(Schemas.IsValid(invalidPoint, nameof(ApprovalRequest)));
        Assert.Contains(Schemas.Errors(invalidPoint, nameof(ApprovalRequest)), e => e.Pointer == "/interception_point");

        var invalidContext = (JsonObject)valid.DeepClone();
        invalidContext["context"]!.AsObject()["timestamp"] = "bad";
        Assert.False(Schemas.IsValid(invalidContext, nameof(ApprovalRequest)));
        Assert.Contains(Schemas.Errors(invalidContext, nameof(ApprovalRequest)), e => e.Pointer.StartsWith("/context", StringComparison.Ordinal));
    }

    [Fact]
    public void EverySchemaMapsToAGeneratedContract()
    {
        var root = Path.GetDirectoryName(Path.GetDirectoryName(Path.GetDirectoryName(HookEmitterTests.Example("HostDeclaration/document-policy.json"))))!;
        var schemas = Directory.EnumerateFiles(Path.Combine(root, "generated"), "*.json").Select(Path.GetFileNameWithoutExtension).ToList();
        Assert.Equal(25, schemas.Count);
        using var empty = JsonDocument.Parse("{}");
        // Every schema name resolves to a contract; an unmapped name throws.
        foreach (var schema in schemas)
            _ = Schemas.Errors(empty.RootElement, schema!);
    }

    [Fact]
    public void ContractsAcceptPublishedSchemaExamples()
    {
        var root = Path.GetDirectoryName(Path.GetDirectoryName(HookEmitterTests.Example("HostDeclaration/document-policy.json")))!;
        foreach (var path in Directory.EnumerateFiles(root, "*.json", SearchOption.AllDirectories))
        {
            var schema = Path.GetFileName(Path.GetDirectoryName(path))!;
            // Standalone verdicts are exercised through the point-specific response examples.
            if (schema == "Verdict") continue;
            using var document = JsonDocument.Parse(File.ReadAllText(path));
            Assert.True(Schemas.IsValid(document.RootElement, schema), path);
        }
    }

    [Fact]
    public void PatternsUseAbsoluteEndAndExtensionDiagnosticsDoNotEchoKeys()
    {
        var request = ValidPreToolCallRequest();
        request["tool_call"]!["content_hash"] = "sha256:" + new string('a', 64) + "\n";
        Assert.Contains(Schemas.DetailedErrors(request, nameof(PreToolCallRequest)),
            e => e.Pointer == "/tool_call/content_hash" && e.Keyword == "pattern");

        request["tool_call"]!.AsObject().Remove("content_hash");
        request["extensions"] = new JsonObject { ["valid_namespace"] = null };
        Assert.True(Schemas.IsValid(request, nameof(PreToolCallRequest)));
        request["extensions"]!["secret-key\n"] = "secret-value";
        var error = Assert.Single(Schemas.DetailedErrors(request, nameof(PreToolCallRequest)));
        Assert.Equal("/extensions", error.Pointer);
        Assert.Equal("propertyNames", error.Keyword);
        Assert.DoesNotContain("secret", error.Message);
    }

    [Theory]
    [InlineData("null", true)]
    [InlineData("1.0", true)]
    [InlineData("36e5", true)]
    [InlineData("0", false)]
    [InlineData("1.000000000000000000000000001", false)]
    [InlineData("3600000.000000000000000000001", false)]
    [InlineData("1e1000000000", false)]
    public void NullableIntegerBoundsAreCheckedWithoutFloatingPointRounding(string timeout, bool valid)
    {
        var declaration = JsonNode.Parse(
            """{"spec":"agent-hooks/draft","bindings":[],"configuration":{"timeouts":{}}}""")!;
        declaration["configuration"]!["timeouts"]!["interceptor_ms"] = JsonNode.Parse(timeout);
        Assert.Equal(valid, Schemas.IsValid(declaration, nameof(HostDeclaration)));
    }

    [Fact]
    public void LargeNumericTokensAreComparedWithoutBigIntegerConversion()
    {
        var declaration = JsonNode.Parse(
            """{"spec":"agent-hooks/draft","bindings":[],"configuration":{"timeouts":{}}}""")!;
        declaration["configuration"]!["timeouts"]!["interceptor_ms"] = JsonNode.Parse(new string('9', 100_000));

        Assert.False(Schemas.IsValid(declaration, nameof(HostDeclaration)));
    }

    [Fact]
    public void LengthCountsUnicodeScalarsAndArraysEnforceUniquenessAndBounds()
    {
        var declaration = JsonNode.Parse(
            """{"spec":"agent-hooks/draft","bindings":[],"host":{"name":"host","version":""}}""")!;
        declaration["host"]!["version"] = string.Concat(Enumerable.Repeat("\U0001F600", 64));
        Assert.True(Schemas.IsValid(declaration, nameof(HostDeclaration)));
        declaration["host"]!["version"] = string.Concat(Enumerable.Repeat("\U0001F600", 65));
        Assert.Contains(Schemas.DetailedErrors(declaration, nameof(HostDeclaration)),
            e => e.Pointer == "/host/version" && e.Keyword == "maxLength");

        declaration.AsObject().Remove("host");
        declaration["surface"] = new JsonObject { ["interception_points"] = new JsonArray("agent_startup", "input", "output", "agent_shutdown") };
        Assert.True(Schemas.IsValid(declaration, nameof(HostDeclaration)));
        declaration["surface"]!["interception_points"]![3] = "input";
        Assert.Contains(Schemas.DetailedErrors(declaration, nameof(HostDeclaration)), e => e.Keyword == "uniqueItems");
        declaration["surface"]!["interception_points"]!.AsArray().RemoveAt(3);
        Assert.Contains(Schemas.DetailedErrors(declaration, nameof(HostDeclaration)), e => e.Keyword == "minItems");
        declaration["surface"]!["interception_points"] = new JsonArray("bad", "bad");
        Assert.Contains(Schemas.DetailedErrors(declaration, nameof(HostDeclaration)), e => e.Keyword == "minItems");
    }

    [Theory]
    [InlineData("2024-02-29t23:59:59.123456789z", true)]
    [InlineData("2026-01-01T00:00:00+14:00", true)]
    [InlineData("2026-01-01T00:00:00+23:59", true)]
    [InlineData("1998-12-31T23:59:60Z", true)]
    [InlineData("1999-01-01T00:59:60+01:00", true)]
    [InlineData("2024-01-15T23:59:60Z", false)]
    [InlineData("2026-02-29T00:00:00Z", false)]
    [InlineData("2026-01-01T24:00:00Z", false)]
    [InlineData("2026-01-01T00:00:00", false)]
    [InlineData("2026-01-01T00:00:00Z\n", false)]
    public void TimestampUsesRfc3339Semantics(string timestamp, bool valid)
    {
        var request = ValidPreToolCallRequest();
        request["timestamp"] = timestamp;
        Assert.Equal(valid, Schemas.IsValid(request, nameof(PreToolCallRequest)));
    }

    [Fact]
    public void InterceptionRecordCrossMemberRulesAreValidated()
    {
        var record = JsonNode.Parse(File.ReadAllText(HookEmitterTests.Example("InterceptionRecord/allow.json")))!.AsObject();
        record["composition"]!["profile"] = "parallel/strictest";
        record.Remove("verdicts");
        Assert.False(Schemas.IsValid(record, nameof(InterceptionRecord)));
        record["verdicts"] = new JsonArray();
        Assert.True(Schemas.IsValid(record, nameof(InterceptionRecord)));
        record["identity_provider"] = null;
        record["input_identity"] = "must-be-null";
        Assert.False(Schemas.IsValid(record, nameof(InterceptionRecord)));
        record["input_identity"] = null;
        record["enforced_identity"] = null;
        Assert.True(Schemas.IsValid(record, nameof(InterceptionRecord)));
    }
}
