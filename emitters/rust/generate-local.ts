// Copyright (c) Microsoft. All rights reserved.

import { execFileSync } from "node:child_process";
import { access, copyFile, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const revision = "ced7b241a45595284fbade70f1e969adee9e1fff";
const [checkout, flag, ...extra] = process.argv.slice(2);
if (!checkout || checkout.startsWith("--") || (flag !== undefined && flag !== "--check") || extra.length) {
  throw new Error("Usage: node emitters/rust/generate-local.ts <built Alloy checkout> [--check]");
}

const alloy = resolve(checkout);
const root = fileURLToPath(new URL("../../", import.meta.url));
const head = execFileSync("git", ["-C", alloy, "rev-parse", "HEAD"], {
  encoding: "utf8",
  timeout: 10_000,
}).trim();
if (head !== revision) {
  throw new Error(`Expected Alloy ${revision}, found ${head}`);
}

const packages = new Map([
  ["@alloy-js/core", join(alloy, "packages", "core")],
  ["@alloy-js/rust", join(alloy, "packages", "rust")],
  ["@typespec/compiler", join(root, "node_modules", "@typespec", "compiler")],
  ["@typespec/json-schema", join(root, "node_modules", "@typespec", "json-schema")],
  ["@types/node", join(alloy, "node_modules", "@types", "node")],
]);
for (const name of ["core", "rust"]) {
  await access(join(alloy, "packages", name, "dist", "src", "index.js"));
}
const staging = await mkdtemp(join(tmpdir(), "agent-hooks-rust-alloy-"));
try {
  // Use both Alloy packages from one build so they share the same context.
  for (const [name, source] of packages) {
    await access(join(source, "package.json"));
    const link = join(staging, "node_modules", ...name.split("/"));
    await mkdir(dirname(link), { recursive: true });
    await symlink(source, link, process.platform === "win32" ? "junction" : "dir");
  }
  for (const file of [
    "contract.ts", "generate-local.ts", "generate.ts", "inspect.ts", "render.tsx", "render.test.ts", "tsconfig.json",
  ]) {
    await copyFile(new URL(file, import.meta.url), join(staging, file));
  }
  await writeFile(join(staging, "package.json"), '{"type":"module"}\n', "utf8");

  function run(command: string, args: readonly string[]): void {
    execFileSync(command, args, {
      cwd: staging,
      stdio: "inherit",
      timeout: 60_000,
    });
  }
  run(process.execPath, [join(alloy, "packages", "cli", "cmd", "alloy.js"), "build", "--prod"]);
  const dist = join(staging, "dist");
  if (flag === "--check") {
    run(process.execPath, ["--test", join(dist, "render.test.js")]);
  }

  const { generateDraftContracts }: typeof import("./generate.js") =
    await import(pathToFileURL(join(dist, "generate.js")).href);
  const formatted = join(staging, "mod.rs");
  await writeFile(formatted, await generateDraftContracts(root), "utf8");
  run("rustfmt", ["--edition", "2021", formatted]);
  const generated = (await readFile(formatted, "utf8")).replaceAll("\r\n", "\n");
  const target = join(root, "sdk", "rust", "core", "src", "contracts", "draft", "mod.rs");
  if (flag === "--check") {
    const checkedIn = (await readFile(target, "utf8")).replaceAll("\r\n", "\n");
    if (generated !== checkedIn) {
      throw new Error(`Generated Rust contract is stale: ${target}. Run again without --check.`);
    }
    console.log("The Alloy-generated Rust draft contract is up to date.");
  } else {
    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, generated, "utf8");
    console.log(`Generated ${target}`);
  }
} finally {
  await rm(staging, { recursive: true, force: true });
}
