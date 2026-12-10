// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;

namespace ResponsibleAI.AgentHooks;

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
                "AgentContext" => typeof(IAgentContext),
                "ApprovalResolution" => typeof(IApprovalResolution),
                _ => typeof(IAgentContext).Assembly.GetType($"ResponsibleAI.AgentHooks.{group}", throwOnError: true)!,
            };
            yield return [Path.GetRelativePath(ExamplesDirectory(), path), type];
        }
    }

    private static Type VerdictType(string path)
    {
        var json = JsonNode.Parse(File.ReadAllText(path))!;
        if (json["decision"]!.GetValue<string>() != "transform") return typeof(INonTransformVerdict);
        return json["transform"]!.AsObject().Single().Key switch
        {
            "input" => typeof(InputTransformVerdict),
            "messages" => typeof(PreModelTransformVerdict),
            "response" => typeof(PostModelTransformVerdict),
            "args" => typeof(PreToolTransformVerdict),
            "value" => typeof(PostToolTransformVerdict),
            "output" => typeof(OutputTransformVerdict),
            var key => throw new InvalidOperationException($"Unexpected transform example: {key}"),
        };
    }

    [Theory]
    [InlineData(typeof(InputTransformVerdict), "InputTransformVerdict")]
    [InlineData(typeof(PreModelTransformVerdict), "PreModelTransformVerdict")]
    [InlineData(typeof(PostModelTransformVerdict), "PostModelTransformVerdict")]
    [InlineData(typeof(PreToolTransformVerdict), "PreToolTransformVerdict")]
    [InlineData(typeof(PostToolTransformVerdict), "PostToolTransformVerdict")]
    [InlineData(typeof(OutputTransformVerdict), "OutputTransformVerdict")]
    public void TransformVerdictGeneratedNamesAreStable(Type contract, string expectedName)
    {
        Assert.Equal(expectedName, contract.Name);
    }

    [Theory]
    [MemberData(nameof(Examples))]
    public void SpecExamplesRoundTripWithoutChangingWireShape(string example, Type contract)
    {
        var json = File.ReadAllText(Path.Combine(ExamplesDirectory(), example));
        using var document = JsonDocument.Parse(json);
        var schema = Path.GetFileName(Path.GetDirectoryName(example))!;
        // Standalone verdicts are exercised through point-specific response examples.
        if (schema != "Verdict")
            Assert.True(Schemas.IsValid(document.RootElement, schema), example);
        var value = JsonSerializer.Deserialize(document.RootElement, contract);
        Assert.NotNull(value);
        var actual = JsonSerializer.Serialize(value, contract);
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(json), JsonNode.Parse(actual)), actual);
    }

    [Fact]
    public void OptionalValuesPreserveOmissionNullFalseAndZero()
    {
        var timeouts = JsonSerializer.Deserialize<TimeoutsConfig>("""{"interceptor_ms":null}""")!;
        Assert.True(timeouts.InterceptorMs.IsDefined);
        Assert.Null(timeouts.InterceptorMs.Value);
        Assert.False(timeouts.ApprovalResolverMs.IsDefined);
        Assert.Throws<InvalidOperationException>(() => timeouts.ApprovalResolverMs.Value);
        Assert.Equal("""{"interceptor_ms":null}""", JsonSerializer.Serialize(timeouts));

        timeouts.InterceptorMs = 5000;
        Assert.Equal("""{"interceptor_ms":5000}""", JsonSerializer.Serialize(timeouts));
        Assert.Equal("""{"prompt_tokens":0}""",
            JsonSerializer.Serialize(JsonSerializer.Deserialize<TokenUsage>("""{"prompt_tokens":0}""")));
        var usage = JsonSerializer.Deserialize<TokenUsage>("{}")!;
        Assert.Null(usage.PromptTokens);
        Assert.Equal("{}", JsonSerializer.Serialize(usage));
    }

    [Theory]
    [InlineData("""{"id":"one","kind":"example.kind"}""", false)]
    [InlineData("""{"id":"one","kind":"example.kind","config":null}""", true)]
    [InlineData("""{"id":"one","kind":"example.kind","config":{"enabled":false}}""", true)]
    public void BindingConfigPreservesPresenceAndArbitraryJson(string json, bool defined)
    {
        var binding = JsonSerializer.Deserialize<InterceptorBinding>(json)!;
        Assert.Equal(defined, binding.Config.IsDefined);
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(json), JsonNode.Parse(JsonSerializer.Serialize(binding))));
    }

    [Theory]
    [InlineData("{}", false, null)]
    [InlineData("""{"resolver":null}""", true, null)]
    [InlineData("""{"resolver":"human"}""", true, "human")]
    public void OptionalStringsPreserveOmissionNullAndValue(string json, bool defined, string? value)
    {
        var approval = JsonSerializer.Deserialize<ApprovalConfig>(json)!;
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
        Assert.Equal("{}", JsonSerializer.Serialize<IHostSurface>(new BufferedSurface()));
        Assert.Equal("""{"buffered_output":false,"exposure_bound":"one token"}""",
            JsonSerializer.Serialize<IHostSurface>(new UnbufferedSurface { ExposureBound = "one token" }));
        Assert.Equal("""{"buffered_output":true}""",
            JsonSerializer.Serialize<IHostSurface>(new BufferedSurface { BufferedOutput = true }));
        Assert.Throws<JsonException>(() => _ = new BufferedSurface { BufferedOutput = false });
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<BufferedSurface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<IHostSurface>("""{"buffered_output":"true"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<IHostSurface>(
            """{"buffered_output":"false","exposure_bound":"one token"}"""));
    }

    [Fact]
    public void HookResponsesExposeTheirTypedTransformAndRejectUnsupportedDecisions()
    {
        var response = JsonSerializer.Deserialize<InputHookResponse>(
            """{"verdict":{"decision":"transform","transform":{"input":{"role":"user","content":["redacted"]}}}}""")!;
        var transform = Assert.IsType<InputTransformVerdict>(response.Verdict);
        Assert.Equal(AgentInputRole.User, transform.Transform.Input.Role);
        Assert.Equal("redacted", transform.Transform.Input.Content[0].GetString());
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<AgentStartupHookResponse>(
            """{"verdict":{"decision":"transform","transform":{}}}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<InputHookResponse>(
            """{"verdict":{"decision":"warn"}}"""));
        // A member the decision does not define is an unknown member (§4.5): ignored, never applied.
        Assert.IsType<AllowVerdict>(JsonSerializer.Deserialize<InputHookResponse>(
            """{"verdict":{"decision":"allow","transform":{}}}""")!.Verdict);
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<InputHookResponse>("{}"));
    }

    [Theory]
    [InlineData(typeof(IAgentStartupHook), nameof(IAgentStartupHook.OnAgentStartupAsync), typeof(AgentStartupRequest), typeof(AgentStartupHookResponse))]
    [InlineData(typeof(IInputHook), nameof(IInputHook.OnInputAsync), typeof(AgentInputRequest), typeof(InputHookResponse))]
    [InlineData(typeof(IPreModelCallHook), nameof(IPreModelCallHook.OnPreModelCallAsync), typeof(PreModelCallRequest), typeof(PreModelHookResponse))]
    [InlineData(typeof(IPostModelCallHook), nameof(IPostModelCallHook.OnPostModelCallAsync), typeof(PostModelCallRequest), typeof(PostModelHookResponse))]
    [InlineData(typeof(IPreToolCallHook), nameof(IPreToolCallHook.OnPreToolCallAsync), typeof(PreToolCallRequest), typeof(PreToolHookResponse))]
    [InlineData(typeof(IPostToolCallHook), nameof(IPostToolCallHook.OnPostToolCallAsync), typeof(PostToolCallRequest), typeof(PostToolHookResponse))]
    [InlineData(typeof(IOutputHook), nameof(IOutputHook.OnOutputAsync), typeof(AgentOutputRequest), typeof(OutputHookResponse))]
    [InlineData(typeof(IAgentShutdownHook), nameof(IAgentShutdownHook.OnAgentShutdownAsync), typeof(AgentShutdownRequest), typeof(AgentShutdownHookResponse))]
    [InlineData(typeof(IApprovalResolver), nameof(IApprovalResolver.ResolveAsync), typeof(ApprovalRequest), typeof(IApprovalResolution))]
    public void HookMethodsExposeTypedRequestsAndResponses(Type contract, string name, Type request, Type response)
    {
        var method = contract.GetMethod(name);
        Assert.NotNull(method);
        if (contract != typeof(IApprovalResolver))
            Assert.True(contract.IsAssignableFrom(typeof(IInterceptor)));
        Assert.Equal(typeof(Task<>).MakeGenericType(response), method.ReturnType);
        var parameters = method.GetParameters();
        Assert.Equal(2, parameters.Length);
        Assert.Equal(request, parameters[0].ParameterType);
        Assert.Equal(typeof(CancellationToken), parameters[1].ParameterType);
        Assert.True(parameters[1].HasDefaultValue);
    }

    [Fact]
    public void TypedTransformReplacementPreservesUnknownMembers()
    {
        // §4.5/§5.1.2.4: an interceptor SDK MUST preserve unknown members when it re-serializes a replacement.
        var json = JsonNode.Parse(File.ReadAllText(Path.Combine(ExamplesDirectory(), "AgentContext/input.json")))!;
        json["input"]!["future_member"] = new JsonObject { ["nested"] = new JsonObject { ["flag"] = true }, ["n"] = 3 };
        var request = JsonSerializer.Deserialize<AgentInputRequest>(json.ToJsonString())!;
        request.Input.Content = JsonSerializer.SerializeToElement("rewritten");

        var replacement = JsonNode.Parse(JsonSerializer.Serialize(new InputHookTransform { Input = request.Input }))!;
        Assert.Equal("rewritten", (string?)replacement["input"]!["content"]);
        Assert.True(JsonNode.DeepEquals(json["input"]!["future_member"], replacement["input"]!["future_member"]));
    }

    [Fact]
    public void IntegersAndOpenMetadataAreLossless()
    {
        var json = JsonNode.Parse(File.ReadAllText(Path.Combine(ExamplesDirectory(), "AgentContext/pre-tool-call.json")))!;
        const string bigInteger = "1844674407370955161600001";
        json["trace"] = new JsonObject { ["extra"] = new JsonObject { ["nested"] = JsonNode.Parse(bigInteger) } };
        json["tool_call"]!["args"] = new JsonObject { ["n"] = JsonNode.Parse(bigInteger), ["empty"] = null };
        var context = Assert.IsType<PreToolCallRequest>(
            JsonSerializer.Deserialize<IAgentContext>(json.ToJsonString()));
        Assert.NotNull(context.Trace);
        Assert.Equal(bigInteger, context.Trace.AdditionalProperties["extra"].GetProperty("nested").GetRawText());
        Assert.IsType<JsonObject>(context.ToolCall.Args);
        Assert.Equal(bigInteger, context.ToolCall.Args["n"]!.ToJsonString());
        Assert.True(context.ToolCall.Args.ContainsKey("empty"));
        Assert.Null(context.ToolCall.Args["empty"]);
        Assert.True(JsonNode.DeepEquals(json, JsonNode.Parse(JsonSerializer.Serialize<IAgentContext>(context))));
        var maxUsage = JsonSerializer.Deserialize<TokenUsage>("""{"prompt_tokens":9223372036854775807}""")!;
        Assert.Equal(long.MaxValue, maxUsage.PromptTokens);
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<TokenUsage>("""{"prompt_tokens":0.5}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<TokenUsage>("""{"prompt_tokens":9223372036854775808}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<PreToolHookTransform>("""{"args":[1,2]}"""));
        Assert.Null(typeof(IAgentContext).Assembly.GetType("ResponsibleAI.AgentHooks.JsonObject"));
    }

    [Fact]
    public void UnionSelectionHonorsOptionalSurfaceDiscriminatorAndLiteralWireValues()
    {
        Assert.IsType<BufferedSurface>(JsonSerializer.Deserialize<IHostSurface>("{}"));
        Assert.IsType<UnbufferedSurface>(JsonSerializer.Deserialize<IHostSurface>(
            """{"buffered_output":false,"exposure_bound":"one token"}"""));
        Assert.Throws<JsonException>(() =>
            JsonSerializer.Deserialize<IHostSurface>("""{"buffered_output":false}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<IHostSurface>("""{"buffered_output":"false"}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<HostDeclaration>(
            """{"spec":"agent-hooks/0.1","bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<HostDeclaration>(
            $$"""{"spec":"{{TestBundle.AlternateSpecVersion}}","bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<HostDeclaration>("""{"bindings":[]}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<CompositionConfig>("""{"profile":0}"""));
        Assert.Throws<JsonException>(() => JsonSerializer.Deserialize<CompositionConfig>(
            """{"profile":"SequentialFirstDeny"}"""));
    }

    [Theory]
    [InlineData(InterceptionPoint.AgentStartup, "agent_startup", "AgentStartupRequest", "AgentStartupHookResponse", typeof(AgentStartupRequest), typeof(AgentStartupHookResponse), null, null)]
    [InlineData(InterceptionPoint.Input, "input", "InputRequest", "InputHookResponse", typeof(AgentInputRequest), typeof(InputHookResponse), "input", new[] { "input" })]
    [InlineData(InterceptionPoint.PreModelCall, "pre_model_call", "PreModelCallRequest", "PreModelHookResponse", typeof(PreModelCallRequest), typeof(PreModelHookResponse), "messages", new[] { "messages" })]
    [InlineData(InterceptionPoint.PostModelCall, "post_model_call", "PostModelCallRequest", "PostModelHookResponse", typeof(PostModelCallRequest), typeof(PostModelHookResponse), "response", new[] { "response" })]
    [InlineData(InterceptionPoint.PreToolCall, "pre_tool_call", "PreToolCallRequest", "PreToolHookResponse", typeof(PreToolCallRequest), typeof(PreToolHookResponse), "args", new[] { "tool_call", "args" })]
    [InlineData(InterceptionPoint.PostToolCall, "post_tool_call", "PostToolCallRequest", "PostToolHookResponse", typeof(PostToolCallRequest), typeof(PostToolHookResponse), "value", new[] { "tool_result", "value" })]
    [InlineData(InterceptionPoint.Output, "output", "OutputRequest", "OutputHookResponse", typeof(AgentOutputRequest), typeof(OutputHookResponse), "output", new[] { "output" })]
    [InlineData(InterceptionPoint.AgentShutdown, "agent_shutdown", "AgentShutdownRequest", "AgentShutdownHookResponse", typeof(AgentShutdownRequest), typeof(AgentShutdownHookResponse), null, null)]
    public void InterceptionPointMetadataMatchesWireContracts(
        InterceptionPoint point,
        string wireName,
        string requestSchema,
        string responseSchema,
        Type requestType,
        Type responseType,
        string? transformMember,
        string[]? transformPath)
    {
        var metadata = InterceptionPointMetadata.Get(point);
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

        Assert.True(InterceptionPointMetadata.TryGet(point, out var byPoint));
        Assert.Same(metadata, byPoint);
        Assert.True(InterceptionPointMetadata.TryGetByWireName(wireName, out var byWire));
        Assert.Same(metadata, byWire);
        Assert.True(InterceptionPointMetadata.TryParse(wireName, out var parsed));
        Assert.Equal(point, parsed);
    }

    [Fact]
    public void InterceptionPointMetadataCoversAllEnumValuesAndRejectsInvalidLookups()
    {
        var expected = Enum.GetValues<InterceptionPoint>();
        Assert.Equal(expected.Length, InterceptionPointMetadata.All.Length);
        Assert.Equal(expected, InterceptionPointMetadata.All.Select(m => m.Point));

        var invalid = (InterceptionPoint)99;
        Assert.Throws<ArgumentOutOfRangeException>(() => InterceptionPointMetadata.Get(invalid));
        Assert.False(InterceptionPointMetadata.TryGet(invalid, out var missingByPoint));
        Assert.Null(missingByPoint);

        foreach (var wire in new[] { null, "", "Input", "unknown_point" })
        {
            Assert.False(InterceptionPointMetadata.TryGetByWireName(wire, out var missingByWire));
            Assert.Null(missingByWire);
            Assert.False(InterceptionPointMetadata.TryParse(wire, out _));
        }
    }

    [Fact]
    public void GeneratedEnumExtensionsRoundTripAndRejectInvalidValues()
    {
        Assert.Equal("pre_tool_call", InterceptionPoint.PreToolCall.ToWire());
        Assert.True(InterceptionPointExtensions.TryParseWire("pre_tool_call", out var point));
        Assert.Equal(InterceptionPoint.PreToolCall, point);
        Assert.False(InterceptionPointExtensions.TryParseWire(null, out _));
        Assert.False(InterceptionPointExtensions.TryParseWire("PreToolCall", out _));
        Assert.Throws<ArgumentOutOfRangeException>(() => ((InterceptionPoint)99).ToWire());
        Assert.Throws<JsonException>(() => JsonSerializer.Serialize((InterceptionPoint)99));

        Assert.Equal("sequential/first_deny", CompositionProfile.SequentialFirstDeny.ToWire());
        Assert.True(CompositionProfileExtensions.TryParseWire("sequential/first_deny", out var profile));
        Assert.Equal(CompositionProfile.SequentialFirstDeny, profile);
        Assert.False(CompositionProfileExtensions.TryParseWire("unknown", out _));
        Assert.Throws<ArgumentOutOfRangeException>(() => ((CompositionProfile)99).ToWire());

        foreach (var mode in Enum.GetValues<EnforcementMode>())
        {
            var wire = mode.ToWire();
            Assert.Equal(JsonSerializer.Serialize(mode), JsonSerializer.Serialize(wire));
            Assert.True(EnforcementModeExtensions.TryParseWire(wire, out var parsed));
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
        var tool = new ToolCall { Id = "t", Name = "n", Args = new JsonObject() };
        var model = new ModelInfo { Id = "m" };
        var contractSpecs = new[]
        {
            new HostDeclaration { Bindings = [] }.Spec,
            new AgentStartupRequest { Timestamp = epoch, AgentInit = new AgentInit { ToolsRegistered = [] } }.Spec,
            new AgentInputRequest { Timestamp = epoch, Input = new AgentInput { Role = AgentInputRole.User, Content = default } }.Spec,
            new PreModelCallRequest { Timestamp = epoch, Model = model, Messages = [] }.Spec,
            new PostModelCallRequest { Timestamp = epoch, Model = model, Response = new ModelResponse { Content = default, ToolCalls = [], FinishReason = "stop" } }.Spec,
            new PreToolCallRequest { Timestamp = epoch, ToolCall = tool }.Spec,
            new PostToolCallRequest { Timestamp = epoch, ToolCall = tool, ToolResult = new ToolResult { Value = default, IsError = false } }.Spec,
            new AgentOutputRequest { Timestamp = epoch, Output = new AgentOutput { Content = default } }.Spec,
            new AgentShutdownRequest { Timestamp = epoch, Summary = new AgentShutdownSummary { Reason = SummaryReason.Completed } }.Spec,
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

    [Fact]
    public void AssemblyNameMatchesPackageIdentity()
    {
        Assert.Equal("ResponsibleAI.AgentHooks", typeof(HookEmitter).Assembly.GetName().Name);
    }

    [Fact]
    public void EmptyOpenModelsStayPlainClassesWithExtensionData()
    {
        Assert.False(typeof(IDictionary<string, JsonElement>).IsAssignableFrom(typeof(ApprovalPresence)));
        Assert.False(typeof(IDictionary<string, JsonElement>).IsAssignableFrom(typeof(RunAllSupport)));

        var approval = JsonSerializer.Deserialize<ApprovalPresence>("""{"future_flag":true}""")!;
        Assert.True(approval.AdditionalProperties["future_flag"].GetBoolean());
        Assert.True(JsonNode.DeepEquals(
            JsonNode.Parse("""{"future_flag":true}"""),
            JsonNode.Parse(JsonSerializer.Serialize(approval))));

        var runAll = JsonSerializer.Deserialize<RunAllSupport>("""{"future_knob":["a"]}""")!;
        Assert.Equal("a", runAll.AdditionalProperties["future_knob"][0].GetString());
        Assert.True(JsonNode.DeepEquals(
            JsonNode.Parse("""{"future_knob":["a"]}"""),
            JsonNode.Parse(JsonSerializer.Serialize(runAll))));

        var nestedAtLimit = string.Concat(Enumerable.Repeat("""{"a":""", 256)) + "1" + new string('}', 256);
        var deepApproval = JsonSerializer.Deserialize<ApprovalPresence>(nestedAtLimit, HookSerializer.Options)!;
        var serializedDeep = HookSerializer.Serialize(deepApproval);
        Assert.NotNull(serializedDeep["a"]);

        var nestedOverLimit = string.Concat(Enumerable.Repeat("""{"a":""", 257)) + "1" + new string('}', 257);
        var tooDeepOptions = new JsonSerializerOptions { MaxDepth = 300 };
        var tooDeepApproval = JsonSerializer.Deserialize<ApprovalPresence>(nestedOverLimit, tooDeepOptions)!;
        Assert.Throws<JsonException>(() => HookSerializer.Serialize(tooDeepApproval));
    }

    [Fact]
    public void DescriptiveRecordValueSetsPreserveUnknownWireStrings()
    {
        var json = JsonNode.Parse(File.ReadAllText(Path.Combine(ExamplesDirectory(), "InterceptionRecord/allow.json")))!.AsObject();
        json["resolved_by"] = "policy_override";
        json["verdicts"] = new JsonArray
        {
            new JsonObject
            {
                ["index"] = 0,
                ["decision"] = "allow",
                ["substituted_for"] = "host_error:future_failure",
            },
        };
        Assert.True(Schemas.IsValid(json, "InterceptionRecord"));

        var record = HookSerializer.Deserialize<InterceptionRecord>(json);
        Assert.Equal(new ResolvedBy("policy_override"), record.ResolvedBy);
        Assert.False(record.ResolvedBy!.Value.IsKnown);
        Assert.Equal("policy_override", record.ResolvedBy.Value.ToWire());

        var slot = Assert.Single(record.Verdicts!);
        Assert.Equal(new SubstitutedFor("host_error:future_failure"), slot.SubstitutedFor);
        Assert.False(slot.SubstitutedFor!.Value.IsKnown);
        Assert.Equal("host_error:future_failure", slot.SubstitutedFor.Value.ToWire());

        var roundTripped = HookSerializer.Serialize(record);
        Assert.Equal("policy_override", roundTripped["resolved_by"]?.GetValue<string>());
        Assert.Equal("host_error:future_failure", roundTripped["verdicts"]?[0]?["substituted_for"]?.GetValue<string>());

        record.ResolvedBy = default(ResolvedBy);
        Assert.Throws<JsonException>(() => HookSerializer.Serialize(record));
        record.ResolvedBy = ResolvedBy.Approval;
        slot.SubstitutedFor = default(SubstitutedFor);
        Assert.Throws<JsonException>(() => HookSerializer.Serialize(record));
    }
}
