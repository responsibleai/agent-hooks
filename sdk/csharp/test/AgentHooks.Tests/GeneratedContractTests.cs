// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks.Contracts;
using AgentHooks.Contracts.Draft;
using Draft = AgentHooks.Contracts.Draft;
using Xunit;

namespace AgentHooks.Tests;

[Trait("Category", "draft")]
public sealed class GeneratedContractTests
{
    private static string ExamplesDirectory() => TestBundle.SpecExamplesDirectory();

    public static IEnumerable<object[]> Examples()
    {
        foreach (var path in Directory.EnumerateFiles(ExamplesDirectory(), "*.json", SearchOption.AllDirectories).Order())
        {
            var group = Path.GetFileName(Path.GetDirectoryName(path))!;
            var type = group switch
            {
                "Verdict" => VerdictType(path),
                "AgentContext" => typeof(Draft.IAgentContext),
                "ApprovalResolution" => typeof(Draft.IApprovalResolution),
                _ => typeof(Draft.IAgentContext).Assembly.GetType($"AgentHooks.Contracts.Draft.{group}", throwOnError: true)!,
            };
            yield return [Path.GetRelativePath(ExamplesDirectory(), path), type];
        }
    }

    private static Type VerdictType(string path)
    {
        var json = JsonNode.Parse(File.ReadAllText(path))!;
        if (json["decision"]!.GetValue<string>() != "transform") return typeof(Draft.INonTransformVerdict);
        return json["transform"]!.AsObject().Single().Key switch
        {
            "input" => typeof(Draft.TransformVerdictInputHookTransform),
            "messages" => typeof(Draft.TransformVerdictPreModelHookTransform),
            "response" => typeof(Draft.TransformVerdictPostModelHookTransform),
            "args" => typeof(Draft.TransformVerdictPreToolHookTransform),
            "value" => typeof(Draft.TransformVerdictPostToolHookTransform),
            "output" => typeof(Draft.TransformVerdictOutputHookTransform),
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

        timeouts.InterceptorMs = 5000;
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
        const long integer = long.MaxValue;
        const string wire = "9223372036854775807";
        var options = new JsonSerializerOptions();
        var value = JsonSerializer.Deserialize<Optional<long>>(wire, options);
        Assert.Equal(integer, value.Value);
        Assert.Equal(wire, JsonSerializer.Serialize(value, options));
        var nullable = JsonSerializer.Deserialize<Optional<long?>>(wire, options);
        Assert.Equal(integer, nullable.Value);
        Assert.Equal(wire, JsonSerializer.Serialize(nullable, options));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Optional<long?>>("0.5", options));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Optional<long?>>("9223372036854775808", options));
    }

    [Fact]
    public void BufferedSurfacePreservesOmissionAndEnforcesItsLiteralDiscriminator()
    {
        Assert.Equal("{}", JsonSerializer.Serialize<Draft.ISurface>(new Draft.BufferedSurface()));
        Assert.Equal("""{"buffered_output":false,"exposure_bound":"one token"}""",
            JsonSerializer.Serialize<Draft.ISurface>(new Draft.UnbufferedSurface { ExposureBound = "one token" }));
        Assert.Equal("""{"buffered_output":true}""",
            JsonSerializer.Serialize<Draft.ISurface>(new Draft.BufferedSurface { BufferedOutput = true }));
        Assert.Throws<JsonException>(() => _ = new Draft.BufferedSurface { BufferedOutput = false });
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.BufferedSurface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.ISurface>("""{"buffered_output":"true"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.ISurface>(
            """{"buffered_output":"false","exposure_bound":"one token"}"""));
    }

    [Fact]
    public void HookResponsesExposeTheirTypedTransformAndRejectUnsupportedDecisions()
    {
        var response = JsonSerializer.Deserialize<Draft.InputHookResponse>(
            """{"verdict":{"decision":"transform","transform":{"input":{"role":"user","content":["redacted"]}}}}""")!;
        var transform = Assert.IsType<Draft.TransformVerdictInputHookTransform>(response.Verdict);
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
    [InlineData(typeof(Draft.IApprovalResolver), nameof(Draft.IApprovalResolver.ResolveAsync), typeof(Draft.ApprovalRequest), typeof(Draft.IApprovalResolution))]
    public void HookMethodsExposeTypedRequestsAndResponses(Type contract, string name, Type request, Type response)
    {
        var method = contract.GetMethod(name);
        Assert.NotNull(method);
        if (contract != typeof(Draft.IApprovalResolver))
            Assert.True(contract.IsAssignableFrom(typeof(Draft.IInterceptor)));
        Assert.Equal(typeof(Task<>).MakeGenericType(response), method.ReturnType);
        var parameters = method.GetParameters();
        Assert.Equal(2, parameters.Length);
        Assert.Equal(request, parameters[0].ParameterType);
        Assert.Equal(typeof(CancellationToken), parameters[1].ParameterType);
        Assert.True(parameters[1].HasDefaultValue);
    }

    [Fact]
    public void IntegersAndOpenMetadataAreLossless()
    {
        var json = JsonNode.Parse(File.ReadAllText(Path.Combine(ExamplesDirectory(), "AgentContext/pre-tool-call.json")))!;
        const string bigInteger = "1844674407370955161600001";
        json["trace"] = new JsonObject { ["extra"] = new JsonObject { ["nested"] = JsonNode.Parse(bigInteger) } };
        json["tool_call"]!["args"] = new JsonObject { ["n"] = JsonNode.Parse(bigInteger), ["empty"] = null };
        var context = Assert.IsType<Draft.PreToolCallContext>(
            JsonSerializer.Deserialize<Draft.IAgentContext>(json.ToJsonString()));
        Assert.NotNull(context.Trace);
        Assert.Equal(bigInteger, context.Trace.AdditionalProperties["extra"].GetProperty("nested").GetRawText());
        Assert.IsType<JsonObject>(context.ToolCall.Args);
        Assert.Equal(bigInteger, context.ToolCall.Args["n"]!.ToJsonString());
        Assert.True(context.ToolCall.Args.ContainsKey("empty"));
        Assert.Null(context.ToolCall.Args["empty"]);
        Assert.True(JsonNode.DeepEquals(json, JsonNode.Parse(JsonSerializer.Serialize<Draft.IAgentContext>(context))));
        var maxUsage = JsonSerializer.Deserialize<Draft.Usage>("""{"prompt_tokens":9223372036854775807}""")!;
        Assert.Equal(long.MaxValue, maxUsage.PromptTokens);
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.Usage>("""{"prompt_tokens":0.5}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.Usage>("""{"prompt_tokens":9223372036854775808}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.PreToolHookTransform>("""{"args":[1,2]}"""));
        Assert.Null(typeof(Draft.IAgentContext).Assembly.GetType("AgentHooks.Contracts.Draft.JsonObject"));
    }

    [Fact]
    public void UnionSelectionHonorsOptionalSurfaceDiscriminatorAndLiteralWireValues()
    {
        Assert.IsType<Draft.BufferedSurface>(JsonSerializer.Deserialize<Draft.ISurface>("{}"));
        Assert.IsType<Draft.UnbufferedSurface>(JsonSerializer.Deserialize<Draft.ISurface>(
            """{"buffered_output":false,"exposure_bound":"one token"}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<Draft.ISurface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.ISurface>("""{"buffered_output":"false"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.HostDeclaration>(
            """{"spec":"agent-hooks/0.1","bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<Draft.HostDeclaration>(
            $$"""{"spec":"{{TestBundle.AlternateSpecVersion}}","bindings":[]}"""));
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
    public void InterceptionPointMetadataMatchesWireContracts(
        Draft.InterceptionPoint point,
        string wireName,
        string requestSchema,
        string responseSchema,
        Type requestType,
        Type responseType,
        string? transformMember,
        string[]? transformPath)
    {
        var metadata = Draft.InterceptionPointMetadata.Get(point);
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

        Assert.True(Draft.InterceptionPointMetadata.TryGet(point, out var byPoint));
        Assert.Same(metadata, byPoint);
        Assert.True(Draft.InterceptionPointMetadata.TryGetByWireName(wireName, out var byWire));
        Assert.Same(metadata, byWire);
        Assert.True(Draft.InterceptionPointMetadata.TryParse(wireName, out var parsed));
        Assert.Equal(point, parsed);
    }

    [Fact]
    public void InterceptionPointMetadataCoversAllEnumValuesAndRejectsInvalidLookups()
    {
        var expected = Enum.GetValues<Draft.InterceptionPoint>();
        Assert.Equal(expected.Length, Draft.InterceptionPointMetadata.All.Length);
        Assert.Equal(expected, Draft.InterceptionPointMetadata.All.Select(m => m.Point));

        var invalid = (Draft.InterceptionPoint)99;
        Assert.Throws<ArgumentOutOfRangeException>(() => Draft.InterceptionPointMetadata.Get(invalid));
        Assert.False(Draft.InterceptionPointMetadata.TryGet(invalid, out var missingByPoint));
        Assert.Null(missingByPoint);

        foreach (var wire in new[] { null, "", "Input", "unknown_point" })
        {
            Assert.False(Draft.InterceptionPointMetadata.TryGetByWireName(wire, out var missingByWire));
            Assert.Null(missingByWire);
            Assert.False(Draft.InterceptionPointMetadata.TryParse(wire, out _));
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

    [Fact]
    public void CompiledEditionAgreesAcrossContractsAndEmbeddedSchemas()
    {
        var expectedSpec = $"agent-hooks/{TestBundle.Name}";
        var expectedUriPrefix = TestBundle.Name == "draft"
            ? "https://responsibleai.github.io/agent-hooks/schema/draft/"
            : $"https://responsibleai.github.io/agent-hooks/schema/v{TestBundle.Name}/";

        Assert.Equal(expectedSpec, HookEmitter.SpecVersion);

        var epoch = DateTimeOffset.UnixEpoch;
        var tool = new Draft.ToolCall { Id = "t", Name = "n", Args = new JsonObject() };
        var model = new Draft.Model { Id = "m" };
        var contractSpecs = new[]
        {
            new Draft.HostDeclaration { Bindings = [] }.Spec,
            new Draft.AgentStartupRequest { Timestamp = epoch, AgentInit = new Draft.AgentInit { ToolsRegistered = [] } }.Spec,
            new Draft.InputRequest { Timestamp = epoch, Input = new Draft.Input { Role = Draft.InputRole.User, Content = default } }.Spec,
            new Draft.PreModelCallRequest { Timestamp = epoch, Model = model, Messages = [] }.Spec,
            new Draft.PostModelCallRequest { Timestamp = epoch, Model = model, Response = new Draft.Response { Content = default, ToolCalls = [], FinishReason = "stop" } }.Spec,
            new Draft.PreToolCallRequest { Timestamp = epoch, ToolCall = tool }.Spec,
            new Draft.PostToolCallRequest { Timestamp = epoch, ToolCall = tool, ToolResult = new Draft.ToolResult { Value = default, IsError = false } }.Spec,
            new Draft.OutputRequest { Timestamp = epoch, Output = new Draft.Output { Content = default } }.Spec,
            new Draft.AgentShutdownRequest { Timestamp = epoch, Summary = new Draft.Summary { Reason = Draft.SummaryReason.Completed } }.Spec,
        };
        Assert.All(contractSpecs, spec => Assert.Equal(expectedSpec, spec));

        const string prefix = "AgentHooks.Schemas.";
        var resources = typeof(HookEmitter).Assembly.GetManifestResourceNames()
            .Where(n => n.StartsWith(prefix, StringComparison.Ordinal) && n.EndsWith(".json", StringComparison.Ordinal))
            .OrderBy(n => n, StringComparer.Ordinal)
            .ToArray();
        Assert.NotEmpty(resources);

        var rootSpecCount = 0;
        var nestedAgentContextSpecCount = 0;
        foreach (var resource in resources)
        {
            var schemaName = resource[prefix.Length..^".json".Length];
            using var stream = typeof(HookEmitter).Assembly.GetManifestResourceStream(resource)!;
            using var doc = JsonDocument.Parse(stream);
            var root = doc.RootElement;
            Assert.Equal($"{expectedUriPrefix}{schemaName}.json", root.GetProperty("$id").GetString());

            var specMembers = new List<(string Path, string? Const)>();
            CollectSpecMembers(root, "$", specMembers);
            foreach (var (path, constVal) in specMembers)
            {
                Assert.Equal(expectedSpec, constVal);
                if (path == "$.properties.spec") rootSpecCount++;
                else if (schemaName == "AgentContext" && path.StartsWith("$.$defs.", StringComparison.Ordinal)) nestedAgentContextSpecCount++;
            }
        }

        Assert.Equal(9, rootSpecCount);
        Assert.Equal(8, nestedAgentContextSpecCount);

        static void CollectSpecMembers(JsonElement node, string path, List<(string Path, string? Const)> results)
        {
            if (node.ValueKind == JsonValueKind.Object)
            {
                foreach (var prop in node.EnumerateObject())
                {
                    if (prop.Name == "properties" && prop.Value.ValueKind == JsonValueKind.Object &&
                        prop.Value.TryGetProperty("spec", out var specSchema) && specSchema.ValueKind == JsonValueKind.Object)
                    {
                        var constVal = specSchema.TryGetProperty("const", out var c) && c.ValueKind == JsonValueKind.String ? c.GetString() : null;
                        results.Add(($"{path}.properties.spec", constVal));
                    }
                    CollectSpecMembers(prop.Value, $"{path}.{prop.Name}", results);
                }
            }
            else if (node.ValueKind == JsonValueKind.Array)
            {
                var i = 0;
                foreach (var item in node.EnumerateArray())
                    CollectSpecMembers(item, $"{path}[{i++}]", results);
            }
        }
    }
}
