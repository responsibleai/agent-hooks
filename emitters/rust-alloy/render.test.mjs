// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import test from "node:test";
import { renderDraftContracts } from "./render.mts";

const graph = (...declarations) => ({ roots: declarations.map(({ name }) => name), declarations, interfaces: [] });

test("Alloy fields and Serde use the same Rust identifier, with the exact wire key", () => {
  const source = renderDraftContracts(graph({
    kind: "model",
    name: "HookRequest",
    doc: "A hook request.\r\n}\u2028pub struct NotCode;",
    fields: [
      { wireName: "type", type: { kind: "string" }, optional: false },
      { wireName: "retryCount", type: { kind: "integer" }, optional: true },
    ],
    additional: null,
  }));
  assert.match(source, /\/\/\/ A hook request\.\n\/\/\/ }\n\/\/\/ pub struct NotCode;/);
  assert.match(source, /pub type_: String,/);
  assert.match(source, /type_: object\.required\("type"\)\?/);
  assert.match(source, /pub retry_count: Option<Integer>,/);
  assert.match(source, /retry_count: object\.optional\("retryCount"\)\?/);
});

test("Alloy keeps a long empty model braced so its codec can construct it", () => {
  const name = `Empty${"x".repeat(110)}`;
  const source = renderDraftContracts(graph({ kind: "model", name, fields: [], additional: null }));
  assert.ok(source.includes(`pub struct ${name} {}`));
  assert.ok(source.includes("Ok(Self {})"));
});

test("colliding Rust identifiers are rejected before code is generated", () => {
  const model = {
    name: "HookRequest",
    kind: "model",
    additional: null,
    fields: ["retry_count", "retryCount"].map((wireName) => ({
      wireName, type: { kind: "integer" }, optional: true,
    })),
  };
  assert.throws(() => renderDraftContracts(graph(model)), /colliding Rust field identifier/);
});
