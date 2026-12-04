# Draft vector schema source

Edit [`src/vectors.tsp`](src/vectors.tsp), not the generated
[`../vectors.schema.json`](../vectors.schema.json). Run `pnpm generate`
at the repository root and commit both source and output. The existing
`schema-drift` workflow regenerates this schema alongside the spec outputs
and fails on uncommitted changes with `pnpm check-for-changed-files`.
The frozen `conformance/0.1/` bundle is not regenerated.

`conformance/draft/main.tsp` and `tspconfig.yaml` use the same native
`@typespec/json-schema` emitter as `spec/draft/`, but compile independently
and emit no SDK contracts. The root model's escaped name, `vectors.schema`,
keeps the existing output filename and schema identity. Only that root uses
`@jsonSchema`; helper types remain in its `$defs`. To regenerate this schema
alone, run `pnpm exec tsp compile conformance/draft`.

Models, enums, scalars, optional properties and defaults describe the vector
format. `...Record<never>` closes only the objects the original contract
closed. `unknown` accepts any JSON value, and open objects remain open.
`@extension` preserves the presence-based `oneOf`, refusal `anyOf`, and
host-declaration conditional, and references the spec's schema identities
without copying spec models into conformance tooling.

## Migration equivalence

This is a source-format refactor with one deliberate vector contract
narrowing (below). The native
emitter changes the JSON representation, so output is not byte-identical:

- Formatting uses four spaces, reordered keywords and no final newline.
- Named helpers and enums move into `$defs`, with corresponding local
  references. The four original definitions have PascalCase names:
  `Scenario`, `InterceptorRule`, `ApprovalRule`, and `Expect`.
- Closed objects use `unevaluatedProperties: { "not": {} }` instead of
  `additionalProperties: false`. All properties that the conditionals can
  evaluate are already declared on their enclosing object, so the accepted
  property set is unchanged.
- Open maps use `unevaluatedProperties: {}` instead of
  `additionalProperties: true`. Empty open objects gain `properties: {}`.
- Unconstrained values use `{}` instead of `true`; empty `required: []`
  is omitted.
- The nullable identity-provider enum becomes an `anyOf` of two string
  constants and null. Posture outcome enums gain the redundant
  `type: "string"`.

Schema identity, external references, required properties, defaults, titles
and descriptions are preserved. Accepted values are preserved except for one
deliberate narrowing: `introduced_in` was any `MAJOR.MINOR` string or
`draft`; it is now the `IntroducedIn` enum, exactly `"0.1"` or `"draft"`.
Add a member to that enum when a specification version is released.

The draft vector contract already references
`https://responsibleai.github.io/agent-hooks/schema/draft/verdict.schema.json`,
which the draft spec no longer emits. That dangling reference is deliberately
unchanged. The existing advisory draft CI command (`ajv validate` with
`--spec=draft2020 -c ajv-formats` and all `spec/draft/schema/generated/`
references) therefore still fails to resolve it. Fixing or substituting that
contract belongs in a separate behavior change; do not add a permissive
production fallback here.
