---
title: "Example: policy deny with remediation detail"
---

A deny should tell the operator what to do about it. The `reason` is a
low-cardinality machine identifier for dashboards and alerts; the
`message` is for the human reading the log.

```csharp
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;

const long MaxRows = 10_000;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) =>
    {
        if (call.ToolCall.Name == "sql_query"
            && call.ToolCall.Args.TryGetValue("limit", out var limit)
            && limit.GetInt64() > MaxRows)
        {
            return Task.FromResult(Draft.PreToolHookResponse.Deny(
                "row_limit_exceeded",
                $"limit {limit.GetInt64()} > {MaxRows}; paginate or request an exemption via #data-access"));
        }
        return Task.FromResult(Draft.PreToolHookResponse.Allow());
    }, new BindingOptions { Name = "query-budget" })
    .Build();
```

The record the host emits for the blocked call (abridged):

```json
{
  "interception_point": "pre_tool_call",
  "verdict": {
    "decision": "deny",
    "reason": "row_limit_exceeded",
    "message": "limit 50000 > 10000; paginate or request an exemption via #data-access"
  },
  "decided_by": 0,
  "verdicts": [ { "index": 0, "decision": "deny", "reason": "row_limit_exceeded", "name": "query-budget" } ],
  "composition": { "profile": "sequential/first_deny", "on_approval": "stop" }
}
```

Two conventions worth adopting:

- Reserve the `host_error:` prefix. It belongs to host-synthesized
  failures; the host will reject any interceptor verdict that uses it.
  If your control wraps a decision engine with its own failure modes,
  give them their own namespace (`runtime_error:*` is the convention
  the Agent Control Specification uses).
- Keep `reason` values enumerable. The record's per-interceptor
  summary (`verdicts[]`) carries reasons but never payloads, so
  low-cardinality reasons make records aggregatable without leaking
  content.
