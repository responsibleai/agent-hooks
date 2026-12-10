# Vector Schema
The draft vector schema is defined by the TypeSpec source in `src/vectors.tsp`.
Generate the schema file by running the following command at the repository root:

```sh
pnpm generate
```

When making changes commit both the source and the generated schema files.

`conformance/draft/main.tsp` and `tspconfig.yaml` use the same native
`@typespec/json-schema` emitter as `spec/draft/`, but compile independently
and emit no SDK contracts. 

The root model's escaped name, `vectors.schema`,
keeps the output filename and the draft schema identity (`$id`). Only that root uses
`@jsonSchema`; helper types remain in its `$defs`.

Fields that mirror spec concepts use the spec's TypeSpec types, imported from
`spec/draft/schema/src/`, rather than copying their values: `InterceptionPoint`,
`Mode`, `CompositionProfile`, `OnApproval`, `ConflictResolution`, `Input`
(with `InputRole`), the approval `Outcome`, `DeclarationErrorCode` for load
refusal classes, and `JsonObject` for tool-call `args`. Fixture data that
is not a spec value (`host_declaration`, tool `schema`, `when_args`) stays a
plain `Record<unknown>`. Types with their own
`@jsonSchema` (such as `InterceptionPoint` and `DeclarationErrorCode`) are
referenced by their spec schema identities. The emitter also writes the imported
spec schemas into `conformance/schema/generated/`;
`pnpm generate` deletes them so only `vectors.schema.json` remains. If you run
`pnpm exec tsp compile conformance/draft` directly, delete every file except
`vectors.schema.json` from that folder afterward.

`InterceptorRule` is a TypeSpec union with one variant per interception point.
Each variant fixes `at` and types `return` as the spec's hook response for that
point (`verdict` plus optional `extensions`), so the generated schema references
the actual spec response schemas. A further variant, marked
`return_invalid: true`, accepts any object as `return` for negative vectors.
Approval `resolve` is likewise a union: unmarked verdicts use the spec's
allow/deny `NonTransformVerdict`, and `verdict_invalid: true` accepts any object.
The markers only exempt a value from validation; the schema does not check that
a marked value is actually invalid.

After regenerating, test the schema's per-hook, negative-marker, redaction, and
`introduced_in` rules (every draft vector is `draft` or already in the release it names) from the repository root with:

```sh
node --test conformance/scripts/vector-schema.test.mjs
```

The test uses only `ajv` and `ajv-formats` from the root workspace and runs in
the required `schema-lint` CI job.
