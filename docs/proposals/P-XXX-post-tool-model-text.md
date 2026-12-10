# P-XXX: Write back the model-facing text of a tool result

- **Status:** Draft
- **Created:** 2026-12-10
- **Author(s):** Liam Crumm (@liamcrumm)
- **PR:** Not yet assigned

## Abstract

At `post_tool_call`, a tool has finished but the model has not yet read its
result. [P-183](P-183-hook-specific-type-contracts.md) lets a hook replace
[`tool_result.value`](../../spec/draft/schema/src/agent-context.tsp) with
[`verdict.transform.value`](../../spec/draft/schema/src/hook-responses.tsp).
Both accept any JSON. A hook cannot tell whether a string is the whole text
the model will read, a preview, or a diagnostic.

Propose one opt-in contract, `post-tool-model-text/1`: for a success or error
whose entire model-facing content is one plain-text string, those two slots
carry that string and its replacement. The adapter retains the native result.
Neither a provider-specific result object nor a path into it crosses the hook.

## Specification

### Select the contract before dispatch

In the first **post-0.8** spec version defining this contract, add one
`surface.capabilities` value and one optional binding selector. Example
declaration fragment (the document's `spec` selects that version):

```json
{
  "surface": {"capabilities": ["model_calls", "tool_calls", "post-tool-model-text/1"]},
  "bindings": [{
    "id": "redact", "kind": "example.redact", "at": ["post_tool_call"],
    "result_profile": "post-tool-model-text/1", "on_error": "deny"
  }]
}
```

The capability advertises support; it does not select a representation.
With no selector, the existing opaque-value contract applies even to a string.
A selected binding requires the capability explicitly in the document, exactly
the point shown, and effective `on_error: deny`. All bindings whose resolved
`at` includes that point must agree: one emission has one context. Use a
sequential composition or `parallel/strictest` with conflict set to `deny`;
v1 does not turn conflicting edits into approval of the original. Refuse
inconsistent declarations (`declaration_error:inconsistent`). Refuse an
unsupported capability or profile as `declaration_error:surface_unsupported`.
Pass `result_profile` to the kind resolver. It must confirm the interceptor
accepts it or refuse the binding (`declaration_error:binding_rejected`).
Accepting strings does not opt an old hook in. Code registration checks the same facts.
An older loader must refuse at the spec or capability gate, not silently ignore
the new selector ([P-193](P-193-host-declaration-spec-versioning.md),
[P-333](P-333-schema-openness.md)). This is not a §7.2 composition profile.

### Project, decide, then write back

Example request and response, using the draft envelope to illustrate the
proposed profile (not a claim that today's draft implements it):

```json
{
  "spec": "agent-hooks/draft", "interception_point": "post_tool_call",
  "timestamp": "2026-12-10T12:00:00Z",
  "tool_call": {"id": "c1", "name": "lookup", "args": {}},
  "tool_result": {"value": "account: 1234", "is_error": false, "duration_ms": 8}
}
```

```json
{"verdict":{"decision":"transform","transform":{"value":"account: [redacted]"}}}
```

1. **Read the result the model would actually get.** After native result
   preparation and before conversation insertion, select the single string by
   the host's typed result contract, not by guessing a key. Do not truncate,
   normalize, stringify, concatenate parts or substitute display text. A text
   preview alongside model-visible media is not the whole result.
2. **Stage, don't publish.** Keep the original result bound to this tool call.
   Apply §7 composition to the hook context, including sequential fold-through.
   In enforce mode, only after the final permit, replace the native text with
   the effective string. With no edit, return the original intact. The string
   may be empty. Preserve call linkage, status, error flag, duration, ordering
   and private metadata; never reconstruct the result from the hook response.
   Reading the committed result as the model must yield exactly that string,
   including on replay. A stale copy in model-visible history or an alternate
   content channel makes the mapping unsupported.
3. **Do not incorporate on failure.** Mixed media, multipart (even two text
   parts), structured values, streams and ambiguous mappings are unsupported.
   At a selected enforcing emission, deny before hook dispatch with
   `host_error:context_invalid`. A malformed response (e.g. missing `value`)
   is `host_error:verdict_invalid`. A base-valid replacement that is not a
   string, or cannot be committed losslessly to the same call, is
   `host_error:transform_invalid`. These host failures are non-liftable denies:
   no partial edit, original-result fallback or tool re-execution. A final
   deny discards the result (§6.1); the loop may continue with a payload-free
   error, never with the discarded text.

Only `value` is writable. In the profiled transform object, `path`, `tool_call`,
`tool_result`, `is_error` and `duration_ms` are forbidden, even alongside a
valid `value` (`host_error:verdict_invalid`). Unknown members are ignored
under §4.5, never treated as writes. The §10 identity projection includes
the string, not the native result. Records carry neither.
§8 `evaluate_only` never writes back and is not enforcement.

**Optional coverage:** Before emission, a host may route a known unsupported
result type to a separately configured opaque pipeline only if the policy
explicitly allows unevaluated results. Report the profile as unsupported/not
evaluated, not as an allow or redaction; do not log the result. Pass it intact
only if the other controls permit it unchanged. Never take that route after
a projection or writeback failure. A required policy must use enforce mode
and block on unsupported results; zero bindings are not an implicit allow (§7).

## Rationale and compatibility

Passing the native object would disclose host-only state and force policies
to learn a different edit for each runtime. Flattening several parts to one
string has no unique inverse. A Copilot adapter instead retains the finalized
native success or error, projects just its model-facing text and puts the
effective text back before appending the tool message. This does not prescribe
its callback or model-provider wire format.

[P-010](https://github.com/responsibleai/agent-hooks/pull/168) proposes a
model-message projection, not a second tool writeback. Under that proposal
the next model request would contain this part in a `tool` message:

```json
{"type":"tool_result","call_id":"c1","name":"lookup","is_error":false,"content":[{"type":"text","text":"account: [redacted]"}]}
```

The call ID and error flag come from the original call and result. Neither
`post_model_call.response` nor the provider's `format` or `ext` is a target
here. The profile does not depend on P-010 landing. It is additive for hosts
that do not opt in; no change to 0.1, the 0.8 cut, or current SDK behavior.

## Conformance and tests

Proposed cases for the capability, not new release vectors. Check both the
adapter's retained result and what the next model call actually receives.
Use invented native fixtures with a private sentinel, not provider payloads.

| Case | Expected observation |
| --- | --- |
| Allow or replace text with itself (include a newline and decomposed Unicode) | Native result unchanged; exact original text reaches the model. The sentinel never reaches the hook or model. |
| Transform the example; also complete another tool call out of order | Only `c1` changes. Model sees the replacement, not `1234`; all untargeted fields compare equal. |
| Transform an error to `""` | Model sees an empty result for that call; it is still an error. |
| Transform then deny; fail native writeback after a valid transform | Neither original nor staged text reaches conversation history; one tool invocation. Writeback failure reports `host_error:transform_invalid`. |
| Return an object as `value`; omit `value`; return `{"value":"ok","is_error":false}` | Respectively transform-invalid, verdict-invalid, verdict-invalid. No native mutation or incorporation. |
| Text plus image, two text parts, or structured-only result | Required: no dispatch or incorporation. Explicit optional route: no profile dispatch, unsupported reported, other controls still govern the intact result. |
| Capability without selector; old host or hook with selector; mixed bindings | Opaque contract; load refusal; load refusal. No shape guessing or downgrade. |
| Two sequential transforms; two conflicting parallel edits; evaluate-only transform | Next hook sees the staged text and the last edit reaches the model; conflict blocks; evaluation leaves native text unchanged. |

[AH-CTK-168](../../conformance/draft/vectors/AH-CTK-168-typed-transform-post-tool.json)
already checks the next model input after a transform;
[AH-CTK-100](../../conformance/draft/vectors/AH-CTK-100-deny-post-tool-non-incorporation.json)
checks non-incorporation on deny. Neither tests a native adapter's round trip.
