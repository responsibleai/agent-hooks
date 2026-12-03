#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Regression tests for scripts/check-version-consistency.py."""

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path

MODULE_SPEC = importlib.util.spec_from_file_location(
    "check_version_consistency",
    Path(__file__).with_name("check-version-consistency.py"),
)
assert MODULE_SPEC and MODULE_SPEC.loader
check_version_consistency = importlib.util.module_from_spec(MODULE_SPEC)
MODULE_SPEC.loader.exec_module(check_version_consistency)


class ReleaseTagTest(unittest.TestCase):
    def run_main(self, argv):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            props = root / check_version_consistency.MANIFEST
            props.parent.mkdir(parents=True)
            props.write_text(
                "<Project><PropertyGroup><Version>0.2.0-beta.1</Version>"
                "</PropertyGroup></Project>",
                encoding="utf-8",
            )
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                result = check_version_consistency.main(argv, root)
            return result, output.getvalue()

    def test_matching_release_tag_passes(self):
        result, _ = self.run_main(["--release-tag", "v0.2.0-beta.1"])
        self.assertEqual(result, 0)

    def test_mismatched_release_tag_fails(self):
        result, output = self.run_main(["--release-tag", "v0.2.0"])
        self.assertEqual(result, 1)
        self.assertIn("expected v0.2.0-beta.1", output)


if __name__ == "__main__":
    unittest.main(verbosity=2)
