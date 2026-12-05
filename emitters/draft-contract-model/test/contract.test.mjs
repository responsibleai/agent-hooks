// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { mkdir, mkdtemp, readdir, readFile, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import test from "node:test";
import { compile, createSourceFile, NodeHost } from "@typespec/compiler";
import { inspectDraftContracts, writeDraftContract } from "../dist/index.js";

const draft = resolve(import.meta.dirname, "../../../spec/draft");

async function graph() {
  const program = await compile(NodeHost, resolve(draft, "main.tsp"), { noEmit: true });
  assert.deepEqual(program.diagnostics, []);
  return inspectDraftContracts(program);
}

function modelField(declaration, wireName) {
  assert.equal(declaration?.kind, "model");
  const field = declaration.fields.find((item) => item.wireName === wireName);
  assert.ok(field, `Missing ${declaration.name}.${wireName}`);
  return field;
}

test("the draft graph reaches every published schema root and operation", async () => {
  const expected = (await readdir(resolve(draft, "schema/generated")))
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -5))
    .sort();
  const contract = await graph();
  assert.deepEqual(contract.roots, expected);
  const operations = contract.interfaces.flatMap(({ operations }) => operations);
  assert.equal(operations.length, 9);
  for (const { request, response } of operations) {
    assert.equal(request.kind, "ref");
    assert.equal(response.kind, "ref");
    assert.ok(expected.includes(request.name));
    assert.ok(expected.includes(response.name));
  }
});

test("closed candidate projections are not collapsed to open context payloads", async () => {
  const { declarations } = await graph();
  const byName = new Map(declarations.map((item) => [item.name, item]));
  const context = modelField(byName.get("PreToolCallContext"), "tool_call").type;
  const candidate = modelField(byName.get("PreToolCallRequest"), "tool_call").type;
  assert.equal(context.kind, "ref");
  assert.equal(candidate.kind, "ref");
  assert.notEqual(context.name, candidate.name);
  assert.deepEqual(byName.get(context.name).additional, { kind: "json" });
  assert.equal(byName.get(candidate.name).additional, null);
});

test("Surface preserves a uniquely optional literal discriminator", async () => {
  const { declarations } = await graph();
  const surface = declarations.find(({ name }) => name === "Surface");
  assert.equal(surface?.kind, "union");
  assert.equal(surface.tag.wireName, "buffered_output");
  assert.deepEqual(surface.tag.values, [
    { variant: "BufferedSurface", value: true, optional: true },
    { variant: "UnbufferedSurface", value: false, optional: false },
  ]);
});

test("a public union with two candidate discriminators is rejected", async () => {
  const entry = resolve(draft, "main.tsp");
  const source = `
    import "@typespec/json-schema";
    using TypeSpec.JsonSchema;
    namespace AgentHooks;
    model Left { tag: "left"; other: true; }
    model Right { tag: "right"; other: false; }
    @jsonSchema
    union Ambiguous { Left, Right }
  `;
  const program = await compile({
    ...NodeHost,
    readFile: (path) => resolve(path) === entry
      ? Promise.resolve(createSourceFile(source, path))
      : NodeHost.readFile(path),
  }, entry, { noEmit: true });
  assert.deepEqual(program.diagnostics, []);
  assert.throws(() => inspectDraftContracts(program), /Ambiguous: expected one unambiguous wire discriminator; found 2/);
});

test("the writer refuses unowned directories and removes stale files only from its own", async (t) => {
  const root = await realpath(await mkdtemp(resolve(tmpdir(), "draft-contract-writer-")));
  t.after(() => rm(root, { force: true, recursive: true }));
  const projectRoot = resolve(root, "spec/draft");
  const contracts = resolve(root, "sdk/go/contracts");
  const owned = resolve(contracts, "draft");
  const stale = resolve(owned, "stale.go");
  const sentinel = resolve(contracts, "handwritten.go");
  await mkdir(owned, { recursive: true });
  await writeFile(stale, "stale");
  await writeFile(sentinel, "handwritten");

  const program = { projectRoot, compilerOptions: {} };
  await assert.rejects(
    writeDraftContract({ program, emitterOutputDir: contracts }, "go", "contracts.go", "new"),
    /Refusing to replace unowned go draft contract output/,
  );
  assert.equal(await readFile(stale, "utf8"), "stale");

  await writeDraftContract({ program, emitterOutputDir: owned }, "go", "contracts.go", "new");
  assert.deepEqual(await readdir(owned), ["contracts.go"]);
  assert.equal(await readFile(sentinel, "utf8"), "handwritten");
});

test("the writer accepts a symlinked checkout root, not a symlinked output", async (t) => {
  const scratch = await realpath(await mkdtemp(resolve(tmpdir(), "draft-contract-link-")));
  t.after(() => rm(scratch, { force: true, recursive: true }));
  const root = resolve(scratch, "checkout");
  const alias = resolve(scratch, "alias");
  const contracts = resolve(root, "sdk/go/contracts");
  const elsewhere = resolve(scratch, "elsewhere");
  await mkdir(contracts, { recursive: true });
  await mkdir(elsewhere);
  await symlink(root, alias, "junction");

  const program = { projectRoot: resolve(alias, "spec/draft"), compilerOptions: {} };
  const context = { program, emitterOutputDir: resolve(alias, "sdk/go/contracts/draft") };
  await writeDraftContract(context, "go", "contracts.go", "new");
  assert.equal(await readFile(resolve(contracts, "draft/contracts.go"), "utf8"), "new");

  await rm(resolve(contracts, "draft"), { recursive: true });
  await symlink(elsewhere, resolve(contracts, "draft"), "junction");
  await assert.rejects(writeDraftContract(context, "go", "contracts.go", "unsafe"), /not a real directory/);
  assert.deepEqual(await readdir(elsewhere), []);
});
