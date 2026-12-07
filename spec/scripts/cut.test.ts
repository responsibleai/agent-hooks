// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync,
  renameSync, rmSync, rmdirSync, writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { test, type TestContext } from "node:test";
import { checkCut, project } from "./check-cut.ts";
import { cut } from "./cut.ts";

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

test("CLI reports the offending vector when invoked outside the repository", t => {
  const f = fixture(t);
  put(f.vector, "{}");
  const result = child(f.root);
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /AH-CTK-001.json: data must have required property/);
  f.untouched();
});

test("resume after process death without claiming replacements or changed staged files", t => {
  const f = fixture(t);
  const preload = join(f.root, "stop.mjs");
  put(preload, `import fs from 'node:fs'; import {syncBuiltinESMExports} from 'node:module';
    const link = fs.linkSync;
    fs.linkSync = (a,b) => { link(a,b); if (b === ${JSON.stringify(join(f.spec, releaseDoc))}) process.exit(37); };
    syncBuiltinESMExports();`);
  const result = child(f.root, preload);
  assert.equal(result.status, 37, result.stderr);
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
  put(doc, "my edits");
  assert.throws(f.retry, /staged files have changed/);
  assert.equal(text(doc), "my edits");
  put(doc, original);
  const foreign = join(f.spec, "my-notes");
  put(foreign, "keep me");
  assert.throws(f.retry, /unexpected file/);
  assert.equal(text(foreign), "keep me");
  rmSync(foreign);
  mkdirSync(f.suite);
  assert.throws(f.retry, /refusing recovery/);
  rmdirSync(f.suite);
  f.retry();
  checkCut("0.8", f.root);
  assert(!readdirSync(f.root).some(n => n.startsWith(".cut-")));
});
