# P-344: Write back the model-facing text of a tool result

- **Status:** Draft
- **Created:** 2026-12-10
- **Author(s):** Liam Crumm (@liamcrumm)
- **PR:** https://github.com/responsibleai/agent-hooks/pull/344

See the [proposal process](README.md) for decision authority and lifecycle.

## Abstract

At `post_tool_call`, a tool has finished but the model has not yet read its
result. [P-183](P-183-hook-specific-type-contracts.md) lets a hook replace
[`tool_result.value`](../../spec/draft/schema/src/agent-context.tsp) with
[`verdict.transform.value`](../../spec/draft/schema/src/hook-responses.tsp).
Because both accept any JSON, a hook cannot tell whether a string is the
complete text the model will read, a display preview, or a diagnostic.

This proposal defines one opt-in contract, `post-tool-model-text/1`: for a
success or error whose entire model-facing content is one plain-text string,
those two slots carry that string and its replacement. The adapter retains the
native result. Neither a provider-specific result object nor a path into it
crosses the hook.

## Specification

### Select the contract before dispatch

In the first **post-0.8** spec version defining this contract, add one
`surface.capabilities` value and one optional binding selector,
`result_profile`. Example declaration fragment (the document's `spec` selects
that version):

```json
{
  "surface": {
    "capabilities": ["model_calls", "tool_calls", "post-tool-model-text/1"]
  },
  "bindings": [
    {
      "id": "redact",
      "kind": "example.redact",
      "at": ["post_tool_call"],
      "result_profile": "post-tool-model-text/1",
      "on_error": "deny"
    }
  ]
}
```

The capability advertises support and does not select a representation on its
own. With no `result_profile`, the existing opaque-value contract applies even
when `tool_result.value` is a string. Listing `post-tool-model-text/1` in
`surface.capabilities` requires `tool_calls` on the surface, mirroring how
`incremental_output` requires `model_calls` (§7.7.4).

A binding carrying `result_profile: "post-tool-model-text/1"` requires
`post-tool-model-text/1` explicitly in `surface.capabilities` in the document
(an omitted `surface` does not satisfy this), `at: ["post_tool_call"]`
explicitly, and effective `on_error: "deny"`. Every binding whose resolved `at`
includes `post_tool_call` must agree on `result_profile`, because one emission
produces one context. When `post_tool_call` bindings select
`post-tool-model-text/1`, the resolved composition must be
`sequential/first_deny`, `sequential/run_all`, or `parallel/strictest` with
resolved `on_transform_conflict: "deny"`. Both `parallel/unanimous` and
`parallel/strictest` with `on_transform_conflict: "approval"` are disallowed,
because v1 does not let an approval over conflicting edits release the original
text. This selector is not a §7.2 composition profile.

In the §7.7.6 loading pipeline, a non-string `result_profile` fails at Step 4
(`declaration_error:invalid_field`). Any consistency violation above (missing
explicit capability, `post-tool-model-text/1` without `tool_calls`, wrong `at`,
effective `on_error: "continue"`, mixed bindings at `post_tool_call`, or a
disallowed composition) fails at Step 5 (`declaration_error:inconsistent`). An
unknown `result_profile` string or a capability the host's code cannot honor
fails at Step 6 (`declaration_error:surface_unsupported`). The resolved
declaration (§7.7.3) preserves `result_profile` on bindings that set it and
omits it otherwise. The loader passes `result_profile` in the §7.7.5 binding
context to the kind resolver, which must confirm that the interceptor explicitly
accepts the profile or refuse at Step 9 (`declaration_error:binding_rejected`);
accepting arbitrary strings does not opt an older hook in. Code registration
enforces the same invariants. Requiring both the post-0.8 `spec` version and
the explicit `surface.capabilities` entry forces older loaders to refuse at the
`spec` or capability gate rather than silently ignoring `result_profile` as an
unknown binding member ([P-193](P-193-host-declaration-spec-versioning.md),
[P-333](P-333-schema-openness.md)).

### Project, decide, then write back

Example request and response, using the draft envelope to illustrate the
proposed profile (not a claim that today's draft implements it):

```json
{
  "spec": "agent-hooks/draft",
  "interception_point": "post_tool_call",
  "timestamp": "2026-12-10T12:00:00Z",
  "tool_call": { "id": "c1", "name": "lookup", "args": {} },
  "tool_result": { "value": "account: 1234", "is_error": false, "duration_ms": 8 }
}
```

```json
{
  "verdict": {
    "decision": "transform",
    "transform": { "value": "account: [redacted]" }
  }
}
```

1. **Read the result the model would actually get.** After native result
   preparation and before conversation insertion, select the single string from
   the host's typed result contract, not by guessing a key in arbitrary JSON.
   Do not truncate, normalize (including Unicode normalization), stringify,
   concatenate parts, or substitute display text. A text preview alongside
   model-visible media is not the whole result. Lone Unicode surrogates fail
   closed as `host_error:context_invalid` (§4.3, §10.2) rather than being
   replaced.
2. **Stage before committing.** Keep the original result bound to this tool
   call. Apply §7 composition to the hook context, including sequential
   fold-through. In enforce mode, only after the final permit, replace the
   native text with the effective string. On `allow`, or a `transform` whose
   string equals the original, keep the original native result intact (the
   record still reflects the combined verdict's decision). Both input and
   replacement strings may be empty. Preserve call linkage, status, error flag,
   duration, ordering, and private metadata; never reconstruct the result from
   the hook response. Reading the committed result as the model must yield
   exactly that string, including on replay. A stale copy in model-visible
   history or an alternate content channel makes the mapping unsupported.
3. **Do not incorporate on failure.** Mixed media, multipart (even two text
   parts), structured values, streams, and ambiguous mappings are unsupported.
   At a selected enforcing emission, deny before hook dispatch with
   `host_error:context_invalid`. A malformed response (such as a missing
   `value`) is `host_error:verdict_invalid`. A base-valid replacement that is
   not a string, or cannot be committed losslessly to the same call, is
   `host_error:transform_invalid`. These host failures are non-liftable denies:
   no partial edit, original-result fallback, or tool re-execution. A final
   deny discards the result (§6.1); the loop may continue with a payload-free
   error, never with the discarded text.

Only `value` is writable. In the profiled transform object, `path`, `tool_call`,
`tool_result`, `is_error`, and `duration_ms` are forbidden, even alongside a
valid `value` (`host_error:verdict_invalid`). Other unknown members are ignored
under §4.5 and are never treated as writes. The §10 identity projection
includes the projected string, not the native result; records carry neither.
In §8 `evaluate_only` mode, the host still refuses to dispatch unsupported
shapes to profiled hooks (recording `host_error:context_invalid` with `null`
identities per §10.3 without blocking or mutating), validates profiled
transforms on supported results, never writes back, and never presents the
outcome as enforcement.

**Optional coverage:** Before emission, a host may route a known unsupported
result type to a separately configured opaque pipeline only if the policy
explicitly allows unevaluated results. Report the profile as unsupported/not
evaluated, not as an allow or redaction, and do not log the result. Deliver
the original intact only if those other controls permit it. Never take that
route after a projection or writeback failure. A required policy must use
enforce mode and block on unsupported results; zero bindings are not an
implicit allow (§7).

## Rationale and compatibility

Passing the native object would disclose host-only state and force policies
to learn a different edit for each runtime. Flattening several parts to one
string has no unique inverse. A Copilot adapter instead retains the finalized
native success or error, projects just its model-facing text, and puts the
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
here. The profile does not depend on P-010 landing. Under
[VERSIONING.md](../../VERSIONING.md), this is an additive MINOR change for
hosts that do not opt in, leaving 0.1, the 0.8 cut, and current SDK behavior
unchanged.

## Conformance and tests

These cases define proposed coverage for the capability, not release vectors
for 0.1 or 0.8. Check both the adapter's retained result and what the next
model call actually receives. Use invented native fixtures with a private
sentinel rather than provider payloads.

| Case | Expected observation |
| --- | --- |
| Allow or replace text with itself (include a newline and decomposed Unicode) | Native result unchanged; exact original text reaches the model. The sentinel never reaches the hook or model. |
| Transform the example; also complete another tool call out of order | Only `c1` changes. Model sees the replacement, not `1234`; all untargeted fields compare equal. |
| Transform an error to `""` | Model sees an empty result for that call; it is still an error. |
| Transform then deny; fail native writeback after a valid transform | Neither original nor staged text reaches conversation history; one tool invocation. Writeback failure reports `host_error:transform_invalid`. |
| Return an object as `value`; omit `value`; return `{"value":"ok","is_error":false}` or `{"value":"ok","path":"$target"}`; return `{"value":"ok","extra":1}` | Respectively `host_error:transform_invalid`, `host_error:verdict_invalid`, `host_error:verdict_invalid` (no native mutation or incorporation), and `"ok"` applied with `extra` ignored per §4.5. |
| Text plus image, two text parts, structured-only result, or lone Unicode surrogate | Required: no dispatch or incorporation (`host_error:context_invalid`). Explicit optional route (known unsupported shapes only, never lone surrogates): no profile dispatch, unsupported reported, other controls still govern the intact result. |
| Capability without selector; old host or unknown profile; unopted hook; mixed bindings, `on_error: continue`, `parallel/unanimous`, or `on_transform_conflict: approval` | Opaque contract; load refusal (`spec_unsupported` or `surface_unsupported`); load refusal (`binding_rejected`); load refusal (`inconsistent`). No shape guessing or silent downgrade. |
| Two sequential transforms; two conflicting parallel edits; evaluate-only transform | Next hook sees the staged text and the last edit reaches the model; conflict blocks; evaluation validates without writing back and leaves native text unchanged. |

[AH-CTK-168](../../conformance/draft/vectors/AH-CTK-168-typed-transform-post-tool.json)
already checks the next model input after a transform;
[AH-CTK-100](../../conformance/draft/vectors/AH-CTK-100-deny-post-tool-non-incorporation.json)
checks non-incorporation on deny. Neither tests a native adapter's round trip.
