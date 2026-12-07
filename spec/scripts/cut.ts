// Copyright (c) Microsoft. All rights reserved.

import {
  cpSync, type Dir, linkSync, lstatSync, mkdirSync, mkdtempSync, opendirSync, readdirSync, readFileSync,
  renameSync, rmSync, rmdirSync, unlinkSync, writeFileSync,
} from "node:fs";
import { basename, dirname, extname, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";
import { createHash } from "node:crypto";
import { checkCut, project, versionPattern } from "./check-cut.ts";

const parents = ["spec", "conformance"] as const;
type Parent = typeof parents[number];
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
      .replaceAll("conformance/draft/", `conformance/${version}/`)
      .replaceAll("conformance/schema/generated/vectors.schema.json", `conformance/${version}/vectors.schema.json`)
      .replaceAll(project + "draft/", project + `v${version}/`)
      .replaceAll(draftWire, `agent-hooks/${version}`);
    if (updated !== original) writeFileSync(p, updated);
  }
}

function writeSuite(root: string, stage: string, version: string): void {
  const suite = join(root, "conformance");
  const dest = join(stage, "conformance", version);
  const grammars = ["draft/vectors.schema.json", "schema/generated/vectors.schema.json"]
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

function fingerprint(stage: string, version: string): string {
  const hash = createHash("sha256");
  for (const p of parents) {
    const src = join(stage, p, version);
    if (!info(join(stage, p))?.isDirectory() || !info(src)?.isDirectory()) throw new Error(`unexpected staging path ${src}`);
    for (const entry of readdirSync(src, { recursive: true, encoding: "utf8" }).sort()) {
      const file = join(src, entry), stat = info(file);
      if (!stat || !(stat.isFile() || stat.isDirectory())) throw new Error(`unexpected staging file ${file}`);
      hash.update(JSON.stringify([p, entry, stat.isDirectory() ? "dir" : stat.size.toString()]));
      if (stat.isFile()) hash.update(readFileSync(file));
    }
  }
  return hash.digest("hex");
}

// Keep directory inodes alive until rollback finishes. A replacement can
// otherwise reuse the inode of a directory removed before its first link.
class InstallAttempt {
  private readonly dirs = new Map<string, NonNullable<ReturnType<typeof info>>>();
  private readonly handles: Dir[] = [];
  private readonly undo: (() => void)[] = [];
  private readonly markers: string[] = [];

  constructor(private readonly stage: string, private readonly journal: string) {}

  private checkDirectory(path: string): void {
    const original = this.dirs.get(path);
    if (!original) return;
    this.checkDirectory(dirname(path));
    const current = info(path);
    if (!current?.isDirectory() || current.dev !== original.dev || current.ino !== original.ino ||
        current.birthtimeNs !== original.birthtimeNs) throw new Error(`unexpected directory at ${path}`);
  }

  directory(path: string, create = false) {
    this.checkDirectory(dirname(path));
    if (create) mkdirSync(path);
    const stat = info(path);
    if (!stat?.isDirectory()) throw new Error(`unexpected directory at ${path}`);
    this.dirs.set(path, stat);
    if (create) this.undo.push(() => {
      this.checkDirectory(path);
      rmdirSync(path); // Never remove foreign children.
    });
    this.handles.push(opendirSync(path));
    return stat;
  }

  link(src: string, dst: string): void {
    this.checkDirectory(dirname(dst));
    linkSync(src, dst);
    this.undo.push(() => {
      this.checkDirectory(dirname(dst));
      if (!sameFile(src, dst)) throw new Error(`unexpected file at ${dst}`);
      unlinkSync(dst);
    });
  }

  nestedDirectory(src: string, dst: string): string {
    const create = !info(dst);
    const stat = this.directory(dst, create);
    // Bind the journal link to this directory and its intended place in the bundle.
    const id = createHash("sha256").update(JSON.stringify([
      relative(this.stage, src), String(stat.dev), String(stat.ino), String(stat.birthtimeNs),
    ])).digest("hex");
    const name = `.cut-owner-${id}`;
    const marker = join(dst, name);
    if (info(join(src, name))) throw new Error(`reserved cutter filename: ${join(src, name)}`);
    if (create) this.link(this.journal, marker);
    else if (!sameFile(this.journal, marker)) {
      throw new Error(`unexpected directory at ${dst}; refusing recovery. Inspect it and move it outside the numbered folders before retrying.`);
    }
    this.markers.push(marker);
    return name;
  }

  retireMarkers(): void {
    for (const marker of this.markers) {
      this.checkDirectory(dirname(marker));
      if (!sameFile(this.journal, marker)) throw new Error(`unexpected ownership marker at ${marker}`);
      unlinkSync(marker);
      this.undo.push(() => {
        this.checkDirectory(dirname(marker));
        linkSync(this.journal, marker);
      });
    }
  }

  rollback(error: unknown): never {
    const failures: string[] = [];
    for (const undo of this.undo.reverse()) {
      try { undo(); } catch (e) { failures.push(String(e)); }
    }
    if (failures.length) throw new Error(`${error}; incomplete rollback: ${failures.join("; ")}`, { cause: error });
    throw error;
  }

  close(): void {
    for (const handle of this.handles) handle.closeSync();
  }
}

// link() never replaces a destination. The first file doubles as proof that
// an existing bundle belongs to this cut, even if a directory inode is reused.
function installBundle(source: string, target: string, witness: string, attempt: InstallAttempt): void {
  attempt.directory(dirname(target));
  const create = !info(target);
  attempt.directory(target, create);
  if (create) attempt.link(join(source, witness), join(target, witness));
  if (!info(target)?.isDirectory() || !sameFile(join(source, witness), join(target, witness))) {
    throw new Error(`unexpected destination ${target}; refusing recovery`);
  }
  function installDirectory(src: string, dst: string, marker?: string): void {
    const entries = readdirSync(src, { withFileTypes: true });
    const names = new Set(entries.map(e => e.name));
    for (const entry of readdirSync(dst)) {
      if (entry === marker) continue;
      if (!names.has(entry)) throw new Error(`unexpected file ${join(dst, entry)}; refusing recovery`);
    }
    for (const entry of entries) {
      const a = join(src, entry.name), b = join(dst, entry.name);
      if (entry.isDirectory()) {
        installDirectory(a, b, attempt.nestedDirectory(a, b));
      } else if (entry.isFile()) {
        if (!info(b)) attempt.link(a, b);
        else if (!sameFile(a, b)) throw new Error(`unexpected file at ${b}; refusing recovery`);
      } else throw new Error(`unexpected file in staging: ${a}`);
    }
  }
  installDirectory(source, target);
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
  if (!info(pending)) {
    for (const p of parents) {
      if (info(join(root, p, version))) throw new Error(`${p}/${version} already exists; released folders are immutable`);
    }
    stage = mkdtempSync(join(root, ".cut-stage-"));
    try {
      writeSpec(root, stage, version, date);
      writeSuite(root, stage, version);
      checkCut(version, stage);
      const journal = join(stage, "install.json");
      writeJson(journal, { version, date, stage: basename(stage), digest: fingerprint(stage, version) });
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
    const record = json(pending);
    if (!object(record) || record.version !== version || record.date !== date ||
        typeof record.stage !== "string" || !/^\.cut-stage-[a-zA-Z0-9]{6}$/.test(record.stage)) {
      throw new Error(`${pending}: not the pending cut for ${version} on ${date}`);
    }
    stage = join(root, record.stage);
    if (!info(stage)?.isDirectory() || !sameFile(join(stage, "install.json"), pending)) {
      throw new Error(`unexpected staging directory: ${stage}`);
    }
    if (fingerprint(stage, version) !== record.digest) throw new Error("staged files have changed; refusing recovery");
  }
  const witness: Record<Parent, string> = { spec: `AGENT-HOOKS-${version}.md`, conformance: "vectors.schema.json" };
  for (const p of parents) {
    const target = join(root, p, version);
    if (info(target) && (!info(target)?.isDirectory() || !sameFile(join(stage, p, version, witness[p]), join(target, witness[p])))) {
      throw new Error(`unexpected destination ${target}; refusing recovery`);
    }
  }
  const attempt = new InstallAttempt(stage, join(stage, "install.json"));
  try {
    for (const p of parents) installBundle(join(stage, p, version), join(root, p, version), witness[p], attempt);
    attempt.retireMarkers();
    if (!sameFile(join(stage, "install.json"), pending)) throw new Error(`unexpected journal at ${pending}`);
    unlinkSync(pending);
  } catch (error) {
    attempt.rollback(error);
  } finally {
    attempt.close();
  }
  // Both releases are committed. A cleanup error must not tell the operator to retry the cut.
  try {
    cleanStage(root, stage, version);
  } catch (error) {
    if (!(error instanceof Error && "code" in error)) throw error;
    console.warn(`Both bundles are installed. Inspect the remaining staging folder ${stage}: ${error}`);
  }
}

function cleanStage(root: string, stage: string, version: string): void {
  for (const p of parents) {
    const source = join(stage, p, version);
    const target = join(root, p, version);
    for (const entry of readdirSync(source, { recursive: true, encoding: "utf8" }).sort().reverse()) {
      const a = join(source, entry);
      if (info(a)?.isDirectory()) rmdirSync(a);
      else if (sameFile(a, join(target, entry))) unlinkSync(a);
      else throw new Error(`unexpected staging file at ${a}`);
    }
    rmdirSync(source);
    rmdirSync(dirname(source));
  }
  unlinkSync(join(stage, "install.json"));
  rmdirSync(stage);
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
