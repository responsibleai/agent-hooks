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




