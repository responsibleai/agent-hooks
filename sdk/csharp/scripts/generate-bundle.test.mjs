// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import { test } from "node:test";
import { generateBundle, resolveCliEntry, runNodeCli } from "./generate-bundle.mjs";

const REPO_ROOT = resolve(import.meta.dirname, "../../..");
const EMITTER_DIR = resolve(REPO_ROOT, "emitters/csharp");

function makeWorkspace(t, prefix) {
  const base = process.env.AGENT_HOOKS_TEST_TEMP_DIR || tmpdir();
  mkdirSync(base, { recursive: true });
  const dir = mkdtempSync(join(base, prefix));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("resolveCliEntry returns JS CLI entrypoints outside node_modules/.bin and runs via process.execPath with shell:false", () => {
  const entries = [
    ["tsc", resolveCliEntry(EMITTER_DIR, "typescript", "tsc")],
    ["babel", resolveCliEntry(EMITTER_DIR, "@babel/cli", "babel")],
    ["tsp", resolveCliEntry(REPO_ROOT, "@typespec/compiler", "tsp")],
  ];

  for (const [label, entry] of entries) {
    assert.ok(existsSync(entry), `${label} entrypoint must exist: ${entry}`);
    assert.ok(!entry.includes("node_modules/.bin") && !entry.includes("node_modules\\.bin"),
      `${label} must resolve package CLI entrypoint rather than .bin shim: ${entry}`);
    assert.ok(!/\.(cmd|bat|ps1)$/i.test(entry), `${label} must not resolve to a Windows shell shim: ${entry}`);

    const res = spawnSync(process.execPath, [entry, "--version"], {
      cwd: REPO_ROOT,
      shell: false,
      encoding: "utf8",
    });
    assert.equal(res.status, 0, `${label} --version via process.execPath failed: ${res.stderr}`);
    assert.ok(res.stdout.trim().length > 0, `${label} --version produced empty output`);
  }
});

test("runNodeCli always invokes process.execPath with shell:false and forwards argv verbatim", () => {
  const calls = [];
  const fakeSpawn = (command, args, options) => {
    calls.push({ command, args, options });
    return { status: 0 };
  };

  const cli = "C:\\Users\\Build Agent\\agent hooks (1)\\node_modules\\@typespec\\compiler\\cmd\\tsp.js";
  const args = [
    "compile",
    "C:\\Users\\Build Agent\\agent hooks (1)\\spec\\0.8",
    "--option",
    "@agent-hooks/emitter-csharp.emitter-output-dir=C:\\Users\\Build Agent\\agent hooks (1)\\out & test",
  ];
  const cwd = "C:\\Users\\Build Agent\\agent hooks (1)";

  runNodeCli(cli, args, cwd, fakeSpawn);

  assert.equal(calls.length, 1);
  assert.equal(calls[0].command, process.execPath);
  assert.deepEqual(calls[0].args, [cli, ...args]);
  assert.equal(calls[0].options.shell, false);
  assert.equal(calls[0].options.cwd, cwd);
  assert.equal(calls[0].options.stdio, "inherit");

  assert.throws(
    () => runNodeCli(cli, args, cwd, () => ({ status: 7 })),
    (err) => err instanceof Error && err.exitCode === 7,
  );
});

test("runNodeCli preserves spaces and Windows shell metacharacters across real child execution", (t) => {
  const root = makeWorkspace(t, "agent-hooks-cli-");
  const spacedDir = join(root, "checkout with spaces (1) & test");
  mkdirSync(spacedDir, { recursive: true });
  const cliScript = join(spacedDir, "echo-argv.mjs");
  const outFile = join(spacedDir, "argv result (1).json");
  writeFileSync(
    cliScript,
    "import { writeFileSync } from 'node:fs';\nwriteFileSync(process.argv[2], JSON.stringify(process.argv.slice(3)));\n",
    "utf8",
  );

  const expectedArgs = [
    "--option",
    `@agent-hooks/emitter-csharp.emitter-output-dir=${join(spacedDir, "obj", "Generated", ".stage-0.8-abc", "csharp")}`,
    "value with spaces & ampersand ^ caret %TEMP% (parens)",
  ];

  runNodeCli(cliScript, [outFile, ...expectedArgs], spacedDir);

  const observed = JSON.parse(readFileSync(outFile, "utf8"));
  assert.deepEqual(observed, expectedArgs);
});

test("generateBundle runs end-to-end inside a checkout path containing spaces and parentheses", (t) => {
  const root = makeWorkspace(t, "agent-hooks-e2e-");
  const spacedRepo = join(root, "agent hooks checkout (1)");
  mkdirSync(join(spacedRepo, "spec"), { recursive: true });
  mkdirSync(join(spacedRepo, "emitters/csharp"), { recursive: true });
  mkdirSync(join(spacedRepo, "sdk/csharp/scripts"), { recursive: true });

  // Prepare minimal isolated repo layout inside the spaced path, reusing installed node_modules read-only.
  cpSync(join(REPO_ROOT, "package.json"), join(spacedRepo, "package.json"));
  symlinkSync(join(REPO_ROOT, "node_modules"), join(spacedRepo, "node_modules"), "junction");

  for (const name of ["package.json", "tsconfig.json", "babel.config.json", "src"]) {
    cpSync(join(EMITTER_DIR, name), join(spacedRepo, "emitters/csharp", name), { recursive: true });
  }
  symlinkSync(join(EMITTER_DIR, "node_modules"), join(spacedRepo, "emitters/csharp/node_modules"), "junction");

  cpSync(join(REPO_ROOT, "sdk/csharp/scripts/generate-bundle.mjs"), join(spacedRepo, "sdk/csharp/scripts/generate-bundle.mjs"));

  // Stage a disposable 0.8 spec bundle inside the spaced checkout and compile its matching JSON schemas.
  const bundle = "0.8";
  const specDest = join(spacedRepo, "spec", bundle);
  cpSync(join(REPO_ROOT, "spec/draft/main.tsp"), join(specDest, "main.tsp"));
  cpSync(join(REPO_ROOT, "spec/draft/schema/src"), join(specDest, "schema/src"), { recursive: true });
  cpSync(join(REPO_ROOT, "spec/draft/tspconfig.yaml"), join(specDest, "tspconfig.yaml"));
  for (const entry of readdirSync(join(specDest, "schema/src"), { recursive: true, encoding: "utf8" })) {
    if (extname(entry) !== ".tsp") continue;
    const file = join(specDest, "schema/src", entry);
    const updated = readFileSync(file, "utf8")
      .replaceAll("https://responsibleai.github.io/agent-hooks/schema/draft/", `https://responsibleai.github.io/agent-hooks/schema/v${bundle}/`)
      .replaceAll("agent-hooks/draft", `agent-hooks/${bundle}`);
    writeFileSync(file, updated, "utf8");
  }
  const tspCli = resolveCliEntry(spacedRepo, "@typespec/compiler", "tsp");
  runNodeCli(
    tspCli,
    [
      "compile",
      specDest,
      "--emit",
      "@typespec/json-schema",
      "--option",
      `@typespec/json-schema.emitter-output-dir=${join(specDest, "schema/generated")}`,
      "--option",
      "@typespec/json-schema.file-type=json",
    ],
    spacedRepo,
  );

  // Execute generateBundle via the exported API (with spawn spy confirming shell:false) and via CLI subprocess.
  const observedOptions = [];
  const spySpawn = (command, args, options) => {
    observedOptions.push({ command, args, options });
    return spawnSync(command, args, options);
  };
  const targetDir = generateBundle(bundle, { repoRoot: spacedRepo, spawn: spySpawn });

  assert.equal(observedOptions.length, 3);
  for (const call of observedOptions) {
    assert.equal(call.command, process.execPath);
    assert.equal(call.options.shell, false);
    assert.ok(!/\.(cmd|bat|ps1)$/i.test(call.args[0]), `unexpected shell shim: ${call.args[0]}`);
  }
  assert.ok(targetDir.includes("agent hooks checkout (1)"));
  for (const file of ["Enums.g.cs", "Hooks.g.cs", "Models.g.cs", "Points.g.cs", "Responses.g.cs", "bundle-manifest.json"]) {
    assert.ok(existsSync(join(targetDir, file)), `missing generated output: ${file}`);
  }
  const models = readFileSync(join(targetDir, "Models.g.cs"), "utf8");
  assert.ok(models.includes('get { return "agent-hooks/0.8"; }'));
  const manifest = JSON.parse(readFileSync(join(targetDir, "bundle-manifest.json"), "utf8"));
  assert.equal(manifest.bundle, bundle);
  assert.equal(manifest.specVersion, "agent-hooks/0.8");
  assert.match(manifest.inputFingerprint, /^[0-9a-f]{64}$/);
  assert.match(manifest.outputFingerprint, /^[0-9a-f]{64}$/);

  // Also invoke the script directly as a CLI subprocess from the spaced checkout.
  const cliRes = spawnSync(
    process.execPath,
    [join(spacedRepo, "sdk/csharp/scripts/generate-bundle.mjs"), bundle],
    { cwd: join(spacedRepo, "sdk/csharp"), shell: false, encoding: "utf8" },
  );
  assert.equal(cliRes.status, 0, `CLI invocation failed: ${cliRes.stderr}`);
  assert.ok(cliRes.stdout.includes("Generated C# contracts for spec/0.8 ->"));
});
