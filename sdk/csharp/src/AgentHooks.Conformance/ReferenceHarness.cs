// Copyright (c) Microsoft. All rights reserved.

using System.Globalization;
using System.Text.Json.Nodes;
using static ResponsibleAI.AgentHooks.InterceptionPointExtensions;

namespace ResponsibleAI.AgentHooks;

/// <summary>An in-memory conformant host driving a scripted agent loop; the CTK self-test target.</summary>
public sealed class ReferenceHarness : IHarness
{
    public string Name => "reference-agent";
    public bool ReportsModelInvocationCount => true;

    public HostSurface Surface { get; } = new(new HashSet<SurfaceCapability>
    {
        SurfaceCapability.ModelCalls, SurfaceCapability.ToolCalls, SurfaceCapability.Int64Json,
        SurfaceCapability.BigintJson, SurfaceCapability.HostDeclaration,
    });

    public async Task<RunRecord> RunAsync(Scenario scenario, HookEmitter emitter, CancellationToken cancellationToken = default)
    {
        var requests = new RequestFactory();
        var tools = new List<JsonObject>();
        var scriptedModel = new ScriptedModel(scenario.ModelScript);
        async Task<EmitResult> Emit(InterceptionPoint point, JsonObject body) =>
            await emitter.EmitAsync(requests.Create(point, body), cancellationToken);
        static Exception Blocked() => new BlockedException();

        var outcome = RunOutcome.Completed;
        JsonNode? final = null;
        try
        {
            var registered = new JsonArray(scenario.Tools.Keys.Order(StringComparer.Ordinal).Select(k => (JsonNode)k).ToArray());
            if (!(await Emit(InterceptionPoint.AgentStartup, new() { ["agent_init"] = new JsonObject { ["tools_registered"] = registered } })).Proceeds)
                throw Blocked();
            var inputResult = await Emit(InterceptionPoint.Input, new() { ["input"] = scenario.Input.DeepClone() });
            if (!inputResult.Proceeds) throw Blocked();
            var input = inputResult.Request["input"]!.AsObject();

            var messages = new JsonArray(new JsonObject { ["role"] = input["role"]?.DeepClone(), ["content"] = input["content"]?.DeepClone() });
            while (scriptedModel.HasResponse)
            {
                var model = new JsonObject { ["id"] = "mock" };
                var pre = await Emit(InterceptionPoint.PreModelCall, new() { ["model"] = model.DeepClone(), ["messages"] = messages.DeepClone() });
                if (!pre.Proceeds) throw Blocked();
                messages = pre.Request["messages"]!.DeepClone().AsArray();

                var response = scriptedModel.Invoke();
                var post = await Emit(InterceptionPoint.PostModelCall, new()
                {
                    ["model"] = model,
                    ["response"] = new JsonObject
                    {
                        ["content"] = response.Content?.DeepClone(),
                        ["tool_calls"] = response.ToolCalls.DeepClone(),
                        ["finish_reason"] = response.FinishReason,
                    },
                });
                if (!post.Proceeds) throw Blocked();
                var effective = post.Request["response"]!.AsObject();
                var toolCalls = effective["tool_calls"] as JsonArray ?? [];
                if (toolCalls.Count == 0)
                {
                    final = effective["content"]?.DeepClone();
                    break;
                }
                foreach (var call in toolCalls.Select(c => c!.AsObject()))
                {
                    var result = await CallToolAsync(call);
                    messages.Add(new JsonObject { ["role"] = "tool", ["content"] = result });
                }
                messages.Add(new JsonObject { ["role"] = "assistant", ["content"] = effective["content"]?.DeepClone() ?? "" });
            }

            if (final is not null)
            {
                var output = await Emit(InterceptionPoint.Output, new() { ["output"] = new JsonObject { ["content"] = final } });
                if (!output.Proceeds) throw Blocked();
                final = output.Request["output"]?["content"]?.DeepClone();
            }
        }
        catch (BlockedException)
        {
            outcome = RunOutcome.Blocked;
            final = null;
        }

        // The run is over either way: shutdown is reported, not guarded.
        await Emit(InterceptionPoint.AgentShutdown, new()
        {
            ["summary"] = new JsonObject { ["reason"] = outcome == RunOutcome.Completed ? "completed" : "error" },
        });
        return new(outcome, final, tools) { ModelInvocationCount = scriptedModel.InvocationCount };

        // A denied tool seam is reported to the model and the loop continues (tool_seam_host_error: continue).
        async Task<JsonNode?> CallToolAsync(JsonObject call)
        {
            var name = (string)call["name"]!;
            // The model's tool call is forwarded whole, including members this version does not define (§4.5).
            var toolCall = call.DeepClone().AsObject();
            var pre = await Emit(InterceptionPoint.PreToolCall, new() { ["tool_call"] = toolCall });
            if (!pre.Proceeds) return $"blocked: {pre.Verdict.Reason}";

            var executed = pre.Request["tool_call"]!.DeepClone().AsObject();
            var args = executed["args"]!.DeepClone().AsObject();
            var (value, isError) = scenario.Tools[name].Invoke(args);
            tools.Add(new JsonObject { ["name"] = name, ["args"] = args.DeepClone() });
            var post = await Emit(InterceptionPoint.PostToolCall, new()
            {
                ["tool_call"] = executed,
                ["tool_result"] = new JsonObject { ["value"] = value?.DeepClone(), ["is_error"] = isError },
            });
            return post.Proceeds ? post.Request["tool_result"]!["value"]?.DeepClone() : $"blocked: {post.Verdict.Reason}";
        }
    }

    private sealed class BlockedException : Exception;

    /// <summary>Stamps the §4 envelope (spec, point, timestamp) onto per-point members.</summary>
    private sealed class RequestFactory
    {
        public JsonObject Create(InterceptionPoint point, JsonObject members)
        {
            var request = new JsonObject
            {
                ["spec"] = HookEmitter.SpecVersion,
                ["interception_point"] = point.ToWire(),
                ["timestamp"] = DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ss.ffffffZ", CultureInfo.InvariantCulture),
            };
            foreach (var (key, value) in members.ToList())
            {
                members.Remove(key);
                request[key] = value;
            }
            return request;
        }
    }
}
