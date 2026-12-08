// Copyright (c) Microsoft. All rights reserved.

using System.Runtime.CompilerServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks.Conformance;
using Xunit;
using Xunit.Abstractions;

namespace AgentHooks.Tests;

/// <summary>The draft CTK vectors against the in-tree reference harness.</summary>
[Trait("Category", "draft")]
public sealed class ConformanceTests(ITestOutputHelper output)
{
    private static string VectorsDirectory([CallerFilePath] string source = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(source)!, "../../../../conformance/draft/vectors"));

    /// <summary>The reference harness buffers caller-bound output and does not declare incremental_output (§12.1).</summary>
    private static readonly HashSet<string> CapabilitySkips = ["AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"];

    /// <summary>Known failures, an entry that starts passing fails the test.</summary>
    private static readonly Dictionary<string, string> Stale = new()
    {
    };

    private static readonly Dictionary<string, JsonObject> All =
        Runner.LoadVectors(VectorsDirectory()).ToDictionary(v => (string)v["id"]!, StringComparer.Ordinal);

    public static TheoryData<string> Vectors() => new(All.Keys);

    [Theory]
    [MemberData(nameof(Vectors))]
    public async Task ReferenceHarnessPassesVector(string id)
    {
        var vector = All[id];
        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);
        var knownFailure = Stale.TryGetValue(id, out var reason);
        output.WriteLine("DRAFT_VECTOR_RESULT " + JsonSerializer.Serialize(new
        {
            id,
            status = result.Status,
            detail = result.Detail,
            failures = result.Failures,
            knownFailure = reason,
        }));

        Assert.Equal(CapabilitySkips.Contains(id), result.Skipped);
        if (result.Skipped) return;
        if (knownFailure)
        {
            Assert.False(result.Passed, $"{id} now passes; remove it from the stale list ({reason})");
            return;
        }
        Assert.True(result.Passed, $"[{id}] {result.Title}\n{string.Join("\n", result.Failures.Select(f => $"  - {f}"))}");
    }

    [Theory]
    [InlineData("tool_call.args.amount")]
    [InlineData("tool_call.args.parts[1]")]
    public async Task ApprovalMasksOnlyTheSelectedValue(string path)
    {
        var vector = All["AH-CTK-099"].DeepClone().AsObject();
        var args = vector["scenario"]!["model_script"]![0]!["respond"]!["tool_calls"]![0]!["args"]!;
        args["parts"] = new JsonArray(4, 6);
        vector["expect"]!["tool_invocations"]![0]!["args"] = args.DeepClone();
        vector["expect"]!["identities_equal"] = true;
        vector["redact_for_approval"] = new JsonArray(path);
        var presented = args.DeepClone();
        if (path.EndsWith("amount", StringComparison.Ordinal)) presented["amount"] = "[redacted]";
        else presented["parts"]![1] = "[redacted]";
        vector["approval_script"]![0]!["match"] = new JsonObject { ["tool_call.args"] = presented };

        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);
        Assert.True(result.Passed, string.Join("\n", result.Failures));
    }

    [Theory]
    [InlineData("target.amount")]
    [InlineData("tool_call.args..amount")]
    [InlineData("tool_call.args.missing")]
    public async Task UnresolvedRedactionRejectsBeforeApproval(string path)
    {
        var vector = All["AH-CTK-099"].DeepClone().AsObject();
        vector["redact_for_approval"] = new JsonArray(path);
        vector["approval_script"]![0]!.AsObject().Remove("match");
        vector["expect"] = All["AH-CTK-073"]["expect"]!.DeepClone();
        vector["expect"]!["records"]![0]!["assert"]!["verdict.reason"] = "host_error:approval_resolver_failed";

        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);
        Assert.True(result.Passed, string.Join("\n", result.Failures));
    }
}
