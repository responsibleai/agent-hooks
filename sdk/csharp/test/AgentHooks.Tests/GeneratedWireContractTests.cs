// Copyright (c) Microsoft. All rights reserved.

using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;
using Xunit;
using Draft = AgentHooks.Contracts.Draft;

namespace AgentHooks.Tests;

[Trait("Category", "draft")]
public sealed class GeneratedWireContractTests
{
    private const string FixtureDirectory = "AGENT_HOOKS_WIRE_OUT";
    private static readonly UTF8Encoding StrictUtf8 = new(false, true);

    private sealed class GeneratedWireFactAttribute : FactAttribute
    {
        public GeneratedWireFactAttribute()
        {
            if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable(FixtureDirectory)))
                Skip = "Run the generated-wire fixture producers before the cross-language test.";
        }
    }

    [GeneratedWireFact]
    public async Task GoAndRustDraftFixturesPassTheRealHookGates()
    {
        var directory = Environment.GetEnvironmentVariable(FixtureDirectory)
            ?? throw new InvalidOperationException("The generated-wire fixture directory is required.");
        var verified = new List<string>();
        foreach (var target in new[] { "go", "rust" })
        {
            var request = Assert.IsType<JsonObject>(Jcs.Parse(Read("request")));
            var allow = Read("allow");
            var deny = Read("deny");
            var transform = Read("transform");
            var calls = 0;
            HookEmitter Emitter(string raw) => HookEmitter.CreateBuilder()
                .Use((_, _) =>
                {
                    calls++;
                    return Task.FromResult<HookOutcome>(new HookOutcome.RawJson(raw));
                }, null, Draft.InterceptionPoint.PreToolCall)
                .Build();

            var allowed = await Emitter(allow).EmitAsync(Copy(request));
            Assert.True(allowed.Proceeds);
            Assert.Equal(Draft.Decision.Allow, allowed.Verdict.Decision);

            var denied = await Emitter(deny).EmitAsync(Copy(request));
            Assert.False(denied.Proceeds);
            Assert.Equal(Draft.Decision.Deny, denied.Verdict.Decision);
            Assert.Equal(Jcs.Parse(deny)?["verdict"]?["reason"]?.GetValue<string>(), denied.Verdict.Reason);

            var replaced = await Emitter(transform).EmitAsync(Copy(request));
            Assert.True(replaced.Proceeds);
            Assert.Equal(Draft.Decision.Transform, replaced.Verdict.Decision);
            var expectedArgs = Assert.IsType<JsonObject>(Jcs.Parse(transform)?["verdict"]?["transform"]?["args"]);
            Assert.False(JsonNode.DeepEquals(expectedArgs, request["tool_call"]?["args"]));
            Assert.True(JsonNode.DeepEquals(expectedArgs, replaced.Request["tool_call"]?["args"]));
            Assert.Equal(3, calls);

            var invalidRequest = Copy(request);
            invalidRequest.Remove("tool_call");
            var rejectedRequest = await Emitter(allow).EmitAsync(invalidRequest);
            Assert.False(rejectedRequest.Proceeds);
            Assert.Equal(HostErrors.ContextInvalid, rejectedRequest.Verdict.Reason);
            Assert.Equal(3, calls);

            var invalidResponse = Assert.IsType<JsonObject>(Jcs.Parse(transform));
            Assert.IsType<JsonObject>(invalidResponse["verdict"]).Remove("transform");
            var rejectedResponse = await Emitter(invalidResponse.ToJsonString()).EmitAsync(Copy(request));
            Assert.False(rejectedResponse.Proceeds);
            Assert.Equal(HostErrors.VerdictInvalid, rejectedResponse.Verdict.Reason);
            Assert.Equal(4, calls);

            string Read(string kind)
            {
                var name = $"{target}-{kind}.json";
                var bytes = File.ReadAllBytes(Path.Combine(directory, name));
                verified.Add($"{Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant()}  {name}");
                return StrictUtf8.GetString(bytes);
            }
        }

        using var receipt = File.Open(Path.Combine(directory, "generated-wire-receipt.txt"), FileMode.CreateNew, FileAccess.Write);
        using var writer = new StreamWriter(receipt);
        foreach (var line in verified)
            writer.WriteLine(line);
    }

    private static JsonObject Copy(JsonObject request) => (JsonObject)request.DeepClone();
}
