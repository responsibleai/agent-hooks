# Releasing

Two trains release from this repository on their own schedules
([VERSIONING.md](VERSIONING.md)): the specification, as a frozen
`spec/<MAJOR.MINOR>/` folder marked by a `spec/<MAJOR.MINOR>` tag, and
the .NET SDK, from one root tag `vX.Y.Z[-pre.N]` that the
release workflow (`.github/workflows/release.yml`) publishes. The
workflow's header describes the one-time trusted-publisher setup for
NuGet, which uses OIDC, no tokens. Publish jobs run in the
`release` environment.

## Release a specification version

A specification version `X.Y` is a frozen copy of the draft. Pick `X.Y`
from the bump table in VERSIONING.md: MINOR for an additive draft,
MAJOR for a breaking one. Cut it in one spec-only pull request.

1. Run the cut script. It copies `spec/draft/` to `spec/X.Y/`, renames
   the text to `AGENT-HOOKS-X.Y.md`, sets the title and the header line
   to Released, `X.Y` and the date, drops the draft banner, rewrites the
   draft wire string `agent-hooks/draft` to `agent-hooks/X.Y` in every
   text file of the copy, and rewrites the copy's `spec/draft/`
   self-references. The draft itself does not change; it keeps
   `agent-hooks/draft`. The script prints what remains.

   ```bash
   python3 scripts/cut-spec-version.py X.Y
   ```

2. Regenerate the copy's schemas under their own id path,
   `https://responsibleai.github.io/agent-hooks/schema/vX.Y/`. The
   version cut sets the TypeSpec `@baseUri`.
   A published path is
   immutable, so the staging of the site fails when two bundles bring
   different bytes to one path.

   ```bash
   pnpm install && pnpm exec tsp compile spec/X.Y --emit @typespec/json-schema
   ```

   Only the JSON Schema emitter runs for a released bundle. Whether language
   emitters also generate contracts for released versions is still open
   (#225); the copy's `tspconfig.yaml` is the draft's, unchanged. The cut
   leaves out the draft's `package.json`: a released bundle is not a
   workspace package and compiles with the repository root's TypeSpec.

3. In `spec/draft/AGENT-HOOKS-DRAFT.md`, point the banner at the new
   version: `The latest released version is [X.Y](../X.Y/AGENT-HOOKS-X.Y.md).`
   The header keeps Status Draft and Version DRAFT, with the date of
   the change.
4. In `spec/README.md`, add the row for `X.Y` with the status
   "Released" and the date, and set the previous version to
   "Superseded". In `README.md`, point the status line and the "Read
   next" sentence at the new folder. Move prose links from the
   previous version to `X.Y` unless the document cites the older text
   on purpose (`grep -rn 'spec/<previous>/' --exclude-dir=spec .`).
   Machine consumers read `spec/draft/` and do not move.
5. In `CHANGELOG.md`, rename the "Unreleased specification" section to
   "Specification X.Y — YYYY-MM-DD" and start a new empty one. In each
   proposal whose text is in the cut, change `(in draft)` to
   `(released in X.Y)` on its Status line.
6. The site needs no edit: the `pages` workflow publishes every version
   folder at `/spec/X.Y/` with its schemas at the path their `$id`
   names, and lists the versions in the navigation, newest first, then
   the draft.
7. Run the checks that read the new folder; the `lint`,
   `schema-lint`, `change-class` and `pages` jobs run
   the same commands (install the root pnpm workspace first):

   ```bash
   pnpm install
   python3 scripts/check-spec-versions.py
   python3 scripts/check-released-specs-immutable.py origin/main HEAD
   python3 scripts/check-version-consistency.py
   python3 scripts/check-file-headers.py
   python3 -m unittest discover -s scripts -p "test_*.py"
   pnpm --filter @agent-hooks/docs test
   pnpm --filter @agent-hooks/docs build
   for version in 0.1 draft; do
     root="spec/$version/schema/generated"
     mapfile -t refs < <(find "$root" -name '*.json' | sed 's/^/-r=/')
     pnpm exec ajv validate --spec=draft2020 -c ajv-formats \
       -s "conformance/$version/vectors.schema.json" "${refs[@]}" \
       -d "conformance/$version/vectors/*.json"
   done
   cd spec/scripts
   node check-schema-examples.mjs
   cd ../..
   git add spec/X.Y && rm -rf spec/X.Y/schema/generated && pnpm exec tsp compile spec/X.Y --emit @typespec/json-schema && git diff --exit-code spec/X.Y && test -z "$(git ls-files --others --exclude-standard spec/X.Y)"
   ```

   Each suite validates only against its matching schema bundle. The
   advisory `draft-tests` job runs every vector in `conformance/draft/`
   under the draft, including IDs also present in the released suite,
   and does not block the required checks. A new specification folder or
   conformance suite passes the released-folder guard if it did not
   exist on `main`; after the merge both are frozen. Only new regular
   `.json` files under the specification folder's
   `schema/examples/<Type>/` may be added.
8. Reproducibility. A reviewer reruns the cut on the pull request's
   merge base and diffs the result against the pull request:

   ```bash
   git worktree add /tmp/cut-check origin/main
   (cd /tmp/cut-check && python3 scripts/cut-spec-version.py X.Y --date YYYY-MM-DD \
     && pnpm install && pnpm exec tsp compile spec/X.Y --emit @typespec/json-schema)
   diff -r /tmp/cut-check/spec/X.Y spec/X.Y && echo reproducible
   ```

   0.1 was not cut from the draft but built from the last SDK tag that
   touched the text, so its proof has three parts. The text is the
   tag's except its header line:

   ```bash
   git diff --stat v0.1.0-beta.3:spec/AGENT-HOOKS-0.1.md HEAD:spec/0.1/AGENT-HOOKS-0.1.md
   ```

   The schemas were generated from `spec/0.1/schema/src/`, the draft
   source with everything after 0.1 removed. The committed artifacts are
   frozen and no longer regenerated; their bytes and URLs must remain unchanged.
   They are instance-equivalent
   to the tag's hand-written schemas: the equivalence tool reports 0
   disagreements for every schema both sides have, and
   host-declaration-1.1 on neither side.

   ```bash
   mkdir -p /tmp/beta3/agent-context
   for f in $(git ls-tree -r --name-only v0.1.0-beta.3 spec/schema | grep '\.schema\.json$'); do
     git show "v0.1.0-beta.3:$f" > "/tmp/beta3/${f#spec/schema/}"
   done
   pnpm --dir spec/scripts run check:schema:equivalence --old /tmp/beta3 --new ../0.1/schema/generated
   ```

   The examples are the draft's that validate against those schemas
   (`node check-schema-examples.mjs 0.1` from `spec/scripts`). From 0.2 on, the
   byte proof above is the only one.

9. After the merge, tag the merge commit. The tag starts no workflow;
   Pages publishes on the push to `main`. Only repository admins and
   maintainers may create it: extend the `release-tags-restricted`
   ruleset to `refs/tags/spec/*` before the first push. `spec/0.1`
   goes on the commit that merges the 0.1 folder.

   ```bash
   git tag -s spec/X.Y <merge-sha> -m "Agent Hooks specification X.Y"
   git push origin spec/X.Y
   ```

## Release the SDK

### Before the tag

1. Bump the version in `sdk/csharp/Directory.Build.props` through one
   PR, with a `CHANGELOG.md` entry that names the tag (the
   `Unreleased SDK` section becomes the tag's dated section), and update
   the install pins in `README.md` and `sdk/csharp/README.md`.

   The draft's header says Status Draft and Version DRAFT with the date
   of its last change; no SDK tag edits it.

   An SDK release does not cut a specification version. The C# SDK
   compiles against the generated draft contracts and implements the
   draft only.
   Add the tag's row to the table in
   [VERSIONING.md](VERSIONING.md#sdk-releases-and-the-versions-they-support)
   when the supported specification versions, the accepted host
   declaration versions or the current one change.
   Run `python3 scripts/check-version-consistency.py`; the CI `lint`
   job runs the same check, and the first job of the release workflow
   reruns it with `--release-tag` on the tag and on every dry run on a
   tag. That job also validates each released conformance suite against
   its matching schema bundle, plus the examples of every released
   bundle against that bundle's own schemas.
2. Dry run: Actions, `release`, Run workflow with `dry_run: true` on
   `main`. This builds the nupkg, uploads the build artifacts to the
   run, publishes nothing and attests nothing.

### Tag

Tag the merged version-bump commit on `main` and push the tag. Only
repository admins and maintainers can create `v*` tags (ruleset
`release-tags-restricted`). The push starts the release workflow.

```bash
git tag -s v<version> -m "agent-hooks <version>"
git push origin v<version>
```

The release gate requires this tag to be exactly `v` followed by the
SDK version in `sdk/csharp/Directory.Build.props`. A mismatch stops the workflow
before artifact builds or publication. This also applies to manual runs
on tags, including dry runs; manual branch dry runs do not require a tag.

### What the tag run publishes

- NuGet `ResponsibleAI.AgentHooks`, managed-only. It bundles the generated
  `AgentHooks.Contracts` assembly, so there is no separate contracts package.

The package gets a provenance attestation and an SBOM. The push skips
versions that already exist, so a rerun after a partial failure is safe, and a non-dry dispatch on the tag ref appends
missing artifacts. The workflow creates no GitHub Release object.

### After the release

Check NuGet shows the version:

```bash
curl -sf https://api.nuget.org/v3-flatcontainer/responsibleai.agenthooks/index.json
```

Then update the supported-versions table in
[SECURITY.md](SECURITY.md) to the new tag.
