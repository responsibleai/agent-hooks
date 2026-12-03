#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Check the SDK version surface (VERSIONING.md).

The C# SDK is the only SDK in the repository. Its version lives in
sdk/csharp/Directory.Build.props <Version> (SemVer). With
--release-tag TAG, as the release workflow runs it on a tag, the tag
must be v<Version>.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = "sdk/csharp/Directory.Build.props"


def escape_data(value: str) -> str:
    """Encode a workflow command message (percent, CR and LF)."""
    return value.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def error(message: str) -> None:
    print(f"::error::{escape_data(message)}")


def read_version(root: Path = ROOT) -> str:
    props = (root / MANIFEST).read_text(encoding="utf-8")
    m = re.search(r"<Version>([^<]+)</Version>", props)
    assert m, f"no <Version> in {MANIFEST}"
    return m.group(1).strip()


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--release-tag", help="SDK tag to compare with the manifest version"
    )
    args = parser.parse_args([] if argv is None else argv)
    version = read_version(root)
    expected_tag = f"v{version}"
    if args.release_tag is not None and args.release_tag != expected_tag:
        error(
            f"SDK release tag {args.release_tag!r} does not match "
            f"{MANIFEST} version; expected {expected_tag}"
        )
        return 1
    print(f"SDK version: {version}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
