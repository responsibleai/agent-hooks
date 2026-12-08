// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import {
  existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync,
  renameSync, rmSync, rmdirSync, writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { test, type TestContext } from "node:test";
import { checkCut, project } from "./check-cut.ts";
import { cut } from "./cut.ts";
import { introducedInErrors } from "../../conformance/scripts/introduced-in.mjs";

const date = "2026-12-07";
const release = "0.8";
const releaseDoc = `AGENT-HOOKS-${release}.md`;
const text = (p: string) => readFileSync(p, "utf8");
const put = (p: string, value: string) => {
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, value);
};
const draft = "# Agent Hooks Specification — Draft\n\n> **Draft:** Working copy.\n> Second line.\n\n" +
  "> **Status:** Draft · **Version:** `DRAFT` · **Date:** 2026-11-03\n" +
  "See spec/draft/package.json and spec/draft/schema/ for agent-hooks/draft.\n";

function fixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), "cut-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const doc = join(root, "spec/draft/AGENT-HOOKS-DRAFT.md");
  put(doc, draft);
  put(join(root, "spec/draft/package.json"), "{}");
  put(join(root, "spec/draft/node_modules/test"), "");
  const id = project + "draft/x";
  put(join(root, "spec/draft/schema/generated/x.json"), JSON.stringify({ $id: id }));
  const grammar = {
    $id: project + "draft/conformance/vectors.schema.json",
    type: "object",
    required: ["payload"],
    properties: { payload: { $ref: id }, introduced_in: { $ref: "#/$defs/Version" } },
    $defs: { Version: { enum: ["draft", "0.1"] } },
  };
  const schema = join(root, "conformance/draft/vectors.schema.json");
  put(schema, JSON.stringify(grammar));
  const vector = join(root, "conformance/draft/vectors/AH-CTK-001.json");
  put(vector, '{"payload":"draft","introduced_in":"draft"}');
  mkdirSync(join(root, "spec/0.1"));
  const retry = () => cut(root, "0.8", date);
  const spec = join(root, "spec/0.8"), suite = join(root, "conformance/0.8");
  function untouched() {
    assert(!existsSync(spec) && !existsSync(suite));
    assert(!readdirSync(root).some(n => n.startsWith(".cut-")));
  }
  return { root, doc, schema, vector, grammar, retry, spec, suite, untouched };
}

test("freeze both bundles and relabel only the release fields, including invalid declarations", t => {
  const f = fixture(t);
  for (const [i, spec] of ["agent-hooks/draft", "agent-hooks/9.0", undefined].entries()) {
    put(join(dirname(f.vector), `AH-CTK-00${i + 2}.json`), JSON.stringify({
      host_declaration_invalid: true, host_declaration: { spec, policy: "agent-hooks/draft" },
      payload: { spec: "agent-hooks/draft" }, ...(i === 0 ? { introduced_in: "0.1" } : {}),
    }));
  }
  put(f.vector, '{"payload":{"n":18446744073709551616},"introduced_in":"draft"}');
  f.retry();
  assert.equal(text(f.doc), draft);
  assert(!existsSync(join(f.spec, "AGENT-HOOKS-DRAFT.md")));
  assert.equal(text(join(f.spec, releaseDoc)),
    "# Agent Hooks Specification — Version 0.8\n\n> **Status:** Released · **Version:** `0.8` · **Date:** " +
    date + "\nSee spec/draft/package.json and spec/0.8/schema/ for agent-hooks/0.8.\n");
  for (const file of ["package.json", "node_modules"]) assert(!existsSync(join(f.spec, file)));
  assert.equal(JSON.parse(text(f.vector)).introduced_in, "draft");
  const body = text(join(f.suite, "vectors/AH-CTK-001.json"));
  assert.match(body, /18446744073709551616/);
  assert.equal(JSON.parse(body).introduced_in, "0.8");
  for (const file of readdirSync(dirname(f.vector)).filter(name => name !== "AH-CTK-001.json")) {
    const expected = JSON.parse(text(join(dirname(f.vector), file)));
    if (expected.host_declaration.spec === "agent-hooks/draft") expected.host_declaration.spec = "agent-hooks/0.8";
    assert.deepEqual(JSON.parse(text(join(f.suite, "vectors", file))), expected);
  }
  checkCut("0.8", f.root); // A second invocation must not share an AJV registry.
  assert.throws(f.retry, /immutable/);
});

test("the conformance introduced_in check accepts a fresh cut and still rejects a false release marker", t => {
  const f = fixture(t);
  const vectors = dirname(f.vector);
  put(join(vectors, "AH-CTK-002.json"), '{"payload":"draft","introduced_in":"0.1"}');
  put(join(f.root, "conformance/0.1/vectors/AH-CTK-002.json"), '{"payload":"draft"}');
  const conformance = join(f.root, "conformance");
  assert.deepEqual(introducedInErrors(conformance), []);
  f.retry();
  assert.equal(JSON.parse(text(f.vector)).introduced_in, "draft");
  assert.deepEqual(introducedInErrors(conformance), []);
  put(join(vectors, "AH-CTK-003.json"), '{"payload":"draft","introduced_in":"0.8"}');
  assert.deepEqual(introducedInErrors(conformance),
    ["AH-CTK-003.json: introduced_in 0.8 but first ships in no released bundle"]);
});

test("the conformance introduced_in check rejects a second cut of a vector still marked draft", t => {
  const f = fixture(t);
  const conformance = join(f.root, "conformance");
  f.retry();
  cut(f.root, "0.9", date);
  assert.equal(JSON.parse(text(join(f.root, "conformance/0.9/vectors/AH-CTK-001.json"))).introduced_in, "0.9");
  assert.deepEqual(introducedInErrors(conformance), [
    "AH-CTK-001.json: marked draft but already ships in 0.8; mark it 0.8 before cutting 0.9",
    "AH-CTK-001.json: 0.9 ships it as introduced_in 0.9, but it first ships in 0.8",
  ]);
});

test("the conformance introduced_in check accepts a second cut after the draft source is marked", t => {
  const f = fixture(t);
  const conformance = join(f.root, "conformance");
  f.retry();
  put(f.schema, JSON.stringify({ ...f.grammar, $defs: { Version: { enum: ["draft", "0.1", "0.8"] } } }));
  put(f.vector, '{"payload":"draft","introduced_in":"0.8"}');
  cut(f.root, "0.9", date);
  assert.equal(JSON.parse(text(join(f.root, "conformance/0.9/vectors/AH-CTK-001.json"))).introduced_in, "0.8");
  assert.deepEqual(introducedInErrors(conformance), []);
});

test("reject malformed inputs before publishing or leaving scratch files", t => {
  const f = fixture(t);
  for (const v of ["draft", "0.١", "0.2.0", "02.1"]) assert.throws(() => cut(f.root, v, date), /MAJOR.MINOR/);
  for (const d of ["2026-2-01", "2026-02-29", "0000-01-01"]) assert.throws(() => cut(f.root, "0.8", d), /calendar date/);
  for (const replace of ["Draft\n", "**Draft:**", "**Status:**"]) {
    put(f.doc, draft.replace(replace, "wrong"));
    assert.throws(f.retry, /draft title/);
    f.untouched();
  }
  put(f.doc, draft);
  for (const [p, value] of [
    [f.schema, "{"], [f.schema, JSON.stringify({ ...f.grammar, type: "typo" })],
    [f.schema, JSON.stringify({ ...f.grammar, $id: project + "v0.1/x" })],
    [f.schema, JSON.stringify(f.grammar).replace("draft/x", "draft/missing")],
    [f.schema, JSON.stringify({ ...f.grammar, $defs: { ...f.grammar.$defs, unused: { $ref: "#/missing" } } })],
    [f.vector, '{"payload":0,"introduced_in":"0.7"}'], [f.vector, '{"payload":0,"host_declaration":{"spec":"x"}}'],
    [f.vector, "[]"], [f.vector, "{}"],
  ]) {
    const saved = text(p);
    put(p, value);
    assert.throws(f.retry);
    f.untouched();
    put(p, saved);
  }
  rmSync(f.schema);
  assert.throws(f.retry, /one draft vector grammar/);
  f.untouched();
  mkdirSync(f.suite);
  const original = lstatSync(f.suite);
  assert.throws(f.retry, /immutable/);
  assert.equal(lstatSync(f.suite).ino, original.ino);
});

test("resolve relative resources in their own scope, including unused definitions", t => {
  const f = fixture(t);
  const nested = { $id: "sub/resource", $defs: { inner: { $id: "../../../v0.1/old", type: "string" } } };
  const grammar = { ...f.grammar, $defs: { ...f.grammar.$defs, nested },
    examples: [{ $id: project + "v0.1/old" }] };
  put(f.schema, JSON.stringify(grammar));
  assert.throws(f.retry, /expected a reference or identifier/);
  f.untouched();
  nested.$defs.inner.$id = "leaf";
  grammar.properties.payload.$ref = "sub/leaf";
  put(f.schema, JSON.stringify(grammar));
  f.retry();
  put(join(f.suite, "vectors/AH-CTK-001.json"), '{"payload":1}');
  assert.throws(() => checkCut("0.8", f.root), /AH-CTK-001.*string/);
});

function child(root: string, preload?: string) {
  return spawnSync(process.execPath, [...(preload ? ["--import", preload] : []),
    "--import", import.meta.resolve("tsx"), resolve(import.meta.dirname, "cut.ts"),
    "0.8", "--root", root, "--date", date], { cwd: root, encoding: "utf8" });
}

function stopAfterCopy(root: string, ...paths: string[]) {
  const preload = join(root, "stop.mjs");
  put(preload, `import fs from 'node:fs'; import {syncBuiltinESMExports} from 'node:module';
    const copy = fs.copyFileSync;
    let stop = false;
    fs.copyFileSync = (a,b,flags) => { copy(a,b,flags); stop = ${JSON.stringify(paths)}.includes(b); };
    const append = fs.appendFileSync;
    fs.appendFileSync = (...args) => { append(...args); if (stop) process.exit(37); };
    syncBuiltinESMExports();`);
  const result = child(root, preload);
  assert.equal(result.status, 37, result.stderr);
}

test("the documented CLI cuts CRLF markdown without editing the draft", t => {
  const f = fixture(t);
  const crlf = draft.replaceAll("\n", "\r\n");
  put(f.doc, crlf);
  put(join(dirname(f.doc), "unchanged.md"), "keep these bytes\r\n");
  put(join(dirname(f.doc), "link.md"), "See spec/draft/schema/\r\n");
  const result = spawnSync("pnpm", ["--dir", import.meta.dirname, "run", "cut",
    release, "--root", f.root, "--date", date], { cwd: f.root, encoding: "utf8" });
  assert.equal(result.status, 0, result.error?.message ?? result.stderr);
  assert.equal(text(f.doc), crlf);
  assert.equal(text(join(f.spec, releaseDoc)),
    "# Agent Hooks Specification — Version 0.8\n\n> **Status:** Released · **Version:** `0.8` · **Date:** " +
    date + "\nSee spec/draft/package.json and spec/0.8/schema/ for agent-hooks/0.8.\n");
  assert.equal(text(join(f.spec, "unchanged.md")), "keep these bytes\r\n");
  assert.equal(text(join(f.spec, "link.md")), "See spec/0.8/schema/\n");
});

function failCopy(t: TestContext, root: string, path: string, retry: () => void, interrupt?: () => void) {
  const copy = fs.copyFileSync;
  const fault = t.mock.method(fs, "copyFileSync", (a: string, b: string, flags: number) => {
    if (b === join(root, path)) {
      interrupt?.();
      throw new Error("simulated copy failure");
    }
    copy(a, b, flags);
  });
  syncBuiltinESMExports();
  try {
    assert.throws(retry, /simulated copy failure/);
  } finally {
    fault.mock.restore();
    syncBuiltinESMExports();
  }
}

test("roll back copies and directories created by a failed install, then retry", t => {
  for (const path of [`spec/0.8/${releaseDoc}`, "spec/0.8/schema/generated/x.json",
    "conformance/0.8/vectors.schema.json", "conformance/0.8/vectors/AH-CTK-001.json"]) {
    const f = fixture(t);
    failCopy(t, f.root, path, f.retry);
    assert(!existsSync(f.spec), path);
    assert(!existsSync(f.suite), path);
    f.retry();
    checkCut(release, f.root);
    assert(!readdirSync(f.root).some(n => n.startsWith(".cut-")));
  }
});

test("rollback leaves an operator's file and replacement empty directory alone", t => {
  const f = fixture(t);
  const doc = join(f.spec, releaseDoc);
  let replacement: number | undefined;
  failCopy(t, f.root, "conformance/0.8/vectors.schema.json", f.retry, () => {
    fs.unlinkSync(doc);
    put(doc, "operator copy");
    renameSync(f.suite, join(f.root, "saved-suite"));
    mkdirSync(f.suite);
    replacement = lstatSync(f.suite).ino;
  });
  assert.equal(text(doc), "operator copy");
  assert.deepEqual(readdirSync(f.spec).filter(n => n !== ".cut-owner"), [releaseDoc]);
  assert.deepEqual(readdirSync(f.suite), []);
  assert.equal(lstatSync(f.suite).ino, replacement);
  assert.throws(f.retry, /refusing recovery/);
});

test("the pending journal still permits a retry if committing the install fails", t => {
  const f = fixture(t);
  const pending = join(f.root, ".cut-0.8.pending");
  const unlink = fs.unlinkSync;
  const fault = t.mock.method(fs, "unlinkSync", (path: string) => {
    if (path === pending) throw new Error("cannot retire journal");
    unlink(path);
  });
  syncBuiltinESMExports();
  try {
    assert.throws(f.retry, /cannot retire journal/);
  } finally {
    fault.mock.restore();
    syncBuiltinESMExports();
  }
  assert(existsSync(pending) && !existsSync(f.spec) && !existsSync(f.suite));
  f.retry();
  checkCut(release, f.root);
});

test("CLI reports the offending vector when invoked outside the repository", t => {
  const f = fixture(t);
  put(f.vector, "{}");
  const result = child(f.root);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /AH-CTK-001.json: data must have required property/);
  f.untouched();
});

test("resume after process death without claiming replacements or changed output files", t => {
  const f = fixture(t);
  stopAfterCopy(f.root, join(f.spec, releaseDoc));
  assert(existsSync(f.spec) && !existsSync(f.suite));
  assert.throws(() => cut(f.root, "0.8", "2026-12-08"), /not the pending cut/);
  const saved = join(f.root, "saved");
  renameSync(f.spec, saved);
  mkdirSync(f.spec);
  assert.throws(f.retry, /refusing recovery/);
  assert.deepEqual(readdirSync(f.spec), []);
  rmdirSync(f.spec);
  renameSync(saved, f.spec);
  const doc = join(f.spec, releaseDoc);
  const original = text(doc);
  const inode = lstatSync(doc).ino;
  failCopy(t, f.root, "conformance/0.8/vectors.schema.json", f.retry);
  assert.equal(lstatSync(doc).ino, inode);
  assert.deepEqual(readdirSync(f.spec).filter(n => n !== ".cut-owner"), [releaseDoc]);
  assert(!existsSync(f.suite));
  put(doc, "my edits");
  assert.throws(f.retry, /refusing recovery/);
  assert.equal(text(doc), "my edits");
  put(doc, original);
  const foreign = join(f.spec, "my-notes");
  put(foreign, "keep me");
  assert.throws(f.retry, /refusing recovery/);
  assert.equal(text(foreign), "keep me");
  rmSync(foreign);
  mkdirSync(f.suite);
  assert.throws(f.retry, /refusing recovery/);
  rmdirSync(f.suite);
  f.retry();
  checkCut("0.8", f.root);
  assert(!readdirSync(f.root).some(n => n.startsWith(".cut-")));
});

test("resume an owned subtree but refuse a replacement holding all the original entries", t => {
  const f = fixture(t);
  const folder = "appendices/nested";
  const files = ["a.md", "b.md"];
  for (const name of files) put(join(dirname(f.doc), folder, name), name);
  const nested = join(f.spec, folder);
  stopAfterCopy(f.root, ...files.map(name => join(nested, name)));
  assert.equal(files.filter(name => existsSync(join(nested, name))).length, 1);
  assert(!existsSync(f.suite));
  const saved = join(f.root, "saved");
  renameSync(nested, saved);
  mkdirSync(nested);
  // Even transferring every entry (including the genuine marker) doesn't transfer the directory.
  for (const name of readdirSync(saved)) renameSync(join(saved, name), join(nested, name));
  const names = readdirSync(nested);
  const before = lstatSync(nested, { bigint: true });
  assert.throws(f.retry, /refusing recovery.*move it outside the numbered folders/);
  const after = lstatSync(nested, { bigint: true });
  assert.equal(after.ino, before.ino);
  assert.equal(after.ctimeNs, before.ctimeNs);
  assert.deepEqual(readdirSync(nested), names);
  for (const name of names) renameSync(join(nested, name), join(saved, name));
  assert(!existsSync(f.suite));
  rmdirSync(nested);
  renameSync(saved, nested);
  f.retry();
  for (const name of files) assert.equal(text(join(nested, name)), name);
  for (const bundle of [f.spec, f.suite]) {
    assert(!readdirSync(bundle, { recursive: true, encoding: "utf8" }).some(p => p.includes(".cut-owner")));
  }
  checkCut(release, f.root);
});

test("a stop during marker removal names the folder to move aside", t => {
  const f = fixture(t);
  const dir = f.spec;
  const preload = join(f.root, "stop.mjs");
  put(preload, `import fs from 'node:fs'; import {syncBuiltinESMExports} from 'node:module';
    const unlink = fs.unlinkSync;
    fs.unlinkSync = p => { unlink(p); if (p === ${JSON.stringify(join(dir, ".cut-owner"))}) process.exit(37); };
    syncBuiltinESMExports();`);
  const result = child(f.root, preload);
  assert.equal(result.status, 37, result.stderr);
  assert.throws(f.retry, e => e instanceof Error && e.message.includes(dir + "; refusing recovery"));
  const saved = join(f.root, "saved");
  renameSync(dir, saved);
  f.retry();
  const published = join(dir, releaseDoc), backup = join(saved, releaseDoc);
  const bytes = text(published);
  put(backup, "operator edits");
  assert.equal(text(published), bytes);
  put(published, "independent numbered copy");
  assert.equal(text(backup), "operator edits");
  put(published, bytes);
  checkCut(release, f.root);
});

test("preflight refuses a replaced second bundle before rebuilding the first", t => {
  const f = fixture(t);
  stopAfterCopy(f.root, join(f.suite, "vectors.schema.json"));
  renameSync(f.spec, join(f.root, "saved-spec"));
  const saved = join(f.root, "saved-suite");
  renameSync(f.suite, saved);
  mkdirSync(f.suite);
  for (const name of readdirSync(saved)) renameSync(join(saved, name), join(f.suite, name));
  put(join(f.suite, "keep"), "operator data");
  const parent = lstatSync(dirname(f.spec), { bigint: true });
  const result = child(f.root);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /refusing recovery/);
  assert.equal(lstatSync(dirname(f.spec), { bigint: true }).ctimeNs, parent.ctimeNs);
  assert(!existsSync(f.spec));
  assert.equal(text(join(f.suite, "keep")), "operator data");
  assert(existsSync(join(f.suite, ".cut-owner")));
});

test("a copy interrupted before its ownership record needs inspection", t => {
  const f = fixture(t), preload = join(f.root, "stop.mjs");
  const path = join(f.spec, releaseDoc);
  put(preload, `import fs from 'node:fs'; import {syncBuiltinESMExports} from 'node:module';
    const copy = fs.copyFileSync;
    fs.copyFileSync = (...args) => { copy(...args); if (args[1] === ${JSON.stringify(path)}) process.exit(37); };
    syncBuiltinESMExports();`);
  assert.equal(child(f.root, preload).status, 37);
  const bytes = text(path);
  assert.throws(f.retry, /refusing recovery/);
  assert.equal(text(path), bytes);
  renameSync(path, join(f.root, "saved.md"));
  f.retry();
  checkCut(release, f.root);
});

test("a replacement staging tree cannot inherit ownership from the journal", t => {
  const f = fixture(t);
  stopAfterCopy(f.root, join(f.spec, releaseDoc));
  const stage = join(f.root, readdirSync(f.root).find(n => n.startsWith(".cut-stage-"))!);
  const saved = join(f.root, "saved-stage");
  renameSync(stage, saved);
  mkdirSync(stage);
  for (const name of readdirSync(saved)) renameSync(join(saved, name), join(stage, name));
  const before = lstatSync(stage, { bigint: true });
  assert.throws(f.retry, /staged files or directories have changed/);
  assert.equal(lstatSync(stage, { bigint: true }).ctimeNs, before.ctimeNs);
  assert(!existsSync(f.suite));
});
