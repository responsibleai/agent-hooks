# Copyright (c) Microsoft. All rights reserved.

"""Classify an agent-hooks-sdk sparse index snapshot before or after publishing."""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections.abc import Iterable
from typing import Literal, cast

CRATE = "agent-hooks-sdk"
DIGEST = re.compile(r"[0-9a-f]{64}")
NUMBER = r"(?:0|[1-9][0-9]*)"
PRERELEASE = rf"(?:{NUMBER}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
VERSION = re.compile(
    rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{PRERELEASE}(?:\.{PRERELEASE})*)?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?"
)


def _unique_fields(pairs: list[tuple[str, object]]) -> dict[str, object]:
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate key in the crates.io index")
    return fields


def _reject_constant(_value: str) -> object:
    raise ValueError("non-JSON constant in the crates.io index")


def classify(
    lines: Iterable[str], version: str, expected_digest: str
) -> Literal["true", "false"]:
    """Return whether the exact, non-yanked crate is present; reject uncertainty."""
    if not VERSION.fullmatch(version) or not DIGEST.fullmatch(expected_digest):
        raise ValueError("invalid candidate version or SHA-256")
    seen: set[str] = set()
    for number, line in enumerate(lines, start=1):
        payload: object = json.loads(
            line, object_pairs_hook=_unique_fields, parse_constant=_reject_constant
        )
        if not isinstance(payload, dict):
            raise ValueError(f"invalid crates.io index record at line {number}")
        record = cast("dict[str, object]", payload)
        indexed_version = record.get("vers")
        digest = record.get("cksum")
        yanked = record.get("yanked")
        if (
            record.get("name") != CRATE
            or not isinstance(indexed_version, str)
            or not VERSION.fullmatch(indexed_version)
            or not isinstance(digest, str)
            or not DIGEST.fullmatch(digest)
            or not isinstance(yanked, bool)
        ):
            raise ValueError(f"invalid crates.io index record at line {number}")
        if indexed_version in seen:
            raise ValueError(f"duplicate version in crates.io index at line {number}")
        seen.add(indexed_version)
        if indexed_version == version and (digest != expected_digest or yanked):
            raise ValueError(
                "crates.io already has different bytes or a yanked version"
            )
    if not seen:
        raise ValueError("empty crates.io index response")
    return "true" if version in seen else "false"


def main(argv: list[str] | None = None) -> int:
    """Print the verified boolean or fail without producing a routing value."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("digest")
    args = parser.parse_args(argv)
    try:
        print(classify(sys.stdin, args.version, args.digest))
    except (OSError, ValueError) as exc:
        print(f"::error::{exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
