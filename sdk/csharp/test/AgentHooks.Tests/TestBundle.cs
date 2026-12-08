// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Runtime.CompilerServices;
using Draft = AgentHooks.Contracts.Draft;

namespace AgentHooks.Tests;

internal static class TestBundle
{
    internal static string Name { get; } = ResolveName();

    internal static string AlternateSpecVersion =>
        HookEmitter.SpecVersion == "agent-hooks/draft" ? "agent-hooks/0.8" : "agent-hooks/draft";

    internal static string RepoPath(string relativePath, [CallerFilePath] string source = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(source)!, "../../../..", relativePath));

    internal static string SpecExamplesDirectory([CallerFilePath] string source = "") =>
        RepoPath($"spec/{Name}/schema/examples", source);

    internal static string ConformanceVectorsDirectory([CallerFilePath] string source = "") =>
        RepoPath($"conformance/{Name}/vectors", source);

    private static string ResolveName()
    {
        static string? Meta(Assembly asm, string key) =>
            asm.GetCustomAttributes<AssemblyMetadataAttribute>().SingleOrDefault(a => a.Key == key)?.Value;

        var testBundle = Meta(typeof(TestBundle).Assembly, "AgentHooksSpecBundle");
        var sdkBundle = Meta(typeof(HookEmitter).Assembly, "AgentHooksSpecBundle");
        var contractsBundle = Meta(typeof(Draft.HostDeclaration).Assembly, "AgentHooksSpecBundle");
        if (string.IsNullOrEmpty(testBundle) || testBundle != sdkBundle || testBundle != contractsBundle)
            throw new InvalidOperationException(
                $"Test/SDK/Contracts spec bundle mismatch: test='{testBundle}', sdk='{sdkBundle}', contracts='{contractsBundle}'.");

        var testFp = Meta(typeof(TestBundle).Assembly, "AgentHooksBundleFingerprint");
        var sdkFp = Meta(typeof(HookEmitter).Assembly, "AgentHooksBundleFingerprint");
        var contractsFp = Meta(typeof(Draft.HostDeclaration).Assembly, "AgentHooksBundleFingerprint");
        if (string.IsNullOrEmpty(testFp) || testFp != sdkFp || testFp != contractsFp)
            throw new InvalidOperationException(
                $"Test/SDK/Contracts bundle fingerprint mismatch: test='{testFp}', sdk='{sdkFp}', contracts='{contractsFp}'.");

        return testBundle;
    }
}
