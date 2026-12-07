#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Regression tests for scripts/cut-spec-version.py, on a draft built
in a temporary directory."""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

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

    def test_preserves_an_existing_conformance_destination(self) -> None:
        existing = self.root / "conformance/0.8"
        existing.mkdir()
        with self.assertRaisesRegex(SystemExit, "immutable"):
            cut.cut(self.root, "0.8", "2026-12-01")
        self.assertTrue(existing.is_dir())
        self.assertFalse((self.root / "spec/0.8").exists())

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
