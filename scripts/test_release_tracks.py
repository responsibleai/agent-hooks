# Copyright (c) Microsoft. All rights reserved.

"""Exercise the actual Git-tree planner with synthetic commits; no refs or tags."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import authorize_release as auth
from release_tracks import PLATFORMS, git, plan, snapshot


class PlanTest(unittest.TestCase):
    def tree(self, base="HEAD", changes=None):
        with tempfile.TemporaryDirectory() as home:
            env = dict(os.environ, GIT_INDEX_FILE=str(Path(home) / "index"))

            def run(*args, data=None):
                return subprocess.check_output(
                    ["git", *args], env=env, input=data, text=True
                ).strip()

            run("read-tree", base)
            for path, content in (changes or {}).items():
                if content is None:
                    run("update-index", "--force-remove", "--", path)
                else:
                    blob = run("hash-object", "-w", "--stdin", data=content)
                    run("update-index", "--add", "--cacheinfo", "100644", blob, path)
            return run("write-tree")

    def setUp(self):
        self.base = self.tree(changes={"sdk/go/VERSION": "0.1.0-beta.4"})

    def test_only_intentionally_bumped_tracks(self):
        props = "sdk/csharp/Directory.Build.props"
        old = snapshot(self.base)[0]["csharp"]
        changes = {props: git("show", f"{self.base}:{props}").replace(old, "41.0.0")}
        self.assertEqual(
            plan(self.base, self.tree(self.base, changes)),
            {"csharp": "v-csharp-41.0.0"},
        )
        changes["sdk/go/VERSION"] = "1.0.0"
        self.assertEqual(
            plan(self.base, self.tree(self.base, changes)),
            {"go": "sdk/go/v1.0.0", "csharp": "v-csharp-41.0.0"},
        )

    def test_install_unmapped_and_invalid(self):
        before = self.tree(self.base, {"sdk/go/VERSION": None})
        self.assertEqual(plan(before, self.base), {})
        self.assertEqual(
            plan(self.base, self.tree(self.base, {"new-file": "value"})), {}
        )
        for value in ("0.1", "0.1.0-beta.03", "0.1.0-beta.2", "2.0.0"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                plan(self.base, self.tree(self.base, {"sdk/go/VERSION": value}))
        path = "sdk/typescript/package.json"
        pkg = json.loads(git("show", f"{self.base}:{path}"))
        with self.assertRaises(ValueError):
            plan(
                self.base,
                self.tree(self.base, {path: json.dumps(dict(pkg, version="41.0.0"))}),
            )

    def test_native_manifests_and_path_dependency_locks_are_not_sibling_bumps(self):
        for track in ("rust", "typescript", "python"):
            versions, _ = snapshot(self.base)
            new = "41.0.0-beta.1"
            changes = {}

            def replace(path, pattern, value):
                old = git("show", f"{self.base}:{path}")
                updated, count = re.subn(pattern, value, old, flags=re.M)
                self.assertGreater(count, 0, path)
                changes[path] = updated

            replace(f"sdk/{track}/Cargo.toml", '^version = ".*"$', f'version = "{new}"')
            for lang in (
                ("rust", "typescript", "python") if track == "rust" else (track,)
            ):
                names = {"rust": "sdk|ffi", "typescript": "node", "python": "python"}[
                    track
                ]
                replace(
                    f"sdk/{lang}/Cargo.lock",
                    rf'(name = "agent-hooks-(?:{names})"\nversion = ")[^"]+',
                    r"\g<1>" + new,
                )
            if track == "python":
                replace(
                    "sdk/python/pyproject.toml",
                    '^version = ".*"$',
                    'version = "41.0.0b1"',
                )
            if track == "typescript":
                for directory in ("", *(f"npm/{target}/" for target in PLATFORMS)):
                    replace(
                        f"sdk/typescript/{directory}package.json",
                        re.escape(versions[track]),
                        new,
                    )
            self.assertEqual(
                plan(self.base, self.tree(self.base, changes)),
                {track: f"v-{track}-{new}"},
            )

    def test_numbered_spec_requires_suite_and_selects_no_sdk(self):
        changes = {"spec/99.0/AGENT-HOOKS-99.0.md": "spec"}
        with self.assertRaises(ValueError):
            plan(self.base, self.tree(self.base, changes))
        changes.update(
            {
                "conformance/99.0/vectors.schema.json": "{}",
                "conformance/99.0/vectors/AH-CTK-1.json": "{}",
            }
        )
        self.assertEqual(
            plan(self.base, self.tree(self.base, changes)), {"spec": "spec/99.0"}
        )


class AuthorizationTest(unittest.TestCase):
    def test_only_reviewed_merge_produces_checkout_identity(self):
        sha, tag = "a" * 40, "v-rust-1.0.0"
        pr = dict(
            merged_at="2026-10-10",
            number=1,
            merge_commit_sha=sha,
            head={"sha": "b" * 40},
            base={"ref": "main", "repo": {"full_name": "responsibleai/agent-hooks"}},
        )
        with (
            patch.object(auth.subprocess, "run"),
            patch.object(auth, "plan", return_value={"rust": tag}),
            patch.object(auth, "snapshot", return_value=({"rust": "1.0.0"}, set())),
            patch.object(
                auth,
                "api",
                side_effect=lambda url: [] if url.endswith("/reviews") else [pr],
            ),
            patch.object(auth.subprocess, "check_output", return_value="reviewed-tree"),
            patch.object(auth, "git", return_value="reviewed-tree"),
            patch.object(auth, "approved", return_value=True) as approval,
            patch.object(auth, "signed_target") as signature,
            patch.dict(
                os.environ,
                ENABLED="true",
                RELEASE_OPERATORS="owner",
                GITHUB_ACTOR="owner",
                GITHUB_TRIGGERING_ACTOR="owner",
            ),
        ):
            self.assertEqual(auth.authorize(sha, tag, False), ("rust", sha))
            signature.assert_not_called()
            approval.return_value = False
            with self.assertRaisesRegex(ValueError, "approval"):
                auth.authorize(sha, tag, False)
            approval.return_value = True
            with (
                patch.object(auth, "git", return_value="other-tree"),
                self.assertRaisesRegex(ValueError, "tree differs"),
            ):
                auth.authorize(sha, tag, False)
            with self.assertRaisesRegex(ValueError, "exactly one"):
                auth.authorize("c" * 40, tag, False)
            signature.side_effect = ValueError("untrusted signature")
            with self.assertRaisesRegex(ValueError, "untrusted signature"):
                auth.authorize(sha, tag, True)

    def test_publish_requires_opt_in_and_two_authorized_actor_identities(self):
        with patch.object(subprocess, "run"), patch.dict(os.environ, {}, clear=True):
            with self.assertRaisesRegex(ValueError, "not enabled"):
                auth.authorize("a" * 40, "v-rust-1.0.0", True)
            with patch.dict(
                os.environ,
                ENABLED="true",
                RELEASE_OPERATORS="maintainer",
                GITHUB_ACTOR="maintainer",
                GITHUB_TRIGGERING_ACTOR="automation",
            ):
                with self.assertRaisesRegex(ValueError, "human maintainer"):
                    auth.authorize("a" * 40, "v-rust-1.0.0", True)

    def test_final_independent_review_before_merge(self):
        pr = {
            "head": {"sha": "abc"},
            "user": {"login": "author"},
            "merged_at": "2026-10-10",
        }
        review = dict(
            id=1,
            user=dict(login="reviewer", type="User"),
            state="APPROVED",
            author_association="COLLABORATOR",
            submitted_at="2026-10-09",
            commit_id="abc",
        )
        self.assertTrue(auth.approved(pr, [review]))
        for override in (
            dict(commit_id="old"),
            dict(user=dict(login="author", type="User")),
            dict(author_association="NONE"),
            dict(submitted_at="2026-10-11"),
        ):
            self.assertFalse(auth.approved(pr, [dict(review, **override)]))
        self.assertFalse(
            auth.approved(pr, [review, dict(review, id=2, state="DISMISSED")])
        )

    def test_signed_tag_is_bound_to_embedded_name_target_and_authorized_key(self):
        with self.assertRaisesRegex(ValueError, "trusted"):
            auth.signed_target("spec/0.8", "a" * 40, "")
        with patch.object(
            auth,
            "git",
            side_effect=[
                "oid",
                "tag",
                "object " + "a" * 40 + "\ntype commit\ntag spec/0.7",
            ],
        ):
            with self.assertRaisesRegex(ValueError, "mismatch"):
                auth.signed_target("spec/0.8", "a" * 40, "maintainer ssh-ed25519 key")
