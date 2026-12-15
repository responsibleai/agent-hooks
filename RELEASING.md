# Releasing

The specification (`spec/<MAJOR.MINOR>`), coordinated Rust/Python/TypeScript/Go
SDKs (`v<version>`) and C# SDK (`v-csharp-<version>`) have independent release
tracks ([VERSIONING.md](VERSIONING.md)). Both SDK tag formats match the existing
`refs/tags/v*` ruleset and the `release` environment's `v*` tag policy. The
same `.github/workflows/release.yml` routes each tag to just one track. The
workflow's header describes the one-time trusted-publisher setup per
registry; all registries use OIDC, no tokens. Publish jobs run in the
`release` environment.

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
   workspace package and resolves TypeSpec imports from the repository root.
   Keep packages imported by the copied TypeSpec source in the root
   `devDependencies`, even when only the JSON Schema emitter runs.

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
   the draft. It also publishes each bundle's `REFERENCE.md` when present.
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
     -s conformance/draft/schema/generated/vectors.schema.json "${refs[@]}" \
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

9. With Pages enabled, merging `spec/X.Y/` into `main` publishes that
   version's docs. Tag the merge commit afterward. The
   `spec/X.Y` tag starts no workflow. Only repository admins and
   maintainers may create it: extend the `release-tags-restricted`
   ruleset to `refs/tags/spec/*` before the first push. `spec/0.1`
   goes on the commit that merges the 0.1 folder.

   ```bash
   git tag -s spec/X.Y <merge-sha> -m "Agent Hooks specification X.Y"
   git push origin spec/X.Y
   ```

## Release Node contracts

`@responsibleai/agent-hooks-contracts` exposes only draft types and releases
independently of the native loader and platform packages. Set an `alpha`,
`beta`, or `rc` preview version in `sdk/typescript/packages/contracts/package.json`.
The SDK release workflow does not run on contracts tags or publish these types.
Merge the independent workflow and removal of the old npm path together.

1. Once that combined change is on `main`, dispatch **Release Node contracts**
   (`release-node-contracts.yml`) from `main` with `publish=false`. Record the
   successful run's commit and tested tarball SHA-256.
2. Before granting registry trust, a maintainer sets up the GitHub
   `release-contracts` environment with deployments restricted to the `main`
   branch and no tags. Leave the native SDKs' `release` environment unchanged.
   Verify the `v*` tag rules and configure the public SSH signing keys in the
   `RELEASE_ALLOWED_SIGNERS` repository variable (OpenSSH `allowed_signers`
   format).

   If npm requires a first manual publication, handle it separately: use only
   an unexpired artifact from a successful `publish=false` dispatch of this
   workflow on official `main` at or after the combined change. Record its run
   and artifact IDs and commit. Verify the tarball SHA-256 against the run log;
   publish those exact bytes on the matching preview channel with scripts
   disabled. Compare npm's `dist.integrity` with the downloaded tarball's
   `sha512-<base64 digest>` and check the channel. Record this bootstrap as an
   untagged release without Actions provenance. Use a new version for the
   first automated release after bootstrap.

   Configure npm trusted publishing for repository `responsibleai/agent-hooks`,
   workflow `release-node-contracts.yml`, environment `release-contracts`, with
   direct publish allowed. No dist-tag management permission or stored token
   is needed.
3. Check that `main` still points at the rehearsed commit. Create and push
   its SSH-signed annotated tag `v-contracts-node-<SemVer version>`, then
   dispatch on `main` with `publish=true`. The tag alone does not publish.
   If `main` moves before dispatch, record the unused tag and rehearse a
   new preview version. Never move the tag.
4. Verify npm's `dist.integrity` against the publish run's tarball and check the
   matching `alpha`, `beta`, or `rc` dist-tag. This workflow does not update
   `latest`. If the registry response is lost or the version exists, check
   the published integrity before taking further action; never retry blindly.
   To stop future releases, disable the workflow or remove its npm trust.
   If an uploaded preview is broken, a maintainer can deprecate that version
   and restore or remove the affected npm preview dist-tag without touching
   `latest`. Publish the correction as a new version.

## Release the SDKs

This is the coordinated `legacy` track. For NuGet, use
[Release the C# SDK](#release-the-c-sdk) instead.

### Before the tag

1. Bump the version on every surface through one PR, with a
   `CHANGELOG.md` entry that names the tag (the `Unreleased SDK`
   section becomes the tag's dated section):
   - `sdk/rust/Cargo.toml` and `sdk/rust/Cargo.lock`
   - `sdk/python/Cargo.toml`, `sdk/python/Cargo.lock`,
     `sdk/python/pyproject.toml`
   - `sdk/typescript/packages/agent-hooks/Cargo.toml`,
     `sdk/typescript/packages/agent-hooks/Cargo.lock`,
     `sdk/typescript/packages/agent-hooks/package.json`,
     `sdk/typescript/npm/*/package.json`
   - install pins in `README.md` and the participating SDKs' READMEs

   Run `pnpm install` from the repository root to refresh `pnpm-lock.yaml`
   after manifest changes.

   The draft's header says Status Draft and Version DRAFT with the date
   of its last change; no SDK tag edits it.

   An SDK release does not cut a specification version.
   `SUPPORTED_SPEC_VERSIONS` in the Rust, TypeScript, Python and Go
   cores names the `spec/<entry>/`
   folders whose contexts the SDK accepts, released versions and the
   draft (`["0.1", "draft"]` today). The draft entry is how an SDK
   carries text no released version holds; a host that wants it names
   `agent-hooks/draft`. Add or drop an entry in all four cores together,
   with its rules in the Rust core's `SpecVersion`. The C# SDK selects
   one compiled bundle separately and has no such list.

   Regenerate `sdk/typescript/binding.js` after the bump (`pnpm run
   build:native` in `sdk/typescript`); the napi version strings it
   embeds come from `package.json`, and the CI `typescript` job fails
   on drift.
   Add the tag's row to the table in
   [VERSIONING.md](VERSIONING.md#sdk-releases-and-the-versions-they-support)
   with the supported specification versions, the accepted host
   declaration versions and the current one.
   Run `python3 scripts/check-version-consistency.py`; the CI `lint`
   job runs the same check, and the first job of the release workflow
   runs `--track legacy` on the tag and on legacy dry runs. It fails
   when the coordinated SDKs disagree, when a supported entry is neither a `spec/<X.Y>/`
   folder nor the draft, when no entry is released, when no table row
   accepts the current declaration version, or when the row for the
   current SDK version lists other entries than the cores do, and, with
   `--require-spec-tags`, when a released entry has no `spec/<X.Y>` tag
   on an ancestor of the tagged commit. So `spec/0.1` must be pushed
   before the next SDK tag; it goes on the commit that merges the 0.1
   folder. That job validates each versioned conformance suite against
   its matching schema bundle, plus the examples of every bundle
   against that bundle's own schemas, because a release ships against
   0.1 and the draft.
2. Run the bench suite and compare against the latency budget in
   [ARCHITECTURE.md](ARCHITECTURE.md#latency-budget). CI does not gate
   on it; this step is the regression check.

   ```bash
   cd sdk/rust && cargo bench -p agent-hooks-sdk
   ```

3. Dry run: Actions, `release`, Run workflow with `track: legacy` and
   `dry_run: true` on `main`. This builds the coordinated artifacts (five Python wheels and the
   sdist, the crate package, five napi bindings, and the Go
   build and tests). It uploads the build
   artifacts to the run, publishes nothing and attests nothing. The legacy
   registry jobs still require the `release` environment. If its branch
   policy excludes `main`, rehearse on an eligible legacy tag instead.

### Tag

Tag the merged version-bump commit on `main` and push the tag. Only
repository admins and maintainers can create `v*` tags (ruleset
`release-tags-restricted`). The push starts the release workflow.

```bash
git tag -s v<version> -m "agent-hooks <version>"
git push origin v<version>
```

The release gate requires this tag to be exactly `v` followed by the
shared SDK version in its SemVer spelling. A mismatch stops the workflow
before artifact builds or publication. This also applies to manual runs
on tags, including dry runs; manual branch dry runs do not require a tag.

### What the tag run publishes

- crates.io `agent-hooks-sdk`
- PyPI `agent-hooks-sdk` (five platform wheels and the sdist)
- npm `@responsibleai/agent-hooks` plus five platform packages
  `@responsibleai/agent-hooks-<platform>`. Every version publishes
  under the `latest` dist-tag, pre-releases included, so a plain
  `npm install` gets the newest release. A pre-release also gets a
  channel tag from its label: `alpha` for `-alpha.N`, `beta` for
  `-beta.N`, `rc` for `-rc.N`, `next` for any other label. Stable
  versions carry only `latest`.
- Go: nothing. The `go` job builds and tests `sdk/go` as a consumer
  would see it. See the next section.

Each registry leg produces build provenance and an SBOM. Every legacy leg
skips versions and files that already exist, so a rerun after a
partial failure is safe, and a non-dry dispatch on the tag ref appends
missing artifacts. The workflow creates no GitHub Release object.

### Go module tag

Go resolves a subdirectory module's versions from tags prefixed with
that directory. The module `github.com/responsibleai/agent-hooks/sdk/go`
therefore needs a `sdk/go/v<version>` tag per release; the root tag
does not reach it. No such tag has been pushed for any release, so the
module proxy lists no versions and consumers pin by commit hash.

Whether to add this tag as a release step is still open. If adopted,
push it after the root tag, pointing at the same commit:

```bash
git tag -s sdk/go/v<version> v<version>^{} -m "agent-hooks Go SDK <version>"
git push origin sdk/go/v<version>
```

This tag is outside the `release-tags-restricted` ruleset
(`refs/tags/v*` only) and starts no workflow. It only makes the version
visible to `go get` and the module proxy. Today any collaborator with
write access can push `sdk/go/v0.1.0`, Go consumers will resolve it as
a release, and proxy.golang.org caches it for good; so before the first
push, extend the ruleset (or add one) to `refs/tags/sdk/go/v*`, and
keep the rule that the Go tag points at the root tag's commit.

### After the release

Check each registry shows the version:

```bash
curl -sf https://index.crates.io/ag/en/agent-hooks-sdk | grep -c '"vers":"<version>"'
curl -sf https://pypi.org/pypi/agent-hooks-sdk/json | python3 -c 'import json,sys; print(sorted(json.load(sys.stdin)["releases"]))'
npm view @responsibleai/agent-hooks versions
npm dist-tag ls @responsibleai/agent-hooks
go list -m -versions github.com/responsibleai/agent-hooks/sdk/go
```

Check the npm dist-tags. The workflow publishes under `latest` and,
for a pre-release, adds the channel tag on the loader and the five
platform packages. The channel tag relies on "Allow npm dist-tag" being enabled on the trusted publisher configuration (npmjs.com > package > Settings > Trusted Publisher) of every package, which it is today for

- `@responsibleai/agent-hooks`
- `@responsibleai/agent-hooks-linux-x64-gnu`
- `@responsibleai/agent-hooks-linux-arm64-gnu`
- `@responsibleai/agent-hooks-darwin-x64`
- `@responsibleai/agent-hooks-darwin-arm64`
- `@responsibleai/agent-hooks-win32-x64-msvc`

If that setting is ever lost, the dist-tag step fails the release; re-enable it and re-run the tag workflow, or add the tag by hand. Run this from an npm login
with 2FA, not a stored automation token:

```bash
V=<version>
TAG=<alpha|beta|rc|next>
for p in agent-hooks agent-hooks-linux-x64-gnu agent-hooks-linux-arm64-gnu \
         agent-hooks-darwin-x64 agent-hooks-darwin-arm64 \
         agent-hooks-win32-x64-msvc; do
  npm dist-tag add "@responsibleai/$p@$V" "$TAG"
done
```

The same loop with `latest` moves `latest` back when a withdrawn
version held it (`npm deprecate` marks the version; it does not move
the tag). Check with `npm dist-tag ls @responsibleai/agent-hooks`.

Then update the supported-versions table in
[SECURITY.md](SECURITY.md) to the new tag.

## Release the C# SDK

1. In `sdk/csharp/Directory.Build.props`, set `<Version>` to the proposed
   NuGet version and `<AgentHooksSpecVersion>` to the released `MAJOR.MINOR`
   bundle. Regenerate the contracts when changing editions. Add the exact
   tag and edition to the [C# SDK table](VERSIONING.md#c-sdk-nuget-track).
   Merge these changes before rehearsing the release. Neither a draft
   edition nor a legacy `v<version>` tag can publish NuGet.

2. Set `VERSION` to that exact package version. From the repository root:

   ```bash
   TAG="v-csharp-${VERSION:?Set VERSION to the proposed NuGet version}"
   gh workflow run release.yml --ref main -f track=csharp -f dry_run=true -f expected_version="$VERSION"
   gh run list --workflow release.yml --event workflow_dispatch --branch main
   gh run watch "$DRY_RUN_ID" --exit-status   # select the run just dispatched
   SHA=$(gh run view "$DRY_RUN_ID" --json headSha --jq .headSha)
   ```

   Check the run's commit, unfiltered .NET tests, package verification,
   offline consumer and `csharp-nuget-candidate` artifact. The gate checks
   the numbered bundle's Released header, vectors and schema examples.
   If `spec/<edition>` exists, it must be an ancestor of the commit; if
   it does not yet exist, the gate reports this explicitly. No spec-tag
   ruleset or NuGet trusted-publisher changes are needed. A branch dispatch
   with `dry_run=false` is rejected; a tag dispatch must select its tag's track.
   Only C# dispatches accept `expected_version`.

3. Tag **the rehearsed commit**, not a moving `main`. Verify the signed tag
   before pushing; the push starts the publishing run.

   ```bash
   git tag -s "$TAG" "$SHA" -m "ResponsibleAI.AgentHooks $VERSION" \
     && git tag -v "$TAG" \
     && test "$(git rev-parse "$TAG^{commit}")" = "$SHA" \
     && git push origin "refs/tags/$TAG"
   gh run list --workflow release.yml --event push --commit "$SHA"
   ```

   The tag run tests and packs its own candidate. The `csharp-publish` job in the
   `release` environment downloads that candidate, verifies its SHA-256,
   attests those bytes, then uses NuGet OIDC to push that one `.nupkg`.
   A duplicate version is an error. On a timeout or conflict, **do not
   retry blindly**: reconcile the registry with the tag-run artifact first.
   NuGet package versions cannot be overwritten.

4. After NuGet indexing, verify both the original attested candidate and
   the NuGet.org repository-signed download. Use a fresh directory, set
   `TAG_RUN_ID` to the **tag** run above, and retain `TAG`, `SHA` and `VERSION`:

   ```bash
   gh run watch "$TAG_RUN_ID" -R responsibleai/agent-hooks --exit-status
   gh run download "$TAG_RUN_ID" -R responsibleai/agent-hooks -n csharp-nuget-candidate -D candidate
   PKG="ResponsibleAI.AgentHooks.$VERSION.nupkg"
   (cd candidate && sha256sum -c SHA256SUMS.txt)
   gh attestation verify "candidate/$PKG" --repo responsibleai/agent-hooks \
     --signer-workflow responsibleai/agent-hooks/.github/workflows/release.yml \
     --source-ref "refs/tags/$TAG" --source-digest "$SHA"

   lower=$(printf '%s' "$VERSION" | tr '[:upper:]' '[:lower:]')
   curl -fsSL "https://api.nuget.org/v3-flatcontainer/responsibleai.agenthooks/$lower/responsibleai.agenthooks.$lower.nupkg" -o "$PKG"
   dotnet nuget verify --all "$PKG"
   python3 - "candidate/$PKG" "$PKG" <<'PY'
   import sys, zipfile
   with zipfile.ZipFile(sys.argv[1]) as candidate, zipfile.ZipFile(sys.argv[2]) as published:
       names = candidate.namelist()
       if sorted(published.namelist()) != sorted([*names, ".signature.p7s"]):
           sys.exit("NuGet package entries differ beyond the repository signature")
       if any(candidate.read(name) != published.read(name) for name in names):
           sys.exit("NuGet payload differs from the attested candidate")
       print("All published payload entries match the attested candidate")
   PY
   ```

   Repository signing changes the archive digest; verify the GitHub
   attestation against the unsigned tag-run artifact, not the signed download.
