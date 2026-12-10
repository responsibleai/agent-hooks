// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json.Nodes;

namespace ResponsibleAI.AgentHooks;

/// <summary>Per-point facts of spec §3/§5: wire names, schemas and the whole-member transform target.</summary>
internal static class Points
{
    internal static readonly InterceptionPoint[] All =
        InterceptionPointMetadata.All.Select(m => m.Point).ToArray();

    internal static string Wire(InterceptionPoint point) =>
        InterceptionPointMetadata.Get(point).WireName;

    internal static InterceptionPoint? Parse(JsonNode? wire) =>
        wire is JsonValue value && value.TryGetValue(out string? text) &&
        InterceptionPointMetadata.TryParse(text, out var point)
            ? point
            : null;

    /// <summary>The strict request schema (§4).</summary>
    internal static string RequestSchema(InterceptionPoint point) =>
        InterceptionPointMetadata.Get(point).RequestSchema;

    /// <summary>The hook response schema (§5).</summary>
    internal static string ResponseSchema(InterceptionPoint point) =>
        InterceptionPointMetadata.Get(point).ResponseSchema;

    /// <summary>The §5 transform member and the request path it replaces; null where transforms are forbidden.</summary>
    internal static (string Member, string[] Path)? TransformTarget(InterceptionPoint point) =>
        InterceptionPointMetadata.Get(point).TransformTarget is { } target
            ? (target.Member, target.Path.ToArray())
            : null;
}
