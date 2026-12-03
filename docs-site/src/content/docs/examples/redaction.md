---
title: "Example: redaction transform"
---

A transform rewrites the target before the action runs. The tool
receives the redacted value; the audit record proves the rewrite
happened without containing the secret. Runnable as written.

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) =>
    {
        if (!call.ToolCall.Args.ContainsKey("ssn"))
            return Task.FromResult(Draft.PreToolHookResponse.Allow());
        // A transform replaces the whole target, so copy the arguments and redact one member.
        var redacted = new Draft.JsonObject();
        foreach (var (key, value) in call.ToolCall.Args) redacted[key] = value;
        redacted["ssn"] = JsonSerializer.SerializeToElement("[REDACTED]");
        return Task.FromResult(Draft.PreToolHookResponse.TransformArgs(redacted));
    }, new BindingOptions { Name = "redactor" })
    .Build();

var result = await emitter.EmitAsync(new Draft.PreToolCallRequest
{
    Timestamp = "2026-01-01T00:00:00Z",
    Sequence = 0,
    Agent = new() { Id = "records-agent", Framework = "quickstart" },
    Session = new() { Id = "s-003" },
    ToolCall = new()
    {
        Id = "t-3",
        Name = "lookup",
        Args = new()
        {
            ["name"] = JsonSerializer.SerializeToElement("J. Doe"),
            ["ssn"] = JsonSerializer.SerializeToElement("078-05-1120"),
        },
    },
});

// The action consumes the effective request, not the original.
Console.WriteLine($"tool receives: {JsonSerializer.Serialize(result.Request.ToolCall.Args)}");

var record = result.Record;
Console.WriteLine(new JsonObject
{
    ["verdict"] = ContractSerializer.Serialize(record.Verdict),
    ["identities_differ"] = record.InputIdentity != record.EnforcedIdentity,
});
```

Output:

```text
tool receives: {"name":"J. Doe","ssn":"[REDACTED]"}
```

```json
{
  "verdict": {
    "decision": "transform"
  },
  "identities_differ": true
}
```

Three properties on display:

- A transform replaces the whole target member (here
  `tool_call.args`), so the redactor copies the arguments and rewrites
  one member. A replacement that cannot be applied fails closed as
  `host_error:transform_invalid`.
- The record's verdict projection keeps the decision and drops the
  replacement value: the audit trail shows *that* the arguments were
  rewritten, not what they were rewritten to, and certainly not what
  they were before.
- `input_identity != enforced_identity` is the tamper-evident proof
  that content changed between dispatch and action, without storing
  either version. Under `sequential/*` profiles, a second interceptor
  registered after the redactor would have seen the redacted context,
  which is exactly how redact-then-scan pipelines compose.
