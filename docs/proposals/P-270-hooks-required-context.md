# P-270: Required Context for Hooks
- **Status:** Final (released in 0.8)
- **Created:** 2026-11-12
- **Author(s):** Caitie McCaffrey (@CaitieM20)
- **PR:** https://github.com/responsibleai/agent-hooks/pull/270


## Abstract

Each `HooksRequest` includes `ContextMetadata` in addition to the Per Hook specific data. The current contract defines fields that cannot always be populated with meaningful data. For instance an AI Gateway doesn't know what agent framework is making the request or what sequence in the agent's execution the request belongs to.

This proposal re-evaluates the common set of context fields required across hooks, based on feedback from early implementations. The goal is to get to a common core that contains meaningful data that can consistently be set at multiple layers of the stack (harness, agent runtime, AI Gateway).

Additionally this proposal removes authentication and identity assertions from hook context. Authenticated identity is out of scope for context metadata and, when needed, is expected to come from verified tokens.

## The gap (Motivation)

The current contract is inadequate because it requires context fields that
cannot always be populated with meaningful data. This affects implementers
at multiple layers of the stack, including harnesses, agent runtimes, and
AI Gateways. 

Today implementors populate the required fields with garbage or meaningless values. Given the unreliability of these fields hook implementors cannot rely on them to make decisions. This either leads to Hook implementations that work inconsistently across surfaces, or passing fields that are commonly ignored.

Today identity data like `agent.id` and `tenant.id` is part of the common `ContextMetadata`. These request-supplied values cannot establish authenticated identity. Rather than introduce another identity object, this proposal removes those fields and leaves authentication to the host or remote endpoint's authentication layer.

## Specification

Section 4.1 defines required and optional context fields. The table below
describes the disposition of each field. Before these changes,
`agent.id` is required; `tenant.*` and `actor.*` are already optional.

This proposal takes the existing `ContextMetadata` fields and proposes which fields to keep or remove. The below table gives a high level overview.

| Field | Continue to Support | Rationale |
| ---  | --- | --- |
| `spec`  | Keep | Identifies the context wire format version; hosts validate each context by the version it names. |
| `interception_point` | Keep | Identifies the hook interception point; necessary for remote hook execution. |
| `timestamp` | Keep | Identifies when the context was created. |
| `sequence` | Remove | May be known at the harness, but cannot be known at other execution layers. Moreover this is creating a false session, which should not be relied upon. | 
| `agent.id` | Remove | Agent/workload identity must be established through verified tokens, not an identifier asserted in hook context. The existing agent-definition ID is not proof of authenticated identity. |
| `agent.framework` | Remove | The upstream agent framework may be unknown at the hook's execution layer, so it cannot be reliably populated or interpreted across hosts. |
| `agent.name` | Remove | This field doesn't make sense outside the context of an agent harness |
| `agent.version` | Remove | The upstream framework and its version may be unknown at the hook's execution layer, and a version without a framework is ambiguous. |
| `session.id` | Remove | Unlikely to be known at other execution layers, Moreover this is creating a false session, which hook implementors cannot rely upon, since there ar eno clear semantics around session create |
| `session.started_at` | Remove | same issues as session id. | 
|`session.turn` | Remove | same issue as session id. |
| `trace.trace_id`, `trace.span_id` | Keep | Support distributed tracing across execution layers, especially remotely. Correlation IDs are not authentication or authorization evidence. |
|`tenant.id`, `tenant.name` | Remove | Tenant identity belongs to verified token claims, not hook context. A display name is not an authorization identifier. |
|`actor.id`, `actor.kind` | Remove | Caller, user, service, and delegated principal identity belong to verified authentication, not request-supplied context fields. |
| `budgets.tool_call_count`, `budgets.token_count`, `budgets.elapsed_seconds`, `budgets.cost_usd` | remove | This should move to an extension, having these as optional makes it difficult for hook implementors to rely on them consistently|

## Schema Changes

Each `HooksRequest` includes `ContextMetadata`. The following illustrative TypeSpec models reflect the field removals implemented in the draft schema by this PR.

```typespec
model ContextMetadata {
  spec: "agent-hooks/draft";
  timestamp: utcDateTime;
  trace?: {
    trace_id?: string;
    span_id?: string;
  };
}
```

`agent` is no longer defined context metadata. No identity object, credential, role, or claim fields are added to `HooksRequest`:

```typespec
model HooksRequest {
  ...ContextMetadata;
  interception_point: InterceptionPoint;
  extensions?: Extensions;
}
```

## Rationale

Hook context should describe the action and its execution environment, not
assert who is authorized to perform it. Removing authentication and identity
fields avoids duplicating token claims in request metadata or confusing
schema-valid values with verified identity. It also prevents implementers from 
relying on spoofed or unverified identity information.

The Sesssion & Sequence information is being removed because stateless gateways cannot reliably maintain or propagate session state across hook invocations. Additionally there are not well defined session or sequence semantics which will lead to divergent implementations and make these fields unreliable. MCP recently had this issue with sessions as well.

The agent framework and version are removed because a gateway or other intermediary may not know which framework initiated the request or its version. Treating the intermediary itself as the framework would change the fields' meaning between execution layers.

We are removing the Budget fields because we don't have a clear use case to validate these fields as we lead to 1.0. We will revisit adding these fields either to the context or as an extension.

### Options considered

#### A. Keep identity metadata, possibly as advisory hints

Making existing fields optional avoids forcing invented values, but retains
spoofable identifiers that consumers could mistake for authentication evidence.
Logging these hints also creates unnecessary privacy risks.

#### B. Remove authentication and identity from hook context

Leave authenticated identity to verified tokens handled by the host or remote
endpoint's authentication layer. This avoids a second identity representation
in hook context. Deployments remain responsible for authentication and for
making any verified identity available to policies outside this context contract;
this proposal does not define that integration.

### Recommendation (for discussion)

Prefer **B**. Remove `agent.id`, `tenant.*`, and `actor.*` without adding a
replacement identity object or token field. Keep trace identifiers solely as
correlation metadata. Authentication requirements, token formats, and
verification profiles remain outside this proposal; hook context is not an
authentication interface.

### Related decisions (optional)

- [Current draft](../../spec/draft/AGENT-HOOKS-DRAFT.md): sections 1.4
  (trusted host), 4.1 (metadata), 7 and 7.7.5 (remote services and resolver
  responsibility).
- [MCP authorization](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization):
  optional authorization support with conditional requirements built on existing
  standards, and different treatment of HTTP and local STDIO transports.

## Security and privacy

Neither schema validation nor a field's presence proves identity. Agent,
tenant, caller, and user identity, roles, and authorization claims must come
from verified tokens, not context metadata. An authenticated gateway does not
by itself establish an upstream agent or tenant; the authentication layer must
validate the evidence for the identity on which a policy relies.

Do not place authentication tokens or copied identity claims in context metadata
or use extensions as a substitute for verified authentication. Keeping them out
of serialized hook context reduces accidental exposure through logs and records.
Trace IDs MUST NOT be treated as authentication or authorization evidence.

This change does not define a new authentication flow, change the host trust
model, or change hook verdicts and the configured `on_error` behavior.

## Backward compatibility

This is a breaking change as it removes fields from the existing HookRequest. This change should have minimal impact as existing known implementations are omitting these fields or providing junk data when they are required.

Consumers that currently use agent, tenant, or actor fields for authentication
or authorization must use verified token-based identity outside hook context
instead. The draft schemas and generated C# contracts change in this PR;
released `spec/0.1/` and `conformance/0.1/` remain unchanged. The .NET SDK is
migrated here; the other handwritten SDKs remain a follow-up.

Removing `agent.framework` from the required projection changes every draft
`jcs-sha256` context identity. `agent.version` was optional and did not
participate in that projection.

Request schemas remain open, so a legacy `agent` member can still be accepted
as unrecognized data; it has no defined meaning and is excluded from the
identity projection.
