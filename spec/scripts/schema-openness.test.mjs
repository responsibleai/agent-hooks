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

async function example(type, name) {
  return JSON.parse(await readFile(new URL(`examples/${type}/${name}.json`, root), "utf8"));
}

function expectValidity(type, value, expected) {
  const validate = ajv.getSchema(schemas.get(`${type}.json`));
  assert.ok(validate, type);
  assert.equal(validate(value), expected, `${type}: ${JSON.stringify(validate.errors)}`);
}

test("unknown members validate everywhere: requests, responses, verdicts, approvals, declarations, records", async () => {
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
    ["pre-tool-call", "PreToolCallRequest", "tool_call"],
    ["post-tool-call", "PostToolCallRequest", "tool_result"],
    ["output", "OutputRequest", "output"],
  ];
  for (const [name, type, member] of cases) {
    const request = await example("AgentContext", name);
    request[member].future_member = { nested: true };
    expectValidity(type, request, true);
  }

  expectValidity("InputHookResponse", { verdict: { decision: "allow", scope: "session" }, future: 1 }, true);

  const declaration = await example("HostDeclaration", "document-policy");
  declaration.configuration.future_control = true;
  declaration.future_root = {};
  expectValidity("HostDeclaration", declaration, true);

  const resolution = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", { ...resolution, future: true }, true);

  const record = await example("InterceptionRecord", "allow");
  expectValidity("InterceptionRecord", { ...record, telemetry: { sampled: true } }, true);
});

test("value sets stay closed: unknown enum values are rejected even though objects are open", async () => {
  expectValidity("InputHookResponse", { verdict: { decision: "escalate" } }, false);
  const resolution = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", { ...resolution, outcome: "defer" }, false);

  for (const mutate of [
    (d) => { d.configuration.mode = "audit"; },
    (d) => { d.configuration.failure = { on_error: "retry" }; },
    (d) => { d.configuration.composition = { profile: "sequential/any_allow" }; },
    (d) => { d.surface = { ...(d.surface ?? {}), capabilities: ["telepathy"] }; },
  ]) {
    const declaration = await example("HostDeclaration", "document-policy");
    mutate(declaration);
    expectValidity("HostDeclaration", declaration, false);
  }

  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.reason = "paused";
  expectValidity("AgentShutdownRequest", shutdown, false);
  expectValidity("AgentContext", shutdown, false);
  const input = await example("AgentContext", "input");
  input.input.role = "administrator";
  expectValidity("InputRequest", input, false);
  const unknownPoint = await example("AgentContext", "input");
  expectValidity("AgentContext", { ...unknownPoint, interception_point: "custom_hook" }, false);

  const record = await example("InterceptionRecord", "allow");
  expectValidity("InterceptionRecord", { ...record, mode: "audit" }, false);
});

test("openness never relaxes known members, discriminators or namespace syntax", async () => {
  const response = { verdict: { decision: "allow" } };
  expectValidity("InputHookResponse", { ...response, extensions: { "bad-key": {} } }, false);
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
