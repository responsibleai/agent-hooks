// Copyright (c) Microsoft. All rights reserved.

import {
  existsSync,
  lstatSync,
  readdirSync,
  readFileSync,
  realpathSync,
} from "node:fs";
import { createRequire } from "node:module";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { spawnSync } from "node:child_process";

const EDITION_PATTERN = /^(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/;
const GENERATED_HEADER_PREFIX =
  "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/";
const GENERATED_HEADER_SUFFIX = " by @agent-hooks/emitter-rust. Do not edit.";
const DARWIN_SYSTEM_SYMLINKS = new Set(["/var", "/tmp", "/etc"]);
const EXPECTED_GENERATED_FILES = [
  "enums.rs",
  "hooks.rs",
  "mod.rs",
  "models.rs",
  "points.rs",
  "responses.rs",
  "validate.rs",
];

export function releaseModuleForEdition(edition) {
  if (edition === "draft") return null;
  if (!EDITION_PATTERN.test(edition)) {
    fail(`invalid spec edition '${edition}'; expected 'draft' or MAJOR.MINOR`);
  }
  return `v${edition.replace(".", "")}`;
}

function fail(message, exitCode = 1) {
  const error = new Error(message);
  error.exitCode = exitCode;
  throw error;
}

function stripTomlComment(line) {
  let inDouble = false;
  let inSingle = false;
  let escaped = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (inDouble) {
      if (escaped) {
        escaped = false;
      } else if (ch === "\\") {
        escaped = true;
      } else if (ch === '"') {
        inDouble = false;
      }
      continue;
    }
    if (inSingle) {
      if (ch === "'") inSingle = false;
      continue;
    }
    if (ch === '"') inDouble = true;
    else if (ch === "'") inSingle = true;
    else if (ch === "#") return line.slice(0, i);
  }
  return line;
}

export function readPinnedSpecVersion(cargoTomlPath) {
  if (!existsSync(cargoTomlPath)) {
    fail(`missing '${cargoTomlPath}'`);
  }
  const lines = readFileSync(cargoTomlPath, "utf8").split(/\r?\n/);
  let inSection = false;
  let sectionCount = 0;
  const values = [];

  for (const rawLine of lines) {
    const line = stripTomlComment(rawLine).trim();
    if (line.length === 0) continue;
    const header = /^\[([^\[\]]+)\]$/.exec(line);
    if (header) {
      const tableName = header[1].trim();
      if (tableName === "workspace.metadata.agent-hooks") {
        sectionCount += 1;
        inSection = true;
      } else {
        inSection = false;
      }
      continue;
    }
    if (!inSection) continue;
    const kv = /^([A-Za-z0-9_-]+)\s*=\s*(.+)$/.exec(line);
    if (!kv || kv[1] !== "spec_version") continue;
    const rawVal = kv[2].trim();
    const quoted = /^"([^"\\]*)"$/.exec(rawVal) ?? /^'([^']*)'$/.exec(rawVal);
    if (!quoted) {
      fail(`invalid spec_version syntax '${rawVal}' in '${cargoTomlPath}'; expected a quoted string`);
    }
    values.push(quoted[1].trim());
  }

  if (sectionCount === 0) {
    fail(`missing [workspace.metadata.agent-hooks] in '${cargoTomlPath}'`);
  }
  if (sectionCount > 1) {
    fail(`multiple [workspace.metadata.agent-hooks] tables in '${cargoTomlPath}'; expected exactly one`);
  }
  if (values.length === 0) {
    fail(`missing spec_version in [workspace.metadata.agent-hooks] of '${cargoTomlPath}'`);
  }
  if (values.length > 1) {
    fail(`multiple spec_version entries in [workspace.metadata.agent-hooks] of '${cargoTomlPath}'`);
  }
  const edition = values[0];
  if (!EDITION_PATTERN.test(edition)) {
    fail(`invalid spec_version '${edition}' in '${cargoTomlPath}'; expected 'draft' or MAJOR.MINOR`);
  }
  return edition;
}

export function resolveCliEntry(baseDir, packageName, binKey) {
  const req = createRequire(resolve(baseDir, "package.json"));
  let pkgJsonPath;
  try {
    pkgJsonPath = req.resolve(`${packageName}/package.json`);
  } catch (error) {
    if (error?.code === "ERR_PACKAGE_PATH_NOT_EXPORTED") {
      const parts = packageName.split("/");
      if (parts.length > 0 && parts.every((part) => part.length > 0 && part !== "." && part !== "..")) {
        let dir = resolve(baseDir);
        while (true) {
          const candidate = resolve(dir, "node_modules", ...parts, "package.json");
          if (existsSync(candidate)) {
            pkgJsonPath = candidate;
            break;
          }
          const parent = dirname(dir);
          if (parent === dir) break;
          dir = parent;
        }
      }
    }
    if (!pkgJsonPath) {
      fail(`missing package '${packageName}' from '${baseDir}'; run 'pnpm install --frozen-lockfile' at repository root`);
    }
  }
  const pkg = JSON.parse(readFileSync(pkgJsonPath, "utf8"));
  if (pkg.name !== packageName) {
    fail(`resolved package manifest '${pkgJsonPath}' does not match '${packageName}'`);
  }
  const binRel = typeof pkg.bin === "string" ? pkg.bin : pkg.bin?.[binKey];
  if (typeof binRel !== "string" || binRel.length === 0) {
    fail(`package '${packageName}' does not expose a '${binKey}' CLI entrypoint`);
  }
  const pkgDir = dirname(pkgJsonPath);
  const cliPath = resolve(pkgDir, binRel);
  const rel = relative(pkgDir, cliPath);
  if (!rel || rel.startsWith("..") || isAbsolute(rel) || !existsSync(cliPath)) {
    fail(`resolved CLI entrypoint '${cliPath}' for '${packageName}' is missing or escapes package root`);
  }
  return cliPath;
}

export function runNodeCli(cliEntry, args, cwd, spawn = spawnSync) {
  const result = spawn(process.execPath, [cliEntry, ...args], {
    cwd,
    stdio: "inherit",
    shell: false,
  });
  if (result.error) fail(`${cliEntry} failed to start: ${result.error.message}`);
  if (result.status !== 0) {
    fail(`${cliEntry} exited with status ${result.status ?? 1}`, result.status ?? 1);
  }
  return result;
}

export function parseOwnedGeneratedEdition(content) {
  const normalized = content.replaceAll("\r\n", "\n");
  if (!normalized.startsWith(GENERATED_HEADER_PREFIX)) return null;
  const thirdLine = normalized.split("\n", 3)[2] ?? "";
  if (!thirdLine.startsWith("// @generated from spec/") || !thirdLine.endsWith(GENERATED_HEADER_SUFFIX)) {
    return null;
  }
  const edition = thirdLine.slice("// @generated from spec/".length, -GENERATED_HEADER_SUFFIX.length);
  return edition.length > 0 ? edition : null;
}

export function isOwnedGeneratedRust(content, expectedEdition) {
  const edition = parseOwnedGeneratedEdition(content);
  if (edition === null) return false;
  return expectedEdition === undefined || edition === expectedEdition;
}

export function verifyCanonicalOutputDir(outputDir, boundaryDir) {
  const target = resolve(outputDir);
  let existing = target;
  while (true) {
    try {
      lstatSync(existing);
      break;
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
      const parent = dirname(existing);
      if (parent === existing) break;
      existing = parent;
    }
  }

  let cursor = existing;
  while (true) {
    const stat = lstatSync(cursor);
    if (stat.isSymbolicLink()) {
      if (!(process.platform === "darwin" && DARWIN_SYSTEM_SYMLINKS.has(cursor))) {
        fail(`refusing to emit through symlinked path '${cursor}' (target '${outputDir}')`);
      }
    } else if (!stat.isDirectory()) {
      fail(`refusing to emit into non-directory path '${cursor}' (target '${outputDir}')`);
    }
    const parent = dirname(cursor);
    if (parent === cursor) break;
    cursor = parent;
  }

  const realExisting = realpathSync(existing);
  const canonicalTarget = resolve(realExisting, relative(existing, target));

  if (boundaryDir !== undefined) {
    const realBoundary = realpathSync(resolve(boundaryDir));
    const rel = relative(realBoundary, canonicalTarget);
    if (rel.startsWith("..") || isAbsolute(rel)) {
      fail(
        `refusing to emit outside canonical boundary '${realBoundary}': '${outputDir}' resolves to '${canonicalTarget}'`,
      );
    }
  }

  return { exists: existing === target, canonicalTarget };
}

export function ensureOwnedOutputDir(outputDir, { expectedEdition, boundaryDir } = {}) {
  const { exists, canonicalTarget } = verifyCanonicalOutputDir(outputDir, boundaryDir);
  if (!exists) return canonicalTarget;

  for (const entry of readdirSync(canonicalTarget)) {
    const fullPath = join(canonicalTarget, entry);
    const entryStat = lstatSync(fullPath);
    if (entryStat.isSymbolicLink() || !entryStat.isFile() || !entry.endsWith(".rs")) {
      fail(`refusing to modify '${outputDir}': unowned entry '${entry}'`);
    }
    const realFile = realpathSync(fullPath);
    if (dirname(realFile) !== canonicalTarget) {
      fail(`refusing to modify '${fullPath}' outside canonical output directory '${canonicalTarget}'`);
    }
    const content = readFileSync(realFile, "utf8");
    const fileEdition = parseOwnedGeneratedEdition(content);
    if (fileEdition === null) {
      fail(`refusing to overwrite non-generated file '${fullPath}'`);
    }
    if (expectedEdition !== undefined && fileEdition !== expectedEdition) {
      fail(
        `refusing to overwrite spec/${fileEdition} generated file '${fullPath}' with spec/${expectedEdition}`,
      );
    }
  }
  return canonicalTarget;
}

export function generateRustContracts({
  repoRoot = resolve(import.meta.dirname, "../../.."),
  edition: explicitEdition,
  outputDir: explicitOutputDir,
  spawn = spawnSync,
} = {}) {
  const resolvedRepoRoot = resolve(repoRoot);
  const realRepoRoot = realpathSync(resolvedRepoRoot);
  const cargoTomlPath = resolve(resolvedRepoRoot, "sdk/rust/Cargo.toml");
  const edition = explicitEdition ?? readPinnedSpecVersion(cargoTomlPath);
  if (!EDITION_PATTERN.test(edition)) {
    fail(`invalid spec edition '${edition}'; expected 'draft' or MAJOR.MINOR`);
  }

  const specRoot = resolve(resolvedRepoRoot, "spec");
  const specDir = resolve(specRoot, edition);
  const tspMain = resolve(specDir, "schema/src/main.tsp");
  if (!existsSync(specDir) || lstatSync(specDir).isSymbolicLink() || !existsSync(tspMain)) {
    fail(`missing specification bundle 'spec/${edition}' (expected '${tspMain}')`);
  }
  const realSpecRoot = realpathSync(specRoot);
  const realSpecDir = realpathSync(specDir);
  const specRel = relative(realSpecRoot, realSpecDir);
  if (!specRel || specRel.startsWith("..") || isAbsolute(specRel)) {
    fail(`specification bundle '${specDir}' escapes '${realSpecRoot}'`);
  }

  const emitterDir = resolve(resolvedRepoRoot, "emitters/rust");
  const expectedModule = releaseModuleForEdition(edition);
  const rustCoreSrcDir = resolve(realRepoRoot, "sdk/rust/core/src");

  let outputDir;
  let boundaryDir;
  if (explicitOutputDir) {
    outputDir = resolve(explicitOutputDir);
  } else {
    if (edition === "draft") {
      fail(
        "refusing to generate spec/draft into a release directory; pass an explicit non-release destination (--out / outputDir)",
      );
    }
    const moduleDir = resolve(resolvedRepoRoot, "sdk/rust/core/src", expectedModule);
    if (!existsSync(moduleDir) || lstatSync(moduleDir).isSymbolicLink() || !lstatSync(moduleDir).isDirectory()) {
      fail(
        `missing Rust release module directory '${moduleDir}' for spec/${edition}; refuse to write into a mismatched edition module`,
      );
    }
    outputDir = resolve(moduleDir, "generated");
    boundaryDir = moduleDir;
  }

  const canonicalOutputDir = ensureOwnedOutputDir(outputDir, {
    expectedEdition: edition,
    boundaryDir,
  });

  // Never allow draft to target any sdk/rust/core/src/v* release module, or a
  // release edition to target a different edition's sdk/rust/core/src/v* module.
  const relFromCoreSrc = relative(rustCoreSrcDir, canonicalOutputDir).replaceAll("\\", "/");
  if (!relFromCoreSrc.startsWith("..") && !isAbsolute(relFromCoreSrc)) {
    const releaseMatch = /^(v\d+)(?:\/|$)/.exec(relFromCoreSrc);
    if (releaseMatch) {
      const targetModule = releaseMatch[1];
      if (edition === "draft") {
        fail(
          `refusing to write spec/draft into release module '${targetModule}' ('${outputDir}')`,
        );
      }
      if (targetModule !== expectedModule) {
        fail(
          `refusing to write spec/${edition} into mismatched release module '${targetModule}' (expected '${expectedModule}')`,
        );
      }
    }
  }

  const tscCli = resolveCliEntry(emitterDir, "typescript", "tsc");
  const babelCli = resolveCliEntry(emitterDir, "@babel/cli", "babel");
  const tspCli = resolveCliEntry(resolvedRepoRoot, "@typespec/compiler", "tsp");

  runNodeCli(tscCli, ["-p", "tsconfig.json"], emitterDir, spawn);
  runNodeCli(
    babelCli,
    ["src", "--extensions", ".ts,.tsx", "--out-dir", "dist", "--config-file", "./babel.config.json"],
    emitterDir,
    spawn,
  );
  runNodeCli(
    tspCli,
    [
      "compile",
      tspMain,
      "--import",
      "@typespec/json-schema",
      "--emit",
      emitterDir,
      "--option",
      `@agent-hooks/emitter-rust.emitter-output-dir=${canonicalOutputDir}`,
    ],
    resolvedRepoRoot,
    spawn,
  );

  const expectedSpecVersion = `agent-hooks/${edition}`;
  const modPath = join(canonicalOutputDir, "mod.rs");
  if (!existsSync(modPath)) {
    fail(`emitter did not produce '${modPath}'`);
  }
  const modSource = readFileSync(modPath, "utf8");
  const expectedConst = `pub const SPEC_VERSION: &str = "${expectedSpecVersion}";`;
  if (!modSource.includes(expectedConst)) {
    fail(`generated '${modPath}' does not declare '${expectedConst}'`);
  }
  for (const fileName of EXPECTED_GENERATED_FILES) {
    const filePath = join(canonicalOutputDir, fileName);
    if (!existsSync(filePath) || !isOwnedGeneratedRust(readFileSync(filePath, "utf8"), edition)) {
      fail(`expected owned generated file '${filePath}' for spec/${edition}`);
    }
  }

  return { edition, specVersion: expectedSpecVersion, outputDir: canonicalOutputDir };
}

export function parseCliArgs(argv) {
  let edition;
  let outputDir;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--edition") {
      if (i + 1 >= argv.length) fail("missing value for --edition");
      edition = argv[++i];
    } else if (arg.startsWith("--edition=")) {
      edition = arg.slice("--edition=".length);
    } else if (arg === "--out") {
      if (i + 1 >= argv.length) fail("missing value for --out");
      outputDir = argv[++i];
    } else if (arg.startsWith("--out=")) {
      outputDir = arg.slice("--out=".length);
    } else {
      fail(`unknown argument '${arg}' (supported: --edition <edition>, --out <dir>)`);
    }
  }
  return { edition, outputDir };
}

function isDirectCliInvocation() {
  if (!process.argv[1]) return false;
  try {
    const invoked = realpathSync(resolve(process.argv[1]));
    const self = realpathSync(import.meta.filename);
    return process.platform === "win32"
      ? invoked.toLowerCase() === self.toLowerCase()
      : invoked === self;
  } catch {
    return resolve(process.argv[1]) === import.meta.filename;
  }
}

if (isDirectCliInvocation()) {
  try {
    const { edition: cliEdition, outputDir: cliOutputDir } = parseCliArgs(process.argv.slice(2));
    const { edition, outputDir } = generateRustContracts({
      edition: cliEdition,
      outputDir: cliOutputDir,
    });
    console.log(`Generated Rust contracts from spec/${edition} -> ${outputDir}`);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`sdk/rust generate: ${message}`);
    process.exit(typeof error?.exitCode === "number" ? error.exitCode : 1);
  }
}
