// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import {
  ensureOwnedOutputDir,
  generateRustContracts,
  parseCliArgs,
  readPinnedSpecVersion,
  resolveCliEntry,
  runNodeCli,
} from "./generate.mjs";

const REPO_ROOT = resolve(import.meta.dirname, "../../..");
const EMITTER_DIR = resolve(REPO_ROOT, "emitters/rust");

function makeWorkspace(t, prefix) {
  const base = process.env.AGENT_HOOKS_TEST_TEMP_DIR || tmpdir();
  mkdirSync(base, { recursive: true });
  const dir = realpathSync(mkdtempSync(join(base, prefix)));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("readPinnedSpecVersion reads the checked-in pin and rejects invalid values", (t) => {
  assert.equal(readPinnedSpecVersion(join(REPO_ROOT, "sdk/rust/Cargo.toml")), "0.8");

  const dir = makeWorkspace(t, "agent-hooks-rust-pin-");
  const cargo = join(dir, "Cargo.toml");

  writeFileSync(
    cargo,
    '[workspace]\nmembers = ["core"]\n\n[workspace.metadata.agent-hooks]\nspec_version = "draft"\n',
    "utf8",
  );
  assert.equal(readPinnedSpecVersion(cargo), "draft");

  writeFileSync(
    cargo,
    '[workspace.metadata.agent-hooks]\n# spec_version = "draft"\nspec_version = "0.8" # pinned\n',
    "utf8",
  );
  assert.equal(readPinnedSpecVersion(cargo), "0.8");

  writeFileSync(
    cargo,
    "[workspace.metadata.agent-hooks]\nspec_version = '1.12'\n",
    "utf8",
  );
  assert.equal(readPinnedSpecVersion(cargo), "1.12");

  for (const invalid of ["../bad", "00.8", "v0.8", "0.8.0", ""]) {
    writeFileSync(
      cargo,
      `[workspace.metadata.agent-hooks]\nspec_version = "${invalid}"\n`,
      "utf8",
    );
    assert.throws(() => readPinnedSpecVersion(cargo));
  }

  writeFileSync(cargo, "[workspace]\nmembers = []\n", "utf8");
  assert.throws(() => readPinnedSpecVersion(cargo), /missing \[workspace\.metadata\.agent-hooks\]/);

  writeFileSync(
    cargo,
    '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n',
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(cargo), /multiple \[workspace\.metadata\.agent-hooks\]/);

  writeFileSync(
    cargo,
    '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\nspec_version = "draft"\n',
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(cargo), /multiple spec_version/);

  writeFileSync(
    cargo,
    "[workspace.metadata.agent-hooks]\nspec_version = 0.8\n",
    "utf8",
  );
  assert.throws(() => readPinnedSpecVersion(cargo), /expected a quoted string/);
});

test("resolveCliEntry returns JS CLI entrypoints outside node_modules/.bin and runs via process.execPath with shell:false", () => {
  const entries = [
    ["tsc", resolveCliEntry(EMITTER_DIR, "typescript", "tsc")],
    ["babel", resolveCliEntry(EMITTER_DIR, "@babel/cli", "babel")],
    ["tsp", resolveCliEntry(REPO_ROOT, "@typespec/compiler", "tsp")],
  ];

  for (const [label, entry] of entries) {
    assert.ok(existsSync(entry), `${label} entrypoint must exist: ${entry}`);
    assert.ok(
      !entry.includes("node_modules/.bin") && !entry.includes("node_modules\\.bin"),
      `${label} must resolve package CLI entrypoint rather than .bin shim: ${entry}`,
    );
    assert.ok(!/\.(cmd|bat|ps1)$/i.test(entry), `${label} must not resolve to a shell shim: ${entry}`);

    const res = spawnSync(process.execPath, [entry, "--version"], {
      cwd: REPO_ROOT,
      shell: false,
      encoding: "utf8",
    });
    assert.equal(res.status, 0, `${label} --version failed: ${res.stderr}`);
    assert.ok(res.stdout.trim().length > 0, `${label} --version produced empty output`);
  }
});

test("runNodeCli always invokes process.execPath with shell:false and preserves spaces/metacharacters", (t) => {
  const calls = [];
  const cli = "/opt/build agent/node_modules/@typespec/compiler/cmd/tsp.js";
  const fakeArgs = [
    "compile",
    "/opt/build agent/spec/0.8/schema/src/main.tsp",
    "--option",
    "@agent-hooks/emitter-rust.emitter-output-dir=/opt/build agent/generated",
  ];
  runNodeCli(cli, fakeArgs, "/opt/build agent", (command, args, options) => {
    calls.push({ command, args, options });
    return { status: 0 };
  });
  assert.equal(calls.length, 1);
  assert.equal(calls[0].command, process.execPath);
  assert.deepEqual(calls[0].args, [cli, ...fakeArgs]);
  assert.equal(calls[0].options.shell, false);

  const root = makeWorkspace(t, "agent-hooks-rust-cli-");
  const spacedDir = join(root, "checkout with spaces (1) & test");
  mkdirSync(spacedDir, { recursive: true });
  const script = join(spacedDir, "echo-argv.mjs");
  const outFile = join(spacedDir, "argv result (1).json");
  writeFileSync(
    script,
    "import { writeFileSync } from 'node:fs';\nwriteFileSync(process.argv[2], JSON.stringify(process.argv.slice(3)));\n",
    "utf8",
  );
  const expectedArgs = ["--option", `@agent-hooks/emitter-rust.emitter-output-dir=${join(spacedDir, "generated")}`];
  runNodeCli(script, [outFile, ...expectedArgs], spacedDir);
  assert.deepEqual(JSON.parse(readFileSync(outFile, "utf8")), expectedArgs);
});

test("generateRustContracts regenerates 0.8 cleanly, guards unowned files, and preserves handwritten wire.rs", (t) => {
  const root = makeWorkspace(t, "agent-hooks-rust-08-");
  const spacedRepo = join(root, "agent hooks checkout (1)");
  mkdirSync(join(spacedRepo, "spec"), { recursive: true });
  mkdirSync(join(spacedRepo, "emitters/rust"), { recursive: true });
  mkdirSync(join(spacedRepo, "sdk/rust/scripts"), { recursive: true });
  mkdirSync(join(spacedRepo, "sdk/rust/core/src/v08/generated"), { recursive: true });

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
    join(spacedRepo, "emitters/rust"),
    join(spacedNodeModules, "@agent-hooks/emitter-rust"),
    "junction",
  );
  for (const name of ["package.json", "tsconfig.json", "babel.config.json", "src"]) {
    cpSync(join(EMITTER_DIR, name), join(spacedRepo, "emitters/rust", name), { recursive: true });
  }
  symlinkSync(join(EMITTER_DIR, "node_modules"), join(spacedRepo, "emitters/rust/node_modules"), "junction");
  cpSync(join(REPO_ROOT, "sdk/rust/scripts/generate.mjs"), join(spacedRepo, "sdk/rust/scripts/generate.mjs"));
  cpSync(join(REPO_ROOT, "sdk/rust/Cargo.toml"), join(spacedRepo, "sdk/rust/Cargo.toml"));

  // Copy handwritten sibling files that must NEVER be touched.
  const v08Dir = join(spacedRepo, "sdk/rust/core/src/v08");
  const handwrittenWire = "// Copyright (c) Microsoft. All rights reserved.\n// handwritten sentinel\n";
  writeFileSync(join(v08Dir, "wire.rs"), handwrittenWire, "utf8");
  const handwrittenMod = "// Copyright (c) Microsoft. All rights reserved.\nmod generated;\nmod wire;\n";
  writeFileSync(join(v08Dir, "mod.rs"), handwrittenMod, "utf8");

  const specDest = join(spacedRepo, "spec/0.8");
  cpSync(join(REPO_ROOT, "spec/0.8"), specDest, { recursive: true });
  const snapshotSpec = () =>
    readdirSync(specDest, { recursive: true })
      .filter((entry) => statSync(join(specDest, entry)).isFile())
      .map((entry) => [entry, readFileSync(join(specDest, entry), "base64")]);
  const frozenSpec = snapshotSpec();

  const generatedDir = join(v08Dir, "generated");

  // Unowned file must be preserved and generation refused.
  const unownedTxt = join(generatedDir, "keep.txt");
  writeFileSync(unownedTxt, "keep-me\n", "utf8");
  assert.throws(() => generateRustContracts({ repoRoot: spacedRepo }), /unowned entry/);
  assert.equal(readFileSync(unownedTxt, "utf8"), "keep-me\n");
  rmSync(unownedTxt);

  // Handwritten .rs file without @generated header must be refused.
  const unownedRs = join(generatedDir, "handwritten.rs");
  writeFileSync(unownedRs, "// Copyright (c) Microsoft. All rights reserved.\npub fn keep() {}\n", "utf8");
  assert.throws(() => ensureOwnedOutputDir(generatedDir), /non-generated file/);
  assert.throws(() => generateRustContracts({ repoRoot: spacedRepo }), /non-generated file/);
  assert.ok(existsSync(unownedRs));
  rmSync(unownedRs);

  // Stale owned generated file must be removed automatically.
  const staleOwned = join(generatedDir, "stale.rs");
  writeFileSync(
    staleOwned,
    "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.\n",
    "utf8",
  );

  const observed = [];
  const { edition, specVersion, outputDir } = generateRustContracts({
    repoRoot: spacedRepo,
    spawn: (command, args, options) => {
      observed.push({ command, args, options });
      return spawnSync(command, args, options);
    },
  });
  assert.equal(edition, "0.8");
  assert.equal(specVersion, "agent-hooks/0.8");
  assert.equal(outputDir, generatedDir);
  assert.equal(observed.length, 3);
  for (const call of observed) {
    assert.equal(call.command, process.execPath);
    assert.equal(call.options.shell, false);
  }
  assert.ok(!existsSync(staleOwned), "stale owned generated file must be cleaned");
  assert.equal(readFileSync(join(v08Dir, "wire.rs"), "utf8"), handwrittenWire);
  assert.equal(readFileSync(join(v08Dir, "mod.rs"), "utf8"), handwrittenMod);
  assert.ok(readFileSync(join(generatedDir, "mod.rs"), "utf8").includes('pub const SPEC_VERSION: &str = "agent-hooks/0.8";'));
  assert.deepEqual(snapshotSpec(), frozenSpec, "Rust generation must not modify the released spec bundle");
});

test("generateRustContracts enforces edition destination guards and canonical symlink containment", (t) => {
  const root = makeWorkspace(t, "agent-hooks-rust-guards-");
  const fakeRepo = join(root, "repo");
  const v08GenDir = join(fakeRepo, "sdk/rust/core/src/v08/generated");
  const v09GenDir = join(fakeRepo, "sdk/rust/core/src/v09/generated");
  mkdirSync(v08GenDir, { recursive: true });
  mkdirSync(v09GenDir, { recursive: true });
  mkdirSync(join(fakeRepo, "spec/0.8/schema/src"), { recursive: true });
  mkdirSync(join(fakeRepo, "spec/draft/schema/src"), { recursive: true });
  mkdirSync(join(fakeRepo, "spec/0.9/schema/src"), { recursive: true });
  writeFileSync(join(fakeRepo, "spec/0.8/schema/src/main.tsp"), "", "utf8");
  writeFileSync(join(fakeRepo, "spec/draft/schema/src/main.tsp"), "", "utf8");
  writeFileSync(join(fakeRepo, "spec/0.9/schema/src/main.tsp"), "", "utf8");
  writeFileSync(
    join(fakeRepo, "sdk/rust/Cargo.toml"),
    '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n',
    "utf8",
  );
  const v08Sentinel =
    "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.\n// sentinel\n";
  const v08Mod = join(v08GenDir, "mod.rs");
  writeFileSync(v08Mod, v08Sentinel, "utf8");

  const neverSpawn = () => {
    throw new Error("spawn must not be invoked when destination guard rejects");
  };

  // 1. Generating draft without an explicit non-release destination must fail loudly.
  assert.throws(
    () => generateRustContracts({ repoRoot: fakeRepo, edition: "draft", spawn: neverSpawn }),
    /explicit non-release destination/,
  );

  // 2. Even if Cargo.toml pins "draft", default generation must refuse without explicit outputDir.
  writeFileSync(
    join(fakeRepo, "sdk/rust/Cargo.toml"),
    '[workspace.metadata.agent-hooks]\nspec_version = "draft"\n',
    "utf8",
  );
  assert.throws(
    () => generateRustContracts({ repoRoot: fakeRepo, spawn: neverSpawn }),
    /explicit non-release destination/,
  );
  writeFileSync(
    join(fakeRepo, "sdk/rust/Cargo.toml"),
    '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n',
    "utf8",
  );

  // 3. Generating draft targeting v08/generated (directly or via relative path) must be rejected.
  assert.throws(
    () =>
      generateRustContracts({
        repoRoot: fakeRepo,
        edition: "draft",
        outputDir: v08GenDir,
        spawn: neverSpawn,
      }),
    /overwrite spec\/0\.8 generated file .* with spec\/draft|refusing to write spec\/draft into release module/,
  );
  // Even an empty release module dir must reject draft!
  assert.throws(
    () =>
      generateRustContracts({
        repoRoot: fakeRepo,
        edition: "draft",
        outputDir: v09GenDir,
        spawn: neverSpawn,
      }),
    /refusing to write spec\/draft into release module 'v09'/,
  );
  assert.equal(readFileSync(v08Mod, "utf8"), v08Sentinel);

  // 4. Release edition mismatch: spec/0.8 targeting v09/generated must fail loudly.
  assert.throws(
    () =>
      generateRustContracts({
        repoRoot: fakeRepo,
        edition: "0.8",
        outputDir: v09GenDir,
        spawn: neverSpawn,
      }),
    /refusing to write spec\/0\.8 into mismatched release module 'v09'/,
  );

  // 5. Pinned edition with missing release module dir fails loudly instead of overwriting v08/generated.
  rmSync(join(fakeRepo, "sdk/rust/core/src/v09"), { recursive: true, force: true });
  writeFileSync(
    join(fakeRepo, "sdk/rust/Cargo.toml"),
    '[workspace.metadata.agent-hooks]\nspec_version = "0.9"\n',
    "utf8",
  );
  assert.throws(
    () => generateRustContracts({ repoRoot: fakeRepo, spawn: neverSpawn }),
    /missing Rust release module directory/,
  );
  assert.equal(readFileSync(v08Mod, "utf8"), v08Sentinel);
  writeFileSync(
    join(fakeRepo, "sdk/rust/Cargo.toml"),
    '[workspace.metadata.agent-hooks]\nspec_version = "0.8"\n',
    "utf8",
  );

  // 6. Symlinked output directory AND symlinked ancestor directory must both be rejected before touching files.
  const victimDir = join(root, "victim", "generated");
  mkdirSync(victimDir, { recursive: true });
  const victimMod = join(victimDir, "mod.rs");
  writeFileSync(victimMod, v08Sentinel, "utf8");

  const symlinkDir = join(root, "symlink-out");
  symlinkSync(victimDir, symlinkDir, "junction");
  assert.throws(
    () => ensureOwnedOutputDir(symlinkDir, { expectedEdition: "0.8" }),
    /symlinked path/,
  );

  const symlinkAncestor = join(root, "symlink-ancestor");
  symlinkSync(join(root, "victim"), symlinkAncestor, "junction");
  assert.throws(
    () =>
      generateRustContracts({
        repoRoot: fakeRepo,
        edition: "0.8",
        outputDir: join(symlinkAncestor, "generated"),
        spawn: neverSpawn,
      }),
    /symlinked path/,
  );
  assert.equal(readFileSync(victimMod, "utf8"), v08Sentinel);

  // 7. CLI argument parser handles --edition / --out and rejects unknown args.
  assert.deepEqual(parseCliArgs(["--edition", "draft", "--out", "./draft-out"]), {
    edition: "draft",
    outputDir: "./draft-out",
  });
  assert.deepEqual(parseCliArgs(["--edition=0.8", "--out=./v08-out"]), {
    edition: "0.8",
    outputDir: "./v08-out",
  });
  assert.throws(() => parseCliArgs(["--bogus"]), /unknown argument/);
  const cliRes = spawnSync(
    process.execPath,
    [join(REPO_ROOT, "sdk/rust/scripts/generate.mjs"), "--edition", "draft"],
    { cwd: REPO_ROOT, shell: false, encoding: "utf8" },
  );
  assert.notEqual(cliRes.status, 0);
  assert.match(cliRes.stderr, /explicit non-release destination/);

  // 8. Direct `tsp compile` invocation bypassing generate.mjs must ALSO be blocked by $onEmit.
  const tspCli = resolveCliEntry(REPO_ROOT, "@typespec/compiler", "tsp");
  const directV08Empty = join(root, "direct-guard/sdk/rust/core/src/v08/generated");
  const directV09Empty = join(root, "direct-guard/sdk/rust/core/src/v09/generated");
  const directV08Pop = join(root, "direct-pop/v08/generated");
  mkdirSync(directV08Empty, { recursive: true });
  mkdirSync(directV09Empty, { recursive: true });
  mkdirSync(directV08Pop, { recursive: true });
  const directSentinelPath = join(directV08Pop, "mod.rs");
  writeFileSync(directSentinelPath, v08Sentinel, "utf8");

  const directDraftEmpty = spawnSync(
    process.execPath,
    [
      tspCli,
      "compile",
      join(REPO_ROOT, "spec/draft/schema/src/main.tsp"),
      "--import",
      "@typespec/json-schema",
      "--emit",
      EMITTER_DIR,
      "--option",
      `@agent-hooks/emitter-rust.emitter-output-dir=${directV08Empty}`,
    ],
    { cwd: REPO_ROOT, shell: false, encoding: "utf8" },
  );
  assert.notEqual(directDraftEmpty.status, 0);
  assert.match(
    `${directDraftEmpty.stdout}\n${directDraftEmpty.stderr}`,
    /Refusing to emit spec\/draft into release module 'v08'/,
  );
  assert.ok(!existsSync(join(directV08Empty, "mod.rs")));

  const directDraftPop = spawnSync(
    process.execPath,
    [
      tspCli,
      "compile",
      join(REPO_ROOT, "spec/draft/schema/src/main.tsp"),
      "--import",
      "@typespec/json-schema",
      "--emit",
      EMITTER_DIR,
      "--option",
      `@agent-hooks/emitter-rust.emitter-output-dir=${directV08Pop}`,
    ],
    { cwd: REPO_ROOT, shell: false, encoding: "utf8" },
  );
  assert.notEqual(directDraftPop.status, 0);
  assert.equal(readFileSync(directSentinelPath, "utf8"), v08Sentinel);

  const direct08Mismatch = spawnSync(
    process.execPath,
    [
      tspCli,
      "compile",
      join(REPO_ROOT, "spec/0.8/schema/src/main.tsp"),
      "--import",
      "@typespec/json-schema",
      "--emit",
      EMITTER_DIR,
      "--option",
      `@agent-hooks/emitter-rust.emitter-output-dir=${directV09Empty}`,
    ],
    { cwd: REPO_ROOT, shell: false, encoding: "utf8" },
  );
  assert.notEqual(direct08Mismatch.status, 0);
  assert.match(
    `${direct08Mismatch.stdout}\n${direct08Mismatch.stderr}`,
    /Refusing to emit spec\/0\.8 into mismatched release module 'v09'/,
  );
  assert.ok(!existsSync(join(directV09Empty, "mod.rs")));
});

test("spec/draft generation produces valid contracts and passes cargo compile + exhaustive lossless codec & negative regression suite", (t) => {
  const root = makeWorkspace(t, "agent-hooks-rust-draft-");
  const crateDir = join(root, "draft-smoke");
  const srcDir = join(crateDir, "src");
  const genDir = join(srcDir, "generated");
  const testsDir = join(crateDir, "tests");
  mkdirSync(genDir, { recursive: true });
  mkdirSync(testsDir, { recursive: true });

  const { edition, specVersion } = generateRustContracts({
    repoRoot: REPO_ROOT,
    edition: "draft",
    outputDir: genDir,
  });
  assert.equal(edition, "draft");
  assert.equal(specVersion, "agent-hooks/draft");
  assert.ok(
    readFileSync(join(genDir, "mod.rs"), "utf8").includes('pub const SPEC_VERSION: &str = "agent-hooks/draft";'),
  );

  if (process.env.AGENT_HOOKS_SKIP_DRAFT_CARGO === "1") {
    return;
  }

  cpSync(join(REPO_ROOT, "sdk/rust/core/src/v08/wire.rs"), join(srcDir, "wire.rs"));
  writeFileSync(
    join(srcDir, "lib.rs"),
    [
      "// Copyright (c) Microsoft. All rights reserved.",
      "",
      "mod generated;",
      "mod wire;",
      "",
      "pub use generated::*;",
      "pub use wire::{",
      "    check_raw_safe_integers, is_valid_rfc3339_datetime, parse_strict_safe_int, Json,",
      "    PayloadTimestamp, WireError, MAX_JSON_DEPTH, MAX_SAFE_INTEGER,",
      "};",
      "",
    ].join("\n"),
    "utf8",
  );
  writeFileSync(
    join(crateDir, "Cargo.toml"),
    [
      "[workspace]",
      "",
      "[package]",
      'name = "agent-hooks-draft-smoke"',
      'version = "0.0.0"',
      'edition = "2021"',
      "",
      "[dependencies]",
      'serde = { version = "1", features = ["derive"] }',
      'serde_json = { version = "1", features = ["raw_value"] }',
      'async-trait = "0.1"',
      "",
    ].join("\n"),
    "utf8",
  );

  const draftExamplesDir = join(REPO_ROOT, "spec/draft/schema/examples");
  writeFileSync(
    join(testsDir, "smoke.rs"),
    [
      "// Copyright (c) Microsoft. All rights reserved.",
      "",
      "use agent_hooks_draft_smoke::*;",
      "use serde::de::DeserializeOwned;",
      "use serde::Serialize;",
      "use serde_json::{from_str, to_string, Value};",
      "use std::collections::BTreeMap;",
      "use std::fs;",
      "use std::io;",
      "use std::path::Path;",
      "use std::sync::Arc;",
      "",
      "fn canonical_decimal(token: &str) -> Option<(bool, String, Result<i128, String>)> {",
      "    let (negative, rest) = match token.strip_prefix('-') {",
      "        Some(r) => (true, r),",
      "        None => (false, token),",
      "    };",
      "    let (mantissa, exp_str) = match rest.find(['e', 'E']) {",
      "        Some(idx) => (&rest[..idx], Some(&rest[idx + 1..])),",
      "        None => (rest, None),",
      "    };",
      "    let (int_part, frac_part) = match mantissa.find('.') {",
      "        Some(idx) => (&mantissa[..idx], &mantissa[idx + 1..]),",
      '        None => (mantissa, ""),',
      "    };",
      "    let mut digits = String::with_capacity(int_part.len() + frac_part.len());",
      "    digits.push_str(int_part);",
      "    digits.push_str(frac_part);",
      "    let trimmed_start = digits.trim_start_matches('0');",
      "    if trimmed_start.is_empty() {",
      "        return None;",
      "    }",
      "    let trimmed = trimmed_start.trim_end_matches('0');",
      "    let trailing_zeros = (trimmed_start.len() - trimmed.len()) as i128;",
      "    let delta = trailing_zeros - (frac_part.len() as i128);",
      "    let scale = match exp_str {",
      "        None => Ok(delta),",
      "        Some(raw_exp) => raw_exp",
      "            .parse::<i128>()",
      "            .ok()",
      "            .and_then(|exp| exp.checked_add(delta))",
      '            .ok_or_else(|| format!("{raw_exp}:{delta}")),',
      "    };",
      "    Some((negative, trimmed.to_owned(), scale))",
      "}",
      "",
      "#[derive(Debug)]",
      "enum RawJson {",
      "    Null,",
      "    Bool(bool),",
      "    Number(String),",
      "    String(String),",
      "    Array(Vec<RawJson>),",
      "    Object(BTreeMap<String, RawJson>),",
      "}",
      "",
      "impl RawJson {",
      "    fn parse_str(text: &str) -> Self {",
      '        let raw: Box<serde_json::value::RawValue> = from_str(text).expect("valid JSON");',
      "        Self::parse_raw(&raw)",
      "    }",
      "",
      "    fn parse_raw(raw: &serde_json::value::RawValue) -> Self {",
      "        let text = raw.get().trim();",
      "        match text.as_bytes().first() {",
      "            Some(b'n') => Self::Null,",
      "            Some(b't') => Self::Bool(true),",
      "            Some(b'f') => Self::Bool(false),",
      '            Some(b\'"\') => Self::String(from_str(text).expect("valid JSON string")),',
      "            Some(b'[') => {",
      '                let items: Vec<Box<serde_json::value::RawValue>> = from_str(text).expect("valid JSON array");',
      "                Self::Array(items.iter().map(|item| Self::parse_raw(item)).collect())",
      "            }",
      "            Some(b'{') => {",
      '                let map: BTreeMap<String, Box<serde_json::value::RawValue>> = from_str(text).expect("valid JSON object");',
      "                Self::Object(map.into_iter().map(|(k, v)| (k, Self::parse_raw(&v))).collect())",
      "            }",
      "            Some(b'-' | b'0'..=b'9') => Self::Number(text.to_owned()),",
      '            _ => panic!("unexpected JSON token: {text}"),',
      "        }",
      "    }",
      "",
      "    fn semantically_eq(&self, other: &Self) -> bool {",
      "        match (self, other) {",
      "            (Self::Null, Self::Null) => true,",
      "            (Self::Bool(a), Self::Bool(b)) => a == b,",
      "            (Self::Number(a), Self::Number(b)) => canonical_decimal(a) == canonical_decimal(b),",
      "            (Self::String(a), Self::String(b)) => a == b,",
      "            (Self::Array(a), Self::Array(b)) => {",
      "                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.semantically_eq(y))",
      "            }",
      "            (Self::Object(a), Self::Object(b)) => {",
      "                a.len() == b.len()",
      "                    && a.iter().all(|(k, v)| b.get(k).is_some_and(|bv| v.semantically_eq(bv)))",
      "            }",
      "            _ => false,",
      "        }",
      "    }",
      "}",
      "",
      "fn json_semantically_eq(left: &str, right: &str) -> bool {",
      "    RawJson::parse_str(left).semantically_eq(&RawJson::parse_str(right))",
      "}",
      "",
      "fn round_trip_raw<T: DeserializeOwned + Serialize>(json: &str) -> String {",
      '    let value: T = from_str(json).expect("draft example must decode");',
      '    to_string(&value).expect("draft example must encode")',
      "}",
      "",
      "fn round_trip_value<T: DeserializeOwned + Serialize>(json: &str) -> Value {",
      "    let encoded = round_trip_raw::<T>(json);",
      '    from_str(&encoded).expect("re-encoded draft example must be valid JSON")',
      "}",
      "",
      "fn assert_lossless_round_trip<T: DeserializeOwned + Serialize + ValidateWire>(json: &str, label: &str) {",
      '    T::validate_wire(json).unwrap_or_else(|e| panic!("{label} failed validate_wire: {e:?}"));',
      '    let value: T = from_str(json).unwrap_or_else(|e| panic!("{label} failed decode: {e}"));',
      '    let encoded = to_string(&value).unwrap_or_else(|e| panic!("{label} failed encode: {e}"));',
      '    T::validate_wire(&encoded).unwrap_or_else(|e| panic!("{label} re-encoded failed validate_wire: {e:?}"));',
      "    assert!(",
      "        json_semantically_eq(&encoded, json),",
      '        "lossless round-trip mismatch for {label}: {encoded} vs {json}"',
      "    );",
      "}",
      "",
      "fn reject<T: DeserializeOwned>(json: &str) {",
      "    assert!(from_str::<T>(json).is_err(), \"unexpectedly accepted {json}\");",
      "}",
      "",
      "fn nested_json_array(depth: usize) -> String {",
      "    format!(\"{}null{}\", \"[\".repeat(depth), \"]\".repeat(depth))",
      "}",
      "",
      "#[test]",
      "fn draft_spec_version_roots_hooks_and_exhaustive_examples_round_trip() {",
      '    assert_eq!(SPEC_VERSION, "agent-hooks/draft");',
      '    assert_eq!(PreToolCallRequest::SPEC_VERSION, "agent-hooks/draft");',
      "    assert_eq!(SCHEMA_ROOTS.len(), 25);",
      "    assert_eq!(SchemaRoot::ALL.len(), 25);",
      "    assert_eq!(InterceptionPoint::ALL.len(), 8);",
      "    assert_eq!(InterceptionPointMetadata::ALL.len(), 8);",
      "",
      "    // Verify all 9 hook traits (Interceptor + ApprovalResolver) and Arc/Box forwarding.",
      "    struct Dummy;",
      "    macro_rules! impl_hook {",
      "        ($trait:ident, $method:ident, $req:ty, $resp:ty) => {",
      "            #[async_trait::async_trait]",
      "            impl $trait for Dummy {",
      "                type Error = io::Error;",
      "                async fn $method(&self, _: $req) -> Result<$resp, Self::Error> {",
      "                    Ok(<$resp>::allow())",
      "                }",
      "            }",
      "        };",
      "    }",
      "    impl_hook!(AgentStartupHook, agent_startup, AgentStartupRequest, AgentStartupHookResponse);",
      "    impl_hook!(InputHook, input, InputRequest, InputHookResponse);",
      "    impl_hook!(PreModelCallHook, pre_model_call, PreModelCallRequest, PreModelHookResponse);",
      "    impl_hook!(PostModelCallHook, post_model_call, PostModelCallRequest, PostModelHookResponse);",
      "    impl_hook!(PreToolCallHook, pre_tool_call, PreToolCallRequest, PreToolHookResponse);",
      "    impl_hook!(PostToolCallHook, post_tool_call, PostToolCallRequest, PostToolHookResponse);",
      "    impl_hook!(OutputHook, output, OutputRequest, OutputHookResponse);",
      "    impl_hook!(AgentShutdownHook, agent_shutdown, AgentShutdownRequest, AgentShutdownHookResponse);",
      "    #[async_trait::async_trait]",
      "    impl ApprovalResolver for Dummy {",
      "        type Error = io::Error;",
      "        async fn resolve(&self, req: ApprovalRequest) -> Result<ApprovalResolution, Self::Error> {",
      "            Ok(req.approve())",
      "        }",
      "    }",
      "    fn assert_all_hooks<T: Interceptor + ApprovalResolver>(_: &T) {}",
      "    assert_all_hooks(&Dummy);",
      "    assert_all_hooks(&Arc::new(Dummy));",
      "    assert_all_hooks(&Box::new(Dummy));",
      "",
      '    assert!(!json_semantically_eq("9007199254740992", "9007199254740993"));',
      '    assert!(!json_semantically_eq("18446744073709551616", "18446744073709551617"));',
      '    assert!(!json_semantically_eq("1.0000000000000000001", "1.0"));',
      '    assert!(json_semantically_eq("1000", "1e3"));',
      '    assert!(json_semantically_eq("1.25", "1.2500"));',
      '    assert!(json_semantically_eq("-0.0", "0"));',
      "",
      `    let examples_root = Path::new(${JSON.stringify(draftExamplesDir)});`,
      "    let mut checked = 0usize;",
      "    for entry in fs::read_dir(examples_root).unwrap() {",
      "        let dir = entry.unwrap().path();",
      "        if !dir.is_dir() { continue; }",
      "        let root_name = dir.file_name().unwrap().to_str().unwrap();",
      "        for file in fs::read_dir(&dir).unwrap() {",
      "            let path = file.unwrap().path();",
      '            if path.extension().and_then(|e| e.to_str()) != Some("json") { continue; }',
      "            let raw = fs::read_to_string(&path).unwrap();",
      "            let label = path.display().to_string();",
      '            if root_name == "Verdict" {',
      "                let stem = path.file_stem().unwrap().to_str().unwrap();",
      "                let wrapped = format!(r#\"{{\"verdict\":{raw}}}\"#);",
      "                let actual = match stem {",
      '                    s if s.starts_with("allow") => {',
      "                        assert_lossless_round_trip::<PreToolHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<AllowVerdict>(&raw)",
      "                    }",
      '                    s if s.starts_with("deny") => {',
      "                        assert_lossless_round_trip::<PreToolHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<DenyVerdict>(&raw)",
      "                    }",
      '                    "transform-input" => {',
      "                        assert_lossless_round_trip::<InputHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<InputTransformVerdict>(&raw)",
      "                    }",
      '                    "transform-messages" => {',
      "                        assert_lossless_round_trip::<PreModelHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<PreModelTransformVerdict>(&raw)",
      "                    }",
      '                    "transform-response" => {',
      "                        assert_lossless_round_trip::<PostModelHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<PostModelTransformVerdict>(&raw)",
      "                    }",
      '                    "transform-tool-args" => {',
      "                        assert_lossless_round_trip::<PreToolHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<PreToolTransformVerdict>(&raw)",
      "                    }",
      '                    "transform-tool-result" => {',
      "                        assert_lossless_round_trip::<PostToolHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<PostToolTransformVerdict>(&raw)",
      "                    }",
      '                    "transform-output" => {',
      "                        assert_lossless_round_trip::<OutputHookResponse>(&wrapped, &label);",
      "                        round_trip_raw::<OutputTransformVerdict>(&raw)",
      "                    }",
      '                    other => panic!("unhandled Verdict fixture {other}"),',
      "                };",
      "                assert!(",
      "                    json_semantically_eq(&actual, &raw),",
      '                    "Verdict round-trip mismatch for {label}: {actual} vs {raw}"',
      "                );",
      "                checked += 1;",
      "                continue;",
      "            }",
      "            let schema_root = SchemaRoot::from_name(root_name)",
      '                .unwrap_or_else(|| panic!("unexpected example root directory {root_name}"));',
      "            match schema_root {",
      "                SchemaRoot::AgentContext => {",
      "                    assert_lossless_round_trip::<AgentContext>(&raw, &label);",
      "                    let expected: Value = from_str(&raw).unwrap();",
      '                    match expected["interception_point"].as_str().unwrap() {',
      '                        "agent_startup" => assert_lossless_round_trip::<AgentStartupRequest>(&raw, &label),',
      '                        "input" => assert_lossless_round_trip::<InputRequest>(&raw, &label),',
      '                        "pre_model_call" => assert_lossless_round_trip::<PreModelCallRequest>(&raw, &label),',
      '                        "post_model_call" => assert_lossless_round_trip::<PostModelCallRequest>(&raw, &label),',
      '                        "pre_tool_call" => assert_lossless_round_trip::<PreToolCallRequest>(&raw, &label),',
      '                        "post_tool_call" => assert_lossless_round_trip::<PostToolCallRequest>(&raw, &label),',
      '                        "output" => assert_lossless_round_trip::<OutputRequest>(&raw, &label),',
      '                        "agent_shutdown" => assert_lossless_round_trip::<AgentShutdownRequest>(&raw, &label),',
      '                        other => panic!("unexpected interception_point {other}"),',
      "                    }",
      "                }",
      "                SchemaRoot::AgentStartupRequest => assert_lossless_round_trip::<AgentStartupRequest>(&raw, &label),",
      "                SchemaRoot::InputRequest => assert_lossless_round_trip::<InputRequest>(&raw, &label),",
      "                SchemaRoot::PreModelCallRequest => assert_lossless_round_trip::<PreModelCallRequest>(&raw, &label),",
      "                SchemaRoot::PostModelCallRequest => assert_lossless_round_trip::<PostModelCallRequest>(&raw, &label),",
      "                SchemaRoot::PreToolCallRequest => assert_lossless_round_trip::<PreToolCallRequest>(&raw, &label),",
      "                SchemaRoot::PostToolCallRequest => assert_lossless_round_trip::<PostToolCallRequest>(&raw, &label),",
      "                SchemaRoot::OutputRequest => assert_lossless_round_trip::<OutputRequest>(&raw, &label),",
      "                SchemaRoot::AgentShutdownRequest => assert_lossless_round_trip::<AgentShutdownRequest>(&raw, &label),",
      "                SchemaRoot::AgentStartupHookResponse => assert_lossless_round_trip::<AgentStartupHookResponse>(&raw, &label),",
      "                SchemaRoot::InputHookResponse => assert_lossless_round_trip::<InputHookResponse>(&raw, &label),",
      "                SchemaRoot::PreModelHookResponse => assert_lossless_round_trip::<PreModelHookResponse>(&raw, &label),",
      "                SchemaRoot::PostModelHookResponse => assert_lossless_round_trip::<PostModelHookResponse>(&raw, &label),",
      "                SchemaRoot::PreToolHookResponse => assert_lossless_round_trip::<PreToolHookResponse>(&raw, &label),",
      "                SchemaRoot::PostToolHookResponse => assert_lossless_round_trip::<PostToolHookResponse>(&raw, &label),",
      "                SchemaRoot::OutputHookResponse => assert_lossless_round_trip::<OutputHookResponse>(&raw, &label),",
      "                SchemaRoot::AgentShutdownHookResponse => assert_lossless_round_trip::<AgentShutdownHookResponse>(&raw, &label),",
      "                SchemaRoot::ApprovalRequest => assert_lossless_round_trip::<ApprovalRequest>(&raw, &label),",
      "                SchemaRoot::ApprovalResolution => assert_lossless_round_trip::<ApprovalResolution>(&raw, &label),",
      "                SchemaRoot::HostDeclaration => assert_lossless_round_trip::<HostDeclaration>(&raw, &label),",
      "                SchemaRoot::InterceptionRecord => assert_lossless_round_trip::<InterceptionRecord>(&raw, &label),",
      "                SchemaRoot::DeclarationErrorCode => assert_lossless_round_trip::<DeclarationErrorCode>(&raw, &label),",
      "                SchemaRoot::HostErrorReason => assert_lossless_round_trip::<HostErrorReason>(&raw, &label),",
      "                SchemaRoot::HostWarningReason => assert_lossless_round_trip::<HostWarningReason>(&raw, &label),",
      "                SchemaRoot::InterceptionPoint => assert_lossless_round_trip::<InterceptionPoint>(&raw, &label),",
      "            }",
      "            checked += 1;",
      "        }",
      "    }",
      '    assert_eq!(checked, 59, "expected all 59 draft examples (including Verdict) to round-trip losslessly");',
      "",
      '    let resp = PreToolHookResponse::escalate("needs_review").with_message("ok");',
      "    let resp_json = to_string(&resp).unwrap();",
      "    PreToolHookResponse::validate_wire(&resp_json).unwrap();",
      "    assert_eq!(",
      '        sanitize_pointer(SchemaRoot::PreToolCallRequest, "/tool_call/args/secret_key"),',
      '        "/tool_call/args"',
      "    );",
      "}",
      "",
      "#[test]",
      "fn draft_lossless_open_enums_additional_fields_large_tokens_and_presence() {",
      "    // Preserve optional presence (absent vs null vs 0 vs false vs empty string vs empty object).",
      '    let absent = round_trip_value::<DenyVerdict>(r#"{"decision":"deny","message":""}"#);',
      '    assert_eq!(absent["message"], "");',
      '    assert!(absent.get("approval").is_none());',
      '    let empty = round_trip_value::<DenyVerdict>(r#"{"decision":"deny","approval":{}}"#);',
      '    assert_eq!(empty["approval"], serde_json::json!({}));',
      '    reject::<DenyVerdict>(r#"{"decision":"deny","approval":null}"#);',
      "",
      "    // Preserve unknown open-enum variants, unknown additional fields, and large raw tokens.",
      '    let response = r#"{"envelope_extra":true,"verdict":{"decision":"transform","verdict_extra":null,"transform":{"wrapper_extra":0,"input":{"role":"future_role","content":null,"extra":18446744073709551616}}}}"#;',
      "    let decoded: InputHookResponse = from_str(response).unwrap();",
      "    let reencoded = to_string(&decoded).unwrap();",
      '    assert!(reencoded.contains(r#""role":"future_role""#));',
      '    assert!(reencoded.contains(r#""envelope_extra":true"#));',
      '    assert!(reencoded.contains(r#""verdict_extra":null"#));',
      '    assert!(reencoded.contains(r#""wrapper_extra":0"#));',
      '    assert!(reencoded.contains(r#""extra":18446744073709551616"#));',
      "",
      '    let req = r#"{"spec":"agent-hooks/draft","interception_point":"pre_tool_call","timestamp":"2026-10-30T17:00:04+01:00","tool_call":{"id":"tc-1","name":"lookup","args":{"bigint":18446744073709551616},"tool_extra":9007199254740993}}"#;',
      "    let parsed: PreToolCallRequest = from_str(req).unwrap();",
      '    assert_eq!(parsed.timestamp.as_str(), "2026-10-30T17:00:04+01:00");',
      '    assert_eq!(parsed.tool_call.additional["tool_extra"].as_raw_str(), "9007199254740993");',
      "    let req_out = to_string(&parsed).unwrap();",
      '    assert!(req_out.contains(r#""bigint":18446744073709551616"#));',
      '    assert!(req_out.contains(r#""tool_extra":9007199254740993"#));',
      '    assert!(req_out.contains(r#""timestamp":"2026-10-30T17:00:04+01:00""#));',
      "",
      "    let open_point = from_str::<OpenInterceptionPoint>(r#\"\"future_point\"\"#).unwrap();",
      '    assert_eq!(open_point, OpenInterceptionPoint::Other("future_point".into()));',
      '    assert_eq!(to_string(&open_point).unwrap(), r#""future_point""#);',
      '    reject::<InterceptionPoint>(r#""future_point""#);',
      "",
      "    // Surface optional boolean tag preservation.",
      '    for (wire, present) in [',
      '        (r#"{"capabilities":[]}"#, false),',
      '        (r#"{"capabilities":[],"buffered_output":true}"#, true),',
      '        (r#"{"exposure_bound":"one chunk","buffered_output":false,"extra":true}"#, true),',
      '        (r#"{"extra":true}"#, false),',
      "    ] {",
      '        let decl = format!(r#"{{"spec":"agent-hooks/draft","bindings":[],"surface":{wire}}}"#);',
      "        let out = round_trip_value::<HostDeclaration>(&decl);",
      '        assert_eq!(out["surface"], from_str::<Value>(wire).unwrap());',
      '        assert_eq!(out["surface"].get("buffered_output").is_some(), present);',
      "    }",
      "}",
      "",
      "#[test]",
      "fn draft_negative_codec_cases_from_retired_draft_contracts() {",
      "    // Duplicate escaped keys.",
      String.raw`    reject::<Json>(r#"{"items":[{"count":1,"\u0063ount":2}]}"#);`,
      String.raw`    reject::<JsonObject>(r#"{"a":1,"\u0061":2}"#);`,
      String.raw`    reject::<Extensions>(r#"{"a":1,"\u0061":2}"#);`,
      String.raw`    reject::<VerificationPointers>(r#"{"a":"1","\u0061":"2"}"#);`,
      String.raw`    reject::<PreToolHookResponse>(r#"{"verdict":{"decision":"allow","\u0064ecision":"deny"}}"#);`,
      String.raw`    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{"x":1,"\u0078":2}}"#);`,
      String.raw`    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{},"unknown":0,"unknown":1}"#);`,
      String.raw`    reject::<HostDeclaration>(r#"{"spec":"agent-hooks/draft","bindings":[],"surface":{"buffered_output":true,"\u0062uffered_output":true}}"#);`,
      String.raw`    reject::<ApprovalResolution>(r#"{"context_identity":null,"outcome":"unresolved","outcome":"unresolved"}"#);`,
      String.raw`    reject::<PreToolCallRequest>(r#"{"spec":"agent-hooks/draft","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","\u0074imestamp":"2026-10-30T16:00:04Z","tool_call":{"id":"1","name":"n","args":{}}}"#);`,
      "",
      "    // Lone surrogates, invalid escapes, and invalid UTF-8.",
      String.raw`    for bad_raw in [r#"{"nested":["\uD800"]}"#, r#"["\uDC00"]"#, r#"["\uD800\u0000"]"#, r#"["\q"]"#] {`,
      String.raw`        assert!(bad_raw.contains('\\'));`,
      "        assert!(bad_raw.parse::<Json>().is_err());",
      '        reject::<ToolResult>(&format!(r#"{{"value":{bad_raw},"is_error":false}}"#));',
      "    }",
      String.raw`    assert!(serde_json::from_slice::<ToolResult>(b"{\"is_error\":false,\"value\":[\"\xff\"]}").is_err());`,
      "",
      "    // Depth limit (127 allowed, 128 rejected on both decode and encode).",
      "    assert!(nested_json_array(128).parse::<Json>().is_err());",
      '    assert!(PreToolHookResponse::allow().with_extension("BAD-KEY", Json::from(1u64)).is_err());',
      '    let at_limit = nested_json_array(125);',
      '    let ok_resp = PreToolHookResponse::allow().with_extension("sample_depth", at_limit.parse().unwrap()).unwrap();',
      "    let ok_encoded = to_string(&ok_resp).unwrap();",
      "    let ok_decoded: PreToolHookResponse = from_str(&ok_encoded).unwrap();",
      '    assert_eq!(ok_decoded.extensions.unwrap()["sample_depth"].as_raw_str(), at_limit);',
      "    let over_limit = nested_json_array(126);",
      '    let over_resp = PreToolHookResponse::allow().with_extension("sample_depth", over_limit.parse().unwrap()).unwrap();',
      "    assert!(to_string(&over_resp).is_err());",
      '    reject::<PreToolHookResponse>(&format!(r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"sample_depth":{over_limit}}}}}"#));',
      '    let mut pre_model: PreModelCallRequest = from_str(r#"{"spec":"agent-hooks/draft","interception_point":"pre_model_call","timestamp":"2026-10-30T16:00:04Z","model":{"id":"m"},"messages":[{"role":"user","content":null}]}"#).unwrap();',
      '    pre_model.messages[0].additional.insert("sample".into(), nested_json_array(124).parse().unwrap());',
      "    assert!(to_string(&pre_model).is_ok());",
      '    pre_model.messages[0].additional.insert("sample".into(), nested_json_array(125).parse().unwrap());',
      "    assert!(to_string(&pre_model).is_err());",
      "",
      "    // Prohibited keys on decode and encode.",
      '    reject::<HostDeclaration>(r#"{"spec":"agent-hooks/draft","bindings":[],"surface":{"buffered_output":true,"exposure_bound":"one chunk"}}"#);',
      '    reject::<HostDeclaration>(r#"{"spec":"agent-hooks/draft","bindings":[],"surface":{"exposure_bound":"one chunk"}}"#);',
      '    reject::<ApprovalResolution>(r#"{"context_identity":null,"outcome":"unresolved","verdict":null}"#);',
      '    reject::<ApprovalResolution>(r#"{"context_identity":null,"outcome":"unresolved","verdict":{"decision":"deny"}}"#);',
      "    let mut buffered = BufferedSurface::default();",
      '    buffered.additional.insert("exposure_bound".into(), "null".parse().unwrap());',
      "    assert!(to_string(&buffered).is_err());",
      "    let mut unresolved = UnresolvedResolution::default();",
      '    unresolved.additional.insert("verdict".into(), "null".parse().unwrap());',
      "    assert!(to_string(&unresolved).is_err());",
      "",
      "    // Literal mismatches, trailing garbage, and key collisions.",
      '    reject::<PreToolCallRequest>(r#"{"spec":"agent-hooks/0.8","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{"id":"1","name":"n","args":{}}}"#);',
      '    reject::<PreToolCallRequest>(r#"{"spec":"agent-hooks/draft","interception_point":"post_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{"id":"1","name":"n","args":{}}}"#);',
      '    reject::<PreToolCallRequest>(r#"{"spec":"agent-hooks/draft","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{"id":"1","name":"n","args":{}}}{}"#);',
      '    reject::<BufferedSurface>(r#"{"buffered_output":false}"#);',
      "    assert!(to_string(&BufferedSurface { buffered_output: Some(false), ..BufferedSurface::default() }).is_err());",
      '    reject::<ApprovalResolution>(r#"{"context_identity":null,"outcome":"approve","verdict":{"decision":"deny"}}"#);',
      '    reject::<AgentStartupHookResponse>(r#"{"verdict":{"transform":{"args":{}},"decision":"transform"}}"#);',
      '    let mut tool_call: ToolCall = from_str(r#"{"id":"call","name":"read","args":{}}"#).unwrap();',
      '    tool_call.additional.insert("content_hash".into(), "true".parse().unwrap());',
      "    assert!(to_string(&tool_call).is_err());",
      "",
      "    // Numeric bounds and non-finite / underflowing floats.",
      '    reject::<RecordsConfig>(r#"{"max_buffered":0}"#);',
      '    reject::<RecordsConfig>(r#"{"max_buffered":9007199254740992}"#);',
      "    assert!(to_string(&RecordsConfig { max_buffered: Some(Some(0)), additional: BTreeMap::new() }).is_err());",
      "    assert!(to_string(&RecordsConfig { max_buffered: Some(Some(9_007_199_254_740_992)), additional: BTreeMap::new() }).is_err());",
      '    reject::<Binding>(r#"{"id":"test","kind":"test.x","timeout_ms":0}"#);',
      '    reject::<Binding>(r#"{"id":"test","kind":"test.x","timeout_ms":3600001}"#);',
      "    assert!(BoundedTimeoutMs::new(3_600_001).is_err());",
      '    assert_eq!(from_str::<BoundedTimeoutMs>("1e3").unwrap(), 1000u64);',
      '    for tok in ["1e400", "1e-400", "-0.1"] {',
      '        reject::<ToolResult>(&format!(r#"{{"value":null,"is_error":false,"duration_ms":{tok}}}"#));',
      "    }",
      "    for bad_f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {",
      "        assert!(to_string(&ToolResult { value: Json::from(true), is_error: false, duration_ms: Some(bad_f), additional: BTreeMap::new() }).is_err());",
      "    }",
      "}",
      "",
    ].join("\n"),
    "utf8",
  );

  const cargoRes = spawnSync("cargo", ["test", "--offline", "--quiet"], {
    cwd: crateDir,
    shell: false,
    encoding: "utf8",
    env: {
      ...process.env,
      CARGO_TARGET_DIR: join(crateDir, "target"),
    },
  });
  assert.equal(
    cargoRes.status,
    0,
    `spec/draft cargo smoke test failed:\nSTDOUT:\n${cargoRes.stdout}\nSTDERR:\n${cargoRes.stderr}`,
  );
});
