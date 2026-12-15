# Agent Hooks specification versions

A specification version is `MAJOR.MINOR`, the same number as the wire
string `agent-hooks/MAJOR.MINOR`. Released versions live in
`spec/<MAJOR.MINOR>/`; the working text lives in [`draft/`](draft/) and
is the version `draft`, wire string `agent-hooks/draft`.

| Version | Status | Release date | Wire version | Specification | Schemas |
| --- | --- | --- | --- | --- | --- |
| [0.8](0.8/) | Released | 2026-12-10 | `agent-hooks/0.8` | [AGENT-HOOKS-0.8.md](0.8/AGENT-HOOKS-0.8.md) | [schema/](0.8/schema/) |
| [0.1](0.1/) | Superseded | 2026-10-22 | `agent-hooks/0.1` | [AGENT-HOOKS-0.1.md](0.1/AGENT-HOOKS-0.1.md) | [schema/](0.1/schema/) |
| [draft](draft/) | Draft | — | `agent-hooks/draft` | [AGENT-HOOKS-DRAFT.md](draft/AGENT-HOOKS-DRAFT.md) | [schema/](draft/schema/) |

0.1 is the text the SDKs shipped against at the `v0.1.0-beta.3` tag,
read in unchanged except for its header line. The draft is the version
`draft`. It changes without notice and is never claimed. A cut copies
it to a numbered version and the numbered copy gets its own wire
string. The 0.8 release does not change the specification versions
the SDKs support ([VERSIONING.md](../VERSIONING.md)).

Each folder is a complete specification bundle with the same layout:

- `AGENT-HOOKS-<MAJOR.MINOR>.md`, or `AGENT-HOOKS-DRAFT.md` in the draft:
  the normative text. Its header line reads
  `**Status:** Released · **Version:** \`X.Y\` · **Date:** YYYY-MM-DD`
  for a version and `**Status:** Draft · **Version:** \`DRAFT\`` with a
  date for the draft. Alpha and beta never appear in a header.
- `DECLARATION-VERSIONS.md` (0.1 only): host declaration contract
  versions; 0.8 and the draft version their declarations by `spec`
- `declaration-errors.json` and `reserved-reasons.json` (frozen 0.1
  only): hand-maintained inventories. 0.8 and the draft define these
  vocabularies as TypeSpec enums instead, generated to
  `schema/generated/DeclarationErrorCode.json`, `HostErrorReason.json`
  and `HostWarningReason.json`
- `schema/`: the normative JSON Schemas, generated from TypeSpec in 0.8
  and the draft, and from TypeScript in the frozen 0.1 bundle. All keep
  source under `src/` and output under `generated/`. TypeSpec bundles use
  `<Type>.json` documents, including per-hook `*Request.json` roots;
  0.1 retains its derived `strict-contexts/` schemas. All keep examples under
  `examples/<Type>/<example>.json`, and the path grammar. See
  [`draft/schema/README.md`](draft/schema/README.md) for how to edit,
  generate and check TypeSpec bundles. 0.1 retains its original TypeScript source
  for historical reference, but its committed schemas are no longer regenerated;
  its schemas are instance-equivalent to the ones
  the tag shipped ([RELEASING.md](../RELEASING.md)).

After `pnpm install` at the repository root, from `spec/scripts` run
`node check-schema-examples.mjs` to validate the examples of
every bundle, or name one bundle to limit the run. CI runs the full
check; a symbolic link under `examples/` fails.

## Working on the specification

Make normative changes in `draft/`. Edit schema shapes in
`draft/schema/src/` and regenerate `draft/schema/generated/` with
`pnpm generate` at the repository root; the generator and its
drift check target `draft/` by default.

Released folders are immutable records of a release. The `change-class`
fails a pull request that changes any `MAJOR.MINOR` folder
that already exists on its base branch, with one exception: a new
regular `.json` file under `<version>/schema/examples/<Type>/` may be
added, because an example illustrates a schema without changing it. A
modified or deleted file anywhere in a released folder, and any other
new file, fail the check, as does a symbolic link, a submodule or a
hidden file anywhere under a bundle. `spec/scripts/` holds tooling, not a
bundle. Make other changes in `draft/` and
release a new version ([RELEASING.md](../RELEASING.md)); adding a new
version folder is allowed. The check reports on every pull request but
is not yet in the required set, so a red result still needs a reviewer
to act on it.
