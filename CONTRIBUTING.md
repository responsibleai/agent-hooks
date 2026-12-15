# Contributing

## Ground rules

- **Sign-off (DCO).** Every commit carries `Signed-off-by`
  (`git commit -s`), certifying the
  [Developer Certificate of Origin](https://developercertificate.org/).
- **Proposals first** for contract-level changes: see
  [docs/proposals/README.md](docs/proposals/README.md) for the change
  classes that require a written proposal before implementation.
- **Everything lands by PR.** `main` is protected: required status
  checks across all five SDKs plus schema-drift and CodeQL, linear
  history (rebase merges), no force pushes.

## What a PR must include

- **Tests for behavior.** New or changed normative behavior needs CTK
  vectors (`conformance/<version>/vectors/`) or per-SDK tests — cross-SDK
  semantics belong in vectors so all five implementations are pinned
  at once.
- **Spec and schema together.** Make normative changes in
  `spec/draft/`. Changes to wire shapes update the draft spec text and
  the schema source under `spec/draft/schema/src/`, then regenerate the
  JSON under `spec/draft/schema/generated/` (see [Schema source](#schema-source));
  the `drift` check requires generated spec schemas and released SDK
  copies to match their sources. SDK draft-copy drift is advisory.
  Released folders such as `spec/0.1/`
  are immutable; see [spec/README.md](spec/README.md).
- **The SDKs support 0.1 and the draft side by side.**
  `SUPPORTED_SPEC_VERSIONS` is `["0.1", "draft"]` in every core; the
  Rust tests, the `drift` mirror copy and
  `scripts/check-version-consistency.py` read every supported bundle,
  and CI steps that check schemas and vectors loop over every bundle. A
  breaking draft change leaves 0.1 alone. SDK draft support is experimental
  and may lag the latest specification draft; update its packaged schemas
  together with the matching implementation, not independently. A host
  reaches it by naming `agent-hooks/draft`. Prose links cite the latest
  [released text](spec/0.8/AGENT-HOOKS-0.8.md) unless a reference is
  specific to an older version or the draft.
- The draft vectors (`introduced_in: draft`) and the SDK tests that
  read draft-only files (the draft's inventories, examples and schemas)
  run in the advisory `draft-tests` job, never in a required one, so a
  draft change cannot turn a required check red. Mark such a test the
  way its suite filters: a `draft_only_` name prefix in Rust
  (`cargo test -- --skip draft_only`), the `draft` pytest marker
  (`-m "not draft"`), a file under `sdk/typescript/packages/agent-hooks/test/draft/`,
  `[Trait("Category", "draft")]` in .NET (`--filter "Category!=draft"`),
  a `TestDraftOnly` name prefix in Go (`-skip DraftOnly`). The local
  commands below run both sets. Binding tests to a draft revision is
  #188.
- **All five SDKs.** A contract change is not done until Rust core,
  Python, TypeScript, .NET, and Go agree. Python, TypeScript, and Go
  delegate primitives to Rust; C# implements them natively. Shared
  golden fixtures and conformance vectors pin cross-language behavior.

## Node.js tooling

Use Node.js 22 or later and pnpm at the version pinned in the root
`package.json`; mise installs that version from its `packageManager`
field (see [Local toolchain setup](#local-toolchain-setup)). From
the repository root, run `pnpm install` once for the workspace. Commit
dependency updates in the root `pnpm-lock.yaml`. CI uses `.github/actions/setup`
to configure Node.js 26.13.1, the pinned pnpm version, and caching, then
installs with `pnpm install --frozen-lockfile`.
The manifests under `sdk/typescript/npm/` are release-only native-binary
packages, not development workspaces. Publishing still uses npm.

## Documentation site

With a current Node.js 22 release or newer, run
`pnpm --filter @agent-hooks/docs dev` and open `/agent-hooks/` at the
address Astro prints. Edit site pages under `docs-site/src/content/docs/`.
The specification pages and schema URLs come straight from `spec/` and
`conformance/` (`docs-site/src/spec.ts`); run
`pnpm --filter @agent-hooks/docs test` after changing it. To preview the
same build GitHub Pages deploys, run `pnpm --filter @agent-hooks/docs build`
and then `pnpm --filter @agent-hooks/docs preview`. The artifact is `docs-site/dist/`.

The draft [schema reference](spec/draft/REFERENCE.md) is generated from the
same TypeSpec source as the JSON Schemas. After editing declarations or their
documentation, run `pnpm run generate:reference` and commit the Markdown file.
`pnpm run check:reference` rejects stale output; `pnpm run test:reference`
exercises the emitter. The Pages workflow runs both before building the site.
The loader publishes this file directly, without a separate staging copy.
Assign each schema declaration to an ordered section in the docs-only entrypoint
`spec/scripts/reference.tsp` with
`@@category(AgentHooks.MyType, Categories.<member>)`, including generic templates
(use `MyType`, not `MyType<T>`). Reference compilation validates every named
project model, enum, union, and scalar, even unreferenced declarations, and reports
missing categories at their declarations. Anonymous shapes, concrete template
instances, and imported library types are excluded. Keep documentation metadata
out of the schema sources; schema compilation does not import the docs library.
JSON Schemas remain normative; the reference does not change validation.
The emitter pins Alloy's published dev builds for inline code, safe code fences,
and heading references.
Source excerpts opt in to API-relevant decorators: length, value and item bounds,
patterns, formats, encodings, unique items, one-of unions and schema extensions.
Other decorators, including `@jsonSchema` and documentation metadata, are omitted
from excerpts, including on nested members; descriptions and examples appear
separately.

## Schema source

Each specification folder's JSON Schemas under `spec/<version>/schema/generated/`
are generated from TypeSpec in `spec/<version>/schema/src/`, except for
the frozen 0.1 bundle, whose committed artifacts and historical TypeScript
source are retained without regeneration. Edit
only `spec/draft/schema/src/`. The `drift` job checks the draft; the `lint`
job runs `tsp compile spec/<version> --emit @typespec/json-schema` for every
released bundle that has a `main.tsp`, so a frozen TypeSpec source keeps
generating its frozen output. The JSON stays the normative artifact: it is
what validators, the conformance kit and the SDK mirrors consume. Do not
edit it by hand; the `lint` and `drift` checks fail on any byte that
differs from the generated text.

- Draft payload sources are TypeSpec models, enums, scalars and unions:
  `agent-context.tsp`, `verdict.tsp`, `hook-responses.tsp`, `approval.tsp`,
  `interception-record.tsp`, `host-declaration.tsp`, plus shared types.
  `operations.tsp` pairs the existing requests and responses in transport-neutral
  interceptor and approval-resolver interfaces; it does not define HTTP routes.
  `schema/src/main.tsp` imports the bundle's sources; public roots use `@jsonSchema`.
  One native compilation emits the whole schema graph:
  public roots reference sibling documents and private dependencies use `$defs`.
  `@typespec/json-schema` emits Draft 2020-12 directly. It is a dependency
  of `spec/draft/package.json` and, for the released bundles, of the
  repository root. Use Node.js 22 or later for this tooling.
- Use `safeint` for integer fields (matching the I-JSON `±(2^53 − 1)` domain),
  `float64` for fractional values, and native TypeSpec scalars such as
  `utcDateTime` instead of `@format` on `string` where one exists. Use
  `@minValue`/`@maxValue` for numeric bounds, and `@pattern`, `@minLength`,
  `@maxLength`, `@minItems`, `@maxItems` and `@uniqueItems` for other
  constraints; reserve `@format` for formats without a native scalar.
  Optional properties use `?`; nullable values
  explicitly include `| null`. Draft objects are open (§4.5): never seal a
  model with `...Record<never>`, and declare extensible value sets as named
  unions of known literals plus `string` (`union Mode { Enforce: "enforce",
  ..., string, }`). Discriminators reference a named variant and stay closed.
  Use `Record<unknown>` for arbitrary-member maps.
- A rule one member decides is a discriminated union: verdicts by
  `decision`, agent contexts by `interception_point`, approval
  resolutions by `outcome`, the declared surface by `buffered_output`.
  A rule the type system cannot state is JSON Schema in
  `@extension("allOf", #[...])`; extension namespace keys use
  `@extension("propertyNames", #{...})`. Defaults remain schema annotations
  through native property defaults (`property?: Type = value`), not runtime
  default insertion.
- `spec/draft/main.tsp` and `spec/draft/tspconfig.yaml` are the single
  compilation entry point for every draft output: the native JSON Schema
  emitter and any language emitter under `emitters/`
  ([emitters/README.md](emitters/README.md)). `spec/draft` is a private
  workspace package, `@agent-hooks/spec-draft`, that depends on every
  emitter; `pnpm generate` runs its `build` script after the emitters'.
  Public roots, titles and the schema base URI live in TypeSpec source.
  Output is unmodified native `generated/<Type>.json`, including
  `ApprovalRequest.json` and `ApprovalResolution.json`, not approval fragments.
  Every object and value set is open (§4.5). Identity hashing uses its
  separate required-field projection, so unknown members never enter it.
  There is no legacy TypeScript generator; 0.1 schemas remain committed and immutable.

```bash
pnpm install
pnpm build                    # build everything, including every SDK, in dependency order
pnpm generate                 # emitters/*, spec/draft, and conformance/draft (see conformance/draft/schema/README.md)
pnpm check-for-changed-files  # fail if the working tree has changes, as CI does after generating
pnpm run check:schema:equivalence --old origin/main   # differential validation against another revision
```

Every generated folder is rebuilt from scratch, so output for a removed type
disappears: each language emitter empties its own output folder, and the
`spec/draft` build clears `spec/draft/schema/generated/` (the JSON Schema
emitter never deletes) before compiling. The `drift` job runs
`pnpm generate && pnpm check-for-changed-files`, which checks every draft output.

After a change, regenerate. The Python mirror holds one folder per
supported specification version (`sdk/python/python/agent_hooks/schema/0.1/`
and `schema/draft/`). Legacy mirrors keep per-point schemas under
`agent-context/`; native mirrors retain the emitter's filenames. The `schema-drift`
workflow runs `spec-draft-generated-schema-check`,
`python-released-schema-mirror`, and `python-ctk-vector-mirror` as
separate hard checks. `python-draft-schema-mirror` regenerates the draft
and reports mirror differences as warnings; comparison errors still fail.
The mirror checks use focused scripts in `sdk/python/scripts/`; the
aggregate status check is inline in the workflow.
The required `drift` job aggregates all four and fails if any job fails,
is cancelled, or is skipped. Keep `drift` required in branch protection;
the individual checks may additionally be required, but no settings change
is needed for the split. Every check runs on every pull request.
Commit draft source and generated JSON together, but
refresh the SDK draft mirror only when its implementation is updated to
match. When a shape changes, also run
the `schema-lint` steps from `.github/workflows/ci.yml` (ajv compiles
every schema and validates the vectors) and the equivalence script
against `origin/main` to see which instances change verdict.

See [`spec/draft/schema/README.md`](spec/draft/schema/README.md) for the layout and
the mapping to unchanged published URLs.

## JavaScript and TypeScript modules

Use ES modules throughout the repository. Set `"type": "module"` in package
manifests, use `import`/`export`, and include `.js` extensions in SDK-relative
TypeScript imports so the compiled output runs directly in Node.js. Native
binding builds must use napi-rs's `--esm` option.

## TypeScript contract types

`emitters/typescript` is a TypeSpec emitter package implemented with Alloy JSX
and the TypeSpec emitter framework. `spec/draft/main.tsp` loads the existing
draft source; `spec/draft/tspconfig.yaml` runs the emitter and directs its
committed output to
`sdk/typescript/packages/contracts/src/generated/draft/index.ts`.
The independent `@responsibleai/agent-hooks-contracts/draft` entry point
exposes interfaces, discriminated unions and string-literal unions; it has
no runtime or native dependency.

```bash
pnpm generate
pnpm run check:generated  # check schemas without rewriting, then check contract drift
```

Generation builds the emitter before running `tsp compile spec/draft`; the
same compilation can be rerun directly with `pnpm exec tsp compile spec/draft`.
The SDK receives generated output only. The native runtime and its `./ctk`
entry point live in `sdk/typescript/packages/agent-hooks`; native platform
packages stay under `sdk/typescript/npm`. The existing JSON Schema generator
remains separate internally, but is included in `pnpm generate` and the
single drift check. Schema checking rejects missing, changed, and orphaned files
without rewriting them. Contract checking regenerates TypeScript and rejects
tracked changes and untracked output files.

Commit TypeSpec edits and generated contract types together; do not edit the
generated TypeScript by hand. No JSON Schema copies are needed in the SDK.
This POC does not integrate the contract types with the existing SDK runtime.
The new contract has no 0.1 compatibility requirement or compatibility aliases.

## Local toolchain setup

With [mise](https://mise.jdx.dev/) installed, run from the repository root:

```bash
mise trust
mise install
pnpm install
pnpm build
```

Activate mise in your shell, or prefix commands with `mise exec --`.
`pnpm build` builds every package and SDK: each SDK folder has a private
`package.json` whose `build` script runs its native toolchain, and pnpm
orders them by their workspace dependencies (the draft generation before
.NET, the Rust FFI library before Go). The Go build links the FFI
library through `CGO_LDFLAGS` from `mise.toml`.
The root `mise.toml` pins Node.js, Python, Go and the .NET SDK to patch
releases within the versions used by CI, plus `uv`; pnpm comes from the
root `package.json`. Rust matches
`sdk/rust/rust-toolchain.toml`, including Clippy and rustfmt; update both
pins together. These tools do not replace the per-SDK dependency
installation steps below or a native C/C++ toolchain for FFI and cgo.
The protected Windows FFI build still uses its separate pinned nightly.

## Local test matrix

```bash
# Rust core + FFI
cd sdk/rust && cargo test --workspace --all-features && cargo clippy --workspace -- -D warnings
# Python (rebuild bindings when core changed)
cd sdk/python && maturin develop --release && python -m pytest tests/ && ruff check
# TypeScript (rebuild native when core changed)
pnpm install && pnpm --filter @responsibleai/agent-hooks test
# .NET (managed-only; no Rust build required)
cd sdk/csharp && dotnet test
# Go
cd sdk/go && CGO_ENABLED=1 go test ./...
```

## Style

- Fail closed; never normalize values (§4.4 — reject with an
  actionable message instead).
- Spec-section references in doc comments (`§7.4`, `§10.3`).
- Commit messages and PR bodies: concise, factual, imperative subject.
- Every source file starts with `Copyright (c) Microsoft. All rights
  reserved.` in the language's line-comment style, then a blank line;
  a shebang stays first. `python3 scripts/check-file-headers.py` is
  the CI check (`lint` job).

## Reporting security issues

Privately, per [SECURITY.md](SECURITY.md) — not via public issues.
