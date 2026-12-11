// Copyright (c) Microsoft. All rights reserved.

import {
  checkValueCycles,
  type ContractGraph, type Declaration, type Field, type HookInterface,
  type Operation, type WireLiteral, type WireType,
} from "@agent-hooks/draft-contract-model";
import { namekey, render, type Children } from "@alloy-js/core";
import { List, Output } from "@alloy-js/core/stc";
import {
  InterfaceDeclaration, ModuleDirectory, SourceDirectory, SourceFile, StructDeclaration, StructMember, TypeDeclaration,
} from "@alloy-js/go/stc";
import { wireSupport } from "./wire.js";

type Model = Extract<Declaration, { kind: "model" }>;
type Union = Extract<Declaration, { kind: "union" }>;
type TypeNames = ReadonlyMap<string, string>;

const initialisms = new Set(["api", "ffi", "http", "id", "json", "sdk", "uri", "url", "usd", "utf8", "uuid"]);
const supportNames = [
  "Integer", "IntegerFromInt64", "NonNull", "Null", "Nullable", "NullValue", "Optional",
  "ParseInteger", "ParseRawJSON", "RawJSON", "Some",
];

function fail(reason: string): never {
  throw new Error(`Go draft emitter: ${reason}.`);
}

function distinct(names: Set<string>, name: string, scope: string): string {
  if (names.has(name)) fail(`duplicate ${scope} name`);
  names.add(name);
  return name;
}

function exported(source: string): string {
  if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(source)) fail("unsupported declaration identifier");
  return source[0].toUpperCase() + source.slice(1);
}

function fieldName(key: string): string {
  const words = key.match(/[A-Z]+(?=[A-Z][a-z]|\d|[^A-Za-z]|$)|[A-Z]?[a-z]+|\d+/g);
  if (!words) fail("unsupported field identifier");
  const name = words.map((word) => initialisms.has(word.toLowerCase())
    ? word.toUpperCase()
    : word[0].toUpperCase() + word.slice(1)).join("");
  return /^[A-Z]/.test(name) ? name : `Field${name}`;
}

function scalarText(value: string): string {
  for (const point of value) {
    if (point.length === 1 && /[\uD800-\uDFFF]/u.test(point)) fail("unpaired surrogate in source text");
  }
  return value;
}

function quote(value: string): string {
  return JSON.stringify(scalarText(value)).replace(/[\u2028\u2029\uFEFF]/gu,
    (c) => `\\u${c.charCodeAt(0).toString(16)}`);
}

function literal(value: WireLiteral): string {
  if (typeof value === "boolean") return String(value);
  if (typeof value === "string") return quote(value);
  return fail("unsupported literal");
}

function doc(name: string, text?: string): string {
  const description = text && scalarText(text).replace(/[\s\p{Cc}\p{Cf}]+/gu, " ").trim();
  return description ? `// ${name} — ${description}\n` : "";
}

function declaration(name: string, type: Children, documentation: string): Children {
  return [documentation, TypeDeclaration({ name: namekey(name, { ignoreNamePolicy: true }), children: type })];
}

function struct(fields: readonly (readonly [string, string])[]): Children {
  const width = Math.max(0, ...fields.map(([name]) => name.length));
  const members = fields.map(([name, type]) => StructMember({
    name: namekey(name, { ignoreNamePolicy: true }),
    type: `${" ".repeat(width - name.length)}${type}`,
  }));
  return StructDeclaration({ children: members.length ? List({ children: members, hardline: true }) : undefined });
}

function interfaceType(members: Children[]): Children {
  return InterfaceDeclaration({ children: List({ children: members, hardline: true }) });
}

function compare(left: string, right: string): number {
  return left < right ? -1 : left > right ? 1 : 0;
}

function typeName(names: TypeNames, source: string): string {
  return names.get(source) ?? fail("unknown contract reference");
}

function wire(type: WireType, names: TypeNames): { go: string; codec: string } {
  switch (type.kind) {
    case "integer": return { go: "Integer", codec: "contract[Integer]()" };
    case "json": return { go: "RawJSON", codec: "contract[RawJSON]()" };
    case "boolean": return { go: "bool", codec: "boolCodec()" };
    case "string": return { go: "string", codec: "stringCodec()" };
    case "float": return { go: "float64", codec: "floatCodec()" };
    case "null": return { go: "NullValue", codec: "nullCodec()" };
    case "literal": {
      const base = wire({ kind: typeof type.value === "boolean" ? "boolean" : "string" }, names);
      return { go: base.go, codec: `literalCodec(${base.codec}, ${literal(type.value)})` };
    }
    case "ref": {
      const go = typeName(names, type.name);
      return { go, codec: `contract[${go}]()` };
    }
    case "array": {
      const inner = wire(type.value, names);
      return { go: `[]${inner.go}`, codec: `arrayCodec(${inner.codec})` };
    }
    case "record": {
      const inner = wire(type.value, names);
      return { go: `map[string]${inner.go}`, codec: `recordCodec(${inner.codec})` };
    }
    case "nullable": {
      const inner = wire(type.value, names);
      return { go: `Nullable[${inner.go}]`, codec: `nullableCodec(${inner.codec})` };
    }
    default: return fail("unsupported wire type");
  }
}

function jsonMethods(name: string): string {
  // Use block bodies regardless of generated identifier length. gofmt expands
  // an overlong one-liner but preserves a body already written on new lines.
  return `func (x ${name}) MarshalJSON() ([]byte, error) {
\treturn marshal(x)
}

func (x *${name}) UnmarshalJSON(data []byte) error {
\treturn unmarshal[${name}](data, x)
}`;
}

function ifError(call: string, action: string): string {
  return `\tif err := ${call}; err != nil {\n\t\treturn ${action}\n\t}\n`;
}

function renderModel(model: Model, name: string, names: TypeNames): Children {
  const extra = model.additional !== null ? wire(model.additional, names) : undefined;
  const fieldNames = new Set<string>();
  const keys = new Set<string>();
  const fields = model.fields.map((field) => {
    const key = quote(distinct(keys, field.wireName, "wire key"));
    let identifier = fieldName(field.wireName);
    if (identifier === "MarshalJSON" || identifier === "UnmarshalJSON" ||
        (extra && identifier === "AdditionalProperties")) {
      identifier += "Field";
    }
    distinct(fieldNames, identifier, "struct member");
    const value = wire(field.type, names);
    return { field, key, identifier, value };
  });
  const prohibited = model.prohibitedKeys.map((key) => quote(distinct(keys, key, "wire key")));
  const stored = fields.filter(({ field }) => field.optional || field.type.kind !== "literal");
  const columns = stored.map(({ field, identifier, value }) =>
    [identifier, field.optional ? `Optional[${value.go}]` : value.go] as const);
  if (extra) columns.push(["AdditionalProperties", `map[string]${extra.go}`]);
  let decode = "";
  let encode = "";
  for (const { field, key, identifier, value } of fields) {
    if (field.type.kind === "literal" && !field.optional) {
      decode += ifError(`readFixed(fields, ${key}, ${value.codec})`, "err");
      encode += ifError(`writeMember(&out, ${key}, ${literal(field.type.value)}, ${value.codec})`, "nil, err");
    } else {
      decode += ifError(
        `${field.optional ? "readOptional" : "readMember"}(fields, ${key}, &next.${identifier}, ${value.codec})`,
        "err",
      );
      encode += ifError(
        `${field.optional ? "writeOptional" : "writeMember"}(&out, ${key}, x.${identifier}, ${value.codec})`,
        "nil, err",
      );
    }
  }
  if (extra) {
    for (const key of prohibited) {
      decode += `\tif _, prohibited := fields[${key}]; prohibited {\n\t\treturn errUnknown\n\t}\n`;
    }
    decode += `\textra, err := decodeExtras(fields, ${extra.codec})
\tif err != nil {
\t\treturn err
\t}
\tnext.AdditionalProperties = extra
`;
    if (keys.size !== 0) {
      encode += `\tknown := func(key string) bool {
\t\tswitch key {
\t\tcase ${[...keys].map(quote).join(", ")}:
\t\t\treturn true
\t\tdefault:
\t\t\treturn false
\t\t}
\t}
`;
    }
    encode += ifError(`writeExtras(&out, x.AdditionalProperties, ${extra.codec}, ${keys.size ? "known" : "nil"})`, "nil, err");
  } else {
    decode += `\tif len(fields) != 0 {\n\t\treturn errUnknown\n\t}\n`;
  }
  return [declaration(name, struct(columns), doc(name, model.doc)), `

${jsonMethods(name)}

func (x *${name}) decodeJSON(data []byte) error {
\tfields, err := readObject(data)
\tif err != nil {
\t\treturn err
\t}
\treturn x.decodeObject(fields)
}

func (x *${name}) decodeObject(fields members) error {
\tvar next ${name}
${decode}\t*x = next
\treturn nil
}

func (x ${name}) encodeJSON() ([]byte, error) {
\tvar out objectWriter
${encode}\treturn out.finish(), nil
}`];
}

function renderAlias(alias: Extract<Declaration, { kind: "alias" }>, name: string, names: TypeNames): Children {
  const value = wire(alias.type, names);
  return [declaration(name, value.go, doc(name, alias.doc)), `

// New${name} wraps the underlying wire value. Encoding checks its validity.
func New${name}(value ${value.go}) ${name} {
\treturn ${name}(value)
}

// Value returns the underlying wire value.
func (x ${name}) Value() ${value.go} {
\treturn (${value.go})(x)
}

${jsonMethods(name)}

func (x *${name}) decodeJSON(data []byte) error {
\tvalue, err := ${value.codec}.decode(data)
\tif err != nil {
\t\treturn err
\t}
\t*x = ${name}(value)
\treturn nil
}

func (x ${name}) encodeJSON() ([]byte, error) {
\treturn ${value.codec}.encode(x.Value())
}`];
}

function renderEnum(
  en: Extract<Declaration, { kind: "enum" }>, name: string, packageNames: Set<string>,
): Children {
  const values = new Set<string>();
  if (!en.members.length) fail("empty enum");
  const members = en.members.map((member) => ({
    name: distinct(packageNames, name + exported(member.name), "package member"),
    token: quote(distinct(values, member.value, "enum wire value")),
  }));
  const width = Math.max(...members.map((member) => member.name.length));
  const constants = members.map((member) => `\t${member.name.padEnd(width)} ${name} = ${member.token}`).join("\n");
  const validity = en.open ? "" : `

func (x ${name}) valid() bool {
\tswitch x {
\tcase ${members.map((member) => member.name).join(", ")}:
\t\treturn true
\tdefault:
\t\treturn false
\t}
}`;
  const encodeGuard = en.open ? "" : `\tif !x.valid() {\n\t\treturn nil, errKind\n\t}\n`;
  return [declaration(name, "string", doc(name, en.doc)), `

const (
${constants}
)

${jsonMethods(name)}${validity}

func (x *${name}) decodeJSON(data []byte) error {
\tvalue, err := stringCodec().decode(data)
\tnext := ${name}(value)
\tif err != nil${en.open ? "" : " || !next.valid()"} {
\t\treturn errKind
\t}
\t*x = next
\treturn nil
}

func (x ${name}) encodeJSON() ([]byte, error) {
${encodeGuard}\treturn stringCodec().encode(string(x))
}`];
}

function selectTag(union: Union, models: readonly Model[]): Field[] {
  // Verify that the IR's discriminator uniquely matches the effective models.
  const candidates = models[0].fields.filter(({ wireName }) => {
    const seen = new Set<WireLiteral>();
    let optional = false;
    for (const model of models) {
      const field = model.fields.find((f) => f.wireName === wireName);
      if (field?.type.kind !== "literal" || seen.has(field.type.value) || (field.optional && optional)) {
        return false;
      }
      seen.add(field.type.value);
      optional ||= field.optional;
    }
    return true;
  });
  if (candidates.length !== 1 || candidates[0].wireName !== union.tag.wireName) {
    fail("missing or ambiguous discriminator");
  }
  return models.map((model) => model.fields.find((field) => field.wireName === union.tag.wireName)!);
}

function renderUnion(
  union: Union, name: string, names: TypeNames, declarations: ReadonlyMap<string, Declaration>,
): Children {
  if (union.variants.length < 2 || union.variants.length !== union.tag.values.length) fail("invalid union arity");
  const seen = new Set<string>();
  const models = union.variants.map((variant) => {
    if (variant.kind !== "ref") fail("non-reference object variant");
    distinct(seen, variant.name, "union variant");
    const model = declarations.get(variant.name);
    if (model?.kind !== "model") fail("non-model object variant");
    return model;
  });
  const tags = selectTag(union, models);
  const variantName = `${name}Variant`;
  const marker = `is${variantName}`;
  const markerMethods: string[] = [];
  const decodeCases: string[] = [];
  const encodeCases: string[] = [];
  for (const [index, model] of models.entries()) {
    const branch = typeName(names, model.name);
    const tag = tags[index];
    const entry = union.tag.values.find(({ variant }) => variant === model.name);
    if (tag.type.kind !== "literal" || !entry || entry.optional !== tag.optional || entry.value !== tag.type.value) {
      fail("inconsistent discriminator mapping");
    }
    const token = typeof entry.value === "boolean"
      ? `wireTag{kind: 'b', value: ${quote(String(entry.value))}}`
      : `wireTag{kind: 's', value: ${quote(entry.value)}}`;
    const selection = tag.optional ? `wireTag{}, ${token}` : token;
    markerMethods.push(`func (*${branch}) ${marker}() {\n}`);
    decodeCases.push(`\tcase ${selection}:
\t\tvar value ${branch}
\t\tif err := value.decodeObject(fields); err != nil {
\t\t\treturn err
\t\t}
\t\tx.variant = &value
\t\treturn nil`);
    encodeCases.push(`\tcase *${branch}:
\t\tif value != nil {
\t\t\treturn value.encodeJSON()
\t\t}`);
  }
  return [
    declaration(variantName, interfaceType([`${marker}()`]),
      `// ${variantName} is sealed to the generated alternatives for ${name}.\n`),
    `\n\n${markerMethods.join("\n\n")}\n\n`,
    declaration(name, struct([["variant", variantName]]), doc(name, union.doc)),
    `

// New${name} checks that the variant can be encoded for this union.
func New${name}(variant ${variantName}) (${name}, error) {
\tcandidate := ${name}{variant: variant}
\tif _, err := candidate.MarshalJSON(); err != nil {
\t\treturn ${name}{}, err
\t}
\treturn candidate, nil
}

// Variant returns the concrete alternative, or nil for an unset union.
func (x ${name}) Variant() ${variantName} {
\treturn x.variant
}

${jsonMethods(name)}

func (x *${name}) decodeJSON(data []byte) error {
\tfields, err := readObject(data)
\tif err != nil {
\t\treturn err
\t}
\ttag, err := readTag(fields, ${quote(union.tag.wireName)})
\tif err != nil {
\t\treturn err
\t}
\tswitch tag {
${decodeCases.join("\n")}
\tdefault:
\t\treturn errTag
\t}
}

func (x ${name}) encodeJSON() ([]byte, error) {
\tswitch value := x.variant.(type) {
${encodeCases.join("\n")}
\t}
\treturn nil, errVariant
}`];
}

function renderHooks(iface: HookInterface, names: TypeNames, packageNames: Set<string>): Children {
  const name = exported(iface.name);
  if (iface.operations.length === 0) fail("empty hook interface");
  const methods = new Set<string>();
  function operation(op: Operation): Children {
    const method = distinct(methods, exported(op.name), "hook method");
    const description = doc(method, op.doc).trimEnd();
    const signature = `${method}(context.Context, ${wire(op.request, names).go}) (${wire(op.response, names).go}, error)`;
    return description ? List({ children: [description, signature], hardline: true }) : signature;
  }
  if (iface.operations.length === 1) {
    return declaration(name, interfaceType([operation(iface.operations[0])]), doc(name, iface.doc));
  }
  const hooks = iface.operations.map((op) => ({
    name: distinct(packageNames, `${exported(op.name)}Hook`, "package member"),
    method: operation(op),
  }));
  return List({
    children: [
      ...hooks.map((hook) => declaration(hook.name, interfaceType([hook.method]), "")),
      declaration(name, interfaceType(hooks.map((hook) => hook.name)), doc(name, iface.doc)),
    ],
    doubleHardline: true,
  });
}

/** Render and validate the full artifact before invoking the output owner. */
export function renderGoContracts(graph: ContractGraph): string {
  const declarations = new Map<string, Declaration>();
  const names = new Map<string, string>();
  const packageNames = new Set(supportNames);
  for (const declaration of graph.declarations) {
    const name = distinct(packageNames, exported(declaration.name), "package member");
    declarations.set(declaration.name, declaration);
    names.set(declaration.name, name);
    if (declaration.kind === "union") distinct(packageNames, `${name}Variant`, "package member");
    if (declaration.kind === "union" || declaration.kind === "alias") {
      distinct(packageNames, `New${name}`, "package member");
    }
  }
  for (const iface of graph.interfaces) distinct(packageNames, exported(iface.name), "package member");
  checkValueCycles(graph.declarations);
  const sorted = [...graph.declarations].sort((a, b) => compare(a.name, b.name));
  const rendered = sorted.map((declaration) => {
    const name = typeName(names, declaration.name);
    switch (declaration.kind) {
      case "alias": return renderAlias(declaration, name, names);
      case "enum": return renderEnum(declaration, name, packageNames);
      case "model": return renderModel(declaration, name, names);
      case "union": return renderUnion(declaration, name, names, declarations);
      default: return fail("unsupported declaration");
    }
  });
  const hooks = [...graph.interfaces].sort((a, b) => compare(a.name, b.name))
    .map((iface) => renderHooks(iface, names, packageNames));
  const context = hooks.length ? '\t"context"\n' : "";
  const rootNames = new Set<string>();
  const roots = [...graph.roots].sort(compare).map((root) => typeName(names, distinct(rootNames, root, "root")));
  const operations = graph.interfaces.flatMap((iface) =>
    iface.operations.map((op) => `${exported(iface.name)}.${exported(op.name)}`)).sort(compare);
  const header = `// Copyright (c) Microsoft. All rights reserved.

// Code generated by @agent-hooks/emitter-go. DO NOT EDIT.

// Package draft contains transport-neutral Agent Hooks draft contracts.
// The draft can change without notice; this package is not covered by SDK SemVer.
// The normative schema and host enforce constraints beyond these wire types.
// Required literal members are implicit in Go values and always encoded.
`;
  const preamble = `// Draft schema roots: ${roots.join(", ")}.
// Draft operations: ${operations.join(", ")}.

import (
\t"bytes"
${context}\t"encoding/json"
\t"errors"
\t"fmt"
\t"math"
\t"sort"
\t"strconv"
\t"unicode/utf8"
)
`;
  const file = SourceFile({ path: "contracts.go", header }).children(
    List({ children: [preamble.trimEnd(), ...rendered, ...hooks, wireSupport], doubleHardline: true }),
  );
  const pkg = SourceDirectory({ path: "contracts/draft", name: "draft" }).children(file);
  const module = ModuleDirectory({ name: "github.com/responsibleai/agent-hooks/sdk/go" }).children(pkg);
  const { contents } = render(Output({}).children(module),
    { printWidth: 100, tabWidth: 8, useTabs: true });
  const [moduleOutput] = contents;
  if (contents.length !== 1 || moduleOutput.kind !== "directory" || moduleOutput.contents.length !== 1) {
    fail("expected one rendered Go package");
  }
  const [packageOutput] = moduleOutput.contents;
  if (packageOutput.kind !== "directory" || packageOutput.contents.length !== 1) {
    fail("expected one rendered Go source file");
  }
  const [output] = packageOutput.contents;
  if (!("contents" in output) || output.kind !== "file" || output.path !== "contracts/draft/contracts.go") {
    fail("expected one rendered contracts.go");
  }
  return output.contents;
}
