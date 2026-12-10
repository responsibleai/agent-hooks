# Changelog

User-visible changes, in two kinds of section: a specification
version ("Specification X.Y", one per `spec/<X.Y>/` folder) and an SDK
release (one per root tag). Versioning rules: [VERSIONING.md](VERSIONING.md).

## Unreleased SDK (next tag v0.1.0-beta.4)

- Rust: `draft_pre_tool_verdict_from_json` decodes the draft's
  `PreToolHookResponse` envelope for an in-process interceptor. A transform
  replaces the complete arguments object. The 0.1 wire format is unchanged.

- C#: remove the JsonSchema.Net runtime dependency. Wire validation now checks
  payloads against the generated contracts, using constraint attributes emitted
  from the draft TypeSpec.

- Breaking (C#): all public SDK types now live in the single
  `ResponsibleAI.AgentHooks` namespace, and generated contracts are compiled
  into `ResponsibleAI.AgentHooks.dll` instead of separate `AgentHooks.dll` and
  `AgentHooks.Contracts.dll` assemblies.
  Replace prior `using AgentHooks;` and contracts imports with
  `using ResponsibleAI.AgentHooks;`, remove `Draft.` prefixes, and recompile.
  If a host type still conflicts with an application import, use a `using`
  alias or qualify it (for example,
  `using AgentHost = global::ResponsibleAI.AgentHooks.HostInfo;`).
- Breaking (C#): give generic generated types domain-specific names. Agent
  loop: `Input` → `AgentInput`, `InputRole` → `AgentInputRole`, `Output` →
  `AgentOutput`, `OutputRequest` → `AgentOutputRequest`, `Summary` →
  `AgentShutdownSummary`. Model call: `Message` → `ModelMessage`, `Model` →
  `ModelInfo`, `Response` → `ModelResponse`, `Usage` → `TokenUsage`. Verdict:
  `Decision` → `VerdictDecision`, `Warning` → `VerdictWarning`. Declaration and
  approval: `Mode` → `EnforcementMode`, `Binding` → `InterceptorBinding`,
  `Capability` → `SurfaceCapability`, `ISurface` → `IHostSurface`, `Outcome` →
  `ApprovalOutcome`. Generated `*Extensions` classes follow. JSON names and
  schema names are unchanged.
- Breaking (C#): rename generated types whose names collided with common .NET
  types (`CS0104`): `Host` → `HostInfo`, `Trace` → `HookTraceContext`, `Evidence` →
  `VerdictEvidence`, `Configuration` → `HostConfiguration`, `Extensions` →
  `ExtensionData`, and `InputRequest` → `AgentInputRequest`. Update type
  references and recompile; JSON names and schema names are unchanged. These
  names avoid conflicts with common framework imports; for any remaining name
  conflict, use a `using` alias or a `global::ResponsibleAI.AgentHooks.TypeName`
  reference.
- Breaking (C#): rename `Jcs` to `JsonCanonicalizer`, `ContractSerializer`
  to `HookSerializer`, and `IApprovalResolver.OnResolveAsync` to `ResolveAsync`.
  Metadata lookups move from `InterceptionPoints` onto `InterceptionPointMetadata`.
  `HostErrors` is now internal; use generated `HostErrorReason` /
  `HostWarningReason` values and `ToWire()` for string reasons. Update callers
  and recompile; wire values and behavior are unchanged.
- Breaking (C#): generated union interfaces now use the `I` prefix:
  `IAgentContext`, `ISurface`, `IApprovalResolution`, `INonTransformVerdict`,
  and the six `I*HookResponseVerdict` interfaces. Update type references and
  recompile; JSON names, discriminators, and schema names are unchanged.
- Breaking (C#): `HookEmitter.Declaration` is now `GetDeclaration()`, since
  each call deserializes a fresh copy; `HookVerdict.Raw` is now an immutable
  `JsonElement` snapshot instead of a mutable `JsonObject`.
- Breaking (C#): `HostRegistry.AddKindAsync` / `AddHookKindAsync` are now
  `AddKind` / `AddHookKind` overloads taking a `(binding, ct)` factory; the
  methods themselves are synchronous, so the `Async` suffix was misleading.
- Breaking (C#): the draft context no longer carries `sequence`, `session`,
  or `agent.id` ([P-270](docs/proposals/P-270-hooks-required-context.md)).
  `HookEmitter.RecordHostFailure(point, detail, timestamp)` drops its
  `sessionId` and `sequence` parameters, and records no longer carry them.
- Breaking (C#, binary only): `HookEmitter.SpecVersion` and
  `Jcs.ProviderName` are now static read-only properties instead of
  `const` fields, so assemblies compiled against one SDK version no longer
  inline a stale value. Recompile dependents; source is unchanged unless the
  value was used where a constant is required (`case`, attribute argument,
  default parameter value).

- C#: hook authoring at all eight points generated from the spec. Each
  generated response type has `Allow()`, `Deny(reason, message?)` and, where
  the point transforms, a whole-target `Transform<Member>` factory, e.g.
  `PreToolHookResponse.TransformArgs(args)`. `IInterceptor` now composes
  generated per-point interfaces (`IPreToolCallHook`, …), and
  `HookEmitterBuilder.AddHook(hook, options)` binds each one a class
  implements. Adapted from #202 with `Task<T>` handlers and constructible
  generated requests instead of public test factories.

- Breaking (C#): the .NET SDK is rebuilt as a draft-only managed SDK with
  generated contracts compiled into the `ResponsibleAI.AgentHooks` assembly, shipped inside
  the single `ResponsibleAI.AgentHooks` package; no Rust/FFI or native assets remain.
  `HookEmitter.CreateBuilder()` binds typed per-point handlers
  (`OnPreToolCall`, ...) or `IHookInterceptor`s with per-binding
  `BindingOptions` (name, `on_error`, timeout); `HookEmitter.FromDeclaration`
  loads draft host declarations against a `HostRegistry`. `EmitAsync<TRequest>`
  returns the effective typed request, wire verdict and generated
  `InterceptionRecord`; records go to a sink callback. The 0.1 API (`Spec`,
  `InterceptionEmitter`, `Verdict`, `AgentContextBuilder`, `DraftHandlers`,
  record buffering) is removed.

Spec: 0.1 and draft. The Rust, Python, TypeScript, and Go SDKs support
both specification versions side by side (the C# SDK above is
draft-only): `SUPPORTED_SPEC_VERSIONS` is `["0.1", "draft"]` in the
Rust, Python, TypeScript, and Go cores (`SupportedSpecVersions` in Go),
with the wire strings `SPEC_VERSION_0_1` (`agent-hooks/0.1`) and
`SPEC_VERSION_DRAFT` (`agent-hooks/draft`; `SpecVersion01` and
`SpecVersionDraft` in Go). The version a context or a document names
selects the rules it is checked by: the envelope, the strict per-point
check, the identity rules, the reserved reasons (`host_warning:*` under
the draft only), the declaration errors and the declaration contracts a
loader accepts (1.0 under 0.1; 1.0 and 1.1 under the draft). An unknown
version is refused as before.

- Breaking C# API change: TypeSpec date-time scalars now generate as
  `DateTimeOffset` in draft contracts, and `InterceptionRecord.Timestamp`
  is `DateTimeOffset?` rather than `string?`. UTC wire timestamps remain
  serialized with `Z`.

- Breaking SDK API change: the context builder requires the spec
  version; hosts pass `agent-hooks/0.1` or `agent-hooks/draft`. The
  emitter takes the same required first argument, or runs the version
  its host declaration names (the document's `spec` member is now
  required). There is no default. A context of another version than
  the emitter's is refused as `host_error:context_invalid`;
  `on_error: continue` is accepted only under the draft. Signatures:
  Rust `AgentContextBuilder::new(spec, agent_id, framework, session_id)`
  and `InterceptionEmitter::new(spec, mode, resolver)` with a
  `SpecVersion`; TypeScript
  `new AgentContextBuilder({ spec, agentId, framework, sessionId })` and
  `new InterceptionEmitter(spec, mode?, resolver?, timeoutMs?)`; Python
  `AgentContextBuilder(spec=..., agent_id=..., framework=..., session_id=...)`
  and `InterceptionEmitter(spec=..., ...)`; .NET
  `new AgentContextBuilder(spec, agentId, framework, sessionId)` and
  `new InterceptionEmitter(spec, mode, resolver, timeout)`; Go
  `NewAgentContextBuilder(spec, agentID, framework, sessionID)` and
  `NewInterceptionEmitter(spec, mode, resolver)`. The declaration
  builder takes the version too and fills the contract version from it
  (1.0 under 0.1, 1.1 under the draft).
- A host declaration document must name its spec version; documents
  written for 0.1 without `spec` are refused and need one line added
  (`"spec": "agent-hooks/0.1"`). The 0.1 text made the member
  optional; the SDKs require it under both versions by decision, since
  they now carry two versions (VERSIONING.md).
- The gating tests run against the released 0.1 suite, including
  `AH-CTK-156` and `AH-CTK-158`. The other vectors from `AH-CTK-144`
  to `AH-CTK-160` are draft-only and carry `introduced_in: draft`.
  The full draft suite and the SDK tests that read draft-only spec
  files run in the advisory `draft-tests` job. A harness names
  the version it builds under (`spec`), the runner skips a draft-only
  vector under a released version with `draft-only vector; see #188`,
  and the reference harnesses take the version in their constructor
  (the pytest plugin's reference run needs `--agent-hooks-spec`). The
  golden fixtures and the reference declarations are 0.1 documents
  again. Binding tests to a draft revision is #188.
- Every CTK runner has the per-part conformance report as a function
  (`conformance_report` in Rust and Python, `conformanceReport` in
  TypeScript, `Runner.Report` in .NET, `Report` in Go). It takes the
  specification version the claim names and refuses `agent-hooks/draft`
  with one line: the vectors under `conformance/` are the working test
  set for the next version, and no claim names the draft. The Python
  and .NET vector results gain `part`.
- `SPEC_VERSION` and the FFI's `ah_spec_version()` are gone; the FFI
  gates take the version first (`ah_validate_verdict(spec, json)`,
  `ah_normalize_interceptor_response`, `ah_compose_aggregate`,
  `ah_managed_outcome`), and the wrappers' verdict, response and
  aggregate functions take it as their last argument. The Rust core's
  `declaration_versions()` JSON gains `spec_supported` and `by_spec`
  (the contract versions each specification version accepts), which
  the wrapper tests pin their constants to.
- Windows x64 FFI/NuGet builds use a pinned nightly Rust compiler and rebuild
  the standard library with strong stack protection. CI and release builds
  require matching-PDB BinSkim BA2014 and CFG passes for the exact DLL.
  Other SDK toolchains and non-Windows builds are unchanged.

- .NET SDK: additive public API for the posture: `OnError`,
  `BindOptions.OnError`, `BindingContext.OnError` with the previous
  constructors and `Deconstruct` kept as forwarding overloads,
  `ControlFailureNotice` and the emitter's control-failure notifier,
  and the managed-interceptor outcome type. `Declaration.Version` is
  now `agent-hooks-declaration/1.1`; it is a compile-time constant, so
  an assembly built against 0.1.0-beta.3 keeps `1.0` inlined and still
  loads. `PublicApi.approved.txt` records the additions.
- Conformance: vectors AH-CTK-144 to AH-CTK-159 pin timeout, raise
  and invalid verdict under `continue` (allow, warning,
  `substituted_for`, principal message) and under explicit `deny`,
  cancellation and approval-resolver failure under `continue` (still
  deny), the document default inherited and overridden per binding,
  a `run_all` emission where another binding's deny still wins, a
  1.0 document loading unchanged, and the refusals for a higher
  minor, a bad `on_error` value and `on_error` under 1.0. The CTK
  registry gains the kind `ctk.managed`, the scripted interceptor
  registered through the managed-interceptor path; `ctk.scripted`
  stays a standard registration under the emitter's timer. The vector
  grammar gains the faults `hang` and `cancel`,
  `expect.host_messages_must_contain`, and `RunRecord.host_messages`;
  a vector document validates against the schema of the version it
  writes. Claims gain the `on_error: continue` disclosure. Additive.

## Unreleased specification

- Proposed required-context reduction
  ([P-270](docs/proposals/P-270-hooks-required-context.md), Draft): the
  draft context requires only `spec`, `timestamp`, and
  `interception_point`. It removes `sequence`, `session.*`, `agent.*`,
  `tenant.*`, `actor.*`, and `budgets.*`; records drop
  `session_id` and `sequence`, so draft `jcs-sha256` context identities
  change. Authenticated identity comes from verified tokens outside hook
  context. Released 0.1 is unchanged.
- Proposed host declaration redesign
  ([P-193](docs/proposals/P-193-host-declaration-spec-versioning.md),
  Draft): the draft uses `spec` as its
  sole format selector, publishes one declaration schema, removes
  `surface.declaration_versions`, and drops record declaration stamping.
  Released 0.1 is unchanged. SDK/CTK implementation remains deferred;
  the draft schemas and normative text are not a runtime support claim.
- Records no longer carry `declaration` (§7.7.8), so a record no longer
  distinguishes a file-configured emitter from a code-configured one.
  `spec` still identifies the record's contract. Configuration origin is
  visible only through the RECOMMENDED load-time log of the spec version,
  document `id` and `jcs-sha256` digest, outside the record stream.

The draft, `spec/draft/AGENT-HOOKS-DRAFT.md`, holds these changes since
0.1. The next release number depends on the accepted changes, including
this breaking proposal. The draft is the
version `draft`, wire string `agent-hooks/draft`; it changes without
notice and is never claimed. The SDKs implement the preceding draft
beside 0.1; the declaration redesign above is not yet implemented.

- The draft's wire string is `agent-hooks/draft` (§4.1): the context
  schema pins `spec` to that constant, and every draft example, the
  conformance vectors, the golden fixtures and the reference
  declarations carry it. The host declaration's `spec` member is
  REQUIRED (§7.7.3, §7.7.6): a document names the specification
  version it is written for, and the loader reads it by that version's
  rules. The proposed draft removes the independent declaration selector;
  a missing or unknown spec is `declaration_error:spec_unsupported`.
- Spec §7.7.4 (draft) states that `incremental_output` requires both
  model points and `model_calls`, not only `buffered_output: false`:
  incremental mediation happens at `post_model_call` (§12.1). The §7.7.6
  consistency step lists the rule. The Rust loader refuses a document
  that names `incremental_output` without `model_calls` as
  `declaration_error:inconsistent`, and a host surface that names it
  without both model points as `declaration_error:surface_unsupported`.
  The other SDKs load through the Rust core and inherit both findings.
  Vector `AH-CTK-160` pins the refusal, and a Rust test loads every
  draft host declaration example through the loader; it found two draft
  examples whose stated profile set did not admit the default
  `on_approval`, now fixed by stating the composition.
- Spec §6.3.1 adds one failure posture knob, `on_error`, with the
  values `deny` (the default) and `continue`. It covers the three
  interceptor failures of §6.3 (raise or panic, timeout, invalid
  verdict) and nothing else: context, cancellation, transform,
  approval and `no_interceptor` failures and an explicit deny stay
  fail closed with no knob. Under `continue` the host substitutes, in
  the failing slot, an allow carrying the warning
  `host_warning:control_failed` with the message
  `<binding id>: <host_error reason>; host continued`; the warning
  joins the §7.3 union, `target` is unchanged, and the host tells the
  principal (the user in an interactive session, otherwise the agent)
  that the control failed and the host continued. Host code does not
  change the default; the posture is set in the declaration or at
  registration and a host running under it states `on_error:
  continue` in its §13.3 claim. §7 adds timeout ownership: an
  interceptor that runs external work may own its deadline through
  the new managed-interceptor outcome type (`verdict`, `timeout`,
  `cancelled`, `failed`); it receives the resolved bound, cleans up
  before it reports `timeout`, and a `cancelled` outcome is never a
  timeout and never continues.
- Host declaration (`spec/draft/schema/generated/host-declaration.schema.json`): the binding
  envelope gains the OPTIONAL member `on_error` and `configuration`
  gains `failure.on_error`, the document default bindings inherit.
  The proposed resolved form fills `on_error` on every binding and
  `failure.on_error` for every draft document. The SDK implementation
  still uses declaration contracts 1.0 and 1.1. Sealing covers the
  failure posture in both designs.
- Interception record (§10.3, `spec/draft/schema/generated/interception-record.schema.json`):
  the per-verdict summary gains `substituted_for`, present iff the
  slot is the substituted allow, carrying the `host_error:*` reason
  the deny would have had; `verdicts` is required on any record where
  a substitution happened. `decided_by` follows the pure-allow rule
  for a substituted allow.
- New closed file `spec/draft/reserved-warnings.json` (§11.1), first entry
  `host_warning:control_failed`. Interceptors MUST NOT emit
  `host_warning:*` warning reasons; the §5 gate and
  `spec/draft/schema/generated/verdict.schema.json` reject them as
  `host_error:verdict_invalid`.
- Schema source and generated output: the draft's JSON Schemas are
  generated from TypeScript under `spec/draft/schema/src/` into
  `spec/draft/schema/generated/`, with the per-point context schemas in
  `strict-contexts/`, and carry `$id` values under `schema/draft/`.
  0.1 keeps its schemas flat under `spec/0.1/schema/` with `$id` values
  under `schema/v0.1/`.
- Standalone JSON examples for every schema under
  `spec/draft/schema/examples/<Type>/`, validated against the draft's
  own schemas in CI.

## Specification 0.1 — 2026-10-22

- The first released specification: the text the SDKs shipped against
  at the `v0.1.0-beta.3` tag, read into `spec/0.1/AGENT-HOOKS-0.1.md`
  unchanged except for its header line, which says Released, version
  `0.1`, 2026-10-22. Wire string `agent-hooks/0.1`; host declaration
  contract `agent-hooks-declaration/1.0`. The bundle has the draft's
  layout: `schema/src/` is the draft source with everything after 0.1
  removed, `schema/generated/` is generated from it with `$id` values
  under `schema/v0.1/` and is instance-equivalent to the tag's
  hand-written schemas (0 disagreements over 316,605 instances), and
  `schema/examples/` holds the 34 draft examples that validate against
  it. The tag `spec/0.1` marks the commit that merged the folder. The
  folder is frozen; later changes are in the draft.

## 0.1.0-beta.3 — 2026-10-22 — tag `v0.1.0-beta.3`

- Repository Windows MSVC builds enable Control Flow Guard (CFG).
  CI and release gates validate CFG metadata in the Windows x64 native DLL;
  the NuGet gate also verifies that the packaged DLL matches the staged DLL.

- Spec §5.5 (adopted under P-006, Decided 2026-10-15) adds an optional hosted/cross-process
  `InterceptorResponse` envelope:
  `{verdict, extensions?}`. Canonical `Verdict`, in-process interceptor
  signatures, composition and records are unchanged. The envelope root is closed,
  extensions use the existing namespace grammar and the complete extensions object
  is bounded at 64 KiB canonical JSON. Provider receipts live under
  `extensions.<provider>.receipt`; a dedicated root `receipt` is rejected.
- Rust, Python, TypeScript, .NET and Go implement `InterceptorResponse` plus a normalizing
  parser that accepts either a bare Verdict or the envelope. The Rust core remains the
  source of truth through PyO3, napi-rs and the C ABI. Shared fixtures pin namespaced provider receipts,
  multiple providers, strict root members, duplicate
  rejection, I-JSON integers and exact metadata bounds. SDK tests expand the shared
  boundary descriptors into extensions at and above 64 KiB. Empty receipts and safe
  receipt numbers round-trip; omitted transform values are treated as null.
- New schema `spec/schema/generated/interceptor-response.schema.json`; Python's vendored schema
  copy is kept in sync. The .NET public API snapshot includes the additive response
  type and parser overloads.
- The strict Verdict gate now rejects unknown root/nested members and duplicate JSON
  members, matching the response gate and the closed Verdict schema. Both gates reject
  excessive nesting; response metadata rejects unsafe integer literals. Existing
  transform-value validation and its error reasons are unchanged. Invalid result JSON
  maps to `host_error:verdict_invalid`.

- Repository: every source file now starts with the standard Microsoft
  open source header, `Copyright (c) Microsoft. All rights reserved.`,
  in the language's comment style, and CI enforces it: ruff's CPY001
  for Python, IDE0073 through `dotnet format` for .NET, and
  `scripts/check-file-headers.py` over every source file in the lint
  job. The old two-line `Microsoft Corporation` / `Licensed under the
  MIT License` block is gone. The root gains `CODE_OF_CONDUCT.md` and
  `SUPPORT.md`, and the Python and NuGet package metadata name
  Microsoft as the author. The license itself is unchanged (MIT,
  `Copyright (c) Microsoft Corporation.`).

- .NET SDK: `InterceptionEmitter.Register(IInterceptor, string?)` and the
  sixteen-parameter `InterceptionRecord` constructor and `Deconstruct`
  are back as forwarding overloads. 0.1.0-beta.2 added optional
  parameters to both, which compiles against old source but breaks
  assemblies built against 0.1.0-alpha.5 (`MissingMethodException` at
  run time; the published Microsoft.Agents.AI.AgentHooks package hit
  this). A test now pins the assembly's public surface in
  `sdk/dotnet/test/AgentHooks.Tests/PublicApi.approved.txt`, so a
  signature change has to update that file on purpose.

- Release workflow: every npm package publishes under `latest`,
  pre-releases included, and a pre-release also gets a channel tag
  (`alpha`, `beta`, `rc` or `next`) from the workflow. The by-hand
  `latest` move is gone; the channel tag needs "Allow npm dist-tag"
  on each package's trusted publisher once (RELEASING.md). Install
  docs drop `@alpha`.
- Host declaration (spec §7.7.6): an integer token above 2^53 - 1
  anywhere in the document, binding `config` values included, is now
  refused at load as `declaration_error:invalid_field` at the token's
  JSON pointer. Such a document loaded before, but its resolved form
  had no RFC 8785 canonical form: `canonical_json()` raised in .NET,
  Go and Python and the Rust path wrote the integer verbatim. One rule
  now covers the whole document and matches the `records.max_buffered`
  bound. Vectors AH-CTK-142 (2^53 - 1 inside `config`, loads) and
  AH-CTK-143 (2^53 inside `config`, refused) pin both sides. Additive.

## 0.1.0-beta.2 — 2026-10-13 — tag `v0.1.0-beta.2`

- First tag that accepts the host declaration document. This
  release carries spec §7.7 (contract `agent-hooks-declaration/1.0`,
  the loader in all five SDKs, vectors AH-CTK-120 to AH-CTK-141), the
  `records.max_buffered` bound, the rewritten README and the
  implementer guide `docs/IMPLEMENTING.md`. The row for the tag is in
  `spec/DECLARATION-VERSIONS.md`. The wire contract stays
  `agent-hooks/0.1` and the spec stage stays `0.1.0-beta`.
- Host declaration (spec §7.7.3): `records.max_buffered` is now bounded
  at 9007199254740991 (2^53 - 1), the largest integer RFC 8785
  canonical JSON accepts, so the record bound always canonicalises.
  A larger value is refused as
  `declaration_error:invalid_field` at
  `/configuration/records/max_buffered`. The schema gains `maximum`;
  vectors AH-CTK-140 (at the bound) and AH-CTK-141 (above it) pin
  both sides. Additive.
- Docs: README rewritten around the contract, the three construction
  paths and the host declaration (`agent-hooks-declaration/1.0`, with
  the version table at `spec/DECLARATION-VERSIONS.md`); the extraction
  note and the contract diagram removed. New `docs/IMPLEMENTING.md`
  for harness and gateway maintainers: wire contract versus host
  configuration, the declaration document, the surface and the claim,
  host obligations per point, what fails closed, and how to run the
  CTK. `docs/PRODUCTION.md` names the declaration members behind its
  rows. No spec or library change; one test pins the README example.
- Host declaration document (spec §7.7): a versioned JSON contract,
  `agent-hooks-declaration/1.0`, for host configuration, declared
  surface and interceptor bindings, with one loader behind file, JSON
  and code construction and eleven fail-closed refusal classes
  (`declaration_error:*`, inventoried in `spec/declaration-errors.json`).
  The binding model is open: a kind string plus a kind-specific config,
  resolved by code the host registers. Records gain an optional
  `declaration` member and per-point binding semantics for
  `interceptors_registered`, `verdicts[]` and `decided_by`. New schema
  `spec/schema/generated/host-declaration-1.0.schema.json`, new capability
  `host_declaration`, vectors AH-CTK-120 to AH-CTK-139 and the golden
  file `conformance/golden/declaration.json`. The Rust core implements
  the loader (`HostDeclaration`, `HostRegistry`, `HostSurface`,
  `InterceptionEmitter::from_declaration*`), the FFI gains
  `ah_declaration_versions` and `ah_declaration_resolve`, and the Rust
  reference harness builds every emitter through the loader. The
  contract version is tracked in `spec/DECLARATION-VERSIONS.md`.
  Wire version agent-hooks/0.1 unchanged. Additive.
- Python SDK: the host declaration loader. `HostDeclaration`,
  `HostRegistry`, `HostSurface`, `DeclarationError` and
  `InterceptionEmitter.from_declaration`, `from_declaration_path`,
  `from_declaration_json` and `from_declaration_value`; kind resolvers
  are Python callables; `register` takes `at` for per-point bindings;
  a declaration-built emitter is sealed (`EmitterSealed`). The
  reference harness declares `host_declaration` and builds every
  emitter through the loader, so the Python CTK runs AH-CTK-120 to
  AH-CTK-139. `DECLARATION_VERSION` and
  `SUPPORTED_DECLARATION_VERSIONS` are exported next to
  `SPEC_VERSION`. Additive.
- TypeScript SDK: the host declaration loader (spec §7.7).
  `HostDeclaration` (`fromPath`, `fromJson`, `fromValue`, `builder()`),
  `HostRegistry`, `HostSurface`, `DeclarationError`,
  `InterceptionEmitter.fromDeclaration` and its path, JSON and value
  forms, `emitter.declaration`, `canonicalDeclaration`,
  `DECLARATION_VERSION` and `SUPPORTED_DECLARATION_VERSIONS`.
  `register` takes an `at` set; a declaration-built emitter is sealed
  (`EmitterSealed`); its records carry `declaration`. The napi module
  gains `declarationVersions`, `declarationValidate`,
  `declarationResolve` and `declarationResolveSurface`. The CTK
  `Harness` gains `hostSurface`, `declaration` and `setupDeclared`, the
  `Capability` type is the closed list, and the reference harness
  declares `host_declaration`, builds every emitter through the loader
  and runs AH-CTK-120 to AH-CTK-139 (skip set unchanged). Additive.
- .NET SDK: the host declaration loader (spec §7.7).
  `InterceptionEmitter.FromDeclaration`, `FromDeclarationPath`,
  `FromDeclarationJson` and `FromDeclarationNode` build a sealed emitter
  from a document and a `HostRegistry` of kind resolvers, identity
  providers, approval resolvers and redactors over a `HostSurface`;
  `HostDeclaration.Builder()` is the code path. A refusal is a
  `DeclarationException` with the `declaration_error:*` class, the
  findings and the accepted versions. `Declaration.Version` and
  `Declaration.SupportedVersions` sit next to `Spec.Version`. Records
  carry `Declaration`; `Register` takes an optional point set. The
  binding runs over the two new FFI symbols. The CTK `Capability` enum
  gains `IncrementalOutput` and `HostDeclaration`, `IHarness` gains
  `HostSurface`, `Declaration` and `SetupDeclared`, and the reference
  harness builds every emitter through the loader and runs AH-CTK-120
  to AH-CTK-139. Additive.
- Go SDK: host declaration loader (spec §7.7). `LoadDeclarationPath`,
  `ParseDeclaration`, `DeclarationFromValue` and `DeclarationBuilder`
  feed `NewInterceptionEmitterFromDeclaration` and its path, JSON and
  value forms; `HostRegistry` holds the code surface, kind resolvers
  (Go funcs), identity providers, approval resolvers and redactors;
  refusals are `*DeclarationError` with the eleven classes: nine read
  back from the core's `ah_declaration_resolve`, `unreadable` and
  `binding_rejected` from the Go loader (steps 1 and 11). Records carry
  `declaration`, interceptors bind per point (`RegisterAt`), and a
  declaration-built emitter is sealed. The Go reference harness
  declares `host_declaration`, builds every emitter through the loader
  and runs AH-CTK-120 to AH-CTK-139; its skip manifest is back to the
  four streaming vectors. Additive.
- Spec §7.2 and §10.3: `on_transform_conflict` is consulted by
  `parallel/strictest` only, not by both parallel profiles. The text
  said "parallel profiles"; the core's `with_knob_defaults` and the
  record stamp always treated the knob this way, so this is a wording
  fix with no behaviour change. Clarification.

## 0.1.0-beta.1 — 2026-10-02 — tag `v0.1.0-beta.1`

- **Promote the SDKs and specification maturity from alpha to beta.**
  The wire contract remains `agent-hooks/0.1`; this release does not
  change interception points, context shapes, verdict semantics, or
  composition behavior.
- **Rust: `agent_hooks::EVIDENCE_MAX_BYTES` is public.** The §5.3
  evidence cap (10240 bytes of the RFC 8785 canonical serialization of
  `evidence`) was a private constant, so a consumer that wanted to
  measure evidence before `Verdict::validate` rejected it had to
  hard-code the number. The crate root now re-exports it next to
  `canonical_json`, and a test pins the export to the exact bound
  `validate` enforces. The Python, TypeScript, .NET, and Go SDKs do not
  expose the cap yet; that is a follow-up. Additive.
- **SDKs: `record_host_failure` — a host projection failure is no
  longer recordless.** When the host's own to-wire projection fails
  before a valid `AgentContext` exists (e.g. a tool-call argument
  getter throws at the chat seam), the emitter can now synthesize and
  deliver the fail-closed record itself: a `deny
  host_error:context_invalid` in the §10.3 rejection shape (null
  identities under the declared provider, payload-free type-name/path
  detail, envelope facts the host still knows). All five SDKs
  (`record_host_failure` / `recordHostFailure` / `RecordHostFailure`);
  §10.3 gains the "Host projection failure" host obligation and §11
  lists it as a synthesis site. No new reserved reason and no record
  shape change — additive.
- **Microsoft Agent Framework: full §13.1 conformance claim.** The MAF row upgrades from partial cross-validation (33/47) to a conformance claim — 47/47 applicable vectors pass on the declared surface (`tool_seam_host_error: terminate`, `buffered_output: true` → 4 capability-gated skips); report and harness updated in `conformance/claims/maf/`.
- **CTK: declared `tool_seam_host_error` posture (§13.1).** A harness declares `continue` (default) or `terminate`, and `expect.run_outcome_by_posture` resolves the 13 tool-seam `host_error:*` vectors to the single outcome that declared surface must produce — the §6.2 terminate clause is now claimable (#68).
- **CTK: AH-CTK-100 asserts §6.1 substance, not transcript cosmetics.** New `context_must_contain`/`context_must_not_contain` interception assertions pin non-incorporation of the denied tool result and the deny surfacing to the model in some form, leaving message layout and payload shape to the host (#69).
- **The §12.1 incremental exception is CTK-testable.** The vectors
  the alpha.5 entry below left as future work exist: a
  `streaming/incremental` part (`AH-CTK-110`–`AH-CTK-113`) exercises
  the exception's four conditions against a chunked mock stream —
  release under covering verdicts, a terminating deny that withholds
  the unreleased remainder, uncleared residue failing closed with
  `host_error:streaming_unsupported`, and §6.1-gated durability. The
  vector grammar grows `respond.stream`/`respond.stream_truncated` and
  `expect.released_output`/`expect.persisted_must_not_contain`; the
  part is gated on the new `incremental_output` capability, so every
  buffering host (`buffered_output: true`, the default) skips it —
  the vectors are additive and no existing declared surface changes.
  Reference-harness skip manifests across the five SDKs pin the new
  skips. Wire version unchanged (`agent-hooks/0.1`); the specification
  maturity label advances to `0.1.0-beta`.

## 0.1.0-alpha.5 — tag `v0.1.0-alpha.5`

- **Python: `Verdict.allow()` constructor sugar,** completing the
  cross-SDK vocabulary: Rust `Verdict::allow`, TypeScript
  `Verdict.allow()`, .NET `Verdict.Allow` and Go `AllowVerdict`
  already existed; Python exposed only the module-level `ALLOW`
  constant. The Python README interceptor example now uses the sugar
  throughout.
- **npm: prebuilt `linux-arm64-gnu` binary.** The TypeScript loader
  gains a fifth platform package
  (`@responsibleai/agent-hooks-linux-arm64-gnu`,
  `aarch64-unknown-linux-gnu`), built natively on the arm64 hosted
  runner. musl (Alpine) targets remain unshipped — the pipeline
  builds on native runners only, and `linux-x64-musl` does not ship
  either; a musl pair can land together later.
- **§12.1 admits incremental mediation.** Previously a host had to
  assemble the complete response before `post_model_call` with no
  exception, so a host mediating a stream incrementally (e.g. per ACS
  §18.1) could not make a coherent conformance claim. §12.1 now
  carries an exception: a host declaring `buffered_output: false` MAY
  evaluate incrementally under a bounded-exposure accounting
  discipline (verdict-covered release, terminating deny that withholds
  the unreleased remainder, fail-closed residue at end of stream,
  §6.1-gated durability covering withheld-but-permitted content). The
  capability stays declaration-only: the §12.1a declaration and §13.3
  claim MUST state the exposure bound, and conformance vectors for the
  accounting discipline are future work. §12.1 also now distinguishes
  an errored model call (handled per §6.1, no `post_model_call`) from
  the `stream_incomplete` shape, which is for hosts that cannot
  buffer. Additive; no version-surface change.
- **§12.1a defines the caller and pins released-content identity.**
  The caller is any consumer outside the host's enforcement boundary,
  observers, callbacks, and preview channels included, and the content
  released once the verdict permits MUST be the verdicted
  (post-transform) content — a host MUST NOT rewrite content between
  the verdict and its release.

## 0.1.0-alpha.4 — tag `v0.1.0-alpha.4`

- **.NET: the NuGet package ships the native library.** The nupkg now
  bundles the FFI cdylib for four runtime identifiers
  (`runtimes/{linux-x64,osx-x64,osx-arm64,win-x64}/native/`), so
  package consumers no longer build `agent_hooks_ffi` from source. The
  release pipeline cross-builds all four targets and asserts their
  presence in the packed package.
- **`deny` constructor sugar in every SDK.** A plain, final deny
  (reason + optional message, no `approval` block) alongside the
  existing `warn`/`escalate` sugar: Rust `Verdict::deny`, Python
  `Verdict.deny`, TypeScript `Verdict.deny`, .NET `Verdict.Deny`, and
  Go `DenyVerdict` (suffixed like `AllowVerdict` because `Deny` is the
  `Decision` constant). (Merged after the alpha.3 tag; previously
  listed under alpha.3 in error.)
- **Go: `Interceptor.OnHook` renamed to `Intercept`,** aligning the
  interceptor protocol method with Python/TypeScript `intercept` and
  .NET `InterceptAsync`. Clean rename, no alias (pre-release; drafts
  within the 0.1 window are not compatibility-bound). (Merged after
  the alpha.3 tag; previously listed under alpha.3 in error.)
- Registry publishing is trusted-publishing-only on every registry;
  the one-time bootstrap token paths are removed from the release
  workflow.

## 0.1.0-alpha.3

Additive; driven by the first external consumer of the contract (a
policy decision runtime implementing the interceptor side).

- **Rust: out-of-crate CTK harnesses.** `agent_hooks::ctk` re-exports
  every type the `Harness` trait signatures reference (`RunRecord`,
  `VectorResult`, `IdentityPair`) plus `async_trait`, so third-party
  hosts can implement the trait and run the corpus under their own
  adapter name. A compile-and-run test pins the seam.
- **Rust: `InterceptionPoint` derives `Ord`/`PartialOrd`** (declaration
  order = the §3 lifecycle order, documented on the enum) **and
  implements `Display`** (wire name). The other SDKs already expose
  wire-string point types and needed no change.
- **Docs: decision runtimes behind an interceptor.** Crate-level
  rustdoc and the README now state the reason-namespace convention:
  engine-internal failures surface as fail-closed denies under the
  engine's own namespace (`runtime_error:*` by convention), never
  `host_error:*`, which is host-reserved (§11) and rejected by §5
  validation.

## 0.1.0-alpha.2 — tag `v0.1.0-alpha.2`

Contract redesign relative to alpha.1 (breaking; the spec remains
`agent-hooks/0.1` — pre-release drafts within the 0.1 window are not
compatibility-bound until the first spec tag):

- **Three-verdict model** (P-003): `allow` / `deny` / `transform`.
  `warn` became `allow` + `warnings[]`; `escalate` became a **liftable
  deny** (`deny` + `approval` block) — fail-closed by construction.
- **Composition profiles** (P-003): host-declared, closed set —
  `sequential/first_deny` (`on_approval: stop|resume`),
  `sequential/run_all`, `parallel/strictest`, `parallel/unanimous` —
  recorded on every emission; fixed severity order; §7.3 warning/label
  unions.
- **Identity provider seam** (P-004): `jcs-sha256` default (RFC 8785 +
  SHA-256, fail-closed I-JSON domain), custom or `null` permitted
  under echo + record rules; JCS serializer vendored into the core.
- **InterceptionRecord**: payload-free verdict projection
  (`transform.value` dropped, messages truncated), `composition`
  block, `verdicts[]` summary, `decided_by`, `fold_truncated`,
  `resolved_by`, `identity_provider`; record sink + drop-oldest
  retention with `records_dropped`.
- **Approval seam**: escalation-time identity binding, byte-exact echo
  rule, redaction seam (request identity computed over the redacted
  context), resolver-less liftable denies stand without error.
- **Value domain** (§4.4): reject-never-normalize; big-integer
  rejection beyond ±(2⁵³−1) including raw-literal scan beyond u64;
  NaN/surrogate marshalling guards in every SDK.
- **Enforcement hardening**: `catch_unwind` on the entire C ABI,
  Go panic recovery, Rust panic isolation + opt-in `tokio-timeout`,
  nesting-depth caps, 10240-byte evidence cap, streaming-egress rule
  (§12.1a) with the `buffered_output` capability.
- **Conformance**: 36+ vectors with per-part reporting (tiers
  removed), golden identity fixtures, declared-surface claims.
- **Distribution**: per-SDK READMEs with trust-model statements;
  tag-driven release pipeline with SBOM + provenance; OIDC trusted
  publishing on all four registries; supply-chain pinning
  (`--locked`, lockfiles, pinned actions, Dependabot).

## 0.1.0-alpha.1 — 2026-07-08 (superseded)

Initial extraction from the Agent Control Specification: eight
interception points, five-verdict draft contract, tiered
`AgentContext`, RFC 8785 identity, initial CTK. Published to PyPI
(`agent-hooks-sdk 0.1.0a1`) and crates.io
(`agent-hooks-sdk 0.1.0-alpha.1`); both implement the superseded
draft — do not use (see SECURITY.md supported versions).
