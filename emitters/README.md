# TypeSpec emitters

Each folder is a TypeSpec emitter that generates one language's contracts from
`spec/draft`.

An emitter in `emitters/<lang>/`:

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

The C# emitter also generates `Validators.g.cs` directly from the TypeSpec type
graph and constraint decorators. It is compiled into `AgentHooks`, not the
contracts assembly. `Schemas.Primitives.cs` supplies JSON number, string, array
equality and RFC 3339 operations; it does not interpret JSON Schema. Validation
extensions (`propertyNames.pattern` and `allOf` with `if`/`then`) are lowered to
C# at generation time. Unsupported type shapes, formats and extension keywords
fail generation rather than being silently ignored.
