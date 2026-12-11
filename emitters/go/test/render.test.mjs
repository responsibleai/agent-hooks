// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import test from "node:test";
import { renderGoContracts } from "../dist/render.js";

const str = { kind: "string" };
const json = { kind: "json" };
const ref = (name) => ({ kind: "ref", name });
const literal = (value) => ({ kind: "literal", value });
const field = (wireName, type, optional = false) => ({ wireName, type, optional });
const model = (name, fields, additional = null, doc) => ({
  kind: "model", name, fields, additional, prohibitedKeys: [], doc,
});
const graph = (declarations, interfaces = [], roots = []) => ({ roots, declarations, interfaces });

function surface() {
  const buffered = model("Buffered", [field("buffered_output", literal(true), true)]);
  const streaming = model("Streaming", [field("buffered_output", literal(false)), field("exposure_bound", str)]);
  return [buffered, streaming, {
    name: "Surface",
    kind: "union",
    variants: [ref("Buffered"), ref("Streaming")],
    tag: {
      wireName: "buffered_output",
      values: [
        { variant: "Buffered", value: true, optional: true },
        { variant: "Streaming", value: false, optional: false },
      ],
    },
  }];
}

test("separates field presence, nullability, closure, and aliases", () => {
  const declarations = [
    model("OpenToolCall", [field("id", str)], json),
    model("RequestToolCall", [field("id", str)]),
    model("Request", [
      field("tool_call", ref("RequestToolCall")),
      field("optional_id", str, true),
      field("maybe_id", { kind: "nullable", value: str }),
      field("optional_maybe_id", { kind: "nullable", value: str }, true),
      field("timeout_ms", ref("Timeout"), true),
      field("interception_point", literal("pre_tool_call")),
    ]),
    { name: "Timeout", kind: "alias", type: { kind: "nullable", value: { kind: "integer" } } },
  ];
  const input = graph(declarations, [], ["Request"]);
  const go = renderGoContracts(input);
  assert.match(go, /^\/\/ Copyright \(c\) Microsoft\. All rights reserved\.\n\n\/\/ Code generated /);
  assert.match(go, /type OpenToolCall struct \{\n\tID +string\n\tAdditionalProperties +map\[string\]RawJSON\n\}/);
  assert.match(go, /type RequestToolCall struct \{\n\tID string\n\}/);
  assert.match(go, /ToolCall +RequestToolCall/);
  assert.match(go, /OptionalID +Optional\[string\]/);
  assert.match(go, /MaybeID +Nullable\[string\]/);
  assert.match(go, /OptionalMaybeID +Optional\[Nullable\[string\]\]/);
  assert.match(go, /TimeoutMs +Optional\[Timeout\]/);
  assert.match(go, /type Timeout Nullable\[Integer\]/);
  assert.match(go, /readFixed\(fields, "interception_point", literalCodec\(stringCodec\(\), "pre_tool_call"\)\)/);
  assert.doesNotMatch(go, /\tInterceptionPoint /);
  assert.equal(renderGoContracts(graph([...declarations].reverse(), [], ["Request"])), go);
});

test("uses a single exact discriminator, including the missing optional tag", () => {
  const go = renderGoContracts(graph(surface(), [], ["Surface"]));
  assert.match(go, /tag, err := readTag\(fields, "buffered_output"\)/);
  assert.match(go, /case wireTag\{\}, wireTag\{kind: 'b', value: "true"\}/);
  assert.match(go, /case wireTag\{kind: 'b', value: "false"\}/);
  assert.match(go, /type SurfaceVariant interface \{\n\tisSurfaceVariant\(\)\n\}/);
  assert.match(go, /func NewSurface\(variant SurfaceVariant\) \(Surface, error\)/);
  assert.match(go, /value\.decodeObject\(fields\)/);
  const ambiguous = surface();
  ambiguous[0].fields.push(field("second", literal("buffered")));
  ambiguous[1].fields.push(field("second", literal("streaming")));
  assert.throws(() => renderGoContracts(graph(ambiguous)), /ambiguous discriminator/);
  const wrongTag = surface();
  wrongTag[2].tag.values[0].optional = false;
  assert.throws(() => renderGoContracts(graph(wrongTag)), /inconsistent discriminator/);
});

test("escapes wire literals and keys without letting source comments break out", () => {
  const go = renderGoContracts(graph([
    {
      kind: "enum",
      name: "Kind",
      open: false,
      members: [{ name: "Exact", value: 'quoted"\\\n\x00§\u2028' }],
    },
    model("Record", [field("$schema", str), field('x"\\\n-key', ref("Kind"))],
      json, "Safe.\npackage injected\r//go:generate hostile"),
  ]));
  assert.ok(go.includes('Kind = "quoted\\"\\\\\\n\\u0000§\\u2028"'));
  assert.ok(go.includes('readMember(fields, "x\\"\\\\\\n-key", &next.XKey'));
  assert.match(go, /\tSchema +string/);
  assert.match(go, /^\/\/ Record — Safe\. package injected \/\/go:generate hostile$/m);
  assert.doesNotMatch(go, /^package injected/m);
});

test("checks field and package names, references, and supported graph nodes", () => {
  assert.throws(() => renderGoContracts(graph([
    model("Duplicate", [field("thing_id", str), field("thingId", str)]),
  ])), /duplicate struct member/);
  assert.throws(() => renderGoContracts(graph([
    model("Duplicate", [field("same", str), field("same", str)]),
  ])), /duplicate wire key/);
  assert.throws(() => renderGoContracts(graph([
    model("RawJSON", []),
  ])), /duplicate package member/);
  assert.throws(() => renderGoContracts(graph([
    model("Broken", [field("value", { kind: "unsupported" })]),
  ])), /unsupported wire type/);
  assert.throws(() => renderGoContracts(graph([
    model("Broken", [field("value", ref("Missing"))]),
  ])), /unknown contract reference/);
  assert.throws(() => renderGoContracts(graph([
    model("Recursive", [field("value", ref("Recursive"), true)]),
  ])), /recursive by-value type/);
  const go = renderGoContracts(graph([
    model("Reserved", [field("marshal_json", str), field("additional_properties", str)], json),
  ]));
  assert.match(go, /MarshalJSONField +string/);
  assert.match(go, /AdditionalPropertiesField +string/);
});

test("generates one interface per hook and a composed interceptor", () => {
  const op = (name) => ({ name, request: ref("Request"), response: ref("Response") });
  const go = renderGoContracts(graph([
    model("Request", []),
    model("Response", []),
  ], [
    { name: "Interceptor", operations: [op("preToolCall"), op("postToolCall")] },
    { name: "ApprovalResolver", operations: [op("resolve")] },
  ]));
  assert.match(go, /^package draft$/m);
  assert.match(go, /^type Request struct\{\}$/m);
  assert.match(go, /^type Response struct\{\}$/m);
  assert.match(go, /type PreToolCallHook interface \{\n\tPreToolCall\(context.Context, Request\) \(Response, error\)\n\}/);
  assert.match(go, /type Interceptor interface \{\n\tPreToolCallHook\n\tPostToolCallHook\n\}/);
  assert.match(go, /type ApprovalResolver interface \{\n\tResolve\(context.Context, Request\) \(Response, error\)\n\}/);
});

test("keeps dynamic function bodies multiline even with long names", () => {
  const name = "ProjectedPayloadWithALongDeclarationName";
  const [buffered, streaming, union] = surface();
  const branch = "BufferedSurfaceProjectionWithLongRequestName";
  const wrapper = "SurfaceOfAnInterceptionPointWithALongName";
  buffered.name = branch;
  union.name = wrapper;
  union.variants[0] = ref(branch);
  union.tag.values[0].variant = branch;
  const go = renderGoContracts(graph([
    { name, kind: "alias", type: { kind: "record", value: str } },
    buffered,
    streaming,
    union,
  ]));
  assert.ok(go.includes(`func New${name}(value map[string]string) ${name} {\n\treturn ${name}(value)\n}`));
  assert.ok(go.includes(`func (x *${name}) UnmarshalJSON(data []byte) error {\n\treturn unmarshal[${name}](data, x)\n}`));
  assert.ok(go.includes(`func (*${branch}) is${wrapper}Variant() {\n}`));
});

test("renders open string value sets and prohibited member guards on both decode and encode", () => {
  const go = renderGoContracts(graph([
    {
      kind: "enum",
      name: "InputRole",
      open: true,
      members: [{ name: "User", value: "user" }, { name: "System", value: "system" }],
    },
    {
      kind: "model",
      name: "OpenWithProhibited",
      fields: [field("role", ref("InputRole"))],
      additional: json,
      prohibitedKeys: ["base_secret", "child_secret"],
    },
  ]));
  assert.match(go, /const \(\n\tInputRoleUser +InputRole = "user"\n\tInputRoleSystem +InputRole = "system"\n\)/);
  assert.match(go, /func \(x \*InputRole\) decodeJSON\(data \[\]byte\) error \{\n\tvalue, err := stringCodec\(\)\.decode\(data\)\n\tnext := InputRole\(value\)\n\tif err != nil \{/);
  assert.doesNotMatch(go, /func \(x InputRole\) valid\(\)/);
  assert.match(go, /if _, prohibited := fields\["base_secret"\]; prohibited \{\n\t\treturn errUnknown\n\t\}/);
  assert.match(go, /if _, prohibited := fields\["child_secret"\]; prohibited \{\n\t\treturn errUnknown\n\t\}/);
  assert.match(go, /case "role", "base_secret", "child_secret":/);

  assert.throws(() => renderGoContracts(graph([
    {
      kind: "model",
      name: "Collision",
      fields: [field("secret", str)],
      additional: json,
      prohibitedKeys: ["secret"],
    },
  ])), /duplicate wire key/);
});
