// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Draft = AgentHooks.Contracts.Draft;

namespace AgentHooks;

/// <summary>
/// Verifies that the runtime assembly, contracts assembly, compiled TypeSpec discriminators, and complete
/// embedded schema set all agree on one specification bundle before any builder, declaration, serializer, or
/// interceptor callback executes.
/// </summary>
internal static partial class BundleIntegrity
{
    private const string SchemaUriPrefix = "https://responsibleai.github.io/agent-hooks/schema/";

    private static readonly string[] AuthoritativeSchemas =
    [
        "AgentContext",
        "AgentShutdownHookResponse",
        "AgentShutdownRequest",
        "AgentStartupHookResponse",
        "AgentStartupRequest",
        "ApprovalRequest",
        "ApprovalResolution",
        "DeclarationErrorCode",
        "HostDeclaration",
        "HostErrorReason",
        "HostWarningReason",
        "InputHookResponse",
        "InputRequest",
        "InterceptionPoint",
        "InterceptionRecord",
        "OutputHookResponse",
        "OutputRequest",
        "PostModelCallRequest",
        "PostModelHookResponse",
        "PostToolCallRequest",
        "PostToolHookResponse",
        "PreModelCallRequest",
        "PreModelHookResponse",
        "PreToolCallRequest",
        "PreToolHookResponse",
    ];

    private static readonly HashSet<string> RootSpecSchemas = new(StringComparer.Ordinal)
    {
        "AgentShutdownRequest",
        "AgentStartupRequest",
        "HostDeclaration",
        "InputRequest",
        "OutputRequest",
        "PostModelCallRequest",
        "PostToolCallRequest",
        "PreModelCallRequest",
        "PreToolCallRequest",
    };

    private static readonly Lazy<string> VerifiedSpecVersion = new(VerifyCore, LazyThreadSafetyMode.ExecutionAndPublication);

    internal static string SpecVersion => VerifiedSpecVersion.Value;

    internal static void EnsureVerified() => _ = VerifiedSpecVersion.Value;

    private static string VerifyCore()
    {
        var runtimeAssembly = typeof(HookEmitter).Assembly;
        var contractsAssembly = typeof(Draft.HostDeclaration).Assembly;

        var runtimeBundle = ReadMetadata(runtimeAssembly, "AgentHooksSpecBundle");
        var contractsBundle = ReadMetadata(contractsAssembly, "AgentHooksSpecBundle");
        if (string.IsNullOrEmpty(runtimeBundle) || !BundlePattern().IsMatch(runtimeBundle))
            throw new InvalidOperationException($"AgentHooks runtime assembly carries invalid AgentHooksSpecBundle metadata '{runtimeBundle ?? "<missing>"}'.");
        if (!string.Equals(runtimeBundle, contractsBundle, StringComparison.Ordinal))
            throw new InvalidOperationException(
                $"Mixed AgentHooks assemblies detected: AgentHooks was compiled for spec bundle '{runtimeBundle}', but AgentHooks.Contracts was compiled for '{contractsBundle ?? "<missing>"}'.");

        var runtimeFingerprint = ReadMetadata(runtimeAssembly, "AgentHooksBundleFingerprint");
        var contractsFingerprint = ReadMetadata(contractsAssembly, "AgentHooksBundleFingerprint");
        if (string.IsNullOrEmpty(runtimeFingerprint) || !string.Equals(runtimeFingerprint, contractsFingerprint, StringComparison.Ordinal))
            throw new InvalidOperationException(
                $"Mixed or stale AgentHooks assemblies detected: AgentHooks fingerprint '{runtimeFingerprint ?? "<missing>"}' does not match AgentHooks.Contracts fingerprint '{contractsFingerprint ?? "<missing>"}'.");

        var expectedSpec = $"agent-hooks/{runtimeBundle}";
        var expectedUriSegment = runtimeBundle == "draft" ? "draft" : $"v{runtimeBundle}";
        var expectedBaseUri = $"{SchemaUriPrefix}{expectedUriSegment}/";

        VerifyContractSpecs(expectedSpec);
        VerifyEmbeddedSchemas(expectedSpec, expectedUriSegment, expectedBaseUri);

        return expectedSpec;
    }

    private static void VerifyContractSpecs(string expectedSpec)
    {
        var epoch = DateTimeOffset.UnixEpoch;
        var emptyTool = new Draft.ToolCall { Id = "id", Name = "tool", Args = new JsonObject() };
        var emptyModel = new Draft.Model { Id = "model" };

        var contractSpecs = new (string Name, string Spec)[]
        {
            (nameof(Draft.HostDeclaration), new Draft.HostDeclaration { Bindings = [] }.Spec),
            (nameof(Draft.AgentStartupRequest), new Draft.AgentStartupRequest { Timestamp = epoch, AgentInit = new Draft.AgentInit { ToolsRegistered = [] } }.Spec),
            (nameof(Draft.InputRequest), new Draft.InputRequest { Timestamp = epoch, Input = new Draft.Input { Role = Draft.InputRole.User, Content = default } }.Spec),
            (nameof(Draft.PreModelCallRequest), new Draft.PreModelCallRequest { Timestamp = epoch, Model = emptyModel, Messages = [] }.Spec),
            (nameof(Draft.PostModelCallRequest), new Draft.PostModelCallRequest { Timestamp = epoch, Model = emptyModel, Response = new Draft.Response { Content = default, ToolCalls = [], FinishReason = "stop" } }.Spec),
            (nameof(Draft.PreToolCallRequest), new Draft.PreToolCallRequest { Timestamp = epoch, ToolCall = emptyTool }.Spec),
            (nameof(Draft.PostToolCallRequest), new Draft.PostToolCallRequest { Timestamp = epoch, ToolCall = emptyTool, ToolResult = new Draft.ToolResult { Value = default, IsError = false } }.Spec),
            (nameof(Draft.OutputRequest), new Draft.OutputRequest { Timestamp = epoch, Output = new Draft.Output { Content = default } }.Spec),
            (nameof(Draft.AgentShutdownRequest), new Draft.AgentShutdownRequest { Timestamp = epoch, Summary = new Draft.Summary { Reason = Draft.SummaryReason.Completed } }.Spec),
        };

        foreach (var (name, spec) in contractSpecs)
        {
            if (!string.Equals(spec, expectedSpec, StringComparison.Ordinal))
                throw new InvalidOperationException(
                    $"Generated contract '{name}' declares spec '{spec}', expected '{expectedSpec}'.");
        }
    }

    private static void VerifyEmbeddedSchemas(string expectedSpec, string expectedUriSegment, string expectedBaseUri)
    {
        var embeddedNames = Schemas.EmbeddedNames();
        var missing = AuthoritativeSchemas.Where(n => !embeddedNames.Contains(n)).ToArray();
        if (missing.Length > 0)
            throw new InvalidOperationException(
                $"Embedded schema set is incomplete; missing: {string.Join(", ", missing)}.");

        var unexpected = embeddedNames.Where(n => !AuthoritativeSchemas.Contains(n, StringComparer.Ordinal)).ToArray();
        if (unexpected.Length > 0)
            throw new InvalidOperationException(
                $"Embedded schema set contains unexpected schema(s): {string.Join(", ", unexpected)}.");

        foreach (var schemaName in AuthoritativeSchemas)
        {
            Schemas.VerifyLoaded(schemaName);
            var text = Schemas.ReadRawText(schemaName);

            foreach (Match match in WireSpecPattern().Matches(text))
            {
                if (!string.Equals(match.Value, expectedSpec, StringComparison.Ordinal))
                    throw new InvalidOperationException(
                        $"Embedded schema '{schemaName}' carries foreign wire version '{match.Value}'; expected '{expectedSpec}'.");
            }

            foreach (Match match in SchemaUriPattern().Matches(text))
            {
                if (!string.Equals(match.Groups[1].Value, expectedUriSegment, StringComparison.Ordinal))
                    throw new InvalidOperationException(
                        $"Embedded schema '{schemaName}' carries foreign schema URI '{match.Value}'; expected '{expectedBaseUri}'.");
            }

            using var doc = JsonDocument.Parse(text);
            var root = doc.RootElement;
            var expectedId = $"{expectedBaseUri}{schemaName}.json";
            var actualId = root.TryGetProperty("$id", out var idProp) && idProp.ValueKind == JsonValueKind.String
                ? idProp.GetString()
                : null;
            if (!string.Equals(actualId, expectedId, StringComparison.Ordinal))
                throw new InvalidOperationException(
                    $"Embedded schema '{schemaName}' has $id '{actualId ?? "<missing>"}'; expected '{expectedId}'.");

            var specMembers = new List<(string Path, string? Const)>();
            CollectSpecMembers(root, "$", specMembers);
            foreach (var (path, constVal) in specMembers)
            {
                if (!string.Equals(constVal, expectedSpec, StringComparison.Ordinal))
                    throw new InvalidOperationException(
                        $"Embedded schema '{schemaName}' at '{path}' pins spec '{constVal ?? "<missing>"}'; expected '{expectedSpec}'.");
            }

            if (RootSpecSchemas.Contains(schemaName) && !specMembers.Any(s => s.Path == "$.properties.spec"))
                throw new InvalidOperationException(
                    $"Embedded schema '{schemaName}' is missing root '$.properties.spec.const' == '{expectedSpec}'.");

            if (schemaName == "AgentContext")
            {
                var nestedCount = specMembers.Count(s => s.Path.StartsWith("$.$defs.", StringComparison.Ordinal));
                if (nestedCount != 8)
                    throw new InvalidOperationException(
                        $"Embedded schema '{schemaName}' expected 8 nested '$defs.*.properties.spec' discriminators, found {nestedCount}.");
            }
        }
    }

    private static void CollectSpecMembers(JsonElement node, string path, List<(string Path, string? Const)> results)
    {
        if (node.ValueKind == JsonValueKind.Object)
        {
            foreach (var prop in node.EnumerateObject())
            {
                if (prop.Name == "properties" && prop.Value.ValueKind == JsonValueKind.Object &&
                    prop.Value.TryGetProperty("spec", out var specSchema) && specSchema.ValueKind == JsonValueKind.Object)
                {
                    var constVal = specSchema.TryGetProperty("const", out var c) && c.ValueKind == JsonValueKind.String
                        ? c.GetString()
                        : null;
                    results.Add(($"{path}.properties.spec", constVal));
                }
                CollectSpecMembers(prop.Value, $"{path}.{prop.Name}", results);
            }
        }
        else if (node.ValueKind == JsonValueKind.Array)
        {
            var index = 0;
            foreach (var item in node.EnumerateArray())
                CollectSpecMembers(item, $"{path}[{index++}]", results);
        }
    }

    private static string? ReadMetadata(Assembly assembly, string key) =>
        assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
            .SingleOrDefault(a => a.Key == key)?.Value;

    [GeneratedRegex(@"^(draft|(0|[1-9][0-9]*)\.(0|[1-9][0-9]*))$")]
    private static partial Regex BundlePattern();

    [GeneratedRegex(@"agent-hooks/(draft|(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))")]
    private static partial Regex WireSpecPattern();

    [GeneratedRegex(@"https://responsibleai\.github\.io/agent-hooks/schema/(draft|v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))/")]
    private static partial Regex SchemaUriPattern();
}
