# Releasing

A reviewed release PR selects a spec + conformance cut, individual SDKs, or both. Merging does not publish SDK packages or create tags. See [release authorization](#release-authorization) before creating **any** tag.

## Release a specification version

A specification version `X.Y` is a frozen copy of the draft. Pick `X.Y`
from the bump table in VERSIONING.md: MINOR for an additive draft,
MAJOR for a breaking one. Cut it in one spec-only pull request.

1. Agree on the draft revision and the vectors that belong in this release
   before running the cutter. It freezes the whole suite at that revision.
   The numbered spec and conformance suite use their own schema IDs and wire
   version. Every vector under `conformance/draft/vectors/` is marked
   `introduced_in: draft`, and schema-lint enforces it; the cutter stamps
   `X.Y` into each copy and leaves the draft source as it is. The cutter rewrites
   `host_declaration.spec` when it equals `agent-hooks/draft`, even in
   refusal vectors. A missing or unsupported version stays that way so
   the numbered loader sees the intended error. The cutter compiles the
   numbered schemas and validates every vector before it installs either
   folder. If validation fails, fix the draft input and rerun the cut.

   ```bash
   pnpm install --frozen-lockfile
   pnpm --dir spec/scripts run cut X.Y --date YYYY-MM-DD
   ```

   Use this command in place of `python3 scripts/cut-spec-version.py`.
   Finish any pending Python cut with its original checkout before switching.
   Run one cutter at a time in a private checkout on a filesystem that
   supports hard links, stable inode numbers and birth times. The cutter
   validates both bundles in staging, then copies their files without
   overwriting anything. Don't edit or stage either numbered folder until
   the command succeeds. On an install error, the cutter rolls back the
   entries it created during that attempt if it can still identify them.
   Rerun with the same version and date. After an abrupt stop, the cutter
   checks both numbered trees against its ownership journal before writing
   to either one. Each output directory must still have its recorded
   identity and its temporary `.cut-owner` link. If the cutter can't
   identify an entry, inspect it and move it outside both numbered trees
   before retrying. You can keep that copy; its files won't share writes
   with the numbered release.
   Don't delete the pending journal or its staging folder. An exit before
   installation or after both bundles are complete can leave an unused
   `.cut-stage-*` folder.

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
7. Run the release checks from the repository root:

   ```bash
   pnpm install
   python3 scripts/check-spec-versions.py
   python3 scripts/check-released-specs-immutable.py origin/main HEAD
   python3 scripts/check-version-consistency.py
   python3 scripts/check-file-headers.py
   python3 -m unittest discover -s scripts -p "test_*.py"
   pnpm --dir spec/scripts run typecheck:cut
   pnpm --dir spec/scripts test
   pnpm --filter @agent-hooks/docs test
   pnpm --filter @agent-hooks/docs build
   mapfile -t refs < <(find spec/draft/schema/generated -name '*.json' | sed 's/^/-r=/')
   pnpm exec ajv validate --spec=draft2020 -c ajv-formats \
     -s conformance/schema/generated/vectors.schema.json "${refs[@]}" \
     -d "conformance/draft/vectors/*.json"
   node spec/scripts/check-schema-examples.mjs
   git add spec/X.Y && rm -rf spec/X.Y/schema/generated && pnpm exec tsp compile spec/X.Y --emit @typespec/json-schema && git diff --exit-code spec/X.Y && test -z "$(git ls-files --others --exclude-standard spec/X.Y)"
   for bundle in spec/[0-9]*.[0-9]*; do
     pnpm --dir spec/scripts run check:cut "${bundle#spec/}" || exit 1
   done
   ```

   This checks every numbered suite, including the new one, against its
   own schemas. The example check also covers the draft. SDK
   runners use the released 0.1 suite by default. The advisory
   `draft-tests` job runs every vector in `conformance/draft/` under the
   draft, including IDs also present in the released suite, and does not
   block the required 0.1 SDK checks. A new specification folder or
   conformance suite passes the released-folder guard if it did not
   exist on `main`; after the merge both are frozen. Only new regular
   `.json` files under the specification folder's
   `schema/examples/<Type>/` may be added.
8. Reproducibility. A reviewer reruns the cut on the pull request's
   merge base and diffs the result against the pull request:

   ```bash
   git worktree add --detach ../cut-check "$(git merge-base origin/main HEAD)"
   (cd ../cut-check && pnpm install --frozen-lockfile \
     && pnpm --dir spec/scripts run cut X.Y --date YYYY-MM-DD \
     && pnpm exec tsp compile spec/X.Y --emit @typespec/json-schema)
   diff -r ../cut-check/spec/X.Y spec/X.Y && diff -r ../cut-check/conformance/X.Y conformance/X.Y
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

9. When Pages is enabled, merging the paired cut publishes its documentation.
   The release plan recognizes the new numbered spec and conformance suite
   together; it never creates or regenerates either. Follow the signed-tag
   procedure below, including protecting `refs/tags/spec/*` before the first
   push. The tag starts no workflow.

## Release the SDKs

| Track | Version to bump | Also update / release contents |
| --- | --- | --- |
| typescript | `sdk/typescript/package.json` | binding Cargo manifest/lock, five platform manifests and generated binding.js; loader + five native npm packages |
| python | `sdk/python/pyproject.toml` | binding Cargo manifest/lock (SemVer spelling); PyPI agent-hooks-sdk wheels + sdist |
| rust | `sdk/rust/Cargo.toml` workspace | Rust, TS and Python Cargo locks record the local core's version; only agent-hooks-sdk goes to crates.io, not the private FFI or binding crates |
| go | `sdk/go/VERSION` | module github.com/responsibleai/agent-hooks/sdk/go; v2+ requires the corresponding module path change |
| csharp | `sdk/csharp/Directory.Build.props` | one managed ResponsibleAI.AgentHooks nupkg with contracts; no native assets |
| spec | new `spec/X.Y` **and** `conformance/X.Y` | tag spec/X.Y, no registry upload |

Use stable X.Y.Z or alpha.N, beta.N, rc.N; Python spells these aN, bN, rcN.
Versions must increase on their own tracks. Refresh affected locks and install
pins, regenerate the TypeScript loader with the normal native build, and record
consumer-facing changes in CHANGELOG.md. Changing only Rust selects only Rust,
even when both binding locks change. Bumping Python and Go selects exactly two
tags. Draft edits, docs, unmapped files, unchanged versions and initial planner
installation select nothing. A baseline is not a request to ship beta.4.

## Release authorization

1. Merge an independently approved bump PR into protected main. In its **Release
   plan** summary, inspect the selected tracks. The main push prints exact
   commands at the merge SHA; the PR preview uses a placeholder. Squash merge
   the release PR (or rebase a single-commit PR); refresh it against main before
   final approval because the approved and merged trees must be identical.
   The planner compares the
   reviewed result to its first parent, not a series of intermediate bumps.
2. Run the printed pre-tag dispatch **from main** and wait for its selected
   artifact builds and validation. Per the existing gate, a supported released
   wire version needs an ancestor spec/X.Y tag; bootstrap historical spec/0.1
   separately at the reviewed commit that landed it, never at today's main.
   C# uses draft contracts rather than the four cores' supported list.
3. A maintainer signs the exact printed annotated tag with an approved SSH
   signing key (`git config gpg.format ssh`, as used by the historical beta.3
   tag) and pushes that tag alone. Do not copy a tag, retarget it, or sign from a
   PR head. For Go, **pushing the tag is publication**: proxies can cache it
   indefinitely before any GitHub job runs. Require the successful pre-tag
   build and restrict creation, updates and deletions of sdk/go/v* beforehand.
   An administrator must confirm that setup with `GO_RELEASE_TAGS_PROTECTED=true`
   for the Go pre-tag check; the variable is not itself a ruleset.
   A Go module download does not include the sibling Rust crate/header: build
   and deploy the FFI library and supply CGO_CFLAGS pointing to its matching
   include directory, in addition to CGO_LDFLAGS and the runtime library path.
4. A maintainer dispatches the printed completion command on main. The read-only
   gate checks the merge is on main, the associated main PR had an independent
   approval of its final head before merge, its version diff selects this tag,
   and the signed tag names that exact commit and track. Only the read-only
   authorization job checks out main. It exports the reviewed commit as an
   immutable run artifact; build jobs check its commit before materializing
   files and do not restore or save shared dependency caches. Each dispatch builds
   and completes **one** track. Spec and Go use the signed git tag itself as
   their release record; no GitHub Release object or follow-on tags are created.
   Rehearsals never upload to registries. No PR, push, or legacy root tag invokes
   registry publication.

### One-time maintainer setup (not performed by this change)

- Restrict `release-tracks` deployments to **main only**, require independent
  human reviewers and prevent self-review; do not grant any registry rights to
  `release-rehearsal`. Set repository variable `RELEASE_ALLOWED_SIGNERS` to
  OpenSSH allowed_signers lines with the **public** signing keys of authorized
  maintainers, after checking their fingerprints out of band. Restrict each
  entry to the git namespace; promptly remove revoked or retired keys. Set
  `RELEASE_OPERATORS` to a space-separated allowlist of human maintainer
  logins (no bots/service accounts); both dispatch and rerun actors must match.
  Use `TRACK_RELEASES_ENABLED=true` only after all controls are in place.
- The existing `refs/tags/v*` creation/update/deletion ruleset covers the four
  `v-<language>-…` tags, **not** spec/* or sdk/go/v*. Protect both namespaces
  with equivalent maintainer restrictions. Do not enable a workflow identity
  to bypass them. Only humans should be allowed to dispatch and approve releases.
- Revoke the old release.yml trusted publishers and credentials, and remove old
  tag deployment permissions **before** migration. Old tags/commits contain old
  workflow code: deleting it from main does not revoke registry access. Configure
  the new release-tracks.yml + release-tracks environment at PyPI and crates.io,
  and for the npm loader and all five platform packages (allow channel dist-tags).
  Bootstrap registry ownership separately if trusted publishing is unavailable.
- Set `CSHARP_NUGET_SOURCE` in the protected environment to the *explicitly
  authorized* HTTPS v3 feed. No source means no push. The exact public nuget.org
  index opts into NuGet trusted publishing with `NUGET_USER`; an internal source
  uses its own scoped `CSHARP_FEED_API_KEY` and, if required, native NuGet
  `CSHARP_FEED_CREDENTIALS` for ReleaseFeed. Keep credentials environment-scoped;
  never infer a destination, fall back to public, or publish symbols implicitly.
- Do not overwrite or silently accept duplicate registry versions. A retry before
  upload can reuse the same signed tag in a **fresh dispatch**; Actions job
  reruns cannot upload. If any file/package was accepted, stop,
  reconcile registry provenance and missing artifacts, and normally make a new
  reviewed bump; npm will not retag an existing version. Never delete or move a
  signed tag to retry.
