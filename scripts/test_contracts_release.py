# Copyright (c) Microsoft. All rights reserved.

"""Exercise release admission with temporary Git repositories, without registry writes."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from contracts_release import Candidate, ReleaseError, authorize, git, read_candidate


class CandidateTests(unittest.TestCase):
    def test_uses_the_standalone_manifest_and_requires_a_canonical_preview(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            node = root / "sdk/typescript/packages/contracts/package.json"
            node.parent.mkdir(parents=True)
            for name, version in (
                ("@responsibleai/agent-hooks", "0.1.0-beta.4"),
                ("@responsibleai/agent-hooks-contracts", "0.1.0"),
                ("@responsibleai/agent-hooks-contracts", "0.1.0-beta.04"),
                ("@responsibleai/agent-hooks-contracts", "0.1.0-beta.4\nwrong=value"),
            ):
                with self.subTest(name=name, version=version):
                    node.write_text(
                        json.dumps({"name": name, "version": version}), encoding="utf-8"
                    )
                    with self.assertRaises(ReleaseError):
                        read_candidate("node", root)
            node.write_text(
                json.dumps(
                    {
                        "name": "@responsibleai/agent-hooks-contracts",
                        "version": "0.1.0-rc.2",
                    }
                ),
                encoding="utf-8",
            )
            self.assertEqual(read_candidate("node", root).channel, "rc")

            python = root / "sdk/python/packages/agent-hooks-contracts/pyproject.toml"
            python.parent.mkdir(parents=True)
            python.write_text(
                '[project]\nname = "agent-hooks-contracts"\nversion = "0.1.0b4"\n',
                encoding="utf-8",
            )
            candidate = read_candidate("python", root)
            self.assertEqual(candidate.tag, "v-contracts-python-0.1.0b4")
            self.assertEqual(
                candidate.filename, "agent_hooks_contracts-0.1.0b4-py3-none-any.whl"
            )
            authorize(candidate, {"PUBLISH": "false"}, root)
            with self.assertRaisesRegex(ReleaseError, "does not match"):
                authorize(
                    candidate, {"PUBLISH": "false", "EXPECTED_VERSION": "0.1.0b5"}, root
                )
            with self.assertRaisesRegex(ReleaseError, "true or false"):
                authorize(candidate, {}, root)


class SignedTagTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.source = root / "source"
        self.checkout = root / "checkout"
        self.source.mkdir()
        self.key = root / "fixture-key"
        git(self.source, "init", "-q", "-b", "main")
        for field, value in (
            ("user.name", "Release test"),
            ("user.email", "fixture@example.invalid"),
            ("commit.gpgsign", "false"),
            ("gpg.format", "ssh"),
            ("user.signingKey", str(self.key)),
        ):
            git(self.source, "config", field, value)
        subprocess.run(
            ["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(self.key)],
            check=True,
            timeout=15,
        )
        git(self.source, "commit", "--allow-empty", "-qm", "Earlier fixture")
        git(self.source, "commit", "--allow-empty", "-qm", "Current fixture")
        git(root, "clone", "--no-tags", str(self.source), str(self.checkout))
        self.candidate = Candidate("node", "0.1.0-beta.4", "fixture.tgz", "beta")
        self.env = {
            "PUBLISH": "true",
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REPOSITORY": "responsibleai/agent-hooks",
            "GITHUB_REF": "refs/heads/main",
            "GITHUB_RUN_ATTEMPT": "1",
            "GITHUB_SHA": git(self.checkout, "rev-parse", "HEAD"),
            "RELEASE_ALLOWED_SIGNERS": "fixture@example.invalid "
            + self.key.with_suffix(".pub").read_text(encoding="utf-8").strip(),
        }

    def test_accepts_only_an_allowed_signed_tag_for_this_main_commit(self) -> None:
        git(self.source, "tag", "-s", self.candidate.tag, "-m", "Fixture tag")
        authorize(self.candidate, self.env, self.checkout)
        with self.assertRaisesRegex(ReleaseError, "valid SSH signature"):
            authorize(
                self.candidate,
                {**self.env, "RELEASE_ALLOWED_SIGNERS": "invalid"},
                self.checkout,
            )
        with self.assertRaisesRegex(ReleaseError, "Configure"):
            authorize(
                self.candidate,
                {**self.env, "RELEASE_ALLOWED_SIGNERS": ""},
                self.checkout,
            )

    def test_denies_non_main_fork_nonmanual_and_retry_before_fetch(self) -> None:
        for field, value in (
            ("GITHUB_REF", "refs/heads/feature"),
            ("GITHUB_REPOSITORY", "fork/agent-hooks"),
            ("GITHUB_EVENT_NAME", "push"),
            ("GITHUB_RUN_ATTEMPT", "2"),
        ):
            with (
                self.subTest(field=field),
                self.assertRaisesRegex(ReleaseError, "new manual run"),
            ):
                authorize(self.candidate, {**self.env, field: value}, self.checkout)

    def test_denies_unsigned_misnamed_or_stale_tag(self) -> None:
        tag = self.candidate.tag
        with self.assertRaisesRegex(ReleaseError, "git fetch"):
            authorize(self.candidate, self.env, self.checkout)
        git(self.source, "tag", "-a", tag, "-m", "Unsigned fixture")
        with self.assertRaisesRegex(ReleaseError, "must carry an SSH signature"):
            authorize(self.candidate, self.env, self.checkout)

        git(self.checkout, "tag", "-d", tag)
        git(self.source, "tag", "-s", "other-name", "-m", "Mismatched fixture")
        git(self.source, "update-ref", f"refs/tags/{tag}", "refs/tags/other-name")
        with self.assertRaisesRegex(
            ReleaseError, "annotated tag naming this exact commit"
        ):
            authorize(self.candidate, self.env, self.checkout)

        git(self.checkout, "tag", "-d", tag)
        git(self.source, "tag", "-s", "-f", tag, "HEAD^", "-m", "Earlier fixture")
        with self.assertRaisesRegex(
            ReleaseError, "annotated tag naming this exact commit"
        ):
            authorize(self.candidate, self.env, self.checkout)

    def test_denies_non_ssh_signature_before_verification(self) -> None:
        tag = self.candidate.tag
        sha = self.env["GITHUB_SHA"]
        tag_fields = f"refs/tags/{tag}\t{tag}\tcommit\t{sha}"
        with (
            patch(
                "contracts_release.git",
                side_effect=[sha, "", tag_fields + "\n-----BEGIN PGP SIGNATURE-----"],
            ),
            self.assertRaisesRegex(ReleaseError, "must carry an SSH signature"),
        ):
            authorize(self.candidate, self.env, self.checkout)


if __name__ == "__main__":
    unittest.main()
