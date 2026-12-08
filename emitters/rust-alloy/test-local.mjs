// Copyright (c) Microsoft. All rights reserved.

import { execFileSync, spawnSync } from "node:child_process";
import { access, copyFile, mkdir, mkdtemp, rm, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const revision = "ced7b241a45595284fbade70f1e969adee9e1fff";
if (process.argv.length !== 3) {
  throw new Error("Usage: node emitters/rust-alloy/test-local.mjs <built Alloy checkout>");
}

const alloy = resolve(process.argv[2]);
const head = execFileSync("git", ["-C", alloy, "rev-parse", "HEAD"], {
  encoding: "utf8",
  timeout: 10_000,
}).trim();
if (head !== revision) {
  throw new Error(`Expected Alloy ${revision}, found ${head}`);
}

const names = ["core", "rust"];
for (const name of names) {
  const entryPoint = join(alloy, "packages", name, "dist", "src", "index.js");
  await access(entryPoint);
}

// Link both packages from one build so the Rust components share Alloy Core's context.
const testDir = await mkdtemp(join(tmpdir(), "agent-hooks-rust-alloy-"));
try {
  const scope = join(testDir, "node_modules", "@alloy-js");
  await mkdir(scope, { recursive: true });
  for (const name of names) {
    await symlink(
      join(alloy, "packages", name),
      join(scope, name),
      process.platform === "win32" ? "junction" : "dir",
    );
  }
  for (const file of ["render.mts", "render.test.mjs"]) {
    await copyFile(new URL(file, import.meta.url), join(testDir, file));
  }
  const result = spawnSync(process.execPath, ["--test", "render.test.mjs"], {
    cwd: testDir,
    stdio: "inherit",
    timeout: 30_000,
  });
  if (result.error) throw result.error;
  if (result.status === null) throw new Error(`Rust Alloy tests stopped by ${result.signal}`);
  process.exitCode = result.status;
} finally {
  await rm(testDir, { recursive: true, force: true });
}
