#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Regression tests for scripts/check-version-consistency.py."""

import contextlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest.mock import patch

MODULE_SPEC = importlib.util.spec_from_file_location(
    "check_version_consistency",
    Path(__file__).with_name("check-version-consistency.py"),
)
assert MODULE_SPEC and MODULE_SPEC.loader
check_version_consistency = importlib.util.module_from_spec(MODULE_SPEC)
MODULE_SPEC.loader.exec_module(check_version_consistency)


class PlatformPinTest(unittest.TestCase):
    def run_check(self, package):
        with tempfile.TemporaryDirectory() as temporary:
            package_path = Path(temporary) / "package.json"
            package_path.write_text(json.dumps(package), encoding="utf-8")
            output = io.StringIO()
            with contextlib.redirect_stderr(output):
                result = check_version_consistency.check_no_committed_platform_pins(
                    package_path
                )
            return result, output.getvalue()

    def test_absent_optional_dependencies_pass(self):
        result, output = self.run_check({"name": "agent-hooks"})

        self.assertEqual(result, 0)
        self.assertEqual(output, "")

    def test_committed_optional_dependencies_fail(self):
        result, output = self.run_check(
            {"name": "agent-hooks", "optionalDependencies": {"platform": "1.0.0"}}
        )

        self.assertEqual(result, 1)
        self.assertEqual(
            output,
            "sdk/typescript/package.json commits optionalDependencies; "
            "platform pins are injected at publish time (see release.yml)\n",
        )

    def test_main_enforces_platform_pin_check(self):
        with (
            patch.object(
                check_version_consistency,
                "check_no_committed_platform_pins",
                return_value=1,
            ) as check,
            patch.object(
                check_version_consistency, "check_declaration_versions"
            ) as declarations,
        ):
            self.assertEqual(check_version_consistency.main(), 1)

        check.assert_called_once_with()
        declarations.assert_not_called()


class ReleaseTagTest(unittest.TestCase):
    def run_check(self, args, version="0.1.0-beta.4", python_version="0.1.0b4"):
        output = io.StringIO()
        with (
            patch.object(
                check_version_consistency,
                "check_no_committed_platform_pins",
                return_value=0,
            ),
            patch.object(
                check_version_consistency, "check_declaration_versions", return_value=0
            ),
            patch.object(
                check_version_consistency, "check_spec_versions", return_value=0
            ),
            patch.object(
                check_version_consistency,
                "read_versions",
                return_value={
                    "sdk/python/pyproject.toml": python_version,
                    "sdk/typescript/package.json": version,
                },
            ),
            contextlib.redirect_stdout(output),
        ):
            result = check_version_consistency.main(args)
        return result, output.getvalue()

    def test_matching_prerelease_and_stable_tags_pass(self):
        for version, python_version in (
            ("0.1.0-beta.4", "0.1.0b4"),
            ("1.0.0", "1.0.0"),
        ):
            with self.subTest(version=version):
                result, output = self.run_check(
                    ["--release-tag", f"v{version}"], version, python_version
                )
                self.assertEqual(result, 0, output)

    def test_mismatched_or_noncanonical_tags_fail(self):
        for tag in (
            "v0.1.0-beta.5",
            "v0.1.0",
            "0.1.0-beta.4",
            "v0.1.0b4",
            "v-csharp-0.1.0-beta.4",
            "spec/0.1",
            "v0.1.0-beta.4 ",
            "",
        ):
            with self.subTest(tag=tag):
                result, output = self.run_check(["--release-tag", tag])
                self.assertEqual(result, 1)
                self.assertIn("expected v0.1.0-beta.4", output)
                self.assertNotIn("version surfaces agree:", output)

    def test_release_tag_does_not_replace_manifest_agreement(self):
        result, output = self.run_check(
            ["--release-tag", "v0.1.0-beta.4"], python_version="0.1.0b5"
        )
        self.assertEqual(result, 1)
        self.assertIn("SDK version surfaces disagree", output)

    def test_legacy_versions_are_independent_of_the_rust_workspace(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for path, content in (
                (
                    "sdk/rust/Cargo.toml",
                    '[workspace.package]\nversion = "0.8.0-beta.1"\n',
                ),
                ("sdk/python/pyproject.toml", '[project]\nversion = "0.1.0b4"\n'),
                ("sdk/typescript/package.json", '{"version": "0.1.0-beta.4"}'),
            ):
                manifest = root / path
                manifest.parent.mkdir(parents=True, exist_ok=True)
                manifest.write_text(content, encoding="utf-8")
            self.assertEqual(
                check_version_consistency.read_versions(root),
                {
                    "sdk/python/pyproject.toml": "0.1.0b4",
                    "sdk/typescript/package.json": "0.1.0-beta.4",
                },
            )

    def test_release_tag_and_spec_tags_are_checked_together(self):
        with patch.object(
            check_version_consistency, "check_spec_tags", return_value=0
        ) as tags:
            result, output = self.run_check(
                ["--require-spec-tags", "--release-tag", "v0.1.0-beta.4"]
            )
        self.assertEqual(result, 0, output)
        tags.assert_called_once_with()
        with patch.object(check_version_consistency, "check_spec_tags", return_value=1):
            result, _ = self.run_check(
                ["--require-spec-tags", "--release-tag", "v0.1.0-beta.4"]
            )
        self.assertEqual(result, 1)

    def test_checks_without_a_release_tag_still_pass(self):
        result, output = self.run_check([])
        self.assertEqual(result, 0, output)

    def test_explicit_legacy_track_never_reads_csharp(self):
        with patch.object(
            check_version_consistency, "csharp_versions", side_effect=AssertionError
        ):
            result, output = self.run_check(
                ["--track", "legacy", "--release-tag", "v0.1.0-beta.4"]
            )
        self.assertEqual(result, 0, output)

    def test_legacy_rejects_expected_version_before_reading_any_manifest(self):
        output = io.StringIO()
        with (
            patch.object(
                check_version_consistency, "check_legacy", side_effect=AssertionError
            ),
            patch.object(
                check_version_consistency, "csharp_versions", side_effect=AssertionError
            ),
            contextlib.redirect_stderr(output),
            self.assertRaises(SystemExit) as error,
        ):
            check_version_consistency.main(
                ["--track", "legacy", "--expected-version", "1.0.0"]
            )
        self.assertEqual(error.exception.code, 2)
        self.assertIn(
            "--expected-version cannot be used with --track legacy", output.getvalue()
        )


CURRENT = "agent-hooks-declaration/1.1"
TYPES_RS = (
    'pub const DECLARATION_VERSION: &str = "agent-hooks-declaration/1.1";\n'
    "pub const SUPPORTED_DECLARATION_VERSIONS: &[&str] = "
    '&["agent-hooks-declaration/1.0", DECLARATION_VERSION];\n'
    'pub const SUPPORTED_SPEC_VERSIONS: &[&str] = &["0.1", "draft"];\n'
)
CONTRACT_ROW = f"| `{CURRENT}` | current | schema | 0.1.0-beta | |\n"
RELEASE_ROW = (
    f"| `v0.1.0-beta.4` | `agent-hooks-declaration/1.0`, `{CURRENT}` | `{CURRENT}` |\n"
)


class DeclarationTablesTest(unittest.TestCase):
    """The current row is read from each supported released bundle and the
    release row from VERSIONING.md, each from its own file."""

    def build(self, contract: str, release: str, schema: bool = True) -> Path:
        root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, root)
        types = root / "sdk/rust/core/src/types.rs"
        types.parent.mkdir(parents=True)
        types.write_text(TYPES_RS, encoding="utf-8")
        (root / "spec/0.1").mkdir(parents=True)
        (root / "spec/0.1/DECLARATION-VERSIONS.md").write_text(
            "# contract versions\n" + contract, encoding="utf-8"
        )
        (root / "VERSIONING.md").write_text(
            "# versioning\n" + release, encoding="utf-8"
        )
        if schema:
            generated = root / "spec/0.1/schema/generated"
            generated.mkdir(parents=True)
            (generated / "host-declaration-1.1.schema.json").write_text("{}\n")
        return root

    def run_check(self, root: Path):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            result = check_version_consistency.check_declaration_versions(root)
        return result, output.getvalue()

    def test_both_rows_in_their_files_pass(self):
        result, output = self.run_check(self.build(CONTRACT_ROW, RELEASE_ROW))
        self.assertEqual(result, 0, output)
        self.assertIn("declaration contract version agrees", output)

    def test_missing_current_row_fails(self):
        result, output = self.run_check(self.build("", RELEASE_ROW))
        self.assertEqual(result, 1)
        self.assertIn(
            "spec/0.1/DECLARATION-VERSIONS.md must have exactly one current row", output
        )

    def test_missing_release_row_fails(self):
        result, output = self.run_check(self.build(CONTRACT_ROW, ""))
        self.assertEqual(result, 1)
        self.assertIn("VERSIONING.md has no SDK release row accepting", output)

    def test_rows_in_the_wrong_files_fail(self):
        # A release row cannot stand in for a contract row, or vice versa.
        result, output = self.run_check(self.build(RELEASE_ROW, RELEASE_ROW))
        self.assertEqual(result, 1)
        self.assertIn(
            "spec/0.1/DECLARATION-VERSIONS.md must have exactly one current row", output
        )
        result, output = self.run_check(self.build(CONTRACT_ROW, CONTRACT_ROW))
        self.assertEqual(result, 1)
        self.assertIn("VERSIONING.md has no SDK release row accepting", output)

    def test_missing_schema_fails(self):
        result, output = self.run_check(
            self.build(CONTRACT_ROW, RELEASE_ROW, schema=False)
        )
        self.assertEqual(result, 1)
        self.assertIn("host-declaration-1.1.schema.json is missing", output)

    def test_released_contract_is_independent_of_sdk_current_and_draft(self):
        root = self.build(
            CONTRACT_ROW.replace(CURRENT, "agent-hooks-declaration/1.0"),
            RELEASE_ROW,
        )
        schema = root / "spec/0.1/schema/generated"
        (schema / "host-declaration-1.1.schema.json").rename(
            schema / "host-declaration-1.0.schema.json"
        )
        (root / "spec/draft").mkdir()
        result, output = self.run_check(root)
        self.assertEqual(result, 0, output)

    def test_unsupported_released_contract_fails(self):
        root = self.build(
            CONTRACT_ROW.replace(CURRENT, "agent-hooks-declaration/2.0"),
            RELEASE_ROW,
        )
        result, output = self.run_check(root)
        self.assertEqual(result, 1)
        self.assertIn("does not list agent-hooks-declaration/2.0", output)

    def test_missing_contract_table_fails_explicitly(self):
        root = self.build(CONTRACT_ROW, RELEASE_ROW)
        (root / "spec/0.1/DECLARATION-VERSIONS.md").unlink()
        result, output = self.run_check(root)
        self.assertEqual(result, 1)
        self.assertIn("spec/0.1/DECLARATION-VERSIONS.md is missing", output)


RUST_TYPES = "pub const SUPPORTED_SPEC_VERSIONS: &[&str] = &[{supported}];\n"
TS_INDEX = "export const SUPPORTED_SPEC_VERSIONS: readonly string[] = Object.freeze([{supported}]);\n"
PY_TYPES = "SUPPORTED_SPEC_VERSIONS: Final[tuple[str, ...]] = ({supported},)\n"
GO_TYPES = "var SupportedSpecVersions = []string{{{supported}}}\n"
CORES = {
    "sdk/rust/core/src/types.rs": RUST_TYPES,
    "sdk/typescript/src/index.ts": TS_INDEX,
    "sdk/python/python/agent_hooks/_types.py": PY_TYPES,
    "sdk/go/agenthooks/types.go": GO_TYPES,
}


class SpecVersionsTest(unittest.TestCase):
    """The four cores name the same supported specification versions,
    released ones and the draft, each with a folder, at least one
    released, and the VERSIONING.md row for the SDK version agrees."""

    def build(
        self,
        supported=("0.1",),
        folders=("0.1",),
        row="`0.1`",
        overrides=None,
    ):
        root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, root)
        quoted = ", ".join(f'"{v}"' for v in supported)
        for path, template in CORES.items():
            text = (overrides or {}).get(path) or template.format(supported=quoted)
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text, encoding="utf-8")
        for folder in folders:
            (root / "spec" / folder).mkdir(parents=True)
        (root / "VERSIONING.md").write_text(
            "| SDK release | Spec | Accepts | Current |\n| --- | --- | --- | --- |\n"
            f"| `v0.1.0-beta.4` | {row} | `agent-hooks-declaration/1.1` | `agent-hooks-declaration/1.1` |\n",
            encoding="utf-8",
        )
        return root

    def run_check(self, root):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            result = check_version_consistency.check_spec_versions(root, "0.1.0-beta.4")
        return result, output.getvalue()

    def test_agreeing_cores_pass(self):
        result, output = self.run_check(self.build())
        self.assertEqual(result, 0, output)
        self.assertIn("specification versions agree: 0.1", output)

    def test_released_versions_and_the_draft_pass_together(self):
        root = self.build(
            supported=("0.1", "0.2", "draft"),
            folders=("0.1", "0.2", "draft"),
            row="`0.1`, `0.2`, `draft`",
        )
        result, output = self.run_check(root)
        self.assertEqual(result, 0, output)
        self.assertIn("specification versions agree: 0.1, 0.2, draft", output)

    def test_disagreeing_core_fails(self):
        overrides = {
            "sdk/go/agenthooks/types.go": GO_TYPES.format(supported='"0.1", "draft"')
        }
        result, output = self.run_check(self.build(overrides=overrides))
        self.assertEqual(result, 1)
        self.assertIn("the SDKs disagree", output)
        self.assertIn("sdk/go/agenthooks/types.go: 0.1, draft", output)

    def test_entries_are_released_versions_or_the_draft_with_a_folder(self):
        result, output = self.run_check(
            self.build(supported=("0.1", "DRAFT"), row="`0.1`, `DRAFT`")
        )
        self.assertEqual(result, 1)
        self.assertIn("names DRAFT, not a MAJOR.MINOR version or draft", output)
        result, output = self.run_check(
            self.build(supported=("0.1", "0.2"), row="`0.1`, `0.2`")
        )
        self.assertEqual(result, 1)
        self.assertIn("spec/0.2/ does not exist", output)
        result, output = self.run_check(
            self.build(supported=("0.1", "draft"), row="`0.1`, `draft`")
        )
        self.assertEqual(result, 1)
        self.assertIn("spec/draft/ does not exist", output)

    def test_at_least_one_released_version(self):
        root = self.build(supported=("draft",), folders=("draft",), row="`draft`")
        result, output = self.run_check(root)
        self.assertEqual(result, 1)
        self.assertIn("names no released version", output)

    def test_error_lines_are_encoded(self):
        # The same line break in every core, so the check reaches the
        # version-shape rule and must print the value on one line.
        injected = "0.1\n::error::injected"
        root = self.build(supported=(injected,), row="`0.1`")
        result, output = self.run_check(root)
        self.assertEqual(result, 1)
        self.assertIn(
            "names 0.1%0A::error::injected, not a MAJOR.MINOR version or draft",
            output,
        )
        self.assertNotIn("\n::error::injected", output)
        # A disagreement lists each core's entries, encoded the same way.
        overrides = {
            "sdk/go/agenthooks/types.go": GO_TYPES.format(supported=f'"{injected}"')
        }
        result, output = self.run_check(self.build(overrides=overrides))
        self.assertEqual(result, 1)
        self.assertIn("sdk/go/agenthooks/types.go: 0.1%0A::error::injected", output)
        self.assertNotIn("\n::error::injected", output)

    def test_versioning_row_must_match(self):
        result, output = self.run_check(self.build(row="`0.1`, `0.2`"))
        self.assertEqual(result, 1)
        self.assertIn(
            "VERSIONING.md row for v0.1.0-beta.4 lists specification versions", output
        )
        root = self.build()
        (root / "VERSIONING.md").write_text("| none |\n", encoding="utf-8")
        result, output = self.run_check(root)
        self.assertEqual(result, 1)
        self.assertIn("has no SDK release row for v0.1.0-beta.4", output)


GIT_ENV = {
    **os.environ,
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "test",
    "GIT_AUTHOR_EMAIL": "test@example.invalid",
    "GIT_COMMITTER_NAME": "test",
    "GIT_COMMITTER_EMAIL": "test@example.invalid",
}


class CSharpTrackTest(unittest.TestCase):
    version = "0.8.0-beta.1"
    section = "### C# SDK (NuGet track)\n\n"
    columns = "| C# SDK tag | Compiled spec edition |\n| --- | --- |\n"
    row = "| `v-csharp-0.8.0-beta.1` | `0.8` |\n"
    header = "> **Status:** Released · **Version:** `0.8` · **Date:** 2026-12-10\n"

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.props = self.root / "sdk/csharp/Directory.Build.props"
        self.props.parent.mkdir(parents=True)
        self.manifest()
        self.table = self.root / "VERSIONING.md"
        self.table.write_text(self.section + self.columns + self.row)
        self.folder = self.root / "spec/0.8"
        (self.folder / "schema/src").mkdir(parents=True)
        (self.folder / "schema/generated").mkdir()
        (self.folder / "schema/src/main.tsp").write_text("namespace AgentHooks;")
        (self.folder / "schema/generated/HostDeclaration.json").write_text("{}")
        self.text = self.folder / "AGENT-HOOKS-0.8.md"
        self.text.write_text(self.header)
        self.vectors = self.root / "conformance/0.8/vectors"
        self.vectors.mkdir(parents=True)
        (self.vectors / "AH-CTK-1.json").write_text("{}")
        (self.root / "spec/draft").mkdir()

    def manifest(self, *, version=version, edition="0.8"):
        self.props.write_text(
            f"<Project><PropertyGroup><Version>{version}</Version>"
            f"<AgentHooksSpecVersion>{edition}</AgentHooksSpecVersion></PropertyGroup></Project>"
        )

    def run_check(self, *args, track="csharp"):
        output = io.StringIO()
        with (
            patch.object(check_version_consistency, "ROOT", self.root),
            patch.object(
                check_version_consistency,
                "check_legacy",
                side_effect=AssertionError if track == "csharp" else None,
                return_value=0,
            ),
            contextlib.redirect_stdout(output),
        ):
            result = check_version_consistency.main(["--track", track, *args])
        return result, output.getvalue()

    def test_released_edition_with_independent_version_and_tag(self):
        output = self.root / "outputs"
        result, msg = self.run_check(
            "--release-tag",
            "v-csharp-" + self.version,
            "--expected-version",
            self.version,
            "--github-output",
            str(output),
        )
        self.assertEqual(result, 0, msg)
        self.assertEqual(
            output.read_text(), "csharp_version=0.8.0-beta.1\ncsharp_spec_version=0.8\n"
        )
        self.assertEqual(self.run_check(track="all")[0], 0)
        for args in (
            ("--release-tag", "v" + self.version),
            ("--release-tag", "v-csharp-0.8.0"),
            ("--expected-version", "0.8.0"),
        ):
            with self.subTest(args=args):
                self.assertEqual(self.run_check(*args)[0], 1)

    def test_draft_is_allowed_in_ci_but_never_a_csharp_rehearsal_or_release(self):
        self.manifest(version="1.2.3-preview.1", edition="draft")
        self.table.write_text("")
        self.assertEqual(self.run_check(track="all")[0], 0)
        for args in ((), ("--release-tag", "v-csharp-1.2.3-preview.1")):
            result, msg = self.run_check(*args)
            self.assertEqual(result, 1)
            self.assertIn("released MAJOR.MINOR", msg)

    def test_noncanonical_versions_and_editions_fail_ci(self):
        for version in (
            "01.2.3",
            "0.01.2",
            "0.1.03",
            "0.1.0-beta.01",
            "0.1.0-",
            "0.1.0-a..1",
            "0.1.0+build",
            "v0.1.0",
            "0.1.0b1",
            "0.1.0 ",
        ):
            with self.subTest(version=version):
                self.manifest(version=version, edition="draft")
                self.assertEqual(self.run_check(track="all")[0], 1)
        for edition in ("08.1", "0.8.0", "../0.8", "0.9"):
            with self.subTest(edition=edition):
                self.manifest(edition=edition)
                self.assertEqual(self.run_check(track="all")[0], 1)

    def test_numbered_pin_can_land_before_its_version_bump_but_cannot_release(self):
        self.manifest(version="0.1.0-beta.4", edition="0.8")
        self.table.write_text(self.section + self.columns)
        self.assertEqual(self.run_check(track="all")[0], 0)
        self.assertEqual(self.run_check()[0], 1)

    def test_existing_mapping_must_match_exactly_once_on_both_tracks(self):
        for row in (
            self.row.replace("`0.8`", "`draft`"),
            self.row.replace("`0.8`", "`0.8`, `draft`"),
            self.row * 2,
        ):
            with self.subTest(row=row):
                self.table.write_text(self.section + self.columns + row)
                self.assertEqual(self.run_check(track="all")[0], 1)
                self.assertEqual(self.run_check()[0], 1)

    def test_only_the_csharp_mapping_table_can_satisfy_a_release(self):
        for misplaced in (
            "### Other SDK\n" + self.columns + self.row,
            "| Other tag | Edition |\n| --- | --- |\n" + self.row,
        ):
            with self.subTest(misplaced=misplaced):
                self.table.write_text(self.section + self.columns + "\n" + misplaced)
                self.assertEqual(self.run_check(track="all")[0], 0)
                self.assertEqual(self.run_check()[0], 1)

    def test_release_requires_all_bundle_inputs_and_vectors(self):
        for path in (
            self.text,
            self.folder / "schema/src/main.tsp",
            self.folder / "schema/generated/HostDeclaration.json",
            self.vectors / "AH-CTK-1.json",
        ):
            with self.subTest(path=path):
                original = path.read_bytes()
                path.unlink()
                self.assertEqual(self.run_check()[0], 1)
                path.write_bytes(original)

    def git(self, *args):
        subprocess.run(
            ["git", *args], cwd=self.root, env=GIT_ENV, check=True, capture_output=True
        )

    def test_absent_tag_requires_verified_header_and_a_notice_not_a_git_failure(self):
        self.assertEqual(self.run_check("--require-spec-tags")[0], 1)
        self.git("init", "-q", "-b", "main")
        result, msg = self.run_check("--require-spec-tags")
        self.assertEqual(result, 0, msg)
        self.assertIn("::notice::tag spec/0.8 is not yet present", msg)
        for header in (
            "",
            self.header.replace("Released", "Draft"),
            self.header.replace("`0.8`", "`0.1`"),
        ):
            self.text.write_text(header)
            self.assertEqual(self.run_check("--require-spec-tags")[0], 1)

    def test_present_tag_must_point_to_a_commit_on_this_history(self):
        self.git("init", "-q", "-b", "main")
        self.git("add", ".")
        self.git("commit", "-qm", "base")
        self.git("tag", "-a", "spec/0.8", "-m", "released")
        self.assertEqual(self.run_check("--require-spec-tags")[0], 0)
        self.git("checkout", "-q", "--orphan", "elsewhere")
        self.git("commit", "-qm", "unrelated")
        self.assertEqual(self.run_check("--require-spec-tags")[0], 1)

    def test_bad_vector_or_schema_fails_without_a_tag_check(self):
        vector = self.vectors / "AH-CTK-1.json"
        for content in ("{", "null", "[]"):
            with self.subTest(content=content):
                vector.write_text(content)
                self.assertEqual(self.run_check()[0], 1)
        vector.write_text("{}")
        (self.folder / "schema/generated/HostDeclaration.json").write_text("{")
        self.assertEqual(self.run_check()[0], 1)


@unittest.skipIf(sys.version_info < (3, 11), "Rust release checks require Python 3.11+")
class RustTrackTest(unittest.TestCase):
    version = "0.8.0-beta.1"

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.workspace = self.root / "sdk/rust/Cargo.toml"
        self.core = self.root / "sdk/rust/core/Cargo.toml"
        self.core.parent.mkdir(parents=True)
        self.workspace.write_text(
            f'[workspace.package]\nversion = "{self.version}"\n'
            '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n',
            encoding="utf-8",
        )
        self.core.write_text(
            '[package]\nname = "agent-hooks-sdk"\nversion.workspace = true\n',
            encoding="utf-8",
        )
        types = self.core.parent / "src/types.rs"
        types.parent.mkdir()
        types.write_text(
            RUST_TYPES.format(supported='"0.1", "draft"'), encoding="utf-8"
        )
        for edition, assets in (
            ("0.1", ("schema/generated/host-declaration-1.0.schema.json",)),
            ("0.8", ("schema/src/main.tsp", "schema/generated/HostDeclaration.json")),
        ):
            folder = self.root / "spec" / edition
            for asset in assets:
                path = folder / asset
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("{}", encoding="utf-8")
            (folder / f"AGENT-HOOKS-{edition}.md").write_text(
                CSharpTrackTest.header.replace("`0.8`", f"`{edition}`"),
                encoding="utf-8",
            )
            vectors = self.root / "conformance" / edition / "vectors"
            vectors.mkdir(parents=True)
            (vectors / "AH-CTK-1.json").write_text("{}", encoding="utf-8")
        self.table = self.root / "VERSIONING.md"
        self.table.write_text(
            "### Rust SDK (crates.io track)\n\n"
            "| Rust SDK tag | Opt-in spec edition |\n| --- | --- |\n"
            f"| `v-rust-{self.version}` | `0.8` |\n",
            encoding="utf-8",
        )

    def run_check(self, *args: str) -> tuple[int, str]:
        output = io.StringIO()
        with (
            patch.object(check_version_consistency, "ROOT", self.root),
            contextlib.redirect_stdout(output),
        ):
            result = check_version_consistency.main(["--track", "rust", *args])
        return result, output.getvalue()

    def git(self, *args: str) -> None:
        subprocess.run(
            ["git", *args],
            cwd=self.root,
            env=GIT_ENV,
            check=True,
            capture_output=True,
            timeout=30,
        )

    def init_history(self) -> None:
        self.git("init", "-q", "-b", "main")
        self.git("add", ".")
        self.git("commit", "-qm", "released bundles")

    def test_tagged_numbered_edition_allows_absent_historical_marker(self) -> None:
        self.init_history()
        args = (
            "--require-spec-tags",
            "--release-tag",
            f"v-rust-{self.version}",
            "--expected-version",
            self.version,
        )
        result, msg = self.run_check(*args)
        self.assertEqual(result, 1)
        self.assertIn("tag spec/0.8 does not exist", msg)
        self.git("tag", "-a", "spec/0.8", "-m", "released")
        output = self.root / "outputs"
        result, msg = self.run_check(*args, "--github-output", str(output))
        self.assertEqual(result, 0, msg)
        self.assertIn("tag spec/0.8 is on this history", msg)
        self.assertIn("::notice::tag spec/0.1 is not yet present", msg)
        self.assertEqual(
            output.read_text(encoding="utf-8"), f"rust_version={self.version}\n"
        )

    def test_present_nonancestor_tag_never_qualifies_as_absent(self) -> None:
        self.init_history()
        self.git("checkout", "-q", "--orphan", "elsewhere")
        self.git("commit", "-qm", "unrelated")
        self.git("tag", "spec/0.8")
        self.git("tag", "spec/0.1")
        self.git("checkout", "-q", "main")
        result, msg = self.run_check("--require-spec-tags")
        self.assertEqual(result, 1)
        self.assertIn("tag spec/0.8 is not an ancestor", msg)
        self.git("tag", "-f", "spec/0.8", "main")
        result, msg = self.run_check("--require-spec-tags")
        self.assertEqual(result, 1)
        self.assertIn("tag spec/0.1 is not an ancestor", msg)

    def test_missing_compatibility_tag_does_not_excuse_an_invalid_bundle(self) -> None:
        self.init_history()
        self.git("tag", "spec/0.8")
        for relative, content in (
            ("spec/0.1/AGENT-HOOKS-0.1.md", "No Released header"),
            ("spec/0.1/schema/generated/host-declaration-1.0.schema.json", "{"),
            ("conformance/0.1/vectors/AH-CTK-1.json", "[]"),
        ):
            with self.subTest(path=relative):
                path = self.root / relative
                original = path.read_bytes()
                path.write_text(content, encoding="utf-8")
                result, msg = self.run_check("--require-spec-tags")
                self.assertEqual(result, 1, msg)
                self.assertNotIn("::notice::", msg)
                path.write_bytes(original)

    def test_caller_cannot_override_the_tag_version_or_edition(self) -> None:
        output = self.root / "outputs"
        for args in (
            ("--release-tag", "v0.1.0-beta.4"),
            ("--release-tag", "v-rust-0.8.0"),
            ("--expected-version", "0.8.0"),
        ):
            with self.subTest(args=args):
                self.assertEqual(
                    self.run_check(*args, "--github-output", str(output))[0], 1
                )
                self.assertFalse(output.exists())
        workspace = self.workspace.read_text(encoding="utf-8")
        self.workspace.write_text(
            workspace.replace('"0.8"', '"draft"'), encoding="utf-8"
        )
        self.assertEqual(self.run_check()[0], 1)
        self.workspace.write_text(workspace, encoding="utf-8")
        self.table.write_text(
            self.table.read_text(encoding="utf-8").replace("`0.8`", "`draft`"),
            encoding="utf-8",
        )
        self.assertEqual(self.run_check()[0], 1)
        self.core.write_text(
            '[package]\nname = "agent-hooks-sdk"\nversion = "0.8.0"\n', encoding="utf-8"
        )
        result, msg = self.run_check()
        self.assertEqual(result, 1)
        self.assertIn("inherits the workspace version", msg)


class ReleaseRouteTest(unittest.TestCase):
    """Run the release workflow's actual route without any Actions credentials."""

    def test_event_matrix(self):
        bash = shutil.which("bash")
        if bash is None:
            self.fail("bash is required to exercise the release workflow")
        workflow = (
            check_version_consistency.ROOT / ".github/workflows/release.yml"
        ).read_text()
        step = workflow.split("        id: route\n", 1)[1].split("\n      - ", 1)[0]
        script = textwrap.dedent(step.split("        run: |\n", 1)[1])
        for event, ref_type, ref, track, dry, version, expected in (
            ("push", "tag", "v-csharp-1.0.0", "", "null", "", ("csharp", "true")),
            ("push", "tag", "v1.0.0", "", "null", "", ("legacy", "true")),
            ("push", "tag", "v-rust-0.8.0-beta.1", "", "null", "", ("rust", "true")),
            (
                "workflow_dispatch",
                "branch",
                "main",
                "rust",
                "true",
                "0.8.0-beta.1",
                ("rust", "false"),
            ),
            ("workflow_dispatch", "branch", "main", "rust", "false", "", None),
            (
                "workflow_dispatch",
                "tag",
                "v-rust-0.8.0-beta.1",
                "legacy",
                "false",
                "",
                None,
            ),
            ("workflow_dispatch", "tag", "v-csharp-1.0.0", "rust", "false", "", None),
            (
                "workflow_dispatch",
                "tag",
                "v-rust-0.8.0-beta.1",
                "rust",
                "true",
                "",
                ("rust", "false"),
            ),
            (
                "workflow_dispatch",
                "tag",
                "v-rust-0.8.0-beta.1",
                "rust",
                "false",
                "",
                ("rust", "true"),
            ),
            (
                "workflow_dispatch",
                "tag",
                "v-csharp-1.0.0",
                "csharp",
                "true",
                "",
                ("csharp", "false"),
            ),
            (
                "workflow_dispatch",
                "tag",
                "v-csharp-1.0.0",
                "csharp",
                "false",
                "",
                ("csharp", "true"),
            ),
            (
                "workflow_dispatch",
                "tag",
                "v1.0.0",
                "legacy",
                "false",
                "",
                ("legacy", "true"),
            ),
            ("workflow_dispatch", "tag", "v1.0.0", "csharp", "false", "", None),
            ("workflow_dispatch", "tag", "v1.0.0", "rust", "false", "", None),
            (
                "workflow_dispatch",
                "tag",
                "v-rust-0.8.0-beta.1",
                "csharp",
                "false",
                "",
                None,
            ),
            ("workflow_dispatch", "tag", "v-csharp-1.0.0", "legacy", "true", "", None),
            ("workflow_dispatch", "tag", "other", "legacy", "false", "", None),
            ("workflow_dispatch", "tag", "v1.0.0", "legacy", "false", "1.0.0", None),
            (
                "workflow_dispatch",
                "branch",
                "main",
                "csharp",
                "true",
                "1.0.0",
                ("csharp", "false"),
            ),
            (
                "workflow_dispatch",
                "branch",
                "v-csharp-1.0.0",
                "legacy",
                "true",
                "",
                ("legacy", "false"),
            ),
            ("workflow_dispatch", "branch", "main", "legacy", "true", "1.0.0", None),
            ("workflow_dispatch", "branch", "main", "csharp", "false", "", None),
            ("workflow_dispatch", "branch", "main", "unknown", "true", "", None),
            ("workflow_dispatch", "tag", "v-csharp-1.0.0", "csharp", "null", "", None),
            ("push", "branch", "main", "", "null", "", None),
        ):
            with (
                self.subTest(
                    event=event, ref=ref, track=track, dry=dry, version=version
                ),
                tempfile.TemporaryDirectory() as tmp,
            ):
                output = Path(tmp) / "output"
                result = subprocess.run(
                    [bash, "-ec", script],
                    capture_output=True,
                    timeout=30,
                    env={
                        **os.environ,
                        "GITHUB_EVENT_NAME": event,
                        "GITHUB_REF_TYPE": ref_type,
                        "GITHUB_REF_NAME": ref,
                        "REQUESTED_TRACK": track,
                        "REQUESTED_DRY_RUN": dry,
                        "EXPECTED_VERSION": version,
                        "GITHUB_OUTPUT": str(output),
                    },
                )
                if expected is None:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(output.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(
                        output.read_text(),
                        f"track={expected[0]}\npublish={expected[1]}\n",
                    )


class CrateIndexTest(unittest.TestCase):
    def test_publish_preflight_fails_closed(self) -> None:
        bash = shutil.which("bash")
        if bash is None:
            self.fail("bash is required to exercise the registry preflight")
        root = check_version_consistency.ROOT
        workflow = (root / ".github/workflows/release.yml").read_text(encoding="utf-8")
        step = workflow.split("        id: registry\n", 1)[1].split("\n      - ", 1)[0]
        script = textwrap.dedent(step.split("        run: |\n", 1)[1])
        version = "0.8.0-beta.1"
        digest = "a" * 64
        current = {
            "name": "agent-hooks-sdk",
            "vers": version,
            "cksum": digest,
            "yanked": False,
        }
        old = {**current, "vers": "0.1.0-beta.3"}
        cases = (
            ("absent", [old], 0, "false"),
            ("match", [old, current], 0, "true"),
            ("conflict", [{**current, "cksum": "b" * 64}], 0, None),
            ("yanked", [{**current, "yanked": True}], 0, None),
            ("duplicate", [old, old], 0, None),
            (
                "malformed non-target",
                [old, {"name": "agent-hooks-sdk", "vers": "0.1.0"}],
                0,
                None,
            ),
            ("bad JSON", ["{not json"], 0, None),
            ("empty", [], 0, None),
            ("transport fails after data", [old], 28, None),
        )
        for label, records, curl_status, expected in cases:
            with self.subTest(case=label), tempfile.TemporaryDirectory() as temporary:
                output = Path(temporary) / "output"
                lines = [
                    record if isinstance(record, str) else json.dumps(record)
                    for record in records
                ]
                result = subprocess.run(
                    [
                        bash,
                        "-c",
                        'curl() { printf "%s" "$INDEX"; return "$CURL_STATUS"; }\n'
                        'python3() { "$PYTHON_EXE" "$@"; }\n' + script,
                    ],
                    cwd=root,
                    capture_output=True,
                    timeout=30,
                    env={
                        **os.environ,
                        "INDEX": "".join(f"{line}\n" for line in lines),
                        "CURL_STATUS": str(curl_status),
                        "PYTHON_EXE": Path(sys.executable).as_posix(),
                        "VERSION": version,
                        "DIGEST": digest,
                        "GITHUB_OUTPUT": output.as_posix(),
                    },
                )
                if expected is None:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(output.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(
                        output.read_text(encoding="utf-8"), f"published={expected}\n"
                    )


class SpecTagsTest(unittest.TestCase):
    """Every released specification version the SDKs support carries
    the tag spec/<X.Y> on an ancestor of HEAD; the draft needs none."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        types = self.root / "sdk/rust/core/src/types.rs"
        types.parent.mkdir(parents=True)
        types.write_text(
            RUST_TYPES.format(supported='"0.1", "draft"'), encoding="utf-8"
        )
        self.git("init", "-q", "-b", "main")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "spec 0.1")

    def git(self, *args):
        return subprocess.run(
            ["git", "-C", str(self.root), *args],
            env=GIT_ENV,
            check=True,
            capture_output=True,
            text=True,
        ).stdout

    def run_check(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            result = check_version_consistency.check_spec_tags(self.root)
        return result, output.getvalue()

    def test_missing_tag_fails(self):
        result, output = self.run_check()
        self.assertEqual(result, 1)
        self.assertIn("tag spec/0.1 does not exist", output)

    def test_tag_on_the_history_passes(self):
        self.git("tag", "spec/0.1")
        (self.root / "later.txt").write_text("x\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "later")
        result, output = self.run_check()
        self.assertEqual(result, 0, output)
        self.assertIn("tag spec/0.1 is on this history", output)
        self.assertIn("draft is not a released version and carries no tag", output)
        self.assertNotIn("spec/draft", output)

    def test_tag_off_the_history_fails(self):
        self.git("checkout", "-q", "--orphan", "elsewhere")
        (self.root / "other.txt").write_text("x\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "elsewhere")
        self.git("tag", "spec/0.1")
        self.git("checkout", "-q", "main")
        result, output = self.run_check()
        self.assertEqual(result, 1)
        self.assertIn("tag spec/0.1 is not an ancestor of HEAD", output)

    def test_main_accepts_the_flags_only(self):
        for args in (
            ["--something"],
            ["--require-spec-tags", "--print-supported"],
            ["--release-tag"],
            ["--print-supported", "--release-tag", "v0.1.0-beta.4"],
        ):
            with self.subTest(args=args), self.assertRaises(SystemExit) as raised:
                check_version_consistency.main(args)
            self.assertEqual(raised.exception.code, 2)

    def test_print_supported_lists_the_entries_and_checks_nothing(self):
        output = io.StringIO()
        with (
            patch.object(
                check_version_consistency,
                "supported_spec_versions",
                return_value=("0.1", "draft"),
            ),
            patch.object(
                check_version_consistency, "check_no_committed_platform_pins"
            ) as pins,
            contextlib.redirect_stdout(output),
        ):
            result = check_version_consistency.main(["--print-supported"])
        self.assertEqual(result, 0)
        self.assertEqual(output.getvalue(), "0.1\ndraft\n")
        pins.assert_not_called()


if __name__ == "__main__":
    unittest.main(verbosity=2)
