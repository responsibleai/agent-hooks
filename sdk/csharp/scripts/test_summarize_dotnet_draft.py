#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Regression tests for the .NET draft vector report."""

import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    "summarize_dotnet_draft", Path(__file__).with_name("summarize-dotnet-draft.py")
)
assert SPEC and SPEC.loader
summary = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(summary)


class DraftSummaryTest(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.trx = Path(self.temporary.name) / "draft.trx"
        self.root = ET.Element("TestRun", xmlns=summary.NS["t"])
        self.results = ET.SubElement(self.root, "Results")
        self.expected = {}

    def add(self, identity, outcome="Passed", status="pass", detail="", known=None):
        self.expected[identity] = f"title {identity}"
        test = ET.SubElement(
            self.results,
            "UnitTestResult",
            testName=f'AgentHooks.Tests.ConformanceTests.ReferenceHarnessPassesVector(id: "{identity}")',
            outcome=outcome,
        )
        output = ET.SubElement(test, "Output")
        if status is not None:
            ET.SubElement(output, "StdOut").text = summary.MARKER + json.dumps(
                dict(
                    id=identity,
                    status=status,
                    detail=detail,
                    failures=[detail] if status == "fail" else [],
                    knownFailure=known,
                )
            )
        if outcome in {"Failed", "NotExecuted"}:
            ET.SubElement(ET.SubElement(output, "ErrorInfo"), "Message").text = detail
        return test

    def collect(self):
        ET.ElementTree(self.root).write(self.trx, encoding="utf-8")
        return summary.collect(self.trx, self.expected)

    def log(self):
        return summary.log(self.collect(), self.expected)

    def test_every_vector_is_listed_like_the_typescript_runner(self):
        self.add("AH-CTK-001")
        self.add("AH-CTK-002", outcome="Failed", status="fail", detail="bad\nvalue")
        self.add(
            "AH-CTK-110",
            status="skip",
            detail="missing capabilities: incremental_output",
        )
        ET.SubElement(
            self.results, "UnitTestResult", testName="OtherDraftTest", outcome="Passed"
        )
        self.assertEqual(
            self.log().splitlines(),
            [
                "✔ draft AH-CTK-001 title AH-CTK-001",
                "✖ draft AH-CTK-002 title AH-CTK-002",
                "  error: bad value",
                "﹣ draft AH-CTK-110 title AH-CTK-110 # SKIP missing capabilities: incremental_output",
                "ℹ vectors 3",
                "ℹ pass 1",
                "ℹ fail 1",
                "ℹ skipped 1",
            ],
        )
        report = summary.markdown(self.collect(), self.expected)
        self.assertIn("**1 passed, 1 failed, 1 skipped** (3 vectors)", report)
        self.assertIn("```text\n✔ draft AH-CTK-001 title AH-CTK-001\n", report)
        self.assertNotIn("OtherDraftTest", report)

    def test_failed_assertion_overrides_skip_and_unexpected_pass(self):
        self.add(
            "AH-CTK-110",
            outcome="Failed",
            status="skip",
            detail="Skip assertion failed",
        )
        self.add(
            "AH-CTK-001",
            outcome="Failed",
            detail="now passes; remove it",
            known="old bug",
        )
        log = self.log()
        self.assertIn("ℹ pass 0\nℹ fail 2\nℹ skipped 0", log)
        self.assertIn("  error: Known failure: old bug. now passes; remove it", log)

    def test_known_failure_remains_distinct_and_counts_as_failed_vector(self):
        self.add(
            "AH-CTK-001", status="fail", detail="output mismatch", known="tracked bug"
        )
        log = self.log()
        self.assertIn("✖ draft AH-CTK-001", log)
        self.assertIn("  error: Known failure: tracked bug. output mismatch", log)

    def test_runner_exception_without_metadata_still_reports_failure(self):
        self.add("AH-CTK-001", outcome="Failed", status=None, detail="Runner exploded")
        self.assertIn(
            "✖ draft AH-CTK-001 title AH-CTK-001\n  error: Runner exploded", self.log()
        )

    def test_real_runner_skip_includes_reason(self):
        self.add(
            "AH-CTK-001", outcome="NotExecuted", status=None, detail="not supported"
        )
        self.assertIn(
            "﹣ draft AH-CTK-001 title AH-CTK-001 # SKIP not supported", self.log()
        )

    def test_missing_duplicate_and_unannotated_results_are_errors(self):
        self.add("AH-CTK-001")
        self.expected["AH-CTK-002"] = ""
        with self.assertRaisesRegex(ValueError, "missing: AH-CTK-002"):
            self.collect()
        del self.expected["AH-CTK-002"]
        self.add("AH-CTK-001")
        with self.assertRaisesRegex(ValueError, "duplicate vector result"):
            self.collect()
        self.results.clear()
        self.add("AH-CTK-001", status=None)
        with self.assertRaisesRegex(ValueError, "missing or invalid vector metadata"):
            self.collect()

    def test_mismatch_counts_survive_summary_detail_cap(self):
        for number in range(1, 8):
            self.add(f"AH-CTK-{900 + number}")
        expected = {f"AH-CTK-{number:03d}": "" for number in range(1, 121)}
        self.collect()
        destination = Path(self.temporary.name) / "summary.md"
        argv = ["summary", str(self.trx), "--summary", str(destination)]
        with (
            mock.patch("sys.argv", argv),
            mock.patch.object(summary, "expected_vectors", return_value=expected),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            self.assertEqual(summary.main(), 1)
        report = destination.read_text(encoding="utf-8")
        self.assertIn("incomplete vector report: 120 missing, 7 unexpected", report)
        self.assertIn(
            "missing: AH-CTK-001, AH-CTK-002, AH-CTK-003, AH-CTK-004, AH-CTK-005,"
            " … 115 more;",
            report,
        )
        self.assertIn(
            "unexpected: AH-CTK-901, AH-CTK-902, AH-CTK-903, AH-CTK-904,"
            " AH-CTK-905, … 2 more)",
            report,
        )

    def test_empty_inventory_is_an_error(self):
        self.add("AH-CTK-001")
        self.expected.clear()
        with self.assertRaisesRegex(ValueError, "0 missing, 1 unexpected"):
            self.collect()

    def test_inventory_uses_vector_ids_not_descriptive_filenames(self):
        directory = Path(self.temporary.name)
        (directory / "AH-CTK-001-basic-loop.json").write_text(
            '{"id": "AH-CTK-001", "title": "Basic loop"}', encoding="utf-8"
        )
        self.assertEqual(
            summary.expected_vectors(directory), {"AH-CTK-001": "Basic loop"}
        )

    def test_cli_prints_log_appends_summary_and_surfaces_missing_trx(self):
        self.add("AH-CTK-001")
        self.collect()
        destination = Path(self.temporary.name) / "summary.md"
        destination.write_text("Existing summary\n", encoding="utf-8")
        argv = ["summary", str(self.trx), "--summary", str(destination)]
        with (
            mock.patch("sys.argv", argv),
            mock.patch.object(summary, "expected_vectors", return_value=self.expected),
            contextlib.redirect_stdout(io.StringIO()) as out,
        ):
            self.assertEqual(summary.main(), 0)
            self.trx.unlink()
            with contextlib.redirect_stderr(io.StringIO()) as errors:
                self.assertEqual(summary.main(), 1)
        self.assertIn(
            "✔ draft AH-CTK-001 title AH-CTK-001\nℹ vectors 1", out.getvalue()
        )
        report = destination.read_text(encoding="utf-8")
        self.assertTrue(report.startswith("Existing summary\n"))
        self.assertIn("**1 passed, 0 failed, 0 skipped**", report)
        self.assertIn("Report unavailable:", report)
        self.assertIn("vector report failed:", errors.getvalue())


if __name__ == "__main__":
    unittest.main()
