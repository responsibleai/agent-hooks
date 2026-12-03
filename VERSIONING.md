# Versioning

Two release trains share this repository: the specification and the
.NET SDK. Each has its own version, its own tag and its own procedure in
[RELEASING.md](RELEASING.md).

## The specification

A specification version is `MAJOR.MINOR`, the same number as the wire
string `agent-hooks/MAJOR.MINOR` that every context carries in `spec`.
There is no patch level and no pre-release suffix, and alpha or beta
never appear in a header: a wording fix waits for the next minor. The
released text lives frozen in `spec/<MAJOR.MINOR>/AGENT-HOOKS-<MAJOR.MINOR>.md`;
the working text is `spec/draft/AGENT-HOOKS-DRAFT.md`, whose header says
Status Draft, Version DRAFT and the date of its last change. The draft
is a version of its own, `draft`, with the wire string `agent-hooks/draft`.

The only released version is 0.1, the text the SDKs shipped against at
the `v0.1.0-beta.3` tag (2026-10-22), read into `spec/0.1/` unchanged
except for its header line. What the draft has added since (the
failure posture `on_error`, declaration contract 1.1, the reserved
warnings, the generated schema layout and the examples) becomes 0.2
when it is cut. The 0.1 text stays as released.

### Versioning rules

| Change in the draft | Next version |
| --- | --- |
| Additive: optional or namespaced fields, new vectors, new optional composition profiles, a new optional artefact with its own schema (the host declaration document, §7.7) | MINOR |
| Breaking: a required or conditional field change, an interception point added or removed, a change to the verdict shape, the composition semantics or the fail-closed semantics | MAJOR |

Conformance vectors track the specification and are additive within a
MINOR.

### The draft

The draft is the version `draft`. It changes without notice and is
never claimed. A cut copies it to a numbered version and the numbered
copy gets its own wire string. A context or a document of the draft
carries `agent-hooks/draft`, so a reader tells 0.1 from the draft by
that string. The .NET SDK implements the draft only (below).

### Specification folders

Released bundles live in `spec/<MAJOR.MINOR>/` and the working text in
`spec/draft/`; [spec/README.md](spec/README.md) lists every folder and
what each holds. Released folders are immutable.

A version is cut by a spec-only pull request
([RELEASING.md](RELEASING.md#release-a-specification-version)) and
marked after merge by the tag `spec/<MAJOR.MINOR>` on the merge commit.
The tag starts no workflow.

The CI schema checks cover every bundle, so a breaking draft change is
implemented under the draft's rules and leaves 0.1 alone. The .NET
SDK implements the draft only; its draft support is experimental and
may lag the latest draft.
Prose links cite the released text, `spec/0.1/`, and
the draft for what 0.1 does not define.

## The .NET SDK

### One tag, one version

The .NET SDK releases from one root tag `vX.Y.Z[-pre.N]` on this
repository, for example `v0.1.0-beta.4`. The release workflow
(`.github/workflows/release.yml`) runs on `v*` tags and publishes
the NuGet package `ResponsibleAI.AgentHooks` from that tag. Its version
lives in `sdk/csharp/Directory.Build.props` (SemVer).

`scripts/check-version-consistency.py` (CI `lint` job) reads that
version; in the release workflow, `--release-tag TAG` also requires
the root tag to be exactly `v` followed by it.
This check runs for tag pushes and manual runs on tags, including dry
runs; manual branch runs do not require a release tag.

The SDK bumps its MAJOR only when its own API breaks; a specification
MAJOR does not force an SDK MAJOR, because the SDK can carry a breaking
specification change behind an unchanged API.

Earlier tags also released Python, TypeScript, Rust and Go SDKs from the
same root tag; those SDKs were removed for now.

### The specification version the SDK supports

The .NET SDK implements the draft and exposes its wire string as
`HookEmitter.SpecVersion` (`agent-hooks/draft`). A host declaration
names it in its required `spec` member; a document that names any
other version is refused as `declaration_error:spec_unsupported`, and a
context that names another version is refused as
`host_error:context_invalid`. Under the draft, `host_warning:*` is
reserved and the failure posture `on_error: continue` is available. The
draft is never claimed; a claim names a released version. The draft
tests run as an advisory job; binding tests to a draft revision is #188.

The first job of the release workflow validates the conformance vectors
against the draft and the examples of every bundle against their own
schemas, on dry runs too.

## Three independent axes

Three versions move independently: the specification version, which
is the wire version (`agent-hooks/X.Y` or `agent-hooks/draft`, above),
the host declaration contract version (`agent-hooks-declaration/X.Y`,
spec §7.7.2) and the package version (the root tag).
[spec/0.1/DECLARATION-VERSIONS.md](spec/0.1/DECLARATION-VERSIONS.md) maps
0.1 contract versions to schema files; the proposed draft has no
separate contract version
([P-193](docs/proposals/P-193-host-declaration-spec-versioning.md)).
The table below maps SDK releases
to the specification and contract versions they support.

## SDK releases and the versions they support

| SDK release | Spec versions supported | Declaration versions accepted | Current declaration |
| --- | --- | --- | --- |
| `v0.1.0-beta.2` (2026-10-13) | `0.1` | `agent-hooks-declaration/1.0` | `agent-hooks-declaration/1.0` |
| `v0.1.0-beta.3` (2026-10-22) | `0.1` | `agent-hooks-declaration/1.0` | `agent-hooks-declaration/1.0` |
| `v0.1.0-beta.4` (.NET only) | `draft` | none (selected by `spec`) | none |

`v0.1.0-beta.2` is the first tag that accepts a host declaration;
`v0.1.0-beta.1` and earlier accept none. `v0.1.0-beta.3` is the last
tag that touched the specification text, which is why 0.1 is that
text. Add a row for every tag that changes the supported specification
versions, the accepted declaration set or the current declaration
version ([RELEASING.md](RELEASING.md#release-the-sdk), step 1).

This table lives outside the specification bundles: a release row is
written when a tag is cut, which is after the bundle it ships against
was frozen, and released bundles are immutable. The 0.1 bundle carries
the rows known at its release as a historical record; the draft bundle
points here.

A conformance claim is the tuple
`(<framework>, <adapter-version>, agent-hooks/<spec-version>, <capabilities>, <profiles>, <identity-provider>, <sdk-lang>@<sdk-version>)`
plus the attached CTK per-part report (spec §13.3), where the
specification version is a released one; the draft is never claimed.
There are no conformance levels or tiers.
