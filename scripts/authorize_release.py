# Copyright (c) Microsoft. All rights reserved.

"""Read-only dispatcher gate. Run from protected main, never from a supplied ref."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from release_tracks import git, plan, snapshot


def require(condition, message):
    if not condition:
        raise ValueError(message)


def signed_target(tag, sha, signers):
    require(signers.strip(), "no trusted SSH release signers")
    ref = "refs/tags/" + tag
    oid = git("rev-parse", "--verify", ref)
    require(git("cat-file", "-t", oid) == "tag", "an annotated tag is required")
    obj = git("cat-file", "-p", oid)
    header = obj.partition("\n\n")[0].splitlines()
    require(
        header[:3] == ["object " + sha, "type commit", "tag " + tag],
        "tag name, type or target mismatch",
    )
    require(
        "\n-----BEGIN SSH SIGNATURE-----\n" in obj,
        "expected a maintainer SSH signature",
    )
    with tempfile.TemporaryDirectory() as home:
        allowed = Path(home, "allowed_signers")
        allowed.write_text(signers + "\n")
        # verify-tag requires a matching principal, not just a valid SSH signature.
        subprocess.run(
            ["git", "-c", f"gpg.ssh.allowedSignersFile={allowed}", "verify-tag", oid],
            check=True,
        )


def api(endpoint):
    pages = json.loads(
        subprocess.check_output(["gh", "api", "--paginate", "--slurp", endpoint])
    )
    return [item for page in pages for item in page]


def approved(pr, reviews):
    last = {}
    for r in sorted(reviews, key=lambda x: x["id"]):
        if r["state"] in {"APPROVED", "DISMISSED", "CHANGES_REQUESTED"}:
            last[r["user"]["login"]] = r
    return any(
        r["state"] == "APPROVED"
        and r["commit_id"] == pr["head"]["sha"]
        and r["submitted_at"] <= pr["merged_at"]
        and r["user"]["type"] == "User"
        and name != pr["user"]["login"]
        and r["author_association"] in {"OWNER", "MEMBER", "COLLABORATOR"}
        for name, r in last.items()
    )


def authorize(sha, tag, publish):
    require(re.fullmatch(r"[a-f0-9]{40}", sha), "pass the full merged commit SHA")
    subprocess.run(
        ["git", "merge-base", "--is-ancestor", sha, "origin/main"], check=True
    )
    if publish:
        require(
            os.environ.get("ENABLED") == "true", "release completion is not enabled"
        )
        operators = os.environ.get("RELEASE_OPERATORS", "").split()
        require(
            os.environ.get("GITHUB_ACTOR") in operators
            and os.environ.get("GITHUB_TRIGGERING_ACTOR") in operators,
            "dispatch and rerun must both be by a configured human maintainer",
        )
    selected = plan(sha + "^1", sha)
    track = next(
        (name for name, candidate in selected.items() if candidate == tag), None
    )
    require(track, "tag not selected by this merge")
    if track == "go":
        require(
            os.environ.get("GO_PROTECTED") == "true",
            "before signing a Go tag, protect sdk/go/v* and confirm GO_RELEASE_TAGS_PROTECTED",
        )
    if track != "spec":
        current, _ = snapshot("origin/main")
        require(
            snapshot(sha)[0][track] == current[track],
            "a newer bump superseded this release",
        )
    repo = "responsibleai/agent-hooks"
    prs = [
        p
        for p in api(f"repos/{repo}/commits/{sha}/pulls")
        if p["merged_at"]
        and p["merge_commit_sha"] == sha
        and p["base"]["ref"] == "main"
        and p["base"]["repo"]["full_name"] == repo
    ]
    require(len(prs) == 1, "expected exactly one merged main PR at this commit")
    pr = prs[0]
    reviewed_tree = subprocess.check_output(
        [
            "gh",
            "api",
            f"repos/{repo}/git/commits/{pr['head']['sha']}",
            "--jq",
            ".tree.sha",
        ],
        text=True,
    ).strip()
    require(
        reviewed_tree == git("rev-parse", sha + "^{tree}"),
        "merged tree differs from the reviewed PR head; update main and obtain final approval",
    )
    require(
        approved(pr, api(f"repos/{repo}/pulls/{pr['number']}/reviews")),
        "no independent maintainer/collaborator approval of the final PR head before merge",
    )
    if publish:
        signed_target(tag, sha, os.environ.get("RELEASE_ALLOWED_SIGNERS", ""))
    return track, pr["merge_commit_sha"]


if __name__ == "__main__":
    try:
        track, commit = authorize(
            os.environ["RELEASE_SHA"],
            os.environ["RELEASE_TAG"],
            os.environ["PUBLISH"] == "true",
        )
        with open(os.environ["GITHUB_OUTPUT"], "a") as out:
            print(f"track={track}", f"commit={commit}", sep="\n", file=out)
    except (ValueError, KeyError) as error:
        sys.exit(str(error))
