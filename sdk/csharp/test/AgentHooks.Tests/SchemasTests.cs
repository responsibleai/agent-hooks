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
}
