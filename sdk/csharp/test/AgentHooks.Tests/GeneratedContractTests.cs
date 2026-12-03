// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks.Contracts;
using AgentHooks.Contracts.Draft;
using Draft = AgentHooks.Contracts.Draft;
using JsonObject = System.Text.Json.Nodes.JsonObject;
using Xunit;

namespace AgentHooks.Tests;

[Trait("Category", "draft")]
public sealed class GeneratedContractTests
{
    private static string ExamplesDirectory([CallerFilePath] string source = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(source)!, "../../../../spec/draft/schema/examples"));

    public static IEnumerable<object[]> Examples()
    {
        foreach (var path in Directory.EnumerateFiles(ExamplesDirectory(), "*.json", SearchOption.AllDirectories).Order())
        {
            var group = Path.GetFileName(Path.GetDirectoryName(path))!;
            var type = group == "Verdict" ? VerdictType(path) :
                typeof(Draft.AgentContext).Assembly.GetType($"AgentHooks.Contracts.Draft.{group}", throwOnError: true)!;
            yield return [Path.GetRelativePath(ExamplesDirectory(), path), type];
        }
    }

    private static Type VerdictType(string path)
    {
        var json = JsonNode.Parse(File.ReadAllText(path))!;
        if (json["decision"]!.GetValue<string>() != "transform") return typeof(Draft.INonTransformVerdict);
        return json["transform"]!.AsObject().Single().Key switch
        {
            "input" => typeof(Draft.InputTransformVerdict),
            "messages" => typeof(Draft.PreModelTransformVerdict),
            "response" => typeof(Draft.PostModelTransformVerdict),
            "args" => typeof(Draft.PreToolTransformVerdict),
            "value" => typeof(Draft.PostToolTransformVerdict),
            "output" => typeof(Draft.OutputTransformVerdict),
            var key => throw new InvalidOperationException($"Unexpected transform example: {key}"),
        };
    }

    [Theory]
    [MemberData(nameof(Examples))]
    public void SpecExamplesRoundTripWithoutChangingWireShape(string example, Type contract)
    {
        var json = File.ReadAllText(Path.Combine(ExamplesDirectory(), example));
        var value = JsonSerializer.Deserialize(json, contract);
        Assert.NotNull(value);
        var actual = JsonSerializer.Serialize(value, contract);
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(json), JsonNode.Parse(actual)), actual);
    }

    [Fact]
    public void OptionalValuesPreserveOmissionNullFalseAndZero()
    {
        var timeouts = JsonSerializer.Deserialize<Draft.TimeoutsConfig>("""{"interceptor_ms":null}""")!;
        Assert.True(timeouts.InterceptorMs.IsDefined);
        Assert.Null(timeouts.InterceptorMs.Value);
        Assert.False(timeouts.ApprovalResolverMs.IsDefined);
        Assert.Throws<InvalidOperationException>(() => timeouts.ApprovalResolverMs.Value);
        Assert.Equal("""{"interceptor_ms":null}""", JsonSerializer.Serialize(timeouts));

        timeouts.InterceptorMs = 5000L;
        Assert.Equal("""{"interceptor_ms":5000}""", JsonSerializer.Serialize(timeouts));
        Assert.Equal("""{"prompt_tokens":0}""",
            JsonSerializer.Serialize(JsonSerializer.Deserialize<Draft.Usage>("""{"prompt_tokens":0}""")));
        var usage = JsonSerializer.Deserialize<Draft.Usage>("{}")!;
        Assert.Null(usage.PromptTokens);
        Assert.Equal("{}", JsonSerializer.Serialize(usage));
    }

    [Theory]
    [InlineData("""{"id":"one","kind":"example.kind"}""", false)]
    [InlineData("""{"id":"one","kind":"example.kind","config":null}""", true)]
    [InlineData("""{"id":"one","kind":"example.kind","config":{"enabled":false}}""", true)]
    public void BindingConfigPreservesPresenceAndArbitraryJson(string json, bool defined)
    {
        var binding = JsonSerializer.Deserialize<Draft.Binding>(json)!;
        Assert.Equal(defined, binding.Config.IsDefined);
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(json), JsonNode.Parse(JsonSerializer.Serialize(binding))));
    }

    [Theory]
    [InlineData("{}", false, null)]
    [InlineData("""{"resolver":null}""", true, null)]
    [InlineData("""{"resolver":"human"}""", true, "human")]
    public void OptionalStringsPreserveOmissionNullAndValue(string json, bool defined, string? value)
    {
        var approval = JsonSerializer.Deserialize<Draft.ApprovalConfig>(json)!;
        Assert.Equal(defined, approval.Resolver.IsDefined);
        if (defined) Assert.Equal(value, approval.Resolver.Value);
        Assert.Equal(json, JsonSerializer.Serialize(approval));
    }

    [Fact]
    public void OptionalIntegersRoundTripAndRejectFractionalValues()
    {
        const long max = long.MaxValue;
        var integer = max.ToString();
        var options = new JsonSerializerOptions();
        var value = JsonSerializer.Deserialize<Optional<long>>(integer, options);
        Assert.Equal(max, value.Value);
        Assert.Equal(integer, JsonSerializer.Serialize(value, options));
        var nullable = JsonSerializer.Deserialize<Optional<long?>>(integer, options);
        Assert.Equal(max, nullable.Value);
        Assert.Equal(integer, JsonSerializer.Serialize(nullable, options));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Optional<long?>>("0.5", options));
    }

    [Fact]
    public void BufferedSurfacePreservesOmissionAndEnforcesItsLiteralDiscriminator()
    {
        Assert.Equal("{}", JsonSerializer.Serialize<Draft.Surface>(new Draft.BufferedSurface()));
        Assert.Equal("""{"buffered_output":false,"exposure_bound":"one token"}""",
            JsonSerializer.Serialize<Draft.Surface>(new Draft.UnbufferedSurface { ExposureBound = "one token" }));
        Assert.Equal("""{"buffered_output":true}""",
            JsonSerializer.Serialize<Draft.Surface>(new Draft.BufferedSurface { BufferedOutput = true }));
        Assert.Throws<JsonException>(() => _ = new Draft.BufferedSurface { BufferedOutput = false });
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.BufferedSurface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.Surface>("""{"buffered_output":"true"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.Surface>(
            """{"buffered_output":"false","exposure_bound":"one token"}"""));
    }

    [Fact]
    public void HookResponsesExposeTheirTypedTransformAndRejectUnsupportedDecisions()
    {
        var response = JsonSerializer.Deserialize<Draft.InputHookResponse>(
            """{"verdict":{"decision":"transform","transform":{"input":{"role":"user","content":["redacted"]}}}}""")!;
        var transform = Assert.IsType<Draft.InputTransformVerdict>(response.Verdict);
        Assert.Equal(Draft.InputRole.User, transform.Transform.Input.Role);
        Assert.Equal("redacted", transform.Transform.Input.Content[0].GetString());
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.AgentStartupHookResponse>(
            """{"verdict":{"decision":"transform","transform":{}}}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.InputHookResponse>(
            """{"verdict":{"decision":"warn"}}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.InputHookResponse>(
            """{"verdict":{"decision":"allow","transform":{}}}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.InputHookResponse>("{}"));
    }

    [Theory]
    [InlineData(typeof(Draft.IAgentStartupHook), nameof(Draft.IAgentStartupHook.OnAgentStartupAsync), typeof(Draft.AgentStartupRequest), typeof(Draft.AgentStartupHookResponse))]
    [InlineData(typeof(Draft.IInputHook), nameof(Draft.IInputHook.OnInputAsync), typeof(Draft.InputRequest), typeof(Draft.InputHookResponse))]
    [InlineData(typeof(Draft.IPreModelCallHook), nameof(Draft.IPreModelCallHook.OnPreModelCallAsync), typeof(Draft.PreModelCallRequest), typeof(Draft.PreModelHookResponse))]
    [InlineData(typeof(Draft.IPostModelCallHook), nameof(Draft.IPostModelCallHook.OnPostModelCallAsync), typeof(Draft.PostModelCallRequest), typeof(Draft.PostModelHookResponse))]
    [InlineData(typeof(Draft.IPreToolCallHook), nameof(Draft.IPreToolCallHook.OnPreToolCallAsync), typeof(Draft.PreToolCallRequest), typeof(Draft.PreToolHookResponse))]
    [InlineData(typeof(Draft.IPostToolCallHook), nameof(Draft.IPostToolCallHook.OnPostToolCallAsync), typeof(Draft.PostToolCallRequest), typeof(Draft.PostToolHookResponse))]
    [InlineData(typeof(Draft.IOutputHook), nameof(Draft.IOutputHook.OnOutputAsync), typeof(Draft.OutputRequest), typeof(Draft.OutputHookResponse))]
    [InlineData(typeof(Draft.IAgentShutdownHook), nameof(Draft.IAgentShutdownHook.OnAgentShutdownAsync), typeof(Draft.AgentShutdownRequest), typeof(Draft.AgentShutdownHookResponse))]
    [InlineData(typeof(Draft.IApprovalResolver), nameof(Draft.IApprovalResolver.OnResolveAsync), typeof(Draft.ApprovalRequest), typeof(Draft.ApprovalResolution))]
    public void HookMethodsExposeTypedRequestsAndResponses(Type contract, string name, Type request, Type response)
    {
        var method = contract.GetMethod(name);
        Assert.NotNull(method);
        if (contract != typeof(Draft.IApprovalResolver))
        {
            Assert.True(typeof(Draft.IHook).IsAssignableFrom(contract));
            Assert.True(contract.IsAssignableFrom(typeof(Draft.IInterceptor)));
            Assert.True(typeof(Draft.IHookRequest).IsAssignableFrom(request));
        }
        else
        {
            Assert.False(typeof(Draft.IHook).IsAssignableFrom(contract));
        }
        Assert.Equal(typeof(Task<>).MakeGenericType(response), method.ReturnType);
        var parameters = method.GetParameters();
        Assert.Equal(2, parameters.Length);
        Assert.Equal(request, parameters[0].ParameterType);
        Assert.Equal(typeof(CancellationToken), parameters[1].ParameterType);
        Assert.True(parameters[1].HasDefaultValue);
    }

    [Fact]
    public void HookMarkerAndRequestInterfacesExposeExpectedContracts()
    {
        Assert.True(typeof(Draft.IHook).IsAssignableFrom(typeof(Draft.IInterceptor)));

        Draft.IHookRequest request = JsonSerializer.Deserialize<Draft.PreToolCallRequest>(
            File.ReadAllText(Path.Combine(ExamplesDirectory(), "AgentContext/pre-tool-call.json")))!;
        Assert.Equal("agent-hooks/draft", request.Spec);
        Assert.Equal(Draft.InterceptionPoint.PreToolCall, request.InterceptionPoint);
        Assert.False(string.IsNullOrEmpty(request.Timestamp));
        Assert.True(request.Sequence >= 0);
        Assert.NotNull(request.Agent);
        Assert.NotNull(request.Session);
        Assert.Null(request.Extensions);
    }

    [Fact]
    public void DiscriminatedUnionsUseAbstractClassesWhenExclusiveAndInterfacesWhenShared()
    {
        foreach (var exclusive in new[] { typeof(Draft.AgentContext), typeof(Draft.Surface), typeof(Draft.ApprovalResolution) })
        {
            Assert.True(exclusive.IsClass && exclusive.IsAbstract);
            var ctors = exclusive.GetConstructors(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
            var ctor = Assert.Single(ctors);
            Assert.True(ctor.IsAssembly);
            Assert.Empty(ctor.GetParameters());
        }

        foreach (var shared in new[]
        {
            typeof(Draft.INonTransformVerdict),
            typeof(Draft.IInputHookResponseVerdict),
            typeof(Draft.IPreModelHookResponseVerdict),
            typeof(Draft.IPostModelHookResponseVerdict),
            typeof(Draft.IPreToolHookResponseVerdict),
            typeof(Draft.IPostToolHookResponseVerdict),
            typeof(Draft.IOutputHookResponseVerdict),
        })
        {
            Assert.True(shared.IsInterface);
        }
    }

    [Fact]
    public void LiftableDenyHelpersReadAdditionalPropertiesWithoutChangingWireShape()
    {
        const string json = """{"decision":"deny","reason":"needs_review","message":"Check recipient","approval":{"scope":"egress"}}""";
        var deny = JsonSerializer.Deserialize<Draft.LiftableDeny>(json)!;
        Assert.Equal("needs_review", deny.Reason);
        Assert.Equal("Check recipient", deny.Message);
        Assert.NotNull(deny.Approval);
        Assert.Equal("egress", deny.Approval.Value.GetProperty("scope").GetString());
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(json), JsonNode.Parse(JsonSerializer.Serialize(deny))));

        var minimal = JsonSerializer.Deserialize<Draft.LiftableDeny>("""{"decision":"deny","reason":123,"message":null}""")!;
        Assert.Null(minimal.Reason);
        Assert.Null(minimal.Message);
        Assert.Null(minimal.Approval);
    }

    [Fact]
    public void ResponseFactoriesPopulateOptionalVerdictAndResponseMetadata()
    {
        Draft.Warning[] warnings = [new() { Reason = "soft_warn", Message = "heads up" }];
        string[] labels = ["pii_checked"];
        var evidence = new Draft.Evidence { Artefact = "sha256:" + new string('a', 64) };
        var extensions = new Draft.Extensions { ["acme"] = JsonSerializer.SerializeToElement(true) };

        var allow = Draft.InputHookResponse.Allow(
            reason: "clean",
            message: "ok",
            warnings: warnings,
            resultLabels: labels,
            evidence: evidence,
            extensions: extensions);
        var allowVerdict = Assert.IsType<Draft.AllowVerdict>(allow.Verdict);
        Assert.Equal("clean", allowVerdict.Reason);
        Assert.Equal("ok", allowVerdict.Message);
        Assert.Same(warnings, allowVerdict.Warnings);
        Assert.Same(labels, allowVerdict.ResultLabels);
        Assert.Same(evidence, allowVerdict.Evidence);
        Assert.Same(extensions, allow.Extensions);

        var deny = Draft.InputHookResponse.Deny(
            "blocked",
            message: "nope",
            warnings: warnings,
            evidence: evidence,
            extensions: extensions);
        var denyVerdict = Assert.IsType<Draft.DenyVerdict>(deny.Verdict);
        Assert.Equal("blocked", denyVerdict.Reason);
        Assert.Equal("nope", denyVerdict.Message);
        Assert.Same(warnings, denyVerdict.Warnings);
        Assert.Same(evidence, denyVerdict.Evidence);
        Assert.Same(extensions, deny.Extensions);
        Assert.DoesNotContain(typeof(Draft.InputHookResponse).GetMethod("Deny")!.GetParameters(), p => p.Name == "resultLabels");

        var approval = new Draft.JsonObject { ["scope"] = JsonSerializer.SerializeToElement("egress") };
        var escalate = Draft.InputHookResponse.Escalate(
            "review",
            message: "ask",
            approval: approval,
            warnings: warnings,
            evidence: evidence,
            extensions: extensions);
        var escalateVerdict = Assert.IsType<Draft.DenyVerdict>(escalate.Verdict);
        Assert.Same(approval, escalateVerdict.Approval);
        Assert.Same(warnings, escalateVerdict.Warnings);
        Assert.Same(evidence, escalateVerdict.Evidence);
        Assert.Same(extensions, escalate.Extensions);
        Assert.DoesNotContain(typeof(Draft.InputHookResponse).GetMethod("Escalate")!.GetParameters(), p => p.Name == "resultLabels");

        var transform = Draft.PostToolHookResponse.TransformValue(
            JsonSerializer.SerializeToElement("sanitized"),
            reason: "redacted",
            message: "stripped secret",
            warnings: warnings,
            resultLabels: labels,
            evidence: evidence,
            extensions: extensions);
        var transformVerdict = Assert.IsType<Draft.PostToolTransformVerdict>(transform.Verdict);
        Assert.Equal("sanitized", transformVerdict.Transform.Value.GetString());
        Assert.Equal("redacted", transformVerdict.Reason);
        Assert.Equal("stripped secret", transformVerdict.Message);
        Assert.Same(warnings, transformVerdict.Warnings);
        Assert.Same(labels, transformVerdict.ResultLabels);
        Assert.Same(evidence, transformVerdict.Evidence);
        Assert.Same(extensions, transform.Extensions);
    }

    [Fact]
    public void IntegersAndOpenMetadataAreLossless()
    {
        var json = JsonNode.Parse(File.ReadAllText(Path.Combine(ExamplesDirectory(), "AgentContext/pre-tool-call.json")))!;
        const long sequence = long.MaxValue;
        const string bigInteger = "1844674407370955161600001";
        json["sequence"] = sequence;
        json["agent"]!["extra"] = new JsonObject { ["nested"] = JsonNode.Parse(bigInteger) };
        json["tool_call"]!["args"] = new JsonObject { ["n"] = JsonNode.Parse(bigInteger), ["empty"] = null };
        var context = Assert.IsType<Draft.PreToolCallContext>(
            JsonSerializer.Deserialize<Draft.AgentContext>(json.ToJsonString()));
        Assert.Equal(sequence, context.Sequence);
        Assert.Equal(bigInteger, context.Agent.AdditionalProperties["extra"].GetProperty("nested").GetRawText());
        Assert.Equal(bigInteger, context.ToolCall.Args["n"].GetRawText());
        Assert.True(JsonNode.DeepEquals(json, JsonNode.Parse(JsonSerializer.Serialize<Draft.AgentContext>(context))));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.Usage>("""{"prompt_tokens":0.5}"""));
    }

    [Fact]
    public void UnionSelectionHonorsOptionalSurfaceDiscriminatorAndLiteralWireValues()
    {
        Assert.IsType<Draft.BufferedSurface>(JsonSerializer.Deserialize<Draft.Surface>("{}"));
        Assert.IsType<Draft.UnbufferedSurface>(JsonSerializer.Deserialize<Draft.Surface>(
            """{"buffered_output":false,"exposure_bound":"one token"}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.Surface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.Surface>("""{"buffered_output":"false"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.HostDeclaration>(
            """{"spec":"agent-hooks/0.1","bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.HostDeclaration>("""{"bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.CompositionConfig>("""{"profile":0}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.CompositionConfig>(
            """{"profile":"SequentialFirstDeny"}"""));
    }

    [Theory]
    [InlineData(Draft.InterceptionPoint.AgentStartup, "agent_startup", "AgentStartupRequest", "AgentStartupHookResponse", typeof(Draft.AgentStartupRequest), typeof(Draft.AgentStartupHookResponse), null, null)]
    [InlineData(Draft.InterceptionPoint.Input, "input", "InputRequest", "InputHookResponse", typeof(Draft.InputRequest), typeof(Draft.InputHookResponse), "input", new[] { "input" })]
    [InlineData(Draft.InterceptionPoint.PreModelCall, "pre_model_call", "PreModelCallRequest", "PreModelHookResponse", typeof(Draft.PreModelCallRequest), typeof(Draft.PreModelHookResponse), "messages", new[] { "messages" })]
    [InlineData(Draft.InterceptionPoint.PostModelCall, "post_model_call", "PostModelCallRequest", "PostModelHookResponse", typeof(Draft.PostModelCallRequest), typeof(Draft.PostModelHookResponse), "response", new[] { "response" })]
    [InlineData(Draft.InterceptionPoint.PreToolCall, "pre_tool_call", "PreToolCallRequest", "PreToolHookResponse", typeof(Draft.PreToolCallRequest), typeof(Draft.PreToolHookResponse), "args", new[] { "tool_call", "args" })]
    [InlineData(Draft.InterceptionPoint.PostToolCall, "post_tool_call", "PostToolCallRequest", "PostToolHookResponse", typeof(Draft.PostToolCallRequest), typeof(Draft.PostToolHookResponse), "value", new[] { "tool_result", "value" })]
    [InlineData(Draft.InterceptionPoint.Output, "output", "OutputRequest", "OutputHookResponse", typeof(Draft.OutputRequest), typeof(Draft.OutputHookResponse), "output", new[] { "output" })]
    [InlineData(Draft.InterceptionPoint.AgentShutdown, "agent_shutdown", "AgentShutdownRequest", "AgentShutdownHookResponse", typeof(Draft.AgentShutdownRequest), typeof(Draft.AgentShutdownHookResponse), null, null)]
    public void InterceptionPointsExposeExpectedMetadata(
        Draft.InterceptionPoint point,
        string wireName,
        string requestSchema,
        string responseSchema,
        Type requestType,
        Type responseType,
        string? transformMember,
        string[]? transformPath)
    {
        var metadata = Draft.InterceptionPoints.Get(point);
        Assert.Equal(point, metadata.Point);
        Assert.Equal(wireName, metadata.WireName);
        Assert.Equal(JsonSerializer.Serialize(point), JsonSerializer.Serialize(metadata.WireName));
        Assert.Equal(requestSchema, metadata.RequestSchema);
        Assert.Equal(responseSchema, metadata.ResponseSchema);
        Assert.Equal(requestType, metadata.RequestType);
        Assert.Equal(responseType, metadata.ResponseType);

        if (transformMember is null)
        {
            Assert.Null(metadata.TransformTarget);
        }
        else
        {
            Assert.NotNull(metadata.TransformTarget);
            Assert.Equal(transformMember, metadata.TransformTarget.Member);
            Assert.Equal(transformPath, metadata.TransformTarget.Path);
        }

        Assert.True(Draft.InterceptionPoints.TryGet(point, out var byPoint));
        Assert.Same(metadata, byPoint);
        Assert.True(Draft.InterceptionPoints.TryGetByWireName(wireName, out var byWire));
        Assert.Same(metadata, byWire);
        Assert.True(Draft.InterceptionPoints.TryParse(wireName, out var parsed));
        Assert.Equal(point, parsed);
    }

    [Fact]
    public void InterceptionPointsCoverAllEnumValuesAndRejectInvalidLookups()
    {
        var expected = Enum.GetValues<Draft.InterceptionPoint>();
        Assert.Equal(expected.Length, Draft.InterceptionPoints.All.Length);
        Assert.Equal(expected, Draft.InterceptionPoints.All.Select(m => m.Point));

        var invalid = (Draft.InterceptionPoint)99;
        Assert.Throws<ArgumentOutOfRangeException>(() => Draft.InterceptionPoints.Get(invalid));
        Assert.False(Draft.InterceptionPoints.TryGet(invalid, out var missingByPoint));
        Assert.Null(missingByPoint);

        foreach (var wire in new[] { null, "", "Input", "unknown_point" })
        {
            Assert.False(Draft.InterceptionPoints.TryGetByWireName(wire, out var missingByWire));
            Assert.Null(missingByWire);
            Assert.False(Draft.InterceptionPoints.TryParse(wire, out _));
        }
    }

    [Fact]
    public void GeneratedEnumExtensionsRoundTripAndRejectInvalidValues()
    {
        Assert.Equal("pre_tool_call", Draft.InterceptionPoint.PreToolCall.ToWire());
        Assert.True(Draft.InterceptionPointExtensions.TryParseWire("pre_tool_call", out var point));
        Assert.Equal(Draft.InterceptionPoint.PreToolCall, point);
        Assert.False(Draft.InterceptionPointExtensions.TryParseWire(null, out _));
        Assert.False(Draft.InterceptionPointExtensions.TryParseWire("PreToolCall", out _));
        Assert.Throws<ArgumentOutOfRangeException>(() => ((Draft.InterceptionPoint)99).ToWire());
        Assert.Throws<JsonException>(() => JsonSerializer.Serialize((Draft.InterceptionPoint)99));

        Assert.Equal("sequential/first_deny", Draft.CompositionProfile.SequentialFirstDeny.ToWire());
        Assert.True(Draft.CompositionProfileExtensions.TryParseWire("sequential/first_deny", out var profile));
        Assert.Equal(Draft.CompositionProfile.SequentialFirstDeny, profile);
        Assert.False(Draft.CompositionProfileExtensions.TryParseWire("unknown", out _));
        Assert.Throws<ArgumentOutOfRangeException>(() => ((Draft.CompositionProfile)99).ToWire());

        foreach (var mode in Enum.GetValues<Draft.Mode>())
        {
            var wire = mode.ToWire();
            Assert.Equal(JsonSerializer.Serialize(mode), JsonSerializer.Serialize(wire));
            Assert.True(Draft.ModeExtensions.TryParseWire(wire, out var parsed));
            Assert.Equal(mode, parsed);
        }
    }
}
