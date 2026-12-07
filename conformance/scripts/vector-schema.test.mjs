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

test("a model invocation count can pin the action without pinning the run outcome", async () => {
  const vector = JSON.parse(await readFile(path.join(root,
    "conformance/draft/vectors/AH-CTK-162-typed-deny-pre-model.json"), "utf8"));
  const validate = validator();
  expectValidity(validate, vector, true, "pre-model deny");
  vector.capabilities = vector.capabilities.filter(c => c !== "model_invocation_count");
  expectValidity(validate, vector, false, "unsupported observation could be ignored");
  vector.capabilities.push("model_invocation_count");
  vector.expect.run_outcome_by_posture = {
    posture: "tool_seam_host_error", outcomes: { continue: "completed", terminate: "blocked" },
  };
  expectValidity(validate, vector, false, "posture still needs a default outcome");
  delete vector.expect.run_outcome_by_posture;
  vector.expect.model_invocation_count = -1;
  expectValidity(validate, vector, false, "negative count");
  delete vector.expect.model_invocation_count;
  expectValidity(validate, vector, false, "neither count nor outcome");
  vector.expect.run_outcome = "blocked";
  expectValidity(validate, vector, true, "ordinary outcome");
});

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
    expectValidity(validate, { at, return: { verdict: { decision: "allow" }, extra: true } }, true, `${at}: unmarked unknown envelope member (§4.5)`);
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
  expectValidity(validate, { resolve: { outcome: "approve", verdict: { decision: "allow", extra: true } } }, true, "unmarked unknown verdict member (§4.5)");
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
  // The enum grows at each release, so accept whatever it lists today.
  const versions = vectorSchema.$defs.IntroducedIn.enum;
  assert.ok(versions.includes("draft"), "IntroducedIn must list draft");
  for (const version of versions) {
    assert.match(version, /^(draft|(0|[1-9]\d*)\.(0|[1-9]\d*))$/);
    expectValidity(validate, { ...vector, introduced_in: version }, true, version);
  }
  for (const version of ["", "Draft", "v0.1", "0.1.0", 0.1, null]) {
    expectValidity(validate, { ...vector, introduced_in: version }, false, String(version));
  }
});

// The cutter stamps the release version into each numbered copy, so every
// vector in the draft working set stays marked draft.
test("every draft vector is marked introduced_in draft", async () => {
  const dir = path.join(root, "conformance", "draft", "vectors");
  const names = (await readdir(dir)).filter((n) => /^AH-CTK-.*\.json$/.test(n));
  assert.ok(names.length > 0, "no draft vectors found");
  for (const name of names) {
    const { introduced_in: since } = JSON.parse(await readFile(path.join(dir, name), "utf8"));
    assert.equal(since, "draft", `${name}: introduced_in must be draft`);
  }
});
