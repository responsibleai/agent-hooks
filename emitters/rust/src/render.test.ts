// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import test from "node:test";
import { compile, NodeHost, type EmitContext } from "@typespec/compiler";
import type { ContractGraph, Declaration } from "./contract.js";
import { $onEmit, assertEditionDestination, cleanOwnedGeneratedFiles } from "./emitter.js";
import { renderContracts } from "./render.js";

const graph = (...declarations: readonly Declaration[]): ContractGraph => ({
  edition: "0.8",
  specVersion: "agent-hooks/0.8",
  roots: declarations.map(({ name }) => name),
  declarations,
  interfaces: [],
  points: [],
});

test("Alloy preserves non-empty struct layout and Serde uses the exact wire keys", () => {
  const files = renderContracts(graph({
    kind: "model",
    name: "HookRequest",
    doc: "A hook request.\r\n}\u2028pub struct NotCode;",
    fields: [
      { wireName: "type", type: { kind: "string" }, optional: false, doc: "The hook type." },
      { wireName: "retryCount", type: { kind: "integer", unsigned: true }, optional: true },
    ],
    additional: { kind: "json" },
    prohibitedKeys: [],
  }));
  const source = files["models.rs"];
  assert.match(source, /\/\/\/ A hook request\.\n\/\/\/ }\n\/\/\/ pub struct NotCode;/);
  const start = source.indexOf("pub struct HookRequest");
  assert.notEqual(start, -1);
  assert.equal(source.slice(start, source.indexOf("\n}", start) + 2), [
    "pub struct HookRequest {",
    "    /// The hook type.",
    "    pub type_: String,",
    "    pub retry_count: Option<u64>,",
    "    /// Additional wire members, excluding the model's declared keys.",
    "    pub additional: BTreeMap<String, Json>,",
    "}",
  ].join("\n"));
  assert.match(source, /type_: object\.required\("type"\)\?/);
  assert.match(source, /retry_count: object\.optional\("retryCount"\)\?/);
});

test("Alloy keeps a long empty model braced so its codec can construct it", () => {
  const name = `Empty${"x".repeat(110)}`;
  const files = renderContracts(graph({
    kind: "model", name, fields: [], additional: null, prohibitedKeys: [],
  }));
  const source = files["models.rs"];
  assert.ok(source.includes(`pub struct ${name} {}`));
  assert.ok(source.includes("Ok(Self {})"));
});

test("required fixed literals are elided from struct fields and exposed as consts", () => {
  const files = renderContracts(graph({
    kind: "model",
    name: "SampleRequest",
    fields: [
      { wireName: "spec", type: { kind: "literal", value: "agent-hooks/0.8" }, optional: false },
      { wireName: "flag", type: { kind: "literal", value: false }, optional: false },
      { wireName: "optional_flag", type: { kind: "literal", value: true }, optional: true },
    ],
    additional: { kind: "json" },
    prohibitedKeys: [],
  }));
  const source = files["models.rs"];
  assert.ok(source.includes("pub const SPEC_VERSION: &'static str = SPEC_VERSION;"));
  assert.ok(source.includes("pub const FLAG: bool = false;"));
  assert.ok(source.includes("pub optional_flag: Option<bool>,"));
  assert.ok(!source.includes("pub spec:"));
  assert.ok(!source.includes("pub flag:"));
  assert.ok(source.includes('object.required_literal_str("spec", SPEC_VERSION)?;'));
  assert.ok(source.includes('object.required_literal_bool("flag", false)?;'));
  assert.ok(source.includes('object.optional_literal_bool("optional_flag", true)?'));
});

function renderInterceptor(names: string[], doc?: string): string {
  return renderContracts({
    ...graph(),
    interfaces: [{
      name: "Interceptor",
      doc,
      operations: names.map((name) => ({ name, request: { kind: "string" }, response: { kind: "string" } })),
    }],
  })["hooks.rs"];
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
      wireName, type: { kind: "integer", unsigned: false }, optional: true,
    })),
  };
  assert.throws(() => renderContracts(graph(model)), /colliding Rust field identifier/);
});

test("open value sets reject a member that would collide with the fallback variant", () => {
  assert.throws(() => renderContracts(graph({
    kind: "enum", name: "Role", open: true, members: [{ name: "Other", value: "known" }],
  })), /colliding Rust enum member/);
});

test("renders all 7 generated files with copyright and @generated headers", () => {
  const files = renderContracts(graph({
    kind: "enum",
    name: "SampleEnum",
    open: false,
    members: [{ name: "First", value: "first" }],
  }));
  assert.deepEqual(
    Object.keys(files).sort(),
    ["enums.rs", "hooks.rs", "mod.rs", "models.rs", "points.rs", "responses.rs", "validate.rs"],
  );
  for (const [name, content] of Object.entries(files)) {
    assert.ok(
      content.startsWith(
        "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.",
      ),
      `${name} missing @generated header`,
    );
  }
});

test("cleanOwnedGeneratedFiles refuses symlinked ancestors and edition mismatches before deleting anything", (t) => {
  const ws = mkdtempSync(join(resolve(import.meta.dirname, ".."), ".test-scratch-"));
  t.after(() => rmSync(ws, { recursive: true, force: true }));

  const victimDir = join(ws, "victim", "generated");
  mkdirSync(victimDir, { recursive: true });
  const v08File = join(victimDir, "mod.rs");
  const v08Header =
    "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.\n";
  writeFileSync(v08File, v08Header, "utf8");

  // Symlinked ancestor directory must be rejected without touching victimDir.
  const linkParent = join(ws, "symlink-parent");
  symlinkSync(join(ws, "victim"), linkParent, "junction");
  assert.throws(
    () => cleanOwnedGeneratedFiles(join(linkParent, "generated"), "0.8"),
    /symlinked path/,
  );
  assert.equal(readFileSync(v08File, "utf8"), v08Header);

  // Mismatched edition (spec/draft attempting to overwrite spec/0.8) must be rejected.
  assert.throws(
    () => cleanOwnedGeneratedFiles(victimDir, "draft"),
    /overwrite spec\/0\.8 generated file .* with spec\/draft/,
  );
  assert.equal(readFileSync(v08File, "utf8"), v08Header);

  // Matching edition cleans owned files cleanly.
  cleanOwnedGeneratedFiles(victimDir, "0.8", join(ws, "victim"));
  assert.ok(!existsSync(v08File));
});

test("$onEmit rejects edition/destination mismatches BEFORE any directory cleanup or writes", async (t) => {
  const ws = mkdtempSync(join(resolve(import.meta.dirname, ".."), ".test-scratch-"));
  t.after(() => rmSync(ws, { recursive: true, force: true }));

  const v08EmptyDir = join(ws, "sdk/rust/core/src/v08/generated");
  const v09EmptyDir = join(ws, "sdk/rust/core/src/v09/generated");
  const v08PopulatedDir = join(ws, "populated/v08/generated");
  mkdirSync(v08EmptyDir, { recursive: true });
  mkdirSync(v09EmptyDir, { recursive: true });
  mkdirSync(v08PopulatedDir, { recursive: true });
  const sentinelPath = join(v08PopulatedDir, "mod.rs");
  const sentinel =
    "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.\n// sentinel\n";
  writeFileSync(sentinelPath, sentinel, "utf8");

  // Direct unit checks on assertEditionDestination.
  assert.throws(
    () => assertEditionDestination(v08EmptyDir, "draft"),
    /Refusing to emit spec\/draft into release module 'v08'/,
  );
  assert.throws(
    () => assertEditionDestination(join(ws, "v12/generated"), "draft"),
    /Refusing to emit spec\/draft into release module 'v12'/,
  );
  assert.throws(
    () => assertEditionDestination(v09EmptyDir, "0.8"),
    /Refusing to emit spec\/0\.8 into mismatched release module 'v09' \(expected 'v08'/,
  );
  assert.equal(assertEditionDestination(v08EmptyDir, "0.8"), v08EmptyDir);
  assert.equal(assertEditionDestination(join(ws, "draft-out"), "draft"), join(ws, "draft-out"));

  const draftMain = resolve(import.meta.dirname, "../../../spec/draft/schema/src/main.tsp");
  const draftProgram = await compile(NodeHost, draftMain, {
    noEmit: true,
    additionalImports: ["@typespec/json-schema"],
  });
  assert.equal(draftProgram.diagnostics.filter((d) => d.severity === "error").length, 0);

  // $onEmit for spec/draft must refuse both empty and populated v08/generated and empty v09/generated.
  await assert.rejects(
    () =>
      $onEmit({
        program: draftProgram,
        emitterOutputDir: v08EmptyDir,
        options: {},
      } as EmitContext),
    /Refusing to emit spec\/draft into release module 'v08'/,
  );
  assert.ok(!existsSync(join(v08EmptyDir, "mod.rs")));

  await assert.rejects(
    () =>
      $onEmit({
        program: draftProgram,
        emitterOutputDir: v08PopulatedDir,
        options: {},
      } as EmitContext),
    /Refusing to emit spec\/draft into release module 'v08'/,
  );
  assert.equal(readFileSync(sentinelPath, "utf8"), sentinel);

  // $onEmit for spec/0.8 must refuse targeting v09/generated.
  const spec08Main = resolve(import.meta.dirname, "../../../spec/0.8/schema/src/main.tsp");
  const spec08Program = await compile(NodeHost, spec08Main, {
    noEmit: true,
    additionalImports: ["@typespec/json-schema"],
  });
  assert.equal(spec08Program.diagnostics.filter((d) => d.severity === "error").length, 0);

  await assert.rejects(
    () =>
      $onEmit({
        program: spec08Program,
        emitterOutputDir: v09EmptyDir,
        options: {},
      } as EmitContext),
    /Refusing to emit spec\/0\.8 into mismatched release module 'v09' \(expected 'v08'/,
  );
  assert.ok(!existsSync(join(v09EmptyDir, "mod.rs")));
});
