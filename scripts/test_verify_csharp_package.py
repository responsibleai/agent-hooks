#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""NuGet candidate regressions; no SDK, registry credentials or network needed."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import warnings
from zipfile import ZipFile

if __package__:
    from .verify_csharp_package import verify_package
else:
    from verify_csharp_package import verify_package


class CSharpPackageTest(unittest.TestCase):
    version = "0.8.0-beta.1"
    commit = "b" * 40
    nuspec = f"""<package xmlns="http://schemas.microsoft.com/packaging/2013/05/nuspec.xsd">
      <metadata><id>ResponsibleAI.AgentHooks</id><version>{version}</version>
        <license type="expression">MIT</license><readme>README.md</readme>
        <description>C# SDK (spec 0.8)</description><repository type="git" commit="{commit}"/>
        <dependencies><group targetFramework="net8.0"/></dependencies>
      </metadata></package>"""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.pkg = Path(tmp.name) / f"ResponsibleAI.AgentHooks.{self.version}.nupkg"
        self.parts = {
            "ResponsibleAI.AgentHooks.nuspec": self.nuspec,
            "README.md": "readme",
            "lib/net8.0/ResponsibleAI.AgentHooks.dll": b"assembly",
            "lib/net8.0/ResponsibleAI.AgentHooks.xml": "<doc/>",
            "[Content_Types].xml": b"content",
            "_rels/.rels": b"relationships",
            "package/services/metadata/core-properties/abcdef012345.psmdcp": b"metadata",
        }

    def pack(self, *, extra=(), omit=(), nuspec=None):
        with ZipFile(self.pkg, "w") as archive:
            for name, payload in self.parts.items():
                if name not in omit:
                    archive.writestr(
                        name,
                        nuspec
                        if name.endswith(".nuspec") and nuspec is not None
                        else payload,
                    )
            for name in extra:
                archive.writestr(name, b"extra")

    def verify(self, *, pkg=None, edition="0.8", commit=commit):
        verify_package(pkg or self.pkg, self.version, edition, commit)

    def test_managed_package_with_matching_release_identity(self):
        self.pack()
        self.verify()
        self.pack(nuspec=self.nuspec.replace("(spec 0.8)", "(draft spec)"))
        self.verify(edition="draft", commit=None)
        with self.assertRaisesRegex(ValueError, "description"):
            self.verify()

    def test_cli_only_needs_a_spec_root_for_consumer_smoke(self):
        self.pack()
        args = [
            sys.executable,
            str(Path(__file__).with_name("verify_csharp_package.py")),
            "--nupkg",
            str(self.pkg),
            "--expected-version",
            self.version,
            "--expected-spec",
            "0.8",
        ]
        metadata = subprocess.run(args, capture_output=True, text=True)
        self.assertEqual(metadata.returncode, 0, metadata.stderr)
        smoke = subprocess.run(
            [*args, "--consumer-smoke"], capture_output=True, text=True
        )
        self.assertEqual(smoke.returncode, 2)
        self.assertIn("--consumer-smoke requires --spec-root", smoke.stderr)

    def test_extra_or_renamed_package_is_rejected(self):
        self.pack()
        for suffix in ("symbols.snupkg", "another.nupkg"):
            path = self.pkg.with_name(suffix)
            path.touch()
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, "sibling"):
                self.verify()
            path.unlink()
        renamed = self.pkg.with_name("ResponsibleAI.AgentHooks.0.8.0.nupkg")
        self.pkg.rename(renamed)
        with self.assertRaisesRegex(ValueError, "expected a file named"):
            self.verify(pkg=renamed)

    def test_zip_content_is_an_exact_allowlist(self):
        for name in (
            "runtimes/linux/native/lib.so",
            "tools/extra.dll",
            "lib/net9.0/ResponsibleAI.AgentHooks.dll",
            "lib/net8.0/dependency.dll",
            "lib/net8.0/extra.xml",
            "build/auto.targets",
            "misc",
            "../README.md",
            "package/services/metadata/core-properties/nested/extra.psmdcp",
        ):
            with (
                self.subTest(name=name),
                self.assertRaisesRegex(ValueError, "unexpected ZIP entry"),
            ):
                self.pack(extra=[name])
                self.verify()
        for name in (
            "README.md",
            "lib/net8.0/ResponsibleAI.AgentHooks.dll",
            "lib/net8.0/ResponsibleAI.AgentHooks.xml",
            "ResponsibleAI.AgentHooks.nuspec",
        ):
            with (
                self.subTest(name=name),
                self.assertRaisesRegex(ValueError, "missing ZIP entries"),
            ):
                self.pack(omit=[name])
                self.verify()
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)
            self.pack(extra=["ResponsibleAI.AgentHooks.nuspec"])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.verify()

    def test_incorrect_or_ambiguous_nuspec_is_rejected(self):
        for original, replacement, field in (
            ("ResponsibleAI.AgentHooks</id>", "Another.Package</id>", "id"),
            ("</id>", "</id><id>Another.Package</id>", "id"),
            (self.version, "0.8.0", "version"),
            ("README.md", "other.md", "readme"),
            ('type="expression"', 'type="file"', "license"),
            ("MIT", "GPL", "license"),
            (self.commit, "d" * 40, "commit"),
            ("(spec 0.8)", "(spec 0.8) (draft spec)", "description"),
            ("(spec 0.8)", "(spec 0.80)", "description"),
            (
                'targetFramework="net8.0"/>',
                'targetFramework="net8.0"><dependency id="JsonSchema.Net"/></group>',
                "dependencies",
            ),
        ):
            with (
                self.subTest(field=field, replacement=replacement),
                self.assertRaisesRegex(ValueError, field),
            ):
                self.pack(nuspec=self.nuspec.replace(original, replacement))
                self.verify()


if __name__ == "__main__":
    unittest.main()
