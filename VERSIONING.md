# Versioning

Four release trains share this repository: the specification, the
coordinated Python/TypeScript/Go SDKs, the Rust SDK, and the C# SDK.
Each has its own version, tag and procedure in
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

The latest released version is [0.8](spec/0.8/AGENT-HOOKS-0.8.md)
(2026-12-10). The previous release, 0.1, is the text the SDKs shipped
against at the `v0.1.0-beta.3` tag (2026-10-22), read into `spec/0.1/`
unchanged except for its header line. One difference by decision:
the SDKs require the `spec` member on a host declaration document under 0.1 as well,
although the 0.1 text made it optional, because they now carry two
versions and a document must say which one it is written for. The 0.1
text stays as released.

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
that string, and the SDKs support both side by side (below).

### Specification folders

Released bundles live in `spec/<MAJOR.MINOR>/` and the working text in
`spec/draft/`; [spec/README.md](spec/README.md) lists every folder and
what each holds. Released folders are immutable.

A version is cut by a spec-only pull request
([RELEASING.md](RELEASING.md#release-a-specification-version)) and
marked after merge by the tag `spec/<MAJOR.MINOR>` on the merge commit.
The tag starts no workflow.

The coordinated SDKs support the released 0.1 and the draft side by side: the
Rust tests, the `drift` mirror copy and the version script read every
supported bundle (`SUPPORTED_SPEC_VERSIONS`, today `spec/0.1/` and
`spec/draft/`), and the CI schema checks cover every bundle, so a
breaking draft change is implemented under the draft's rules and
leaves 0.1 alone. SDK draft support is experimental and may lag the
latest draft. The `drift` check enforces generated spec schemas and
released SDK mirrors, but preserves SDK draft copies and reports their
drift as advisory until matching SDK implementation changes are ready.
Prose links cite the latest released text unless a reference is
specific to an older contract or the draft.

## The SDKs

### Coordinated SDKs (legacy track)

Python, TypeScript and Go share one root tag `vX.Y.Z[-pre.N]` on this
repository, for example `v0.1.0-alpha.5`. Python, TypeScript and Go still
build against the local Rust core. The release workflow never publishes
to crates.io or NuGet from this tag.

The Python and TypeScript distribution manifests carry the same legacy
version in their own spelling. The Rust workspace version is independent.

| Surface | File | Spelling |
| --- | --- | --- |
| Python `agent-hooks-sdk` | `sdk/python/pyproject.toml` | PEP 440, `0.1.0a5` |
| TypeScript `@responsibleai/agent-hooks` | `sdk/typescript/package.json` | SemVer |

`scripts/check-version-consistency.py` (CI `lint` job) fails when
they disagree. In the release workflow, `--release-tag TAG` also requires
the root tag to be exactly `v` followed by the TypeScript manifest version.
This check runs for tag pushes and manual runs on tags, including dry
runs; manual branch runs do not require a release tag.

A coordinated SDK bumps its MAJOR
only when its own API breaks; it records the
specification versions it supports in `SUPPORTED_SPEC_VERSIONS`, and a
specification MAJOR does not force an SDK MAJOR, because an SDK can
carry a breaking specification change behind an unchanged API.

### The specification versions an SDK supports

Each coordinated SDK supports two specification versions, the released 0.1 and the
draft, and exports `SUPPORTED_SPEC_VERSIONS` (`["0.1", "draft"]`; each
entry names a `spec/<entry>/` folder) and the two wire strings,
`SPEC_VERSION_0_1` and `SPEC_VERSION_DRAFT` (`agent-hooks/0.1`,
`agent-hooks/draft`). There is no default version. A host names the
version when it builds its emitter and its context builder, a required
first argument in those SDKs, or in its host declaration's `spec`
member, which is required; building without one is an error that names
the supported set. A host selects the draft by passing
`agent-hooks/draft`. An emitter runs one version: a context that names
another version, supported or not, is refused as
`host_error:context_invalid`, and a document that names an unsupported
version is refused as `declaration_error:spec_unsupported`. The version
named selects the rules: the reserved reasons (`host_warning:*` is
reserved under the draft only), the declaration contracts a loader
accepts (1.0 under 0.1; 1.0 and 1.1 under the draft) and the failure
posture (`on_error: continue` under the draft only). The draft is never
claimed; a claim names a released version. The gating SDK tests still
target 0.1, and the draft-only tests run as an advisory
job; binding tests to a draft revision is #188.

`scripts/check-version-consistency.py` checks that the four cores agree,
that every entry is a released version or the draft with a folder, that
at least one entry is released, and that the row for the current SDK
version in the table below lists the same entries; with
`--require-spec-tags` it also requires the `spec/<X.Y>` tag for every
released entry. The first job of the release workflow reruns the
script for the selected track and validates released vectors and schema
examples against their respective bundles, on dry runs too.

### Rust SDK (crates.io track)

`agent-hooks-sdk` releases to crates.io only from `v-rust-<version>`.
Its canonical SemVer still comes from `sdk/rust/Cargo.toml`'s workspace
version. The crate version is not the specification version. The
`workspace.metadata.agent-hooks.spec_version` pin and the table below
must match the edition exercised by the numbered Rust conformance suite.
Enable the `v08` Cargo feature to use that edition. The default 0.1
and experimental draft API and the FFI are unchanged.

| Rust SDK tag | Opt-in spec edition |
| --- | --- |
| `v-rust-0.8.0-beta.1` | `0.8` |

A mapping records the intended package, not proof of publication. The
Rust track requires an ancestral tag for its opt-in numbered edition.
The historical `spec/0.1` marker may be absent only after verifying the
released 0.1 compatibility bundle; if present, it must also be ancestral.
The legacy track still requires *all* its released spec tags. See
[Release the Rust SDK](RELEASING.md#release-the-rust-sdk).

### C# SDK (NuGet track)

`ResponsibleAI.AgentHooks` releases only from `v-csharp-<Version>`.
`sdk/csharp/Directory.Build.props` sets two independent values: `<Version>`
is canonical SemVer without build metadata, and `<AgentHooksSpecVersion>`
names the one `spec/<edition>/` bundle compiled into that package. CI permits
`draft` during development. A numbered pin can land before its release row;
if a row exists for the current version, CI requires it to be unique and to
match the pin. A C# release **or rehearsal** requires a released
`MAJOR.MINOR` edition and the exact mapping below. It does not depend on the
legacy SDK versions or their spec tags.

| C# SDK tag | Compiled spec edition |
| --- | --- |
| `v-csharp-0.8.0-beta.1` | `0.8` |

Add a row with both values in backticks in the version-bump PR, before
tagging. A mapping records the intended package, not proof of publication.
See [Release the C# SDK](RELEASING.md#release-the-c-sdk) for the registry check.

### Go

The Go module path is `github.com/responsibleai/agent-hooks/sdk/go`.
Go resolves versions for a module in a subdirectory from tags prefixed
with that directory, so this module needs `sdk/go/vX.Y.Z[-pre.N]`
tags. A root `v0.1.0-alpha.5` tag is invisible to it.

No `sdk/go/` tag has been pushed for any release. The module proxy
lists no versions, and `go get` without a version resolves to a
pseudo-version of the latest `main` commit. Until a `sdk/go/` tag
exists, pin a release by its tag commit:

```bash
go get github.com/responsibleai/agent-hooks/sdk/go@61952932e52d5dab091a64677f19272daae619f8  # v0.1.0-alpha.5
```

The `release-tags-restricted` ruleset covers `refs/tags/v*` only; a
`sdk/go/v*` tag is outside it and triggers no workflow. That means any
collaborator with write access can push `sdk/go/v0.1.0` today, Go
consumers will resolve it as a release, and proxy.golang.org caches it
for good; extend the ruleset to `refs/tags/sdk/go/v*` before the first
such tag. Whether to add that tag as a release step is an open
decision, recorded in [RELEASING.md](RELEASING.md).

## Three independent axes

Three versions move independently: the specification version, which
is the wire version (`agent-hooks/X.Y` or `agent-hooks/draft`, above),
the host declaration contract version (`agent-hooks-declaration/X.Y`,
spec §7.7.2) and the package version (the SDK tag). The Rust core
exports `DECLARATION_VERSION` and `SUPPORTED_DECLARATION_VERSIONS` next
to `SPEC_VERSION_0_1`, `SPEC_VERSION_DRAFT` and
`SUPPORTED_SPEC_VERSIONS`, and `SpecVersion::declaration_versions()`
says which contract versions each specification version accepts; the
other coordinated SDKs export the same facts.
[spec/0.1/DECLARATION-VERSIONS.md](spec/0.1/DECLARATION-VERSIONS.md) maps
0.1 contract versions to schema files; 0.8 has no
separate contract version
([P-193](docs/proposals/P-193-host-declaration-spec-versioning.md)).
The table below maps SDK releases
to the specification and contract versions they support.

## SDK releases and the versions they support

| SDK release | Spec versions supported | Declaration versions accepted | Current declaration |
| --- | --- | --- | --- |
| `v0.1.0-beta.2` (2026-10-13) | `0.1` | `agent-hooks-declaration/1.0` | `agent-hooks-declaration/1.0` |
| `v0.1.0-beta.3` (2026-10-22) | `0.1` | `agent-hooks-declaration/1.0` | `agent-hooks-declaration/1.0` |
| `v0.1.0-beta.4` | `0.1`, `draft` | `agent-hooks-declaration/1.0`, `agent-hooks-declaration/1.1` | `agent-hooks-declaration/1.1` |

`v0.1.0-beta.2` is the first tag that accepts a host declaration;
`v0.1.0-beta.1` and earlier accept none. `v0.1.0-beta.3` is the last
tag that touched the specification text, which is why 0.1 is that
text. Add a row for each coordinated tag, including its supported specification
versions, accepted declaration set and current declaration version
([RELEASING.md](RELEASING.md#release-the-sdks), step 1).
`scripts/check-version-consistency.py` fails when no row here accepts
the current `DECLARATION_VERSION` or when the row for the current SDK
version lists other specification versions than the SDKs do.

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
