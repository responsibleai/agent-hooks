# Schema source and generated output

Edit the TypeSpec files in `src/` and commit them together with their
generated JSON Schemas in `generated/`. JSON Schema Draft 2020-12 remains
the normative artifact; do not edit generated JSON by hand. Frozen
`spec/0.1/` sources and artifacts are unchanged.

`src/main.tsp` imports the sources, whose public roots use `@jsonSchema`.
`@baseUri` in `common.tsp` defines the draft identity base,
and source summaries supply titles. `spec/draft/main.tsp` and
`spec/draft/tspconfig.yaml` compile this source once for every draft output,
including the native `@typespec/json-schema` emitter that writes
`generated/`. One compilation emits all public roots:

- `AgentContext.json` describes the context union.
- Eight `*Request.json` roots validate candidate requests at their hooks.
  Every object is open (§4.5): unknown members validate and receivers ignore
  them. Known members keep their types and required members.
- Eight `*HookResponse.json` roots validate open response envelopes with
  required hook-specific `verdict` and optional namespaced `extensions`.
  Startup and shutdown forbid transforms.
- `ApprovalRequest.json` and `ApprovalResolution.json` are ordinary public
  roots, replacing the former `approval.schema.json` fragments.
- `InterceptionPoint.json`, `InterceptionRecord.json` and
  `HostDeclaration.json` complete the public schema graph.
- `HostErrorReason.json`, `HostWarningReason.json` and
  `DeclarationErrorCode.json` are the machine-readable inventories of
  host-synthesized failures (§11), warnings (§11.1) and declaration refusals
  (§7.7.6, in pipeline order). Each member's cause is its TypeSpec doc
  comment, carried into the generated C#. `VerdictProjection.reason` remains
  an open string because interceptors may supply their own reasons.

Public roots reference each other by schema identity; private dependencies
are emitted in `$defs`. Consumers must register the entire generated set
before resolving roots, rather than expecting self-contained documents.
There is no per-root compilation, synthetic approval model, JSON reordering,
reference rewriting or strict-schema derivation.

The same declarations generate the [draft reference](../REFERENCE.md)
via `pnpm run generate:reference`
at the repository root. Add `@@category(AgentHooks.MyType, Categories.<member>)`
to `spec/scripts/reference.tsp`, not to schema sources. The shared categories
live in `emitters/reference-docs/lib/main.tsp`. Every named project model,
enum, union, and scalar must have a category, including reusable and generic
declarations. Anonymous shapes, concrete template instances, and imported
library types are excluded. `pnpm run check:reference` validates completeness
and detects stale documentation. Only reference generation loads the docs
entrypoint/library; schema compilation and normative JSON Schemas are unaffected.

## Generate and check

Use Node.js 22 or later. From the repository root:

```bash
pnpm install
pnpm generate
node spec/scripts/check-schema-examples.mjs
node --test spec/scripts/schema-openness.test.mjs
pnpm run check:schema:equivalence --old <git-ref>
pnpm run check:schema:equivalence --old <git-ref> --structural-diff
```

`pnpm generate` builds every package under `emitters/`, then the `build`
script of `spec/draft/package.json`: it clears `generated/` (the JSON Schema
emitter never deletes stale files), then runs the native CLI, `tsp compile .`;
nothing parses or transforms emitted JSON.
`tsp compile spec/X.Y --emit @typespec/json-schema` regenerates a released
TypeSpec bundle. The `drift` check runs `pnpm generate`, then
`pnpm check-for-changed-files`, which fails if the working tree has any
changes. Legacy 0.1 artifacts stay committed and are
not regenerated; that bundle has no `main.tsp` to compile.
Equivalence checks map old and native public roots for comparison and include
the draft's actual examples among their mutation seeds.

Use `safeint` for integer-valued fields (matching the §4.3 I-JSON `±(2^53 − 1)`
domain), `float64` for fractional fields,
`JsonObject` (`Record<unknown>`) for open objects and `unknown` for arbitrary
JSON. Do not seal models with `...Record<never>`: every draft object is open
(§4.5). Declare an extensible value set as a named union of its known string
literals plus `string` (`union InputRole { User: "user", System: "system",
External: "external", string, }`) and use it directly (`role: InputRole`), so
unknown values validate; the spec gives each unknown value its fail-safe
meaning. Variant selectors stay closed (§4.5): discriminators reference a
named literal variant (`decision: Decision.Allow`), and there are no catch-all
union arms. `InterceptionPoint` and `Outcome` remain closed enums because they
select variants; `InterceptionPoint` is also needed as an enum by the C#
point-metadata emitter. Non-selector members use the `OpenInterceptionPoint`
wrapper (`InterceptionPoint | string`).
Use native optional-property defaults such as `mode?: Mode = Mode.Enforce`;
validators do not insert defaults unless configured to do so. `@extension`
expresses conditional `allOf` and extension-key `propertyNames` rules that
the type system cannot express.

`path-grammar.abnf` remains hand-maintained. SDK implementations and their
experimental draft mirrors do not change automatically with the spec.
Update draft mirrors only alongside matching SDK behavior changes; mirror
drift remains advisory. See [Contributing](../../../CONTRIBUTING.md#schema-source).

## C# contract generation

`spec/draft/main.tsp` imports this source and drives the experimental,
Rust-independent contracts in `sdk/csharp/src/AgentHooks/Generated/`. From the repository root, run
`pnpm generate` and commit the generated `Generated/Enums.g.cs`, `Generated/Models.g.cs`,
`Generated/Hooks.g.cs`, and `Generated/Points.g.cs` alongside source changes. The emitter clears its output directory
before writing, and CI runs `pnpm generate && pnpm check-for-changed-files` to catch missing, stale,
and untracked generated files. Do not edit the generated C# by hand.
This targets the draft only, not the frozen 0.1 bundle; the managed .NET SDK in `sdk/csharp` builds on these contracts.

`spec/draft/tspconfig.yaml` loads the `@agent-hooks/emitter-csharp` workspace
package. Its `emitters/csharp/src/emitter.tsx` uses `@typespec/emitter-framework` for
TypeSpec context, model/enum declarations, properties, documentation and type
references. Only declarations reachable from `@jsonSchema` roots or hook
operations are emitted; spread-only helpers do not become standalone contracts.
A schema root that only spreads a union variant, such as
`model PreToolCallRequest { ...PreToolCallContext }`, replaces that variant, so
`PreToolCallRequest` implements `IAgentContext`.
`TransformVerdict<PreToolHookTransform>` is named `PreToolTransformVerdict`.
Some declarations get C#-only names (`spec/draft/csharp-names.tsp`) because the TypeSpec name
collides with a common .NET type or is too generic outside the spec, for example
`Trace` → `HookTraceContext` and `Decision` → `VerdictDecision`. Schema and wire names
are unchanged, and `TypeNameCollisionTests` fails on any new `CS0104` ambiguity.
Optional properties map to C# nullable types and are omitted when
null. Optional nullable unions use `Optional<T?>`, and optional `unknown` uses
`Optional<JsonElement>`, so an absent member stays distinct from explicit JSON
null where the wire contract permits it. Optional literal properties validate
their value when present while remaining omittable. Component overrides also
preserve literal wire values, arbitrary JSON, and 64-bit `safeint` integers (`long`). Raw
`@alloy-js/csharp` components supply `I`-prefixed discriminated-union interfaces/converters,
dictionary models and extension-data members not covered by the framework.
`enum-contract.tsx` emits all contract enums, their `{Enum}Extensions` wire helpers
(`ToWire` / `TryParseWire`), and their `{Enum}JsonConverter` types into `Enums.g.cs`,
keeping `Models.g.cs` focused on models and discriminated unions.
`json-components.tsx` shares converter declarations, converter attributes and
dictionary initializers between enum and union emission.
`operation-handler.tsx` maps the logical operations below to methods on
`IInterceptor` and `IApprovalResolver`: hooks use `On<Operation>Async` (for example,
`OnPreToolCallAsync`), while approval uses `ResolveAsync`. Each accepts its typed request and
an optional cancellation token and returns a `Task` of the declared response.
The pairings come from TypeSpec operations; no runtime dispatcher is generated.
`point-metadata.tsx` derives per-point metadata (`InterceptionPointMetadata`,
including its static lookups, and `TransformTarget` in `Points.g.cs`) from
`InterceptionPoint`, `Interceptor`, and each hook's request and response models
by convention—mapping each point to its wire name, request/response schemas and
contract types, and transform target path, failing generation on missing,
duplicate, or ambiguous mappings.
These types preserve wire shapes; they do not replace JSON Schema validation
of specification constraints.
The [C# SDK README](../../../sdk/csharp/README.md)
describes the generated API.

## Python contract generation

`spec/draft/main.tsp` imports this source as the shared compiler entry point.
`spec/draft/tspconfig.yaml` selects the emitter package in `emitters/python/`
and writes versioned output into the standalone pure-Python contracts package,
`sdk/python/packages/agent-hooks-contracts/src/agent_hooks_contract/generated/draft/`.
From the repository root, run `pnpm generate` to build the emitter and compile
the draft, or `pnpm check:generated` to regenerate and check Git drift (requires
the contracts package's Python tooling and Ruff on `PATH`). These types do not
change JSON Schema output, the released 0.1 API, or the SDK's runtime and
packaged schemas. Other generators remain separate until the broader
repository reorganization.

## Logical operations

`src/operations.tsp` describes the request/response pairings from the
[interceptor contract (§7) and approval seam (§9)](../AGENT-HOOKS-DRAFT.md)
as transport-neutral TypeSpec interfaces:

- `Interceptor` has one operation per interception point: `agentStartup`,
  `input`, `preModelCall`, `postModelCall`, `preToolCall`, `postToolCall`,
  `output`, and `agentShutdown`. Each takes its hook-specific request and
  returns the matching hook response envelope.
- `ApprovalResolver.resolve` takes `ApprovalRequest` and returns
  `ApprovalResolution`, including approve, reject, and unresolved outcomes.

These are logical calls from the host, not HTTP endpoints. The generated
interfaces expose the logical calls without changing wire
`interception_point` values.
Transport, authentication, and remote service bindings remain implementation
concerns. The operations add no streaming protocol and do not change the
generated JSON Schemas. Timing, composition, enforcement, approval echo
validation, and failure handling remain governed by the specification.

## Schema identities and releases

Draft identities use
`https://responsibleai.github.io/agent-hooks/schema/draft/<Type>.json`.
These mutable identities intentionally replace the old kebab-case
`.schema.json` paths and approval fragments. Consumers should select native
root names, not rewrite documents to retain the old pointers.

A version cut rewrites the TypeSpec base URI and wire strings along with
the JSON to `schema/vX.Y/` and `agent-hooks/X.Y`. Published release artifacts
are immutable. Pages publishes each JSON file at its `$id`, independently
of its physical filename.

The identity hash's required+conditional projection remains a separate
normative whitelist (§10.1), implemented explicitly in the runtime. Neither
open metadata nor the request schemas' optional fields widen that projection.
