// Copyright (c) Microsoft. All rights reserved.

import { existsSync, lstatSync, readdirSync, readFileSync, realpathSync, unlinkSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { code, createNamePolicy, For, List, type Children } from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import {
  type EmitContext, type Enum, type Interface, type Model, type ModelProperty, type Namespace, type Operation, type Program, type Type,
  type Union, createTypeSpecLibrary, getAutoDecoratorTargets, getFormat, getMaxItems, getMaxLength, getMaxValueAsNumeric,
  getMaxValueExclusiveAsNumeric, getMinItems, getMinLength, getMinValueAsNumeric, getMinValueExclusiveAsNumeric,
  getPattern, isTemplateDeclaration,
} from "@typespec/compiler";
import {
  Experimental_ComponentOverrides, Experimental_ComponentOverridesConfig, Output, useTsp, writeOutput,
} from "@typespec/emitter-framework";
import * as ef from "@typespec/emitter-framework/csharp";
import { $ as typekit } from "@typespec/compiler/typekit";
import { getExtensions, getJsonSchema, getUniqueItems } from "@typespec/json-schema";
import { EnumContract, enumExtensionsName, ExtensibleStringContract } from "./enum-contract.js";
import { DictionaryInitializer, JsonConverterAttribute, JsonConverterDeclaration } from "./json-components.js";
import {
  ApprovalRequestHelpers, hookInterfaceName, PointHookInterfaces, ResponseFactories,
} from "./hook-authoring.js";
import { OperationHandler } from "./operation-handler.js";
import {
  POINT_METADATA_TYPE_NAMES, PointMetadataDeclarations, resolvePointMetadata,
} from "./point-metadata.js";
import { getCsharpName } from "../generated-defs/AgentHooks.CSharp.js";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-csharp",
  diagnostics: {},
});

export const namespace = "AgentHooks.CSharp";
const CSHARP_NAME_DECORATOR = "AgentHooks.CSharp.csharpName";

type Declaration = Model | Enum | Union;
type UnionContractInfo = ReturnType<typeof unionInfo>;

/** TypeSpec models in AgentHooks mapped directly to built-in .NET types. */
const BUILT_IN_MODELS: Readonly<Record<string, string>> = {
  JsonObject: "JsonObject",
};

/** Nullable unions are type expressions, not additional declarations. */
function nullableInner(type: Type): Type | undefined {
  return type.kind === "Union" ? ef.getNullableUnionInnerType(type) : undefined;
}

function unwrap(type: Type): Type {
  return type.kind === "ModelProperty" || type.kind === "UnionVariant" ? unwrap(type.type) : type;
}

function literal(type: Type): string | number | boolean | undefined {
  type = unwrap(type);
  if (type.kind === "String" || type.kind === "Boolean") return type.value;
  if (type.kind === "EnumMember") return type.value ?? type.name;
  return undefined;
}

/**
 * An extensible value set (§4.5) normally maps to a closed C# enum of its known
 * values, so unknown values fail to decode, which is the fail-safe direction
 * for values that control enforcement. Two shapes are recognised: a named
 * union of string literals plus `string`
 * (`union Mode { Enforce: "enforce", string }`), and a union of a closed enum
 * plus `string` (`union OpenInterceptionPoint { InterceptionPoint, string }`).
 */
const syntheticEnums = new WeakMap<Union, Enum>();
function openEnum(program: Program, type: Type): Enum | undefined {
  if (type.kind !== "Union") return undefined;
  const variants = [...type.variants.values()].map((variant) => unwrap(variant.type));
  const strings = variants.filter((variant) => variant.kind === "Scalar" && variant.name === "string");
  if (strings.length !== 1) return undefined;
  const known = variants.filter((variant) => !strings.includes(variant));
  if (known.length === 1 && known[0].kind === "Enum") return known[0];
  if (!type.name || known.length === 0 || !known.every((variant) => variant.kind === "String")) return undefined;
  let synthetic = syntheticEnums.get(type);
  if (!synthetic) {
    synthetic = typekit(program).enum.createFromUnion(type);
    syntheticEnums.set(type, synthetic);
  }
  return synthetic;
}

/** A reference to one variant of an extensible value set, e.g. `Decision.Allow`. */
function openEnumMember(program: Program, type: Type): { enum: Enum; name: string } | undefined {
  while (type.kind === "ModelProperty") type = type.type;
  if (type.kind !== "UnionVariant" || typeof type.name !== "string") return undefined;
  const known = openEnum(program, type.union);
  return known?.members.has(type.name) ? { enum: known, name: type.name } : undefined;
}

/**
 * Descriptive value sets (§4.5) that typed hooks and record readers must accept
 * even when a newer host emits a value this version does not define. A closed
 * enum would fail typed deserialization, turning a hook into an interceptor
 * error (which `on_error: continue` would replace with an allow) or breaking
 * typed interception-record consumers. These generate string-backed types that
 * keep the exact wire string instead.
 */
const EXTENSIBLE_STRING_VALUE_SETS: ReadonlySet<string> = new Set([
  "InputRole",
  "SummaryReason",
  "SubstitutedFor",
  "ResolvedBy",
]);

function arrayElement(type: Type): Type | undefined {
  return type.kind === "Model" && type.name === "Array" && type.indexer ? unwrap(type.indexer.value) : undefined;
}

function scalarChain(type: Type): Type[] {
  const scalars: Type[] = [];
  for (let current: Type | undefined = nullableInner(unwrap(type)) ?? unwrap(type);
    current?.kind === "Scalar"; current = current.baseScalar) {
    scalars.push(current);
  }
  return scalars;
}

/** C# verbatim string, so ECMA-262 pattern escapes survive unchanged. */
function verbatim(value: string): string {
  return `@"${value.replaceAll('"', '""')}"`;
}

/** A constraint on the property, else on the scalar it is typed as (through nullability and `extends`). */
function constraint<T>(program: Program, property: ModelProperty, get: (program: Program, type: Type) => T | undefined): T | undefined {
  const own = get(program, property);
  if (own !== undefined) return own;
  for (let type: Type | undefined = nullableInner(unwrap(property.type)) ?? unwrap(property.type);
    type?.kind === "Scalar"; type = type.baseScalar) {
    const inherited = get(program, type);
    if (inherited !== undefined) return inherited;
  }
  return undefined;
}

/**
 * Wire constraints the C# property type cannot carry, as attributes the SDK's
 * validator reads. Fails generation for constraints the validator does not handle.
 */
function validationAttributes(program: Program, property: ModelProperty): Children[] {
  const type = unwrap(property.type);
  const inner = nullableInner(type) ?? type;
  const element = arrayElement(inner);
  const where = `${property.model?.name ?? ""}.${property.name}`;
  const scalarAnnotations = scalarChain(inner);
  const itemScalars = element ? scalarChain(element) : [];
  const unsupported = constraint(program, property, getMinValueExclusiveAsNumeric) !== undefined
    || constraint(program, property, getMaxValueExclusiveAsNumeric) !== undefined
    || constraint(program, property, getFormat) !== undefined
    || scalarAnnotations.some((scalar) => getExtensions(program, scalar).length > 0);
  if (unsupported || getExtensions(program, property).length > 0) {
    throw new Error(`Unsupported wire constraint on ${where}.`);
  }
  if (itemScalars.some((scalar) =>
    getPattern(program, scalar) !== undefined
    || getMinLength(program, scalar) !== undefined
    || getMaxLength(program, scalar) !== undefined
    || getMinValueAsNumeric(program, scalar) !== undefined
    || getMaxValueAsNumeric(program, scalar) !== undefined
    || getMinValueExclusiveAsNumeric(program, scalar) !== undefined
    || getMaxValueExclusiveAsNumeric(program, scalar) !== undefined
    || getFormat(program, scalar) !== undefined
    || getExtensions(program, scalar).length > 0)) {
    throw new Error(`Unsupported array item constraint on ${where}.`);
  }
  const attributes: Children[] = [];
  const flag = (name: string) => attributes.push(<cs.Attribute name={name} />);
  const named = (name: string, args: (string | undefined)[]) => {
    const present = args.filter((arg): arg is string => arg !== undefined);
    if (present.length > 0) attributes.push(<cs.Attribute name={name} args={present} />);
  };
  const value = literal(type);
  if (value !== undefined) named("WireConst", [typeof value === "string" ? JSON.stringify(value) : String(value)]);
  if (nullableInner(type)) flag("WireNullable");
  const wireType = element ?? inner;
  const openString = openEnum(program, nullableInner(wireType) ?? wireType) !== undefined;
  if (openString) flag("WireOpenString");
  const pattern = constraint(program, property, getPattern);
  if (pattern !== undefined) named("WirePattern", [verbatim(pattern)]);
  const arg = (name: string, value: { toString(): string } | undefined) => value === undefined ? undefined : `${name} = ${value}`;
  named("WireLength", [arg("Min", constraint(program, property, getMinLength)), arg("Max", constraint(program, property, getMaxLength))]);
  named("WireRange", [arg("Min", constraint(program, property, getMinValueAsNumeric)),
    arg("Max", constraint(program, property, getMaxValueAsNumeric))]);
  const unique = getUniqueItems(program, property);
  if (unique && !(openString || element?.kind === "Enum" || (element?.kind === "Scalar" && element.name === "string"))) {
    throw new Error(`uniqueItems is only supported on string and enum arrays: ${where}.`);
  }
  named("WireItems", [arg("Min", getMinItems(program, property)), arg("Max", getMaxItems(program, property)),
    unique ? "Unique = true" : undefined]);
  return attributes;
}

/** Model-level raw JSON Schema extensions the validator supports.
 * Only map models with an explicit indexer (`Record<T>`) are dictionary models;
 * empty open models (such as ApprovalPresence and RunAllSupport) stay plain
 * classes so adding a property later is non-breaking.
 */
function isDictionaryModel(type: Model): boolean {
  return type.properties.size === 0 && Boolean(type.indexer);
}

function modelValidationAttributes(program: Program, type: Model): Children[] {
  const attributes: Children[] = [];
  const dictionary = isDictionaryModel(type);
  for (const extension of getExtensions(program, type)) {
    const value = extension.value as Record<string, unknown> | null;
    if (extension.key === "propertyNames" && dictionary && value &&
      Object.keys(value).length === 1 && typeof value.pattern === "string") {
      attributes.push(<cs.Attribute name="WireKeyPattern" args={[verbatim(value.pattern)]} />);
    } else if (extension.key === "not" && !dictionary && value && Object.keys(value).length === 1 &&
      Array.isArray(value.required) && value.required.length === 1 && typeof value.required[0] === "string") {
      attributes.push(<cs.Attribute name="WireForbiddenMember" args={[JSON.stringify(value.required[0])]} />);
    } else if (extension.key === "allOf" && type.name === "InterceptionRecord") {
      // The record's two cross-member rules are checked by hand in WireValidator.CheckRecordRules.
    } else {
      throw new Error(`Unsupported validation extension ${extension.key} on ${type.name}.`);
    }
  }
  return attributes;
}

function unionInterfaceName(baseName: string): string {
  return `I${baseName}`;
}

/**
 * Detects a verbatim `{ ...Source }` model spread: each property must originate from the same
 * named source model, and the property counts must match so the model adds no members.
 */
function spreadSource(model: Model): Model | undefined {
  if (model.properties.size === 0 || model.indexer) return undefined;
  const sources = new Set([...model.properties.values()].map((property) => property.sourceProperty?.model));
  const [source] = sources;
  if (!source || isTemplateDeclaration(source) || source.templateMapper) return undefined;
  return sources.size === 1 && source.name && source.properties.size === model.properties.size ? source : undefined;
}

/**
 * Verbatim copies share one C# contract: an anonymous `{ ...Named }` reuses Named, and a JSON Schema root
 * `model Root { ...Variant }` replaces Variant, so `PreToolCallRequest` also implements `IAgentContext`.
 */
function contractAliases(program: Program, namespace: Namespace): Map<Model, Model> {
  const aliases = new Map<Model, Model>();
  for (const model of namespace.models.values()) {
    if (isTemplateDeclaration(model) || !getJsonSchema(program, model)) continue;
    const source = spreadSource(model);
    if (source?.namespace === namespace && !getJsonSchema(program, source)) {
      if (aliases.has(source)) throw new Error(`${source.name} is copied by more than one schema root.`);
      aliases.set(source, model);
    }
  }
  return aliases;
}

function canonicalModel(type: Type, aliases: ReadonlyMap<Model, Model>): Type {
  if (type.kind !== "Model") return type;
  const named = type.name ? undefined : spreadSource(type);
  return aliases.get(named ?? type) ?? named ?? type;
}

/** TypeSpec template in `verdict.tsp` whose instances are named by `TRANSFORM_VERDICT_NAMES`. */
const TRANSFORM_VERDICT = "TransformVerdict";

/** `TransformVerdict<Payload>` (payloads in `hook-responses.tsp`) → generated C# name. */
const TRANSFORM_VERDICT_NAMES: ReadonlyMap<string, string> = new Map([
  ["InputHookTransform", "InputTransformVerdict"],
  ["PreModelHookTransform", "PreModelTransformVerdict"],
  ["PostModelHookTransform", "PostModelTransformVerdict"],
  ["PreToolHookTransform", "PreToolTransformVerdict"],
  ["PostToolHookTransform", "PostToolTransformVerdict"],
  ["OutputHookTransform", "OutputTransformVerdict"],
]);

/**
 * C# name for a `TransformVerdict<Payload>` instance, e.g. `PreToolTransformVerdict` instead of the
 * default template-plus-argument name, `TransformVerdictPreToolHookTransform`. Records the payload in
 * `seen` so `contracts()` can reject stale entries.
 *
 * `@@csharpName` cannot target template instances and `@friendlyName` cannot drop `Hook`, so the
 * names are listed explicitly. Renaming, adding or removing a payload fails generation; update
 * `TRANSFORM_VERDICT_NAMES` and the C# tests that use these names.
 */
function transformVerdictName(args: readonly object[], seen: Set<string>): string {
  const [argument] = args;
  const name = argument && "name" in argument && typeof argument.name === "string" ? argument.name : "";
  const csharpName = args.length === 1 ? TRANSFORM_VERDICT_NAMES.get(name) : undefined;
  if (!csharpName) {
    throw new Error(
      `No C# name for ${TRANSFORM_VERDICT}<${name || "?"}>. ` +
      "Add it to TRANSFORM_VERDICT_NAMES in emitters/csharp/src/emitter.tsx.",
    );
  }
  seen.add(name);
  return csharpName;
}

/**
 * Collect concrete contracts, including instantiated verdicts and anonymous
 * metadata. Keep the TypeSpec objects as identities for Alloy's reference binder.
 */
function contracts(program: Program) {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) throw new Error("Missing AgentHooks namespace.");
  const baseNames = new Map<Declaration, string>();
  const builtIns = new Map<Model, string>();
  const usedNames = new Set<string>([...POINT_METADATA_TYPE_NAMES, ...Object.values(BUILT_IN_MODELS)]);
  const policy = cs.createCSharpNamePolicy();
  const csharpNames = getAutoDecoratorTargets(program, CSHARP_NAME_DECORATOR);
  const renamed = new Set<Type>();
  const enumNameOverrides = new Map<Type, string>();
  const aliases = contractAliases(program, namespace);
  const transformVerdict = namespace.models.get(TRANSFORM_VERDICT);
  if (!transformVerdict || !isTemplateDeclaration(transformVerdict)) {
    throw new Error(
      `Missing template AgentHooks.${TRANSFORM_VERDICT}<TTransform>. ` +
      "If it was renamed, update TRANSFORM_VERDICT in emitters/csharp/src/emitter.tsx.",
    );
  }
  const transformVerdictNode = transformVerdict.node;
  const transformVerdictPayloads = new Set<string>();
  function visit(source: Type, hint: string): void {
    const original = unwrap(source);
    const type = canonicalModel(original, aliases);
    // References to the anonymous copy must also resolve to the canonical contract.
    if (original !== type && original.kind === "Model") aliases.set(original, type as Model);
    const inner = nullableInner(type);
    if (inner) return visit(inner, hint);
    if (type.kind === "EnumMember") return visit(type.enum, type.enum.name);
    if (type.kind !== "Model" && type.kind !== "Union" && type.kind !== "Enum") return;
    if (type.kind === "Model" && type.name === "Array" && type.indexer) {
      return visit(type.indexer.value, `${hint}Item`);
    }
    if (type.kind === "Model" && type.namespace === namespace && Object.hasOwn(BUILT_IN_MODELS, type.name)) {
      builtIns.set(type, BUILT_IN_MODELS[type.name]);
      return;
    }
    const known = openEnum(program, type);
    if (known) {
      // A C# name override on the open union names the enum generated for it.
      const override = type.namespace === namespace ? getCsharpName(program, type) : undefined;
      if (override) {
        renamed.add(type);
        enumNameOverrides.set(known, override);
      }
      return visit(known, known.name);
    }
    if (baseNames.has(type)) return;
    const templateArguments = type.kind === "Model" ? type.templateMapper?.args : undefined;
    const sourceName = enumNameOverrides.get(type) ?? (type.namespace === namespace
      ? getCsharpName(program, type) ?? type.name
      : type.name);
    if (type.name && sourceName !== type.name) renamed.add(type);
    const baseName = policy.getName(
      templateArguments && type.node === transformVerdictNode
        ? transformVerdictName(templateArguments, transformVerdictPayloads)
        : templateArguments && sourceName
          ? `${sourceName}${templateArguments.map((arg) => {
            if (!("name" in arg) || !arg.name) throw new Error("Unsupported unnamed template argument.");
            return String(arg.name);
          }).join("")}`
          : sourceName || hint,
      "class",
    );
    const name = type.kind === "Union" ? unionInterfaceName(baseName) : baseName;
    if (usedNames.has(name)) throw new Error(`Duplicate C# contract name: ${name}`);
    usedNames.add(name);
    if (type.kind === "Enum") {
      const extensionsName = enumExtensionsName(name);
      if (usedNames.has(extensionsName)) throw new Error(`Duplicate C# contract name: ${extensionsName}`);
      usedNames.add(extensionsName);
    }
    baseNames.set(type, baseName);
    if (type.kind === "Model") {
      for (const property of type.properties.values()) {
        const propertyType = unwrap(property.type);
        let sourceProperty = property;
        while (sourceProperty.sourceProperty) sourceProperty = sourceProperty.sourceProperty;
        const sourceName = propertyType.kind === "Model" && !propertyType.name
          ? sourceProperty.model?.name : undefined;
        const prefix = sourceName || name;
        visit(property.type, `${prefix}${policy.getName(property.name, "class")}`);
      }
      if (type.indexer) visit(type.indexer.value, `${name}Value`);
    } else if (type.kind === "Union") {
      for (const [index, variant] of [...type.variants.values()].entries()) {
        visit(variant.type, `${baseName}Variant${index + 1}`);
      }
    }
  }
  for (const type of [...namespace.enums.values(), ...namespace.models.values(), ...namespace.unions.values()]) {
    if (!getJsonSchema(program, type) || isTemplateDeclaration(type)) continue;
    if (!type.name) throw new Error("Unsupported unnamed JSON Schema contract root.");
    visit(type, type.name);
  }
  const unusedRenames = [...csharpNames.keys()].flatMap((type) => {
    if (type.kind !== "Model" && type.kind !== "Enum" && type.kind !== "Union") return [];
    return type.namespace === namespace && !renamed.has(type) ? [type.name] : [];
  });
  if (unusedRenames.length) throw new Error(`Unused C# name overrides: ${unusedRenames.join(", ")}`);
  const unusedVerdicts = [...TRANSFORM_VERDICT_NAMES.keys()].filter((name) => !transformVerdictPayloads.has(name));
  if (unusedVerdicts.length) {
    throw new Error(
      `Unused ${TRANSFORM_VERDICT} names: ${unusedVerdicts.join(", ")}. ` +
      "Update TRANSFORM_VERDICT_NAMES in emitters/csharp/src/emitter.tsx.",
    );
  }
  const handlers = new Map<string, { iface: Interface; operations: [Operation, string][] }>();
  for (const iface of namespace.interfaces.values()) {
    const interfaceName = `I${policy.getName(iface.name, "class")}`;
    if (usedNames.has(interfaceName)) throw new Error(`Duplicate C# contract name: ${interfaceName}`);
    usedNames.add(interfaceName);
    const operations: [Operation, string][] = [];
    const methodNames = new Set<string>();
    for (const operation of iface.operations.values()) {
      if (isTemplateDeclaration(operation)) continue;
      if (iface.name === "Interceptor") {
        const hookName = hookInterfaceName(operation, policy);
        if (usedNames.has(hookName)) throw new Error(`Duplicate C# contract name: ${hookName}`);
        usedNames.add(hookName);
      }
      const prefix = iface.name === "Interceptor" ? "On" : "";
      const name = `${prefix}${policy.getName(operation.name, "class")}Async`;
      if (methodNames.has(name)) throw new Error(`Duplicate C# hook method: ${interfaceName}.${name}`);
      methodNames.add(name);
      for (const parameter of operation.parameters.properties.values()) {
        visit(parameter.type, `${name}${policy.getName(parameter.name, "class")}`);
      }
      visit(operation.returnType, `${name}Response`);
      operations.push([operation, name]);
    }
    handlers.set(interfaceName, { iface, operations });
  }
  return { baseNames, builtIns, handlers, aliases, payloadTimestamp: namespace.scalars.get("payloadTimestamp") };
}

function unionInfo(type: Union, aliases: ReadonlyMap<Model, Model>) {
  const models = [...type.variants.values()].map((variant) => canonicalModel(unwrap(variant.type), aliases));
  if (!models.every((variant): variant is Model => variant.kind === "Model")) {
    throw new Error(`Unsupported non-model union: ${type.name}`);
  }
  const discriminator = [...models[0].properties.keys()].find((name) => {
    const properties = models.map((model) => model.properties.get(name));
    const values = properties.map((property) => property && literal(property.type));
    return values.every((value) => value !== undefined) && new Set(values).size === models.length;
  });
  if (!discriminator) throw new Error(`No unique literal discriminator for union ${type.name}`);
  return { type, models, discriminator };
}

function escapeXmlDoc(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function xmlDocComments(type: Type): Children | undefined {
  const { $ } = useTsp();
  const doc = $.type.getDoc(type);
  if (!doc) return undefined;
  return <cs.DocSummary><cs.DocFromMarkdown markdown={escapeXmlDoc(doc)} /></cs.DocSummary>;
}

function ContractProperty(props: { type: ModelProperty; payloadTimestamp: Type | undefined }): Children {
  const { $, program } = useTsp();
  const validation = validationAttributes(program, props.type);
  const property = props.type;
  const type = unwrap(property.type);
  const value = literal(type);
  const constant = value !== undefined;
  const optionalConstant = constant && property.optional;
  const attributes = [
    <cs.Attribute name="JsonPropertyName" args={[JSON.stringify(property.name)]} />,
  ];
  // Optional unknown values can contain JSON null even without a nullable union.
  const nullable = nullableInner(type) !== undefined;
  const optionalUnknown = property.optional && type.kind === "Intrinsic" && type.name === "unknown";
  const tristate = property.optional && nullable;
  const preservePresence = tristate || optionalUnknown;
  if (preservePresence) {
    attributes.push(<cs.Attribute name="JsonIgnore" args={["Condition = JsonIgnoreCondition.WhenWritingDefault"]} />);
  } else {
    if (property.optional) {
      attributes.push(<cs.Attribute name="JsonIgnore" args={["Condition = JsonIgnoreCondition.WhenWritingNull"]} />);
    } else if (constant) {
      attributes.push(<cs.Attribute name="JsonRequired" />);
    }
    const scalar = nullableInner(type) ?? type;
    const base = scalar.kind === "Scalar" ? $.scalar.getStdBase(scalar)?.name : undefined;
    if (base === "utcDateTime" || base === "offsetDateTime") {
      if (scalar === props.payloadTimestamp && !property.optional && !nullable) {
        const serializedName = `Serialized${cs.createCSharpNamePolicy().getName(property.name, "class")}`;
        return <>
          <cs.Property public required name={property.name} type="DateTimeOffset"
            attributes={[...attributes, <cs.Attribute name="JsonIgnore" />]}
            get={code`return ${serializedName}.Value;`} set={code`${serializedName} = new WireTimestamp(value);`}
            doc={xmlDocComments(property)} />
          <hbr />
          <cs.Property internal name={serializedName} type="WireTimestamp"
            attributes={[...attributes, <cs.Attribute name="JsonInclude" />, <cs.Attribute name="JsonRequired" />, ...validation]}
            get set />
        </>;
      }
      attributes.push(<JsonConverterAttribute name="DateTimeJsonConverter" />);
    }
  }
  const variantOf = openEnumMember($.program, property.type);
  const expression = <ef.TypeExpression type={variantOf ? variantOf.enum : type} />;
  const propertyType = preservePresence ? code`Optional<${expression}>`
    : property.optional ? code`${expression}?` : expression;
  const csharpName = cs.createCSharpNamePolicy().getName(property.name, "class");
  const backingField = `_${csharpName[0].toLowerCase()}${csharpName.slice(1)}`;
  const member = type.kind === "EnumMember" ? { enum: type.enum, name: type.name } : openEnumMember($.program, property.type);
  const initializer = member
    ? code`${<ef.TypeExpression type={member.enum} />}.${cs.createCSharpNamePolicy().getName(member.name, "enum-member")}`
    : JSON.stringify(value);
  const setter = constant
    ? property.optional
      ? code`if (value is not null && value != ${initializer}) throw new JsonException(${JSON.stringify(`Expected ${property.name} = ${String(value)}.`)}); ${backingField} = value;`
      : code`if (value != ${initializer}) throw new JsonException(${JSON.stringify(`Expected ${property.name} = ${String(value)}.`)});`
    : true;
  const propertyDoc = xmlDocComments(property);
  const doc = constant
    ? <List hardline>
        {propertyDoc ?? <cs.DocSummary>
          {optionalConstant
            ? code`Gets or sets the fixed wire literal <c>${property.name}</c> value (<c>${String(value)}</c>) when present.`
            : code`Gets or sets the fixed wire literal <c>${property.name}</c> value (<c>${String(value)}</c>).`}
        </cs.DocSummary>}
        {optionalConstant
          ? code`<exception cref="JsonException">The assigned non-null value does not equal <c>${String(value)}</c>.</exception>`
          : code`<exception cref="JsonException">The assigned value does not equal <c>${String(value)}</c>.</exception>`}
      </List>
    : propertyDoc;
  return <>
    {optionalConstant && <>
      <cs.Field private name={backingField} type={code`${expression}?`} />
      <hbr />
    </>}
    <cs.Property
      public name={property.name}
      type={propertyType}
      required={!property.optional && !constant}
      get={optionalConstant ? code`return ${backingField};`
        : constant ? code`return ${initializer};` : true}
      set={setter}
      attributes={[...attributes, ...validation]}
      doc={doc}
    />
  </>;
}

function UnionContract(props: { type: Union; baseName: string; info: UnionContractInfo }): Children {
  const { models, discriminator } = props.info;
  const interfaceName = unionInterfaceName(props.baseName);
  const converterName = `${props.baseName}JsonConverter`;
  const reference = <cs.Reference refkey={ef.efRefkey(props.type)} />;
  const defaultModel = models.find((model) => model.properties.get(discriminator)!.optional);
  const defaultType = defaultModel ? code`typeof(${<ef.TypeExpression type={defaultModel} />})` : "null";
  const doc = xmlDocComments(props.type) ?? (
    <cs.DocSummary>
      {code`Discriminated union selected by the <c>${discriminator}</c> property.`}
    </cs.DocSummary>
  );
  return <>
    <cs.InterfaceDeclaration public name={interfaceName} refkey={ef.efRefkey(props.type)}
      attributes={[<JsonConverterAttribute name={converterName} />]} doc={doc} />
    <hbr /><hbr />
    <JsonConverterDeclaration name={converterName}
      baseType={code`DiscriminatedUnionJsonConverter<${reference}>`}
      doc={<cs.DocSummary>{code`JSON converter for the <see cref="${interfaceName}" /> discriminated union.`}</cs.DocSummary>}
      baseArguments={[
        JSON.stringify(discriminator),
        <DictionaryInitializer keyType="(JsonValueKind, string)" valueType="Type"
          entries={models.map((model) => {
            const value = literal(model.properties.get(discriminator)!.type);
            const kind = typeof value === "boolean" ? value ? "True" : "False"
              : typeof value === "number" ? "Number" : "String";
            return {
              key: code`(JsonValueKind.${kind}, ${JSON.stringify(String(value))})`,
              value: code`typeof(${<ef.TypeExpression type={model} />})`,
            };
          })} />,
        defaultType,
      ]} />
  </>;
}

function ModelContract(props: { type: Model; name: string; unions: UnionContractInfo[]; partial?: boolean }): Children {
  const { program } = useTsp();
  const validation = modelValidationAttributes(program, props.type);
  const interfaces = props.unions.filter((union) => union.models.includes(props.type))
    .map((union) => <cs.Reference refkey={ef.efRefkey(union.type)} />);
  // Every object is open (§4.5): unknown members are captured in an
  // extension-data bag so they are ignored on read and re-emitted on write.
  // Alloy supplies dictionaries and extension data, which the C# framework
  // does not yet expose.
  const dictionary = isDictionaryModel(props.type);
  return <cs.ClassDeclaration public sealed partial={props.partial} name={props.name} refkey={ef.efRefkey(props.type)}
    interfaceTypes={interfaces} attributes={validation.length > 0 ? validation : undefined}
    baseType={dictionary ? code`Dictionary<string, ${props.type.indexer ? <ef.TypeExpression type={props.type.indexer.value} /> : "JsonElement"}>` : undefined}
    doc={xmlDocComments(props.type)}>
    <For each={[...props.type.properties.values()]} doubleHardline>
      {(property) => <ef.Property type={property} jsonAttributes />}
    </For>
    {!dictionary && <>
      {props.type.properties.size > 0 && <><hbr /><hbr /></>}
      <cs.Property public name="AdditionalProperties" type="Dictionary<string, JsonElement>"
        get set initializer="new()" attributes={[<cs.Attribute name="JsonExtensionData" />]}
        doc={<cs.DocSummary>Unmapped JSON extension members captured during deserialization and re-emitted on serialization.</cs.DocSummary>} />
    </>}
  </cs.ClassDeclaration>;
}

const SPEC_WIRE_PATTERN = /^agent-hooks\/(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/;
const AUTO_GENERATED_PREFIX = "// Copyright (c) Microsoft. All rights reserved.\n\n// <auto-generated />\n// Generated from spec/";

function specLiteral(model: Model | undefined, name: string): string {
  const property = model?.properties.get("spec");
  const value = property ? literal(property.type) : undefined;
  if (typeof value !== "string" || !SPEC_WIRE_PATTERN.test(value)) {
    throw new Error(`${name}.spec must be a literal agent-hooks/<version> string, found ${String(value)}.`);
  }
  return value;
}

function resolveSpecBundle(program: Program): string {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) throw new Error("Missing AgentHooks namespace.");
  const contextSpec = specLiteral(namespace.models.get("ContextMetadata"), "ContextMetadata");
  const declarationSpec = specLiteral(namespace.models.get("HostDeclaration"), "HostDeclaration");
  if (declarationSpec !== contextSpec) {
    throw new Error(`HostDeclaration.spec (${declarationSpec}) must match ContextMetadata.spec (${contextSpec}).`);
  }
  for (const model of namespace.models.values()) {
    if (isTemplateDeclaration(model) || !model.properties.has("spec")) continue;
    const modelSpec = specLiteral(model, model.name || "<anonymous>");
    if (modelSpec !== contextSpec) {
      throw new Error(`${model.name || "<anonymous>"}.spec (${modelSpec}) must match ContextMetadata.spec (${contextSpec}).`);
    }
  }
  const wireBundle = contextSpec.slice("agent-hooks/".length);
  if (!program.projectRoot || basename(dirname(program.projectRoot)) !== "spec") {
    throw new Error(`Refusing to emit C# contracts from non-bundle projectRoot '${String(program.projectRoot)}'.`);
  }
  const dirBundle = basename(program.projectRoot);
  if (dirBundle !== wireBundle) {
    throw new Error(
      `Spec directory 'spec/${dirBundle}' requires wire version 'agent-hooks/${dirBundle}', but TypeSpec declares '${contextSpec}'.`,
    );
  }
  return wireBundle;
}

function canonicalizeNoSymlink(targetPath: string): string {
  const abs = resolve(targetPath);
  const tail: string[] = [];
  let cursor = abs;
  while (!existsSync(cursor)) {
    const parent = dirname(cursor);
    if (parent === cursor) break;
    tail.unshift(basename(cursor));
    cursor = parent;
  }
  if (existsSync(cursor)) {
    if (lstatSync(cursor).isSymbolicLink()) {
      throw new Error(`Refusing to emit into symlink path '${cursor}'.`);
    }
    cursor = realpathSync(cursor);
  }
  return tail.length ? join(cursor, ...tail) : cursor;
}

function assertAllowedOutputDestination(program: Program, outputDir: string): string {
  const repoRoot = realpathSync(resolve(program.projectRoot!, "../.."));
  const canonicalOut = canonicalizeNoSymlink(outputDir);
  const trackedDir = resolve(repoRoot, "sdk/csharp/src/AgentHooks/Generated/Draft");
  if (canonicalOut !== trackedDir) {
    throw new Error(
      `Refusing to emit C# contracts to '${canonicalOut}'; allowed only at tracked output directory '${trackedDir}'.`,
    );
  }
  return canonicalOut;
}

function cleanOwnedGeneratedFiles(outputDir: string): void {
  let dirStat;
  try {
    dirStat = lstatSync(outputDir);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return;
    throw error;
  }
  if (dirStat.isSymbolicLink() || !dirStat.isDirectory()) {
    throw new Error(`Refusing to emit into non-directory or symlink path '${outputDir}'.`);
  }
  const ownedFiles: string[] = [];
  for (const entry of readdirSync(outputDir)) {
    const fullPath = join(outputDir, entry);
    const entryStat = lstatSync(fullPath);
    if (entryStat.isSymbolicLink() || !entryStat.isFile() || !entry.endsWith(".g.cs")) {
      throw new Error(`Refusing to clear output directory '${outputDir}': unowned entry '${entry}'.`);
    }
    const content = readFileSync(fullPath, "utf8").replaceAll("\r\n", "\n");
    if (!content.startsWith(AUTO_GENERATED_PREFIX)) {
      throw new Error(`Refusing to overwrite non-generated file '${fullPath}'.`);
    }
    ownedFiles.push(fullPath);
  }
  for (const file of ownedFiles) {
    unlinkSync(file);
  }
}

function GeneratedContracts(): Children {
  const { program } = useTsp();
  const bundle = resolveSpecBundle(program);
  const header = `// Copyright (c) Microsoft. All rights reserved.\n\n// <auto-generated />\n// Generated from spec/${bundle}/schema/src/. Do not edit by hand.\n\n// Spec members without TypeSpec doc comments have no XML docs.\n#pragma warning disable CS1591`;
  const { baseNames, builtIns, handlers, aliases, payloadTimestamp } = contracts(program);
  const points = resolvePointMetadata(program);
  const unions = [...baseNames.keys()].filter((type): type is Union => type.kind === "Union")
    .map((type) => unionInfo(type, aliases));
  const unionByType = new Map(unions.map((info) => [info.type, info]));
  const approvalOperation = handlers.get("IApprovalResolver")?.operations[0]?.[0];
  const approvalRequest = approvalOperation
    ? unwrap([...approvalOperation.parameters.properties.values()][0].type)
    : undefined;
  const partialModels = new Set<Type>(points.entries.map((entry) => entry.responseModel));
  if (approvalRequest?.kind === "Model") partialModels.add(approvalRequest);
  const overrides = new Experimental_ComponentOverridesConfig()
    .forTypeKind("ModelProperty", { declaration: ({ type }) => <ContractProperty type={type} payloadTimestamp={payloadTimestamp} /> })
    .forTypeKind("Union", {
      reference: ({ type, default: fallback }) => {
        const known = openEnum(program, type);
        return known ? <cs.Reference refkey={ef.efRefkey(known)} /> : fallback;
      },
    })
    .forTypeKind("Intrinsic", {
      reference: ({ type, default: fallback }) => type.name === "unknown" ? "JsonElement" : fallback,
    })
    .forTypeKind("Scalar", {
      reference: ({ type, default: fallback }) => {
        const { $ } = useTsp();
        const std = $.scalar.getStdBase(type)?.name;
        return std === "safeint" || std === "integer" ? "long" : fallback;
      },
    });
  for (const [type] of baseNames) {
    overrides.forType(type, { reference: () => <cs.Reference refkey={ef.efRefkey(type)} /> });
  }
  for (const [type, target] of aliases) {
    overrides.forType(type, { reference: () => <cs.Reference refkey={ef.efRefkey(target)} /> });
  }
  for (const [type, name] of builtIns) {
    overrides.forType(type, { reference: () => name });
  }
  const enumContracts = [...baseNames.entries()].filter((entry): entry is [Enum, string] => entry[0].kind === "Enum");
  const modelAndUnionContracts = [...baseNames.entries()].filter(
    (entry): entry is [Model | Union, string] => entry[0].kind !== "Enum",
  );
  return <Experimental_ComponentOverrides overrides={overrides}>
    <cs.Namespace name="ResponsibleAI.AgentHooks">
      <cs.SourceFile path="Enums.g.cs" header={header}
        using={["System", "System.Text.Json.Serialization"]}>
        <List doubleHardline>
          <>#nullable enable</>
          <For each={enumContracts} doubleHardline>
            {([type, name]) => EXTENSIBLE_STRING_VALUE_SETS.has(type.name)
              ? <ExtensibleStringContract type={type} name={name} doc={xmlDocComments(type)} />
              : <EnumContract type={type} name={name} />}
          </For>
        </List>
      </cs.SourceFile>
      <cs.SourceFile path="Models.g.cs" header={header}
        using={["System", "System.Collections.Generic", "System.Text.Json", "System.Text.Json.Nodes", "System.Text.Json.Serialization"]}>
        {"#nullable enable"}<hbr /><hbr />
        <For each={modelAndUnionContracts} doubleHardline>
          {([type, name]) => type.kind === "Union"
            ? <UnionContract type={type} baseName={name} info={unionByType.get(type)!} />
            : <ModelContract type={type} name={name} unions={unions} partial={partialModels.has(type)} />}
        </For>
      </cs.SourceFile>
      <cs.SourceFile path="Hooks.g.cs" header={header}
        using={["System.Threading", "System.Threading.Tasks"]}>
        <List doubleHardline>
          <>#nullable enable</>
          <For each={[...handlers.entries()]} doubleHardline>
            {([name, { iface, operations }]) => name === "IInterceptor"
              ? <PointHookInterfaces name={name} operations={operations} points={points.entries} />
              : <cs.InterfaceDeclaration public name={name} doc={xmlDocComments(iface)}>
              <For each={operations} doubleHardline>
                {([type, methodName]) => <OperationHandler type={type} name={methodName} />}
              </For>
            </cs.InterfaceDeclaration>}
          </For>
        </List>
      </cs.SourceFile>
      <cs.SourceFile path="Responses.g.cs" header={header} using={["System", "System.Text.Json", "System.Text.Json.Nodes"]}>
        <List doubleHardline>
          <>#nullable enable</>
          <ResponseFactories entries={points.entries} names={baseNames} />
          {approvalOperation && <ApprovalRequestHelpers operation={approvalOperation} names={baseNames} />}
        </List>
      </cs.SourceFile>
      <cs.SourceFile path="Points.g.cs" header={header}
        using={["System", "System.Collections.Immutable", "System.Diagnostics.CodeAnalysis"]}>
        <List doubleHardline>
          <>#nullable enable</>
          <PointMetadataDeclarations info={points} />
        </List>
      </cs.SourceFile>
    </cs.Namespace>
  </Experimental_ComponentOverrides>;
}

// Namespace segments are emitted verbatim so acronyms such as `ResponsibleAI` are not re-cased.
function contractNamePolicy() {
  const csharp = cs.createCSharpNamePolicy();
  return createNamePolicy<cs.CSharpElements>((name, element) =>
    element === "namespace" ? name : csharp.getName(name, element));
}

export async function $onEmit(context: EmitContext): Promise<void> {
  resolveSpecBundle(context.program);
  const safeOutputDir = assertAllowedOutputDestination(context.program, context.emitterOutputDir);
  cleanOwnedGeneratedFiles(safeOutputDir);
  await writeOutput(context.program,
    <Output program={context.program} namePolicy={contractNamePolicy()} tabWidth={4}>
      <GeneratedContracts />
    </Output>,
    safeOutputDir,
  );
}
