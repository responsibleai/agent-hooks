// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json.Nodes;
using Xunit;

namespace ResponsibleAI.AgentHooks;

public sealed class DeclarationTests
{
    private static readonly string ImplicitSurfaceDocument = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "bindings": [{ "id": "model-guard", "kind": "example.model_policy", "at": ["post_model_call"] }]
        }
        """;
    private static readonly string Document = File.ReadAllText(HookEmitterTests.Example("HostDeclaration/document-policy.json"));

    private static HostSurface IncrementalHostSurface { get; } = new(new HashSet<SurfaceCapability>
    {
        SurfaceCapability.HostDeclaration, SurfaceCapability.ModelCalls, SurfaceCapability.Streaming, SurfaceCapability.IncrementalOutput,
    });

    private static HostRegistry Registry(List<JsonNode?>? configs = null) => new HostRegistry()
        .AddKind("example.document_policy", binding =>
        {
            configs?.Add(binding.Config);
            return new Deny();
        })
        .AddApprovalResolver("operator", new Approve());

    [Fact]
    public async Task JsonAndTypedDeclarationsBuildEquivalentEmitters()
    {
        var configs = new List<JsonNode?>();
        var fromJson = HookEmitter.FromDeclaration(Document, Registry(configs));
        var fromType = HookEmitter.FromDeclaration(HookSerializer.Deserialize<HostDeclaration>(JsonNode.Parse(Document)), Registry());

        Assert.Equal("public", (string?)configs.Single()!["permitted_collection"]);
        foreach (var emitter in new[] { fromJson, fromType })
        {
            var result = await emitter.EmitAsync(HookEmitterTests.PreToolCall());
            Assert.True(result.Proceeds);
            Assert.Equal(ResolvedBy.Approval, result.Record.ResolvedBy);
            Assert.Null(result.Record.IdentityProvider);
            Assert.Equal(OnApproval.Resume, result.Record.Composition.OnApproval);
        }
    }

    [Theory]
    [InlineData("At most one chunk.", 1)]
    [InlineData("\U0001F642", 512)]
    public async Task OmittedSurfaceInheritsTheHostsStreamingPosture(string boundPart, int count)
    {
        var bound = string.Concat(Enumerable.Repeat(boundPart, count));
        var factoryCalls = 0;
        var registry = new HostRegistry(IncrementalHostSurface with { ExposureBound = bound })
            .AddHookKind("example.model_policy", _ => { factoryCalls++; return new DenyPostModelHook(); });

        var resolved = HookEmitter.ValidateDeclaration(ImplicitSurfaceDocument, registry);

        Assert.Equal(0, factoryCalls);
        var surface = Assert.IsType<UnbufferedSurface>(resolved.Surface);
        Assert.Equal(bound, surface.ExposureBound);
        Assert.Contains(SurfaceCapability.IncrementalOutput, surface.Capabilities!);

        var emitter = HookEmitter.FromDeclaration(ImplicitSurfaceDocument, registry);

        Assert.Equal(1, factoryCalls);
        Assert.Equal(bound, Assert.IsType<UnbufferedSurface>(emitter.GetDeclaration()!.Surface).ExposureBound);
        var request = JsonNode.Parse(File.ReadAllText(HookEmitterTests.Example("AgentContext/post-model-call.json")))!.AsObject();
        var result = await emitter.EmitAsync(request);
        Assert.False(result.Proceeds);
        Assert.Equal("policy_blocked", result.Verdict.Reason);
    }

    [Theory]
    [InlineData(null, false)]
    [InlineData(0, false)]
    [InlineData(513, false)]
    [InlineData(1, true)]
    public void OmittedSurfaceRefusesAnInvalidHostExposureBoundBeforeRunningBindings(int? characters, bool invalidUnicode)
    {
        var bound = invalidUnicode ? "\uD800" :
            characters is { } count ? string.Concat(Enumerable.Repeat("\U0001F642", count)) : null;
        var callbacks = 0;
        var registry = new HostRegistry(IncrementalHostSurface with { ExposureBound = bound })
            .AddHookKind("example.model_policy", _ => { callbacks++; return new DenyPostModelHook(); }, _ => callbacks++);

        var validationError = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(ImplicitSurfaceDocument, registry));
        Assert.Equal("declaration_error:surface_unsupported", validationError.Code);
        Assert.Equal("/surface/exposure_bound", Assert.Single(validationError.Findings).Pointer);

        var startupError = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(ImplicitSurfaceDocument, registry));
        Assert.Equal(validationError.Code, startupError.Code);
        Assert.Equal("/surface/exposure_bound", Assert.Single(startupError.Findings).Pointer);
        Assert.Equal(0, callbacks);
    }

    [Fact]
    public void OmittedUnbufferedSurfaceStillRequiresStreamingSupport()
    {
        var registry = new HostRegistry(HostSurface.Default with { ExposureBound = "One chunk." });
        var json = $$"""{"spec":"{{HookEmitter.SpecVersion}}","bindings":[]}""";

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(json, registry));

        Assert.Equal("declaration_error:surface_unsupported", error.Code);
        Assert.Equal("/surface/buffered_output", Assert.Single(error.Findings).Pointer);
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void BufferedDefaultIsPreservedForStreamingSupportAloneOrAnExplicitSurface(bool explicitSurface)
    {
        var host = IncrementalHostSurface with
        {
            Capabilities = IncrementalHostSurface.Capabilities.Where(c => c != SurfaceCapability.IncrementalOutput).ToHashSet(),
            ExposureBound = explicitSurface ? "One chunk." : null,
        };
        var registry = new HostRegistry(host).AddHookKind("example.model_policy", _ => new DenyPostModelHook());
        var document = JsonNode.Parse(ImplicitSurfaceDocument)!.AsObject();
        if (explicitSurface)
            document["surface"] = new JsonObject();

        var resolved = HookEmitter.ValidateDeclaration(document.ToJsonString(), registry);

        Assert.True(Assert.IsType<BufferedSurface>(resolved.Surface).BufferedOutput);
    }

    [Theory]
    [InlineData("spec", "\"agent-hooks/0.1\"", "declaration_error:spec_unsupported", "/spec")]
    [InlineData("bindings", "{}", "declaration_error:invalid_field", "/bindings")]
    public void MalformedDeclarationsAreRefusedWithPointers(string member, string value, string code, string pointer)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        document[member] = JsonNode.Parse(value);

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));

        Assert.Equal(code, error.Code);
        Assert.Contains(error.Findings, f => f.Pointer == pointer);
    }

    [Theory]
    [InlineData(true, true)]
    [InlineData(null, true)]
    [InlineData(false, false)]
    public void ExposureBoundIsRefusedUnlessOutputIsUnbuffered(bool? buffered, bool refused)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        var surface = document["surface"]!.AsObject();
        surface.Remove("buffered_output");
        if (buffered is { } value) surface["buffered_output"] = value;
        surface["exposure_bound"] = "one chunk";
        surface["future_member"] = true;

        var error = Record.Exception(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));

        // An unbuffered surface passes step 4; this host has no streaming capability, so step 6 refuses it instead.
        var expected = refused ? "declaration_error:invalid_field" : "declaration_error:surface_unsupported";
        Assert.Equal(expected, Assert.IsType<DeclarationException>(error).Code);
    }

    [Theory]
    [InlineData("/configuration/composition/profile")]
    [InlineData("/configuration/composition/on_approval")]
    [InlineData("/configuration/posture/tool_seam_host_error")]
    [InlineData("/surface/capabilities/3")]
    [InlineData("/bindings/0/at/0")]
    public void RefusalsOfUnknownValuesStayBoundedAndDoNotEchoThem(string pointer)
    {
        var value = new string('x', 4096);
        var document = JsonNode.Parse(Document)!.AsObject();
        switch (pointer)
        {
            case "/surface/capabilities/3": document["surface"]!["capabilities"]!.AsArray().Add(value); break;
            case "/bindings/0/at/0": document["bindings"]![0]!["at"] = new JsonArray(value); break;
            case "/configuration/posture/tool_seam_host_error": document["configuration"]!["posture"] = new JsonObject { ["tool_seam_host_error"] = value }; break;
            default: document["configuration"]!["composition"]![pointer.Split('/')[^1]] = value; break;
        }

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));

        var finding = Assert.Single(error.Findings, f => f.Pointer == pointer);
        Assert.True(finding.Detail.Length <= 512);
        Assert.DoesNotContain("xxxx", finding.Detail, StringComparison.Ordinal);
    }

    [Fact]
    public void UnknownSupportListValuesAreRefusedAsSurfaceUnsupported()
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        var support = document["surface"]!["profiles"]!["sequential/first_deny"]!.AsObject();
        support["on_approval"] = new JsonArray("resume", "a_future_value");

        // §7.7.6 step 6: the surface names a value the host's code cannot honour and §4.5 gives it no fallback.
        var error = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(document.ToJsonString(), Registry()));
        Assert.Equal("declaration_error:surface_unsupported", error.Code);
        var finding = Assert.Single(error.Findings);
        Assert.Equal("/surface/profiles/sequential~1first_deny/on_approval/1", finding.Pointer);
        Assert.DoesNotContain("a_future_value", finding.Detail);
    }

    [Fact]
    public void AnUnknownProfileDoesNotSkipProfileIndependentConsistencyChecks()
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        document["configuration"]!["composition"]!["profile"] = "a_future/profile";
        var bindings = document["bindings"]!.AsArray();
        bindings.Add(bindings[0]!.DeepClone());

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));

        Assert.Equal("declaration_error:inconsistent", error.Code);
        Assert.Contains(error.Findings, f => f.Pointer == "/bindings/1/id");
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void CapabilityConsistencyFindingsDistinguishInheritedCapabilities(bool explicitCapabilities)
    {
        var document = JsonNode.Parse($$"""
            {
              "spec": "{{HookEmitter.SpecVersion}}",
              "surface": {
                "interception_points": ["agent_startup", "input", "output", "agent_shutdown"]
              },
              "bindings": [{ "id": "policy", "kind": "example.document_policy", "at": ["input"] }]
            }
            """)!.AsObject();
        if (explicitCapabilities)
            document["surface"]!["capabilities"] = new JsonArray("host_declaration", "model_calls", "tool_calls");
        var json = document.ToJsonString();
        var configs = new List<JsonNode?>();
        var registry = Registry(configs);

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(json, registry));
        Assert.Equal("declaration_error:inconsistent", error.Code);
        Assert.Collection(error.Findings,
            finding => AssertFinding(finding, "model_calls"),
            finding => AssertFinding(finding, "tool_calls"));

        var startupError = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(json, registry));
        Assert.Equal(error.Code, startupError.Code);
        Assert.Equal(error.Findings, startupError.Findings);
        Assert.Empty(configs);

        void AssertFinding(DeclarationFinding finding, string capability)
        {
            Assert.Equal("/surface/capabilities", finding.Pointer);
            Assert.Contains($"{capability} is listed iff", finding.Detail);
            if (explicitCapabilities)
                Assert.DoesNotContain("the document omits surface.capabilities", finding.Detail);
            else
                Assert.Contains("the document omits surface.capabilities and inherits the host's capabilities", finding.Detail);
        }
    }

    [Fact]
    public void InheritedIncrementalOutputFindingIdentifiesOmittedCapabilities()
    {
        var json = $$"""
            {
              "spec": "{{HookEmitter.SpecVersion}}",
              "surface": {},
              "bindings": []
            }
            """;
        var registry = new HostRegistry(IncrementalHostSurface with { ExposureBound = "At most one chunk." });

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(json, registry));
        Assert.Equal("declaration_error:inconsistent", error.Code);
        var finding = Assert.Single(error.Findings);
        Assert.Equal("/surface/capabilities", finding.Pointer);
        Assert.Contains("incremental_output requires buffered_output: false", finding.Detail);
        Assert.Contains("the document omits surface.capabilities and inherits the host's capabilities", finding.Detail);
    }

    [Fact]
    public void UnknownMembersAreIgnoredAndLeaveNoTraceInTheResolvedForm()
    {
        var baseline = JsonNode.Parse(Document)!.AsObject();
        baseline["host"] = new JsonObject { ["name"] = "example-host" };
        var document = baseline.DeepClone().AsObject();
        document["surprise"] = true;
        document["configuration"]!.AsObject()["surprise"] = new JsonObject { ["nested"] = 1 };
        document["bindings"]![0]!.AsObject()["surprise"] = "x";
        document["host"]!.AsObject()["future"] = "x";
        var profiles = document["surface"]!["profiles"]!.AsObject();
        profiles["sequential/first_deny"]!.AsObject()["future_knob"] = new JsonArray("x");
        profiles["a_future/profile"] = new JsonObject { ["future_knob"] = new JsonArray("x") };

        var plain = HookEmitter.FromDeclaration(baseline.ToJsonString(), Registry());
        var extended = HookEmitter.FromDeclaration(document.ToJsonString(), Registry());

        Assert.Equal(JsonCanonicalizer.Canonicalize(plain.ResolvedDeclaration!), JsonCanonicalizer.Canonicalize(extended.ResolvedDeclaration!));

        // Binding config is opaque to the loader (§7.7.5), so its members are retained, not projected.
        document["bindings"]![0]!["config"]!.AsObject()["future"] = "kept";
        var configured = HookEmitter.FromDeclaration(document.ToJsonString(), Registry()).ResolvedDeclaration!;
        Assert.Equal("kept", (string?)configured["bindings"]![0]!["config"]!["future"]);
    }

    [Theory]
    [InlineData("/configuration/failure/on_error", "/configuration/failure/on_error", "deny")]
    [InlineData("/bindings/0/on_error", "/bindings/0/on_error", "deny")]
    [InlineData("/configuration/mode", "/configuration/mode", "enforce")]
    public void UnknownControlValuesTakeTheFailSafeValue(string member, string resolvedAt, string expected)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        var segments = member.Trim('/').Split('/');
        JsonNode parent = document;
        foreach (var segment in segments[..^1])
        {
            var next = int.TryParse(segment, out var index) ? parent[index] : parent[segment];
            if (next is null) { next = new JsonObject(); parent[segment] = next; }
            parent = next;
        }
        parent[segments[^1]] = "a_future_value";

        var resolved = HookEmitter.FromDeclaration(document.ToJsonString(), Registry()).ResolvedDeclaration!;

        JsonNode? node = resolved;
        foreach (var segment in resolvedAt.Trim('/').Split('/'))
            node = int.TryParse(segment, out var index) ? node![index] : node![segment];
        Assert.Equal(expected, (string?)node);
    }

    [Theory]
    [InlineData("/surface/capabilities", "a_future_capability")]
    [InlineData("/configuration/composition/profile", "a_future/profile")]
    public void UnknownValuesTheHostCannotHonourAreRefusedAtStepSeven(string member, string value)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        var segments = member.Trim('/').Split('/');
        JsonNode parent = document;
        foreach (var segment in segments[..^1]) parent = parent[segment] ??= new JsonObject();
        if (segments[^1] == "capabilities") ((JsonArray)parent["capabilities"]!).Add(value);
        else parent[segments[^1]] = value;

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));

        Assert.Equal("declaration_error:surface_unsupported", error.Code);
        Assert.Contains(error.Findings, f => f.Pointer.StartsWith(member, StringComparison.Ordinal));
    }

    [Fact]
    public void UnregisteredReferencesAreRefusedInStageOrder()
    {
        var unresolved = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(Document, new HostRegistry()));
        Assert.Equal("declaration_error:reference_unresolved", unresolved.Code);

        var unknownKind = Assert.Throws<DeclarationException>(
            () => HookEmitter.FromDeclaration(Document, new HostRegistry().AddApprovalResolver("operator", new Approve())));
        Assert.Equal("declaration_error:kind_unknown", unknownKind.Code);
        Assert.Equal("/bindings/0/kind", Assert.Single(unknownKind.Findings).Pointer);
    }

    [Theory]
    [InlineData(true, false, "/configuration/composition/on_approval")]
    [InlineData(false, true, "/configuration/composition/on_approval")]
    [InlineData(true, true, null)]
    public void OmittedKnobsAndSupportListsTakeTheirDefaults(bool omitKnob, bool omitSupport, string? refusedAt)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        if (omitKnob) document["configuration"]!["composition"]!.AsObject().Remove("on_approval");
        if (omitSupport) document["surface"]!["profiles"]!["sequential/first_deny"]!.AsObject().Remove("on_approval");

        if (refusedAt is null)
        {
            Assert.NotNull(HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));
            return;
        }
        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(document.ToJsonString(), Registry()));
        Assert.Contains(error.Findings, f => f.Pointer == refusedAt);
    }

    [Theory]
    [InlineData("bom")]
    [InlineData("invalid_utf8")]
    [InlineData("oversize")]
    [InlineData("directory")]
    [InlineData("missing")]
    public void UnreadableDeclarationFilesAreRefused(string kind)
    {
        var directory = Directory.CreateTempSubdirectory("agent-hooks-declaration-");
        try
        {
            var path = Path.Combine(directory.FullName, "declaration.json");
            var bytes = System.Text.Encoding.UTF8.GetBytes(Document);
            switch (kind)
            {
                case "bom": File.WriteAllBytes(path, [0xEF, 0xBB, 0xBF, .. bytes]); break;
                case "invalid_utf8": File.WriteAllBytes(path, [.. bytes[..^1], 0xFF, bytes[^1]]); break;
                case "oversize": File.WriteAllBytes(path, [.. bytes, .. Enumerable.Repeat((byte)' ', 1 << 20)]); break;
                case "directory": Directory.CreateDirectory(path); break;
            }

            var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclarationFile(path, Registry()));

            Assert.Equal("declaration_error:unreadable", error.Code);
        }
        finally
        {
            directory.Delete(recursive: true);
        }
    }

    [Fact]
    public void ReadableDeclarationFilesBuild()
    {
        var path = Path.GetTempFileName();
        try
        {
            File.WriteAllText(path, Document, new System.Text.UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
            Assert.NotNull(HookEmitter.FromDeclarationFile(path, Registry()));
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Theory]
    [InlineData("""{"spec":"{SPEC}","configuration":{"timeouts":{"interceptor_ms":5000.0}},"bindings":[]}""", "/configuration/timeouts/interceptor_ms")]
    [InlineData("""{"spec":"{SPEC}","configuration":{"timeouts":{"approval_resolver_ms":5e3}},"bindings":[]}""", "/configuration/timeouts/approval_resolver_ms")]
    [InlineData("""{"spec":"{SPEC}","configuration":{"records":{"max_buffered":1e2}},"bindings":[]}""", "/configuration/records/max_buffered")]
    [InlineData("""{"spec":"{SPEC}","bindings":[{"id":"a","kind":"example.document_policy","timeout_ms":5000.0}]}""", "/bindings/0/timeout_ms")]
    [InlineData("""{"spec":"{SPEC}","bindings":[{"id":"a","kind":"example.document_policy","timeout_ms":5e3}]}""", "/bindings/0/timeout_ms")]
    public void NonIntegerNumberTokensAreRefusedAsInvalidField(string jsonTemplate, string pointer)
    {
        var json = jsonTemplate.Replace("{SPEC}", HookEmitter.SpecVersion, StringComparison.Ordinal);
        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(json, Registry()));

        Assert.Equal("declaration_error:invalid_field", error.Code);
        Assert.Contains(error.Findings, f => f.Pointer == pointer);
    }

    [Fact]
    public void WrongSpecEditionIsRefusedBeforeFactoryInstantiation()
    {
        var calls = 0;
        var registry = new HostRegistry().AddKind("example.document_policy", _ => { calls++; return new Deny(); });

        foreach (var wrongSpec in new[] { "agent-hooks/0.1", TestBundle.AlternateSpecVersion })
        {
            var json = $$"""{"spec":"{{wrongSpec}}","bindings":[{"id":"a","kind":"example.document_policy"}]}""";
            var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(json, registry));

            Assert.Equal("declaration_error:spec_unsupported", error.Code);
            var finding = Assert.Single(error.Findings);
            Assert.Equal("/spec", finding.Pointer);
            Assert.Contains(HookEmitter.SpecVersion, finding.Detail, StringComparison.Ordinal);
        }

        Assert.Equal(0, calls);
    }

    [Theory]
    [InlineData(true, "/configuration/failure/on_error")]
    [InlineData(false, "/bindings/0/on_error")]
    public void OnErrorContinueRequiresAControlFailureNotifier(bool inherited, string pointer)
    {
        var document = JsonNode.Parse(Document)!.AsObject();
        var binding = document["bindings"]![0]!.AsObject();
        if (inherited)
        {
            document["configuration"]!["failure"]!["on_error"] = "continue";
            binding.Remove("on_error");
        }
        else
        {
            binding["on_error"] = "continue";
        }
        var json = document.ToJsonString();

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(json, Registry()));
        Assert.Equal("declaration_error:surface_unsupported", error.Code);
        Assert.Contains(error.Findings, f => f.Pointer == pointer);

        Assert.NotNull(HookEmitter.FromDeclaration(json, Registry().OnControlFailure(_ => { })));
    }

    [Fact]
    public void ResolvedDeclarationPreservesConfigNullAndOptionalMetadata()
    {
        var configs = new List<JsonNode?>();
        var json = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "id": "ops-host",
          "host": { "name": "example-host", "version": "1.2.3" },
          "configuration": {
            "records": { "max_buffered": 250 }
          },
          "surface": {
            "interception_points": ["agent_startup", "input", "output", "agent_shutdown"],
            "capabilities": ["host_declaration", "streaming"],
            "profiles": {
              "sequential/first_deny": { "on_approval": ["stop", "resume"] }
            },
            "buffered_output": false,
            "exposure_bound": "At most one sentence."
          },
          "bindings": [
            { "id": "explicit-null", "kind": "example.document_policy", "config": null },
            { "id": "omitted-config", "kind": "example.document_policy" }
          ]
        }
        """;
        var surface = new HostSurface(new HashSet<SurfaceCapability>
        {
            SurfaceCapability.HostDeclaration, SurfaceCapability.Streaming,
        });
        var registry = new HostRegistry(surface).AddKind("example.document_policy", binding =>
        {
            configs.Add(binding.Config);
            return new Deny();
        });

        var emitter = HookEmitter.FromDeclaration(json, registry);

        Assert.Equal(2, configs.Count);
        Assert.Null(configs[0]);
        Assert.IsType<JsonObject>(configs[1]);
        Assert.Empty(configs[1]!.AsObject());

        var resolved = emitter.ResolvedDeclaration!;
        Assert.Equal("ops-host", (string?)resolved["id"]);
        Assert.Equal("example-host", (string?)resolved["host"]!["name"]);
        Assert.Equal("1.2.3", (string?)resolved["host"]!["version"]);
        Assert.Equal(250, (long)resolved["configuration"]!["records"]!["max_buffered"]!);
        Assert.Equal("At most one sentence.", (string?)resolved["surface"]!["exposure_bound"]);
        Assert.Equal(["resume", "stop"], resolved["surface"]!["profiles"]!["sequential/first_deny"]!["on_approval"]!.AsArray().Select(n => (string?)n));
        Assert.True(resolved["bindings"]![0]!.AsObject().ContainsKey("config"));
        Assert.Null(resolved["bindings"]![0]!["config"]);
        Assert.IsType<JsonObject>(resolved["bindings"]![1]!["config"]);

        var typed = emitter.GetDeclaration()!;
        Assert.Equal("ops-host", typed.Id);
        Assert.Equal("example-host", typed.Host!.Name);
        Assert.Equal(250, typed.Configuration!.Records!.MaxBuffered.Value);
        var unbuffered = Assert.IsType<UnbufferedSurface>(typed.Surface);
        Assert.Equal("At most one sentence.", unbuffered.ExposureBound);

        typed.Configuration.Mode = EnforcementMode.EvaluateOnly;
        Assert.Equal(EnforcementMode.Enforce, emitter.GetDeclaration()!.Configuration!.Mode);
    }

    [Fact]
    public void TypedDeclarationSerializationErrorsAreWrappedAsMalformed()
    {
        var declaration = new HostDeclaration
        {
            Id = "bad-\uD800-id",
            Bindings = [],
        };

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(declaration, Registry()));

        Assert.Equal("declaration_error:malformed", error.Code);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void FailingOrNullBindingFactoryRefusesImmediatelyWithoutInvokingLaterFactories(bool returnNull)
    {
        var calls = 0;
        var json = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "bindings": [
            { "id": "first", "kind": "example.bad" },
            { "id": "second", "kind": "example.bad" }
          ]
        }
        """;
        var registry = new HostRegistry().AddKind("example.bad", _ =>
        {
            calls++;
            return returnNull ? null! : throw new InvalidOperationException("bad");
        });

        var error = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(json, registry));

        Assert.Equal("declaration_error:binding_rejected", error.Code);
        Assert.Equal("/bindings/0", Assert.Single(error.Findings).Pointer);
        Assert.Equal(1, calls);
    }

    [Fact]
    public void AddIdentityProviderRejectsNullProvider()
    {
        var error = Assert.Throws<ArgumentNullException>(() => new HostRegistry().AddIdentityProvider(null!));

        Assert.Equal("provider", error.ParamName);
    }

    [Fact]
    public void ValidateDeclarationResolvesDefaultsAndRunsConfigValidationWithoutInstantiatingFactories()
    {
        var factoryCalls = 0;
        var validatorCalls = 0;
        var registry = new HostRegistry()
            .AddKind(
                "example.document_policy",
                _ => { factoryCalls++; return new Deny(); },
                validateConfig: binding =>
                {
                    validatorCalls++;
                    if ((string?)binding.Config?["permitted_collection"] is not { Length: > 0 })
                        throw new InvalidOperationException("missing permitted_collection");
                })
            .AddApprovalResolver("operator", new TypedApprove());

        var resolved = HookEmitter.ValidateDeclaration(Document, registry);

        Assert.Equal(0, factoryCalls);
        Assert.Equal(1, validatorCalls);
        Assert.Equal(HookEmitter.SpecVersion, resolved.Spec);
        Assert.Equal(EnforcementMode.Enforce, resolved.Configuration!.Mode);
        Assert.Equal(CompositionProfile.SequentialFirstDeny, resolved.Configuration.Composition!.Profile);
        Assert.Equal(OnApproval.Resume, resolved.Configuration.Composition.OnApproval);
        Assert.Equal(5000, resolved.Configuration.Timeouts!.InterceptorMs.Value);
        Assert.Single(resolved.Bindings);
        Assert.Equal(OnError.Deny, resolved.Bindings[0].OnError);

        var bad = JsonNode.Parse(Document)!.AsObject();
        bad["bindings"]![0]!["config"] = new JsonObject();
        var error = Assert.Throws<DeclarationException>(() => HookEmitter.ValidateDeclaration(bad.ToJsonString(), registry));
        Assert.Equal("declaration_error:binding_rejected", error.Code);
        Assert.Equal("/bindings/0", Assert.Single(error.Findings).Pointer);
        Assert.Equal(0, factoryCalls);
    }

    [Fact]
    public async Task TypedHookKindsAsyncFactoriesAndTypedApprovalResolverWorkEndToEnd()
    {
        var json = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "configuration": {
            "approval": { "resolver": "operator" }
          },
          "bindings": [
            { "id": "sync-guard", "kind": "example.typed_sync", "at": ["pre_tool_call"] },
            { "id": "async-guard", "kind": "example.typed_async", "at": ["post_tool_call"] },
            { "id": "async-raw", "kind": "example.raw_async", "at": ["pre_tool_call"] }
          ]
        }
        """;

        var syncFactoryCalls = 0;
        var registry = new HostRegistry()
            .AddHookKind("example.typed_sync", _ => { syncFactoryCalls++; return new EscalatingToolHook(); })
            .AddHookKind("example.typed_async", async (_, ct) =>
            {
                await Task.Yield();
                return new AllowPostToolHook();
            })
            .AddKind("example.raw_async", async (_, ct) =>
            {
                await Task.Yield();
                return new AllowRaw();
            })
            .AddApprovalResolver("operator", new TypedApprove());

        Assert.NotNull(HookEmitter.ValidateDeclaration(json, registry));
        Assert.Throws<InvalidOperationException>(() => HookEmitter.FromDeclaration(json, registry));
        Assert.Equal(0, syncFactoryCalls);

        var emitter = await HookEmitter.FromDeclarationAsync(json, registry);
        Assert.Equal(1, syncFactoryCalls);
        var declaration = emitter.GetDeclaration();
        Assert.NotNull(declaration);
        Assert.NotNull(await HookEmitter.FromDeclarationAsync(declaration, registry));

        var result = await emitter.EmitAsync(HookEmitterTests.PreToolCall());
        Assert.True(result.Proceeds);
        Assert.Equal(ResolvedBy.Approval, result.Record.ResolvedBy);
        Assert.Equal("operator_approved", result.Verdict.Reason);
    }

    [Fact]
    public void TypedHookKindRefusesInvalidHooksAndUnimplementedPoints()
    {
        var omittedAt = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "bindings": [{ "id": "bad", "kind": "example.hook" }]
        }
        """;
        var missingPoint = $$"""
        {
          "spec": "{{HookEmitter.SpecVersion}}",
          "bindings": [{ "id": "bad", "kind": "example.hook", "at": ["pre_tool_call", "input"] }]
        }
        """;

        var emptyRegistry = new HostRegistry().AddHookKind("example.hook", _ => new object());
        var err1 = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(omittedAt, emptyRegistry));
        Assert.Equal("declaration_error:binding_rejected", err1.Code);
        Assert.Equal("/bindings/0", Assert.Single(err1.Findings).Pointer);

        var toolOnlyRegistry = new HostRegistry().AddHookKind("example.hook", _ => new EscalatingToolHook());
        var err2 = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(missingPoint, toolOnlyRegistry));
        Assert.Equal("declaration_error:binding_rejected", err2.Code);
        Assert.Equal("/bindings/0", Assert.Single(err2.Findings).Pointer);

        var err3 = Assert.Throws<DeclarationException>(() => HookEmitter.FromDeclaration(omittedAt, toolOnlyRegistry));
        Assert.Equal("declaration_error:binding_rejected", err3.Code);
        Assert.Equal("/bindings/0", Assert.Single(err3.Findings).Pointer);
    }

    private sealed class DenyPostModelHook : IPostModelCallHook
    {
        public Task<PostModelHookResponse> OnPostModelCallAsync(PostModelCallRequest request, CancellationToken cancellationToken) =>
            Task.FromResult(PostModelHookResponse.Deny("policy_blocked"));
    }

    private sealed class Deny : IHookInterceptor
    {
        public Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken) =>
            Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "deny", ["reason"] = "review", ["approval"] = new JsonObject() },
            });
    }

    private sealed class AllowRaw : IHookInterceptor
    {
        public Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken) =>
            Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "allow" },
            });
    }

    private sealed class EscalatingToolHook : IPreToolCallHook
    {
        public Task<PreToolHookResponse> OnPreToolCallAsync(PreToolCallRequest request, CancellationToken cancellationToken) =>
            Task.FromResult(PreToolHookResponse.Escalate("needs_review"));
    }

    private sealed class AllowPostToolHook : IPostToolCallHook
    {
        public Task<PostToolHookResponse> OnPostToolCallAsync(PostToolCallRequest request, CancellationToken cancellationToken) =>
            Task.FromResult(PostToolHookResponse.Allow());
    }

    private sealed class TypedApprove : IApprovalResolver
    {
        public Task<IApprovalResolution> ResolveAsync(ApprovalRequest request, CancellationToken cancellationToken) =>
            Task.FromResult(request.Approve("operator_approved"));
    }

    private sealed class Approve : IRawApprovalResolver
    {
        public Task<JsonObject> ResolveAsync(JsonObject request, CancellationToken cancellationToken) =>
            Task.FromResult(new JsonObject
            {
                ["outcome"] = "approve",
                ["context_identity"] = request["context_identity"]?.DeepClone(),
                ["verdict"] = new JsonObject { ["decision"] = "allow" },
            });
    }
}
