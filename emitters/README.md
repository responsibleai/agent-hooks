# TypeSpec emitters

This directory contains TypeSpec emitters for SDK contracts and the draft
schema reference. The docs-only emitter in `reference-docs/` is invoked by
`pnpm run generate:reference` and does not participate in schema or SDK
generation.

The Go emitter uses the private `draft-contract-model` helper to inspect
`spec/draft`, and `@alloy-js/go` to render source files, types, structs, and
interfaces. Its wire codec templates preserve exact JSON behavior without
depending on Alloy at runtime.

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

Run `pnpm generate` in a trusted checkout, with no other writers to the
generated directories, and commit the output with the source change. CI fails
if they differ.

The C# emitter also carries the TypeSpec constraints that C# types cannot express
onto the generated contracts as internal attributes (`[WirePattern]`,
`[WireLength]`, `[WireRange]`, `[WireItems]`, `[WireConst]`, `[WireNullable]`,
`[WireOpenString]`, `[WireForbiddenMember]`, `[WireKeyPattern]`). The SDK's `WireValidator` reads them with
the contract shape itself to validate wire JSON. The `InterceptionRecord` `allOf`
cross-member rules are the one exception: they are checked by hand in
`WireValidator`, so those rules must be kept in sync with their TypeSpec source.
Other unsupported constraints and extensions fail generation.

## Standalone Rust Alloy preview

[`rust`](./rust) compiles the [shared draft TypeSpec schema](../spec/draft/schema/src/main.tsp)
with the JSON Schema library, without loading other SDK emitters. It uses
`@alloy-js/rust` to generate the [typed Rust draft contract](../sdk/rust/core/src/contracts/draft/mod.rs).
Alloy renders its structs, enums, and hook traits; the generator supplies the
spec-specific Serde implementations. Fixed JSON wire helpers live in the
[Rust SDK](../sdk/rust/core/src/contracts/draft/wire.rs). The preview does not
change `pnpm generate`, the stable Rust API, or any other SDK.

From the Agent Hooks root, use Node.js 22.18 or later, `pnpm`, and Rust with
`rustfmt` on `PATH`. Restore the pinned TypeSpec tools, then build
[the pinned Alloy source](https://github.com/alloy-framework/alloy/tree/ced7b241a45595284fbade70f1e969adee9e1fff)
in a scratch checkout. Keep using the approved registry configured for Agent
Hooks; Alloy itself is built from Git.

```sh
pnpm --filter agent-hooks install --frozen-lockfile --ignore-scripts
alloy="$(mktemp -d)"
registry="$(pnpm config get registry)"
git clone https://github.com/alloy-framework/alloy.git "$alloy"
git -C "$alloy" checkout --detach ced7b241a45595284fbade70f1e969adee9e1fff
(
  cd "$alloy" &&
  pnpm "--config.registry=$registry" --filter '@alloy-js/rust...' install --frozen-lockfile --ignore-scripts &&
  pnpm --filter '@alloy-js/rust...' run build
)
node emitters/rust/generate-local.ts "$alloy"
node emitters/rust/generate-local.ts "$alloy" --check
cargo test --locked --manifest-path sdk/rust/Cargo.toml -p agent-hooks-sdk \
  --features unstable-draft-contracts --test draft_contracts
```

Both modes run `alloy build` to compile and type-check the generator's TSX
sources. Generation writes only the Rust draft `mod.rs`. `--check` also runs
the renderer tests and compares a fresh generation with the checked-in module
without rewriting it. Both modes use Alloy Core and Rust from the same local
build, not the published Alloy Rust npm package.
