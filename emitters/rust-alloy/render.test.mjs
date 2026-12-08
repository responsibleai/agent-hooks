// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import test from "node:test";

import { renderRustStructs } from "./render.mts";

test("Rust Alloy renders public fields, docs, and escaped Rust keywords", () => {
  const source = renderRustStructs([{
    name: "hook_request",
    doc: "A hook request.",
    fields: [
      { name: "type", type: "String", doc: "The request type." },
      { name: "retryCount", type: "Option<u64>" },
    ],
  }]);

  assert.equal(source, [
    "/// A hook request.",
    "#[derive(Clone, Debug)]",
    "pub struct HookRequest {",
    "    /// The request type.",
    "    pub r#type: String,",
    "    pub retry_count: Option<u64>,",
    "}",
    "",
  ].join("\n"));
});

test("an empty struct with a long name keeps its braces inline", () => {
  const name = `Empty${"x".repeat(110)}`;
  const source = renderRustStructs([{ name, doc: "An empty model.", fields: [] }]);
  assert.equal(source, `/// An empty model.\n#[derive(Clone, Debug)]\npub struct ${name} {}\n`);
});
