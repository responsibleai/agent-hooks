// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import path from "node:path";
import { test } from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

const root = path.resolve(import.meta.dirname, "..", "..");
const schemaDir = path.join(root, "spec", "draft", "schema", "generated");
const vectorPath = path.join(root, "conformance", "schema", "generated", "vectors.schema.json");
const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
for (const name of await readdir(schemaDir)) {
  if (name.endsWith(".json")) {
    ajv.addSchema(JSON.parse(await readFile(path.join(schemaDir, name), "utf8")));
  }
}
const vectorSchema = JSON.parse(await readFile(vectorPath, "utf8"));
ajv.addSchema(vectorSchema);

function validator(fragment = "") {
  const validate = ajv.getSchema(vectorSchema.$id + fragment);
  assert.ok(validate, fragment);
  return validate;
}

function expectValidity(validate, value, expected, message) {
  const valid = validate(value);
  assert.equal(valid, expected, `${message}: ${JSON.stringify(validate.errors)}`);
}

test("unmarked scripted returns must match each hook's response schema", () => {
  const validate = validator("#/$defs/InterceptorRule");
  const points = [
    "agent_startup",
    "input",
    "pre_model_call",
    "post_model_call",
    "pre_tool_call",
    "post_tool_call",
    "output",
    "agent_shutdown",
  ];
  for (const at of points) {
    const valid = { at, return: { verdict: { decision: "allow" } } };
    const invalid = { at, return: { verdict: { decision: "transform" } } };
    expectValidity(validate, valid, true, `${at}: unmarked valid response`);
    expectValidity(validate, {
      at,
      return: { ...valid.return, extensions: { example_policy: { receipt: "checked" } } },
    }, true, `${at}: response extensions`);
    expectValidity(validate, { ...valid, return_invalid: false }, true, `${at}: valid, false marker`);
    expectValidity(validate, { ...valid, return_invalid: true }, true, `${at}: marker does not require an invalid response`);
    expectValidity(validate, invalid, false, `${at}: unmarked invalid response`);
    expectValidity(validate, { at, return: { verdict: { decision: "allow" }, extra: true } }, false, `${at}: unmarked unknown envelope member`);
    expectValidity(validate, { at, return: {} }, false, `${at}: unmarked response without verdict`);
    expectValidity(validate, { ...invalid, return_invalid: false }, false, `${at}: invalid, false marker`);
    expectValidity(validate, { ...invalid, return_invalid: true }, true, `${at}: invalid, true marker`);
    expectValidity(validate, { at, fault: "raise" }, true, `${at}: fault without return`);
    expectValidity(validate, { at, fault: "raise", return_invalid: false }, false, `${at}: marker without return`);
  }

  const transform = {
    verdict: { decision: "transform", transform: { args: { query: "example" } } },
  };
  expectValidity(validate, { at: "pre_tool_call", return: transform }, true, "pre-tool transform");
  expectValidity(validate, { at: "input", return: transform }, false, "cross-hook transform");
  expectValidity(validate, { at: "input", return: transform, return_invalid: true }, true, "marked cross-hook transform");
  expectValidity(validate, { at: "agent_startup", return: transform, return_invalid: true }, true, "marked startup transform");
  expectValidity(validate, {
    at: "pre_tool_call",
    return: { verdict: { decision: "allow" }, extra: true },
    return_invalid: true,
  }, true, "marked unknown envelope member");
  expectValidity(validate, { at: "input", return: "invalid", return_invalid: true }, false, "response must be an object");
});

test("each transform is accepted only at its matching hook", async () => {
  const validate = validator("#/$defs/InterceptorRule");
  const transforms = [
    ["input", "InputHookResponse"],
    ["pre_model_call", "PreModelHookResponse"],
    ["post_model_call", "PostModelHookResponse"],
    ["pre_tool_call", "PreToolHookResponse"],
    ["post_tool_call", "PostToolHookResponse"],
    ["output", "OutputHookResponse"],
  ];
  const points = ["agent_startup", ...transforms.map(([at]) => at), "agent_shutdown"];
  for (const [hook, schema] of transforms) {
    const example = path.join(root, "spec", "draft", "schema", "examples", schema, "transform.json");
    const response = JSON.parse(await readFile(example, "utf8"));
    for (const at of points) {
      const rule = { at, return: response };
      expectValidity(validate, rule, at === hook, `${hook} transform at ${at}`);
      expectValidity(validate, { ...rule, return_invalid: true }, true, `${hook} marked at ${at}`);
    }
  }
});

test("unmarked approval verdicts must be allow or deny", () => {
  const validate = validator("#/$defs/ApprovalRule");
  for (const decision of ["allow", "deny"]) {
    const resolve = { outcome: "approve", verdict: { decision } };
    expectValidity(validate, { resolve }, true, `${decision}: valid unmarked verdict`);
    expectValidity(validate, { resolve: { ...resolve, verdict_invalid: true } }, true, `${decision}: marker does not require an invalid verdict`);
  }
  const resolve = {
    outcome: "approve",
    verdict: { decision: "transform", transform: { args: {} } },
  };
  expectValidity(validate, { resolve }, false, "unmarked transform verdict");
  expectValidity(validate, { resolve: { outcome: "approve", verdict: { decision: "allow", extra: true } } }, false, "unmarked unknown verdict member");
  expectValidity(validate, { resolve: { ...resolve, verdict_invalid: false } }, false, "false marker");
  expectValidity(validate, { resolve: { ...resolve, verdict_invalid: true } }, true, "marked transform verdict");
  expectValidity(validate, { resolve: { outcome: "unresolved", verdict_invalid: true } }, false, "missing verdict");
  expectValidity(validate, { resolve: { outcome: "unresolved", verdict_invalid: false } }, true, "false marker without verdict");
  expectValidity(validate, { resolve: { outcome: "approve", verdict: "invalid", verdict_invalid: true } }, false, "verdict must be an object");
});

test("draft vectors use dotted request paths for approval redaction", () => {
  const validate = validator();
  const vector = {
    id: "AH-CTK-001",
    title: "redaction path",
    spec_clause: "§9",
    introduced_in: "draft",
    scenario: { input: { content: "hello", role: "user" } },
    interceptor_script: [{ at: "input", return: { verdict: { decision: "allow" } } }],
    expect: { interceptions: [], run_outcome: "completed" },
  };
  for (const redaction of ["tool_call.args.amount", "tool_call.args.items[0].name"]) {
    expectValidity(validate, { ...vector, redact_for_approval: [redaction] }, true, redaction);
  }
  for (const redaction of ["$target.args.amount", "tool_call..amount", "tool_call.args[-1]"]) {
    expectValidity(validate, { ...vector, redact_for_approval: [redaction] }, false, redaction);
  }
});

test("every vector names a known introduced_in version", () => {
  const validate = validator();
  const vector = {
    id: "AH-CTK-001",
    title: "introduced_in",
    spec_clause: "§13.2",
    scenario: { input: { content: "hello", role: "user" } },
    interceptor_script: [{ at: "input", return: { verdict: { decision: "allow" } } }],
    expect: { interceptions: [], run_outcome: "completed" },
  };
  expectValidity(validate, vector, false, "missing introduced_in");
  for (const version of ["0.1", "draft"]) {
    expectValidity(validate, { ...vector, introduced_in: version }, true, version);
  }
  for (const version of ["", "0.2", "Draft", null]) {
    expectValidity(validate, { ...vector, introduced_in: version }, false, String(version));
  }
});

// A harness under a released version runs every selected vector unless it is
// marked draft, so a vector absent from every released bundle must say so.
test("introduced_in matches the released bundles", async () => {
  const conformance = path.join(root, "conformance");
  const released = new Map();
  for (const entry of await readdir(conformance, { withFileTypes: true })) {
    if (!entry.isDirectory() || !/^\d+\.\d+$/.test(entry.name)) continue;
    const dir = path.join(conformance, entry.name, "vectors");
    const ids = new Set();
    for (const name of await readdir(dir)) {
      if (name.endsWith(".json")) ids.add(JSON.parse(await readFile(path.join(dir, name), "utf8")).id);
    }
    released.set(entry.name, ids);
  }
  assert.ok(released.size > 0, "no released conformance bundles found");
  const dir = path.join(conformance, "draft", "vectors");
  for (const name of (await readdir(dir)).filter((n) => /^AH-CTK-.*\.json$/.test(n))) {
    const { id, introduced_in: since } = JSON.parse(await readFile(path.join(dir, name), "utf8"));
    if (since === "draft") {
      for (const [version, ids] of released) {
        assert.ok(!ids.has(id), `${name}: marked draft but ships in ${version}`);
      }
    } else {
      assert.ok(released.get(since)?.has(id), `${name}: introduced_in ${since} but not in that released bundle`);
    }
  }
});