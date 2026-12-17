// Copyright (c) Microsoft. All rights reserved.

using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace ResponsibleAI.AgentHooks;

/// <summary>Wire-level verdict rules: validation, synthesis, severity, unions and record projection (§5–§7, §10.3).</summary>
internal static class Verdicts
{
    internal static JsonObject Allow() => new() { ["decision"] = "allow" };

    /// <summary>The host-synthesized deny of §11; <paramref name="liftable"/> adds the §7.5 approval marker.</summary>
    internal static JsonObject HostError(string reason, string? detail = null, bool liftable = false)
    {
        var verdict = new JsonObject { ["decision"] = "deny", ["reason"] = reason };
        if (detail is not null) verdict["message"] = detail;
        if (liftable) verdict["approval"] = new JsonObject();
        return verdict;
    }

    /// <summary>The <c>on_error: continue</c> substitute (§6.3.1).</summary>
    internal static JsonObject Substitute(string message) => new()
    {
        ["decision"] = "allow",
        ["warnings"] = new JsonArray(new JsonObject { ["reason"] = HostErrors.ControlFailedWarning, ["message"] = message }),
    };

    internal static string Decision(JsonObject verdict) => (string)verdict["decision"]!;

    internal static string? Reason(JsonObject verdict) =>
        verdict["reason"] is JsonValue value && value.TryGetValue(out string? reason) ? reason : null;

    internal static bool Permits(JsonObject verdict) => Decision(verdict) != "deny";

    internal static bool IsLiftable(JsonObject verdict) => Decision(verdict) == "deny" && verdict["approval"] is JsonObject;

    internal static bool IsHostSynthesized(JsonObject verdict) =>
        Reason(verdict)?.StartsWith("host_error:", StringComparison.Ordinal) == true;

    /// <summary>§7.3 severity: deny 3, liftable deny 2, transform 1, allow 0.</summary>
    internal static int Severity(JsonObject verdict) => Decision(verdict) switch
    {
        "deny" => IsLiftable(verdict) ? 2 : 3,
        "transform" => 1,
        _ => 0,
    };

    /// <summary>Checks a hook response beyond its schema (§5.3); returns a payload-free failure detail or null.</summary>
    internal static string? Gate(InterceptionPoint point, JsonObject response)
    {
        var schema = Points.ResponseSchema(point);
        if (!Schemas.IsValid(response, schema))
            return $"the response does not satisfy the {schema} schema (see spec §5)";
        var verdict = (JsonObject)response["verdict"]!;
        try
        {
            UnicodeValidation.CheckObjectGraph(response);
            // Every other member, including unknown ones (§4.5), must be in the I-JSON domain before composition
            // (§4.3); only a transform verdict's replacement value is checked as the replacement context at
            // finalize (§10.2, context_invalid).
            var metadata = (JsonObject)response.DeepClone();
            if (Decision(verdict) == "transform"
                && metadata["verdict"]?["transform"] is JsonObject replacement
                && Points.TransformTarget(point) is var (member, _))
                replacement.Remove(member);
            JsonCanonicalizer.Canonicalize(metadata);
            if (verdict["evidence"] is { } evidence && JsonCanonicalizer.CanonicalSize(evidence) > 10240)
                return "evidence canonical size exceeds 10240 bytes (see spec §5.3)";
            if (response["extensions"] is JsonObject extensions && JsonCanonicalizer.CanonicalSize(extensions) > 65536)
                return "response extensions exceed 65536 bytes (see spec §5)";
        }
        catch (Exception e) when (e is HookException or JsonException)
        {
            return "response metadata is outside the I-JSON domain (see spec §4.4)";
        }
        return null;
    }

    /// <summary>Unions warnings over <paramref name="pool"/> and, on a permit, result labels over permitting verdicts (§7.3).</summary>
    internal static JsonObject WithUnions(JsonObject combined, IEnumerable<JsonObject> pool)
    {
        var result = (JsonObject)combined.DeepClone();
        var sources = pool.ToList();
        var warnings = Distinct(sources.SelectMany(v => v["warnings"] as JsonArray ?? []), WarningKey);
        if (warnings.Count > 0) result["warnings"] = warnings;
        result.Remove("result_labels");
        if (Permits(result))
        {
            var labels = Distinct(sources.Where(Permits).SelectMany(v => v["result_labels"] as JsonArray ?? []));
            if (labels.Count > 0) result["result_labels"] = labels;
        }
        return result;
    }

    /// <summary>Projects a combined wire verdict into the typed in-process <see cref="HookVerdict" />.</summary>
    internal static HookVerdict ToHookVerdict(JsonObject verdict)
    {
        var decision = VerdictDecisionExtensions.TryParseWire(Decision(verdict), out var parsed)
            ? parsed
            : VerdictDecision.Deny;
        var reason = Reason(verdict);
        var message = verdict["message"] is JsonValue m && m.TryGetValue(out string? text) ? text : null;
        IReadOnlyList<WarningProjection> warnings = verdict["warnings"] is JsonArray warningArray && warningArray.Count > 0
            ? Array.AsReadOnly(warningArray.OfType<JsonObject>().Select(w => new WarningProjection
            {
                Reason = w["reason"] is JsonValue wr && wr.TryGetValue(out string? wrText) ? wrText : null,
                Message = w["message"] is JsonValue wm && wm.TryGetValue(out string? wmText) ? wmText : null,
            }).ToArray())
            : [];
        IReadOnlyList<string> labels = verdict["result_labels"] is JsonArray labelArray && labelArray.Count > 0
            ? Array.AsReadOnly(labelArray.OfType<JsonValue>().Select(v => v.TryGetValue(out string? s) ? s : null).OfType<string>().ToArray())
            : [];
        var evidence = verdict["evidence"] is JsonObject ev ? HookSerializer.Deserialize<VerdictEvidence>(ev) : null;
        return new HookVerdict(decision, reason, message, warnings, labels, evidence, IsLiftable(verdict), HookSerializer.Element(verdict));
    }

    /// <summary>
    /// The §10.3 record projection, built from defined members only: messages truncated, approval presence only,
    /// transform body and every unknown member (§4.5) dropped, so nothing undefined reaches the payload-free record.
    /// </summary>
    internal static JsonObject Project(JsonObject verdict)
    {
        var projected = new JsonObject();
        foreach (var (key, value) in verdict)
        {
            switch (key)
            {
                case "decision" or "reason" or "result_labels":
                    projected[key] = value?.DeepClone();
                    break;
                case "message":
                    projected[key] = Truncated(value);
                    break;
                case "approval" when IsLiftable(verdict):
                    projected[key] = new JsonObject();
                    break;
                case "warnings" when value is JsonArray warnings:
                    projected[key] = new JsonArray(warnings.Select(w => w is JsonObject warning ? Pick(warning, "reason", "message") : w?.DeepClone()).ToArray());
                    break;
                case "evidence" when value is JsonObject evidence:
                    projected[key] = Pick(evidence, "artefact", "verification_pointers");
                    break;
            }
        }
        return projected;

        static JsonNode Pick(JsonObject source, params string[] members)
        {
            var picked = new JsonObject();
            foreach (var (key, value) in source)
                if (members.Contains(key)) picked[key] = key == "message" ? Truncated(value) : value?.DeepClone();
            return picked;
        }

        static JsonNode? Truncated(JsonNode? value) =>
            value is JsonValue m && m.TryGetValue(out string? message) ? JsonCanonicalizer.Truncate(message) : value?.DeepClone();
    }

    /// <summary>The verdict slot recorded for interceptor <paramref name="index"/> (§10.3).</summary>
    internal static JsonObject Slot(int index, JsonObject verdict, string? name, string? substitutedFor)
    {
        var slot = new JsonObject { ["index"] = index, ["decision"] = Decision(verdict) };
        if (Reason(verdict) is { } reason) slot["reason"] = reason;
        if (name is not null) slot["name"] = name;
        if (substitutedFor is not null) slot["substituted_for"] = substitutedFor;
        return slot;
    }

    /// <summary>A UTF-8 label of 1–128 bytes, as control-failure notices require.</summary>
    internal static bool IsLabel(string value) => value.Length > 0 && Encoding.UTF8.GetByteCount(value) <= 128;

    private static JsonArray Distinct(IEnumerable<JsonNode?> items, Func<JsonNode?, string>? key = null)
    {
        key ??= item => JsonCanonicalizer.Canonicalize(item);
        var seen = new HashSet<string>(StringComparer.Ordinal);
        return new JsonArray(items.Where(item => seen.Add(key(item))).Select(item => item?.DeepClone()).ToArray());
    }

    /// <summary>§7.3: two warnings are equal iff their <c>reason</c> and <c>message</c> are equal; other members do not count.</summary>
    private static string WarningKey(JsonNode? item) => item is JsonObject warning
        ? JsonCanonicalizer.Canonicalize(new JsonArray(warning["reason"]?.DeepClone(), warning["message"]?.DeepClone()))
        : JsonCanonicalizer.Canonicalize(item);
}
