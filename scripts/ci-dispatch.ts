// Copyright (c) Microsoft. All rights reserved.

import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";

const checks = {
  "schema-lint": false,
  python: false,
  typescript: false,
  rust: false,
  dotnet: false,
  go: false,
  "rust-xplat": false,
  "dotnet-xplat": false,
  "draft-tests": false,
  lint: false,
  "cargo-deny": false,
  "python-xplat": false,
  "typescript-xplat": false,
  "go-xplat": false,
  "spec-draft-generated-schema-check": false,
  "python-released-schema-mirror": false,
  "python-ctk-vector-mirror": false,
  "python-draft-schema-mirror": false,
  "change-class": false,
  codeql: false,
  site: false,
};
type Check = keyof typeof checks;

const advisory = new Set<Check>([
  "rust-xplat", "dotnet-xplat", "python-xplat", "typescript-xplat", "go-xplat",
  "draft-tests", "lint",
]);
const select = (...names: Check[]) => {
  for (const name of names) checks[name] = true;
};
const selectAll = () => select(...Object.keys(checks) as Check[]);
const event = process.env.GITHUB_EVENT_NAME;

if (event === "schedule") {
  select("codeql");
} else if (event === "pull_request") {
  // Compare both PR tips, not just the latest commit. Include both sides of
  // renames so moving a file out of a component still checks that component.
  const paths = execFileSync(
    "git", ["diff", "--name-only", "--no-renames", "-z", "HEAD^1...HEAD^2"],
    { encoding: "utf8" },
  ).split("\0").filter(Boolean);
  select("lint", "change-class");
  for (const path of paths) {
    if (path.startsWith("sdk/rust/") || path.startsWith("vendor/")) {
      select("rust", "rust-xplat", "python", "python-xplat", "typescript",
        "typescript-xplat", "go", "go-xplat", "draft-tests", "cargo-deny", "codeql");
    } else if (path.startsWith("sdk/python/")) {
      select("python", "python-xplat", "draft-tests", "cargo-deny", "codeql",
        "python-released-schema-mirror", "python-ctk-vector-mirror",
        "python-draft-schema-mirror");
    } else if (path.startsWith("sdk/typescript/")) {
      select("typescript", "typescript-xplat", "draft-tests", "cargo-deny", "codeql");
    } else if (path.startsWith("sdk/csharp/")) {
      select("dotnet", "dotnet-xplat", "draft-tests", "codeql");
    } else if (path.startsWith("sdk/go/")) {
      select("go", "go-xplat", "draft-tests", "codeql");
    } else if (path.startsWith("docs-site/")) {
      select("site", "codeql");
    } else if (path.startsWith("docs/") || /^[^/]+\.md$/.test(path)) {
      select("site");
    } else {
      // Shared contracts, vectors, emitters, dependencies, scripts and CI
      // configuration affect multiple consumers. Unknown paths fail safe.
      selectAll();
    }
  }
} else if (event === "push" || event === "workflow_dispatch") {
  selectAll();
} else {
  throw new Error(`Unsupported CI event: ${event}`);
}

if (event !== "pull_request") checks["change-class"] = false;
const required = (Object.keys(checks) as Check[])
  .filter((name) => checks[name] && !advisory.has(name));
const output = process.env.GITHUB_OUTPUT;
const summary = process.env.GITHUB_STEP_SUMMARY;
if (!output || !summary) throw new Error("Missing GitHub Actions output paths");
appendFileSync(output, Object.entries(checks)
  .map(([name, selected]) => `${name}=${selected}\n`).join("")
  + `required=${JSON.stringify(required)}\n`);
appendFileSync(summary, "## CI dispatch\n\n| Check | Selected | Blocking |\n"
  + "| --- | --- | --- |\n"
  + (Object.keys(checks) as Check[]).map((name) =>
    `| ${name} | ${checks[name]} | ${!advisory.has(name)} |\n`).join(""));
