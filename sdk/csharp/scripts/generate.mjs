// Copyright (c) Microsoft. All rights reserved.

import { existsSync, lstatSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, isAbsolute, relative, resolve } from "node:path";
import { spawnSync } from "node:child_process";

const EDITION_PATTERN = /^(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/;
const PIN_TAG_PATTERN = /<AgentHooksSpecVersion(\b[^>]*)>([^<]*)<\/AgentHooksSpecVersion>/g;
const GENERATED_DEF_COPYRIGHT = "// Copyright (c) Microsoft. All rights reserved.\n\n";

function fail(message, exitCode = 1) {
  const error = new Error(message);
  error.exitCode = exitCode;
  throw error;
}

function stripXmlComments(xml, propsPath) {
  let out = "";
  let pos = 0;
  while (pos < xml.length) {
    const start = xml.indexOf("<!--", pos);
    if (start === -1) {
      out += xml.slice(pos);
      break;
    }
    out += xml.slice(pos, start);
    const end = xml.indexOf("-->", start + 4);
    if (end === -1) {
      fail(`unterminated XML comment in '${propsPath}'`);
    }
    pos = end + 3;
  }
  return out;
}

export function readPinnedSpecVersion(propsPath) {
  if (!existsSync(propsPath)) {
    fail(`missing '${propsPath}'`);
  }
  const uncommented = stripXmlComments(readFileSync(propsPath, "utf8"), propsPath);
  const matches = [...uncommented.matchAll(PIN_TAG_PATTERN)];
  if (matches.length === 0) {
    fail(`missing <AgentHooksSpecVersion> in '${propsPath}'`);
  }
  if (matches.length > 1) {
    fail(`multiple <AgentHooksSpecVersion> elements found in '${propsPath}'; expected exactly one`);
  }
  if (matches[0][1].trim().length > 0) {
    fail(`<AgentHooksSpecVersion> in '${propsPath}' must not carry attributes (found '${matches[0][1].trim()}')`);
  }
  const edition = matches[0][2].trim();
  if (!EDITION_PATTERN.test(edition)) {
    fail(`invalid <AgentHooksSpecVersion> '${edition}' in '${propsPath}'; expected 'draft' or MAJOR.MINOR`);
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

export function generateCSharpContracts({ repoRoot = resolve(import.meta.dirname, "../../.."), spawn = spawnSync } = {}) {
  const propsPath = resolve(repoRoot, "sdk/csharp/Directory.Build.props");
  const edition = readPinnedSpecVersion(propsPath);
  const specDir = resolve(repoRoot, "spec", edition);
  const tspMain = resolve(specDir, "schema/src/main.tsp");
  const hostDeclSchema = resolve(specDir, "schema/generated/HostDeclaration.json");

  if (!existsSync(specDir) || lstatSync(specDir).isSymbolicLink() || !existsSync(tspMain)) {
    fail(`missing specification bundle 'spec/${edition}' (expected '${tspMain}')`);
  }
  if (!existsSync(hostDeclSchema)) {
    fail(`missing generated JSON schemas for 'spec/${edition}' (expected '${hostDeclSchema}')`);
  }

  const emitterDir = resolve(repoRoot, "emitters/csharp");
  const outputDir = resolve(repoRoot, "sdk/csharp/src/AgentHooks/Generated/Draft");
  const tspdCli = resolveCliEntry(emitterDir, "@typespec/tspd", "tspd");
  const tscCli = resolveCliEntry(emitterDir, "typescript", "tsc");
  const babelCli = resolveCliEntry(emitterDir, "@babel/cli", "babel");
  const tspCli = resolveCliEntry(repoRoot, "@typespec/compiler", "tsp");

  runNodeCli(tspdCli, ["--enable-experimental", "gen-extern-signature", "."], emitterDir, spawn);
  const generatedDefTs = resolve(emitterDir, "generated-defs/AgentHooks.CSharp.ts");
  if (existsSync(generatedDefTs)) {
    const defSource = readFileSync(generatedDefTs, "utf8");
    if (!defSource.startsWith("// Copyright")) {
      writeFileSync(generatedDefTs, `${GENERATED_DEF_COPYRIGHT}${defSource}`, "utf8");
    }
  }
  runNodeCli(tscCli, ["-p", "tsconfig.json"], emitterDir, spawn);
  runNodeCli(
    babelCli,
    ["src", "--extensions", ".tsx", "--out-dir", "dist", "--config-file", "./babel.config.json"],
    emitterDir,
    spawn,
  );
  runNodeCli(
    babelCli,
    [
      "generated-defs/AgentHooks.CSharp.ts",
      "--out-file",
      "generated-defs/AgentHooks.CSharp.js",
      "--config-file",
      "./babel.config.json",
    ],
    emitterDir,
    spawn,
  );
  runNodeCli(
    tspCli,
    [
      "compile",
      specDir,
      "--emit",
      emitterDir,
      "--option",
      `@agent-hooks/emitter-csharp.emitter-output-dir=${outputDir}`,
    ],
    repoRoot,
    spawn,
  );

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
    const { edition, outputDir } = generateCSharpContracts();
    console.log(`Generated C# contracts from spec/${edition} -> ${outputDir}`);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`sdk/csharp generate: ${message}`);
    process.exit(typeof error?.exitCode === "number" ? error.exitCode : 1);
  }
}
