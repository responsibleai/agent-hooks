// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import { test } from "node:test";
import {
  generateCSharpContracts, readPinnedSpecVersion, resolveCliEntry, runNodeCli,
} from "./generate.mjs";

const REPO_ROOT = resolve(import.meta.dirname, "../../..");
const EMITTER_DIR = resolve(REPO_ROOT, "emitters/csharp");

function makeWorkspace(t, prefix) {
  const base = process.env.AGENT_HOOKS_TEST_TEMP_DIR || tmpdir();
  mkdirSync(base, { recursive: true });
  const dir = mkdtempSync(join(base, prefix));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("readPinnedSpecVersion reads the checked-in pin and rejects invalid values", (t) => {
  assert.match(
    readPinnedSpecVersion(join(REPO_ROOT, "sdk/csharp/Directory.Build.props")),
    /^(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/,
  );

  const dir = makeWorkspace(t, "agent-hooks-pin-");
  const props = join(dir, "Directory.Build.props");
  writeFileSync(props, "<Project><PropertyGroup><AgentHooksSpecVersion>draft</AgentHooksSpecVersion></PropertyGroup></Project>", "utf8");
  assert.equal(readPinnedSpecVersion(props), "draft");

  writeFileSync(props, "<Project><PropertyGroup><AgentHooksSpecVersion>0.8</AgentHooksSpecVersion></PropertyGroup></Project>", "utf8");
  assert.equal(readPinnedSpecVersion(props), "0.8");

  for (const invalid of ["../bad", "00.8", "v0.8", "0.8.0", ""]) {
    writeFileSync(props, `<Project><PropertyGroup><AgentHooksSpecVersion>${invalid}</AgentHooksSpecVersion></PropertyGroup></Project>`, "utf8");
    assert.throws(() => readPinnedSpecVersion(props));
  }

  // Commented-out tags must be ignored while duplicate or conditional tags are rejected.
  writeFileSync(
    props,
    "<Project><PropertyGroup><!-- <AgentHooksSpecVersion>0.8</AgentHooksSpecVersion> --><AgentHooksSpecVersion>draft</AgentHooksSpecVersion></PropertyGroup></Project>",
    "utf8",
  );
  assert.equal(readPinnedSpecVersion(props), "draft");

  writeFileSync(
    props,
    "<Project><PropertyGroup><AgentHooksSpecVersion>0.8</AgentHooksSpecVersion><AgentHooksSpecVersion>draft</AgentHooksSpecVersion></PropertyGroup></Project>",
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(props), /multiple <AgentHooksSpecVersion>/);

  writeFileSync(
    props,
    '<Project><PropertyGroup><AgentHooksSpecVersion Condition="true">0.8</AgentHooksSpecVersion></PropertyGroup></Project>',
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(props), /must not carry attributes/);

  writeFileSync(
    props,
    "<Project><PropertyGroup><!-- unterminated <AgentHooksSpecVersion>draft</AgentHooksSpecVersion></PropertyGroup></Project>",
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(props), /unterminated XML comment/);
});

test("resolveCliEntry returns JS CLI entrypoints outside node_modules/.bin and runs via process.execPath with shell:false", () => {
  const entries = [
    ["tspd", resolveCliEntry(EMITTER_DIR, "@typespec/tspd", "tspd")],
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

test("runNodeCli always invokes process.execPath with shell:false and preserves spaces/metacharacters", (t) => {
  const calls = [];
  const cli = "C:\\Users\\Build Agent\\agent hooks (1)\\node_modules\\@typespec\\compiler\\cmd\\tsp.js";
  const fakeArgs = [
    "compile",
    "C:\\Users\\Build Agent\\agent hooks (1)\\spec\\0.8",
    "--option",
    "@agent-hooks/emitter-csharp.emitter-output-dir=C:\\Users\\Build Agent\\agent hooks (1)\\Generated\\Draft",
  ];
  const cwd = "C:\\Users\\Build Agent\\agent hooks (1)";
  runNodeCli(cli, fakeArgs, cwd, (command, args, options) => {
    calls.push({ command, args, options });
    return { status: 0 };
  });
  assert.equal(calls.length, 1);
  assert.equal(calls[0].command, process.execPath);
  assert.deepEqual(calls[0].args, [cli, ...fakeArgs]);
  assert.equal(calls[0].options.shell, false);
  assert.equal(calls[0].options.cwd, cwd);

  const root = makeWorkspace(t, "agent-hooks-cli-");
  const spacedDir = join(root, "checkout with spaces (1) & test");
  mkdirSync(spacedDir, { recursive: true });
  const script = join(spacedDir, "echo-argv.mjs");
  const outFile = join(spacedDir, "argv result (1).json");
  writeFileSync(
    script,
    "import { writeFileSync } from 'node:fs';\nwriteFileSync(process.argv[2], JSON.stringify(process.argv.slice(3)));\n",
    "utf8",
  );
  const expectedArgs = [
    "--option",
    `@agent-hooks/emitter-csharp.emitter-output-dir=${join(spacedDir, "Generated", "Draft")}`,
    "value with spaces & ampersand ^ caret %TEMP% (parens)",
  ];
  runNodeCli(script, [outFile, ...expectedArgs], spacedDir);
  assert.deepEqual(JSON.parse(readFileSync(outFile, "utf8")), expectedArgs);
});

test("generateCSharpContracts regenerates tracked output for pinned edition in spaced checkout and refuses unowned files", (t) => {
  const root = makeWorkspace(t, "agent-hooks-e2e-");
  const spacedRepo = join(root, "agent hooks checkout (1)");
  mkdirSync(join(spacedRepo, "spec"), { recursive: true });
  mkdirSync(join(spacedRepo, "emitters/csharp"), { recursive: true });
  mkdirSync(join(spacedRepo, "sdk/csharp/scripts"), { recursive: true });
  mkdirSync(join(spacedRepo, "sdk/csharp/src/AgentHooks/Generated/Draft"), { recursive: true });

  cpSync(join(REPO_ROOT, "package.json"), join(spacedRepo, "package.json"));
  const repoNodeModules = join(REPO_ROOT, "node_modules");
  const spacedNodeModules = join(spacedRepo, "node_modules");
  mkdirSync(join(spacedNodeModules, "@agent-hooks"), { recursive: true });
  for (const entry of readdirSync(repoNodeModules)) {
    if (entry === "@agent-hooks") continue;
    const src = join(repoNodeModules, entry);
    if (!statSync(src).isDirectory()) continue;
    symlinkSync(realpathSync(src), join(spacedNodeModules, entry), "junction");
  }
  symlinkSync(
    join(spacedRepo, "emitters/csharp"),
    join(spacedNodeModules, "@agent-hooks/emitter-csharp"),
    "junction",
  );
  for (const name of ["package.json", "tsconfig.json", "babel.config.json", "tspconfig.yaml", "lib", "src"]) {
    cpSync(join(EMITTER_DIR, name), join(spacedRepo, "emitters/csharp", name), { recursive: true });
  }
  symlinkSync(join(EMITTER_DIR, "node_modules"), join(spacedRepo, "emitters/csharp/node_modules"), "junction");
  cpSync(join(REPO_ROOT, "sdk/csharp/scripts/generate.mjs"), join(spacedRepo, "sdk/csharp/scripts/generate.mjs"));
  cpSync(join(REPO_ROOT, "sdk/csharp/Directory.Build.props"), join(spacedRepo, "sdk/csharp/Directory.Build.props"));

  const propsPath = join(spacedRepo, "sdk/csharp/Directory.Build.props");
  writeFileSync(
    propsPath,
    readFileSync(propsPath, "utf8").replace("<AgentHooksSpecVersion>draft</AgentHooksSpecVersion>", "<AgentHooksSpecVersion>0.8</AgentHooksSpecVersion>"),
    "utf8",
  );

  const specDest = join(spacedRepo, "spec/0.8");
  cpSync(join(REPO_ROOT, "spec/draft/main.tsp"), join(specDest, "main.tsp"));
  cpSync(join(REPO_ROOT, "spec/draft/csharp-names.tsp"), join(specDest, "csharp-names.tsp"));
  cpSync(join(REPO_ROOT, "spec/draft/schema/src"), join(specDest, "schema/src"), { recursive: true });
  cpSync(join(REPO_ROOT, "spec/draft/tspconfig.yaml"), join(specDest, "tspconfig.yaml"));
  for (const entry of readdirSync(join(specDest, "schema/src"), { recursive: true, encoding: "utf8" })) {
    if (extname(entry) !== ".tsp") continue;
    const file = join(specDest, "schema/src", entry);
    const updated = readFileSync(file, "utf8")
      .replaceAll("https://responsibleai.github.io/agent-hooks/schema/draft/", "https://responsibleai.github.io/agent-hooks/schema/v0.8/")
      .replaceAll("agent-hooks/draft", "agent-hooks/0.8");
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

  // Guard check: an unowned file in the output directory must be preserved and refuse generation.
  const trackedDir = join(spacedRepo, "sdk/csharp/src/AgentHooks/Generated/Draft");
  const sentinel = join(trackedDir, "keep.txt");
  writeFileSync(sentinel, "keep-me\n", "utf8");
  assert.throws(() => generateCSharpContracts({ repoRoot: spacedRepo }));
  assert.equal(readFileSync(sentinel, "utf8"), "keep-me\n");
  rmSync(sentinel);

  // Guard check: direct emitter invocation targeting an arbitrary external directory must fail without deleting it.
  const externalDir = join(root, "arbitrary external dir");
  mkdirSync(externalDir, { recursive: true });
  const extSentinel = join(externalDir, "keep.txt");
  writeFileSync(extSentinel, "keep-ext\n", "utf8");
  const badDirect = spawnSync(
    process.execPath,
    [
      tspCli,
      "compile",
      specDest,
      "--emit",
      join(spacedRepo, "emitters/csharp"),
      "--option",
      `@agent-hooks/emitter-csharp.emitter-output-dir=${externalDir}`,
    ],
    { cwd: spacedRepo, shell: false, encoding: "utf8" },
  );
  assert.notEqual(badDirect.status, 0);
  assert.equal(readFileSync(extSentinel, "utf8"), "keep-ext\n");

  // Clean pinned generation via API (confirming process.execPath + shell:false) and via CLI subprocess.
  const observed = [];
  const { edition, outputDir } = generateCSharpContracts({
    repoRoot: spacedRepo,
    spawn: (command, args, options) => {
      observed.push({ command, args, options });
      return spawnSync(command, args, options);
    },
  });
  assert.equal(edition, "0.8");
  assert.equal(outputDir, trackedDir);
  assert.equal(observed.length, 5);
  for (const call of observed) {
    assert.equal(call.command, process.execPath);
    assert.equal(call.options.shell, false);
  }
  const generatedDefTs = readFileSync(join(spacedRepo, "emitters/csharp/generated-defs/AgentHooks.CSharp.ts"), "utf8");
  assert.ok(generatedDefTs.startsWith("// Copyright (c) Microsoft. All rights reserved.\n\n"));
  assert.ok(existsSync(join(spacedRepo, "emitters/csharp/generated-defs/AgentHooks.CSharp.js")));
  const models = readFileSync(join(trackedDir, "Models.g.cs"), "utf8");
  assert.ok(models.includes("// Generated from spec/0.8/schema/src/. Do not edit by hand."));
  assert.ok(models.includes("#pragma warning disable CS1591"));
  assert.ok(models.includes("namespace ResponsibleAI.AgentHooks;"));
  assert.ok(models.includes("public sealed class AgentInputRequest"));
  assert.ok(models.includes('get { return "agent-hooks/0.8"; }'));

  const cliRes = spawnSync(
    process.execPath,
    [join(spacedRepo, "sdk/csharp/scripts/generate.mjs")],
    { cwd: join(spacedRepo, "sdk/csharp"), shell: false, encoding: "utf8" },
  );
  assert.equal(cliRes.status, 0, `CLI invocation failed: ${cliRes.stderr}`);
  assert.ok(cliRes.stdout.includes("Generated C# contracts from spec/0.8 ->"));
});
