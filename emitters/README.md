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

## Rust draft contracts

The private workspace package [`@agent-hooks/emitter-rust`](./rust) compiles the
[draft TypeSpec schema](../spec/draft/schema/src/main.tsp) with the JSON Schema
library. It uses `@alloy-js/rust` to render structs, enums, and hook traits with
their spec-specific Serde implementations. Generation writes only
[`mod.rs`](../sdk/rust/core/src/contracts/draft/mod.rs); it never clears the
directory or rewrites the handwritten [`wire.rs`](../sdk/rust/core/src/contracts/draft/wire.rs).

From the repository root, regenerate the contracts and run the renderer tests:

```sh
pnpm install --frozen-lockfile
pnpm generate
pnpm --filter @agent-hooks/emitter-rust run test
```

No Rust toolchain or separate Alloy checkout is needed for generation. CI
regenerates the module with `pnpm generate` and checks for drift.
