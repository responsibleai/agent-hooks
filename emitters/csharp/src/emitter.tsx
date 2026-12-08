// Copyright (c) Microsoft. All rights reserved.

import { code, For, List, type Children } from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import {
  type EmitContext, type Enum, type Interface, type Model, type ModelProperty, type Operation, type Program, type Type,
  type Union, createTypeSpecLibrary, isNeverType, isTemplateDeclaration,
} from "@typespec/compiler";
import {
  Experimental_ComponentOverrides, Experimental_ComponentOverridesConfig, Output, useTsp, writeOutput,
} from "@typespec/emitter-framework";
import * as ef from "@typespec/emitter-framework/csharp";
import { getJsonSchema } from "@typespec/json-schema";
import { EnumContract, enumExtensionsName } from "./enum-contract.js";
import { DictionaryInitializer, JsonConverterAttribute, JsonConverterDeclaration } from "./json-components.js";
import {
  ApprovalRequestHelpers, hookInterfaceName, PointHookInterfaces, ResponseFactories,
} from "./hook-authoring.js";
import { OperationHandler } from "./operation-handler.js";
import {
  POINT_METADATA_TYPE_NAMES, PointMetadataDeclarations, resolvePointMetadata,
} from "./point-metadata.js";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-csharp",
  diagnostics: {},
});

/** Discriminated unions emitted as closed abstract classes rather than I-prefixed interfaces. */
const ABSTRACT_UNIONS = new Set(["AgentContext", "Surface", "ApprovalResolution"]);

type Declaration = Model | Enum | Union;
interface UnionContractInfo {
  readonly type: Union;
  readonly baseName: string;
  readonly models: Model[];
  readonly discriminator: string;
  readonly exclusive: boolean;
}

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

function closed(type: Model): boolean {
  return type.indexer !== undefined && isNeverType(type.indexer.value);
}

function isDictionaryModel(type: Model): boolean {
  return !closed(type) && type.properties.size === 0;
}

/**
 * An anonymous `{ ...Named; ...Record<never> }` closes a named model for
 * validation only; C# reuses the named contract.
 */
function closedProjection(type: Type): Model | undefined {
  if (type.kind !== "Model" || type.name || !closed(type)) return undefined;
  const sources = new Set([...type.properties.values()].map((property) => property.sourceProperty?.model));
  const [source] = sources;
  return sources.size === 1 && source?.name && source.properties.size === type.properties.size ? source : undefined;
}

function modelBaseName(type: Declaration, hint: string, policy: ReturnType<typeof cs.createCSharpNamePolicy>): string {
  if (type.kind === "Model") {
    const templateArguments = type.templateMapper?.args;
    if (templateArguments) {
      const argNames = templateArguments.map((arg) => {
        if (!("name" in arg) || typeof arg.name !== "string" || !arg.name) {
          throw new Error("Unsupported unnamed template argument.");
        }
        return arg.name;
      });
      if (type.name === "TransformVerdict" && argNames.length === 1) {
        return policy.getName(`${argNames[0].replace(/(?:Hook)?Transform$/, "")}TransformVerdict`, "class");
      }
      return policy.getName(`${type.name}${argNames.join("")}`, "class");
    }
  }
  return policy.getName(type.name || hint, "class");
}

/**
 * Collect concrete contracts, including instantiated verdicts and anonymous
 * metadata. Keep the TypeSpec objects as identities for Alloy's reference binder.
 */
function contracts(program: Program) {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) throw new Error("Missing AgentHooks namespace.");
  const names = new Map<Declaration, string>();
  const aliases = new Map<Model, Model>();
  const builtIns = new Map<Model, string>();
  const usedNames = new Set<string>([...POINT_METADATA_TYPE_NAMES, ...Object.values(BUILT_IN_MODELS)]);
  const policy = cs.createCSharpNamePolicy();
  function visit(source: Type, hint: string): void {
    const type = unwrap(source);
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
    const projected = closedProjection(type);
    if (projected) {
      aliases.set(type as Model, projected);
      return visit(projected, hint);
    }
    if (names.has(type)) return;
    const name = modelBaseName(type, hint, policy);
    if (usedNames.has(name)) throw new Error(`Duplicate C# contract name: ${name}`);
    usedNames.add(name);
    if (type.kind === "Enum") {
      const extensionsName = enumExtensionsName(name);
      if (usedNames.has(extensionsName)) throw new Error(`Duplicate C# contract name: ${extensionsName}`);
      usedNames.add(extensionsName);
    }
    names.set(type, name);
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
        visit(variant.type, `${name}Variant${index + 1}`);
      }
    }
  }
  for (const type of [...namespace.enums.values(), ...namespace.models.values(), ...namespace.unions.values()]) {
    if (!getJsonSchema(program, type) || isTemplateDeclaration(type)) continue;
    if (!type.name) throw new Error("Unsupported unnamed JSON Schema contract root.");
    visit(type, type.name);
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
      const name = `On${policy.getName(operation.name, "class")}Async`;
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

  const rawUnions = [...names.keys()]
    .filter((type): type is Union => type.kind === "Union")
    .map(unionBaseInfo);
  const unionMembershipCount = new Map<Model, number>();
  for (const info of rawUnions) {
    for (const model of info.models) {
      unionMembershipCount.set(model, (unionMembershipCount.get(model) ?? 0) + 1);
    }
  }
  const unions: UnionContractInfo[] = rawUnions.map((info) => {
    const baseName = names.get(info.type)!;
    const exclusive = ABSTRACT_UNIONS.has(baseName);
    if (exclusive) {
      for (const model of info.models) {
        if ((unionMembershipCount.get(model) ?? 0) > 1 || isDictionaryModel(model)) {
          throw new Error(`Abstract union ${baseName} cannot include shared or dictionary variant ${model.name}.`);
        }
      }
      return { ...info, baseName, exclusive };
    }
    const newName = `I${baseName}`;
    usedNames.delete(baseName);
    if (usedNames.has(newName)) throw new Error(`Duplicate C# contract name: ${newName}`);
    usedNames.add(newName);
    names.set(info.type, newName);
    return { ...info, baseName, exclusive };
  });

  return { names, aliases, builtIns, handlers, unions };
}

function unionBaseInfo(type: Union) {
  const models = [...type.variants.values()].map((variant) => unwrap(variant.type));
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

function ContractProperty(props: { type: ModelProperty }): Children {
  const { $ } = useTsp();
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
      attributes.push(<JsonConverterAttribute name="DateTimeJsonConverter" />);
    }
  }
  const expression = <ef.TypeExpression type={type} />;
  const propertyType = preservePresence ? code`Optional<${expression}>`
    : property.optional ? code`${expression}?` : expression;
  const csharpName = cs.createCSharpNamePolicy().getName(property.name, "class");
  const backingField = `_${csharpName[0].toLowerCase()}${csharpName.slice(1)}`;
  const initializer = type.kind === "EnumMember"
    ? code`${<ef.TypeExpression type={type.enum} />}.${cs.createCSharpNamePolicy().getName(type.name, "enum-member")}`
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
      attributes={attributes}
      doc={doc}
    />
  </>;
}

function UnionContract(props: { type: Union; name: string; info: UnionContractInfo }): Children {
  const { baseName, models, discriminator, exclusive } = props.info;
  const converterName = `${baseName}JsonConverter`;
  const reference = <cs.Reference refkey={ef.efRefkey(props.type)} />;
  const defaultModel = models.find((model) => model.properties.get(discriminator)!.optional);
  const defaultType = defaultModel ? code`typeof(${<ef.TypeExpression type={defaultModel} />})` : "null";
  const doc = xmlDocComments(props.type) ?? (
    <cs.DocSummary>
      {code`Discriminated union selected by the <c>${discriminator}</c> property.`}
    </cs.DocSummary>
  );
  const converterAttr = <JsonConverterAttribute name={converterName} />;
  return <>
    {exclusive
      ? <cs.ClassDeclaration public abstract name={props.name} refkey={ef.efRefkey(props.type)}
          attributes={[converterAttr]} doc={doc}>
          <cs.Constructor internal />
        </cs.ClassDeclaration>
      : <cs.InterfaceDeclaration public name={props.name} refkey={ef.efRefkey(props.type)}
          attributes={[converterAttr]} doc={doc} />}
    <hbr /><hbr />
    <JsonConverterDeclaration name={converterName}
      baseType={code`DiscriminatedUnionJsonConverter<${reference}>`}
      doc={<cs.DocSummary>{code`JSON converter for the <see cref="${props.name}" /> discriminated union.`}</cs.DocSummary>}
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

function ModelContract(props: {
  type: Model;
  name: string;
  unions: UnionContractInfo[];
  partial?: boolean;
}): Children {
  const matchingUnions = props.unions.filter((union) => union.models.includes(props.type));
  const exclusiveUnion = matchingUnions.find((union) => union.exclusive);
  const interfaces = matchingUnions
    .filter((union) => !union.exclusive)
    .map((union) => <cs.Reference refkey={ef.efRefkey(union.type)} />);
  const unionBaseType = exclusiveUnion ? <cs.Reference refkey={ef.efRefkey(exclusiveUnion.type)} /> : undefined;
  // The framework owns ordinary model declarations. Alloy supplies dictionaries
  // and extension-data members, which the C# framework does not yet expose.
  if (closed(props.type)) {
    return <ef.ClassDeclaration public sealed partial={props.partial} type={props.type} name={props.name}
      jsonAttributes baseType={unionBaseType} interfaceTypes={interfaces}
      attributes={[<cs.Attribute name="JsonUnmappedMemberHandling" args={["JsonUnmappedMemberHandling.Disallow"]} />]} />;
  }
  const dictionary = isDictionaryModel(props.type);
  const baseType = dictionary
    ? code`Dictionary<string, ${props.type.indexer ? <ef.TypeExpression type={props.type.indexer.value} /> : "JsonElement"}>`
    : unionBaseType;
  return <cs.ClassDeclaration public sealed partial={props.partial} name={props.name} refkey={ef.efRefkey(props.type)}
    baseType={baseType} interfaceTypes={interfaces}
    doc={xmlDocComments(props.type)}>
    <For each={[...props.type.properties.values()]} doubleHardline>
      {(property) => <ef.Property type={property} jsonAttributes />}
    </For>
    {!dictionary && <>
      <hbr /><hbr />
      <cs.Property public name="AdditionalProperties" type="Dictionary<string, JsonElement>"
        get set initializer="new()" attributes={[<cs.Attribute name="JsonExtensionData" />]}
        doc={<cs.DocSummary>Unmapped JSON extension members captured during deserialization and re-emitted on serialization.</cs.DocSummary>} />
    </>}
  </cs.ClassDeclaration>;
}

const header = "// Copyright (c) Microsoft. All rights reserved.\n\n// <auto-generated />\n// Generated from spec/draft/schema/src/. Do not edit by hand.";

function GeneratedContracts(): Children {
  const { program } = useTsp();
  const { names, aliases, builtIns, handlers, unions } = contracts(program);
  const points = resolvePointMetadata(program);
  const unionByType = new Map(unions.map((info) => [info.type, info]));
  const approvalOperation = handlers.get("IApprovalResolver")?.operations[0]?.[0];
  const approvalRequest = approvalOperation
    ? unwrap([...approvalOperation.parameters.properties.values()][0].type)
    : undefined;
  const partialModels = new Set<Type>(points.entries.map((entry) => entry.responseModel));
  if (approvalRequest?.kind === "Model") partialModels.add(approvalRequest);
  const overrides = new Experimental_ComponentOverridesConfig()
    .forTypeKind("ModelProperty", { declaration: ({ type }) => <ContractProperty type={type} /> })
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
  for (const [type] of names) {
    overrides.forType(type, { reference: () => <cs.Reference refkey={ef.efRefkey(type)} /> });
  }
  for (const [type, source] of aliases) {
    overrides.forType(type, { reference: () => <cs.Reference refkey={ef.efRefkey(source)} /> });
  }
  for (const [type, name] of builtIns) {
    overrides.forType(type, { reference: () => name });
  }
  const enumContracts = [...names.entries()].filter((entry): entry is [Enum, string] => entry[0].kind === "Enum");
  const modelAndUnionContracts = [...names.entries()].filter(
    (entry): entry is [Model | Union, string] => entry[0].kind !== "Enum",
  );
  return <Experimental_ComponentOverrides overrides={overrides}>
    <cs.Namespace name="AgentHooks.Contracts.Draft">
      <cs.SourceFile path="Enums.g.cs" header={header}
        using={["System", "System.Text.Json.Serialization", "AgentHooks.Contracts.Serialization"]}>
        <List doubleHardline>
          <>#nullable enable</>
          <For each={enumContracts} doubleHardline>
            {([type, name]) => <EnumContract type={type} name={name} />}
          </For>
        </List>
      </cs.SourceFile>
      <cs.SourceFile path="Models.g.cs" header={header}
        using={["System", "System.Collections.Generic", "System.Text.Json", "System.Text.Json.Nodes", "System.Text.Json.Serialization", "AgentHooks.Contracts.Serialization"]}>
        {"#nullable enable"}<hbr /><hbr />
        <For each={modelAndUnionContracts} doubleHardline>
          {([type, name]) => type.kind === "Union"
            ? <UnionContract type={type} name={name} info={unionByType.get(type)!} />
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
          <ResponseFactories entries={points.entries} names={names} />
          {approvalOperation && <ApprovalRequestHelpers operation={approvalOperation} names={names} />}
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

export async function $onEmit(context: EmitContext): Promise<void> {
  try {
    await context.program.host.rm(context.emitterOutputDir, { recursive: true });
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
  }
  await writeOutput(context.program,
    <Output program={context.program} namePolicy={cs.createCSharpNamePolicy()} tabWidth={4}>
      <GeneratedContracts />
    </Output>,
    context.emitterOutputDir,
  );
}
