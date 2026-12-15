// Copyright (c) Microsoft. All rights reserved.

import {
  appendFileSync, constants, copyFileSync, cpSync, type Dir, linkSync, lstatSync, mkdirSync, mkdtempSync, opendirSync, readdirSync, readFileSync,
  renameSync, rmSync, rmdirSync, unlinkSync, writeFileSync,
} from "node:fs";
import { basename, dirname, extname, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";
import { createHash } from "node:crypto";
import { checkCut, project, versionPattern } from "./check-cut.ts";

const parents = ["spec", "conformance"] as const;
const draftWire = "agent-hooks/draft";
const textExtensions = new Set([".md", ".json", ".ts", ".tsp", ".abnf", ".txt"]);
const object = (v: unknown): v is Record<string, unknown> =>
  v !== null && typeof v === "object" && !Array.isArray(v);
const info = (p: string) => lstatSync(p, { bigint: true, throwIfNoEntry: false });
const read = (p: string) => readFileSync(p, "utf8");
const json = (p: string): unknown => JSON.parse(read(p));
// Node 22 supports source text in JSON revivers; TypeScript's lib does not declare it yet.
interface SourceJSON {
  parse(text: string, revive: (key: string, value: unknown, context: { source: string }) => unknown): unknown;
  rawJSON(source: string): unknown;
}
const losslessJSON: SourceJSON = JSON as JSON & SourceJSON;
const writeJson = (p: string, value: unknown) => writeFileSync(p, JSON.stringify(value, null, 2) + "\n");

function releasedText(text: string, version: string, date: string): string {
  const title = "# Agent Hooks Specification — Draft\n";
  const banner = /\n> \*\*Draft:\*\*.*?\n\n/s;
  const header = /^> \*\*Status:\*\* Draft · \*\*Version:\*\* `DRAFT` · \*\*Date:\*\* \d{4}-\d\d-\d\d[ \t]*$/m;
  if (!text.startsWith(title) || !banner.test(text) || !header.test(text.replace(banner, "\n"))) {
    throw new Error("expected the draft title, Draft banner and Status Draft / Version DRAFT header");
  }
  return text.replace(title, `# Agent Hooks Specification — Version ${version}\n`)
    .replace(banner, "\n")
    .replace(header, `> **Status:** Released · **Version:** \`${version}\` · **Date:** ${date}`);
}

function writeSpec(root: string, stage: string, version: string, date: string): void {
  const draft = join(root, "spec/draft");
  const dest = join(stage, "spec", version);
  cpSync(draft, dest, {
    recursive: true,
    filter: (p) => {
      if (["package.json", "node_modules"].includes(relative(draft, p))) return false;
      if (info(p)?.isSymbolicLink()) throw new Error(`unexpected symlink in spec: ${p}`);
      return true;
    },
  });
  const name = `AGENT-HOOKS-${version}.md`;
  if (info(join(dest, name))) throw new Error(`draft already contains ${name}`);
  renameSync(join(dest, "AGENT-HOOKS-DRAFT.md"), join(dest, name));
  for (const file of readdirSync(dest, { recursive: true, encoding: "utf8" })) {
    if (!textExtensions.has(extname(file))) continue;
    const p = join(dest, file);
    if (!info(p)?.isFile()) continue;
    const original = read(p).replaceAll("\r\n", "\n");
    const text = file === name ? releasedText(original, version, date) : original;
    const updated = text.replace(/spec\/draft\/(?!package\.json)/g, `spec/${version}/`)
      .replaceAll("AGENT-HOOKS-DRAFT.md", name)
      .replaceAll("conformance/draft/schema/generated/vectors.schema.json", `conformance/${version}/vectors.schema.json`)
      .replaceAll("conformance/draft/", `conformance/${version}/`)
      .replaceAll(project + "draft/", project + `v${version}/`)
      .replaceAll(draftWire, `agent-hooks/${version}`);
    if (updated !== original) writeFileSync(p, updated);
  }
}

function writeSuite(root: string, stage: string, version: string): void {
  const suite = join(root, "conformance");
  const dest = join(stage, "conformance", version);
  const grammars = ["draft/vectors.schema.json", "draft/schema/generated/vectors.schema.json"]
    .map(p => join(suite, p)).filter(p => info(p)?.isFile());
  if (grammars.length !== 1) throw new Error("expected exactly one draft vector grammar");
  const grammar = json(grammars[0]);
  if (!object(grammar) || grammar.$id !== project + "draft/conformance/vectors.schema.json") {
    throw new Error("expected the draft vector grammar $id");
  }
  let marker = object(grammar.properties) && grammar.properties.introduced_in;
  if (object(marker) && typeof marker.$ref === "string" && marker.$ref.startsWith("#/$defs/") && object(grammar.$defs)) {
    marker = grammar.$defs[marker.$ref.slice("#/$defs/".length)];
  }
  if (object(marker) && Array.isArray(marker.enum) && marker.enum.includes("draft")) {
    marker.enum = marker.enum.includes(version) ? marker.enum.filter(v => v !== "draft")
      : marker.enum.map(v => v === "draft" ? version : v);
  }
  mkdirSync(join(dest, "vectors"), { recursive: true });
  writeFileSync(join(dest, "vectors.schema.json"), JSON.stringify(grammar, null, 2)
    .replaceAll(project + "draft/", project + `v${version}/`)
    .replaceAll("AGENT-HOOKS-DRAFT", `AGENT-HOOKS-${version}`) + "\n");
  const vectors = join(suite, "draft/vectors");
  const files = readdirSync(vectors).filter(f => /^AH-CTK-.*\.json$/.test(f)).sort();
  if (!files.length) throw new Error(`no draft vectors in ${vectors}`);
  const [major, minor] = version.split(".").map(BigInt);
  for (const file of files) {
    // Some refusal fixtures carry integers outside JavaScript's safe range.
    // Keep every numeric token verbatim when serializing the numbered copy.
    const v = losslessJSON.parse(read(join(vectors, file)), (_key, value, context) =>
      typeof value === "number" ? losslessJSON.rawJSON(context.source) : value);
    if (!object(v)) throw new Error(`${file}: expected a vector object`);
    if (v.introduced_in === "draft") v.introduced_in = version;
    else if ("introduced_in" in v && v.introduced_in !== version) {
      const since = v.introduced_in;
      if (typeof since !== "string" || !versionPattern.test(since) || !info(join(root, "spec", since))?.isDirectory()) {
        throw new Error(`${file}: unknown introduced_in version ${since}`);
      }
      const [m, n] = since.split(".").map(BigInt);
      if (m > major || (m === major && n > minor)) throw new Error(`${file}: future introduced_in version ${since}`);
    }
    if (object(v.host_declaration)) {
      if (v.host_declaration.spec === draftWire) v.host_declaration.spec = `agent-hooks/${version}`;
      else if (v.host_declaration_invalid !== true) throw new Error(`${file}: host_declaration.spec must name the draft`);
    }
    writeJson(join(dest, "vectors", file), v);
  }
}

function sameFile(a: string, b: string): boolean {
  const x = info(a), y = info(b);
  return !!x?.isFile() && !!y?.isFile() && x.dev === y.dev && x.ino === y.ino;
}

const marker = ".cut-owner";
type Stat = NonNullable<ReturnType<typeof info>>;
function identity(stat: Stat): string {
  if (!stat.ino || !stat.birthtimeNs) throw new Error("cut requires filesystem inode and birth time support");
  return [stat.dev, stat.ino, stat.birthtimeNs].join(":");
}

function stagePlan(root: string, stage: string, version: string) {
  const entries = new Map<string, Stat>();
  const hash = createHash("sha256");
  function record(key: string, stat: Stat) {
    hash.update(JSON.stringify([key, identity(stat), stat.isDirectory() ? "dir" : String(stat.size)]));
  }
  function visit(key: string) {
    const path = join(stage, key), stat = info(path);
    if (!stat || !(stat.isDirectory() || (stat.isFile() && stat.nlink === 1n)) || basename(key) === marker) {
      throw new Error(`unexpected staging entry: ${path}`);
    }
    entries.set(key, stat);
    record(key, stat);
    if (stat.isDirectory()) for (const name of readdirSync(path).sort()) visit(join(key, name));
    else hash.update(readFileSync(path));
  }
  record(".", info(stage)!);
  for (const p of parents) {
    record("output:" + p, info(join(root, p))!);
    const dir = join(stage, p);
    if (!info(dir)?.isDirectory() || !info(join(dir, version))?.isDirectory() ||
        readdirSync(dir).join() !== version) throw new Error(`unexpected staging path ${dir}`);
    record(p, info(dir)!);
    visit(join(p, version));
  }
  return { entries, digest: hash.digest("hex") };
}

function refuse(path: string): never {
  throw new Error(`unexpected entry at ${path}; refusing recovery. Inspect it and move it outside the numbered folders before retrying.`);
}

function install(root: string, stage: string, pending: string, entries: Map<string, Stat>, owned: Map<string, string>) {
  const journal = join(stage, "install.json");
  const source = (key: string) => join(stage, key);
  const target = (key: string) => join(root, key);
  const handles: Dir[] = [];
  const undo: (() => void)[] = [];
  const directories = new Map<string, string>();
  function checkDir(path: string): void {
    const id = directories.get(path);
    if (!id) return;
    checkDir(dirname(path));
    const stat = info(path);
    if (!stat?.isDirectory() || identity(stat) !== id) refuse(path);
  }
  function remember(key: string, id: string) {
    if (!sameFile(journal, pending)) throw new Error(`unexpected journal at ${pending}`);
    appendFileSync(pending, JSON.stringify([key, id]) + "\n");
  }
  function checkFile(key: string, id: string) {
    const stat = info(target(key));
    if (!stat?.isFile() || stat.nlink !== 1n || identity(stat) !== id ||
        !readFileSync(source(key)).equals(readFileSync(target(key)))) refuse(target(key));
  }
  // Inspect BOTH complete destination trees before creating or retiring anything.
  // Never infer ownership from a matching filename, contents or journal link.
  for (const [key, src] of entries) {
    const dst = target(key), stat = info(dst);
    if (!stat) continue;
    if (identity(stat) !== owned.get(key)) refuse(dst);
    if (src.isDirectory()) {
      if (!stat.isDirectory() || !sameFile(journal, join(dst, marker))) refuse(dst);
      for (const name of readdirSync(dst)) {
        if (name !== marker && !entries.has(join(key, name))) refuse(join(dst, name));
      }
    } else checkFile(key, identity(stat));
  }
  try {
    for (const p of parents) directories.set(target(p), identity(info(target(p))!));
    for (const [key, src] of entries) {
      const dst = target(key);
      checkDir(dirname(dst));
      const current = info(dst);
      if (current && identity(current) !== owned.get(key)) refuse(dst);
      if (src.isDirectory()) {
        if (!current) mkdirSync(dst);
        const id = identity(info(dst)!);
        directories.set(dst, id);
        if (!current) undo.push(() => { checkDir(dst); rmdirSync(dst); });
        handles.push(opendirSync(dst)); // Pin the inode until rollback finishes.
        if (current) continue;
        const proof = join(dst, marker);
        linkSync(journal, proof);
        undo.push(() => {
          checkDir(dst);
          if (!sameFile(journal, proof)) refuse(proof);
          unlinkSync(proof);
        });
        remember(key, id);
      } else if (!current) {
        copyFileSync(source(key), dst, constants.COPYFILE_EXCL);
        const id = identity(info(dst)!);
        undo.push(() => { checkDir(dirname(dst)); checkFile(key, id); unlinkSync(dst); });
        remember(key, id);
      }
    }
    for (const [key, stat] of entries) {
      if (!stat.isDirectory()) continue;
      const dir = target(key), proof = join(dir, marker);
      checkDir(dir);
      if (!sameFile(journal, proof)) refuse(proof);
      unlinkSync(proof);
      undo.push(() => { checkDir(dir); linkSync(journal, proof); });
    }
    if (!sameFile(journal, pending)) throw new Error(`unexpected journal at ${pending}`);
    unlinkSync(pending);
  } catch (error) {
    const failures: string[] = [];
    for (const action of undo.reverse()) {
      try { action(); } catch (e) { failures.push(String(e)); }
    }
    if (failures.length) throw new Error(`${error}; incomplete rollback: ${failures.join("; ")}`, { cause: error });
    throw error;
  } finally {
    for (const handle of handles) handle.closeSync();
  }
}

export function cut(root: string, version: string, date: string): void {
  if (!versionPattern.test(version)) throw new Error("expected a MAJOR.MINOR version");
  const day = new Date(date + "T00:00:00Z");
  if (!/^\d{4}-\d\d-\d\d$/.test(date) || date.startsWith("0000") ||
      !Number.isFinite(+day) || day.toISOString().slice(0, 10) !== date) throw new Error("expected a YYYY-MM-DD calendar date");
  for (const p of parents) {
    if (!info(join(root, p))?.isDirectory()) throw new Error(`expected directory: ${join(root, p)}`);
  }
  const pending = join(root, `.cut-${version}.pending`);
  let stage: string;
  let plan: ReturnType<typeof stagePlan>;
  const owned = new Map<string, string>();
  if (!info(pending)) {
    for (const p of parents) {
      if (info(join(root, p, version))) throw new Error(`${p}/${version} already exists; released folders are immutable`);
    }
    stage = mkdtempSync(join(root, ".cut-stage-"));
    try {
      writeSpec(root, stage, version, date);
      writeSuite(root, stage, version);
      checkCut(version, stage);
      plan = stagePlan(root, stage, version);
      const journal = join(stage, "install.json");
      writeFileSync(journal, JSON.stringify({ version, date, stage: basename(stage), digest: plan.digest }) + "\n", { flag: "wx" });
      linkSync(journal, pending);
    } catch (error) {
      rmSync(stage, { recursive: true });
      throw error;
    }
  } else {
    const stat = info(pending);
    if (!stat?.isFile() || (process.getuid && stat.uid !== BigInt(process.getuid()))) {
      throw new Error(`unexpected journal at ${pending}`);
    }
    const lines = read(pending).split("\n");
    if (lines.pop() !== "") throw new Error(`incomplete ownership journal: ${pending}`);
    const record = JSON.parse(lines.shift()!);
    if (!object(record) || record.version !== version || record.date !== date ||
        typeof record.stage !== "string" || !/^\.cut-stage-[a-zA-Z0-9]{6}$/.test(record.stage)) {
      throw new Error(`${pending}: not the pending cut for ${version} on ${date}`);
    }
    stage = join(root, record.stage);
    if (!info(stage)?.isDirectory() || !sameFile(join(stage, "install.json"), pending)) {
      throw new Error(`unexpected staging directory: ${stage}`);
    }
    plan = stagePlan(root, stage, version);
    if (plan.digest !== record.digest) throw new Error("staged files or directories have changed; refusing recovery");
    for (const line of lines) {
      const entry: unknown = JSON.parse(line);
      if (!Array.isArray(entry) || entry.length !== 2 || !plan.entries.has(entry[0]) ||
          typeof entry[1] !== "string") throw new Error(`invalid ownership record in ${pending}`);
      owned.set(entry[0], entry[1]);
    }
  }
  install(root, stage, pending, plan.entries, owned);
  // Only remove the staged entries we checked. Leave anything unexpected for inspection.
  try {
    for (const [key, stat] of [...plan.entries].reverse()) {
      const path = join(stage, key);
      if (identity(info(path)!) !== identity(stat)) throw new Error(`unexpected staging entry: ${path}`);
      if (stat.isDirectory()) rmdirSync(path);
      else unlinkSync(path);
    }
    for (const p of parents) rmdirSync(join(stage, p));
    unlinkSync(join(stage, "install.json"));
    rmdirSync(stage);
  } catch (error) {
    console.warn(`Both bundles are installed. Inspect the remaining staging folder ${stage}: ${error}`);
  }
}

if (resolve(process.argv[1] ?? "") === import.meta.filename) {
  try {
    const { values, positionals } = parseArgs({ allowPositionals: true, options: {
      root: { type: "string" }, date: { type: "string" },
    } });
    if (positionals.length !== 1) throw new Error("usage: pnpm --dir spec/scripts run cut MAJOR.MINOR [--date YYYY-MM-DD] [--root repository]");
    const [version] = positionals;
    const date = values.date ?? new Date().toISOString().slice(0, 10);
    cut(resolve(values.root ?? join(import.meta.dirname, "../..")), version, date);
    console.log(`Cut spec/${version} and conformance/${version} for ${date}. Follow RELEASING.md to regenerate the schemas, update the indexes and tag after merge.`);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
