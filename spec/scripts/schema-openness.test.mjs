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

test("descriptive additions pass both the context union and candidate gate", async () => {
  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.elapsed_cpu_ms = 25;
  shutdown.summary.telemetry = { provider: "example", counters: { retries: 2 } };
  shutdown.trace = {
    trace_id: "0123456789abcdef0123456789abcdef",
    sampling_hint: { sampled: true },
  };
  shutdown.transport_receipt = { sequence: 3 };
  expectValidity("AgentContext", shutdown, true);
  expectValidity("AgentShutdownRequest", shutdown, true);

  const postModel = await example("AgentContext", "post-model-call");
  postModel.usage = { prompt_tokens: 10, cached_tokens: 4 };
  postModel.response.finish_reason = "provider_specific_stop";
  expectValidity("PostModelCallRequest", postModel, true);
});

test("metadata openness neither widens known values nor opens action payloads", async () => {
  const shutdown = await example("AgentContext", "agent-shutdown");
  shutdown.summary.reason = "paused";
  expectValidity("AgentShutdownRequest", shutdown, false);
  shutdown.summary.reason = "completed";
  shutdown.summary.errors = -1;
  expectValidity("AgentShutdownRequest", shutdown, false);

  const cases = [
    ["agent-startup", "AgentStartupRequest", "agent_init"],
    ["input", "InputRequest", "input"],
    ["pre-model-call", "PreModelCallRequest", "model"],
    ["post-model-call", "PostModelCallRequest", "model"],
    ["post-model-call", "PostModelCallRequest", "response"],
    ["pre-tool-call", "PreToolCallRequest", "tool_call"],
    ["post-tool-call", "PostToolCallRequest", "tool_call"],
    ["post-tool-call", "PostToolCallRequest", "tool_result"],
    ["output", "OutputRequest", "output"],
  ];
  for (const [name, type, member] of cases) {
    const request = await example("AgentContext", name);
    expectValidity(type, request, true);
    request[member].unsupported_control = { mode: "evaluate_only" };
    expectValidity(type, request, false);
  }
});

test("unknown decisions, controls and namespace syntax remain rejected", async () => {
  const response = { verdict: { decision: "allow" } };
  expectValidity("InputHookResponse", response, true);
  expectValidity("InputHookResponse", { ...response, mode: "evaluate_only" }, false);
  expectValidity("InputHookResponse", { verdict: { decision: "allow", bypass: true } }, false);
  expectValidity("InputHookResponse", { verdict: { decision: "defer" } }, false);
  expectValidity("InputHookResponse", { ...response, extensions: { "bad-key": {} } }, false);

  const declaration = await example("HostDeclaration", "document-policy");
  expectValidity("HostDeclaration", declaration, true);
  declaration.configuration.unsupported_control = true;
  expectValidity("HostDeclaration", declaration, false);

  const resolution = await example("ApprovalResolution", "approve-allow");
  expectValidity("ApprovalResolution", resolution, true);
  expectValidity("ApprovalResolution", { ...resolution, bypass: true }, false);
  expectValidity("ApprovalResolution", { ...resolution, outcome: "defer" }, false);

  const input = await example("AgentContext", "input");
  expectValidity("InputRequest", { ...input, interception_point: "custom_hook" }, false);
  input.input.role = "administrator";
  expectValidity("InputRequest", input, false);

  const record = await example("InterceptionRecord", "allow");
  expectValidity("InterceptionRecord", record, true);
  expectValidity("InterceptionRecord", { ...record, telemetry: { payload: "secret" } }, false);
});

test("open replacements still meet the strict candidate gate before application", async () => {
  const replacement = { content: "redacted", role: "user", bypass: true };
  expectValidity("InputHookResponse", {
    verdict: { decision: "transform", transform: { input: replacement } },
  }, true);
  const request = await example("AgentContext", "input");
  request.input = replacement;
  expectValidity("InputRequest", request, false);
});
