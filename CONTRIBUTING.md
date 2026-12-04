# Contributing

## Ground rules

- **Sign-off (DCO).** Every commit carries `Signed-off-by`
  (`git commit -s`), certifying the
  [Developer Certificate of Origin](https://developercertificate.org/).
- **Proposals first** for contract-level changes: see
  [docs/proposals/README.md](docs/proposals/README.md) for the change
  classes that require a written proposal before implementation.
- **Everything lands by PR.** `main` is protected: required status
  checks for the .NET SDK plus schema-drift and CodeQL, linear
  history (rebase merges), no force pushes.

## What a PR must include

- **Tests for behavior.** New or changed normative behavior needs CTK
  vectors (`conformance/<version>/vectors/`) or SDK tests — semantics
  belong in vectors so every implementation is pinned at once.
- **Spec and schema together.** Make normative changes in
  `spec/draft/`. Changes to wire shapes update the draft spec text and
  the schema source under `spec/draft/schema/src/`, then regenerate the
  JSON under `spec/draft/schema/generated/` (see [Schema source](#schema-source));
  the `drift` check requires generated spec schemas to match their sources.
  Released folders such as `spec/0.1/`
  are immutable; see [spec/README.md](spec/README.md).
- **The .NET SDK implements the draft.** CI steps that check schemas
  and vectors loop over every bundle, so a breaking draft change leaves
  0.1 alone. SDK draft support is experimental and may lag the latest
  specification draft. Prose links cite the released text, `spec/0.1/`,
  and the draft for what 0.1 does not define.
- **Draft tests are advisory.** The draft vectors and the .NET tests
  that read draft-only files (the draft's inventories, examples and
  schemas) run in the advisory `draft-tests` job, never in a required
  one, so a draft change cannot turn a required check red. Mark such a
  test `[Trait("Category", "draft")]`; the required `dotnet` job runs
  `--filter "Category!=draft"`. Binding tests to a draft revision is
  #188.
- **One SDK for now.** The Python, TypeScript, Rust and Go SDKs were
  removed. A contract change is not done until the .NET SDK, the
  shared golden fixtures and the conformance vectors agree.

## Node.js tooling

Use Node.js 22 or later and pnpm at the version pinned in the root
`package.json`; mise installs that version from its `packageManager`
field (see [Local toolchain setup](#local-toolchain-setup)). From
the repository root, run `pnpm install` once for the workspace. Commit
dependency updates in the root `pnpm-lock.yaml`. CI uses `.github/actions/setup`
to configure Node.js 26.13.1, the pinned pnpm version, and caching, then
installs with `pnpm install --frozen-lockfile`.

## Documentation site

With a current Node.js 22 release or newer, run
`pnpm --filter @agent-hooks/docs dev` and open `/agent-hooks/` at the
address Astro prints. Edit site pages under `docs-site/src/content/docs/`.
The specification pages and schema URLs come straight from `spec/` and
`conformance/` (`docs-site/src/spec.ts`); run
`pnpm --filter @agent-hooks/docs test` after changing it. To preview the
same build GitHub Pages deploys, run `pnpm --filter @agent-hooks/docs build`
and then `pnpm --filter @agent-hooks/docs preview`. The artifact is `docs-site/dist/`.

## Schema source

Each specification folder's JSON Schemas under `spec/<version>/schema/generated/`
are generated from TypeSpec in `spec/<version>/schema/src/`, except for
the frozen 0.1 bundle, whose committed artifacts and historical TypeScript
source are retained without regeneration. Edit
only `spec/draft/schema/src/`. The `drift` job checks the draft; the `lint`
job runs `tsp compile spec/<version> --emit @typespec/json-schema` for every
released bundle that has a `main.tsp`, so a frozen TypeSpec source keeps
generating its frozen output. The JSON stays the normative artifact: it is
what validators, the conformance kit and the .NET SDK consume. Do not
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
- Use `integer` for integer fields and `float64` for fractional values,
  and native TypeSpec scalars such as `utcDateTime` instead of `@format`
  on `string` where one exists. Use `@minValue`/`@maxValue` for numeric
  bounds, and `@pattern`, `@minLength`, `@maxLength`, `@minItems`,
  `@maxItems` and `@uniqueItems` for other constraints; reserve `@format`
  for formats without a native scalar. Optional properties use `?`; nullable values
  explicitly include `| null`. Close individual models with
  `...Record<never>`, not global object sealing. Use `Record<unknown>` for
  explicitly open objects.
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
  Per-hook `*Request.json` models explicitly close required object payloads;
  the `AgentContext` union, request metadata, array elements and response
  replacements retain their open shapes. Identity hashing still uses its
  separate required-field projection, not schema-driven object sealing.
  There is no legacy TypeScript generator; 0.1 schemas remain committed and immutable.

```bash
pnpm install
pnpm build                    # build every workspace package in dependency order
pnpm generate                 # only emitters/* and spec/draft: regenerate every draft output
pnpm check-for-changed-files  # fail if the working tree has changes, as CI does after generating
pnpm run check:schema:equivalence --old origin/main   # differential validation against another revision
```

Every generated folder is rebuilt from scratch, so output for a removed type
disappears: each language emitter empties its own output folder, and the
`spec/draft` build clears `spec/draft/schema/generated/` (the JSON Schema
emitter never deletes) before compiling. The `drift` job runs
`pnpm generate && pnpm check-for-changed-files`, which checks every draft output.

After a change, regenerate. The `schema-drift` workflow runs
`spec-draft-generated-schema-check`; its required `drift` aggregate
fails if that job fails, is cancelled, or is skipped. Keep `drift`
required in branch protection.
Commit draft source and generated JSON together. When a shape changes, also run
the `schema-lint` steps from `.github/workflows/ci.yml` (ajv compiles
every schema and validates the vectors) and the equivalence script
against `origin/main` to see which instances change verdict.

See [`spec/draft/schema/README.md`](spec/draft/schema/README.md) for the layout and
the mapping to unchanged published URLs.

## Local toolchain setup

With [mise](https://mise.jdx.dev/) installed, run from the repository root:

```bash
mise trust
mise install
pnpm install
pnpm build
```

Activate mise in your shell, or prefix commands with `mise exec --`.
The root `mise.toml` pins Node.js, Python (for the repository scripts)
and the .NET SDK to patch releases within the versions used by CI, plus
`uv`.

## Local test matrix

```bash
# .NET
cd sdk/csharp && dotnet test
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
