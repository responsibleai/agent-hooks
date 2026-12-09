// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { test } from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

const root = new URL("../draft/schema/", import.meta.url);
const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
const schemas = new Map();
for (const name of await readdir(new URL("generated/", root))) {
  if (!name.endsWith(".json")) continue;
  const schema = JSON.parse(await readFile(new URL(`generated/${name}`, root), "utf8"));
  ajv.addSchema(schema);
  schemas.set(name, schema.$id);
}
for (const id of schemas.values()) {
  assert.ok(ajv.getSchema(id), `schema must compile: ${id}`);
}

// Schema-level openness cases with no conformance-vector equivalent. Behaviour
// that every SDK must implement is in conformance/draft/vectors instead:
// AH-CTK-172 (unknown response member), AH-CTK-130/131 (unknown declaration
// members), AH-CTK-132/157 (unknown mode/on_error values), AH-CTK-184 (bad
// extensions namespace), AH-CTK-185 (unknown decision) and AH-CTK-186 (unknown
// members through a pre_tool_call transform).

async function example(type, name) {
  return JSON.parse(await readFile(new URL(`examples/${type}/${name}.json`, root), "utf8"));
}

function expectValidity(type, value, expected) {
  const validate = ajv.getSchema(schemas.get(`${type}.json`));
  assert.ok(validate, type);
  assert.equal(validate(value), expected, `${type}: ${JSON.stringify(validate.errors)}`);
}

test("unknown members validate in requests, verdicts, approvals and records", async () => {
  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.elapsed_cpu_ms = 25;
  shutdown.trace = { trace_id: "0123456789abcdef0123456789abcdef", sampling_hint: { sampled: true } };
  shutdown.transport_receipt = { sequence: 3 };
  expectValidity("AgentContext", shutdown, true);
  expectValidity("AgentShutdownRequest", shutdown, true);

  const cases = [
    ["agent-startup", "AgentStartupRequest", "agent_init"],
    ["input", "InputRequest", "input"],
    ["pre-model-call", "PreModelCallRequest", "model"],
    ["post-model-call", "PostModelCallRequest", "response"],
    ["post-tool-call", "PostToolCallRequest", "tool_result"],
    ["output", "OutputRequest", "output"],
  ];
  for (const [name, type, member] of cases) {
    const request = await example("AgentContext", name);
    request[member].future_member = { nested: true };
    expectValidity(type, request, true);
  }

  expectValidity("InputHookResponse", { verdict: { decision: "allow", scope: "session" } }, true);

  const resolution = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", { ...resolution, future: true }, true);

  const record = await example("InterceptionRecord", "allow");
  expectValidity("InterceptionRecord", { ...record, telemetry: { sampled: true } }, true);
});

test("unknown values in open value sets validate; the spec gives them their fail-safe meaning", async () => {
  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.reason = "paused";
  expectValidity("AgentShutdownRequest", shutdown, true);
  const input = await example("AgentContext", "input");
  input.input.role = "administrator";
  expectValidity("InputRequest", input, true);
});

test("variant-selecting discriminators stay closed; unknown values fail validation (§4.5)", async () => {
  const resolution = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", { ...resolution, outcome: "defer" }, false);
  const input = await example("AgentContext", "input");
  expectValidity("AgentContext", { ...input, interception_point: "custom_hook" }, false);
});

test("openness never relaxes known members or discriminators", async () => {
  expectValidity("InputHookResponse", {}, false);
  expectValidity("InputHookResponse", { verdict: { decision: 7 } }, false);
  // A known decision keeps its own shape: an unknown member cannot stand in for transform.
  expectValidity("InputHookResponse", { verdict: { decision: "transform", input: {} } }, false);
  expectValidity("AgentStartupHookResponse", { verdict: { decision: "transform", transform: {} } }, false);

  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.errors = -1;
  expectValidity("AgentShutdownRequest", shutdown, false);

  const input = await example("AgentContext", "input");
  expectValidity("InputRequest", { ...input, interception_point: "custom_hook" }, false);
  delete input.input.content;
  input.input.contents = "typo";
  expectValidity("InputRequest", input, false);

  const declaration = await example("HostDeclaration", "document-policy");
  declaration.configuration.mode = 3;
  expectValidity("HostDeclaration", declaration, false);
});

test("unresolved resolution rejects any verdict member but keeps other unknown members", async () => {
  const unresolved = await example("ApprovalResolution", "unresolved");
  expectValidity("ApprovalResolution", { ...unresolved, future_member: { nested: true } }, true);
  expectValidity("ApprovalResolution", { ...unresolved, verdict: null }, false);
  const allow = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", { ...unresolved, verdict: allow.verdict }, false);
});
test("a buffered surface forbids exposure_bound but keeps other unknown members", async () => {
  const declaration = await example("HostDeclaration", "document-policy");
  const withSurface = (surface) => ({ ...declaration, surface: { ...declaration.surface, ...surface } });
  expectValidity("HostDeclaration", withSurface({ future_member: { nested: true } }), true);
  expectValidity("HostDeclaration", withSurface({ exposure_bound: "one chunk" }), false);
  const { buffered_output, ...implicit } = declaration.surface;
  expectValidity("HostDeclaration", { ...declaration, surface: { ...implicit, exposure_bound: "one chunk" } }, false);
  expectValidity("HostDeclaration", withSurface({ buffered_output: false, exposure_bound: "one chunk" }), true);
  expectValidity("HostDeclaration", withSurface({ buffered_output: false }), false);
});
