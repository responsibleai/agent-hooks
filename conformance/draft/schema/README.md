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

Interception point fields use the spec's TypeSpec `InterceptionPoint` enum,
imported from `spec/draft/schema/src/`, so they reference the spec's
`InterceptionPoint.json` schema rather than copying its values. The emitter also
writes the imported spec schemas into `conformance/schema/generated/`;
`pnpm generate` deletes them so only `vectors.schema.json` remains. If you run
`pnpm exec tsp compile conformance/draft` directly, delete every file except
`vectors.schema.json` from that folder afterward.




