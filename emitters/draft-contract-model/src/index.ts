// Copyright (c) Microsoft. All rights reserved.

import { lstat, mkdir, realpath, rm, writeFile } from "node:fs/promises";
import { join, relative, resolve } from "node:path";
import {
  getDoc,
  isNeverType,
  isTemplateDeclaration,
  type EmitContext,
  type Enum,
  type Model,
  type ModelProperty,
  type Program,
  type Scalar,
  type Type,
} from "@typespec/compiler";
import { getExtensions, getJsonSchema } from "@typespec/json-schema";
import type {
  ContractGraph,
  Declaration,
  EnumMember,
  Field,
  HookInterface,
  ObjectTag,
  WireType,
} from "./contract.js";

export type * from "./contract.js";

const unknown: WireType = { kind: "json" };

export function checkValueCycles(types: readonly Declaration[]): void {
  const declarations = new Map(types.map((type) => [type.name, type]));
  const pending = new Set<string>();
  const complete = new Set<string>();

  function visitType(type: WireType): void {
    if (type.kind === "ref") visit(type.name);
    if (type.kind === "nullable") visitType(type.value);
  }

  function visit(name: string): void {
    if (complete.has(name)) return;
    if (pending.has(name)) fail(name, "recursive by-value type");
    const type = declarations.get(name);
    if (!type) fail(name, "unknown contract reference");
    pending.add(name);
    if (type.kind === "model") type.fields.forEach((field) => visitType(field.type));
    if (type.kind === "alias") visitType(type.type);
    pending.delete(name);
    complete.add(name);
  }

  // Collections and tagged variants use indirection in both emitters.
  for (const name of declarations.keys()) visit(name);
}

function fail(location: string, detail: string): never {
  throw new Error(`Cannot generate draft contracts at ${location}: ${detail}`);
}

function suffix(name: string): string {
  return name.replace(/^\$?([a-z])|_([a-z0-9])/g, (_, first, next) => (first ?? next).toUpperCase());
}

function nameOrder(a: { name?: string }, b: { name?: string }): number {
  const left = a.name ?? "";
  const right = b.name ?? "";
  return left < right ? -1 : left === right ? 0 : 1;
}

function unwrap(type: Type): Type {
  return type.kind === "ModelProperty" || type.kind === "UnionVariant" ? unwrap(type.type) : type;
}

function fields(model: Model): ModelProperty[] {
  const inherited = model.baseModel ? fields(model.baseModel) : [];
  const properties = new Map(inherited.map((property) => [property.name, property]));
  for (const [name, property] of model.properties) properties.set(name, property);
  return [...properties.values()];
}

function modelIndexer(model: Model): Model["indexer"] {
  return model.indexer ?? (model.baseModel ? modelIndexer(model.baseModel) : undefined);
}

function builtinScalar(type: Scalar, location: string): WireType {
  switch (type.name) {
    case "string":
    case "utcDateTime":
    case "offsetDateTime":
      return { kind: "string" };
    case "boolean":
      return { kind: "boolean" };
    case "integer":
      return { kind: "integer" };
    case "float64":
      return { kind: "float" };
  }
  if (type.baseScalar) return builtinScalar(type.baseScalar, location);
  return fail(location, `unsupported scalar ${type.name}`);
}

function tagFor(name: string, variants: readonly WireType[], declarations: ReadonlyMap<string, Declaration>): ObjectTag {
  const models = variants.map((variant) => {
    const model = variant.kind === "ref" && declarations.get(variant.name);
    if (!model || model.kind !== "model") return fail(name, "expected object variants");
    return model;
  });
  const first = models[0];
  if (!first) return fail(name, "empty union");

  const tags = first.fields.flatMap((firstField): ObjectTag[] => {
    const values: ObjectTag["values"][number][] = [];
    for (const variant of models) {
      const field = variant.fields.find(({ wireName }) => wireName === firstField.wireName);
      if (field?.type.kind !== "literal") return [];
      values.push({ variant: variant.name, value: field.type.value, optional: field.optional });
    }
    if (new Set(values.map(({ value }) => value)).size !== values.length ||
        values.filter(({ optional }) => optional).length > 1) return [];
    return [{ wireName: firstField.wireName, values }];
  });
  if (tags.length !== 1) return fail(name, `expected one unambiguous wire discriminator; found ${tags.length}`);
  return tags[0];
}

export function inspectDraftContracts(program: Program): ContractGraph {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) return fail("global namespace", "AgentHooks namespace is missing");
  const stringType = program.checker.getStdType("string");
  const roots: string[] = [];
  const names = new Map<Type, string>();
  const reservedNames = new Set<string>();
  const declarations = new Map<string, Declaration>();

  function enumMembers(type: Enum, location: string): EnumMember[] {
    if (type.members.size === 0) return fail(location, "empty enum");
    const seen = new Set<string>();
    return [...type.members.values()].map((member) => {
      const value = member.value ?? member.name;
      if (typeof value !== "string" || seen.has(value)) return fail(location, "non-string or duplicate enum wire value");
      seen.add(value);
      return { name: member.name, value, doc: getDoc(program, member) };
    });
  }

  function prohibitedKeys(type: Model, location: string): string[] {
    const keys = new Set<string>(type.baseModel ? prohibitedKeys(type.baseModel, location) : []);
    const exclusions = getExtensions(program, type).filter(({ key }) => key === "not");
    if (exclusions.length > 0) {
      const { value } = exclusions[0];
      // `not: { required: [key] }` forbids the presence of that member, even if null.
      if (exclusions.length !== 1 || typeof value !== "object" || value === null ||
          !("required" in value) || Object.keys(value).length !== 1 ||
          !Array.isArray(value.required) || value.required.length !== 1) {
        return fail(location, "unsupported JSON Schema member prohibition");
      }
      const key: unknown = value.required[0];
      if (typeof key !== "string") return fail(location, "invalid prohibited JSON Schema member name");
      keys.add(key);
    }
    return [...keys].sort();
  }

  function reference(
    type: Type,
    name: string,
    build: () => Declaration,
  ): WireType {
    const existing = names.get(type);
    if (existing) return { kind: "ref", name: existing };
    if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(name) || reservedNames.has(name)) {
      return fail(name, "invalid or duplicate declaration name");
    }
    names.set(type, name);
    reservedNames.add(name);
    declarations.set(name, build());
    return { kind: "ref", name };
  }

  function wire(source: Type, location: string): WireType {
    const type = unwrap(source);
    switch (type.kind) {
      case "String":
      case "Boolean":
        return { kind: "literal", value: type.value };
      case "EnumMember": {
        const value = type.value ?? type.name;
        if (typeof value !== "string") return fail(location, "numeric enum member");
        return { kind: "literal", value };
      }
      case "Intrinsic":
        if (type.name === "null") return { kind: "null" };
        if (type.name === "unknown") return unknown;
        return fail(location, `unsupported intrinsic ${type.name}`);
      case "Scalar": {
        const scalar = builtinScalar(type, location);
        const name = type.name;
        return type.namespace === namespace
          ? reference(type, name, () => ({ kind: "alias", name, doc: getDoc(program, type), type: scalar }))
          : scalar;
      }
      case "Enum": {
        const name = type.name;
        return reference(type, name, () => ({
          kind: "enum", name, doc: getDoc(program, type), members: enumMembers(type, name), open: false,
        }));
      }
      case "Model": {
        const isStdArray = program.checker.isStdType(type, "Array");
        const isStdRecord = program.checker.isStdType(type, "Record");
        if (type.indexer && (isStdArray || isStdRecord)) {
          return { kind: isStdArray ? "array" : "record", value: wire(type.indexer.value, `${location}Value`) };
        }
        const args = type.templateMapper?.args.map((argument) => {
          if (argument.entityKind !== "Type" || !("name" in argument) || typeof argument.name !== "string") {
            return fail(location, "unnamed template type argument");
          }
          return argument.name;
        }) ?? [];
        const name = type.name ? `${type.name}${args.join("")}` : location;
        return reference(type, name, () => {
          const doc = getDoc(program, type);
          const indexer = modelIndexer(type);
          if (indexer && indexer.key !== stringType) {
            return fail(name, "unsupported non-string model indexer");
          }
          const additional = !indexer ? unknown : isNeverType(indexer.value)
            ? null : wire(indexer.value, `${name}Value`);
          const prohibited = prohibitedKeys(type, name);
          const properties: Field[] = fields(type).map((field) => ({
            wireName: field.name,
            optional: field.optional,
            type: wire(field.type, `${name}${suffix(field.name)}`),
            doc: getDoc(program, field),
          }));
          const prohibitedSet = new Set(prohibited);
          if (properties.some((property) => prohibitedSet.has(property.wireName))) {
            return fail(name, "declared member is also prohibited");
          }
          if (properties.length === 0 && additional !== null && indexer && prohibited.length === 0) {
            return { kind: "alias", name, doc, type: { kind: "record", value: additional } };
          }
          return { kind: "model", name, doc, fields: properties, additional, prohibitedKeys: prohibited };
        });
      }
      case "Union": {
        const variants = [...type.variants.values()].map((variant) => ({
          variant, type: unwrap(variant.type),
        }));
        const choices = variants.map((variant) => variant.type);
        const nonNull = choices.filter((choice) => choice.kind !== "Intrinsic" || choice.name !== "null");
        const name = type.name || location;
        if (nonNull.length === 1 && choices.length === 2) {
          const nullable = (): WireType => ({ kind: "nullable", value: wire(nonNull[0], location) });
          return type.name
            ? reference(type, name, () => ({ kind: "alias", name, doc: getDoc(program, type), type: nullable() }))
            : nullable();
        }
        return reference(type, name, () => {
          const doc = getDoc(program, type);
          if (choices.includes(stringType)) {
            const known = variants.filter((variant) => variant.type !== stringType);
            if (known.length === 0 || known.length !== choices.length - 1) {
              return fail(name, "expected known members and a single open string alternative");
            }
            const first = known[0].type;
            const seenValues = new Set<string>();
            const members = known.length === 1 && first.kind === "Enum"
              ? enumMembers(first, name)
              : known.map(({ variant, type: member }) => {
                if (typeof variant.name !== "string" || member.kind !== "String") {
                  return fail(name, "expected named string literals in an open value set");
                }
                if (seenValues.has(member.value)) {
                  return fail(name, "duplicate open value set wire value");
                }
                seenValues.add(member.value);
                return { name: variant.name, value: member.value, doc: getDoc(program, variant) };
              });
            return { kind: "enum", name, doc, members, open: true };
          }
          const branches = choices.map((choice, index) => wire(choice, `${name}Variant${index + 1}`));
          return { kind: "union", name, doc, variants: branches, tag: tagFor(name, branches, declarations) };
        });
      }
      default:
        return fail(location, `unsupported wire type ${type.kind}`);
    }
  }

  for (const type of [...namespace.models.values(), ...namespace.enums.values(), ...namespace.unions.values()].sort(nameOrder)) {
    if (!getJsonSchema(program, type) || isTemplateDeclaration(type)) continue;
    if (!type.name) return fail("schema roots", "unnamed root");
    const root = wire(type, type.name);
    if (root.kind !== "ref") return fail(type.name, "expected a named root");
    roots.push(root.name);
  }
  const interfaces: HookInterface[] = [];
  for (const name of ["Interceptor", "ApprovalResolver"]) {
    const iface = namespace.interfaces.get(name);
    if (!iface) return fail(name, "missing interface");
    const operations = [...iface.operations.values()].map((op) => {
      const [parameter] = op.parameters.properties.values();
      if (op.parameters.properties.size !== 1 || parameter.optional || isTemplateDeclaration(op)) {
        return fail(`${name}.${op.name}`, "expected exactly one required concrete request parameter");
      }
      return {
        name: op.name,
        doc: getDoc(program, op),
        request: wire(parameter.type, `${suffix(op.name)}Request`),
        response: wire(op.returnType, `${suffix(op.name)}Response`),
      };
    });
    interfaces.push({ name, doc: getDoc(program, iface), operations });
  }
  return { roots, declarations: [...declarations.values()].sort(nameOrder), interfaces };
}

const outputs = {
  go: { directory: ["sdk", "go", "contracts", "draft"], file: "contracts.go" },
};

async function checkDirectory(path: string): Promise<void> {
  try {
    if (!(await lstat(path)).isDirectory()) throw new Error(`Generated output path is not a real directory: ${path}`);
  } catch (error) {
    if (!(error instanceof Error && "code" in error && error.code === "ENOENT")) throw error;
  }
}

export async function writeDraftContract(
  context: EmitContext,
  target: keyof typeof outputs,
  fileName: string,
  content: string,
): Promise<void> {
  if (context.program.compilerOptions.noEmit) return;
  const output = outputs[target];
  const projectRoot = resolve(context.program.projectRoot, "..", "..");
  const root = await realpath(projectRoot);
  const configured = resolve(context.emitterOutputDir);
  const owned = join(root, ...output.directory);
  const configuredIsOwned = relative(owned, configured) === "" ||
    relative(join(projectRoot, ...output.directory), configured) === "";
  if (fileName !== output.file || !configuredIsOwned) {
    throw new Error(`Refusing to replace unowned ${target} draft contract output`);
  }
  let ancestor = root;
  for (const directory of output.directory) {
    ancestor = join(ancestor, directory);
    await checkDirectory(ancestor);
  }
  await rm(owned, { recursive: true, force: true });
  await mkdir(owned, { recursive: true });
  await writeFile(join(owned, fileName), content, "utf8");
}
