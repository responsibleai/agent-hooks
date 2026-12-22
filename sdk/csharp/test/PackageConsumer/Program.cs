// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Text.Json;
using ResponsibleAI.AgentHooks;

static void Require(bool ok, string message)
{
    if (!ok) throw new InvalidOperationException(message);
}

var edition = args[0];
var wire = $"agent-hooks/{edition}";
var assembly = typeof(HookEmitter).Assembly;
Require(assembly.GetName().Name == "ResponsibleAI.AgentHooks", "Wrong assembly");
var metadata = assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
    .Single(a => a.Key == "AgentHooksSpecVersion");
Require(metadata.Value == edition && HookEmitter.SpecVersion == wire, "Wrong compiled edition");

const string prefix = "AgentHooks.Schemas.";
var embedded = assembly.GetManifestResourceNames().Where(n => n.StartsWith(prefix, StringComparison.Ordinal));
var schemas = Directory.GetFiles(args[1], "*.json");
var expected = schemas.Select(p => prefix + Path.GetFileName(p));
Require(schemas.Length > 0 && embedded.Order(StringComparer.Ordinal).SequenceEqual(expected.Order(StringComparer.Ordinal)),
    "Embedded schema names differ from the selected bundle");
foreach (var path in schemas)
{
    using var resource = assembly.GetManifestResourceStream(prefix + Path.GetFileName(path))!;
    using var bytes = new MemoryStream();
    resource.CopyTo(bytes);
    Require(bytes.ToArray().SequenceEqual(File.ReadAllBytes(path)), $"Embedded schema differs: {path}");
}

static string Declaration(string spec) => JsonSerializer.Serialize(new { spec, bindings = Array.Empty<object>() });
var registry = new HostRegistry();
HookEmitter.ValidateDeclaration(Declaration(wire), registry);
try
{
    HookEmitter.ValidateDeclaration(Declaration(edition == "draft" ? "agent-hooks/0.8" : "agent-hooks/draft"), registry);
    throw new InvalidOperationException("Accepted an unsupported declaration");
}
catch (DeclarationException e) when (e.Code == "declaration_error:spec_unsupported") { }

var calls = 0;
var emitter = HookEmitter.CreateBuilder().OnPreToolCall((request, _) =>
{
    calls++;
    Require(request.ToolCall.Name == "lookup", "Wrong request");
    return Task.FromResult(PreToolHookResponse.Allow());
}).Build();
var result = await emitter.EmitAsync(new PreToolCallRequest
{
    Timestamp = DateTimeOffset.UtcNow,
    ToolCall = new() { Id = "t-1", Name = "lookup", Args = new() },
});
Require(calls == 1 && result.Proceeds && result.Verdict.Decision == VerdictDecision.Allow, "Pre-tool call failed");
Console.WriteLine($"Verified package consumer: {wire}, {schemas.Length} embedded schemas");
