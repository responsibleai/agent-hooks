#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Report .NET draft vector outcomes (not all Category=draft tests) from TRX.

Every vector is printed in the node test runner style the TypeScript draft step
uses (``✔``/``✖``/``﹣ draft AH-CTK-NNN title``) followed by ``ℹ`` totals, and
the same lines are written to the GitHub step summary under a totals line.
"""

import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

NS = {"t": "http://microsoft.com/schemas/VisualStudio/TeamTest/2010"}
VECTOR_TEST = re.compile(
    r"^AgentHooks\.Tests\.ConformanceTests\.ReferenceHarnessPassesVector"
    r'\(id: "(AH-CTK-\d+)"\)$'
)
MARKER = "DRAFT_VECTOR_RESULT "
ROOT = Path(__file__).resolve().parents[3]
SYMBOLS = {"pass": "✔", "fail": "✖", "skip": "﹣"}
MAX_DETAIL = 500
MAX_SAMPLE = 5


def one_line(text: str) -> str:
    return " ".join(text.split())[:MAX_DETAIL]


def expected_vectors(directory: Path) -> dict[str, str]:
    vectors = {}
    for path in directory.glob("AH-CTK-*.json"):
        vector = json.loads(path.read_text(encoding="utf-8"))
        vectors[vector["id"]] = vector.get("title", "")
    return vectors


def collect(trx: Path, expected: dict[str, str]) -> dict[str, tuple[str, str]]:
    results = {}
    for test in ET.parse(trx).findall(".//t:UnitTestResult", NS):
        match = VECTOR_TEST.fullmatch(test.get("testName", ""))
        if match is None:
            continue
        identity = match[1]
        if identity in results:
            raise ValueError(f"duplicate vector result: {identity}")
        metadata = None
        for line in test.findtext("t:Output/t:StdOut", "", NS).splitlines():
            if line.startswith(MARKER):
                if metadata is not None:
                    raise ValueError(f"duplicate vector metadata: {identity}")
                metadata = json.loads(line[len(MARKER) :])
                if metadata["id"] != identity:
                    raise ValueError(f"vector metadata ID mismatch: {identity}")
        outcome = test.get("outcome")
        known_failure = metadata.get("knownFailure") if metadata else None
        if outcome == "Failed":
            status = "fail"
            detail = test.findtext("t:Output/t:ErrorInfo/t:Message", "", NS)
            if not detail:
                detail = "Test failed without an error message."
        elif outcome == "Passed":
            if metadata is None or metadata["status"] not in SYMBOLS:
                raise ValueError(f"missing or invalid vector metadata: {identity}")
            status = metadata["status"]
            detail = metadata["detail"]
            if status == "fail":
                detail = "; ".join(metadata["failures"]) or detail
        elif outcome == "NotExecuted":
            status = "skip"
            detail = test.findtext("t:Output/t:ErrorInfo/t:Message", "", NS)
            detail = detail or "Test runner did not execute this vector."
        else:
            raise ValueError(f"unsupported test outcome for {identity}: {outcome}")
        if known_failure is not None:
            detail = f"Known failure: {known_failure}. {detail}"
        results[identity] = (status, one_line(detail or ""))

    if not expected or results.keys() != expected.keys():
        missing = sorted(expected.keys() - results.keys())
        unexpected = sorted(results.keys() - expected.keys())
        raise ValueError(
            f"incomplete vector report: {len(missing)} missing, "
            f"{len(unexpected)} unexpected (missing: {sample(missing)}; "
            f"unexpected: {sample(unexpected)})"
        )
    return results


def sample(ids: list[str]) -> str:
    """Keep mismatch diagnostics short enough to survive the detail cap."""
    if not ids:
        return "none"
    shown = ", ".join(ids[:MAX_SAMPLE])
    omitted = len(ids) - MAX_SAMPLE
    return f"{shown}, … {omitted} more" if omitted > 0 else shown


def counts(results: dict[str, tuple[str, str]]) -> dict[str, int]:
    return {
        status: sum(row[0] == status for row in results.values()) for status in SYMBOLS
    }


def vector_lines(
    results: dict[str, tuple[str, str]], titles: dict[str, str]
) -> list[str]:
    lines = []
    for identity, (status, detail) in sorted(results.items()):
        line = (
            f"{SYMBOLS[status]} draft {identity} {one_line(titles[identity])}".rstrip()
        )
        if status == "skip":
            line += f" # SKIP {detail}" if detail else " # SKIP"
        lines.append(line)
        if status == "fail" and detail:
            lines.append(f"  error: {detail}")
    return lines


def log(results: dict[str, tuple[str, str]], titles: dict[str, str]) -> str:
    total = counts(results)
    return "\n".join(
        [
            *vector_lines(results, titles),
            f"ℹ vectors {len(results)}",
            f"ℹ pass {total['pass']}",
            f"ℹ fail {total['fail']}",
            f"ℹ skipped {total['skip']}",
        ]
    )


def markdown(results: dict[str, tuple[str, str]], titles: dict[str, str]) -> str:
    total = counts(results)
    body = "\n".join(vector_lines(results, titles)).replace("```", "'''")
    return "\n".join(
        [
            "### .NET draft vectors",
            "",
            f"**{total['pass']} passed, {total['fail']} failed, "
            f"{total['skip']} skipped** ({len(results)} vectors).",
            "",
            "Vector outcomes only; other `Category=draft` tests are excluded. "
            "Known failures, if any, count as failed vectors even when accepted by "
            "the test suite; unexpected passes still fail the test.",
            "",
            "<details>",
            "<summary>Per-vector results</summary>",
            "",
            "```text",
            body,
            "```",
            "",
            "</details>",
            "",
        ]
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trx", type=Path)
    parser.add_argument("--summary", type=Path, help="Append to a GitHub step summary")
    args = parser.parse_args()
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        titles = expected_vectors(ROOT / "conformance/draft/vectors")
        results = collect(args.trx, titles)
        print(log(results, titles))
        report = markdown(results, titles)
        code = 0
    except (
        OSError,
        ET.ParseError,
        ValueError,
        KeyError,
        TypeError,
        AttributeError,
    ) as error:
        report = (
            f"### .NET draft vectors\n\nReport unavailable: {one_line(str(error))}\n"
        )
        print(f".NET draft vector report failed: {error}", file=sys.stderr)
        code = 1
    if args.summary:
        with args.summary.open("a", encoding="utf-8") as summary:
            summary.write(report + "\n")
    return code


if __name__ == "__main__":
    sys.exit(main())
