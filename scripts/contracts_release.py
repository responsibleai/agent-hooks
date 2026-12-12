#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Validate the source and package version for a standalone contracts release."""

from __future__ import annotations

import argparse
import json
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
import os
import re
import subprocess
import tempfile
import tomllib
from typing import Literal, TypeGuard

Track = Literal["python", "node"]
ROOT = Path(__file__).resolve().parents[1]
NUM = r"(?:0|[1-9][0-9]*)"
VERSION = rf"{NUM}\.{NUM}\.{NUM}"


class ReleaseError(Exception):
    """An input or release authorization check failed."""


@dataclass(frozen=True, slots=True)
class Candidate:
    """A validated package identity and release tag."""

    track: Track
    version: str
    filename: str
    channel: str = ""

    @property
    def tag(self) -> str:
        return f"v-contracts-{self.track}-{self.version}"


def _is_manifest_object(value: object) -> TypeGuard[Mapping[object, object]]:
    return isinstance(value, dict)


def read_candidate(track: Track, root: Path) -> Candidate:
    """Read the standalone manifest and require its exact name and a preview version."""
    try:
        if track == "python":
            manifest = root / "sdk/python/packages/agent-hooks-contracts/pyproject.toml"
            package: object = tomllib.loads(manifest.read_text(encoding="utf-8")).get(
                "project"
            )
            name = "agent-hooks-contracts"
            pattern = rf"{VERSION}(?:a|b|rc){NUM}"
        else:
            manifest = root / "sdk/typescript/packages/contracts/package.json"
            package = json.loads(manifest.read_text(encoding="utf-8"))
            name = "@responsibleai/agent-hooks-contracts"
            pattern = rf"{VERSION}-(alpha|beta|rc)\.{NUM}"
    except (
        OSError,
        UnicodeError,
        tomllib.TOMLDecodeError,
        json.JSONDecodeError,
    ) as exc:
        raise ReleaseError(f"Cannot read the {track} contracts manifest.") from exc
    if not _is_manifest_object(package) or package.get("name") != name:
        raise ReleaseError(f"Expected the standalone package {name}.")
    version: object = package.get("version")
    match = (
        re.fullmatch(pattern, version)
        if isinstance(version, str) and len(version) <= 64
        else None
    )
    if match is None:
        raise ReleaseError(
            f"{name} requires a canonical alpha, beta, or rc preview version."
        )
    version = match[0]
    if track == "python":
        return Candidate(
            track, version, f"agent_hooks_contracts-{version}-py3-none-any.whl"
        )
    return Candidate(
        track, version, f"responsibleai-agent-hooks-contracts-{version}.tgz", match[1]
    )


def git(root: Path, *args: str, timeout: int = 15) -> str:
    """Run a bounded Git query without interactive credential prompts."""
    try:
        return subprocess.run(
            ["git", *args],
            cwd=root,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
            capture_output=True,
            check=True,
            text=True,
            timeout=timeout,
        ).stdout.rstrip("\r\n")
    except (OSError, subprocess.TimeoutExpired, subprocess.CalledProcessError) as exc:
        raise ReleaseError(
            f"Release check failed: git {args[0]} did not succeed."
        ) from exc


def authorize(candidate: Candidate, env: Mapping[str, str], root: Path) -> None:
    """Authorize a publishing candidate only for the signed checkout on main."""
    expected = env.get("EXPECTED_VERSION", "")
    if expected and expected != candidate.version:
        raise ReleaseError("The requested version does not match the package manifest.")
    publish = env.get("PUBLISH")
    if publish == "false":
        return
    if publish != "true":
        raise ReleaseError("PUBLISH must be true or false.")
    if (
        env.get("GITHUB_EVENT_NAME") != "workflow_dispatch"
        or env.get("GITHUB_REPOSITORY") != "responsibleai/agent-hooks"
        or env.get("GITHUB_REF") != "refs/heads/main"
        or env.get("GITHUB_RUN_ATTEMPT") != "1"
    ):
        raise ReleaseError(
            "Publish only on a new manual run from responsibleai/agent-hooks main."
        )
    sha = env.get("GITHUB_SHA", "")
    if (
        re.fullmatch("[0-9a-f]{40}", sha) is None
        or git(root, "rev-parse", "HEAD") != sha
    ):
        raise ReleaseError("The checkout must match the workflow's main commit.")
    signers = env.get("RELEASE_ALLOWED_SIGNERS", "")
    if not signers.strip():
        raise ReleaseError(
            "Configure the public RELEASE_ALLOWED_SIGNERS before publishing."
        )
    ref = f"refs/tags/{candidate.tag}"
    git(
        root,
        "fetch",
        "--no-tags",
        "--no-recurse-submodules",
        "--depth=1",
        "origin",
        f"{ref}:{ref}",
        timeout=60,
    )
    tag_info, _, signature = git(
        root,
        "for-each-ref",
        "--format=%(refname)%09%(tag)%09%(*objecttype)%09%(*objectname)%0a%(contents:signature)",
        ref,
    ).partition("\n")
    if tag_info != f"{ref}\t{candidate.tag}\tcommit\t{sha}":
        raise ReleaseError(
            f"{candidate.tag} must be an annotated tag naming this exact commit."
        )
    if not signature.startswith("-----BEGIN SSH SIGNATURE-----\n"):
        raise ReleaseError(f"{candidate.tag} must carry an SSH signature.")
    with tempfile.TemporaryDirectory(prefix="contracts-release-") as temporary:
        path = Path(temporary) / "allowed_signers"
        path.write_text(signers + "\n", encoding="utf-8", newline="\n")
        try:
            git(
                root,
                "-c",
                "gpg.format=ssh",
                "-c",
                f"gpg.ssh.allowedSignersFile={path}",
                "verify-tag",
                ref,
            )
        except ReleaseError as exc:
            raise ReleaseError(
                f"{candidate.tag} needs a valid SSH signature from an allowed signer."
            ) from exc


def main() -> int:
    """Write only validated values to the Actions job output."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("track", choices=("python", "node"))
    args = parser.parse_args()
    track: Track = "python" if args.track == "python" else "node"
    try:
        candidate = read_candidate(track, ROOT)
        authorize(candidate, os.environ, ROOT)
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
            output.write(
                f"version={candidate.version}\nfilename={candidate.filename}\nchannel={candidate.channel}\n"
            )
    except ReleaseError as exc:
        print(f"::error::{exc}")
        return 1
    except (KeyError, OSError):
        print(
            "::error::Could not write release outputs or create an isolated signing file."
        )
        return 1
    print(f"Candidate: {candidate.filename} ({candidate.tag})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
