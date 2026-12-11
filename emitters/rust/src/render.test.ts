// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import test from "node:test";
import type { EmitContext } from "@typespec/compiler";
import type { ContractGraph, Declaration } from "./contract.js";
import { assertOwnedTarget, hasGeneratedHeader } from "./emitter.js";
import { renderDraftContracts } from "./render.js";

const graph = (...declarations: readonly Declaration[]): ContractGraph =>
  ({ roots: declarations.map(({ name }) => name), declarations, interfaces: [] });

test("Alloy preserves non-empty struct layout and Serde uses the exact wire keys", () => {
  const source = renderDraftContracts(graph({
    kind: "model",
    name: "HookRequest",
    doc: "A hook request.\r\n}\u2028pub struct NotCode;",
    fields: [
      { wireName: "type", type: { kind: "string" }, optional: false, doc: "The hook type." },
      { wireName: "retryCount", type: { kind: "integer" }, optional: true },
    ],
    additional: { kind: "json" },
    prohibitedKeys: [],
  }));
  assert.match(source, /\/\/\/ A hook request\.\n\/\/\/ }\n\/\/\/ pub struct NotCode;/);
  const start = source.indexOf("pub struct HookRequest");
  assert.notEqual(start, -1);
  assert.equal(source.slice(start, source.indexOf("\n}", start) + 2), [
    "pub struct HookRequest {",
    "    pub retry_count: Option<Integer>,",
    "    /// The hook type.",
    "    pub type_: String,",
    "    /// Additional wire members, excluding the model's declared keys.",
    "    pub additional: BTreeMap<String, Json>,",
    "}",
  ].join("\n"));
  assert.match(source, /type_: object\.required\("type"\)\?/);
  assert.match(source, /retry_count: object\.optional\("retryCount"\)\?/);
});

test("Alloy keeps a long empty model braced so its codec can construct it", () => {
  const name = `Empty${"x".repeat(110)}`;
  const source = renderDraftContracts(graph({
    kind: "model", name, fields: [], additional: null, prohibitedKeys: [],
  }));
  assert.ok(source.includes(`pub struct ${name} {}`));
  assert.ok(source.includes("Ok(Self {})"));
});

function renderInterceptor(names: string[], doc?: string): string {
  return renderDraftContracts({
    ...graph(),
    interfaces: [{
      name: "Interceptor",
      doc,
      operations: names.map((name) => ({ name, request: { kind: "string" }, response: { kind: "string" } })),
    }],
  });
}

test("Interceptor docs render only when non-empty, without extra blank lines", () => {
  const trait = "pub trait Interceptor: InputHook {}";
  assert.ok(renderInterceptor(["input"], "Handles input.").includes(`}\n\n/// Handles input.\n${trait}`));
  for (const doc of ["", " \t\n"]) {
    assert.ok(renderInterceptor(["input"], doc).includes(`}\n\n${trait}`));
  }
});

test("an empty Interceptor trait breaks its braces only when its bounds wrap", () => {
  assert.ok(renderInterceptor(["input"]).includes("pub trait Interceptor: InputHook {}"));
  const long = "Input" + "x".repeat(75);
  assert.ok(renderInterceptor([long, "output"]).includes(
    `pub trait Interceptor:\n    ${long}Hook\n    + OutputHook\n{\n}`,
  ));
});

test("colliding Rust identifiers are rejected before code is generated", () => {
  const model: Declaration = {
    name: "HookRequest",
    kind: "model",
    additional: null,
    prohibitedKeys: [],
    fields: ["retry_count", "retryCount"].map((wireName) => ({
      wireName, type: { kind: "integer" }, optional: true,
    })),
  };
  assert.throws(() => renderDraftContracts(graph(model)), /colliding Rust field identifier/);
});

test("open value sets reject a member that would collide with the fallback variant", () => {
  assert.throws(() => renderDraftContracts(graph({
    kind: "enum", name: "Role", open: true, members: [{ name: "Other", value: "known" }],
  })), /colliding Rust enum member/);
});

test("assertOwnedTarget allows missing or generated mod.rs and rejects handwritten files", async () => {
  const missingHost = {
    readFile: async () => {
      const err = new Error("missing") as NodeJS.ErrnoException;
      err.code = "ENOENT";
      throw err;
    },
  } as unknown as EmitContext["program"]["host"];
  await assert.doesNotReject(() => assertOwnedTarget(missingHost, "/tmp/mod.rs"));

  const generatedText = "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/draft\npub mod x;\n";
  assert.equal(hasGeneratedHeader(generatedText), true);
  const ownedHost = {
    readFile: async () => ({ text: generatedText }),
  } as unknown as EmitContext["program"]["host"];
  await assert.doesNotReject(() => assertOwnedTarget(ownedHost, "/tmp/mod.rs"));

  for (const handwritten of [
    "// Copyright (c) Microsoft. All rights reserved.\n\npub mod draft;\n",
    "pub mod draft;\n// @generated later in file\n",
    "",
  ]) {
    assert.equal(hasGeneratedHeader(handwritten), false);
    const handwrittenHost = {
      readFile: async () => ({ text: handwritten }),
    } as unknown as EmitContext["program"]["host"];
    await assert.rejects(
      () => assertOwnedTarget(handwrittenHost, "/tmp/mod.rs"),
      /missing '\/\/ @generated' header/,
    );
  }
});
