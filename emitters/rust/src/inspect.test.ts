// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import test from "node:test";
import { compile, NodeHost, type CompilerHost, type SourceFile } from "@typespec/compiler";
import { inspectContracts, verifyInterceptionRecordAllOf } from "./inspect.js";

const SPEC_08_SRC_DIR = resolve(import.meta.dirname, "../../../spec/0.8/schema/src");
const SPEC_08_MAIN = resolve(SPEC_08_SRC_DIR, "main.tsp");

async function compileModifiedSpec08(
  relFile: string,
  transform: (source: string) => string,
) {
  const targetPath = resolve(SPEC_08_SRC_DIR, relFile);
  const original = readFileSync(targetPath, "utf8");
  const patched = transform(original);
  assert.notEqual(patched, original, `expected test transform to modify ${relFile}`);

  const host: CompilerHost = {
    ...NodeHost,
    async readFile(path: string): Promise<SourceFile> {
      if (resolve(path) === targetPath) {
        const base = await NodeHost.readFile(path);
        return { ...base, text: patched };
      }
      return NodeHost.readFile(path);
    },
  };

  const program = await compile(host, SPEC_08_MAIN, {
    noEmit: true,
    additionalImports: ["@typespec/json-schema"],
  });
  const errors = program.diagnostics.filter((d) => d.severity === "error");
  assert.equal(
    errors.length,
    0,
    `TypeSpec compile failed: ${errors.map((e) => e.message).join("; ")}`,
  );
  return program;
}

test("verifyInterceptionRecordAllOf accepts exact shape with doc annotations and rejects any structural change", () => {
  const valid = [
    {
      title: "Multi-verdict requirement",
      if: {
        description: "Multi-verdict profiles",
        properties: {
          composition: {
            type: "object",
            properties: {
              profile: {
                enum: ["sequential/run_all", "parallel/strictest", "parallel/unanimous"],
              },
            },
          },
        },
      },
      then: {
        required: ["verdicts"],
      },
    },
    {
      description: "identities are null when identity_provider is null",
      if: {
        properties: {
          identity_provider: { const: null },
        },
      },
      then: {
        properties: {
          input_identity: { const: null },
          enforced_identity: { const: null },
        },
      },
    },
  ];
  assert.deepEqual(verifyInterceptionRecordAllOf(valid, "InterceptionRecord"), [
    "sequential/run_all",
    "parallel/strictest",
    "parallel/unanimous",
  ]);

  // Extra condition inside if.properties (e.g. interceptors_registered.minimum) must fail loudly!
  const withExtraCondition = structuredClone(valid);
  (withExtraCondition[0].if.properties as Record<string, unknown>).interceptors_registered = {
    minimum: 1,
  };
  assert.throws(
    () => verifyInterceptionRecordAllOf(withExtraCondition, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Extra `else` branch must fail loudly!
  const withElseBranch = structuredClone(valid);
  (withElseBranch[0] as Record<string, unknown>).else = { required: ["decided_by"] };
  assert.throws(
    () => verifyInterceptionRecordAllOf(withElseBranch, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Extra `not` keyword inside `if` must fail loudly!
  const withNotInIf = structuredClone(valid);
  (withNotInIf[1].if as Record<string, unknown>).not = { required: ["verdicts"] };
  assert.throws(
    () => verifyInterceptionRecordAllOf(withNotInIf, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Extra `required` inside `rule1.then` must fail loudly!
  const withExtraThenKey = structuredClone(valid);
  (withExtraThenKey[1].then as Record<string, unknown>).required = ["timestamp"];
  assert.throws(
    () => verifyInterceptionRecordAllOf(withExtraThenKey, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Extra property named "description" inside `if.properties` is NOT a doc annotation and must fail!
  const withDescriptionProperty = structuredClone(valid);
  (withDescriptionProperty[1].if.properties as Record<string, unknown>).description = {
    type: "string",
  };
  assert.throws(
    () => verifyInterceptionRecordAllOf(withDescriptionProperty, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Own property literally named "__proto__" inside `if.properties` must be preserved and rejected!
  const withOwnProtoProperty = JSON.parse(JSON.stringify(valid));
  Object.defineProperty(withOwnProtoProperty[1].if.properties, "__proto__", {
    value: { type: "string" },
    enumerable: true,
    writable: true,
    configurable: true,
  });
  assert.throws(
    () => verifyInterceptionRecordAllOf(withOwnProtoProperty, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Own property literally named "__proto__" produced via JSON.parse at rule level must also fail!
  const withParsedProto = JSON.parse(
    JSON.stringify(valid).replace(
      '"required":["verdicts"]',
      '"required":["verdicts"],"__proto__":{"type":"object"}',
    ),
  );
  assert.throws(
    () => verifyInterceptionRecordAllOf(withParsedProto, "InterceptionRecord"),
    /allOf conditional shape changed/,
  );

  // Non-plain prototype objects inside JSON Schema extensions must be rejected loudly!
  const withNonPlainProto = structuredClone(valid);
  Object.setPrototypeOf(withNonPlainProto[1].if.properties, { extra: { type: "string" } });
  assert.throws(
    () => verifyInterceptionRecordAllOf(withNonPlainProto, "InterceptionRecord"),
    /non-plain object/,
  );
});

test("inspectContracts rejects unsupported @multipleOf, @minProperties, @maxProperties, @minValueExclusive, @format, and unknown @extension", async () => {
  const multipleOfProgram = await compileModifiedSpec08("host-declaration.tsp", (src) =>
    src.replace(
      "@minValue(1)\n@maxValue(3600000)\nscalar BoundedTimeoutMs extends safeint;",
      "@minValue(1)\n@maxValue(3600000)\n@multipleOf(5)\nscalar BoundedTimeoutMs extends safeint;",
    ),
  );
  assert.throws(() => inspectContracts(multipleOfProgram), /unsupported @multipleOf/);

  const multipleOfPropProgram = await compileModifiedSpec08("agent-context.tsp", (src) =>
    src.replace(
      "  @minValue(0)\n  prompt_tokens?: safeint;",
      "  @minValue(0)\n  @multipleOf(2)\n  prompt_tokens?: safeint;",
    ),
  );
  assert.throws(() => inspectContracts(multipleOfPropProgram), /unsupported @multipleOf/);

  const minPropsProgram = await compileModifiedSpec08("common.tsp", (src) =>
    src.replace(
      "model JsonObject is Record<unknown>;",
      "@minProperties(1)\nmodel JsonObject is Record<unknown>;",
    ),
  );
  assert.throws(() => inspectContracts(minPropsProgram), /unsupported @minProperties/);

  const maxPropsProgram = await compileModifiedSpec08("agent-context.tsp", (src) =>
    src.replace(
      "  args: JsonObject;",
      "  @maxProperties(5)\n  args: JsonObject;",
    ),
  );
  assert.throws(() => inspectContracts(maxPropsProgram), /unsupported @maxProperties/);

  const exclMinProgram = await compileModifiedSpec08("agent-context.tsp", (src) =>
    src.replace(
      "  @minValue(0)\n  duration_ms?: float64;",
      "  @minValueExclusive(0)\n  duration_ms?: float64;",
    ),
  );
  assert.throws(() => inspectContracts(exclMinProgram), /unsupported @minValueExclusive/);

  const exclMaxProgram = await compileModifiedSpec08("agent-context.tsp", (src) =>
    src.replace(
      "  @minValue(0)\n  duration_ms?: float64;",
      "  @maxValueExclusive(1000)\n  duration_ms?: float64;",
    ),
  );
  assert.throws(() => inspectContracts(exclMaxProgram), /unsupported @maxValueExclusive/);

  const formatProgram = await compileModifiedSpec08("agent-context.tsp", (src) =>
    src.replace("  @minLength(1)\n  id: string;", '  @minLength(1)\n  @format("uuid")\n  id: string;'),
  );
  assert.throws(() => inspectContracts(formatProgram), /unsupported @format/);

  const extProgram = await compileModifiedSpec08("host-declaration.tsp", (src) =>
    src.replace("model RunAllSupport {", '@extension("x-extra", true)\nmodel RunAllSupport {'),
  );
  assert.throws(() => inspectContracts(extProgram), /unsupported JSON Schema @extension/);
});

test("inspectContracts rejects altered InterceptionRecord allOf condition end-to-end", async () => {
  const alteredAllOfProgram = await compileModifiedSpec08("interception-record.tsp", (src) =>
    src.replace(
      "        properties: #{\n          composition: #{",
      "        properties: #{\n          interceptors_registered: #{ minimum: 1 },\n          composition: #{",
    ),
  );
  assert.throws(
    () => inspectContracts(alteredAllOfProgram),
    /InterceptionRecord allOf conditional shape changed/,
  );
});
