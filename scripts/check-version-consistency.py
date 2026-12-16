#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Check SDK manifest versions and supported specifications (VERSIONING.md).

CI checks the shared Python and TypeScript version and the standalone pins.
A legacy release checks their version, four cores' spec and declaration contracts,
and tag v<version>. Standalone C# and Rust releases verify their package
versions, numbered spec bundles and SDK-specific tags. --print-supported
lists the legacy cores' supported versions, one per line, without checks.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import cast

ROOT = Path(__file__).resolve().parent.parent
DRAFT = "draft"
PYTHON_MANIFEST = "sdk/python/pyproject.toml"
TYPESCRIPT_MANIFEST = "sdk/typescript/package.json"
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
NUMBER = r"(?:0|[1-9][0-9]*)"
PRERELEASE_ID = rf"(?:{NUMBER}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
SEMVER = re.compile(
    rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{PRERELEASE_ID}(?:\.{PRERELEASE_ID})*)?"
)
RUST_RELEASE_EDITION = "0.8"  # Exercised by the conformance_0_8 Cargo test.
NUMBERED_SCHEMA_ASSETS = (
    "schema/src/main.tsp",
    "schema/generated/HostDeclaration.json",
)
# Where each core states the specification versions it supports, as
# spec/<entry>/ folder names.
SUPPORTED_CONSTANTS = {
    "sdk/rust/core/src/types.rs": (
        r"pub const SUPPORTED_SPEC_VERSIONS: &\[&str\] = &\[([^\]]*)\]"
    ),
    "sdk/typescript/src/index.ts": (
        r"export const SUPPORTED_SPEC_VERSIONS: readonly string\[\] = "
        r"Object\.freeze\(\[([^\]]*)\]\)"
    ),
    "sdk/python/python/agent_hooks/_types.py": (
        r"SUPPORTED_SPEC_VERSIONS: Final\[tuple\[str, \.\.\.\]\] = \(([^)]*)\)"
    ),
    "sdk/go/agenthooks/types.go": (
        r"var SupportedSpecVersions = \[\]string\{([^}]*)\}"
    ),
}


def is_released(version: str) -> bool:
    """A released specification version is MAJOR.MINOR; the draft is not."""
    return VERSION.fullmatch(version) is not None


def escape_data(value: str) -> str:
    """Encode a workflow command message (percent, CR and LF)."""
    return value.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def error(message: str) -> None:
    print(f"::error::{escape_data(message)}")


def normalize(version: str) -> str:
    """Map a SemVer or PEP 440 pre-release to one canonical spelling."""
    v = version.strip().lower()
    # PEP 440: 0.1.0a2 / 0.1.0b2 / 0.1.0rc2  ->  SemVer-ish dashed form.
    m = re.fullmatch(r"(\d+\.\d+\.\d+)(a|b|rc)(\d+)", v)
    if m:
        word = {"a": "alpha", "b": "beta", "rc": "rc"}[m.group(2)]
        return f"{m.group(1)}-{word}.{m.group(3)}"
    return v


def _member(value: object, key: str) -> object:
    return (
        cast("dict[str, object]", value).get(key) if isinstance(value, dict) else None
    )


def read_versions(root: Path = ROOT) -> dict[str, str]:
    """Read the two distribution versions that share the legacy tag."""
    py = (root / PYTHON_MANIFEST).read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', py, re.M)
    if not m:
        raise ValueError(f"{PYTHON_MANIFEST} must declare a version")
    pkg: object = json.loads((root / TYPESCRIPT_MANIFEST).read_text(encoding="utf-8"))
    version = _member(pkg, "version")
    if not isinstance(version, str) or not SEMVER.fullmatch(version):
        raise ValueError(f"{TYPESCRIPT_MANIFEST} version must be canonical SemVer")
    return {PYTHON_MANIFEST: m.group(1), TYPESCRIPT_MANIFEST: version}


def csharp_versions(root: Path) -> tuple[str, str]:
    path = "sdk/csharp/Directory.Build.props"
    props = ET.parse(root / path)

    def literal(name: str) -> str:
        nodes = props.findall(f"./PropertyGroup/{name}")
        if len(nodes) != 1 or not nodes[0].text:
            raise ValueError(f"{path} must declare exactly one <{name}>")
        return nodes[0].text

    return literal("Version"), literal("AgentHooksSpecVersion")


def release_mapping_rows(
    root: Path, heading: str, columns: list[str], tag: str
) -> list[list[str]]:
    rows: list[list[str]] = []
    in_section = in_table = False
    for line in (root / "VERSIONING.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            in_section = line.rstrip() == heading
        if not in_section or not line.startswith("|"):
            in_table = False
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if cells == columns:
            in_table = True
        elif in_table and cells[0] == f"`{tag}`":
            rows.append(cells[1:])
    return rows


def check_released_bundle(
    root: Path, edition: str, required_assets: tuple[str, ...]
) -> int:
    folder = root / "spec" / edition
    for asset in required_assets:
        path = folder / asset
        if not path.is_file():
            error(f"{path.relative_to(root)} is missing")
            return 1
    vectors = sorted((root / "conformance" / edition / "vectors").glob("AH-CTK-*.json"))
    if not vectors:
        error(f"conformance/{edition}/vectors/ has no vectors")
        return 1
    # The release workflow also validates all instances against the edition's schemas.
    for path in vectors:
        try:
            if not isinstance(json.loads(path.read_bytes()), dict):
                raise ValueError("expected a vector object")
        except (OSError, ValueError) as exc:
            error(f"{path.relative_to(root)}: {exc}")
            return 1
    spec = importlib.util.spec_from_file_location(
        "check_spec_versions", Path(__file__).with_name("check-spec-versions.py")
    )
    assert spec and spec.loader
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)
    problems = checker.check_bundle(root, folder)
    for problem in problems:
        error(problem)
    return int(bool(problems))


def check_csharp(
    root: Path,
    version: str,
    edition: str,
    *,
    release: bool,
    release_tag: str | None,
    require_tags: bool,
) -> int:
    if not SEMVER.fullmatch(version):
        error(f"C# Version {version!r} must be canonical SemVer without build metadata")
        return 1
    if not is_released(edition) and (edition != DRAFT or release):
        error(
            f"C# AgentHooksSpecVersion {edition!r}: expected a released MAJOR.MINOR"
            + ("" if release else " or draft")
        )
        return 1
    folder = root / "spec" / edition
    if not folder.is_dir():
        error(f"spec/{edition}/ does not exist")
        return 1
    tag = f"v-csharp-{version}"
    if release_tag is not None and release_tag != tag:
        error(f"C# release tag {release_tag!r} does not match manifest; expected {tag}")
        return 1
    rows = release_mapping_rows(
        root, "### C# SDK (NuGet track)", ["C# SDK tag", "Compiled spec edition"], tag
    )
    if (release or rows) and rows != [[f"`{edition}`"]]:
        error(
            f"VERSIONING.md C# table must have exactly one {tag} row listing `{edition}`"
        )
        return 1
    if release:
        if check_released_bundle(root, edition, NUMBERED_SCHEMA_ASSETS):
            return 1
        if require_tags and check_spec_tag(root, edition, allow_missing=True):
            return 1
    print(f"C# package {version}: spec/{edition}")
    return 0


def rust_release_version(root: Path) -> str:
    if sys.version_info < (3, 11):
        raise ValueError("the Rust release check requires Python 3.11 or newer")
    import tomllib

    manifest = "sdk/rust/Cargo.toml"
    with (root / manifest).open("rb") as stream:
        workspace = _member(tomllib.load(stream), "workspace")
    version = _member(_member(workspace, "package"), "version")
    if not isinstance(version, str) or not SEMVER.fullmatch(version):
        raise ValueError(
            f"{manifest} workspace.package.version must be canonical SemVer"
        )
    contract = _member(_member(workspace, "metadata"), "agent-hooks")
    if _member(contract, "spec_version") != RUST_RELEASE_EDITION:
        raise ValueError(
            f"{manifest} must pin the numbered Rust conformance edition {RUST_RELEASE_EDITION}"
        )

    core_manifest = "sdk/rust/core/Cargo.toml"
    with (root / core_manifest).open("rb") as stream:
        package = _member(tomllib.load(stream), "package")
    core_version = _member(package, "version")
    publish = _member(package, "publish")
    if (
        _member(package, "name") != "agent-hooks-sdk"
        or _member(core_version, "workspace") is not True
        or not (publish is None or publish is True or publish == ["crates-io"])
    ):
        raise ValueError(
            f"{core_manifest} must declare a crates.io agent-hooks-sdk package "
            "that inherits the workspace version"
        )
    return version


def check_rust(
    root: Path,
    version: str,
    *,
    release_tag: str | None,
    require_tags: bool,
) -> int:
    edition = RUST_RELEASE_EDITION
    tag = f"v-rust-{version}"
    if release_tag is not None and release_tag != tag:
        error(
            f"Rust release tag {release_tag!r} does not match manifest; expected {tag}"
        )
        return 1
    rows = release_mapping_rows(
        root,
        "### Rust SDK (crates.io track)",
        ["Rust SDK tag", "Opt-in spec edition"],
        tag,
    )
    if rows != [[f"`{edition}`"]]:
        error(
            f"VERSIONING.md Rust table must have exactly one {tag} row listing `{edition}`"
        )
        return 1
    compatibility = supported_spec_versions(root)
    if any(v != DRAFT and not is_released(v) for v in compatibility) or not any(
        is_released(v) for v in compatibility
    ):
        error("Rust SUPPORTED_SPEC_VERSIONS must name released spec versions or draft")
        return 1
    if check_released_bundle(root, edition, NUMBERED_SCHEMA_ASSETS):
        return 1
    if require_tags and check_spec_tag(root, edition):
        return 1
    for compat in dict.fromkeys(compatibility):
        if compat in (DRAFT, edition):
            continue
        assets = (
            ("schema/generated/host-declaration-1.0.schema.json",)
            if compat == "0.1"
            else ()
        )
        if check_released_bundle(root, compat, assets):
            return 1
        # 0.1 shipped before spec tags existed. Only that historical marker
        # may be absent, and only after the released bundle has been checked.
        if require_tags and check_spec_tag(root, compat, allow_missing=compat == "0.1"):
            return 1
    print(
        f"Rust package {version}: spec/{edition} (opt-in), compatibility: {', '.join(compatibility)}"
    )
    return 0


def check_declaration_versions(root: Path = ROOT) -> int:
    """Check SDK legacy contracts against supported released bundles,
    independently of the spec-only draft declaration format."""
    types_rs = (root / "sdk/rust/core/src/types.rs").read_text(encoding="utf-8")
    m = re.search(r'pub const DECLARATION_VERSION: &str = "([^"]+)"', types_rs)
    assert m, "no DECLARATION_VERSION in sdk/rust/core/src/types.rs"
    current = m.group(1)
    m = re.search(
        r"pub const SUPPORTED_DECLARATION_VERSIONS: &\[&str\] = &\[([^\]]*)\]", types_rs
    )
    assert m, "no SUPPORTED_DECLARATION_VERSIONS in sdk/rust/core/src/types.rs"
    if "DECLARATION_VERSION" not in m.group(1) and f'"{current}"' not in m.group(1):
        error(f"SUPPORTED_DECLARATION_VERSIONS does not list {current}")
        return 1
    release_table = "VERSIONING.md"

    def rows(path: str) -> list[str]:
        return [
            line
            for line in (root / path).read_text(encoding="utf-8").splitlines()
            if line.startswith("|") and f"`{current}`" in line
        ]

    # An SDK release row starts with a backticked tag such as
    # `v0.1.0-beta.2`; the contract-version table never does.
    release_row = re.compile(r"^\|\s*`v\d+\.\d+\.\d+[^`]*`")
    if not any(release_row.match(r) for r in rows(release_table)):
        error(f"{release_table} has no SDK release row accepting {current}")
        return 1
    constants = dict(re.findall(r'pub const (\w+): &str = "([^"]+)"', types_rs))
    supported: set[str] = set()
    for entry in m.group(1).split(","):
        token = entry.strip()
        contract = token.strip('"') if token.startswith('"') else constants.get(token)
        if contract is not None:
            supported.add(contract)
    for version in supported_spec_versions(root):
        if not is_released(version):
            continue
        bundle = Path("spec") / version
        contract_table = bundle / "DECLARATION-VERSIONS.md"
        if not (root / contract_table).is_file():
            error(f"{contract_table.as_posix()} is missing")
            return 1
        current_rows = [
            line
            for line in (root / contract_table).read_text(encoding="utf-8").splitlines()
            if re.match(
                r"^\|\s*`agent-hooks-declaration/[^`]+`\s*\|\s*current\s*\|", line
            )
        ]
        if len(current_rows) != 1:
            error(f"{contract_table.as_posix()} must have exactly one current row")
            return 1
        current_contract = re.findall(r"`([^`]+)`", current_rows[0])[0]
        if current_contract not in supported:
            error(
                f"SUPPORTED_DECLARATION_VERSIONS does not list {current_contract} "
                f"from {contract_table.as_posix()}"
            )
            return 1
        schema = (
            root
            / bundle
            / "schema/generated"
            / f"host-declaration-{current_contract.split('/')[1]}.schema.json"
        )
        if not schema.is_file():
            error(
                f"{schema.relative_to(root).as_posix()} is missing for {current_contract}"
            )
            return 1
    print(f"declaration contract version agrees: {current}")
    return 0


def check_spec_versions(root: Path = ROOT, sdk_version: str | None = None) -> int:
    """The specification versions the SDKs support (VERSIONING.md): the
    four cores agree, every entry is a released MAJOR.MINOR version or
    draft and has a spec/<entry>/ folder, at least one entry is
    released, and the VERSIONING.md row for the current SDK version
    lists the same entries. `sdk_version` defaults to the TypeScript
    manifest's legacy release version."""
    supported_by: dict[str, tuple[str, ...]] = {}
    for path, pattern in SUPPORTED_CONSTANTS.items():
        match = re.search(pattern, (root / path).read_text(encoding="utf-8"))
        assert match, f"no SUPPORTED_SPEC_VERSIONS in {path}"
        supported_by[path] = tuple(re.findall(r'"([^"]+)"', match.group(1)))
    if len(set(supported_by.values())) != 1:
        error("the SDKs disagree on SUPPORTED_SPEC_VERSIONS:")
        for path, entries in supported_by.items():
            print(f"  {path}: {escape_data(', '.join(entries))}")
        return 1
    (supported,) = set(supported_by.values())
    if not supported:
        error("SUPPORTED_SPEC_VERSIONS is empty")
        return 1
    for version in supported:
        if version != DRAFT and not is_released(version):
            error(
                f"SUPPORTED_SPEC_VERSIONS names {version}, not a MAJOR.MINOR version or draft"
            )
            return 1
        if not (root / "spec" / version).is_dir():
            error(
                f"SUPPORTED_SPEC_VERSIONS names {version}, but spec/{version}/ does not exist"
            )
            return 1
    if not any(is_released(v) for v in supported):
        error(
            "SUPPORTED_SPEC_VERSIONS names no released version; an SDK supports "
            "at least one spec/<MAJOR.MINOR>/ beside the draft"
        )
        return 1
    if sdk_version is None:
        sdk_version = read_versions(root)[TYPESCRIPT_MANIFEST]
    tag = f"v{sdk_version}"
    row = next(
        (
            line
            for line in (root / "VERSIONING.md")
            .read_text(encoding="utf-8")
            .splitlines()
            if re.match(rf"^\|\s*`{re.escape(tag)}`", line)
        ),
        None,
    )
    if row is None:
        error(f"VERSIONING.md has no SDK release row for {tag}")
        return 1
    cells = [cell.strip() for cell in row.strip().strip("|").split("|")]
    listed = tuple(re.findall(r"`([^`]+)`", cells[1])) if len(cells) > 1 else ()
    if listed != supported:
        error(
            f"VERSIONING.md row for {tag} lists specification versions "
            f"{list(listed)}; the SDKs support {list(supported)}"
        )
        return 1
    print(f"specification versions agree: {', '.join(supported)}")
    return 0


def supported_spec_versions(root: Path = ROOT) -> tuple[str, ...]:
    """The Rust core's SUPPORTED_SPEC_VERSIONS; check_spec_versions
    proves the other cores agree."""
    pattern = SUPPORTED_CONSTANTS["sdk/rust/core/src/types.rs"]
    match = re.search(
        pattern, (root / "sdk/rust/core/src/types.rs").read_text(encoding="utf-8")
    )
    assert match, "no SUPPORTED_SPEC_VERSIONS in sdk/rust/core/src/types.rs"
    return tuple(re.findall(r'"([^"]+)"', match.group(1)))


def check_spec_tags(root: Path = ROOT) -> int:
    """Every released specification version the SDKs support carries
    the tag spec/<X.Y> on an ancestor of HEAD (RELEASING.md): the tag
    marks the commit that merged the frozen folder and is pushed before
    any SDK tag that supports the version. The draft has no tag."""
    for version in supported_spec_versions(root):
        if not is_released(version):
            print(f"{version} is not a released version and carries no tag")
            continue
        if check_spec_tag(root, version):
            return 1
    return 0


def check_spec_tag(root: Path, version: str, *, allow_missing: bool = False) -> int:
    tag = f"spec/{version}"
    ref = f"refs/tags/{tag}"
    git = ["git", "-C", str(root)]
    if allow_missing:
        # --exists distinguishes an absent ref (2) from a lookup failure.
        exists = subprocess.run(
            [*git, "show-ref", "--exists", ref], capture_output=True
        ).returncode
        if exists == 2:
            print(
                f"::notice::tag {tag} is not yet present; verified the released bundle and header"
            )
            return 0
        if exists != 0:
            error(f"cannot determine whether tag {tag} exists")
            return 1
    elif subprocess.run([*git, "show-ref", "--verify", "--quiet", ref]).returncode:
        error(
            f"tag {tag} does not exist; push it before tagging an SDK release that supports {version}"
        )
        return 1
    if subprocess.run(
        [*git, "merge-base", "--is-ancestor", f"{ref}^{{commit}}", "HEAD"]
    ).returncode:
        error(
            f"tag {tag} is not an ancestor of HEAD; the SDK tag must contain the released {version} folder"
        )
        return 1
    print(f"tag {tag} is on this history")
    return 0


def check_no_committed_platform_pins(
    package_path: Path = ROOT / "sdk/typescript/package.json",
) -> int:
    """The loader manifest must not pin platform packages; the release
    workflow injects optionalDependencies at publish time."""
    pkg = json.loads(package_path.read_text(encoding="utf-8"))
    if "optionalDependencies" in pkg:
        print(
            "sdk/typescript/package.json commits optionalDependencies; "
            "platform pins are injected at publish time (see release.yml)",
            file=sys.stderr,
        )
        return 1
    return 0


def check_legacy(release_tag: str | None, require_spec_tags: bool) -> int:
    if check_no_committed_platform_pins() != 0:
        return 1
    if check_declaration_versions() != 0:
        return 1
    try:
        versions = read_versions()
    except (OSError, ValueError) as exc:
        error(str(exc))
        return 1
    version = versions[TYPESCRIPT_MANIFEST]
    if check_spec_versions(sdk_version=version) != 0:
        return 1
    if require_spec_tags and check_spec_tags() != 0:
        return 1
    normalized = {path: normalize(v) for path, v in versions.items()}
    if len(set(normalized.values())) == 1:
        expected_tag = f"v{version}"
        if release_tag is not None and release_tag != expected_tag:
            error(
                f"SDK release tag {release_tag!r} does not match "
                f"manifest version; expected {expected_tag}"
            )
            return 1
        print(f"version surfaces agree: {next(iter(normalized.values()))}")
        return 0
    error("SDK version surfaces disagree (VERSIONING.md):")
    for path, raw in versions.items():
        print(f"  {path}: {raw} (normalized {normalized[path]})")
    return 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--require-spec-tags", action="store_true")
    mode.add_argument("--print-supported", action="store_true")
    parser.add_argument(
        "--track", choices=("all", "legacy", "csharp", "rust"), default="all"
    )
    parser.add_argument(
        "--release-tag", help="SDK tag to compare with the manifest version"
    )
    parser.add_argument(
        "--expected-version", help="assert the exact standalone SDK package version"
    )
    parser.add_argument(
        "--github-output",
        type=Path,
        help="write verified standalone SDK versions to this Actions output file",
    )
    args = parser.parse_args([] if argv is None else argv)
    if args.track == "legacy" and args.expected_version is not None:
        parser.error("--expected-version cannot be used with --track legacy")
    if args.print_supported:
        if args.release_tag is not None:
            parser.error("--print-supported cannot be combined with --release-tag")
        for version in supported_spec_versions():
            print(version)
        return 0
    if args.track == "rust":
        try:
            version = rust_release_version(ROOT)
            if args.expected_version is not None and args.expected_version != version:
                error(
                    f"expected Rust version {args.expected_version!r}, but the manifest specifies {version!r}"
                )
                return 1
            if check_rust(
                ROOT,
                version,
                release_tag=args.release_tag,
                require_tags=args.require_spec_tags,
            ):
                return 1
            if args.github_output:
                with args.github_output.open("a", encoding="utf-8") as output:
                    print(f"rust_version={version}", file=output)
        except (OSError, ValueError) as exc:
            error(str(exc))
            return 1
        return 0
    if args.track != "csharp" and check_legacy(
        args.release_tag, args.require_spec_tags
    ):
        return 1
    if args.track != "legacy":
        try:
            version, edition = csharp_versions(ROOT)
        except (OSError, ValueError, ET.ParseError) as exc:
            error(str(exc))
            return 1
        if args.expected_version is not None and args.expected_version != version:
            error(
                f"expected C# version {args.expected_version!r}, but the manifest specifies {version!r}"
            )
            return 1
        release = args.track == "csharp"
        if check_csharp(
            ROOT,
            version,
            edition,
            release=release,
            release_tag=args.release_tag if release else None,
            require_tags=args.require_spec_tags,
        ):
            return 1
        if args.github_output:
            with args.github_output.open("a", encoding="utf-8") as output:
                print(
                    f"csharp_version={version}\ncsharp_spec_version={edition}",
                    file=output,
                )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
