// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Runtime.CompilerServices;

namespace ResponsibleAI.AgentHooks;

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
        var edition = typeof(HookEmitter).Assembly
            .GetCustomAttributes<AssemblyMetadataAttribute>()
            .SingleOrDefault(a => a.Key == "AgentHooksSpecVersion")?.Value;
        return string.IsNullOrEmpty(edition)
            ? throw new InvalidOperationException("The SDK assembly must declare AgentHooksSpecVersion.")
            : edition;
    }
}
