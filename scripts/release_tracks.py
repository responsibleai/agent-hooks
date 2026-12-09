# Copyright (c) Microsoft. All rights reserved.

"""Compute release intent from two Git trees. Never consult or mutate a registry."""

import argparse
import json
import re
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


NUM = r"(0|[1-9][0-9]*)"
CORE = rf"{NUM}\.{NUM}\.{NUM}"
SPEC = rf"{NUM}\.{NUM}"
PLATFORMS = (
    "linux-x64-gnu",
    "linux-arm64-gnu",
    "darwin-x64",
    "darwin-arm64",
    "win32-x64-msvc",
)


def ordered(v):
    m = re.fullmatch(CORE + rf"(?:-(alpha|beta|rc)\.{NUM})?", v)
    if not m:
        raise ValueError(f"noncanonical SDK version: {v!r}")
    a, b, c, pre, serial = m.groups()
    return (
        int(a),
        int(b),
        int(c),
        ("alpha", "beta", "rc", None).index(pre),
        int(serial or 0),
    )


def snapshot(ref):
    files = set(
        git(
            "ls-tree", "-r", "--name-only", ref, "sdk", "spec", "conformance"
        ).splitlines()
    )

    def read(path):
        return git("show", f"{ref}:{path}")

    def cargo(path):
        return tomllib.loads(read(f"sdk/{path}/Cargo.toml"))

    def pkg(path):
        return json.loads(read(f"sdk/typescript/{path}package.json"))

    def same(actual, expected, path):
        if actual != expected:
            raise ValueError(f"{path}: expected {expected!r}, found {actual!r}")

    rust = cargo("rust")["workspace"]["package"]["version"]
    loader = pkg("")
    same(loader["name"], "@responsibleai/agent-hooks", "npm loader")
    ts = loader["version"]
    project = tomllib.loads(read("sdk/python/pyproject.toml"))["project"]
    same(project["name"], "agent-hooks-sdk", "PyPI distribution")
    raw = project["version"]
    m = re.fullmatch(CORE + rf"(?:(a|b|rc){NUM})?", raw)
    if not m:
        raise ValueError(f"noncanonical Python version: {raw!r}")
    py = ".".join(m.groups()[:3])
    if m[4]:
        py += "-" + {"a": "alpha", "b": "beta", "rc": "rc"}[m[4]] + "." + m[5]
    props = ET.fromstring(read("sdk/csharp/Directory.Build.props"))
    versions = {
        "rust": rust,
        "typescript": ts,
        "python": py,
        "csharp": props.findtext(".//Version"),
    }
    if "sdk/go/VERSION" in files:
        versions["go"] = read("sdk/go/VERSION")
        major = ordered(versions["go"])[0]
        same(
            read("sdk/go/go.mod").splitlines()[0],
            "module github.com/responsibleai/agent-hooks/sdk/go"
            + (f"/v{major}" if major >= 2 else ""),
            "sdk/go/go.mod",
        )
    for version in versions.values():
        ordered(version)
    for lang, name, version in (
        ("python", "agent-hooks-python", py),
        ("typescript", "agent-hooks-node", ts),
        ("rust", "agent-hooks-ffi", rust),
    ):
        if lang != "rust":
            same(cargo(lang)["package"]["version"], version, lang + "/Cargo.toml")
        lockfile = f"sdk/{lang}/Cargo.lock"
        local = {
            p["name"]: p["version"]
            for p in tomllib.loads(read(lockfile))["package"]
            if "source" not in p
        }
        same(local[name], version, lockfile + ":" + name)
        same(local["agent-hooks-sdk"], rust, lockfile + ":agent-hooks-sdk")
    for platform in PLATFORMS:
        manifest = pkg(f"npm/{platform}/")
        same(manifest["version"], ts, "npm/" + platform)
        same(manifest["name"], loader["name"] + "-" + platform, "npm/" + platform)
    bundles = {}
    for tree in ("spec", "conformance"):
        bundles[tree] = {
            p.split("/")[1]
            for p in files
            if p.startswith(tree + "/") and re.fullmatch(SPEC, p.split("/")[1])
        }
    same(bundles["conformance"], bundles["spec"], "numbered conformance suites")
    for v in bundles["spec"]:
        for path in (
            f"spec/{v}/AGENT-HOOKS-{v}.md",
            f"conformance/{v}/vectors.schema.json",
        ):
            if path not in files:
                raise ValueError(f"missing {path}")
        if not any(
            p.startswith(f"conformance/{v}/vectors/AH-CTK-") and p.endswith(".json")
            for p in files
        ):
            raise ValueError(f"empty conformance/{v}/vectors")
    return versions, bundles["spec"]


def select(before, after):
    old, old_specs = before
    new, specs = after
    if "go" not in new:
        raise ValueError("missing sdk/go/VERSION")
    selected = {}
    for track in old:
        if old[track] != new[track]:
            if ordered(new[track]) <= ordered(old[track]):
                raise ValueError(f"{track} must increase: {old[track]} -> {new[track]}")
            selected[track] = (
                f"sdk/go/v{new[track]}" if track == "go" else f"v-{track}-{new[track]}"
            )
    additions = specs - old_specs
    if old_specs - specs or len(additions) > 1:
        raise ValueError("do not remove a numbered suite or cut two in one PR")
    if additions:
        v = next(iter(additions))
        if any(
            tuple(map(int, v.split("."))) <= tuple(map(int, prior.split(".")))
            for prior in old_specs
        ):
            raise ValueError(f"spec/{v} must increase")
        selected["spec"] = "spec/" + v
    if "go" not in old and selected:
        raise ValueError("install the planner separately from any release")
    return selected


def plan(base, head):
    return select(snapshot(base), snapshot(head))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("head")
    parser.add_argument("--preview", action="store_true")
    args = parser.parse_args()
    sha = git("rev-parse", "--verify", args.head + "^{commit}")
    selected = plan(args.base, sha)
    print(json.dumps(selected, sort_keys=True))
    for tag in selected.values():
        target = "<reviewed-merge-sha>" if args.preview else sha
        print(
            f"gh workflow run release-tracks.yml --ref main -f commit={target} -f tag={tag} -f publish=false"
        )
        print(f"git tag -s {tag} {target} -m 'Agent Hooks {tag}'")
        print(f"git push origin refs/tags/{tag}")
        print(
            f"gh workflow run release-tracks.yml --ref main -f commit={target} -f tag={tag} -f publish=true"
        )


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError) as error:
        sys.exit(str(error))
