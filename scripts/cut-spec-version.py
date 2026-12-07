#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Cut matching specification and conformance bundles from the draft.

Usage: cut-spec-version.py <MAJOR.MINOR> [--date YYYY-MM-DD] [--root <repository-root>]
"""

from __future__ import annotations

import argparse
import ctypes
import datetime as dt
import json
import os
import re
import runpy
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
DATE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")
TITLE = "# Agent Hooks Specification — Draft\n"
HEADER = re.compile(
    r"^> \*\*Status:\*\* Draft · \*\*Version:\*\* `DRAFT` · \*\*Date:\*\* [0-9]{4}-[0-9]{2}-[0-9]{2}\s*$",
    re.M,
)
DRAFT_WIRE = "agent-hooks/draft"
ID_ORIGIN = "https://responsibleai.github.io/agent-hooks/schema/"
TEXT_SUFFIXES = {".md", ".json", ".ts", ".tsp", ".abnf", ".txt"}
# spec/draft is the workspace package that runs every emitter. A released
# copy is not a package: a second package of the same name would break the
# workspace, and only the JSON Schema emitter regenerates a release (#225).
DRAFT_PACKAGE = {"package.json", "node_modules"}
SUITES = runpy.run_path(str(Path(__file__).with_name("vectors-for-bundle.py")))


def released_text(draft_text: str, version: str, date: str) -> str:
    """The draft's text as the released text of `version`."""
    if not draft_text.startswith(TITLE):
        raise SystemExit(f"the draft does not start with {TITLE.strip()!r}")
    text = (
        f"# Agent Hooks Specification — Version {version}\n" + draft_text[len(TITLE) :]
    )
    # The banner is the first block quote that starts with **Draft:**; it
    # ends at the first blank line.
    banner = re.search(r"\n> \*\*Draft:\*\*.*?\n\n", text, re.S)
    if not banner:
        raise SystemExit("the draft has no '> **Draft:**' banner")
    text = text[: banner.start() + 1] + text[banner.end() :]
    header = f"> **Status:** Released · **Version:** `{version}` · **Date:** {date}"
    text, count = HEADER.subn(header, text, count=1)
    if count != 1:
        raise SystemExit("the draft has no Status Draft / Version DRAFT header line")
    return text.replace(DRAFT_WIRE, f"agent-hooks/{version}")


def write_spec(draft: Path, target: Path, version: str, date: str) -> None:
    draft_file = draft / "AGENT-HOOKS-DRAFT.md"
    if not draft_file.is_file():
        raise SystemExit(f"{draft_file} is missing")

    shutil.copytree(
        draft,
        target,
        symlinks=False,
        ignore=lambda directory, names: (
            DRAFT_PACKAGE.intersection(names) if Path(directory) == draft else set()
        ),
    )
    (target / "AGENT-HOOKS-DRAFT.md").unlink()
    released = released_text(draft_file.read_text(encoding="utf-8"), version, date)
    (target / f"AGENT-HOOKS-{version}.md").write_text(released, encoding="utf-8")
    wire = f"agent-hooks/{version}"
    for path in sorted(target.rglob("*")):
        if path.is_file() and path.suffix in TEXT_SUFFIXES:
            text = path.read_text(encoding="utf-8")
            updated = re.sub(r"spec/draft/(?!package\.json)", f"spec/{version}/", text)
            updated = updated.replace(
                "AGENT-HOOKS-DRAFT.md", f"AGENT-HOOKS-{version}.md"
            )
            updated = updated.replace("conformance/draft/", f"conformance/{version}/")
            updated = updated.replace(
                "conformance/schema/generated/vectors.schema.json",
                f"conformance/{version}/vectors.schema.json",
            )
            updated = updated.replace(f"{ID_ORIGIN}draft/", f"{ID_ORIGIN}v{version}/")
            updated = updated.replace(DRAFT_WIRE, wire)
            if updated != text:
                path.write_text(updated, encoding="utf-8")


def write_suite(root: Path, target: Path, version: str) -> None:
    grammar = SUITES["grammar_for"](root, "draft")
    if (
        not isinstance(grammar, dict)
        or grammar.get("$id") != ID_ORIGIN + "draft/conformance/vectors.schema.json"
    ):
        raise SystemExit("the draft vector grammar has the wrong $id")
    # Only the introduction field uses "draft" as a release marker.
    properties = grammar.get("properties", {})
    marker = properties.get("introduced_in", {}) if isinstance(properties, dict) else {}
    if isinstance(marker, dict) and "$ref" in marker:
        ref = marker["$ref"]
        if (
            isinstance(ref, str)
            and ref.startswith("#/$defs/")
            and isinstance(grammar.get("$defs"), dict)
        ):
            marker = grammar.get("$defs", {}).get(ref.removeprefix("#/$defs/"), {})
    if isinstance(marker, dict) and isinstance(marker.get("enum"), list):
        labels = marker["enum"]
        if "draft" in labels:
            if version in labels:
                labels.remove("draft")
            else:
                labels[labels.index("draft")] = version

    vectors = target / "vectors"
    vectors.mkdir(parents=True)
    frozen = (
        json.dumps(grammar, indent=2, ensure_ascii=False)
        .replace(ID_ORIGIN + "draft/", ID_ORIGIN + f"v{version}/")
        .replace("AGENT-HOOKS-DRAFT", f"AGENT-HOOKS-{version}")
    )
    (target / "vectors.schema.json").write_text(frozen + "\n", encoding="utf-8")
    for path in SUITES["vectors_of"](root, "draft"):
        vector = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(vector, dict):
            raise SystemExit(f"{path}: expected a vector object")
        if vector.get("introduced_in") == "draft":
            vector["introduced_in"] = version
        elif "introduced_in" in vector:
            since = vector["introduced_in"]
            if (
                not isinstance(since, str)
                or not VERSION.fullmatch(since)
                or (since != version and not (root / "spec" / since).is_dir())
                or tuple(map(int, since.split(".")))
                > tuple(map(int, version.split(".")))
            ):
                raise SystemExit(f"{path}: unknown introduced_in version {since!r}")
        declaration = vector.get("host_declaration")
        if isinstance(declaration, dict):
            if declaration.get("spec") == DRAFT_WIRE:
                declaration["spec"] = f"agent-hooks/{version}"
            elif vector.get("host_declaration_invalid") is not True:
                raise SystemExit(f"{path}: host_declaration.spec must name the draft")
        (vectors / path.name).write_text(
            json.dumps(vector, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )


def move_new(source: Path, target: Path) -> None:
    """Unlike POSIX rename(), never replace even an empty directory."""
    if os.name == "nt":
        source.rename(target)
        return
    libc = ctypes.CDLL(None, use_errno=True)
    if sys.platform == "linux" and hasattr(libc, "renameat2"):
        result = libc.renameat2(-100, os.fsencode(source), -100, os.fsencode(target), 1)
    elif sys.platform == "darwin" and hasattr(libc, "renamex_np"):
        result = libc.renamex_np(os.fsencode(source), os.fsencode(target), 4)
    else:
        raise SystemExit("this platform lacks an exclusive directory rename")
    if result:
        errno = ctypes.get_errno()
        raise OSError(errno, os.strerror(errno), str(target))


def directory_id(path: Path) -> list[int] | None:
    try:
        info = path.lstat()
    except FileNotFoundError:
        return None
    if not stat.S_ISDIR(info.st_mode):
        raise SystemExit(f"{path} is not a directory; leaving it untouched")
    return [info.st_dev, info.st_ino]


def witness(parent: str, version: str) -> str:
    return f"AGENT-HOOKS-{version}.md" if parent == "spec" else "vectors.schema.json"


def install(root: Path, pending: Path, retired: Path, version: str, date: str) -> None:
    # The journal travels with the validated directories. Never infer ownership
    # from a destination's name or contents, or take paths from the journal.
    if hasattr(os, "getuid") and pending.lstat().st_uid != os.getuid():
        raise SystemExit(f"{pending} belongs to another user; leaving it untouched")
    directory_id(pending)
    journal = pending / "install.json"
    if not stat.S_ISREG(journal.lstat().st_mode):
        raise SystemExit(f"unexpected journal at {journal}")
    record = json.loads(journal.read_text(encoding="utf-8"))
    if (
        not isinstance(record, dict)
        or record.get("cut") != [version, date]
        or record.get("stage") != directory_id(pending)
    ):
        raise SystemExit(f"{pending}: not the pending cut for {version} on {date}")
    moves = []
    for parent in ("spec", "conformance"):
        source, target = pending / parent / version, root / parent / version
        directory_id(source.parent)
        expected = record.get(parent)
        here, there = directory_id(source), directory_id(target)
        if expected is not None and here == expected and there is None:
            bundle = source
            moves.append((source, target))
        elif expected is not None and here is None and there == expected:
            bundle = target
        else:
            raise SystemExit(
                f"unexpected directory at {source} or {target}; refusing recovery"
            )
        # A deleted directory's inode can be reused. The hard link keeps an
        # original file alive so a replacement directory isn't mistaken for ours.
        original = (pending / f"{parent}.link").lstat()
        if not stat.S_ISREG(original.st_mode) or not os.path.samestat(
            original, (bundle / witness(parent, version)).lstat()
        ):
            raise SystemExit(f"{bundle} no longer matches the pending cut")
    try:
        if moves:
            print(
                f"Installing the two bundles separately. If interrupted, rerun with "
                f"{version} --date {date} before using either bundle.",
                file=sys.stderr,
            )
        for source, target in moves:
            move_new(source, target)
    except (OSError, KeyboardInterrupt):
        source, target = pending / "spec" / version, root / "spec" / version
        if (
            (source, target) in moves
            and directory_id(target) == record["spec"]
            and directory_id(root / "conformance" / version) != record["conformance"]
        ):
            move_new(target, source)
        raise
    if set(p.name for p in pending.iterdir()) != {
        "spec",
        "conformance",
        "install.json",
        "spec.link",
        "conformance.link",
    } or any(any((pending / parent).iterdir()) for parent in ("spec", "conformance")):
        raise SystemExit(f"unexpected files in {pending}; leaving it untouched")
    move_new(pending, retired)


def cut(root: Path, version: str, date: str) -> list[str]:
    if not VERSION.fullmatch(version):
        raise SystemExit(f"{version!r} is not a MAJOR.MINOR version")
    if not DATE.fullmatch(date):
        raise SystemExit(f"{date!r} is not a YYYY-MM-DD date")
    try:
        dt.date.fromisoformat(date)
    except ValueError as exc:
        raise SystemExit(f"{date!r} is not a calendar date") from exc
    spec, suite = (root / parent / version for parent in ("spec", "conformance"))
    pending = root / f".cut-{version}.pending"
    try:
        with tempfile.TemporaryDirectory(dir=root, prefix=".cut-") as directory:
            staged = Path(directory) / "bundle"
            if not os.path.lexists(pending):
                for target in (spec, suite):
                    if os.path.lexists(target):
                        raise SystemExit(
                            f"{target} already exists; released folders are immutable"
                        )
                staged_spec, staged_suite = (
                    staged / p.relative_to(root) for p in (spec, suite)
                )
                staged.mkdir(mode=0o700)
                write_spec(root / "spec/draft", staged_spec, version, date)
                write_suite(root, staged_suite, version)
                subprocess.run(
                    [
                        "node",
                        "--import",
                        "tsx",
                        "check-cut.ts",
                        version,
                        str(staged),
                    ],
                    cwd=ROOT / "spec/scripts",
                    check=True,
                )
                (staged / "install.json").write_text(
                    json.dumps(
                        {
                            "cut": [version, date],
                            "stage": directory_id(staged),
                            "spec": directory_id(staged_spec),
                            "conformance": directory_id(staged_suite),
                        }
                    ),
                    encoding="utf-8",
                )
                for parent, bundle in (
                    ("spec", staged_spec),
                    ("conformance", staged_suite),
                ):
                    os.link(
                        bundle / witness(parent, version), staged / f"{parent}.link"
                    )
                move_new(staged, pending)
            else:
                print(f"checking interrupted cut at {pending}", file=sys.stderr)
            install(root, pending, staged, version, date)
    except KeyboardInterrupt:
        raise SystemExit(
            f"cut interrupted; retry with version {version} and date {date}"
        ) from None
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        raise SystemExit(f"could not cut {version}: {exc}") from exc
    return [
        f"stage the copy and confirm its schemas match their source under schema/v{version}/: "
        f"git add spec/{version} conformance/{version} && rm -rf spec/{version}/schema/generated "
        f"&& pnpm exec tsp compile spec/{version} --emit @typespec/json-schema "
        f"&& git diff --exit-code spec/{version} "
        f'&& test -z "$(git ls-files --others --exclude-standard spec/{version})"',
        f"point the draft banner in spec/draft/AGENT-HOOKS-DRAFT.md at {version}",
        f"add the spec/README.md row for {version} and set the previous version to Superseded",
        f"move the CHANGELOG.md bullets under 'Unreleased specification' to 'Specification {version} — {date}'",
        "run the checks listed in RELEASING.md, then after the merge tag the merge commit "
        f"spec/{version}",
    ]


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("version", help="the new specification version, MAJOR.MINOR")
    parser.add_argument(
        "--date", default=dt.date.today().isoformat(), help="the release date"
    )
    parser.add_argument("--root", default=str(ROOT), help="the repository root")
    args = parser.parse_args(argv[1:])
    follow_ups = cut(Path(args.root).resolve(), args.version, args.date)
    print(f"cut spec/{args.version} and conformance/{args.version}; still to do:")
    for step in follow_ups:
        print(f"  - {step}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
