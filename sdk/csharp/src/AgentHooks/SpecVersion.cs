// Copyright (c) Microsoft. All rights reserved.

namespace AgentHooks;

/// <summary>An Agent Hooks specification version supported by this SDK.</summary>
/// <remarks>Each member names one fixed version; new versions add members. <c>0</c> is reserved.</remarks>
public enum SpecVersion
{
    /// <summary><c>agent-hooks/draft</c>.</summary>
    Draft = 1,
}

internal static class SpecVersionExtensions
{
    internal static string ToWireString(this SpecVersion version) => version switch
    {
        SpecVersion.Draft => "agent-hooks/draft",
        _ => throw new ArgumentOutOfRangeException(nameof(version), version, "Unsupported specification version."),
    };
}
