# Writing a CTK runner

The .NET SDK implements the assertion and scripting engine in
`sdk/csharp/src/AgentHooks.Conformance/CtkEngine.cs`.
Its logical surface has four functions:

| Function | Purpose |
| --- | --- |
| `ctk_should_skip(vector, caps)` | Capability check; returns `null` or a skip-reason string |
| `ctk_scripted_intercept(rules, ctx)` | Evaluate `interceptor_script` against a context; returns a verdict |
| `ctk_scripted_resolve(rules, ctx, identity)` | Evaluate `approval_script`; returns `{outcome, context_identity, verdict?}` |
| `ctk_assert(vector, recorded, run_record)` | Run all `expect` assertions; returns `{id, title, part, status, failures}` |

The host declaration parts (§7.7.9) also need the declaration loader;
in .NET that is `HookEmitter.FromDeclaration` (and
`HookEmitter.ValidateDeclaration`) against a `HostRegistry`, which runs
steps 2 to 10 of §7.7.6 and returns the resolved declaration or throws a
`DeclarationException` carrying the `declaration_error:*` code and
JSON-pointer findings.

The flow below is the reference algorithm for a runner. The .NET
runner, `sdk/csharp/src/AgentHooks.Conformance/Runner.cs`, follows it
with one difference: it builds the emitter itself (from the vector's
fields, or from its host declaration through the loader) and passes it
to `IHarness.RunAsync`, so steps 3 and 3b need no harness setup method.
It runs under the draft only, the one version the .NET SDK supports, and
the advisory `draft-tests` job runs it. A runner under a released
version keeps draft-only vectors out of the run; binding tests to a
draft revision is #188.

```
for each vector file in conformance/{bundle_for(harness.spec)}/vectors/*.json:
  1.  skip = ctk_should_skip(vector, harness.capabilities)
      if skip: yield {status:"skip", detail:skip}; continue

  2.  recorded = []
      interceptor = ctx => {
        recorded.push(deep_copy(ctx))                    # per-language
        return ctk_scripted_intercept(vector.interceptor_script, ctx)
      }
      resolver = req =>
        ctk_scripted_resolve(vector.approval_script, req.context, req.context_identity)

  3.  harness.setup(vector.scenario, interceptors,
                    vector.approval_script?.length ? resolver : null,   # [] registers NO resolver
                    vector.mode ?? "enforce",
                    vector.composition ?? sequential/first_deny+stop,   # §7.2
                    "identity_provider" in vector ? vector.identity_provider : "jcs-sha256")  # §10.1

  3b. if "host_declaration" in vector:                                # §7.7.9, see HARNESS.md
        registry = ctk registry over harness.host_surface()           # ctk.scripted; ctk.managed is draft-only
        paths_equivalent = resolve the document from value, JSON,     #   ctk-fault, ctk-scripted, ctk-redact
                           a temp file and the builder; compare
        load = harness.setup_declared(setup, vector.host_declaration, registry)
        if load refused: rr = {outcome:"error", load:{outcome:"refused", class, paths_equivalent}}
                         harness.teardown(); go to 5
      else: harness.setup(...) as in 3

  4.  try:  rr = harness.run()
      except e: yield {status:"fail", failures:["harness.run raised: "+e]}; continue
      finally: harness.teardown()
      if "host_declaration" in vector: rr.load = {outcome:"accepted", paths_equivalent}

  5.  yield ctk_assert(vector, recorded,
                       {outcome:rr.outcome, final_output:rr.final_output,
                        tool_invocations:rr.tool_invocations, error:rr.error,
                        host_messages:rr.host_messages, # when required by the selected suite
                        identities:rr.identities,      # (input, enforced) per emission
                        records:rr.records,            # wire-shaped §10.3 records
                        postures:{                     # harness *declarations* (§13.1),
                          tool_seam_host_error:        # not observed behavior — they
                            harness.tool_seam_host_error  # select run_outcome_by_posture
                              ?? "continue"}})            # (HARNESS.md "Postures")
```

## The conformance report (§13.1)

Group the yielded results by each vector's `part` tag
(`composition/parallel_strictest`, `approval_seam`,
`identity_provider`, …) and list pass/fail/skip per part: that grouping
**is** the conformance report a claim attaches (see
[`CLAIMS.md`](CLAIMS.md)). Skips must show their reason (a missing
capability such as `int64_json` is honest surface, not a failure).

The .NET runner loads the draft suite from `conformance/draft/vectors/`;
no in-tree SDK runs the released `conformance/0.1/` suite at present,
though repository CI still validates it against its schemas. The
advisory `draft-tests` job runs every vector in `conformance/draft/`
under the draft, including IDs also present in the released suite.
A report function takes the specification version the claim names and
the results, returns the parts in name order with their counts and
totals, and refuses `agent-hooks/draft` because the draft is not a
released conformance claim. The .NET runner returns per-vector
`VectorResult`s and does not ship a report function yet.

The `IHarness` interface is documented in [`HARNESS.md`](HARNESS.md).
The .NET SDK ships this runner in `sdk/csharp/src/AgentHooks.Conformance/`;
its `ReferenceHarness.cs` is the self-test harness.
