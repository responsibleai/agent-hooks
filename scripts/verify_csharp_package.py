#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Verify an unsigned C# NuGet candidate, optionally as an offline .NET 8 consumer."""

from __future__ import annotations

import argparse
import filecmp
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from xml.sax.saxutils import quoteattr
from zipfile import BadZipFile, ZipFile

PACKAGE = "ResponsibleAI.AgentHooks"
NUSPEC = f"{PACKAGE}.nuspec"
REQUIRED = {
    NUSPEC,
    "README.md",
    f"lib/net8.0/{PACKAGE}.dll",
    f"lib/net8.0/{PACKAGE}.xml",
    "_rels/.rels",
    "[Content_Types].xml",
}


def verify_package(nupkg: Path, version: str, edition: str, commit: str | None) -> None:
    if nupkg.name != f"{PACKAGE}.{version}.nupkg" or not nupkg.is_file():
        raise ValueError(f"expected a file named {PACKAGE}.{version}.nupkg")
    for path in nupkg.parent.iterdir():
        if path != nupkg and path.suffix.lower() in {".nupkg", ".snupkg"}:
            raise ValueError(f"unexpected sibling package: {path.name}")
    with ZipFile(nupkg) as archive:
        names = set()
        for info in archive.infolist():
            name = info.orig_filename
            if name in names or stat.S_IFMT(info.external_attr >> 16) not in (
                0,
                stat.S_IFREG,
            ):
                raise ValueError(f"duplicate or non-regular ZIP entry: {name!r}")
            if name not in REQUIRED and not re.fullmatch(
                r"package/services/metadata/core-properties/[A-Za-z0-9_-]+\.psmdcp",
                name,
            ):
                raise ValueError(f"unexpected ZIP entry: {name!r}")
            names.add(name)
        if missing := REQUIRED - names:
            raise ValueError(f"missing ZIP entries: {sorted(missing)}")
        if corrupt := archive.testzip():
            raise ValueError(f"invalid ZIP checksum: {corrupt}")
        root = ET.fromstring(archive.read(NUSPEC))

    namespace, separator, local_name = root.tag.rpartition("}")
    if local_name != "package":
        raise ValueError("expected nuspec <package>")
    ns = namespace + separator

    def one(parent: ET.Element, field: str) -> ET.Element:
        nodes = parent.findall(ns + field)
        if len(nodes) != 1:
            raise ValueError(f"expected one nuspec <{field}>")
        return nodes[0]

    metadata = one(root, "metadata")
    for field, value in (
        ("id", PACKAGE),
        ("version", version),
        ("readme", "README.md"),
        ("license", "MIT"),
    ):
        node = one(metadata, field)
        if node.text != value or (
            field == "license" and node.get("type") != "expression"
        ):
            raise ValueError(f"incorrect nuspec {field}: expected {value}")
    if commit is not None and one(metadata, "repository").get("commit") != commit:
        raise ValueError(f"nuspec repository commit does not match {commit}")
    if metadata.findall(".//{*}dependency"):
        raise ValueError("nuspec must not have any package dependencies")
    if edition != "draft":
        description = one(metadata, "description").text or ""
        if f"(spec {edition})" not in description or "(draft spec)" in description:
            raise ValueError(f"nuspec description must identify only (spec {edition})")


PROGRAM = r"""
using System.Reflection;
using System.Text.Json;
using ResponsibleAI.AgentHooks;

static void Require(bool ok, string message)
{
    if (!ok) throw new InvalidOperationException(message);
}

var edition = args[0];
var wire = $"agent-hooks/{edition}";
var assembly = typeof(HookEmitter).Assembly;
Require(assembly.GetName().Name == "ResponsibleAI.AgentHooks", "Wrong assembly");
var metadata = assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
    .Single(a => a.Key == "AgentHooksSpecVersion");
Require(metadata.Value == edition && HookEmitter.SpecVersion == wire, "Wrong compiled edition");

const string prefix = "AgentHooks.Schemas.";
var embedded = assembly.GetManifestResourceNames().Where(n => n.StartsWith(prefix, StringComparison.Ordinal));
var schemas = Directory.GetFiles(args[1], "*.json");
var expected = schemas.Select(p => prefix + Path.GetFileName(p));
Require(schemas.Length > 0 && embedded.Order(StringComparer.Ordinal).SequenceEqual(expected.Order(StringComparer.Ordinal)),
    "Embedded schema names differ from the selected bundle");
foreach (var path in schemas)
{
    using var resource = assembly.GetManifestResourceStream(prefix + Path.GetFileName(path))!;
    using var bytes = new MemoryStream();
    resource.CopyTo(bytes);
    Require(bytes.ToArray().SequenceEqual(File.ReadAllBytes(path)), $"Embedded schema differs: {path}");
}

static string Declaration(string spec) => JsonSerializer.Serialize(new { spec, bindings = Array.Empty<object>() });
var registry = new HostRegistry();
HookEmitter.ValidateDeclaration(Declaration(wire), registry);
try
{
    HookEmitter.ValidateDeclaration(Declaration(edition == "draft" ? "agent-hooks/0.8" : "agent-hooks/draft"), registry);
    throw new InvalidOperationException("Accepted an unsupported declaration");
}
catch (DeclarationException e) when (e.Code == "declaration_error:spec_unsupported") { }

var calls = 0;
var emitter = HookEmitter.CreateBuilder().OnPreToolCall((request, _) =>
{
    calls++;
    Require(request.ToolCall.Name == "lookup", "Wrong request");
    return Task.FromResult(PreToolHookResponse.Allow());
}).Build();
var result = await emitter.EmitAsync(new PreToolCallRequest
{
    Timestamp = DateTimeOffset.UtcNow,
    ToolCall = new() { Id = "t-1", Name = "lookup", Args = new() },
});
Require(calls == 1 && result.Proceeds && result.Verdict.Decision == VerdictDecision.Allow, "Pre-tool call failed");
Console.WriteLine($"Verified package consumer: {wire}, {schemas.Length} embedded schemas");
"""


def consumer_smoke(
    nupkg: Path, version: str, edition: str, spec_root: Path, work_dir: Path | None
) -> None:
    schemas = (spec_root / "schema/generated").resolve()
    if spec_root.name != edition or not schemas.is_dir():
        raise ValueError(f"--spec-root must be the spec/{edition} bundle")
    with tempfile.TemporaryDirectory(
        prefix="csharp-consumer-", dir=work_dir
    ) as directory:
        root = Path(directory).resolve()
        cache = root / "packages"
        env = {
            **os.environ,
            "TMPDIR": str(root),
            "TMP": str(root),
            "TEMP": str(root),
            "DOTNET_CLI_HOME": str(root),
            "DOTNET_CLI_TELEMETRY_OPTOUT": "1",
            "DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE": "true",
            "DOTNET_GENERATE_ASPNET_CERTIFICATE": "false",
            "MSBUILDDISABLENODEREUSE": "1",
            "UseSharedCompilation": "false",
            "NUGET_PACKAGES": str(cache),
        }
        (root / "global.json").write_text(
            '{"sdk":{"version":"8.0.100","rollForward":"latestFeature","allowPrerelease":false}}'
        )
        # Stop MSBuild's upward search when --work-dir is inside another project.
        for name in (
            "Directory.Build.props",
            "Directory.Build.targets",
            "Directory.Packages.props",
        ):
            (root / name).write_text("<Project />\n", encoding="utf-8")
        (root / "NuGet.Config").write_text(
            f'<configuration><packageSources><clear/><add key="candidate" value={quoteattr(str(nupkg.resolve().parent))}/>'
            "</packageSources><fallbackPackageFolders><clear/></fallbackPackageFolders></configuration>",
            encoding="utf-8",
        )
        (root / "Consumer.csproj").write_text(
            '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework>'
            "<OutputType>Exe</OutputType><ImplicitUsings>enable</ImplicitUsings></PropertyGroup>"
            f'<ItemGroup><PackageReference Include="{PACKAGE}" Version={quoteattr(f"[{version}]")} /></ItemGroup></Project>',
            encoding="utf-8",
        )
        (root / "Program.cs").write_text(PROGRAM, encoding="utf-8")
        subprocess.run(
            [
                "dotnet",
                "restore",
                "--configfile",
                "NuGet.Config",
                "-p:NuGetAudit=false",
            ],
            cwd=root,
            env=env,
            check=True,
        )
        restored = cache / PACKAGE.lower() / version.lower() / nupkg.name.lower()
        if not restored.is_file() or not filecmp.cmp(nupkg, restored, shallow=False):
            raise ValueError("restored package is not the verified candidate")
        subprocess.run(
            [
                "dotnet",
                "run",
                "--no-restore",
                "-c",
                "Release",
                "--",
                edition,
                str(schemas),
            ],
            cwd=root,
            env=env,
            check=True,
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nupkg", required=True, type=Path)
    parser.add_argument("--expected-version", required=True)
    parser.add_argument("--expected-spec", required=True)
    parser.add_argument(
        "--spec-root",
        type=Path,
        help="spec bundle to compare with the packaged schemas (required for --consumer-smoke)",
    )
    parser.add_argument("--expected-commit")
    parser.add_argument("--consumer-smoke", action="store_true")
    parser.add_argument(
        "--work-dir",
        type=Path,
        help="parent for the isolated consumer (defaults to TMPDIR)",
    )
    args = parser.parse_args()
    if args.consumer_smoke and args.spec_root is None:
        parser.error("--consumer-smoke requires --spec-root")
    try:
        verify_package(
            args.nupkg, args.expected_version, args.expected_spec, args.expected_commit
        )
        if args.consumer_smoke:
            consumer_smoke(
                args.nupkg,
                args.expected_version,
                args.expected_spec,
                args.spec_root,
                args.work_dir,
            )
    except (
        ValueError,
        OSError,
        BadZipFile,
        ET.ParseError,
        subprocess.CalledProcessError,
    ) as exc:
        print(f"package verification failed: {exc}", file=sys.stderr)
        return 1
    print(f"Verified {args.nupkg.name} for spec/{args.expected_spec}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
