# TypeSpec emitters

This directory contains TypeSpec emitters for SDK contracts and the draft
schema reference. The docs-only emitter in `reference-docs/` is invoked by
`pnpm run generate:reference` and does not participate in schema or SDK
generation.

An SDK emitter in `emitters/<lang>/`:

- is a private package named `@agent-hooks/emitter-<lang>` with a `build` script;
- is a `workspace:*` devDependency of `spec/draft/package.json`;
- is listed in `spec/draft/tspconfig.yaml` with its own `emitter-output-dir`;
- clears its output directory before writing;
- writes formatted output using Node.js only.

```yaml
emit:
  - "@agent-hooks/emitter-<lang>"
options:
  "@agent-hooks/emitter-<lang>":
    emitter-output-dir: "{project-root}/../../sdk/<lang>/<generated-dir>"
```

Run `pnpm generate` and commit the output with the source change. CI fails if
they differ.

The C# emitter also carries the TypeSpec constraints that C# types cannot express
onto the generated contracts as internal attributes (`[WirePattern]`,
`[WireLength]`, `[WireRange]`, `[WireItems]`, `[WireConst]`, `[WireNullable]`,
`[WireOpenString]`, `[WireForbiddenMember]`, `[WireKeyPattern]`). The SDK's `WireValidator` reads them with
the contract shape itself to validate wire JSON. The `InterceptionRecord` `allOf`
cross-member rules are the one exception: they are checked by hand in
`WireValidator`, so those rules must be kept in sync with their TypeSpec source.
Other unsupported constraints and extensions fail generation.

## Rust contracts (`spec_version` pin)

The private workspace package [`@agent-hooks/emitter-rust`](./rust) compiles the
TypeSpec schema pinned by `[workspace.metadata.agent-hooks].spec_version` in
[`sdk/rust/Cargo.toml`](../sdk/rust/Cargo.toml) (currently `0.8`) with the JSON
Schema library. [`sdk/rust/scripts/generate.mjs`](../sdk/rust/scripts/generate.mjs)
builds the emitter, verifies ownership headers in
[`sdk/rust/core/src/v08/generated/`](../sdk/rust/core/src/v08/generated/), and
uses `@alloy-js/rust` to render seven `rustfmt`-clean modules (`mod.rs`,
`enums.rs`, `models.rs`, `responses.rs`, `hooks.rs`, `points.rs`, `validate.rs`)
alongside handwritten [`sdk/rust/core/src/v08/wire.rs`](../sdk/rust/core/src/v08/wire.rs)
and [`sdk/rust/core/src/v08/mod.rs`](../sdk/rust/core/src/v08/mod.rs), which are
never modified by generation.

TypeSpec wire constraints (`@pattern`, `@minLength`, `@maxLength`, `@minValue`,
`@maxValue`, `@minItems`, `@maxItems`, `@uniqueItems`, `propertyNames`, `not`,
RFC 3339 `date-time`, and `InterceptionRecord`'s `allOf` rules) are compiled into
zero-dependency linear-time Rust validators and schema-directed `sanitize_pointer`
in `validate.rs`. Unsupported regex constructs, decorators, or JSON Schema
extensions fail generation.

From the repository root, regenerate the contracts and run the emitter and
generator script tests:

```sh
pnpm install --frozen-lockfile
pnpm generate
pnpm --filter @agent-hooks/emitter-rust run test
pnpm --dir sdk/rust run test:scripts
```

No Rust toolchain or separate Alloy checkout is needed for `pnpm generate`. CI
regenerates the modules with `pnpm generate` and checks for drift, runs the fast
script and emitter tests in `schema-lint`, and compiles + smoke-tests `spec/draft`
contracts in `draft-tests`.
