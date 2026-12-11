// Copyright (c) Microsoft. All rights reserved.

import { basename, dirname } from "node:path";
import {
  getDiscriminator,
  getDiscriminatedUnion,
  getDoc,
  getEncode,
  getFormat,
  getMaxItems,
  getMaxLength,
  getMaxValueAsNumeric,
  getMaxValueExclusiveAsNumeric,
  getMinItems,
  getMinLength,
  getMinValueAsNumeric,
  getMinValueExclusiveAsNumeric,
  getPattern,
  isArrayModelType,
  isNeverType,
  isTemplateDeclaration,
  type DecoratorApplication,
  type Enum,
  type EnumMember as TspEnumMember,
  type Model,
  type ModelProperty,
  type Namespace,
  type Numeric,
  type Operation as TspOperation,
  type Program,
  type Scalar,
  type Type,
} from "@typespec/compiler";
import {
  getContains,
  getContentEncoding,
  getContentMediaType,
  getContentSchema,
  getExtensions,
  getJsonSchema,
  getMaxContains,
  getMaxProperties,
  getMinContains,
  getMinProperties,
  getMultipleOf,
  getMultipleOfAsNumeric,
  getPrefixItems,
  getUniqueItems,
  isOneOf,
} from "@typespec/json-schema";
import type {
  ContractGraph,
  Declaration,
  EnumLiteralRef,
  EnumMember,
  Field,
  HookInterface,
  JcsRequiredMember,
  ObjectTag,
  PointMetadata,
  PointTransformTarget,
  WireConstraints,
  WireLiteral,
  WireType,
} from "./contract.js";
import { compilePattern } from "./pattern-compiler.js";

export type * from "./contract.js";

const unknown: WireType = { kind: "json" };
const SPEC_WIRE_PATTERN = /^agent-hooks\/(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/;
const TRANSFORM_VERDICT = "TransformVerdict";
const HOOK_TRANSFORM_SUFFIX = "HookTransform";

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

  // Collections and tagged variants use indirection in the Rust emitter.
  for (const name of declarations.keys()) visit(name);
}

function fail(location: string, detail: string): never {
  throw new Error(`Cannot generate Rust contracts at ${location}: ${detail}`);
}

function suffix(name: string): string {
  return name.replace(/^\$?([a-z])|_([a-z0-9])/g, (_, first, next) => (first ?? next).toUpperCase());
}

function pascalFromWire(value: string): string {
  const parts = value.match(/[A-Za-z0-9]+/g);
  if (!parts) fail(value, "empty wire identifier");
  return parts.map((part) => part[0].toUpperCase() + part.slice(1)).join("");
}

function nameOrder(a: { name?: string }, b: { name?: string }): number {
  const left = a.name ?? "";
  const right = b.name ?? "";
  return left < right ? -1 : left === right ? 0 : 1;
}

function unwrap(type: Type): Type {
  return type.kind === "ModelProperty" || type.kind === "UnionVariant" ? unwrap(type.type) : type;
}

function literalValue(type: Type | undefined): WireLiteral | undefined {
  if (!type) return undefined;
  const unwrapped = unwrap(type);
  if (unwrapped.kind === "String" || unwrapped.kind === "Boolean") return unwrapped.value;
  if (unwrapped.kind === "EnumMember") {
    const value = unwrapped.value ?? unwrapped.name;
    if (typeof value === "string") return value;
  }
  return undefined;
}

function fields(model: Model): ModelProperty[] {
  const inherited = model.baseModel ? fields(model.baseModel) : [];
  const properties = new Map(inherited.map((property) => [property.name, property]));
  for (const [name, property] of model.properties) properties.set(name, property);
  return [...properties.values()];
}

function isDateTimeScalar(scalar: Scalar): boolean {
  let current: Scalar | undefined = scalar;
  while (current) {
    if (current.name === "utcDateTime" || current.name === "offsetDateTime") return true;
    current = current.baseScalar;
  }
  return false;
}

function builtinScalar(type: Scalar, location: string, minValue?: number): WireType {
  switch (type.name) {
    case "string":
    case "utcDateTime":
    case "offsetDateTime":
      return { kind: "string" };
    case "boolean":
      return { kind: "boolean" };
    case "integer":
      return { kind: "integer", unsigned: minValue !== undefined && minValue >= 0 };
    case "float64":
      return { kind: "float" };
  }
  if (type.baseScalar) return builtinScalar(type.baseScalar, location, minValue);
  return fail(location, `unsupported scalar ${type.name}`);
}

function numericToExactNumber(value: Numeric | undefined, location: string): number | undefined {
  if (value === undefined) return undefined;
  const num = value.asNumber();
  if (num === null || !Number.isFinite(num)) {
    fail(location, `non-finite or out-of-range numeric constraint ${value.toString()}`);
  }
  return num;
}

function scalarChain(type: Type): Scalar[] {
  const scalars: Scalar[] = [];
  let current: Type | undefined = nullableInner(unwrap(type)) ?? unwrap(type);
  while (current?.kind === "Scalar") {
    scalars.push(current);
    current = current.baseScalar;
  }
  return scalars;
}

function nullableInner(type: Type): Type | undefined {
  if (type.kind !== "Union") return undefined;
  const variants = [...type.variants.values()].map((v) => unwrap(v.type));
  const nonNull = variants.filter((v) => v.kind !== "Intrinsic" || v.name !== "null");
  if (variants.length === 2 && nonNull.length === 1) return nonNull[0];
  return undefined;
}

function spreadSource(model: Model): Model | undefined {
  if (model.properties.size === 0 || model.indexer) return undefined;
  const sources = new Set([...model.properties.values()].map((property) => property.sourceProperty?.model));
  const [source] = sources;
  if (!source || isTemplateDeclaration(source) || source.templateMapper) return undefined;
  return sources.size === 1 && source.name && source.properties.size === model.properties.size ? source : undefined;
}

function contractAliases(program: Program, namespace: Namespace): Map<Model, Model> {
  const aliases = new Map<Model, Model>();
  for (const model of namespace.models.values()) {
    if (isTemplateDeclaration(model) || !getJsonSchema(program, model)) continue;
    const source = spreadSource(model);
    if (source?.namespace === namespace && !getJsonSchema(program, source)) {
      if (aliases.has(source)) {
        fail(source.name, "copied by more than one @jsonSchema root");
      }
      aliases.set(source, model);
    }
  }
  return aliases;
}

function transformVerdictName(args: readonly object[]): string {
  const [argument] = args;
  const name = argument && "name" in argument && typeof argument.name === "string" ? argument.name : "";
  if (args.length !== 1 || !name.endsWith(HOOK_TRANSFORM_SUFFIX)) {
    fail(
      `${TRANSFORM_VERDICT}<${name || "?"}>`,
      `expected one *${HOOK_TRANSFORM_SUFFIX} argument`,
    );
  }
  return `${name.slice(0, -HOOK_TRANSFORM_SUFFIX.length)}${TRANSFORM_VERDICT}`;
}

function resolveSpecVersion(program: Program, namespace: Namespace): { edition: string; specVersion: string } {
  const readSpecLiteral = (model: Model | undefined, label: string): string => {
    const prop = model?.properties.get("spec");
    const val = prop ? literalValue(prop.type) : undefined;
    if (typeof val !== "string" || !SPEC_WIRE_PATTERN.test(val)) {
      fail(label, `spec must be a literal agent-hooks/<edition> string, found ${String(val)}`);
    }
    return val;
  };

  const contextSpec = readSpecLiteral(namespace.models.get("ContextMetadata"), "ContextMetadata");
  const declSpec = readSpecLiteral(namespace.models.get("HostDeclaration"), "HostDeclaration");
  if (declSpec !== contextSpec) {
    fail("HostDeclaration.spec", `(${declSpec}) must match ContextMetadata.spec (${contextSpec})`);
  }
  for (const model of namespace.models.values()) {
    if (isTemplateDeclaration(model) || !model.properties.has("spec")) continue;
    const modelSpec = readSpecLiteral(model, model.name || "<anonymous>");
    if (modelSpec !== contextSpec) {
      fail(`${model.name || "<anonymous>"}.spec`, `(${modelSpec}) must match ContextMetadata.spec (${contextSpec})`);
    }
  }
  const edition = contextSpec.slice("agent-hooks/".length);
  if (program.projectRoot) {
    let cursor = program.projectRoot;
    for (let i = 0; i < 4; i += 1) {
      if (basename(dirname(cursor)) === "spec") {
        const dirBundle = basename(cursor);
        if (dirBundle !== edition) {
          fail(
            `spec/${dirBundle}`,
            `spec directory requires wire version 'agent-hooks/${dirBundle}', but TypeSpec declares '${contextSpec}'`,
          );
        }
        break;
      }
      const parent = dirname(cursor);
      if (parent === cursor) break;
      cursor = parent;
    }
  }
  return { edition, specVersion: contextSpec };
}

const SCHEMA_DOC_ANNOTATION_KEYS = new Set(["title", "description"]);

function isPlainJsonObject(value: object): boolean {
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

function stripDocAnnotations(value: unknown, location: string, inPropertiesMap = false): unknown {
  if (Array.isArray(value)) {
    return value.map((item) => stripDocAnnotations(item, location, false));
  }
  if (typeof value === "object" && value !== null) {
    if (!isPlainJsonObject(value)) {
      fail(location, "unsupported non-plain object in JSON Schema extension");
    }
    const source = value as Record<string, unknown>;
    const out = Object.create(null) as Record<string, unknown>;
    for (const key of Object.keys(source)) {
      if (!inPropertiesMap && SCHEMA_DOC_ANNOTATION_KEYS.has(key)) continue;
      Object.defineProperty(out, key, {
        value: stripDocAnnotations(source[key], location, !inPropertiesMap && key === "properties"),
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }
    return out;
  }
  return value;
}

function deepEqualJson(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== typeof b || a === null || b === null) return false;
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return false;
    return a.every((item, idx) => deepEqualJson(item, b[idx]));
  }
  if (typeof a === "object" && typeof b === "object") {
    if (!isPlainJsonObject(a) || !isPlainJsonObject(b)) return false;
    const aKeys = Object.keys(a as Record<string, unknown>);
    const bKeys = Object.keys(b as Record<string, unknown>);
    if (aKeys.length !== bKeys.length) return false;
    return aKeys.every(
      (key) =>
        Object.prototype.hasOwnProperty.call(b, key) &&
        deepEqualJson((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]),
    );
  }
  return false;
}

export function verifyInterceptionRecordAllOf(value: unknown, location: string): readonly string[] {
  const normalized = stripDocAnnotations(value, location);
  if (!Array.isArray(normalized) || normalized.length !== 2) {
    fail(location, "InterceptionRecord allOf must contain exactly 2 rules");
  }
  const rule0 = normalized[0] as Record<string, unknown> | null;
  const r0If = rule0?.if as Record<string, unknown> | undefined;
  const r0Props = r0If?.properties as Record<string, unknown> | undefined;
  const r0Comp = r0Props?.composition as Record<string, unknown> | undefined;
  const r0CompProps = r0Comp?.properties as Record<string, unknown> | undefined;
  const r0Prof = r0CompProps?.profile as Record<string, unknown> | undefined;
  const profiles = r0Prof?.enum;

  if (
    !Array.isArray(profiles) ||
    profiles.length === 0 ||
    !profiles.every((p): p is string => typeof p === "string" && p.length > 0) ||
    new Set(profiles).size !== profiles.length
  ) {
    fail(location, "InterceptionRecord allOf rule 0 profile enum changed shape; update emitter validation");
  }

  const expected = [
    {
      if: {
        properties: {
          composition: {
            type: "object",
            properties: {
              profile: {
                enum: profiles,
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
      if: {
        properties: {
          identity_provider: {
            const: null,
          },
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

  if (!deepEqualJson(normalized, expected)) {
    fail(location, "InterceptionRecord allOf conditional shape changed; update emitter validation");
  }

  return [...profiles];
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
      const lit = field.type.value;
      const variantName = typeof lit === "string"
        ? (field.type.enumRef ? field.type.enumRef.memberName : pascalFromWire(lit))
        : (variant.name.endsWith(name) && variant.name.length > name.length
          ? variant.name.slice(0, -name.length)
          : variant.name);
      values.push({
        variant: variant.name,
        variantName,
        value: lit,
        optional: field.optional,
      });
    }
    if (
      new Set(values.map(({ value }) => value)).size !== values.length ||
      new Set(values.map(({ variantName }) => variantName)).size !== values.length ||
      values.filter(({ optional }) => optional).length > 1
    ) {
      return [];
    }
    return [{ wireName: firstField.wireName, values }];
  });
  if (tags.length !== 1) return fail(name, `expected one unambiguous wire discriminator; found ${tags.length}`);
  return tags[0];
}

function findTransformModel(pointName: string, responseModel: Model): Model | undefined {
  const verdictProp = responseModel.properties.get("verdict");
  if (!verdictProp) fail(responseModel.name, `missing verdict property for ${pointName}`);
  const verdictType = unwrap(verdictProp.type);
  if (verdictType.kind !== "Union") fail(responseModel.name, `verdict must be a union for ${pointName}`);
  const variants = [...verdictType.variants.values()].map((v) => unwrap(v.type));
  const transformVariants: Model[] = [];
  for (const variant of variants) {
    if (variant.kind !== "Model") fail(responseModel.name, "verdict variants must be models");
    const decision = literalValue(variant.properties.get("decision")?.type);
    const hasTransform = variant.properties.has("transform");
    if (decision === "transform") {
      if (!hasTransform) fail(responseModel.name, `transform verdict missing transform property for ${pointName}`);
      transformVariants.push(variant);
    } else if (hasTransform) {
      fail(responseModel.name, `non-transform verdict declares transform property for ${pointName}`);
    }
  }
  if (transformVariants.length === 0) return undefined;
  if (transformVariants.length > 1) fail(responseModel.name, `multiple transform variants for ${pointName}`);
  const transformModel = unwrap(transformVariants[0].properties.get("transform")!.type);
  if (transformModel.kind !== "Model" || transformModel.properties.size !== 1) {
    fail(responseModel.name, `transform payload for ${pointName} must be a single-property model`);
  }
  return transformModel;
}

function findUniqueRequestPath(
  program: Program,
  member: string,
  requestModel: Model,
  ownerName: string,
): readonly string[] {
  const paths: string[][] = [];
  if (requestModel.properties.has(member)) paths.push([member]);
  for (const prop of requestModel.properties.values()) {
    if (prop.optional) continue;
    const propType = unwrap(prop.type);
    if (propType.kind !== "Model" || isArrayModelType(program, propType)) continue;
    if (propType.properties.has(member)) paths.push([prop.name, member]);
  }
  if (paths.length !== 1) {
    fail(
      ownerName,
      `transform member "${member}" must resolve to a unique path in ${requestModel.name}, found ${paths.length}`,
    );
  }
  return paths[0];
}

function jcsRequiredMembersFor(program: Program, requestModel: Model): readonly JcsRequiredMember[] {
  const requiredTop = fields(requestModel)
    .filter((prop) => !prop.optional)
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));

  return requiredTop.map((prop) => {
    const propType = unwrap(prop.type);
    if (
      propType.kind === "Model" &&
      !isArrayModelType(program, propType) &&
      !(propType.properties.size === 0 && propType.indexer)
    ) {
      const subfields = fields(propType)
        .filter((sub) => !sub.optional)
        .map((sub) => sub.name)
        .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
      if (subfields.length > 0) {
        return { key: prop.name, subfields };
      }
    }
    return { key: prop.name, subfields: null };
  });
}

export function inspectContracts(program: Program): ContractGraph {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) return fail("global namespace", "AgentHooks namespace is missing");

  const { edition, specVersion } = resolveSpecVersion(program, namespace);
  const stringType = program.checker.getStdType("string");
  const aliases = contractAliases(program, namespace);
  const transformVerdictTemplate = namespace.models.get(TRANSFORM_VERDICT);
  if (!transformVerdictTemplate || !isTemplateDeclaration(transformVerdictTemplate)) {
    fail(TRANSFORM_VERDICT, "missing template AgentHooks.TransformVerdict<TTransform>");
  }
  const transformVerdictNode = transformVerdictTemplate.node;
  const payloadTimestampScalar = namespace.scalars.get("payloadTimestamp");

  const roots: string[] = [];
  const names = new Map<Type, string>();
  const reservedNames = new Set<string>();
  const declarations = new Map<string, Declaration>();

  function canonical(type: Type): Type {
    return type.kind === "Model" ? aliases.get(type) ?? type : type;
  }

  function enumMembers(type: Enum, location: string): EnumMember[] {
    return [...type.members.values()].map((member) => {
      const value = member.value ?? member.name;
      if (typeof value !== "string") return fail(location, "numeric enum member");
      return { name: member.name, value, doc: getDoc(program, member) };
    });
  }

  function isOpenStringUnion(type: Type): boolean {
    if (type.kind !== "Union") return false;
    const choices = [...type.variants.values()].map((v) => unwrap(v.type));
    return choices.includes(stringType);
  }

  const COMMON_DECORATORS = new Set([
    "docFromCommentDecorator",
    "@doc",
    "@summary",
    "@jsonSchema",
    "@id",
    "@baseUri",
    "@errorsDoc",
    "@returnsDoc",
  ]);
  const ALLOWED_DECORATORS: Record<string, ReadonlySet<string>> = {
    Model: new Set([...COMMON_DECORATORS, "indexerDecorator", "@extension"]),
    ModelProperty: new Set([
      ...COMMON_DECORATORS,
      "@minValue",
      "@maxValue",
      "@minLength",
      "@maxLength",
      "@pattern",
      "@minItems",
      "@maxItems",
      "@uniqueItems",
    ]),
    Scalar: new Set([
      ...COMMON_DECORATORS,
      "@minValue",
      "@maxValue",
      "@minLength",
      "@maxLength",
      "@pattern",
    ]),
    Enum: COMMON_DECORATORS,
    EnumMember: COMMON_DECORATORS,
    Union: COMMON_DECORATORS,
    UnionVariant: COMMON_DECORATORS,
  };

  function decoratorName(app: DecoratorApplication): string {
    return app.definition?.name ?? app.decorator.name ?? "<unknown>";
  }

  function checkUnsupportedTarget(target: Type, location: string): void {
    if (getMinValueExclusiveAsNumeric(program, target) !== undefined) {
      fail(location, "unsupported @minValueExclusive constraint");
    }
    if (getMaxValueExclusiveAsNumeric(program, target) !== undefined) {
      fail(location, "unsupported @maxValueExclusive constraint");
    }
    if (
      getMultipleOfAsNumeric(program, target) !== undefined ||
      getMultipleOf(program, target) !== undefined
    ) {
      fail(location, "unsupported @multipleOf constraint");
    }
    if (getMinProperties(program, target) !== undefined) {
      fail(location, "unsupported @minProperties constraint");
    }
    if (getMaxProperties(program, target) !== undefined) {
      fail(location, "unsupported @maxProperties constraint");
    }
    if (
      getContains(program, target) !== undefined ||
      getMinContains(program, target) !== undefined ||
      getMaxContains(program, target) !== undefined
    ) {
      fail(location, "unsupported @contains constraint");
    }
    if (getPrefixItems(program, target) !== undefined) {
      fail(location, "unsupported @prefixItems constraint");
    }
    if (
      getContentEncoding(program, target) !== undefined ||
      getContentMediaType(program, target) !== undefined ||
      getContentSchema(program, target) !== undefined
    ) {
      fail(location, "unsupported content metadata constraint");
    }
    if (isOneOf(program, target)) {
      fail(location, "unsupported @oneOf constraint");
    }
    if (getFormat(program, target) !== undefined) {
      fail(location, "unsupported @format constraint");
    }
    if (
      (target.kind === "ModelProperty" || target.kind === "Scalar") &&
      getEncode(program, target) !== undefined
    ) {
      fail(location, "unsupported @encode constraint");
    }
    if (getDiscriminator(program, target) !== undefined) {
      fail(location, "unsupported @discriminator constraint");
    }
    if (target.kind === "Union" && getDiscriminatedUnion(program, target)[0] !== undefined) {
      fail(location, "unsupported @discriminated constraint");
    }
    if (target.kind !== "Model" && getExtensions(program, target).length > 0) {
      fail(location, `unsupported @extension on ${location}`);
    }
    const allowed = ALLOWED_DECORATORS[target.kind];
    if (allowed && "decorators" in target && Array.isArray(target.decorators)) {
      for (const app of target.decorators) {
        const name = decoratorName(app);
        if (!allowed.has(name)) {
          fail(location, `unsupported decorator ${name}`);
        }
      }
    }
  }

  function extractScalarConstraints(scalar: Scalar, location: string): WireConstraints {
    const chain = scalarChain(scalar);
    for (const s of chain) checkUnsupportedTarget(s, location);
    let minNum: Numeric | undefined;
    let maxNum: Numeric | undefined;
    let minLength: number | undefined;
    let maxLength: number | undefined;
    let pattern: string | undefined;
    for (const s of chain) {
      minNum ??= getMinValueAsNumeric(program, s);
      maxNum ??= getMaxValueAsNumeric(program, s);
      minLength ??= getMinLength(program, s);
      maxLength ??= getMaxLength(program, s);
      pattern ??= getPattern(program, s);
    }
    const minValue = numericToExactNumber(minNum, location);
    const maxValue = numericToExactNumber(maxNum, location);
    const minValueRaw = minNum?.toString();
    const maxValueRaw = maxNum?.toString();
    if (pattern !== undefined) {
      compilePattern(pattern);
    }
    const dateTime = isDateTimeScalar(scalar);
    return {
      ...(minValue !== undefined ? { minValue, minValueRaw } : {}),
      ...(maxValue !== undefined ? { maxValue, maxValueRaw } : {}),
      ...(minLength !== undefined ? { minLength } : {}),
      ...(maxLength !== undefined ? { maxLength } : {}),
      ...(pattern !== undefined ? { pattern } : {}),
      ...(dateTime ? { dateTime: true } : {}),
    };
  }

  function extractPropertyConstraints(property: ModelProperty, location: string): WireConstraints | undefined {
    const propChain: ModelProperty[] = [];
    let cursor: Type = property;
    while (cursor.kind === "ModelProperty") {
      propChain.push(cursor);
      cursor = cursor.type;
    }
    for (const p of propChain) checkUnsupportedTarget(p, location);

    const unwrapped = unwrap(property.type);
    const inner = nullableInner(unwrapped) ?? unwrapped;
    const elem = inner.kind === "Model" && inner.name === "Array" && inner.indexer
      ? unwrap(inner.indexer.value)
      : undefined;

    for (const s of scalarChain(inner)) checkUnsupportedTarget(s, location);
    if (elem) {
      for (const s of scalarChain(elem)) {
        checkUnsupportedTarget(s, `${location}[]`);
        if (
          getPattern(program, s) !== undefined ||
          getMinLength(program, s) !== undefined ||
          getMaxLength(program, s) !== undefined ||
          getMinValueAsNumeric(program, s) !== undefined ||
          getMaxValueAsNumeric(program, s) !== undefined
        ) {
          fail(location, "unsupported constraint on array item scalar");
        }
      }
    }

    function fromPropOrScalar<T>(getter: (p: Program, t: Type) => T | undefined): T | undefined {
      for (const p of propChain) {
        const val = getter(program, p);
        if (val !== undefined) return val;
      }
      for (const s of scalarChain(inner)) {
        const val = getter(program, s);
        if (val !== undefined) return val;
      }
      return undefined;
    }

    const minNum = fromPropOrScalar(getMinValueAsNumeric);
    const maxNum = fromPropOrScalar(getMaxValueAsNumeric);
    const minValue = numericToExactNumber(minNum, location);
    const maxValue = numericToExactNumber(maxNum, location);
    const minValueRaw = minNum?.toString();
    const maxValueRaw = maxNum?.toString();
    const minLength = fromPropOrScalar(getMinLength);
    const maxLength = fromPropOrScalar(getMaxLength);
    const pattern = fromPropOrScalar(getPattern);
    const minItems = fromPropOrScalar(getMinItems);
    const maxItems = fromPropOrScalar(getMaxItems);
    const uniqueItems = fromPropOrScalar(getUniqueItems);

    if (pattern !== undefined) {
      compilePattern(pattern);
    }
    if (uniqueItems) {
      const validUniqueElement =
        elem !== undefined &&
        (isOpenStringUnion(elem) ||
          elem.kind === "Enum" ||
          (elem.kind === "Scalar" && elem.name === "string"));
      if (!validUniqueElement) {
        fail(location, "@uniqueItems is only supported on string or string-enum arrays");
      }
    }

    const dateTime = inner.kind === "Scalar" && isDateTimeScalar(inner);
    const result: WireConstraints = {
      ...(minValue !== undefined ? { minValue, minValueRaw } : {}),
      ...(maxValue !== undefined ? { maxValue, maxValueRaw } : {}),
      ...(minLength !== undefined ? { minLength } : {}),
      ...(maxLength !== undefined ? { maxLength } : {}),
      ...(pattern !== undefined ? { pattern } : {}),
      ...(minItems !== undefined ? { minItems } : {}),
      ...(maxItems !== undefined ? { maxItems } : {}),
      ...(uniqueItems ? { uniqueItems: true } : {}),
      ...(dateTime ? { dateTime: true } : {}),
    };
    return Object.keys(result).length > 0 ? result : undefined;
  }

  function extractModelExtensions(
    type: Model,
    isDictionary: boolean,
    location: string,
  ): {
    prohibitedKeys: string[];
    keyPattern?: string;
    recordAllOfProfiles?: readonly string[];
  } {
    const prohibitedKeys: string[] = [];
    let keyPattern: string | undefined;
    let recordAllOfProfiles: readonly string[] | undefined;

    for (const ext of getExtensions(program, type)) {
      const normalized = stripDocAnnotations(ext.value, location);
      const value = normalized as Record<string, unknown> | null;
      if (ext.key === "not" && !isDictionary) {
        if (
          typeof value !== "object" ||
          value === null ||
          !Array.isArray(value.required) ||
          value.required.length !== 1 ||
          typeof value.required[0] !== "string" ||
          !deepEqualJson(normalized, { required: [value.required[0]] })
        ) {
          fail(location, "unsupported JSON Schema 'not' extension");
        }
        prohibitedKeys.push(value.required[0]);
      } else if (ext.key === "propertyNames" && isDictionary) {
        if (
          typeof value !== "object" ||
          value === null ||
          typeof value.pattern !== "string" ||
          !deepEqualJson(normalized, { pattern: value.pattern })
        ) {
          fail(location, "unsupported JSON Schema 'propertyNames' extension");
        }
        compilePattern(value.pattern);
        keyPattern = value.pattern;
      } else if (ext.key === "allOf" && type.name === "InterceptionRecord") {
        recordAllOfProfiles = verifyInterceptionRecordAllOf(ext.value, location);
      } else {
        fail(location, `unsupported JSON Schema @extension(${JSON.stringify(ext.key)})`);
      }
    }
    return { prohibitedKeys, keyPattern, recordAllOfProfiles };
  }

  function reference(type: Type, name: string, build: () => Declaration): WireType {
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

  function literalEnumRef(source: Type): EnumLiteralRef | undefined {
    let cursor = source;
    while (cursor.kind === "ModelProperty") cursor = cursor.type;
    if (cursor.kind === "EnumMember") {
      wire(cursor.enum, cursor.enum.name);
      return { enumName: cursor.enum.name, memberName: cursor.name };
    }
    if (cursor.kind === "UnionVariant" && typeof cursor.name === "string" && isOpenStringUnion(cursor.union) && cursor.union.name) {
      wire(cursor.union, cursor.union.name);
      return { enumName: cursor.union.name, memberName: cursor.name };
    }
    return undefined;
  }

  function wire(source: Type, location: string, inheritedMinValue?: number): WireType {
    const enumRef = literalEnumRef(source);
    const type = canonical(unwrap(source));
    switch (type.kind) {
      case "String":
      case "Boolean":
        return { kind: "literal", value: type.value, ...(enumRef ? { enumRef } : {}) };
      case "EnumMember": {
        const value = type.value ?? type.name;
        if (typeof value !== "string") return fail(location, "numeric enum member");
        return { kind: "literal", value, ...(enumRef ? { enumRef } : {}) };
      }
      case "Intrinsic":
        if (type.name === "null") return { kind: "null" };
        if (type.name === "unknown") return unknown;
        return fail(location, `unsupported intrinsic ${type.name}`);
      case "Scalar": {
        if (type === payloadTimestampScalar) {
          return { kind: "timestamp" };
        }
        const scalarConstraints = extractScalarConstraints(type, location);
        const effMin = inheritedMinValue ?? scalarConstraints.minValue;
        const scalar = builtinScalar(type, location, effMin);
        const name = type.name;
        if (type.namespace === namespace) {
          return reference(type, name, () => ({
            kind: "alias",
            name,
            doc: getDoc(program, type),
            type: scalar,
            ...(Object.keys(scalarConstraints).length > 0 ? { constraints: scalarConstraints } : {}),
          }));
        }
        return scalar;
      }
      case "Enum": {
        const name = type.name;
        return reference(type, name, () => {
          checkUnsupportedTarget(type, name);
          for (const member of type.members.values()) {
            checkUnsupportedTarget(member, `${name}.${member.name}`);
          }
          return {
            kind: "enum",
            name,
            doc: getDoc(program, type),
            members: enumMembers(type, name),
            open: false,
          };
        });
      }
      case "Model": {
        if (type.indexer && (type.name === "Array" || type.name === "Record") && type.namespace !== namespace) {
          return {
            kind: type.name === "Array" ? "array" : "record",
            value: wire(type.indexer.value, `${location}Value`),
          };
        }
        const args = type.templateMapper?.args.map((argument) => {
          if (argument.entityKind !== "Type" || !("name" in argument) || typeof argument.name !== "string") {
            return fail(location, "unnamed template type argument");
          }
          return argument;
        });
        const name = args && type.node === transformVerdictNode
          ? transformVerdictName(args)
          : type.name
            ? `${type.name}${(args ?? []).map((a) => a.name).join("")}`
            : location;
        return reference(type, name, () => {
          checkUnsupportedTarget(type, name);
          const doc = getDoc(program, type);
          const indexer = type.indexer;
          const isDictionary = type.properties.size === 0 && Boolean(indexer) && !isNeverType(indexer!.value);
          const exts = extractModelExtensions(type, isDictionary, name);
          const additional = !indexer
            ? unknown
            : isNeverType(indexer.value)
              ? null
              : wire(indexer.value, `${name}Value`);
          const properties: Field[] = fields(type).map((field) => {
            const fieldLocation = `${name}.${field.name}`;
            const fieldConstraints = extractPropertyConstraints(field, fieldLocation);
            return {
              wireName: field.name,
              optional: field.optional,
              type: wire(field.type, `${name}${suffix(field.name)}`, fieldConstraints?.minValue),
              ...(fieldConstraints ? { constraints: fieldConstraints } : {}),
              doc: getDoc(program, field),
            };
          });
          if (isDictionary && properties.length === 0 && additional !== null && exts.prohibitedKeys.length === 0) {
            return {
              kind: "alias",
              name,
              doc,
              type: { kind: "record", value: additional },
              ...(exts.keyPattern ? { keyPattern: exts.keyPattern } : {}),
            };
          }
          return {
            kind: "model",
            name,
            doc,
            fields: properties,
            additional,
            prohibitedKeys: exts.prohibitedKeys,
            ...(exts.recordAllOfProfiles ? { recordAllOfProfiles: exts.recordAllOfProfiles } : {}),
          };
        });
      }
      case "Union": {
        checkUnsupportedTarget(type, type.name || location);
        const variants = [...type.variants.values()].map((variant) => {
          checkUnsupportedTarget(variant, `${type.name || location}.${String(variant.name)}`);
          return {
            variant,
            type: canonical(unwrap(variant.type)),
          };
        });
        const choices = variants.map((variant) => variant.type);
        const nonNull = choices.filter((choice) => choice.kind !== "Intrinsic" || choice.name !== "null");
        const name = type.name || location;
        if (nonNull.length === 1 && choices.length === 2) {
          const nullable = (): WireType => ({
            kind: "nullable",
            value: wire(nonNull[0], location, inheritedMinValue),
          });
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
            if (known.length === 1 && first.kind === "Enum") {
              wire(first, first.name);
              return {
                kind: "enum",
                name,
                doc,
                members: enumMembers(first, name),
                open: true,
                baseEnumName: first.name,
              };
            }
            const members = known.map(({ variant, type: member }) => {
              if (typeof variant.name !== "string" || member.kind !== "String") {
                return fail(name, "expected named string literals in an open value set");
              }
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

  const pointEnum = namespace.enums.get("InterceptionPoint");
  if (!pointEnum || pointEnum.members.size === 0) {
    fail("InterceptionPoint", "missing or empty InterceptionPoint enum");
  }
  const interceptorIface = namespace.interfaces.get("Interceptor")!;
  const opsByPoint = new Map<TspEnumMember, { op: TspOperation; requestModel: Model; responseModel: Model }>();
  for (const op of interceptorIface.operations.values()) {
    if (isTemplateDeclaration(op)) continue;
    const [param] = op.parameters.properties.values();
    const requestModel = canonical(unwrap(param.type));
    const responseModel = canonical(unwrap(op.returnType));
    if (requestModel.kind !== "Model" || !requestModel.name || !getJsonSchema(program, requestModel)) {
      fail(`Interceptor.${op.name}`, "request parameter must be a @jsonSchema model");
    }
    if (responseModel.kind !== "Model" || !responseModel.name || !getJsonSchema(program, responseModel)) {
      fail(`Interceptor.${op.name}`, "return type must be a @jsonSchema model");
    }
    const pointProp = requestModel.properties.get("interception_point");
    const pointMember = pointProp ? unwrap(pointProp.type) : undefined;
    if (!pointMember || pointMember.kind !== "EnumMember" || pointMember.enum !== pointEnum) {
      fail(requestModel.name, "interception_point must be a literal InterceptionPoint enum member");
    }
    if (opsByPoint.has(pointMember)) {
      fail(`InterceptionPoint.${pointMember.name}`, "duplicate Interceptor operation");
    }
    opsByPoint.set(pointMember, { op, requestModel, responseModel });
  }

  const points: PointMetadata[] = [];
  for (const member of pointEnum.members.values()) {
    const wireName = member.value ?? member.name;
    if (typeof wireName !== "string" || wireName.length === 0) {
      fail(`InterceptionPoint.${member.name}`, "must have a non-empty string wire name");
    }
    const paired = opsByPoint.get(member);
    if (!paired) fail(`InterceptionPoint.${member.name}`, "missing Interceptor operation");
    const transformModel = findTransformModel(member.name, paired.responseModel);
    let transformTarget: PointTransformTarget | null = null;
    if (transformModel) {
      const [transformProp] = transformModel.properties.values();
      transformTarget = {
        member: transformProp.name,
        path: findUniqueRequestPath(
          program,
          transformProp.name,
          paired.requestModel,
          transformModel.name || paired.responseModel.name,
        ),
      };
    }
    const verdictUnion = unwrap(paired.responseModel.properties.get("verdict")!.type);
    const denyModel = verdictUnion.kind === "Union"
      ? [...verdictUnion.variants.values()]
          .map((v) => unwrap(v.type))
          .find((v): v is Model => v.kind === "Model" && literalValue(v.properties.get("decision")?.type) === "deny")
      : undefined;
    const allowsEscalate = wireName !== "agent_shutdown" && Boolean(denyModel?.properties.has("approval"));

    points.push({
      enumMemberName: member.name,
      wireName,
      requestModel: names.get(paired.requestModel) ?? paired.requestModel.name,
      responseModel: names.get(paired.responseModel) ?? paired.responseModel.name,
      transformTarget,
      allowsEscalate,
      jcsRequiredMembers: jcsRequiredMembersFor(program, paired.requestModel),
    });
  }

  return {
    edition,
    specVersion,
    roots,
    declarations: [...declarations.values()].sort(nameOrder),
    interfaces,
    points,
  };
}
