#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Regression tests for scripts/cut-spec-version.py, on a draft built
in a temporary directory."""

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

MODULE_SPEC = importlib.util.spec_from_file_location(
    "cut_spec_version", Path(__file__).with_name("cut-spec-version.py")
)
assert MODULE_SPEC and MODULE_SPEC.loader
cut = importlib.util.module_from_spec(MODULE_SPEC)
MODULE_SPEC.loader.exec_module(cut)

DRAFT = """# Agent Hooks Specification — Draft

> **Draft:** This is the working text for the next specification version.
> It is not a released specification. The latest released version is
> [0.1](../0.1/AGENT-HOOKS-0.1.md). The draft is the version `draft`,
> wire string `agent-hooks/draft`. It changes without notice and is never
> claimed. A cut copies it to a numbered version and the numbered copy
> gets its own wire string.

> **Status:** Draft · **Version:** `DRAFT` · **Date:** 2026-11-03
> **Editors:** Someone

Every context carries `agent-hooks/draft`. The schema is
`spec/draft/schema/generated/agent-context.schema.json`.
"""
SOURCE = "/** The wire version agent-hooks/draft (§4.1). */\n"
EXAMPLE = '{"spec": "agent-hooks/draft", "interception_point": "input"}\n'
GENERATED = '{"$id": "https://responsibleai.github.io/agent-hooks/schema/draft/x.schema.json"}\n'


class CutTest(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        draft = self.root / "spec/draft"
        (draft / "schema/generated").mkdir(parents=True)
        (draft / "AGENT-HOOKS-DRAFT.md").write_text(DRAFT, encoding="utf-8")
        (draft / "DECLARATION-VERSIONS.md").write_text(
            "| 1.1 | `spec/draft/schema/generated/host-declaration-1.1.schema.json` |\n",
            encoding="utf-8",
        )
        (draft / "schema/generated/x.schema.json").write_text(
            GENERATED, encoding="utf-8"
        )
        (draft / "reserved-reasons.json").write_text(
            '{"$id": "https://responsibleai.github.io/agent-hooks/schema/draft/reserved-reasons.json"}\n',
            encoding="utf-8",
        )
        (draft / "schema/src").mkdir()
        (draft / "schema/src/agent-context.ts").write_text(SOURCE, encoding="utf-8")
        (draft / "schema/examples/AgentContext").mkdir(parents=True)
        (draft / "schema/examples/AgentContext/input.json").write_text(
            EXAMPLE, encoding="utf-8"
        )
        (self.root / "spec/0.1").mkdir()
        self.suite = self.root / "conformance/draft"
        (self.suite / "vectors").mkdir(parents=True)
        grammar_path = next(
            path.relative_to(cut.ROOT)
            for path in (cut.ROOT / "conformance").rglob("vectors.schema.json")
            if json.loads(path.read_text())["$id"]
            == cut.ID_ORIGIN + "draft/conformance/vectors.schema.json"
        )
        self.grammar = self.root / grammar_path
        self.grammar.parent.mkdir(parents=True, exist_ok=True)
        self.grammar.write_text(
            json.dumps(
                {
                    "$id": cut.ID_ORIGIN + "draft/conformance/vectors.schema.json",
                    "type": "object",
                    "properties": {
                        "introduced_in": {"$ref": "#/$defs/IntroducedIn"},
                        "payload": {"$ref": cut.ID_ORIGIN + "draft/x.schema.json"},
                    },
                    "required": ["payload"],
                    "$defs": {"IntroducedIn": {"enum": ["0.1", "draft"]}},
                }
            )
        )
        self.vector = self.suite / "vectors/AH-CTK-001.json"
        self.vector.write_text('{"introduced_in":"draft","payload":"draft"}')

    def test_freezes_matching_grammar_and_promotes_only_draft_markers(self) -> None:
        vectors = self.vector.parent
        (vectors / "AH-CTK-002.json").write_text('{"introduced_in":"0.1","payload":2}')
        (vectors / "AH-CTK-003.json").write_text('{"payload":3}')
        cut.cut(self.root, "0.8", "2026-12-01")
        released = self.root / "conformance/0.8/vectors"
        self.assertEqual(
            json.loads((released / self.vector.name).read_text()),
            {"introduced_in": "0.8", "payload": "draft"},
        )
        for name in ("AH-CTK-002.json", "AH-CTK-003.json"):
            self.assertEqual(
                json.loads((released / name).read_text()),
                json.loads((vectors / name).read_text()),
            )
        self.assertEqual(json.loads(self.vector.read_text())["introduced_in"], "draft")

    def test_rejects_bad_inputs_before_installing_either_bundle(self) -> None:
        grammar = self.grammar.read_text()
        for path, data in (
            (self.grammar, None),
            (self.grammar, "{"),
            (self.grammar, grammar.replace("x.schema.json", "absent.json")),
            (
                self.grammar,
                grammar.replace(
                    '"payload": {',
                    '"payload": {"$defs":{"unused":{"$ref":"#/missing"}},',
                ),
            ),
            (
                self.grammar,
                grammar.replace(
                    '"IntroducedIn": {',
                    '"Unused": {"$ref":"#/missing"}, "IntroducedIn": {',
                ),
            ),
            (self.grammar, grammar.replace('"type": "object"', '"type": "typo"')),
            (self.vector, '{"introduced_in":"draft"}'),
        ):
            with self.subTest(path=path, data=data):
                original = path.read_bytes()
                if data is None:
                    path.unlink()
                else:
                    path.write_text(data)
                with self.assertRaises(SystemExit):
                    cut.cut(self.root, "0.8", "2026-12-01")
                for parent in ("spec", "conformance"):
                    self.assertFalse((self.root / parent / "0.8").exists())
                path.write_bytes(original)

    def test_cli_reports_the_invalid_vector_and_removes_staging(self) -> None:
        self.vector.write_text('{"introduced_in":"draft"}')
        result = subprocess.run(
            [sys.executable, cut.__file__, "0.8", "--root", str(self.root)],
            cwd=self.root,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(
            f"{self.vector.name}: data must have required property", result.stderr
        )
        self.assertFalse(any(self.root.glob(".cut-*")))
        for parent in ("spec", "conformance"):
            self.assertFalse((self.root / parent / "0.8").exists())

    def test_preserves_an_existing_conformance_destination(self) -> None:
        existing = self.root / "conformance/0.8"
        existing.mkdir()
        with self.assertRaisesRegex(SystemExit, "immutable"):
            cut.cut(self.root, "0.8", "2026-12-01")
        self.assertTrue(existing.is_dir())
        self.assertFalse((self.root / "spec/0.8").exists())

    def test_interrupted_install_rolls_back_without_replacing_a_destination(
        self,
    ) -> None:
        spec, suite = (self.root / parent / "0.8" for parent in ("spec", "conformance"))
        move = cut.move_new

        def interrupt(source, target):
            if target == suite:
                raise KeyboardInterrupt
            move(source, target)

        with (
            patch.object(cut, "move_new", interrupt),
            self.assertRaisesRegex(SystemExit, "retry"),
        ):
            cut.cut(self.root, "0.8", "2026-12-01")
        self.assertFalse(spec.exists())
        self.assertFalse(suite.exists())
        suite.mkdir()
        with self.assertRaisesRegex(SystemExit, "refusing recovery"):
            cut.cut(self.root, "0.8", "2026-12-01")
        self.assertEqual(list(suite.iterdir()), [])
        self.assertFalse(spec.exists())
        suite.rmdir()
        cut.cut(self.root, "0.8", "2026-12-01")
        self.assertTrue((suite / "vectors" / self.vector.name).is_file())

    def test_process_death_after_first_install_resumes_only_its_own_cut(self) -> None:
        program = """
import os, runpy, sys
from pathlib import Path
cut = runpy.run_path(sys.argv[1])["cut"]
root = Path(sys.argv[2])
move = cut.__globals__["move_new"]
def stop(source, target):
    move(source, target)
    if target == root / "spec/0.8":
        os._exit(37)
cut.__globals__["move_new"] = stop
cut(root, "0.8", "2026-12-01")
"""
        child = subprocess.run([sys.executable, "-c", program, cut.__file__, self.root])
        self.assertEqual(child.returncode, 37)
        spec, suite = (self.root / parent / "0.8" for parent in ("spec", "conformance"))
        self.assertTrue(spec.is_dir())
        self.assertFalse(suite.exists())
        with self.assertRaisesRegex(SystemExit, "not the pending cut"):
            cut.cut(self.root, "0.8", "2026-12-02")
        saved = self.root / "saved"
        spec.rename(saved)
        spec.mkdir()
        with self.assertRaisesRegex(SystemExit, "refusing recovery"):
            cut.cut(self.root, "0.8", "2026-12-01")
        self.assertEqual(list(spec.iterdir()), [])
        self.assertFalse(suite.exists())
        spec.rmdir()
        saved.rename(spec)
        cut.cut(self.root, "0.8", "2026-12-01")
        self.assertTrue((suite / "vectors" / self.vector.name).is_file())
        self.assertFalse((self.root / ".cut-0.8.pending").exists())

    def test_exclusive_move_preserves_even_an_empty_directory(self) -> None:
        source, target = self.root / "source", self.root / "target"
        source.mkdir()
        target.mkdir()
        before = target.stat()
        with self.assertRaises(OSError):
            cut.move_new(source, target)
        self.assertTrue(os.path.samestat(before, target.stat()))
        self.assertTrue(source.is_dir())

    def test_checks_nested_schema_resources_in_their_own_scope(self) -> None:
        grammar = json.loads(self.grammar.read_text())
        grammar["$defs"]["Nested"] = {
            "$id": "sub/resource",
            "$defs": {"Inner": {"$id": "../../../v0.1/old", "type": "string"}},
        }
        for ref in (cut.ID_ORIGIN + "v0.1/old", cut.ID_ORIGIN + "draft/x.schema.json"):
            with self.subTest(ref=ref):
                grammar["properties"]["payload"] = {"$ref": ref}
                self.grammar.write_text(json.dumps(grammar))
                with self.assertRaises(SystemExit):
                    cut.cut(self.root, "0.8", "2026-12-01")
                self.assertFalse((self.root / "spec/0.8").exists())
                self.assertFalse((self.root / "conformance/0.8").exists())
        grammar["$defs"]["Nested"]["$defs"]["Inner"]["$id"] = (
            "https://example.org/inner"
        )
        grammar["properties"]["payload"] = {"$ref": "https://example.org/inner#"}
        grammar["$schema"] = "https://json-schema.org/draft/2020-12/schema"
        grammar["examples"] = [{"$id": cut.ID_ORIGIN + "v0.1/old"}]
        self.grammar.write_text(json.dumps(grammar))
        cut.cut(self.root, "0.8", "2026-12-01")

    def test_numbered_refusal_vectors_reach_the_intended_load_error(self) -> None:
        # A numbered loader checks spec before it checks for unknown members.
        cases = (
            (
                {"spec": "agent-hooks/draft", "policy": "agent-hooks/draft"},
                "unknown_field",
            ),
            ({"spec": "agent-hooks/9.0"}, "spec_unsupported"),
            ({}, "spec_unsupported"),
        )
        for i, (fields, error) in enumerate(cases, 1):
            (self.vector.parent / f"AH-CTK-{i:03}.json").write_text(
                json.dumps(
                    {
                        "host_declaration_invalid": True,
                        "host_declaration": {"bindings": [], **fields},
                        "expect": {"load": {"class": f"declaration_error:{error}"}},
                        "payload": {"spec": "agent-hooks/draft"},
                    }
                )
            )
        cut.cut(self.root, "0.8", "2026-12-01")
        for path in self.vector.parent.iterdir():
            with self.subTest(vector=path.name):
                source = json.loads(path.read_text())
                frozen = self.root / "conformance/0.8/vectors" / path.name
                vector = json.loads(frozen.read_text())
                decl = vector["host_declaration"]
                if decl.get("spec") != "agent-hooks/0.8":
                    error = "spec_unsupported"
                elif "policy" in decl:
                    error = "unknown_field"
                else:
                    self.fail("expected the numbered loader to refuse the declaration")
                self.assertEqual(
                    f"declaration_error:{error}", vector["expect"]["load"]["class"]
                )
                if error == "unknown_field":
                    source["host_declaration"]["spec"] = "agent-hooks/0.8"
                self.assertEqual(vector, source)

    def test_cut_writes_the_released_copy_and_leaves_the_draft(self) -> None:
        follow_ups = cut.cut(self.root, "0.2", "2026-12-01")
        released = (self.root / "spec/0.2/AGENT-HOOKS-0.2.md").read_text(
            encoding="utf-8"
        )
        self.assertEqual(
            released,
            """# Agent Hooks Specification — Version 0.2

> **Status:** Released · **Version:** `0.2` · **Date:** 2026-12-01
> **Editors:** Someone

Every context carries `agent-hooks/0.2`. The schema is
`spec/0.2/schema/generated/agent-context.schema.json`.
""",
        )
        self.assertFalse((self.root / "spec/0.2/AGENT-HOOKS-DRAFT.md").exists())
        self.assertIn(
            "`spec/0.2/schema/generated/host-declaration-1.1.schema.json`",
            (self.root / "spec/0.2/DECLARATION-VERSIONS.md").read_text(
                encoding="utf-8"
            ),
        )
        self.assertEqual(
            (self.root / "spec/0.2/schema/generated/x.schema.json").read_text(
                encoding="utf-8"
            ),
            '{"$id": "https://responsibleai.github.io/agent-hooks/schema/v0.2/x.schema.json"}\n',
        )
        self.assertEqual(
            (self.root / "spec/0.2/reserved-reasons.json").read_text(encoding="utf-8"),
            '{"$id": "https://responsibleai.github.io/agent-hooks/schema/v0.2/reserved-reasons.json"}\n',
        )
        # The copy carries its own wire string in every text file.
        self.assertEqual(
            (self.root / "spec/0.2/schema/examples/AgentContext/input.json").read_text(
                encoding="utf-8"
            ),
            '{"spec": "agent-hooks/0.2", "interception_point": "input"}\n',
        )
        self.assertEqual(
            (self.root / "spec/0.2/schema/src/agent-context.ts").read_text(
                encoding="utf-8"
            ),
            "/** The wire version agent-hooks/0.2 (§4.1). */\n",
        )
        # The draft is byte for byte what it was: its own version, its
        # own wire string.
        draft = self.root / "spec/draft"
        self.assertEqual(
            (draft / "AGENT-HOOKS-DRAFT.md").read_text(encoding="utf-8"), DRAFT
        )
        self.assertEqual(
            (draft / "schema/examples/AgentContext/input.json").read_text(
                encoding="utf-8"
            ),
            EXAMPLE,
        )
        self.assertEqual(
            (draft / "schema/src/agent-context.ts").read_text(encoding="utf-8"), SOURCE
        )
        self.assertEqual(
            (draft / "schema/generated/x.schema.json").read_text(encoding="utf-8"),
            GENERATED,
        )
        self.assertTrue(any("tsp compile spec/0.2" in step for step in follow_ups))
        self.assertTrue(
            any("spec/0.2" in step and "tag" in step for step in follow_ups)
        )

    def test_leaves_the_draft_workspace_package_out_of_the_copy(self) -> None:
        draft = self.root / "spec/draft"
        (draft / "package.json").write_text(
            '{"name": "@agent-hooks/spec-draft"}\n', encoding="utf-8"
        )
        (draft / "node_modules/.bin").mkdir(parents=True)
        (draft / "node_modules/.bin/tsp").write_text("", encoding="utf-8")
        cut.cut(self.root, "0.2", "2026-12-01")
        self.assertFalse((self.root / "spec/0.2/package.json").exists())
        self.assertFalse((self.root / "spec/0.2/node_modules").exists())
        self.assertTrue((draft / "package.json").is_file())
        self.assertTrue(
            (self.root / "spec/0.2/schema/generated/x.schema.json").is_file()
        )

    def test_refuses_bad_versions_dates_and_existing_folders(self) -> None:
        for version in ("0.2.0", "02.1", "draft", "0.١"):
            with self.assertRaises(SystemExit):
                cut.cut(self.root, version, "2026-12-01")
        with self.assertRaises(SystemExit):
            cut.cut(self.root, "0.2", "2026-12-1")
        with self.assertRaises(SystemExit):
            cut.cut(self.root, "0.1", "2026-12-01")
        self.assertFalse((self.root / "spec/0.2").exists())

    def test_refuses_a_draft_without_banner_or_header(self) -> None:
        with self.assertRaises(SystemExit):
            cut.released_text(
                "# Agent Hooks Specification — Draft\n\nno banner\n",
                "0.2",
                "2026-12-01",
            )
        with self.assertRaises(SystemExit):
            cut.released_text(
                "# Agent Hooks Specification — Draft\n\n> **Draft:** x\n\ntext\n",
                "0.2",
                "2026-12-01",
            )


if __name__ == "__main__":
    unittest.main(verbosity=2)
