// Copyright (c) Microsoft. All rights reserved.

import { execFileSync } from "node:child_process";
import { access, copyFile, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const revision = "ced7b241a45595284fbade70f1e969adee9e1fff";
const [checkout, flag, ...extra] = process.argv.slice(2);
if (!checkout || checkout.startsWith("--") || (flag !== undefined && flag !== "--check") || extra.length) {
  throw new Error("Usage: node emitters/rust-alloy/generate-local.mjs <built Alloy checkout> [--check]");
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
]);
for (const name of ["core", "rust"]) {
  await access(join(alloy, "packages", name, "dist", "src", "index.js"));
}
if (flag === "--check") {
  packages.set("@types/node", join(alloy, "node_modules", "@types", "node"));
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
  for (const file of ["codec.mts", "contract.mts", "generate.mts", "inspect.mts", "render.mts", "render.test.mjs"]) {
    await copyFile(new URL(file, import.meta.url), join(staging, file));
  }

  const run = (command, args) => execFileSync(command, args, {
    cwd: staging,
    stdio: "inherit",
    timeout: 60_000,
  });
  if (flag === "--check") {
    const tsc = join(alloy, "packages", "rust", "node_modules", "typescript", "bin", "tsc");
    run(process.execPath, [tsc, "--strict", "--noEmit", "--skipLibCheck", "--allowImportingTsExtensions",
      "--target", "ES2022", "--module", "NodeNext", "--types", "node", "generate.mts"]);
    run(process.execPath, ["--test", "render.test.mjs"]);
  }

  const { generateDraftContracts } = await import(pathToFileURL(join(staging, "generate.mts")).href);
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
