---
title: "Example: human approval end-to-end"
---

A policy escalates a wire transfer; a resolver (standing in for your
approval UI) lifts it; the record attributes both halves. Runnable as
written.

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "wire_transfer"
            // Denied as-is, unless the approval seam lifts it.
            ? Draft.PreToolHookResponse.Escalate("transfer_requires_approval")
            : Draft.PreToolHookResponse.Allow()),
        new BindingOptions { Name = "transfer-policy" })
    // Stands in for a human approval UI; approves this one request.
    // Approve echoes request.ContextIdentity, the hash of exactly what the approver saw.
    .WithApprovalResolver((request, _) => Task.FromResult(request.Approve("approved_by_oncall")))
    .Build();

var result = await emitter.EmitAsync(new Draft.PreToolCallRequest
{
    Timestamp = "2026-01-01T00:00:00Z",
    Sequence = 0,
    Agent = new() { Id = "finance-agent", Framework = "quickstart" },
    Session = new() { Id = "s-002" },
    ToolCall = new()
    {
        Id = "t-9",
        Name = "wire_transfer",
        Args = new()
        {
            ["amount"] = JsonSerializer.SerializeToElement(250),
            ["to"] = JsonSerializer.SerializeToElement("ACME"),
        },
    },
});

var record = ContractSerializer.Serialize(result.Record);
Console.WriteLine(new JsonObject
{
    ["decision"] = record["verdict"]!["decision"]!.DeepClone(),
    ["reason"] = record["verdict"]!["reason"]?.DeepClone(),
    ["resolved_by"] = record["resolved_by"]?.DeepClone(),
    ["fold_truncated"] = record["fold_truncated"]?.DeepClone(),
    ["decided_by"] = record["decided_by"]?.DeepClone(),
    ["input_identity"] = record["input_identity"]!.GetValue<string>()[..23] + "...",
});
```

Output:

```json
{
  "decision": "allow",
  "reason": "approved_by_oncall",
  "resolved_by": "approval",
  "fold_truncated": false,
  "decided_by": 0,
  "input_identity": "sha256:0b9b816b0b1a0ec8..."
}
```

Reading the record:

- The combined verdict is the resolution, expressed in the same
  three-verdict vocabulary the interceptor used.
- `resolved_by: "approval"` says a resolution substituted for the
  escalating interceptor's deny; a resolver that declined would leave
  the deny standing with `resolved_by: "rejection"`.
- `decided_by: 0` still points at the escalating interceptor, so the
  approval is attributable to the control that asked for it.
- Had later interceptors been registered under `on_approval: stop`,
  `fold_truncated: true` would record that they never ran. That
  visibility is the point: an approval that skips controls is legal,
  but never silent.

Change `request.Approve(...)` to `request.Reject("rejected_by_oncall")`
and the emission blocks with the resolver's reason. Return a
`Draft.ApprovalResolution` whose `ContextIdentity` differs from the
request's and the host fails closed with
`host_error:approval_identity_mismatch`: the echo rule means an
approval cannot be replayed against content the approver never saw.
