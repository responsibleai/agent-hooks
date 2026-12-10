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
